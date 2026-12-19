#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Pocketdroid Linux installer (GUI + CLI).
#
# One line:
#   curl -fsSL https://raw.githubusercontent.com/GoboVR/pocketdroid/main/installers/linux/install.sh | sh
#
# Options (with curl | sh, pass them after `sh -s --`):
#   --from <file-or-url>   install this release archive instead of the latest GitHub release
#   --no-qemu              do not offer to install QEMU and the UEFI firmware
#   --uninstall            remove Pocketdroid (keeps your Android data)
#   --purge                with --uninstall: also delete the default Pocketdroid data folder
#   --prefix <dir>         install folder (default: ~/.local/opt/pocketdroid)
#
# The archive is checked against its SHA-256 checksum before anything is installed.
# Pocketdroid is installed for the current user only (~/.local). The script is not run as root
# and never runs sudo without asking on the terminal first.
set -eu

RELEASE_BASE="${POCKETDROID_RELEASE_BASE:-https://github.com/GoboVR/pocketdroid/releases/latest/download}"
ARCHIVE_NAME="pocketdroid-linux-x86_64.tar.gz"
ARCHIVE_URL="$RELEASE_BASE/$ARCHIVE_NAME"
FROM=""
PREFIX="${POCKETDROID_PREFIX:-$HOME/.local/opt/pocketdroid}"
BIN_DIR="$HOME/.local/bin"
DESKTOP_DIR="$HOME/.local/share/applications"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/pocketdroid"
DO_QEMU=1
UNINSTALL=0
PURGE=0

say() { printf '%s\n' "$*"; }
warn() { printf 'Note: %s\n' "$*" >&2; }
die() { printf 'Error: %s\n' "$*" >&2; exit 1; }

usage() {
  sed -n '2,17p' "$0" | sed 's/^# \{0,1\}//'
}

while [ $# -gt 0 ]; do
  case "$1" in
    --from) [ $# -ge 2 ] || die "--from needs a file or URL."; FROM="$2"; shift ;;
    --prefix) [ $# -ge 2 ] || die "--prefix needs a folder."; PREFIX="$2"; shift ;;
    --no-qemu) DO_QEMU=0 ;;
    --uninstall) UNINSTALL=1 ;;
    --purge) PURGE=1 ;;
    -h|--help) usage; exit 0 ;;
    *) die "Unknown option: $1 (try --help)" ;;
  esac
  shift
done

uninstall() {
  say "Removing Pocketdroid…"
  rm -rf "$PREFIX"
  rm -f "$BIN_DIR/pocketdroid" "$BIN_DIR/pocketdroid-gui"
  rm -f "$DESKTOP_DIR/pocketdroid.desktop"
  if [ "$PURGE" = 1 ]; then
    rm -rf "$DATA_DIR"
    say "Removed the Pocketdroid data folder ($DATA_DIR)."
  else
    say "Kept your Android data in $DATA_DIR (use --purge to delete it too)."
  fi
  say "Pocketdroid was removed."
}

if [ "$UNINSTALL" = 1 ]; then
  uninstall
  exit 0
fi

if [ "$(uname -s)" != "Linux" ]; then
  die "This installer is for Linux. Use the Windows installer or the macOS build on other systems."
fi
case "$(uname -m)" in
  x86_64|amd64) ;;
  *) die "This release is for x86_64 PCs. Your PC is $(uname -m)." ;;
esac

TMP="$(mktemp -d "${TMPDIR:-/tmp}/pocketdroid-install.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT HUP INT TERM

fetch() {
  url="$1"; dest="$2"
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --retry 2 -o "$dest" "$url"
  elif command -v wget >/dev/null 2>&1; then
    wget -q -O "$dest" "$url"
  else
    die "Pocketdroid needs curl or wget to download its files."
  fi
}

sha256_of() {
  command -v sha256sum >/dev/null 2>&1 || die "Pocketdroid needs sha256sum to check the download."
  sha256sum "$1" | awk '{print $1}'
}

