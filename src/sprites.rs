//! Embedded realistic pixel-art sprite atlases for all 52 fish species,
//! 4 reel archetypes, line spool, rod icon, 14 lure/bait types, and 4 junk items.
//! Each atlas is loaded lazily with nearest-neighbour filtering alongside an
//! in-memory solid white silhouette mask for underwater shadows and uncaught book entries.

use raylib_sys::{self as ffi, Color, Rectangle, Texture2D, Vector2};
use std::cell::RefCell;

static GEAR_ATLAS: &[u8] = include_bytes!("../assets/sprites/gear.png");
static FISH_ATLAS: &[u8] = include_bytes!("../assets/sprites/fish.png");

#[derive(Clone, Copy, Debug)]
pub struct SpriteRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy)]
struct AtlasPair {
    color: Texture2D,
    mask: Texture2D,
}

thread_local! {
    static GEAR_TEX: RefCell<Option<AtlasPair>> = const { RefCell::new(None) };
    static FISH_TEX: RefCell<Option<AtlasPair>> = const { RefCell::new(None) };
}

fn load_pair(bytes: &[u8]) -> Option<AtlasPair> {
    if !unsafe { ffi::IsWindowReady() } {
        return None;
    }
    unsafe {
        let mut img = ffi::LoadImageFromMemory(c".png".as_ptr(), bytes.as_ptr(), bytes.len() as i32);
        ffi::ImageFormat(&mut img, ffi::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32);
        let color = ffi::LoadTextureFromImage(img);
        ffi::SetTextureFilter(color, ffi::TextureFilter::TEXTURE_FILTER_POINT as i32);

        // Build solid-white mask texture preserving original alpha for crisp silhouettes.
        let mask_img = ffi::ImageCopy(img);
        let pixels = (mask_img.width as usize) * (mask_img.height as usize);
        if !mask_img.data.is_null() {
            let slice = std::slice::from_raw_parts_mut(mask_img.data as *mut u8, pixels * 4);
            for px in slice.chunks_exact_mut(4) {
                px[0] = 255;
                px[1] = 255;
                px[2] = 255;
            }
        }
        let mask = ffi::LoadTextureFromImage(mask_img);
        ffi::SetTextureFilter(mask, ffi::TextureFilter::TEXTURE_FILTER_POINT as i32);

        ffi::UnloadImage(mask_img);
        ffi::UnloadImage(img);
        Some(AtlasPair { color, mask })
    }
}

fn gear_textures() -> Option<AtlasPair> {
    GEAR_TEX.with(|slot| {
        if let Some(p) = *slot.borrow() {
            return Some(p);
        }
        let p = load_pair(GEAR_ATLAS)?;
        *slot.borrow_mut() = Some(p);
        Some(p)
    })
}

fn fish_textures() -> Option<AtlasPair> {
    FISH_TEX.with(|slot| {
        if let Some(p) = *slot.borrow() {
            return Some(p);
        }
        let p = load_pair(FISH_ATLAS)?;
        *slot.borrow_mut() = Some(p);
        Some(p)
    })
}

pub fn unload() {
    GEAR_TEX.with(|slot| {
        if let Some(p) = slot.borrow_mut().take() {
            unsafe {
                ffi::UnloadTexture(p.color);
                ffi::UnloadTexture(p.mask);
            }
        }
    });
    FISH_TEX.with(|slot| {
        if let Some(p) = slot.borrow_mut().take() {
            unsafe {
                ffi::UnloadTexture(p.color);
                ffi::UnloadTexture(p.mask);
            }
        }
    });
}

