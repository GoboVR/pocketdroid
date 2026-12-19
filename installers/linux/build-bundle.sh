#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Build the Linux release archive: CLI + Flutter GUI bundle in one folder, plus a .sha256 file.
#
# Usage (from anywhere in the repo):
#   installers/linux/build-bundle.sh [--skip-cargo] [--gui-bundle DIR] [--out DIR]
#
# The GUI must be built first with `cd gui && flutter build linux --release`.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
OUT="$ROOT/dist/linux"
GUI_BUNDLE="$ROOT/gui/build/linux/x64/release/bundle"
SKIP_CARGO=0
NAME="pocketdroid-linux-x86_64"

while [ $# -gt 0 ]; do
  case "$1" in
    --skip-cargo) SKIP_CARGO=1 ;;
    --gui-bundle) shift; GUI_BUNDLE="$1" ;;
    --out) shift; OUT="$1" ;;
    -h|--help) sed -n '2,9p' "$0"; exit 0 ;;
    *) echo "Unknown option: $1" >&2; exit 2 ;;
  esac
  shift
done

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
cp -a "$GUI_BUNDLE/." "$STAGE/$NAME/"
cp "$CLI" "$STAGE/$NAME/pocketdroid"
chmod +x "$STAGE/$NAME/pocketdroid" "$STAGE/$NAME/pocketdroid_gui"
cp "$ROOT/LICENSE" "$STAGE/$NAME/LICENSE"
cp "$ROOT/README.md" "$STAGE/$NAME/README.md"

ARCHIVE="$OUT/$NAME.tar.gz"
rm -f "$ARCHIVE" "$ARCHIVE.sha256"
tar -czf "$ARCHIVE" -C "$STAGE" "$NAME"
(cd "$OUT" && sha256sum "$NAME.tar.gz" > "$NAME.tar.gz.sha256")
echo "==> Built $ARCHIVE"
cat "$ARCHIVE.sha256"
