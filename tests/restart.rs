//! The process between two versions at RESTART NOW: the real program, with
//! shell scripts as the versions it starts. No window, no network.
#![cfg(target_os = "linux")]
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Game(PathBuf);

impl Game {
    /// A folder like a git checkout, with the real program in it.
    fn new(name: &str) -> Game {
        let d = std::env::temp_dir().join(format!("bosco-restart-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("target/release")).unwrap();
        std::fs::create_dir(d.join(".git")).unwrap();
        std::fs::write(d.join("Cargo.toml"), "").unwrap();
        let g = Game(d.canonicalize().unwrap());
        // not by this process: another test that starts something meanwhile
        // passes the open file on, and the copy is "busy" and does not run
        assert!(Command::new("cp").arg(env!("CARGO_BIN_EXE_bosco-tech-fpv")).arg(g.bin()).status().unwrap().success());
        g
    }

    fn bin(&self) -> PathBuf {
        self.0.join("target/release/bosco-tech-fpv")
    }

    /// The restart helper for the "old game" `old`; then `script` becomes the
    /// version in place, and the note says that it has not run yet.
    fn relay(&self, old: &Child, script: &str) -> Child {
        // it gets an open file, as an AppImage or a careless library leaves one
        std::fs::write(self.0.join("leaked"), "").unwrap();
        let mut c = Command::new("/bin/sh");
        c.args(["-c", "exec 7<leaked; exec \"$0\" \"$@\""]).arg(self.bin());
        c.args(["--restart-after", &old.id().to_string(), "two words", "ü"]).current_dir(&self.0);
        // no message windows on the desktop of whoever runs this
        // the copy of the program needs the same library path the build
        // found its shared objects with (boxes without a system libasound)
        c.env("PATH", g_path(&self.0))
            .env("LD_LIBRARY_PATH", libpath())
            .env("DESKTOP_STARTUP_ID", "old");
        c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit());
        let mut child = c.spawn().unwrap();
        // or this test would show nothing
        let has = |c: &Child| std::fs::read_link(format!("/proc/{}/fd/7", c.id())).is_ok_and(|p| p.ends_with("leaked"));
        wait("the helper has the open file", || has(&child));
        let mut b = [0; 6];
        child.stdout.as_mut().unwrap().read_exact(&mut b).unwrap();
        assert_eq!(&b, b"ready\n");
        let new = self.0.join("new");
        std::fs::write(&new, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&new, PermissionsExt::from_mode(0o755)).unwrap();
        std::fs::rename(&new, self.bin()).unwrap();
        let note = format!(r#"{{"pending":{{"commit":"{}","target":{:?},"backup":"/none","starts":0}}}}"#, "2".repeat(40), self.bin());
        std::fs::write(self.0.join("target/release/update-state.json"), note).unwrap();
        child
    }

    fn read(&self, f: &str) -> String {
        std::fs::read_to_string(self.0.join(f)).unwrap_or_default()
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The fallback `kill` for boxes that ship none.
const KILL_SHIM: &str = r#"#!/bin/sh
# Stand-in for /bin/kill on boxes that ship none (the shell builtin is not
# an executable). The real kill takes a "--" separator and reads a negative
# pid as "the process group with that id"; dash builtin has neither, so
# strip the separator and walk /proc for group members by hand.
sig=""
tgts=""
for a in "$@"; do
	case "$a" in
	--)
	;;
	-[0-9]*) tgts="$tgts $a" ;;
	-?*) sig="$a" ;;
	*) tgts="$tgts $a" ;;
	esac
done
extra=""
for t in $tgts; do
	case "$t" in
	-*)
		g="${t#-}"
		for d in /proc/[0-9]*/stat; do
			p=${d#/proc/}
			p=${p%/stat}
			rest=$(sed 's/.*) //' "$d" 2>/dev/null)
			set -- $rest
			[ "$3" = "$g" ] && extra="$extra $p"
		done
		;;
	*) extra="$extra $t" ;;
	esac
done
kill $sig $extra
"#;

/// Only the program `kill`.
fn g_path(d: &Path) -> PathBuf {
    let p = d.join("path");
    std::fs::create_dir_all(&p).unwrap();
    match ["/usr/bin/kill", "/bin/kill"].into_iter().find(|k| Path::new(k).exists()) {
        Some(kill) => {
            let _ = std::os::unix::fs::symlink(kill, p.join("kill"));
        }
        // Boxes with no kill binary at all (the program under test finds
        // `kill` through PATH, and a shell builtin is not an executable):
        // the shim hands the job to /bin/sh's builtin, which lacks the "--"
        // separator and the negative-pid process-group form, so it strips
        // the separator and walks /proc for group members by hand.
        None => {
            let shim = p.join("kill");
            std::fs::write(&shim, KILL_SHIM).unwrap();
            std::fs::set_permissions(&shim, PermissionsExt::from_mode(0o755)).unwrap();
        }
    }
    p
}

