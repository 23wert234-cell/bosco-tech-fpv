//! Machines, belts, wagons, props and plants for maps of the modern look.
use super::kit::*;
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use std::f32::consts::FRAC_PI_4;
use std::sync::Arc;

pub const YELLOW: [f32; 3] = [0.86, 0.60, 0.10];
const STEEL: [f32; 3] = [0.50, 0.52, 0.52];
const DARK: [f32; 3] = [0.13, 0.13, 0.14];

/// 0..1, the same for the same numbers.
pub fn dice(a: i32, b: i32) -> f32 {
    places::hash3(a, b, 977)
}

type Ground<'a> = &'a dyn Fn(f32, f32) -> f32;

// ---- belts ----

/// Conveyor from a to b (middle of the belt). `hood`: a round cover; `load`:
/// stone on it.
pub fn belt(k: &mut Kit, a: Vec3, b: Vec3, w: f32, col: [f32; 3], hood: bool, load: bool) {
    let (f, l) = Kit::frame(a, b);
    k.foot = -999.0;
    k.within(f, |k| {
        let s = w * 0.5 + 0.16;
        // side girders with a lattice between chords
        k.paint(Mat::Metal, col);
        for x in [-s, s] {
            k.girder(v3(x, 0.0, -0.12), v3(x, l, -0.12), 0.09, 0.16);
            k.girder(v3(x, 0.0, -0.82), v3(x, l, -0.82), 0.09, 0.12);
            let n = (l / 1.5).ceil() as usize;
            for i in 0..=n {
                let y = (0.05 + (l - 0.1) * i as f32 / n as f32).min(l - 0.05);
                k.bar(v3(x, y, -0.76), v3(x, y, -0.2), 0.05, 0.05);
                if i < n {
                    let e = (y + l / n as f32).min(l - 0.05);
                    let (p, q) = if i % 2 == 0 { (-0.76, -0.2) } else { (-0.2, -0.76) };
                    k.fine(1, |k| k.bar(v3(x, y, p), v3(x, e, q), 0.035, 0.035));
                }
            }
        }
        let n = (l / 1.5).ceil() as usize;
        for i in 0..=n {
            let y = 0.05 + (l - 0.1) * i as f32 / n as f32;
            k.fine(1, |k| k.bar(v3(-s, y, -0.8), v3(s, y, -0.8), 0.05, 0.05));
        }
        // rollers in threes, the belt lies in them like a trough
        k.fine(1, |k| {
            k.paint(Mat::Metal, [0.35, 0.36, 0.37]);
            let n = (l / 1.2) as usize;
            for i in 0..n {
                let y = 0.6 + i as f32 * 1.2;
                let c = w * 0.17;
                k.cone(v3(-c, y, -0.045), v3(c, y, -0.045), 0.045, 0.045, 7, true);
                k.cone(v3(-c - 0.02, y, -0.04), v3(-w * 0.47, y, 0.13), 0.045, 0.045, 7, true);
                k.cone(v3(c + 0.02, y, -0.04), v3(w * 0.47, y, 0.13), 0.045, 0.045, 7, true);
                if i % 2 == 0 {
                    k.cone(v3(-w * 0.5, y, -0.62), v3(w * 0.5, y, -0.62), 0.05, 0.05, 7, true);
                }
            }
        });
        k.paint(Mat::Rubber, [0.17, 0.17, 0.175]);
        let ring = [(-w * 0.5, 0.19), (-w * 0.18, 0.012), (w * 0.18, 0.012), (w * 0.5, 0.19)];
        for r in ring.windows(2) {
            let (p, q) = (r[0], r[1]);
            k.quad([v3(p.0, 0.0, p.1), v3(q.0, 0.0, q.1), v3(q.0, l, q.1), v3(p.0, l, p.1)]);
            k.quad([v3(q.0, 0.0, q.1 - 0.012), v3(p.0, 0.0, p.1 - 0.012), v3(p.0, l, p.1 - 0.012), v3(q.0, l, q.1 - 0.012)]);
        }
        k.quad([v3(w * 0.46, 0.0, -0.57), v3(-w * 0.46, 0.0, -0.57), v3(-w * 0.46, l, -0.57), v3(w * 0.46, l, -0.57)]);
        k.quad([v3(-w * 0.46, 0.0, -0.558), v3(w * 0.46, 0.0, -0.558), v3(w * 0.46, l, -0.558), v3(-w * 0.46, l, -0.558)]);
        // end drums
        k.paint(Mat::Rubber, [0.2, 0.2, 0.2]);
        for y in [0.0, l] {
            k.tube(v3(-w * 0.5, y, -0.28), v3(w * 0.5, y, -0.28), 0.285, 16);
        }
        if load {
            // (only a skin; the belt under it is what one hits)
            let solid = std::mem::replace(&mut k.solid, false);
            k.paint(Mat::Gravel, [0.80, 0.80, 0.80]);
            let n = (l / 0.8) as usize;
            let top = |i: usize| 0.17 + 0.05 * dice(i as i32, 3);
            for i in 0..n {
                let (y, e) = (l * i as f32 / n as f32, l * (i + 1) as f32 / n as f32);
                let (h, g) = (top(i), top(i + 1));
                for s in [-1.0f32, 1.0] {
                    let q = [v3(s * w * 0.36, y, 0.112), v3(s * w * 0.36, e, 0.112), v3(0.0, e, g), v3(0.0, y, h)];
                    k.quad(if s > 0.0 { q } else { [q[3], q[2], q[1], q[0]] });
                }
            }
            k.solid = solid;
        }
        if hood {
            k.paint(Mat::Sheet, [0.62, 0.64, 0.63]);
            let arc: Vec<(Vec3, Vec3)> = (0..=8).map(|i| {
                let (d, c) = (std::f32::consts::PI * i as f32 / 8.0).sin_cos();
                (v3(c * s, 0.0, 0.28 + d * 0.62), v3(c * 0.62, 0.0, d * s).normalize())
            }).collect();
            for x in [-s, s] {
                let q = [v3(x, 0.0, -0.04), v3(x, l, -0.04), v3(x, l, 0.28), v3(x, 0.0, 0.28)];
                k.quad(if x > 0.0 { q } else { [q[1], q[0], q[3], q[2]] });
                k.quad(if x > 0.0 { [q[1], q[0], q[3], q[2]] } else { q });
            }
            for w in arc.windows(2) {
                let ((p, a), (q, b)) = (w[0], w[1]);
                let y = Vec3::Y * l;
                k.sheet([p, p + y, q + y, q], [a, a, b, b]);
                k.sheet([p + y, p, q, q + y], [-a, -a, -b, -b]);
            }
            k.paint(Mat::Metal, [0.44, 0.46, 0.46]);
            for i in 0..=(l / 3.0) as usize {
                let y = (0.05 + i as f32 * 3.0).min(l - 0.05);
                for w in arc.windows(2) {
                    k.fine(1, |k| k.bar(w[0].0 * 1.01 + v3(0.0, y, 0.0), w[1].0 * 1.01 + v3(0.0, y, 0.0), 0.06, 0.03));
                }
            }
        }
        // drive at the upper end
        k.paint(Mat::Metal, [0.16, 0.32, 0.46]);
        if b.y > a.y {
            k.block(v3(s + 0.06, l - 1.0, -0.62), v3(s + 0.46, l - 0.3, -0.14), 0.03);
            k.tube(v3(s + 0.26, l - 1.75, -0.38), v3(s + 0.26, l - 1.0, -0.38), 0.17, 12);
        }
    });
}

/// Walkway beside a belt, on the side of x > 0 or < 0.
pub fn walk(k: &mut Kit, a: Vec3, b: Vec3, side: f32) {
    let (f, _) = Kit::frame(a, b);
    let x = f.transform_vector3(Vec3::X) * side.signum();
    let up = f.transform_vector3(Vec3::Z);
    let (i, o) = (side.abs(), side.abs() + 0.8);
    k.paint(Mat::Metal, [0.42, 0.44, 0.44]);
    k.wear = 0.5;
    let mid = x * ((i + o) * 0.5) - up * 0.5;
    k.bar(a + mid, b + mid, 0.8, 0.045);
    k.girder(a + x * (o - 0.04) - up * 0.62, b + x * (o - 0.04) - up * 0.62, 0.07, 0.18);
    let n = ((b - a).length() / 3.0).ceil() as usize;
    for j in 0..=n {
        let p = a.lerp(b, (j as f32 / n as f32).clamp(0.01, 0.99)) - up * 0.66;
        k.bar(p + x * (i - 0.12), p + x * (o - 0.02), 0.06, 0.08);
    }
    let s = x * (o - 0.03) - up * 0.47;
    k.rail(&[a + s, b + s]);
}

/// Legs below a belt at `p` (under side of its girders) that runs along `d`.
pub fn trestle(k: &mut Kit, p: Vec3, d: Vec3, w: f32, deep: f32, g: Ground, col: [f32; 3]) {
    let d = v3(d.x, 0.0, d.z).normalize();
    let x = d.cross(Vec3::Y);
    let foot = |s: f32, e: f32| {
        let spread = 1.0 + (p.y - g(p.x, p.z)) * 0.035;
        let q = p + x * (s * w * 0.5 * spread) + d * (e * deep * 0.5 * spread);
        v3(q.x, g(q.x, q.z) + 0.25, q.z)
    };
    let head = |s: f32, e: f32| p + x * (s * w * 0.5) + d * (e * deep * 0.5);
    let ends: &[f32] = if deep > 0.1 { &[-1.0, 1.0] } else { &[0.0] };
    k.foot = g(p.x, p.z);
    for &e in ends {
        for s in [-1.0, 1.0] {
            let (f, h) = (foot(s, e), head(s, e) - Vec3::Y * 0.2);
            k.paint(Mat::Metal, col);
            k.girder(f, h, 0.2, 0.2);
            k.block(f - v3(0.19, 0.0, 0.19), f + v3(0.19, 0.025, 0.19), 0.004);
            k.fine(2, |k| for c in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                k.tube(f + v3(c.0 * 0.145, 0.02, c.1 * 0.145), f + v3(c.0 * 0.145, 0.075, c.1 * 0.145), 0.018, 6);
            });
            k.paint(Mat::Concrete, [0.62, 0.61, 0.58]);
            k.block(f - v3(0.36, 0.7, 0.36), f + v3(0.36, 0.0, 0.36), 0.03);
        }
        k.paint(Mat::Metal, col);
        k.girder(head(-1.0, e) - x * 0.2 - Vec3::Y * 0.1, head(1.0, e) + x * 0.2 - Vec3::Y * 0.1, 0.2, 0.2);
    }
    // stiff in both directions
    let tall = p.y - g(p.x, p.z);
    let n = (tall / 3.6).ceil().max(1.0) as usize;
    let mut faces: Vec<[(f32, f32); 2]> = ends.iter().map(|&e| [(-1.0, e), (1.0, e)]).collect();
    if ends.len() > 1 {
        faces.extend([[(-1.0, -1.0), (-1.0, 1.0)], [(1.0, -1.0), (1.0, 1.0)]]);
    }
    k.paint(Mat::Metal, col);
    for [a, b] in faces {
        let at = |q: (f32, f32), t: f32| foot(q.0, q.1).lerp(head(q.0, q.1) - Vec3::Y * 0.2, t);
        for i in 0..n {
            let (t0, t1) = ((i as f32 + 0.06) / n as f32, (i as f32 + 0.94) / n as f32);
            k.bar(at(a, t0), at(b, t1), 0.07, 0.07);
            k.bar(at(b, t0), at(a, t1), 0.07, 0.07);
            if i > 0 {
                k.bar(at(a, i as f32 / n as f32), at(b, i as f32 / n as f32), 0.1, 0.1);
            }
        }
    }
}

// ---- machines: x is forward, y up, the middle between the wheels at 0 ----

/// Wheel around z at c.
fn wheel(k: &mut Kit, c: Vec3, r: f32, w: f32, rim: [f32; 3], lugs: bool) {
    let s = if c.z >= 0.0 { 1.0 } else { -1.0 };
    let (h, q) = (w * 0.5, r * 0.56);
    k.paint(Mat::Rubber, [0.19, 0.185, 0.18]);
    k.lathe(c - Vec3::Z * h * s, Vec3::Z * s, &[(q, 0.03), (r * 0.72, 0.0), (r * 0.9, w * 0.03), (r * 0.975, w * 0.12), (r * 0.985, h), (r * 0.975, w * 0.88), (r * 0.9, w * 0.97), (r * 0.72, w), (q, w - 0.03)], 20);
    if lugs {
        let n = (r * 18.0) as usize;
        k.fine(1, |k| for i in 0..n {
            for e in [-1.0f32, 1.0] {
                let a = (i as f32 + if e > 0.0 { 0.5 } else { 0.0 }) / n as f32 * std::f32::consts::TAU;
                let f = Affine3A::from_translation(c) * Affine3A::from_rotation_z(a);
                k.within(f, |k| k.block(v3(r * 0.955, -0.055, if e > 0.0 { 0.02 } else { -h * 0.96 }), v3(r * 1.0, 0.055, if e > 0.0 { h * 0.96 } else { -0.02 }), 0.0));
            }
        });
    }
    k.paint(Mat::Metal, rim);
    k.wear = 0.42;
    k.lathe(c - Vec3::Z * h * s, Vec3::Z * s, &[(q, 0.03), (q * 0.94, w * 0.12), (q * 0.93, w * 0.62), (q * 0.55, w * 0.60), (q * 0.42, w * 0.72), (q * 0.38, w * 0.85), (0.0, w * 0.86)], 16);
    k.lathe(c + Vec3::Z * h * s, -Vec3::Z * s, &[(q, 0.03), (q * 0.93, w * 0.12), (q * 0.93, w * 0.3)], 14);
    k.fine(2, |k| for i in 0..if lugs { 10 } else { 0 } {
        let (d, e) = (i as f32 / 10.0 * std::f32::consts::TAU).sin_cos();
        let p = c + v3(e * q * 0.48, d * q * 0.48, (w * 0.665 - h) * s);
        k.tube(p, p + Vec3::Z * 0.04 * s, 0.018, 6);
    });
}

/// Lamp looking along x.
fn lamp(k: &mut Kit, p: Vec3, r: f32, d: f32, col: [f32; 3]) {
    k.fine(2, |k| {
        k.paint(Mat::Metal, DARK);
        k.cone(p, p + Vec3::X * d, r * 1.15, r * 1.15, 10, false);
        k.paint(Mat::Glass, col);
        k.disc(p + Vec3::X * d * 0.9, Vec3::X * d.signum(), r, 10);
    });
}

