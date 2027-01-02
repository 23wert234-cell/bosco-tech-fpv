//! Multiplayer client; the protocol is described in docs/PROTOCOL.md.
//!
//! `link` moves messages on threads of its own, the rest runs in the game
//! loop on what has already arrived. A browser build replaces only `link`.
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use std::collections::{BTreeMap, VecDeque};

#[path = "../server/src/proto.rs"]
pub mod proto;
use crate::local::room::envelope::{craft_in, craft_out};
use proto::*;

pub const DEFAULT_HOST: &str = "drones.timslinuxlab.com:80";
const SEND_DT: f64 = 1.0 / 30.0;
/// a parked aircraft only reports this often
const IDLE_DT: f64 = 0.5;
/// how long an aircraft is flown on by its last speed when poses are missing
const EXTRAPOLATE: f64 = 0.25;
/// other aircraft are drawn this much larger
pub const PEER_SCALE: f32 = 2.4;
/// TAB + 4..8
pub const QUICK_CHAT: [&str; 5] = ["READY!", "NICE!", "GOOD RACE!", "ONE MOMENT", "SORRY!"];

const GREEN: Color = Color::new(0.45, 1.0, 0.6, 1.0);
const AMBER: Color = Color::new(1.0, 0.78, 0.25, 1.0);
const BOT: Color = Color::new(1.0, 0.84, 0.55, 0.88);
const GREY: Color = Color::new(0.65, 0.72, 0.80, 1.0);

/// In addresses. FRONT is at home on the Kamikaze server: a proxy that parts
/// the modes by it needs to know nothing new.
pub fn mode_name(mode: u8) -> &'static str {
    ["RACING", "FREESTYLE", "KAMIKAZE", "DOGFIGHT", "MINIGAMES", "KAMIKAZE"][mode.min(FRONT) as usize]
}

/// The same for the screen.
pub fn mode_label(mode: u8) -> &'static str {
    match mode {
        MINI => "MINI GAMES",
        2 => "KAMIKAZE CLASSIC",
        FRONT => "KAMIKAZE FRONT",
        _ => mode_name(mode),
    }
}

/// Address to connect to and `Host` header: a scheme and path are dropped,
/// the port is 80 unless given.
pub fn parse_host(raw: &str) -> (String, String) {
    let s = raw.trim();
    let s = s.split_once("://").map_or(s, |(_, r)| r);
    let s = s.split('/').next().unwrap_or(s).trim();
    match s.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) && !h.is_empty() => {
            (s.to_string(), if p == "80" { h.to_string() } else { s.to_string() })
        }
        _ => (format!("{s}:80"), s.to_string()),
    }
}

/// Seconds on a clock that never jumps.
#[cfg(not(target_arch = "wasm32"))]
pub fn clock() -> f64 {
    static T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    T0.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}
#[cfg(target_arch = "wasm32")]
pub fn clock() -> f64 {
    macroquad::miniquad::date::now()
}

#[cfg(target_arch = "wasm32")]
use crate::platform::random;
#[cfg(not(target_arch = "wasm32"))]
fn random() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(macroquad::miniquad::date::now().to_bits());
    h.finish()
}

/// Name and server address, kept in multiplayer.json.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Profile {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub host: String,
    /// SOLO > DOGFIGHT; an empty map is the first one
    #[serde(default = "three")]
    pub bots: usize,
    #[serde(default)]
    pub level: u8,
    #[serde(default)]
    pub map: String,
    /// SOLO > MINI GAMES: the arena; an empty one is the first one
    #[serde(default)]
    pub mini: String,
    /// SOLO > KAMIKAZE FRONT
    #[serde(default = "eleven")]
    pub front_bots: usize,
    #[serde(default)]
    pub front: String,
    /// aircraft for Dogfight and Kamikaze, and the guns
    #[serde(default)]
    pub loadouts: crate::loadout::Loadouts,
}

fn three() -> usize {
    3
}
fn eleven() -> usize {
    11
}

impl Profile {
    pub fn load() -> Profile {
        let new = Profile { name: String::new(), host: String::new(), bots: 3, level: 0, map: String::new(), mini: String::new(), front_bots: 11, front: String::new(), loadouts: Default::default() };
        let mut p = crate::saves::settings("multiplayer.json", &new, |_| ()).unwrap_or(new);
        (p.bots, p.level) = (p.bots.clamp(1, 7), p.level.min(MIXED));
        p.front_bots = p.front_bots.clamp(3, 23);
        p.map = p.arena().into();
        p.loadouts = p.loadouts.clamped();
        p.name = clean_text(&p.name, MAX_NAME);
        p.host = clean_text(&p.host, 100);
        if p.host.is_empty() {
            p.host = DEFAULT_HOST.into();
        }
        if p.name.is_empty() {
            p.name = format!("PILOT-{:04}", random() % 10_000);
            p.save();
        }
        p
    }

    /// The maps one can have a dogfight on.
    fn arenas() -> Vec<&'static str> {
        crate::local::MAPS.into_iter().filter(|m| crate::local::allowed(m, 3)).collect()
    }

    pub fn arena(&self) -> &'static str {
        let maps = Self::arenas();
        maps.iter().find(|m| **m == crate::local::name_now(&self.map)).copied().unwrap_or(maps[0])
    }

    pub fn place(&self) -> &'static minigames::Arena {
        minigames::rules::arena::named(&self.mini).unwrap_or(minigames::of_game(0, 0))
    }

    /// The menu SOLO > DOGFIGHT.
    pub fn solo_rows(&self) -> Vec<String> {
        vec![
            "START THE DOGFIGHT".into(),
            format!("BOTS            {}", self.bots),
            format!("LEVEL           {}", LEVELS[self.level as usize]),
            format!("MAP             {}", crate::pretty_world(self.arena())),
            format!("LOADOUT         {}", self.loadouts.summary()),
        ]
    }

    /// Another value for one of its rows.
    pub fn solo_turn(&mut self, row: usize, dir: i32) {
        let step = |i: usize, n: usize| (i as i32 + dir).rem_euclid(n as i32) as usize;
        let maps = Self::arenas();
        match row {
            1 => self.bots = 1 + step(self.bots - 1, 7),
            2 => self.level = step(self.level as usize, LEVELS.len()) as u8,
            3 => self.map = maps[step(maps.iter().position(|m| *m == self.arena()).unwrap_or(0), maps.len())].into(),
            _ => return,
        }
        self.save();
    }

    fn fronts() -> Vec<&'static str> {
        crate::local::MAPS.into_iter().filter(|m| crate::local::allowed(m, FRONT)).collect()
    }

    pub fn front_map(&self) -> &'static str {
        let maps = Self::fronts();
        maps.iter().find(|m| **m == crate::local::name_now(&self.front)).copied().unwrap_or(maps[0])
    }

    /// The menu SOLO > KAMIKAZE FRONT.
    pub fn front_rows(&self) -> Vec<String> {
        vec![
            "GO TO THE FRONT".into(),
            format!("PILOTS          {} AGAINST {}", self.front_bots.div_ceil(2), self.front_bots.div_ceil(2)),
            format!("LEVEL           {}", LEVELS[self.level as usize]),
            format!("MAP             {}", crate::pretty_world(self.front_map())),
        ]
    }

    pub fn front_turn(&mut self, row: usize, dir: i32) {
        let step = |i: usize, n: usize| (i as i32 + dir).rem_euclid(n as i32) as usize;
        let maps = Self::fronts();
        match row {
            1 => self.front_bots = 3 + 2 * step((self.front_bots - 3) / 2, 11),
            2 => self.level = step(self.level as usize, LEVELS.len()) as u8,
            3 => self.front = maps[step(maps.iter().position(|m| *m == self.front_map()).unwrap_or(0), maps.len())].into(),
            _ => return,
        }
        self.save();
    }

    pub fn save(&self) {
        if crate::light::benching() {
            return;
        }
        if let Ok(js) = serde_json::to_string(self) {
            crate::saves::write("multiplayer.json", js);
        }
    }

    /// environment first (per mode, then for all), then the saved address
    #[cfg(not(target_arch = "wasm32"))]
    pub fn host_for(&self, mode: u8) -> String {
        crate::hook::var(&format!("BOSCO_MP_HOST_{}", mode_name(mode))).or_else(|_| crate::hook::var("BOSCO_MP_HOST")).unwrap_or_else(|_| self.host.clone())
    }

    /// the saved address (defaults to `DEFAULT_HOST`), or the page's server if
    /// cleared, and also over HTTPS: port 80 has no secure connection, and no
    /// other kind is allowed there
    #[cfg(target_arch = "wasm32")]
    pub fn host_for(&self, _mode: u8) -> String {
        let h = self.host.trim();
        if h.is_empty() || h == DEFAULT_HOST && crate::platform::page_https() {
            crate::platform::page_host()
        } else {
            h.to_string()
        }
    }

    /// typed in the menu; nothing, or what stood there already, keeps the default
    pub fn set_host(&mut self, t: String) {
        if t.is_empty() || t == self.shown_host() && self.host == DEFAULT_HOST {
            self.host = DEFAULT_HOST.into();
        } else if cfg!(target_arch = "wasm32") && t == DEFAULT_HOST {
            // there the default means the page's server, so spell this one differently
            self.host = t.trim_end_matches(":80").into();
        } else {
            self.host = t;
        }
    }

    /// for the menu
    pub fn shown_host(&self) -> String {
        #[cfg(target_arch = "wasm32")]
        return self.host_for(0);
        #[cfg(not(target_arch = "wasm32"))]
        self.host.clone()
    }
}

pub enum Ev {
    /// connected; the first message must be HELLO
    Open,
    /// received at (`clock`), one protocol message
    Msg(f64, Vec<u8>),
    /// why; the link tries again by itself
    Down(String),
}

/// `Link::open(host, mode)`, `send(message)`, `recv() -> Option<Ev>`; closed
/// when dropped. None of them ever waits.
#[cfg(not(target_arch = "wasm32"))]
mod link {
    use super::*;
    use std::io::{self, Read, Write};
    use std::net::{Shutdown, TcpStream, ToSocketAddrs};
    use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    pub struct Link {
        tx: Sender<Vec<u8>>,
        rx: Receiver<Ev>,
    }

    impl Link {
        pub fn open(host: &str, mode: u8) -> Link {
            let (tx, out) = channel();
            let (ev, rx) = channel();
            let host = host.to_string();
            std::thread::spawn(move || run(&host, mode, &out, &ev));
            Link { tx, rx }
        }

        pub fn send(&self, m: Vec<u8>) {
            let _ = self.tx.send(m);
        }

        pub fn recv(&self) -> Option<Ev> {
            self.rx.try_recv().ok()
        }
    }

    /// Shared by the two threads of a connection.
    #[derive(Default)]
    struct Shared {
        why: Option<String>,
        pong: Option<Vec<u8>>,
        /// the other side speaks our protocol
        good: bool,
    }

    fn run(host: &str, mode: u8, out: &Receiver<Vec<u8>>, ev: &Sender<Ev>) {
        let (addr, host_hdr) = parse_host(host);
        let secure = host.trim().starts_with("wss:") || host.trim().starts_with("https:");
        // port 80 or a URL: probably a web server passing WebSockets on.
        // Otherwise the plain protocol first, then the two in turn.
        let only_ws = addr.ends_with(":80") || host.contains("://");
        let mut ws = only_ws;
        let mut wait = 0.5;
        loop {
            let sh = Arc::new(Mutex::new(Shared::default()));
            let begin = clock();
            let r = if secure { Err(io::Error::other("ONLY THE BROWSER VERSION CAN USE WSS / HTTPS")) } else { connect(&addr, &host_hdr, mode, ws) };
            let why = match r {
                Err(e) if e.kind() == io::ErrorKind::Other => e.to_string(),
                Err(_) => "CAN'T REACH THE SERVER".to_string(),
                Ok((s, rest)) => {
                    let Ok(s2) = s.try_clone() else { continue };
                    if ev.send(Ev::Open).is_err() {
                        return;
                    }
                    let (sh2, ev2) = (sh.clone(), ev.clone());
                    let reader = std::thread::spawn(move || {
                        let why = read(s2, rest, ws, &sh2, &ev2).err().map_or("CONNECTION LOST".to_string(), |e| e.to_string());
                        sh2.lock().unwrap().why = Some(why);
                    });
                    let gone = write(&s, out, ws, &sh);
                    let _ = s.shutdown(Shutdown::Both);
                    let _ = reader.join();
                    if gone {
                        return;
                    }
                    "CONNECTION LOST".to_string()
                }
            };
            if ev.send(Ev::Down(why)).is_err() {
                return;
            }
            if sh.lock().unwrap().good {
                wait = if clock() - begin > 10.0 { 0.5 } else { (wait * 2.0f64).min(10.0) };
            } else {
                ws = only_ws || !ws;
                wait = (wait * 1.5f64).min(5.0);
            }
            // messages for the lost connection are thrown away meanwhile
            let until = clock() + wait;
            while clock() < until {
                if let Err(RecvTimeoutError::Disconnected) = out.recv_timeout(Duration::from_millis(100)) {
                    return;
                }
            }
        }
    }

