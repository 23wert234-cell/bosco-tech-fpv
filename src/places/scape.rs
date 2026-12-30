//! What maps of the modern look on surveyed ground have in common: the ground
//! in two squares with the country around, level places and ways on it, rock
//! faces, woods, boulders and grass (data: tools/look_land.py).
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use crate::look::kit::{v3, Kind, Kit};
use crate::look::parts::{dice, fir, herb, prop, stone, tree, tuft, tussock};
use crate::look::{Ground, Scene, Style, ASPHALT, CLIFF, GRASS, GRAVEL};

pub const HALF: f32 = 512.0;

/// Level ground: middle, turn, half sizes, height, how far its bank reaches.
#[derive(Clone, Copy)]
pub struct Flat {
    pub x: f32,
    pub z: f32,
    pub yaw: f32,
    pub a: f32,
    pub b: f32,
    /// NAN: as high as the ground in its middle
    pub y: f32,
    pub rim: f32,
    /// how far it is trodden bare, 0..1
    pub worn: f32,
}

impl Flat {
    /// Metres outside of it.
    pub fn off(&self, x: f32, z: f32) -> f32 {
        let (s, c) = self.yaw.sin_cos();
        let (u, w) = (x - self.x, z - self.z);
        let (u, w) = (u * c - w * s, u * s + w * c);
        (u.abs() - self.a).max(0.0).hypot((w.abs() - self.b).max(0.0))
    }

    /// Whether it may be nearer than `r`, quickly told.
    fn close(&self, x: f32, z: f32, r: f32) -> bool {
        (x - self.x).abs().max((z - self.z).abs()) < self.a + self.b + r
    }

    /// A place in its own frame on the map.
    pub fn at(&self, u: f32, w: f32) -> Vec2 {
        let (s, c) = self.yaw.sin_cos();
        vec2(self.x + u * c + w * s, self.z - u * s + w * c)
    }
}

/// A road or path: its line, half its width, what it is made of and its
/// colour (0..255).
pub struct Way {
    pub line: Vec<Vec2>,
    pub w: f32,
    pub kind: u8,
    pub col: [f32; 3],
}

/// Ground somebody made: second material and its share, colour (0..255) and
/// how much of it covers the picture; `short`: mown or bare, nothing grows.
pub struct Own {
    pub kind: u8,
    pub share: f32,
    pub col: [f32; 3],
    pub much: f32,
    pub short: bool,
}

/// Nothing of that sort.
pub fn wild(_: Vec2) -> Option<Own> {
    None
}

pub struct Spec {
    /// its files in data/places
    pub name: &'static str,
    pub style: &'static Style,
    /// which plants, see `Kit::sheet`
    pub sheet: u8,
    pub flats: Vec<Flat>,
    pub ways: Vec<Way>,
    /// how far ledges stand out of rock faces, 1: metres
    pub crags: f32,
    /// how much of that a place gets, 0..1
    pub crag_at: fn(Vec2) -> f32,
    /// how much steep meadows are trodden into steps, 0..1
    pub treads: f32,
    /// puddles: middle, half sizes, turn (or `SQUARE`)
    pub pools: Vec<[f32; 5]>,
    /// where walls came down more stones lie: middle, radius
    pub rubble: Vec<[f32; 3]>,
    /// no trees here: middle, radius
    pub clear: Vec<[f32; 3]>,
    /// loose stones on a square metre of bare ground, and their colour
    pub stones: (f32, [f32; 3]),
    /// second material by colour (0..255), slope (1: level) and place
    pub kind: fn([f32; 3], f32, Vec2) -> (u8, f32),
    pub own: fn(Vec2) -> Option<Own>,
    /// how much lower the ground lies below something built, in metres
    pub dig: fn(Vec2) -> f32,
    /// the ground is nowhere higher than this
    pub cap: fn(Vec2) -> f32,
    /// what trees are firs, 0..1
    pub firs: f32,
    pub grass: bool,
    pub sharp: (Vec3, Vec3),
    /// woods, meadows and bare rock of the country around
    pub around: [[f32; 3]; 3],
    /// from which height on it is bare
    pub bare: f32,
    /// level water: height, x and z from and to
    pub lakes: Vec<[f32; 5]>,
}

/// Grass where it is green, rock where it is steep, loose stones else.
pub fn meadow(c: [f32; 3], steep: f32, _: Vec2) -> (u8, f32) {
    let green = smooth(-6.0, 7.0, c[1] - (c[0] + c[2]) * 0.5);
    if steep > 1.55 || steep > 1.30 && green < 0.6 {
        (CLIFF, 1.0)
    } else if green > 0.3 {
        (GRASS, green)
    } else {
        (GRAVEL, smooth(16.0, 4.0, c[0] - c[2]))
    }
}

/// All there is about a place, unpacked on all cores.
pub struct Data {
    pub near: Relief,
    pub land: Relief,
    pub wide: Relief,
    far: Relief,
    pics: [(usize, Vec<u8>); 3],
    pub j: serde_json::Value,
}

pub fn data(name: &str) -> Data {
    enum One {
        R(Relief),
        P((usize, Vec<u8>)),
        J(serde_json::Value),
    }
    let _p = crate::phase::phase("    plan: data");
    let made = spread(&[0, 1, 2, 3, 4, 5, 6, 7], |k| match k {
        0 => One::R(Relief::load(&format!("{name}_land"))),
        1 => One::P(picture(name)),
        2 => One::P(picture(&format!("{name}_land"))),
        3 => One::R(Relief::load(name)),
        4 => One::P(picture(&format!("{name}_wide"))),
        5 => One::R(Relief::load(&format!("{name}_wide"))),
        6 => One::R(Relief::load(&format!("{name}_far"))),
        _ => One::J(read_json(name)),
    });
    let (mut r, mut p, mut j) = (Vec::new(), Vec::new(), serde_json::Value::Null);
    for m in made {
        match m {
            One::R(q) => r.push(q),
            One::P(q) => p.push(q),
            One::J(q) => j = q,
        }
    }
    let [land, near, wide, far] = <[Relief; 4]>::try_from(r).ok().unwrap();
    Data { near, land, wide, far, pics: p.try_into().unwrap(), j }
}

fn picture(name: &str) -> (usize, Vec<u8>) {
    std::fs::read(format!("data/places/{name}.jpg")).ok().and_then(|b| jpeg::decode(&b)).map_or_else(|| {
        eprintln!("look: no picture {name}");
        (1024, vec![128; 1024 * 1024 * 4])
    }, |(w, _, b)| (w, b))
}

/// Metres to a line on the ground.
pub fn off_line(line: &[Vec2], p: Vec2) -> f32 {
    line.windows(2).map(|w| {
        let d = w[1] - w[0];
        p.distance(w[0] + d * ((p - w[0]).dot(d) / d.length_squared()).clamp(0.0, 1.0))
    }).fold(f32::MAX, f32::min)
}

/// A way by squares of 16 m, for the many who ask how far it is.
struct Track {
    cells: Vec<Vec<[Vec2; 2]>>,
}

impl Track {
    const N: usize = 66;

    fn cell(v: f32) -> usize {
        ((v + HALF) / 16.0 + 1.0).clamp(0.0, Self::N as f32 - 1.0) as usize
    }

    fn new(w: &Way) -> Track {
        let r = w.w + 9.0;
        let mut cells = vec![Vec::new(); Self::N * Self::N];
        for l in w.line.windows(2) {
            let (a, b) = (l[0].min(l[1]) - r, l[0].max(l[1]) + r);
            for j in Self::cell(a.y)..=Self::cell(b.y) {
                for i in Self::cell(a.x)..=Self::cell(b.x) {
                    cells[j * Self::N + i].push([l[0], l[1]]);
                }
            }
        }
        Track { cells }
    }

    /// Metres to its middle, right up to 9 m from its edge.
    fn off(&self, p: Vec2) -> f32 {
        self.cells[Self::cell(p.y) * Self::N + Self::cell(p.x)].iter().map(|l| off_line(l, p)).fold(f32::MAX, f32::min)
    }
}

