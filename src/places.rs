//! Real places: maps made from open elevation data and OpenStreetMap
//! (sources, licences and what is simplified: docs/PLACES.md).
//!
//! The ground is a height grid. Where it is steep, or where there is an arch,
//! a tunnel or a canyon, squares of 32 m are made of rock instead: a solid
//! that is meshed at load time. Rock and buildings collide by the very
//! triangles that are drawn.
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use std::cell::Cell;
use std::sync::Arc;

mod alpine;
mod arena;
mod campus;
pub mod custom;
pub use custom::set as set_custom;
mod cove;
mod wadi;
mod frost;
mod forge;
mod kiln;
mod ridge;
mod lode;
mod karst;
mod ranch;
mod dock;
mod fjord;
mod etretat;
mod landwasser;
mod paris;
mod petra;
mod oder;
mod quarry;
mod rudersdorf;
#[cfg(test)]
pub mod route;
mod ruin;
mod palos_verdes;
mod santa_monica;
mod scape;

pub const LANDWASSER: &str = "Landwasser";
pub const ETRETAT: &str = "Etretat";
pub const PETRA: &str = "Petra";
pub const RUDERSDORF: &str = "RudersdorfWorks";
pub const CAMPUS: &str = "CollegeCampus";
pub const PARIS: &str = "ParisSeine";
pub const QUARRY: &str = "QuarryWorks";
pub const SANTA_MONICA: &str = "SantaMonica";
pub const PALOS_VERDES: &str = "PalosVerdes";
pub const ALPINE: &str = "AlpineTarn";
pub const ARENA: &str = "ValleyStadium";
pub const COVE: &str = "CoveTown";
pub const WADI: &str = "WadiTemple";
pub const FROST: &str = "FrostDam";
pub const FORGE: &str = "OldForge";
pub const KILN: &str = "DryKiln";
pub const RIDGE: &str = "RidgeShell";
pub const LODE: &str = "RedLode";
pub const KARST: &str = "KarstTown";
pub const RANCH: &str = "PrairieRanch";
pub const DOCK: &str = "DryDock";
pub const FJORD: &str = "Fjordland";
pub const ODER: &str = "OderPowerhouse";
pub const WORLDS: [&str; 23] = [LANDWASSER, ETRETAT, PETRA, RUDERSDORF, CAMPUS, PARIS, ODER, QUARRY, SANTA_MONICA, PALOS_VERDES, ALPINE, ARENA, COVE, WADI, FROST, FORGE, KILN, RIDGE, LODE, KARST, RANCH, DOCK, FJORD];

/// The map somebody made with the editor (`custom::set`).
pub const CUSTOM: &str = "Custom";

/// The name of a `Place::kind`.
fn name_of(kind: usize) -> &'static str {
    WORLDS.get(kind).copied().unwrap_or(CUSTOM)
}

/// Maps of the modern look: the name of their files, and what they are made of.
pub fn modern(world: &str) -> Option<(&'static str, &'static look::Style)> {
    match world {
        QUARRY => Some(("Quarry_look", &look::YARD)),
        ALPINE => Some((ALPINE, &look::ALPS)),
        CUSTOM => Some((CUSTOM, custom::style())),
        ARENA => Some((ARENA, &look::VALLEY)),
        COVE => Some((COVE, &look::HARBOR)),
        WADI => Some((WADI, &look::SANDS)),
        FROST => Some((FROST, &look::SNOWS)),
        FORGE => Some((FORGE, &look::WORKS)),
        KILN => Some((KILN, &look::KILNS)),
        RIDGE => Some((RIDGE, &look::SHELLS)),
        LODE => Some((LODE, &look::LODES)),
        KARST => Some((KARST, &look::KARSTS)),
        RANCH => Some((RANCH, &look::RANCHES)),
        DOCK => Some((DOCK, &look::DOCKS)),
        FJORD => Some((FJORD, &look::FJORDS)),
        _ => None,
    }
}

/// This world is one of the real places.
pub fn is(world: &str) -> bool {
    WORLDS.contains(&world) || world == CUSTOM
}

/// spacing of the ground grid, and the squares that may be rock
const CELL: f32 = 4.0;
const TILE_CELLS: usize = 8;
const TILE: f32 = CELL * TILE_CELLS as f32;
/// ground cells per drawn chunk
const CHUNK_CELLS: usize = 64;

// ---- noise ----

pub fn hash3(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ (z as u32).wrapping_mul(0xcb1a_b31f);
    h = (h ^ (h >> 13)).wrapping_mul(0x5bd1_e995);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    ((h ^ (h >> 14)) & 0xff_ffff) as f32 / 16_777_215.0
}

/// value noise, -1..1
fn noise3(p: Vec3) -> f32 {
    // (a call of floor() costs more than all the rest here)
    let down = |v: f32| v as i32 - (v < 0.0) as i32;
    let (x, y, z) = (down(p.x), down(p.y), down(p.z));
    let t = p - Vec3::new(x as f32, y as f32, z as f32);
    let t = t * t * (3.0 - 2.0 * t);
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let row = |y: i32, z: i32| l(hash3(x, y, z), hash3(x + 1, y, z), t.x);
    2.0 * l(l(row(y, z), row(y + 1, z), t.y), l(row(y, z + 1), row(y + 1, z + 1), t.y), t.z) - 1.0
}

pub fn noise2(x: f32, z: f32, seed: f32) -> f32 {
    noise3(Vec3::new(x, seed * 7.31 + 0.5, z))
}

fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// larger of two solids with a rounded seam
fn smax(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.max(b) + h * h * k * 0.25
}

// ---- height files ----

#[derive(Clone, Default)]
struct Relief {
    w: usize,
    d: usize,
    x0: f32,
    z0: f32,
    cell: f32,
    h: Vec<f32>,
    /// the middle of the map in more detail
    near: Option<Box<Near>>,
}

/// Ground every metre around the middle of a map. Triangles split only as far
/// as the ground asks for: right angles in the odd corners, long sides from
/// one even corner to the next, so neighbours always share whole edges. The
/// heights lie on the triangles drawn close up; what is seen is what is hit.
#[derive(Clone)]
struct Near {
    /// cells per side, a power of two, around the middle of the map
    n: usize,
    h: Vec<f32>,
    /// how far off the ground is if a triangle isn't split at this corner
    off: Vec<f32>,
}

/// Blocks of the near ground that are drawn as one.
const NEAR_CELLS: usize = 128;
/// how coarse it may get by distance: error and longest side in metres, from, to
const NEAR_LOD: [(f32, f32, f32, f32); 3] = [(0.025, 4.0, 0.0, 90.0), (0.09, 8.0, 90.0, 420.0), (0.35, 16.0, 420.0, f32::MAX)];

impl Near {
    /// Its rim is laid onto the wide grid, so no gap opens between the two.
    fn new(wide: &Relief, fine: &Relief) -> Option<Near> {
        let n = fine.w - 1;
        if !n.is_power_of_two() || n < NEAR_CELLS || fine.d != fine.w || fine.cell != 1.0 || fine.x0 != -(n as f32) * 0.5 || fine.z0 != fine.x0 {
            return None;
        }
        let mut near = Near { n, h: fine.h.clone(), off: vec![0.0; (n + 1) * (n + 1)] };
        for k in 0..=n {
            for (i, j) in [(k, 0), (k, n), (0, k), (n, k)] {
                near.h[j * (n + 1) + i] = wide.at(i as f32 + fine.x0, j as f32 + fine.x0);
            }
        }
        // from the smallest triangles up; one that is split splits its parents
        let mut len = 1;
        while len < n {
            // corners in the middle of level or upright sides of 2 len
            for j in (0..=n).step_by(len) {
                for i in (0..=n).step_by(len) {
                    let (a, b) = (i / len % 2, j / len % 2);
                    if a + b == 1 {
                        let (p, q) = if a == 1 { ((i - len, j), (i + len, j)) } else { ((i, j - len), (i, j + len)) };
                        let mut e = near.bend((i, j), p, q);
                        if len > 1 {
                            let k = len / 2;
                            for (x, y) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                                e = e.max(near.off_at(i as isize + x * k as isize, j as isize + y * k as isize));
                            }
                        }
                        near.off[j * (n + 1) + i] = e;
                    }
                }
            }
            // and of the slanted ones around the middles of the squares
            for j in (len..n).step_by(2 * len) {
                for i in (len..n).step_by(2 * len) {
                    // which way it is cut turns from square to square
                    let e = if (i / len / 2 + j / len / 2) % 2 == 0 { near.bend((i, j), (i - len, j - len), (i + len, j + len)) } else { near.bend((i, j), (i + len, j - len), (i - len, j + len)) };
                    let l = len as isize;
                    let e = [(-l, 0), (l, 0), (0, -l), (0, l)].iter().fold(e, |e, d| e.max(near.off_at(i as isize + d.0, j as isize + d.1)));
                    near.off[j * (n + 1) + i] = e;
                }
            }
            len *= 2;
        }
        // the ground itself is what the finest of the drawn meshes shows
        let was = near.h.clone();
        let mut h = was.clone();
        near.each(NEAR_LOD[0].0, NEAR_LOD[0].1, &mut |t| {
            let v = t.map(|(i, j)| vec2(i as f32, j as f32));
            let y = t.map(|(i, j)| was[j * (n + 1) + i]);
            let all = (v[1] - v[0]).perp_dot(v[2] - v[0]);
            let (lo, hi) = (v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2]));
            for j in lo.y as usize..=hi.y as usize {
                for i in lo.x as usize..=hi.x as usize {
                    let p = vec2(i as f32, j as f32);
                    let k = [(v[1] - p).perp_dot(v[2] - p) / all, (v[2] - p).perp_dot(v[0] - p) / all, (v[0] - p).perp_dot(v[1] - p) / all];
                    if k.iter().all(|k| *k >= 0.0) {
                        h[j * (n + 1) + i] = k[0] * y[0] + k[1] * y[1] + k[2] * y[2];
                    }
                }
            }
        });
        near.h = h;
        Some(near)
    }

    fn get(&self, i: usize, j: usize) -> f32 {
        self.h[j * (self.n + 1) + i]
    }

    fn off_at(&self, i: isize, j: isize) -> f32 {
        let n = self.n as isize;
        if i < 0 || j < 0 || i > n || j > n { 0.0 } else { self.off[(j * (n + 1) + i) as usize] }
    }

    fn bend(&self, m: (usize, usize), p: (usize, usize), q: (usize, usize)) -> f32 {
        (self.get(m.0, m.1) - (self.get(p.0, p.1) + self.get(q.0, q.1)) * 0.5).abs()
    }

    /// All triangles that show the ground with at most this error and with
    /// level sides no longer than `long`.
    fn each(&self, error: f32, long: f32, f: &mut dyn FnMut([(usize, usize); 3])) {
        let n = self.n;
        // right angle in c, facing the sky
        let mut todo = vec![[(0, 0), (n, n), (n, 0)], [(n, n), (0, 0), (0, n)]];
        while let Some([a, b, c]) = todo.pop() {
            let m = ((a.0 + b.0) / 2, (a.1 + b.1) / 2);
            // its longest level side
            let level = a.0.abs_diff(b.0).max(a.1.abs_diff(b.1));
            if level > 1 && (level as f32 > long || self.off[m.1 * (n + 1) + m.0] > error) {
                todo.push([c, a, m]);
                todo.push([b, c, m]);
            } else {
                f([a, b, c]);
            }
        }
    }

    fn covers(&self, x: f32, z: f32) -> bool {
        x.abs().max(z.abs()) < self.n as f32 * 0.5
    }

    /// Height of the triangle at a spot inside.
    fn at(&self, x: f32, z: f32) -> f32 {
        let o = self.n as f32 * 0.5;
        let (u, v) = ((x + o).clamp(0.0, self.n as f32 - 1e-3), (z + o).clamp(0.0, self.n as f32 - 1e-3));
        let (i, j) = (u as usize, v as usize);
        let (u, v) = (u - i as f32, v - j as f32);
        let k = j * (self.n + 1) + i;
        let (a, b, c, d) = (self.h[k], self.h[k + 1], self.h[k + self.n + 1], self.h[k + self.n + 2]);
        if (i + j) % 2 == 0 {
            // cut from a to d
            if u > v { a + (b - a) * u + (d - b) * v } else { a + (c - a) * v + (d - c) * u }
        } else if u + v < 1.0 {
            a + (b - a) * u + (c - a) * v
        } else {
            d + (c - d) * (1.0 - u) + (b - d) * (1.0 - v)
        }
    }
}

impl Relief {
    /// The format is described in tools/places_data.py.
    fn decode(b: &[u8]) -> Option<Relief> {
        if b.len() < 28 || !matches!(&b[..4], b"PLH1" | b"PLH2") {
            return None;
        }
        let f = |i: usize| f32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        let (w, d) = (u16::from_le_bytes([b[4], b[5]]) as usize, u16::from_le_bytes([b[6], b[7]]) as usize);
        let (base, step) = (f(20), f(24));
        // the second kind is a grey picture: lower bytes of the numbers, below them the upper ones
        let grey = if &b[..4] == b"PLH2" { Some(Image::from_file_with_format(&b[28..], Some(ImageFormat::Png)).ok().filter(|i| i.bytes.len() == w * d * 8)?.bytes) } else { None };
        let mut at = 28;
        let mut var = || {
            let (mut v, mut s) = (0u32, 0);
            loop {
                let c = *b.get(at)?;
                at += 1;
                v |= ((c & 127) as u32) << s;
                s += 7;
                if c < 128 || s > 28 {
                    return Some(v);
                }
            }
        };
        let mut q = vec![0i32; w * d];
        let mut zeros = 0;
        for j in 0..d {
            for i in 0..w {
                let v = if let Some(p) = &grey {
                    let k = j * w + i;
                    let v = p[k * 4] as u32 | (p[(k + w * d) * 4] as u32) << 8;
                    (v >> 1) as i32 ^ -((v & 1) as i32)
                } else if zeros > 0 {
                    zeros -= 1;
                    0
                } else {
                    let v = var()?;
                    if v == 0 {
                        zeros = var()?;
                    }
                    (v >> 1) as i32 ^ -((v & 1) as i32)
                };
                let left = if i > 0 { q[j * w + i - 1] } else { 0 };
                let (up, corner) = if j > 0 { (q[(j - 1) * w + i], if i > 0 { q[(j - 1) * w + i - 1] } else { 0 }) } else { (0, 0) };
                q[j * w + i] = v + left + up - corner;
            }
        }
        Some(Relief { w, d, x0: f(8), z0: f(12), cell: f(16), h: q.iter().map(|&v| base + v as f32 * step).collect(), near: None })
    }

    fn load(name: &str) -> Relief {
        let path = format!("data/places/{name}.hgt");
        std::fs::read(&path).ok().and_then(|b| Relief::decode(&b)).unwrap_or_else(|| {
            eprintln!("places: {path} is missing or damaged");
            Relief { w: 2, d: 2, x0: -1000.0, z0: -1000.0, cell: 2000.0, h: vec![0.0; 4], near: None }
        })
    }

    /// Lay a finer grid over the middle.
    fn refine(&mut self, name: &str) {
        self.near = Near::new(self, &Relief::load(name)).map(Box::new);
    }

    fn close(&self, x: f32, z: f32) -> Option<&Near> {
        self.near.as_deref().filter(|n| n.covers(x, z))
    }

    /// The height the drawn ground really has, not the smooth one.
    fn drawn(&self, x: f32, z: f32) -> f32 {
        if let Some(n) = self.close(x, z) {
            return n.at(x, z);
        }
        let (u, w) = ((x - self.x0) / self.cell, (z - self.z0) / self.cell);
        let (i, k) = ((u.max(0.0) as usize).min(self.w - 2), (w.max(0.0) as usize).min(self.d - 2));
        let (fu, fw) = (u - i as f32, w - k as f32);
        let at = |i: usize, k: usize| self.h[k * self.w + i];
        if fu + fw <= 1.0 {
            at(i, k) + (at(i + 1, k) - at(i, k)) * fu + (at(i, k + 1) - at(i, k)) * fw
        } else {
            at(i + 1, k + 1) + (at(i, k + 1) - at(i + 1, k + 1)) * (1.0 - fu) + (at(i + 1, k) - at(i + 1, k + 1)) * (1.0 - fw)
        }
    }

    fn at(&self, x: f32, z: f32) -> f32 {
        if let Some(n) = self.close(x, z) {
            return n.at(x, z);
        }
        let u = ((x - self.x0) / self.cell).clamp(0.0, self.w as f32 - 1.001);
        let v = ((z - self.z0) / self.cell).clamp(0.0, self.d as f32 - 1.001);
        let (i, j) = (u as usize, v as usize);
        let (fu, fv) = (u - i as f32, v - j as f32);
        let r = &self.h[j * self.w + i..];
        let (a, b, c, d) = (r[0], r[1], r[self.w], r[self.w + 1]);
        let lo = a + (b - a) * fu;
        lo + (c + (d - c) * fu - lo) * fv
    }

    /// smooth between the points of a coarse grid
    fn cubic(&self, x: f32, z: f32) -> f32 {
        let u = ((x - self.x0) / self.cell).clamp(0.0, self.w as f32 - 1.001);
        let v = ((z - self.z0) / self.cell).clamp(0.0, self.d as f32 - 1.001);
        let (i, j) = (u as isize, v as isize);
        let w = |t: f32| {
            [((-0.5 * t + 1.0) * t - 0.5) * t, (1.5 * t - 2.5) * t * t + 1.0, ((-1.5 * t + 2.0) * t + 0.5) * t, (0.5 * t - 0.5) * t * t]
        };
        let (a, b) = (w(u - i as f32), w(v - j as f32));
        let g = |i: isize, j: isize| self.h[j.clamp(0, self.d as isize - 1) as usize * self.w + i.clamp(0, self.w as isize - 1) as usize];
        (0..4).map(|n| b[n] * (0..4).map(|m| a[m] * g(i + m as isize - 1, j + n as isize - 1)).sum::<f32>()).sum()
    }
}

/// Work through `items` on all cores; in the browser one after the other.
pub fn spread<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    #[cfg(target_arch = "wasm32")]
    return items.iter().map(f).collect();
    #[cfg(not(target_arch = "wasm32"))]
    {
        let n = crate::cores::count().min(12);
        let next = std::sync::atomic::AtomicUsize::new(0);
        let mut out: Vec<(usize, R)> = std::thread::scope(|s| {
            let workers: Vec<_> = (0..n)
                .map(|_| {
                    s.spawn(|| {
                        crate::cores::all();
                        let mut mine = Vec::new();
                        loop {
                            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let Some(t) = items.get(i) else { break mine };
                            mine.push((i, f(t)));
                        }
                    })
                })
                .collect();
            workers.into_iter().flat_map(|w| w.join().unwrap()).collect()
        });
        out.sort_unstable_by_key(|r| r.0);
        out.into_iter().map(|r| r.1).collect()
    }
}

// ---- collision ----

/// Triangles sorted into boxes of 4 x 8 x 4 m.
#[derive(Default)]
struct Tris {
    v: Vec<Vec3>,
    t: Vec<[u32; 3]>,
    /// triangles from here on belong to buildings, not to the ground
    built: u32,
    /// squares per side of the map, and per square its first box and floor
    side: usize,
    half: f32,
    squares: Vec<(u32, i32, i32)>,
    first: Vec<u32>,
    list: Vec<u32>,
    /// the space that every `GROUP` entries of the list take up, and every
    /// `GROUP` of those
    around: [Vec<(Vec3, Vec3)>; 2],
    /// highest point of every cell, buildings too
    tops: Vec<f32>,
}

const BIN: f32 = 8.0;

/// Scanned things have thousands of triangles in one box, neighbours mostly
/// one after the other: so many at once are left out when they are far off.
const GROUP: usize = 16;
/// Room for rounding, so that leaving out never changes an answer.
const SLACK: Vec3 = Vec3::splat(0.02);

/// Counts what is looked at, for the tests: time would depend on the computer.
#[cfg(test)]
pub mod work {
    use super::Cell;
    thread_local!(static N: Cell<u64> = const { Cell::new(0) });
    thread_local!(pub static ALL: Cell<bool> = const { Cell::new(false) });
    /// Leave nothing out, to compare.
    pub fn all() -> bool {
        ALL.with(|a| a.get())
    }
    pub fn add(n: u64) {
        N.with(|c| c.set(c.get() + n));
    }
    pub fn take() -> u64 {
        N.with(|c| c.replace(0))
    }
}

impl Tris {
    fn square(&self, x: f32, z: f32) -> Option<usize> {
        let (i, j) = (((x + self.half) / TILE).floor(), ((z + self.half) / TILE).floor());
        let n = self.side as f32;
        (i >= 0.0 && j >= 0.0 && i < n && j < n).then(|| j as usize * self.side + i as usize)
    }

    fn sort(&mut self, half: f32) {
        (self.half, self.side) = (half, (2.0 * half / TILE).round() as usize);
        let side = self.side as i32;
        let tri = |t: &[u32; 3]| t.map(|i| self.v[i as usize]);
        let cells = |t: &[u32; 3]| {
            let [a, b, c] = tri(t);
            let (lo, hi) = (a.min(b).min(c), a.max(b).max(c));
            let g = |v: f32| (((v + half) / CELL).floor() as i32).clamp(0, side * TILE_CELLS as i32 - 1);
            (g(lo.x - 0.01), g(hi.x + 0.01), g(lo.z - 0.01), g(hi.z + 0.01), ((lo.y - 0.01) / BIN).floor() as i32, ((hi.y + 0.01) / BIN).floor() as i32)
        };
        const TC: i32 = TILE_CELLS as i32;
        // height range of every square
        let mut range = vec![(i32::MAX, i32::MIN); (side * side) as usize];
        for t in &self.t {
            let (x0, x1, z0, z1, y0, y1) = cells(t);
            for z in z0 / TC..=z1 / TC {
                for x in x0 / TC..=x1 / TC {
                    let r = &mut range[(z * side + x) as usize];
                    *r = (r.0.min(y0), r.1.max(y1));
                }
            }
        }
        let mut n = 0u32;
        self.squares = range
            .iter()
            .map(|&(a, b)| {
                let at = n;
                n += if b >= a { (b - a + 1) as u32 * (TC * TC) as u32 } else { 0 };
                (at, a, b)
            })
            .collect();
        let squares = &self.squares;
        let each = |t: &[u32; 3], f: &mut dyn FnMut(usize)| {
            let (x0, x1, z0, z1, y0, y1) = cells(t);
            for z in z0..=z1 {
                for x in x0..=x1 {
                    let (at, lo, hi) = squares[(z / TC * side + x / TC) as usize];
                    let rows = (hi - lo + 1) as usize;
                    let col = (z % TC * TC + x % TC) as usize;
                    for y in y0..=y1 {
                        f(at as usize + col * rows + (y - lo) as usize);
                    }
                }
            }
        };
        let mut first = vec![0u32; n as usize + 1];
        for t in &self.t {
            each(t, &mut |c| first[c + 1] += 1);
        }
        for i in 0..n as usize {
            first[i + 1] += first[i];
        }
        let mut at = first.clone();
        let mut list = vec![0u32; first[n as usize] as usize];
        for (i, t) in self.t.iter().enumerate() {
            each(t, &mut |c| {
                list[at[c] as usize] = i as u32;
                at[c] += 1;
            });
        }
        let small: Vec<(Vec3, Vec3)> = list
            .chunks(GROUP)
            .map(|c| {
                let p = || c.iter().flat_map(|&i| tri(&self.t[i as usize]));
                (p().fold(Vec3::MAX, Vec3::min) - SLACK, p().fold(Vec3::MIN, Vec3::max) + SLACK)
            })
            .collect();
        let big = small.chunks(GROUP).map(|c| c.iter().fold((Vec3::MAX, Vec3::MIN), |a, b| (a.0.min(b.0), a.1.max(b.1)))).collect();
        self.around = [small, big];
        let row = (side * TC) as usize;
        let mut tops = vec![f32::MIN; row * row];
        for t in &self.t {
            let (x0, x1, z0, z1, ..) = cells(t);
            let top = tri(t).iter().fold(f32::MIN, |a, p| a.max(p.y));
            for z in z0..=z1 {
                for x in x0..=x1 {
                    let c = &mut tops[z as usize * row + x as usize];
                    *c = c.max(top);
                }
            }
        }
        (self.first, self.list, self.tops) = (first, list, tops);
    }

    /// A triangle comes closer to a point than `r`.
    fn touches(&self, p: Vec3, r: f32) -> bool {
        self.closer(p, r, true) < r
    }

    /// Distance to the nearest triangle, at most `r`.
    fn gap(&self, p: Vec3, r: f32) -> f32 {
        self.closer(p, r, false)
    }

    /// The same; `any`: the first one within `r` will do.
    fn closer(&self, p: Vec3, r: f32, any: bool) -> f32 {
        let d = Cell::new(r);
        // most are far off, and that shows from the box around them
        let near = |lo: Vec3, hi: Vec3| (lo - p).max(p - hi).max_element() < d.get();
        for bin in self.boxes(p, r) {
            let done = self.pick(bin, near, |i| {
                let c = self.corners(i);
                if near(c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2])) {
                    d.set(d.get().min(p.distance(closest_on_triangle(p, c))));
                }
                any && d.get() < r
            });
            if done {
                break;
            }
        }
        d.get()
    }

    fn corners(&self, i: u32) -> [Vec3; 3] {
        self.t[i as usize].map(|k| self.v[k as usize])
    }

    /// Boxes of one column between two heights: the foot of each, and what is
    /// in it as a piece of the list.
    fn column(&self, x: f32, z: f32, lo: f32, hi: f32) -> impl DoubleEndedIterator<Item = (f32, std::ops::Range<usize>)> {
        let (at, a, b) = self.square(x, z).map_or((0, 0, -1), |s| self.squares[s]);
        let sub = |v: f32| ((((v + self.half) / CELL).floor() as i64).rem_euclid(TILE_CELLS as i64)) as usize;
        let rows = b.saturating_sub(a).saturating_add(1).max(0) as usize;
        let col = at as usize + (sub(z) * TILE_CELLS + sub(x)) * rows;
        let (y0, y1) = (((lo / BIN).floor() as i32).max(a), ((hi / BIN).floor() as i32).min(b));
        (y0..=y1).map(move |y| {
            let c = col + (y - a) as usize;
            (y as f32 * BIN, self.first[c] as usize..self.first[c + 1] as usize)
        })
    }

    /// Every triangle of a piece of the list, in its order, but whole groups
    /// are left out where `may` says no to the space they take up. Ends when
    /// `f` says true, and tells so.
    fn pick(&self, r: std::ops::Range<usize>, may: impl Fn(Vec3, Vec3) -> bool, mut f: impl FnMut(u32) -> bool) -> bool {
        #[cfg(test)]
        work::add(1);
        #[cfg(test)]
        let may = |lo, hi| {
            work::add(1);
            work::all() || may(lo, hi)
        };
        const MANY: usize = GROUP * GROUP;
        let mut at = r.start;
        while at < r.end {
            if r.end - at > 2 * GROUP && (at == r.start || at % MANY == 0) {
                let (lo, hi) = self.around[1][at / MANY];
                if !may(lo, hi) {
                    at = (at / MANY + 1) * MANY;
                    continue;
                }
            }
            let end = ((at / GROUP + 1) * GROUP).min(r.end);
            let (lo, hi) = self.around[0][at / GROUP];
            if may(lo, hi) {
                #[cfg(test)]
                work::add((end - at) as u64);
                if self.list[at..end].iter().any(|&i| f(i)) {
                    return true;
                }
            }
            at = end;
        }
        false
    }

    /// Where a vertical line meets those of a box between two heights.
    fn upright(&self, r: std::ops::Range<usize>, at: (f32, f32), high: (f32, f32), once: bool, mut f: impl FnMut(u32, (f32, bool))) {
        let may = |lo: Vec3, hi: Vec3| at.0 >= lo.x && at.0 <= hi.x && at.1 >= lo.z && at.1 <= hi.z && high.1 >= lo.y && high.0 <= hi.y;
        self.pick(r, may, |i| {
            if let Some(h) = self.cross(i, at.0, at.1, once) {
                f(i, h);
            }
            false
        });
    }

    /// Where the vertical line through a spot meets a triangle, and whether
    /// its upper side faces the sky.
    /// With `once` a line right through an edge meets only one of the two
    /// triangles there, as counting needs it.
    fn cross(&self, i: u32, x: f32, z: f32, once: bool) -> Option<(f32, bool)> {
        let [a, b, c] = self.corners(i);
        // the same sum for both triangles at an edge, or a ray slips between
        let half = |p: Vec3, q: Vec3| (q.x - p.x) * (z - p.z) - (q.z - p.z) * (x - p.x);
        let e = |p: Vec3, q: Vec3| if (p.x, p.z) < (q.x, q.z) { half(p, q) + 0.0 } else { -(half(q, p) + 0.0) };
        let (u, v, w) = (e(b, c), e(c, a), e(a, b));
        let plus = [u, v, w].iter().filter(|e| e.is_sign_positive()).count();
        if once && plus != 0 && plus != 3 || !((u >= 0.0 && v >= 0.0 && w >= 0.0) || (u <= 0.0 && v <= 0.0 && w <= 0.0)) {
            return None;
        }
        let s = u + v + w;
        (s.abs() > 1e-7).then(|| ((a.y * u + b.y * v + c.y * w) / s, s < 0.0))
    }

    /// The highest ground at or below `y`.
    fn below(&self, x: f32, z: f32, y: f32, built: bool) -> Option<f32> {
        for (foot, bin) in self.column(x, z, f32::MIN, y).rev() {
            // what a triangle does below this box is found again further down
            let mut best: Option<f32> = None;
            self.upright(bin, (x, z), (foot - 1e-3, y), false, |i, h| {
                if (built || i < self.built) && h.1 && h.0 <= y && h.0 >= foot - 1e-3 {
                    best = Some(best.map_or(h.0, |b| if h.0.total_cmp(&b).is_ge() { h.0 } else { b }));
                }
            });
            if let Some(h) = best {
                return Some(h);
            }
        }
        None
    }

    /// Is a point over the highest thing of its cell, the ground too?
    fn over(&self, p: Vec3) -> bool {
        #[cfg(test)]
        if work::all() {
            return false;
        }
        let g = |v: f32| ((v + self.half) / CELL).floor() as usize;
        self.square(p.x, p.z).is_some() && p.y > self.tops[g(p.z) * self.side * TILE_CELLS + g(p.x)] + SLACK.y
    }

    /// Are there more roofs than ceilings above a point? Counting them all
    /// lets solids overlap.
    fn inside(&self, p: Vec3) -> bool {
        if self.over(p) {
            return false;
        }
        let mut n = 0;
        for (foot, bin) in self.column(p.x, p.z, p.y, 1e6) {
            self.upright(bin, (p.x, p.z), (p.y.max(foot), foot + BIN), true, |_, h| {
                if h.0 > p.y && h.0 >= foot && h.0 < foot + BIN {
                    n += if h.1 { 1 } else { -1 };
                }
            });
        }
        n > 0
    }

    /// The boxes that `r` around a point reaches into.
    fn boxes(&self, p: Vec3, r: f32) -> impl Iterator<Item = std::ops::Range<usize>> {
        let g = |v: f32| ((v + self.half) / CELL).floor();
        let mid = |c: f32| (c + 0.5) * CELL - self.half;
        let to = |a: f32, b: f32| std::iter::successors(Some(a), |v| Some(v + 1.0)).take_while(move |v| *v <= b);
        let (x0, x1, z0, z1) = (g(p.x - r), g(p.x + r), g(p.z - r), g(p.z + r));
        to(z0, z1).flat_map(move |z| to(x0, x1).map(move |x| (mid(x), mid(z)))).flat_map(move |(x, z)| self.column(x, z, p.y - r, p.y + r)).map(|b| b.1)
    }

    fn push_out(&self, p: Vec3, r: f32) -> Option<(Vec3, f32)> {
        const DEEP: f32 = 1.2;
        let far = r.max(DEEP);
        // the closest triangle; at a shared edge the one facing the point most,
        // of cloth with two sides the one towards the point
        let best: Cell<Option<(f32, f32, Vec3, Vec3)>> = Cell::new(None);
        // not so far off that it could no longer be the closest
        let may = |lo: Vec3, hi: Vec3| {
            let room = best.get().map_or(far, |b| b.0) + SLACK.x;
            (lo - p).max(p - hi).max(Vec3::ZERO).length_squared() <= room * room
        };
        for bin in self.boxes(p, far) {
            self.pick(bin, may, |i| {
                let t = self.corners(i);
                #[cfg(test)]
                let may = |lo, hi| work::all() || may(lo, hi);
                if !may(t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2])) {
                    return false;
                }
                let q = closest_on_triangle(p, t);
                let d = p.distance(q);
                // (a triangle without area has no distance, and would hide all others)
                if !(d <= far) {
                    return false;
                }
                let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                let face = if d > 1e-5 { ((p - q) / d).dot(n) } else { 0.0 };
                let more = |b: f32| face.abs() > b.abs() + 1e-4 || (face > b && face.abs() > b.abs() - 1e-4);
                if best.get().is_none_or(|b| d < b.0 - 1e-4 || (d < b.0 + 1e-4 && more(b.1))) {
                    best.set(Some((d, face, q, n)));
                }
                false
            });
        }
        let (d, face, q, n) = best.get()?;
        if d <= 1e-5 {
            return Some((n, r));
        }
        if face < 0.0 {
            return Some(((q - p) / d, d + r));
        }
        (d < r).then(|| ((p - q) / d, r - d))
    }

    /// Share of the way from `a` to `b` at which a surface is hit from outside.
    fn hit(&self, a: Vec3, b: Vec3) -> Option<f32> {
        let d = b - a;
        let len = vec2(d.x, d.z).length();
        let n = (len / CELL).ceil().max(1.0) as usize;
        let mut best = f32::MAX;
        // the columns along the way, each with its share of the height
        let g = |v: f32| ((v + self.half) / CELL).floor();
        let mid = |c: f32| (c + 0.5) * CELL - self.half;
        for k in 0..n {
            let (p, q) = (a + d * (k as f32 / n as f32), a + d * ((k + 1) as f32 / n as f32));
            let (lo, hi) = (p.min(q), p.max(q));
            let mut x = g(lo.x);
            while x <= g(hi.x) {
                let mut z = g(lo.z);
                while z <= g(hi.z) {
                    for (_, bin) in self.column(mid(x), mid(z), lo.y, hi.y) {
                        self.pick(bin, |a, b| lo.cmple(b).all() && hi.cmpge(a).all(), |i| {
                            if let Some(t) = ray_triangle(a, d, self.corners(i)) {
                                best = best.min(t);
                            }
                            false
                        });
                    }
                    z += 1.0;
                }
                x += 1.0;
            }
            if best <= (k + 1) as f32 / n as f32 {
                break;
            }
        }
        (best <= 1.0).then_some(best)
    }
}

