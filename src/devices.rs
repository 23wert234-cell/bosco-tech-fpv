//! The controllers and radios of the desktop: which there are, which one
//! steers, and whose calibration counts. A thread reads all of them, each into
//! a place of its own; once a frame `Pads::frame` hands the chosen one on to
//! the statics that `sticks` reads. (The browser has src/platform.rs.)
use super::{pads, saves, PadCal, StickRest, CAL, PAD_BTNS, PAD_DEV, PAD_MAX, PAD_RADIO, PAD_RANGE, PAD_RAW, PAD_REST};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// So long after the plug everything a device says is how it lies there: the
/// system tells its axes one by one, and has zeros or ends for them before.
const SETTLES: Duration = Duration::from_millis(300);

/// Which devices the calibration was offered for, so that SKIP is an answer.
const ASKED: &str = "controllers_asked.json";

pub struct Device {
    /// of the plug: one that comes back is another one
    serial: u64,
    /// jsN
    pub node: usize,
    pub name: String,
    /// name and USB ids, the same at every plug; empty if nobody knows
    pub id: String,
    pub axes: [i16; 8],
    pub count: usize,
    pub btns: u32,
    /// held since the plug: a switch that lies this way is no press
    old: u32,
    /// how it lay before somebody took hold of it
    base: [i16; 8],
    since: Instant,
    /// false: it is there, but may not be read
    pub open: bool,
}

static ALL: Mutex<Vec<Device>> = Mutex::new(Vec::new());
static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl Device {
    pub fn new(node: usize, name: String, id: String, count: usize, open: bool) -> Device {
        Device { serial: NEXT.fetch_add(1, Relaxed), node, name, id, axes: [0; 8], count, btns: 0, old: 0, base: [0; 8], since: Instant::now(), open }
    }
    fn settled(&self) -> bool {
        self.open && self.since.elapsed() >= SETTLES
    }
    /// After every change.
    fn told(&mut self) {
        if self.since.elapsed() < SETTLES {
            (self.base, self.old) = (self.axes, self.btns);
        }
        self.old &= self.btns;
    }
    pub fn axis(&mut self, i: usize, v: i16) {
        if let Some(a) = self.axes.get_mut(i) {
            *a = v;
            self.told();
        }
    }
    pub fn button(&mut self, i: usize, down: bool) {
        if i < 32 {
            self.btns = self.btns & !(1 << i) | (down as u32) << i;
            self.told();
        }
    }
    fn used(&self) -> bool {
        let f = |a: [i16; 8]| a.map(|v| v as f32 / 32767.0);
        pads::used(&f(self.base), &f(self.axes), self.btns & !self.old)
    }
    /// Without two axes there is nothing to fly with.
    pub fn sticks(&self) -> bool {
        self.count >= 2
    }
    pub fn radio(&self) -> bool {
        pads::is_radio(&self.id) || pads::is_radio(&self.name)
    }
}

/// Runs `f` with the device of a node.
pub fn with(node: usize, f: impl FnOnce(&mut Device)) {
    if let Some(d) = ALL.lock().unwrap().iter_mut().find(|d| d.node == node) {
        f(d);
    }
}
pub fn add(d: Device) {
    let mut all = ALL.lock().unwrap();
    all.retain(|o| o.node != d.node);
    all.push(d);
    all.sort_by_key(|d| d.node);
}
pub fn remove(node: usize) {
    ALL.lock().unwrap().retain(|d| d.node != node);
}

/// A device as the pages show it.
pub struct Shown {
    pub name: String,
    pub node: usize,
    pub radio: bool,
    pub open: bool,
    pub sticks: bool,
    /// has said how it lies
    pub ready: bool,
}

pub fn list() -> Vec<Shown> {
    ALL.lock().unwrap().iter().map(|d| Shown { name: d.name.clone(), node: d.node, radio: d.radio(), open: d.open, sticks: d.sticks(), ready: d.settled() }).collect()
}

// ---- whose calibration ----

fn read(p: &std::path::Path) -> Option<PadCal> {
    serde_json::from_slice::<PadCal>(&std::fs::read(p).ok()?).ok().filter(|c| c.ver == 3)
}
fn load(name: &str) -> Option<PadCal> {
    super::data_paths(name).iter().find_map(|p| read(p))
}
fn same(a: &PadCal, b: &PadCal) -> bool {
    serde_json::to_string(a).ok() == serde_json::to_string(b).ok()
}

/// The calibrations of single devices.
fn saved() -> Vec<PadCal> {
    let dirs = super::data_paths(".").into_iter().filter_map(|p| std::fs::read_dir(p).ok());
    let files = dirs.flatten().flatten().map(|f| f.path());
    files.filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("controller-")) && p.extension().is_some_and(|e| e == "json")).filter_map(|p| read(&p)).collect()
}

