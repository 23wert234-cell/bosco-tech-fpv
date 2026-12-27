//! The shell scripts around the game, in throwaway folders: AppRun with more
//! than one game at a time, and what uninstall.sh and install.sh do to the
//! player's files. Nothing of the real home folder is touched, no network.
#![cfg(target_os = "linux")]
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

const REPO: &str = env!("CARGO_MANIFEST_DIR");

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("bosco-scripts-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d.canonicalize().unwrap())
    }

    fn at(&self, f: &str) -> PathBuf {
        self.0.join(f)
    }

    fn put(&self, f: &str, text: &str) {
        std::fs::create_dir_all(self.at(f).parent().unwrap()).unwrap();
        std::fs::write(self.at(f), text).unwrap();
    }

    fn script(&self, f: &str, text: &str) {
        let raw = format!("{f}.raw");
        self.put(&raw, &format!("#!/bin/sh\n{text}\n"));
        std::fs::set_permissions(self.at(&raw), PermissionsExt::from_mode(0o755)).unwrap();
        copy(&self.at(&raw), &self.at(f));
        std::fs::remove_file(self.at(&raw)).unwrap();
    }

    fn read(&self, f: &str) -> String {
        std::fs::read_to_string(self.at(f)).unwrap_or_default()
    }

    /// Every file below, without the folders' names alone.
    fn files(&self, f: &str) -> Vec<String> {
        fn walk(d: &Path, root: &Path, to: &mut Vec<String>) {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                match e.file_type().unwrap().is_dir() {
                    true => walk(&e.path(), root, to),
                    false => to.push(e.path().strip_prefix(root).unwrap().to_str().unwrap().into()),
                }
            }
        }
        let mut v = Vec::new();
        walk(&self.at(f), &self.at(f), &mut v);
        v.sort();
        v
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Not by this process: another test that starts something meanwhile passes the
/// open file on, and the copy is "busy" and does not run.
fn copy(from: &Path, to: &Path) {
    assert!(Command::new("cp").arg(from).arg(to).status().unwrap().success());
}

