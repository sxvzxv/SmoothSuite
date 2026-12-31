use crate::suite::notice;
use std::{
    collections::{BTreeSet, HashMap, VecDeque},
    path::PathBuf,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};
use windows::Win32::{NetworkManagement::IpHelper::*, UI::Input::*};
#[derive(Default)]
pub struct Live {
    pub discord_peak: f32,
    lyrics: Vec<(u64, String)>,
    song: String,
    pub mic: String,
    pub download: String,
    pub last_device: String,
    pub history: VecDeque<[f32; 3]>,
    clocks: [(u64, Option<Instant>); 4],
}
pub static LIVE: LazyLock<Mutex<Live>> = LazyLock::new(Default::default);
pub fn lyrics_dir() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join("Music").join("Lyrics"))
}
fn song(t: &smooth_platform::media::Track) -> String {
    format!("{} - {}", t.artist, t.title).chars().map(|c| if r#"<>:"/\|?*"#.contains(c) || c.is_control() { '_' } else { c }).take(180).collect()
}
#[test]
fn local_timestamp_labels() {
    let lines = parse_lrc("[ar:Metadata]\n[01:02.25]B\n[00:05.10]A\n[00:64]Invalid");
    assert_eq!(lines, vec![(5100, "A".into()), (62250, "B".into())]);
}
fn parse_lrc(s: &str) -> Vec<(u64, String)> {
    let mut lines: Vec<_> = s
        .lines()
        .filter_map(|l| {
            let (time, text) = l.trim_start_matches('[').split_once(']')?;
            let (min, sec) = time.split_once(':')?;
            let min = min.parse::<u16>().ok()?;
            let sec = sec.parse::<f64>().ok()?;
            if !(0.0..60.).contains(&sec) {
                return None;
            }
            Some((min as u64 * 60000 + (sec * 1000.) as u64, text.trim().to_string()))
        })
        .collect();
    lines.sort_by_key(|l| l.0);
    lines
}
pub static DISCORD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
impl Live {
    pub fn lyric(&self, t: &smooth_platform::media::Track) -> Option<&str> {
        if self.song != song(t) {
            return None;
        }
        let i = self.lyrics.partition_point(|(ms, _)| *ms <= (t.now() * 1000.) as u64);
        self.lyrics.get(i.checked_sub(1)?).map(|v| v.1.as_str())
    }
    pub fn remaining(&self, i: usize) -> u64 {
        let (n, start) = self.clocks[i];
        let t = start.map_or(0, |s| s.elapsed().as_secs());
        if i < 2 {
            n.saturating_sub(t)
        } else {
            n + t
        }
    }
    pub fn running(&self, i: usize) -> bool {
        self.clocks[i].1.is_some()
    }
    pub fn toggle(&mut self, i: usize, reset: bool) {
        let n = self.remaining(i);
        self.clocks[i] = if reset {
            (0, None)
        } else if self.running(i) {
            (n, None)
        } else {
            (if n == 0 && i < 2 { [300, 900][i] } else { n }, Some(Instant::now()))
        };
    }
    pub fn check(&mut self) {
        for i in 0..2 {
            if self.running(i) && self.remaining(i) == 0 {
                self.toggle(i, true);
                notice(format!("Timer {} finished", i + 1));
                unsafe {
                    let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(windows::Win32::UI::WindowsAndMessaging::MB_OK);
                }
            }
        }
    }
}
fn ping() -> f32 {
    unsafe {
        let mut route = MIB_IPFORWARDROW::default();
        if GetBestRoute(u32::from_ne_bytes([192, 0, 2, 1]), None, &mut route) != 0 || route.dwForwardNextHop == 0 {
            return -1.;
        }
        let Ok(h) = IcmpCreateFile() else { return -1. };
        let mut reply = [0u64; 32];
        let n = IcmpSendEcho(h, route.dwForwardNextHop, b"test".as_ptr().cast(), 4, None, reply.as_mut_ptr().cast(), 256, 250);
        let _ = IcmpCloseHandle(h);
        let r = &*reply.as_ptr().cast::<ICMP_ECHO_REPLY>();
        if n > 0 && r.Status == 0 {
            r.RoundTripTime as f32
        } else {
            -1.
        }
    }
}
fn devices() -> BTreeSet<String> {
    let d = crate::pillar::DATA.lock().unwrap().clone();
    let mut out = d.devices.clone();
    unsafe {
        let mut count = 0;
        let size = size_of::<RAWINPUTDEVICELIST>() as u32;
        GetRawInputDeviceList(None, &mut count, size);
        let mut list = vec![RAWINPUTDEVICELIST::default(); count.min(512) as usize];
        count = list.len() as u32;
        let n = GetRawInputDeviceList(Some(list.as_mut_ptr()), &mut count, size);
        if n <= count {
            for item in list.iter().take(n as usize) {
                let kind = if item.dwType == RIM_TYPEMOUSE {
                    "Mouse"
                } else if item.dwType == RIM_TYPEKEYBOARD {
                    "Keyboard"
                } else {
                    "USB / controller"
                };
                out.insert(format!("{kind}|{:?}", item.hDevice));
            }
        }
        let mask = windows::Win32::Storage::FileSystem::GetLogicalDrives();
        for i in 0..26 {
            if mask & (1 << i) != 0 {
                out.insert(format!("Drive {}:", (b'A' + i) as char));
            }
        }
    }
    out
}
fn downloads() -> HashMap<PathBuf, u64> {
    let mut out = HashMap::new();
    let Ok(dir) = std::env::var("USERPROFILE") else { return out };
    for f in std::fs::read_dir(PathBuf::from(dir).join("Downloads")).into_iter().flatten().flatten() {
        let p = f.path();
        if matches!(p.extension().and_then(|e| e.to_str()), Some("part" | "crdownload" | "download")) {
            if let Ok(m) = f.metadata() {
                out.insert(p, m.len());
            }
        }
    }
    out
}
pub fn start() {
    std::thread::spawn(|| {
        let _worker = crate::health::enter("Island activity");
        let _ = unsafe { windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED) };
        let mut prev = None;
        let mut old = None::<BTreeSet<String>>;
        let mut files = HashMap::<PathBuf, u64>::new();
        let mut last = Instant::now();
        loop {
            std::thread::sleep(Duration::from_secs(1));
            LIVE.lock().unwrap().check();
            let cfg = crate::suite::snapshot();
            if !cfg.island || !smooth_platform::wins::desktop_focused() {
                old = None;
                continue;
            }
            let data = crate::pillar::DATA.lock().unwrap().clone();
            let key = data.track.as_ref().map(song).unwrap_or_default();
            let path = lyrics_dir().filter(|_| !key.is_empty() && crate::pillar::visible(&cfg, 1)).map(|p| p.join(format!("{key}.lrc")));
            let stamp = path.as_ref().and_then(|p| p.metadata().ok()).filter(|m| m.len() <= 1_048_576).and_then(|m| m.modified().ok());
            if prev.as_ref() != Some(&(key.clone(), stamp)) {
                let lines = path.filter(|_| stamp.is_some()).and_then(|p| std::fs::read_to_string(p).ok()).map(|t| parse_lrc(&t)).unwrap_or_default();
                prev = Some((key.clone(), stamp));
                let mut l = LIVE.lock().unwrap();
                l.lyrics = lines;
                l.song = key;
            }
            if DISCORD.load(std::sync::atomic::Ordering::Relaxed) {
                let peak = smooth_platform::audio::discord_peak();
                LIVE.lock().unwrap().discord_peak = peak;
            }
            let set = devices();
            let next = downloads();
            let delta = last.elapsed().as_secs_f32();
            last = Instant::now();
            let mut change = None;
            if let Some(ref prev) = old {
                if let Some(name) = set.difference(prev).next().or_else(|| prev.difference(&set).next()) {
                    change = Some(format!("{} {}", name.split('|').next().unwrap(), if set.contains(name) { "connected" } else { "disconnected" }));
                }
            }
            old = Some(set);
            let mut msg = String::new();
            if !next.is_empty() {
                let total: u64 = next.values().sum();
                let diff: u64 = next.iter().map(|(p, n)| n.saturating_sub(*files.get(p).unwrap_or(n))).sum();
                msg = format!("{} · {:.1} MB · {:.1} MB/s", next.len(), total as f32 / 1e6, diff as f32 / 1e6 / delta);
            }
            for p in files.keys() {
                if !next.contains_key(p) && p.with_extension("").is_file() {
                    notice("Download finished".into());
                }
            }
            files = next;
            let [_, _, down, up] = *crate::suite::STATS.lock().unwrap();
            let ms = if cfg.traffic && WATCH.load(std::sync::atomic::Ordering::Relaxed) { ping() } else { -1. };
            let mut l = LIVE.lock().unwrap();
            if let Some(s) = change {
                notice(s.clone());
                l.last_device = s
            }
            if l.mic != data.mic {
                l.mic = data.mic.clone();
                if cfg.island_mic && !l.mic.is_empty() {
                    notice(format!("Mic · {}", l.mic))
                }
            }
            if l.download.is_empty() && !msg.is_empty() {
                notice(format!("Downloading · {msg}"))
            }
            l.download = msg;
            l.history.push_back([down, up, ms]);
            if l.history.len() > 50 {
                l.history.pop_front();
            }
        }
    });
}
pub static WATCH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
