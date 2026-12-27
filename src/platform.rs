//! What the game needs from the browser instead of an operating system.
//! Only part of the wasm build; the other half is `web/platform.js`.
//!
//! `platform::std` stands in for the parts of `std` that do not work on
//! wasm32 (files, clock, threads, environment). A module takes it over with
//! `use crate::platform::std;`, so the game's code stays the same everywhere:
//!   files        read from the downloaded assets; what the game writes
//!                (options, records, ghosts) goes to localStorage
//!   environment  `TRYP_...` hooks come from the page address, `?TRYP_X=1`
//!   threads      scoped ones run at once, there are no others
use macroquad::prelude::*;
use ::std::cell::RefCell;

// All functions of platform.js. Calls that return a length leave the bytes
// for `plat_take`.
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn plat_log(p: *const u8, n: usize);
    fn plat_now() -> f64;
    fn plat_unix_time() -> f64;
    fn plat_https() -> bool;
    fn plat_throttle(v: f32, set: bool);
    fn plat_phone(turn: i32) -> i32;
    fn plat_host() -> i32;
    fn plat_random(bytes: *mut u8, n: usize);
    fn plat_sleep(secs: f64);
    fn plat_take(dst: *mut u8);
    fn plat_env(p: *const u8, n: usize) -> i32;
    fn plat_read(p: *const u8, n: usize) -> i32;
    fn plat_store(p: *const u8, n: usize, data: *const u8, len: usize) -> bool;
    fn plat_list() -> i32;
    fn plat_remove(p: *const u8, n: usize);
    fn plat_save_file(p: *const u8, n: usize, data: *const u8, len: usize);
    fn plat_pick_file();
    fn plat_building(on: i32);
    fn plat_awake(on: i32);
    fn plat_goes_on(on: i32);
    fn plat_pointer(kind: i32);
    fn plat_file_came() -> i32;
    fn plat_file_name() -> i32;
    fn plat_fetch(p: *const u8, n: usize) -> f64;
    fn plat_ready();
    fn plat_was_hidden() -> bool;
    fn plat_slow_gpu() -> bool;
    fn plat_touch(out: *mut f32) -> u32;
    fn plat_act() -> i32;
    fn plat_sticks(axes: *mut f32);
    fn plat_rest();
    fn plat_screen(p: *const u8, n: usize);
    fn plat_pad(i: usize, axes: *mut f32, buttons: *mut u32) -> i32;
    fn plat_pad_name(i: usize) -> i32;
    fn plat_pad_id(i: usize) -> i32;
    fn plat_ws_open(url: *const u8, n: usize) -> u32;
    fn plat_ws_state(id: u32) -> u32;
    fn plat_ws_send(id: u32, p: *const u8, n: usize) -> bool;
    fn plat_ws_poll(id: u32, at: *mut f64) -> i32;
    fn plat_ws_close(id: u32);
}

/// Bytes a `plat_` call left behind; a negative length means there are none.
pub(crate) fn taken(len: i32) -> Option<Vec<u8>> {
    let mut v = vec![0u8; usize::try_from(len).ok()?];
    unsafe { plat_take(v.as_mut_ptr()) };
    Some(v)
}

