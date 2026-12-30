//! Parts that things are built from: bevelled boxes, tubes, steel sections,
//! walls with real openings. Every thing says what it touches, so
//! `check.rs` can find what clips, floats or flickers.
use super::*;

pub const MATS: usize = 15;

/// In the order of `DRAWN`.
#[derive(Clone, Copy, PartialEq, Debug)]
#[allow(dead_code)]
pub enum Mat {
    Concrete,
    /// ribbed steel sheet, ribs along the fall line
    Sheet,
    /// painted steel; `wear` 0..1 is how much rust shows
    Metal,
    Rubber,
    Glass,
    Gravel,
    Rock,
    Props,
    Plants,
    /// walls of field stone
    Stone,
    /// boards and beams with their grain upright, and level
    Wood,
    Plank,
    Shingle,
    Plaster,
    Brick,
}

/// From, to, side of the squares it is drawn in.
pub const REACH: [(f32, f32, f32); 14] = [
    (0.0, f32::MAX, 64.0),
    // rails, frames
    (0.0, 190.0, 48.0),
    // bolts, handles
    (0.0, 50.0, 24.0),
    // trees close, further, far
    (0.0, 58.0, 64.0),
    (58.0, 210.0, 64.0),
    (210.0, f32::MAX, 64.0),
    // half of the grass
    (0.0, 26.0, 24.0),
    // bevelled boxes, and what they are further off, of the first two
    (0.0, 70.0, 64.0),
    (70.0, f32::MAX, 64.0),
    (70.0, 190.0, 64.0),
    // the same for thin bars
    (0.0, 28.0, 32.0),
    (28.0, f32::MAX, 32.0),
    (28.0, 190.0, 32.0),
    // woods: closer, each tree is drawn by itself (`Kit::woods`)
    (WOOD_NEAR, f32::MAX, 48.0),
];
pub const WOOD: u8 = 13;
pub const WOOD_NEAR: f32 = 38.0;

pub struct Tri {
    pub i: [u32; 3],
    pub mat: Mat,
    pub reach: u8,
    pub solid: bool,
    /// stands in for something finer when seen from far
    #[cfg_attr(not(test), allow(dead_code))]
    pub plain: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// rests on the ground
    Stands,
    /// is held by what it joins
    Held,
    /// a belt or pipe: may never cut a wall, joined or not
    Runs,
    /// lies in the water
    Floats,
    /// trees and grass: only looked at
    Grows,
}

// (names and joins are for the check)
#[cfg_attr(not(test), allow(dead_code))]
pub struct Thing {
    pub name: String,
    pub kind: Kind,
    /// its triangles
    pub from: usize,
    pub to: usize,
    /// names (or their beginnings) of what it may touch
    pub joins: Vec<String>,
}

/// A hole in a wall: left, right, bottom, top in metres from its corner.
#[derive(Clone, Copy)]
pub struct Hole {
    pub x0: f32,
    pub x1: f32,
    pub y0: f32,
    pub y1: f32,
    pub fill: Fill,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Fill {
    Open,
    /// panes across and up
    Window(u8, u8),
    Door,
    /// rolled down this far, 0..1
    Shutter(f32),
}

pub struct Kit {
    pub v: Vec<Vertex>,
    pub t: Vec<Tri>,
    pub things: Vec<Thing>,
    pub reach: Vec<(f32, f32, f32)>,
    /// where the next parts go
    pub at: Affine3A,
    pub mat: Mat,
    pub col: [f32; 3],
    pub wear: f32,
    pub lod: u8,
    pub solid: bool,
    pub(super) plain: bool,
    /// 1 and 2: the close and the plain shape of `twice`
    pass: u8,
    /// no bevels
    pub sharp: bool,
    /// long sides get a corner every so many metres
    pub grain: f32,
    /// trees of the woods: foot, height, number
    pub woods: Vec<(Vec3, f32, i32)>,
    /// height the dust of the yard splashes up from
    pub foot: f32,
    /// which sheet of plants is used: 0 leaf trees, 1 firs, too
    pub sheet: u8,
    /// close trees have more and smaller twigs
    pub leafy: bool,
    /// where lanterns hang (`Style::lamps`), and how bright
    pub lamps: Vec<(Vec3, f32)>,
}

use macroquad::math::Affine3A;

pub fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

impl Kit {
    pub fn new() -> Kit {
        Kit { leafy: false, v: Vec::new(), t: Vec::new(), things: Vec::new(), reach: REACH.to_vec(), at: Affine3A::IDENTITY, mat: Mat::Concrete, col: [0.6; 3], wear: 0.3, lod: 0, solid: true, plain: false, pass: 0, sharp: false, grain: 2.6, woods: Vec::new(), foot: 0.0, sheet: 0, lamps: Vec::new() }
    }

