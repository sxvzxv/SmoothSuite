//! Shared settings and desktop-only performance readout.
use smooth_core::config::Suite;
use smooth_platform::{stats::Stats, wins};
use std::{
    collections::{HashMap, VecDeque},
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};
use windows::{
    core::w,
    Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*},
};

static LEVELS: Mutex<[f32; 5]> = Mutex::new([0.; 5]);
pub fn levels(v: [f32; 5]) {
    *LEVELS.lock().unwrap() = v;
}
pub fn wave() -> [f32; 5] {
    *LEVELS.lock().unwrap()
}
static OPTIONS: LazyLock<Mutex<std::sync::Arc<Suite>>> = LazyLock::new(Default::default);
pub(crate) static BOOKMARKS: Mutex<Vec<std::path::PathBuf>> = Mutex::new(Vec::new());
static EVENT: Mutex<VecDeque<(String, Instant)>> = Mutex::new(VecDeque::new());
#[derive(Default)]
struct ActivityChoice {
    manual: Option<(usize, Instant)>,
    label: Option<String>,
}
impl ActivityChoice {
    fn select(&mut self, now: Instant, step: i32, priority: bool, transfer: Option<String>, recording: Option<String>, events: bool) -> Option<String> {
        let mut q = EVENT.lock().unwrap();
        self.choose(now, step, priority, transfer, recording, events, &mut q)
    }
    fn choose(&mut self, now: Instant, step: i32, priority: bool, transfer: Option<String>, recording: Option<String>, events: bool, q: &mut VecDeque<(String, Instant)>) -> Option<String> {
        // Expire old notices even during a long transfer.
        q.retain(|(_, end)| now.saturating_duration_since(*end) < Duration::from_secs(20));
        let mut selected = self.manual.filter(|(_, until)| *until > now).map(|(i, _)| i);
        if selected.is_some_and(|id| id >= 2) {
            selected = q.iter().position(|(s, _)| Some(s) == self.label.as_ref()).map(|i| i + 2);
        }
        let mut slots = [0usize; 10];
        let mut n = 0;
        for id in if priority { [0, 1, 2] } else { [2, 0, 1] } {
            match id {
                0 if transfer.is_some() => {
                    slots[n] = 0;
                    n += 1;
                }
                1 if recording.is_some() => {
                    slots[n] = 1;
                    n += 1;
                }
                2 if events => {
                    for i in 0..q.len().min(8) {
                        slots[n] = i + 2;
                        n += 1;
                    }
                }
                _ => {}
            }
        }
        if n == 0 {
            self.manual = None;
            return None;
        }
        if step != 0 {
            let at = slots[..n].iter().position(|s| Some(*s) == selected).unwrap_or(0);
            let id = slots[(at as i32 + step).rem_euclid(n as i32) as usize];
            self.label = id.checked_sub(2).and_then(|i| q.get(i)).map(|e| e.0.clone());
            self.manual = Some((id, now + Duration::from_secs(5)));
            selected = Some(id);
        }
        let id = selected.filter(|s| slots[..n].contains(s)).unwrap_or(slots[0]);
        if id < 2 {
            return if id == 0 { transfer } else { recording };
        }
        if selected == Some(id) {
            return q.get(id - 2).map(|e| e.0.clone());
        }
        if q.front().is_some_and(|e| e.1 <= now) {
            q.pop_front();
            if let Some(next) = q.front_mut() {
                next.1 = now + Duration::from_secs(3)
            }
        }
        q.front().map(|e| e.0.clone()).or(transfer).or(recording)
    }
}
#[test]
fn manual_activity_overrides_priority_temporarily() {
    let t = Instant::now();
    let mut q = VecDeque::from([("Song".into(), t + Duration::from_secs(3))]);
    let mut choice = ActivityChoice::default();
    let mut show = |s, step| choice.choose(t + Duration::from_secs(s), step, true, Some("Copy".into()), Some("Rec".into()), true, &mut q).unwrap();
    assert_eq!(show(0, 0), "Copy");
    assert_eq!(show(1, 1), "Rec");
    assert_eq!(show(2, 1), "Song");
    assert_eq!(show(5, 0), "Song");
    assert_eq!(show(8, 0), "Copy");
}
pub fn notice(text: String) {
    if snapshot().events {
        let mut q = EVENT.lock().unwrap();
        let s: String = text.chars().take(33).collect();
        let now = Instant::now();
        q.retain(|(old, t)| old != &s && now.saturating_duration_since(*t) < Duration::from_secs(20) && !(old.starts_with("Volume") && s.starts_with("Volume")));
        q.push_front((s, now + Duration::from_secs(3)));
        q.truncate(8);
    }
}
pub(crate) static STATS: Mutex<[f32; 4]> = Mutex::new([0.; 4]);
pub fn snapshot() -> std::sync::Arc<Suite> {
    OPTIONS.lock().unwrap().clone()
}
pub fn options() -> Suite {
    (*snapshot()).clone()
}
pub fn configure(c: &Suite) {
    let old = snapshot();
    if old.dock_apps != c.dock_apps || old.island != c.island || old.dock_mode != c.dock_mode {
        crate::dock::refresh(c);
    }
    if !c.events {
        EVENT.lock().unwrap().clear();
    }
    *OPTIONS.lock().unwrap() = std::sync::Arc::new(c.clone());
}
pub fn sample(s: &Stats) {
    crate::health::sample(s.suite_memory);
    *STATS.lock().unwrap() = [100. * s.cpu, 100. * s.mem_used as f32 / s.mem_total.max(1) as f32, s.down as f32, s.up as f32];
}
pub fn start(c: &Suite, link: crate::jobs::Link) {
    configure(c);
    crate::live::start();
    crate::canvas::start(link.clone());
    smooth_platform::util::thread("Desktop performance", move || crate::health::recover("Dynamic Island", || unsafe { display(false, Some(link.clone())) }));
}
pub fn preview() {
    *crate::pillar::DATA.lock().unwrap() = std::sync::Arc::new(crate::pillar::Data { focus: 25, volume: 0.6, ..Default::default() });
    unsafe { display(true, None) }
}

