//! A temporary child behind Explorer's icon view. No wallpaper or Explorer settings are changed.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

static BEAT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub fn pulse() -> f32 {
    f32::from_bits(BEAT.load(Relaxed)).clamp(0., 1.)
}
pub fn beat(level: f32) {
    BEAT.store(level.to_bits(), Relaxed);
}
// A quarter-resolution luminance map of our own procedural scene only.
#[derive(Default)]
pub(crate) struct LightMap {
    stride: usize,
    values: Vec<u8>,
}
static LIGHT: std::sync::Mutex<Option<std::sync::Arc<LightMap>>> = std::sync::Mutex::new(None);
pub(crate) fn light() -> Option<std::sync::Arc<LightMap>> {
    LIGHT.lock().ok()?.clone()
}
impl LightMap {
    pub(crate) fn sample(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x as usize / 4 >= self.stride {
            return 0;
        }
        self.values.get(y as usize / 4 * self.stride + x as usize / 4).copied().unwrap_or(0)
    }
}
fn publish(data: &[u8], width: usize) {
    let Ok(mut cache) = LIGHT.try_lock() else { return };
    let frame = cache.get_or_insert_with(Default::default);
    let Some(map) = std::sync::Arc::get_mut(frame) else { return };
    map.stride = width.div_ceil(4);
    map.values.clear();
    for row in data.chunks_exact(width.next_multiple_of(4)).step_by(4) {
        map.values.extend(row.chunks_exact(4).map(|px| px[0].max(px[1]).max(px[2]).max(px[3])));
    }
}
static ENABLED: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
pub fn enable(on: bool) {
    ENABLED.store(on, Relaxed);
}
pub struct Wallpaper(Option<JoinHandle<()>>);
impl Drop for Wallpaper {
    fn drop(&mut self) {
        STOP.store(true, Relaxed);
        if let Some(t) = self.0.take() {
            let _ = t.join();
        }
    }
}
pub fn start(on: bool) -> Wallpaper {
    enable(on);
    Wallpaper(
        thread::Builder::new()
            .name("Star field".into())
            .spawn(move || {
                unsafe {
                    let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
                }
                while !STOP.load(Relaxed) {
                    if ENABLED.load(Relaxed) {
                        unsafe { animate(false) };
                    }
                    thread::sleep(Duration::from_millis(150));
                }
            })
            .ok(),
    )
}
pub fn preview() {
    enable(true);
    unsafe {
        animate(true);
    }
}

struct Star {
    x: f32,
    y: f32,
    depth: f32,
    phase: f32,
}
fn field(width: f32, height: f32) -> Vec<Star> {
    let mut seed = 0x84fa29u32;
    let mut unit = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    let count = (300.0 * width * height / (1920.0 * 1080.0)).clamp(160.0, 1400.0) as usize;
    (0..count).map(|_| Star { x: unit() * width, y: unit() * height, depth: unit() * 2.0, phase: unit() * std::f32::consts::TAU }).collect()
}

#[derive(Default)]
struct Motion {
    last: Option<(f32, f32, bool)>,
    parallax: [f32; 2],
    velocity: [f32; 2],
    offset: [f64; 2],
}

impl Motion {
    fn step(&mut self, x: f32, y: f32, held: bool, dt: f32) {
        let (a, b, was_held) = self.last.replace((x, y, held)).unwrap_or((x, y, false));
        let drag = if held && was_held { 0.13 / dt } else { 0.0 };
        let follow = 1.0 - (-dt * 6.0).exp();
        let ease = 1.0 - (-dt * if held { 10.0 } else { 5.0 }).exp();
        let mut target = [(x - a) * drag, (y - b) * drag];
        for (i, coord) in [x, y].into_iter().enumerate() {
            let delta = (coord * 0.05 - self.parallax[i]) * follow;
            self.parallax[i] += delta;
            target[i] += delta / dt;
        }
        // Limit vector speed, including diagonal flicks. Ease into and out of a drag.
        let gain = 42.0 / target[0].hypot(target[1]).max(42.0);
        for i in 0..2 {
            self.velocity[i] += (target[i] * gain - self.velocity[i]) * ease;
            self.offset[i] += (self.velocity[i] + [1.35, -0.55][i]) as f64 * dt as f64;
        }
    }
}

// Fractional edge coverage lets even a one-pixel star move continuously.
// The stars share one tint. A full 256-entry DIB palette preserves every
// brightness level while reducing the frame buffer to one byte per pixel.
#[repr(C)]
struct IndexedInfo {
    header: BITMAPINFOHEADER,
    colors: [RGBQUAD; 256],
}
fn palette(tint: u32) -> [RGBQUAD; 256] {
    std::array::from_fn(|v| {
        let (r, g) = match tint {
            1 => (v * 60 / 100, v * 85 / 100),
            2 => (v * 82 / 100, v * 68 / 100),
            _ => (v, v),
        };
        RGBQUAD { rgbBlue: v as u8, rgbGreen: g as u8, rgbRed: r as u8, rgbReserved: 0 }
    })
}

