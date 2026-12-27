//! A real server on localhost with real connections.
use super::*;
use std::fs;

struct Client {
    input: Input,
    ws: bool,
    id: u16,
}

fn soon() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

fn hello(mode: u8, name: &str) -> Vec<u8> {
    C2S::Hello { version: VERSION, mode, key: name.bytes().map(u64::from).sum(), name: name.into(), craft: [5, 1, 2, 0, 0, 0, 0, 1, 1, 0, 2], caps: 0, arms: [0; 2] }.encode()
}

impl Client {
    fn raw(addr: SocketAddr) -> Client {
        Client { input: Input { s: TcpStream::connect(addr).unwrap(), buf: Vec::new() }, ws: false, id: 0 }
    }

    fn open(addr: SocketAddr, ws: bool) -> Client {
        let mut c = Client { ws, ..Client::raw(addr) };
        if ws {
            c.write(b"GET /ws?mode=RACING HTTP/1.1\r\nHost: x\r\nConnection: keep-alive, Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n");
            let head = String::from_utf8(c.input.head(soon()).unwrap()).unwrap();
            assert!(head.starts_with("HTTP/1.1 101") && head.contains("s3pPLMBiTxaQ9kYGzzhZRbK+xOo="), "{head}");
        } else {
            c.write(&TCP_MAGIC);
        }
        c
    }

    fn join(addr: SocketAddr, ws: bool, mode: u8, name: &str) -> Client {
        let mut c = Client::open(addr, ws);
        c.send(&hello(mode, name));
        let S2C::Welcome { id, .. } = c.recv().unwrap() else { panic!() };
        c.id = id;
        c
    }

    fn write(&mut self, b: &[u8]) {
        let _ = self.input.s.write_all(b);
    }

    fn frame(&mut self, first: u8, m: &[u8]) {
        let mut f = vec![first];
        if m.len() < 126 {
            f.push(0x80 | m.len() as u8);
        } else {
            f.push(0x80 | 126);
            f.extend((m.len() as u16).to_be_bytes());
        }
        f.extend([1, 2, 3, 4]);
        f.extend(m.iter().enumerate().map(|(i, b)| b ^ [1, 2, 3, 4][i % 4]));
        self.write(&f);
    }

    fn send(&mut self, m: &[u8]) {
        if self.ws {
            self.frame(0x82, m);
        } else {
            self.write(&[&(m.len() as u16).to_le_bytes(), m].concat());
        }
    }

    fn recv_raw(&mut self) -> io::Result<(u8, Vec<u8>)> {
        if self.ws {
            let h = self.input.take(2, soon())?;
            assert!(h[0] & 0x80 != 0 && h[1] & 0x80 == 0);
            let n = if h[1] == 126 {
                let l = self.input.take(2, soon())?;
                u16::from_be_bytes([l[0], l[1]]) as usize
            } else {
                h[1] as usize
            };
            return Ok((h[0] & 15, self.input.take(n, soon())?));
        }
        let n = self.input.take(2, soon())?;
        Ok((2, self.input.take(u16::from_le_bytes([n[0], n[1]]) as usize, soon())?))
    }

    fn recv(&mut self) -> io::Result<S2C> {
        let (op, m) = self.recv_raw()?;
        assert_eq!(op, 2);
        Ok(S2C::decode(&m).expect("valid message"))
    }

    fn until<T>(&mut self, f: impl Fn(S2C) -> Option<T>) -> T {
        loop {
            if let Some(t) = f(self.recv().unwrap()) {
                return t;
            }
        }
    }

    fn pose(&mut self, t: u32, x: f32) {
        self.send(&C2S::State(State { t, epoch: 1, pos: [x, 1.0, 2.0], rot: [0.0, 0.0, 0.0, 1.0], ..Default::default() }).encode());
    }