/// Cabin with panes between posts: section in x and y, half its width.
fn cabin(k: &mut Kit, lo: Vec3, hi: Vec3, belt: f32, lean: f32, col: [f32; 3]) {
    let post = 0.075;
    let y = belt;
    k.paint(Mat::Metal, col);
    k.wear = 0.3;
    k.block(lo, v3(hi.x, y, hi.z), 0.04);
    // glass, a little inside
    let e = 0.035;
    let t = hi.y - 0.1;
    k.paint(Mat::Glass, [0.5, 0.5, 0.3]);
    let (a, b) = ((lo.x + e, hi.x - e), (lo.x + e, hi.x - e - lean));
    for s in [-1.0f32, 1.0] {
        let z = if s > 0.0 { hi.z - e } else { lo.z + e };
        let q = [v3(a.0, y, z), v3(a.1, y, z), v3(b.1, t, z), v3(b.0, t, z)];
        k.quad(if s > 0.0 { q } else { [q[1], q[0], q[3], q[2]] });
    }
    k.quad([v3(a.1, y, hi.z - e), v3(a.1, y, lo.z + e), v3(b.1, t, lo.z + e), v3(b.1, t, hi.z - e)]);
    k.quad([v3(a.0, y, lo.z + e), v3(a.0, y, hi.z - e), v3(b.0, t, hi.z - e), v3(b.0, t, lo.z + e)]);
    k.paint(Mat::Metal, DARK);
    for z in [lo.z + post * 0.5, hi.z - post * 0.5] {
        k.bar(v3(lo.x + post * 0.5, y - 0.02, z), v3(lo.x + post * 0.5, t, z), post, post);
        k.bar(v3(hi.x - post * 0.5, y - 0.02, z), v3(hi.x - post * 0.5 - lean, t, z), post, post);
        let m = lo.x + (hi.x - lo.x) * 0.42;
        k.bar(v3(m, y - 0.02, z), v3(m, t, z), post, post);
    }
    k.paint(Mat::Metal, col);
    k.block(v3(lo.x - 0.06, t - 0.01, lo.z - 0.05), v3(hi.x - lean + 0.16, hi.y + 0.03, hi.z + 0.05), 0.05);
    // a mirror each side, wipers, a beacon
    k.fine(2, |k| {
        k.paint(Mat::Metal, DARK);
        k.bar(v3(hi.x - 0.35, y + 0.12, lo.z + 0.45), v3(hi.x - 0.1, t - 0.2, lo.z + 0.6), 0.02, 0.02);
        k.paint(Mat::Metal, [0.95, 0.45, 0.05]);
        k.lathe(v3(lo.x + 0.25, hi.y + 0.03, hi.z - 0.3), Vec3::Y, &[(0.07, 0.0), (0.07, 0.1), (0.04, 0.15), (0.0, 0.16)], 10);
    });
    k.fine(1, |k| for s in [-1.0f32, 1.0] {
        let z = if s > 0.0 { hi.z } else { lo.z };
        k.paint(Mat::Metal, DARK);
        k.bar(v3(hi.x - 0.1, t - 0.25, z), v3(hi.x + 0.22, t - 0.3, z + s * 0.22), 0.025, 0.025);
        k.block(v3(hi.x + 0.19, t - 0.72, z + s * 0.22 - 0.1), v3(hi.x + 0.25, t - 0.26, z + s * 0.22 + 0.1), 0.02);
    });
}

/// A skin over rings of points with soft edges; `of` gives each patch its
/// material and colour (none: a hole). The rings run anticlockwise as seen
/// from where the next ring lies.
pub fn hull(k: &mut Kit, rings: &[Vec<Vec3>], closed: bool, of: impl Fn(usize, usize) -> Option<(Mat, [f32; 3])>) {
    let n = rings[0].len();
    let m = rings.len();
    let face = |i: usize, j: usize| {
        let q = [rings[i][j], rings[i][(j + 1) % n], rings[i + 1][(j + 1) % n], rings[i + 1][j]];
        (q, (q[2] - q[0]).cross(q[3] - q[1]).normalize_or_zero())
    };
    let cols = if closed { n } else { n - 1 };
    // corners take the mean of the faces around them that look nearly the same way
    let soft = |i: usize, j: usize, own: Vec3| {
        let mut sum = Vec3::ZERO;
        for a in [i.wrapping_sub(1), i] {
            for b in [(j + n - 1) % n, j % n] {
                if a < m - 1 && b < cols {
                    let f = face(a, b).1;
                    if f.dot(own) > 0.62 {
                        sum += f;
                    }
                }
            }
        }
        sum.normalize_or_zero()
    };
    let grain = std::mem::replace(&mut k.grain, 1000.0);
    for i in 0..m - 1 {
        for j in 0..cols {
            let Some((mat, col)) = of(i, j) else { continue };
            let (q, own) = face(i, j);
            if own == Vec3::ZERO {
                continue;
            }
            k.paint(mat, col);
            k.sheet(q, [soft(i, j, own), soft(i, j + 1, own), soft(i + 1, j + 1, own), soft(i + 1, j, own)]);
        }
    }
    k.grain = grain;
}

/// A level ring with round corners, anticlockwise from above, beginning at the
/// front right: 3 points for each corner, and one in the middle of each side.
fn round(y: f32, x0: f32, x1: f32, w: f32, r: f32) -> Vec<Vec3> {
    let c = |x: f32, z: f32, a: f32| (0..3).map(move |i| { let (s, c) = (a + i as f32 * FRAC_PI_4).sin_cos(); v3(x + c * r, y, z - s * r) });
    // front: from z = w to -w is anticlockwise seen from above
    let m = (x0 + x1) * 0.5;
    let mut p: Vec<Vec3> = Vec::new();
    p.extend(c(x1 - r, r - w, 0.0));
    p.push(v3(m, y, -w));
    p.extend(c(x0 + r, r - w, FRAC_PI_4 * 2.0));
    p.extend(c(x0 + r, w - r, FRAC_PI_4 * 4.0));
    p.push(v3(m, y, w));
    p.extend(c(x1 - r, w - r, FRAC_PI_4 * 6.0));
    p
}

/// Cab of a lorry over its front axle: floor at `y`, front at `x`, bare metal
/// below the panes, dark posts.
fn cab(k: &mut Kit, x: f32, y: f32, col: [f32; 3]) {
    let b = x - 1.95;
    let w = 1.23;
    let rings = [round(y - 0.02, b, x - 0.06, w - 0.03, 0.12), round(y + 0.06, b, x, w, 0.16), round(y + 0.86, b, x + 0.02, w, 0.2), round(y + 0.93, b, x + 0.01, w - 0.01, 0.2), round(y + 1.78, b, x - 0.2, w - 0.07, 0.22), round(y + 1.86, b, x - 0.24, w - 0.08, 0.22), round(y + 2.02, b + 0.08, x - 0.42, w - 0.16, 0.3), round(y + 2.06, b + 0.4, x - 0.75, w - 0.5, 0.2)];
    k.wear = 0.16;
    // patches of a ring: 0 1 corner, 2 3 side, 4 5 corner, 6 back, 7 8, 9 10 side, 11 12 corner, 13 front
    hull(k, &rings, true, |i, j| {
        Some(match (i, j) {
            (3, 13) => (Mat::Glass, [0.5, 0.5, 0.2]),
            (3, 2 | 10) => (Mat::Glass, [0.5, 0.5, 0.2]),
            (3, 0 | 1 | 11 | 12) => (Mat::Metal, DARK),
            _ => (Mat::Metal, col),
        })
    });
    let top = rings[7].clone();
    k.paint(Mat::Metal, col);
    let i: Vec<u32> = top.iter().map(|p| k.vert(*p, Vec3::Y)).collect();
    for j in 1..i.len() - 1 {
        k.tri([i[0], i[j], i[j + 1]]);
    }
    k.paint(Mat::Metal, DARK);
    let i: Vec<u32> = rings[0].iter().map(|p| k.vert(*p, -Vec3::Y)).collect();
    for j in 1..i.len() - 1 {
        k.tri([i[0], i[j + 1], i[j]]);
    }
    // bumper with a step in it, lamps set into its ends
    k.paint(Mat::Metal, [0.17, 0.17, 0.18]);
    k.wear = 0.2;
    let bump = [round(y - 0.62, x - 0.62, x + 0.02, w - 0.02, 0.14), round(y - 0.56, x - 0.62, x + 0.09, w + 0.01, 0.2), round(y - 0.1, x - 0.62, x + 0.1, w + 0.01, 0.2), round(y - 0.03, x - 0.62, x + 0.04, w - 0.03, 0.18)];
    hull(k, &bump, true, |i, j| Some((Mat::Metal, if i == 1 && j == 13 { [0.22, 0.22, 0.23] } else if i == 1 { col } else { [0.17, 0.17, 0.18] })));
    k.quad([bump[3][0].with_z(w - 0.1), bump[3][0].with_z(0.1 - w), v3(x - 0.6, y - 0.03, 0.1 - w), v3(x - 0.6, y - 0.03, w - 0.1)]);
    k.quad([v3(x - 0.6, y - 0.62, w - 0.1), v3(x - 0.6, y - 0.62, 0.1 - w), bump[0][0].with_z(0.1 - w), bump[0][0].with_z(w - 0.1)]);
    // grille
    k.paint(Mat::Metal, [0.09, 0.09, 0.10]);
    k.block(v3(x - 0.02, y + 0.12, -0.78), v3(x + 0.035, y + 0.62, 0.78), 0.02);
    k.fine(1, |k| {
        k.paint(Mat::Metal, [0.30, 0.31, 0.32]);
        for i in 0..4 {
            k.block(v3(x + 0.03, y + 0.18 + i as f32 * 0.115, -0.74), v3(x + 0.06, y + 0.215 + i as f32 * 0.115, 0.74), 0.008);
        }
        // wipers
        k.paint(Mat::Metal, DARK);
        for z in [-0.55f32, 0.2] {
            k.bar(v3(x + 0.03, y + 0.94, z), v3(x - 0.055, y + 1.36, z + 0.5), 0.015, 0.025);
        }
        // plate
        k.paint(Mat::Metal, [0.80, 0.80, 0.78]);
        k.block(v3(x + 0.1, y - 0.42, -0.26), v3(x + 0.112, y - 0.3, 0.26), 0.0);
        k.paint(Mat::Metal, [0.95, 0.45, 0.05]);
        k.lathe(v3(x - 1.2, y + 2.05, 0.35), Vec3::Y, &[(0.07, 0.0), (0.07, 0.1), (0.04, 0.15), (0.0, 0.16)], 10);
    });
    // sun shield
    k.paint(Mat::Metal, DARK);
    k.wear = 0.1;
    k.slab(&[(x - 0.2, y + 1.80), (x + 0.02, y + 1.68), (x + 0.03, y + 1.70), (x - 0.2, y + 1.84)], -1.0, 1.0);
    for s in [-1.0f32, 1.0] {
        let z = s * (w + 0.002);
        // lamps
        k.paint(Mat::Metal, [0.10, 0.10, 0.11]);
        k.block(v3(x + 0.02, y - 0.38, (s * 0.96) - 0.17), v3(x + 0.108, y - 0.14, (s * 0.96) + 0.17), 0.02);
        k.paint(Mat::Glass, [1.0, 1.0, 0.9]);
        k.quad([v3(x + 0.112, y - 0.36, s * 0.96 + 0.14), v3(x + 0.112, y - 0.36, s * 0.96 - 0.14), v3(x + 0.112, y - 0.16, s * 0.96 - 0.14), v3(x + 0.112, y - 0.16, s * 0.96 + 0.14)]);
        // steps under the door
        k.paint(Mat::Metal, DARK);
        for (i, h) in [y - 0.56, y - 0.24].into_iter().enumerate() {
            k.block(v3(x - 0.62 - 0.52, h, z.min(z - s * 0.28)), v3(x - 0.64, h + 0.05, z.max(z - s * 0.28)), 0.01);
            let _ = i;
        }
        // mirrors: a tall one and a wide one on a bent arm
        k.pipe(&[v3(x - 0.18, y + 1.76, s * (w - 0.06)), v3(x + 0.02, y + 1.74, s * (w + 0.24)), v3(x + 0.02, y + 0.86, s * (w + 0.24)), v3(x - 0.06, y + 0.8, s * (w - 0.01))], 0.016, 6);
        k.block(v3(x - 0.03, y + 1.12, s * (w + 0.24) - 0.12), v3(x + 0.07, y + 1.66, s * (w + 0.24) + 0.12), 0.035);
        k.block(v3(x - 0.03, y + 0.88, s * (w + 0.24) - 0.11), v3(x + 0.06, y + 1.08, s * (w + 0.24) + 0.11), 0.03);
        k.fine(1, |k| {
            // door: gap, handle, a stripe of glass seal
            k.paint(Mat::Metal, [0.07; 3]);
            for (a, b) in [((x - 1.2, y + 0.08), (x - 1.188, y + 1.76)), ((x - 0.33, y + 0.08), (x - 0.318, y + 0.9)), ((x - 1.2, y + 0.08), (x - 0.32, y + 0.092))] {
                k.block(v3(a.0, a.1, z.min(z + s * 0.004)), v3(b.0, b.1, z.max(z + s * 0.004)), 0.0);
            }
            k.block(v3(x - 1.14, y + 0.72, z.min(z + s * 0.035)), v3(x - 0.94, y + 0.765, z.max(z + s * 0.035)), 0.012);
            k.paint(Mat::Metal, [0.8, 0.45, 0.1]);
            k.block(v3(x - 0.2, y + 0.5, z.min(z + s * 0.02)), v3(x - 0.06, y + 0.56, z.max(z + s * 0.02)), 0.006);
        });
    }
}

