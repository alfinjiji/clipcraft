#!/usr/bin/env bash
# Builds FFmpeg (LGPL parts only, shared) and the engine for Android, and puts the
# libraries where Gradle packs them. Usage: engine/android.sh [arm64-v8a|x86_64]...
# Needs ANDROID_HOME with NDK 28.2, make, curl, cmake, ninja and the matching Rust targets.
set -euo pipefail
cd "$(dirname "$0")"
. ./ffmpeg.sh
API=29
NDK="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/28.2.13676358}"
BIN="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
JNI="$PWD/../app/android/app/src/main/jniLibs"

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
      "${PARTS[@]}" --enable-jni --enable-mediacodec \
      --enable-encoder=aac,h264_mediacodec,hevc_mediacodec > configure.log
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
    cargo build --release --locked --lib --bins --target "$triple"
  mkdir -p "$JNI/$abi"
  for l in $LIBS; do cp "$out/lib/lib$l.so" "$JNI/$abi/"; done
  cp "$BIN/../sysroot/usr/lib/$triple/libc++_shared.so" "$JNI/$abi/"
  cp "target/$triple/release/libclipcraft_engine.so" "$JNI/$abi/"
  # A program, but Android only packs what is called like a library.
  cp "target/$triple/release/clipcraft-reader" "$JNI/$abi/libclipcraft-reader.so"
  "$BIN/llvm-strip" --strip-unneeded "$JNI/$abi/"*.so
  ls -la "$JNI/$abi"
done
