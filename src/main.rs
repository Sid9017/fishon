//! Fishon · 钓个鱼: a pixel-art fishing game for Gizlet handhelds. Cast with a
//! flick of the stick, fight fish with a balance needle, and fill a fish book
//! at the bay, a reed wetland and a mountain stream.
//!
//! Environment:
//! - `GIZLET_SAVE_DIR`: where progress is kept; `GIZLET_LANG=en` starts in English.
//! - `GIZLET_INPUT_CONFIG`, `GIZLET_SWAP_AB`: the player's controls (gizlet-device-input).
//! - `FISHON_WINDOW=WxH`: the desktop window size. `FISHON_MUTE=1`: no sound.
//! - `FISHON_AUTOPILOT=1`: the angler fishes by itself. `FISHON_RICH=1`: plenty of coins.
//! - `FISHON_CHECK_TEXT=1`: print how many lines each fish note wraps to on its book page, and exit.
//! - `FISHON_PROFILE=1`: every 3 s print the frame time and the most vertices a frame drew.
//! - `FISHON_CAPTURE=FILE.png` with `FISHON_SCENE` (`title`, `spots`, `sea`, `wetland`,
//!   `stream`, `cast`, `fight`, `card`, `book`, `page`, `tackle`, `night`, and the Store's `icon` and `cover`) and
//!   `FISHON_SCALE` (pixels per canvas pixel, 2 by default): render one frame and exit.

mod app;
mod art;
mod cast;
mod draw;
mod fish;
mod gear;
mod gfx;
mod input;
mod proj;
mod rod;
mod rope;
mod save;
mod scene;
mod sim;
mod sky;
mod sound;
mod text;

use app::{App, Screen};
use raylib_sys::{self as ffi, ConfigFlags as F};

/// Without a window system: raylib's DRM platform on the whole panel.
const KMS: bool = cfg!(feature = "gizlet-os");

#[cfg(target_os = "emscripten")]
fn browser_framebuffer() -> (i32, i32) {
    unsafe extern "C" {
        fn fi_screen_pixels(axis: i32) -> i32;
    }
    unsafe { (fi_screen_pixels(0), fi_screen_pixels(1)) }
}

#[cfg(target_os = "emscripten")]
fn script_int(script: &std::ffi::CStr) -> i32 {
    unsafe extern "C" {
        fn emscripten_run_script_int(script: *const std::ffi::c_char) -> i32;
    }
    unsafe { emscripten_run_script_int(script.as_ptr()) }
}

#[cfg(target_os = "emscripten")]
fn window_in_front() -> bool {
    script_int(
        c"globalThis.gizletInput?.active ? (globalThis.gizletInput.active() ? 1 : 0) : (document.hasFocus() ? 1 : 0)",
    ) == 1
}

#[cfg(not(target_os = "emscripten"))]
fn window_in_front() -> bool {
    unsafe { ffi::IsWindowFocused() }
}

