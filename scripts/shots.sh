#!/usr/bin/env bash
# Renders the Store screenshots from the game itself through the capture mode in
# src/main.rs at the R36MAX2's native 1024×768. The icon and the cover are
# paintings; scripts/store-art.sh renders the cover's title.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --release
save=$(mktemp -d)
trap 'rm -rf "${save:?}"' EXIT
mkdir -p store
for scene in cast fight card page tackle night; do
  GIZLET_LANG=zh GIZLET_SAVE_DIR="$save/$scene" FISHON_WINDOW=1024x768 FISHON_SCALE=1 \
    FISHON_CAPTURE="$PWD/store/$scene.png" FISHON_SCENE="$scene" ./target/release/fishon
done
