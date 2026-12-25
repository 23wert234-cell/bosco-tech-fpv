//! What was built in dry valleys, long ago and since: a temple of sandstone,
//! stepped pyramids, houses and strongholds of mud, a covered market; tents, a
//! balloon, a wrecked aeroplane. Everything is made up.
use super::house::{decay, gap, wall, walls, Gap, Wall};
use super::kit::*;
use super::parts::{dice, hull};
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use macroquad::math::Affine3A;
use macroquad::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Cut sandstone, and courses of large blocks; mud with straw in it; old wood.
pub const CUT: [f32; 3] = [0.775, 0.685, 0.55];
pub const COURSES: [f32; 3] = [0.745, 0.65, 0.515];
pub const MUD: [f32; 3] = [0.735, 0.585, 0.43];
const WOOD: [f32; 3] = [0.44, 0.34, 0.24];
/// what is woven
const WOVEN: Mat = Mat::Rubber;
const REED: [f32; 3] = [0.66, 0.55, 0.36];

fn by(x: f32, y: f32, z: f32) -> Affine3A {
    Affine3A::from_translation(v3(x, y, z))
}

fn tone(c: [f32; 3], t: f32) -> [f32; 3] {
    c.map(|c| c * t)
}

/// x from and to, z from and to.
pub type Rect = [f32; 4];

fn grow(r: Rect, o: f32) -> Rect {
    [r[0] - o, r[1] + o, r[2] - o, r[3] + o]
}

/// Leaning faces between a rectangle at y0 and one at y1, and its top.
pub fn taper(k: &mut Kit, a: Rect, b: Rect, y0: f32, y1: f32, top: bool) {
    let p = |r: Rect, i: usize, j: usize, y: f32| v3(r[i], y, r[2 + j]);
    for (i, j, m, n) in [(0, 1, 1, 1), (1, 1, 1, 0), (1, 0, 0, 0), (0, 0, 0, 1)] {
        k.quad([p(a, i, j, y0), p(a, m, n, y0), p(b, m, n, y1), p(b, i, j, y1)]);
    }
    if top {
        k.quad([p(b, 0, 1, y1), p(b, 1, 1, y1), p(b, 1, 0, y1), p(b, 0, 0, y1)]);
    }
}

/// Round bead and hollow moulding on top of a wall.
pub fn cornice(k: &mut Kit, r: Rect, y: f32, s: f32) {
    let was = (k.mat, k.col);
    k.paint(Mat::Concrete, CUT);
    let line = [(0.02, 0.0), (0.13, 0.05), (0.17, 0.14), (0.13, 0.23), (0.02, 0.28), (0.03, 0.62), (0.12, 0.90), (0.30, 1.12), (0.42, 1.20), (0.42, 1.48)];
    for (i, w) in line.windows(2).enumerate() {
        taper(k, grow(r, w[0].0 * s), grow(r, w[1].0 * s), y + w[0].1 * s, y + w[1].1 * s, i == line.len() - 2);
    }
    // closed below too: what is open there counts as solid down to the ground
    let r = grow(r, line[0].0 * s);
    k.quad([v3(r[0], y, r[2]), v3(r[1], y, r[2]), v3(r[1], y, r[3]), v3(r[0], y, r[3])]);
    (k.mat, k.col) = was;
}

/// Floor of large slabs, some gone, some under the sand.
/// nothing lies on `keep`
pub fn pave(k: &mut Kit, r: Rect, y: f32, seed: i32, keep: Option<Rect>) {
    k.fine(0, |k| {
        k.solid = false;
        k.grain = 9.0;
        let rows = ((r[3] - r[2]) / 1.3) as i32;
        for j in 0..rows {
            let mut x = r[0] + 0.05 * dice(seed + j, 1);
            let mut i = 0;
            while x < r[1] - 0.5 {
                let q = seed * 97 + j * 211 + i;
                let l = (1.1 + 1.3 * dice(q, 2)).min(r[1] - x);
                let z = r[2] + j as f32 * 1.3;
                let lost = crate::places::noise2(x / 6.0, z / 6.0, seed as f32) + 0.45 * dice(q, 3);
                let on = keep.is_some_and(|c| x + l > c[0] && x < c[1] && z + 1.3 > c[2] && z < c[3]);
                if lost < 0.52 && !on {
                    let t = 0.90 + 0.16 * dice(q, 4);
                    k.paint(Mat::Concrete, tone([0.74, 0.65, 0.51], t));
                    let h = y + 0.035 + 0.045 * dice(q, 5);
                    k.block(v3(x + 0.02, y - 0.15, z + 0.02), v3(x + l - 0.02, h, z + 1.28), 0.0);
                }
                x += l;
                i += 1;
            }
        }
        k.grain = 2.6;
    });
}

/// Column with a bell on top, or what is left of it.
pub fn column(k: &mut Kit, p: Vec3, h: f32, r: f32, seed: i32, left: f32) {
    let t = 0.93 + 0.12 * dice(seed, 1);
    k.paint(Mat::Concrete, tone(CUT, t));
    let whole = left >= 0.999;
    let end = if whole { h - 1.9 * r } else { h * left };
    let mut s = vec![(r * 1.42, -0.3), (r * 1.42, 0.22), (r * 1.34, 0.30), (r * 1.02, 0.31)];
    let drum = 1.15;
    let mut y = 0.31;
    let at = |y: f32| r * (1.0 - 0.13 * y / h);
    while y + drum < end {
        y += drum;
        // the drums are worn at their joints, none sits quite like the others
        let e = 0.012 + 0.03 * dice(seed * 31 + (y * 8.0) as i32, 2);
        s.extend([(at(y), y - 0.05), (at(y) - e, y - 0.012), (at(y) - e, y + 0.012), (at(y), y + 0.05)]);
    }
    if whole {
        s.extend([(at(end), end), (at(end) + 0.05, end + 0.04), (at(end) + 0.05, end + 0.14), (at(end), end + 0.18), (r * 0.95, end + 0.6 * r), (r * 1.12, end + 1.1 * r), (r * 1.46, end + 1.42 * r), (r * 1.46, end + 1.52 * r), (0.0, end + 1.53 * r)]);
    } else {
        s.extend([(at(end), end - 0.08), (at(end) * 0.8, end + 0.10 * dice(seed, 3)), (at(end) * 0.3, end + 0.16), (0.0, end + 0.02)]);
    }
    k.within(by(p.x, p.y, p.z), |k| {
        let from = k.v.len();
        k.lathe(Vec3::ZERO, Vec3::Y, &s, 18);
        // the stone is laid around it, not along each side by itself
        for (i, v) in k.v[from..].iter_mut().enumerate() {
            v.uv.x = (i % 19) as f32 / 18.0 * TAU * r + seed as f32 * 0.37;
        }
        if whole {
            let a = r * 0.98;
            k.block(v3(-a, h - 0.42 * r, -a), v3(a, h, a), 0.03);
        }
    });
}

/// Drums that fell, half in the sand, one behind the other along `yaw`.
pub fn drums(k: &mut Kit, p: Vec3, yaw: f32, r: f32, n: usize, seed: i32) {
    k.within(Affine3A::from_rotation_translation(Quat::from_rotation_y(yaw), p), |k| {
        let mut x = 0.0;
        for i in 0..n {
            let d = |c: i32| dice(seed * 17 + i as i32, c);
            let l = 0.9 + 0.4 * d(1);
            k.paint(Mat::Concrete, tone(CUT, 0.90 + 0.14 * d(2)));
            k.within(Affine3A::from_rotation_translation(Quat::from_rotation_y(0.5 * (d(3) - 0.5)), v3(x, r * (0.45 + 0.3 * d(4)), 0.7 * (d(5) - 0.5))), |k| k.lathe(Vec3::ZERO, Vec3::X, &[(0.0, 0.0), (r * 0.93, 0.0), (r, 0.06), (r, l - 0.06), (r * 0.93, l), (0.0, l)], 16));
            x += l + 0.15 + 0.7 * d(6);
        }
    });
}

/// Blocks that broke out of a wall, heaped around the origin.
pub fn rubble(k: &mut Kit, r: f32, n: i32, big: f32, g: &dyn Fn(f32, f32) -> f32, seed: i32) {
    for i in 0..n {
        let d = |c: i32| dice(seed * 131 + i, c);
        let (s, c) = (d(1) * TAU).sin_cos();
        let e = r * d(2).sqrt();
        let (x, z) = (c * e, s * e);
        let size = v3(0.5 + 0.8 * d(3), 0.35 + 0.35 * d(4), 0.4 + 0.5 * d(5)) * big;
        k.paint(Mat::Concrete, tone(COURSES, 0.86 + 0.22 * d(6)));
        let q = Quat::from_rotation_y(d(7) * TAU) * Quat::from_rotation_z((d(8) - 0.5) * 0.7) * Quat::from_rotation_x((d(9) - 0.5) * 0.5);
        k.within(Affine3A::from_rotation_translation(q, v3(x, g(x, z) + size.y * (0.10 + 0.25 * d(10)), z)), |k| k.cube(Vec3::ZERO, size, 0.05));
    }
}

