//! The solid things of a map, for the server: did a shot have a free way, did
//! an aircraft fly through a wall? The files in `maps/` are made from the
//! game's own worlds by `src/solid_maps.rs`, whose tests also compare the two.
//!
//! Everything here is a little smaller than in the game, never larger: what
//! is free there is free here.
//!
//! The game includes this file as well, but none of the data.

pub type V3 = [f32; 3];

const MAGIC: &[u8; 4] = b"BSL1";
/// heights and boxes are stored in these steps, m
pub const H_STEP: f32 = 1.0 / 16.0;
pub const B_STEP: f32 = 1.0 / 32.0;
/// squares of the map whose ground is made of columns, not of the heights
pub const TILE: f32 = 32.0;
/// boxes and trees are looked up in squares of this size
const CELL: f32 = 16.0;
/// larger boxes (water) are looked at every time
const HUGE: f32 = 400.0;
/// for shots the ground is this much lower
const SHOT_LOW: f32 = 0.3;
/// a shot is stopped by so much solid column in a row
const SHOT_IN: f32 = 0.6;
/// ... and an aircraft
const WALL_IN: f32 = 0.9;
/// so much of the way at its end doesn't matter
const END: f32 = 0.3;

/// What a box is: only shots mind water and trees.
pub const WALL: u8 = 0;
#[allow(dead_code)]
pub const WATER: u8 = 1;

fn add(a: V3, b: V3, k: f32) -> V3 {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

fn sub(a: V3, b: V3) -> V3 {
    add(a, b, -1.0)
}

pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn dist(a: V3, b: V3) -> f32 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}

/// Two directions across a third.
fn across(d: V3) -> (V3, V3) {
    let l = d[0].hypot(d[2]);
    let side = if l > 1e-4 { [-d[2] / l, 0.0, d[0] / l] } else { [1.0, 0.0, 0.0] };
    (side, [d[1] * side[2] - d[2] * side[1], d[2] * side[0] - d[0] * side[2], d[0] * side[1] - d[1] * side[0]])
}

#[cfg(test)]
thread_local! {
    /// boxes, trees and columns looked at, for tests that count the work
    pub static LOOKED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

struct Block {
    lo: V3,
    hi: V3,
    kind: u8,
}

/// A tree or rock no aircraft can break: an upright cylinder.
struct Post {
    p: V3,
    r: f32,
    top: f32,
}

/// Ground heights in a square grid.
#[derive(Default)]
struct Heights {
    side: usize,
    ox: f32,
    oz: f32,
    cx: f32,
    cz: f32,
    h: Vec<f32>,
}

/// Columns of 1 m with the solid stretches in each.
#[derive(Default)]
struct Columns {
    ox: f32,
    oz: f32,
    nx: usize,
    nz: usize,
    first: Vec<u32>,
    /// from and to, m. The lowest one has no end below.
    runs: Vec<(i16, i16)>,
}

#[derive(Default)]
pub struct Solid {
    pub pad: V3,
    ground: Heights,
    /// `TILE`s without `ground`, by row
    no_ground: Vec<bool>,
    tiles: usize,
    columns: Columns,
    blocks: Vec<Block>,
    posts: Vec<Post>,
    huge: Vec<u32>,
    grid: Grid,
}

#[derive(Default)]
struct Grid {
    ox: f32,
    oz: f32,
    nx: usize,
    nz: usize,
    first: Vec<u32>,
    list: Vec<u32>,
}

// ---- reading ----

/// Bits, lowest first.
struct Bits<'a> {
    b: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn bit(&mut self) -> Option<u32> {
        let v = self.b.get(self.at / 8)? >> (self.at % 8) & 1;
        self.at += 1;
        Some(v as u32)
    }
    fn bits(&mut self, n: u32) -> Option<u32> {
        (0..n).try_fold(0, |v, i| Some(v | self.bit()? << i))
    }
    fn f32(&mut self) -> Option<f32> {
        self.bits(32).map(f32::from_bits).filter(|v| v.is_finite())
    }
}

