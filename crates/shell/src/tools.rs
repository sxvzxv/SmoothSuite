//! Smooth-only app routing. No Explorer associations or system-wide overrides.
use smooth_core::color::Palette;
use smooth_platform::apps::App;

#[cfg(test)]
mod lifecycle {
    use super::*;
    use std::{thread, time::Duration};
    use windows::Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::WindowsAndMessaging::*,
    };

    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreateDesktopW(name: *const u16, device: usize, mode: usize, flags: u32, access: u32, attrs: usize) -> isize;
        fn SetThreadDesktop(d: isize) -> i32;
        fn CloseDesktop(d: isize) -> i32;
    }

    #[test]
    #[ignore = "Requires an interactive Windows session with desktop creation rights"]
    fn integrated_windows_reopen() {
        // Keep the test windows off the user's desktop. Only address windows of this process.
        let name: Vec<_> = format!("SuiteTest-{}\0", std::process::id()).encode_utf16().collect();
        let desk = unsafe { CreateDesktopW(name.as_ptr(), 0, 0, 0, 0x1ff, 0) };
        assert_ne!(desk, 0);
        let _ = winrust_common::style::SUITE_ICON.set(crate::toolicons::apply);
        winrust_common::style::set_suite_palette(true, "bg=171717;text=f6f6f8;accent=4a4a4a");
        thread::spawn(move || unsafe {
            assert_ne!(SetThreadDesktop(desk), 0);
            for pass in 1..=2 {
                let mut threads = vec![];
                for (id, title, _, run) in TOOLS {
                    let run: fn() = if id == "smooth:settings" && pass == 2 { rust_settings::display_settings } else { run };
                    threads.push(
                        thread::Builder::new()
                            .stack_size(4194304)
                            .name(title.to_string())
                            .spawn(move || {
                                assert_ne!(SetThreadDesktop(desk), 0);
                                run();
                            })
                            .unwrap(),
                    );
                }
                let mut found = Vec::new();
                for class in ["RustExplorer", "NativeWindowsGuiWindow", "SmoothSuiteSettings"] {
                    let c = windows::core::HSTRING::from(class);
                    let mut h = HWND::default();
                    for _ in 0..100 {
                        if let Ok(w) = FindWindowW(&c, None) {
                            if smooth_platform::wins::pid(w) == std::process::id() && IsWindowVisible(w).as_bool() {
                                h = w;
                                break;
                            }
                        }
                        thread::sleep(Duration::from_millis(100));
                    }
                    eprintln!("pass {pass} {class} {h:?}");
                    assert!(!h.is_invalid());
                    let icon = SendMessageW(h, WM_GETICON, Some(WPARAM(1)), None);
                    assert_ne!(icon.0, 0, "Missing icon for {class}");
                    found.push(h);
                }
                thread::sleep(Duration::from_millis(1200));
                let peek = thread::spawn(move || {
                    assert_ne!(SetThreadDesktop(desk), 0);
                    crate::desktools::viewer(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml").as_path()).unwrap();
                });
                let mut window = None;
                for _ in 0..40 {
                    thread::sleep(Duration::from_millis(50));
                    if let Ok(h) = FindWindowW(windows::core::w!("SmoothSuiteCanvas"), windows::core::w!("Smooth Peek")) {
                        if smooth_platform::wins::pid(h) == std::process::id() {
                            window = Some(h);
                            break;
                        }
                    }
                }
                let h = window.expect("Smooth Peek");
                PostMessageW(Some(h), WM_KEYDOWN, WPARAM(39), LPARAM(0)).unwrap();
                PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap();
                peek.join().unwrap();
                eprintln!("Closed preview");
                let explorer = found[0];
                let mut rc = windows::Win32::Foundation::RECT::default();
                GetClientRect(explorer, &mut rc).unwrap();
                let point = windows::Win32::Foundation::POINT { x: rc.right - 80, y: rc.bottom / 2 };
                let before = ChildWindowFromPoint(explorer, point);
                let split = || PostMessageW(Some(explorer), WM_LBUTTONDOWN, WPARAM(1), LPARAM((((rc.bottom - 12) << 16) | (rc.right - 45)) as isize)).unwrap();
                split();
                thread::sleep(Duration::from_millis(950));
                let after = ChildWindowFromPoint(explorer, point);
                assert_ne!(before, after, "Explorer split pane missing");
                assert_ne!(after, explorer);
                if pass == 1 {
                    split();
                    thread::sleep(Duration::from_millis(300));
                    assert_eq!(ChildWindowFromPoint(explorer, point), before);
                }
                let folder = std::env::var("USERPROFILE").unwrap();
                rust_explorer::open_bookmark(folder).unwrap();
                thread::sleep(Duration::from_millis(500));
                assert_eq!(FindWindowW(windows::core::w!("RustExplorer"), None).unwrap(), explorer);
                let display = thread::spawn(move || {
                    assert_ne!(SetThreadDesktop(desk), 0);
                    rust_settings::display_settings();
                });
                thread::sleep(Duration::from_millis(500));
                assert!(display.is_finished(), "Display should reuse Settings");
                display.join().unwrap();
                assert_eq!(FindWindowW(windows::core::w!("SmoothSuiteSettings"), None).unwrap(), found[2]);
                for &h in &found {
                    PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap();
                }
                thread::sleep(Duration::from_millis(500));
                // A tray-configured Task Manager deliberately stays alive on close.
                if IsWindow(Some(found[1])).as_bool() && !IsWindowVisible(found[1]).as_bool() {
                    let tid = GetWindowThreadProcessId(found[1], None);
                    let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
                }
                for t in threads {
                    for _ in 0..60 {
                        if t.is_finished() {
                            break;
                        }
                        thread::sleep(Duration::from_millis(100));
                    }
                    assert!(t.is_finished(), "did not exit: {:?}", t.thread().name());
                    t.join().unwrap();
                }
            }
        })
        .join()
        .unwrap();
        unsafe {
            CloseDesktop(desk);
        }
    }
}

