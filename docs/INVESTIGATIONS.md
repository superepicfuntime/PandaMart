# Investigations

This file records exploratory findings, not committed roadmap work. No
implementation or in-game verification is implied by an investigation.

## Stock realty and properties from other mods

### Decision and scope

- Do not add PandaMart properties to the stock Vice City Real Estate app.
  The observed integrations add entries to the game's tables; they do not
  demonstrate a stock-app tab extension. The idea of adding PandaMart to
  stock realty is scrapped.
- Investigate importing listings from other mods into **PandaMart's own
  phone app** instead. Start with read-only discovery and display; leave
  purchase and ownership behavior with the originating mod or stock flow
  unless a safe handoff is verified separately.
- This is a possible feature, not an approved implementation or a promise
  that arbitrary mods can be discovered. No code changes or in-game tests
  were performed for this investigation.

### What the reference mods do

- [ViceGarage](https://github.com/vicegarage/vicegarage) and
  [ViceGarageBoats](https://github.com/vicegarage/ViceGarageBoats) place
  parking lots and marinas alongside stock garages in the stock realty app.
  They add property rows to the game's item, price-bundle, award and place
  tables, and provide listing prices, text and pictures. ViceGarage also
  identifies the game-built property list (`kList`, stride `0x40`) in
  [property.cpp](https://github.com/vicegarage/vicegarage/blob/main/src/property.cpp).
- The stock realty UI code inspected in
  [realty.cpp](https://github.com/vicegarage/vicegarage/blob/main/src/realty.cpp)
  handles existing records, selection messages, a Buy/Set Priority line, and
  pictures. It does not add tabs. The tabs described in ViceGarage's README
  belong to its own phone app. No stock-realty tab API was found in
  PandaMart's [VISE adapter](../src/gameplay/visephone.rs).
- [ViceGarageBoats' startup](https://github.com/vicegarage/ViceGarageBoats/blob/main/src/marina.cpp)
  explicitly waits for ViceGarage's rows before adding its own; it says the
  game can drop unrecognized properties and their contents when reading a
  save. An integration must coexist with existing mods, preserve their
  rows, and tolerate late registration, reloads and unloads.
- The reference implementations target game build `1.0.2.1`. The property
  list and its layout are reference findings, not an assumed stable API.

### What PandaMart already has

- [shop.rs](../src/gameplay/shop.rs) defines 30 native property items and
  already uses the game's inventory and payment system for house purchases.
  It also contains a property probe and an item-database reader that could
  inform discovery; they are not an existing cross-mod catalog.
- [shopentry.rs](../src/gameplay/shopentry.rs) separately saves mod-made
  deeds for homes such as Belville and Starfish Mansion. Such listings
  should not be mistaken for stock inventory properties. Conversely, an
  external mod's inventory state must remain with that mod; do not write
  PandaMart deeds for it.
- [shop.rs in shared state](../src/state/settings/shop.rs)
  currently offers its catalog once via `OnceLock`. The
  [name resolver](../src/gameplay/shopnames.rs) also walks the initial
  catalog and has bounded passes. Discovery would need to support entries
  arriving after startup, refresh names and state without resetting the
  user's selection, and remove unavailable entries without corrupting
  existing catalog IDs or order.
- [Price handling](../src/gameplay/shop.rs) can lend a donor price to entries
  it does not recognize. Imported properties must never fall through to
  that behavior or receive a default Buy button. Resolve their own price,
  availability and ownership, or explicitly show unavailable/unknown.
- [Phone navigation](../src/gameplay/shopwaypoint.rs) currently knows
  PandaMart's own property entrances. Do not silently substitute a
  waypoint or a default action for an external property.

### Recommended direction

1. Use read-only observation of the game-built property list as the starting
   point, rather than scanning only for known plugin names or copying a
   hard-coded list. Confirm how to identify native and third-party property
   records, link item and place IDs, and read names, prices and ownership
   without changing the tables. Mods that register only in their own save
   data or UI may need a separate, explicit provider; do not promise generic
   discovery for those.
2. Pilot with ViceGarage's four lots and ViceGarageBoats' five marinas.
   Display them under a separate **Other mods** section; show the source mod
   when identifiable. Keep existing PandaMart listings and stock properties
   distinct, and keep player selection stable when entries change.
3. Keep purchases read-only initially: if an external listing is selected,
   show its own availability and direct the player to stock realty if a
   reliable handoff is available. Do not invent a Buy action or modify
   another mod's save, property rows or prices. Investigate a purchase
   handoff only after its behavior is verified.
4. Verify with each add-on alone, both together, and neither installed;
   include late registration, reload/unload, and a save that already owns
   properties. Confirm that stock listings still work and that removing an
   add-on does not leave stale purchase actions or corrupt save state.

## ViceGarageBoats: marinas, ownership and customization

### Marinas and registered boats

- [ViceGarageBoats](https://github.com/vicegarage/ViceGarageBoats) adds
  five marinas to stock realty. It uses game item IDs for ownership and
  distinct place IDs for navigation; its `marinas.h` defines each marina's
  item, award, place, area, berth count, sizes and coordinates. Berths use
  distinct slots (`slotid_vehicle_200` onward), not the stock car slots.
  The [README](https://github.com/vicegarage/ViceGarageBoats#the-marinas)
  lists availability, prices and capacities. The `Cretacean`, `Flatdeck`
  and `Pontoon` are too big to be registered or stored there.
- [owned.h](https://github.com/vicegarage/ViceGarageBoats/blob/main/src/owned.h)
  and [owned.cpp](https://github.com/vicegarage/ViceGarageBoats/blob/main/src/owned.cpp)
  read the two characters' native inventories. Their vehicle records contain
  inventory, item GUID, item key, current slot/garage, `look`, `inUseBy`,
  state and `number`. `boat` is determined by the plugin's known boat item
  keys. The code distinguishes in-use and stored boats and filters empty
  records. This is a reference for read-only interoperability; it does not
  establish a stable public API.
- PandaMart's [shopwater.rs](../src/gameplay/shopwater.rs) currently recognizes
  seven hard-coded boat specs (including the unavailable Submersible and
  two yachts). It watches personal deliveries and explicit dock recalls;
  it does not enumerate marina berths. PandaMart's
  [garage logic](../src/gameplay/shop.rs) filters the stock garage item IDs
  and three car slots, so it must not assume a ViceGarageBoats marina is
  a PandaMart garage. The [registration code](../src/gameplay/shopregistration.rs)
  checks PandaMart purchase identity and serials; do not apply that filter
  as if it proved or disproved ownership of another mod's boats.

### Boat Hoes event bridge

- [hoes.cpp](https://github.com/vicegarage/ViceGarageBoats/blob/main/src/hoes.cpp)
  and [hoes.luau](https://github.com/vicegarage/ViceGarageBoats/blob/main/src/hoes.luau)
  use VISE events: `vicegarage.boathoes.do` receives
  `{"v":1,"what":"open"}`, and `vicegarage.boathoes.state` returns a
  versioned list. Each boat has `id` (formatted from the native `look` key),
  `name`, `place`, `why`, `road` and `marina`; top-level fields include
  `price`, `ordered` and `boats`. The plugin filters to known, nonempty
  registered boats and sends no more than 128 candidates, subject to a
  6,200-byte row budget. It is not a list of marina ownership or berth
  capacities. The state event has no requesting-client ID.
- The same bridge also accepts `route` and `order` by `id`. `order` is an
  actual $100 delivery request; `route` sets a waypoint for a known marina.
  The plugin checks current boat state and delivery refusal before ordering.
  This is a possible interoperability path, but it is currently used by
  Boat Hoes itself: it is not a documented general-purpose PandaMart API.
  Treat it as optional and untrusted; if used, verify its behavior, preserve
  timeouts and confirmation, and do not send `order` as a side effect of
  discovery. Keep a read-only fallback if the mod is absent or silent.
- The `look` key is used for appearance and the picture protocol. Do not
  assume it is a stable unique boat ID across a changed look or a save.
  The native record separately exposes GUID and `number`; ownership and
  customization must not be conflated. The external protocol does not
  expose a marina's owned flag in its boat list.

### Customization and save data

- [upgrades.h](https://github.com/vicegarage/ViceGarageBoats/blob/main/src/upgrades.h)
  describes bought paint/part slot-item pairs plus engine, propeller and
  induction levels. [upgrades.cpp](https://github.com/vicegarage/ViceGarageBoats/blob/main/src/upgrades.cpp)
  associates them with `look`, stores them under VISE save keys
  `ViceGarageBoats.work`, `.work2` and `.work3`, and mirrors to
  `ViceGarageBoats-upgrades.txt`. The [README](https://github.com/vicegarage/ViceGarageBoats#before-you-install)
  says native Tequila mode keeps this data only in the file. The
  [save format](https://github.com/vicegarage/ViceGarageBoats/blob/main/src/work.h)
  has versioned data and reconciliation rules. Do not parse or write
  these as if they were PandaMart-owned data, or overwrite a file or save.
- The existing customization event bridge is for ViceGaragePics:
  `vicegarage.boats.marks.ask` / `vicegarage.boats.marks` publish
  `look:hash` pairs; `vicegarage.boats.dress` applies that look to a
  supplied boat copy, and `vicegarage.boats.dressed` reports completion.
  These are picture hashes and a copy-dressing operation, not a public
  read/edit API for all purchased options. The
  [Rub 'n' Tug shop protocol](https://github.com/vicegarage/ViceGarageBoats/blob/main/src/shop_wire.h)
  is tied to its active in-world boat shop and menu state; it is not an
  arbitrary boat editor for PandaMart. No public ownership or full
  customization query API was found in the examined modules.

### Suggested integration boundary

- First expose discovered marinas and registered boats as read-only
  listings. Keep marina ownership separate from boat ownership; do not
  claim a boat is owned merely because a marina is owned or a model is
  in PandaMart's catalog.
- A second phase could offer an explicitly confirmed Boat Hoes delivery or
  waypoint handoff. For customization, initially preserve and show the
  existing look (or a read-only summary if a reliable provider exists),
  rather than inventing a PandaMart editor or writing to the mod's data.
- Verify coexistence with PandaMart's own boat purchases and dock recall,
  boats in two characters' inventories, boats in use versus stored,
  marinas with no berth, missing/late/unloaded ViceGarageBoats, and a save
  with existing customization. No such verification has been run.

## Stock pause-map filter tree proposal

This is a design proposal only. The current VISE custom filter remains the
fallback; its public row API accepts an active custom parent, not a stock
filter. Do not implement this tree unless a supported stock-menu integration
is verified.

```text
Pause > Map > Filters
  [Stock filters: unchanged]
  [Stock property filter, if it can host custom groups]
    Homes
      Homes
      More homes (only when needed)
    Garages
      Stock garages (native list and detail panel; never duplicate)
      More garages (only when needed)
      Gallery / airfield (PandaMart-only entries)
    Businesses
    Empire (only after a business is owned)
  [Temporary service pickups: native objective markers, no separate filter]

Fallback when stock groups cannot be extended:
  PandaMart (custom parent)
    Vice City
    Vice Beach
    West Vice-Dale
    Leonard
    Kelly
    Mariana
    Lummox
    Keys & islands
    Empire (only after a business is owned)
```

- Keep stock garage rows, ownership state and detail panels with the title.
  PandaMart supplies only missing markers and its own gallery/airfield.
- Keep homes out of stock filters when another PandaMart category is selected.
  The current custom fallback groups mixed properties by area; stock-menu
  integration remains a separate proposal.
- Respect VISE's verified 17-marker limit; the group heading may count as the
  18th row. Split large groups rather than duplicating markers across them.
- Preserve current custom-filter behavior when stock integration is absent or
  unavailable. Do not patch stock menu memory or invent a public API.

## Vehicle performance metrics

The stock VISE native profile for game build `1.0.2.1` exposes
`VEHICLE::GET_VEHICLE_ESTIMATED_MAX_SPEED` and wheel traction, but no
matching catalog-wide API was found for acceleration, asphalt/off-road
handling, strength, or rating. The existing phone UI can draw bars when a
reliable source supplies them; it should not show invented values or turn
every catalog selection into a vehicle spawn just to inspect a live handle.
Further work would need a verified model-data source or a supported native
API for these metrics. No such source was verified here.

## Catalog imagery and external sources

- The current catalog-photo workflow uses PandaMart's own solid captures.
  The fixed 120-degree hangar framing was verified against frame 3243.
  The full catalog run captured 146 of 147 listed vehicles; Submersible
  has no matching world model in the tested build. Boats were deferred
  from the latest retake pass.
- The transparent studio generator is optional developer tooling. It is
  not the current catalog direction and no prepared transparent catalog
  assets are tracked.
- The external vehicle database inspected explicitly prohibits copying,
  scraping, or republishing all or a substantial part of the database.
  It permits browsing, quoting, and linking. The notice does not explicitly
  address personal, non-commercial reuse of individual images or say that
  credit grants permission. Its footer alone does not establish ownership
  of game screenshots. Verify the provenance and applicable rights for
  individual assets; do not bulk-copy or republish the database without
  permission.
