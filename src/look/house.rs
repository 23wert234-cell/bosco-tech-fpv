//! What masons and carpenters build: walls of any outline with openings and
//! arches, whole or broken down, round towers, roofs, windows, log houses,
//! fences, boats. Each in the present frame of the `Kit`.
use super::kit::*;
use super::parts::dice;
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// An opening: left, right, bottom, where its arch begins and how high that is.
#[derive(Clone, Copy)]
pub struct Gap {
    pub x0: f32,
    pub x1: f32,
    pub y0: f32,
    pub y1: f32,
    pub arch: f32,
}

pub fn gap(mid: f32, w: f32, y0: f32, h: f32, arch: f32) -> Gap {
    Gap { x0: mid - w * 0.5, x1: mid + w * 0.5, y0, y1: y0 + h - arch, arch }
}

impl Gap {
    pub fn top(&self, x: f32) -> f32 {
        let u = (x - (self.x0 + self.x1) * 0.5) / ((self.x1 - self.x0) * 0.5);
        self.y1 + self.arch * (1.0 - u * u).max(0.0).sqrt()
    }
}

/// How a wall is built.
#[derive(Clone, Copy)]
pub struct Wall<'a> {
    pub len: f32,
    pub thick: f32,
    pub gaps: &'a [Gap],
    /// stones come loose: its top goes in steps of this width
    pub broken: f32,
    /// outer radius of a round tower, 0 for a straight wall
    pub round: f32,
}

/// A face with its own place on the material.
fn face(k: &mut Kit, p: [Vec3; 4], n: [Vec3; 4], uv: [Vec2; 4]) {
    let rows = if k.lod == 0 { ((p[3] - p[0]).length().max((p[2] - p[1]).length()) / 2.6).ceil().max(1.0) as u32 } else { 1 };
    let first = k.v.len() as u32;
    for j in 0..=rows {
        let t = j as f32 / rows as f32;
        for (a, b) in [(0, 3), (1, 2)] {
            k.vert(p[a].lerp(p[b], t), n[a].lerp(n[b], t));
            k.v.last_mut().unwrap().uv = uv[a].lerp(uv[b], t);
        }
    }
    for j in 0..rows {
        let q = first + j * 2;
        if (p[1] - p[0]).length_squared() > 1e-8 || (p[2] - p[3]).length_squared() > 1e-8 {
            k.tri([q, q + 1, q + 3]);
            k.tri([q, q + 3, q + 2]);
        }
    }
}