/// Golomb-Rice code of numbers around zero; it adapts to their usual size.
pub struct Rice {
    sum: u32,
    n: u32,
}

/// so many ones: the number follows as it is
const ESCAPE: u32 = 20;

impl Rice {
    pub fn new() -> Rice {
        Rice { sum: 4, n: 2 }
    }

    fn k(&self) -> u32 {
        (0..20).find(|k| self.n << k >= self.sum).unwrap_or(20)
    }

    fn learn(&mut self, u: u32) {
        (self.sum, self.n) = (self.sum + u.min(1 << 20), self.n + 1);
        if self.n >= 32 {
            (self.sum, self.n) = (self.sum / 2, self.n / 2);
        }
    }

    fn read(&mut self, b: &mut Bits) -> Option<i32> {
        let (k, mut q) = (self.k(), 0);
        while q < ESCAPE && b.bit()? == 1 {
            q += 1;
        }
        let u = if q == ESCAPE { b.bits(32)? } else { q << k | b.bits(k)? };
        self.learn(u);
        Some((u >> 1) as i32 ^ -((u & 1) as i32))
    }

    /// The other way round, for `src/solid_maps.rs`.
    #[cfg(test)]
    #[allow(dead_code)]
    pub fn write(&mut self, v: i32, bit: &mut dyn FnMut(u32)) {
        let u = (v << 1 ^ v >> 31) as u32;
        let k = self.k();
        let (q, rest, n) = if u >> k < ESCAPE { (u >> k, u, k) } else { (ESCAPE, u, 32) };
        (0..q).for_each(|_| bit(1));
        if q < ESCAPE {
            bit(0);
        }
        (0..n).for_each(|i| bit(rest >> i & 1));
        self.learn(u);
    }
}

/// Prediction from the neighbours to the left, above, and between them.
pub fn guess(h: &[i32], side: usize, k: usize) -> i32 {
    match (k % side, k / side) {
        (0, 0) => 0,
        (_, 0) => h[k - 1],
        (0, _) => h[k - side],
        // (a damaged file may hold any numbers)
        _ => h[k - 1].wrapping_add(h[k - side]).wrapping_sub(h[k - side - 1]),
    }
}

impl Solid {
    /// None: not such a file.
    pub fn read(data: &[u8]) -> Option<Solid> {
        let mut b = Bits { b: data.strip_prefix(MAGIC)?, at: 0 };
        let b = &mut b;
        let mut s = Solid { pad: [b.f32()?, b.f32()?, b.f32()?], ..Solid::default() };
        // no more things than there are bits for them
        let most = data.len() * 8;
        let side = b.bits(16)? as usize;
        if side > 0 {
            let (ox, oz, sx, sz) = (b.f32()?, b.f32()?, b.f32()?, b.f32()?);
            if side < 2 || side * side > most {
                return None;
            }
            let (mut code, mut h) = (Rice::new(), Vec::with_capacity(side * side));
            for k in 0..side * side {
                h.push(guess(&h, side, k).wrapping_add(code.read(b)?));
            }
            let n = (side - 1) as f32;
            s.ground = Heights { side, ox, oz, cx: sx / n, cz: sz / n, h: h.into_iter().map(|h| h as f32 * H_STEP).collect() };
        }
        s.tiles = b.bits(8)? as usize;
        s.no_ground = (0..s.tiles * s.tiles).map(|_| b.bit().map(|b| b == 1)).collect::<Option<_>>()?;
        let n = b.bits(24)? as usize;
        if n > most {
            return None;
        }
        let mut code: [Rice; 6] = std::array::from_fn(|_| Rice::new());
        let mut was = [0i32; 3];
        for _ in 0..n {
            let kind = b.bit()? as u8;
            let mut v = [0i32; 6];
            for (i, v) in v.iter_mut().enumerate() {
                *v = code[i].read(b)?;
            }
            let (mut lo, mut hi) = ([0.0; 3], [0.0; 3]);
            for i in 0..3 {
                was[i] = was[i].wrapping_add(v[i]);
                (lo[i], hi[i]) = (was[i] as f32 * B_STEP, was[i].wrapping_add(v[i + 3]) as f32 * B_STEP);
            }
            s.blocks.push(Block { lo, hi, kind });
        }
        let n = b.bits(24)? as usize;
        if n > most {
            return None;
        }
        let mut code: [Rice; 5] = std::array::from_fn(|_| Rice::new());
        let mut was = [0i32; 5];
        for _ in 0..n {
            for (w, c) in was.iter_mut().zip(&mut code) {
                *w = w.wrapping_add(c.read(b)?);
            }
            let [x, y, z, r, top] = was.map(|v| v as f32 * B_STEP);
            s.posts.push(Post { p: [x, y, z], r, top });
        }
        (s.columns.nx, s.columns.nz) = (b.bits(16)? as usize, b.bits(16)? as usize);
        if s.columns.nx > 0 {
            s.columns.read(b, most)?;
        }
        s.sort();
        Some(s)
    }

