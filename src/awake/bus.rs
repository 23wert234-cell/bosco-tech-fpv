//! As much of D-Bus as two calls need.
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixStream};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

/// Name, path and interface. KDE, GNOME and hypridle have the first one: no
/// dimming, no lock. The second one keeps the computer from sleeping.
pub const SERVICES: [[&str; 3]; 2] = [
    ["org.freedesktop.ScreenSaver", "/org/freedesktop/ScreenSaver", "org.freedesktop.ScreenSaver"],
    ["org.freedesktop.PowerManagement", "/org/freedesktop/PowerManagement/Inhibit", "org.freedesktop.PowerManagement.Inhibit"],
];
const BUS: [&str; 3] = ["org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus"];
const ANSWER: Duration = Duration::from_secs(3);
/// A service may start later than the game, or again.
const LOOK: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 30 });
const LONGEST: usize = 1 << 20;

/// Where the bus of the session listens, in the order to try.
pub fn address() -> Vec<SocketAddr> {
    let mut v = parse(&std::env::var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_default());
    if let (true, Some(d)) = (v.is_empty(), std::env::var_os("XDG_RUNTIME_DIR")) {
        v.extend(SocketAddr::from_pathname(std::path::Path::new(&d).join("bus")));
    }
    v
}

/// `unix:path=/run/user/1000/bus,guid=...;unix:abstract=...`
pub fn parse(s: &str) -> Vec<SocketAddr> {
    let plain = |t: &str| {
        let (mut out, mut b) = (Vec::new(), t.bytes());
        while let Some(c) = b.next() {
            out.push(match c {
                b'%' => u8::from_str_radix(std::str::from_utf8(&[b.next()?, b.next()?]).ok()?, 16).ok()?,
                c => c,
            });
        }
        Some(out)
    };
    let one = |a: &str| {
        a.strip_prefix("unix:")?.split(',').find_map(|kv| match kv.split_once('=')? {
            ("path", p) => SocketAddr::from_pathname(std::str::from_utf8(&plain(p)?).ok()?).ok(),
            ("abstract", n) => SocketAddr::from_abstract_name(plain(n)?).ok(),
            _ => None,
        })
    };
    s.split(';').filter_map(one).collect()
}

pub fn start(at: Vec<SocketAddr>) -> Sender<bool> {
    let (to, rx) = std::sync::mpsc::channel();
    let _ = std::thread::Builder::new().name("awake".into()).spawn(move || run(&at, &rx));
    to
}

fn run(at: &[SocketAddr], rx: &Receiver<bool>) {
    let mut link: Option<Link> = None;
    let mut on = false;
    let mut told = false;
    loop {
        let m = if on { rx.recv_timeout(LOOK) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
        on = match m {
            Ok(on) => on,
            Err(RecvTimeoutError::Timeout) => true,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        // only the last word counts
        on = rx.try_iter().last().unwrap_or(on);
        if !on {
            if let Some(mut l) = link.take() {
                l.release();
                eprintln!("awake: the screen may go off");
            }
            continue;
        }
        if link.is_none() {
            link = at.iter().find_map(|a| Link::open(a).ok());
        }
        match link.as_mut().map(Link::hold) {
            Some(Ok(true)) => eprintln!("awake: the screen stays on"),
            Some(Ok(false)) => {}
            Some(Err(e)) => {
                // with the connection goes all that was asked for
                link = None;
                if !std::mem::replace(&mut told, true) {
                    eprintln!("awake: {e}");
                }
            }
            None => {
                if !std::mem::replace(&mut told, true) {
                    eprintln!("awake: no session bus, the desktop decides about the screen");
                }
            }
        }
    }
}

/// Text, a number, or the end of what this can read.
#[derive(Debug, PartialEq)]
pub enum Answer {
    Text(String),
    Number(u32),
    Nothing,
    /// the service said no, or there is none
    No,
}

struct Link {
    s: UnixStream,
    serial: u32,
    /// for each service who had it when it was asked, and the cookie
    held: [Option<(String, Option<u32>)>; 2],
}

fn bad(why: &str) -> Error {
    Error::new(ErrorKind::InvalidData, why)
}

impl Link {
    fn open(at: &SocketAddr) -> Result<Link> {
        use std::os::unix::fs::MetadataExt;
        let mut s = UnixStream::connect_addr(at)?;
        s.set_read_timeout(Some(ANSWER))?;
        s.set_write_timeout(Some(ANSWER))?;
        let uid = std::fs::metadata("/proc/self")?.uid().to_string();
        let hex: String = uid.bytes().map(|b| format!("{b:02x}")).collect();
        s.write_all(format!("\0AUTH EXTERNAL {hex}\r\n").as_bytes())?;
        let mut line = Vec::new();
        while !line.ends_with(b"\r\n") {
            let mut b = [0];
            s.read_exact(&mut b)?;
            line.push(b[0]);
            if line.len() > 500 {
                return Err(bad("no D-Bus"));
            }
        }
        if !line.starts_with(b"OK ") {
            return Err(bad("the bus lets nobody in"));
        }
        s.write_all(b"BEGIN\r\n")?;
        let mut l = Link { s, serial: 0, held: [None, None] };
        l.ask(BUS, "Hello", Args::None)?;
        Ok(l)
    }

    fn ask(&mut self, to: [&str; 3], what: &str, args: Args) -> Result<Answer> {
        self.serial += 1;
        self.s.write_all(&call(self.serial, to, what, &args))?;
        let end = Instant::now() + ANSWER;
        loop {
            if let Some((n, a)) = read(&mut self.s)? {
                if n == self.serial {
                    return Ok(a);
                }
            }
            if Instant::now() > end {
                return Err(ErrorKind::TimedOut.into());
            }
        }
    }

    /// Asks the services that were not asked yet. True if one more agreed.
    fn hold(&mut self) -> Result<bool> {
        let mut new = false;
        for (i, to) in SERVICES.into_iter().enumerate() {
            let Answer::Text(owner) = self.ask(BUS, "GetNameOwner", Args::Text(&[to[0]]))? else {
                self.held[i] = None;
                continue;
            };
            if self.held[i].as_ref().is_some_and(|h| h.0 == owner) {
                continue;
            }
            let cookie = match self.ask(to, "Inhibit", Args::Text(&["BOSCO TECH FPV", "Flying"]))? {
                Answer::Number(n) => Some(n),
                _ => None,
            };
            new |= cookie.is_some();
            self.held[i] = Some((owner, cookie));
        }
        Ok(new)
    }

    /// The end of the connection would do, but this is the polite way.
    fn release(&mut self) {
        for (to, h) in SERVICES.into_iter().zip(std::mem::take(&mut self.held)) {
            if let Some((_, Some(cookie))) = h {
                if self.ask(to, "UnInhibit", Args::Number(cookie)).is_err() {
                    return;
                }
            }
        }
    }
}

pub enum Args<'a> {
    None,
    Text(&'a [&'a str]),
    Number(u32),
}

