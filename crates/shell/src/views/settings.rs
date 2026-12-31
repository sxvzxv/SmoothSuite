//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::date::minutes;
use smooth_core::i18n::{plural, tr};
use smooth_core::release::Version;
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 880.0;
pub const H: f32 = 620.0;
const NAV: f32 = 216.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::Canvas => (g::SCREEN, "Smooth Studio"),
        Page::Library => (g::PLAY, "Smooth Launcher"),
        Page::Timeline => (g::CLOCK, "Smooth Timeline"),
        Page::Radar => (g::SPEED, "Smooth Radar"),
        Page::Snap => (g::WINDOW, "Smooth Snap"),
        Page::Clean => (g::DELETE, "Smooth Clean"),
        Page::Find => (g::SEARCH, "Settings search"),
        Page::General => (g::HOME, "Dashboard"),
        Page::Dock => (g::WINDOW, "Island dock & glass"),
        Page::Readouts => (g::CPU, "Island display bar"),
        Page::Workshop => (g::BRUSH, "Theme Studio"),
        Page::Transfers => (g::DOWNLOAD, "File transfers"),
        Page::Uninstaller => (g::DELETE, "Smooth Uninstaller"),
        Page::Customize => (g::SETTINGS, "Shortcuts & desktop menu"),
        Page::Tuning => (g::SPEED, "Performance"),
        Page::Performance => (g::CPU, "Dynamic Island"),
        Page::Video => (g::PLAY, "Video Studio"),
        Page::Studio => (g::CAMERA, "Screenshot Studio"),
        Page::Wallpaper => (g::SCREEN, "Wallpaper Studio"),
        Page::Storage => (g::PASTE, "Smooth Storage"),
        Page::Audio => (g::SPEAKER, "Smooth Audio"),
        Page::Utilities => (g::PASTE, "Utilities"),
        Page::Other => (g::MORE, "Other"),
        Page::Accent => (g::BRUSH, "Custom accent"),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::APPS, tr("Bar")),
        Page::AppsWindows => (g::WINDOW, "Apps and windows"),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}

