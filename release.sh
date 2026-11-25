#!/bin/sh
# Make the release files for Hangar in dist/release/:
#   Hangar-<version>-macos-arm64.dmg   disk image (drag Hangar to Applications)
#   Hangar-<version>-macos-arm64.zip   the same app in a zip
#   RELEASE_NOTES.md                   the change log section of <version>
#   SHA256SUMS                         checksums of the dmg and the zip
#
# Usage:
#   ./release.sh              release build; the git tree must be clean, the
#                             tag v<version> must not exist, and CHANGE_LOG.md
#                             must have a "## <version>" section
#   ./release.sh --snapshot   test build of the current tree; no git checks,
#                             files go to dist/snapshot/
#
# Signing (optional; without it the app is ad-hoc signed):
#   HANGAR_SIGN_ID="Developer ID Application: Name (TEAMID)"
#   HANGAR_NOTARY_PROFILE=<profile>   from: xcrun notarytool store-credentials
set -eu
cd "$(dirname "$0")"

say() { printf '\n== %s\n' "$*"; }
die() { printf '\nrelease.sh: %s\n' "$*" >&2; exit 1; }

SNAPSHOT=0
case "${1:-}" in
  "") ;;
  --snapshot) SNAPSHOT=1 ;;
  -h|--help) awk 'NR > 1 && !/^#/ {exit} NR > 1 {sub(/^# ?/, ""); print}' "$0"; exit 0 ;;
  *) die "unknown option: $1 (use --snapshot or --help)" ;;
esac

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
[ -n "$VERSION" ] || die "cannot read the version from Cargo.toml"
NAME="Hangar-$VERSION-macos-arm64"
OUT=dist/release
if [ "$SNAPSHOT" = 1 ]; then
  NAME="$NAME-snapshot-$(git rev-parse --short HEAD)"
  OUT=dist/snapshot
fi

for tool in cargo codesign hdiutil ditto lipo otool shasum trash; do
  command -v "$tool" >/dev/null 2>&1 || die "$tool is not installed"
done

# ---- 1. Git checks -------------------------------------------------------
if [ "$SNAPSHOT" = 0 ]; then
  say "Check git for v$VERSION"
  [ -z "$(git status --porcelain)" ] || die "the git tree has changes; commit them first"
  if git rev-parse -q --verify "refs/tags/v$VERSION" >/dev/null; then
    die "tag v$VERSION exists; set a new version in Cargo.toml and CHANGE_LOG.md"
  fi
  grep -q "^## $VERSION\b" CHANGE_LOG.md \
    || die "CHANGE_LOG.md has no '## $VERSION' section; rename '## Unreleased' to '## $VERSION - <date>'"
fi

# ---- 2. Type check, lint and tests ---------------------------------------
say "Type check, clippy and tests"
cargo clippy --all-targets -- -D warnings
cargo test

# ---- 3. Build the app ----------------------------------------------------
say "Build dist/Hangar.app"
./bundle.sh
APP=dist/Hangar.app
BIN="$APP/Contents/MacOS/hangar"

if [ -n "${HANGAR_SIGN_ID:-}" ]; then
  say "Sign with $HANGAR_SIGN_ID"
  codesign --force --options runtime --timestamp --sign "$HANGAR_SIGN_ID" "$APP"
fi

# ---- 4. Check the app ----------------------------------------------------
say "Check the app"
codesign --verify --strict "$APP" || die "the code signature is not valid"
[ "$(lipo -archs "$BIN")" = "arm64" ] || die "the binary is not arm64 only"
otool -L "$BIN" | grep -q Metal.framework || die "the binary does not link Metal"
if otool -L "$BIN" | grep -q OpenGL.framework; then die "the binary links OpenGL"; fi
[ "$("$BIN" --version)" = "Hangar v$VERSION" ] || die "the binary does not report v$VERSION"
echo "ok: signature, arm64, Metal, version $VERSION"

