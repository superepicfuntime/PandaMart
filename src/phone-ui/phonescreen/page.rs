//! Semantic pages and shared artwork for the VISE phone shell. The native
//! category glyphs and embedded furniture photos are kept here.

use std::path::PathBuf;

use super::text::{Font, Surface};

#[path = "pandakea.rs"]
#[cfg(test)]
mod pandakea;

/// The ids select illustrations without using translated names or prices.
#[derive(Debug, Clone, PartialEq)]
pub enum Showroom {
    Departments(Vec<u16>),
    Products(Vec<u16>),
    Item(u16),
}

/// What a row is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    /// A card: icon, label, a second line, a value or a mark on the right.
    Item,
    /// A small heading between cards.
    Header,
    /// A card in the accent colour (the action of a detail page).
    Button,
    /// A card of text lines (what the item is, how it is paid).
    Note,
    /// A bar: the label, the value on the right (`value`), the bar filled
    /// to `fill` (0..1) below them.
    Bar,
    /// A line of state, not selectable: the label and its value on the
    /// right ("Equipment  Bought").
    State,
}

/// One row of a page.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub kind: RowKind,
    /// A symbol (Segoe UI Symbol) in the row's badge.
    pub icon: Option<char>,
    pub label: String,
    /// The second line.
    pub detail: Option<String>,
    /// Shown on the right (a price); a chevron when none and `more`.
    pub value: Option<String>,
    pub more: bool,
    /// A chip beside the label ("Owned").
    pub tag: Option<String>,
    /// A button that does nothing now: drawn dimmed.
    pub disabled: bool,
    /// A bar's fill, 0..1.
    pub fill: f32,
    /// A photo shown small at the row's start (in place of the icon).
    pub thumb: Option<PathBuf>,
}

impl Row {
    pub fn item(icon: Option<char>, label: impl Into<String>) -> Row {
        Row { kind: RowKind::Item, icon, label: label.into(), detail: None, value: None, more: false, tag: None, disabled: false, fill: 0.0, thumb: None }
    }

    pub fn of(kind: RowKind, icon: Option<char>, label: impl Into<String>) -> Row {
        Row { kind, ..Row::item(icon, label) }
    }
}

/// What a page sells, and the price it shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer {
    pub key: u32,
    pub price: u64,
}

/// A page: its title, its rows (all of them; the page scrolls to keep the
/// chosen one in view), the chosen row, an optional picture above the
/// rows, an optional notice, and a line at the bottom.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Page {
    pub showroom: Option<Showroom>,
    pub title: String,
    pub back: bool,
    pub rows: Vec<Row>,
    pub chosen: Option<usize>,
    pub picture: Option<PathBuf>,
    /// A second picture, drawn under the rows (a home's inside).
    pub picture2: Option<PathBuf>,
    pub gallery: bool,
    pub gallery_index: usize,
    pub gallery_count: usize,
    pub gallery_label: Option<String>,
    /// Fixed-size catalog pages; zero means an ordinary, scrollable page.
    pub page_size: usize,
    /// A denser detail layout for business pages and their child actions.
    pub compact: bool,
    /// The picture's caption when the file cannot be read.
    pub no_picture: Option<String>,
    pub notice: Option<String>,
    /// The notice reports a refusal: a marked border (its text says why).
    pub notice_refused: bool,
    pub footer: Option<String>,
    /// The player's money, at the right of the header.
    pub money: Option<String>,
    /// Only the app's icon, in the home screen's empty place
    /// ([`HOME_SLOT`]) with a "Y" badge: the title's home screen around it.
    pub home_icon: bool,
    /// Current row-major native slot. The unregistered icon uses HOME_SLOT.
    pub home_slot: Option<u8>,
    /// The home screen is Lucia's phone's, whose icons are taller
    /// ([`home_icon`]).
    pub lucia: bool,
    /// The icon is the chosen one: the title's white ring around it, its
    /// name in the label at the bottom, and the last app's ring taken away
    /// (from a clean picture of the screen, `super::clean`).
    pub home_selected: bool,
    /// While our icon is the chosen one: the title's slot whose ring is
    /// taken away (0..14 row by row; the title's cursor stays there).
    pub ring_off: Option<u8>,
    /// No "Y" mark on the icon (the d-pad reaches it).
    pub no_badge: bool,
    /// The ring around the chosen icon is the title's own (the shop is a
    /// real app in its grid): only the label is ours.
    pub game_ring: bool,
    /// The PandaMart badge before the header's title.
    pub title_mark: bool,
    /// Only a strip at the top of the screen ([`BANNER_UNITS`] tall, over
    /// the title's header): the title's own page stays below it.
    pub banner: bool,
    /// Tabs under the header (none: no tab row), the chosen one marked;
    /// LB and RB at the row's ends say which buttons change it.
    pub tabs: Vec<String>,
    /// Semantic category symbols, aligned with `tabs`.
    pub tab_icons: Vec<char>,
    pub tab: usize,
    /// The accent line above the title ("Listing 3 of 9 · Homes").
    pub kicker: Option<String>,
    /// What the back mark goes back to, beside it ("Homes"); none: the mark alone.
    pub back_to: Option<String>,
    /// Not drawn: the rows say it. It goes with the picture to the phone's
    /// screen, so that a payment can ask how long this price has been there.
    pub offer: Option<Offer>,
}

/// The screen's width in units: every length below is in these (320 makes
/// the text as large as the title's own apps' on the phone, run 221).
const UNITS: f32 = 320.0;

/// The banner's height in units.
pub const BANNER_UNITS: f32 = 70.0;

/// The home screen's empty place (row 4, column 3 of its 4 x 4 grid) on a
/// 512 x 1024 screen: centre and radius of an app icon there, measured on
/// run 220's dump of the home screen (look220 frame-8081-303): icons 80 px
/// across, columns at x 100 / 206 / 310 / 416, rows at y 372 / 490 / 606 /
/// 724.
pub const HOME_SLOT: (f32, f32, f32) = (310.0, 724.0, 40.0);
/// The "Y" badge on the icon: centre offset and radius.
const BADGE_AT: (f32, f32, f32) = (30.0, -30.0, 14.0);
/// The label under the grid that names the chosen app (run 220's dump: a
/// pill centred at 254, 882): the strip drawn anew with our app's name.
pub const LABEL_BOX: [u32; 4] = [80, 844, 432, 922];
/// The app's name in the label.
pub const APP_NAME: &str = "PandaMart";

/// The PandaMart badge's background (looked at over the title's home screen:
/// a green no app next to it uses; `LARP_PHONE_ICON_BG=rrggbb` to try another).
fn badge_colour() -> u32 {
    static C: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *C.get_or_init(|| std::env::var("LARP_PHONE_ICON_BG").ok().and_then(|v| u32::from_str_radix(v.trim_start_matches('#'), 16).ok()).unwrap_or(0x3fae6a))
}

/// The PandaMart badge: a panda face (an original drawing: white face, black
/// ears, eye patches and nose) on a round badge of `bg`, in the title's flat
/// icon style. Drawn straight into RGBA `px` (w x h) at centre (cx, cy),
/// radii (rx, ry), 4 x 4 samples a pixel, over what is there.
fn panda(px: &mut [[u8; 4]], w: u32, h: u32, (cx, cy): (f32, f32), (rx, ry): (f32, f32), bg: u32) {
    const BLACK: u32 = 0x1c1c1e;
    const WHITE: u32 = 0xf8f8f6;
    // One sample in badge units (the badge is the unit circle): its colour,
    // or none outside the badge.
    let shade = |u: f32, v: f32| -> Option<u32> {
        if u * u + v * v > 1.0 {
            return None;
        }
        let ell = |x: f32, y: f32, ex: f32, ey: f32, rx: f32, ry: f32, turn: f32| {
            let (s, c) = turn.to_radians().sin_cos();
            let (dx, dy) = (x - ex, y - ey);
            let (a, b) = (dx * c + dy * s, -dx * s + dy * c);
            (a / rx) * (a / rx) + (b / ry) * (b / ry) <= 1.0
        };
        let side = if u < 0.0 { -1.0 } else { 1.0 };
        let au = u.abs();
        if ell(u, v, 0.0, 0.25, 0.105, 0.075, 0.0) {
            return Some(BLACK);
        }
        if ell(au, v, 0.215, -0.02, 0.05, 0.05, 0.0) {
            return Some(WHITE);
        }
        // Eye patches, tilted outward and down.
        if ell(au, v, 0.235, 0.01, 0.15, 0.205, 32.0) {
            return Some(BLACK);
        }
        let _ = side;
        if ell(u, v, 0.0, 0.1, 0.66, 0.57, 0.0) {
            return Some(WHITE);
        }
        if ell(au, v, 0.5, -0.45, 0.24, 0.24, 0.0) {
            return Some(BLACK);
        }
        Some(bg)
    };
    const S: usize = 4;
    let (x0, x1) = ((cx - rx - 1.0).floor().max(0.0) as u32, ((cx + rx + 1.0).ceil() as u32).min(w.saturating_sub(1)));
    let (y0, y1) = ((cy - ry - 1.0).floor().max(0.0) as u32, ((cy + ry + 1.0).ceil() as u32).min(h.saturating_sub(1)));
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (mut acc, mut n) = ([0f32; 3], 0usize);
            for sy in 0..S {
                for sx in 0..S {
                    let fx = x as f32 + (sx as f32 + 0.5) / S as f32;
                    let fy = y as f32 + (sy as f32 + 0.5) / S as f32;
                    if let Some(c) = shade((fx - cx) / rx, (fy - cy) / ry) {
                        acc[0] += (c >> 16 & 0xff) as f32;
                        acc[1] += (c >> 8 & 0xff) as f32;
                        acc[2] += (c & 0xff) as f32;
                        n += 1;
                    }
                }
            }
            if n == 0 {
                continue;
            }
            let cover = n as f32 / (S * S) as f32;
            let p = &mut px[(y * w + x) as usize];
            // Straight alpha for the native phone picture. The existing
            // opaque on-screen badge is composited over the page below.
            if p[3] == 0 {
                *p = [0, 0, 0, (255.0 * cover).round() as u8];
                for i in 0..3 {
                    p[i] = (acc[i] / n as f32).round() as u8;
                }
                continue;
            }
            for i in 0..3 {
                let ours = acc[i] / n as f32;
                p[i] = (ours * cover + f32::from(p[i]) * (1.0 - cover)).round() as u8;
            }
        }
    }
}

/// The same badge as the standalone grid, with transparent corners for VISE.
pub fn panda_icon_png() -> &'static [u8] {
    static PNG: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    PNG.get_or_init(|| {
        const SIDE: u32 = 128;
        let r = SIDE as f32 / 2.0;
        let mut px = vec![[0; 4]; (SIDE * SIDE) as usize];
        panda(&mut px, SIDE, SIDE, (r, r), (r, r), badge_colour());
        super::png::encode(SIDE, SIDE, &px, true)
    })
}

const CATEGORY_ICONS: &[char] = &[
    '\u{1f697}', '\u{1f3cd}', '\u{1f69a}', '\u{1f6a4}', '\u{1f681}', '\u{2708}', '\u{1f17f}', '\u{1f3e0}',
    '\u{1f3ea}', '\u{1f4bc}', '\u{1f6e1}', '\u{1f46e}', '\u{1f6e0}', '\u{1f695}', '\u{2695}', '\u{1f52b}',
    '\u{1f4d0}', '\u{1f43e}', '\u{1f408}', '\u{1f415}', '\u{1f426}', '\u{1f40d}', '\u{1f99c}', '\u{1f6cd}',
    '\u{1f4b0}', '\u{1f4cb}',
];