/// A wall that starts at the origin, runs along x and looks to z, from `low`
/// up to `top`; a round one goes around the origin and starts at z.
pub fn wall(k: &mut Kit, w: Wall, low: &dyn Fn(f32) -> f32, top: &dyn Fn(f32) -> f32) {
    let r = w.round;
    let at = |x: f32, y: f32, z: f32| if r > 0.0 { let (s, c) = (x / r).sin_cos(); v3(s * (r + z), y, c * (r + z)) } else { v3(x, y, z) };
    let out = |x: f32| if r > 0.0 { let (s, c) = (x / r).sin_cos(); v3(s, 0.0, c) } else { Vec3::Z };
    let step = if w.broken > 0.0 { w.broken } else if r > 0.0 { r * 0.3 } else { 2.6 };
    let n = (w.len / step).ceil().max(1.0) as usize;
    let step = if w.broken > 0.0 { w.len / n as f32 } else { step };
    let high = |x: f32| (top(x.clamp(0.0, w.len)) / 0.11).round() * 0.11;
    let mut xs: Vec<f32> = if w.broken > 0.0 { (0..=2 * n).map(|i| w.len * i as f32 / (2 * n) as f32).collect() } else { (0..=n).map(|i| w.len * i as f32 / n as f32).collect() };
    if w.broken > 0.0 {
        // stones of all lengths: some of these corners go, the others move
        let q = (w.len * 31.0) as i32;
        let half = step * 0.5;
        let mut kept = vec![0.0];
        for i in 1..xs.len() - 1 {
            let x = xs[i];
            let flat = (high(x - half * 0.5) - high(x + half * 0.5)).abs() < 0.4;
            if dice(i as i32, q) > if flat { 0.55 } else { 0.36 } {
                kept.push(x + (dice(i as i32, q + 1) - 0.5) * half * 0.7);
            }
        }
        kept.push(w.len);
        xs = kept;
    }
    let edges = xs.clone();
    if w.broken == 0.0 {
        xs.push(w.len * 0.5);
    }
    for g in w.gaps {
        let m = if g.arch > 0.0 { 10 } else { 1 };
        // (closer together where the arch is steep)
        xs.extend((0..=m).map(|i| (g.x0 + g.x1) * 0.5 - (i as f32 / m as f32 * PI).cos() * (g.x1 - g.x0) * 0.5));
    }
    xs.sort_by(f32::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 0.02);
    let last = xs.len() - 1;
    (xs[0], xs[last]) = (0.0, w.len);
    // from and to, at both ends of each column
    type Span = ([f32; 2], [f32; 2]);
    let cols: Vec<Vec<Span>> = xs.windows(2).map(|x| {
        let m = (x[0] + x[1]) * 0.5;
        let hi = if w.broken > 0.0 {
            // (the same height across one stone)
            let e = edges.partition_point(|x| *x <= m).clamp(1, edges.len() - 1);
            let (a, b) = (high(edges[e - 1]), high(edges[e]));
            let h = high((edges[e - 1] + edges[e]) * 0.5) + (dice(e as i32, (w.len * 17.0) as i32) - 0.5) * (0.22 + 0.7 * (a - b).abs().min(0.9));
            [h; 2]
        } else {
            [top(x[0]), top(x[1])]
        };
        let mut s: Vec<Span> = vec![([low(x[0]), low(x[1])], hi)];
        for g in w.gaps.iter().filter(|g| m > g.x0 && m < g.x1) {
            let t = [g.top(x[0]), g.top(x[1])];
            s = s.into_iter().flat_map(|(a, b)| {
                let mut o = Vec::new();
                if g.y0 > a[0].max(a[1]) + 0.02 {
                    o.push((a, [b[0].min(g.y0), b[1].min(g.y0)]));
                }
                if (b[0] + b[1]) * 0.5 > (t[0] + t[1]) * 0.5 + 0.03 && b[0].min(b[1]) > t[0].min(t[1]) {
                    o.push(([a[0].max(t[0]), a[1].max(t[1])], [b[0].max(t[0]), b[1].max(t[1])]));
                }
                o
            }).collect();
        }
        s
    }).collect();
    let t = w.thick;
    for (c, x) in cols.iter().zip(xs.windows(2)) {
        let (a, b) = (x[0], x[1]);
        let (na, nb) = (out(a), out(b));
        let base = low(a);
        for (lo, hi) in c {
            let uv = [vec2(a, -lo[0]), vec2(b, -lo[1]), vec2(b, -hi[1]), vec2(a, -hi[0])];
            face(k, [at(a, lo[0], 0.0), at(b, lo[1], 0.0), at(b, hi[1], 0.0), at(a, hi[0], 0.0)], [na, nb, nb, na], uv);
            let i = |v: Vec2| vec2(9.3 - v.x, v.y);
            face(k, [at(b, lo[1], -t), at(a, lo[0], -t), at(a, hi[0], -t), at(b, hi[1], -t)], [-nb, -na, -na, -nb], [i(uv[1]), i(uv[0]), i(uv[3]), i(uv[2])]);
            face(k, [at(a, hi[0], 0.0), at(b, hi[1], 0.0), at(b, hi[1], -t), at(a, hi[0], -t)], [Vec3::Y; 4], [vec2(a, 0.0), vec2(b, 0.0), vec2(b, t), vec2(a, t)]);
            if lo[0] > base + 0.02 {
                let n = -Vec3::Y;
                face(k, [at(a, lo[0], -t), at(b, lo[1], -t), at(b, lo[1], 0.0), at(a, lo[0], 0.0)], [n; 4], [vec2(a, t), vec2(b, t), vec2(b, 0.0), vec2(a, 0.0)]);
            }
        }
    }
    // where a column ends higher or lower than the next one
    let closed = r > 0.0 && w.len > TAU * r - 0.05;
    for i in 0..=last {
        let l = if i > 0 { &cols[i - 1][..] } else if closed { &cols[last - 1][..] } else { &[] };
        let q = if i < last { &cols[i][..] } else if closed { continue } else { &[] };
        let x = xs[i];
        let ends = |c: &[Span], e: usize| c.iter().map(|s| (s.0[e], s.1[e])).collect::<Vec<_>>();
        let (l, q) = (ends(l, 1), ends(q, 0));
        let d = if r > 0.0 { let (s, c) = (x / r).sin_cos(); v3(c, 0.0, -s) } else { Vec3::X };
        for (own, other, right) in [(&l, &q, true), (&q, &l, false)] {
            for s in own {
                let mut left = vec![*s];
                for o in other {
                    left = left.into_iter().flat_map(|(a, b)| [(a, b.min(o.0)), (a.max(o.1), b)]).filter(|s| s.1 > s.0 + 0.004).collect();
                }
                for (a, b) in left {
                    let p = [at(x, a, 0.0), at(x, a, -t), at(x, b, -t), at(x, b, 0.0)];
                    let uv = [vec2(x, -a), vec2(x + t, -a), vec2(x + t, -b), vec2(x, -b)];
                    if right {
                        face(k, p, [d; 4], uv);
                    } else {
                        face(k, [p[1], p[0], p[3], p[2]], [-d; 4], [uv[1], uv[0], uv[3], uv[2]]);
                    }
                }
            }
        }
    }
}