    /// Puts boxes and trees into the squares they reach into.
    fn sort(&mut self) {
        let around: Vec<(V3, V3)> = self
            .blocks
            .iter()
            .map(|b| (b.lo, b.hi))
            .chain(self.posts.iter().map(|o| ([o.p[0] - o.r, o.p[1], o.p[2] - o.r], [o.p[0] + o.r, o.top, o.p[2] + o.r])))
            .collect();
        let is_huge = |(lo, hi): &(V3, V3)| hi[0] - lo[0] > HUGE || hi[2] - lo[2] > HUGE;
        self.huge = (0..around.len() as u32).filter(|&i| is_huge(&around[i as usize])).collect();
        let small = || around.iter().enumerate().filter(|a| !is_huge(a.1));
        let edge = |f: fn(f32, f32) -> f32, k: usize, hi: bool| small().map(|(_, a)| if hi { a.1[k] } else { a.0[k] }).reduce(f).unwrap_or(0.0).clamp(-20_000.0, 20_000.0);
        let g = &mut self.grid;
        (g.ox, g.oz) = (edge(f32::min, 0, false), edge(f32::min, 2, false));
        (g.nx, g.nz) = (((edge(f32::max, 0, true) - g.ox) / CELL) as usize + 1, ((edge(f32::max, 2, true) - g.oz) / CELL) as usize + 1);
        let (nx, nz, ox, oz) = (g.nx, g.nz, g.ox, g.oz);
        let cells = |(lo, hi): &(V3, V3)| {
            let at = |v: f32, o: f32, n: usize| (((v - o) / CELL).max(0.0) as usize).min(n - 1);
            let (x, z) = (at(lo[0], ox, nx)..=at(hi[0], ox, nx), at(lo[2], oz, nz)..=at(hi[2], oz, nz));
            z.flat_map(move |z| x.clone().map(move |x| z * nx + x))
        };
        g.first = vec![0; nx * nz + 1];
        small().for_each(|(_, a)| cells(a).for_each(|c| g.first[c + 1] += 1));
        for i in 0..nx * nz {
            g.first[i + 1] += g.first[i];
        }
        let mut at = g.first.clone();
        g.list = vec![0; g.first[nx * nz] as usize];
        for (i, a) in small() {
            for c in cells(a) {
                g.list[at[c] as usize] = i as u32;
                at[c] += 1;
            }
        }
    }
}

