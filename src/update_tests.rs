//! The updater against a server of its own on this machine, throwaway folders
//! and throwaway git repositories. Never the real ones.
use super::*;
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;

// ---- a small web server ----

#[derive(Clone, Copy, PartialEq)]
enum Mood {
    Fine,
    /// closes the connection after so many bytes of the file, once
    CutOnce(usize),
    CutAlways(usize),
    /// always sends the whole file
    NoRange(usize),
    /// stops sending and keeps the line open
    Hang(usize),
}

type Shelf = Arc<Mutex<HashMap<String, (Vec<u8>, Mood)>>>;

struct Server {
    files: Shelf,
    /// the requests, with their headers
    log: Arc<Mutex<Vec<String>>>,
    url: String,
}

fn answer(mut s: TcpStream, files: Shelf, log: Arc<Mutex<Vec<String>>>) {
    let mut req = String::new();
    let mut r = BufReader::new(s.try_clone().unwrap());
    while r.read_line(&mut req).is_ok_and(|n| n > 2) {}
    let name = req.split(' ').nth(1).unwrap_or("").trim_start_matches('/').to_string();
    let from = req.lines().find_map(|l| l.to_lowercase().strip_prefix("range: bytes=").and_then(|r| r.trim_end_matches('-').parse::<usize>().ok()));
    log.lock().unwrap().push(req);
    let Some((body, mood)) = files.lock().unwrap().get(&name).cloned() else {
        let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    };
    let from = if matches!(mood, Mood::NoRange(_)) { None } else { from };
    let part = &body[from.unwrap_or(0).min(body.len())..];
    let head = match from {
        Some(f) => format!("206 Partial Content\r\nContent-Range: bytes {f}-{}/{}", body.len() - 1, body.len()),
        None => "200 OK".into(),
    };
    let _ = write!(s, "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", part.len());
    let stop = match mood {
        Mood::Fine => part.len(),
        Mood::CutOnce(n) | Mood::NoRange(n) => {
            files.lock().unwrap().get_mut(&name).unwrap().1 = if mood == Mood::CutOnce(n) { Mood::Fine } else { Mood::NoRange(usize::MAX) };
            n
        }
        Mood::CutAlways(n) | Mood::Hang(n) => n,
    };
    let _ = s.write_all(&part[..stop.min(part.len())]);
    if matches!(mood, Mood::Hang(_)) {
        std::thread::sleep(Duration::from_secs(20));
    }
}

impl Server {
    fn new() -> Server {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let s = Server { files: Arc::default(), log: Arc::default(), url: format!("http://{}", l.local_addr().unwrap()) };
        let (files, log) = (s.files.clone(), s.log.clone());
        std::thread::spawn(move || {
            for c in l.incoming().flatten() {
                let (files, log) = (files.clone(), log.clone());
                std::thread::spawn(move || answer(c, files, log));
            }
        });
        s
    }

    fn put(&self, name: &str, b: &[u8], mood: Mood) {
        self.files.lock().unwrap().insert(name.into(), (b.to_vec(), mood));
    }

    fn mood(&self, name: &str, mood: Mood) {
        self.files.lock().unwrap().get_mut(name).unwrap().1 = mood;
    }

    fn net(&self, repo: &Path) -> Net {
        Net { files: self.url.clone(), repo: repo.display().to_string(), tools: vec![Tool::Curl, Tool::Wget], pause: Duration::from_millis(10) }
    }

    /// A release of `commit`, like packaging/manifest.sh makes it.
    fn release(&self, commit: &str, date: u64, before: &[&str]) -> Manifest {
        let body = program(commit);
        let file = |name: &str| File { name: name.into(), size: body.len() as u64, sha256: sha(&body) };
        let changes = [commit].into_iter().chain(before.iter().copied()).enumerate().map(|(i, c)| Change { commit: c.to_string(), date: date - i as u64, text: format!("Change {i}") });
        let m = Manifest { format: 1, commit: commit.into(), date, files: vec![file(APPIMAGE), file(BINARY)], changes: changes.collect() };
        self.put(APPIMAGE, &body, Mood::Fine);
        self.put(BINARY, &body, Mood::Fine);
        self.put(MANIFEST, &serde_json::to_vec(&m).unwrap(), Mood::Fine);
        m
    }
}

// ---- things to update ----

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("bosco-update-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d.canonicalize().unwrap())
    }

    /// Everything in `sub`, hidden files too.
    fn list(&self, sub: &str) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(self.0.join(sub)).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        v.sort();
        v
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Stands in for the game: says its version, and is 3 MB long.
fn program(commit: &str) -> Vec<u8> {
    let mut b = format!("#!/bin/sh\necho 'bosco-tech-fpv {commit} 1 JAN 2026'\nexit 0\n").into_bytes();
    b.extend((0..3_000_000u32).map(|i| b'a' + (i.wrapping_mul(2_654_435_761) >> 28) as u8));
    b
}

