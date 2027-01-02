# PandaMart changelog

## 9.0.2

- Add per-feature INI toggles for homes, garages, businesses, Empire, vehicles,
  furniture, pets, bodyguards, bribes, medical cover, concierge, private rides,
  and the arms dealer. Disabled features hide their phone entries and empty
  tabs; Pandakea requires Homes. Saves and ownership are preserved.

## 9.0.1

- Reload `pandamart.ini` while playing: poll every two seconds and wake on
  Windows file notifications, keeping the last valid settings on read errors.
- Preserve the selected phone listing when prices reorder it, and refresh
  Pandakea prices without a restart.

## 9.0.0

This is the first release from the Windows-only fork's `main` branch.
The unreleased 8.2.0 checkpoint is included here.

- Publish Windows release ZIPs from GitHub Actions after the fork's checks pass.
- Package all catalog artwork into one indexed archive and track the merged
  source images in `assets/`.
- Group pause-map properties by county and named area under one PandaMart
  root; keep Empire separate and remove generic More rows.

### Included fork changes

- Add VISE managed-mod metadata (`vmod.json`) and SHA-256 hashes for the
  staged release. The source manifest is separate from the packaged copy.
- Verify VISE `1.2.2` (ABI `1.11`) on Tequila. Improve diagnostics for LMB
  `0.9.1` native relay refusals from VISE `1.0.0` and `1.0.1`; VISE `1.1.0`
  or newer is required there.
- Add Windows release staging for the plugin, default INIs, and catalog.
- Remove Linux/PengVIn and standalone runtime/launcher tooling from this fork.
- Consolidate shared source under `src/`: plugin, gameplay, shared state, phone
  UI, core, text, native signatures, and host adapters. Retain existing Cargo
  aliases for compatibility.
- Retire the D3D phone texture hook, folder sprite prototype, standalone
  phone window, native phone-pad shortcuts and old launch events. The VISE
  shell now owns phone rendering and input; furniture editor controls remain.
- Remove locale selection and translation catalogs. PandaMart is English-only;
  English formatting and wrapping now live in `src/text`.
- Rebuild Pandakea's furniture catalog with nine categories and 55 departments.
  The multi-location mapping lists items in alternate departments without
  duplicating ownership or changing saved furniture IDs.
- Improve phone navigation: Homes opens first on Confirm, with Garages below;
  the phone window follows the selected tab and includes category icons,
  thumbnails, and detail photos.
- Move Drugs under Properties after Homes, Garages, and Businesses; keep it
  hidden until a business is owned.
- Restore category glyphs in the VISE phone shell for tabs and rows, including
  rows with thumbnails. The native glyphs share one transparent texture.
- Add native VISE map-filter infrastructure. The current release groups
  properties by area; permanent markers keep stock filters where available,
  except homes remain custom-only. Stock-style markers remain the fallback.
- Keep the shared phone-screen observer active even when legacy tile helpers
  cannot install.
- Group pause-map properties under one PandaMart root by county and named
  areas, without More rows; keep Empire separate and gated by business ownership.
- Keep business purchase notices and long text drawing without a second input
  when VISE does not provide Luau's `utf8` library.
- Compact owned business and upgrade phone pages so descriptions and actions
  stay visible together; reserve sprite budget for business rows, keep locked
  upgrade tiers in order, show taller business photos and a gallery photo
  counter, and use the ambient drug-bag glyph for Empire's map row.
- Preserve PNG transparency in native phone composition and VISE catalog
  uploads; use prepared vehicle and pet thumbnails without replacing detail
  photos. Add a dependency-free thumbnail validator for catalog IDs and alpha.
- Bundle available GTA Wiki/Fandom vehicle screenshot defaults for offline use
  with per-file credits. Existing catalog photos remain as fallbacks and are
  not overwritten; the plugin does not download artwork at runtime. Merge
  replacements with remaining originals and package catalog images in one
  indexed archive so VISE validates one catalog checksum. Track the merged
  source images under `assets/` without duplicate Fandom copies.
- Add an opt-in paired vehicle studio capture and a dependency-free thumbnail
  generator for developer review; normal play does not start it. Add solid
  multi-location and fixed-angle capture jobs for catalog imagery; the
  transparent generator remains optional and is not a release requirement.
- Mirror PandaMart purchase state in VISE story saves when the runner's native
  save callbacks do not fire; retain existing sidecars as a fallback and for
  migration. Warn instead of overwriting damaged VISE state.
- Add an optional Luau phone bridge so vise-apps can list and launch both
  PandaMart and Pandakea; native tiles remain active without vise-apps. The
  VISE phone shell uses the UI kit and a 690x1206 phone-entity render target.
