//! Parts of a cattle ranch: a barn with a broken roof, an elevator for grain,
//! bins of steel, a hay shed, pens and a ring for riders, a bridge, a wind
//! pump, tractor and trailer.
use super::house::{self, gap, plate, wall, Gap, Wall};
pub use super::iron::tone;
use super::kit::{v3, Kit, Mat};
use super::lotus::{prism, ring};
use super::parts::dice;
use macroquad::prelude::*;
use macroquad::math::Affine3A;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// In this look shingles are hay (see `RANCHES`).
pub const HAY: Mat = Mat::Shingle;
pub const RED: [f32; 3] = [0.40, 0.115, 0.075];
pub const WHITE: [f32; 3] = [0.80, 0.78, 0.72];
pub const GREY: [f32; 3] = [0.50, 0.46, 0.41];
pub const TIN: [f32; 3] = [0.62, 0.63, 0.62];
const STONE: [f32; 3] = [0.56, 0.53, 0.46];
/// Shines at night (no blue in it, see fs.glsl).
const SHINE: [f32; 3] = [0.80, 0.66, 0.0];
const STRAW: [f32; 3] = [0.78, 0.66, 0.42];

fn by(x: f32, y: f32, z: f32) -> Affine3A {
    Affine3A::from_translation(v3(x, y, z))
}

fn turn(a: f32) -> Affine3A {
    Affine3A::from_rotation_y(a)
}

/// Slopes on both sides of a ridge along z: corners from the eaves to the
/// ridge, half the length.
fn slopes(k: &mut Kit, line: &[(f32, f32)], b: f32, t: f32, col: [f32; 3], under: [f32; 3]) {
    for s in [1.0f32, -1.0] {
        for (i, w) in line.windows(2).enumerate() {
            // (each one lies a little over the one below)
            let up = 0.03 * i as f32;
            let c = |p: (f32, f32), z: f32| v3(p.0 * s, p.1 + up, z * s);
            k.paint(Mat::Sheet, tone(col, 1.0 - 0.06 * i as f32));
            plate(k, [c(w[0], b), c(w[0], -b), c(w[1], -b), c(w[1], b)], t, (Mat::Plank, under));
        }
    }
    let top = line[line.len() - 1];
    k.paint(Mat::Metal, tone(col, 0.9));
    k.wear = 0.5;
    k.bar(v3(0.0, top.1 + 0.03 * line.len() as f32, -b - 0.02), v3(0.0, top.1 + 0.03 * line.len() as f32, b + 0.02), 0.34, 0.10);
}

/// Windows with a white frame and a cross.
fn pane(k: &mut Kit, g: &Gap, z: f32) {
    k.fine(1, |k| {
        k.paint(Mat::Plank, WHITE);
        let (a, b, c, d) = (g.x0, g.x1, g.y0, g.y1);
        for (lo, hi) in [((a - 0.1, c - 0.1), (b + 0.1, c + 0.02)), ((a - 0.1, d - 0.02), (b + 0.1, d + 0.1)), ((a - 0.1, c + 0.02), (a + 0.02, d - 0.02)), ((b - 0.02, c + 0.02), (b + 0.1, d - 0.02))] {
            k.block(v3(lo.0, lo.1, z + 0.004), v3(hi.0, hi.1, z + 0.045), 0.006);
        }
        let m = (a + b) * 0.5;
        k.block(v3(m - 0.02, c + 0.02, z - 0.07), v3(m + 0.02, d - 0.02, z - 0.03), 0.0);
        k.block(v3(a + 0.02, (c + d) * 0.5 - 0.02, z - 0.066), v3(b - 0.02, (c + d) * 0.5 + 0.02, z - 0.034), 0.0);
    });
}

/// A door of boards with crossed braces, hung on a rail; it stands at z.
fn sliding(k: &mut Kit, x0: f32, x1: f32, h: f32, z: f32, col: [f32; 3], lean: f32) {
    k.within(by(0.0, 0.0, z) * Affine3A::from_rotation_z(lean), |k| {
        k.paint(Mat::Wood, col);
        k.block(v3(x0, 0.10, 0.0), v3(x1, h, 0.055), 0.008);
        k.paint(Mat::Plank, WHITE);
        for (y0, y1) in [(0.12, 0.30), (h * 0.5 - 0.09, h * 0.5 + 0.09), (h - 0.20, h - 0.02)] {
            k.block(v3(x0 + 0.02, y0, 0.05), v3(x1 - 0.02, y1, 0.085), 0.006);
        }
        for (a, b) in [(0.22, h * 0.5), (h * 0.5, h - 0.11)] {
            k.bar(v3(x0 + 0.1, a, 0.062), v3(x1 - 0.1, b, 0.062), 0.035, 0.14);
        }
    });
}

/// A bulb in a tin shade hung up at `p`, `much` as bright as a lantern.
pub fn bulb(k: &mut Kit, p: Vec3, much: f32) {
    k.fine(1, |k| {
        k.paint(Mat::Metal, [0.16, 0.20, 0.17]);
        k.wear = 0.3;
        k.cone(p, p - Vec3::Y * 0.24, 0.012, 0.012, 5, true);
        k.lathe(p - Vec3::Y * 0.42, Vec3::Y, &[(0.0, 0.10), (0.17, 0.0), (0.185, 0.0), (0.05, 0.19), (0.0, 0.20)], 12);
        k.paint(Mat::Rubber, SHINE);
        k.lathe(p - Vec3::Y * 0.42, Vec3::Y, &[(0.0, -0.04), (0.045, -0.02), (0.055, 0.03), (0.04, 0.08), (0.0, 0.10)], 9);
    });
    let q = k.at.transform_point3(p - Vec3::Y * 0.45);
    k.lamps.push((q, much));
}

/// Pole with a lamp that lights the ring to x.
pub fn flood(k: &mut Kit, h: f32) {
    k.paint(Mat::Wood, tone(GREY, 0.6));
    k.cone(v3(0.0, -0.7, 0.0), v3(0.0, h, 0.0), 0.14, 0.10, 10, true);
    k.paint(Mat::Metal, tone(TIN, 0.7));
    k.bar(v3(0.0, h - 0.35, 0.0), v3(0.5, h - 0.2, 0.0), 0.05, 0.05);
    k.within(by(0.55, h - 0.25, 0.0) * Affine3A::from_rotation_z(-0.6), |k| {
        k.block(v3(-0.10, -0.24, -0.34), v3(0.10, 0.24, 0.34), 0.02);
        k.paint(Mat::Rubber, SHINE);
        k.block(v3(0.095, -0.20, -0.30), v3(0.115, 0.20, 0.30), 0.0);
    });
    for (x, m) in [(3.0f32, 3.0f32), (8.0, 3.5), (12.5, 2.5)] {
        let q = k.at.transform_point3(v3(x, 3.4, 0.0));
        k.lamps.push((q, m));
    }
}

/// Poles that carry a wire, from the first foot to the last.
pub fn poles(k: &mut Kit, feet: &[Vec3]) {
    const H: f32 = 9.4;
    for (i, p) in feet.iter().enumerate() {
        let d = (feet[(i + 1).min(feet.len() - 1)] - feet[i.saturating_sub(1)]).with_y(0.0).normalize();
        let o = v3(-d.z, 0.0, d.x);
        k.foot = p.y;
        k.paint(Mat::Wood, tone(GREY, 0.55 + 0.1 * dice(i as i32, 5)));
        k.cone(*p - Vec3::Y * 0.8, *p + Vec3::Y * H, 0.15, 0.10, 10, true);
        k.paint(Mat::Plank, tone(GREY, 0.6));
        k.bar(*p + v3(0.0, H - 0.5, 0.0) - o * 0.85, *p + v3(0.0, H - 0.5, 0.0) + o * 0.85, 0.09, 0.12);
        k.paint(Mat::Glass, [0.35, 0.5, 0.2]);
        for e in [-0.75f32, 0.75] {
            k.cone(*p + v3(0.0, H - 0.45, 0.0) + o * e, *p + v3(0.0, H - 0.27, 0.0) + o * e, 0.045, 0.035, 7, true);
        }
    }
    k.paint(Mat::Metal, [0.07, 0.07, 0.07]);
    for w in feet.windows(2) {
        let d = (w[1] - w[0]).with_y(0.0).normalize();
        let o = v3(-d.z, 0.0, d.x);
        k.fine(1, |k| for e in [-0.75f32, 0.75] {
            let (a, b) = (w[0] + Vec3::Y * (H - 0.28) + o * e, w[1] + Vec3::Y * (H - 0.28) + o * e);
            let at = |t: f32| a.lerp(b, t) - Vec3::Y * a.distance(b) * 0.022 * 4.0 * t * (1.0 - t);
            for i in 0..10 {
                k.cone(at(i as f32 / 10.0), at((i + 1) as f32 / 10.0), 0.010, 0.010, 3, false);
            }
        });
    }
}

