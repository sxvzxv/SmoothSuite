#![allow(unsafe_op_in_unsafe_fn)]
use smooth_platform::{
    image::{self, Pixels},
    util,
};
use std::path::{Path, PathBuf};
use windows::{
    core::*,
    Data::Pdf::*,
    Storage::{StorageFile, Streams::*},
    Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*},
};
pub fn palette(mut p: smooth_core::color::Palette, hex: &str) -> smooth_core::color::Palette {
    use smooth_core::color::Color;
    if let Some(c) = Color::parse(hex) {
        p.accent = c;
        p.on_accent = if c.contrast(Color::WHITE) > c.contrast(Color::BLACK) { Color::WHITE } else { Color::BLACK };
        p.card = p.card.mix(c.alpha(p.card.a), 0.10);
        p.raised = p.raised.mix(c.alpha(p.raised.a), 0.15);
    }
    p
}
fn fail(s: &str) -> Error {
    Error::new(E_FAIL, s)
}
fn alert(msg: &str) {
    unsafe {
        let _ = MessageBoxW(None, &HSTRING::from(msg), w!("Smooth Suite"), MB_OK);
    }
}
struct Runtime;
impl Runtime {
    fn start() -> Result<Self> {
        unsafe { windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED)? };
        Ok(Self)
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        unsafe { windows::Win32::System::WinRT::RoUninitialize() }
    }
}
pub fn choose(n: u8) {
    util::thread("Smooth tools", move || {
        let Some(path) = crate::pick::select(n) else { return };

        if n <= 2 {
            peek(path.into());
            return;
        }
        util::thread("Smooth Converter", move || match convert(Path::new(&path), n) {
            Ok(out) => alert(&format!("Saved a new copy\n{}", out.display())),
            Err(e) => alert(&format!("Conversion failed\n{e}")),
        });
    });
}
pub fn peek(p: PathBuf) {
    util::thread("Smooth Peek", move || {
        if let Err(e) = unsafe { viewer(&p) } {
            alert(&format!("Preview unavailable\n{e}"))
        }
    });
}
fn ext(p: &Path) -> String {
    p.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase()
}
fn file(p: &Path) -> Result<StorageFile> {
    StorageFile::GetFileFromPathAsync(&HSTRING::from(p.as_os_str()))?.join()
}
fn page(doc: &PdfDocument, i: u32) -> Result<Pixels> {
    let p = doc.GetPage(i)?;
    let stream = InMemoryRandomAccessStream::new()?;
    let opts = PdfPageRenderOptions::new()?;
    let s = p.Size()?;
    let scale = 2400. / s.Width.max(s.Height).max(1.);
    opts.SetDestinationWidth((s.Width * scale).max(1.) as u32)?;
    opts.SetDestinationHeight((s.Height * scale).max(1.) as u32)?;
    p.RenderWithOptionsToStreamAsync(&stream, &opts)?.join()?;
    p.Close()?;
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    let n = reader.LoadAsync(stream.Size()?.try_into().map_err(|_| fail("Page too large"))?)?.join()?;
    let mut bytes = vec![0; n as usize];
    reader.ReadBytes(&mut bytes)?;
    image::decode(&bytes, 2400)
}
fn convert(p: &Path, n: u8) -> Result<PathBuf> {
    use windows::Media::{MediaProperties::*, Transcoding::*};
    let _runtime = Runtime::start()?;
    let _worker = crate::health::enter("Converter");
    let suffix = match n {
        3 => "png",
        4 => "mp4",
        5 => "mp3",
        _ => "txt",
    };
    let out = p.with_file_name(format!("{} - Smooth.{suffix}", p.file_stem().unwrap_or_default().to_string_lossy()));
    let f = std::fs::OpenOptions::new().create_new(true).write(true).open(&out).map_err(|_| fail("Cannot create output. Check permissions or rename the existing Smooth copy."))?;
    drop(f);
    let result = (|| -> Result<()> {
        match n {
            3 => {
                let pixels = if ext(p) == "pdf" { page(&PdfDocument::LoadFromFileAsync(&file(p)?)?.join()?, 0)? } else { image::load(&p.to_string_lossy(), 8192)? };
                image::save_png(&out, &pixels)?;
            }
            4 | 5 => {
                let profile = if n == 4 { MediaEncodingProfile::CreateMp4(VideoEncodingQuality::HD1080p)? } else { MediaEncodingProfile::CreateMp3(AudioEncodingQuality::High)? };
                let op = MediaTranscoder::new()?.PrepareFileTranscodeAsync(&file(p)?, &file(&out)?, &profile)?.join()?;
                if !op.CanTranscode()? {
                    return Err(fail("Unsupported media format or missing Windows codec"));
                }
                op.TranscodeAsync()?.join()?;
            }
            _ => {
                let s = read_text(p)?;
                std::fs::write(&out, s).map_err(|_| fail("Could not save text"))?;
            }
        }
        Ok(())
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&out);
        return Err(e);
    }
    Ok(out)
}
fn read_text(p: &Path) -> Result<String> {
    use std::io::Read;
    let mut b = Vec::new();
    std::fs::File::open(p).and_then(|f| f.take(4_194_305).read_to_end(&mut b)).map_err(|_| fail("Cannot read file"))?;
    if b.len() > 4_194_304 {
        return Err(fail("Text limit is 4 MiB"));
    }
    if b.starts_with(&[255, 254]) || b.starts_with(&[254, 255]) {
        if b.len() % 2 != 0 {
            return Err(fail("Incomplete UTF-16"));
        }
        let words = b[2..].chunks_exact(2).map(|x| if b[0] == 255 { u16::from_le_bytes([x[0], x[1]]) } else { u16::from_be_bytes([x[0], x[1]]) }).collect::<Vec<_>>();
        return String::from_utf16(&words).map_err(|_| fail("Invalid UTF-16"));
    }
    if b.contains(&0) {
        return Err(fail("Unsupported file format"));
    }
    String::from_utf8(b.strip_prefix(&[239, 187, 191]).unwrap_or(&b).to_vec()).map_err(|_| fail("Unsupported text encoding"))
}
struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}
const CONTROLS: [(i32, i32, usize, &str); 5] = [(16, 120, 33, "Previous"), (128, 206, 34, "Next"), (224, 273, 189, "−"), (280, 329, 187, "+"), (336, 399, 48, "Fit")];
fn wheel_action(delta: i16, ctrl: bool, zoom: f32) -> usize {
    match (ctrl, zoom > 1., delta > 0) {
        (true, _, true) => 187,
        (true, _, false) => 189,
        (_, true, true) => 38,
        (_, true, false) => 40,
        (_, _, true) => 33,
        _ => 34,
    }
}
fn text_rows(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in s.lines() {
        let mut piece = String::new();
        let mut n = 0;
        for ch in line.chars() {
            let width = if ch == '\t' {
                4
            } else if ch.is_ascii() {
                1
            } else {
                2
            };
            if n + width > 64 {
                out.push(std::mem::take(&mut piece));
                n = 0;
            }
            if ch == '\t' {
                piece.extend([' '; 4])
            } else {
                piece.push(ch)
            }
            n += width;
        }
        out.push(piece);
    }
    out
}
pub(crate) unsafe fn viewer(p: &Path) -> Result<()> {
    let _runtime = Runtime::start()?;
    #[cfg(test)]
    eprintln!("Opening preview");
    let is_pdf = ext(p) == "pdf";
    let _worker = crate::health::enter(if is_pdf { "Smooth PDF" } else { "Smooth Peek" });
    let doc = if is_pdf { Some(PdfDocument::LoadFromFileAsync(&file(p)?)?.join()?) } else { None };
    let mut text = Vec::new();
    let mut pixels = if let Some(d) = &doc {
        Some(page(d, 0)?)
    } else if matches!(ext(p).as_str(), "mp4" | "mkv" | "avi" | "mov" | "wmv") {
        let c = crate::video::edit::composition()?;
        c.Clips()?.Append(&crate::video::edit::open(p)?)?;
        Some(crate::video::edit::preview(&c, 0)?)
    } else if let Ok(pic) = image::load(&p.to_string_lossy(), 3000) {
        Some(pic)
    } else {
        let s = read_text(p)?;
        text = text_rows(&s);
        None
    };
    let count = if let Some(d) = &doc { d.PageCount()? } else { text.len().div_ceil(22).max(1) as u32 };
    let mut index = 0u32;
    let title = if is_pdf { "Smooth PDF" } else { "Smooth Peek" };
    let win = Window(CreateWindowExW(
        WS_EX_APPWINDOW,
        crate::suite::window_class(),
        &HSTRING::from(title),
        WS_OVERLAPPEDWINDOW,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        950.min(GetSystemMetrics(SM_CXSCREEN) - 30),
        850.min(GetSystemMetrics(SM_CYSCREEN) - 100),
        None,
        None,
        None,
        None,
    )?);
    #[cfg(test)]
    eprintln!("Preview ready");
    let h = win.0;
    let _ = InvalidateRect(Some(h), None, false);
    let _ = ShowWindow(h, SW_SHOW);
    let _ = SetForegroundWindow(h);
    let mut msg = MSG::default();
    let mut zoom = 1f32;
    let mut offset = 0i32;
    let mut drag: Option<(i32, i32)> = None;
    let mut previous_page: Option<(u32, Pixels)> = None;
    let mut wheel = 0i32;
    let mut horizontal = 0i32;
    while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
        if msg.hwnd == h {
            let key = msg.wParam.0;
            let mut r = RECT::default();
            GetClientRect(h, &mut r)?;
            let (w, ht) = (r.right, r.bottom);
            let mx = msg.lParam.0 as i16 as i32;
            let my = (msg.lParam.0 >> 16) as i16 as i32;
            match msg.message {
                WM_LBUTTONDOWN if (48..ht - 52).contains(&my) && zoom > 1. => {
                    crate::win::capture(Some(h.0 as isize));
                    drag = Some((mx, my));
                    continue;
                }
                WM_MOUSEMOVE if drag.is_some() && crate::win::owns_capture(h.0 as isize) => {
                    if let Some((x, y)) = drag.replace((mx, my)) {
                        horizontal += x - mx;
                        offset = (offset + y - my).max(0);
                        let _ = InvalidateRect(Some(h), None, false);
                    }
                    continue;
                }
                WM_LBUTTONUP if drag.take().is_some() => {
                    if crate::win::owns_capture(h.0 as isize) {
                        crate::win::capture(None);
                    }
                    continue;
                }
                m if m == WM_APP + 1 => break,
                WM_KEYDOWN if matches!(key, 27 | 32) => break,
                WM_KEYDOWN | WM_MOUSEWHEEL | WM_LBUTTONDOWN => {
                    let prev = index;
                    let k = if msg.message == WM_MOUSEWHEEL {
                        wheel += (key >> 16) as i16 as i32;
                        if wheel.abs() < 120 {
                            continue;
                        }
                        let action = wheel_action(wheel.signum() as i16, key & 8 != 0, zoom);
                        wheel %= 120;
                        action
                    } else if msg.message == WM_LBUTTONDOWN {
                        if ((msg.lParam.0 >> 16) as i16 as i32) < ht - 52 {
                            continue;
                        }
                        let Some((_, _, action, _)) = CONTROLS.iter().find(|&&(left, right, _, _)| (left..right).contains(&mx)) else { continue };
                        *action
                    } else {
                        key
                    };
                    if pixels.is_none() && matches!(k, 187 | 107 | 189 | 109 | 48) {
                        continue;
                    }
                    match k {
                        36 => index = 0,
                        35 => index = count.saturating_sub(1),
                        37 if zoom > 1. => horizontal -= 70,
                        39 if zoom > 1. => horizontal += 70,
                        37 | 33 => index = index.saturating_sub(1),
                        39 | 34 => index = (index + 1).min(count.saturating_sub(1)),
                        187 | 107 => zoom = (zoom + 0.25).min(4.),
                        189 | 109 => zoom = (zoom - 0.25).max(1.),
                        48 => {
                            zoom = 1.;
                            horizontal = 0;
                            offset = 0
                        }
                        38 => offset = (offset - 80).max(0),
                        40 => offset = (offset + 80).min(((ht - 100) as f32 * (zoom - 1.)) as i32),
                        _ => continue,
                    }
                    if prev != index {
                        offset = 0;
                        if let Some(d) = &doc {
                            horizontal = 0;
                            let next = match previous_page.take() {
                                Some((n, p)) if n == index => p,
                                _ => page(d, index)?,
                            };
                            previous_page = pixels.replace(next).map(|p| (prev, p));
                        }
                    }
                    let _ = InvalidateRect(Some(h), None, false);
                    continue;
                }
                WM_PAINT => {
                    let mut ps = PAINTSTRUCT::default();
                    let screen = BeginPaint(h, &mut ps);
                    if w <= 0 || ht <= 0 {
                        let _ = EndPaint(h, &ps);
                        continue;
                    }
                    let dc = CreateCompatibleDC(Some(screen));
                    let buffer = CreateCompatibleBitmap(screen, w, ht);
                    if dc.is_invalid() || buffer.is_invalid() {
                        if !dc.is_invalid() {
                            let _ = DeleteDC(dc);
                        }
                        if !buffer.is_invalid() {
                            let _ = DeleteObject(buffer.into());
                        }
                        let _ = EndPaint(h, &ps);
                        continue;
                    }
                    let old_surface = SelectObject(dc, buffer.into());
                    let brush = CreateSolidBrush(COLORREF(0x191919));
                    FillRect(dc, &r, brush);
                    let _ = DeleteObject(brush.into());
                    SetBkMode(dc, TRANSPARENT);
                    SetTextColor(dc, COLORREF(0xf4f4f4));
                    let dpi = windows::Win32::UI::HiDpi::GetDpiForWindow(h).max(96);
                    let font = CreateFontW(
                        -((17 * dpi / 96).min(22) as i32).min(if pixels.is_none() { ((ht - 106) / 22).clamp(12, 18) } else { 22 }),
                        0,
                        0,
                        0,
                        500,
                        0,
                        0,
                        0,
                        DEFAULT_CHARSET,
                        OUT_DEFAULT_PRECIS,
                        CLIP_DEFAULT_PRECIS,
                        CLEARTYPE_QUALITY,
                        0,
                        w!("Segoe UI"),
                    );
                    let old = SelectObject(dc, font.into());
                    crate::suite::fill(dc, 0, 0, w, 48, 0x242424);
                    crate::suite::fill(dc, 0, ht - 52, w, 52, 0x242424);
                    let draw = |s: &str, x, y, right, bottom| {
                        // Passing a dangling pointer for an empty UTF-16 slice can fault inside DrawTextW.
                        if s.is_empty() {
                            return;
                        }
                        let mut u = s.encode_utf16().collect::<Vec<_>>();
                        DrawTextW(dc, &mut u, &mut RECT { left: x, top: y, right, bottom }, DT_LEFT | DT_NOPREFIX | DT_END_ELLIPSIS | DT_SINGLELINE | DT_VCENTER);
                    };
                    draw(&format!("{}    /    {}", title, p.file_name().unwrap_or_default().to_string_lossy()), 24, 0, w - 30, 48);
                    if let Some(pic) = &pixels {
                        let scale = ((w - 40) as f32 / pic.w as f32).min((ht - 105) as f32 / pic.h as f32) * zoom;
                        let (x, y) = ((pic.w as f32 * scale) as i32, (pic.h as f32 * scale) as i32);
                        let info = BITMAPINFO {
                            bmiHeader: BITMAPINFOHEADER {
                                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                                biWidth: pic.w as i32,
                                biHeight: -(pic.h as i32),
                                biPlanes: 1,
                                biBitCount: 32,
                                ..Default::default()
                            },
                            ..Default::default()
                        };
                        let saved = SaveDC(dc);
                        IntersectClipRect(dc, 0, 48, w, ht - 52);
                        SetStretchBltMode(dc, HALFTONE);
                        let limit = ((x - w) / 2).max(0);
                        horizontal = horizontal.clamp(-limit, limit);
                        offset = offset.min((y - ht + 100).max(0));
                        StretchDIBits(
                            dc,
                            (w - x) / 2 - horizontal,
                            ((ht - y) / 2).max(48) - offset,
                            x,
                            y,
                            0,
                            0,
                            pic.w as i32,
                            pic.h as i32,
                            Some(pic.bgra.as_ptr().cast()),
                            &info,
                            DIB_RGB_COLORS,
                            SRCCOPY,
                        );
                        let _ = RestoreDC(dc, saved);
                    } else {
                        let dy = (ht - 106) / 22;
                        for (j, line) in text.iter().skip(index as usize * 22).take(22).enumerate() {
                            let top = 48 + j as i32 * dy;
                            draw(line, 24, top, w - 24, top + dy);
                        }
                    }
                    for (left, right, action, label) in CONTROLS {
                        if pixels.is_none() && action > 34 {
                            continue;
                        }
                        let enabled = match action {
                            33 => index > 0,
                            34 => index + 1 < count,
                            187 => zoom < 4.,
                            _ => zoom > 1.,
                        };
                        let brush = CreateSolidBrush(COLORREF(if enabled { 0x404040 } else { 0x303030 }));
                        let oldbrush = SelectObject(dc, brush.into());
                        let oldpen = SelectObject(dc, GetStockObject(NULL_PEN));
                        let _ = RoundRect(dc, left, ht - 43, right, ht - 9, 14, 14);
                        SelectObject(dc, oldpen);
                        SelectObject(dc, oldbrush);
                        let _ = DeleteObject(brush.into());
                        SetTextColor(dc, COLORREF(if enabled { 0xffffff } else { 0x999999 }));
                        let mut u = label.encode_utf16().collect::<Vec<_>>();
                        DrawTextW(dc, &mut u, &mut RECT { left, top: ht - 43, right, bottom: ht - 9 }, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                    }
                    SetTextColor(dc, COLORREF(0xd2d2d2));
                    let status = if pixels.is_some() {
                        format!("{} / {}     ·     {}%     ·     Esc to close", index + 1, count, (100. * zoom) as i32)
                    } else {
                        format!("Page {} of {}     ·     Esc to close", index + 1, count)
                    };
                    draw(&status, w - 325, ht - 52, w - 12, ht);
                    SelectObject(dc, old);
                    let _ = DeleteObject(font.into());
                    let _ = BitBlt(screen, 0, 0, w, ht, Some(dc), 0, 0, SRCCOPY);
                    SelectObject(dc, old_surface);
                    let _ = DeleteObject(buffer.into());
                    let _ = DeleteDC(dc);
                    let _ = EndPaint(h, &ps);
                    #[cfg(test)]
                    eprintln!("Painted preview");
                    continue;
                }
                _ => {}
            }
        }
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Requires installed Windows video codecs"]
    fn mp4_conversion() -> Result<()> {
        let _lock = crate::WINDOWS_GRAPHICS_TEST.lock().unwrap();
        let _runtime = Runtime::start()?;
        use windows::Media::{Editing::*, MediaProperties::*, Transcoding::*};
        let p = std::env::temp_dir().join(format!("SmoothMediaCheck-{}.mp4", std::process::id()));
        std::fs::File::create_new(&p).unwrap();
        {
            let comp = MediaComposition::new()?;
            comp.Clips()?.Append(&MediaClip::CreateFromColor(windows::UI::Color { A: 255, R: 24, G: 24, B: 24 }, windows::Foundation::TimeSpan { Duration: 5000000 })?)?;
            let profile = MediaEncodingProfile::CreateMp4(VideoEncodingQuality::Vga)?;
            let result = comp.RenderToFileWithProfileAsync(&file(&p)?, MediaTrimmingPreference::Precise, &profile)?.join()?;
            assert_eq!(result, TranscodeFailureReason::None);
        }
        let out = convert(&p, 4)?;
        assert!(out.metadata().unwrap().len() > 100);
        std::fs::remove_file(out).unwrap();
        std::fs::remove_file(p).unwrap();
        Ok(())
    }
    #[test]
    fn navigation_and_wrapping() {
        assert_eq!(wheel_action(-120, false, 2.), 40);
        assert_eq!(wheel_action(120, true, 1.), 187);
        assert_eq!(wheel_action(-120, false, 1.), 34);
        let long = "測試abc".repeat(100);
        assert_eq!(text_rows(&long).concat(), long);
        assert_eq!(text_rows("a\n\nb"), ["a", "", "b"]);
    }
    #[test]
    fn converter_roundtrip() -> Result<()> {
        let _lock = crate::WINDOWS_GRAPHICS_TEST.lock().unwrap();

        let _runtime = Runtime::start()?;
        let dir = std::env::temp_dir().join(format!("smooth-tool-check-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();
        let p = dir.join("source.txt");
        std::fs::write(&p, [255, 254, 65, 0, 66, 0]).unwrap();
        let out = convert(&p, 6)?;
        assert_eq!(read_text(&out)?, "AB");
        assert!(convert(&p, 6).is_err());
        assert_eq!(read_text(&p)?, "AB");
        let pic = dir.join("pixel.png");
        image::save_png(&pic, &Pixels { w: 2, h: 2, bgra: vec![255; 16] })?;
        let png = convert(&pic, 3)?;
        assert_eq!(image::load(&png.to_string_lossy(), 20)?.w, 2);
        let pdf = dir.join("page.pdf");
        let mut contents = String::from("%PDF-1.4\n");
        let mut table = String::from("xref\n0 4\n0000000000 65535 f \n");
        for (idx, object) in
            ["<< /Type /Catalog /Pages 2 0 R >>", "<< /Type /Pages /Kids [3 0 R] /Count 1 >>", "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] /Resources << >> >>"].iter().enumerate()
        {
            table.push_str(&format!("{:010} 00000 n \n", contents.len()));
            contents.push_str(&format!("{} 0 obj\n{}\nendobj\n", idx + 1, object));
        }
        std::fs::write(&pdf, format!("{contents}{table}trailer\n<< /Root 1 0 R /Size 4 >>\nstartxref\n{}\n%%EOF\n", contents.len())).unwrap();
        let first = convert(&pdf, 3)?;
        assert!(image::load(&first.to_string_lossy(), 64)?.h > 0);
        let wav = dir.join("sample.wav");
        let mut data = b"RIFF".to_vec();
        data.extend(88236u32.to_le_bytes());
        data.extend(b"WAVEfmt ");
        for n in [16u32, 65537, 44100, 88200, 1048578] {
            data.extend(n.to_le_bytes())
        }
        data.extend(b"data");
        data.extend(88200u32.to_le_bytes());
        data.resize(88244, 0);
        std::fs::write(&wav, data).unwrap();
        let audio = convert(&wav, 5)?;
        assert!(audio.metadata().unwrap().len() > 100);
        for f in [p, out, pic, png, pdf, first, wav, audio] {
            std::fs::remove_file(f).unwrap();
        }
        std::fs::remove_dir(dir).unwrap();
        Ok(())
    }
}