    /// everything until the server closes, or `None` if it doesn't
    fn closed(&mut self) -> Option<Vec<S2C>> {
        let mut v = Vec::new();
        loop {
            match self.recv_raw() {
                Ok((2, m)) => v.push(S2C::decode(&m).unwrap()),
                Ok(_) => {}
                Err(e) if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) => return None,
                Err(_) => return Some(v),
            }
        }
    }

    fn http(&mut self, req: &str) -> (String, Vec<u8>) {
        self.write(req.replace('\n', "\r\n").as_bytes());
        let head = String::from_utf8(self.input.head(soon()).unwrap()).unwrap() + "\r\n";
        let n = head.split("Content-Length: ").nth(1).map_or(0, |l| l.split("\r\n").next().unwrap().parse().unwrap());
        (head, self.input.take(n, soon()).unwrap())
    }
}

fn server() -> SocketAddr {
    start("127.0.0.1:0", Config::default()).unwrap()
}

#[test]
fn native_and_websocket_clients_see_each_other() {
    let addr = server();
    let mut all: Vec<Client> = (0..8).map(|i| Client::join(addr, i % 2 == 1, 1, &format!("P{i}"))).collect();
    let ids: Vec<u16> = all.iter().map(|c| c.id).collect();
    let mut other = Client::join(addr, false, 0, "RACER");
    for (i, c) in all.iter_mut().enumerate() {
        c.pose(0, i as f32);
    }
    for c in &mut all {
        let (mut names, mut seen) = (HashMap::new(), HashMap::new());
        while names.len() < 8 || seen.len() < 8 {
            match c.recv().unwrap() {
                S2C::Player { id, name, craft, .. } => {
                    assert_eq!(craft[..3], [5, 1, 2]);
                    names.insert(id, name);
                }
                S2C::States { list, .. } => seen.extend(list.iter().map(|(id, s)| (*id, s.pos[0]))),
                _ => {}
            }
        }
        for (i, id) in ids.iter().enumerate() {
            assert_eq!((names[id].as_str(), seen[id]), (format!("P{i}").as_str(), i as f32));
        }
    }
    // the clock, chat, and leaving
    all[1].send(&C2S::Ping { t: 77, rtt: 12 }.encode());
    assert_eq!(all[1].until(|m| if let S2C::Pong { t, .. } = m { Some(t) } else { None }), 77);
    all[2].send(&C2S::Chat("hi\u{1b}".into()).encode());
    assert_eq!(all[3].until(|m| if let S2C::Chat { id, text } = m { Some((id, text)) } else { None }), (ids[2], "hi".into()));
    drop(all.remove(0));
    assert_eq!(all[0].until(|m| if let S2C::Left(id) = m { Some(id) } else { None }), ids[0]);
    // the other room heard nothing of it
    other.send(&C2S::Ping { t: 1, rtt: 0 }.encode());
    other.until(|m| match m {
        S2C::Pong { .. } => Some(()),
        S2C::Chat { .. } | S2C::States { .. } | S2C::Left(_) => panic!("{m:?}"),
        _ => None,
    });
}

#[test]
fn websocket_control_frames_and_fragments() {
    let mut c = Client::join(server(), true, 1, "WEB");
    c.frame(0x89, b"beat");
    loop {
        let (op, m) = c.recv_raw().unwrap();
        if op == 10 {
            assert_eq!(m, b"beat");
            break;
        }
    }
    let m = C2S::Ping { t: 5, rtt: 0 }.encode();
    c.frame(0x02, &m[..3]);
    c.frame(0x8a, b"");
    c.frame(0x80, &m[3..]);
    c.until(|m| matches!(m, S2C::Pong { t: 5, .. }).then_some(()));
    c.frame(0x88, &[3, 232]);
    loop {
        let (op, m) = c.recv_raw().unwrap();
        if op == 8 {
            assert_eq!(m, [3, 232]);
            break;
        }
    }
}

