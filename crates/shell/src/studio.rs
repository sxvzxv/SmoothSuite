use crate::suite::{fill, label};
use smooth_core::config::Suite;
use smooth_platform::{
    clipboard::{self, Clip},
    image::{self, Pixels},
};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use windows::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};
type Pt = (i32, i32);
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) struct Area(pub i32, pub i32, pub i32, pub i32);
impl Area {
    fn between((x, y): Pt, (a, b): Pt) -> Self {
        Self(x.min(a), y.min(b), (a - x).abs(), (b - y).abs())
    }
    fn contains(self, (x, y): Pt) -> bool {
        x >= self.0 && y >= self.1 && x < self.0 + self.2 && y < self.1 + self.3
    }
    fn valid(self) -> bool {
        self.2 >= 2 && self.3 >= 2
    }
    fn bound(self, p: Pt) -> Pt {
        (p.0.clamp(self.0, self.0 + self.2), p.1.clamp(self.1, self.1 + self.3))
    }
}
pub fn folder() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default());
    let path = home.join("Pictures").join("Screenshots");
    let _ = std::fs::create_dir_all(&path);
    path
}
static ACTIVE: AtomicBool = AtomicBool::new(false);
struct Reset;
impl Drop for Reset {
    fn drop(&mut self) {
        ACTIVE.store(false, Ordering::Release);
    }
}

static GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
// Supersample the small controls only. The screenshot stays at native resolution.
unsafe fn panel(dc: HDC, area: Area, draw: impl FnOnce(HDC)) {
    let Area(x, y, w, h) = area;
    if let Some(buf) = Canvas::new(dc, w * 2, h * 2) {
        let t = buf.0;
        let _ = StretchBlt(t, 0, 0, w * 2, h * 2, Some(dc), x, y, w, h, SRCCOPY);
        let save = SaveDC(t);
        SetMapMode(t, MM_ANISOTROPIC);
        let _ = SetWindowExtEx(t, 1, 1, None);
        let _ = SetViewportExtEx(t, 2, 2, None);
        let _ = SetViewportOrgEx(t, -2 * x, -2 * y, None);
        draw(t);
        let _ = RestoreDC(t, save);
        let save = SaveDC(dc);
        SetStretchBltMode(dc, HALFTONE);
        let _ = SetBrushOrgEx(dc, 0, 0, None);
        let _ = StretchBlt(dc, x, y, w, h, Some(t), 0, 0, w * 2, h * 2, SRCCOPY);
        let _ = RestoreDC(dc, save);
    } else {
        draw(dc)
    }
}
pub(crate) unsafe fn type_in(dc: HDC, r: Area, s: &str, size: i32, color: u32, icon: bool, center: bool) {
    let font = crate::suite::ui_font(size, icon);
    let old = SelectObject(dc, font.into());
    SetTextColor(dc, COLORREF(color));
    SetBkMode(dc, TRANSPARENT);
    let mut rect = RECT { left: r.0, top: r.1, right: r.0 + r.2, bottom: r.1 + r.3 };
    let mut buf = s.encode_utf16().collect::<Vec<_>>();
    if !buf.is_empty() {
        DrawTextW(dc, &mut buf, &mut rect, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX | if center { DT_CENTER } else { DT_LEFT });
    }
    SelectObject(dc, old);
}
const INK: u32 = 0xf9f8f7;
const MUTED: u32 = 0xb7b0ab;
const SURFACE: u32 = 0x1c1919;
const EDGE: u32 = 0x433f3e;
const ACCENT: u32 = 0x512eff;
const PREVIEW_W: i32 = 380;
const PREVIEW_H: i32 = 122;

unsafe fn preview_card(dc: HDC, p: &Pixels, saved: Option<bool>) {
    let (w, h) = (PREVIEW_W, PREVIEW_H);
    fill(dc, 0, 0, w, h, SURFACE);
    panel(dc, Area(0, 0, w, h), |dc| {
        fill(dc, 0, 0, w, h, EDGE);
        rounded(dc, Area(1, 1, w - 1, h - 1), SURFACE, 55);
        rounded(dc, Area(12, 12, 137, 99), 0x110f0f, 26);
        let k = (133. / p.w as f32).min(95. / p.h as f32);
        let (tw, th) = (((p.w as f32 * k).round() as i32).max(1), ((p.h as f32 * k).round() as i32).max(1));
        let thumb = p.shrink((tw * 2) as u32, (th * 2) as u32);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: thumb.w as i32, biHeight: -(thumb.h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let saved_dc = SaveDC(dc);
        let region = CreateRoundRectRgn(28, 28, 294, 216, 40, 40);
        SelectClipRgn(dc, Some(region));
        let _ = DeleteObject(region.into());
        SetStretchBltMode(dc, HALFTONE);
        StretchDIBits(dc, 14 + (133 - tw) / 2, 14 + (95 - th) / 2, tw, th, 0, 0, thumb.w as i32, thumb.h as i32, Some(thumb.bgra.as_ptr().cast()), &info, DIB_RGB_COLORS, SRCCOPY);
        let _ = RestoreDC(dc, saved_dc);
        type_in(dc, Area(164, 16, 180, 25), "Screenshot copied", 16, INK, false, false);
        let detail = match saved {
            Some(false) => "Couldn’t save PNG".into(),
            Some(true) => "Saved to Screenshots".into(),
            None => format!("{} × {} px", p.w, p.h),
        };
        type_in(dc, Area(164, 41, 200, 19), &detail, 13, MUTED, false, false);
        rounded(dc, Area(164, 73, 92, 33), 0x393433, 18);
        type_in(dc, Area(176, 73, 20, 32), "\u{E70F}", 14, INK, true, true);
        type_in(dc, Area(203, 73, 48, 32), "Edit", 14, INK, false, false);
        type_in(dc, Area(342, 7, 32, 32), "\u{E711}", 12, MUTED, true, true);
    });
}

unsafe fn preview_at(pt: POINT, p: &Pixels, saved: Option<bool>, seconds: u32, token: u64) -> bool {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
        return false;
    }
    let (w, h) = (PREVIEW_W, PREVIEW_H);
    let x = info.rcWork.right - w - 16;
    let y = info.rcWork.bottom.min(info.rcMonitor.bottom - 60) - h - 16;
    let Ok(win) = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_LAYERED,
        crate::suite::window_class(),
        w!("Smooth Suite capture preview"),
        WS_POPUP,
        x,
        y,
        w,
        h,
        None,
        None,
        None,
        None,
    ) else {
        return false;
    };
    let _ = SetWindowDisplayAffinity(win, WDA_EXCLUDEFROMCAPTURE);
    let bi =
        BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut bits = std::ptr::null_mut();
    let Ok(bmp) = CreateDIBSection(None, &bi, DIB_RGB_COLORS, &mut bits, None, 0) else {
        let _ = DestroyWindow(win);
        return false;
    };
    let mem = CreateCompatibleDC(None);
    let old = SelectObject(mem, bmp.into());
    preview_card(mem, p, saved);
    let _ = GdiFlush();
    crate::suite::round_island(std::slice::from_raw_parts_mut(bits.cast::<[u8; 4]>(), (w * h) as usize), w as usize, h as usize, w as usize);
    let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
    let ok = UpdateLayeredWindow(win, None, Some(&POINT { x, y }), Some(&SIZE { cx: w, cy: h }), Some(mem), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA).is_ok();
    SelectObject(mem, old);
    let _ = DeleteObject(bmp.into());
    let _ = DeleteDC(mem);
    let mut edit = false;
    if ok && GENERATION.load(Ordering::Acquire) == token {
        let _ = SetWindowPos(win, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        let mut until = std::time::Instant::now() + Duration::from_secs(seconds.clamp(4, 20) as u64);
        let mut msg = MSG::default();
        'preview: while GENERATION.load(Ordering::Acquire) == token && std::time::Instant::now() < until {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.hwnd == win {
                    match msg.message {
                        WM_LBUTTONUP => {
                            edit = !(msg.pt.x >= x + w - 38 && msg.pt.y < y + 40);
                            break 'preview;
                        }
                        WM_RBUTTONUP | WM_CLOSE => break 'preview,
                        WM_MOUSEMOVE => until = until.max(std::time::Instant::now() + Duration::from_secs(2)),
                        _ if msg.message == WM_APP + 1 => break 'preview,
                        _ => {}
                    }
                }
                DispatchMessageW(&msg);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    let _ = DestroyWindow(win);
    edit
}