/// Has the player ever calibrated anything here?
pub fn any_saved() -> bool {
    !saved().is_empty()
}

/// Before each device had a file, `controller.json` was for all of them. Can it
/// have been made with this one? On a radio up is up, on a gamepad it never is.
fn fits(old: &PadCal, id: &str, radio: bool) -> bool {
    if radio { old.kind == 1 || old.sgn[3] > 0.0 } else { old.kind == 0 || !pads::is_gamepad(id) }
}

/// The calibration for a device, and whether the player made it.
fn calibration(d: &Device) -> (Option<PadCal>, bool) {
    let own = pads::file(&d.id);
    if let Some(c) = load(&own).filter(|_| !d.id.is_empty()) {
        return (Some(c), true);
    }
    if let Some(old) = load("controller.json").filter(|c| fits(c, &d.id, d.radio())) {
        // the first one it fits is the one it belongs to
        if d.id.is_empty() {
            return (Some(old), true);
        }
        if !saved().iter().any(|c| same(c, &old)) {
            if let Ok(js) = serde_json::to_string_pretty(&old) {
                saves::write(&own, js);
            }
            return (Some(old), true);
        }
    }
    let axes: Vec<f32> = d.axes[..d.count.min(8)].iter().map(|&v| v as f32 / 32767.0).collect();
    (d.radio().then(|| pads::preset(if pads::is_radio(&d.name) { &d.name } else { "edgetx" }, false, &axes)).flatten(), false)
}

fn asked() -> Vec<String> {
    super::data_paths(ASKED).iter().find_map(|p| serde_json::from_slice(&std::fs::read(p).ok()?).ok()).unwrap_or_default()
}

// ---- who steers ----

#[derive(Default)]
pub struct Pads {
    /// serial, id and name of the device that steers
    using: Option<(u64, String, String)>,
    /// id of the one that was lost in flight or while it was calibrated
    lost: Option<String>,
    own: bool,
    offer: bool,
}

impl Pads {
    /// Once a frame. While somebody flies nobody else takes over, and while a
    /// device is calibrated only the picked one counts.
    pub fn frame(&mut self, calibrating: bool, flying: bool) {
        let picked = PAD_DEV.lock().unwrap().take();
        let mut all = ALL.lock().unwrap();
        let now = self.using.as_ref().and_then(|u| all.iter().position(|d| d.serial == u.0));
        if let (None, Some(u)) = (now, self.using.clone()) {
            self.using = None;
            eprintln!("controller: {} is gone", u.2);
            self.lost = Some(u.1).filter(|_| flying || calibrating);
            self.offer = false;
        }
        if !flying && !calibrating {
            self.lost = None;
        }
        let woken = || all.iter().position(|d| d.settled() && d.used());
        let to = match (picked.filter(|&i| i < all.len()), now) {
            (Some(i), _) => Some(i),
            (_, Some(i)) if calibrating || flying => Some(i),
            (_, Some(i)) => all.iter().enumerate().position(|(k, d)| k != i && d.settled() && d.used()).or(Some(i)),
            // (in flight the keyboard has it until the same one is back, or
            // somebody takes hold of another; a page waits for the same one)
            (_, None) => match &self.lost {
                Some(id) => all.iter().position(|d| d.settled() && d.id == *id).or_else(|| woken().filter(|_| !calibrating)),
                None => woken().or_else(|| (0..all.len()).filter(|&i| all[i].settled()).max_by_key(|&i| (all[i].sticks(), all[i].radio(), all[i].count.min(4), std::cmp::Reverse(i)))),
            },
        };
        if to != now {
            if let Some(i) = to {
                self.take_over(&all[i], flying);
                // from here on, for all of them
                all.iter_mut().for_each(|d| d.base = d.axes);
            }
        }
        let Some(d) = to.map(|i| &all[i]) else {
            super::publish_pad_count(0);
            return;
        };
        super::publish_pad_count(1);
        PAD_BTNS.store(d.btns & !d.old, Relaxed);
        if !d.sticks() {
            *PAD_RAW.lock().unwrap() = None;
            return;
        }
        *PAD_RAW.lock().unwrap() = Some(d.axes);
        let mut max = PAD_MAX.lock().unwrap();
        max.iter_mut().zip(d.axes).for_each(|(m, v)| *m = m.max((v as f32).abs()));
    }