pub fn gear_rect(name: &str) -> Option<SpriteRect> {
    match name {
        "reel_spin" => Some(SpriteRect { x: 109.0, y: 4.0, w: 78.0, h: 92.0 }),
        "reel_bait" => Some(SpriteRect { x: 218.0, y: 108.0, w: 92.0, h: 65.0 }),
        "reel_round" => Some(SpriteRect { x: 426.0, y: 108.0, w: 92.0, h: 56.0 }),
        "reel_fly" => Some(SpriteRect { x: 330.0, y: 4.0, w: 92.0, h: 91.0 }),
        "line_spool" => Some(SpriteRect { x: 426.0, y: 4.0, w: 92.0, h: 87.0 }),
        "junk_can" => Some(SpriteRect { x: 271.0, y: 4.0, w: 55.0, h: 92.0 }),
        "junk_book" => Some(SpriteRect { x: 522.0, y: 4.0, w: 92.0, h: 85.0 }),
        "junk_bottle" => Some(SpriteRect { x: 191.0, y: 4.0, w: 76.0, h: 92.0 }),
        "junk_boot" => Some(SpriteRect { x: 26.0, y: 4.0, w: 79.0, h: 92.0 }),
        "lure_minnow" => Some(SpriteRect { x: 452.0, y: 184.0, w: 108.0, h: 38.0 }),
        "lure_balsa" => Some(SpriteRect { x: 116.0, y: 233.0, w: 108.0, h: 37.0 }),
        "lure_paddletail" => Some(SpriteRect { x: 4.0, y: 233.0, w: 108.0, h: 38.0 }),
        "lure_crank" => Some(SpriteRect { x: 522.0, y: 108.0, w: 108.0, h: 50.0 }),
        "lure_popper" => Some(SpriteRect { x: 4.0, y: 184.0, w: 108.0, h: 45.0 }),
        "lure_pencil" => Some(SpriteRect { x: 340.0, y: 184.0, w: 108.0, h: 41.0 }),
        "lure_spinner" => Some(SpriteRect { x: 116.0, y: 184.0, w: 108.0, h: 44.0 }),
        "lure_spoon" => Some(SpriteRect { x: 228.0, y: 233.0, w: 108.0, h: 27.0 }),
        "lure_vib" => Some(SpriteRect { x: 314.0, y: 108.0, w: 108.0, h: 60.0 }),
        "lure_frog" => Some(SpriteRect { x: 228.0, y: 184.0, w: 108.0, h: 44.0 }),
        "lure_worm" => Some(SpriteRect { x: 340.0, y: 233.0, w: 108.0, h: 24.0 }),
        "lure_bobber" => Some(SpriteRect { x: 4.0, y: 4.0, w: 18.0, h: 100.0 }),
        "lure_fly" => Some(SpriteRect { x: 4.0, y: 108.0, w: 98.0, h: 72.0 }),
        "lure_corn" => Some(SpriteRect { x: 106.0, y: 108.0, w: 108.0, h: 66.0 }),
        "rod_icon" => Some(SpriteRect { x: 4.0, y: 275.0, w: 192.0, h: 14.0 }),
        _ => None,
    }
}

