//! Optional native VISE Game UI v1, on PandaMart's existing script tick.
//! VISE v0.5.2 and v0.6.0 publish the same C ABI through phone_app_poll.
//! The caller supplies its prefix size and releases apps on a script tick.
//! Native tiles work without Luau; vise-apps requires its optional Luau bridge.
//! <https://github.com/letilav0/VISE/blob/v0.5.2/core/include/vise/core_runtime.h#L80-L91>
//! <https://github.com/letilav0/VISE/blob/v0.6.0/core/include/vise/game_ui.hpp>

#[path = "visephone_lifecycle.rs"]
mod lifecycle;

use larp_hle::settings::shop::{self as menu, Screen};
use std::ffi::{CStr, c_char, c_void};
use std::io::{self, Write};
use std::path::{Component, Path};
use std::sync::{Mutex, OnceLock};

const OK: i32 = 0;
const UNSUPPORTED: i32 = 3;
const NOT_FOUND: i32 = 6;
const UNAVAILABLE: i32 = 7;
// Keep the branded overlay over a stock tile only if the host lacks pictures.
const STOCK_ICON: u64 = 0x59f8_0cd8_5776_d231;

// VISE tracks apps and pictures by name. They must be distinct even when
// a core only supports stock tile artwork.
#[derive(Clone, Copy)]
struct App {
    name: &'static CStr,
    label: &'static CStr,
    icon: &'static CStr,
    picture: &'static CStr,
    png: fn() -> &'static [u8],
}

const PANDAMART: App = App {
    name: c"pandamart.phone",
    label: c"PandaMart",
    icon: c"pandamart-icon.png",
    picture: c"pandamart_phone_icon",
    png: larp_gpu::phonescreen::panda_icon_png,
};
const PANDAKEA: App = App {
    name: c"pandakea.phone",
    label: c"Pandakea",
    icon: c"pandakea-icon.png",
    picture: c"pandakea_phone_icon",
    png: || include_bytes!("pandakea-icon.png"),
};

type Add = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, u64, *mut u32) -> i32;
type Remove = unsafe extern "C" fn(*mut c_void, u32) -> i32;
type LoadPicture = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, *mut u64) -> i32;
type PictureRgba = unsafe extern "C" fn(*mut c_void, *const c_char, u32, u32, *const u8, usize, *mut u64) -> i32;
type ReleasePicture = unsafe extern "C" fn(*mut c_void, u64) -> i32;
type IsOpen = unsafe extern "C" fn(*mut c_void, *mut i32) -> i32;
type Poll = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;
type MapStyle = unsafe extern "C" fn(*mut c_void, *const MapStyleDesc, *mut u32) -> i32;
type MapRow = unsafe extern "C" fn(*mut c_void, *const MapRowDesc, *mut u32) -> i32;
type SaveGet = unsafe extern "C" fn(*mut c_void, *const c_char, *mut u64, *mut u8, u32, *mut u32, *mut i32) -> i32;
type SaveSet = unsafe extern "C" fn(*mut c_void, *const c_char, u64, *const u8, u32) -> i32;

#[repr(C)]
struct MapStyleDesc {
    size: u32, flags: u32, name: *const c_char, parent: u32, sprite: u32,
    sprite_color: u32, frame_color: u32, scale: f32, category: u32,
}

#[repr(C)]
struct MapRowDesc {
    size: u32, flags: u32, name: *const c_char, label: *const c_char, parent: u32, reserved: u32,
    image: *const c_char, rgba: *const u8, width: u32, height: u32,
}

// The getter returns a size-tagged prefix. Slots before phone_app_poll
// are stable in v1. Keep unused function pointers opaque.
#[repr(C)]
#[derive(Default)]
struct GameUi {
    size: u32,
    version: u32,
    available: u32,
    reserved: u32,
    ctx: *mut c_void,
    status_through_page_poll: [usize; 15],
    add: Option<Add>,
    remove: Option<Remove>,
    reminder_through_radio: [usize; 16],
    picture_load: Option<LoadPicture>,
    picture_release: Option<ReleasePicture>,
    bind_through_texture_release: [usize; 4],
    is_open: Option<IsOpen>,
    rect_through_contact_poll: [usize; 5],
    poll: Option<Poll>,
    mission_flag_get_through_phone_lock: [usize; 3],
    save_data_get: Option<SaveGet>,
    save_data_set: Option<SaveSet>,
    phone_label_watch_through_phone_call_state: [usize; 10],
    map_style_add: Option<MapStyle>,
    map_style_remove: usize,
    map_sprite_add: usize,
    map_sprite_remove: usize,
    map_row_add: Option<MapRow>,
    map_row_remove: Option<Remove>,
    phone_home_through_messages: [usize; 4],
    picture_rgba: Option<PictureRgba>,
    phone_grid_snapshot: usize,
    map_sprite_swap: usize,
    text_set_through_text_clear: [usize; 2],
    phone_screen_state: Option<lifecycle::ReadState>,
    phone_overlay_set: Option<lifecycle::SetOverlay>,
}