/// Cut stones around the openings of a wall.
pub fn dress(k: &mut Kit, w: Wall, col: [f32; 3]) {
    let was = (k.mat, k.col);
    k.paint(if was.0 == Mat::Stone { Mat::Concrete } else { was.0 }, col);
    for (n, g) in w.gaps.iter().enumerate() {
        let mid = (g.x0 + g.x1) * 0.5;
        let f = if w.round > 0.0 {
            let a = mid / w.round;
            Affine3A::from_rotation_y(a) * Affine3A::from_translation(v3(0.0, 0.0, w.round - (g.x1 - g.x0).powi(2) / (8.0 * w.round)))
        } else {
            Affine3A::from_translation(v3(mid, 0.0, 0.0))
        };
        let (h, z0, z1) = ((g.x1 - g.x0) * 0.5, -w.thick - 0.025, 0.035);
        k.within(f, |k| k.fine(1, |k| {
            let rows = ((g.y1 - g.y0) / 0.34).round().max(1.0) as usize;
            let y = |i: usize| g.y0 + (g.y1 - g.y0) * i as f32 / rows as f32;
            for i in 0..rows {
                for s in [-1.0f32, 1.0] {
                    let q = i as i32 * 2 + s as i32 + n as i32 * 57;
                    let l = if (i % 2 == 0) == (s > 0.0) { 0.52 } else { 0.30 } + 0.08 * dice(q, 71);
                    let (a, b) = (s * (h - 0.022), s * (h + l));
                    k.block(v3(a.min(b), y(i) + 0.008, z0), v3(a.max(b), y(i + 1) - 0.008, z1 + 0.012 * dice(q, 72)), 0.018);
                }
            }
            if g.arch > 0.05 {
                let m = ((h * PI + g.arch) / 0.42).round().max(5.0) as usize | 1;
                // (it stands out over the wall, which has fewer corners)
                let r = 0.022f32.max(h * 0.020);
                let on = |t: f32, o: f32| { let a = PI * (1.0 - t); (a.cos() * (h - r + o), g.y1 + a.sin() * (g.arch - r + o)) };
                for i in 0..m {
                    let (a, b) = ((i as f32 + 0.02) / m as f32, (i as f32 + 0.98) / m as f32);
                    let o = if i == m / 2 { 0.52 } else { 0.40 };
                    k.slab(&[on(a, 0.0), on(a, o), on(b, o), on(b, 0.0)], z0, z1 + 0.012 * dice(i as i32, 73 + n as i32));
                }
            } else {
                k.block(v3(-h - 0.28, g.y1 - 0.022, z0), v3(h + 0.28, g.y1 + 0.30, z1 + 0.01), 0.02);
            }
            if g.y0 > 0.3 {
                k.block(v3(-h - 0.16, g.y0 - 0.16, z0 - 0.02), v3(h + 0.16, g.y0 + 0.022, z1 + 0.05), 0.02);
            }
        }));
    }
    (k.mat, k.col) = was;
}

/// How whole a ruin still is along its wall: 0..1 in steps and dents.
pub fn decay(x: f32, seed: f32) -> f32 {
    let n = |s: f32, k: f32| places::noise2(x / s, k * 3.7, seed + k) * 0.5 + 0.5;
    (n(7.0, 1.0) * 0.62 + n(2.3, 2.0) * 0.26 + n(0.8, 3.0) * 0.12).clamp(0.0, 1.0)
}

/// Four walls around the present frame: half sizes, thickness; the openings
/// are given for the sides to z, x, -z, -x, each from its left corner.
pub fn walls(k: &mut Kit, a: f32, b: f32, thick: f32, gaps: [&[Gap]; 4], broken: f32, low: f32, top: &dyn Fn(usize, f32) -> f32, cut: Option<[f32; 3]>) {
    for (i, g) in gaps.into_iter().enumerate() {
        let (len, off) = if i % 2 == 0 { (2.0 * a, b) } else { (2.0 * b, a) };
        // (two of them stop at the others)
        let short = if i % 2 == 1 { thick } else { 0.0 };
        let f = Affine3A::from_rotation_y(FRAC_PI_2 * i as f32) * Affine3A::from_translation(v3(-len * 0.5 + short, 0.0, off));
        let shifted: Vec<Gap> = g.iter().map(|g| Gap { x0: g.x0 - short, x1: g.x1 - short, ..*g }).collect();
        k.within(f, |k| {
            let w = Wall { len: len - 2.0 * short, thick, gaps: &shifted, broken, round: 0.0 };
            wall(k, w, &|_| low, &|x| top(i, x + short));
            if let Some(c) = cut {
                dress(k, w, c);
            }
        });
    }
}

