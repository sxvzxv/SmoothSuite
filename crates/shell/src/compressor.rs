use std::{
    fs::{self, File},
    io::{self, BufWriter, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};
use windows::{
    core::HSTRING,
    Win32::{Storage::FileSystem::MoveFileW, UI::WindowsAndMessaging::*},
};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

use smooth_platform::util;
use std::time::{Duration, Instant};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::{CLSID_ProgressDialog, IProgressDialog};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Job {
    File,
    Folder,
    Video(u32),
    Custom,
    Check,
}
impl Job {
    pub fn resolve(self, draft: &str) -> Option<Self> {
        if self != Self::Custom {
            return Some(self);
        }
        let mb = draft.trim().parse::<u32>().ok()?;
        (1..=10000).contains(&mb).then_some(Self::Video(mb))
    }
}
pub fn choose(job: Job) {
    util::thread("Compressor picker", move || {
        let kind = match job {
            Job::File => 20,
            Job::Folder => 21,
            Job::Check => 23,
            _ => 22,
        };
        let Some(src) = crate::pick::select(kind) else { return };
        util::thread("Smooth Compressor", move || {
            let _job = crate::health::enter("Compressor");
            let src = PathBuf::from(src);
            let mut ui = Progress::open(&src);
            let result = if job == Job::Check { verify(&src, None, &mut ui).map(|n| (src.clone(), n, 0)) } else { run(&src, job, &mut ui) };
            drop(ui);
            let title = windows::core::w!("Smooth Compressor");
            match result {
                Ok((out, before, _)) if job == Job::Check => {
                    let s = format!("ZIP check passed\n{} entries read successfully.\n\n{}", before, out.display());
                    unsafe {
                        let _ = MessageBoxW(None, &HSTRING::from(s), title, MB_OK | MB_ICONINFORMATION);
                    }
                }
                Ok((out, before, after)) => {
                    let summary =
                        if before > after { format!("Saved {:.1}% · {}", 100. * (before - after) as f64 / before as f64, units(before - after)) } else { "ZIP overhead exceeded the savings.".into() };
                    let text = format!(
                        "{}\n{} → {}\n{}\n\n{}\n\nShow in folder?",
                        if matches!(job, Job::Video(_)) { "MP4 saved" } else { "ZIP verified" },
                        units(before),
                        units(after),
                        summary,
                        out.display()
                    );
                    if unsafe { MessageBoxW(None, &HSTRING::from(text), title, MB_YESNO | MB_ICONINFORMATION) } == IDYES {
                        util::reveal(&out.to_string_lossy())
                    }
                }
                Err(e) if e.is::<Cancelled>() => {}
                Err(e) => {
                    let s = format!("{}\n\n{e}\n\n{}", if job == Job::Check { "Could not verify this archive." } else { "No copy was saved. Your original is unchanged." }, src.display());
                    unsafe {
                        let _ = MessageBoxW(None, &HSTRING::from(s), title, MB_OK | MB_ICONWARNING);
                    }
                }
            }
        });
    });
}
fn units(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.2} GB", n as f64 / 1e9)
    } else if n >= 1_000_000 {
        format!("{:.2} MB", n as f64 / 1e6)
    } else if n >= 1000 {
        format!("{:.1} KB", n as f64 / 1e3)
    } else {
        format!("{n} bytes")
    }
}
#[derive(Debug)]
struct Cancelled;
impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Compression cancelled")
    }
}
impl std::error::Error for Cancelled {}
#[derive(Default)]
struct Progress {
    dialog: Option<IProgressDialog>,
    last: Option<Instant>,
    cancelled: bool,
    #[cfg(test)]
    cancel_at: Option<u64>,
    done: u64,
    total: u64,
}
impl Progress {
    fn open(path: &Path) -> Self {
        let dialog = unsafe {
            let d: windows::core::Result<IProgressDialog> = CoCreateInstance(&CLSID_ProgressDialog, None, CLSCTX_INPROC_SERVER);
            d.ok().and_then(|d| {
                d.SetTitle(windows::core::w!("Smooth Compressor")).ok()?;
                d.StartProgressDialog(None, None, 0, None).ok()?;
                let _ = d.SetLine(2, &HSTRING::from(path.as_os_str()), true, None);
                Some(d)
            })
        };
        Self { dialog, ..Default::default() }
    }
    fn check(&mut self) -> Result<()> {
        if self.cancelled || self.dialog.as_ref().is_some_and(|d| unsafe { d.HasUserCancelled().as_bool() }) {
            self.cancelled = true;
            return Err(Cancelled.into());
        }
        Ok(())
    }
    fn stage(&mut self, label: &str, total: u64) -> Result<()> {
        self.done = 0;
        self.total = total;
        self.last = None;
        if let Some(d) = &self.dialog {
            unsafe {
                let _ = d.SetLine(1, &HSTRING::from(label), false, None);
            }
        }
        self.advance(0)
    }
    fn advance(&mut self, count: u64) -> Result<()> {
        self.done = self.done.saturating_add(count);
        #[cfg(test)]
        if self.cancel_at.is_some_and(|n| self.done >= n) {
            self.cancelled = true;
            return self.check();
        }
        if self.last.is_some_and(|t| t.elapsed() < Duration::from_millis(100)) {
            return Ok(());
        }
        self.last = Some(Instant::now());
        self.check()?;
        if let Some(d) = &self.dialog {
            unsafe {
                let _ = d.SetProgress64(self.done, self.total.max(1));
            }
        }
        Ok(())
    }
}
impl Drop for Progress {
    fn drop(&mut self) {
        if let Some(d) = &self.dialog {
            unsafe {
                let _ = d.StopProgressDialog();
            }
        }
    }
}