fn env_size(name: &str) -> Option<(i32, i32)> {
    let v = std::env::var(name).ok()?;
    let (w, h) = v.split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

fn env_on(name: &str) -> bool {
    std::env::var(name).is_ok_and(|v| v == "1")
}

/// Reads `FISHON_*` settings from `dev.env` in the save folder, one `NAME=VALUE` a line:
/// on the handheld the Launcher starts the game without a shell to set them in.
fn dev_env() {
    let Some(dir) = std::env::var_os("GIZLET_SAVE_DIR") else { return };
    let Ok(text) = std::fs::read_to_string(std::path::Path::new(&dir).join("dev.env")) else { return };
    for line in text.lines() {
        if let Some((k, v)) = line.trim().split_once('=') {
            if k.starts_with("FISHON_") {
                std::env::set_var(k, v);
            }
        }
    }
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--version") => {
            println!("fishon {}", option_env!("GIZLET_APP_VERSION").unwrap_or(env!("CARGO_PKG_VERSION")));
            return;
        }
        Some("--check-install") => {
            println!(
                "Fishon knows {} fish, {} pieces of tackle and {} spots.",
                fish::SPECIES.len(),
                gear::RODS.len() + gear::REELS.len() + gear::LINES.len() + gear::LURES.len(),
                scene::SPOTS.len()
            );
            return;
        }
        _ => {}
    }
    dev_env();
    let capture = std::env::var("FISHON_CAPTURE").ok();
    let asked = env_size("FISHON_WINDOW");
    let mut flags = F::FLAG_VSYNC_HINT as u32;
    if !KMS && !cfg!(target_os = "emscripten") {
        flags |= F::FLAG_WINDOW_RESIZABLE as u32 | F::FLAG_WINDOW_HIGHDPI as u32;
    }
    if capture.is_some() {
        flags |= F::FLAG_WINDOW_HIDDEN as u32;
    }
    let mut batch = unsafe {
        ffi::SetTraceLogLevel(if KMS || env_on("FISHON_TRACE") {
            ffi::TraceLogLevel::LOG_INFO
        } else {
            ffi::TraceLogLevel::LOG_ERROR
        } as i32);
        ffi::SetConfigFlags(flags);
        // A capture never becomes the front app on a Mac.
        #[cfg(all(target_os = "macos", not(feature = "gizlet-os")))]
        if capture.is_some() {
            unsafe extern "C" {
                fn glfwInitHint(hint: i32, value: i32);
            }
            glfwInitHint(0x0005_1002, 0);
        }
        #[cfg(not(target_os = "emscripten"))]
        let (w, h) = if KMS { (0, 0) } else { asked.unwrap_or((640, 480)) };
        #[cfg(target_os = "emscripten")]
        let (w, h) = browser_framebuffer();
        ffi::InitWindow(w, h, c"钓个鱼 · Fishon".as_ptr());
        if !ffi::IsWindowReady() || ffi::rlGetShaderIdDefault() == 0 {
            eprintln!("fishon: the display could not be opened");
            std::process::exit(1);
        }
        // Open small, then grow to a whole multiple of the canvas that fits the screen.
        if !KMS && !cfg!(target_os = "emscripten") && asked.is_none() && capture.is_none() {
            let m = ffi::GetCurrentMonitor();
            let (mw, mh) = (ffi::GetMonitorWidth(m), ffi::GetMonitorHeight(m));
            let k = ((mw as f32 * 0.85 / 320.0).min(mh as f32 * 0.85 / 240.0)).floor().max(2.0) as i32;
            let (ww, wh) = (320 * k, 240 * k);
            ffi::SetWindowSize(ww, wh);
            ffi::SetWindowPosition((mw - ww) / 2, ((mh - wh) / 2).max(30));
        }
        // Panfrost stalls when a flush rewrites a buffer the GPU still reads: rotate many small buffers.
        let mut batch = Box::new(ffi::rlLoadRenderBatch(24, 4096));
        ffi::rlSetRenderBatchActive(batch.as_mut());
        ffi::SetExitKey(0);
        ffi::SetTargetFPS(60);
        if !KMS && !cfg!(target_os = "emscripten") {
            ffi::SetWindowMinSize(320, 240);
        }
        batch
    };
    // Sound is a bonus: a device without audio still plays.
    let audio = capture.is_none()
        && !env_on("FISHON_MUTE")
        && unsafe {
            ffi::InitAudioDevice();
            ffi::IsAudioDeviceReady()
        };
    let sounds = audio.then(sound::Sounds::new);
    let mut controls = input::Controls::new();
    let mut app = App::new(save::Save::load(), sounds);
    app.autopilot = env_on("FISHON_AUTOPILOT");
    #[cfg(target_os = "emscripten")]
    let replay = script_int(c"globalThis.fiReplay === true ? 1 : 0") == 1;
    #[cfg(not(target_os = "emscripten"))]
    let replay = false;
    app.autopilot |= replay;
    let mut frames_left = capture.as_ref().map(|_| setup_capture(&mut app, &controls));
    let icon = capture.is_some() && std::env::var("FISHON_SCENE").is_ok_and(|s| s == "icon");
    // Every glyph the game shows, rasterized before the first frame.
    gfx::seed(seed_text().iter().map(String::as_str));
    if env_on("FISHON_CHECK_TEXT") {
        // How many lines each note wraps to on the book page (288 pixels wide).
        for english in [false, true] {
            text::set_english(english);
            for s in fish::SPECIES {
                let n = gfx::wrap(s.note(), 280.0, 1.0).len();
                println!("{} {} {n} {}", if english { "en" } else { "zh" }, s.id, gfx::measure(s.latin, 1.0));
                // Every fact must leave its label 6 pixels clear (12 more for the period icon).
                for (label, value, icon) in app::facts(s) {
                    let used =
                        gfx::measure(label, 1.0) + 6.0 + if icon { 12.0 } else { 0.0 } + gfx::measure(&value, 1.0);
                    if used > 102.0 {
                        println!("OVERLAP {} {label} {value} {used}", s.id);
                    }
                }
            }
        }
        return;
    }

    let profile = env_on("FISHON_PROFILE");
    let (mut window_start, mut frames, mut sum, mut worst, mut most) = (0.0f64, 0u32, 0.0f32, 0.0f32, 0usize);
    let start = unsafe { ffi::GetTime() };
    #[cfg(target_os = "emscripten")]
    let mut framebuffer = unsafe { (ffi::GetScreenWidth(), ffi::GetScreenHeight()) };
    #[cfg(target_os = "emscripten")]
    let mut reported = None;
    while !unsafe { ffi::WindowShouldClose() } {
        #[cfg(target_os = "emscripten")]
        {
            let next = browser_framebuffer();
            if next != framebuffer {
                unsafe { ffi::SetWindowSize(next.0, next.1) };
                framebuffer = next;
            }
        }
        let dt = if capture.is_some() { 1.0 / 60.0 } else { unsafe { ffi::GetFrameTime() }.min(0.1) };
        let now = unsafe { ffi::GetTime() } - start;
        controls.poll(dt, now);
        let focused = KMS || replay || capture.is_some() || window_in_front();
        if !focused && app.screen == Screen::Fishing && app.paused.is_none() {
            app.paused = Some(0);
        }
        if capture.is_none() || frames_left.is_some_and(|n| n > 1) {
            app.update(dt, &mut controls);
        }
        #[cfg(target_os = "emscripten")]
        if reported != Some((app.screen, app.paused.is_some())) {
            unsafe extern "C" {
                fn emscripten_run_script(script: *const std::ffi::c_char);
            }
            let script =
                std::ffi::CString::new(format!("globalThis.fiScreen?.('{:?}', {})", app.screen, app.paused.is_some()))
                    .unwrap();
            unsafe { emscripten_run_script(script.as_ptr()) };
            reported = Some((app.screen, app.paused.is_some()));
        }
        let shake = if app.shake > 0.0 {
            ((app.time * 90.0).sin() * app.shake * 3.0, (app.time * 71.0).cos() * app.shake * 2.0)
        } else {
            (0.0, 0.0)
        };
        gfx::begin_frame(shake);
        if icon {
            app.draw_icon();
        } else {
            app.draw(&controls);
        }
        gfx::end_frame();
        let drawn = gfx::vertices();
        if let (Some(path), Some(n)) = (&capture, &mut frames_left) {
            *n -= 1;
            if *n == 0 {
                let k = std::env::var("FISHON_SCALE").ok().and_then(|s| s.parse().ok()).unwrap_or(2);
                unsafe { ffi::rlDrawRenderBatchActive() };
                if icon {
                    gfx::capture_crop(path, k, Some((40, 0, 240, 240)));
                } else if app.poster {
                    // 16:9 from the middle of the widest canvas.
                    gfx::capture_crop(path, k, Some((-32, 8, 384, 216)));
                } else {
                    gfx::capture(path, k);
                }
                unsafe { ffi::EndDrawing() };
                eprintln!("fishon: {path}: about {drawn} vertices");
                break;
            }
        }
        unsafe { ffi::EndDrawing() };
        if profile {
            let ms = unsafe { ffi::GetFrameTime() } * 1000.0;
            frames += 1;
            sum += ms;
            worst = worst.max(ms);
            most = most.max(drawn);
            if now - window_start >= 3.0 {
                eprintln!(
                    "fishon: frame {:.2} ms avg, {:.2} ms worst, {} vertices most",
                    sum / frames as f32,
                    worst,
                    most
                );
                (window_start, frames, sum, worst, most) = (now, 0, 0.0, 0.0, 0);
            }
        }
    }
    drop(app);
    gfx::unload();
    unsafe {
        if audio {
            ffi::CloseAudioDevice();
        }
        ffi::rlSetRenderBatchActive(std::ptr::null_mut());
        ffi::rlUnloadRenderBatch(*batch.as_mut());
        ffi::CloseWindow();
    }
}

