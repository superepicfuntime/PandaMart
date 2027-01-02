# PandaMart

Current fork version: **9.0.2**. The previous fork release was **9.0.1**.
See [the changelog](CHANGELOG.md).

PandaMart is a Windows GTA VI mod with two VISE phone apps: **PandaMart**
for private-client purchases, homes, garages, businesses, and services, and
**Pandakea** for browsing furniture and previewing it in your home.

[Requirements](#requirements) · [Install and update](#install-and-update) ·
[Phone apps](#phone-apps) · [Map filters](#map-filters) ·
[Development](#development)

This fork is **Windows-only**. It targets the VISE plugin API and does not
support Linux, PengVIn, or other launchers as separate products. The repository
does not ship a game runner, an emulator, or the VODKA launcher. The source
includes shared gameplay and UI code inherited from that project where needed
by the mod.

## Requirements

- Windows x64 and a copy of GTA VI build `1.0.2.1` that you supply.
- VISE `1.2.6` is the current Tequila runner; `1.2.2` (ABI `1.11`) was
  verified as the baseline.
- VISE `0.9.8` or later for stock-compatible features. On Larp More Better
  `0.9.1`, use VISE `1.1.0` or newer; `1.0.0` and `1.0.1` cannot hook its
  native import relays.

The VISE phone shell is required. The optional vise-apps integration adds
Luau-managed tiles; native tiles remain available without it.

No original game files, proprietary game assets, saves, or proprietary SDK
binaries are included. Catalog artwork is separately credited. Use a trusted
VISE installation and back up your existing PandaMart settings and saves before
updating.

## Install and update

Copy the contents of `plugins/` from a PandaMart release into your VISE
installation's `plugins/` folder. Keep these files together:

```text
plugins/
  phonemod.asi
  pandamart.ini
  phonemod.ini
  catalog/catalog.pak
```

The release also includes `vmod.json` at its root for VISE managed-mod
metadata and SHA-256 payload hashes, and `scripts/pandamart_phone_bridge.luau`
for vise-apps. Copy that script to VISE's `scripts/` folder (or the configured
`scripts_dir`). The [source manifest](vmod.json) is separate from the generated
release manifest.

Restart the game after installing or changing environment settings. Do not replace your
personal `pandamart.ini` or `phonemod.ini` with defaults when updating unless
you want to reset them. Keep `phonemod-saves` and other existing save data.
Catalog prices and their compact phone labels follow the configured values
after a save; edits to `pandamart.ini` are checked periodically and when
Windows reports a file change. Reopen the affected phone page if needed.
If the file is unreadable or over 1 MB, the last valid values stay active;
deleting it restores defaults.

Use `[features]` in `pandamart.ini` to disable individual features. All are
enabled by default: `homes`, `garages`, `businesses`, `empire`, `vehicles`,
`furniture`, `pets`, `bodyguards`, `bribes`, `medical`, `concierge`, `rides`,
and `arms_dealer`.
Set a value to `0` and restart the game. Empire requires Businesses to be
enabled; Pandakea and furniture editing require Homes. `houses` is an alias for
`homes`. Disabling a feature hides its phone entries and, when no features
remain on a tab, that tab too. It does not delete saves or ownership.

## Phone apps

PandaMart uses dark rounded cards, a white focus outline, category icons,
catalog thumbnails, and detail photos. On the Properties tab, Confirm opens
Homes first, followed by Garages, Businesses, and Drugs once a business is
owned. The Windows plugin puts the app on the VISE phone; the old standalone
text-list shortcut has been removed.

Pandakea opens from its own phone tile. Browse departments and products, then
preview furniture in a home you own. Payment happens only when placement is
confirmed. The product page shows its price, slots, and owned/stored counts.
Furniture can appear in multiple departments to make it easier to find; it is
still the same item, with the same saved ID, price, and ownership.

The VISE phone UI uses the existing catalog, purchases, and furniture
placement flow. Keep the packaged `pandamart_phone_bridge.luau` in VISE's
scripts folder; native tiles remain registered when vise-apps is absent.

Open PandaMart from its phone tile. Keyboard controls include arrows, Enter or
Space to confirm, Backspace or Esc to return, and Q or E to change tabs. The
furniture editor shows its own bindings. Use X to sort product lists in either
app; Y remains available for world interactions while a phone app is open.
This fork's interface is English-only.

Vehicle artwork defaults come from [GTA Wiki on Fandom](https://gta.fandom.com/wiki/Vehicles_in_GTA_VI)
when available, so they work offline. PandaMart does not download artwork at
runtime. Existing catalog photos remain as fallbacks and are not overwritten.
The Fandom screenshots are credited to GTA Wiki and Rockstar Games; per-file
credits and links are in [assets/fandom-credits.tsv](assets/fandom-credits.tsv).
The runtime catalog is packaged as `catalog/catalog.pak`; it also contains
[originals.tsv](assets/originals.tsv), which lists vehicles that still use
original artwork or have no replacement.

## Map filters

With stock VISE `0.9.8` or later, permanent PandaMart markers keep their
native stock filters where available and appear under one **PandaMart** root.
Homes remain custom-only. The area groups are
**Vice City**, **Vice Beach**, **West Vice-Dale**, **Leonard**, **Kelly**,
**Mariana**, **Lummox**, and **Keys & islands**. Each contains its homes,
garages and businesses; **Empire** stays separate and appears after a business
is owned. Temporary service pickups keep their native objective markers.
Select the parent or an area to show or hide its markers. If VISE's Game UI
API is unavailable, PandaMart retains stock-style map markers.

On VISE `1.2.2`, navigate down to PandaMart to expand its subcategories. If
they do not appear after wrapping up from PERSONAL, move away and re-enter
PandaMart downward. The nested icons can also shift slightly after navigating
away and back; VISE does not expose a control for that spacing.

## Development

See the [development guide](DEVELOPMENT.md) for setup, architecture, Windows
builds, tests, staging, and release requirements. The [roadmap](TODO.md)
tracks ongoing work, [investigations](docs/INVESTIGATIONS.md) records exploratory
findings, and the [agent guide](AGENTS.md) records fork-specific rules. The
release ZIP must match `release/` without a wrapping folder and must preserve
the fork's `plugins/` layout, not upstream's artifact layout.

## License

PandaMart is licensed under [GPL-3.0-or-later](LICENSE). Third-party source
retains its upstream notices. Publish each binary release alongside equivalent
access to its complete corresponding source at no additional charge.
