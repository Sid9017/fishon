#!/bin/sh
# scripts/package.sh [OUT] [TARGET]: builds the game for TARGET (aarch64 Gizlet OS by default, a
# desktop target, or wasm32-unknown-emscripten for the web) and assembles the app folder and its .gzl.
# Adapted from gizlet/overeaten (MIT).
#
# Gizlet OS needs Python 3.11+, zig, the Rust target aarch64-unknown-linux-gnu and Gizlet runtime 1's
# libraylib.so: set GIZLET_RAYLIB_LIB to the folder holding it (gizlet/os builds it with
# `bazel build --config=r36s //runtime:raylib`).
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-$root/dist/fishon}
target=${2:-aarch64-unknown-linux-gnu}
python=${PYTHON:-python3}
cd "$root"
version=$("$python" -c 'import tomllib; print(tomllib.load(open("gizlet.toml", "rb"))["version"])')
export GIZLET_APP_VERSION="$version"

if [ "$target" = wasm32-unknown-emscripten ]; then
  # The web package: the page the gizlet.io player runs, built by scripts/web.sh with Emscripten active.
  bash scripts/web.sh
  rm -rf "$out"
  mkdir -p "$out"
  cp -R dist/web/. "$out/"
  "$python" scripts/pack.py "$out" "$target"
  exit 0
fi

if [ "$target" = aarch64-unknown-linux-gnu ]; then
  : "${GIZLET_RAYLIB_LIB:?set GIZLET_RAYLIB_LIB to the folder holding runtime 1 libraylib.so}"
  [ -f "$GIZLET_RAYLIB_LIB/libraylib.so" ] || { echo "no libraylib.so in $GIZLET_RAYLIB_LIB" >&2; exit 1; }
  # bindgen reads raylib.h for the device: give it zig's glibc headers.
  zig_lib=$(zig env | sed -n -e 's/.*\.lib_dir = "\(.*\)".*/\1/p' -e 's/.*"lib_dir": *"\([^"]*\)".*/\1/p')
  inc=$zig_lib/libc/include
  [ -d "$inc/generic-glibc" ] || { echo "zig's glibc headers are missing under $inc" >&2; exit 1; }
  export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$root/scripts/zig-cc"
  export CC_aarch64_unknown_linux_gnu="$root/scripts/zig-cc"
  export BINDGEN_EXTRA_CLANG_ARGS_aarch64_unknown_linux_gnu="-isystem $inc/aarch64-linux-gnu -isystem $inc/generic-glibc -isystem $inc/any-linux-any"
  cargo build --release --locked --target "$target" --features gizlet-os
else
  cargo build --release --locked --target "$target"
fi

rm -rf "$out"
mkdir -p "$out/bin" "$out/licenses"
binary=fishon
[ "$target" != x86_64-pc-windows-msvc ] || binary=fishon.exe
cp "target/$target/release/$binary" "$out/bin/$binary"
cp LICENSE "$out/licenses/fishon-MIT.txt"
cp assets/licenses/* "$out/licenses/"
"$python" scripts/pack.py "$out" "$target"