/// Ledges, gullies and beds in bare steep rock, which a survey sees smooth.
pub(super) fn crags(g: &mut Ground, s: &Spec) {
    if s.crags <= 0.0 {
        return;
    }
    let (n, e) = (g.n, (4.0 / g.cell) as usize);
    let rows: Vec<usize> = (0..=n).collect();
    let q = &*g;
    let tracks: Vec<Track> = s.ways.iter().map(Track::new).collect();
    let made = spread(&rows, |&j| (0..=n).map(|i| {
        let (x, z, h) = (q.lo.x + i as f32 * q.cell, q.lo.y + j as f32 * q.cell, q.h[j * (n + 1) + i]);
        let steep = 1.0 / q.normal(i, j, e).y;
        if steep < 1.25 || s.lakes.iter().any(|l| h < l[0] + 1.5) {
            return h;
        }
        let rim = i.min(j).min(n - i).min(n - j) as f32 * q.cell;
        let off = s.flats.iter().filter(|f| f.close(x, z, 14.0)).map(|f| f.off(x, z)).fold(f32::MAX, f32::min);
        let road = s.ways.iter().zip(&tracks).map(|(w, t)| t.off(vec2(x, z)) - w.w).fold(f32::MAX, f32::min);
        let bare = smooth(1.25, 1.65, steep) * smooth(2.0, 14.0, rim) * smooth(5.0, 14.0, off) * smooth(2.0, 7.0, road) * s.crags;
        if bare <= 0.0 {
            return h;
        }
        let bare = bare * (s.crag_at)(vec2(x, z));
        if bare <= 0.0 {
            return h;
        }
        let bed = h + 0.14 * x - 0.20 * z + 4.5 * noise2(x / 37.0, z / 37.0, 61.0) + 1.1 * noise2(x / 7.0, z / 7.0, 62.0);
        let ledge = |thick: f32| {
            let t = bed / thick;
            (smooth(0.28, 0.78, t - t.floor()) - (t - t.floor())) * thick
        };
        let gully = noise2(x / 13.0 + h / 60.0, z / 13.0, 64.0);
        let deep = noise2(x / 34.0 + h / 90.0, z / 34.0, 66.0);
        h + bare * (ledge(7.3) * 0.7 + ledge(2.9) * 0.6 + 3.0 * (deep.abs() * 2.2 - 0.7).min(0.4) + 1.6 * (gully.abs() * 2.0 - 0.6).min(0.5) + 0.5 * noise2(x / 3.1, z / 3.1, 65.0))
    }).collect::<Vec<f32>>());
    g.h = made.concat();
}

/// Cattle tread small steps into steep meadows, along the slope.
fn treads(g: &mut Ground, s: &Spec) {
    if s.treads <= 0.0 {
        return;
    }
    let n = g.n;
    let rows: Vec<usize> = (0..=n).collect();
    let q = &*g;
    let every = (1.0 / q.cell) as usize;
    let made = spread(&rows, |&j| (0..=n).map(|i| {
        let h = q.h[j * (n + 1) + i];
        let (x, z) = (q.lo.x + i as f32 * q.cell, q.lo.y + j as f32 * q.cell);
        let edge = 400.0 - x.abs().max(z.abs());
        let steep = 1.0 / q.normal(i, j, 2 * every).y;
        let much = smooth(1.05, 1.16, steep) * smooth(1.62, 1.40, steep) * smooth(0.0, 60.0, edge) * s.treads;
        if much <= 0.0 {
            return h;
        }
        let much = much * smooth(-0.35, 0.35, noise2(x / 41.0, z / 41.0, 71.0));
        if much <= 0.0 {
            return h;
        }
        const HIGH: f32 = 1.5;
        let p = h / HIGH + 0.9 * noise2(x / 34.0, z / 34.0, 72.0) + 0.28 * noise2(x / 6.5, z / 6.5, 73.0);
        let f = p - p.floor();
        h + HIGH * much * (smooth(0.32, 0.80, f) - f) * 0.62
    }).collect::<Vec<f32>>());
    g.h = made.concat();
}

/// Level places and roads.
fn shape(g: &mut Ground, s: &Spec) {
    let n = g.n;
    let c = |v: f32| (v.max(0.0) as usize).min(n);
    for f in &s.flats {
        let r = f.a.hypot(f.b) + f.rim + 1.0;
        for j in c((f.z - r - g.lo.y) / g.cell)..=c((f.z + r - g.lo.y) / g.cell) {
            for i in c((f.x - r - g.lo.x) / g.cell)..=c((f.x + r - g.lo.x) / g.cell) {
                let d = f.off(g.lo.x + i as f32 * g.cell, g.lo.y + j as f32 * g.cell);
                if d < f.rim {
                    let k = j * (n + 1) + i;
                    g.h[k] = mix(g.h[k], f.y, smooth(f.rim, 0.8, d));
                }
            }
        }
    }
    for w in &s.ways {
        // level across, as high as the ground along its middle
        let line = resample(&w.line, 1.5);
        let up: Vec<f32> = line.iter().map(|p| g.at(p.x, p.y)).collect();
        let up: Vec<f32> = (0..up.len()).map(|i| { let q = &up[i.saturating_sub(4)..(i + 5).min(up.len())]; q.iter().sum::<f32>() / q.len() as f32 }).collect();
        let mut best = std::collections::HashMap::new();
        let r = w.w + 3.0;
        for (p, y) in line.iter().zip(&up) {
            for j in c((p.y - r - g.lo.y) / g.cell)..=c((p.y + r - g.lo.y) / g.cell) {
                for i in c((p.x - r - g.lo.x) / g.cell)..=c((p.x + r - g.lo.x) / g.cell) {
                    let d = vec2(g.lo.x + i as f32 * g.cell, g.lo.y + j as f32 * g.cell).distance(*p);
                    let e = best.entry(j * (n + 1) + i).or_insert((d, *y));
                    if d < e.0 {
                        *e = (d, *y);
                    }
                }
            }
        }
        for (k, (d, y)) in best {
            let q = vec2(g.lo.x + (k % (n + 1)) as f32 * g.cell, g.lo.y + (k / (n + 1)) as f32 * g.cell);
            if s.flats.iter().all(|f| f.off(q.x, q.y) > 0.5) {
                g.h[k] = mix(g.h[k], y, smooth(r, w.w, d) * 0.92);
            }
        }
    }
    for l in &s.pools {
        let (y, r) = (g.at(l[0], l[1]) - 0.03, l[2].max(l[3]) * 1.6);
        for j in c((l[1] - r - g.lo.y) / g.cell)..=c((l[1] + r - g.lo.y) / g.cell) {
            for i in c((l[0] - r - g.lo.x) / g.cell)..=c((l[0] + r - g.lo.x) / g.cell) {
                let k = j * (n + 1) + i;
                let t = smooth(1.35, 0.85, in_pool(l, vec2(g.lo.x + i as f32 * g.cell, g.lo.y + j as f32 * g.cell)));
                g.h[k] = mix(g.h[k], y, t);
            }
        }
    }
}

/// Room for floors that lie on the ground.
fn dig(g: &mut Ground, s: &Spec) {
    let n = g.n;
    let rows: Vec<usize> = (0..=n).collect();
    let q = &*g;
    let made = spread(&rows, |&j| (0..=n).map(|i| {
        let p = vec2(q.lo.x + i as f32 * q.cell, q.lo.y + j as f32 * q.cell);
        let h = (q.h[j * (n + 1) + i] - (s.dig)(p)).min((s.cap)(p));
        // a frozen lake is a plain, not its bed; snow was blown over it
        match s.lakes.iter().find(|l| s.style.snow && h < l[0] && p.x > l[1] && p.x < l[3] && p.y > l[2] && p.y < l[4]) {
            Some(l) if (s.cap)(p) > l[0] - 0.1 => l[0] + 0.02 + 0.10 * (1.0 - swept(p)) * (0.6 + 0.4 * noise2(p.x / 5.0, p.y / 3.0, 57.0)),
            _ => h,
        }
    }).collect::<Vec<f32>>());
    g.h = made.concat();
}

