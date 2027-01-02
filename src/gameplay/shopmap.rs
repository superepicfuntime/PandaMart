//! PandaMart's native map markers. Properties stay on the map through a
//! purchase. Their names change in place. Buyers follow the carried load
//! and a marked parking bay follows the player's selection. Temporary
//! pickup objectives track the booked vehicle without changing GPS.
//!
//! Natives [D, Ghidra pm88-pm90, offsets from the image start]:
//! BLIP_ADD_FOR_COORDS 0x44bbfe0 (cell 0 the u32 style hash, cells 1-2
//! the place, x/y then z) -> the new blip's handle (run 92);
//! SET_BLIP_SPRITE 0x44c29c0 (blip, sprite hash, flag); _SET_BLIP_LABEL_KEY
//! 0x44bc690 (blip, text label hash); REMOVE_BLIP 0x44c2080 (a POINTER to
//! the handle, zeroed when removed). A blip is applied a frame later [M,
//! run 184].
//!
//! Two lessons, one from each feature:
//! - Whether a blip is there is read in the title's blip pool (handle =
//!   slot << 8 | generation, the entry's +0x140 holds it): DOES_BLIP_EXIST
//!   answers for the calling script only and said no for blips the pool held
//!   (run 104: each was made again, a leak of 200 blips).
//! - A blip belongs to the script thread that made it and goes when that
//!   script ends (run 180: blips made on passing threads were gone within
//!   seconds). So all blips are made and removed on ONE host thread: of the
//!   threads seen calling the hook in the last 10 s (20 times at least), the
//!   one seen most; it is kept while it is seen every 10 s (run 182: a 3 s
//!   window moved it to a passing thread). A host whose blips vanish
//!   is put on cooldown. A map rebuild must not permanently exclude the
//!   only long-lived script in a save.

use crate::modaddr::{Addr, internal, vise};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

use crate::{shop::call, shopisland};

const BLIP_ADD_FOR_COORDS: Addr = vise::MAP::BLIP_ADD_FOR_COORDS;
const ADD_MODIFIER: Addr = vise::MAP::BLIP_ADD_MODIFIER;
const REMOVE_MODIFIER: Addr = vise::MAP::BLIP_REMOVE_MODIFIER;
const SET_BLIP_SPRITE: Addr = vise::MAP::SET_BLIP_SPRITE;
// VISE/shvi SET_BLIP_COORDS, verified on moving coordinate blips. Only
// the owning script updates a handle after checking its slot generation.
const SET_BLIP_COORDS: Addr = vise::MAP::SET_BLIP_COORDS;
const GET_BLIP_FROM_ENTITY: Addr = vise::MAP::GET_BLIP_FROM_ENTITY;
const GET_BLIP_COORDS: Addr = vise::MAP::GET_BLIP_COORDS;
const SET_BLIP_LABEL: Addr = vise::MAP::_BLIP_SET_TEXT_BY_HASH;
/// The blip pool [D: FUN_140c1c150; shopgoto.rs]: +0 base, +8 stride,
/// +0xc capacity, +0x28 flags (u32 a slot), +0x30 mask.
const BLIP_POOL: Addr = internal::BLIP_POOL;
const REMOVE_BLIP: Addr = vise::MAP::REMOVE_BLIP;
/// GET_ID_OF_THIS_THREAD, GET_HASH_OF_THIS_SCRIPT_NAME (no argument).
const THIS_THREAD: Addr = vise::SCRIPT::GET_ID_OF_THIS_THREAD;
const THIS_SCRIPT: Addr = vise::SCRIPT::GET_HASH_OF_THIS_SCRIPT_NAME;

/// A blip wanted: whose (a property or business key, an empire spot),
/// where, its sprite and its text label (0: the sprite's own name).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Want {
    pub(crate) key: u32,
    pub(crate) at: [f32; 3],
    pub(crate) sprite: u32,
    pub(crate) label: u32,
}

/// The title's safehouse sprite (run 91: "Y Hotel", "Bayside Apartment").
pub(crate) const HOME_SPRITE: u32 = crate::shop::joaat(b"blip_house");

// The style selects the pause-map filter and radar behaviour. A sprite
// alone on style zero produces long-range radar icons with no map category.
// Use the stock property category for all listings and nearby buyers.
const PROPERTY_STYLE: u32 = crate::shop::joaat(b"blip_style_safehouse");
const OBJECTIVE_STYLE: u32 = crate::shop::joaat(b"blip_style_objective");
// The native garage styles select different map and radar behaviour for a
// sale and for an owned garage; both use the same garage sprite.
const GARAGE_SALE_STYLE: u32 = 0xe87f_c040;
const GARAGE_OWNED_STYLE: u32 = 0x493f_e1fe;
const GARAGE_NATIVE_STYLE: u32 = crate::shop::joaat(b"blip_style_garage");
const GARAGE_SPRITE: u32 = crate::shop::joaat(b"blip_garage");
const GARAGE_AMBIENT_SPRITE: u32 = crate::shop::joaat(b"blip_ambient_garage");
const GARAGE_PURCHASED_SPRITE: u32 = crate::shop::joaat(b"blip_garage_purchased");
const BUSINESS_SALE_SPRITE: u32 = crate::shop::joaat(b"blip_store_convenience");
const SALE_MODIFIER: u32 = crate::shop::joaat(b"blip_modifier_cash");
const OWNED_MODIFIER: u32 = crate::shop::joaat(b"blip_modifier_complete");

// Map blips have a separate pool. Never create props or script entities
// for a marker. Leave room for the game's own missions and spawn in batches.
const RESERVE: usize = 32;
// All homes, partnerships, operations, buyers, the airfield, a marked bay
// and the building plots can be present together. Keep the title's own reserve unchanged.
fn limit() -> usize { 46 + shopisland::listed() as usize + 3 + crate::shoprooms::house::most_pins() + garage_count() }
const BATCH: usize = 6;

// One incoming service, one separate landing spot, one vehicle awaiting
// collection. A new request replaces the previous icon in its category.
const SERVICE: u32 = 0x504b_0001;
const LANDING: u32 = 0x504b_0002;
const COLLECTION: u32 = 0x504b_0003;
/// And up from it, one for each building plot.
const PLOT: u32 = 0x504b_0004;