impl Columns {
    fn read(&mut self, b: &mut Bits, most: usize) -> Option<()> {
        (self.ox, self.oz) = (b.f32()?, b.f32()?);
        if self.nx * self.nz > most {
            return None;
        }
        self.first = Vec::with_capacity(self.nx * self.nz + 1);
        let (mut count, mut same, mut new) = (Rice::new(), Rice::new(), Rice::new());
        // the column before this one
        let mut was = 0..0;
        for _ in 0..self.nx * self.nz {
            let at = self.runs.len();
            self.first.push(at as u32);
            let n = was.len() as i32 + count.read(b)?;
            if !(0..=200).contains(&n) || at > most {
                return None;
            }
            let mut end = 0;
            for i in 0..n as usize {
                let (lo, hi) = if n as usize == was.len() {
                    let w = self.runs[was.start + i];
                    (w.0 as i32 + same.read(b)?, w.1 as i32 + same.read(b)?)
                } else {
                    let lo = end + new.read(b)?;
                    (lo, lo + new.read(b)?)
                };
                end = hi;
                self.runs.push((lo.try_into().ok()?, hi.try_into().ok()?));
            }
            was = at..self.runs.len();
        }
        self.first.push(self.runs.len() as u32);
        Some(())
    }

    fn at(&self, x: i32, z: i32) -> &[(i16, i16)] {
        if x < 0 || z < 0 || x as usize >= self.nx || z as usize >= self.nz {
            return &[];
        }
        let c = z as usize * self.nx + x as usize;
        &self.runs[self.first[c] as usize..self.first[c + 1] as usize]
    }

    fn is_solid(&self, p: V3) -> bool {
        let c = self.at((p[0] - self.ox).floor() as i32, (p[2] - self.oz).floor() as i32);
        c.iter().enumerate().any(|(i, r)| (i == 0 || p[1] >= r.0 as f32) && p[1] < r.1 as f32)
    }

    /// Is there a stretch of `min` metres of solid matter in a row on the way?
    fn stops(&self, a: V3, d: V3, len: f32, min: f32) -> bool {
        if self.nx == 0 || len < min {
            return false;
        }
        let (mut x, mut z) = ((a[0] - self.ox).floor(), (a[2] - self.oz).floor());
        // to the next column in x and in z
        let next = |c: f32, a: f32, o: f32, d: f32| if d > 1e-9 { (c + 1.0 + o - a) / d } else if d < -1e-9 { (c + o - a) / d } else { f32::MAX };
        let (mut tx, mut tz) = (next(x, a[0], self.ox, d[0]), next(z, a[2], self.oz, d[2]));
        let (dx, dz) = (1.0 / d[0].abs().max(1e-9), 1.0 / d[2].abs().max(1e-9));
        let (mut t, mut run) = (0.0f32, 0.0f32);
        // (a line crosses two columns a metre at most)
        for _ in 0..(2.0 * len) as usize + 4 {
            #[cfg(test)]
            LOOKED.with(|l| l.set(l.get() + 1));
            let to = tx.min(tz).min(len);
            let col = self.at(x as i32, z as i32);
            let mut inside = 0.0f32;
            for (i, r) in col.iter().enumerate() {
                let (lo, hi) = (if i == 0 { f32::MIN } else { r.0 as f32 }, r.1 as f32);
                // the part of t..to between the two heights
                let (mut p, mut q) = (t, to);
                if d[1].abs() < 1e-6 {
                    if a[1] < lo || a[1] >= hi {
                        continue;
                    }
                } else {
                    let (u, v) = ((lo - a[1]) / d[1], (hi - a[1]) / d[1]);
                    (p, q) = (p.max(u.min(v)), q.min(u.max(v)));
                }
                inside = inside.max(q - p);
            }
            run = if inside > 0.0 { run + inside } else { 0.0 };
            if run >= min {
                return true;
            }
            if to >= len {
                return false;
            }
            t = to;
            if tx < tz {
                (x, tx) = (x + d[0].signum(), tx + dx);
            } else {
                (z, tz) = (z + d[2].signum(), tz + dz);
            }
        }
        false
    }
}

// ---- questions ----

