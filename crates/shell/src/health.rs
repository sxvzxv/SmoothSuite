use std::{
    collections::BTreeMap,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Instant,
};
use windows::Win32::{Foundation::*, System::Threading::*};
struct Sample {
    name: &'static str,
    last: Instant,
    cpu: u64,
    percent: f64,
}
static WORK: Mutex<BTreeMap<u32, Sample>> = Mutex::new(BTreeMap::new());
pub static RECOVERIES: AtomicUsize = AtomicUsize::new(0);
pub struct Guard(u32);
impl Drop for Guard {
    fn drop(&mut self) {
        WORK.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.0);
    }
}
fn ticks(id: u32) -> Option<u64> {
    unsafe {
        let h = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, false, id).ok()?;
        let mut times = [FILETIME::default(); 4];
        let [a, b, c, d] = &mut times;
        let ok = GetThreadTimes(h, a, b, c, d);
        let _ = CloseHandle(h);
        ok.ok()?;
        Some(times[2..].iter().map(|t| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64).sum())
    }
}
pub fn enter(name: &'static str) -> Guard {
    let id = unsafe { GetCurrentThreadId() };
    let sample = Sample { name, last: Instant::now(), cpu: ticks(id).unwrap_or_default(), percent: 0. };
    WORK.lock().unwrap_or_else(|e| e.into_inner()).insert(id, sample);
    Guard(id)
}
static MEMORY: Mutex<std::collections::VecDeque<(Instant, usize)>> = Mutex::new(std::collections::VecDeque::new());
pub fn sample(bytes: usize) {
    if bytes == 0 {
        return;
    }
    let mut m = MEMORY.lock().unwrap();
    if m.back().is_some_and(|(t, _)| t.elapsed().as_secs() < 15) {
        return;
    }
    m.push_back((Instant::now(), bytes));
    while m.len() > 241 || m.front().is_some_and(|(t, _)| t.elapsed().as_secs() > 3600) {
        m.pop_front();
    }
}
pub fn trend() -> String {
    let m = MEMORY.lock().unwrap();
    if m.len() < 2 {
        return "Working set history starts after two samples, 15 seconds apart.".into();
    }
    let (start, base) = m[0];
    let current = m.back().unwrap().1;
    let peak = m.iter().map(|(_, v)| *v).max().unwrap();
    format!("Last {}s   ·   peak {:.1} MB   ·   change {:+.1} MB", start.elapsed().as_secs(), peak as f64 / 1048576., (current as f64 - base as f64) / 1048576.)
}
pub fn report() -> Vec<String> {
    let mut out = BTreeMap::new();
    for (id, s) in WORK.lock().unwrap_or_else(|e| e.into_inner()).iter_mut() {
        let elapsed = s.last.elapsed().as_secs_f64();
        if elapsed >= 0.95 {
            if let Some(cpu) = ticks(*id) {
                s.percent = (cpu.saturating_sub(s.cpu) as f64 / 100000. / elapsed).min(100.);
                s.cpu = cpu;
                s.last = Instant::now();
            }
        }
        *out.entry(s.name).or_insert(0.) += s.percent;
    }
    out.into_iter().map(|(name, p)| format!("{name}    ·    {p:.2}% of one CPU core")).collect()
}
pub fn recover(name: &'static str, mut f: impl FnMut()) {
    let _g = enter(name);
    for n in 0..3 {
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(&mut f)).is_ok() {
            return;
        }
        if n < 2 {
            RECOVERIES.fetch_add(1, Ordering::Relaxed);
            std::thread::sleep(std::time::Duration::from_secs(1 << n));
        }
    }
}