/// A flat piece between four corners (anticlockwise from above), `t` thick below.
pub fn plate(k: &mut Kit, p: [Vec3; 4], t: f32, under: (Mat, [f32; 3])) {
    let n = (p[2] - p[0]).cross(p[3] - p[1]).normalize();
    let q = p.map(|p| p - n * t);
    k.quad(p);
    let was = (k.mat, k.col);
    k.paint(under.0, under.1);
    k.quad([q[3], q[2], q[1], q[0]]);
    for i in 0..4 {
        let j = (i + 1) % 4;
        k.quad([q[i], q[j], p[j], p[i]]);
    }
    (k.mat, k.col) = was;
}

/// How a house looks. Its ridge runs along z, a gable looks to z.
#[derive(Clone, Copy)]
pub struct House<'a> {
    /// half its width and depth
    pub a: f32,
    pub b: f32,
    /// height of the stone below, of the eaves and of the ridge
    pub base: f32,
    pub eaves: f32,
    pub ridge: f32,
    /// how far the roof stands out at the eaves and at the gables
    pub over: (f32, f32),
    pub wall: (Mat, [f32; 3]),
    pub stone: (Mat, [f32; 3]),
    pub roof: (Mat, [f32; 3]),
    pub wood: [f32; 3],
    pub shutter: Option<[f32; 3]>,
    /// logs that cross at the corners
    pub logs: bool,
    /// one can look through its openings and fly in
    pub open: bool,
    /// for the sides to z, x, -z, -x, from the left corner; doors begin at the ground
    pub gaps: [&'a [Gap]; 4],
    pub seed: i32,
}

/// Frame, bars and pane of a window in a wall that looks to z, or a door.
pub fn window(k: &mut Kit, g: &Gap, frame: [f32; 3], shutter: Option<[f32; 3]>, door: bool, seed: i32) {
    let z = -0.13;
    let (a, b, c, d) = (g.x0, g.x1, g.y0, g.y1 + g.arch);
    let was = (k.mat, k.col);
    if door {
        k.paint(Mat::Wood, frame.map(|c| c * 0.82));
        k.block(v3(a + 0.05, c, z - 0.06), v3(b - 0.05, d - 0.05, z), 0.006);
        k.fine(2, |k| {
            for y in [c + 0.35, d - 0.45] {
                k.block(v3(a + 0.1, y, z + 0.001), v3(b - 0.1, y + 0.13, z + 0.035), 0.008);
            }
            k.paint(Mat::Metal, [0.2, 0.2, 0.2]);
            k.tube(v3(b - 0.17, c + 1.0, z), v3(b - 0.17, c + 1.0, z + 0.06), 0.012, 6);
            k.block(v3(b - 0.3, c + 0.985, z + 0.05), v3(b - 0.155, c + 1.015, z + 0.075), 0.006);
        });
    } else {
        k.paint(Mat::Glass, [0.5, 0.5, if dice(seed, 5) > 0.55 { 0.9 } else { 0.2 }]);
        k.quad([v3(a, c, z), v3(b, c, z), v3(b, d, z), v3(a, d, z)]);
    }
    k.paint(Mat::Wood, frame);
    k.fine(1, |k| {
        for (lo, hi) in [((a, c), (a + 0.07, d)), ((b - 0.07, c), (b, d)), ((a + 0.07, d - 0.07), (b - 0.07, d))] {
            k.block(v3(lo.0, lo.1, z - 0.04), v3(hi.0, hi.1, z + 0.05), 0.008);
        }
        if !door {
            k.block(v3(a + 0.07, c, z + 0.002), v3(b - 0.07, c + 0.07, z + 0.05), 0.008);
            let n = ((b - a) / 0.62).round().max(1.0) as usize;
            for i in 1..n.max(2) {
                let x = a + (b - a) * i as f32 / n.max(2) as f32;
                k.block(v3(x - 0.03, c + 0.07, z + 0.002), v3(x + 0.03, d - 0.07, z + 0.045), 0.006);
            }
            let y = c + (d - c) * 0.62;
            k.block(v3(a + 0.07, y - 0.015, z + 0.003), v3(b - 0.07, y + 0.015, z + 0.035), 0.004);
        }
    });
    if !door {
        k.block(v3(a - 0.09, c - 0.06, z), v3(b + 0.09, c + 0.006, 0.07), 0.01);
        if let Some(col) = shutter {
            let w = (b - a) * 0.5;
            for (x0, x1) in [(a - w - 0.03, a - 0.03), (b + 0.03, b + w + 0.03)] {
                k.paint(Mat::Wood, col);
                k.block(v3(x0, c, 0.012), v3(x1, d, 0.05), 0.006);
                k.fine(2, |k| for y in [c + 0.15, d - 0.25] {
                    k.block(v3(x0 + 0.03, y, 0.051), v3(x1 - 0.03, y + 0.09, 0.075), 0.006);
                });
            }
        }
    }
    (k.mat, k.col) = was;
}