// On a clipboard failure keep the frozen selection available for a retry.
fn finish_selection(cfg: &Suite, p: Pixels, status: &mut String, copy: impl FnOnce(&Pixels) -> bool, store: impl FnOnce(&Pixels) -> bool) -> Option<Pixels> {
    if cfg.auto_copy {
        if copy(&p) {
            return Some(p);
        }
        *status = "Clipboard busy. Press Ctrl+C to retry.".into();
    }
    if cfg.auto_save && !store(&p) {
        *status = "Could not save PNG".into();
    }
    None
}

unsafe fn session(cfg: Suite, seconds: u32, guard: Reset) {
    let token = GENERATION.fetch_add(1, Ordering::AcqRel) + 1;
    let Some((p, pt)) = run(cfg.clone(), None) else { return };
    drop(guard);
    let saved = cfg.auto_save.then(|| save(&p));
    if seconds > 0 && preview_at(pt, &p, saved, seconds, token) && !ACTIVE.swap(true, Ordering::AcqRel) {
        let _guard = Reset;
        let _ = run(cfg, Some(p));
    }
}

pub fn launch(c: Suite, ms: u64, seconds: u32) {
    if ACTIVE.swap(true, Ordering::AcqRel) {
        return;
    }
    smooth_platform::util::thread("Screenshot Studio", move || {
        let _guard = Reset;
        std::thread::sleep(Duration::from_millis(ms));
        unsafe {
            session(c, seconds, _guard);
        }
    });
}
pub fn standalone() {
    unsafe {
        use windows::Win32::System::WinRT::*;
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
        ACTIVE.store(true, Ordering::Release);
        session(Suite::default(), 6, Reset);
    }
}
pub(crate) struct Canvas(pub HDC, HBITMAP, HGDIOBJ);
impl Canvas {
    pub(crate) unsafe fn new(src: HDC, w: i32, h: i32) -> Option<Self> {
        let dc = CreateCompatibleDC(Some(src));
        if dc.is_invalid() {
            return None;
        }
        let b = CreateCompatibleBitmap(src, w, h);
        if b.is_invalid() {
            let _ = DeleteDC(dc);
            return None;
        }
        Some(Self(dc, b, SelectObject(dc, b.into())))
    }
    unsafe fn pixels(&self, Area(x, y, w, h): Area) -> Option<Pixels> {
        let tmp = Self::new(self.0, w, h)?;
        BitBlt(tmp.0, 0, 0, w, h, Some(self.0), x, y, SRCCOPY).ok()?;
        SelectObject(tmp.0, tmp.2);
        let mut p = image::from_hbitmap(tmp.1)?;
        for a in p.bgra.iter_mut().skip(3).step_by(4) {
            *a = 255
        }
        Some(p)
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.0, self.2);
            let _ = DeleteObject(self.1.into());
            let _ = DeleteDC(self.0);
        }
    }
}
unsafe fn put(dc: HDC, x: i32, y: i32, p: &Pixels) {
    let (w, h) = (p.w as i32, p.h as i32);
    let info =
        BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    StretchDIBits(dc, x, y, w, h, 0, 0, w, h, Some(p.bgra.as_ptr().cast()), &info, DIB_RGB_COLORS, SRCCOPY);
}
pub(crate) unsafe fn rounded(dc: HDC, Area(x, y, w, h): Area, color: u32, r: i32) {
    let brush = CreateSolidBrush(COLORREF(color));
    let old = SelectObject(dc, brush.into());
    let pen = SelectObject(dc, GetStockObject(NULL_PEN));
    let _ = RoundRect(dc, x, y, x + w, y + h, r, r);
    SelectObject(dc, old);
    SelectObject(dc, pen);
    let _ = DeleteObject(brush.into());
}
unsafe fn overlay(x: i32, y: i32, w: i32, h: i32) -> Option<HWND> {
    let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, crate::suite::window_class(), w!("Smooth Suite · Screenshot Studio"), WS_POPUP, x, y, w, h, None, None, None, None).ok()?;
    let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_SHOWWINDOW);
    let _ = SetForegroundWindow(hwnd);
    let _ = SetFocus(Some(hwnd));
    Some(hwnd)
}
fn save_file(p: &Pixels) -> Option<PathBuf> {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let name = format!("Screenshot {:04}-{:02}-{:02} {:02}.{:02}.{:02}.{:03}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds);
    let dir = folder();
    for n in 0..100 {
        let suffix = if n == 0 { String::new() } else { format!(" ({n})") };
        let path = dir.join(format!("{name}{suffix}.png"));
        match std::fs::File::create_new(&path) {
            Ok(handle) => drop(handle),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return None,
        }
        if image::save_png(&path, p).is_ok() {
            return Some(path);
        }
        let _ = std::fs::remove_file(path);
        break;
    }
    None
}
fn save(p: &Pixels) -> bool {
    save_file(p).is_some()
}
fn ocr(p: &Pixels) -> windows::core::Result<String> {
    use windows::{Graphics::Imaging::*, Media::Ocr::OcrEngine, Storage::Streams::DataWriter};
    let data = DataWriter::new()?;
    data.WriteBytes(&p.bgra)?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&data.DetachBuffer()?, BitmapPixelFormat::Bgra8, p.w as i32, p.h as i32)?;
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
    Ok(engine.RecognizeAsync(&bitmap)?.join()?.Text()?.to_string())
}
#[derive(Clone)]
struct Edit {
    tool: &'static str,
    pts: Vec<Pt>,
    color: u32,
    width: i32,
    text: String,
}
impl Edit {
    unsafe fn paint(&self, canvas: &Canvas) {
        let dc = canvas.0;
        let a = self.pts[0];
        let b = *self.pts.last().unwrap();
        let area = Area::between(a, b);
        let Area(x, y, w, h) = area;
        let pen = CreatePen(PS_SOLID, self.width, COLORREF(self.color));
        let old = SelectObject(dc, pen.into());
        let brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
        let line = |p: Pt, q: Pt| {
            let _ = MoveToEx(dc, p.0, p.1, None);
            let _ = LineTo(dc, q.0, q.1);
        };
        match self.tool {
            "Pen" => {
                for pair in self.pts.windows(2) {
                    line(pair[0], pair[1]);
                }
            }
            "Arrow" => {
                line(a, b);
                let angle = ((b.1 - a.1) as f32).atan2((b.0 - a.0) as f32);
                for d in [-0.52, 0.52] {
                    let len = (self.width * 2 + 10) as f32;
                    line(b, (b.0 - ((angle + d).cos() * len) as i32, b.1 - ((angle + d).sin() * len) as i32));
                }
            }
            "Box" => {
                let _ = Rectangle(dc, x, y, x + w, y + h);
            }
            "Oval" => {
                let _ = Ellipse(dc, x, y, x + w, y + h);
            }
            "Text" => label(dc, a.0, a.1, &self.text, self.color, 16 + self.width * 2),
            "Mark" | "Blur" | "Pixel" if area.valid() => {
                if let Some(mut p) = canvas.pixels(area) {
                    if self.tool == "Blur" {
                        p.blur(5 + self.width as usize);
                    } else if self.tool == "Mark" {
                        for px in p.bgra.chunks_exact_mut(4) {
                            px[0] /= 2;
                            px[1] = px[1] / 2 + 116;
                            px[2] = px[2] / 2 + 126;
                        }
                    } else {
                        let n = 6 + self.width as usize * 2;
                        for j in 0..h as usize {
                            for i in 0..w as usize {
                                let k = ((j / n * n) * w as usize + i / n * n) * 4;
                                p.bgra.copy_within(k..k + 4, (j * w as usize + i) * 4);
                            }
                        }
                    }
                    put(dc, x, y, &p);
                }
            }
            _ => {}
        }
        SelectObject(dc, brush);
        SelectObject(dc, old);
        let _ = DeleteObject(pen.into());
    }
}
const BUTTONS: [&str; 22] =
    ["Pen", "Mark", "Arrow", "Box", "Oval", "Text", "Blur", "Pixel", "Crop", "Color", "Size", "Undo", "Redo", "Pick", "OCR", "Pin", "Copy", "Save", "Scale", "New", "Done", "Close"];