#[test]
fn slow_client_holds_up_nobody() {
    let addr = server();
    let lazy = Client::join(addr, false, 1, "LAZY");
    let mut lazy_ws = Client::join(addr, true, 1, "TRICKLE");
    let mut a = Client::join(addr, false, 1, "A");
    let mut b = Client::join(addr, true, 1, "B");
    // half a message, then silence
    lazy_ws.write(&[0x82, 0xff]);
    let begin = Instant::now();
    let mut worst = Duration::ZERO;
    for i in 1..=60 {
        let sent = Instant::now();
        a.pose(i * 33, i as f32);
        b.until(|m| if let S2C::States { list, .. } = m { list.iter().any(|(id, s)| *id == a.id && s.pos[0] == i as f32).then_some(()) } else { None });
        worst = worst.max(sent.elapsed());
    }
    assert!(worst < Duration::from_millis(500), "{worst:?} after {:?}", begin.elapsed());
    drop(lazy);
}

#[test]
fn hostile_clients_are_dropped_and_the_server_lives() {
    let cfg = Config { hello_timeout: Duration::from_millis(400), idle_timeout: Duration::from_millis(1500), ..Config::default() };
    let addr = start("127.0.0.1:0", cfg).unwrap();
    let is_bad = |v: Option<Vec<S2C>>| matches!(v.as_deref(), Some([.., S2C::Reject { code: R_BAD, .. }]));
    // no HELLO, garbage, wrong first message
    let mut c = Client::open(addr, false);
    assert!(c.closed().is_some_and(|v| v.is_empty()), "silence");
    let mut c = Client::raw(addr);
    c.write(&[0xff; 9000]);
    assert!(c.closed().is_some());
    for ws in [false, true] {
        let mut c = Client::open(addr, ws);
        c.send(&C2S::Vote(1).encode());
        assert!(is_bad(c.closed()));
        // another version gets an answer it can read
        let mut c = Client::open(addr, ws);
        c.send(&[1, 1, 0, 9, 9]);
        let Some([S2C::Reject { code: R_VERSION, why }]) = c.closed().as_deref().map(|v| <&[S2C; 1]>::try_from(v).unwrap().clone()) else { panic!() };
        assert!(why.contains("UPDATE THE GAME"));
        // malformed messages are forgiven a few times, not for ever
        let mut c = Client::join(addr, ws, 1, "BAD");
        for i in 0..20u8 {
            c.send(&[i | 0x40, i, 0xff]);
        }
        assert!(is_bad(c.closed()));
        // flood
        let mut c = Client::join(addr, ws, 1, "FLOOD");
        for _ in 0..3000 {
            c.send(&[0]);
        }
        assert!(matches!(c.closed().as_deref(), Some([.., S2C::Reject { code: R_FLOOD, .. }])));
        // silence after joining
        let mut c = Client::join(addr, ws, 1, "ASLEEP");
        assert!(c.closed().is_some());
    }
    let mut c = Client::join(addr, false, 1, "HUGE");
    c.write(&[0xff, 0xff, 1, 2, 3]);
    assert!(c.closed().is_some());
    for frame in [&[0x82, 5, 1, 2, 3, 4, 5][..], &[0x82, 0xff, 0, 0, 0, 1], &[0x82, 0xfe, 0xff, 0xff], &[0x81, 0x80, 0, 0, 0, 0], &[0xc2, 0x80, 0, 0, 0, 0], &[0x80, 0x80, 0, 0, 0, 0], &[0x09, 0x80, 0, 0, 0, 0]] {
        let mut c = Client::join(addr, true, 1, "FRAMES");
        c.write(frame);
        assert!(c.closed().is_some(), "{frame:x?}");
    }
    for req in ["GET / HTTP/1.1 x\n\n", "GET /ws HTTP/1.1\nno colon\n\n", "\n\n\n\n", "POST / HTTP/1.1\nContent-Length: -1\n\n", "POST / HTTP/1.1\nContent-Length: 99999999999\n\n"] {
        let mut c = Client::raw(addr);
        c.write(req.replace('\n', "\r\n").as_bytes());
        let mut rest = Vec::new();
        c.input.s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        if let Err(e) = c.input.s.read_to_end(&mut rest) {
            assert!(!matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut), "{req:?} stays open");
        }
    }
    let mut c = Client::join(addr, false, 1, "OK");
    c.pose(0, 1.0);
    let me = c.id;
    c.until(|m| if let S2C::States { list, .. } = m { (list[0].0 == me).then_some(()) } else { None });
}