    fn connect(addr: &str, host_hdr: &str, mode: u8, ws: bool) -> io::Result<(TcpStream, Vec<u8>)> {
        let mut last = io::Error::from(io::ErrorKind::NotFound);
        let mut found = None;
        for a in addr.to_socket_addrs()? {
            match TcpStream::connect_timeout(&a, Duration::from_secs(4)) {
                Ok(s) => {
                    found = Some(s);
                    break;
                }
                Err(e) => last = e,
            }
        }
        let Some(mut s) = found else { return Err(last) };
        s.set_nodelay(true)?;
        s.set_write_timeout(Some(Duration::from_secs(5)))?;
        s.set_read_timeout(Some(Duration::from_secs(5)))?;
        if !ws {
            s.write_all(&TCP_MAGIC)?;
            return Ok((s, Vec::new()));
        }
        s.write_all(
            format!(
                "GET /ws?mode={} HTTP/1.1\r\nHost: {host_hdr}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: {}A==\r\n\r\n",
                mode_name(mode),
                // with the A 22 base64 characters: 16 bytes
                format!("{:016x}{:05x}", random(), random() & 0xf_ffff)
            )
            .as_bytes(),
        )?;
        let mut buf = Vec::new();
        let end = loop {
            if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break i + 4;
            }
            let mut b = [0; 1024];
            let n = s.read(&mut b)?;
            if n == 0 || buf.len() > 8192 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            buf.extend(&b[..n]);
        };
        let rest = buf.split_off(end);
        if !buf.starts_with(b"HTTP/1.1 101") {
            return Err(io::Error::other("NO GAME SERVER THERE, OR AN OLD VERSION OF IT"));
        }
        Ok((s, rest))
    }

    fn take(s: &mut TcpStream, buf: &mut Vec<u8>, n: usize) -> io::Result<Vec<u8>> {
        while buf.len() < n {
            let mut b = [0; 4096];
            match s.read(&mut b) {
                Ok(0) => return Err(io::Error::other("CONNECTION LOST")),
                Ok(k) => buf.extend(&b[..k]),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return Err(io::Error::other("CONNECTION LOST")),
            }
        }
        let rest = buf.split_off(n);
        Ok(std::mem::replace(buf, rest))
    }

    fn read(mut s: TcpStream, mut buf: Vec<u8>, ws: bool, sh: &Mutex<Shared>, ev: &Sender<Ev>) -> io::Result<()> {
        let strange = || io::Error::other("NO GAME SERVER THERE, OR AN OLD VERSION OF IT");
        let mut first = true;
        let mut part = Vec::new();
        loop {
            let h = take(&mut s, &mut buf, 2)?;
            let m = if ws {
                let n = match h[1] & 127 {
                    127 => return Err(strange()),
                    126 => {
                        let l = take(&mut s, &mut buf, 2)?;
                        u16::from_be_bytes([l[0], l[1]]) as usize
                    }
                    n => n as usize,
                };
                if h[1] & 0x80 != 0 || n + part.len() > MAX_S2C {
                    return Err(strange());
                }
                let data = take(&mut s, &mut buf, n)?;
                match h[0] & 15 {
                    0 | 2 => part.extend(data),
                    8 => return Ok(()),
                    9 => {
                        sh.lock().unwrap().pong = Some(data);
                        continue;
                    }
                    _ => continue,
                }
                if h[0] & 0x80 == 0 {
                    continue;
                }
                std::mem::take(&mut part)
            } else {
                let n = u16::from_le_bytes([h[0], h[1]]) as usize;
                if n > MAX_S2C {
                    return Err(strange());
                }
                take(&mut s, &mut buf, n)?
            };
            if std::mem::take(&mut first) {
                if !matches!(m.first(), Some(0x81 | 0x82)) {
                    return Err(strange());
                }
                sh.lock().unwrap().good = true;
                // the server says something every 2 s
                let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
            }
            if ev.send(Ev::Msg(clock(), m)).is_err() {
                return Ok(());
            }
        }
    }

    /// Until the connection ends; true when the game dropped the `Link`.
    fn write(mut s: &TcpStream, out: &Receiver<Vec<u8>>, ws: bool, sh: &Mutex<Shared>) -> bool {
        let mut hello = false;
        let mut last = clock();
        let mut mask = random() | 1;
        let mut buf = Vec::new();
        let mut put = |buf: &mut Vec<u8>, op: u8, m: &[u8]| {
            if !ws {
                buf.extend((m.len() as u16).to_le_bytes());
                buf.extend(m);
                return;
            }
            buf.push(0x80 | op);
            if m.len() < 126 {
                buf.push(0x80 | m.len() as u8);
            } else {
                buf.push(0x80 | 126);
                buf.extend((m.len() as u16).to_be_bytes());
            }
            mask ^= mask << 13;
            mask ^= mask >> 7;
            mask ^= mask << 17;
            let k = (mask as u32).to_le_bytes();
            buf.extend(k);
            buf.extend(m.iter().enumerate().map(|(i, b)| b ^ k[i % 4]));
        };
        loop {
            buf.clear();
            let mut msgs = Vec::new();
            match out.recv_timeout(Duration::from_millis(100)) {
                Ok(m) => msgs.push(m),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return true,
            }
            msgs.extend(out.try_iter());
            // of poses that piled up only the newest matters
            let newest = msgs.iter().rposition(|m| m[0] == 2);
            for (i, m) in msgs.iter().enumerate() {
                // leftovers of an earlier connection
                hello |= m[0] == 1;
                if hello && (m[0] != 2 || Some(i) == newest) {
                    put(&mut buf, 2, m);
                }
            }
            {
                let mut sh = sh.lock().unwrap();
                if sh.why.is_some() {
                    return false;
                }
                if let Some(p) = sh.pong.take().filter(|p| p.len() < 126) {
                    put(&mut buf, 10, &p);
                }
            }
            // the game may be busy loading a map
            if hello && buf.is_empty() && clock() - last > 5.0 {
                put(&mut buf, 2, &[0]);
            }
            if !buf.is_empty() {
                last = clock();
                if s.write_all(&buf).is_err() {
                    return false;
                }
            }
        }
    }
}

/// Where a browser finds a server's WebSocket. Without a scheme or a telling
/// port it takes the page's scheme; platform.js makes it secure on https pages.
#[cfg(any(target_arch = "wasm32", test))]
fn ws_url(host: &str, mode: &str) -> String {
    let h = host.trim().trim_end_matches('/');
    let scheme = match h {
        "" => "",
        _ if h.contains("://") => "",
        _ if h.ends_with(":80") => "ws://",
        _ if h.ends_with(":443") => "wss://",
        _ => "//",
    };
    format!("{scheme}{h}/ws?mode={mode}")
}

/// A WebSocket to `/ws` of the page's own server, or of the one typed in.
#[cfg(target_arch = "wasm32")]
mod link {
    use super::*;
    use crate::platform::{Link as Ws, LinkEvent};
    use ::std::cell::Cell;

    pub struct Link {
        ws: Ws,
        /// this connection has had its HELLO; the server wants nothing before
        greeted: Cell<bool>,
    }

    impl Link {
        pub fn open(host: &str, mode: u8) -> Link {
            let url = ws_url(host, mode_name(mode));
            Link { ws: Ws::open(&url), greeted: Cell::new(false) }
        }

        pub fn send(&self, m: Vec<u8>) {
            if self.greeted.get() || m.first() == Some(&1) {
                self.greeted.set(true);
                self.ws.send(&m);
            }
        }

        pub fn recv(&self) -> Option<Ev> {
            Some(match self.ws.recv()? {
                LinkEvent::Open => {
                    self.greeted.set(false);
                    Ev::Open
                }
                LinkEvent::Msg(at, m) => Ev::Msg(at, m),
                LinkEvent::Down(why) => {
                    self.greeted.set(false);
                    Ev::Down(why.into())
                }
            })
        }
    }
}
use link::Link;

/// A server somewhere, or the one in this program.
enum Line {
    Net(Link),
    Solo(crate::local::Local),
}

