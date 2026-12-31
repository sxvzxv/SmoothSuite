//! WASAPI loopback on the default playback device. No microphone input.
use super::{fail, frame_time};
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Media::Core::MediaStreamSample,
    Storage::Streams::DataWriter,
    Win32::{
        Media::Audio::*,
        System::{
            Com::*,
            WinRT::{RoInitialize, RO_INIT_MULTITHREADED},
        },
    },
};
const RATE: u32 = 48000;
const BLOCK: usize = 480;
#[derive(Default)]
struct Queue {
    bytes: VecDeque<u8>,
    failure: Option<Error>,
}
pub struct Loopback {
    running: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
    queue: Arc<Mutex<Queue>>,
    position: u64,
}
impl Drop for Loopback {
    fn drop(&mut self) {
        self.running.store(false, SeqCst);
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}
impl Loopback {
    pub fn new() -> Result<Self> {
        let running = Arc::new(AtomicBool::new(true));
        let queue = Arc::new(Mutex::new(Queue::default()));
        let (r, q) = (running.clone(), queue.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = thread::Builder::new()
            .name("Video audio".into())
            .spawn(move || {
                let result = read(&r, &q, &tx);
                if let Err(e) = result {
                    let _ = tx.send(Err(e.clone()));
                    q.lock().unwrap().failure = Some(e);
                }
            })
            .map_err(|_| fail("Cannot start audio capture"))?;
        let obj = Self { running, worker: Some(worker), queue, position: 0 };
        rx.recv().map_err(|_| fail("Cannot initialize system audio"))??;
        Ok(obj)
    }
    pub fn discard(&mut self) {
        self.queue.lock().unwrap().bytes.clear();
    }
    pub fn sample(&mut self, start: Instant, limit: u64) -> Result<Option<MediaStreamSample>> {
        if self.position >= limit {
            return Ok(None);
        }
        let at = frame_time(self.position, RATE);
        let next = frame_time(self.position + BLOCK as u64, RATE);
        let due = start + Duration::from_nanos(next.Duration as u64 * 100);
        thread::sleep(due.saturating_duration_since(Instant::now()));
        let mut bytes = [0u8; BLOCK * 4];
        {
            let mut q = self.queue.lock().unwrap();
            if let Some(e) = q.failure.take() {
                return Err(e);
            }
            // Drop pre-roll and bound latency when the encoder stalls. Silent endpoints
            // provide no packets, so emit zeros to preserve a continuous audio timeline.
            let behind = start.elapsed().saturating_sub(Duration::from_nanos(at.Duration as u64 * 100));
            let max = ((behind.as_secs_f64() * RATE as f64) as usize + BLOCK * 3) * 4;
            if q.bytes.len() > max {
                let n = q.bytes.len() - max;
                q.bytes.drain(..n);
            }
            let count = q.bytes.len().min(BLOCK * 4);
            for (dst, b) in bytes.iter_mut().zip(q.bytes.drain(..count)) {
                *dst = b;
            }
        }
        self.position += BLOCK as u64;
        let writer = DataWriter::new()?;
        writer.WriteBytes(&bytes)?;
        let s = MediaStreamSample::CreateFromBuffer(&writer.DetachBuffer()?, at)?;
        s.SetDuration(windows::Foundation::TimeSpan { Duration: next.Duration - at.Duration })?;
        Ok(Some(s))
    }
}
fn read(active: &AtomicBool, q: &Mutex<Queue>, tx: &std::sync::mpsc::Sender<Result<()>>) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        let format = WAVEFORMATEX { wFormatTag: 1, nChannels: 2, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 2_000_000, 0, &format, None)?;
        let cap: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        let _ = tx.send(Ok(()));
        while active.load(SeqCst) {
            thread::sleep(Duration::from_millis(5));
            while cap.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                cap.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                let n = frames as usize * 4;
                {
                    let mut q = q.lock().unwrap();
                    if data.is_null() || flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                        let size = q.bytes.len() + n;
                        q.bytes.resize(size, 0);
                    } else {
                        q.bytes.extend(std::slice::from_raw_parts(data, n));
                    }
                    if q.bytes.len() > RATE as usize * 8 {
                        let extra = q.bytes.len() - RATE as usize * 8;
                        q.bytes.drain(..extra);
                    }
                }
                cap.ReleaseBuffer(frames)?;
            }
        }
        client.Stop()
    }
}