/// Parked car, 4.3 m; kind 0 short, 1 long, 2 van. Further off only its shape.
pub fn car(k: &mut Kit, col: [f32; 3], kind: u8) {
    // along the car: x, lower edge of the panes, roof, half widths there
    let s: &[(f32, f32, f32, f32, f32)] = match kind {
        0 => &[(-2.0, 0.66, 0.70, 0.72, 0.60), (-1.95, 0.90, 0.98, 0.80, 0.68), (-1.55, 0.95, 1.40, 0.86, 0.62), (-0.7, 0.93, 1.49, 0.89, 0.64), (0.25, 0.92, 1.45, 0.89, 0.63), (1.08, 0.90, 0.99, 0.87, 0.72), (1.72, 0.80, 0.87, 0.84, 0.66), (2.0, 0.60, 0.65, 0.72, 0.58)],
        1 => &[(-2.3, 0.70, 0.74, 0.72, 0.60), (-2.22, 0.92, 0.98, 0.82, 0.70), (-1.75, 0.94, 1.04, 0.86, 0.70), (-1.05, 0.93, 1.38, 0.89, 0.62), (-0.2, 0.92, 1.44, 0.90, 0.64), (0.45, 0.92, 1.39, 0.90, 0.62), (1.25, 0.89, 0.97, 0.88, 0.72), (1.95, 0.79, 0.85, 0.84, 0.66), (2.25, 0.58, 0.63, 0.72, 0.58)],
        _ => &[(-2.7, 0.60, 0.66, 0.90, 0.84), (-2.66, 1.15, 2.00, 0.96, 0.84), (-1.0, 1.15, 2.08, 0.98, 0.86), (0.75, 1.15, 2.05, 0.98, 0.85), (1.05, 1.13, 1.94, 0.97, 0.80), (1.80, 1.08, 1.20, 0.95, 0.80), (2.40, 0.88, 0.96, 0.90, 0.72), (2.62, 0.60, 0.66, 0.78, 0.62)],
    };
    // panes from which piece to which
    let (a, b) = if kind == 2 { (3, 4) } else { (1, s.len() - 4) };
    let grain = std::mem::replace(&mut k.grain, 1000.0);
    let end = s[s.len() - 1].0;
    const TRIM: [f32; 3] = [0.07, 0.07, 0.075];
    // between two of these cuts lies another on a round line
    let cut = |i: usize| {
        let of = |c: &(f32, f32, f32, f32, f32)| [c.0, c.1, c.2, c.3, c.4];
        let (p, q) = (of(&s[i / 2]), of(&s[(i / 2 + 1).min(s.len() - 1)]));
        if i.is_multiple_of(2) {
            return p;
        }
        let (o, r) = (of(&s[(i / 2).saturating_sub(1)]), of(&s[(i / 2 + 2).min(s.len() - 1)]));
        std::array::from_fn(|n| if n == 0 { (p[0] + q[0]) * 0.5 } else { (9.0 * (p[n] + q[n]) - o[n] - r[n]) / 16.0 })
    };
    for far in [false, true] {
        (k.lod, k.plain, k.solid) = if far { (8, true, true) } else { (7, false, false) };
        k.wear = 0.03;
        let rings: Vec<Vec<Vec3>> = (0..2 * s.len() - 1).step_by(1 + far as usize).map(|i| {
            let [x, y, t, w, r] = cut(i);
            // from the lower left over the roof to the lower right
            let half = |s: f32| [v3(x, 0.21, s * w * 0.90), v3(x, 0.36, s * (w + 0.005)), v3(x, 0.55f32.min(y - 0.05), s * (w + 0.03)), v3(x, y - 0.05, s * (w + 0.012)), v3(x, y, s * w * 0.965), v3(x, t - 0.045, s * r), v3(x, t + 0.03, s * r * 0.62)];
            let mut p: Vec<Vec3> = half(-1.0).to_vec();
            p.extend(half(1.0).into_iter().rev());
            p
        }).collect();
        let rings: Vec<Vec<Vec3>> = if far { rings.into_iter().map(|r| [0, 4, 5, 8, 9, 13].map(|i| r[i]).to_vec()).collect() } else { rings };
        let n = rings[0].len();
        hull(k, &rings, false, |i, j| {
            let i = if far { i } else { i / 2 };
            let side = if far { j == 1 || j == 3 } else { j == 4 || j == 8 };
            let roof = if far { j == 2 } else { (5..=7).contains(&j) };
            let screen = i == b || i == a && kind != 2;
            let glass = side && (a..=b).contains(&i) || roof && screen;
            Some(if glass { (Mat::Glass, [0.4, 0.5, 0.2]) } else if !far && (j == 0 || j == 12) { (Mat::Rubber, TRIM) } else { (Mat::Metal, col) })
        });
        // front, back and floor
        k.paint(Mat::Metal, col);
        for (r, n0) in [(&rings[0], -Vec3::X), (&rings[rings.len() - 1], Vec3::X)] {
            let i: Vec<u32> = r.iter().map(|p| k.vert(*p, n0)).collect();
            for j in 1..n as u32 - 1 {
                let j = j as usize;
                k.tri(if n0.x > 0.0 { [i[0], i[j], i[j + 1]] } else { [i[0], i[j + 1], i[j]] });
            }
        }
        k.paint(Mat::Metal, DARK);
        for w in rings.windows(2) {
            k.quad([w[0][n - 1], w[0][0], w[1][0], w[1][n - 1]]);
        }
    }
    (k.lod, k.plain, k.solid) = (7, false, false);
    // a flat piece on the front (1) or the back (-1): height, side, half sizes
    let flat = |k: &mut Kit, f: f32, y: f32, z: f32, h: f32, w: f32, off: f32| {
        let x = if f > 0.0 { end + off } else { s[0].0 - off };
        k.quad([v3(x, y - h, z + f * w), v3(x, y - h, z - f * w), v3(x, y + h, z - f * w), v3(x, y + h, z + f * w)]);
    };
    let (front, back) = (s[s.len() - 1], s[0]);
    // lower bumper, grille, plates
    k.paint(Mat::Rubber, TRIM);
    flat(k, 1.0, 0.29, 0.0, 0.075, front.3 * 0.86, 0.010);
    flat(k, -1.0, 0.29, 0.0, 0.075, back.3 * 0.86, 0.010);
    flat(k, 1.0, front.1 - 0.075, 0.0, 0.045, front.3 * 0.44, 0.012);
    k.paint(Mat::Metal, [0.80, 0.80, 0.78]);
    flat(k, 1.0, 0.41, 0.0, 0.05, 0.22, 0.014);
    flat(k, -1.0, 0.49, 0.0, 0.05, 0.22, 0.014);
    for z in [-1.0f32, 1.0] {
        k.paint(Mat::Glass, [1.0, 1.0, 0.2]);
        flat(k, 1.0, front.1 - 0.07, z * front.3 * 0.71, 0.052, front.3 * 0.21, 0.016);
        k.paint(Mat::Metal, [0.42, 0.03, 0.03]);
        flat(k, -1.0, back.1 - 0.10, z * back.3 * 0.79, 0.08, back.3 * 0.15, 0.016);
        // posts between the panes, mirrors
        k.paint(Mat::Rubber, TRIM);
        if kind != 2 {
            let i = s.len() - 5;
            let (p, q) = (s[i], s[i + 1]);
            for t in [0.10f32, 0.92] {
                let at = |u: f32, up: bool| {
                    let m = |a: f32, b: f32| a + (b - a) * u;
                    if up { v3(m(p.0, q.0), m(p.2, q.2) - 0.05, z * (m(p.4, q.4) + 0.016)) } else { v3(m(p.0, q.0), m(p.1, q.1), z * (m(p.3, q.3) * 0.965 + 0.016)) }
                };
                let e = 0.045;
                let q = [at(t - e, false), at(t + e, false), at(t + e, true), at(t - e, true)];
                k.quad(if z > 0.0 { q } else { [q[1], q[0], q[3], q[2]] });
            }
        }
        k.paint(Mat::Metal, col);
        let m = s[s.len() - 3];
        k.block(v3(m.0 - 0.30, m.1 + 0.03, z * (m.3 + 0.08) - 0.09), v3(m.0 - 0.16, m.1 + 0.15, z * (m.3 + 0.08) + 0.09), 0.03);
    }
    k.lod = 0;
    let r = if kind == 2 { 0.35 } else { 0.32 };
    let l = if kind == 2 { [-1.75, 1.75] } else { [s[0].0 + 0.75, end - 0.72] };
    for x in l {
        for z in [-1.0f32, 1.0] {
            let i = s.iter().rposition(|p| p.0 <= x).unwrap_or(0);
            let t = (x - s[i].0) / (s[i + 1].0 - s[i].0);
            let c = v3(x, r, z * (s[i].3 + (s[i + 1].3 - s[i].3) * t - 0.178));
            k.lod = 7;
            // the arch over it
            k.paint(Mat::Rubber, [0.03, 0.03, 0.03]);
            k.lathe(c + Vec3::Y * 0.02, Vec3::Z * z, &[(r + 0.055, 0.10), (r + 0.05, 0.207), (0.0, 0.208)], 16);
            k.paint(Mat::Rubber, [0.09, 0.09, 0.09]);
            k.lathe(c, Vec3::Z * z, &[(r, 0.09), (r, 0.215), (r * 0.72, 0.228)], 14);
            k.paint(Mat::Metal, [0.42, 0.43, 0.44]);
            k.lathe(c, Vec3::Z * z, &[(r * 0.72, 0.227), (r * 0.62, 0.213), (r * 0.2, 0.217), (0.0, 0.222)], 10);
            (k.lod, k.plain) = (8, true);
            k.paint(Mat::Rubber, [0.09, 0.09, 0.09]);
            k.lathe(c, Vec3::Z * z, &[(r, 0.08), (r, 0.2), (0.0, 0.2)], 5);
            k.plain = false;
        }
    }
    k.lod = 0;
    k.grain = grain;
}

/// A broken stone about `1` across: a box with its corners struck off.
pub fn rock(k: &mut Kit, at: Affine3A, seed: i32, col: [f32; 3]) {
    let r = |i: i32| dice(seed, i) - 0.5;
    k.lod = 1;
    k.paint(Mat::Rock, col);
    k.within(at, |k| {
        // three rings of six and two ends
        let ring = |y: f32, w: f32, s: i32| (0..6).map(|i| {
            let (sn, cs) = (i as f32 * 1.047 + 0.7 * r(s + i)).sin_cos();
            let w = w * (1.0 + 0.55 * r(s + 10 + i));
            v3(cs * w, y + 0.16 * r(s + 20 + i), -sn * w * 0.8)
        }).collect::<Vec<Vec3>>();
        let rings = [ring(-0.3, 0.42, 100), ring(0.12, 0.60, 140), ring(0.42, 0.40, 180)];
        let top = v3(0.1 * r(1), 0.55, 0.1 * r(2));
        for w in rings.windows(2) {
            for j in 0..6 {
                let q = [w[0][j], w[0][(j + 1) % 6], w[1][(j + 1) % 6], w[1][j]];
                for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
                    let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                    let i = t.map(|p| k.vert(p, n));
                    k.tri(i);
                }
            }
        }
        for j in 0..6 {
            let t = [rings[2][j], rings[2][(j + 1) % 6], top];
            let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
            let i = t.map(|p| k.vert(p, n));
            k.tri(i);
        }
    });
    k.lod = 0;
}

/// Dumper of the pit, 9.5 m: wheels as high as a man, a bowl with a roof over its cab.
pub fn dumper(k: &mut Kit, load: bool) {
    let r = 0.98;
    for (x, z) in [(2.55, 1.5), (2.55, -1.5), (-1.9, 1.62), (-1.9, -1.62), (-1.9, 0.92), (-1.9, -0.92)] {
        wheel(k, v3(x, r, z), r, 0.62, YELLOW, true);
    }
    k.paint(Mat::Metal, DARK);
    for x in [2.55, -1.9] {
        k.tube(v3(x, r, -1.2), v3(x, r, 1.2), 0.24, 12);
    }
    k.lathe(v3(-2.4, r, 0.0), Vec3::X, &[(0.0, 0.0), (0.34, 0.1), (0.46, 0.45), (0.34, 0.8), (0.0, 0.95)], 14);
    for z in [-0.55, 0.55] {
        k.bar(v3(-3.2, 1.45, z), v3(4.0, 1.45, z), 0.2, 0.46);
    }
    for x in [-3.04, -0.8, 1.2, 3.8] {
        k.bar(v3(x, 1.45, -0.55), v3(x, 1.45, 0.55), 0.2, 0.36);
    }
    // engine under its hood, grille, deck with rails
    k.paint(Mat::Metal, YELLOW);
    k.wear = 0.3;
    let hood = [round(1.5, 1.7, 4.2, 0.82, 0.12), round(1.56, 1.7, 4.28, 0.84, 0.16), round(2.62, 1.7, 4.12, 0.82, 0.18), round(2.74, 1.75, 4.0, 0.72, 0.2)];
    hull(k, &hood, true, |i, j| Some((Mat::Metal, if i == 1 && j == 13 { [0.10, 0.10, 0.11] } else { YELLOW })));
    let i: Vec<u32> = hood[3].iter().map(|p| k.vert(*p, Vec3::Y)).collect();
    for j in 1..i.len() - 1 {
        k.tri([i[0], i[j], i[j + 1]]);
    }
    k.fine(1, |k| {
        k.paint(Mat::Metal, [0.28, 0.28, 0.28]);
        for i in 0..7 {
            let y = 1.68 + i as f32 * 0.13;
            k.block(v3(4.18 - (y - 1.56) * 0.09, y, -0.62), v3(4.30 - (y - 1.56) * 0.09, y + 0.05, 0.62), 0.01);
        }
    });
    k.paint(Mat::Metal, YELLOW);
    k.block(v3(3.6, 0.86, -1.75), v3(4.42, 1.40, 1.75), 0.08);
    for s in [-1.0f32, 1.0] {
        // guards over the front wheels
        let (a, b) = if s > 0.0 { (0.9, 1.9) } else { (-1.9, -0.9) };
        k.slab(&[(1.30, 1.9), (1.36, 1.86), (1.62, 2.1), (3.45, 2.1), (3.75, 1.75), (3.8, 1.8), (3.5, 2.18), (1.58, 2.18)], a, b);
        k.rail(&[v3(3.55, 2.18, s * 1.86), v3(2.75, 2.18, s * 1.86)]);
        k.paint(Mat::Metal, DARK);
        // steps up at the front
        for i in 0..4 {
            k.block(v3(4.3 - i as f32 * 0.115, 0.505 + i as f32 * 0.36, s * 1.36 - 0.235), v3(4.47 - i as f32 * 0.115, 0.54 + i as f32 * 0.36, s * 1.36 + 0.235), 0.01);
        }
        for z in [-0.26, 0.26] {
            k.bar(v3(4.40, 0.46, s * 1.36 + z), v3(3.86, 2.14, s * 1.36 + z), 0.04, 0.04);
        }
        k.paint(Mat::Glass, [1.0, 1.0, 0.9]);
        k.quad([v3(4.425, 1.0, s * 0.72 + 0.16), v3(4.425, 1.0, s * 0.72 - 0.16), v3(4.425, 1.24, s * 0.72 - 0.16), v3(4.425, 1.24, s * 0.72 + 0.16)]);
        k.paint(Mat::Metal, YELLOW);
    }
    k.block(v3(1.2, 2.18, 0.5), v3(3.1, 2.28, 1.88), 0.02);
    cabin(k, v3(1.25, 2.28, 0.55), v3(2.95, 3.95, 1.8), 2.95, 0.12, YELLOW);
    // the bowl: a floor that rises to the back, sides, and a roof to the front
    let bowl = [(-4.75, 2.55), (-3.9, 2.02), (0.75, 1.82), (1.2, 2.55), (1.28, 3.92), (1.28, 4.05), (1.12, 4.05), (1.05, 2.7), (0.66, 2.0), (-3.86, 2.2), (-4.7, 2.7)];
    k.paint(Mat::Metal, YELLOW);
    k.wear = 0.5;
    k.slab(&bowl, -1.78, 1.78);
    k.slab(&[(1.05, 3.96), (3.35, 4.2), (3.35, 4.3), (1.05, 4.12)], -1.7, 1.7);
    for s in [-1.0f32, 1.0] {
        let (a, b) = if s > 0.0 { (1.72, 1.84) } else { (-1.84, -1.72) };
        k.slab(&[(-4.7, 2.62), (-3.86, 2.1), (0.70, 1.9), (1.15, 2.6), (1.2, 4.0), (-4.55, 3.5)], a, b);
        for x in [-3.6, -2.5, -1.4, -0.3, 0.7] {
            let y = 2.0 + 0.043 * (-x);
            k.block(v3(x - 0.09, y, s * 1.9 - 0.07), v3(x + 0.09, 3.52 + (x + 4.55) * 0.087, s * 1.9 + 0.07), 0.015);
        }
        k.bar(v3(-4.56, 3.5, s * 1.82), v3(1.19, 4.0, s * 1.82), 0.17, 0.16);
        // rams
        k.paint(Mat::Metal, [0.72, 0.73, 0.74]);
        k.tube(v3(0.2, 1.5, s * 0.78), v3(-0.55, 1.98, s * 0.78), 0.09, 10);
        k.paint(Mat::Metal, YELLOW);
    }
    if load {
        heap(k, v3(-1.75, 3.0, 0.0), 2.75, 1.7, 0.95, [0.56, 0.56, 0.57]);
    }
}