/// Landing of boards into a pond, along x from 0, its deck at 0.
pub fn landing(k: &mut Kit, l: f32, bed: &dyn Fn(f32) -> f32) {
    let n = (l / 2.4).ceil() as usize;
    for i in 0..=n {
        let x = 0.15 + (l - 0.3) * i as f32 / n as f32;
        for s in [-1.0f32, 1.0] {
            k.paint(Mat::Wood, tone(GREY, 0.6));
            k.cone(v3(x, bed(x) - 0.4, s * 0.72), v3(x, 0.30 + 0.12 * dice(i as i32, s as i32), s * 0.72), 0.085, 0.075, 8, true);
        }
        k.paint(Mat::Plank, tone(GREY, 0.7));
        k.bar(v3(x, -0.10, -0.62), v3(x, -0.10, 0.62), 0.08, 0.10);
    }
    let m = (l / 0.21) as i32;
    for i in 0..m {
        k.paint(Mat::Wood, tone(GREY, 0.75 + 0.4 * dice(i, 91)));
        let x = l * i as f32 / m as f32;
        k.block(v3(x + 0.008, -0.05, -0.62 - 0.05 * dice(i, 92)), v3(x + l / m as f32 - 0.008, -0.004 * dice(i, 93), 0.62 + 0.05 * dice(i, 94)), 0.0);
    }
}

pub const BARN: (f32, f32) = (7.0, 14.0);
/// The aisle: half its width, its height; the loft: its floor.
pub const AISLE: (f32, f32) = (3.2, 4.8);
pub const LOFT: f32 = 5.35;

/// Height of the barn's roof over a place this far from its middle.
fn gambrel(x: f32) -> f32 {
    let x = x.abs();
    if x < 4.9 { 12.3 - x / 4.9 * 2.9 } else { 9.4 - (x - 4.9) / 2.1 * 3.8 }
}

/// Barn with a broken roof, its ridge along z; one flies through it below and
/// through the loft. Its floor is at 0, the foot goes down to `low`.
pub fn barn(k: &mut Kit, low: f32) {
    let (a, b) = BARN;
    let from = k.v.len();
    let foot = k.at.translation.y;
    for side in 0..2 {
        k.within(turn(PI * side as f32) * by(-a, 0.0, b), |k| {
            let door = gap(a, 5.8, -1.0 + low, 5.95 - low, 0.0);
            let loft = gap(a, 5.2, 5.85, 3.35, 0.0);
            let eyes = [gap(2.55, 0.9, 6.4, 1.1, 0.0), gap(2.0 * a - 2.55, 0.9, 6.4, 1.1, 0.0)];
            k.paint(Mat::Stone, STONE);
            wall(k, Wall { len: 2.0 * a, thick: 0.42, gaps: &[door], broken: 0.0, round: 0.0 }, &|_| low, &|_| 0.62);
            k.paint(Mat::Wood, RED);
            let g = [door, loft, eyes[0], eyes[1]];
            k.within(by(0.0, 0.0, -0.05), |k| wall(k, Wall { len: 2.0 * a, thick: 0.16, gaps: &g, broken: 0.0, round: 0.0 }, &|_| 0.60, &|x| gambrel(x - a) - 0.02));
            for e in &eyes {
                pane(k, e, -0.05);
            }
            // boards round the gates, white
            k.paint(Mat::Plank, WHITE);
            for g in [door, loft] {
                let y0 = g.y0.max(0.64);
                for (lo, hi) in [((g.x0 - 0.2, y0), (g.x0, g.y1)), ((g.x1, y0), (g.x1 + 0.2, g.y1)), ((g.x0 - 0.26, g.y1), (g.x1 + 0.26, g.y1 + 0.22))] {
                    k.block(v3(lo.0, lo.1, -0.045), v3(hi.0, hi.1, 0.0), 0.008);
                }
            }
            for x in [0.0, 2.0 * a - 0.2] {
                k.block(v3(x, 0.64, -0.046), v3(x + 0.2, 5.3, -0.002), 0.008);
            }
            k.block(v3(0.22, 5.28, -0.044), v3(2.0 * a - 0.22, 5.46, -0.006), 0.008);
            k.paint(Mat::Metal, [0.25, 0.22, 0.19]);
            k.wear = 0.7;
            k.bar(v3(0.7, 5.14, 0.10), v3(2.0 * a - 0.7, 5.14, 0.10), 0.06, 0.10);
            sliding(k, 0.95, 3.85, 5.0, 0.06, tone(RED, 0.92), 0.0);
            sliding(k, 2.0 * a - 3.85, 2.0 * a - 0.95, 5.0, 0.06, tone(RED, 1.05), if side == 1 { -0.012 } else { 0.0 });
        });
        k.within(turn(PI * side as f32 + FRAC_PI_2) * by(-b + 0.42, 0.0, a), |k| {
            let l = 2.0 * b - 0.84;
            let g: Vec<Gap> = (0..6).map(|i| gap(l * (i as f32 + 0.5) / 6.0, 0.95, 1.9, 1.05, 0.0)).collect();
            k.paint(Mat::Stone, STONE);
            wall(k, Wall { len: l, thick: 0.42, gaps: &[], broken: 0.0, round: 0.0 }, &|_| low, &|_| 0.62);
            k.paint(Mat::Wood, tone(RED, 0.96));
            k.within(by(0.0, 0.0, -0.05), |k| wall(k, Wall { len: l, thick: 0.16, gaps: &g, broken: 0.0, round: 0.0 }, &|_| 0.60, &|_| 5.55));
            for g in &g {
                pane(k, g, -0.05);
            }
        });
    }
    k.weather(from, Mat::Wood, foot, foot + 9.0);
    slopes(k, &[(7.5, 4.84), (4.9, 9.54), (0.0, 12.44)], b + 0.55, 0.10, TIN, tone(GREY, 0.8));
    // floor of the loft on beams and posts, frames of the roof
    k.paint(Mat::Plank, tone(GREY, 0.95));
    k.block(v3(-a + 0.25, 5.15, -b + 0.25), v3(a - 0.25, LOFT, b - 0.25), 0.0);
    k.paint(Mat::Stone, tone([0.50, 0.46, 0.40], 0.9));
    k.block(v3(-a + 0.45, low, -b + 0.45), v3(a - 0.45, 0.02, b - 0.45), 0.0);
    let n = 7;
    for i in 0..n {
        let z = mix(-b + 1.1, b - 1.1, i as f32 / (n - 1) as f32);
        k.paint(Mat::Plank, tone(GREY, 0.75));
        k.bar(v3(-a + 0.24, 5.0, z), v3(a - 0.24, 5.0, z), 0.22, 0.28);
        for s in [-1.0f32, 1.0] {
            k.paint(Mat::Wood, tone(GREY, 0.8));
            k.block(v3(s * 3.45 - 0.12, 0.03, z - 0.12), v3(s * 3.45 + 0.12, 4.86, z + 0.12), 0.012);
            k.paint(Mat::Plank, tone(GREY, 0.7));
            k.bar(v3(s * 3.5, 3.9, z), v3(s * 4.6, 4.9, z), 0.09, 0.12);
            k.bar(v3(s * 6.6, LOFT, z), v3(s * 4.72, 9.15, z), 0.10, 0.20);
            k.bar(v3(s * 4.8, 9.1, z), v3(0.0, 12.08, z), 0.10, 0.20);
            k.bar(v3(s * 5.6, 7.6, z), v3(s * 3.4, 9.75, z), 0.06, 0.14);
            // stalls
            if i + 1 < n {
                let l = (2.0 * b - 2.2) / (n - 1) as f32;
                k.paint(Mat::Plank, tone(GREY, 0.9 + 0.15 * dice(i as i32, 7)));
                for (j, y) in [0.35f32, 0.72, 1.09, 1.46].into_iter().enumerate() {
                    if dice(i as i32 * 9 + j as i32, (s * 3.0) as i32) > 0.08 {
                        k.bar(v3(s * 3.60, y, z + 0.05), v3(s * 3.60, y, z + l - 0.05), 0.04, 0.17);
                    }
                }
                k.bar(v3(s * 3.62, 0.95, z), v3(s * 6.7, 0.95, z), 0.05, 1.5);
            }
        }
    }
    // hay above at the sides, some below
    for i in 0..5 {
        for s in [-1.0f32, 1.0] {
            let r = |c: i32| dice(i * 2 + (s > 0.0) as i32, 40 + c);
            let z = -10.4 + 5.2 * i as f32;
            for j in 0..1 + (r(1) * 2.99) as i32 {
                bales(k, v3(s * (4.7 + 0.25 * j as f32), LOFT + 0.01 + 0.46 * j as f32, z + 0.3 * (r(2) - 0.5)), 3 - j, 60 + i * 7 + j);
            }
        }
    }
    // the hood over the hay door, its beam
    k.paint(Mat::Plank, tone(GREY, 0.7));
    k.bar(v3(0.0, 11.75, b - 0.4), v3(0.0, 11.75, b + 2.3), 0.16, 0.24);
    k.paint(Mat::Metal, [0.22, 0.20, 0.18]);
    k.fine(1, |k| {
        k.cone(v3(0.0, 11.64, b + 2.0), v3(0.0, 10.7, b + 2.0), 0.012, 0.012, 5, false);
        k.tube(v3(-0.06, 10.6, b + 2.0), v3(0.06, 10.6, b + 2.0), 0.16, 12);
    });
    for s in [1.0f32, -1.0] {
        k.paint(Mat::Sheet, tone(TIN, 0.95));
        let c = |x: f32, y: f32, z: f32| v3(x * s, y, z);
        let q = [c(1.7, 11.5, b + 0.56), c(0.0, 12.52, b + 2.6), c(0.0, 12.52, b + 0.56)];
        // (a leaf with three corners: closed all round)
        let low = q.map(|p| p - Vec3::Y * 0.08);
        let mut tri = |a: Vec3, b: Vec3, c: Vec3| { let n = (b - a).cross(c - a).normalize(); let i = [a, b, c].map(|p| k.vert(p, n)); k.tri(i) };
        let (q, low) = if s > 0.0 { (q, low) } else { ([q[1], q[0], q[2]], [low[1], low[0], low[2]]) };
        tri(q[0], q[2], q[1]);
        tri(low[0], low[1], low[2]);
        for i in 0..3 {
            let j = (i + 1) % 3;
            tri(q[i], q[j], low[j]);
            tri(q[i], low[j], low[i]);
        }
    }
    for z in [-8.6f32, 0.0, 8.6] {
        bulb(k, v3(0.0, 4.87, z), 1.3);
    }
    // cupola
    k.paint(Mat::Plank, WHITE);
    k.block(v3(-0.85, 11.4, -0.85), v3(0.85, 13.75, 0.85), 0.02);
    k.fine(1, |k| for s in 0..4 {
        k.within(turn(FRAC_PI_2 * s as f32), |k| for j in 0..6 {
            k.paint(Mat::Plank, tone(GREY, 0.6));
            k.block(v3(-0.55, 12.75 + 0.14 * j as f32, 0.852), v3(0.55, 12.83 + 0.14 * j as f32, 0.90), 0.0);
        });
    });
    k.paint(Mat::Sheet, tone(TIN, 0.9));
    k.within(turn(PI * 0.25), |k| k.cone(v3(0.0, 13.75, 0.0), v3(0.0, 14.95, 0.0), 1.62, 0.03, 4, true));
    vane(k, 14.9);
}