pub(crate) fn taken_text(len: i32) -> Option<String> {
    taken(len).map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// `host:port` of the page.
pub fn page_host() -> String {
    taken_text(unsafe { plat_host() }).unwrap_or_default()
}

/// Did the page come over HTTPS? Then it may only connect to `wss://`.
pub fn page_https() -> bool {
    unsafe { plat_https() }
}

/// Unpredictable, for keys (std's own source is a constant on wasm).
pub fn random() -> u64 {
    let mut b = [0u8; 8];
    unsafe { plat_random(b.as_mut_ptr(), b.len()) };
    u64::from_le_bytes(b)
}

pub fn log(a: ::std::fmt::Arguments) {
    let s = a.to_string();
    unsafe { plat_log(s.as_ptr(), s.len()) };
}

// console output; shown with `?debug` in the page address
macro_rules! eprintln {
    ($($t:tt)*) => { $crate::platform::log(format_args!($($t)*)) };
}
macro_rules! println {
    ($($t:tt)*) => { $crate::platform::log(format_args!($($t)*)) };
}

pub mod std {
    pub use ::std::*;

    pub mod time {
        pub use ::std::time::{Duration, UNIX_EPOCH};
        use ::std::ops::{Add, Sub};

        /// Seconds since the page opened.
        #[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
        pub struct Instant(f64);

        impl Instant {
            pub fn now() -> Self {
                Self(unsafe { super::super::plat_now() })
            }
            pub fn elapsed(&self) -> Duration {
                Self::now().duration_since(*self)
            }
            pub fn duration_since(&self, o: Self) -> Duration {
                Duration::from_secs_f64((self.0 - o.0).max(0.0))
            }
        }
        impl Sub<Duration> for Instant {
            type Output = Self;
            fn sub(self, d: Duration) -> Self {
                Self(self.0 - d.as_secs_f64())
            }
        }
        impl Add<Duration> for Instant {
            type Output = Self;
            fn add(self, d: Duration) -> Self {
                Self(self.0 + d.as_secs_f64())
            }
        }
        impl Sub for Instant {
            type Output = Duration;
            fn sub(self, o: Self) -> Duration {
                self.duration_since(o)
            }
        }

        pub struct SystemTime;
        impl SystemTime {
            /// The real `SystemTime` can hold a time here, only not ask for it.
            pub fn now() -> ::std::time::SystemTime {
                UNIX_EPOCH + Duration::from_secs_f64(unsafe { super::super::plat_unix_time() })
            }
        }
    }

    pub mod env {
        pub use ::std::env::*;
        use ::std::cell::RefCell;
        use ::std::collections::HashMap;
        use ::std::ffi::OsString;

        thread_local! {
            // asked for every frame, and it never changes
            static SEEN: RefCell<HashMap<String, Option<String>>> = RefCell::default();
        }

        pub fn var(key: impl AsRef<str>) -> Result<String, VarError> {
            let key = key.as_ref();
            SEEN.with_borrow_mut(|m| {
                if let Some(v) = m.get(key) {
                    return v.clone();
                }
                let v = super::super::taken_text(unsafe { super::super::plat_env(key.as_ptr(), key.len()) });
                m.insert(key.to_string(), v.clone());
                v
            })
            .ok_or(VarError::NotPresent)
        }
        pub fn var_os(key: &str) -> Option<OsString> {
            var(key).ok().map(Into::into)
        }
    }

    pub mod process {
        pub use ::std::process::*;
        /// Nothing in the wasm build calls this one: the Linux-only callers
        /// of `std::process::id()` never compile here. Kept as the shim's
        /// answer for any future wasm code that wants a pid.
        #[allow(dead_code)]
        pub fn id() -> u32 {
            super::super::random() as u32
        }
    }

    pub mod thread {
        pub use ::std::thread::*;
        use ::std::time::Duration;

        /// Holds back the next frame instead of blocking the page.
        pub fn sleep(d: Duration) {
            unsafe { super::super::plat_sleep(d.as_secs_f64()) };
        }

        pub struct Scope;
        pub struct Done<T>(T);
        impl Scope {
            pub fn spawn<T>(&self, f: impl FnOnce() -> T) -> Done<T> {
                Done(f())
            }
        }
        impl<T> Done<T> {
            pub fn join(self) -> Result<T> {
                Ok(self.0)
            }
        }
        pub fn scope<T>(f: impl FnOnce(&Scope) -> T) -> T {
            f(&Scope)
        }
    }

    pub mod fs {
        use super::super::*;
        use ::std::ffi::OsString;
        use ::std::io::{Error, ErrorKind, Result};
        use ::std::path::{Path, PathBuf};

        fn name(p: &Path) -> String {
            p.to_string_lossy().trim_start_matches("./").to_string()
        }

        pub fn read(p: impl AsRef<Path>) -> Result<Vec<u8>> {
            let n = name(p.as_ref());
            taken(unsafe { plat_read(n.as_ptr(), n.len()) }).ok_or(ErrorKind::NotFound.into())
        }
        pub fn read_to_string(p: impl AsRef<Path>) -> Result<String> {
            String::from_utf8(read(p)?).map_err(Error::other)
        }
        pub fn write(p: impl AsRef<Path>, data: impl AsRef<[u8]>) -> Result<()> {
            let (n, d) = (name(p.as_ref()), data.as_ref());
            // fails when the player blocked storage or it is full
            if unsafe { plat_store(n.as_ptr(), n.len(), d.as_ptr(), d.len()) } { Ok(()) } else { Err(ErrorKind::PermissionDenied.into()) }
        }

        pub fn remove_file(p: impl AsRef<Path>) -> Result<()> {
            let n = name(p.as_ref());
            unsafe { plat_remove(n.as_ptr(), n.len()) };
            Ok(())
        }

        pub struct DirEntry(PathBuf);
        impl DirEntry {
            pub fn path(&self) -> PathBuf {
                self.0.clone()
            }
            pub fn file_name(&self) -> OsString {
                self.0.file_name().unwrap_or_default().to_os_string()
            }
        }
        /// The saved files directly in `dir`.
        pub fn read_dir(dir: impl AsRef<Path>) -> Result<impl Iterator<Item = Result<DirEntry>>> {
            let all = taken_text(unsafe { plat_list() }).unwrap_or_default();
            let files: Vec<PathBuf> = all.lines().map(PathBuf::from).filter(|f| f.parent() == Some(dir.as_ref())).collect();
            Ok(files.into_iter().map(|f| Ok(DirEntry(f))))
        }
    }
}

/// A file that is part of the native binary but a download here.
pub type Blob = ::std::sync::LazyLock<Vec<u8>>;

pub fn blob(path: &str) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|_| panic!("{path} is missing on the server"))
}