/// Two leaning towers with a gate between them, 9 m along x, 49 m along z; the
/// one at z < 0 has lost its top.
pub const GATE: f32 = 2.75;
pub fn pylon(k: &mut Kit) {
    const H: f32 = 17.0;
    let low = -2.4;
    for s in [1.0f32, -1.0] {
        let z = |a: f32, b: f32| if s > 0.0 { [a, b] } else { [-b, -a] };
        let rect = |y: f32| { let t = y / H; let q = z(3.9 + 0.55 * t, 24.5 - 1.25 * t); [1.35 * t, 9.0 - 1.35 * t, q[0], q[1]] };
        let end = if s > 0.0 { H } else { 10.0 };
        k.paint(Mat::Stone, COURSES);
        let from = k.v.len();
        taper(k, rect(low), rect(end), low, end, true);
        k.weather(from, Mat::Stone, 0.0, end);
        // beads up its corners
        k.paint(Mat::Concrete, CUT);
        for (i, j) in [(0, 2), (0, 3), (1, 2), (1, 3)] {
            let (a, b) = (rect(low), rect(end));
            k.cone(v3(a[i], low, a[j]), v3(b[i], end, b[j]), 0.15, 0.14, 8, true);
        }
        if s > 0.0 {
            cornice(k, rect(H), H, 1.0);
            continue;
        }
        // courses that still lie on it
        for c in 0..6 {
            let y = end + c as f32 * 0.86;
            let q = rect(y);
            let l = q[3] - q[2];
            let n = 9;
            for i in 0..n {
                for a in 0..4 {
                    let d = |e: i32| dice(700 + c * 97 + i * 13 + a, e);
                    let u = (i as f32 + 0.5) / n as f32;
                    if u < 0.10 + 0.13 * c as f32 + 0.10 * (d(1) - 0.5) || (a == 1 || a == 2) && d(2) < 0.25 + 0.1 * c as f32 {
                        continue;
                    }
                    let w = (q[1] - q[0]) / 4.0;
                    let (x0, z0) = (q[0] + a as f32 * w, q[2] + (u - 0.5 / n as f32) * l);
                    k.paint(Mat::Concrete, tone(COURSES, 0.90 + 0.18 * d(3)));
                    k.block(v3(x0 + 0.02 + 0.10 * d(4), y - 0.02, z0 + 0.02), v3(x0 + w - 0.02, y + 0.85 - 0.05 * d(5), z0 + l / n as f32 - 0.02 - 0.12 * d(6)), 0.05);
                }
            }
        }
    }
    // the gate between them
    k.paint(Mat::Concrete, CUT);
    for s in [-1.0f32, 1.0] {
        let (a, b) = (GATE * s, 4.6 * s);
        k.block(v3(0.9, low, a.min(b)), v3(8.1, 9.6, a.max(b)), 0.06);
    }
    k.block(v3(0.9, 9.6, -4.62), v3(8.1, 11.4, 4.62), 0.06);
    cornice(k, [0.9, 8.1, -4.4, 4.4], 11.4, 0.8);
}

/// Straight wall of courses from a to b (x, z), its foot at `low`, its inside to the left.
pub fn courses(k: &mut Kit, a: Vec2, b: Vec2, thick: f32, gaps: &[Gap], broken: f32, low: f32, top: &dyn Fn(f32) -> f32) {
    let d = b - a;
    k.within(Affine3A::from_rotation_translation(Quat::from_rotation_y((-d.y).atan2(d.x)), v3(a.x, 0.0, a.y)), |k| {
        k.paint(Mat::Stone, COURSES);
        let w = Wall { len: d.length(), thick, gaps, broken, round: 0.0 };
        let from = k.v.len();
        wall(k, w, &|_| low, top);
        k.weather(from, Mat::Stone, 0.0, 7.0);
        // smooth frames stand out around the doors
        k.paint(Mat::Concrete, CUT);
        for g in gaps.iter().filter(|g| g.y0 < 0.5) {
            let e = 0.55 + 0.08 * (g.x1 - g.x0);
            for (a, b) in [(g.x0 - e, g.x0 + 0.02), (g.x1 - 0.02, g.x1 + e)] {
                k.block(v3(a, low * 0.5, -thick - 0.14), v3(b, g.y1 - 0.02, 0.14), 0.04);
            }
            k.block(v3(g.x0 - e - 0.06, g.y1 - 0.02, -thick - 0.18), v3(g.x1 + e + 0.06, g.y1 + 0.9 * e, 0.18), 0.04);
        }
    });
}

/// Court behind the gate, open to the sky: x 9 to 52, z -23 to 23, with
/// covered walks along both sides.
pub fn court(k: &mut Kit) {
    let low = -2.4;
    for s in [-1.0f32, 1.0] {
        let seed = 21.0 + s;
        // (its face looks out)
        let (a, b) = if s > 0.0 { (vec2(8.3, 24.0), vec2(77.0, 24.0)) } else { (vec2(77.0, -24.0), vec2(8.3, -24.0)) };
        let along = move |x: f32| if s > 0.0 { x + 8.3 } else { 77.0 - x };
        courses(k, a, b, 1.5, &[], 1.1, low, &move |x| { let u = along(x); let t = decay(u, seed); if u < 44.0 && t > 0.32 { 6.9 } else { 1.4 + 6.2 * t * (1.25 - u / 130.0) } });
        for i in 0..8 {
            let x = 13.5 + 5.1 * i as f32;
            let n = 40 + i + if s > 0.0 { 20 } else { 0 };
            let gone = if s < 0.0 { (3..6).contains(&i) } else { i < 2 };
            column(k, v3(x, 0.0, s * 16.6), 6.0, 0.70, n, if gone { [0.16, 0.34, 0.0, 0.45, 0.72, 0.18][i as usize] } else { 1.0 });
            // beams and slabs up to the wall
            if i < 7 && !(s < 0.0 && (2..6).contains(&i)) && !(s > 0.0 && i < 2) {
                k.paint(Mat::Concrete, tone(CUT, 0.96));
                k.block(v3(x - 0.02, 6.0, s * 16.6 - 0.62), v3(x + 5.08, 6.9, s * 16.6 + 0.62), 0.05);
                for j in 0..4 {
                    if dice(n, 60 + j) < 0.14 {
                        continue;
                    }
                    let (p, q) = (s * 16.05, s * 23.3);
                    let t = 0.90 + 0.14 * dice(n, 70 + j);
                    k.paint(Mat::Concrete, tone(CUT, t));
                    k.block(v3(x + 1.27 * j as f32 + 0.02, 6.9, p.min(q)), v3(x + 1.27 * (j + 1) as f32 - 0.02, 7.32 + 0.05 * dice(n, 80 + j), p.max(q)), 0.05);
                }
            }
        }
    }
    drums(k, v3(33.0, 0.0, -13.0), 0.5, 0.68, 4, 5);
    drums(k, v3(26.0, 0.0, -20.4), 0.1, 0.68, 3, 6);
    // altar in the middle
    k.paint(Mat::Concrete, CUT);
    k.block(v3(28.0, -0.4, -1.6), v3(31.2, 0.45, 1.6), 0.06);
    taper(k, [28.5, 30.7, -1.1, 1.1], [28.6, 30.6, -1.0, 1.0], 0.44, 1.25, true);
}

/// How high the upper terrace lies over the court, where it begins and the ramp to it.
pub const UP: f32 = 5.0;
pub const EDGE: f32 = 78.0;
pub fn ramp(k: &mut Kit) {
    k.paint(Mat::Stone, COURSES);
    // wall before the terrace, left and right of the ramp
    for s in [-1.0f32, 1.0] {
        let (a, b) = (3.7 * s, 33.0 * s);
        k.block(v3(EDGE - 1.2, -1.5, a.min(b)), v3(EDGE + 0.4, UP + 0.02, a.max(b)), 0.05);
        // its balustrades
        let shape = [(56.0, -0.6), (EDGE - 1.2, -0.6), (EDGE - 1.2, UP + 0.75), (56.0, 0.75)];
        let z = [3.7 * s, 4.7 * s];
        k.slab(&shape, z[0].min(z[1]), z[0].max(z[1]));
    }
    k.paint(Mat::Concrete, tone(CUT, 0.95));
    k.slab(&[(56.0, -0.6), (EDGE + 0.4, -0.6), (EDGE + 0.4, UP + 0.02), (EDGE - 0.6, UP + 0.02), (56.0, 0.03)], -3.7, 3.7);
}

/// Porch, hall of columns and sanctuary on the upper terrace (y 0 is its floor).
pub fn hall(k: &mut Kit) {
    let low = -1.6;
    // square pillars of the porch
    let z = |i: i32| -30.8 + 5.6 * i as f32;
    for i in 0..12 {
        let n = 120 + i;
        let left = if i == 9 { 0.5 } else { 1.0 };
        k.paint(Mat::Concrete, tone(CUT, 0.92 + 0.12 * dice(n, 1)));
        k.block(v3(80.0, low, z(i) - 0.55), v3(81.1, 6.0 * left, z(i) + 0.55), 0.05);
        if i < 8 {
            k.paint(Mat::Concrete, tone(CUT, 0.97));
            k.block(v3(79.95, 6.0, z(i) - 0.56), v3(81.15, 6.95, z(i + 1) - 0.60), 0.05);
            for j in 0..3 {
                let w = 5.6 / 3.0;
                k.paint(Mat::Concrete, tone(CUT, 0.90 + 0.14 * dice(n, 5 + j)));
                k.block(v3(79.9, 6.95, z(i) - 0.55 + w * j as f32 + 0.02), v3(87.0, 7.4, z(i) - 0.57 + w * (j + 1) as f32), 0.05);
            }
        }
    }
    cornice(k, [79.95, 87.0, -31.4, 13.4], 7.4, 0.75);
    // the hall: 30 by 40 m
    let door = [gap(20.0, 5.4, 0.0, 7.0, 0.0), gap(5.0, 1.6, 0.0, 3.2, 0.0), gap(35.0, 1.6, 0.0, 3.2, 0.0)];
    let back = [gap(20.0, 5.4, 0.0, 6.4, 0.0)];
    courses(k, vec2(86.0, -20.0), vec2(86.0, 20.0), 1.5, &door, 0.0, low, &|_| 9.6);
    courses(k, vec2(118.0, 20.0), vec2(118.0, -20.0), 1.5, &back, 0.0, low, &|_| 9.6);
    let slits: Vec<Gap> = (0..5).map(|i| gap(4.6 + 5.0 * i as f32, 0.9, 6.6, 1.7, 0.0)).collect();
    courses(k, vec2(87.5, 20.0), vec2(116.5, 20.0), 1.5, &slits, 0.0, low, &|_| 9.6);
    courses(k, vec2(116.5, -20.0), vec2(87.5, -20.0), 1.5, &[], 1.0, low, &|x| 3.2 + 6.2 * decay(x, 41.0));
    let (xs, zs) = ([92.2f32, 98.6, 105.0, 111.4], [-15.0f32, -9.2, -3.55, 3.55, 9.2, 15.0]);
    for (i, x) in xs.iter().enumerate() {
        for (j, z) in zs.iter().enumerate() {
            let n = 200 + (i * 6 + j) as i32;
            let left = if j == 0 && (i == 1 || i == 2) { 0.35 + 0.3 * i as f32 * 0.5 } else { 1.0 };
            column(k, v3(*x, 0.0, *z), 8.6, 0.78, n, left);
            // beams along x
            if j > 0 {
                k.paint(Mat::Concrete, tone(CUT, 0.94 + 0.08 * dice(n, 9)));
                let to = if i < 3 { xs[i + 1] } else { 116.6 };
                k.block(v3(if i == 0 { 87.4 } else { x - 0.0 }, 8.6, z - 0.6), v3(to - 0.02, 9.57, z + 0.6), 0.05);
            }
        }
    }
    // slabs across, some fell
    for j in 1..5 {
        let (a, b) = (zs[j], zs[j + 1]);
        for i in 0..20 {
            let n = 300 + j as i32 * 40 + i;
            let x = 87.4 + 1.46 * i as f32;
            let hole = j == 2 && (6..9).contains(&i) || j == 4 && (12..16).contains(&i);
            if hole || dice(n, 1) < 0.13 {
                continue;
            }
            k.paint(Mat::Concrete, tone(CUT, 0.88 + 0.16 * dice(n, 2)));
            k.block(v3(x + 0.02, 9.6, a + 0.02), v3(x + 1.44, 10.05 + 0.06 * dice(n, 3), b - 0.02), 0.05);
        }
    }
    drums(k, v3(97.0, 0.0, -17.4), 0.25, 0.76, 4, 9);
    // sanctuary: a way through its middle, rooms left and right
    let side = |s: f32| if s > 0.0 { (vec2(118.0, 12.0), vec2(139.0, 12.0)) } else { (vec2(139.0, -12.0), vec2(118.0, -12.0)) };
    for s in [-1.0f32, 1.0] {
        let (a, b) = side(s);
        courses(k, a, b, 1.3, &[], 0.0, low, &|_| 7.4);
        let (a, b) = (3.9 * s, 11.0 * s);
        // (they are filled up to the roof)
        k.paint(Mat::Stone, tone(COURSES, 0.93));
        k.block(v3(118.0, low, (2.75 * s).min(a)), v3(139.0, 6.4, (2.75 * s).max(a)), 0.04);
        k.block(v3(137.6, low, a.min(b)), v3(138.9, 7.38, a.max(b)), 0.04);
    }
    for i in 0..14 {
        k.paint(Mat::Concrete, tone(CUT, 0.90 + 0.14 * dice(400 + i, 2)));
        k.block(v3(117.9 + 1.5 * i as f32 + 0.02, 6.43, -4.0), v3(119.4 + 1.5 * i as f32 - 0.02, 7.0, 4.0), 0.05);
        if i % 7 != 3 {
            for s in [-1.0f32, 1.0] {
                let (a, b) = (3.95 * s, 11.2 * s);
                k.block(v3(117.9 + 1.5 * i as f32 + 0.02, 6.8, a.min(b)), v3(119.4 + 1.5 * i as f32 - 0.02, 7.36, a.max(b)), 0.05);
            }
        }
    }
    cornice(k, [118.2, 139.0, -12.0, 12.0], 7.4, 0.75);
}