impl Heights {
    /// As `Terrain::height` in the game: the same triangles.
    fn at(&self, x: f32, z: f32) -> f32 {
        let n = (self.side - 1) as f32 - 1e-3;
        let (u, v) = (((x - self.ox) / self.cx).clamp(0.0, n), ((z - self.oz) / self.cz).clamp(0.0, n));
        let (i, j) = (u as usize, v as usize);
        let (fu, fv) = (u - i as f32, v - j as f32);
        let k = j * self.side + i;
        let (b, c) = (self.h[k + 1], self.h[k + self.side]);
        if fu + fv <= 1.0 {
            let a = self.h[k];
            a + (b - a) * fu + (c - a) * fv
        } else {
            let d = self.h[k + self.side + 1];
            d + (c - d) * (1.0 - fu) + (b - d) * (1.0 - fv)
        }
    }
}

impl Block {
    /// Where a line enters it, made smaller by `less` at its edges. A thin wall
    /// keeps most of its thickness.
    fn enter(&self, a: V3, inv: V3, len: f32, less: f32) -> Option<f32> {
        let (mut t0, mut t1) = (0.05f32, len);
        for i in 0..3 {
            let s = less.min((self.hi[i] - self.lo[i]) * 0.125);
            let (u, v) = ((self.lo[i] + s - a[i]) * inv[i], (self.hi[i] - s - a[i]) * inv[i]);
            (t0, t1) = (t0.max(u.min(v)), t1.min(u.max(v)));
        }
        (t1 > t0).then_some(t0)
    }
}

impl Post {
    /// As in the game: what starts inside comes out.
    fn stops(&self, a: V3, d: V3, len: f32) -> bool {
        let flat = d[0] * d[0] + d[2] * d[2];
        if flat < 1e-4 {
            return false;
        }
        let q = [self.p[0] - a[0], self.p[2] - a[2]];
        let near = (q[0] * d[0] + q[1] * d[2]) / flat;
        let miss = (q[0] - d[0] * near).powi(2) + (q[1] - d[2] * near).powi(2);
        // a hand's breadth less, and the height where it really enters
        let r = self.r - 0.15;
        if r <= 0.0 || miss >= r * r || q[0].hypot(q[1]) < self.r + 0.1 {
            return false;
        }
        let at = near - ((self.r * self.r - miss) / flat).sqrt();
        let y = a[1] + d[1] * at;
        let slack = 0.1 + 0.2 * d[1].abs() / flat.sqrt();
        at > 0.0 && at < len && y < self.top - slack && y > self.p[1] - self.r + slack
    }
}

impl Solid {
    fn has_ground(&self, x: f32, z: f32) -> bool {
        if self.ground.side == 0 {
            return false;
        }
        if self.tiles == 0 {
            return true;
        }
        let (i, j) = ((x - self.ground.ox) / TILE, (z - self.ground.oz) / TILE);
        let n = self.tiles as f32;
        // beyond the edge the last height goes on in the game
        !(i >= 0.0 && j >= 0.0 && i < n && j < n) || !self.no_ground[j as usize * self.tiles + i as usize]
    }

    /// So far below the ground, m; nothing where there are columns.
    fn below(&self, p: V3) -> f32 {
        if self.has_ground(p[0], p[2]) { self.ground.at(p[0], p[2]) - p[1] } else { f32::MIN }
    }