fn ray_triangle(o: Vec3, d: Vec3, [a, b, c]: [Vec3; 3]) -> Option<f32> {
    let (e, f) = (b - a, c - a);
    let n = e.cross(f);
    let k = -d.dot(n);
    if k <= 1e-9 {
        return None;
    }
    let ao = o - a;
    let t = ao.dot(n) / k;
    if !(0.0..=1.0).contains(&t) {
        return None;
    }
    let m = ao.cross(d);
    let (u, v) = (f.dot(m) / k, -e.dot(m) / k);
    (u >= -1e-5 && v >= -1e-5 && u + v <= 1.0001).then_some(t)
}

pub fn closest_on_triangle(p: Vec3, [a, b, c]: [Vec3; 3]) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 >= d3 && d5 >= d6 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let k = 1.0 / (va + vb + vc);
    a + ab * (vb * k) + ac * (vc * k)
}

// ---- building with triangles ----

/// What a surface is made of; the shader draws it by this number.
#[derive(Clone, Copy, PartialEq)]
enum Mat {
    /// rock, soil, grass, sand: by slope and by what is painted on
    Ground = 0,
    /// squared stone blocks; uv in metres
    Blocks = 1,
    /// cut from the living rock
    Carved = 2,
    /// one colour, packed into uv.x
    Paint = 3,
    /// a plastered wall with windows; uv.y is the height above the street
    House = 4,
    River = 5,
    /// roof tiles, colour in uv.x
    Roof = 6,
    /// a school wall, colour in uv.x; uv.y is the height above its foot, plus
    /// 0 for classrooms, 100 workshops, 200 no windows, 300 brick offices, 400
    /// high windows, 500 a screen of patterned blocks, 600 bare
    /// brick, 700 smooth plaster, 800 plaster over brick with small windows, 900
    /// tall panels, 1000 tall dark bays, 1100 plaster over brick, 1200 the same
    /// with a row of windows
    Front = 7,
    /// chain link; uv in metres, 1000 higher for black netting
    Net = 8,
    /// letters and marks, uv on the sheet of signs
    Sign = 9,
    /// old concrete, plastered brick and window panes; uv in metres
    Concrete = 10,
    Brick = 11,
    Panes = 12,
    /// a house front in Paris; uv.x holds tone, style and height of the eaves
    /// (`paris::code`), uv.y is the height above the street
    Stone = 13,
    /// its roof: uv.y is the height above the eaves, 50 and more for the top
    Zinc = 14,
    /// the ironwork of the tower; uv.y 10 to 11 is a lattice girder
    Iron = 15,
}

fn pack(c: [f32; 3]) -> f32 {
    let b = c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round());
    b[0] * 65536.0 + b[1] * 256.0 + ((b[2] / 8.0).round() * 8.0).clamp(8.0, 240.0)
}

/// Everything that is built rather than grown.
#[derive(Default)]
struct Build {
    v: Vec<Vertex>,
    t: Vec<[u32; 3]>,
    /// triangles nobody can bump into: roads, water
    ghost: Vec<[u32; 3]>,
    /// solid, but with holes to look through
    nets: Vec<[u32; 3]>,
    /// thin paint on the ground, not drawn from far away
    decals: Vec<[u32; 3]>,
    /// solid, but too small to be drawn from far away
    fine: Vec<[u32; 3]>,
    /// what is square and lies along the axes, corner to corner: thin walls
    /// for the server, see `solid_columns`
    #[cfg(test)]
    boxes: Vec<(Vec3, Vec3)>,
}

impl Build {
    #[cfg(test)]
    fn boxed(&mut self, o: Vec3, sides: [Vec3; 3]) {
        if sides.iter().all(|s| s.abs().max_element() > s.length() - 1e-3) {
            let e = o + sides[0] + sides[1] + sides[2];
            self.boxes.push((o.min(e), o.max(e)));
        }
    }

    fn vert(&mut self, p: Vec3, n: Vec3, uv: Vec2, m: Mat) -> u32 {
        let mut v = Vertex::new2(p, uv, WHITE);
        v.normal = Vec4::new(n.x, n.y, n.z, m as u8 as f32);
        self.v.push(v);
        self.v.len() as u32 - 1
    }

    /// Corners anticlockwise as seen from outside.
    fn quad(&mut self, p: [Vec3; 4], uv: [Vec2; 4], m: Mat) {
        let n = ((p[2] - p[0]).cross(p[3] - p[1])).normalize_or_zero();
        let i = [0, 1, 2, 3].map(|k| self.vert(p[k], n, uv[k], m));
        self.t.push([i[0], i[1], i[2]]);
        self.t.push([i[0], i[2], i[3]]);
    }

    fn net(&mut self, p: [Vec3; 4], uv: [Vec2; 4]) {
        self.quad(p, uv, Mat::Net);
        self.nets.extend(self.t.split_off(self.t.len() - 2));
    }

    fn decal(&mut self, p: [Vec3; 4], uv: [Vec2; 4], m: Mat) {
        let i = [0, 1, 2, 3].map(|k| self.vert(p[k], Vec3::Y, uv[k], m));
        self.decals.extend([[i[0], i[1], i[2]], [i[0], i[2], i[3]]]);
    }

    fn tri(&mut self, p: [Vec3; 3], uv: [Vec2; 3], m: Mat) {
        let n = ((p[1] - p[0]).cross(p[2] - p[0])).normalize_or_zero();
        let i = [0, 1, 2].map(|k| self.vert(p[k], n, uv[k], m));
        self.t.push(i);
    }

    /// Quad with uv in metres: along its first edge and up.
    fn wall(&mut self, p: [Vec3; 4], m: Mat) {
        let u = (p[1] - p[0]).length();
        let s = p[0].x + p[0].z;
        self.quad(p, [vec2(s, p[0].y), vec2(s + u, p[1].y), vec2(s + u, p[2].y), vec2(s, p[3].y)], m);
    }

    fn flat(&mut self, p: [Vec3; 4], m: Mat, uv: Vec2) {
        self.quad(p, [uv; 4], m);
    }

    /// Box standing on `c`: `u` and `w` are its horizontal half axes.
    fn block(&mut self, c: Vec3, u: Vec3, w: Vec3, h: f32, m: Mat, uv: Option<Vec2>) {
        self.taper(c, u, w, u, w, h, m, uv);
    }

    /// Box whose top has other half axes than its foot.
    #[allow(clippy::too_many_arguments)]
    fn taper(&mut self, c: Vec3, u: Vec3, w: Vec3, u1: Vec3, w1: Vec3, h: f32, m: Mat, uv: Option<Vec2>) {
        #[cfg(test)]
        if u == u1 && w == w1 {
            self.boxed(c - u - w, [u * 2.0, w * 2.0, Vec3::Y * h]);
        }
        let t = c + Vec3::Y * h;
        let a = [c - u - w, c + u - w, c + u + w, c - u + w];
        let b = [t - u1 - w1, t + u1 - w1, t + u1 + w1, t - u1 + w1];
        // keep the faces outside whatever way the axes turn
        let flip = u.cross(w).y < 0.0;
        let mut face = |p: [Vec3; 4]| {
            let p = if flip { p } else { [p[1], p[0], p[3], p[2]] };
            match uv {
                Some(k) => self.flat(p, m, k),
                None => self.wall(p, m),
            }
        };
        for k in 0..4 {
            let n = (k + 1) % 4;
            face([a[n], a[k], b[k], b[n]]);
        }
        face([b[0], b[3], b[2], b[1]]);
        face([a[0], a[1], a[2], a[3]]);
    }

    /// Upright column with a changing radius.
    fn round(&mut self, c: Vec3, rings: &[(f32, f32)], seg: usize, m: Mat, uv: Vec2) {
        let mut last: Vec<u32> = Vec::new();
        for (k, &(h, r)) in rings.iter().enumerate() {
            let slope = {
                let (a, b) = (rings[k.saturating_sub(1)], rings[(k + 1).min(rings.len() - 1)]);
                (a.1 - b.1) / (b.0 - a.0).max(1e-3)
            };
            let ring: Vec<u32> = (0..=seg)
                .map(|s| {
                    let (sn, cs) = (s as f32 / seg as f32 * std::f32::consts::TAU).sin_cos();
                    let n = Vec3::new(cs, slope.clamp(-3.0, 3.0), sn).normalize();
                    self.vert(c + Vec3::new(cs * r, h, sn * r), n, uv, m)
                })
                .collect();
            if k > 0 {
                for s in 0..seg {
                    self.t.push([last[s], ring[s], ring[s + 1]]);
                    self.t.push([last[s], ring[s + 1], last[s + 1]]);
                }
            }
            last = ring;
        }
        let top = rings[rings.len() - 1];
        let mid = self.vert(c + Vec3::Y * top.0, Vec3::Y, uv, m);
        let rim: Vec<u32> = (0..=seg)
            .map(|s| {
                let (sn, cs) = (s as f32 / seg as f32 * std::f32::consts::TAU).sin_cos();
                self.vert(c + Vec3::new(cs * top.1, top.0, sn * top.1), Vec3::Y, uv, m)
            })
            .collect();
        for s in 0..seg {
            self.t.push([mid, rim[s + 1], rim[s]]);
        }
        // closed below, or whoever flies under it would seem to be inside
        let low = rings[0];
        let base = self.vert(c + Vec3::Y * low.0, -Vec3::Y, uv, m);
        let rim: Vec<u32> = (0..=seg)
            .map(|s| {
                let (sn, cs) = (s as f32 / seg as f32 * std::f32::consts::TAU).sin_cos();
                self.vert(c + Vec3::new(cs * low.1, low.0, sn * low.1), -Vec3::Y, uv, m)
            })
            .collect();
        for s in 0..seg {
            self.t.push([base, rim[s], rim[s + 1]]);
        }
    }

    /// A strip of `width` along a line, laid over the ground.
    fn ribbon(&mut self, line: &[Vec2], width: f32, step: f32, y: impl Fn(f32, f32) -> f32, m: Mat, uv: impl Fn(f32, f32) -> Vec2) {
        let pts = resample(line, step);
        let mut last: Option<[u32; 3]> = None;
        let mut s = 0.0;
        for k in 0..pts.len() {
            let (a, b) = (pts[k.saturating_sub(1)], pts[(k + 1).min(pts.len() - 1)]);
            let d = (b - a).normalize_or(Vec2::X);
            let side = vec2(-d.y, d.x) * width * 0.5;
            if k > 0 {
                s += pts[k].distance(pts[k - 1]);
            }
            let row = [-1.0f32, 0.0, 1.0].map(|e| {
                let q = pts[k] + side * e;
                let up = Vec3::new(y(q.x - 1.0, q.y) - y(q.x + 1.0, q.y), 2.0, y(q.x, q.y - 1.0) - y(q.x, q.y + 1.0)).normalize();
                let i = self.vert(Vec3::new(q.x, y(q.x, q.y), q.y), up, uv(s, e), m);
                // for the light: how wide it is, and how far in from its edge
                self.v[i as usize].color[2] = (width * 0.5 / 8.0 * 255.0).clamp(1.0, 250.0) as u8;
                self.v[i as usize].color[3] = if e == 0.0 { 255 } else { 0 };
                i
            });
            if let Some(l) = last {
                for e in 0..2 {
                    self.ghost.push([l[e], row[e + 1], row[e]]);
                    self.ghost.push([l[e], l[e + 1], row[e + 1]]);
                }
            }
            last = Some(row);
        }
    }
}

/// Is it part of a road laid by `Build::ribbon`? Its edges are ragged with the
/// light, so roads are drawn on their own. (Rails are narrower.)
fn is_road(v: &Vertex) -> bool {
    v.normal.w.round() as i32 == Mat::Paint as i32 && (8..=250).contains(&v.color[2])
}

/// Points every `step` metres along a line, its corners rounded a little.
fn resample(line: &[Vec2], step: f32) -> Vec<Vec2> {
    let mut out = Vec::new();
    let mut left = 0.0;
    for w in line.windows(2) {
        let len = w[0].distance(w[1]);
        while left < len {
            out.push(w[0].lerp(w[1], left / len));
            left += step;
        }
        left -= len;
    }
    out.extend(line.last());
    out
}

fn pairs(v: &serde_json::Value) -> Vec<Vec2> {
    let f: Vec<f32> = floats(v);
    f.chunks_exact(2).map(|c| vec2(c[0], c[1])).collect()
}

fn floats(v: &serde_json::Value) -> Vec<f32> {
    v.as_array().map(|a| a.iter().filter_map(|v| v.as_f64()).map(|v| v as f32).collect()).unwrap_or_default()
}

/// Distance from a point to a line, and how far along it that is.
fn along(line: &[Vec2], p: Vec2) -> (f32, f32) {
    let (mut best, mut at, mut s) = (f32::MAX, 0.0, 0.0);
    for w in line.windows(2) {
        let d = w[1] - w[0];
        let l2 = d.length_squared().max(1e-6);
        let t = ((p - w[0]).dot(d) / l2).clamp(0.0, 1.0);
        let e = p.distance_squared(w[0] + d * t);
        if e < best {
            (best, at) = (e, s + t * l2.sqrt());
        }
        s += l2.sqrt();
    }
    (best.sqrt(), at)
}

/// A line with its length measured, to walk along.
#[derive(Clone)]
struct Track {
    p: Vec<Vec2>,
    s: Vec<f32>,
}

impl Track {
    fn new(p: Vec<Vec2>) -> Track {
        let mut s = vec![0.0];
        for w in p.windows(2) {
            s.push(s[s.len() - 1] + w[0].distance(w[1]));
        }
        Track { p, s }
    }
    fn len(&self) -> f32 {
        self.s[self.s.len() - 1]
    }
    fn raw(&self, s: f32) -> Vec2 {
        let k = self.s.partition_point(|v| *v < s).clamp(1, self.p.len() - 1);
        let t = (s - self.s[k - 1]) / (self.s[k] - self.s[k - 1]).max(1e-3);
        // goes on straight beyond both ends
        self.p[k - 1] + (self.p[k] - self.p[k - 1]) * t
    }
    /// Place and direction `s` metres along, corners eased.
    fn at(&self, s: f32) -> (Vec2, Vec2) {
        let (a, b) = (self.raw(s - 3.0), self.raw(s + 3.0));
        (self.raw(s).lerp((a + b) * 0.5, 0.5), (b - a).normalize_or(Vec2::X))
    }
}

/// Two shares painted on a 2 m grid: grass and gravel.
struct Paint {
    half: f32,
    n: usize,
    c: Vec<[u8; 2]>,
}

impl Paint {
    fn new(half: f32, f: impl Fn(f32, f32) -> [f32; 2] + Sync) -> Paint {
        let n = half as usize + 1;
        let rows: Vec<usize> = (0..n).collect();
        let c = spread(&rows, |&j| (0..n).map(|i| f(i as f32 * 2.0 - half, j as f32 * 2.0 - half).map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8)).collect::<Vec<_>>()).concat();
        Paint { half, n, c }
    }
    fn at(&self, x: f32, z: f32) -> [f32; 2] {
        let u = ((x + self.half) * 0.5).clamp(0.0, self.n as f32 - 1.001);
        let v = ((z + self.half) * 0.5).clamp(0.0, self.n as f32 - 1.001);
        let (i, j) = (u as usize, v as usize);
        let (fu, fv) = (u - i as f32, v - j as f32);
        let g = |i: usize, j: usize, k: usize| self.c[j * self.n + i][k] as f32;
        [0, 1].map(|k| mix(mix(g(i, j, k), g(i + 1, j, k), fu), mix(g(i, j + 1, k), g(i + 1, j + 1, k), fu), fv) / 255.0)
    }
    /// Change everything within `r` metres of a line; `f` gets the distance.
    fn line(&mut self, line: &[Vec2], r: f32, f: impl Fn(f32, &mut [u8; 2])) {
        for w in line.windows(2) {
            let g = |v: f32| ((v + self.half) * 0.5).clamp(0.0, self.n as f32 - 1.0);
            let (lo, hi) = (w[0].min(w[1]) - r, w[0].max(w[1]) + r);
            for j in g(lo.y).ceil() as usize..=g(hi.y) as usize {
                for i in g(lo.x).ceil() as usize..=g(hi.x) as usize {
                    let d = along(w, vec2(i as f32, j as f32) * 2.0 - self.half).0;
                    if d <= r {
                        f(d, &mut self.c[j * self.n + i]);
                    }
                }
            }
        }
    }
    /// Roads: bare in the middle, trodden beside.
    fn road(&mut self, line: &[Vec2], width: f32) {
        // never thinner than the grid it is painted on
        let half = (width * 0.5).max(1.5);
        self.line(line, half + 1.6, |d, c| {
            let k = smooth(half + 1.6, half * 0.6, d);
            c[0] = (c[0] as f32 * (1.0 - k)) as u8;
        });
    }
}

/// Height of the rock above a point after the face was pushed `out` metres
/// forward. Only steep ground moves.
fn displaced(r: &Relief, p: Vec3, out: f32) -> f32 {
    const E: f32 = 4.0;
    let gx = r.at(p.x + E, p.z) - r.at(p.x - E, p.z);
    let gz = r.at(p.x, p.z + E) - r.at(p.x, p.z - E);
    let g = gx.hypot(gz);
    if g < 1e-3 {
        return r.at(p.x, p.z) - p.y;
    }
    let k = out * smooth(0.7, 1.7, g / (2.0 * E)) / g;
    r.at(p.x + gx * k, p.z + gz * k) - p.y
}

/// A house on a rectangular footprint: walls, gables and a pitched roof.
fn house(b: &mut Build, f: &[f32], ground: impl Fn(f32, f32) -> f32, wall: [f32; 3], roof: [f32; 3], pitch: f32) {
    let (c, mut u, mut w) = (vec2(f[0], f[1]), Vec2::from_angle(f[4]) * f[2], vec2(-f[4].sin(), f[4].cos()) * f[3]);
    if f[3] > f[2] {
        (u, w) = (w, -u);
    }
    let g = [u + w, u - w, -u + w, -u - w, Vec2::ZERO].map(|d| ground(c.x + d.x, c.y + d.y));
    let (lo, y) = (g.iter().copied().fold(f32::MAX, f32::min), g.iter().sum::<f32>() / 5.0);
    let (short, h) = (w.length(), f[5]);
    let rise = (short * pitch).min(h * 0.55);
    let eave = y + (h - rise).max(2.3);
    let at = |d: Vec2, y: f32| Vec3::new(c.x + d.x, y, c.y + d.y);
    let k = pack(wall);
    let corners = [-u - w, -u + w, u + w, u - w];
    for i in 0..4 {
        let (p, q) = (corners[i], corners[(i + 1) % 4]);
        let uv = |v: f32| vec2(k, v - y);
        b.quad([at(p, lo - 0.6), at(q, lo - 0.6), at(q, eave), at(p, eave)], [uv(lo - 0.6), uv(lo - 0.6), uv(eave), uv(eave)], Mat::House);
    }
    let top = eave + rise;
    let gable = vec2(k, -1.0);
    b.tri([at(-u - w, eave), at(-u + w, eave), at(-u, top)], [gable; 3], Mat::House);
    b.tri([at(u + w, eave), at(u - w, eave), at(u, top)], [gable; 3], Mat::House);
    // the roof hangs over a little
    let (u, w1) = (u * (1.0 + 0.35 / u.length()), w * (1.0 + 0.45 / short));
    let low = eave - rise * 0.45 / short;
    let r = vec2(pack(roof), 0.0);
    for s in [1.0, -1.0] {
        b.quad([at(u * s + w1 * s, low), at(-u * s + w1 * s, low), at(-u * s, top), at(u * s, top)], [r; 4], Mat::Roof);
        b.quad([at(u * s, top), at(-u * s, top), at(-u * s + w1 * s, low), at(u * s + w1 * s, low)].map(|p| p + Vec3::Y * 0.12), [r; 4], Mat::Roof);
    }
}

fn read_json(name: &str) -> serde_json::Value {
    let path = format!("data/places/{name}.json");
    std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| {
        eprintln!("places: {path} is missing or damaged");
        serde_json::Value::Null
    })
}

fn list(v: &serde_json::Value) -> &[serde_json::Value] {
    v.as_array().map_or(&[], |a| a)
}

/// Room around the race course, for whatever is planted.
fn off_course(course: &[(f32, f32, f32, u8)], pad: (Vec2, Vec2), p: Vec3, r: f32, h: f32) -> bool {
    clear_by(9.0, course, pad, p, r, h)
}

/// The same with `room` metres beside the line.
fn clear_by(room: f32, course: &[(f32, f32, f32, u8)], pad: (Vec2, Vec2), p: Vec3, r: f32, h: f32) -> bool {
    let line = |a: Vec3, b: Vec3, gap: f32| {
        // compared at the height of the line, if that is within the tree
        let q = closest_on_segment(Vec3::new(p.x, 0.0, p.z), Vec3::new(a.x, 0.0, a.z), Vec3::new(b.x, 0.0, b.z));
        let d = vec2(q.x - a.x, q.z - a.z).length() / vec2(b.x - a.x, b.z - a.z).length().max(0.1);
        vec2(q.x - p.x, q.z - p.z).length() < r + gap && p.y + h > a.y + (b.y - a.y) * d - 5.0
    };
    let g = |k: usize| Vec3::new(course[k].0, course[k].1, course[k].2);
    let start = Vec3::new(pad.0.x, -1e3, pad.0.y);
    let run = pad.1.normalize_or(vec2(0.0, -1.0));
    let at = |s: f32| start + Vec3::new(run.x, 0.0, run.y) * s;
    !(line(at(-12.0), at(75.0), 13.0) || line(at(0.0), g(0), 8.0) || (1..course.len()).any(|k| line(g(k - 1), g(k), room)))
}

// ---- a place ----

/// One drawable piece with the box around it.
struct Part {
    mesh: Mesh,
    lo: Vec3,
    hi: Vec3,
    /// drawn from `near` to `far` metres
    near: f32,
    far: f32,
    /// has holes: drawn after the rest
    holes: bool,
}

/// How a place shapes and paints its rock. The heights it was made from
/// already hold everything that is open to the sky.
trait Shape: Sync + Send {
    /// > 0 inside rock, in metres near the surface
    fn solid(&self, r: &Relief, p: Vec3) -> f32;
    /// Rock here even if it isn't steep?
    fn wants_rock(&self, _lo: Vec2, _hi: Vec2) -> bool {
        false
    }
    /// Is rock wanted here for steepness alone? Far from the action the
    /// ground grid does.
    fn detailed(&self, _lo: Vec2, _hi: Vec2) -> bool {
        true
    }
    /// lowest open point of a square of rock, where that is below its ground
    fn deepest(&self, _lo: Vec2, _hi: Vec2) -> f32 {
        f32::MAX
    }
    /// highest rock, where something stands above the ground
    fn highest(&self, _lo: Vec2, _hi: Vec2) -> f32 {
        f32::MIN
    }
    /// grass and gravel painted on the ground, 0..1
    fn paint(&self, r: &Relief, x: f32, z: f32) -> [f32; 2];
    /// Grass may grow here (roads, beaches and houses say no).
    fn green(&self, x: f32, z: f32) -> f32;
    /// what grass grows at a spot, if this place knows
    fn turf(&self, _x: f32, _z: f32) -> Option<Turf> {
        None
    }
    /// the tree here has leaves or blossom of a colour of its own
    /// a tree with a crown like a fan: height, reach of the crown, how full it is
    fn fan(&self, _x: f32, _z: f32) -> Option<(f32, f32, f32)> {
        None
    }

    fn bloom(&self, _x: f32, _z: f32) -> Option<[f32; 3]> {
        None
    }
    /// how loose the ground is, if this place knows
    fn dust(&self, _x: f32, _z: f32) -> Option<f32> {
        None
    }
    /// share of the sun that comes through something too fine for the heights
    fn veil(&self, _p: Vec3, _sun: Vec3) -> f32 {
        1.0
    }
}

/// Grass as somebody keeps it, or doesn't.
#[derive(Clone, Copy, Default)]
pub struct Turf {
    /// share of the tufts that stand, 0..1
    pub cover: f32,
    /// length of the blades in metres
    pub blade: f32,
    /// how much their length differs, 0..1
    pub uneven: f32,
    /// colour of the ground there, before lighting
    pub color: [f32; 3],
}

/// What the files and the code of a place come down to.
pub struct Plan {
    relief: Relief,
    far: Relief,
    /// half the width of the square map, a multiple of 16 m
    half: f32,
    shape: Box<dyn Shape>,
    /// edge of the small cubes rock is meshed from
    voxel: f32,
    /// rock where the ground is steeper than this
    steep: f32,
    build: Build,
    /// passages below ground that stays: centre line at the floor, half width
    caves: Vec<(Vec<Vec3>, f32)>,
    trees: Vec<(Vec3, f32, Species)>,
    /// trees only to look at
    woods: Vec<(Vec3, f32, f32, Species)>,
    /// around these shadows are traced, not estimated from the heights
    sights: Vec<(Vec3, f32)>,
    water: Vec<Landmark>,
    stream: Vec<(Vec2, f32)>,
    stream_w: f32,
    /// where drones start, and which way they look
    pad: (Vec2, Vec2),
    /// picture of the ground around the middle (512 m wide, 1024 dots), or
    /// nothing: asphalt, concrete, dirt, lawn
    map: Vec<u8>,
    /// heights with the houses on them, where these are to shade the streets
    roofs: Option<Relief>,
}

pub struct Place {
    id: u32,
    kind: usize,
    plan: Plan,
    /// ground heights every `CELL` metres, as in `Terrain`
    ground: Vec<f32>,
    n: usize,
    rock: Vec<bool>,
    side: usize,
    tris: Tris,
    /// highest point of what can be hit
    top: f32,
    parts: Vec<Part>,
}

thread_local! {
    static ACTIVE: std::cell::RefCell<Option<Arc<Place>>> = const { std::cell::RefCell::new(None) };
}

/// The place built last, for the next race on it.
static LAST: std::sync::Mutex<Option<Arc<Place>>> = std::sync::Mutex::new(None);

fn with<R>(f: impl FnOnce(&Place) -> R) -> Option<R> {
    ACTIVE.with(|a| a.borrow().as_ref().map(|p| f(p)))
}

pub fn active() -> bool {
    ACTIVE.with(|a| a.borrow().is_some())
}

pub fn leave() {
    crate::look::leave();
    ACTIVE.with(|a| *a.borrow_mut() = None);
}

/// The map before makes room while the next one is on its way.
#[cfg(not(target_arch = "wasm32"))]
pub fn forget() {
    leave();
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn kind_of(world: &str) -> usize {
    WORLDS.iter().position(|w| *w == world).unwrap_or(if world == CUSTOM { WORLDS.len() } else { 0 })
}

/// What a place is made of; one that is drawn by `look` leaves its scene there.
pub fn plan(world: &str) -> Plan {
    match kind_of(world) {
        0 => landwasser::plan(),
        1 => etretat::plan(),
        2 => petra::plan(),
        3 => rudersdorf::plan(),
        4 => campus::plan(),
        5 => paris::plan(),
        6 => oder::plan(),
        7 => quarry::plan(),
        8 => santa_monica::plan(),
        9 => palos_verdes::plan(),
        10 => alpine::plan(),
        11 => arena::plan(),
        12 => cove::plan(),
        13 => wadi::plan(),
        14 => frost::plan(),
        15 => forge::plan(),
        16 => kiln::plan(),
        17 => ridge::plan(),
        18 => lode::plan(),
        19 => karst::plan(),
        20 => ranch::plan(),
        21 => dock::plan(),
        22 => fjord::plan(),
        _ => custom::plan(),
    }
}

/// Another custom map is to be built.
fn forget_custom() {
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.as_ref().is_some_and(|p| p.kind == WORLDS.len()) {
        *last = None;
        crate::look::leave();
    }
}

/// What a map of the modern look is built with.
pub fn style(world: &str) -> &'static crate::look::Style {
    modern(world).map_or(&crate::look::YARD, |m| m.1)
}

/// Its ground and what one can hit.
#[cfg(not(target_arch = "wasm32"))]
pub fn build(world: &str, plan: Plan) -> Arc<Place> {
    Arc::new(Place::build(kind_of(world), plan))
}

/// Whether `look::early` can and has to make it.
#[cfg(not(target_arch = "wasm32"))]
pub fn to_make(world: &str) -> bool {
    modern(world).is_some() && (!crate::look::here() || LAST.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_none_or(|p| name_of(p.kind) != world))
}

impl Place {
    fn load(world: &str) -> Place {
        Place::build(kind_of(world), plan(world))
    }

