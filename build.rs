//! Compiles the commit and the latest changes into the game, for WHATS NEW
//! and to tell whether an update is newer. Without git (a source archive, a
//! container) `BOSCO_BUILD_INFO` may name a file with the output of the
//! `git log` below; without either the game still builds and says so.
use std::path::Path;
use std::process::Command;

const LOG: [&str; 5] = ["log", "--first-parent", "-60", "-z", "--format=%H%x1f%ct%x1f%s%x1f%b"];

fn git(args: &[&str]) -> Option<Vec<u8>> {
    let o = Command::new("git").args(args).output().ok()?;
    o.status.success().then_some(o.stdout)
}

fn from_git() -> Option<Vec<u8>> {
    // not the repository of somebody else around this folder
    if !git(&["rev-parse", "--show-prefix"])?.trim_ascii().is_empty() {
        return None;
    }
    for f in ["HEAD", "logs/HEAD"] {
        let p = String::from_utf8(git(&["rev-parse", "--git-path", f])?).ok()?;
        if Path::new(p.trim_end()).exists() {
            println!("cargo:rerun-if-changed={}", p.trim_end());
        }
    }
    git(&LOG)
}

/// The title of a pull request stands in the body of its merge.
fn title<'a>(subject: &'a str, body: &'a str) -> &'a str {
    let mut t = if subject.starts_with("Merge ") {
        body.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("")
    } else {
        subject.trim()
    };
    // "(#12)" says nothing to a player
    while let Some((a, b)) = t.rsplit_once(" (#") {
        if !b.strip_suffix(')').is_some_and(|n| n.bytes().all(|c| c.is_ascii_digit())) {
            break;
        }
        t = a.trim_end();
    }
    t
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=BOSCO_BUILD_INFO");
    let log = match std::env::var("BOSCO_BUILD_INFO") {
        Ok(p) if !p.is_empty() => {
            println!("cargo:rerun-if-changed={p}");
            std::fs::read(p).ok()
        }
        _ => from_git(),
    };
    let log = String::from_utf8_lossy(&log.unwrap_or_default()).into_owned();
    let mut list = Vec::new();
    for e in log.split('\0') {
        let f: Vec<&str> = e.splitn(4, '\x1f').collect();
        let [hash, date, subject, body] = f[..] else { continue };
        // one line of text without anything that could end it early
        let text: String = title(subject, body).chars().filter(|c| !c.is_control()).take(200).collect();
        list.push(format!("{}\x1f{}\x1f{text}", hash.trim(), date.trim()));
    }
    println!("cargo:rustc-env=BOSCO_CHANGES={}", list.join("\x1e"));
}