    /// Puts what `f` builds for each of `jobs` behind this kit. `room` is about
    /// how many corners and triangles there will be: a browser has one core and
    /// little memory, so there every part goes in at once, without a second
    /// copy of all of them.
    pub fn gather<T: Sync>(mut self, _room: (usize, usize), jobs: &[T], f: impl Fn(&T) -> Kit + Sync) -> Kit {
        self.end();
        #[cfg(target_arch = "wasm32")]
        {
            self.v.reserve_exact(_room.0.saturating_sub(self.v.len()));
            self.t.reserve_exact(_room.1.saturating_sub(self.t.len()));
            for j in jobs {
                self.add(f(j));
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        for p in places::spread(jobs, f) {
            self.add(p);
        }
        self
    }

    fn add(&mut self, mut p: Kit) {
        p.end();
        let (v, t) = (self.v.len() as u32, self.t.len());
        self.v.append(&mut p.v);
        self.t.extend(p.t.into_iter().map(|q| Tri { i: q.i.map(|i| i + v), ..q }));
        self.things.extend(p.things.into_iter().map(|q| Thing { from: q.from + t, to: q.to + t, ..q }));
        self.woods.append(&mut p.woods);
        self.lamps.append(&mut p.lamps);
    }

    /// Everything until the next one belongs to this thing.
    pub fn thing(&mut self, name: impl Into<String>, kind: Kind, joins: &[&str]) {
        self.end();
        self.things.push(Thing { name: name.into(), kind, from: self.t.len(), to: usize::MAX, joins: joins.iter().map(|j| j.to_string()).collect() });
        (self.at, self.lod, self.solid, self.wear) = (Affine3A::IDENTITY, 0, true, 0.3);
    }

    pub fn end(&mut self) {
        if let Some(t) = self.things.last_mut().filter(|t| t.to == usize::MAX) {
            t.to = self.t.len();
        }
    }

    pub fn paint(&mut self, mat: Mat, col: [f32; 3]) -> &mut Kit {
        (self.mat, self.col) = (mat, col);
        self
    }

    /// Turned by `yaw` and put at `p`; x of the part then points along (cos, -sin).
    pub fn place(&mut self, p: Vec3, yaw: f32) {
        self.at = Affine3A::from_rotation_translation(Quat::from_rotation_y(yaw), p);
        self.foot = p.y;
    }

    /// Do something in a frame inside the present one.
    pub fn within(&mut self, a: Affine3A, f: impl FnOnce(&mut Kit)) {
        let was = self.at;
        self.at = was * a;
        f(self);
        self.at = was;
    }

    /// Small parts only seen from close by, nothing to hit.
    pub fn fine(&mut self, lod: u8, f: impl FnOnce(&mut Kit)) {
        if self.pass == 2 {
            return;
        }
        let was = (self.lod, self.solid);
        (self.lod, self.solid) = (lod, false);
        f(self);
        (self.lod, self.solid) = was;
    }

    pub fn vert(&mut self, p: Vec3, n: Vec3) -> u32 {
        let (p, n) = (self.at.transform_point3(p), self.at.transform_vector3(n).normalize_or_zero());
        // the way the shader lays out the materials
        let t = if n.x.hypot(n.z) < 0.02 { Vec3::X } else { v3(n.z, 0.0, -n.x).normalize() };
        let b = n.cross(t);
        let mut v = Vertex::new2(p, vec2(p.dot(t), -p.dot(b)), Color::new(self.col[0], self.col[1], self.col[2], 1.0));
        v.normal = n.extend(if self.mat == Mat::Metal { self.wear } else { p.y - self.foot });
        self.v.push(v);
        self.v.len() as u32 - 1
    }

    /// Weather on old masonry: what has been added since corner `from` gets
    /// spots, streaks from its top down and a dark foot, seen from far as well.
    pub fn weather(&mut self, from: usize, mat: Mat, foot: f32, top: f32) {
        let mut mine = vec![false; self.v.len() - from];
        let first = self.t.iter().rposition(|t| (t.i[0] as usize) < from).map_or(0, |i| i + 1);
        for t in self.t[first..].iter().filter(|t| t.mat == mat) {
            for i in t.i {
                if i as usize >= from {
                    mine[i as usize - from] = true;
                }
            }
        }
        for (v, _) in self.v[from..].iter_mut().zip(mine).filter(|v| v.1) {
            let (p, n) = (v.position, v.normal);
            let s = p.x * n.z - p.z * n.x;
            let noise = crate::places::noise2;
            let h = ((p.y - foot) / (top - foot).max(1.0)).clamp(0.0, 1.0);
            let spots = 0.24 * noise(s / 6.5, p.y / 4.0, 71.0) + 0.20 * noise(s / 21.0, p.y / 11.0, 72.0);
            let run = (noise(s / 1.9, p.y / 26.0, 73.0) - 0.05).max(0.0) * (0.25 + 0.75 * h);
            let damp = (1.0 - (p.y - foot) / 2.2).clamp(0.0, 1.0) * (0.24 + 0.12 * noise(s / 3.0, 0.0, 74.0));
            let k = (1.03 + spots - 0.60 * run - damp).clamp(0.42, 1.4);
            // rust and lime by turns
            let warm = 0.10 * noise(s / 9.0, p.y / 7.0, 75.0);
            for (c, w) in [1.0 + warm, 1.0, 1.0 - warm].into_iter().enumerate() {
                v.color[c] = (v.color[c] as f32 * k * w).clamp(0.0, 255.0) as u8;
            }
        }
    }

    pub fn tri(&mut self, i: [u32; 3]) {
        // one can hit the plain shape, it is as large as the fine one
        let (reach, plain, solid) = match self.pass {
            0 => (self.lod, self.plain, self.solid),
            1 => (if self.lod == 2 { 2 } else { 7 }, false, false),
            _ => (8, true, self.solid),
        };
        self.t.push(Tri { i, mat: self.mat, reach, solid, plain });
    }

    /// Vehicles: as they are from close by, and once more in plain shapes
    /// for further off and to fly into.
    pub fn twice(&mut self, f: impl Fn(&mut Kit)) {
        for pass in [1, 2] {
            self.pass = pass;
            f(self);
        }
        self.pass = 0;
    }

    /// Corners of something round.
    fn around(&self, n: usize) -> usize {
        if self.pass == 2 { (n / 3).max(4) } else { n }
    }

    /// Corners anticlockwise as seen from outside; long sides get corners in
    /// between, closer to the ends, for the light to follow.
    pub fn quad(&mut self, p: [Vec3; 4]) {
        let n = (p[2] - p[0]).cross(p[3] - p[1]).normalize_or_zero();
        self.sheet(p, [n; 4]);
    }

    fn cuts(l: f32, grain: f32) -> Vec<f32> {
        if l < grain * 0.62 {
            return vec![0.0, 1.0];
        }
        let e = 0.45 / l;
        let n = ((l - 0.9) / grain).ceil().max(1.0) as usize;
        let mut c = vec![0.0];
        c.extend((0..=n).map(|k| e + (1.0 - 2.0 * e) * k as f32 / n as f32));
        c.push(1.0);
        c
    }

    pub fn sheet(&mut self, p: [Vec3; 4], n: [Vec3; 4]) {
        let (a, b) = if self.pass == 0 && (self.lod == 0 || self.lod >= 7) { (Self::cuts((p[1] - p[0]).length().max((p[2] - p[3]).length()), self.grain), Self::cuts((p[3] - p[0]).length().max((p[2] - p[1]).length()), self.grain)) } else { (vec![0.0, 1.0], vec![0.0, 1.0]) };
        let first = self.v.len() as u32;
        for y in &b {
            for x in &a {
                let l = |q: [Vec3; 4]| q[0].lerp(q[1], *x).lerp(q[3].lerp(q[2], *x), *y);
                self.vert(l(p), l(n));
            }
        }
        let w = a.len() as u32;
        for j in 0..b.len() as u32 - 1 {
            for i in 0..w - 1 {
                let k = first + j * w + i;
                self.tri([k, k + 1, k + w + 1]);
                self.tri([k, k + w + 1, k + w]);
            }
        }
    }

    /// A box with its edges taken off.
    pub fn block(&mut self, lo: Vec3, hi: Vec3, bevel: f32) {
        let (c, h) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
        let e = if self.sharp || self.pass == 2 || self.pass == 1 && bevel < 0.0125 { 0.0 } else { bevel.min(h.min_element() * 0.45) };
        let (wear, lod, solid) = (self.wear, self.lod, self.solid);
        if e >= 0.004 && lod < 2 && self.pass == 0 {
            let near = if e < 0.0125 { 10 } else { 7 };
            (self.lod, self.plain) = (near + 1 + lod, true);
            self.block(lo, hi, 0.0);
            (self.lod, self.plain, self.solid) = (near, false, false);
        }
        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        for a in 0..3 {
            let (n, u, w) = (axes[a], axes[(a + 1) % 3], axes[(a + 2) % 3]);
            let (hu, hw) = (h.dot(u) - e, h.dot(w) - e);
            for s in [1.0f32, -1.0] {
                let o = c + n * h.dot(n) * s;
                let (u, hu) = (u * s, hu);
                self.quad([o - u * hu - w * hw, o + u * hu - w * hw, o + u * hu + w * hw, o - u * hu + w * hw]);
            }
            if e < 0.004 {
                continue;
            }
            // the four edges along this axis, worn a little more
            self.wear = wear + 0.12;
            let l = h.dot(n) - e;
            for (su, sw) in [(1.0f32, 1.0f32), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
                let p1 = c + u * su * h.dot(u) + w * sw * hw;
                let p2 = c + u * su * hu + w * sw * h.dot(w);
                let (n1, n2) = (u * su, w * sw);
                let (p1, p2, n1, n2) = if su * sw > 0.0 { (p1, p2, n1, n2) } else { (p2, p1, n2, n1) };
                self.sheet([p1 - n * l, p2 - n * l, p2 + n * l, p1 + n * l], [n1, n2, n2, n1]);
            }
            self.wear = wear;
        }
        if e >= 0.004 {
            for k in 0..8 {
                let s = v3(if k & 1 > 0 { 1.0 } else { -1.0 }, if k & 2 > 0 { 1.0 } else { -1.0 }, if k & 4 > 0 { 1.0 } else { -1.0 });
                let q = |a: Vec3| c + s * (h - Vec3::splat(e) + a * e);
                let i = [Vec3::X, Vec3::Y, Vec3::Z].map(|a| self.vert(q(a), a * s));
                self.tri(if s.x * s.y * s.z > 0.0 { i } else { [i[0], i[2], i[1]] });
            }
        }
        (self.lod, self.solid) = (lod, solid);
    }

    /// Box around its middle.
    pub fn cube(&mut self, c: Vec3, size: Vec3, bevel: f32) {
        self.block(c - size * 0.5, c + size * 0.5, bevel);
    }

    /// Frame whose y runs from a to b, z as much up as it can.
    pub fn frame(a: Vec3, b: Vec3) -> (Affine3A, f32) {
        let y = (b - a).normalize_or_zero();
        let x = if y.y.abs() > 0.999 { Vec3::X } else { y.cross(Vec3::Y).normalize() };
        (Affine3A::from_mat3_translation(macroquad::math::Mat3::from_cols(x, y, x.cross(y)), a), (b - a).length())
    }

    /// Square bar from a to b: `w` level, `h` upright.
    pub fn bar(&mut self, a: Vec3, b: Vec3, w: f32, h: f32) {
        let (f, l) = Self::frame(a, b);
        self.within(f, |k| k.block(v3(-w * 0.5, 0.0, -h * 0.5), v3(w * 0.5, l, h * 0.5), (w.min(h) * 0.12).min(0.02)));
    }

    /// Rolled steel from a to b: a web and two flanges.
    pub fn girder(&mut self, a: Vec3, b: Vec3, w: f32, h: f32) {
        let (f, l) = Self::frame(a, b);
        let t = (w * 0.09).max(0.012);
        self.within(f, |k| {
            let (lod, solid) = (k.lod, k.solid);
            if k.pass == 2 {
                return k.block(v3(-w * 0.5, 0.0, -h * 0.5), v3(w * 0.5, l, h * 0.5), 0.0);
            }
            if lod == 0 && k.pass == 0 {
                (k.lod, k.plain) = (8, true);
                k.block(v3(-w * 0.5, 0.0, -h * 0.5), v3(w * 0.5, l, h * 0.5), 0.0);
                (k.lod, k.plain, k.solid) = (7, false, false);
            }
            let (x, z) = (w * 0.5, h * 0.5);
            // around the section, corner to corner
            let ring = [(-x, -z), (x, -z), (x, t - z), (t * 0.5, t - z), (t * 0.5, z - t), (x, z - t), (x, z), (-x, z), (-x, z - t), (-t * 0.5, z - t), (-t * 0.5, t - z), (-x, t - z)];
            for i in 0..12 {
                let (p, q) = (ring[i], ring[(i + 1) % 12]);
                k.quad([v3(q.0, 0.0, q.1), v3(p.0, 0.0, p.1), v3(p.0, l, p.1), v3(q.0, l, q.1)]);
            }
            for (y, up) in [(0.0, false), (l, true)] {
                for (x0, x1, z0, z1) in [(-x, x, -z, t - z), (-x, x, z - t, z), (-t * 0.5, t * 0.5, t - z, z - t)] {
                    let q = [v3(x0, y, z0), v3(x1, y, z0), v3(x1, y, z1), v3(x0, y, z1)];
                    k.quad(if up { [q[3], q[2], q[1], q[0]] } else { q });
                }
            }
            (k.lod, k.solid) = (lod, solid);
        });
    }

    /// Round bar or pipe, thinner or wider at its end.
    pub fn cone(&mut self, a: Vec3, b: Vec3, r0: f32, r1: f32, n: usize, caps: bool) {
        let n = self.around(n);
        let (f, l) = Self::frame(a, b);
        let upright = self.at.transform_vector3(b - a).normalize_or_zero().y.abs() > 0.8;
        self.within(f, |k| {
            let cuts = if k.lod == 0 && k.pass == 0 { Self::cuts(l, k.grain) } else { vec![0.0, 1.0] };
            let first = k.v.len() as u32;
            let m = n as u32 + 1;
            for y in &cuts {
                for i in 0..=n {
                    let (s, c) = (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
                    let r = r0 + (r1 - r0) * y;
                    k.vert(v3(c * r, l * y, -s * r), v3(c, (r0 - r1) / l.max(0.001), -s));
                    if upright {
                        // laid around it, not each side for itself
                        if let Some(v) = k.v.last_mut() {
                            v.uv.x = i as f32 / n as f32 * std::f32::consts::TAU * r0.max(r1);
                        }
                    }
                }
            }
            for j in 0..cuts.len() as u32 - 1 {
                for i in 0..m - 1 {
                    let q = first + j * m + i;
                    k.tri([q, q + 1, q + m + 1]);
                    k.tri([q, q + m + 1, q + m]);
                }
            }
            if caps {
                k.disc(v3(0.0, l, 0.0), Vec3::Y, r1, n);
                k.disc(Vec3::ZERO, -Vec3::Y, r0, n);
            }
        });
    }

    pub fn tube(&mut self, a: Vec3, b: Vec3, r: f32, n: usize) {
        self.cone(a, b, r, r, n, true);
    }

    pub fn disc(&mut self, c: Vec3, n: Vec3, r: f32, sides: usize) {
        let sides = self.around(sides);
        if r < 0.002 {
            return;
        }
        let u = if n.y.abs() > 0.9 { Vec3::X } else { n.cross(Vec3::Y).normalize() };
        let w = n.cross(u);
        let mid = self.vert(c, n);
        let first = mid + 1;
        for i in 0..=sides {
            let (s, k) = (i as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
            self.vert(c + (u * k + w * s) * r, n);
        }
        for i in 0..sides as u32 {
            self.tri([mid, first + i, first + i + 1]);
        }
    }

    /// Something turned on a lathe: (radius, height) from the bottom up around
    /// the line from `a` along `axis`.
    pub fn lathe(&mut self, a: Vec3, axis: Vec3, shape: &[(f32, f32)], n: usize) {
        let n = self.around(n);
        let (f, _) = Self::frame(a, a + axis);
        let plain = [shape[0], shape[shape.len() / 2], shape[shape.len() - 1]];
        let shape = if self.pass == 2 && shape.len() > 4 { &plain } else { shape };
        // what covers a large vessel is laid around it, not each side for itself:
        // that would draw it out or squeeze it
        let wide = shape.iter().map(|p| p.0).fold(0.0, f32::max);
        let around = matches!(self.mat, Mat::Metal | Mat::Concrete | Mat::Brick) && wide > 1.4 && self.at.transform_vector3(axis).normalize_or_zero().y.abs() > 0.95;
        self.within(f, |k| {
            let mut along = 0.0;
            for q in shape.windows(2) {
                let (dr, dy) = (q[1].0 - q[0].0, q[1].1 - q[0].1);
                let slope = vec2(dy, -dr).normalize_or_zero();
                let first = k.v.len() as u32;
                for (r, y) in [q[0], q[1]] {
                    for i in 0..=n {
                        let (s, c) = (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
                        k.vert(v3(c * r, y, -s * r), v3(c * slope.x, slope.y, -s * slope.x));
                        if let Some(v) = k.v.last_mut().filter(|_| around) {
                            let far = if (r, y) == q[1] { dr.hypot(dy) } else { 0.0 };
                            v.uv = vec2(i as f32 / n as f32 * std::f32::consts::TAU * q[0].0.max(q[1].0), along + far);
                        }
                    }
                }
                along += dr.hypot(dy);
                let m = n as u32 + 1;
                for i in 0..n as u32 {
                    let q = first + i;
                    k.tri([q, q + 1, q + m + 1]);
                    k.tri([q, q + m + 1, q + m]);
                }
            }
        });
    }

    /// Pipe along corners with rounded joints.
    pub fn pipe(&mut self, line: &[Vec3], r: f32, n: usize) {
        for w in line.windows(2) {
            self.tube(w[0], w[1], r, n);
        }
        let joints = if self.pass == 2 { &[] } else { &line[1..line.len() - 1] };
        for p in joints {
            self.lathe(*p - Vec3::Y * r * 1.15, Vec3::Y, &[(0.0, 0.0), (r * 0.85, r * 0.3), (r * 1.18, r * 1.15), (r * 0.85, r * 2.0), (0.0, r * 2.3)], n);
        }
    }

    /// Flat shape in x and y (anticlockwise), as thick as from z0 to z1.
    pub fn slab(&mut self, shape: &[(f32, f32)], z0: f32, z1: f32) {
        let area: f32 = (0..shape.len()).map(|i| { let (a, b) = (shape[i], shape[(i + 1) % shape.len()]); a.0 * b.1 - b.0 * a.1 }).sum();
        let mut s = shape.to_vec();
        if area < 0.0 {
            s.reverse();
        }
        for i in 0..s.len() {
            let (a, b) = (s[i], s[(i + 1) % s.len()]);
            self.quad([v3(a.0, a.1, z1), v3(a.0, a.1, z0), v3(b.0, b.1, z0), v3(b.0, b.1, z1)]);
        }
        // ears off, one by one
        let mut left: Vec<usize> = (0..s.len()).collect();
        let cross = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
        while left.len() > 2 {
            let n = left.len();
            let ear = (0..n).find(|&i| {
                let (a, b, c) = (s[left[(i + n - 1) % n]], s[left[i]], s[left[(i + 1) % n]]);
                cross(a, b, c) > 1e-7 && left.iter().all(|&k| { let p = s[k]; p == a || p == b || p == c || cross(a, b, p) < 0.0 || cross(b, c, p) < 0.0 || cross(c, a, p) < 0.0 })
            });
            let i = ear.unwrap_or(0);
            let t = [left[(i + n - 1) % n], left[i], left[(i + 1) % n]].map(|k| s[k]);
            if ear.is_some() {
                let f = t.map(|p| self.vert(v3(p.0, p.1, z1), Vec3::Z));
                self.tri(f);
                let b = t.map(|p| self.vert(v3(p.0, p.1, z0), -Vec3::Z));
                self.tri([b[0], b[2], b[1]]);
            }
            left.remove(i);
        }
    }

    /// Wall in the present frame: it starts at the origin, runs along x and
    /// looks to z; its inner side is `thick` behind. `top` gives its height.
    pub fn wall(&mut self, len: f32, top: impl Fn(f32) -> f32, thick: f32, holes: &[Hole], inner: Option<(Mat, [f32; 3])>) {
        let outer = (self.mat, self.col);
        let mut xs = vec![0.0, len];
        let mut ys = vec![0.0];
        for h in holes {
            xs.extend([h.x0, h.x1]);
            ys.extend([h.y0, h.y1]);
        }
        let sort = |v: &mut Vec<f32>| {
            v.sort_by(f32::total_cmp);
            v.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        };
        sort(&mut xs);
        sort(&mut ys);
        for (side, z) in [(0, 0.0), (1, -thick)] {
            if side == 1 {
                let Some(m) = inner else { continue };
                (self.mat, self.col) = m;
            }
            for x in xs.windows(2) {
                for (j, y0) in ys.iter().enumerate() {
                    let (cx, cy) = ((x[0] + x[1]) * 0.5, y0 + 0.01);
                    if holes.iter().any(|h| cx > h.x0 && cx < h.x1 && cy > h.y0 && cy < h.y1) {
                        continue;
                    }
                    let y1 = |x: f32| ys.get(j + 1).copied().unwrap_or(f32::MAX).min(top(x));
                    if side == 0 {
                        self.quad([v3(x[0], *y0, z), v3(x[1], *y0, z), v3(x[1], y1(x[1]), z), v3(x[0], y1(x[0]), z)]);
                    } else {
                        self.quad([v3(x[1], *y0, z), v3(x[0], *y0, z), v3(x[0], y1(x[0]), z), v3(x[1], y1(x[1]), z)]);
                    }
                }
            }
        }
        (self.mat, self.col) = outer;
        for h in holes {
            // the sides of the hole, trimmed with a folded edge
            let (a, b, c, d) = (h.x0, h.x1, h.y0, h.y1);
            self.paint(Mat::Metal, [0.52, 0.53, 0.52]);
            self.wear = 0.35;
            let floor = c > 0.05;
            let e = 0.07;
            for (lo, hi) in [(v3(a - e, c, -thick), v3(a + 0.02, d + e, 0.03)), (v3(b - 0.02, c, -thick), v3(b + e, d + e, 0.03)), (v3(a + 0.02, d - 0.02, -thick), v3(b - 0.02, d + e, 0.03))] {
                self.block(lo + Vec3::Z * 0.004, hi, 0.012);
            }
            if floor {
                // a sill that throws the rain off
                self.block(v3(a - 0.1, c - 0.05, -thick + 0.004), v3(b + 0.1, c + 0.02, 0.09), 0.012);
            }
            match h.fill {
                Fill::Open => {}
                Fill::Window(nx, ny) => {
                    let z = -thick * 0.6;
                    self.paint(Mat::Glass, [0.5 + 0.2 * (a * 3.7).sin(), 0.5, if (a * 7.3 + c * 3.1).sin() > 0.5 { 0.9 } else { 0.2 }]);
                    self.quad([v3(a, c, z), v3(b, c, z), v3(b, d, z), v3(a, d, z)]);
                    self.paint(Mat::Metal, [0.30, 0.33, 0.33]);
                    self.wear = 0.45;
                    let lod = self.lod;
                    self.lod = 1;
                    for i in 0..=nx {
                        let x = a + 0.045 + (b - a - 0.09) * i as f32 / nx as f32;
                        self.block(v3(x - 0.025, c + 0.02, z + 0.004), v3(x + 0.025, d - 0.02, z + 0.05), 0.006);
                    }
                    for i in 0..=ny {
                        let y = c + 0.045 + (d - c - 0.09) * i as f32 / ny as f32;
                        self.block(v3(a + 0.02, y - 0.025, z + 0.006), v3(b - 0.02, y + 0.025, z + 0.044), 0.006);
                    }
                    self.lod = lod;
                }
                Fill::Door => {
                    let z = -thick * 0.7;
                    self.paint(Mat::Metal, [0.33, 0.40, 0.42]);
                    self.wear = 0.42;
                    self.block(v3(a + 0.02, c + 0.015, z - 0.05), v3(b - 0.02, d - 0.02, z), 0.008);
                    self.fine(2, |k| {
                        for (y0, y1) in [(c + 0.2, c + 0.95), (c + 1.1, d - 0.2)] {
                            k.block(v3(a + 0.16, y0, z + 0.001), v3(b - 0.16, y1, z + 0.02), 0.01);
                        }
                        k.paint(Mat::Metal, [0.6; 3]);
                        k.tube(v3(b - 0.1, c + 1.02, z), v3(b - 0.1, c + 1.02, z + 0.07), 0.012, 6);
                        k.block(v3(b - 0.23, c + 1.005, z + 0.06), v3(b - 0.085, c + 1.035, z + 0.085), 0.008);
                    });
                }
                Fill::Shutter(k) => {
                    let (z, y) = (-thick * 0.7, d - 0.02 - (d - c - 0.05) * k);
                    self.paint(Mat::Sheet, [0.50, 0.53, 0.54]);
                    self.quad([v3(a, y, z), v3(b, y, z), v3(b, d, z), v3(a, d, z)]);
                    self.quad([v3(b, y, z - 0.03), v3(a, y, z - 0.03), v3(a, d, z - 0.03), v3(b, d, z - 0.03)]);
                    self.paint(Mat::Metal, [0.72, 0.60, 0.18]);
                    self.wear = 0.5;
                    self.block(v3(a + 0.02, y - 0.09, z - 0.045), v3(b - 0.02, y, z + 0.015), 0.01);
                }
            }
        }
        (self.mat, self.col) = outer;
        self.wear = 0.3;
    }

    /// Handrail along a line: posts, two rails and a toe board.
    pub fn rail(&mut self, line: &[Vec3]) {
        self.paint(Mat::Metal, [0.74, 0.62, 0.20]);
        self.wear = 0.40;
        self.fine(1, |k| {
            for (s, w) in line.windows(2).enumerate() {
                let l = (w[1] - w[0]).length();
                let n = (l / 1.6).ceil().max(1.0) as usize;
                for i in (s > 0) as usize..=n {
                    let p = w[0].lerp(w[1], i as f32 / n as f32);
                    k.cone(p, p + Vec3::Y * 1.05, 0.021, 0.021, 6, false);
                }
                for y in [0.55, 1.05] {
                    k.cone(w[0] + Vec3::Y * y, w[1] + Vec3::Y * y, 0.021, 0.021, 6, false);
                }
                k.bar(w[0] + Vec3::Y * 0.07, w[1] + Vec3::Y * 0.07, 0.01, 0.12);
            }
        });
    }

    /// Upright ladder with a cage; it stands off to z.
    pub fn ladder(&mut self, foot: Vec3, h: f32) {
        self.paint(Mat::Metal, [0.56, 0.57, 0.56]);
        self.wear = 0.42;
        self.within(Affine3A::from_translation(foot), |k| k.fine(1, |k| {
            for x in [-0.22, 0.22] {
                k.bar(v3(x, 0.0, 0.0), v3(x, h + 1.0, 0.0), 0.02, 0.06);
            }
            for i in 0..(h / 0.3) as usize {
                let y = 0.3 + i as f32 * 0.3;
                k.cone(v3(-0.22, y, 0.0), v3(0.22, y, 0.0), 0.012, 0.012, 5, false);
            }
            let hoop: Vec<Vec3> = (0..=6).map(|i| { let (s, c) = (std::f32::consts::PI * i as f32 / 6.0).sin_cos(); v3(-c * 0.35, 0.0, s * 0.68) }).collect();
            for i in 0..((h - 1.4).max(0.0) / 1.2) as usize {
                let y = Vec3::Y * (2.3 + i as f32 * 1.2);
                for w in hoop.windows(2) {
                    k.bar(w[0] + y, w[1] + y, 0.008, 0.05);
                }
            }
            if h > 3.5 {
                for p in [1usize, 3, 5] {
                    k.bar(hoop[p] + Vec3::Y * 2.3, hoop[p] + Vec3::Y * (h + 1.0), 0.04, 0.008);
                }
            }
        }));
    }

    /// Steps from a up to b, `w` wide, with rails.
    pub fn stairs(&mut self, a: Vec3, b: Vec3, w: f32) {
        let n = ((b.y - a.y) / 0.19).round().max(1.0) as usize;
        let flat = v3(b.x - a.x, 0.0, b.z - a.z);
        let side = flat.normalize().cross(Vec3::Y) * (w * 0.5);
        self.paint(Mat::Metal, [0.42, 0.44, 0.44]);
        self.wear = 0.45;
        for s in [side, -side] {
            self.bar(a + s, b + s, 0.05, 0.24);
        }
        for i in 1..=n {
            let p = a.lerp(b, (i as f32 - 0.5) / n as f32);
            self.bar(p - side * 0.97, p + side * 0.97, 0.25, 0.035);
        }
        for s in [side, -side] {
            self.rail(&[a + s, b + s]);
        }
    }

    /// Floor of steel grating between two corners, on a frame.
    pub fn deck(&mut self, lo: Vec3, hi: Vec3) {
        self.paint(Mat::Metal, [0.40, 0.42, 0.42]);
        self.wear = 0.48;
        self.block(v3(lo.x, lo.y - 0.05, lo.z), v3(hi.x, lo.y, hi.z), 0.01);
        for (a, b) in [(v3(lo.x, 0.0, lo.z), v3(hi.x, 0.0, lo.z)), (v3(lo.x, 0.0, hi.z), v3(hi.x, 0.0, hi.z)), (v3(lo.x, 0.0, lo.z), v3(lo.x, 0.0, hi.z)), (v3(hi.x, 0.0, lo.z), v3(hi.x, 0.0, hi.z))] {
            let y = Vec3::Y * (lo.y - 0.16);
            self.bar(a + y, b + y, 0.07, 0.2);
        }
    }
}
