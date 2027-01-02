//! Does every shader there is compile and link? `BOSCO_SHADER_CHECK=1` starts
//! the game, has the driver make all of them, for every map, LIGHTING and
//! preset, and ends with 1 if one failed, else 0. The game itself draws without
//! a thing whose shader failed, and nobody is told more than that it is missing:
//! the arch of Stormfjord was gone on LOW and in every browser.
//!
//! The materials are made by the code that makes them for the game, with
//! pictures of a few dots. TREES, grass and view distance have no shaders of
//! their own. `packaging/appimage/smoke-test.sh` runs this for every build.
use macroquad::prelude::*;
use std::cell::RefCell;
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::Ordering::Relaxed;

pub use macroquad::miniquad::graphics::SHADERS_FAILED as FAILED;

thread_local! {
    /// what was compiled already, while a check runs
    static SEEN: RefCell<Option<HashSet<u64>>> = const { RefCell::new(None) };
}

pub fn checking() -> bool {
    SEEN.with_borrow(|s| s.is_some())
}

/// In a check: whether these two were compiled before. Maps share most of them.
pub fn seen(vs: &str, fs: &str) -> bool {
    SEEN.with_borrow_mut(|s| {
        let Some(s) = s else { return false };
        let mut h = DefaultHasher::new();
        (vs, fs).hash(&mut h);
        !s.insert(h.finish())
    })
}

pub async fn check(noise: &Texture2D) -> ! {
    SEEN.set(Some(HashSet::new()));
    let begin = std::time::Instant::now();
    let mut bad = Vec::new();
    // (what is made before this in main counts as well)
    let mut before = 0;
    let mut told = |what: String| {
        unsafe { get_internal_gl() }.quad_context.finish_gl();
        let now = FAILED.load(Relaxed);
        if now > before {
            eprintln!("shaders: {} FAILED: {what}", now - before);
            bad.push(what);
        }
        before = now;
    };
    told("made at the start".into());
    for lit in [false, true] {
        super::check_looks(noise, lit);
        told(format!("world, sky, water, leaves, glare, arena, lit {lit}"));
    }
    crate::light::check();
    told("shadows of light.rs".into());
    crate::voxel::light_up(&mut crate::voxel::look());
    told("Block World".into());
    crate::places::check(&mut told);
    crate::boom::check();
    crate::downwash::check();
    crate::gallery::check();
    crate::gates::check();
    told("explosions, downwash, gallery, lamps of the gates".into());
    super::check_video();
    told("analog video".into());
    let looks = crate::look::check(&mut told).await;
    let n = SEEN.take().map_or(0, |s| s.len());
    eprintln!("shaders: {looks} sets of map materials, {n} different ones in them, {:.0} s, {} failed", begin.elapsed().as_secs_f32(), FAILED.load(Relaxed));
    std::process::exit(!bad.is_empty() as i32)
}

#[cfg(test)]
mod tests {
    /// Who loads a shader. One more: `check` has to make it as well.
    #[test]
    fn the_check_knows_everybody_who_loads_a_shader() {
        let mut found = Vec::new();
        let mut dirs = vec![std::path::PathBuf::from("src")];
        while let Some(d) = dirs.pop() {
            for f in std::fs::read_dir(d).unwrap().flatten().map(|f| f.path()) {
                if f.is_dir() {
                    dirs.push(f);
                } else if f.extension().is_some_and(|e| e == "rs") && !f.ends_with("shaders.rs") {
                    let s = std::fs::read_to_string(&f).unwrap();
                    let n = ["load_material(", "load_material_small(", "glCreateProgram("].map(|w| s.matches(w).count()).iter().sum::<usize>();
                    if n > 0 {
                        found.push((f.file_name().unwrap().to_string_lossy().into_owned(), n));
                    }
                }
            }
        }
        found.sort();
        let known = [("boom.rs", 1), ("downwash.rs", 1), ("gallery.rs", 1), ("gates.rs", 1), ("light.rs", 2), ("look.rs", 2), ("main.rs", 6), ("nature.rs", 2), ("places.rs", 2), ("voxel.rs", 1)];
        assert_eq!(found, known.map(|(f, n)| (f.to_string(), n)), "a new shader: make it in shaders::check, then count it here");
    }
}
