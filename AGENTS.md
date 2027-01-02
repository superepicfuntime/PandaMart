# PandaMart agent guide

Use the [development guide](DEVELOPMENT.md) for setup, architecture, tests,
and release commands. The rules below are specific to this fork.

## Scope

This is the **Windows-only PandaMart fork**. It builds a VISE phone plugin;
it does not support Linux, PengVIn, other launchers as separate products, or a
standalone VODKA runtime. Do not add those platforms, their packaging, or
their CI back into this fork. Shared gameplay is in `src/gameplay`;
`src/state` and `src/phone-ui` hold shared UI and state. Some Cargo
package aliases retain `larp` for compatibility and do not imply launcher support.

## Release artifacts

- The PandaMart ZIP must match the contents of `release/` exactly, without a
  wrapping `release/` folder. Preserve this fork's `plugins/` layout.
- Do not copy upstream PandaMart's release layout or include upstream-only
  files. The ZIP is not meant to reproduce upstream's artifact structure.
- `release/` is also the maintainer's one-click local in-game deployment
  handoff. After native Rust changes, stage the matching release build there
  so it is ready to deploy; no commit or push is required for this handoff.
  Do not substitute a debug DLL. For a published
  ZIP, use a fresh `-ReleaseDir` or verify the entire staging tree: the
  script preserves unrelated files already in an existing release folder.
- The Windows staging script creates `release/plugins/`. ZIP creation is a
  separate task; staging alone does not produce a ZIP.
- Do not overwrite a player's settings or saves when documenting or
  implementing installation or updates. Catalog source artwork is tracked in
  `assets/`; the generated runtime catalog in `release/` is not tracked.
  Use a trusted external catalog only as an explicit override.

## Working in this checkout

- Shared gameplay lives in `src/gameplay`; the Windows plugin entry is
  `src/plugin`. The `src/host/*` crates provide host adapters.
- Keep changes focused and preserve existing user changes; do not revert them
  without permission.
- After an edit, verify that it changed the intended lines. If a patch
  returns an empty diff or the same patch is attempted twice, stop and report
  the mismatch; do not retry identical patches or treat "Modified" alone as
  proof of success.
- Add focused tests when changing behavior. Use [DEVELOPMENT.md](DEVELOPMENT.md)
  for commands and report anything not run, including in-game verification.
- Consider VISE's shared sprite limit when designing phone layouts. Draw
  navigation, prompts and footers before decorative content; warn when a
  proposed design would likely exceed the budget.
- Use documented GTA VI sprite names rather than guessing. The native icon
  references are in [DEVELOPMENT.md](DEVELOPMENT.md#native-map-icons);
  investigate discrepancies when reported instead of requiring another sweep.
- See [TODO.md](TODO.md) for the roadmap and [README.md](README.md) for
  user-facing documentation. Keep completed checklist items in TODO; put
  detailed release notes in [CHANGELOG.md](CHANGELOG.md).
- Ignore upstream release-title, description, and asset conventions, including
  those used for 8.1.0.
- When normalizing documentation or repository conventions, follow existing
  patterns and preserve project-specific exceptions rather than copying
  upstream layout or tooling.

## Fast local checks and staging

- Start Rust edits with `cargo check --locked -p phonemod --target x86_64-pc-windows-msvc`.
  It type-checks without producing a DLL or `.asi`. For a local in-game
  build, use `cargo build --locked -p phonemod --target x86_64-pc-windows-msvc`
  (the unoptimized `dev` profile). Its output is
  `target\x86_64-pc-windows-msvc\debug\phonemod.dll`; never treat it as a
  release artifact or copy it into `release/`.
- Run the smallest relevant tests: `cargo test --locked -p phonemod --lib vise --target x86_64-pc-windows-msvc`
  for the VISE bridge; add `cargo test --locked -p phonemod --lib shopmap::tests --target x86_64-pc-windows-msvc`
  for native map markers/filters, and `cargo test --locked -p modsig --lib --target x86_64-pc-windows-msvc`
  when native signatures or resolution are affected. Keep the same explicit
  target to reuse artifacts and retain `target/` between runs; do not clean it
  routinely. Avoid concurrent Cargo invocations for the same target; they
  contend for its lock and do not speed up a single crate.
- Luau-only edits do not require Cargo or a game restart: copy
  `src/plugin/pandamart_phone_bridge.luau` to VISE's configured `scripts/`
  folder and reload that script through VISE. Restart the game after changing
  native Rust code or an environment setting. `pandamart.ini` reloads while
  playing; check it with `cargo test --locked -p phonemod --lib shopconfig --target x86_64-pc-windows-msvc`.
  Back up the
  existing `phonemod.asi` before manually testing a debug DLL; never overwrite
  player settings or saves.
- When diagnosing a slow build, use `cargo check --timings` or
  `cargo build --release --timings` with `--locked -p phonemod --target x86_64-pc-windows-msvc`.
  Compare cold and warm runs separately; a cold run also builds dependencies.
  Cargo already defaults to the detected CPU count; raising `-j` does not
  parallelize a single crate's codegen or fat-LTO linking. When asked not to
  modify anything in the repo, use `--target-dir` outside the checkout for
  diagnostics; that target is cold unless it already exists.
- Local staging runs a full release build by default. If the matching Windows
  release DLL is already current, `.\scripts\build-pandamart.ps1 -SkipBuild`
  reuses `target\x86_64-pc-windows-msvc\release\phonemod.dll`; it does not
  use the staged `.asi` as a replacement. Omit `-CatalogDir` to package the
  tracked `assets/` source; an explicit override such as `PANDAMART_CATALOG`
  can select a trusted external catalog. The manifest hashes all staged files
  on every run.
- Follow the [Moonpool Mod Manager guide](docs/MOONPOOL.md) for deployment.
  The local dev mod is displayed as `~ Panda Mart Fork Dev`; if `Panda Mart`
  is enabled, ask before disabling it or switching deployment.
- Keep published builds separate: preserve `--locked`, the Windows target and
  release-profile settings (including fat LTO); do not publish local debug
  builds or staging artifacts. The maintainer may request a commit and push.
  Windows checks run on pushes, pull requests and manual dispatch; the release
  workflow runs those checks and publishes a verified ZIP from `main` or a
  matching `v*` tag. See [DEVELOPMENT.md](DEVELOPMENT.md) for details.
