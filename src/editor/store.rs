//! Where the player's maps are kept: a folder beside the options, or the
//! storage of the browser. And the ways in and out: a dialog, dropped files,
//! downloads.
use super::map::{Map, MAX_NAME};
use super::pack;
use std::path::PathBuf;
use std::rc::Rc;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;

const DIR: &str = "custom_maps";
/// where exported files go
#[cfg(not(target_arch = "wasm32"))]
const OUT: &str = "exported_maps";
pub const EXT: &str = "bosco";
/// more are not listed
const MOST: usize = 400;

pub struct Entry {
    /// name of the file without its ending; empty for the examples
    pub file: String,
    pub map: Rc<Map>,
    pub hash: u64,
}

impl Entry {
    pub fn new(file: String, map: Map) -> Entry {
        Entry { hash: pack::hash(&map), file, map: Rc::new(map) }
    }
}

/// Games that come with this one, to play and to learn from.
const EXAMPLES: [&[u8]; 2] = [include_bytes!("../../assets/maps/container_yard.bosco"), include_bytes!("../../assets/maps/castle_ruin.bosco")];

pub fn examples() -> Vec<Entry> {
    EXAMPLES.iter().filter_map(|b| pack::read(b).ok()).map(|m| Entry::new(String::new(), m.0)).collect()
}

fn load(p: &std::path::Path) -> Option<Map> {
    #[cfg(not(target_arch = "wasm32"))]
    if std::fs::metadata(p).ok()?.len() > pack::MAX_FILE as u64 {
        return None;
    }
    let b = std::fs::read(p).ok()?;
    // (a browser stores only text)
    #[cfg(target_arch = "wasm32")]
    let b = pack::from_text(::std::str::from_utf8(&b).ok()?)?;
    pack::read(&b).ok().map(|m| m.0)
}

/// All maps by name, the examples last, and how many files could not be read.
pub fn list() -> (Vec<Entry>, usize) {
    let mut out: Vec<Entry> = Vec::new();
    let mut bad = 0;
    for dir in crate::data_paths(DIR) {
        let Ok(files) = std::fs::read_dir(&dir) else { continue };
        for p in files.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == EXT)).take(MOST) {
            let file = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            if out.iter().any(|e| e.file == file) {
                continue;
            }
            match load(&p) {
                Some(m) => out.push(Entry::new(file, m)),
                None => bad += 1,
            }
        }
    }
    out.sort_by(|a, b| (&a.map.name, &a.file).cmp(&(&b.map.name, &b.file)));
    out.extend(examples());
    (out, bad)
}

/// A name for a new file, made of letters and digits only. (A file that could
/// not be read or was one too many for the list is there all the same.)
pub fn free(name: &str, taken: &[Entry]) -> String {
    let there = |f: &str| crate::data_paths(DIR).iter().any(|d| {
        let p = d.join(format!("{f}.{EXT}"));
        #[cfg(target_arch = "wasm32")]
        return std::fs::read(p).is_ok();
        #[cfg(not(target_arch = "wasm32"))]
        p.exists()
    });
    unused(name, |f| taken.iter().any(|e| e.file == f) || there(f))
}

fn unused(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut stem: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).take(MAX_NAME).collect();
    stem = stem.trim_matches('_').to_string();
    if stem.is_empty() {
        stem = "map".into();
    }
    (1..).map(|n| if n == 1 { stem.clone() } else { format!("{stem}_{n}") }).find(|f| !taken(f)).unwrap()
}

/// `NAME 2` and so on, if there is a map of this name already.
pub fn free_name(name: &str, taken: &[Entry]) -> String {
    if !taken.iter().any(|e| e.map.name == name) {
        return name.to_string();
    }
    (2..).map(|n| {
        let end = format!(" {n}");
        format!("{}{end}", name.chars().take(MAX_NAME - end.len()).collect::<String>().trim_end())
    }).find(|n| !taken.iter().any(|e| e.map.name == *n)).unwrap()
}

/// Never leaves half a file behind.
fn put(dir: &str, name: &str, b: &[u8]) -> std::io::Result<PathBuf> {
    let mut last = std::io::Error::other("no place to save");
    for base in crate::data_paths(dir) {
        let p = base.join(name);
        #[cfg(target_arch = "wasm32")]
        let r = std::fs::write(&p, pack::to_text(b));
        #[cfg(not(target_arch = "wasm32"))]
        let r = std::fs::create_dir_all(&base).and_then(|_| {
            let new = p.with_extension("new");
            std::fs::write(&new, b)?;
            std::fs::rename(&new, &p)
        });
        match r {
            Ok(()) => return Ok(p),
            Err(e) => last = e,
        }
    }
    Err(last)
}

pub fn save(file: &str, m: &Map) -> Result<(), String> {
    put(DIR, &format!("{file}.{EXT}"), &pack::write(m, false)).map(|_| ()).map_err(|e| {
        eprintln!("maps: {e}");
        if cfg!(target_arch = "wasm32") { "THE BROWSER'S STORAGE IS FULL OR BLOCKED: EXPORT MAPS AND DELETE SOME".into() } else { "NOT SAVED: THE FOLDER CANNOT BE WRITTEN OR THE DISK IS FULL".into() }
    })
}

pub fn remove(file: &str) {
    for base in crate::data_paths(DIR) {
        let _ = std::fs::remove_file(base.join(format!("{file}.{EXT}")));
    }
}

