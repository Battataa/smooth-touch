//! Where pictures come from. A key is an app id, a path, or one of these prefixes.
use smooth_platform::image::Pixels;
use smooth_platform::{apps, image, vault, wins};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};

/// Pixels of an app icon; depends on how fine the screens are.
pub static SIZE: AtomicI32 = AtomicI32::new(64);

/// Are they seen on a light ground? Some apps have another picture for it.
pub static LIGHT: AtomicBool = AtomicBool::new(false);

/// Do full squares get round corners?
pub static ROUND: AtomicBool = AtomicBool::new(false);

/// Pictures that came with notifications.
pub const FACE: &str = "face:";

/// Pictures to look at closely: only a few of them are kept.
pub const BIG: &str = "big:";

/// How fine the finest screen is, in percent. Covers are kept no larger than they are drawn.
pub static FINE: AtomicI32 = AtomicI32::new(100);
fn drawn(size: f32) -> u32 {
    // They grow a little under the pointer.
    (size * 1.1 * FINE.load(Relaxed) as f32 / 100.0).ceil() as u32
}

/// Covers of games, by the number Steam knows them by. Those that the panel opens with stay, the others go with it.
pub const COVER: &str = "cover:";
/// The wide ones.
pub const BANNER: &str = "banner:";
pub fn of_game(key: &str) -> bool {
    key.starts_with(COVER) || key.starts_with(BANNER)
}

/// Slow; runs on a worker thread. `window` is one of the app's, if it has any.
pub fn load(key: &str, window: Option<isize>) -> Option<Pixels> {
    // Windows cannot look into the pictures that were copied.
    let ours = |p, max| vault::ours(p).then(|| image::decode(&vault::read(p).ok()?, max).ok()).flatten();
    if let Some(p) = key.strip_prefix("preview:") {
        return ours(p, 256).or_else(|| apps::preview(p, 256));
    }
    if let Some(p) = key.strip_prefix(BIG) {
        let big = crate::jobs::BIG;
        return ours(p, big).or_else(|| image::load(p, big).ok()).or_else(|| apps::preview(p, 256));
    }
    if let Some(id) = key.strip_prefix(COVER) {
        return smooth_platform::steam::cover(id, drawn(crate::views::steam::TILE.1));
    }
    if let Some(id) = key.strip_prefix(BANNER) {
        return smooth_platform::steam::banner(id, drawn(crate::views::steam::TILE.0));
    }
    if let Some(p) = key.strip_prefix("wall:") {
        let img = if smooth_core::wallpaper_engine::is_project(p) { smooth_platform::wallpaper_engine::preview_of(p).unwrap_or_default() } else { p.to_string() };
        if img.is_empty() {
            return None;
        }
        return image::load(&img, 280).ok();
    }
    if let Some(p) = key.strip_prefix(FACE) {
        return image::load(p, 128).ok();
    }
    if key.starts_with("tray:") || key.is_empty() {
        return None;
    }
    let round = |p| if ROUND.load(Relaxed) { image::round_off(p) } else { p };
    let ext = std::path::Path::new(key).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // An icon chosen by the user.
    if key.contains(":\\") && ["png", "jpg", "jpeg", "ico", "webp", "bmp"].contains(&ext.as_str()) {
        return image::load(key, SIZE.load(Relaxed).max(96) as u32).ok().map(round);
    }
    let size = SIZE.load(Relaxed);
    let light = LIGHT.load(Relaxed);
    let rounded = ROUND.load(Relaxed);
    // Persistent PNG cache on disk so restarts skip slow Shell/MSIX icon extraction.
    let cache = cache_path(key, size, light, rounded);
    if let Some(p) = cache.as_ref().and_then(|c| load_cached(c, key)) {
        return Some(p);
    }
    // Without an icon in the program Windows would only give a blank one.
    let own = window.filter(|_| matches!(ext.as_str(), "exe" | "lnk") && !apps::has_icon(key)).and_then(wins::icon);
    let app = || apps::icon(key, size, light);
    let pix = own.or_else(app).or_else(|| apps::sender_icon(key)).or_else(|| window.and_then(wins::icon)).map(round)?;
    if let Some(path) = cache {
        save_cached(&path, &pix);
    }
    Some(pix)
}

fn cache_dir() -> std::path::PathBuf {
    smooth_platform::util::data_dir().join("cache").join("icons")
}

fn cache_hash(key: &str, size: i32, light: bool, rounded: bool) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut mix = |bytes: &[u8]| {
        for &b in bytes {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    mix(key.as_bytes());
    mix(&size.to_le_bytes());
    mix(&[light as u8, rounded as u8]);
    h
}

fn cache_path(key: &str, size: i32, light: bool, rounded: bool) -> Option<std::path::PathBuf> {
    if key.is_empty() {
        return None;
    }
    Some(cache_dir().join(format!("{:016x}.png", cache_hash(key, size, light, rounded))))
}

fn load_cached(cache: &std::path::Path, key: &str) -> Option<Pixels> {
    let meta = std::fs::metadata(cache).ok()?;
    let cached_at = meta.modified().ok()?;
    // Invalidate if the target executable/shortcut on disk was updated after caching.
    if key.contains(":\\") {
        if let Ok(src) = std::fs::metadata(key).and_then(|m| m.modified()) {
            if src > cached_at {
                return None;
            }
        }
    }
    let bytes = std::fs::read(cache).ok()?;
    image::decode(&bytes, 0).ok()
}

fn save_cached(cache: &std::path::Path, pix: &Pixels) {
    if let Ok(bytes) = image::png(pix) {
        let _ = smooth_core::store::write_atomic(cache, &bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_cache_hash_distinguishes_variants() {
        let a = cache_hash("app.exe", 64, false, false);
        let b = cache_hash("app.exe", 64, true, false);
        let c = cache_hash("app.exe", 96, false, false);
        let d = cache_hash("app.exe", 64, false, true);
        assert_ne!(a, b);
        assert_ne!(a, c);
        assert_ne!(a, d);
    }
}