fn dot(pixels: &mut [u8], width: usize, x: f32, y: f32, size: usize, brightness: f32) {
    let stride = width.next_multiple_of(4);
    let height = pixels.len() / stride;
    let (fx, fy) = (x.fract(), y.fract());
    let weight = |i, frac: f32| {
        if i == 0 {
            1.0 - frac
        } else if i == size {
            frac
        } else {
            1.0
        }
    };
    for j in 0..=size {
        let row = ((y as usize + j) % height) * stride;
        for i in 0..=size {
            let pixel = &mut pixels[row + (x as usize + i) % width];
            let add = (brightness * weight(i, fx) * weight(j, fy)).round() as u32;
            *pixel = (*pixel as u32 + add).min(255) as u8;
        }
    }
}

// Soft vertical curtains. Evaluate the wave field once per column,
// then composite a smooth falloff for each affected row.
fn aurora(pixels: &mut [u8], width: usize, mouse: [f32; 2], t: f32, pulse: f32) {
    let stride = width.next_multiple_of(4);
    let h = pixels.len() / stride;
    let spread = (h / 4).max(1);
    let falloff = |v: f32| {
        let a = (1. - v.abs()).max(0.);
        a * a * (3. - 2. * a)
    };
    for x in 0..width {
        let u = x as f32 / width as f32;
        let bend = falloff((x as f32 - mouse[0]) / (width as f32 * 0.32));
        let wave = (u * 6.4 + t * 0.25).sin() * 0.09 + (u * 13. - t * 0.43).sin() * 0.04;
        let mid = (h as f32 * (0.55 + wave) + (mouse[1] - h as f32 * 0.5) * bend * 0.33) as usize;
        let rays = (u * 73. + t * 0.8).sin() * (u * 44. - t * 0.27).sin();
        let brightness = (44. + 12. * rays + 18. * bend) * pulse;
        for y in mid.saturating_sub(spread)..(mid + spread / 3).min(h) {
            let v = (y as f32 - mid as f32) / spread as f32;
            let intensity = falloff(if v > 0. { v * 3. } else { v });
            pixels[y * stride + x] = (intensity * brightness) as u8;
        }
    }
}
#[test]
fn curtains_keep_padding() {
    let mut frame = vec![0; 104 * 60];
    aurora(&mut frame, 101, [20., 3.], 0.2, 1.);
    assert!(frame.iter().any(|p| *p > 10));
    assert!(frame.chunks_exact(104).all(|r| r[101..] == [0; 3]));
}
unsafe fn animate(preview: bool) {
    let _worker = crate::health::enter("Star wallpaper");
    let Ok(parent) = FindWindowW(w!("Progman"), None) else { return };
    let Ok(view) = FindWindowExW(Some(parent), None, w!("SHELLDLL_DefView"), None) else { return };
    let mut bounds = RECT::default();
    if GetClientRect(parent, &mut bounds).is_err() {
        return;
    }
    let (width, height) = (bounds.right, bounds.bottom);
    if width < 1 || height < 1 {
        return;
    }
    let Ok(window) = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT,
        w!("STATIC"),
        w!("Smooth Exhibition stars"),
        WS_CHILD | WINDOW_STYLE(4),
        0,
        0,
        width,
        height,
        Some(parent),
        None,
        None,
        None,
    ) else {
        return;
    };
    if SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_ALPHA).is_err() || SetWindowPos(window, Some(view), 0, 0, width, height, SWP_NOACTIVATE | SWP_SHOWWINDOW).is_err() {
        let _ = DestroyWindow(window);
        return;
    }
    let dc = GetDC(Some(window));
    let mut occluded = false;
    let mut was_static = false;
    let mut tint = 0;
    let mut info = IndexedInfo {
        header: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 8, biClrUsed: 256, ..Default::default() },
        colors: palette(tint),
    };
    let mut pixels = vec![0u8; (width as usize).next_multiple_of(4) * height as usize];
    let (w, h) = (width as f32, height as f32);
    let mut stars = field(w, h);
    let mut density = 100;
    let mut cursor = POINT::default();
    let mut motion = Motion::default();
    let begin = Instant::now();
    let mut previous = begin;
    let mut gaps = Vec::new();
    let mut check = begin;
    let mut deadline = begin;
    let mut frames = 0u32;
    let mut last_options = None;
    let mut scene_time = 0f32;
    let mut next_light = begin;
    let mut light_enabled = false;
    while !STOP.load(Relaxed) && ENABLED.load(Relaxed) {
        if preview && begin.elapsed() >= Duration::from_secs(8) {
            break;
        }
        let cfg = crate::suite::snapshot();
        if tint != cfg.tint {
            tint = cfg.tint;
            info.colors = palette(tint);
        }
        let need_light = !preview && cfg.liquid > 0 && cfg.island_glass && (cfg.island || cfg.canvas != 0);
        if light_enabled != need_light {
            if !need_light {
                *LIGHT.lock().unwrap() = None;
            }
            light_enabled = need_light;
            was_static = false;
        }
        let fg = GetForegroundWindow();
        let background = !preview && fg != parent && !smooth_platform::wins::desktop_focused();
        let rate = if background { cfg.background_fps.min(cfg.fps) } else { cfg.fps };
        let interval = Duration::from_secs_f64(1.0 / rate.clamp(15, 120) as f64);
        if density != cfg.density {
            density = cfg.density;
            stars = field(w, h);
            let n = stars.len() * density.clamp(20, 200) as usize / 100;
            let base = stars.len();
            for i in base..n {
                let a = &stars[i - base];
                stars.push(Star { x: w - a.x, y: h - a.y, depth: a.depth, phase: a.phase + 1.0 });
            }
            stars.truncate(n);
        }
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&msg);
        }
        if check <= Instant::now() {
            let mut size = RECT::default();
            if !IsWindow(Some(window)).as_bool() || !IsWindow(Some(view)).as_bool() || GetClientRect(parent, &mut size).is_err() || size.right != width || size.bottom != height {
                break;
            }
            occluded = cfg.adaptive && !preview && background && IsZoomed(fg).as_bool() && GetSystemMetrics(SM_CMONITORS) == 1;
            check = Instant::now() + Duration::from_millis(140);
        }
        if occluded && background && frames > 0 {
            let _ = MsgWaitForMultipleObjectsEx(None, 160, QS_MOUSEBUTTON, MWMO_INPUTAVAILABLE);
            continue;
        }
        let frozen = !preview && cfg.reduced;
        let options = (cfg.scene, cfg.tint, cfg.speed, cfg.density, cfg.lines, cfg.shooting, cfg.reactive);
        if frozen && was_static && last_options == Some(options) {
            let _ = MsgWaitForMultipleObjectsEx(None, 180, QS_MOUSE | QS_PAINT, MWMO_INPUTAVAILABLE);
            continue;
        }
        last_options = Some(options);
        was_static = frozen;
        let _ = GetCursorPos(&mut cursor);
        let _ = ScreenToClient(parent, &mut cursor);
        let (x, y) = (cursor.x as f32, cursor.y as f32);
        let dragging = GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0;
        let tick = Instant::now();
        let elapsed = tick.duration_since(previous).as_secs_f32();
        if preview && frames > 0 {
            gaps.push(elapsed * 1000.0);
        }
        previous = tick;
        motion.step(x - w * 0.5, y - h * 0.5, dragging, (elapsed * cfg.speed.clamp(25, 200) as f32 / 100.0).clamp(0.001, 0.1));
        pixels.fill(0);
        if !frozen {
            scene_time += elapsed.min(0.1) * cfg.speed.clamp(25, 200) as f32 / 100.;
        }
        let time = scene_time;
        let pulse = if cfg.reactive { 1.0 + f32::from_bits(BEAT.load(Relaxed)) * 0.6 } else { 1.0 };
        let mut previous_star: Option<(f32, f32)> = None;
        if cfg.scene == 3 {
            aurora(&mut pixels, width as usize, [w * 0.5 + motion.parallax[0] * 20., h * 0.5 + motion.parallax[1] * 20.], time, pulse);
        }
        if cfg.shooting && cfg.scene != 2 && time % 8.0 < 1.4 {
            for i in 0..95 {
                let t = (time % 8.0) * w - i as f32;
                if t < 0. || t >= w {
                    continue;
                }
                dot(&mut pixels, width as usize, t, h * 0.1 + t * 0.32, 1, (95 - i) as f32 * 1.8);
            }
        }
        for s in &stars {
            let depth = 0.18 + 0.91 * s.depth as f64;
            let mut x = (s.x as f64 + motion.offset[0] * depth).rem_euclid(w as f64) as f32;
            let mut y = (s.y as f64 + motion.offset[1] * depth).rem_euclid(h as f64) as f32;
            if cfg.scene == 1 {
                let r = (s.x / w).sqrt();
                let angle = r * 7.8 + (s.y / h * 3.).floor() * std::f32::consts::TAU / 3. + s.phase * 0.26 + time * (0.045 + 0.14 * (1. - r));
                let (sin, cos) = angle.sin_cos();
                let radius = r * (1. + (pulse - 1.) * 0.08);
                x = (w * (0.5 + cos * radius * 0.47) + motion.parallax[0] * 2.5).rem_euclid(w);
                y = (h * (0.5 + sin * radius * 0.34 + cos * radius * 0.14) + motion.parallax[1] * 2.5).rem_euclid(h);
            } else if cfg.scene == 2 {
                let wind = motion.parallax[0] / w * 5.;
                y = (y + time * (92. + s.depth * 135.)).rem_euclid(h);
                x = (x + wind * (y - h * 0.5)).rem_euclid(w);
                let length = 6 + (s.depth * 9.) as usize;
                for j in 0..length {
                    dot(&mut pixels, width as usize, (x - wind * j as f32).rem_euclid(w), (y - j as f32).rem_euclid(h), 1, (1. - j as f32 / length as f32) * (32. + s.depth * 45.) * pulse);
                }
                continue;
            }
            if cfg.scene != 0 {
                let dx = x - cursor.x as f32;
                let dy = y - cursor.y as f32;
                let radius = (dx * dx + dy * dy).sqrt();
                let force = (1. - radius / 190.).max(0.).powi(2) * if dragging { -1.4 } else { 0.6 };
                x = (x + dx * force).rem_euclid(w);
                y = (y + dy * force).rem_euclid(h);
            }
            if cfg.lines && (x - cursor.x as f32).hypot(y - cursor.y as f32) < 150.0 {
                if let Some((a, b)) = previous_star {
                    let n = (a - x).hypot(b - y).ceil() as usize;
                    if n < 160 {
                        for i in 0..n {
                            let t = i as f32 / n as f32;
                            dot(&mut pixels, width as usize, a + (x - a) * t, b + (y - b) * t, 1, 12.0);
                        }
                    }
                }
                previous_star = Some((x, y));
            }
            let light = pulse * (0.55 + 0.45 * (time * (0.45 + s.depth * 0.22) + s.phase).sin()) * (88. + 83. * s.depth);
            dot(&mut pixels, width as usize, x, y, 1 + (s.depth * 1.17) as usize, light);
        }
        if need_light && tick >= next_light {
            publish(&pixels, width as usize);
            next_light = tick + Duration::from_millis(125);
        }
        StretchDIBits(dc, 0, 0, width, height, 0, 0, width, height, Some(pixels.as_ptr().cast()), std::ptr::addr_of!(info).cast::<BITMAPINFO>(), DIB_RGB_COLORS, SRCCOPY);
        frames += 1;
        deadline += interval;
        let now = Instant::now();
        if now > deadline {
            deadline = now;
        }
        let wait = deadline.saturating_duration_since(now);
        thread::sleep(wait);
    }
    if !preview {
        *LIGHT.lock().unwrap() = None;
    }
    if preview {
        gaps.sort_by(f32::total_cmp);
        if !gaps.is_empty() {
            eprintln!("Median {:.2}ms, p99 {:.2}ms", gaps[gaps.len() / 2], gaps[gaps.len() * 99 / 100]);
        }
        eprintln!("Star preview: {frames} frames, {:.2} FPS", frames as f64 / begin.elapsed().as_secs_f64());
    }
    ReleaseDC(Some(window), dc);
    let _ = DestroyWindow(window);
}