impl GameUi {
    fn supported(&self) -> bool {
        self.size as usize >= std::mem::offset_of!(Self, mission_flag_get_through_phone_lock)
            && self.version == 1
            && self.available != 0
            && !self.ctx.is_null()
            && self.add.is_some()
            && self.remove.is_some()
            && self.is_open.is_some()
            && self.poll.is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MapCategory { ViceCity, ViceBeach, WestViceDale, Leonard, Kelly, Mariana, Lummox, Keys, Empire }

impl MapCategory {
    fn index(self) -> usize {
        match self { Self::ViceCity => 0, Self::ViceBeach => 1, Self::WestViceDale => 2, Self::Leonard => 3, Self::Kelly => 4, Self::Mariana => 5, Self::Lummox => 6, Self::Keys => 7, Self::Empire => 8 }
    }

    fn row(self) -> (&'static CStr, &'static CStr) {
        match self {
            Self::ViceCity => (c"pandamart.map.vice_city", c"Vice City"),
            Self::ViceBeach => (c"pandamart.map.vice_beach", c"Vice Beach"),
            Self::WestViceDale => (c"pandamart.map.west_vice_dale", c"West Vice-Dale"),
            Self::Leonard => (c"pandamart.map.leonard", c"Leonard"),
            Self::Kelly => (c"pandamart.map.kelly", c"Kelly"),
            Self::Mariana => (c"pandamart.map.mariana", c"Mariana"),
            Self::Lummox => (c"pandamart.map.lummox", c"Lummox"),
            Self::Keys => (c"pandamart.map.keys", c"Keys & islands"),
            // LOCATION_DRUGS renders as a blank square in VISE's nested text.
            Self::Empire => (c"pandamart.map.empire", c"~BLIP_AMBIENT_BAG_DRUG~ Empire"),
        }
    }

    fn color(self) -> u32 {
        if self == Self::Empire { 0xb88bff } else { 0x58d3f2 }
    }
}

// VISE assigns child order when rows are first registered. Register the base
// rows together; Empire is added only when the business gate opens.
const MAP_CATEGORIES: [MapCategory; 9] = [MapCategory::ViceCity, MapCategory::ViceBeach, MapCategory::WestViceDale, MapCategory::Leonard, MapCategory::Kelly, MapCategory::Mariana, MapCategory::Lummox, MapCategory::Keys, MapCategory::Empire];

#[derive(Default)]
struct MapRows {
    core: usize,
    root: Option<u32>,
    categories: [Option<u32>; 9],
    styles: Vec<(usize, u32, u32, u32)>,
    warned: bool,
    style_warnings: [Option<i32>; 9],
}

impl MapRows {
    fn ensure_rows(&mut self, api: &GameUi) -> Option<u32> {
        if self.core != api.ctx as usize { *self = Self { core: api.ctx as usize, ..Self::default() }; }
        if let Some(root) = self.root.filter(|_| self.categories.iter().enumerate().all(|(i, v)| i == MapCategory::Empire.index() || v.is_some())) { return Some(root); }
        if (api.size as usize) < std::mem::offset_of!(GameUi, map_row_add) + size_of::<usize>() { return None; }
        let add_row = api.map_row_add?;
        let mut row = |name: &CStr, label: &CStr, parent, icon: Option<(u32, u32, &[u8])>, warn| {
            let (width, height, rgba) = icon.map_or((0, 0, std::ptr::null()), |(w, h, p)| (w, h, p.as_ptr()));
            let desc = MapRowDesc { size: size_of::<MapRowDesc>() as u32, flags: 0, name: name.as_ptr(), label: label.as_ptr(), parent, reserved: 0,
                image: std::ptr::null(), rgba, width, height };
            let mut id = 0;
            // SAFETY: the size-checked VISE C API; strings and optional RGBA live through this call.
            let status = unsafe { add_row(api.ctx, &desc, &mut id) };
            if status == OK && id != 0 { (Some(id), status) } else {
                if warn && !self.warned { tracing::warn!("shop map: VISE map filter registration status {status}; keeping stock styles"); self.warned = true; }
                (None, status)
            }
        };
        if self.root.is_none() {
            let icon = larp_gpu::phonescreen::icon_rgba(larp_gpu::phonescreen::panda_icon_png());
            let picture = icon.as_ref().map(|(w, h, p)| (*w, *h, p.as_slice()));
            let (id, status) = row(c"pandamart.map", c"PandaMart", 0, picture, picture.is_none());
            self.root = id;
            if self.root.is_none() && picture.is_some() && status == UNSUPPORTED {
                self.root = row(c"pandamart.map", c"PandaMart", 0, None, true).0;
            }
        }
        let root = self.root?;
        for category in MAP_CATEGORIES {
            if category == MapCategory::Empire { continue; }
            let index = category.index();
            if self.categories[index].is_none() {
                let (name, label) = category.row();
                // VISE 1.2.2 only accepts pictures on top-level rows. The title
                // also resolves stock ~BLIP_<name>~ glyphs inside text labels.
                self.categories[index] = row(name, label, root, None, true).0;
            }
        }
        Some(root)
    }

    fn ensure_empire(&mut self, api: &GameUi, open: bool) {
        let at = MapCategory::Empire.index();
        if !open {
            if let Some(id) = self.categories[at] {
                if (api.size as usize) < std::mem::offset_of!(GameUi, map_row_remove) + size_of::<usize>() { return; }
                let Some(remove) = api.map_row_remove else { return };
                // SAFETY: size-checked VISE C API and an ID this instance registered.
                let status = unsafe { remove(api.ctx, id) };
                if status == OK || status == NOT_FOUND { self.categories[at] = None; }
            }
            return;
        }
        if self.categories[at].is_some() { return; }
        let Some(root) = self.ensure_rows(api) else { return };
        if (api.size as usize) < std::mem::offset_of!(GameUi, map_row_add) + size_of::<usize>() { return; }
        let Some(add) = api.map_row_add else { return };
        let (name, label) = MapCategory::Empire.row();
        let desc = MapRowDesc { size: size_of::<MapRowDesc>() as u32, flags: 0, name: name.as_ptr(), label: label.as_ptr(), parent: root, reserved: 0,
            image: std::ptr::null(), rgba: std::ptr::null(), width: 0, height: 0 };
        let mut id = 0;
        // SAFETY: size-checked VISE C API; strings live through the call.
        let status = unsafe { add(api.ctx, &desc, &mut id) };
        if status == OK && id != 0 { self.categories[at] = Some(id); }
    }

    fn register(&mut self, api: &GameUi, category: MapCategory, sprite: u32, parent: u32) -> Option<u32> {
        let at = category.index();
        if let Some(style) = self.styles.iter().find(|s| s.0 == at && s.1 == sprite && s.2 == parent && self.core == api.ctx as usize) { return Some(style.3); }
        self.ensure_rows(api)?;
        if category == MapCategory::Empire { self.ensure_empire(api, true); }
        if (api.size as usize) < std::mem::offset_of!(GameUi, map_style_add) + size_of::<usize>() { return None; }
        let add_style = api.map_style_add?;
        let id = self.categories[at]?;
        let name = std::ffi::CString::new(format!("pandamart.map.{}.{sprite:08x}.{parent:08x}", at)).ok()?;
        let desc = MapStyleDesc { size: size_of::<MapStyleDesc>() as u32, flags: 8 | 2, name: name.as_ptr(), parent, sprite, sprite_color: 0, frame_color: category.color(), scale: 1.0, category: id };
        let mut style = 0;
        // SAFETY: name and descriptor live through the C call; VISE copies the name.
        let status = unsafe { add_style(api.ctx, &desc, &mut style) };
        if status != OK || style == 0 {
            if self.style_warnings[at] != Some(status) {
                tracing::warn!("shop map: VISE {category:?} style registration status {status}; keeping stock styles");
                self.style_warnings[at] = Some(status);
            }
            return None;
        }
        self.styles.push((at, sprite, parent, style));
        self.style_warnings[at] = None;
        tracing::info!("shop map: VISE {category:?} filter style {style:08x} for row {id:08x} (sprite {sprite:08x}, parent {parent:08x})");
        Some(style)
    }

    fn ensure_filters(&mut self, api: &GameUi) {
        if self.ensure_rows(api).is_some() {
            // Home markers can arrive after the first save scan. Their style must
            // already exist when VISE first builds the custom filter list.
            for category in MAP_CATEGORIES {
                if category != MapCategory::Empire { self.register(api, category, crate::shopmap::HOME_SPRITE, 0); }
            }
            if crate::modsave::ready() { self.ensure_empire(api, crate::shopempire::map_open()); }
        }
    }
}

static MAP_ROWS: Mutex<MapRows> = Mutex::new(MapRows { core: 0, root: None, categories: [None; 9], styles: Vec::new(), warned: false, style_warnings: [None; 9] });

fn json(out: &mut String, value: &str) {
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""), '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"), '\r' => out.push_str("\\r"), '\t' => out.push_str("\\t"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn text(out: &mut String, value: Option<&str>, max: usize) {
    if let Some(value) = value {
        let end = value.char_indices().map(|(i, _)| i).take_while(|&i| i <= max).last().unwrap_or(0);
        let end = if end < value.len() && value[end..].chars().next().is_some() {
            let next = value[end..].chars().next().unwrap().len_utf8();
            if end + next <= max { end + next } else { end }
        } else { end };
        json(out, &value[..end]);
    } else { out.push_str("null"); }
}

fn shell_picture(api: &GameUi, source: &str, path: Option<&Path>, kind: Option<u16>) -> Option<(String, String, u32, u32)> {
    static CACHE: Mutex<Vec<(usize, String, u64, usize, (String, String, u32, u32))>> = Mutex::new(Vec::new());
    static TICK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let tick = TICK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if cache.first().is_some_and(|v| v.0 != api.ctx as usize) { cache.clear(); }
    if let Some(hit) = cache.iter_mut().find(|v| v.1 == source) {
        hit.2 = tick;
        return Some(hit.4.clone());
    }
    let evict = if cache.len() >= 24 { cache.iter().enumerate().min_by_key(|(_, v)| v.2).map(|(i, _)| i) } else { None };
    let slot = evict.map_or_else(|| (0..24).find(|s| !cache.iter().any(|v| v.3 == *s)).unwrap_or(0), |i| cache[i].3);
    let name = format!("pandamart_catalog_{slot}");
    let (w, h, rgba) = if let Some(path) = path {
        larp_gpu::phonescreen::picture(path, 512)?
    } else {
        let kind = kind?;
        larp_gpu::phonescreen::furniture_picture(kind).or_else(|| {
            crate::shopphone::furniture_picture(kind)
                .and_then(|path| larp_gpu::phonescreen::picture(&path, 512))
        })?
    };
    let c = std::ffi::CString::new(name.clone()).ok()?;
    let mut key_out = 0;
    let status = unsafe { api.picture_rgba?(api.ctx, c.as_ptr(), w, h, rgba.as_ptr(), rgba.len(), &mut key_out) };
    if status != OK || key_out == 0 {
        if status != UNAVAILABLE { tracing::warn!("phone bridge: catalog picture {source} status {status}"); }
        return None;
    }
    let value = (format!("0x{key_out:016X}"), name, w, h);
    if let Some(i) = evict { cache.remove(i); }
    cache.push((api.ctx as usize, source.to_owned(), tick, slot, value.clone()));
    Some(value)
}

fn picture_json(out: &mut String, picture: Option<(String, String, u32, u32)>) {
    if let Some((key, name, w, h)) = picture {
        out.push_str("{\"key\":"); json(out, &key); out.push_str(",\"name\":"); json(out, &name);
        out.push_str(",\"w\":"); out.push_str(&w.to_string()); out.push_str(",\"h\":"); out.push_str(&h.to_string()); out.push('}');
    } else { out.push_str("null"); }
}

fn shell_logo(api: &GameUi, app: &str) -> Option<(String, String, u32, u32)> {
    static CACHE: Mutex<Vec<(usize, &'static str, (String, String, u32, u32))>> = Mutex::new(Vec::new());
    let (name, png) = match app {
        "mart" => ("pandamart_shell_logo", (PANDAMART.png)()),
        "kea" => ("pandakea_shell_logo", (PANDAKEA.png)()),
        _ => return None,
    };
    let upload = api.picture_rgba?;
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let context = api.ctx as usize;
    if cache.first().is_some_and(|v| v.0 != context) { cache.clear(); }
    if let Some((_, _, value)) = cache.iter().find(|v| v.1 == name) { return Some(value.clone()); }
    let (w, h, rgba) = larp_gpu::phonescreen::icon_rgba(png)?;
    let c = std::ffi::CString::new(name).ok()?;
    let mut key = 0;
    // SAFETY: VISE copies the pixels synchronously; the name and buffer live through the call.
    let status = unsafe { upload(api.ctx, c.as_ptr(), w, h, rgba.as_ptr(), rgba.len(), &mut key) };
    if status != OK || key == 0 {
        if status != UNAVAILABLE { tracing::warn!("phone bridge: logo {name} status {status}"); }
        return None;
    }
    let value = (format!("0x{key:016X}"), name.to_owned(), w, h);
    cache.push((context, name, value.clone()));
    Some(value)
}

fn shell_icons(api: &GameUi) -> Option<(String, String, u32, u32)> {
    static CACHE: Mutex<Option<(usize, (String, String, u32, u32))>> = Mutex::new(None);
    let upload = api.picture_rgba?;
    let context = api.ctx as usize;
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((old, value)) = cache.as_ref() {
        if *old == context { return Some(value.clone()); }
        *cache = None;
    }
    let (w, h, rgba) = larp_gpu::phonescreen::category_icon_atlas()?;
    let name = c"pandamart_shell_category_icons";
    let mut key = 0;
    // SAFETY: VISE copies the pixels synchronously; the name and buffer live through the call.
    let status = unsafe { upload(api.ctx, name.as_ptr(), *w, *h, rgba.as_ptr(), rgba.len(), &mut key) };
    if status != OK || key == 0 {
        if status != UNAVAILABLE { tracing::warn!("phone bridge: category icons status {status}"); }
        return None;
    }
    let value = (format!("0x{key:016X}"), name.to_str().ok()?.to_owned(), *w, *h);
    *cache = Some((context, value.clone()));
    Some(value)
}

fn shell_payload(api: &GameUi, page: &larp_gpu::phonescreen::Page, app: &str) -> String {
    use larp_gpu::phonescreen::{RowKind, Showroom};
    let mut out = String::from("{\"app\":");
    json(&mut out, app);
    out.push_str(",\"logo\":"); picture_json(&mut out, shell_logo(api, app));
    out.push_str(",\"title\":"); text(&mut out, Some(&page.title), 160);
    out.push_str(",\"back\":"); out.push_str(if page.back { "true" } else { "false" });
    out.push_str(",\"root\":"); out.push_str(if !page.back || page.back_to.as_deref().is_some_and(|s| s == "Phone") { "true" } else { "false" });
    out.push_str(",\"back_to\":"); text(&mut out, page.back_to.as_deref(), 160);
    out.push_str(",\"kicker\":"); text(&mut out, page.kicker.as_deref(), 160);
    out.push_str(",\"footer\":"); text(&mut out, page.footer.as_deref(), 240);
    out.push_str(",\"money\":"); text(&mut out, page.money.as_deref(), 80);
    out.push_str(",\"notice\":"); text(&mut out, page.notice.as_deref(), 240);
    out.push_str(",\"no_picture\":"); text(&mut out, page.no_picture.as_deref(), 160);
    out.push_str(",\"refused\":"); out.push_str(if page.notice_refused { "true" } else { "false" });
    out.push_str(",\"sort\":"); text(&mut out, if page.page_size > 0 && (page.showroom.is_none() || matches!(page.showroom.as_ref(), Some(Showroom::Products(_)))) { Some("sort") } else { None }, 20);
    out.push_str(",\"tab\":"); out.push_str(&page.tab.to_string());
    out.push_str(",\"tabs\":[");
    for (i, tab) in page.tabs.iter().enumerate() { if i > 0 { out.push(','); } text(&mut out, Some(tab), 80); }
    out.push_str("],\"tab_icons\":[");
    for (i, &icon) in page.tab_icons.iter().enumerate() {
        if i > 0 { out.push(','); }
        if let Some(index) = larp_gpu::phonescreen::category_icon_index(icon) { out.push_str(&index.to_string()); } else { out.push_str("null"); }
    }
    out.push_str("],\"chosen\":"); out.push_str(&page.chosen.map_or("-1".into(), |i| i.to_string()));
    out.push_str(",\"total\":"); out.push_str(&page.rows.len().to_string());
    let start = if page.page_size > 0 { page.chosen.unwrap_or(0) / page.page_size * page.page_size } else { 0 };
    out.push_str(",\"page_size\":"); out.push_str(&page.page_size.to_string());
    out.push_str(",\"compact\":"); out.push_str(if page.compact { "true" } else { "false" });
    out.push_str(",\"start\":"); out.push_str(&start.to_string());
    let count = if page.page_size > 0 { page.page_size } else { page.rows.len() };
    let icons = page.tab_icons.iter().any(|&i| larp_gpu::phonescreen::category_icon_index(i).is_some())
        || page.rows.iter().skip(start).take(count).any(|row| row.icon.and_then(larp_gpu::phonescreen::category_icon_index).is_some());
    out.push_str(",\"icons\":"); picture_json(&mut out, if icons { shell_icons(api) } else { None });
    out.push_str(",\"gallery\":"); out.push_str(if page.gallery { "true" } else { "false" });
    out.push_str(",\"gallery_index\":"); out.push_str(&page.gallery_index.to_string());
    out.push_str(",\"gallery_count\":"); out.push_str(&page.gallery_count.to_string());
    out.push_str(",\"gallery_label\":"); text(&mut out, page.gallery_label.as_deref(), 80);
    out.push_str(",\"picture\":");
    let path = page.picture.as_deref();
    picture_json(&mut out, path.and_then(|p| shell_picture(api, &p.to_string_lossy(), Some(p), None)));
    out.push_str(",\"picture2\":");
    let path = page.picture2.as_deref();
    picture_json(&mut out, path.and_then(|p| shell_picture(api, &p.to_string_lossy(), Some(p), None)));
    out.push_str(",\"art\":");
    let kind = match &page.showroom { Some(Showroom::Item(id)) => Some(*id), _ => None };
    picture_json(&mut out, kind.and_then(|k| shell_picture(api, &format!("furniture:{k}"), None, Some(k))));
    out.push_str(",\"art_id\":"); out.push_str(&kind.map_or("-1".into(), |k| k.to_string()));
    out.push_str(",\"rows\":[");
    for (i, row) in page.rows.iter().enumerate().skip(start).take(count) {
        if i > start { out.push(','); }
        out.push_str("{\"kind\":"); json(&mut out, match row.kind { RowKind::Item => "item", RowKind::Header => "header", RowKind::Button => "button", RowKind::Note => "note", RowKind::Bar => "bar", RowKind::State => "state" });
        out.push_str(",\"label\":"); text(&mut out, Some(&row.label), 160);
        out.push_str(",\"icon\":");
        if let Some(index) = row.icon.and_then(larp_gpu::phonescreen::category_icon_index) { out.push_str(&index.to_string()); } else { out.push_str("null"); }
        out.push_str(",\"detail\":"); text(&mut out, row.detail.as_deref(), 600);
        out.push_str(",\"value\":"); text(&mut out, row.value.as_deref(), 100);
        out.push_str(",\"tag\":"); text(&mut out, row.tag.as_deref(), 100);
        out.push_str(",\"disabled\":"); out.push_str(if row.disabled { "true" } else { "false" });
        out.push_str(",\"more\":"); out.push_str(if row.more { "true" } else { "false" });
        out.push_str(",\"fill\":"); out.push_str(&row.fill.to_string());
        out.push_str(",\"thumb\":");
        let thumb = row.thumb.as_deref().and_then(|p| shell_picture(api, &p.to_string_lossy(), Some(p), None));
        picture_json(&mut out, thumb);
        out.push_str(",\"art\":");
        let kind = match &page.showroom {
            Some(Showroom::Departments(ids) | Showroom::Products(ids)) => ids.get(i).copied(),
            Some(Showroom::Item(id)) if i == 0 => Some(*id),
            _ => None,
        };
        picture_json(&mut out, kind.and_then(|k| shell_picture(api, &format!("furniture:{k}"), None, Some(k))));
        out.push_str(",\"art_id\":"); out.push_str(&kind.map_or("-1".into(), |k| k.to_string()));
        out.push('}');
    }
    out.push_str("]}");
    out
}

#[cfg(windows)]
fn publish_shell_page(api: &GameUi) {
    let Some(app) = menu::shell_app() else { return };
    let number = larp_gpu::phonescreen::page_number();
    if number == 0 || !crate::phonebridge::shell_page_needed(number) { return; }
    let Some(page) = larp_gpu::phonescreen::page().filter(|p| !p.home_icon) else { return };
    let payload = shell_payload(api, &page, app);
    if crate::viseplugin::emit_event("pandamart:phone:page", &payload) {
        crate::phonebridge::shell_page_sent(number);
    }
}

pub(super) fn map_style(category: MapCategory, sprite: u32, parent: u32) -> Option<u32> {
    if sprite == 0 { return None; }
    with_api(|api, _, _| MAP_ROWS.lock().unwrap_or_else(|e| e.into_inner()).register(api, category, sprite, parent)).flatten()
}

pub(crate) struct SaveBlob {
    pub generation: u64,
    pub data: Option<Vec<u8>>,
}

pub(super) fn save_get(name: &CStr) -> Result<Option<SaveBlob>, i32> {
    with_api(|api, _, _| {
        if (api.size as usize) < std::mem::offset_of!(GameUi, save_data_get) + size_of::<usize>() { return Err(UNSUPPORTED); }
        let get = api.save_data_get.ok_or(UNSUPPORTED)?;
        let mut generation = 0;
        let mut data = vec![0; 4096];
        let mut len = 0;
        let mut present = 0;
        // SAFETY: VISE lends the table, and all output storage lives through the call.
        let status = unsafe { get(api.ctx, name.as_ptr(), &mut generation, data.as_mut_ptr(), data.len() as u32, &mut len, &mut present) };
        if status != OK { return Err(status); }
        if present == -1 { return Ok(None); }
        if len as usize > data.len() { return Err(UNSUPPORTED); }
        data.truncate(len as usize);
        Ok(Some(SaveBlob { generation, data: (present == 1).then_some(data) }))
    }).unwrap_or(Err(UNSUPPORTED))
}

pub(super) fn save_set(name: &CStr, generation: u64, data: &[u8]) -> Result<(), i32> {
    if data.len() > 4096 { return Err(UNSUPPORTED); }
    with_api(|api, _, _| {
        if (api.size as usize) < std::mem::offset_of!(GameUi, save_data_set) + size_of::<usize>() { return Err(UNSUPPORTED); }
        let set = api.save_data_set.ok_or(UNSUPPORTED)?;
        // SAFETY: VISE lends the table and copies the data before returning.
        let status = unsafe { set(api.ctx, name.as_ptr(), generation, data.as_ptr(), data.len() as u32) };
        if status == OK { Ok(()) } else { Err(status) }
    }).unwrap_or(Err(UNSUPPORTED))
}

fn ensure_map_filters(api: &GameUi) {
    let mut rows = MAP_ROWS.lock().unwrap_or_else(|e| e.into_inner());
    rows.ensure_filters(api);
}

#[cfg(windows)]
unsafe extern "system" {
    fn GetModuleHandleExA(flags: u32, name: *const c_char, out: *mut usize) -> i32;
    fn GetModuleFileNameW(module: usize, path: *mut u16, size: u32) -> u32;
    fn GetProcAddress(module: usize, name: *const c_char) -> *const c_void;
    fn FreeLibrary(module: usize) -> i32;
}

struct Module(usize);


#[cfg(windows)]
impl Module {
    fn prepare_icon(&self, app: App) -> io::Result<()> {
        use std::os::windows::ffi::OsStringExt;
        let mut buf = vec![0u16; 32768];
        // SAFETY: the module reference is held and buf has room for the given length.
        let n = unsafe { GetModuleFileNameW(self.0, buf.as_mut_ptr(), buf.len() as u32) } as usize;
        if n == 0 || n >= buf.len() {
            return Err(io::Error::last_os_error());
        }
        let file = std::ffi::OsString::from_wide(&buf[..n]);
        let root = Path::new(&file)
            .parent()
            .ok_or(io::ErrorKind::InvalidInput)?;
        stage_icon(root, app)
    }
}

// VISE only accepts images relative to its script directory. Respect a
// configured subdirectory without writing outside the host installation.
fn scripts_dir(ini: &str) -> io::Result<&Path> {
    let mut active = true;
    let mut dir = "scripts";
    for line in ini.trim_start_matches('\u{feff}').lines() {
        let line = line.split([';', '#']).next().unwrap_or_default().trim();
        if let Some(section) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            active = section.trim().eq_ignore_ascii_case("vise");
        } else if let Some((key, value)) = line.split_once('=') {
            if active && key.trim().eq_ignore_ascii_case("scripts_dir") {
                dir = value.trim();
            }
        }
    }
    let path = Path::new(dir);
    if dir.is_empty()
        || dir.contains(':')
        || !path.components().all(|p| matches!(p, Component::Normal(_)))
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(path)
}

fn stage_icon(root: &Path, app: App) -> io::Result<()> {
    use std::fs;
    let ini = match fs::read_to_string(root.join("vise.ini")) {
        Ok(ini) => ini,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let root = root.canonicalize()?;
    let mut dir = root.clone();
    for part in scripts_dir(&ini)?.components() {
        dir.push(part);
        if let Err(e) = fs::create_dir(&dir) {
            if e.kind() != io::ErrorKind::AlreadyExists {
                return Err(e);
            }
            if !dir.canonicalize()?.starts_with(&root) {
                return Err(io::ErrorKind::InvalidInput.into());
            }
        }
    }
    let path = dir.join(app.icon.to_str().unwrap());
    let png = (app.png)();
    match fs::File::create_new(&path) {
        Ok(mut file) => file.write_all(png),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            let meta = path.symlink_metadata()?;
            if meta.is_file() && meta.len() == png.len() as u64 && fs::read(path)? == png {
                Ok(())
            } else {
                Err(e)
            }
        }
        Err(e) => Err(e),
    }
}

// vise_core_status_info_t (core_runtime.h). The counter restarts with
// the runtime even when the DLL is reloaded at the same address.
#[repr(C)]
#[derive(Default)]
struct CoreStatus {
    size: u32,
    state: i32,
    loaded_plugins: u32,
    failed_plugins: u32,
    image: u64,
    ticks: u64,
    watch: u32,
    reserved: u32,
}

impl Drop for Module {
    fn drop(&mut self) {
        // SAFETY: balance only our own GetModuleHandleExA reference.
        unsafe {
            FreeLibrary(self.0);
        }
    }
}

// Never load a DLL or retain function pointers across a core reload.
fn with_api<T>(use_api: impl FnOnce(&GameUi, u64, &Module) -> T) -> Option<T> {
    let mut module = 0;
    // SAFETY: static NUL-terminated module name and a writable handle.
    if unsafe { GetModuleHandleExA(0, c"vise_core.dll".as_ptr(), &mut module) } == 0 {
        return None;
    }
    let module = Module(module);
    // SAFETY: this reference keeps the loaded module alive through use_api.
    let address = unsafe { GetProcAddress(module.0, c"vise_core_get_gameui_api".as_ptr()) };
    // SAFETY: same loaded core and bounded caller-owned status buffer.
    let status_fn = unsafe { GetProcAddress(module.0, c"vise_core_get_status".as_ptr()) };
    if address.is_null() || status_fn.is_null() {
        return None;
    }
    type Status = unsafe extern "C" fn(*mut CoreStatus) -> i32;
    let mut status = CoreStatus {
        size: size_of::<CoreStatus>() as u32,
        ..CoreStatus::default()
    };
    // SAFETY: public VISE status getter. Do not use a table from a
    // stopped core, even if its backing storage still exists.
    if unsafe { std::mem::transmute::<*const c_void, Status>(status_fn)(&mut status) } != 1
        || status.size < 32
        || status.state != 2
    {
        return None;
    }
    type GetApi = unsafe extern "C" fn(*mut GameUi, u32) -> i32;
    let mut api = GameUi::default();
    // SAFETY: public VISE getter, limited to the initialized v1 prefix.
    let copied = unsafe {
        std::mem::transmute::<*const c_void, GetApi>(address)(&mut api, size_of::<GameUi>() as u32)
    };
    (copied == 1 && api.supported()).then(|| use_api(&api, status.ticks, &module))
}

#[derive(Default)]
struct Session {
    observer: bool,
    id: Option<u32>,
    picture: Option<u64>,
    home: bool,
    next: u64,
    retiring: bool,
    core: Option<(usize, u64)>,
    suspended: bool,
}

impl Session {
    fn suspend(&mut self) {
        // A getter gap does not prove the old tile was removed. Keep
        // manual fills disabled while forgetting all callable identities.
        self.suspended |= self.id.take().is_some();
        self.picture = None;
        self.core = None;
        self.retiring = false;
        self.home = false;
    }