    fn take_over(&mut self, d: &Device, flying: bool) {
        let (cal, own) = calibration(d);
        eprintln!("controller: {} steers, {}", d.name, if own { "calibrated" } else if cal.is_some() { "as radios usually are" } else { "not calibrated" });
        *CAL.lock().unwrap() = cal;
        PAD_RADIO.store(d.radio(), Relaxed);
        *PAD_RANGE.lock().unwrap() = std::array::from_fn(|a| if a < d.count { 32767.0 } else { 0.0 });
        *PAD_MAX.lock().unwrap() = [0.25; 8];
        *PAD_REST.lock().unwrap() = StickRest::NEW;
        super::throttle_waits(if flying { None } else { Some(0.0) });
        self.own = own;
        self.offer = !own && !d.id.is_empty() && !asked().contains(&d.id);
        self.lost = None;
        self.using = Some((d.serial, d.id.clone(), d.name.clone()));
    }

    /// Whether what steers has sticks at all.
    pub fn sticks(&self) -> bool {
        self.place().is_none_or(|i| list().get(i).is_none_or(|d| d.sticks))
    }

    pub fn name(&self) -> Option<&str> {
        self.using.as_ref().map(|u| u.2.as_str())
    }

    /// Place in `list` of the one that steers.
    pub fn place(&self) -> Option<usize> {
        let s = self.using.as_ref()?.0;
        ALL.lock().unwrap().iter().position(|d| d.serial == s)
    }

    /// Did the player calibrate what steers?
    pub fn calibrated(&self) -> bool {
        if self.using.is_some() { self.own } else { CAL.lock().unwrap().is_some() }
    }

    /// True once for a device nobody has calibrated or skipped.
    pub fn offers(&mut self) -> bool {
        std::mem::take(&mut self.offer)
    }

    /// SKIP: don't ask for this one again.
    pub fn skipped(&mut self) {
        let sticks = self.sticks();
        self.offer = false;
        // (nobody could have calibrated one without sticks)
        let Some((_, id, _)) = self.using.as_ref().filter(|u| sticks && !u.1.is_empty()) else { return };
        let mut v = asked();
        if !v.contains(id) {
            v.push(id.clone());
            if let Ok(js) = serde_json::to_string(&v) {
                saves::write(ASKED, js);
            }
        }
    }

    /// Saves what was measured, for the device that steers alone. An older
    /// game only knows `controller.json`: it goes on fitting there, unless
    /// that one belongs to another device.
    pub fn save(&mut self, cal: &PadCal) -> Option<std::path::PathBuf> {
        let js = serde_json::to_string_pretty(cal).ok()?;
        let Some((_, id, _)) = self.using.as_ref().filter(|u| !u.1.is_empty()) else {
            return saves::write("controller.json", js);
        };
        let file = pads::file(id);
        let mine = load("controller.json").is_none_or(|old| load(&file).is_some_and(|c| same(&c, &old)));
        let at = saves::write(&file, &js);
        if mine {
            saves::write("controller.json", &js);
        }
        (self.own, self.offer) = (true, false);
        at
    }
}

// ---- reading them on Linux ----

#[cfg(not(any(target_os = "windows", target_arch = "wasm32")))]
pub mod js {
    use super::*;
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    use std::os::unix::io::AsRawFd;
    use std::path::{Path, PathBuf};

    pub const NODES: usize = 16;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct PollFd {
        fd: i32,
        events: i16,
        revents: i16,
    }
    unsafe extern "C" {
        fn poll(fds: *mut PollFd, nfds: usize, timeout_ms: i32) -> i32;
        fn ioctl(fd: i32, req: u64, arg: *mut u8) -> i32;
    }
    const POLLIN: i16 = 1;
    const POLLERR: i16 = 8;
    const POLLHUP: i16 = 16;

    /// How joydev makes -32767..32767 of what the device says (js_corr).
    #[repr(C)]
    #[derive(Clone, Copy, Default, Debug, PartialEq)]
    pub struct Corr {
        pub coef: [i32; 8],
        pub prec: i16,
        pub kind: u16,
    }
    const JSIOCGAXES: u64 = 2 << 30 | 1 << 16 | 0x6a << 8 | 0x11;
    const JSIOCSCORR: u64 = 1 << 30 | 36 << 16 | 0x6a << 8 | 0x21;
    const JSIOCGCORR: u64 = 2 << 30 | 36 << 16 | 0x6a << 8 | 0x22;

    /// The system takes a radio for a worn gamepad: an eighth of the way to
    /// each side of the middle is nothing, and an eighth before the end is all.
    /// The same without that; the ends stay where they are.
    pub fn exact(c: Corr) -> Corr {
        let [a, b, s, ..] = c.coef;
        let flat = (b - a) / 2;
        if c.kind != 1 || s <= 0 || flat <= 0 {
            return c;
        }
        let half = (1 << 29) / s + 2 * flat;
        let mut coef = c.coef;
        coef[..4].copy_from_slice(&[a + flat, a + flat, (1 << 29) / half, (1 << 29) / half]);
        Corr { coef, ..c }
    }