const TOOLS: [(&str, &str, &str, fn()); 3] = [
    ("smooth:files", "File Explorer", "explorer.exe", rust_explorer::run),
    ("smooth:tasks", "Task Manager", "taskmgr.exe", rtaskmgr_win32::run),
    ("smooth:settings", "Settings", "ms-settings:", rust_settings::run),
];

pub fn catalog(apps: &mut Vec<App>) {
    for (id, name) in [("smooth:suite", "Smooth Suite Settings"), ("smooth:windows", "Windows Settings"), ("smooth:control", "Control Panel"), ("smooth:run", "Run (Win + R)")] {
        if !apps.iter().any(|a| a.id == id) {
            apps.push(App { id: id.into(), name: name.into(), ..Default::default() });
        }
    }
    if !apps.iter().any(|a| a.id == "smooth:notes") {
        apps.push(App { id: "smooth:notes".into(), name: "Smooth Notes".into(), ..Default::default() });
    }
    for (id, name, _, _) in TOOLS {
        if !apps.iter().any(|a| a.id == id) {
            apps.push(App { id: id.into(), name: name.into(), ..Default::default() });
        }
    }
    apps.sort_by_cached_key(|a| a.name.to_lowercase());
}

static TOOL_PALETTE: std::sync::Mutex<Option<Palette>> = std::sync::Mutex::new(None);
pub fn sync_theme(p: Palette, font: &str) {
    *TOOL_PALETTE.lock().unwrap() = Some(p);
    let _ = winrust_common::style::SUITE_ICON.set(crate::toolicons::apply);
    let _ = rust_explorer::PEEK.set(crate::desktools::peek);
    winrust_common::style::set_suite_face(font);
    winrust_common::style::set_suite_palette(p.dark, &colors(p));
}
fn colors(p: Palette) -> String {
    let accent = p.solid.mix(p.accent, p.accent.a);
    let over = |c: smooth_core::color::Color| p.solid.mix(c, c.a);
    let card = over(p.card);
    [("bg", p.solid), ("text", p.text), ("accent", accent), ("dim", over(p.dim)), ("hover", card), ("active", card.mix(p.raised, p.raised.a)), ("line", over(p.line)), ("icon", over(p.dim))]
        .into_iter()
        .map(|(k, c)| format!("{k}={}", &c.hex()[1..]))
        .collect::<Vec<_>>()
        .join(";")
}

pub fn open(id: &str, p: Palette) -> bool {
    if id == "smooth:notes" {
        crate::extras::notes();
        return true;
    }
    let p = TOOL_PALETTE.lock().unwrap().unwrap_or(p);
    let id = if id == "Microsoft.Windows.Explorer" { "explorer.exe" } else { id };
    for (key, name, native, run) in TOOLS {
        let display = key == "smooth:settings" && id.eq_ignore_ascii_case("ms-settings:display");
        if key == id || id.eq_ignore_ascii_case(native) || display {
            let run: fn() = if display { rust_settings::display_settings } else { run };
            winrust_common::style::set_suite_palette(p.dark, &colors(p));
            // Each tool owns a Win32 message loop and initializes its own COM apartment.
            // The normal job pool has a 512 KiB stack and initializes MTA instead.
            if std::thread::Builder::new()
                .name(name.into())
                .stack_size(4 * 1024 * 1024)
                .spawn(move || {
                    let _worker = crate::health::enter(name);
                    run()
                })
                .is_err()
            {
                smooth_platform::util::open(if display { "ms-settings:display" } else { native });
            }
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::color::rgb;
    #[test]
    fn neutral_theme_transfer() {
        let p = Palette::new(true, rgb(0x4a4a4a), 0.3);
        assert!(colors(p).starts_with("bg=171717;text=f6f6f8;accent=4a4a4a;"));
        assert_eq!(colors(p).split(';').count(), 8);
    }
}
