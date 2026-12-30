//! Updates without compiling: GitHub builds every version of main and puts
//! the AppImage, the plain Linux binary and a manifest (`update.json`, see
//! packaging/manifest.sh) into one release. This module compares, downloads,
//! checks and puts in place; update_page.rs is what the player sees of it.
//!
//!   AppImage      the new file is renamed over the old one, which stays as
//!                 `.old` until the new version has run once
//!   git checkout  the binary waits as `.bosco-tech-fpv.new`; at the restart,
//!                 or the next start, the checkout moves to exactly its commit
//!                 and it takes its place. A running game keeps its files.
//!
//! RESTART NOW starts the new version as a second process without a window.
//! That waits until this game has ended and then starts the game (`relaunch`,
//! `relay`), so no window, driver or sound device is taken over half used.
//!
//! Nothing in here touches uncommitted or unpublished work.
use crate::version::{self, Change};
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant, SystemTime};

const REPO: &str = "https://github.com/23wert234-cell/bosco-tech-fpv.git";
const FILES: &str = "https://github.com/23wert234-cell/bosco-tech-fpv/releases/download/appimage-latest";
const MANIFEST: &str = "update.json";
const APPIMAGE: &str = "Bosco-Tech-FPV-x86_64.AppImage";
const BINARY: &str = "bosco-tech-fpv-linux-x86_64";
const AGENT: &str = "bosco-tech-fpv-update";
/// between two quiet checks
pub const CHECK_EVERY: u64 = 4 * 3600;
/// starts a new version gets to reach the menu before the old one is back
const TRIES: u32 = 2;