- Keep duplicate vise-apps launches from resetting an open phone shell, and
  block stock phone controls while the shell owns input and through controller
  Back release (80 ms after release) so closing an app does not put away the
  phone or feel unresponsive.
- Connect the VISE phone UI to the existing PandaMart catalog and purchase
  flow and Pandakea's furniture preview/placement flow. The VISE shell is
  required; PandaMart and Pandakea have separate visual identities and
  device-aware button prompts.
- Default PandaMart product sorting to price, compact phone cards and text
  notes, and prioritize controller/keyboard prompts ahead of catalog content
  to prevent VISE's sprite limit from hiding them.
- Group Pandakea's departments into six larger categories and center its
  branding. Show page and row counts, reserve room for full prices, and use Y
  for world interactions while a phone app is open.
- Remove the phone settings and overlay shortcuts, use bumpers for tabs and
  D-pad paging for lists, and prioritize vehicle names as soon as the title
  loads. Product lists fill each page and keep sort status beside the count.
- Use fixed seven-entry PandaMart product pages, show compact prices and
  vehicle facts, and keep detail pages out of product pagination. Wrap long
  titles and descriptions, separate state rows and notifications from buttons,
  and let Left/Right switch exterior and interior photos when both exist.
  Hide the unavailable Submersible from the Boats list.
- Page large Pandakea department groups and merge numbered duplicate names
  without losing products. Add the embedded app logos to the phone headers,
  abbreviate prices from $10K, and remove the always-unavailable Previous owner
  row from homes.
- Fit five Pandakea products per page and toggle price/name sorting. Combine
  related departments and draw the footer before catalog artwork so it is not
  clipped by VISE's sprite limit.
- Use X to sort in both phone apps; Y remains available for world interactions
  while an app is open, without blocking walking.
- Merge Homes, Garages, and Businesses into the Properties tab; move Guards
  and Bribes to Services. Root category rows now use glyphs instead of photos;
  product and detail photos remain. Clarify Pandakea's category/department
  hierarchy in page titles and counts.
- Register all PandaMart map categories in a fixed order and use stock inline
  glyphs in nested filter labels; VISE only accepts row pictures at the top
  level. Register rows and the Homes style as soon as VISE is ready, before
  markers exist, so first-open expansion does not depend on later marker
  creation. Use VISE's implicit safehouse parent for Homes so stock filters
  cannot expose them outside their custom row.
- Remove the Services map filter while keeping temporary pickup markers;
  use convenience-store and lab glyphs for Businesses and Empire.
- Split large home lists between Homes and More homes to avoid VISE strip
  rebuild failures; add all native garages, gate Empire rows and markers on
  business ownership, distinguish business sale/owned icons, and color marker
  frames by category.
- Correct the VISE 1.2.2 custom sprite descriptor so nested store/lab icons
  and colored markers register; split garages into two groups to avoid the
  same strip limit, and keep long home names visible without sale suffixes.
- Let confirmed charges fall back to the title's native payment route when
  direct primary-account verification is ambiguous; unconfirmed accounts still
  cannot pay.
- Resolve the active bank accounts from the title's deep inventory pathsets
  before comparing balances, so equal account totals cannot block purchases.
- Add filled owned/unowned property sprites and VISE-log account diagnostics;
  document Luau reloads and the VISE upward wraparound limitation.
- Use native safehouse/bank frames where available, add dollar/check badges for
  property ownership, and remove status suffixes from property names. Default
  garages to 17 markers in the primary group when a bay is marked.
- Use known native home, garage, owned-business and empire sprites directly;
  document native sprite names from SixStarMods and ZexM.
- Leave stock garage markers in place when PandaMart finds them at the same
  location, preserving the title's garage detail panel and avoiding duplicate
  map icons. PandaMart still provides markers for missing garages, the gallery
  and the airfield.
- Expand short catalog pages into taller rows, enlarge thumbnails, and center
  page arrows while keeping the row count at the bottom right. The gallery
  can cycle through numbered catalog photos beyond exterior/interior.

## 8.1.0 (released 2026-12-25)

Some earlier documentation labeled this release `8.0.1`; `8.1.0` was the
previous released fork version.

- Report fork version `8.1.0` to VISE instead of the Cargo workspace version.
- Improve phone navigation and retain catalog thumbnails and detail photos.
- Add native VISE map filters for Homes, Garages, Businesses, Empire, and Services.
- Keep the shared phone-screen observer active when legacy tile helpers cannot install.