pub fn fish_rect(id: &str) -> Option<SpriteRect> {
    match id {
        "sea.rockfish" => Some(SpriteRect { x: 564.0, y: 86.0, w: 136.0, h: 71.0 }),
        "sea.black_bream" => Some(SpriteRect { x: 4.0, y: 86.0, w: 136.0, h: 74.0 }),
        "sea.yellowfin_bream" => Some(SpriteRect { x: 673.0, y: 4.0, w: 136.0, h: 75.0 }),
        "sea.blackfish" => Some(SpriteRect { x: 284.0, y: 86.0, w: 136.0, h: 73.0 }),
        "sea.rabbitfish" => Some(SpriteRect { x: 144.0, y: 86.0, w: 136.0, h: 74.0 }),
        "sea.puffer" => Some(SpriteRect { x: 424.0, y: 433.0, w: 136.0, h: 53.0 }),
        "sea.seabass" => Some(SpriteRect { x: 844.0, y: 238.0, w: 136.0, h: 61.0 }),
        "sea.coral_trout" => Some(SpriteRect { x: 4.0, y: 306.0, w: 136.0, h: 61.0 }),
        "sea.barracuda" => Some(SpriteRect { x: 144.0, y: 492.0, w: 136.0, h: 41.0 }),
        "sea.mackerel" => Some(SpriteRect { x: 4.0, y: 492.0, w: 136.0, h: 44.0 }),
        "sea.gt" => Some(SpriteRect { x: 144.0, y: 164.0, w: 136.0, h: 68.0 }),
        "sea.mahi" => Some(SpriteRect { x: 424.0, y: 306.0, w: 136.0, h: 60.0 }),
        "sea.barramundi" => Some(SpriteRect { x: 284.0, y: 164.0, w: 136.0, h: 67.0 }),
        "sea.sillago" => Some(SpriteRect { x: 144.0, y: 433.0, w: 136.0, h: 54.0 }),
        "sea.mullet" => Some(SpriteRect { x: 284.0, y: 371.0, w: 136.0, h: 57.0 }),
        "sea.scat" => Some(SpriteRect { x: 139.0, y: 4.0, w: 110.0, h: 78.0 }),
        "sea.red_bream" => Some(SpriteRect { x: 813.0, y: 4.0, w: 136.0, h: 75.0 }),
        "sea.mangrove_jack" => Some(SpriteRect { x: 704.0, y: 86.0, w: 136.0, h: 71.0 }),
        "sea.red_emperor" => Some(SpriteRect { x: 253.0, y: 4.0, w: 136.0, h: 77.0 }),
        "sea.orange_grouper" => Some(SpriteRect { x: 284.0, y: 238.0, w: 136.0, h: 63.0 }),
        "sea.tiger_grouper" => Some(SpriteRect { x: 4.0, y: 238.0, w: 136.0, h: 64.0 }),
        "sea.giant_grouper" => Some(SpriteRect { x: 704.0, y: 164.0, w: 136.0, h: 65.0 }),
        "sea.hk_grouper" => Some(SpriteRect { x: 564.0, y: 164.0, w: 136.0, h: 66.0 }),
        "sea.kelp_grouper" => Some(SpriteRect { x: 144.0, y: 238.0, w: 136.0, h: 64.0 }),
        "sea.scad" => Some(SpriteRect { x: 704.0, y: 371.0, w: 136.0, h: 55.0 }),
        "sea.bluefin_trevally" => Some(SpriteRect { x: 4.0, y: 164.0, w: 136.0, h: 70.0 }),
        "sea.amberjack" => Some(SpriteRect { x: 564.0, y: 238.0, w: 136.0, h: 62.0 }),
        "sea.hairtail" => Some(SpriteRect { x: 284.0, y: 492.0, w: 136.0, h: 40.0 }),
        "sea.yellowfin_tuna" => Some(SpriteRect { x: 844.0, y: 306.0, w: 136.0, h: 58.0 }),
        "sea.skipjack" => Some(SpriteRect { x: 144.0, y: 306.0, w: 136.0, h: 61.0 }),
        "wet.crucian" => Some(SpriteRect { x: 533.0, y: 4.0, w: 136.0, h: 76.0 }),
        "wet.carp" => Some(SpriteRect { x: 424.0, y: 164.0, w: 136.0, h: 67.0 }),
        "wet.grass_carp" => Some(SpriteRect { x: 564.0, y: 306.0, w: 136.0, h: 60.0 }),
        "wet.snakehead" => Some(SpriteRect { x: 844.0, y: 433.0, w: 136.0, h: 45.0 }),
        "wet.mandarin" => Some(SpriteRect { x: 844.0, y: 86.0, w: 136.0, h: 71.0 }),
        "wet.yellow_catfish" => Some(SpriteRect { x: 424.0, y: 371.0, w: 136.0, h: 56.0 }),
        "wet.catfish" => Some(SpriteRect { x: 704.0, y: 433.0, w: 136.0, h: 47.0 }),
        "wet.culter" => Some(SpriteRect { x: 844.0, y: 371.0, w: 136.0, h: 55.0 }),
        "wet.bass" => Some(SpriteRect { x: 704.0, y: 238.0, w: 136.0, h: 62.0 }),
        "wet.wuchang" => Some(SpriteRect { x: 4.0, y: 4.0, w: 131.0, h: 78.0 }),
        "wet.silver_carp" => Some(SpriteRect { x: 424.0, y: 86.0, w: 136.0, h: 72.0 }),
        "wet.bitterling" => Some(SpriteRect { x: 393.0, y: 4.0, w: 136.0, h: 77.0 }),
        "stream.hooksnout" => Some(SpriteRect { x: 4.0, y: 371.0, w: 136.0, h: 58.0 }),
        "stream.chub" => Some(SpriteRect { x: 424.0, y: 238.0, w: 136.0, h: 63.0 }),
        "stream.acrossocheilus" => Some(SpriteRect { x: 284.0, y: 306.0, w: 136.0, h: 61.0 }),
        "stream.rainbow" => Some(SpriteRect { x: 564.0, y: 371.0, w: 136.0, h: 56.0 }),
        "stream.lenok" => Some(SpriteRect { x: 284.0, y: 433.0, w: 136.0, h: 54.0 }),
        "stream.taimen" => Some(SpriteRect { x: 564.0, y: 433.0, w: 136.0, h: 50.0 }),
        "stream.masu" => Some(SpriteRect { x: 4.0, y: 433.0, w: 136.0, h: 55.0 }),
        "stream.char" => Some(SpriteRect { x: 144.0, y: 371.0, w: 136.0, h: 58.0 }),
        "stream.onychostoma" => Some(SpriteRect { x: 704.0, y: 306.0, w: 136.0, h: 59.0 }),
        "stream.spinibarbus" => Some(SpriteRect { x: 844.0, y: 164.0, w: 136.0, h: 65.0 }),
        _ => None,
    }
}