/// Where the wind keeps the ice of a lake bare, 0..1: long patches across.
fn swept(p: Vec2) -> f32 {
    let q = vec2(p.x * 0.8 + p.y * 0.6, p.y * 0.8 - p.x * 0.6);
    smooth(0.02, 0.42, noise2(q.x / 34.0, q.y / 15.0, 59.0) + 0.45 * noise2(q.x / 9.0, q.y / 4.0, 60.0))
}

/// Turn of a pool with corners: a field under water.
pub const SQUARE: f32 = 100.0;

/// Below 1 inside a puddle.
fn in_pool(l: &[f32; 5], p: Vec2) -> f32 {
    let (x, z) = (p.x - l[0], p.y - l[1]);
    if x.abs().max(z.abs()) > 2.0 * l[2].max(l[3]) {
        return 9.0;
    }
    if l[4] == SQUARE {
        return 0.85 * (x.abs() / l[2]).max(z.abs() / l[3]) + 0.05 * noise2(p.x / 1.7, p.y / 1.7, 5.0);
    }
    let (s, c) = l[4].sin_cos();
    ((x * c + z * s) / l[2]).hypot((z * c - x * s) / l[3]) + 0.35 * noise2(p.x / 1.7, p.y / 1.7, 5.0)
}

/// Colours of the ways, and the second material for every corner.
fn paint(g: &mut Ground, s: &Spec) {
    let m = g.air_n;
    let c = g.n as f32 * g.cell / m as f32;
    let tracks: Vec<Track> = s.ways.iter().map(Track::new).collect();
    for (w, track) in s.ways.iter().zip(&tracks) {
        let (lo, hi) = w.line.iter().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |b, p| (b.0.min(*p), b.1.max(*p)));
        let i = |v: f32| ((v / c).max(0.0) as usize).min(m);
        let r = w.w + 2.0;
        let rows: Vec<usize> = (i(lo.y - r - g.lo.y)..i(hi.y + r - g.lo.y)).collect();
        let cols = i(lo.x - r - g.lo.x)..i(hi.x + r - g.lo.x);
        let q = &*g;
        let made = spread(&rows, |&j| {
            let mut new = Vec::new();
            for i in cols.clone() {
                let p = vec2(q.lo.x + (i as f32 + 0.5) * c, q.lo.y + (j as f32 + 0.5) * c);
                let d = track.off(p);
                if d > w.w + 2.0 {
                    continue;
                }
                let d = d + 0.5 * noise2(p.x / 1.9, p.y / 1.9, 51.0) + 0.25 * noise2(p.x / 0.6, p.y / 0.6, 52.0);
                let t = smooth(w.w + 0.35, w.w - 0.35, d) * 0.9;
                if t > 0.0 {
                    // grass between the wheels
                    let v = 1.0 + 0.10 * noise2(p.x / 3.0, p.y / 3.0, 53.0);
                    let k = (j * m + i) * 4;
                    new.push((k, [0, 1, 2].map(|n| mix(q.air[k + n] as f32, w.col[n] * v, t).clamp(0.0, 255.0) as u8)));
                }
            }
            new
        });
        for (k, c) in made.into_iter().flatten() {
            g.air[k..k + 3].copy_from_slice(&c);
        }
    }
    // trodden earth shows where people and cattle go
    for f in s.flats.iter().filter(|f| f.worn > 0.0) {
        let r = f.a.hypot(f.b) + 4.0;
        let i = |v: f32| ((v / c).max(0.0) as usize).min(m);
        for j in i(f.z - r - g.lo.y)..i(f.z + r - g.lo.y) {
            for i in i(f.x - r - g.lo.x)..i(f.x + r - g.lo.x) {
                let p = vec2(g.lo.x + (i as f32 + 0.5) * c, g.lo.y + (j as f32 + 0.5) * c);
                let rough = noise2(p.x / 1.7, p.y / 1.7, 54.0) + 0.6 * noise2(p.x / 0.7, p.y / 0.7, 55.0);
                let t = f.worn * 0.8 * smooth(2.6, -0.4, f.off(p.x, p.y) + 1.3 * rough) * (0.75 + 0.35 * noise2(p.x / 4.5, p.y / 4.5, 56.0));
                for (n, q) in [128.0, 113.0, 92.0].into_iter().enumerate() {
                    let a = &mut g.air[(j * m + i) * 4 + n];
                    *a = mix(*a as f32, q, t.clamp(0.0, 1.0)) as u8;
                }
            }
        }
    }
    // what was laid out
    let rows: Vec<usize> = (0..m).collect();
    let q = &*g;
    let made = spread(&rows, |&j| (0..m).filter_map(|i| {
        let p = vec2(q.lo.x + (i as f32 + 0.5) * c, q.lo.y + (j as f32 + 0.5) * c);
        let o = (s.own)(p)?;
        let k = (j * m + i) * 4;
        Some((k, [0, 1, 2].map(|n| mix(q.air[k + n] as f32, o.col[n], o.much).clamp(0.0, 255.0) as u8)))
    }).collect::<Vec<_>>());
    for (k, c) in made.into_iter().flatten() {
        g.air[k..k + 3].copy_from_slice(&c);
    }
    if s.style.dry {
        // earth, straw and dark bushes by turns; the bushes are those of `scrub`
        let q = &*g;
        let made = spread(&rows, |&j| (0..m).filter_map(|i| {
            let p = vec2(q.lo.x + (i as f32 + 0.5) * c, q.lo.y + (j as f32 + 0.5) * c);
            if (s.own)(p).is_some() {
                return None;
            }
            let k = (j * m + i) * 4;
            let v = noise2(p.x / 2.2, p.y / 2.2, 93.0) * 0.5 + noise2(p.x / 13.0, p.y / 13.0, 92.0) * 0.5;
            if s.style.gold {
                // (the picture was taken through haze)
                let a = [0, 1, 2].map(|n| q.air[k + n] as f32);
                let warm = smooth(6.0, 34.0, a[0] - a[2]);
                let n = |s: f32, k: f32| noise2(p.x / s, p.y / s, k);
                let v = 0.5 + 0.5 * n(23.0, 95.0) + 0.45 * n(5.0, 96.0) + 0.5 * n(1.5, 97.0);
                let bare = 0.55 * smooth(0.25, 0.60, 0.6 * n(3.4, 98.0) + 0.5 * n(1.1, 99.0) + 0.3 * n(29.0, 91.0));
                let light = (a[0] * 0.3 + a[1] * 0.6 + a[2] * 0.1) / 118.0;
                return Some((k, [0, 1, 2].map(|n| {
                    let gold = mix([164.0, 147.0, 112.0][n], [206.0, 190.0, 148.0][n], v.clamp(0.0, 1.0)) * (0.45 + 0.55 * light);
                    let gold = mix(gold, [150.0, 128.0, 100.0][n], bare);
                    mix(a[n] * 1.12, gold, 0.25 + 0.65 * warm).clamp(0.0, 255.0) as u8
                })));
            }
            let (earth, straw, bush) = (0.45 * smooth(-0.02, -0.35, v), 0.42 * smooth(0.0, 0.35, v), 0.62 * brush(p));
            let of = |n: usize| {
                let a = mix(q.air[k + n] as f32, [128.0, 106.0, 82.0][n], earth);
                mix(mix(a, [140.0, 128.0, 84.0][n], straw), [70.0, 77.0, 46.0][n], bush) as u8
            };
            Some((k, [of(0), of(1), of(2)]))
        }).collect::<Vec<_>>());
        for (k, c) in made.into_iter().flatten() {
            g.air[k..k + 3].copy_from_slice(&c);
        }
    }
    if s.style.wild {
        // the picture was taken through haze: greener, then clumps, straw and
        // spots of earth; in ploughed fields weeds
        let q = &*g;
        let made = spread(&rows, |&j| (0..m).filter_map(|i| {
            let p = vec2(q.lo.x + (i as f32 + 0.5) * c, q.lo.y + (j as f32 + 0.5) * c);
            let much = 1.0 - (s.own)(p).map_or(0.0, |o| o.much);
            if much <= 0.0 {
                return None;
            }
            let k = (j * m + i) * 4;
            let a = [0, 1, 2].map(|n| q.air[k + n] as f32);
            let green = smooth(-3.0, 7.0, a[1] - (a[0] + a[2]) * 0.5);
            let n = |s: f32, k: f32| noise2(p.x / s, p.y / s, k);
            let (wide, mid, fine) = (n(19.0, 92.0), n(5.3, 93.0), n(1.7, 94.0));
            // drier on what rises
            let straw = smooth(-0.05, 0.55, 0.7 * wide + 0.5 * mid + 0.35 * fine);
            let lush = smooth(0.05, 0.6, 0.6 * n(9.0, 95.0) + 0.5 * n(2.6, 96.0) - 0.4 * wide);
            let earth = smooth(0.34, 0.62, 0.55 * mid + 0.55 * fine + 0.25 * n(31.0, 97.0));
            let light = (a[0] * 0.3 + a[1] * 0.6 + a[2] * 0.1) / 100.0;
            let of = |n: usize| {
                let grass = mix(mix([88.0, 96.0, 64.0][n], [134.0, 124.0, 92.0][n], 0.75 * straw), [64.0, 79.0, 46.0][n], 0.7 * lush) * (0.55 + 0.45 * light);
                let soil = mix(a[n], [104.0, 88.0, 68.0][n], 0.35);
                let weeds = mix(soil, [92.0, 97.0, 66.0][n], 0.55 * smooth(0.0, 0.5, mid + 0.6 * fine));
                let v = mix(weeds, mix(grass, [112.0, 94.0, 70.0][n], 0.65 * earth), green) * (1.0 + 0.10 * fine);
                mix(a[n], v, much).clamp(0.0, 255.0) as u8
            };
            Some((k, [of(0), of(1), of(2)]))
        }).collect::<Vec<_>>());
        for (k, c) in made.into_iter().flatten() {
            g.air[k..k + 3].copy_from_slice(&c);
        }
    }
    if s.style.snow {
        // a frozen lake: here the wind left snow, there bare ice
        let q = &*g;
        let made = spread(&rows, |&j| (0..m).filter_map(|i| {
            let p = vec2(q.lo.x + (i as f32 + 0.5) * c, q.lo.y + (j as f32 + 0.5) * c);
            let h = q.h[((j as f32 + 0.5) * c / q.cell) as usize * (q.n + 1) + ((i as f32 + 0.5) * c / q.cell) as usize];
            if !s.lakes.iter().any(|l| h < l[0] + 0.14 && p.x > l[1] && p.x < l[3] && p.y > l[2] && p.y < l[4]) {
                return None;
            }
            let v = 1.0 + 0.05 * noise2(p.x / 9.0, p.y / 5.0, 58.0);
            Some(((j * m + i) * 4, [232.0 * v, 238.0 * v, 247.0 * v].map(|c| c.min(255.0) as u8)))
        }).collect::<Vec<_>>());
        for (k, c) in made.into_iter().flatten() {
            g.air[k..k + 3].copy_from_slice(&c);
        }
    }
    let n = g.n;
    let rows: Vec<usize> = (0..=n).collect();
    let q = &*g;
    let kinds = spread(&rows, |&j| (0..=n).map(|i| {
        let p = vec2(q.lo.x + i as f32 * q.cell, q.lo.y + j as f32 * q.cell);
        let f = |v: f32| ((v / c) as usize).min(m - 1);
        let a = (f(j as f32 * q.cell) * m + f(i as f32 * q.cell)) * 4;
        let col = [0, 1, 2].map(|k| q.air[a + k] as f32);
        let steep = 1.0 / q.normal(i, j, (1.0 / q.cell) as usize).y;
        // (asked for only where it counts)
        let known = ::core::cell::OnceCell::new();
        let rough = || *known.get_or_init(|| noise2(p.x / 1.7, p.y / 1.7, 54.0) + 0.6 * noise2(p.x / 0.7, p.y / 0.7, 55.0));
        let wet = s.pools.iter().map(|l| if s.style.mud { 0.60 * smooth(1.25, 0.20, in_pool(l, p)) } else { smooth(1.05, 0.72, in_pool(l, p)) }).fold(0.0, f32::max);
        // where the waves reach
        let wet = if s.style.dry && s.lakes.iter().any(|l| q.h[j * (n + 1) + i] < l[0] + 0.7) { wet.max(0.34 * smooth(0.55, 0.10, q.h[j * (n + 1) + i] + 0.16 * rough())) } else { wet };
        let wet = if s.style.snow && s.lakes.iter().any(|l| q.h[j * (n + 1) + i] < l[0] + 0.14 && p.x > l[1] && p.x < l[3] && p.y > l[2] && p.y < l[4]) { wet.max(0.9 * swept(p)).max(0.02) } else { wet };
        let wet = (wet * 255.0) as u8;
        if let Some(o) = (s.own)(p).filter(|o| o.much > 0.5 && (o.short || !s.style.snow || steep < 1.42)) {
            return (o.kind, (o.share.clamp(0.0, 1.0) * 255.0) as u8, wet);
        }
        // where grass ends there is bare earth before anything else begins
        let mut left = 1.0f32;
        for (w, t) in s.ways.iter().zip(&tracks) {
            let d = t.off(p) - w.w;
            if d > 3.0 {
                continue;
            }
            let d = d + 0.35 * rough();
            if d < 0.0 && steep < 1.4 {
                return (w.kind, (smooth(0.0, -0.7, d) * 225.0) as u8, wet);
            }
            left = left.min(smooth(0.0, 1.3, d));
        }
        for f in s.flats.iter().filter(|f| f.worn > 0.0) {
            let d = if f.close(p.x, p.y, 5.5) { f.off(p.x, p.y) } else { f32::MAX };
            if d < 5.5 {
                left = left.min(1.0 - f.worn * smooth(2.6, -0.4, d + 1.3 * rough()));
            }
        }
        // washed stones along a lake
        let h = q.h[j * (n + 1) + i];
        if steep < 1.5 && !s.style.rocky && s.lakes.iter().any(|l| h < l[0] + 1.2 && h < l[0] + 0.45 + 0.35 * rough() && p.x > l[1] - 3.0 && p.x < l[3] + 3.0 && p.y > l[2] - 3.0 && p.y < l[4] + 3.0) {
            return (GRAVEL, 235, wet);
        }
        let (k, share) = (s.kind)(col, steep, p);
        (k, (share.clamp(0.0, 1.0) * if k == CLIFF { 1.0 } else { left } * 255.0) as u8, wet)
    }).collect::<Vec<_>>());
    g.kind = kinds.concat();
}