pub fn category_icon_index(icon: char) -> Option<usize> {
    CATEGORY_ICONS.iter().position(|&i| i == icon)
}

pub fn category_icon_atlas() -> Option<&'static (u32, u32, Vec<u8>)> {
    static ATLAS: std::sync::OnceLock<Option<(u32, u32, Vec<u8>)>> = std::sync::OnceLock::new();
    ATLAS.get_or_init(|| {
        const TILE: u32 = 64;
        const COLS: u32 = 8;
        const ROWS: u32 = 4;
        let mut canvas = Canvas::new(TILE, TILE);
        if canvas.surface.bytes().len() != (TILE * TILE * 4) as usize { return None; }
        let mut out = vec![0; (TILE * COLS * TILE * ROWS * 4) as usize];
        for (i, &icon) in CATEGORY_ICONS.iter().enumerate() {
            canvas.surface.bytes().fill(0);
            if !canvas.category_icon(icon, 6., 6., 52., 0xffffff) { return None; }
            canvas.surface.flush();
            let pixels = canvas.surface.bytes();
            for y in 0..TILE as usize {
                for x in 0..TILE as usize {
                    let at = (y * TILE as usize + x) * 4;
                    let alpha = pixels[at].max(pixels[at + 1]).max(pixels[at + 2]);
                    if alpha == 0 { continue; }
                    let target = (((i as u32 / COLS) as usize * TILE as usize + y) * (TILE * COLS) as usize + (i as u32 % COLS) as usize * TILE as usize + x) * 4;
                    out[target..target + 4].copy_from_slice(&[255, 255, 255, alpha]);
                }
            }
        }
        Some((TILE * COLS, TILE * ROWS, out))
    }).as_ref()
}

/// The centre of the title's home-screen slot `slot` (row by row, four to
/// a row) on a 512 x 1024 screen: on Lucia's phone the rows are lower.
#[cfg(test)]
pub fn slot_centre(slot: u8, lucia: bool) -> (f32, f32) {
    const COLUMNS: [f32; 4] = [100.0, 206.0, 310.0, 416.0];
    const ROWS: [f32; 4] = [372.0, 490.0, 606.0, 724.0];
    const LUCIA_ROWS: [f32; 4] = [379.0, 497.5, 616.0, 734.0];
    let rows = if lucia { LUCIA_ROWS } else { ROWS };
    (COLUMNS[usize::from(slot % 4)], rows[usize::from(slot / 4).min(3)])
}

/// The icon's centre and its radii across and down: the title draws round
/// icons taller on Lucia's phone.
#[cfg(test)]
fn home_icon(page: &Page, scale: f32) -> (f32, f32, f32, f32) {
    let (x, y) = slot_centre(page.home_slot.unwrap_or(14), page.lucia);
    let (rx, ry) = if page.lucia { (39.0, 43.0) } else { (HOME_SLOT.2, HOME_SLOT.2) };
    (x * scale, y * scale, rx * scale, ry * scale)
}

#[test]
fn native_panda_icon_follows_the_actual_free_slot() {
    let mut tile = Page { home_icon: true, home_slot: Some(14), no_badge: true, ..Page::default() };
    assert_eq!(home_icon(&tile, 1.0), (HOME_SLOT.0, HOME_SLOT.1, 40.0, 40.0));
    tile.home_slot = Some(15);
    assert_eq!(home_icon(&tile, 1.0), (416.0, 724.0, 40.0, 40.0));
    assert!(region(&tile, 512, 1024).iter().all(|rect| rect[0] > 350 && rect[2] <= 512));
    // Lucia's phone: the whole of the title's taller icon is covered.
    (tile.home_slot, tile.lucia) = (Some(12), true);
    let boxes = region(&tile, 512, 1024);
    assert_eq!((boxes[0][1], boxes[boxes.len() - 1][3]), (691, 777));
    assert_eq!((boxes.iter().map(|b| b[0]).min(), boxes.iter().map(|b| b[2]).max()), (Some(61), Some(139)));
}

/// The ring's room around a slot's icon: from just outside the icon to
/// just outside the ring (run 220: the ring reads white 44-46 px out).
const RING_FROM: f32 = 41.0;
const RING_TO: f32 = 50.0;

/// The parts of a `width` x `height` screen the page covers, as boxes
/// (x0, y0, x1, y1): the whole screen, the banner's strip, or for the
/// home-screen icon one box per pixel row of the icon's circle and its
/// badge's (the title's wallpaper shows around them).
#[cfg(test)]
pub fn region(page: &Page, width: u32, height: u32) -> Vec<[u32; 4]> {
    if page.banner {
        let (y0, y1) = banner_rows(width, height);
        return vec![[0, y0, width, y1]];
    }
    if !page.home_icon {
        return vec![[0, 0, width, height]];
    }
    let s = width as f32 / 512.0;
    let (cx, cy, mut rx, mut ry) = home_icon(page, s);
    let mut boxes = Vec::new();
    if page.home_selected {
        // The ring's room, the last app's place and the label.
        if !page.game_ring {
            rx += 8.0 * s;
            ry += 8.0 * s;
        }
        let sc = |b: [u32; 4]| {
            let v = b.map(|v| (v as f32 * s) as u32);
            [v[0].min(width), v[1].min(height), v[2].min(width), v[3].min(height)]
        };
        if let Some(slot) = page.ring_off {
            let (x, y) = slot_centre(slot, page.lucia);
            let m = RING_TO + 2.0;
            boxes.push(sc([(x - m) as u32, (y - m) as u32, (x + m) as u32, (y + m) as u32]));
        }
        boxes.push(sc(LABEL_BOX));
    }
    let (bx, by, br) = if page.no_badge { (cx, cy, 0.0) } else { (cx + BADGE_AT.0 * s, cy + BADGE_AT.1 * s, BADGE_AT.2 * s) };
    let top = (by - br).min(cy - ry).floor().max(0.0) as u32;
    let bottom = ((cy + ry).ceil() as u32).min(height);
    for y in top..bottom {
        let fy = y as f32 + 0.5;
        let mut span: Option<(f32, f32)> = None;
        for (x, yc, across, down) in [(cx, cy, rx, ry), (bx, by, br, br)] {
            let dy = (fy - yc).abs();
            if dy < down {
                let dx = across * (1.0 - (dy / down).powi(2)).sqrt();
                span = Some(match span {
                    Some((a, b)) => (a.min(x - dx), b.max(x + dx)),
                    None => (x - dx, x + dx),
                });
            }
        }
        if let Some((a, b)) = span {
            let (x0, x1) = (a.round().max(0.0) as u32, (b.round() as u32).min(width));
            if x1 > x0 {
                boxes.push([x0, y, x1, y + 1]);
            }
        }
    }
    boxes
}

/// The rows of a `width` x `height` screen the banner covers: the top,
/// where the title's apps have their header (a banner at the bottom hid
/// the vehicle list's last, chosen row: run 222).
#[cfg(test)]
pub fn banner_rows(width: u32, height: u32) -> (u32, u32) {
    let h = ((BANNER_UNITS * width as f32 / UNITS).round() as u32).min(height);
    (0, h)
}

#[cfg(test)]
fn tab_window(count: usize, selected: usize) -> std::ops::Range<usize> {
    let shown = count.min(3);
    let start = if shown == 0 { 0 } else { selected.min(count - 1).saturating_sub(1).min(count - shown) };
    start..start + shown
}

// Native phone surfaces and focus: near-black, dark cards, a white edge and
// a single accent for selected controls. Keep the PandaMart icon's own green.
const BACKGROUND: u32 = 0x08090b;
const CARD: u32 = 0x101217;
/// Titles and the chosen row's text.
const TEXT: u32 = 0xffffff;
/// Values and names not chosen.
const VALUE: u32 = 0xeceef2;
/// The sales line.
const PITCH: u32 = 0xd7dae0;
/// Labels, the header.
const SOFT: u32 = 0xb9bec8;
/// Count lines, the footer, "Yours", disabled rows.
const DIM: u32 = 0x8c9099;
/// The one accent: the kicker, the chosen tab's line, the chosen row's edge, the Buy bar.
const ACCENT: u32 = 0xeb427c;
/// Text on the accent bar.
const ON_ACCENT: u32 = 0x160710;
/// Hairlines: white at this share over the background.
const HAIR: f32 = 0.14;
/// A photo's place while it loads, and a bar's empty part.
const BADGE: u32 = 0x1a1c21;
/// A bar's filled part (the accent is for what A does).
const FILL: u32 = 0x9aa0aa;
const NOTICE: u32 = 0x181b21;
const SANS: &str = "Segoe UI";
/// The page's side margin, the header's line, the kicker, the title (units).
const MARGIN: f32 = 17.0;
const HEAD_Y: f32 = 11.0;
const KICK_Y: f32 = 29.0;
const TITLE_Y: f32 = 39.0;
const TITLE_SIZE: f32 = 25.0;
/// The page drawn at `width` x `height`: RGBA rows top to bottom.
#[cfg(test)]
pub fn draw(page: &Page, width: u32, height: u32) -> Vec<[u8; 4]> {
    draw_on(page, width, height, None)
}

/// As [`draw`], over `base` (RGBA rows of the same size) where the page
/// leaves the picture as it is (the home-screen icon's surroundings).
#[cfg(test)]
pub fn draw_on(page: &Page, width: u32, height: u32, base: Option<&[[u8; 4]]>) -> Vec<[u8; 4]> {
    let mut c = Canvas::new(width, height);
    if let Some(base) = base.filter(|b| b.len() == (width * height) as usize) {
        c.fill_from(base);
    }
    c.based = base.is_some();
    c.paint(page);
    let mut px = c.pixels();
    let s = width as f32 / 512.0;
    if page.home_icon {
        let (x, y, rx, ry) = home_icon(page, s);
        panda(&mut px, width, height, (x, y), (rx, ry), badge_colour());
    }
    // The title's ring taken off the slot its cursor stays on: each pixel
    // of the ring's room becomes the picture's pixel just outside it on the
    // same line from the centre (the wallpaper; a ring in an older picture
    // does not reach that far).
    if let (true, Some(slot), Some(base)) = (page.home_icon && page.home_selected, page.ring_off, base.filter(|b| b.len() == (width * height) as usize)) {
        let s = width as f32 / 512.0;
        let (cx, cy) = slot_centre(slot, page.lucia);
        let (cx, cy) = (cx * s, cy * s);
        let (r0, r1) = (RING_FROM * s, RING_TO * s);
        let take = (RING_TO + 1.5) * s;
        let (x0, x1) = ((cx - r1).floor().max(0.0) as u32, ((cx + r1).ceil() as u32).min(width - 1));
        let (y0, y1) = ((cy - r1).floor().max(0.0) as u32, ((cy + r1).ceil() as u32).min(height - 1));
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let d = (dx * dx + dy * dy).sqrt();
                if d < r0 || d > r1 || d == 0.0 {
                    continue;
                }
                let (sx, sy) = ((cx + dx / d * take) as i64, (cy + dy / d * take) as i64);
                if sx >= 0 && sy >= 0 && (sx as u32) < width && (sy as u32) < height {
                    // Only what is whiter than the wallpaper there (the ring
                    // and its soft edge; an app's red notice dot stays).
                    let wall = base[(sy as u32 * width + sx as u32) as usize];
                    let here = px[(y * width + x) as usize];
                    let low = |p: [u8; 4]| p[0].min(p[1]).min(p[2]);
                    if low(here) > low(wall).saturating_add(14) {
                        px[(y * width + x) as usize] = wall;
                    }
                }
            }
        }
    }
    px
}

