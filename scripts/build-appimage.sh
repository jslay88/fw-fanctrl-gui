#!/usr/bin/env bash
# Pack the release binary as an AppImage at the given path.
#
# Nothing is bundled besides the app itself: the few libraries it needs are part
# of every desktop, and graphics libraries have to match the host's driver. See
# packaging/appimage/bundle.yml for the list.
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "Usage: $0 <output.AppImage>" >&2
  exit 1
fi
output="$(realpath "$1")"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT

appdir="$workdir/AppDir"
make -C "$root" --no-print-directory install DESTDIR="$appdir" PREFIX=/usr
install -Dm644 "$root/LICENSE" "$appdir/usr/share/licenses/fw-fanctrl-gui/LICENSE"
ln -s usr/bin/fw-fanctrl-gui "$appdir/AppRun"
ln -s usr/share/applications/fw-fanctrl-gui.desktop "$appdir/fw-fanctrl-gui.desktop"
ln -s usr/share/icons/hicolor/256x256/apps/fw-fanctrl-gui.png "$appdir/fw-fanctrl-gui.png"
install -m644 "$root/packaging/appimage/bundle.yml" "$appdir/.bundle.yml"

# The continuous runtime is type2 with static FUSE, so hosts do not need libfuse.so.2.
tool="$workdir/appimagetool.AppImage"
curl -fsSL -o "$tool" \
  https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
chmod +x "$tool"
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$tool" "$appdir" "$output"
