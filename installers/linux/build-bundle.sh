#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Build the Linux release archive: CLI + Flutter GUI bundle + signed Link APK in one folder,
# plus a .sha256 file.
#
# Usage (from anywhere in the repo):
#   installers/linux/build-bundle.sh [--skip-cargo] [--gui-bundle DIR] [--link-apk PATH] [--out DIR]
#
# The GUI must be built first with `cd gui && flutter build linux --release`.
# The signed Link APK is copied as pocketdroid-link.apk beside the pocketdroid program.
# Default Link APK: dist/pocketdroid-link-1.0.0-release.apk (or POCKETDROID_LINK_APK).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
OUT="$ROOT/dist/linux"
GUI_BUNDLE="$ROOT/gui/build/linux/x64/release/bundle"
LINK_APK="${POCKETDROID_LINK_APK:-$ROOT/dist/pocketdroid-link-1.0.0-release.apk}"
SKIP_CARGO=0
NAME="pocketdroid-linux-x86_64"

while [ $# -gt 0 ]; do
  case "$1" in
    --skip-cargo) SKIP_CARGO=1 ;;
    --gui-bundle) shift; GUI_BUNDLE="$1" ;;
    --link-apk) shift; LINK_APK="$1" ;;
    --out) shift; OUT="$1" ;;
    -h|--help) sed -n '2,10p' "$0"; exit 0 ;;
    *) echo "Unknown option: $1" >&2; exit 2 ;;
  esac
  shift
done

if [ ! -f "$LINK_APK" ]; then
  echo "Missing signed Link APK at $LINK_APK." >&2
  echo "Build it with companion Gradle (see companion/README.md), or pass --link-apk /path/to/pocketdroid-link.apk." >&2
  exit 1
fi

if [ "$SKIP_CARGO" = 0 ]; then
  echo "==> Building the pocketdroid CLI (release)"
  (cd "$ROOT" && cargo build --release -p pocketdroid-cli --bin pocketdroid)
fi

CLI="$ROOT/target/release/pocketdroid"
if [ ! -f "$CLI" ]; then
  echo "Missing $CLI. Run without --skip-cargo, or build it first." >&2
  exit 1
fi
if [ ! -x "$GUI_BUNDLE/pocketdroid_gui" ]; then
  echo "Missing GUI bundle at $GUI_BUNDLE/pocketdroid_gui." >&2
  echo "Build it first: (cd gui && flutter build linux --release)" >&2
  exit 1
fi

STAGE="$(mktemp -d "${TMPDIR:-/tmp}/pd-bundle.XXXXXX")"
trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$STAGE/$NAME" "$OUT"

# The GUI looks for the CLI next to its own binary, so both live in the same folder.
# The CLI looks for pocketdroid-link.apk beside itself, so the signed Link APK lives there too.
cp -a "$GUI_BUNDLE/." "$STAGE/$NAME/"
cp "$CLI" "$STAGE/$NAME/pocketdroid"
cp "$LINK_APK" "$STAGE/$NAME/pocketdroid-link.apk"
chmod +x "$STAGE/$NAME/pocketdroid" "$STAGE/$NAME/pocketdroid_gui"
cp "$ROOT/LICENSE" "$STAGE/$NAME/LICENSE"
cp "$ROOT/README.md" "$STAGE/$NAME/README.md"

ARCHIVE="$OUT/$NAME.tar.gz"
rm -f "$ARCHIVE" "$ARCHIVE.sha256"
tar -czf "$ARCHIVE" -C "$STAGE" "$NAME"
(cd "$OUT" && sha256sum "$NAME.tar.gz" > "$NAME.tar.gz.sha256")
echo "==> Built $ARCHIVE"
echo "==> Bundled signed Link APK as $NAME/pocketdroid-link.apk"
cat "$ARCHIVE.sha256"
