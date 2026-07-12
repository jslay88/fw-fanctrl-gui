#!/usr/bin/env bash
# Post-process a Tauri AppImage so WebKitGTK uses the host GPU stack.
#
# linuxdeploy bundles Mesa/EGL/Wayland libraries from the CI builder. On rolling
# distros (Arch, CachyOS, etc.) they mismatch the host libglvnd loader and the
# WebKit GPU process aborts with:
#   Could not create default EGL display: EGL_BAD_PARAMETER. Aborting...
# leaving a blank white window.
#
# Repacks with the current appimagetool runtime (type2, static FUSE) so end users
# do not need libfuse.so.2 on the host.
set -euo pipefail

root_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
bundle_dir="${1:-$root_dir/src-tauri/target/release/bundle/appimage}"
appimage="$(find "$bundle_dir" -maxdepth 1 -name '*.AppImage' -type f -print -quit 2>/dev/null || true)"

if [[ -z "$appimage" ]]; then
  echo "No AppImage in $bundle_dir; skipping patch"
  exit 0
fi

echo "Patching AppImage: $appimage"
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT

cp "$appimage" "$workdir/orig.AppImage"
chmod +x "$workdir/orig.AppImage"
(cd "$workdir" && APPIMAGE_EXTRACT_AND_RUN=1 ./orig.AppImage --appimage-extract)

# Rely on the host's standard graphics stack; bundling these causes ABI mismatches.
find "$workdir/squashfs-root" \( -type f -o -type l \) \( \
  -name 'libGL.so*' -o \
  -name 'libEGL.so*' -o \
  -name 'libGLX.so*' -o \
  -name 'libGLdispatch.so*' -o \
  -name 'libgbm.so*' -o \
  -name 'libwayland-*.so*' -o \
  -name 'im-wayland.so' \
\) -delete

cp "$root_dir/packaging/appimage/bundle.yml" "$workdir/squashfs-root/.bundle.yml"
install -Dm644 "$root_dir/packaging/appimage/dev.jslay.fw-fanctrl-gui.metainfo.xml" \
  "$workdir/squashfs-root/usr/share/metainfo/dev.jslay.fw-fanctrl-gui.metainfo.xml"

tool="$workdir/appimagetool.AppImage"
if [[ ! -f "$tool" ]]; then
  curl -fsSL -o "$tool" \
    https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
  chmod +x "$tool"
fi

ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$tool" "$workdir/squashfs-root" "$workdir/patched.AppImage"
cp "$workdir/patched.AppImage" "$appimage"
echo "Patched AppImage written to $appimage"
