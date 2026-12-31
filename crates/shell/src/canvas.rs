//! Desktop-only, non-activating cards. No input hooks or desktop reparenting.
use crate::suite::{self, fill, IslandBuffer};
use smooth_platform::{util, wins};
use std::{
    sync::atomic::{AtomicBool, Ordering::Relaxed},
    time::{Duration, Instant},
};
use windows::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::SystemInformation::GetLocalTime,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};
pub static RESET: AtomicBool = AtomicBool::new(false);
pub static REST: AtomicBool = AtomicBool::new(false);
pub static INTRO: AtomicBool = AtomicBool::new(false);
const INK: u32 = 0xf7f6f5;
const DIM: u32 = 0xb8b1ab;
const SUB: u32 = 0x2c2725;
const MINT: u32 = 0xc7dc79;
mod arcade;
pub(crate) mod desk;
mod live;
mod studio;
mod weekday;
pub static EDIT: AtomicBool = AtomicBool::new(false);
const COUNT: usize = 16;
fn width(k: usize) -> i32 {
    match k {
        11 => 600,
        12 => 46,
        _ => W,
    }
}
const TITLES: [&str; 11] = ["TODAY", "SYSTEM", "NOW PLAYING", "UP NEXT", "LIGHTS OUT", "PAIRS", "SLIDE EIGHT", "DROP FOUR", "NUMBER RUSH", "SNAKE", "GOLD CATCH"];
pub fn start(link: crate::jobs::Link) {
    util::thread("Smooth Canvas", move || unsafe { run(link) });
}

