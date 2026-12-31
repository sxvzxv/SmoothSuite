#![allow(unsafe_op_in_unsafe_fn)]
use std::cell::RefCell;
use windows::Win32::{
    Foundation::{HWND, RECT},
    System::Com::*,
    UI::Shell::*,
};
use windows_sys::Win32::{Graphics::Gdi::InvalidateRect, UI::WindowsAndMessaging::GetClientRect};
thread_local! {static VIEW:RefCell<Option<IExplorerBrowser>>=const{RefCell::new(None)};}
pub fn active() -> bool {
    VIEW.with_borrow(Option::is_some)
}
pub unsafe fn close() {
    let v = VIEW.take();
    if let Some(v) = v {
        let _ = v.Destroy();
    }
}
unsafe fn open(h: HWND, path: &std::path::Path) -> windows::core::Result<()> {
    let item: IShellItem = SHCreateItemFromParsingName(&windows::core::HSTRING::from(path.as_os_str()), None)?;
    let v: IExplorerBrowser = CoCreateInstance(&ExplorerBrowser, None, CLSCTX_INPROC_SERVER)?;
    v.SetOptions(EBO_SHOWFRAMES | EBO_NOPERSISTVIEWSTATE)?;
    v.Initialize(h, &RECT::default(), None)?;
    if let Err(err) = v.BrowseToObject(&item, 0) {
        let _ = v.Destroy();
        return Err(err);
    }
    VIEW.set(Some(v));
    Ok(())
}
pub unsafe fn layout(x: i32, y: i32, r: i32, h: i32) -> i32 {
    let Some(v) = VIEW.with_borrow(Clone::clone) else { return 0 };
    let w = (r - x).max(0) / 2;
    let _ = v.SetRect(None, RECT { left: r - w, top: y, right: r, bottom: y + h });
    w
}
pub unsafe fn press(h: *mut std::ffi::c_void, lp: isize) -> bool {
    let mut r = std::mem::zeroed();
    GetClientRect(h, &mut r);
    let dx = r.right - lp as i16 as i32;
    if ((lp >> 16) as i16 as i32) < r.bottom - crate::ui::sc(crate::ui::STATUS_H) || dx > crate::ui::sc(232) {
        return false;
    }
    let mut p = crate::ST.with_borrow(|s| s.dir.clone());
    if dx > crate::ui::sc(114) {
        if let Some(action) = crate::ui::pin_action(&p) {
            if crate::ui::save_pin(&p, action).is_ok() {
                crate::ui::nav_refresh_pins();
            }
        }
    } else {
        if active() {
            close()
        } else {
            if !p.is_dir() {
                p = std::env::var_os("USERPROFILE").unwrap_or_default().into()
            }
            if open(HWND(h), &p).is_err() {
                return false;
            }
        }
        crate::ui::layout_children(r.right, r.bottom);
    }
    InvalidateRect(h, std::ptr::null(), 0);
    true
}