fn pickup(key: u32) -> bool {
    matches!(key, SERVICE | LANDING | COLLECTION)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Collection { Car, Boat, Aircraft }

type Pos = [f32; 3];

fn pickup_markers(
    road: Option<(Pos, bool)>, air: Option<(Pos, bool)>, landing: Option<Pos>,
    dealer: Option<Pos>, ready: Option<(Pos, Collection)>,
) -> Vec<Marker> {
    // Use stock sprite names. Suppress overlapping pickup icons by flat
    // distance, including an aircraft hovering directly above its pad.
    let mut pins: Vec<Marker> = Vec::new();
    let mut add = |key, at: Pos, sprite: &[u8], name| {
        if !at.iter().all(|v| v.is_finite() && v.abs() < 100_000.) || at[2] <= -1000.
            || pins.iter().any(|p| (p.pin.at[0] - at[0]).hypot(p.pin.at[1] - at[1]) < 18.) {
            return;
        }
        let pin = Want { key, at, sprite: crate::shop::joaat(sprite), label: 0 };
        pins.push(Marker::new(pin, name, Status::Destination));
    };
    // An emergency can replace the normal booking between snapshot reads.
    if let Some((at, true)) = road {
        add(SERVICE, at, b"blip_emoji_heart_plus", "PandaMed armored pickup");
    } else if let Some((at, rescue)) = air {
        if rescue {
            add(SERVICE, at, b"blip_emoji_heart_plus", "PandaMed helicopter");
        } else {
            add(SERVICE, at, b"blip_plane", "Helicopter pickup");
        }
        if let Some(at) = landing {
            add(LANDING, at, b"blip_objective", "Helicopter landing point");
        }
    } else if let Some((at, _)) = road {
        add(SERVICE, at, b"blip_taxi_premium", "Chauffeur");
    } else if let Some(at) = dealer {
        add(SERVICE, at, b"blip_ambient_store_gun", "Dealer truck");
    }
    match ready {
        Some((at, Collection::Car)) => add(COLLECTION, at, b"blip_car", "Valet pickup"),
        Some((at, Collection::Boat)) => add(COLLECTION, at, b"blip_boat", "Boat pickup"),
        Some((at, Collection::Aircraft)) => add(COLLECTION, at, b"blip_plane", "Hangar pickup"),
        None => {}
    }
    pins
}

fn same_pickup(a: &Marker, b: &Marker) -> bool {
    pickup(a.pin.key) && a.pin.key == b.pin.key && a.pin.sprite == b.pin.sprite && a.name == b.name
}

fn moved(a: Pos, b: Pos) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) >= 0.5 || (a[2] - b[2]).abs() >= 1.
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Status {
    Destination,
    Owned,
    ForSale,
    Locked,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Marker {
    pin: Want,
    name: String,
    status: Status,
}

impl Marker {
    pub(crate) fn new(pin: Want, name: &str, status: Status) -> Self {
        let name = match (pin.key, status) {
            // The named vacation home uses the exact title on the deed.
            (crate::shopentry::BELVILLE, _) | (_, Status::Destination) => name.to_owned(),
            (crate::shoprooms::gallery::KEY, _) => name.to_owned(),
            (key, _) if crate::business::is_business(key) => name.to_owned(),
            (_, Status::Owned | Status::ForSale) => name.to_owned(),
            (_, Status::Locked) => format!("{name} (Locked)"),
        };
        Self { pin, name, status }
    }

    fn same_pin(&self, other: &Self) -> bool {
        self.pin.key == other.pin.key && self.pin.at == other.pin.at && self.pin.sprite == other.pin.sprite
            && ((self.garage() && other.garage()) || self.style() == other.style())
    }

    fn style(&self) -> u32 {
        if self.garage() {
            return match self.status {
                Status::Owned => GARAGE_OWNED_STYLE,
                Status::ForSale => GARAGE_SALE_STYLE,
                _ => PROPERTY_STYLE,
            };
        }
        // The marked bay is a single explicit selection. The six possible
        // buyers shown while carrying a load are alternatives, not six goals.
        if self.status == Status::Destination && (self.pin.key == crate::shoprooms::lot::LOT || pickup(self.pin.key)) {
            OBJECTIVE_STYLE
        } else {
            PROPERTY_STYLE
        }
    }

    fn garage(&self) -> bool {
        self.pin.key != crate::shoprooms::lot::LOT && (self.pin.sprite == GARAGE_SPRITE
            || self.pin.key == crate::shoprooms::gallery::KEY
            || crate::shopentry::WAYS.iter().any(|w| w.key == self.pin.key && w.made.is_none()))
    }

    fn home(&self) -> bool {
        self.pin.sprite == HOME_SPRITE || crate::shopentry::WAYS.iter().any(|w| w.key == self.pin.key && crate::shopentry::is_home(w))
    }

    fn business(&self) -> bool {
        crate::business::BUSINESSES.iter().any(|b| b.key == self.pin.key)
    }

    fn visibility(&self) -> Option<u32> {
        match self.status {
            // Permanent markers must stay visible when the pause map is
            // zoomed out. The native parent and filter govern their range.
            Status::ForSale | Status::Owned if self.category().is_some() => None,
            Status::Locked | Status::ForSale => Some(crate::shop::joaat(b"blip_modifier_pause_map_only")),
            Status::Destination if self.style() == OBJECTIVE_STYLE => None,
            Status::Owned | Status::Destination => Some(crate::shop::joaat(b"blip_modifier_short_range")),
        }
    }

    fn status_modifier(&self) -> Option<u32> {
        self.category()?;
        if self.garage() || matches!(self.pin.key, crate::shoprooms::lot::LOT | crate::shoprooms::hangar::AIRFIELD) { return None; }
        match self.status {
            Status::ForSale => Some(SALE_MODIFIER),
            Status::Owned => Some(OWNED_MODIFIER),
            _ => None,
        }
    }

    fn coordinate_args(&self) -> [u64; 3] {
        let [xy, z] = place(self.pin.at);
        [u64::from(self.style()), xy, z]
    }

    fn sprite_args(&self, handle: u32) -> [u64; 3] {
        [u64::from(handle), u64::from(self.sprite()), u64::from(!self.garage())]
    }

    fn sprite(&self) -> u32 {
        if self.garage() {
            if self.pin.sprite != GARAGE_SPRITE { return self.pin.sprite; }
            if self.status == Status::Owned { return GARAGE_PURCHASED_SPRITE; }
            if self.status == Status::ForSale { return GARAGE_AMBIENT_SPRITE; }
        }
        if self.business() && self.status == Status::ForSale {
            return BUSINESS_SALE_SPRITE;
        }
        self.pin.sprite
    }

    fn category(&self) -> Option<crate::shopphonepage::MapCategory> {
        use crate::shopphonepage::MapCategory as C;
        let key = self.pin.key;
        if pickup(key) { return None; }
        if crate::shopempire::is_ours(key) { return Some(C::Empire); }
        if key == crate::shoprooms::lot::LOT || key == crate::shoprooms::gallery::KEY || key == crate::shoprooms::hangar::AIRFIELD
            || self.garage() || self.business() || self.home() {
            return Some(area(key, self.pin.at, &self.name));
        }
        None
    }

    fn registered_style(&self, image: usize) -> Option<u32> {
        crate::shopphonepage::map_style(self.category()?, self.sprite(), self.parent(image))
    }

    fn parent(&self, image: usize) -> u32 {
        if self.home() {
            // VISE defaults to safehouse but an explicit parent also exposes
            // these blips to the stock property filter, outside our county row.
            return 0;
        }
        if self.business() || self.category() == Some(crate::shopphonepage::MapCategory::Empire) {
            if let Some(style) = stock_style(image, self.pin.label, self.pin.sprite) { return style; }
        }
        if self.pin.key == crate::shoprooms::hangar::AIRFIELD {
            return if self.status == Status::Owned { GARAGE_OWNED_STYLE } else { GARAGE_SALE_STYLE };
        }
        self.style()
    }
}

// Change only the modifier we applied to this marker. Keep the handle
// (including a player's selection) through a property purchase.
unsafe fn visibility(image: usize, handle: u32, old: Option<u32>, new: Option<u32>) {
    unsafe { modifier(image, handle, old, new, "visibility") }
}

unsafe fn modifier(image: usize, handle: u32, old: Option<u32>, new: Option<u32>, kind: &str) {
    if old == new { return; }
    let (add, remove) = (image + ADD_MODIFIER, image + REMOVE_MODIFIER);
    if add == 0 || remove == 0 { return; }
    // SAFETY: the calling host owns the live handle, both natives take
    // the blip handle and an exact nonzero modifier hash.
    unsafe {
        if let Some(key) = old {
            call(remove, &[u64::from(handle), u64::from(key)]);
        }
        if let Some(key) = new {
            let applied = call(add, &[u64::from(handle), u64::from(key)])[0] & 0xff != 0;
            tracing::info!("shop map: blip {handle:#x} {kind} {key:08x} applied {applied}");
        }
    }
}

// shopentry already took its inventory snapshot. Never take its state
// lock here, as the doorway code also calls set_homes under that lock.
fn home_markers(owned: &[Want]) -> Vec<Marker> {
    crate::shopentry::WAYS.iter().filter_map(|way| {
        let name = crate::shophud::home_name(way.key)?;
        let [x, y, z, _] = way.street();
        let held = owned.iter().find(|h| h.key == way.key);
        let pin = Want {
            key: way.key,
            at: [x, y, z - 0.5],
            sprite: HOME_SPRITE,
            label: held.map_or(0, |w| w.label),
        };
        Some(Marker::new(pin, name, if held.is_some() { Status::Owned } else { Status::ForSale }))
    }).collect()
}

fn airfield_marker(owned: bool) -> Marker {
    use crate::shoprooms::hangar::{AIRFIELD, PICKUP};
    let pin = Want { key: AIRFIELD, at: PICKUP, sprite: crate::shop::joaat(b"blip_plane"), label: 0 };
    Marker::new(pin, "Northern Airfield & Hangar", if owned { Status::Owned } else { Status::ForSale })
}

fn gallery_marker(owned: bool) -> Marker {
    use crate::shoprooms::gallery::{ENTRANCE, KEY, NAME};
    let pin = Want { key: KEY, at: ENTRANCE, sprite: GARAGE_SPRITE, label: 0 };
    Marker::new(pin, NAME, if owned { Status::Owned } else { Status::ForSale })
}

fn garage_count() -> usize {
    crate::shopentry::WAYS.iter().filter(|w| w.made.is_none()).count()
}

fn area(key: u32, at: [f32; 3], name: &str) -> crate::shopphonepage::MapCategory {
    use crate::shopphonepage::MapCategory as C;
    if key == crate::shopentry::STARFISH_MANSION || key == crate::shopisland::KEY { return C::Keys; }
    if key == crate::shoprooms::hangar::AIRFIELD { return C::Lummox; }
    if key == crate::shoprooms::gallery::KEY { return C::WestViceDale; }
    if key == crate::shoprooms::lot::LOT { return C::ViceCity; }
    let property = crate::shopentry::WAYS.iter().find(|w| w.key == key).map(|w| w.name);
    let business = crate::business::BUSINESSES.iter().find(|b| b.key == key).map(|b| b.name);
    let label = property.or(business).unwrap_or(name);
    if ["Key Lento", "Leonida Keys", "Scuttlebutt Drive", "The Rusty Anchor", "West Key"].iter().any(|n| label.starts_with(n)) { return C::Keys; }
    if ["Port Gellhorn", "Gellhorn Motor Lodge", "Mitchel Auto Center", "Store n' Bolt", "Wyatt Motors", "Delights Cabaret"].iter().any(|n| label.starts_with(n)) { return C::Kelly; }
    if ["Lake Tallaloko", "Northern Weed Grow", "Northwood Sawmill"].iter().any(|n| label.starts_with(n)) { return C::Lummox; }
    if ["RASPUTIN", "East Grace", "Persistence Road", "Empowered Electronics", "Peewees - Belville"].iter().any(|n| label.starts_with(n)) { return C::Leonard; }
    if ["Watson Bay", "Paradise Garage", "Vela Rota", "Star Point", "McClane Garage"].iter().any(|n| label.starts_with(n)) { return C::Mariana; }
    let [x, y, _] = at;
    if y < -4500. { C::Keys }
    else if y > 5500. { C::Lummox }
    else if x < -2500. && y > 1500. { C::Kelly }
    else if x < -2500. { C::Mariana }
    else if y > 2200. { C::Leonard }
    else if x > 500. { C::ViceBeach }
    else if x < -1200. { C::WestViceDale }
    else { C::ViceCity }
}

fn garage_markers(owned: impl Fn(u32) -> bool) -> Vec<Marker> {
    crate::shopentry::WAYS.iter().filter(|w| w.made.is_none()).map(|w| {
        let pin = Want { key: w.key, at: w.mark, sprite: GARAGE_SPRITE, label: 0 };
        Marker::new(pin, w.name, if owned(w.key) { Status::Owned } else { Status::ForSale })
    }).collect()
}

fn garage_markers_without_native(owned: impl Fn(u32) -> bool, native: &[u32]) -> Vec<Marker> {
    garage_markers(owned).into_iter().filter(|m| !native.contains(&m.pin.key)).collect()
}

fn native_garage_key(at: [f32; 3], sprite: u32, style: u32) -> Option<u32> {
    if (0x4d53_544c..0x4d53_548c).contains(&style) { return None; }
    if ![GARAGE_SPRITE, GARAGE_AMBIENT_SPRITE, GARAGE_PURCHASED_SPRITE].contains(&sprite)
        && ![GARAGE_SALE_STYLE, GARAGE_OWNED_STYLE, GARAGE_NATIVE_STYLE].contains(&style) { return None; }
    crate::shopentry::WAYS.iter().filter(|w| w.made.is_none()).find(|w| {
        (w.mark[0] - at[0]).hypot(w.mark[1] - at[1]) <= 4.0 && (w.mark[2] - at[2]).abs() <= 8.0
    }).map(|w| w.key)
}

unsafe fn native_garage_keys(image: usize, ours: &[Live]) -> Vec<u32> {
    let Some(pool) = read(image + BLIP_POOL, 8).map(|b| u64_at(&b, 0) as usize) else { return Vec::new() };
    let Some(head) = read(pool, 0x38) else { return Vec::new() };
    let (base, stride, capacity) = (u64_at(&head, 0) as usize, u32_at(&head, 8) as usize, u32_at(&head, 0xc) as usize);
    let (flags, mask) = (u64_at(&head, 0x28) as usize, u32_at(&head, 0x30));
    if !(0x150..=0x1000).contains(&stride) || capacity == 0 || capacity > 20_000 || mask == 0 { return Vec::new(); }
    let Some(flags) = read(flags, capacity * 4) else { return Vec::new() };
    let mut found = Vec::new();
    for i in 0..capacity {
        let flag = u32_at(&flags, i * 4);
        if !flag & mask != 0 || flag >> 31 != 0 { continue; }
        let Some(b) = read(base + i * stride, 0x150) else { continue };
        let handle = u32_at(&b, 0x140);
        if handle != (((i as u32) << 8) | (flag >> 24)) || b[0x114] & 1 == 0 || b[0x14a] != 0
            || ours.iter().any(|l| l.handle == handle) { continue; }
        let style = u32_at(&b, 0x88);
        let sprite = read(u64_at(&b, 0x128) as usize, 0x10).map_or(0, |v| u32_at(&v, 8));
        if ![GARAGE_SPRITE, GARAGE_AMBIENT_SPRITE, GARAGE_PURCHASED_SPRITE].contains(&sprite)
            && ![GARAGE_SALE_STYLE, GARAGE_OWNED_STYLE, GARAGE_NATIVE_STYLE].contains(&style) { continue; }
        // SAFETY: called on the title's script thread, with a live handle and the verified Vector3 native.
        let coords = unsafe { call(image + GET_BLIP_COORDS, &[u64::from(handle)]) };
        let mut at = [coords[0] as u32, (coords[0] >> 32) as u32, coords[1] as u32].map(f32::from_bits);
        if !at.iter().all(|v| v.is_finite()) || at == [0.; 3] {
            let Some(source) = read(u64_at(&b, 0xb0) as usize, 0x1c) else { continue };
            at = [f32_at(&source, 0x10), f32_at(&source, 0x14), f32_at(&source, 0x18)];
        }
        if let Some(key) = native_garage_key(at, sprite, style) {
            if !found.contains(&key) { found.push(key); }
        }
    }
    found
}

// Keep the island pin distinct from the pilot's waypoint. Only read the deed
// when it is listed, so no door lock is needed while holding map state.
fn island_marker(owned: impl FnOnce(u32) -> bool) -> Option<Marker> {
    if !shopisland::listed() { return None; }
    let pin = Want { key: shopisland::KEY, at: shopisland::SITE, sprite: HOME_SPRITE, label: 0 };
    let status = if owned(pin.key) { Status::Owned } else { Status::ForSale };
    Some(Marker::new(pin, shopisland::NAME, status))
}

/// The home on a building plot, or the plots a saved drawing can stand on.
fn plot_markers(pins: Vec<crate::shoprooms::house::Pin>) -> impl Iterator<Item = Marker> {
    (PLOT..).zip(pins).map(|(key, p)| {
        let pin = Want { key, at: p.at, sprite: HOME_SPRITE, label: 0 };
        Marker::new(pin, &p.name, if p.owned { Status::Owned } else { Status::ForSale })
    })
}

fn catalog(mut all: Vec<Marker>) -> Vec<Marker> {
    // Give a player-selected destination or an owned home precedence over
    // a listing at the same door. Keep separate entrances to the same motel.
    all.sort_by_key(|m| m.status);
    let mut unique: Vec<Marker> = Vec::new();
    for marker in all {
        let pin = marker.pin;
        if pin.key == 0 || pin.sprite == 0 || !pin.at.iter().all(|v| v.is_finite()) || pin.at[2] <= -1000. {
            continue;
        }
        if unique.iter().any(|m| {
            let [x, y, z] = m.pin.at;
            m.pin.key == pin.key || ((pin.at[0] - x).hypot(pin.at[1] - y) < 1. && (pin.at[2] - z).abs() < 2.)
        }) {
            continue;
        }
        unique.push(marker);
    }
    unique
}

fn update_pickups(s: &mut State, mut pins: Vec<Marker>) {
    // Compare with the position actually applied, so small changes accumulate
    // until worth drawing. Never evict a deed as a vehicle drives past it.
    for pin in &mut pins {
        if let Some(old) = s.have.iter().find(|l| same_pickup(&l.marker, pin)) {
            if !moved(old.marker.pin.at, pin.pin.at) {
                pin.pin.at = old.marker.pin.at;
            }
        }
    }
    s.wanted.retain(|m| !pickup(m.pin.key));
    if !pins.is_empty() {
        s.wanted.splice(..0, pins);
    }
}

struct Live {
    marker: Marker,
    handle: u32,
    thread: u32,
    moved_at: u64,
    style: u32,
}

/// A script thread seen calling the hook: id, script name hash, first and
/// last seen (ms), times seen.
#[derive(Clone, Copy)]
struct Seen {
    thread: u32,
    script: u32,
    first: u64,
    last: u64,
    times: u32,
}

#[derive(Default)]
struct State {
    /// Last inventory observation by shopentry and the save it belongs to.
    homes: Vec<Want>,
    homes_generation: Option<u64>,
    have: Vec<Live>,
    threads: Vec<Seen>,
    host: Option<u32>,
    bad_hosts: Vec<(u32, u64)>,
    failed_batches: u8,
    pool_warning_at: u64,
    /// The load (modsave generation) the bad hosts were found in.
    bad_generation: u64,
    checked: u64,
    filter_checked: u64,
    wanted_at: u64,
    pickup_at: u64,
    wanted: Vec<Marker>,
    native_garages: Vec<u32>,
}

static STATE: Mutex<State> = Mutex::new(State {
    homes: Vec::new(),
    homes_generation: None,
    have: Vec::new(),
    threads: Vec::new(),
    host: None,
    bad_hosts: Vec::new(),
    failed_batches: 0,
    pool_warning_at: 0,
    bad_generation: 0,
    checked: 0,
    filter_checked: 0,
    wanted_at: 0,
    pickup_at: 0,
    wanted: Vec::new(),
    native_garages: Vec::new(),
});
static OFF: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
static STARTED: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
static NEXT_MS: AtomicU64 = AtomicU64::new(0);

/// The mod's homes the player owns, with their doors (shopentry.rs).
pub(crate) fn set_homes(homes: Vec<Want>) {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let generation = crate::modsave::ready().then(crate::modsave::generation);
    if s.homes_generation != generation || s.homes != homes {
        s.homes = homes;
        s.homes_generation = generation;
        s.wanted_at = 0;
    }
}

/// What is wanted changed (a purchase, a load picked up): looked at soon.
/// Takes no lock (the empire calls it holding its own, and this module's
/// step asks the empire for its blips holding this module's).
pub(crate) fn refresh() {
    REFRESH.store(true, Ordering::Release);
}

static REFRESH: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(process: isize, at: usize, to: *mut u8, len: usize, read: *mut usize) -> i32;
}

