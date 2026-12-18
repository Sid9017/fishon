# Fishon · 钓个鱼

A pixel-art fishing game for [Gizlet OS](https://github.com/gizlet/os) handhelds such as the R36S, written in Rust with raylib, that also runs on macOS, Windows and in the gizlet.io player. Pull the stick back and flick it to cast, keep a needle in the green through the fight, and fill a fish book at three spots: the bay off a boat's bow, a reed wetland from a wooden jetty, and a mountain stream under a waterfall.

It is a Rust port of the H106 Lua game `fishing` (h2vivi/firmwares `projects/lua/apps/fishing.lua`). The rod's beam model, the XPBD fishing line, the cast strokes, the bite schedule, the fight's actions, losses and balance needle, the 30 sea fish and the sky and weather keep that game's numbers; the pixel look keeps its flat, hard-edged style at a higher resolution with more detail.

| Casting at dusk | The fight | The fish book |
| --- | --- | --- |
| ![Casting](store/cast.png) | ![Fight](store/fight.png) | ![Book](store/page.png) |

## What is new over the H106 game

- **Cast with the stick**: pull the left stick back to load the rod, flick it forward; the quicker the flick, the longer the cast, and its sideways lean aims. Holding A swings a power gauge for buttons and keyboards. Either way the line flies by the same rope physics.
- **Three spots**: the bay (the H106 sea, its reefs and bed), a reed wetland with lily pads, mist and fireflies, and a mountain stream whose current carries the lure back.
- **52 species**: the 30 sea fish plus 12 wetland and 10 stream fish, each with Chinese and English names, a Latin name, a rarity, and notes.
- **The fish book**: a grid per spot, silhouettes until caught, and a page that zooms open from its card with the fish swimming in, its records (longest, heaviest, count, first catch, a ruler against its largest size), habits (fight profile bars, distance and depth), and notes. ←/→ turns pages, ↑/↓ switches tabs, X on a catch card opens its page.
- **Tackle**: 20 rods, 26 reels, 10 lines (strength, abrasion and stealth) and 35 lures and baits from real-world brands and models, drawn as pixel models.
- **Time and weather**: the H106 sky stops, cloud and wind cycle through the day; fish keep their feeding hours.

## Play

The same Gizlet OS package fills the R36S (640×480) and R36MAX2 (1024×768) displays automatically. Both show the same fishing area. Wider windows reveal more scenery at the sides.

| Button | Does | Default keys |
| --- | --- | --- |
| Left stick | Pull back, flick forward: cast; lean: aim | (a controller's stick) |
| Right stick | Rotate clockwise to reel in, counter-clockwise to pay line out (while waiting or fighting) | (a controller's stick) |
| A | Hold for the gauge, release to cast; confirm | Space, Enter, K |
| D-pad ←/→ | Aim; in a fight, push the needle back to the green; menus | Arrows, W A S D |
| L1 / R1 | Push the needle left/right; previous/next tab | Q / E |
| B | Bring the rig home; back | Backspace, J |
| X | Fish book | I |
| Y | Tackle box (swap owned gear while fishing) | U |
| Start | Pause | P |
| Select | Language (title screen) | O |

Keys and controllers are read through [gizlet-device-input](https://github.com/gizlet/device-input), so the player's mapping applies.

## Build

Requirements: [rustup](https://rustup.rs) and CMake (raylib-sys builds a desktop raylib). Gizlet OS packages also need Python 3.11+, [zig](https://ziglang.org) 0.17 and the Rust target `aarch64-unknown-linux-gnu`; the web package needs Emscripten 7.0.1.

| Command | Does |
| --- | --- |
| `./scripts/dev.sh run` | Play on the desktop |
| `./scripts/dev.sh test` | Physics, casts, fights, catalogues, saves, input and sounds, without a window |
| `./scripts/dev.sh build` | A release build |
| `./scripts/dev.sh package [TARGET...]` | `.gzl` packages in `dist/`: Gizlet OS by default (set `GIZLET_RAYLIB_LIB` to runtime 1's `libraylib.so` folder), or `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-pc-windows-msvc`, `wasm32-unknown-emscripten` |
| `./scripts/dev.sh web` | The web page in `dist/web` |
| `./scripts/dev.sh shots` | Renders the Store screenshots at 1024×768 into `store/` |
| `scripts/store-art.sh FONT.ttf` | Renders the Store cover, `store/cover.jpg`, from `store/cover.svg` with LXGW WenKai Medium (needs resvg and ImageMagick) |

`python3 scripts/fonts.py fusion-pixel-12px-proportional-zh_hans.ttf` subsets the pixel font after the text changes (needs fonttools).

| Variable | Effect |
| --- | --- |
| `GIZLET_SAVE_DIR` | Where progress is saved (`~/Library/Application Support/io.gizlet.fishon` on macOS, `%LOCALAPPDATA%\Fishon\saves` on Windows, `./save` elsewhere) |
| `GIZLET_LANG=en` | Start in English (Simplified Chinese otherwise) |
| `GIZLET_INPUT_CONFIG`, `GIZLET_SWAP_AB` | The player's keyboard and controller mapping |
| `FISHON_WINDOW=1024x768` | Desktop window size. Handhelds always use the panel size |
| `FISHON_AUTOPILOT=1` | The angler fishes by itself |
| `FISHON_RICH=1` | Plenty of coins, to try the tackle |
| `FISHON_PROFILE=1` | Every 3 s print the frame time and the most vertices a frame drew |
| `FISHON_MUTE=1` | No sound |
| `FISHON_CAPTURE=FILE.png`, `FISHON_SCENE`, `FISHON_SCALE` | Capture a scene and exit. Set `FISHON_SCALE=1` for the exact window pixels (default 2×) |
| `FISHON_CHECK_TEXT=1` | Check fish book text in both languages at the requested window size |

On the handheld the Launcher passes no environment, so the game also reads `FISHON_*` lines from `dev.env` in its save folder.

## Layout

| Path | Holds |
| --- | --- |
| `src/rod.rs` | The rod's beam model, its 65-point pose and the cast strokes (H106 `RodPhysics`, `rod_pose`, `cast_motion`) |
| `src/rope.rs` | The fishing line: Verlet particles with tension-only XPBD constraints, water and air |
| `src/cast.rs` | Reading a cast from the stick's flick or the A gauge |
| `src/reel.rs` | Reading clockwise/counter-clockwise reel cranking from the right stick |
| `src/sim.rs` | A session: states, encounters, bite, hook set, the fight and the balance needle |
| `src/fish.rs`, `src/gear.rs` | Species and tackle catalogues |
| `src/scene.rs`, `src/sky.rs` | The three spots and the light through the day |
| `src/art.rs`, `src/sprites.rs`, `src/draw.rs` | Pixel art sprite atlases for fish, lures and tackle; the live view |
| `src/app.rs` | Screens: title, spots, fishing, fish book, tackle shop |
| `src/gfx.rs` | Native rendering and clipping in 640×480 logical coordinates, dithering, the pixel font and the H106 5×7 glyphs |
| `src/input.rs`, `src/sound.rs`, `src/save.rs`, `src/text.rs` | Controls, sounds and music, progress, text |
| `scripts/`, `web/` | Build, packaging and the web shell (adapted from gizlet/lights-on) |

## License

Code under MIT, see [LICENSE](LICENSE). The font and the music keep their own licenses, see [ASSETS.md](ASSETS.md) and `assets/licenses/`.