#[cfg(test)]
mod tests {
    #[test]
    fn indexed_tints_and_padding() {
        let c = palette(2)[200];
        assert_eq!((c.rgbRed, c.rgbGreen, c.rgbBlue), (164, 136, 200));
        let mut pixels = [0u8; 8];
        dot(&mut pixels, 3, 2.5, 1., 1, 200.);
        assert_eq!(pixels, [0, 0, 0, 0, 100, 0, 100, 0]);
    }

    use super::*;
    #[test]
    fn drift_and_drag_are_bounded() {
        let mut m = Motion::default();
        for _ in 0..300 {
            m.step(0., 0., false, 1. / 30.);
        }
        assert!((m.offset[0] - 13.5).abs() < 0.01);
        m.step(960., 0., true, 1. / 30.);
        for i in 0..120 {
            let old = m.offset;
            m.step(if i % 2 == 0 { -960. } else { 960. }, 540., true, 1. / 30.);
            assert!((m.offset[0] - old[0]).hypot(m.offset[1] - old[1]) * 2.0 < 3.0);
        }
        for _ in 0..90 {
            m.step(960., 540., false, 1. / 30.);
        }
        assert!(m.velocity[0].abs() < 0.01);
    }
    #[test]
    fn fractional_star_wraps_without_losing_light() {
        let mut pixels = [0; 16];
        dot(&mut pixels, 4, 3.75, 3.5, 1, 200.);
        assert_eq!(pixels[0], 75);
        assert_eq!(pixels.iter().map(|&p| u32::from(p)).sum::<u32>(), 200);
    }
}
