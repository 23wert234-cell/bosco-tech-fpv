//! One running game that goes from map to map by itself, for
//! `tools/map_tour.py`: every stop is started the way the menu does it, with
//! its own picture settings, and leaves a picture and a line about the card.
//!
//! `BOSCO_TOUR=map/rt/foliage/grass/view/time/mode,...` (`-` as map: stay, only
//! the picture settings change), `BOSCO_TOUR_OUT=folder` for the pictures. Nothing of
//! this happens without the variable. `BOSCO_TOUR_STAY=seconds` flies on for so
//! long at each stop, with BOSCO_DEMO, to see what many flights leave behind.
use macroquad::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// GL errors are told instead of forgotten.
pub static LOUD: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    /// None: stay where we are
    pub map: Option<String>,
    pub rt: usize,
    pub foliage: usize,
    pub grass: usize,
    pub view: usize,
    pub time: usize,
    pub mode: usize,
}

pub struct Tour {
    stops: Vec<Stop>,
    at: usize,
    frames: usize,
    still: usize,
    out: Option<String>,
    /// shaders so far
    refused: usize,
    /// seconds to stay at each stop, if longer than a picture takes; since when
    stay: Option<(f64, f64)>,
}

/// Frames at a stop, and how many of them nothing may be loading any more.
const STAY: usize = 40;
const STILL: usize = 12;
/// Longer than this nothing takes; the stop is told as unfinished.
const MOST: usize = 4000;

pub fn parse(s: &str) -> Option<Vec<Stop>> {
    s.split(',')
        .map(|p| {
            let mut f = p.split('/');
            let map = f.next().filter(|m| !m.is_empty())?;
            let n = f.map(|v| v.parse().ok()).collect::<Option<Vec<usize>>>()?;
            let [rt, foliage, grass, view, time, mode] = n[..] else { return None };
            Some(Stop { map: (map != "-").then(|| map.to_string()), rt, foliage, grass, view, time, mode })
        })
        .collect()
}

impl Tour {
    pub fn from_env() -> Option<Tour> {
        let stops = parse(&crate::hook::var("BOSCO_TOUR").ok()?).or_else(|| {
            eprintln!("tour: BOSCO_TOUR is not understood");
            std::process::exit(2)
        })?;
        LOUD.store(true, Relaxed);
        Some(Tour { stops, at: 0, frames: 0, still: 0, out: crate::hook::var("BOSCO_TOUR_OUT").ok(), refused: 0, stay: crate::hook::var("BOSCO_TOUR_STAY").ok().and_then(|v| v.parse().ok()).map(|s| (s, 0.0)) })
    }

    /// The stop that begins with this frame, if one does.
    pub fn next(&mut self) -> Option<Stop> {
        let new = self.frames == 0;
        self.frames += 1;
        if let Some(s) = self.stay.as_mut().filter(|_| new) {
            s.1 = get_time();
        }
        new.then(|| {
            eprintln!("tour: {} begins {:?}", self.at, self.stops[self.at]);
            self.stops[self.at].clone()
        })
    }

    /// Sky, water, leaves and all else that moves by itself stand still, so
    /// two visits show the same.
    pub fn clock(&self) -> f64 {
        if self.stay.is_some() { get_time() } else { 1.0 }
    }