impl Line {
    fn send(&self, m: Vec<u8>) {
        match self {
            Line::Net(l) => l.send(m),
            Line::Solo(l) => l.send(&m),
        }
    }
    fn recv(&self) -> Option<Ev> {
        match self {
            Line::Net(l) => l.recv(),
            Line::Solo(l) => l.recv(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub pos: Vec3,
    pub rot: Quat,
    pub vel: Vec3,
    pub rpm: f32,
    /// roll, pitch, yaw stick
    pub ctl: Vec3,
    pub flags: u8,
    pub jump: u8,
}

/// Poses with the local time they belong to.
#[derive(Default)]
pub struct Track(VecDeque<(f64, Pose)>);

impl Track {
    pub fn push(&mut self, t: f64, p: Pose) {
        if self.0.back().is_some_and(|b| b.0 >= t) {
            return;
        }
        self.0.push_back((t, p));
        if self.0.len() > 64 {
            self.0.pop_front();
        }
    }

    /// Where it was at `t`: a curve through the poses around it, after the
    /// last one a short way straight on.
    pub fn at(&mut self, t: f64) -> Option<Pose> {
        while self.0.len() > 2 && self.0[1].0 < t - 0.5 {
            self.0.pop_front();
        }
        let i = self.0.iter().rposition(|s| s.0 <= t);
        let (ta, a) = self.0[i.unwrap_or(0).min(self.0.len().checked_sub(1)?)];
        let Some(i) = i else { return Some(a) };
        let Some(&(tb, b)) = self.0.get(i + 1) else {
            let still = a.flags & (F_ON_PAD | F_FINISHED) != 0;
            let dt = if still { 0.0 } else { (t - ta).min(EXTRAPOLATE) as f32 };
            return Some(Pose { pos: a.pos + a.vel * dt, ..a });
        };
        if a.jump != b.jump {
            return Some(a);
        }
        // parked aircraft send rarely: it started moving just before `b`
        let ta = if a.vel.length_squared() < 0.25 { ta.max(tb - 2.0 * SEND_DT) } else { ta };
        let (dt, u) = ((tb - ta) as f32, ((t - ta) / (tb - ta)).clamp(0.0, 1.0) as f32);
        let (u2, u3) = (u * u, u * u * u);
        let pos = a.pos * (2.0 * u3 - 3.0 * u2 + 1.0)
            + a.vel * (dt * (u3 - 2.0 * u2 + u))
            + b.pos * (3.0 * u2 - 2.0 * u3)
            + b.vel * (dt * (u3 - u2));
        // where speed and distance disagree (a bounce), the curve would overshoot
        let line = a.pos.lerp(b.pos, u);
        let off = pos - line;
        let pos = line + off.clamp_length_max(0.25 * (b.pos - a.pos).length() + 0.02);
        Some(Pose {
            pos,
            rot: a.rot.slerp(b.rot, u).normalize(),
            vel: a.vel.lerp(b.vel, u),
            rpm: a.rpm + (b.rpm - a.rpm) * u,
            ctl: a.ctl.lerp(b.ctl, u),
            ..a
        })
    }
}

pub struct Peer {
    pub name: String,
    pub class: usize,
    pub build: DroneBuild,
    pub tilt: usize,
    pub arms: Arms,
    pub ping: u16,
    track: Track,
    /// how far behind it is shown, s
    delay: f64,
    /// highest age of recent poses on arrival, s
    age: f64,
    heard: f64,
    /// what is drawn this frame; None until its first pose on this map
    pub now: Option<Pose>,
    /// propeller angle
    spin: f32,
}

impl Peer {
    fn new(name: String, craft: Craft, arms: Arms) -> Peer {
        let mut p = Peer {
            name: String::new(),
            class: 0,
            build: DroneBuild::default(),
            tilt: 0,
            arms,
            ping: 0,
            track: Track::default(),
            delay: 0.12,
            age: 0.05,
            heard: 0.0,
            now: None,
            spin: 0.0,
        };
        p.set(name, craft, arms);
        p
    }

    fn set(&mut self, name: String, craft: Craft, arms: Arms) {
        self.arms = arms;
        let c = craft_in(craft).map(usize::from);
        self.name = clean_text(&name, MAX_NAME);
        self.class = c[0].min(DRONE_SPECS.len() - 1);
        self.build = DroneBuild {
            frame_style: c[1],
            frame_col: c[2],
            accent_col: c[3],
            prop_style: c[4],
            prop_col: c[5],
            led_col: c[6],
            cam_mount: c[7],
            motor_kv: c[8],
            batt_spec: c[9],
            other_cam: None,
        }
        .clamped();
        self.tilt = c[10].min(CAM_TILTS.len() - 1);
    }

    fn step(&mut self, now: f64, dt: f32) {
        // enough to have a later pose at hand most of the time
        let want = (self.age + SEND_DT + 0.01).clamp(0.05, 0.4);
        self.age = (self.age - 0.01 * dt as f64).max(0.0);
        self.delay += (want - self.delay).clamp(-0.02 * dt as f64, 0.2 * dt as f64);
        self.now = self.track.at(now - self.delay);
        if let Some(p) = &self.now {
            // like Drone::update
            self.spin = (self.spin + p.rpm * RPM_FULL / 60.0 * 4.0 * dt) % (1000.0 * std::f32::consts::TAU);
        }
    }

    /// What to draw of it: nothing while it waits on the pad in the very
    /// place we do.
    fn beside(&self, me: Vec3) -> Option<Pose> {
        self.now.filter(|p| p.flags & F_ON_PAD == 0 || p.pos.distance(me) > 0.5)
    }

    fn lost(&self, now: f64) -> bool {
        now - self.heard > 2.5
    }
}

pub fn craft_of(class: usize, b: &DroneBuild, tilt: usize) -> Craft {
    craft_out([class, b.frame_style, b.frame_col, b.accent_col, b.prop_style, b.prop_col, b.led_col, b.cam_mount, b.motor_kv, b.batt_spec, tilt].map(|v| v as u8))
}

/// The two meshes of another pilot's aircraft, in body space. The only place
/// to change when aircraft get other models.
fn peer_body_mesh(class: usize, build: DroneBuild, tilt_deg: f32) -> Mesh {
    airframe::far_body_mesh(class, build, tilt_deg).unwrap_or_else(|| build_quad_mesh_custom(build, tilt_deg))
}
fn peer_props_mesh(class: usize, spin: f32, rpm: f32, build: DroneBuild) -> Mesh {
    airframe::far_props_mesh(class, spin, rpm, build).unwrap_or_else(|| build_props_custom(spin, rpm, build))
}

/// server clock minus `clock()`, in ms
#[derive(Default)]
struct Sync {
    offset: f64,
    /// round trip, offset
    samples: VecDeque<(f64, f64)>,
    rtt: f64,
}

impl Sync {
    /// sent and received on our clock (s), answered at `server` (ms)
    fn add(&mut self, sent: f64, got: f64, server: u32) {
        let rtt = (got - sent) * 1000.0;
        // unwrap the server's 32 bits around what we expect
        let guess = got * 1000.0 + self.offset;
        let server = guess + (server as i64 - guess as i64) as u32 as i32 as f64 + rtt / 2.0;
        self.samples.push_back((rtt, server - got * 1000.0));
        if self.samples.len() > 10 {
            self.samples.pop_front();
        }
        self.rtt = if self.rtt == 0.0 { rtt } else { self.rtt * 0.7 + rtt * 0.3 };
        // the quickest answer had the least jitter in it
        let best = self.samples.iter().fold((f64::MAX, 0.0), |a, b| if b.0 < a.0 { *b } else { a });
        let d = best.1 - self.offset;
        self.offset += if d.abs() > 50.0 || self.samples.len() < 4 { d } else { d * 0.2 };
    }

    fn server(&self, t: f64) -> u32 {
        (t * 1000.0 + self.offset) as i64 as u32
    }

    /// our time of a moment on the server's clock
    fn local(&self, server: u32, now: f64) -> f64 {
        now + server.wrapping_sub(self.server(now)) as i32 as f64 / 1000.0
    }
}

pub struct Vote {
    pub current: String,
    pub candidates: [String; 3],
    pub votes: [u8; 3],
    pub online: u8,
    pub needed: u8,
}

pub struct RemoteBlast {
    /// from before we came: no fireworks
    pub old: bool,
    pub pos: Vec3,
    /// how its pilot wants it to look
    pub look: boom::Style,
    mask: u32,
}

/// What the server made of the own blast.
fn worth(mask: u32, pilots: u8, why: u8) -> (String, Color) {
    let n = mask.count_ones();
    let some = |n: u32, one: &str, more: &str| match n {
        0 => None,
        1 => Some(format!("1 {one}")),
        n => Some(format!("{n} {more}")),
    };
    let what: Vec<String> = [some(pilots as u32, "PILOT", "PILOTS"), some(n, "TARGET", "TARGETS")].into_iter().flatten().collect();
    match why {
        B_ROUND_OVER => ("THE ROUND IS OVER".into(), GREY),
        B_NOT_COUNTED | B_NOT_THERE => ("NOT COUNTED BY THE SERVER".into(), GREY),
        _ if what.is_empty() => ("NOTHING HIT".into(), GREY),
        _ => (format!("+{}   {}", n + 3 * pilots as u32, what.join(", ")), GREEN),
    }
}

/// A gate was passed. The server adds the penalty to its own clock, and what it
/// makes of it is what everybody sees.
pub fn gate_of(d: &Drone, round: u8, gates: usize, t: u32) -> C2S {
    C2S::Gate { round, n: d.next.min(255) as u8, total: gates.min(255) as u8, t, penalty: d.fined }
}

/// What is told about an aircraft.
pub fn state_of(d: &Drone, t: u32, epoch: u8, flags: u8, jump: u8, ctl: [f32; 3]) -> State {
    let on = |b: bool, f: u8| if b { f } else { 0 };
    State {
        t,
        epoch,
        flags: flags
            | on(d.armed, F_ARMED)
            | on(d.crash_t > 0.0, F_CRASHED)
            | on(d.finished, F_FINISHED)
            | on(d.on_pad, F_ON_PAD)
            | on(d.damaged, F_DAMAGED),
        jump,
        gate: d.next.min(255) as u8,
        pos: d.pos.into(),
        rot: d.rot.into(),
        vel: d.vel.into(),
        rpm: d.rpm / RPM_FULL,
        ctl,
    }
}

pub struct NetClient {
    link: Option<Line>,
    pub mode: u8,
    pub host: String,
    key: u64,
    name: String,
    craft: Craft,
    /// the guns wanted, and the one the server gave us; None if it knows only one
    arms: Arms,
    gun: Option<u8>,
    told: (String, Craft, Arms),
    told_at: f64,
    /// 0 until the server let us in
    pub id: u16,
    pub status: String,
    refused: Option<String>,
    sync: Sync,
    ping_at: f64,
    pings: u32,
    pub peers: BTreeMap<u16, Peer>,
    pub vote: Option<Vote>,
    pub my_vote: Option<usize>,
    pub epoch: u8,
    since: u32,
    /// epoch and map this game has loaded
    loaded: Option<(u8, String)>,
    /// blasts the loaded map already shows
    shown: std::collections::HashSet<[u32; 3]>,
    /// `id` that outlasts a lost connection
    seat: u16,
    /// round, phase, at
    race: (u8, u8, u32),
    my_round: Option<u8>,
    sent_gate: usize,
    /// what was told of it and when
    gate_told: Option<(f64, C2S)>,
    pub standings: Vec<Standing>,
    blasts: VecDeque<RemoteBlast>,
    hit_by: Option<u16>,
    log: VecDeque<(String, Color, f64)>,
    next_send: f64,
    last: Option<(f64, State)>,
    jump: u8,
    /// light crashes told of
    light_seen: u32,
    targets: Vec<f32>,
    /// Kamikaze: the vehicles off their rounds, at this time of the server;
    /// None from one that doesn't tell
    flights: Option<(u32, Vec<(u8, flee::Flight)>)>,
    /// Kamikaze: targets the server says are gone, and since when (our time)
    gone: Option<(f64, Vec<(u8, u16)>)>,
    /// own blasts it hasn't judged yet
    unjudged: u8,
    /// what the last one was worth, for a moment on the screen
    pub worth: Option<(String, Color, f64)>,
    meshes: Vec<((usize, DroneBuild, usize), StaticMesh)>,
    // Dogfight: health and flags of everybody, the round's limits, and what
    // happened since the last frame
    vitals: Vec<(u16, u8, u8)>,
    rules: (u16, u32),
    pub fight: Vec<S2C>,
    /// when the poses on the screen were chosen
    shown_at: f64,
    /// the bots and their levels, and the player whose game flies them
    pub bots: Vec<(u16, u8)>,
    bot_host: u16,
    pub mini: Mini,
}

/// The mini games: which one is on, what it is worth so far, and what the
/// server told since the last frame.
#[derive(Default)]
pub struct Mini {
    /// None until the server has told
    pub game: Option<u8>,
    pub votes: Vec<u8>,
    pub my_vote: Option<u8>,
    pub scores: Vec<Tally>,
    pub news: Vec<S2C>,
    /// colour of everybody: that of the team, the pen or the ribbon
    pub tints: Vec<(u16, Color)>,
    /// FRONT: the field, and who is too far away for a name
    pub layout: Option<Layout>,
    pub far: Vec<u16>,
}

/// A map in the list of a vote.
pub fn ballot(map: &str) -> String {
    crate::pretty_world(map) + if crate::maps::gone(map).is_some() { " (NOT IN THE GAME)" } else { "" }
}

impl NetClient {
    pub fn connect(host: &str, mode: u8, name: &str, craft: Craft) -> NetClient {
        eprintln!("mp: connecting to {host} [{}]", mode_name(mode));
        Self::new(Line::Net(Link::open(host, mode)), parse_host(host).0, mode, name, craft)
    }

    /// Dogfight against bots, with the server in this program.
    pub fn solo(map: &str, bots: usize, level: u8, name: &str, craft: Craft) -> NetClient {
        eprintln!("mp: solo dogfight on {map}, {bots} bots, {}", LEVELS[level.min(MIXED) as usize]);
        Self::new(Line::Solo(crate::local::Local::new(map, bots, level, random())), "OFFLINE".into(), 3, name, craft)
    }

    /// The same for the mini games.
    pub fn solo_mini(at: &'static minigames::Arena, bots: usize, level: u8, name: &str, craft: Craft) -> NetClient {
        eprintln!("mp: solo mini game in {}, {bots} bots, {}", at.name, LEVELS[level.min(MIXED) as usize]);
        Self::new(Line::Solo(crate::local::Local::mini(at, bots, level, random())), "OFFLINE".into(), MINI, name, craft)
    }

    /// Every time the same.
    #[cfg(test)]
    pub fn solo_seed(at: &'static crate::minigames::rules::arena::Arena, bots: usize, level: u8, seed: u64) -> NetClient {
        Self::new(Line::Solo(crate::local::Local::mini(at, bots, level, seed)), "OFFLINE".into(), MINI, "ME", [5; 11])
    }

    /// FRONT against bots.
    pub fn solo_front(map: &str, bots: usize, level: u8, name: &str, craft: Craft) -> NetClient {
        eprintln!("mp: solo front on {map}, {bots} bots, {}", LEVELS[level.min(MIXED) as usize]);
        Self::new(Line::Solo(crate::local::Local::front(map, bots, level, random())), "OFFLINE".into(), FRONT, name, craft)
    }

    /// The server that is here has to know the ground of the map.
    pub fn give_land(&self, land: impl FnOnce() -> Option<crate::local::solid::Solid>) {
        if let (Some(Line::Solo(l)), FRONT, Some(v)) = (&self.link, self.mode, &self.vote) {
            if let Some(s) = land() {
                l.put_land(&v.current, s);
            }
        }
    }

    /// A Kamikaze room in this program.
    #[cfg(test)]
    pub fn solo_kamikaze(map: &str) -> NetClient {
        Self::new(Line::Solo(crate::local::Local::kamikaze(map)), "OFFLINE".into(), 2, "ME", [5; 11])
    }

    /// Another game on the server that is in this program.
    #[cfg(test)]
    pub fn beside(&self, name: &str) -> NetClient {
        Self::new(Line::Solo(self.server_here().beside()), "OFFLINE".into(), self.mode, name, self.craft)
    }

    #[cfg(test)]
    pub fn server_here(&self) -> &crate::local::Local {
        let Some(Line::Solo(l)) = &self.link else { panic!("no server here") };
        l
    }

    /// It can be paused, and nobody else is there.
    pub fn is_solo(&self) -> bool {
        matches!(self.link, Some(Line::Solo(_)))
    }

    /// Local time; in solo that of its server, which stands still in a pause.
    fn time(&self) -> f64 {
        match &self.link {
            Some(Line::Solo(l)) => l.ms() / 1000.0,
            _ => clock(),
        }
    }

    fn new(link: Line, host: String, mode: u8, name: &str, craft: Craft) -> NetClient {
        NetClient {
            link: Some(link),
            mode,
            host,
            key: random(),
            name: name.into(),
            craft,
            arms: [0; 2],
            gun: None,
            told: (name.into(), craft, [0; 2]),
            told_at: 0.0,
            id: 0,
            status: "CONNECTING...".into(),
            refused: None,
            sync: Sync::default(),
            ping_at: 0.0,
            pings: 0,
            peers: BTreeMap::new(),
            vote: None,
            my_vote: None,
            epoch: 0,
            since: 0,
            loaded: None,
            shown: Default::default(),
            seat: 0,
            race: (0, P_WAIT, 0),
            my_round: None,
            sent_gate: 0,
            gate_told: None,
            standings: Vec::new(),
            blasts: VecDeque::new(),
            hit_by: None,
            log: VecDeque::new(),
            next_send: 0.0,
            last: None,
            jump: 0,
            light_seen: 0,
            targets: Vec::new(),
            flights: None,
            gone: None,
            unjudged: 0,
            worth: None,
            meshes: Vec::new(),
            vitals: Vec::new(),
            rules: (0, 0),
            fight: Vec::new(),
            shown_at: 0.0,
            bots: Vec::new(),
            bot_host: 0,
            mini: Mini::default(),
        }
    }

    pub fn online(&self) -> bool {
        self.id != 0
    }

    pub fn ping_ms(&self) -> u32 {
        self.sync.rtt.round() as u32
    }

    fn send(&self, m: C2S) {
        if let Some(l) = self.link.as_ref().filter(|_| self.online()) {
            l.send(m.encode());
        }
    }

    pub fn name_of(&self, id: u16) -> &str {
        if id == self.id { &self.name } else { self.peers.get(&id).map_or("?", |p| &p.name) }
    }

    fn note(&mut self, s: String, col: Color) {
        eprintln!("mp: {s}");
        let now = self.time();
        self.log.push_back((s, col, now));
        if self.log.len() > 6 {
            self.log.pop_front();
        }
    }

    /// Once per frame, first thing: takes in what has arrived.
    pub fn poll(&mut self, dt: f32) {
        let solo = if let Some(Line::Solo(l)) = &self.link {
            l.advance(dt);
            true
        } else {
            false
        };
        while let Some(e) = self.link.as_ref().and_then(Line::recv) {
            match e {
                Ev::Open => {
                    self.told = (self.name.clone(), self.craft, self.arms);
                    let m = C2S::Hello { version: VERSION, mode: self.mode, key: self.key, name: self.name.clone(), craft: self.craft, caps: CAN_HOST | SEES_FLIGHTS, arms: self.arms };
                    self.link.as_ref().unwrap().send(m.encode());
                }
                Ev::Msg(t, m) => {
                    if let Some(m) = S2C::decode(&m) {
                        self.message(t, m);
                    }
                }
                Ev::Down(why) => {
                    if self.online() {
                        self.note("CONNECTION LOST, TRYING AGAIN".into(), AMBER);
                    }
                    self.id = 0;
                    self.bots.clear();
                    self.status = format!("{}, TRYING AGAIN", self.refused.take().unwrap_or(why));
                    self.peers.clear();
                }
            }
        }
        let now = self.time();
        if self.online() && !solo && now >= self.ping_at {
            // a few quick ones to set the clock
            self.pings += 1;
            self.ping_at = now + if self.pings < 6 { 0.15 } else { 1.0 };
            self.send(C2S::Ping { t: (now * 1000.0) as i64 as u32, rtt: self.ping_ms().min(9999) as u16 });
        }
        let me = (self.name.clone(), self.craft, self.arms);
        if self.told != me && now - self.told_at > 0.5 {
            self.send(C2S::Profile { name: me.0.clone(), craft: me.1, arms: me.2 });
            (self.told, self.told_at) = (me, now);
        }
        self.shown_at = now;
        for p in self.peers.values_mut() {
            p.step(now, dt);
        }
    }

    fn message(&mut self, t: f64, m: S2C) {
        match m {
            S2C::Welcome { mode, .. } if mode != self.mode => {
                eprintln!("mp: put into mode {mode}");
                self.status = format!("THIS SERVER HAS NO {} YET{}", mode_label(self.mode), if self.mode == FRONT { ", ONLY CLASSIC" } else { "" });
                self.link = None;
            }
            S2C::Welcome { id, now, mode, .. } => {
                (self.id, self.seat) = (id, id);
                self.status = "ONLINE".into();
                self.sync = Sync { offset: now as f64 - t * 1000.0, ..Sync::default() };
                (self.pings, self.ping_at) = (0, 0.0);
                (self.last, self.sent_gate, self.gate_told) = (None, 0, None);
                // the server has forgotten it too
                self.my_vote = None;
                self.peers.clear();
                self.standings.clear();
                self.blasts.clear();
                (self.gone, self.flights, self.unjudged, self.rules) = (None, None, 0, (0, 0));
                (self.bots, self.bot_host) = (Vec::new(), 0);
                self.gun = None;
                self.mini = Mini::default();
                if mode == MINI {
                    // it has no beginning and no end
                    self.race = (0, P_RUNNING, now);
                }
                eprintln!("mp: joined as {id}");
            }
            S2C::Reject { code, why } => {
                eprintln!("mp: refused: {why}");
                self.id = 0;
                self.peers.clear();
                self.status = clean_text(&why, 80);
                self.refused = Some(self.status.clone());
                if matches!(code, R_VERSION | R_REPLACED) {
                    self.link = None;
                }
            }
            S2C::Player { id, name, craft, arms } => {
                if id == self.id {
                    // the server may have added a number to the name
                    let gun = arms.map(|a| a[0]);
                    if self.mode == 3 && gun != self.gun {
                        eprintln!("mp: gun {}", proto::gun(gun.unwrap_or(0)).name);
                    }
                    self.gun = gun;
                    return;
                }
                let arms = arms.unwrap_or_default();
                if let Some(p) = self.peers.get_mut(&id) {
                    p.set(name, craft, arms);
                } else {
                    let p = Peer::new(name, craft, arms);
                    // the first ones were here before us
                    if self.pings > 3 {
                        self.note(format!("{} JOINED", p.name), GREY);
                    }
                    self.peers.insert(id, p);
                }
            }
            S2C::Left(id) => {
                if let Some(p) = self.peers.remove(&id) {
                    self.note(format!("{} LEFT", p.name), GREY);
                }
            }
            S2C::States { list, .. } => {
                for (id, s) in list {
                    let ours = self.sync.local(s.t, t);
                    let Some(p) = self.peers.get_mut(&id).filter(|_| s.epoch == self.epoch) else { continue };
                    p.heard = t;
                    p.age = p.age.max((t - ours).min(0.4));
                    p.track.push(
                        ours,
                        Pose {
                            pos: s.pos.into(),
                            rot: Quat::from_array(s.rot),
                            vel: s.vel.into(),
                            rpm: s.rpm,
                            ctl: s.ctl.into(),
                            flags: s.flags,
                            jump: s.jump,
                        },
                    );
                }
            }
            S2C::Map { epoch, since, current, candidates, votes, online, needed } => {
                if self.vote.as_ref().is_none_or(|v| v.candidates != candidates) {
                    self.my_vote = None;
                }
                if epoch != self.epoch {
                    for p in self.peers.values_mut() {
                        (p.track, p.now) = (Track::default(), None);
                    }
                    self.blasts.clear();
                    (self.gone, self.unjudged) = (None, 0);
                }
                (self.epoch, self.since) = (epoch, since);
                self.vote = Some(Vote { current, candidates, votes, online, needed });
            }
            S2C::Race { round, phase, at } => self.race = (round, phase, at),
            S2C::Standings { list, .. } => self.standings = list,
            S2C::Blast { id, old, pos, mask, look: [kind, size] } => {
                if id != self.id || old {
                    self.blasts.push_back(RemoteBlast { old, pos: pos.into(), look: boom::Style { kind, size }.known(), mask });
                }
            }
            S2C::Hit { victim, by } => {
                if victim == self.id {
                    self.hit_by = Some(by);
                }
                let s = format!("{} TOOK OUT {}", self.name_of(by), self.name_of(victim));
                self.note(s, if victim == self.id { Color::new(1.0, 0.45, 0.35, 1.0) } else { AMBER });
            }
            S2C::Chat { id, text } => {
                let s = format!("{}: {}", self.name_of(id), clean_text(&text, MAX_CHAT));
                self.note(s, WHITE);
            }
            S2C::Pong { t: sent, now } => {
                let ago = ((t * 1000.0) as i64 as u32).wrapping_sub(sent) as f64 / 1000.0;
                if ago < 30.0 {
                    self.sync.add(t - ago, t, now);
                }
            }
            S2C::Vitals(l) => self.vitals = l,
            S2C::Rules { kills, time } => self.rules = (kills, time),
            S2C::Bots { host, list } => {
                if host != self.bot_host {
                    eprintln!("mp: {} bots flown by {host}", list.len());
                }
                (self.bot_host, self.bots) = (host, list);
            }
            // nobody takes them out while the game is paused
            S2C::Shots(_) if self.fight.len() > 200 => {}
            S2C::Shots(_) => self.fight.push(m),
            S2C::Hurt { victim, hp, .. } => {
                if let Some(v) = self.vitals.iter_mut().find(|v| v.0 == victim) {
                    v.1 = hp;
                }
                self.fight.push(m);
            }
            S2C::Kill { victim, by, shot } => {
                let (v, b) = (self.name_of(victim), self.name_of(by));
                let s = match (by, shot) {
                    (0, _) => format!("{v} CRASHED"),
                    (_, true) => format!("{b} SHOT DOWN {v}"),
                    _ => format!("{b} MADE {v} CRASH"),
                };
                let col = if victim == self.id { Color::new(1.0, 0.45, 0.35, 1.0) } else if by == self.id { GREEN } else { AMBER };
                self.note(s, col);
                self.fight.push(m);
            }
            S2C::Game { game, votes } => {
                if self.mini.game != Some(game) {
                    self.mini = Mini { game: Some(game), ..Mini::default() };
                }
                self.mini.votes = votes;
            }
            S2C::Scores(l) => {
                self.mini.scores.clone_from(&l);
                self.tell(S2C::Scores(l));
            }
            S2C::Targets(l) => self.gone = Some((t, l)),
            S2C::Flights { t, list } => self.flights = Some((t, list.into_iter().map(|(i, f)| (i, flee::Flight::told(f))).collect())),
            S2C::Blasted { .. } if self.mode == FRONT => {
                self.unjudged = self.unjudged.saturating_sub(1);
                self.tell(m);
            }
            S2C::Blasted { mask, pilots, why } => {
                self.unjudged = self.unjudged.saturating_sub(1);
                self.worth = Some(worth(mask, pilots, why)).map(|(s, c)| (s, c, self.time()));
            }
            S2C::Layout(l) => self.mini.layout = Some(l),
            S2C::Ball(_) | S2C::Goats { .. } | S2C::Event { .. } | S2C::Things { .. } | S2C::Front { .. } | S2C::Go { .. } | S2C::Link { .. } | S2C::Down { .. } => self.tell(m),
            S2C::Pings(l) => {
                for (id, ms) in l {
                    if let Some(p) = self.peers.get_mut(&id) {
                        p.ping = ms;
                    }
                }
            }
        }
    }

    /// For the mini game; nobody takes it out in a pause or while a map loads.
    fn tell(&mut self, m: S2C) {
        if self.mini.news.len() > 300 {
            self.mini.news.drain(..100);
        }
        self.mini.news.push(m);
    }

    /// The server's map, while this game has another one loaded.
    pub fn map_to_load(&self) -> Option<&str> {
        let v = self.vote.as_ref().filter(|_| self.online())?;
        (!self.on_map()).then_some(&v.current)
    }

    /// The server let us in, and its map is loaded.
    pub fn is_ready(&self) -> bool {
        self.online() && self.on_map()
    }

    /// The clock of `start_in`, s.
    pub fn seconds(&self) -> f64 {
        self.time()
    }

    fn on_map(&self) -> bool {
        self.vote.as_ref().is_some_and(|v| self.loaded.as_ref().is_some_and(|l| (l.0, &l.1) == (self.epoch, &v.current)))
    }

    /// A world was set up, with these vehicles.
    pub fn loaded(&mut self, world: &str, targets: &[KamiTarget]) {
        self.loaded = Some((self.epoch, world.to_string()));
        self.targets = targets.iter().map(|t| t.phase).collect();
        self.last = None;
        self.unjudged = 0;
        self.shown.clear();
        // back on the pad anyway
        self.my_round = Some(self.race.0);
        (self.sent_gate, self.gate_told) = (0, None);
    }

    /// true once when a new race begins: back to the pad
    pub fn new_round(&mut self) -> bool {
        let new = matches!(self.mode, 0 | 3) && self.online() && self.on_map() && self.my_round != Some(self.race.0);
        if new {
            self.my_round = Some(self.race.0);
            (self.sent_gate, self.gate_told) = (0, None);
            self.standings.clear();
        }
        new
    }

    /// Racing: seconds until the start (negative after it); None while
    /// there is no start to wait for yet.
    pub fn start_in(&self) -> Option<f32> {
        matches!(self.race.1, P_COUNTDOWN | P_RUNNING).then(|| self.until(self.race.2))
    }

    /// Which place around the pad is ours in Kamikaze.
    pub fn seat(&self) -> u32 {
        self.seat as u32
    }

    /// The same, or the next one where nobody is.
    pub fn free_seat(&self, place: impl Fn(u32) -> Vec3) -> u32 {
        let free = |s: &u32| {
            let at = place(*s);
            self.peers.values().filter_map(|p| p.now).all(|p| (p.pos - at).with_y(0.0).length() > 5.0)
        };
        // (every second one first: who starts shall not hit who stands there)
        (0..12).map(|i| self.seat() + [0, 2, 4, 6, 8, 10, 1, 3, 5, 7, 9, 11][i]).find(free).unwrap_or(self.seat())
    }

    pub fn racing(&self) -> bool {
        self.mode == 0 && self.online()
    }

    /// Racing against others, from the countdown until this pilot has
    /// `finished` or the race is over: no time to stand still for a photo.
    pub fn in_race(&self, finished: bool) -> bool {
        let (round, phase, _) = self.race;
        self.racing() && !self.is_solo() && self.on_map() && match phase {
            P_COUNTDOWN => true,
            // (finished in the race before counts for nothing)
            P_RUNNING => !finished || self.my_round != Some(round),
            _ => false,
        }
    }

    /// Health (0..100) and flags in Dogfight.
    pub fn vital(&self, id: u16) -> (u8, u8) {
        self.vitals.iter().find(|v| v.0 == id).map_or((100, 0), |v| (v.1, v.2))
    }

    /// Dogfight: a round is on and hits count.
    pub fn fighting(&self) -> bool {
        self.mode == 3 && self.online() && self.race.1 == P_RUNNING
    }

    /// Between two rounds of a fight: the vote is open without TAB.
    pub fn voting(&self) -> bool {
        matches!(self.mode, 2 | 3 | FRONT) && self.online() && self.race.1 == P_RESULTS
    }

    /// The server's bots are flown in this game.
    pub fn hosting(&self) -> bool {
        self.mode >= 3 && self.online() && self.on_map() && self.bot_host == self.id
    }

    /// Level of a bot; None for people.
    pub fn level_of(&self, id: u16) -> Option<&'static str> {
        self.bots.iter().find(|b| b.0 == id).map(|b| LEVELS[b.1.min(MIXED) as usize])
    }

    /// (server clock, map epoch, round, phase)
    pub fn moment(&self) -> (u32, u8, u8, u8) {
        (self.sync.server(self.time()), self.epoch, self.race.0, self.race.1)
    }

    pub fn all_vitals(&self) -> &[(u16, u8, u8)] {
        &self.vitals
    }

    /// A state or a shot of a bot.
    pub fn send_bot(&self, id: u16, m: C2S) {
        self.send(C2S::Bot(id, Box::new(m)));
    }

    /// Server clock of the pose of a pilot that is on the screen.
    pub fn seen(&self, id: u16) -> u32 {
        self.peers.get(&id).map_or(0, |p| self.sync.server(self.shown_at - p.delay))
    }

    /// The gun of this life; the server decides about it.
    pub fn my_gun(&self) -> u8 {
        self.gun.unwrap_or(0)
    }

    pub fn my_tracers(&self) -> Color {
        crate::loadout::tracer_color(self.arms[1], true)
    }

    /// Beside the heat of the guns; nothing for who has always had the first one.
    pub fn gun_note(&self) -> Option<String> {
        let (now, next) = (proto::gun(self.my_gun()).name, proto::gun(self.arms[0]).name);
        match self.gun {
            _ if now == next => (self.my_gun() != 0).then(|| now.into()),
            None if self.online() => Some(format!("{now}  -  THIS SERVER HAS NO OTHER GUN")),
            _ => Some(format!("{now}  -  {next} AFTER THE NEXT RESPAWN")),
        }
    }

    /// One shot, whom it hit on this screen, and with how many pellets.
    pub fn fire(&self, from: Vec3, to: Vec3, victim: Option<u16>, pellets: u8) {
        let seen = victim.map_or(0, |v| self.seen(v));
        if self.on_map() {
            self.send(C2S::Fire(Shot { t: self.sync.server(self.time()), from: from.into(), to: to.into(), victim: victim.unwrap_or(0), seen, pellets }));
        }
    }

    /// `clock()`, or in solo that of its server.
    pub fn local(&self, server: u32) -> f64 {
        self.sync.local(server, self.time())
    }

    fn until(&self, at: u32) -> f32 {
        at.wrapping_sub(self.sync.server(self.time())) as i32 as f32 / 1000.0
    }

    /// A mini game is on and its arena loaded: which one.
    pub fn mini_game(&self) -> Option<u8> {
        self.mini.game.filter(|_| self.mode == MINI && self.online() && self.on_map())
    }

    /// The colour of somebody in the mini game.
    pub fn tint(&self, id: u16) -> Option<Color> {
        self.mini.tints.iter().find(|t| t.0 == id).map(|t| t.1)
    }

    /// People here, bots don't vote; the same sum as on the server.
    pub fn votes_needed(&self) -> usize {
        crate::local::needed_votes(self.peers.len() + 1 - self.bots.iter().filter(|b| self.peers.contains_key(&b.0)).count())
    }

    /// ms on the server's clock since this map began.
    pub fn map_ms(&self) -> i32 {
        self.moment().0.wrapping_sub(self.since) as i32
    }

    /// For another mini game; for the one that is on: none after all.
    pub fn vote_game(&mut self, game: u8) {
        self.mini.my_vote = Some(game).filter(|g| Some(*g) != self.mini.game);
        self.send(C2S::Vote(game));
    }

    /// On a server with the mini games: their menu page is the vote.
    pub fn votes_in_menu(&self) -> bool {
        self.mode == MINI && self.online() && !self.is_solo()
    }

    /// TAB is held: 1 to 5 vote for a game, 6 to 0 say something. What to
    /// tell the pilot.
    pub fn game_keys(&mut self) -> Option<String> {
        use KeyCode::*;
        for (k, t) in [Key6, Key7, Key8, Key9, Key0].into_iter().zip(QUICK_CHAT) {
            if is_key_pressed(k) {
                self.chat(t);
            }
        }
        let g = [Key1, Key2, Key3, Key4, Key5].into_iter().position(is_key_pressed)?;
        Some(self.vote_said(g))
    }

    /// Votes, and what to tell the pilot.
    pub fn vote_said(&mut self, g: usize) -> String {
        self.vote_game(g as u8);
        match self.mini.my_vote {
            Some(_) => format!("VOTED FOR {}", minigames::NAMES[g]),
            None => format!("STAYING WITH {}", minigames::NAMES[g]),
        }
    }

    /// A cut or a touch.
    pub fn send_mini(&self, m: C2S) {
        if self.on_map() {
            self.send(m);
        }
    }

    pub fn cast_vote(&mut self, choice: usize) {
        self.my_vote = Some(choice);
        self.send(C2S::Vote(choice as u8));
    }

    pub fn chat(&self, text: &str) {
        self.send(C2S::Chat(clean_text(text, MAX_CHAT)));
    }

    pub fn set_profile(&mut self, name: &str, craft: Craft, arms: Arms) {
        if self.name != name {
            self.name = name.into();
        }
        (self.craft, self.arms) = (craft, arms);
    }

    /// After the physics: reports the own aircraft at a fixed rate.
    pub fn send_state(&mut self, d: &Drone, gates: usize, flags: u8, ctl: [f32; 3]) {
        let now = self.time();
        if !self.online() || !self.on_map() || now < self.next_send {
            return;
        }
        self.next_send = (self.next_send + SEND_DT).max(now);
        // a light crash with QUICK is over within a frame, but the server has to
        // know why it is somewhere else now
        let fell = if d.light.all != std::mem::replace(&mut self.light_seen, d.light.all) && !d.real { F_CRASHED } else { 0 };
        let mut s = state_of(d, self.sync.server(now), self.epoch, flags | fell, self.jump, ctl);
        if let Some((at, l)) = &self.last {
            let dt = (now - at) as f32;
            let moved = d.pos.distance(l.pos.into());
            if moved > 2.0 + 2.0 * dt * d.vel.length().max(Vec3::from(l.vel).length()) {
                self.jump = self.jump.wrapping_add(1);
                s.jump = self.jump;
            }
            let same = moved < 1e-3 && d.rot.dot(Quat::from_array(l.rot)).abs() > 0.99999 && (s.flags, s.gate) == (l.flags, l.gate) && (s.rpm - l.rpm).abs() < 0.01;
            if same && now - at < IDLE_DT {
                return;
            }
        }
        self.last = Some((now, s));
        self.send(C2S::State(s));
        if let Some(m) = self.gate_to_tell(d, gates, s.t, now) {
            self.send(m);
        }
    }

    /// What the server has to know of the race: a gate just flown through.
    fn gate_to_tell(&mut self, d: &Drone, gates: usize, t: u32, now: f64) -> Option<C2S> {
        let (round, phase, _) = self.race;
        if self.mode != 0 || phase != P_RUNNING || self.my_round != Some(round) {
            return None;
        }
        if d.next > self.sent_gate {
            self.sent_gate = d.next;
            self.gate_told = Some((now, gate_of(d, round, gates, t)));
        } else {
            // the server drops one that came too close after another, as they
            // do when the line stood still: say it again until it counts
            let n = self.standings.iter().find(|s| s.id == self.id)?.n as usize;
            self.gate_told.as_mut().filter(|g| n < self.sent_gate && now - g.0 > 1.0)?.0 = now;
        }
        self.gate_told.as_ref().map(|g| g.1.clone())
    }

    /// Kamikaze: our own explosion. Vehicles it destroyed have just started
    /// their respawn time. `look`: as it was drawn here, never RANDOM.
    pub fn send_blast(&mut self, pos: Vec3, look: boom::Style, targets: &[KamiTarget]) {
        self.shown.insert(pos.to_array().map(f32::to_bits));
        if self.on_map() {
            let gone = |t: &KamiTarget| !t.alive && t.respawn_t == KAMIKAZE_TARGET_RESPAWN_S;
            let mask = targets.iter().take(TARGETS as usize).enumerate().fold(0, |m, (i, t)| m | (gone(t) as u32) << i);
            self.send(C2S::Blast { pos: pos.into(), mask, look: [look.kind, look.size] });
            self.unjudged = self.unjudged.saturating_add(1);
        }
    }

    /// The next explosion of somebody else to show, each only once: after a
    /// reconnect the server tells all of them again.
    pub fn next_blast(&mut self) -> Option<RemoteBlast> {
        if !self.on_map() {
            return None;
        }
        std::iter::from_fn(|| self.blasts.pop_front()).find(|b| self.shown.insert(b.pos.to_array().map(f32::to_bits)))
    }

    /// What the last blast was worth, while that is news.
    pub fn worth_now(&self) -> Option<&(String, Color, f64)> {
        self.worth.as_ref().filter(|w| self.mode == 2 && self.time() - w.2 < 2.6)
    }

    /// Name of the pilot whose blast caught us.
    pub fn take_hit(&mut self) -> Option<String> {
        self.hit_by.take().map(|id| self.name_of(id).to_string())
    }

    /// Everybody sees the vehicles in the same place: their rounds only depend
    /// on the server's clock, and where they flee to it tells.
    pub fn sync_targets(&mut self, targets: &mut [KamiTarget], terr: &Terrain, d: &Drone, dt: f32) {
        if !self.online() || self.targets.len() != targets.len() {
            return;
        }
        let now = self.time();
        match &self.flights {
            Some((t, list)) => flee::follow(targets, list, (now - self.local(*t)) as f32, dt),
            None => flee::step(targets, &flee::threats(self, d), now as f32, dt),
        }
        let t = -self.until(self.since) as f64;
        for (v, p0) in targets.iter_mut().zip(&self.targets) {
            let r = ((v.rx + v.rz) * 0.5).max(8.0);
            v.phase = (*p0 as f64 + (v.speed * v.dir / r) as f64 * t).rem_euclid(std::f64::consts::TAU) as f32;
            update_target_pose(v, terr);
        }
        if let Some((at, gone)) = self.gone.take_if(|_| self.unjudged == 0) {
            let ago = (now - at) as f32;
            for (i, t) in targets.iter_mut().enumerate() {
                let left = gone.iter().find(|g| g.0 as usize == i).map_or(0.0, |g| KAMIKAZE_TARGET_RESPAWN_S - g.1 as f32 / 1000.0 - ago);
                // (both clocks end at about the same time)
                if left > 0.3 || t.respawn_t > 0.3 {
                    (t.alive, t.respawn_t) = (left <= 0.0, left.max(0.0));
                }
            }
        }
    }

    // ---- drawing ----

    /// The other aircraft, larger than life and with a light above them, so
    /// that they can be seen from afar; inside the 3D pass.
    /// The aircraft nearest to `eye` and their radius, for their shadows.
    pub fn flyers(&self, eye: Vec3) -> Vec<(Vec3, f32)> {
        let mut all: Vec<(Vec3, f32)> = self
            .peers
            .values()
            .filter_map(|p| {
                let wide = if is_wing(p.class) { crate::wing::wing(p.class).span * 0.30 } else { 0.17 };
                p.now.map(|n| (n.pos, wide * DRONE_SPECS[p.class].vis_scale.max(1.0) * PEER_SCALE))
            })
            .collect();
        all.sort_by(|a, b| a.0.distance_squared(eye).total_cmp(&b.0.distance_squared(eye)));
        all.truncate(5);
        all
    }

    pub fn draw_peers(&mut self, eye: Vec3, me: Vec3, night: bool) {
        let mut fresh = 1;
        let pulse = 0.5 + 0.5 * (get_time() as f32 * 5.0).sin();
        let light = if self.mode == 2 { Color::new(1.0, 0.35, 0.15, 0.90) } else { Color::new(0.25, 0.92, 1.0, 0.90) };
        // the colour of the team in a mini game
        let light = |id: u16| self.tint(id).map_or(light, |c| Color { a: 0.90, ..c });
        for (id, n) in self.peers.iter().filter_map(|(&id, p)| Some((id, p.now?))) {
            draw_sphere(n.pos + Vec3::Y * (1.05 + pulse * 0.18), 0.24 + pulse * 0.08, None, light(id));
        }
        for p in self.peers.values() {
            let Some(pose) = p.beside(me) else { continue };
            let key = (p.class, p.build, p.tilt);
            if !self.meshes.iter().any(|m| m.0 == key) {
                // one new model per frame, so a full room doesn't stutter
                if fresh == 0 {
                    continue;
                }
                fresh -= 1;
                if self.meshes.len() >= 2 * 32 {
                    let peers = &self.peers;
                    self.meshes.retain(|m| peers.values().any(|p| m.0 == (p.class, p.build, p.tilt)));
                }
                self.meshes.push((key, StaticMesh::new(&peer_body_mesh(p.class, p.build, CAM_TILTS[p.tilt]))));
            }
            let body = &self.meshes.iter().find(|m| m.0 == key).unwrap().1;
            let scale = DRONE_SPECS[p.class].vis_scale.max(1.0) * PEER_SCALE;
            // drawn bigger than it flies, a parked plane would sink to its wings
            let belly = wing_model::half_size(p.class).map_or(0.0, |h| h.y);
            let up = Vec3::Y * belly * (scale / DRONE_SPECS[p.class].vis_scale - 1.0);
            let m = Mat4::from_scale_rotation_translation(Vec3::splat(scale), pose.rot, pose.pos + up);
            unsafe { get_internal_gl() }.quad_gl.push_model_matrix(m);
            body.draw();
            // propellers smaller than a pixel aren't worth building
            if pose.pos.distance(eye) < 120.0 * scale {
                draw_mesh(&peer_props_mesh(p.class, p.spin, pose.rpm, p.build));
                if night && p.build.led_col != 5 && !is_wing(p.class) {
                    let [r, g, b] = LED_COLORS[p.build.led_col];
                    for a in motor_angles(p.build.frame_style) {
                        draw_cube(vec3(a.sin() * QUAD_ARM * 1.13, 0.006, a.cos() * QUAD_ARM * 1.13), Vec3::splat(0.013), None, Color::new(r, g, b, 1.0));
                    }
                }
            }
            unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
        }
    }

    /// Name and distance above every aircraft, an arrow at the screen's edge
    /// for near ones out of view.
    /// With `taken` no name is written over these places or another name; the
    /// nearest pilots come first and the names get added to it.
    pub fn draw_tags(&self, view: Mat4, from: Vec3, me: Vec3, mut taken: Option<&mut Vec<Rect>>) {
        let (w, h) = (screen_width(), screen_height());
        let mut all: Vec<_> = self.peers.iter().filter_map(|(&id, p)| Some((id, p, p.beside(me)?))).collect();
        if taken.is_some() {
            all.sort_by(|a, b| a.2.pos.distance_squared(from).total_cmp(&b.2.pos.distance_squared(from)));
        }
        for (id, p, pose) in all.into_iter().filter(|a| !self.mini.far.contains(&a.0)) {
            let dist = pose.pos.distance(from);
            let a = (1.15 - dist / 700.0).clamp(0.0, 0.9);
            if a <= 0.0 {
                continue;
            }
            let col = if pose.flags & F_CRASHED != 0 { Color::new(1.0, 0.45, 0.35, a) } else if let Some(c) = self.tint(id) { let k = if self.mode == proto::FRONT { 0.5 } else { 0.7 }; Color::new(c.r * k + 1.0 - k, c.g * k + 1.0 - k, c.b * k + 1.0 - k, a) } else if self.level_of(id).is_some() { Color::new(1.0, 0.8, 0.45, a) } else { Color::new(0.55, 0.9, 1.0, a) };
            let c = view * (pose.pos + Vec3::Y * 1.6).extend(1.0);
            let (x, y) = (c.x / c.w.abs().max(1e-4), -c.y / c.w.abs().max(1e-4));
            if c.w > 0.0 && x.abs() < 1.0 && y.abs() < 1.0 {
                let (sx, sy) = ((x + 1.0) * 0.5 * w, (y + 1.0) * 0.5 * h - 8.0);
                let size = (20.0 - dist / 40.0).clamp(13.0, 20.0);
                let name = self.level_of(id).map_or(p.name.clone(), |l| format!("{} [{l}]", p.name));
                let text = if dist < 15.0 { name } else { format!("{name} {dist:.0}m") };
                let tw = measure_text(&text, None, size as u16, 1.0).width;
                let place = Rect::new(sx - tw * 0.5, sy - 6.0 - size * 0.75, tw, size * 0.8);
                if taken.as_ref().is_none_or(|t| !t.iter().any(|t| t.overlaps(&place))) {
                    hud_text(&text, sx - tw * 0.5, sy - 6.0, size, col);
                    if let Some(t) = &mut taken {
                        t.push(place);
                    }
                }
                draw_triangle(vec2(sx - 4.0, sy - 3.0), vec2(sx + 4.0, sy - 3.0), vec2(sx, sy + 2.0), col);
            } else if dist < 120.0 {
                let d = vec2(x * w, y * h).normalize_or(vec2(0.0, 1.0));
                let k = ((w * 0.5 - 24.0) / d.x.abs().max(1e-4)).min((h * 0.5 - 24.0) / d.y.abs().max(1e-4));
                let at = vec2(w, h) * 0.5 + d * k;
                let n = vec2(-d.y, d.x) * 6.0;
                draw_triangle(at + d * 9.0, at + n, at - n, Color::new(col.r, col.g, col.b, a * (1.0 - dist / 130.0)));
            }
        }
    }

    /// "3 PILOTS", and how many bots there are besides.
    pub fn pilots(&self) -> String {
        let bots = self.bots.iter().filter(|b| self.peers.contains_key(&b.0)).count();
        let n = self.peers.len() + 1 - bots;
        let s = |n: usize| if n == 1 { "" } else { "S" };
        // as it always was where there are no bots
        if bots == 0 { format!("{n} PILOTS") } else { format!("{n} PILOT{} + {bots} BOT{}", s(n), s(bots)) }
    }

    /// What the rotors of the others blow about.
    pub fn wakes(&self) -> impl Iterator<Item = aero::Wake> + '_ {
        let flying = |p: &Peer| p.now.filter(|n| n.flags & (F_CRASHED | F_ON_PAD) == 0);
        self.peers.values().filter_map(move |p| flying(p).and_then(|n| aero::Wake::of(p.class, n.pos, n.rot, n.vel, n.rpm)))
    }

    /// The same for the dust below them.
    pub fn sources(&self) -> impl Iterator<Item = downwash::Source> + '_ {
        self.peers.values().filter_map(|p| {
            let n = p.now.filter(|n| n.flags & (F_CRASHED | F_ON_PAD | F_FINISHED) == 0)?;
            Some(downwash::Source { pos: n.pos, up: n.rot * Vec3::Y, vel: n.vel, class: p.class, rpm: n.rpm })
        })
    }