# ---- 5. Package ----------------------------------------------------------
say "Package into $OUT/"
if [ -e "$OUT" ]; then trash "$OUT"; fi
mkdir -p "$OUT"
STAGE=$(mktemp -d)
trap 'trash "$STAGE" 2>/dev/null || true' EXIT

ditto "$APP" "$STAGE/Hangar.app"
ln -s /Applications "$STAGE/Applications"
if [ -z "${HANGAR_NOTARY_PROFILE:-}" ]; then
  cat > "$STAGE/READ ME FIRST.txt" <<'EOF'
Hangar - a mod manager for Kerbal Space Program 1 on Apple silicon Macs

INSTALL
  1. Drag Hangar.app to the Applications folder.
  2. This build is not notarized by Apple, so macOS stops the first start.
     Do one of these one time:
       a) Open Hangar. When macOS stops it, open System Settings >
          Privacy & Security, find "Hangar was blocked", and click
          "Open Anyway".
       b) Or, in Terminal:
            xattr -dr com.apple.quarantine /Applications/Hangar.app

Hangar uses the CKAN file formats. CKAN and Hangar can manage the same game.
EOF
fi

ditto -c -k --norsrc --noextattr --noacl --keepParent "$APP" "$OUT/$NAME.zip"
hdiutil create -quiet -volname "Hangar $VERSION" -srcfolder "$STAGE" \
  -fs HFS+ -format UDZO -ov "$OUT/$NAME.dmg"

if [ -n "${HANGAR_NOTARY_PROFILE:-}" ]; then
  [ -n "${HANGAR_SIGN_ID:-}" ] || die "notarization needs HANGAR_SIGN_ID"
  say "Notarize"
  codesign --force --timestamp --sign "$HANGAR_SIGN_ID" "$OUT/$NAME.dmg"
  xcrun notarytool submit "$OUT/$NAME.dmg" --keychain-profile "$HANGAR_NOTARY_PROFILE" --wait
  xcrun stapler staple "$OUT/$NAME.dmg"
  # The zip holds the app before notarization; staple the app and zip it again.
  xcrun stapler staple "$APP"
  ditto -c -k --norsrc --noextattr --noacl --keepParent "$APP" "$OUT/$NAME.zip"
fi

# Release notes: the change log section of this version (Unreleased for a snapshot).
if [ "$SNAPSHOT" = 1 ]; then HEAD="## Unreleased"; else HEAD="## $VERSION"; fi
awk -v h="$HEAD" 'index($0, h) == 1 {on=1; next} on && /^## / {exit} on {print}' CHANGE_LOG.md \
  | sed '/./,$!d' > "$OUT/RELEASE_NOTES.md"

(cd "$OUT" && shasum -a 256 "$NAME.dmg" "$NAME.zip" > SHA256SUMS)

# ---- 6. Check the disk image ---------------------------------------------
say "Check the disk image"
hdiutil verify -quiet "$OUT/$NAME.dmg"
MNT=$(mktemp -d)
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$MNT" "$OUT/$NAME.dmg"
OK=1
codesign --verify --strict "$MNT/Hangar.app" || OK=0
[ "$("$MNT/Hangar.app/Contents/MacOS/hangar" --version)" = "Hangar v$VERSION" ] || OK=0
hdiutil detach -quiet "$MNT"
rmdir "$MNT"
[ "$OK" = 1 ] || die "the app in the disk image does not pass the checks"
echo "ok: disk image mounts, app signature and version"

say "Done"
ls -lh "$OUT"
cat "$OUT/SHA256SUMS"
if [ "$SNAPSHOT" = 0 ]; then
  cat <<EOF

Next steps:
  git tag -a v$VERSION -m "Hangar $VERSION"
  git push origin master v$VERSION
  gh release create v$VERSION $OUT/$NAME.dmg $OUT/$NAME.zip $OUT/SHA256SUMS \\
    --title "Hangar $VERSION" --notes-file $OUT/RELEASE_NOTES.md
EOF
fi