fn sha(b: &[u8]) -> String {
    let mut s = Sha256::new();
    s.add(b);
    s.hex()
}

fn id(c: char) -> String {
    c.to_string().repeat(40)
}

fn have(tool: &str) -> bool {
    let yes = Command::new(tool).arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok();
    if !yes {
        println!("SKIPPED: no {tool} here");
    }
    yes
}

fn file_of(name: &str, b: &[u8]) -> File {
    File { name: name.into(), size: b.len() as u64, sha256: sha(b) }
}

fn appimage(dir: &Dir, s: &Server, commit: &str) -> Site {
    let f = dir.0.join("My Bosco.AppImage");
    std::fs::write(&f, program(commit)).unwrap();
    make_runnable(&f).unwrap();
    Site { kind: Kind::AppImage(f), net: s.net(&dir.0), state: dir.0.join("state.json"), fits: true }
}

fn git(at: &Path, args: &[&str]) -> String {
    let o = Command::new("git").current_dir(at).args(["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "init.defaultBranch=main"]).args(args).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().into()
}

/// A repository with two versions and a checkout of the first one, whose
/// game is built. Returns the site and both commits.
fn checkout(dir: &Dir, s: &Server) -> (Site, String, String) {
    let hub = dir.0.join("hub");
    std::fs::create_dir(&hub).unwrap();
    git(&hub, &["init", "-q"]);
    std::fs::write(hub.join(".gitignore"), "/target\n").unwrap();
    std::fs::write(hub.join("Cargo.toml"), "").unwrap();
    let commit = |text: &str| {
        std::fs::write(hub.join("map"), text).unwrap();
        git(&hub, &["add", "."]);
        git(&hub, &["commit", "-qm", text]);
        git(&hub, &["rev-parse", "HEAD"])
    };
    let one = commit("one");
    git(&dir.0, &["clone", "-q", hub.to_str().unwrap(), "game"]);
    let two = commit("two");
    let bin = dir.0.join("game/target/release");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("bosco-tech-fpv"), program(&one)).unwrap();
    make_runnable(&bin.join("bosco-tech-fpv")).unwrap();
    let root = dir.0.join("game");
    let site = Site { kind: Site::kind_of(&bin.join("bosco-tech-fpv"), None, None), net: s.net(&hub), state: bin.join("update-state.json"), fits: true };
    assert_eq!(site.kind, Kind::Git(root));
    (site, one, two)
}

fn version_of(p: &Path) -> String {
    String::from_utf8_lossy(&std::fs::read(p).unwrap()).split_whitespace().nth(3).unwrap().into()
}

// ---- the parts ----

#[test]
fn sha256_is_right() {
    assert_eq!(sha(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    assert_eq!(sha(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert_eq!(sha(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"), "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");
    assert_eq!(sha(&vec![b'a'; 1_000_000]), "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
    // in pieces of any length it is the same
    let b = program("x");
    for n in [1, 55, 56, 63, 64, 65, 119, 120, 1000] {
        let mut s = Sha256::new();
        b[..5000].chunks(n).for_each(|c| s.add(c));
        assert_eq!(s.hex(), sha(&b[..5000]), "{n}");
    }
}

#[test]
fn a_manifest_is_only_taken_when_all_of_it_makes_sense() {
    let good = Server::new().release(&id('b'), 200, &[&id('a')]);
    let v = serde_json::to_value(&good).unwrap();
    let parse = |v: &serde_json::Value| Manifest::parse(&serde_json::to_vec(v).unwrap());
    assert_eq!(parse(&v), Some(good.clone()));
    let bad = |path: &str, x: serde_json::Value| {
        let mut v = v.clone();
        *v.pointer_mut(path).unwrap() = x.clone();
        assert_eq!(parse(&v), None, "{path} = {x}");
    };
    bad("/format", 2.into());
    bad("/commit", "main".into());
    bad("/commit", "--upload-pack=touch /tmp/x".into());
    bad("/commit", id('B').into());
    bad("/date", "today".into());
    bad("/date", (-5).into());
    bad("/files/0/size", 0.into());
    bad("/files/0/size", (1u64 << 40).into());
    bad("/files/1/sha256", "abc".into());
    bad("/files/1/name", "../../.bashrc".into());
    bad("/files", serde_json::json!([]));
    bad("/changes", "none".into());
    for b in [&b""[..], b"{", b"<html>Not found</html>", b"null", b"[1,2]", b"\xff\xfe\0", &b"[".repeat(100_000)] {
        assert_eq!(Manifest::parse(b), None);
    }
    // what is shown is cleaned, and a longer list cut
    let mut m = good;
    m.changes[0].text = "New\u{1b}[2J map\n\u{202e}$(id) \u{1f680}".into();
    m.changes.push(Change { commit: "; rm -rf".into(), date: 1, text: "x".into() });
    let m = Manifest::parse(&serde_json::to_vec(&m).unwrap()).unwrap();
    assert_eq!((m.changes[0].text.as_str(), m.changes.len()), ("New[2J map $(id)", 2));
    m.changes.iter().for_each(|c| assert!(version::is_commit(&c.commit)));
}

#[test]
fn which_version_is_newer() {
    let s = Server::new();
    let list = |ids: &str, date: u64| -> Vec<Change> { ids.chars().enumerate().map(|(i, c)| Change { commit: id(c), date: date - i as u64 * 10, text: c.to_string() }).collect() };
    let m = s.release(&id('d'), 200, &[&id('c'), &id('b')]);
    let names = |v: Vec<Change>| v.iter().map(|c| c.commit[..1].to_string()).collect::<String>();
    assert_eq!(compare(&list("dcb", 200), &m), Age::Same);
    assert_eq!(compare(&list("cba", 190), &m), Age::Newer);
    assert_eq!(names(m.news(&list("cba", 190))), "d");
    assert_eq!(names(m.news(&list("ba", 180))), "dc");
    // a list that does not reach back so far, and clocks that are wrong
    assert_eq!(compare(&list("a", 100), &m), Age::Newer);
    assert_eq!(names(m.news(&list("a", 100))), "dcb");
    assert_eq!(compare(&list("ba", 900), &m), Age::Newer, "the list knows better than the date");
    // ahead of what GitHub has ready
    assert_eq!(compare(&list("edc", 210), &m), Age::Older);
    assert_eq!(compare(&list("ed", 150), &m), Age::Older);
    assert_eq!(compare(&list("f", 300), &m), Age::Older);
    // built without git
    assert_eq!(compare(&[], &m), Age::Unknown);
    assert_eq!(names(m.news(&[])), "dcb");
}

#[test]
fn where_the_game_runs_from() {
    let d = Dir::new("kind");
    let f = d.0.join("x.AppImage");
    std::fs::write(&f, "").unwrap();
    let (mount, exe) = (d.0.join("mount"), d.0.join("mount/usr/bin/bosco-tech-fpv"));
    assert_eq!(Site::kind_of(&exe, Some(f.clone()), Some(mount.clone())), Kind::AppImage(f.clone()));
    // started from a terminal that is an AppImage itself
    assert_eq!(Site::kind_of(Path::new("/usr/bin/bosco-tech-fpv"), Some(f), Some(mount)), Kind::Other);
    assert_eq!(Site::kind_of(&exe, None, None), Kind::Other);
    let root = d.0.join("src");
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::write(root.join("Cargo.toml"), "").unwrap();
    assert_eq!(Site::kind_of(&root.join("target/release/bosco-tech-fpv"), None, None), Kind::Git(root.clone()));
    assert_eq!(Site::kind_of(&root.join("target/debug/bosco-tech-fpv"), None, None), Kind::Other);
    assert!(same_repo("git@github.com:23wert234-cell/Bosco-Tech-FPV.git", REPO));
    assert!(same_repo("https://github.com/23wert234-cell/bosco-tech-fpv/", REPO));
    assert!(!same_repo("https://github.com/someone/bosco-tech-fpv.git", REPO));
    assert!(!same_repo("https://example.com/23wert234-cell/bosco-tech-fpv.git", REPO) && !same_repo("", REPO));
}

#[test]
fn only_https_and_nothing_about_the_player() {
    let n = Net { files: FILES.into(), repo: REPO.into(), tools: vec![], pause: Duration::ZERO };
    assert!(n.files.starts_with("https://github.com/") && n.repo.starts_with("https://github.com/"));
    let args = |t: Tool| t.command(&format!("{}/{MANIFEST}", n.files), 7).get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ");
    let c = args(Tool::Curl);
    assert!(c.contains("--proto =https --proto-redir =https") && c.contains("-A bosco-tech-fpv-update ") && c.contains("-C 7 "), "{c}");
    assert!(args(Tool::Wget).contains("-U bosco-tech-fpv-update --start-pos=7"));
}

// ---- downloads ----

/// One download with each tool there is.
fn each_tool(name: &str, f: impl Fn(&Server, &Net, &Path)) {
    for (t, prog) in [(Tool::Curl, "curl"), (Tool::Wget, "wget")] {
        if have(prog) {
            let (d, s) = (Dir::new(&format!("{name}-{prog}")), Server::new());
            f(&s, &Net { tools: vec![t], ..s.net(&d.0) }, &d.0.join("part"));
        }
    }
}

#[test]
fn a_broken_download_is_taken_up_where_it_broke() {
    each_tool("resume", |s, net, to| {
        let b = program("x");
        s.put("f", &b, Mood::CutOnce(1_234_567));
        let job = Job::default();
        assert_eq!(net.file(&file_of("f", &b), to, &job), Ok(()));
        assert!(std::fs::read(to).unwrap() == b);
        assert_eq!((job.done.load(Relaxed), job.total.load(Relaxed)), (b.len() as u64, b.len() as u64));
        let log = s.log.lock().unwrap();
        assert_eq!(log.len(), 2);
        assert!(log[1].to_lowercase().contains("range: bytes="), "{}", log[1]);
        // and this is all the server learns
        let agent = |l: &str| l.to_lowercase().starts_with("user-agent:");
        assert!(log.iter().all(|r| r.lines().any(|l| agent(l) && l.ends_with(AGENT)) && !r.to_lowercase().contains("cookie")), "{log:?}");
    });
}

#[test]
fn a_server_that_can_only_start_over() {
    each_tool("norange", |s, net, to| {
        let b = program("x");
        s.put("f", &b, Mood::NoRange(1_000_000));
        assert_eq!(net.file(&file_of("f", &b), to, &Job::default()), Ok(()));
        assert!(std::fs::read(to).unwrap() == b);
    });
}

#[test]
fn what_does_not_arrive_whole_and_right_is_thrown_away() {
    each_tool("bad", |s, net, to| {
        let b = program("x");
        let good = file_of("f", &b);
        let try_with = |body: &[u8], mood: Mood, f: &File, want: Fail| {
            s.put("f", body, mood);
            assert_eq!(net.file(f, to, &Job::default()), Err(want));
            assert!(!to.exists(), "a rest stayed");
        };
        try_with(&b, Mood::CutAlways(5000), &good, Fail::Broken);
        try_with(&b, Mood::CutAlways(0), &good, Fail::Offline);
        let mut other = b.clone();
        other[2_000_000] ^= 1;
        try_with(&other, Mood::Fine, &good, Fail::Mismatch);
        try_with(&b[..b.len() - 1], Mood::Fine, &good, Fail::Mismatch);
        try_with(&[&b[..], b"x"].concat(), Mood::Fine, &good, Fail::Mismatch);
        try_with(b"", Mood::Fine, &good, Fail::Mismatch);
        try_with(&b, Mood::Fine, &File { name: "gone".into(), ..good.clone() }, Fail::NotReady);
        assert_eq!(net.manifest(&Job::default()), Err(Fail::NotReady));
        s.put(MANIFEST, b"<html>", Mood::Fine);
        assert_eq!(net.manifest(&Job::default()), Err(Fail::Unreadable));
        s.put(MANIFEST, &vec![b' '; 1 << 20], Mood::Fine);
        assert_eq!(net.manifest(&Job::default()), Err(Fail::Unreadable));
    });
}

#[test]
fn the_file_changes_on_the_server_in_the_middle() {
    each_tool("swap", |s, net, to| {
        // the first half of the old one, then the new one: once more, whole
        let (old, new) = (program("old"), program("new"));
        s.put("f", &old, Mood::CutOnce(1_000_000));
        let job = Job::default();
        std::thread::scope(|t| {
            t.spawn(|| {
                while job.done.load(Relaxed) == 0 {
                    std::thread::sleep(Duration::from_millis(1));
                }
                s.put("f", &new, Mood::Fine);
            });
            assert_eq!(Net { pause: Duration::from_millis(300), ..net.clone() }.file(&file_of("f", &new), to, &job), Ok(()));
        });
        assert!(std::fs::read(to).unwrap() == new);
    });
}

#[test]
fn nobody_there_and_no_tool() {
    let d = Dir::new("offline");
    let gone = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let net = Net { files: format!("http://{gone}"), ..Server::new().net(&d.0) };
    if have("curl") {
        assert_eq!(net.manifest(&Job::default()), Err(Fail::Offline));
    }
    assert_eq!(Net { tools: vec![], ..net }.manifest(&Job::default()), Err(Fail::NoTool));
}

#[test]
fn cancel_works_at_once_and_leaves_nothing() {
    each_tool("cancel", |s, net, to| {
        let b = program("x");
        s.put("f", &b, Mood::Hang(700_000));
        let job = Job::default();
        std::thread::scope(|t| {
            let r = t.spawn(|| net.file(&file_of("f", &b), to, &job));
            while job.done.load(Relaxed) < 600_000 {
                std::thread::sleep(Duration::from_millis(5));
            }
            let at = Instant::now();
            job.cancel();
            assert_eq!(r.join().unwrap(), Err(Fail::Cancelled));
            assert!(at.elapsed() < Duration::from_secs(2), "{:?}", at.elapsed());
        });
        assert!(!to.exists());
    });
}

// ---- the AppImage ----

#[test]
fn appimage_from_the_check_to_the_first_start() {
    if !have("curl") {
        return;
    }
    let (d, s) = (Dir::new("appimage"), Server::new());
    let (one, two) = (id('1'), id('2'));
    let site = appimage(&d, &s, &one);
    s.release(&two, 200, &[&one]);
    let m = site.check(&Job::default()).unwrap();
    assert_eq!(site.way(Some(&m)), Way::Ready);
    assert_eq!(site.last().1.as_ref(), Some(&m), "remembered for the next start");
    site.get(&m, &Job::default()).unwrap();
    let file = d.0.join("My Bosco.AppImage");
    assert_eq!(d.list(""), ["My Bosco.AppImage", "My Bosco.AppImage.old", "state.json"]);
    assert_eq!((version_of(&file), version_of(&d.0.join("My Bosco.AppImage.old"))), (two.clone(), one));
    assert!(runs(&file, &two));
    // it starts and gets to the menu: only now the old one goes
    assert_eq!(site.start(&two), Start::Go);
    assert_eq!(d.list("").len(), 3);
    site.started(&two);
    assert_eq!(d.list(""), ["My Bosco.AppImage", "state.json"]);
    // nothing comes back at later starts
    assert_eq!((site.start(&two), version_of(&file)), (Start::Go, two));
}

#[test]
fn a_new_version_that_never_gets_to_the_menu_is_taken_back() {
    if !have("curl") {
        return;
    }
    let (d, s) = (Dir::new("rollback"), Server::new());
    let (one, two) = (id('1'), id('2'));
    let site = appimage(&d, &s, &one);
    let m = s.release(&two, 200, &[&one]);
    site.get(&m, &Job::default()).unwrap();
    assert_eq!((site.start(&two), site.start(&two)), (Start::Go, Start::Go));
    assert_eq!(site.start(&two), Start::Again);
    assert_eq!(d.list(""), ["My Bosco.AppImage", "state.json"]);
    assert_eq!(version_of(&d.0.join("My Bosco.AppImage")), one);
    assert_eq!(site.start(&one), Start::Go);
    assert_eq!(site.last().2, Some(Fail::RolledBack.text()));
    assert_eq!(site.last().2, None, "said once");
}

#[test]
fn what_does_not_run_here_is_not_installed() {
    if !have("curl") {
        return;
    }
    let (d, s) = (Dir::new("wontrun"), Server::new());
    let site = appimage(&d, &s, &id('1'));
    let mut m = s.release(&id('2'), 200, &[]);
    for body in [&b"\x7fELF nonsense"[..], b"#!/bin/sh\nexit 1\n", b"#!/bin/sh\necho another version\n"] {
        s.put(APPIMAGE, body, Mood::Fine);
        m.files[0] = file_of(APPIMAGE, body);
        assert_eq!(site.get(&m, &Job::default()), Err(Fail::WontRun));
        assert_eq!(d.list(""), ["My Bosco.AppImage"]);
        assert_eq!(version_of(&d.0.join("My Bosco.AppImage")), id('1'));
    }
}

#[cfg(unix)]
#[test]
fn a_folder_that_can_not_be_written_to() {
    use std::os::unix::fs::PermissionsExt;
    let (d, s) = (Dir::new("readonly"), Server::new());
    let m = s.release(&id('2'), 200, &[]);
    let site = appimage(&d, &s, &id('1'));
    let mode = |m| std::fs::set_permissions(&d.0, PermissionsExt::from_mode(m)).unwrap();
    mode(0o555);
    // root may write everywhere
    let root = std::fs::File::create(d.0.join("probe")).is_ok();
    let r = site.get(&m, &Job::default());
    mode(0o755);
    if !root {
        assert_eq!(r, Err(Fail::NotWritable(d.0.clone())));
        assert!(Fail::NotWritable(d.0.clone()).text().contains(d.0.to_str().unwrap()));
        assert!(s.log.lock().unwrap().is_empty(), "found out before the download");
        assert_eq!(d.list(""), ["My Bosco.AppImage"]);
    }
    let site = Site { kind: Kind::AppImage("/proc/Bosco.AppImage".into()), ..site };
    assert_eq!(site.get(&m, &Job::default()), Err(Fail::NotWritable("/proc".into())));
}

#[test]
fn a_replacement_interrupted_at_any_point() {
    let (d, s) = (Dir::new("interrupted"), Server::new());
    let (one, two) = (id('1'), id('2'));
    let site = appimage(&d, &s, &one);
    let target = d.0.join("My Bosco.AppImage");
    let backup = d.0.join("My Bosco.AppImage.old");
    let pending = Some(Pending { commit: two.clone(), target: target.clone(), backup: backup.clone(), starts: 0 });
    // the power went off during the download
    let dead = d.0.join(".My Bosco.AppImage.4294967295-0.part");
    let alive = d.0.join(format!(".My Bosco.AppImage.{}-7.part", std::process::id()));
    std::fs::write(&dead, "half").unwrap();
    std::fs::write(&alive, "half").unwrap();
    assert_eq!(site.start(&one), Start::Go);
    assert!(!dead.exists() && alive.exists(), "another running game keeps its download");
    site.tidy();
    assert!(!alive.exists());
    // after the note, before the backup
    site.save(&Saved { pending: pending.clone(), ..Default::default() }).unwrap();
    assert_eq!(site.start(&one), Start::Go);
    assert_eq!(d.list(""), ["My Bosco.AppImage", "state.json"]);
    // after the backup, before the new file
    std::fs::hard_link(&target, &backup).unwrap();
    site.save(&Saved { pending: pending.clone(), ..Default::default() }).unwrap();
    assert_eq!(site.start(&one), Start::Go);
    assert_eq!(d.list(""), ["My Bosco.AppImage", "state.json"]);
    assert_eq!(version_of(&target), one);
    // a state file that is garbage stops nothing
    std::fs::write(&site.state, "{\"pending\":7").unwrap();
    assert_eq!(site.start(&one), Start::Go);
    // two updates without a start in between keep the one that has run
    for v in [&two, &id('3')] {
        let new = d.0.join("new");
        std::fs::write(&new, program(v)).unwrap();
        site.swap(&new, &target, v).unwrap();
    }
    assert_eq!((version_of(&target), version_of(&backup)), (id('3'), one));
}

// ---- the git checkout ----

#[test]
fn checkout_gets_the_ready_binary_and_exactly_its_commit() {
    if !have("curl") {
        return;
    }
    let (d, s) = (Dir::new("git"), Server::new());
    let (site, one, two) = checkout(&d, &s);
    let (game, bin) = (d.0.join("game"), d.0.join("game/target/release/bosco-tech-fpv"));
    s.release(&two, 200, &[&one]);
    // main is one further than the release: its build is on the way
    let hub = d.0.join("hub");
    std::fs::write(hub.join("map"), "three").unwrap();
    git(&hub, &["commit", "-qam", "three"]);
    let own = |c: &str| vec![Change { commit: c.into(), date: 1, text: String::new() }];
    // the player's own unknown files are no obstacle
    std::fs::write(game.join("options.json"), "mine").unwrap();

    let m = site.check(&Job::default()).unwrap();
    assert_eq!(site.way(Some(&m)), Way::Ready);
    site.get(&m, &Job::default()).unwrap();
    // LATER: the running game still has its files
    assert_eq!((git(&game, &["rev-parse", "HEAD"]), version_of(&bin)), (one.clone(), one.clone()));
    assert_eq!(std::fs::read_to_string(game.join("map")).unwrap(), "one");
    assert_eq!(d.list("game/target/release"), [".bosco-tech-fpv.new", "bosco-tech-fpv", "update-state.json"]);
    // the next start puts it in place and starts it
    assert_eq!(site.start(&one), Start::Again);
    assert_eq!((git(&game, &["rev-parse", "HEAD"]), version_of(&bin)), (two.clone(), two.clone()));
    assert_eq!(std::fs::read_to_string(game.join("map")).unwrap(), "two");
    assert_eq!(std::fs::read_to_string(game.join("options.json")).unwrap(), "mine");
    assert_eq!(site.start(&two), Start::Go);
    site.started(&two);
    assert_eq!(d.list("game/target/release"), ["bosco-tech-fpv", "update-state.json"]);
    assert_eq!(git(&game, &["status", "--porcelain", "--untracked-files=no"]), "");
    // same version, but there is more to come
    assert!(site.in_the_making(&own(&two), &m));
    git(&hub, &["reset", "-q", "--hard", &two]);
    assert!(!site.in_the_making(&own(&two), &m));
}

#[test]
fn work_in_the_checkout_is_never_touched() {
    if !have("curl") {
        return;
    }
    let (d, s) = (Dir::new("dirty"), Server::new());
    let (site, one, two) = checkout(&d, &s);
    let game = d.0.join("game");
    let m = s.release(&two, 200, &[&one]);
    // the whole state of the folder, before and after
    let look = || (git(&game, &["rev-parse", "HEAD"]), git(&game, &["status", "--porcelain", "--branch"]), std::fs::read_to_string(game.join("map")).unwrap(), d.list("game/target/release"));
    let refused = |t: Tree| {
        let before = look();
        assert_eq!(site.get(&m, &Job::default()), Err(Fail::Tree(t.clone())));
        let after = look();
        assert_eq!((&before.0, &before.2, &before.3), (&after.0, &after.2, &after.3), "{t:?}");
        t
    };
    // changed files
    std::fs::write(game.join("map"), "my map").unwrap();
    assert!(matches!(site.way(Some(&m)), Way::Build(_)));
    refused(Tree::Changed);
    // compiling here is offered, and git refuses to overwrite the file
    assert!(matches!(site.build(&Job::default()), Err(Fail::Git(_))));
    assert_eq!(std::fs::read_to_string(game.join("map")).unwrap(), "my map");
    // even one that is only staged
    git(&game, &["add", "map"]);
    refused(Tree::Changed);
    // commits of its own
    git(&game, &["commit", "-qm", "mine"]);
    refused(Tree::Ahead);
    assert_eq!(site.build(&Job::default()), Err(Fail::Tree(Tree::Ahead)));
    // another branch, and none
    git(&game, &["checkout", "-qb", "my-map"]);
    assert!(matches!(site.way(Some(&m)), Way::No(_)));
    refused(Tree::Branch("my-map".into()));
    git(&game, &["checkout", "-q", "--detach", &one]);
    refused(Tree::Branch("(none)".into()));
    assert!(matches!(site.build(&Job::default()), Err(Fail::Tree(Tree::Branch(_)))));
    // a fork
    git(&game, &["checkout", "-q", "main"]);
    git(&game, &["reset", "-q", "--hard", &one]);
    git(&game, &["remote", "set-url", "origin", "https://example.invalid/fork.git"]);
    refused(Tree::Foreign);
    git(&game, &["remote", "set-url", "origin", d.0.join("hub").to_str().unwrap()]);
    // pulled by hand to something newer than what is ready
    let old = s.release(&one, 100, &[]);
    git(&game, &["pull", "-q", "--ff-only"]);
    assert_eq!(site.get(&old, &Job::default()), Err(Fail::Tree(Tree::Beyond)));
    // another kind of computer, or no release yet: only compiling
    assert!(matches!(Site { fits: false, ..site.clone() }.way(Some(&m)), Way::Build(_)));
    assert!(matches!(site.way(None), Way::Build(_)));
}

/// The slow way, with a program of one line instead of the game.
#[test]
fn compiling_here_keeps_changed_files() {
    if !have("cargo") {
        return;
    }
    let (d, s) = (Dir::new("build"), Server::new());
    let (site, _, _) = checkout(&d, &s);
    let (hub, game) = (d.0.join("hub"), d.0.join("game"));
    std::fs::write(hub.join("Cargo.toml"), "[package]\nname = \"bosco-tech-fpv\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\n").unwrap();
    std::fs::create_dir(hub.join("src")).unwrap();
    std::fs::write(hub.join("src/main.rs"), "fn main() { println!(\"compiled\") }").unwrap();
    git(&hub, &["add", "."]);
    git(&hub, &["commit", "-qm", "three"]);
    // changed by hand, and not part of the new version
    std::fs::write(game.join(".gitignore"), "/target\nmine\n").unwrap();
    assert_eq!(site.build(&Job::default()), Ok(()));
    let out = Command::new(game.join("target/release/bosco-tech-fpv")).output().unwrap();
    assert_eq!(out.stdout, b"compiled\n");
    assert_eq!(std::fs::read_to_string(game.join(".gitignore")).unwrap(), "/target\nmine\n");
    // and code that does not compile
    std::fs::write(hub.join("src/main.rs"), "fn main() {").unwrap();
    git(&hub, &["commit", "-qam", "four"]);
    assert!(matches!(site.build(&Job::default()), Err(Fail::Build(_))));
    assert!(game.join("target/release/bosco-tech-fpv").exists(), "the old one stays");
}

#[test]
fn work_begun_after_the_download_wins_too() {
    if !have("curl") {
        return;
    }
    let (d, s) = (Dir::new("late"), Server::new());
    let (site, one, two) = checkout(&d, &s);
    let (game, bin) = (d.0.join("game"), d.0.join("game/target/release/bosco-tech-fpv"));
    let m = s.release(&two, 200, &[&one]);
    site.get(&m, &Job::default()).unwrap();
    std::fs::write(game.join("map"), "my map").unwrap();
    assert_eq!(site.start(&one), Start::Go);
    assert_eq!((version_of(&bin), std::fs::read_to_string(game.join("map")).unwrap()), (one.clone(), "my map".into()));
    assert_eq!(d.list("game/target/release"), ["bosco-tech-fpv", "update-state.json"]);
    assert_eq!(site.last().2, Some(Tree::Changed.text()));
    git(&game, &["checkout", "-q", "map"]);

    // the waiting file was damaged
    site.get(&m, &Job::default()).unwrap();
    std::fs::write(game.join("target/release/.bosco-tech-fpv.new"), "junk").unwrap();
    assert_eq!(site.apply(), Err(Fail::Mismatch));
    assert_eq!((git(&game, &["rev-parse", "HEAD"]), version_of(&bin)), (one.clone(), one.clone()));

    // interrupted between git and the binary: the next start goes on
    site.get(&m, &Job::default()).unwrap();
    git(&game, &["merge", "-q", "--ff-only", &two]);
    let mut saved = site.load();
    let backup = beside(&bin, "bosco-tech-fpv.old".into());
    std::fs::hard_link(&bin, &backup).unwrap();
    saved.pending = Some(Pending { commit: two.clone(), target: bin.clone(), backup, starts: 0 });
    site.save(&saved).unwrap();
    assert_eq!(site.start(&one), Start::Again);
    assert_eq!(version_of(&bin), two);
    // and right after the rename, before the note about it
    let mut again = site.load();
    again.staged = saved.staged;
    site.save(&again).unwrap();
    assert_eq!(site.start(&two), Start::Go);
    site.started(&two);
    assert_eq!(d.list("game/target/release"), ["bosco-tech-fpv", "update-state.json"]);
}

#[test]
fn a_release_that_is_just_being_replaced() {
    if !have("curl") {
        return;
    }
    let (d, s) = (Dir::new("publishing"), Server::new());
    let (one, two) = (id('1'), id('2'));
    let site = appimage(&d, &s, &one);
    let m = s.release(&two, 200, &[&one]);
    // the manifest is taken away first
    s.files.lock().unwrap().remove(MANIFEST);
    assert_eq!(site.check(&Job::default()), Err(Fail::NotReady));
    // somebody has read it just before: no file, then one of the next release
    s.files.lock().unwrap().remove(APPIMAGE);
    assert_eq!(site.get(&m, &Job::default()), Err(Fail::NotReady));
    s.put(APPIMAGE, &program(&id('3')), Mood::Fine);
    assert_eq!(site.get(&m, &Job::default()), Err(Fail::Mismatch));
    assert_eq!(version_of(&d.0.join("My Bosco.AppImage")), one);
    // TRY AGAIN reads the new manifest
    s.release(&id('3'), 300, &[&two, &one]);
    s.mood(APPIMAGE, Mood::CutOnce(100_000));
    let m = site.check(&Job::default()).unwrap();
    site.get(&m, &Job::default()).unwrap();
    assert_eq!(version_of(&d.0.join("My Bosco.AppImage")), id('3'));
}

#[test]
fn every_failure_says_what_to_do() {
    let trees = [Tree::Changed, Tree::Branch("x".into()), Tree::Ahead, Tree::Beyond, Tree::Foreign, Tree::NoGit];
    let all = [Fail::Offline, Fail::Broken, Fail::NotReady, Fail::Mismatch, Fail::Unreadable, Fail::NoTool, Fail::NoSpace, Fail::NotWritable("/x".into()), Fail::WontRun, Fail::RolledBack, Fail::NoRestart];
    for t in all.iter().map(Fail::text).chain(trees.iter().map(Tree::text)) {
        assert!((20..190).contains(&t.len()) && t.ends_with('.') && version::clean(&t, 200) == t, "{t}");
    }
}

// ---- RESTART NOW; the other half of it is in tests/restart.rs ----

#[cfg(unix)]
#[test]
fn a_restart_starts_the_new_version_and_waits_for_its_answer() {
    let (d, s) = (Dir::new("relaunch"), Server::new());
    let site = appimage(&d, &s, &id('1'));
    let target = d.0.join("My Bosco.AppImage");
    let put = |body: &str| {
        // like an update does it, never into a file that runs
        let new = d.0.join("new");
        std::fs::write(&new, format!("#!/bin/sh\n{body}\n")).unwrap();
        make_runnable(&new).unwrap();
        std::fs::rename(&new, &target).unwrap();
    };
    put("echo ready; echo \"$1 $2\" >\"$0.said\"; cat >/dev/null; echo end >\"$0.end\"");
    assert_eq!(site.relaunch(), Ok(()));
    let said = d.0.join("My Bosco.AppImage.said");
    let until = Instant::now() + Duration::from_secs(5);
    while std::fs::read_to_string(&said).map_or(true, |t| t.is_empty()) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(std::fs::read_to_string(&said).unwrap(), format!("{RELAY} {}\n", std::process::id()));
    assert!(!d.0.join("My Bosco.AppImage.end").exists(), "it knows that this process still runs");
    // one that dies, one that hangs, none at all: the game goes on and says so
    put("exit 1");
    assert_eq!(site.relaunch(), Err(Fail::NoRestart));
    put("echo $$ >\"$0.pid\"; exec sleep 600");
    assert_eq!(site.relaunch(), Err(Fail::NoRestart));
    let pid = std::fs::read_to_string(d.0.join("My Bosco.AppImage.pid")).unwrap();
    assert!(!alive(pid.trim().parse().unwrap()));
    std::fs::remove_file(&target).unwrap();
    assert_eq!(site.relaunch(), Err(Fail::NoRestart));
}

/// A disk without hard links is full in the middle of the copy: half a file
/// must not be taken for the version that is known to run.
#[test]
fn a_backup_that_was_cut_off_is_none() {
    let d = Dir::new("halfbackup");
    let (target, backup) = (d.0.join("Bosco"), d.0.join("Bosco.old"));
    std::fs::write(&target, "the whole game").unwrap();
    let no: By<()> = |_, _| Err(std::io::ErrorKind::PermissionDenied.into());
    let full: By<u64> = |_, to| {
        std::fs::write(to, "the wh").unwrap();
        Err(std::io::ErrorKind::StorageFull.into())
    };
    assert_eq!(keep_old(&target, &backup, no, full).unwrap_err().kind(), std::io::ErrorKind::StorageFull);
    assert_eq!(d.list(""), ["Bosco"], "swap() would keep it");
    keep_old(&target, &backup, no, |a, b| std::fs::copy(a, b)).unwrap();
    assert_eq!(std::fs::read(&backup).unwrap(), b"the whole game");
    assert_eq!(d.list(""), ["Bosco", "Bosco.old"]);
}