    pub fn positions(&self) -> Vec<Vec3> {
        self.peers.values().filter_map(|p| p.now.map(|n| n.pos)).collect()
    }

    /// Order of the race (or points), and what was said and happened.
    pub fn draw_hud(&self, gates: usize) {
        let now = self.time();
        let sh = screen_height();
        let left = |a: f32| Color::new(1.0, 1.0, 1.0, a);
        for (i, (text, col, at)) in self.log.iter().rev().enumerate() {
            let a = (9.0 - (now - at) as f32).clamp(0.0, 1.0);
            if a > 0.0 {
                // not under the thumb
                let at = if touch::sticks() { touch::block_top() } else { vec2(16.0, sh - crate::scale::osd_to_ui(210.0) - 8.0) };
                if touch::sticks() && i > 3 {
                    break;
                }
                hud_text(text, at.x, at.y - i as f32 * 20.0, 16.0, Color::new(col.r, col.g, col.b, a));
            }
        }
        if !self.online() || self.mode == 1 || self.standings.is_empty() {
            return;
        }
        let me = self.standings.iter().position(|s| s.id == self.id);
        let title = match (self.mode, me) {
            (0, Some(i)) => format!("POSITION {}/{}", i + 1, self.standings.len()),
            (0, None) => "RACE".into(),
            (3, _) => "KILLS / DEATHS".into(),
            _ => "POINTS".into(),
        };
        // below the line of the server
        let mut y = crate::scale::list_top();
        hud_text(&title, 16.0, y, 20.0, GREEN);
        let first = self.standings[0];
        for (i, s) in self.standings.iter().enumerate() {
            // the first six and always oneself
            if i >= if touch::sticks() { 3 } else { 6 } && s.id != self.id {
                continue;
            }
            y += 19.0;
            let value = if self.mode == 2 {
                s.n.to_string()
            } else if self.mode == 3 {
                format!("{} / {}", s.n, s.time)
            } else if s.flags & 1 != 0 {
                format!("{:.2}", s.time as f32 / 1000.0)
            } else if s.n == first.n && i > 0 && s.n > 0 {
                format!("+{:.2}", s.time.saturating_sub(first.time) as f32 / 1000.0)
            } else {
                format!("{}/{gates}", s.n)
            };
            let col = if s.id == self.id { GREEN } else if self.level_of(s.id).is_some() { BOT } else { left(0.88) };
            hud_text(&format!("{:>2} {:<16} {value}", i + 1, self.name_of(s.id)), 16.0, y, 16.0, col);
        }
    }