    fn build(kind: usize, plan: Plan) -> Place {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
        let half = plan.half;
        let n = (2.0 * half / CELL).round() as usize;
        let side = n / TILE_CELLS;
        let rows: Vec<usize> = (0..=n).collect();
        let ground: Vec<f32> = spread(&rows, |&j| (0..=n).map(|i| plan.relief.at(i as f32 * CELL - half, j as f32 * CELL - half)).collect::<Vec<f32>>()).concat();
        // squares with a cliff in them, or with a hole through the hill
        let squares: Vec<usize> = (0..side * side).collect();
        let rock = spread(&squares, |&s| {
            let lo = vec2((s % side) as f32, (s / side) as f32) * TILE - half;
            if plan.shape.wants_rock(lo, lo + TILE) {
                return true;
            }
            if !plan.shape.detailed(lo, lo + TILE) {
                return false;
            }
            let e = 2.0;
            // cliffs just outside count too: they bulge over the edge
            let m = (TILE / e) as i32;
            let mut cliffs = 0;
            for j in -3..m + 3 {
                for i in -3..m + 3 {
                    let (x, z) = (lo.x + i as f32 * e, lo.y + j as f32 * e);
                    let h = plan.relief.at(x, z);
                    let g = (plan.relief.at(x + e, z) - h).abs().max((plan.relief.at(x, z + e) - h).abs()) / e;
                    cliffs += (g > plan.steep) as usize;
                }
            }
            cliffs > 4
        });
        let mut p = Place { id: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed), kind, plan, ground, n, rock, side, tris: Tris::default(), top: 0.0, parts: Vec::new() };
        if modern(name_of(kind)).is_some() {
            // (look.rs draws it; here it is only to be hit)
            let b = std::mem::take(&mut p.plan.build);
            p.tris.v = b.v.iter().map(|v| v.position).collect();
            p.tris.t = b.t;
        } else {
            p.mesh_rock();
            p.mesh_ground();
            p.mesh_near();
            p.mesh_build();
            p.mesh_far();
        }
        p.tris.sort(half);
        p.top = p.tris.v.iter().fold(f32::MIN, |a, v| a.max(v.y));
        for (k, top) in p.tris.tops.iter_mut().enumerate() {
            let at = k / n * (n + 1) + k % n;
            let g = [at, at + 1, at + n + 1, at + n + 2].map(|i| p.ground[i]);
            *top = g.into_iter().fold(*top, f32::max);
            let at = |k: usize| k as f32 * CELL - half;
            if let Some(near) = p.plan.relief.close(at(k % n) + 0.1, at(k / n) + 0.1) {
                let o = near.n / 2;
                let (i, j) = ((at(k % n) + o as f32) as usize, (at(k / n) + o as f32) as usize);
                *top = (0..25).fold(*top, |t, c| t.max(near.get(i + c % 5, j + c / 5)));
            }
        }
        p
    }

    fn corner(&self, s: usize) -> Vec2 {
        vec2((s % self.side) as f32, (s / self.side) as f32) * TILE - self.plan.half
    }

    fn is_rock(&self, x: f32, z: f32) -> bool {
        self.tris.square(x, z).is_some_and(|s| self.rock[s])
    }

    /// Light from the sky that reaches the ground here, 0..1.
    fn sky(&self, p: Vec3, n: Vec3) -> f32 {
        let tall = self.plan.roofs.as_ref().unwrap_or(&self.plan.relief);
        // (walls look at the street before them, not at their own house)
        let p = if self.plan.roofs.is_some() { p + Vec3::new(n.x, 0.0, n.z) * 2.4 } else { p };
        let mut open = 0.0;
        for k in 0..8 {
            let (s, c) = (k as f32 * std::f32::consts::FRAC_PI_4 + 0.2).sin_cos();
            let mut up = (-(n.x * c + n.z * s) / n.y.abs().max(0.15)).max(0.0).min(6.0);
            for d in [4.0f32, 11.0, 28.0, 70.0] {
                up = up.max((tall.at(p.x + c * d, p.z + s * d) - p.y - 0.4) / d);
            }
            open += 1.0 - up / (1.0 + up * up).sqrt();
        }
        // under a roof of rock
        let cover = self.plan.relief.at(p.x + n.x * 1.5, p.z + n.z * 1.5) - p.y;
        (0.16 + 0.84 * open / 8.0) * (1.0 - 0.45 * smooth(1.5, 9.0, cover) * smooth(0.6, -0.2, n.y - 0.6 * smooth(10.0, 40.0, cover)))
    }

    fn vertex(&self, p: Vec3, n: Vec3) -> Vertex {
        let mut v = Vertex::new2(p, Vec2::ZERO, WHITE);
        let [grass, gravel] = self.plan.shape.paint(&self.plan.relief, p.x, p.z);
        // what is painted on lies on top of the rock, not in it
        let top = smooth(4.0, 1.5, self.plan.relief.at(p.x, p.z) - p.y);
        let b = |f: f32| (f.clamp(0.0, 1.0) * 255.0) as u8;
        v.color = [b(self.sky(p, n)), 255, b(grass * top), b(gravel * top)];
        v.normal = Vec4::new(n.x, n.y, n.z, Mat::Ground as u8 as f32);
        v
    }

    fn mesh_rock(&mut self) {
        let squares: Vec<usize> = (0..self.rock.len()).filter(|&s| self.rock[s]).collect();
        let v = self.plan.voxel;
        let made = spread(&squares, |&s| (self.rock_square(s, v), self.rock_square(s, v * 2.0)));
        for ((vs, ts), (vf, tf)) in made {
            let base = self.tris.v.len() as u32;
            self.tris.v.extend(vs.iter().map(|v| v.position));
            self.tris.t.extend(ts.iter().map(|t| t.map(|i| i + base)));
            self.parts.extend(part(vs, &ts, 0.0, 420.0));
            self.parts.extend(part(vf, &tf, 420.0, f32::MAX));
        }
        self.tris.built = self.tris.t.len() as u32;
    }

    /// Is there a square without rock at this place in the grid of squares?
    fn plain(&self, i: i32, j: i32) -> bool {
        let n = self.side as i32;
        i >= 0 && j >= 0 && i < n && j < n && !self.rock[(j * n + i) as usize]
    }

    /// The solid of the place, eased onto the ground grid where that takes
    /// over, so the two meet. It only depends on the point, or neighbouring
    /// squares would not fit together.
    fn rock_at(&self, p: Vec3) -> f32 {
        let f = self.plan.shape.solid(&self.plan.relief, p);
        let (u, v) = (p.x + self.plan.half, p.z + self.plan.half);
        let (i, j) = ((u / TILE).floor(), (v / TILE).floor());
        let (x, z) = (u - i * TILE, v - j * TILE);
        let mut d = f32::MAX;
        for a in -1..=1 {
            for b in -1..=1 {
                if self.plain(i as i32 + a, j as i32 + b) {
                    let gap = |k: i32, v: f32| [v, 0.0, TILE - v][(k + 1) as usize];
                    d = d.min(gap(a, x).hypot(gap(b, z)));
                }
            }
        }
        if d > 11.0 {
            return f;
        }
        let g = self.grid(p.x, p.z) - p.y;
        // a passage goes on through the edge
        if g > 5.0 && f < 3.0 { f } else { mix(f, g, smooth(11.0, 4.5, d)) }
    }

    /// Surface nets: one vertex in every small cube the surface passes
    /// through. A rim of cubes around the square belongs to its neighbours
    /// and only makes the two sides agree.
    fn rock_square(&self, s: usize, v: f32) -> (Vec<Vertex>, Vec<[u32; 3]>) {
        let o = self.corner(s);
        let n = (TILE / v).round() as usize;
        let e = 2.0;
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for j in 0..=(TILE / e) as i32 + 4 {
            for i in 0..=(TILE / e) as i32 + 4 {
                let h = self.plan.relief.at(o.x + (i - 2) as f32 * e, o.y + (j - 2) as f32 * e);
                lo = lo.min(h);
                hi = hi.max(h);
            }
        }
        lo = lo.min(self.plan.shape.deepest(o, o + TILE));
        hi = hi.max(self.plan.shape.highest(o, o + TILE));
        // in steps of the coarse look below, the same in every square
        let y0 = ((lo - 2.5) / v / 4.0).floor() * 4.0;
        let ny = ((((hi + 2.0) / v).ceil() - y0) as usize).min(400);
        let (si, sj) = ((s % self.side) as i32, (s / self.side) as i32);
        let near_plain = (0..9).any(|k| self.plain(si + k % 3 - 1, sj + k / 3 - 1));
        // samples from -1 to n + 1
        let m = n + 3;
        let pos = |i: usize, j: usize, k: usize| Vec3::new(o.x + (i as f32 - 1.0) * v, (y0 + j as f32) * v, o.y + (k as f32 - 1.0) * v);
        let mut f = vec![0.0f32; m * m * (ny + 1)];
        let value = |p: Vec3| if near_plain { self.rock_at(p) } else { self.plan.shape.solid(&self.plan.relief, p) };
        // first every fourth sample: where eight corners are all deep inside
        // or all far outside nothing is looked at closer
        let (c, cy) = (n / 4 + 3, ny / 4 + 2);
        let at4 = |i: usize, j: usize, k: usize| pos(i * 4 + 1, j * 4, k * 4 + 1) - vec3(4.0 * v, 0.0, 4.0 * v);
        let coarse: Vec<f32> = (0..c * c * cy).map(|q| value(at4(q / cy % c, q % cy, q / cy / c))).collect();
        let sure = 3.2 * v;
        let mut same = vec![0.0f32; (c - 1) * (c - 1) * (cy - 1)];
        for (q, s) in same.iter_mut().enumerate() {
            let (i, j, k) = (q / (cy - 1) % (c - 1), q % (cy - 1), q / (cy - 1) / (c - 1));
            let w: [f32; 8] = std::array::from_fn(|b| coarse[((k + (b >> 2)) * c + i + (b & 1)) * cy + j + (b >> 1 & 1)]);
            if w.iter().all(|w| *w > sure) {
                *s = 1.0;
            } else if w.iter().all(|w| *w < -sure) {
                *s = -1.0;
            }
        }
        for k in 0..m {
            for i in 0..m {
                for j in 0..=ny {
                    let q = (((k + 3) / 4) * (c - 1) + (i + 3) / 4) * (cy - 1) + (j / 4).min(cy - 2);
                    if same[q] != 0.0 {
                        f[(k * m + i) * (ny + 1) + j] = same[q] * 9.0;
                        continue;
                    }
                    f[(k * m + i) * (ny + 1) + j] = value(pos(i, j, k));
                }
            }
        }
        let at = |i: usize, j: usize, k: usize| f[(k * m + i) * (ny + 1) + j];
        let cells = m - 1;
        let mut id = vec![u32::MAX; cells * cells * ny];
        let cell = |i: usize, j: usize, k: usize| (k * cells + i) * ny + j;
        let mut p: Vec<Vec3> = Vec::new();
        for k in 0..cells {
            for i in 0..cells {
                for j in 0..ny {
                    let c: [f32; 8] = std::array::from_fn(|q| at(i + (q & 1), j + (q >> 1 & 1), k + (q >> 2)));
                    let inside = c.iter().filter(|v| **v > 0.0).count();
                    if inside == 0 || inside == 8 {
                        continue;
                    }
                    let (mut sum, mut cnt) = (Vec3::ZERO, 0.0);
                    for a in 0..8usize {
                        for ax in [1usize, 2, 4] {
                            let b = a | ax;
                            if a & ax == 0 && (c[a] > 0.0) != (c[b] > 0.0) {
                                let t = c[a] / (c[a] - c[b]);
                                let q = |x: usize| Vec3::new((x & 1) as f32, (x >> 1 & 1) as f32, (x >> 2) as f32);
                                sum += q(a).lerp(q(b), t);
                                cnt += 1.0;
                            }
                        }
                    }
                    id[cell(i, j, k)] = p.len() as u32;
                    // rounded, so the square next door gets the very same point
                    p.push(((pos(i, j, k) + sum / cnt * v) * 128.0).round() / 128.0);
                }
            }
        }
        let mut tris: Vec<([u32; 3], bool)> = Vec::new();
        for k in 0..m {
            for i in 0..m {
                for j in 0..=ny {
                    let a = at(i, j, k) > 0.0;
                    let own = (1..=n).contains(&i) && (1..=n).contains(&k);
                    let mut face = |b: bool, c: [(usize, usize, usize); 4]| {
                        if a == b {
                            return;
                        }
                        let q = c.map(|(i, j, k)| id[cell(i, j, k)]);
                        if q.contains(&u32::MAX) {
                            return;
                        }
                        let q = if a { q } else { [q[3], q[2], q[1], q[0]] };
                        tris.push(([q[0], q[1], q[2]], own));
                        tris.push(([q[0], q[2], q[3]], own));
                    };
                    let (ii, jj, kk) = (i > 0 && i < cells, j > 0 && j < ny, k > 0 && k < cells);
                    if i + 1 < m && jj && kk {
                        face(at(i + 1, j, k) > 0.0, [(i, j - 1, k - 1), (i, j, k - 1), (i, j, k), (i, j - 1, k)]);
                    }
                    if j < ny && ii && kk {
                        face(at(i, j + 1, k) > 0.0, [(i - 1, j, k - 1), (i - 1, j, k), (i, j, k), (i, j, k - 1)]);
                    }
                    if k + 1 < m && ii && jj {
                        face(at(i, j, k + 1) > 0.0, [(i - 1, j - 1, k), (i, j - 1, k), (i, j, k), (i - 1, j, k)]);
                    }
                }
            }
        }
        let mut nrm = vec![Vec3::ZERO; p.len()];
        for (t, _) in &tris {
            let [a, b, c] = t.map(|i| p[i as usize]);
            let n = (b - a).cross(c - a);
            t.iter().for_each(|&i| nrm[i as usize] += n);
        }
        let mut new = vec![u32::MAX; p.len()];
        let (mut vs, mut ts) = (Vec::new(), Vec::new());
        for (t, _) in tris.iter().filter(|t| t.1) {
            ts.push(t.map(|i| {
                let i = i as usize;
                if new[i] == u32::MAX {
                    new[i] = vs.len() as u32;
                    vs.push(self.vertex(p[i], nrm[i].normalize_or(Vec3::Y)));
                }
                new[i]
            }));
        }
        (vs, ts)
    }

    fn ground_at(&self, h: &[f32], i: isize, j: isize) -> f32 {
        let n = self.n as isize;
        h[(j.clamp(0, n) * (n + 1) + i.clamp(0, n)) as usize]
    }

    /// A cell in the middle of rock, or under the finer ground; cells next to its edge are drawn too so
    /// no gap opens between the two.
    fn hidden(&self, i: usize, j: usize) -> bool {
        let mid = |k: usize| (k as f32 + 0.5) * CELL - self.plan.half;
        if self.plan.relief.close(mid(i), mid(j)).is_some() {
            return true;
        }
        let r = |i: isize, j: isize| {
            let c = |v: isize| v.clamp(0, self.n as isize - 1) as usize / TILE_CELLS;
            self.rock[c(j) * self.side + c(i)]
        };
        let (i, j) = (i as isize, j as isize);
        r(i, j) && r(i - 1, j) && r(i + 1, j) && r(i, j - 1) && r(i, j + 1)
    }

    fn ground_chunk(&self, h: &[f32], ci: usize, cj: usize, step: usize) -> Option<(Vec<Vertex>, Vec<[u32; 3]>)> {
        let (i0, j0) = (ci * CHUNK_CELLS, cj * CHUNK_CELLS);
        let (ni, nj) = (CHUNK_CELLS.min(self.n - i0), CHUNK_CELLS.min(self.n - j0));
        let half = self.plan.half;
        let mut id = std::collections::HashMap::new();
        let (mut vs, mut ts): (Vec<Vertex>, Vec<[u32; 3]>) = Default::default();
        let mut vert = |i: usize, j: usize, drop: f32| {
            *id.entry((i, j, drop > 0.0)).or_insert_with(|| {
                let (a, b) = (i as isize, j as isize);
                let g = |i, j| self.ground_at(h, i, j);
                let n = Vec3::new(g(a - 1, b) - g(a + 1, b), 2.0 * CELL, g(a, b - 1) - g(a, b + 1)).normalize();
                let p = Vec3::new(i as f32 * CELL - half, g(a, b), j as f32 * CELL - half);
                let mut v = self.vertex(p, n);
                v.position.y -= drop;
                vs.push(v);
                vs.len() as u32 - 1
            })
        };
        for j in (0..nj).step_by(step) {
            for i in (0..ni).step_by(step) {
                let (a, b) = (i0 + i, j0 + j);
                let (a1, b1) = ((a + step).min(i0 + ni), (b + step).min(j0 + nj));
                // coarse cells show when any of their fine ones does
                if (b..b1).all(|b| (a..a1).all(|a| self.hidden(a, b))) {
                    continue;
                }
                let q = [vert(a, b, 0.0), vert(a1, b, 0.0), vert(a, b1, 0.0), vert(a1, b1, 0.0)];
                ts.push([q[0], q[2], q[1]]);
                ts.push([q[1], q[2], q[3]]);
                // a skirt around the chunk hides cracks between levels
                let drop = 1.5 * step as f32;
                for (edge, p, q) in [(j == 0, (a1, b), (a, b)), (j + step >= nj, (a, b1), (a1, b1)), (i == 0, (a, b), (a, b1)), (i + step >= ni, (a1, b1), (a1, b))] {
                    if edge {
                        let k = [vert(p.0, p.1, 0.0), vert(q.0, q.1, 0.0), vert(q.0, q.1, drop), vert(p.0, p.1, drop)];
                        ts.push([k[0], k[1], k[2]]);
                        ts.push([k[0], k[2], k[3]]);
                    }
                }
            }
        }
        (!ts.is_empty()).then_some((vs, ts))
    }

    fn mesh_ground(&mut self) {
        let c = self.n.div_ceil(CHUNK_CELLS);
        let jobs: Vec<(usize, usize, usize)> = (0..c * c).flat_map(|k| [1, 2, 4].map(|s| (k % c, k / c, s))).collect();
        let made = spread(&jobs, |&(i, j, s)| self.ground_chunk(&self.ground, i, j, s));
        for (&(.., s), m) in jobs.iter().zip(made) {
            if let Some((v, t)) = m {
                let (near, far) = match s {
                    1 => (0.0, 330.0),
                    2 => (330.0, 760.0),
                    _ => (760.0, f32::MAX),
                };
                self.parts.extend(part(v, &t, near, far));
            }
        }
    }

    /// The finer ground in the middle of the map, block by block.
    fn mesh_near(&mut self) {
        let Some(near) = self.plan.relief.near.as_deref() else { return };
        let (n, side) = (near.n, near.n / NEAR_CELLS);
        type Tri = [(usize, usize); 3];
        let mut jobs: Vec<(usize, usize, Vec<Tri>)> = Vec::new();
        for (l, &(error, long, ..)) in NEAR_LOD.iter().enumerate() {
            let mut blocks = vec![Vec::new(); side * side];
            near.each(error, long, &mut |t| {
                let c = |k: fn(&(usize, usize)) -> usize| t.iter().map(k).sum::<usize>() / 3 / NEAR_CELLS;
                blocks[c(|p| p.1).min(side - 1) * side + c(|p| p.0).min(side - 1)].push(t);
            });
            jobs.extend(blocks.into_iter().enumerate().map(|(k, t)| (l, k, t)));
        }
        let made = spread(&jobs, |(l, k, list)| {
            let (i0, j0) = (k % side * NEAR_CELLS, k / side * NEAR_CELLS);
            let mut id = std::collections::HashMap::new();
            let (mut vs, mut ts): (Vec<Vertex>, Vec<[u32; 3]>) = Default::default();
            let mut vert = |(i, j): (usize, usize), drop: f32| {
                *id.entry((i, j, drop > 0.0)).or_insert_with(|| {
                    // as wide as the triangles there, so noise doesn't show
                    let e = 1usize << l;
                    let g = |a: usize, b: usize| near.get(a.min(n), b.min(n));
                    let (a, b) = ((i.saturating_sub(e), (i + e).min(n)), (j.saturating_sub(e), (j + e).min(n)));
                    let up = Vec3::new((g(a.0, j) - g(a.1, j)) / (a.1 - a.0) as f32, 1.0, (g(i, b.0) - g(i, b.1)) / (b.1 - b.0) as f32).normalize();
                    let o = n as f32 * 0.5;
                    let mut v = self.vertex(Vec3::new(i as f32 - o, near.get(i, j), j as f32 - o), up);
                    v.position.y -= drop;
                    vs.push(v);
                    vs.len() as u32 - 1
                })
            };
            for t in list {
                ts.push(t.map(|p| vert(p, 0.0)));
                // a skirt hides cracks between levels
                for e in 0..3 {
                    let (p, q) = (t[e], t[(e + 1) % 3]);
                    let rim = |a: usize, b: usize, o: usize| a == b && (a == o || a == o + NEAR_CELLS);
                    if rim(p.0, q.0, i0) || rim(p.1, q.1, j0) {
                        let k = [vert(p, 0.0), vert(q, 0.0), vert(q, 1.0), vert(p, 1.0)];
                        ts.push([k[0], k[1], k[2]]);
                        ts.push([k[0], k[2], k[3]]);
                    }
                }
            }
            (vs, ts)
        });
        for ((l, ..), (v, t)) in jobs.iter().zip(made) {
            self.parts.extend(part(v, &t, NEAR_LOD[*l].2, NEAR_LOD[*l].3));
        }
    }

    /// Buildings: into the collision mesh, and cut into squares for drawing.
    fn mesh_build(&mut self) {
        let mut b = std::mem::take(&mut self.plan.build);
        let rows: Vec<usize> = (0..b.v.len().div_ceil(4096)).collect();
        let shade = spread(&rows, |&r| {
            let end = ((r + 1) * 4096).min(b.v.len());
            b.v[r * 4096..end].iter().map(|v| (self.sky(v.position + v.normal.truncate() * 0.3, v.normal.truncate()).clamp(0.0, 1.0) * 255.0) as u8).collect::<Vec<u8>>()
        })
        .concat();
        for (v, s) in b.v.iter_mut().zip(shade) {
            // (what is built indoors brings its own share of the light)
            v.color[0] = (s as u16 * v.color[0] as u16 / 255) as u8;
        }
        let base = self.tris.v.len() as u32;
        self.tris.v.extend(b.v.iter().map(|v| v.position));
        self.tris.t.extend(b.t.iter().chain(&b.nets).chain(&b.fine).map(|t| t.map(|i| i + base)));
        let mut squares: std::collections::BTreeMap<(i32, i32, usize), Vec<[u32; 3]>> = Default::default();
        for (kind, l) in [&b.t, &b.ghost, &b.nets, &b.decals, &b.fine].into_iter().enumerate() {
            for t in l {
                let p = b.v[t[0] as usize].position / 128.0;
                let kind = if kind == 1 && t.iter().all(|&i| is_road(&b.v[i as usize])) { 0 } else { kind.max(1) };
                squares.entry((p.x.floor() as i32, p.z.floor() as i32, kind)).or_default().push(*t);
            }
        }
        for ((_, _, kind), mut ts) in squares {
            // neighbours together, to leave out what is not seen
            ts.sort_by_cached_key(|t| {
                let p = t.iter().map(|&i| b.v[i as usize].position).sum::<Vec3>() / vec3(48.0, 30.0, 48.0);
                (p.x.floor() as i32, p.z.floor() as i32, p.y.floor() as i32)
            });
            let mut new = std::collections::HashMap::new();
            let mut vs = Vec::new();
            let ts: Vec<[u32; 3]> = ts
                .iter()
                .map(|t| {
                    t.map(|i| {
                        *new.entry(i).or_insert_with(|| {
                            vs.push(b.v[i as usize]);
                            vs.len() as u32 - 1
                        })
                    })
                })
                .collect();
            let far = [f32::MAX, f32::MAX, 420.0, 260.0, 300.0][kind];
            self.parts.extend(part(vs, &ts, 0.0, far).into_iter().map(|p| Part { holes: kind == 2 || kind == 3, ..p }));
        }
    }

    /// The country around the map, to look at.
    fn mesh_far(&mut self) {
        let f = &self.plan.far;
        let (mut vs, mut ts): (Vec<Vertex>, Vec<[u32; 3]>) = Default::default();
        let half = self.plan.half;
        let h = |i: isize, j: isize| f.h[j.clamp(0, f.d as isize - 1) as usize * f.w + i.clamp(0, f.w as isize - 1) as usize];
        for j in 0..f.d {
            for i in 0..f.w {
                let (x, z) = (f.x0 + i as f32 * f.cell, f.z0 + j as f32 * f.cell);
                let (a, b) = (i as isize, j as isize);
                let n = Vec3::new(h(a - 1, b) - h(a + 1, b), 2.0 * f.cell, h(a, b - 1) - h(a, b + 1)).normalize();
                // pulled onto the edge of the map, and below it inside
                let out = x.abs().max(z.abs()) - half;
                let (mut p, sink) = (Vec3::new(x, h(a, b), z), smooth(0.0, -f.cell, out));
                if out <= f.cell * 0.5 && out > -f.cell * 0.5 {
                    let k = half / x.abs().max(z.abs());
                    p = Vec3::new(x * k, 0.0, z * k);
                    p.y = self.plan.relief.at(p.x, p.z) - 1.0;
                } else {
                    p.y -= 30.0 * sink;
                }
                let mut v = self.vertex(p, n);
                v.color[0] = 215;
                if name_of(self.kind) == ODER {
                    // the valley lies below the map's edge, but is no rock
                    v.color[2] = (self.plan.shape.paint(&self.plan.relief, x, z)[0] * 255.0) as u8;
                }
                vs.push(v);
            }
        }
        for j in 0..f.d - 1 {
            for i in 0..f.w - 1 {
                let q = [j * f.w + i, j * f.w + i + 1, (j + 1) * f.w + i, (j + 1) * f.w + i + 1];
                let inner = q.iter().all(|&k| vs[k].position.x.abs().max(vs[k].position.z.abs()) < half + 0.5);
                if !inner {
                    let q = q.map(|k| k as u32);
                    ts.push([q[0], q[2], q[1]]);
                    ts.push([q[1], q[2], q[3]]);
                }
            }
        }
        // an apron under its inner edge: the map's own edge is less even
        for j in 0..f.d {
            for i in 0..f.w {
                for (a, b) in [(i + 1, j), (i, j + 1)] {
                    if a >= f.w || b >= f.d {
                        continue;
                    }
                    let (p, q) = (vs[j * f.w + i], vs[b * f.w + a]);
                    if [p, q].iter().all(|v| (v.position.x.abs().max(v.position.z.abs()) - half).abs() < 0.5) {
                        let k = vs.len() as u32;
                        for (v, drop) in [(p, 0.0), (q, 0.0), (q, 45.0), (p, 45.0)] {
                            let mut v = v;
                            v.position.y -= drop;
                            vs.push(v);
                        }
                        ts.push([k, k + 1, k + 2]);
                        ts.push([k, k + 2, k + 3]);
                    }
                }
            }
        }
        self.parts.extend(part(vs, &ts, 0.0, f32::MAX));
    }

    // ---- questions the game asks ----

    /// Height of the drawn ground grid.
    fn grid(&self, x: f32, z: f32) -> f32 {
        if let Some(n) = self.plan.relief.close(x, z) {
            return n.at(x, z);
        }
        let n = self.n as f32;
        let u = ((x + self.plan.half) / CELL).clamp(0.0, n - 1e-3);
        let v = ((z + self.plan.half) / CELL).clamp(0.0, n - 1e-3);
        let (i, j) = (u as usize, v as usize);
        let (fu, fv) = (u - i as f32, v - j as f32);
        let at = |i: usize, j: usize| self.ground[j * (self.n + 1) + i];
        if fu + fv <= 1.0 {
            at(i, j) + (at(i + 1, j) - at(i, j)) * fu + (at(i, j + 1) - at(i, j)) * fv
        } else {
            at(i + 1, j + 1) + (at(i, j + 1) - at(i + 1, j + 1)) * (1.0 - fu) + (at(i + 1, j) - at(i + 1, j + 1)) * (1.0 - fv)
        }
    }

    fn height(&self, x: f32, z: f32) -> f32 {
        if self.is_rock(x, z) {
            if let Some(y) = self.tris.below(x, z, f32::MAX, false) {
                return y;
            }
        }
        self.grid(x, z)
    }

    /// Is the ground here one of the triangles? At the edge of a square of rock
    /// they end a little early, and the grid goes on.
    fn meshed(&self, x: f32, z: f32) -> bool {
        self.is_rock(x, z) && self.tris.below(x, z, f32::MAX, false).is_some()
    }

    fn in_cave(&self, p: Vec3) -> bool {
        self.plan.caves.iter().any(|(line, r)| {
            line.windows(2).any(|w| {
                let q = closest_on_segment(p, w[0], w[1]);
                vec2(p.x - q.x, p.z - q.z).length() < r + 0.6 && p.y > q.y - 1.0 && p.y < q.y + r * 2.3
            })
        })
    }

    fn floor(&self, p: Vec3) -> f32 {
        let built = self.tris.below(p.x, p.z, p.y + 0.3, true);
        if self.in_cave(p) || self.meshed(p.x, p.z) {
            return built.unwrap_or(-20.0);
        }
        built.unwrap_or(f32::MIN).max(self.grid(p.x, p.z))
    }

    fn is_solid(&self, p: Vec3) -> bool {
        !self.tris.over(p) && (p.y < self.grid(p.x, p.z) && !self.meshed(p.x, p.z) && !self.in_cave(p) || self.tris.inside(p))
    }

    /// Nothing within `r` of a spot is higher than this.
    fn peak(&self, x: f32, z: f32, r: f32) -> f32 {
        let g = |v: f32| ((v + self.plan.half) / CELL).clamp(0.0, self.n as f32 - 1.0) as usize;
        let (x0, x1) = (g(x - r), g(x + r));
        (g(z - r)..=g(z + r)).flat_map(|j| &self.tris.tops[j * self.n + x0..=j * self.n + x1]).fold(f32::MIN, |a, &b| a.max(b))
    }

    /// Nothing to bump into between two corners. Looks at whole boxes of
    /// triangles, so it may say no too often.
    fn is_free(&self, lo: Vec3, hi: Vec3) -> bool {
        let (mid, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
        if lo.y > self.peak(mid.x, mid.z, half.x.max(half.z)) {
            return true;
        }
        // as far as `push_out` looks for the way out
        let any = self.tris.boxes(mid, half.max_element() + 1.2).any(|b| !b.is_empty());
        !any && !self.tris.inside(mid)
    }

    /// Last free point on the way from `a` to `b`, if something is in between.
    fn stop(&self, a: Vec3, b: Vec3) -> Option<Vec3> {
        if let Some(t) = self.tris.hit(a, b) {
            return Some(a.lerp(b, (t - 0.03 / a.distance(b).max(0.03)).max(0.0)));
        }
        // from above plain ground to below the ground of a square of rock:
        // that way leads past the edge of both
        let slip = self.is_rock(b.x, b.z) && !self.is_rock(a.x, a.z) && self.tris.inside(b);
        let y = if slip { self.height(b.x, b.z) + 0.05 } else { f32::MAX };
        (y - b.y < a.distance(b) + 0.5).then(|| b.with_y(y))
    }

    /// How far a shot or a look gets.
    fn ray(&self, from: Vec3, dir: Vec3, max: f32) -> f32 {
        if self.is_solid(from) {
            return 0.0;
        }
        let mut t = self.tris.hit(from, from + dir * max).map_or(max, |k| k * max);
        // the plain ground isn't made of these triangles
        let rock = |t: f32| self.is_rock(from.x + dir.x * t, from.z + dir.z * t);
        let under = |t: f32| {
            let p = from + dir * t;
            p.y < self.grid(p.x, p.z) && !self.meshed(p.x, p.z) && !self.in_cave(p)
        };
        let mut a = 0.0;
        while a < t {
            let mut b = (a + 1.0f32).min(t);
            if under(b) {
                for _ in 0..6 {
                    let m = (a + b) * 0.5;
                    if under(m) { b = m } else { a = m }
                }
                t = a;
                break;
            }
            // just below the ground where the squares of rock begin
            if rock(b) && !rock(a) && self.tris.inside(from + dir * b) {
                t = a;
                break;
            }
            a = b;
        }
        t
    }

    /// Is something within `r` of the short way from `a` to `b`, or the
    /// ground less than `low` below it?
    fn blocks(&self, a: Vec3, b: Vec3, r: f32, low: f32) -> bool {
        let (mid, half) = ((a + b) * 0.5, a.distance(b) * 0.5);
        if a.y.min(b.y) - low.max(r) > self.peak(mid.x, mid.z, half + r) {
            return false;
        }
        let deep = |p: Vec3| self.is_solid(p) || p.y - low < self.floor(p) || self.streams(p - Vec3::Y * low);
        // (the quickest question first)
        if self.tris.hit(a, b).is_some() || deep(b) || deep(mid) {
            return true;
        }
        // one that is too close already may get away from there
        let r = r.min(self.tris.gap(a, r) * 0.95);
        let n = (2.0 * half / (r * 1.4).max(0.4)).ceil().max(1.0) as usize;
        r > 0.0 && (1..=n).any(|k| self.tris.touches(a.lerp(b, k as f32 / n as f32), r))
    }

    fn streams(&self, p: Vec3) -> bool {
        self.plan.stream.windows(2).any(|w| {
            let (a, b) = (w[0], w[1]);
            let d = b.0 - a.0;
            let t = ((vec2(p.x, p.z) - a.0).dot(d) / d.length_squared().max(1e-3)).clamp(0.0, 1.0);
            let q = a.0 + d * t;
            p.y < a.1 + (b.1 - a.1) * t && p.y > a.1 - 3.0 && q.distance(vec2(p.x, p.z)) < self.plan.stream_w * 0.5
        })
    }

    /// Sunlight at a point: 1 free, 0 in the shadow.
    fn lit(&self, p: Vec3, n: Vec3, sun: Vec3) -> f32 {
        if n.dot(sun) <= 0.0 {
            return 0.0;
        }
        let o = p + n * 0.35;
        if self.plan.sights.iter().any(|s| s.0.distance_squared(p) < s.1 * s.1) {
            // up to where nothing is high enough any more
            let far = ((self.top - o.y) / sun.y.max(0.05)).clamp(1.0, 260.0);
            return if self.tris.hit(o, o + sun * far).is_some() || self.shaded(o + sun * far, sun) { 0.0 } else { 1.0 };
        }
        if self.plan.roofs.is_some() {
            let o = p + Vec3::new(n.x, 0.0, n.z) * 2.4 + Vec3::Y * 0.3;
            return if self.shaded(o, sun) { 0.0 } else { self.plan.shape.veil(o, sun) };
        }
        if self.shaded(o, sun) { 0.0 } else { 1.0 }
    }

    /// Something in the heights stands before the sun.
    fn shaded(&self, o: Vec3, sun: Vec3) -> bool {
        let flat = vec2(sun.x, sun.z).length().max(0.05);
        let tall = self.plan.roofs.as_ref().unwrap_or(&self.plan.relief);
        let mut d = 3.0;
        while d < 900.0 {
            let q = o + sun * (d / flat);
            if q.y > o.y + 520.0 || q.x.abs().max(q.z.abs()) > self.plan.half {
                return false;
            }
            if tall.at(q.x, q.z) > q.y + 0.5 {
                return true;
            }
            d *= 1.22;
        }
        false
    }

    /// The meshes with this sun's light in them.
    fn bake(&self, parts: &[Part], sun: Vec3) -> Vec<Mesh> {
        spread(parts, |p| {
            let mut m = Mesh { vertices: p.mesh.vertices.clone(), indices: p.mesh.indices.clone(), texture: None };
            for v in &mut m.vertices {
                v.color[1] = (self.lit(v.position, v.normal.truncate(), sun) * 255.0) as u8;
            }
            m
        })
    }
}

/// Meshes of at most 65,000 vertices.
fn part(v: Vec<Vertex>, t: &[[u32; 3]], near: f32, far: f32) -> Vec<Part> {
    let done = |mesh: Mesh| {
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for v in &mesh.vertices {
            lo = lo.min(v.position);
            hi = hi.max(v.position);
        }
        Part { mesh, lo, hi, near, far, holes: false }
    };
    if t.is_empty() {
        return Vec::new();
    }
    if v.len() < 65_000 {
        return vec![done(Mesh { vertices: v, indices: t.iter().flatten().map(|&i| i as u16).collect(), texture: None })];
    }
    t.chunks(20_000)
        .map(|t| {
            let mut new = std::collections::HashMap::new();
            let mut m = Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None };
            for &i in t.iter().flatten() {
                let k = *new.entry(i).or_insert_with(|| {
                    m.vertices.push(v[i as usize]);
                    m.vertices.len() as u16 - 1
                });
                m.indices.push(k);
            }
            done(m)
        })
        .collect()
}

/// What stops a drone in Block World and in the real places alike.
pub mod solid {
    use super::*;

    pub fn active() -> bool {
        voxel::active() || super::active()
    }
    pub fn height(x: f32, z: f32) -> Option<f32> {
        voxel::height(x, z).or_else(|| with(|p| (p.is_rock(x, z) || p.plan.relief.close(x, z).is_some()).then(|| p.height(x, z))).flatten())
    }
    pub fn floor(at: Vec3) -> Option<f32> {
        voxel::floor(at).or_else(|| with(|p| p.floor(at)))
    }
    /// Nothing within `r` of a spot is higher than this.
    pub fn peak(x: f32, z: f32, r: f32) -> Option<f32> {
        voxel::peak(x, z, r).or_else(|| with(|p| p.peak(x, z, r)))
    }
    /// Nothing solid reaches into the box between two corners.
    pub fn is_free(lo: Vec3, hi: Vec3) -> bool {
        voxel::is_free(lo, hi) && with(|p| p.is_free(lo, hi)).unwrap_or(true)
    }
    pub fn is_solid(at: Vec3) -> bool {
        voxel::is_solid(at) || with(|p| p.is_solid(at)).unwrap_or(false)
    }
    pub fn push_out(at: Vec3, r: f32) -> Option<(Vec3, f32)> {
        voxel::push_out(at, r).or_else(|| with(|p| p.tris.push_out(at, r)).flatten())
    }
    /// Last free point on the way from `a` to `b`, if something is in between.
    pub fn stop_at(a: Vec3, b: Vec3) -> Option<Vec3> {
        voxel::stop_at(a, b).or_else(|| with(|p| p.stop(a, b)).flatten())
    }
}

/// Ground under a free point of a place, the top of the rock for a point in it.
pub fn below(p: Vec3) -> Option<f32> {
    with(|q| if q.is_solid(p) { q.height(p.x, p.z) } else { q.floor(p) })
}

/// Where an aircraft that was at `a` may be instead of `b`. Being pushed out
/// of one wall must not end behind another one.
pub fn held(a: Vec3, b: Vec3) -> Vec3 {
    with(|p| {
        let q = p.stop(a, b).unwrap_or(b);
        // nor under the turf beside a rock
        let deep = p.grid(q.x, q.z) - q.y;
        if (0.0..1.5).contains(&deep) && !p.meshed(q.x, q.z) && !p.in_cave(q) { q + Vec3::Y * (deep + 0.05) } else { q }
    })
    .unwrap_or(b)
}

/// How steep the open ground of a place is, metres up per metre; 0 on rock
/// with a surface of its own and in other worlds.
pub fn grade(x: f32, z: f32) -> f32 {
    with(|p| {
        if p.meshed(x, z) {
            return 0.0;
        }
        let d = |a: f32, b: f32| (p.grid(x + a, z + b) - p.grid(x - a, z - b)) / 0.6;
        d(0.3, 0.0).hypot(d(0.0, 0.3))
    })
    .unwrap_or(0.0)
}

/// Free way of a shot in a real place, up to `max`.
pub fn ray(from: Vec3, dir: Vec3, max: f32) -> Option<f32> {
    with(|p| p.ray(from, dir, max))
}

/// Something in the way of a pilot who wants `r` metres around and `low`
/// below; None in other worlds.
pub fn blocks(a: Vec3, b: Vec3, r: f32, low: f32) -> Option<bool> {
    with(|p| p.blocks(a, b, r, low))
}

/// Which way is up on the ground at (x, z); None on the plain wide grid. A drone on
/// the floor of a canyon stands level however steep the walls are.
pub fn normal(x: f32, z: f32) -> Option<Vec3> {
    with(|p| {
        let near = p.plan.relief.close(x, z).is_some();
        (near || p.is_rock(x, z)).then(|| {
            // a wheel or a leg rests on more than one pebble
            let e = if near { 0.8 } else { 0.5 };
            let n = Vec3::new(p.height(x - e, z) - p.height(x + e, z), 2.0 * e, p.height(x, z - e) - p.height(x, z + e)).normalize();
            if n.y < 0.55 { Vec3::Y } else { n }
        })
    })
    .flatten()
}

/// How much grass may grow at a spot, 0..1; 1 in all other worlds.
pub fn green(x: f32, z: f32) -> f32 {
    with(|p| {
        let e = 1.0;
        let h = |a: f32, b: f32| p.plan.relief.at(x + a, z + b);
        let steep = (h(e, 0.0) - h(-e, 0.0)).hypot(h(0.0, e) - h(0.0, -e)) / (2.0 * e);
        p.plan.shape.green(x, z) * smooth(1.0, 0.7, steep)
    })
    .unwrap_or(1.0)
}

