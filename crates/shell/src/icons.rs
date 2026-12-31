//! Where pictures come from. A key is an app id, a path, or one of these prefixes.
use smooth_platform::image::Pixels;
use smooth_platform::{apps, image, wins};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

/// Pixels of an app icon; depends on how fine the screens are.
pub static SIZE: AtomicI32 = AtomicI32::new(64);

/// Pictures that came with notifications.
pub const FACE: &str = "face:";

/// Pictures to look at closely: only a few of them are kept.
pub const BIG: &str = "big:";

/// Slow; runs on a worker thread. `window` is one of the app's, if it has any.
pub fn load(key: &str, window: Option<isize>) -> Option<Pixels> {
    if let Some(id) = key.strip_prefix("library-art:") {
        if !id.bytes().all(|v| v.is_ascii_digit()) {
            return None;
        }
        let root = smooth_platform::util::reg_text(windows::Win32::System::Registry::HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath")?;
        let root = std::path::Path::new(&root).join("appcache/librarycache").join(id);
        for dir in std::iter::once(root.clone()).chain(std::fs::read_dir(&root).ok()?.flatten().map(|e| e.path()).take(24)) {
            if let Ok(pic) = image::load(&dir.join("header.jpg").to_string_lossy(), 480) {
                return Some(pic);
            }
        }
        return None;
    }
    if key == "epic:Fortnite" {
        use windows::Win32::System::Registry::HKEY_CLASSES_ROOT;
        let command = smooth_platform::util::reg_text(HKEY_CLASSES_ROOT, r"com.epicgames.launcher\shell\open\command", "")?;
        let exe = command.trim_start_matches('"').split('"').next()?;
        let game = std::path::Path::new(exe).parent()?.join(r"Fortnite\FortniteGame\Binaries\Win64\FortniteClient-Win64-Shipping.exe");
        return apps::icon(game.to_str()?, SIZE.load(Relaxed)).or_else(|| apps::icon(exe, SIZE.load(Relaxed)));
    }
    if let Some(p) = crate::toolicons::image(key) {
        return Some(p);
    }
    if let Some(p) = key.strip_prefix("preview:") {
        return apps::preview(p, 256);
    }
    if let Some(p) = key.strip_prefix(BIG) {
        return image::load(p, crate::jobs::BIG).ok().or_else(|| apps::preview(p, 256));
    }
    if let Some(p) = key.strip_prefix("wall:") {
        return image::load(p, 280).ok();
    }
    if let Some(p) = key.strip_prefix(FACE) {
        return image::load(p, 128).ok();
    }
    if key.starts_with("tray:") || key.is_empty() {
        return None;
    }
    let ext = std::path::Path::new(key).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // An icon chosen by the user.
    if key.contains(":\\") && ["png", "jpg", "jpeg", "ico", "webp", "bmp"].contains(&ext.as_str()) {
        return image::load(key, 96).ok();
    }
    // Without an icon in the program Windows would only give a blank one.
    let own = window.filter(|_| ext == "exe" && !apps::has_icon(key)).and_then(wins::icon);
    own.or_else(|| apps::icon(key, SIZE.load(Relaxed))).or_else(|| apps::sender_icon(key))
}