/// `len` bytes at `at`, or none if any cannot be read.
fn read(at: usize, len: usize) -> Option<Vec<u8>> {
    if at < 0x1_0000 || at >> 47 != 0 || len == 0 || len > 0x2_0000 {
        return None;
    }
    let mut to = vec![0u8; len];
    let mut got = 0usize;
    // SAFETY: writes at most `len` bytes into `to`; fails, not faults.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at, to.as_mut_ptr(), len, &mut got) };
    (ok != 0 && got == len).then_some(to)
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).map_or(0, |c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
}
fn u64_at(b: &[u8], at: usize) -> u64 {
    b.get(at..at + 8).map_or(0, |c| u64::from_le_bytes(c.try_into().unwrap_or_default()))
}

fn f32_at(b: &[u8], at: usize) -> f32 {
    f32::from_bits(u32_at(b, at))
}

struct StockStyles {
    at: u64,
    labels: std::collections::HashMap<u32, u32>,
    sprites: std::collections::HashMap<u32, u32>,
}

static STOCK_STYLES: std::sync::LazyLock<Mutex<StockStyles>> = std::sync::LazyLock::new(|| Mutex::new(StockStyles { at: 0, labels: std::collections::HashMap::new(), sprites: std::collections::HashMap::new() }));

fn stock_style(image: usize, label: u32, sprite: u32) -> Option<u32> {
    let now = crate::shop::now_ms();
    let mut cache = STOCK_STYLES.lock().unwrap_or_else(|e| e.into_inner());
    if now.saturating_sub(cache.at) < 5000 && cache.at != 0 {
        return cache.labels.get(&label).or_else(|| cache.sprites.get(&sprite)).copied();
    }
    if let Some((labels, sprites)) = stock_styles(image) {
        cache.labels = labels;
        cache.sprites = sprites;
        cache.at = now.max(1);
    }
    cache.labels.get(&label).or_else(|| cache.sprites.get(&sprite)).copied()
}