/// The grass at a spot, in places that say what is mown and what isn't.
pub fn turf(x: f32, z: f32) -> Option<Turf> {
    with(|p| p.plan.shape.turf(x, z)).flatten()
}

/// The colour of the tree at a spot, if it has one of its own.
pub fn fan(x: f32, z: f32) -> Option<(f32, f32, f32)> {
    with(|p| p.plan.shape.fan(x, z)).flatten()
}

pub fn bloom(x: f32, z: f32) -> Option<[f32; 3]> {
    with(|p| p.plan.shape.bloom(x, z)).flatten()
}

/// The wide grid for those who know no finer ground, such as the server: its
/// corners are lowered until it is nowhere above the ground of the game.
#[cfg(test)]
pub fn grid_below() -> Option<Vec<f32>> {
    with(|p| {
        let near = p.plan.relief.near.as_deref()?;
        let (w, k, half) = (p.n + 1, CELL as usize * 2, p.plan.half);
        let mut low = p.ground.clone();
        for j in 0..p.n {
            for i in 0..p.n {
                let (x, z) = (i as f32 * CELL - half, j as f32 * CELL - half);
                if !near.covers(x + 0.1, z + 0.1) {
                    continue;
                }
                let at = [j * w + i, j * w + i + 1, (j + 1) * w + i, (j + 1) * w + i + 1];
                let [a, b, c, d] = at.map(|q| p.ground[q]);
                // both are flat between the points of a grid of half a metre
                let mut over = 0.0f32;
                for q in 0..(k + 1) * (k + 1) {
                    let (u, v) = ((q % (k + 1)) as f32 / k as f32, (q / (k + 1)) as f32 / k as f32);
                    let y = if u + v <= 1.0 { a + (b - a) * u + (c - a) * v } else { d + (c - d) * (1.0 - u) + (b - d) * (1.0 - v) };
                    over = over.max(y - near.at(x + u * CELL, z + v * CELL));
                }
                for (q, y) in at.into_iter().zip([a, b, c, d]) {
                    low[q] = low[q].min(y - over);
                }
            }
        }
        Some(low)
    })
    .flatten()
}

/// Does this place say so?
pub fn has_turf() -> bool {
    with(|p| p.plan.shape.turf(0.0, 0.0).is_some()).unwrap_or(false)
}

/// Something built stands within `r` of a tuft, or over its root.
pub fn stands_at(p: Vec3, r: f32) -> bool {
    with(|q| q.tris.touches(p + Vec3::Y * 0.08, r) || q.tris.inside(p + Vec3::Y * 0.15)).unwrap_or(false)
}

/// Sunlight on the ground at a point: 1 free, 0 in the shadow.
pub fn sunlit(p: Vec3, sun: Vec3) -> f32 {
    with(|q| q.lit(p, Vec3::Y, sun)).unwrap_or(1.0)
}

/// How loose the ground is at a spot, where a place knows it: a dirt infield
/// gives dust, asphalt and turf next to none.
pub fn dust(x: f32, z: f32) -> Option<f32> {
    with(|p| p.plan.shape.dust(x, z)).flatten()
}

/// In the stream of a valley.
pub fn in_stream(at: Vec3) -> bool {
    with(|p| p.streams(at)).unwrap_or(false)
}

/// Open sea around the map.
pub fn outer_water() -> Vec<Mesh> {
    with(|p| {
        let Some(l) = p.plan.water.first().filter(|_| matches!(name_of(p.kind), ETRETAT | PALOS_VERDES | COVE | DOCK | FJORD | CUSTOM)) else { return Vec::new() };
        let (half, y) = (p.plan.half, l.0.y + l.1.y * 0.5);
        let far = 4950.0;
        let mut m = Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None };
        for (x0, x1, z0, z1) in [(-far, far, half, far), (-far, far, -far, -half), (half, far, -half, half), (-far, -half, -half, half)] {
            // pieces small enough for the fog to follow
            let (nx, nz) = (((x1 - x0) / 420.0f32).ceil(), ((z1 - z0) / 420.0f32).ceil());
            for k in 0..(nx * nz) as usize {
                let (i, j) = ((k % nx as usize) as f32, (k / nx as usize) as f32);
                let at = |i: f32, j: f32| Vec3::new(mix(x0, x1, i / nx), y, mix(z0, z1, j / nz));
                let b = m.vertices.len() as u16;
                m.vertices.extend([at(i, j), at(i + 1.0, j), at(i + 1.0, j + 1.0), at(i, j + 1.0)].map(|p| Vertex::new2(p, vec2(0.9, 0.0), l.2)));
                m.indices.extend([0, 1, 2, 0, 2, 3].map(|q| b + q));
            }
        }
        vec![m]
    })
    .unwrap_or_default()
}

/// The trees of a place, as obstacles.
pub fn obstacles() -> Option<Vec<Obstacle>> {
    with(|p| p.plan.trees.iter().map(|&(p, r, sp)| Obstacle::new(p, r, sp)).collect())
}

/// Kamikaze: gives every vehicle and target bot a round on open, fairly level
/// ground; around the pad there are cliffs, a river and houses. The rounds are
/// a table, so that all games of a room have the same ones.
pub fn park(targets: &mut [KamiTarget], terr: &Terrain) {
    let Some(kind) = with(|p| p.kind) else { return };
    // (rows are empty where this mode is not offered)
    for (t, &(x, z, r)) in targets.iter_mut().zip(ROUNDS.get(kind).copied().unwrap_or(&[])) {
        t.center = Vec3::new(x as f32, 0.0, z as f32);
        t.center.y = terr.height(t.center.x, t.center.z);
        (t.rx, t.rz) = (r as f32, r as f32);
        t.speed = t.speed.min((20.0 * t.rx).sqrt());
        update_target_pose(t, terr);
    }
}

/// Centre and radius. Made by `cargo test find_rounds -- --ignored`.
const ROUNDS: [&[(i16, i16, i16)]; WORLDS.len()] = include!("places/rounds.in");

/// Woods beyond the reach of most flights: only drawn.
pub fn outer_trees(pal: &Palette) -> Option<[nature::Geo; 4]> {
    with(|p| {
        let mut g: [nature::Geo; 4] = Default::default();
        for &(at, r, h, sp) in &p.plan.woods {
            let q = (at.x >= 0.0) as usize + 2 * (at.z >= 0.0) as usize;
            nature::outer_tree(&mut g[q], at.x, at.y, at.z, r, h, sp, pal);
        }
        g
    })
}

/// Leaves on everything clipped and green that is built of smooth faces:
/// hedges, shrubs in pots. Only to look at, and only for the light of
/// light.rs; what stops a drone stays the smooth shape.
pub fn hedges() -> Vec<Mesh> {
    let green = |v: &Vertex| {
        let c = v.uv.x as u32;
        let c = [c >> 16 & 255, c >> 8 & 255, c & 255].map(|v| v as f32 / 255.0);
        let mat = v.normal.w;
        ((mat == Mat::Paint as u8 as f32 || mat == Mat::Roof as u8 as f32) && v.uv.y == 0.0 && c[1] > c[0] * 1.02 && c[1] > c[2] * 1.45).then_some(c)
    };
    with(|p| {
        let mut g = nature::Geo::default();
        if name_of(p.kind) != CAMPUS {
            return Vec::new();
        }
        for m in p.parts.iter().map(|p| &p.mesh) {
            for t in m.indices.chunks_exact(3) {
                let v = [0, 1, 2].map(|k| &m.vertices[t[k] as usize]);
                let Some(c) = green(v[0]) else { continue };
                // the paint is brighter than leaves are
                let grey = c[0] * 0.3 + c[1] * 0.6 + c[2] * 0.1;
                let c = c.map(|v| (v * 0.72 + grey * 0.28) * 0.82);
                let q = v.map(|v| v.position);
                let n = (q[1] - q[0]).cross(q[2] - q[0]);
                let area = n.length() * 0.5;
                if area < 0.02 || q[0].x.abs().max(q[0].z.abs()) > 330.0 {
                    continue;
                }
                // (faces of round shapes are wound either way)
                let out = v.iter().map(|v| v.normal.truncate()).sum::<Vec3>().normalize_or(Vec3::Y);
                if out.y < -0.5 {
                    continue;
                }
                nature::twigs(&mut g, q, out, area, c);
            }
        }
        g.meshes()
    })
    .unwrap_or_default()
}

/// Limits of the map for a race: x, y, z from and to.
pub fn bounds(world: &str) -> Option<(f32, f32, f32, f32, f32, f32)> {
    is(world).then_some((-1250.0, 1250.0, -100.0, 760.0, -1250.0, 1250.0))
}

/// Build or fetch a place and make it the one being flown. The ground mesh
/// only carries heights and colours for the grass; the field draws the rest.
pub fn enter(world: &str) -> (Mesh, Terrain, Vec<Landmark>, Vec3, f32) {
    // two maps at once would be drawn into each other
    voxel::leave();
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if modern(world).is_none() {
        crate::look::leave();
    }
    let kept = last.as_ref().filter(|p| name_of(p.kind) == world && (modern(world).is_none() || cfg!(test) || crate::look::here())).cloned();
    let p = kept.unwrap_or_else(|| {
        // free the old one first
        *last = None;
        ACTIVE.with(|a| *a.borrow_mut() = None);
        // (elsewhere the new one may be there already, made on other cores)
        #[cfg(target_arch = "wasm32")]
        crate::look::leave();
        let t = std::time::Instant::now();
        let p = crate::look::arrived(world).unwrap_or_else(|| Arc::new(Place::load(world)));
        eprintln!("place {world}: {} rock squares, {} triangles to hit, {:.2} s", p.rock.iter().filter(|r| **r).count(), p.tris.t.len(), t.elapsed().as_secs_f32());
        p
    });
    *last = Some(p.clone());
    drop(last);
    let half = p.plan.half;
    set_active_map_bounds(-half, -half, 2.0 * half, 2.0 * half);
    let mut relief = Mesh { vertices: Vec::with_capacity(p.ground.len()), indices: vec![0, 0, 0], texture: None };
    for (k, &h) in p.ground.iter().enumerate() {
        let (i, j) = (k % (p.n + 1), k / (p.n + 1));
        relief.vertices.push(Vertex::new2(Vec3::new(i as f32 * CELL - half, h, j as f32 * CELL - half), Vec2::ZERO, Color::new(0.82, 0.92, 0.70, 1.0)));
    }
    let (at, d) = p.plan.pad;
    let yaw = d.x.atan2(d.y) + std::f32::consts::PI;
    let pad = Vec3::new(at.x, p.height(at.x, at.y) + 0.06, at.y);
    let t = Terrain { h: p.ground.clone() };
    let marks = p.plan.water.clone();
    ACTIVE.with(|a| *a.borrow_mut() = Some(p));
    (relief, t, marks, pad, yaw)
}

/// The race courses of a place: names as in data/worlds.json, and gates.
type Course = (&'static str, &'static [(f32, f32, f32, u8)]);
fn courses(world: &str) -> &'static [Course] {
    match world {
        LANDWASSER => &[("Landwasser_Viaduct", landwasser::COURSE)],
        ETRETAT => &[("Etretat_Arches", etretat::COURSE)],
        PETRA => &[("Petra_Siq", petra::COURSE)],
        RUDERSDORF => &[("Rudersdorf_KilnHalls", rudersdorf::HALLS), ("Rudersdorf_QuarryDive", rudersdorf::QUARRY)],
        SANTA_MONICA => &[
            ("SantaMonica_CampusRun", santa_monica::CAMPUS_RUN),
            ("SantaMonica_DecksAndPools", santa_monica::DECKS),
            ("SantaMonica_PalmStreets", santa_monica::STREETS),
            ("SantaMonica_BigLoop", santa_monica::LOOP),
        ],
        PALOS_VERDES => &[
            ("PalosVerdes_Fairways", palos_verdes::LINKS),
            ("PalosVerdes_CliffDive", palos_verdes::BEACH),
            ("PalosVerdes_Hillside", palos_verdes::HILL),
            ("PalosVerdes_OceanSweep", palos_verdes::SWEEP),
        ],
        ODER => &[("OderTwins_BunkerHouse", oder::HALLS), ("OderTwins_RiverRun", oder::RIVER)],
        CAMPUS => &[("CollegeCampus_Loop", campus::COURSE)],
        QUARRY => quarry::COURSES,
        ALPINE => alpine::COURSES,
        ARENA => arena::COURSES,
        COVE => cove::COURSES,
        WADI => wadi::COURSES,
        FROST => frost::COURSES,
        FORGE => forge::COURSES,
        KILN => kiln::COURSES,
        RIDGE => ridge::COURSES,
        LODE => lode::COURSES,
        KARST => karst::COURSES,
        RANCH => ranch::COURSES,
        DOCK => dock::COURSES,
        FJORD => fjord::COURSES,
        PARIS => &[("Paris_TowerDive", paris::DIVE), ("Paris_SeineBridges", paris::SEINE), ("Paris_ChampDeMars", paris::MARS), ("Paris_Rooftops", paris::ROOFS)],
        _ => &[],
    }
}

/// What `make_courses` makes the courses of a map from: its races and
/// challenges, how high above the ground to fly, and the height of a lake.
#[cfg(test)]
pub fn routes(world: &str, g: &dyn Fn(f32, f32) -> f32) -> Option<(Vec<route::Route>, f32, Option<f32>, &'static str)> {
    match world {
        ALPINE => Some(alpine::routes(g)),
        ARENA => Some(arena::routes(g)),
        COVE => Some(cove::routes(g)),
        WADI => Some(wadi::routes(g)),
        FROST => Some(frost::routes(g)),
        FORGE => Some(forge::routes(g)),
        KILN => Some(kiln::routes(g)),
        RIDGE => Some(ridge::routes(g)),
        LODE => Some(lode::routes(g)),
        KARST => Some(karst::routes(g)),
        RANCH => Some(ranch::routes(g)),
        DOCK => Some(dock::routes(g)),
        FJORD => Some(fjord::routes(g)),
        _ => None,
    }
}

/// A race course of a place; its first one for any other name.
pub fn course(world: &str, name: &str) -> Option<Vec<Gate>> {
    let all = courses(world);
    Some(gates_of(all.iter().find(|c| c.0 == name).or(all.first())?.1))
}

/// Gates that stand across the way from the one before to the next.
pub fn gates_of(list: &[(f32, f32, f32, u8)]) -> Vec<Gate> {
    let c: Vec<Vec3> = list.iter().map(|g| Vec3::new(g.0, g.1, g.2)).collect();
    let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z).normalize_or_zero();
    (0..c.len())
        .map(|i| {
            // face the middle between where one comes from and goes to
            let from = if i > 0 { flat(c[i] - c[i - 1]) } else { Vec3::ZERO };
            let to = if i + 1 < c.len() { flat(c[i + 1] - c[i]) } else { Vec3::ZERO };
            let d = if i == 0 { to } else { from + to };
            // (a height of -0.0 becomes 0.0)
            Gate { c: c[i] + Vec3::ZERO, yaw: d.x.atan2(d.z), flash: 0.0, shape: list[i].3 }
        })
        .collect()
}

// ---- looks ----

/// sky, ground tint, cliff tint
pub fn colors(world: &str) -> Option<([f32; 3], [f32; 3], [f32; 3])> {
    if world == CUSTOM {
        return Some(custom::colors());
    }
    Some(match world {
        LANDWASSER => ([0.30, 0.52, 0.84], [0.44, 0.60, 0.36], [0.60, 0.60, 0.58]),
        ETRETAT => ([0.34, 0.60, 0.90], [0.56, 0.66, 0.38], [0.88, 0.86, 0.80]),
        CAMPUS => ([0.30, 0.55, 0.88], [0.60, 0.62, 0.42], [0.66, 0.60, 0.50]),
        PETRA => ([0.28, 0.52, 0.86], [0.82, 0.60, 0.46], [0.74, 0.46, 0.36]),
        QUARRY => ([0.33, 0.55, 0.84], [0.60, 0.60, 0.48], [0.66, 0.63, 0.58]),
        ALPINE => ([0.27, 0.50, 0.85], [0.46, 0.58, 0.36], [0.62, 0.61, 0.58]),
        ARENA => ([0.31, 0.54, 0.85], [0.46, 0.56, 0.34], [0.62, 0.61, 0.57]),
        COVE => ([0.26, 0.52, 0.87], [0.62, 0.55, 0.42], [0.60, 0.54, 0.47]),
        WADI => ([0.30, 0.54, 0.84], [0.82, 0.73, 0.57], [0.80, 0.70, 0.54]),
        FROST => ([0.26, 0.49, 0.84], [0.86, 0.89, 0.94], [0.56, 0.57, 0.60]),
        FORGE => ([0.32, 0.53, 0.83], [0.48, 0.50, 0.36], [0.52, 0.48, 0.45]),
        KILN => ([0.30, 0.52, 0.85], [0.66, 0.58, 0.40], [0.66, 0.60, 0.50]),
        RIDGE => ([0.30, 0.51, 0.82], [0.44, 0.50, 0.32], [0.54, 0.50, 0.44]),
        LODE => ([0.30, 0.52, 0.84], [0.52, 0.42, 0.32], [0.50, 0.38, 0.33]),
        KARST => ([0.31, 0.54, 0.83], [0.44, 0.55, 0.34], [0.58, 0.58, 0.55]),
        RANCH => ([0.29, 0.52, 0.86], [0.62, 0.55, 0.38], [0.62, 0.57, 0.47]),
        DOCK => ([0.30, 0.50, 0.80], [0.60, 0.58, 0.54], [0.60, 0.60, 0.58]),
        FJORD => ([0.42, 0.58, 0.76], [0.40, 0.58, 0.36], [0.44, 0.46, 0.48]),
        PARIS => ([0.34, 0.54, 0.84], [0.50, 0.58, 0.36], [0.72, 0.69, 0.62]),
        PALOS_VERDES => ([0.27, 0.51, 0.86], [0.44, 0.56, 0.32], [0.72, 0.62, 0.46]),
        SANTA_MONICA => ([0.28, 0.52, 0.86], [0.50, 0.58, 0.36], [0.72, 0.69, 0.62]),
        ODER => ([0.36, 0.56, 0.82], [0.44, 0.55, 0.32], [0.66, 0.65, 0.60]),
        RUDERSDORF => ([0.33, 0.53, 0.82], [0.52, 0.56, 0.38], [0.74, 0.73, 0.69]),
        _ => return None,
    })
}

/// Sun height and direction in degrees; the direction is the one that shows
/// the place best: evening light on the chalk, morning light on the temple.
pub fn sun(world: &str) -> Option<Vec3> {
    let (up, x, z) = match world {
        LANDWASSER => (46.0f32, -0.80, 0.55),
        ETRETAT => (36.0, 0.88, -0.25),
        PETRA => (62.0, 0.93, -0.36),
        RUDERSDORF => (40.0, -0.72, 0.60),
        // late morning: light on the open front towards the river
        ODER => (38.0, 0.78, 0.62),
        CAMPUS => (48.0, -0.62, 0.68),
        QUARRY => (43.0, -0.74, 0.52),
        // afternoon, the cliffs in the light
        PALOS_VERDES => (40.0, -0.62, 0.78),
        // afternoon, over the ocean
        SANTA_MONICA => (44.0, -0.70, 0.71),
        // afternoon over the lake: the castle rock is lit from the front
        ALPINE => (40.0, -0.66, 0.60),
        // forenoon: light on the seats and the farms
        ARENA => (41.0, 0.78, 0.50),
        // forenoon: it shines from the sea on the fronts and the great wall
        COVE => (43.0, 0.80, 0.58),
        // forenoon: on the gate of the temple and the cliffs
        WADI => (44.0, 0.74, 0.60),
        // early afternoon in winter: low over the left side of the valley
        FROST => (31.0, -0.62, 0.78),
        // forenoon: on the furnaces and the gates of the halls
        FORGE => (38.0, 0.97, 0.08),
        // afternoon: along the kiln, into the quarry
        KILN => (44.0, -0.72, 0.69),
        RIDGE => (41.0, 0.55, 0.72),
        // forenoon: on the cliff over the lake and the front of the tower
        LODE => (39.0, 0.94, 0.34),
        KARST => (46.0, 0.85, 0.53),
        RANCH => (36.0, -0.62, 0.78),
        DOCK => (38.0, 0.55, 0.62),
        // evening: along the fjord from the west, it grazes the great wall
        FJORD => (26.0, -0.975, 0.22),
        // afternoon, from beyond the left bank
        PARIS => (42.0, -0.74, 0.62),
        CUSTOM => (42.0, -0.66, 0.60),
        _ => return None,
    };
    let (s, c) = up.to_radians().sin_cos();
    let d = vec2(x, z).normalize() * c;
    Some(Vec3::new(d.x, s, d.y))
}

pub fn fog(world: &str) -> Option<(f32, f32)> {
    match world {
        LANDWASSER => Some((500.0, 6800.0)),
        ETRETAT => Some((420.0, 6000.0)),
        PETRA => Some((380.0, 5600.0)),
        RUDERSDORF => Some((380.0, 5200.0)),
        ODER => Some((400.0, 5600.0)),
        CAMPUS => Some((420.0, 7200.0)),
        PARIS => Some((460.0, 6400.0)),
        QUARRY => Some((340.0, 5200.0)),
        SANTA_MONICA | PALOS_VERDES => Some((900.0, 13500.0)),
        ALPINE | CUSTOM => Some((420.0, 7000.0)),
        ARENA => Some((400.0, 6200.0)),
        COVE => Some((480.0, 7600.0)),
        WADI => Some((420.0, 7000.0)),
        FROST => Some((380.0, 6600.0)),
        FORGE => Some((360.0, 5600.0)),
        KILN => Some((420.0, 7600.0)),
        RIDGE => Some((380.0, 6200.0)),
        LODE => Some((400.0, 6600.0)),
        KARST => Some((360.0, 5600.0)),
        RANCH => Some((440.0, 7600.0)),
        DOCK => Some((420.0, 6800.0)),
        // damp air
        FJORD => Some((140.0, 3000.0)),
        _ => None,
    }
}

/// Which place's branches of the shader draw a place: the two ruins share
/// theirs. With the light and without.
fn look(kind: usize) -> usize {
    match name_of(kind) {
        ODER => 3,
        SANTA_MONICA => 6,
        PALOS_VERDES => 7,
        _ => kind,
    }
}

const FS: &str = r#"#version 100
#ifdef GL_ES
precision highp float;
#endif
varying highp vec2 uv;
varying highp vec4 color;
varying highp vec3 wpos;
varying highp vec4 v_nrm;
uniform sampler2D Texture;
// the ground of the campus and its letters; for Paris the ground and the
// country around
uniform sampler2D Map;
uniform sampler2D Signs;
uniform vec3 CamPos;
uniform vec3 FogColor;
uniform vec2 FogRange;
uniform vec3 SunDir;
uniform vec3 SunColor;
// place 0..7, night 0/1, time
uniform vec4 Cfg;

// tiling noise: four independent channels
vec4 nz(vec2 p) { return texture2D(Texture, p); }

vec3 unpack(float c) {
    c = floor(c / 8.0 + 0.5) * 8.0;
    float r = floor(c / 65536.0 + 0.0002);
    float g = floor((c - r * 65536.0) / 256.0 + 0.002);
    // (in steps of 8, for the last bits get lost on faces seen edge-on)
    return vec3(r, g, c - r * 65536.0 - g * 256.0) / 255.0;
}

// lamps of the corner shop at night (campus/store.rs): under the roof over the
// pumps, before the windows, below the lamps of the lot; 0 beyond it
float lot_light(vec3 p, vec3 n) {
    vec2 q = p.xz - vec2(-250.0, -416.0);
    if (max(abs(q.x), abs(q.y)) > 36.0) return 0.0;
    // the pumps: bright below the roof, brighter under each lamp of it
    vec2 e = max(abs(p.xz - vec2(-256.55, -405.7)) - vec2(7.2, 5.4), 0.0);
    vec2 w = cos((p.xz - vec2(-264.6, -411.9)) * vec2(1.5611, 1.5201));
    float s = (0.92 + 0.10 * w.x * w.y) * exp(-dot(e, e) * 0.040) * smoothstep(19.45, 19.0, p.y);
    // both fronts with windows, the light falls out of them
    float low = smoothstep(21.0, 17.8, p.y);
    e = vec2(max(abs(p.x + 243.95) - 7.4, 0.0), p.z + 427.0);
    s += 0.62 * exp(-dot(e, e) * 0.045) * step(-0.4, e.y) * low;
    e = vec2(p.x + 253.0, max(abs(p.z + 433.4) - 4.6, 0.0));
    s += 0.62 * exp(-dot(e, e) * 0.045) * step(e.x, 0.4) * low;
    // four lamps on posts
    vec4 x = p.x - vec4(-269.9, -235.7, -235.7, -259.8);
    vec4 z = p.z - vec4(-414.5, -406.3, -396.8, -425.8);
    s += 0.50 * dot(exp((x * x + z * z) * -0.040), vec4(smoothstep(21.7, 20.6, p.y)));
    return min(s, 1.05) * (0.70 + 0.30 * abs(n.y)) * smoothstep(36.0, 31.0, max(abs(q.x), abs(q.y)));
}

// masonry in rows; returns shade of the block, and joint 0..1 in y
vec2 blocks(vec2 p, vec2 s, float d) {
    float row = floor(p.y / s.y);
    vec2 r = nz(vec2(row * 0.137, 0.31)).xy;
    float len = s.x * (0.75 + 0.6 * r.x);
    float x = p.x / len + r.y * 7.0;
    vec2 c = vec2(floor(x), row);
    vec2 f = vec2(fract(x) * len, fract(p.y / s.y) * s.y);
    vec2 e = min(f, vec2(len, s.y) - f);
    float w = 0.018 + d * 0.0009;
    float j = 1.0 - smoothstep(w, w * 2.2, min(e.x, e.y));
    return vec2(nz(c * vec2(0.0371, 0.0717)).z, j * clamp(1.6 - d * 0.012, 0.0, 1.0));
}

// where the waves end at Santa Monica, along the shore
float coast(float z) {
    return z < -1200.0 ? mix(-2920.0, -2670.0, (z + 2400.0) / 1200.0) : z < -300.0 ? mix(-2670.0, -2500.0, (z + 1200.0) / 900.0) : z < 900.0 ? mix(-2500.0, -2385.0, (z + 300.0) / 1200.0) : mix(-2385.0, -2230.0, (z - 900.0) / 2700.0);
}