fn square(r: &mut Relief, pic: &mut (usize, Vec<u8>)) -> Ground {
    let n = r.w - 1;
    Ground { lo: vec2(r.x0, r.z0), n, cell: r.cell, h: std::mem::take(&mut r.h), kind: vec![(GRAVEL, 0, 0); (n + 1) * (n + 1)], air: std::mem::take(&mut pic.1), air_n: pic.0, under: None, lids: Vec::new(), wide: Vec::new(), wide_air: (0, Vec::new()) }
}

/// Both squares and the country around. Heights of `flats` that are not given
/// are filled in.
pub fn ground(d: &mut Data, s: &mut Spec) -> Ground {
    let _p = crate::phase::phase("    plan: ground");
    let mut land = square(&mut d.land, &mut d.pics[1]);
    let mut near = square(&mut d.near, &mut d.pics[0]);
    if land.n != 1024 || near.n != 512 {
        return near;
    }
    let n = land.n;
    // its rim lies on the straight lines of the country around
    for k in 0..land.h.len() {
        let (i, j) = (k % (n + 1), k / (n + 1));
        let e = i.min(j).min(n - i).min(n - j) as f32;
        if e < 24.0 {
            let (x, z) = (land.lo.x + i as f32, land.lo.y + j as f32);
            land.h[k] = mix(line(&d.wide, x, z, HALF, 8.0), land.h[k], smooth(0.0, 24.0, e));
        }
    }
    for f in &mut s.flats {
        if f.y.is_nan() {
            f.y = land.at(f.x, f.z);
        }
    }
    crags(&mut land, s);
    treads(&mut land, s);
    shape(&mut land, s);
    dig(&mut land, s);
    crags(&mut near, s);
    treads(&mut near, s);
    shape(&mut near, s);
    dig(&mut near, s);
    let n = near.n;
    for k in 0..near.h.len() {
        let (i, j) = (k % (n + 1), k / (n + 1));
        let e = i.min(j).min(n - i).min(n - j) as f32;
        if e < 24.0 {
            let (x, z) = (near.lo.x + i as f32 * 0.5, near.lo.y + j as f32 * 0.5);
            near.h[k] = mix(land.at(x, z), near.h[k], smooth(0.0, 24.0, e));
        }
    }
    for k in 0..1024 * 1024 {
        let (i, j) = (k % 1024, k / 1024);
        let e = i.min(j).min(1023 - i).min(1023 - j) as f32;
        if e < 72.0 {
            let c = land.colour(near.lo.x + (i as f32 + 0.5) * 0.25, near.lo.y + (j as f32 + 0.5) * 0.25);
            let t = smooth(0.0, 72.0, e);
            for (n, c) in c.into_iter().enumerate() {
                let a = &mut near.air[k * 4 + n];
                *a = mix(c, *a as f32, t) as u8;
            }
        }
    }
    // (only now: the rim would be painted twice)
    paint(&mut land, s);
    paint(&mut near, s);
    around(&mut near, &d.wide, &d.far, s);
    near.wide_air = std::mem::take(&mut d.pics[2]);
    near.under = Some(Box::new(land));
    near
}