/// Weather vane.
fn vane(k: &mut Kit, y: f32) {
    k.paint(Mat::Metal, [0.10, 0.09, 0.08]);
    k.wear = 0.4;
    k.cone(v3(0.0, y, 0.0), v3(0.0, y + 1.3, 0.0), 0.022, 0.018, 6, true);
    k.fine(1, |k| {
        k.bar(v3(-0.42, y + 0.55, 0.0), v3(0.42, y + 0.55, 0.0), 0.02, 0.02);
        k.bar(v3(0.0, y + 0.553, -0.42), v3(0.0, y + 0.553, 0.42), 0.02, 0.02);
        k.within(by(0.0, y + 1.02, 0.0) * turn(0.7), |k| k.slab(&[(-0.75, -0.02), (-0.35, -0.02), (0.55, -0.05), (0.55, -0.16), (0.85, 0.0), (0.55, 0.16), (0.55, 0.05), (-0.35, 0.05), (-0.75, 0.26)], -0.012, 0.012));
    });
}

/// Small bales in `n` rows across x, three along z, in two layers.
pub fn bales(k: &mut Kit, p: Vec3, n: i32, seed: i32) {
    for i in 0..n {
        for j in 0..3 {
            let r = |c: i32| dice(seed * 31 + i * 5 + j, c);
            k.paint(HAY, tone(STRAW, 0.80 + 0.35 * r(1)));
            let c = v3(p.x + (i as f32 - (n - 1) as f32 * 0.5) * 0.52, p.y + 0.225, p.z + (j as f32 - 1.0) * 1.06);
            k.within(Affine3A::from_translation(c) * turn(0.05 * (r(2) - 0.5)), |k| k.block(v3(-0.245, -0.215, -0.50), v3(0.245, 0.215, 0.50), 0.05));
        }
    }
}

/// A large square bale, 2.4 m along z.
fn big_bale(k: &mut Kit, p: Vec3, seed: i32) {
    let r = |c: i32| dice(seed, c);
    k.paint(HAY, tone(STRAW, 0.72 + 0.38 * r(1)));
    k.within(Affine3A::from_translation(p) * turn(0.03 * (r(2) - 0.5)), |k| {
        k.block(v3(-0.60, 0.0, -1.18), v3(0.60, 0.885, 1.18), 0.06);
        k.paint(Mat::Rubber, [0.10, 0.22, 0.36]);
        k.fine(1, |k| for x in [-0.42f32, -0.14, 0.14, 0.42] {
            for s in [-1.0f32, 1.0] {
                k.block(v3(x - 0.008, 0.05, s * 1.18 - 0.012), v3(x + 0.008, 0.84, s * 1.18 + 0.012), 0.0);
            }
        });
    });
}

/// A round bale lying on its side, its axis along x.
pub fn round_bale(k: &mut Kit, seed: i32) {
    let r = 0.78 + 0.08 * dice(seed, 1);
    k.paint(HAY, tone(STRAW, 0.66 + 0.40 * dice(seed, 2)));
    k.foot = -999.0;
    k.lathe(v3(-0.62, r - 0.05, 0.0), Vec3::X, &[(0.0, 0.03), (r * 0.5, 0.0), (r - 0.10, 0.02), (r, 0.12), (r + 0.02, 0.62), (r, 1.12), (r - 0.10, 1.22), (r * 0.5, 1.24), (0.0, 1.21)], 26);
}

pub const SHED: (f32, f32, f32) = (6.6, 15.0, 5.6);

/// Roof on posts, 30 m along z; bales stacked in it leave a way through.
pub fn hay_shed(k: &mut Kit, low: f32) {
    let (a, b, h) = SHED;
    let n = 6;
    for i in 0..=n {
        let z = mix(-b, b, i as f32 / n as f32);
        for s in [-1.0f32, 1.0] {
            k.paint(Mat::Wood, tone(GREY, 0.72));
            k.cone(v3(s * a, low, z), v3(s * a, h, z), 0.17, 0.15, 10, true);
            k.paint(Mat::Plank, tone(GREY, 0.85));
            k.bar(v3(s * (a - 0.1), h - 1.3, z), v3(s * (a - 1.5), h + 0.18, z), 0.06, 0.16);
        }
        k.paint(Mat::Plank, tone(GREY, 0.9));
        // truss
        k.bar(v3(-a - 0.3, h + 0.10, z), v3(a + 0.3, h + 0.10, z), 0.09, 0.24);
        for s in [-1.0f32, 1.0] {
            k.bar(v3(s * (a + 0.5), h + 0.16, z), v3(0.0, h + 2.02, z), 0.085, 0.20);
            k.bar(v3(s * 0.05, h + 1.9, z), v3(s * a * 0.36, h + 0.22, z), 0.06, 0.12);
            k.bar(v3(s * a * 0.36, h + 0.2, z), v3(s * a * 0.66, h + 0.74, z), 0.06, 0.12);
        }
    }
    slopes(k, &[(a + 1.0, h + 0.20), (0.0, h + 2.38)], b + 0.7, 0.07, tone(TIN, 0.92), tone(GREY, 0.75));
    for z in [-9.0f32, 0.0, 9.0] {
        bulb(k, v3(0.0, h - 0.02, z), 1.2);
    }
    // stacks on both sides, higher at the back
    let mut s0 = 0;
    for s in [-1.0f32, 1.0] {
        for j in 0..11 {
            let z = -b + 1.7 + 2.62 * j as f32;
            let deep = if (s, j) == (1.0, 4) || (s, j) == (1.0, 5) { 0 } else { 2 };
            for i in 0..deep {
                let up = [4.9f32, 3.4][i] - 1.7 * (noise(j as f32 * 0.5 + 9.0 * s) + 0.3).max(0.0) * (i + 1) as f32 * 0.8;
                for l in 0..(up.max(0.9) / 0.9) as i32 {
                    s0 += 1;
                    big_bale(k, v3(s * (a - 0.85 - 1.24 * i as f32), 0.0 + 0.89 * l as f32, z), 300 + s0);
                }
            }
        }
    }
}

fn noise(x: f32) -> f32 {
    crate::places::noise2(x, 3.7, 71.0)
}