// PDH emits a row for each process using each physical engine.
#[repr(C)]
struct Item {
    name: *const u16,
    status: u32,
    value: f64,
}
#[link(name = "pdh")]
extern "system" {
    fn PdhOpenQueryW(source: *const u16, user: usize, q: *mut isize) -> u32;
    fn PdhAddEnglishCounterW(q: isize, name: *const u16, user: usize, c: *mut isize) -> u32;
    fn PdhCollectQueryData(q: isize) -> u32;
    fn PdhGetFormattedCounterArrayW(c: isize, format: u32, bytes: *mut u32, n: *mut u32, items: *mut Item) -> u32;
    fn PdhCloseQuery(q: isize) -> u32;
}
struct Gpu(isize, isize, isize);
impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.0);
        }
    }
}
impl Gpu {
    unsafe fn open() -> Option<Self> {
        let mut q = 0;
        if PdhOpenQueryW(std::ptr::null(), 0, &mut q) != 0 {
            return None;
        }
        let mut g = Self(q, 0, 0);
        if PdhAddEnglishCounterW(q, w!(r"\GPU Engine(*)\Utilization Percentage").as_ptr(), 0, &mut g.1) != 0 {
            return None;
        }
        PdhAddEnglishCounterW(q, w!(r"\GPU Adapter Memory(*)\Dedicated Usage").as_ptr(), 0, &mut g.2);
        PdhCollectQueryData(q);
        Some(g)
    }
    unsafe fn read(&self) -> Option<f32> {
        if PdhCollectQueryData(self.0) != 0 {
            return None;
        }
        Self::counter(self.1, false)
    }
    unsafe fn counter(counter: isize, memory: bool) -> Option<f32> {
        if counter == 0 {
            return None;
        }
        let (mut bytes, mut n) = (0, 0);
        PdhGetFormattedCounterArrayW(counter, 512, &mut bytes, &mut n, std::ptr::null_mut());
        if bytes == 0 || bytes > 16_777_216 {
            return None;
        }
        let mut buf = vec![0u64; (bytes as usize).div_ceil(8)];
        let p = buf.as_mut_ptr().cast::<Item>();
        if PdhGetFormattedCounterArrayW(counter, 512, &mut bytes, &mut n, p) != 0 || n as usize * size_of::<Item>() > buf.len() * 8 {
            return None;
        }
        let mut engines = HashMap::new();
        for i in std::slice::from_raw_parts(p, n as usize) {
            if i.status > 1 || i.name.is_null() || !i.value.is_finite() {
                continue;
            }
            if memory {
                *engines.entry(String::new()).or_insert(0f32) += i.value as f32;
                continue;
            }
            let name = windows::core::PCWSTR(i.name).to_string().ok()?;
            if let Some((_, engine)) = name.split_once("_luid_") {
                *engines.entry(engine.to_owned()).or_insert(0.0f32) += i.value as f32;
            }
        }
        engines.into_values().reduce(f32::max).map(|v| if memory { v / 1073741824. } else { v.clamp(0., 100.) })
    }
}