/// A house in the present frame, its floor at 0; below it stone down to `low`.
pub fn house(k: &mut Kit, h: &House, low: f32) {
    let slope = (h.ridge - h.eaves) / h.a;
    let t = if h.logs { 0.18 } else { 0.4 };
    // the stone it stands on, a little out
    k.paint(h.stone.0, h.stone.1);
    let e = if h.logs { 0.10 } else { 0.05 };
    let low_gaps: Vec<Vec<Gap>> = h.gaps.iter().enumerate().map(|(i, g)| g.iter().filter(|g| g.y0 < h.base).map(|g| Gap { x0: g.x0 + e, x1: g.x1 + e, ..*g }).filter(|_| i < 4).collect()).collect();
    walls(k, h.a + e, h.b + e, t + 0.24, [&low_gaps[0], &low_gaps[1], &low_gaps[2], &low_gaps[3]], 0.0, low, &|_, _| h.base, None);
    k.paint(h.wall.0, h.wall.1);
    for (i, gaps) in h.gaps.into_iter().enumerate() {
        let gable = i % 2 == 0;
        let (len, off) = if gable { (2.0 * h.a, h.b) } else { (2.0 * h.b, h.a) };
        let short = if gable { 0.0 } else { t };
        let f = Affine3A::from_rotation_y(FRAC_PI_2 * i as f32) * Affine3A::from_translation(v3(-len * 0.5 + short, 0.0, off));
        let list: Vec<Gap> = gaps.iter().map(|g| Gap { x0: g.x0 - short, x1: g.x1 - short, ..*g }).collect();
        k.within(f, |k| {
            let top = |x: f32| if gable { h.eaves + slope * (h.a - (x - h.a).abs()) } else { h.eaves } - 0.05;
            wall(k, Wall { len: len - 2.0 * short, thick: t, gaps: &list, broken: 0.0, round: 0.0 }, &|_| h.base - 0.004, &top);
            for (n, g) in list.iter().enumerate() {
                if !h.open {
                    window(k, g, h.wood, h.shutter.filter(|_| g.y0 > h.base && g.x1 - g.x0 < 1.6), g.y0 < h.base, h.seed * 16 + (i * 4 + n) as i32);
                } else {
                    // a frame of beams
                    let was = (k.mat, k.col);
                    k.paint(Mat::Wood, h.wood);
                    for x in [g.x0 - 0.16, g.x1 - 0.02] {
                        k.block(v3(x, g.y0.max(h.base), -t - 0.03), v3(x + 0.18, g.y1 + 0.18, 0.04), 0.012);
                    }
                    k.paint(Mat::Plank, h.wood);
                    k.block(v3(g.x0 - 0.3, g.y1 - 0.02, -t - 0.035), v3(g.x1 + 0.3, g.y1 + 0.2, 0.045), 0.012);
                    (k.mat, k.col) = was;
                }
            }
        });
    }
    if h.logs {
        // ends of the logs, by turns
        k.fine(1, |k| {
            k.paint(Mat::Wood, h.wall.1.map(|c| c * 1.12));
            let n = ((h.eaves - h.base) / 0.21) as usize;
            for i in 0..n {
                let y = h.base + i as f32 * 0.21;
                for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let (lo, hi) = if i % 2 == 0 { (v3(h.a - 0.17, y, h.b - 0.02), v3(h.a - 0.01, y + 0.19, h.b + 0.2)) } else { (v3(h.a - 0.02, y, h.b - 0.17), v3(h.a + 0.2, y + 0.19, h.b - 0.01)) };
                    let (p, q) = (lo * v3(sx, 1.0, sz), hi * v3(sx, 1.0, sz));
                    k.block(p.min(q), p.max(q), 0.02);
                }
            }
        });
    }
    roof(k, h);
    // floor (and ceiling, or one sees the ground through the panes)
    k.paint(Mat::Plank, h.wood);
    if h.open {
        k.quad([v3(-h.a + t, 0.012, h.b - t), v3(h.a - t, 0.012, h.b - t), v3(h.a - t, 0.012, t - h.b), v3(t - h.a, 0.012, t - h.b)]);
    }
}

