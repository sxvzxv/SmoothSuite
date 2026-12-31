use smooth_platform::{util, wins};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        Mutex,
    },
    time::Duration,
};
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};
pub fn launch(n: u8) {
    match n {
        0 => notes(),
        1 => crate::canvas::INTRO.store(true, Relaxed),
        2 => crate::canvas::REST.store(true, Relaxed),
        3 => crate::canvas::RESET.store(true, Relaxed),
        4..=6 => crate::studio::lens(n - 3),
        7 | 8 => crate::parcel::begin(n == 7),
        9 => crate::parcel::stop(),
        10 => util::reveal(&util::data_dir().join("Notes.md").to_string_lossy()),
        11 => util::thread("Smooth Clean", review),
        12 => crate::canvas::EDIT.store(true, Relaxed),
        _ => {}
    }
}
unsafe fn note_class() -> windows::core::PCWSTR {
    unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if m == WM_CLOSE {
            let _ = PostMessageW(Some(h), WM_APP + 1, WPARAM(0), LPARAM(0));
            return LRESULT(0);
        }
        if m == WM_CTLCOLOREDIT {
            let d = HDC(w.0 as _);
            SetBkColor(d, COLORREF(0x1b1918));
            SetTextColor(d, COLORREF(0xf9f6f5));
            SetDCBrushColor(d, COLORREF(0x1b1918));
            return LRESULT(GetStockObject(DC_BRUSH).0 as isize);
        }
        DefWindowProcW(h, m, w, l)
    }
    let name = w!("SmoothNotesWindow");
    let class = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: name, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
    RegisterClassW(&class);
    name
}
pub fn notes() {
    static ACTIVE: AtomicBool = AtomicBool::new(false);
    if ACTIVE.swap(true, Relaxed) {
        unsafe {
            if let Ok(h) = FindWindowW(w!("SmoothNotesWindow"), w!("Smooth Notes")) {
                let _ = ShowWindow(h, SW_RESTORE);
                let _ = SetForegroundWindow(h);
            }
        }
        return;
    }
    util::thread("Smooth Notes", || unsafe {
        let path = util::data_dir().join("Notes.md");
        let initial = std::fs::read_to_string(&path);
        if path.exists() && initial.as_ref().map_or(true, |v| v.len() > 1_000_000 || v.contains('\0')) {
            util::reveal(&path.to_string_lossy());
            ACTIVE.store(false, Relaxed);
            return;
        }
        let value = initial.unwrap_or_default().replace("\r\n", "\n").replace('\n', "\r\n");
        if let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            note_class(),
            w!("Smooth Notes"),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            406,
            346,
            None,
            None,
            None,
            None,
        ) {
            use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
            let dark = 1i32;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
            let mut area = RECT::default();
            let _ = GetClientRect(hwnd, &mut area);
            if let Ok(edit) = CreateWindowExW(
                Default::default(),
                w!("EDIT"),
                &HSTRING::from(&value),
                WS_CHILD | WS_VISIBLE | WS_VSCROLL | WINDOW_STYLE((ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32),
                0,
                0,
                area.right,
                area.bottom,
                Some(hwnd),
                None,
                None,
                None,
            ) {
                SendMessageW(edit, WM_SETFONT, Some(WPARAM(crate::suite::weighted_font(17, false, 400).0 as usize)), Some(LPARAM(1)));
                SendMessageW(edit, 0x00c5, Some(WPARAM(1_000_000)), None);
                SendMessageW(edit, 0x00d3, Some(WPARAM(3)), Some(LPARAM(16 | (16 << 16))));
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = SetForegroundWindow(hwnd);
                let _ = SetFocus(Some(edit));
                let _ = SetTimer(Some(hwnd), 1, 600, None);
                let mut msg = MSG::default();
                let mut last = value;
                while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                    let closing = msg.message == WM_APP + 1 || msg.message == WM_KEYDOWN && msg.wParam.0 == VK_ESCAPE.0 as usize;
                    let save = msg.message == WM_KEYDOWN && msg.wParam.0 == 83 && GetKeyState(VK_CONTROL.0 as i32) < 0;
                    if closing || save || msg.message == WM_TIMER && SendMessageW(edit, 0x00b8, None, None).0 != 0 {
                        let mut b = vec![0u16; GetWindowTextLengthW(edit) as usize + 1];
                        let n = GetWindowTextW(edit, &mut b);
                        let body = String::from_utf16_lossy(&b[..n as usize]);
                        if body != last {
                            if smooth_core::store::write_atomic(&path, body.replace("\r\n", "\n").as_bytes()).is_ok() {
                                SendMessageW(edit, 0x00b9, Some(WPARAM(0)), None);
                                last = body
                            } else if closing {
                                MessageBoxW(Some(hwnd), w!("Couldn't save Notes.md. Copy your text before closing."), w!("Smooth Notes"), MB_ICONWARNING);
                                continue;
                            }
                        }
                        if closing {
                            break;
                        }
                    }
                    if save {
                        continue;
                    }
                    if msg.message == WM_KEYDOWN && msg.wParam.0 == 65 && GetKeyState(VK_CONTROL.0 as i32) < 0 {
                        SendMessageW(edit, 0xb1, Some(WPARAM(0)), Some(LPARAM(-1)));
                        continue;
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            let _ = DestroyWindow(hwnd);
        }
        ACTIVE.store(false, Relaxed);
    });
}
fn zone(a: RECT, k: u8) -> RECT {
    let (w, h) = (a.right - a.left, a.bottom - a.top);
    let split = a.left + w / 2;
    let mid = a.top + h / 2;
    let mut r = a;
    match k {
        0 => r.right = split,
        1 => r.left = split,
        2 => {
            r.left += w / 6;
            r.right -= w / 6;
            r.top += h / 10;
            r.bottom -= h / 10;
        }
        3..=6 => {
            if k % 2 == 1 {
                r.right = split
            } else {
                r.left = split
            }
            if k <= 4 {
                r.bottom = mid
            } else {
                r.top = mid
            }
        }
        7..=9 => {
            r.left = a.left + w * (k as i32 - 7) / 3;
            r.right = a.left + w * (k as i32 - 6) / 3;
        }
        _ => {}
    }
    r
}
pub fn arrange(hwnd: isize, pid: u32, k: u8) {
    unsafe {
        let hw = HWND(hwnd as _);
        if !wins::exists(hwnd) || wins::pid(hw) != pid || pid == std::process::id() || wins::is_shell(pid) {
            return;
        }
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as _, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(hw, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() {
            return;
        }
        let r = zone(m.rcWork, k);
        if IsZoomed(hw).as_bool() || IsIconic(hw).as_bool() {
            let _ = ShowWindowAsync(hw, SW_RESTORE);
        }
        let _ = SetWindowPos(hw, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
    }
}
#[derive(Default)]
pub struct Magnet {
    target: Option<(isize, u32)>,
    pending: Option<u8>,
}
impl Magnet {
    pub unsafe fn poll(&mut self, pt: POINT) {
        let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as _, ..Default::default() };
        if GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 {
            if GetAsyncKeyState(VK_SHIFT.0 as i32) >= 0 || GetGUIThreadInfo(0, &mut g).is_err() || !g.flags.contains(GUI_INMOVESIZE) || g.hwndMoveSize.is_invalid() {
                *self = Self::default();
                return;
            }
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as _, ..Default::default() };
            if !GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() {
                return;
            }
            self.target = Some((g.hwndMoveSize.0 as isize, wins::pid(g.hwndMoveSize)));
            let r = m.rcMonitor;
            let x = pt.x - r.left;
            let y = pt.y - r.top;
            self.pending = if x < 32 || pt.x >= r.right - 32 {
                Some(
                    u8::from(x >= 32)
                        + if y < 90 {
                            3
                        } else if pt.y >= r.bottom - 90 {
                            5
                        } else {
                            0
                        },
                )
            } else if y < 32 {
                Some(7 + (3 * x / (r.right - r.left).max(1)).clamp(0, 2) as u8)
            } else {
                None
            };
        } else if let (Some((hw, p)), Some(k)) = (self.target.take(), self.pending.take()) {
            arrange(hw, p, k)
        }
    }
}
pub static REVIEW: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
pub static SCANNING: AtomicBool = AtomicBool::new(false);
fn review() {
    if SCANNING.swap(true, Relaxed) {
        return;
    }
    let mut rows = vec![];
    for base in [std::env::temp_dir(), std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())] {
        let temp = base == std::env::temp_dir();
        if let Ok(files) = base.read_dir() {
            for e in files.flatten().take(5000) {
                let Ok(m) = e.metadata() else { continue };
                use std::os::windows::fs::MetadataExt;
                if m.file_attributes() & 1024 != 0 || m.modified().ok().and_then(|v| v.elapsed().ok()).unwrap_or_default() < Duration::from_secs(if temp { 7 } else { 90 } * 86400) {
                    continue;
                }
                let reason = if temp && m.is_file() {
                    format!("Old temporary file · {:.1} MB", m.len() as f64 / 1048576.)
                } else if !temp && m.is_dir() && e.path().read_dir().is_ok_and(|mut v| v.next().is_none()) {
                    "Empty app folder · 90+ days old".to_string()
                } else {
                    continue;
                };
                rows.push((e.path().to_string_lossy().into_owned(), reason));
                if rows.len() >= 250 {
                    break;
                }
            }
        }
    }
    *REVIEW.lock().unwrap() = rows;
    SCANNING.store(false, Relaxed);
    crate::suite::notice("Cleanup review ready".into());
}
#[test]
fn layouts() {
    let r = RECT { left: -1920, right: 0, top: 0, bottom: 1040 };
    assert_eq!(zone(r, 0).right, zone(r, 1).left);
    assert_eq!(zone(r, 7).right, zone(r, 8).left);
    assert_eq!(zone(r, 5).top, zone(r, 3).bottom);
}

#[derive(Default)]
pub struct Radar {
    pub apps: Vec<(String, u64, u64)>,
    pub connections: Vec<(String, u32)>,
    last: Option<std::time::Instant>,
}
pub static RADAR: std::sync::LazyLock<Mutex<Radar>> = std::sync::LazyLock::new(Default::default);
pub fn radar() {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Relaxed) {
        return;
    }
    util::thread("Smooth Radar", || {
        use windows::Win32::NetworkManagement::IpHelper::*;
        let mut map = std::collections::BTreeMap::new();
        unsafe {
            let mut bytes = 0;
            GetExtendedTcpTable(None, &mut bytes, false, 2, TCP_TABLE_OWNER_PID_CONNECTIONS, 0);
            if bytes > 4 && bytes < 16777216 {
                let mut buf = vec![0u32; (bytes as usize).div_ceil(4)];
                if GetExtendedTcpTable(Some(buf.as_mut_ptr().cast()), &mut bytes, false, 2, TCP_TABLE_OWNER_PID_CONNECTIONS, 0) == 0 {
                    for row in buf[1..].chunks_exact(6).take(buf[0] as usize) {
                        if row[0] == 5 {
                            *map.entry(row[5]).or_insert(0u32) += 1;
                        }
                    }
                }
            }
        }
        let mut rows: Vec<_> = map.into_iter().filter_map(|(p, count)| Some((util::file_stem(&util::process_path(p)?), count))).collect();
        rows.sort_by_key(|v| std::cmp::Reverse(v.1));
        rows.truncate(24);
        let refresh = {
            let mut r = RADAR.lock().unwrap();
            r.connections = rows;
            r.last.is_none_or(|t| t.elapsed().as_secs() >= 30)
        };
        if refresh {
            let apps = usage().unwrap_or_default();
            let mut r = RADAR.lock().unwrap();
            r.apps = apps;
            r.last = Some(std::time::Instant::now());
        }
        BUSY.store(false, Relaxed);
    });
}
fn usage() -> windows::core::Result<Vec<(String, u64, u64)>> {
    use windows::{Foundation::DateTime, Networking::Connectivity::*};
    let profile = NetworkInformation::GetInternetConnectionProfile()?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
    let clock = |s| DateTime { UniversalTime: (s + 11644473600i64) * 10000000i64 };
    let list = profile.GetAttributedNetworkUsageAsync(clock(now - 86400), clock(now), NetworkUsageStates::default())?.join()?;
    let mut rows = vec![];
    for item in list {
        let name = item.AttributionName()?.to_string();
        rows.push((if name.is_empty() { item.AttributionId()?.to_string() } else { name }, item.BytesReceived()?, item.BytesSent()?));
    }
    rows.sort_by_key(|v| std::cmp::Reverse(v.1.saturating_add(v.2)));
    rows.truncate(20);
    Ok(rows)
}
