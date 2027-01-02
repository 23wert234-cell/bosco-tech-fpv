//! Multiplayer server of Bosco Tech FPV: native TCP and WebSocket on one
//! port, see docs/PROTOCOL.md. A thread reads and a thread writes for every
//! client, so a slow one only ever waits for itself.
mod proto;
mod maps;
mod room;
mod solid;
#[cfg(test)]
mod tests;
mod votes;
mod web;
mod ws;

use proto::*;
use room::{checks::Check, Msg, Out, World, DATA};
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_millis(33);

struct Config {
    /// room of clients that ask for the server's default
    mode: u8,
    web: Option<PathBuf>,
    max_conns: usize,
    max_per_ip: usize,
    /// believe X-Forwarded-For
    proxy: bool,
    hello_timeout: Duration,
    idle_timeout: Duration,
    /// Dogfight and mini games: bots join until there are this many pilots, and their level
    bots: usize,
    /// the same for the mini games
    mini_bots: usize,
    /// ... and for FRONT, where the server flies them itself
    front_bots: usize,
    bot_level: u8,
    check: Check,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            mode: 1,
            web: None,
            max_conns: 512,
            max_per_ip: 32,
            proxy: false,
            hello_timeout: Duration::from_secs(10),
            idle_timeout: Duration::from_secs(30),
            bots: 0,
            mini_bots: 4,
            front_bots: 12,
            bot_level: MIXED,
            check: Check::On,
        }
    }
}

struct Server {
    cfg: Config,
    start: Instant,
    world: Mutex<World>,
    conns: Mutex<HashMap<IpAddr, usize>>,
}

/// One connection of an address, counted as long as this lives.
struct Slot<'a>(&'a Server, IpAddr);
impl Drop for Slot<'_> {
    fn drop(&mut self) {
        let mut c = self.0.conns.lock().unwrap();
        if let Some(n) = c.get_mut(&self.1) {
            *n -= 1;
            if *n == 0 {
                c.remove(&self.1);
            }
        }
    }
}

impl Server {
    fn now(&self) -> u32 {
        self.start.elapsed().as_millis() as u32
    }

    fn slot(&self, ip: IpAddr, limit: usize) -> Option<Slot<'_>> {
        // an IPv6 user has a whole /64
        let ip = match ip.to_canonical() {
            IpAddr::V6(a) => IpAddr::V6((u128::from(a) >> 64 << 64).into()),
            v4 => v4,
        };
        let mut c = self.conns.lock().unwrap();
        let n = c.entry(ip).or_default();
        if *n >= limit {
            return None;
        }
        *n += 1;
        Some(Slot(self, ip))
    }
}

/// Buffered reading with a deadline for the whole piece, so that sending a
/// byte now and then doesn't hold a connection open.
struct Input {
    s: TcpStream,
    buf: Vec<u8>,
}