    /// Below the countdown and on the results: what is being waited for.
    pub fn race_note(&self, finished: bool) -> Option<String> {
        if self.mode == 3 {
            let left = self.until(self.race.2).max(0.0).ceil();
            return Some(match self.race.1 {
                _ if !self.online() => "NO CONNECTION  -  THE GUNS WORK, WAITING FOR THE SERVER".into(),
                P_WAIT if self.peers.is_empty() => "WAITING FOR OTHER PILOTS  -  THE GUNS WORK".into(),
                P_WAIT => "WAITING FOR THE OTHERS TO LOAD THE MAP".into(),
                P_COUNTDOWN => format!("THE FIGHT STARTS IN {left:.0}"),
                P_RESULTS => format!("ROUND OVER  -  NEXT ONE IN {left:.0} s"),
                _ => {
                    let s = (self.rules.1 as f32 / 1000.0 + self.until(self.race.2)).max(0.0) as u32;
                    let best = self.standings.first().map_or(0, |s| s.n);
                    format!("{}:{:02}  -  {best} OF {} KILLS", s / 60, s % 60, self.rules.0)
                }
            });
        }
        // (an older server has no rounds, and tells no rules)
        if self.mode == 2 && self.online() && self.rules.1 > 0 {
            return match self.race.1 {
                P_RUNNING => {
                    let s = (self.rules.1 as f32 / 1000.0 + self.until(self.race.2)).max(0.0) as u32;
                    Some(format!("{}:{:02}  -  PILOT 3, TARGET 1 POINT", s / 60, s % 60))
                }
                P_RESULTS => Some(format!("ROUND OVER  -  NEXT MAP IN {:.0} s", self.until(self.race.2).max(0.0).ceil())),
                _ => None,
            };
        }
        if !self.racing() {
            return None;
        }
        match self.race.1 {
            P_WAIT => Some("WAITING FOR ALL PILOTS".into()),
            P_COUNTDOWN if finished => Some("NEXT RACE".into()),
            P_RUNNING if finished => Some("WAITING FOR THE OTHERS TO FINISH".into()),
            P_RESULTS => Some(format!("RACE OVER  -  NEXT ONE IN {:.0} s", self.until(self.race.2).max(0.0).ceil())),
            _ => None,
        }
    }