/// An elevator for grain as they stood along every branch line: a tall crib of
/// planks with a head on it, beside it a drive with a scale. One flies through
/// the drive along z.
pub fn elevator(k: &mut Kit, low: f32) {
    let (a, b, h) = (4.9, 5.6, 17.5);
    let from = k.v.len();
    let foot = k.at.translation.y;
    k.paint(Mat::Concrete, [0.52, 0.50, 0.46]);
    k.block(v3(-a - 0.25, low, -b - 0.25), v3(a + 0.25, 0.45, b + 0.25), 0.04);
    let paint = [0.47, 0.17, 0.12];
    k.paint(Mat::Plank, paint);
    k.block(v3(-a, 0.40, -b), v3(a, h, b), 0.03);
    k.block(v3(-2.2, h - 0.5, -b + 0.4), v3(2.2, h + 6.4, b - 0.4), 0.03);
    // gable ends below the shoulders
    for s in [-1.0f32, 1.0] {
        k.within(by(0.0, 0.0, 0.0), |k| k.slab(&[(s * 2.0, h - 0.4), (s * (a - 0.02), h - 0.4), (s * (a - 0.02), h + 0.05), (s * 2.0, h + 1.95)], -b + 0.02, b - 0.02));
    }
    for s in [1.0f32, -1.0] {
        k.paint(Mat::Sheet, tone(TIN, 0.9));
        let c = |x: f32, y: f32, z: f32| v3(x * s, y, z * s);
        plate(k, [c(a + 0.35, h - 0.05, b + 0.3), c(a + 0.35, h - 0.05, -b - 0.3), c(2.22, h + 2.02, -b - 0.3), c(2.22, h + 2.02, b + 0.3)], 0.08, (Mat::Plank, GREY));
    }
    slopes(k, &[(2.75, h + 6.25), (0.0, h + 7.75)], b, 0.08, tone(TIN, 0.94), GREY);
    k.paint(Mat::Plank, paint);
    k.slab(&[(-2.18, h + 6.3), (2.18, h + 6.3), (0.0, h + 7.52)], -b + 0.42, b - 0.42);
    // corner boards, seams and small windows
    k.paint(Mat::Plank, WHITE);
    for (x, z) in [(-a, -b), (a, -b), (-a, b), (a, b)] {
        k.block(v3(x - 0.12, 0.5, z - 0.12), v3(x + 0.12, h - 0.3, z + 0.12), 0.01);
    }
    for (x, y, z) in [(0.0, h + 4.6, 1.0f32), (0.0, h + 4.6, -1.0), (2.6, 9.0, 1.0), (-1.0, 13.0, -1.0)] {
        let d = if y > h { b - 0.4 } else { b };
        k.paint(Mat::Plank, WHITE);
        k.block(v3(x - 0.55, y - 0.65, z * d - 0.04), v3(x + 0.55, y + 0.65, z * d + 0.04), 0.01);
        k.paint(Mat::Glass, [0.4, 0.5, 0.2]);
        for (u, w) in [(-0.24f32, -0.3f32), (0.24, -0.3), (-0.24, 0.3), (0.24, 0.3)] {
            k.block(v3(x + u - 0.19, y + w - 0.25, z * d - 0.055), v3(x + u + 0.19, y + w + 0.25, z * d + 0.055), 0.0);
        }
    }
    // the drive: posts, walls of boards, a roof
    let (x0, x1, l, e) = (-a - 6.9, -a, 8.0, 5.5);
    k.paint(Mat::Concrete, [0.50, 0.48, 0.44]);
    k.block(v3(x0 - 0.1, low, -l), v3(x1 - 0.27, 0.03, l), 0.02);
    k.paint(Mat::Plank, tone(paint, 0.95));
    k.block(v3(x0 - 0.16, 0.0, -l + 0.1), v3(x0, e + 0.1, l - 0.1), 0.01);
    for s in [-1.0f32, 1.0] {
        // boards over the gates
        let z = s * (l - 0.1);
        k.slab(&[(x0 - 0.16, 5.05), (x1 - 0.01, 5.05), (x1 - 0.01, e + 1.95), (x0 - 0.16, e + 0.08)], z - 0.07, z + 0.07);
        k.block(v3(x0 + 0.01, 0.04, z - 0.09), v3(x0 + 0.42, 5.02, z + 0.09), 0.01);
        k.block(v3(x1 - 0.42, 0.04, z - 0.09), v3(x1 - 0.02, 5.02, z + 0.09), 0.01);
    }
    for i in 0..4 {
        let z = mix(-l + 2.0, l - 2.0, i as f32 / 3.0);
        k.paint(Mat::Plank, tone(GREY, 0.8));
        k.bar(v3(x0 + 0.02, 5.22, z), v3(x1 - 0.02, 5.22, z), 0.16, 0.26);
    }
    k.paint(Mat::Sheet, tone(TIN, 0.86));
    plate(k, [v3(x0 - 0.7, e + 0.02, -l - 0.4), v3(x0 - 0.7, e + 0.02, l + 0.4), v3(x1 - 0.01, e + 2.16, l + 0.4), v3(x1 - 0.01, e + 2.16, -l - 0.4)].map(|p| p), 0.08, (Mat::Plank, GREY));
    for z in [-6.0f32, 2.0] {
        bulb(k, v3((x0 + x1) * 0.5, 5.09 + if z > 0.0 { 0.0 } else { 0.0 }, z), 1.2);
    }
    // a spout for lorries on the far side, a chute of tin
    k.paint(Mat::Metal, TIN);
    k.wear = 0.6;
    k.pipe(&[v3(a - 0.2, 10.5, 1.2), v3(a + 1.6, 9.0, 1.2), v3(a + 2.6, 5.9, 1.2)], 0.17, 12);
    k.weather(from, Mat::Plank, foot, foot + h + 6.0);
    k.ladder(v3(a - 1.3, 0.45, b + 0.02), h - 1.0);
}

/// Bin of corrugated steel for grain, `r` and `h` its wall.
pub fn bin(k: &mut Kit, r: f32, h: f32, low: f32, seed: i32) {
    k.paint(Mat::Concrete, [0.55, 0.53, 0.49]);
    prism(k, &ring(20, r + 0.45), low, 0.22);
    let col = tone(TIN, 0.92 + 0.14 * dice(seed, 1));
    k.paint(Mat::Metal, col);
    k.wear = 0.22 + 0.25 * dice(seed, 2);
    let mut shape = vec![(0.0, 0.2), (r, 0.2)];
    let n = (h / 0.82) as usize;
    for i in 1..n {
        let y = 0.2 + (h - 0.2) * i as f32 / n as f32;
        shape.extend([(r, y - 0.05), (r + 0.045, y - 0.03), (r + 0.045, y + 0.03), (r, y + 0.05)]);
    }
    shape.extend([(r, h - 0.05), (r + 0.16, h - 0.10), (r + 0.16, h - 0.04), (0.55, h + r * 0.50), (0.55, h + r * 0.50 + 0.35), (0.0, h + r * 0.50 + 0.42)]);
    k.lathe(Vec3::ZERO, Vec3::Y, &shape, 32);
    // ribs of the roof, stiffeners of the wall
    k.fine(1, |k| for i in 0..16 {
        let (s, c) = (TAU * (i as f32 + 0.5) / 16.0).sin_cos();
        k.paint(Mat::Metal, tone(col, 0.92));
        k.bar(v3(s * (r + 0.06), h + 0.02, c * (r + 0.06)), v3(s * 0.6, h + r * 0.50 + 0.01, c * 0.6), 0.04, 0.06);
        k.bar(v3(s * (r + 0.05), 0.3, c * (r + 0.05)), v3(s * (r + 0.05), h - 0.12, c * (r + 0.05)), 0.06, 0.05);
    });
    k.paint(Mat::Metal, tone(col, 0.8));
    k.block(v3(-0.45, 0.75, r - 0.12), v3(0.45, 2.15, r + 0.12), 0.02);
    k.within(turn(1.1), |k| k.ladder(v3(0.0, 0.22, r + 0.02), h - 0.1));
}

/// Three bins in a row along x, 11 m apart, and the leg that fills them: a tower
/// of angle steel with a bridge over all of them.
pub fn bins(k: &mut Kit, low: f32) {
    for i in 0..3 {
        k.within(by(11.0 * i as f32, 0.0, 0.0), |k| bin(k, 4.3, [8.2, 9.0, 8.2][i], low, 70 + i as i32));
    }
    let (x, w, top) = (-8.6f32, 1.15f32, 21.0f32);
    k.paint(Mat::Concrete, [0.50, 0.48, 0.45]);
    k.block(v3(x - 1.7, low, -1.7), v3(x + 1.7, 0.25, 1.7), 0.03);
    let steel = tone(TIN, 0.85);
    let c = [(-w, -w), (w, -w), (w, w), (-w, w)];
    k.paint(Mat::Metal, steel);
    k.wear = 0.4;
    for (cx, cz) in c {
        k.bar(v3(x + cx, 0.2, cz), v3(x + cx, top, cz), 0.12, 0.12);
    }
    let n = 9;
    for i in 0..n {
        let (y0, y1) = (0.3 + (top - 0.4) * i as f32 / n as f32, 0.3 + (top - 0.4) * (i + 1) as f32 / n as f32);
        for s in 0..4 {
            let (p, q) = (c[s], c[(s + 1) % 4]);
            k.bar(v3(x + p.0, y1, p.1), v3(x + q.0, y1, q.1), 0.07, 0.07);
            let (p, q) = if i % 2 == 0 { (p, q) } else { (q, p) };
            k.bar(v3(x + p.0, y0, p.1), v3(x + q.0, y1, q.1), 0.05, 0.05);
        }
    }
    // the two trunks of the leg, its head
    k.paint(Mat::Metal, tone(TIN, 1.05));
    for z in [-0.42f32, 0.42] {
        k.block(v3(x - 0.22, 0.24, z - 0.17), v3(x + 0.22, top + 0.6, z + 0.17), 0.01);
    }
    k.block(v3(x - 0.45, top + 0.5, -0.95), v3(x + 0.45, top + 1.7, 0.95), 0.12);
    k.deck(v3(x - 1.5, top - 0.18, -1.5), v3(x + 1.5, top, 1.5));
    k.rail(&[v3(x - 1.45, top, -1.45), v3(x + 1.45, top, -1.45), v3(x + 1.45, top, 1.45), v3(x - 1.45, top, 1.45), v3(x - 1.45, top, -1.45)]);
    // spouts from the head to the bins
    k.paint(Mat::Metal, tone(TIN, 0.95));
    for i in 0..3 {
        let to = v3(11.0 * i as f32, [8.2, 9.0, 8.2][i] + 4.3 * 0.5 + 0.38, 0.0);
        k.tube(v3(x + 0.35, top + 0.75 - 0.32 * i as f32, 0.3 * (i as f32 - 1.0)), to, 0.14, 10);
    }
}

