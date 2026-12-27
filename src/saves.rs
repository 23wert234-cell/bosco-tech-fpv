//! The player's small files: options, records, ghosts, profile.
use crate::data_paths;
use std::path::{Path, PathBuf};
#[cfg(target_arch = "wasm32")]
use crate::platform::std;

/// Writes the whole file or leaves the old one as it is.
pub fn put(p: &Path, b: impl AsRef<[u8]>) -> std::io::Result<()> {
    #[cfg(target_arch = "wasm32")]
    return std::fs::write(p, b);
    #[cfg(not(target_arch = "wasm32"))]
    {
        // (a link stays a link)
        let p = std::fs::canonicalize(p).unwrap_or(p.into());
        let mut new = p.clone().into_os_string();
        new.push(".tmp");
        match std::fs::write(&new, &b).and_then(|_| std::fs::rename(&new, &p)) {
            // the file may be written, but nothing else in its folder
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => std::fs::write(&p, b),
            Err(e) => {
                let _ = std::fs::remove_file(&new);
                Err(e)
            }
            ok => ok,
        }
    }
}

/// Writes one of the player's files where that is possible, and says where.
pub fn write(name: &str, b: impl AsRef<[u8]>) -> Option<PathBuf> {
    data_paths(name).into_iter().find(|p| put(p, &b).is_ok())
}

/// The first of the player's files of this name that `get` understands. One
/// that it does not is about to be written over: it is kept beside, as `.bad`.
pub fn read<T>(name: &str, get: impl Fn(&[u8]) -> Option<T>) -> Option<T> {
    data_paths(name).into_iter().find_map(|p| {
        let b = std::fs::read(&p).ok()?;
        let got = get(&b);
        if got.is_none() {
            aside(&p, &b);
        }
        got
    })
}

fn aside(p: &Path, b: &[u8]) {
    let mut to = p.to_path_buf().into_os_string();
    to.push(".bad");
    if !b.is_empty() && !crate::light::benching() && put(Path::new(&to), b).is_ok() {
        eprintln!("saves: {} cannot be read, kept as {}", p.display(), Path::new(&to).display());
    }
}

/// Reads a file of settings. A value that is not possible becomes the one of
/// `usual`, all others stay.
pub fn settings<T: serde::de::DeserializeOwned + serde::Serialize>(name: &str, usual: &T, up: impl Fn(&mut serde_json::Value)) -> Option<T> {
    let usual = serde_json::to_value(usual).ok()?;
    data_paths(name).into_iter().find_map(|p| {
        let b = std::fs::read(&p).ok()?;
        let Some(mut v) = serde_json::from_slice::<serde_json::Value>(&b).ok().filter(|v| v.is_object()) else {
            aside(&p, &b);
            return None;
        };
        up(&mut v);
        serde_json::from_value(v.clone()).ok().or_else(|| {
            aside(&p, &b);
            mend(&mut v, &usual, &|v| serde_json::from_value::<T>(v.clone()).is_ok());
            serde_json::from_value(v).ok()
        })
    })
}

/// Puts the usual value where the one in `v` does not fit.
fn mend(v: &mut serde_json::Value, usual: &serde_json::Value, fits: &dyn Fn(&serde_json::Value) -> bool) {
    let (Some(v), Some(all)) = (v.as_object_mut(), usual.as_object()) else { return };
    for (key, u) in all {
        let Some(x) = v.get_mut(key) else { continue };
        let with = |x: &serde_json::Value| {
            let mut o = usual.clone();
            o[key] = x.clone();
            fits(&o)
        };
        if with(x) {
            continue;
        }
        if x.is_object() && u.is_object() {
            mend(x, u, &with);
        }
        if !with(x) {
            eprintln!("saves: {key} was {x}, is {u}");
            *x = u.clone();
        }
    }
}

