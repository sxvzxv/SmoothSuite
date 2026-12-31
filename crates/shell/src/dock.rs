use crate::pillar::{Action, Hits};
use smooth_core::config::Suite;
use smooth_platform::{image::Pixels, util};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Mutex,
};
type Icons = std::collections::HashMap<String, Option<Arc<Pixels>>>;
static IMAGES: std::sync::LazyLock<Mutex<Arc<Icons>>> = std::sync::LazyLock::new(Default::default);
#[cfg(test)]
pub fn ready(n: usize) -> bool {
    let v = IMAGES.lock().unwrap();
    v.len() == n && v.iter().all(|(_, p)| p.is_some())
}
static GENERATION: AtomicUsize = AtomicUsize::new(0);
pub fn refresh(cfg: &Suite) {
    let ids = if cfg.island && cfg.dock_mode != 0 { cfg.dock_apps.clone() } else { Vec::new() };
    let token = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    if ids.is_empty() {
        *IMAGES.lock().unwrap() = Arc::new(Icons::new());
        return;
    }
    let cached = IMAGES.lock().unwrap().clone();
    util::thread("Island icons", move || {
        let mut next = Icons::with_capacity(ids.len());
        for id in ids {
            if GENERATION.load(Ordering::SeqCst) != token {
                return;
            }
            let image = cached.get(&id).cloned().flatten().or_else(|| crate::icons::load(&id, None).map(Arc::new));
            next.insert(id, image);
        }
        let mut storage = IMAGES.lock().unwrap();
        if GENERATION.load(Ordering::SeqCst) == token {
            *storage = Arc::new(next);
        }
    });
}
pub const VISIBLE: usize = 8;
fn slots(cfg: &Suite) -> usize {
    cfg.dock_apps.len().min(VISIBLE) + usize::from(cfg.dock_record)
}
fn record_icon(active: bool, size: i32) -> &'static Pixels {
    // Cache each animation step at its final pixel size to keep the rim smooth.
    static ART: [[std::sync::OnceLock<Pixels>; 57]; 2] = [const { [const { std::sync::OnceLock::new() }; 57] }; 2];
    let n = size.clamp(1, 56) as usize;
    ART[active as usize][n].get_or_init(|| {
        let mut bgra = Vec::with_capacity(n * n * 4);
        for y in 0..n {
            for x in 0..n {
                let mut sum = [0.; 4];
                for j in 0..4 {
                    for i in 0..4 {
                        let coord = |p: usize, s: usize| (p as f32 + (s as f32 + 0.5) / 4.) * 2. / n as f32 - 1.;
                        let (u, v) = (coord(x, i), coord(y, j));
                        let corner = |a: f32| (u.abs() - a).max(0.).hypot((v.abs() - a).max(0.));
                        let edge = 0.46 - corner(0.51);
                        if edge < 0. {
                            continue;
                        }
                        let r = u.hypot(v);
                        let top = (1. - v) * 0.5;
                        let rim = (1. - edge / 0.07).max(0.) * (0.18 + 0.39 * top);
                        let glow = (1. - r).max(0.).powi(2);
                        let glint = (1. - (u + 0.28).hypot(v + 0.58)).max(0.).powi(3);
                        let mut color = if active {
                            if corner(0.255) < 0.13 {
                                [255.; 3]
                            } else {
                                [65. + 35. * top, 16. + 53. * top, 196. + 59. * top]
                            }
                        } else if r < 0.435 {
                            [59. + 37. * top, 23. + 63. * top, 233. + 22. * top]
                        } else if (r - 0.625).abs() < 0.047 {
                            [127. + 65. * top, 109. + 67. * top, 251.]
                        } else {
                            [29. + 24. * top, 20. + 14. * top, 42. + 32. * top + 96. * glow]
                        };
                        for k in 0..3 {
                            color[k] += (255. - color[k]) * (rim + glint * 0.29);
                            sum[k] += color[k];
                        }
                        sum[3] += 255.;
                    }
                }
                bgra.extend(sum.map(|v| (v / 16.).round() as u8));
            }
        }
        Pixels { w: n as u32, h: n as u32, bgra }
    })
}
#[test]
fn recording_art() {
    for active in [false, true] {
        for n in 1..=56 {
            let p = record_icon(active, n);
            assert!(p.bgra.chunks_exact(4).all(|c| c[..3].iter().all(|v| *v <= c[3])));
            if n == 48 {
                if let Some(dir) = std::env::var_os("SMOOTH_TEST_IMAGES") {
                    std::fs::write(std::path::Path::new(&dir).join(format!("rec-{active}.bgra")), &p.bgra).unwrap();
                }
            }
        }
    }
}
pub fn geometry(cfg: &Suite, open: bool, hover: bool, base: (i32, i32)) -> (i32, i32) {
    if open || slots(cfg) == 0 || cfg.dock_mode == 0 || (cfg.dock_mode == 2 && !hover) {
        return base;
    }
    let n = slots(cfg) as i32;
    let width = (n * (cfg.dock_size as i32 + 19) + 44).clamp(260, 380);
    (base.0.max(width), base.1 + cfg.dock_size as i32 + 26)
}
#[derive(Default)]
pub struct Dock {
    scale: [f32; VISIBLE + 1],
    position: f32,
    target: f32,
    edge: i32,
    delay: f32,
    settle: f32,
}
impl Dock {
    pub fn home(&mut self, cfg: &Suite) {
        let last = cfg.dock_apps.len().saturating_sub(VISIBLE);
        let start = if cfg.dock_center { cfg.dock_apps.iter().position(|id| id == &cfg.dock_anchor).map(|i| i.saturating_sub(3)).unwrap_or(last / 2).min(last) } else { 0 };
        *self = Self { position: start as f32, target: start as f32, ..Default::default() };
    }
    pub fn wheel(&mut self, cfg: &Suite, delta: i32) {
        let end = cfg.dock_apps.len().saturating_sub(VISIBLE) as f32;
        self.target = (self.target + delta as f32 / 120.).clamp(0., end);
        self.delay = -0.25;
        self.settle = 0.16;
    }
    pub fn step(&mut self, cfg: &Suite, w: i32, h: i32, top: i32, mouse: (i32, i32), dt: f32) -> bool {
        let n = slots(cfg);
        if n == 0 {
            return false;
        }
        let pitch = spacing(cfg, w, n).min((w - 44).max(1) as f32 / n as f32);
        let active = cfg.dock_zoom > 0 && mouse.0 >= 0 && mouse.0 < w && mouse.1 >= top && mouse.1 < h && h - top > 20;
        let last = cfg.dock_apps.len().saturating_sub(VISIBLE) as f32;
        let mut moving = false;
        self.target = self.target.clamp(0., last);
        let overflow = cfg.dock_apps.len() > VISIBLE;
        let over = overflow && mouse.1 >= top && mouse.1 < h && (0..w).contains(&mouse.0);
        let zone = (w as f32 * 0.258).max(21.);
        let distance = mouse.0.min(w - 1 - mouse.0).max(0) as f32;
        let strength = (1. - distance / zone).clamp(0., 1.);
        let edge = if over && strength > 0. && mouse.0 < w / 2 {
            -1
        } else if over && strength > 0. {
            1
        } else {
            0
        };
        if edge != self.edge || edge == 0 {
            moving = self.edge != edge;
            if self.edge != 0 {
                self.target = self.target.round();
            }
            self.edge = edge;
            self.delay = 0.;
        } else {
            self.delay += dt;
            if self.delay >= 0.23 {
                if cfg.reduced {
                    if self.delay >= 0.4 {
                        self.target = (self.target + edge as f32).clamp(0., last);
                        self.delay = 0.23;
                    }
                } else {
                    let speed = (0.65 + 8.35 * strength.powf(1.4)) * [0.6, 1., 1.5][cfg.dock_speed.min(2) as usize];
                    self.target = (self.target + edge as f32 * speed * dt).clamp(0., last);
                }
            }
        }
        if self.settle > 0. {
            self.settle = (self.settle - dt).max(0.);
            if self.settle == 0. && edge == 0 {
                self.target = self.target.round();
            }
        }
        let old = self.position;
        let diff = self.target - old;
        self.position = if cfg.reduced || diff.abs() < 0.003 { self.target } else { (old + diff * crate::suite::ease(cfg, dt, 16.)).clamp(0., last) };
        moving |= old != self.position;
        for i in 0..n {
            let x = w as f32 / 2. + (i as f32 - (n - 1) as f32 / 2.) * pitch;
            let dist = ((x - mouse.0 as f32) / pitch).abs();
            let target = if active && !cfg.reduced && dist < 1.65 { (1. + (dist * std::f32::consts::PI / 1.65).cos()) * 0.5 } else { 0. };
            let old = self.scale[i];
            self.scale[i] = if (old - target).abs() < 0.008 || cfg.reduced { target } else { old + (target - old) * crate::suite::ease(cfg, dt, 25.) };
            moving |= old != self.scale[i];
        }
        moving
    }
    pub fn draw(&self, cfg: &Suite, buf: &mut [[u8; 4]], stride: usize, w: i32, h: i32, top: i32, hits: &mut Hits) {
        let n = slots(cfg);
        if n == 0 || h - top < 12 {
            return;
        }
        let icons = IMAGES.lock().unwrap().clone();
        let pitch = spacing(cfg, w, n);
        let progress = ((h - top) as f32 / (cfg.dock_size as f32 + 26.)).min(1.);
        let base = (cfg.dock_size as f32).min(pitch - 10.);
        let zoom = [0., 10., 18.][cfg.dock_zoom.min(2) as usize];
        let extra = |i: usize| self.scale[i] * zoom;
        let total = (pitch * n as f32 + if cfg.dock_apps.len() > VISIBLE { 0. } else { (0..n).map(extra).sum::<f32>() }).max(1.);
        let overflow = cfg.dock_apps.len() > VISIBLE;
        let margin = if overflow { 44 } else { 18 };
        let fit = ((w - margin).max(1) as f32 / total).min(1.);
        if overflow {
            for (cx, dir, enabled) in [(13, -1, self.position > 0.), (w - 14, 1, self.position < (cfg.dock_apps.len() - VISIBLE) as f32)] {
                if !enabled {
                    continue;
                }
                for dy in -4i32..=4 {
                    let y = (top + h) / 2 + dy;
                    for dx in -1i32..=1 {
                        let x = cx + dir * (2 - dy.abs()) + dx;
                        if (0..w).contains(&x) && (0..h).contains(&y) {
                            let alpha = if self.edge == dir { 230 } else { 140 };
                            blend(&mut buf[y as usize * stride + x as usize], [alpha; 4], progress * if dx == 0 { 1. } else { 0.35 });
                        }
                    }
                }
            }
        }
        let mut x = (w as f32 - total * fit) / 2.;
        for k in 20..w - 20 {
            let a = ((k - 20).min(w - 20 - k) as f32 / 45.).clamp(0., 1.);
            blend(&mut buf[(top * stride as i32 + k) as usize], [24, 24, 24, 24], a * progress);
        }
        let start = x;
        let recording = crate::video::active();
        let partial = overflow && self.position.fract() > 0.;
        let count = cfg.dock_apps.len().min(VISIBLE) + usize::from(partial);
        for j in 0..n + usize::from(partial) {
            let record = j == count;
            let app = if record { None } else { cfg.dock_apps.get(self.position as usize + j) };
            let index = if record { (n - 1) as f32 } else { (j as f32 - self.position.fract()).max(0.).min((count - 1).min(VISIBLE - 1) as f32) };
            let i = index as usize;
            let mag = self.scale[i] + (self.scale[(i + 1).min(VISIBLE)] - self.scale[i]) * index.fract();
            let extra = |_: usize| if overflow { mag * zoom.min(9.) } else { mag * zoom };
            let slot = if overflow { pitch * fit } else { (pitch + extra(i)) * fit };
            let mut clip = (0, w);
            if overflow && !record {
                x = start + (j as f32 - self.position.fract()) * slot;
                clip = (start.round() as i32, (start + VISIBLE as f32 * slot).round() as i32);
            } else if overflow {
                x = start + VISIBLE as f32 * slot;
            }
            let left_hit = (x.round() as i32).max(clip.0);
            let right_hit = ((x + slot).round() as i32).min(clip.1);
            if right_hit <= left_hit {
                continue;
            }
            let cx = x + slot / 2.;
            let size = ((base + extra(i)) * fit * progress).round() as i32;
            let y = h - ((cfg.dock_size as f32 + 26. - base) * 0.42 * progress) as i32 - size + (extra(i) * 0.25) as i32;
            let left = cx.round() as i32 - size / 2;
            // Reflect a small pool of light under the raised icon.
            if mag > 0.01 {
                let mid = cx.round() as i32;
                for dy in 0..5 {
                    for dx in -22i32..=22 {
                        let ix = mid + dx;
                        let iy = h - 5 - dy;
                        if ix > 10 && ix < w - 10 && iy > top && (clip.0..clip.1).contains(&ix) {
                            let strength = (1. - (dx as f32 / 22.).powi(2)) * (1. - dy as f32 / 5.) * mag * progress;
                            blend(&mut buf[iy as usize * stride + ix as usize], [48, 42, 36, 52], strength);
                        }
                    }
                }
            }
            if progress > 0.8 {
                hits.push(([left_hit, top + 1, right_hit - left_hit, h - top - 1], app.map_or_else(|| Action::DockRecord(recording), |id| Action::DockApp(id.clone()))));
            }
            let pic = match app {
                None => Some(record_icon(recording, size)),
                Some(id) => icons.get(id).and_then(Option::as_deref),
            };
            if let Some(pic) = pic {
                paint_icon(buf, stride, w, h, left, y, size, pic, progress, clip);
            } else {
                for dy in 0..size {
                    for dx in 0..size {
                        if ((dx - size / 2) as f32).hypot((dy - size / 2) as f32) < size as f32 * 0.32 && (0..h).contains(&(y + dy)) && (clip.0..clip.1).contains(&(left + dx)) {
                            blend(&mut buf[(y + dy) as usize * stride + (left + dx) as usize], [110, 105, 100, 150], progress);
                        }
                    }
                }
            }
            x += slot;
        }
    }
}
#[test]
#[ignore = "Checks app icons on the local desktop"]
fn installed_pin_icons() {
    let ids = std::env::var("SMOOTH_DOCK_IDS").unwrap();
    let cfg = Suite { dock_apps: ids.split('|').map(String::from).collect(), ..Default::default() };
    refresh(&cfg);
    for _ in 0..150 {
        if IMAGES.lock().unwrap().len() == cfg.dock_apps.len() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let images = IMAGES.lock().unwrap().clone();
    let missing: Vec<_> = cfg.dock_apps.iter().filter(|id| images.get(*id).is_none_or(Option::is_none)).collect();
    assert!(missing.is_empty(), "Missing icons {missing:?}");
}
#[test]
fn edge_speed_and_home() {
    let cfg = Suite { dock_apps: (0..19).map(|i| i.to_string()).collect(), dock_anchor: "7".into(), dock_record: true, ..Default::default() };
    let test = |x| {
        let mut row = Dock::default();
        row.home(&cfg);
        for _ in 0..45 {
            row.step(&cfg, 380, 100, 42, (x, 70), 0.016);
        }
        let pos = row.position;
        row.home(&cfg);
        assert_eq!(row.position, 4.);
        assert_eq!(row.target, 4.);
        pos
    };
    assert_eq!(test(190), 4.);
    assert!(test(2) < test(80) && test(80) < 4.);
    assert!(test(378) > test(290) && test(290) > 4.);
}
#[test]
fn scroll_long_dock() {
    let mut config = smooth_core::config::Config::default();
    config.suite.dock_apps = (0..128).map(|i| i.to_string()).collect();
    config.suite.dock_record = true;
    config.repair();
    let cfg = &mut config.suite;
    assert_eq!(cfg.dock_apps.len(), 128);
    let mut dock = Dock::default();
    dock.wheel(cfg, 60);
    assert_eq!(dock.position, 0.);
    dock.wheel(cfg, 60);
    assert_eq!(dock.target, 1.);
    dock.step(cfg, 380, 100, 42, (180, 71), 0.016);
    assert!(dock.position > 0. && dock.position < 1.);
    let mut partial = vec![];
    dock.draw(cfg, &mut vec![[0; 4]; 380 * 100], 380, 380, 100, 42, &mut partial);
    assert_eq!(partial.len(), 10);
    for pair in partial.windows(2) {
        assert_eq!(pair[0].0[0] + pair[0].0[2], pair[1].0[0]);
    }
    let record_left = partial.last().unwrap().0[0];
    for _ in 0..40 {
        dock.step(cfg, 380, 100, 42, (370, 71), 0.016);
    }
    assert!(dock.position > 1.);
    dock.wheel(cfg, 120 * 200);
    for _ in 0..70 {
        dock.step(cfg, 380, 100, 42, (180, 71), 0.016);
    }
    assert_eq!(dock.position, 120.);
    let mut hits = vec![];
    dock.draw(cfg, &mut vec![[0; 4]; 380 * 100], 380, 380, 100, 42, &mut hits);
    assert_eq!(hits.len(), 9);
    assert_eq!(hits[8].0[0], record_left);
    for (i, (rect, act)) in hits.iter().take(8).enumerate() {
        assert!(*act == Action::DockApp((120 + i).to_string()));
        assert!(crate::pillar::hit(&hits, rect[0] + rect[2] / 2, 71).as_ref() == Some(act));
    }
    assert!(matches!(hits[8].1, Action::DockRecord(_)));
    for _ in 0..40 {
        dock.step(cfg, 380, 100, 42, (10, 71), 0.016);
    }
    assert!(dock.position < 120.);
    cfg.dock_apps.truncate(3);
    dock.step(cfg, 380, 100, 42, (180, 71), 0.016);
    assert_eq!(dock.position, 0.);
}

fn spacing(cfg: &Suite, w: i32, n: usize) -> f32 {
    (cfg.dock_size as f32 + 19.).min((w - 22) as f32 / n as f32)
}
fn blend(dst: &mut [u8; 4], src: [u8; 4], opacity: f32) {
    let keep = 1. - opacity * src[3] as f32 / 255.;
    for i in 0..4 {
        dst[i] = (src[i] as f32 * opacity + dst[i] as f32 * keep + 0.5) as u8;
    }
}
fn paint_icon(buf: &mut [[u8; 4]], stride: usize, w: i32, h: i32, x: i32, y: i32, size: i32, p: &Pixels, a: f32, clip: (i32, i32)) {
    if size < 2 || p.w == 0 || p.h == 0 {
        return;
    }
    let scale = p.w.max(p.h) as f32 / size as f32;
    let axis = |i: i32, len: u32| {
        let pos = (i as f32 + 0.5 - size as f32 / 2.) * scale + len as f32 / 2. - 0.5;
        let b = pos.clamp(0., (len - 1) as f32);
        (b as usize, ((b as usize) + 1).min(len as usize - 1), b.fract(), pos >= -0.5 && pos < len as f32 - 0.5)
    };
    for dy in 0..size {
        let (u, v, fy, inside) = axis(dy, p.h);
        if !inside || !(0..h).contains(&(y + dy)) {
            continue;
        }
        for dx in 0..size {
            let (l, r, fx, inside) = axis(dx, p.w);
            if !inside || !(0..w).contains(&(x + dx)) || !(clip.0..clip.1).contains(&(x + dx)) {
                continue;
            }
            let src = std::array::from_fn(|k| {
                let row = |j: usize| {
                    let at = |i: usize| p.bgra[(j * p.w as usize + i) * 4 + k] as f32;
                    at(l) * (1. - fx) + at(r) * fx
                };
                (row(u) * (1. - fy) + row(v) * fy + 0.5) as u8
            });
            blend(&mut buf[(y + dy) as usize * stride + (x + dx) as usize], src, a);
        }
    }
}