fn stock_styles(image: usize) -> Option<(std::collections::HashMap<u32, u32>, std::collections::HashMap<u32, u32>)> {
    let pool = u64_at(&read(image + BLIP_POOL, 8)?, 0) as usize;
    let head = read(pool, 0x38)?;
    let (base, stride, capacity) = (u64_at(&head, 0) as usize, u32_at(&head, 8) as usize, u32_at(&head, 0xc) as usize);
    let (flags, mask) = (u64_at(&head, 0x28) as usize, u32_at(&head, 0x30));
    if !(0x150..=0x1000).contains(&stride) || capacity == 0 || capacity > 20_000 || mask == 0 { return None; }
    let flags = read(flags, capacity * 4)?;
    let (mut labels, mut sprites) = (std::collections::HashMap::new(), std::collections::HashMap::new());
    for i in 0..capacity {
        if u32_at(&flags, i * 4) & mask != mask { continue; }
        let Some(b) = read(base + i * stride, 0x150) else { continue };
        let style = u32_at(&b, 0x88);
        if style == 0 || (0x4d53_544c..0x4d53_548c).contains(&style) { continue; }
        if let Some(label) = read(u64_at(&b, 0x130) as usize, 0x18).map(|v| u32_at(&v, 0x10)).filter(|&v| v != 0) {
            labels.entry(label).or_insert(style);
        }
        if let Some(sprite) = read(u64_at(&b, 0x128) as usize, 0x10).map(|v| u32_at(&v, 8)).filter(|&v| v != 0) {
            sprites.entry(sprite).or_insert(style);
        }
    }
    Some((labels, sprites))
}

/// Whether blip `h` is in the title's blip pool: its slot is live and
/// holds that handle. None when the pool cannot be read.
fn in_pool(image: usize, h: u32) -> Option<bool> {
    let pool = u64_at(&read(image + BLIP_POOL, 8)?, 0) as usize;
    let head = read(pool, 0x38)?;
    let (base, stride, capacity) = (u64_at(&head, 0) as usize, u32_at(&head, 8) as usize, u32_at(&head, 0xc) as usize);
    let (flags, mask) = (u64_at(&head, 0x28) as usize, u32_at(&head, 0x30));
    if !(0x150..=0x1000).contains(&stride) || capacity == 0 || capacity > 20_000 || mask == 0 {
        return None;
    }
    let slot = (h >> 8) as usize;
    if slot >= capacity {
        return Some(false);
    }
    let flag = u32_at(&read(flags + slot * 4, 4)?, 0);
    if !flag & mask != 0 {
        return Some(false);
    }
    Some(u32_at(&read(base + slot * stride + 0x140, 4)?, 0) == h)
}

/// A personal vehicle can already have a stock icon. Leave that blip
/// entirely to its original script. We only own our own coordinate pins.
/// # Safety
/// The caller just verified the vehicle on the maker script thread.
pub(crate) unsafe fn already_marked(image: usize, [a, b]: [u64; 2]) -> bool {
    let get = image + GET_BLIP_FROM_ENTITY;
    if get == 0 { return false; }
    let h = unsafe { call(get, &[a, b, 0])[0] as u32 };
    h != 0 && h != u32::MAX && in_pool(image, h) == Some(true)
}

fn pool_usage(image: usize) -> Option<(usize, usize)> {
    let pool = u64_at(&read(image + BLIP_POOL, 8)?, 0) as usize;
    let head = read(pool, 0x38)?;
    let (capacity, flags, mask) = (u32_at(&head, 0xc) as usize, u64_at(&head, 0x28) as usize, u32_at(&head, 0x30));
    if capacity == 0 || capacity > 20_000 || mask == 0 {
        return None;
    }
    let all = read(flags, capacity * 4)?;
    // Live as in_pool reads it: every bit of the mask set.
    Some(((0..capacity).filter(|i| !u32_at(&all, i * 4) & mask == 0).count(), capacity))
}

fn allowance(pool: Option<(usize, usize)>, ours: usize) -> usize {
    let Some((live, slots)) = pool else { return 0 };
    slots.saturating_sub(live).saturating_sub(RESERVE).min(limit().saturating_sub(ours)).min(BATCH)
}

fn place(v: [f32; 3]) -> [u64; 2] {
    [u64::from(v[0].to_bits()) | u64::from(v[1].to_bits()) << 32, u64::from(v[2].to_bits())]
}

/// On every call of the shop's hook.
pub(crate) fn tick(image: usize) {
    if OFF.load(Ordering::Relaxed) || image == 0 {
        return;
    }
    let now = STARTED.get_or_init(Instant::now).elapsed().as_millis() as u64;
    if now < NEXT_MS.load(Ordering::Relaxed) || BUSY.swap(true, Ordering::Acquire) {
        return;
    }
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: on the hook's script thread inside a native call; the
    // natives are this build's (business.rs checked the build).
    let rest = unsafe { step(image, &mut s, now) };
    drop(s);
    NEXT_MS.store(now + rest, Ordering::Relaxed);
    BUSY.store(false, Ordering::Release);
}

/// The script thread the mod's blips are made on, if one is chosen (the
/// HUD's prompts are made there too: shophud.rs).
pub(crate) fn host() -> Option<u32> {
    STATE.try_lock().ok().and_then(|s| s.host)
}

const HOST_WINDOW: u64 = 10_000;
const MAX_THREADS: usize = 512;

// Keep the handles and their creators across a load until the pool says
// they are gone. Only the script history belongs to the previous world.
fn new_world(s: &mut State, generation: u64) {
    s.bad_generation = generation;
    s.bad_hosts.clear();
    s.threads.clear();
    s.host = None;
    s.failed_batches = 0;
    s.pool_warning_at = 0;
    s.wanted_at = 0;
    s.pickup_at = 0;
    s.checked = 0;
    s.filter_checked = 0;
    s.native_garages.clear();
}

fn native_style_change(old: &Marker, new: &Marker) -> bool {
    old.style() != new.style() && old.garage() && new.garage()
}

fn cool_host(s: &mut State, now: u64) {
    if let Some(thread) = s.host.take() {
        s.bad_hosts.push((thread, now + HOST_WINDOW));
        s.threads.retain(|t| t.thread != thread);
        tracing::info!("shop map: pausing host {thread:#x} for 10 s");
    }
    s.failed_batches = 0;
    s.wanted_at = 0;
}

// Do not switch scripts on a single failed allocation, or if this
// script already owns live markers. A full pool is handled separately.
fn failed_batch(s: &mut State, now: u64) {
    if s.have.is_empty() {
        s.failed_batches = s.failed_batches.saturating_add(1);
        if s.failed_batches >= 3 {
            cool_host(s, now);
        }
    }
}

