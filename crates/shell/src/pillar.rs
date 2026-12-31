//! Native Smooth Suite adaptation of warpirate/PILLAR (MIT).
//! Pill.tsx, animations.ts and themeTokens.ts at 4017de9ee1c83d156952771a9f685175bbb27e9f.
use crate::{
    state::{Act, Page, Quick, State, What},
    suite::{fill, label},
};
use smooth_platform::{audio, media, util};
use std::{
    collections::VecDeque,
    sync::{Arc, LazyLock, Mutex},
};
use windows::Win32::{Foundation::*, Graphics::Gdi::*};
pub const LICENSE: &str = include_str!("../../../third-party/pillar/LICENSE");

#[derive(Clone, Default)]
pub struct Data {
    pub accent: Option<u32>,
    pub timer: Option<crate::state::Timer>,
    pub track: Option<media::Track>,
    pub battery: Option<u8>,
    pub discord: Option<(isize, String)>,
    pub discord_mic: bool,
    pub mic: String,
    pub devices: std::collections::BTreeSet<String>,
    pub volume: f32,
    pub muted: bool,
    pub counts: [usize; 2],
    pub notes: Vec<(u32, String, String)>,
    pub todos: Vec<(usize, String)>,
    pub h24: bool,
    pub focus: i64,
}
pub static DATA: LazyLock<Mutex<Arc<Data>>> = LazyLock::new(Default::default);
pub fn sync(s: &State) {
    let data = Data {
        accent: Some(island_accent(if s.cfg.suite.palette_sync { s.pal.accent } else { crate::desktools::palette(s.pal, &s.cfg.look.component[2]).accent })),
        timer: s.timer.clone(),
        track: s.track.clone(),
        battery: s.battery.as_ref().map(|b| b.percent),
        discord: s.wins.iter().find(|w| w.exe.to_lowercase().ends_with("\\discord.exe")).map(|w| (w.hwnd, w.title.clone())),
        discord_mic: s.in_use.microphone.iter().any(|v| v.to_lowercase().contains("discord")),
        mic: s.in_use.microphone.first().map(|p| p.rsplit('\\').next().unwrap_or(p).to_string()).unwrap_or_default(),
        devices: s.net.devices.iter().filter(|d| d.connected).map(|d| d.name.clone()).chain(s.sound.devices.iter().map(|d| d.name.clone())).collect(),
        volume: s.sound.volume,
        muted: s.sound.muted,
        h24: s.h24(),
        focus: s.cfg.home.focus_minutes,
        counts: [s.notes.iter().filter(|n| !s.cfg.alerts.muted.contains(&n.aumid)).count(), s.todos.iter().filter(|t| !t.done).count()],
        notes: s.notes.iter().filter(|n| !s.cfg.alerts.muted.contains(&n.aumid)).take(5).map(|n| (n.id, n.app.clone(), n.title.clone())).collect(),
        todos: s.todos.iter().enumerate().filter(|(_, t)| !t.done).take(5).map(|(i, t)| (i, t.text.clone())).collect(),
    };
    *DATA.lock().unwrap() = Arc::new(data);
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Shots,
    Seek(u16),
    RecordPause,
    RecordStop,
    Video,
    Discord,
    Binding(bool),
    Lyrics,
    Transfers,
    DockRecord(bool),
    DockApp(String),
    Shortcut(String),
    Customize,
    Launchers(usize),
    Tab(usize),
    Reorder(usize, usize),
    Clock(usize, bool),
    Close,
    Timer(i64),
    Pause,
    Stop,
    Focus,
    Play,
    Prev,
    Next,
    Volume(i32),
    Mute,
    Mixer,
    Settings,
    Notes,
    Note(u32),
    Tasks,
    Done(usize, String),
    Capture,
}
use Action::*;
pub fn dispatch(app: &mut crate::app::App, a: Action) {
    let act = match a {
        Reorder(from, to) => {
            app.set(|cfg| {
                move_tab(&mut cfg.suite, from, to);
            });
            return;
        }
        Transfers => Act::Open(What::Settings(Page::Transfers)),
        DockApp(id) => Act::App(id),
        DockRecord(active) => {
            if active {
                crate::video::stop();
                return;
            }
            if crate::video::active() {
                return;
            }
            Act::Record(false)
        }
        Shortcut(s) => Act::Shortcut(s),
        Customize => Act::Open(What::Settings(Page::Customize)),
        Launchers(_) => return,
        RecordPause => {
            crate::video::pause();
            return;
        }
        RecordStop => {
            crate::video::stop();
            return;
        }
        Shots => Act::ShotHistory,
        Video => Act::Open(What::Settings(Page::Video)),
        Binding(deafen) => {
            if app.st.cfg.suite.discord_keys && DATA.lock().unwrap().discord.is_some() {
                smooth_platform::keys::discord_binding(deafen)
            }
            return;
        }
        Discord => {
            let win = DATA.lock().unwrap().discord.clone();
            if let Some((hwnd, _)) = win {
                smooth_platform::wins::activate(hwnd)
            }
            return;
        }
        Lyrics => {
            if let Some(dir) = crate::live::lyrics_dir() {
                let _ = std::fs::create_dir_all(&dir);
                util::open(&dir.to_string_lossy());
            }
            return;
        }
        Seek(n) => {
            let Some(t) = app.st.track.as_ref().filter(|t| t.can_seek) else { return };
            Act::Media(media::Cmd::Seek(t.duration * n as f64 / 1000.))
        }
        Timer(n) => Act::Timer(n),
        Pause => Act::TimerPause,
        Stop => Act::TimerStop,
        Focus => Act::Focus,
        Play => Act::Media(media::Cmd::Toggle),
        Prev => Act::Media(media::Cmd::Prev),
        Next => Act::Media(media::Cmd::Next),
        Volume(n) => {
            let _ = app.to.audio.send(audio::Cmd::Step(n));
            return;
        }
        Mute => {
            let _ = app.to.audio.send(audio::Cmd::ToggleMute);
            return;
        }
        Mixer => Act::Open(What::Quick(Quick::Sound)),
        Settings => Act::Open(What::Settings(Page::Performance)),
        Notes => {
            app.st.tab = crate::state::Tab::Notes;
            Act::Open(What::Home)
        }
        Note(id) if app.st.notes.iter().any(|n| n.id == id) => Act::NoteOpen(id),
        Tasks => {
            app.st.tab = crate::state::Tab::Todo;
            Act::Open(What::Home)
        }
        Done(i, text) if app.st.todos.get(i).is_some_and(|t| t.text == text && !t.done) => Act::TodoDone(i),
        Capture => Act::Capture(300),
        _ => return,
    };
    let at = crate::acts::At { monitor: app.here(), slot: crate::overlay::Slot::Bar(smooth_core::config::Island::Pill), from: smooth_core::rect(0., 0., 0., 0.), x: 0., y: 0. };
    app.act(act, at);
}