    /// Final order in the middle of the screen between two races.
    pub fn draw_results(&self) {
        if !(self.racing() || matches!(self.mode, 2 | 3) && self.online()) || self.race.1 != P_RESULTS || self.standings.is_empty() {
            return;
        }
        let rows = self.standings.len().min(10);
        let vote = self.vote.as_ref().filter(|_| self.mode >= 2);
        let (w, h) = (420.0, 58.0 + rows as f32 * 22.0 + if vote.is_some() { 100.0 } else { 0.0 });
        // the flight timer is 134 px above the bottom
        let pics = if vote.is_some() { crate::maps::vote_height(w, 3, screen_height() - 300.0 - h) } else { 0.0 };
        let h = h + pics;
        let mid = if vote.is_some() { screen_height() * 0.5 } else { screen_height() - 210.0 };
        let (x, y) = ((screen_width() - w) * 0.5, mid - h * 0.5);
        panel(x, y, w, h, GREEN);
        draw_text("RESULTS", x + 16.0, y + 28.0, 22.0, WHITE);
        for (i, s) in self.standings.iter().take(rows).enumerate() {
            let ry = y + 54.0 + i as f32 * 22.0;
            let col = if s.id == self.id { GREEN } else { WHITE };
            let time = if self.mode == 3 { format!("{} / {}", s.n, s.time) } else if self.mode == 2 { s.n.to_string() } else if s.flags & 1 != 0 { format!("{:.2} s", s.time as f32 / 1000.0) } else { format!("DNF ({} GATES)", s.n) };
            let bot = self.level_of(s.id);
            let col = if bot.is_some() { BOT } else { col };
            draw_text(&format!("{}.  {}", i + 1, self.name_of(s.id)), x + 16.0, ry, 18.0, col);
            draw_text(bot.unwrap_or(""), x + 204.0, ry + 1.0, 14.0, GREY);
            draw_text(&time, x + 270.0, ry, 18.0, col);
        }
        if let Some(v) = vote {
            draw_text(if self.mode == 2 { "POINTS" } else { "KILLS / DEATHS" }, x + 270.0, y + 28.0, 14.0, GREY);
            let vy = y + h - pics - 82.0;
            draw_text(touch::say("NEXT MAP  -  TAP ONE, MOST VOTES WIN", "NEXT MAP  -  PRESS [1] [2] [3], MOST VOTES WIN"), x + 16.0, vy, 15.0, GREEN);
            for i in 0..3 {
                let ry = vy + 22.0 + i as f32 * 21.0;
                let col = if self.my_vote == Some(i) { GREEN } else { WHITE };
                draw_text(&format!("[{}]  {}", i + 1, ballot(&v.candidates[i])), x + 16.0, ry, 17.0, col);
                draw_text(&v.votes[i].to_string(), x + 270.0, ry, 17.0, col);
            }
            if pics > 0.0 {
                crate::maps::draw_vote(&v.candidates, self.my_vote, x, vy + 74.0, w);
            }
        }
    }

    fn state_text(&self) -> (String, Color) {
        if let Some(gone) = self.map_to_load().and_then(crate::maps::gone) {
            return (gone, AMBER);
        }
        if self.is_solo() {
            ("OFFLINE AGAINST BOTS".into(), GREEN)
        } else if self.online() {
            (format!("ONLINE  ·  {} ms", self.ping_ms()), GREEN)
        } else {
            (self.status.clone(), AMBER)
        }
    }

    /// The list shown while TAB is held.
    pub fn draw_tab_list(&self, world: &str, d: &Drone, terr: &Terrain) {
        let (sw, sh) = (screen_width(), screen_height());
        let max = 12;
        let shown = self.peers.len().min(max);
        let extra = self.peers.len() - shown;
        let mini = self.mode == MINI && self.online();
        let game = self.mini.game.unwrap_or(0) as usize % minigames::GAMES;
        // the mini games are always voted for, and the same way
        let maps_vote = self.vote.as_ref().filter(|_| !mini);
        let on = self.vote.as_ref().map_or(world, |v| &v.current);
        let places: [&str; minigames::GAMES] = std::array::from_fn(|g| if g == game { on } else { minigames::of_game(g as u8, 0).name });
        let (n, vote_h) = if mini { (minigames::GAMES, 156.0) } else { (3, if maps_vote.is_some() { 112.0 } else { 0.0 }) };
        let (pw, row_h) = (620.0f32.min(sw - 32.0), if shown > 8 { 22.0 } else { 27.0 });
        let ph = 130.0 + (1 + shown + usize::from(extra > 0)) as f32 * row_h + vote_h;
        // the stick display starts 124 px above the bottom
        let pics = if vote_h > 0.0 { crate::maps::vote_height(pw, n, sh - 248.0 - ph) } else { 0.0 };
        let ph = ph + pics;
        let (px, py) = ((sw - pw) * 0.5, ((sh - ph) * 0.5).max(4.0));
        let (state, accent) = self.state_text();
        panel(px, py, pw, ph, accent);
        let title = if self.is_solo() { "SOLO" } else { "MULTIPLAYER" };
        draw_text(&format!("{title}  ·  {}  ·  {}", mode_label(self.mode), if mini { minigames::NAMES[game].into() } else { crate::pretty_world(world) }), px + 18.0, py + 30.0, 22.0, WHITE);
        let who = if self.is_solo() { state } else { format!("{}  ·  {}  ·  {state}", self.host, self.pilots()) };
        draw_text(&who, px + 18.0, py + 52.0, 15.0, accent);
        let cols = [px + 18.0, px + 190.0, px + 256.0, px + 318.0, px + 416.0, px + pw - 76.0];
        let hy = py + 76.0;
        let row = |y: f32, size: f32, col: Color, v: [&str; 6]| {
            for (i, (x, t)) in cols.iter().zip(v).enumerate() {
                // long names end where the next column begins
                let room = cols.get(i + 1).map_or(f32::MAX, |n| n - x - 6.0);
                let mut t = t;
                while measure_text(t, None, size as u16, 1.0).width > room {
                    t = &t[..t.char_indices().next_back().map_or(0, |c| c.0)];
                }
                draw_text(t, *x, y, size, col);
            }
        };
        // in a dogfight the scores matter, not where the others are
        let sides = self.mode == FRONT && self.online();
        let fight = self.mode == 3 || mini || sides;
        let place = |id: u16| if mini || sides { self.mini.scores.iter().position(|s| s.id == id) } else { self.standings.iter().position(|s| s.id == id) };
        let score = |id: u16| match self.mini.scores.iter().find(|s| s.id == id) {
            Some(s) => (s.score.to_string(), s.best.to_string()),
            None => place(id).map_or(("0".into(), "0".into()), |i| (self.standings[i].n.to_string(), self.standings[i].time.to_string())),
        };
        row(hy, 14.0, GREY, ["PILOT", if mini || sides { "POINTS" } else if fight { "KILLS" } else { "DIST" }, if mini { "BEST" } else if sides { "HITS" } else if fight { "DEATHS" } else { "ALT" }, "STATUS", "AIRCRAFT", if self.is_solo() { "LEVEL" } else if self.bots.is_empty() { "PING" } else { "PING/LEVEL" }]);
        let line = Color::new(1.0, 1.0, 1.0, 0.16);
        draw_line(px + 14.0, hy + 6.0, px + pw - 14.0, hy + 6.0, 1.0, line);
        let alt = |p: Vec3| format!("{:.0} m", (p.y - terr.floor(p)).max(0.0));
        let y0 = hy + 26.0;
        // oneself first; by score in a dogfight
        let mut order: Vec<Option<u16>> = std::iter::once(None).chain(self.peers.keys().map(|&i| Some(i))).collect();
        if fight {
            order.sort_by_key(|i| place(i.unwrap_or(self.id)).unwrap_or(usize::MAX));
            // the last row is ours if we are further down
            if let Some(i) = order.iter().position(|i| i.is_none()).filter(|&i| i > shown) {
                order.swap(i, shown);
            }
        }
        for (i, id) in order.into_iter().take(1 + shown).enumerate() {
            let y = y0 + i as f32 * row_h;
            let Some((id, p)) = id.and_then(|i| Some((i, self.peers.get(&i)?))) else {
                draw_rectangle(px + 10.0, y - 17.0, pw - 20.0, 23.0, Color::new(0.45, 1.0, 0.6, 0.10));
                let flags = if d.crash_t > 0.0 { F_CRASHED } else { 0 }
                    | if d.finished { F_FINISHED } else { 0 }
                    | if d.armed { F_ARMED } else { 0 }
                    | if d.on_pad { F_ON_PAD } else { 0 };
                let ping = if self.online() && !self.is_solo() { format!("{} ms", self.ping_ms()) } else { "-".into() };
                let (a, b) = if fight { score(self.id) } else { ("-".into(), alt(d.pos)) };
                row(y, 16.0, GREEN, [&format!("{} (YOU)", self.name), &a, &b, status(flags), short_class(craft_in(self.craft)[0] as usize), &ping]);
                continue;
            };
            let (dist, alt, state) = match p.now {
                Some(n) => (format!("{:.0} m", n.pos.distance(d.pos)), alt(n.pos), if p.lost(self.time()) { "NO SIGNAL" } else { status(n.flags) }),
                None => ("-".into(), "-".into(), "LOADING"),
            };
            let (a, b) = if fight { score(id) } else { (dist, alt) };
            let bot = self.level_of(id);
            let ping = if let Some(l) = bot { l.into() } else if p.ping > 0 { format!("{} ms", p.ping) } else { "-".into() };
            row(y, 16.0, if bot.is_some() { BOT } else { Color::new(0.86, 0.90, 0.95, 1.0) }, [&p.name, &a, &b, state, short_class(p.class), &ping]);
        }
        if extra > 0 {
            draw_text(&format!("+ {extra} more pilots"), cols[0], y0 + (1 + shown) as f32 * row_h, 15.0, GREY);
        }
        if mini {
            let vy = py + ph - pics - 178.0;
            draw_line(px + 14.0, vy, px + pw - 14.0, vy, 1.0, line);
            let need = self.votes_needed();
            draw_text(&format!("NEXT GAME: AT ONCE WITH {need} VOTE{}  ·  PRESS [1] TO [5]", if need == 1 { "" } else { "S" }), px + 18.0, vy + 20.0, 14.0, accent);
            for (i, name) in minigames::NAMES.iter().enumerate() {
                let y = vy + 42.0 + i as f32 * 22.0;
                let mine = self.mini.my_vote == Some(i as u8);
                let votes = self.mini.votes.get(i).copied().unwrap_or(0) as usize;
                let col = if mine { GREEN } else if i == game { AMBER } else { WHITE };
                draw_text(&format!("[{}] {name}", i + 1), px + 18.0, y, 16.0, col);
                if i == game {
                    draw_text(if self.mini.my_vote.is_some() { "IS ON  ·  PRESS TO TAKE THE VOTE BACK" } else { "IS ON" }, px + 260.0, y, 15.0, AMBER);
                    continue;
                }
                let (bx, bw) = (px + 260.0, pw - 350.0);
                draw_rectangle(bx, y - 12.0, bw, 13.0, Color::new(0.12, 0.16, 0.22, 1.0));
                draw_rectangle(bx, y - 12.0, bw * (votes as f32 / need.max(1) as f32).min(1.0), 13.0, if mine { Color::new(0.45, 1.0, 0.6, 0.9) } else { Color::new(0.35, 0.72, 0.95, 0.85) });
                draw_text(&format!("{votes}/{need}"), bx + bw + 12.0, y, 15.0, col);
            }
            if pics > 0.0 {
                crate::maps::draw_vote(&places, self.mini.my_vote.map(usize::from), px, vy + 138.0, pw);
            }
        }
        if let Some(v) = maps_vote {
            let vy = py + ph - pics - 134.0;
            draw_line(px + 14.0, vy, px + pw - 14.0, vy, 1.0, line);
            draw_text(&format!("MAP VOTE (51% = {}/{} VOTES)  ·  PRESS [1] / [2] / [3]", v.needed, v.online), px + 18.0, vy + 20.0, 14.0, accent);
            for i in 0..3 {
                let y = vy + 42.0 + i as f32 * 22.0;
                let mine = self.my_vote == Some(i);
                let (bx, bw) = (px + 260.0, pw - 350.0);
                let frac = (v.votes[i] as f32 / v.needed.max(1) as f32).min(1.0);
                draw_rectangle(bx, y - 12.0, bw, 13.0, Color::new(0.12, 0.16, 0.22, 1.0));
                draw_rectangle(bx, y - 12.0, bw * frac, 13.0, if mine { Color::new(0.45, 1.0, 0.6, 0.9) } else { Color::new(0.35, 0.72, 0.95, 0.85) });
                let col = if mine { GREEN } else { WHITE };
                draw_text(&format!("[{}] {}", i + 1, ballot(&v.candidates[i])), px + 18.0, y, 16.0, col);
                draw_text(&format!("{}/{}", v.votes[i], v.needed), bx + bw + 12.0, y, 15.0, col);
            }
            if pics > 0.0 {
                crate::maps::draw_vote(&v.candidates, self.my_vote, px, vy + 94.0, pw);
            }
        }
        let chat: Vec<String> = QUICK_CHAT.iter().enumerate().map(|(i, t)| format!("[{}] {t}", (i + if mini { 6 } else { 4 }) % 10)).collect();
        draw_text(&format!("SAY  {}", chat.join("  ")), px + 18.0, py + ph - 28.0, 14.0, GREY);
        draw_text(if self.is_solo() { "HOLD [TAB] TO VIEW" } else { "HOLD [TAB] TO VIEW  ·  RESTART DISABLED IN MULTIPLAYER" }, px + 18.0, py + ph - 10.0, 13.0, Color::new(0.60, 0.68, 0.75, 0.85));
    }

