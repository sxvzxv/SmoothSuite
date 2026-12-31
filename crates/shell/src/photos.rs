//! Native gallery and non-destructive video editor for Suite captures.
use crate::{
    jobs::{Link, Msg},
    studio::{rounded, type_in, Area, Canvas},
    video::edit::{self, SEC},
};
use smooth_platform::{
    image::{self, Pixels},
    util,
};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst},
    time::Instant,
};
use windows::{
    core::*,
    Media::Editing::MediaComposition,
    Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*},
};
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static OPEN: AtomicBool = AtomicBool::new(false);
pub fn launch(link: Link) {
    if OPEN.swap(true, SeqCst) {
        let h = WINDOW.load(SeqCst);
        if h != 0 {
            unsafe {
                let _ = ShowWindow(util::hwnd(h), SW_RESTORE);
                let _ = SetForegroundWindow(util::hwnd(h));
            }
        }
        return;
    }
    util::thread("Smooth Photos", move || {
        let r = unsafe { gallery(&link) };
        WINDOW.store(0, SeqCst);
        OPEN.store(false, SeqCst);
        if let Err(e) = r {
            link.send(Msg::VideoDone(Err(e.to_string())));
        }
    });
}
const BG: u32 = 0x161616;
const LIGHT: u32 = 0xf6f6f6;
const DIM: u32 = 0xaaaaaa;
const ACC: u32 = 0xffc69b;
fn library() -> Vec<PathBuf> {
    let mut items: Vec<_> = [crate::studio::folder(), crate::video::folder()]
        .into_iter()
        .flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
        .filter_map(|e| {
            let p = e.path();
            let ext = p.extension()?.to_str()?.to_lowercase();
            if !matches!(ext.as_str(), "mp4" | "png" | "jpg" | "jpeg" | "webp" | "bmp") {
                return None;
            }
            let m = e.metadata().ok()?;
            if !m.is_file() || m.len() == 0 {
                return None;
            }
            Some((m.modified().ok()?, p))
        })
        .collect();
    items.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
    items.into_iter().map(|(_, p)| p).collect()
}
fn clock(t: i64) -> String {
    format!("{:02}:{:02}.{:01}", t / SEC / 60, t / SEC % 60, t / (SEC / 10) % 10)
}
#[derive(Clone, Copy)]
enum Action {
    Select(usize),
    Refresh,
    Folder,
    Edit,
    In,
    Out,
    Mute,
    Reset,
    Save,
    Play,
    Seek,
}
#[derive(Default)]
struct Gallery {
    files: Vec<PathBuf>,
    selected: usize,
    scroll: usize,
    frame: Option<Pixels>,
    movie: Option<MediaComposition>,
    player: Option<crate::video::player::Player>,
    position: i64,
    duration: i64,
    start: i64,
    end: i64,
    mute: bool,
    status: String,
    hits: Vec<(Area, Action)>,
    play: Option<(Instant, i64)>,
    rows: usize,
    canvas: Option<(i32, i32, Canvas, Option<Canvas>)>,
    exporting: bool,
}
impl Gallery {
    fn load(&mut self, i: usize) -> Result<()> {
        self.play = None;
        self.frame = None;
        self.movie = None;
        self.player = None;
        self.selected = i;
        self.start = 0;
        self.position = 0;
        self.mute = false;
        self.status.clear();
        let Some(path) = self.files.get(i) else { return Ok(()) };
        if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("mp4")) {
            let clip = edit::open(path)?;
            self.duration = clip.OriginalDuration()?.Duration;
            self.end = self.duration;
            let c = edit::composition()?;
            c.Clips()?.Append(&clip)?;
            self.movie = Some(c);
            self.player = crate::video::player::Player::open(path).ok();
            self.seek(0)?;
        } else {
            self.frame = Some(image::load(&path.to_string_lossy(), 2048)?);
        }
        Ok(())
    }
    fn seek(&mut self, pos: i64) -> Result<()> {
        if let Some(c) = &self.movie {
            self.position = pos.clamp(0, self.duration);
            self.frame = Some(edit::preview(c, self.position.min((self.duration - SEC / 20).max(0)))?);
        }
        Ok(())
    }
    fn act(&mut self, a: Action, x: i32, w: i32, link: &Link) -> Result<()> {
        let playing = self.play.take().is_some();
        if let Some(player) = &self.player {
            player.pause();
        }
        self.status.clear();
        match a {
            Action::Refresh => {
                self.files = library();
                self.scroll = 0;
                self.load(0)?;
            }
            Action::Select(i) => self.load(i)?,
            Action::Folder => {
                let dir = self.files.get(self.selected).and_then(|p| p.parent()).map(|p| p.to_owned()).unwrap_or_else(crate::video::folder);
                util::open(&dir.to_string_lossy());
            }
            Action::Edit => crate::studio::edit(self.files[self.selected].to_string_lossy().into_owned()),
            Action::Seek => {
                let p = ((x - 284) as f64 / (w - 312).max(1) as f64).clamp(0., 1.);
                self.seek((p * self.duration as f64) as i64)?;
            }
            Action::In => self.start = self.position.min((self.end - SEC / 10).max(0)),
            Action::Out => self.end = self.position.max(self.start + SEC / 10).min(self.duration),
            Action::Reset => {
                self.mute = false;
                self.start = 0;
                self.end = self.duration;
                self.seek(0)?;
            }
            Action::Mute => self.mute = !self.mute,
            Action::Play => {
                if !playing {
                    if self.position >= self.end || self.position < self.start {
                        self.seek(self.start)?;
                    }
                    if let Some(player) = &self.player {
                        if player.play(self.position, self.mute).is_err() {
                            self.player = None;
                        }
                    }
                    self.play = Some((Instant::now(), self.position));
                }
            }
            Action::Save => {
                if self.exporting {
                    self.status = "Export in progress…".into();
                    return Ok(());
                }
                self.exporting = true;
                let (path, l, r, m) = (self.files[self.selected].clone(), self.start, self.end, self.mute);
                let tx = link.clone();
                let mb = crate::suite::options().video_mbps;
                self.status = "Exporting a copy to Pictures\\Videos…".into();
                let window = WINDOW.load(SeqCst);
                util::thread("Export video", move || {
                    let result = edit::export(&path, l, r, m, mb);
                    let ok = result.is_ok();
                    tx.send(Msg::VideoDone(result.map_err(|e| e.to_string())));
                    if WINDOW.load(SeqCst) == window {
                        unsafe {
                            let _ = PostMessageW(Some(util::hwnd(window)), WM_APP + 42, WPARAM(ok as usize), LPARAM(0));
                        }
                    }
                });
            }
        }
        Ok(())
    }
    unsafe fn draw(&mut self, h: HWND, w: i32, height: i32) {
        let screen = GetDC(Some(h));
        if self.canvas.as_ref().is_none_or(|(a, b, ..)| (*a, *b) != (w, height)) {
            self.canvas = Canvas::new(screen, w, height).map(|buf| (w, height, buf, if w as i64 * height as i64 <= 3_800_000 { Canvas::new(screen, 2 * w, 2 * height) } else { None }));
        }
        let Some((_, _, buf, chrome)) = &self.canvas else {
            ReleaseDC(Some(h), screen);
            return;
        };
        let dc = chrome.as_ref().unwrap_or(buf).0;
        let old = SaveDC(dc);
        if chrome.is_some() {
            SetMapMode(dc, MM_ANISOTROPIC);
            let _ = SetWindowExtEx(dc, 1, 1, None);
            let _ = SetViewportExtEx(dc, 2, 2, None);
        }
        crate::suite::fill(dc, 0, 0, w, height, BG);
        crate::suite::fill(dc, 0, 0, 254, height, 0x202020);
        self.hits.clear();
        let txt = |r, s: &str, size, col| type_in(dc, r, s, size, col, false, false);
        let mut button = |r: Area, label: &str, act: Action, active: bool| {
            if matches!(act, Action::Select(_)) {
                self.hits.push((r, act));
                return;
            }
            let color = if active { ACC } else { 0x353535 };
            rounded(dc, r, color, 14);
            type_in(dc, r, label, 14, if active { BG } else { LIGHT }, false, true);
            self.hits.push((r, act));
        };
        txt(Area(20, 14, 220, 36), "Smooth Photos", 21, LIGHT);
        txt(Area(20, 48, 215, 22), &format!("Recent captures   ·   {}", self.files.len()), 13, DIM);
        self.rows = ((height - 152) / 58).max(1) as usize;
        self.scroll = self.scroll.min(self.files.len().saturating_sub(self.rows));
        for (row, (i, path)) in self.files.iter().enumerate().skip(self.scroll).take(self.rows).enumerate() {
            let y = 82 + row as i32 * 58;
            let r = Area(10, y, 234, 54);
            if i == self.selected {
                rounded(dc, r, 0x404040, 16);
            }
            let ext = path.extension().unwrap_or_default().to_string_lossy().to_uppercase();
            txt(Area(22, y + 4, 205, 23), &path.file_stem().unwrap_or_default().to_string_lossy(), 13, LIGHT);
            txt(Area(22, y + 26, 202, 22), &ext, 12, if i == self.selected { ACC } else { DIM });
            button(r, "", Action::Select(i), false);
        }
        button(Area(14, height - 54, 101, 36), "Refresh", Action::Refresh, false);
        button(Area(123, height - 54, 116, 36), "Open folder", Action::Folder, false);
        if let Some(path) = self.files.get(self.selected) {
            txt(Area(284, 13, w - 310, 35), &path.file_name().unwrap_or_default().to_string_lossy(), 18, LIGHT);

            if self.movie.is_some() {
                let y = height - 156;
                let pos = |t: i64| 284 + ((w - 312) as f64 * t as f64 / self.duration.max(1) as f64) as i32;
                txt(
                    Area(284, y - 20, w - 312, 22),
                    &format!(
                        "{}   /   {}       Selection    {}  –  {}      ·      {}",
                        clock(self.position),
                        clock(self.duration),
                        clock(self.start),
                        clock(self.end),
                        if self.player.is_some() && !self.mute { "Audio on" } else { "Silent preview" }
                    ),
                    14,
                    DIM,
                );
                rounded(dc, Area(284, y + 16, w - 312, 8), 0x444444, 8);
                rounded(dc, Area(pos(self.start), y + 16, (pos(self.end) - pos(self.start)).max(3), 8), ACC, 8);
                rounded(dc, Area(pos(self.position) - 5, y + 8, 10, 24), LIGHT, 8);
                let gap = 7;
                let bw = ((w - 312 - 5 * gap) / 6).min(126);
                for (i, (label, act)) in [
                    (if self.play.is_some() { "Pause" } else { "Preview" }, Action::Play),
                    ("Set start", Action::In),
                    ("Set end", Action::Out),
                    (if self.mute { "Unmute" } else { "Mute" }, Action::Mute),
                    ("Reset", Action::Reset),
                    (if self.exporting { "Saving…" } else { "Save copy" }, Action::Save),
                ]
                .into_iter()
                .enumerate()
                {
                    button(Area(284 + i as i32 * (bw + gap), y + 50, bw, 38), label, act, i == 5);
                }
                self.hits.push((Area(275, y + 3, w - 294, 36), Action::Seek));
            } else if self.frame.is_some() {
                button(Area(284, height - 108, 160, 40), "Edit image", Action::Edit, true);
            }
        } else {
            txt(Area(288, 130, w - 324, 48), "No captures yet", 24, LIGHT);
            txt(Area(288, 185, w - 324, 36), "Screenshots and videos will appear here.", 15, DIM);
        }
        txt(Area(284, height - 55, w - 310, 36), &self.status, 14, DIM);
        let _ = RestoreDC(dc, old);
        if chrome.is_some() {
            SetStretchBltMode(buf.0, HALFTONE);
            let _ = SetBrushOrgEx(buf.0, 0, 0, None);
            let blit = |x, y, w, h| {
                let _ = StretchBlt(buf.0, x, y, w, h, Some(dc), x * 2, y * 2, w * 2, h * 2, SRCCOPY);
            };
            if self.frame.is_some() {
                blit(0, 0, 254, height);
                blit(254, 0, w - 254, 66);
                crate::suite::fill(buf.0, 254, 66, w - 254, height - 250, BG);
                blit(254, height - 184, w - 254, 184);
            } else {
                blit(0, 0, w, height);
            }
        }
        let dc = buf.0;
        if let Some(p) = &self.frame {
            let a = Area(284, 66, w - 312, height - 250);
            let scale = (a.2 as f32 / p.w as f32).min(a.3 as f32 / p.h as f32);
            let (dw, dh) = ((scale * p.w as f32) as i32, (scale * p.h as f32) as i32);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: p.w as i32, biHeight: -(p.h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() },
                ..Default::default()
            };
            SetStretchBltMode(dc, HALFTONE);
            StretchDIBits(dc, a.0 + (a.2 - dw) / 2, a.1 + (a.3 - dh) / 2, dw, dh, 0, 0, p.w as i32, p.h as i32, Some(p.bgra.as_ptr().cast()), &info, DIB_RGB_COLORS, SRCCOPY);
        }
        let _ = BitBlt(screen, 0, 0, w, height, Some(dc), 0, 0, SRCCOPY);
        ReleaseDC(Some(h), screen);
    }
}
unsafe fn gallery(link: &Link) -> Result<()> {
    let w = 1140.min(GetSystemMetrics(SM_CXSCREEN) - 40);
    let ht = 770.min(GetSystemMetrics(SM_CYSCREEN) - 110);
    let h = CreateWindowExW(WS_EX_APPWINDOW, crate::suite::window_class(), w!("Smooth Photos"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, CW_USEDEFAULT, CW_USEDEFAULT, w, ht, None, None, None, None)?;
    // A shell launched hidden may supply SW_HIDE to the first normal window.
    let _ = ShowWindow(h, SW_SHOW);
    if !IsWindowVisible(h).as_bool() {
        let _ = ShowWindow(h, SW_RESTORE);
    }
    WINDOW.store(h.0 as isize, SeqCst);
    let _ = SetForegroundWindow(h);
    let mut g = Gallery { files: library(), ..Default::default() };
    if let Err(e) = g.load(0) {
        g.status = e.to_string();
    }
    let mut msg = MSG::default();
    let mut redraw = true;
    let mut timer = false;
    loop {
        let mut r = RECT::default();
        let _ = GetClientRect(h, &mut r);
        let (w, ht) = (r.right.max(660), r.bottom.max(420));
        if IsIconic(h).as_bool() {
            g.canvas = None;
        }
        if redraw && !IsIconic(h).as_bool() {
            g.draw(h, w, ht);
        }
        redraw = true;
        if timer != g.play.is_some() {
            timer = g.play.is_some();
            if timer {
                SetTimer(Some(h), 1, 33, None);
            } else {
                let _ = KillTimer(Some(h), 1);
            }
        }
        if GetMessageW(&mut msg, None, 0, 0).0 <= 0 || (msg.hwnd == h && msg.message == WM_APP + 1) {
            break;
        }
        if msg.hwnd != h {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
            redraw = false;
            continue;
        }
        let x = msg.lParam.0 as i16 as i32;
        let y = (msg.lParam.0 >> 16) as i16 as i32;
        let result = match msg.message {
            WM_PAINT => {
                let _ = ValidateRect(Some(h), None);
                Ok(())
            }
            WM_TIMER => {
                if let Some((start, p)) = g.play {
                    if let (Some(player), Some(frame)) = (&g.player, &mut g.frame) {
                        if let Ok(pos) = player.position() {
                            if pos >= g.end || IsIconic(h).as_bool() || start.elapsed().as_secs_f64() > (g.end - p) as f64 / SEC as f64 + 2. {
                                g.play = None;
                                player.pause();
                                g.position = pos.min(g.end);
                                continue;
                            }
                            if pos > 0 && player.read(frame).is_ok() {
                                g.position = pos;
                                continue;
                            }
                            if start.elapsed().as_millis() < 700 {
                                continue;
                            }
                        }
                        player.pause();
                        g.player = None;
                    }
                    let pos = (p + (start.elapsed().as_secs_f64() * SEC as f64) as i64).min(g.end);
                    if pos == g.end {
                        g.play = None;
                    }
                    g.seek(pos)
                } else {
                    Ok(())
                }
            }
            WM_MOUSEWHEEL => {
                let d = (msg.wParam.0 >> 16) as i16;
                g.scroll = g.scroll.saturating_add_signed(if d > 0 { -3 } else { 3 });
                Ok(())
            }
            WM_KEYDOWN if msg.wParam.0 == 27 => break,
            WM_KEYDOWN if g.movie.is_some() && matches!(msg.wParam.0, 37 | 39) => {
                g.play = None;
                if let Some(player) = &g.player {
                    player.pause();
                }
                g.seek(g.position + if msg.wParam.0 == 37 { -SEC / 10 } else { SEC / 10 })
            }
            WM_KEYDOWN if g.movie.is_some() && msg.wParam.0 == 32 => g.act(Action::Play, x, w, link),
            WM_MOUSEMOVE if msg.wParam.0 & 1 != 0 && g.movie.is_some() && (ht - 153..ht - 117).contains(&y) && (275..w - 18).contains(&x) => g.act(Action::Seek, x, w, link),
            WM_LBUTTONDOWN => {
                let a = g.hits.iter().find(|(r, _)| x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3).map(|(_, a)| *a);
                if let Some(a) = a {
                    g.act(a, x, w, link)
                } else {
                    Ok(())
                }
            }
            n if n == WM_APP + 42 => {
                g.exporting = false;
                g.status = if msg.wParam.0 == 1 { "Copy saved. Refresh to see it in your library." } else { "Export failed. The original has not changed." }.into();
                Ok(())
            }
            _ => {
                redraw = false;
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
                Ok(())
            }
        };
        if let Err(e) = result {
            g.play = None;
            g.status = e.to_string();
        }
    }
    let _ = DestroyWindow(h);
    Ok(())
}
