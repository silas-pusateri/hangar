---
name: hangar-release
description: Commit mixed Hangar changes as separate commits that each build, and make the release files with release.sh (dmg, zip, notes, checksums). Use when the user asks to commit several changes "separately" or "both", to release Hangar, to make a dmg or zip for other people, or to change release.sh or bundle.sh.
---

# Hangar commits and release

## Split mixed changes into commits that each build

One file can hold hunks of two changes (for example `src/gui/app.rs`).
`git add -p` is interactive and not available. Do this:

1. Hunks: `git diff <file> > all.patch`, cut the hunks you want into
   `part.patch` (keep the file header; whole hunks only), then
   `git apply --cached --check part.patch` and `git apply --cached part.patch`.
2. Lines in a text file (for example CHANGE_LOG.md): write the
   intermediate file to the scratchpad, then
   `H=$(git hash-object -w <tmp>)` and
   `git update-index --cacheinfo 100644,$H,<path>`.
3. Check the staged tree alone before the commit:
   `git checkout-index -a -f --prefix=<scratch>/c1/`, then in that folder
   `CARGO_TARGET_DIR=<repo>/target-c1 cargo clippy --all-targets` and
   `cargo test`. It takes a few minutes; run it in the background. After,
   `trash` the folder and `target-c1`.
4. Do not chain `rm` in a command. The user rule is `trash`, and the auto
   mode check refuses a command that mixes git staging with deletes.

## Release

- `./release.sh --snapshot`: test run of the current tree. Use it to prove
  a change to the script. Files go to `dist/snapshot/`.
- `./release.sh`: real release. It needs a clean tree, a new version in
  `Cargo.toml`, and a `## <version> - <date>` section in CHANGE_LOG.md (rename
  `## Unreleased`). The tag `v<version>` must not exist. It prints the
  `git tag` and `gh release create` commands; do not run them unless the user
  asks.
- Check after a script change: `shasum -c SHA256SUMS`, the dmg contents
  (Hangar.app, Applications link, READ ME FIRST.txt), and unzip the zip into
  a temp folder and run `codesign --verify --strict` on it.

## What this found before

- `ditto -c -k --keepParent` puts `._*` files in the zip when the files have
  extended attributes. Use `--norsrc --noextattr --noacl`. The signature
  stays valid after unzip.
- An OpenGL fallback is not necessary: the build is arm64 only with
  `LSMinimumSystemVersion` 11.0, and every such Mac has Metal.
- Without a Developer ID and notarization, macOS 15 and later stops the
  first start. Right-click > Open no longer helps; the user must click
  "Open Anyway" in System Settings > Privacy & Security, or remove the
  quarantine attribute. READ ME FIRST.txt in the dmg says this.