/// Needle of one stone on a plinth; `left` of it still stands.
pub fn obelisk(k: &mut Kit, h: f32, left: f32) {
    k.paint(Mat::Concrete, CUT);
    k.block(v3(-1.7, -1.2, -1.7), v3(1.7, 0.7, 1.7), 0.07);
    k.block(v3(-1.35, 0.68, -1.35), v3(1.35, 1.15, 1.35), 0.05);
    let r = |t: f32| { let e = 1.05 - 0.36 * t; [-e, e, -e, e] };
    k.paint(Mat::Concrete, [0.76, 0.60, 0.46]);
    taper(k, r(0.0), r(left), 1.13, 1.13 + h * left, left < 1.0);
    if left >= 1.0 {
        taper(k, r(1.0), [-0.03, 0.03, -0.03, 0.03], 1.13 + h, 2.35 + h, true);
    }
}

/// A skin over rings of points, whichever way they run.
pub(super) fn shell(k: &mut Kit, rings: &[Vec<Vec3>], closed: bool, mat: Mat, col: [f32; 3]) {
    let c = |r: &Vec<Vec3>| r.iter().sum::<Vec3>() / r.len() as f32;
    let (a, b) = (c(&rings[0]), c(&rings[rings.len() - 1]));
    let m = &rings[rings.len() / 2];
    let n: Vec3 = (0..m.len()).map(|i| (m[i] - c(m)).cross(m[(i + 1) % m.len()] - c(m))).sum();
    let r: Vec<Vec<Vec3>> = if n.dot(b - a) > 0.0 { rings.to_vec() } else { rings.iter().map(|r| r.iter().rev().copied().collect()).collect() };
    hull(k, &r, closed, |_, _| Some((mat, col)));
}

/// A lion of stone lying on its plinth, looking along x; many lost their heads.
pub fn lion(k: &mut Kit, seed: i32) {
    let d = |c: i32| dice(seed, c);
    let t = 0.92 + 0.12 * d(1);
    k.paint(Mat::Concrete, tone(COURSES, t));
    k.block(v3(-2.1, -0.9, -0.95), v3(2.6, 0.85, 0.95), 0.06);
    let col = tone(CUT, t);
    let rib = |x: f32, w: f32, h: f32| -> Vec<Vec3> { (0..=8).map(|i| { let a = PI * i as f32 / 8.0; let (s, c) = a.sin_cos(); v3(x, 0.83 + h * s.max(0.0).powf(0.7), -w * c.signum() * c.abs().powf(0.6)) }).collect() };
    let body = [(-1.78, 0.10, 0.25), (-1.66, 0.48, 0.78), (-1.25, 0.66, 1.02), (-0.7, 0.60, 1.02), (0.0, 0.50, 0.96), (0.6, 0.54, 1.12), (0.98, 0.50, 1.32), (1.18, 0.34, 1.26), (1.26, 0.08, 0.7)];
    shell(k, &body.iter().map(|b| rib(b.0, b.1, b.2)).collect::<Vec<_>>(), false, Mat::Concrete, col);
    k.paint(Mat::Concrete, col);
    for s in [-1.0f32, 1.0] {
        k.block(v3(0.7, 0.80, s * 0.36 - 0.17), v3(2.35, 1.20, s * 0.36 + 0.17), 0.09);
        k.block(v3(-1.45, 0.80, s * 0.66 - 0.17), v3(-0.35, 1.42, s * 0.66 + 0.17), 0.13);
    }
    if d(2) < 0.45 {
        // a head with a cloth over it
        k.block(v3(0.86, 1.95, -0.30), v3(1.52, 2.72, 0.30), 0.13);
        k.block(v3(0.72, 1.72, -0.52), v3(1.18, 2.62, 0.52), 0.14);
    } else {
        k.block(v3(0.74, 1.90, -0.28), v3(1.12, 2.16 + 0.2 * d(3), 0.26), 0.10);
    }
}

/// Pyramid of courses, `a` half as wide, `h` high as it once was; `left`: how
/// high it still is; `open`: a way 5.2 m wide leads through it along x.
pub fn pyramid(k: &mut Kit, a: f32, h: f32, left: f32, open: bool, seed: i32) {
    const C: f32 = 0.78;
    let half = |y: f32| a * (1.0 - y / h);
    let n = (left / C) as i32;
    k.sharp = true;
    k.grain = 9.0;
    let hole = |y: f32, z: f32, w: f32| open && y < 5.6 && z.abs() < 2.9 + w;
    for i in -2..n {
        let y = i as f32 * C;
        let r = half(y.max(0.0)) + if i < 0 { 0.5 } else { 0.0 };
        for side in 0..4 {
            // (two sides end at the other two)
            let r = if side % 2 == 1 { r - 1.7 } else { r };
            let face = r + if side % 2 == 1 { 1.7 } else { 0.0 };
            if r < 0.3 {
                continue;
            }
            k.within(Affine3A::from_rotation_y(FRAC_PI_2 * side as f32), |k| {
                let mut x = -r;
                let mut c = 0;
                while x < r - 0.05 {
                    let q = seed * 7919 + (i + 9) * 1511 + side * 389 + c;
                    let d = |e: i32| dice(q, e);
                    let l = (1.3 + 1.5 * d(1)).min(r - x);
                    let l = if r - x - l < 0.7 { r - x } else { l };
                    let edge = (x + l * 0.5).abs() > r - 1.6;
                    c += 1;
                    let gone = i > 1 && d(2) < if edge { 0.16 } else { 0.025 } + 0.30 * (i as f32 / n as f32).powi(8);
                    let shut = side % 2 == 1 && hole(y, x + l * 0.5, l * 0.5);
                    if !gone && !shut {
                        k.paint(Mat::Concrete, tone(COURSES, 0.86 + 0.20 * d(3) + 0.06 * dice(seed + i, 4)));
                        let out = 0.14 * d(5);
                        k.block(v3(x + 0.012, y + 0.01, face - 1.7), v3(x + l - 0.012, y + C - 0.03 * d(6), face - out), 0.0);
                    } else if shut && side % 2 == 1 {
                        // up to the edge of the way through
                        for (p, q) in [(x, -2.9f32), (2.9, x + l)] {
                            if q > p + 0.1 {
                                k.paint(Mat::Concrete, tone(COURSES, 0.95));
                                k.block(v3(p.max(x) + 0.012, y + 0.01, face - 1.7), v3(q.min(x + l), y + C - 0.01, face - 0.06), 0.0);
                            }
                        }
                    }
                    x += l;
                }
            });
        }
    }
    k.paint(Mat::Stone, tone(COURSES, 0.9));
    let y0 = if open { 6.3 } else { -1.0 };
    let top = n as f32 * C - 0.35;
    let rect = |y: f32| { let r = half(y) - 0.95; [-r, r, -r, r] };
    taper(k, rect(y0), rect(top), y0, top, true);
    if open {
        // left and right of the way through
        for s in [-1.0f32, 1.0] {
            let r = |y: f32| { let r = half(y) - 0.95; let z = [2.68 * s, r * s]; [-r, r, z[0].min(z[1]), z[0].max(z[1])] };
            taper(k, r(-0.9), r(6.2), -0.9, 6.2, true);
        }
        let r = rect(y0)[1];
        k.quad([v3(-r, y0, -r), v3(r, y0, -r), v3(r, y0, r), v3(-r, y0, r)]);
    }
    (k.sharp, k.grain) = (false, 2.6);
    if open {
        // the way through: walls, and a ceiling that closes step by step
        let ends = |y: f32| half(y) - 0.5;
        k.paint(Mat::Stone, COURSES);
        for (w0, y0, w1, y1) in [(2.62f32, -0.8f32, 2.62f32, 4.6f32), (2.62, 4.6, 2.2, 4.6), (2.2, 4.6, 2.2, 5.3), (2.2, 5.3, 1.7, 5.3), (1.7, 5.3, 1.7, 6.0)] {
            let (a, b) = (ends(y0.max(0.0)), ends(y1));
            k.quad([v3(-a, y0, -w0), v3(a, y0, -w0), v3(b, y1, -w1), v3(-b, y1, -w1)]);
            k.quad([v3(a, y0, w0), v3(-a, y0, w0), v3(-b, y1, w1), v3(b, y1, w1)]);
        }
        let b = ends(6.0);
        k.quad([v3(-b, 6.0, -1.7), v3(b, 6.0, -1.7), v3(b, 6.0, 1.7), v3(-b, 6.0, 1.7)]);
        // porches before both ends
        for s in [-1.0f32, 1.0] {
            let (p, q) = (s * (half(6.8) - 1.0), s * (a + 2.4));
            k.paint(Mat::Concrete, CUT);
            for e in [-1.0f32, 1.0] {
                let (u, w) = (2.64 * e, 4.0 * e);
                k.block(v3(p.min(q), -1.0, u.min(w)), v3(p.max(q), 6.03, u.max(w)), 0.06);
            }
            k.block(v3(p.min(q), 6.03, -4.02), v3(p.max(q), 7.1, 4.02), 0.06);
            cornice(k, [p.min(q) + 0.1, p.max(q) - 0.1, -3.9, 3.9], 7.1, 0.62);
        }
    }
}