void main() {
    // how much of the haze stays before the ocean
    float veil = 1.0;
    float mat = floor(v_nrm.w + 0.5);
    vec3 view = wpos - CamPos;
    float d = length(view);
    vec3 vdir = view / max(d, 0.001);
    vec3 N = normalize(v_nrm.xyz);
    vec3 A = abs(N);
    // rock detail seen from three sides at once; choosing one would leave
    // a line where the choice changes
    vec3 T = max(A - 0.35, 0.001);
    T *= T;
    T /= T.x + T.y + T.z;
    // along the wall, whichever way it runs
    vec2 side = vec2(wpos.x + wpos.z * 0.62, wpos.y);
#define TRI(k, o) (nz(wpos.zy * (k) + (o)) * T.x + nz(wpos.xz * (k) + (o)) * T.y + nz(wpos.xy * (k) + (o)) * T.z)
    // on level ground the other two sides weigh nothing; the campus is level
    bool level = Cfg.x > 3.5 && max(A.x, A.z) < 0.35;
    vec4 fine;
    vec4 mid;
    if (level) {
        fine = nz(wpos.xz * 0.21);
        mid = nz(wpos.xz * 0.043 + 0.3);
    } else {
        fine = TRI(0.21, 0.0);
        mid = TRI(0.043, 0.3);
    }
    vec4 big = nz(wpos.xz * 0.0061 + 0.17);
    float close = clamp(1.3 - d / 90.0, 0.0, 1.0);
    vec4 grit = vec4(0.5);
    if (level) grit = mix(grit, nz(wpos.xz * 1.13), close);
    else grit = mix(grit, TRI(1.13, 0.0), close);
    float up = N.y + (mid.x - 0.5) * 0.30 + (fine.y - 0.5) * 0.16;
    vec3 bump = (vec3(fine.x, mid.y, fine.z) - 0.5) * 0.62 + (grit.xyz - 0.5) * 0.45 * close;
    vec3 c = vec3(0.5);
    // 1 = no small patterns: far away they would beat with the pixels
    float flat_ = 0.0;
    float gloss = 0.0;
    float glow = 0.0;
    // clean cream plaster, on the campus
    float wash = 0.0;

    if (mat < 0.5) {
        float grass = color.b;
        float gravel = color.a;
        vec3 rock;
        vec3 turf;
        vec3 loose;
        float green;
        if (Cfg.x < 0.5) {
            // dolomite: grey and buff, streaked by water, darker in the folds
            float streak = nz(vec2((side.x) * 0.031, side.y * 0.0042)).x;
            float beds = nz(vec2(0.13, wpos.y * 0.017 + side.x * 0.0021 + mid.x * 0.05)).y;
            rock = mix(vec3(0.46, 0.45, 0.43), vec3(0.76, 0.71, 0.62), smoothstep(0.28, 0.75, streak * 0.6 + beds * 0.5));
            rock = mix(rock, vec3(0.30, 0.30, 0.30), smoothstep(0.55, 0.80, nz(side * vec2(0.055, 0.011)).w) * 0.55);
            rock *= 0.72 + 0.56 * fine.w;
            turf = mix(vec3(0.20, 0.34, 0.09), vec3(0.42, 0.50, 0.17), clamp(big.x * 0.9 + mid.z * 0.5 - 0.2, 0.0, 1.0));
            // needles and moss under the trees
            vec3 wood = mix(vec3(0.15, 0.17, 0.08), vec3(0.27, 0.24, 0.14), mid.w);
            turf = mix(wood, turf, smoothstep(0.35, 0.75, grass));
            loose = mix(vec3(0.62, 0.60, 0.56), vec3(0.46, 0.44, 0.41), fine.x);
            green = smoothstep(0.58, 0.74, up);
            // high country: bare scree and snow
            float high = smoothstep(1000.0, 1500.0, wpos.y + mid.x * 260.0);
            turf = mix(turf, vec3(0.50, 0.48, 0.45), high);
            float snow = smoothstep(1450.0, 1750.0, wpos.y + big.y * 500.0) * smoothstep(0.55, 0.75, N.y);
            turf = mix(turf, vec3(0.93, 0.95, 0.98), snow);
        } else if (Cfg.x < 1.5) {
            // chalk in level beds with thin rows of dark flint
            float y = wpos.y + side.x * 0.010 + (big.x - 0.5) * 3.0 + (mid.x - 0.5) * 0.7;
            float bed = nz(vec2(0.37, y * 0.031)).x;
            float thinb = nz(vec2(0.71, y * 0.147)).y;
            rock = mix(vec3(0.72, 0.70, 0.64), vec3(0.97, 0.95, 0.88), smoothstep(0.20, 0.72, bed * 0.6 + thinb * 0.5));
            float flint = 1.0 - smoothstep(0.05, 0.16, abs(fract(y * 0.42) - 0.5) - 0.02 + 0.10 * fine.x);
            rock *= 1.0 - 0.42 * flint * (0.35 + 0.65 * mid.w);
            // rust and soil washed down from the top
            float wash = smoothstep(0.52, 0.80, nz(vec2(side.x * 0.018, side.y * 0.0021)).z);
            rock = mix(rock, vec3(0.72, 0.52, 0.27), wash * 0.42 * smoothstep(8.0, 45.0, wpos.y));
            rock = mix(rock, vec3(0.60, 0.60, 0.56), smoothstep(0.50, 0.78, nz(side * vec2(0.030, 0.009)).w) * 0.40);
            rock *= 0.84 + 0.30 * fine.w;
            // weed where the tide reaches
            float tide = 1.0 - smoothstep(1.2, 4.6, wpos.y + mid.y * 2.4);
            rock = mix(rock, mix(vec3(0.20, 0.21, 0.13), vec3(0.34, 0.31, 0.21), fine.y), tide * 0.86);
            turf = mix(vec3(0.25, 0.36, 0.11), vec3(0.52, 0.50, 0.24), clamp(big.x * 0.8 + mid.z * 0.7 - 0.35, 0.0, 1.0));
            loose = mix(vec3(0.58, 0.54, 0.47), vec3(0.76, 0.72, 0.64), fine.x * 0.7 + grit.w * 0.3);
            green = smoothstep(0.50, 0.70, up);
        } else if (Cfg.x > 2.5 && Cfg.x < 3.5) {
            // limestone: pale beds, bluish where it was blasted lately
            float y = wpos.y + (big.x - 0.5) * 5.0;
            float bed = nz(vec2(0.37, y * 0.043)).x;
            rock = mix(vec3(0.60, 0.59, 0.55), vec3(0.88, 0.85, 0.77), smoothstep(0.22, 0.72, bed * 0.7 + nz(vec2(0.71, y * 0.19)).y * 0.4));
            rock = mix(rock, vec3(0.52, 0.55, 0.57), smoothstep(0.55, 0.80, big.y) * 0.55);
            rock *= 0.80 + 0.38 * fine.w;
            turf = mix(vec3(0.24, 0.32, 0.11), vec3(0.50, 0.47, 0.24), clamp(big.x * 0.9 + mid.z * 0.7 - 0.35, 0.0, 1.0));
            // leaves and brambles under the trees
            turf = mix(mix(vec3(0.17, 0.19, 0.09), vec3(0.30, 0.25, 0.15), mid.w), turf, smoothstep(0.35, 0.72, grass));
            // old slabs of concrete with weeds in the joints
            vec2 q = fract(wpos.xz * 0.2) * 5.0;
            q = min(q, 5.0 - q);
            float joint = (1.0 - smoothstep(0.05, 0.22 + d * 0.004, min(q.x, q.y))) * clamp(1.3 - d * 0.008, 0.0, 1.0);
            vec3 slab = mix(vec3(0.44, 0.42, 0.38), vec3(0.62, 0.59, 0.53), nz(floor(wpos.xz * 0.2) * 0.137).x * 0.6 + fine.y * 0.4);
            slab = mix(slab, turf * 0.9, max(joint * 0.8, smoothstep(0.62, 0.78, mid.x) * 0.7));
            loose = mix(rock * vec3(1.02, 1.01, 0.98), slab, smoothstep(0.10, 0.35, grass) * smoothstep(1.0, 3.0, wpos.y));
            green = smoothstep(0.55, 0.75, up);
        } else if (Cfg.x < 2.5) {
            // sandstone: bands of red, rose, ochre and cream that swirl
            float y = wpos.y + (nz(wpos.xz * 0.0045).x - 0.5) * 13.0 + (nz(vec2(side.x * 0.014, wpos.y * 0.006)).y - 0.5) * 5.0;
            float b1 = nz(vec2(0.19, y * 0.0131)).x;
            float b2 = nz(vec2(0.57, y * 0.063)).y;
            float b3 = nz(vec2(0.83, y * 0.31)).z;
            rock = mix(vec3(0.70, 0.38, 0.27), vec3(0.90, 0.61, 0.45), smoothstep(0.25, 0.72, b1));
            rock = mix(rock, vec3(0.93, 0.74, 0.55), smoothstep(0.58, 0.80, b2) * 0.65);
            rock = mix(rock, vec3(0.55, 0.26, 0.21), smoothstep(0.60, 0.82, 1.0 - b2) * 0.45);
            rock *= 0.86 + 0.28 * b3;
            // desert varnish: black streaks down the faces
            rock = mix(rock, vec3(0.25, 0.16, 0.13), smoothstep(0.57, 0.82, nz(vec2(side.x * 0.024, side.y * 0.0036)).z) * 0.50 * (1.0 - smoothstep(0.3, 0.7, N.y)));
            rock *= 0.82 + 0.34 * fine.w;
            // weathered paler on top
            rock = mix(rock, vec3(0.80, 0.63, 0.49) * (0.78 + 0.4 * fine.w), smoothstep(0.45, 0.85, N.y) * 0.55);
            turf = mix(rock, vec3(0.52, 0.47, 0.28), 0.5);
            loose = mix(vec3(0.84, 0.64, 0.47), vec3(0.72, 0.52, 0.38), mid.x * 0.6 + fine.x * 0.4);
            green = smoothstep(0.62, 0.80, up) * grass;
        } else if (Cfg.x > 6.5) {
            // Palos Verdes: mown grass, sand, paths; between them brush, and the cliffs
            vec2 q = wpos.xz / 1728.0 + 0.5;
            float in_ = step(0.0005, min(q.x, q.y)) * step(max(q.x, q.y), 0.9995);
            // what is laid or mown has clean edges, bare earth frays
            vec4 raw = texture2D(Map, q + (fine.xy - 0.5) * 0.00002);
            vec4 m = vec4(smoothstep(0.46, 0.54, raw.r), smoothstep(0.46, 0.54, raw.g), smoothstep(0.70, 0.80, raw.b + (fine.x - 0.5) * 0.10), smoothstep(0.14, 0.26, raw.a + (fine.y - 0.5) * 0.10));
            // slabs are both
            float slab_ = m.r * m.g;
            m.r -= slab_;
            // cut by cut: rough, semi-rough, fairway, the collar of a green, green
            float semi = smoothstep(0.44, 0.52, raw.a);
            float fair = smoothstep(0.58, 0.66, raw.a);
            float ring_ = smoothstep(0.73, 0.79, raw.a);
            float putt = smoothstep(0.88, 0.95, raw.a);
            float bare = smoothstep(0.20, 0.44, raw.b + (fine.w - 0.5) * 0.24) * (1.0 - m.b);
            // brush: sage and buckwheat, straw between them, in spring yellow with mustard
            vec3 brush = mix(vec3(0.215, 0.225, 0.130), vec3(0.340, 0.325, 0.205), clamp(mid.x * 0.9 + fine.z * 0.7 - 0.30, 0.0, 1.0));
            brush = mix(brush, vec3(0.150, 0.175, 0.090), smoothstep(0.50, 0.64, mid.w * 0.6 + fine.x * 0.4) * 0.75);
            brush = mix(brush, vec3(0.500, 0.430, 0.290), smoothstep(0.54, 0.70, mid.z * 0.6 + big.y * 0.4) * 0.55);
            brush = mix(brush, vec3(0.55, 0.49, 0.14), smoothstep(0.60, 0.74, big.x) * smoothstep(0.42, 0.68, fine.w) * 0.42);
            brush *= 0.84 + 0.32 * grit.x;
            vec3 earth = mix(vec3(0.47, 0.37, 0.25), vec3(0.62, 0.51, 0.36), mid.x * 0.6 + big.y * 0.4) * (0.86 + 0.24 * grit.y);
            // terraces of shale and sandstone, runnels down them
            float y = wpos.y + (big.x - 0.5) * 5.0 + (mid.x - 0.5) * 2.4 + side.x * 0.02;
            vec3 cliff = mix(vec3(0.49, 0.385, 0.265), vec3(0.65, 0.535, 0.38), smoothstep(0.25, 0.75, nz(vec2(0.37, y * 0.047)).x * 0.6 + nz(vec2(0.71, y * 0.21)).y * 0.4));
            cliff *= 1.0 - 0.13 * smoothstep(0.50, 0.75, nz(side * vec2(0.060, 0.012)).w);
            cliff *= (0.80 + 0.36 * fine.w) * (0.84 + 0.32 * grit.y);
            float fall = smoothstep(0.86, 0.70, N.y + (mid.y - 0.5) * 0.22);
            brush = mix(brush, mix(earth, cliff, 0.6), smoothstep(0.93, 0.84, N.y + (mid.z - 0.5) * 0.12) * 0.6);
            brush = mix(brush, cliff, fall);
            // the beach: sand above, cobbles below, dark where waves reach
            float shore = smoothstep(6.5, 3.5, wpos.y + (mid.y - 0.5) * 2.0) * (1.0 - fall * 0.7);
            vec3 beach = mix(vec3(0.60, 0.53, 0.41), vec3(0.74, 0.67, 0.53), mid.x * 0.5 + fine.y * 0.5);
            beach = mix(beach, vec3(0.38, 0.36, 0.33) * (0.7 + 0.6 * grit.z), smoothstep(0.44, 0.60, fine.z * 0.6 + mid.w * 0.4) * smoothstep(3.6, 1.6, wpos.y) * 0.75);
            // dark and smooth as far as the waves run up, white where they are now
            float run = 0.42 + 0.30 * sin(Cfg.z * 0.42 + big.x * 9.0 + mid.x * 2.0);
            beach *= mix(vec3(1.0), vec3(0.50, 0.49, 0.50), smoothstep(1.55, 0.95, wpos.y + (mid.z - 0.5) * 0.7));
            float wash = smoothstep(run + 0.04, run - 0.10, wpos.y) * smoothstep(run - 0.75, run - 0.12, wpos.y);
            beach = mix(beach, vec3(0.86, 0.88, 0.88), wash * smoothstep(0.34, 0.62, fine.x * 0.6 + grit.y * 0.4) * 0.85);
            c = mix(brush, earth, bare * (1.0 - fall));
            c = mix(c, beach, shore);
            // grass: long, on the fairways in stripes, on the greens in squares
            float up2 = 1.0 - smoothstep(120.0, 420.0, d);
            vec2 g = vec2(dot(wpos.xz, vec2(0.966, 0.259)), dot(wpos.xz, vec2(-0.259, 0.966)));
            vec2 band = smoothstep(vec2(0.46), vec2(0.54), abs(fract(g / vec2(11.0, 11.0)) - 0.5) * 2.0);
            vec2 cut = smoothstep(vec2(0.40), vec2(0.60), abs(fract(g.yx / 3.2) - 0.5) * 2.0);
            vec3 rough_ = mix(vec3(0.130, 0.185, 0.080), vec3(0.205, 0.250, 0.115), clamp(mid.z * 0.7 + big.x * 0.5 - 0.10, 0.0, 1.0)) * (0.78 + 0.36 * fine.z) * (0.86 + 0.28 * grit.x);
            vec3 way = mix(vec3(0.205, 0.285, 0.125), vec3(0.250, 0.335, 0.150), 0.25 + 0.5 * mix(0.5, band.y, 0.35 + 0.65 * up2)) * (0.93 + 0.12 * fine.z);
            way = mix(way, vec3(0.36, 0.38, 0.19), smoothstep(0.60, 0.80, mid.w * 0.6 + big.y * 0.4) * 0.18);
            vec3 green_ = mix(vec3(0.290, 0.375, 0.175), vec3(0.308, 0.398, 0.188), mix(0.5, abs(cut.x - cut.y), up2)) * (0.96 + 0.07 * fine.x);
            // (every cut a little lighter and calmer than the one around it)
            vec3 lawn = mix(rough_, mix(vec3(0.185, 0.250, 0.110), vec3(0.222, 0.288, 0.128), fine.z * 0.6 + mid.z * 0.4), semi * 0.9);
            lawn = mix(lawn, way, fair);
            lawn = mix(lawn, vec3(0.255, 0.335, 0.150) * (0.96 + 0.08 * fine.z), ring_);
            lawn = mix(lawn, green_, putt);
            c = mix(c, lawn, m.a);
            // bunkers: pale sand, raked, a dark lip of earth and grass around it
            float lip = smoothstep(0.30, 0.55, raw.b) * (1.0 - smoothstep(0.66, 0.92, raw.b)) * smoothstep(8.0, 10.0, wpos.y);
            vec3 sand = mix(vec3(0.66, 0.61, 0.50), vec3(0.75, 0.70, 0.59), mid.y * 0.5 + fine.x * 0.5);
            sand *= 1.0 - 0.07 * smoothstep(0.30, 0.70, abs(fract((g.x + 0.8 * mid.x) / 0.22) - 0.5) * 2.0) * close;
            c = mix(c, sand, m.b * smoothstep(7.0, 9.0, wpos.y));
            c = mix(c, vec3(0.26, 0.24, 0.13) * (0.8 + 0.4 * fine.y), lip * 0.55);
            // paths of pale concrete with a cast edge, streets
            vec3 path = mix(vec3(0.51, 0.45, 0.36), vec3(0.61, 0.545, 0.44), mid.y * 0.5 + fine.x * 0.5) * (0.92 + 0.14 * grit.z);
            path *= 1.0 - 0.24 * smoothstep(0.66, 0.58, raw.g) * smoothstep(120.0, 40.0, d);
            // around the clubhouse: slabs in bond, a darker course now and then
            vec2 sl = vec2(dot(wpos.xz, vec2(0.865, 0.501)), dot(wpos.xz, vec2(-0.501, 0.865))) / vec2(1.2, 0.8);
            sl.x += 0.5 * mod(floor(sl.y), 2.0);
            vec2 sj = abs(fract(sl) - 0.5) * vec2(1.2, 0.8) - vec2(0.6, 0.4);
            float sn = clamp(1.7 - d / 45.0, 0.0, 1.0);
            vec3 pave = mix(vec3(0.52, 0.45, 0.36), vec3(0.62, 0.55, 0.45), mix(0.5, nz(floor(sl) * vec2(0.137, 0.371)).x, sn) * 0.7 + mid.y * 0.3) * (0.95 + 0.10 * grit.z);
            pave = mix(pave, vec3(0.45, 0.30, 0.22), step(5.5, mod(floor(sl.y), 7.0)) * 0.55);
            pave *= 1.0 - 0.30 * smoothstep(-0.022, -0.008, max(sj.x, sj.y)) * sn;
            path = mix(path, pave, slab_);
            c = mix(c, path, m.g);
            vec3 tar = mix(vec3(0.185, 0.182, 0.180), vec3(0.275, 0.270, 0.262), mid.x * 0.6 + 0.4 * fine.y) * (0.92 + 0.16 * grit.z);
            tar *= 1.0 - 0.24 * smoothstep(0.62, 0.80, fine.w * 0.6 + mid.z * 0.4);
            c = mix(c, tar, m.r);
            // (what lies here at Palos Verdes, for the light)
            // beyond the map: the colours of the photograph
            // (only there, and a little inside its rim)
            if (max(abs(q.x - 0.5), abs(q.y - 0.5)) > 0.497 - d * 0.00001) {
            vec3 land = texture2D(Signs, wpos.xz / 24000.0 + 0.5).rgb;
            float near = clamp(1.8 - d / 2200.0, 0.0, 1.0);
            vec4 t = nz(wpos.xz * 0.0173);
            vec4 u = nz(wpos.xz * 0.0047 + 0.3);
            vec3 side_ = pow(land, vec3(1.25)) * 0.80 * (0.86 + 0.28 * t.x + 0.50 * near * (t.y - 0.5));
            side_ = mix(side_, vec3(0.15, 0.17, 0.09), smoothstep(0.50, 0.66, t.z) * 0.6 * near);
            side_ = mix(side_, mix(vec3(0.21, 0.22, 0.13), vec3(0.40, 0.35, 0.23), u.x * 0.6 + t.x * 0.4), smoothstep(0.985, 0.94, N.y) * 0.75);
            c = mix(side_, c, in_);
            }
            flat_ = 1.0 - in_ * (1.0 - 0.8 * max(max(m.r, m.g), m.a * fair));
            bump *= 1.0 - flat_;
            rock = c;
            turf = c;
            loose = c;
            green = 0.0;
        } else if (Cfg.x > 5.5) {
            // Santa Monica: what the picture of the ground says
            vec2 q = wpos.xz / 1728.0 + 0.5;
            float in_ = step(0.0005, min(q.x, q.y)) * step(max(q.x, q.y), 0.9995);
            vec4 m = smoothstep(0.30, 0.70, texture2D(Map, q));
            vec2 j = abs(fract(vec2(dot(wpos.xz, vec2(0.993, -0.116)), dot(wpos.xz, vec2(0.116, 0.993))) / 1.5) - 0.5);
            vec3 slab = mix(vec3(0.42, 0.40, 0.36), vec3(0.54, 0.51, 0.46), mid.y * 0.6 + fine.x * 0.4);
            slab *= 1.0 - 0.20 * smoothstep(0.478, 0.492, max(j.x, j.y)) * close;
            // the campus: warm light concrete with a darker border here and there, beds with bark and low plants
            vec2 yard_ = smoothstep(vec2(2.0), vec2(-2.0), abs(wpos.xz - vec2(-15.0, -10.0)) - vec2(221.0, 176.0));
            float yard = yard_.x * yard_.y;
            vec2 plate = floor(vec2(dot(wpos.xz, vec2(0.993, -0.116)), dot(wpos.xz, vec2(0.116, 0.993))) / 1.5);
            vec3 warm = mix(vec3(0.56, 0.49, 0.39), vec3(0.67, 0.60, 0.49), nz(plate * 0.173).x * 0.35 + mid.y * 0.35 + fine.x * 0.30);
            warm *= (1.0 - 0.22 * smoothstep(0.478, 0.492, max(j.x, j.y)) * close) * (0.95 + 0.10 * grit.z);
            slab = mix(slab, warm, yard);
            vec3 tar = mix(vec3(0.185, 0.182, 0.180), vec3(0.275, 0.270, 0.262), mid.x * 0.6 + 0.4 * fine.y) * (0.92 + 0.16 * grit.z);
            // cracks, sealed with fresh tar
            if (m.r > 0.0) tar *= 1.0 - 0.18 * (1.0 - smoothstep(0.003, 0.010, abs(nz(wpos.xz * 0.021).z - 0.5))) * close;
            vec3 earth = mix(vec3(0.44, 0.34, 0.23), vec3(0.58, 0.47, 0.34), mid.x * 0.6 + big.y * 0.4) * (0.86 + 0.2 * grit.y);
            vec3 bark_ = mix(vec3(0.20, 0.135, 0.085), vec3(0.34, 0.245, 0.16), grit.x * 0.6 + fine.y * 0.4);
            vec3 herb = mix(vec3(0.13, 0.20, 0.075), vec3(0.30, 0.34, 0.15), fine.z * 0.6 + grit.w * 0.4) * (0.72 + 0.45 * grit.y);
            earth = mix(earth, mix(bark_, herb, smoothstep(0.36, 0.52, mid.x * 0.45 + fine.w * 0.55)), yard);
            vec3 lawn = mix(vec3(0.17, 0.235, 0.085), vec3(0.32, 0.335, 0.155), clamp(big.x * 0.8 + mid.z * 0.7 - 0.30, 0.0, 1.0));
            // dry patches in the gardens, few on the watered lawns of the campus
            lawn = mix(lawn, vec3(0.42, 0.36, 0.22), smoothstep(0.52, 0.78, mid.w * 0.6 + big.y * 0.4) * mix(0.6, 0.15, yard));
            // repairs in another black, oil where cars stand, slabs of other years
            vec2 cut = fract(wpos.xz * vec2(0.071, 0.113) + 0.3 * big.xy);
            tar = mix(tar, tar * mix(0.72, 1.16, step(0.5, big.w)), step(0.60, mid.w) * step(max(abs(cut.x - 0.5), abs(cut.y - 0.5)), 0.36) * 0.55);
            tar *= 1.0 - 0.28 * smoothstep(0.62, 0.80, fine.w * 0.6 + mid.z * 0.4);
            slab *= 0.90 + 0.20 * nz(floor(vec2(dot(wpos.xz, vec2(0.993, -0.116)), dot(wpos.xz, vec2(0.116, 0.993))) / 1.5) * 0.173).x;
            slab = mix(slab, slab * vec3(0.72, 0.68, 0.62), smoothstep(0.52, 0.78, mid.w * 0.6 + fine.y * 0.4) * mix(0.7, 0.28, yard));
            // where two of them meet neither ends in a line: sand and leaves gather
            vec4 raw = texture2D(Map, q + (fine.xy - 0.5) * 0.0011);
            m = smoothstep(0.30, 0.70, raw);
            // between road and walk runs a kerb, only green and earth fray
            float fray = clamp(2.5 * (raw.b + raw.a), 0.0, 1.0);
            m.r = mix(smoothstep(0.42, 0.58, texture2D(Map, q).r), m.r, fray);
            float rim_ = (1.0 - smoothstep(0.55, 0.98, max(max(raw.r, raw.g), max(raw.b, raw.a)))) * mix(0.25, 1.0, fray);
            c = slab;
            c = mix(c, earth, m.b);
            c = mix(c, lawn * (0.78 + 0.34 * fine.z) * (0.84 + 0.32 * grit.x), m.a);
            c = mix(c, tar, m.r);
            c = mix(c, mix(vec3(0.50, 0.42, 0.31), vec3(0.34, 0.27, 0.18), grit.w) * (0.86 + 0.2 * grit.y), rim_ * smoothstep(0.35, 0.65, mid.z * 0.5 + fine.w * 0.5) * mix(0.75, 0.35, yard));
            // what lies here, for the light
            // the sports field (`sports` in santa_monica.rs has the same sums)
            vec2 f = wpos.xz - vec2(-137.6, 75.4);
            f = vec2(dot(f, vec2(0.9933, -0.1159)), dot(f, vec2(0.1159, 0.9933)));
            vec2 a = abs(f);
            vec2 e = a - vec2(35.5, 59.0) + 10.0;
            float edge = length(max(e, 0.0)) + min(max(e.x, e.y), 0.0) - 10.0;
            float round = length(vec2(f.x, max(f.y - 41.0, 0.0)));
            if (f.x > -45.6 && f.x < 48.0 && wpos.z > -10.0 && (f.y < 41.0 || round < 45.6)) {
                float w = 0.03 + d * 0.0011;
                vec3 track = vec3(0.62, 0.27, 0.25) * (0.90 + 0.14 * fine.x + 0.08 * grit.y);
                float lane = abs(fract((round - 37.0) / 1.07 + 0.5) - 0.5) * 1.07;
                track = mix(track, vec3(0.86, 0.80, 0.77), (1.0 - smoothstep(0.025, 0.025 + w, lane)) * step(36.6, round) * step(round, 45.3) * step(-62.0, f.y) * clamp(1.3 - d / 160.0, 0.0, 0.8));
                vec3 g = mix(vec3(0.115, 0.175, 0.105), vec3(0.135, 0.205, 0.120), step(0.5, fract(f.y / 9.144))) * (0.90 + 0.12 * fine.z + 0.10 * grit.x);
                vec3 white = vec3(0.86, 0.87, 0.85);
                if (a.x < 24.4 && a.y < 54.86) {
                    // a line every five yards, short ones in between
                    float l = abs(fract(f.y / 4.572 + 0.5) - 0.5) * 4.572;
                    float s = abs(fract(f.y / 0.9144 + 0.5) - 0.5) * 0.9144;
                    float dash = (1.0 - smoothstep(0.05, 0.05 + w, s)) * max(step(abs(a.x - 8.13), 0.31), step(23.7, a.x));
                    float play = step(a.y, 45.8);
                    g = mix(g, white, max((1.0 - smoothstep(0.05, 0.05 + w, l)) * 0.9, dash * clamp(1.4 - d / 90.0, 0.0, 0.9)) * play);
                }
                float rim = abs(max(a.x - 24.6, a.y - 55.06));
                g = mix(g, white, 1.0 - smoothstep(0.18, 0.18 + w, rim));
                c = mix(g, track, smoothstep(-w, w, edge));
                // (turf and track, for the light)
                bump *= 0.45;
                m = vec4(1.0, 0.0, 0.0, 0.0);
            }
            // beyond the map: the colours of the photograph, streets and roofs in them
            // (only there, and a little inside its rim)
            if (max(abs(q.x - 0.5), abs(q.y - 0.5)) > 0.497 - d * 0.00001) {
            vec3 land = texture2D(Signs, wpos.xz / 13000.0 + 0.5).rgb;
            float wet = smoothstep(0.16, 0.36, land.b - land.r);
            float near = clamp(1.8 - d / 2200.0, 0.0, 1.0);
            vec4 t = nz(wpos.xz * 0.0173);
            vec4 u = nz(wpos.xz * 0.0047 + 0.3);
            vec3 side_ = pow(land, vec3(1.25)) * 0.80 * (0.86 + 0.28 * t.x + 0.50 * near * (t.y - 0.5));
            side_ = mix(side_, vec3(0.14, 0.18, 0.09), smoothstep(0.50, 0.66, t.z) * 0.65 * near);
            side_ = mix(side_, vec3(0.52, 0.50, 0.46), smoothstep(0.60, 0.72, t.w) * 0.45 * near);
            // hills under brush
            side_ = mix(side_, mix(vec3(0.17, 0.20, 0.11), vec3(0.35, 0.31, 0.20), u.x), smoothstep(0.004, 0.02, 1.0 - N.y));
            // the shore as surveyed: wide sand, a line of surf, green then deep blue water
            float out_ = coast(wpos.z) - wpos.x + (t.x - 0.5) * 14.0;
            float here = smoothstep(3300.0, 2900.0, abs(wpos.z));
            float soft_ = 3.0 + d * 0.0012;
            wet = mix(wet, smoothstep(-soft_, soft_, out_), here);
            float width = wpos.z < -1200.0 ? mix(110.0, 285.0, clamp((wpos.z + 2400.0) / 1200.0, 0.0, 1.0)) : mix(285.0, 160.0, clamp((wpos.z + 1200.0) / 2100.0, 0.0, 1.0));
            float beach = here * (1.0 - wet) * smoothstep(-width - soft_, -width + soft_, out_);
            side_ = mix(side_, mix(vec3(0.70, 0.60, 0.44), vec3(0.80, 0.71, 0.54), t.y) * mix(0.74, 1.0, smoothstep(0.0, -26.0, out_)), beach);
            vec3 sea = mix(vec3(0.07, 0.28, 0.35), vec3(0.03, 0.165, 0.32), smoothstep(0.0, 420.0, out_)) * (0.82 + 0.36 * u.y);
            side_ = mix(side_, sea, wet);
            float surf = smoothstep(26.0, 12.0, abs(out_ - 14.0)) + 0.7 * smoothstep(9.0, 3.0, abs(out_ - 52.0 - 16.0 * (u.z - 0.5))) * step(0.42, t.z);
            side_ = mix(side_, vec3(0.90, 0.93, 0.93), clamp(surf, 0.0, 1.0) * here * step(0.0, out_) * 0.85);
            veil = mix(1.0, mix(0.60, 0.16, wet), max(wet, beach) * (1.0 - in_));
            // (seen from high up it is darker than the sky it mirrors)
            gloss = wet * (1.0 - in_) * 0.22;
            c = mix(side_, c, in_);
            }
            flat_ = 1.0 - in_ * (1.0 - 0.8 * max(m.r, m.g));
            bump *= 1.0 - flat_;
            rock = c;
            turf = c;
            loose = c;
            green = 0.0;
        } else if (Cfg.x > 4.5) {
            // Paris: what the picture of the ground says
            vec2 q = wpos.xz / 1728.0 + 0.5;
            float in_ = step(0.0005, min(q.x, q.y)) * step(max(q.x, q.y), 0.9995);
            vec4 m = smoothstep(0.30, 0.70, texture2D(Map, q));
            vec2 j = abs(fract(wpos.xz / vec2(0.8, 0.5)) - 0.5);
            vec3 slab = mix(vec3(0.50, 0.49, 0.46), vec3(0.62, 0.60, 0.55), mid.y * 0.6 + fine.x * 0.4);
            slab *= 1.0 - 0.18 * smoothstep(0.46, 0.49, max(j.x, j.y)) * close;
            vec3 tar = mix(vec3(0.22, 0.22, 0.23), vec3(0.32, 0.32, 0.32), mid.x * 0.6 + 0.4 * fine.y) * (0.92 + 0.16 * grit.z);
            // pale sand of the alleys, darker where it is damp
            vec3 sand = mix(vec3(0.68, 0.59, 0.44), vec3(0.82, 0.74, 0.59), mid.x * 0.6 + big.y * 0.4) * (0.90 + 0.14 * grit.y);
            vec3 lawn = mix(vec3(0.17, 0.30, 0.08), vec3(0.36, 0.44, 0.15), clamp(big.x * 0.8 + mid.z * 0.7 - 0.30, 0.0, 1.0));
            lawn = mix(lawn, vec3(0.50, 0.44, 0.25), smoothstep(0.62, 0.82, mid.w) * 0.35);
            c = slab;
            c = mix(c, sand, m.b);
            c = mix(c, lawn * (0.78 + 0.34 * fine.z) * (0.84 + 0.32 * grit.x), m.a);
            c = mix(c, tar, m.r);
            // the bed of the river
            c = mix(c, vec3(0.10, 0.13, 0.10) * (0.8 + 0.4 * fine.x), smoothstep(-7.0, -7.6, wpos.y));
            // beyond the map: woods and parks, roofs, the river
            // (only there, and a little inside its rim)
            if (max(abs(q.x - 0.5), abs(q.y - 0.5)) > 0.497 - d * 0.00001) {
            vec4 land = texture2D(Signs, wpos.xz / 12000.0 + 0.5);
            float roofs = smoothstep(1880.0, 2050.0, max(abs(wpos.x), abs(wpos.z)));
            vec2 w = wpos.xz + (big.xy - 0.5) * 60.0;
            vec4 t = nz(w * 0.0043);
            vec4 u = nz(w * 0.021);
            float near = clamp(2.0 - d / 2600.0, 0.0, 1.0);
            vec3 town = mix(vec3(0.42, 0.44, 0.47), vec3(0.68, 0.64, 0.56), smoothstep(0.35, 0.65, u.x) * (0.4 + 0.6 * near) + (1.0 - near) * 0.3);
            town = mix(town, vec3(0.26, 0.29, 0.20), smoothstep(0.55, 0.75, t.y) * 0.5 + smoothstep(0.62, 0.75, u.y) * 0.4 * near);
            vec3 side_ = mix(town, vec3(0.38, 0.38, 0.37), 1.0 - roofs);
            side_ = mix(side_, mix(vec3(0.13, 0.20, 0.08), vec3(0.24, 0.31, 0.13), t.x), smoothstep(0.35, 0.65, land.g));
            float wet = smoothstep(0.35, 0.65, land.b);
            side_ = mix(side_, vec3(0.12, 0.19, 0.17), wet);
            gloss = wet * (1.0 - in_) * 0.8;
            c = mix(side_, c, in_);
            }
            flat_ = 1.0 - in_ * (1.0 - 0.8 * max(m.r, m.g));
            bump *= 1.0 - flat_;
            rock = c;
            turf = c;
            loose = c;
            green = 0.0;
        } else {
            // a city in a dry land: yards, streets, hills with brush
            rock = mix(vec3(0.50, 0.44, 0.33), vec3(0.40, 0.36, 0.26), mid.x);
            turf = mix(vec3(0.27, 0.34, 0.14), vec3(0.50, 0.46, 0.27), clamp(big.x * 0.7 + mid.z * 0.7 - 0.30, 0.0, 1.0));
            loose = vec3(0.30, 0.30, 0.31);
            green = 1.0;
            vec2 q = abs(wpos.xz);
            float far = smoothstep(704.0, 780.0, max(q.x, q.y));
            if (far > 0.0) {
                // roofs and trees run together in the distance
                vec4 t = nz(wpos.xz * 0.0031 + big.yz * 0.4);
                float near = clamp(1.6 - d / 1100.0, 0.0, 1.0);
                vec3 town = mix(vec3(0.24, 0.30, 0.17), vec3(0.58, 0.53, 0.46), 0.25 + 0.45 * smoothstep(0.3, 0.7, t.x) + near * (mid.y - 0.5) * 1.2);
                vec3 brush = mix(vec3(0.25, 0.27, 0.17), vec3(0.47, 0.41, 0.30), clamp(0.2 + 0.7 * t.y + 1.2 * (1.0 - N.y) + near * (mid.x - 0.5), 0.0, 1.0));
                vec3 land = mix(brush, town, smoothstep(0.02, 0.25, grass));
                rock = mix(rock, land, far);
                turf = mix(turf, land, far);
                flat_ = far * (1.0 - near);
            }
        }
        bump *= 1.0 - flat_;
        if (Cfg.x < 4.5) c = mix(rock, turf * mix((0.74 + 0.5 * fine.z) * (0.86 + 0.28 * grit.x), 1.0, flat_), green * smoothstep(0.05, 0.4, grass));
        // gravel, sand and mud that people and water leave
        if (Cfg.x < 4.5) c = mix(c, loose * (0.80 + 0.28 * fine.z + 0.18 * (grit.y - 0.5)), smoothstep(0.35, 0.65, gravel + (mid.y - 0.5) * 0.35) * smoothstep(0.35, 0.6, up));
        if (Cfg.x > 3.5 && Cfg.x < 4.5) {
            vec2 q = wpos.xz / 512.0 + 0.5;
            if (min(q.x, q.y) > 0.002 && max(q.x, q.y) < 0.998) {
                vec4 m = smoothstep(0.30, 0.70, texture2D(Map, q));
                c = mix(vec3(0.55, 0.47, 0.34), vec3(0.44, 0.40, 0.26), mid.x);
                float dry = big.x * 0.35 + mid.z * 0.45 + nz(wpos.xz * 0.019).y * 0.30;
                // (`turf` in campus.rs has the same sums for the blades)
                vec3 lawn = mix(vec3(0.262, 0.318, 0.142), vec3(0.375, 0.365, 0.185), smoothstep(0.50, 0.98, dry));
                vec3 wild = mix(vec3(0.24, 0.29, 0.11), vec3(0.47, 0.41, 0.24), smoothstep(0.30, 0.62, dry));
                c = mix(c, wild, 0.80 * smoothstep(0.40, 0.58, mid.w * 0.55 + big.z * 0.45));
                c *= 0.80 + 0.30 * fine.z;
                float blades = 1.0;
                if (d < 34.0 && m.r + m.g < 0.99) {
                    // every blade of it, as long as they can be told apart
                    float s = texture2D(Signs, vec2(wpos.x * 0.83 + wpos.z * 0.24, wpos.z * 0.83 - wpos.x * 0.24) * 0.46).g;
                    blades = mix(1.0, 0.36 + 1.42 * s, clamp(1.7 - d / 20.0, 0.0, 1.0));
                }
                c = mix(c, c * blades, 0.6);
                // worn through to the earth in places, and a few dry leaves
                lawn = mix(lawn, vec3(0.42, 0.33, 0.20), smoothstep(0.66, 0.72, mid.y * 0.6 + big.y * 0.4));
                if (d < 8.0 && m.a > 0.5) {
                    vec2 cell = wpos.xz * 3.1;
                    vec2 i = mod(floor(cell), 61.0);
                    vec4 h = fract(vec4(0.754, 0.569, 0.439, 0.327) * (i.x * 7.13 + i.y * 3.71 + i.x * i.y * 0.37));
                    vec2 q = fract(cell) - 0.5 + (h.yz - 0.5) * 0.6;
                    float leaf = step(length(q * vec2(1.0, 1.9)), 0.11) * step(0.60, h.x) * clamp(2.0 - d / 4.0, 0.0, 1.0);
                    lawn = mix(lawn, mix(vec3(0.44, 0.28, 0.13), vec3(0.62, 0.50, 0.30), h.w), leaf);
                }
                c = mix(c, lawn * (0.78 + 0.34 * fine.z) * (0.84 + 0.32 * grit.x) * blades, m.a);
                // clay at the diamonds, plain earth around the lawn
                vec3 clay = mix(vec3(0.62, 0.42, 0.29), vec3(0.70, 0.52, 0.38), mid.x);
                if (wpos.x > 60.0 && wpos.z < 62.0) clay = mix(vec3(0.40, 0.33, 0.20), vec3(0.50, 0.42, 0.27), mid.x);
                c = mix(c, clay * (0.88 + 0.2 * grit.y), m.b);
                vec3 slab = mix(vec3(0.56, 0.52, 0.46), vec3(0.65, 0.61, 0.54), mid.y) * (0.90 + 0.14 * fine.x);
                vec2 j = abs(fract(vec2(dot(wpos.xz, vec2(0.887, 0.4617)), dot(wpos.xz, vec2(-0.4617, 0.887))) / 1.5) - 0.5);
                slab *= 1.0 - 0.26 * smoothstep(0.478, 0.492, max(j.x, j.y)) * close;
                c = mix(c, slab, m.g);
                vec3 tar = mix(vec3(0.21, 0.21, 0.22), vec3(0.31, 0.31, 0.31), mid.x * 0.7 + 0.3 * fine.y) * (0.92 + 0.16 * grit.z);
                // cracks, sealed with fresh tar
                if (m.r > 0.0) tar *= 1.0 - 0.16 * (1.0 - smoothstep(0.003, 0.010, abs(nz(wpos.xz * 0.021).z - 0.5))) * close;
                c = mix(c, tar, m.r);
                bump *= 1.0 - 0.75 * max(m.r, m.g);
                vec2 f = wpos.xz - vec2(-41.0, -83.7);
                f = vec2(dot(f, vec2(0.8870, 0.4617)), dot(f, vec2(0.4617, -0.8870)));
                float round = length(vec2(f.x, max(abs(f.y) - 48.0, 0.0)));
                if (round < 41.0) {
                    float w = 0.03 + d * 0.0011;
                    vec3 lane = mix(vec3(0.66, 0.57, 0.45), vec3(0.75, 0.67, 0.55), mid.x) * (0.90 + 0.18 * fine.y);
                    vec3 g = mix(vec3(0.118, 0.162, 0.076), vec3(0.140, 0.192, 0.090), step(0.5, fract(f.y / 9.144))) * (0.90 + 0.12 * fine.z + 0.10 * grit.x) * mix(1.0, blades, 0.5);
                    vec3 white = vec3(0.86, 0.87, 0.85);
                    vec2 a = abs(f);
                    // red run-ups behind both end lines
                    float red = f.y < -65.0 ? step(length(f - vec2(0.0, -64.0)), 15.6) : step(abs(f.y - 63.3), 0.70) * step(-25.0, f.x) * step(f.x, 20.0);
                    red = max(red, step(abs(f.x - 28.7), f.y > -8.0 ? 0.70 : 0.35) * step(-43.0, f.y) * step(f.y, 42.0));
                    g = mix(g, vec3(0.52, 0.17, 0.13) * (0.9 + 0.2 * fine.x), red);
                    if (a.x < 26.3 && a.y < 56.75) {
                        float edge = max(smoothstep(24.40 - w, 24.40, a.x), smoothstep(54.86 - w, 54.86, a.y));
                        if (a.y > 45.72) {
                            g = vec3(0.045, 0.045, 0.05) * (0.8 + 0.4 * fine.z);
                            // the south end reads from the other side
                            float s = sign(f.y);
                            vec2 t = vec2(f.x * s, (a.y - 50.29) * 1.0);
                            vec2 u = vec2(s > 0.0 ? 256.0 : 768.0, 992.0) + vec2(t.x, -t.y) * 10.6;
                            float on = step(abs(t.x), 23.0) * step(abs(t.y), 2.95);
                            g = mix(g, vec3(0.86, 0.60, 0.12), on * smoothstep(0.35, 0.65, texture2D(Signs, u / 1024.0).r));
                        } else {
                            // a line every five yards, short ones in between
                            float l = abs(fract(f.y / 4.572 + 0.5) - 0.5) * 4.572;
                            float line = 1.0 - smoothstep(0.05, 0.05 + w, l);
                            float s = abs(fract(f.y / 0.9144 + 0.5) - 0.5) * 0.9144;
                            float dash = (1.0 - smoothstep(0.05, 0.05 + w, s)) * max(step(abs(a.x - 8.13), 0.31), step(23.7, a.x));
                            g = mix(g, white, max(line * 0.92, dash * clamp(1.4 - d / 90.0, 0.0, 0.9)));
                        }
                        g = mix(g, white, max(edge, 1.0 - smoothstep(0.05, 0.05 + w, abs(a.y - 45.72))));
                    }
                    // lines of other games: a gold one around the border, a box in
                    // gold, a pitch in light blue
                    float thin = 0.05 + w * 0.5;
                    float gold = 1.0 - smoothstep(thin, thin + w, abs(max(a.x - 26.37, a.y - 56.82)));
                    gold = max(gold, (1.0 - smoothstep(0.05, 0.05 + w, abs(max(a.x - 18.0, 36.0 - a.y)))) * step(a.y, 54.86));
                    float blue = 1.0 - smoothstep(0.05, 0.05 + w, abs(max(a.x - 27.3, a.y - 50.0)));
                    blue = max(blue, (1.0 - smoothstep(0.05, 0.05 + w, abs(max(a.x - 9.2, 44.5 - a.y)))) * step(a.y, 50.0));
                    g = mix(g, vec3(0.20, 0.50, 0.66), blue * 0.9);
                    g = mix(g, vec3(0.80, 0.52, 0.12), gold * 0.9);
                    // pits of sand in a curb
                    vec2 pit = abs(vec2(f.x - 28.9, a.y - 48.0));
                    float curb = max(pit.x - 1.25, pit.y - 3.75);
                    vec3 sand = mix(vec3(0.55, 0.48, 0.38), vec3(0.68, 0.61, 0.50), mid.y) * (0.84 + 0.3 * grit.x);
                    if (curb < 0.25) g = curb < 0.0 ? sand : slab;
                    c = mix(g, lane, smoothstep(31.0 - w, 31.0 + w, round));
                    c = mix(c, vec3(0.62, 0.61, 0.57), (1.0 - smoothstep(0.08, 0.08 + w, abs(round - 31.0))));
                    c = mix(c, mix(lawn, vec3(0.50, 0.44, 0.31), 0.5) * (0.8 + 0.3 * fine.z), smoothstep(39.2, 40.2, round + mid.y * 0.6));
                    bump *= 0.45;
                }
            }
        }
        if (Cfg.x > 0.5 && Cfg.x < 1.5 && wpos.y < 1.2) {
            // wet stones, then the platform of rock and weed under water
            c = mix(c, c * 0.60, smoothstep(1.2, 0.2, wpos.y));
            c = mix(c, mix(vec3(0.16, 0.18, 0.12), vec3(0.50, 0.49, 0.40), mid.x), smoothstep(-0.4, -1.8, wpos.y));
        }
    } else if (mat < 1.5) {
        vec2 b = blocks(Cfg.x > 4.5 ? uv * 0.55 : uv, vec2(0.62, 0.31), d);
        c = mix(vec3(0.46, 0.44, 0.41), vec3(0.76, 0.71, 0.63), b.x * 0.75 + 0.25 * fine.w);
        c = mix(c, vec3(0.34, 0.33, 0.30), smoothstep(0.55, 0.85, nz(vec2(uv.x * 0.045, uv.y * 0.008)).x) * 0.45);
        if (Cfg.x > 4.5) c = mix(vec3(0.60, 0.56, 0.48), vec3(0.74, 0.69, 0.59), b.x * 0.6 + 0.4 * fine.w) * (1.0 - 0.35 * smoothstep(0.5, 0.8, nz(vec2(uv.x * 0.05, uv.y * 0.012)).x));
        c = mix(c, c * (Cfg.x > 4.5 ? 0.70 : 0.42), b.y);
        c *= 0.80 + 0.36 * fine.z;
        bump *= 0.55;
        bump.y -= b.y * 0.25;
    } else if (mat < 2.5) {
        float y = wpos.y + (nz(wpos.xz * 0.013).x - 0.5) * 5.0;
        float b2 = nz(vec2(0.57, y * 0.051)).y;
        c = mix(vec3(0.80, 0.47, 0.34), vec3(0.93, 0.62, 0.46), smoothstep(0.22, 0.74, b2));
        c *= 0.86 + 0.20 * fine.w + 0.10 * nz(vec2(0.83, y * 0.29)).z;
        // the wall behind columns and frames lies in their shade
        c *= 1.0 - 0.42 * uv.y;
        bump *= 0.34;
    } else if (mat < 3.5) {
        c = unpack(uv.x) * (0.90 + 0.18 * fine.z);
        gloss = uv.y;
        // flat roofs gather dust and streaks
        if (Cfg.x > 3.5 && N.y > 0.9) c *= 0.90 + 0.13 * mid.y + 0.10 * (big.w - 0.5);
        // lanterns
        if (gloss > 1.5) { glow = Cfg.y; gloss = 0.0; }
        // panes of the clubhouse: rooms with lamps on, not all as bright
        else if (Cfg.x > 6.5 && gloss > 0.95) {
            vec2 room = floor(vec2(dot(wpos.xz, vec2(0.865, 0.501)), dot(wpos.xz, vec2(-0.501, 0.865))) / 3.7);
            glow = Cfg.y * (0.46 + 0.34 * nz(room * vec2(0.173, 0.311)).x + 0.16 * mid.y);
            gloss = 0.85;
        }
        bump *= 0.10;
    } else if (mat < 4.5) {
        // plaster, brick or flint, with rows of windows
        c = unpack(uv.x) * (0.86 + 0.26 * fine.z);
        float a = dot(wpos.xz, normalize(vec2(-N.z, N.x) + 1e-4));
        vec2 w = vec2(fract(a / 2.7) * 2.7 - 1.35, fract(uv.y / 2.9) * 2.9 - 1.55);
        float open = step(abs(w.x), 0.48) * step(abs(w.y), 0.72) * step(0.3, uv.y) * step(A.y, 0.4);
        float frame = step(abs(w.x), 0.62) * step(abs(w.y), 0.86) * step(0.3, uv.y) * step(A.y, 0.4) - open;
        float who = nz(vec2(floor(a / 2.7) * 0.113, floor(uv.y / 2.9) * 0.271) + floor(wpos.xz * 0.02) * 0.07).x;
        float fade = clamp(1.4 - d / 420.0, 0.35, 1.0);
        c = mix(c, vec3(0.90, 0.88, 0.84), frame * 0.7 * fade);
        c = mix(c, vec3(0.10, 0.13, 0.17), open * fade);
        glow = open * step(0.56, who) * Cfg.y;
        bump *= 0.2;
    } else if (mat < 5.5) {
        // glacier water over stones
        vec2 fl = vec2(uv.x * 0.09 - Cfg.z * 0.13, uv.y * 0.35);
        float foam = smoothstep(0.52, 0.86, nz(fl).x * 0.6 + nz(fl * 2.7).y * 0.5);
        c = mix(vec3(0.21, 0.35, 0.33), vec3(0.44, 0.52, 0.47), abs(uv.y));
        if (Cfg.x > 4.5) { c = Cfg.x > 5.5 ? mix(vec3(0.12, 0.56, 0.70), vec3(0.24, 0.70, 0.80), fine.x) : mix(vec3(0.13, 0.22, 0.20), vec3(0.20, 0.30, 0.26), fine.x); foam *= Cfg.x > 5.5 ? 0.0 : 0.15; }
        c = mix(c, vec3(0.88, 0.93, 0.94), foam * 0.55);
        bump = (vec3(nz(fl * 1.9).x, 0.5, nz(fl * 1.9 + 0.4).y) - 0.5) * 0.7;
        gloss = 0.8;
    } else if (mat > 14.5) {
        // wrought iron under many coats of paint
        c = vec3(0.45, 0.345, 0.245) * (0.80 + 0.30 * fine.w);
        c = mix(c, vec3(0.28, 0.21, 0.15), smoothstep(0.60, 0.85, mid.y) * 0.35);
        if (uv.y > 9.5) {
            // two flanges with crossed bars between them
            float y = abs(uv.y - 10.5) * 2.0;
            vec2 z = abs(fract(vec2(uv.x + uv.y, uv.x - uv.y)) - 0.5);
            float hole = step(y, 0.62) * step(max(z.x, z.y), 0.34);
            if (hole > 0.5 && d < 110.0) discard;
            c *= 1.0 - 0.22 * step(y, 0.62) * step(110.0, d);
        } else if (uv.y > 0.4) {
            // a cast band under the floors, panel by panel
            float a = fract((wpos.x + wpos.z) / 1.9) - 0.5;
            c *= 1.0 - 0.35 * smoothstep(0.42, 0.47, abs(a)) - 0.25 * step(abs(length(vec2(a * 1.9, fract(wpos.y / 1.8) - 0.5)) - 0.38), 0.05);
        }
        gloss = 0.12;
        bump *= 0.10;
    } else if (mat > 12.5 && Cfg.x > 5.5) {
        // fronts of Santa Monica: stucco, boards, glass
        float code = floor(uv.x + 0.5);
        float eave = floor(code / 64.0) * 0.5;
        float style = floor(mod(code, 64.0) / 8.0);
        float tone = mod(code, 8.0);
        float a = dot(wpos.xz, normalize(vec2(-N.z, N.x) + 1e-4));
        float fade = clamp(1.5 - d / 420.0, 0.30, 1.0);
        float y = uv.y;
        // white, cream, sand, grey, sage, tan, pale blue, warm clay
        vec3 coat = tone < 1.5 ? vec3(0.78, 0.74, 0.66) : tone < 2.5 ? vec3(0.76, 0.66, 0.50) : tone < 3.5 ? vec3(0.62, 0.59, 0.54) : tone < 4.5 ? vec3(0.55, 0.58, 0.45) : tone < 5.5 ? vec3(0.62, 0.49, 0.35) : tone < 6.5 ? vec3(0.53, 0.60, 0.63) : vec3(0.72, 0.52, 0.39);
        float open = 0.0;
        float frame = 0.0;
        float shade = 0.0;
        // shade of the lintel on the glass, light on the sill
        float lid = 0.0;
        float sill = 0.0;
        float who = 0.5;
        vec3 pane = vec3(0.10, 0.13, 0.16);
        if (style < 0.5 || (style > 1.5 && style < 2.5)) {
            // small houses: a window here and there, a door, a garage
            float bay = 3.7 + 0.2 * tone;
            float cell = floor(a / bay);
            float x = fract(a / bay) * bay - bay * 0.5;
            vec4 h = nz(vec2(cell * 0.137 + 0.02 * tone, floor(y / 2.9) * 0.29 + floor(dot(wpos.xz, vec2(0.031, 0.047))) * 0.13));
            who = h.x;
            c = coat * (0.90 + 0.16 * fine.z);
            // boards on some of them
            c *= 1.0 - 0.13 * step(0.86, fract(y / 0.19)) * step(0.5, fract(tone * 0.377)) * clamp(1.4 - d / 45.0, 0.0, 1.0);
            float wide = 0.45 + 0.75 * h.y;
            float up = fract(y / 2.9) * 2.9;
            float has = step(0.36, h.z) * step(0.0, y) * step(y, eave - 0.35);
            if (style > 1.5) {
                float door = step(abs(x), 1.3) * step(y, 2.1) * step(0.45, h.z);
                c = mix(c, vec3(0.80, 0.79, 0.75) * (0.88 + 0.12 * step(0.12, fract(y / 0.52))), door * fade);
                has = 0.0;
            }
            open = step(abs(x), wide) * step(0.95, up) * step(up, 2.10) * has * (1.0 - step(abs(x), 0.03));
            frame = step(abs(x), wide + 0.09) * step(0.86, up) * step(up, 2.19) * has - open;
            lid = step(1.86, up);
            sill = step(abs(x), wide + 0.16) * step(abs(up - 0.83), 0.06) * has;
            c = mix(c, mix(vec3(0.36, 0.20, 0.14), vec3(0.18, 0.26, 0.30), step(0.5, h.w)), step(abs(x), 0.48) * step(y, 2.1) * step(0.0, y) * step(h.z, 0.17) * fade);
        } else if (style < 1.5) {
            // flats: two or three floors, wide windows, balconies
            float n = max(floor(eave / 2.9 + 0.5), 1.0);
            float sh = max(eave / n, 2.4);
            float f = floor(y / sh);
            float h = y - f * sh;
            float bay = 4.2 + 0.25 * mod(tone, 4.0);
            float x = fract(a / bay) * bay - bay * 0.5;
            vec4 r = nz(vec2(floor(a / bay) * 0.137, f * 0.271 + 0.05 * tone));
            who = r.x;
            c = mix(coat, vec3(0.82, 0.80, 0.76), 0.25) * (0.90 + 0.14 * fine.z);
            float balc = step(0.62, nz(vec2(floor(a / bay) * 0.137, 0.05 * tone)).z) * step(0.5, f);
            float in_ = step(0.0, y) * step(y, eave - 0.25);
            open = step(abs(x), mix(0.95, 1.5, balc)) * step(mix(0.95, 0.05, balc), h) * step(h, 2.2) * in_ * (1.0 - step(abs(x), 0.03));
            frame = step(abs(x), 1.05) * step(0.85, h) * step(h, 2.3) * in_ * (1.0 - balc) - open;
            lid = step(1.90, h);
            sill = step(abs(x), 1.15) * step(abs(h - 0.83), 0.06) * in_ * (1.0 - balc);
            c = mix(c, c * 0.55, balc * step(abs(x), 1.75) * step(h, 2.4) * (1.0 - open) * in_);
            float rail = balc * step(abs(x), 1.75) * step(h, 1.0) * in_;
            c = mix(c, vec3(0.30, 0.30, 0.31), rail * mix(0.5, step(0.6, fract(a * 7.0)), clamp(1.3 - d / 30.0, 0.0, 1.0)));
            open *= 1.0 - rail * 0.6;
            shade = step(abs(h - sh + 0.06), 0.05) * step(f, n - 1.5) * 0.4;
        } else if (style < 3.5) {
            // halls of the college, each with a front of its own
            float n = max(floor(eave / 4.3 + 0.5), 1.0);
            float sh = max(eave / n, 3.0);
            float f = floor(y / sh);
            float h = y - f * sh;
            float in_ = step(0.0, y) * step(y, eave - 0.6);
            c = tone < 0.5 ? vec3(0.84, 0.82, 0.77) : tone < 1.5 ? vec3(0.72, 0.62, 0.48) : tone < 2.5 ? vec3(0.62, 0.61, 0.58) : tone < 3.5 ? vec3(0.60, 0.44, 0.34) : tone < 4.5 ? vec3(0.76, 0.75, 0.71) : vec3(0.70, 0.68, 0.60);
            c *= 0.94 + 0.09 * fine.z;
            float wall = step(nz(vec2(floor(a / 12.0) * 0.193, f * 0.17 + 0.1 * tone)).x, 0.40);
            who = nz(vec2(floor(a / 4.5) * 0.113, f * 0.271)).x;
            if (tone < 1.5 || tone > 3.5) {
                // plaster with bands of windows
                float x = fract(a / 1.5) * 1.5 - 0.75;
                open = step(1.0, h) * step(h, sh - 0.9) * step(0.05, 0.75 - abs(x)) * in_ * (1.0 - wall);
                float slim = step(abs(abs(x) - 0.75), 0.07) * step(0.8, h) * step(h, sh - 0.7) * (1.0 - wall);
                c *= 1.0 - 0.18 * slim;
                lid = step(sh - 1.20, h);
                sill = step(abs(h - 0.94), 0.07) * in_ * (1.0 - wall);
                c *= 1.0 - 0.14 * step(sh - 0.10, h) - 0.10 * step(0.985, fract(a / 6.0)) * close;
            } else if (tone < 2.5) {
                // bare concrete: marks of the boards, deep windows two by two
                float x = abs(fract(a / 6.0) * 6.0 - 3.0);
                open = step(abs(x - 1.15), 0.85) * step(0.9, h) * step(h, 2.9) * in_;
                lid = max(step(2.50, h), step(1.86, x));
                sill = step(abs(x - 1.15), 0.95) * step(abs(h - 0.82), 0.09) * in_;
                c *= 1.0 - 0.10 * step(0.93, fract(y / 0.61)) * clamp(1.5 - d / 60.0, 0.0, 1.0);
                c *= 1.0 - 0.45 * step(length(vec2(abs(fract(a / 1.5) - 0.5) * 1.5, abs(fract(y / 1.22) - 0.5) * 1.22)), 0.035) * step(d, 40.0) * (1.0 - open);
            } else {
                // clay tiles in rows, tall windows
                float x = abs(fract(a / 4.4) * 4.4 - 2.2);
                open = step(x, 0.80) * step(0.55, h) * step(h, sh - 0.75) * in_ * step(0.03, x);
                frame = step(x, 0.90) * step(0.45, h) * step(h, sh - 0.65) * in_ - open;
                lid = step(sh - 1.10, h);
                vec2 q = vec2(a / 0.60 + 0.5 * mod(floor(y / 0.30), 2.0), y / 0.30);
                float near = clamp(1.5 - d / 50.0, 0.0, 1.0);
                c *= mix(1.0, 0.86 + 0.26 * nz(floor(q) * vec2(0.173, 0.219)).x, max(near, 0.3));
                c *= 1.0 - 0.25 * max(step(0.97, fract(q.x)), step(0.94, fract(q.y))) * near;
            }
        } else if (style < 4.5) {
            // no windows: gymnasium, theatre, stores
            c = (tone < 0.5 ? vec3(0.80, 0.77, 0.70) : tone < 1.5 ? vec3(0.66, 0.60, 0.51) : vec3(0.56, 0.58, 0.58)) * (0.94 + 0.10 * fine.z);
            c *= 1.0 - 0.16 * step(0.988, fract(a / 5.5)) * clamp(1.5 - d / 90.0, 0.0, 1.0);
            c *= 1.0 - 0.14 * step(0.975, fract(y / 3.6)) * clamp(1.5 - d / 90.0, 0.0, 1.0);
            float x = abs(fract(a / 16.5) * 16.5 - 8.0);
            open = step(x, 1.7) * step(0.0, y) * step(y, 2.4) * (1.0 - step(abs(x - 0.85), 0.05));
        } else if (style < 5.5) {
            // the curved house: glass behind a dense row of white fins
            float h = fract(y / 4.4) * 4.4;
            float k = clamp(1.6 - d / 70.0, 0.0, 1.0);
            float fin = mix(0.50, smoothstep(0.30, 0.36, abs(fract(a / 0.62) - 0.5)), k);
            float band = step(3.75, h) + step(eave - 0.8, y);
            c = mix(vec3(0.17, 0.21, 0.24), vec3(0.90, 0.89, 0.86), clamp(max(fin, band), 0.0, 1.0));
            open = (1.0 - clamp(max(fin, band), 0.0, 1.0)) * 0.7;
            who = nz(vec2(floor(a / 5.0) * 0.113, floor(y / 4.4) * 0.27)).x;
            pane = vec3(0.13, 0.18, 0.21);
        } else if (style > 6.5) {
            // library and science: glass from floor to floor in a grid of metal
            float n = max(floor(eave / 4.4 + 0.5), 1.0);
            float sh = max(eave / n, 3.0);
            float f = floor(y / sh);
            float h = y - f * sh;
            float x = abs(fract(a / 1.6) - 0.5) * 1.6;
            float solid = step(0.74, nz(vec2(floor(a / 9.6) * 0.193, 0.13 * tone)).x);
            vec3 clad = tone < 0.5 ? vec3(0.80, 0.79, 0.75) : tone < 1.5 ? vec3(0.50, 0.53, 0.54) : vec3(0.70, 0.60, 0.46);
            c = clad * (0.93 + 0.10 * fine.z) * (1.0 - 0.14 * max(step(0.985, fract(a / 2.4)), step(0.97, fract(y / 1.1))) * close);
            float in_ = step(0.0, y) * step(y, eave - 0.5) * (1.0 - solid);
            open = step(x, 0.765) * step(0.45, h) * step(h, sh - 0.35) * in_ * (1.0 - step(abs(h - 2.55), 0.035));
            c = mix(c, vec3(0.34, 0.36, 0.37), in_ * (1.0 - open) * step(0.40, h) * step(h, sh - 0.30));
            lid = step(sh - 0.75, h);
            who = nz(vec2(floor(a / 1.6) * 0.113, f * 0.271)).x;
            pane = mix(vec3(0.085, 0.135, 0.150), vec3(0.17, 0.24, 0.26), who) * (0.85 + 0.30 * smoothstep(0.0, eave, y));
            who *= 0.80;
        } else {
            // shops: glass at the street, stucco and a few windows above
            float x = fract(a / 5.2) * 5.2 - 2.6;
            vec4 r = nz(vec2(floor(a / 5.2) * 0.137 + 0.03 * tone, 0.41));
            who = r.x;
            c = coat * (0.90 + 0.14 * fine.z);
            float glass = step(abs(x), 2.2) * step(0.45, y) * step(y, 2.75) * step(0.30, r.y);
            open = glass * (1.0 - step(abs(abs(x) - 0.75), 0.04));
            frame = step(abs(x), 2.3) * step(0.35, y) * step(y, 2.85) * step(0.30, r.y) - open;
            lid = step(2.45, y) * step(y, 2.8);
            // an awning in a plain colour
            vec3 cloth = r.z > 0.6 ? vec3(0.20, 0.32, 0.30) : r.z > 0.5 ? vec3(0.52, 0.22, 0.18) : vec3(0.26, 0.30, 0.38);
            c = mix(c, cloth, step(abs(x), 2.4) * step(2.85, y) * step(y, 3.45) * step(0.48, r.w) * step(3.9, eave) * fade);
            float h = fract((y - 3.8) / 3.1) * 3.1;
            open += step(abs(x), 1.1) * step(0.9, h) * step(h, 2.2) * step(4.0, y) * step(y, eave - 0.6);
        }
        c = mix(c, vec3(0.88, 0.87, 0.84), clamp(frame, 0.0, 1.0) * 0.7 * fade);
        c *= 1.0 - 0.45 * shade * fade;
        c = mix(c, c * 1.12 + 0.02, sill * fade);
        pane *= 1.0 - 0.60 * lid;
        // rain leaves streaks, sun bleaches, splashes and dust climb the foot
        vec4 rain = nz(vec2(a * 0.052, y * 0.0075 + 0.1 * tone));
        float clean = 1.0 - clamp(open, 0.0, 1.0);
        c *= 1.0 - clean * 0.13 * smoothstep(0.52, 0.80, rain.x * 0.7 + rain.w * 0.3) * smoothstep(-0.5, eave, y);
        c = mix(c, c * vec3(1.08, 1.05, 0.98), clean * smoothstep(0.50, 0.75, mid.y));
        c = mix(c, c * vec3(0.90, 0.88, 0.84), clean * smoothstep(0.50, 0.80, fine.x * 0.4 + mid.z * 0.6) * 0.7);
        c = mix(c, vec3(0.42, 0.35, 0.26), clean * 0.45 * smoothstep(0.25 + 0.75 * rain.y, 0.0, y));
        // hairlines in the plaster
        c *= 1.0 - 0.14 * clean * close * step(style, 2.5) * (1.0 - smoothstep(0.004, 0.012, abs(nz(vec2(a, y) * 0.031 + 0.07 * tone).z - 0.5)));
        c = mix(c, mix(pane, vec3(0.50, 0.48, 0.44) * (1.0 - 0.5 * lid), step(0.66, who) * 0.6), clamp(open, 0.0, 1.0) * fade);
        glow = clamp(open, 0.0, 1.0) * step(0.60, who) * Cfg.y * 0.85;
        gloss = clamp(open, 0.0, 1.0) * 0.6 * step(d, 300.0);
        bump *= 0.12;
    } else if (mat > 12.5) {
        // fronts and roofs of Paris
        float code = floor(uv.x + 0.5);
        float eave = floor(code / 64.0) * 0.5;
        float style = floor(mod(code, 64.0) / 8.0);
        float tone = mod(code, 8.0);
        float a = dot(wpos.xz, normalize(vec2(-N.z, N.x) + 1e-4));
        float fade = clamp(1.5 - d / 420.0, 0.30, 1.0);
        float y = uv.y;
        if (mat > 13.5) {
            // zinc, slate or gravel
            vec3 zinc = mix(vec3(0.44, 0.49, 0.54), vec3(0.58, 0.62, 0.66), tone / 7.0);
            c = zinc * (0.84 + 0.22 * fine.w + 0.10 * mid.x);
            if (y < 49.0) {
                // the steep part with its windows
                if (mod(tone, 3.0) > 0.5) c = vec3(0.24, 0.27, 0.32) * (0.80 + 0.3 * fine.w) * (0.90 + 0.10 * step(0.3, fract(y * 5.0)));
                if (style < 0.5) {
                    float x = fract(a / 2.9) * 2.9 - 1.45;
                    float box_ = step(abs(x), 0.78) * step(0.30, y) * step(y, 2.75);
                    float pane = step(abs(x), 0.46) * step(0.55, y) * step(y, 2.25) * (1.0 - step(abs(x), 0.035));
                    c = mix(c, vec3(0.74, 0.71, 0.65), box_ * 0.9 * fade);
                    c = mix(c, vec3(0.09, 0.11, 0.14), pane * fade);
                    float who = nz(vec2(floor(a / 2.9) * 0.113, 0.37) + floor(wpos.xz * 0.02) * 0.07).x;
                    glow = pane * step(0.62, who) * Cfg.y;
                    gloss = pane * 0.5 * step(d, 300.0);
                } else {
                    gloss = 0.1;
                }
            } else {
                if (style > 0.5 && style < 2.5) c = mix(vec3(0.46, 0.45, 0.42), vec3(0.62, 0.60, 0.56), mid.y * 0.5 + tone * 0.07) * (0.84 + 0.26 * fine.z);
                // standing seams, and on the blocks far off the yards between
                float seam = smoothstep(0.44, 0.48, abs(fract(dot(wpos.xz, vec2(0.83, 0.55)) / 0.62) - 0.5));
                c *= 1.0 - 0.20 * seam * clamp(1.2 - d / 70.0, 0.0, 1.0);
                if (y > 55.0 && style < 0.5) {
                    vec4 t = nz(wpos.xz * 0.017);
                    c = mix(c, vec3(0.70, 0.65, 0.56), smoothstep(0.55, 0.62, t.y) * 0.7);
                    c = mix(c, vec3(0.20, 0.20, 0.19), smoothstep(0.60, 0.66, t.x) * 0.8);
                }
                gloss = 0.08;
            }
            bump *= 0.12;
        } else {
            // cut stone from cream to grey
            vec3 stone = mix(vec3(0.74, 0.67, 0.54), vec3(0.86, 0.81, 0.70), fract(tone * 0.377));
            float open = 0.0;
            float frame = 0.0;
            float iron = 0.0;
            float shade = 0.0;
            float who = 0.0;
            vec3 pane = vec3(0.10, 0.12, 0.15);
            c = stone * (0.88 + 0.20 * fine.z);
            c *= 1.0 - 0.16 * smoothstep(0.50, 0.80, nz(vec2(a * 0.045, y * 0.010)).x);
            if (style < 0.5) {
                // Haussmann: a tall ground floor, storeys with balconies
                float n = max(floor((eave - 4.3) / 3.15 + 0.5), 1.0);
                float sh = (eave - 4.3) / n;
                float bay = 2.55 + 0.12 * tone;
                float f = floor((y - 4.3) / sh);
                float h = (y - 4.3) - f * sh;
                float x = fract(a / bay) * bay - bay * 0.5;
                who = nz(vec2(floor(a / bay) * 0.113, f * 0.271) + floor(wpos.xz * 0.02) * 0.07).x;
                if (f >= 0.0 && f < n) {
                    float top = min(sh - 0.55, 2.45);
                    open = step(abs(x), 0.52) * step(0.12, h) * step(h, top);
                    frame = step(abs(x), 0.70) * step(h, top + 0.18) - open;
                    open *= 1.0 - step(abs(x), 0.035) - step(abs(h - top * 0.72), 0.03) * step(0.035, abs(x));
                    // railings: across the front on the second and the last floor
                    float long_ = max(step(abs(f - 1.0), 0.1), step(abs(f - n + 1.0), 0.1)) * step(1.5, n);
                    float bars = mix(0.62, 0.35 + 0.65 * step(0.55, fract(a * 8.0)), clamp(1.4 - d / 26.0, 0.0, 1.0));
                    iron = step(h, 0.95) * max(long_, step(abs(x), 0.62)) * bars;
                    iron = max(iron, step(abs(h - 0.93), 0.035) * max(long_, step(abs(x), 0.62)));
                    // the slab under them, and its shade
                    c = mix(c, stone * 1.08, long_ * step(sh - 0.16, h));
                    shade = step(abs(h - sh + 0.30), 0.14) * max(step(abs(f), 0.1) * step(2.5, n), step(abs(f - n + 2.0), 0.1));
                } else if (f < 0.0) {
                    // shops, gates, plain stone with wide joints
                    float sb = 4.4;
                    float s = fract(a / sb) * sb - sb * 0.5;
                    float k = nz(vec2(floor(a / sb) * 0.217, 0.53) + floor(wpos.xz * 0.012) * 0.11).y;
                    who = k;
                    if (k > 0.50) {
                        vec3 wood = k > 0.72 ? vec3(0.10, 0.17, 0.14) : k > 0.64 ? vec3(0.30, 0.08, 0.08) : k > 0.57 ? vec3(0.10, 0.12, 0.20) : vec3(0.55, 0.50, 0.42);
                        c = mix(c, wood * (0.9 + 0.2 * fine.y), step(abs(s), 2.0) * step(y, 3.5) * (0.4 + 0.6 * fade));
                        open = step(abs(s), 1.80) * step(0.55, y) * step(y, 2.75) * (1.0 - step(abs(abs(s) - 0.6), 0.04));
                    } else {
                        open = step(abs(s), 0.65) * step(0.9, y) * step(y, 3.1);
                        float gate = step(k, 0.30) * step(abs(s), 1.15) * step(y, 3.2);
                        c = mix(c, vec3(0.16, 0.19, 0.17), gate * fade);
                        open *= 1.0 - gate;
                        c *= 1.0 - 0.14 * step(0.93, fract(y / 0.46)) * (1.0 - gate) * clamp(1.4 - d / 90.0, 0.0, 1.0);
                    }
                }
                // the cornice
                c = mix(c, stone * 1.12, step(eave - 0.42, y));
                shade = max(shade, step(abs(y - eave + 0.58), 0.16));
            } else if (style < 1.5) {
                // after the war: bands of windows, balconies, stone or concrete
                float n = max(floor(eave / 2.85 + 0.5), 1.0);
                float sh = eave / n;
                float h = fract(y / sh) * sh;
                float bay = 3.4 + 0.3 * mod(tone, 3.0);
                float x = fract(a / bay) * bay - bay * 0.5;
                who = nz(vec2(floor(a / bay) * 0.113, floor(y / sh) * 0.271) + floor(wpos.xz * 0.02) * 0.07).x;
                c = mix(stone, vec3(0.78, 0.77, 0.74), 0.3 + 0.1 * tone) * (0.88 + 0.18 * fine.z);
                float wide = mod(tone, 2.0) > 0.5 ? bay * 0.5 : bay * 0.34;
                open = step(abs(x), wide) * step(0.85, h) * step(h, sh - 0.35) * step(y, eave - 0.3) * (1.0 - step(abs(x), 0.04)) * step(0.0, y);
                c = mix(c, c * 0.72, step(h, 0.85) * step(2.5, mod(tone, 4.0)) * fade);
            } else if (style < 2.5) {
                float x = fract(a / 3.1) * 3.1 - 1.55;
                float h = fract(y / 3.0) * 3.0;
                who = nz(vec2(floor(a / 3.1) * 0.113, 0.7)).x;
                c = mix(stone, vec3(0.62, 0.55, 0.47), fract(tone * 0.61)) * (0.84 + 0.24 * fine.z);
                open = step(abs(x), 0.55) * step(0.9, h) * step(h, 2.2) * step(y, eave - 0.5) * step(0.25, who) * step(0.0, y);
                frame = step(abs(x), 0.66) * step(0.8, h) * step(h, 2.3) * step(y, eave - 0.4) * step(0.25, who) * step(0.0, y) - open;
            } else if (style < 3.5) {
                // great houses of the state: tall windows between pilasters
                float x = fract(a / 4.6) * 4.6 - 2.3;
                float r = y / eave;
                c = mix(vec3(0.80, 0.75, 0.64), vec3(0.88, 0.84, 0.75), mid.x) * (0.90 + 0.16 * fine.z);
                c *= 1.0 - 0.10 * step(0.95, fract(y / 0.62)) * clamp(1.3 - d / 90.0, 0.0, 1.0);
                open = step(abs(x), 0.95) * step(0.16, r) * step(r, 0.78) * (1.0 - step(abs(x), 0.05)) * (1.0 - step(0.94, fract(y / 1.6)));
                frame = step(abs(x), 1.12) * step(0.14, r) * step(r, 0.80) - open;
                shade = max(step(1.75, abs(x)) * step(abs(abs(x) - 1.80), 0.05) * step(r, 0.88), step(abs(r - 0.895), 0.010));
                who = 0.3 + 0.4 * nz(vec2(floor(a / 4.6) * 0.17, 0.3)).x;
            } else {
                // the museum by the river: glass and rust red
                float x = fract(a / 1.8);
                c = mix(vec3(0.42, 0.16, 0.12), vec3(0.50, 0.33, 0.20), step(0.5, nz(vec2(floor(a / 7.2) * 0.31, 0.1)).x)) * (0.85 + 0.25 * fine.z);
                open = step(0.10, x) * step(x, 0.90) * step(0.35, nz(vec2(floor(a / 7.2) * 0.17, floor(y / 6.0) * 0.23)).y) * step(1.0, y);
                who = 0.4;
            }
            c = mix(c, vec3(0.88, 0.86, 0.80), clamp(frame, 0.0, 1.0) * 0.6 * fade);
            c *= 1.0 - 0.45 * shade * fade;
            // curtains in some of them
            c = mix(c, mix(pane, vec3(0.50, 0.47, 0.42), step(0.66, who) * 0.6), open * fade);
            glow = open * step(0.57, who) * Cfg.y * 0.85;
            c = mix(c, vec3(0.06, 0.065, 0.07), iron * fade * 0.9);
            glow *= 1.0 - iron * 0.8;
            gloss = open * (1.0 - iron) * 0.6 * step(d, 260.0);
            bump *= 0.12;
        }
    } else if (mat > 9.5 && mat < 10.5) {
        // concrete cast between boards, streaked by rain, mossy where flat
        float pour = nz(vec2(floor(uv.x / 1.9) * 0.173, floor(uv.y * 0.5) * 0.311)).x;
        c = mix(vec3(0.45, 0.43, 0.39), vec3(0.66, 0.63, 0.56), big.w * 0.35 + fine.w * 0.3 + pour * 0.35);
        float board = abs(fract(uv.y * 3.6) - 0.5);
        c *= 1.0 - 0.10 * smoothstep(0.42, 0.5, board) * close;
        if (A.y < 0.5) {
            float run = nz(vec2(uv.x * 0.13, uv.y * 0.007)).w * 0.65 + nz(vec2(uv.x * 0.41, uv.y * 0.013)).z * 0.35;
            c = mix(c, vec3(0.20, 0.19, 0.17), smoothstep(0.50, 0.74, run) * 0.62);
            // rust from the steel inside
            c = mix(c, vec3(0.42, 0.24, 0.13), smoothstep(0.74, 0.86, fine.x * 0.5 + mid.y * 0.5) * 0.7);
        } else if (N.y > 0.0) {
            vec3 moss = mix(vec3(0.25, 0.27, 0.13), vec3(0.34, 0.27, 0.19), fine.y);
            float wet = smoothstep(0.45, 0.70, mid.x * 0.6 + fine.z * 0.4);
            c = mix(c * 0.80, moss, wet * mix(0.25, 0.75, smoothstep(0.55, 0.9, color.r)));
        }
        bump *= 0.38;
    } else if (mat > 10.5 && mat < 11.5) {
        // brick, much of it still under grey plaster
        vec2 b = blocks(uv, vec2(0.25, 0.083), d * 2.0);
        vec3 brick = mix(vec3(0.40, 0.23, 0.16), vec3(0.66, 0.44, 0.31), b.x * 0.6 + fine.w * 0.4);
        brick = mix(brick, vec3(0.55, 0.51, 0.45), b.y * 0.8);
        vec3 coat = mix(vec3(0.50, 0.47, 0.41), vec3(0.70, 0.66, 0.57), mid.w * 0.6 + fine.y * 0.4);
        c = mix(brick, coat, smoothstep(0.40, 0.47, nz(uv * 0.037 + 0.2).x * 0.7 + nz(uv * 0.17).y * 0.3));
        c = mix(c, vec3(0.20, 0.18, 0.16), smoothstep(0.54, 0.80, nz(vec2(uv.x * 0.11, uv.y * 0.010)).z) * 0.55);
        bump *= 0.4;
    } else if (mat > 11.5 && mat < 12.5) {
        // small panes in steel bars: dusty, some mended with board
        vec2 g = uv / vec2(0.60, 0.72);
        vec2 e = abs(fract(g) - 0.5);
        float w = 0.05 + d * 0.0012;
        float bar = smoothstep(0.5 - w, 0.5 - w * 0.5, max(e.x, e.y)) * clamp(1.2 - d * 0.004, 0.25, 1.0);
        vec4 one = nz(floor(g) * vec2(0.173, 0.291));
        c = mix(vec3(0.10, 0.13, 0.13), vec3(0.42, 0.46, 0.43), smoothstep(0.35, 0.75, one.x * 0.6 + fine.w * 0.5));
        c = mix(c, vec3(0.44, 0.34, 0.23), step(0.72, one.y));
        c = mix(c, vec3(0.22, 0.15, 0.11), bar);
        gloss = 0.7 * step(one.y, 0.72) * (1.0 - bar);
        bump *= 0.12;
    } else if (mat > 8.5) {
        // letters: white on slate, or paint on the ground
        vec4 t = texture2D(Signs, uv);
        float ink = smoothstep(0.35, 0.65, t.r);
        if (uv.y > 1.5) {
            // the emblem: its three colours and its outline lie side by side
            vec2 q = vec2(uv.x * 250.0 + 3.0, (uv.y - 2.0) * 252.0 + 2.0) / 1024.0;
            if (texture2D(Signs, q + vec2(0.75, 0.0)).b < 0.5) discard;
            // (it hangs in the shade all day)
            c = 1.4 * vec3(texture2D(Signs, q).b, texture2D(Signs, q + vec2(0.25, 0.0)).b, texture2D(Signs, q + vec2(0.5, 0.0)).b);
        } else if (N.y > 0.5) {
            if (ink < 0.5) discard;
            c = vec3(0.86, 0.87, 0.85);
        } else {
            vec3 back = uv.y < 0.125 ? vec3(0.07, 0.09, 0.13) : vec3(0.20, 0.25, 0.29);
            if (uv.x > 0.65 && uv.y > 0.377 && uv.y < 0.492) back = vec3(0.60, 0.07, 0.09);
            if (uv.x < 0.25 && uv.y > 0.377 && uv.y < 0.492) { back = vec3(0.88, 0.88, 0.86); ink *= 0.92; }
            c = mix(back, back.x > 0.8 ? vec3(0.05) : uv.y > 0.0625 && uv.y < 0.125 && uv.x > 0.2 && uv.x < 0.8 ? vec3(0.80, 0.62, 0.30) : vec3(0.93, 0.92, 0.86), ink);
            glow = ink * Cfg.y * 0.7;
        }
        bump *= 0.05;
    } else if (mat > 7.5) {
        float dark = step(500.0, uv.y);
        vec2 p = vec2(uv.x, uv.y - dark * 1000.0);
        // wires in a mesh of 6 cm; further away a coarser one stands for it
        float k = (dark > 0.5 ? 14.0 : 11.0) * exp2(-floor(max(log2(d / 5.0), 0.0)));
        vec2 e = abs(fract(vec2(p.x + p.y, p.x - p.y) * k) - 0.5);
        if (max(e.x, e.y) < (dark > 0.5 ? 0.42 : 0.44)) discard;
        c = dark > 0.5 ? vec3(0.07, 0.07, 0.08) : vec3(0.55, 0.57, 0.58);
        bump *= 0.0;
    } else if (mat > 6.5) {
        float style = floor(uv.y / 100.0 + 0.01);
        float y = uv.y - style * 100.0;
        float a = dot(wpos.xz, normalize(vec2(-N.z, N.x) + 1e-4));
        float fade = clamp(1.4 - d / 420.0, 0.35, 1.0);
        c = unpack(uv.x);
        if (Cfg.x > 3.5 && Cfg.x < 4.5) wash = step(0.925, c.r);
        c *= mix(0.90 + 0.16 * fine.z, 0.97 + 0.03 * fine.z, wash);
        float open = 0.0;
        float frame = 0.0;
        vec3 pane = vec3(0.09, 0.12, 0.15);
        if (style > 10.5) {
            // cream plaster over a foot of red brick
            float row = floor(y / 0.075);
            vec2 e = abs(fract(vec2(a / 0.215 + 0.5 * mod(row, 2.0), y / 0.075)) - 0.5);
            float joint = max(step(0.47, e.x), step(0.42, e.y)) * clamp(1.5 - d / 16.0, 0.0, 1.0);
            c = mix(c, mix(vec3(0.52, 0.23, 0.16), vec3(0.58, 0.53, 0.48), joint * 0.6) * (0.85 + 0.3 * fine.w), step(y, 1.0));
            wash *= step(1.0, y);
            if (style > 11.5) {
                float x = fract(a / 6.4) * 6.4 - 3.2;
                float bar = step(0.95, fract(a / 1.07));
                open = step(abs(y - 2.15), 0.62) * step(abs(x), 2.1) * (1.0 - bar);
                frame = step(abs(y - 2.15), 0.70) * step(abs(x), 2.18) - open;
            }
        } else if (style > 9.5) {
            // tall dark windows between piers of plaster
            float x = abs(fract(a / 3.4) - 0.5) * 3.4;
            open = step(x, 1.12) * step(3.9, y) * step(y, 9.7) * (1.0 - step(abs(fract(y / 1.95) - 0.5), 0.02));
            c *= 1.0 - 0.12 * step(1.12, x) * step(x, 1.20);
        } else if (style > 8.5) {
            // tall smooth panels, slim dark red joints between them
            float x = abs(fract(a / 5.4) - 0.5) * 5.4;
            c *= 1.0 - 0.10 * smoothstep(0.45, 0.75, nz(vec2(a * 0.11, y * 0.013)).x);
            c = mix(c, vec3(0.48, 0.13, 0.11), smoothstep(2.42, 2.46, x) * step(6.2, y));
        } else if (style > 7.5) {
            // plaster over a foot of brick, small square windows in threes
            float base = step(y, 0.95);
            float row = floor(y / 0.075);
            vec2 e = abs(fract(vec2(a / 0.215 + 0.5 * mod(row, 2.0), y / 0.075)) - 0.5);
            float joint = max(step(0.47, e.x), step(0.42, e.y)) * clamp(1.5 - d / 16.0, 0.0, 1.0);
            c = mix(c, mix(vec3(0.50, 0.25, 0.18), vec3(0.58, 0.53, 0.48), joint * 0.6) * (0.85 + 0.3 * fine.w), base);
            c *= 1.0 - 0.20 * step(abs(y - 2.28), 0.05) * close;
            vec2 w = vec2(fract(a / 5.2) * 5.2 - 2.6, y - 2.95);
            vec2 q = vec2(abs(fract(w.x / 0.80 + 0.5) - 0.5) * 0.80, abs(w.y));
            float some = step(abs(w.x), 1.2);
            open = step(q.x, 0.27) * step(q.y, 0.27) * some;
            frame = step(q.y, 0.37) * some - open;
        } else if (style > 6.5) {
            // smooth plaster with one joint across
            c *= 1.0 - 0.28 * step(abs(y - 3.35), 0.025) * clamp(1.6 - d / 50.0, 0.0, 1.0);
            c *= 1.0 - (0.09 - 0.07 * wash) * smoothstep(0.45, 0.75, nz(vec2(a * 0.13, y * 0.017)).x);
        } else if (style > 4.5 && style < 5.5) {
            // blocks with a raised diamond in a round frame, all alike
            vec2 q = fract(vec2(a, y) / 0.40) - 0.5;
            vec2 e = abs(q);
            float k = clamp(1.5 - d / 45.0, 0.0, 1.0);
            float rib = smoothstep(0.055, 0.02, abs(length(q * vec2(1.35, 1.0)) - 0.40));
            rib = max(rib, smoothstep(0.06, 0.02, abs(e.x + e.y - 0.30)));
            rib = max(rib, smoothstep(0.455, 0.475, max(e.x, e.y)));
            c *= mix(0.94, mix(0.62, 1.16, rib), k);
        } else if (style > 3.5 && style < 4.5) {
            // plaster between piers, a row of high windows
            float x = fract(a / 4.0) * 4.0 - 2.0;
            c *= 1.0 - 0.13 * step(1.86, abs(x)) * clamp(1.5 - d / 90.0, 0.0, 1.0);
            c *= 1.0 - (0.10 - 0.08 * wash) * smoothstep(0.45, 0.75, nz(vec2(a * 0.11, y * 0.013)).x);
            float bar = step(0.95, fract(a / 0.75));
            open = step(abs(y - 7.4), 0.45) * step(abs(x), 1.5) * (1.0 - bar);
            frame = step(abs(y - 7.4), 0.53) * step(abs(x), 1.58) - open;
        } else if (style > 2.5) {
            // courses of brick, and two rows of wide windows
            vec2 b = vec2(a / 0.215, y / 0.075);
            float row = floor(b.y);
            b.x += 0.5 * mod(row, 2.0);
            vec2 e = abs(fract(b) - 0.5) * vec2(0.215, 0.075);
            float joint = max(step(0.1075 - 0.006, e.x), step(0.0375 - 0.006, e.y)) * clamp(1.5 - d / 16.0, 0.0, 1.0);
            float tone = nz(vec2(floor(b.x) * 0.173, row * 0.219)).x;
            c = unpack(uv.x) * mix(1.0, 0.70 + 0.62 * tone, clamp(1.6 - d / 60.0, 0.25, 1.0)) * (0.92 + 0.14 * fine.z);
            c = mix(c, vec3(0.60, 0.55, 0.50), joint * 0.65);
            vec2 w = vec2(fract(a / 4.7) * 4.7 - 2.35, fract(y / 3.35) * 3.35 - 1.85);
            float up = step(0.4, y) * step(y, 6.4) * step(style, 3.5);
            open = step(abs(w.x), 1.18) * step(abs(w.y), 0.58) * up;
            frame = step(abs(w.x), 1.27) * step(abs(w.y), 0.67) * up;
            frame *= 1.0 - open * (1.0 - step(abs(w.x), 0.04));
            open *= 1.0 - frame;
        } else if (style > 1.5) {
            c *= 1.0 - 0.10 * step(0.985, fract(a / 3.05)) * close * (1.0 - wash);
        } else if (style > 0.5) {
            // the back of the halls: panels and wide steel doors
            c *= 1.0 - 0.16 * step(0.988, fract(a / 6.1)) * clamp(1.5 - d / 60.0, 0.0, 1.0);
            float x = fract(a / 12.2) * 12.2 - 6.1;
            float door = step(abs(x), 1.9) * step(y, 3.05) * step(0.4, nz(vec2(floor(a / 12.2) * 0.37, 0.21)).y);
            c = mix(c, vec3(0.42, 0.46, 0.50) * (0.88 + 0.16 * step(0.5, fract(y * 4.0))), door);
            wash *= 1.0 - door;
        } else {
            // classrooms: glass from the sill to the roof, a door now and then
            float x = fract(a / 9.2) * 9.2;
            float bar = step(0.93, fract(a / 1.15));
            float door = step(x, 1.05) * step(y, 2.2);
            open = step(1.05, y) * step(y, 2.75) * (1.0 - bar) * step(1.3, x) * (1.0 - step(abs(y - 2.05), 0.04));
            frame = step(0.97, y) * step(y, 2.83) * step(1.2, x) - open;
            c = mix(c, vec3(0.20, 0.24, 0.30), door);
            c = mix(c, c * vec3(0.74, 0.70, 0.62), step(y, 0.97) * step(1.2, x));
        }
        float who = nz(vec2(floor(a / 4.6) * 0.113, floor(y / 3.35) * 0.271) + floor(wpos.xz * 0.02) * 0.07).x;
        c = mix(c, vec3(0.80, 0.80, 0.77), clamp(frame, 0.0, 1.0) * 0.8 * fade);
        // blinds in some of them
        c = mix(c, mix(pane, vec3(0.52, 0.51, 0.46), step(0.60, who) * 0.55), open * fade);
        gloss = open * 0.7 * step(d, 300.0);
        glow = open * step(0.60, who) * Cfg.y * 0.8;
        wash *= 1.0 - clamp(open + frame, 0.0, 1.0);
        bump *= 0.12 - 0.09 * wash;
    } else {
        c = unpack(uv.x) * (0.74 + 0.34 * fine.w + 0.16 * fine.y);
        c *= 0.86 + 0.14 * step(0.35, fract(dot(wpos, vec3(0.0, 3.6, 0.0))));
        bump *= 0.4;
    }

    if (mat > 9.5 && mat < 11.5 && A.y < 0.4 && uv.y > 0.1 && uv.y < 3.4 && d < 260.0) {
        // painted by visitors: letters nobody can read, each in its own frame
        vec2 f = vec2(uv.x / 3.7, 0.0);
        vec4 who = nz(vec2(floor(f.x) * 0.217, floor(N.x * 2.0 + N.z * 5.0) * 0.131 + floor(wpos.x * 0.02 + wpos.z * 0.03) * 0.37));
        vec2 p = vec2(fract(f.x) * 3.7 - 1.85, uv.y - 1.1 - who.y * 0.7);
        if (who.x > 0.45 && abs(p.x) < 1.80) {
            // block letters: a box with two notches each
            float at = (p.x + p.y * (who.w - 0.5) * 0.6) / 0.62 + (fine.x - 0.5) * 0.25;
            vec4 h = nz(vec2(floor(at) * 0.193 + who.z, who.w));
            vec2 l = vec2((fract(at) - 0.5) * 0.62, p.y + (h.w - 0.5) * 0.5 + (fine.y - 0.5) * 0.2);
            float s = max(abs(l.x) - 0.29, abs(l.y) - 0.58);
            s = max(s, -max(abs(l.x - (h.x - 0.5) * 0.9) - 0.08, abs(l.y - 0.26) - 0.15));
            s = max(s, -max(abs(l.x - (h.y - 0.5) * 0.9) - 0.08, abs(l.y + 0.26) - 0.17));
            s = max(s, abs(at + 0.1) - 2.4 - who.y);
            vec3 a = 0.45 + 0.35 * cos(6.283 * (who.z * 2.3 + vec3(0.0, 0.33, 0.67)));
            vec3 t2 = 0.5 + 0.35 * cos(6.283 * (who.w * 1.9 + 0.4 + vec3(0.0, 0.33, 0.67)));
            float worn = 0.88 - 0.5 * smoothstep(0.5, 0.8, mid.z);
            c = mix(c, vec3(0.80, 0.79, 0.75) * (0.8 + 0.3 * fine.w), smoothstep(0.17, 0.14, s) * worn * step(0.62, who.x));
            c = mix(c, vec3(0.07), smoothstep(0.075, 0.055, s) * worn);
            c = mix(c, mix(a, t2, smoothstep(-0.5, 0.5, p.y)) * (0.75 + 0.3 * fine.w), smoothstep(0.0, -0.02, s) * worn);
        }
    }

    vec3 M = normalize(N + bump * clamp(1.25 - d / 900.0, 0.15, 1.0));
    float night = (Cfg.y > 0.5) ? 0.26 : 1.0;
    // the walls of a sandstone canyon light each other
    float sky = (Cfg.x > 2.5 && Cfg.x < 3.5) ? 0.24 + 0.76 * color.r : (Cfg.x > 1.5 && Cfg.x < 2.5) ? 0.32 + 0.68 * color.r : color.r;
    vec3 L = normalize(SunDir);
    // light thrown back by sunlit rock and sand fills the shade
    vec3 bounce = (Cfg.x < 0.5) ? vec3(0.30, 0.31, 0.27) : (Cfg.x < 1.5) ? vec3(0.44, 0.43, 0.38) : (Cfg.x < 2.5) ? vec3(1.10, 0.68, 0.47) : (Cfg.x < 3.5) ? vec3(0.40, 0.38, 0.33) : vec3(0.46, 0.43, 0.37);
    vec3 amb = mix(FogColor, vec3(0.55, 0.72, 1.0), 0.55) * ((0.46 + 0.20 * M.y) * sky * night);
    amb += bounce * ((0.30 - 0.14 * M.y) * (0.45 + 0.55 * sky) * night) + vec3(0.02);
    // a camera sees shaded cream as warm as the wall is
    amb *= mix(vec3(1.0), vec3(1.80, 1.56, 1.36), wash);
    if (Cfg.x > 5.5 && mat > 12.5 && mat < 13.5) amb *= vec3(1.22, 1.10, 0.98);
    // candles in the canyon at night, lamps in the tunnel
    if (Cfg.x > 1.5 && Cfg.x < 2.5) amb += vec3(0.42, 0.22, 0.10) * (Cfg.y * smoothstep(0.62, 0.25, color.r));
    if (Cfg.x < 0.5 && mat > 0.5 && mat < 1.5) amb += vec3(0.30, 0.25, 0.18) * smoothstep(0.32, 0.18, sky);
    if (Cfg.x > 2.5 && Cfg.x < 3.5) amb += vec3(0.20, 0.16, 0.10) * (Cfg.y * smoothstep(0.75, 0.35, color.r));
    if (Cfg.x > 3.5 && Cfg.x < 4.5 && Cfg.y > 0.5) amb += vec3(1.0, 0.86, 0.62) * lot_light(wpos, N);
    if (Cfg.x > 4.5 && Cfg.y > 0.5) {
        // street lamps from below, and warm floodlight on the tower
        float street = exp(-max(wpos.y - 1.0, 0.0) * 0.10) * step(d, 1e4);
        if (mat < 0.5) amb += vec3(0.24, 0.18, 0.11) * (0.25 + 0.75 * smoothstep(0.1, 0.8, texture2D(Map, wpos.xz / 1728.0 + 0.5).r)) * step(max(abs(wpos.x), abs(wpos.z)), 864.0);
        else if (mat > 12.5 && mat < 13.5) amb += vec3(0.26, 0.17, 0.08) * street;
        else if (mat > 14.5) amb += vec3(0.92, 0.66, 0.38) * (0.35 + 0.65 * abs(dot(N, normalize(vec3(0.5, -0.6, 0.62))))) * (0.80 + 0.35 * exp(-abs(wpos.y - 58.0) * 0.03));
    }
    vec3 sun = SunColor * (0.98 * max(dot(M, L), 0.0) * smoothstep(-0.05, 0.12, dot(N, L)) * color.g * night);
    vec3 lit = c * (amb + sun);
    if (gloss > 0.0) {
        vec3 R = reflect(vdir, M);
        float fr = 0.04 + 0.96 * pow(1.0 - max(dot(-vdir, M), 0.0), 5.0);
        lit = mix(lit, mix(FogColor, vec3(0.45, 0.65, 0.95), clamp(R.y, 0.0, 1.0)) * night * sky, fr * gloss);
        lit += SunColor * (pow(max(dot(R, L), 0.0), 60.0) * gloss * color.g * night);
    }
    lit = mix(lit, vec3(1.0, 0.74, 0.40) * 1.05, glow);
    vec3 x = lit * 1.18;
    lit = mix(lit, clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0), 0.6);
    // air: thin near by, a veil over kilometres
    float k = clamp((d - FogRange.x) / (FogRange.y - FogRange.x), 0.0, 1.0);
    k = 1.0 - pow(1.0 - k, 2.2);
    if (FogRange.x < 0.0) k = clamp((d - FogRange.x) / (FogRange.y - FogRange.x), 0.0, 1.0);
    float toward = pow(max(dot(vdir, L), 0.0), 6.0);
    vec3 fog = mix(FogColor, mix(FogColor, SunColor, 0.42), toward * 0.55 * night);
    gl_FragColor = vec4(mix(lit, fog, k * 0.96 * veil), 1.0);
}
"#;

