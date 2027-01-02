# PandaMart development

This is the Windows-only PandaMart fork. It does not build or test Linux,
PengVIn, VODKA, or other launchers. Run these commands from the checkout root.

[Setup](#setup) · [Windows VISE plugin](#windows-vise-plugin) ·
[Catalog imagery](#catalog-imagery) ·
[Shared source](#shared-source) · [Windows adapter crates](#windows-adapter-crates)

## Setup

- Windows x64 and a copy of GTA VI build `1.0.2.1` are required for in-game
  verification; the game files and proprietary SDK binaries are not included.
- Install Rust through rustup. The pinned toolchain and Windows target are in
  [rust-toolchain.toml](rust-toolchain.toml); Cargo installs them as needed.
- The Windows MSVC toolchain is required. The build uses the Rust toolchain's
  Windows target and the existing Cargo workspace.
- For offline Luau tests, use VISE's developer SDK and its `vise-mod-test`.
  The test runner, `scripts/lib`, and `profiles/natives.1.0.2.1.json` are
  provided by VISE, not by this checkout.
- Catalog source artwork is tracked under `assets/`; optional external
  catalog overrides can be supplied separately.

## Windows VISE plugin

### Fast local iteration

For Rust edits, type-check before building a DLL:

```powershell
cargo check --locked -p phonemod --target x86_64-pc-windows-msvc
```

`cargo check` does not produce a DLL or `.asi`. To build an unoptimized
Windows x64 plugin for in-game testing, use the default `dev` profile:

```powershell
cargo build --locked -p phonemod --target x86_64-pc-windows-msvc
```

The output is `target\x86_64-pc-windows-msvc\debug\phonemod.dll`. To try it
locally, back up your current `phonemod.asi`, then copy the debug DLL to your
VISE installation's `plugins\phonemod.asi` and restart the game. Do not copy
it into `release/`, overwrite player settings or saves, or use it as a
release candidate. The staging script below only accepts the release profile.

Run focused VISE bridge and native-map tests:

```powershell
cargo test --locked -p phonemod --lib vise --target x86_64-pc-windows-msvc
cargo test --locked -p phonemod --lib shopmap::tests --target x86_64-pc-windows-msvc
cargo test --locked -p phonemod --lib shopconfig --target x86_64-pc-windows-msvc
cargo test --locked -p modsig --lib --target x86_64-pc-windows-msvc
```

The explicit target above matches the local build so Cargo can reuse artifacts.
Keep `target/` between runs; do not routinely clean it. The dev profile
optimizes dependencies at level 2 for their hot paths, but leaves the plugin
unoptimized; a first build can still be slow. Release builds use fat LTO
and line-table debug info, so use them for release validation rather than
routine iteration. To investigate slow builds without changing those defaults:

```powershell
cargo build --locked --release -p phonemod --target x86_64-pc-windows-msvc --timings
```

Cargo writes an HTML timing report under `target\cargo-timings\`. Compare
warm builds for routine edits and clean builds separately; a cold build also
compiles dependencies. Do not use `--timings` for a release artifact.

To run the Luau bridge tests, put `src/plugin/pandamart_phone_bridge.luau` in
a temporary scripts folder, then pass that folder as the first argument to
`vise-mod-test`. Use `--tests scripts/tests`, `--lib <VISE scripts/lib>`, and
`--natives <VISE profiles/natives.1.0.2.1.json>`. The suite covers the shell,
navigation and Back, with and without vise-apps; it is separate from the
Windows CI checks. In-game rendering still needs verification.

The shell is required; the legacy phone renderer and opt-out are removed.
The shell receives semantic pages from the native gameplay
and sends only navigation/action events back; catalog and furniture data remain
in the existing Rust gameplay code.

### Release builds and staging

Release files are built and published through GitHub, not from a local test
DLL. The [Windows checks workflow](.github/workflows/check.yml) runs on pushes,
pull requests and manual dispatch. The [release workflow](.github/workflows/release.yml)
runs the same checks, builds from a fresh staging directory, verifies the ZIP
contents and publishes `PandaMart-<version>.zip`. It runs when a `v*` tag is
pushed or when manually dispatched from `main` with a version such as `9.0.2`.
Tag releases must point to a commit on `main`.

To publish 9.0.2 after the changes are on `main`:

```powershell
gh workflow run release.yml -R superepicfuntime/PandaMart --ref main -f version=9.0.2
```

Alternatively, push tag `v9.0.2` to the fork. The workflow creates or updates
the GitHub Release and uploads the verified ZIP; it does not publish a local
debug DLL or a local staging artifact.

The canonical release build (also used by Windows checks) is:

```powershell
cargo build --locked --release -p phonemod --target x86_64-pc-windows-msvc
```

Preserve `--locked`, the explicit Windows target, and the release profile
settings in [Cargo.toml](Cargo.toml) for published builds. Do not replace
fat LTO or add compiler overrides for releases. Run the focused tests above
and the offline staging checks (no Cargo build or game files needed):

```powershell
.\scripts\tests\build-pandamart.ps1
```

Stage the plugin and its assets for the maintainer's one-click in-game
deployment handoff. After native Rust changes, refresh `release/` so the
button can deploy the matching release build; no commit or push is required
for this local handoff. Do not put a debug DLL there.

```powershell
.\scripts\build-pandamart.ps1
```

The source catalog is tracked under `assets/`, with merged vehicle images in
`assets/vehicles/`. Use `-CatalogDir` or set `PANDAMART_CATALOG` only to
override it with a trusted external catalog. The script also supports legacy
catalog locations and an already-staged archive. The output is:

```text
release/
  vmod.json
  plugins/
    phonemod.asi
    pandamart.ini
    phonemod.ini
    catalog/
      catalog.pak
  scripts/
    pandamart_phone_bridge.luau
```

`-TargetDir` selects the Cargo output; `-ReleaseDir` selects a staging folder;
`-SkipBuild` reuses an existing Windows x64 release build (not the staged
`.asi`). The staging script
refreshes managed files and preserves unrelated files in an existing staging
folder. It writes a VISE managed-mod manifest at `release/vmod.json` with
SHA-256 hashes for all staged payload files; [vmod.json](vmod.json) at the
checkout root is the source of truth. It does not create a ZIP or deploy anything. For a
published ZIP, use a fresh `-ReleaseDir` or verify the entire tree before
packaging so preserved unrelated files cannot enter the ZIP. The release
workflow always uses a fresh directory. Ensure the GitHub
artifact comes from the clean, locked release build and a trusted catalog; do
not publish a debug DLL or a local staging artifact. The ZIP must contain
exactly the verified staging contents without a wrapping folder and must
preserve `plugins/` at its root.

Luau-only changes do not require rebuilding the Rust DLL or restarting the
game: copy `src/plugin/pandamart_phone_bridge.luau` to VISE's configured
`scripts/` folder and reload that script through VISE. Restart the game when
changing native Rust code or an environment setting. `pandamart.ini` is
polled every two seconds and checked on the next 50 ms poll when Windows reports a
change in its folder. Unreadable files or files over 1 MB keep the last
valid settings; deleting the file restores defaults. Settings are not saved
with game progress. Notifications are debounced for 150 ms, and the two-second
fallback still runs when notifications are unavailable. Values are read from
an in-memory snapshot; phone prices refresh after the native cost table is
available, and Pandakea refreshes its store on the next furniture tick.

The `[features]` section is separate from price settings: toggles are captured
at startup and require a game restart. All features default to enabled; disabling
one hides its catalog entries and blocks new purchases, while save restoration
remains active. Empire depends on Businesses; Pandakea and furniture editing
depend on Homes. Empty feature tabs are hidden. The feature keys are `homes`,
`garages`, `businesses`, `empire`, `vehicles`, `furniture`, `pets`,
`bodyguards`, `bribes`, `medical`, `concierge`, `rides`, and `arms_dealer`.
`houses` is accepted as an alias for `homes`.

The pause map uses one PandaMart root with area groups: Vice City, Vice Beach,
West Vice-Dale, Leonard, Kelly, Mariana, Lummox, and Keys & islands. Empire
remains separate and is gated by business ownership. The three Vice-Dale
groups use the game's shorter area labels to keep the mixed property lists
under VISE's verified 17-marker limit; 18 did not open. The group heading may
count as the 18th VISE row. Known properties use explicit area assignments;
other markers use a coordinate fallback. Do not duplicate markers across groups.

### Native map icons

Native GTA VI map sprite names are documented by
[SixStarMods' GTA VI blips list](https://sixstarmods.com/wiki/blips/) and
[ZexM's blip names](https://getzexm.com/docs/scripting/blips/). Trust these
names; investigate discrepancies only when they are reported. Relevant names
include `blip_house`, `blip_garage`, `blip_garage_purchased`,
`blip_store_convenience`, `blip_ambient_store_convenience`,
`blip_location_synthetic_lab`, `blip_location_synthetic_lab_destroyed`,
`blip_ambient_bag_drug`, and `blip_location_bank`. The Empire filter uses
the ambient drug-bag glyph: `~BLIP_LOCATION_DRUGS~` rendered as a blank
square in VISE's nested label. No further screenshot sweep is required.

PandaMart uses native `blip_modifier_cash` for unowned homes, businesses and
Empire operations, and `blip_modifier_complete` for owned ones. Garages rely
on their native sale/purchased styles and `blip_garage_purchased`, so they
do not receive a duplicate status modifier.

### Map and payment diagnostics

VISE 1.2.2 currently misses custom subcategory expansion when wrapping upward
from PERSONAL to PandaMart; navigating down to PandaMart works. To open the
groups, move down to PandaMart (or leave it and re-enter downward) rather than
wrapping up from PERSONAL. The public [map-row API](https://github.com/letilav0/VISE/blob/v1.2.2/core/include/vise/game_ui.hpp)
can add/remove rows and groups and set their labels and parent; it exposes no
map-row focus events or expansion controls. The plugin cannot detect or repair
the wrap reliably. Retest after VISE changes.

Nested group labels currently use inline `~BLIP_<name>~` glyphs. VISE 1.2.2
accepts pictures or glyph flags only on top-level rows; its
[map-row documentation](https://github.com/letilav0/VISE/blob/v1.2.2/docs/ui/map.md#pause-map-filter-rows-and-nested-groups)
offers no nested icon, padding, or alignment control. The observed gap before
the icon changes after navigating away and back; it is not a PandaMart row
offset: the labels have no leading whitespace, and the reserved field is zero.
The comparison screenshots show the whole submenu moving together: after
Left -> Up -> Down, the icon and text in every row move about 50 pixels right
in the captured images, while their relative spacing stays the same. The first
row's right-side indicator also changes from plus to chevron. VISE's
[group construction](https://github.com/letilav0/VISE/blob/v1.2.2/core/src/game_ui.cpp)
uses the stock GROUP template and passes only a label hash; its
[strip writer](https://github.com/letilav0/VISE/blob/v1.2.2/core/src/map_rows.cpp)
writes that hash as text, not as an icon. The native icon field is notified
but is not populated for a group. Removing the inline glyphs would not fix
the shift because the labels move too. Keep the glyphs so groups stay
identifiable, and retest if VISE adds a supported control. The API's
`reserved` field is not an alignment setting and must remain zero.

PandaMart mirrors its mod-owned purchase state in VISE story-save blobs
(`PandaMart.state`, and `PandaMart.state2` only when needed). This covers
businesses, mod-made home deeds, upgrades and other state owners on runners
whose native save COM callbacks do not fire. The existing sidecar files remain
the fallback and are used for migration when VISE has no PandaMart blob; stock
inventory purchases still belong to the game. VISE exposes 16 global blob names
and 4 KiB per name, so PandaMart uses two only when the compressed state needs
them. A corrupt blob is not overwritten. The native log reports VISE save
errors; restart the game after updating the plugin before verifying persistence.

When a payment cannot verify the active account, PandaMart also emits a
`PandaMart money: account verification failed` line to `vise.log` when the
Luau bridge is loaded. It reports the reason, confirmation state, wallet
presence, displayed bank buckets and account type IDs with their observed
balances, not account GUIDs. Bank ownership is resolved from the title's
deep inventory pathsets before using balance combinations as a fallback.

Export every furniture item for recategorization (Python 3, no dependencies):

```powershell
python .\scripts\export-furniture.py
```

The CSV keeps zero-based saved kind IDs stable and includes current and merged
departments, categories, models, default prices and editable proposed columns.
The checked-in multi-location mapping is generated from
`furniture-catalog-multi.csv` with `python .\scripts\generate-furniture-catalog.py`.
It is embedded in the DLL; players do not need the CSV. Re-run the export
after changing mappings to refresh the current placements.
`proposed_category` is the top-level menu (main department);
`proposed_department` is its subcategory. The proposals group items by type
and use, rather than by their original room-themed departments. The checked-in
multi-location mapping supplies the live phone menus; the raw export is an
editable proposal and does not update them by itself. Running the exporter
again at the same path overwrites proposals; use a different output path to
retain an edited CSV.
The alternate [multi-placement catalog](furniture-catalog-multi.csv) keeps
the same primary proposal for every item and adds
`proposed_additional_placements`. It is blank when there is no alternate;
otherwise use `Category > Department` for each placement, separated by ` | `.
The primary is not repeated there. The
[single-placement reference](furniture-catalog-single-reference.csv) preserves
the primary-only version for comparison. The exporter does not generate these
proposals or change live phone menus.
For optional furniture artwork, the build can embed prepared PNGs with
`PANDAKEA_PHOTOS`; the phone shell also reads `catalog/furniture/<kind>.png`
from the same catalog root as vehicle photos. For example, kind 400 uses
`400.png`. Files are optional and may be supplied separately; missing photos
use the numbered fallback.

When a ZIP is produced, its contents must match `release/` exactly, without a
wrapping `release/` folder. Preserve `plugins/` at the ZIP root; do not copy
upstream's release layout or include upstream-only files. The staging script
does not produce a ZIP.

## Catalog imagery

The current direction is **solid world photographs** for the vehicle catalog,
not transparent cutouts. The [native photo tool](src/gameplay/shopphotos.rs)
spawns catalog vehicles and frames them by model size. It is opt-in through
`LARP_SHOP_PHOTOS` and `LARP_CAPTURE`; normal play does not start it.
The catalog has 147 vehicle rows. The fixed hangar run captured 146; the
Submersible (`aa1fd368`) has no matching world model in the tested game build.
Keep its explicit fallback and do not treat it as a retryable capture failure.
Boats were deferred from the latest retake pass.

### Prepared thumbnails

The [PNG reader](src/phone-ui/phonescreen/png.rs) and
[phone image loader](src/host/gpu/phonescreen.rs) preserve alpha, including
scaled thumbnails and native phone composition. The VISE shell receives the
original alpha. This is separate from the restored category glyphs in the
phone shell. No prepared thumbnails are tracked, and players do not need a
generator or extra mod.

Prepared vehicle and pet list thumbnails use
`catalog/thumbnails/vehicles/<8-digit-hex-id>.png` and
`catalog/thumbnails/pets/<8-digit-hex-id>.png`. Boats, including the Cruise
Ship, share vehicle IDs; the Submersible is `aa1fd368` and has no world model.
Furniture thumbnails are reserved under `catalog/thumbnails/furniture/<kind>.png`
using the permanent decimal kind ID. The existing detail photos stay in their
original folders. A prepared thumbnail is used for list artwork or as a
fallback when a vehicle or pet detail photo is missing. The staging script
copies the entire catalog tree, so supplied prepared files are included.

Validate prepared images with Python 3 (no packages required):

```powershell
python .\scripts\validate-catalog-thumbnails.py --catalog .\release\plugins\catalog
python .\scripts\validate-catalog-thumbnails.py --catalog .\release\plugins\catalog --require-all --allow-missing vehicles:aa1fd368
python -m unittest discover -s scripts/tests -p test_catalog_thumbnails.py
```

The validator checks saved IDs, filenames, PNG checksums, dimensions (at most
512 pixels per side by default), and visible plus fully transparent pixels. It
accepts noninterlaced 8-bit RGBA or grayscale-alpha PNGs, matching the phone
reader. By default it reports missing coverage without failing; `--require-all`
enforces it, `--list-missing` prints IDs, and `--category` limits a run.

### Offline Fandom vehicle artwork

Bundled [GTA Wiki/Fandom](https://gta.fandom.com/wiki/Vehicles_in_GTA_VI)
defaults are available offline and take priority over the original catalog
photos, which remain as fallbacks and are not overwritten. Prepared list
thumbnails remain available. The unavailable Submersible is excluded.
PandaMart does not make network requests for artwork at runtime.

Maintainers can import Fandom defaults from its public MediaWiki API:

```powershell
python .\scripts\import-fandom-artwork.py
python -m unittest discover -s scripts/tests -p test_fandom_artwork.py
```

The importer matches catalog models to the gallery, verifies each file's
GTA VI screenshot license template, and writes original PNGs into
`assets/vehicles/` plus per-file credits in `assets/fandom-credits.tsv`.
The staging script packages them into `release/plugins/catalog/catalog.pak`.
It also writes the checked-in
[mapping and credit manifest](src/gameplay/fandom-artwork.tsv). The wiki's
[copyright policy](https://gta.fandom.com/wiki/GTA_Wiki:Copyright) allows
image reproduction by default and its screenshot template requires a link back
to each file page; the credits preserve those links. Existing catalog files
are not overwritten. `--keys 51957fdf,d29f94cd` limits a maintainer import.
All runtime catalog images are stored in `assets/`, without duplicate Fandom
and original copies. The release catalog contains only `catalog.pak`.

The staging script packages the merged source catalog, keeps originals for
unmatched vehicles, and embeds
`originals.tsv` and `fandom-credits.tsv` in the archive. It packages all
catalog PNGs into one indexed `catalog.pak`, then removes loose PNGs that
were packaged. Loose files remain
supported as overrides. The archive stores PNGs without recompressing them
and uses CRC-32 per entry; VISE hashes the archive once. The packer can reuse
an existing archive when the loose catalog is no longer present:

```powershell
python .\scripts\pack-catalog.py --catalog .\assets --output .\release\plugins\catalog\catalog.pak --prune
python -m unittest discover -s scripts/tests -p test_pack_catalog.py
```

### Solid photo jobs

All jobs are opt-in and write to a fresh capture directory; existing named
captures are not overwritten. They do not spawn a backdrop or capture empty
frames. These jobs compare vehicle coordinates, not separate camera presets;
the camera follows the vehicle's framing unless a job explicitly rotates both.

| Job | Behavior |
| --- | --- |
| `locations` | Three locations: airport apron, Grassrivers, and 7th Avenue Garage. Filenames use `veh-<id>-<location>.png`. |
| `matrix` | Six locations (airport, Grassrivers, Ambrosia farmland, Autograph Aviation Hangar 2, Westline Warehouse yard, and Pegassi Residences Garage) and six vehicle coordinates per location: `p1-center`, `p2-left`, `p3-right`, `p4-forward`, `p5-back`, and `p6-diagonal`. Outdoor offsets are 8 m; indoor offsets are 3 m. |
| `hangar` | 50 vehicle coordinates inside Autograph Aviation Hangar 2, numbered `h01` through `h50`. The camera stays in the same relative front-three-quarter position; coordinates concentrate near the blank wall. |
| `orbit` | 36 total photos at 10-degree steps (0 through 350), alternating two selected vehicles at hangar h15. The vehicle and camera rotate together, keeping the vehicle angle constant while changing the background. |
| `fixed` | Every selected vehicle at h15 and 120 degrees, verified against frame 3243. Boats and aircraft stay at that hangar position rather than moving to water. Review oversized models individually. |

Use `LARP_SHOP_PHOTOS_LOCATIONS=airport,hangar` and
`LARP_SHOP_PHOTOS_PLACEMENTS=p1,p3` to narrow a `matrix` run. Filenames
include location and placement, e.g. `veh-51957fdf-ambrosia-p3-right.png`.
For `orbit`, put the sedan first and pickup second:
`LARP_SHOP_PHOTOS_KEYS=5d8d764d,d29f94cd` (Tailgater2 and Bison).
Leave `LARP_SHOP_PHOTOS_KEYS` unset for the whole catalog in `fixed` mode.

For `fixed`, the player stays at a fixed point inside the hangar to avoid
crossing the entrance and triggering location labels. The default wait is
five seconds; `LARP_SHOP_PHOTOS_FIXED_WAIT=7000` was used for the flagged
retakes. Three neutral fill lights are enabled by default;
`LARP_SHOP_PHOTOS_FIXED_LIGHT=0` disables them. Large models are framed from
at most 10 m, with a wider field of view to avoid the foreground railing.

Run in a separate test game session with the following environment set before
launching. The tool moves the player and controls the camera; do not use it
in a normal play session. Restart after deploying the staged DLL.

```powershell
$env:LARP_SHOP = '1'
$env:LARP_CAPTURE = (Resolve-Path .).Path + '\target\studio-captures'
New-Item -ItemType Directory -Force $env:LARP_CAPTURE | Out-Null
$env:LARP_CAPTURE_FULLRES = '1'
$env:LARP_SHOP_PHOTOS = 'matrix'
$env:LARP_SHOP_PHOTOS_KEYS = '51957fdf,0b1572c3'
& 'E:\GTA6-Tequila\tequila-launcher.exe' --play
```

The example IDs are Astron (ordinary car) and Dump (large vehicle). `matrix`
produces 72 solid images for those two and `locations` produces six. For
two selected vehicles, `hangar` produces 100; `orbit` always produces 36
total images across the two.
Use the launcher, not `tequila.exe` directly: it injects the configured native
renderer, game paths, save data, and shader cache. Configure it for `native`
and the existing data folder; do not point a test at a new data folder.
The capture variables above are inherited by the game.

The launcher clears environment overrides for its own renderer settings.
Do not use `LARP_FRAME_GENERATION=off` or `LARP_RR=off` with `--play`: live
native logs confirmed that those values were ignored while the saved settings
still selected `2x` and Ray Reconstruction `on`. Instead, close the game and
import [pandamart-studio.tequila-settings.json](scripts/pandamart-studio.tequila-settings.json)
in Tequila's **Settings > Graphics > Share settings > Import**, then restart.
The profile selects `Frame generation: off`, `Ray Reconstruction: off`,
`Max Ray Tracing: off` (`beer_rr`), and `Reflection quality: low`. Max RT
otherwise forces reflection quality to `ultra`. It preserves the current
graphics values supplied for this checkout and does not change launcher paths,
engine, display, HDR, or saves. The launcher backs up `settings.ini` to
`settings-old.ini` on import; after testing, use the launcher's restore
button or import a prior export to return to normal play. A capture is still a
window screenshot; it does not expose an isolated vehicle or alpha capture
mode. Full resolution avoids Tequila's default half-size capture.

Tequila may write `frame-N.png` instead of the requested name. PandaMart
copies the first complete frame after each capture request to the expected
name and checks that the PNG is complete. Review photos visually before
packaging; the native photo tool and frame-name fallback were verified live.

### Optional transparent studio experiment

The separate `studio` job captures the vehicle and an empty frame at the same
camera, as `studio-<id>-vehicle.png` and `studio-<id>-empty.png`. It is not
needed for solid photos. The paired captures and Python generator were tested
with Astron and Dump; the output was not publishable (holes and shadow
artifacts for Astron; the Dump mask reached an edge). Do not assume paired
captures produce a usable alpha, and do not generate catalog assets from them
without visual review.

`LARP_SHOP_PHOTOS_STUDIO_WAIT` waits after posing and after removing the
vehicle for shadows and streaming to settle (`1000..30000` ms, default
`5000`). `LARP_SHOP_PHOTOS_STUDIO_DARK=1` is the studio default: overlapping
black wall and floor panels and three neutral lights, held at 13:00. The
expanded black backdrop covered the view in a live test; set it to `0` to
compare against the outdoor scene. The experimental
`LARP_SHOP_PHOTOS_STUDIO_GREEN=1` uses a green-screen model instead; it
rendered no green pixels in a live test, so it is not a reliable default.
The capture job restores shader state and removes panels when it finishes.

The dependency-free generator and its tests are:

```powershell
python .\scripts\studio-thumbnails.py --capture .\target\studio-captures --output .\target\studio-catalog\thumbnails\vehicles --mask
python .\scripts\validate-catalog-thumbnails.py --catalog .\target\studio-catalog --category vehicles --list-missing
python -m unittest discover -s scripts/tests -p test_studio_thumbnails.py
```

`--mask` writes diagnostic masks under `thumbnails/masks`.
For live world captures, `--roi 0.1,0.12,0.9,0.9 --shadow --fill 2048`
can exclude connected sky/world changes and proportional ground shadows. The
ROI is `left,top,right,bottom` as capture fractions; the tool rejects a
subject reaching an ROI edge. `--fill` and `--grow` tune enclosed holes and
weak edge pixels; `--green` is for an actual green-screen pair. The generator
refuses to overwrite an output unless `--overwrite` is supplied. The physical
backdrop is not a separate interior or native alpha mode: post-processing
still determines alpha. See [Tequila's public source](https://github.com/recompdev/tequila)
for the capture options and native behavior.

## Shared source

`src/gameplay` holds shared gameplay; `src/state/settings` and
`src/phone-ui/phonescreen` hold shared UI code. `src/core` and
`src/text` hold shared configuration and English formatting. The Windows
adapters in `src/host` include those files directly. The Cargo
package name `larp-core` is retained for compatibility; it is not a separate
runtime or launcher workspace. PandaMart is English-only: it does not read
the system locale or load translation catalogs.

The plugin entry and its Luau bridge live in `src/plugin`; `src/modsig`
holds native signatures and their integration tests. All Rust source and
package manifests are under `src/`; `scripts/` contains tooling, not source.

Rust uses `snake_case` for modules and functions and `PascalCase` for types.
The [rustfmt configuration](rustfmt.toml) sets a 100-column width; preserve
local formatting when changing legacy modules rather than reformatting an
entire file. Keep shared logic independent of a specific Windows adapter
unless the boundary is documented. Tests live beside their crates or under
`scripts/tests` for the offline PowerShell, Luau, and Python tooling.

## Windows adapter crates

- `src/host/gpu`: the phone data adapter, not a GPU renderer. It holds
  semantic pages, PNG and furniture artwork, category glyphs, and purchase
  offer timing. The VISE Luau shell draws the phone.
- `src/host/hle`: the Windows gameplay host adapter. It connects shared
  gameplay to title input, save calls, runtime state, and the overlay used for
  furniture editing and prompts.
- `src/host/loader`: native-code patching and detour support. It checks
  x86 instructions and asks VISE to place hooks; it also supports patches and
  call stubs VISE cannot own. It is not a separate launcher.