    /// What a node is: the name, name with USB ids, and the number of axes.
    pub fn describe(sys: &Path, node: usize) -> (String, String) {
        let dev = sys.join(format!("js{node}/device"));
        let get = |f: &str| std::fs::read_to_string(dev.join(f)).map(|s| s.trim().to_string()).unwrap_or_default();
        let (name, vendor, product) = (get("name"), get("id/vendor"), get("id/product"));
        if name.is_empty() && vendor.is_empty() {
            return (format!("CONTROLLER {node}"), String::new());
        }
        let id = format!("{name} {vendor}:{product}");
        (if name.is_empty() { format!("CONTROLLER {vendor}:{product}") } else { name }, id)
    }

    /// How many axes the system says it has: a bit for each.
    fn axes(sys: &Path, node: usize) -> Option<usize> {
        let t = std::fs::read_to_string(sys.join(format!("js{node}/device/capabilities/abs"))).ok()?;
        t.split_whitespace().map(|w| u64::from_str_radix(w, 16).ok().map(|w| w.count_ones() as usize)).sum()
    }

    /// Reads every node as long as `go` says so.
    pub fn run(dev: PathBuf, sys: PathBuf, go: impl Fn() -> bool) {
        let mut open: Vec<(std::fs::File, usize)> = Vec::new();
        let mut buf = [0u8; 512];
        let mut scanned: Option<Instant> = None;
        while go() {
            // twice a second: plugged in, gone, back
            if scanned.is_none_or(|t| t.elapsed() >= Duration::from_millis(500)) {
                scanned = Some(Instant::now());
                for i in 0..NODES {
                    let path = dev.join(format!("js{i}"));
                    let at = open.iter().position(|o| o.1 == i);
                    match (path.exists(), at) {
                        (true, None) => {
                            let (name, id) = describe(&sys, i);
                            // not waiting: or one that is silent holds up all others
                            let Ok(f) = std::fs::OpenOptions::new().read(true).custom_flags(0o4000).open(&path) else {
                                if !list().iter().any(|d| d.node == i) {
                                    eprintln!("controller: {name} at {} may not be read", path.display());
                                    add(Device::new(i, name, id, 0, false));
                                }
                                continue;
                            };
                            let mut n = 0u8;
                            let count = if unsafe { ioctl(f.as_raw_fd(), JSIOCGAXES, &mut n) } == 0 { n as usize } else { axes(&sys, i).unwrap_or(8) };
                            let d = Device::new(i, name, id, count, true);
                            eprintln!("controller: js{i} is {} ({count} axes)", d.id);
                            if d.radio() {
                                // (64: more axes than Linux has)
                                let mut c = [Corr::default(); 64];
                                unsafe {
                                    if ioctl(f.as_raw_fd(), JSIOCGCORR, c.as_mut_ptr().cast()) >= 0 {
                                        c = c.map(exact);
                                        ioctl(f.as_raw_fd(), JSIOCSCORR, c.as_mut_ptr().cast());
                                    }
                                }
                            }
                            add(d);
                            open.push((f, i));
                        }
                        (false, Some(k)) => {
                            open.remove(k);
                            remove(i);
                        }
                        (false, None) => remove(i),
                        _ => {}
                    }
                }
            }
            if open.is_empty() {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            let mut fds: Vec<PollFd> = open.iter().map(|(f, _)| PollFd { fd: f.as_raw_fd(), events: POLLIN, revents: 0 }).collect();
            if unsafe { poll(fds.as_mut_ptr(), fds.len(), 200) } < 0 {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            let mut dead = Vec::new();
            for (k, p) in fds.iter().enumerate() {
                if p.revents & POLLIN != 0 {
                    loop {
                        let n = match (&open[k].0).read(&mut buf) {
                            Ok(n) if n > 0 => n,
                            _ => break,
                        };
                        // js_event: u32 time, i16 value, u8 type, u8 number.
                        // Type 1 is a button, 2 an axis; 0x80 is added for how
                        // it was when the node was opened
                        with(open[k].1, |d| {
                            for e in buf[..n].chunks_exact(8) {
                                let v = i16::from_le_bytes([e[4], e[5]]);
                                match e[6] & 0x7f {
                                    1 => d.button(e[7] as usize, v != 0),
                                    2 => d.axis(e[7] as usize, v),
                                    _ => {}
                                }
                            }
                        });
                    }
                }
                if p.revents & (POLLERR | POLLHUP) != 0 {
                    dead.push(k);
                }
            }
            for k in dead.into_iter().rev() {
                remove(open.remove(k).1);
                // (a node that is about to go may still be there)
                scanned = Some(Instant::now());
            }
        }
        for (_, i) in open {
            remove(i);
        }
    }
}

#[cfg(all(test, not(target_os = "windows")))]
mod tests;
