#!/usr/bin/env bash
# Builds FFmpeg and the engine for 64-bit Windows, on Linux, into app/windows/engine.
# With "tests", the tests instead of the engine, as unit.exe and journeys.exe in the same place.
# Needs: apt install g++-mingw-w64-x86-64-posix libz-mingw-w64-dev nasm clang cmake ninja-build
# and rustup target add x86_64-pc-windows-gnu
set -euo pipefail
cd "$(dirname "$0")"
. ./ffmpeg.sh
triple=x86_64-w64-mingw32
out="$WORK/windows"
if [ ! -f "$out/bin/avformat-60.dll" ]; then
  mkdir -p "$out/build" && cd "$out/build"
  "$WORK/src/configure" --prefix="$out" --target-os=mingw32 --arch=x86_64 --enable-cross-compile \
    --cross-prefix="$triple-" --cc="$triple-gcc-posix" --cxx="$triple-g++-posix" \
    --pkg-config=false --extra-ldflags=-static \
    "${PARTS[@]}" --enable-w32threads --enable-d3d11va --enable-mediafoundation \
    --enable-encoder=aac,h264_mf,hevc_mf,prores_ks > configure.log
  make -j"$(nproc)" install > make.log 2>&1 || { tail -30 make.log; exit 1; }
  cd - > /dev/null
fi
mkdir -p "$out/cmake" # The speech code is built by CMake, which has to be told the same.
cat > "$out/cmake/missing.h" <<'HEADER' # Ubuntu 24.04's Windows headers have only the name for it.
#ifndef __ASSEMBLER__
#include <windows.h>
#ifndef THREAD_POWER_THROTTLING_CURRENT_VERSION
#define THREAD_POWER_THROTTLING_CURRENT_VERSION 1
#define THREAD_POWER_THROTTLING_EXECUTION_SPEED 1
typedef struct { ULONG Version, ControlMask, StateMask; } THREAD_POWER_THROTTLING_STATE;
#endif
#endif
HEADER
cat > "$out/cmake/windows.cmake" <<CMAKE
set(CMAKE_SYSTEM_NAME Windows)
set(CMAKE_SYSTEM_PROCESSOR AMD64)
set(CMAKE_C_COMPILER $triple-gcc-posix)
set(CMAKE_CXX_COMPILER $triple-g++-posix)
set(CMAKE_RC_COMPILER $triple-windres)
set(CMAKE_FIND_ROOT_PATH_MODE_PROGRAM NEVER)
set(CMAKE_PROJECT_INCLUDE $out/cmake/names.cmake)
CMAKE
# Rust looks for libggml.a; on Windows ggml leaves out "lib".
cat > "$out/cmake/names.cmake" <<'CMAKE'
function(cc_names)
  foreach(t ggml ggml-base ggml-cpu)
    if(TARGET ${t})
      set_target_properties(${t} PROPERTIES PREFIX lib)
    endif()
  endforeach()
endfunction()
cmake_language(DEFER DIRECTORY ${CMAKE_SOURCE_DIR} CALL cc_names)
CMAKE
# On Windows this compiler does not align the stack enough for its own wide moves.
unaligned="-Wa,-muse-unaligned-vector-move"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$triple-g++-posix" \
  CC_x86_64_pc_windows_gnu="$triple-gcc-posix" CXX_x86_64_pc_windows_gnu="$triple-g++-posix" \
  AR_x86_64_pc_windows_gnu="$triple-ar" CFLAGS_x86_64_pc_windows_gnu="-include $out/cmake/missing.h $unaligned" \
  CXXFLAGS_x86_64_pc_windows_gnu="$unaligned" \
  CMAKE_TOOLCHAIN_FILE_x86_64_pc_windows_gnu="$out/cmake/windows.cmake" CMAKE_GENERATOR=Ninja \
  FFMPEG_DIR="$out" BINDGEN_EXTRA_CLANG_ARGS="--target=$triple --sysroot=/usr/$triple -D__AMXINTRIN_H -D__AMX_COMPLEXINTRIN_H -D__AMX_FP16INTRIN_H" # not needed, and bindgen writes it wrongly
if [ "${1:-}" != tests ]; then
  cargo build --release --locked --lib --target x86_64-pc-windows-gnu
fi
to="$PWD/../app/windows/engine"
rm -rf "$to" && mkdir -p "$to"
cp "$out"/bin/{avutil,swresample,swscale,avcodec,avformat}-*.dll "$to/"
for l in libstdc++-6 libgcc_s_seh-1 libwinpthread-1; do
  cp "$("$triple-g++-posix" -print-file-name=$l.dll)" "$to/"
done
if [ "${1:-}" != tests ]; then
  cp target/x86_64-pc-windows-gnu/release/clipcraft_engine.dll "$to/"
else
  # Optimising across crates takes minutes and the tests do not need it.
  CARGO_PROFILE_RELEASE_LTO=off cargo test --release --locked --no-run --lib --test engine --target x86_64-pc-windows-gnu \
    --message-format=json | grep -o '"executable":"[^"]*"' | cut -d'"' -f4 | while read -r exe; do
    case $exe in # The reader is built and listed, too, at any place in the list.
      */engine-*) cp "$exe" "$to/journeys.exe" ;;
      */clipcraft_engine-*) cp "$exe" "$to/unit.exe" ;;
    esac
  done
  ls "$to"/{unit,journeys}.exe > /dev/null
fi
"$triple-strip" --strip-unneeded "$to"/*.dll
ls -la "$to"