/// Four channels of tiling noise with ever finer detail in them.
fn noise_image() -> Image {
    const N: usize = 256;
    let rows: Vec<usize> = (0..N).collect();
    let bytes = spread(&rows, |&y| {
        let mut out = Vec::with_capacity(N * 4);
        for x in 0..N {
            for ch in 0..4i32 {
                let (mut v, mut amp, mut sum) = (0.0, 1.0, 0.0);
                for o in 0..4 {
                    let cells = 8i32 << o;
                    let s = N as f32 / cells as f32;
                    let (u, w) = (x as f32 / s, y as f32 / s);
                    let (i, j) = (u as i32, w as i32);
                    let (fu, fw) = (u - i as f32, w - j as f32);
                    let (fu, fw) = (fu * fu * (3.0 - 2.0 * fu), fw * fw * (3.0 - 2.0 * fw));
                    let h = |i: i32, j: i32| hash3(i.rem_euclid(cells), ch * 17 + o, j.rem_euclid(cells));
                    v += amp * mix(mix(h(i, j), h(i + 1, j), fu), mix(h(i, j + 1), h(i + 1, j + 1), fu), fw);
                    sum += amp;
                    amp *= 0.62;
                }
                // use the whole range
                out.push((((v / sum - 0.5) * 1.75 + 0.5).clamp(0.0, 1.0) * 255.0) as u8);
            }
        }
        out
    })
    .concat();
    Image { bytes, width: N as u16, height: N as u16 }
}