/// The library path the copied program needs: whatever the test run had,
/// else a directory on this box that still carries the program's libasound
/// (boxes whose shared objects live outside the system directories, like a
/// toolchain sysroot; a plain system box finds it without any of this).
fn has_asound(dir: &str) -> bool {
    let p = Path::new(dir);
    p.join("libasound.so").exists() || p.join("libasound.so.2").exists()
}

fn libpath() -> String {
    let e = std::env::var("LD_LIBRARY_PATH").unwrap_or_default();
    // cargo hands the test a library path of its own; keep it when it also
    // carries the program's libasound, else the copied binary dies at load
    if !e.is_empty() && e.split(':').any(|d| has_asound(d)) {
        return e;
    }
    for c in [
        "/usr/lib/x86_64-linux-gnu",
        "/usr/lib64",
        "/lib/x86_64-linux-gnu",
        "/usr/lib",
        "/data/agent-home/toolchain-sysroot/lib",
    ] {
        if has_asound(c) {
            return c.to_string();
        }
    }
    String::new()
}

fn sleeper() -> Child {
    Command::new("sleep").arg("600").spawn().unwrap()
}

fn wait(what: &str, f: impl FnMut() -> bool) {
    let (until, mut f) = (Instant::now() + Duration::from_secs(20), f);
    while !f() {
        assert!(Instant::now() < until, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The parts of /proc/PID/stat after the name: state, parent, group, session.
fn stat(pid: &str) -> Vec<String> {
    let s = std::fs::read_to_string(Path::new("/proc").join(pid).join("stat")).unwrap_or_default();
    s.rsplit_once(") ").map_or(vec![], |(_, s)| s.split(' ').take(4).map(String::from).collect())
}

#[test]
fn the_new_version_starts_when_the_old_one_is_gone() {
    let (g, mut old) = (Game::new("starts"), sleeper());
    let mut relay = g.relay(&old, "echo \"$#|$1|$2|$DESKTOP_STARTUP_ID|$PWD\" >said; /bin/ls -l /proc/$$/fd >fds; echo $$ >pid; read x; echo \"stdin over\" >>said; while [ ! -e quit ]; do /bin/sleep 0.05; done");
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(g.read("said"), "", "the old game still runs");
    // ends, and nobody collects it: that is gone too
    old.kill().unwrap();
    drop(relay.stdin.take());
    wait("the new version starts", || g.read("said").ends_with("stdin over\n"));
    old.wait().unwrap();
    assert_eq!(g.read("said"), format!("2|two words|ü||{}\nstdin over\n", g.0.display()));
    // the numbers say nothing: a shell keeps files of its own open
    let fds = g.read("fds");
    assert!(fds.contains("/fds") && !fds.contains("leaked"), "{fds}");
    let pid = g.read("pid").trim().to_string();
    assert_eq!(stat(&pid)[3], pid, "a session of its own");
    // it stays until the new version has reached the menu, then goes
    assert!(relay.try_wait().unwrap().is_none());
    std::fs::write(g.0.join("target/release/update-state.json"), "{}").unwrap();
    wait("the helper ends", || relay.try_wait().unwrap().is_some());
    assert_ne!(stat(&pid)[0], "Z");
    std::fs::write(g.0.join("quit"), "").unwrap();
}

#[test]
fn an_old_version_that_hangs_at_its_end_is_stopped() {
    let (g, mut old) = (Game::new("hangs"), sleeper());
    // its stdin stays open, as if the game never ended
    let mut relay = g.relay(&old, "echo x >>said");
    wait("the old one is stopped", || old.try_wait().unwrap().is_some());
    wait("the new one starts", || g.read("said") == "x\n");
    wait("the helper ends", || relay.try_wait().unwrap().is_some());
}

#[test]
fn a_version_that_dies_is_started_until_the_old_one_is_back() {
    // the third start of the real program brings the old one back, see
    // `Site::start`; here it is a script that does
    let (g, mut old) = (Game::new("dies"), sleeper());
    let mut relay = g.relay(&old, "echo x >>said; [ \"$(/bin/cat said)\" = \"x\nx\nx\" ] || exit 1; echo '{}' >target/release/update-state.json; exec /bin/sleep 1");
    old.kill().unwrap();
    drop(relay.stdin.take());
    wait("the helper ends", || relay.try_wait().unwrap().is_some());
    assert_eq!(g.read("said"), "x\nx\nx\n");
    old.wait().unwrap();

    // closed by the player before the menu: that is no crash
    let (g, mut old) = (Game::new("closed"), sleeper());
    let mut relay = g.relay(&old, "echo x >>said");
    old.kill().unwrap();
    drop(relay.stdin.take());
    wait("the helper ends", || relay.try_wait().unwrap().is_some());
    assert_eq!(g.read("said"), "x\n");
    old.wait().unwrap();
}
