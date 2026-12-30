//! `BOSCO_LOAD=1`: says where the time and the memory of loading go. One line
//! for every phase that ends: seconds since the start, how long it took,
//! processor seconds of the whole program so far, memory now and its peak
//! since the line before. Phases of several threads overlap.
use std::sync::OnceLock;
use std::time::Instant;

static BEGAN: OnceLock<Option<Instant>> = OnceLock::new();

fn began() -> Option<Instant> {
    *BEGAN.get_or_init(|| (cfg!(target_os = "linux") && crate::hook::var_os("BOSCO_LOAD").is_some()).then(Instant::now))
}

pub fn on() -> bool {
    began().is_some()
}

/// Ends when it is dropped.
pub struct Phase(&'static str, Option<Instant>);

pub fn phase(name: &'static str) -> Phase {
    Phase(name, began().map(|_| Instant::now()))
}

pub fn mark(name: &'static str) {
    drop(phase(name));
}

impl Drop for Phase {
    fn drop(&mut self) {
        let (Some(b), Some(t)) = (began(), self.1) else { return };
        let read = |f: &str| std::fs::read_to_string(f).unwrap_or_default();
        let status = read("/proc/self/status");
        let mb = |k: &str| status.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)?.parse::<f32>().ok()).unwrap_or(0.0) / 1024.0;
        // (hundredths of a second, fields 14 and 15; the name before them has no blanks)
        let cpu: f32 = read("/proc/self/stat").split(' ').skip(13).take(2).filter_map(|v| v.parse::<f32>().ok()).sum::<f32>() / 100.0;
        eprintln!("load {:7.2} {:6.2} s  cpu {cpu:6.2}  {:5.0} MB peak {:5.0}  own {:5.0}  {}", b.elapsed().as_secs_f32(), t.elapsed().as_secs_f32(), mb("VmRSS:"), mb("VmHWM:"), mb("RssAnon:"), self.0);
        // the peak begins anew
        let _ = std::fs::write("/proc/self/clear_refs", "5");
    }
}
