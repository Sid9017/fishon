#!/usr/bin/env bash
# Renders the Store art from the game itself through the capture mode in src/main.rs:
# screenshots are the 320×240 canvas at 4× (1280×960), the cover a 384×216 crop of
# the widest canvas at 5× (1920×1080), and the icon the 240×240 centre square at 3× (720×720).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --release
save=$(mktemp -d)
trap 'rm -rf "${save:?}"' EXIT
shot() { # file scene scale [window] [lang]
  GIZLET_LANG=${5:-zh} GIZLET_SAVE_DIR="$save/$2" FISHON_WINDOW="${4:-640x480}" FISHON_SCALE="$3" \
    FISHON_CAPTURE="$PWD/store/$1" FISHON_SCENE="$2" ./target/release/fishon
}
mkdir -p store
shot cast.png cast 4
shot fight.png fight 4
shot card.png card 4
shot page.png page 4
shot tackle.png tackle 4
shot night.png night 4
shot cover.png cover 5 856x480
shot icon.png icon 3
