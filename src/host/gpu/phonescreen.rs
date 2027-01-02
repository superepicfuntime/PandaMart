//! Semantic phone pages, photos and icon geometry shared with the VISE shell.
#[path = "../../phone-ui/phonescreen/page.rs"]
#[cfg_attr(not(test), allow(dead_code))]
mod page;
#[path = "../../phone-ui/phonescreen/png.rs"]
mod png;
#[path = "../../phone-ui/phonescreen/catalog.rs"]
mod catalog;
#[cfg(windows)]
#[path = "../../phone-ui/phonescreen/text.rs"]
#[cfg_attr(not(test), allow(dead_code))]
mod text;
pub use png::icon_rgba;
pub use page::{Offer, Page, Row, RowKind, Showroom, category_icon_atlas, category_icon_index, panda_icon_png};
pub use catalog::{exists as catalog_exists, files as catalog_files, read as catalog_read};

static FURNITURE_PHOTOS: &[&[u8]] = include!(concat!(env!("OUT_DIR"), "/furniture_photos.rs"));

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

static PAGE: Mutex<Option<Page>> = Mutex::new(None);
static PAGE_NUMBER: AtomicU64 = AtomicU64::new(0);
const OFFER_GAP: Duration = Duration::from_millis(250);

#[derive(Default)]
struct Display {
    /// The offer on the VISE phone: since when, and its last paint.
    offer: Option<(Offer, Instant, Instant)>,
}

impl Display {
    fn painted(&mut self, offer: Option<Offer>, now: Instant) {
        if let Some(offer) = offer {
            let since = self.drawn(offer, now).unwrap_or(now);
            self.offer = Some((offer, since, now));
        } else { self.offer = None; }
    }

    /// Since when this offer is on the phone's own screen without a gap. A new
    /// picture with the same offer goes on, one with another price does not.
    fn drawn(&self, offer: Offer, now: Instant) -> Option<Instant> {
        self.offer
            .filter(|&(o, _, last)| o == offer && now.saturating_duration_since(last) < OFFER_GAP)
            .map(|(_, since, _)| since)
    }

}

static DISPLAY: Mutex<Display> = Mutex::new(Display { offer: None });
static WATCH: AtomicBool = AtomicBool::new(false);

pub fn watch(on: bool) { WATCH.store(on, Ordering::Release); }
pub fn found() -> bool { WATCH.load(Ordering::Acquire) }
pub fn on_phone() -> bool { true }

/// Since when the phone shows this offer without a gap, or None.
pub fn drawn(offer: Offer) -> Option<Instant> {
    DISPLAY.lock().unwrap_or_else(|e| e.into_inner()).drawn(offer, Instant::now())
}

pub fn page_number() -> u64 { PAGE_NUMBER.load(Ordering::Acquire) }
pub fn page() -> Option<Page> { PAGE.lock().unwrap_or_else(|e| e.into_inner()).clone() }

pub fn shell_drawn() {
    let offer = PAGE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|p| p.offer);
    DISPLAY.lock().unwrap_or_else(|e| e.into_inner()).painted(offer, Instant::now());
}

pub fn picture(path: &std::path::Path, max: u32) -> Option<(u32, u32, Vec<u8>)> {
    let bytes = match catalog_read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        Err(error) => { tracing::warn!("phone catalog: {}: {error}", path.display()); return None; }
    };
    let image = png::decode(&bytes).ok()?;
    let scale = (max as f32 / image.width.max(image.height) as f32).min(1.0);
    let (w, h) = (((image.width as f32 * scale).round() as u32).max(1), ((image.height as f32 * scale).round() as u32).max(1));
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let sx = (x as usize * image.width as usize / w as usize).min(image.width as usize - 1);
            let sy = (y as usize * image.height as usize / h as usize).min(image.height as usize - 1);
            let p = image.pixels[sy * image.width as usize + sx];
            rgba.extend_from_slice(&[p[0], p[1], p[2], image.alpha[sy * image.width as usize + sx]]);
        }
    }
    Some((w, h, rgba))
}

pub fn furniture_picture(kind: u16) -> Option<(u32, u32, Vec<u8>)> { page::shell_furniture(kind) }