    /// Status and pilots for the page's menu and list on phones; in flight
    /// with what `draw_tab_list` tells about them.
    pub fn for_page(&self, me: Option<&Drone>) -> serde_json::Value {
        let fight = self.mode == 3;
        let score = |id: u16| self.standings.iter().find(|s| s.id == id).map_or("0 / 0".into(), |s| format!("{} / {}", s.n, s.time));
        let own = if self.online() && !self.is_solo() { format!("{} ms", self.ping_ms()) } else { String::new() };
        let mut rows = vec![(self.id, format!("{} (YOU)", self.name), own, String::new())];
        rows.extend(self.peers.iter().map(|(&id, p)| {
            let ping = self.level_of(id).map_or_else(|| format!("{} ms", p.ping), str::to_string);
            let state = match p.now {
                Some(n) if p.lost(self.time()) || fight => if p.lost(self.time()) { "NO SIGNAL".into() } else { status(n.flags).to_string() },
                Some(n) => me.map_or(String::new(), |d| format!("{:.0} m  {}", n.pos.distance(d.pos), status(n.flags))),
                None => "LOADING".into(),
            };
            (id, p.name.clone(), ping, state)
        }));
        if fight {
            rows.sort_by_key(|r| self.standings.iter().position(|s| s.id == r.0).unwrap_or(usize::MAX));
        }
        let rows: Vec<_> = rows.into_iter().map(|(id, name, ping, state)| [name, if fight && me.is_some() { score(id) } else { String::new() }, state, ping]).collect();
        let title = if self.is_solo() { "SOLO DOGFIGHT".into() } else { format!("{} SERVER", mode_name(self.mode)) };
        serde_json::json!({ "title": title, "host": if self.is_solo() { "" } else { &self.host }, "state": self.state_text().0, "ok": self.online(), "rows": if self.online() { rows } else { Vec::new() }, "chat": QUICK_CHAT, "solo": self.is_solo() })
    }

    /// The maps to vote for: name, picture, votes, votes needed, own choice.
    pub fn vote_for_page(&self) -> Option<serde_json::Value> {
        if self.mode == MINI {
            let n = |g: usize| self.mini.votes.get(g).copied().unwrap_or(0);
            let of = |g: usize| if self.mini.game == Some(g as u8) { self.vote.as_ref().map_or("", |v| &v.current) } else { minigames::of_game(g as u8, 0).name };
            let games: Vec<_> = (0..minigames::NAMES.len()).map(|g| serde_json::json!({ "t": minigames::NAMES[g], "map": of(g), "n": n(g), "mine": self.mini.my_vote == Some(g as u8) })).collect();
            return Some(serde_json::json!({ "maps": games, "needed": self.votes_needed(), "title": "Vote for another game" }));
        }
        let v = self.vote.as_ref()?;
        let maps: Vec<_> = (0..3).map(|i| serde_json::json!({ "t": ballot(&v.candidates[i]), "map": v.candidates[i], "n": v.votes[i], "mine": self.my_vote == Some(i) })).collect();
        Some(serde_json::json!({ "maps": maps, "needed": if self.mode == 3 { 0 } else { v.needed as u32 } }))
    }

    /// Status and pilots beside the menu's list.
    pub fn draw_menu_panel(&self, x: f32, y: f32) {
        let w = 330.0f32.min(screen_width() - x - 12.0);
        let rows = (self.peers.len() + 1).min(11);
        let (state, accent) = self.state_text();
        panel(x, y, w, 84.0 + rows as f32 * 22.0, accent);
        draw_text(&if self.is_solo() { format!("SOLO {}", mode_label(self.mode)) } else { format!("{} SERVER", mode_label(self.mode)) }, x + 14.0, y + 26.0, 20.0, WHITE);
        draw_text(&self.host, x + 14.0, y + 44.0, 14.0, GREY);
        // long reasons in two lines
        let cut = state.char_indices().filter(|(i, c)| *c == ' ' && *i < 40).last().map_or(state.len(), |c| c.0);
        let (a, b) = if state.chars().count() > 40 { state.split_at(cut) } else { (state.as_str(), "") };
        draw_text(a, x + 14.0, y + 62.0, 15.0, accent);
        draw_text(b.trim(), x + 14.0, y + 78.0, 15.0, accent);
        if !self.online() {
            return;
        }
        draw_text(&format!("{} (YOU)", self.name), x + 14.0, y + 90.0, 17.0, GREEN);
        draw_text(&format!("{} ms", self.ping_ms()), x + w - 74.0, y + 90.0, 17.0, GREEN);
        for (i, (&id, p)) in self.peers.iter().enumerate().take(rows - 1) {
            let ry = y + 112.0 + i as f32 * 22.0;
            let bot = self.level_of(id);
            draw_text(&p.name, x + 14.0, ry, 17.0, if bot.is_some() { BOT } else { WHITE });
            draw_text(&bot.map_or_else(|| format!("{} ms", p.ping), str::to_string), x + w - 74.0, ry, 17.0, GREY);
        }
    }
}

fn panel(x: f32, y: f32, w: f32, h: f32, edge: Color) {
    draw_rectangle(x, y, w, h, Color::new(0.04, 0.06, 0.09, 0.90));
    draw_rectangle_lines(x, y, w, h, 1.5, Color::new(edge.r, edge.g, edge.b, 0.85));
}

fn status(flags: u8) -> &'static str {
    match flags {
        f if f & F_CRASHED != 0 => "CRASHED",
        f if f & F_FINISHED != 0 => "FINISHED",
        f if f & F_MENU != 0 => "IN MENU",
        f if f & F_ARMED == 0 => "DISARMED",
        f if f & F_ON_PAD != 0 => "ARMED",
        _ => "FLYING",
    }
}

/// class name without the weight
pub fn short_class(class: usize) -> &'static str {
    DRONE_SPECS[class.min(DRONE_SPECS.len() - 1)].name.split(" (").next().unwrap_or("")
}

/// Somebody else's blast takes the vehicles it took there.
pub fn destroy_targets(b: &RemoteBlast, targets: &mut [KamiTarget], debris: &mut Vec<(Vec3, Vec3, Vec3, Color, f32)>, seed: &mut u32) {
    for (i, t) in targets.iter_mut().enumerate().take(TARGETS as usize) {
        // an old client can't tell which ones: those in reach, like it does itself
        let near = b.mask == MASK_UNKNOWN && aabb_within_blast(t.pos, t.half, b.pos, KAMIKAZE_BLAST_R);
        if (near || b.mask & 1 << i != 0) && t.alive {
            t.alive = false;
            t.respawn_t = KAMIKAZE_TARGET_RESPAWN_S;
            spawn_blast_debris(debris, t.pos, b.pos, t.col, 8, 0.45, seed);
        }
    }
}