/// The country around and the mountains.
fn around(g: &mut Ground, r: &Relief, f: &Relief, s: &Spec) {
    const W: f32 = 1280.0;
    let mut add = |lo: Vec2, n: usize, cell: f32, h: &dyn Fn(f32, f32) -> f32, hole: &dyn Fn(f32, f32) -> bool, far: bool| {
        let (mut v, mut t) = (Vec::new(), Vec::new());
        for j in 0..=n {
            for i in 0..=n {
                let (x, z) = (lo.x + i as f32 * cell, lo.y + j as f32 * cell);
                let y = h(x, z);
                let nr = v3(h(x - cell, z) - h(x + cell, z), 2.0 * cell, h(x, z - cell) - h(x, z + cell)).normalize();
                let k = noise2(x / 190.0, z / 190.0, 3.0) * 0.5 + 0.5;
                let [wood, open, bare] = s.around;
                let m = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| mix(a[i], b[i], t));
                let high = smooth(s.bare - 220.0, s.bare + 180.0, y + 160.0 * k).max(smooth(0.72, 0.6, nr.y));
                let flat = smooth(0.90, 0.97, nr.y).max(smooth(0.62, 0.8, k) * 0.8);
                let c = m(m(wood.map(|c| c * (0.9 + 0.2 * k)), open, flat), bare, high);
                let mut q = Vertex::new2(v3(x, y, z), Vec2::ZERO, Color::new(c[0], c[1], c[2], 1.0));
                let edge = W - x.abs().max(z.abs());
                q.normal = nr.extend(if far { 0.0 } else { smooth(0.0, 200.0, edge) });
                v.push(q);
            }
        }
        for j in 0..n {
            for i in 0..n {
                if hole(lo.x + (i as f32 + 0.5) * cell, lo.y + (j as f32 + 0.5) * cell) {
                    continue;
                }
                let k = (j * (n + 1) + i) as u32;
                let m = n as u32 + 1;
                t.extend([[k, k + m, k + 1], [k + 1, k + m, k + m + 1]]);
            }
        }
        if !t.is_empty() {
            g.wide.push((v, t));
        }
    };
    for k in 0..100 {
        let lo = vec2((k % 10) as f32, (k / 10) as f32) * 256.0 - W;
        add(lo, 32, 8.0, &|x, z| if x.abs().max(z.abs()) > W - 1.0 { r.at(x, z).min(f.at(x, z)) } else { r.at(x, z) }, &|x, z| x.abs().max(z.abs()) < HALF, false);
    }
    for k in 0..64 {
        let lo = vec2((k % 8) as f32, (k / 8) as f32) * 3600.0 - 14400.0;
        // it dips under the finer land
        add(lo, 30, 120.0, &|x, z| f.at(x, z) - 60.0 * smooth(130.0, 0.0, x.abs().max(z.abs()) - W), &|x, z| x.abs().max(z.abs()) < W - 130.0, true);
    }
}

/// Height on the straight lines of the coarser ground that begins at `half`.
fn line(r: &Relief, x: f32, z: f32, half: f32, step: f32) -> f32 {
    let on = |v: f32| (v.abs() - half).abs() < 0.1;
    if on(x) {
        let a = (z / step).floor() * step;
        mix(r.at(x, a), r.at(x, a + step), (z - a) / step)
    } else if on(z) {
        let a = (x / step).floor() * step;
        mix(r.at(a, z), r.at(a + step, z), (x - a) / step)
    } else {
        r.at(x, z)
    }
}

// ---- what lies and grows ----

pub type Boxes = std::collections::HashMap<(i32, i32), Vec<(Vec3, Vec3)>>;

/// Boxes around everything built, by squares of 8 m.
pub fn boxes(k: &Kit) -> Boxes {
    let mut full = Boxes::default();
    let cell = |v: f32| (v / 8.0).floor() as i32;
    for t in k.things.iter().filter(|t| t.kind != Kind::Grows) {
        let mut list: Vec<(Vec3, Vec3)> = Vec::new();
        for t in &k.t[t.from..t.to.min(k.t.len())] {
            let p = t.i.map(|i| k.v[i as usize].position);
            let (lo, hi) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
            // (the last few boxes, as long as they stay small)
            let n = list.len();
            let old = list[n.saturating_sub(6)..].iter_mut().find(|b| { let d = b.1.max(hi) - b.0.min(lo); d.x.max(d.z) < 1.8 || lo.cmpge(b.0 - 0.01).all() && hi.cmple(b.1 + 0.01).all() });
            match old {
                Some(b) => *b = (b.0.min(lo), b.1.max(hi)),
                None => list.push((lo, hi)),
            }
        }
        for b in list {
            for x in cell(b.0.x - 7.0)..=cell(b.1.x + 7.0) {
                for z in cell(b.0.z - 7.0)..=cell(b.1.z + 7.0) {
                    full.entry((x, z)).or_default().push(b);
                }
            }
        }
    }
    full
}

pub fn free(full: &Boxes, p: Vec3, r: f32, h: f32) -> bool {
    let cell = |v: f32| (v / 8.0).floor() as i32;
    full.get(&(cell(p.x), cell(p.z))).is_none_or(|l| l.iter().all(|(a, b)| p.x < a.x - r || p.x > b.x + r || p.z < a.z - r || p.z > b.z + r || p.y + h < a.y - 0.5 || p.y > b.y + 0.5))
}