/// The same noise as `nz` in the shader reads: channel `c` at `p`.
fn nz(p: Vec2, c: usize) -> f32 {
    static N: std::sync::OnceLock<Image> = std::sync::OnceLock::new();
    let n = N.get_or_init(noise_image);
    let q = p * 256.0 - 0.5;
    let (f, i) = (q - q.floor(), q.floor());
    let at = |a: i32, b: i32| n.bytes[(((i.y as i32 + b).rem_euclid(256) * 256 + (i.x as i32 + a).rem_euclid(256)) * 4) as usize + c] as f32 / 255.0;
    mix(mix(at(0, 0), at(1, 0), f.x), mix(at(0, 1), at(1, 1), f.x), f.y)
}

/// The lettering of the campus, or the country around Paris.
fn signs_image(kind: usize) -> Image {
    let name = match name_of(kind) {
        PARIS => "data/places/ParisSeine_far.png",
        SANTA_MONICA => "data/places/SantaMonica_far.png",
        PALOS_VERDES => "data/places/PalosVerdes_far.png",
        _ => "data/places/CollegeCampus_signs.png",
    };
    let sheet = std::fs::read(name).ok().and_then(|b| Image::from_file_with_format(&b, None).ok());
    let mut sheet = sheet.unwrap_or_else(|| Image::gen_image_color(1024, 1024, BLACK));
    // the letters are in red; green has the blades of a lawn from above
    if name_of(kind) == CAMPUS && sheet.width == 1024 && sheet.height == 1024 {
        for (p, g) in sheet.bytes.chunks_exact_mut(4).zip(blades_image()) {
            p[1] = g;
            p[2] = 0;
        }
        // blue has the emblem, one colour beside the other, then its outline
        let emblem = std::fs::read("data/places/CollegeCampus_emblem.png").ok().and_then(|b| Image::from_file_with_format(&b, None).ok());
        if let Some(e) = emblem.filter(|e| e.width <= 250 && e.height <= 252) {
            for (i, p) in e.bytes.chunks_exact(4).enumerate() {
                let (x, y) = (i % e.width as usize + 3, i / e.width as usize + 2);
                for (k, v) in p.iter().enumerate() {
                    sheet.bytes[(y * 1024 + k * 256 + x) * 4 + 2] = *v;
                }
            }
        }
    }
    sheet
}

/// Short blades lying over each other, the upper ones in the light; it tiles.
fn blades_image() -> Vec<u8> {
    const N: i32 = 1024;
    let mut px = vec![40u8; (N * N) as usize];
    let mut seed = 77u32;
    let mut r = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed >> 8) as f32 / (1 << 24) as f32
    };
    const COUNT: usize = 52_000;
    for i in 0..COUNT {
        let (x, y, d) = (r() * N as f32, r() * N as f32, Vec2::from_angle(r() * std::f32::consts::TAU));
        let (long, half) = (12.0 + 14.0 * r(), 1.0 + 0.9 * r());
        let light = (0.35 + 0.65 * i as f32 / COUNT as f32) * (0.70 + 0.30 * r());
        for k in 0..long as i32 {
            let t = k as f32 / long;
            let w = half * (1.0 - t * t);
            for e in -2..=2 {
                if (e as f32).abs() > w {
                    continue;
                }
                let q = vec2(x, y) + d * k as f32 + d.perp() * e as f32;
                let at = (q.y as i32).rem_euclid(N) * N + (q.x as i32).rem_euclid(N);
                px[at as usize] = (255.0 * light * (0.55 + 0.45 * t)) as u8;
            }
        }
    }
    px
}

/// The place on the graphics card.
#[derive(Default)]
pub struct Field {
    key: Option<(u32, Vec3)>,
    parts: Vec<(StaticMesh, Vec3, Vec3, f32, f32, bool, bool, bool)>,
    look: Option<(Option<Material>, Texture2D)>,
    /// the same with the light of light.rs, once it is needed
    /// that of light.rs, for one place only: which, and the material
    lit: Option<(usize, Option<Material>)>,
    /// pictures only this place has; the material doesn't keep them alive
    own: [Option<Texture2D>; 2],
}

pub struct Light {
    pub haze: Vec3,
    pub fog: Vec2,
    pub sun: Vec3,
    pub sun_col: Vec3,
    pub night: bool,
    pub time: f32,
}

fn params() -> MaterialParams {
    use macroquad::miniquad::{Comparison, PipelineParams, UniformType};
    MaterialParams {
        pipeline_params: PipelineParams { depth_write: true, depth_test: Comparison::LessOrEqual, ..Default::default() },
        uniforms: vec![
            UniformDesc::new("CamPos", UniformType::Float3),
            UniformDesc::new("FogColor", UniformType::Float3),
            UniformDesc::new("FogRange", UniformType::Float2),
            UniformDesc::new("SunDir", UniformType::Float3),
            UniformDesc::new("SunColor", UniformType::Float3),
            UniformDesc::new("Cfg", UniformType::Float4),
        ],
        textures: vec!["Map".into(), "Signs".into()],
        ..Default::default()
    }
}

impl Field {
    /// Has the place that is flown now, and no other, on the graphics card.
    /// Before anything is drawn of it: its shadows come first, and stay.
    pub fn ready(&mut self, sun: Vec3) {
        let place = ACTIVE.with(|a| a.borrow().clone()).filter(|p| modern(name_of(p.kind)).is_none());
        let Some(p) = place else {
            if self.key.take().is_some() {
                self.parts.clear();
            }
            return;
        };
        if self.key != Some((p.id, sun)) {
            let t = std::time::Instant::now();
            self.upload(&p, sun);
            self.key = Some((p.id, sun));
            eprintln!("place: light and upload {:.2} s", t.elapsed().as_secs_f32());
        }
    }

    /// Everything solid near by, for the pictures of light.rs.
    pub fn cast(&self, cam: Vec3, reach: f32, job: usize, lit: &crate::light::Lit, sees: impl Fn(Vec3, Vec3) -> bool) {
        look::cast(cam, reach, job, lit, &sees);
        for (mesh, lo, hi, near, far, _, _, road) in &self.parts {
            let d = cam.distance(cam.clamp(*lo, *hi)) / reach;
            // (a road lies on the ground: it has no shadow)
            if !road && d >= *near && d < *far && sees(*lo, *hi) {
                mesh.draw_visible(&sees);
            }
        }
    }

    fn upload(&mut self, p: &Place, sun: Vec3) {
        let tex = self.look.get_or_insert_with(|| {
            let tex = Texture2D::from_image(&noise_image());
            set_repeat(&tex);
            tex.set_trilinear_mipmaps();
            let vs = FOG_VS.replace("varying lowp", "varying highp");
            let mat = load_material(ShaderSource::Glsl { vertex: &vs, fragment: FS }, params()).map_err(|e| eprintln!("places: material failed ({e:?})")).ok();
            (mat, tex)
        });
        if let Some(m) = &tex.0 {
            let own = |image: &Image| {
                let t = Texture2D::from_image(image);
                set_repeat(&t);
                t.set_trilinear_mipmaps();
                t
            };
            let (map, signs) = if p.plan.map.is_empty() {
                (tex.1.clone(), tex.1.clone())
            } else {
                {
                    let n = (p.plan.map.len() as f32 / 4.0).sqrt() as u16;
                    (own(&Image { bytes: p.plan.map.clone(), width: n, height: n }), own(&signs_image(p.kind)))
                }
            };
            m.set_texture("Map", map.clone());
            m.set_texture("Signs", signs.clone());
            self.own = [Some(map), Some(signs)];
        }
        let tex = tex.1.clone();
        self.parts.clear();
        // a few at a time: all of them twice would be a lot of memory
        for some in p.parts.chunks(48) {
            for (mut m, p) in p.bake(some, sun).into_iter().zip(some) {
                m.texture = Some(tex.clone());
                // fences, letters and iron of `FS` are cut out dot by dot,
                // and with the light the edges of roads
                let road = m.vertices.iter().all(is_road);
                let cut = p.holes || road || m.vertices.iter().any(|v| matches!(v.normal.w.round() as i32, 8 | 9 | 15));
                self.parts.push((StaticMesh::new(&m), p.lo, p.hi, p.near, p.far, p.holes, cut, road));
            }
        }
    }

    /// Draw the ground, rock and buildings; true if this world has them.
    pub fn draw(&mut self, cam: Vec3, reach: f32, l: &Light, lit: &crate::light::Lit, depth: Option<&Material>, sees: impl Fn(Vec3, Vec3) -> bool) -> bool {
        self.ready(l.sun);
        // (maps in the modern look draw themselves)
        if with(|p| modern(name_of(p.kind)).is_some()) == Some(true) {
            return look::draw(cam, reach, l, lit, &sees);
        }
        look::leave();
        let Some(p) = ACTIVE.with(|a| a.borrow().clone()) else { return false };
        let Some((Some(m), _)) = &self.look else { return false };
        let better = if lit.active() {
            let kind = look(p.kind);
            if self.lit.as_ref().is_none_or(|l| l.0 != kind) {
                // the branches of the other places would only slow it down
                self.lit = Some((kind, crate::light::load(crate::light::Kind::Place(kind), &FOG_VS.replace("varying lowp", "varying highp"), FS, params())));
            }
            self.lit.as_ref().and_then(|l| l.1.as_ref())
        } else {
            None
        };
        if let (Some(b), [Some(map), Some(signs)]) = (better, &self.own) {
            b.set_texture("Map", map.clone());
            b.set_texture("Signs", signs.clone());
            lit.apply(b);
        }
        let m = better.unwrap_or(m);
        m.set_uniform("CamPos", cam);
        m.set_uniform("FogColor", l.haze);
        m.set_uniform("FogRange", l.fog);
        m.set_uniform("SunDir", l.sun);
        m.set_uniform("SunColor", l.sun_col);
        m.set_uniform("Cfg", Vec4::new(look(p.kind) as f32, l.night as u8 as f32, l.time % 1000.0, 0.0));
        gl_use_material(m);
        // the nearest first: what they hide costs little then; what has holes last
        let mut some: Vec<(bool, f32, &StaticMesh)> = self
            .parts
            .iter()
            .map(|(mesh, lo, hi, near, far, holes, ..)| (cam.distance(cam.clamp(*lo, *hi)) / reach, mesh, lo, hi, near, far, *holes))
            .filter(|(d, _, lo, hi, near, far, _)| d >= *near && d < *far && sees(**lo, **hi))
            .map(|p| (p.6, p.0, p.1))
            .collect();
        some.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        // the new light costs more for every dot: shade only what is seen
        if let Some(depth) = depth.filter(|_| lit.active() && better.is_some()) {
            gl_use_material(depth);
            for (mesh, lo, hi, near, far, _, cut, _) in &self.parts {
                let d = cam.distance(cam.clamp(*lo, *hi));
                if !cut && d < 700.0 && d / reach >= *near && d / reach < *far && sees(*lo, *hi) {
                    mesh.draw_visible(&sees);
                }
            }
            gl_use_material(m);
        }
        for (_, _, mesh) in some {
            mesh.draw_near_first(cam, &sees);
        }
        true
    }
}