fn wait(what: &str, f: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !f() {
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn text(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

// ---- AppRun ----

/// An unpacked AppImage of version `v` with a game that says that it runs,
/// and at a word loads two more of its files.
fn package(d: &Dir, v: &str) {
    d.put(&format!("{v}/usr/share/bosco-tech-fpv/assets/look/sky"), &format!("sky {v}\n"));
    d.put(&format!("{v}/usr/share/bosco-tech-fpv/data/maps/hill"), &format!("hill {v}\n"));
    d.script(&format!("{v}/usr/bin/bosco-tech-fpv"), "cat options.json > \"$1.up\"; echo \"$1\" >> records\nread _\ncat assets/look/sky data/maps/hill > \"$1.got\" 2>&1");
    copy(&Path::new(REPO).join("packaging/appimage/AppRun"), &d.at(&format!("{v}/AppRun")));
}

fn start(d: &Dir, v: &str) -> Child {
    let mut c = Command::new(d.at(&format!("{v}/AppRun")));
    c.arg(v).env("BOSCO_SAVE_DIR", d.at("saves")).env_remove("APPDIR").env_remove("OWD").stdin(Stdio::piped());
    let child = c.spawn().unwrap();
    wait("the game runs", || !d.read(&format!("saves/{v}.up")).is_empty());
    child
}

fn load(mut c: Child) {
    c.stdin.take().unwrap().write_all(b"\n").unwrap();
    c.wait().unwrap();
}

#[test]
fn closing_one_appimage_takes_nothing_from_another() {
    for (first, second) in [("one", "two"), ("two", "one")] {
        let d = Dir::new(&format!("two-{first}"));
        d.put("saves/options.json", "old options");
        // as the versions before left it: links to a mount that is gone
        std::fs::create_dir_all(d.at("saves/data/photos")).unwrap();
        std::os::unix::fs::symlink("/gone/assets", d.at("saves/assets")).unwrap();
        std::os::unix::fs::symlink("/gone/data/maps", d.at("saves/data/maps")).unwrap();
        package(&d, "one");
        package(&d, "two");
        let mut games = [("one", start(&d, "one")), ("two", start(&d, "two"))];
        if first == "two" {
            games.reverse();
        }
        for (v, game) in games {
            load(game);
            assert_eq!(d.read(&format!("saves/{v}.got")), format!("sky {v}\nhill {v}\n"), "closed first: {first}, then {second}");
            // its mount is gone
            std::fs::remove_dir_all(d.at(v)).unwrap();
        }
        assert_eq!((d.read("saves/one.up"), d.read("saves/two.up")), ("old options".into(), "old options".into()));
        assert_eq!(d.read("saves/records"), "one\ntwo\n", "both write to the same place");
        // nothing is left behind
        let left = d.files("saves");
        assert_eq!(left, ["assets", "data/maps", "one.got", "one.up", "options.json", "records", "two.got", "two.up"]);
    }
}

// ---- uninstall.sh and install.sh ----

fn git(at: &Path, args: &[&str]) {
    let o = Command::new("git").current_dir(at).args(["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "init.defaultBranch=main"]).args(args).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", text(&o));
}

const SAVES: [&str; 11] = [
    "controller.json", "custom_maps/my hill.bosco", "data/photos/a.png", "exported_maps/b.bosco", "ghost_Alp-Lap.json", "leaderboard.json",
    "multiplayer.json", "notes of mine.txt", "options.json", "options.json.bad", "target/release/options.json",
];

/// A home folder with the game installed and played.
fn home(name: &str, saves: &[&str]) -> Dir {
    let d = Dir::new(name);
    d.put("hub/Cargo.toml", "name = \"bosco-tech-fpv\"");
    d.put("hub/data/maps/hill", "hill");
    d.put("hub/assets/audio/music_menu.wav", "la");
    d.put("hub/docs/ASSETS.md", "all of them");
    std::fs::copy(Path::new(REPO).join(".gitignore"), d.at("hub/.gitignore")).unwrap();
    git(&d.0, &["init", "-q", "hub"]);
    git(&d.at("hub"), &["add", "."]);
    git(&d.at("hub"), &["commit", "-qm", "one"]);
    git(&d.0, &["clone", "-q", "hub", "game"]);
    for f in ["game/target/release/bosco-tech-fpv", "game/target/release/deps/x", "game/target/release/update-state.json", "bin/bosco-tech-fpv", "apps/bosco-tech-fpv.desktop"] {
        d.put(f, "built");
    }
    for f in saves {
        d.put(&format!("game/{f}"), "mine");
    }
    d
}

fn un(d: &Dir, c: &mut Command) -> Output {
    c.env("BOSCO_INSTALL_DIR", d.at("game")).env("BOSCO_BIN_DIR", d.at("bin")).env("BOSCO_APP_DIR", d.at("apps")).env("HOME", &d.0).output().unwrap()
}

fn uninstall(d: &Dir, args: &[&str]) -> Output {
    un(d, Command::new("sh").arg(Path::new(REPO).join("uninstall.sh")).args(args).stdin(Stdio::null()))
}

/// With a terminal, where `answer` is typed.
fn uninstall_asked(d: &Dir, answer: &str) -> Output {
    let ask = format!("printf '{answer}\\n' | script -qec 'sh \"{REPO}/uninstall.sh\"' /dev/null");
    un(d, Command::new("sh").args(["-c", &ask]))
}

fn kept(d: &Dir) {
    let mut v = SAVES.map(String::from).to_vec();
    v.push(".kept-by-uninstall".into());
    v.sort();
    assert_eq!(d.files("game"), v);
    assert!(SAVES.iter().all(|f| d.read(&format!("game/{f}")) == "mine"));
    // (the desktop writes a list of what is there, if its tool is installed)
    let apps: Vec<String> = d.files("apps").into_iter().filter(|f| f != "mimeinfo.cache").collect();
    assert_eq!((d.files("bin"), apps), (vec![], vec![]));
}

#[test]
fn uninstall_keeps_the_players_files_unless_told() {
    // nobody to ask, and the flag that says so
    for args in [&[][..], &["--keep-saves"]] {
        let d = home("keep", &SAVES);
        let o = uninstall(&d, args);
        assert!(o.status.success(), "{}", text(&o));
        assert!(text(&o).contains(d.at("game").to_str().unwrap()), "says where: {}", text(&o));
        kept(&d);
        // again: still there, until told
        assert!(uninstall(&d, &[]).status.success());
        kept(&d);
        assert!(uninstall(&d, &["--delete-saves"]).status.success());
        assert!(!d.at("game").exists());
    }
    let d = home("delete", &SAVES);
    assert!(uninstall(&d, &["--delete-saves"]).status.success());
    assert!(!d.at("game").exists() && d.files("bin").is_empty());
    // never played: nothing to keep
    let d = home("fresh", &[]);
    let o = uninstall(&d, &[]);
    assert!(!d.at("game").exists() && !text(&o).contains("kept"), "{}", text(&o));
}

#[test]
fn uninstall_asks_and_no_is_the_default() {
    if !Command::new("script").arg("--version").output().is_ok_and(|o| text(&o).contains("util-linux")) {
        return;
    }
    for answer in ["", "n", "what"] {
        let d = home("ask", &SAVES);
        let o = uninstall_asked(&d, answer);
        assert!(text(&o).contains("leaderboard.json") && text(&o).contains("[y/N]"), "{}", text(&o));
        kept(&d);
    }
    let d = home("yes", &SAVES);
    uninstall_asked(&d, "y");
    assert!(!d.at("game").exists());
}

#[test]
fn uninstall_does_nothing_at_a_wrong_word_or_for_help() {
    let d = home("words", &SAVES);
    let all = d.files("game");
    let o = uninstall(&d, &["--purge"]);
    assert_eq!((o.status.code(), d.files("game")), (Some(2), all.clone()));
    let o = uninstall(&d, &["--help"]);
    assert!(o.status.success() && text(&o).contains("--delete-saves") && d.files("game") == all);
    // no checkout: nobody knows what is whose
    std::fs::remove_dir_all(d.at("game/.git")).unwrap();
    let all = d.files("game");
    assert!(uninstall(&d, &[]).status.success());
    assert_eq!((d.files("game"), d.files("bin")), (all, vec![]));
}

/// install.sh with stand-ins for the package manager and the compiler.
fn install(d: &Dir) -> Output {
    for p in ["pacman", "sudo"] {
        d.script(&format!("fake/{p}"), "exit 0");
    }
    d.script("fake/rustc", "echo 'rustc 1.99.0'");
    d.script("fake/cargo", "mkdir -p target/release; echo built > target/release/bosco-tech-fpv");
    Command::new("sh")
        .arg(Path::new(REPO).join("install.sh"))
        .current_dir(&d.0)
        .env("PATH", format!("{}:{}", d.at("fake").display(), std::env::var("PATH").unwrap()))
        .env("HOME", &d.0)
        .env("BOSCO_INSTALL_DIR", d.at("game"))
        .envs([("GIT_CONFIG_COUNT", "1"), ("GIT_CONFIG_VALUE_0", "https://github.com/23wert234-cell/bosco-tech-fpv.git")])
        .env("GIT_CONFIG_KEY_0", format!("url.{}.insteadOf", d.at("hub").display()))
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn a_new_install_finds_the_files_that_were_kept() {
    let d = home("again", &SAVES);
    uninstall(&d, &[]);
    kept(&d);
    let o = install(&d);
    assert!(o.status.success(), "{}", text(&o));
    assert!(SAVES.iter().all(|f| d.read(&format!("game/{f}")) == "mine"));
    assert_eq!((d.read("game/data/maps/hill"), d.read("game/target/release/bosco-tech-fpv")), ("hill".into(), "built\n".into()));
    assert!(!d.at("game/.kept-by-uninstall").exists());
    let o = Command::new("git").current_dir(d.at("game")).args(["diff", "HEAD", "--stat"]).output().unwrap();
    assert_eq!(text(&o), "", "a clean checkout, for the updater");
    assert!(install(&d).status.success(), "and it can be updated");
    // a file in the way is not written over
    uninstall(&d, &["--keep-saves"]);
    d.put("game/data/maps/hill", "mine");
    assert!(!install(&d).status.success());
    assert_eq!((d.read("game/data/maps/hill"), d.at("game/.git").exists()), ("mine".into(), false));
    // nor does it go into any other folder that is not empty
    let d = home("other", &[]);
    std::fs::remove_dir_all(d.at("game")).unwrap();
    d.put("game/letter", "mine");
    assert!(!install(&d).status.success());
    assert_eq!(d.files("game"), ["letter"]);
}