fn flip(board: &mut u16, i: usize) {
    for j in 0..16usize {
        if (j / 4).abs_diff(i / 4) + (j % 4).abs_diff(i % 4) <= 1 {
            *board ^= 1 << j
        }
    }
}
#[derive(Clone)]
struct Game {
    live: Option<live::Round>,
    arcade: arcade::Board,
    tiles: [u8; 16],
    bits: u16,
    first: Option<usize>,
    hide: Option<(Instant, u16)>,
    turns: u32,
    watch: desk::Watch,
    hover: i32,
}
impl Game {
    fn new(k: usize) -> Self {
        let mut g = Self {
            watch: Default::default(),
            hover: -1,
            live: matches!(k, 9 | 10).then(live::Round::new),
            arcade: arcade::Board::new(k),
            tiles: std::array::from_fn(|n| n as u8 / 2),
            bits: 0,
            first: None,
            hide: None,
            turns: 0,
        };
        if !matches!(k, 4 | 5) {
            return g;
        }
        let mut entropy = [0u8; 16];
        let _ = getrandom::fill(&mut entropy);
        for i in (1..16).rev() {
            g.tiles.swap(i, entropy[i] as usize % (i + 1));
        }
        if k == 4 {
            for i in 0..16 {
                if entropy[i] & 1 != 0 {
                    flip(&mut g.bits, i)
                }
            }
            if g.bits == 0 {
                flip(&mut g.bits, 5)
            }
        }
        g
    }
    fn won(&self, k: usize) -> bool {
        if k == 4 {
            self.bits == 0
        } else {
            self.bits == u16::MAX && self.hide.is_none()
        }
    }
    fn tap(&mut self, k: usize, i: usize) {
        if i >= 16 || self.won(k) || self.hide.is_some() {
            return;
        }
        if k == 4 {
            self.turns += 1;
            flip(&mut self.bits, i);
            return;
        }
        if self.bits & (1 << i) != 0 {
            return;
        }
        self.bits |= 1 << i;
        if let Some(old) = self.first.take() {
            self.turns += 1;
            if self.tiles[i] != self.tiles[old] {
                self.hide = Some((Instant::now() + Duration::from_millis(680), (1 << i) | (1 << old)));
            }
        } else {
            self.first = Some(i)
        }
    }
}
unsafe fn text(dc: HDC, x: i32, y: i32, width: i32, height: i32, t: &str, sz: i32, c: u32, bold: bool, center: bool) {
    let font = suite::weighted_font(sz, false, if bold { 600 } else { 400 });
    let old = SelectObject(dc, font.into());
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, COLORREF(c));
    let mut r = RECT { left: x, top: y, right: x + width, bottom: y + height };
    suite::draw_label(dc, t, &mut r, DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS | if center { DT_CENTER } else { DT_LEFT });
    SelectObject(dc, old);
}
unsafe fn tile(dc: HDC, x: i32, y: i32, w: i32, h: i32, r: i32, color: u32) {
    let old = SelectObject(dc, GetStockObject(DC_BRUSH));
    let pen = SelectObject(dc, GetStockObject(NULL_PEN));
    SetDCBrushColor(dc, COLORREF(color));
    let _ = RoundRect(dc, x, y, x + w, y + h, r * 2, r * 2);
    SelectObject(dc, pen);
    SelectObject(dc, old);
}
const HOVER: u32 = 0x504641;
fn hover(k: usize, x: i32, y: i32) -> i32 {
    if x < 0 || y < 0 || x >= width(k) || y >= height(k) {
        return -1;
    }
    match k {
        4..=10 if y < 40 && x >= 190 => 100,
        4 | 5 if (24..248).contains(&x) && (46..242).contains(&y) && (x - 24) % 56 < 50 && (y - 46) % 49 < 43 => (y - 46) / 49 * 4 + (x - 24) / 56,
        6..=8 => arcade::hit(k, x, y),
        12 if (5..41).contains(&x) && (6..122).contains(&y) && (y - 6) % 40 < 36 => (y - 6) / 40,
        2 if (97..139).contains(&y) && (53..215).contains(&x) && (x - 53) % 60 < 42 => (x - 53) / 60,
        14 if (94..128).contains(&y) && (18..250).contains(&x) && (x - 18) % 120 < 112 => (x - 18) / 120,
        _ => -1,
    }
}
const W: i32 = 268;
fn height(i: usize) -> i32 {
    [144, 166, 156, 150, 294, 294, 294, 294, 294, 294, 294, 96, 128, 274, 146, 234, 116][i]
}
unsafe fn paint(dc: HDC, k: usize, g: &Game, hist: &[[f32; 2]; 32], phase: f32) {
    let h = height(k);
    if k == 11 {
        return fill(dc, 0, 0, width(k), h, 0);
    }
    if k == 12 {
        return desk::rail(dc, g.hover);
    }
    fill(dc, 0, 0, W, h, 0x181514);
    if k == 13 {
        return desk::calendar(dc, GetLocalTime());
    }
    if k == 14 {
        return g.watch.draw(dc, g.hover);
    }
    if k == 15 {
        return studio::dashboard(dc);
    }
    let d = crate::pillar::DATA.lock().unwrap().clone();
    let accent = d.accent.unwrap_or(0xffc695);
    let accent = if accent & 255 < 90 && (accent >> 8) & 255 < 90 && (accent >> 16) & 255 < 90 { 0xead9cc } else { accent };

    let line = |y, t: &str, s, c, b| text(dc, 18, y, W - 36, s + 6, t, s, c, b, false);
    let time = GetLocalTime();
    if k == COUNT {
        tile(dc, 18, 18, 38, 38, 12, SUB);
        desk::icon(dc, crate::ui::g::HOME, 37, 37, 18, accent);
        text(dc, 68, 18, W - 86, 42, "Welcome back", 24, INK, true, false);
        let date = smooth_core::date::Date::of(util::local_now());
        let subtitle = format!("{}  ·  {:02}:{:02}", date.key(), time.wHour, time.wMinute);
        line(67, &subtitle, 13, DIM, false);
        tile(dc, 18, 95, 232, 3, 2, SUB);
        if phase > 0.0 {
            tile(dc, 18, 95, (232. * phase) as i32, 3, 2, accent);
        }
        return;
    }
    tile(dc, 18, 20, 6, 6, 3, accent);
    text(dc, 31, 13, 155, 20, TITLES[k], 12, DIM, true, false);
    if k >= 4 {
        tile(dc, 192, 10, 64, 26, 12, if g.hover == 100 { HOVER } else { SUB });
        text(dc, 195, 10, 58, 26, if k >= 6 { "Restart" } else { "Shuffle" }, 12, accent, true, true);
    } else {
        for a in 0..3 {
            tile(dc, 229 + a * 6, 22, 3, 3, 1, 0x77706c);
        }
    }
    if let Some(r) = &g.live {
        return r.draw(dc, k);
    }
    if k >= 6 {
        return g.arcade.draw(dc, k, g.hover);
    }
    match k {
        0 => {
            let day = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"][time.wDayOfWeek as usize];
            let month = ["", "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][time.wMonth as usize];
            let hours = smooth_core::date::clock(time.wHour as i64 * 60 + time.wMinute as i64, d.h24);
            let (digits, period) = hours.split_once(' ').unwrap_or((&hours, ""));
            line(32, digits, 43, INK, true);
            if !period.is_empty() {
                let font = SelectObject(dc, suite::weighted_font(43, false, 600).into());
                let mut size = SIZE::default();
                let _ = GetTextExtentPoint32W(dc, &digits.encode_utf16().collect::<Vec<_>>(), &mut size);
                SelectObject(dc, font);
                text(dc, 26 + size.cx, 55, 52, 22, period, 14, accent, true, false);
            }
            line(86, &format!("{day}, {} {month}", time.wDay), 15, DIM, false);
            let pct = (time.wHour as i32 * 60 + time.wMinute as i32) * 232 / 1440;
            tile(dc, 18, 120, 232, 5, 2, SUB);
            tile(dc, 18, 120, pct.max(2), 5, 2, accent);
        }
        1 => {
            let [cpu, ram, down, up] = *suite::STATS.lock().unwrap();
            for (i, (name, value, color)) in [("CPU", cpu, accent), ("RAM", ram, MINT)].into_iter().enumerate() {
                let x = 18 + i as i32 * 122;
                text(dc, x, 39, 116, 28, &format!("{name}  {:.0}%", value), 16, color, true, false);
                for j in 0..32 {
                    let bar = (hist[j][i] * 0.4).round().clamp(2., 40.) as i32;
                    fill(dc, x + 3 * j as i32, 114 - bar, 2, bar, color);
                }
            }
            line(127, &format!("↓ {}     ↑ {}", crate::views::bar::speed(down as f64), crate::views::bar::speed(up as f64)), 13, DIM, false);
        }
        2 => {
            if let Some(t) = &d.track {
                line(37, &t.title, 19, INK, true);
                line(66, &t.artist, 13, DIM, false);
                use crate::ui::g;
                for (x, ch) in [(74, g::PREV), (134, if t.playing { g::PAUSE } else { g::PLAY }), (194, g::NEXT)] {
                    tile(
                        dc,
                        x - 21,
                        97,
                        42,
                        42,
                        21,
                        if g.hover == (x - 74) / 60 {
                            if x == 134 {
                                INK
                            } else {
                                HOVER
                            }
                        } else if x == 134 {
                            MINT
                        } else {
                            SUB
                        },
                    );
                    desk::icon(dc, ch, x, 118, 16, if x == 134 { SUB } else { INK });
                }
            } else {
                tile(dc, 18, 62, 48, 48, 15, SUB);
                desk::icon(dc, crate::ui::g::HEADPHONES, 42, 86, 23, accent);
                text(dc, 79, 60, 174, 26, "Nothing playing", 17, INK, true, false);
                text(dc, 79, 88, 174, 22, "Start a song or video", 13, DIM, false, false);
            }
        }
        3 => {
            if d.todos.is_empty() {
                tile(dc, 18, 59, 48, 48, 24, SUB);
                desk::icon(dc, crate::ui::g::CHECK, 42, 83, 23, MINT);
                text(dc, 79, 57, 174, 26, "All caught up", 18, INK, true, false);
                text(dc, 79, 85, 174, 22, "Open Smooth Notes", 13, DIM, false, false);
            }
            for (n, (_, t)) in d.todos.iter().take(3).enumerate() {
                let y = n as i32 * 31 + 43;
                tile(dc, 18, y + 5, 11, 11, 5, MINT);
                tile(dc, 20, y + 7, 7, 7, 3, SUB);
                text(dc, 37, y, 206, 21, t, 14, INK, false, false);
            }
        }
        _ => {
            for i in 0..16 {
                let x = 24 + (i % 4) as i32 * 56;
                let y = 46 + (i / 4) as i32 * 49;
                let on = g.bits & (1 << i) != 0;
                tile(
                    dc,
                    x,
                    y,
                    50,
                    43,
                    9,
                    if on {
                        if k == 4 {
                            accent
                        } else {
                            MINT
                        }
                    } else if g.hover == i as i32 {
                        HOVER
                    } else {
                        SUB
                    },
                );
                if k == 5 && on {
                    text(dc, x, y, 50, 43, &((b'A' + g.tiles[i]) as char).to_string(), 20, 0x201611, true, true);
                }
            }
            line(
                250,
                &if g.won(k) {
                    format!("Solved in {} moves!", g.turns)
                } else if k == 4 {
                    format!("{} moves   ·   Turn all lights off", g.turns)
                } else {
                    format!("{} turns   ·   Find matching pairs", g.turns)
                },
                13,
                DIM,
                false,
            );
        }
    }
}
struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}
struct Card {
    hw: Window,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    k: usize,
    game: Game,
    guides: u8,
    shine: f32,
    pointer_x: i32,
    dirty: bool,
}
impl Card {
    unsafe fn new(k: usize, x: i32, y: i32, scale: f32) -> Option<Self> {
        let w = (width(k) as f32 * scale) as i32;
        let h = (height(k) as f32 * scale) as i32;
        let hw = Window(CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TOOLWINDOW, suite::window_class(), w!("Smooth Canvas"), WS_POPUP, x, y, w, h, None, None, None, None).ok()?);
        Some(Self { hw, x, y, w, h, k, game: Game::new(k), guides: 0, shine: 0., pointer_x: -1, dirty: true })
    }
    unsafe fn draw(&mut self, buf: &mut IslandBuffer, hist: &[[f32; 2]; 32], phase: f32, glass: Option<(u8, u8)>) {
        let (w, h) = (self.w, self.h);
        let dc = buf.dc;
        let direct = self.k == 11 && buf.stride() == w as usize;
        let stride = buf.stride();
        let pixels = if direct {
            let pixels = buf.raw();
            pixels.fill([0; 4]);
            pixels
        } else {
            let old = SaveDC(dc);
            SetMapMode(dc, MM_ANISOTROPIC);
            let _ = SetWindowExtEx(dc, width(self.k), height(self.k), None);
            let _ = SetViewportExtEx(dc, w * 2, h * 2, None);
            paint(dc, self.k, &self.game, hist, phase);
            if EDIT.load(Relaxed) && self.k < COUNT && !(self.k == 11 && suite::snapshot().weekday_center) {
                studio::overlay(dc, self.k, self.guides);
            }
            let _ = RestoreDC(dc, old);
            let _ = GdiFlush();
            buf.resolve(w, h)
        };
        if self.k == 11 {
            let cfg = suite::snapshot();
            weekday::render(pixels, stride, w as _, h as _, GetLocalTime().wDayOfWeek as usize, cfg.weekday_style, cfg.weekday_spacing, glass);
            if !direct {
                // A transparent gap between letters should still accept a Studio drag.
                for row in pixels.chunks_exact_mut(stride).take(h as usize) {
                    for p in &mut row[..w as usize] {
                        p[3] = p[3].max(1);
                    }
                }
            }
        } else if let Some((style, opacity)) = glass.or((self.k == COUNT).then_some((0, 68))) {
            let cfg = suite::snapshot();
            let pt = cursor();
            suite::glass_surface(
                pixels,
                w as _,
                h as _,
                stride,
                style,
                opacity,
                false,
                cfg.liquid,
                (self.x, self.y),
                if cfg.reduced || self.pointer_x < 0 { (-1, -1) } else { (self.pointer_x, pt.y - self.y) },
            );
        } else {
            suite::round_island(pixels, w as _, h as _, stride);
        }
        let _ = UpdateLayeredWindow(
            self.hw.0,
            None,
            Some(&POINT { x: self.x, y: self.y }),
            Some(&SIZE { cx: w, cy: h }),
            Some(dc),
            Some(&POINT::default()),
            COLORREF(0),
            Some(&BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: (244. + 11. * self.shine).round() as u8, AlphaFormat: AC_SRC_ALPHA as u8 }),
            ULW_ALPHA,
        );
        if !IsWindowVisible(self.hw.0).as_bool() {
            if self.k == COUNT {
                let _ = SetWindowPos(self.hw.0, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
            } else {
                suite::ensure_desktop_layer(self.hw.0);
            }
        }
        self.dirty = false;
    }
    unsafe fn click(&mut self, x: i32, y: i32, link: &crate::jobs::Link) {
        let (x, y) = (x * width(self.k) / self.w, y * height(self.k) / self.h);
        match self.k {
            1 => link.send(crate::jobs::Msg::Pillar(crate::pillar::Action::DockApp("smooth:tasks".into()))),
            2 => {
                use crate::pillar::Action::*;
                link.send(crate::jobs::Msg::Pillar(if (97..139).contains(&y) && (53..95).contains(&x) {
                    Prev
                } else if (97..139).contains(&y) && (173..215).contains(&x) {
                    Next
                } else {
                    Play
                }))
            }
            3 => crate::extras::notes(),
            12 => {
                use crate::state::Session;
                let action = match hover(12, x, y) {
                    0 => Some(Session::Lock),
                    1 => Some(Session::Restart),
                    2 => Some(Session::ShutDown),
                    _ => None,
                };
                if let Some(action) = action {
                    let at = cursor();
                    link.send(crate::jobs::Msg::CanvasPower(action, at.x, at.y));
                }
            }
            14 => {
                self.game.watch.tap(x, y);
                self.dirty = true;
            }
            4..=10 => {
                if y < 40 && x >= 190 {
                    if let Some(r) = &mut self.game.live {
                        r.reset();
                    } else {
                        self.game = Game::new(self.k)
                    }
                } else if let Some(r) = &mut self.game.live {
                    r.click(self.k, x, y);
                } else if self.k >= 6 {
                    self.game.arcade.tap(self.k, x, y);
                } else if (24..248).contains(&x) && (46..242).contains(&y) && (x - 24) % 56 < 50 && (y - 46) % 49 < 43 {
                    self.game.tap(self.k, ((y - 46) / 49 * 4 + (x - 24) / 56) as usize);
                }
                self.dirty = true;
            }
            _ => {}
        }
    }
}