/// Download `files` if they are not here yet, behind a progress bar.
pub async fn fetch(files: &[String], title: &str) {
    loop {
        // 0..1 each; 1 also when it failed, the game has fallbacks
        let done: f64 = files.iter().map(|f| unsafe { plat_fetch(f.as_ptr(), f.len()) }).sum::<f64>() / files.len().max(1) as f64;
        if done >= 1.0 {
            return;
        }
        super::look::loading(title, done as f32);
        next_frame().await;
    }
}

/// Starts the download of `path`, if it is not here yet. True when it is over.
pub fn fetched(path: &str) -> bool {
    unsafe { plat_fetch(path.as_ptr(), path.len()) >= 1.0 }
}

/// Gives the player a file to keep.
pub fn save_file(name: &str, b: &[u8]) {
    unsafe { plat_save_file(name.as_ptr(), name.len(), b.as_ptr(), b.len()) };
}

/// Whether the editor is on the screen; the page's own buttons are not then.
pub fn building(on: bool) {
    thread_local!(static IS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    if IS.replace(on) != on {
        unsafe { plat_building(on as i32) };
    }
}

/// Whether the screen has to stay on.
pub fn awake(on: bool) {
    unsafe { plat_awake(on as i32) };
}

/// Whether the game goes on while its tab is hidden: on a server.
pub fn goes_on(on: bool) {
    unsafe { plat_goes_on(on as i32) };
}

/// The pointer over the game, see `pointer::Pointer`.
pub fn pointer(kind: i32) {
    unsafe { plat_pointer(kind) };
}

/// Asks for a map; it comes by `file_came`.
pub fn pick_file() {
    unsafe { plat_pick_file() };
}

/// A map that was picked or dropped: its name, and its bytes or none if it
/// is far too big for one.
pub fn file_came() -> Option<(String, Vec<u8>)> {
    let name = taken_text(unsafe { plat_file_name() })?;
    Some((name, taken(unsafe { plat_file_came() }).unwrap_or_default()))
}

/// Everything only `world` needs.
pub async fn fetch_world(world: &str) {
    // an arena needs what it borrows from a map, and perhaps its track
    let arena = super::minigames::arena::files(world);
    let (world, more) = arena.unwrap_or((world, Vec::new()));
    let mut files = vec![format!("data/maps/{world}_height.f32")];
    files.extend(super::GROUND_TEX.iter().filter(|(w, _)| *w == world).map(|(_, p)| p.to_string()));
    files.extend(match world {
        "ChinaRace" => Some("data/chinacourse_height.f32".to_string()),
        _ => None,
    });
    if let Some((name, style)) = super::places::modern(world) {
        // (a map of the player's has no files of its own)
        files.extend(super::look::files(name, style).into_iter().filter(|f| world != super::places::CUSTOM || f.starts_with("assets")));
        if world == super::places::CUSTOM && !crate::touch::device() {
            files.push("assets/look/catalogue.jpg".into());
        }
    } else if super::places::is(world) {
        files.extend([".hgt", "_bare.hgt", "_far.hgt", ".json"].map(|e| format!("data/places/{world}{e}")));
    }
    if world == super::places::CAMPUS {
        files.extend(["_near.hgt", "_signs.png", "_emblem.png"].map(|e| format!("data/places/{world}{e}")));
    }
    if world == super::places::PARIS {
        files.push(format!("data/places/{world}_far.png"));
    }
    if [super::places::SANTA_MONICA, super::places::PALOS_VERDES].contains(&world) {
        files.extend(["_far.png", "_ground.png"].map(|e| format!("data/places/{world}{e}")));
    }
    files.extend(more);
    fetch(&files, "LOADING WORLD").await;
}

/// The game is up: the page takes its loading screen away.
pub fn ready() {
    unsafe { plat_ready() };
}

/// Options for the first visit: quality one step below native, everything
/// low where the browser has no real GPU; OPTIONS still offers every level.
/// A phone has no keys for what a controller has no button for.
pub fn first_run(mut o: super::Opts) -> super::Opts {
    let slow = unsafe { plat_slow_gpu() };
    (o.gfx_preset, o.rscale, o.rt, o.foliage_q, o.grass_q, o.water_q, o.post_fx, o.view_dist) =
        if slow { (0, 0, 1, 0, 1, 0, 0, 0) } else { (1, 1, 2, 1, 2, 1, 1, 1) };
    if super::touch::device() {
        o.pad_binds = super::pads::phone_binds();
    }
    o
}

/// What the page's fingers do, for `touch`. Also called once at the start.
pub fn touch_poll(lost: bool) {
    let mut v = [0f32; 7];
    let bits = unsafe { plat_touch(v.as_mut_ptr()) };
    let bit = |i: u32| bits >> i & 1 != 0;
    super::touch::set(super::touch::State {
        on: bit(0),
        device: bit(1),
        sticks: bit(2),
        fire: bit(4),
        back: bit(6),
        glass: bit(5),
        lost,
        free: [v[0], v[1], v[2]],
        hole: bit(3).then(|| Rect::new(v[3], v[4], v[5], v[6])),
        act: taken_text(unsafe { plat_act() }).map_or(super::touch::Act::None, |a| super::touch::Act::read(&a)),
    });
}

/// The throttle on the glass follows the keys (`set`: is at `v`, else moves
/// by it).
pub fn touch_throttle(v: f32, set: bool) {
    unsafe { plat_throttle(v, set) };
}

/// PHONE CONTROLS: by itself, always, never.
pub fn phone_controls(turn: i32) -> &'static str {
    ["AUTO", "ON", "OFF"][unsafe { plat_phone(turn) }.clamp(0, 2) as usize]
}