    fn observe_core(&mut self, api: &GameUi, ticks: u64) {
        let context = api.ctx as usize;
        if self
            .core
            .is_some_and(|(old, last)| old != context || ticks < last)
        {
            self.suspend();
            self.next = 0;
        }
        self.core = Some((context, ticks));
    }

    fn display_id(&self) -> Option<u32> {
        // Outside VISE's synthetic app range. This placeholder suppresses
        // the legacy fill and is never passed to poll/remove or launched.
        self.id.or(self.suspended.then_some(u32::MAX))
    }

    fn screen(&self, observed: Screen) -> Screen {
        // The Apps folder may hide the normal home event while still open.
        if self.observer || self.id.is_none() {
            observed
        } else if self.home {
            Screen::Home
        } else {
            Screen::Away
        }
    }

    fn load_picture(&mut self, api: &GameUi, app: App, prepare: impl FnOnce() -> io::Result<()>) {
        let (Some(load), Some(_)) = (api.picture_load, api.picture_release) else {
            return;
        };
        if let Err(e) = prepare() {
            tracing::warn!(
                "phone grid: VISE icon file unavailable ({e}), using stock key {}",
                app.label.to_string_lossy()
            );
            return;
        }
        let mut key = 0;
        // SAFETY: the two C strings are static and key is writable for the call.
        let status = unsafe { load(api.ctx, app.icon.as_ptr(), app.picture.as_ptr(), &mut key) };
        if status == OK && key != 0 {
            self.picture = Some(key);
        } else {
            tracing::warn!(
                "phone grid: VISE picture_load status {status}, using stock key {}",
                app.label.to_string_lossy()
            );
        }
    }