fn distance(a: POINT, b: POINT) -> i32 {
    (a.x - b.x).abs() + (a.y - b.y).abs()
}
fn snap_axis(pos: i32, len: i32, lo: i32, hi: i32, cross: i32, size: i32, peers: impl Iterator<Item = (i32, i32, i32, i32)>) -> i32 {
    let mut best = pos;
    let mut limit = 15;
    let mut offer = |v: i32| {
        let d = (pos - v).abs();
        if d < limit && v >= lo && v + len <= hi {
            best = v;
            limit = d;
        }
    };
    offer(lo);
    offer(hi - len);
    for (p, l, q, s) in peers {
        if q <= cross + size + 28 && cross <= q + s + 28 {
            for v in [p, p + l - len, p - len - 14, p + l + 14] {
                offer(v);
            }
        }
    }
    best
}
unsafe fn place(cards: &mut [Card], i: usize, mut x: i32, mut y: i32, a: RECT, snap: bool) {
    let c = &cards[i];
    if EDIT.load(Relaxed) && suite::snapshot().canvas_grid && GetAsyncKeyState(VK_SHIFT.0 as i32) >= 0 {
        x = ((x + 8).div_euclid(16)) * 16;
        y = ((y + 8).div_euclid(16)) * 16;
    }
    x = x.clamp(a.left, (a.right - c.w).max(a.left));
    y = y.clamp(a.top, (a.bottom - c.h).max(a.top));
    if snap && GetAsyncKeyState(VK_SHIFT.0 as i32) >= 0 {
        let others = cards.iter().filter(|p| p.k != c.k && p.k < COUNT);
        let sx = snap_axis(x, c.w, a.left, a.right, y, c.h, others.clone().map(|p| (p.x, p.w, p.y, p.h)));
        y = snap_axis(y, c.h, a.top, a.bottom, x, c.w, others.map(|p| (p.y, p.h, p.x, p.w)));
        x = sx;
    }
    let c = &mut cards[i];
    if (x, y) != (c.x, c.y) && SetWindowPos(c.hw.0, None, x, y, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER).is_ok() {
        c.x = x;
        c.y = y;
    }
}
#[test]
fn snap_targets() {
    let snap = |x, y| snap_axis(x, 200, 0, 1000, y, 150, std::iter::once((300, 200, 200, 180)));
    assert_eq!(snap(9, 0), 0);
    assert_eq!(snap(795, 100), 800);
    assert_eq!(snap(310, 390), 300);
    assert_eq!(snap(522, 200), 514);
    assert_eq!(snap(90, 200), 86);
    assert_eq!(snap(522, 500), 522);
}
unsafe fn cursor() -> POINT {
    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    pt
}
unsafe fn idle() -> u32 {
    let mut t = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as _, dwTime: 0 };
    if GetLastInputInfo(&mut t).as_bool() {
        (windows::Win32::System::SystemInformation::GetTickCount64() as u32).wrapping_sub(t.dwTime) / 1000
    } else {
        0
    }
}
fn fingerprint<T: std::hash::Hash + ?Sized>(v: &T) -> u64 {
    use std::hash::Hasher;
    let mut state = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut state);
    state.finish()
}
unsafe fn run(link: crate::jobs::Link) {
    let mut slot = suite::snapshot().canvas_layout;
    let (mut positions, mut sizes) = studio::read(slot);
    let mut resize: Option<f32> = None;
    let mut editing = false;
    let mut cards = Vec::<Card>::new();
    let mut scratch: Option<IslandBuffer> = None;
    let mut scratch_age = Instant::now();
    let mut games: [Game; COUNT - 4] = std::array::from_fn(|i| Game::new(i + 4));
    let mut hist = [[0.; 2]; 32];
    let mut date = (0, 0, 0, 0, 0);
    let mut prior: Option<(u64, u64, Option<u32>, bool)> = None;
    let mut dashboard = [0u64; 3];
    let mut last = Instant::now() - Duration::from_secs(2);
    let mut frame = Instant::now();
    let mut drag = None;
    let mut layout = None;
    let mut glass = None;
    let mut lettering = (0, 1);
    let mut boot = suite::snapshot().intro.then(Instant::now);
    let mut pointer = None;
    let mut edge = crate::extras::Magnet::default();
    let mut foreground = (0u32, String::new());
    let mut idle_check = Instant::now();
    let mut layer_check = Instant::now();
    loop {
        let cfg = suite::snapshot();
        let now = Instant::now();
        let desktop = wins::desktop_focused();
        let next = cfg.island_glass.then_some((cfg.glass_style, cfg.glass_opacity));
        if lettering != (cfg.weekday_style, cfg.weekday_spacing) {
            lettering = (cfg.weekday_style, cfg.weekday_spacing);
            for c in &mut cards {
                if c.k == 11 {
                    c.dirty = true;
                }
            }
        }
        if next != glass {
            glass = next;
            for c in &mut cards {
                c.dirty = true;
            }
        }
        let pt = cursor();
        if INTRO.swap(false, Relaxed) {
            boot = Some(now);
        }
        if editing && GetAsyncKeyState(VK_ESCAPE.0 as i32) < 0 {
            EDIT.store(false, Relaxed);
        }
        if editing != EDIT.load(Relaxed) {
            if drag.take().is_some() {
                let _ = ReleaseCapture();
            }
            editing = EDIT.load(Relaxed);
            for c in &mut cards {
                c.dirty = true;
            }
        }
        if slot != cfg.canvas_layout {
            slot = cfg.canvas_layout;
            (positions, sizes) = studio::read(slot);
            layout = None;
        }
        let reset = RESET.swap(false, Relaxed);
        if reset {
            positions = [[-1, -1]; COUNT];
            sizes = [0; COUNT];
            let _ = std::fs::remove_file(studio::path(slot));
        }
        let mut area = RECT::default();
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&mut area as *mut RECT).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        if area.right < 400 || area.bottom < 300 {
            std::thread::sleep(Duration::from_millis(500));
            continue;
        }
        let dt = now.saturating_duration_since(frame).as_secs_f32().min(0.05);
        frame = now;
        let rate = suite::motion_rate(&cfg);
        let intro = boot.is_some_and(|b| b.elapsed().as_secs_f32() * rate < 1.55);
        let enabled = if desktop || (editing || cfg.keep_desktop) && wins::desktop_visible(true) { cfg.canvas } else { 0 };
        let center = if cfg.weekday_center && enabled & (1 << 11) != 0 { Some((GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))) } else { None };
        let key = (enabled, center, cfg.canvas_size, cfg.designer, cfg.designer_color, cfg.liquid, area.left, area.right, area.bottom, area.top, intro);
        if reset || layout != Some(key) {
            if drag.is_some() {
                let _ = ReleaseCapture();
                drag = None;
            }
            for c in &cards {
                if (4..COUNT).contains(&c.k) {
                    games[c.k - 4] = c.game.clone();
                    if let Some(r) = &mut games[c.k - 4].live {
                        r.pause();
                    }
                }
            }
            cards.clear();
            scratch = None;
            layout = Some(key);
            let mut positions = positions;
            for k in 0..COUNT {
                if positions[k][0] >= 0 && (0..k).any(|j| enabled & (1 << j) != 0 && positions[j] == positions[k]) {
                    positions[k] = [-1, -1];
                }
            }
            let scale = [0.85, 1., 1.18][cfg.canvas_size.min(2) as usize];
            if let Some((sw, sh)) = center {
                let z = studio::scale(11, &sizes, scale);
                positions[11] = [(sw - (width(11) as f32 * z) as i32) / 2, (sh - (height(11) as f32 * z) as i32) / 2];
            }
            let mut x = area.right - 28 - (W as f32 * scale) as i32;
            let mut y = area.top + 64;
            for k in 0..=COUNT {
                if k == COUNT {
                    if !intro {
                        continue;
                    }
                } else if enabled & (1 << k) == 0 {
                    continue;
                }
                let base_scale = scale;
                let scale = studio::scale(k, &sizes, scale);
                let h = (height(k) as f32 * scale) as i32;
                let card_w = (width(k) as f32 * scale) as i32;
                let auto = k < COUNT && !matches!(k, 11 | 12) && positions[k][0] < 0;
                if auto {
                    loop {
                        if y + h > area.bottom - 12 && y > area.top + 64 {
                            if x - card_w - 14 < area.left {
                                break;
                            }
                            x -= card_w + 14;
                            y = area.top + 64;
                        }
                        let below = positions
                            .iter()
                            .enumerate()
                            .filter_map(|(j, &[px, py])| {
                                if px < 0 || enabled & (1 << j) == 0 || px >= x + card_w || px + (width(j) as f32 * studio::scale(j, &sizes, base_scale)) as i32 <= x {
                                    return None;
                                }
                                let bottom = py + (height(j) as f32 * studio::scale(j, &sizes, base_scale)) as i32;
                                (py < y + h && bottom > y).then_some(bottom + 14)
                            })
                            .max();
                        if let Some(next) = below {
                            y = next;
                        } else {
                            break;
                        }
                    }
                }
                let (px, py) = if k == COUNT {
                    ((area.right - (W as f32 * scale) as i32) / 2, area.top + 84)
                } else if positions[k][0] >= 0 {
                    (positions[k][0], positions[k][1])
                } else if k == 11 {
                    ((area.left + area.right - card_w) / 2, area.top + (area.bottom - area.top) / 4 - h / 2)
                } else if k == 12 {
                    (area.left + 30, area.bottom - h - 32)
                } else {
                    (x, y)
                };
                if let Some(mut c) = Card::new(k, px.clamp(area.left, (area.right - card_w).max(area.left)), py.clamp(area.top, (area.bottom - h).max(area.top)), scale) {
                    if (4..COUNT).contains(&k) {
                        c.game = games[k - 4].clone();
                    }
                    if k == 11 && center.is_some() {
                        let ex = GetWindowLongW(c.hw.0, GWL_EXSTYLE);
                        SetWindowLongW(c.hw.0, GWL_EXSTYLE, ex | WS_EX_TRANSPARENT.0 as i32);
                    }
                    cards.push(c)
                }
                if auto {
                    y += h + 14;
                }
            }
        }
        if now >= layer_check && drag.is_none() {
            for c in &cards {
                if c.k < COUNT && !c.dirty {
                    suite::ensure_desktop_layer(c.hw.0);
                }
            }
            layer_check = now + Duration::from_millis(180);
        }
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            if let Some(i) = cards.iter().position(|c| c.hw.0 == msg.hwnd && c.k < COUNT && !(c.k == 11 && cfg.weekday_center)) {
                let c = &cards[i];
                match msg.message {
                    WM_RBUTTONUP if editing => {
                        EDIT.store(false, Relaxed);
                    }
                    WM_LBUTTONDOWN => {
                        resize = (editing && msg.pt.x - c.x >= c.w - 26 && msg.pt.y - c.y >= c.h - 26).then_some(c.w as f32 / width(c.k) as f32);
                        SetCapture(msg.hwnd);
                        drag = Some((i, msg.pt.x - c.x, msg.pt.y - c.y, msg.pt, false));
                    }
                    WM_MOUSEMOVE | WM_LBUTTONUP => {
                        if let Some((held, dx, dy, start, ref mut moved)) = drag {
                            if held == i {
                                *moved |= distance(start, msg.pt) > 5;
                                if msg.message == WM_LBUTTONUP {
                                    if *moved {
                                        if editing || !cfg.canvas_lock {
                                            if let Some(initial) = resize {
                                                let k = cards[i].k;
                                                sizes[k] = studio::resize(&mut cards[i], msg.pt, start, initial, area);
                                            } else {
                                                place(&mut cards, i, msg.pt.x - dx, msg.pt.y - dy, area, cfg.canvas_snap);
                                            }
                                            let c = &cards[i];
                                            positions[c.k] = [c.x, c.y];
                                            studio::save(slot, &positions, &sizes);
                                        }
                                    } else if !editing {
                                        let c = &mut cards[i];
                                        let _ = ReleaseCapture();
                                        c.click(msg.pt.x - c.x, msg.pt.y - c.y, &link)
                                    }
                                    drag = None;
                                    let _ = ReleaseCapture();
                                }
                            }
                        }
                    }
                    WM_CAPTURECHANGED if GetCapture() != msg.hwnd => drag = None,
                    _ => {}
                }
            }
            DispatchMessageW(&msg);
        }
        if let Some((i, dx, dy, start, ref mut moved)) = drag {
            *moved |= distance(start, pt) > 5;
            if *moved && (editing || !cfg.canvas_lock) {
                if let Some(initial) = resize {
                    studio::resize(&mut cards[i], pt, start, initial, area);
                } else {
                    place(&mut cards, i, pt.x - dx, pt.y - dy, area, cfg.canvas_snap);
                }
            }
        }
        if last.elapsed() >= Duration::from_secs(1) {
            last = now;
            let t = GetLocalTime();
            let stamp = (t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute);
            hist.rotate_left(1);
            let stats = *suite::STATS.lock().unwrap();
            hist[31] = [stats[0], stats[1]];
            let data = crate::pillar::DATA.lock().unwrap().clone();
            // Retain only the visible text fingerprints, never album art or notifications.
            let media = data.track.as_ref().map(|t| (t.playing, &t.title, &t.artist));
            let next = (fingerprint(&media), fingerprint(&data.todos[..data.todos.len().min(3)]), data.accent, data.h24);
            let media_changed = prior.is_none_or(|old| old.0 != next.0);
            let tasks_changed = prior.is_none_or(|old| old.1 != next.1);
            let color_changed = prior.is_none_or(|old| old.2 != next.2);
            let clock_changed = stamp != date || prior.is_none_or(|old| old.3 != next.3);
            prior = Some(next);
            let mut values = [0u64; 3];
            if enabled & 0x8000 != 0 {
                for (value, id) in values.iter_mut().zip(cfg.designer) {
                    *value = match id {
                        0 => fingerprint(&(stamp, data.h24)),
                        1 => stats[0].round() as u64,
                        2 => stats[1].round() as u64,
                        3 => fingerprint(&(stats[2].to_bits(), stats[3].to_bits())),
                        4 => next.0,
                        5 => next.1,
                        6 => fingerprint(&(data.muted, data.volume.to_bits())),
                        _ => fingerprint(&data.battery),
                    };
                }
            }
            let dashboard_changed = values != dashboard;
            dashboard = values;
            for c in &mut cards {
                if c.k == 1
                    || (c.k == 15 && dashboard_changed)
                    || (c.k == 2 && media_changed)
                    || (c.k == 3 && tasks_changed)
                    || (color_changed && c.k < 11)
                    || c.game.arcade.running()
                    || c.game.watch.start.is_some()
                    || (c.k == 0 && clock_changed)
                    || (matches!(c.k, 11 | 13) && (stamp.0, stamp.1, stamp.2) != (date.0, date.1, date.2))
                {
                    c.dirty = true;
                }
            }
            date = stamp;
        }
        if scratch.is_some() && scratch_age.elapsed() > Duration::from_secs(3) {
            scratch = None;
        }
        let aligned = if editing { drag.filter(|d| d.4).map(|d| (d.0, studio::guides(&cards[d.0], &cards, area))) } else { None };
        let mut playing = false;
        for (i, c) in cards.iter_mut().enumerate() {
            let guides = aligned.filter(|v| v.0 == i).map_or(0, |v| v.1);
            if c.guides != guides {
                c.guides = guides;
                c.dirty = true;
            }
            let over = drag.is_none() && pt.x >= c.x && pt.y >= c.y && pt.x < c.x + c.w && pt.y < c.y + c.h && WindowFromPoint(pt) == c.hw.0;
            let light = if over { 1. } else { 0. };
            if c.k != 11 && (c.shine - light).abs() > 0.02 {
                c.shine += (light - c.shine) * suite::ease(&cfg, dt, 23.);
                c.dirty = true;
                playing = true;
            }
            let mx = if over { pt.x - c.x } else { -1 };
            if (mx < 0) != (c.pointer_x < 0) || (mx - c.pointer_x).abs() > 5 {
                c.pointer_x = mx;
                c.dirty |= glass.is_some() && cfg.liquid > 0 && !cfg.reduced && c.k != 11;
            }
            let target = if over { hover(c.k, (pt.x - c.x) * width(c.k) / c.w, (pt.y - c.y) * height(c.k) / c.h) } else { -1 };
            if c.game.hover != target {
                c.game.hover = target;
                c.dirty = true;
            }
            if let Some(r) = &mut c.game.live {
                if editing && r.running() {
                    r.pause();
                    c.dirty = true;
                }
                if drag.is_some_and(|d| d.0 == i && d.4) && r.running() {
                    r.pause();
                    c.dirty = true;
                }
                c.dirty |= r.tick(c.k, now, (pt.x - c.x) * W / c.w, (pt.y - c.y) * height(c.k) / c.h);
                playing |= r.running();
            }
            if let Some((until, bits)) = c.game.hide {
                if now >= until {
                    c.game.bits &= !bits;
                    c.game.hide = None;
                    c.dirty = true;
                }
            }
            if c.dirty || c.k == COUNT {
                // The OS retains the submitted pixels. Reuse one DIB across card sizes.
                let mut temp = None;
                let buf = if matches!(c.k, 11 | 12) {
                    &mut temp
                } else {
                    scratch_age = now;
                    &mut scratch
                };
                if buf.as_ref().is_none_or(|b| !b.fits_canvas(c.w, c.h)) {
                    let step = if matches!(c.k, 11 | 12) { 1 } else { 32 };
                    let round = |v: i32| (v + step - 1) / step * step;
                    let width = round(c.w).max(buf.as_ref().map_or(0, |b| b.stride() as i32 / 2));
                    *buf = if c.k == 11 && !editing { IslandBuffer::new(c.w, c.h) } else { IslandBuffer::new(width * 2, round(c.h) * 2) };
                }
                let Some(buf) = buf.as_mut() else { continue };
                c.draw(buf, &hist, boot.map_or(0., |b| if cfg.reduced { 1. } else { (b.elapsed().as_secs_f32() * rate / 1.4).min(1.) }), glass);
            }
        }
        let mut mode = if desktop || cfg.pointer_apps { cfg.pointer_fx } else { 0 };
        if !desktop && !cfg.pointer_profiles.is_empty() {
            let pid = wins::pid(GetForegroundWindow());
            if pid != foreground.0 {
                foreground = (pid, util::process_path(pid).unwrap_or_default().to_lowercase());
            }
            if let Some(v) = cfg.pointer_profiles.get(&foreground.1) {
                mode = *v;
            }
        }
        let fx = mode != 0;
        if fx {
            if pointer.is_none() {
                pointer = Trail::new()
            }
            if let Some(p) = &mut pointer {
                p.tick(pt, mode);
            }
        } else {
            pointer = None;
        }
        if cfg.snap_edges {
            edge.poll(pt)
        } else {
            edge = Default::default();
        }
        let auto = now >= idle_check && desktop && cfg.rest_minutes > 0 && idle() >= cfg.rest_minutes as u32 * 60;
        if REST.swap(false, Relaxed) || auto {
            pointer = None;
            for c in &cards {
                if (4..COUNT).contains(&c.k) {
                    games[c.k - 4] = c.game.clone();
                    if let Some(r) = &mut games[c.k - 4].live {
                        r.pause();
                    }
                }
            }
            if drag.take().is_some() {
                let _ = ReleaseCapture();
            }
            cards.clear();
            layout = None;
            scratch = None;
            rest();
            idle_check = Instant::now() + Duration::from_secs(10);
        }
        let delay = if playing || fx || drag.is_some() || intro {
            16
        } else if cfg.snap_edges {
            32
        } else if enabled != 0 {
            48
        } else {
            220
        };
        let _ = MsgWaitForMultipleObjectsEx(None, delay, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
    }
}
struct Trail {
    hw: Window,
    buf: IslandBuffer,
    path: [POINT; 9],
    dirty: usize,
    down: bool,
    pulse: f32,
    mode: u8,
}
impl Trail {
    unsafe fn new() -> Option<Self> {
        let hw = Window(
            CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT, suite::window_class(), w!("Smooth Cursor"), WS_POPUP, 0, 0, 160, 160, None, None, None, None)
                .ok()?,
        );
        Some(Self { hw, buf: IslandBuffer::new(160, 160)?, path: [cursor(); 9], dirty: 10, down: false, pulse: 0., mode: 0 })
    }
    unsafe fn tick(&mut self, pt: POINT, mode: u8) {
        let down = GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0;
        if down && !self.down {
            self.pulse = 1.;
        }
        self.down = down;
        if self.pulse > 0. {
            self.pulse = (self.pulse - 0.07).max(0.);
            self.dirty = 2;
        }
        if self.path[0] != pt || self.mode != mode {
            self.mode = mode;
            self.dirty = 10;
        }
        if self.dirty == 0 {
            return;
        }
        self.dirty -= 1;
        self.path.rotate_right(1);
        self.path[0] = pt;
        let dc = self.buf.dc;
        let px = self.buf.raw();
        px.fill([0; 4]);
        let col = crate::pillar::DATA.lock().unwrap().accent.unwrap_or(0xfac171);
        for (i, p) in self.path.iter().enumerate().rev() {
            if mode == 1 && i > 0 {
                continue;
            }
            let (cx, cy) = (80 + p.x - pt.x, 80 + p.y - pt.y);
            for y in (cy - 20).max(0)..(cy + 21).min(160) {
                for x in (cx - 20).max(0)..(cx + 21).min(160) {
                    let d = ((x - cx) as f32).hypot((y - cy) as f32);
                    let a = if i == 0 { (1.6 - (d - (16. - self.pulse * 7.)).abs()).clamp(0., 1.) * 0.82 } else { (6. - i as f32 * 0.48 - d).clamp(0., 1.) * (9 - i) as f32 * 0.065 };
                    if a > 0. {
                        px[(y * 160 + x) as usize] = [(a * ((col >> 16) & 255) as f32) as u8, (a * ((col >> 8) & 255) as f32) as u8, (a * (col & 255) as f32) as u8, (255. * a) as u8];
                    }
                }
            }
        }
        let _ = UpdateLayeredWindow(
            self.hw.0,
            None,
            Some(&POINT { x: pt.x - 80, y: pt.y - 80 }),
            Some(&SIZE { cx: 160, cy: 160 }),
            Some(dc),
            Some(&POINT::default()),
            COLORREF(0),
            Some(&BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 }),
            ULW_ALPHA,
        );
        let _ = SetWindowPos(self.hw.0, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}