/// Notes the thread of this call and keeps or picks the host.
fn host_pick(s: &mut State, thread: u32, script: u32, now: u64) {
    let alive = |t: &Seen| now.saturating_sub(t.last) < HOST_WINDOW;
    s.bad_hosts.retain(|&(_, until)| now < until);
    if let Some(t) = s.threads.iter_mut().find(|t| t.thread == thread) {
        if t.script != script || !alive(t) {
            // A reused ID is not evidence of a long-running script.
            if s.host == Some(thread) {
                s.host = None;
                s.failed_batches = 0;
            }
            *t = Seen { thread, script, first: now, last: now, times: 1 };
        } else {
            t.last = now;
            t.times = t.times.saturating_add(1);
        }
    } else {
        if s.threads.len() >= MAX_THREADS {
            s.threads.retain(alive);
        }
        if s.threads.len() < MAX_THREADS {
            s.threads.push(Seen { thread, script, first: now, last: now, times: 1 });
        }
    }
    if s.host.is_some_and(|h| s.threads.iter().any(|t| t.thread == h && alive(t))) {
        return;
    }
    let previous = s.host.take();
    s.failed_batches = 0;
    let pick = s.threads.iter()
        .filter(|t| alive(t) && t.times >= 20 && !s.bad_hosts.iter().any(|&(id, _)| id == t.thread))
        .max_by_key(|t| t.times).copied();
    if let Some(t) = pick {
        tracing::info!("shop map: blips are made on script thread {:#x} (script {:08x}, seen {} times since {} s) from now; was {:x?}", t.thread, t.script, t.times, t.first / 1000, previous);
        s.host = Some(t.thread);
        s.wanted_at = 0;
    }
}

