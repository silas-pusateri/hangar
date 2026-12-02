# Change log

## Unreleased

### Removed
- `docs/specs/`: the six port-planning documents written against the CKAN C#
  source before the port. Their file references point to a clone that is not
  in this repository, no code or script reads them, and the code carries its
  own CKAN cross-references. They stay available in the git history.

### Changed
- Removed about 350 lines of duplicate code. No behavior change: same output,
  same error text, same window layout. The main merges: one `Default` for the
  large metadata structs instead of hand-written field lists, one
  bounds-check in `meta::relationship` instead of a second copy in
  `resolve::world`, one Save/Cancel button helper for all dialogs, one
  calendar function in `util`, and one config-file loader for `config.json`
  and `labels.json`.
- `.gitignore` also covers `.DS_Store`, `.claude/worktrees/` and
  `.claude/settings.local.json`.

## 0.2.0 - 2026-11-25

### Added
- Disable and enable installed mods. Disable moves the mod's files into
  `<game>/CKAN/disabled/<identifier>/`, so the game does not load the mod;
  enable moves them back. registry.json does not change, so CKAN still lists
  the mod as installed.
  - Window: "Disable" / "Enable" in the row menu, a red "disabled" tag on the
    row, a "Disabled" filter, and a "State" line in the info panel.
  - Command line: `hangar disable <id>...` and `hangar enable <id>...`.
    `hangar list` shows disabled mods with the `D` bullet.
  - A disabled mod is held: "Update all" skips it, and install, upgrade,
    reinstall and replace refuse it until you enable it. Removing a disabled
    mod moves its `CKAN/disabled/<identifier>` folder to the Trash.
  - After a change, Hangar names the enabled mods that need a disabled mod.
  - Enable refuses when a file is already at one of the mod's paths; nothing
    moves. A disable or enable that stopped half way finishes when you run it
    again.
  - On open, Hangar warns about a `CKAN/disabled/` folder of a mod that is no
    longer installed.
- `release.sh` makes the release files in `dist/release/`: a disk image, a
  zip, the release notes from this change log, and SHA256 checksums. It
  stops when the git tree has changes, when the version tag exists, or when
  the change log has no section for the version. It runs clippy and the
  tests, and it checks the signature, the arm64 binary, Metal and the version
  of the app in the disk image. `--snapshot` makes test files from the
  current tree. Developer ID signing and notarization are optional
  (`HANGAR_SIGN_ID`, `HANGAR_NOTARY_PROFILE`).

### Changed
- The window draws with Metal (eframe's wgpu renderer) instead of OpenGL
  (glow). OpenGL is deprecated on macOS; with it, menus and clicks felt slow
  although each frame took about 1 ms of CPU time.
- `HANGAR_GUI_FRAMELOG=1` also writes the UI time and the CPU time of the
  whole previous frame (UI, tessellation and paint) for each frame.
- The Play button is green with white text, in the light and the dark theme.
- The "Choose a mod" dialog and the command line prompt show the cost of each
  provider: the number of other mods it needs and the total download size, for
  example "RealismOverhaul (at least +19 mods, 28.0 MiB)". A list under each
  choice names those mods. The choice with the fewest other mods comes first
  (download count breaks a tie), and a line names the lightest choice. This
  stops an overhaul such as Realism Overhaul from being installed by accident
  for a small need such as RealPlume configs. The choice stays with the user,
  and `--headless` still fails when a choice is necessary (its error text now
  shows the costs too).

## 0.1.0 - 2026-11-24

First version of Hangar, a mod manager for Kerbal Space Program 1. It runs
natively on Apple silicon Macs and it uses the CKAN file formats.

### Added
- One Rust binary with two modes: a window (egui, no arguments) and a command
  line (`hangar <command>`).
- Repository support: the CKAN-meta archive and other CKAN repositories
  (tar.gz or zip), ETag checks, download counts, `repositories.json`.
- Metadata: CKAN spec parsing up to v1.36, exact CKAN version comparison,
  game version ranges, relationships with `any_of`, `provides` and
  `replaced_by`.
- Dependency resolver ported from CKAN: dependencies, conflicts, virtual
  modules with a provider choice, recommendations and suggestions, upgrades,
  replacements, removal of auto-installed mods that are no longer necessary.
- Install and remove with file transactions: a failure rolls back all file
  changes. A held signal (Ctrl-C, SIGTERM, SIGHUP) cannot cut a change in half.
- Download cache with CKAN file names, SHA1 and SHA256 checks, a size limit
  and a free-space check.
- CKAN registry format in `<game>/CKAN/` (registry.json v3, registry.locked,
  installed-*.ckan, history), so CKAN and Hangar can manage the same game.
  When another Hangar window or CKAN has the game folder open, the window
  shows that the instance is in use and opens it when the other program
  closes. The lock message names the program that holds the lock.
- Mod list export (CKAN modpack .ckan, text, markdown, BBCode, CSV, TSV) and
  import of CKAN modpacks from a file or a URL.
- Game instances (add, fake, rename, default, autodetect of Steam installs),
  compatible game versions, labels (held and hidden), install filters,
  play time, the Play button, and a scan for unmanaged DLLs and DLC.
- Window: sortable mod list, CKAN filters and search syntax, info panel with
  metadata, relationships, contents and versions, a Changes tab, dialogs for
  settings, repositories, instances, labels, compatibility, history and
  unmanaged files. The window uses no CPU when it is idle.
- Text size setting: a View menu (80% to 200%) and the keys Cmd+=, Cmd+-
  and Cmd+0. The size is saved in `config.json` (`Hangar.text_size`). The
  layout fits up to 200%: the toolbar goes to two rows, and dialogs are never
  larger than the main window.
- `bundle.sh` builds `dist/Hangar.app` (arm64, ad-hoc signed).

### Changed
- The repo index is parsed as a stream and shares equal data between the
  versions of a mod. Memory after load went from 164 MB to 48 MB (CLI). The
  CKAN output is byte-identical.
- Tests no longer use paths from the development machine. The live install
  test downloads the CKAN-meta archive when `HANGAR_TEST_META` is not set.
