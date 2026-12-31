//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top, Left, Right });
choice!(BarSection { Middle, Leading, Trailing });

impl Edge {
    pub fn upright(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}
choice!(MediaDock { Left, Center, Right });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    ShowDesktop,
    /// Runtime-only music surface. Its position comes from media_dock.
    #[serde(skip)]
    Media,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::ShowDesktop,
        Island::Media,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status | Island::Media)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub suite: Suite,
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Suite {
    pub canvas: u16,
    pub canvas_snap: bool,
    pub keep_desktop: bool,
    pub canvas_size: u8,
    pub canvas_layout: u8,
    pub weekday_center: bool,
    pub weekday_style: u8,
    pub weekday_spacing: u8,
    pub canvas_lock: bool,
    pub canvas_grid: bool,
    pub designer: [u8; 3],
    pub designer_color: u8,
    pub scene: u8,
    pub liquid: u8,
    pub island_swipe: bool,
    pub pointer_fx: u8,
    pub pointer_apps: bool,
    pub pointer_profiles: BTreeMap<String, u8>,
    pub intro: bool,
    pub rest_minutes: u8,
    pub snap_edges: bool,
    pub library: Vec<String>,
    pub palette_sync: bool,
    pub always_desktop: bool,
    pub rewind: bool,
    pub rewind_seconds: u32,
    pub video_height: u32,
    pub video_fps: u32,
    pub video_mbps: u32,
    pub video_keys: bool,
    pub desktop_menu: bool,
    pub video_sound: bool,
    pub video_cursor: bool,
    pub clip_seconds: u32,
    pub background_fps: u32,
    pub adaptive: bool,
    pub memory_saver: bool,
    pub windows_efficiency: bool,
    pub hardware_paint: bool,
    pub quality: u32,
    pub reduced: bool,
    pub tempo: u32,
    pub island: bool,
    pub island_glass: bool,
    pub tab_names: [String; 10],
    pub tab_order: [usize; 10],
    pub hidden_tabs: u16,
    pub shortcuts: [String; 6],
    pub menu_order: [usize; 14],
    pub menu_hidden: u16,
    pub themes: [String; 3],
    pub pick_rgb: bool,
    pub activity_priority: bool,
    pub island_wave: bool,
    pub island_mic: bool,
    pub transfer_badge: bool,
    pub dock_apps: Vec<String>,
    pub dock_mode: u8,
    pub dock_speed: u8,
    pub dock_center: bool,
    pub dock_anchor: String,
    pub dock_record: bool,
    pub dock_zoom: u8,
    pub dock_size: u8,
    pub glass_style: u8,
    pub glass_opacity: u8,
    pub bar_metrics: u16,
    pub island_columns: usize,
    pub island_speed: u32,
    pub island_curve: u8,
    pub discord_keys: bool,
    pub stats_idle: bool,
    pub graphs: bool,
    pub events: bool,
    pub hardware: bool,
    pub island_notifications: bool,
    pub reactive: bool,
    pub traffic: bool,
    pub capture: bool,
    pub print: bool,
    pub auto_copy: bool,
    pub auto_save: bool,
    pub spotlight: bool,
    pub clipboard_days: u32,
    pub skip_vaults: bool,
    pub tint: u32,
    pub position: u32,
    pub fps: u32,
    pub density: u32,
    pub speed: u32,
    pub shooting: bool,
    pub lines: bool,
    pub offset: u32,
}
impl Default for Suite {
    fn default() -> Self {
        Self {
            canvas: 3,
            canvas_snap: true,
            keep_desktop: false,
            canvas_size: 1,
            canvas_layout: 0,
            weekday_center: false,
            weekday_style: 0,
            weekday_spacing: 1,
            canvas_lock: false,
            canvas_grid: true,
            designer: [0, 1, 2],
            designer_color: 0,
            scene: 0,
            liquid: 1,
            island_swipe: true,
            pointer_fx: 0,
            pointer_apps: false,
            pointer_profiles: BTreeMap::new(),
            intro: true,
            rest_minutes: 0,
            snap_edges: false,
            library: vec![],
            palette_sync: false,
            always_desktop: false,
            rewind: false,
            rewind_seconds: 30,
            video_height: 1080,
            video_fps: 60,
            video_mbps: 8,
            video_cursor: true,
            desktop_menu: true,
            video_sound: true,
            video_keys: true,
            clip_seconds: 30,
            background_fps: 30,
            adaptive: true,
            memory_saver: true,
            windows_efficiency: false,
            hardware_paint: false,
            quality: 2,
            reduced: false,
            tempo: 100,
            stats_idle: false,
            island: true,
            island_glass: false,
            tab_names: Default::default(),
            tab_order: std::array::from_fn(|i| i),
            hidden_tabs: 0,
            shortcuts: Default::default(),
            menu_order: std::array::from_fn(|i| i),
            menu_hidden: 0x3f00,
            themes: Default::default(),
            pick_rgb: false,
            activity_priority: true,
            island_wave: true,
            island_mic: true,
            transfer_badge: true,
            dock_apps: vec![],
            dock_center: true,
            dock_anchor: String::new(),
            dock_speed: 1,
            dock_mode: 1,
            dock_record: true,
            dock_zoom: 2,
            dock_size: 32,
            glass_style: 1,
            glass_opacity: 70,
            bar_metrics: 127,
            island_columns: 5,
            island_speed: 100,
            island_curve: 1,
            discord_keys: false,
            events: true,
            hardware: true,
            island_notifications: false,
            reactive: false,
            graphs: true,
            traffic: true,
            capture: true,
            print: true,
            auto_copy: true,
            auto_save: false,
            spotlight: false,
            clipboard_days: 0,
            skip_vaults: true,
            tint: 0,
            position: 1,
            fps: 30,
            density: 100,
            speed: 100,
            shooting: false,
            lines: false,
            offset: 14,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub component: [String; 4],
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    pub corner: u8,
    pub shade: u8,
    pub border: u8,
    pub blur: u8,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub accent_opacity: f32,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub apps_section: BarSection,
    pub island_sections: std::collections::BTreeMap<Island, BarSection>,
    pub glass_strip: bool,
    pub peek_windows: bool,
    pub wisp: bool,
    pub wisp_monitor: u8,
    pub wisp_memory: bool,
    pub wisp_interval: u8,
    pub wisp_alert: u8,
    pub edge: Edge,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub height: f32,
    pub status_right: bool,
    pub transparent: bool,
    pub media_dock: MediaDock,
    pub desktop_button: bool,
    pub new_desktop_on_bar: bool,
    pub stars: bool,
    pub magnify: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
}

impl Bar {
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub gaming_mode: bool,
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            updates: false,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            component: Default::default(),
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            corner: 1,
            shade: 1,
            border: 1,
            blur: 1,
            accent: String::new(),
            accent_opacity: 1.0,
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            apps_section: BarSection::Middle,
            island_sections: Default::default(),
            glass_strip: false,
            peek_windows: false,
            order: vec![Disk, Memory, Cpu, Status, Pill, Apps, Ai],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            reserve_space: true,
            icon_size: 26.0,
            height: 40.0,
            wisp: false,
            wisp_monitor: 1,
            wisp_memory: false,
            wisp_interval: 2,
            wisp_alert: 0,
            status_right: true,
            transparent: true,
            media_dock: MediaDock::Left,
            desktop_button: true,
            new_desktop_on_bar: true,
            stars: true,
            magnify: true,
            middle_click_closes: false,
            labels: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: true, codes: true, seconds: 6, agents: Agents::Off, shots: true, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { gaming_mode: false, step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, claude: true, codex: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            suite: section(&t, "suite"),
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
        };
        c.repair();
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        let suite = &mut self.suite;
        suite.dock_apps.retain(|id| !id.trim().is_empty());
        suite.dock_size = suite.dock_size.clamp(24, 38);
        suite.glass_opacity = suite.glass_opacity.clamp(35, 95);
        suite.island_columns = suite.island_columns.clamp(3, 5);
        suite.island_curve = suite.island_curve.min(2);
        suite.island_speed = suite.island_speed.clamp(40, 200);
        self.look.blur = self.look.blur.min(2);
        self.look.shade = self.look.shade.min(2);
        self.look.border = self.look.border.min(2);
        suite.quality = suite.quality.min(3);
        suite.tempo = suite.tempo.clamp(50, 200);
        if !matches!(suite.video_height, 720 | 1080 | 1440) {
            suite.video_height = 1080;
        }
        if !matches!(suite.video_fps, 30 | 60) {
            suite.video_fps = 60;
        }
        suite.rewind_seconds = suite.rewind_seconds.clamp(5, 300);
        suite.video_mbps = suite.video_mbps.clamp(4, 50);
        suite.clip_seconds = suite.clip_seconds.clamp(1, 300);
        suite.background_fps = suite.background_fps.clamp(15, 60);
        suite.fps = suite.fps.clamp(15, 120);
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.look.accent_opacity = if self.look.accent_opacity.is_finite() { self.look.accent_opacity.clamp(0., 1.) } else { 1. };
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.bar.wisp_monitor = self.bar.wisp_monitor.min(3);
        if !matches!(self.bar.wisp_interval, 1 | 2 | 5) {
            self.bar.wisp_interval = 2;
        }
        if !matches!(self.bar.wisp_alert, 80 | 90 | 95) {
            self.bar.wisp_alert = 0;
        }
        self.bar.height = if self.bar.height.is_finite() { self.bar.height.round().clamp(34.0, 64.0) } else { 40.0 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn suite_settings_survive_old_configs_and_roundtrip() {
        let mut c = Config::parse("[bar]\nheight = 50.0");
        assert!(c.suite.capture && c.suite.island && !c.suite.auto_save);
        c.suite.island = false;
        c.suite.fps = 60;
        c.suite.auto_copy = false;
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()).suite, c.suite);
    }
    #[test]
    fn custom_bar_defaults_limits_and_persistence() {
        let mut c = Config::parse("[bar]\nheight = 5.0");
        assert_eq!(c.bar.height, 34.0);
        assert!(c.bar.status_right && c.bar.desktop_button && c.bar.stars);
        assert!(c.bar.transparent);
        c.bar.transparent = false;
        c.bar.height = 75.0;
        c.bar.status_right = false;
        c.bar.stars = false;
        assert!(c.bar.new_desktop_on_bar);
        c.bar.new_desktop_on_bar = false;
        c.bar.desktop_button = false;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(saved.bar.height, 64.0);
        assert!(!saved.bar.transparent);
        assert!(!saved.bar.new_desktop_on_bar);
        assert!(!saved.bar.status_right && !saved.bar.stars && !saved.bar.desktop_button);
    }

    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
}
