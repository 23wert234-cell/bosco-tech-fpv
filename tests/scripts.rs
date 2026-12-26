//! The shell scripts around the game, in throwaway folders: AppRun with more
//! than one game at a time. Nothing of the real home folder is touched, no network.
#![cfg(target_os = "linux")]
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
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
        self.put(f, &format!("#!/bin/sh\n{text}\n"));
        std::fs::set_permissions(self.at(f), PermissionsExt::from_mode(0o755)).unwrap();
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

fn wait(what: &str, f: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !f() {
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

// ---- AppRun ----

/// An unpacked AppImage of version `v` with a game that says that it runs,
/// and at a word loads two more of its files.
fn package(d: &Dir, v: &str) {
    d.put(&format!("{v}/usr/share/bosco-tech-fpv/assets/look/sky"), &format!("sky {v}\n"));
    d.put(&format!("{v}/usr/share/bosco-tech-fpv/data/maps/hill"), &format!("hill {v}\n"));
    d.script(&format!("{v}/usr/bin/bosco-tech-fpv"), "cat options.json > \"$1.up\"; echo \"$1\" >> records\nread _\ncat assets/look/sky data/maps/hill > \"$1.got\" 2>&1");
    std::fs::copy(Path::new(REPO).join("packaging/appimage/AppRun"), d.at(&format!("{v}/AppRun"))).unwrap();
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
