#!/usr/bin/env bash
# Builds FFmpeg and the engine for Macs with Apple chips, on such a Mac. With an app as
# argument, as `flutter build macos` makes it, puts them inside and signs it for running locally.
# Needs Xcode's command line tools, cmake and Rust.
set -euo pipefail
app=${1:+$(cd "$1" && pwd)} # Before leaving the folder it is relative to.
cd "$(dirname "$0")"
. ./ffmpeg.sh
export MACOSX_DEPLOYMENT_TARGET=12.0
out="$WORK/macos"
if [ ! -f "$out/lib/libavformat.dylib" ]; then
  mkdir -p "$out/build" && cd "$out/build"
  # The libraries find each other beside themselves.
  "$WORK/src/configure" --prefix="$out" --install-name-dir=@rpath --cc=clang \
    "${PARTS[@]}" --enable-videotoolbox \
    --enable-encoder=aac,h264_videotoolbox,hevc_videotoolbox,prores_ks > configure.log
  make -j"$(sysctl -n hw.ncpu)" install > make.log 2>&1 || { tail -30 make.log; exit 1; }
  cd - > /dev/null
fi
FFMPEG_DIR="$out" RUSTFLAGS="-C link-arg=-Wl,-rpath,@loader_path -C link-arg=-Wl,-rpath,$out/lib" \
  cargo build --release --locked --lib --bins
[ -n "$app" ] || exit 0
to="$app/Contents/Frameworks"
for l in $LIBS; do # Under the name the others ask for, such as libavcodec.60.dylib.
  cp -L "$out/lib/lib$l.dylib" "$to/$(basename "$(otool -D "$out/lib/lib$l.dylib" | tail -1)")"
done
cp target/release/libclipcraft_engine.dylib target/release/clipcraft-reader "$to/"
# No path of the building computer.
for f in "$to/libclipcraft_engine.dylib" "$to/clipcraft-reader"; do install_name_tool -delete_rpath "$out/lib" "$f"; done
strip -x "$to"/*.dylib "$to/clipcraft-reader"
codesign --force --sign - "$to"/*.dylib "$to/clipcraft-reader"
codesign --force --sign - --entitlements ../app/macos/Runner/Release.entitlements "$app"
codesign --verify --deep --strict "$app"
ls -la "$to"