/// Computes the largest `(dw, dh)` for gear sprite `name` preserving its aspect ratio
/// such that its axis-aligned bounding box when rotated by `max_angle_rad` stays
/// strictly inside `(max_w, max_h)`.
pub fn fit_rotated_dims(name: &str, max_w: f32, max_h: f32, max_angle_rad: f32) -> Option<(f32, f32)> {
    let r = gear_rect(name)?;
    let (sa, ca) = max_angle_rad.abs().sin_cos();
    let rot_w = r.w * ca + r.h * sa;
    let rot_h = r.w * sa + r.h * ca;
    let scale = (max_w / rot_w.max(1.0)).min(max_h / rot_h.max(1.0)).max(0.01);
    Some(((r.w * scale).max(1.0), (r.h * scale).max(1.0)))
}

/// Draws a gear/lure/junk sprite centred inside `(x, y)` fitted strictly within
/// `(max_w, max_h)` accounting for rotation up to `max_angle_rad`.
#[allow(clippy::too_many_arguments)]
pub fn draw_gear_fitted(
    name: &str,
    x: f32,
    y: f32,
    max_w: f32,
    max_h: f32,
    angle_rad: f32,
    max_angle_rad: f32,
    flip_x: bool,
    tint: Color,
    silhouette: bool,
) -> bool {
    let Some(r) = gear_rect(name) else { return false };
    let Some((dw, dh)) = fit_rotated_dims(name, max_w, max_h, max_angle_rad.max(angle_rad.abs())) else {
        return false;
    };
    let Some(pair) = gear_textures() else { return false };
    let tex = if silhouette { pair.mask } else { pair.color };
    let src_w = if flip_x { -r.w } else { r.w };
    unsafe {
        ffi::DrawTexturePro(
            tex,
            Rectangle { x: r.x, y: r.y, width: src_w, height: r.h },
            Rectangle { x: x.round(), y: y.round(), width: dw, height: dh },
            Vector2 { x: dw / 2.0, y: dh / 2.0 },
            angle_rad.to_degrees(),
            tint,
        );
    }
    true
}