/// Boulders where rock breaks off: how many, their size, around a place.
pub fn boulders(k: &mut Kit, g: &Ground, s: &Spec, count: usize, (x, z, r): (f32, f32, f32), size: (f32, f32), col: [f32; 3], seed: i32) {
    let mut n = 0;
    let mut done: Vec<Vec3> = Vec::new();
    for i in 0..count as i32 * 12 {
        let d = |c: i32| dice(seed * 4096 + i, c);
        let (a, l) = (d(1) * 6.283, d(2).sqrt() * r);
        let p = vec2(x + a.cos() * l, z + a.sin() * l);
        let e = mix(size.0, size.1, d(3).powi(3));
        let f = v3(p.x, g.at(p.x, p.y), p.y);
        if p.abs().max_element() > HALF - 8.0 || g.slope(p.x, p.y).y < 0.72 || s.lakes.iter().any(|l| f.y < l[0] + if s.style.snow { 0.4 } else { -0.4 }) || s.flats.iter().any(|q| q.off(p.x, p.y) < 3.0 + e) || s.ways.iter().any(|w| off_line(&w.line, p) < w.w + 1.5 * e + 0.5) || done.iter().any(|q| q.distance(f) < (q.y - f.y).abs() + 5.0 * e) {
            continue;
        }
        done.push(f);
        k.thing(format!("boulder {seed} {n}"), Kind::Stands, &[]);
        let t = 0.86 + 0.24 * d(4);
        let at = Affine3A::from_scale_rotation_translation(v3(1.0, 0.75 + 0.4 * d(5), 1.0) * e, Quat::from_rotation_y(d(6) * 6.28) * Quat::from_rotation_x((d(7) - 0.5) * 0.5), f - Vec3::Y * (0.22 + 0.2 * d(8)) * e);
        prop(k, if d(9) < 0.5 { "boulder_a" } else { "boulder_b" }, at, col.map(|c| c * t));
        n += 1;
        if n == count {
            break;
        }
    }
}
use macroquad::math::Affine3A;

/// Trees of the survey, where nothing else stands.
pub fn woods(k: &mut Kit, room: (usize, usize), g: &Ground, d: &Data, s: &Spec) {
    crate::phase::mark("    plan: built");
    let _p = crate::phase::phase("    plan: woods");
    k.end();
    let full = boxes(k);
    let list = floats(&d.j["trees"]);
    const SOME: usize = 700;
    let jobs: Vec<usize> = (0..list.len().div_ceil(3 * SOME)).collect();
    // (the parts say nothing of the sheet, the kit keeps its own)
    *k = std::mem::replace(k, Kit::new()).gather(room, &jobs, |part| {
        let mut k = Kit::new();
        k.sheet = s.sheet;
        k.thing("trees", Kind::Grows, &[]);
        for (i, t) in list.chunks_exact(3).enumerate().skip(part * SOME).take(SOME) {
            let (x, z, h) = (t[0] / 2.0 - 600.0, t[1] / 2.0 - 600.0, t[2] / 6.0);
            if x.abs().max(z.abs()) > HALF - 1.0 {
                continue;
            }
            let foot = v3(x, g.at(x, z), z);
            let p = vec2(x, z);
            if !free(&full, foot, (h * 0.16).clamp(0.6, 4.0), h) || s.flats.iter().any(|f| f.off(x, z) < 1.5 + h * 0.08) || s.ways.iter().any(|w| off_line(&w.line, p) < w.w + 0.8 + h * 0.06) || s.lakes.iter().any(|l| foot.y < l[0] + 0.15 && x > l[1] && x < l[3] && z > l[2] && z < l[4]) {
                continue;
            }
            if s.clear.iter().any(|c| (x - c[0]).hypot(z - c[1]) < c[2]) {
                continue;
            }
            let i = i as i32;
            if dice(i, 88) < s.firs && h > 1.6 { fir(&mut k, foot, h, i, false) } else { tree(&mut k, foot, h.max(1.0), i, false) }
        }
        k
    });
}

/// Low bushes of dry slopes, 1 in their middle: one in every few metres where
/// they like to grow.
fn brush(p: Vec2) -> f32 {
    const E: f32 = 2.7;
    let c = (p / E).floor();
    let mut most = 0.0f32;
    for z in -1..=1 {
        for x in -1..=1 {
            let (i, j) = (c.x as i32 + x, c.y as i32 + z);
            let s = j.wrapping_mul(7919) + i;
            let o = vec2(i as f32 + dice(s, 61), j as f32 + dice(s, 62)) * E;
            let r = 0.5 + 0.9 * dice(s, 63);
            let d = o.distance_squared(p);
            if d < r * r && dice(s, 64) < 0.42 + 0.75 * noise2(o.x / 17.0, o.y / 17.0, 94.0) {
                most = most.max(smooth(1.0, 0.55, d.sqrt() / r));
            }
        }
    }
    most
}

/// Where bushes stand on hills of straw, 0..1.
pub(super) fn grove(p: Vec2) -> f32 {
    smooth(0.12, 0.42, noise2(p.x / 47.0, p.y / 47.0, 90.0) + 0.3 * noise2(p.x / 11.0, p.y / 11.0, 89.0))
}

/// Blades in the shade of bushes, and dried up (times the colour of the leaf
/// they are cut from).
const STRAW: ([f32; 3], [f32; 3]) = ([0.52, 0.50, 0.55], [1.0, 0.62, 1.0]);