/// Every fixed string the game draws, in both languages, so the font atlas holds them before play.
fn seed_text() -> Vec<String> {
    let mut out = Vec::new();
    for english in [false, true] {
        text::set_english(english);
        for s in fish::SPECIES {
            out.push(format!("{}{}{}{}", s.zh, s.en, s.note_zh, s.note_en));
        }
        for id in gear::SLOTS.iter().flat_map(|s| s.ids()) {
            out.push(gear::name(id).to_string());
        }
        for spot in scene::SPOTS {
            out.push(format!("{}{}", spot.name(), spot.blurb()));
        }
    }
    text::set_english(std::env::var("GIZLET_LANG").is_ok_and(|l| l.starts_with("en")));
    out.push("0123456789,.:/-+×?？！，。、：（）·— abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ".into());
    out
}

/// Puts the app in the scene a capture asks for. Returns the frames to draw first.
fn setup_capture(app: &mut App, _c: &input::Controls) -> u32 {
    let scene = std::env::var("FISHON_SCENE").unwrap_or_else(|_| "sea".into());
    let mut c = input::Controls::new();
    let step = |app: &mut App, c: &mut input::Controls, seconds: f32| {
        for _ in 0..(seconds * 60.0) as usize {
            app.update(1.0 / 60.0, c);
        }
    };
    app.save.taught = true;
    let spot = match scene.as_str() {
        "wetland" => scene::Spot::Wetland,
        "stream" | "fight" => scene::Spot::Stream,
        _ => scene::Spot::Sea,
    };
    let fish_until = |app: &mut App, c: &mut input::Controls, want: sim::State, limit: f32| {
        app.autopilot = true;
        for _ in 0..(limit * 60.0) as usize {
            app.update(1.0 / 60.0, c);
            if app.sim.state == want {
                break;
            }
        }
        app.autopilot = false;
    };
    match scene.as_str() {
        "title" => step(app, &mut c, 2.0),
        "spots" => {
            app.go(Screen::Spots);
            app.spot_sel = 1;
            step(app, &mut c, 1.0);
        }
        "sea" | "wetland" | "stream" | "night" => {
            app.start_fishing(spot);
            if scene == "night" {
                app.start_fishing(scene::Spot::Wetland);
                app.hour = 21.5;
            } else {
                app.hour = 8.5;
            }
            app.sim.throw(cast::Throw { power: 0.8, aim: -0.1, stick: true });
            step(app, &mut c, 4.0);
        }
        "cast" => {
            app.start_fishing(scene::Spot::Sea);
            app.hour = 17.6;
            app.sim.throw(cast::Throw { power: 1.0, aim: 0.15, stick: true });
            step(app, &mut c, 0.75);
        }
        "fight" => {
            app.start_fishing(spot);
            app.hour = 7.0;
            fish_until(app, &mut c, sim::State::Fight, 240.0);
            step(app, &mut c, 1.5);
        }
        "card" => {
            app.start_fishing(scene::Spot::Wetland);
            app.hour = 16.5;
            fish_until(app, &mut c, sim::State::Landed, 400.0);
            step(app, &mut c, 1.6);
        }
        "book" | "page" => {
            // FISHON_FISH picks the page; FISHON_ALL=1 fills the whole book; FISHON_BOOK picks the spot.
            let only = std::env::var("FISHON_FISH").ok();
            let all = env_on("FISHON_ALL");
            for s in fish::SPECIES.iter().step_by(if all { 1 } else { 3 }) {
                app.save.record(s.id, s.cm((s.min_kg + s.max_kg) / 2.0), (s.min_kg + s.max_kg) / 2.0, s.spot.index());
            }
            app.go(Screen::Book);
            app.book_spot = match std::env::var("FISHON_BOOK").as_deref() {
                Ok("wetland") => scene::Spot::Wetland,
                Ok("stream") => scene::Spot::Stream,
                _ => scene::Spot::Sea,
            };
            app.book_sel = std::env::var("FISHON_SEL")
                .ok()
                .and_then(|n| n.parse().ok())
                .unwrap_or(if app.book_spot == scene::Spot::Sea { 6 } else { 0 });
            step(app, &mut c, 0.5);
            let tab: usize = std::env::var("FISHON_TAB").ok().and_then(|t| t.parse().ok()).unwrap_or(0);
            if scene == "page" {
                if let Some(id) = &only {
                    app.save.record(id, 999.0, 999.0, 0);
                }
                app.open_book_at(only.as_deref().unwrap_or("sea.seabass"));
                if let Some(p) = &mut app.page {
                    p.tab = tab.min(2);
                }
                step(app, &mut c, 1.2);
            }
        }
        "tackle" => {
            app.save.coins = 640;
            app.go(Screen::Tackle);
            app.shop_slot = std::env::var("FISHON_SLOT").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
            app.shop_sel = std::env::var("FISHON_SEL").ok().and_then(|n| n.parse().ok()).unwrap_or(4);
            step(app, &mut c, 0.5);
        }
        "icon" => {}
        "haul" => {
            // The catch card for FISHON_FISH at its largest.
            let id = std::env::var("FISHON_FISH").unwrap_or_else(|_| "sea.seabass".into());
            let s = fish::by_id(&id).expect("FISHON_FISH names a species");
            app.start_fishing(s.spot);
            app.sim.haul = Some(sim::Haul::Fish { species: s, kg: s.max_kg, cm: s.cm(s.max_kg) });
            app.sim.state = sim::State::Landed;
            app.sim.landing_clock = 0.9;
            app.sim.line = None;
            app.card = Some((true, false, s.value(s.max_kg)));
            step(app, &mut c, 0.4);
        }
        "cover" => {
            app.poster = true;
            step(app, &mut c, 1.0);
            app.hour = 17.9;
        }
        other => eprintln!("fishon: unknown scene {other}"),
    }
    3
}