    fn release_picture(&mut self, api: &GameUi) {
        if let (Some(key), Some(release)) = (self.picture.take(), api.picture_release) {
            // SAFETY: this key came from this core and our tile is gone.
            let status = unsafe { release(api.ctx, key) };
            if !matches!(status, OK | NOT_FOUND) {
                // A picture still in use remains cached by VISE under the same name.
                tracing::debug!("phone grid: VISE retained icon {key:#x}, status {status}");
            }
        }
    }

    fn retire(&mut self, api: &GameUi, id: u32) {
        // SAFETY: script-thread release of our own registration.
        let status = unsafe { api.remove.unwrap()(api.ctx, id) };
        self.retiring = !matches!(status, OK | NOT_FOUND);
        if !self.retiring {
            self.id = None;
            self.release_picture(api);
        }
    }

    #[cfg(test)]
    fn pump(&mut self, api: &GameUi, now: u64, ready: bool, observed: Screen) -> Option<u32> {
        self.pump_with_icon(api, PANDAMART, now, ready, observed, None, || Ok(()))
    }

    // The core can publish the table before all phone hooks are ready.
    // A queued id is a live registration even when add says unavailable.
    fn pump_with_icon(
        &mut self,
        api: &GameUi,
        app: App,
        now: u64,
        ready: bool,
        observed: Screen,
        sampled_home: Option<bool>,
        prepare: impl FnOnce() -> io::Result<()>,
    ) -> Option<u32> {
        self.next = now + 250;
        if let Some(id) = self.id {
            if !ready || self.retiring {
                self.retire(api, id);
                self.home = false;
                return None;
            }
        }
        self.home = false;
        if !ready {
            return None;
        }
        self.home = if let Some(home) = sampled_home {
            home
        } else {
            let mut open = 0;
            // SAFETY: legacy size-checked table on the game's script thread.
            if unsafe { api.is_open.unwrap()(api.ctx, &mut open) } != OK {
                return None;
            }
            open != 0
        };
        let id = if let Some(id) = self.id {
            id
        } else {
            // Do not take over a fill in which the legacy tile already landed.
            if self.home || observed != Screen::Away {
                return None;
            }
            self.load_picture(api, app, prepare);
            let add = |icon| {
                let mut id = 0;
                // SAFETY: static UTF-8 names, a nonzero picture key and writable output.
                let status = unsafe {
                    api.add.unwrap()(
                        api.ctx,
                        app.name.as_ptr(),
                        app.label.as_ptr(),
                        icon,
                        &mut id,
                    )
                };
                (status, id)
            };
            let (mut status, mut id) = add(self.picture.unwrap_or(STOCK_ICON));
            // Some cores decode PNGs without supporting custom phone pictures.
            // Never retry a queued tile that has already been assigned an id.
            if id == 0 && status == UNSUPPORTED && self.picture.is_some() {
                self.release_picture(api);
                (status, id) = add(STOCK_ICON);
            }
            if id == 0 || !matches!(status, OK | UNAVAILABLE) {
                self.release_picture(api);
                self.next = now + if status == UNAVAILABLE { 500 } else { 5_000 };
                return None;
            }
            self.id = Some(id);
            self.suspended = false;
            let native = self.picture.is_some();
            tracing::info!(
                "phone grid: VISE registered {} id {id:#x}, status {status}, native icon={native}",
                app.label.to_string_lossy()
            );
            id
        };
        self.next = now + 16;
        let mut opened = 0;
        // SAFETY: the poll is for our id only. Consume even a stale event
        // while closed so it cannot reopen the app on a later visit.
        match unsafe { api.poll.unwrap()(api.ctx, id, &mut opened) } {
            OK if self.home && opened == id && self.screen(observed) == Screen::Home => Some(id),
            NOT_FOUND => {
                self.id = None;
                self.release_picture(api);
                self.next = now + 250;
                None
            }
            UNSUPPORTED => {
                // A core may have grid writes but no launch events. Only
                // resume the legacy tile after the owned id is gone.
                self.retire(api, id);
                self.next = now + 5_000;
                tracing::warn!(
                    "phone grid: VISE launch events unavailable, retiring {} id {id:#x}",
                    app.label.to_string_lossy()
                );
                None
            }
            _ => None,
        }
    }
}

// Both apps share a single core lookup. Registration, picture lifetime,
// retry delays and pending launch events belong to each app separately.
#[derive(Default)]
struct Apps {
    mart: Session,
    kea: Session,
    control: lifecycle::Control,
    folder_icons: [bool; 2],
    folder_icon_next: u64,
    folder: bool,
}

impl Apps {
    fn screen(&self, observed: Screen) -> Screen {
        if self.mart.id.is_some() {
            self.mart.screen(observed)
        } else {
            self.kea.screen(observed)
        }
    }

    fn pump(
        &mut self,
        api: &GameUi,
        ticks: u64,
        now: u64,
        ready: bool,
        observed: Screen,
        prepare: impl Fn(App) -> io::Result<()>,
    ) -> Option<u32> {
        if self
            .mart
            .core
            .is_some_and(|(ctx, last)| ctx != api.ctx as usize || ticks < last)
        {
            self.control.reset();
        }
        let sample = api.snapshot();
        let home = sample
            .as_ref()
            .map(|s| s.as_ref().is_ok_and(lifecycle::State::registered));
        let mut launch = None;
        // Poll both ids even after a launch so a second event can't
        // resurface on closing the first page.
        for (session, app) in [(&mut self.mart, PANDAMART), (&mut self.kea, PANDAKEA)] {
            if app.name == PANDAKEA.name && !crate::shopfeatures::furniture() { continue; }
            session.observe_core(api, ticks);
            if now >= session.next {
                let opened =
                    session.pump_with_icon(api, app, now, ready, observed, home, || prepare(app));
                launch = launch.or(opened);
            }
        }
        let screen = self.screen(observed);
        let ids = [self.mart.id, self.kea.id];
        let active = (sample.is_some() || self.control.enabled) && (menu::phone_page_open() || crate::phonebridge::shell_active());
        self.control.sync(api, sample, screen, ids, launch, active)
    }