/// The picture (32-bit, top-down) the page is drawn into.
struct Canvas {
    surface: Surface,
    w: i32,
    h: i32,
    /// Pixels per unit.
    u: f32,
    /// The picture began as a given one (the home screen).
    based: bool,
    /// How far text may shrink to fit before an ellipsis (a share).
    shrink: f32,
    /// Some list row of this page has a photo: every list row keeps its
    /// room and its height, so the names line up (one without a photo shows
    /// no box, only the room).
    indent: bool,
    /// The rows drawn into: nothing above .0 or from .1 down (the page's
    /// scrolled part, under the title and over the footer).
    clip: (i32, i32),
}

impl Canvas {
    fn new(width: u32, height: u32) -> Canvas {
        let (w, h) = (width.max(1) as i32, height.max(1) as i32);
        Canvas { surface: Surface::new(w, h), w, h, u: w as f32 / UNITS, based: false, shrink: 0.78, indent: false, clip: (0, h) }
    }

    /// The bitmap takes `base`'s pixels (RGBA, w x h).
    fn fill_from(&mut self, base: &[[u8; 4]]) {
        for (i, p) in base.iter().enumerate() {
            let (x, y) = ((i as i32) % self.w, (i as i32) / self.w);
            if let Some(q) = self.at(x, y) {
                q.copy_from_slice(&[p[2], p[1], p[0], 255]);
            }
        }
    }

    fn px(&self, units: f32) -> i32 {
        (units * self.u).round() as i32
    }

    /// The BGRA bytes of pixel (x, y).
    fn at(&mut self, x: i32, y: i32) -> Option<&mut [u8]> {
        if x < 0 || y < self.clip.0 || x >= self.w || y >= self.h || y >= self.clip.1 {
            return None;
        }
        let i = ((y * self.w + x) * 4) as usize;
        self.surface.bytes().get_mut(i..i + 4)
    }

    /// `rgb` laid over pixel (x, y) by `cover` (0..1).
    fn blend(&mut self, x: i32, y: i32, rgb: u32, cover: f32) {
        if cover <= 0.0 {
            return;
        }
        let c = cover.min(1.0);
        if let Some(p) = self.at(x, y) {
            let src = [(rgb & 0xff) as f32, ((rgb >> 8) & 0xff) as f32, ((rgb >> 16) & 0xff) as f32];
            for k in 0..3 {
                p[k] = (f32::from(p[k]) * (1.0 - c) + src[k] * c).round() as u8;
            }
            p[3] = 255;
        }
    }