impl Input {
    fn fill(&mut self, until: Instant) -> io::Result<()> {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.s.set_read_timeout(Some(left))?;
        let mut b = [0; 2048];
        match self.s.read(&mut b) {
            Ok(0) => Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => {
                self.buf.extend(&b[..n]);
                Ok(())
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => Ok(()),
            Err(e) => Err(e),
        }
    }

    fn take(&mut self, n: usize, until: Instant) -> io::Result<Vec<u8>> {
        while self.buf.len() < n {
            self.fill(until)?;
        }
        let rest = self.buf.split_off(n);
        Ok(std::mem::replace(&mut self.buf, rest))
    }

    /// up to and without the empty line
    fn head(&mut self, until: Instant) -> io::Result<Vec<u8>> {
        loop {
            if let Some(i) = self.buf.windows(4).position(|w| w == b"\r\n\r\n") {
                let mut h = self.take(i + 4, until)?;
                h.truncate(i);
                return Ok(h);
            }
            if self.buf.len() > 8192 {
                return Err(bad());
            }
            self.fill(until)?;
        }
    }

    /// The next protocol message; None when the client says goodbye.
    fn message(&mut self, ws: bool, out: &Out, until: Instant) -> io::Result<Option<Vec<u8>>> {
        if !ws {
            let n = self.take(2, until)?;
            let n = u16::from_le_bytes([n[0], n[1]]) as usize;
            return if n == 0 || n > MAX_C2S { Err(bad()) } else { self.take(n, until).map(Some) };
        }
        let mut whole: Option<Vec<u8>> = None;
        loop {
            let h = self.take(2, until)?;
            let (fin, op, len) = (h[0] & 0x80 != 0, h[0] & 15, (h[1] & 127) as usize);
            // clients must mask, and no extension was agreed on
            if h[1] & 0x80 == 0 || h[0] & 0x70 != 0 || len == 127 {
                return Err(bad());
            }
            let len = if len == 126 {
                let l = self.take(2, until)?;
                u16::from_be_bytes([l[0], l[1]]) as usize
            } else {
                len
            };
            if len + whole.as_ref().map_or(0, Vec::len) > MAX_C2S {
                return Err(bad());
            }
            let mask = self.take(4, until)?;
            let mut data = self.take(len, until)?;
            for (i, b) in data.iter_mut().enumerate() {
                *b ^= mask[i % 4];
            }
            match op {
                8.. if !fin || len > 125 => return Err(bad()),
                8 => {
                    data.truncate(2);
                    out.push(8, data.into());
                    return Ok(None);
                }
                9 => out.push(10, data.into()),
                10 => {}
                2 if whole.is_none() => whole = Some(data),
                0 if whole.is_some() => whole.as_mut().unwrap().extend(data),
                _ => return Err(bad()),
            }
            if op < 8 && fin {
                return Ok(whole);
            }
        }
    }
}

fn bad() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

/// Writes what is queued until the queue is closed.
fn write_out(mut s: TcpStream, out: &Out, ws: bool) {
    let _ = s.set_write_timeout(Some(Duration::from_secs(10)));
    let mut buf = Vec::new();
    while let Some(msgs) = out.take() {
        buf.clear();
        for (op, m) in msgs {
            put(&mut buf, ws, op, &m);
        }
        if s.write_all(&buf).is_err() {
            out.close();
            let _ = s.shutdown(Shutdown::Both);
        }
    }
    let _ = s.shutdown(Shutdown::Write);
}

fn put(buf: &mut Vec<u8>, ws: bool, op: u8, m: &Msg) {
    if ws {
        buf.extend(ws::header(op, m.len()));
    } else if op == DATA {
        buf.extend((m.len() as u16).to_le_bytes());
    } else {
        return;
    }
    buf.extend(&m[..]);
}

fn play(srv: &Server, mut input: Input, ws: bool) -> io::Result<()> {
    let out = Arc::new(Out::new(input.s.try_clone()?));
    let s = input.s.try_clone()?;
    std::thread::scope(|scope| {
        let o = &*out;
        std::thread::Builder::new().stack_size(128 << 10).spawn_scoped(scope, move || write_out(s, o, ws))?;
        let r = session(srv, &mut input, ws, &out);
        out.close();
        // closing with unread input would reset the connection and lose the
        // last message
        let until = Instant::now() + Duration::from_secs(1);
        while r.is_ok() && input.fill(until).is_ok() {
            input.buf.clear();
        }
        r
    })
}

fn session(srv: &Server, input: &mut Input, ws: bool, out: &Arc<Out>) -> io::Result<()> {
    let reject = |code: u8, why: &str| {
        out.send(&S2C::Reject { code, why: why.into() });
        Ok(())
    };
    let Some(m) = input.message(ws, out, Instant::now() + srv.cfg.hello_timeout)? else { return Ok(()) };
    let Some(C2S::Hello { version, mode, key, name, craft, caps, arms }) = C2S::decode(&m) else {
        return reject(R_BAD, "NOT A GAME CLIENT");
    };
    if version != VERSION {
        let who = if version < VERSION { "GAME" } else { "SERVER" };
        return reject(R_VERSION, &format!("PLEASE UPDATE THE {who} (PROTOCOL {version}, SERVER {VERSION})"));
    }
    let mode = if mode < MODES { mode } else { srv.cfg.mode };
    let joined = srv.world.lock().unwrap().join(mode, key, &name, craft, caps, arms, out.clone(), srv.now());
    let id = match joined {
        Ok(id) => id,
        Err((code, why)) => return reject(code, why),
    };
    let mut errors = 0;
    let r = loop {
        match input.message(ws, out, Instant::now() + srv.cfg.idle_timeout) {
            Ok(None) => break Ok(()),
            Err(e) if e.kind() == io::ErrorKind::InvalidData => break reject(R_BAD, "BAD MESSAGE"),
            Err(e) => break Err(e),
            Ok(Some(m)) => match C2S::decode(&m) {
                Some(m) => {
                    if !srv.world.lock().unwrap().message(mode, id, m, srv.now()) {
                        break reject(R_FLOOD, "TOO MANY MESSAGES");
                    }
                }
                None => {
                    errors += 1;
                    if errors >= 20 {
                        break reject(R_BAD, "BAD MESSAGES");
                    }
                }
            },
        }
    };
    srv.world.lock().unwrap().leave(mode, id, out, srv.now());
    r
}

fn serve(srv: &Server, s: TcpStream, ip: IpAddr) -> io::Result<()> {
    // a proxy's own address says nothing about its users
    let Some(_slot) = srv.slot(ip, if srv.cfg.proxy { usize::MAX } else { srv.cfg.max_per_ip }) else { return Ok(()) };
    s.set_nodelay(true)?;
    s.set_write_timeout(Some(Duration::from_secs(20)))?;
    let mut input = Input { s, buf: Vec::new() };
    let first = Instant::now() + srv.cfg.hello_timeout;
    while input.buf.len() < 4 {
        input.fill(first)?;
    }
    if input.buf[..4] == TCP_MAGIC {
        input.take(4, first)?;
        return play(srv, input, false);
    }
    loop {
        let head = input.head(Instant::now() + srv.cfg.hello_timeout)?;
        let mut s = input.s.try_clone()?;
        let Some(req) = web::Request::parse(&head) else {
            let close = web::Request::parse(b"GET / HTTP/1.1\r\nConnection: close").unwrap();
            return web::reply(&mut s, &close, "400 Bad Request", "", "Bad request\n");
        };
        let body = req.header("content-length");
        let body = if body.is_empty() { 0 } else { body.parse().map_err(|_| bad())? };
        if body > 4096 || !req.header("transfer-encoding").is_empty() {
            return web::reply(&mut s, &req, "413 Payload Too Large", "", "Too large\n");
        }
        let body = input.take(body, Instant::now() + srv.cfg.hello_timeout)?;
        match req.path.as_str() {
            "/ws" => {
                let key = req.header("sec-websocket-key");
                if req.method != "GET" || !req.has("upgrade", "websocket") || key.is_empty() || req.header("sec-websocket-version") != "13" {
                    web::reply(&mut s, &req, "426 Upgrade Required", "Upgrade: websocket\r\nSec-WebSocket-Version: 13\r\n", "WebSocket only\n")?;
                    continue;
                }
                let user = req.header("x-forwarded-for").rsplit(',').next().and_then(|a| a.trim().parse().ok()).filter(|_| srv.cfg.proxy);
                let _slot = match user.map(|ip| srv.slot(ip, srv.cfg.max_per_ip)) {
                    Some(None) => return web::reply(&mut s, &req, "429 Too Many Requests", "", "Too many connections\n"),
                    x => x,
                };
                s.write_all(
                    format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n", ws::accept(key))
                        .as_bytes(),
                )?;
                return play(srv, input, true);
            }
            "/sync" | "/vote" | "/vote/set" | "/vote/roll" | "/leave" | "/blast" | "/blasts" => old_game(srv, &mut s, &req, &body)?,
            _ if !matches!(req.method.as_str(), "GET" | "HEAD") => web::reply(&mut s, &req, "405 Method Not Allowed", "Allow: GET, HEAD\r\n", "Not allowed\n")?,
            "/health" => health(srv, &mut s, &req)?,
            _ => {
                let found = match &srv.cfg.web {
                    Some(root) => web::send_file(&mut s, root, &req)?,
                    None => false,
                };
                if !found && req.path == "/" {
                    health(srv, &mut s, &req)?;
                } else if !found {
                    web::reply(&mut s, &req, "404 Not Found", "", "Not found\n")?;
                }
            }
        }
        if !req.keep_alive() {
            return Ok(());
        }
    }
}

/// The game before protocol 2.
fn old_game(srv: &Server, s: &mut TcpStream, req: &web::Request, body: &[u8]) -> io::Result<()> {
    let mode = match req.param::<String>("mode").unwrap_or_default().to_ascii_uppercase().as_str() {
        "RACING" => 0,
        "FREESTYLE" => 1,
        "KAMIKAZE" => 2,
        _ => srv.cfg.mode,
    };
    let id = req.param("id").unwrap_or(0);
    let room = req.param("room").unwrap_or(0);
    let mut w = srv.world.lock().unwrap();
    let now = srv.now();
    let (status, answer) = match (req.method.as_str(), req.path.as_str()) {
        ("POST", "/sync") => match w.old_sync(mode, body, now) {
            Some(b) => ("200 OK", b),
            None => ("503 Service Unavailable", Vec::new()),
        },
        ("POST", "/leave") => {
            w.old_leave(id, now);
            ("200 OK", b"OK\n".to_vec())
        }
        ("POST", "/vote") => ("200 OK", w.old_vote(mode, req.param("choice").map(|c| (id, c)), now).into()),
        // maps change by vote only
        ("POST", "/vote/set") => ("403 Forbidden", w.old_vote(mode, None, now).into()),
        ("GET", "/vote" | "/vote/roll") => ("200 OK", w.old_vote(mode, None, now).into()),
        ("POST", "/blast") => {
            let pos = ["x", "y", "z"].map(|k| req.param(k).unwrap_or(f32::NAN));
            ("200 OK", w.old_blast(mode, id, room, pos, now).into())
        }
        ("GET", "/blasts") => ("200 OK", w.old_blasts(mode, room, req.param("since").unwrap_or(0)).into()),
        _ => ("404 Not Found", b"Not Found\n".to_vec()),
    };
    drop(w);
    web::reply(s, req, status, "", answer)
}

fn health(srv: &Server, s: &mut TcpStream, req: &web::Request) -> io::Result<()> {
    let n = srv.world.lock().unwrap().players();
    web::reply(s, req, "200 OK", "", &format!("Bosco Tech FPV multiplayer server OK, protocol {VERSION}, {n} pilots online\n"))
}

/// Runs in the background for as long as the program does.
fn start(bind: &str, cfg: Config) -> io::Result<SocketAddr> {
    let listener = TcpListener::bind(bind)?;
    let addr = listener.local_addr()?;
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
    let world = World::new(seed).with_bots(cfg.bots, cfg.bot_level).with_mini_bots(cfg.mini_bots).with_front_bots(cfg.front_bots, cfg.bot_level).with_check(cfg.check, maps::data).with_targets(maps::rounds);
    let srv = Arc::new(Server { cfg, start: Instant::now(), world: Mutex::new(world), conns: Mutex::default() });
    let ticker = srv.clone();
    std::thread::spawn(move || {
        let mut next = Instant::now();
        for tick in 0u32.. {
            next = (next + TICK).max(Instant::now());
            std::thread::sleep(next - Instant::now());
            ticker.world.lock().unwrap().tick(ticker.now(), tick);
        }
    });
    std::thread::spawn(move || loop {
        let Ok((s, peer)) = listener.accept() else {
            // out of file descriptors: some will be back soon
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        if srv.conns.lock().unwrap().values().sum::<usize>() >= srv.cfg.max_conns {
            continue;
        }
        let srv = srv.clone();
        let _ = std::thread::Builder::new().stack_size(256 << 10).spawn(move || {
            let _ = serve(&srv, s, peer.ip());
        });
    });
    Ok(addr)
}

fn main() {
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let num = |k: &str, d: usize| var(k).and_then(|v| v.parse().ok()).unwrap_or(d);
    let bind = var("MP_BIND").unwrap_or_else(|| "0.0.0.0:7777".into());
    let d = Config::default();
    let mode = match var("MP_MODE").unwrap_or_default().trim().to_ascii_uppercase().as_str() {
        "RACING" => 0,
        "KAMIKAZE" => 2,
        // also on a DOGFIGHT or MINIGAMES server: its clients ask for that mode, those
        // that don't couldn't play it
        _ => 1,
    };
    let wanted = var("MP_BOT_LEVEL").unwrap_or_default().trim().to_ascii_uppercase();
    let level = LEVELS.iter().position(|l| *l == wanted).map_or(d.bot_level, |l| l as u8);
    if !wanted.is_empty() && LEVELS[level as usize] != wanted {
        eprintln!("MP_BOT_LEVEL {wanted}: not one of {}", LEVELS.join(", "));
    }
    let wanted = var("MP_CHECK").unwrap_or_default().trim().to_ascii_lowercase();
    let check = match wanted.as_str() {
        "off" | "0" => Check::Off,
        "log" => Check::Log,
        _ => d.check,
    };
    if !matches!(wanted.as_str(), "" | "off" | "0" | "log" | "on" | "1") {
        eprintln!("MP_CHECK {wanted}: not one of on, log, off");
    }
    let cfg = Config {
        mode,
        web: var("MP_WEB_DIR").map(PathBuf::from),
        max_conns: num("MP_MAX_CONNS", d.max_conns),
        max_per_ip: num("MP_MAX_PER_IP", d.max_per_ip),
        proxy: var("MP_TRUST_PROXY").is_some_and(|v| v == "1"),
        bots: num("MP_BOTS", d.bots),
        mini_bots: num("MP_MINI_BOTS", d.mini_bots),
        front_bots: num("MP_FRONT_BOTS", d.front_bots),
        bot_level: level,
        check,
        ..d
    };
    if let Some(w) = cfg.web.as_ref().filter(|w| !w.is_dir()) {
        eprintln!("MP_WEB_DIR {} is not a directory", w.display());
    }
    match start(&bind, cfg) {
        Ok(a) => println!("Bosco Tech FPV multiplayer server, protocol {VERSION}, listening on {a} (TCP and WebSocket)"),
        Err(e) => {
            eprintln!("cannot listen on {bind}: {e}");
            std::process::exit(1);
        }
    }
    loop {
        std::thread::park();
    }
}