/// Wheel loader, 8.4 m long.
pub fn loader(k: &mut Kit, p: Vec3, yaw: f32) {
    k.place(p, yaw);
    let r = 0.82;
    for (x, z) in [(-1.6, 1.08), (-1.6, -1.08), (1.65, 1.08), (1.65, -1.08)] {
        wheel(k, v3(x, r, z), r, 0.62, YELLOW, true);
    }
    k.paint(Mat::Metal, DARK);
    for x in [-1.6, 1.65] {
        k.tube(v3(x, r, -0.8), v3(x, r, 0.8), 0.2, 10);
        k.lathe(v3(x - 0.3, r, 0.0), Vec3::X, &[(0.0, 0.0), (0.28, 0.08), (0.36, 0.3), (0.28, 0.52), (0.0, 0.6)], 12);
    }
    // rear: frame, engine under a sloping hood, counterweight
    k.block(v3(-3.0, 0.72, -0.5), v3(-0.25, 1.2, 0.5), 0.04);
    k.paint(Mat::Metal, YELLOW);
    k.wear = 0.36;
    k.slab(&[(-3.25, 1.19), (-0.62, 1.19), (-0.62, 2.18), (-1.2, 2.2), (-2.7, 1.98), (-3.2, 1.78)], -0.66, 0.66);
    k.block(v3(-3.72, 0.78, -1.18), v3(-3.2, 1.62, 1.18), 0.12);
    // guards over the rear wheels
    for s in [-1.0f32, 1.0] {
        let z = (s * 0.7, s * 1.36);
        let (a, b) = (z.0.min(z.1), z.0.max(z.1));
        k.slab(&[(-2.62, 1.55), (-2.3, 1.83), (-1.0, 1.83), (-0.62, 1.45), (-0.62, 1.52), (-0.98, 1.89), (-2.33, 1.89), (-2.68, 1.6)], a, b);
    }
    k.fine(2, |k| {
        k.paint(Mat::Metal, DARK);
        for i in 0..7 {
            for s in [-1.0f32, 1.0] {
                let x = -2.75 + i as f32 * 0.16;
                k.cube(v3(x, 1.62, s * 0.665), v3(0.07, 0.34, 0.02), 0.004);
            }
        }
        for i in 0..6 {
            k.cube(v3(-3.24, 1.68 + i as f32 * 0.02, 0.0), v3(0.03, 0.012, 1.0), 0.0);
        }
    });
    k.paint(Mat::Metal, [0.2, 0.2, 0.2]);
    k.pipe(&[v3(-1.75, 2.0, 0.38), v3(-1.75, 2.75, 0.38), v3(-1.95, 2.95, 0.38)], 0.07, 10);
    // cabin on its deck, steps up to it
    k.paint(Mat::Metal, DARK);
    k.block(v3(-0.95, 1.21, -1.2), v3(0.72, 1.32, 1.2), 0.03);
    for s in [-1.0f32, 1.0] {
        for i in 0..3 {
            k.cube(v3(-0.25, 0.42 + i as f32 * 0.3, s * (1.32 - i as f32 * 0.04)), v3(0.5, 0.04, 0.24), 0.01);
        }
        for x in [-0.51, 0.01] {
            k.bar(v3(x, 0.4, s * 1.3), v3(x, 1.25, s * 1.14), 0.03, 0.14);
        }
        k.fine(1, |k| {
            k.paint(Mat::Metal, YELLOW);
            k.cone(v3(-0.75, 1.3, s * 1.15), v3(-0.75, 2.2, s * 1.15), 0.02, 0.02, 6, false);
            k.cone(v3(-0.75, 2.2, s * 1.15), v3(-0.6, 2.2, s * 0.85), 0.02, 0.02, 6, false);
            k.paint(Mat::Metal, DARK);
        });
    }
    cabin(k, v3(-0.72, 1.32, -0.74), v3(0.72, 3.3, 0.74), 1.95, 0.18, YELLOW);
    // front frame, arms, bucket
    k.paint(Mat::Metal, DARK);
    k.tube(v3(0.02, 0.6, 0.0), v3(0.02, 1.19, 0.0), 0.16, 12);
    k.paint(Mat::Metal, YELLOW);
    k.slab(&[(0.12, 0.62), (2.2, 0.62), (2.3, 1.0), (1.5, 1.95), (1.0, 1.95), (0.75, 1.25), (0.12, 1.2)], -0.42, 0.42);
    for s in [-1.0f32, 1.0] {
        let (a, b) = (s * 0.62 - 0.07, s * 0.62 + 0.07);
        k.slab(&[(1.05, 1.95), (1.25, 1.66), (2.5, 1.32), (3.35, 0.42), (3.6, 0.5), (3.52, 0.72), (2.75, 1.62), (1.3, 2.0)], a, b);
        k.paint(Mat::Metal, [0.7, 0.71, 0.72]);
        k.tube(v3(1.2, 1.05, s * 0.5), v3(2.35, 1.3, s * 0.5), 0.045, 8);
        k.paint(Mat::Metal, YELLOW);
        k.tube(v3(1.1, 1.03, s * 0.5), v3(1.85, 1.19, s * 0.5), 0.085, 10);
    }
    k.tube(v3(1.18, 1.83, -0.72), v3(1.18, 1.83, 0.72), 0.07, 10);
    k.tube(v3(3.42, 0.55, -0.8), v3(3.42, 0.55, 0.8), 0.07, 10);
    k.slab(&[(2.0, 1.75), (2.25, 1.9), (2.75, 0.95), (2.6, 0.85)], -0.09, 0.09);
    k.tube(v3(1.45, 1.78, 0.0), v3(2.12, 1.82, 0.0), 0.08, 10);
    k.bar(v3(2.66, 0.95, 0.0), v3(3.5, 0.95, 0.0), 0.1, 0.12);
    bucket(k, 3.55, 1.5);
    lamp(k, v3(0.8, 3.1, 0.5), 0.09, 0.08, [0.9, 0.9, 0.2]);
    lamp(k, v3(0.8, 3.1, -0.5), 0.09, 0.08, [0.9, 0.9, 0.2]);
    lamp(k, v3(-3.72, 1.45, 0.9), 0.07, -0.03, [0.9, 0.1, 0.1]);
    lamp(k, v3(-3.72, 1.45, -0.9), 0.07, -0.03, [0.9, 0.1, 0.1]);
}

/// Bucket resting on the ground, its back at x, half as wide as `w`.
fn bucket(k: &mut Kit, x: f32, w: f32) {
    let line = [(1.32, 0.06), (0.35, 0.05), (0.08, 0.22), (0.0, 0.55), (0.08, 0.92), (0.4, 1.2), (0.52, 1.24)];
    let t = 0.04;
    k.paint(Mat::Metal, [0.62, 0.45, 0.13]);
    k.wear = 0.62;
    let n = line.len();
    let shape: Vec<(f32, f32)> = line.iter().map(|p| (x + p.0, p.1)).chain((0..n).rev().map(|i| {
        let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(n - 1)]);
        let d = vec2(b.0 - a.0, b.1 - a.1).normalize();
        (x + line[i].0 + d.y * t, line[i].1 - d.x * t)
    })).collect();
    k.slab(&shape, -w, w);
    for z in [-w, w - t] {
        let side: Vec<(f32, f32)> = line.iter().map(|p| (x + 0.62 + (p.0 - 0.62) * 0.93, 0.62 + (p.1 - 0.62) * 0.93)).chain([(x + 0.78, 0.8)]).collect();
        k.slab(&side, z + 0.002, z + t - 0.002);
    }
    k.paint(Mat::Metal, [0.42, 0.41, 0.40]);
    k.wear = 0.75;
    for i in 0..8 {
        let z = -w + 0.12 + (2.0 * w - 0.24) * i as f32 / 7.0;
        k.slab(&[(x + 1.2, 0.03), (x + 1.55, 0.045), (x + 1.55, 0.07), (x + 1.2, 0.12)], z - 0.05, z + 0.05);
    }
}

/// Tipper with four axles, 9 m long; `load` of stone.
pub fn tipper(k: &mut Kit, p: Vec3, yaw: f32, col: [f32; 3], load: bool) {
    k.place(p, yaw);
    let r = 0.52;
    let grey = [0.42, 0.43, 0.44];
    for x in [3.05, 1.2, -2.05, -3.4] {
        let rear = x < 0.0;
        for s in [-1.0f32, 1.0] {
            wheel(k, v3(x, r, s * 1.06), r, 0.31, grey, true);
            if rear {
                wheel(k, v3(x, r, s * 0.71), r, 0.31, grey, false);
            }
        }
        k.paint(Mat::Metal, DARK);
        k.tube(v3(x, r, -0.9), v3(x, r, 0.9), 0.09, 8);
        k.lathe(v3(x - 0.22, r, 0.0), Vec3::X, &[(0.0, 0.0), (0.2, 0.06), (0.25, 0.22), (0.2, 0.38), (0.0, 0.44)], 10);
    }
    k.paint(Mat::Metal, [0.24, 0.24, 0.25]);
    for z in [-0.42, 0.42] {
        k.girder(v3(-4.3, 0.92, z), v3(4.0, 0.92, z), 0.1, 0.28);
    }
    for x in [-4.2, -2.7, -0.6, 0.4, 2.2, 3.8] {
        k.bar(v3(x, 0.92, -0.42), v3(x, 0.92, 0.42), 0.1, 0.16);
    }
    // tanks and boxes between the axles
    k.paint(Mat::Metal, [0.62, 0.63, 0.64]);
    k.wear = 0.2;
    k.tube(v3(-1.25, 0.72, 0.92), v3(-0.05, 0.72, 0.92), 0.29, 16);
    k.paint(Mat::Metal, DARK);
    k.block(v3(-1.2, 0.48, -1.18), v3(0.0, 1.0, -0.62), 0.04);
    for x in [-0.95, -0.35] {
        k.bar(v3(x, 0.98, 0.5), v3(x, 1.02, 0.95), 0.06, 0.05);
    }
    for (x, l) in [(3.05, 1.2), (1.2, 1.2), (-2.72, 2.65)] {
        for s in [-1.0f32, 1.0] {
            let (a, b) = if s > 0.0 { (0.86, 1.24) } else { (-1.24, -0.86) };
            let h = l * 0.5;
            k.slab(&[(x - h, 0.78), (x - h + 0.08, 1.04), (x - h + 0.26, 1.13), (x + h - 0.26, 1.13), (x + h - 0.08, 1.04), (x + h, 0.78), (x + h - 0.05, 0.79), (x + h - 0.12, 1.0), (x + h - 0.28, 1.085), (x - h + 0.28, 1.085), (x - h + 0.12, 1.0), (x - h + 0.05, 0.79)], a, b);
        }
    }
    cab(k, 4.28, 1.16, col);
    for s in [-1.0f32, 1.0] {
        lamp(k, v3(-4.36, 0.84, s * 0.8), 0.08, -0.03, [0.9, 0.1, 0.1]);
    }
    k.paint(Mat::Metal, DARK);
    k.block(v3(2.02, 1.1, -0.95), v3(2.24, 2.5, -0.55), 0.04);
    k.tube(v3(2.12, 2.4, 0.78), v3(2.12, 3.25, 0.78), 0.07, 10);
    // the body: plates, ribs, a rim, a tailgate
    let (x0, x1, w, y0, y1) = (-4.35f32, 1.85f32, 1.23f32, 1.3f32, 2.68f32);
    k.paint(Mat::Metal, [0.55, 0.56, 0.57]);
    k.wear = 0.5;
    k.block(v3(x0, y0 - 0.12, -w), v3(x1, y0, w), 0.02);
    for s in [-1.0f32, 1.0] {
        let z = if s > 0.0 { (w - 0.05, w) } else { (-w, 0.05 - w) };
        k.block(v3(x0, y0, z.0), v3(x1, y1, z.1), 0.01);
        for i in 0..7 {
            let x = x0 + 0.2 + (x1 - x0 - 0.4) * i as f32 / 6.0;
            let z = s * (w + 0.045);
            k.block(v3(x - 0.05, y0 - 0.1, z - 0.045), v3(x + 0.05, y1 - 0.08, z + 0.045), 0.012);
        }
        k.bar(v3(x0, y1, s * w), v3(x1, y1, s * w), 0.14, 0.12);
    }
    k.block(v3(x1 - 0.05, y0, 0.05 - w), v3(x1, y1 + 0.25, w - 0.05), 0.01);
    k.block(v3(x1 - 0.02, y1 + 0.18, -w), v3(x1 + 0.7, y1 + 0.26, w), 0.02);
    k.block(v3(x0 - 0.06, y0 - 0.05, -w), v3(x0, y1 - 0.05, w), 0.01);
    for z in [-0.8, 0.0, 0.8] {
        k.block(v3(x0 - 0.12, y0, z - 0.05), v3(x0 - 0.05, y1 - 0.1, z + 0.05), 0.01);
    }
    k.tube(v3(x1 - 0.25, 1.0, 0.0), v3(x1 - 0.12, y0 - 0.1, 0.0), 0.1, 10);
    k.bar(v3(-3.9, 1.126, -0.5), v3(-3.9, 1.126, 0.5), 0.14, 0.14);
    if load {
        heap(k, v3((x0 + x1) * 0.5, y0 + 0.75, 0.0), (x1 - x0) * 0.5 - 0.06, w - 0.06, 0.62, [0.56, 0.56, 0.57]);
    }
}

