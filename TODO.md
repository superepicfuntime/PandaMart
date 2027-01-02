# Roadmap

## Active milestones/issues

Open in-game checks and VISE limitations are listed here; future work is under
[Later milestones](#later-milestones).

### In-game verification

- [ ] Verify business phone flow: purchase and waypoint notices were seen; finish the taller photo layout, visible gallery indicator, and unclipped descriptions on owned businesses and upgrade pages.
- [ ] Verify remaining purchase persistence after a game save and restart: mod-made homes and upgrades. Owned businesses are confirmed below.
- [ ] Verify native garage coexistence: duplicate entries are confirmed gone; check that the stock list and detail panel stay intact, the gallery and airfield remain in PandaMart, and a fallback marker is restored only when the stock marker is missing.
- [ ] Verify the county/area map grouping in-game: one PandaMart root, no More rows, Vice City/Beach/West Vice-Dale splits, and Empire still gated by business ownership.
- [ ] Review the remaining flagged solid vehicle photos at the fixed frame-3243 angle: Nimbus, Shamal, Valkyrie, and Cargobob. Boats are deferred; keep accepted photos unchanged.
    - [x] Capture 146 of 147 catalog vehicles at the fixed 120-degree hangar framing; Submersible is unavailable in the current game build.
    - [x] Preserve the 121 accepted originals and retake the 18 non-boat photos the maintainer flagged. The retakes improved dark ground vehicles and removed recurring location labels.
- [ ] Verify live INI edits in-game: prices refresh after saving or replacing `pandamart.ini`; deleting it restores defaults. Also check that reordering prices keeps the selected listing.

### VISE limitations

These require host-side support; see [map diagnostics](DEVELOPMENT.md#map-and-payment-diagnostics).

- [ ] Fix submenu alignment if VISE exposes a control. After Left -> Up -> Down, the whole submenu shifts about 50 pixels right, including labels; it is not just icon spacing. Keep the glyphs. [Screenshot](image-15.png)
- [ ] Make PandaMart subcategories expand when wrapping up from PERSONAL, as they do when navigating down. VISE 1.2.2 exposes no map-row focus or expansion control; navigate down as the current workaround.

## Later milestones

Items marked **Consider** are proposals; **Deferred** items are optional
follow-ups. Other entries are planned work.

- [ ] Consider moving owned garages, then other entries, into native map groups if the native list supports them.
- [ ] Consider dynamic ownership and region groups (owned/unowned first, then by region when needed).
- [ ] Deferred: generate and package transparent vehicle catalog thumbnails for stock listings; see [catalog imagery](DEVELOPMENT.md#catalog-imagery). Solid catalog photos are the current direction; transparency is not a release requirement. These are separate from the restored phone category glyphs.
    - [ ] Revisit transparent cutouts only if solid catalog imagery proves insufficient; verify framing, transparency, and in-game readability before adopting them.
        - [x] Add opt-in paired studio captures and a dependency-free thumbnail generator; test with Astron and Dump in-game. The current direction is solid imagery.
    - [x] Preserve PNG alpha in native phone composition and VISE uploads; keep detail photos and use thumbnails as list artwork or a fallback when detail photos are missing. Offline tests pass.
    - [x] Track prepared vehicle and pet thumbnails by catalog ID; the staging script copies them with the catalog. No player-side generation or extra mod is required.
    - [x] Add a dependency-free validator for vehicle, furniture and pet thumbnail IDs, PNG integrity, dimensions and transparency.
    - [ ] Deferred: investigate automated transparent generation for the remaining catalog entries; the validator is available, but no prepared thumbnails are tracked.
- [ ] Integrate ViceGarageBoats marinas and registered boats into PandaMart; see [investigation](docs/INVESTIGATIONS.md#vicegarageboats-marinas-ownership-and-customization).
    - [ ] Add read-only discovery; keep marina ownership, boat ownership, and PandaMart purchases distinct.
    - [ ] Investigate confirmed waypoint and Boat Hoes delivery handoffs; do not buy or write another mod's save data.
    - [ ] Preserve customization; investigate a read-only summary or handoff before considering a PandaMart editor.
- [ ] Consider integrating PandaMart map filters into stock menus instead of using separate filters. Create a text-based tree design proposal.
    - [x] Draft a [text-based stock-menu tree proposal](docs/INVESTIGATIONS.md#stock-pause-map-filter-tree-proposal); integration remains unapproved.
- [ ] Investigate verified vehicle performance metrics for catalog listings; see [investigation](docs/INVESTIGATIONS.md#vehicle-performance-metrics). Do not invent values.

## Completed

### 9.0.0

- [x] Align 9.0.0 across Cargo, VISE metadata, documentation, and tests; add managed-mod hashes and Windows staging; remove unsupported tooling. Consolidate source under `src/`, replace the obsolete checkout marker, and remove locale selection/catalogs while retaining English text and formatting.
- [x] Replace legacy phone rendering/input with the required VISE shell (690x1206), preserving catalog, purchases, saves, property logic, and furniture placement. Connect both apps and native tiles; add a vise-apps Luau bridge, distinct branding, device-aware prompts, and category glyphs on tabs/rows with or without thumbnails. Verify launch, rendering, navigation, Back, and close with and without vise-apps, including Pandakea's first launch and controller B.
- [x] Rework catalog browsing and details: PandaMart uses bumpers for tabs, D-pad for pages, sorting, seven fixed entries, a selected preview, compact prices/facts, and wrapped text; remove settings, the overlay shortcut, and the unavailable Submersible. Pandakea uses six categories, merged departments, five fixed entries, sorting, larger thumbnails, embedded branding, compact prices from $10K, and footer priority; remove Previous owner. The two-photo gallery is confirmed in-game and supports numbered variants beyond two photos.
- [x] Export all 662 furniture items for recategorization, retaining saved kind IDs and providing editable proposed category/department columns.
- [x] Implement the multi-location furniture mapping: nine categories, 55 departments, and alternate placements without duplicating items or ownership.
- [x] Keep Y available for world interactions while either phone app is open; use X for sorting.
- [x] Merge PandaMart tabs into Properties and Services; move Drugs under Properties and keep it gated by business ownership. Replace root category photos with glyphs and clarify Pandakea hierarchy labels.
- [x] Register map filters early so categories expand without waiting; keep Homes out of stock filters when other categories are selected. Remove the Services filter while retaining native pickup markers.
- [x] Fix bank-account verification: home and business purchases were confirmed in-game with funds available. The native deep bank pathsets resolve exact cash GUIDs instead of guessing from equal balances.
- [x] Remove duplicate native garage markers while preserving the stock detail panel; keep the gallery and airfield in PandaMart. The native list retains all 21 stock garages.
- [x] Use distinct native property icons and ownership modifiers: Homes, Businesses and Empire use native cash/complete modifiers; Garages use native sale/purchased icons without duplicate badges.
- [x] Remove "(For sale)" and "(Owned)" suffixes from all properties, keep home names unclipped, and show the native convenience-store icon for Businesses.
- [x] Verify native icon names against [public GTA VI documentation](DEVELOPMENT.md#native-map-icons); no further screenshot sweep is needed.
- [x] Confirm that 17 markers work in a group but 18 does not. Homes opens immediately with 8 listings; More homes shows the remaining 9, plus island/plot homes.
- [x] Confirm that Homes cyan and Garages teal are distinct and readable, and PandaMart and Pandakea keep prompts, navigation and footers visible at the VISE sprite limit.
- [x] Confirm in-game that owned and unowned businesses have distinct icons and Businesses are blue rather than orange/gold.
- [x] Confirm in-game that owned businesses persist across a save/restart (Bump & Grind Coffee).
- [x] Implement VISE story-save persistence for mod-owned purchases, with legacy sidecar fallback; offline save tests pass. Mod-made homes and upgrades remain open above.
- [x] Keep Empire on the shared map rules: ambient drug-bag filter icon, purple operation frames, native ownership modifiers, and business/load gates for operations and buyers. Offline tests pass; verify the replacement glyph in-game.
- [x] Compact business and upgrade phone pages, preserve locked upgrade order, and reserve sprite budget for rows and prompts; offline business tests pass. In-game layout verification remains open above.

See [the 8.1.0 changelog](CHANGELOG.md#810-released-2026-12-25) for released
history; the 9.0.0 checklist above includes the unreleased 8.2.0 checkpoint.
