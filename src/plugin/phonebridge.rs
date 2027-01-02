//! Optional Luau bridge for vise-apps, which intercepts only Luau phone calls.
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::collections::VecDeque;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::core::w;

pub(crate) const EVENTS: [&str; 6] = [
    "pandamart:phone:ask",
    "pandamart:phone:mart:ready",
    "pandamart:phone:kea:ready",
    "pandamart:phone:shell",
    "pandamart:phone:action",
    "pandamart:phone:painted",
];

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) struct Snapshot {
    pub ids: [Option<u32>; 2],
}

#[derive(Default)]
struct State {
    asked: bool,
    ids: [Option<u32>; 2],
    shell: VecDeque<(&'static str, &'static str)>,
}

static STATE: Mutex<State> = Mutex::new(State { asked: false, ids: [None; 2], shell: VecDeque::new() });
static LAST_MODE: AtomicU16 = AtomicU16::new(0);
static SHELL_ACTIVE: AtomicBool = AtomicBool::new(false);
static SHELL_READY: AtomicBool = AtomicBool::new(false);
static SHELL_PAGE: AtomicU64 = AtomicU64::new(0);

pub(crate) fn folder_present() -> bool {
    // SAFETY: borrowed module handle, only tested for presence.
    !unsafe { GetModuleHandleW(w!("vise-phone-folder.asi")) }.is_null()
}

fn id(payload: &str) -> Option<u32> {
    let (_, value) = payload.split_once("\"id\"")?;
    let value = value.trim_start().strip_prefix(':')?.trim_start();
    let end = value.find(|c: char| !c.is_ascii_digit()).unwrap_or(value.len());
    let value = &value[..end];
    if value.is_empty() || value.len() > 10 { return None; }
    value.parse().ok().filter(|&id| id != 0 && id != u32::MAX)
}

fn text_field<'a>(payload: &'a str, name: &str) -> Option<&'a str> {
    let (_, value) = payload.split_once(&format!("\"{name}\""))?;
    let value = value.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    let end = value.find('"')?;
    Some(&value[..end])
}

fn app(value: &str) -> Option<&'static str> { match value { "mart" => Some("mart"), "kea" => Some("kea"), _ => None } }

fn action(value: &str) -> Option<&'static str> {
    match value { "up" => Some("up"), "down" => Some("down"), "left" => Some("left"), "right" => Some("right"), "accept" => Some("accept"), "back" => Some("back"), "previous" => Some("previous"), "next" => Some("next"), "sort" => Some("sort"), _ => None }
}

pub(crate) fn event(name: &str, payload: &str) {
    if name == "pandamart:phone:painted" {
        larp_gpu::phonescreen::shell_drawn();
        return;
    }
    if name == "pandamart:phone:shell" {
        if let Some(action) = text_field(payload, "action") {
            if action == "ready" { SHELL_READY.store(true, Ordering::Release); SHELL_PAGE.store(0, Ordering::Release); }
            if action == "open" {
                SHELL_ACTIVE.store(true, Ordering::Release);
                if let Some(app) = text_field(payload, "app").and_then(app) {
                    if app != "kea" || crate::shopfeatures::furniture() {
                        STATE.lock().unwrap_or_else(|e| e.into_inner()).shell.push_back(("open", app));
                    }
                }
            }
            if action == "close" {
                SHELL_ACTIVE.store(false, Ordering::Release);
                STATE.lock().unwrap_or_else(|e| e.into_inner()).shell.push_back(("close", ""));
            }
            if action != "ready" { tracing::info!("phone bridge: shell {payload}"); }
        }
        return;
    }
    if name == "pandamart:phone:action" {
        if let Some(action) = text_field(payload, "action").and_then(action) {
            STATE.lock().unwrap_or_else(|e| e.into_inner()).shell.push_back((action, ""));
        }
        return;
    }
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if name == EVENTS[0] {
        state.asked = true;
        return;
    }

    let Some(id) = id(payload) else { return };
    let index = match name {
        "pandamart:phone:mart:ready" => 0,
        "pandamart:phone:kea:ready" => 1,
        _ => return,
    };
    if state.ids[index] != Some(id) {
        state.ids[index] = Some(id);
        tracing::info!("phone bridge: {} registered by Luau, id {id:#x}", if index == 0 { "PandaMart" } else { "Pandakea" });
    }
    crate::viseplugin::emit_event("pandamart:phone:ack", if index == 0 { "{\"app\":\"mart\"}" } else { "{\"app\":\"kea\"}" });
}