// ---- manifest -------------------------------------------------------------

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct File {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Manifest {
    pub format: u32,
    pub commit: String,
    pub date: u64,
    pub files: Vec<File>,
    /// the newest first, the first one is `commit`
    pub changes: Vec<Change>,
}

impl Manifest {
    /// None if anything about it is odd.
    pub fn parse(b: &[u8]) -> Option<Manifest> {
        let mut m: Manifest = serde_json::from_slice(b).ok()?;
        let sane = |f: &File| {
            (1..=1 << 30).contains(&f.size) && f.sha256.len() == 64 && f.sha256.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
        };
        if m.format != 1 || !version::is_commit(&m.commit) || !m.files.iter().all(sane) {
            return None;
        }
        // the names are fixed; nothing from outside becomes a path or address
        m.file(APPIMAGE).and(m.file(BINARY))?;
        m.changes.truncate(100);
        m.changes.retain(|c| version::is_commit(&c.commit));
        m.changes.iter_mut().for_each(|c| c.text = version::clean(&c.text, 160));
        Some(m)
    }

    fn file(&self, name: &str) -> Option<&File> {
        self.files.iter().find(|f| f.name == name)
    }

    /// What is in it that `own` has not.
    pub fn news(&self, own: &[Change]) -> Vec<Change> {
        let Some(o) = own.first() else { return self.changes.clone() };
        let known = self.changes.iter().position(|c| c.commit == o.commit);
        let n = known.unwrap_or_else(|| self.changes.iter().take_while(|c| c.date > o.date).count());
        self.changes[..n].to_vec()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Age {
    Same,
    /// the manifest has a newer version
    Newer,
    /// this version is newer than the manifest's
    Older,
    /// this version does not know its commit
    Unknown,
}

pub fn compare(own: &[Change], m: &Manifest) -> Age {
    let Some(o) = own.first() else { return Age::Unknown };
    if o.commit == m.commit {
        Age::Same
    } else if m.changes.iter().any(|c| c.commit == o.commit) {
        Age::Newer
    } else if own.iter().any(|c| c.commit == m.commit) || m.date <= o.date {
        Age::Older
    } else {
        Age::Newer
    }
}

// ---- what can go wrong ----------------------------------------------------

#[derive(Clone, PartialEq, Debug)]
pub enum Fail {
    Cancelled,
    Offline,
    Broken,
    /// no manifest or file there: a new release is just being put together
    NotReady,
    /// not the file the manifest speaks of
    Mismatch,
    Unreadable,
    NoTool,
    NoSpace,
    NotWritable(PathBuf),
    /// the downloaded program does not start here
    WontRun,
    Tree(Tree),
    Git(&'static str),
    Build(&'static str),
    /// the new version never got to the menu, the old one is back
    RolledBack,
    /// it is in place, but nothing could be started
    NoRestart,
}

impl Fail {
    /// What happened, and what to do.
    pub fn text(&self) -> String {
        match self {
            Fail::Cancelled => "Cancelled. Nothing was changed.".into(),
            Fail::Offline => "GitHub can't be reached. Check the internet connection and try again.".into(),
            Fail::Broken => "The connection broke off during the download. Try again.".into(),
            Fail::NotReady => "The newest version is being put online right now. Try again in about ten minutes.".into(),
            Fail::Mismatch => "The downloaded file is not the announced one, so it was thrown away. Try again in a few minutes.".into(),
            Fail::Unreadable => "The answer from GitHub makes no sense to this version. Try again later, or download the game again from GitHub.".into(),
            Fail::NoTool => "The download needs the program curl or wget. Install one of them and try again.".into(),
            Fail::NoSpace => "The disk is full. Free some space and try again.".into(),
            Fail::NotWritable(p) => format!("The game may not write to {}. Move it to a folder of your own, start it there and try again.", p.display()),
            Fail::WontRun => "The ready-made version does not start on this system, so the old one stays.".into(),
            Fail::Tree(t) => t.text(),
            Fail::Git(s) | Fail::Build(s) => (*s).into(),
            Fail::NoRestart => "The new version is installed, but the game can't start it by itself. Close the game and start it again.".into(),
            Fail::RolledBack => "The new version did not start properly, so the old one is back. Try again when there is a newer one.".into(),
        }
    }
}

fn disk(e: std::io::Error, at: &Path) -> Fail {
    match e.kind() {
        std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded => Fail::NoSpace,
        _ => Fail::NotWritable(at.parent().unwrap_or(at).to_path_buf()),
    }
}

// ---- SHA-256 --------------------------------------------------------------

/// FIPS 180-4; nothing in Cargo.lock has it.
struct Sha256 {
    h: [u32; 8],
    rest: Vec<u8>,
    len: u64,
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3,
    0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
    0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
    0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

impl Sha256 {
    fn new() -> Self {
        let h = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
        Self { h, rest: Vec::new(), len: 0 }
    }

    fn add(&mut self, b: &[u8]) {
        self.len += b.len() as u64;
        self.rest.extend_from_slice(b);
        let whole = self.rest.len() / 64 * 64;
        for block in self.rest[..whole].chunks_exact(64) {
            Self::block(&mut self.h, block);
        }
        self.rest.drain(..whole);
    }

    fn block(h: &mut [u32; 8], b: &[u8]) {
        let mut w = [0u32; 64];
        for (w, b) in w.iter_mut().zip(b.chunks_exact(4)) {
            *w = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        }
        for i in 16..64 {
            let (a, b) = (w[i - 15], w[i - 2]);
            let s0 = a.rotate_right(7) ^ a.rotate_right(18) ^ (a >> 3);
            let s1 = b.rotate_right(17) ^ b.rotate_right(19) ^ (b >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = *h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            v = [t1.wrapping_add(s0).wrapping_add(maj), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        h.iter_mut().zip(v).for_each(|(h, v)| *h = h.wrapping_add(v));
    }

    fn hex(mut self) -> String {
        let bits = self.len * 8;
        let zeros = (119 - self.rest.len()) % 64;
        self.add(&[&[0x80][..], &vec![0; zeros], &bits.to_be_bytes()].concat());
        self.h.iter().map(|w| format!("{w:08x}")).collect()
    }
}

/// Size and hash of a file are those of `f`.
fn verify(p: &Path, f: &File) -> bool {
    let Ok(mut r) = std::fs::File::open(p) else { return false };
    if r.metadata().map_or(0, |m| m.len()) != f.size {
        return false;
    }
    let (mut sha, mut buf) = (Sha256::new(), vec![0; 1 << 16]);
    loop {
        match r.read(&mut buf) {
            Ok(0) => return sha.hex() == f.sha256,
            Ok(n) => sha.add(&buf[..n]),
            Err(_) => return false,
        }
    }
}

// ---- running other programs -----------------------------------------------

/// One update at work: how far it is, and a way to stop it.
#[derive(Default)]
pub struct Job {
    stop: AtomicBool,
    child: Mutex<Option<Child>>,
    pub done: AtomicU64,
    pub total: AtomicU64,
    /// what is going on, when it is not the download
    pub step: Mutex<String>,
}

impl Job {
    fn spawn(&self, cmd: &mut Command) -> std::io::Result<()> {
        // an AppImage's bundled libraries are not for system programs
        cmd.env_remove("LD_LIBRARY_PATH").stdin(Stdio::null());
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(cmd, 0);
        let c = cmd.spawn()?;
        *self.child.lock().unwrap() = Some(c);
        if self.stop.load(Relaxed) {
            self.cancel();
        }
        Ok(())
    }

    fn end(&self) -> Option<ExitStatus> {
        // not waiting with the lock held: `cancel` needs it
        loop {
            let mut c = self.child.lock().unwrap();
            match c.as_mut()?.try_wait() {
                Ok(None) => {}
                r => {
                    *c = None;
                    return r.ok().flatten();
                }
            }
            drop(c);
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    pub fn cancel(&self) {
        self.stop.store(true, Relaxed);
        if let Some(c) = self.child.lock().unwrap().as_mut() {
            // with the compilers cargo has started
            #[cfg(unix)]
            let _ = Command::new("kill").args(["-TERM", "--", &format!("-{}", c.id())]).stderr(Stdio::null()).status();
            let _ = c.kill();
        }
    }

    pub fn cancelled(&self) -> bool {
        self.stop.load(Relaxed)
    }

    fn check(&self) -> Result<(), Fail> {
        if self.cancelled() { Err(Fail::Cancelled) } else { Ok(()) }
    }

    fn say(&self, s: &str) {
        *self.step.lock().unwrap() = version::clean(s, 60);
    }

    /// Runs `cmd` and hands over what it says on stderr, line by line; the
    /// progress lines of git end in '\r'.
    fn lines(&self, cmd: &mut Command, mut f: impl FnMut(&str)) -> std::io::Result<bool> {
        self.spawn(cmd.stdout(Stdio::null()).stderr(Stdio::piped()))?;
        let err = self.child.lock().unwrap().as_mut().and_then(|c| c.stderr.take());
        let (mut line, mut buf) = (Vec::new(), [0; 4096]);
        if let Some(mut err) = err {
            while let Ok(n @ 1..) = err.read(&mut buf) {
                for &b in &buf[..n] {
                    if matches!(b, b'\r' | b'\n') {
                        f(&String::from_utf8_lossy(&line));
                        line.clear();
                    } else if line.len() < 4096 {
                        line.push(b);
                    }
                }
            }
        }
        Ok(self.end().is_some_and(|s| s.success()))
    }
}

// ---- downloads ------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tool {
    Curl,
    Wget,
}

impl Tool {
    /// Writes `url` from byte `from` on to its standard output. Goes away by
    /// itself when the game does.
    fn command(self, url: &str, from: u64) -> Command {
        // plain http only for the local server of a test
        let proto = if url.starts_with("https:") { "=https" } else { "=http" };
        let mut c = Command::new(if self == Tool::Curl { "curl" } else { "wget" });
        match self {
            Tool::Curl => {
                c.args(["-q", "-fsSL", "--proto", proto, "--proto-redir", proto, "--max-redirs", "5", "-A", AGENT]);
                c.args(["--connect-timeout", "15", "--speed-limit", "500", "--speed-time", "20"]);
                if from > 0 {
                    c.args(["-C", &from.to_string()]);
                }
                c.args(["-o", "-", "--", url]);
            }
            Tool::Wget => {
                c.args(["--no-config", "--no-hsts", "-q", "--max-redirect=5", "-t", "1", "-T", "20", "-U", AGENT]);
                if from > 0 {
                    c.arg(format!("--start-pos={from}"));
                }
                c.args(["-O", "-", "--", url]);
            }
        }
        c.stdout(Stdio::piped()).stderr(Stdio::null());
        c
    }
}

/// How one run of curl or wget ended.
#[derive(PartialEq, Debug)]
enum Got {
    All,
    /// the server said no
    Refused,
    /// it can only send the file from the start
    NoRange,
    CutOff,
}

/// Where the files come from.
#[derive(Clone)]
pub struct Net {
    files: String,
    repo: String,
    tools: Vec<Tool>,
    /// before another attempt
    pause: Duration,
}

impl Net {
    fn new() -> Net {
        let n = Net { files: FILES.into(), repo: REPO.into(), tools: vec![Tool::Curl, Tool::Wget], pause: Duration::from_secs(2) };
        // a local server for trying it out; not in what players get
        #[cfg(any(test, debug_assertions))]
        if let Ok(f) = std::env::var("BOSCO_UPDATE_URL") {
            return Net { files: f, repo: std::env::var("BOSCO_UPDATE_REPO").unwrap_or_default(), ..n };
        }
        n
    }

    /// Hands `name` from byte `from` on to `sink`, which may stop it.
    fn get(&self, name: &str, from: u64, job: &Job, mut sink: impl FnMut(&[u8]) -> Result<(), Fail>) -> Result<Got, Fail> {
        let url = format!("{}/{name}", self.files);
        let started = self.tools.iter().find(|t| job.spawn(&mut t.command(&url, from)).is_ok());
        let Some(&tool) = started else { return Err(Fail::NoTool) };
        let out = job.child.lock().unwrap().as_mut().and_then(|c| c.stdout.take());
        let (mut buf, mut res) = (vec![0; 1 << 16], Ok(()));
        if let Some(mut out) = out {
            while let Ok(n @ 1..) = out.read(&mut buf) {
                res = sink(&buf[..n]);
                if res.is_err() {
                    if let Some(c) = job.child.lock().unwrap().as_mut() {
                        let _ = c.kill();
                    }
                    break;
                }
            }
        }
        let code = job.end().and_then(|s| s.code());
        job.check()?;
        res?;
        Ok(match (tool, code) {
            (_, Some(0)) => Got::All,
            (Tool::Curl, Some(22)) | (Tool::Wget, Some(8)) => Got::Refused,
            (Tool::Curl, Some(33 | 36)) => Got::NoRange,
            _ => Got::CutOff,
        })
    }

    fn manifest(&self, job: &Job) -> Result<Manifest, Fail> {
        let mut all = Vec::new();
        let got = self.get(MANIFEST, 0, job, |b| {
            all.extend_from_slice(b);
            if all.len() > 1 << 18 { Err(Fail::Unreadable) } else { Ok(()) }
        })?;
        match got {
            Got::All => Manifest::parse(&all).ok_or(Fail::Unreadable),
            Got::Refused => Err(Fail::NotReady),
            _ => Err(Fail::Offline),
        }
    }

    /// `f` into `to`, checked. A broken connection is taken up again where it
    /// broke; when that does not help either, `to` is gone again.
    fn file(&self, f: &File, to: &Path, job: &Job) -> Result<(), Fail> {
        let r = self.file_inner(f, to, job);
        if r.is_err() {
            let _ = std::fs::remove_file(to);
        }
        r
    }

    fn file_inner(&self, f: &File, to: &Path, job: &Job) -> Result<(), Fail> {
        let mut out = std::fs::File::create(to).map_err(|e| disk(e, to))?;
        job.total.store(f.size, Relaxed);
        let (mut have, mut tries, mut resumed) = (0u64, 0, false);
        let restart = |out: &mut std::fs::File, have: &mut u64| {
            *have = 0;
            std::io::Seek::rewind(out).and_then(|_| out.set_len(0)).map_err(|e| disk(e, to))
        };
        loop {
            job.done.store(have, Relaxed);
            let before = have;
            let got = self.get(&f.name, have, job, |b| {
                if have + b.len() as u64 > f.size {
                    return Err(Fail::Mismatch);
                }
                out.write_all(b).map_err(|e| disk(e, to))?;
                have += b.len() as u64;
                job.done.store(have, Relaxed);
                Ok(())
            });
            match got {
                Ok(Got::All) if have == f.size => {
                    out.sync_all().map_err(|e| disk(e, to))?;
                    if verify(to, f) {
                        return Ok(());
                    }
                    // two halves of different files: once more in one piece
                    if !std::mem::take(&mut resumed) {
                        return Err(Fail::Mismatch);
                    }
                    restart(&mut out, &mut have)?;
                }
                // it came whole and is too short
                Ok(Got::All) => return Err(Fail::Mismatch),
                Err(Fail::Mismatch) if std::mem::take(&mut resumed) => restart(&mut out, &mut have)?,
                Err(e) => return Err(e),
                Ok(Got::Refused) => return Err(Fail::NotReady),
                Ok(Got::NoRange) => restart(&mut out, &mut have)?,
                Ok(Got::CutOff) => resumed = have > 0,
            }
            // a slow line that moves on may take as long as it needs
            tries = if have > before + (1 << 20) { 0 } else { tries + 1 };
            if tries >= 4 {
                return Err(if have == 0 { Fail::Offline } else { Fail::Broken });
            }
            let until = Instant::now() + self.pause;
            while Instant::now() < until {
                job.check()?;
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

// ---- git ------------------------------------------------------------------

/// What a checkout looks like.
#[derive(Clone, PartialEq, Debug)]
pub enum Tree {
    /// on main, nothing changed
    Clean,
    Changed,
    Branch(String),
    /// commits that are not on GitHub
    Ahead,
    /// already on newer code than the ready version
    Beyond,
    Foreign,
    NoGit,
}

impl Tree {
    pub fn text(&self) -> String {
        match self {
            Tree::Clean => String::new(),
            Tree::Changed => "Files in the game's folder were changed by hand. They are left alone.".into(),
            Tree::Branch(b) => format!("The game's folder is on the git branch {b}, not on main, and is left alone. Switch to main to update."),
            Tree::Ahead => "The game's folder has commits of its own and is left alone. Update it with git yourself.".into(),
            Tree::Beyond => "The game's folder already has newer code than the ready-made version.".into(),
            Tree::Foreign => "The game's folder comes from another git repository. Update it with git yourself.".into(),
            Tree::NoGit => "The program git is needed to update this folder. Install it and try again.".into(),
        }
    }
}

struct Repo<'a> {
    root: &'a Path,
    url: &'a str,
}

impl Repo<'_> {
    fn cmd(&self, args: &[&str]) -> Command {
        let mut c = Command::new("git");
        c.current_dir(self.root).env("LC_ALL", "C").env("GIT_TERMINAL_PROMPT", "0").env("GIT_SSH_COMMAND", "ssh -oBatchMode=yes");
        c.args(["-c", "http.lowSpeedLimit=500", "-c", "http.lowSpeedTime=20"]).args(args);
        c.env_remove("LD_LIBRARY_PATH").stdin(Stdio::null());
        c
    }

    fn ask(&self, args: &[&str]) -> Option<String> {
        let o = self.cmd(args).stderr(Stdio::null()).output().ok()?;
        o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
    }

    fn has(&self, commit: &str, of: &str) -> bool {
        self.ask(&["merge-base", "--is-ancestor", commit, of]).is_some()
    }

    fn head(&self) -> Option<String> {
        self.ask(&["rev-parse", "HEAD"])
    }

    /// Without the network, so not whether there are commits of its own.
    fn tree(&self) -> Tree {
        if self.head().is_none() {
            return Tree::NoGit;
        }
        let origin = self.ask(&["config", "--get", "remote.origin.url"]).unwrap_or_default();
        if !same_repo(&origin, self.url) {
            return Tree::Foreign;
        }
        match self.ask(&["symbolic-ref", "--short", "HEAD"]) {
            Some(b) if b == "main" => {}
            b => return Tree::Branch(version::clean(&b.unwrap_or("(none)".into()), 40)),
        }
        // unknown files are no obstacle; git itself would never overwrite one
        match self.ask(&["status", "--porcelain", "--untracked-files=no"]) {
            Some(s) if s.is_empty() => Tree::Clean,
            _ => Tree::Changed,
        }
    }

    /// The newest main into origin/main; the folder stays as it is.
    fn fetch(&self, job: &Job) -> Result<(), Fail> {
        job.say("GETTING THE NEW GAME FILES");
        let args = ["fetch", "--progress", "--no-tags", "--no-recurse-submodules", "--", self.url, "+refs/heads/main:refs/remotes/origin/main"];
        let ok = job.lines(&mut self.cmd(&args), |l| {
            // "Receiving objects:  45% (9/20), 12.30 MiB | 3.10 MiB/s"
            if let Some((_, l)) = l.split_once("Receiving objects:") {
                let pct = l.split('%').next().and_then(|p| p.trim().parse::<u64>().ok()).unwrap_or(0);
                job.done.store(pct.min(100), Relaxed);
                job.total.store(100, Relaxed);
                let size = l.split(',').nth(1).map_or("", |s| s.split('|').next().unwrap_or("").trim());
                job.say(&format!("NEW GAME FILES  {pct}%  {size}"));
            }
        });
        job.check()?;
        if ok.unwrap_or(false) { Ok(()) } else { Err(Fail::Git("Git could not get the new game files. Check the internet connection and try again.")) }
    }

    /// May the folder move on to `commit`, which `fetch` has brought?
    fn way_to(&self, commit: &str) -> Tree {
        match self.tree() {
            Tree::Clean if self.has("HEAD", commit) => Tree::Clean,
            Tree::Clean if self.has(commit, "HEAD") && self.has("HEAD", "refs/remotes/origin/main") => Tree::Beyond,
            Tree::Clean => Tree::Ahead,
            t => t,
        }
    }

    fn move_to(&self, commit: &str) -> Result<(), Fail> {
        if self.ask(&["merge", "--ff-only", "--quiet", commit]).is_some() {
            return Ok(());
        }
        Err(Fail::Git("Git could not put the new game files in place. Run ./update.sh in the game's folder to see why."))
    }
}

/// The same repository on GitHub, by https or ssh.
fn same_repo(a: &str, b: &str) -> bool {
    let norm = |s: &str| {
        let s = s.trim().trim_end_matches('/').trim_end_matches(".git").to_ascii_lowercase();
        ["https://github.com/", "git@github.com:", "ssh://git@github.com/"].iter().find_map(|p| s.strip_prefix(p)).map_or(s.clone(), |r| format!("github:{r}"))
    };
    !a.is_empty() && norm(a) == norm(b)
}

// ---- this installation ----------------------------------------------------

#[derive(Clone, PartialEq, Debug)]
pub enum Kind {
    /// the file itself
    AppImage(PathBuf),
    /// the checkout; the game is its target/release/bosco-tech-fpv
    Git(PathBuf),
    /// neither, the game can't update itself
    Other,
}

/// How a newer version can get here.
#[derive(Clone, PartialEq, Debug)]
pub enum Way {
    Ready,
    /// only by compiling it, for this reason
    Build(String),
    No(String),
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Saved {
    checked: u64,
    /// as it came
    manifest: Option<Manifest>,
    pending: Option<Pending>,
    staged: Option<Staged>,
    /// what went wrong before the window opened
    trouble: Option<String>,
}

/// `target` was replaced, `backup` is what it was.
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
struct Pending {
    commit: String,
    target: PathBuf,
    backup: PathBuf,
    starts: u32,
}

/// A checked binary that waits for the next start.
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
struct Staged {
    commit: String,
    file: File,
}

#[derive(PartialEq, Debug)]
pub enum Start {
    Go,
    /// another version is in place now, start that one
    Again,
}

#[derive(Clone)]
pub struct Site {
    pub kind: Kind,
    net: Net,
    state: PathBuf,
    /// the ready binary runs on this kind of computer
    fits: bool,
}

/// Where the game runs from. Asked first of all, since /proc/self/exe
/// changes when the file is replaced.
pub static SITE: LazyLock<Site> = LazyLock::new(Site::here);

fn beside(p: &Path, name: String) -> PathBuf {
    p.with_file_name(name)
}

fn name_of(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Site {
    fn here() -> Site {
        let kind = std::env::current_exe().and_then(|e| e.canonicalize()).map_or(Kind::Other, |exe| {
            let var = |k| std::env::var_os(k).and_then(|p| PathBuf::from(p).canonicalize().ok());
            Self::kind_of(&exe, var("APPIMAGE"), var("APPDIR"))
        });
        Self::new(kind, Net::new())
    }

    fn kind_of(exe: &Path, appimage: Option<PathBuf>, appdir: Option<PathBuf>) -> Kind {
        // the variables may also come from another AppImage that started this
        if let (Some(f), Some(d)) = (appimage, appdir) {
            if exe.starts_with(d) && f.is_file() {
                return Kind::AppImage(f);
            }
        }
        match exe.ancestors().nth(3) {
            Some(root) if exe.parent().is_some_and(|p| p.ends_with("target/release")) && root.join(".git").exists() && root.join("Cargo.toml").exists() => {
                Kind::Git(root.into())
            }
            _ => Kind::Other,
        }
    }

    fn new(kind: Kind, net: Net) -> Site {
        let state = match &kind {
            Kind::Git(root) => root.join("target/release/update-state.json"),
            // the folder the AppImage keeps its settings in
            _ => std::env::current_dir().unwrap_or_default().join("update-state.json"),
        };
        Site { kind, net, state, fits: cfg!(all(target_os = "linux", target_arch = "x86_64")) }
    }

    /// The file that is replaced.
    fn target(&self) -> Option<PathBuf> {
        match &self.kind {
            Kind::AppImage(f) => Some(f.clone()),
            Kind::Git(root) => Some(root.join("target/release").join(format!("bosco-tech-fpv{}", std::env::consts::EXE_SUFFIX))),
            Kind::Other => None,
        }
    }

    fn staged_at(target: &Path) -> PathBuf {
        beside(target, format!(".{}.new", name_of(target)))
    }

    fn repo(&self) -> Option<Repo<'_>> {
        if let Kind::Git(root) = &self.kind { Some(Repo { root, url: &self.net.repo }) } else { None }
    }

    fn load(&self) -> Saved {
        let mut s: Saved = std::fs::read(&self.state).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        // checked like one that comes from outside
        s.manifest = s.manifest.and_then(|m| Manifest::parse(&serde_json::to_vec(&m).ok()?));
        s
    }

    fn save(&self, s: &Saved) -> Result<(), Fail> {
        let tmp = beside(&self.state, format!("{}.tmp", name_of(&self.state)));
        let r = std::fs::write(&tmp, serde_json::to_vec(s).unwrap_or_default()).and_then(|_| std::fs::rename(&tmp, &self.state));
        if r.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        r.map_err(|e| disk(e, &self.state))
    }

    /// When the last check was and what it found; also what went wrong at
    /// the start, which is told once.
    pub fn last(&self) -> (u64, Option<Manifest>, Option<String>) {
        let mut s = self.load();
        let trouble = s.trouble.take();
        if trouble.is_some() {
            let _ = self.save(&s);
        }
        (s.checked, s.manifest, trouble)
    }

    pub fn check(&self, job: &Job) -> Result<Manifest, Fail> {
        let m = self.net.manifest(job);
        let mut s = self.load();
        // offline counts too: "every few hours" is a promise
        s.checked = now();
        if let Ok(m) = &m {
            s.manifest = Some(m.clone());
        }
        let _ = self.save(&s);
        m
    }

    /// How `m` can get here, as far as one can tell without the network.
    pub fn way(&self, m: Option<&Manifest>) -> Way {
        let Some(r) = self.repo() else {
            return match self.kind {
                Kind::AppImage(_) => Way::Ready,
                _ => Way::No("This copy of the game can't update itself. Get the new version from github.com/23wert234-cell/bosco-tech-fpv".into()),
            };
        };
        match r.tree() {
            t @ (Tree::Branch(_) | Tree::Foreign | Tree::NoGit) => Way::No(t.text()),
            t @ Tree::Changed => Way::Build(t.text()),
            _ if !self.fits => Way::Build("There is no ready-made version for this kind of computer.".into()),
            _ if m.is_none() => Way::Build(Fail::NotReady.text()),
            _ => Way::Ready,
        }
    }

    /// Is there code on GitHub that neither `m` nor this version has? Then
    /// its build is on the way.
    pub fn in_the_making(&self, own: &[Change], m: &Manifest) -> bool {
        let Some(r) = self.repo() else { return false };
        let Some(l) = r.ask(&["ls-remote", "--", r.url, "refs/heads/main"]) else { return false };
        let head = l.split_whitespace().next().unwrap_or("");
        version::is_commit(head) && head != m.commit && !own.first().is_some_and(|o| r.has(head, &o.commit))
    }

    /// MB to download, for the button.
    pub fn size(&self, m: &Manifest) -> u64 {
        m.file(if matches!(self.kind, Kind::Git(_)) { BINARY } else { APPIMAGE }).map_or(0, |f| f.size)
    }

    /// Downloads and checks `m`. After that the next start has it.
    pub fn get(&self, m: &Manifest, job: &Job) -> Result<(), Fail> {
        let Some(target) = self.target() else { return Err(Fail::Tree(Tree::Foreign)) };
        // may this folder be written to? Before the whole download, not after
        let part = part_of(&target);
        std::fs::File::create(&part).map_err(|e| disk(e, &part))?;
        let r = self.get_to(m, job, &target, &part);
        let _ = std::fs::remove_file(&part);
        r
    }

    fn get_to(&self, m: &Manifest, job: &Job, target: &Path, part: &Path) -> Result<(), Fail> {
        if let Some(r) = self.repo() {
            match r.tree() {
                Tree::Clean => {}
                t => return Err(Fail::Tree(t)),
            }
            if r.head().as_ref() != Some(&m.commit) {
                r.fetch(job)?;
            }
            match r.way_to(&m.commit) {
                Tree::Clean => {}
                t => return Err(Fail::Tree(t)),
            }
        }
        let file = m.file(if self.repo().is_some() { BINARY } else { APPIMAGE }).ok_or(Fail::Unreadable)?;
        job.say("");
        self.net.file(file, part, job)?;
        make_runnable(part).map_err(|e| disk(e, part))?;
        job.say("CHECKING THE DOWNLOAD");
        if !runs(part, &m.commit) {
            return Err(Fail::WontRun);
        }
        job.check()?;
        if self.repo().is_some() {
            std::fs::rename(part, Self::staged_at(target)).map_err(|e| disk(e, target))?;
            let mut s = self.load();
            s.staged = Some(Staged { commit: m.commit.clone(), file: file.clone() });
            return self.save(&s);
        }
        self.swap(part, target, &m.commit)
    }

    /// `new` becomes `target` in one step. Whatever interrupts this, there is
    /// a whole `target` at any moment, and `start` cleans up.
    fn swap(&self, new: &Path, target: &Path, commit: &str) -> Result<(), Fail> {
        let backup = beside(target, format!("{}.old", name_of(target)));
        let mut s = self.load();
        // a second update before the first one has run: the backup stays the
        // version that is known to run
        let keep = s.pending.as_ref().is_some_and(|p| p.target == target && p.backup.exists());
        s.pending = Some(Pending { commit: commit.into(), target: target.into(), backup: backup.clone(), starts: 0 });
        self.save(&s)?;
        if !keep {
            let _ = std::fs::remove_file(&backup);
            keep_old(target, &backup, |a, b| std::fs::hard_link(a, b), |a, b| std::fs::copy(a, b)).map_err(|e| disk(e, target))?;
        }
        std::fs::rename(new, target).map_err(|e| disk(e, target))?;
        // only now: an interrupted replacement is done again
        s.staged = None;
        self.save(&s)
    }

    /// Puts a waiting binary in place, and the checkout to its commit.
    pub fn apply(&self) -> Result<(), Fail> {
        let (Some(r), Some(target)) = (self.repo(), self.target()) else { return Ok(()) };
        let mut s = self.load();
        let Some(st) = s.staged.take() else { return Ok(()) };
        let new = Self::staged_at(&target);
        let ready = match r.way_to(&st.commit) {
            Tree::Clean if !verify(&new, &st.file) => Err(Fail::Mismatch),
            Tree::Clean => r.move_to(&st.commit),
            t => Err(Fail::Tree(t)),
        };
        let done = ready.and_then(|_| self.swap(&new, &target, &st.commit));
        if done.is_err() {
            let _ = std::fs::remove_file(&new);
            let mut s = self.load();
            s.staged = None;
            let _ = self.save(&s);
        }
        done
    }

    /// The first thing at every start; `own` is the version that starts.
    fn start(&self, own: &str) -> Start {
        let Some(target) = self.target() else { return Start::Go };
        self.sweep(&target);
        let mut s = self.load();
        if let Some(p) = s.pending.as_mut().filter(|p| p.target == target) {
            if p.commit != own {
                // the replacement was interrupted before it happened
                let _ = std::fs::remove_file(&p.backup);
                s.pending = None;
            } else if p.starts >= TRIES && p.backup.exists() {
                let back = std::fs::rename(&p.backup, &p.target).is_ok();
                s.pending = None;
                s.trouble = back.then(|| Fail::RolledBack.text());
                let _ = self.save(&s);
                return if back { Start::Again } else { Start::Go };
            } else {
                p.starts += 1;
            }
            let _ = self.save(&s);
        }
        if s.staged.as_ref().is_none_or(|n| n.commit == own) {
            if s.staged.take().is_some() {
                let _ = self.save(&s);
            }
            return Start::Go;
        }
        match self.apply() {
            Ok(()) => Start::Again,
            Err(e) => {
                let mut s = self.load();
                s.trouble = Some(e.text());
                let _ = self.save(&s);
                Start::Go
            }
        }
    }

    /// This version has reached the menu and draws: the old one can go.
    pub fn started(&self, own: &str) {
        let mut s = self.load();
        if let Some(p) = s.pending.take_if(|p| p.commit == own && Some(&p.target) == self.target().as_ref()) {
            let _ = std::fs::remove_file(&p.backup);
            let _ = self.save(&s);
            eprintln!("update: running {own}, the old version is removed");
        }
    }

    /// Downloads that a crash has left behind.
    fn sweep(&self, target: &Path) {
        // unless that game is still running
        self.drop_parts(target, |pid| !Path::new("/proc").join(pid).exists());
    }

    /// The game ends in the middle of a download.
    pub fn tidy(&self) {
        if let Some(t) = self.target() {
            self.drop_parts(&t, |pid| pid == std::process::id().to_string());
        }
    }

    fn drop_parts(&self, target: &Path, of: impl Fn(&str) -> bool) {
        let head = format!(".{}.", name_of(target));
        let dir = target.parent().and_then(|d| std::fs::read_dir(d).ok());
        for f in dir.into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            let id = name.strip_prefix(&head).and_then(|n| n.strip_suffix(".part")).and_then(|n| n.split_once('-'));
            if id.is_some_and(|(pid, n)| pid.bytes().chain(n.bytes()).all(|b| b.is_ascii_digit()) && of(pid)) {
                let _ = std::fs::remove_file(f.path());
            }
        }
    }

    /// The long way: the newest code, compiled here.
    pub fn build(&self, job: &Job) -> Result<(), Fail> {
        let Some(r) = self.repo() else { return Err(Fail::Tree(Tree::Foreign)) };
        match r.tree() {
            Tree::Clean | Tree::Changed => {}
            t => return Err(Fail::Tree(t)),
        }
        r.fetch(job)?;
        // git refuses where that would touch a changed file
        if !r.has("refs/remotes/origin/main", "HEAD") {
            if !r.has("HEAD", "refs/remotes/origin/main") {
                return Err(Fail::Tree(Tree::Ahead));
            }
            r.move_to("refs/remotes/origin/main").map_err(|_| Fail::Git("The new code changes files you have changed too. Commit or undo your changes, then try again."))?;
        }
        job.total.store(0, Relaxed);
        job.say("COMPILING");
        let home = std::env::var("HOME").unwrap_or_default();
        let mut c = Command::new("cargo");
        c.current_dir(r.root).args(["build", "--release"]);
        c.env("PATH", format!("{home}/.cargo/bin:{}", std::env::var("PATH").unwrap_or_default()));
        let ok = job.lines(&mut c, |l| {
            if let Some(l) = l.trim().strip_prefix("Compiling ") {
                job.say(&format!("COMPILING {}", l.split(' ').next().unwrap_or("").to_uppercase()));
            }
        });
        job.check()?;
        match ok {
            Err(_) => Err(Fail::Build("The compiler (cargo) is missing. Install Rust, see the README, and try again.")),
            Ok(false) => Err(Fail::Build("Compiling failed, the old version stays. Run ./update.sh in the game's folder to see why.")),
            Ok(true) => {
                // the one that waited is older than this
                if let Some(t) = self.target() {
                    let _ = std::fs::remove_file(Self::staged_at(&t));
                }
                let mut s = self.load();
                s.staged = None;
                self.save(&s)
            }
        }
    }

    /// The version that is in place now, started like the player started this
    /// one: same arguments (after `first`), same folder.
    fn program(&self, first: &[&str], args: impl Iterator<Item = OsString>) -> Option<Command> {
        let mut c = Command::new(self.target()?);
        c.args(first).args(args);
        // an AppImage works in its own folder; paths the player gave count
        // from where it was started
        if let (Kind::AppImage(_), Some(d)) = (&self.kind, std::env::var_os("OWD").filter(|d| Path::new(d).is_dir())) {
            c.current_dir(d);
        }
        fresh_env(&mut c);
        Some(c)
    }

    /// Becomes the version that is in place now. Only for a process that has
    /// no window yet. Returns only if it fails.
    fn exec(&self) {
        let Some(mut cmd) = self.program(&[], std::env::args_os().skip(1)) else { return };
        keep_files();
        #[cfg(unix)]
        eprintln!("update: restart failed: {}", std::os::unix::process::CommandExt::exec(&mut cmd));
        #[cfg(not(unix))]
        if cmd.spawn().is_ok() {
            std::process::exit(0);
        }
    }

    /// Starts the new version as a process of its own, which waits for this
    /// game to end (see `relay`). After Ok the game has to do that.
    pub fn relaunch(&self) -> Result<(), Fail> {
        let log = std::fs::File::create(beside(&self.state, "restart.log".into())).map_or(Stdio::null(), Stdio::from);
        let me = std::process::id().to_string();
        let mut c = self.program(&[RELAY, &me], std::env::args_os().skip(1)).ok_or(Fail::NoRestart)?;
        c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(log);
        // a terminal that closes with the game does not take it along
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut c, 0);
        keep_files();
        let mut child = c.spawn().map_err(|e| {
            eprintln!("update: restart: {e}");
            Fail::NoRestart
        })?;
        let (tx, rx) = std::sync::mpsc::channel();
        if let Some(mut out) = child.stdout.take() {
            std::thread::spawn(move || {
                let mut b = [0; READY.len()];
                let _ = tx.send(out.read_exact(&mut b).is_ok() && b == *READY);
            });
        }
        if rx.recv_timeout(RELAY_START) == Ok(true) {
            // its stdin closes when this game is gone
            std::mem::forget(child);
            return Ok(());
        }
        kill("-KILL", &format!("-{}", child.id()));
        let _ = child.kill();
        let _ = child.wait();
        Err(Fail::NoRestart)
    }

    /// The process between two versions. It is the new version, without a
    /// window: waits until the old game `pid` has let go of everything, starts
    /// the new one and stays until that has reached the menu. A version that
    /// dies before is started again, and `start` brings the old one back.
    fn relay(&self, pid: u32) {
        let _ = std::io::stdout().write_all(READY).and_then(|_| std::io::stdout().flush());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = std::io::stdin().read_to_end(&mut Vec::new());
            let _ = tx.send(());
        });
        if rx.recv_timeout(GAME_END).is_err() {
            // the pipe is open, so `pid` is still that game
            eprintln!("update: the old version hangs at its end");
            kill("-KILL", &pid.to_string());
        }
        let until = Instant::now() + GAME_END;
        while alive(pid) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        for _ in 0..=TRIES {
            match self.run_new() {
                Ok(true) => return,
                Ok(false) => {}
                Err(e) => eprintln!("update: {e}"),
            }
        }
        tell(&format!("BOSCO TECH FPV could not be started again after the update. Please start it yourself. What went wrong is in {}", beside(&self.state, "restart.log".into()).display()));
    }

    /// One start of the new version. False if it died before the menu.
    fn run_new(&self) -> std::io::Result<bool> {
        let mut c = self.program(&[], std::env::args_os().skip(3)).ok_or(std::io::ErrorKind::NotFound)?;
        c.stdin(Stdio::null());
        #[cfg(unix)]
        {
            use std::os::{fd::AsFd, unix::process::CommandExt};
            let log = std::io::stderr().as_fd().try_clone_to_owned()?;
            c.stdout(log.try_clone()?).stderr(log);
            unsafe extern "C" {
                fn setsid() -> i32;
            }
            unsafe {
                c.pre_exec(|| {
                    setsid();
                    Ok(())
                })
            };
        }
        keep_files();
        let mut child = c.spawn()?;
        // compiled here, there is no note that goes away in the menu
        let noted = self.load().pending.is_some();
        let since = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(100));
            if let Some(st) = child.try_wait()? {
                eprintln!("update: the new version ended: {st}");
                // closed by the player, or with the whole session
                #[cfg(unix)]
                if matches!(std::os::unix::process::ExitStatusExt::signal(&st), Some(1 | 2 | 15)) {
                    return Ok(true);
                }
                return Ok(st.success());
            }
            if if noted { self.load().pending.is_none() } else { since.elapsed() > Duration::from_secs(30) } {
                return Ok(true);
            }
        }
    }
}

/// First argument of the process that `relaunch` starts, before the id of the
/// old game and the player's own arguments. AppRun knows it too.
const RELAY: &str = "--restart-after";
const READY: &[u8] = b"ready\n";
/// for the relay to say that it runs; an AppImage is mounted first
const RELAY_START: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 30 });
/// for the old game to close its window and files
const GAME_END: Duration = Duration::from_secs(15);

/// An AppImage sets the first ones for itself; the last ones belong to the
/// click that started this game.
fn fresh_env(c: &mut Command) {
    ["APPDIR", "APPIMAGE", "ARGV0", "OWD", "DESKTOP_STARTUP_ID", "XDG_ACTIVATION_TOKEN"].iter().for_each(|k| _ = c.env_remove(k));
    // the next version chooses the graphics card again, and does not take
    // this one's choice for the player's
    #[cfg(target_os = "linux")]
    if crate::gpu::ours() {
        crate::gpu::VARS.iter().for_each(|k| _ = c.env_remove(k));
    }
}

/// Nothing this process has open goes to the programs it starts: not the
/// graphics driver's buffers, and not the pipe that keeps an AppImage mounted.
fn keep_files() {
    #[cfg(unix)]
    {
        unsafe extern "C" {
            fn fcntl(fd: i32, cmd: i32, ...) -> i32;
        }
        const F_SETFD: i32 = 2;
        const FD_CLOEXEC: i32 = 1;
        for f in std::fs::read_dir("/dev/fd").into_iter().flatten().flatten() {
            if let Some(fd) = f.file_name().to_str().and_then(|n| n.parse::<i32>().ok()).filter(|&fd| fd > 2) {
                unsafe { fcntl(fd, F_SETFD, FD_CLOEXEC) };
            }
        }
    }
}

fn kill(signal: &str, who: &str) {
    let _ = Command::new("kill").args([signal, "--", who]).stderr(Stdio::null()).status();
}

/// A name for a file on its way. Those of a game that crashed are swept away.
fn part_of(target: &Path) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    beside(target, format!(".{}.{}-{}.part", name_of(target), std::process::id(), N.fetch_add(1, Relaxed)))
}

type By<T> = fn(&Path, &Path) -> std::io::Result<T>;

/// Keeps `target` as `backup` too, by a second name or, where the disk knows
/// none (exFAT), by a copy.
fn keep_old(target: &Path, backup: &Path, link: By<()>, copy: By<u64>) -> std::io::Result<()> {
    link(target, backup).or_else(|_| {
        // whole or not at all: the next try keeps a backup that is there
        let part = part_of(target);
        let r = copy(target, &part).and_then(|_| std::fs::rename(&part, backup));
        if r.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        r
    })
}

/// A process that has ended but was not collected by its parent is gone too.
fn alive(pid: u32) -> bool {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    stat.rsplit_once(") ").is_some_and(|(_, s)| !s.starts_with(['Z', 'X']))
}

/// There is no window of our own any more.
fn tell(text: &str) {
    eprintln!("update: {text}");
    let ways: [&[&str]; 4] = [&["zenity", "--error", "--text"], &["kdialog", "--error"], &["notify-send", "BOSCO TECH FPV"], &["xmessage"]];
    for w in ways {
        if Command::new(w[0]).args(&w[1..]).arg(text).stdin(Stdio::null()).stdout(Stdio::null()).status().is_ok_and(|s| s.success()) {
            return;
        }
    }
}

fn make_runnable(p: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    std::fs::set_permissions(p, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    let _ = p;
    Ok(())
}

/// Does the new file start on this system, and is it that version?
fn runs(p: &Path, commit: &str) -> bool {
    let mut c = Command::new(p);
    c.arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    fresh_env(&mut c);
    // "text file busy" while a program started at the same moment still
    // holds a copy of the file handle
    let child = (0..20).find_map(|_| {
        c.spawn().map_err(|_| std::thread::sleep(Duration::from_millis(50))).ok()
    });
    let Some(mut child) = child else { return false };
    let until = Instant::now() + Duration::from_secs(60);
    while Instant::now() < until {
        match child.try_wait() {
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Ok(Some(st)) => {
                let mut out = String::new();
                let _ = child.stdout.take().map(|o| o.take(4096).read_to_string(&mut out));
                return st.success() && out.split_whitespace().any(|w| w == commit);
            }
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    false
}

/// Test runs and screenshots neither ask GitHub nor install anything.
pub fn hands_off() -> bool {
    let trial = cfg!(debug_assertions) && std::env::var_os("BOSCO_UPDATE_URL").is_some();
    !trial && std::env::vars_os().any(|(k, _)| crate::hook::is_one(&k.to_string_lossy()))
}

/// Before the window opens: `--version`, and what the last update left to do.
pub fn begin() {
    let own = version::CHANGES.first();
    match std::env::args_os().nth(1).as_deref().and_then(|a| a.to_str()) {
        Some("--version") => {
            println!("bosco-tech-fpv {}", own.map_or("unknown".into(), |c| format!("{} {}", c.commit, version::day(c.date))));
            std::process::exit(0);
        }
        // for packaging/manifest.sh
        Some("--build-info") => {
            println!("{}", serde_json::json!({ "format": 1, "commit": own.map(|c| &c.commit), "date": own.map(|c| c.date), "changes": *version::CHANGES }));
            std::process::exit(0);
        }
        #[cfg(target_os = "linux")]
        Some(crate::gpu::PROBE) => crate::gpu::probe(),
        _ => {}
    }
    LazyLock::force(&SITE);
    if std::env::args_os().nth(1).is_some_and(|a| a == RELAY) {
        if let Some(pid) = std::env::args_os().nth(2).and_then(|p| p.to_str()?.parse().ok()) {
            SITE.relay(pid);
        }
        std::process::exit(0);
    }
    if !hands_off() && SITE.start(own.map_or("", |c| &c.commit)) == Start::Again {
        eprintln!("update: starting the version that is in place now");
        SITE.exec();
    }
}

#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;