/// Two slopes with rafters, boards at the gables and a ridge.
pub fn roof(k: &mut Kit, h: &House) {
    let slope = (h.ridge - h.eaves) / h.a;
    let l = (1.0 + slope * slope).sqrt();
    let (ox, oz) = h.over;
    let t = 0.10;
    // top of the boards over the walls
    let y = |x: f32| h.ridge - slope * x.abs() + 0.12 * l;
    let e = h.a + ox;
    let z = h.b + oz;
    for s in [-1.0f32, 1.0] {
        k.paint(h.roof.0, h.roof.1);
        // (they cross under the ridge)
        let c = s * (z - 0.002 + 0.002 * s);
        let p = [v3(s * e, y(e), c), v3(s * e, y(e), -c), v3(0.0, y(0.0), -c), v3(0.0, y(0.0), c)];
        plate(k, p, t, (Mat::Wood, h.wood.map(|c| c * 0.9)));
        k.paint(Mat::Wood, h.wood);
        let n = ((2.0 * z - 0.3) / 0.85).round() as usize;
        let up = |x: f32| y(x) - t * l - 0.075 * l;
        for i in 0..=n {
            let c = -z + 0.15 + (2.0 * z - 0.3) * i as f32 / n as f32;
            // (inside one only sees them where it is open)
            let from = if h.open || c.abs() > h.b { 0.12 } else { h.a - 0.1 };
            k.fine(if h.open { 0 } else { 1 }, |k| k.bar(v3(s * (e - 0.06), up(e - 0.06), c), v3(s * from, up(from), c), 0.12, 0.15));
        }
        // boards before the rafters' ends
        for g in [-1.0f32, 1.0] {
            k.paint(Mat::Plank, h.wood.map(|c| c * 0.85));
            let q = v3(0.0, -0.05 * l, g * (z + 0.027 + 0.004 * s));
            k.bar(v3(s * (e + 0.02), y(e + 0.02), 0.0) + q, v3(s * 0.01, y(0.01), 0.0) + q, 0.04, 0.24);
        }
        k.bar(v3(s * (e + 0.024), y(e) - 0.12, 0.012 - z), v3(s * (e + 0.024), y(e) - 0.12, z - 0.012), 0.035, 0.16);
        // purlins stand out at the gables
        for x in [h.a - 0.115, h.a * 0.5] {
            let py = up(x) - 0.16 * l;
            for g in [-1.0f32, 1.0] {
                k.block(v3(s * x - 0.09, py - 0.1, (g * (h.b - 0.05)).min(g * (z - 0.05))), v3(s * x + 0.09, py + 0.09, (g * (h.b - 0.05)).max(g * (z - 0.05))), 0.015);
            }
        }
        // ridge
        k.paint(h.roof.0, h.roof.1.map(|c| c * 0.82));
        k.bar(v3(s * 0.123, y(0.11) + 0.03, -z - 0.064), v3(s * 0.123, y(0.11) + 0.03, z + 0.064), 0.24, 0.035);
    }
}

/// Chimney of stone with a slab on feet; its foot lies in the roof at `y`.
pub fn chimney(k: &mut Kit, x: f32, z: f32, y: f32, top: f32, stone: (Mat, [f32; 3])) {
    k.paint(stone.0, stone.1);
    k.block(v3(x - 0.34, y, z - 0.42), v3(x + 0.34, top, z + 0.42), 0.02);
    for (a, b) in [(-0.3, -0.38), (0.18, -0.38), (-0.3, 0.26), (0.18, 0.26)] {
        k.block(v3(x + a, top - 0.02, z + b), v3(x + a + 0.12, top + 0.2, z + b + 0.12), 0.01);
    }
    k.block(v3(x - 0.42, top + 0.19, z - 0.5), v3(x + 0.42, top + 0.27, z + 0.5), 0.015);
}

/// Balcony along a gable that looks to z: from x0 to x1 at height y, `d` deep.
pub fn balcony(k: &mut Kit, x0: f32, x1: f32, y: f32, z: f32, d: f32, wood: [f32; 3]) {
    k.paint(Mat::Plank, wood);
    k.block(v3(x0, y - 0.05, z + 0.02), v3(x1, y, z + d), 0.01);
    k.paint(Mat::Wood, wood);
    let n = ((x1 - x0) / 1.9).round().max(1.0) as usize;
    for i in 0..=n {
        let x = x0 + 0.08 + (x1 - x0 - 0.16) * i as f32 / n as f32;
        k.block(v3(x - 0.07, y - 0.21, z - 0.1), v3(x + 0.07, y - 0.052, z + d - 0.06), 0.012);
        k.block(v3(x - 0.05, y, z + d - 0.13), v3(x + 0.05, y + 1.0, z + d - 0.03), 0.01);
        k.fine(1, |k| k.bar(v3(x, y - 0.75, z + 0.02), v3(x, y - 0.15, z + d * 0.7), 0.09, 0.09));
    }
    k.paint(Mat::Plank, wood);
    k.block(v3(x0 - 0.04, y + 1.0, z + d - 0.17), v3(x1 + 0.04, y + 1.05, z + d + 0.01), 0.012);
    for (a, b) in [((x0 + 0.045, z + 0.02), (x0 + 0.09, z + d - 0.18)), ((x1 - 0.09, z + 0.02), (x1 - 0.045, z + d - 0.18))] {
        k.block(v3(a.0, y + 0.99, a.1), v3(b.0, y + 1.04, b.1), 0.01);
    }
    // sawn boards
    k.paint(Mat::Wood, wood.map(|c| c * 1.1));
    let m = ((x1 - x0) / 0.17) as usize;
    let (solid, lod) = (k.solid, k.lod);
    for i in 0..m {
        let x = x0 + 0.06 + (x1 - x0 - 0.12) * (i as f32 + 0.5) / m as f32;
        k.fine(1, |k| k.block(v3(x - 0.065, y + 0.08, z + d - 0.028), v3(x + 0.065, y + 0.99, z + d - 0.008), 0.004));
    }
    // (what one hits, and sees from afar)
    (k.lod, k.solid) = (0, true);
    k.block(v3(x0 + 0.05, y + 0.1, z + d - 0.055), v3(x1 - 0.05, y + 0.97, z + d - 0.037), 0.0);
    (k.lod, k.solid) = (lod, solid);
}

