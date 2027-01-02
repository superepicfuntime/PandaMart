use super::{K, Read, log_read, parse, read_file, same_settings};
use std::path::{Path, PathBuf};
use std::os::windows::ffi::OsStrExt;
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::Storage::FileSystem::{FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE, FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification};
use windows_sys::Win32::System::Threading::WaitForSingleObject;

const POLL: Duration = Duration::from_secs(2);
const DEBOUNCE: Duration = Duration::from_millis(150);
const CHECK_MS: u64 = 50;

struct Notification(HANDLE, bool);
// SAFETY: the handle is owned, never duplicated, and only closed by its owner.
unsafe impl Send for Notification {}
impl Notification {
    fn new(path: &Path) -> Option<Self> {
        let parent = path.parent().map(|p| if p.as_os_str().is_empty() { Path::new(".") } else { p })?;
        let wide: Vec<u16> = parent.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: the wide path is NUL-terminated and lives through this call.
        let handle = unsafe { FindFirstChangeNotificationW(wide.as_ptr(), 0, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_SIZE) };
        if handle.is_null() || handle == INVALID_HANDLE_VALUE { return None; }
        Some(Self(handle, false))
    }
    fn signaled(&mut self) -> bool {
        if self.1 { return false; }
        // SAFETY: this is a live notification handle.
        let result = unsafe { WaitForSingleObject(self.0, 0) };
        if result == WAIT_OBJECT_0 {
            // SAFETY: this is the same live notification handle.
            if unsafe { FindNextChangeNotification(self.0) } == 0 {
                tracing::warn!("config: could not rearm Windows file notification; periodic reads remain active");
                self.1 = true;
            }
            return true;
        }
        if result != WAIT_TIMEOUT {
            tracing::warn!("config: Windows file notification failed ({result}); periodic reads remain active");
            self.1 = true;
        }
        false
    }
}
impl Drop for Notification {
    fn drop(&mut self) {
        // SAFETY: this handle is owned by this instance.
        unsafe { FindCloseChangeNotification(self.0); }
    }
}

struct State {
    path: Option<PathBuf>,
    notification: Option<Notification>,
    checked: Instant,
    bytes: Option<Vec<u8>>,
    values: Arc<Read>,
    notified: Option<Instant>,
    error: Option<String>,
}

fn state() -> &'static Mutex<Option<State>> {
    static STATE: OnceLock<Mutex<Option<State>>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(None))
}

fn snapshot() -> &'static RwLock<Option<Arc<Read>>> {
    static SNAPSHOT: OnceLock<RwLock<Option<Arc<Read>>>> = OnceLock::new();
    SNAPSHOT.get_or_init(|| RwLock::new(None))
}

fn update(state: &mut State) -> bool {
    let Some(path) = state.path.as_deref() else { return false; };
    let bytes = match read_file(path) {
        Ok(bytes) => { if state.error.take().is_some() { tracing::info!("config: {} can be read again", path.display()); } bytes }
        Err(error) => {
            let message = error.to_string();
            if state.error.as_deref() != Some(&message) {
                tracing::warn!("config: {} cannot be read ({message}); keeping the last valid numbers", path.display());
                state.error = Some(message);
            }
            return false;
        }
    };
    if state.bytes.as_ref() == Some(&bytes) { return false; }
    let read = log_read(path, &bytes);
    let changed = !same_settings(state.values.as_ref(), &read);
    state.bytes = Some(bytes);
    if changed {
        state.values = Arc::new(read);
        *snapshot().write().unwrap_or_else(|e| e.into_inner()) = Some(state.values.clone());
    }
    changed
}

fn due(state: &mut State, now: Instant, signaled: bool) -> bool {
    if signaled && state.notified.is_none() { state.notified = Some(now); }
    if now.duration_since(state.checked) < POLL && state.notified.is_none_or(|at| now.duration_since(at) < DEBOUNCE) { return false; }
    state.checked = now;
    state.notified = None;
    true
}

fn initial(path: Option<PathBuf>) -> State {
    let mut error = None;
    let bytes = path.as_deref().and_then(|path| match read_file(path) {
        Ok(bytes) => Some(bytes),
        Err(e) => { let message = e.to_string(); tracing::warn!("config: {} cannot be read ({message}); using defaults", path.display()); error = Some(message); None }
    });
    let values = match (path.as_deref(), bytes.as_deref()) {
        (Some(path), Some(bytes)) => log_read(path, bytes),
        _ => parse(""),
    };
    let notification = path.as_deref().and_then(Notification::new);
    if path.is_some() && notification.is_none() { tracing::warn!("config: Windows file notification unavailable; periodic reads remain active"); }
    State { path, notification, checked: Instant::now(), bytes, values: Arc::new(values), notified: None, error }
}