// ---- mud ----

/// Tower that grows thinner, with teeth and a band of niches; its foot at `low`.
pub fn tower(k: &mut Kit, a: f32, h: f32, low: f32, seed: i32) {
    let r = |y: f32| { let e = a * (1.0 - 0.018 * y); [-e, e, -e, e] };
    let col = tone(MUD, 0.95 + 0.1 * dice(seed, 1));
    k.paint(Mat::Plaster, col);
    taper(k, r(low), r(h), low, h, true);
    let e = r(h)[1];
    for i in 0..4 {
        k.within(Affine3A::from_rotation_y(FRAC_PI_2 * i as f32), |k| {
            k.paint(Mat::Plaster, col);
            // parapet and steps at its corners
            k.block(v3(-e, h - 0.1, e - 0.34), v3(e - 0.35, h + 0.75, e - 0.004), 0.06);
            k.block(v3(-e + 0.002, h + 0.6, e - 0.75), v3(-e + 0.75, h + 1.35, e - 0.006), 0.08);
            k.block(v3(-e + 0.004, h + 1.2, e - 0.42), v3(-e + 0.42, h + 1.8, e - 0.008), 0.08);
            let n = (e / 0.55) as i32;
            k.fine(1, |k| for j in 0..n {
                // pattern of bricks set on edge
                let x = -e + 0.45 + (2.0 * e - 0.9) * (j as f32 + 0.5) / n as f32;
                let y = h - 1.35;
                let z = r(y)[1];
                k.paint(Mat::Plaster, tone(MUD, 0.62));
                k.block(v3(x - 0.16, y - 0.42, z - 0.1), v3(x + 0.16, y + 0.42, z + 0.012), 0.0);
                k.paint(Mat::Plaster, col);
                for (p, q) in [(-0.25, -0.17), (0.17, 0.25)] {
                    k.block(v3(x + p, y - 0.55, z - 0.1), v3(x + q, y + 0.55, z + 0.06), 0.02);
                }
            });
            // ends of the beams
            k.fine(1, |k| for (row, y) in [3.4f32, 6.6].into_iter().enumerate().filter(|y| y.1 < h - 2.5) {
                k.paint(Mat::Wood, WOOD);
                for j in 0..3 {
                    let x = (j as f32 - 1.0) * e * 0.55 + 0.1 * row as f32;
                    let z = r(y)[1];
                    k.cone(v3(x, y, z - 0.2), v3(x, y - 0.02, z + 0.35), 0.07, 0.06, 6, true);
                }
            });
        });
    }
}

const DOORS: [[f32; 3]; 5] = [[0.24, 0.42, 0.46], [0.42, 0.33, 0.23], [0.30, 0.44, 0.34], [0.46, 0.36, 0.25], [0.26, 0.36, 0.50]];
const CLOTH: [[f32; 3]; 6] = [[0.49, 0.18, 0.18], [0.67, 0.53, 0.30], [0.22, 0.31, 0.47], [0.73, 0.69, 0.69], [0.49, 0.29, 0.20], [0.25, 0.38, 0.38]];

/// House of mud in the present frame, its floor at 0 and its foot at `low`:
/// half sizes, height; the door looks to z.
pub fn dwelling(k: &mut Kit, a: f32, b: f32, h: f32, low: f32, seed: i32, near: bool) {
    let d = |c: i32| dice(seed, c);
    let col = tone([MUD[0], MUD[1] * (0.97 + 0.05 * d(1)), MUD[2] * (0.94 + 0.12 * d(2))], 0.90 + 0.16 * d(3));
    let floors = (h / 3.1).round().max(1.0) as i32;
    let mut gaps: [Vec<Gap>; 4] = Default::default();
    let door = 1.2 + (2.0 * a - 2.4) * (0.25 + 0.5 * d(4));
    gaps[0].push(gap(door, 1.15, 0.0, 2.15, 0.0));
    for (i, g) in gaps.iter_mut().enumerate() {
        let len = if i % 2 == 0 { 2.0 * a } else { 2.0 * b };
        for f in 0..floors {
            let n = ((len - 1.6) / 2.6) as i32;
            for j in 0..n {
                let q = i as i32 * 100 + f * 10 + j;
                let x = 0.8 + (len - 1.6) * (j as f32 + 0.5) / n as f32 + 0.4 * (d(300 + q) - 0.5);
                if d(400 + q) < if f == 0 { 0.72 } else { 0.22 } || f == 0 && i == 0 && (x - door).abs() < 1.4 {
                    continue;
                }
                let tall = f > 0 && d(500 + q) < 0.5;
                g.push(gap(x, if tall { 0.8 } else { 0.55 }, f as f32 * 3.1 + if tall { 0.75 } else { 1.35 }, if tall { 1.45 } else { 0.75 }, 0.0));
            }
        }
    }
    let round = |s: usize, x: f32| h + 0.72 + 0.07 * crate::places::noise2(x / 1.7, s as f32 * 9.0, seed as f32);
    k.paint(Mat::Plaster, col);
    walls(k, a, b, 0.42, [&gaps[0], &gaps[1], &gaps[2], &gaps[3]], 0.0, low, &round, None);
    k.paint(Mat::Plaster, tone(col, 0.94));
    k.block(v3(-a + 0.41, h - 0.35, -b + 0.41), v3(a - 0.41, h, b - 0.41), 0.0);
    // what closes the openings
    for (i, g) in gaps.iter().enumerate() {
        let (len, off) = if i % 2 == 0 { (2.0 * a, b) } else { (2.0 * b, a) };
        k.within(Affine3A::from_rotation_y(FRAC_PI_2 * i as f32) * by(-len * 0.5, 0.0, off), |k| for (j, g) in g.iter().enumerate() {
            let c = DOORS[(d(600 + j as i32) * 4.99) as usize];
            k.paint(Mat::Wood, c);
            k.block(v3(g.x0 - 0.05, g.y0 - 0.05, -0.36), v3(g.x1 + 0.05, g.y1 + 0.05, -0.29), 0.0);
            if !near {
                continue;
            }
            k.fine(1, |k| {
                k.paint(Mat::Wood, tone(WOOD, 0.85));
                k.block(v3(g.x0 - 0.18, g.y1 - 0.02, -0.4), v3(g.x1 + 0.18, g.y1 + 0.13, 0.03), 0.015);
                if i > 0 || j > 0 {
                    k.paint(Mat::Wood, c);
                    let n = ((g.x1 - g.x0) / 0.16) as i32;
                    for e in 1..n {
                        let x = g.x0 + (g.x1 - g.x0) * e as f32 / n as f32;
                        k.block(v3(x - 0.014, g.y0, -0.20), v3(x + 0.014, g.y1 - 0.02, -0.17), 0.0);
                    }
                    for e in 1..3 {
                        let y = g.y0 + (g.y1 - g.y0) * e as f32 / 3.0;
                        k.block(v3(g.x0, y - 0.014, -0.167), v3(g.x1, y + 0.014, -0.145), 0.0);
                    }
                }
            });
        });
        // beams of the floors stick out, and a spout for the rain
        if near && i % 2 == (seed % 2) as usize {
            k.within(Affine3A::from_rotation_y(FRAC_PI_2 * i as f32), |k| k.fine(1, |k| {
                for f in 1..=floors {
                    let y = f as f32 * 3.1 - 0.42;
                    if y > h - 0.1 {
                        continue;
                    }
                    let n = (len / 0.95) as i32;
                    for j in 1..n {
                        let x = len * (j as f32 / n as f32 - 0.5) + 0.12 * (d(700 + j) - 0.5);
                        k.paint(Mat::Wood, tone(WOOD, 0.9 + 0.2 * d(720 + j)));
                        k.cone(v3(x, y, off - 0.2), v3(x, y - 0.01, off + 0.16 + 0.22 * d(740 + j)), 0.06, 0.055, 6, true);
                    }
                }
                k.paint(Mat::Wood, WOOD);
                k.bar(v3(len * 0.21, h + 0.08, off - 0.3), v3(len * 0.21, h - 0.02, off + 0.62), 0.16, 0.1);
            }));
        }
    }
    // corners grow over the roof
    if d(8) < 0.6 {
        k.paint(Mat::Plaster, col);
        for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            k.block(v3(x * (a - 0.27) - 0.29, h + 0.4, z * (b - 0.27) - 0.29), v3(x * (a - 0.27) + 0.29, h + 1.32, z * (b - 0.27) + 0.29), 0.1);
        }
    }
    if near {
        // life on the roof
        k.fine(1, |k| {
            if d(9) < 0.6 {
                let (x, z) = ((a - 1.6) * (d(10) - 0.5), (b - 1.6) * (d(11) - 0.5));
                k.foot = 999.0;
                k.paint(WOVEN, CLOTH[(d(12) * 5.99) as usize]);
                k.block(v3(x - 0.8, h, z - 0.5), v3(x + 0.8, h + 0.02, z + 0.5), 0.0);
            }
            for j in 0..(d(13) * 4.0) as i32 {
                k.within(by((a - 1.0) * (0.5 + 0.4 * d(14 + j)), h, (b - 1.0) * (1.4 * d(18 + j) - 0.7)), |k| jar(k, 0.3 + 0.25 * d(22 + j), seed + j));
            }
        });
    }
}

