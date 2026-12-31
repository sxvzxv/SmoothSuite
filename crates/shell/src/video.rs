use crate::jobs::{Link, Msg};
use smooth_core::config::Suite;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Foundation::{TimeSpan, TypedEventHandler},
    Graphics::{
        Capture::*,
        DirectX::{Direct3D11::*, DirectXPixelFormat},
    },
    Media::{Core::*, MediaProperties::*, Transcoding::*},
    Storage::{CreationCollisionOption, FileAccessMode, StorageFolder},
    Win32::{
        Foundation::{E_FAIL, HMODULE, POINT},
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE,
            Direct3D11::*,
            Dxgi::{IDXGIDevice, IDXGISurface},
            Gdi::{MonitorFromPoint, MONITOR_DEFAULTTOPRIMARY},
        },
        System::{
            SystemInformation::GetLocalTime,
            WinRT::{Direct3D11::*, Graphics::Capture::IGraphicsCaptureItemInterop, RoInitialize, RO_INIT_MULTITHREADED},
        },
    },
};
pub mod edit;
pub mod player;
pub mod rewind;
mod sound;
static BUSY: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
static PAUSED: AtomicBool = AtomicBool::new(false);
static FILE: Mutex<Option<PathBuf>> = Mutex::new(None);
static SECONDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn badge() -> Option<String> {
    if !active() {
        return None;
    }
    let n = SECONDS.load(SeqCst);
    let name = if PAUSED.load(SeqCst) { "Paused" } else { "Recording" };
    Some(format!("{name}  {:02}:{:02} · Click for controls", n / 60, n % 60))
}
pub fn status() -> Option<(u64, bool, Option<u64>)> {
    if !active() {
        return None;
    }
    let size = FILE.lock().unwrap().as_ref().and_then(|p| p.metadata().ok()).map(|m| m.len());
    Some((SECONDS.load(SeqCst), PAUSED.load(SeqCst), size))
}
pub fn pause() {
    if active() && !STOP.load(SeqCst) {
        PAUSED.fetch_xor(true, SeqCst);
    }
}
pub fn stop() {
    STOP.store(true, SeqCst);
}
static WORK: Mutex<Option<thread::JoinHandle<()>>> = Mutex::new(None);
pub fn active() -> bool {
    BUSY.load(SeqCst)
}
pub fn folder() -> PathBuf {
    let dir = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Pictures").join("Videos");
    let _ = std::fs::create_dir_all(&dir);
    dir
}
pub fn shutdown() {
    rewind::shutdown();
    STOP.store(true, SeqCst);
    if let Some(job) = WORK.lock().unwrap().take() {
        let _ = job.join();
    }
}
struct Reset;
impl Drop for Reset {
    fn drop(&mut self) {
        *FILE.lock().unwrap() = None;
        PAUSED.store(false, SeqCst);
        SECONDS.store(0, SeqCst);
        BUSY.store(false, SeqCst);
    }
}
pub fn toggle(cfg: Suite, timed: bool, link: Link) {
    if BUSY.swap(true, SeqCst) {
        STOP.store(true, SeqCst);
        return;
    }
    STOP.store(false, SeqCst);
    let tx = link.clone();
    let job = thread::Builder::new().name("Video Studio".into()).spawn(move || {
        let guard = Reset;
        thread::sleep(Duration::from_millis(450));
        if STOP.load(SeqCst) {
            drop(guard);
            tx.send(Msg::VideoDone(Err("Cancelled before recording began".into())));
            return;
        }
        let t = unsafe { GetLocalTime() };
        let name = format!("{} {:04}-{:02}-{:02} {:02}.{:02}.{:02}.{:03}.mp4", if timed { "Clip" } else { "Recording" }, t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds);
        let dir = folder();
        *FILE.lock().unwrap() = Some(dir.join(&name));
        crate::suite::notice("Recording started".into());
        let result = record(&cfg, timed, &dir, &name);
        drop(guard);
        tx.send(Msg::VideoDone(match result {
            Ok(()) => Ok(dir.join(name).to_string_lossy().into_owned()),
            Err(e) => Err(format!("{e}")),
        }));
    });
    match job {
        Ok(h) => *WORK.lock().unwrap() = Some(h),
        Err(e) => {
            BUSY.store(false, SeqCst);
            link.send(Msg::VideoDone(Err(e.to_string())));
        }
    }
}
fn fail(msg: &str) -> Error {
    Error::new(E_FAIL, msg)
}
fn frame_time(i: u64, fps: u32) -> TimeSpan {
    TimeSpan { Duration: (i * 10_000_000 / fps as u64) as i64 }
}
struct Frames {
    stop: &'static AtomicBool,
    pool: Direct3D11CaptureFramePool,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    last: Option<ID3D11Texture2D>,
    begin: Option<Instant>,
    pause_time: Duration,
    index: u64,
    fps: u32,
    limit: u64,
    width: i32,
    height: i32,
    failed: Option<Error>,
}
impl Frames {
    fn sample(&mut self) -> Result<Option<MediaStreamSample>> {
        if self.stop.load(SeqCst) || self.index >= self.limit {
            return Ok(None);
        }
        if let Some(start) = self.begin {
            let target = start + Duration::from_nanos(frame_time(self.index, self.fps).Duration as u64 * 100);
            thread::sleep(target.saturating_duration_since(Instant::now()));
            if self.stop.load(SeqCst) {
                return Ok(None);
            }
            self.index = self.index.max((start.elapsed().as_nanos() * self.fps as u128 / 1_000_000_000) as u64);
            if self.index >= self.limit {
                return Ok(None);
            }
        }
        let wait = Instant::now();
        loop {
            if let Ok(mut frame) = self.pool.TryGetNextFrame() {
                for _ in 0..2 {
                    if let Ok(newer) = self.pool.TryGetNextFrame() {
                        frame.Close()?;
                        frame = newer;
                    } else {
                        break;
                    }
                }
                let sz = frame.ContentSize()?;
                if sz.Width != self.width || sz.Height != self.height {
                    return Ok(None);
                }
                let surface = frame.Surface()?;
                unsafe {
                    let src: ID3D11Texture2D = surface.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
                    let mut desc = D3D11_TEXTURE2D_DESC::default();
                    src.GetDesc(&mut desc);
                    desc.MiscFlags = 0;
                    desc.BindFlags = D3D11_BIND_SHADER_RESOURCE.0 as u32 | D3D11_BIND_RENDER_TARGET.0 as u32;
                    let mut dst = None;
                    self.device.CreateTexture2D(&desc, None, Some(&mut dst))?;
                    let dst = dst.ok_or_else(|| fail("No GPU texture"))?;
                    self.context.CopyResource(&dst, &src);
                    self.last = Some(dst);
                }
                frame.Close()?;
                break;
            }
            if self.last.is_some() {
                break;
            }
            if self.stop.load(SeqCst) {
                return Ok(None);
            }
            if wait.elapsed() > Duration::from_secs(4) {
                return Err(fail("No frames received from Windows"));
            }
            thread::sleep(Duration::from_millis(4));
        }
        self.begin.get_or_insert_with(Instant::now);
        let ts = frame_time(self.index, self.fps);
        let surface: IDirect3DSurface = unsafe { CreateDirect3D11SurfaceFromDXGISurface(&self.last.as_ref().unwrap().cast::<IDXGISurface>()?)?.cast()? };
        let sample = MediaStreamSample::CreateFromDirect3D11Surface(&surface, ts)?;
        self.index += 1;
        sample.SetDuration(TimeSpan { Duration: frame_time(self.index, self.fps).Duration - ts.Duration })?;
        Ok(Some(sample))
    }
}
fn rate(video: &VideoEncodingProperties, fps: u32) -> Result<()> {
    let r = video.FrameRate()?;
    r.SetNumerator(fps)?;
    r.SetDenominator(1)
}
fn record(cfg: &Suite, timed: bool, dir: &Path, name: &str) -> Result<()> {
    segment(cfg, CaptureMode::Manual { timed }, dir, name, &STOP)
}
#[derive(Clone, Copy)]
enum CaptureMode {
    Manual { timed: bool },
    Rewind,
}