    /// Calls `f` with every box and tree near a line until one says true.
    fn each(&self, a: V3, d: V3, len: f32, mut f: impl FnMut(usize) -> bool) -> bool {
        #[cfg(test)]
        let mut f = |i| {
            LOOKED.with(|l| l.set(l.get() + 1));
            f(i)
        };
        if self.huge.iter().any(|&i| f(i as usize)) {
            return true;
        }
        let g = &self.grid;
        if g.list.is_empty() {
            return false;
        }
        // the part over the grid
        let (mut t0, mut t1) = (0.0f32, len);
        for (o, n, a, d) in [(g.ox, g.nx, a[0], d[0]), (g.oz, g.nz, a[2], d[2])] {
            let hi = o + n as f32 * CELL;
            if d.abs() < 1e-9 {
                if a < o || a > hi {
                    return false;
                }
            } else {
                let (u, v) = ((o - a) / d, (hi - a) / d);
                (t0, t1) = (t0.max(u.min(v)), t1.min(u.max(v)));
            }
        }
        if t0 > t1 {
            return false;
        }
        let cell = |t: f32| {
            let p = add(a, d, t);
            let at = |v: f32, o: f32, n: usize| ((v - o) / CELL).floor().clamp(0.0, (n - 1) as f32);
            (at(p[0], g.ox, g.nx), at(p[2], g.oz, g.nz))
        };
        let (mut x, mut z) = cell(t0);
        let next = |c: f32, a: f32, o: f32, d: f32| if d > 1e-9 { ((c + 1.0) * CELL + o - a) / d } else if d < -1e-9 { (c * CELL + o - a) / d } else { f32::MAX };
        for _ in 0..g.nx + g.nz + 2 {
            let c = z as usize * g.nx + x as usize;
            if g.list[g.first[c] as usize..g.first[c + 1] as usize].iter().any(|&i| f(i as usize)) {
                return true;
            }
            let (tx, tz) = (next(x, a[0], g.ox, d[0]), next(z, a[2], g.oz, d[2]));
            if tx.min(tz) >= t1 {
                return false;
            }
            if tx < tz { x += d[0].signum() } else { z += d[2].signum() }
            if x < 0.0 || z < 0.0 || x >= g.nx as f32 || z >= g.nz as f32 {
                return false;
            }
        }
        false
    }

    fn way(a: V3, b: V3) -> Option<(V3, f32)> {
        let len = dist(a, b);
        (len > 1e-3 && len < 2_000.0).then(|| (sub(b, a).map(|v| v / len), len))
    }

    /// Something is in the way of a shot. What the game's `pvp::ray` lets
    /// through is never stopped here.
    pub fn stops_shot(&self, a: V3, b: V3) -> bool {
        let Some((d, len)) = Self::way(a, b).filter(|w| w.1 > END) else { return false };
        let len = len - END;
        let inv = d.map(|v| 1.0 / v);
        let hit = |i: usize| match self.blocks.get(i) {
            Some(b) => b.enter(a, inv, len, 0.3).is_some(),
            None => self.posts[i - self.blocks.len()].stops(a, d, len),
        };
        if self.each(a, d, len, hit) || self.columns.stops(a, d, len, SHOT_IN) {
            return true;
        }
        // the game, too, looks at the ground every metre from the muzzle on
        self.ground.side > 0 && (1..=len as usize).any(|k| self.below(add(a, d, k as f32)) > SHOT_LOW)
    }

    /// How high the open ground is; None where it is made of columns.
    pub fn ground(&self, x: f32, z: f32) -> Option<f32> {
        (self.ground.side > 0).then(|| self.ground.at(x, z))
    }

    /// The open ground or the top of the columns there, nothing else.
    pub fn floor(&self, x: f32, z: f32) -> Option<f32> {
        let top = self.columns.at((x - self.columns.ox).floor() as i32, (z - self.columns.oz).floor() as i32).last().map(|r| r.1 as f32);
        let low = (self.ground.side > 0 && self.has_ground(x, z)).then(|| self.ground.at(x, z));
        top.into_iter().chain(low).reduce(f32::max)
    }

    pub fn is_wet(&self, p: V3) -> bool {
        self.each(p, [1.0, 0.0, 0.0], 0.01, |i| self.blocks.get(i).is_some_and(|b| b.kind == WATER && p[0] > b.lo[0] && p[0] < b.hi[0] && p[2] > b.lo[2] && p[2] < b.hi[2] && p[1] < b.hi[1] + 0.3))
    }

    /// A wall, a rock, the ground or a large tree is between the two.
    pub fn stops_line(&self, a: V3, b: V3) -> bool {
        let Some((d, len)) = Self::way(a, b) else { return false };
        self.stops_craft(a, b) || self.each(a, d, len, |i| i.checked_sub(self.blocks.len()).is_some_and(|i| self.posts[i].stops(a, d, len)))
    }