pub fn touch_rest() {
    unsafe { plat_rest() };
}

pub fn touch_show(screen: &str) {
    unsafe { plat_screen(screen.as_ptr(), screen.len()) };
}

#[derive(Clone, Copy)]
struct Seen {
    axes: [f32; 8],
    n: usize,
    btns: u32,
    /// held since before it was there: the press that wakes a controller up
    /// is no command
    old: u32,
    /// where the sticks were when another one took over
    base: [f32; 8],
}

/// Who flies: one controller, or the sticks on the glass.
#[derive(Clone, Copy, PartialEq)]
enum Source {
    Nobody,
    Pad(usize),
    Glass,
}

thread_local! {
    static SEEN: RefCell<[Option<Seen>; 4]> = const { RefCell::new([None; 4]) };
    static SOURCE: ::std::cell::Cell<Source> = const { ::std::cell::Cell::new(Source::Nobody) };
    /// the player calibrated the controller in use
    static CALIBRATED: ::std::cell::Cell<bool> = const { ::std::cell::Cell::new(false) };
}

/// The browser's whole name of a controller, and whether its axes are in the
/// standard order.
fn pad_id(i: usize) -> Option<(String, bool)> {
    let s = taken_text(unsafe { plat_pad_id(i) })?;
    Some((s.get(1..)?.to_string(), s.starts_with('+')))
}