# Work out the archive and checksum source.
if [ -n "$FROM" ]; then
  case "$FROM" in
    http://*|https://*)
      ARCHIVE_SRC="$FROM"
      SHA_SRC="$FROM.sha256"
      ;;
    *)
      [ -f "$FROM" ] || die "The archive does not exist: $FROM"
      ARCHIVE_SRC=""
      SHA_SRC="$FROM.sha256"
      [ -f "$SHA_SRC" ] || die "Missing checksum file: $SHA_SRC"
      ;;
  esac
else
  ARCHIVE_SRC="$ARCHIVE_URL"
  SHA_SRC="$ARCHIVE_URL.sha256"
fi

say "Downloading Pocketdroid…"
if [ -n "$ARCHIVE_SRC" ]; then
  case "$ARCHIVE_SRC" in
    http://*) die "Refusing to download over plain http: $ARCHIVE_SRC" ;;
  esac
  fetch "$ARCHIVE_SRC" "$TMP/$ARCHIVE_NAME" || die "Could not download $ARCHIVE_SRC"
  ARCHIVE="$TMP/$ARCHIVE_NAME"
else
  ARCHIVE="$FROM"
fi
case "$SHA_SRC" in
  http://*|https://*) fetch "$SHA_SRC" "$TMP/archive.sha256" || die "Could not download the checksum $SHA_SRC"; SHA_FILE="$TMP/archive.sha256" ;;
  *) SHA_FILE="$SHA_SRC" ;;
esac

EXPECTED="$(awk 'NR==1 {print tolower($1)}' "$SHA_FILE")"
case "$EXPECTED" in
  [0-9a-f]*) ;;
  *) die "The checksum file is empty or damaged." ;;
esac
[ "${#EXPECTED}" = 64 ] || die "The checksum file is damaged."
ACTUAL="$(sha256_of "$ARCHIVE")"
[ "$ACTUAL" = "$EXPECTED" ] || die "The download does not match its checksum. Nothing was installed. Try again."

say "Unpacking…"
if tar -tzf "$ARCHIVE" | grep -Eq '(^/|(^|/)\.\.(/|$))'; then
  die "The archive contains unsafe paths. Nothing was installed."
fi
mkdir -p "$TMP/unpack"
tar -xzf "$ARCHIVE" -C "$TMP/unpack" || die "Could not unpack the archive."
TOP="$(find "$TMP/unpack" -mindepth 1 -maxdepth 1 -type d | head -n 1)"
[ -n "${TOP:-}" ] || die "The archive has no top folder."
[ -f "$TOP/pocketdroid_gui" ] && [ -f "$TOP/pocketdroid" ] || die "The archive does not contain Pocketdroid."

say "Installing Pocketdroid to $PREFIX…"
mkdir -p "$(dirname "$PREFIX")"
STAGE="$PREFIX.stage.$$"
OLD="$PREFIX.old.$$"
rm -rf "$STAGE" "$OLD"
mkdir -p "$STAGE"
cp -a "$TOP/." "$STAGE/"
chmod +x "$STAGE/pocketdroid" "$STAGE/pocketdroid_gui"
if [ -e "$PREFIX" ]; then
  mv "$PREFIX" "$OLD"
  if ! mv "$STAGE" "$PREFIX"; then
    mv "$OLD" "$PREFIX"
    die "Could not replace the old Pocketdroid folder."
  fi
  rm -rf "$OLD"
else
  mv "$STAGE" "$PREFIX"
fi

mkdir -p "$BIN_DIR" "$DESKTOP_DIR"
ln -sf "$PREFIX/pocketdroid" "$BIN_DIR/pocketdroid"
ln -sf "$PREFIX/pocketdroid_gui" "$BIN_DIR/pocketdroid-gui"
cat > "$DESKTOP_DIR/pocketdroid.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Pocketdroid
Comment=LineageOS Android virtual machines
Exec="$PREFIX/pocketdroid_gui"
Terminal=false
Categories=Utility;
EOF
VERSION="$("$PREFIX/pocketdroid" --version 2>/dev/null || echo "Pocketdroid")"
say "Installed $VERSION."

