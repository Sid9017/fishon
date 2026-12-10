#!/usr/bin/env bash
# Renders the Store screenshots from the game itself through the capture mode in
# src/main.rs: the 640×480 canvas at 2× (1280×960). The icon and the cover are
# paintings; scripts/store-art.sh renders the cover's title.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --release
save=$(mktemp -d)
trap 'rm -rf "${save:?}"' EXIT
shot() { # file scene scale [lang]
  GIZLET_LANG=${4:-zh} GIZLET_SAVE_DIR="$save/$2" FISHON_WINDOW=640x480 FISHON_SCALE="$3" \
    FISHON_CAPTURE="$PWD/store/$1" FISHON_SCENE="$2" ./target/release/fishon
}
mkdir -p store
shot cast.png cast 2
shot fight.png fight 2
shot card.png card 2
shot page.png page 2
shot tackle.png tackle 2
shot night.png night 2