/// Stone heaped in a box.
fn heap(k: &mut Kit, c: Vec3, rx: f32, rz: f32, h: f32, col: [f32; 3]) {
    k.paint(Mat::Gravel, col);
    let n = 12;
    let at = |i: usize, j: usize| {
        let (u, v) = (i as f32 / n as f32 * 2.0 - 1.0, j as f32 / 6.0 * 2.0 - 1.0);
        let y = (1.0 - u.abs().powi(3)) * (1.0 - v * v) * (0.8 + 0.35 * dice(i as i32 + j as i32 * 17, 5));
        c + v3(u * rx, y * h, v * rz)
    };
    let first = k.v.len() as u32;
    for j in 0..=6 {
        for i in 0..=n {
            let d = |a: usize, b: usize| at(a.min(n), b.min(6));
            let nrm = (d(i, j + 1) - d(i, j.saturating_sub(1))).cross(d(i + 1, j) - d(i.saturating_sub(1), j)).normalize();
            k.vert(at(i, j), nrm);
        }
    }
    let m = n as u32 + 1;
    for j in 0..6u32 {
        for i in 0..n as u32 {
            let q = first + j * m + i;
            k.tri([q, q + m, q + 1]);
            k.tri([q + 1, q + m, q + m + 1]);
        }
    }
    // closed below, or the air under it would count as solid
    k.quad([c + v3(-rx, 0.0, -rz), c + v3(rx, 0.0, -rz), c + v3(rx, 0.0, rz), c + v3(-rx, 0.0, rz)]);
}

/// Tracked excavator with its arm bent and the bucket on the ground.
pub fn digger(k: &mut Kit, p: Vec3, yaw: f32, turn: f32, col: [f32; 3]) {
    k.place(p, yaw);
    for s in [-1.0f32, 1.0] {
        let z = s * 1.15;
        let (l, r) = (1.75f32, 0.42f32);
        // shoes around the track
        let len = 4.0 * l + std::f32::consts::TAU * r;
        let n = 44;
        k.paint(Mat::Metal, [0.27, 0.26, 0.25]);
        k.wear = 0.66;
        for i in 0..n {
            let d = len * i as f32 / n as f32;
            let half = std::f32::consts::PI * r;
            let (q, a) = if d < 2.0 * l {
                (v3(-l + d, 0.0, 0.0), 0.0)
            } else if d < 2.0 * l + half {
                let a = (d - 2.0 * l) / r;
                (v3(l + a.sin() * r, r - a.cos() * r, 0.0), a)
            } else if d < 4.0 * l + half {
                (v3(l - (d - 2.0 * l - half), 2.0 * r, 0.0), std::f32::consts::PI)
            } else {
                let a = std::f32::consts::PI + (d - 4.0 * l - half) / r;
                (v3(-l + a.sin() * r, r - a.cos() * r, 0.0), a)
            };
            let f = Affine3A::from_translation(q + v3(0.0, 0.0, z)) * Affine3A::from_rotation_z(a);
            let w = len / n as f32 * 0.46;
            k.within(f, |k| {
                k.block(v3(-w, 0.03, -0.3), v3(w, 0.075, 0.3), 0.008);
                k.fine(1, |k| k.block(v3(-0.015, 0.0, -0.29), v3(0.015, 0.04, 0.29), 0.004));
            });
        }
        k.paint(Mat::Metal, DARK);
        k.block(v3(-l, 0.26, z - 0.17), v3(l, 0.6, z + 0.17), 0.05);
        for i in 0..7 {
            let x = -1.45 + i as f32 * 0.48;
            k.tube(v3(x, 0.22, z - 0.2), v3(x, 0.22, z + 0.2), 0.14, 10);
        }
        for x in [-l, l] {
            k.tube(v3(x, r, z - 0.16), v3(x, r, z + 0.16), 0.33, 14);
        }
    }
    k.block(v3(-0.8, 0.42, -1.0), v3(0.8, 0.82, 1.0), 0.06);
    k.tube(v3(0.0, 0.8, 0.0), v3(0.0, 1.02, 0.0), 0.62, 20);
    k.within(Affine3A::from_rotation_y(turn), |k| {
        k.paint(Mat::Metal, [0.24, 0.24, 0.25]);
        k.block(v3(-2.3, 1.02, -1.3), v3(1.5, 1.24, 1.3), 0.04);
        k.paint(Mat::Metal, col);
        k.wear = 0.32;
        k.paint(Mat::Metal, [0.22, 0.23, 0.24]);
        let back = [round(1.03, -2.72, -1.9, 1.2, 0.3), round(1.12, -2.8, -1.9, 1.27, 0.36), round(1.78, -2.8, -1.9, 1.27, 0.36), round(1.98, -2.7, -1.9, 1.2, 0.34)];
        hull(k, &back, true, |_, j| (j != 13).then_some((Mat::Metal, [0.22, 0.23, 0.24])));
        k.quad([v3(-1.9, 1.98, 0.9), v3(-1.9, 1.98, -0.9), v3(-2.7, 1.98, -0.9), v3(-2.7, 1.98, 0.9)]);
        k.paint(Mat::Metal, col);
        let hood = [round(1.9, -2.66, -0.5, 1.24, 0.3), round(2.12, -2.62, -0.5, 1.24, 0.3), round(2.24, -2.48, -0.5, 1.1, 0.3)];
        hull(k, &hood, true, |_, _| Some((Mat::Metal, col)));
        let i: Vec<u32> = hood[2].iter().map(|p| k.vert(*p, Vec3::Y)).collect();
        for j in 1..i.len() - 1 {
            k.tri([i[0], i[j], i[j + 1]]);
        }
        k.block(v3(-2.2, 1.24, -1.28), v3(-0.49, 1.95, 1.28), 0.03);
        k.block(v3(-2.35, 2.19, -0.55), v3(-1.0, 2.3, 0.75), 0.05);
        k.fine(1, |k| {
            k.paint(Mat::Metal, DARK);
            for x in [-1.62, -1.08] {
                for z in [-1.284, 1.284] {
                    k.cube(v3(x, 1.72, z), v3(0.015, 0.9, 0.008), 0.0);
                }
            }
            for (a, b) in [((-2.5, -1.15), (-0.7, -1.15)), ((-2.5, 1.15), (-0.7, 1.15)), ((-2.5, -1.15), (-2.5, 1.15))] {
                k.cone(v3(a.0, 2.62, a.1), v3(b.0, 2.62, b.1), 0.018, 0.018, 6, false);
                for p in [a, b] {
                    k.cone(v3(p.0 + 0.003 * p.1, 2.18, p.1), v3(p.0 + 0.003 * p.1, 2.62, p.1), 0.018, 0.018, 6, false);
                }
            }
        });
        k.block(v3(-0.5, 1.24, -1.28), v3(0.7, 2.0, -0.42), 0.05);
        k.fine(2, |k| {
            k.paint(Mat::Metal, DARK);
            for i in 0..8 {
                for z in [-1.285, 1.285] {
                    k.cube(v3(-2.12 + i as f32 * 0.055, 1.62, z), v3(0.03, 0.5, 0.02), 0.004);
                }
            }
        });
        k.paint(Mat::Metal, DARK);
        k.pipe(&[v3(-1.6, 2.2, -0.6), v3(-1.6, 2.6, -0.6), v3(-1.75, 2.72, -0.6)], 0.06, 8);
        cabin(k, v3(-0.3, 1.24, 0.42), v3(1.45, 2.95, 1.3), 1.72, 0.22, col);
        // boom, stick, rams, bucket
        k.paint(Mat::Metal, col);
        k.slab(&[(0.72, 1.44), (0.86, 1.28), (1.12, 1.32), (1.9, 2.3), (2.5, 2.82), (3.3, 3.2), (4.3, 3.52), (5.18, 3.4), (5.32, 3.5), (5.28, 3.66), (4.4, 3.98), (3.3, 3.78), (2.45, 3.42), (1.85, 2.95), (1.3, 2.3)], -0.2, 0.2);
        // hoses along it
        k.fine(1, |k| {
            k.paint(Mat::Rubber, [0.08; 3]);
            for z in [-0.08, 0.0, 0.08] {
                k.pipe(&[v3(1.0, 2.05, z), v3(1.75, 3.02, z), v3(2.42, 3.5, z), v3(3.3, 3.85, z), v3(4.35, 4.05, z)], 0.025, 5);
            }
            k.paint(Mat::Metal, col);
        });
        k.slab(&[(4.65, 4.2), (5.0, 4.32), (5.5, 3.5), (5.95, 1.35), (5.7, 1.3), (5.05, 3.3)], 0.21, 0.42);
        k.slab(&[(4.65, 4.2), (5.0, 4.32), (5.5, 3.5), (5.95, 1.35), (5.7, 1.3), (5.05, 3.3)], -0.42, -0.21);
        k.tube(v3(5.18, 3.52, -0.45), v3(5.18, 3.52, 0.45), 0.08, 10);
        k.tube(v3(5.82, 1.38, -0.48), v3(5.82, 1.38, 0.48), 0.07, 10);
        for z in [-0.29, 0.29] {
            k.paint(Mat::Metal, [0.72, 0.73, 0.74]);
            k.tube(v3(1.6, 1.6, z), v3(2.62, 2.9, z), 0.045, 8);
            k.paint(Mat::Metal, col);
            k.tube(v3(1.45, 1.4, z), v3(2.1, 2.24, z), 0.085, 10);
        }
        k.tube(v3(3.0, 3.75, 0.0), v3(4.1, 4.3, 0.0), 0.09, 10);
        k.paint(Mat::Metal, [0.72, 0.73, 0.74]);
        k.tube(v3(4.05, 4.28, 0.0), v3(4.8, 4.26, 0.0), 0.05, 8);
        k.tube(v3(4.8, 4.26, -0.3), v3(4.8, 4.26, 0.3), 0.06, 8);
        k.paint(Mat::Metal, [0.38, 0.37, 0.36]);
        k.wear = 0.72;
        k.slab(&[(5.95, 1.42), (5.6, 1.25), (5.2, 0.8), (4.95, 0.3), (4.75, 0.02), (5.0, 0.06), (5.6, 0.12), (6.05, 0.5), (6.15, 1.0)], -0.5, 0.5);
        for z in [-0.42, -0.21, 0.0, 0.21, 0.42] {
            k.slab(&[(4.95, 0.05), (4.62, -0.06), (4.62, -0.02), (4.95, 0.16)], z - 0.05, z + 0.05);
        }
    });
}

// ---- railway: x along the track, 0 at the top of the rails ----

pub fn track(k: &mut Kit, line: &[Vec3]) {
    let mut left = 0.0;
    for w in line.windows(2) {
        let (a, b) = (w[0], w[1]);
        let l = (b - a).length();
        let d = (b - a) / l;
        let s = d.cross(Vec3::Y).normalize();
        k.foot = a.y - 0.15;
        k.paint(Mat::Metal, [0.40, 0.33, 0.29]);
        k.wear = 0.7;
        for e in [-0.76, 0.76] {
            k.girder(a + s * e - Vec3::Y * 0.075, b + s * e - Vec3::Y * 0.075, 0.12, 0.15);
        }
        k.paint(Mat::Metal, [0.62, 0.62, 0.62]);
        k.wear = 0.0;
        k.fine(1, |k| for e in [-0.76, 0.76] {
            let (p, q) = (a + s * e + Vec3::Y * 0.0035, b + s * e + Vec3::Y * 0.0035);
            k.quad([p + s * 0.03, q + s * 0.03, q - s * 0.03, p - s * 0.03]);
        });
        k.paint(Mat::Concrete, [0.52, 0.49, 0.45]);
        let mut x = left;
        while x < l {
            let p = a + d * x - Vec3::Y * 0.24;
            let (f, l) = Kit::frame(p - s * 1.25, p + s * 1.25);
            k.within(f, |k| k.block(v3(-0.13, 0.0, -0.09), v3(0.13, l, 0.09), 0.0));
            x += 0.62;
        }
        left = x - l;
    }
}

fn bogie(k: &mut Kit, x: f32) {
    for e in [-0.95, 0.95] {
        k.paint(Mat::Metal, [0.33, 0.29, 0.27]);
        k.wear = 0.68;
        for s in [-1.0f32, 1.0] {
            k.lathe(v3(x + e, 0.46, s * 0.70), Vec3::Z * s, &[(0.0, 0.0), (0.49, 0.0), (0.49, 0.03), (0.46, 0.035), (0.455, 0.13), (0.36, 0.13), (0.32, 0.07), (0.13, 0.07), (0.11, 0.24), (0.0, 0.24)], 20);
        }
        k.tube(v3(x + e, 0.46, -0.7), v3(x + e, 0.46, 0.7), 0.08, 8);
    }
    k.paint(Mat::Metal, [0.2, 0.2, 0.2]);
    for s in [-1.0f32, 1.0] {
        let z = s * 0.99;
        k.slab(&[(x - 1.35, 0.5), (x - 1.2, 0.36), (x - 0.7, 0.36), (x - 0.35, 0.22), (x + 0.35, 0.22), (x + 0.7, 0.36), (x + 1.2, 0.36), (x + 1.35, 0.5), (x + 1.2, 0.66), (x + 0.5, 0.74), (x - 0.5, 0.74), (x - 1.2, 0.66)], z - 0.06, z + 0.06);
        for i in 0..3 {
            k.lathe(v3(x - 0.24 + i as f32 * 0.24, 0.3, z), Vec3::Y, &[(0.07, 0.0), (0.09, 0.05), (0.07, 0.1), (0.09, 0.15), (0.07, 0.2), (0.09, 0.25), (0.07, 0.32)], 8);
        }
    }
    k.block(v3(x - 0.3, 0.52, -0.9), v3(x + 0.3, 0.8, 0.9), 0.04);
}

