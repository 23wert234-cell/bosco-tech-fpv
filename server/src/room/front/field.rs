//! The field of a FRONT: laid over the flattest free land around the pad of a
//! map, always the same way for the same map.
//!
//! `u` runs from BLUE's end (-) to ORANGE's (+), `v` across, in metres from the
//! middle.
use super::super::solid::{Solid, V3};

/// from the middle to the dugouts, and to where the vehicles come from
pub const HOME: f32 = 120.0;
pub const REAR: f32 = 178.0;
/// half of the width in which things stand
pub const WIDE: f32 = 52.0;
/// between the points of a way
pub const WAY_DT: f32 = 6.0;
/// steepest ground for a vehicle
const STEEP: f32 = 0.42;

pub const POST: u8 = 0;
pub const JAMMER: u8 = 1;
pub const GUN: u8 = 2;
pub const CARRIER: u8 = 3;
pub const TRUCK: u8 = 4;
pub const DECOY_GUN: u8 = 5;
pub const DECOY_CARRIER: u8 = 6;
pub const KINDS: usize = 7;

/// For one side: kind, how far behind the middle, across.
pub const PLACES: [(u8, f32, f32); 14] = [
    (POST, 20.0, -30.0),
    (POST, 22.0, 26.0),
    (POST, 62.0, -18.0),
    (POST, 66.0, 36.0),
    (JAMMER, 44.0, 2.0),
    (JAMMER, 88.0, -34.0),
    (GUN, 50.0, 44.0),
    (GUN, 100.0, 20.0),
    (CARRIER, 0.0, 0.0),
    (CARRIER, 0.0, 0.0),
    (TRUCK, 0.0, 0.0),
    (TRUCK, 0.0, 0.0),
    (DECOY_GUN, 36.0, -46.0),
    (DECOY_CARRIER, 78.0, 48.0),
];
/// starting places of a side
pub const STARTS: usize = 12;

/// Half width, height and half length of each kind, m.
pub const SIZE: [[f32; 3]; KINDS] = [[2.4, 1.6, 2.4], [1.3, 5.0, 1.3], [1.5, 2.6, 1.5], [1.5, 2.7, 3.1], [1.3, 2.8, 3.6], [1.5, 2.6, 1.5], [1.5, 2.7, 3.1]];

