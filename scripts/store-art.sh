#!/usr/bin/env bash
# Renders the Store cover, store/cover.jpg, from store/cover.svg: the painting in
# store/art/ with the title set in LXGW WenKai Medium (SIL OFL 1.1). The font is
# not in the repository; pass its TTF from https://github.com/lxgw/LxgwWenKai/releases.
# Needs resvg and ImageMagick. The icon, store/icon.jpg, is a painting used as is.
set -euo pipefail
cd "$(dirname "$0")/.."
font=${1:?usage: scripts/store-art.sh LXGWWenKai-Medium.ttf}
tmp=$(mktemp -d)
trap 'rm -rf "${tmp:?}"' EXIT
(cd store && resvg --use-font-file "$font" --skip-system-fonts --resources-dir . cover.svg "$tmp/cover.png")
magick "$tmp/cover.png" -quality 92 store/cover.jpg