/// The same for dry slopes: straw, herbs, low bushes, earth and stones
/// between them; weeds along walls and where paving ends.
#[allow(clippy::too_many_arguments)]
fn scrub(k: &mut Kit, g: &Ground, lo: Vec2, side: f32, full: &Boxes, own: fn(Vec2) -> Option<Own>, many: f32, grey: [f32; 3], (shore, swept, gold, mud): (f32, bool, bool, bool)) {
    let n = (side / if mud { 0.40 } else { 0.48 }).round() as i32;
    let e = side / n as f32;
    let (i0, j0) = ((lo.x / e).round() as i32, (lo.y / e).round() as i32);
    for j in j0..j0 + n {
        for i in i0..i0 + n {
            let s = j.wrapping_mul(4099) + i;
            let q = vec2((i as f32 + dice(s, 41)) * e, (j as f32 + dice(s, 42)) * e);
            if q.x.abs().max(q.y.abs()) > HALF - 1.0 {
                continue;
            }
            let p = v3(q.x, g.at(q.x, q.y), q.y);
            // (valleys of straw have no water, however low)
            if p.y < shore && !gold {
                continue;
            }
            let d = dice(s, 43);
            let laid = own(q).filter(|o| o.short);
            // patches of a few metres in larger ones
            let patch = 0.5 + 0.32 * noise2(q.x / 3.1, q.y / 3.1, 91.0) + 0.30 * noise2(q.x / 13.0, q.y / 13.0, 92.0);
            let (kind, share, _) = { let c = g.of(q.x, q.y); c.kind[c.index(q.x, q.y).0] };
            if swept && kind == ASPHALT {
                continue;
            }
            let mut bush = 0.0;
            let (grass, stones) = match &laid {
                Some(o) if o.kind == GRAVEL => (if p.y > 1.3 { 0.10 * patch } else { 0.0 }, 0.16),
                Some(_) => {
                    // in the crack at the foot of a wall, and where the street ends
                    let edge = [(0.7, 0.0), (-0.7, 0.0), (0.0, 0.7), (0.0, -0.7)].iter().any(|o| own(q + vec2(o.0, o.1)).is_none());
                    let nook = !edge && d < 0.3 && !free(full, p, 0.38, 0.3);
                    (if edge { 0.45 * patch } else if nook { 0.30 * patch } else { 0.0 }, if edge { 0.05 } else { 0.0 })
                }
                // (sand and earth of the editor are none of the four)
                None if kind == CLIFF && !(swept && share == 0) => (0.10 * patch, 0.03),
                None => {
                    let lush = if kind == GRASS { share as f32 / 255.0 } else { 0.25 };
                    // (hills of straw have bushes of their own)
                    bush = if gold { 0.0 } else { brush(q) };
                    if gold {
                        ((0.55 + 0.45 * lush) * smooth(-0.05, 0.35, patch + 0.3 * lush), many * 0.4)
                    } else {
                        ((0.30 + 0.60 * lush) * smooth(0.16, 0.55, patch + 0.25 * lush) * (1.0 - 0.3 * bush) + 0.3 * bush, many * (1.1 - patch).max(0.2))
                    }
                }
            };
            if d > grass + stones {
                continue;
            }
            if d > grass {
                if free(full, p, 0.05, 0.3) {
                    let small = laid.is_some();
                    stone(k, p, if small || mud { 0.04 + 0.13 * dice(s, 48).powi(3) } else { 0.07 + 0.36 * dice(s, 48).powi(4) }, s, grey);
                }
                continue;
            }
            if !free(full, p, 0.12, 0.4) {
                continue;
            }
            if gold && laid.is_none() {
                // straw, close together; here and there a herb between it
                if k.v.len() > 65_000 {
                    return;
                }
                let z = (0.70 + 0.65 * dice(s, 45)) * (0.75 + 0.4 * patch);
                let t = 0.85 + 0.35 * dice(s, 46);
                let old = dice(s, 49);
                let slope = g.slope(q.x, q.y);
                let from = k.t.len();
                if mud {
                    // stubble and dry grass, last year's grey, a little of it green
                    let c = if old < 0.14 { [0.62, 0.56, 0.52] } else { [mix(0.72, 1.05, old), mix(0.46, 0.60, old), mix(0.72, 1.0, old)] };
                    tussock(k, p, (0.50 * z, 0.27 * z), 10, s, slope, c.map(|c| c * t));
                } else {
                    tussock(k, p, (0.46 * z, 0.40 * z), 10, s, slope, [mix(1.0, 1.12, old) * t, mix(0.58, 0.64, old) * t, mix(1.0, 1.15, old) * t]);
                }
                if dice(s, 50) < 0.45 {
                    // these are seen from further off too
                    for t in &mut k.t[from..] {
                        t.reach = 6;
                    }
                }
                if dice(s, 44) < if mud { 0.012 } else { 0.05 } {
                    herb(k, p, (0.44 * z, 0.80 * z), [8, 9, 10, 15][(old * 3.99) as usize], s, slope, [1.05 * t, 0.62 * t, 1.0 * t]);
                }
                continue;
            }
            let c = dice(s, 44);
            let small = if laid.is_some() { 0.60 } else { 1.0 };
            if k.v.len() > 65_000 {
                return;
            }
            let z = small * (0.70 + 0.65 * dice(s, 45)) * (0.75 + 0.4 * patch);
            // straw where it is dry, green where bushes keep the ground cool
            let dry = (1.25 - patch + 0.7 * (dice(s, 49) - 0.5)).clamp(0.0, 1.0);
            // little light comes down between walls
            let walls = (0..6).filter(|i| { let (s, c) = (*i as f32 * 1.047).sin_cos(); !free(full, p + v3(c, 0.0, s) * 3.2, 0.5, 5.0) }).count();
            let light = (0.80 + 0.3 * dice(s, 46)) * (1.0 - 0.11 * walls as f32);
            let tone = |a: [f32; 3], b: [f32; 3]| [0, 1, 2].map(|n| mix(a[n], b[n], dry) * light);
            let slope = g.slope(q.x, q.y);
            if bush > 0.2 {
                herb(k, p, (1.35 * z, (0.9 + 0.9 * bush) * z), 6, s, slope, tone([0.50, 0.60, 0.55], [0.64, 0.66, 0.62]));
            } else if c < 0.20 {
                herb(k, p, (0.66 * z, 0.66 * z), 12, s, slope, tone([0.72, 0.74, 0.62], [0.95, 0.76, 0.74]));
            } else {
                let tint = tone(STRAW.0, STRAW.1);
                tussock(k, p, (0.34 * z, 0.36 * z), if laid.is_some() { 10 } else { 15 }, s, slope, tint);
                if c < 0.60 {
                    herb(k, p, (0.48 * z, 0.85 * z), [8, 9, 10, 15][(c * 97.0) as usize % 4], s, slope, tone([0.62, 0.62, 0.72], [0.94, 0.66, 0.94]));
                }
            }
        }
    }
}

/// Grass for one square after the other, where it is green and free.
pub fn turf(k: &Kit, s: &Spec) -> crate::look::Grow {
    let full = boxes(k);
    let lakes = s.lakes.clone();
    let (many, grey) = s.stones;
    let rubble = s.rubble.clone();
    // (roads of the editor are swept)
    let swept = s.style.painted;
    let own = s.own;
    if s.style.dry {
        // nothing grows in the water; the editor has it at any height
        let shore = if swept { s.lakes.first().map_or(f32::MIN, |l| l[0] + 0.12) } else { 0.12 };
        let (gold, mud) = (s.style.gold, s.style.mud);
        return Box::new(move |k, g, lo, side| scrub(k, g, lo, side, &full, own, many, grey, (shore, swept, gold, mud)));
    }
    let blades = s.style.blades;
    let (wild, heath) = (s.style.wild, s.style.rocky);
    Box::new(move |k, g, lo, side| {
        let n = (side * 2.0) as i32;
        let (i0, j0) = ((lo.x * 2.0) as i32, (lo.y * 2.0) as i32);
        for j in j0..j0 + n {
            for i in i0..i0 + n {
                let s = j.wrapping_mul(4099) + i;
                let (x, z) = ((i as f32 + dice(s, 41)) * 0.5, (j as f32 + dice(s, 42)) * 0.5);
                if x.abs().max(z.abs()) > HALF - 1.0 {
                    continue;
                }
                if own(vec2(x, z)).is_some_and(|o| o.short) {
                    continue;
                }
                let q = g.of(x, z);
                let (kind, share, _) = q.kind[q.index(x, z).0];
                let lush = if kind == GRASS { share as f32 / 255.0 } else { 0.0 };
                let fell = rubble.iter().map(|r| smooth(r[2], r[2] * 0.4, (x - r[0]).hypot(z - r[1]))).fold(0.0, f32::max);
                let fell = lakes.iter().filter(|l| { let y = g.at(x, z); y > l[0] - 0.1 && y < l[0] + 0.8 && x > l[1] - 3.0 && x < l[3] + 3.0 && z > l[2] - 3.0 && z < l[4] + 3.0 }).fold(fell, |f, _| f.max(0.8));
                if dice(s, 47) < fell * 0.22 {
                    let p = v3(x, g.at(x, z), z);
                    if free(&full, p, 0.05, 0.3) {
                        stone(k, p, 0.12 + 0.5 * dice(s, 48).powi(3), s, grey);
                    }
                    continue;
                }
                if dice(s, 47) < many * 0.25 * (1.0 - lush * 0.93) * (0.5 + noise2(x / 5.0, z / 5.0, 57.0)).max(0.1) && kind != CLIFF && !(swept && kind == crate::look::ASPHALT) {
                    let p = v3(x, g.at(x, z), z);
                    if free(&full, p, 0.05, 0.3) {
                        stone(k, p, 0.07 + 0.34 * dice(s, 48).powi(5), s, grey);
                    }
                    continue;
                }
                // heather, crowberry and ferns between the grass, in cracks of the rock, too
                if heath {
                    let here = noise2(x / 7.0, z / 7.0, 61.0) + 0.5 * noise2(x / 2.2, z / 2.2, 62.0);
                    let slope = g.slope(x, z);
                    let much = smooth(-0.15, 0.45, here) * if kind == GRASS { 0.34 } else { 0.10 * smooth(0.62, 0.80, slope.y) };
                    if dice(s, 53) < much && g.at(x, z) > 1.6 && k.v.len() < 62_000 {
                        let p = v3(x, g.at(x, z), z);
                        if free(&full, p, 0.15, 0.4) {
                            let (t, e) = (0.75 + 0.5 * dice(s, 54), 0.7 + 0.6 * dice(s, 55));
                            let tint = [[0.86, 0.50, 0.78], [0.62, 0.52, 0.42], [0.42, 0.58, 0.44]][((here * 1.6 + 0.6 + 0.9 * dice(s, 56)).clamp(0.0, 2.0)) as usize];
                            herb(k, p, (0.85 * e, 0.40 * e), 6, s, slope, tint.map(|c: f32| (c * t).min(1.0)));
                            continue;
                        }
                    }
                }
                if dice(s, 43) > lush * if blades { 1.0 } else { lush } * 0.92 {
                    continue;
                }
                let p = v3(x, g.at(x, z), z);
                if lakes.iter().any(|l| p.y < l[0] + 0.05 && x > l[1] - 2.0 && x < l[3] + 2.0 && z > l[2] - 2.0 && z < l[4] + 2.0) || !free(&full, p, 0.12, 0.4) {
                    continue;
                }
                let patch = noise2(x / 6.0, z / 6.0, 9.0) * 0.5 + 0.5;
                let c = dice(s, 44);
                let (cell, size) = if patch > 0.72 { ([7, 13, 13, 11, 6][(c * 5.0) as usize % 5], 1.0) } else { ([8, 9, 10, 8, 9, 11, 15, 12][(c * 8.0) as usize % 8], 0.95) };
                let t = 0.85 + 0.3 * dice(s, 46);
                let c = g.colour(x, z).map(|c| (c / 255.0).powi(2));
                let m = 0.72 * t / c[1].max(0.05);
                let m = if cell == 7 || cell == 13 { m * 0.75 } else { m };
                let tint = [(c[0] * m * 1.15).clamp(0.4, 0.95), 0.72 * t, (c[2] * m).clamp(0.25, 0.7)];
                if blades {
                    if k.v.len() > 65_000 {
                        return;
                    }
                    let tall = (0.55 + 0.45 * lush) * (0.65 + 0.6 * dice(s, 45)) * (0.8 + 0.4 * patch);
                    let slope = g.slope(x, z);
                    // as green as the meadow, some of it dry
                    let old = if dice(s, 49) < 0.16 { 0.7 } else { 0.0 };
                    let leaf = [(c[0] / c[1].max(0.02) * 0.80).clamp(0.45, 0.80), 0.74, (c[2] / c[1].max(0.02) * 0.95).clamp(0.35, 0.80)];
                    // (the leaf they are cut from is yellow, a wild meadow is not)
                    let leaf = if heath { [leaf[0] * 0.80, 0.62, (leaf[2] * 1.25).min(0.80)] } else if wild { [leaf[0] * 0.86, 0.60, (leaf[2] * 1.45).min(0.80)] } else { leaf };
                    let tint = if wild { [(tint[0] * 1.15).min(1.0), tint[1] * 1.12, (tint[2] * 1.7).min(0.95)] } else { tint };
                    let leaf = [0, 1, 2].map(|n| mix(leaf[n], STRAW.1[n], old) * t);
                    tussock(k, p, (0.40 * tall, 0.36 * tall), 13, s, slope, leaf);
                    if dice(s, 50) < if wild { 0.35 } else { 0.65 } {
                        let cell = if patch > 0.80 && dice(s, 51) < 0.3 { 13 } else { [8, 9, 10, 15, 11][(dice(s, 52) * 4.4) as usize] };
                        herb(k, p, (0.46 * tall, 0.80 * tall), cell, s, slope, tint);
                    }
                    continue;
                }
                tuft(k, p, size * (0.5 + 0.5 * lush) * (0.6 + 0.6 * dice(s, 45)), cell, s, g.slope(x, z), tint);
            }
        }
    })
}