    /// The rocks of real places are meshes in the game, and now and then an
    /// aircraft slips into one between two triangles.
    pub fn has_seams(&self) -> bool {
        self.ground.side > 0 && !self.columns.runs.is_empty()
    }

    /// Deep inside a wall, a rock or the ground, where no aircraft gets.
    pub fn is_inside(&self, p: V3) -> bool {
        const DEEP: f32 = 0.75;
        if self.below(p) > 1.5 {
            return true;
        }
        let in_box = |i: usize| self.blocks.get(i).is_some_and(|b| b.kind == WALL && (0..3).all(|k| p[k] > b.lo[k] + DEEP && p[k] < b.hi[k] - DEEP));
        if self.each(p, [1.0, 0.0, 0.0], 0.01, in_box) {
            return true;
        }
        self.columns.is_solid(p) && (0..3).all(|k| [-DEEP, DEEP].iter().all(|&s| {
            let mut q = p;
            q[k] += s;
            self.columns.is_solid(q)
        }))
    }

    fn stops_craft(&self, a: V3, b: V3) -> bool {
        let Some((d, len)) = Self::way(a, b) else { return false };
        let inv = d.map(|v| 1.0 / v);
        let hit = |i: usize| self.blocks.get(i).is_some_and(|b| b.kind == WALL && b.enter(a, inv, len, 0.3).is_some());
        if self.each(a, d, len, hit) || self.columns.stops(a, d, len, WALL_IN) {
            return true;
        }
        let n = len.ceil().max(1.0);
        self.ground.side > 0 && (0..=n as usize).any(|k| self.below(add(a, d, len * k as f32 / n)) > 1.0)
    }

    /// No way from `a` to `b` that bends `wide` metres to a side at most: the
    /// straight one is blocked, and so are those beside, above and below it.
    pub fn is_through(&self, a: V3, b: V3, wide: f32) -> bool {
        if !self.stops_craft(a, b) {
            return false;
        }
        let Some((d, _)) = Self::way(a, b) else { return false };
        let (s, u) = across(d);
        [s, u].iter().all(|o| [-wide, wide, wide * 0.5, wide * -0.5].iter().all(|&k| self.stops_craft(add(a, *o, k), add(b, *o, k))))
    }

    /// More than what rounding makes of the same world.
    #[cfg(test)]
    #[allow(dead_code)]
    pub fn differs(&self, o: &Solid) -> bool {
        let off = |a: &V3, b: &V3| (0..3).any(|i| (a[i] - b[i]).abs() > 0.1);
        let (g, h) = (&self.ground, &o.ground);
        let runs = self.columns.runs.iter().zip(&o.columns.runs).filter(|r| r.0 != r.1).count();
        g.h.len() != h.h.len()
            || g.h.iter().zip(&h.h).any(|(a, b)| (a - b).abs() > 0.1)
            || self.no_ground != o.no_ground
            || (self.blocks.len(), self.posts.len()) != (o.blocks.len(), o.posts.len())
            || self.blocks.iter().zip(&o.blocks).any(|(a, b)| a.kind != b.kind || off(&a.lo, &b.lo) || off(&a.hi, &b.hi))
            || self.posts.iter().zip(&o.posts).any(|(a, b)| off(&a.p, &b.p) || off(&[a.r, a.top, 0.0], &[b.r, b.top, 0.0]))
            || self.columns.runs.len() != o.columns.runs.len()
            || runs * 1000 > self.columns.runs.len()
    }

    /// Bytes in memory, about.
    pub fn size(&self) -> usize {
        self.ground.h.len() * 4 + self.columns.first.len() * 4 + self.columns.runs.len() * 4 + self.blocks.len() * 28 + self.posts.len() * 20 + (self.grid.first.len() + self.grid.list.len()) * 4
    }
}