pub(super) fn init(path: Option<PathBuf>) {
    static INIT: OnceLock<()> = OnceLock::new();
    INIT.get_or_init(|| {
        let mut state = state().lock().unwrap_or_else(|e| e.into_inner());
        let current = initial(path);
        *snapshot().write().unwrap_or_else(|e| e.into_inner()) = Some(current.values.clone());
        *state = Some(current);
    });
}

fn snapshot_values<T>(read: impl FnOnce(&Read) -> T) -> T {
    init(super::path());
    let lock = snapshot().read().unwrap_or_else(|e| e.into_inner());
    read(lock.as_ref().unwrap())
}

pub(super) fn values() -> Arc<Read> {
    init(super::path());
    snapshot().read().unwrap_or_else(|e| e.into_inner()).as_ref().unwrap().clone()
}

pub(super) fn get(k: K) -> Option<f64> { snapshot_values(|r| r.values.get(k as usize).copied()) }
pub(super) fn vehicle_price(key: u32) -> Option<u32> { snapshot_values(|r| r.vehicle_prices.get(&key).copied()) }
pub(super) fn dealer_price(key: u32) -> Option<u32> { snapshot_values(|r| r.dealer_prices.get(&key).copied()) }

pub(super) fn refresh() -> bool {
    static START: OnceLock<Instant> = OnceLock::new();
    static LAST: AtomicU64 = AtomicU64::new(u64::MAX);
    let now = START.get_or_init(Instant::now).elapsed().as_millis() as u64;
    let previous = LAST.load(Ordering::Relaxed);
    if previous != u64::MAX && now.saturating_sub(previous) < CHECK_MS { return false; }
    if LAST.compare_exchange(previous, now, Ordering::Relaxed, Ordering::Relaxed).is_err() { return false; }
    let mut state = state().lock().unwrap_or_else(|e| e.into_inner());
    let Some(state) = state.as_mut() else { return false; };
    let signaled = state.notification.as_mut().is_some_and(Notification::signaled);
    if state.notification.is_none() && state.checked.elapsed() >= POLL {
        state.notification = state.path.as_deref().and_then(Notification::new);
    }
    due(state, Instant::now(), signaled) && update(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_notification_wakes_for_an_atomic_ini_replacement() {
        let root = std::env::temp_dir().join(format!("pandamart-config-notify-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("pandamart.ini");
        std::fs::write(&path, b"vice_seven_condo = 10").unwrap();
        let mut state = initial(Some(path.clone()));
        assert_eq!(state.values.values[super::super::K::HOME_VICE_SEVEN_CONDO as usize], 10.0);
        let mut notify = state.notification.take().unwrap();
        std::fs::write(root.join("next.tmp"), b"vice_seven_condo = 20").unwrap();
        std::fs::rename(root.join("next.tmp"), &path).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut signaled = false;
        while Instant::now() < deadline {
            if notify.signaled() { signaled = true; break; }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(signaled);
        assert!(update(&mut state));
        assert_eq!(read_file(&path).unwrap(), b"vice_seven_condo = 20");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ini_reload_detects_changes_restores_defaults_and_preserves_last_valid_values() {
        let root = std::env::temp_dir().join(format!("pandamart-config-reload-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("pandamart.ini");
        std::fs::write(&path, b"vice_seven_condo = 10").unwrap();
        let mut current = initial(Some(path.clone()));
        assert!(!update(&mut current));
        std::fs::write(&path, b"vice_seven_condo = 20").unwrap();
        assert!(update(&mut current));
        assert_eq!(current.values.values[super::super::K::HOME_VICE_SEVEN_CONDO as usize], 20.0);
        std::fs::write(&path, vec![b'x'; (1 << 20) + 1]).unwrap();
        assert!(!update(&mut current));
        assert_eq!(current.values.values[super::super::K::HOME_VICE_SEVEN_CONDO as usize], 20.0);
        std::fs::remove_file(&path).unwrap();
        assert!(update(&mut current));
        assert_eq!(current.values.values[super::super::K::HOME_VICE_SEVEN_CONDO as usize], 850_000.0);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ini_notification_is_debounced_but_periodic_reads_are_not_starved() {
        let root = std::env::temp_dir().join(format!("pandamart-config-debounce-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("pandamart.ini");
        std::fs::write(&path, b"vice_seven_condo = 10").unwrap();
        let mut current = initial(Some(path));
        let start = current.checked;
        assert!(!due(&mut current, start + Duration::from_millis(50), true));
        assert!(!due(&mut current, start + Duration::from_millis(100), false));
        assert!(due(&mut current, start + Duration::from_millis(50) + DEBOUNCE, false));
        assert!(!due(&mut current, start + Duration::from_millis(50) + DEBOUNCE, false));
        assert!(due(&mut current, start + Duration::from_millis(50) + DEBOUNCE + POLL, false));
        std::fs::remove_dir_all(root).unwrap();
    }
}