struct Pending(PathBuf);
impl Drop for Pending {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn run(src: &Path, job: Job, ui: &mut Progress) -> Result<(PathBuf, u64, u64)> {
    let name = src.file_name().ok_or("Select a file or subfolder, not a drive.")?.to_str().ok_or("Unsupported filename")?;
    let ext = if !matches!(job, Job::Video(_)) { "zip" } else { "mp4" };
    let path = src.with_file_name(format!(".smooth-{:016x}.partial.{ext}", getrandom::u64().map_err(|_| "Cannot reserve output")?));
    ui.check()?;
    let f = File::create_new(&path)?;
    let tmp = Pending(path);
    let before = if let Job::Video(mb) = job {
        drop(f);
        let size = src.metadata()?.len();
        video(src, &tmp.0, u64::from(mb) * 1_000_000, size, ui)?;
        size
    } else {
        archive(src, f, &tmp.0, ui)?
    };
    ui.check()?;
    let name = if ext == "mp4" { src.file_stem().and_then(|s| s.to_str()).unwrap_or(name) } else { name };
    let after = tmp.0.metadata()?.len();
    for i in 1..=999 {
        let suffix = if i == 1 { String::new() } else { format!(" ({i})") };
        let out = src.with_file_name(format!("{name} - Compressed{suffix}.{ext}"));
        if out.try_exists()? {
            continue;
        }
        unsafe {
            MoveFileW(&HSTRING::from(tmp.0.as_os_str()), &HSTRING::from(out.as_os_str()))?;
        }
        return Ok((out, before, after));
    }
    Err("Too many copies in this folder".into())
}

fn options(m: &fs::Metadata) -> SimpleFileOptions {
    use windows::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::*,
    };
    let raw = m.last_write_time();
    let ft = FILETIME { dwLowDateTime: raw as u32, dwHighDateTime: (raw >> 32) as u32 };
    let mut utc = SYSTEMTIME::default();
    let mut t = SYSTEMTIME::default();
    let opt = SimpleFileOptions::default();
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc).is_err() || SystemTimeToTzSpecificLocalTime(None, &utc, &mut t).is_err() {
            return opt;
        }
    }
    match zip::DateTime::from_date_and_time(t.wYear, t.wMonth as u8, t.wDay as u8, t.wHour as u8, t.wMinute as u8, t.wSecond as u8) {
        Ok(dt) => opt.last_modified_time(dt),
        Err(_) => opt,
    }
}

