//! The client against a small bus of its own, which knows the two services,
//! forgets what a connection asked for when it ends, and can be rude.
use super::*;
use std::collections::HashMap;
use std::os::unix::net::UnixListener;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct State {
    /// cookies in force, with the service and the connection
    held: HashMap<u32, (usize, u32)>,
    calls: Vec<String>,
    /// who has the names; none: it does not run
    owner: [Option<&'static str>; 2],
    /// answers nothing any more
    silent: bool,
}

struct Bus(Arc<Mutex<State>>, std::path::PathBuf);

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.1);
    }
}

fn text(b: &[u8], at: usize) -> String {
    let n = u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize;
    String::from_utf8(b[at + 4..at + 4 + n].to_vec()).unwrap()
}

/// Serial, member, destination and body of a call.
fn called(s: &mut UnixStream) -> Option<(u32, String, String, Vec<u8>)> {
    let mut h = [0; 16];
    s.read_exact(&mut h).ok()?;
    let u = |i: usize| u32::from_le_bytes(h[i..i + 4].try_into().unwrap());
    assert_eq!((h[0], h[1], h[2] & 2, h[3]), (b'l', 1, 2, 1));
    let mut f = vec![0; (u(12) as usize).next_multiple_of(8)];
    let mut body = vec![0; u(4) as usize];
    s.read_exact(&mut f).ok()?;
    s.read_exact(&mut body).ok()?;
    let (mut at, mut what, mut name) = (0, String::new(), String::new());
    while at < u(12) as usize {
        match f[at] {
            8 => at += 6 + f[at + 4] as usize,
            code => {
                let t = text(&f, at + 4);
                at += 9 + t.len();
                match code {
                    3 => what = t,
                    6 => name = t,
                    _ => {}
                }
            }
        }
        at = at.next_multiple_of(8);
    }
    Some((u(8), what, name, body))
}

/// An answer to `to`; `kind` 2 is a result, 3 an error, 4 a signal.
fn say(s: &mut UnixStream, kind: u8, to: u32, a: &Answer) {
    let (sig, body) = match a {
        Answer::Number(n) => ("u", n.to_le_bytes().to_vec()),
        Answer::Text(t) => ("s", { let mut b = Vec::new(); put(&mut b, t); b }),
        _ => ("", vec![]),
    };
    let mut m = vec![b'l', kind, 1, 1];
    m.extend((body.len() as u32).to_le_bytes());
    m.extend(7u32.to_le_bytes());
    m.extend([0; 4]);
    m.extend([5, 1, b'u', 0]);
    m.extend(to.to_le_bytes());
    m.extend([7, 1, b's', 0]);
    put(&mut m, "org.freedesktop.DBus");
    if !sig.is_empty() {
        pad(&mut m, 8);
        m.extend([8, 1, b'g', 0, 1, sig.as_bytes()[0], 0]);
    }
    let n = (m.len() - 16) as u32;
    m[12..16].copy_from_slice(&n.to_le_bytes());
    pad(&mut m, 8);
    m.extend(body);
    let _ = s.write_all(&m);
}

fn serve(mut s: UnixStream, st: &Mutex<State>, conn: u32) -> Option<()> {
    let mut auth = Vec::new();
    while !auth.ends_with(b"BEGIN\r\n") {
        let mut b = [0];
        s.read_exact(&mut b).ok()?;
        auth.push(b[0]);
        if auth.ends_with(b"\r\n") && auth.starts_with(b"\0AUTH EXTERNAL ") && !auth.windows(2).rev().skip(1).any(|w| w == b"\r\n") {
            s.write_all(b"OK 1234deadbeef\r\n").ok()?;
        }
    }
    while let Some((serial, what, name, body)) = called(&mut s) {
        let mut st = st.lock().unwrap();
        if st.silent {
            continue;
        }
        let which = |n: &str| SERVICES.iter().position(|s| s[0] == n);
        let a = match &what[..] {
            "Hello" => {
                // the bus talks unasked too
                say(&mut s, 4, 0, &Answer::Text(":1.5".into()));
                Answer::Text(":1.5".into())
            }
            "GetNameOwner" => which(&text(&body, 0)).and_then(|i| st.owner[i]).map_or(Answer::No, |o| Answer::Text(o.into())),
            "Inhibit" => {
                let i = which(&name).unwrap();
                assert!(st.owner[i].is_some() && text(&body, 0) == "BOSCO TECH FPV");
                let cookie = 1337 + st.calls.len() as u32;
                st.held.insert(cookie, (i, conn));
                Answer::Number(cookie)
            }
            "UnInhibit" => {
                let c = u32::from_le_bytes(body[..4].try_into().unwrap());
                assert_eq!(st.held.remove(&c).unwrap(), (which(&name).unwrap(), conn), "that cookie is of this service");
                Answer::Nothing
            }
            _ => Answer::No,
        };
        if what != "GetNameOwner" && what != "Hello" {
            st.calls.push(format!("{what} {name}"));
        }
        say(&mut s, if a == Answer::No { 3 } else { 2 }, serial, &a);
    }
    st.lock().unwrap().held.retain(|_, h| h.1 != conn);
    Some(())
}