/// The calibration of a controller, and whether the player made it. Before
/// there was a file for each, `controller.json` was for all of them.
fn calibration(id: &str, standard: bool, axes: &[f32]) -> (Option<super::PadCal>, bool) {
    let read = |f: &str| serde_json::from_slice::<super::PadCal>(&std::fs::read(f).ok()?).ok().filter(|c| c.ver == 3);
    if let Some(c) = read(&super::pads::file(id)) {
        return (Some(c), true);
    }
    let own = std::fs::read_dir("").is_ok_and(|mut d| d.any(|f| f.is_ok_and(|f| f.file_name().to_string_lossy().starts_with("controller-"))));
    if let Some(c) = read("controller.json").filter(|_| !own) {
        return (Some(c), true);
    }
    (super::pads::preset(id, standard, axes), false)
}

/// Is there a calibration made by the player for what is in use?
pub fn calibrated() -> bool {
    CALIBRATED.get()
}

/// A calibration was saved: also for this controller alone.
pub fn cal_saved(js: &str) {
    CALIBRATED.set(true);
    if let Source::Pad(i) = SOURCE.get() {
        if let Some((id, _)) = pad_id(i) {
            _ = std::fs::write(super::pads::file(&id), js);
        }
    }
}

fn take_over(to: Source, seen: &mut [Option<Seen>; 4]) {
    use super::{CAL, PAD_MAX, PAD_RANGE, PAD_RAW, PAD_REST};
    if SOURCE.replace(to) == to {
        return;
    }
    // how it lay before somebody took hold of it
    let mut rest = [0.0; 8];
    if let Source::Pad(i) = to {
        rest = seen[i].map_or(rest, |p| p.base);
    }
    let open = seen.iter().flatten().count();
    seen.iter_mut().flatten().for_each(|p| p.base = p.axes);
    let (cal, own, n) = match to {
        Source::Pad(i) => {
            let Some((p, (id, standard))) = seen[i].zip(pad_id(i)) else { return };
            let (cal, own) = calibration(&id, standard, &p.axes[..p.n]);
            (cal, own, p.n)
        }
        Source::Glass => (Some(super::pads::touch()), false, 4),
        Source::Nobody => return,
    };
    *CAL.lock().unwrap() = cal;
    CALIBRATED.set(own);
    let (mut range, mut max) = ([0.0; 8], [0.25; 8]);
    range[..n].fill(32767.0);
    if n == 4 {
        // the browser's standard layout always uses the full range
        max[..4].fill(32767.0);
    }
    *PAD_RANGE.lock().unwrap() = range;
    *PAD_MAX.lock().unwrap() = max;
    *PAD_RAW.lock().unwrap() = None;
    let axes = cal.map_or(super::chan_axes(0), |c| c.ax);
    let centred = ::std::array::from_fn(|k| rest[axes[k].min(7)].abs() < 0.25);
    *PAD_REST.lock().unwrap() = super::StickRest { pads: open, seen: centred, ..super::StickRest::NEW };
}