fn digest(mut input: impl io::Read, mut out: impl Write, buf: &mut [u8], ui: &mut Progress) -> Result<(blake3::Hash, u64)> {
    let mut hash = blake3::Hasher::new();
    let mut bytes = 0;
    loop {
        let n = input.read(buf)?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        hash.update(&buf[..n]);
        bytes += n as u64;
        ui.advance(n as u64)?;
    }
    Ok((hash.finalize(), bytes))
}
fn regular(p: &Path) -> Result<fs::Metadata> {
    let m = p.symlink_metadata().map_err(|e| format!("{} — {e}", p.display()))?;
    if m.file_attributes() & 0x400 != 0 {
        return Err(format!("Cannot safely include links or cloud placeholders.\n{}", p.display()).into());
    }
    Ok(m)
}
type Entry = (String, Option<blake3::Hash>);
fn archive(src: &Path, f: File, path: &Path, ui: &mut Progress) -> Result<u64> {
    ui.stage("Scanning files…", 1)?;
    let mut stack = vec![src.to_owned()];
    let mut files = Vec::new();
    let mut total = 0u64;
    while let Some(p) = stack.pop() {
        ui.advance(0)?;
        let m = regular(&p)?;
        if m.is_dir() {
            for entry in fs::read_dir(&p).map_err(|e| format!("{} — {e}", p.display()))? {
                stack.push(entry?.path());
                ui.advance(0)?;
            }
        } else {
            total = total.checked_add(m.len()).ok_or("Too much data")?;
        }
        files.push((p, m.is_dir(), m.len(), m.last_write_time()));
    }
    ui.stage(&format!("Compressing {} entries · {}", files.len(), units(total)), total)?;
    let mut writer = ZipWriter::new(BufWriter::with_capacity(131072, f));
    let mut entries = Vec::with_capacity(files.len());
    let mut buf = vec![0; 131072];
    for (p, dir, len, modified) in files {
        ui.advance(0)?;
        let m = regular(&p)?;
        let mut name = p.strip_prefix(src.parent().ok_or("Missing parent")?)?.to_str().ok_or("Unsupported filename")?.replace('\\', "/");
        if m.is_dir() != dir || m.last_write_time() != modified {
            return Err(format!("{name} changed during compression. Try again.").into());
        }
        let hash = if dir {
            name.push('/');
            writer.add_directory(&name, options(&m))?;
            None
        } else {
            let input = File::options().read(true).share_mode(1).open(&p).map_err(|e| format!("{name} — {e}"))?;
            let opened = input.metadata()?;
            if opened.len() != len || opened.last_write_time() != modified {
                return Err(format!("{name} changed during compression. Try again.").into());
            }
            let ext = p.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
            // Storing already packed media avoids a costly deflate pass with little benefit.
            let stored = matches!(ext.as_str(), "mp4" | "mkv" | "webm" | "mov" | "mp3" | "aac" | "flac" | "7z" | "rar" | "gz" | "xz" | "zip" | "jpg" | "jpeg" | "heic" | "webp" | "avif" | "png");
            let method = if stored { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated };
            writer.start_file(&name, options(&m).compression_method(method).large_file(len >= 4_000_000_000))?;
            let (hash, count) = digest(input, &mut writer, &mut buf, ui)?;
            if count != len {
                return Err(format!("Incomplete read of {name}").into());
            }
            Some(hash)
        };
        entries.push((name, hash));
    }
    let mut out = writer.finish()?;
    out.flush()?;
    out.get_ref().sync_all()?;
    drop(out);
    verify(path, Some(&entries), ui)?;
    Ok(total)
}

fn verify(path: &Path, expected: Option<&[Entry]>, ui: &mut Progress) -> Result<u64> {
    ui.stage("Reading ZIP index…", 1)?;
    let mut zip = ZipArchive::new(File::options().read(true).share_mode(1).open(path)?)?;
    if expected.is_some_and(|list| list.len() != zip.len()) {
        return Err("Missing archive entries".into());
    }
    let mut total = 0u64;
    for i in 0..zip.len() {
        ui.advance(0)?;
        total = total.checked_add(zip.by_index(i)?.size()).ok_or("Invalid archive size")?;
    }
    ui.stage(&format!("Verifying {} entries · {}", zip.len(), units(total)), total)?;
    let mut buf = vec![0; 131072];
    for i in 0..zip.len() {
        ui.advance(0)?;
        let item = zip.by_index(i)?;
        let name = item.name()?.into_owned();
        let dir = item.is_dir();
        let size = item.size();
        let (actual, count) = digest(item, io::sink(), &mut buf, ui)?;
        if count != size {
            return Err(format!("Incomplete entry: {name}").into());
        }
        if let Some(list) = expected {
            let (original, hash) = &list[i];
            if &name != original || dir != hash.is_none() || hash.is_some_and(|h| h != actual) {
                return Err(format!("Verification failed for {name}").into());
            }
        }
    }
    ui.check()?;
    Ok(zip.len() as u64)
}