/// Posts with rails along a line on the ground.
pub fn fence(k: &mut Kit, line: &[Vec2], g: &dyn Fn(f32, f32) -> f32, seed: i32) {
    let mut last: Option<Vec3> = None;
    let mut n = 0;
    for (i, w) in line.windows(2).enumerate() {
        let m = (w[0].distance(w[1]) / 2.3).round().max(1.0) as usize;
        for j in (i > 0) as usize..=m {
            let q = w[0].lerp(w[1], j as f32 / m as f32);
            let p = v3(q.x, g(q.x, q.y), q.y);
            n += 1;
            let r = |c: i32| dice(seed * 1000 + n, c) - 0.5;
            k.foot = p.y;
            k.paint(Mat::Wood, [0.60, 0.56, 0.50]);
            let top = p + v3(r(1) * 0.12, 1.12 + 0.12 * r(2), r(3) * 0.12);
            k.cone(p - Vec3::Y * 0.4, top, 0.065, 0.055, 7, true);
            if let Some(a) = last {
                k.paint(Mat::Plank, [0.62, 0.58, 0.52]);
                for y in [0.42, 0.88] {
                    let o = (p - a).cross(Vec3::Y).normalize() * if n % 2 == 0 { 0.075 } else { 0.115 };
                    k.bar(a + Vec3::Y * (y + 0.06 * r(4)) + o - (p - a).normalize() * 0.12, p + Vec3::Y * (y + 0.06 * r(5)) + o + (p - a).normalize() * 0.12, 0.035, 0.11);
                }
            }
            last = Some(p);
        }
    }
}

/// Wall of loose stones along a line on the ground.
pub fn dry_wall(k: &mut Kit, line: &[Vec2], g: &dyn Fn(f32, f32) -> f32, h: f32, col: [f32; 3], seed: f32) {
    for (i, w) in line.windows(2).enumerate() {
        let d = w[1] - w[0];
        let yaw = (-d.y).atan2(d.x);
        k.paint(Mat::Stone, col);
        let l = d.length() + if i + 2 < line.len() { 0.25 } else { 0.0 };
        let dir = d.normalize();
        let at = |x: f32| { let q = w[0] + dir * x; g(q.x, q.y) };
        let o = v3(dir.y, 0.0, -dir.x) * -0.28;
        k.place(v3(w[0].x, 0.0, w[0].y) + o, yaw);
        k.foot = -999.0;
        wall(k, Wall { len: l, thick: 0.56, gaps: &[], broken: 0.7, round: 0.0 }, &|x| at(x) - 0.5, &|x| at(x) + h * (0.72 + 0.4 * decay(x, seed + i as f32)));
    }
    k.at = Affine3A::IDENTITY;
}