/// Silo of staves with hoops, a dome of tin; chute and ladder at its side.
pub fn silo(k: &mut Kit, r: f32, h: f32, low: f32) {
    let from = k.v.len();
    let foot = k.at.translation.y;
    k.paint(Mat::Concrete, [0.60, 0.575, 0.52]);
    k.lathe(Vec3::ZERO, Vec3::Y, &[(0.0, low), (r + 0.25, low), (r + 0.25, 0.3), (r, 0.32), (r, h * 0.33), (r, h * 0.66), (r, h), (0.0, h)], 32);
    k.weather(from, Mat::Concrete, foot, foot + h);
    k.paint(Mat::Metal, [0.33, 0.27, 0.23]);
    k.wear = 0.8;
    k.fine(1, |k| for i in 0..(h / 0.95) as i32 {
        let y = 0.7 + 0.95 * i as f32;
        k.lathe(v3(0.0, y, 0.0), Vec3::Y, &[(r - 0.01, 0.0), (r + 0.022, 0.0), (r + 0.022, 0.035), (r - 0.01, 0.035)], 32);
    });
    k.paint(Mat::Metal, tone(TIN, 0.95));
    k.wear = 0.35;
    let mut dome = vec![(0.0, h - 0.02), (r + 0.10, h - 0.02), (r + 0.10, h + 0.08)];
    dome.extend((1..=6).map(|i| { let a = FRAC_PI_2 * i as f32 / 6.0; ((r + 0.06) * a.cos(), h + 0.08 + r * 0.72 * a.sin()) }));
    k.lathe(Vec3::ZERO, Vec3::Y, &dome, 28);
    k.within(turn(0.6), |k| {
        k.paint(Mat::Metal, tone(TIN, 0.8));
        k.tube(v3(0.0, 1.9, r + 0.40), v3(0.0, h + 0.5, r + 0.40), 0.42, 14);
    });
}

/// Fence of boards for cattle, 1.6 m high, along a line on the ground.
pub fn rails(k: &mut Kit, line: &[Vec2], g: &dyn Fn(f32, f32) -> f32, seed: i32) {
    let mut last: Option<Vec3> = None;
    let mut n = 0;
    for (i, w) in line.windows(2).enumerate() {
        let m = (w[0].distance(w[1]) / 2.4).round().max(1.0) as usize;
        for j in (i > 0) as usize..=m {
            let q = w[0].lerp(w[1], j as f32 / m as f32);
            let p = v3(q.x, g(q.x, q.y), q.y);
            n += 1;
            let r = |c: i32| dice(seed * 1000 + n, c) - 0.5;
            k.foot = p.y;
            k.paint(Mat::Wood, tone(GREY, 0.85 + 0.3 * (r(9) + 0.5)));
            k.cone(p - Vec3::Y * 0.4, p + v3(r(1) * 0.07, 1.72 + 0.14 * r(2), r(3) * 0.07), 0.095, 0.08, 8, true);
            if let Some(a) = last {
                let d = (p - a).normalize();
                let o = d.cross(Vec3::Y).normalize() * if n % 2 == 0 { 0.10 } else { 0.135 };
                for (e, y) in [0.32f32, 0.66, 1.0, 1.36].into_iter().enumerate() {
                    if r(20 + e as i32) < -0.47 {
                        continue;
                    }
                    k.paint(Mat::Plank, tone(GREY, 0.88 + 0.34 * (r(10 + e as i32) + 0.5)));
                    k.bar(a + Vec3::Y * (y + 0.05 * r(4 + e as i32)) + o - d * 0.10, p + Vec3::Y * (y + 0.05 * r(14 + e as i32)) + o + d * 0.10, 0.038, 0.17);
                }
            }
            last = Some(p);
        }
    }
}

/// Barbed wire on steel and wooden posts.
pub fn wire(k: &mut Kit, line: &[Vec2], g: &dyn Fn(f32, f32) -> f32, seed: i32) {
    let mut last: Option<Vec3> = None;
    let mut n = 0;
    for w in line.windows(2) {
        let m = (w[0].distance(w[1]) / 4.2).round().max(1.0) as usize;
        for j in last.is_some() as usize..=m {
            let q = w[0].lerp(w[1], j as f32 / m as f32);
            let p = v3(q.x, g(q.x, q.y), q.y);
            n += 1;
            let r = |c: i32| dice(seed * 1000 + n, c) - 0.5;
            k.foot = p.y;
            k.paint(Mat::Wood, tone(GREY, 0.8 + 0.3 * r(9)));
            k.cone(p - Vec3::Y * 0.4, p + v3(r(1) * 0.12, 1.22 + 0.14 * r(2), r(3) * 0.12), 0.055, 0.045, 6, true);
            if let Some(a) = last {
                k.paint(Mat::Metal, [0.30, 0.25, 0.22]);
                k.fine(1, |k| for y in [0.4f32, 0.72, 1.08] {
                    k.cone(a + Vec3::Y * y, p + Vec3::Y * y, 0.006, 0.006, 3, false);
                });
            }
            last = Some(p);
        }
    }
}

/// Gate of pipes between two posts, `w` wide along x, turned open.
pub fn pen_gate(k: &mut Kit, w: f32, open: f32) {
    k.paint(Mat::Wood, tone(GREY, 0.8));
    for x in [0.0, w] {
        k.cone(v3(x, -0.5, 0.0), v3(x, 2.05, 0.0), 0.13, 0.11, 9, true);
    }
    k.within(by(0.17, 0.0, 0.0) * turn(open), |k| {
        k.paint(Mat::Metal, [0.42, 0.13, 0.09]);
        k.wear = 0.5;
        let l = w - 0.34;
        for y in [0.3f32, 0.62, 0.94, 1.26, 1.5] {
            k.cone(v3(0.0, y, 0.0), v3(l, y, 0.0), 0.026, 0.026, 7, true);
        }
        for x in [0.0, l * 0.5, l] {
            k.cone(v3(x, 0.25, 0.0), v3(x, 1.55, 0.0), 0.03, 0.03, 7, true);
        }
    });
}

/// Trough of concrete along x for feed, `l` long.
pub fn bunk(k: &mut Kit, l: f32, seed: i32) {
    k.paint(Mat::Concrete, tone([0.58, 0.56, 0.51], 0.9 + 0.2 * dice(seed, 1)));
    for (z0, z1, y) in [(-0.45, -0.31, 0.62), (0.31, 0.45, 0.50)] {
        k.block(v3(0.0, -0.3, z0), v3(l, y, z1), 0.02);
    }
    k.block(v3(0.0, -0.3, -0.31), v3(l, 0.20, 0.31), 0.0);
    k.paint(HAY, tone(STRAW, 0.7));
    k.block(v3(0.3, 0.19, -0.27), v3(l * (0.5 + 0.4 * dice(seed, 2)), 0.30, 0.27), 0.05);
}

/// Round tank for cattle to drink from.
pub fn tank(k: &mut Kit, r: f32) {
    k.paint(Mat::Metal, tone(TIN, 0.85));
    k.wear = 0.55;
    k.foot = -999.0;
    k.lathe(Vec3::ZERO, Vec3::Y, &[(0.0, -0.1), (r, -0.1), (r, 0.18), (r + 0.03, 0.21), (r, 0.24), (r, 0.42), (r + 0.03, 0.45), (r, 0.48), (r, 0.68), (r + 0.03, 0.70), (r - 0.03, 0.71), (r - 0.03, 0.58), (0.0, 0.58)], 24);
    k.paint(Mat::Glass, [0.2, 0.25, 0.2]);
    k.lathe(Vec3::ZERO, Vec3::Y, &[(0.0, 0.585), (r - 0.05, 0.585), (r - 0.05, 0.60), (0.0, 0.60)], 24);
}

