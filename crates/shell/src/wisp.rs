//! System Monitor adapted from SumirSeth/wisp-plugins (bd0cb68), MIT.
//! See WISP-LICENSE.txt. Use the existing SmoothSuite counters, no plugin process.
use smooth_core::config::Bar;
use std::time::{Duration, Instant};
const HISTORY: usize = 48;
#[derive(Clone, Debug)]
pub struct Monitor {
    cpu: [u8; HISTORY],
    memory: [u8; HISTORY],
    len: usize,
    next: usize,
    last: Option<Instant>,
    settings: (u8, u8),
    high: Option<Instant>,
    fired: bool,
}
impl Default for Monitor {
    fn default() -> Self {
        Self { cpu: [0; HISTORY], memory: [0; HISTORY], len: 0, next: 0, last: None, settings: (0, 0), high: None, fired: false }
    }
}
impl Monitor {
    pub fn sample(&mut self, bar: &Bar, now: Instant, cpu: f32, memory: f32) -> bool {
        if !bar.wisp || bar.wisp_monitor == 0 {
            if self.last.is_some() {
                *self = Self::default()
            }
            return false;
        }
        let settings = (bar.wisp_interval, bar.wisp_alert);
        let interval = Duration::from_secs(u64::from(bar.wisp_interval));
        if settings != self.settings || self.last.is_some_and(|t| now.duration_since(t) > interval + Duration::from_millis(1800)) {
            *self = Self { settings, ..Default::default() };
        }
        if self.last.is_some_and(|t| now.duration_since(t) + Duration::from_millis(70) < interval) {
            return false;
        }
        self.last = Some(now);
        let pc = |v: f32| (100. * v.clamp(0., 1.)).round() as u8;
        self.cpu[self.next] = pc(cpu);
        self.memory[self.next] = pc(memory);
        self.next = (self.next + 1) % HISTORY;
        self.len = (self.len + 1).min(HISTORY);
        if bar.wisp_alert == 0 || pc(cpu) < bar.wisp_alert {
            self.high = None;
            self.fired = false;
        } else if !self.fired && now.duration_since(*self.high.get_or_insert(now)) >= Duration::from_secs(30) {
            self.fired = true;
            return true;
        }
        false
    }
    pub fn value(&self, mem: bool) -> u8 {
        let i = (self.next + HISTORY - 1) % HISTORY;
        if mem {
            self.memory[i]
        } else {
            self.cpu[i]
        }
    }
    pub fn graph(&self, mem: bool) -> [f32; HISTORY] {
        let values = if mem { &self.memory } else { &self.cpu };
        let peak = if mem { 100 } else { values.iter().copied().max().unwrap_or(0).max(20) };
        std::array::from_fn(|i| values[(self.next + i) % HISTORY] as f32 / peak as f32)
    }
}
#[test]
fn monitor_scale_and_alert() {
    let mut m = Monitor::default();
    let b = Bar { wisp: true, wisp_interval: 2, wisp_alert: 80, ..Default::default() };
    let t = Instant::now();
    for i in 0..54 {
        assert_eq!(m.sample(&b, t + Duration::from_secs(2 * i), 0.9, 0.5), i == 15);
    }
    assert_eq!(m.graph(true), [0.5; 48]);
    assert_eq!(m.graph(false), [1.; 48]);
    assert!(!m.sample(&b, t + Duration::from_secs(108), 0.1, 0.25));
    assert_eq!(m.graph(true)[47], 0.25);
    assert!(!m.sample(&b, t + Duration::from_secs(150), 0.1, 0.25));
    assert_eq!(m.graph(false)[47], 0.5);
}
