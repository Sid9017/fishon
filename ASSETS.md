# Assets

The spots, fish, lures, tackle and every other picture are drawn in code (`src/scene.rs`, `src/art.rs`, `src/draw.rs`); the sound effects are synthesized at start-up (`src/sound.rs`). The third-party assets are one font and two music loops.

| File | What | Author | Source | License |
| --- | --- | --- | --- | --- |
| `assets/fonts/FusionPixel12-subset.ttf` | Fusion Pixel Font, 12 px proportional, Simplified Chinese, subset by `scripts/fonts.py` | TakWolf, with glyphs from Ark Pixel Font, Cubic 11 and Galmuri | [TakWolf/fusion-pixel-font](https://github.com/TakWolf/fusion-pixel-font) release 2026.11.10 | SIL Open Font License 1.1, `assets/licenses/FusionPixel-OFL.txt`, `ArkPixel-OFL.txt`, `Cubic11-OFL.txt`, `Galmuri-LICENSE.txt` |
| `assets/music/calm.ogg` | "Fishing F6": a mix of Bossa Shop Theme (HD) by SpringySpringo, Gentle Waves — Quiet Beach by Andrew Holman (amholma) and ship_creak by Walter_Odington | as listed | The H106 game's `fishing/audio/normal.opus` (h2vivi/firmwares, `BGM_CREDITS.md`), converted to Ogg Vorbis | CC0 |
| `assets/music/fight.ogg` | "Fishing B5": an 11 s excerpt of **Sneaky Snitch** by Kevin MacLeod (incompetech.com) | Kevin MacLeod | The H106 game's `fishing/audio/fight.opus`, converted to Ogg Vorbis | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), `assets/licenses/MUSIC.md` |

Code adapted from [gizlet/lights-on](https://github.com/gizlet/lights-on) and [gizlet/overeaten](https://github.com/gizlet/overeaten) (MIT, © 2026 gizlet): `src/input.rs`, the text atlas in `src/gfx.rs`, the build and packaging scripts and the web shell in `web/`. The game rules and the 30 sea species port the H106 game `fishing` from h2vivi/firmwares.
