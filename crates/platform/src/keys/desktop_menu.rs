use super::*;
use std::{
    cell::Cell,
    sync::mpsc::{self, SyncSender},
    time::Duration,
};
use windows::Win32::{
    System::Variant::VARIANT,
    UI::Accessibility::{AccessibleObjectFromPoint, ROLE_SYSTEM_LIST},
};

type Probe = (POINT, SyncSender<bool>);
thread_local! {
 static QUERY:RefCell<Option<SyncSender<Probe>>>=const{RefCell::new(None)};
 static PRESS:Cell<Option<POINT>>=const{Cell::new(None)};
}

fn class(h: HWND, name: &str) -> bool {
    let mut buf = [0u16; 48];
    let n = unsafe { GetClassNameW(h, &mut buf) } as usize;
    buf[..n].iter().copied().eq(name.encode_utf16())
}
fn desktop(pt: POINT) -> bool {
    unsafe {
        let h = WindowFromPoint(pt);
        if !class(h, "SysListView32") {
            return false;
        }
        let Ok(view) = GetParent(h) else { return false };
        if !class(view, "SHELLDLL_DefView") {
            return false;
        }
        let root = GetAncestor(view, GA_ROOT);
        class(root, "Progman") || class(root, "WorkerW")
    }
}
fn empty_space(pt: POINT) -> bool {
    unsafe {
        let mut acc = None;
        let mut child = VARIANT::default();
        if AccessibleObjectFromPoint(pt, &mut acc, &mut child).is_err() || i32::try_from(&child) != Ok(0) {
            return false;
        }
        let Some(a) = acc else {
            return false;
        };
        a.get_accRole(&child).ok().and_then(|role| u32::try_from(&role).ok()) == Some(ROLE_SYSTEM_LIST)
    }
}
fn probe(pt: POINT) -> bool {
    let (tx, rx) = mpsc::sync_channel(1);
    let sent = QUERY.with_borrow(|q| q.as_ref().is_some_and(|s| s.try_send((pt, tx)).is_ok()));
    sent && rx.recv_timeout(Duration::from_millis(55)).unwrap_or(false)
}
unsafe extern "system" fn mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && matches!(w.0 as u32, WM_RBUTTONDOWN | WM_RBUTTONUP) {
            let pt = (*(l.0 as *const MSLLHOOKSTRUCT)).pt;
            if w.0 as u32 == WM_RBUTTONDOWN {
                PRESS.set(None);
                if DESKTOP_MENU.load(Relaxed) && GetAsyncKeyState(VK_SHIFT.0 as i32) >= 0 && desktop(pt) && probe(pt) {
                    PRESS.set(Some(pt));
                    return LRESULT(1);
                }
            } else if let Some(from) = PRESS.take() {
                if pt.x.abs_diff(from.x) < 6 && pt.y.abs_diff(from.y) < 6 && desktop(pt) {
                    STATE.with_borrow(|(_, post)| {
                        if let Some(send) = post {
                            send(Key::DesktopMenu(from.x, from.y))
                        }
                    });
                }
                return LRESULT(1);
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}
pub(super) fn install() -> Option<HHOOK> {
    let (tx, rx) = mpsc::sync_channel::<Probe>(1);
    // Accessibility queries can block in Explorer. Keep them off the hook thread
    // and leave the native click alone if the shell is slow or unreachable.
    crate::util::thread("Desktop hit test", move || {
        while let Ok((pt, reply)) = rx.recv() {
            let _ = reply.send(empty_space(pt));
        }
    });
    QUERY.set(Some(tx));
    unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), None, 0).ok() }
}