/// The ground every metre, and all together.
pub fn scene(kit: Kit, g: Ground, s: &Spec) -> (Vec<f32>, Scene) {
    let _p = crate::phase::phase("    plan: scene");
    let rows: Vec<usize> = (0..1025).collect();
    let fine = spread(&rows, |j| (0..1025).map(|i| g.at(i as f32 - HALF, *j as f32 - HALF)).collect::<Vec<f32>>()).concat();
    let grass = s.grass.then(|| turf(&kit, s));
    (fine, Scene { kit, ground: g, sharp: s.sharp, light: s.name, style: s.style, grass })
}

pub(super) struct Bare;

impl Shape for Bare {
    fn solid(&self, r: &Relief, p: Vec3) -> f32 {
        r.at(p.x, p.z) - p.y
    }
    fn detailed(&self, _: Vec2, _: Vec2) -> bool {
        false
    }
    fn paint(&self, _: &Relief, _: f32, _: f32) -> [f32; 2] {
        [0.0; 2]
    }
    fn green(&self, _: f32, _: f32) -> f32 {
        0.0
    }
}

/// What one hits, and the picture handed to `look`.
pub fn plan((fine, scene): (Vec<f32>, Scene), water: Vec<Landmark>, pad: (Vec2, Vec2)) -> Plan {
    let _p = crate::phase::phase("    plan: to be hit");
    let relief = Relief { w: 1025, d: 1025, x0: -HALF, z0: -HALF, cell: 1.0, h: fine, near: None };
    let mut b = Build::default();
    let mut of = std::collections::HashMap::new();
    for t in scene.kit.t.iter().filter(|t| t.solid) {
        let i = t.i.map(|i| *of.entry(i).or_insert_with(|| {
            let v = &scene.kit.v[i as usize];
            b.vert(v.position, v.normal.truncate(), Vec2::ZERO, super::Mat::Concrete)
        }));
        b.t.push(i);
    }
    // trunks of the woods, three sides are enough
    for (foot, h, _) in scene.kit.woods.iter().filter(|w| w.1 > 4.5) {
        let n = b.v.len() as u32;
        let r = 0.05 + h * 0.012;
        for i in 0..3 {
            let (s, c) = (i as f32 * 2.094).sin_cos();
            b.vert(*foot + v3(c * r, -0.4, -s * r), Vec3::Y, Vec2::ZERO, super::Mat::Concrete);
            b.vert(*foot + v3(c * r * 0.4, h * 0.72, -s * r * 0.4), Vec3::Y, Vec2::ZERO, super::Mat::Concrete);
        }
        for i in 0..3 {
            let (a, c) = (n + i * 2, n + (i + 1) % 3 * 2);
            b.t.extend([[a, c, c + 1], [a, c + 1, a + 1]]);
        }
    }
    crate::look::enter(scene);
    Plan { relief, far: Relief { w: 2, d: 2, x0: -9.0, z0: -9.0, cell: 1.0, h: vec![0.0; 4], near: None }, half: HALF, shape: Box::new(Bare), voxel: 1.0, steep: f32::MAX, build: b, caves: Vec::new(), trees: Vec::new(), woods: Vec::new(), sights: Vec::new(), water, stream: Vec::new(), stream_w: 0.0, pad, map: Vec::new(), roofs: None }
}

#[test]
#[ignore]
fn where_grass_grows() {
    let (_, s) = super::alpine::make();
    let grow = s.grass.as_ref().unwrap();
    for (x, z) in [(20.0, -160.0), (40.0, -160.0), (60.0, -140.0), (0.0, -100.0), (0.0, 220.0), (100.0, -100.0)] {
        let mut k = Kit::new();
        k.sheet = 1;
        grow(&mut k, &s.ground, vec2(x, z), 20.0);
        let q = s.ground.of(x + 9.0, z + 9.0);
        println!("{x} {z}: {} triangles, {:?} {:?}", k.t.len(), q.kind[q.index(x + 9.0, z + 9.0).0], s.ground.colour(x + 9.0, z + 9.0));
    }
}

/// How long the maps on surveyed ground take to build.
#[test]
#[ignore]
fn how_long_it_takes() {
    let maps: [(&str, fn() -> (Vec<f32>, Scene)); 5] = [("forge", super::forge::make), ("kiln", super::kiln::make), ("ridge", super::ridge::make), ("lode", super::lode::make), ("karst", super::karst::make)];
    for (n, f) in maps.iter().chain(&maps) {
        let t = std::time::Instant::now();
        let s = f();
        println!("{n}: {:.2} s, {} corners, {} triangles", t.elapsed().as_secs_f32(), s.1.kit.v.len(), s.1.kit.t.len());
    }
}