    /// The end of a frame, before it is shown. `loading`: something is still
    /// on its way. Ends the game after the last stop.
    pub fn frame(&mut self, world: &str, things: usize, loading: bool) {
        self.still = if loading { 0 } else { self.still + 1 };
        let n = self.at;
        gl_errors(n);
        let refused = crate::shaders::FAILED.load(Relaxed);
        if refused > self.refused {
            eprintln!("tour: {n} SHADER FAILED");
            self.refused = refused;
        }
        if self.stay.is_some_and(|(long, since)| get_time() - since < long) {
            return;
        }
        if self.frames < MOST && (self.frames < STAY || self.still < STILL) {
            return;
        }
        if self.frames >= MOST && self.stay.is_none() {
            eprintln!("tour: {n} UNFINISHED after {MOST} frames");
        }
        if let Some(dir) = &self.out {
            let img = get_screen_data();
            let (w, h) = (320usize, 180usize);
            let mut ppm = format!("P6 {w} {h} 255\n").into_bytes();
            let (iw, ih) = (img.width as usize, img.height as usize);
            for y in 0..h {
                for x in 0..w {
                    // the mean of a block; the picture starts at the bottom
                    let (x0, x1) = (x * iw / w, ((x + 1) * iw / w).max(x * iw / w + 1));
                    let (y0, y1) = (y * ih / h, ((y + 1) * ih / h).max(y * ih / h + 1));
                    let mut c = [0usize; 3];
                    for j in y0..y1 {
                        for i in x0..x1 {
                            let k = ((ih - 1 - j) * iw + i) * 4;
                            (0..3).for_each(|q| c[q] += img.bytes[k + q] as usize);
                        }
                    }
                    ppm.extend(c.map(|v| (v / ((x1 - x0) * (y1 - y0))) as u8));
                }
            }
            if let Err(e) = std::fs::write(format!("{dir}/{n:04}.ppm"), ppm) {
                eprintln!("tour: no picture: {e}");
            }
        }
        let pages = std::fs::read_to_string("/proc/self/statm").ok().and_then(|s| s.split(' ').nth(1)?.parse::<usize>().ok()).unwrap_or(0);
        let (world, mb) = (world.to_string(), pages / 256);
        gl(move || {
            let mut free = 0;
            // GL_GPU_MEMORY_INFO_CURRENT_AVAILABLE_VIDMEM_NVX, unknown to others
            unsafe {
                macroquad::miniquad::gl::glGetIntegerv(0x9049, &mut free);
                while macroquad::miniquad::gl::glGetError() != 0 {}
            }
            // in one piece: other threads talk as well
            let line = format!("\ntour: {n} done {world} things {things} ram {mb} free {}\n", free / 1024);
            let _ = std::io::Write::write_all(&mut std::io::stderr(), line.as_bytes());
        });
        self.at += 1;
        self.frames = 0;
        self.still = 0;
        if self.at == self.stops.len() {
            gl(|| {
                eprintln!("tour: end");
                std::process::exit(0)
            });
            self.at -= 1;
        }
    }
}

fn gl(f: impl FnOnce() + Send + 'static) {
    unsafe { get_internal_gl() }.quad_context.run_gl(Box::new(move |_| f()));
}

fn gl_errors(n: usize) {
    gl(move || loop {
        match unsafe { macroquad::miniquad::gl::glGetError() } {
            0 => return,
            e => eprintln!("tour: {n} GL ERROR {e:#06x}"),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{places, voxel};

    #[test]
    fn a_tour_is_read() {
        let l = parse("Petra/2/1/2/3/4/1,-/0/0/0/0/2/0").unwrap();
        assert_eq!((l[0].map.as_deref(), l[0].rt, l[0].view, l[0].mode), (Some("Petra"), 2, 3, 1));
        assert_eq!((l[1].map.clone(), l[1].time), (None, 2));
        assert!(parse("Petra/2").is_none() && parse("Petra/a/1/1/1/1/1").is_none() && parse("").is_none());
    }

    /// A place stayed under Block World, was drawn into it and could be hit.
    #[test]
    fn a_new_map_takes_the_place_of_the_old_one() {
        places::enter(places::PETRA);
        assert!(places::active() && !voxel::active());
        voxel::enter(&mut []);
        assert!(voxel::active() && !places::active(), "Petra is still there in Block World");
        places::enter(places::PETRA);
        assert!(places::active() && !voxel::active(), "Block World is still there in Petra");
        places::leave();
    }

    /// The shadows are drawn first in a frame and kept until something
    /// changes. What they are made of has to be the new map's by then: old
    /// trees crashed the game, and old ground left its shade on the new map.
    #[test]
    fn the_new_map_is_built_before_its_shadows() {
        let main = include_str!("main.rs");
        let main = &main[main.find("async fn main()").unwrap()..main.find("mod geometry_tests;").unwrap()];
        let shadows = main.find("let jobs = lit.frame(").expect("where shadows are drawn");
        for made in ["place_field.ready(", "ObstacleMesh::new(", "ScatterMesh::new(", "bldg_meshes = retain(", "relief = StaticMesh::new(", "rocks = StaticMesh::new("] {
            let last = main.rfind(made).unwrap_or_else(|| panic!("{made} is gone: look for its new name"));
            assert!(last < shadows, "{made} comes after the shadows that need it");
        }
    }
}