unsafe fn rest() {
    let (width, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
    let Ok(raw) = CreateWindowExW(WS_EX_TOOLWINDOW, suite::window_class(), w!("Smooth Lock"), WS_POPUP, 0, 0, width, h, None, None, None, None) else { return };
    let _holder = Window(raw);
    let _ = ShowWindow(raw, SW_SHOW);
    let _ = SetForegroundWindow(raw);
    let dc = GetDC(Some(raw));
    let origin = cursor();
    let start = Instant::now();
    let backdrop = crate::studio::Canvas::new(dc, width, h);
    let mut msg = MSG::default();
    'outer: while GetForegroundWindow() == raw {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            if matches!(msg.message, WM_KEYDOWN | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_SYSKEYDOWN) || msg.message == WM_APP + 1 {
                break 'outer;
            }
            DispatchMessageW(&msg);
        }
        let p = cursor();
        if (p.x - origin.x).abs() + (p.y - origin.y).abs() > 10 {
            break;
        }
        let sec = start.elapsed().as_secs_f32();
        let now = GetLocalTime();
        if let Some(b) = backdrop.as_ref() {
            let d = b.0;
            fill(d, 0, 0, width, h, 0x100c0b);
            let pulse = crate::stars::pulse();
            for i in 1..128 {
                let x = (i * 947 + (sec * (2. + (i % 9) as f32)) as i32) % width;
                let y = (i * 331 + (pulse * 12. * (i as f32).sin()) as i32).rem_euclid(h);
                let v = (100. + 70. * pulse + 70. * (sec * 0.6 + i as f32).sin()) as u32;
                fill(d, x, y, 2, 2, v * 0x10101);
            }
            let y = h / 2 - 90 + (sec * 0.18).sin().mul_add(18., 0.) as i32;
            text(d, 0, y, width, 106, &format!("{:02}:{:02}", now.wHour, now.wMinute), 86, INK, true, true);
            let data = crate::pillar::DATA.lock().unwrap().clone();
            if let Some(t) = &data.track {
                text(d, 0, y + 118, width, 32, &format!("{}  ·  {}", t.title, t.artist), 18, MINT, false, true);
            }
            text(d, 0, h - 70, width, 24, "Move the mouse or press any key to return", 14, DIM, false, true);
            let _ = BitBlt(dc, 0, 0, width, h, Some(d), 0, 0, SRCCOPY);
        }
        std::thread::sleep(Duration::from_millis(67));
    }
    drop(backdrop);
    ReleaseDC(Some(raw), dc);
}
#[test]
fn control_bounds() {
    for i in 0..3 {
        assert_eq!(hover(12, 23, 24 + i * 40), i);
        assert_eq!(hover(12, 23, 44 + i * 40), -1);
    }
    assert_eq!(hover(12, 4, 128), -1);
    assert_eq!(hover(7, 134, 70), 3);
    assert_eq!(hover(14, 134, 100), -1);
}
#[test]
fn widget_render() {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        for (factor, prefix) in [(1.0, "canvas"), (0.75, "small")] {
            for k in 0..=COUNT {
                let h = (height(k) as f32 * factor) as i32;
                let w = (width(k) as f32 * factor) as i32;
                let mut buf = IslandBuffer::new(w * 2, h * 2).unwrap();
                let d = buf.dc;
                let old = SaveDC(d);
                SetMapMode(d, MM_ANISOTROPIC);
                let _ = SetWindowExtEx(d, width(k), height(k), None);
                let _ = SetViewportExtEx(d, w * 2, h * 2, None);
                paint(d, k, &Game::new(k), &std::array::from_fn(|i| [(i * 13 % 70) as f32, 43.]), 0.7);
                let _ = RestoreDC(d, old);
                let _ = GdiFlush();
                let data = buf.resolve(w, h);
                let stride = 2 * w as usize;
                if k == 11 {
                    weekday::render(data, stride, w as _, h as _, GetLocalTime().wDayOfWeek as usize, 0, 1, Some((0, 45)));
                } else {
                    suite::glass_surface(data, w as usize, h as usize, stride, 0, 45, false, 2, (0, 0), (-1, -1));
                }
                assert_eq!(data[0], [0; 4]);
                assert!(data.iter().any(|px| px[3] > 0 && px[3] < 255));
                if let Some(dir) = std::env::var_os("SMOOTH_TEST_IMAGES") {
                    let bgra = data.chunks_exact(stride).take(h as usize).flat_map(|r| r[..w as usize].iter().flatten().copied()).collect();
                    let p = smooth_platform::image::Pixels { w: w as u32, h: h as u32, bgra };
                    smooth_platform::image::save_png(&std::path::PathBuf::from(dir).join(format!("{prefix}-{k}.png")), &p).unwrap();
                }
            }
        }
    }
}
#[test]
fn puzzles() {
    for i in 0..16 {
        let mut b = 0;
        flip(&mut b, i);
        assert!(b.count_ones() >= 3);
        flip(&mut b, i);
        assert_eq!(b, 0);
    }
    let mut g = Game::new(5);
    for n in 0..8 {
        for i in 0..16 {
            if g.tiles[i] == n {
                g.tap(5, i)
            }
        }
    }
    assert!(g.won(5));
    assert_eq!(g.turns, 8);
}
