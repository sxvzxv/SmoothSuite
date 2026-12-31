use smooth_platform::image::Pixels;
use std::sync::OnceLock;
use windows::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};
fn lerp(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0., 1.);
    let mut out = 0;
    for k in [0, 8, 16] {
        let x = ((a >> k) & 255u32) as f32;
        let y = ((b >> k) & 255u32) as f32;
        out |= ((x + (y - x) * t).round() as u32) << k;
    }
    out
}
fn sample(which: usize, x: f32, y: f32) -> Option<u32> {
    let rect = |l: f32, t: f32, w: f32, h: f32, r: f32| {
        let a = (x - l - w * 0.5).abs() - w * 0.5 + r;
        let b = (y - t - h * 0.5).abs() - h * 0.5 + r;
        a.max(0.).hypot(b.max(0.)) <= r
    };
    let (u, v) = (x - 32., y - 32.);
    let d = u.hypot(v);
    match which {
        4 => {
            for (dx, dy, c) in [(5., 5., 0xe5ebff), (34., 5., 0x9ab6f8), (5., 34., 0xa3f2df), (34., 34., 0x607aca)] {
                if rect(dx, dy, 25., 25., 11.) {
                    return Some(c);
                }
            }
            None
        }
        5 => {
            if !rect(4., 9., 56., 46., 7.) {
                return None;
            }
            if y < 19. {
                return Some(0x4674b3);
            }
            for i in 0..3 {
                let xx = 14. + 18. * i as f32;
                if rect(xx - 5., 25. + i as f32 * 5., 10., 7., 3.) {
                    return Some(0x1767ba);
                }
                if rect(xx - 1.5, 23., 3., 25., 1.) {
                    return Some(0x7699b8);
                }
            }
            Some(0xe0efff)
        }
        6 => {
            if !rect(3., 10., 58., 44., 7.) {
                return None;
            }
            if y < 20. {
                return Some(0x9f92ff);
            }
            if (u + 14.).abs() < 7. && ((v - 5.).abs() + u + 14. - 5.).abs() < 2.6 || rect(32., 42., 15., 3.5, 1.) {
                return Some(0xe2f4ff);
            }
            Some(0x393659)
        }
        3 => {
            if !rect(6., 3., 52., 58., 11.) {
                return None;
            }
            if y < 19. {
                return Some(lerp(0xffdb73, 0xffba2e, y / 19.));
            }
            for (n, r) in [43., 48., 37.].iter().enumerate() {
                if rect(14., 26. + 9. * n as f32, *r - 14., 3., 1.5) {
                    return Some(0x82765f);
                }
            }
            Some(0xfff6db)
        }
        0 => {
            if rect(2., 22., 60., 36., 6.) {
                return Some(lerp(0xffe88a, 0xffad19, (y - 22.) / 36.));
            }
            if rect(5., 18., 54., 22., 4.) {
                return Some(0xfff7dc);
            }
            if rect(3., 9., 25., 27., 5.) || rect(3., 14., 58., 34., 5.) {
                return Some(0xe68a0a);
            }
            None
        }
        1 => {
            if !rect(3., 4., 58., 56., 13.) {
                return None;
            }
            let mut col = lerp(0x47e2d2, 0x1268c2, (x + y - 8.) / 108.);
            if rect(8., 9., 48., 46., 9.) {
                col = lerp(0x17476b, 0x0a2544, y / 55.);
                for (n, top) in [31., 22., 35., 16.].into_iter().enumerate() {
                    if rect(14. + n as f32 * 10., top, 6., 48. - top, 2.5) {
                        col = lerp(0xb7fff2, 0x2ec5e9, (y - top) / 32.);
                    }
                }
            }
            Some(col)
        }
        _ => {
            if !rect(3., 3., 58., 58., 15.) {
                return None;
            }
            let mut col = lerp(0x87dbff, 0x3946d4, (y + 0.28 * x - 4.) / 72.);
            let edge = 19. + 4. * ((v.atan2(u) * 8.).cos() * 2. + 0.45).clamp(0., 1.);
            if d < edge && d > 9. {
                col = lerp(0xffffff, 0xb7dcff, y / 63.);
            }
            if d <= 9. {
                col = lerp(0x233aa2, 0x679bff, y / 44.);
            }
            Some(col)
        }
    }
}
fn render(which: usize, n: u32) -> Pixels {
    let mut bgra = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let mut sums = [0u32; 4];
            for j in 0..4 {
                for i in 0..4 {
                    let unit = 16. / n as f32;
                    if let Some(c) = sample(which, ((4 * x + i) as f32 + 0.5) * unit, ((4 * y + j) as f32 + 0.5) * unit) {
                        for k in 0..3 {
                            sums[k] += (c >> (8 * k)) & 255;
                        }
                        sums[3] += 255;
                    }
                }
            }
            bgra.extend(sums.map(|v| ((v + 8) / 16) as u8));
        }
    }
    Pixels { w: n, h: n, bgra }
}
pub fn image(key: &str) -> Option<Pixels> {
    let i = match key {
        "smooth:files" => 0,
        "smooth:tasks" => 1,
        "smooth:settings" | "smooth:windows" => 2,
        "smooth:suite" => 4,
        "smooth:control" => 5,
        "smooth:run" => 6,
        "smooth:notes" => 3,
        _ => return None,
    };
    static CACHE: [OnceLock<Pixels>; 7] = [const { OnceLock::new() }; 7];
    Some(CACHE[i].get_or_init(|| render(i, 96)).clone())
}
fn handle(which: usize, n: i32) -> isize {
    let p = render(which, n as u32);
    unsafe {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: n, biHeight: -n, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let Ok(color) = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) else { return 0 };
        std::ptr::copy_nonoverlapping(p.bgra.as_ptr(), bits.cast::<u8>(), p.bgra.len());
        let mask = CreateBitmap(n, n, 1, 1, None);
        let icon = CreateIconIndirect(&ICONINFO { fIcon: true.into(), hbmColor: color, hbmMask: mask, ..Default::default() });
        let _ = DeleteObject(mask.into());
        let _ = DeleteObject(color.into());
        icon.map_or(0, |h| h.0 as isize)
    }
}
pub fn apply(hwnd: isize, i: usize) {
    // WM_SETICON borrows its handle. These six shared handles live for the entire process.
    static ICONS: [OnceLock<isize>; 6] = [const { OnceLock::new() }; 6];
    for (small, size) in [(0, 24), (1, 64)] {
        let icon = *ICONS[i * 2 + small].get_or_init(|| handle(i, size));
        if icon != 0 {
            unsafe {
                SendMessageW(HWND(hwnd as _), WM_SETICON, Some(WPARAM(small)), Some(LPARAM(icon)));
            }
        }
    }
}
#[test]
fn suite_icons_have_alpha() {
    for i in 0..7 {
        let p = render(i, 64);
        assert_eq!(p.bgra[3], 0);
        assert!(p.bgra.chunks_exact(4).all(|p| p[..3].iter().all(|v| *v <= p[3])));
        assert!(p.bgra.chunks_exact(4).any(|p| p[3] == 255));
    }
}