pub fn draw(ui: &mut Ui, p: Page) {
    if p == Page::Accent {
        return super::accent::draw(ui);
    }
    let c = ui.c;
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.icon_button(top.cut_right(32.), g::SEARCH, "Search settings", Act::Open(What::Settings(Page::Find)));
    ui.text("Smooth Suite", top, 15.0, 600, c.text);
    nav.cut_top(6.0);
    let gap = if nav.h >= 476.0 { 10.0 } else { 0.0 };
    let nav_h = ((nav.h - 3.0 * gap) / 15.0).min(41.0);
    for x in [
        Page::General,
        Page::Look,
        Page::Bar,
        Page::AppsWindows,
        Page::Wallpaper,
        Page::Canvas,
        Page::Performance,
        Page::Tuning,
        Page::Studio,
        Page::Video,
        Page::Utilities,
        Page::Home,
        Page::Search,
        Page::Alerts,
        Page::Other,
    ] {
        if gap > 0.0 && matches!(x, Page::Performance | Page::Studio | Page::Home) {
            let line = nav.cut_top(gap);
            ui.p.fill(rect(line.x + 10., line.cy().floor(), line.w - 20., 1.), 0., c.line);
        }
        let r = nav.cut_top(nav_h).inset(0.0, 1.5);
        let on = x == p
            || x == Page::Performance && matches!(p, Page::Readouts | Page::Dock)
            || x == Page::Utilities
                && matches!(p, Page::Storage | Page::Audio | Page::Customize | Page::Transfers | Page::Uninstaller | Page::Library | Page::Timeline | Page::Radar | Page::Snap | Page::Clean)
            || x == Page::Other && matches!(p, Page::Keys | Page::Ai | Page::Feeds | Page::Privacy | Page::About);
        let (gl, name) = page(x);
        if on {
            ui.p.fill(r, 11., c.track);
            ui.p.fill(rect(r.x + 1., r.cy() - 8., 3., 16.), 1.5, c.text);
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(gl, q.cut_left(18.0), 15.0, if on { c.text } else { c.dim });
        q.cut_left(11.0);
        ui.text(name, q, 14., if on { 600 } else { 400 }, c.text);
        if x == Page::Other && ui.st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    if matches!(p, Page::Keys | Page::Ai | Page::Feeds | Page::Privacy | Page::About) {
        ui.icon_button(head.cut_left(38.0), g::LEFT, "Other", Act::Open(What::Settings(Page::Other)));
    }
    if matches!(p, Page::Readouts | Page::Dock) {
        ui.icon_button(head.cut_left(38.), g::LEFT, "Dynamic Island", Act::Open(What::Settings(Page::Performance)));
    }
    if p == Page::Workshop {
        ui.icon_button(head.cut_left(38.), g::LEFT, "Appearance", Act::Open(What::Settings(Page::Look)));
    }
    if matches!(p, Page::Storage | Page::Audio | Page::Customize | Page::Transfers | Page::Uninstaller | Page::Library | Page::Timeline | Page::Radar | Page::Snap | Page::Clean) {
        ui.icon_button(head.cut_left(38.), g::LEFT, "Utilities", Act::Open(What::Settings(Page::Utilities)));
    }
    if p == Page::Find {
        ui.field(head.inset(4., 3.), Field::FindSettings, "Search all settings", Some(g::SEARCH), 14.);
    } else {
        if head.w > 390. {
            let r = head.cut_right(182.).inset(6., 5.);
            ui.p.fill(r, 11., c.track);
            ui.spot(r, "Search all settings", 11., Act::Open(What::Settings(Page::Find)));
            let mut a = r.inset(10., 0.);
            ui.p.icon(g::SEARCH, a.cut_left(23.), 14., c.dim);
            ui.text("Search     Ctrl + K", a, 13., 500, c.text);
        }
        ui.text(page(p).1, head, 22., 600, c.text);
    }
    a.cut_top(8.0);
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true, group: String::new(), filter: None };
        rows(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    rows(&mut List { ui, a, dry: false, group: String::new(), filter: None }, p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
    group: String,
    filter: Option<(String, Page, bool)>,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    fn accept(&mut self, title: &str, sub: &str) -> bool {
        let Some((q, p, seen)) = &mut self.filter else { return true };
        let label = page(*p).1;
        let s = format!("{label} {} {title} {sub}", self.group).to_lowercase();
        if !q.split_whitespace().all(|word| s.contains(word)) {
            return false;
        }
        if !*seen {
            *seen = true;
            self.heading(label);
        }
        true
    }
    fn section(&mut self, s: &str) {
        if self.filter.is_none() {
            self.heading(s)
        } else {
            self.group = s.to_owned()
        }
    }
    fn heading(&mut self, s: &str) {
        self.a.cut_top(8.0);
        let r = self.a.cut_top(31.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 13.5, 600, self.ui.c.dim);
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        if !self.accept(title, sub) {
            return None;
        }
        let width = (self.a.w - 2. * ROW_PAD - ctl - 14.).max(1.);
        let sub_h = if sub.is_empty() { 0. } else { self.ui.p.shared().measure(sub, 13., 400, Some(width)).1.ceil().clamp(18., 58.) };
        let r = self.a.cut_top(if sub.is_empty() { 52.0 } else { 48. + sub_h }).inset(0.0, 3.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        let q = r.inset(ROW_PAD, 0.0);
        let w = width;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 14., 500, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 14., 500, c.text);
            self.ui.para(sub, rect(q.x, q.y + 31., w, sub_h), 13., c.dim);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        self.choose(title, sub, &items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
    }
    fn choose(&mut self, title: &str, sub: &str, items: &[(String, bool, Act)]) {
        let w = items.iter().map(|i| self.ui.p.measure(&i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let avail = self.a.w - 2. * ROW_PAD;
        let w = w * items.len() as f32;
        let stacked = w > avail * 0.64 || self.ui.p.measure(title, 14., 500) > avail - w - 14.;
        let r = if stacked {
            if !self.accept(title, sub) {
                return;
            }
            let h = if sub.is_empty() { 0. } else { self.ui.p.shared().measure(sub, 13., 400, Some(avail)).1.ceil() };
            let card = self.a.cut_top(91. + h).inset(0., 3.);
            if self.dry {
                return;
            }
            self.ui.card(card);
            self.ui.text(title, rect(card.x + ROW_PAD, card.y + 8., avail, 20.), 14., 500, self.ui.c.text);
            if h > 0. {
                self.ui.para(sub, rect(card.x + ROW_PAD, card.y + 30., avail, h), 13., self.ui.c.dim);
            }
            rect(card.x + ROW_PAD, card.bottom() - 44., avail, 34.)
        } else {
            let Some(q) = self.row(title, sub, w) else { return };
            rect(q.right() - w, q.cy() - 17.0, w, 34.0)
        };
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// A choice among many, which opens as a menu under the pointer.
    fn select(&mut self, title: &str, sub: &str, label: &str, widest: f32, menu: Menu) {
        let w = (widest + 52.0).min((self.a.w - 2.0 * ROW_PAD) * 0.5);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        self.ui.p.icon(g::DOWN, rect(r.right() - 30.0, r.y, 20.0, r.h), 12.0, self.ui.c.dim);
        self.ui.button(r.inset(0.0, 0.0), None, label, Kind::Normal, Act::Open(What::Menu(menu))).detail = title.into();
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        if self.filter.is_some() {
            return;
        }
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::ShowDesktop => tr("Show desktop"),
        Island::Media => "Spotify and media",
    }
}

fn transfer_time(s: u64) -> String {
    match s {
        0..=59 => format!("{s}s"),
        60..=3599 => format!("{}m {:02}s", s / 60, s % 60),
        _ => format!("{}h {:02}m", s / 3600, s / 60 % 60),
    }
}
mod collection;
fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::Find => {
            let q = st.draft(Field::FindSettings).trim().to_lowercase();
            if q.is_empty() {
                l.section("Browse settings");
                for p in Page::ALL.into_iter().filter(|p| !matches!(p, Page::Find | Page::Accent)) {
                    l.button(page(p).1, "", "Open", Act::Open(What::Settings(p)));
                }
            } else {
                let before = l.a.h;
                for dest in Page::ALL.into_iter().filter(|p| !matches!(p, Page::Find | Page::Accent)) {
                    let name = page(dest).1;
                    if q.split_whitespace().all(|w| name.to_lowercase().contains(w)) {
                        l.button(name, "", "Open page", Act::Open(What::Settings(dest)));
                    }
                }
                for p in Page::ALL.into_iter().filter(|p| !matches!(p, Page::Find | Page::Accent)) {
                    l.group.clear();
                    l.filter = Some((q.clone(), p, false));
                    rows(l, p);
                }
                l.filter = None;
                if before == l.a.h {
                    l.note("No matching settings. Try a shorter name or a different keyword.")
                }
            }
        }
        Page::Canvas | Page::Library | Page::Timeline | Page::Radar | Page::Snap | Page::Clean => collection::page_rows(l, p),
        Page::Accent => {}
        Page::Other => {
            l.section("Additional settings");
            for x in [Page::Feeds, Page::Ai, Page::Keys, Page::Privacy, Page::About] {
                l.button(page(x).1, "", "Open", Act::Open(What::Settings(x)));
            }
        }
        Page::Tuning => {
            l.section("Live diagnostics");
            l.note(&crate::health::trend());
            let icons = st.icons.borrow();
            let bytes = icons.values().flatten().map(|i| i.bgra.len()).sum::<usize>();
            l.note(&format!("Suite   ·   {:.2}% CPU   ·   {:.1} MB working set", st.stats.suite_cpu * 100., st.stats.suite_memory as f64 / 1048576.));
            l.note(&format!("{} cached icons and previews   ·   {:.1} MB pixels", icons.len(), bytes as f64 / 1048576.));
            drop(icons);
            for line in crate::health::report() {
                l.note(&line);
            }
            l.note(&format!("Island recovery attempts   ·   {}", crate::health::RECOVERIES.load(std::sync::atomic::Ordering::Relaxed)));
            let s = &cfg.suite;
            l.section("Motion");
            l.pick(
                "Animation quality",
                "Island animation limit · 30, 60, 120 or 240 FPS",
                &[
                    ("Low", s.quality == 0, Rc::new(|c| c.suite.quality = 0)),
                    ("Balanced", s.quality == 1, Rc::new(|c| c.suite.quality = 1)),
                    ("High", s.quality == 2, Rc::new(|c| c.suite.quality = 2)),
                    ("Ultra", s.quality == 3, Rc::new(|c| c.suite.quality = 3)),
                ],
            );
            if let Some(q) = l.row("Animation speed", &format!("{}% of the Appearance speed", s.tempo), 230.) {
                l.ui.slider(rect(q.right() - 220., q.cy() - 15., 220., 30.), (s.tempo as f32 - 50.) / 150., None, "Animation speed", Slide::Tempo);
            }
            l.toggle("Reduced motion", "Skip shell transitions and pause interactive wallpaper", s.reduced, |c| c.suite.reduced ^= true);
            l.pick(
                "Wallpaper FPS",
                "",
                &[
                    ("15", s.fps == 15, Rc::new(|c| c.suite.fps = 15)),
                    ("30", s.fps == 30, Rc::new(|c| c.suite.fps = 30)),
                    ("60", s.fps == 60, Rc::new(|c| c.suite.fps = 60)),
                    ("120", s.fps == 120, Rc::new(|c| c.suite.fps = 120)),
                ],
            );
            l.pick(
                "Background FPS",
                "Wallpaper cap outside desktop",
                &[
                    ("15", s.background_fps == 15, Rc::new(|c| c.suite.background_fps = 15)),
                    ("20", s.background_fps == 20, Rc::new(|c| c.suite.background_fps = 20)),
                    ("30", s.background_fps == 30, Rc::new(|c| c.suite.background_fps = 30)),
                    ("60", s.background_fps == 60, Rc::new(|c| c.suite.background_fps = 60)),
                ],
            );
            l.section("Resources");
            l.toggle("Adaptive rendering", "Skip hidden wallpaper frames behind maximized windows", s.adaptive, |c| c.suite.adaptive ^= true);
            l.toggle("Windows Efficiency Mode", "Trim hidden Windows Search and Start memory every 30 minutes", s.windows_efficiency, |c| c.suite.windows_efficiency ^= true);
            l.toggle("Memory saver", "Limit the shell icon cache and release unused images", s.memory_saver, |c| c.suite.memory_saver ^= true);
            l.toggle("Hardware acceleration", "Prefer GPU painting after restart. May use more memory.", s.hardware_paint, |c| c.suite.hardware_paint ^= true);
            l.toggle("Automatic gaming mode", "Pause background effects when a fullscreen game is detected", cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Readouts => {
            l.toggle("Always show readouts", "Turn off to see them only on hover", cfg.suite.stats_idle, |c| c.suite.stats_idle ^= true);
            l.section("Presets");
            l.pick("Display bar", "", picks!(cfg.suite.bar_metrics,suite.bar_metrics;"Classic"=>7,"Daily"=>127,"System"=>415,"Media"=>4223));
            l.note("The clock stays visible. Choose extra readouts below. Click a readout to open its tab when enabled.");
            for (i, &(name, description)) in crate::pillar::METRICS.iter().enumerate() {
                if i == 0 {
                    l.section("System and network")
                }
                if i == 5 {
                    l.section("Sound and desktop")
                }
                if i == 12 {
                    l.section("Media")
                }
                l.switch(name, description, cfg.suite.bar_metrics & (1 << i) != 0, Act::Set(Rc::new(move |c| c.suite.bar_metrics ^= 1 << i)));
            }
        }
        Page::Dock => {
            let c = &cfg.suite;
            l.section("Dock");
            l.toggle("Center on entry", "Return to your main apps whenever the pointer enters the Island", c.dock_center, |c| c.suite.dock_center ^= true);
            l.pick("Edge scrolling", "", picks!(c.dock_speed,suite.dock_speed;"Slow"=>0,"Normal"=>1,"Fast"=>2));
            l.pick("Show apps", "", picks!(c.dock_mode,suite.dock_mode;"Off"=>0,"Always"=>1,"Hover"=>2));
            l.toggle("Record button", "Click to start recording, then click the square to stop and save", c.dock_record, |c| c.suite.dock_record ^= true);
            l.pick("Icon size", "", picks!(c.dock_size,suite.dock_size;"Small"=>26,"Medium"=>32,"Large"=>38));
            l.pick("Magnification", "", picks!(c.dock_zoom,suite.dock_zoom;"Off"=>0,"Gentle"=>1,"Full"=>2));
            l.section("Liquid Glass 2.0");
            l.toggle("Glass surface", "Shared by the Island and all Canvas widgets", c.island_glass, |c| c.suite.island_glass ^= true);
            if c.island_glass {
                l.pick("Lens", "Edge depth and light response", picks!(c.liquid,suite.liquid;"Flat"=>0,"Soft"=>1,"Deep"=>2));
                l.pick("Finish", "", picks!(c.glass_style,suite.glass_style;"Smoke"=>0,"Ice"=>1,"Prism"=>2));
                l.pick("Opacity", "", picks!(c.glass_opacity,suite.glass_opacity;"45%"=>45,"70%"=>70,"90%"=>90));
            }
            l.section("Add apps");
            l.note("Scroll with the wheel or hover near the outer icons. Move closer to the edge to speed up.");
            l.field("Search apps", "Find an installed app to pin", Field::DockSearch, "App name");
            let q = st.draft(Field::DockSearch).trim().to_lowercase();
            if q.is_empty() || l.filter.is_some() {
                l.section(&format!("Pinned apps   ·   {}", c.dock_apps.len()));
                for group in c.dock_apps.chunks(8).filter(|_| l.filter.is_none()) {
                    let row = l.a.cut_top(62.).inset(0., 3.);
                    if !l.dry {
                        l.ui.card(row);
                        let pitch = ((row.w - 12.) / group.len() as f32).min(54.);
                        for (i, id) in group.iter().enumerate() {
                            let r = rect(row.x + (row.w - pitch * group.len() as f32) / 2. + pitch * i as f32, row.y, pitch, row.h);
                            l.ui.picture(&IconRef::App(id.clone()), r.center(32., 32.));
                            l.ui.spot(r, &st.app_name(id), 9., Act::App(id.clone()));
                        }
                    }
                }
                for (i, id) in c.dock_apps.iter().enumerate() {
                    let move_pin = |d: isize| {
                        Act::Set(Rc::new(move |c| {
                            let pins = &mut c.suite.dock_apps;
                            if i < pins.len() {
                                let to = (i as isize + d).rem_euclid(pins.len() as isize) as usize;
                                pins.swap(i, to);
                            }
                        }))
                    };
                    let key = id.clone();
                    let anchor = id.clone();
                    let home = Act::Set(Rc::new(move |c| {
                        c.suite.dock_center = true;
                        c.suite.dock_anchor = anchor.clone();
                    }));
                    l.choose(
                        &st.app_name(id),
                        "",
                        &[
                            ("Center".into(), c.dock_center && c.dock_anchor == *id, home),
                            ("Left".into(), false, move_pin(-1)),
                            ("Right".into(), false, move_pin(1)),
                            ("Remove".into(), false, Act::Set(Rc::new(move |c| c.suite.dock_apps.retain(|k| k != &key)))),
                        ],
                    );
                }
            }
            if l.filter.is_none() {
                let pinned = c.dock_apps.iter().collect::<std::collections::HashSet<_>>();
                let mut apps = st.apps.iter().filter(|a| !pinned.contains(&a.id) && a.name.to_lowercase().contains(&q)).collect::<Vec<_>>();
                apps.sort_by_key(|a| (!a.id.starts_with("smooth:"), a.name.to_lowercase()));
                if q.is_empty() {
                    l.section("All available apps");
                }
                if apps.is_empty() {
                    l.note("No matching apps.")
                }
                for a in apps {
                    let id = a.id.clone();
                    l.button(
                        &a.name,
                        "",
                        "Pin",
                        Act::Set(Rc::new(move |c| {
                            if !c.suite.dock_apps.contains(&id) {
                                c.suite.dock_apps.push(id.clone());
                                if c.suite.dock_mode == 0 {
                                    c.suite.dock_mode = 1;
                                }
                            }
                        })),
                    );
                }
            }
        }
        Page::Performance => {
            l.toggle("Island gestures", "Drag tabs to reorder · wheel over an expanded card to switch views", cfg.suite.island_swipe, |c| c.suite.island_swipe ^= true);
            l.toggle("Always show on desktop", "Keep the Island and widgets behind windowed apps", cfg.suite.keep_desktop, |c| c.suite.keep_desktop ^= true);
            l.button("Island dock & glass", "Pin apps, adjust hover zoom and style the glass", "Edit", Act::Open(What::Settings(Page::Dock)));
            l.button("Island display bar", "Choose live readouts beside the clock", "Edit", Act::Open(What::Settings(Page::Readouts)));
            l.button("Custom shortcuts", "Pin apps, commands and folders to the Island", "Edit", Act::Open(What::Settings(Page::Customize)));
            l.section("Layout and animation");
            l.pick("Tab layout", "", picks!(cfg.suite.island_columns,suite.island_columns;"Balanced"=>5,"Compact"=>4,"Wide"=>3));
            l.pick("Animation speed", "", picks!(cfg.suite.island_speed,suite.island_speed;"Slow"=>65,"Normal"=>100,"Fast"=>150));
            l.pick("Easing", "", picks!(cfg.suite.island_curve,suite.island_curve;"Instant"=>0,"Smooth"=>1,"Soft"=>2));
            l.toggle("Auto priority", "Transfers and recordings first", cfg.suite.activity_priority, |c| c.suite.activity_priority ^= true);
            l.toggle("File progress", "Smooth Explorer operations", cfg.suite.transfer_badge, |c| c.suite.transfer_badge ^= true);
            l.toggle("Microphone indicator", "Show the active app", cfg.suite.island_mic, |c| c.suite.island_mic ^= true);
            l.toggle("Spotify waveform", "Live playback levels", cfg.suite.island_wave, |c| c.suite.island_wave ^= true);
            l.section("Visible tabs");
            for i in crate::pillar::order(&cfg.suite) {
                l.switch(
                    crate::pillar::TABS[i],
                    "Show on Dynamic Island",
                    crate::pillar::visible(&cfg.suite, i),
                    Act::Set(Rc::new(move |c| {
                        let mut mask = c.suite.hidden_tabs & 1023;
                        if mask == 1023 {
                            mask &= !(1 << 3)
                        }
                        if mask ^ (1 << i) != 1023 {
                            c.suite.hidden_tabs = mask ^ (1 << i);
                        }
                    })),
                );
            }
            l.section("Desktop");
            l.toggle("Dynamic Island", "Desktop only. Hover for stats or click to expand.", cfg.suite.island, |c| c.suite.island ^= true);
            l.pick(
                "Island theme",
                "Glass lets the wallpaper show through",
                &[("Solid", !cfg.suite.island_glass, Rc::new(|c| c.suite.island_glass = false)), ("Glass", cfg.suite.island_glass, Rc::new(|c| c.suite.island_glass = true))],
            );
            l.toggle("Stats at rest", "Keep your selected readouts visible without hovering", cfg.suite.stats_idle, |c| c.suite.stats_idle ^= true);
            l.toggle("Activity", "Briefly show track, volume and capture updates", cfg.suite.events, |c| c.suite.events ^= true);
            l.toggle("History graphs", "See recent CPU, GPU and memory usage on the System tab", cfg.suite.graphs, |c| c.suite.graphs ^= true);
            l.toggle("Hardware details", "Show GPU memory and uptime on the System tab", cfg.suite.hardware, |c| c.suite.hardware ^= true);
            l.toggle("Notification summaries", "Show the sending app in island activity", cfg.suite.island_notifications, |c| c.suite.island_notifications ^= true);
            l.toggle("Network speeds", "Show transfer rates in System and router latency in Activity", cfg.suite.traffic, |c| c.suite.traffic ^= true);
            l.pick(
                "Position",
                "",
                &[
                    ("Left", cfg.suite.position == 0, Rc::new(|c| c.suite.position = 0)),
                    ("Center", cfg.suite.position == 1, Rc::new(|c| c.suite.position = 1)),
                    ("Right", cfg.suite.position == 2, Rc::new(|c| c.suite.position = 2)),
                ],
            );
            l.pick(
                "Top margin",
                "",
                &[
                    ("6 px", cfg.suite.offset == 6, Rc::new(|c| c.suite.offset = 6)),
                    ("14 px", cfg.suite.offset == 14, Rc::new(|c| c.suite.offset = 14)),
                    ("32 px", cfg.suite.offset == 32, Rc::new(|c| c.suite.offset = 32)),
                ],
            );
            l.section("Performance");
            l.note(&format!("Smooth Suite   ·   {:.1}% CPU   ·   {:.0} MB working set", st.stats.suite_cpu * 100., st.stats.suite_memory as f64 / 1048576.));
            l.note("The island samples once per second on the desktop. GPU shows the busiest Windows GPU engine. A dash means no counter is available.");
            l.section("Island integrations");
            l.toggle("Discord keybinds", "Set F13 to Toggle Mute and F14 to Toggle Deafen in Discord first", cfg.suite.discord_keys, |c| c.suite.discord_keys ^= true);
            l.button("Local lyrics", "Add Artist - Title.lrc files to Music / Lyrics", "Folder", Act::LyricsFolder);
            l.section("Island tabs");
            l.note("Use Up and Down to reorder tabs. Clear a custom name to restore the original. One tab always stays visible.");
            for (n, i) in crate::pillar::order(&cfg.suite).into_iter().enumerate() {
                let visible = crate::pillar::visible(&cfg.suite, i);
                let name = crate::pillar::TABS[i];
                let move_tab = |to: usize| {
                    Act::Set(Rc::new(move |c| {
                        let mut order = crate::pillar::order(&c.suite);
                        order.swap(n, to);
                        c.suite.tab_order = order;
                    }))
                };
                let toggle = Act::Set(Rc::new(move |c| {
                    let mut mask = c.suite.hidden_tabs & 1023;
                    if mask == 1023 {
                        mask &= !(1 << 3)
                    }
                    if mask ^ (1 << i) != 1023 {
                        c.suite.hidden_tabs = mask ^ (1 << i);
                    }
                }));
                l.choose(
                    &format!("{}. {name}", n + 1),
                    "Island tab",
                    &[("Up".into(), false, move_tab((n + 9) % 10)), ("Down".into(), false, move_tab((n + 1) % 10)), (if visible { "Hide" } else { "Show" }.into(), visible, toggle)],
                );
                l.field(&format!("{name} label"), "Up to 12 characters", Field::IslandName(i), name);
            }
        }
        Page::Video => {
            let s = &cfg.suite;
            l.section("Primary display");
            if crate::video::active() {
                l.button("Recording in progress", "Ctrl + Shift + F9 saves the current video", "Stop & save", Act::Record(false));
            } else {
                l.button("Screen recording", "Ctrl + Shift + F9 starts or stops recording", "Record", Act::Record(false));
                l.button("Timed clip", &format!("Ctrl + Shift + F10 records the next {} seconds", s.clip_seconds), "Start clip", Act::Record(true));
            }
            if let Some(q) = l.row("Clip duration", &format!("{} min {} sec", s.clip_seconds / 60, s.clip_seconds % 60), 230.) {
                l.ui.slider(rect(q.right() - 220., q.cy() - 15., 220., 30.), (s.clip_seconds as f32 - 1.) / 299., None, "Clip duration", Slide::ClipSeconds);
            }
            l.button("Smooth Photos", "Browse screenshots and trim recordings", "Open", Act::Photos);
            l.section("Smooth Rewind");
            l.toggle("Keep a replay buffer", "Continuously record the primary display while Smooth runs", s.rewind, |c| c.suite.rewind ^= true);
            if s.rewind {
                l.pick(
                    "History",
                    "",
                    &[
                        ("15 s", s.rewind_seconds == 15, Rc::new(|c| c.suite.rewind_seconds = 15)),
                        ("30 s", s.rewind_seconds == 30, Rc::new(|c| c.suite.rewind_seconds = 30)),
                        ("1 min", s.rewind_seconds == 60, Rc::new(|c| c.suite.rewind_seconds = 60)),
                        ("5 min", s.rewind_seconds == 300, Rc::new(|c| c.suite.rewind_seconds = 300)),
                    ],
                );
                l.button("Save previous gameplay", if s.video_keys { "Ctrl + Shift + F8 or click RWD on the bar" } else { "Click RWD on the bar" }, "Save replay", Act::Replay);
            }
            l.section("Video settings");
            l.pick(
                "Resolution",
                "",
                &[
                    ("720p", s.video_height == 720, Rc::new(|c| c.suite.video_height = 720)),
                    ("1080p", s.video_height == 1080, Rc::new(|c| c.suite.video_height = 1080)),
                    ("1440p", s.video_height == 1440, Rc::new(|c| c.suite.video_height = 1440)),
                ],
            );
            l.pick("Frame rate", "", &[("30 FPS", s.video_fps == 30, Rc::new(|c| c.suite.video_fps = 30)), ("60 FPS", s.video_fps == 60, Rc::new(|c| c.suite.video_fps = 60))]);
            l.pick(
                "Bitrate",
                "Smaller files at lower rates",
                &[
                    ("4 Mbps", s.video_mbps == 4, Rc::new(|c| c.suite.video_mbps = 4)),
                    ("8 Mbps", s.video_mbps == 8, Rc::new(|c| c.suite.video_mbps = 8)),
                    ("16 Mbps", s.video_mbps == 16, Rc::new(|c| c.suite.video_mbps = 16)),
                    ("32 Mbps", s.video_mbps == 32, Rc::new(|c| c.suite.video_mbps = 32)),
                ],
            );
            l.toggle("System audio", "Record the default playback device in stereo", s.video_sound, |c| c.suite.video_sound ^= true);
            l.toggle("Show cursor", "Include the mouse pointer in the video", s.video_cursor, |c| c.suite.video_cursor ^= true);
            l.toggle("Recording shortcuts", "Ctrl + Shift + F9 or F10", s.video_keys, |c| c.suite.video_keys ^= true);
            l.button("Saved videos", r"Pictures\Videos  ·  H.264 MP4", "Open folder", Act::Videos);
            l.note("Settings apply to the next recording. You can also stop a recording by right-clicking the taskbar.");
        }
        Page::Studio => {
            l.section("Capture");
            l.button("Screenshot Studio", "Drag a region, F for all screens or W for a window", "Capture", Act::Capture(250));
            l.button("Delayed capture", "Arrange your windows first", "3 seconds", Act::Capture(3000));
            l.toggle("Win + Shift + S", "Use Smooth Suite for screen captures", cfg.suite.capture, |c| c.suite.capture ^= true);
            l.toggle("Print Screen", "Open the capture overlay", cfg.suite.print, |c| c.suite.print ^= true);
            l.section("Output");
            l.toggle("Quick copy", "Copy and close after selection. Turn off to edit first.", cfg.suite.auto_copy, |c| c.suite.auto_copy ^= true);
            l.toggle("Capture preview", "Click the notification to edit a copied screenshot", cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.toggle("Save selections", "Keep an original PNG for each capture", cfg.suite.auto_save, |c| c.suite.auto_save ^= true);
            l.button("Capture history", "Thumbnails from clipboard history when enabled", "Browse", Act::ShotHistory);
            l.button("Saved screenshots", "Pictures / Screenshots", "Open folder", Act::Gallery);
            l.note("Ctrl+C copies edits. Ctrl+S saves a PNG. Ctrl+Z and Ctrl+Y undo and redo. Escape closes the editor.");
        }
        Page::Wallpaper => {
            l.section("Interactive wallpaper");
            l.pick("Scene", "", picks!(cfg.suite.scene,suite.scene;"Stars"=>0,"Orbit"=>1,"Rain"=>2,"Aurora"=>3));
            l.note("Move your pointer to bend the scene. Hold and drag for a stronger current.");
            l.toggle("Desktop context menu", "Shift + right-click for the Windows menu", cfg.suite.desktop_menu, |c| c.suite.desktop_menu ^= true);
            l.toggle("Stars behind taskbar", "Keep the wallpaper visible behind the bar outside fullscreen", cfg.suite.always_desktop, |c| c.suite.always_desktop ^= true);
            l.toggle("Live wallpaper", "Render the selected scene behind desktop icons", cfg.bar.stars, |c| c.bar.stars ^= true);
            l.pick(
                "Frame rate",
                "Frames per second",
                &[
                    ("15", cfg.suite.fps == 15, Rc::new(|c| c.suite.fps = 15)),
                    ("30", cfg.suite.fps == 30, Rc::new(|c| c.suite.fps = 30)),
                    ("60", cfg.suite.fps == 60, Rc::new(|c| c.suite.fps = 60)),
                    ("120", cfg.suite.fps == 120, Rc::new(|c| c.suite.fps = 120)),
                ],
            );
            l.pick(
                "Density",
                "",
                &[
                    ("Light", cfg.suite.density == 50, Rc::new(|c| c.suite.density = 50)),
                    ("Normal", cfg.suite.density == 100, Rc::new(|c| c.suite.density = 100)),
                    ("Dense", cfg.suite.density == 160, Rc::new(|c| c.suite.density = 160)),
                ],
            );
            l.pick(
                "Speed",
                "",
                &[
                    ("Slow", cfg.suite.speed == 50, Rc::new(|c| c.suite.speed = 50)),
                    ("Normal", cfg.suite.speed == 100, Rc::new(|c| c.suite.speed = 100)),
                    ("Fast", cfg.suite.speed == 150, Rc::new(|c| c.suite.speed = 150)),
                ],
            );
            l.pick(
                "Scene color",
                "",
                &[
                    ("White", cfg.suite.tint == 0, Rc::new(|c| c.suite.tint = 0)),
                    ("Ice", cfg.suite.tint == 1, Rc::new(|c| c.suite.tint = 1)),
                    ("Lilac", cfg.suite.tint == 2, Rc::new(|c| c.suite.tint = 2)),
                ],
            );
            l.toggle("Audio response", "Pulse with the Spotify visualizer", cfg.suite.reactive, |c| c.suite.reactive ^= true);
            l.toggle("Shooting stars", "", cfg.suite.shooting, |c| c.suite.shooting ^= true);
            l.toggle("Constellations", "Connect stars near the pointer", cfg.suite.lines, |c| c.suite.lines ^= true);
        }
        Page::Audio => {
            use smooth_platform::audio::Cmd;
            let sound = &st.sound;
            l.section("Playback");
            let levels = st.levels;
            if l.filter.is_none() {
                let meter = l.a.cut_top(58.);
                if !l.dry {
                    let track = meter.inset(0., 3.);
                    l.ui.card(track);
                    l.ui.text("Output spectrum", rect(track.x + ROW_PAD, track.y, 132., track.h), 14., 500, l.ui.c.text);
                    let width = (track.w - 180.) / levels.len() as f32;
                    for (i, level) in levels.iter().enumerate() {
                        let h = 3. + level.clamp(0., 1.) * 27.;
                        let x = track.x + 160. + i as f32 * width;
                        l.ui.p.fill(rect(x, track.cy() - h * 0.5, width - 5., h), h.min(10.) * 0.5, l.ui.c.dim);
                    }
                }
            }
            l.choose(
                &format!("Volume · {:.0}%", sound.volume * 100.),
                "Master output",
                &[
                    ("−5".into(), false, Act::AudioCmd(Cmd::Step(-5))),
                    (if sound.muted { "Unmute" } else { "Mute" }.into(), sound.muted, Act::AudioCmd(Cmd::ToggleMute)),
                    ("+5".into(), false, Act::AudioCmd(Cmd::Step(5))),
                ],
            );
            if let Some(b) = sound.balance {
                let balance = match b.cmp(&0) {
                    std::cmp::Ordering::Equal => "Centered".to_owned(),
                    std::cmp::Ordering::Less => format!("{}% left", b.abs()),
                    _ => format!("{b}% right"),
                };
                l.choose(
                    "Stereo balance",
                    &balance,
                    &[
                        ("Left".into(), false, Act::AudioCmd(Cmd::Balance(b - 10))),
                        ("Center".into(), b == 0, Act::AudioCmd(Cmd::Balance(0))),
                        ("Right".into(), false, Act::AudioCmd(Cmd::Balance(b + 10))),
                    ],
                );
            }
            if let Some((v, m, peak)) = sound.mic {
                l.choose(
                    &format!("Microphone · {v}%"),
                    &format!("Input peak · {peak}%"),
                    &[
                        ("−5".into(), false, Act::AudioCmd(Cmd::MicStep(-5))),
                        (if m { "Unmute" } else { "Mute" }.into(), m, Act::AudioCmd(Cmd::MicMute)),
                        ("+5".into(), false, Act::AudioCmd(Cmd::MicStep(5))),
                    ],
                );
            }
            for d in &sound.devices {
                l.button(&d.name, "Output device", if d.id == sound.device { "Active" } else { "Select" }, Act::Output(d.id.clone()));
            }
            l.section("Mixer and devices");
            l.button("Output and app volumes", "Select speakers and mix open apps", "Mixer", Act::Open(What::Quick(Quick::Sound)));
            l.button("Microphone", "Choose an input and test the level", "Input", Act::Url("ms-settings:sound".into()));
        }
        Page::Storage => {
            use crate::storage::*;
            use std::sync::atomic::Ordering::Relaxed;
            if l.filter.is_some() {
                l.button("Smooth Storage", "Scan drives, review disk health and temporary files", "Open", Act::Open(What::Settings(Page::Storage)));
                return;
            }
            let busy = RUN.load(Relaxed);
            l.section("Local storage");
            if busy {
                l.button("Scanning · checking matching sizes", "No files will be deleted", "Stop", Act::ScanDisk(String::new()));
            } else {
                for (path, status) in drives() {
                    l.button(&path, &status, "Scan", Act::ScanDisk(path.clone()));
                }
                if let Ok(home) = std::env::var("USERPROFILE") {
                    l.button("Personal files", &home, "Scan", Act::ScanDisk(home.clone()));
                }
            }
            l.switch("Fast scan", "Uses more disk bandwidth", FAST.load(Relaxed), Act::ScanSpeed);
            l.button("Temporary files", "Review cleanup in Windows Storage", "Review", Act::Url("ms-settings:storagesense".into()));
            l.button("Disk health", "View available disk information in Windows", "Details", Act::Url("ms-settings:disksandvolumes".into()));
            let r = REPORT.lock().unwrap();
            if !r.title.is_empty() {
                l.section(&r.title);
                l.note("Largest folders, file types and files · Up to 10 duplicate pairs of 1 MB or larger. Hard links may share space.");
                for (title, sub, path) in &r.rows {
                    l.button(title, sub, "Folder", Act::Url(path.to_string_lossy().into_owned()));
                }
            }
        }
        Page::Customize => {
            l.section("Island shortcuts");
            l.note("Enter an app, command or folder. Use Name | target for a custom label. Leave a slot empty to remove it.");
            for i in 0..6 {
                l.field(&format!("Shortcut {}", i + 1), "Opens from the Island", Field::Shortcut(i), "Files | files");
            }
            l.section("Desktop right-click menu");
            l.note("Move entries up or down. Smooth settings stays available. Empty shortcuts are skipped.");
            for (n, k) in super::menu::menu_order(&cfg.suite).into_iter().enumerate() {
                let title = if k < 8 { super::menu::DESKTOP[k].to_string() } else { format!("Shortcut {}", k - 7) };
                let move_item = |to| {
                    Act::Set(Rc::new(move |c| {
                        let mut order = super::menu::menu_order(&c.suite);
                        order.swap(n, to);
                        c.suite.menu_order = order;
                    }))
                };
                let mut choices = vec![("Up".into(), false, move_item((n + 13) % 14)), ("Down".into(), false, move_item((n + 1) % 14))];
                let shown = cfg.suite.menu_hidden & (1 << k) == 0;
                if k != 7 {
                    choices.push((if shown { "Hide" } else { "Show" }.into(), false, Act::Set(Rc::new(move |c| c.suite.menu_hidden ^= 1 << k))))
                }
                l.choose(&title, if shown { "Visible" } else { "Hidden" }, &choices);
            }
        }
        Page::Workshop => {
            l.section("Materials");
            l.note("Changes apply immediately. Save your current look in a slot before experimenting.");
            for (name, glass, tint, hex, blur) in [
                ("Charcoal", Glass::Solid, 0.6, "#505050", 0),
                ("Frosted", Glass::Live, 0.58, "#91ACCC", 2),
                ("Clear glass", Glass::Live, 0.30, "#999999", 0),
                ("Wallpaper", Glass::Wallpaper, 0.70, "", 1),
            ] {
                l.button(
                    name,
                    "Material preset",
                    "Apply",
                    Act::Set(Rc::new(move |c| {
                        c.look.glass = glass;
                        c.look.tint = tint;
                        c.look.accent = hex.to_owned();
                        c.look.blur = blur;
                        c.suite.island_glass = glass == Glass::Live;
                    })),
                );
            }
            l.section("Animation presets");
            for (name, speed, style, reduced) in [
                ("Instant", MotionSpeed::Normal, MotionStyle::Calm, true),
                ("Minimal", MotionSpeed::Snappy, MotionStyle::Calm, false),
                ("Smooth", MotionSpeed::Normal, MotionStyle::Calm, false),
                ("Spring", MotionSpeed::Normal, MotionStyle::Springy, false),
            ] {
                l.button(
                    name,
                    "Panels, dock, widgets and Island",
                    "Apply",
                    Act::Set(Rc::new(move |c| {
                        c.look.speed = speed;
                        c.look.style = style;
                        c.suite.reduced = reduced;
                        c.suite.tempo = if name == "Minimal" { 120 } else { 100 };
                        c.suite.island_curve = if reduced {
                            0
                        } else if name == "Spring" {
                            2
                        } else {
                            1
                        };
                        c.suite.island_speed = 100;
                    })),
                );
            }
            l.section("Independent accents");
            for (i, name) in ["Taskbar", "Context menus", "Dynamic Island", "Explorer, Tasks and Settings"].into_iter().enumerate() {
                l.field(name, "Leave blank to inherit", Field::Component(i), "#RRGGBB");
            }
            l.section("Theme files");
            l.button("Export current theme", "Documents / Smooth Themes", "Export", Act::ThemeFile(true));
            l.button("Import theme", "Apply a Smooth theme JSON file", "Browse", Act::ThemeFile(false));
            l.section("Saved themes");
            for i in 0..3 {
                let empty = cfg.suite.themes[i].is_empty();
                let mut buttons = vec![(if empty { "Save" } else { "Replace" }.into(), false, Act::ThemeSlot(i, true))];
                if !empty {
                    buttons.push(("Apply".into(), true, Act::ThemeSlot(i, false)))
                }
                l.choose(&format!("Theme {}", i + 1), if empty { "Empty" } else { "Saved on this PC" }, &buttons);
            }
        }
        Page::Transfers => {
            l.section("Smooth Explorer");
            let active = rust_explorer::transfer();
            let running = active.is_some();
            if let Some(t) = active.or_else(rust_explorer::last_transfer) {
                let status = if running {
                    if t.paused {
                        "Paused"
                    } else {
                        "Active"
                    }
                } else if rust_explorer::last_failed() {
                    "Failed"
                } else if rust_explorer::last_cancelled() {
                    "Cancelled"
                } else {
                    "Finished"
                };
                l.note(&format!("{}   ·   {}   ·   {}%", t.what, status, t.pct));
                if l.filter.is_none() {
                    let r = l.a.cut_top(20.).inset(4., 6.);
                    if !l.dry {
                        l.ui.p.fill(r, 4., l.ui.c.raised);
                        let width = r.w * t.pct.min(100) as f32 / 100.;
                        if width > 0. {
                            l.ui.p.fill(rect(r.x, r.y, width, r.h), 4., if t.paused { l.ui.c.dim } else { l.ui.c.accent });
                        }
                    }
                }
                l.note(&format!("{} / {} files   ·   {:.1} / {:.1} MB", t.files, t.total_files, t.bytes as f64 / 1048576., t.total_bytes as f64 / 1048576.));
                l.note(&t.current);
                if running {
                    if !t.paused {
                        l.note(&format!("{:.1} MB/s   ·   {}", t.speed as f64 / 1048576., t.eta.map_or("Estimating".into(), |s| format!("{} remaining", transfer_time(s)))));
                    }
                    l.button("Transfer controls", "Pause or resume this operation", if t.paused { "Resume" } else { "Pause" }, Act::Transfer(t.started, Some(!t.paused)));
                    l.button("Cancel transfer", "Stop the current operation", "Cancel", Act::Transfer(t.started, None));
                }
            } else {
                l.note("Copy, move or extract files in Smooth Explorer to see progress here.")
            }
            l.button("Smooth Explorer", "Browse files", "Open", Act::Shortcut("files".into()));
            let history = rust_explorer::transfer_history();
            if history.len() > usize::from(!running) {
                l.section("Earlier this session");
                for line in history.into_iter().skip(usize::from(!running)) {
                    l.note(&line);
                }
            }
        }
        Page::Uninstaller => {
            if !st.leftovers.is_empty() {
                l.section("Folders to review");
                l.note("These locations still contain files after uninstalling. Other apps may share them.");
                for (name, dir) in &st.leftovers {
                    l.button(name, dir, "Inspect", Act::Open(What::Menu(Menu::File(dir.clone()))));
                }
            }
            l.section("Installed apps");
            l.note("Review the app before uninstalling. Windows or the publisher may ask for confirmation.");
            let mut apps = st.apps.iter().filter(|a| !matches!(a.remove, smooth_core::removal::Remove::No)).collect::<Vec<_>>();
            if apps.is_empty() {
                l.note("No removable apps in the current Smooth catalog.")
            }
            apps.sort_by(|a, b| a.name.cmp(&b.name));
            apps.dedup_by(|a, b| a.remove == b.remove);
            for a in apps {
                l.button(&a.name, &a.place, "Review", Act::Open(What::Menu(Menu::Uninstall(a.id.clone()))));
            }
        }
        Page::Utilities => {
            collection::tools(l);
            l.section("Files and applications");
            l.button("File transfers", "Progress, speed, pause and cancel", "Open", Act::Open(What::Settings(Page::Transfers)));
            l.button("Smooth Uninstaller", "Review and remove installed applications", "Open", Act::Open(What::Settings(Page::Uninstaller)));
            l.button("Smooth Peek", "Or press Space in Explorer for a preview", "Browse", Act::DeskTool(2));
            l.button("Smooth PDF", "Read PDFs with paging and zoom", "Browse", Act::DeskTool(1));
            l.pick("Color format", "", picks!(cfg.suite.pick_rgb,suite.pick_rgb;"HEX"=>false,"RGB"=>true));
            l.button("Smooth Color Picker", "Copy a color from the screen", "Pick", Act::ColorPicker);
            l.section("Smooth Converter");
            l.note("Saves a separate copy next to the source. Media support depends on installed Windows codecs.");
            for (i, title, sub) in [
                (3, "PNG image", "Image up to 8192 px or first PDF page"),
                (4, "MP4 video", "1080p profile"),
                (5, "MP3 audio", "Audio or video soundtrack"),
                (6, "UTF-8 text", "UTF-8 or UTF-16 with BOM, up to 4 MB"),
            ] {
                l.button(title, sub, "Browse", Act::DeskTool(i));
            }
            l.section("More utilities");
            l.button("Shortcuts & desktop menu", "Edit Island launchers and desktop right-click actions", "Edit", Act::Open(What::Settings(Page::Customize)));
            l.section("Smooth Suite");
            l.button("Smooth Storage", "Scan drives, find duplicates and review disk usage", "Open", Act::Open(What::Settings(Page::Storage)));
            l.button("Smooth Audio", "Adjust speakers, balance and microphone levels", "Open", Act::Open(What::Settings(Page::Audio)));
            l.button("Smooth Remote", "Share with a phone on your network · F8 stops", if crate::remote::active() { "Stop" } else { "Pair" }, Act::Remote);
            l.section("Launcher");
            l.button("Smooth Run", "Win + R opens apps, folders, commands and links", "Open", Act::Open(What::Run));
            l.section("Quick access");
            l.button("Audio mixer", "Output devices and app volumes", "Open", Act::Open(What::Quick(Quick::Sound)));
            l.button("Clipboard", "History, pictures and pinned items", "Open", Act::Open(What::Clips));
            l.toggle("Remember clipboard", "Allow local clipboard history", cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.toggle("Skip password managers", "Ignore copies from KeePass, 1Password, Bitwarden and Dashlane", cfg.suite.skip_vaults, |c| c.suite.skip_vaults ^= true);
            l.pick(
                "Clear unpinned history",
                "Applies to previous copies too",
                &[
                    ("Never", cfg.suite.clipboard_days == 0, Rc::new(|c| c.suite.clipboard_days = 0)),
                    ("1 day", cfg.suite.clipboard_days == 1, Rc::new(|c| c.suite.clipboard_days = 1)),
                    ("7 days", cfg.suite.clipboard_days == 7, Rc::new(|c| c.suite.clipboard_days = 7)),
                ],
            );
            l.button("Notifications", "Open the home panel", "Open", Act::Open(What::Home));
            l.button("Launcher", "Search apps and files", "Search", Act::Open(What::Start));
            l.toggle("Alt + Space", "Open search instead of the Windows window menu", cfg.suite.spotlight, |c| c.suite.spotlight ^= true);
        }
        Page::General => {
            if l.filter.is_none() {
                l.section("Quick access");
                for group in [[Page::Canvas, Page::Dock, Page::Readouts], [Page::Audio, Page::Storage, Page::Customize]] {
                    let area = l.a.cut_top(46.);
                    if !l.dry {
                        for (i, dest) in group.into_iter().enumerate() {
                            let w = area.w / 3.;
                            let r = rect(area.x + i as f32 * w, area.y, w, area.h).inset(3., 3.);
                            let name = match dest {
                                Page::Customize => "Shortcuts",
                                Page::Readouts => "Island display",
                                _ => page(dest).1,
                            };
                            l.ui.card(r);
                            l.ui.spot(r, name, 12., Act::Open(What::Settings(dest)));
                            let mut a = r.inset(10., 0.);
                            l.ui.p.icon(page(dest).0, a.cut_left(24.), 15., l.ui.c.dim);
                            l.ui.text(name, a, 13., 600, l.ui.c.text);
                        }
                    }
                }
            }
            l.section("Overview");
            if l.filter.is_none() && st.stats.mem_total != 0 {
                let area = l.a.cut_top(76.);
                if !l.dry {
                    let metrics = [
                        ("PC · CPU", format!("{:.0}%", st.stats.cpu * 100.)),
                        ("PC · RAM", format!("{:.0}%", 100. * st.stats.mem_used as f64 / st.stats.mem_total as f64)),
                        ("Suite · CPU", format!("{:.1}%", st.stats.suite_cpu * 100.)),
                        ("Suite · RAM", format!("{:.0} MB", st.stats.suite_memory as f64 / 1048576.)),
                    ];
                    for (i, (name, value)) in metrics.iter().enumerate() {
                        let col = (area.w + 6.) / 4.;
                        let card = rect(area.x + col * i as f32, area.y + 3., col - 6., area.h - 6.);
                        l.ui.card(card);
                        let q = card.inset(12., 0.);
                        l.ui.text(name, rect(q.x, q.y + 8., q.w, 20.), 12.5, 500, l.ui.c.dim);
                        l.ui.text(value, rect(q.x, q.y + 28., q.w, 32.), if col < 124. { 16. } else { 20. }, 600, l.ui.c.text);
                    }
                }
            }
            l.toggle("Dynamic Island", "Click the desktop clock for stats, media and timers", cfg.suite.island, |c| c.suite.island ^= true);
            l.button("Screenshot Studio", "Capture and annotate", "Capture", Act::Capture(250));
            l.button("Utilities", "Smooth Remote, Storage, Audio and clipboard", "Open", Act::Open(What::Settings(Page::Utilities)));
            l.section(tr("Basics"));
            let all = smooth_core::i18n::locales();
            let label = smooth_core::i18n::find(&cfg.general.language).map_or(tr("Auto"), |l| l.name());
            let widest = all.iter().map(|l| l.name()).chain([tr("Auto")]).map(|n| l.ui.p.measure(n, 13.0, 600)).fold(0.0, f32::max);
            l.select(tr("Language"), "", label, widest, Menu::Language);
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides the bar in full-screen games. Win and Alt+Tab follow your shortcut settings"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Look => {
            l.button("Theme Studio", "Materials, motion, component colors and saved looks", "Open", Act::Open(What::Settings(Page::Workshop)));
            l.section("Material editor");
            l.pick("Corners", "Panel shape", picks!(cfg.look.corner,look.corner;"Tight"=>0,"Soft"=>1,"Round"=>2));
            l.pick("Shadow", "Depth behind panels", picks!(cfg.look.shade,look.shade;"Off"=>0,"Soft"=>1,"Deep"=>2));
            l.pick("Border", "Edge highlight", picks!(cfg.look.border,look.border;"Off"=>0,"Subtle"=>1,"Bright"=>2));
            if cfg.look.glass == Glass::Live {
                l.pick("Live blur", "Background softness", picks!(cfg.look.blur,look.blur;"Low"=>0,"Normal"=>1,"High"=>2));
            }
            l.section(tr("Glass"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
            }
            accent(l);
            if l.accept("Custom accent", "Color wheel brightness opacity hex") {
                super::accent::entry(l.ui, l.a.cut_top(68.).inset(0., 3.), l.dry);
            }
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.section(tr("Motion"));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Bar => {
            l.section("Taskbar theme");
            l.pick("Style", "", picks!(cfg.bar.wisp,bar.wisp;"Smooth"=>false,"Wisp"=>true));
            if cfg.bar.wisp {
                l.section("Wisp · System Monitor");
                l.pick("Dock", "", picks!(cfg.bar.wisp_monitor,bar.wisp_monitor;"Off"=>0,"Graph"=>1,"Both"=>2,"Number"=>3));
                if cfg.bar.wisp_monitor != 0 {
                    l.pick("Show", "Click the monitor to open Task Manager", picks!(cfg.bar.wisp_memory,bar.wisp_memory;"CPU"=>false,"Memory"=>true));
                    l.pick("Update every", "48 samples", picks!(cfg.bar.wisp_interval,bar.wisp_interval;"1s"=>1,"2s"=>2,"5s"=>5));
                    l.pick("High CPU alert", "After 30 seconds", picks!(cfg.bar.wisp_alert,bar.wisp_alert;"Off"=>0,"80%"=>80,"90%"=>90,"95%"=>95));
                }
            }
            l.section(tr("Position"));
            l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top, "Left" => Edge::Left, "Right" => Edge::Right));
            let (first, last) = if cfg.bar.edge.upright() { ("Top", "Bottom") } else { ("Left", "Right") };
            l.pick(
                "Start and pinned apps",
                "Position of the Windows button and app icons",
                picks!(cfg.bar.apps_section, bar.apps_section; first => BarSection::Leading, "Middle" => BarSection::Middle, last => BarSection::Trailing),
            );
            l.toggle("One strip of glass", "Use a shared glass background across the taskbar", cfg.bar.glass_strip, |c| c.bar.glass_strip ^= true);
            l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            if cfg.bar.all_screens {
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
            }
            if !cfg.bar.edge.upright() {
                l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
            }
            l.pick(
                tr("Hide by itself"),
                tr("Touch the screen edge to bring it back"),
                picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
            );
            match cfg.bar.hide {
                Hide::Never => l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true),
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
            }
            l.section("Layout");

            if !cfg.bar.wisp {
                if !cfg.bar.glass_strip {
                    l.toggle("Transparent", "Hide the pill backgrounds around taskbar icons", cfg.bar.transparent, |c| c.bar.transparent ^= true);
                }
                if !cfg.bar.edge.upright() {
                    l.pick(
                        "Spotify and media",
                        "Drag the player to either edge to dock it",
                        picks!(cfg.bar.media_dock, bar.media_dock; "Left" => MediaDock::Left, "Center" => MediaDock::Center, "Join right" => MediaDock::Right),
                    );
                }
                l.toggle("Clock and tray at the end", "Place the status group on the right or at the bottom of a side bar", cfg.bar.status_right, |c| c.bar.status_right ^= true);
            }
            l.toggle("Desktop button", "Show desktop beside the clock", cfg.bar.desktop_button, |c| c.bar.desktop_button ^= true);
            l.toggle("Exhibition stars", "Black desktop with cursor parallax", cfg.bar.stars, |c| c.bar.stars ^= true);
            if let Some(q) = l.row(if cfg.bar.edge.upright() { "Bar width" } else { "Bar height" }, "", 250.0) {
                let h = cfg.bar.height;
                let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                l.ui.slider(slider, (h - 34.0) / 30.0, None, "Bar height", Slide::BarHeight);
                let color = l.ui.c.text;
                l.ui.right(&format!("{} px", h as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
            }
            if !cfg.bar.wisp || cfg.bar.edge.upright() {
                l.section("Island placement");
                let (first, last) = if cfg.bar.edge.upright() { ("Top", "Bottom") } else { ("Left", "Right") };
                for i in cfg.bar.order.iter().copied().filter(|i| !matches!(i, Island::Apps | Island::Media | Island::ShowDesktop | Island::Status) && !(*i == Island::Tray && cfg.bar.status_right)) {
                    let current = cfg.bar.island_sections.get(&i).copied().unwrap_or_default();
                    let choices = [(first, BarSection::Leading), ("Middle", BarSection::Middle), (last, BarSection::Trailing)];
                    let choices = choices.map(|(label, place)| {
                        (
                            label.into(),
                            place == current,
                            Act::Set(Rc::new(move |c| {
                                if place == BarSection::Middle {
                                    c.bar.island_sections.remove(&i);
                                } else {
                                    c.bar.island_sections.insert(i, place);
                                }
                            })),
                        )
                    });
                    l.choose(island_name(i), "", &choices);
                }
            }
            l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
            if !cfg.bar.wisp {
                for i in Island::ALL.iter().copied().filter(|i| !i.fixed() && *i != Island::Tray && *i != Island::ShowDesktop) {
                    let on = cfg.bar.order.contains(&i);
                    l.switch(island_name(i), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) })));
                }
                if cfg.bar.order.contains(&Island::Disk) {
                    l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
                }
            }
        }
        Page::AppsWindows => {
            l.section("Window previews");
            l.toggle("Peek at windows", "Show the live window at its original size and position", cfg.bar.peek_windows, |c| c.bar.peek_windows ^= true);
            l.section(tr("Apps"));
            l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            if let Some(q) = l.row(tr("App icon size"), "", 250.0) {
                let size = cfg.bar.icon_size;
                let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
                l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, tr("App icon size"), Slide::IconSize);
                let color = l.ui.c.text;
                l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
            }
            l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Home => {
            l.section(tr("What the pill opens"));
            l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.section(tr("Start"));
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), "Show a clickable preview for new screenshots", cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section("T3 Code");
            l.pick(
                tr("Agents"),
                if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
            );
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+N, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + N", tr("Notifications")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Win + Ctrl + V", tr("Sound")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Ai => {
            l.section(tr("Where the numbers come from"));
            match st.found.t3 {
                Some(n) => {
                    let sub = format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits"));
                    l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
                }
                None => {
                    l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
                }
            }
            let (now, sub) = match (cfg.ai.claude, st.claude_ready, st.found.claude) {
                (true, true, _) => (Claude::Code, tr("Connected: limits update while you use it")),
                (true, _, true) => (Claude::App, tr("Claude Code also tells when limits start over")),
                (false, _, true) => (Claude::Off, tr("Nothing is read")),
                _ => (Claude::Off, tr("Reads your limits from Claude Code, never your account")),
            };
            let mut ways = vec![(tr("Off"), Claude::Off), (tr("App"), Claude::App), ("Claude Code", Claude::Code)];
            ways.retain(|w| w.1 != Claude::App || st.found.claude);
            l.choose("Claude", sub, &ways.into_iter().map(|(n, c)| (n.to_string(), now == c, Act::Claude(c))).collect::<Vec<_>>());
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits"),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            let on = cfg.bar.order.contains(&Island::Ai);
            l.switch(tr("Show this island"), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Ai) } else { c.bar.order.push(Island::Ai) })));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section(tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.note(tr("Login codes are forgotten when Smooth closes, unless you pin one. Notifications are only read while the home panel, the pill or login codes need them."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What goes online"));
            l.note(tr("GitHub is asked for new versions, unless you switch that off. The rest only if you switch it on: weather (Open-Meteo), calendars at the addresses you add, public contributions from GitHub. Web searches open in your browser."));
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(smooth_core::APP);
            l.note("Pillar by warpirate, adapted for Smooth Suite under the MIT license.");
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own());
            let last = || u.looked.map_or(String::new(), |t| tr("looked at {}").replace("{}", &st.clock(minutes(t))));
            match (&u.stage, u.newer()) {
                (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                (_, Some(r)) => l.button(&title, &tr("Smooth {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
                (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
            }
            l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 321.0) else { return };
    let c = l.ui.c;
    let choices = ["", "windows", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.look.accent.filter(|_| *hex == "windows").map(|c| smooth_core::color::readable(smooth_core::color::rgb(c)));
        let col = own.or(smooth_core::color::Color::parse(hex)).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if !letter.is_empty() {
            l.ui.center(letter, r, 11.0, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        l.ui.spot(
            r,
            name,
            13.0,
            Act::Set(Rc::new(move |c| {
                c.look.accent = v.clone();
                c.look.accent_opacity = 1.;
            })),
        )
        .role = Role::Radio(*hex == cur);
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}