    #[cfg(windows)]
    fn pump_foldered(&mut self, api: &GameUi, ticks: u64, now: u64, ready: bool, observed: Screen, bridge: crate::phonebridge::Snapshot) -> Option<u32> {
        if self.mart.core.is_some_and(|(ctx, last)| ctx != api.ctx as usize || ticks < last) {
            self.control.reset();
        }
        let sample = api.snapshot();
        let home = sample.as_ref().map(|s| s.as_ref().is_ok_and(lifecycle::State::registered));
        for (index, (session, id)) in [(&mut self.mart, bridge.ids[0]), (&mut self.kea, bridge.ids[1])].into_iter().enumerate() {
            let id = if index == 1 && !crate::shopfeatures::furniture() { None } else { id };
            session.observe_core(api, ticks);
            session.next = now + 16;
            session.suspended = true;
            session.home = home.unwrap_or(false);
            if ready {
                session.id = id;
                session.picture = id.map(|_| 1);
            } else {
                session.id = None;
                session.picture = None;
            }
        }
        let screen = if home == Some(true) { Screen::Home } else { self.screen(observed) };
        let ids = [bridge.ids[0], if crate::shopfeatures::furniture() { bridge.ids[1] } else { None }];
        let active = (sample.is_some() || self.control.enabled) && menu::phone_page_open();
        self.control.sync(api, sample, screen, ids, None, active)
    }

    fn suspend(&mut self, now: u64) {
        let blocked = self.control.enabled;
        self.control.reset();
        self.control.blocked = blocked;
        for session in [&mut self.mart, &mut self.kea] {
            session.suspend();
            session.next = now + 1_000;
        }
    }
}

static SESSION: OnceLock<Mutex<Apps>> = OnceLock::new();

pub(super) fn enable(observer: bool) {
    SESSION.get_or_init(|| {
        let session = || Session {
            observer,
            ..Session::default()
        };
        Mutex::new(Apps {
            mart: session(),
            kea: session(),
            ..Apps::default()
        })
    });
}

pub(super) fn tick(now: u64, observed: Screen) -> (Screen, Option<u32>) {
    let Some(session) = SESSION.get() else {
        return (observed, None);
    };
    let Ok(mut apps) = session.try_lock() else {
        return (menu::screen(), None);
    };
    #[cfg(windows)]
    poll_apps(&mut apps, now, observed)
}

fn poll_apps(apps: &mut Apps, now: u64, observed: Screen) -> (Screen, Option<u32>) {
    #[cfg(windows)]
    {
        crate::phonebridge::tick();
        with_api(|api, _, _| {
            ensure_map_filters(api);
            if crate::phonebridge::shell_enabled() { publish_shell_page(api); }
        });
    }
    if now < apps.mart.next.min(apps.kea.next) {
        return (apps.screen(observed), None);
    }
    #[cfg(windows)]
    let folder = crate::phonebridge::folder_present();
    #[cfg(not(windows))]
    let folder = false;
    let launch = with_api(|api, ticks, module| {
        if folder != apps.folder {
            if folder {
                for session in [&mut apps.mart, &mut apps.kea] {
                    if let Some(id) = session.id { session.retire(api, id); }
                }
            }
            for session in [&mut apps.mart, &mut apps.kea] { session.suspend(); }
            apps.control.reset();
            apps.folder = folder;
        }
        if folder {
            #[cfg(windows)]
            {
                if now >= apps.folder_icon_next {
                    for (i, app) in [PANDAMART, PANDAKEA].into_iter().enumerate() {
                        if app.name == PANDAKEA.name && !crate::shopfeatures::furniture() { continue; }
                        if apps.folder_icons[i] { continue; }
                        match module.prepare_icon(app) {
                            Ok(()) => apps.folder_icons[i] = true,
                            Err(error) => {
                                tracing::warn!("phone bridge: could not stage {}: {error}", app.icon.to_string_lossy());
                                apps.folder_icon_next = now + 5_000;
                            }
                        }
                    }
                }
                apps.pump_foldered(api, ticks, now, crate::modsave::ready(), observed, crate::phonebridge::snapshot())
            }
            #[cfg(not(windows))]
            unreachable!()
        } else {
            apps.pump(api, ticks, now, crate::modsave::ready(), observed, |app| {
                module.prepare_icon(app)
            })
        }
    });
    if launch.is_none() {
        // Older VISE builds have no export. Keep their existing observer
        // and direct grid fill. Never poll an old id in a reloaded core.
        apps.suspend(now);
    }
    #[cfg(windows)]
    let launch = if !folder {
        if let Some(Some(id)) = launch {
            let app = if apps.mart.id == Some(id) { Some("mart") } else if apps.kea.id == Some(id) { Some("kea") } else { None };
            if let Some(app) = app {
                if crate::phonebridge::shell_ready() {
                    let payload = if app == "mart" { "{\"app\":\"mart\"}" } else { "{\"app\":\"kea\"}" };
                    if crate::viseplugin::emit_event("pandamart:phone:shell:open", payload) {
                        crate::phonebridge::shell_forwarded();
                    } else {
                        tracing::warn!("phone bridge: could not forward native launch to VISE shell");
                    }
                } else {
                    tracing::warn!("phone bridge: native launch ignored; VISE phone shell is not ready. Install pandamart_phone_bridge.luau in VISE scripts");
                }
                None
            } else { None }
        } else { launch.flatten() }
    } else { launch.flatten() };
    #[cfg(not(windows))]
    let launch = launch.flatten();
    menu::set_vise_app(apps.mart.display_id(), apps.mart.picture.is_some());
    // No legacy Pandakea grid fill, so never publish the suspension marker.
    menu::set_pandakea_app(apps.kea.id);
    menu::vise_lifecycle(
        apps.control.enabled && (apps.mart.id.is_some() || apps.kea.id.is_some()),
        apps.control.blocked,
    );
    (apps.screen(observed), launch)
}

#[cfg(all(test, windows))]
fn foldered_for_test(apps: &mut Apps, api: &GameUi, now: u64, observed: Screen, ids: [Option<u32>; 2]) -> Option<u32> {
    apps.pump_foldered(api, 100, now, true, observed, crate::phonebridge::Snapshot { ids })
}

#[cfg(test)]
mod tests {
    use super::*;
    static LOGO_TEST: Mutex<()> = Mutex::new(());

    #[test]
    fn shell_page_serializes_a_window_and_escapes_catalog_text() {
        use larp_gpu::phonescreen::{Page, Row, RowKind};
        let mut rows: Vec<Row> = (0..20).map(|i| Row::item(None, format!("Row {i}"))).collect();
        rows[12] = Row { detail: Some("line\n\"quoted\"\\end".into()), ..Row::of(RowKind::Button, None, "Buy") };
        let page = Page { title: "A \"title\"".into(), tabs: vec!["Homes".into()], tab: 0, chosen: Some(12), rows, page_size: 7, ..Page::default() };
        let out = shell_payload(&GameUi::default(), &page, "mart");
        assert!(out.contains("\"title\":\"A \\\"title\\\"\""));
        assert!(out.contains("\"start\":7"));
        assert!(out.contains("\"page_size\":7"));
        assert!(out.contains("\"total\":20"));
        assert!(out.contains("\"chosen\":12"));
        assert!(out.contains("\"label\":\"Buy\""));
        assert!(out.contains("\"label\":\"Row 13\""));
        assert!(!out.contains("\"label\":\"Row 6\""));
        assert!(!out.contains("\"label\":\"Row 14\""));
        assert!(out.contains("line\\n\\\"quoted\\\"\\\\end"));
        assert!(out.contains("\"kind\":\"button\""));
        assert!(out.contains("\"root\":true"));
    }

    #[test]
    fn detail_pages_do_not_paginate_states_and_gallery_photos_have_a_position() {
        use larp_gpu::phonescreen::{Page, Row, RowKind};
        let rows = (0..11).map(|i| Row::of(RowKind::State, None, format!("Status {i}"))).collect();
        let page = Page { title: "Business".into(), back: true, chosen: Some(9), rows, compact: true, gallery: true, gallery_index: 2, gallery_count: 4, gallery_label: Some("Photo 3".into()), ..Page::default() };
        let out = shell_payload(&GameUi::default(), &page, "mart");
        assert!(out.contains("\"page_size\":0"));
        assert!(out.contains("\"compact\":true"));
        assert!(out.contains("\"start\":0"));
        assert!(out.contains("\"total\":11"));
        assert!(out.contains("\"label\":\"Status 0\""));
        assert!(out.contains("\"label\":\"Status 10\""));
        assert!(out.contains("\"gallery\":true"));
        assert!(out.contains("\"gallery_index\":2"));
        assert!(out.contains("\"gallery_count\":4"));
        assert!(out.contains("\"gallery_label\":\"Photo 3\""));
        assert!(out.contains("\"sort\":null"));
    }

    #[test]
    fn department_windows_only_serialize_the_visible_art_and_rows() {
        use larp_gpu::phonescreen::{Page, Row, Showroom};
        let rows = (0..20).map(|i| Row::item(None, format!("Department {i}"))).collect();
        let page = Page { title: "Living & seating".into(), back: true, chosen: Some(8), rows, page_size: 5, showroom: Some(Showroom::Departments((0..20).collect())), ..Page::default() };
        let out = shell_payload(&GameUi::default(), &page, "kea");
        assert!(out.contains("\"total\":20"));
        assert!(out.contains("\"start\":5"));
        assert!(out.contains("\"label\":\"Department 5\""));
        assert!(out.contains("\"label\":\"Department 9\""));
        assert!(!out.contains("\"label\":\"Department 4\""));
        assert!(!out.contains("\"label\":\"Department 10\""));
        assert!(out.contains("\"art_id\":8"));
        assert!(out.contains("\"art_id\":9"));
        assert!(!out.contains("\"art_id\":10"));
    }