    /// A rectangle with corners of radius `r` (pixels), smoothed.
    fn round_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, r: f32, rgb: u32) {
        let r = r.min((x1 - x0) as f32 / 2.0).min((y1 - y0) as f32 / 2.0).max(0.0);
        // Square corners: every pixel whole. (The smoothing below gives a
        // corner-less box only half its colour: run 1091, the green bars,
        // the background and the notice box all at half strength.)
        if r < 1.0 {
            for y in y0.max(0)..y1.min(self.h) {
                for x in x0.max(0)..x1.min(self.w) {
                    self.blend(x, y, rgb, 1.0);
                }
            }
            return;
        }
        for y in y0.max(0)..y1.min(self.h) {
            for x in x0.max(0)..x1.min(self.w) {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let cx = fx.clamp(x0 as f32 + r, x1 as f32 - r);
                let cy = fy.clamp(y0 as f32 + r, y1 as f32 - r);
                let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
                self.blend(x, y, rgb, r - d + 0.5);
            }
        }
    }

    /// A ring of `t` pixels along the edge of a rounded rectangle.
    fn round_ring(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, r: f32, t: f32, rgb: u32) {
        for y in y0.max(0)..y1.min(self.h) {
            for x in x0.max(0)..x1.min(self.w) {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let cx = fx.clamp(x0 as f32 + r, x1 as f32 - r);
                let cy = fy.clamp(y0 as f32 + r, y1 as f32 - r);
                let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
                // Inside the outer edge and outside the inner one.
                let outer = r - d + 0.5;
                let inner = d - (r - t) + 0.5;
                self.blend(x, y, rgb, outer.min(inner).min(1.0));
            }
        }
    }

    fn circle(&mut self, cx: f32, cy: f32, r: f32, rgb: u32) {
        let (x0, x1) = ((cx - r - 1.0) as i32, (cx + r + 1.0) as i32);
        let (y0, y1) = ((cy - r - 1.0) as i32, (cy + r + 1.0) as i32);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                self.blend(x, y, rgb, r - d + 0.5);
            }
        }
    }

    fn icon_line(&mut self, (x0, y0): (f32, f32), (x1, y1): (f32, f32), width: f32, rgb: u32) {
        let (left, right) = (x0.min(x1).floor() as i32 - 1, x0.max(x1).ceil() as i32 + 1);
        let (top, bottom) = (y0.min(y1).floor() as i32 - 1, y0.max(y1).ceil() as i32 + 1);
        let (dx, dy) = (x1 - x0, y1 - y0);
        let length = dx * dx + dy * dy;
        for y in top..=bottom {
            for x in left..=right {
                let (px, py) = (x as f32 + 0.5 - x0, y as f32 + 0.5 - y0);
                let t = if length == 0.0 { 0.0 } else { ((px * dx + py * dy) / length).clamp(0.0, 1.0) };
                let d = (px - dx * t).hypot(py - dy * t);
                self.blend(x, y, rgb, width / 2.0 - d + 0.5);
            }
        }
    }

    fn icon_ring(&mut self, cx: f32, cy: f32, r: f32, width: f32, rgb: u32) {
        let (left, right) = ((cx - r - 1.0) as i32, (cx + r + 1.0) as i32);
        let (top, bottom) = ((cy - r - 1.0) as i32, (cy + r + 1.0) as i32);
        for y in top..=bottom {
            for x in left..=right {
                let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
                self.blend(x, y, rgb, width / 2.0 - (d - r).abs() + 0.5);
            }
        }
    }

    /// Small, original line icons: independent of the installed symbol fonts.
    fn category_icon(&mut self, icon: char, x: f32, y: f32, side: f32, rgb: u32) -> bool {
        let p = |a: f32, b: f32| (x + a * side, y + b * side);
        let line = |c: &mut Canvas, a: (f32, f32), b: (f32, f32)| c.icon_line(p(a.0, a.1), p(b.0, b.1), (side * 0.075).max(1.0), rgb);
        let ring = |c: &mut Canvas, a: f32, b: f32, r: f32| { let (x, y) = p(a, b); c.icon_ring(x, y, r * side, (side * 0.075).max(1.0), rgb); };
        let poly = |c: &mut Canvas, points: &[(f32, f32)]| { for pair in points.windows(2) { line(c, pair[0], pair[1]); } };
        match icon {
            '\u{1f697}' | '\u{1f695}' | '\u{1f69a}' => {
                poly(self, &[(0.12, 0.65), (0.12, 0.36), (0.28, 0.36), (0.4, 0.17), (0.73, 0.17), (0.86, 0.39), (0.9, 0.65), (0.12, 0.65)]);
                line(self, (0.3, 0.36), (0.78, 0.36));
                ring(self, 0.28, 0.7, 0.12); ring(self, 0.74, 0.7, 0.12);
                if icon == '\u{1f69a}' { line(self, (0.48, 0.17), (0.48, 0.36)); }
                if icon == '\u{1f695}' { line(self, (0.49, 0.1), (0.65, 0.1)); }
            }
            '\u{1f3cd}' => {
                ring(self, 0.22, 0.68, 0.17); ring(self, 0.78, 0.68, 0.17);
                poly(self, &[(0.22, 0.68), (0.43, 0.32), (0.65, 0.32), (0.78, 0.68)]);
                line(self, (0.43, 0.32), (0.48, 0.18)); line(self, (0.38, 0.18), (0.59, 0.18));
            }
            '\u{1f6a4}' => {
                poly(self, &[(0.1, 0.62), (0.88, 0.62), (0.72, 0.83), (0.27, 0.83), (0.1, 0.62)]);
                line(self, (0.5, 0.1), (0.5, 0.62)); poly(self, &[(0.5, 0.12), (0.78, 0.52), (0.5, 0.52)]);
            }
            '\u{1f681}' => {
                poly(self, &[(0.25, 0.48), (0.61, 0.48), (0.73, 0.65), (0.65, 0.78), (0.27, 0.78), (0.16, 0.63), (0.25, 0.48)]);
                line(self, (0.12, 0.28), (0.88, 0.28)); line(self, (0.5, 0.28), (0.5, 0.48));
                line(self, (0.73, 0.61), (0.9, 0.44)); line(self, (0.35, 0.88), (0.68, 0.88));
            }
            '\u{2708}' => {
                poly(self, &[(0.5, 0.08), (0.63, 0.43), (0.88, 0.65), (0.88, 0.75), (0.6, 0.63), (0.56, 0.88), (0.5, 0.78), (0.44, 0.88), (0.4, 0.63), (0.12, 0.75), (0.12, 0.65), (0.37, 0.43), (0.5, 0.08)]);
            }
            '\u{1f17f}' => {
                poly(self, &[(0.25, 0.85), (0.25, 0.15), (0.6, 0.15), (0.77, 0.3), (0.77, 0.43), (0.6, 0.58), (0.25, 0.58)]);
            }
            '\u{1f3e0}' => {
                poly(self, &[(0.12, 0.48), (0.5, 0.15), (0.88, 0.48)]);
                poly(self, &[(0.22, 0.45), (0.22, 0.85), (0.78, 0.85), (0.78, 0.45)]);
                line(self, (0.45, 0.85), (0.45, 0.59)); line(self, (0.45, 0.59), (0.6, 0.59)); line(self, (0.6, 0.59), (0.6, 0.85));
            }
            '\u{1f3ea}' => {
                poly(self, &[(0.18, 0.35), (0.18, 0.85), (0.82, 0.85), (0.82, 0.35)]);
                poly(self, &[(0.12, 0.35), (0.22, 0.15), (0.78, 0.15), (0.88, 0.35), (0.12, 0.35)]);
                line(self, (0.45, 0.85), (0.45, 0.53)); line(self, (0.45, 0.53), (0.65, 0.53)); line(self, (0.65, 0.53), (0.65, 0.85));
            }
            '\u{1f4bc}' => {
                poly(self, &[(0.15, 0.36), (0.85, 0.36), (0.85, 0.82), (0.15, 0.82), (0.15, 0.36)]);
                poly(self, &[(0.35, 0.36), (0.35, 0.18), (0.65, 0.18), (0.65, 0.36)]);
                line(self, (0.15, 0.56), (0.85, 0.56));
            }
            '\u{1f6e1}' => {
                poly(self, &[(0.5, 0.12), (0.82, 0.26), (0.78, 0.62), (0.5, 0.88), (0.22, 0.62), (0.18, 0.26), (0.5, 0.12)]);
                poly(self, &[(0.33, 0.49), (0.46, 0.62), (0.68, 0.35)]);
            }
            '\u{1f46e}' => {
                poly(self, &[(0.5, 0.12), (0.62, 0.34), (0.86, 0.37), (0.69, 0.55), (0.74, 0.8), (0.5, 0.67), (0.26, 0.8), (0.31, 0.55), (0.14, 0.37), (0.38, 0.34), (0.5, 0.12)]);
            }
            '\u{1f52b}' => {
                poly(self, &[(0.12, 0.3), (0.88, 0.3), (0.88, 0.44), (0.47, 0.44), (0.4, 0.7), (0.25, 0.7), (0.32, 0.44), (0.12, 0.44), (0.12, 0.3)]);
                line(self, (0.55, 0.44), (0.5, 0.62)); line(self, (0.5, 0.62), (0.64, 0.62));
            }
            '\u{1f6e0}' => {
                line(self, (0.2, 0.8), (0.7, 0.3)); ring(self, 0.75, 0.25, 0.15);
                line(self, (0.23, 0.73), (0.36, 0.86)); line(self, (0.36, 0.86), (0.48, 0.74));
            }
            '\u{2695}' => { line(self, (0.5, 0.15), (0.5, 0.85)); line(self, (0.15, 0.5), (0.85, 0.5)); }
            '\u{1f4d0}' => { poly(self, &[(0.18, 0.85), (0.18, 0.15), (0.82, 0.85), (0.18, 0.85)]); line(self, (0.32, 0.7), (0.38, 0.7)); line(self, (0.44, 0.56), (0.5, 0.56)); }
            '\u{1f43e}' => {
                ring(self, 0.22, 0.32, 0.1); ring(self, 0.48, 0.2, 0.1); ring(self, 0.75, 0.32, 0.1);
                poly(self, &[(0.25, 0.74), (0.32, 0.5), (0.5, 0.43), (0.68, 0.5), (0.77, 0.74), (0.63, 0.83), (0.5, 0.73), (0.37, 0.83), (0.25, 0.74)]);
            }
            '\u{1f99c}' => {
                poly(self, &[(0.5, 0.12), (0.8, 0.5), (0.5, 0.88), (0.2, 0.5), (0.5, 0.12)]);
                line(self, (0.5, 0.3), (0.5, 0.7)); line(self, (0.3, 0.5), (0.7, 0.5));
            }
            '\u{1f408}' | '\u{1f415}' => {
                if icon == '\u{1f408}' {
                    poly(self, &[(0.2, 0.18), (0.4, 0.32), (0.6, 0.32), (0.8, 0.18), (0.77, 0.62), (0.5, 0.82), (0.23, 0.62), (0.2, 0.18)]);
                    line(self, (0.12, 0.55), (0.33, 0.6)); line(self, (0.67, 0.6), (0.88, 0.55));
                } else {
                    poly(self, &[(0.25, 0.23), (0.75, 0.23), (0.75, 0.62), (0.5, 0.8), (0.25, 0.62), (0.25, 0.23)]);
                    line(self, (0.25, 0.23), (0.1, 0.52)); line(self, (0.1, 0.52), (0.25, 0.65));
                    line(self, (0.75, 0.23), (0.9, 0.52)); line(self, (0.9, 0.52), (0.75, 0.65));
                }
                line(self, (0.39, 0.51), (0.4, 0.51)); line(self, (0.6, 0.51), (0.61, 0.51));
                line(self, (0.43, 0.66), (0.57, 0.66));
            }
            '\u{1f426}' => {
                poly(self, &[(0.15, 0.72), (0.42, 0.56), (0.48, 0.25), (0.7, 0.16), (0.84, 0.35), (0.7, 0.48), (0.65, 0.72), (0.4, 0.83), (0.15, 0.72)]);
                line(self, (0.72, 0.31), (0.92, 0.31)); line(self, (0.46, 0.69), (0.67, 0.48));
            }
            '\u{1f40d}' => {
                poly(self, &[(0.15, 0.28), (0.35, 0.16), (0.58, 0.28), (0.38, 0.48), (0.6, 0.67), (0.83, 0.53), (0.88, 0.75), (0.65, 0.88), (0.42, 0.72)]);
                line(self, (0.15, 0.28), (0.13, 0.18)); line(self, (0.15, 0.28), (0.22, 0.17));
            }
            '\u{1f6cd}' => {
                poly(self, &[(0.2, 0.35), (0.8, 0.35), (0.72, 0.85), (0.28, 0.85), (0.2, 0.35)]);
                poly(self, &[(0.35, 0.35), (0.35, 0.18), (0.65, 0.18), (0.65, 0.35)]);
            }
            '\u{1f4b0}' => { ring(self, 0.5, 0.5, 0.34); line(self, (0.5, 0.2), (0.5, 0.8)); poly(self, &[(0.65, 0.33), (0.4, 0.33), (0.4, 0.5), (0.6, 0.5), (0.6, 0.67), (0.35, 0.67)]); }
            '\u{1f4cb}' => { poly(self, &[(0.25, 0.2), (0.75, 0.2), (0.75, 0.85), (0.25, 0.85), (0.25, 0.2)]); line(self, (0.38, 0.4), (0.65, 0.4)); line(self, (0.38, 0.58), (0.65, 0.58)); }
            _ => return false,
        }
        true
    }

    fn font(&self, units: f32, weight: i32, face: &str) -> Font {
        Font::new(self.px(units), weight, face)
    }

    // Both row sizing and painting use the same font and pixel width.
    fn wrap_px(&self, text: &str, width: i32, face: &str, units: f32) -> Vec<String> {
        let font = self.font(units, 400, face);
        pandamart_text::wrap(text, width.max(1), &|s| self.measure(&font, s))
    }

    /// The width of `text` in pixels with `font`.
    fn measure(&self, font: &Font, text: &str) -> i32 {
        self.surface.measure(font, text)
    }

    /// `text` with its top left at (x, y), cut with an ellipsis to `max`
    /// pixels wide. `align`: 0 left, 1 centred on x, 2 right-aligned to x.
    fn text(&mut self, x: i32, y: i32, units: f32, weight: i32, face: &str, rgb: u32, text: &str, max: i32, align: u8) {
        if text.is_empty() {
            return;
        }
        // Smaller (down to 78 %, not under 10 units) before cutting with an
        // ellipsis.
        let least = (units * self.shrink).max(10.0);
        let mut units = units;
        let mut font = self.font(units, weight, face);
        while self.measure(&font, text) > max && units - 0.5 >= least {
            units -= 0.5;
            font = self.font(units, weight, face);
        }
        let mut shown = text.to_owned();
        while self.measure(&font, &shown) > max && shown.chars().count() > 1 {
            shown.pop();
            while shown.ends_with(' ') {
                shown.pop();
            }
            if !shown.ends_with('\u{2026}') {
                shown.pop();
                shown.push('\u{2026}');
            }
        }
        let width = self.measure(&font, &shown);
        let x = match align {
            1 => x - width / 2,
            2 => x - width,
            _ => x,
        };
        // (Cut at the scrolled part's edges.)
        self.surface.text(&font, x, y, rgb, &shown, [0, self.clip.0, self.w, self.clip.1]);
    }

    /// The picture at `path` scaled to cover the box, its corners rounded.
    fn picture(&mut self, path: &std::path::Path, x0: i32, y0: i32, x1: i32, y1: i32, r: f32) -> bool {
        let (bw, bh) = ((x1 - x0).max(1) as u32, (y1 - y0).max(1) as u32);
        let Some(img) = scaled(path, bw, bh) else { return false };
        self.paint_photo(&img,x0,y0,x1,y1,r);
        true
    }

    fn paint_photo(&mut self, img: &super::png::Image, x0:i32,y0:i32,x1:i32,y1:i32,r:f32) {
        let bw=img.width;
        for y in y0.max(0)..y1.min(self.h) {
            for x in x0.max(0)..x1.min(self.w) {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let cx = fx.clamp(x0 as f32 + r, x1 as f32 - r);
                let cy = fy.clamp(y0 as f32 + r, y1 as f32 - r);
                // (Square corners: whole, as in `round_rect`; photos were drawn
                // at half strength before, run 1091.)
                let cover = if r < 1.0 { 1.0 } else { r - ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt() + 0.5 };
                let i = ((y - y0) as u32 * bw + (x - x0) as u32) as usize;
                let p = img.pixels[i];
                self.blend(x, y, u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2]), cover * (f32::from(img.alpha[i]) / 255.0));
            }
        }
    }

    #[cfg(test)]
    fn paint(&mut self, page: &Page) {
        let (w, h) = (self.w, self.h);
        if let Some(view) = &page.showroom {
            return pandakea::paint(self, page, view);
        }
        if page.home_icon {
            // The icon as the title's: a round badge with a symbol; the
            // "Y" badge where the title puts its red notice dots. Only the
            // circles are copied (`region`), so what is drawn around them
            // does not show.
            let s = w as f32 / 512.0;
            let (cx, cy, r, _) = home_icon(page, s);
            if !self.based {
                self.round_rect(0, 0, w, h, 0.0, BACKGROUND);
            }
            if page.home_selected {
                // The title's ring: white, a few pixels out (the title's
                // own when the shop is in its grid).
                if !page.game_ring {
                    self.round_ring((cx - r - 7.0 * s) as i32, (cy - r - 7.0 * s) as i32, (cx + r + 7.0 * s) as i32, (cy + r + 7.0 * s) as i32, r + 7.0 * s, 3.0 * s, 0xf6f6f6);
                }
                // The label: a dark pill with the app's name.
                let font = self.font(14.0, 400, "Segoe UI");
                let tw = self.measure(&font, APP_NAME);
                let (lx, ly) = (254.0 * s, 882.0 * s);
                let (pw, ph) = (tw as f32 + 36.0 * s, 38.0 * s);
                let (x0, y0, x1, y1) = ((lx - pw / 2.0) as i32, (ly - ph / 2.0) as i32, (lx + pw / 2.0) as i32, (ly + ph / 2.0) as i32);
                self.round_rect(x0, y0, x1, y1, ph / 2.0, 0x2c3036);
                self.round_ring(x0, y0, x1, y1, ph / 2.0, 1.5 * s, 0x6a6f78);
                self.text(lx as i32, (ly - 12.0 * s) as i32, 14.0, 400, "Segoe UI", 0xf0f0f0, APP_NAME, (pw as i32).max(10), 1);
            }
            // (The badge itself: `panda`, after GDI.)
            if !page.no_badge {
                let (bx, by, br) = (cx + BADGE_AT.0 * s, cy + BADGE_AT.1 * s, BADGE_AT.2 * s);
                self.circle(bx, by, br, 0xf2c230);
                self.text(bx as i32, (by - 10.0 * s) as i32, 13.0, 700, "Segoe UI Semibold", 0x1a1a1a, "Y", (2.0 * br) as i32, 1);
            }
            return;
        }
        if page.banner {
            let (y0, y1) = banner_rows(w as u32, h as u32);
            let (y0, y1) = (y0 as i32, y1 as i32);
            self.round_rect(0, y0, w, y1, 0.0, BACKGROUND);
            let margin = self.px(12.0);
            if let Some(row) = page.rows.first() {
                self.row(row, false, margin, y0 + self.px(8.0), w - margin, y1 - self.px(8.0));
            }
            return;
        }
        self.round_rect(0, 0, w, h, 0.0, BACKGROUND);
        let margin = self.px(MARGIN);
        let root = page.title == APP_NAME && page.title_mark;
        // The header line: the back mark and where it goes, the money on the right.
        let money_w = match &page.money {
            Some(m) => {
                let font = self.font(14.0, 400, SANS);
                let mw = self.measure(&font, m);
                self.text(w - margin, self.px(HEAD_Y), 14.0, 400, SANS, SOFT, m, mw + 4, 2);
                mw
            }
            None => 0,
        };
        if page.back && !root {
            let back = match &page.back_to {
                Some(to) => format!("\u{2039}  {to}"),
                None => "\u{2039}".to_owned(),
            };
            self.text(margin, self.px(HEAD_Y), 14.0, 400, SANS, SOFT, &back, (w - 2 * margin - money_w - self.px(12.0)).max(self.px(30.0)), 0);
        }
        // The kicker (accent) and the title (sans). A long name gets smaller
        // (to 60 %) before it is cut.
        if let Some(k) = &page.kicker {
            // (14 units: at 12 it was hard to read on the tilted phone, run 1089.)
            self.text(margin, self.px(KICK_Y), 14.0, 400, SANS, ACCENT, k, w - 2 * margin, 0);
        }
        let title_x = margin;
        self.shrink = 0.6;
        let title_y = if root { self.px(25.0) } else { self.px(TITLE_Y) };
        self.text(title_x, title_y, TITLE_SIZE, 700, SANS, TEXT, &page.title, w - margin - title_x, 0);
        self.shrink = 0.78;
        let mut y = if root { self.px(61.0) } else { self.px(TITLE_Y + TITLE_SIZE + 12.0) };
        // The tabs: plain words, the chosen one white over an accent line; LB
        // and RB faint at the ends.
        if !page.tabs.is_empty() {
            let row_h = self.px(28.0);
            let top = y - self.px(4.0);
            let hint = self.px(14.0);
            self.text(self.px(4.0), top + self.px(8.0), 8.5, 400, SANS, DIM, "LB", hint, 0);
            self.text(w - self.px(4.0), top + self.px(8.0), 8.5, 400, SANS, DIM, "RB", hint, 2);
            let (x0, x1) = (self.px(18.0), w - self.px(18.0));
            let gap = self.px(12.0);
            let window = tab_window(page.tabs.len(), page.tab);
            let mut size = 17.0;
            let mut widths: Vec<i32>;
            let icon_size = self.px(13.0);
            let icon_gap = self.px(5.0);
            let icon = |i: usize| page.tab_icons.get(i).copied().filter(|&c| c != ' ');
            loop {
                let font = self.font(size, 400, SANS);
                widths = page.tabs[window.clone()].iter().enumerate().map(|(n, t)| self.measure(&font, t) + if icon(window.start + n).is_some() { icon_size + icon_gap } else { 0 }).collect();
                let used: i32 = widths.iter().sum::<i32>() + gap * (widths.len() as i32 - 1);
                if used <= x1 - x0 || size <= 8.0 {
                    break;
                }
                size -= 0.5;
            }
            let spare = ((x1 - x0) - widths.iter().sum::<i32>()).max(0) / widths.len() as i32;
            let mut x = x0;
            for (n, (i, name)) in page.tabs.iter().enumerate().skip(window.start).take(window.len()).enumerate() {
                let cell = widths[n] + spare;
                let cx = x + cell / 2;
                let chosen = i == page.tab;
                let colour = if chosen { TEXT } else { DIM };
                if let Some(icon) = icon(i) {
                    let ix = cx - widths[n] / 2;
                    self.category_icon(icon, ix as f32, (top + self.px(8.0)) as f32, icon_size as f32, colour);
                }
                let text_x = cx + if icon(i).is_some() { (icon_size + icon_gap) / 2 } else { 0 };
                self.text(text_x, top + self.px(14.0 - size * 0.55), size, if chosen { 700 } else { 400 }, SANS, colour, name, cell + gap, 1);
                if chosen {
                    self.round_rect(cx - widths[n] / 2, top + row_h - self.px(2.5), cx + widths[n] / 2, top + row_h, 0.0, ACCENT);
                }
                x += cell;
            }
            self.hairline(0, w, top + row_h);
            y = top + row_h + self.px(4.0);
        }
        // Under the title the page scrolls as one: the photo (or the line
        // saying there is none), the rows and the inside photo. It moves so
        // the chosen row is in view with a little of the next one; what goes
        // on past an edge fades there. (Run 1091: whole rows skipped hid a
        // long text and the rows under the chosen button with no sign.)
        let top = y;
        // (A clear gap over the footer: run 1092, a faded row ran into it.)
        let bottom = h - self.px(if page.footer.is_some() { 44.0 } else if page.page_size > 0 { 32.0 } else { 10.0 });
        let room = bottom - top;
        let ph = (w as f32 * 0.5) as i32;
        let start = if page.page_size > 0 { page.chosen.unwrap_or(0) / page.page_size * page.page_size } else { 0 };
        let end = if page.page_size > 0 { start.saturating_add(page.page_size).min(page.rows.len()) } else { page.rows.len() };
        let rows = &page.rows[start.min(page.rows.len())..end];
        let chosen = page.chosen.and_then(|i| i.checked_sub(start)).filter(|&i| i < rows.len());
        let photo = page.picture.as_ref();
        let photo = photo.filter(|p| scaled(p, w as u32, ph as u32).is_some());
        let lead = if photo.is_some() {
            ph + self.px(10.0)
        } else if page.no_picture.is_some() {
            ph + self.px(10.0)
        } else {
            0
        };
        self.indent = rows.iter().any(|r| r.kind == RowKind::Item && (r.thumb.is_some() || r.icon.is_some()));
        let heights: Vec<i32> = rows.iter().map(|r| self.row_height(r, w - 2 * margin)).collect();
        let rows_h: i32 = heights.iter().sum();
        // The inside photo under the rows: in view when it fits, else when the
        // last button is chosen (the page scrolls to its end).
        let inside = if page.gallery { None } else { page.picture2.as_ref().filter(|p| scaled(p, w as u32, ph as u32).is_some()) };
        let last_button = rows.iter().rposition(|r| r.kind == RowKind::Button);
        let content = lead + rows_h + inside.map_or(0, |_| self.px(8.0) + ph);
        let mut off = 0;
        if content > room {
            if let Some(c) = chosen {
                let row_top = lead + heights[..c].iter().sum::<i32>();
                let after = heights.get(c + 1).map_or(0, |v| (v / 2).min(self.px(30.0)));
                off = (row_top + heights[c] + after - room).clamp(0, content - room).min(row_top);
                if inside.is_some() && Some(c) == last_button {
                    off = content - room;
                }
                // A list starts at a whole row (no cut photo under the title,
                // run 1092); a text may start part way.
                let mut at = lead;
                for (i, rh) in heights.iter().enumerate() {
                    if off > at && off < at + rh {
                        if rows[i].kind == RowKind::Item {
                            off = (at + rh).min(row_top);
                        }
                        break;
                    }
                    at += rh;
                }
            }
        }
        self.clip = (top, bottom);
        let mut y = top - off;
        if let Some(path) = photo {
            self.round_rect(0, y, w, y + ph, 0.0, BADGE);
            self.picture(path, 0, y, w, y + ph, 0.0);
            if page.gallery {
                let label = format!("{}/{}  {}", page.gallery_index + 1, page.gallery_count.max(2), page.gallery_label.as_deref().unwrap_or(if page.gallery_index == 1 { "Inside" } else { "Exterior" }));
                self.round_rect(margin, y + ph - self.px(25.0), w - margin, y + ph - self.px(3.0), self.px(4.0) as f32, BACKGROUND);
                self.text(margin + self.px(7.0), y + ph - self.px(22.0), 13.0, 400, SANS, TEXT, "<", self.px(18.0), 0);
                self.text(w / 2, y + ph - self.px(22.0), 13.0, 400, SANS, TEXT, &label, w - 2 * margin - self.px(42.0), 1);
                self.text(w - margin - self.px(7.0), y + ph - self.px(22.0), 13.0, 400, SANS, TEXT, ">", self.px(18.0), 2);
            }
        } else if let Some(none) = &page.no_picture {
            // The photo's place, plain, saying there is none (the page keeps
            // its siblings' shape).
            self.round_rect(0, y, w, y + ph, 0.0, BADGE);
            self.text(w / 2, y + ph / 2 - self.px(10.0), 15.0, 400, SANS, DIM, none, w - 2 * margin, 1);
        }
        y += lead;
        let mut last_hair = None;
        for (i, row) in rows.iter().enumerate() {
            let rh = heights[i];
            if y + rh > top && y < bottom {
                self.row(row, chosen == Some(i), margin, y, w - margin, y + rh);
            }
            last_hair = matches!(row.kind, RowKind::State | RowKind::Bar).then_some(y + rh);
            y += rh;
        }
        // A closing hairline under the last row of a list or of facts.
        if let Some(yh) = last_hair.filter(|&yh| yh == y) {
            self.hairline(margin, w - margin, yh);
        }
        // The second photo (a home's inside) under the rows.
        if let Some(path) = inside {
            let y0 = y + self.px(8.0);
            if self.picture(path, 0, y0, w, y0 + ph, 0.0) {
                self.text(margin, y0 + self.px(6.0), 12.0, 400, SANS, TEXT, &pandamart_text::tr("Inside"), w / 2, 0);
            }
        }
        // The fades: above when scrolled, below when more follows.
        let fade = self.px(20.0).max(1);
        if off > 0 {
            for k in 0..fade {
                for x in 0..w {
                    self.blend(x, top + k, BACKGROUND, 1.0 - k as f32 / fade as f32);
                }
            }
        }
        if top - off + content > bottom {
            for k in 0..fade {
                for x in 0..w {
                    self.blend(x, bottom - 1 - k, BACKGROUND, 1.0 - k as f32 / fade as f32);
                }
            }
        }
        self.clip = (0, h);
        if page.page_size > 0 && page.rows.len() > 1 {
            let pages = page.rows.len().div_ceil(page.page_size);
            let at = start / page.page_size + 1;
            let label = pandamart_text::tr_args("Page {0}/{1}", &[&at.to_string(), &pages.to_string()]);
            self.text(margin, h - self.px(23.0), 13.0, 400, SANS, SOFT, &label, w - 2 * margin, 0);
        }
        if let Some(footer) = &page.footer {
            // Two lines at most, 14 units (at 12 it was hard to read on the
            // tilted phone, run 1089).
            let lines = self.wrap_px(footer, w - 2 * margin, SANS, 14.0);
            let n = lines.len().min(2) as f32;
            for (i, line) in lines.iter().take(2).enumerate() {
                self.text(margin, h - self.px(10.0 + 18.0 * (n - i as f32)), 14.0, 400, SANS, 0x9aa0aa, line, w - 2 * margin, 0);
            }
        }
        if let Some(notice) = &page.notice {
            // A plain box over the top of the page, as the phone's own notices.
            let (x0, x1) = (self.px(10.0), w - self.px(10.0));
            let lines = self.wrap_px(notice, x1 - x0 - self.px(24.0), SANS, 14.0);
            let nh = self.px(22.0 + 19.0 * lines.len().min(4) as f32);
            // (Under the title, so the page's name stays readable.)
            let y0 = self.px(TITLE_Y + TITLE_SIZE + 10.0);
            self.round_rect(x0, y0, x1, y0 + nh, self.px(6.0) as f32, NOTICE);
            let edge = if page.notice_refused { 0xd9a441 } else { 0x6a6f78 };
            self.round_ring(x0, y0, x1, y0 + nh, self.px(6.0) as f32, self.px(1.0).max(1) as f32, edge);
            for (n, line) in lines.iter().take(4).enumerate() {
                self.text(x0 + self.px(12.0), y0 + self.px(10.0 + 19.0 * n as f32), 14.0, 400, SANS, TEXT, line, x1 - x0 - self.px(24.0), 0);
            }
        }
    }

    /// A 1-pixel line across from x0 to x1 at y: white at [`HAIR`].
    fn hairline(&mut self, x0: i32, x1: i32, y: i32) {
        for x in x0.max(0)..x1.min(self.w) {
            self.blend(x, y, 0xffffff, HAIR);
        }
    }

    fn row_height(&self, row: &Row, width: i32) -> i32 {
        match row.kind {
            RowKind::Header => self.px(26.0),
            RowKind::Note => {
                let lines = self.wrap_px(row.detail.as_deref().unwrap_or(""), width, SANS, 15.0).len().max(1) as f32;
                self.px(14.0 + 21.0 * lines + if row.label.is_empty() { 0.0 } else { 24.0 })
            }
            RowKind::Button if row.detail.is_some() => {
                let lines = self.wrap_px(row.detail.as_deref().unwrap_or(""), width - 2 * self.px(14.0), SANS, 13.0).len() as f32;
                self.px(30.0 + 24.0 + 18.0 * lines)
            }
            RowKind::Button => self.px(50.0),
            RowKind::Bar => self.px(44.0),
            RowKind::State => self.px(32.0),
            RowKind::Item if self.indent || row.thumb.is_some() || row.detail.is_some() => self.px(48.0),
            RowKind::Item => self.px(40.0),
        }
    }

    /// Money and counts right-aligned at `right`, the label's room left of it.
    fn value_right(&mut self, right: i32, ty: i32, size: f32, rgb: u32, value: &str) -> i32 {
        let font = self.font(size, 400, SANS);
        let vw = self.measure(&font, value);
        self.text(right, ty, size, 400, SANS, rgb, value, vw + 4, 2);
        right - vw - self.px(12.0)
    }

    fn row(&mut self, row: &Row, chosen: bool, x0: i32, y0: i32, x1: i32, y1: i32) {
        match row.kind {
            RowKind::Header => {
                self.text(x0, y0 + self.px(9.0), 12.0, 400, SANS, DIM, &row.label, x1 - x0, 0);
                return;
            }
            RowKind::State => {
                self.hairline(x0, x1, y0);
                let ty = (y0 + y1) / 2 - self.px(10.0);
                let right = match &row.value {
                    Some(v) => self.value_right(x1, ty, 14.5, VALUE, v),
                    None => x1,
                };
                self.text(x0, ty, 14.5, 400, SANS, SOFT, &row.label, (right - x0).max(self.px(40.0)), 0);
                return;
            }
            RowKind::Bar => {
                self.hairline(x0, x1, y0);
                let ty = y0 + self.px(7.0);
                let right = match &row.value {
                    Some(v) => self.value_right(x1, ty, 14.0, VALUE, v),
                    None => x1,
                };
                self.text(x0, ty, 14.0, 400, SANS, SOFT, &row.label, (right - x0).max(self.px(40.0)), 0);
                let (by0, by1) = (y0 + self.px(32.0), y0 + self.px(35.0));
                self.round_rect(x0, by0, x1, by1, 0.0, BADGE);
                let fx = x0 + ((x1 - x0) as f32 * row.fill.clamp(0.0, 1.0)).round() as i32;
                if fx > x0 {
                    self.round_rect(x0, by0, fx, by1, 0.0, FILL);
                }
                return;
            }
            RowKind::Note => {
                // The sales line (a heading above it when it has one).
                let mut ty = y0 + self.px(8.0);
                if !row.label.is_empty() {
                    self.text(x0, ty, 12.0, 400, SANS, DIM, &row.label, x1 - x0, 0);
                    ty += self.px(24.0);
                }
                for line in self.wrap_px(row.detail.as_deref().unwrap_or(""), x1 - x0, SANS, 15.0) {
                    self.text(x0, ty, 15.0, 400, SANS, PITCH, &line, x1 - x0, 0);
                    ty += self.px(21.0);
                }
                return;
            }
            RowKind::Button => {
                // An action: a rounded box; the chosen one is the accent bar
                // (dark text, label left, price right).
                let (bx0, by0, bx1, by1) = (x0, y0 + self.px(5.0), x1, y1 - self.px(5.0));
                let (fg, sub) = if chosen {
                    self.round_rect(bx0, by0, bx1, by1, self.px(6.0) as f32, ACCENT);
                    (ON_ACCENT, ON_ACCENT)
                } else {
                    self.round_rect(bx0, by0, bx1, by1, self.px(6.0) as f32, CARD);
                    self.round_ring(bx0, by0, bx1, by1, self.px(6.0) as f32, self.px(1.0).max(1) as f32, 0x515761);
                    (if row.disabled { DIM } else { VALUE }, SOFT)
                };
                let pad = self.px(14.0);
                let tall = row.detail.is_some();
                let ty = if tall { by0 + self.px(9.0) } else { (by0 + by1) / 2 - self.px(11.0) };
                let right = match &row.value {
                    Some(v) => {
                        let font = self.font(17.0, if chosen { 700 } else { 400 }, SANS);
                        let vw = self.measure(&font, v);
                        self.text(bx1 - pad, ty, 17.0, if chosen { 700 } else { 400 }, SANS, fg, v, vw + 4, 2);
                        bx1 - pad - vw - self.px(12.0)
                    }
                    None => bx1 - pad,
                };
                self.text(bx0 + pad, ty, 17.0, if chosen { 700 } else { 400 }, SANS, fg, &row.label, (right - bx0 - pad).max(self.px(40.0)), 0);
                if let Some(detail) = &row.detail {
                    let mut ly = by0 + self.px(32.0);
                    for line in self.wrap_px(detail, bx1 - bx0 - 2 * pad, SANS, 13.0) {
                        self.text(bx0 + pad, ly, 13.0, 400, SANS, sub, &line, bx1 - bx0 - 2 * pad, 0);
                        ly += self.px(18.0);
                    }
                }
                return;
            }
            RowKind::Item => {}
        }
        // List rows are separate dark cards, with a white focus edge.
        let (cx0, cx1) = (x0 - self.px(5.0), x1 + self.px(5.0));
        self.round_rect(cx0, y0 + self.px(3.0), cx1, y1 - self.px(3.0), self.px(7.0) as f32, CARD);
        if chosen {
            let (cy0, cy1) = (y0 + self.px(3.0), y1 - self.px(3.0));
            self.round_ring(cx0 - self.px(3.0), cy0 - self.px(3.0), cx1 + self.px(3.0), cy1 + self.px(3.0),
                self.px(10.0) as f32, self.px(1.5).max(1) as f32, 0xd7d7dc);
        }
        let mut tx = x0;
        if let Some(path) = &row.thumb {
            let side = (y1 - y0) - 2 * self.px(8.0);
            let ty = y0 + self.px(8.0);
            self.round_rect(tx, ty, tx + side, ty + side, self.px(4.0) as f32, BADGE);
            self.picture(path, tx, ty, tx + side, ty + side, self.px(4.0) as f32);
            if let Some(icon) = row.icon {
                let badge = self.px(18.0);
                let (bx, by) = (tx + side - badge / 2, ty + side - badge / 2);
                self.circle(bx as f32, by as f32, badge as f32 / 2.0, BACKGROUND);
                self.category_icon(icon, (bx - badge / 3) as f32, (by - badge / 3) as f32, (badge * 2 / 3) as f32, TEXT);
            }
            tx += side + self.px(12.0);
        } else if let Some(icon) = row.icon {
            let side = (y1 - y0) - 2 * self.px(8.0);
            let ty = y0 + self.px(8.0);
            self.round_rect(tx, ty, tx + side, ty + side, self.px(4.0) as f32, BADGE);
            let inset = self.px(5.0);
            self.category_icon(icon, (tx + inset) as f32, (ty + inset) as f32, (side - 2 * inset) as f32, if chosen { TEXT } else { SOFT });
            tx += side + self.px(12.0);
        } else if self.indent {
            tx += (y1 - y0) - 2 * self.px(8.0) + self.px(12.0);
        }
        let name_rgb = if row.disabled { DIM } else if chosen { TEXT } else { 0xd2d6dc };
        let two = row.detail.is_some();
        let ty = if two { y0 + self.px(7.0) } else { (y0 + y1) / 2 - self.px(12.0) };
        let mut right = x1;
        if let Some(value) = &row.value {
            right = self.value_right(x1, ty + self.px(2.0), 14.5, if chosen { TEXT } else { VALUE }, value);
        } else if row.more {
            self.text(x1, (y0 + y1) / 2 - self.px(14.0), 22.0, 400, SANS, DIM, "\u{203a}", self.px(20.0), 2);
            right = x1 - self.px(18.0);
        }
        let mut label_max = (right - tx).max(self.px(40.0));
        // A word beside the name ("Yours"), faint, takes its room first.
        if let Some(tag) = &row.tag {
            let font = self.font(12.5, 400, SANS);
            let tw = self.measure(&font, tag);
            label_max = (label_max - tw - self.px(10.0)).max(self.px(40.0));
            self.text(right, ty + self.px(4.0), 12.5, 400, SANS, DIM, tag, tw + 4, 2);
        }
        // A long name gets smaller (to 66 %) before it is cut.
        self.shrink = 0.66;
        self.text(tx, ty, 16.5, if chosen { 700 } else { 400 }, SANS, name_rgb, &row.label, label_max, 0);
        self.shrink = 0.78;
        if let Some(detail) = &row.detail {
            self.text(tx, y0 + self.px(29.0), 12.5, 400, SANS, if chosen { SOFT } else { DIM }, detail, (x1 - tx).max(self.px(40.0)), 0);
        }
    }

    /// The picture as RGBA, every pixel opaque.
    fn pixels(&mut self) -> Vec<[u8; 4]> {
        self.surface.flush();
        let n = (self.w * self.h) as usize;
        let mut out: Vec<[u8; 4]> = self.surface.bytes().chunks_exact(4).map(|p| [p[2], p[1], p[0], 255]).collect();
        out.resize(n, [0, 0, 0, 255]);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes RGBA pixels as an RGB PNG (for looking at a page by eye).
    fn write_png(path: &std::path::Path, w: u32, h: u32, px: &[[u8; 4]]) {
        std::fs::write(path, super::super::png::encode(w, h, px, false)).unwrap();
    }

    #[test]
    fn browsing_past_four_hundred_photos_keeps_recent_visible_sizes() {
        let mut cache = PhotoCache::default();
        let key = |id| (Source::Furniture(id), 105, 61);
        let large = (Source::Furniture(0), 480, 270);
        let visible = std::sync::Arc::new(super::super::png::Image { width: 1, height: 1, pixels: vec![[0; 3]], alpha: vec![255] });
        cache.put(key(0), Some(visible.clone()));
        for id in 1..400 { cache.put(key(id), None); }
        assert!(cache.get(&key(0)).unwrap().is_some());
        cache.put(large.clone(), None);
        cache.put(large.clone(), None);
        cache.put(key(400), None);
        assert_eq!(cache.entries.len(), PhotoCache::LIMIT);
        assert!(std::sync::Arc::ptr_eq(&cache.get(&key(0)).unwrap().unwrap(), &visible));
        assert!(cache.get(&key(1)).is_none() && cache.get(&key(2)).is_none());
        assert!(matches!(cache.get(&large), Some(None)));
        assert!(matches!(cache.get(&key(3)), Some(None)));
    }

    #[test]
    fn native_badge_is_a_transparent_rgba_png() {
        let png = panda_icon_png();
        assert_eq!(png[25], 6);
        let image = super::super::png::decode(png).unwrap();
        assert_eq!((image.width, image.height), (128, 128));
        assert_eq!(image.pixels[64 * 128 + 64], [248, 248, 246]);
        let mut pixels = [[0; 4]; 16 * 16];
        panda(&mut pixels, 16, 16, (8.0, 8.0), (8.0, 8.0), 0x3fae6a);
        assert_eq!(pixels[0][3], 0);
        assert_eq!(pixels[8 * 16 + 8][3], 255);
        assert!(pixels.iter().any(|p| (1..255).contains(&p[3])));
        if let Some(dir) = std::env::var_os("LARP_PHONE_PAGE_OUT") {
            std::fs::write(std::path::PathBuf::from(dir).join("pandamart-icon.png"), png).unwrap();
        }
    }

    #[test]
    fn scaled_catalog_photos_keep_alpha_without_blending_transparent_colors() {
        let root = std::env::temp_dir().join(format!("pandamart-scaled-alpha-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("photo.png");
        std::fs::write(&file, super::super::png::encode(2, 1, &[[255, 0, 0, 0], [0, 255, 0, 255]], true)).unwrap();
        let image = scaled(&file, 1, 1).unwrap();
        assert_eq!(image.pixels, [[0, 255, 0]]);
        assert_eq!(image.alpha, [127]);
        assert_eq!(image.rgba(), [0, 255, 0, 127]);
        let mut canvas = Canvas::new(1, 1);
        canvas.fill_from(&[[0, 0, 255, 255]]);
        canvas.paint_photo(&image, 0, 0, 1, 1, 0.0);
        assert_eq!(canvas.surface.bytes(), [128, 127, 0, 255]);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn stock_cards_keep_a_white_focus_edge_and_accent_actions() {
        let row = Row::item(None, "Cars");
        let button = Row::of(RowKind::Button, None, "Buy");
        for chosen in [false, true] {
            let mut c = Canvas::new(320, 640);
            c.row(&row, chosen, 20, 100, 300, 150);
            c.row(&button, chosen, 20, 200, 300, 250);
            let px = c.pixels();
            assert_eq!(px[125 * 320 + 12], if chosen { [0xd7, 0xd7, 0xdc, 255] } else { [0, 0, 0, 255] });
            assert_eq!(px[125 * 320 + 200], [0x10, 0x12, 0x17, 255]);
            assert_eq!(px[125 * 320 + 25], [0x10, 0x12, 0x17, 255]);
            assert_eq!(px[215 * 320 + 160], if chosen { [0xeb, 0x42, 0x7c, 255] } else { [0x10, 0x12, 0x17, 255] });
        }
    }

    #[test]
    fn tab_window_keeps_three_readable_names_and_the_active_tab() {
        assert_eq!(tab_window(8, 0), 0..3);
        assert_eq!(tab_window(8, 1), 0..3);
        assert_eq!(tab_window(8, 4), 3..6);
        assert_eq!(tab_window(8, 7), 5..8);
        assert_eq!(tab_window(2, 1), 0..2);
        assert_eq!(tab_window(0, 0), 0..0);
    }

    #[test]
    fn catalogue_thumbnails_and_detail_pictures_remain_visible() {
        let dir = std::env::temp_dir().join(format!("pandamart-phone-photo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("photo.png");
        std::fs::write(&file, super::super::png::encode(4, 4, &[[255, 40, 90, 255]; 16], false)).unwrap();
        let row = Row { thumb: Some(file.clone()), ..Row::item(None, "Cars") };
        let mut c = Canvas::new(320, 640);
        c.row(&row, true, 20, 100, 300, 150);
        let px = c.pixels();
        assert_eq!(px[125 * 320 + 35], [255, 40, 90, 255]);
        let page = Page { title: "Cars".into(), picture: Some(file), ..Page::default() };
        let px = draw(&page, 320, 640);
        assert_eq!(px[180 * 320 + 150], [255, 40, 90, 255]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn category_icons_draw_without_fonts_and_can_overlay_a_photo() {
        let mut c = Canvas::new(160, 160);
        assert!(c.category_icon('\u{1f3e0}', 20.0, 20.0, 40.0, 0xffffff));
        assert!(c.category_icon('\u{1f697}', 80.0, 20.0, 40.0, 0xffffff));
        assert!(!c.category_icon('?', 20.0, 80.0, 40.0, 0xffffff));
        let px = c.pixels();
        assert!((20..60).any(|y| (20..60).any(|x| px[y * 160 + x][0] > 100)));
        assert!((20..60).any(|y| (80..120).any(|x| px[y * 160 + x][0] > 100)));
        assert!((80..120).all(|y| (20..60).all(|x| px[y * 160 + x] == [0, 0, 0, 255])));
        let row = Row { icon: Some('\u{1f3e0}'), ..Row::item(None, "Homes") };
        let mut c = Canvas::new(320, 160);
        c.row(&row, false, 20, 20, 300, 70);
        let px = c.pixels();
        assert!((30..60).any(|y| (25..50).any(|x| px[y * 320 + x][0] > 100)));
        let dir = std::env::temp_dir().join(format!("pandamart-icon-photo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("photo.png");
        std::fs::write(&file, super::super::png::encode(4, 4, &[[255, 40, 90, 255]; 16], false)).unwrap();
        let row = Row { thumb: Some(file), ..row };
        let mut c = Canvas::new(320, 160);
        c.row(&row, false, 20, 20, 300, 70);
        let px = c.pixels();
        assert_eq!(px[35 * 320 + 25], [255, 40, 90, 255]);
        assert!((47..60).any(|y| (39..52).any(|x| px[y * 320 + x][1] > 150)));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn category_icon_atlas_is_transparent_and_contains_every_native_glyph() {
        let (w, h, pixels) = category_icon_atlas().unwrap();
        assert_eq!((*w, *h), (512, 256));
        assert_eq!(pixels.len(), 512 * 256 * 4);
        assert_eq!(&pixels[..4], &[0; 4]);
        for (index, &icon) in CATEGORY_ICONS.iter().enumerate() {
            assert_eq!(category_icon_index(icon), Some(index));
            let x = index % 8 * 64;
            let y = index / 8 * 64;
            let mut found = false;
            for dy in 0..64 {
                for dx in 0..64 {
                    let p = &pixels[((y + dy) * 512 + x + dx) * 4..][..4];
                    if p[3] > 0 { assert_eq!(&p[..3], &[255; 3]); found = true; }
                }
            }
            assert!(found, "missing category icon {icon}");
        }
        assert_eq!(category_icon_index('?'), None);
    }

    /// `LARP_PHONE_PAGE_OUT=<folder>`: the private broker look's page kinds
    /// (a long page scrolled, a page with no photo, a notice) drawn flat.
    #[test]
    fn broker_pages() {
        let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT") else { return };
        let out = std::path::PathBuf::from(out);
        let pictures = std::env::var_os("LARP_SHOP_PICTURES").map(std::path::PathBuf::from).unwrap_or_default();
        let about = "A ship for the client who finds islands confining. A 300 m cruise ship with a captain. Choose a place on this page and he sails her there, or drive her yourself from the helm. When she is stopped you can walk her top deck. A few steps from the helm, hold Y to go below: the cabins, deck 4, the sun deck, the pool deck and the helipad. She waits in open water south of Fisher Island.";
        let mut rows = vec![Row { detail: Some(about.into()), ..Row::of(RowKind::Note, None, "") }];
        rows.push(Row { value: Some("Yours".into()), ..Row::of(RowKind::State, None, "Status") });
        rows.push(Row::of(RowKind::Button, None, "Go aboard"));
        for d in ["Sail south of Fisher Island", "Sail to the open sea", "Sail east of Fisher Island", "Sail to Dalton Island", "Sail to the Keys", "Sail to Port Vice City harbour"] {
            rows.push(Row::of(RowKind::Button, None, d));
        }
        rows.push(Row { value: Some("$400,000".into()), ..Row::of(RowKind::Button, None, "Buy owner's terrace") });
        let ship = Page {
            title: "Cruise ship".into(),
            back: true,
            back_to: Some("Boats".into()),
            kicker: Some("Listing 2 of 8 \u{b7} Boats".into()),
            money: Some("$974,478,359".into()),
            footer: Some("PandaMart Private Clients. Discretion is included in the price.".into()),
            picture: Some(pictures.join("vehicles").join("207709b7.png")),
            chosen: Some(2),
            rows: rows.clone(),
            ..Page::default()
        };
        for (name, chosen) in [("ship-top", 2), ("ship-mid", 5), ("ship-end", rows.len() - 1)] {
            let px = draw(&Page { chosen: Some(chosen), ..ship.clone() }, 512, 1024);
            write_png(&out.join(format!("broker-{name}.png")), 512, 1024, &px);
        }
        let sub = Page {
            title: "Submersible".into(),
            back: true,
            back_to: Some("Boats".into()),
            kicker: Some("Listing 7 of 8 \u{b7} Boats".into()),
            money: Some("$974,478,359".into()),
            footer: Some("PandaMart Private Clients. Discretion is included in the price.".into()),
            no_picture: Some("No photograph on file.".into()),
            chosen: Some(1),
            rows: vec![
                Row { detail: Some("The sea keeps no records. Neither do we. A boat. It parks in a free spot in one of your garages and shows in My Vehicles at once.".into()), ..Row::of(RowKind::Note, None, "") },
                Row { value: Some("$5,250,000".into()), ..Row::of(RowKind::Button, None, "Buy") },
            ],
            notice: Some("Not enough money. You are $25,865,316 short.".into()),
            notice_refused: true,
            ..Page::default()
        };
        let px = draw(&sub, 512, 1024);
        write_png(&out.join("broker-nophoto-refused.png"), 512, 1024, &px);
        // A tab with one group: its photo and the tab's line.
        let tab = Page {
            title: "PandaMart".into(),
            title_mark: true,
            back: true,
            back_to: Some("Phone".into()),
            kicker: Some("Private Clients".into()),
            money: Some("$976,846,268".into()),
            footer: Some("PandaMart Private Clients. Discretion is included in the price.".into()),
            tabs: ["Vehicles", "Homes", "Businesses", "Drugs", "Bribes", "Guards"].iter().map(|s| s.to_string()).collect(),
            tab: 2,
            picture: Some(pictures.join("buildings").join("5c9c70e7.png")),
            chosen: Some(0),
            rows: vec![
                Row { detail: Some("7 listed. Every one of them legitimate.".into()), more: true, thumb: Some(pictures.join("buildings").join("5c9c70e7.png")), ..Row::item(None, "Businesses") },
                Row { detail: Some("Premises with steady takings. Hold Y at the door of one you own to collect them. Owning one opens the Drugs tab.".into()), ..Row::of(RowKind::Note, None, "") },
            ],
            ..Page::default()
        };
        let px = draw(&tab, 512, 1024);
        write_png(&out.join("broker-tab-one-group.png"), 512, 1024, &px);
        // A home with its inside photo, the last button chosen.
        let home = Page {
            title: "Watson Bay House".into(),
            back: true,
            back_to: Some("Homes".into()),
            kicker: Some("Listing 9 of 9 \u{b7} Homes".into()),
            money: Some("$976,846,268".into()),
            footer: Some("PandaMart Private Clients. Discretion is included in the price.".into()),
            picture: Some(pictures.join("buildings").join("85e736e9.png")),
            picture2: Some(pictures.join("buildings").join("85e736e9-inside.png")),
            chosen: Some(3),
            rows: vec![
                Row { detail: Some("A quiet street. It stays quiet. A home with its own map blip. Hold Y at its door to go in. This home is yours.".into()), ..Row::of(RowKind::Note, None, "") },
                Row { value: Some("Unavailable for comment".into()), ..Row::of(RowKind::State, None, "Previous owner") },
                Row::of(RowKind::Button, None, "Make it your main home"),
                Row { value: Some("2 of 3 installed".into()), ..Row::of(RowKind::Button, None, "Customize") },
            ],
            ..Page::default()
        };
        let px = draw(&home, 512, 1024);
        write_png(&out.join("broker-home-inside.png"), 512, 1024, &px);
    }

    /// `LARP_PHONE_PAGE_OUT=<folder>`: sample pages drawn to PNG files.
    #[test]
    fn sample_pages() {
        let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT") else { return };
        let out = std::path::PathBuf::from(out);
        let pictures = std::env::var_os("LARP_SHOP_PICTURES").map(std::path::PathBuf::from).unwrap_or_default();
        let groups = [("Cars", '\u{1F697}', 98), ("Motorcycles & bicycles", '\u{1F3CD}', 16), ("Boats", '\u{1F6A4}', 5), ("Garages", '\u{1F17F}', 21), ("Homes", '\u{1F3E0}', 9)];
        let mut rows: Vec<Row> = groups.iter().map(|(n, i, c)| Row { detail: Some(format!("{c} for sale")), more: true, ..Row::item(Some(*i), *n) }).collect();
        rows.push(Row { detail: Some("A changes it".into()), value: Some("Game's price".into()), ..Row::item(Some('\u{1F4B0}'), "Price") });
        let home = Page { title: "PandaMart".into(), title_mark: true, back: true, chosen: Some(1), money: Some("$1,234,567".into()), rows, ..Page::default() };
        let cars = ["Banshee", "Buffalo", "Carbonizzare", "Cheetah Classic", "Comet S2", "Coquette", "Dominator", "Elegy", "Emerus", "Sultan", "Tempesta"];
        let list = Page {
            title: "Cars".into(),
            back: true,
            chosen: Some(9),
            rows: cars.iter().enumerate().map(|(i, c)| Row { value: Some(format!("${},{:03}", 5 + i * 3, (i * 250) % 1000)), tag: (i == 3).then(|| "Owned".to_owned()), thumb: Some(pictures.join("vehicles").join(["207709b7.png", "66a60ae5.png", "10b20896.png"][i % 3])), ..Row::item(None, *c) }).collect(),
            money: Some("$1,234,567".into()),
            footer: Some("10 / 98".into()),
            ..Page::default()
        };
        let item = Page {
            title: "Sultan".into(),
            back: true,
            chosen: Some(1),
            rows: vec![
                Row { detail: Some("Car. Parked in a free spot of a garage you own; it is in My Vehicles at once and can be requested.".into()), value: Some("$5,400".into()), ..Row::of(RowKind::Note, None, "Cars") },
                Row { tag: None, ..Row::of(RowKind::Button, Some('\u{2714}'), "Buy for $5,400") },
                Row { value: Some("12/40".into()), fill: 0.3, ..Row::of(RowKind::Bar, None, "Supplies") },
                Row { disabled: true, ..Row::of(RowKind::Button, Some('\u{2714}'), "Staff: bought") },
            ],
            picture: Some(pictures.join("vehicles").join("207709b7.png")),
            no_picture: Some("No photo yet".into()),
            ..Page::default()
        };
        let home2 = Page {
            title: "Port Gellhorn Motel Suite".into(),
            back: true,
            chosen: Some(1),
            rows: vec![
                Row { detail: Some("A home of your own: its blip shows on the map; hold Y at its door to go in. This home is yours. Garage spots: 1, vehicles parked: 0.".into()), value: Some("Owned".into()), ..Row::of(RowKind::Note, None, "Homes") },
                Row { disabled: true, ..Row::of(RowKind::Button, Some('\u{2022}'), "Owned") },
            ],
            picture: Some(pictures.join("buildings").join("85e736e9.png")),
            picture2: Some(pictures.join("buildings").join("85e736e9-inside.png")),
            money: Some("$1,234,567".into()),
            ..Page::default()
        };
        let px = draw(&home2, 512, 1024);
        write_png(&out.join("page-home2.png"), 512, 1024, &px);
        // A home's Customize page (shoppacks.rs): packs with their text.
        let packs = Page {
            title: "Customize: Vice Seven Condo".into(),
            back: true,
            chosen: Some(1),
            rows: vec![
                Row { detail: Some("Add to Vice Seven Condo. What you buy is in place at once if you are inside, and stays with the home.".into()), value: Some("2 of 4 installed".into()), ..Row::of(RowKind::Note, None, "Homes") },
                Row { value: Some("$2,500".into()), detail: Some("A shower. Hold Y in it to get clean: 20 minutes pass.".into()), ..Row::of(RowKind::Button, None, "Buy shower") },
                Row { value: Some("$6,000".into()), detail: Some("A treadmill. Press Y at it to run. It takes the kettlebell's corner: buying it takes the kettlebell out.".into()), ..Row::of(RowKind::Button, None, "Buy treadmill") },
                Row { value: Some("Installed".into()), ..Row::of(RowKind::State, None, "Kettlebell") },
                Row { value: Some("Installed".into()), ..Row::of(RowKind::State, None, "25 lb kettlebell") },
            ],
            picture: Some(pictures.join("buildings").join("5c9c70e7.png")),
            money: Some("$1,234,567".into()),
            ..Page::default()
        };
        let px = draw(&packs, 512, 1024);
        write_png(&out.join("page-packs.png"), 512, 1024, &px);
        let bought = Page { notice: Some("Sultan: bought for $5,400 and parked. It is in the phone's My Vehicles list, under Garage.".into()), ..item.clone() };
        let banner = Page {
            rows: vec![Row { detail: Some("Press Y: vehicles and property".into()), value: Some("Y".into()), ..Row::of(RowKind::Button, Some('\u{1F6CD}'), "Shop") }],
            chosen: Some(0),
            banner: true,
            ..Page::default()
        };
        for (name, page) in [("home", &home), ("list", &list), ("item", &item), ("bought", &bought), ("banner", &banner)] {
            let px = draw(page, 512, 1024);
            write_png(&out.join(format!("page-{name}.png")), 512, 1024, &px);
        }
        // The home-screen icon over the title's home screen (run 220's dump,
        // half size: doubled), only the region copied.
        if let Some(home) = std::env::var_os("LARP_PHONE_HOME_DUMP").and_then(|p| std::fs::read(p).ok()).and_then(|b| super::super::png::decode(&b).ok()) {
            let page = Page { home_icon: true, ..Page::default() };
            let px = draw(&page, 512, 1024);
            let mut out_px: Vec<[u8; 4]> = (0..1024u32 * 512).map(|i| {
                let (x, y) = (i % 512, i / 512);
                let p = home.pixels[((y / 2).min(home.height - 1) * home.width + (x / 2).min(home.width - 1)) as usize];
                [p[0], p[1], p[2], 255]
            }).collect();
            for [x0, y0, x1, y1] in region(&page, 512, 1024) {
                for y in y0..y1 {
                    for x in x0..x1 {
                        out_px[(y * 512 + x) as usize] = px[(y * 512 + x) as usize];
                    }
                }
            }
            write_png(&out.join("page-home-icon.png"), 512, 1024, &out_px);
            // Chosen with the d-pad, the title's ring (on slot
            // LARP_PHONE_RING_SLOT, else 0) taken away.
            let ring: u8 = std::env::var("LARP_PHONE_RING_SLOT").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
            let base: Vec<[u8; 4]> = if home.width == 512 {
                home.pixels.iter().map(|p| [p[0], p[1], p[2], 255]).collect()
            } else {
                (0..1024u32 * 512).map(|i| {
                    let (x, y) = (i % 512, i / 512);
                    let p = home.pixels[((y / 2).min(home.height - 1) * home.width + (x / 2).min(home.width - 1)) as usize];
                    [p[0], p[1], p[2], 255]
                }).collect()
            };
            let page = Page { home_icon: true, home_selected: true, ring_off: Some(ring), no_badge: true, ..Page::default() };
            let px = draw_on(&page, 512, 1024, Some(&base));
            let mut out_px = base.clone();
            for [x0, y0, x1, y1] in region(&page, 512, 1024) {
                for y in y0..y1 {
                    for x in x0..x1 {
                        out_px[(y * 512 + x) as usize] = px[(y * 512 + x) as usize];
                    }
                }
            }
            write_png(&out.join("page-home-chosen.png"), 512, 1024, &out_px);
        }
    }
}

/// The picture at `path` read and scaled to cover `w` x `h` (centred),
/// kept for the next drawing (lists draw the same thumbnails again).
#[derive(Clone, PartialEq, Eq, Hash)]
enum Source {
    File(PathBuf),
    Furniture(u16),
}

fn scaled(path: &std::path::Path, w: u32, h: u32) -> Option<std::sync::Arc<super::png::Image>> {
    scaled_photo(Source::File(path.to_owned()), w, h)
}

pub fn shell_furniture(kind: u16) -> Option<(u32, u32, Vec<u8>)> {
    let image = scaled_photo(Source::Furniture(kind), 128, 128)?;
    Some((image.width, image.height, image.rgba()))
}

type PhotoKey = (Source, u32, u32);
type Photo = std::sync::Arc<super::png::Image>;

#[derive(Default)]
struct PhotoCache {
    entries: std::collections::HashMap<PhotoKey, (u64, Option<Photo>)>,
    tick: u64,
}

impl PhotoCache {
    const LIMIT: usize = 400;

    // Retain cached misses too. Opening one more product should never
    // evict the rest of the visible page and decode it all over again.
    fn get(&mut self, key: &PhotoKey) -> Option<Option<Photo>> {
        let (seen, photo) = self.entries.get_mut(key)?;
        self.tick += 1;
        *seen = self.tick;
        Some(photo.clone())
    }

    fn put(&mut self, key: PhotoKey, photo: Option<Photo>) {
        self.tick += 1;
        self.entries.insert(key, (self.tick, photo));
        if self.entries.len() > Self::LIMIT {
            // Scan only on a new size or product once the cache is full.
            if let Some(oldest) = self.entries.iter().min_by_key(|(_, entry)| entry.0).map(|(k, _)| k.clone()) {
                self.entries.remove(&oldest);
            }
        }
    }
}

fn scaled_photo(source: Source, w: u32, h: u32) -> Option<Photo> {
    static CACHE: std::sync::LazyLock<std::sync::Mutex<PhotoCache>> = std::sync::LazyLock::new(Default::default);
    let key = (source, w, h);
    if let Some(hit) = CACHE.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return hit;
    }
    let image = match &key.0 {
        Source::File(path) => std::fs::read(path).ok().and_then(|bytes| super::png::decode(&bytes).ok()),
        Source::Furniture(id) => super::FURNITURE_PHOTOS.get(*id as usize).and_then(|png| super::png::decode(png).ok()),
    };
    let made = image.map(|img| {
        // Cover: the larger scale, centred; each target pixel the average
        // of the source pixels it covers (area), so thumbnails stay sharp
        // without shimmer.
        let s = (w as f32 / img.width as f32).max(h as f32 / img.height as f32);
        let (ox, oy) = ((img.width as f32 * s - w as f32) / 2.0, (img.height as f32 * s - h as f32) / 2.0);
        let mut pixels = Vec::with_capacity((w * h) as usize);
        let mut alpha = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                let sx0 = ((x as f32 + ox) / s).floor().max(0.0) as u32;
                let sy0 = ((y as f32 + oy) / s).floor().max(0.0) as u32;
                let sx1 = (((x + 1) as f32 + ox) / s).ceil().min(img.width as f32) as u32;
                let sy1 = (((y + 1) as f32 + oy) / s).ceil().min(img.height as f32) as u32;
                let (mut acc, mut n, mut opacity) = ([0u32; 3], 0u32, 0u32);
                for sy in sy0.min(img.height - 1)..sy1.max(sy0 + 1).min(img.height) {
                    for sx in sx0.min(img.width - 1)..sx1.max(sx0 + 1).min(img.width) {
                        let i = (sy * img.width + sx) as usize;
                        let p = img.pixels[i];
                        let a = u32::from(img.alpha[i]);
                        for k in 0..3 {
                            acc[k] += u32::from(p[k]) * a;
                        }
                        opacity += a;
                        n += 1;
                    }
                }
                let n = n.max(1);
                pixels.push(if opacity == 0 { [0; 3] } else { [(acc[0] / opacity) as u8, (acc[1] / opacity) as u8, (acc[2] / opacity) as u8] });
                alpha.push((opacity / n) as u8);
            }
        }
        std::sync::Arc::new(super::png::Image { width: w, height: h, pixels, alpha })
    });
    CACHE.lock().unwrap_or_else(|e| e.into_inner()).put(key, made.clone());
    made
}