fn buffers(k: &mut Kit, x: f32) {
    let s = x.signum();
    k.paint(Mat::Metal, [0.2, 0.2, 0.2]);
    for z in [-0.875, 0.875] {
        k.lathe(v3(x, 1.05, z), Vec3::X * s, &[(0.13, 0.0), (0.13, 0.28), (0.08, 0.28), (0.08, 0.42), (0.22, 0.44), (0.225, 0.47), (0.0, 0.5)], 14);
    }
    k.fine(1, |k| k.pipe(&[v3(x, 1.02, 0.0), v3(x + s * 0.3, 1.02, 0.0), v3(x + s * 0.42, 0.72, 0.0)], 0.04, 6));
}

/// Hopper wagon, 12 m between its buffers.
pub fn wagon(k: &mut Kit, p: Vec3, yaw: f32, col: [f32; 3], full: f32) {
    k.place(p, yaw);
    bogie(k, -3.9);
    bogie(k, 3.9);
    k.paint(Mat::Metal, [0.24, 0.24, 0.24]);
    k.wear = 0.55;
    for z in [-0.6, 0.6] {
        k.girder(v3(-5.5, 0.95, z), v3(5.5, 0.95, z), 0.16, 0.3);
    }
    for x in [-5.45, 5.45] {
        k.bar(v3(x, 0.98, -1.25), v3(x, 0.98, 1.25), 0.14, 0.34);
        buffers(k, x + x.signum() * 0.05);
    }
    // body: upright above, drawn in below
    let (l, w, b, m, t) = (5.0f32, 1.42f32, 1.15f32, 1.85f32, 3.35f32);
    k.paint(Mat::Metal, col);
    k.wear = 0.5;
    let low = [v3(-l + 1.1, b, -0.85), v3(l - 1.1, b, -0.85), v3(l - 1.1, b, 0.85), v3(-l + 1.1, b, 0.85)];
    let mid = [v3(-l, m, -w), v3(l, m, -w), v3(l, m, w), v3(-l, m, w)];
    let top = [v3(-l, t, -w), v3(l, t, -w), v3(l, t, w), v3(-l, t, w)];
    let e = 0.07;
    let inn = |q: Vec3| v3(q.x - e * q.x.signum(), q.y, q.z - e * q.z.signum());
    for i in 0..4 {
        let j = (i + 1) % 4;
        k.quad([low[j], low[i], mid[i], mid[j]]);
        k.quad([mid[j], mid[i], top[i], top[j]]);
        k.quad([inn(mid[i]), inn(mid[j]), inn(top[j]), inn(top[i])]);
        k.bar(top[i], top[j], 0.13, 0.13);
        k.bar(mid[i], mid[j], 0.08, 0.1);
    }
    k.quad([low[0], low[1], low[2], low[3]]);
    for i in 0..9 {
        let x = -l + 0.25 + (2.0 * l - 0.5) * i as f32 / 8.0;
        for s in [-1.0f32, 1.0] {
            k.block(v3(x - 0.04, m + 0.04, s * (w + 0.04) - 0.04), v3(x + 0.04, t - 0.06, s * (w + 0.04) + 0.04), 0.01);
            if x.abs() < l - 1.2 {
                k.bar(v3(x, b + 0.02, s * 0.87), v3(x, m, s * (w + 0.02)), 0.07, 0.07);
            }
        }
    }
    // supports at the ends, ladder, brake wheel
    for s in [-1.0f32, 1.0] {
        for z in [-0.9, 0.9] {
            k.bar(v3(s * (l + 0.3), 1.1, z), v3(s * (l + 0.02), m + 0.1, z), 0.09, 0.09);
        }
        let at = Affine3A::from_translation(v3(s * (l - 0.3), 1.2, s * (w + 0.1))) * Affine3A::from_rotation_y(if s > 0.0 { 0.0 } else { std::f32::consts::PI });
        k.within(at, |k| k.fine(1, |k| {
            k.paint(Mat::Metal, [0.75, 0.75, 0.73]);
            for x in [-0.2, 0.2] {
                k.bar(v3(x, 0.0, 0.0), v3(x, 2.1, 0.0), 0.02, 0.05);
            }
            for i in 0..7 {
                k.cone(v3(-0.2, 0.15 + i as f32 * 0.3, 0.0), v3(0.2, 0.15 + i as f32 * 0.3, 0.0), 0.012, 0.012, 5, false);
            }
        }));
        k.paint(Mat::Metal, col);
    }
    if full > 0.0 {
        heap(k, v3(0.0, m + (t - m - 0.35) * full, 0.0), l - 0.08, w - 0.08, 0.5, [0.55, 0.55, 0.56]);
    } else {
        k.paint(Mat::Metal, [0.30, 0.27, 0.25]);
        k.wear = 0.7;
        k.quad([inn(mid[3]), inn(mid[2]), inn(mid[1]), inn(mid[0])]);
    }
}

/// Small shunting engine, 7.6 m.
pub fn shunter(k: &mut Kit, p: Vec3, yaw: f32) {
    let col = [0.88, 0.38, 0.10];
    k.place(p, yaw);
    k.paint(Mat::Metal, [0.22, 0.22, 0.22]);
    k.wear = 0.6;
    for x in [-1.5, 1.5] {
        for s in [-1.0f32, 1.0] {
            k.lathe(v3(x, 0.5, s * 0.70), Vec3::Z * s, &[(0.0, 0.0), (0.53, 0.0), (0.53, 0.03), (0.5, 0.035), (0.495, 0.13), (0.4, 0.13), (0.36, 0.07), (0.15, 0.07), (0.13, 0.22), (0.0, 0.22)], 22);
        }
        k.tube(v3(x, 0.5, -0.7), v3(x, 0.5, 0.7), 0.09, 8);
    }
    k.block(v3(-3.3, 0.72, -1.3), v3(3.3, 1.15, 1.3), 0.03);
    for s in [-1.0f32, 1.0] {
        k.slab(&[(-2.4, 0.4), (2.4, 0.4), (2.9, 0.72), (-2.9, 0.72)], s * 1.0 - 0.04, s * 1.0 + 0.04);
        buffers(k, s * 3.3);
        k.paint(Mat::Metal, [0.85, 0.72, 0.15]);
        k.block(v3(s * 3.3 - 0.03, 0.62, -1.32), v3(s * 3.3 + 0.03, 1.2, 1.32), 0.01);
        k.paint(Mat::Metal, [0.22, 0.22, 0.22]);
    }
    k.paint(Mat::Metal, col);
    k.wear = 0.34;
    k.slab(&[(0.35, 1.15), (3.0, 1.15), (3.0, 2.1), (2.85, 2.3), (0.35, 2.38)], -0.82, 0.82);
    k.slab(&[(-3.0, 1.15), (-1.55, 1.15), (-1.55, 2.0), (-2.85, 1.92), (-3.0, 1.75)], -0.82, 0.82);
    cabin(k, v3(-1.55, 1.15, -1.2), v3(0.35, 3.5, 1.2), 2.32, 0.0, col);
    k.paint(Mat::Metal, DARK);
    k.fine(1, |k| {
        for i in 0..9 {
            for s in [-1.0f32, 1.0] {
                k.cube(v3(0.75 + i as f32 * 0.24, 1.75, s * 0.825), v3(0.13, 0.62, 0.02), 0.004);
            }
        }
        k.cube(v3(3.01, 1.68, 0.0), v3(0.03, 0.6, 1.1), 0.01);
    });
    k.tube(v3(1.6, 2.3, 0.0), v3(1.6, 2.75, 0.0), 0.09, 10);
    for s in [-1.0f32, 1.0] {
        k.rail(&[v3(-3.2, 1.15, s * 1.22), v3(-1.65, 1.15, s * 1.22)]);
        k.rail(&[v3(0.45, 1.15, s * 1.22), v3(3.2, 1.15, s * 1.22)]);
        lamp(k, v3(3.0, 2.02, s * 0.6), 0.1, 0.05, [0.9, 0.9, 0.2]);
    }
}

// ---- small buildings ----

/// Site office: a steel box 6 x 2.44 m on blocks, door and windows to z.
pub fn cabin_box(k: &mut Kit, p: Vec3, yaw: f32, col: [f32; 3], office: bool) {
    k.place(p, yaw);
    k.paint(Mat::Concrete, [0.6, 0.59, 0.56]);
    for x in [-2.7, 0.0, 2.7] {
        for z in [-1.0, 1.0] {
            k.cube(v3(x, 0.0, z), v3(0.4, 0.5, 0.3), 0.02);
        }
    }
    let (l, w, y, h) = (3.03f32, 1.22f32, 0.24f32, 2.6f32);
    k.paint(Mat::Metal, col.map(|c| c * 0.9));
    k.wear = 0.45;
    for z in [-w, w] {
        for y in [y + 0.08, y + h - 0.06] {
            k.bar(v3(-l, y, z), v3(l, y, z), 0.12, 0.16);
        }
        for x in [-l, l] {
            k.bar(v3(x, y, z), v3(x, y + h, z), 0.15, 0.15);
        }
    }
    for x in [-l, l] {
        for y in [y + 0.08, y + h - 0.06] {
            k.bar(v3(x, y, -w), v3(x, y, w), 0.12, 0.16);
        }
    }
    let holes: &[Hole] = if office { &[Hole { x0: 0.55, x1: 1.45, y0: 0.155, y1: 2.2, fill: Fill::Door }, Hole { x0: 2.0, x1: 3.4, y0: 1.05, y1: 2.15, fill: Fill::Window(2, 1) }, Hole { x0: 4.0, x1: 5.4, y0: 1.05, y1: 2.15, fill: Fill::Window(2, 1) }] } else { &[] };
    for (at, len, holes) in [
        (Affine3A::from_translation(v3(-l, y, w - 0.02)), 2.0 * l, holes),
        (Affine3A::from_rotation_translation(Quat::from_rotation_y(std::f32::consts::PI), v3(l, y, 0.02 - w)), 2.0 * l, &[][..]),
        (Affine3A::from_rotation_translation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2), v3(l - 0.02, y, w)), 2.0 * w, &[][..]),
        (Affine3A::from_rotation_translation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2), v3(0.02 - l, y, -w)), 2.0 * w, &[][..]),
    ] {
        k.paint(Mat::Sheet, col);
        k.within(at, |k| k.wall(len, |_| h, 0.08, holes, None));
    }
    k.paint(Mat::Sheet, [0.72, 0.72, 0.70]);
    k.quad([v3(-l, y + h - 0.02, w), v3(l, y + h - 0.02, w), v3(l, y + h - 0.02, -w), v3(-l, y + h - 0.02, -w)]);
    k.paint(Mat::Rubber, [0.2; 3]);
    k.quad([v3(-l, y + 0.014, -w), v3(l, y + 0.014, -w), v3(l, y + 0.014, w), v3(-l, y + 0.014, w)]);
    if office {
        k.paint(Mat::Metal, [0.45, 0.46, 0.46]);
        k.block(v3(-2.6, 0.0, w + 0.12), v3(-1.45, 0.2, w + 0.75), 0.01);
        k.paint(Mat::Metal, [0.8, 0.8, 0.78]);
        k.block(v3(l + 0.08, 1.9, -0.45), v3(l + 0.4, 2.5, 0.45), 0.03);
    } else {
        k.fine(1, |k| {
            k.paint(Mat::Metal, [0.6, 0.6, 0.58]);
            for z in [-0.75, -0.25, 0.25, 0.75] {
                k.cone(v3(l + 0.02, y + 0.12, z), v3(l + 0.02, y + h - 0.1, z), 0.02, 0.02, 6, false);
            }
        });
    }
}

/// Light on a pole.
pub fn mast(k: &mut Kit, p: Vec3, h: f32, yaw: f32) {
    k.place(p, yaw);
    k.paint(Mat::Concrete, [0.6, 0.59, 0.56]);
    k.block(v3(-0.4, -0.6, -0.4), v3(0.4, 0.3, 0.4), 0.04);
    k.paint(Mat::Metal, STEEL);
    k.wear = 0.3;
    k.cone(v3(0.0, 0.3, 0.0), v3(0.0, h, 0.0), 0.11, 0.06, 10, true);
    k.bar(v3(0.0, h - 0.1, -0.8), v3(0.0, h - 0.1, 0.8), 0.07, 0.07);
    for z in [-0.62, 0.62] {
        k.within(Affine3A::from_translation(v3(0.12, h + 0.12, z)) * Affine3A::from_rotation_z(-0.7), |k| {
            k.paint(Mat::Metal, [0.3, 0.31, 0.32]);
            k.block(v3(-0.05, -0.2, -0.26), v3(0.12, 0.2, 0.26), 0.03);
            k.paint(Mat::Glass, [0.9, 0.9, 0.9]);
            k.quad([v3(0.128, -0.16, 0.22), v3(0.128, -0.16, -0.22), v3(0.128, 0.16, -0.22), v3(0.128, 0.16, 0.22)]);
        });
    }
}

// ---- scanned props ----

struct Prop {
    v: Vec<(Vec3, Vec2, Vec3)>,
    t: Vec<u16>,
}

fn props() -> Arc<std::collections::HashMap<String, Prop>> {
    static ALL: std::sync::Mutex<Option<Arc<std::collections::HashMap<String, Prop>>>> = std::sync::Mutex::new(None);
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    all.get_or_insert_with(|| {
        let b = std::fs::read("assets/look/props.dat").unwrap_or_default();
        let mut out = std::collections::HashMap::new();
        let u = |i: usize| b.get(i..i + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap())) as usize;
        let mut at = 8;
        for _ in 0..u(4) {
            let name = String::from_utf8_lossy(&b[at..at + 12]).trim_end_matches('\0').to_string();
            let (s, nv, nt) = (f32::from_bits(u(at + 12) as u32), u(at + 16), u(at + 20));
            at += 24;
            let h = |i: usize| i16::from_le_bytes([b[i], b[i + 1]]);
            let v = (0..nv).map(|k| {
                let q: Vec<i16> = (0..8).map(|c| h(at + k * 16 + c * 2)).collect();
                let f = |i: usize| q[i] as f32;
                (v3(f(0), f(1), f(2)) * s, vec2(q[3] as u16 as f32, q[4] as u16 as f32) / 65535.0, v3(f(5), f(6), f(7)) / 32000.0)
            }).collect();
            at += nv * 16;
            let t = (0..nt).map(|k| h(at + k * 2) as u16).collect();
            at += nt * 2;
            out.insert(name, Prop { v, t });
        }
        Arc::new(out)
    })
    .clone()
}