/// Jar of burnt clay.
pub fn jar(k: &mut Kit, h: f32, seed: i32) {
    k.paint(Mat::Plaster, tone([0.72, 0.42, 0.27], 0.85 + 0.25 * dice(seed, 3)));
    let r = h * 0.40;
    k.lathe(Vec3::ZERO, Vec3::Y, &[(0.0, 0.01), (r * 0.5, 0.0), (r * 0.95, h * 0.35), (r, h * 0.55), (r * 0.7, h * 0.80), (r * 0.42, h * 0.90), (r * 0.55, h), (r * 0.36, h), (0.0, h * 0.9)], 12);
}

/// Table of a trader against a wall that looks to z, 2.4 m long, with what is sold on it.
pub fn stall(k: &mut Kit, seed: i32) {
    let d = |c: i32| dice(seed, c);
    k.fine(1, |k| {
        k.paint(Mat::Plank, tone(WOOD, 1.1));
        k.block(v3(-1.2, 0.72, 0.05), v3(1.2, 0.77, 0.95), 0.0);
        for (x, z) in [(-1.12, 0.12), (1.12, 0.12), (-1.12, 0.88), (1.12, 0.88)] {
            k.block(v3(x - 0.035, -0.12, z - 0.035), v3(x + 0.035, 0.72, z + 0.035), 0.0);
        }
        match (d(1) * 3.0) as i32 {
            0 => for i in 0..9 {
                k.within(by(-0.95 + 0.24 * i as f32, 0.77, 0.28 + 0.4 * d(10 + i)), |k| jar(k, 0.22 + 0.24 * d(20 + i), seed + i));
            },
            1 => for i in 0..8 {
                // baskets with something red, yellow or brown heaped up
                let p = v3(-0.88 + 0.57 * (i % 4) as f32, 0.77, 0.28 + 0.42 * (i / 4) as f32);
                k.paint(WOVEN, REED);
                k.foot = 999.0;
                k.lathe(p, Vec3::Y, &[(0.17, 0.0), (0.22, 0.16), (0.20, 0.16)], 10);
                k.paint(WOVEN, [[0.68, 0.22, 0.10], [0.80, 0.56, 0.12], [0.44, 0.24, 0.12], [0.40, 0.44, 0.16]][(d(30 + i) * 3.99) as usize]);
                k.lathe(p + Vec3::Y * 0.13, Vec3::Y, &[(0.20, 0.0), (0.10, 0.08), (0.0, 0.12)], 10);
            },
            _ => for i in 0..7 {
                // rolled cloth
                k.foot = 999.0;
                k.paint(WOVEN, CLOTH[(d(40 + i) * 5.99) as usize]);
                let x = -1.0 + 0.32 * i as f32;
                k.tube(v3(x, 0.89, 0.12), v3(x + 0.05, 0.89, 0.85), 0.11, 9);
            },
        }
    });
}

/// Poles across a lane `w` wide with mats of reed and strips of cloth over
/// them; it runs along x to `l`, `up` gives its floor.
pub fn shades(k: &mut Kit, l: f32, w: f32, high: f32, up: &dyn Fn(f32) -> f32, seed: i32) {
    let n = (l / 2.2) as i32;
    let step = l / n as f32;
    for i in 0..=n {
        let x = i as f32 * step;
        let y = up(x) + high;
        k.paint(Mat::Wood, tone(WOOD, 0.9 + 0.25 * dice(seed + i, 1)));
        k.cone(v3(x, y + 0.06 * dice(seed + i, 2), -w), v3(x + 0.2 * (dice(seed + i, 3) - 0.5), y + 0.06 * dice(seed + i, 4), w), 0.06, 0.05, 7, true);
    }
    for i in 0..n {
        let d = |c: i32| dice(seed * 3 + i, 10 + c);
        let (x, y) = (i as f32 * step, up((i as f32 + 0.5) * step) + high + 0.12);
        if d(0) < 0.22 {
            continue;
        }
        if d(1) < 0.70 {
            let m = 2 + (d(2) * 2.0) as i32;
            for j in 0..m {
                if d(20 + j) < 0.18 {
                    continue;
                }
                let (z0, z1) = (-w + 0.1 + (2.0 * w - 0.2) * j as f32 / m as f32, -w + 0.1 + (2.0 * w - 0.2) * (j + 1) as f32 / m as f32);
                k.paint(Mat::Plank, tone(REED, 0.80 + 0.35 * d(30 + j)));
                let t = Affine3A::from_rotation_translation(Quat::from_rotation_y(0.10 * (d(40 + j) - 0.5)) * Quat::from_rotation_z((up(x + step) - up(x)).atan2(step)), v3(x + step * 0.5, y + 0.03 * j as f32, (z0 + z1) * 0.5));
                k.within(t, |k| k.block(v3(-step * 0.53, 0.0, (z0 - z1) * 0.5), v3(step * 0.53, 0.028, (z1 - z0) * 0.5), 0.0));
            }
        } else {
            // cloth that hangs through
            k.foot = 999.0;
            k.paint(WOVEN, CLOTH[(d(3) * 5.99) as usize]);
            let m = 7;
            let p = |j: i32, e: f32| { let t = j as f32 / m as f32; v3(x + 0.1 + e * (step - 0.2), y - 0.55 * (1.0 - (2.0 * t - 1.0).powi(2)) + 0.05, -w + 2.0 * w * t) };
            for j in 0..m {
                let q = [p(j + 1, 0.0), p(j + 1, 1.0), p(j, 1.0), p(j, 0.0)];
                k.quad(q);
                k.quad([q[3], q[2], q[1], q[0]].map(|p| p - Vec3::Y * 0.01));
            }
        }
    }
}

/// Gate over a street that runs along x: `w` wide and `h` high inside, two towers beside it.
pub fn arch(k: &mut Kit, w: f32, h: f32, low: f32, seed: i32) {
    let len = w + 3.0;
    let g = [gap(len * 0.5, w, 0.0, h, w * 0.42)];
    k.within(Affine3A::from_rotation_translation(Quat::from_rotation_y(-FRAC_PI_2), v3(-1.1, 0.0, -len * 0.5)), |k| {
        // (it looks to -x)
        k.paint(Mat::Plaster, tone(MUD, 1.02));
        wall(k, Wall { len, thick: 2.2, gaps: &[Gap { y0: low - 1.0, ..g[0] }], broken: 0.0, round: 0.0 }, &|_| low, &|_| h + 1.9);
        k.fine(1, |k| for i in 0..(len / 0.8) as i32 {
            let x = 0.4 + i as f32 * 0.8;
            for z in [0.0f32, -2.2] {
                let e = if z == 0.0 { [z - 0.1, z + 0.05] } else { [z - 0.05, z + 0.1] };
                k.block(v3(x - 0.14, h + 0.95, e[0]), v3(x + 0.14, h + 1.5, e[1]), 0.02);
            }
        });
        for i in 0..(len / 1.1) as i32 {
            k.block(v3(0.25 + i as f32 * 1.1, h + 1.8, -0.55), v3(0.80 + i as f32 * 1.1, h + 2.45, -0.02), 0.08);
        }
    });
    for s in [-1.0f32, 1.0] {
        k.within(by(0.0, 0.0, s * (len * 0.5 + 1.2)), |k| tower(k, 1.75, h + 3.2, low, seed + s as i32));
    }
}

/// Stronghold 28 by 28 m with a tower at each corner, a gate in the walls to
/// -x and to x, stairs and a roofed walk inside.
pub fn stronghold(k: &mut Kit, low: f32) {
    const A: f32 = 14.0;
    for (i, (x, z)) in [(-A, -A), (A, -A), (A, A), (-A, A)].into_iter().enumerate() {
        k.within(by(x, 0.0, z), |k| tower(k, 3.1, [13.0, 11.6, 13.6, 12.2][i], low, 900 + i as i32));
    }
    let g = gap(12.6 - 0.0, 5.4, 0.0, 5.8, 2.3);
    for i in 0..4 {
        let open = i % 2 == 1;
        k.within(Affine3A::from_rotation_y(FRAC_PI_2 * i as f32) * by(-12.6, 0.0, A), |k| {
            k.paint(Mat::Plaster, tone(MUD, 0.98 + 0.02 * i as f32));
            let gaps = if open { vec![Gap { y0: low - 1.0, ..g }] } else { (0..5).map(|j| gap(4.2 + 4.2 * j as f32, 0.5, 5.2, 0.9, 0.0)).collect() };
            wall(k, Wall { len: 25.2, thick: 1.3, gaps: &gaps, broken: 0.0, round: 0.0 }, &|_| low, &|x| 7.8 + 0.06 * (x * 1.3).sin());
            for j in 0..17 {
                k.block(v3(2.0 + 1.28 * j as f32, 7.6, -0.5), v3(2.7 + 1.28 * j as f32, 8.55, -0.02), 0.08);
            }
            k.fine(1, |k| for j in 0..16 {
                let x = 2.6 + 1.28 * j as f32;
                k.block(v3(x, 6.55, -0.1), v3(x + 0.16, 7.15, 0.06), 0.02);
                k.block(v3(x + 0.5, 6.55, -0.1), v3(x + 0.66, 7.15, 0.06), 0.02);
            });
            if !open {
                // a walk under a roof along the inside
                for j in 0..6 {
                    let x = 3.4 + 3.68 * j as f32;
                    k.paint(Mat::Plaster, tone(MUD, 0.95));
                    k.block(v3(x - 0.32, low, -4.9), v3(x + 0.32, 3.4, -4.26), 0.07);
                }
                k.paint(Mat::Wood, WOOD);
                k.block(v3(2.6, 3.4, -4.75), v3(22.6, 3.66, -4.42), 0.02);
                for j in 0..26 {
                    let x = 2.9 + 0.77 * j as f32;
                    k.cone(v3(x, 3.73, -5.15), v3(x, 3.75, -1.25), 0.07, 0.07, 6, true);
                }
                k.paint(Mat::Plaster, tone(MUD, 0.92));
                k.block(v3(2.6, 3.81, -4.95), v3(22.6, 4.05, -1.28), 0.04);
            }
        });
    }
}