    #[test]
    fn furniture_product_windows_offer_sorting_without_a_preview() {
        use larp_gpu::phonescreen::{Page, Row, Showroom};
        let rows = (0..8).map(|i| Row::item(None, format!("Product {i}"))).collect();
        let page = Page { title: "Music room".into(), back: true, chosen: Some(0), rows, page_size: 5, showroom: Some(Showroom::Products((0..8).collect())), ..Page::default() };
        let out = shell_payload(&GameUi::default(), &page, "kea");
        assert!(out.contains("\"sort\":\"sort\""));
        assert!(out.contains("\"page_size\":5"));
        assert!(out.contains("\"label\":\"Product 4\""));
        assert!(!out.contains("\"label\":\"Product 5\""));
    }

    #[test]
    fn shell_branding_uploads_each_embedded_logo_once() {
        let _guard = LOGO_TEST.lock().unwrap();
        use std::sync::atomic::{AtomicU32, Ordering};
        static CALLS: AtomicU32 = AtomicU32::new(0);
        unsafe extern "C" fn upload(_: *mut c_void, name: *const c_char, w: u32, h: u32, rgba: *const u8, len: usize, key: *mut u64) -> i32 {
            let name = unsafe { CStr::from_ptr(name) }.to_str().unwrap();
            assert!(matches!(name, "pandamart_shell_logo" | "pandakea_shell_logo"));
            assert_eq!(w, h);
            assert_eq!(len, (w * h * 4) as usize);
            assert!(unsafe { std::slice::from_raw_parts(rgba, len) }.chunks_exact(4).any(|p| p[3] == 0));
            CALLS.fetch_add(1, Ordering::Relaxed);
            unsafe { *key = if name == "pandamart_shell_logo" { 123 } else { 456 } };
            OK
        }
        let api = GameUi { ctx: 0x1234usize as *mut c_void, picture_rgba: Some(upload), ..GameUi::default() };
        assert_eq!(shell_logo(&api, "mart").unwrap().0, "0x000000000000007B");
        assert_eq!(shell_logo(&api, "mart").unwrap().0, "0x000000000000007B");
        assert_eq!(shell_logo(&api, "kea").unwrap().0, "0x00000000000001C8");
        assert_eq!(CALLS.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn category_glyphs_share_one_transparent_atlas_and_keep_row_and_tab_indices() {
        let _guard = LOGO_TEST.lock().unwrap();
        use larp_gpu::phonescreen::{Page, Row};
        use std::sync::atomic::{AtomicU32, Ordering};
        static CALLS: AtomicU32 = AtomicU32::new(0);
        unsafe extern "C" fn upload(_: *mut c_void, name: *const c_char, w: u32, h: u32, rgba: *const u8, len: usize, key: *mut u64) -> i32 {
            let name = unsafe { CStr::from_ptr(name) };
            if name == c"pandamart_shell_logo" { unsafe { *key = 456 }; return OK; }
            assert_eq!(name, c"pandamart_shell_category_icons");
            assert_eq!((w, h), (512, 256));
            assert_eq!(len, (w * h * 4) as usize);
            assert!(unsafe { std::slice::from_raw_parts(rgba, len) }.chunks_exact(4).any(|p| p[3] == 0));
            assert!(unsafe { std::slice::from_raw_parts(rgba, len) }.chunks_exact(4).any(|p| p[3] == 255));
            CALLS.fetch_add(1, Ordering::Relaxed);
            unsafe { *key = 789 };
            OK
        }
        let api = GameUi { ctx: 0x12345usize as *mut c_void, picture_rgba: Some(upload), ..GameUi::default() };
        let page = Page { title: "PandaMart".into(), tabs: vec!["Vehicles".into(), "Homes".into()], tab_icons: vec!['\u{1f697}', '\u{1f3e0}'], rows: vec![Row::item(Some('\u{1f3e0}'), "Homes"), Row::item(Some('?'), "Unknown")], ..Page::default() };
        let out = shell_payload(&api, &page, "mart");
        assert!(out.contains("\"tab_icons\":[0,7]"));
        assert!(out.contains("\"icons\":{\"key\":\"0x0000000000000315\",\"name\":\"pandamart_shell_category_icons\",\"w\":512,\"h\":256}"));
        assert!(out.contains("\"icon\":7"));
        assert!(out.contains("\"icon\":null"));
        assert!(shell_payload(&api, &page, "mart").contains("\"icon\":7"));
        assert_eq!(CALLS.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn custom_map_rows_reuse_the_root_and_link_every_style_to_its_filter() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static CHILDREN: AtomicUsize = AtomicUsize::new(0);
        unsafe extern "C" fn row(_: *mut c_void, desc: *const MapRowDesc, id: *mut u32) -> i32 {
            let desc = unsafe { &*desc };
            assert_eq!(desc.size as usize, size_of::<MapRowDesc>());
            let row_name = unsafe { CStr::from_ptr(desc.name) }.to_str().unwrap();
            if row_name == "pandamart.map" {
                assert_eq!(desc.parent, 0);
                assert!(!desc.rgba.is_null() && desc.width == 128 && desc.height == 128);
                unsafe { *id = 100 };
            } else {
                assert_eq!(desc.parent, 100);
                assert_eq!((desc.flags, desc.reserved, desc.width, desc.height), (0, 0, 0, 0));
                assert!(desc.rgba.is_null() && desc.image.is_null());
                let label = unsafe { CStr::from_ptr(desc.label) }.to_str().unwrap();
                let at = CHILDREN.fetch_add(1, Ordering::Relaxed);
                let (name, token) = match at {
                    0 => ("vice_city", "Vice City"),
                    1 => ("vice_beach", "Vice Beach"),
                    2 => ("west_vice_dale", "West Vice-Dale"),
                    3 => ("leonard", "Leonard"),
                    4 => ("kelly", "Kelly"),
                    5 => ("mariana", "Mariana"),
                    6 => ("lummox", "Lummox"),
                    7 => ("keys", "Keys & islands"),
                    8 => ("empire", "~BLIP_AMBIENT_BAG_DRUG~ Empire"),
                    _ => panic!("unexpected map category"),
                };
                assert_eq!(label, token);
                assert!(!label.starts_with(' '));
                assert_eq!(row_name, format!("pandamart.map.{name}"));
                unsafe { *id = 101 + at as u32 };
            }
            OK
        }
        unsafe extern "C" fn style(_: *mut c_void, desc: *const MapStyleDesc, id: *mut u32) -> i32 {
            let desc = unsafe { &*desc };
            assert_eq!(desc.size as usize, size_of::<MapStyleDesc>());
            assert_eq!(desc.flags, 10);
            assert_eq!(desc.parent != 0, desc.sprite != 42);
            assert_eq!(desc.frame_color, if desc.category == 109 { MapCategory::Empire.color() } else { MapCategory::ViceCity.color() });
            assert!(desc.category > 100 && desc.sprite != 0);
            unsafe { *id = 900 + desc.sprite + (desc.parent & 0xff) };
            OK
        }
        let api = GameUi { size: size_of::<GameUi>() as u32, ctx: 1usize as *mut c_void, map_row_add: Some(row), map_style_add: Some(style), ..GameUi::default() };
        let mut rows = MapRows::default();
        assert_eq!(rows.register(&api, MapCategory::ViceCity, 42, 0), Some(942));
        assert_eq!(rows.register(&api, MapCategory::ViceCity, 42, 0), Some(942));
        assert_eq!(rows.register(&api, MapCategory::ViceCity, 43, 0xe87f_c040), Some(1007));
        assert_eq!(rows.register(&api, MapCategory::ViceCity, 43, 0x493f_e1fe), Some(1197));
        assert_eq!(CHILDREN.load(Ordering::Relaxed), 8);
        rows.ensure_empire(&api, true);
        assert_eq!(CHILDREN.load(Ordering::Relaxed), 9);
        assert_eq!(rows.register(&api, MapCategory::Empire, 45, 0xfa79_d23f), Some(1008));
        assert_eq!(MapCategory::Empire.color(), 0xb88bff);
        assert_eq!(rows.root, Some(100));
        assert_eq!(rows.styles.len(), 4);
    }

    #[test]
    fn map_rows_register_before_any_marker_style_and_retry_partial_failures() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static CALLS: AtomicUsize = AtomicUsize::new(0);
        unsafe extern "C" fn row(_: *mut c_void, desc: *const MapRowDesc, id: *mut u32) -> i32 {
            let name = unsafe { CStr::from_ptr((*desc).name) }.to_str().unwrap();
            if name == "pandamart.map" { unsafe { *id = 100 }; return OK; }
            let at = CALLS.fetch_add(1, Ordering::Relaxed);
            if name == "pandamart.map.mariana" && at == 5 { return UNAVAILABLE; }
            unsafe { *id = 101 + at as u32 };
            OK
        }
        let api = GameUi { size: size_of::<GameUi>() as u32, ctx: 2usize as *mut c_void, map_row_add: Some(row), ..GameUi::default() };
        let mut rows = MapRows::default();
        assert_eq!(rows.ensure_rows(&api), Some(100));
        assert_eq!(rows.categories[MapCategory::Mariana.index()], None);
        assert_eq!(rows.styles.len(), 0);
        rows.ensure_filters(&api);
        assert_eq!(rows.ensure_rows(&api), Some(100));
        assert!(rows.categories.iter().enumerate().all(|(i, v)| i == MapCategory::Empire.index() || v.is_some()));
        assert_eq!(rows.categories[MapCategory::Empire.index()], None);
        assert_eq!(CALLS.load(Ordering::Relaxed), 9);
        assert_eq!(rows.ensure_rows(&api), Some(100));
        assert_eq!(CALLS.load(Ordering::Relaxed), 9);
    }

    #[test]
    fn home_style_is_registered_with_its_row_before_markers_exist() {
        unsafe extern "C" fn row(_: *mut c_void, desc: *const MapRowDesc, id: *mut u32) -> i32 {
            let name = unsafe { CStr::from_ptr((*desc).name) }.to_str().unwrap();
            let order = MAP_CATEGORIES.iter().position(|category| category.row().0.to_str().unwrap() == name);
            unsafe { *id = if name == "pandamart.map" { 100 } else { 102 + order.unwrap() as u32 } };
            OK
        }
        unsafe extern "C" fn style(_: *mut c_void, desc: *const MapStyleDesc, id: *mut u32) -> i32 {
            let desc = unsafe { &*desc };
            assert!((102..=109).contains(&desc.category));
            assert_eq!(desc.sprite, crate::shopmap::HOME_SPRITE);
            assert_eq!(desc.parent, 0);
            unsafe { *id = 200 + desc.category - 102 };
            OK
        }
        let api = GameUi { size: size_of::<GameUi>() as u32, ctx: 3usize as *mut c_void, map_row_add: Some(row), map_style_add: Some(style), ..GameUi::default() };
        let mut rows = MapRows::default();
        rows.ensure_filters(&api);
        assert!(rows.categories.iter().enumerate().all(|(i, v)| i == MapCategory::Empire.index() || v.is_some()));
        assert_eq!(rows.styles, MAP_CATEGORIES.iter().filter(|c| **c != MapCategory::Empire).map(|c| (c.index(), crate::shopmap::HOME_SPRITE, 0, 200 + c.index() as u32)).collect::<Vec<_>>());
        rows.ensure_filters(&api);
        assert_eq!(rows.styles.len(), 8);
    }

    #[test]
    fn unavailable_root_picture_does_not_block_map_filters() {
        unsafe extern "C" fn row(_: *mut c_void, desc: *const MapRowDesc, id: *mut u32) -> i32 {
            let desc = unsafe { &*desc };
            if desc.parent == 0 {
                if !desc.rgba.is_null() { return UNSUPPORTED; }
                unsafe { *id = 100 };
            } else {
                assert_eq!(desc.parent, 100);
                unsafe { *id = 101 };
            }
            OK
        }
        let api = GameUi { size: size_of::<GameUi>() as u32, ctx: 4usize as *mut c_void, map_row_add: Some(row), ..GameUi::default() };
        let mut rows = MapRows::default();
        assert_eq!(rows.ensure_rows(&api), Some(100));
        assert!(rows.categories.iter().enumerate().all(|(i, v)| i == MapCategory::Empire.index() || v.is_some()));
    }

    #[test]
    fn empire_row_is_added_and_removed_with_the_business_gate() {
        unsafe extern "C" fn row(_: *mut c_void, desc: *const MapRowDesc, id: *mut u32) -> i32 {
            let name = unsafe { CStr::from_ptr((*desc).name) }.to_str().unwrap();
            unsafe { *id = if name == "pandamart.map" { 100 } else if name == "pandamart.map.empire" { 105 } else { 101 } };
            OK
        }
        unsafe extern "C" fn remove(_: *mut c_void, id: u32) -> i32 { assert_eq!(id, 105); OK }
        let api = GameUi { size: size_of::<GameUi>() as u32, ctx: 5usize as *mut c_void, map_row_add: Some(row), map_row_remove: Some(remove), ..GameUi::default() };
        let mut rows = MapRows::default();
        rows.ensure_rows(&api);
        assert_eq!(rows.categories[MapCategory::Empire.index()], None);
        rows.ensure_empire(&api, true);
        assert_eq!(rows.categories[MapCategory::Empire.index()], Some(105));
        rows.ensure_empire(&api, false);
        assert_eq!(rows.categories[MapCategory::Empire.index()], None);
    }

    const ID: u32 = 0x4c41_5003;
    const KEA_ID: u32 = ID + 1;
    const KEA_PICTURE: u64 = 0x3456_789a_bcde_f099;
    const PICTURE: u64 = 0x3456_789a_bcde_f012;

    #[derive(Default)]
    struct Host {
        home: bool,
        replacement: Option<u32>,
        add_status: i32,
        adds: usize,
        icon: u64,
        kea_icon: u64,
        missing: Option<u32>,
        picture_status: i32,
        loads: usize,
        released: u64,
        reject_picture: bool,
        polled: u32,
        result: u32,
        poll_status: i32,
        removed: u32,
        remove_status: i32,
    }

    // The mock host and its output cells remain live during each call.
    unsafe extern "C" fn add(
        ctx: *mut c_void,
        name: *const c_char,
        label: *const c_char,
        icon: u64,
        id: *mut u32,
    ) -> i32 {
        let h = unsafe { &mut *ctx.cast::<Host>() };
        h.adds += 1;
        let name = unsafe { CStr::from_ptr(name) };
        let label = unsafe { CStr::from_ptr(label) };
        let app_id = if name == c"pandamart.phone" && label == c"PandaMart" {
            h.icon = icon;
            h.replacement.unwrap_or(ID)
        } else if name == c"pandakea.phone" && label == c"Pandakea" {
            h.kea_icon = icon;
            KEA_ID
        } else {
            return NOT_FOUND;
        };
        if h.reject_picture && icon != STOCK_ICON {
            return UNSUPPORTED;
        }
        if icon != 0 && matches!(h.add_status, OK | UNAVAILABLE) {
            unsafe { *id = app_id };
        }
        h.add_status
    }

    unsafe extern "C" fn load(
        ctx: *mut c_void,
        path: *const c_char,
        name: *const c_char,
        key: *mut u64,
    ) -> i32 {
        let h = unsafe { &mut *ctx.cast::<Host>() };
        h.loads += 1;
        let path = unsafe { CStr::from_ptr(path) };
        let name = unsafe { CStr::from_ptr(name) };
        let picture = if path == c"pandamart-icon.png" && name == c"pandamart_phone_icon" {
            PICTURE
        } else if path == c"pandakea-icon.png" && name == c"pandakea_phone_icon" {
            KEA_PICTURE
        } else {
            return NOT_FOUND;
        };
        unsafe { *key = picture };
        h.picture_status
    }

    unsafe extern "C" fn release(ctx: *mut c_void, key: u64) -> i32 {
        unsafe { (*ctx.cast::<Host>()).released = key };
        OK
    }

    unsafe extern "C" fn remove(ctx: *mut c_void, id: u32) -> i32 {
        let h = unsafe { &mut *ctx.cast::<Host>() };
        h.removed = id;
        h.remove_status
    }

    unsafe extern "C" fn is_open(ctx: *mut c_void, result: *mut i32) -> i32 {
        unsafe { *result = i32::from((*ctx.cast::<Host>()).home) };
        OK
    }

    unsafe extern "C" fn poll(ctx: *mut c_void, id: u32, result: *mut u32) -> i32 {
        let h = unsafe { &mut *ctx.cast::<Host>() };
        h.polled = id;
        if h.missing == Some(id) {
            return NOT_FOUND;
        }
        if h.result == id {
            unsafe { *result = std::mem::take(&mut h.result) };
        }
        h.poll_status
    }

    fn table(host: &mut Host) -> GameUi {
        GameUi {
            size: size_of::<GameUi>() as u32,
            version: 1,
            available: 1,
            ctx: std::ptr::from_mut(host).cast(),
            add: Some(add),
            remove: Some(remove),
            is_open: Some(is_open),
            poll: Some(poll),
            ..GameUi::default()
        }
    }

    #[test]
    fn gameui_prefix_matches_win64_v1_and_rejects_partial_tables() {
        use std::mem::offset_of;
        assert_eq!(offset_of!(CoreStatus, ticks), 24);
        assert_eq!(size_of::<CoreStatus>(), 40);
        assert_eq!(offset_of!(GameUi, ctx), 16);
        assert_eq!(offset_of!(GameUi, add), 144);
        assert_eq!(offset_of!(GameUi, remove), 152);
        assert_eq!(offset_of!(GameUi, picture_load), 288);
        assert_eq!(offset_of!(GameUi, picture_release), 296);
        assert_eq!(offset_of!(GameUi, is_open), 336);
        assert_eq!(offset_of!(GameUi, poll), 384);
        assert_eq!(offset_of!(GameUi, mission_flag_get_through_phone_lock), 392);
        assert_eq!(offset_of!(GameUi, save_data_get), 416);
        assert_eq!(offset_of!(GameUi, save_data_set), 424);
        assert_eq!(offset_of!(GameUi, phone_label_watch_through_phone_call_state), 432);
        assert_eq!(offset_of!(GameUi, map_style_add), 512);
        assert_eq!(offset_of!(GameUi, map_row_add), 544);
        assert_eq!(offset_of!(GameUi, picture_rgba), 592);
        assert_eq!(offset_of!(GameUi, phone_grid_snapshot), 600);
        assert_eq!(offset_of!(GameUi, map_sprite_swap), 608);
        assert_eq!(offset_of!(GameUi, text_set_through_text_clear), 616);
        assert_eq!(offset_of!(GameUi, phone_screen_state), 632);
        assert_eq!(offset_of!(GameUi, phone_overlay_set), 640);
        assert_eq!(size_of::<GameUi>(), 648);
        let mut h = Host::default();
        let mut api = table(&mut h);
        assert!(api.supported());
        api.size = 392;
        assert!(api.supported());
        assert!(!api.lifecycle());
        api.size -= 1;
        assert!(!api.supported());
        api.size += 1;
        api.version = 2;
        assert!(!api.supported());
        api.version = 1;
        api.poll = None;
        assert!(!api.supported());
    }

    fn pictures(h: &mut Host) -> GameUi {
        GameUi {
            picture_load: Some(load),
            picture_release: Some(release),
            ..table(h)
        }
    }

    #[test]
    fn folder_ids_are_not_polled_or_removed_natively_and_shell_launches_are_not_replayed() {
        let mut h = Host::default();
        let mut apps = Apps::default();
        let api = table(&mut h);
        let ids = [Some(0x4644_0001), Some(0x4644_0002)];
        assert_eq!(foldered_for_test(&mut apps, &api, 0, Screen::Away, ids), None);
        assert_eq!((h.adds, h.polled, h.removed), (0, 0, 0));
        assert_eq!(apps.mart.display_id(), Some(ids[0].unwrap()));
        assert_eq!(apps.kea.display_id(), Some(ids[1].unwrap()));
        h.home = true;
        assert_eq!(foldered_for_test(&mut apps, &api, 20, Screen::Home, ids), None);
        assert_eq!(foldered_for_test(&mut apps, &api, 40, Screen::Home, ids), None);
        assert_eq!((h.adds, h.polled, h.removed), (0, 0, 0));
    }

    #[test]
    fn two_queued_tiles_get_separate_pictures_and_poll_their_own_launches() {
        let mut h = Host {
            add_status: UNAVAILABLE,
            ..Host::default()
        };
        let mut apps = Apps::default();
        let api = pictures(&mut h);
        let prepare = |_: App| Ok(());
        assert_eq!(apps.pump(&api, 100, 0, true, Screen::Away, prepare), None);
        assert_eq!((h.loads, h.adds), (2, 2));
        assert_eq!((h.icon, h.kea_icon), (PICTURE, KEA_PICTURE));
        assert_eq!((apps.mart.id, apps.kea.id), (Some(ID), Some(KEA_ID)));
        h.home = true;
        for (tick, event) in [(1, KEA_ID), (2, ID), (3, 0), (4, KEA_ID)] {
            h.result = event;
            assert_eq!(
                apps.pump(&api, 100 + tick, 20 * tick, true, Screen::Home, prepare),
                (event != 0).then_some(event)
            );
        }
        // Removing one id leaves the other picture and launches intact.
        h.missing = Some(KEA_ID);
        h.result = ID;
        assert_eq!(
            apps.pump(&api, 105, 100, true, Screen::Home, prepare),
            Some(ID)
        );
        assert_eq!((apps.mart.id, apps.kea.id), (Some(ID), None));
        assert_eq!(
            (h.released, apps.mart.picture),
            (KEA_PICTURE, Some(PICTURE))
        );
        h.result = ID;
        assert_eq!(
            apps.pump(&api, 106, 120, true, Screen::Home, prepare),
            Some(ID)
        );
        assert_eq!(h.adds, 2);
        apps.pump(&api, 107, 140, false, Screen::Away, prepare);
        assert_eq!((h.removed, h.released), (ID, PICTURE));
    }

    #[test]
    fn missing_pandakea_icon_does_not_lose_the_mart_picture_or_replay_closed_events() {
        let mut h = Host::default();
        let api = pictures(&mut h);
        let mut apps = Apps::default();
        let prepare = |app: App| {
            if app.name == PANDAKEA.name {
                Err(io::ErrorKind::PermissionDenied.into())
            } else {
                Ok(())
            }
        };
        h.result = KEA_ID;
        assert_eq!(apps.pump(&api, 100, 0, true, Screen::Away, prepare), None);
        assert_eq!((h.icon, h.kea_icon), (PICTURE, STOCK_ICON));
        assert_eq!((h.adds, h.loads), (2, 1));
        h.home = true;
        assert_eq!(apps.pump(&api, 101, 20, true, Screen::Home, prepare), None);
        h.result = KEA_ID;
        assert_eq!(
            apps.pump(&api, 102, 40, true, Screen::Home, prepare),
            Some(KEA_ID)
        );
        apps.suspend(40);
        assert_eq!((apps.mart.id, apps.kea.id), (None, None));
        assert_eq!((apps.mart.picture, apps.kea.picture), (None, None));
        h.result = KEA_ID;
        h.polled = 0;
        assert_eq!(apps.pump(&api, 1, 1040, true, Screen::Home, prepare), None);
        assert_eq!((h.polled, h.removed, h.released), (0, 0, 0));
    }

    #[test]
    fn native_icon_kept_until_queued_tile_is_removed() {
        let mut h = Host {
            add_status: UNAVAILABLE,
            ..Host::default()
        };
        let mut s = Session::default();
        s.pump(&pictures(&mut h), 0, true, Screen::Away);
        assert_eq!(
            (s.id, s.picture, h.icon),
            (Some(ID), Some(PICTURE), PICTURE)
        );
        h.home = true;
        h.result = ID;
        assert_eq!(s.pump(&pictures(&mut h), 20, true, Screen::Home), Some(ID));
        h.remove_status = UNAVAILABLE;
        s.pump(&pictures(&mut h), 40, false, Screen::Away);
        assert_eq!((h.loads, h.adds, h.released), (1, 1, 0));
        h.remove_status = OK;
        s.pump(&pictures(&mut h), 300, false, Screen::Away);
        assert_eq!((s.id, s.picture, h.released), (None, None, PICTURE));
    }

    #[test]
    fn missing_image_unavailable_loader_or_refused_key_keeps_overlay_on_one_tile() {
        for case in 0..4 {
            let mut h = Host {
                picture_status: if case == 2 { UNSUPPORTED } else { OK },
                reject_picture: case == 3,
                ..Host::default()
            };
            let mut s = Session::default();
            let api = if case == 0 {
                table(&mut h)
            } else {
                pictures(&mut h)
            };
            s.pump_with_icon(&api, PANDAMART, 0, true, Screen::Away, None, || {
                if case == 1 {
                    Err(io::ErrorKind::PermissionDenied.into())
                } else {
                    Ok(())
                }
            });
            assert_eq!((s.id, s.picture, h.icon), (Some(ID), None, STOCK_ICON));
            assert_eq!(h.loads, usize::from(case >= 2));
            assert_eq!(h.adds, if case == 3 { 2 } else { 1 });
            assert_eq!(h.released, if case == 3 { PICTURE } else { 0 });
        }
    }

    #[test]
    fn scripts_path_is_scoped_to_vise_configuration() {
        assert_eq!(scripts_dir("").unwrap(), Path::new("scripts"));
        let ini = "[VISE]\nScripts_dir = custom/apps ; foo\n[luau]\nscripts_dir = other";
        assert_eq!(scripts_dir(ini).unwrap(), Path::new("custom/apps"));
        for bad in [
            "../outside",
            "scripts/../../outside",
            "C:/outside",
            "/tmp",
            "",
        ] {
            assert!(scripts_dir(&format!("scripts_dir = {bad}")).is_err());
        }
    }

    #[test]
    fn existing_icon_is_verified_and_never_overwritten() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!("pandamart-icon-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        for app in [PANDAMART, PANDAKEA] {
            stage_icon(&dir, app).unwrap();
            stage_icon(&dir, app).unwrap();
        }
        let kea = dir.join("scripts/pandakea-icon.png");
        assert_eq!(fs::read(&kea).unwrap(), (PANDAKEA.png)());
        let path = dir.join("scripts").join("pandamart-icon.png");
        let mut changed = fs::read(&path).unwrap();
        changed[0] ^= 1;
        fs::write(&path, &changed).unwrap();
        assert!(stage_icon(&dir, PANDAMART).is_err());
        stage_icon(&dir, PANDAKEA).unwrap();
        fs::remove_file(kea).unwrap();
        assert_eq!(fs::read(&path).unwrap(), changed);
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir.join("scripts")).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn queued_registration_survives_reopens_and_only_our_live_launch_is_used() {
        let mut h = Host {
            add_status: UNAVAILABLE,
            ..Host::default()
        };
        let mut s = Session {
            observer: true,
            ..Session::default()
        };
        assert_eq!(s.pump(&table(&mut h), 0, true, Screen::Away), None);
        assert_eq!(s.id, Some(ID));
        h.home = true;
        h.result = ID + 1;
        assert_eq!(s.pump(&table(&mut h), 20, true, Screen::Home), None);
        assert_eq!(h.polled, ID);
        h.result = ID;
        assert_eq!(s.pump(&table(&mut h), 40, true, Screen::App(7)), None);
        h.result = ID;
        h.home = false;
        assert_eq!(s.pump(&table(&mut h), 60, true, Screen::Away), None);
        h.home = true;
        assert_eq!(s.pump(&table(&mut h), 80, true, Screen::Home), None);
        h.result = ID;
        assert_eq!(s.pump(&table(&mut h), 100, true, Screen::Home), Some(ID));
        assert_eq!(s.pump(&table(&mut h), 120, true, Screen::Home), None);
        assert_eq!(h.adds, 1);
        assert_eq!(s.pump(&table(&mut h), 140, false, Screen::Away), None);
        assert_eq!(h.removed, ID);
        assert_eq!(s.id, None);
    }

    #[test]
    fn legacy_fill_and_unavailable_events_never_create_two_tiles() {
        let mut h = Host {
            home: true,
            ..Host::default()
        };
        let mut s = Session::default();
        assert_eq!(s.pump(&table(&mut h), 0, true, Screen::Home), None);
        assert_eq!(h.adds, 0);
        h.home = false;
        h.add_status = UNSUPPORTED;
        assert_eq!(s.pump(&table(&mut h), 250, true, Screen::Away), None);
        assert_eq!(s.id, None);
        h.add_status = OK;
        h.poll_status = UNSUPPORTED;
        h.remove_status = UNAVAILABLE;
        assert_eq!(s.pump(&table(&mut h), 5250, true, Screen::Away), None);
        assert_eq!(h.removed, ID);
        assert!(s.retiring && s.id == Some(ID));
        h.remove_status = OK;
        assert_eq!(s.pump(&table(&mut h), 10250, true, Screen::Away), None);
        assert_eq!(s.id, None);
        assert_eq!(h.adds, 2);
    }

    #[test]
    fn getter_gap_or_reload_cannot_claim_another_apps_recycled_id() {
        for gap in [false, true] {
            let mut h = Host::default();
            let mut s = Session::default();
            s.observe_core(&table(&mut h), 1500);
            assert_eq!(s.pump(&table(&mut h), 0, true, Screen::Away), None);
            assert_eq!(s.id, Some(ID));
            h.polled = 0;
            h.home = true;
            h.result = ID; // Another mod owns the recycled id now.
            h.replacement = Some(ID + 1);
            if gap {
                s.suspend();
                s.observe_core(&table(&mut h), 1600);
            } else {
                // Same module and context, but the core tick counter reset.
                s.observe_core(&table(&mut h), 1);
            }
            assert!(s.display_id().is_some() && s.display_id() != Some(ID));
            assert_eq!(s.pump(&table(&mut h), 500, true, Screen::Home), None);
            assert_eq!(s.pump(&table(&mut h), 750, false, Screen::Away), None);
            assert_eq!((h.polled, h.removed), (0, 0));
            h.home = false;
            assert_eq!(s.pump(&table(&mut h), 1000, true, Screen::Away), None);
            assert_eq!((s.id, h.polled), (Some(ID + 1), ID + 1));
            h.home = true;
            h.result = ID;
            assert_eq!(s.pump(&table(&mut h), 1250, true, Screen::Home), None);
            h.result = ID + 1;
            assert_eq!(
                s.pump(&table(&mut h), 1500, true, Screen::Home),
                Some(ID + 1)
            );
            assert_eq!(s.pump(&table(&mut h), 1750, false, Screen::Away), None);
            assert_eq!(h.removed, ID + 1);
        }
    }

    #[test]
    fn api_only_uses_open_state_if_the_legacy_observer_could_not_install() {
        let mut h = Host::default();
        let mut s = Session::default();
        assert_eq!(s.pump(&table(&mut h), 0, true, Screen::Away), None);
        h.home = true;
        h.result = ID;
        assert_eq!(s.pump(&table(&mut h), 50, true, Screen::Away), Some(ID));
        assert_eq!(s.screen(Screen::Away), Screen::Home);
        h.home = false;
        assert_eq!(s.pump(&table(&mut h), 100, true, Screen::Away), None);
        assert_eq!(s.screen(Screen::Away), Screen::Away);
    }
}