fn pad(b: &mut Vec<u8>, to: usize) {
    b.resize(b.len().next_multiple_of(to), 0);
}

fn put(b: &mut Vec<u8>, s: &str) {
    pad(b, 4);
    b.extend((s.len() as u32).to_le_bytes());
    b.extend(s.as_bytes());
    b.push(0);
}

pub fn call(serial: u32, [name, path, interface]: [&str; 3], what: &str, args: &Args) -> Vec<u8> {
    let mut body = Vec::new();
    let sig = match args {
        Args::None => String::new(),
        Args::Text(t) => {
            t.iter().for_each(|t| put(&mut body, t));
            "s".repeat(t.len())
        }
        Args::Number(n) => {
            body.extend(n.to_le_bytes());
            "u".into()
        }
    };
    // a call; a service that does not run is not started for this
    let mut m = vec![b'l', 1, 2, 1];
    m.extend((body.len() as u32).to_le_bytes());
    m.extend(serial.to_le_bytes());
    m.extend([0; 4]);
    for (code, kind, text) in [(1, b'o', path), (2, b's', interface), (3, b's', what), (6, b's', name)] {
        pad(&mut m, 8);
        m.extend([code, 1, kind, 0]);
        put(&mut m, text);
    }
    if !sig.is_empty() {
        pad(&mut m, 8);
        m.extend([8, 1, b'g', 0, sig.len() as u8]);
        m.extend(sig.as_bytes());
        m.push(0);
    }
    let n = (m.len() - 16) as u32;
    m[12..16].copy_from_slice(&n.to_le_bytes());
    pad(&mut m, 8);
    m.extend(body);
    m
}

/// One message: which call it answers, and what with. None for all others.
fn read(s: &mut impl Read) -> Result<Option<(u32, Answer)>> {
    let mut h = [0; 16];
    s.read_exact(&mut h)?;
    let little = match h[0] {
        b'l' => true,
        b'B' => false,
        _ => return Err(bad("nonsense on the bus")),
    };
    let u = |b: &[u8]| {
        let b = b.first_chunk::<4>().copied().unwrap_or_default();
        if little { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) }
    };
    let (body, fields) = (u(&h[4..]) as usize, u(&h[12..]) as usize);
    if body > LONGEST || fields > LONGEST {
        return Err(bad("a message too long"));
    }
    let mut b = vec![0; fields.next_multiple_of(8) + body];
    s.read_exact(&mut b)?;
    let (f, body) = b.split_at(fields.next_multiple_of(8));
    Ok(answer(h[1], &f[..fields], body, u))
}

fn answer(kind: u8, f: &[u8], body: &[u8], u: impl Fn(&[u8]) -> u32) -> Option<(u32, Answer)> {
    let (mut to, mut sig, mut at) = (None, "", 0usize);
    while at < f.len() {
        let (code, n) = (f[at], *f.get(at + 1)? as usize);
        let kind = f.get(at + 2..at + 2 + n)?;
        at += n + 3;
        match kind {
            b"u" => {
                at = at.next_multiple_of(4);
                let v = u(f.get(at..at + 4)?);
                at += 4;
                if code == 5 {
                    to = Some(v);
                }
            }
            b"s" | b"o" => {
                at = at.next_multiple_of(4);
                at += 5 + u(f.get(at..at + 4)?) as usize;
            }
            b"g" => {
                let n = *f.get(at)? as usize;
                if code == 8 {
                    sig = std::str::from_utf8(f.get(at + 1..at + 1 + n)?).ok()?;
                }
                at += n + 2;
            }
            _ => return None,
        }
        at = at.next_multiple_of(8);
    }
    let a = match (kind, sig) {
        (2, "u") => Answer::Number(u(body.get(..4)?)),
        (2, "s") => Answer::Text(String::from_utf8_lossy(body.get(4..4 + u(body.get(..4)?) as usize)?).into()),
        (2, _) => Answer::Nothing,
        (3, _) => Answer::No,
        _ => return None,
    };
    Some((to?, a))
}

#[cfg(test)]
mod tests;