pub fn drives(kind: u8) -> bool {
    matches!(kind, CARRIER | TRUCK)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub kind: u8,
    pub side: u8,
    /// on the ground
    pub at: V3,
    /// nose -Z turned by this around Y; the own rear is behind it
    pub yaw: f32,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Way {
    pub pts: Vec<V3>,
    /// under a net or beside something that hides: m along it
    pub cover: Vec<f32>,
    pub long: f32,
}

impl Way {
    pub fn new(pts: Vec<V3>) -> Way {
        let long = pts.windows(2).map(|p| flat(p[0], p[1])).sum();
        Way { pts, cover: Vec::new(), long }
    }

    /// Place and heading so many metres along it.
    pub fn at(&self, s: f32) -> (V3, f32) {
        let mut left = s.clamp(0.0, self.long);
        for p in self.pts.windows(2) {
            let l = flat(p[0], p[1]);
            if left <= l || std::ptr::eq(&p[1], self.pts.last().unwrap()) {
                let k = (left / l.max(1e-3)).min(1.0);
                return ([0, 1, 2].map(|i| p[0][i] + (p[1][i] - p[0][i]) * k), heading(p[0], p[1]));
            }
            left -= l;
        }
        (self.pts.first().copied().unwrap_or_default(), 0.0)
    }
}

pub fn flat(a: V3, b: V3) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

/// Yaw with which -Z looks from `a` to `b`.
pub fn heading(a: V3, b: V3) -> f32 {
    (a[0] - b[0]).atan2(a[2] - b[2])
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Field {
    pub mid: [f32; 2],
    /// yaw that looks along `u`
    pub yaw: f32,
    /// both sides in the order of `PLACES`, BLUE first
    pub spots: Vec<Spot>,
    /// ways of the carriers (two a side, to the end of the other one), then
    /// of the trucks (one a side)
    pub ways: Vec<Way>,
    pub starts: [Vec<V3>; 2],
}

impl Field {
    pub fn to_map(&self, u: f32, v: f32) -> [f32; 2] {
        let (s, c) = self.yaw.sin_cos();
        [self.mid[0] - s * u + c * v, self.mid[1] - c * u - s * v]
    }

    pub fn from_map(&self, x: f32, z: f32) -> [f32; 2] {
        let (s, c) = self.yaw.sin_cos();
        let (x, z) = (x - self.mid[0], z - self.mid[1]);
        [-s * x - c * z, c * x - s * z]
    }

    /// Towards the enemy of a side.
    pub fn ahead(&self, side: u8) -> f32 {
        if side == 0 { self.yaw } else { self.yaw + std::f32::consts::PI }
    }

    /// Where the aerial of a side stands.
    pub fn mast(&self, side: u8) -> V3 {
        let h = &self.starts[side as usize % 2];
        let n = h.len().max(1) as f32;
        let sum = h.iter().fold([0.0; 3], |a, p| [0, 1, 2].map(|i| a[i] + p[i] / n));
        [sum[0], sum[1] + 12.0, sum[2]]
    }

    pub fn way_of(side: u8, n: usize, kind: u8) -> usize {
        if kind == TRUCK { 4 + side as usize } else { side as usize * 2 + n % 2 }
    }

    /// None: there is no room for one on this map.
    /// The same one, and the sides have each other's end.
    pub fn swapped(&self) -> Field {
        let mut f = self.clone();
        f.yaw += std::f32::consts::PI;
        f.spots.rotate_left(PLACES.len());
        f.spots.iter_mut().for_each(|s| s.side = 1 - s.side);
        f.ways = [2, 3, 0, 1, 5, 4].map(|i| self.ways[i].clone()).to_vec();
        f.starts.swap(0, 1);
        f
    }

    pub fn new(land: &Solid) -> Option<Field> {
        let pad = land.pad;
        let mut list: Vec<(f32, [f32; 2], f32)> = Vec::new();
        for (i, j) in (-6..=6).flat_map(|i| (-6..=6).map(move |j| (i, j))) {
            for turn in 0..12 {
                let f = Field { mid: [pad[0] + i as f32 * 40.0, pad[2] + j as f32 * 40.0], yaw: turn as f32 * std::f32::consts::PI / 12.0, ..Field::default() };
                let cost = f.cost(land) + 0.2 * (i as f32).hypot(j as f32);
                list.push((cost, f.mid, f.yaw));
            }
        }
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
        // the best that is about as good from both ends, of different ones
        let mut best: Option<(f32, Field)> = None;
        let mut tried: Vec<([f32; 2], f32)> = Vec::new();
        for (_, mid, yaw) in list.into_iter().take(400) {
            if tried.iter().any(|t| (t.0[0] - mid[0]).hypot(t.0[1] - mid[1]) < 60.0 && (t.1 - yaw).abs() < 0.4) {
                continue;
            }
            let mut f = Field { mid, yaw, ..Field::default() };
            if f.build(land).is_none() {
                continue;
            }
            tried.push((mid, yaw));
            // (the later ones are worse land)
            let odd = (f.view(land, 0) - f.view(land, 1)).abs() + tried.len() as f32 * 0.004;
            if best.as_ref().is_none_or(|b| odd < b.0) {
                best = Some((odd, f));
            }
            if odd < 0.03 || tried.len() == 16 {
                break;
            }
        }
        best.map(|b| b.1)
    }

    /// How bad the land is, from points all over it.
    fn cost(&self, land: &Solid) -> f32 {
        let (mut bad, mut n, mut ends) = (0.0, 0, [0.0f32; 2]);
        for i in -11i32..=11 {
            let mut last: Option<f32> = None;
            for j in -4..=4 {
                let [x, z] = self.to_map(i as f32 * 16.0, j as f32 * 14.0);
                n += 1;
                let Some(h) = open(land, x, z, 2.0) else {
                    // the ends and the middle matter most
                    bad += if i == 0 { 4.0 } else { 3.0 };
                    last = None;
                    continue;
                };
                if let Some(l) = last {
                    bad += (((h - l).abs() / 14.0 - 0.06).max(0.0) * 8.0).min(3.0);
                }
                last = Some(h);
                if i.abs() == 11 {
                    ends[(i > 0) as usize] += h / 9.0;
                }
            }
        }
        bad * 100.0 / n as f32 + (ends[0] - ends[1]).abs() * 0.4
    }

    /// How much of the other half this side has a link to, low over the
    /// ground, less what the guns there see.
    pub fn view(&self, land: &Solid, side: u8) -> f32 {
        let mast = self.mast(side);
        let s = side as f32 * 2.0 - 1.0;
        let guns: Vec<V3> = self.spots.iter().filter(|t| t.kind == GUN && t.side != side).map(|t| [t.at[0], t.at[1] + 2.4, t.at[2]]).collect();
        let (mut n, mut sum) = (0, 0.0);
        for (i, j) in (0..13).flat_map(|i| (-4..=4).map(move |j| (i, j))) {
            let [x, z] = self.to_map(-s * i as f32 * 12.0, j as f32 * 12.0);
            let Some(y) = land.floor(x, z) else { continue };
            n += 1;
            let p = [x, y + 9.0, z];
            sum += if land.stops_shot(mast, p) { 0.0 } else { 1.0 };
            sum -= guns.iter().filter(|g| super::super::super::solid::dist(**g, p) < 80.0 && !land.stops_shot(**g, p)).count() as f32 * 0.4;
        }
        sum / n.max(1) as f32
    }

    fn build(&mut self, land: &Solid) -> Option<()> {
        let mut g = Grid::new(self, land);
        g.only_largest();
        for side in 0..2u8 {
            let s = side as f32 * 2.0 - 1.0;
            let home = g.near(s * HOME, 0.0, 3.0, 34.0)?;
            let mut starts = Vec::new();
            for k in 0..120 {
                // rows of six across
                let (row, col) = (k / 10, k % 10);
                let (u, v) = (home[0] + s * (row as f32 * 5.0 - 5.0), home[1] + (col as f32 - 4.5) * 5.0);
                let [x, z] = self.to_map(u, v);
                if let Some(y) = open(land, x, z, 1.5) {
                    starts.push([x, y, z]);
                }
                if starts.len() == STARTS {
                    break;
                }
            }
            if starts.len() < STARTS {
                return None;
            }
            self.starts[side as usize] = starts;
            for (kind, u, v) in PLACES {
                // both sides see the same field: turned by half a turn
                let at = if drives(kind) { home } else { g.near(s * u, s * v, 3.0, 26.0)? };
                let [x, z] = self.to_map(at[0], at[1]);
                self.spots.push(Spot { kind, side, at: [x, land.floor(x, z)?, z], yaw: self.ahead(side) });
            }
        }
        for side in 0..2u8 {
            let s = side as f32 * 2.0 - 1.0;
            for n in [-1.0, 1.0] {
                let from = g.near(s * REAR, s * n * 30.0, 2.0, 40.0)?;
                let to = g.near(-s * (HOME - 12.0), s * n * 26.0, 2.0, 40.0)?;
                let pts = g.way(from, to, Some(s * n * 26.0))?;
                self.ways.push(self.on_ground(land, pts)?);
            }
        }
        for side in 0..2u8 {
            let s = side as f32 * 2.0 - 1.0;
            let from = g.near(s * REAR, s * 46.0, 2.0, 46.0)?;
            let to = g.near(s * (HOME + 6.0), -s * 24.0, 2.0, 40.0)?;
            let pts = g.way(from, to, None)?;
            self.ways.push(self.on_ground(land, pts)?);
        }
        for i in 0..self.ways.len() {
            self.ways[i].cover = self.cover(land, &self.ways[i]);
        }
        Some(())
    }

    /// Nets over a way every 55 m, and next to what is high.
    fn cover(&self, _land: &Solid, w: &Way) -> Vec<f32> {
        let n = ((w.long - 30.0) / 55.0) as usize;
        (0..n).map(|i| 32.0 + i as f32 * 55.0).filter(|s| *s < w.long - 12.0).collect()
    }

    fn on_ground(&self, land: &Solid, pts: Vec<[f32; 2]>) -> Option<Way> {
        let p = pts.into_iter().map(|p| {
            let [x, z] = self.to_map(p[0], p[1]);
            Some([x, land.floor(x, z)?, z])
        });
        Some(Way::new(p.collect::<Option<_>>()?))
    }
}

/// The ground there, if nothing stands on it within `r` and it is dry.
pub fn open(land: &Solid, x: f32, z: f32, r: f32) -> Option<f32> {
    let y = land.floor(x, z)?;
    if land.is_wet([x, y + 0.1, z]) {
        return None;
    }
    for k in 0..4 {
        let (s, c) = (k as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
        let q = [x + c * r, 0.0, z + s * r];
        let h = land.floor(q[0], q[2])?;
        // a step of the ground is a wall, too
        if (h - y).abs() > 0.5 + STEEP * r || land.stops_line([x, y + 1.0, z], [q[0], h + 1.0, q[2]]) {
            return None;
        }
    }
    (!land.stops_line([x, y + 0.5, z], [x + 0.02, y + 5.0, z])).then_some(y)
}

/// Squares of 6 m over the field.
struct Grid {
    nu: usize,
    nv: usize,
    h: Vec<Option<f32>>,
}

const CELL: f32 = 6.0;
const HALF_V: f32 = 90.0;

impl Grid {
    fn new(f: &Field, land: &Solid) -> Grid {
        let (nu, nv) = ((2.0 * (REAR + 24.0) / CELL) as usize + 1, (2.0 * HALF_V / CELL) as usize + 1);
        let mut h = Vec::with_capacity(nu * nv);
        for j in 0..nv {
            for i in 0..nu {
                let [x, z] = f.to_map(i as f32 * CELL - REAR - 24.0, j as f32 * CELL - HALF_V);
                h.push(open(land, x, z, 2.2));
            }
        }
        Grid { nu, nv, h }
    }

    /// Only land a vehicle gets to, no roofs and ledges.
    fn only_largest(&mut self) {
        let mut part = vec![0u32; self.h.len()];
        let (mut n, mut best) = (0, (0, 0));
        for k in 0..self.h.len() {
            if self.h[k].is_none() || part[k] != 0 {
                continue;
            }
            n += 1;
            part[k] = n;
            let (mut todo, mut size) = (vec![k], 0);
            while let Some(k) = todo.pop() {
                size += 1;
                let (i, j, h) = ((k % self.nu) as i32, (k / self.nu) as i32, self.h[k].unwrap());
                for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let Some(hn) = self.get(i + di, j + dj) else { continue };
                    let o = (j + dj) as usize * self.nu + (i + di) as usize;
                    if part[o] == 0 && (hn - h).abs() < STEEP * CELL {
                        part[o] = n;
                        todo.push(o);
                    }
                }
            }
            best = best.max((size, n));
        }
        for (h, p) in self.h.iter_mut().zip(part) {
            if p != best.1 {
                *h = None;
            }
        }
    }

    fn place(&self, k: usize) -> [f32; 2] {
        [(k % self.nu) as f32 * CELL - REAR - 24.0, (k / self.nu) as f32 * CELL - HALF_V]
    }

    /// The nearest free place with `room` metres of fairly level ground around.
    fn near(&self, u: f32, v: f32, room: f32, far: f32) -> Option<[f32; 2]> {
        let d = |k: &usize| {
            let p = self.place(*k);
            (p[0] - u).hypot(p[1] - v)
        };
        let ring = (room / CELL).ceil() as i32;
        let good = |k: &usize| {
            let (i, j) = ((k % self.nu) as i32, (k / self.nu) as i32);
            let Some(h) = self.h[*k] else { return false };
            (-ring..=ring).all(|a| (-ring..=ring).all(|b| self.get(i + a, j + b).is_some_and(|q| (q - h).abs() < STEEP * CELL * 1.4)))
        };
        (0..self.h.len()).filter(|k| d(k) < far && good(k)).min_by(|a, b| d(a).total_cmp(&d(b))).map(|k| self.place(k))
    }

    fn get(&self, i: i32, j: i32) -> Option<f32> {
        if i < 0 || j < 0 || i >= self.nu as i32 || j >= self.nv as i32 {
            return None;
        }
        self.h[j as usize * self.nu + i as usize]
    }

    fn cell(&self, p: [f32; 2]) -> usize {
        let i = ((p[0] + REAR + 24.0) / CELL).round().clamp(0.0, self.nu as f32 - 1.0) as usize;
        let j = ((p[1] + HALF_V) / CELL).round().clamp(0.0, self.nv as f32 - 1.0) as usize;
        j * self.nu + i
    }

    /// The cheapest way for a vehicle: level, and along `lane` if given.
    fn way(&self, from: [f32; 2], to: [f32; 2], lane: Option<f32>) -> Option<Vec<[f32; 2]>> {
        use std::collections::BinaryHeap;
        let (a, b) = (self.cell(from), self.cell(to));
        let mut best = vec![f32::MAX; self.h.len()];
        let mut back = vec![usize::MAX; self.h.len()];
        let mut q = BinaryHeap::new();
        best[a] = 0.0;
        q.push((std::cmp::Reverse(0u32), a));
        while let Some((_, k)) = q.pop() {
            if k == b {
                break;
            }
            let (i, j, h) = ((k % self.nu) as i32, (k / self.nu) as i32, self.h[k]?);
            for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let Some(hn) = self.get(i + di, j + dj) else { continue };
                let long = CELL * if di != 0 && dj != 0 { std::f32::consts::SQRT_2 } else { 1.0 };
                let steep = (hn - h).abs() / long;
                if steep > STEEP || (di != 0 && dj != 0 && (self.get(i + di, j).is_none() || self.get(i, j + dj).is_none())) {
                    continue;
                }
                let n = (j + dj) as usize * self.nu + (i + di) as usize;
                let off = lane.map_or(0.0, |l| ((self.place(n)[1] - l).abs() / 30.0).min(2.0));
                let c = best[k] + long * (1.0 + 6.0 * steep + off);
                if c < best[n] {
                    (best[n], back[n]) = (c, k);
                    q.push((std::cmp::Reverse((c * 16.0) as u32), n));
                }
            }
        }
        if best[b] == f32::MAX {
            return None;
        }
        let mut p = vec![self.place(b)];
        let mut k = b;
        while k != a {
            k = back[k];
            p.push(self.place(k));
        }
        p.reverse();
        // corners of the squares away, twice
        for _ in 0..2 {
            let q = p.clone();
            for i in 1..p.len().saturating_sub(1) {
                p[i] = [0, 1].map(|c| (q[i - 1][c] + 2.0 * q[i][c] + q[i + 1][c]) * 0.25);
            }
        }
        Some(p)
    }
}