/// Typing into a menu row: characters, backspace, Ctrl+V. Some(true) when
/// Enter ended it, Some(false) for Escape.
pub fn edit_text(text: &mut String, max: usize) -> Option<bool> {
    let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
    while let Some(c) = get_char_pressed() {
        if !ctrl && !c.is_control() && !clean_text(&c.to_string(), 1).is_empty() | (c == ' ') && text.chars().count() < max {
            text.push(c);
        }
    }
    if ctrl && is_key_pressed(KeyCode::V) {
        let clip = macroquad::miniquad::window::clipboard_get().unwrap_or_default();
        *text = clean_text(&format!("{text}{clip}"), max);
    }
    if is_key_pressed(KeyCode::Backspace) {
        text.pop();
    }
    if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
        return Some(true);
    }
    is_key_pressed(KeyCode::Escape).then_some(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dogfight_menu_leaves_out_the_peaceful_maps() {
        let maps = Profile::arenas();
        assert_eq!(maps.len(), crate::local::MAPS.len() - crate::local::PEACEFUL.len());
        assert!(crate::local::PEACEFUL.iter().all(|m| !maps.contains(m) && crate::local::MAPS.contains(m)));
    }

    #[test]
    fn browser_addresses() {
        for (host, url) in [
            ("", "/ws?mode=race"),
            ("a.example", "//a.example/ws?mode=race"),
            ("10.0.0.2:8090", "//10.0.0.2:8090/ws?mode=race"),
            ("a.example:80", "ws://a.example:80/ws?mode=race"),
            ("a.example:443", "wss://a.example:443/ws?mode=race"),
            (" https://a.example/ ", "https://a.example/ws?mode=race"),
        ] {
            assert_eq!(ws_url(host, "race"), url);
        }
    }

    fn pose(pos: Vec3, vel: Vec3) -> Pose {
        Pose { pos, rot: Quat::IDENTITY, vel, rpm: 0.5, ctl: Vec3::ZERO, flags: F_ARMED, jump: 0 }
    }

    #[test]
    fn peers_move_smoothly_between_and_shortly_after_poses() {
        // a circle flown at 20 m/s, 15 poses per second
        let at = |t: f64| {
            let (s, c) = (t as f32 * 2.0).sin_cos();
            pose(vec3(c, 0.0, s) * 10.0, vec3(-s, 0.0, c) * 20.0)
        };
        let mut tr = Track::default();
        for i in 0..30 {
            tr.push(i as f64 / 15.0, at(i as f64 / 15.0));
        }
        for i in 0..190 {
            let t = 1.0 + i as f64 / 210.0;
            let p = tr.at(t).unwrap();
            assert!(p.pos.distance(at(t).pos) < 0.02, "{t} {}", p.pos.distance(at(t).pos));
        }
        // late poses: flown on for a moment, then it waits
        let end = 29.0 / 15.0;
        assert!(tr.at(end + 0.05).unwrap().pos.distance(at(end + 0.05).pos) < 0.1);
        let far = tr.at(end + 5.0).unwrap().pos;
        assert!((far.distance(at(end).pos) - 20.0 * EXTRAPOLATE as f32).abs() < 1e-3);
        // out of order: ignored
        tr.push(0.5, pose(Vec3::splat(1e3), Vec3::ZERO));
        assert_eq!(tr.at(end + 5.0).unwrap().pos, far);
        assert!(Track::default().at(1.0).is_none());
    }

    #[test]
    fn teleports_and_starts_from_rest_are_not_smeared() {
        let mut tr = Track::default();
        tr.push(0.0, pose(Vec3::ZERO, Vec3::ZERO));
        tr.push(0.033, Pose { jump: 1, ..pose(Vec3::X * 100.0, Vec3::ZERO) });
        assert_eq!(tr.at(0.03).unwrap().pos, Vec3::ZERO);
        assert_eq!(tr.at(0.034).unwrap().pos, Vec3::X * 100.0);
        // parked for half a second, then off
        let mut tr = Track::default();
        tr.push(0.0, pose(Vec3::ZERO, Vec3::ZERO));
        tr.push(0.5, pose(Vec3::X, Vec3::X * 10.0));
        assert_eq!(tr.at(0.4).unwrap().pos, Vec3::ZERO);
        // a hit against a wall doesn't throw it through
        let mut tr = Track::default();
        tr.push(0.0, pose(Vec3::ZERO, Vec3::X * 60.0));
        tr.push(0.1, pose(Vec3::X * 0.5, Vec3::X * -5.0));
        assert!((0..10).all(|i| tr.at(i as f64 / 100.0).unwrap().pos.x < 0.7));
    }

    #[test]
    fn a_solo_dogfight_starts_and_can_be_paused() {
        let mut c = NetClient::solo("ParisSeine", 3, 1, "ACE", [5; 11]);
        assert!(c.is_solo());
        c.poll(0.016);
        assert_eq!((c.online(), c.map_to_load()), (true, Some("ParisSeine")));
        c.loaded("ParisSeine", &[]);
        let mut d = Drone::new();
        d.pos = vec3(1.0, 2.0, 3.0);
        for _ in 0..300 {
            c.send_state(&d, 0, F_ON_PAD, [0.0; 3]);
            for (id, _) in c.bots.clone() {
                c.send_bot(id, C2S::State(state_of(&d, c.moment().0, c.epoch, 0, 1, [0.0; 3])));
            }
            c.poll(0.033);
        }
        assert!(c.hosting() && c.bots.len() == 3 && c.pilots() == "1 PILOT + 3 BOTS");
        assert!(c.bots.iter().all(|b| b.1 == 1 && c.level_of(b.0) == Some("MEDIUM") && c.name_of(b.0).starts_with("BOT ")));
        assert_eq!((c.race.1, c.level_of(c.id)), (P_RUNNING, None));
        let was = c.moment();
        for _ in 0..200 {
            c.poll(0.0);
        }
        assert_eq!(c.moment(), was, "a pause stops everything");
    }

    #[test]
    fn server_clock_from_jittery_pings_and_over_the_wrap() {
        let mut s = Sync::default();
        let offset = 4_294_967_000.0 - 100_000.0;
        for i in 0..40 {
            let sent = 100.0 + i as f64;
            // 20 ms each way, sometimes much more on one side
            let extra = if i % 3 == 1 { 0.3 } else { 0.0 };
            let server = ((sent + 0.02 + extra) * 1000.0 + offset) as u64 as u32;
            s.add(sent, sent + 0.04 + extra, server);
            if i > 2 {
                let err = s.server(sent).wrapping_sub((sent * 1000.0 + offset) as u64 as u32) as i32;
                assert!(err.abs() < 3, "{i}: {err}");
            }
        }
        assert!((s.local(s.server(139.0), 139.5) - 139.0).abs() < 0.003);
    }

    #[test]
    fn host_names() {
        for (raw, addr, hdr) in [
            ("drones.timslinuxlab.com", "drones.timslinuxlab.com:80", "drones.timslinuxlab.com"),
            ("http://drones.timslinuxlab.com:7779/sync", "drones.timslinuxlab.com:7779", "drones.timslinuxlab.com:7779"),
            (" 192.168.1.10:80 ", "192.168.1.10:80", "192.168.1.10"),
            ("ws://[::1]:7777/ws", "[::1]:7777", "[::1]:7777"),
        ] {
            assert_eq!(parse_host(raw), (addr.to_string(), hdr.to_string()));
        }
    }

    #[test]
    fn a_strangers_aircraft_is_always_drawable() {
        let p = Peer::new("\u{7}BAD\u{202e}".into(), [255; 11], [255; 2]);
        assert_eq!(p.name, "BAD");
        assert_eq!((p.class, p.build, p.tilt), (DRONE_SPECS.len() - 1, p.build.clamped(), CAM_TILTS.len() - 1));
        let b = DroneBuild { frame_style: 3, prop_col: 5, ..Default::default() };
        let p = Peer::new("A".into(), craft_of(10, &b, 4), [0; 2]);
        assert_eq!((p.class, p.build, p.tilt), (10, b, 4));
        // the numbers are in saved files and in every game online: only append
        assert_eq!([9, 10, 11, 12, 13].map(|c| short_class(c).split(' ').next().unwrap()), ["FLYING", "PYLON", "EXPLORER", "TWIN", "TRAINER"]);
    }

    #[test]
    fn a_new_size_arrives_as_itself() {
        let b = DroneBuild { led_col: 5, prop_col: 5, ..Default::default() };
        for class in 0..DRONE_SPECS.len() {
            let c = craft_of(class, &b, 4);
            let p = Peer::new("A".into(), c, [0; 2]);
            assert_eq!((p.class, p.build, p.tilt), (class, b, 4));
            // what a game before the new sizes makes of the same bytes
            let old = (c[0] as usize).min(13);
            assert_eq!(is_wing(old), is_wing(class), "a quad is no plane there");
            let (new, old) = (DRONE_SPECS[class], DRONE_SPECS[old]);
            assert!((new.vis_scale / old.vis_scale).ln().abs() < 0.35, "{} drawn as {}", new.name, old.name);
        }
    }

    /// a client without a connection that was just let in
    fn joined(mode: u8) -> NetClient {
        let mut c = NetClient::connect("127.0.0.1:1", mode, "ME", [5; 11]);
        c.link = None;
        c.message(1.0, S2C::Welcome { version: VERSION, id: 7, mode, now: 1000 });
        let m = |epoch, current: &str| S2C::Map {
            epoch,
            since: 0,
            current: current.into(),
            candidates: ["A".into(), "B".into(), "C".into()],
            votes: [0; 3],
            online: 1,
            needed: 1,
        };
        c.message(1.0, m(1, "ParisSeine"));
        c
    }

    /// Gates that arrive together after a stall come too close to each other
    /// for the server, which then ignores the later one.
    #[test]
    fn a_gate_the_server_did_not_take_is_told_again() {
        let mut c = joined(0);
        (c.race, c.my_round) = ((3, P_RUNNING, 0), Some(3));
        let mut d = Drone::new();
        d.next = 5;
        let first = c.gate_to_tell(&d, 5, 9000, 10.0).unwrap();
        assert_eq!(c.gate_to_tell(&d, 5, 9500, 10.5), None);
        let me = |n| S2C::Standings { round: 3, list: vec![Standing { id: 7, n, flags: 0, time: 0 }] };
        c.message(11.0, me(4));
        assert_eq!(c.gate_to_tell(&d, 5, 10500, 11.5), Some(first), "it is told only once");
        assert_eq!(c.gate_to_tell(&d, 5, 10600, 11.6), None);
        c.message(12.0, me(5));
        assert_eq!(c.gate_to_tell(&d, 5, 12000, 13.0), None);
    }

    #[test]
    fn no_photo_mode_from_the_countdown_to_the_finish() {
        let race = |c: &mut NetClient, round, phase| c.message(2.0, S2C::Race { round, phase, at: 5000 });
        let mut c = joined(0);
        race(&mut c, 1, P_COUNTDOWN);
        assert!(!c.in_race(false), "still loading the map");
        c.loaded("ParisSeine", &[]);
        for (phase, before, after) in [(P_WAIT, false, false), (P_COUNTDOWN, true, true), (P_RUNNING, true, false), (P_RESULTS, false, false)] {
            race(&mut c, 1, phase);
            assert_eq!((c.in_race(false), c.in_race(true)), (before, after), "phase {phase}");
        }
        // the next race runs already, while the last finish is still shown
        race(&mut c, 2, P_RUNNING);
        assert!(c.in_race(true));
        assert!(c.new_round() && !c.in_race(true) && c.in_race(false));
        for mode in [1, 2, 3, MINI] {
            let mut c = joined(mode);
            c.loaded("ParisSeine", &[]);
            for phase in [P_WAIT, P_COUNTDOWN, P_RUNNING, P_RESULTS] {
                race(&mut c, 1, phase);
                assert!(!c.in_race(false), "mode {mode}");
            }
        }
    }

    /// AUTO SHOOT: in a round, at who can be hit, and never while oneself is
    /// protected or the guns are not one's own.
    #[test]
    fn the_guns_fire_by_themselves_only_in_a_round() {
        let terr = Terrain { h: vec![0.0; 161 * 161] };
        let sc = crate::wing::Scene { gates: &[], terr: &terr, landmarks: &[], structs: &[], obstacles: &[] };
        let mut c = joined(3);
        c.loaded("ParisSeine", &[]);
        c.message(1.0, S2C::Player { id: 9, name: "ACE".into(), craft: [5; 11], arms: None });
        let mut d = Drone::new();
        (d.class, d.pos, d.rot) = (5, vec3(0.0, 20.0, 0.0), Quat::IDENTITY);
        let there = Pose { pos: d.pos + pvp::gun_dir(&d, 1) * 30.0, rot: Quat::IDENTITY, vel: Vec3::ZERO, rpm: 0.0, ctl: Vec3::ZERO, flags: 0, jump: 0 };
        // heat of the guns after two thirds of a second
        let shoots = |c: &mut NetClient, flags: u8, trigger: Option<bool>, auto: bool| {
            let mut p = pvp::Pvp::silent();
            c.peers.get_mut(&9).unwrap().now = Some(Pose { flags, ..there });
            (0..40).for_each(|_| _ = p.step(c, &d, 1, trigger, auto, &sc, 1.0 / 60.0, 0.0));
            p.heat() > 0.0
        };
        let round = |c: &mut NetClient, phase| c.message(2.0, S2C::Race { round: 1, phase, at: 5000 });
        for phase in [P_WAIT, P_COUNTDOWN, P_RESULTS] {
            round(&mut c, phase);
            assert!(!shoots(&mut c, 0, Some(false), true) && shoots(&mut c, 0, Some(true), true), "phase {phase}");
        }
        round(&mut c, P_RUNNING);
        assert!(shoots(&mut c, 0, Some(false), true));
        assert!(!shoots(&mut c, 0, Some(false), false), "no radio, or OFF");
        assert!(!shoots(&mut c, 0, None, true), "crashed, in the menu or looking on");
        assert!(!shoots(&mut c, F_CRASHED, Some(false), true), "a wreck");
        for (own, other) in [((100, V_SAFE), (100, 0)), ((100, 0), (100, V_SAFE)), ((100, 0), (0, V_DOWN))] {
            c.message(3.0, S2C::Vitals(vec![(7, own.0, own.1), (9, other.0, other.1)]));
            assert!(!shoots(&mut c, 0, Some(false), true), "{own:?} {other:?}");
            assert!(shoots(&mut c, 0, Some(true), true), "one's own finger always");
        }
        c.message(4.0, S2C::Vitals(vec![(7, 100, 0), (9, 100, 0)]));
        assert!(shoots(&mut c, 0, Some(false), true));
    }

    #[test]
    fn a_vote_is_gone_with_the_connection() {
        let mut c = joined(1);
        c.my_vote = Some(2);
        let v = c.vote.take().unwrap();
        c.vote = Some(Vote { candidates: v.candidates.clone(), current: v.current.clone(), votes: v.votes, online: v.online, needed: v.needed });
        c.message(5.0, S2C::Welcome { version: VERSION, id: 7, mode: 1, now: 5000 });
        c.message(5.0, S2C::Map { epoch: 1, since: 0, current: v.current, candidates: v.candidates, votes: [0; 3], online: 2, needed: 2 });
        assert_eq!(c.my_vote, None);
    }

    #[test]
    fn everybody_flies_the_servers_map() {
        let mut c = joined(0);
        assert_eq!(c.map_to_load(), Some("ParisSeine"));
        c.loaded("ParisSeine", &[]);
        assert_eq!(c.map_to_load(), None);
        let vote = |epoch, current: &str| S2C::Map {
            epoch,
            since: 0,
            current: current.into(),
            candidates: ["D".into(), "B".into(), "C".into()],
            votes: [0; 3],
            online: 1,
            needed: 1,
        };
        c.my_vote = Some(1);
        c.message(2.0, vote(2, "Petra"));
        assert_eq!((c.map_to_load(), c.my_vote), (Some("Petra"), None));
        c.loaded("Petra", &[]);
        // the same map again after a server restart is loaded afresh
        c.message(3.0, vote(1, "Petra"));
        assert_eq!(c.map_to_load(), Some("Petra"));
        c.id = 0;
        assert_eq!(c.map_to_load(), None, "offline the pilot flies on");
    }

    #[test]
    fn rounds_blasts_and_names() {
        let mut c = joined(0);
        c.message(1.0, S2C::Race { round: 4, phase: P_WAIT, at: 0 });
        assert!(!c.new_round(), "not before the map is there");
        c.loaded("ParisSeine", &[]);
        assert!(!c.new_round() && c.start_in().is_none());
        c.message(1.0, S2C::Race { round: 5, phase: P_COUNTDOWN, at: c.sync.server(clock()) + 5000 });
        assert!(c.new_round() && !c.new_round());
        assert!((c.start_in().unwrap() - 5.0).abs() < 0.2);

        let mut c = joined(2);
        let blast = |id, old| S2C::Blast { id, old, pos: [1.0; 3], mask: 2, look: [boom::CONFETTI, 2] };
        c.message(1.0, S2C::Player { id: 9, name: "ACE".into(), craft: [0; 11], arms: None });
        c.message(1.0, blast(9, true));
        assert!(c.next_blast().is_none(), "the map isn't loaded yet");
        c.loaded("ParisSeine", &[]);
        assert!(c.next_blast().is_some_and(|b| b.old && b.look == boom::Style { kind: boom::CONFETTI, size: 2 }));
        c.message(1.0, blast(7, false));
        assert!(c.next_blast().is_none(), "our own");
        // back after a lost connection: only what was missed
        c.send_blast(Vec3::splat(2.0), boom::Style::PLAIN, &[]);
        c.message(1.0, S2C::Welcome { version: VERSION, id: 7, mode: 2, now: 1000 });
        c.message(1.0, S2C::Player { id: 9, name: "ACE".into(), craft: [0; 11], arms: None });
        for x in [1.0, 2.0, 3.0] {
            c.message(1.0, S2C::Blast { id: 9, old: true, pos: [x; 3], mask: 0, look: [200, 9] });
        }
        // a type and a size of some later version
        assert_eq!(c.next_blast().map(|b| (b.pos.x, b.look)), Some((3.0, boom::Style::PLAIN)));
        assert!(c.next_blast().is_none());
        c.message(1.0, S2C::Hit { victim: 7, by: 9 });
        assert_eq!(c.take_hit().as_deref(), Some("ACE"));
        assert_eq!(c.take_hit(), None);
    }

    #[test]
    fn the_server_says_which_gun_it_is() {
        let mut c = joined(3);
        let told = |arms| S2C::Player { id: 7, name: "ME".into(), craft: [5; 11], arms };
        c.message(1.0, told(Some([0, 0])));
        assert_eq!((c.my_gun(), c.gun_note()), (0, None));
        c.set_profile("ME", [5; 11], [2, 3]);
        assert_eq!(c.my_gun(), 0);
        assert!(c.gun_note().unwrap().contains("HEAVY AFTER"));
        c.message(1.0, told(Some([2, 3])));
        assert_eq!((c.my_gun(), c.gun_note().as_deref()), (2, Some("HEAVY")));
        // a server from before the guns
        c.message(1.0, S2C::Welcome { version: VERSION, id: 7, mode: 3, now: 1000 });
        c.message(1.0, told(None));
        assert_eq!(c.my_gun(), 0);
        assert!(c.gun_note().unwrap().starts_with("BALANCED"));
        c.message(1.0, S2C::Player { id: 9, name: "ACE".into(), craft: [0; 11], arms: Some([3, 2]) });
        assert_eq!(c.peers[&9].arms, [3, 2]);
    }

    #[test]
    fn a_wrong_version_is_told_and_not_tried_again() {
        let mut c = joined(1);
        c.message(1.0, S2C::Reject { code: R_VERSION, why: "PLEASE UPDATE THE GAME".into() });
        assert!(c.link.is_none() && !c.online());
        assert_eq!(c.status, "PLEASE UPDATE THE GAME");
    }

    /// The real client against the smallest possible server, in both
    /// transports, including the change from one to the other.
    #[test]
    fn link_speaks_both_transports_and_reconnects() {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap().to_string();
        let server = std::thread::spawn(move || {
            let welcome = S2C::Welcome { version: VERSION, id: 3, mode: 1, now: 0 }.encode();
            // like a web server: no idea what this is
            let (mut s, _) = l.accept().unwrap();
            let mut b = [0; 512];
            assert!(s.read(&mut b).unwrap() >= 4 && b[..4] == TCP_MAGIC);
            s.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n").unwrap();
            drop(s);
            // so it comes back as a WebSocket
            let (mut s, _) = l.accept().unwrap();
            let n = s.read(&mut b).unwrap();
            assert!(b[..n].starts_with(b"GET /ws?mode=FREESTYLE HTTP/1.1\r\n"));
            let mut f = b"HTTP/1.1 101 Switching Protocols\r\n\r\n".to_vec();
            f.extend([0x82, welcome.len() as u8]);
            f.extend(&welcome);
            s.write_all(&f).unwrap();
            let mut h = [0; 6];
            s.read_exact(&mut h).unwrap();
            let mut m = vec![0; (h[1] & 127) as usize];
            s.read_exact(&mut m).unwrap();
            m.iter_mut().enumerate().for_each(|(i, b)| *b ^= h[2 + i % 4]);
            assert!(h[0] == 0x82 && matches!(C2S::decode(&m), Some(C2S::Hello { name, .. }) if name == "ME"));
            drop(s);
            // and again after the connection broke
            l.accept().unwrap();
        });
        let mut c = NetClient::connect(&addr, 1, "ME", [5; 11]);
        let t0 = clock();
        let mut seen = Vec::new();
        while clock() - t0 < 20.0 && !(server.is_finished()) {
            c.poll(0.01);
            if seen.last() != Some(&c.id) {
                seen.push(c.id);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        server.join().unwrap();
        assert_eq!(seen[..3], [0, 3, 0], "{}", c.status);
    }
}