struct CachedFont(HFONT);
impl Drop for CachedFont {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.0.into());
        }
    }
}
// Each UI thread owns its selected GDI objects. Only cache the small set
// of logical sizes used for toolbar labels, glyphs and the Island.
pub fn ui_font(size: i32, icon: bool) -> HFONT {
    weighted_font(size, icon, if icon { 400 } else { 600 })
}
pub fn weighted_font(size: i32, icon: bool, weight: i32) -> HFONT {
    thread_local! {static FONTS:std::cell::RefCell<std::collections::HashMap<(i32,bool,i32),CachedFont>>=Default::default();}
    let size = size.clamp(7, 96);
    FONTS.with_borrow_mut(|fonts| {
        fonts
            .entry((size, icon, weight))
            .or_insert_with(|| {
                CachedFont(unsafe {
                    CreateFontW(
                        -size,
                        0,
                        0,
                        0,
                        weight,
                        0,
                        0,
                        0,
                        DEFAULT_CHARSET,
                        OUT_DEFAULT_PRECIS,
                        CLIP_DEFAULT_PRECIS,
                        ANTIALIASED_QUALITY,
                        0,
                        if icon { w!("Segoe Fluent Icons") } else { w!("Segoe UI") },
                    )
                })
            })
            .0
    })
}
// Explorer may raise the desktop above a non-activating layered window on
// Win+D, desktop clicks or a virtual desktop switch. Repair only stale layers.
pub(crate) unsafe fn ensure_desktop_layer(hwnd: HWND) {
    let Ok(root) = FindWindowW(w!("Progman"), None) else { return };
    let iconic = IsIconic(hwnd).as_bool();
    let visible = IsWindowVisible(hwnd).as_bool();
    if visible && !iconic {
        // All our desktop windows are normally just a few places above Progman.
        // Bound the walk in case the z order changes while being inspected.
        let mut current = hwnd;
        for _ in 0..512 {
            let Ok(next) = GetWindow(current, GW_HWNDNEXT) else { break };
            if next == root {
                return;
            }
            current = next;
        }
    }
    if iconic {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    let prev = GetWindow(root, GW_HWNDPREV).unwrap_or(HWND_TOP);
    let mut flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER;
    if prev == hwnd {
        flags |= SWP_NOZORDER;
    }
    let _ = SetWindowPos(hwnd, Some(prev), 0, 0, 0, 0, flags);
}
// Keep the island above the Canvas group, without promoting it to the
// always-on-top band. Explorer may reorder the group independently.
unsafe fn raise_over_canvas(island: HWND) {
    let Ok(card) = FindWindowExW(None, None, w!("SmoothSuiteCanvas"), w!("Smooth Canvas")) else { return };
    if wins::pid(card) != std::process::id() || !IsWindowVisible(card).as_bool() {
        return;
    }
    let Ok(desktop) = FindWindowW(w!("Progman"), None) else { return };
    let mut cursor = card;
    for _ in 0..512 {
        let Ok(next) = GetWindow(cursor, GW_HWNDNEXT) else { return };
        if next == desktop {
            return;
        }
        if next == island {
            let above = GetWindow(card, GW_HWNDPREV).ok().filter(|h| *h != island && GetWindowLongW(*h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 == 0).unwrap_or(HWND_TOP);
            let _ = SetWindowPos(island, Some(above), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER);
            return;
        }
        cursor = next;
    }
}
pub(crate) fn motion_rate(c: &Suite) -> f32 {
    c.tempo.clamp(50, 200) as f32 / 100.
}
pub(crate) fn ease(c: &Suite, dt: f32, rate: f32) -> f32 {
    if c.reduced || c.island_curve == 0 {
        1.
    } else {
        let profile = if c.island_curve == 2 { 0.67 } else { 1. };
        1. - (-dt * rate * motion_rate(c) * profile).exp()
    }
}
pub fn always_desktop() -> bool {
    OPTIONS.lock().unwrap().always_desktop
}
pub unsafe fn label(dc: HDC, x: i32, y: i32, text: &str, color: u32, size: i32) {
    let font = ui_font(size, false);
    let old = SelectObject(dc, font.into());
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, COLORREF(color));
    let _ = TextOutW(dc, x, y, &text.encode_utf16().collect::<Vec<_>>());
    SelectObject(dc, old);
}
pub unsafe fn fill(dc: HDC, x: i32, y: i32, w: i32, h: i32, color: u32) {
    let old = SetDCBrushColor(dc, COLORREF(color));
    FillRect(dc, &RECT { left: x, top: y, right: x + w, bottom: y + h }, HBRUSH(GetStockObject(DC_BRUSH).0));
    SetDCBrushColor(dc, old);
}
pub(crate) unsafe fn draw_label(dc: HDC, s: &str, r: &mut RECT, flags: DRAW_TEXT_FORMAT) {
    if s.is_empty() {
        return;
    }
    let mut local = [0u16; 128];
    if s.len() <= local.len() {
        let mut n = 0;
        for code in s.encode_utf16() {
            local[n] = code;
            n += 1;
        }
        DrawTextW(dc, &mut local[..n], r, flags);
    } else {
        DrawTextW(dc, &mut s.encode_utf16().collect::<Vec<_>>(), r, flags);
    }
}
pub unsafe fn window_class() -> windows::core::PCWSTR {
    let class = w!("SmoothSuiteCanvas");
    unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if m == WM_MOUSEACTIVATE && GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE.0 != 0 {
            return LRESULT(MA_NOACTIVATE as isize);
        }
        if m == WM_GETMINMAXINFO && GetWindowLongW(h, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0 && l.0 != 0 {
            let info = &mut *(l.0 as *mut MINMAXINFO);
            info.ptMinTrackSize = POINT { x: 806, y: 510 };
            return LRESULT(0);
        }
        if m == WM_CLOSE {
            let _ = PostMessageW(Some(h), WM_APP + 1, WPARAM(0), LPARAM(0));
            return LRESULT(0);
        }
        DefWindowProcW(h, m, w, l)
    }
    let wc = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
    RegisterClassW(&wc);
    class
}
// Reuse coverage masks while the shell expands from an 18 to a 28 px radius.
static CORNERS: LazyLock<Vec<Vec<Vec<u8>>>> = LazyLock::new(|| {
    (18..=28usize)
        .map(|radius| {
            (0..radius)
                .map(|y| {
                    (0..radius)
                        .map(|x| {
                            let mut inside = 0;
                            for j in 0..8 {
                                for i in 0..8 {
                                    let dx = (radius - x) * 16 - 2 * i - 1;
                                    let dy = (radius - y) * 16 - 2 * j - 1;
                                    inside += usize::from(dx * dx + dy * dy <= (radius * 16).pow(2));
                                }
                            }
                            ((inside * 255 + 32) / 64) as u8
                        })
                        .collect()
                })
                .collect()
        })
        .collect()
});

pub(crate) fn round_island(pixels: &mut [[u8; 4]], w: usize, h: usize, stride: usize) {
    // GDI writes BGR. The layered window needs premultiplied BGRA.
    for row in pixels.chunks_exact_mut(stride).take(h) {
        for px in &mut row[..w] {
            px[3] = 255;
        }
    }
    mask_corners(pixels, w, h, stride);
}

// The island owns this alpha pass. No desktop capture or shell-wide blur.
#[cfg(test)]
pub(crate) fn glass_island(pixels: &mut [[u8; 4]], w: usize, h: usize, stride: usize, style: u8, opacity: u8) {
    glass_surface(pixels, w, h, stride, style, opacity, true, 1, (0, 0), (-1, -1))
}
pub(crate) fn glass_surface(pixels: &mut [[u8; 4]], w: usize, h: usize, stride: usize, style: u8, opacity: u8, outline: bool, depth: u8, origin: (i32, i32), pointer: (i32, i32)) {
    let field = if depth > 0 { crate::stars::light() } else { None };
    let strength = depth.min(2) as f32 * 0.5;
    let hot = (0..w as i32).contains(&pointer.0) && (0..h as i32).contains(&pointer.1);
    let sun = if hot { pointer.0 as f32 / w as f32 } else { 0.32 };
    let radius = (h.min(w) / 2).clamp(18, 28);
    for (y, row) in pixels.chunks_exact_mut(stride).take(h).enumerate() {
        let top = (h - 1 - y) as f32 / (h - 1) as f32;
        let sheen = (top.powi(4) * 25. + top * 5.) as u32;
        let dy = y.min(h - 1 - y);
        for (x, px) in row[..w].iter_mut().enumerate() {
            let dx = x.min(w - 1 - x);
            let rim = if !outline {
                0.
            } else if dx < radius && dy < radius {
                let a = (radius - dx) as f32 - 0.5;
                let b = (radius - dy) as f32 - 0.5;
                ((a * a + b * b).sqrt() - radius as f32 + 1.5).clamp(0., 1.)
            } else if dx.min(dy) == 0 {
                1.
            } else {
                0.
            };
            // Fade the surface, preserving bright glyphs and indicators.
            let peak = u32::from(px[0].max(px[1]).max(px[2]));
            let tint = 100u32.saturating_sub(peak);
            let alpha = 255 - (255 - opacity.clamp(35, 95) as u32 * 255 / 100) * tint.min(78) / 78;
            let edge = (1. - dx.min(dy) as f32 / 14.).max(0.).powi(2) * strength;
            let sx = if x < w / 2 { 1. } else { -1. };
            let sy = if y < h / 2 { 1. } else { -1. };
            let bend = edge * 11.;
            let u = (x as f32 + bend * sx) / w as f32;
            let reflection = if edge > 0. { field.as_ref().map_or(0., |m| m.sample(origin.0 + x as i32 + (sx * bend) as i32, origin.1 + y as i32 + (sy * bend) as i32) as f32) } else { 0. };
            let glint = (1. - (sun - u).abs() * 3.).max(0.).powi(2);
            let lens = (edge * (7. + glint * 24. + reflection * 0.7) + glint * strength * 8. * top) * tint as f32 / 100.;
            let shine = (1. - (u + top * 0.24 - 0.41).abs() * 3.).max(0.).powi(2);
            let shine2 = (1. - (u + top * 0.15 - 0.92).abs() * 4.).max(0.).powi(2);
            let light = (rim * (8. + top * 6. + shine * 9.) + lens) as u32 + sheen * tint / 80;
            let color = match style {
                1 => [12. + shine * 17., 7. + shine * 14., 4. + shine * 12.],
                2 => [17. + shine * 34. + shine2 * 28., 6. + shine * 28., 7. + shine2 * 35.],
                _ => [0.; 3],
            };
            for (c, add) in px[..3].iter_mut().zip(color) {
                *c = (((u32::from(*c) + light + (add * tint as f32 / 80.) as u32).min(255) * alpha + 127) / 255) as u8;
            }
            px[3] = alpha as u8;
        }
    }
    mask_corners(pixels, w, h, stride);
}

#[test]
fn motion_and_glass_modes() {
    let mut cfg = Suite::default();
    cfg.island_curve = 1;
    cfg.reduced = false;
    let gentle = ease(&cfg, 0.016, 22.);
    cfg.tempo = 200;
    assert!(ease(&cfg, 0.016, 22.) > gentle);
    cfg.reduced = true;
    assert_eq!(ease(&cfg, 0.016, 22.), 1.);
    let mut flat = vec![[23, 20, 18, 0]; 96 * 128];
    let mut deep = flat.clone();
    glass_surface(&mut flat, 46, 128, 96, 1, 60, false, 0, (0, 0), (-1, -1));
    glass_surface(&mut deep, 46, 128, 96, 1, 60, false, 2, (0, 0), (20, 50));
    assert_ne!(flat, deep);
    assert_eq!(deep[0], [0; 4]);
    assert!(deep.chunks_exact(96).all(|r| r[..46].iter().all(|p| p[..3].iter().all(|v| *v <= p[3]))));
}
#[test]
fn glass_preserves_ink_and_stride() {
    for (w, h) in [(120, 36), (328, 42), (380, 380)] {
        let stride = 760;
        let mut buf = vec![[22, 20, 20, 0]; stride * h];
        let mid = h / 2 * stride + w / 2;
        buf[mid] = [255, 255, 255, 0];
        glass_island(&mut buf, w, h, stride, 1, 70);
        assert_eq!(buf[0], [0; 4]);
        assert_eq!(buf[mid], [255; 4]);
        assert!(buf[mid - 1][3] < 255);
        assert_eq!(buf[w], [22, 20, 20, 0]);
        assert!(buf.chunks_exact(stride).all(|row| row[..w].iter().all(|p| p[..3].iter().all(|v| *v <= p[3]))));
    }
}

fn mask_corners(pixels: &mut [[u8; 4]], w: usize, h: usize, stride: usize) {
    let radius = (h.min(w) / 2).clamp(18, 28);
    for (y, row) in CORNERS[radius - 18].iter().enumerate() {
        for (x, &alpha) in row.iter().enumerate() {
            if alpha == 255 {
                continue;
            }
            for iy in [y, h - 1 - y] {
                for ix in [x, w - 1 - x] {
                    let px = &mut pixels[iy * stride + ix];
                    for c in px.iter_mut() {
                        *c = ((u16::from(*c) * u16::from(alpha) + 127) / 255) as u8;
                    }
                }
            }
        }
    }
}

#[test]
fn island_corners_are_symmetric_and_premultiplied() {
    for h in [36, 40, 42, 154, 184, 340, 380] {
        let w = 306;
        let mut p = vec![[255, 127, 64, 0]; w * h];
        round_island(&mut p, w, h, w);
        assert_eq!(p[0], [0; 4]);
        assert_eq!(p[w / 2], [255, 127, 64, 255]);
        assert!(p.iter().any(|v| v[3] > 0 && v[3] < 255));
        for (i, v) in p.iter().enumerate() {
            assert_eq!(*v, p[i / w * w + w - 1 - i % w]);
            assert_eq!(*v, p[p.len() - 1 - i]);
            assert_eq!(v[0], v[3]);
        }
    }
}

// Keep one backing surface while a size is stable. Release it when the island hides.
pub(crate) struct IslandBuffer {
    dimensions: (i32, i32),
    pub(crate) dc: HDC,
    old: HGDIOBJ,
    bitmap: HBITMAP,
    bits: *mut std::ffi::c_void,
}
impl IslandBuffer {
    pub(crate) unsafe fn new(width: i32, height: i32) -> Option<Self> {
        if width <= 0 || height <= 0 {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() || bits.is_null() {
            let _ = DeleteObject(bitmap.into());
            if !dc.is_invalid() {
                let _ = DeleteDC(dc);
            }
            return None;
        }
        Some(Self { dimensions: (width, height), dc, old: SelectObject(dc, bitmap.into()), bitmap, bits })
    }
}
impl IslandBuffer {
    unsafe fn paint(&mut self, frame: &crate::pillar::Frame<'_>, w: i32, h: i32, open: bool, hits: &mut crate::pillar::Hits) {
        self.paint_with_dock(frame, w, h, open, hits, None);
    }
    unsafe fn paint_with_dock(&mut self, frame: &crate::pillar::Frame<'_>, w: i32, h: i32, open: bool, hits: &mut crate::pillar::Hits, dock: Option<(&crate::dock::Dock, i32)>) {
        assert!(w >= 36 && h >= 36 && 2 * w <= self.dimensions.0 && 2 * h <= self.dimensions.1);
        let dc = self.dc;
        let saved = SaveDC(dc);
        SetMapMode(dc, MM_ANISOTROPIC);
        let _ = SetWindowExtEx(dc, 1, 1, None);
        let _ = SetViewportExtEx(dc, 2, 2, None);
        let bar_h = dock.map_or(h, |(_, top)| top.min(h));
        if bar_h < h {
            fill(dc, 0, bar_h, w, h - bar_h, 0x161414);
        }
        frame.draw(dc, w, bar_h, open, hits);
        let _ = RestoreDC(dc, saved);
        let _ = GdiFlush();
        let stride = self.dimensions.0 as usize;
        let pixels = self.resolve(w, h);
        let (w, h) = (w as usize, h as usize);
        if frame.cfg.island_glass {
            let screen = GetSystemMetrics(SM_CXSCREEN);
            let left = match frame.cfg.position {
                0 => 14,
                2 => screen - w as i32 - 14,
                _ => (screen - w as i32) / 2,
            };
            glass_surface(
                pixels,
                w,
                h,
                stride,
                frame.cfg.glass_style,
                frame.cfg.glass_opacity,
                true,
                frame.cfg.liquid,
                (left, frame.cfg.offset.min(180) as i32),
                if frame.cfg.reduced { (-1, -1) } else { frame.mouse },
            )
        } else {
            round_island(pixels, w, h, stride)
        }
        if let Some((d, top)) = dock {
            d.draw(frame.cfg, pixels, stride, w as i32, h as i32, top, hits);
        }
    }
    pub(crate) unsafe fn raw(&mut self) -> &mut [[u8; 4]] {
        std::slice::from_raw_parts_mut(self.bits.cast(), self.dimensions.0 as usize * self.dimensions.1 as usize)
    }
    pub(crate) fn stride(&self) -> usize {
        self.dimensions.0 as usize
    }
    pub(crate) fn fits_canvas(&self, w: i32, h: i32) -> bool {
        self.dimensions.0 >= w * 2 && self.dimensions.1 >= h * 2
    }
    pub(crate) unsafe fn resolve(&mut self, w: i32, h: i32) -> &mut [[u8; 4]] {
        assert!(w > 0 && h > 0 && w <= self.dimensions.0 / 2 && h <= self.dimensions.1 / 2);
        let stride = self.dimensions.0 as usize;
        let (w, h) = (w as usize, h as usize);
        let pixels = std::slice::from_raw_parts_mut(self.bits.cast::<[u8; 4]>(), stride * h * 2);
        for y in 0..h {
            for x in 0..w {
                let i = 2 * (y * stride + x);
                let out = y * stride + x;
                for k in 0..3 {
                    pixels[out][k] = ((pixels[i][k] as u16 + pixels[i + 1][k] as u16 + pixels[i + stride][k] as u16 + pixels[i + stride + 1][k] as u16 + 2) / 4) as u8;
                }
            }
        }
        pixels
    }
}

#[test]
fn dock_visibility_and_sizing() {
    let mut c = Suite { dock_mode: 2, ..Suite::default() };
    let base = (328, 42);
    for i in 1..=8 {
        c.dock_apps.push(i.to_string());
        for size in [26, 32, 38] {
            c.dock_size = size;
            assert_eq!(crate::dock::geometry(&c, false, false, base), base);
            assert_eq!(crate::dock::geometry(&c, true, true, base), base);
            let (w, h) = crate::dock::geometry(&c, false, true, base);
            assert!(w <= 380 && h > 42 && h <= 106);
        }
    }
}
#[test]
#[ignore = "Uses the local Start menu icon catalog"]
fn island_dock_preview() {
    use crate::pillar::*;
    let mut cfg = Suite { stats_idle: true, island_glass: true, bar_metrics: 7, glass_style: 2, ..Default::default() };
    cfg.dock_apps = std::env::var("SMOOTH_DOCK_IDS").unwrap().split('|').map(str::to_string).collect();
    let mut buf = unsafe { IslandBuffer::new(760, 472) }.unwrap();
    let data = Data::default();
    let history = VecDeque::from([[12., 34., 51.]]);
    for n in [5, 8] {
        if n == 8 {
            cfg.dock_apps.extend(["smooth:files", "smooth:tasks", "smooth:settings"].map(String::from));
        }
        crate::dock::refresh(&cfg);
        for _ in 0..100 {
            if crate::dock::ready(n) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(crate::dock::ready(n), "Icon load failed");
        let mut dock = crate::dock::Dock::default();
        let (w, h) = crate::dock::geometry(&cfg, false, true, (328, 42));
        for x in [-1, w / 2, w - 25] {
            for _ in 0..35 {
                dock.step(&cfg, w, h, 42, (x, 68), 0.016);
            }
            let frame = Frame { data: &data, history: &history, vram: None, traffic: [0.; 2], cfg: &cfg, event: None, tab: 3, mouse: (x, 68) };
            let mut hits = vec![];
            unsafe { buf.paint_with_dock(&frame, w, h, false, &mut hits, Some((&dock, 42))) }
            assert_eq!(hits.iter().filter(|(_, a)| matches!(a, Action::DockApp(_))).count(), n);
            assert_eq!(hits.iter().filter(|(_, a)| matches!(a, Action::DockRecord(false))).count(), 1);
            for ([x, y, bw, bh], action) in &hits {
                assert!(*x >= 0 && *y >= 0 && x + bw <= w && y + bh <= h);
                assert_eq!(hit(&hits, x + bw / 2, y + bh / 2).as_ref(), Some(action));
            }
            let raw = unsafe { std::slice::from_raw_parts(buf.bits.cast::<u8>(), 760 * 4 * h as usize) };
            let bytes = raw.chunks_exact(760 * 4).flat_map(|row| row[..w as usize * 4].iter().copied()).collect::<Vec<u8>>();
            assert!(bytes.chunks_exact(4).all(|p| p[..3].iter().all(|v| *v <= p[3])));
            let dir = std::env::var("SMOOTH_TEST_IMAGES").unwrap();
            std::fs::write(std::path::Path::new(&dir).join(format!("dock-{n}-{x}.bgra")), bytes).unwrap();
        }
    }
}
#[test]
fn island_tabs_and_actions_fit() {
    use crate::pillar::*;
    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
    let data = Data { focus: 25, volume: 0.68, ..Default::default() };
    let history = VecDeque::from([[15., 42., 54.]; 12]);
    let cfg = Suite::default();
    let mut hits = Vec::new();
    let mut buf = unsafe { IslandBuffer::new(760, 760) }.unwrap();
    let (w, h) = target(true, false, &data, &cfg, false);
    for mask in [7, 127, 4223, 8191] {
        let data = Data {
            focus: 25,
            volume: 0.68,
            track: Some(smooth_platform::media::Track {
                app: "Spotify".into(),
                title: "Midnight Sky".into(),
                artist: "Smooth Demo".into(),
                cover: None,
                playing: true,
                position: 12.,
                duration: 120.,
                at: Instant::now(),
                can_next: true,
                can_prev: true,
                can_seek: true,
                sources: 1,
            }),
            ..Default::default()
        };
        let cfg = Suite { bar_metrics: mask, stats_idle: true, island_glass: true, ..cfg.clone() };
        let (w, h) = target(false, false, &data, &cfg, false);
        let mut hits = vec![];
        let frame = Frame { data: &data, history: &history, vram: Some(2.5), traffic: [5e6, 2e6], cfg: &cfg, event: None, tab: 3, mouse: (-1, -1) };
        unsafe { buf.paint(&frame, w, h, false, &mut hits) }
        if mask & 4096 != 0 {
            assert_eq!(hit(&hits, 110, h - 19), Some(Action::Tab(1)));
        }
        for ([x, y, bw, bh], action) in &hits {
            assert!(x + bw <= w && y + bh <= h);
            assert_eq!(hit(&hits, x + bw / 2, y + bh / 2).as_ref(), Some(action));
        }
        if let Some(dir) = std::env::var_os("SMOOTH_TEST_IMAGES") {
            let raw = unsafe { std::slice::from_raw_parts(buf.bits.cast::<u8>(), 760 * 4 * h as usize) };
            let bytes = raw.chunks_exact(760 * 4).flat_map(|row| row[..w as usize * 4].iter().copied()).collect::<Vec<u8>>();
            std::fs::write(std::path::Path::new(&dir).join(format!("bar-{mask}.bgra")), bytes).unwrap();
        }
    }
    for tab in 0..12 {
        let mut cfg = Suite { island_glass: tab % 2 == 1, ..cfg.clone() };
        if tab == 11 {
            cfg.hidden_tabs = 1;
        }
        if tab == 10 {
            cfg.shortcuts[0] = "Explorer | files".into();
        }
        let frame = Frame { data: &data, history: &history, vram: Some(2.5), traffic: [5e6, 2e6], cfg: &cfg, event: None, tab, mouse: (-1, -1) };
        unsafe { buf.paint(&frame, w, h, true, &mut hits) };
        for ([x, y, bw, bh], action) in &hits {
            assert!(*x >= 0 && *y >= 0 && x + bw <= w && y + bh <= h);
            assert_eq!(hit(&hits, x + bw / 2, y + bh / 2).as_ref(), Some(action));
        }
        if tab == 11 {
            assert!(!hits.iter().any(|(_, a)| *a == Action::Tab(0)));
        } else {
            assert_eq!(hit(&hits, 55, 100), Some(Action::Tab(5)));
        }
        if tab == 10 {
            assert_eq!(hit(&hits, 60, 150), Some(Action::Shortcut("files".into())));
        }
        assert_eq!(hit(&hits, 260, 352), Some(Action::Settings));
        if let Some(dir) = std::env::var_os("SMOOTH_TEST_IMAGES") {
            unsafe {
                let raw = std::slice::from_raw_parts(buf.bits.cast::<u8>(), 760 * 4 * h as usize);
                let bytes = raw.chunks_exact(760 * 4).flat_map(|row| row[..w as usize * 4].iter().copied()).collect::<Vec<u8>>();
                std::fs::write(std::path::Path::new(&dir).join(format!("island-{tab}.bgra")), &bytes).unwrap();
                let p = smooth_platform::image::Pixels { w: w as _, h: h as _, bgra: bytes };
                smooth_platform::image::save_png(&std::path::Path::new(&dir).join(format!("island-{tab}.png")), &p).unwrap();
            }
        }
    }
}
impl Drop for IslandBuffer {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

unsafe fn display(preview: bool, link: Option<crate::jobs::Link>) {
    let Ok(hwnd) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED, window_class(), w!("Smooth Suite performance"), WS_POPUP, 0, 0, 1, 1, None, None, None, None) else {
        return;
    };
    use crate::pillar::{self, Action};
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    struct Owned(HWND);
    impl Drop for Owned {
        fn drop(&mut self) {
            unsafe {
                let _ = DestroyWindow(self.0);
            }
        }
    }
    let _window = Owned(hwnd);
    let begin = Instant::now();
    let mut check_transfer = begin;
    let mut transfer_text = None;
    let mut buffer: Option<IslandBuffer> = None;
    let mut display = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    let hz = if EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut display).as_bool() && display.dmDisplayFrequency > 1 { display.dmDisplayFrequency.min(240) } else { 60 };
    let mut dock_top = None;
    let mut previous: Option<(i32, i32, i32, i32)> = None;
    let mut next = begin;
    let mut history = VecDeque::new();
    let mut gpu = None;
    let mut memory = None;
    let mut sampler = smooth_platform::stats::Sampler::default();
    let mut open = false;
    let mut dock_hover = false;
    let mut drag = None;
    let mut choice = ActivityChoice::default();
    let mut dock = crate::dock::Dock::default();
    let mut tab = 3;
    let mut tab_drag = None;
    let mut tab_delta = 0;
    let mut transition: Option<(Instant, Vec<[u8; 4]>)> = None;
    let mut hits = vec![];
    let mut last_mouse = (-1, -1);
    let mut last_hover = None;
    let mut last_event: Option<String> = None;
    let mut next_draw = begin;
    let mut layer_check = begin;
    let mut size = (120.0f32, 36.0f32);
    let mut last_frame = begin;
    let mut was_down = false;
    loop {
        let was_open = open;
        let old_tab = tab;
        let c = snapshot();
        let gestures = c.island_swipe;
        let mut click = None;
        let mut step = 0;
        let mut wheel = 0;
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            if msg.hwnd == hwnd && open && gestures {
                let x = msg.lParam.0 as i16 as i32;
                let y = (msg.lParam.0 >> 16) as i16 as i32;
                match msg.message {
                    WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                        let v = (msg.wParam.0 >> 16) as i16 as i32;
                        tab_delta += if msg.message == WM_MOUSEWHEEL { -v } else { v };
                    }
                    WM_LBUTTONDOWN => {
                        if let Some(Action::Tab(i)) = pillar::hit(&hits, x, y) {
                            SetCapture(hwnd);
                            tab_drag = Some(i);
                        }
                    }
                    WM_LBUTTONUP if tab_drag.is_some() => {
                        let from = tab_drag.take().unwrap();
                        let _ = ReleaseCapture();
                        if let Some(Action::Tab(to)) = pillar::hit(&hits, x, y) {
                            if from != to {
                                if let Some(link) = &link {
                                    link.send(crate::jobs::Msg::Pillar(Action::Reorder(from, to)));
                                }
                                tab = from;
                                next_draw = Instant::now();
                                continue;
                            }
                        } else {
                            continue;
                        }
                    }
                    WM_CAPTURECHANGED => tab_drag = None,
                    _ => {}
                }
            }
            if msg.hwnd == hwnd && !open {
                let x = msg.lParam.0 as i16 as i32;
                if msg.message == WM_LBUTTONDOWN {
                    drag = Some(x)
                }
                if msg.message == WM_MOUSEWHEEL || msg.message == WM_MOUSEHWHEEL {
                    let delta = (msg.wParam.0 >> 16) as i16 as i32;
                    let y = (msg.lParam.0 >> 16) as i16 as i32;
                    if previous.is_some_and(|(left, top, w, h)| (0..w).contains(&(x - left)) && dock_top.is_some_and(|row| (row..h).contains(&(y - top)))) {
                        wheel += if msg.message == WM_MOUSEWHEEL { -delta } else { delta };
                    } else {
                        step = -delta.signum();
                    }
                }
                if msg.message == WM_LBUTTONUP {
                    if let Some(start) = drag.take() {
                        if (start - x).abs() > 25 {
                            step = if start < x { -1 } else { 1 };
                            continue;
                        }
                    }
                }
            }
            if msg.hwnd == hwnd && msg.message == WM_LBUTTONUP {
                click = Some((msg.lParam.0 as i16 as i32, (msg.lParam.0 >> 16) as i16 as i32));
            }
            if msg.hwnd == hwnd && msg.message == WM_RBUTTONUP {
                open = false;
            }
            DispatchMessageW(&msg);
        }
        let now = Instant::now();
        let elapsed = begin.elapsed().as_secs_f32();
        if preview && elapsed > 8. {
            break;
        }
        crate::live::DISCORD.store(open && tab == 9 && c.island, std::sync::atomic::Ordering::Relaxed);
        let visible = preview || c.island && wins::desktop_visible(c.keep_desktop);
        crate::live::WATCH.store(open && tab == 6 && visible, std::sync::atomic::Ordering::Relaxed);
        if !visible {
            if tab_drag.take().is_some() && GetCapture() == hwnd {
                let _ = ReleaseCapture();
            }
            transition = None;
            tab_delta = 0;
            dock_hover = false;
            if previous.take().is_some() {
                let _ = ShowWindow(hwnd, SW_HIDE);
                buffer = None;
                gpu = None;
                history.clear();
                hits.clear();
                open = false;
                size = (120., 36.);
            }
            std::thread::sleep(Duration::from_millis(if c.island { 100 } else { 1000 }));
            continue;
        }
        if !preview && previous.is_some() && now >= layer_check {
            ensure_desktop_layer(hwnd);
            if open || dock_hover {
                raise_over_canvas(hwnd);
            }
            layer_check = now + Duration::from_millis(180);
        }
        let mut mouse = POINT::default();
        let _ = GetCursorPos(&mut mouse);
        let inside = previous.is_some_and(|(x, y, w, h)| mouse.x >= x && mouse.x < x + w && mouse.y >= y && mouse.y < y + h) && (preview || WindowFromPoint(mouse) == hwnd);
        let down = GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0;
        if open && (down && !was_down && !inside || GetAsyncKeyState(VK_ESCAPE.0 as i32) < 0) {
            open = false;
        }
        was_down = down;
        let entered = inside && !dock_hover;
        if entered || previous.is_none() {
            dock.home(&c);
        }
        dock_hover = inside;
        let mut force = click.is_some() || entered;
        if !open || !gestures {
            tab_delta = 0;
            if tab_drag.take().is_some() && GetCapture() == hwnd {
                let _ = ReleaseCapture();
            }
        } else if tab_delta.abs() >= 120 {
            tab = pillar::cycle(&c, tab, tab_delta / 120);
            tab_delta %= 120;
            force = true;
        }
        if let Some((x, y)) = click {
            if !open && c.dock_apps.len() > crate::dock::VISIBLE && dock_top.is_some_and(|top| y >= top) && previous.is_some_and(|(_, _, w, _)| x < 21 || x >= w - 21) {
                dock.wheel(&c, if x < 21 { -120 } else { 120 });
            } else if !open && pillar::hit(&hits, x, y).is_none() {
                if let Some(event) = last_event.as_deref() {
                    if event.starts_with("Transfer ·") {
                        if let Some(link) = &link {
                            link.send(crate::jobs::Msg::Pillar(Action::Transfers));
                        }
                        continue;
                    }
                    tab = if event.starts_with("♫") {
                        1
                    } else if event.starts_with("Volume") || event == "Muted" {
                        5
                    } else if event.starts_with("Rec") || event.starts_with("Paused") {
                        8
                    } else if event.starts_with("Notification") {
                        2
                    } else {
                        6
                    };
                }
                open = true;
            } else if let Some(action) = pillar::hit(&hits, x, y) {
                match action {
                    Action::Launchers(n) => {
                        if n == 1 {
                            let pins = rust_explorer::bookmarks();
                            *BOOKMARKS.lock().unwrap() = pins;
                        }
                        tab = 10 + n;
                        open = true;
                    }
                    Action::Tab(n) => {
                        tab = n;
                        open = true;
                    }
                    Action::Clock(i, reset) => crate::live::LIVE.lock().unwrap().toggle(i, reset),
                    Action::Close => open = false,
                    a => {
                        if matches!(
                            a,
                            Action::DockApp(_)
                                | Action::Transfers
                                | Action::Shortcut(_)
                                | Action::Customize
                                | Action::Settings
                                | Action::Mixer
                                | Action::Tasks
                                | Action::Notes
                                | Action::Note(_)
                                | Action::Capture
                                | Action::Shots
                                | Action::Video
                                | Action::Discord
                                | Action::Lyrics
                        ) {
                            open = false;
                        }
                        if a == Action::Focus {
                            tab = 0;
                        }
                        if let Some(link) = &link {
                            link.send(crate::jobs::Msg::Pillar(a));
                        }
                    }
                }
            }
        }
        if preview {
            open = elapsed >= 3.0;
        }
        let hover = inside || preview && elapsed >= 1.5;
        if !preview && (entered || open && !was_open) {
            raise_over_canvas(hwnd);
        }

        if now >= check_transfer {
            check_transfer = now + Duration::from_millis(300);
            transfer_text = if c.transfer_badge && !open {
                rust_explorer::transfer().map(|t| format!("Transfer · {}% · {}", t.pct, if t.paused { "Paused".into() } else { t.what.chars().take(17).collect::<String>() }))
            } else {
                None
            };
        }
        let transfer = if !open && c.transfer_badge { transfer_text.clone() } else { None };
        let recording = if !open && pillar::visible(&c, 8) { crate::video::badge() } else { None };
        let event = if open {
            choice.manual = None;
            None
        } else {
            choice.select(now, step, c.activity_priority, transfer, recording, c.events)
        };
        if tab < 10 && !pillar::visible(&c, tab) {
            tab = pillar::order(&c).into_iter().find(|&i| pillar::visible(&c, i)).unwrap_or(3);
        }
        let data = pillar::DATA.lock().unwrap().clone();
        let base = pillar::target(open, hover, &data, &c, event.is_some());
        let target = crate::dock::geometry(&c, open, hover, base);
        let docked = target.1 > base.1;
        let dt = now.duration_since(last_frame).as_secs_f32().clamp(0.001, 0.035);
        last_frame = now;
        let ease = ease(&c, dt, 23. * c.island_speed.clamp(40, 200) as f32 / 100.);
        let smooth = |v: f32, t: i32| if (v - t as f32).abs() < 0.65 { t as f32 } else { v + (t as f32 - v) * ease };
        size = if previous.is_none() { (target.0 as f32, target.1 as f32) } else { (smooth(size.0, target.0), smooth(size.1, target.1)) };
        let (w, h) = (size.0.round() as i32, size.1.round() as i32);
        let width = GetSystemMetrics(SM_CXSCREEN);
        let x = match c.position {
            0 => 14,
            2 => width - w - 14,
            _ => (width - w) / 2,
        };
        let y = c.offset.min(180) as i32;
        let rect = (x, y, w, h);
        let changed = previous != Some(rect);
        let local = if inside || preview { (mouse.x - x, mouse.y - y) } else { (-1, -1) };
        if (open || hover) && local != last_mouse {
            let hot = pillar::hit(&hits, local.0, local.1);
            force |= hot != last_hover;
            last_hover = hot;
        }
        last_mouse = local;
        if previous.is_none() {
            gpu = Gpu::open();
            next = now;
        }
        if now >= next {
            if preview {
                sample(&sampler.sample(false, false));
            }
            let [cpu, ram, _, _] = *STATS.lock().unwrap();
            let usage = gpu.as_ref().and_then(|g| g.read()).unwrap_or(-1.);
            memory = gpu.as_ref().and_then(|g| Gpu::counter(g.2, true));
            history.push_back([cpu, usage, ram]);
            if history.len() > 40 {
                history.pop_front();
            }
            next = now + Duration::from_secs(1);
            force = true;
        }
        dock_top = docked.then_some(base.1);
        if docked && wheel != 0 {
            dock.wheel(&c, wheel);
            force = true;
        }
        let bounce = docked && dock.step(&c, w, h, base.1, if was_down { (-1, -1) } else { local }, dt);
        force |= bounce;
        if !open || c.reduced || c.island_curve == 0 || w != 380 || h != 380 {
            transition = None;
        } else if was_open && old_tab != tab && !changed {
            if let Some(b) = buffer.as_mut() {
                let stride = b.dimensions.0 as usize;
                let snapshot = b.raw().chunks_exact(stride).skip(128).take(197).flat_map(|row| row[12..368].iter().copied()).collect();
                transition = Some((now, snapshot));
            }
        }
        force |= transition.is_some();
        let moving = (w, h) != target || bounce || transition.is_some();
        if !force && !changed && event == last_event && now < next_draw {
            std::thread::sleep(Duration::from_millis(if moving {
                [33, 17, 8, 4][c.quality.min(3) as usize]
            } else if open || hover {
                17
            } else {
                35
            }));
            continue;
        }
        last_event = event.clone();
        let playing = c.island_wave && data.track.as_ref().is_some_and(|t| t.playing);
        next_draw = now
            + Duration::from_millis(if open && tab == 1 && playing {
                65
            } else if open {
                160
            } else if playing && (c.bar_metrics & 4096 != 0 || !c.stats_idle && !hover) && event.is_none() {
                65
            } else {
                400
            });
        // Keep one allocation throughout each expansion. Release the tall
        // surface once the island settles back into its compact shape.
        let peak = h.max(target.1);
        let capacity = if peak > 236 {
            (760, 760)
        } else if peak > 112 {
            (760, 472)
        } else if peak > 42 {
            (760, 224)
        } else {
            (760, 84)
        };
        if buffer.as_ref().is_none_or(|b| b.dimensions != capacity) {
            buffer = IslandBuffer::new(capacity.0, capacity.1);
        }
        let Some(surface) = &mut buffer else { break };
        let [_, _, down, up] = *STATS.lock().unwrap();
        let frame = pillar::Frame { data: &data, history: &history, vram: memory, traffic: [down, up], cfg: &c, event: event.as_deref(), tab, mouse: local };
        if docked {
            surface.paint_with_dock(&frame, w, h, open, &mut hits, Some((&dock, base.1)))
        } else {
            surface.paint(&frame, w, h, open, &mut hits);
        }
        if let Some((start, old)) = &transition {
            let progress = (start.elapsed().as_secs_f32() * motion_rate(&c) * 6.5).min(1.);
            let mix = (progress * progress * (3. - 2. * progress) * 256.) as u32;
            let stride = surface.dimensions.0 as usize;
            for (row, past) in surface.raw().chunks_exact_mut(stride).skip(128).zip(old.chunks_exact(356)) {
                for (p, q) in row[12..368].iter_mut().zip(past) {
                    for i in 0..4 {
                        p[i] = ((q[i] as u32 * (256 - mix) + p[i] as u32 * mix) / 256) as u8;
                    }
                }
            }
            if progress >= 1. {
                transition = None;
            }
        }
        let mem = surface.dc;
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let shown = UpdateLayeredWindow(hwnd, None, Some(&POINT { x, y }), Some(&SIZE { cx: w, cy: h }), Some(mem), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
        if changed && shown.is_ok() && visible {
            // Keep the Island immediately above the desktop icon layer, below app windows.
            if preview {
                let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER);
            } else if previous.is_none() || !IsWindowVisible(hwnd).as_bool() {
                ensure_desktop_layer(hwnd);
            }
            previous = Some(rect);
        }
        if moving {
            let fps = hz.min([30, 60, 120, 240][c.quality.min(3) as usize]);
            let frame = Duration::from_secs_f64(1.0 / fps as f64);
            std::thread::sleep(frame.saturating_sub(now.elapsed()));
        }
        if shown.is_err() {
            break;
        }
    }
    drop(_window);
}