/// Once per frame: fingers and controllers into the statics the Linux thread
/// fills on the desktop. True when the page was hidden since the last frame.
/// While `calibrating` the glass only has buttons.
pub fn frame(calibrating: bool) -> bool {
    use super::{PAD_BTNS, PAD_DEV, PAD_MAX, PAD_RAW};
    use ::std::sync::atomic::Ordering::Relaxed;
    let mut lost = false;
    let mut open = 0;
    let mut woken = None;
    SEEN.with_borrow_mut(|seen| {
        for (i, seen) in seen.iter_mut().enumerate() {
            let (mut axes, mut btns) = ([0f32; 8], 0u32);
            let n = unsafe { plat_pad(i, axes.as_mut_ptr(), &mut btns) };
            if n < 0 {
                if seen.take().is_some() && SOURCE.get() == Source::Pad(i) {
                    lost = true;
                    SOURCE.set(Source::Nobody);
                }
                continue;
            }
            open += 1;
            let axes = axes.map(|v| v.clamp(-1.0, 1.0));
            let Some(p) = seen else {
                *seen = Some(Seen { axes, n: (n as usize).min(8), btns, old: btns, base: axes });
                continue;
            };
            if SOURCE.get() != Source::Pad(i) && super::pads::used(&p.base, &axes, btns & !p.btns) {
                woken = Some(i);
            }
            p.old &= btns;
            (p.axes, p.btns) = (axes, btns);
        }
        super::publish_pad_count(open);
        touch_poll(lost);
        let first = seen.iter().position(Option::is_some);
        // the one picked for the calibration, by its place in the list
        let picked = PAD_DEV.lock().unwrap().take().and_then(|k| (0..4).filter(|&i| seen[i].is_some()).nth(k));
        let to = match SOURCE.get() {
            _ if picked.is_some() => Source::Pad(picked.unwrap()),
            Source::Pad(i) if calibrating => Source::Pad(i),
            _ if super::touch::glass() && !calibrating => Source::Glass,
            now => woken.map(Source::Pad).or(matches!(now, Source::Pad(_)).then_some(now)).or(first.map(Source::Pad)).unwrap_or(Source::Nobody),
        };
        take_over(to, seen);
        let (axes, n, btns) = match to {
            Source::Pad(i) => seen[i].map_or(([0.0; 8], 0, 0), |p| (p.axes, p.n, p.btns & !p.old)),
            Source::Glass => {
                let mut axes = [0f32; 8];
                unsafe { plat_sticks(axes.as_mut_ptr()) };
                (axes, 4, 0)
            }
            Source::Nobody => ([0.0; 8], 0, 0),
        };
        PAD_BTNS.store(btns, Relaxed);
        if n == 0 {
            // nothing to fly with but the keyboard
            *PAD_RAW.lock().unwrap() = None;
            return;
        }
        let now = axes.map(|v| (v * 32767.0) as i16);
        *PAD_RAW.lock().unwrap() = Some(now);
        let mut max = PAD_MAX.lock().unwrap();
        max.iter_mut().zip(now).for_each(|(m, v)| *m = m.max((v as f32).abs()));
    });
    unsafe { plat_was_hidden() }
}

pub fn pad_dev_exists(i: usize) -> bool {
    unsafe { plat_pad_name(i) >= 0 }
}

pub fn pad_dev_name(i: usize) -> String {
    taken_text(unsafe { plat_pad_name(i) }).unwrap_or_else(|| format!("CONTROLLER {i}"))
}

/// Controllers are read once per frame, see `frame`.
pub fn gamepad_thread() {}

/// A WebSocket that carries one binary message per protocol message. Nothing
/// blocks: messages arrive between frames and wait for `poll`.
#[allow(dead_code)]
pub struct Socket(u32);

#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SocketState {
    Connecting,
    Open,
    Closed,
}