/// Gives the map out as a file. Says where it is.
pub fn export(m: &Map) -> Result<String, String> {
    let name = format!("{}.{EXT}", unused(&m.name, |_| false));
    let b = pack::write(m, false);
    #[cfg(target_arch = "wasm32")]
    {
        crate::platform::save_file(&name, &b);
        Ok(format!("DOWNLOADED: {name}"))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        // (an older one of the same name is not written over)
        let stem = name.trim_end_matches(".bosco");
        let there = |n: &str| crate::data_paths(OUT).iter().any(|d| d.join(n).exists());
        let name = (1..).map(|n| if n == 1 { name.clone() } else { format!("{stem}_{n}.{EXT}") }).find(|n| !there(n)).unwrap();
        let p = put(OUT, &name, &b).map_err(|e| format!("NOT EXPORTED: {e}"))?;
        Ok(format!("SAVED: {}", std::fs::canonicalize(&p).unwrap_or(p).display()))
    }
}

/// A file from outside: its name and what is in it, or why not.
pub type Arrived = Result<(String, Vec<u8>), String>;

#[cfg(not(target_arch = "wasm32"))]
mod way {
    use super::*;
    use std::sync::mpsc::{channel, Receiver};

    thread_local! {
        static OPEN: std::cell::RefCell<Option<Receiver<Option<Arrived>>>> = const { std::cell::RefCell::new(None) };
    }

    fn read(p: &std::path::Path) -> Arrived {
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        match std::fs::metadata(p) {
            Ok(m) if m.len() > pack::MAX_FILE as u64 => Err(pack::Error::TooBig.text().into()),
            Ok(m) if m.is_file() => std::fs::read(p).map(|b| (name, b)).map_err(|_| "THE FILE CANNOT BE READ".into()),
            _ => Err("THE FILE CANNOT BE READ".into()),
        }
    }

    /// The system's dialog, whichever there is; `None` when none could be shown.
    fn dialog() -> Option<Option<PathBuf>> {
        use std::process::Command;
        let mut ways: Vec<Command> = Vec::new();
        if cfg!(target_os = "windows") {
            let mut c = Command::new("powershell");
            c.args(["-NoProfile", "-STA", "-Command", "[Console]::OutputEncoding=[Text.Encoding]::UTF8;Add-Type -AssemblyName System.Windows.Forms;$d=New-Object System.Windows.Forms.OpenFileDialog;$d.Filter='Bosco maps (*.bosco)|*.bosco';if($d.ShowDialog() -eq 'OK'){$d.FileName}"]);
            // (no black window for the shell)
            #[cfg(target_os = "windows")]
            std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
            ways.push(c);
        } else {
            let mut c = Command::new("zenity");
            c.args(["--file-selection", "--title=Open a map", "--file-filter=Bosco maps | *.bosco"]);
            ways.push(c);
            let mut c = Command::new("kdialog");
            c.args(["--getopenfilename", ".", "*.bosco"]);
            ways.push(c);
        }
        // (what the AppImage brings along is not for the system's programs)
        ways.into_iter().find_map(|mut c| c.env_remove("LD_LIBRARY_PATH").output().ok()).map(|o| {
            let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
            (!s.is_empty()).then(|| PathBuf::from(s))
        })
    }

    pub fn pick() {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(match dialog() {
                Some(p) => p.map(|p| read(&p)),
                None => Some(Err("NO FILE DIALOG ON THIS SYSTEM: DROP THE FILE ONTO THIS WINDOW".into())),
            });
        });
        OPEN.set(Some(rx));
    }

    pub fn arrived() -> Option<Arrived> {
        if let Some(f) = macroquad::input::get_dropped_files().into_iter().next() {
            return Some(match (f.path, f.bytes) {
                (Some(p), _) => read(&p),
                (None, Some(b)) => Ok(("map".into(), b)),
                _ => return None,
            });
        }
        let got = OPEN.with_borrow(|o| o.as_ref().and_then(|r| r.try_recv().ok()))?;
        OPEN.set(None);
        got
    }
}

#[cfg(target_arch = "wasm32")]
mod way {
    use super::*;
    pub fn pick() {
        crate::platform::pick_file();
    }
    pub fn arrived() -> Option<Arrived> {
        let (name, b) = crate::platform::file_came()?;
        Some(if b.is_empty() { Err(pack::Error::TooBig.text().into()) } else { Ok((name, b)) })
    }
}

/// Opens the dialog for a file; it comes by `arrived` later.
pub use way::pick;
/// A file that was dropped or picked since the last call.
pub use way::arrived;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_files_and_never_taken_twice() {
        let e = |file: &str, name: &str| Entry { file: file.into(), map: Rc::new(Map { name: name.into(), ..Map::new(0, Default::default()) }), hash: 0 };
        let have = [e("a_b", "A B"), e("a_b_2", "A B 2"), e("map", "X")];
        assert_eq!(free("A/B", &have), "a_b_3");
        assert_eq!(free("../..", &have), "map_2");
        assert_eq!(free_name("A B", &have), "A B 3");
        assert_eq!(free_name("NEW", &have), "NEW");
        let long = "ABCDEFGHIJKLMNOPQRSTUVWX";
        assert_eq!(free_name(long, &[e("l", long)]).len(), MAX_NAME);
    }

    /// A map that cannot be read (damaged, or of a newer game) is not listed
    /// and must not be written over by a new one of its name.
    #[test]
    fn a_new_map_never_replaces_a_file_that_cannot_be_read() {
        let dir = crate::saves::test_dir("store");
        let there = dir.join(DIR).join("my_map.bosco");
        std::fs::create_dir_all(there.parent().unwrap()).unwrap();
        std::fs::write(&there, b"from a newer game").unwrap();
        let (have, bad) = list();
        assert_eq!(bad, 1);
        let file = free("MY MAP", &have);
        save(&file, &Map { name: "MY MAP".into(), ..Map::new(0, Default::default()) }).unwrap();
        assert_eq!(std::fs::read(&there).unwrap(), b"from a newer game");
        assert_eq!(list().0.iter().filter(|e| e.map.name == "MY MAP").count(), 1);
    }
}