/// Draws a gear/lure/junk sprite centred at `(x, y)` fitted to `(max_w, max_h)` while
/// preserving its exact aspect ratio, rotated by `angle_rad`. When `silhouette` is true,
/// draws its solid silhouette mask in `tint`.
#[allow(clippy::too_many_arguments)]
pub fn draw_gear(
    name: &str,
    x: f32,
    y: f32,
    max_w: f32,
    max_h: f32,
    angle_rad: f32,
    flip_x: bool,
    tint: Color,
    silhouette: bool,
) -> bool {
    let Some(r) = gear_rect(name) else { return false };
    let Some(pair) = gear_textures() else { return false };
    let tex = if silhouette { pair.mask } else { pair.color };
    let scale = (max_w / r.w).min(max_h / r.h);
    let dw = (r.w * scale).max(1.0);
    let dh = (r.h * scale).max(1.0);
    let src_w = if flip_x { -r.w } else { r.w };
    unsafe {
        ffi::DrawTexturePro(
            tex,
            Rectangle { x: r.x, y: r.y, width: src_w, height: r.h },
            Rectangle { x: x.round(), y: y.round(), width: dw, height: dh },
            Vector2 { x: dw / 2.0, y: dh / 2.0 },
            angle_rad.to_degrees(),
            tint,
        );
    }
    true
}

/// Draws a species' realistic pixel-art fish sprite sliced into vertical strips along its
/// body so tail sway (`phase`) and body flop/bend (`flex`) animate organically.
#[allow(clippy::too_many_arguments)]
pub fn draw_fish(
    id: &str,
    x: f32,
    y: f32,
    w_art: f32,
    h_art: f32,
    scale: f32,
    angle_rad: f32,
    flip_x: bool,
    phase: f32,
    flex: f32,
    tint: Color,
    silhouette: bool,
) -> bool {
    let Some(r) = fish_rect(id) else { return false };
    let Some(pair) = fish_textures() else { return false };
    let tex = if silhouette { pair.mask } else { pair.color };

    let (sa, ca) = angle_rad.sin_cos();
    let deg = angle_rad.to_degrees();
    let sway = phase.sin() * 1.4;
    let strips: usize = if flex.abs() < 0.05 && sway.abs() < 0.05 { 1 } else { 10 };
    let dw_total = (w_art * scale).max(1.0);
    let dh_total = (h_art * scale).max(1.0);
    let src_step = r.w / strips as f32;
    let dst_step = dw_total / strips as f32;

    for i in 0..strips {
        // u = 0 at head (left in sprite), u = 1 at tail (right in sprite).
        let u = (i as f32 + 0.5) / strips as f32;
        let a_local = (u - 0.5) * w_art;
        let a = if flip_x { -a_local } else { a_local };
        // Tail sways smoothly starting behind mid-body; body flexes quadratically like Xf::p.
        let tail_k = ((u - 0.35) / 0.65).clamp(0.0, 1.0);
        let b = flex * (a_local / 30.0).powi(2) + sway * tail_k * tail_k;

        let cx = x + (a * ca - b * sa) * scale;
        let cy = y + (a * sa + b * ca) * scale;

        // Overlap adjacent strips by 0.6 px in dest space so rotation never opens a 1px seam.
        let sx = r.x + i as f32 * src_step;
        let sw = if flip_x { -src_step } else { src_step };
        let dw = if strips > 1 { dst_step + 0.7 } else { dst_step };

        unsafe {
            ffi::DrawTexturePro(
                tex,
                Rectangle { x: sx, y: r.y, width: sw, height: r.h },
                Rectangle { x: cx, y: cy, width: dw, height: dh_total },
                Vector2 { x: dw / 2.0, y: dh_total / 2.0 },
                deg,
                tint,
            );
        }
    }
    true
}
