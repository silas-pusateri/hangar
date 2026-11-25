---
name: hangar-isolated-verify
description: Verify a Hangar change end to end (command line and the real egui window) on a fake KSP instance in the scratchpad, so the user's real KSP install and Hangar settings never change. Use after a change to ops/, cli/ or gui/ that moves game files, adds a row-menu action, a filter or a job, or when the user asks to prove a Hangar feature works.
---

# Hangar isolated end-to-end check

Unit tests (`cargo test`) use temp folders and a local file:// repo. They do
not prove the window. Do this check also.

## Rules

- Never point Hangar at the real game folder
  (`~/Library/Application Support/Steam/steamapps/common/Kerbal Space Program`).
  Its CKAN registry and GameData belong to the user.
- Always set `HANGAR_HOME` to a scratchpad folder and `HANGAR_NO_AUTODETECT=1`.
  Then the config, labels, repo cache and download cache are new and private.
- macOS has no `timeout` command. Do not wrap the window in `timeout`.
- The window self-test opens a real window for some seconds. Tell the user
  before you start it. It must run by itself (env vars) and close by itself.
- Never ask the user to click through a scratch window to reproduce a bug.
  For a problem the user reports, get the exact symptom, measure with
  `HANGAR_GUI_FRAMELOG=1`, fix, rebuild `dist/Hangar.app` with `bundle.sh`,
  and ask the user to try that app once.

## Steps

1. Build: `cargo build`.
2. Make the fake instance and get metadata (needs network, about 4000 mods):

   ```bash
   S=<scratchpad>/e2e; mkdir -p $S
   export HANGAR_HOME=$S/home HANGAR_NO_AUTODETECT=1
   B=./target/debug/hangar
   $B instance fake T $S/game 1.12.5 --set-default
   $B update
   ```

3. Command line check. Use a small mod with no dependencies (ModuleManager):
   `$B -y install ModuleManager`, then run the new command, `$B list`, and the
   error paths (already in that state, mod not installed, upgrade refused).
   Look at the files with `ls` / `find` in `$S/game`.
4. Window check. Remove the mod first (the install tour starts from "not
   installed"), then:

   ```bash
   HANGAR_GUI_SELFTEST=$S/report.json HANGAR_GUI_SHOTS=$S/shots \
   HANGAR_GUI_SELFTEST_INSTALL=ModuleManager $B gui
   ```

   Read `notes` and `jobs` in `report.json`. Every job must have `ok: true`.
5. For a new action, add steps to `install_tour` in `src/gui/selftest.rs`:
   call `super::table::apply(app, Action::...)`, wait while `app.busy()`,
   `note()` the row state, set a filter and call `shot()` for a screenshot.
   The function waits for screenshots to be written before the next step.
6. Look at screenshots: `sips -s format png $S/shots/<name>.bmp --out $S/<name>.png`,
   then Read the PNG.

## What this found before

- Status text "1 files": seen only in the screenshot, not in tests.
- An `if let Ok(..)` around a "refused" check let the test pass without
  checking. Make negative checks strict (`unwrap()` the plan, `unwrap_err()`
  the apply).