/// The work due; how long until the next look (ms).
///
/// # Safety
/// As `call`.
unsafe fn step(image: usize, s: &mut State, now: u64) -> u64 {
    // SAFETY: by contract, throughout.
    unsafe {
        let thread = call(image + THIS_THREAD, &[])[0] as u32;
        let script = call(image + THIS_SCRIPT, &[])[0] as u32;
        let generation = crate::modsave::generation();
        let new_save = generation != s.bad_generation;
        if new_save {
            new_world(s, generation);
        }
        host_pick(s, thread, script, now);
        if REFRESH.swap(false, Ordering::AcqRel) {
            s.wanted_at = 0;
        }
        if !crate::modsave::ready() {
            s.wanted.clear();
            s.wanted_at = 0;
            s.pickup_at = 0;
        } else if now >= s.wanted_at {
            s.wanted_at = now + 2000;
            let mut wanted = Vec::new();
            if crate::shopfeatures::runtime(crate::shopfeatures::Feature::Homes) && s.homes_generation == Some(generation) {
                wanted.extend(home_markers(&s.homes));
            }
            if crate::shopfeatures::runtime(crate::shopfeatures::Feature::Homes) {
                wanted.extend(island_marker(crate::shopentry::owned));
                wanted.extend(plot_markers(crate::shoprooms::house::pins()));
            }
            if crate::shopfeatures::runtime(crate::shopfeatures::Feature::Garages) {
                let native = native_garage_keys(image, &s.have);
                if native != s.native_garages {
                    tracing::info!("shop map: {} native garage markers found; leaving their stock detail panels intact: {:08x?}", native.len(), native);
                    s.native_garages = native.clone();
                }
                wanted.extend(garage_markers_without_native(crate::shopentry::owned, &native));
                wanted.push(airfield_marker(crate::shoprooms::hangar::owned()));
                wanted.push(gallery_marker(crate::shopentry::owned(crate::shoprooms::gallery::KEY)));
                if let Some(pin) = crate::shoprooms::lot::marked_bay() {
                    if let Some(name) = crate::shoprooms::lot::marked_name() {
                        wanted.push(Marker::new(pin, &name, Status::Destination));
                    }
                }
            }
            if crate::shopfeatures::runtime(crate::shopfeatures::Feature::Businesses) { wanted.extend(crate::business::wanted_blips()); }
            if crate::shopfeatures::runtime(crate::shopfeatures::Feature::Empire) { wanted.extend(crate::shopempire::wanted_blips()); }
            s.wanted = catalog(wanted);
            s.pickup_at = 0;
        }
        if now >= s.pickup_at && crate::modsave::ready() {
            use crate::shoprooms::{dealer_truck, rides};
            s.pickup_at = now + 300;
            let pins = pickup_markers(
                if crate::shopfeatures::runtime(crate::shopfeatures::Feature::Rides) || crate::shopfeatures::runtime(crate::shopfeatures::Feature::Medical) { rides::pickup_marker() } else { None },
                if crate::shopfeatures::runtime(crate::shopfeatures::Feature::Rides) || crate::shopfeatures::runtime(crate::shopfeatures::Feature::Medical) { rides::air_pickup_marker() } else { None },
                if crate::shopfeatures::runtime(crate::shopfeatures::Feature::Rides) || crate::shopfeatures::runtime(crate::shopfeatures::Feature::Medical) { rides::landing_marker() } else { None },
                if crate::shopfeatures::runtime(crate::shopfeatures::Feature::Dealer) { dealer_truck::pickup_marker() } else { None },
                if crate::shopfeatures::runtime(crate::shopfeatures::Feature::Vehicles) { crate::shopvalet::pickup_marker() } else { None },
            );
            update_pickups(s, pins);
        }
        if now >= s.checked && !s.have.is_empty() {
            s.checked = now + 5000;
            let before = s.have.len();
            s.have.retain(|live| {
                // An unreadable entry is never a reason to add a duplicate.
                let there = in_pool(image, live.handle).unwrap_or(true);
                if !there {
                    tracing::info!("shop map: blip {:#x} for {:08x} is gone", live.handle, live.marker.pin.key);
                }
                there
            });
            // A single despawn does not invalidate the other markers' host.
            if s.have.is_empty() && !new_save && crate::modsave::ready() {
                tracing::info!("shop map: all {before} markers gone");
                cool_host(s, now);
                return 100;
            }
        }
        let check_filters = now >= s.filter_checked;
        if check_filters { s.filter_checked = now + 2000; }
        if s.have.len() == s.wanted.len() && s.have.iter().all(|live| s.wanted.contains(&live.marker))
            && (!check_filters || !s.have.iter().any(|live| live.marker.registered_style(image).is_some_and(|style| style != live.style))) {
            return 100;
        }
        // Only the creating script may rename or release one of its own.
        // Verify the slot and generation first, including during a save switch.
        for i in (0..s.have.len()).rev() {
            let live = &mut s.have[i];
            let same_style = live.marker.registered_style(image).is_none_or(|style| style == live.style);
            if live.thread != thread || (s.wanted.contains(&live.marker) && same_style) {
                continue;
            }
            let h = live.handle;
            match in_pool(image, h) {
                None => continue,
                Some(false) => {
                    s.have.swap_remove(i);
                    continue;
                }
                Some(true) => {}
            }
            let key = live.marker.pin.key;
            if let Some(next) = s.wanted.iter().find(|m| same_pickup(m, &live.marker)) {
                let set = image + SET_BLIP_COORDS;
                let [xy, z] = place(next.pin.at);
                if set != 0 && call(set, &[u64::from(h), xy, z])[0] & 255 != 0 {
                    live.marker.pin.at = next.pin.at;
                    live.moved_at = now;
                    continue;
                }
                // Some builds cannot resolve the optional move native. Let
                // the normal host replace this blip at most once a second.
                if now.saturating_sub(live.moved_at) < 1000 { continue; }
            }
            if let Some(next) = s.wanted.iter().find(|m| m.same_pin(&live.marker)) {
                if let Some(style) = next.registered_style(image).filter(|&style| style != live.style) {
                    let mut cell = u64::from(h);
                    call(image + REMOVE_BLIP, &[&mut cell as *mut u64 as u64]);
                    if cell == 0 { s.have.swap_remove(i); }
                    tracing::info!("shop map: replacing {h:#x} for {key:08x} with VISE filter style {style:08x}");
                    continue;
                }
                if next.registered_style(image).is_none() && native_style_change(&live.marker, next) {
                    // The style is an argument to creation, not a modifier.
                    // Release it here, and let the same host recreate it below.
                    let mut cell = u64::from(h);
                    call(image + REMOVE_BLIP, &[&mut cell as *mut u64 as u64]);
                    if cell == 0 {
                        s.have.swap_remove(i);
                    }
                    continue;
                }
                visibility(image, h, live.marker.visibility(), next.visibility());
                modifier(image, h, live.marker.status_modifier(), next.status_modifier(), "status");
                crate::shophud::name_blip(image, h, &next.name);
                live.marker = next.clone();
                tracing::info!("shop map: updated {h:#x} for {key:08x} to {}", next.name);
            } else {
                let mut cell = u64::from(h);
                call(image + REMOVE_BLIP, &[&mut cell as *mut u64 as u64]);
                if cell == 0 {
                    s.have.swap_remove(i);
                    tracing::info!("shop map: blip {h:#x} for {key:08x} removed");
                }
            }
        }
        let missing = |m: &&Marker| !s.have.iter().any(|live| live.marker.pin.key == m.pin.key);
        let mut pending = s.wanted.iter().filter(missing).take(BATCH).peekable();
        if pending.peek().is_none() {
            // A moving or cancelled service may have the same key and no
            // pending creation. Give its live host a chance on the next hook.
            if s.have.iter().any(|l| pickup(l.marker.pin.key) && Some(l.thread) == s.host
                && l.thread != thread && !s.wanted.contains(&l.marker)) {
                return 0;
            }
            return 100;
        }
        if s.host != Some(thread) {
            return 0;
        }
        let pool = pool_usage(image);
        let limit = allowance(pool, s.have.len());
        if limit == 0 {
            if now >= s.pool_warning_at {
                tracing::warn!("shop map: waiting for marker space, pool {pool:?}, live {}, wanted {}, reserve {RESERVE}", s.have.len(), s.wanted.len());
                s.pool_warning_at = now + HOST_WINDOW;
            }
            return 500;
        }
        s.pool_warning_at = 0;
        let batch: Vec<_> = pending.take(limit).cloned().collect();
        for marker in batch {
            let w = marker.pin;
            let mut args = marker.coordinate_args();
            let style = marker.registered_style(image).unwrap_or(marker.style());
            args[0] = u64::from(style);
            let h = call(image + BLIP_ADD_FOR_COORDS, &args)[0] as u32;
            if h == 0 {
                tracing::warn!("shop map: no blip made for {:08x} at ({:.2} {:.2} {:.2})", w.key, w.at[0], w.at[1], w.at[2]);
                failed_batch(s, now);
                return 500;
            }
            s.failed_batches = 0;
            call(image + SET_BLIP_SPRITE, &marker.sprite_args(h));
            visibility(image, h, None, marker.visibility());
            modifier(image, h, None, marker.status_modifier(), "status");
            if w.label != 0 {
                call(image + SET_BLIP_LABEL, &[u64::from(h), u64::from(w.label)]);
            }
            crate::shophud::name_blip(image, h, &marker.name);
            tracing::info!("shop map: blip {h:#x} made for {:08x} at ({:.2} {:.2} {:.2}), sprite {:08x} label {:08x}; pool before batch {pool:?}, style {:08x}", w.key, w.at[0], w.at[1], w.at[2], w.sprite, w.label, args[0]);
            s.have.push(Live { marker, handle: h, thread, moved_at: now, style });
        }
        s.checked = now + 1000;
        100
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn garage_uses_native_sale_and_owned_styles_and_recreates_only_on_change() {
        let sale = gallery_marker(false);
        let owned = gallery_marker(true);
        assert_eq!(sale.name, crate::shoprooms::gallery::NAME);
        assert_eq!(owned.name, sale.name);
        assert!(sale.same_pin(&owned));
        assert_eq!(sale.coordinate_args()[0], 0xe87f_c040);
        assert_eq!(owned.coordinate_args()[0], 0x493f_e1fe);
        assert_eq!(sale.sprite_args(23), [23, u64::from(GARAGE_AMBIENT_SPRITE), 0]);
        assert_eq!(owned.sprite_args(23), [23, u64::from(GARAGE_PURCHASED_SPRITE), 0]);
        assert_eq!((sale.visibility(), owned.visibility()), (None, None));
        assert!(native_style_change(&sale, &owned));
        assert!(native_style_change(&owned, &sale));
        assert!(!native_style_change(&owned, &owned));
        assert_eq!(catalog(vec![sale, owned.clone()]), [owned]);
        let home = home_markers(&[]).remove(0);
        assert_eq!(home.sprite_args(23)[2], 1);
        let air = airfield_marker(false);
        assert_eq!(air.pin.sprite, crate::shop::joaat(b"blip_plane"));
        assert_eq!(air.coordinate_args()[0], u64::from(PROPERTY_STYLE));
    }

    #[test]
    fn every_permanent_marker_gets_a_native_filter_category() {
        use crate::shopphonepage::MapCategory as C;
        let home = home_markers(&[]).remove(0);
        assert_eq!(home.category(), Some(C::ViceCity));
        assert_eq!(gallery_marker(false).category(), Some(C::WestViceDale));
        assert_eq!(airfield_marker(false).category(), Some(C::Lummox));
        let business = crate::business::business_markers(&vec![false; crate::business::BUSINESSES.len()]).remove(0);
        assert_eq!(business.category(), Some(C::WestViceDale));
        let empire = crate::shopempire::empire_markers(true, true, |_| false);
        assert!(empire.iter().all(|m| m.category() == Some(C::Empire)));
        let pickup = pickup_markers(Some(([1., 2., 3.], false)), None, None, None, None).remove(0);
        assert_eq!(pickup.category(), None);
        assert_eq!(pickup.style(), OBJECTIVE_STYLE);
    }

    #[test]
    fn garage_listings_include_every_native_garage_and_preserve_ownership() {
        let garages = garage_markers(|key| key == crate::shopentry::PERSISTENCE_GARAGE);
        assert_eq!(garages.len(), garage_count());
        assert!(garages.len() > 18);
        assert!(garages.iter().all(|m| m.category().is_some() && m.category() != Some(crate::shopphonepage::MapCategory::Empire)));
        assert_eq!(garages.iter().find(|m| m.name == "Port Gellhorn Station Garage").unwrap().category(), Some(crate::shopphonepage::MapCategory::Kelly));
        assert_eq!(garages.iter().find(|m| m.name == "Scuttlebutt Drive Garage").unwrap().category(), Some(crate::shopphonepage::MapCategory::Keys));
        assert_eq!(garages.iter().filter(|m| m.status == Status::Owned).count(), 1);
        assert!(garages.iter().filter(|m| m.status == Status::ForSale).all(|m| m.sprite() == GARAGE_AMBIENT_SPRITE));
        assert!(garages.iter().filter(|m| m.status == Status::Owned).all(|m| m.sprite() == GARAGE_PURCHASED_SPRITE));
        assert_eq!(garages.iter().find(|m| m.pin.key == crate::shopentry::PERSISTENCE_GARAGE).unwrap().name, "Persistence Road Garage");
        assert_eq!(garages[0].pin.at, crate::shopentry::WAYS[0].mark);
    }

    #[test]
    fn county_groups_keep_mixed_property_markers_under_the_vise_limit() {
        use crate::shopphonepage::MapCategory as C;
        let mut markers = home_markers(&[]);
        markers.extend(garage_markers(|_| false));
        markers.extend(crate::business::business_markers(&vec![false; crate::business::BUSINESSES.len()]));
        markers.push(gallery_marker(false));
        markers.push(airfield_marker(false));
        markers.push(Marker::new(Want { key: crate::shoprooms::lot::LOT, at: crate::shoprooms::lot::ORIGIN, sprite: 0x79b2_3f08, label: 0 }, "Parking lot", Status::ForSale));
        if let Some(island) = island_marker(|_| false) { markers.push(island); }
        for category in [C::ViceCity, C::ViceBeach, C::WestViceDale, C::Leonard, C::Kelly, C::Mariana, C::Lummox, C::Keys] {
            let count = markers.iter().filter(|m| m.category() == Some(category)).count();
            assert!(count <= 17, "{category:?} has {count} markers");
        }
        assert!(markers.iter().all(|m| m.category().is_some() && m.category() != Some(C::Empire)));
    }

    #[test]
    fn county_assignments_use_named_overrides_before_coordinate_fallback() {
        use crate::shopphonepage::MapCategory as C;
        assert_eq!(area(crate::shopentry::STARFISH_MANSION, [593., 378., 3.], "Starfish Island Mansion"), C::Keys);
        assert_eq!(area(0, [-4580., -2932., 5.], "Watson Bay House"), C::Mariana);
        assert_eq!(area(0, [-1958., 7046., 44.], "Lake Tallaloko Bungalow"), C::Lummox);
        assert_eq!(area(0, [-5365., 3490., 65.], "Port Gellhorn Motel Room"), C::Kelly);
        assert_eq!(area(0, [-1444., 2988., 14.], "RASPUTIN's vacation home"), C::Leonard);
        assert_eq!(area(0, [-1371., 786., 4.], "Bump & Grind Coffee"), C::WestViceDale);
        assert_eq!(area(0, [1825., 1020., 4.], "Atlantic Court Garage"), C::ViceBeach);
        assert_eq!(area(0, [-466., 1231., 3.], "Bayside Apartment"), C::ViceCity);
    }

    #[test]
    fn native_garage_markers_suppress_only_matching_stock_garages() {
        let w = crate::shopentry::WAYS.iter().find(|w| w.made.is_none()).unwrap();
        assert_eq!(native_garage_key(w.mark, GARAGE_SPRITE, 0), Some(w.key));
        assert_eq!(native_garage_key(w.mark, GARAGE_AMBIENT_SPRITE, 0), Some(w.key));
        assert_eq!(native_garage_key(w.mark, GARAGE_PURCHASED_SPRITE, 0), Some(w.key));
        assert_eq!(native_garage_key(w.mark, 0, GARAGE_SALE_STYLE), Some(w.key));
        assert_eq!(native_garage_key(w.mark, 0, GARAGE_OWNED_STYLE), Some(w.key));
        assert_eq!(native_garage_key(w.mark, GARAGE_SPRITE, 0x4d53_544c), None);
        assert_eq!(native_garage_key(w.mark, HOME_SPRITE, 0), None);
        assert_eq!(native_garage_key([w.mark[0] + 10., w.mark[1], w.mark[2]], GARAGE_SPRITE, 0), None);
        assert_eq!(native_garage_key([w.mark[0], w.mark[1], w.mark[2] + 10.], GARAGE_SPRITE, 0), None);
        let mut wanted = garage_markers_without_native(|_| false, &[w.key]);
        assert_eq!(wanted.len(), garage_count() - 1);
        assert!(!wanted.iter().any(|m| m.pin.key == w.key));
        wanted.push(gallery_marker(false));
        wanted.push(airfield_marker(false));
        assert!(wanted.iter().any(|m| m.pin.key == crate::shoprooms::gallery::KEY));
        assert!(wanted.iter().any(|m| m.pin.key == crate::shoprooms::hangar::AIRFIELD));
    }

    #[test]
    fn business_names_stay_clean_and_sale_and_owned_icons_differ() {
        let b = &crate::business::BUSINESSES[0];
        let sale = crate::business::business_markers(&[false]).remove(0);
        let owned = crate::business::business_markers(&[true]).remove(0);
        assert_eq!(sale.name, b.name);
        assert_eq!(owned.name, b.name);
        assert_eq!(sale.sprite(), BUSINESS_SALE_SPRITE);
        assert_eq!(owned.sprite(), crate::business::SPRITE);
        assert_ne!(sale.sprite(), owned.sprite());
    }

    #[test]
    fn native_status_modifiers_cover_all_property_states_without_duplicate_garage_badges() {
        use crate::shopphonepage::MapCategory as C;
        let home = home_markers(&[]).remove(0);
        assert_eq!(home.status_modifier(), Some(SALE_MODIFIER));
        let owned = Marker::new(home.pin, "Home", Status::Owned);
        assert_eq!(owned.status_modifier(), Some(OWNED_MODIFIER));
        assert_eq!(owned.sprite(), HOME_SPRITE);
        let sale = crate::business::business_markers(&[false]).remove(0);
        let owned = crate::business::business_markers(&[true]).remove(0);
        assert_eq!(sale.status_modifier(), Some(SALE_MODIFIER));
        assert_eq!(owned.status_modifier(), Some(OWNED_MODIFIER));
        assert_eq!(sale.sprite(), BUSINESS_SALE_SPRITE);
        assert_eq!(owned.sprite(), crate::business::SPRITE);
        let empire = crate::shopempire::empire_markers(true, false, |i| i == 0);
        assert_eq!(empire[0].status_modifier(), Some(OWNED_MODIFIER));
        assert_eq!(empire[1].status_modifier(), Some(SALE_MODIFIER));
        assert!(empire.iter().all(|m| m.category() == Some(C::Empire)));
        assert_eq!(gallery_marker(false).status_modifier(), None);
        assert_eq!(gallery_marker(true).status_modifier(), None);
        assert_eq!(garage_markers(|_| false)[0].status_modifier(), None);
        assert_eq!(garage_markers(|_| true)[0].status_modifier(), None);
        assert_eq!(SALE_MODIFIER, 0x4e38_d979);
        assert_eq!(OWNED_MODIFIER, 0xa76c_ea81);
    }

    #[test]
    fn custom_categories_keep_their_native_filter_parent() {
        assert_eq!(gallery_marker(false).parent(0), GARAGE_SALE_STYLE);
        assert_eq!(gallery_marker(true).parent(0), GARAGE_OWNED_STYLE);
        assert_eq!(airfield_marker(false).parent(0), GARAGE_SALE_STYLE);
        assert_eq!(airfield_marker(true).parent(0), GARAGE_OWNED_STYLE);
        for home in home_markers(&[]) {
            assert!(home.category().is_some() && home.category() != Some(crate::shopphonepage::MapCategory::Empire));
            assert_eq!(home.parent(0), 0);
            assert_eq!(home.style(), PROPERTY_STYLE);
        }
        assert_eq!(island_marker(|_| false).map(|m| m.parent(0)), shopisland::listed().then_some(0));
        assert!(plot_markers(vec![crate::shoprooms::house::Pin { at: [1., 2., 3.], name: "House".into(), owned: false }])
            .all(|m| m.category() == Some(crate::shopphonepage::MapCategory::ViceCity) && m.parent(0) == 0));
        let pickup = pickup_markers(Some(([1., 2., 3.], false)), None, None, None, None).remove(0);
        assert_eq!(pickup.parent(0), OBJECTIVE_STYLE);
    }

    #[test]
    fn requested_services_are_single_named_radar_objectives() {
        let at = [20., 40., 3.];
        for (road, air, dealer, expected) in [
            (Some((at, false)), None, None, "Chauffeur"),
            (None, Some((at, false)), None, "Helicopter pickup"),
            (Some((at, true)), None, Some(at), "PandaMed armored pickup"),
            (Some((at, false)), Some((at, true)), None, "PandaMed helicopter"),
            (None, None, Some(at), "Dealer truck"),
        ] {
            let pins = pickup_markers(road, air, None, dealer, None);
            assert_eq!(pins.len(), 1);
            assert_eq!(pins[0].name, expected);
            assert_eq!(pins[0].pin.at, at);
            assert_ne!(pins[0].pin.sprite, 0);
            assert_eq!(pins[0].visibility(), None);
            assert_eq!(pins[0].style(), OBJECTIVE_STYLE);
        }
    }

    #[test]
    fn separate_pad_drops_out_under_the_aircraft_and_never_outlives_it() {
        let pad = [110., 40., 4.];
        let inbound = Some(([0., 40., 90.], false));
        let above = Some(([105., 40., 90.], false));
        let arriving = pickup_markers(None, inbound, Some(pad), None, None);
        assert_eq!(arriving.len(), 2);
        assert_eq!(arriving[1].pin.key, LANDING);
        assert_eq!(arriving[1].pin.at, pad);
        assert_eq!(pickup_markers(None, above, Some(pad), None, None).len(), 1);
        assert!(pickup_markers(None, None, Some(pad), None, None).is_empty());
    }

    #[test]
    fn collections_reject_stale_poses_and_yield_to_nearby_rides() {
        let at = [11., 20., 1.];
        for kind in [Collection::Car, Collection::Boat, Collection::Aircraft] {
            let ready = Some((at, kind));
            assert!(pickup_markers(None, None, None, None, Some(([f32::NAN; 3], kind))).is_empty());
            let pins = pickup_markers(None, None, None, None, ready);
            assert_eq!(pins.len(), 1);
            assert_eq!(pins[0].pin.key, COLLECTION);
            assert_eq!(pins[0].style(), OBJECTIVE_STYLE);
            let nearby = pickup_markers(Some((at, false)), None, None, None, ready);
            assert_eq!(nearby.len(), 1);
            assert_eq!(nearby[0].pin.key, SERVICE);
        }
    }

    #[test]
    fn pickup_movement_accumulates_against_applied_pose_and_clears_on_cancel() {
        let at = [11., 20., 1.];
        let pins = |x| pickup_markers(Some(([x, at[1], at[2]], false)), None, None, None, None);
        let mut s = State::default();
        let deed = airfield_marker(true);
        s.wanted.push(deed.clone());
        s.have.push(Live { marker: pins(at[0]).remove(0), handle: 3, thread: 7, moved_at: 10, style: OBJECTIVE_STYLE });
        update_pickups(&mut s, pins(11.4));
        assert_eq!(s.wanted[0], s.have[0].marker);
        update_pickups(&mut s, pins(11.6));
        assert_eq!(s.wanted.len(), 2);
        assert!(same_pickup(&s.wanted[0], &s.have[0].marker));
        assert_ne!(s.wanted[0].pin.at, s.have[0].marker.pin.at);
        update_pickups(&mut s, Vec::new());
        assert_eq!(s.wanted, vec![deed]);
    }

    #[test]
    fn airfield_changes_ownership_without_moving_or_duplicating_its_pin() {
        let sale = airfield_marker(false);
        let owned = airfield_marker(true);
        assert!(sale.same_pin(&owned));
        assert_eq!(sale.visibility(), None);
        assert_eq!(owned.visibility(), None);
        let pins = catalog(vec![sale, owned.clone()]);
        assert_eq!(pins, vec![owned]);
    }

    #[test]
    fn island_uses_one_home_pin_only_when_listed() {
        if !shopisland::listed() {
            assert!(island_marker(|_| unreachable!()).is_none());
            return;
        }
        let sale = island_marker(|_| false).unwrap();
        let owned = island_marker(|key| key == shopisland::KEY).unwrap();
        assert_eq!(sale.pin.sprite, HOME_SPRITE);
        assert_eq!(sale.name, shopisland::NAME);
        assert_eq!(owned.name, shopisland::NAME);
        assert!(sale.same_pin(&owned));
        assert_eq!(sale.visibility(), None);
        assert_eq!(owned.visibility(), None);
        assert_eq!(catalog(vec![sale, owned.clone()]), [owned]);
    }

    #[test]
    fn homes_follow_the_door_table_including_the_vacation_home() {
        let homes = home_markers(&[]);
        let count = crate::shopentry::WAYS.iter().filter(|way| crate::shopentry::is_home(way)).count();
        assert_eq!(homes.len(), count);
        assert!(homes.iter().all(|m| m.status == Status::ForSale && m.pin.sprite == HOME_SPRITE));
        assert!(homes.iter().all(|m| m.category().is_some() && m.category() != Some(crate::shopphonepage::MapCategory::Empire)));
        assert_eq!(homes.iter().find(|m| m.name == "Key Lento House").unwrap().category(), Some(crate::shopphonepage::MapCategory::Keys));
        assert_eq!(homes.iter().find(|m| m.name == "Lake Tallaloko Bungalow").unwrap().category(), Some(crate::shopphonepage::MapCategory::Lummox));
        let vacation = homes.iter().find(|m| m.pin.key == crate::shopentry::BELVILLE).unwrap();
        assert_eq!(vacation.name, "RASPUTIN's vacation home");
        let [x, y, z, _] = crate::shopentry::door_of(vacation.pin.key).unwrap();
        assert_eq!(vacation.pin.at, [x, y, z - 0.5]);
        let mansion = homes.iter().find(|m| m.pin.key == crate::shopentry::STARFISH_MANSION).unwrap();
        let [mx, my, mz, _] = crate::shopentry::STARFISH_GATE;
        assert_eq!(mansion.pin.at, [mx, my, mz - 0.5]);
        assert!(home_markers(&[mansion.pin]).iter().any(|m| m.same_pin(mansion) && m.status == Status::Owned));
        let updated = home_markers(&[vacation.pin, homes[0].pin]);
        assert!(updated.iter().any(|m| m.same_pin(vacation) && m.status == Status::Owned && m.name == vacation.name));
        assert!(updated[0].same_pin(&homes[0]));
        assert_eq!(updated[0].name, homes[0].name);
        assert!(!homes[0].name.ends_with("(For sale)"));
    }

    #[test]
    fn condo_marker_stays_at_the_lobby_after_purchase() {
        let listings = home_markers(&[]);
        let condo = listings.iter().find(|m| m.pin.key == crate::shopentry::VICE_SEVEN_CONDO).unwrap();
        let [x, y, z] = condo.pin.at;
        assert_eq!([x, y], [-1050.49, -1049.05]);
        assert!((z - 1.56).abs() < 0.001);
        assert!(home_markers(&[condo.pin]).iter().any(|m| m.same_pin(condo) && m.status == Status::Owned));
    }

    #[test]
    fn new_deeds_keep_distinct_map_pins_and_stay_visible_after_purchase() {
        let homes = home_markers(&[]);
        for key in crate::shopentry::DEED_KEYS {
            assert_eq!(homes.iter().filter(|m| m.pin.key == key).count(), 1);
            let listing = homes.iter().find(|m| m.pin.key == key).unwrap();
            assert_eq!(listing.visibility(), None);
            let updated = home_markers(&[listing.pin]);
            let owned = updated.iter().find(|m| m.pin.key == key).unwrap();
            assert!(owned.same_pin(listing));
            assert_eq!(owned.visibility(), None);
            assert_eq!(updated.iter().filter(|m| m.status == Status::Owned).count(), 1);
        }
    }

    #[test]
    fn all_sites_fit_alongside_buyers_and_a_marked_bay() {
        let mut markers = home_markers(&[]);
        markers.extend(island_marker(|_| false));
        let home_count = markers.len();
        let businesses = crate::business::business_markers(&vec![false; crate::business::BUSINESSES.len()]);
        for (business, marker) in crate::business::BUSINESSES.iter().zip(&businesses) {
            assert_eq!(marker.pin.key, business.key);
            assert_eq!(marker.pin.sprite, crate::business::SPRITE);
            if let Some(door) = business.blip {
                assert_eq!(marker.pin.at, door);
            }
        }
        markers.extend(businesses);
        let empire = crate::shopempire::empire_markers(true, true, |i| i == 0);
        let buyers = crate::shopempire::SELL_POINTS.len();
        assert_eq!(empire.iter().filter(|m| m.status == Status::Destination).count(), buyers);
        assert_eq!(empire[0].status, Status::Owned);
        assert_eq!(empire[1].status, Status::ForSale);
        let locked = crate::shopempire::empire_markers(false, false, |_| false);
        assert!(locked.is_empty());
        assert!(crate::shopempire::empire_markers(false, true, |_| false).is_empty());
        assert_eq!(crate::shopempire::empire_markers(false, false, |i| i == 0).len(), 1);
        markers.extend(empire);
        markers.push(airfield_marker(false));
        let bay = Want { key: crate::shoprooms::lot::LOT, at: [1., 2., 3.], sprite: 0x79b2_3f08, label: 0 };
        markers.push(Marker::new(bay, "Bay 4", Status::Destination));
        let total = home_count + crate::business::BUSINESSES.len() + crate::shopempire::OPS.len() + buyers + 2;
        assert_eq!(catalog(markers).len(), total);
        assert!(total <= limit());
    }

    #[test]
    fn full_map_listings_use_the_stock_property_style_in_the_native_call() {
        let mut sites = home_markers(&[]);
        assert_eq!(sites.len(), 17);
        sites.extend(island_marker(|_| false));
        let home_count = sites.len();
        let businesses = crate::business::BUSINESSES.len();
        sites.push(airfield_marker(false));
        sites.extend(crate::business::business_markers(&vec![false; businesses]));
        sites.extend(crate::shopempire::empire_markers(true, false, |_| false));
        let sites = catalog(sites);
        assert_eq!(sites.len(), home_count + businesses + crate::shopempire::OPS.len() + 1);
        for m in sites {
            assert!(!m.name.is_empty());
            let [xy, z] = place(m.pin.at);
            assert_eq!(m.coordinate_args(), [0xfa79_d23f, xy, z]);
            let owned = Marker::new(m.pin, "Purchased", Status::Owned);
            assert!(m.same_pin(&owned));
            assert_eq!(owned.coordinate_args(), m.coordinate_args());
            assert_eq!(owned.visibility(), None);
            assert_eq!(m.visibility(), if m.status == Status::Locked { Some(0xb170_e8af) } else { None });
        }
    }

    #[test]
    fn buyers_stay_nearby_even_with_a_long_range_marked_bay() {
        let alternatives = crate::shopempire::empire_markers(true, true, |_| true);
        assert!(alternatives.iter().all(|m| m.coordinate_args()[0] == 0xfa79_d23f));
        let bay = Want { key: crate::shoprooms::lot::LOT, at: [1., 2., 3.], sprite: 0x79b2_3f08, label: 0 };
        assert_eq!(Marker::new(bay, "Bay 4", Status::Destination).visibility(), None);
        assert!(alternatives.iter().filter(|m| m.status == Status::Destination).all(|m| m.visibility() == Some(0x5252_1b55)));
        assert!(alternatives.iter().filter(|m| m.status == Status::Owned).all(|m| m.visibility().is_none()));
        assert_eq!(Marker::new(bay, "Bay 4", Status::Destination).coordinate_args()[0], 0x1857_a152);
    }

    #[test]
    fn suppress_duplicate_keys_and_doors_and_reject_unknown_locations() {
        let pin = Want { key: 1, at: [1., 2., 3.], sprite: HOME_SPRITE, label: 0 };
        let owned = Marker::new(pin, "Home", Status::Owned);
        let items = catalog(vec![
            Marker::new(pin, "Home", Status::ForSale),
            Marker::new(Want { key: 2, ..pin }, "Other listing", Status::ForSale),
            Marker::new(Want { key: 3, at: [0., 0., -1000.5], ..pin }, "Unknown", Status::ForSale),
            Marker::new(Want { key: 4, at: [0., f32::NAN, 0.], ..pin }, "Invalid", Status::ForSale),
            owned.clone(),
        ]);
        assert_eq!(items, [owned]);
    }

    #[test]
    fn host_requalifies_after_a_map_rebuild_or_rejected_start() {
        let mut s = State::default();
        for now in 0..20 { host_pick(&mut s, 7, 123, now); }
        assert_eq!(s.host, Some(7));
        failed_batch(&mut s, 100);
        failed_batch(&mut s, 600);
        assert_eq!(s.host, Some(7));
        failed_batch(&mut s, 1100);
        assert_eq!(s.host, None);
        for now in 1101..1121 { host_pick(&mut s, 7, 123, now); }
        assert_eq!(s.host, None);
        host_pick(&mut s, 7, 123, 1100 + HOST_WINDOW);
        assert_eq!(s.host, Some(7));
        cool_host(&mut s, 12000);
        for now in 12001..12021 { host_pick(&mut s, 8, 222, now); }
        assert_eq!(s.host, Some(8));
        new_world(&mut s, 2);
        assert!(s.bad_hosts.is_empty() && s.threads.is_empty() && s.host.is_none());
        for now in 12100..12120 { host_pick(&mut s, 7, 123, now); }
        assert_eq!(s.host, Some(7));
    }

    #[test]
    fn expired_thread_ids_do_not_exhaust_or_hijack_host_selection() {
        let mut s = State::default();
        for id in 1..=MAX_THREADS as u32 { host_pick(&mut s, id, 77, 1); }
        assert_eq!(s.threads.len(), MAX_THREADS);
        for now in 1..=20 { host_pick(&mut s, 1000, 456, HOST_WINDOW + now); }
        assert_eq!(s.host, Some(1000));
        assert_eq!(s.threads.len(), 1);
        host_pick(&mut s, 1000, 777, HOST_WINDOW + 21);
        assert_eq!(s.host, None);
        assert_eq!(s.threads[0].times, 1);
    }

    #[test]
    fn respect_pool_capacity_and_local_budget() {
        assert_eq!(allowance(None, 0), 0);
        assert_eq!(allowance(Some((100, 99)), 0), 0);
        assert_eq!(allowance(Some((100, 100 + RESERVE)), 0), 0);
        assert_eq!(allowance(Some((100, 102 + RESERVE)), 0), 2);
        assert_eq!(allowance(Some((100, 1000)), limit() - 1), 1);
        assert_eq!(allowance(Some((100, 1000)), 0), BATCH);
    }
}