#[test]
fn a_pilot_who_falls_silent_no_longer_counts_for_the_vote() {
    let cfg = Config { idle_timeout: Duration::from_millis(700), ..Config::default() };
    let addr = start("127.0.0.1:0", cfg).unwrap();
    for mode in 0..3 {
        let mut a = Client::join(addr, false, mode, "ACE");
        let _silent = Client::join(addr, true, mode, "GONE");
        a.send(&C2S::Vote(1).encode());
        let want = a.until(|m| if let S2C::Map { epoch: 1, votes: [0, 1, 0], online: 2, candidates, .. } = m { Some(candidates[1].clone()) } else { None });
        // this one goes on talking
        let (mut s, m) = (a.input.s.try_clone().unwrap(), C2S::Nop.encode());
        std::thread::spawn(move || {
            while s.write_all(&[&(m.len() as u16).to_le_bytes(), &m[..]].concat()).is_ok() {
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let end = soon();
        loop {
            assert!(Instant::now() < end, "mode {mode}: the vote was not counted again");
            if let S2C::Map { epoch: 2, online: 1, current, .. } = a.recv().unwrap() {
                assert_eq!(current, want);
                break;
            }
        }
    }
}

#[test]
fn connections_per_address_are_limited() {
    let addr = start("127.0.0.1:0", Config { max_per_ip: 3, ..Config::default() }).unwrap();
    let mut three: Vec<Client> = (0..3).map(|i| Client::join(addr, false, 1, &format!("N{i}"))).collect();
    let mut c = Client::open(addr, false);
    assert!(c.closed().is_some());
    three.pop();
    std::thread::sleep(Duration::from_millis(300));
    Client::join(addr, false, 1, "N4");
    // behind a proxy the address it reports counts
    let addr = start("127.0.0.1:0", Config { max_per_ip: 1, proxy: true, ..Config::default() }).unwrap();
    let up = |ip: &str| {
        let mut c = Client::raw(addr);
        let (h, _) = c.http(&format!("GET /ws HTTP/1.1\nX-Forwarded-For: 9.9.9.9, {ip}\nConnection: Upgrade\nUpgrade: websocket\nSec-WebSocket-Version: 13\nSec-WebSocket-Key: abc\n\n"));
        (h.split(' ').nth(1).unwrap().to_string(), c)
    };
    let (a, _keep) = up("1.2.3.4");
    assert_eq!([a, up("1.2.3.4").0, up("1.2.3.5").0], ["101", "429", "101"]);
}

#[test]
fn http_files_old_clients_and_traversal() {
    let root = std::env::temp_dir().join(format!("bosco_web_{}", std::process::id()));
    let www = root.join("www");
    fs::create_dir_all(www.join("sub")).unwrap();
    for (f, text) in [
        ("secret.txt", "secret"),
        ("www/index.html", "<html>"),
        ("www/game.wasm", "plain wasm"),
        ("www/game.wasm.br", "br"),
        ("www/game.wasm.gz", "gz"),
        ("www/a b.js", "js"),
        ("www/.hidden", "secret"),
        ("www/sub/index.html", "sub"),
    ] {
        fs::write(root.join(f), text).unwrap();
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.join("secret.txt"), www.join("link.txt")).unwrap();
    let addr = start("127.0.0.1:0", Config { web: Some(www), ..Config::default() }).unwrap();
    // one connection for all
    let mut c = Client::raw(addr);
    let (h, b) = c.http("GET / HTTP/1.1\n\n");
    assert!(h.starts_with("HTTP/1.1 200") && h.contains("text/html") && b == b"<html>");
    let (h, b) = c.http("GET /game.wasm?v=2 HTTP/1.1\n\n");
    assert!(h.contains("Content-Type: application/wasm\r\n") && !h.contains("Content-Encoding") && b == b"plain wasm");
    let (h, b) = c.http("GET /game.wasm HTTP/1.1\nAccept-Encoding: gzip, deflate, br;q=0.5\n\n");
    assert!(h.contains("Content-Type: application/wasm\r\n") && h.contains("Content-Encoding: br\r\n") && b == b"br");
    let tag = h.split("ETag: ").nth(1).unwrap().split("\r\n").next().unwrap().to_string();
    let (h, b) = c.http("GET /game.wasm HTTP/1.1\nAccept-Encoding: gzip, br;q=0\n\n");
    assert!(h.contains("Content-Encoding: gzip\r\n") && b == b"gz");
    let (h, b) = c.http(&format!("GET /game.wasm HTTP/1.1\nAccept-Encoding: br\nIf-None-Match: {tag}\n\n"));
    assert!(h.starts_with("HTTP/1.1 304") && b.is_empty());
    assert_eq!(c.http("GET /a%20b.js HTTP/1.1\n\n").1, b"js");
    assert_eq!(c.http("GET /sub/ HTTP/1.1\n\n").1, b"sub");
    for path in ["/../secret.txt", "/%2e%2e/secret.txt", "/sub/../../secret.txt", "/..%2fsecret.txt", "/%2e%2e%2fsecret.txt", "/..\\secret.txt", "/.hidden", "/link.txt", "/%00", "/%zz", "//etc/passwd", "secret.txt", "/none"] {
        let (h, b) = c.http(&format!("GET {path} HTTP/1.1\n\n"));
        assert!(h.starts_with("HTTP/1.1 404") && b == b"Not found\n", "{path}: {h}");
    }
    assert!(c.http("GET /health HTTP/1.1\n\n").1.starts_with(b"Bosco Tech FPV"));
    assert!(c.http("GET /ws HTTP/1.1\n\n").0.starts_with("HTTP/1.1 426"));
    assert!(c.http("DELETE / HTTP/1.1\n\n").0.starts_with("HTTP/1.1 405"));
    // the version 1 game
    let old = |id: char| format!("POST /sync?mode=KAMIKAZE HTTP/1.1\nContent-Length: 44\n\nBTMP{id}{}", "\0".repeat(39));
    let (h, b) = c.http(&old('A'));
    assert!(h.starts_with("HTTP/1.1 200") && h.contains("keep-alive") && b.is_empty());
    let (_, b) = c.http("GET /vote?mode=KAMIKAZE HTTP/1.1\n\n");
    assert!(b.starts_with(b"{\"mode\":\"KAMIKAZE\",\"current\":\"QuarryWorks\"") && b.ends_with(b"\"online\":1,\"needed\":1,\"solo_control\":false,\"changed\":false}\n"));
    assert_eq!(c.http("GET /blasts?mode=KAMIKAZE&room=5&since=3 HTTP/1.1\n\n").1, b"{\"seq\":3,\"blasts\":[]}\n");
    assert_eq!(c.http("POST /blast?mode=KAMIKAZE&id=65&x=nan HTTP/1.1\n\n").1, b"{\"seq\":0}\n");
    assert!(c.http("POST /vote/set?id=65&map=Paris HTTP/1.1\n\n").0.starts_with("HTTP/1.1 403"));
    let (_, b) = c.http("POST /vote?mode=KAMIKAZE&id=65&choice=1 HTTP/1.1\n\n");
    assert!(b.ends_with(b"\"changed\":true}\n") && !b.starts_with(b"{\"mode\":\"KAMIKAZE\",\"current\":\"QuarryWorks\""));
    assert_eq!(c.http("POST /leave?id=65 HTTP/1.1\n\n").1, b"OK\n");
    assert!(c.http("GET /vote?mode=RACING HTTP/1.1\nConnection: close\n\n").0.contains("Connection: close"));
    let _ = fs::remove_dir_all(root);
}