/// Rowing boat, 4.4 m along x, its keel at -0.2: it floats at 0.
pub fn boat(k: &mut Kit, col: [f32; 3]) {
    let l = 2.2f32;
    let ring = |x: f32, e: f32| {
        let t = x / l;
        // full behind, sharp before
        let w = (0.74 * (1.0 - (t.max(0.0)).powf(2.4)) * (1.0 - 0.35 * (-t).max(0.0).powi(2)) - e).max(0.015);
        let up = 0.44 + 0.22 * t.max(0.0).powi(2) + 0.06 * t.min(0.0).powi(2);
        let keel = -0.2 + 0.34 * t.max(0.0).powf(3.0) + 0.1 * t.min(0.0).powi(2) + e;
        let m = keel + (up - keel) * 0.42;
        vec![v3(x, up, -w), v3(x, m, -w * 0.86), v3(x, keel + 0.02, -w * 0.4), v3(x, keel, 0.0), v3(x, keel + 0.02, w * 0.4), v3(x, m, w * 0.86), v3(x, up, w)]
    };
    let xs: Vec<f32> = (0..=12).map(|i| -l + 2.0 * l * i as f32 / 12.0).collect();
    let out: Vec<Vec<Vec3>> = xs.iter().map(|x| ring(*x, 0.0)).collect();
    let inn: Vec<Vec<Vec3>> = xs.iter().map(|x| { let mut r = ring(*x, 0.035); r.reverse(); r }).collect();
    parts::hull(k, &out, false, |_, j| Some((Mat::Plank, if j == 0 || j == 5 { col } else { [0.42, 0.33, 0.24] })));
    parts::hull(k, &inn, false, |_, _| Some((Mat::Plank, [0.52, 0.42, 0.30])));
    k.paint(Mat::Plank, [0.46, 0.36, 0.26]);
    for w in out.windows(2) {
        for j in [0, 6] {
            k.bar(w[0][j] + Vec3::Y * 0.012, w[1][j] + Vec3::Y * 0.012, 0.055, 0.045);
        }
    }
    let (s, i): (Vec<Vec3>, Vec<Vec3>) = (out[0].clone(), inn[0].clone());
    k.paint(Mat::Plank, col);
    for (r, n) in [(&s, -Vec3::X), (&i, Vec3::X)] {
        let v: Vec<u32> = r.iter().map(|p| k.vert(*p, n)).collect();
        for j in 1..v.len() - 1 {
            k.tri([v[0], v[j], v[j + 1]]);
        }
    }
    // floor boards
    k.paint(Mat::Plank, [0.50, 0.41, 0.30]);
    for i in 1..11 {
        let (p, q) = (&out[i], &out[i + 1]);
        let y = |r: &Vec<Vec3>| r[5].z.abs() * 0.95;
        let (a, b) = (y(p), y(q));
        k.quad([v3(p[0].x, 0.17, a), v3(q[0].x, 0.17, b), v3(q[0].x, 0.17, -b), v3(p[0].x, 0.17, -a)]);
    }
    k.paint(Mat::Plank, [0.55, 0.45, 0.33]);
    for (x, w) in [(-1.75, 0.55), (-0.45, 0.69), (0.75, 0.66)] {
        k.block(v3(x - 0.13, 0.22, -w), v3(x + 0.13, 0.255, w), 0.008);
    }
    k.fine(1, |k| for s in [-1.0f32, 1.0] {
        // oars laid in
        k.paint(Mat::Plank, [0.62, 0.52, 0.38]);
        k.cone(v3(-1.5, 0.29, s * 0.2), v3(0.9, 0.32, s * 0.36), 0.022, 0.022, 6, true);
        k.block(v3(0.9, 0.30, s * 0.36 - 0.07), v3(1.4, 0.325, s * 0.36 + 0.07), 0.005);
    });
}

/// A foot of stone and timber landing out to `len` along x, its deck at `y`.
pub fn jetty(k: &mut Kit, len: f32, w: f32, y: f32, bed: &dyn Fn(f32) -> f32) {
    k.foot = -999.0;
    let n = (len / 2.6).round() as usize;
    for i in 0..=n {
        let x = 0.2 + (len - 0.4) * i as f32 / n as f32;
        k.paint(Mat::Wood, [0.42, 0.37, 0.31]);
        for s in [-1.0f32, 1.0] {
            k.cone(v3(x, bed(x) - 0.5, s * (w * 0.5 - 0.02)), v3(x, y + if i % 2 == 0 { 0.75 } else { -0.06 }, s * (w * 0.5 - 0.02)), 0.09, 0.085, 8, true);
        }
        k.paint(Mat::Plank, [0.42, 0.37, 0.31]);
        k.block(v3(x - 0.06, y - 0.26, -w * 0.5 - 0.12), v3(x + 0.06, y - 0.1, w * 0.5 + 0.12), 0.01);
    }
    for s in [-0.38f32, 0.38] {
        k.block(v3(0.0, y - 0.102, s * w - 0.05), v3(len, y - 0.035, s * w + 0.05), 0.008);
    }
    let m = (len / 0.19) as usize;
    for i in 0..m {
        let x = len * i as f32 / m as f32;
        let t = 0.52 + 0.12 * dice(i as i32, 81);
        k.paint(Mat::Wood, [t, t * 0.92, t * 0.80]);
        k.fine(7, |k| k.block(v3(x + 0.006, y - 0.034, -w * 0.5 - 0.06 * dice(i as i32, 82)), v3(x + len / m as f32 - 0.006, y, w * 0.5 + 0.06 * dice(i as i32, 83)), 0.004));
    }
    // (one can stand on it)
    let (solid, lod) = (k.solid, k.lod);
    k.paint(Mat::Wood, [0.55, 0.51, 0.45]);
    k.block(v3(0.0, y - 0.03, -w * 0.5), v3(len, y - 0.004, w * 0.5), 0.0);
    (k.solid, k.lod) = (solid, lod);
}