/// Wind pump: a tower of angle steel, the wheel with its vanes, a tail.
pub fn windpump(k: &mut Kit, h: f32, turned: f32) {
    let w = |y: f32| mix(1.35, 0.16, y / h);
    let c = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    k.paint(Mat::Metal, tone(TIN, 0.7));
    k.wear = 0.6;
    for (x, z) in c {
        k.bar(v3(x * w(-0.4), -0.4, z * w(-0.4)), v3(x * w(h), h, z * w(h)), 0.075, 0.075);
    }
    let n = 5;
    for i in 0..n {
        let (y0, y1) = (h * i as f32 / n as f32 + 0.1, h * (i + 1) as f32 / n as f32 - 0.15);
        for s in 0..4 {
            let (p, q) = (c[s], c[(s + 1) % 4]);
            let at = |p: (f32, f32), y: f32| v3(p.0 * w(y), y, p.1 * w(y));
            k.bar(at(p, y1), at(q, y1), 0.05, 0.05);
            k.fine(1, |k| {
                k.cone(at(p, y0), at(q, y1), 0.012, 0.012, 4, false);
                k.cone(at(q, y0), at(p, y1), 0.012, 0.012, 4, false);
            });
        }
    }
    k.paint(Mat::Plank, tone(GREY, 0.8));
    k.block(v3(-0.75, h - 1.35, -0.75), v3(0.75, h - 1.27, 0.75), 0.0);
    k.paint(Mat::Metal, tone(TIN, 0.75));
    k.cone(v3(0.0, 0.0, 0.0), v3(0.0, h + 0.25, 0.0), 0.03, 0.03, 6, true);
    k.within(by(0.0, h + 0.45, 0.0) * turn(turned), |k| {
        k.block(v3(-0.16, -0.25, -0.35), v3(0.16, 0.22, 0.35), 0.04);
        k.bar(v3(0.0, 0.0, 0.2), v3(0.0, 0.0, 0.72), 0.08, 0.08);
        k.bar(v3(0.0, 0.0, -0.3), v3(0.0, 0.1, -2.5), 0.05, 0.05);
        k.paint(Mat::Metal, [0.58, 0.20, 0.14]);
        k.within(turn(FRAC_PI_2), |k| k.slab(&[(2.0, -0.42), (3.4, -0.62), (3.4, 0.82), (2.0, 0.55)], -0.01, 0.01));
        let r = 1.55f32;
        k.paint(Mat::Metal, tone(TIN, 0.95));
        for i in 0..18 {
            if i == 5 || i == 12 {
                continue;
            }
            k.within(by(0.0, 0.0, 0.62) * Affine3A::from_rotation_z(TAU * i as f32 / 18.0) * Affine3A::from_translation(v3(0.0, 0.0, 0.0)), |k| {
                let q = [v3(-0.11, 0.55, -0.06), v3(0.11, 0.55, 0.06), v3(0.25, r, 0.13), v3(-0.25, r, -0.13)];
                k.quad(q);
                k.quad([q[1], q[0], q[3], q[2]].map(|p| p - Vec3::Z * 0.006));
                k.bar(v3(0.0, 0.05, 0.0), v3(0.0, 0.6, 0.0), 0.025, 0.025);
            });
        }
        k.fine(1, |k| for (q, w) in [(0.72f32, 0.03f32), (1.32, 0.03)] {
            k.lathe(v3(0.0, 0.0, 0.60), Vec3::Z, &[(q - w, -0.012), (q, -0.012), (q, 0.012), (q - w, 0.012), (q - w, -0.012)], 36);
        });
        k.lathe(v3(0.0, 0.0, 0.52), Vec3::Z, &[(0.0, 0.0), (0.15, 0.0), (0.15, 0.2), (0.0, 0.22)], 12);
    });
}

/// Bridge of riveted steel for one lane, along x from 0 to `l`, its deck at 0;
/// one flies through between its trusses.
pub const TRUSS: (f32, f32) = (2.95, 5.6);
pub fn truss(k: &mut Kit, l: f32, low: &dyn Fn(f32) -> f32) {
    let (w, h) = TRUSS;
    let n = (l / 4.2).round() as usize;
    let x = |i: usize| l * i as f32 / n as f32;
    let col = [0.36, 0.27, 0.21];
    for e in [0.0, l] {
        // abutments of stone
        k.paint(Mat::Stone, STONE);
        let d = if e == 0.0 { (-1.6, 0.45) } else { (-0.45, 1.6) };
        k.block(v3(e + d.0, low(e) - 1.5, -w - 0.75), v3(e + d.1, -0.52, w + 0.75), 0.03);
        k.block(v3(e + if e == 0.0 { -1.6 } else { 0.32 }, -0.52, -w - 0.75), v3(e + if e == 0.0 { -0.32 } else { 1.6 }, -0.02, w + 0.75), 0.02);
    }
    k.paint(Mat::Metal, col);
    k.wear = 0.85;
    for s in [-1.0f32, 1.0] {
        let z = s * (w + 0.18);
        let p = |i: usize, up: bool| v3(x(i), if up { h } else { -0.28 }, z);
        k.girder(p(0, false), p(n, false), 0.20, 0.30);
        k.girder(p(1, true), p(n - 1, true), 0.22, 0.28);
        k.girder(p(0, false), p(1, true), 0.22, 0.28);
        k.girder(p(n - 1, true), p(n, false), 0.28, 0.22);
        for i in 1..n {
            k.bar(p(i, false), p(i, true), 0.16, 0.16);
            // ties fall towards the middle
            if i != n / 2 {
                let j = if i < n / 2 { i + 1 } else { i - 1 };
                for o in [-0.06f32, 0.06] {
                    k.bar(p(i, true) + Vec3::Z * o, p(j, false) + Vec3::Z * o, 0.025, 0.09);
                }
            }
            k.fine(1, |k| for up in [false, true] {
                k.block(p(i, up) - v3(0.30, 0.24, 0.02) - Vec3::Z * s * 0.13, p(i, up) + v3(0.30, 0.24, 0.02) - Vec3::Z * s * 0.13, 0.006);
            });
        }
        // rail
        k.paint(Mat::Plank, tone(GREY, 0.9));
        for y in [0.55f32, 1.0] {
            k.bar(v3(0.3, y, s * (w + 0.02)), v3(l - 0.3, y, s * (w + 0.02)), 0.05, 0.16);
        }
        k.paint(Mat::Metal, col);
        k.wear = 0.85;
    }
    for i in 1..n {
        k.bar(v3(x(i), h, -w), v3(x(i), h, w), 0.14, 0.18);
        if i + 1 < n {
            k.fine(1, |k| for s in [-1.0f32, 1.0] {
                k.bar(v3(x(i), h - 0.02 - 0.03 * s, -s * w), v3(x(i + 1), h - 0.02 - 0.03 * s, s * w), 0.05, 0.05);
            });
        }
    }
    for i in 0..=n {
        k.girder(v3(x(i).clamp(0.12, l - 0.12), -0.40, -w - 0.1), v3(x(i).clamp(0.12, l - 0.12), -0.40, w + 0.1), 0.16, 0.26);
    }
    // stringers and planks, some of them gone
    k.paint(Mat::Plank, tone(GREY, 0.7));
    for z in [-1.9f32, -0.65, 0.65, 1.9] {
        k.bar(v3(-0.28, -0.17, z), v3(l + 0.28, -0.17, z), 0.14, 0.18);
    }
    let m = (l / 0.27) as i32;
    for i in 0..m {
        let r = |c: i32| dice(i, 880 + c);
        if r(1) < 0.015 {
            continue;
        }
        k.paint(Mat::Wood, tone(GREY, 0.75 + 0.45 * r(2)));
        let x0 = l * i as f32 / m as f32;
        k.block(v3(x0 + 0.01, -0.079, -w + 0.12 + 0.05 * r(3)), v3(x0 + l / m as f32 - 0.01, -0.004 - 0.008 * r(4), w - 0.12 - 0.05 * r(5)), 0.0);
    }
}

/// Gate over the drive: two pairs of logs and a beam with a board; along x.
pub fn portal(k: &mut Kit, w: f32, h: f32) {
    for s in [-1.0f32, 1.0] {
        for (j, x) in [s * w, s * (w + 0.62)].into_iter().enumerate() {
            k.paint(Mat::Wood, tone([0.42, 0.31, 0.22], 0.9 + 0.12 * j as f32));
            k.cone(v3(x, -0.6, 0.0), v3(x, h + 0.2 - 0.9 * j as f32, 0.0), 0.21, 0.17, 12, true);
        }
        k.bar(v3(s * w, h - 1.5, 0.0), v3(s * (w + 0.62), h - 1.5, 0.0), 0.10, 0.14);
        k.paint(Mat::Stone, STONE);
        k.block(v3(s * (w + 0.31) - 0.72, -0.4, -0.5), v3(s * (w + 0.31) + 0.72, 1.05, 0.5), 0.06);
    }
    k.paint(Mat::Wood, [0.40, 0.29, 0.20]);
    k.cone(v3(-w - 0.9, h + 0.36, 0.0), v3(w + 0.9, h + 0.36, 0.0), 0.19, 0.17, 12, true);
    k.paint(Mat::Metal, [0.10, 0.085, 0.075]);
    k.wear = 0.7;
    // horns of iron on it
    for s in [-1.0f32, 1.0] {
        let p = [(0.12, 0.62), (0.5, 0.60), (0.9, 0.72), (1.2, 1.0), (1.32, 1.32)].map(|(x, y): (f32, f32)| v3(s * x, h + y, 0.0));
        for (i, q) in p.windows(2).enumerate() {
            k.cone(q[0], q[1], 0.09 - 0.02 * i as f32, 0.07 - 0.02 * i as f32, 8, true);
        }
    }
    k.block(v3(-0.16, h + 0.50, -0.06), v3(0.16, h + 0.78, 0.06), 0.05);
}