const COLORS: [u32; 6] = [0x5252ff, 0x34dfff, 0x83e064, 0xffae60, 0xffffff, 0];
struct Editor {
    area: Option<Area>,
    tool: &'static str,
    start: Option<Pt>,
    mouse: Pt,
    edits: Vec<Edit>,
    redo: Vec<Edit>,
    color: u32,
    width: i32,
    scale: u32,
    status: String,
    buttons: Vec<(Area, &'static str)>,
    typing: bool,
    window: bool,
    top: bool,
}
impl Editor {
    fn new() -> Self {
        Self {
            area: None,
            tool: "Pen",
            start: None,
            mouse: (0, 0),
            edits: vec![],
            redo: vec![],
            color: COLORS[0],
            width: 3,
            scale: 100,
            status: String::new(),
            buttons: vec![],
            typing: false,
            window: false,
            top: false,
        }
    }
    unsafe fn rebuild(&self, src: &Canvas, dst: &Canvas, full: Area) {
        let _ = BitBlt(dst.0, 0, 0, full.2, full.3, Some(src.0), 0, 0, SRCCOPY);
        for edit in &self.edits {
            edit.paint(dst)
        }
    }
    unsafe fn output(&self, dst: &Canvas) -> Option<Pixels> {
        let mut p = dst.pixels(self.area?)?;
        if self.scale < 100 {
            p = p.shrink((p.w * self.scale / 100).max(1), (p.h * self.scale / 100).max(1));
        }
        Some(p)
    }
    unsafe fn toolbar(&mut self, dc: HDC, r: Area, monitor: Area) {
        let Area(mx, my, mw, mh) = monitor;
        let (width, rows, height) = toolbar_size(mw);
        let cols = 16 / rows;
        let left = (r.0 + (r.2 - width) / 2).clamp(mx, (mx + mw - width).max(mx));
        let top = if self.top {
            my + 10
        } else if r.1 + r.3 + height + 14 <= my + mh {
            r.1 + r.3 + 12
        } else if r.1 >= my + height + 14 {
            r.1 - height - 12
        } else {
            my + mh - height - 10
        };
        let y = top + height - 54;
        let right = left + width;
        panel(dc, Area(left - 2, top - 2, width + 4, height + 4), |dc| {
            rounded(dc, Area(left - 1, top - 1, width + 3, height + 3), EDGE, 34);
            rounded(dc, Area(left, top, width + 1, height + 1), SURFACE, 32);
            let icons =
                ["\u{E70F}", "\u{E7E6}", "\u{E74A}", "\u{E739}", "\u{EA3A}", "\u{E8D2}", "\u{E81E}", "\u{F0E2}", "\u{E7A8}", "", "", "\u{E7A7}", "\u{E7A6}", "\u{EF3C}", "\u{E8C1}", "\u{E718}"];
            let mut hint = "";
            for (index, &cmd) in BUTTONS[..16].iter().enumerate() {
                let n = index as i32;
                let col = n % cols;
                let cell = |i| left + 10 + (width - 20) * i / cols;
                let x = cell(col);
                let w = cell(col + 1) - x;
                let t = top + 9 + (n / cols) * 45;
                let q = Area(x + 2, t, w - 4, 36);
                self.buttons.push((q, cmd));
                if matches!(index, 6 | 9 | 11 | 13) && col > 0 {
                    fill(dc, x, t + 8, 1, 20, EDGE);
                }
                let hot = q.contains(self.mouse);
                let active = self.tool == cmd;
                let disabled = cmd == "Undo" && self.edits.is_empty() || cmd == "Redo" && self.redo.is_empty();
                if hot {
                    hint = cmd;
                }
                if active || hot && !disabled {
                    rounded(dc, q, if active { 0x3c243f } else { 0x36312f }, 18);
                }
                let ink = if disabled {
                    0x625c59
                } else if active {
                    0x8967ff
                } else {
                    INK
                };
                match cmd {
                    "Color" => {
                        rounded(dc, Area(x + w / 2 - 10, t + 8, 21, 21), 0x686362, 21);
                        rounded(dc, Area(x + w / 2 - 8, t + 10, 17, 17), self.color, 17);
                    }
                    "Size" => {
                        let d = self.width + 3;
                        rounded(dc, Area(x + w / 2 - d / 2, t + 18 - d / 2, d + 1, d + 1), INK, d + 1);
                    }
                    _ => type_in(dc, q, icons[index], 17, ink, true, true),
                }
            }
            fill(dc, left + 14, y - 1, width - 28, 1, 0x35302e);
            let compact = width < 535;
            let mut x = right - 10;
            for (cmd, title, icon, bw) in [
                ("Close", "", "\u{E711}", 34),
                ("Done", "Done", "\u{E73E}", 85),
                ("Save", "Save", "\u{E74E}", 78),
                ("Copy", "Copy", "\u{E8C8}", 78),
                ("Scale", "", "", 57),
                ("New", "", "\u{E72C}", 36),
            ] {
                let w = if compact && !title.is_empty() { 36 } else { bw };
                x -= w;
                let q = Area(x, y + 10, w, 34);
                self.buttons.push((q, cmd));
                let hot = q.contains(self.mouse);
                if hot {
                    hint = cmd;
                }
                let primary = cmd == "Done";
                if primary || hot || !title.is_empty() {
                    rounded(
                        dc,
                        q,
                        if primary {
                            if hot {
                                0x6a52ff
                            } else {
                                ACCENT
                            }
                        } else if hot {
                            0x484240
                        } else {
                            0x302c2b
                        },
                        17,
                    );
                }
                if cmd == "Scale" {
                    type_in(dc, q, &format!("{}%", self.scale), 13, MUTED, false, true);
                } else if title.is_empty() || compact {
                    type_in(dc, q, icon, 15, INK, true, true);
                } else {
                    type_in(dc, Area(x + 8, y + 10, 21, 34), icon, 14, INK, true, true);
                    type_in(dc, Area(x + 33, y + 10, w - 34, 34), title, 13, INK, false, false);
                }
                x -= 5;
            }
            let tip = match hint {
                "Mark" => "Highlight a region",
                "Pixel" => "Pixelate a region",
                "OCR" => "Copy text from the image",
                "New" => "Reset edits and reselect",
                "Pick" => "Pick a color and copy its hex code",
                "Color" => "Cycle brush color",
                "Size" => "Change stroke width",
                "Scale" => "Change output size",
                "Done" => "Copy and close   ·   Enter",
                "Close" => "Close   ·   Esc",
                "Copy" => "Copy image   ·   Ctrl+C",
                "Save" => "Save PNG   ·   Ctrl+S",
                "Pin" => "Pin above other windows",
                "Undo" => "Undo   ·   Ctrl+Z",
                "Redo" => "Redo   ·   Ctrl+Y",
                "Blur" => "Blur a region",
                "Box" => "Rectangle",
                "Oval" => "Ellipse",
                "" if self.typing => "Type text, then press Enter",
                "" if !self.status.is_empty() => &self.status,
                "" => "Tab moves the toolbar",
                s => s,
            };
            let space = x - left - 19;
            if space > 50 {
                type_in(dc, Area(left + 17, y + 6, space, 21), &format!("{} × {} px    ·    {}   {} px", r.2, r.3, self.tool, self.width), 13, INK, false, false);
                type_in(dc, Area(left + 17, y + 27, space, 20), tip, 12, MUTED, false, false);
            }
        });
    }
    unsafe fn redraw(&mut self, hwnd: Option<HWND>, base: &Canvas, work: &Canvas, full: Area, monitor: Area) {
        let dc = work.0;
        let _ = BitBlt(dc, 0, 0, full.2, full.3, Some(base.0), 0, 0, SRCCOPY);
        let draft = self.start.map(|s| Area::between(s, self.mouse));
        let selection = if self.area.is_none() || self.tool == "Crop" && draft.is_some() { draft } else { self.area };
        // Only dim the presentation buffer. The exported pixels come from base.
        let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: if self.area.is_none() { 70 } else { 90 }, AlphaFormat: 0 };
        if let Some(tile) = Canvas::new(dc, 1, 1) {
            let _ = PatBlt(tile.0, 0, 0, 1, 1, BLACKNESS);
            let _ = AlphaBlend(dc, 0, 0, full.2, full.3, tile.0, 0, 0, 1, 1, blend);
        }
        if let Some(Area(x, y, w, h)) = selection {
            if w > 0 && h > 0 {
                let _ = BitBlt(dc, x, y, w, h, Some(base.0), x, y, SRCCOPY);
            }
            for (a, b, c, d) in [(x - 1, y - 1, w + 2, 1), (x - 1, y + h, w + 2, 1), (x - 1, y, 1, h), (x + w, y, 1, h)] {
                fill(dc, a, b, c, d, if self.area.is_some() { 0x504948 } else { 0xfdfdfd });
            }
            if (self.area.is_none() || self.tool == "Crop") && w > 1 && h > 1 {
                let t = if y >= 36 {
                    y - 34
                } else if y + h + 35 < full.3 {
                    y + h + 7
                } else {
                    y + 7
                };
                let left = x.min((full.2 - 123).max(0));
                rounded(dc, Area(left, t, 122, 27), 0x211d1b, 14);
                label(dc, left + 12, t + 5, &format!("{w} × {h} px"), 0xf9f8f7, 13);
            }
        }
        self.buttons.clear();
        let Area(mx, my, mw, _) = monitor;
        if let Some(r) = self.area {
            self.toolbar(dc, r, monitor);
        } else if self.start.is_none() {
            let x = mx + (mw - 390) / 2;
            let y = my + 24;
            rounded(dc, Area(x - 1, y - 1, 392, 54), 0x534e48, 26);
            rounded(dc, Area(x, y, 390, 52), 0x201d1b, 25);
            for (offset, width, cmd, caption) in [(8, 103, "Region", "Region"), (115, 104, "Window", "Window   W"), (223, 116, "Screen", "All screens   F"), (343, 38, "Close", "×")] {
                let q = Area(x + offset, y + 8, width, 36);
                let active = cmd == "Region" && !self.window || cmd == "Window" && self.window;
                if active || q.contains(self.mouse) {
                    rounded(dc, q, if active { 0x443735 } else { 0x34312d }, 16);
                }
                if active {
                    rounded(dc, Area(q.0 + 13, q.1 + 14, 8, 8), 0x4f2dff, 8);
                }
                let pad = if cmd == "Close" {
                    14
                } else if active {
                    27
                } else {
                    14
                };
                label(dc, q.0 + pad, q.1 + if cmd == "Close" { 5 } else { 9 }, caption, if active { 0xffffff } else { 0xddd9d6 }, if cmd == "Close" { 19 } else { 14 });
                self.buttons.push((q, cmd));
            }
        }
        let Some(hwnd) = hwnd else { return };
        let screen = GetDC(Some(hwnd));
        let _ = BitBlt(screen, 0, 0, full.2, full.3, Some(dc), 0, 0, SRCCOPY);
        ReleaseDC(Some(hwnd), screen);
    }
}
unsafe fn pin(p: Pixels, x: i32, y: i32) {
    let Some(h) = overlay(x, y, p.w as i32, p.h as i32) else { return };
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).0 > 0 && msg.message != WM_APP + 1 {
        match msg.message {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut ps);
                put(dc, 0, 0, &p);
                let _ = EndPaint(h, &ps);
            }
            WM_LBUTTONDOWN => {
                SendMessageW(h, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(msg.lParam));
            }
            WM_RBUTTONDOWN | WM_CLOSE => break,
            WM_KEYDOWN if msg.wParam.0 == 27 => break,
            _ => {
                DispatchMessageW(&msg);
            }
        }
    }
    let _ = DestroyWindow(h);
}