pub fn hide() {
    let mut slot = PAGE.lock().unwrap_or_else(|e| e.into_inner());
    if slot.take().is_some() {
        PAGE_NUMBER.fetch_add(1, Ordering::Release);
        *DISPLAY.lock().unwrap_or_else(|e| e.into_inner()) = Display::default();
    }
}

pub fn show(page: Page) {
    let mut slot = PAGE.lock().unwrap_or_else(|e| e.into_inner());
    if slot.as_ref() == Some(&page) { return; }
    PAGE_NUMBER.fetch_add(1, Ordering::Release);
    if slot.as_ref().is_some_and(|old| old.home_icon != page.home_icon) {
        *DISPLAY.lock().unwrap_or_else(|e| e.into_inner()) = Display::default();
    }
    if slot.as_ref().and_then(|p| p.offer) != page.offer {
        DISPLAY.lock().unwrap_or_else(|e| e.into_inner()).offer = None;
    }
    *slot = Some(page);
}

// Grid focus comes from the title's UI messages in a DLL.
pub fn home_cursor() -> Option<usize> { None }
pub fn cursor_reading() -> bool { false }
pub fn poll_readback() {}
pub fn request_dump(_name: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: Offer = Offer { key: 7, price: 2_283_000 };

    #[test]
    fn catalog_picture_keeps_alpha_when_scaled_or_opaque() {
        let root = std::env::temp_dir().join(format!("pandamart-alpha-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("photo.png");
        let pixels = [[255, 0, 0, 0], [0, 255, 0, 128], [0, 0, 255, 255], [20, 40, 60, 64]];
        std::fs::write(&file, png::encode(2, 2, &pixels, true)).unwrap();
        assert_eq!(picture(&file, 2).unwrap(), (2, 2, pixels.concat()));
        assert_eq!(picture(&file, 1).unwrap(), (1, 1, vec![255, 0, 0, 0]));
        std::fs::write(&file, png::encode(2, 2, &pixels, false)).unwrap();
        assert_eq!(picture(&file, 2).unwrap().2.chunks_exact(4).map(|p| p[3]).collect::<Vec<_>>(), [255; 4]);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn shell_offer_tracks_actual_paints_without_the_legacy_frame() {
        hide();
        let offer = Offer { key: 987, price: 1234 };
        show(Page { offer: Some(offer), ..Page::default() });
        assert_eq!(drawn(offer), None);
        shell_drawn();
        assert!(drawn(offer).is_some());
        shell_drawn();
        assert!(drawn(offer).is_some());
        hide();
        assert_eq!(drawn(offer), None);
    }

    #[test]
    fn an_offer_counts_from_its_first_paint_on_the_phone() {
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let mut d = Display::default();
        assert_eq!(d.drawn(HOME, at(100)), None);
        for ms in (800..1_400).step_by(20) {
            d.painted(Some(HOME), at(ms));
        }
        assert_eq!(d.drawn(HOME, at(1_390)), Some(at(800)));
        assert_eq!(d.drawn(Offer { price: 2_283_001, ..HOME }, at(1_390)), None);
        assert_eq!(d.drawn(Offer { key: 8, ..HOME }, at(1_390)), None);
        // The phone went away.
        assert_eq!(d.drawn(HOME, at(1_380) + OFFER_GAP), None);
        d.painted(Some(HOME), at(2_000));
        assert_eq!(d.drawn(HOME, at(2_010)), Some(at(2_000)));
    }

    #[test]
    fn only_paints_of_the_same_offer_keep_the_time() {
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let mut d = Display::default();
        d.painted(Some(HOME), at(10));
        d.painted(Some(HOME), at(120));
        assert_eq!(d.drawn(HOME, at(130)), Some(at(10)));
        let dearer = Offer { price: 2_500_000, ..HOME };
        d.painted(Some(dearer), at(200));
        assert_eq!(d.drawn(HOME, at(200)), None);
        assert_eq!(d.drawn(dearer, at(210)), Some(at(200)));
        d.painted(None, at(300));
        assert_eq!(d.drawn(dearer, at(320)), None);
        d.painted(Some(dearer), at(330));
        assert_eq!(d.drawn(dearer, at(330)), Some(at(330)));
    }
}