/// Round tower for pigeons.
pub fn dovecote(k: &mut Kit, low: f32, h: f32, seed: i32) {
    k.paint(Mat::Plaster, tone(MUD, 1.02));
    k.lathe(Vec3::ZERO, Vec3::Y, &[(1.95, low), (1.8, 0.0), (1.5, h * 0.5), (1.12, h * 0.85), (0.8, h * 0.95), (0.35, h), (0.0, h + 0.05)], 20);
    k.fine(1, |k| for i in 0..(h / 0.8) as i32 - 2 {
        let y = 1.6 + 0.8 * i as f32;
        let r = 1.80 - 0.60 * y / (h * 0.85);
        for j in 0..7 {
            let (s, c) = ((j as f32 + 0.5 * (i % 2) as f32) * TAU / 7.0 + dice(seed + i, j)).sin_cos();
            let o = v3(c, 0.0, s);
            k.paint(Mat::Wood, WOOD);
            k.cone(v3(0.0, y, 0.0) + o * (r - 0.2), v3(0.0, y, 0.0) + o * (r + 0.42), 0.025, 0.02, 5, true);
        }
    });
}

// ---- those who come and go ----

/// Hot-air balloon tied to the ground, its basket 3 m up.
pub fn balloon(k: &mut Kit) {
    k.foot = 999.0;
    k.paint(Mat::Plank, [0.56, 0.42, 0.26]);
    for (a, b) in [(v3(-0.75, 3.0, -0.75), v3(0.75, 3.08, 0.75)), (v3(-0.75, 3.08, 0.67), v3(0.75, 4.1, 0.75)), (v3(-0.75, 3.08, -0.75), v3(0.75, 4.1, -0.67)), (v3(-0.75, 3.08, -0.67), v3(-0.67, 4.1, 0.67)), (v3(0.67, 3.08, -0.67), v3(0.75, 4.1, 0.67))] {
        k.block(a, b, 0.02);
    }
    k.paint(Mat::Metal, [0.30, 0.30, 0.31]);
    k.wear = 0.2;
    for (x, z) in [(-0.7f32, -0.7f32), (0.7, -0.7), (0.7, 0.7), (-0.7, 0.7)] {
        k.cone(v3(x, 4.1, z), v3(x * 0.6, 5.6, z * 0.6), 0.02, 0.02, 6, false);
    }
    k.lathe(v3(0.0, 5.45, 0.0), Vec3::Y, &[(0.0, 0.0), (0.42, 0.0), (0.42, 0.10), (0.24, 0.16), (0.24, 0.55), (0.20, 0.55), (0.0, 0.3)], 12);
    // a sphere above, drawn out to the mouth below
    let mut line = vec![(1.75f32, 8.8f32), (2.95, 10.8), (4.15, 12.9), (5.25, 15.0), (6.2, 17.0)];
    line.extend((0..=9).map(|i| { let (s, c) = (-0.30 + (FRAC_PI_2 + 0.30) * i as f32 / 9.0).sin_cos(); (7.6 * c, 20.9 + 7.7 * s) }));
    const N: usize = 32;
    let p = |i: usize, j: usize| { let (s, c) = (j as f32 * TAU / N as f32).sin_cos(); let bulge = 1.0; v3(c * line[i].0 * bulge, line[i].1, -s * line[i].0 * bulge) };
    for i in 0..line.len() - 1 {
        for j in 0..N {
            let c = if (4..7).contains(&i) { [0.82, 0.78, 0.68] } else { [[0.66, 0.17, 0.10], [0.84, 0.55, 0.14]][j % 2] };
            k.paint(WOVEN, c);
            let q = [p(i, j), p(i, j + 1), p(i + 1, j + 1), p(i + 1, j)];
            let out = |v: Vec3, i: usize| { let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]); let o = v3(v.x, 0.0, v.z).normalize_or_zero(); (o * (b.1 - a.1) + Vec3::Y * (a.0 - b.0)).normalize() };
            let n = [out(q[0], i), out(q[1], i), out(q[2], i + 1), out(q[3], i + 1)];
            k.grain = 9.0;
            k.sheet(q, n);
            k.paint(WOVEN, tone(c, 0.8));
            let cut = v3(0.995, 0.997, 0.995);
            k.sheet([q[1], q[0], q[3], q[2]].map(|v| v * cut), [-n[1], -n[0], -n[3], -n[2]]);
            k.grain = 2.6;
        }
    }
    k.paint(Mat::Plank, [0.62, 0.56, 0.44]);
    for j in 0..8 {
        let (s, c) = (j as f32 * TAU / 8.0 + 0.39).sin_cos();
        let e = v3(c, 0.0, s);
        let q = v3(e.x.signum() * 0.42, 5.6, e.z.signum() * 0.42);
        k.cone(q, v3(e.x * 1.74, 8.82, e.z * 1.74), 0.012, 0.012, 4, false);
        if j % 2 == 0 {
            k.cone(v3(e.x.signum() * 0.72, 3.1, e.z.signum() * 0.72), v3(e.x.signum() * 5.0, -0.1, e.z.signum() * 5.0), 0.018, 0.018, 5, false);
        }
    }
}

/// Ridge tent of canvas, 5 m along x, open at one end.
pub fn tent(k: &mut Kit, seed: i32) {
    let c = tone([0.50, 0.53, 0.60], 0.88 + 0.2 * dice(seed, 1));
    k.foot = 999.0;
    let (l, w, h) = (2.5, 1.9, 2.3);
    let sag = |x: f32| h - 0.12 * (1.0 - (x / l).powi(2));
    for i in 0..4 {
        let (a, b) = (l * (i as f32 * 0.5 - 1.0), l * ((i + 1) as f32 * 0.5 - 1.0));
        for s in [1.0f32, -1.0] {
            let q = [v3(a, -0.05, w * s), v3(b, -0.05, w * s), v3(b, sag(b), 0.0), v3(a, sag(a), 0.0)];
            let q = if s > 0.0 { q } else { [q[1], q[0], q[3], q[2]] };
            k.paint(WOVEN, c);
            k.quad(q);
            k.paint(WOVEN, tone(c, 0.75));
            k.quad([q[1], q[0], q[3], q[2]].map(|p| p - v3(0.0, 0.02, 0.015 * s)));
        }
    }
    for e in [-1.0f32, 1.0] {
        let x = l * e * 0.985;
        // (one half of the front is thrown back)
        let q = [v3(x, 0.0, w * 0.97), v3(x, 0.0, if e > 0.0 { 0.75 } else { -w * 0.97 }), v3(x, h - 0.05, 0.0)];
        k.paint(WOVEN, tone(c, 0.93));
        for (q, n) in [(q, e), ([q[1], q[0], q[2]], -e)] {
            let n = v3(n, 0.0, 0.0);
            let m = (q[1] - q[0]).cross(q[2] - q[0]);
            let q = if m.dot(n) > 0.0 { q } else { [q[1], q[0], q[2]] };
            let i = q.map(|p| k.vert(p + n * 0.006, n));
            k.tri(i);
        }
        k.paint(Mat::Wood, WOOD);
        k.cone(v3(x * 1.02, -0.2, 0.0), v3(x * 1.02, h + 0.12, 0.0), 0.035, 0.03, 6, true);
    }
}

/// Crates and sacks.
pub fn goods(k: &mut Kit, seed: i32) {
    for i in 0..5 {
        let d = |c: i32| dice(seed * 11 + i, c);
        let e = 0.55 + 0.35 * d(1);
        k.within(Affine3A::from_rotation_translation(Quat::from_rotation_y(d(2)), v3((i % 3) as f32 * 1.15 - 1.1, 0.0, (i / 3) as f32 * 1.1)), |k| {
            k.paint(Mat::Plank, tone([0.60, 0.48, 0.33], 0.85 + 0.3 * d(3)));
            k.block(v3(-e * 0.5, -0.05, -e * 0.4), v3(e * 0.5, e * 0.7, e * 0.4), 0.015);
            k.fine(1, |k| for s in [-1.0f32, 1.0] {
                k.block(v3(s * e * 0.36 - 0.04, -0.04, -e * 0.4 - 0.018), v3(s * e * 0.36 + 0.04, e * 0.7 + 0.018, e * 0.4 + 0.018), 0.005);
            });
        });
    }
}

const SKIN: [f32; 3] = [0.56, 0.545, 0.51];

/// Old paint: blue below, white on top, most of it gone.
const PRIMER: [f32; 3] = [0.35, 0.37, 0.25];

/// `shell` in panels of its own colour each.
fn panels(k: &mut Kit, rings: &[Vec<Vec3>], of: &dyn Fn(Vec3) -> [f32; 3]) {
    let c = |r: &Vec<Vec3>| r.iter().sum::<Vec3>() / r.len() as f32;
    let (a, b) = (c(&rings[0]), c(&rings[rings.len() - 1]));
    let m = &rings[rings.len() / 2];
    let n: Vec3 = (0..m.len()).map(|i| (m[i] - c(m)).cross(m[(i + 1) % m.len()] - c(m))).sum();
    let r: Vec<Vec<Vec3>> = if n.dot(b - a) > 0.0 { rings.to_vec() } else { rings.iter().map(|r| r.iter().rev().copied().collect()).collect() };
    let w = r[0].len();
    hull(k, &r, true, |i, j| Some((Mat::Metal, of((r[i][j] + r[i][(j + 1) % w] + r[i + 1][j] + r[i + 1][(j + 1) % w]) * 0.25))));
}