/// Chutes of the ring with a box for the speaker over them: 4 boxes along x, each
/// 3.4 m; below the box one flies through.
pub fn chutes(k: &mut Kit) {
    let l = 3.0;
    let post = |k: &mut Kit, x: f32, z: f32, h: f32| {
        k.paint(Mat::Wood, tone(GREY, 0.75));
        k.cone(v3(x, -0.5, z), v3(x, h, z), 0.13, 0.12, 9, true);
    };
    for s in [-1.0f32, 1.0] {
        for i in 0..3 {
            let (x0, x1) = (s * (l + 0.25 + 2.6 * i as f32), s * (l + 0.25 + 2.6 * (i + 1) as f32));
            for x in [x0, x1] {
                if i == 0 || x == x1 {
                    for z in [-0.55f32, 0.55] {
                        post(k, x, z, 2.0);
                    }
                }
            }
            for z in [-0.72f32, 0.72] {
                for (j, y) in [0.35f32, 0.75, 1.15, 1.6].into_iter().enumerate() {
                    k.paint(Mat::Plank, tone(if j == 3 { WHITE } else { GREY }, 0.9 + 0.2 * dice(i * 7 + j as i32, (z * 10.0) as i32)));
                    k.bar(v3(x0.min(x1) + 0.02, y, z), v3(x0.max(x1) - 0.02, y, z), 0.045, 0.22);
                }
            }
        }
    }
    // the box on four posts
    for x in [-l, l] {
        for z in [-1.5f32, 1.5] {
            post(k, x, z, 7.25);
        }
        for s in [-1.0f32, 1.0] {
            k.paint(Mat::Plank, tone(GREY, 0.8));
            k.bar(v3(x * 1.05, 3.2, s * 1.5), v3(x * 1.05, 4.7, s * 0.3), 0.06, 0.14);
        }
    }
    k.paint(Mat::Plank, tone(GREY, 0.95));
    k.block(v3(-l - 0.3, 4.75, -1.85), v3(l + 0.3, 4.95, 1.85), 0.01);
    k.paint(Mat::Plank, WHITE);
    let u = 4.94;
    for s in [-1.0f32, 1.0] {
        k.block(v3(-l - 0.22, u, s * 1.72 - 0.05), v3(l + 0.22, u + 1.05, s * 1.72 + 0.05), 0.01);
        k.block(v3(s * (l + 0.17) - 0.05, u, -1.66), v3(s * (l + 0.17) + 0.05, u + 1.05, 1.66), 0.01);
    }
    k.paint(Mat::Plank, RED);
    k.block(v3(-l - 0.24, u + 0.35, 1.765), v3(l + 0.24, u + 0.75, 1.80), 0.006);
    k.paint(Mat::Sheet, tone(TIN, 0.92));
    plate(k, [v3(-l - 0.8, 7.2, 2.4), v3(l + 0.8, 7.2, 2.4), v3(l + 0.8, 7.75, -2.4), v3(-l - 0.8, 7.75, -2.4)], 0.07, (Mat::Plank, GREY));
    for x in [-1.5f32, 1.5] {
        bulb(k, v3(x, 4.75, 0.0), 1.1);
    }
    k.stairs(v3(-l - 4.6, 0.0, -2.6), v3(-l - 0.35, 4.95, -2.6), 0.9);
    k.paint(Mat::Plank, tone(GREY, 0.95));
    k.block(v3(-l - 0.36, 4.75, -3.1), v3(-l + 0.9, 4.95, -1.86), 0.0);
}

/// Rows of benches, along x, that look to z; 5 steps.
pub fn stand(k: &mut Kit, l: f32, seed: i32) {
    let n = (l / 2.8).round() as usize;
    for i in 0..=n {
        let x = l * i as f32 / n as f32;
        k.paint(Mat::Metal, tone(TIN, 0.6));
        k.wear = 0.6;
        k.bar(v3(x, 0.15, 0.3), v3(x, 2.35, -3.6), 0.07, 0.12);
        for (z, y) in [(-0.6f32, 0.62f32), (-2.1, 1.47), (-3.5, 2.28)] {
            k.bar(v3(x, -0.3, z), v3(x, y, z), 0.07, 0.07);
        }
    }
    for j in 0..5 {
        let (z, y) = (-0.15 - 0.78 * j as f32, 0.46 + 0.44 * j as f32);
        for (o, d, up) in [(0.0f32, 0.26f32, 0.0f32), (0.36, 0.24, -0.24)] {
            k.paint(Mat::Plank, tone(GREY, 0.85 + 0.35 * dice(seed + j, (o * 9.0) as i32)));
            k.block(v3(-0.25, y + up, z + o - d * 0.5), v3(l + 0.25, y + up + 0.045, z + o + d * 0.5), 0.006);
        }
        k.paint(Mat::Metal, tone(TIN, 0.6));
        for i in 0..=n {
            let x = l * i as f32 / n as f32;
            k.bar(v3(x, y - 0.26, z), v3(x, y, z), 0.05, 0.05);
        }
    }
}

fn wheel(k: &mut Kit, c: Vec3, r: f32, w: f32, col: [f32; 3]) {
    k.paint(Mat::Rubber, [0.055; 3]);
    k.lathe(c - Vec3::X * w * 0.5, Vec3::X, &[(0.0, 0.02), (r * 0.55, 0.02), (r * 0.62, 0.0), (r * 0.94, 0.0), (r, w * 0.14), (r, w * 0.86), (r * 0.94, w), (r * 0.62, w), (r * 0.55, w - 0.02), (0.0, w - 0.02)], 24);
    k.paint(Mat::Metal, col);
    k.wear = 0.6;
    k.lathe(c - Vec3::X * (w * 0.5 + 0.012), Vec3::X, &[(0.0, 0.0), (r * 0.2, 0.0), (r * 0.24, 0.05), (r * 0.52, 0.02), (r * 0.52, w + 0.004), (r * 0.24, w - 0.026), (r * 0.2, w + 0.024), (0.0, w + 0.024)], 18);
    if r > 0.6 {
        // lugs
        k.paint(Mat::Rubber, [0.05; 3]);
        k.fine(1, |k| for i in 0..20 {
            let (s, q) = (TAU * i as f32 / 20.0).sin_cos();
            let (s2, q2) = (TAU * (i as f32 + 0.55) / 20.0).sin_cos();
            let e = if i % 2 == 0 { 1.0 } else { -1.0 };
            k.bar(c + v3(e * w * 0.44, s * (r + 0.005), q * (r + 0.005)), c + v3(0.0, s2 * (r + 0.005), q2 * (r + 0.005)), 0.05, 0.05);
        });
    }
}

/// An old tractor, 3.3 m along z, nose to z.
pub fn tractor(k: &mut Kit, col: [f32; 3]) {
    for s in [-1.0f32, 1.0] {
        wheel(k, v3(s * 0.82, 0.70, -0.75), 0.72, 0.36, [0.70, 0.62, 0.40]);
        wheel(k, v3(s * 0.62, 0.38, 1.35), 0.39, 0.17, [0.70, 0.62, 0.40]);
        k.paint(Mat::Metal, col);
        k.wear = 0.6;
        // mudguards
        let p: Vec<(f32, f32)> = (0..=8).map(|i| { let a = 0.35 + 2.0 * i as f32 / 8.0; (a.cos() * 0.86, a.sin() * 0.86) }).collect();
        k.within(by(s * 0.80, 0.70, -0.75) * turn(-FRAC_PI_2), |k| for w in p.windows(2) {
            k.bar(v3(w[0].0, w[0].1, 0.0), v3(w[1].0, w[1].1, 0.0), 0.34, 0.025);
        });
    }
    k.paint(Mat::Metal, [0.13, 0.12, 0.11]);
    k.wear = 0.7;
    k.bar(v3(-0.62, 0.70, -0.75), v3(0.62, 0.70, -0.75), 0.24, 0.24);
    k.bar(v3(-0.52, 0.40, 1.35), v3(0.52, 0.40, 1.35), 0.09, 0.11);
    k.block(v3(-0.17, 0.42, -0.95), v3(0.17, 0.95, 1.55), 0.04);
    k.paint(Mat::Metal, col);
    k.wear = 0.55;
    k.block(v3(-0.25, 0.92, 0.05), v3(0.25, 1.38, 1.55), 0.10);
    k.paint(Mat::Metal, [0.10; 3]);
    k.block(v3(-0.21, 0.70, 1.53), v3(0.21, 1.30, 1.60), 0.02);
    k.cone(v3(0.16, 1.36, 0.95), v3(0.16, 2.05, 0.95), 0.035, 0.035, 8, true);
    k.bar(v3(0.0, 1.05, 0.10), v3(0.0, 1.52, -0.28), 0.04, 0.04);
    k.within(by(0.0, 1.54, -0.30) * Affine3A::from_rotation_x(-0.75), |k| k.lathe(Vec3::ZERO, Vec3::Y, &[(0.175, -0.012), (0.205, -0.012), (0.205, 0.012), (0.175, 0.012), (0.175, -0.012)], 18));
    k.bar(v3(0.0, 0.9, -0.95), v3(0.0, 1.12, -1.05), 0.10, 0.05);
    k.paint(Mat::Metal, col);
    k.block(v3(-0.23, 1.10, -1.25), v3(0.23, 1.16, -0.85), 0.03);
    k.block(v3(-0.23, 1.15, -1.28), v3(0.23, 1.42, -1.23), 0.03);
}

