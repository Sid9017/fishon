# Assets

The spots, fish, lures, tackle and every other picture are drawn in code (`src/scene.rs`, `src/art.rs`, `src/draw.rs`); the sound effects are synthesized at start-up (`src/sound.rs`). The third-party assets are one font, two music loops and the two Store paintings.

| File | What | Author | Source | License |
| --- | --- | --- | --- | --- |
| `assets/fonts/FusionPixel12-subset.ttf` | Fusion Pixel Font, 12 px proportional, Simplified Chinese, subset by `scripts/fonts.py` | TakWolf, with glyphs from Ark Pixel Font, Cubic 11 and Galmuri | [TakWolf/fusion-pixel-font](https://github.com/TakWolf/fusion-pixel-font) release 2026.11.10 | SIL Open Font License 1.1, `assets/licenses/FusionPixel-OFL.txt`, `ArkPixel-OFL.txt`, `Cubic11-OFL.txt`, `Galmuri-LICENSE.txt` |
| `assets/music/calm.ogg` | "Fishing F6": a mix of Bossa Shop Theme (HD) by SpringySpringo, Gentle Waves — Quiet Beach by Andrew Holman (amholma) and ship_creak by Walter_Odington | as listed | The H106 game's `fishing/audio/normal.opus` (h2vivi/firmwares, `BGM_CREDITS.md`), converted to Ogg Vorbis | CC0 |
| `assets/music/fight.ogg` | "Fishing B5": an 11 s excerpt of **Sneaky Snitch** by Kevin MacLeod (incompetech.com) | Kevin MacLeod | The H106 game's `fishing/audio/fight.opus`, converted to Ogg Vorbis | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), `assets/licenses/MUSIC.md` |
| `store/icon.jpg`, `store/art/cover-painting.jpg` | The Store icon and the cover's painting: an Atlantic tarpon leaping on a line, hand-painted style | Generated for this project with ByteDance Seedream 5.0 (doubao-seedream-5-0-flash) on 2026-12-09; the generator's watermark was painted over and the cover cropped to 16:9 | This repository | Shipped with the project under its MIT license |
| `store/cover.jpg` | The Store cover: the painting with the title set in LXGW WenKai Medium by `scripts/store-art.sh` | LXGW (font) | [lxgw/LxgwWenKai](https://github.com/lxgw/LxgwWenKai) | The font is SIL Open Font License 1.1; only the rendered title is shipped, not the font |

Code adapted from [gizlet/lights-on](https://github.com/gizlet/lights-on) and [gizlet/overeaten](https://github.com/gizlet/overeaten) (MIT, © 2026 gizlet): `src/input.rs`, the text atlas in `src/gfx.rs`, the build and packaging scripts and the web shell in `web/`. The game rules and the 30 sea species port the H106 game `fishing` from h2vivi/firmwares.