/// What sun, sand and rain did to the skin of the aeroplane since corner `from`.
fn faded(k: &mut Kit, from: usize) {
    let noise = crate::places::noise2;
    for v in &mut k.v[from..] {
        let (p, n) = (v.position, v.normal);
        let s = p.x * 0.9 + p.z * 0.7;
        let blot = noise(s / 0.9, p.y / 0.7 + n.y, 51.0);
        let run = noise(s / 0.16, p.y / 2.3, 52.0) * (1.0 - n.y.abs());
        let t = (0.70 + 0.42 * blot) * (1.0 - 0.38 * run * run);
        // dust lies on what looks up, and clings to the foot
        let dust = (0.62 * n.y.max(0.0) * noise(s / 1.7, p.z / 1.3, 53.0) * 1.5 + 0.55 * (-n.y).max(0.0)).min(0.75);
        let c = [0, 1, 2].map(|i| v.color[i] as f32 / 255.0);
        let c = [0, 1, 2].map(|i| (c[i] * t) * (1.0 - dust) + [0.60, 0.52, 0.40][i] * dust);
        v.color[..3].copy_from_slice(&c.map(|c| (c * 255.0) as u8));
    }
}

/// Body of an old transport aeroplane between two places along x, open where
/// it broke: dented, its panels faded each in its own way, some gone.
fn body(k: &mut Kit, at: &[(f32, f32, f32)], open: [bool; 2], seed: i32) {
    const N: usize = 24;
    let (x0, x1) = (at[0].0, at[at.len() - 1].0);
    // radius and height of the middle between the places
    let way = |x: f32| {
        let i = (1..at.len() - 1).find(|i| x < at[*i].0).unwrap_or(at.len() - 1);
        let (a, b) = (at[i - 1], at[i]);
        let t = ((x - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
        (a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t)
    };
    // (none where the windows are)
    let dents: Vec<(f32, f32, f32, f32)> = (0..9).map(|i| {
        let d = |c: i32| dice(seed * 41 + i, c);
        (x0 + (x1 - x0) * (0.06 + 0.88 * d(1)), if d(2) < 0.6 { 0.9 + 1.3 * d(3) } else { -0.5 - 2.1 * d(3) }, 0.45 + 0.5 * d(4), 0.09 + 0.13 * d(5))
    }).collect();
    let skin = |x: f32, a: f32, out: f32| -> Vec3 {
        let (r, y) = way(x);
        let (s, c) = a.sin_cos();
        let mut deep = 0.0f32;
        for (dx, da, w, h) in &dents {
            let turn = (a - da + PI).rem_euclid(TAU) - PI;
            let q = (x - dx).hypot(turn * r) / w;
            deep = deep.max(h * (1.0 - q * q).max(0.0) * r.min(1.0));
        }
        // sheet between the frames sags
        deep += 0.016 * (x * TAU / 0.9).sin().abs() * r.min(1.0);
        let r = (r - deep + out).max(0.01);
        v3(x, y + r * s, r * c)
    };
    let turn = |j: usize| j as f32 * TAU / N as f32;
    let mut xs: Vec<f32> = at.iter().map(|a| a.0).collect();
    let n = ((x1 - x0) / 0.3) as usize;
    xs.extend((1..n).map(|i| x0 + (x1 - x0) * i as f32 / n as f32));
    xs.sort_by(f32::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 0.11);
    let ring = |x: f32, out: f32| -> Vec<Vec3> { (0..N).map(|j| skin(x, turn(j), out)).collect() };
    let gone = |x: f32, a: f32| {
        let (i, j) = ((x / 0.9).floor() as i32, (a.rem_euclid(TAU) / TAU * 8.0) as i32);
        // (the row of windows stays)
        dice(seed * 77 + i * 13 + j, 6) < 0.07 && j != 0 && j != 3
    };
    let from = k.v.len();
    k.wear = 0.36;
    let of = |p: Vec3| {
        let a = (p.y - way(p.x).1).atan2(p.z).rem_euclid(TAU);
        if gone(p.x, a) {
            return [0.045, 0.045, 0.04];
        }
        let (i, j) = ((p.x / 0.9).floor() as i32, (a / TAU * 8.0) as i32);
        let d = dice(seed * 19 + i * 31 + j, 7);
        let up = a.sin();
        let c = if d > 0.95 { PRIMER } else if up > 0.45 { [0.66, 0.65, 0.60] } else if up > -0.02 && up < 0.2 && d < 0.72 { [0.33, 0.38, 0.43] } else { [0.50, 0.50, 0.48] };
        tone(c, 0.93 + 0.11 * dice(seed * 23 + i * 7 + j, 8))
    };
    panels(k, &xs.iter().map(|x| ring(*x, 0.0)).collect::<Vec<_>>(), &of);
    k.solid = false;
    k.fine(0, |k| {
        // seams along the frames, some sprung open; stringers where the skin is gone
        let strip = |k: &mut Kit, p: [Vec3; 4], c: [f32; 3], mid: Vec3| {
            let n = (p[2] - p[0]).cross(p[3] - p[1]);
            k.paint(Mat::Metal, c);
            k.quad(if n.dot(p[0] - mid) > 0.0 { p } else { [p[3], p[2], p[1], p[0]] });
        };
        let mut x = (x0 / 0.9).ceil() * 0.9;
        while x < x1 - 0.1 {
            for j in 0..N {
                let (a, b) = (turn(j), turn(j + 1));
                let sprung = dice(seed * 53 + (x * 10.0) as i32 + j as i32 / 3, 9) < 0.16;
                let (w, o) = if sprung { (0.035, 0.022) } else { (0.009, 0.007) };
                let bare = gone(x + 0.1, a + 0.05) || gone(x - 0.1, a + 0.05);
                let (w, o, c) = if bare { (0.035, 0.03, PRIMER) } else { (w, o, [0.10, 0.10, 0.09]) };
                strip(k, [skin(x - w, a, o), skin(x - w, b, o), skin(x + w, b, o), skin(x + w, a, o)], c, v3(x, way(x).1, 0.0));
            }
            x += 0.9;
        }
        for j in 0..N {
            for e in xs.windows(2) {
                let a = turn(j);
                let m = (e[0] + e[1]) * 0.5;
                let bare = gone(m, a + 0.05) || gone(m, a - 0.05);
                if !bare && j % 3 != 0 {
                    continue;
                }
                let w = if bare { 0.022 } else { 0.007 } / way(m).0.max(0.3);
                strip(k, [skin(e[0], a - w, 0.012), skin(e[0], a + w, 0.012), skin(e[1], a + w, 0.012), skin(e[1], a - w, 0.012)], if bare { PRIMER } else { [0.14, 0.14, 0.13] }, v3(m, way(m).1, 0.0));
            }
        }
    });
    // torn sheet at the break, bent outwards or in
    k.fine(1, |k| {
        for (end, dir) in [(x0, -1.0f32), (x1, 1.0)] {
            if !open[(dir > 0.0) as usize] {
                continue;
            }
            for j in 0..N {
                let d = |c: i32| dice(seed * 67 + j as i32, c);
                let (a, b) = (turn(j), turn(j + 1));
                let l = 0.10 + 0.62 * d(11) * d(12);
                let bend = l * (1.1 * d(13) - 0.35);
                let (p, q) = (skin(end, a, 0.0), skin(end, b, 0.0));
                let m = a + (b - a) * (0.2 + 0.6 * d(14));
                let mut tip = skin(end, m, bend);
                tip.x += dir * l;
                let mut half = skin(end, a + (b - a) * 0.9, bend * 0.4);
                half.x += dir * l * (0.35 + 0.4 * d(15));
                for (t, c) in [([p, q, half], [0.46, 0.46, 0.43]), ([p, half, tip], [0.40, 0.40, 0.38])] {
                    k.paint(Mat::Metal, c);
                    let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                    let i = t.map(|p| k.vert(p, n));
                    k.tri(i);
                    let i = t.map(|p| k.vert(p - n * 0.004, -n));
                    k.tri([i[0], i[2], i[1]]);
                }
            }
        }
    });
    if open[0] || open[1] {
        // (the skin seen from the other side, with its frames)
        k.wear = 0.5;
        let turned: Vec<Vec<Vec3>> = xs.iter().rev().map(|x| ring(*x, -0.05)).collect();
        for i in 0..turned.len() - 1 {
            for j in 0..N {
                let q = [turned[i][j], turned[i][(j + 1) % N], turned[i + 1][(j + 1) % N], turned[i + 1][j]];
                let c = (q[0] + q[1] + q[2] + q[3]) * 0.25;
                let mid = v3(c.x, at[0].2, 0.0);
                let n = (q[2] - q[0]).cross(q[3] - q[1]);
                k.paint(Mat::Metal, tone([0.27, 0.30, 0.23], if i % 3 == 0 { 0.62 } else { 0.9 + 0.2 * dice(i as i32 * 29 + j as i32, 3) }));
                k.quad(if n.dot(mid - c) > 0.0 { q } else { [q[3], q[2], q[1], q[0]] });
            }
        }
    }
    k.solid = true;
    faded(k, from);
}

/// Wing or fin: from `a` with depth ca to `b` with depth cb, `thick` as a share
/// of the depth, lying along x; `torn` where it broke off at b.
fn blade(k: &mut Kit, a: Vec3, ca: f32, b: Vec3, cb: f32, thick: f32, torn: bool, seed: i32) {
    const SHAPE: [(f32, f32); 12] = [(0.0, 0.0), (0.06, 0.45), (0.30, 0.55), (0.52, 0.44), (0.76, 0.25), (0.78, 0.22), (1.0, 0.0), (0.78, -0.16), (0.76, -0.19), (0.52, -0.35), (0.30, -0.45), (0.06, -0.40)];
    let up = (b - a).cross(Vec3::X).normalize();
    let out = (b - a).normalize();
    let n = ((b - a).length() / 0.55).ceil() as usize;
    let noise = crate::places::noise2;
    let r: Vec<Vec<Vec3>> = (0..=n).map(|i| {
        let t = i as f32 / n as f32;
        let (p, c) = (a.lerp(b, t), ca + (cb - ca) * t);
        SHAPE.iter().enumerate().map(|(j, (x, y))| {
            let d = |c: i32| dice(seed * 91 + i as i32 * 17 + j as i32, c);
            let edge = if j == 0 { 0.09 * d(1) * d(2) } else { 0.0 };
            let bumps = 1.0 - 0.22 * noise(t * n as f32 / 1.6, *x * 3.0, seed as f32) * (j != 6) as i32 as f32;
            // the hinge of the flap hangs
            let hang = if *x > 0.9 { -0.05 * c * noise(t * 5.0, 1.0, seed as f32 + 0.5) } else { 0.0 };
            let rip = if torn && i == n { out * (0.42 * d(3) - 0.12) + up * 0.09 * (d(4) - 0.3) } else { Vec3::ZERO };
            p - Vec3::X * ((x + edge) * c) + up * ((y * bumps * thick + hang) * c) + rip
        }).collect()
    }).collect();
    let from = k.v.len();
    k.wear = 0.36;
    let l = (b - a).length();
    panels(k, &r, &|p| {
        let u = (p - a).dot(out);
        let c = ca + (cb - ca) * (u / l).clamp(0.0, 1.0);
        let x = (a.lerp(b, (u / l).clamp(0.0, 1.0)).x - p.x) / c;
        let i = (u / 1.1).floor() as i32;
        let j = (x * 4.0) as i32;
        if (0.755..0.785).contains(&x) {
            return [0.06, 0.06, 0.055];
        }
        let d = dice(seed * 37 + i * 5 + j, 5);
        // cloth on the flaps rotted off its ribs
        if d < 0.035 && x > 0.2 || x > 0.78 && dice(seed * 11 + (u / 0.55) as i32, 6) < 0.22 {
            return [0.07, 0.07, 0.055];
        }
        tone(if d > 0.96 { PRIMER } else { [0.56, 0.55, 0.51] }, 0.94 + 0.10 * dice(seed * 43 + i * 3 + j, 7))
    });
    k.paint(Mat::Metal, if torn { [0.10, 0.10, 0.09] } else { SKIN });
    for (r, n) in [(&r[0], -out), (&r[n], out)] {
        let m = (r[1] - r[0]).cross(r[3] - r[0]).dot(n) > 0.0;
        for j in 1..r.len() - 1 {
            let t = if m { [r[0], r[j], r[j + 1]] } else { [r[0], r[j + 1], r[j]] };
            let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
            let i = t.map(|p| k.vert(p, n));
            k.tri(i);
        }
    }
    k.solid = false;
    k.fine(0, |k| {
        // rows of rivets over the ribs
        for i in 1..n {
            for j in 1..4 {
                let (p, q) = (r[i][j], r[i][j + 1]);
                k.paint(Mat::Metal, [0.17, 0.17, 0.16]);
                let (w, o) = (out * 0.008, up * 0.006);
                let f = [p - w + o, p + w + o, q + w + o, q - w + o];
                let m = (f[2] - f[0]).cross(f[3] - f[1]).dot(up) > 0.0;
                k.quad(if m { f } else { [f[3], f[2], f[1], f[0]] });
            }
        }
        if torn {
            // spars that stick out of the break
            k.paint(Mat::Metal, PRIMER);
            for j in [2, 4] {
                let (p, q) = (r[n - 1][j], r[n - 1][12 - j]);
                let m = (p + q) * 0.5;
                k.bar(m, m + out * (1.0 + 0.5 * dice(seed, j as i32)) - up * 0.05, 0.05, 0.05);
            }
        }
    });
    k.solid = true;
    faded(k, from);
}

/// Sand the wind left around the wreck: how high it lies at x, z of the wreck.
pub fn drift(x: f32, z: f32) -> f32 {
    if x.abs().max(z.abs()) > 19.0 {
        return 0.0;
    }
    let noise = crate::places::noise2;
    let hill = |cx: f32, cz: f32, rx: f32, rz: f32, h: f32| { let q = ((x - cx) / rx).powi(2) + ((z - cz) / rz).powi(2); h * (1.0 - q).max(0.0).powf(1.5) };
    let h = hill(2.0, 1.8, 4.8, 2.4, 0.56).max(hill(1.2, 5.2, 2.6, 4.2, 0.55)).max(hill(-10.5, -0.6, 5.0, 2.0, 0.40)).max(hill(2.2, -3.0, 3.0, 2.6, 0.42)).max(hill(1.0, -13.0, 2.4, 3.4, 0.36)).max(hill(8.6, -0.4, 2.0, 1.6, 0.40));
    h * (0.72 + 0.5 * noise(x / 1.4, z / 1.1, 61.0)) + 0.012 * (x * 5.2 + z * 1.3 + 2.0 * noise(x, z, 62.0)).sin() * (h * 6.0).min(1.0)
}

/// Wreck of a transport with two engines, 20 m long: its front and wings here,
/// the tail behind a gap one can fly through, turned a little.
pub fn wreck(k: &mut Kit) {
    let front = Affine3A::from_rotation_translation(Quat::from_rotation_z(-0.06) * Quat::from_rotation_x(0.07), v3(3.0, 1.40, 0.0));
    k.within(front, |k| {
        body(k, &[(-3.2, 1.28, 0.0), (0.0, 1.30, 0.0), (3.0, 1.28, 0.0), (4.6, 1.12, -0.06), (5.7, 0.80, -0.16), (6.3, 0.42, -0.24), (6.5, 0.06, -0.26)], [true, false], 1);
        k.fine(1, |k| {
            k.wear = 0.0;
            k.paint(Mat::Metal, [0.05, 0.06, 0.07]);
            for i in 0..6 {
                for s in [-1.0f32, 1.0] {
                    k.block(v3(-2.6 + 0.95 * i as f32, 0.22, s * 1.265 - 0.03), v3(-2.2 + 0.95 * i as f32, 0.62, s * 1.265 + 0.03), 0.0);
                }
            }
            // the panes of the cockpit
            for z in [-0.62f32, -0.22, 0.22, 0.62] {
                k.within(Affine3A::from_rotation_translation(Quat::from_rotation_z(-0.62), v3(4.86, 0.72 - 0.2 * z * z, z)), |k| k.block(v3(-0.02, -0.2, -0.17), v3(0.36, -0.0, 0.17), 0.0));
            }
        });
        // one wing still reaches out, the other broke behind its engine
        blade(k, v3(2.0, -0.7, 0.9), 3.4, v3(1.3, -0.1, 11.8), 1.5, 0.15, false, 1);
        blade(k, v3(2.0, -0.7, -0.9), 3.4, v3(1.75, -0.55, -5.2), 2.7, 0.15, true, 2);
        for (z, bent) in [(3.7f32, 0.25f32), (-3.7, 0.7)] {
            k.within(by(2.4, -0.62, z), |k| {
                let from = k.v.len();
                k.paint(Mat::Metal, tone(SKIN, 0.86));
                k.wear = 0.5;
                k.lathe(v3(-2.4, 0.0, 0.0), Vec3::X, &[(0.0, 0.0), (0.30, 0.3), (0.62, 1.4), (0.68, 2.6), (0.62, 3.1), (0.50, 3.2)], 14);
                faded(k, from);
                k.paint(Mat::Metal, [0.17, 0.17, 0.18]);
                k.lathe(v3(0.55, 0.0, 0.0), Vec3::X, &[(0.52, 0.0), (0.20, 0.12), (0.16, 0.45), (0.0, 0.55)], 12);
                for j in 0..3 {
                    let (s, c) = (j as f32 * TAU / 3.0 + 0.5).sin_cos();
                    let o = v3(0.0, s, c);
                    // (the lower ones broke off as it slid)
                    if s < -0.2 {
                        k.bar(v3(0.85, 0.0, 0.0) + o * 0.1, v3(0.80, 0.0, 0.0) + o * 0.42, 0.05, 0.17);
                        continue;
                    }
                    let mid = v3(0.85, 0.0, 0.0) + o * 0.8;
                    k.bar(v3(0.85, 0.0, 0.0) + o * 0.1, mid, 0.05, 0.17);
                    k.bar(mid, mid + o * 0.62 - Vec3::X * bent * 1.1, 0.04, 0.16);
                }
            });
        }
    });
    let tail = Affine3A::from_rotation_translation(Quat::from_rotation_y(0.24) * Quat::from_rotation_z(0.05) * Quat::from_rotation_x(-0.16), v3(-8.0, 1.15, -1.6));
    k.within(tail, |k| {
        body(k, &[(-7.0, 0.16, 0.55), (-5.0, 0.55, 0.36), (-2.5, 1.02, 0.12), (0.0, 1.28, 0.0)], [false, true], 2);
        blade(k, v3(-4.9, 0.8, 0.0), 2.3, v3(-6.1, 3.4, 0.0), 1.2, 0.09, false, 3);
        for s in [-1.0f32, 1.0] {
            blade(k, v3(-5.0, 0.42, 0.2 * s), 1.9, v3(-5.6, 0.5, 3.6 * s), 1.0, 0.10, false, 4 + s as i32);
        }
    });
    // the end of the other wing lies where it fell
    k.within(Affine3A::from_rotation_translation(Quat::from_rotation_y(0.9), v3(1.5, 0.12, -10.5)), |k| blade(k, v3(0.0, 0.0, 0.0), 2.6, v3(-0.5, 0.25, -6.0), 1.5, 0.15, true, 6));
}

/// Ring of stones around a well with a beam to draw water.
pub fn well(k: &mut Kit) {
    k.paint(Mat::Concrete, CUT);
    k.lathe(Vec3::ZERO, Vec3::Y, &[(1.25, -0.4), (1.25, 0.72), (1.18, 0.80), (0.86, 0.80), (0.80, 0.72), (0.80, 0.10), (0.0, 0.10)], 18);
    k.paint(Mat::Wood, WOOD);
    for s in [-1.0f32, 1.0] {
        k.cone(v3(0.0, -0.3, s * 1.45), v3(0.0, 2.5, s * 1.2), 0.09, 0.07, 7, true);
    }
    k.cone(v3(0.0, 2.3, -1.5), v3(0.0, 2.3, 1.5), 0.07, 0.07, 7, true);
    k.fine(1, |k| {
        k.paint(Mat::Plank, REED);
        k.cone(v3(0.0, 0.75, 0.1), v3(0.0, 2.3, 0.1), 0.012, 0.012, 4, false);
    });
}