impl Bus {
    fn new(name: &str) -> Bus {
        let p = std::env::temp_dir().join(format!("bosco bus-{}-{name}", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let (l, st) = (UnixListener::bind(&p).unwrap(), Arc::new(Mutex::new(State { owner: [Some(":1.2"), Some(":1.3")], ..State::default() })));
        let to = st.clone();
        std::thread::spawn(move || {
            for (i, c) in l.incoming().flatten().enumerate() {
                let to = to.clone();
                std::thread::spawn(move || serve(c, &to, i as u32));
            }
        });
        Bus(st, p)
    }

    fn at(&self) -> Vec<SocketAddr> {
        let a = parse(&format!("tcp:host=x;unix:path={},guid=12", self.1.to_str().unwrap().replace(' ', "%20")));
        assert_eq!(a.len(), 1);
        a
    }

    fn held(&self) -> Vec<usize> {
        let mut v: Vec<_> = self.0.lock().unwrap().held.values().map(|h| h.0).collect();
        v.sort();
        v
    }

    fn until(&self, want: &[usize]) {
        let end = Instant::now() + Duration::from_secs(10);
        while self.held() != want {
            assert!(Instant::now() < end, "{:?} instead of {want:?}, {:?}", self.held(), self.0.lock().unwrap().calls);
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

#[test]
fn both_services_are_asked_and_let_go() {
    let b = Bus::new("both");
    let to = start(b.at());
    for _ in 0..3 {
        to.send(true).unwrap();
        b.until(&[0, 1]);
        to.send(false).unwrap();
        b.until(&[]);
    }
    let calls = b.0.lock().unwrap().calls.clone();
    assert_eq!(calls.len(), 12, "asked once each time, and let go: {calls:?}");
}

/// The game crashes: its connection ends and with it all it asked for.
#[test]
fn the_end_of_the_connection_leaves_nothing() {
    let b = Bus::new("end");
    let mut l = Link::open(&b.at()[0]).unwrap();
    assert!(l.hold().unwrap());
    assert!(!l.hold().unwrap(), "not twice");
    b.until(&[0, 1]);
    drop(l);
    b.until(&[]);
}

#[test]
fn a_service_that_starts_again_or_later_is_asked_too() {
    let b = Bus::new("again");
    b.0.lock().unwrap().owner[1] = None;
    let to = start(b.at());
    to.send(true).unwrap();
    b.until(&[0]);
    {
        let mut s = b.0.lock().unwrap();
        s.held.clear();
        s.owner = [Some(":1.9"), Some(":1.3")];
    }
    b.until(&[0, 1]);
    to.send(false).unwrap();
    b.until(&[]);
}

/// Nothing of this may hold up a frame, whatever the bus does.
#[test]
fn nobody_waits_for_the_bus() {
    let b = Bus::new("mute");
    b.0.lock().unwrap().silent = true;
    let dead = SocketAddr::from_pathname("/nowhere/bus").unwrap();
    for at in [vec![], vec![dead], b.at()] {
        let t = Instant::now();
        let to = start(at);
        for i in 0..1000 {
            let _ = to.send(i % 2 == 0);
        }
        assert!(t.elapsed() < Duration::from_millis(200), "{:?}", t.elapsed());
    }
    // a bus that comes to its senses is used
    let to = start(b.at());
    to.send(true).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    b.0.lock().unwrap().silent = false;
    b.until(&[0, 1]);
}

#[test]
fn nonsense_from_the_bus_is_survived() {
    let mut good = call(3, SERVICES[0], "Inhibit", &Args::Text(&["a", "b"]));
    good[1] = 2;
    let mut r = 1u32;
    for _ in 0..50_000 {
        let mut m = good.clone();
        for _ in 0..3 {
            r = r.wrapping_mul(1664525).wrapping_add(1013904223);
            let i = (r >> 8) as usize % m.len();
            m[i] = (r >> 24) as u8;
        }
        let _ = read(&mut &m[..]);
    }
    assert_eq!(parse("unix:abstract=/tmp/dbus-x,guid=1;unix:path=/run/user/1000/bus;unix:path=%2;autolaunch:").len(), 2);
}
