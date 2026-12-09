#!/usr/bin/env bash
set -euo pipefail
: "${EMSDK:?Activate Emscripten 7.0.1 with emsdk_env.sh first}"
target=wasm32-unknown-emscripten
sysroot="$EMSDK/upstream/emscripten/cache/sysroot"
export CMAKE_TOOLCHAIN_FILE_wasm32_unknown_emscripten="$EMSDK/upstream/emscripten/cmake/Modules/Platform/Emscripten.cmake"
export BINDGEN_EXTRA_CLANG_ARGS_wasm32_unknown_emscripten="--sysroot=$sysroot"
export EMCC_CFLAGS="-sUSE_GLFW=3"
mkdir -p dist/web
# The controls come from gizlet-input on the page, through gizlet-device-input's emscripten library.
device_input=$(cargo metadata --locked --format-version=1 --filter-platform "$target" | "${PYTHON:-python3}" -c \
  'import json, sys; print(next(p["manifest_path"] for p in json.load(sys.stdin)["packages"] if p["name"] == "gizlet-device-input"))')
device_input=$(dirname "$device_input")
cargo rustc --release --locked --target "$target" --bin fishon -- \
  -C link-arg=--js-library -C "link-arg=$PWD/web/saves.js" \
  -C link-arg=--js-library -C "link-arg=$device_input/web/src/emscripten.js" \
  -C link-arg=-sASYNCIFY -C link-arg=-sASYNCIFY_STACK_SIZE=131072 \
  -C link-arg=-sALLOW_MEMORY_GROWTH=1 -C link-arg=-sSTACK_SIZE=4194304 \
  -C link-arg=-sGL_ENABLE_GET_PROC_ADDRESS=1 -C link-arg=-sUSE_GLFW=3
# Cargo names the wasm after the crate, with an underscore; the JS loads it by that name.
cp "target/$target/release/fishon.js" "target/$target/release/fishon.wasm" dist/web/
cp web/player.js web/handheld.js web/handheld.css dist/web/
# The page loads gizlet-input from /sdk/input/1.js on the host serving it (gizlet.io or a mirror,
# which serve the game under /play/github.com/<owner>/<repo>/<tag>/, or a test server). A site without /sdk/, such as GitHub Pages, sets
# GIZLET_INPUT_URL=https://gizlet.io/sdk/input/1.js.
sed "s|\"/sdk/input/1.js\"|\"${GIZLET_INPUT_URL:-/sdk/input/1.js}\"|" web/index.html > dist/web/index.html
mkdir -p dist/web/licenses
cp LICENSE dist/web/licenses/fishon-MIT.txt
cp assets/licenses/* dist/web/licenses/
cp "$device_input/LICENSE" dist/web/licenses/gizlet-device-input-MIT.txt