#[allow(dead_code)]
impl Socket {
    /// `url` is `ws://` or `wss://`, or a path on the server the page came
    /// from. Failures show up as `Closed`.
    pub fn connect(url: &str) -> Self {
        Self(unsafe { plat_ws_open(url.as_ptr(), url.len()) })
    }
    pub fn state(&self) -> SocketState {
        match unsafe { plat_ws_state(self.0) } {
            0 => SocketState::Connecting,
            1 => SocketState::Open,
            _ => SocketState::Closed,
        }
    }
    /// False when it did not go out: not open, or the network cannot keep up.
    pub fn send(&self, msg: &[u8]) -> bool {
        unsafe { plat_ws_send(self.0, msg.as_ptr(), msg.len()) }
    }
    /// The next message, oldest first, and when it arrived (on the clock of
    /// `miniquad::date::now`). The rest stay readable after a close.
    pub fn poll(&self) -> Option<(f64, Vec<u8>)> {
        let mut at = 0.0;
        let m = taken(unsafe { plat_ws_poll(self.0, &mut at) })?;
        Some((at, m))
    }
}

impl Drop for Socket {
    fn drop(&mut self) {
        unsafe { plat_ws_close(self.0) };
    }
}

#[allow(dead_code)]
#[derive(Debug, PartialEq)]
pub enum LinkEvent {
    Open,
    /// arrival time, one message
    Msg(f64, Vec<u8>),
    /// why; the link tries again by itself
    Down(&'static str),
}

/// A `Socket` that reconnects: the browser's side of `net::link`.
#[allow(dead_code)]
pub struct Link {
    url: String,
    s: RefCell<LinkState>,
}

#[derive(Default)]
struct LinkState {
    sock: Option<Socket>,
    open: bool,
    /// came in before `Open` was reported
    held: Option<(f64, Vec<u8>)>,
    wait: f64,
    retry_at: f64,
}

#[allow(dead_code)]
impl Link {
    pub fn open(url: &str) -> Self {
        Self { url: url.into(), s: RefCell::new(LinkState { sock: Some(Socket::connect(url)), wait: 0.5, ..Default::default() }) }
    }

    /// Thrown away while there is no connection.
    pub fn send(&self, msg: &[u8]) {
        if let Some(k) = &self.s.borrow().sock {
            k.send(msg);
        }
    }

    pub fn recv(&self) -> Option<LinkEvent> {
        let s = &mut *self.s.borrow_mut();
        let now = macroquad::miniquad::date::now();
        let Some(k) = &s.sock else {
            if now >= s.retry_at {
                s.sock = Some(Socket::connect(&self.url));
            }
            return None;
        };
        let state = k.state();
        if let Some((at, m)) = s.held.take().or_else(|| k.poll()) {
            s.wait = 0.5; // the server is there
            if s.open {
                return Some(LinkEvent::Msg(at, m));
            }
            s.held = Some((at, m));
        }
        if !s.open && (state == SocketState::Open || s.held.is_some()) {
            s.open = true;
            return Some(LinkEvent::Open);
        }
        if state != SocketState::Closed {
            return None;
        }
        let why = if s.open { "CONNECTION LOST" } else { "CAN'T REACH THE SERVER" };
        (s.sock, s.open, s.retry_at) = (None, false, now + s.wait);
        s.wait = (s.wait * 2.0).min(10.0);
        Some(LinkEvent::Down(why))
    }
}

/// `?ws_echo=<url>`: sends a few messages to an echo server and logs whether
/// they come back whole and in order. Used by web/test.
pub async fn socket_test() {
    let Ok(url) = std::env::var("ws_echo") else { return };
    let link = Link::open(&url);
    let msgs: Vec<Vec<u8>> = [0usize, 1, 44, 1200, 70_000].iter().map(|&n| (0..n).map(|i| (i * 7 + n) as u8).collect()).collect();
    let mut got = Vec::new();
    for _ in 0..600 {
        while let Some(e) = link.recv() {
            match e {
                LinkEvent::Open => msgs.iter().for_each(|m| link.send(m)),
                LinkEvent::Msg(_, m) => got.push(m),
                LinkEvent::Down(why) => eprintln!("ws echo: {why}"),
            }
        }
        if got.len() >= msgs.len() {
            break;
        }
        next_frame().await;
    }
    eprintln!("ws echo: {}", if got == msgs { "ok" } else { "FAILED" });
}