/// One of the scanned things of assets/look/props.dat.
pub fn prop(k: &mut Kit, name: &str, at: Affine3A, col: [f32; 3]) {
    let all = props();
    let Some(p) = all.get(name) else { return eprintln!("look: no prop {name}") };
    k.paint(Mat::Props, col);
    k.within(at, |k| {
        let first = k.v.len() as u32;
        for (q, uv, n) in &p.v {
            k.vert(*q, *n);
            k.v.last_mut().unwrap().uv = *uv;
        }
        for t in p.t.chunks_exact(3) {
            k.tri([first + t[0] as u32, first + t[1] as u32, first + t[2] as u32]);
        }
    });
}

// ---- plants ----

/// Where on each card of `plants_a.jpg` something is: left, right, top, bottom.
const LEAF: [[f32; 4]; 16] = [
    [0.178, 0.998, 0.18, 0.977],
    [0.096, 0.998, 0.301, 0.998],
    [0.0, 0.705, 0.127, 0.932],
    [0.035, 0.998, 0.033, 0.891],
    [0.0, 0.893, 0.072, 0.9],
    [0.289, 0.998, 0.064, 0.766],
    [0.0, 0.998, 0.535, 0.998],
    [0.0, 0.895, 0.072, 0.998],
    [0.021, 0.998, 0.471, 0.998],
    [0.0, 0.926, 0.643, 0.998],
    [0.016, 0.998, 0.635, 0.998],
    [0.0, 0.998, 0.078, 0.998],
    [0.0, 0.932, 0.303, 0.998],
    [0.0, 0.949, 0.281, 0.998],
    [0.0, 0.998, 0.607, 0.998],
    [0.0, 0.998, 0.438, 0.998],
];

/// The same for `plants_alp_a.jpg`: sprays of a fir from above and from the
/// side, two whole firs.
const LEAF_ALP: [[f32; 4]; 4] = [
    [0.049, 0.998, 0.18, 0.816],
    [0.047, 0.961, 0.113, 0.867],
    [0.28, 0.72, 0.016, 0.998],
    [0.30, 0.70, 0.018, 0.998],
];

/// A card of the plant sheet around c, half as wide as `u`, half as high as
/// `w`; only the part of it that is not empty.
fn card(k: &mut Kit, c: Vec3, u: Vec3, w: Vec3, cell: u32, n: [Vec3; 4], dark: [f32; 4], flip: bool) {
    let first = k.v.len() as u32;
    let [x0, x1, y0, y1] = (if k.sheet == 1 && (2..6).contains(&cell) { LEAF_ALP[cell as usize - 2] } else { LEAF[cell as usize] }).map(|v| v.clamp(0.02, 0.98));
    let (x, y) = ((cell % 4) as f32 * 0.25, (cell / 4) as f32 * 0.25);
    let (a, b) = if flip { (x1, x0) } else { (x0, x1) };
    for (s, t) in [(a, y1), (b, y1), (b, y0), (a, y0)] {
        // 0..1 along u and w
        let l = (s - 0.02) / 0.96;
        let (l, h) = (if flip { 1.0 - l } else { l }, 1.0 - (t - 0.02) / 0.96);
        let d = |a: f32, b: f32, c: f32, d: f32| (a + (b - a) * l) * (1.0 - h) + (d + (c - d) * l) * h;
        let mut v = Vertex::new2(c + u * (2.0 * l - 1.0) + w * (2.0 * h - 1.0), vec2(x + s * 0.25, y + t * 0.25), Color::new(k.col[0], k.col[1], k.col[2], d(dark[0], dark[1], dark[2], dark[3])));
        v.normal = n[0].lerp(n[1], l).lerp(n[3].lerp(n[2], l), h).normalize_or_zero().extend(0.0);
        k.v.push(v);
    }
    k.tri([first, first + 1, first + 2]);
    k.tri([first, first + 2, first + 3]);
}

/// A tree or bush `h` high. Close, it is made of twigs on limbs; further off
/// of fewer, larger ones.
pub fn tree(k: &mut Kit, foot: Vec3, h: f32, seed: i32, near: bool) {
    let r = |i: i32| dice(seed, i);
    let bush = h < 4.5;
    let wide = h * if bush { 0.42 } else { 0.24 + 0.08 * r(1) };
    // lobes of the crown: middle and radius
    let n = if bush { 3 } else { 7 + (r(2) * 3.0) as i32 };
    let lobes: Vec<(Vec3, f32)> = (0..n).map(|i| {
        let a = i as f32 * 2.4 + r(3) * 6.28;
        let t = i as f32 / (n - 1).max(1) as f32;
        let out = wide * if bush { 0.55 } else { 0.75 * (1.0 - t * 0.85) } * (0.55 + 0.7 * r(10 + i));
        let y = if bush { h * (0.38 + 0.2 * r(20 + i)) } else { h * (0.27 + 0.58 * t) };
        (foot + v3(a.cos() * out, y, a.sin() * out), if bush { h * 0.36 } else { wide * (0.56 - 0.16 * t) * (0.8 + 0.4 * r(40 + i)) })
    }).collect();
    let mid = foot + Vec3::Y * h * if bush { 0.2 } else { 0.5 };
    let hue = r(4);
    let kind = if r(7) < 0.8 || k.sheet == 1 { 0 } else { 4 };
    let kinds = if k.sheet == 1 || kind == 4 { 2.0 } else { 4.0 };
    let tint = if kind == 0 { [0.84 + 0.3 * hue, 0.95 + 0.1 * r(5), 0.70 + 0.2 * r(6)] } else { [0.50 + 0.12 * hue, 0.72 + 0.1 * r(5), 0.62] };
    k.solid = false;
    if near && !bush {
        k.lod = 3;
        k.solid = true;
        if k.sheet == 1 {
            k.paint(Mat::Wood, [0.33, 0.29, 0.24]);
        } else {
            k.paint(Mat::Rubber, [0.36, 0.33, 0.29]);
        }
        k.foot = -999.0;
        let r0 = 0.045 + h * 0.014;
        let lean = v3(r(8) - 0.5, 0.0, r(9) - 0.5) * h * 0.06;
        let top = foot + lean + Vec3::Y * h * 0.72;
        let knee = foot + lean * 0.2 + Vec3::Y * h * 0.3;
        k.cone(foot - Vec3::Y * 0.4, foot + Vec3::Y * 0.35, r0 * 1.7, r0 * 1.1, 8, false);
        k.cone(foot + Vec3::Y * 0.35, knee, r0 * 1.1, r0 * 0.8, 8, false);
        k.cone(knee, top, r0 * 0.8, r0 * 0.2, 7, false);
        k.solid = false;
        for (i, l) in lobes.iter().enumerate() {
            let t = 0.05 + 0.75 * i as f32 / n as f32;
            k.cone(knee.lerp(top, t), l.0, r0 * 0.45, r0 * 0.12, 5, false);
        }
    }
    let up = if bush { 0.0 } else { 0.15 };
    let leaves = |k: &mut Kit, lod: u8, count: usize, size: f32| {
        k.lod = lod;
        for (i, (c, rad)) in lobes.iter().enumerate() {
            for j in 0..count {
                let s = i as i32 * 64 + j as i32 + lod as i32 * 1000;
                // evenly around the lobe
                let y = 1.0 - (j as f32 + 0.5) / count as f32 * if bush { 1.5 } else { 1.8 };
                let a = j as f32 * 2.4 + r(30 + i as i32) * 6.0;
                let q = (1.0 - y * y).max(0.0).sqrt();
                let d = v3(a.cos() * q, y, a.sin() * q);
                let p = *c + d * *rad * (0.62 + 0.34 * r(100 + s));
                let size = size * (0.8 + 0.45 * r(200 + s)) * rad;
                // the twig points outward and a bit down, its face to the sky and out
                let face = (d + v3(r(300 + s) - 0.5, 0.35, r(400 + s) - 0.5) * 0.9).normalize();
                let u = face.cross(v3(r(500 + s) - 0.5, 1.0, r(600 + s) - 0.5)).normalize();
                let w = u.cross(face).normalize();
                let shade = 0.62 + 0.55 * r(700 + s);
                k.paint(Mat::Plants, tint.map(|t| (t * shade * 0.86).min(1.0)));
                let nrm = |q: Vec3| ((q - mid).normalize() * 0.55 + (q - *c).normalize() * 0.6 + Vec3::Y * up).normalize();
                let (u, w) = (u * size, w * size);
                let ns = [nrm(p - u - w), nrm(p + u - w), nrm(p + u + w), nrm(p - u + w)];
                // the inside and the underside of a crown are dark
                let dk = |q: Vec3| {
                    let o = (q - mid) / v3(wide, h * 0.45, wide);
                    ((0.30 + 0.66 * o.length()) * (0.72 + 0.35 * o.y)).clamp(0.12, 1.0)
                };
                let dark = [dk(p - u - w), dk(p + u - w), dk(p + u + w), dk(p - u + w)];
                card(k, p, u, w, kind + (r(800 + s) * kinds) as u32, ns, dark, r(900 + s) > 0.5);
            }
        }
    };
    if near {
        if k.leafy {
            leaves(k, 3, if bush { 30 } else { 34 }, 0.47);
        } else {
            leaves(k, 3, if bush { 13 } else { 17 }, 0.74);
        }
        leaves(k, 4, if bush { 5 } else { 7 }, 1.05);
        leaves(k, 5, 3, 1.25);
    } else {
        leaves(k, WOOD, 2, if bush { 1.3 } else { 1.55 });
        k.woods.push((foot, h, seed));
    }
}

/// A fir `h` high. Close, tiers of boughs around a trunk; further off cards
/// with a whole tree. `k.sheet` is 1.
pub fn fir(k: &mut Kit, foot: Vec3, h: f32, seed: i32, near: bool) {
    let r = |i: i32| dice(seed, i);
    let wide = h * (0.155 + 0.035 * r(1)) + 0.3;
    let hue = 0.86 + 0.22 * r(2);
    let tint = [0.50 * hue + 0.10 * r(3), 0.60 * hue, 0.50 * hue];
    k.solid = false;
    if near {
        k.lod = 3;
        k.solid = true;
        k.paint(Mat::Wood, [0.27, 0.20, 0.15]);
        k.foot = -999.0;
        let r0 = 0.04 + h * 0.011;
        k.cone(foot - Vec3::Y * 0.4, foot + Vec3::Y * 0.3, r0 * 1.5, r0 * 1.05, 8, false);
        k.cone(foot + Vec3::Y * 0.3, foot + Vec3::Y * h * 0.97, r0 * 1.05, r0 * 0.08, 7, false);
        k.solid = false;
        // tiers that begin a little over the ground
        let from = 0.02 + 0.05 * r(4);
        let n = 19;
        for i in 0..n {
            let t = i as f32 / (n - 1) as f32;
            // closer together towards the top
            let y = h * (from + (0.965 - from) * (1.0 - (1.0 - t).powf(1.25)));
            let reach = wide * (1.0 - t).powf(0.80) * (0.62 + 0.38 * (t * 9.0).min(1.0)) + 0.10 * wide;
            let count = if t < 0.6 { 7 } else { 5 };
            for j in 0..count {
                let s = i * 16 + j;
                let a = (j as f32 + 0.35 * r(100 + s)) / count as f32 * std::f32::consts::TAU + i as f32 * 1.1;
                let l = reach * (0.80 + 0.38 * r(200 + s));
                // low boughs hang, high ones rise
                let drop = -0.42 + 0.97 * t * t + 0.2 * (r(300 + s) - 0.5);
                let d = v3(a.cos(), drop, a.sin()).normalize();
                let side = v3(-a.sin(), 0.0, a.cos());
                let face = side.cross(d).normalize();
                let root = foot + Vec3::Y * y;
                let shade = 0.80 + 0.36 * r(400 + s);
                k.paint(Mat::Plants, tint.map(|c| (c * shade).min(1.0)));
                let nr = |o: f32| (d * o + Vec3::Y * 0.75).normalize();
                let u = d * l * 0.5;
                let (n0, n1) = (nr(0.2), nr(0.9));
                let dark = [0.22, 0.86, 0.95, 0.30];
                // one spray lies, one hangs from its middle
                let twist = 0.5 * (r(500 + s) - 0.5);
                let w = (side * twist.cos() + face * twist.sin()) * l * 0.56;
                card(k, root + u, u, w, 2, [n0, n1, n1, n0], dark, false);
                card(k, root + u - face * l * 0.03, u, (face + side * 0.9 * (r(600 + s) - 0.5)).normalize() * l * 0.46, 3, [n0, n1, n1, n0], dark, false);
            }
        }
    }
    let whole = |k: &mut Kit, lod: u8, count: usize, cell: u32| {
        k.lod = lod;
        let a0 = r(9) * 6.28;
        for i in 0..count {
            let a = a0 + i as f32 * std::f32::consts::PI / count as f32;
            let u = v3(a.cos(), 0.0, a.sin()) * h * 0.5 * (wide / h / 0.185).min(1.6);
            let n = v3(-a.sin(), 0.35, a.cos());
            let side = v3(a.cos(), 0.0, a.sin());
            // round, not flat: its normals turn from side to side
            let m = [(n - side * 0.9).normalize(), (n + side * 0.9).normalize(), (Vec3::Y + side * 0.3).normalize(), (Vec3::Y - side * 0.3).normalize()];
            card(k, foot + Vec3::Y * h * 0.49, u, Vec3::Y * h * 0.5, cell, m, [0.42, 0.42, 1.0, 1.0], r(20 + i as i32) > 0.5);
        }
    };
    let cell = 4 + (r(5) < 0.45) as u32;
    k.paint(Mat::Plants, tint);
    if near {
        whole(k, 4, 3, cell);
        whole(k, 5, 2, cell);
    } else {
        whole(k, WOOD, 2, cell);
        k.woods.push((foot, h, -1 - seed.abs()));
    }
}

