#!/usr/bin/env bash
# Packs the Linux build into dist/clipcraft_<version>_amd64.deb.
# Usage: packaging/build-deb.sh 1.2.3   (after `flutter build linux --release`)
set -euo pipefail
version="${1:?version, for example 1.2.3}"
root="$(cd "$(dirname "$0")/.." && pwd)"
bundle="$root/app/build/linux/x64/release/bundle"
id=dev.clipcraft.clipcraft
[ -x "$bundle/clipcraft" ] || { echo "Build the app first: no $bundle" >&2; exit 1; }
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
pkg="$work/clipcraft"
mkdir -p "$pkg/DEBIAN" "$pkg/opt/clipcraft" "$pkg/usr/bin" "$work/debian" "$root/dist"
cp -a "$bundle/." "$pkg/opt/clipcraft/"
strip --strip-unneeded "$pkg/opt/clipcraft/lib/libclipcraft_engine.so" "$pkg/opt/clipcraft/lib/clipcraft-reader"
ln -s /opt/clipcraft/clipcraft "$pkg/usr/bin/clipcraft"
install -Dm644 "$root/packaging/$id.desktop" "$pkg/usr/share/applications/$id.desktop"
install -Dm644 "$root/packaging/$id.svg" "$pkg/usr/share/icons/hicolor/scalable/apps/$id.svg"
install -Dm644 "$root/app/assets/licences.txt" "$pkg/usr/share/doc/clipcraft/copyright"
chmod -R u=rwX,go=rX "$pkg"

# The system libraries it was linked with, FFmpeg above all, decide where it can be installed.
echo "Source: clipcraft" > "$work/debian/control"
libraries="$(cd "$work" && dpkg-shlibdeps -O --ignore-missing-info -l"$pkg/opt/clipcraft/lib" \
  "$pkg/opt/clipcraft/clipcraft" "$pkg/opt/clipcraft/lib/clipcraft-reader" "$pkg"/opt/clipcraft/lib/*.so 2> "$work/log" | sed 's/^shlibs:Depends=//')" \
  || { cat "$work/log" >&2; exit 1; }
cat > "$pkg/DEBIAN/control" <<CTL
Package: clipcraft
Version: $version
Architecture: amd64
Maintainer: ClipCraft <noreply@github.com>
Section: video
Priority: optional
Installed-Size: $(du -sk "$pkg" | cut -f1)
Depends: $libraries, libvulkan1
Recommends: mesa-vulkan-drivers | vulkan-icd, fonts-noto-color-emoji, espeak-ng, pkexec | policykit-1
Homepage: https://github.com/alfinjiji/clipcraft
Description: Private, offline video editor
 Cuts, joins and styles videos, photos, sound and text. Everything happens on this computer.
CTL
dpkg-deb --root-owner-group --build "$pkg" "$root/dist/clipcraft_${version}_amd64.deb"