unsafe fn window_at(h: HWND, x: i32, y: i32, p: Pt, full: Area) -> Option<Area> {
    let mut cur = GetWindow(h, GW_HWNDNEXT);
    while let Ok(win) = cur {
        cur = GetWindow(win, GW_HWNDNEXT);
        if !IsWindowVisible(win).as_bool() || IsIconic(win).as_bool() || GetWindowTextLengthW(win) == 0 {
            continue;
        }
        let mut r = RECT::default();
        if GetWindowRect(win, &mut r).is_ok() {
            let a = Area::between(full.bound((r.left - x, r.top - y)), full.bound((r.right - x, r.bottom - y)));
            if a.contains(p) && a.valid() {
                return Some(a);
            }
        }
    }
    None
}
pub fn edit(path: String) {
    if ACTIVE.swap(true, Ordering::AcqRel) {
        return;
    }
    smooth_platform::util::thread("Edit screenshot", move || {
        let _guard = Reset;
        match image::load(&path, 16384) {
            Ok(p) => unsafe {
                let _ = run(Suite::default(), Some(p));
            },
            Err(_) => {
                smooth_platform::util::open(&path);
            }
        }
    });
}
fn toolbar_size(mw: i32) -> (i32, i32, i32) {
    let width = (mw - 16).clamp(320, 728);
    let rows = if width >= 600 { 1 } else { 2 };
    (width, rows, 66 + rows * 45)
}