fn video(src: &Path, dst: &Path, limit: u64, size: u64, ui: &mut Progress) -> Result<()> {
    use windows::{
        Media::{MediaProperties::*, Transcoding::MediaTranscoder},
        Storage::StorageFile,
    };
    let open = |p: &Path| StorageFile::GetFileFromPathAsync(&HSTRING::from(p.as_os_str()))?.join();
    ui.stage("Inspecting video…", 1)?;
    let input = open(src)?;
    let audio = |file: &StorageFile| -> windows::core::Result<bool> { Ok(windows::Media::Editing::MediaClip::CreateFromFileAsync(file)?.join()?.EmbeddedAudioTracks()?.Size()? > 0) };
    let has_audio = audio(&input)?;
    let info = input.Properties()?.GetVideoPropertiesAsync()?.join()?;
    let ticks = info.Duration()?.Duration;
    let (w, h) = (info.Width()?, info.Height()?);
    if ticks <= 0 || w < 2 || h < 2 {
        return Err("Cannot read video duration or dimensions".into());
    }
    let budget = limit.min(size);
    let mut rate = budget as f64 * 8e7 / ticks as f64 * 0.93;
    if rate < 200000. {
        let minimum = (ticks as f64 * 200_000. / (0.93 * 8e7)).ceil() as u64;
        if size <= minimum {
            return Err("This video is already too small for a useful reduction.".into());
        }
        return Err(format!("For this duration, try at least {} MB or trim the video first.", minimum.div_ceil(1_000_000)).into());
    }
    for attempt in 1..=3 {
        if rate < 200000. {
            break;
        }
        let bitrate = (rate - 96000.).min(12_000_000.) as u32;
        let side = match bitrate {
            0..=499999 => 360,
            500000..=1199999 => 480,
            1200000..=3499999 => 720,
            _ => 1080,
        };
        let scale = (side as f64 / w.min(h) as f64).min(1920. / w.max(h) as f64).min(1.);
        let profile = MediaEncodingProfile::CreateMp4(VideoEncodingQuality::HD720p)?;
        let v = profile.Video()?;
        v.SetWidth(((w as f64 * scale) as u32 & !1).max(2))?;
        v.SetHeight(((h as f64 * scale) as u32 & !1).max(2))?;
        v.SetBitrate(bitrate)?;
        profile.Audio()?.SetBitrate(96000)?;
        let trans = MediaTranscoder::new()?;
        trans.SetAlwaysReencode(true)?;
        ui.check()?;
        let op = trans.PrepareFileTranscodeAsync(&input, &open(dst)?, &profile)?.join()?;
        if !op.CanTranscode()? {
            return Err("Windows cannot encode this video format.".into());
        }
        ui.stage(&format!("Encoding {} × {} · under {} · pass {attempt}/3", v.Width()?, v.Height()?, units(limit)), 1000)?;
        use std::sync::{
            atomic::{AtomicU64, Ordering},
            Arc,
        };
        let percent = Arc::new(AtomicU64::new(0));
        let value = percent.clone();
        let action = op.TranscodeAsync()?;
        let handler = windows_future::AsyncActionProgressHandler::<f64>::new(move |_, p| {
            value.store((*p * 10.) as u64, Ordering::Relaxed);
            Ok(())
        });
        let _ = action.SetProgress(&handler);
        while action.Status()? == windows_future::AsyncStatus::Started {
            let value = percent.load(Ordering::Relaxed).min(1000);
            if ui.advance(value.saturating_sub(ui.done)).is_err() {
                let _ = action.Cancel();
                let _ = action.join();
                return Err(Cancelled.into());
            }
            std::thread::sleep(Duration::from_millis(110));
        }
        action.join()?;
        drop(action);
        ui.stage("Checking saved video and audio…", 1)?;
        drop(op);
        drop(trans);
        let len = dst.metadata()?.len();
        if len > 0 && len < budget {
            let output = open(dst)?;
            if has_audio && !audio(&output)? {
                return Err("Output is missing the audio track.".into());
            }
            let check = output.Properties()?.GetVideoPropertiesAsync()?.join()?;
            if check.Width()? == 0 || check.Height()? == 0 || check.Duration()?.Duration.abs_diff(ticks) > 1_000_000 + (ticks as u64 / 200) {
                return Err("Output video failed the duration or dimension check.".into());
            }
            return Ok(());
        }
        if len == 0 {
            break;
        }
        rate *= 0.85 * budget as f64 / len as f64;
        File::create(dst)?;
    }
    Err("Could not make a smaller video within this limit. Try a larger limit or a shorter clip.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_limits() {
        for s in ["", "0", "-1", "10001", "1.5", "1 GB"] {
            assert_eq!(Job::Custom.resolve(s), None)
        }
        assert_eq!(Job::Custom.resolve(" 25 "), Some(Job::Video(25)));
        assert_eq!(Job::Video(20).resolve("oops"), Some(Job::Video(20)));
    }
    #[test]
    fn cancel_and_locked_input_leave_no_output() -> Result<()> {
        let base = std::env::temp_dir().join(format!("smooth-cancel-{}", getrandom::u64().unwrap()));
        fs::create_dir(&base)?;
        let src = base.join("document.txt");
        fs::write(&src, b"original")?;
        let mut ui = Progress::default();
        ui.cancel_at = Some(1);
        let err = run(&src, Job::File, &mut ui).unwrap_err();
        assert!(err.is::<Cancelled>());
        let lock = File::options().read(true).share_mode(0).open(&src)?;
        assert!(run(&src, Job::File, &mut Progress::default()).is_err());
        drop(lock);
        assert_eq!(fs::read_dir(&base)?.count(), 1);
        assert_eq!(fs::read(&src)?, b"original");
        fs::remove_dir_all(base)?;
        Ok(())
    }
    #[test]
    fn damaged_zip_is_rejected() -> Result<()> {
        let base = std::env::temp_dir().join(format!("smooth-bad-{}", getrandom::u64().unwrap()));
        fs::create_dir(&base)?;
        let src = base.join("sample.png");
        let data = b"integrity-test-payload";
        fs::write(&src, data)?;
        let mut ui = Progress::default();
        let (zip, _, _) = run(&src, Job::File, &mut ui)?;
        assert_eq!(verify(&zip, None, &mut ui)?, 1);
        let mut bytes = fs::read(&zip)?;
        let start = bytes.windows(data.len()).position(|w| w == data).unwrap();
        bytes[start] ^= 1;
        fs::write(&zip, &bytes)?;
        assert!(verify(&zip, None, &mut ui).is_err());
        fs::write(&zip, &bytes[..16])?;
        assert!(verify(&zip, None, &mut ui).is_err());
        fs::remove_dir_all(base)?;
        Ok(())
    }
    #[test]
    fn zip_roundtrip() -> Result<()> {
        let base = std::env::temp_dir().join(format!("smooth-zip-{}", getrandom::u64().unwrap()));
        let dir = base.join("photos");
        fs::create_dir_all(dir.join("empty"))?;
        let file = dir.join("résumé.bin");
        let bytes = vec![42; 310000];
        fs::write(&file, &bytes)?;
        fs::write(dir.join("zero"), [])?;
        let (first, _, _) = run(&dir, Job::Folder, &mut Progress::default())?;
        let (second, _, _) = run(&dir, Job::Folder, &mut Progress::default())?;
        assert_ne!(first, second);
        let mut zip = ZipArchive::new(File::open(first)?)?;
        assert!(zip.by_name("photos/empty/")?.is_dir());
        let mut decoded = Vec::new();
        io::copy(&mut zip.by_name("photos/résumé.bin")?, &mut decoded)?;
        assert_eq!(decoded, bytes);
        drop(zip);
        assert!(run(&file, Job::File, &mut Progress::default())?.2 < bytes.len() as u64);
        fs::remove_dir_all(base)?;
        Ok(())
    }
    #[test]
    #[ignore = "requires a local video fixture"]
    fn video_limit() -> Result<()> {
        unsafe { windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED)? };
        let path = PathBuf::from(std::env::var("SMOOTH_TEST_VIDEO")?);
        let mb = std::env::var("SMOOTH_TEST_LIMIT").ok().and_then(|s| s.parse().ok()).unwrap_or(20);
        let mut ui = if std::env::var_os("SMOOTH_TEST_DIALOG").is_some() {
            let p = Progress::open(&path);
            assert!(p.dialog.is_some());
            p
        } else {
            Progress::default()
        };
        let (out, _, len) = run(&path, Job::Video(mb), &mut ui)?;
        println!("{} {len}", out.display());
        assert!(len < u64::from(mb) * 1_000_000);
        Ok(())
    }
}