pub(crate) fn tick() {
    let shell = {
        let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut state.shell)
    };
    for (action, app) in shell {
        match action {
            "open" => larp_hle::settings::shop::shell_open(app),
            "close" => larp_hle::settings::shop::shell_close(),
            _ => {
                larp_hle::settings::shop::shell_action(action);
                if !larp_hle::settings::shop::phone_app().0 {
                    if let Some(app) = larp_hle::settings::shop::shell_app() {
                        let payload = if app == "mart" { "{\"app\":\"mart\"}" } else { "{\"app\":\"kea\"}" };
                        crate::viseplugin::emit_event("pandamart:phone:closed", payload);
                        larp_hle::settings::shop::shell_close();
                    }
                }
            }
        }
    }
    let asked = {
        let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut state.asked)
    };
    if asked {
        let folder = folder_present();
        let furniture = crate::shopfeatures::furniture();
        let tabs = crate::shopfeatures::phone_tabs().iter().enumerate().fold(0u16, |mask, (i, &on)| mask | (u16::from(on) << i));
        let mode = format!("{{\"folder\":{folder},\"shell\":true,\"furniture\":{furniture},\"tabs\":{tabs}}}");
        if !crate::viseplugin::emit_event("pandamart:phone:mode", &mode) {
            STATE.lock().unwrap_or_else(|e| e.into_inner()).asked = true;
        } else {
            let mode = if folder { 1 } else { 2 } | if furniture { 4 } else { 0 } | (tabs << 3);
            if LAST_MODE.swap(mode, Ordering::AcqRel) != mode {
                tracing::info!("phone bridge: vise-apps {}; VISE phone shell enabled", if folder { "present; Luau owns both tiles" } else { "absent; native tiles remain active" });
            }
        }
    }
}

pub(crate) fn shell_enabled() -> bool {
    true
}

pub(crate) fn shell_ready() -> bool {
    shell_enabled() && SHELL_READY.load(Ordering::Acquire)
}

pub(crate) fn shell_active() -> bool {
    SHELL_ACTIVE.load(Ordering::Acquire)
}

pub(crate) fn shell_page_needed(number: u64) -> bool { SHELL_PAGE.load(Ordering::Acquire) != number }
pub(crate) fn shell_page_sent(number: u64) { SHELL_PAGE.store(number, Ordering::Release); }

pub(crate) fn shell_forwarded() {
    SHELL_ACTIVE.store(true, Ordering::Release);
}

pub(crate) fn snapshot() -> Snapshot {
    let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    Snapshot { ids: state.ids }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_state_parses_actions_and_ignores_other_states() {
        assert_eq!(text_field("{ \"action\" : \"open\" }", "action"), Some("open"));
        assert_eq!(text_field("{\"action\":\"close\"}", "action"), Some("close"));
        assert_eq!(text_field("{\"screen\":\"home\"}", "action"), None);
        assert_eq!(text_field("{\"action\":3}", "action"), None);
        assert_eq!(action("accept"), Some("accept"));
        assert_eq!(action("back"), Some("back"));
        assert_eq!(action("buy"), None);
        assert_eq!(app("kea"), Some("kea"));
        assert_eq!(app("other"), None);
    }

    #[test]
    fn registrations_keep_their_ids_and_ignore_the_retired_open_events() {
        let mut state = STATE.lock().unwrap();
        *state = State::default();
        drop(state);
        event(EVENTS[1], "{\"id\":123}");
        event("pandamart:phone:mart:open", "{\"id\":456}");
        assert_eq!(snapshot(), Snapshot { ids: [Some(123), None] });
        event(EVENTS[1], "{\"id\":789}");
        assert_eq!(snapshot(), Snapshot { ids: [Some(789), None] });
        assert!(id("{\"id\":0}").is_none());
        assert!(id("{\"id\":4294967295}").is_none());
        let mut state = STATE.lock().unwrap();
        *state = State::default();
        drop(state);
        event(EVENTS[0], "{}");
        event(EVENTS[1], "{\"id\":123}");
        event(EVENTS[2], "{\"id\":456}");
        event("pandamart:phone:kea:open", "{\"id\":456}");
        assert_eq!(snapshot(), Snapshot { ids: [Some(123), Some(456)] });
    }
}