pub type Hits = Vec<([i32; 4], Action)>;
pub fn hit(hits: &Hits, x: i32, y: i32) -> Option<Action> {
    hits.iter().rev().find(|([l, t, w, h], _)| x >= *l && x < l + w && y >= *t && y < t + h).map(|(_, a)| a.clone())
}
const BG: u32 = 0x161414;
const CARD: u32 = 0x242120;
fn island_accent(c: smooth_core::color::Color) -> u32 {
    use smooth_core::color::Color;
    // Preserve hue while keeping dark accents legible on the charcoal surface.
    let mut a = c.mix(Color::WHITE, 0.18);
    while a.contrast(Color::BLACK) < 6.0 {
        a = a.mix(Color::WHITE, 0.12);
    }
    let byte = |x: f32| (x * 255.).round() as u32;
    byte(a.r) | byte(a.g) << 8 | byte(a.b) << 16
}
const WHITE: u32 = 0xfdfcfc;
const DIM: u32 = 0xd1cbc7;
const GREEN: u32 = 0x93dd5c;
unsafe fn box_fill(dc: HDC, [x, y, w, h]: [i32; 4], color: u32) {
    let old = SelectObject(dc, GetStockObject(DC_BRUSH));
    let old_color = SetDCBrushColor(dc, COLORREF(color));
    let pen = SelectObject(dc, GetStockObject(NULL_PEN));
    let r = if w == h { h } else { h.min(17) };
    let _ = RoundRect(dc, x, y, x + w + 1, y + h + 1, r, r);
    SelectObject(dc, pen);
    SelectObject(dc, old);
    SetDCBrushColor(dc, old_color);
}
unsafe fn text(dc: HDC, [x, y, w, h]: [i32; 4], s: &str, size: i32, color: u32, center: bool) {
    let font = crate::suite::weighted_font(size.max(12), false, if size < 15 && color == DIM { 400 } else { 600 });
    let old = SelectObject(dc, font.into());
    SetTextColor(dc, COLORREF(color));
    SetBkMode(dc, TRANSPARENT);
    let mut r = RECT { left: x, top: y, right: x + w, bottom: y + h };
    if !s.is_empty() {
        let flags = DT_NOPREFIX | DT_END_ELLIPSIS | DT_SINGLELINE | DT_VCENTER | if center { DT_CENTER } else { DT_LEFT };
        crate::suite::draw_label(dc, s, &mut r, flags);
    }
    SelectObject(dc, old);
}
fn duration(n: u64) -> String {
    format!("{:02}:{:02}", n / 60, n % 60)
}
fn time(data: &Data) -> String {
    let t = util::local_now();
    smooth_core::date::clock(smooth_core::date::minutes(t), data.h24)
}
unsafe fn meter(dc: HDC, x: i32, y: i32, w: i32, value: f32, color: u32) {
    box_fill(dc, [x, y, w, 6], 0x403a39);
    let n = (value.clamp(0., 1.) * w as f32).round() as i32;
    if n > 0 {
        box_fill(dc, [x, y, n, 6], color);
    }
}
pub struct Frame<'a> {
    pub data: &'a Data,
    pub history: &'a VecDeque<[f32; 3]>,
    pub vram: Option<f32>,
    pub traffic: [f32; 2],
    pub cfg: &'a smooth_core::config::Suite,
    pub event: Option<&'a str>,
    pub tab: usize,
    pub mouse: (i32, i32),
}
pub const TABS: [&str; 10] = ["Timer", "Media", "Inbox", "System", "Focus", "Audio", "Activity", "Clocks", "Record", "Discord"];
pub fn shortcut(raw: &str) -> (String, &str) {
    let (name, target) = raw.split_once('|').unwrap_or(("", raw));
    let target = target.trim();
    let label = if name.trim().is_empty() { target.rsplit(['/', '\\']).next().unwrap_or(target) } else { name.trim() };
    (label.chars().take(19).collect(), target)
}
fn move_tab(c: &mut smooth_core::config::Suite, from: usize, to: usize) {
    let mut ids = order(c);
    let (Some(a), Some(b)) = (ids.iter().position(|v| *v == from), ids.iter().position(|v| *v == to)) else { return };
    if a < b {
        ids[a..=b].rotate_left(1);
    } else {
        ids[b..=a].rotate_right(1);
    }
    c.tab_order = ids;
}
pub fn cycle(c: &smooth_core::config::Suite, tab: usize, steps: i32) -> usize {
    let list: Vec<_> = order(c).into_iter().filter(|i| visible(c, *i)).collect();
    let current = list.iter().position(|id| *id == tab).unwrap_or(0) as i32;
    list[(current + steps).rem_euclid(list.len() as i32) as usize]
}
#[test]
fn drag_and_cycle() {
    let mut cfg = smooth_core::config::Suite::default();
    cfg.hidden_tabs = 2;
    move_tab(&mut cfg, 3, 0);
    assert_eq!(order(&cfg)[0], 3);
    assert_eq!(cycle(&cfg, 3, 1), 0);
    assert_eq!(cycle(&cfg, 0, 1), 2);
    assert_eq!(cycle(&cfg, 3, -1), 9);
}
pub fn order(cfg: &smooth_core::config::Suite) -> [usize; 10] {
    let mut seen = 0u16;
    for i in cfg.tab_order {
        if i >= 10 || seen & (1 << i) != 0 {
            return std::array::from_fn(|i| i);
        }
        seen |= 1 << i;
    }
    cfg.tab_order
}
pub fn visible(cfg: &smooth_core::config::Suite, i: usize) -> bool {
    cfg.hidden_tabs & (1 << i) == 0 || (cfg.hidden_tabs & 1023 == 1023 && i == 3)
}
fn quick_actions(event: &str) -> Vec<(&'static str, Action)> {
    if event.starts_with("Transfer") {
        vec![("File transfers", Transfers)]
    } else if event.starts_with("Volume") || event == "Muted" {
        vec![("− 5%", Volume(-5)), ("Mute / unmute", Mute), ("+ 5%", Volume(5))]
    } else if event.starts_with("♫") {
        vec![("Previous", Prev), ("Play / pause", Play), ("Next", Next)]
    } else if event.starts_with("Copied") || event.contains("Saved") {
        vec![("Screenshots", Shots), ("New capture", Capture)]
    } else if event.starts_with("Recording") || event.starts_with("Paused") {
        vec![("Recording controls", Tab(8))]
    } else if event.starts_with("Notification") {
        vec![("Notifications", Notes)]
    } else {
        vec![("View activity", Tab(6))]
    }
}
pub const METRICS: [(&str, &str); 13] = [
    ("CPU", "Processor usage"),
    ("GPU", "Busiest graphics engine"),
    ("RAM", "Physical memory usage"),
    ("Download", "Incoming network traffic"),
    ("Upload", "Outgoing network traffic"),
    ("Volume", "Output level and mute state"),
    ("Date", "Day and month"),
    ("Video memory", "GPU memory in use"),
    ("Uptime", "Time since startup"),
    ("Battery", "Charge level when a battery is available"),
    ("Notifications", "Unmuted notification count"),
    ("Tasks", "Incomplete tasks"),
    ("Now playing", "Track and artist while playing"),
];
fn speed(bytes: f32) -> String {
    if bytes >= 1e9 {
        format!("{:.1} GB/s", bytes / 1e9)
    } else if bytes >= 1e6 {
        format!("{:.1} MB/s", bytes / 1e6)
    } else {
        format!("{:.0} KB/s", bytes / 1e3)
    }
}
fn readout_size(mask: u16, playing: bool) -> (i32, i32) {
    let cells = 1 + (mask & 4095).count_ones();
    let media = playing && mask & 4096 != 0;
    let w = if mask == 7 {
        328
    } else if media || cells >= 4 {
        380
    } else {
        (cells as i32 * 96 + 22).max(140)
    };
    (w, 42 + 32 * ((cells as i32 - 1) / 4) + if media { 32 } else { 0 })
}
pub fn target(open: bool, hover: bool, d: &Data, cfg: &smooth_core::config::Suite, event: bool) -> (i32, i32) {
    if open {
        return (380, 380);
    }
    if event {
        return (340, if hover { 84 } else { 42 });
    }
    if hover || cfg.stats_idle {
        return readout_size(cfg.bar_metrics, d.track.as_ref().is_some_and(|t| t.playing));
    }
    let extra = if d.battery.is_some() { 28 } else { 0 } + if !d.notes.is_empty() { 22 } else { 0 } + if d.track.as_ref().is_some_and(|t| t.playing) { 24 } else { 0 };
    (120 + extra, 36)
}
impl Frame<'_> {
    unsafe fn readouts(&self, dc: HDC, w: i32, h: i32, title: &str, ink: u32, hits: &mut Hits) {
        let d = self.data;
        let mask = self.cfg.bar_metrics;
        let stats = self.history.back().copied().unwrap_or([0., -1., 0.]);
        let accent = d.accent.unwrap_or(0xf5c5a3);
        let mut cells = [0usize; 13];
        let mut count = 1;
        for i in 0..12 {
            if mask & (1 << i) != 0 {
                cells[count] = i + 1;
                count += 1;
            }
        }
        let rows = count.div_ceil(4);
        let mut start = 0;
        for row in 0..rows {
            let n = count / rows + usize::from(row < count % rows);
            let items = &cells[start..start + n];
            start += n;
            let y = 5 + row as i32 * 32;
            if y + 25 > h {
                break;
            }
            if row > 0 {
                fill(dc, 18, y, w - 36, 1, 0x393939);
            }
            for (j, &id) in items.iter().enumerate() {
                let edge = |i: usize| 10 + (w - 20) * i as i32 / items.len() as i32;
                let x = edge(j);
                let width = edge(j + 1) - x;
                if j > 0 {
                    fill(dc, x, y + 9, 1, 14, 0x444444);
                }
                let (label, tab) = match id {
                    0 => (title.to_owned(), None),
                    1..=3 => {
                        let v = stats[id - 1];
                        let val = if v < 0. { "—".into() } else { format!("{v:.0}%") };
                        (format!("{} {val}", METRICS[id - 1].0), Some(3))
                    }
                    4 | 5 => (format!("{} {}", if id == 4 { "↓" } else { "↑" }, speed(self.traffic[id - 4])), Some(6)),
                    6 => (if d.muted { "Muted".into() } else { format!("Vol {:.0}%", d.volume * 100.) }, Some(5)),
                    7 => {
                        let t = smooth_core::date::Date::of(util::local_now());
                        let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
                        (format!("{} {}", t.d, months[t.m as usize - 1]), None)
                    }
                    8 => (self.vram.map_or("VRAM —".into(), |v| format!("VRAM {v:.1}G")), Some(3)),
                    9 => {
                        let m = windows::Win32::System::SystemInformation::GetTickCount64() / 60000;
                        (if m >= 1440 { format!("Up {}d {}h", m / 1440, m / 60 % 24) } else { format!("Up {}h {}m", m / 60, m % 60) }, Some(3))
                    }
                    10 => (d.battery.map_or("AC power".into(), |v| format!("Bat {v}%")), Some(3)),
                    11 => (format!("Inbox {}", d.counts[0]), Some(2)),
                    _ => (format!("Tasks {}", d.counts[1]), Some(4)),
                };
                let area = [x + 2, y, width - 4, 32];
                let mut color = if id == 0 {
                    ink
                } else if row == 0 {
                    WHITE
                } else {
                    0xdddada
                };
                if let Some(n) = tab.filter(|&n| visible(self.cfg, n)) {
                    if (x..x + width).contains(&self.mouse.0) && (y..y + 32).contains(&self.mouse.1) {
                        color = accent
                    }
                    if y + 32 <= h {
                        hits.push((area, Tab(n)));
                    }
                }
                text(dc, area, &label, if id == 0 { 14 } else { 12 }, color, true);
            }
        }
        if self.cfg.island_mic && !d.mic.is_empty() {
            box_fill(dc, [8, 18, 6, 6], GREEN);
        }
        if let Some(t) = d.track.as_ref().filter(|t| mask & 4096 != 0 && t.playing) {
            let y = 5 + rows as i32 * 32;
            if y + 30 <= h {
                fill(dc, 18, y, w - 36, 1, 0x393939);
                if self.cfg.island_wave {
                    for (i, v) in crate::suite::wave().iter().enumerate() {
                        let k = 3 + (v.clamp(0., 1.) * 13.) as i32;
                        box_fill(dc, [21 + i as i32 * 4, y + 16 - k / 2, 2, k], accent);
                    }
                }
                let x = if self.cfg.island_wave { 50 } else { 20 };
                text(dc, [x, y, w - x - 20, 32], &if t.artist.is_empty() { t.title.clone() } else { format!("{}   ·   {}", t.title, t.artist) }, 13, WHITE, false);
                if visible(self.cfg, 1) {
                    hits.push(([14, y, w - 28, 30], Tab(1)));
                }
            }
        }
    }
    pub unsafe fn draw(&self, dc: HDC, w: i32, h: i32, expanded: bool, hits: &mut Hits) {
        hits.clear();
        fill(dc, 0, 0, w, h, BG);
        let d = self.data;
        let accent = d.accent.unwrap_or(0xf5c5a3);
        let stats = self.history.back().copied().unwrap_or([0., -1., 0.]);
        let clock = time(d);
        let timer = d.timer.as_ref().map(|t| duration(t.left().as_secs_f64().ceil() as u64));
        let title = timer.as_ref().unwrap_or(&clock);
        let ink = if timer.is_some() { GREEN } else { WHITE };
        if !expanded || h < 128 {
            let playing = self.cfg.island_wave && d.track.as_ref().is_some_and(|t| t.playing);
            if let Some(event) = self.event.filter(|_| w >= 270) {
                let head = h.min(42);
                box_fill(dc, [16, head / 2 - 4, 8, 8], accent);
                text(dc, [34, 0, w - 48, head], event, 14, WHITE, false);
                if let Some(pct) = event.strip_prefix("Transfer · ").and_then(|v| v.split_once('%')).and_then(|(s, _)| s.parse::<u32>().ok()) {
                    let len = (w - 54) * pct.min(100) as i32 / 100;
                    fill(dc, 27, head - 6, w - 54, 2, 0x403a39);
                    if len > 0 {
                        fill(dc, 27, head - 6, len, 2, accent);
                    }
                }
                if h >= 78 {
                    let buttons = quick_actions(event);
                    let width = (w - 24) / buttons.len() as i32;
                    for (i, (name, a)) in buttons.into_iter().enumerate() {
                        let r = [14 + i as i32 * width, 41, width - 4, 30];
                        let hot = self.mouse.0 >= r[0] && self.mouse.0 < r[0] + r[2] && (41..71).contains(&self.mouse.1);
                        box_fill(dc, r, if hot { 0x49413f } else { 0x332f2d });
                        text(dc, r, name, 13, WHITE, true);
                        hits.push((r, a));
                    }
                }
            } else if (self.cfg.stats_idle || w >= 260 || h >= 40) && w >= 120 {
                self.readouts(dc, w, h, title, ink, hits);
            } else if self.cfg.island_mic && !d.mic.is_empty() && w < 310 {
                text(dc, [4, 0, w - 8, h], &format!("Mic · {}", d.mic.chars().take(15).collect::<String>()), 13, GREEN, true);
            } else {
                if playing {
                    let levels = crate::suite::wave();
                    for i in 0..5 {
                        let k = 3 + (levels[i as usize].clamp(0., 1.) * 21.) as i32;
                        box_fill(dc, [16 + i * 4, (h - k) / 2, 2, k], accent);
                    }
                }
                let mut right = w - 16;
                if !d.notes.is_empty() {
                    right -= 8;
                    box_fill(dc, [right, h / 2 - 4, 8, 8], accent);
                    right -= 8;
                }
                if let Some(percent) = d.battery {
                    right -= 23;
                    box_fill(dc, [right, h / 2 - 5, 21, 11], 0x605959);
                    fill(dc, right + 2, h / 2 - 3, (percent as i32 * 17 / 100).max(1), 7, if percent < 15 { accent } else { WHITE });
                    fill(dc, right + 22, h / 2 - 2, 2, 5, WHITE);
                }
                let left = if playing { 40 } else { 12 };
                text(dc, [left, 0, right - left + 4, h], title, 17, ink, true);
            }
            return;
        }
        let mut button = |r: [i32; 4], s: &str, a: Action, active: bool| {
            let [x, y, bw, bh] = r;
            let (mx, my) = self.mouse;
            let hit_y = y + if matches!(&a, Action::Tab(_) | Action::Close) { 0 } else { 40 };
            let hot = mx >= x && mx < x + bw && my >= hit_y && my < hit_y + bh;
            box_fill(
                dc,
                r,
                if active {
                    accent
                } else if hot {
                    0x49413f
                } else {
                    0x332f2d
                },
            );
            let fg = if active {
                if (accent & 255) * 299 + ((accent >> 8) & 255) * 587 + ((accent >> 16) & 255) * 114 > 145000 {
                    0x211812
                } else {
                    WHITE
                }
            } else if hot {
                WHITE
            } else {
                0xf2efed
            };
            text(dc, [x + 5, y, bw - 10, bh], s, if a == Close { 18 } else { 13 }, fg, true);
            hits.push(([x, hit_y, bw, bh], a));
        };
        text(
            dc,
            [18, 9, 180, 28],
            match self.tab {
                10 => "Shortcuts",
                11.. => "Bookmarks",
                i => {
                    if self.cfg.tab_names[i].trim().is_empty() {
                        TABS[i]
                    } else {
                        self.cfg.tab_names[i].as_str()
                    }
                }
            },
            16,
            WHITE,
            false,
        );
        text(dc, [w - 165, 10, 110, 27], &clock, 15, WHITE, true);
        button([w - 43, 11, 27, 26], "×", Close, false);
        let cfg = self.cfg;
        let count = (0..10).filter(|&i| visible(cfg, i)).count();
        let cols = if cfg.island_columns == 5 { count.div_ceil(2).max(1) } else { cfg.island_columns.clamp(3, 5).min(count.max(1)) };
        let stride = 74 / count.div_ceil(cols).max(2) as i32;
        for (n, i) in order(cfg).into_iter().filter(|&i| visible(cfg, i)).enumerate() {
            let name = cfg.tab_names[i].trim();
            let cols = cols as i32;
            let col = n as i32 % cols;
            let left = col * 360 / cols;
            button([12 + left, 47 + n as i32 / cols * stride, (col + 1) * 360 / cols - left - 4, stride - 4], if name.is_empty() { TABS[i] } else { name }, Action::Tab(i), i == self.tab);
        }
        let saved = SaveDC(dc);
        let _ = SetWindowOrgEx(dc, 0, -40, None);
        box_fill(dc, [12, 88, 356, 197], CARD);
        match self.tab {
            10.. => {
                let page = self.tab - 10;
                let bookmarks = crate::suite::BOOKMARKS.lock().unwrap();
                let empty = page == 0 && cfg.shortcuts.iter().all(|s| shortcut(s).1.is_empty());
                if empty {
                    text(dc, [24, 119, 332, 36], "Your shortcuts", 20, WHITE, true);
                    text(dc, [24, 160, 332, 25], "Pin apps, commands and folders here.", 14, DIM, true);
                    text(dc, [24, 186, 332, 22], "Or open a bookmark from Explorer.", 13, DIM, true);
                }
                for i in 0..6 {
                    if empty {
                        break;
                    }
                    let r = [22 + (i % 2) as i32 * 171, 98 + (i / 2) as i32 * 45, 165, 39];
                    if page == 0 {
                        let (label, target) = shortcut(&cfg.shortcuts[i]);
                        if target.is_empty() {
                            button(r, "+ Add shortcut", Customize, false)
                        } else {
                            button(r, &label, Shortcut(target.to_owned()), false)
                        }
                    } else if let Some(path) = bookmarks.get((page - 1) * 6 + i) {
                        let target = path.to_string_lossy();
                        let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
                        button(r, &name.chars().take(19).collect::<String>(), Shortcut(target.into_owned()), false)
                    }
                }
                if page == 1 && bookmarks.is_empty() {
                    text(dc, [22, 135, 336, 44], "Bookmark a folder in Smooth Explorer", 14, DIM, true);
                }
                button([22, 239, 165, 36], if page == 0 { "Edit shortcuts" } else { "Shortcuts" }, if page == 0 { Customize } else { Launchers(0) }, false);
                if page == 0 || bookmarks.len() > 6 {
                    button(
                        [193, 239, 165, 36],
                        if page == 0 {
                            "Bookmarks"
                        } else if page * 6 < bookmarks.len() {
                            "More folders"
                        } else {
                            "First folders"
                        },
                        Launchers(if page * 6 < bookmarks.len() { page + 1 } else { 1 }),
                        true,
                    );
                }
            }
            8 => {
                if let Some((seconds, paused, size)) = crate::video::status() {
                    text(dc, [20, 97, 340, 24], if paused { "Paused" } else { "Recording" }, 14, if paused { DIM } else { accent }, true);
                    text(dc, [20, 121, 340, 54], &duration(seconds), 38, WHITE, true);
                    text(dc, [20, 176, 340, 25], &size.map_or("Starting…".into(), |n| format!("{:.1} MB written", n as f64 / 1048576.)), 13, DIM, true);
                    button([26, 220, 158, 42], if paused { "Resume" } else { "Pause" }, RecordPause, true);
                    button([194, 220, 158, 42], "Stop and save", RecordStop, false);
                } else {
                    text(dc, [20, 119, 340, 55], "No recording in progress", 16, WHITE, true);
                    button([65, 198, 250, 42], "Open Video Studio", Video, true);
                }
            }
            9 => {
                let l = crate::live::LIVE.lock().unwrap();
                text(dc, [25, 103, 330, 27], d.discord.as_ref().map_or("Discord is closed", |v| v.1.as_str()), 15, WHITE, true);
                text(dc, [25, 137, 330, 22], if d.discord_mic { "Discord is using the microphone" } else { "Microphone idle" }, 13, DIM, true);
                text(dc, [25, 162, 330, 21], "Discord output", 12, DIM, false);
                meter(dc, 145, 170, 200, l.discord_peak, accent);
                if cfg.discord_keys && d.discord.is_some() {
                    button([26, 197, 158, 34], "Toggle mute", Binding(false), false);
                    button([194, 197, 158, 34], "Toggle deafen", Binding(true), false);
                } else {
                    text(dc, [20, 197, 340, 30], "Configure keybinds in Island settings", 13, DIM, true);
                }
                if d.discord.is_some() {
                    button([26, 239, 326, 34], "Show Discord", Discord, true);
                }
            }
            6 => {
                let l = crate::live::LIVE.lock().unwrap();
                for (i, (glyph, label, value)) in
                    [(crate::ui::g::MIC, "Microphone", d.mic.as_str()), (crate::ui::g::DOWNLOAD, "Downloads", l.download.as_str()), (crate::ui::g::SCREEN, "Devices", l.last_device.as_str())]
                        .into_iter()
                        .enumerate()
                {
                    let y = 97 + i as i32 * 24;
                    let quiet = value.is_empty();
                    crate::canvas::desk::icon(dc, glyph, 34, y + 11, 13, if quiet { DIM } else { accent });
                    text(dc, [49, y, 101, 22], label, 13, WHITE, false);
                    text(
                        dc,
                        [152, y, 196, 22],
                        if quiet {
                            if i == 2 {
                                "No recent changes"
                            } else {
                                "Idle"
                            }
                        } else {
                            value
                        },
                        13,
                        if quiet { DIM } else { accent },
                        false,
                    );
                }
                fill(dc, 26, 173, 328, 1, 0x443e3c);
                if self.cfg.traffic {
                    for (i, name) in ["Download", "Upload", "Router"].iter().enumerate() {
                        let y = 181 + i as i32 * 32;
                        let v = l.history.back().map_or(-1., |p| p[i]);
                        let unit = if v < 0. {
                            "—".into()
                        } else if i == 2 {
                            format!("{v:.0} ms")
                        } else {
                            format!("{:.2} MB/s", v / 1e6)
                        };
                        text(dc, [26, y, 80, 25], name, 13, DIM, false);
                        text(dc, [108, y, 105, 25], &unit, 13, WHITE, false);
                        let peak = l.history.iter().map(|p| p[i]).fold(1f32, f32::max);
                        fill(dc, 216, y + 22, 136, 1, 0x45403b);
                        for (j, a) in l.history.iter().rev().take(45).enumerate() {
                            if a[i] >= 0. {
                                let h = (22. * a[i] / peak).max(1.) as i32;
                                fill(dc, 349 - j as i32 * 3, y + 23 - h, 2, h, [GREEN, accent, WHITE][i]);
                            }
                        }
                    }
                } else {
                    text(dc, [24, 192, 330, 32], "Enable Network speeds in Island settings", 13, DIM, false);
                }
            }
            7 => {
                let l = crate::live::LIVE.lock().unwrap();
                for (i, name) in ["5 min", "15 min", "Stopwatch A", "Stopwatch B"].iter().enumerate() {
                    let y = 99 + i as i32 * 46;
                    let elapsed = l.remaining(i);
                    let shown = if i < 2 && !l.running(i) && elapsed == 0 { [300, 900][i] } else { elapsed };
                    text(dc, [23, y, 91, 36], name, 13, DIM, false);
                    text(dc, [115, y, 73, 36], &duration(shown), 15, WHITE, true);
                    button([190, y, 84, 36], if l.running(i) { "Pause" } else { "Start" }, Clock(i, false), l.running(i));
                    button([282, y, 72, 36], "Reset", Clock(i, true), false);
                }
            }
            0 => {
                let (left, total, paused) = d.timer.as_ref().map_or((1500, 1500, false), |t| (t.left().as_secs_f64().ceil() as u64, t.total.max(1) as u64, t.paused.is_some()));
                text(
                    dc,
                    [20, 96, 340, 20],
                    if paused {
                        "PAUSED"
                    } else if d.timer.is_some() {
                        "TIME REMAINING"
                    } else {
                        "QUICK TIMER"
                    },
                    11,
                    DIM,
                    true,
                );
                text(dc, [20, 113, 340, 65], &duration(left), 48, WHITE, true);
                meter(dc, 50, 184, 280, left as f32 / total as f32, accent);
                if d.timer.is_some() {
                    button([41, 215, 143, 42], if paused { "Resume" } else { "Pause" }, Pause, true);
                    button([196, 215, 143, 42], "Stop", Stop, false);
                } else {
                    for (i, n) in [5, 15, 25, 45].iter().enumerate() {
                        button([25 + i as i32 * 84, 215, 78, 42], &format!("{n} min"), Action::Timer(n * 60), *n == 25);
                    }
                }
            }
            1 => {
                if let Some(t) = &d.track {
                    if let Some(p) = &t.cover {
                        let info = BITMAPINFO {
                            bmiHeader: BITMAPINFOHEADER {
                                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                                biWidth: p.w as i32,
                                biHeight: -(p.h as i32),
                                biPlanes: 1,
                                biBitCount: 32,
                                ..Default::default()
                            },
                            ..Default::default()
                        };
                        SetStretchBltMode(dc, HALFTONE);
                        StretchDIBits(dc, 28, 105, 69, 69, 0, 0, p.w as i32, p.h as i32, Some(p.bgra.as_ptr().cast()), &info, DIB_RGB_COLORS, SRCCOPY);
                    } else {
                        text(dc, [28, 105, 69, 69], "♫", 32, accent, true);
                    }
                    text(dc, [111, 113, 238, 25], &t.title, 17, WHITE, false);
                    text(dc, [111, 140, 238, 23], &t.artist, 13, DIM, false);
                    if self.cfg.island_wave && t.playing {
                        let levels = crate::suite::wave();
                        for i in 0..35 {
                            let n = i as f32 * 4. / 34.;
                            let a = n as usize;
                            let v = levels[a] + (levels[(a + 1).min(4)] - levels[a]) * n.fract();
                            let k = 2 + (v.clamp(0., 1.) * 13.) as i32;
                            box_fill(dc, [111 + i * 5, 172 - k / 2, 3, k], accent);
                        }
                        text(dc, [291, 160, 58, 24], &format!("{}%", (d.volume * 100.).round()), 12, DIM, true);
                    }
                    meter(dc, 28, 189, 324, (t.now() / t.duration.max(1.)) as f32, accent);
                    let l = crate::live::LIVE.lock().unwrap();
                    let line = l.lyric(t);
                    button([82, 198, 216, 25], line.unwrap_or("Local lyrics"), Lyrics, false);
                    text(dc, [28, 197, 54, 21], &duration(t.now() as u64), 12, DIM, false);
                    text(dc, [298, 197, 64, 21], &duration(t.duration.max(0.) as u64), 12, DIM, true);
                    button([46, 227, 83, 38], "Previous", Prev, false);
                    button([141, 227, 98, 38], if t.playing { "Pause" } else { "Play" }, Play, true);
                    button([251, 227, 83, 38], "Next", Next, false);
                } else {
                    box_fill(dc, [164, 121, 52, 52], 0x373230);
                    crate::canvas::desk::icon(dc, crate::ui::g::HEADPHONES, 190, 147, 26, accent);
                    text(dc, [24, 184, 332, 28], "Nothing playing", 17, WHITE, true);
                    text(dc, [24, 215, 332, 22], "Play music or a video to see controls", 13, DIM, true);
                }
            }
            2 => {
                if d.notes.is_empty() {
                    box_fill(dc, [167, 121, 46, 46], 0x373230);
                    crate::canvas::desk::icon(dc, crate::ui::g::BELL, 190, 144, 21, accent);
                    text(dc, [25, 176, 330, 28], "No recent notifications", 16, WHITE, true);
                }
                for (i, (id, app, title)) in d.notes.iter().take(4).enumerate() {
                    button([23, 97 + i as i32 * 36, 334, 32], &format!("{app}   ·   {title}"), Note(*id), false);
                }
                button([23, 245, 334, 31], "Notification center", Notes, true);
            }
            3 => {
                for (i, name) in ["CPU", "GPU", "Memory"].iter().enumerate() {
                    let y = 101 + i as i32 * 40;
                    label(dc, 27, y, name, DIM, 13);
                    let v = stats[i];
                    label(dc, 306, y, &if v < 0. { "—".into() } else { format!("{v:.0}%") }, WHITE, 13);
                    let col = [0xffb998, 0xb4ed8c, 0xf4abe0][i];
                    meter(dc, 27, y + 21, 325, v / 100., col);
                    if self.cfg.graphs {
                        for (j, a) in self.history.iter().rev().enumerate() {
                            if a[i] >= 0. {
                                let height = (a[i] * 0.14).max(1.) as i32;
                                fill(dc, 286 - j as i32 * 4, y + 15 - height, 3, height, col);
                            }
                        }
                    }
                }
                if self.cfg.hardware {
                    let mins = windows::Win32::System::SystemInformation::GetTickCount64() / 60000;
                    label(dc, 27, 226, &self.vram.map_or("VRAM   —".into(), |v| format!("VRAM   {v:.1} GB")), DIM, 13);
                    label(dc, 207, 226, &format!("Up   {}h {}m", mins / 60, mins % 60), DIM, 13);
                }
                if self.cfg.traffic {
                    label(dc, 27, 254, &format!("↓   {:.2} MB/s", self.traffic[0] / 1e6), WHITE, 13);
                    label(dc, 207, 254, &format!("↑   {:.2} MB/s", self.traffic[1] / 1e6), WHITE, 13);
                }
            }
            4 => {
                button([23, 98, 334, 37], &format!("Start focus   ·   {} min", d.focus), Focus, true);
                for (i, (id, t)) in d.todos.iter().take(3).enumerate() {
                    button([23, 141 + i as i32 * 34, 334, 30], &format!("○   {t}"), Done(*id, t.clone()), false);
                }
                if d.todos.is_empty() {
                    crate::canvas::desk::icon(dc, crate::ui::g::CHECK, 190, 173, 21, GREEN);
                    text(dc, [20, 187, 340, 28], "All caught up", 15, WHITE, true);
                }
                button([23, 246, 334, 30], "Manage tasks", Tasks, false);
            }
            _ => {
                text(dc, [26, 103, 328, 25], "SYSTEM VOLUME", 12, DIM, true);
                text(dc, [26, 122, 328, 53], &if d.muted { "Muted".into() } else { format!("{:.0}%", 100. * d.volume) }, 32, WHITE, true);
                meter(dc, 32, 176, 316, d.volume, accent);
                button([26, 196, 97, 35], "− 5%", Volume(-5), false);
                button([133, 196, 114, 35], if d.muted { "Unmute" } else { "Mute" }, Mute, true);
                button([257, 196, 97, 35], "+ 5%", Volume(5), false);
                button([26, 240, 328, 33], "Devices and app mixer", Mixer, false);
            }
        }
        button([15, 296, 94, 31], "Capture", Capture, false);
        button([114, 296, 107, 31], "Shortcuts", Launchers(0), self.tab >= 10);
        button([226, 296, 139, 31], "Island settings", Settings, false);
        if self.tab == 1 && d.track.as_ref().is_some_and(|t| t.can_seek && t.duration > 0.) {
            for j in 0..108 {
                hits.push(([28 + j * 3, 219, 3, 18], Action::Seek((j * 1000 / 107) as u16)));
            }
        }
        let _ = RestoreDC(dc, saved);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tab_preferences_recover_and_keep_one_view() {
        let mut c = smooth_core::config::Suite::default();
        c.tab_order.swap(0, 8);
        assert_eq!(order(&c)[0], 8);
        c.tab_order[1] = 30;
        assert_eq!(order(&c)[0], 0);
        c.hidden_tabs = 1023;
        assert_eq!((0..10).filter(|i| visible(&c, *i)).collect::<Vec<_>>(), vec![3]);
        assert_eq!(quick_actions("Volume   50%")[1].1, Mute);
    }
    #[test]
    fn timer_and_action_layout() {
        assert_eq!(duration(1500), "25:00");
        let d = Data { battery: Some(82), notes: vec![(2, "App".into(), "Message".into())], ..Default::default() };
        let c = smooth_core::config::Suite::default();
        assert_eq!(target(false, false, &d, &c, false), (170, 36));
        assert_eq!(target(false, false, &d, &c, true), (340, 42));
        assert_eq!(target(true, false, &d, &c, true), (380, 380));
    }
    #[test]
    fn display_sizes() {
        for mask in 0..8192 {
            let (w, h) = readout_size(mask, true);
            assert!((120..=380).contains(&w) && (42..=170).contains(&h));
        }
        assert_eq!(readout_size(7, false), (328, 42));
        assert_eq!(readout_size(127, false), (380, 74));
    }
    #[test]
    fn limits_and_hit_targets() {
        let d = Data::default();
        let mut c = smooth_core::config::Suite::default();
        assert_eq!(target(false, false, &d, &c, false), (120, 36));
        assert_eq!(target(true, true, &d, &c, false), (380, 380));
        c.stats_idle = true;
        assert_eq!(target(false, false, &d, &c, false), target(false, true, &d, &c, false));
        let hits = vec![([5, 8, 20, 10], Action::Play)];
        assert_eq!(hit(&hits, 5, 8), Some(Action::Play));
        assert_eq!(hit(&hits, 25, 8), None);
    }
}
