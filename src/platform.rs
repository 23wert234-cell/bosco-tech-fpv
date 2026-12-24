//! What the game needs from the browser instead of an operating system.
//! Only part of the wasm build; the other half is `web/platform.js`.
//!
//! `platform::std` stands in for the parts of `std` that do not work on
//! wasm32 (files, clock, threads, environment). A module takes it over with
//! `use crate::platform::std;`, so the game's code stays the same everywhere:
//!   files        read from the downloaded assets; what the game writes
//!                (options, records, ghosts) goes to localStorage
//!   environment  `TRYP_...` hooks come from the page address, `?TRYP_X=1`
//!   threads      scoped ones run at once, others never start
use macroquad::prelude::*;
use ::std::cell::RefCell;

// All functions of platform.js. Calls that return a length leave the bytes
// for `plat_take`.
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn plat_log(p: *const u8, n: usize);
    fn plat_now() -> f64;
    fn plat_unix_time() -> f64;
    fn plat_host() -> i32;
    fn plat_random(bytes: *mut u8, n: usize);
    fn plat_sleep(secs: f64);
    fn plat_take(dst: *mut u8);
    fn plat_env(p: *const u8, n: usize) -> i32;
    fn plat_read(p: *const u8, n: usize) -> i32;
    fn plat_store(p: *const u8, n: usize, data: *const u8, len: usize) -> bool;
    fn plat_list() -> i32;
    fn plat_fetch(p: *const u8, n: usize) -> f64;
    fn plat_ready();
    fn plat_was_hidden() -> bool;
    fn plat_slow_gpu() -> bool;
    fn plat_flying(on: bool, guns: bool);
    fn plat_pad(i: usize, axes: *mut f32, buttons: *mut u32) -> i32;
    fn plat_pad_name(i: usize) -> i32;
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
        /// There are no threads: `f` never runs.
        pub fn spawn<T>(_f: impl FnOnce() -> T) {}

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
        loading(title, done as f32);
        next_frame().await;
    }
}

/// Starts the download of `path`, if it is not here yet. True when it is over.
pub fn fetched(path: &str) -> bool {
    unsafe { plat_fetch(path.as_ptr(), path.len()) >= 1.0 }
}

/// A frame with nothing but a progress bar, `done` 0..1.
pub fn loading(title: &str, done: f32) {
    set_default_camera();
    clear_background(Color::new(0.03, 0.035, 0.05, 1.0));
    let (w, h) = (screen_width(), screen_height());
    let tw = measure_text(title, None, 32, 1.0).width;
    draw_text(title, (w - tw) * 0.5, h * 0.5 - 24.0, 32.0, WHITE);
    let bw = (w * 0.5).min(420.0);
    draw_rectangle((w - bw) * 0.5, h * 0.5, bw, 6.0, Color::new(1.0, 1.0, 1.0, 0.15));
    draw_rectangle((w - bw) * 0.5, h * 0.5, bw * done.min(1.0), 6.0, Color::new(0.95, 0.42, 0.10, 1.0));
}

/// Everything only `world` needs.
pub async fn fetch_world(world: &str) {
    let mut files = vec![format!("data/maps/{world}_height.f32")];
    files.extend(super::GROUND_TEX.iter().filter(|(w, _)| *w == world).map(|(_, p)| p.to_string()));
    files.extend(match world {
        "QuarryValley" => Some("data/quarry_height.f32".to_string()),
        "ChinaRace" => Some("data/chinacourse_height.f32".to_string()),
        "Luminy" => Some("data/luminy_height.f32".to_string()),
        _ => None,
    });
    // (the quarry is made here)
    if super::places::is(world) && world != super::places::QUARRY {
        files.extend([".hgt", "_bare.hgt", "_far.hgt", ".json"].map(|e| format!("data/places/{world}{e}")));
    }
    if world == super::places::CAMPUS {
        files.extend(["_near.hgt", "_signs.png"].map(|e| format!("data/places/{world}{e}")));
    }
    if world == super::places::QUARRY && super::look::on() {
        files.extend(super::look::files());
    }
    fetch(&files, "LOADING WORLD").await;
}

/// The game is up: the page takes its loading screen away.
pub fn ready() {
    unsafe { plat_ready() };
}

/// Quality for the first visit: one step below native, everything low where
/// the browser has no real GPU. OPTIONS still offers every level.
pub fn first_run(mut o: super::Opts) -> super::Opts {
    let slow = unsafe { plat_slow_gpu() };
    (o.gfx_preset, o.rscale, o.rt, o.foliage_q, o.grass_q, o.water_q, o.post_fx, o.view_dist) =
        if slow { (0, 0, 1, 0, 1, 0, 0, 0) } else { (1, 1, 2, 1, 2, 1, 1, 1) };
    o
}

/// Once per frame: controllers into the statics the Linux thread fills on the
/// desktop. `flying` shows the touch sticks, `guns` their
/// trigger. True when the page was hidden since the last frame.
pub fn frame(flying: bool, guns: bool) -> bool {
    use super::{PAD_BTNS, PAD_MAX, PAD_RANGE, PAD_RAW};
    use ::std::sync::atomic::Ordering::Relaxed;
    thread_local! {
        static LAST: RefCell<[Option<([i16; 8], u32)>; 4]> = const { RefCell::new([None; 4]) };
    }
    unsafe { plat_flying(flying, guns) };
    let mut open = 0;
    LAST.with_borrow_mut(|last| {
        for (i, last) in last.iter_mut().enumerate() {
            let (mut ax, mut btns) = ([0f32; 8], 0u32);
            let n = unsafe { plat_pad(i, ax.as_mut_ptr(), &mut btns) };
            if n < 0 {
                *last = None;
                continue;
            }
            open += 1;
            let now = ax.map(|v| (v.clamp(-1.0, 1.0) * 32767.0) as i16);
            let fresh = last.is_none();
            let (was, was_btns) = last.replace((now, btns)).unwrap_or(([0; 8], 0));
            if fresh {
                PAD_RANGE.lock().unwrap()[..(n as usize).min(8)].fill(32767.0);
                if n == 4 {
                    // the browser's standard layout always uses the full range
                    PAD_MAX.lock().unwrap()[..4].fill(32767.0);
                }
            }
            // like joydev events: only what changed, so an idle second pad
            // does not hold the sticks of the first
            for a in (0..(n as usize).min(8)).filter(|&a| fresh || now[a] != was[a]) {
                PAD_RAW.lock().unwrap().get_or_insert([0; 8])[a] = now[a];
                let mut max = PAD_MAX.lock().unwrap();
                max[a] = max[a].max((now[a] as f32).abs());
            }
            PAD_BTNS.fetch_or(btns & !was_btns, Relaxed);
            PAD_BTNS.fetch_and(!(was_btns & !btns), Relaxed);
        }
    });
    super::publish_pad_count(open);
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
