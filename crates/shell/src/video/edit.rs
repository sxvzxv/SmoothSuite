use super::*;
use windows::{
    Media::Editing::*,
    Storage::{StorageFile, Streams::DataReader},
};
pub const SEC: i64 = 10_000_000;
pub fn open(path: &Path) -> Result<MediaClip> {
    let f = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.join()?;
    MediaClip::CreateFromFileAsync(&f)?.join()
}
pub fn composition() -> Result<MediaComposition> {
    MediaComposition::new()
}
pub fn preview(c: &MediaComposition, pos: i64) -> Result<smooth_platform::image::Pixels> {
    let p = c.GetThumbnailAsync(TimeSpan { Duration: pos.max(0) }, 960, 0, VideoFramePrecision::NearestFrame)?.join()?;
    let reader = DataReader::CreateDataReader(&p.GetInputStreamAt(0)?)?;
    let n = reader.LoadAsync(p.Size()?.try_into().map_err(|_| fail("Preview too large"))?)?.join()?;
    let mut bytes = vec![0; n as usize];
    reader.ReadBytes(&mut bytes)?;
    smooth_platform::image::decode(&bytes, 960)
}
pub fn trim(c: &MediaClip, left: i64, right: i64, mute: bool) -> Result<()> {
    let duration = c.OriginalDuration()?.Duration;
    if left < 0 || right <= left || right > duration {
        return Err(fail("Invalid trim range"));
    }
    c.SetTrimTimeFromStart(TimeSpan { Duration: left })?;
    c.SetTrimTimeFromEnd(TimeSpan { Duration: duration - right })?;
    if mute {
        c.SetVolume(0.)?;
    }
    Ok(())
}
pub fn render(c: &MediaComposition, label: &str, mbps: u32) -> Result<String> {
    let t = unsafe { GetLocalTime() };
    let dir = folder();
    let name = format!("{label} {:04}-{:02}-{:02} {:02}.{:02}.{:02}.{:03}.mp4", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds);
    let profile = c.CreateDefaultEncodingProfile()?;
    let src = c.Clips()?.GetAt(0)?.GetVideoEncodingProperties()?;
    let out = profile.Video()?;
    out.SetWidth(src.Width()?)?;
    out.SetHeight(src.Height()?)?;
    out.FrameRate()?.SetNumerator(src.FrameRate()?.Numerator()?)?;
    out.FrameRate()?.SetDenominator(src.FrameRate()?.Denominator()?)?;
    out.SetBitrate((mbps * 1_000_000).min(src.Bitrate()?.max(2_000_000)))?;
    let file = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(dir.as_os_str()))?.join()?.CreateFileAsync(&HSTRING::from(&name), CreationCollisionOption::FailIfExists)?.join()?;
    let path = dir.join(name);
    let result = c.RenderToFileWithProfileAsync(&file, MediaTrimmingPreference::Precise, &profile).and_then(|r| r.join());
    if !matches!(result, Ok(TranscodeFailureReason::None)) {
        let _ = std::fs::remove_file(&path);
        return Err(fail(&format!("Video export failed: {result:?}")));
    }
    Ok(path.to_string_lossy().into_owned())
}
pub fn export(path: &Path, left: i64, right: i64, mute: bool, mbps: u32) -> Result<String> {
    let c = composition()?;
    let clip = open(path)?;
    trim(&clip, left, right, mute)?;
    c.Clips()?.Append(&clip)?;
    render(&c, "Edit", mbps)
}
pub fn tail(paths: &[&Path], mut remaining: i64, mbps: u32) -> Result<String> {
    let c = composition()?;
    for path in paths.iter().rev() {
        if remaining <= 0 {
            break;
        }
        let clip = open(path)?;
        let len = clip.OriginalDuration()?.Duration;
        if len <= 0 {
            continue;
        }
        trim(&clip, (len - remaining).max(0), len, false)?;
        c.Clips()?.InsertAt(0, &clip)?;
        remaining -= len;
    }
    if c.Clips()?.Size()? == 0 {
        return Err(fail("Rewind is still warming up"));
    }
    render(&c, "Rewind", mbps)
}
