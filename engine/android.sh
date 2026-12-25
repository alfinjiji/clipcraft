#!/usr/bin/env bash
# Builds FFmpeg (LGPL parts only, shared) and the engine for Android, and puts the
# libraries where Gradle packs them. Usage: engine/android.sh [arm64-v8a|x86_64]...
# Needs ANDROID_HOME with NDK 28.2, make, curl, cmake, ninja and the matching Rust targets.
set -euo pipefail
cd "$(dirname "$0")"
VERSION=6.1.7 # Take the newest 6.1 patch release: it reads untrusted files.
SHA=c04e4d8bce99c05fa039355ec2789eeb7a4dbf2f9ba37669081df6b16412889b
API=29
NDK="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/28.2.13676358}"
BIN="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
WORK="$PWD/target/ffmpeg-$VERSION"
JNI="$PWD/../app/android/app/src/main/jniLibs"
LIBS="avutil swresample swscale avcodec avformat"
mkdir -p "$WORK"

if [ ! -d "$WORK/src" ]; then
  curl -sSfL "https://codeload.github.com/FFmpeg/FFmpeg/tar.gz/refs/tags/n$VERSION" -o "$WORK/src.tgz"
  echo "$SHA  $WORK/src.tgz" | sha256sum -c -
  mkdir "$WORK/part" && tar xzf "$WORK/src.tgz" -C "$WORK/part" --strip-components=1
  mv "$WORK/part" "$WORK/src"
fi

for abi in "${@:-arm64-v8a}"; do
  case $abi in
    arm64-v8a) triple=aarch64-linux-android arch=(--arch=aarch64) ;;
    x86_64) triple=x86_64-linux-android arch=(--arch=x86_64 --disable-x86asm) ;; # emulators only
    *) echo "unknown ABI $abi" >&2; exit 1 ;;
  esac
  out="$WORK/$abi"
  if [ ! -f "$out/lib/libavformat.so" ]; then
    mkdir -p "$out/build" && cd "$out/build"
    "$WORK/src/configure" --prefix="$out" --target-os=android --enable-cross-compile \
      "${arch[@]}" --cc="$BIN/$triple$API-clang" --cxx="$BIN/$triple$API-clang++" \
      --ar="$BIN/llvm-ar" --nm="$BIN/llvm-nm" --ranlib="$BIN/llvm-ranlib" --strip="$BIN/llvm-strip" \
      --enable-shared --disable-static --enable-pic --enable-jni --enable-mediacodec \
      --disable-programs --disable-doc --disable-debug --disable-autodetect --enable-zlib \
      --disable-network --disable-avdevice --disable-avfilter --disable-postproc \
      --disable-protocols --enable-protocol=file \
      --disable-encoders --enable-encoder=aac,h264_mediacodec,hevc_mediacodec \
      --disable-muxers --enable-muxer=mp4,mov > configure.log
    make -j"$(nproc)" install > make.log 2>&1 || { tail -30 make.log; exit 1; }
    cd - > /dev/null
  fi
  up=$(echo "$triple" | tr 'a-z-' 'A-Z_') low=${triple//-/_}
  mkdir -p "$out/cmake" # The speech code is built by CMake, which has to be told the same.
  printf 'set(ANDROID_ABI %s)\nset(ANDROID_PLATFORM %s)\ninclude("%s")\n' \
    "$abi" "$API" "$NDK/build/cmake/android.toolchain.cmake" > "$out/cmake/android.toolchain.cmake"
  env "CARGO_TARGET_${up}_LINKER=$BIN/$triple$API-clang" \
    "CC_$low=$BIN/$triple$API-clang" "CXX_$low=$BIN/$triple$API-clang++" "AR_$low=$BIN/llvm-ar" \
    CMAKE_TOOLCHAIN_FILE="$out/cmake/android.toolchain.cmake" CMAKE_GENERATOR=Ninja \
    FFMPEG_DIR="$out" ANDROID_NDK_HOME="$NDK" \
    BINDGEN_EXTRA_CLANG_ARGS="--target=$triple$API --sysroot=$NDK/toolchains/llvm/prebuilt/linux-x86_64/sysroot" \
    cargo build --release --locked --lib --target "$triple"
  mkdir -p "$JNI/$abi"
  for l in $LIBS; do cp "$out/lib/lib$l.so" "$JNI/$abi/"; done
  cp "$BIN/../sysroot/usr/lib/$triple/libc++_shared.so" "$JNI/$abi/"
  cp "target/$triple/release/libclipcraft_engine.so" "$JNI/$abi/"
  "$BIN/llvm-strip" --strip-unneeded "$JNI/$abi/"*.so
  ls -la "$JNI/$abi"
done