/// A loose stone `size` large, half in the ground.
pub fn stone(k: &mut Kit, p: Vec3, size: f32, seed: i32, col: [f32; 3]) {
    k.lod = 2;
    k.solid = false;
    let r = |i: i32| dice(seed, i);
    let t = 0.80 + 0.35 * r(50);
    k.paint(Mat::Rock, col.map(|c| c * t));
    k.foot = -999.0;
    let a0 = r(51) * 6.28;
    let (l, w, h) = (size * (0.45 + 0.2 * r(52)), size * (0.32 + 0.14 * r(53)), size * (0.22 + 0.2 * r(54)));
    let ring = |y: f32, e: f32, q: i32| -> Vec<Vec3> {
        (0..6).map(|i| {
            let a = -(i as f32 + 0.5 * r(60 + i + q)) * 1.047;
            let o = e * (0.8 + 0.35 * r(70 + i + q));
            let (s, c) = (a.sin() * w * o, a.cos() * l * o);
            p + v3(c * a0.cos() - s * a0.sin(), y, c * a0.sin() + s * a0.cos())
        }).collect()
    };
    let (low, top) = (ring(-0.25 * h, 1.0, 0), ring(h * 0.8, 0.62, 10));
    let mid = p + Vec3::Y * h;
    let grain = std::mem::replace(&mut k.grain, 1000.0);
    for i in 0..6 {
        let j = (i + 1) % 6;
        k.quad([low[i], low[j], top[j], top[i]]);
        let n = (top[i] - mid).cross(top[j] - mid).normalize_or_zero();
        let q = [mid, top[i], top[j]].map(|p| k.vert(p, n));
        k.tri(q);
    }
    k.grain = grain;
}

/// A herb, a low bush or dry grass seen from a few steps away: two cards
/// across each other.
pub fn herb(k: &mut Kit, p: Vec3, (wide, high): (f32, f32), cell: u32, seed: i32, n: Vec3, tint: [f32; 3]) {
    k.lod = 6;
    k.solid = false;
    let a = dice(seed, 1) * 6.28;
    let up = (n + Vec3::Y).normalize();
    for i in 0..2 {
        let (s, c) = (a + i as f32 * 1.57 + 0.5 * dice(seed, 11 + i)).sin_cos();
        let u = v3(c, -(n.x * c + n.z * s) / n.y.max(0.4), s) * wide * 0.5;
        let w = (Vec3::Y + v3(dice(seed, 5 + i) - 0.5, 0.0, dice(seed, 8 + i) - 0.5) * 0.35) * high * 0.5;
        let t = 0.88 + 0.24 * dice(seed, 14 + i);
        k.paint(Mat::Plants, tint.map(|c| (c * t).min(1.0)));
        card(k, p + w - Vec3::Y * 0.03, u, w, cell, [up; 4], [0.45, 0.45, 1.0, 1.0], dice(seed, 17 + i) > 0.5);
    }
}

/// Where the sheet of plants with firs is leaf and nothing else.
const BLADE: (f32, f32) = (0.1348, 0.4502);

/// A tussock of dry grass, blade by blade, `r` wide and `h` high; only close by.
pub fn tussock(k: &mut Kit, p: Vec3, (r, h): (f32, f32), count: i32, seed: i32, n: Vec3, tint: [f32; 3]) {
    k.lod = 2;
    k.solid = false;
    for i in 0..count {
        let d = |q: i32| dice(seed.wrapping_mul(31) + i, 20 + q);
        let (s, c) = (i as f32 * 2.399 + d(0)).sin_cos();
        let o = v3(c, 0.0, s);
        // the outer ones lie flatter
        let e = d(1).sqrt();
        let lie = 0.15 + 0.95 * e * e;
        let l = h * (0.55 + 0.6 * d(2));
        let foot = p + o * r * 0.35 * e - Vec3::Y * (0.03 + (n.x * c + n.z * s) * r * 0.35 * e / n.y.max(0.4));
        let tip = foot + (o * lie + Vec3::Y + v3(d(3) - 0.5, 0.0, d(4) - 0.5) * 0.5).normalize() * l;
        let w = v3(-s, 0.0, c) * (0.004 + 0.005 * d(5) + 0.008 * h);
        let t = 0.70 + 0.55 * d(6);
        let nrm = (n + Vec3::Y + o * 0.6).normalize().extend(0.0);
        // a spot of the sheet that is one leaf all over
        let at = vec2(BLADE.0, BLADE.1) + vec2(d(7) - 0.5, d(8) - 0.5) * 0.006;
        let first = k.v.len() as u32;
        for (q, dark) in [(foot - w, 0.42), (foot + w, 0.42), (tip, 1.0)] {
            let c = tint.map(|c| (c * t).min(1.0));
            let mut v = Vertex::new2(q, at, Color::new(c[0], c[1], c[2], dark));
            v.normal = nrm;
            k.v.push(v);
        }
        k.mat = Mat::Plants;
        k.tri([first, first + 1, first + 2]);
    }
}

/// A thorny bush of the desert, `r` its half width and `h` its height: twigs,
/// and small leaves over them, thinner here and there.
pub fn thorn(k: &mut Kit, p: Vec3, (r, h): (f32, f32), seed: i32, n: Vec3, tint: [f32; 3]) {
    k.solid = false;
    let put = |k: &mut Kit, q: [Vec3; 3], nrm: Vec3, c: [f32; 3], sky: f32, d: f32, lod: u8| {
        let at = vec2(BLADE.0, BLADE.1) + vec2(d - 0.5, 0.5 - d) * 0.006;
        let first = k.v.len() as u32;
        for q in q {
            let mut v = Vertex::new2(q, at, Color::new(c[0].min(1.0), c[1].min(1.0), c[2].min(1.0), sky));
            v.normal = nrm.extend(0.0);
            k.v.push(v);
        }
        (k.mat, k.lod) = (Mat::Plants, lod);
        k.tri([first, first + 1, first + 2]);
    };
    let count = (150.0 + 210.0 * r) as i32;
    for i in 0..count {
        let d = |q: i32| dice(seed.wrapping_mul(131) + i, 20 + q);
        let (s, c) = (i as f32 * 2.399 + d(0)).sin_cos();
        // evenly over a dome, uneven in its outline
        let up = d(1);
        let side = (1.0 - up * up).sqrt();
        let bulge = 0.72 + 0.40 * dice(seed + (s * 1.9).round() as i32 * 7 + (c * 1.9).round() as i32, 90 + (up * 2.0) as i32);
        let out = v3(c * side, up, s * side);
        let deep = if i % 3 == 0 { 0.62 } else { 0.86 + 0.2 * d(2) };
        let q = p + v3(out.x * r, 0.12 * h + out.y * h * 1.15, out.z * r) * bulge * deep - Vec3::Y * ((n.x * out.x + n.z * out.z) * r * side / n.y.max(0.4));
        let nrm = (out + n * 0.5 + Vec3::Y * 0.2).normalize();
        let t = (0.60 + 0.5 * d(3)) * if i % 3 == 0 { 0.55 } else { 1.0 };
        if i % 5 == 0 {
            // a twig from the middle outwards
            let w = v3(-s, 0.0, c) * 0.010;
            let foot = p - Vec3::Y * 0.05 + v3(c, 0.0, s) * 0.06;
            put(k, [foot - w, foot + w, foot + (q - foot) * 1.14], nrm, [0.72 * t, 0.42 * t, 0.62 * t], 0.6, d(4), 6);
            continue;
        }
        let l = (0.020 + 0.022 * d(5)) * (0.8 + 0.6 * r);
        let u = v3(d(6) - 0.5, d(7) - 0.5, d(8) - 0.5).normalize_or_zero() * l;
        let w = nrm.cross(u).normalize_or_zero() * l * 0.8;
        put(k, [q - u - w * 0.6, q + u - w * 0.4, q + w], nrm, tint.map(|c| c * t), 0.45 + 0.55 * up.max(0.3 * deep), d(4), 6);
    }
}

/// Grass, weeds or a flower: two or three cards standing across each other.
pub fn tuft(k: &mut Kit, p: Vec3, size: f32, cell: u32, seed: i32, n: Vec3, tint: [f32; 3]) {
    // every second one only close by
    k.lod = if dice(seed, 2) < 0.5 { 2 } else { 6 };
    k.solid = false;
    k.paint(Mat::Plants, tint);
    let a = dice(seed, 1) * 6.28;
    let (n_cards, turn, wide) = if k.sheet == 1 { (3, 1.05, 0.34) } else { (2, 1.65, 0.5) };
    for i in 0..n_cards {
        let b = a + i as f32 * turn;
        // its foot follows the slope
        let u = v3(b.cos(), -(n.x * b.cos() + n.z * b.sin()) / n.y.max(0.4), b.sin()) * size * wide;
        let lean = v3(dice(seed, 5 + i) - 0.5, 0.0, dice(seed, 8 + i) - 0.5) * size * 0.3;
        let w = (Vec3::Y * size + lean) * 0.5;
        let up = (n + Vec3::Y).normalize();
        card(k, p + w - Vec3::Y * 0.03, u, w, cell, [up; 4], if k.sheet == 1 { [0.62, 0.62, 1.0, 1.0] } else { [0.4, 0.4, 1.0, 1.0] }, dice(seed, 3 + i) > 0.5);
    }
}

/// A clump of bamboo, `r` wide at its foot and `h` high: culms that lean out
/// and hang over, leaves in sprays along their upper part.
pub fn bamboo(k: &mut Kit, foot: Vec3, r: f32, h: f32, seed: i32) {
    k.solid = false;
    let n = 7 + (r * 5.0) as i32;
    let mid = foot + Vec3::Y * h * 0.55;
    for i in 0..n {
        let d = |c: i32| dice(seed * 53 + i, c);
        let (s, c) = (i as f32 * 2.399 + d(1)).sin_cos();
        let e = ((i as f32 + 0.5) / n as f32).sqrt();
        let (o, l) = (v3(c, 0.0, s), h * (0.72 + 0.38 * d(2)));
        let root = foot + o * r * e;
        let hang = 0.10 + 0.20 * e + 0.12 * d(3);
        let at = |t: f32| root + o * l * hang * t.powf(2.3) + Vec3::Y * l * (t - 0.10 * t * t * t);
        let hue = d(4);
        let culm = [0.33 + 0.16 * hue, 0.40 + 0.08 * hue, 0.15 + 0.04 * hue];
        k.foot = -999.0;
        k.paint(Mat::Wood, culm);
        let g = 0.030 + 0.016 * d(5);
        k.lod = 3;
        for (a, b) in [(0.0f32, 0.4f32), (0.4, 0.72), (0.72, 0.98)] {
            k.cone(at(a) - Vec3::Y * if a == 0.0 { 0.3 } else { 0.0 }, at(b), g * (1.05 - 0.75 * a), g * (1.05 - 0.75 * b), 5, false);
        }
        k.lod = 4;
        k.cone(at(0.0) - Vec3::Y * 0.3, at(0.55), g, g * 0.7, 3, false);
        for (lod, count, size) in [(3u8, 9, 0.62f32), (4, 5, 0.86), (5, 2, 1.5)] {
            k.lod = lod;
            for j in 0..count {
                let q = |c: i32| dice(seed * 53 + i, 20 + lod as i32 * 97 + j * 11 + c);
                let t = 0.26 + 0.74 * (j as f32 + q(0)) / count as f32;
                let a = j as f32 * 2.4 + 6.28 * q(1);
                let w = v3(a.cos(), 0.0, a.sin());
                let p = at(t.min(1.0)) + w * (0.55 - 0.30 * t) * size * 1.2 - Vec3::Y * 0.08;
                // sprays hang outwards
                let u = (w - Vec3::Y * (0.25 + 0.5 * q(2))).normalize();
                let v = (Vec3::Y * 0.7 + v3(-a.sin(), 0.0, a.cos()) * (q(3) - 0.5) * 1.6).normalize();
                let z = size * (0.75 + 0.5 * q(4));
                let nrm = ((p - mid).normalize_or_zero() + Vec3::Y * 0.5).normalize();
                let m = 0.62 + 0.5 * q(5);
                k.paint(Mat::Plants, [1.0 * m, 0.98 * m, 0.52 * m].map(|c| c.min(1.0)));
                let dark = 0.45 + 0.5 * t;
                card(k, p, u * z, v * z * 0.72, (q(6) * 2.0) as u32, [nrm; 4], [dark * 0.7, dark, 1.0, dark], q(7) > 0.5);
            }
        }
    }
}

/// A leaf of lotus, `r` its radius: on the water, or on its stalk over it.
pub fn lotus(k: &mut Kit, p: Vec3, r: f32, seed: i32, tint: [f32; 3]) {
    k.lod = 6;
    k.solid = false;
    let d = |c: i32| dice(seed, c);
    let lean = v3(d(1) - 0.5, 0.0, d(2) - 0.5) * 0.4;
    let n = (Vec3::Y + lean).normalize();
    let cup = if p.y > 0.12 { 0.22 * r } else { 0.0 };
    let t = 0.75 + 0.45 * d(3);
    let mut put = |q: Vec3, sky: f32, e: f32| {
        let at = vec2(BLADE.0, BLADE.1) + vec2(d(4) - 0.5, e - 0.5) * 0.006;
        let c = tint.map(|c| (c * t * (0.85 + 0.3 * e)).min(1.0));
        let mut v = Vertex::new2(q, at, Color::new(c[0], c[1], c[2], sky));
        v.normal = n.extend(0.0);
        k.v.push(v);
        k.v.len() as u32 - 1
    };
    let mid = put(p, 0.7, 0.9);
    const N: u32 = 9;
    let rim: Vec<u32> = (0..=N).map(|i| {
        // (cut in at one place)
        let a = d(5) * 6.28 + 0.12 + 6.04 * i as f32 / N as f32;
        let e = r * (0.92 + 0.16 * dice(seed + i as i32, 6));
        let o = v3(a.cos(), 0.0, a.sin()) * e;
        put(p + o + Vec3::Y * (cup - o.dot(lean)), 1.0, (i % 2) as f32)
    }).collect();
    let stalk = (p.y > 0.12).then(|| [p - v3(0.012, p.y + 0.3, 0.0), p + v3(0.012, -p.y - 0.3, 0.0), p].map(|q| put(q, 0.6, 0.2)));
    k.mat = Mat::Plants;
    for w in rim.windows(2) {
        k.tri([mid, w[1], w[0]]);
    }
    if let Some(s) = stalk {
        k.tri(s);
    }
}