#[cfg(test)]
thread_local! {
    /// where a test keeps its files, instead of beside the program
    pub static HERE: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// A new empty folder that the files of this test go to.
#[cfg(test)]
pub fn test_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("bosco-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    HERE.set(Some(d.clone()));
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;

    /// Writes with `save` over a file that has a second name. What the second
    /// name shows afterwards is what a crash or a full disk in the middle of
    /// it would have left.
    fn kept(name: &str, save: impl Fn()) {
        let dir = test_dir(name);
        let (p, other) = (dir.join(name), dir.join("other"));
        save();
        let before = std::fs::read(&p).unwrap_or_else(|e| panic!("{name}: {e}"));
        std::fs::write(&p, b"the old file").unwrap();
        std::fs::hard_link(&p, &other).unwrap();
        save();
        assert_eq!(std::fs::read(&p).unwrap(), before, "{name}");
        assert_eq!(std::fs::read(&other).unwrap(), b"the old file", "{name} is emptied before it is written");
    }

    #[test]
    fn no_save_empties_the_old_file_first() {
        kept("options.json", || save_opts(&opts_defaults()));
        kept("leaderboard.json", || save_board(&Leaderboard::default()));
        kept("ghost_A_B.json", || save_ghost(&Ghost { course: "A/B".into(), ..Default::default() }));
        kept("custom_course.json", || save_custom_shapes(&[0, 3]));
        let p = { test_dir("profile"); net::Profile::load() };
        kept("multiplayer.json", || p.save());
    }

    /// One bad value costs that value, not all the others.
    #[test]
    fn a_bad_value_in_the_options_leaves_the_others() {
        let dir = test_dir("bad_option");
        let mut o = opts_defaults();
        (o.expo, o.after_crash, o.minimap) = (3, 1, false);
        o.keys.pause = 88;
        let mut v = serde_json::to_value(&o).unwrap();
        v["fov"] = "2".into();
        v["vtx_preset"] = 999.into();
        v["osd_layout"] = 5.into();
        std::fs::write(dir.join("options.json"), v.to_string()).unwrap();
        let got = load_opts().expect("all options are lost");
        let d = opts_defaults();
        assert_eq!((got.expo, got.after_crash, got.minimap, got.keys.pause), (3, 1, false, 88));
        assert_eq!((got.fov, got.vtx_preset), (d.fov, d.vtx_preset));
    }

    #[test]
    fn a_bad_value_in_the_profile_leaves_the_others() {
        let dir = test_dir("bad_profile");
        let mut p = net::Profile::load();
        (p.name, p.host, p.level) = ("ANNA".into(), "my.server:81".into(), 2);
        let mut v = serde_json::to_value(&p).unwrap();
        v["bots"] = "3".into();
        std::fs::write(dir.join("multiplayer.json"), v.to_string()).unwrap();
        let got = net::Profile::load();
        assert_eq!((got.name.as_str(), got.host.as_str(), got.level, got.bots), ("ANNA", "my.server:81", 2, 3));
    }

    /// Options from before there was a trigger: a key the player uses for
    /// something else does not fire as well.
    #[test]
    fn an_old_key_keeps_its_meaning_when_the_options_are_read() {
        let dir = test_dir("old_keys");
        let mut v = serde_json::to_value(opts_defaults()).unwrap();
        v["keys"]["arm"] = v["keys"]["fire"].clone();
        v["keys"].as_object_mut().unwrap().remove("fire");
        std::fs::write(dir.join("options.json"), v.to_string()).unwrap();
        let o = load_opts().unwrap();
        assert_ne!(o.keys.arm, o.keys.fire);
        assert_eq!(o.keys.arm, opts_defaults().keys.fire);
    }

    /// What cannot be read at all is put aside before it is written over.
    #[test]
    fn a_damaged_file_is_kept_aside() {
        let dir = test_dir("aside");
        for name in ["options.json", "leaderboard.json", "multiplayer.json"] {
            std::fs::write(dir.join(name), format!("{{ {name}")).unwrap();
        }
        assert!(load_opts().is_none());
        save_opts(&opts_defaults());
        save_board(&load_board());
        net::Profile::load();
        for name in ["options.json", "leaderboard.json", "multiplayer.json"] {
            assert_eq!(std::fs::read_to_string(dir.join(format!("{name}.bad"))).ok(), Some(format!("{{ {name}")));
        }
    }

    #[test]
    fn the_list_finds_ghosts_in_the_working_directory() {
        test_dir("ghosts");
        HERE.set(Some(std::path::PathBuf::new()));
        let g = Ghost { course: format!("{}/Test of the list", crate::places::KARST), time: 9.0, s: vec![[0.0; 8]], ..Default::default() };
        save_ghost(&g);
        let got = list_ghosts(false);
        std::fs::remove_file(ghost_name(&g.course)).unwrap();
        assert!(got.iter().any(|x| x.0 == g.course), "{got:?}");
    }
}