/// Trailer for cattle, 6.4 m along z, on two axles.
pub fn trailer(k: &mut Kit, col: [f32; 3]) {
    for s in [-1.0f32, 1.0] {
        for z in [-0.65f32, 0.35] {
            wheel(k, v3(s * 1.02, 0.36, z), 0.37, 0.22, [0.6; 3]);
        }
        k.paint(Mat::Metal, tone(col, 0.9));
        k.wear = 0.45;
        k.block(v3(s * 1.05 - 0.17, 0.78, -1.2), v3(s * 1.05 + 0.17, 0.83, 0.9), 0.02);
        k.paint(Mat::Metal, col);
        // boards with slits between them
        for (y0, y1) in [(0.62f32, 1.28f32), (1.42, 1.62), (1.76, 2.32)] {
            k.block(v3(s * 0.88 - 0.02, y0, -3.2), v3(s * 0.88 + 0.02, y1, 3.0), 0.008);
        }
        for i in 0..8 {
            let z = -3.17 + 0.88 * i as f32;
            k.block(v3(s * 0.915 - 0.02, 0.56, z - 0.03), v3(s * 0.915 + 0.02, 2.36, z + 0.03), 0.0);
        }
    }
    k.paint(Mat::Metal, tone(col, 0.8));
    k.block(v3(-0.92, 0.50, -3.2), v3(0.92, 0.60, 3.0), 0.01);
    k.block(v3(-0.95, 2.33, -3.24), v3(0.95, 2.40, 3.05), 0.02);
    k.block(v3(-0.86, 0.61, 2.94), v3(0.86, 2.32, 3.0), 0.01);
    k.block(v3(-0.86, 0.61, -3.2), v3(0.86, 1.5, -3.15), 0.01);
    for s in [-1.0f32, 1.0] {
        k.bar(v3(s * 0.7, 0.52, 3.0), v3(0.0, 0.52, 4.3), 0.08, 0.10);
    }
    k.cone(v3(0.0, -0.05, 4.1), v3(0.0, 0.75, 4.1), 0.035, 0.035, 8, true);
}

/// House of the ranch: boards painted white, a porch along its front (z).
pub fn homestead(k: &mut Kit, low: f32) {
    let from = k.v.len();
    let foot = k.at.translation.y;
    let (a, b, e) = (6.2f32, 4.0f32, 3.6f32);
    k.paint(Mat::Stone, STONE);
    k.block(v3(-a - 0.1, low, -b - 0.1), v3(a + 0.1, 0.35, b + 0.1), 0.02);
    for side in 0..4 {
        let (l, d) = if side % 2 == 0 { (a, b) } else { (b - 0.18, a) };
        k.within(turn(FRAC_PI_2 * side as f32) * by(-l, 0.0, d), |k| {
            let g: Vec<Gap> = match side {
                0 => vec![gap(2.2, 1.3, 1.2, 1.5, 0.0), gap(4.3, 1.3, 1.2, 1.5, 0.0), gap(6.6, 1.05, 0.38, 2.3, 0.0), gap(9.6, 1.9, 1.2, 1.5, 0.0)],
                2 => vec![gap(3.0, 1.1, 1.3, 1.3, 0.0), gap(9.0, 1.1, 1.3, 1.3, 0.0)],
                _ => vec![gap(l, 1.2, 1.2, 1.5, 0.0), gap(l, 0.9, 4.2, 1.1, 0.0)],
            };
            k.paint(Mat::Plank, WHITE);
            let top = |x: f32| if side % 2 == 0 { e } else { e + (l - (x - l).abs()) * 0.72 + 0.1 };
            wall(k, Wall { len: 2.0 * l, thick: 0.18, gaps: &g, broken: 0.0, round: 0.0 }, &|_| 0.34, &top);
            for (i, g) in g.iter().enumerate() {
                house::window(k, g, [0.30, 0.36, 0.31], None, g.y0 < 0.5, 40 + side * 7 + i as i32);
            }
        });
    }
    k.weather(from, Mat::Plank, foot, foot + 4.0);
    // floors, or one sees through it
    k.paint(Mat::Plank, tone(GREY, 0.6));
    k.block(v3(-a + 0.2, 0.3, -b + 0.2), v3(a - 0.2, 0.42, b - 0.2), 0.0);
    k.block(v3(-a + 0.2, e - 0.25, -b + 0.2), v3(a - 0.2, e - 0.1, b - 0.2), 0.0);
    k.within(turn(FRAC_PI_2), |k| slopes(k, &[(b + 0.5, e - 0.22), (0.0, e + b * 0.72 + 0.14)], a + 0.45, 0.09, [0.36, 0.40, 0.38], tone(WHITE, 0.9)));
    // porch
    for x in [-3.0f32, 3.0] {
        bulb(k, v3(x, 3.05, b + 1.4), 0.9);
    }
    let z = b + 2.5;
    k.paint(Mat::Plank, tone(GREY, 0.85));
    k.block(v3(-a, 0.12, b + 0.1), v3(a, 0.30, z), 0.01);
    k.paint(Mat::Stone, STONE);
    for i in 0..5 {
        let x = -a + 0.3 + (2.0 * a - 0.6) * i as f32 / 4.0;
        k.paint(Mat::Stone, STONE);
        k.block(v3(x - 0.2, low, z - 0.42), v3(x + 0.2, 0.12, z - 0.02), 0.01);
        k.paint(Mat::Wood, WHITE);
        k.block(v3(x - 0.075, 0.30, z - 0.3), v3(x + 0.075, 2.76, z - 0.15), 0.012);
        if i < 4 && i != 2 {
            k.paint(Mat::Plank, WHITE);
            let l = (2.0 * a - 0.6) / 4.0;
            k.bar(v3(x + 0.08, 1.1, z - 0.22), v3(x + l - 0.08, 1.1, z - 0.22), 0.06, 0.08);
            k.fine(1, |k| for j in 0..12 {
                let q = x + 0.2 + (l - 0.4) * j as f32 / 11.0;
                k.bar(v3(q, 0.30, z - 0.22), v3(q, 1.07, z - 0.22), 0.03, 0.03);
            });
        }
    }
    k.paint(Mat::Plank, WHITE);
    k.bar(v3(-a, 2.86, z - 0.22), v3(a, 2.86, z - 0.22), 0.12, 0.2);
    k.paint(Mat::Sheet, [0.34, 0.38, 0.36]);
    plate(k, [v3(-a - 0.3, 2.95, z + 0.3), v3(a + 0.3, 2.95, z + 0.3), v3(a + 0.3, 3.52, b + 0.01), v3(-a - 0.3, 3.52, b + 0.01)], 0.07, (Mat::Plank, WHITE));
    k.paint(Mat::Stone, tone(STONE, 0.95));
    k.block(v3(a + 0.02, low, -1.0), v3(a + 0.95, e + b * 0.72 + 1.5, 0.35), 0.03);
}

/// Loading ramp for cattle: up along x to 1.2 m, boards on both sides.
pub fn ramp(k: &mut Kit) {
    let l = 5.2;
    k.paint(Mat::Plank, tone(GREY, 0.85));
    k.slab(&[(0.0, -0.3), (l, -0.3), (l, 1.2), (0.0, 0.02)], -0.75, 0.75);
    for s in [-1.0f32, 1.0] {
        for i in 0..4 {
            let x = 0.1 + (l - 0.2) * i as f32 / 3.0;
            k.paint(Mat::Wood, tone(GREY, 0.75));
            k.cone(v3(x, -0.5, s * 0.90), v3(x, 1.75 + 1.18 * x / l, s * 0.90), 0.09, 0.08, 8, true);
        }
        for y in [0.35f32, 0.75, 1.15, 1.55] {
            k.paint(Mat::Plank, tone(GREY, 0.95));
            k.bar(v3(0.0, y, s * 0.78), v3(l, y + 1.18, s * 0.78), 0.04, 0.22);
        }
    }
    k.fine(1, |k| for i in 0..12 {
        let x = 0.3 + 0.42 * i as f32;
        k.block(v3(x, 0.02 + 1.18 * x / l, -0.7), v3(x + 0.05, 0.06 + 1.18 * x / l, 0.7), 0.0);
    });
}
