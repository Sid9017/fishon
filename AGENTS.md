# Fishon · 钓个鱼

A pixel-art fishing game for Gizlet handhelds, ported from the H106 Lua game `fishing`. Setup, controls and key files are in [README.md](README.md).

## Commands

Run these from the repository root. `./scripts/dev.sh test` must pass before each commit. Also run `./scripts/dev.sh package` after changing the build, packaging, assets, or `gizlet.toml`.

| Command | Does |
| --- | --- |
| `./scripts/dev.sh run` | Plays on the desktop with the keyboard and any controller |
| `./scripts/dev.sh build` | A release build |
| `./scripts/dev.sh test` | Physics, casts, fights, catalogues, saves, input and sounds, without a window |
| `./scripts/dev.sh package` | Writes the `.gzl` packages declared in `gizlet.toml` to `dist/` |
| `./scripts/dev.sh shots` | Renders the Store screenshots into `store/` |

## Rules for this game

- Keep the pixel style: draw into the canvas through `src/gfx.rs` only, with hard edges and flat colours; gradients are `gfx::bands` with dithering, never smooth blends. Text uses the 12 px pixel font at whole scales, or the 5×7 glyphs for small numbers.
- Physics runs at a fixed 120 Hz (`rod::H`). Keep the H106 numbers in `rod.rs`, `rope.rs` and `sim.rs` unless a change is deliberate and tested; a cast must stay frame-rate independent.
- A new species needs both names, a Latin name, notes in both languages, a behaviour profile and a habitat; `fish::tests` checks the catalogue.
- Tackle uses real-world brands and model names across rods, reels, lines and lures while keeping existing item `id`s compatible with saved games.
- After changing text, run `scripts/fonts.py` and check it reports no missing characters.
- Regenerate the Store screenshots with `./scripts/dev.sh shots` when a screen they show changes. The icon and the cover are paintings, recorded in `ASSETS.md`; `scripts/store-art.sh` sets the cover's title.

## Gizlet rules

- `gizlet.toml` describes the app for the Store and devices, as the [format specification](https://github.com/gizlet/gizlet/blob/main/docs/gizlet-toml.md) defines. Keep `id`, the package targets, and the save layout compatible with released versions.
- Check the R36S (640×480), R36MAX2 (1024×768) and a wide desktop window. Render at the panel's native size with the same 640×480 logical playfield. Use `FISHON_WINDOW=1024x768 FISHON_SCALE=1` for R36MAX2 captures.
- Keep every screen usable with the D-pad, A, and B, and keyboard equivalents on desktop. Confirm and back follow the Launcher's A/B setting in `GIZLET_SWAP_AB`.
- Read the keyboard and controllers through gizlet/device-input. Do not add a key table of the app's own, and do not read keys in the browser build.
- Keep saves and app state under `GIZLET_SAVE_DIR`. Choose localized text from `GIZLET_LANG`.
- Ship only code and assets the project may redistribute. Record each third-party asset in `ASSETS.md` and keep the license notices of copied code.
- Keep `README.md` and this file current when commands, controls, structure, or rules change.
