use super::*;
use std::collections::VecDeque;
static GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static ENABLED: AtomicBool = AtomicBool::new(false);
static CUT: AtomicBool = AtomicBool::new(false);
static SAVE: AtomicBool = AtomicBool::new(false);
static EXPORTING: AtomicBool = AtomicBool::new(false);
static THREAD: Mutex<Option<thread::JoinHandle<()>>> = Mutex::new(None);
struct Part(PathBuf);
impl Drop for Part {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
pub fn save() {
    if ENABLED.load(SeqCst) && !EXPORTING.load(SeqCst) {
        SAVE.store(true, SeqCst);
        CUT.store(true, SeqCst);
        crate::suite::notice("Saving replay…".into());
    }
}
pub fn enabled() -> bool {
    ENABLED.load(SeqCst)
}
pub fn shutdown() {
    GENERATION.fetch_add(1, SeqCst);
    ENABLED.store(false, SeqCst);
    CUT.store(true, SeqCst);
    if let Some(t) = THREAD.lock().unwrap().take() {
        let _ = t.join();
    }
}
pub fn configure(on: bool, link: Link) {
    if !on {
        GENERATION.fetch_add(1, SeqCst);
        ENABLED.store(false, SeqCst);
        CUT.store(true, SeqCst);
        return;
    }
    if ENABLED.swap(true, SeqCst) {
        return;
    }
    let generation = GENERATION.fetch_add(1, SeqCst) + 1;
    let mut slot = THREAD.lock().unwrap();
    let last = slot.take();
    SAVE.store(false, SeqCst);
    let built = thread::Builder::new().name("Smooth Rewind".into()).spawn(move || {
        if let Some(job) = last {
            let _ = job.join();
        }
        if let Err(e) = run(&link, generation) {
            if GENERATION.load(SeqCst) != generation {
                return;
            }
            ENABLED.store(false, SeqCst);
            link.send(Msg::VideoDone(Err(format!("Rewind: {e}"))));
        }
    });
    if let Ok(h) = built {
        *slot = Some(h);
    } else {
        ENABLED.store(false, SeqCst);
    }
}
fn run(link: &Link, generation: u64) -> Result<()> {
    let current = || enabled() && GENERATION.load(SeqCst) == generation;
    let dir = smooth_platform::util::data_dir().join("Rewind");
    std::fs::create_dir_all(&dir).map_err(|_| fail("Cannot create replay cache"))?;
    let mut recent: VecDeque<(Arc<Part>, Duration)> = VecDeque::new();
    let mut serial = 0u64;
    while current() {
        let mut cfg = crate::suite::options();
        if !cfg.rewind {
            break;
        }
        cfg.clip_seconds = cfg.rewind_seconds.clamp(20, 60);
        let name = format!("part-{}-{}-{}-{}.mp4", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos(), generation, serial);
        serial += 1;
        let part = Arc::new(Part(dir.join(&name)));
        CUT.store(false, SeqCst);
        if !current() {
            break;
        }
        let start = Instant::now();
        if SAVE.load(SeqCst) {
            CUT.store(true, SeqCst);
        }
        let result = segment(&cfg, CaptureMode::Rewind, &dir, &name, &CUT);
        if !current() {
            break;
        }
        let elapsed = start.elapsed();
        if result.is_ok() {
            recent.push_back((part, elapsed.saturating_sub(Duration::from_millis(700))));
        } else if !SAVE.load(SeqCst) {
            result?;
        }
        let duration = crate::suite::options().rewind_seconds;
        let mut total: Duration = recent.iter().map(|x| x.1).sum();
        while recent.len() > 1 && (total.saturating_sub(recent[0].1).as_secs() >= duration as u64 || recent.len() > 32) {
            total = total.saturating_sub(recent.pop_front().unwrap().1);
        }
        if SAVE.swap(false, SeqCst) && !EXPORTING.swap(true, SeqCst) {
            let parts: Vec<_> = recent.iter().map(|p| p.0.clone()).collect();
            let tx = link.clone();
            smooth_platform::util::thread("Save replay", move || {
                let result = edit::tail(&parts.iter().map(|p| p.0.as_path()).collect::<Vec<_>>(), i64::from(duration) * edit::SEC, cfg.video_mbps);
                EXPORTING.store(false, SeqCst);
                tx.send(Msg::VideoDone(result.map_err(|e| format!("Rewind: {e}"))));
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore]
    fn replay_live() {
        let (link, rx) = Link::new(0);
        let cfg = Suite { rewind: true, rewind_seconds: 5, ..Suite::default() };
        crate::suite::configure(&cfg);
        configure(true, link);
        thread::sleep(Duration::from_secs(7));
        save();
        let done = rx.recv_timeout(Duration::from_secs(25));
        shutdown();
        let Ok(Msg::VideoDone(result)) = done else { panic!("missing replay") };
        let file = result.unwrap();
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED).unwrap();
        }
        let duration = edit::open(Path::new(&file)).unwrap().OriginalDuration().unwrap().Duration;
        eprintln!("Live replay {duration} ticks");
        std::fs::remove_file(file).unwrap();
        assert!((duration - 5 * edit::SEC).abs() < edit::SEC / 5);
    }
}