fn image_space(Area(x, y, w, h): Area) -> Area {
    // Leave 12px around the image and between it and the toolbar.
    Area(x + 12, y + 12, (w - 24).max(1), (h - toolbar_size(w).2 - 36).max(1))
}

pub fn lens(mode: u8) {
    if ACTIVE.swap(true, Ordering::AcqRel) {
        return;
    }
    smooth_platform::util::thread("Smooth Lens", move || unsafe {
        let _guard = Reset;
        std::thread::sleep(Duration::from_millis(280));
        let _ = capture_mode(Suite::default(), None, mode);
    });
}
unsafe fn run(cfg: Suite, existing: Option<Pixels>) -> Option<(Pixels, POINT)> {
    capture_mode(cfg, existing, 0)
}
unsafe fn capture_mode(cfg: Suite, existing: Option<Pixels>, lens: u8) -> Option<(Pixels, POINT)> {
    let before = GetForegroundWindow();
    let editing = existing.is_some();
    let mut copied = None;
    let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
    let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
    let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
    let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
    let mut point = POINT::default();
    let _ = GetCursorPos(&mut point);
    let desktop = Area(x, y, w, h);
    let Area(x, y, w, h) = if editing {
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
            let r = info.rcWork;
            Area(r.left, r.top, r.right - r.left, r.bottom - r.top)
        } else {
            desktop
        }
    } else {
        desktop
    };
    if w < 2 || h < 2 || w as i64 * h as i64 > 65_000_000 {
        return None;
    }
    let full = Area(0, 0, w, h);
    let screen = GetDC(None);
    let capture = Canvas::new(screen, w, h).filter(|b| existing.is_some() || BitBlt(b.0, 0, 0, w, h, Some(screen), x, y, SRCCOPY | CAPTUREBLT).is_ok());
    ReleaseDC(None, screen);
    let src = capture?;
    let (Some(base), Some(work)) = (Canvas::new(src.0, w, h), Canvas::new(src.0, w, h)) else { return None };
    let hwnd = overlay(x, y, w, h)?;
    let mut e = Editor::new();
    let mut monitor = if editing { full } else { monitor_at(point, x, y, full) };
    if let Some(p) = existing {
        fill(src.0, 0, 0, w, h, 0x191614);
        let space = image_space(monitor);
        let k = (space.2 as f32 / p.w as f32).min(space.3 as f32 / p.h as f32).min(1.);
        let p = if k < 1. {
            e.status = "Fitted to display".into();
            p.shrink((p.w as f32 * k) as u32, (p.h as f32 * k) as u32)
        } else {
            p
        };
        let a = Area(space.0 + (space.2 - p.w as i32) / 2, space.1 + (space.3 - p.h as i32) / 2, p.w as i32, p.h as i32);
        put(src.0, a.0, a.1, &p);
        e.area = Some(a);
    }
    e.rebuild(&src, &base, full);
    let mut msg = MSG::default();
    let mut redraw = true;
    let mut pinned = None;
    loop {
        if redraw {
            e.redraw(Some(hwnd), &base, &work, full, monitor);
        }
        redraw = true;
        if GetMessageW(&mut msg, None, 0, 0).0 <= 0 || msg.message == WM_APP + 1 {
            break;
        }
        let p = full.bound((msg.pt.x - x, msg.pt.y - y));
        if msg.message == WM_MOUSEMOVE {
            let over = e.buttons.iter().any(|(q, _)| q.contains(p));
            if let Ok(cur) = LoadCursorW(
                None,
                if over {
                    IDC_HAND
                } else if e.area.is_some() && e.tool == "Text" {
                    IDC_IBEAM
                } else {
                    IDC_CROSS
                },
            ) {
                SetCursor(Some(cur));
            }
        }
        let mut selected = None;
        let mut cmd = "";
        match msg.message {
            WM_CLOSE => break,
            WM_RBUTTONDOWN if editing || e.area.is_some() => {
                // Right-click cancels only an unfinished gesture. Keep completed edits.
                if e.start.take().is_some() {
                    let _ = ReleaseCapture();
                    if e.area.is_some() && e.tool != "Crop" {
                        e.edits.pop();
                    }
                    e.rebuild(&src, &base, full);
                }
                e.typing = false;
            }
            WM_RBUTTONDOWN => break,
            WM_RBUTTONUP | WM_CONTEXTMENU => {
                redraw = false;
            }
            WM_PAINT => {
                let _ = ValidateRect(Some(hwnd), None);
            }
            WM_KEYDOWN => {
                let k = VIRTUAL_KEY(msg.wParam.0 as u16);
                let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
                if k == VK_ESCAPE {
                    break;
                }
                if k == VK_TAB && e.area.is_some() {
                    e.top = !e.top;
                    continue;
                }
                if e.typing && !ctrl {
                    if k == VK_RETURN {
                        e.typing = false;
                    } else {
                        let _ = TranslateMessage(&msg);
                    }
                    continue;
                }
                if e.area.is_none() {
                    if k == VK_R {
                        e.window = false;
                    }
                    if k == VK_F {
                        selected = Some(full);
                    }
                    if k == VK_W {
                        e.window = !e.window;
                    }
                } else {
                    cmd = match (ctrl, k) {
                        (true, VK_Z) => "Undo",
                        (true, VK_Y) => "Redo",
                        (true, VK_C) => "Copy",
                        (true, VK_S) => "Save",
                        (_, VK_RETURN) => "Done",
                        _ => "",
                    };
                }
            }
            WM_CHAR if e.typing => {
                if let Some(edit) = e.edits.last_mut() {
                    if msg.wParam.0 == 8 {
                        edit.text.pop();
                    } else if let Some(c) = char::from_u32(msg.wParam.0 as u32).filter(|c| !c.is_control()) {
                        edit.text.push(c);
                    }
                }
                e.rebuild(&src, &base, full);
            }
            WM_MOUSEMOVE if e.start.is_none() => {
                let hovered = |p| e.buttons.iter().position(|(q, _)| q.contains(p));
                redraw = hovered(p) != hovered(e.mouse);
                e.mouse = p;
            }
            WM_LBUTTONDOWN => {
                e.typing = false;
                e.status.clear();
                e.mouse = p;
                if let Some((_, action)) = e.buttons.iter().find(|(q, _)| q.contains(p)) {
                    match *action {
                        "Region" => e.window = false,
                        "Window" => e.window = true,
                        "Screen" => selected = Some(full),
                        _ => cmd = action,
                    }
                } else if e.area.is_none() {
                    if !editing {
                        monitor = monitor_at(msg.pt, x, y, full);
                    }
                    if e.window {
                        selected = window_at(hwnd, x, y, p, full);
                    } else {
                        e.start = Some(p);
                        SetCapture(hwnd);
                    }
                } else if e.area.is_some_and(|a| a.contains(p)) {
                    if e.tool == "Pick" {
                        e.color = GetPixel(base.0, p.0, p.1).0;
                        let [r, g, b, _] = e.color.to_le_bytes();
                        let hex = format!("#{r:02X}{g:02X}{b:02X}");
                        if clipboard::write(hwnd.0 as isize, &Clip::Text(hex.clone())) {
                            e.status = format!("Copied {hex}");
                        }
                        e.tool = "Pen";
                    } else {
                        if e.tool != "Crop" {
                            e.redo.clear();
                            e.edits.push(Edit { tool: e.tool, pts: vec![p], color: e.color, width: e.width, text: String::new() });
                        }
                        if e.tool == "Text" {
                            e.typing = true;
                        } else {
                            e.start = Some(p);
                            SetCapture(hwnd);
                        }
                    }
                }
            }
            WM_MOUSEMOVE | WM_LBUTTONUP if e.start.is_some() => {
                e.mouse = e.area.unwrap_or(full).bound(p);
                let up = msg.message == WM_LBUTTONUP;
                if e.area.is_some() && e.tool != "Crop" {
                    if let Some(edit) = e.edits.last_mut() {
                        if e.tool == "Pen" {
                            let last = *edit.pts.last().unwrap();
                            edit.pts.push(e.mouse);
                            let pen = CreatePen(PS_SOLID, edit.width, COLORREF(edit.color));
                            let old = SelectObject(base.0, pen.into());
                            let _ = MoveToEx(base.0, last.0, last.1, None);
                            let _ = LineTo(base.0, e.mouse.0, e.mouse.1);
                            SelectObject(base.0, old);
                            let _ = DeleteObject(pen.into());
                        } else {
                            edit.pts.truncate(1);
                            edit.pts.push(e.mouse);
                        }
                    }
                    if e.tool == "Pen" {
                    } else if up || !matches!(e.tool, "Pixel" | "Blur" | "Mark") {
                        e.rebuild(&src, &base, full);
                    } else {
                        e.status = "Release to apply".into();
                    }
                }
                if up {
                    let _ = ReleaseCapture();
                    let a = Area::between(e.start.take().unwrap(), e.mouse);
                    if a.valid() {
                        if e.area.is_none() {
                            selected = Some(a);
                        } else if e.tool == "Crop" {
                            e.area = Some(a);
                            e.tool = "Pen";
                        }
                    }
                    e.status.clear();
                }
            }
            WM_SETCURSOR => {
                redraw = false;
            }
            _ => {
                DispatchMessageW(&msg);
                redraw = false;
            }
        }
        if let Some(a) = selected {
            e.area = Some(a);
            if lens != 0 {
                let result = base.pixels(a).and_then(|p| ocr(&p).ok()).filter(|t| !t.trim().is_empty());
                let _ = ShowWindow(hwnd, SW_HIDE);
                if let Some(t) = result {
                    if lens == 1 {
                        let ok = clipboard::write(hwnd.0 as isize, &Clip::Text(t));
                        crate::suite::notice(if ok { "Text copied" } else { "Clipboard busy" }.into());
                    } else {
                        let service = if lens == 2 { "Google Search" } else { "Google Translate" };
                        let excerpt = t.chars().take(400).collect::<String>();
                        let question = format!("Open this text in {service}?\n\n{excerpt}");
                        if MessageBoxW(None, &windows::core::HSTRING::from(question), w!("Smooth Lens"), MB_YESNO | MB_DEFBUTTON2) == IDYES {
                            let q = excerpt.bytes().map(|b| format!("%{b:02X}")).collect::<String>();
                            let url = if lens == 2 { format!("https://www.google.com/search?q={q}") } else { format!("https://translate.google.com/?sl=auto&tl=en&text={q}&op=translate") };
                            smooth_platform::util::open(&url);
                        }
                    }
                } else {
                    MessageBoxW(None, w!("No text detected. Check that a Windows OCR language is installed."), w!("Smooth Lens"), MB_OK);
                }
                break;
            }
            if !editing && (cfg.auto_copy || cfg.auto_save) {
                if let Some(p) = e.output(&base) {
                    if let Some(p) = finish_selection(&cfg, p, &mut e.status, |p| clipboard::write_capture(hwnd.0 as isize, p), save) {
                        copied = Some((p, msg.pt));
                        break;
                    }
                }
            }
        }
        match cmd {
            "Close" => break,
            "New" => {
                e = Editor::new();
                e.rebuild(&src, &base, full);
            }
            "Scale" => {
                e.scale = match e.scale {
                    100 => 75,
                    75 => 50,
                    50 => 25,
                    _ => 100,
                }
            }
            "Size" => {
                e.width = match e.width {
                    3 => 6,
                    6 => 10,
                    10 => 1,
                    _ => 3,
                }
            }
            "Color" => e.color = COLORS[COLORS.iter().position(|c| *c == e.color).map_or(0, |i| (i + 1) % COLORS.len())],
            "Undo" | "Redo" => {
                if cmd == "Undo" {
                    if let Some(a) = e.edits.pop() {
                        e.redo.push(a);
                    }
                } else if let Some(a) = e.redo.pop() {
                    e.edits.push(a);
                }
                e.rebuild(&src, &base, full);
            }
            "Save" | "Copy" | "Done" | "Pin" | "OCR" => {
                if let Some(p) = e.output(&base) {
                    e.status = match cmd {
                        "Pin" => {
                            let a = e.area.unwrap();
                            pinned = Some((p, x + a.0, y + a.1));
                            break;
                        }
                        "Save" => {
                            if save(&p) {
                                "Saved to Pictures / Screenshots"
                            } else {
                                "Could not save PNG"
                            }
                        }
                        "OCR" => match ocr(&p) {
                            Ok(t) if t.trim().is_empty() => "No text found",
                            Ok(t) => {
                                if clipboard::write(hwnd.0 as isize, &Clip::Text(t)) {
                                    "Text copied"
                                } else {
                                    "Clipboard busy"
                                }
                            }
                            Err(_) => "Windows OCR unavailable",
                        },
                        _ => {
                            if clipboard::write_capture(hwnd.0 as isize, &p) {
                                if cmd == "Done" {
                                    e.status = "Copied screenshot".into();
                                    break;
                                }
                                "Copied to clipboard"
                            } else {
                                "Clipboard busy"
                            }
                        }
                    }
                    .into()
                }
            }
            "" => {}
            tool => e.tool = tool,
        }
    }
    let restore = GetForegroundWindow() == hwnd && IsWindow(Some(before)).as_bool();
    let _ = ShowWindow(hwnd, SW_HIDE);
    if restore {
        let _ = SetForegroundWindow(before);
    }
    let _ = DestroyWindow(hwnd);
    drop((src, base, work));
    if !e.status.is_empty() && (e.status.starts_with("Copied") || e.status.contains("Saved")) {
        crate::suite::notice(e.status);
    }
    if let Some((p, x, y)) = pinned {
        smooth_platform::util::thread("Pinned screenshot", move || pin(p, x, y));
    }
    copied
}
unsafe fn monitor_at(pt: POINT, x: i32, y: i32, full: Area) -> Area {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
        let r = info.rcMonitor;
        Area(r.left - x, r.top - y, r.right - r.left, r.bottom - r.top)
    } else {
        full
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore]
    fn right_click_keeps_editor_open() {
        let worker = std::thread::spawn(|| unsafe {
            let img = Pixels { w: 320, h: 180, bgra: vec![128; 320 * 180 * 4] };
            run(Suite::default(), Some(img));
        });
        unsafe {
            let mut window = None;
            for _ in 0..60 {
                if let Ok(h) = FindWindowW(w!("SmoothSuiteCanvas"), w!("Smooth Suite · Screenshot Studio")) {
                    let mut pid = 0;
                    GetWindowThreadProcessId(h, Some(&mut pid));
                    if pid == std::process::id() {
                        window = Some(h);
                        break;
                    }
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let h = window.expect("editor window");
            for m in [WM_RBUTTONDOWN, WM_RBUTTONUP, WM_CONTEXTMENU] {
                PostMessageW(Some(h), m, WPARAM(0), LPARAM(0)).unwrap();
            }
            std::thread::sleep(Duration::from_millis(400));
            assert!(IsWindow(Some(h)).as_bool());
            PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap();
        }
        worker.join().unwrap();
    }
    #[test]
    fn editor_leaves_space_for_toolbar_and_taskbar() {
        for work in [Area(0, 0, 1920, 1032), Area(-600, 64, 600, 704)] {
            let image = image_space(work);
            let toolbar_bottom = image.1 + image.3 + 12 + toolbar_size(work.2).2;
            assert_eq!(toolbar_bottom, work.1 + work.3 - 12);
            assert_eq!(image.0 + image.2, work.0 + work.2 - 12);
        }
    }

    #[test]
    fn png_capture_roundtrip() {
        if std::env::var_os("SMOOTH_TEST_CAPTURE_FOLDER").is_none() {
            return;
        }
        let _ = unsafe { windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED) };
        let p = Pixels { w: 24, h: 16, bgra: [27, 43, 188, 255].repeat(384) };
        let path = save_file(&p).unwrap();
        let decoded = image::load(&path.to_string_lossy(), 0);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(path.parent().unwrap(), PathBuf::from(std::env::var_os("USERPROFILE").unwrap()).join("Pictures").join("Screenshots"));
        assert_eq!(decoded.unwrap(), p);
    }
    #[test]
    fn quick_copy_only_exits_on_success() {
        let mut cfg = Suite::default();
        let mut status = String::new();
        let p = Pixels { w: 2, h: 2, bgra: vec![255; 16] };
        let clicked = finish_selection(&cfg, p.clone(), &mut status, |q| *q == p, |_| panic!("unexpected save"));
        assert_eq!(clicked, Some(p.clone()));
        assert!(finish_selection(&cfg, p.clone(), &mut status, |_| false, |_| false).is_none());
        assert!(status.contains("retry"));
        cfg.auto_copy = false;
        assert!(finish_selection(&cfg, p, &mut status, |_| panic!("edit first"), |_| false).is_none());
    }
    #[test]
    fn capture_and_notification_layout() {
        unsafe {
            let screen = GetDC(None);
            let base = Canvas::new(screen, 640, 300).unwrap();
            let work = Canvas::new(screen, 640, 300).unwrap();
            ReleaseDC(None, screen);
            let full = Area(0, 0, 640, 300);
            fill(base.0, 0, 0, 640, 300, 0x483d36);
            label(base.0, 110, 157, "Smooth Suite", 0xffffff, 32);
            let mut e = Editor::new();
            e.redraw(None, &base, &work, full, full);
            assert_eq!(e.buttons.iter().map(|(_, name)| *name).collect::<Vec<_>>(), ["Region", "Window", "Screen", "Close"]);
            let export = |name: &str, a: Area| {
                if let Some(path) = std::env::var_os("SMOOTH_EDITOR_PREVIEW") {
                    let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);
                    image::save_png(&std::path::Path::new(&path).with_file_name(name), &work.pixels(a).unwrap()).unwrap();
                }
            };
            export("capture-ui.png", full);
            e.start = Some((65, 118));
            e.mouse = (435, 230);
            e.redraw(None, &base, &work, full, full);
            assert!(e.buttons.is_empty());
            export("capture-drag.png", full);
            let captured = base.pixels(Area(65, 118, 370, 112)).unwrap();
            preview_card(work.0, &captured, None);
            export("capture-toast.png", Area(0, 0, PREVIEW_W, PREVIEW_H));
        }
    }
    #[test]
    fn reverse_drag_and_clamped_crop() {
        let a = Area::between((600, 200), (100, 40));
        assert_eq!(a, Area(100, 40, 500, 160));
        assert_eq!(a.bound((-50, 800)), (100, 200));
        assert!(!a.contains((600, 200)));
        assert!(!Area::between((4, 3), (4, 5)).valid());
    }
    #[test]
    fn toolbar_is_inside_monitor_and_separate_from_export() {
        unsafe {
            let screen = GetDC(None);
            let base = Canvas::new(screen, 960, 450).unwrap();
            let work = Canvas::new(screen, 960, 450).unwrap();
            ReleaseDC(None, screen);
            let full = Area(0, 0, 960, 450);
            fill(base.0, 0, 0, 960, 450, 0xf2c68c);
            label(base.0, 200, 120, "Smooth Suite", 0x291811, 44);
            label(base.0, 200, 190, "Capture  /  Annotate  /  Share", 0x291811, 20);
            let mut e = Editor::new();
            e.area = Some(Area(130, 55, 700, 240));
            e.status = "Selection copied".into();
            e.redraw(None, &base, &work, full, full);
            assert_eq!(e.buttons.len(), BUTTONS.len());
            assert!(e.buttons.iter().all(|(r, _)| r.0 >= 0 && r.1 >= 295 && r.0 + r.2 <= 960 && r.1 + r.3 <= 450));
            let p = work.pixels(full).unwrap();
            if let Some(path) = std::env::var_os("SMOOTH_EDITOR_PREVIEW") {
                let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);
                image::save_png(std::path::Path::new(&path), &p).unwrap();
                if std::env::var_os("SMOOTH_TEST_OCR").is_some() {
                    let text = ocr(&p).unwrap();
                    assert!(text.contains("Smooth"), "{text}");
                }
            }
        }
    }
    #[test]
    fn editor_outputs_only_selection() {
        unsafe {
            let screen = GetDC(None);
            let src = Canvas::new(screen, 160, 100).unwrap();
            let dst = Canvas::new(screen, 160, 100).unwrap();
            ReleaseDC(None, screen);
            fill(src.0, 0, 0, 160, 100, 0xffffff);
            let mut e = Editor::new();
            e.area = Some(Area(10, 10, 80, 60));
            for tool in ["Pen", "Arrow", "Box", "Oval", "Mark", "Pixel", "Blur", "Text"] {
                e.edits.push(Edit { tool, pts: vec![(15, 15), (60, 45)], color: 0x112233, width: 3, text: "Test".into() });
            }
            e.rebuild(&src, &dst, Area(0, 0, 160, 100));
            let p = e.output(&dst).unwrap();
            assert_eq!((p.w, p.h), (80, 60));
            assert!(p.bgra.iter().any(|v| *v < 250));
            assert!(p.bgra.chunks_exact(4).all(|v| v[3] == 255));
            e.edits.clear();
            e.rebuild(&src, &dst, Area(0, 0, 160, 100));
            e.scale = 50;
            let p = e.output(&dst).unwrap();
            assert_eq!((p.w, p.h), (40, 30));
            assert!(p.bgra.iter().all(|v| *v == 255));
        }
    }
}