fn capture_session(mode: CaptureMode) -> Result<(ID3D11Device, ID3D11DeviceContext, windows::Graphics::SizeInt32, Direct3D11CaptureFramePool, GraphicsCaptureSession)> {
    if !GraphicsCaptureSession::IsSupported()? {
        return Err(fail("Windows screen capture is unavailable"));
    }
    let mut d = None;
    let mut ctx = None;
    let item: GraphicsCaptureItem = unsafe {
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut ctx))?;
        factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForMonitor(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY))?
    };
    let device = d.unwrap();
    let context = ctx.unwrap();
    let gpu: IDirect3DDevice = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&device.cast::<IDXGIDevice>()?)?.cast()? };
    let size = item.Size()?;
    let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&gpu, DirectXPixelFormat::B8G8R8A8UIntNormalized, 3, size)?;
    let session = pool.CreateCaptureSession(&item)?;
    if matches!(mode, CaptureMode::Rewind) {
        // Older Windows builds can still buffer clips with the default outline.
        let _ = session.SetIsBorderRequired(false);
    }
    Ok((device, context, size, pool, session))
}

fn segment(cfg: &Suite, mode: CaptureMode, dir: &Path, name: &str, stop: &'static AtomicBool) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
    }
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { windows::Win32::System::WinRT::RoUninitialize() }
        }
    }
    let _apt = Apartment;
    if stop.load(SeqCst) {
        return Err(fail("Capture cancelled"));
    }
    let timed = !matches!(mode, CaptureMode::Manual { timed: false });
    let (device, context, size, pool, session) = capture_session(mode)?;
    let _ = session.SetIsCursorCaptureEnabled(cfg.video_cursor);
    let fps = cfg.video_fps;
    let input = VideoEncodingProperties::CreateUncompressed(&MediaEncodingSubtypes::Bgra8()?, size.Width as u32, size.Height as u32)?;
    rate(&input, fps)?;
    let video = VideoStreamDescriptor::Create(&input)?;
    let source = if cfg.video_sound {
        let audio = AudioStreamDescriptor::Create(&AudioEncodingProperties::CreatePcm(48000, 2, 16)?)?;
        MediaStreamSource::CreateFromDescriptors(&video, &audio)?
    } else {
        MediaStreamSource::CreateFromDescriptor(&video)?
    };
    let audio = Arc::new(Mutex::new(None::<sound::Loopback>));
    let track = audio.clone();
    let clock = Arc::new(std::sync::OnceLock::<Instant>::new());
    let audio_limit = if timed { 48000 * u64::from(cfg.clip_seconds) } else { u64::MAX };
    let end = Arc::new(AtomicBool::new(false));
    source.SetBufferTime(TimeSpan { Duration: 0 })?;
    let state = Arc::new(Mutex::new(Frames {
        stop,
        pool: pool.clone(),
        device,
        context,
        last: None,
        begin: None,
        pause_time: Duration::ZERO,
        index: 0,
        fps,
        limit: if timed { u64::from(fps) * u64::from(cfg.clip_seconds) } else { u64::MAX },
        width: size.Width,
        height: size.Height,
        failed: None,
    }));
    let data = state.clone();
    source.Starting(&TypedEventHandler::<MediaStreamSource, MediaStreamSourceStartingEventArgs>::new(|_, args| args.ok()?.Request()?.SetActualStartPosition(TimeSpan { Duration: 0 })))?;
    source.SampleRequested(&TypedEventHandler::<MediaStreamSource, MediaStreamSourceSampleRequestedEventArgs>::new(move |_, args| {
        let req = args.ok()?.Request()?;
        let mut f = data.lock().unwrap();
        let main = matches!(mode, CaptureMode::Manual { .. });
        if main && PAUSED.load(SeqCst) {
            let since = Instant::now();
            while PAUSED.load(SeqCst) && !stop.load(SeqCst) && !end.load(SeqCst) {
                thread::sleep(Duration::from_millis(20));
            }
            if let Some(audio) = track.lock().unwrap().as_mut() {
                audio.discard();
            }
            let delta = since.elapsed();
            if let Some(t) = f.begin.as_mut() {
                *t += delta;
            }
            if clock.get().is_some() {
                f.pause_time += delta;
            }
        }
        let start = *clock.get_or_init(Instant::now) + f.pause_time;
        let result = if stop.load(SeqCst) || end.load(SeqCst) {
            Ok(None)
        } else if req.StreamDescriptor()?.cast::<AudioStreamDescriptor>().is_ok() {
            if let Some(audio) = track.lock().unwrap().as_mut() {
                audio.sample(start, audio_limit)
            } else {
                Ok(None)
            }
        } else {
            let r = f.sample();
            if main {
                SECONDS.store(f.index / u64::from(f.fps), SeqCst);
            }
            if matches!(r, Ok(None)) {
                end.store(true, SeqCst);
            }
            r
        };
        match result {
            Ok(Some(s)) => req.SetSample(&s),
            Ok(None) => req.SetSample(None),
            Err(e) => {
                end.store(true, SeqCst);
                f.failed = Some(e);
                req.SetSample(None)
            }
        }
    }))?;
    let profile = MediaEncodingProfile::CreateMp4(VideoEncodingQuality::HD1080p)?;
    if cfg.video_sound {
        profile.SetAudio(&AudioEncodingProperties::CreateAac(48000, 2, 192000)?)?;
    } else {
        profile.SetAudio(None)?;
    }
    let out = profile.Video()?;
    out.SetWidth(cfg.video_height * 16 / 9)?;
    out.SetHeight(cfg.video_height)?;
    out.SetBitrate(cfg.video_mbps * 1_000_000)?;
    rate(&out, fps)?;
    let trans = MediaTranscoder::new()?;
    trans.SetHardwareAccelerationEnabled(true)?;
    let folder = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(dir.as_os_str()))?.join()?;
    let file = folder.CreateFileAsync(&HSTRING::from(name), CreationCollisionOption::FailIfExists)?.join()?;
    let result = (|| -> Result<()> {
        let stream = file.OpenAsync(FileAccessMode::ReadWrite)?.join()?;
        let plan = trans.PrepareMediaStreamSourceTranscodeAsync(&source, &stream, &profile)?.join()?;
        if !plan.CanTranscode()? {
            return Err(fail("Windows could not prepare the H.264 encoder"));
        }
        if cfg.video_sound {
            *audio.lock().unwrap() = Some(sound::Loopback::new()?);
        }
        session.StartCapture()?;
        let result = plan.TranscodeAsync()?.join();
        audio.lock().unwrap().take();
        let _ = session.Close();
        let _ = pool.Close();
        let _ = stream.Close();
        let mut f = state.lock().unwrap();
        if let Some(e) = f.failed.take() {
            return Err(e);
        }
        result?;
        if f.index == 0 {
            return Err(fail("Recording stopped before the first frame"));
        }
        Ok(())
    })();
    if result.is_err() && std::fs::metadata(dir.join(name)).is_ok_and(|m| m.len() == 0) {
        let _ = std::fs::remove_file(dir.join(name));
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires an interactive Windows desktop, never starts capture"]
    fn capture_border_modes() -> Result<()> {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
        let result = (|| -> Result<()> {
            for mode in [CaptureMode::Rewind, CaptureMode::Manual { timed: true }, CaptureMode::Manual { timed: false }] {
                let (_, _, _, pool, session) = capture_session(mode)?;
                let border = session.IsBorderRequired()?;
                session.Close()?;
                pool.Close()?;
                assert_eq!(border, matches!(mode, CaptureMode::Manual { .. }));
            }
            Ok(())
        })();
        unsafe { windows::Win32::System::WinRT::RoUninitialize() };
        result
    }
    #[test]
    fn frame_clock() {
        assert_eq!(frame_time(60, 60).Duration, 10_000_000);
        assert_eq!(frame_time(18000, 60).Duration, 3_000_000_000);
    }
    #[test]
    #[ignore]
    fn test_video_capture() {
        let mut cfg = Suite::default();
        cfg.clip_seconds = 2;
        let dir = std::env::temp_dir();
        let name = format!("smooth-capture-check-{}.mp4", std::process::id());
        record(&cfg, true, &dir, &name).unwrap();
        let path = dir.join(name);
        let bytes = std::fs::read(&path).unwrap();
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED).unwrap();
        }
        let c = edit::composition().unwrap();
        let clip = edit::open(&path).unwrap();
        c.Clips().unwrap().Append(&clip).unwrap();
        let thumb = edit::preview(&c, edit::SEC).unwrap();
        eprintln!("Preview {} x {}", thumb.w, thumb.h);
        {
            let player = player::Player::open(&path).unwrap();
            thread::sleep(Duration::from_millis(350));
            player.play(0, true).unwrap();
            thread::sleep(Duration::from_millis(650));
            let mut test = thumb;
            player.read(&mut test).unwrap();
            let position = player.position().unwrap();
            eprintln!("Player position {position}");
            assert!(position > 0);
            player.pause();
        }
        let muted = edit::export(&path, edit::SEC / 4, edit::SEC * 5 / 4, true, 6).unwrap();
        let replay = edit::tail(&[&path, &path], 3 * edit::SEC, 8).unwrap();
        for (file, seconds) in [(muted, 1), (replay, 3)] {
            let duration = edit::open(Path::new(&file)).unwrap().OriginalDuration().unwrap().Duration;
            eprintln!("Exported {seconds}s got {duration} ticks");
            std::fs::remove_file(&file).unwrap();
            assert!((duration - seconds * edit::SEC).abs() < edit::SEC / 5);
        }
        drop(c);
        drop(clip);
        std::fs::remove_file(path).unwrap();
        assert!(bytes.windows(4).any(|w| w == b"moov"));
        assert!(bytes.windows(4).any(|w| w == b"mp4a"));
        let avc = bytes.windows(4).rposition(|w| w == b"avc1").unwrap();
        assert_eq!(&bytes[avc + 28..avc + 32], &[7, 128, 4, 56]);
        let pos = avc + bytes[avc..].windows(4).position(|w| w == b"stsz").unwrap();
        let frames = u32::from_be_bytes(bytes[pos + 12..pos + 16].try_into().unwrap());
        eprintln!("MP4 frames {frames}, bytes {}", bytes.len());
        assert!(frames >= 100);
    }
}