case ":${PATH:-}:" in
  *":$BIN_DIR:"*) ;;
  *) warn "$BIN_DIR is not in your PATH. Add it with: export PATH=\"\$HOME/.local/bin:\$PATH\"" ;;
esac

qemu_ok() {
  command -v qemu-system-x86_64 >/dev/null 2>&1 || return 1
  command -v qemu-img >/dev/null 2>&1 || return 1
  out="$(qemu-system-x86_64 -device virtio-gpu-pci,help 2>&1 || true)"
  printf '%s' "$out" | grep -q 'options:' || return 1
  for f in /usr/share/edk2/x64/OVMF_CODE.4m.fd /usr/share/edk2-ovmf/x64/OVMF_CODE.4m.fd \
           /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/ovmf/x64/OVMF_CODE.4m.fd \
           /usr/share/OVMF/OVMF_CODE.fd /usr/share/edk2/ovmf/OVMF_CODE.fd; do
    [ -f "$f" ] && return 0
  done
  return 1
}

ask() {
  [ -r /dev/tty ] || return 1
  { printf '%s [Y/n] ' "$1" > /dev/tty; } 2>/dev/null || return 1
  { IFS= read -r line < /dev/tty; } 2>/dev/null || return 1
  case "$line" in
    ""|y|Y|yes|YES) return 0 ;;
    *) return 1 ;;
  esac
}

install_qemu_packages() {
  if command -v pacman >/dev/null 2>&1; then
    QEMU_CMD="pacman -S --needed --noconfirm qemu-desktop edk2-ovmf"
  elif command -v apt-get >/dev/null 2>&1; then
    QEMU_CMD="apt-get install -y qemu-system-x86 qemu-utils ovmf"
  elif command -v dnf >/dev/null 2>&1; then
    QEMU_CMD="dnf install -y qemu-kvm qemu-ui-sdl qemu-img edk2-ovmf"
  elif command -v zypper >/dev/null 2>&1; then
    QEMU_CMD="zypper --non-interactive install qemu-x86 qemu-tools ovmf"
  else
    return 2
  fi
  if [ "$(id -u)" = 0 ]; then
    say "Running: $QEMU_CMD"
    # shellcheck disable=SC2086
    $QEMU_CMD
  elif command -v sudo >/dev/null 2>&1; then
    say "Running: sudo $QEMU_CMD"
    # shellcheck disable=SC2086
    sudo $QEMU_CMD
  else
    return 2
  fi
}

if [ "$DO_QEMU" = 0 ]; then
  warn "Skipped the QEMU check (--no-qemu). Run \`pocketdroid doctor\` later."
elif qemu_ok; then
  say "QEMU and the UEFI firmware are ready."
else
  say ""
  say "Pocketdroid needs QEMU with its desktop modules and the UEFI firmware (OVMF)."
  if ask "Install QEMU and the UEFI firmware now? (asks for your password)"; then
    install_qemu_packages
    rc=$?
    if [ "$rc" = 2 ]; then
      warn "Pocketdroid could not find a supported package manager or sudo."
      say "Install QEMU and OVMF with your package manager (for example qemu-desktop + edk2-ovmf, or qemu-system-x86 + qemu-utils + ovmf), then run: pocketdroid doctor"
    elif [ "$rc" = 0 ] && qemu_ok; then
      say "QEMU and the UEFI firmware are ready now."
    elif [ "$rc" = 0 ]; then
      warn "QEMU is still incomplete. Run \`pocketdroid doctor\` to see what is missing."
    else
      warn "The QEMU install did not finish. Run \`pocketdroid doctor\` to see what is missing."
    fi
  else
    say "Skipped. To install it later, run: pocketdroid install-qemu"
  fi
fi

if [ -r /dev/kvm ]; then
  :
else
  warn "KVM is not available for your user. Add yourself to the kvm group (sudo usermod -aG kvm \$USER), log out and back in. Without KVM Android is very slow."
fi

say ""
say "Pocketdroid is installed. Start it from your app menu (Pocketdroid) or run: pocketdroid-gui"
say "Check this PC with: pocketdroid doctor"