/// For the server's copy of the map (src/solid_maps.rs).
#[cfg(test)]
pub mod solid_columns {
    use super::*;

    /// lowest run of a column that has an end below
    pub const NO_FLOOR: i32 = -500;

    pub struct Out {
        pub half: f32,
        /// `TILE`s whose ground is in the columns, by row
        pub rock: Vec<bool>,
        /// solid stretches of each square metre, by row
        pub runs: Vec<Vec<(i32, i32)>>,
        /// walls and floors too thin for that, corner to corner
        pub boxes: Vec<(Vec3, Vec3)>,
    }

    /// A triangle reaches into the cube of 1 m around `c`; now and then said
    /// of one that only comes close.
    fn meets(c: Vec3, t: [Vec3; 3]) -> bool {
        const H: f32 = 0.51;
        let (lo, hi) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
        if (c - H).cmpgt(hi).any() || (c + H).cmplt(lo).any() {
            return false;
        }
        let n = (t[1] - t[0]).cross(t[2] - t[0]);
        (c - t[0]).dot(n).abs() <= n.abs().dot(Vec3::splat(H)) + 1e-4 && c.distance(closest_on_triangle(c, t)) <= H * 1.7321
    }

    /// The cubes of 1 m no surface reaches into, if they are solid.
    pub fn make() -> Option<Out> {
        with(|p| {
            let (half, side) = (p.plan.half, p.side);
            let cave = |s: usize| {
                let lo = p.corner(s);
                p.plan.caves.iter().any(|(line, r)| {
                    let r = r + 1.0;
                    line.windows(2).any(|w| (lo.x - r < w[0].x.max(w[1].x)) && (lo.x + TILE + r > w[0].x.min(w[1].x)) && (lo.y - r < w[0].z.max(w[1].z)) && (lo.y + TILE + r > w[0].z.min(w[1].z)))
                })
            };
            let rock: Vec<bool> = (0..side * side).map(|s| p.rock[s] || cave(s)).collect();
            const N: usize = TILE as usize;
            let squares: Vec<usize> = (0..side * side).collect();
            let each = spread(&squares, |&s| {
                let (at, a, b) = p.tris.squares[s];
                let mut runs = vec![Vec::new(); N * N];
                if b < a {
                    return runs;
                }
                let lo = p.corner(s);
                let (y0, high) = (a * BIN as i32 - 1, ((b - a + 1) * BIN as i32) as usize + 2);
                let mut met = vec![false; N * N * high];
                let end = at as usize + (b - a + 1) as usize * TILE_CELLS * TILE_CELLS;
                let mut list = p.tris.list[p.tris.first[at as usize] as usize..p.tris.first[end] as usize].to_vec();
                list.sort_unstable();
                list.dedup();
                for i in list {
                    let t = p.tris.corners(i);
                    let (l, h) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
                    let c = |v: f32, o: f32, n: usize| ((v - o).floor().max(0.0) as usize).min(n - 1);
                    for z in c(l.z - 0.02, lo.y, N)..=c(h.z + 0.02, lo.y, N) {
                        for x in c(l.x - 0.02, lo.x, N)..=c(h.x + 0.02, lo.x, N) {
                            for y in c(l.y - 0.02, y0 as f32, high)..=c(h.y + 0.02, y0 as f32, high) {
                                let m = &mut met[(z * N + x) * high + y];
                                *m = *m || meets(Vec3::new(lo.x + x as f32 + 0.5, (y0 + y as i32) as f32 + 0.5, lo.y + z as f32 + 0.5), t);
                            }
                        }
                    }
                }
                for (k, runs) in runs.iter_mut().enumerate() {
                    let met = &met[k * high..(k + 1) * high];
                    let at = |y: usize| Vec3::new(lo.x + (k % N) as f32 + 0.5, (y0 + y as i32) as f32 + 0.5, lo.y + (k / N) as f32 + 0.5);
                    let mut y = 0;
                    while y < high {
                        if met[y] {
                            y += 1;
                            continue;
                        }
                        let from = y;
                        while y < high && !met[y] {
                            y += 1;
                        }
                        // all of it is one or the other
                        if p.tris.inside(at((from + y) / 2)) {
                            if from > 0 && runs.is_empty() {
                                runs.push((NO_FLOOR, NO_FLOOR));
                            }
                            runs.push((if from == 0 { NO_FLOOR } else { y0 + from as i32 }, y0 + y as i32));
                        }
                    }
                }
                runs
            });
            let mut runs = vec![Vec::new(); side * side * N * N];
            for (s, all) in each.into_iter().enumerate() {
                for (k, r) in all.into_iter().enumerate() {
                    runs[(s / side * N + k / N) * side * N + s % side * N + k % N] = r;
                }
            }
            let boxes = match p.kind {
                3 => rudersdorf::boxes(),
                5 => paris::boxes(),
                6 => oder::boxes(),
                _ => Vec::new(),
            };
            Out { half, rock, runs, boxes }
        })
    }
}

/// For `shaders::check`.
#[cfg(not(target_arch = "wasm32"))]
pub fn check(told: &mut impl FnMut(String)) {
    let vs = FOG_VS.replace("varying lowp", "varying highp");
    let _ = load_material(ShaderSource::Glsl { vertex: &vs, fragment: FS }, params());
    told("places in the old light".into());
    for (kind, world) in WORLDS.iter().enumerate().filter(|w| modern(w.1).is_none()) {
        crate::light::load(crate::light::Kind::Place(look(kind)), &vs, FS, params());
        told(world.to_string());
    }
}

/// Every map of the modern look with what it is made of.
#[cfg(not(target_arch = "wasm32"))]
pub fn styles() -> Vec<(&'static str, &'static look::Style)> {
    let mut all: Vec<_> = WORLDS.iter().filter(|w| **w != CUSTOM).filter_map(|w| Some((*w, modern(w)?.1))).collect();
    all.extend(custom::STYLES);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run with a world built, in map order; the lock keeps the shared
    /// "last place" from being rebuilt for every test.
    /// With its first course; `all_courses` goes through the others too.
    fn each(mut f: impl FnMut(&str, &Place, &[Gate])) {
        for w in WORLDS {
            if std::env::var("PL_ONLY").is_ok_and(|o| o != w) {
                continue;
            }
            let (_, t, marks, pad, yaw) = enter(w);
            set_active_pad(pad, yaw);
            assert_eq!(marks.len(), if w == ETRETAT || w == PARIS || w == PALOS_VERDES || w == ALPINE || w == COVE || w == WADI || w == FORGE { 1 } else if w == LODE { 2 } else if w == KARST || w == DOCK { 3 } else if w == RANCH || w == FJORD { 1 } else if w == RUDERSDORF { 3 } else if w == ODER { 8 } else if w == ARENA { 9 } else { 0 });
            assert_eq!(water_rects(&marks).len(), marks.len(), "{w}: too little blue to count as water");
            assert!(t.h.iter().all(|h| h.is_finite()));
            let p = ACTIVE.with(|a| a.borrow().clone()).unwrap();
            f(w, &p, &course(w, "").unwrap());
            leave();
        }
    }

    fn free(p: Vec3, r: f32) -> bool {
        !solid::is_solid(p) && solid::push_out(p, r).is_none()
    }

    fn mid(g: &Gate) -> Vec3 {
        g.c + Vec3::Y * g.height() * 0.5
    }

    /// The way through all gates, and every gate itself, clear of rock,
    /// buildings, trees and water.
    #[test]
    fn courses_are_open_from_the_pad_to_the_finish() {
        let mut all = Vec::new();
        each(|w, p, _| for (name, _) in courses(w) {
            let gates = &course(w, name).unwrap()[..];
            let mut bad = Vec::new();
            // (challenges are shorter)
            let races = serde_json::from_str::<Vec<WorldEntry>>(WORLDS_JSON).unwrap().into_iter().find(|e| e.world == w).unwrap().races;
            let least = if modern(w).is_some() && !races.iter().any(|c| c == name) { 9 } else { 20 };
            assert!((least..=32).contains(&gates.len()), "{w}: {} gates", gates.len());
            for (i, g) in gates.iter().enumerate() {
                let side = Vec3::new(g.yaw.cos(), 0.0, -g.yaw.sin());
                for s in [-1.0f32, -0.5, 0.0, 0.5, 1.0] {
                    for y in [0.15, 0.5, 1.0] {
                        let q = g.c + side * s * (g.half_width() + 0.1) + Vec3::Y * g.height() * y;
                        if !free(q, 0.25) {
                            bad.push(format!("gate {i}: side {s} height {y} at {q:.0}"));
                        }
                    }
                }
                let ground = p.floor(g.c);
                if g.c.y < ground + 0.8 || g.c.y > p.height(g.c.x, g.c.z).max(ground) + 200.0 {
                    bad.push(format!("gate {i} is {:.1} above ground", g.c.y - ground));
                }
                if w == ETRETAT && g.c.y < 6.0 {
                    bad.push(format!("gate {i} is too close to the sea"));
                }
                if i > 0 {
                    let (a, b) = (mid(&gates[i - 1]), mid(g));
                    let n = (a.distance(b) / 0.5) as usize;
                    if let Some(k) = (0..=n).find(|&k| !free(a.lerp(b, k as f32 / n as f32), 0.45)) {
                        bad.push(format!("between gates {} and {i}: {:.0}", i - 1, a.lerp(b, k as f32 / n as f32)));
                    }
                    let along = (b - a).normalize().dot(Vec3::new(g.yaw.sin(), 0.0, g.yaw.cos()));
                    if along < 0.35 {
                        bad.push(format!("gate {i} is met at a flat angle ({along:.2})"));
                    }
                    for (t, r, sp) in &p.plan.trees {
                        let q = closest_on_segment(*t + Vec3::Y * (r * sp.height_k() * 0.6), a, b);
                        if vec2(q.x - t.x, q.z - t.z).length() < r + 1.5 && q.y < t.y + r * sp.height_k() + 1.0 {
                            bad.push(format!("tree at {t:.0} before gate {i}"));
                        }
                    }
                }
            }
            if !bad.is_empty() {
                all.push(format!("{w} {name}:\n{}", bad.join("\n")));
            }
        });
        assert!(all.is_empty(), "{}", all.join("\n"));
    }

    /// The areas for games in docs/PLACES.md are level, free, and at the
    /// height they claim.
    #[test]
    fn areas_of_the_campus_are_open() {
        each(|w, p, _| {
            if w != CAMPUS {
                return;
            }
            let mut bad = Vec::new();
            for (name, c, along, long, wide, y) in campus::AREAS {
                let along = along.normalize();
                let side = vec2(-along.y, along.x);
                let (mut lo, mut hi) = (f32::MAX, f32::MIN);
                for i in -20i32..=20 {
                    for j in -20i32..=20 {
                        let q = c + along * (long * i as f32 / 20.0) + side * (wide * j as f32 / 20.0);
                        let h = p.height(q.x, q.y);
                        (lo, hi) = (lo.min(h), hi.max(h));
                        for up in [1.0, 2.0, 4.0, 8.0] {
                            if !free(Vec3::new(q.x, h + up, q.y), 0.4) {
                                bad.push(format!("{name}: something at {q:.0}, {up} m up"));
                            }
                        }
                        if let Some(t) = p.plan.trees.iter().find(|t| vec2(t.0.x, t.0.z).distance(q) < t.1) {
                            bad.push(format!("{name}: tree at {:.0}", t.0));
                        }
                    }
                }
                println!("T {name}: ground {lo:.2} to {hi:.2}, given {y}");
                if hi - lo > 1.7 || (lo + hi) * 0.5 - y > 0.3 || y - (lo + hi) * 0.5 > 0.3 {
                    bad.push(format!("{name}: ground {lo:.2} to {hi:.2}, given {y}"));
                }
            }
            bad.dedup();
            assert!(bad.is_empty(), "{}", bad.join("\n"));
        });
    }

    /// The finer ground: no step at its rim, hit where it is drawn, and what
    /// stands or is painted on it touches it.
    /// The shader knows eight places; another one would get the ground of Paris.
    #[test]
    fn every_place_has_a_look_of_the_shader() {
        // (maps of the modern look have shaders of their own, see look.rs)
        for (kind, w) in WORLDS.iter().enumerate().filter(|w| modern(w.1).is_none()) {
            assert!(look(kind) < 8, "{w}");
            assert!(FS.contains("// place 0..7"));
        }
        assert_eq!(WORLDS[look(6)], RUDERSDORF);
    }

    #[test]
    fn near_ground_fits() {
        each(|w, p, _| {
            let Some(near) = p.plan.relief.near.as_deref() else { return assert_ne!(w, CAMPUS) };
            let o = near.n as f32 * 0.5;
            for k in 0..near.n * 4 {
                let t = k as f32 * 0.25 - o;
                for (a, b) in [(vec2(t, 1.0), vec2(0.0, 1.0)), (vec2(t, -1.0), vec2(0.0, 1.0)), (vec2(1.0, t), vec2(1.0, 0.0)), (vec2(-1.0, t), vec2(1.0, 0.0))] {
                    let q = a * (Vec2::ONE - b) + a * b * o;
                    let (x, y) = (q * (1.0 - 1e-5 * b), q * (1.0 + 1e-5 * b));
                    assert!((p.grid(x.x, x.y) - p.grid(y.x, y.y)).abs() < 0.01, "step at {q}");
                }
            }
            // drawn triangles, close up, against the height the game asks for
            let (mut tris, mut area, mut off) = ([0; 3], 0.0, 0.0f32);
            for (l, &(error, long, ..)) in NEAR_LOD.iter().enumerate() {
                near.each(error, long, &mut |t| {
                    tris[l] += 1;
                    let v = t.map(|(i, j)| Vec3::new(i as f32 - o, near.get(i, j), j as f32 - o));
                    let up = (v[1] - v[0]).cross(v[2] - v[0]);
                    assert!(up.y > 0.0);
                    if l == 0 {
                        area += up.y * 0.5;
                        for k in [(0.6, 0.2), (0.2, 0.6), (0.2, 0.2), (0.45, 0.45)] {
                            let q = v[0] + (v[1] - v[0]) * k.0 + (v[2] - v[0]) * k.1;
                            off = off.max((near.at(q.x, q.z) - q.y).abs());
                        }
                    }
                });
            }
            println!("T {w}: near ground of {tris:?} triangles, {off:.4} m between drawn and hit");
            assert!(off < 0.002 && (area - 4.0 * o * o).abs() < 1.0);
            // marks on the ground, and feet of walls
            let b = &campus::plan().build;
            let mut deep = Vec::new();
            let mut count = 0;
            for t in &b.decals {
                let v = t.map(|i| b.v[i as usize].position);
                for k in [(0.5, 0.0), (0.0, 0.5), (0.5, 0.5), (0.33, 0.33)] {
                    let q = v[0] + (v[1] - v[0]) * k.0 + (v[2] - v[0]) * k.1;
                    count += 1;
                    if near.covers(q.x, q.z) && p.grid(q.x, q.z) > q.y - 0.004 {
                        deep.push((p.grid(q.x, q.z) - q.y, q));
                    }
                }
            }
            deep.sort_by(|a, b| b.0.total_cmp(&a.0));
            assert!(deep.is_empty(), "{} of {count} marks under the ground, {:.2?}", deep.len(), &deep[..deep.len().min(12)]);
            let mut gaps = Vec::new();
            // (eaves may hang low over a bank)
            for t in b.t.iter().filter(|t| b.v[t[0] as usize].normal.w != Mat::Roof as u8 as f32) {
                let v = t.map(|i| b.v[i as usize].position);
                let low = v[0].y.min(v[1].y).min(v[2].y);
                for e in 0..3 {
                    let (p0, p1) = (v[e], v[(e + 1) % 3]);
                    if (p0.y - low).abs() > 1e-3 || (p1.y - low).abs() > 1e-3 || v[(e + 2) % 3].y < low + 0.5 || p0.distance(p1) < 1.5 {
                        continue;
                    }
                    for k in 0..(p0.distance(p1) as usize) {
                        let q = p0.lerp(p1, (k as f32 + 0.5) / p0.distance(p1));
                        let g = p.grid(q.x, q.z);
                        // from here up to a storey: too high for a gap under a wall
                        if near.covers(q.x, q.z) && q.y > g + 0.01 && q.y < g + 1.6 && !p.tris.inside(q - Vec3::Y * 0.07) && !p.tris.touches(q - Vec3::Y * 0.2, 0.06) {
                            gaps.push((q.y - g, q));
                        }
                    }
                }
            }
            gaps.sort_by(|a, b| b.0.total_cmp(&a.0));
            assert!(gaps.is_empty(), "{} gaps under walls, {:.2?}", gaps.len(), &gaps[..gaps.len().min(40)]);
        });
    }

    #[test]
    fn pads_are_flat_and_free() {
        each(|w, p, _| {
            let (pad, yaw) = active_pad();
            let run = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
            let side = Vec3::new(run.z, 0.0, -run.x);
            for (a, b) in [(0.0, 0.0), (2.0, 0.0), (-2.0, 0.0), (0.0, 2.0), (0.0, -2.0)] {
                let h = p.height(pad.x + a, pad.z + b);
                assert!((h - pad.y).abs() < 0.8, "{w}: pad slopes, {h} against {}", pad.y);
            }
            // room to climb away at one in six, wings and all
            for s in 0..75 {
                for k in [-6.0f32, -3.0, 0.0, 3.0, 6.0] {
                    let q = pad + run * s as f32 + side * k + Vec3::Y * (1.6 + s as f32 / 6.0);
                    assert!(free(q, 0.5), "{w}: something stands {s} m before the pad at {q:.0}");
                    assert!(!p.plan.trees.iter().any(|t| vec2(t.0.x - q.x, t.0.z - q.z).length() < t.1 && t.0.y + 9.0 > q.y), "{w}: tree before the pad");
                }
            }
        });
    }

    /// What looks open is open, and what looks solid is solid.
    #[test]
    fn openings_are_open_and_walls_are_not() {
        each(|w, _, _| {
            let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
            let (open, shut): (Vec<(Vec3, Vec3)>, Vec<Vec3>) = match w {
                LANDWASSER => landwasser::probes(),
                ETRETAT => (
                    vec![(v(-42.0, 14.0, -735.0), v(-42.0, 14.0, -850.0)), (v(-42.0, 38.0, -735.0), v(-42.0, 38.0, -850.0)), (v(1.0, 12.0, -360.0), v(1.0, 12.0, -300.0)), (v(20.0, 12.0, 835.0), v(20.0, 12.0, 895.0))],
                    vec![v(-42.0, 64.0, -788.0), v(-12.0, 20.0, -790.0), v(43.0, 15.0, -400.0), v(16.0, 12.0, -330.0), v(-3.0, 47.0, -331.0), v(40.0, 8.0, 865.0), v(4.0, 31.0, 867.0), v(-200.0, 40.0, -600.0)],
                ),
                RUDERSDORF => rudersdorf::probes(),
                ODER => oder::probes(),
                PETRA => petra::probes(),
                PARIS => paris::probes(),
                QUARRY => quarry::probes(),
                SANTA_MONICA => santa_monica::probes(),
                PALOS_VERDES => palos_verdes::probes(),
                ALPINE => alpine::probes(),
                ARENA => arena::probes(),
                COVE => cove::probes(),
                WADI => wadi::probes(),
                FROST => frost::probes(),
                FORGE => forge::probes(),
                KILN => kiln::probes(),
                RIDGE => ridge::probes(),
                LODE => lode::probes(),
                KARST => karst::probes(),
                RANCH => ranch::probes(),
                DOCK => dock::probes(),
                FJORD => fjord::probes(),
                _ => campus::probes(),
            };
            for (a, b) in open {
                let n = (a.distance(b) * 2.0) as usize;
                for k in 0..=n {
                    let q = a.lerp(b, k as f32 / n as f32);
                    assert!(free(q, 0.6), "{w}: way from {a:.0} to {b:.0} is shut at {q:.1}");
                }
                assert!(solid::stop_at(a, b).is_none(), "{w}: {a} to {b} is stopped");
            }
            for q in shut {
                assert!(solid::is_solid(q), "{w}: {q} ought to be solid");
            }
        });
    }

    /// Why a vehicle can't drive a round; `trees` are the ones it must avoid.
    fn bad_round(p: &Place, c: Vec2, r: f32, trees: bool, loose: f32) -> bool {
        let pad = vec2(active_pad().0.x, active_pad().0.z);
        let n = (r * 1.6) as usize;
        let at = |k: usize, off: f32| c + Vec2::from_angle(k as f32 / n as f32 * std::f32::consts::TAU) * (r + off);
        let home = p.height(c.x, c.y) - active_pad().0.y;
        if home.abs() > 30.0 || c.distance(pad) < r + 24.0 || c.abs().max_element() + r > p.plan.half - 30.0 {
            return true;
        }
        // as far to the side as one that flees gets
        let side = if r > 13.0 { 8.0 } else { 0.0 };
        [-side, 0.0, side].iter().any(|&off| {
            (0..n).any(|k| {
                let (a, b) = (at(k, off), at(k + 1, off));
                let (y, z) = (p.height(a.x, a.y), p.height(b.x, b.y));
                let q = Vec3::new(a.x, y, a.y);
                (y - z).abs() > 0.42 * loose * a.distance(b)
                    || (p.height(a.x + 1.5, a.y) - p.height(a.x - 1.5, a.y)).hypot(p.height(a.x, a.y + 1.5) - p.height(a.x, a.y - 1.5)) > 1.3 * loose
                    || p.blocks(q + Vec3::Y * 6.0, q + Vec3::Y * 1.9, 1.8, 0.0)
                    // (boulders between those points)
                    || WORLDS[p.kind] == DOCK && (0..40).any(|i| {
                        let m = a.lerp(b, (i / 4) as f32 * 0.1);
                        p.is_solid(Vec3::new(m.x, p.height(m.x, m.y) + 0.8 + 0.3 * (i % 4) as f32, m.y))
                    })
                    || p.streams(q + Vec3::Y * 0.1)
                    || (p.floor(q + Vec3::Y * 1.5) - y).abs() > 0.3
                    || (p.kind == 1 && y < 3.0)
                    // (a fjord is mostly water, and nobody drives over quays)
                    || (WORLDS[p.kind] == FJORD && (y < 0.5 || p.tris.hit(q + Vec3::Y * 1.2, Vec3::new(b.x, z + 1.2, b.y)).is_some() || p.tris.below(a.x, a.y, 1e6, true).is_some_and(|t| t > y + 0.5)))
                    // not on the quays, on the road or between the feet of the tower
                    || (p.kind == 5 && (y < 0.3 || p.plan.shape.dust(a.x, a.y).is_none_or(|d| d < 0.08) || a.distance(vec2(0.0, -150.0)) < 95.0))
                    // (not through halls: only a few points of a round are looked at)
                    || ((p.kind == 3 || WORLDS[p.kind] == COVE) && (y < 1.0 || p.tris.hit(q + Vec3::Y * 1.2, Vec3::new(b.x, z + 1.2, b.y)).is_some() || p.tris.below(a.x, a.y, 1e6, true).is_some_and(|t| t > y + 0.5)))
                    || (WORLDS[p.kind] == FORGE || WORLDS[p.kind] == KILN || WORLDS[p.kind] == RIDGE || WORLDS[p.kind] == LODE || WORLDS[p.kind] == KARST || WORLDS[p.kind] == RANCH || WORLDS[p.kind] == DOCK) && (WORLDS[p.kind] == DOCK && y < 1.0 || p.tris.hit(q + Vec3::Y * 1.2, Vec3::new(b.x, z + 1.2, b.y)).is_some() || p.tris.below(a.x, a.y, 1e6, true).is_some_and(|t| t > y + 0.5))
                    || trees && p.plan.trees.iter().any(|t| vec2(t.0.x, t.0.z).distance(a) < t.1 * 0.7 + 1.0)
            })
        })
    }

    #[test]
    #[ignore]
    fn find_rounds() {
        let mut out = String::from("[\n");
        each(|w, p, _| {
            if !crate::local::allowed(w, 2) {
                out += "    &[],\n";
                return;
            }
            let (pad, mut seed, mut done) = (active_pad().0, if w == DOCK { 1_000_007 } else { 7i32 }, Vec::<(Vec2, f32)>::new());
            let mut rnd = || {
                seed += 1;
                hash3(seed, 5, 9)
            };
            out += "    &[";
            for i in 0..net::proto::TARGETS as usize {
                let small = (12..18).contains(&i) || i >= 24;
                let found = (0..60_000).find_map(|k| {
                    let k = k as f32 / 60_000.0;
                    let r = if small { 7.0 + 5.0 * rnd() } else if w == COVE { mix(13.0, 9.0, k) + 14.0 * rnd() * (1.0 - k).powi(3) } else { mix(20.0, 14.0, k) + 22.0 * rnd() * (1.0 - k) };
                    let c = vec2(pad.x, pad.z) + Vec2::from_angle(rnd() * std::f32::consts::TAU) * (30.0 + (120.0 + 430.0 * k) * rnd());
                    let (c, r) = (c.round(), r.round());
                    let apart = done.iter().all(|d| d.0.distance(c) > if k < 0.5 { 0.8 * (d.1 + r) } else { 12.0 });
                    (apart && !bad_round(p, c, r, k < 0.6, 1.0 + 0.4 * k)).then_some((c, r))
                });
                let (c, r) = found.unwrap_or_else(|| panic!("{w}: no round for {i}"));
                done.push((c, r));
                out += &format!("({}, {}, {}), ", c.x, c.y, r);
            }
            out += "],\n";
            println!("T {w}: farthest {:.0} m", done.iter().map(|d| d.0.distance(vec2(pad.x, pad.z))).fold(0.0, f32::max));
        });
        std::fs::write("src/places/rounds.in", out + "]\n").unwrap();
    }

    #[test]
    fn kamikaze_targets_have_open_ground() {
        each(|w, p, _| {
            if !crate::local::allowed(w, 2) {
                return assert!(ROUNDS[p.kind].is_empty());
            }
            assert_eq!(ROUNDS[p.kind].len(), net::proto::TARGETS as usize);
            for &(x, z, r) in ROUNDS[p.kind] {
                assert!(!bad_round(p, vec2(x as f32, z as f32), r as f32, false, 1.4), "{w}: round at {x} {z}, radius {r}");
            }
            let mut terr = Terrain { h: p.ground.clone() };
            let mut l = spawn_kamikaze_targets(active_pad().0, &terr, 5);
            let wet = |q: Vec3| p.streams(q) || p.kind == 1 && q.y < 1.0 || p.kind == 3 && q.y < -0.5 || p.kind == 5 && q.y < -5.0 || (w == COVE || w == DOCK) && q.y < 0.3;
            for _ in 0..600 {
                step_kamikaze_targets(&mut l, &terr, 0.1);
                for t in &l {
                    assert!(!solid::is_solid(t.pos + Vec3::Y) && !wet(t.pos), "{w}: {:?} at {:.2}, height {} under {} solid {} grid {} round {} {}", t.kind, t.pos, p.height(t.pos.x, t.pos.z), terr.under(t.pos + Vec3::Y * 0.5), solid::is_solid(t.pos + Vec3::Y), p.grid(t.pos.x, t.pos.z), t.center, t.rx);
                    assert!((t.pos.y - terr.under(t.pos + Vec3::Y * 0.5)).abs() < 2.5, "{w}: {:?} hangs at {:.2}, height {} floor {} solid {} rock {}", t.kind, t.pos, p.height(t.pos.x, t.pos.z), p.floor(t.pos), p.is_solid(t.pos + Vec3::Y * 0.5), p.is_rock(t.pos.x, t.pos.z));
                }
            }
            // a blast gets the vehicle and the tree, not the ground
            let (was, at) = (terr.h.clone(), l[0].pos);
            let mut trees = obstacles().unwrap();
            // (those of the quarry are part of the map)
            let any = !trees.is_empty();
            trees.iter_mut().take(1).for_each(|t| t.p = at + Vec3::X * 2.0);
            let mut relief = Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None };
            let mut rocks = Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None };
            let n = kamikaze_detonate_world(
                at, crate::boom::Style::PLAIN, &mut crate::boom::Fx::new(), &mut Vec::new(), &mut 3, &mut trees, &mut [], &mut p.plan.water.clone(), &mut Vec::new(), &mut Vec::new(), &mut l,
                &mut rocks, &mut terr, &mut relief, None, None, &mut Vec::new(), false, 0.0, &mut false, &mut false,
            );
            assert!(n > any as _ && !l[0].alive && trees.first().is_none_or(|t| t.broken()) && terr.h == was, "{w}: {n}");
        });
    }

    #[test]
    fn nothing_floats_or_drowns() {
        each(|w, p, _| {
            assert!((300..=1200).contains(&p.plan.trees.len()) || modern(w).is_some(), "{w}: {} trees", p.plan.trees.len());
            for (q, r, _) in &p.plan.trees {
                let h = p.height(q.x, q.z);
                assert!((h - q.y).abs() < 1.6 + r * 0.8, "{w}: tree at {q:.1}, ground {h:.1}");
                assert!(!p.streams(*q) && !(w == ETRETAT && q.y < 1.0), "{w}: tree in the water at {q:.0}");
            }
            // buildings reach the ground: no foot hangs in the air
            let n = p.tris.built as usize;
            assert!(p.tris.t.len() > n + 1000, "{w}: no buildings");
            assert!(p.parts.iter().all(|m| m.mesh.vertices.len() < 65_536 && m.mesh.vertices.iter().all(|v| v.position.is_finite())));
            // no strip without ground where grid and rock meet
            for s in (0..p.rock.len()).filter(|&s| p.rock[s]) {
                let o = p.corner(s);
                for k in 0..64 {
                    let (a, b) = (k as f32 * 0.5 + 0.13, 0.02 + 0.5 * hash3(k, s as i32, 4));
                    for q in [vec2(a, b), vec2(a, TILE - b), vec2(b, a), vec2(TILE - b, a)] {
                        let q = o + q;
                        let (h, f) = (p.height(q.x, q.y), p.floor(Vec3::new(q.x, p.height(q.x, q.y) + 0.2, q.y)));
                        assert!((h - f).abs() < 0.6 || f > h, "{w}: at {q} the ground is {h}, the floor {f}");
                    }
                }
            }
            // the ground is closed: from high above one always lands on it
            for k in 0..4000 {
                let (x, z) = (hash3(k, 1, 1), hash3(k, 2, 1));
                let at = |f: f32| (f * 2.0 - 1.0) * (p.plan.half - 10.0);
                let q = vec2(at(x), at(z));
                let h = p.height(q.x, q.y);
                let r = p.plan.relief.at(q.x, q.y);
                // (the valley below the dam of FROST is dug out of the lake)
                let deep = if w == FROST && q.y > 380.0 { 40.0 } else { 14.0 };
                assert!(h > r - deep || p.is_rock(q.x, q.y), "{w}: ground at {q} is {h}, data say {r}");
                assert!(h > -160.0 && h < 750.0, "{w}: hole at {q}: {h}");
            }
        });
    }
}

/// What leaves out triangles that are far off gives the answers of what looks at all.
#[cfg(test)]
#[test]
fn leaving_out_changes_no_answer() {
    let _g = crate::TEST_GLOBALS.lock().unwrap_or_else(|e| e.into_inner());
    for world in WORLDS {
        if std::env::var("PL_ONLY").is_ok_and(|o| o != world) {
            continue;
        }
        let p = Place::load(world);
        let t = &p.tris;
        let (mut looked, mut all, mut met) = (0, 0, [0; 5]);
        let mut full: Vec<usize> = (0..t.first.len() - 1).filter(|&b| t.first[b + 1] > t.first[b]).collect();
        full.sort_by_key(|&b| std::cmp::Reverse(t.first[b + 1] - t.first[b]));
        for k in 0..6000 {
            // half of them in the fullest boxes, half anywhere
            let rnd = |j: i32| hash3(k, j, 7);
            let b = full[(rnd(0) * if k % 2 == 0 { full.len().min(40) } else { full.len() } as f32) as usize];
            let i = t.list[t.first[b] as usize + (rnd(1) * (t.first[b + 1] - t.first[b]) as f32) as usize];
            let [a, b, c] = t.corners(i);
            let on = a.lerp(b, rnd(2)).lerp(c, rnd(3));
            let far = [0.02, 0.3, 1.5, 6.0][k as usize / 2 % 4];
            let off = |j: i32| (vec3(rnd(j), rnd(j + 1), rnd(j + 2)) - 0.5) * 2.0;
            let (q, r) = (on + off(4) * far, on + off(8) * far * 8.0);
            let r = if k % 5 == 0 { q + (r - q).normalize_or(Vec3::Y) * 220.0 } else { r };
            let ask = || {
                let bits = |v: Vec3| v.to_array().map(f32::to_bits);
                (
                    t.below(q.x, q.z, q.y, true).map(f32::to_bits),
                    t.inside(q),
                    (t.gap(q, 0.75).to_bits(), t.gap(q, 3.0).to_bits()),
                    [0.02, 0.3, 1.3].map(|r| t.push_out(q, r).map(|(n, d)| (bits(n), d.to_bits()))),
                    t.hit(q, r).map(f32::to_bits),
                    (p.is_solid(q), p.floor(q).to_bits(), p.blocks(q, q + (r - q).clamp_length_max(6.0), 0.75, 1.3)),
                )
            };
            work::take();
            let quick = ask();
            looked += work::take();
            work::ALL.with(|a| a.set(true));
            let slow = ask();
            work::ALL.with(|a| a.set(false));
            all += work::take();
            assert_eq!(quick, slow, "{world}: at {q}, to {r}");
            met = [met[0] + quick.0.is_some() as u32, met[1] + quick.1 as u32, met[2] + (quick.2.0 != 0.75f32.to_bits()) as u32, met[3] + quick.3[1].is_some() as u32, met[4] + quick.4.is_some() as u32];
        }
        println!("T {world}: {} looked at, {} without it, met {met:?}", looked / 6000, all / 6000);
        assert!(met.iter().all(|&m| m > 60) && looked < all, "{world}: {met:?}");
    }
}
