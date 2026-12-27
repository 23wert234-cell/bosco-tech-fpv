//! What a small town on a canal between limestone hills is built of: white
//! houses with stepped gables under grey tiles, roofs with raised corners,
//! humped bridges, a gallery over the water, a pagoda, garden walls with
//! round gates. All of it made up, in the manner of southern China.
use super::house::{self, gap, plate, Gap, Wall};
use super::kit::*;
use super::parts::dice;
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const LIME: [f32; 3] = [0.90, 0.88, 0.83];
pub const TILE: [f32; 3] = [0.29, 0.30, 0.315];
pub const TIMBER: [f32; 3] = [0.27, 0.185, 0.13];
pub const RED: [f32; 3] = [0.42, 0.125, 0.085];
pub const STONE: [f32; 3] = [0.46, 0.445, 0.405];
const CLOTH: Mat = Mat::Rubber;

pub fn tone(c: [f32; 3], t: f32) -> [f32; 3] {
    c.map(|c| (c * t).min(1.0))
}

fn by(x: f32, y: f32, z: f32) -> Affine3A {
    Affine3A::from_translation(v3(x, y, z))
}

fn turn(a: f32) -> Affine3A {
    Affine3A::from_rotation_y(a)
}

/// Corners of an even polygon, a side to z; and of a rectangle; the way round
/// that roofs want them.
pub fn ring(n: usize, r: f32) -> Vec<Vec2> {
    (0..n).map(|i| { let a = TAU * (i as f32 + 0.5) / n as f32 - FRAC_PI_2; vec2(r * a.cos(), -r * a.sin()) }).collect()
}

pub fn rect(a: f32, b: f32) -> Vec<Vec2> {
    vec![vec2(a, b), vec2(a, -b), vec2(-a, -b), vec2(-a, b)]
}

/// A closed body over a polygon.
pub fn prism(k: &mut Kit, p: &[Vec2], y0: f32, y1: f32) {
    let n = p.len();
    for i in 0..n {
        let (a, b) = (p[i], p[(i + 1) % n]);
        k.quad([v3(a.x, y0, a.y), v3(b.x, y0, b.y), v3(b.x, y1, b.y), v3(a.x, y1, a.y)]);
    }
    let mid = p.iter().copied().sum::<Vec2>() / n as f32;
    for (y, up) in [(y1, true), (y0, false)] {
        let d = if up { Vec3::Y } else { -Vec3::Y };
        let m = k.vert(v3(mid.x, y, mid.y), d);
        // (a ring half way out, for the light to follow)
        let q: Vec<[u32; 2]> = p.iter().map(|p| [0.5f32, 1.0].map(|t| { let c = mid.lerp(*p, t); k.vert(v3(c.x, y, c.y), d) })).collect();
        for i in 0..n {
            let (a, b) = (q[i], q[(i + 1) % n]);
            for t in [[m, a[0], b[0]], [a[0], a[1], b[1]], [a[0], b[1], b[0]]] {
                k.tri(if up { t } else { [t[0], t[2], t[1]] });
            }
        }
    }
}

/// A roof that hangs through and lifts its corners, from the eaves `outer` at
/// `y0` up to `inner` at `y1`; `lift` is how far the corners rise.
pub fn curled(k: &mut Kit, outer: &[Vec2], inner: &[Vec2], (y0, y1): (f32, f32), lift: f32, wood: [f32; 3]) {
    let n = outer.len();
    let (nt, ns) = (10usize, 5usize);
    let at = |i: usize, t: f32, s: f32| {
        let j = (i + 1) % n;
        let (o, q) = (outer[i].lerp(outer[j], t), inner[i].lerp(inner[j], t));
        let e = (2.0 * t - 1.0).abs().powi(4) * (1.0 - s) * (1.0 - s);
        let o = o + o.normalize_or_zero() * lift * 0.45 * e;
        let p = o.lerp(q, s);
        v3(p.x, y0 + (y1 - y0) * (0.62 * s + 0.38 * s * s) + lift * e, p.y)
    };
    const T: f32 = 0.13;
    for i in 0..n {
        let wide = outer[i].distance(outer[(i + 1) % n]);
        for top in [true, false] {
            if top { k.paint(Mat::Shingle, TILE) } else { k.paint(Mat::Plank, tone(wood, 0.85)) };
            let first = k.v.len() as u32;
            for s in 0..=ns {
                for t in 0..=nt {
                    // closer together where it bends
                    let e = (t as f32 / nt as f32 * PI).cos() * -0.5 + 0.5;
                    let s = s as f32 / ns as f32;
                    let p = at(i, e, s);
                    let (du, dv) = (at(i, (e + 0.02).min(1.0), s) - at(i, (e - 0.02).max(0.0), s), at(i, e, (s + 0.05).min(1.0)) - at(i, e, (s - 0.05).max(0.0)));
                    let du = if du.length() < 1e-4 { let d = outer[(i + 1) % n] - outer[i]; v3(d.x, 0.0, d.y) } else { du };
                    let nr = du.cross(dv).normalize_or_zero();
                    k.vert(if top { p } else { p - Vec3::Y * T }, if top { nr } else { -nr });
                    let far = outer[i].lerp(outer[(i + 1) % n], 0.5).distance(inner[i].lerp(inner[(i + 1) % n], 0.5)).hypot(y1 - y0);
                    let q = p - v3(outer[i].x, 0.0, outer[i].y);
                    let d = (outer[(i + 1) % n] - outer[i]) / wide;
                    k.v.last_mut().unwrap().uv = vec2(q.x * d.x + q.z * d.y, -far * s);
                }
            }
            let w = nt as u32 + 1;
            for s in 0..ns as u32 {
                for t in 0..nt as u32 {
                    let q = first + s * w + t;
                    for v in [[q, q + 1, q + w + 1], [q, q + w + 1, q + w]] {
                        // (it may run to a point)
                        let p = v.map(|i| k.v[i as usize].position);
                        if (p[1] - p[0]).cross(p[2] - p[0]).length() > 1e-6 {
                            k.tri(if top { v } else { [v[0], v[2], v[1]] });
                        }
                    }
                }
            }
        }
        // the edge: a board, and the ends of the tiles
        k.paint(Mat::Shingle, tone(TILE, 0.8));
        let cut: Vec<Vec3> = (0..=nt).map(|t| at(i, (t as f32 / nt as f32 * PI).cos() * -0.5 + 0.5, 0.0)).collect();
        for w in cut.windows(2) {
            k.quad([w[0] - Vec3::Y * T, w[1] - Vec3::Y * T, w[1], w[0]]);
        }
        k.fine(2, |k| {
            let m = (wide / 0.27) as usize;
            for j in 0..m {
                let p = at(i, (j as f32 + 0.5) / m as f32, 0.0);
                let out = (outer[i] + outer[(i + 1) % n]).normalize_or_zero();
                k.cone(p + v3(-out.x, 0.02, -out.y) * 0.25, p + v3(out.x * 0.05, 0.0, out.y * 0.05), 0.075, 0.075, 6, true);
            }
            // rafters
            k.paint(Mat::Wood, wood);
            let m = (wide / 0.55) as usize;
            for j in 0..=m {
                let t = 0.03 + 0.94 * j as f32 / m as f32;
                k.bar(at(i, t, 0.02) - Vec3::Y * (T + 0.05), at(i, t, 0.55) - Vec3::Y * (T + 0.05), 0.08, 0.10);
            }
        });
        // ridge down the corner, its end turned up
        k.paint(Mat::Shingle, tone(TILE, 0.72));
        let line: Vec<Vec3> = (0..=ns).map(|s| at(i, 0.0, s as f32 / ns as f32) + Vec3::Y * 0.05).collect();
        for w in line.windows(2) {
            k.bar(w[0], w[1] + (w[1] - w[0]) * 0.03, 0.20, 0.22);
        }
        let out = (line[0] - line[1]).normalize_or_zero();
        k.bar(line[0] - out * 0.05, line[0] + (out + Vec3::Y * 0.75) * (0.20 + 0.45 * lift), 0.15, 0.17);
    }
}

/// Tiles on top of a wall that runs along x, its middle at z.
pub fn coping(k: &mut Kit, x0: f32, x1: f32, y: f32, z: f32, w: f32) {
    k.paint(Mat::Shingle, TILE);
    k.within(by(0.0, y, z) * turn(FRAC_PI_2), |k| {
        let e = w * 0.5 + 0.17;
        k.slab(&[(-e, 0.0), (e, 0.0), (e, 0.05), (0.07, 0.27), (-0.07, 0.27), (-e, 0.05)], x0, x1);
    });
    k.paint(Mat::Shingle, tone(TILE, 0.72));
    k.block(v3(x0 - 0.04, y + 0.255, z - 0.08), v3(x1 + 0.04, y + 0.37, z + 0.08), 0.02);
}

/// Bars before dark boards in an opening of a wall that looks to z.
pub fn lattice(k: &mut Kit, g: &Gap, wood: [f32; 3], door: bool, seed: i32) {
    let was = (k.mat, k.col);
    let (a, b, c, d) = (g.x0, g.x1, g.y0, g.y1 + g.arch);
    let z = -0.17;
    // paper with a light behind it, or nobody at home
    if dice(seed, 3) < 0.45 {
        k.paint(CLOTH, PAPER);
        shine(k, v3((a + b) * 0.5, (c + d) * 0.5, 0.35), 0.4);
    } else {
        k.paint(Mat::Plank, [0.075, 0.06, 0.05]);
    }
    k.block(v3(a - 0.02, c - 0.02, z - 0.05), v3(b + 0.02, d + 0.02, z), 0.0);
    k.paint(Mat::Wood, wood);
    for (lo, hi) in [((a, c), (a + 0.09, d)), ((b - 0.09, c), (b, d)), ((a + 0.09, d - 0.09), (b - 0.09, d)), ((a + 0.09, c), (b - 0.09, c + 0.09))] {
        k.block(v3(lo.0, lo.1, z + 0.001), v3(hi.0, hi.1, 0.03), 0.01);
    }
    let n = ((b - a) / 0.62).round().max(2.0) as usize;
    // leaves: panels below, bars above
    let sill = if door { c + 0.95 } else { c + 0.09 };
    for i in 0..n {
        let (x0, x1) = (a + 0.09 + (b - a - 0.18) * i as f32 / n as f32, a + 0.09 + (b - a - 0.18) * (i + 1) as f32 / n as f32);
        if door {
            k.block(v3(x0 + 0.012, c + 0.09, z + 0.002), v3(x1 - 0.012, sill, z + 0.05), 0.008);
        }
        k.fine(1, |k| {
            for x in [x0 + 0.012, x1 - 0.062] {
                k.block(v3(x, sill, z + 0.002), v3(x + 0.05, d - 0.09, z + 0.055), 0.0);
            }
            k.fine(2, |k| {
                let m = ((d - 0.09 - sill) / 0.17).round().max(2.0) as usize;
                for j in 1..m {
                    let y = sill + (d - 0.09 - sill) * j as f32 / m as f32;
                    k.block(v3(x0 + 0.06, y - 0.011, z + 0.003), v3(x1 - 0.06, y + 0.011, z + 0.028), 0.0);
                }
                for e in [0.36f32, 0.64] {
                    let x = mix(x0, x1, e);
                    k.block(v3(x - 0.011, sill, z + 0.003), v3(x + 0.011, d - 0.09, z + 0.030), 0.0);
                }
            });
        });
    }
    (k.mat, k.col) = was;
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Cloth and paper that shine when lanterns are lit: no blue in them.
const LIT: [f32; 3] = [0.58, 0.07, 0.0];
const PAPER: [f32; 3] = [0.46, 0.40, 0.0];

/// A light here, as strong as the one of a lantern 0.2 m across its half.
fn shine(k: &mut Kit, p: Vec3, much: f32) {
    let p = k.at.transform_point3(p);
    k.lamps.push((p, much));
}

/// The body of a lantern: seen from any distance, nothing to hit.
fn globe(k: &mut Kit, c: Vec3, r: f32) {
    let was = (k.solid, k.foot);
    (k.solid, k.foot) = (false, -999.0);
    k.paint(CLOTH, LIT);
    k.lathe(c, Vec3::Y, &[(0.0, 0.0), (r * 0.5, 0.02), (r * 0.92, r * 0.4), (r, r * 0.8), (r * 0.92, r * 1.2), (r * 0.5, r * 1.6), (0.0, r * 1.62)], 10);
    (k.solid, k.foot) = was;
}

/// Pole of bamboo, its foot at 0, with an arm along x that holds a lantern.
pub fn lamp_pole(k: &mut Kit, h: f32, seed: i32) {
    k.paint(Mat::Wood, tone([0.40, 0.33, 0.20], 0.85 + 0.3 * dice(seed, 1)));
    let lean = 0.05 * (dice(seed, 2) - 0.5);
    k.cone(v3(0.0, -0.45, 0.0), v3(lean, h, 0.0), 0.055, 0.04, 8, true);
    k.fine(1, |k| {
        k.bar(v3(lean - 0.12, h - 0.10, 0.0), v3(lean + 0.62, h + 0.03, 0.0), 0.035, 0.035);
        k.bar(v3(lean + 0.01, h - 0.42, 0.0), v3(lean + 0.38, h - 0.02, 0.0), 0.022, 0.022);
    });
    lantern(k, v3(lean + 0.56, h, 0.0), 0.25);
}

/// Poles in a row with lanterns on a slack line between them; feet as given.
pub fn lamp_line(k: &mut Kit, feet: &[Vec3], h: f32, r: f32, seed: i32) {
    for (i, p) in feet.iter().enumerate() {
        k.paint(Mat::Wood, tone([0.40, 0.33, 0.20], 0.85 + 0.3 * dice(seed + i as i32, 1)));
        k.foot = p.y;
        k.cone(*p - Vec3::Y * 0.02, *p + Vec3::Y * (h + 0.1), 0.055, 0.04, 8, true);
    }
    for w in feet.windows(2) {
        let (a, b) = (w[0] + Vec3::Y * h, w[1] + Vec3::Y * h);
        let long = a.distance(b);
        let at = |t: f32| a.lerp(b, t) - Vec3::Y * long * 0.09 * 4.0 * t * (1.0 - t);
        k.paint(Mat::Metal, [0.10, 0.08, 0.07]);
        k.fine(1, |k| for i in 0..8 {
            k.cone(at(i as f32 / 8.0), at((i + 1) as f32 / 8.0), 0.007, 0.007, 3, false);
        });
        let n = (long / 1.9).round().max(1.0) as usize;
        for i in 0..n {
            lantern(k, at((i as f32 + 0.5) / n as f32), r);
        }
    }
}

/// Lantern of paper set out on the water, on a leaf.
pub fn afloat(k: &mut Kit, seed: i32) {
    k.foot = -999.0;
    let r = 0.15 + 0.06 * dice(seed, 1);
    k.solid = false;
    k.paint(Mat::Wood, [0.10, 0.17, 0.07]);
    k.lathe(v3(0.0, -0.06, 0.0), Vec3::Y, &[(0.0, 0.0), (r * 1.9, 0.0), (r * 2.1, 0.09), (0.0, 0.085)], 10);
    // petals around a light
    for (i, a) in ring(6, r * 1.15).into_iter().enumerate() {
        k.paint(CLOTH, if i % 2 == 0 { LIT } else { PAPER });
        let p = v3(a.x, 0.02, a.y);
        k.cone(p, p * 1.22 + Vec3::Y * r * 1.5, r * 0.42, 0.012, 4, true);
    }
    k.paint(CLOTH, PAPER);
    k.cone(v3(0.0, 0.02, 0.0), v3(0.0, r * 1.7, 0.0), r * 0.55, r * 0.42, 6, true);
    k.solid = true;
    shine(k, v3(0.0, 0.35, 0.0), 0.45);
}

/// A lantern of red cloth hung up at `p`.
pub fn lantern(k: &mut Kit, p: Vec3, r: f32) {
    globe(k, p - Vec3::Y * r * 2.45, r);
    shine(k, p - Vec3::Y * r * 1.6, r / 0.2);
    k.fine(1, |k| {
        k.paint(Mat::Metal, [0.12, 0.10, 0.08]);
        k.cone(p, p - Vec3::Y * r * 0.9, 0.008, 0.008, 4, false);
        let c = p - Vec3::Y * r * 2.45;
        k.foot = -999.0;
        k.paint(Mat::Metal, [0.62, 0.46, 0.16]);
        for y in [-0.05, r * 1.57] {
            k.lathe(c + Vec3::Y * y, Vec3::Y, &[(0.0, 0.0), (r * 0.52, 0.0), (r * 0.52, 0.08), (0.0, 0.08)], 10);
        }
        k.paint(CLOTH, [0.60, 0.30, 0.06]);
        k.cone(c - Vec3::Y * 0.05, c - Vec3::Y * (0.05 + r * 1.1), 0.02, 0.045, 6, true);
    });
}

#[derive(Clone, Copy)]
pub struct Home {
    pub w: f32,
    pub d: f32,
    pub floors: u8,
    /// 0 plaster to the street, 1 a shop front of boards, 2 one can go through
    pub kind: u8,
    pub seed: i32,
}

impl Home {
    pub fn eaves(&self) -> f32 {
        self.low() + (self.floors - 1) as f32 * 2.8 + 0.25
    }

    fn low(&self) -> f32 {
        if self.kind == 2 { 3.9 } else { 3.0 }
    }
}

/// A house whose front looks to z, its floor at 0. The gables stand over the
/// roof in steps, against fire.
pub fn home(k: &mut Kit, h: &Home) {
    let d = |c: i32| dice(h.seed, c);
    let (a, b, t) = (h.w * 0.5, h.d * 0.5, 0.30);
    let (eaves, low) = (h.eaves(), h.low());
    let ridge = eaves + b * 0.54;
    let lime = tone([LIME[0] + 0.03 * d(1), LIME[1], LIME[2] - 0.07 * d(2)], 0.84 + 0.17 * d(3));
    let wood = tone(TIMBER, 0.8 + 0.6 * d(4));
    let from = k.v.len();
    // gables
    let m = if h.d > 8.6 { 3 } else { 2 };
    let part = |i: usize| (b + 0.38) * [0.0, if m == 3 { 0.24 } else { 0.40 }, if m == 3 { 0.62 } else { 1.0 }, 1.0][i];
    for s in [-1.0f32, 1.0] {
        let f = turn(s * FRAC_PI_2) * by(0.0, 0.0, a);
        for i in 0..m {
            // (its foot is the roof's height where the step begins)
            let top = ridge - (ridge - eaves) * (part(i) / b).min(1.0) + 0.42;
            for e in if i == 0 { &[0.0f32][..] } else { &[-1.0f32, 1.0] } {
                let (x0, x1) = if i == 0 { (-part(1), part(1)) } else if *e < 0.0 { (-part(i + 1), -part(i)) } else { (part(i), part(i + 1)) };
                k.within(f * by(x0, 0.0, 0.0), |k| {
                    k.paint(Mat::Plaster, lime);
                    let g = [gap((x1 - x0) * 0.5, 0.62, eaves - 1.25, 0.78, 0.0)];
                    let some = i == 0 && d(20 + s as i32) < 0.6;
                    house::wall(k, Wall { len: x1 - x0, thick: t, gaps: if some { &g } else { &[] }, broken: 0.0, round: 0.0 }, &|_| -0.7, &|_| top);
                    if some {
                        lattice(k, &g[0], wood, false, h.seed + 7);
                    }
                    coping(k, if i == 0 || *e > 0.0 { 0.0 } else { -0.16 }, x1 - x0 + if i == 0 || *e < 0.0 { 0.0 } else { 0.16 }, top, -t * 0.5, t);
                });
            }
        }
    }
    // front and back
    let (w, thick) = (2.0 * (a - t), 0.26);
    let n = (w / 2.6).round().max(2.0) as usize;
    for s in [1.0f32, -1.0] {
        let f = if s > 0.0 { by(-w * 0.5, 0.0, b) } else { turn(PI) * by(-w * 0.5, 0.0, b) };
        k.within(f, |k| {
            let shop = h.kind == 1 && s > 0.0;
            let g: Vec<Gap> = if h.kind == 2 {
                vec![gap(w * 0.5, 4.9, -0.7, 3.4 + 0.7, 0.0)]
            } else if shop {
                (0..n).map(|i| gap(w * (i as f32 + 0.5) / n as f32, w / n as f32 - 0.34, 0.12, 2.35, 0.0)).collect()
            } else {
                let door = (d(8) * n as f32) as usize % n;
                (0..n).filter(|i| *i == door || d(30 + *i as i32) < 0.7).map(|i| { let x = w * (i as f32 + 0.5) / n as f32; if i == door { gap(x, 1.5, 0.12, 2.25, 0.0) } else { gap(x, 1.15, 1.05, 1.25, 0.0) } }).collect()
            };
            if shop { k.paint(Mat::Plank, tone(wood, 1.15)) } else { k.paint(Mat::Plaster, lime) };
            house::wall(k, Wall { len: w, thick, gaps: &g, broken: 0.0, round: 0.0 }, &|_| -0.7, &|_| low);
            for (i, g) in g.iter().enumerate() {
                if h.kind == 2 {
                    k.paint(Mat::Wood, wood);
                    for x in [g.x0 - 0.22, g.x1 - 0.02] {
                        k.block(v3(x, -0.65, -thick - 0.05), v3(x + 0.24, 3.38, 0.07), 0.02);
                    }
                    k.block(v3(g.x0 - 0.5, 3.36, -thick - 0.06), v3(g.x1 + 0.5, 3.64, 0.08), 0.02);
                } else {
                    lattice(k, g, wood, g.y0 < 0.5, h.seed * 8 + i as i32);
                }
            }
            for y in 1..h.floors {
                let y0 = low + (y - 1) as f32 * 2.8;
                let g: Vec<Gap> = (0..n).filter(|i| s > 0.0 || d(50 + *i as i32 + y as i32 * 9) < 0.6).map(|i| gap(w * (i as f32 + 0.5) / n as f32, if s > 0.0 { w / n as f32 - 0.7 } else { 1.0 }, y0 + 0.85, 1.4, 0.0)).collect();
                let boards = s > 0.0 && d(6) < 0.55;
                if boards { k.paint(Mat::Plank, tone(wood, 1.05)) } else { k.paint(Mat::Plaster, lime) };
                k.within(by(0.0, 0.0, if boards { 0.035 } else { 0.0 }), |k| {
                    house::wall(k, Wall { len: w, thick, gaps: &g, broken: 0.0, round: 0.0 }, &|_| y0, &|_| y0 + 2.8);
                    for (i, g) in g.iter().enumerate() {
                        lattice(k, g, wood, false, h.seed * 8 + 100 + i as i32);
                    }
                });
            }
            // posts and a beam of the frame
            k.paint(Mat::Wood, tone(wood, 0.85));
            k.block(v3(-0.05, eaves - 0.24, -0.2), v3(w + 0.05, eaves - 0.02, 0.09), 0.015);
            if h.floors > 1 {
                k.block(v3(-0.05, low - 0.17, -0.2), v3(w + 0.05, low + 0.06, 0.10), 0.015);
                if s > 0.0 && d(7) < 0.75 {
                    // a small roof over the shop
                    k.paint(Mat::Shingle, TILE);
                    let y = low + 0.52;
                    plate(k, [v3(0.0, y - 0.46, 0.98), v3(w, y - 0.46, 0.98), v3(w, y, 0.05), v3(0.0, y, 0.05)], 0.09, (Mat::Plank, wood));
                    k.fine(1, |k| for i in 0..=n {
                        let x = 0.1 + (w - 0.2) * i as f32 / n as f32;
                        k.paint(Mat::Wood, wood);
                        k.bar(v3(x, low - 0.6, 0.02), v3(x, y - 0.50, 0.84), 0.07, 0.09);
                    });
                }
            }
        });
    }
    // floors, or one sees through the house
    k.paint(Mat::Plank, tone(wood, 1.1));
    k.block(v3(-a + t, low - 0.12, -b + thick), v3(a - t, low, b - thick), 0.0);
    // the roof hangs through a little
    let (x0, x1) = (-a + t - 0.01, a - t + 0.01);
    for s in [-1.0f32, 1.0] {
        let y = |z: f32| { let u = 1.0 - z / b; eaves + (ridge - eaves) * (0.86 * u + 0.14 * u * u.abs()) + 0.14 };
        let zs = [0.0, b * 0.5, b + 0.75];
        for w in zs.windows(2) {
            k.paint(Mat::Shingle, tone(TILE, 0.9 + 0.25 * d(9)));
            let q = |x: f32, z: f32| v3(x * s, y(z), z * s);
            plate(k, [q(x0, w[1]), q(x1, w[1]), q(x1, w[0]), q(x0, w[0])], 0.10, (Mat::Plank, wood));
        }
        k.fine(2, |k| {
            k.paint(Mat::Shingle, tone(TILE, 0.75));
            let m = (2.0 * x1 / 0.27) as usize;
            for i in 0..m {
                let x = x0 + 2.0 * x1 * (i as f32 + 0.5) / m as f32;
                k.cone(v3(x, y(b + 0.4) + 0.03, s * (b + 0.4)), v3(x, y(b + 0.80) + 0.01, s * (b + 0.80)), 0.07, 0.07, 6, true);
            }
            k.paint(Mat::Wood, wood);
            for i in 0..=(m / 2) {
                let x = x0 + 0.1 + (2.0 * x1 - 0.2) * i as f32 / (m / 2) as f32;
                k.bar(v3(x, y(b - 0.05) - 0.17, s * (b - 0.05)), v3(x, y(b + 0.70) - 0.17, s * (b + 0.70)), 0.07, 0.09);
            }
        });
    }
    k.paint(Mat::Shingle, tone(TILE, 0.72));
    k.block(v3(x0, ridge + 0.05, -0.13), v3(x1, ridge + 0.42, 0.13), 0.03);
    k.weather(from, Mat::Plaster, 0.0, eaves);
    if h.kind != 2 {
        let m = if h.kind == 1 { 3 } else { 2 };
        for i in 0..m {
            if d(60 + i) < 0.85 {
                // (under the small roof, or under the eaves)
                let y = if h.floors > 1 { low - 0.12 } else { eaves - 0.42 };
                k.paint(Mat::Wood, wood);
                let x = (i as f32 + 0.5) / m as f32 * w - w * 0.5;
                k.fine(1, |k| k.bar(v3(x, y, b - 0.05), v3(x, y, b + 0.62), 0.05, 0.06));
                lantern(k, v3(x, y - 0.02, b + 0.55), 0.21);
            }
        }
    }
    // a step of stone at the door
    if h.kind != 2 {
        k.paint(Mat::Stone, STONE);
        k.block(v3(-a + 0.4, -0.3, b + 0.004), v3(a - 0.4, 0.11, b + 0.42), 0.02);
    }
}

/// Along a line on the ground a body of the same section: from `o0` to `o1`
/// to its left, from `y0` up to `y1`.
pub fn band(k: &mut Kit, line: &[Vec2], (o0, o1): (f32, f32), (y0, y1): (f32, f32)) {
    let n = line.len();
    let side = |i: usize| {
        let d = |a: usize| (line[a + 1] - line[a]).normalize();
        let (p, q) = (d(i.saturating_sub(1).min(n - 2)), d(i.min(n - 2)));
        let l = |d: Vec2| vec2(d.y, -d.x);
        let m = (l(p) + l(q)).normalize();
        m / m.dot(l(p)).max(0.5)
    };
    let at = |i: usize, o: f32, y: f32| { let p = line[i] + side(i) * o; v3(p.x, y, p.y) };
    for i in 0..n - 1 {
        let j = i + 1;
        k.quad([at(j, o1, y0), at(i, o1, y0), at(i, o1, y1), at(j, o1, y1)]);
        k.quad([at(i, o0, y0), at(j, o0, y0), at(j, o0, y1), at(i, o0, y1)]);
        k.quad([at(i, o0, y1), at(j, o0, y1), at(j, o1, y1), at(i, o1, y1)]);
        k.quad([at(j, o0, y0), at(i, o0, y0), at(i, o1, y0), at(j, o1, y0)]);
    }
    k.quad([at(0, o1, y0), at(0, o0, y0), at(0, o0, y1), at(0, o1, y1)]);
    k.quad([at(n - 1, o0, y0), at(n - 1, o1, y0), at(n - 1, o1, y1), at(n - 1, o0, y1)]);
}

/// Steps from a quay `h` high down into the water, along its wall, which looks to z.
pub fn landing(k: &mut Kit, h: f32) {
    k.paint(Mat::Stone, tone(STONE, 0.92));
    let n = ((h + 0.5) / 0.2) as i32;
    for i in 0..n {
        let y = h - 0.2 * (i + 1) as f32;
        k.block(v3(0.32 * i as f32, -2.2 - 0.01 * i as f32, 0.004), v3(0.32 * (i + 1) as f32 + 0.01, y, 1.15), 0.012);
    }
}

/// How high the way over a humped bridge lies at x.
fn hump(x: f32, l: f32, rise: f32) -> f32 {
    let u = (x.abs() / l).min(1.0);
    rise * (1.0 - u * u * (3.0 - 2.0 * u) * 0.35 - 0.65 * u)
}

/// A humped bridge of stone along x over water at 0: the arch is `r` wide to
/// each side and `high` high, its feet reach the quay (at `quay`) `l` from the
/// middle; half its width is `w`.
pub fn hump_bridge(k: &mut Kit, r: f32, high: f32, l: f32, quay: f32, w: f32) {
    let rise = high + 0.62 - quay;
    let deck = |x: f32| quay + hump(x, l, rise);
    let arch = |x: f32| if x.abs() < r { high * (1.0 - (x / r).powi(2)).max(0.0).sqrt() } else { -1.4 };
    let mut xs: Vec<f32> = (0..=14).map(|i| -r * (i as f32 / 14.0 * PI).cos()).collect();
    for i in 1..=6 {
        let x = r + (l - r) * i as f32 / 6.0;
        xs.push(x);
        xs.insert(0, -x);
    }
    let from = k.v.len();
    k.paint(Mat::Stone, STONE);
    k.foot = 0.0;
    for q in xs.windows(2) {
        let (a, b) = (q[0], q[1]);
        let m = (a + b) * 0.5;
        // (upright where the arch begins)
        let (ya, yb) = if m.abs() > r { (-1.4, -1.4) } else { (arch(a), arch(b)) };
        for s in [1.0f32, -1.0] {
            let f = [v3(a, ya, s * w), v3(b, yb, s * w), v3(b, deck(b), s * w), v3(a, deck(a), s * w)];
            k.quad(if s > 0.0 { f } else { [f[1], f[0], f[3], f[2]] });
        }
        k.quad([v3(a, deck(a), w), v3(b, deck(b), w), v3(b, deck(b), -w), v3(a, deck(a), -w)]);
        k.quad([v3(b, yb, w), v3(a, ya, w), v3(a, ya, -w), v3(b, yb, -w)]);
        // the wall beside the way
        for s in [1.0f32, -1.0] {
            let (z0, z1) = ((s * (w - 0.30)).min(s * (w + 0.03)), (s * (w - 0.30)).max(s * (w + 0.03)));
            let up = |x: f32, e: f32| deck(x) + e;
            let c = |x: f32, e: f32, z: f32| v3(x, up(x, e), z);
            for f in [[c(a, -0.12, z1), c(b, -0.12, z1), c(b, 0.62, z1), c(a, 0.62, z1)], [c(b, -0.12, z0), c(a, -0.12, z0), c(a, 0.62, z0), c(b, 0.62, z0)], [c(a, 0.62, z1), c(b, 0.62, z1), c(b, 0.62, z0), c(a, 0.62, z0)], [c(b, -0.12, z1), c(a, -0.12, z1), c(a, -0.12, z0), c(b, -0.12, z0)]] {
                k.quad(f);
            }
        }
    }
    for s in [-1.0f32, 1.0] {
        // where the arch stands in the water
        k.quad(if s > 0.0 { [v3(r, -1.4, w), v3(r, -1.4, -w), v3(r, 0.0, -w), v3(r, 0.0, w)].map(|p| p - Vec3::X * 0.002) } else { [v3(-r, -1.4, -w), v3(-r, -1.4, w), v3(-r, 0.0, w), v3(-r, 0.0, -w)].map(|p| p + Vec3::X * 0.002) });
        // ends of the walls, posts with round heads
        for z in [-1.0f32, 1.0] {
            for i in 0..=4 {
                let x = s * l * (0.04 + 0.24 * i as f32);
                let y = deck(x);
                k.paint(Mat::Stone, tone(STONE, 1.08));
                k.block(v3(x - 0.15, y - 0.3, z * (w - 0.135) - 0.19), v3(x + 0.15, y + 0.86, z * (w - 0.135) + 0.19), 0.02);
                k.lathe(v3(x, y + 0.86, z * (w - 0.135)), Vec3::Y, &[(0.10, 0.0), (0.15, 0.09), (0.13, 0.20), (0.0, 0.27)], 8);
            }
        }
    }
    k.fine(1, |k| {
        // stones of the arch
        k.paint(Mat::Stone, tone(STONE, 1.12));
        let on = |t: f32, o: f32| { let a = PI * (1.0 - t); (a.cos() * (r + o - 0.02), a.sin() * (high + o - 0.02)) };
        let m = 17;
        for i in 0..m {
            let (a, b) = ((i as f32 + 0.03) / m as f32, (i as f32 + 0.97) / m as f32);
            for (z0, z1) in [(w - 0.2, w + 0.05), (-w - 0.05, 0.2 - w)] {
                k.slab(&[on(a, 0.0), on(a, 0.42), on(b, 0.42), on(b, 0.0)], z0, z1);
            }
        }
        // steps
        k.paint(Mat::Stone, tone(STONE, 0.95));
        let n = (2.0 * l / 0.42) as i32;
        for i in 0..n {
            let x = -l + 2.0 * l * (i as f32 + 0.5) / n as f32;
            let y = deck(x);
            k.block(v3(x - 0.21, y - 0.2, 0.31 - w), v3(x + 0.21, y + 0.085, w - 0.31), 0.015);
        }
    });
    k.weather(from, Mat::Stone, 0.0, high);
}

/// Rail of timber from a to b: two bars and lattice between posts.
pub fn balusters(k: &mut Kit, a: Vec3, b: Vec3, h: f32, wood: [f32; 3]) {
    k.paint(Mat::Wood, wood);
    for y in [0.16, h] {
        k.bar(a + Vec3::Y * y, b + Vec3::Y * y, 0.08, 0.09);
    }
    let l = a.distance(b);
    let n = (l / 0.30).ceil() as usize;
    k.fine(1, |k| for i in 1..n {
        let p = a.lerp(b, i as f32 / n as f32);
        k.bar(p + Vec3::Y * 0.2, p + Vec3::Y * (h - 0.04), 0.035, 0.035);
    });
}

/// A round post on a stone, with arms under the beam it carries.
pub fn post(k: &mut Kit, p: Vec3, h: f32, r: f32, col: [f32; 3]) {
    k.paint(Mat::Stone, tone(STONE, 1.05));
    k.lathe(p - Vec3::Y * 0.12, Vec3::Y, &[(0.0, 0.0), (r * 1.6, 0.0), (r * 1.7, 0.20), (r * 1.25, 0.30), (0.0, 0.30)], 12);
    k.paint(Mat::Wood, col);
    k.cone(p + Vec3::Y * 0.17, p + Vec3::Y * h, r, r * 0.94, 12, true);
}

/// Arms of timber that carry the eaves, over a post, outwards along `out`.
pub fn arms(k: &mut Kit, p: Vec3, out: Vec2, wood: [f32; 3]) {
    let (o, s) = (v3(out.x, 0.0, out.y), v3(-out.y, 0.0, out.x));
    k.fine(1, |k| {
        k.paint(Mat::Wood, wood);
        k.cube(p + Vec3::Y * 0.09, v3(0.34, 0.18, 0.34), 0.02);
        for (i, y) in [0.25f32, 0.47].into_iter().enumerate() {
            let l = 0.42 + 0.30 * i as f32;
            k.bar(p + Vec3::Y * y - o * l * 0.5, p + Vec3::Y * y + o * l, 0.12, 0.14);
            k.bar(p + Vec3::Y * y - s * l, p + Vec3::Y * y + s * l, 0.12, 0.139);
        }
    });
}

/// A gate over a street: four posts, three small roofs; looks to z. One goes
/// through the middle, 5.6 m wide and 4.9 m high.
pub fn street_gate(k: &mut Kit) {
    let stone = tone(STONE, 1.05);
    for x in [-5.75f32, -3.1, 3.1, 5.75] {
        let h = if x.abs() < 4.0 { 6.9 } else { 4.9 };
        k.paint(Mat::Stone, stone);
        k.block(v3(x - 0.27, -0.6, -0.27), v3(x + 0.27, h, 0.27), 0.03);
        for s in [-1.0f32, 1.0] {
            // round stones that hold it
            k.block(v3(x - 0.24, -0.4, (s * 0.28).min(s * 1.05)), v3(x + 0.24, 0.42, (s * 0.28).max(s * 1.05)), 0.04);
            k.tube(v3(x - 0.17, 0.80, s * 0.62), v3(x + 0.17, 0.80, s * 0.62), 0.42, 16);
        }
    }
    let beam = |k: &mut Kit, x0: f32, x1: f32, y: f32, h: f32, t: f32, col: [f32; 3], m: Mat| {
        k.paint(m, col);
        k.block(v3(x0, y, -t), v3(x1, y + h, t), 0.03);
    };
    beam(k, -2.84, 2.84, 4.95, 0.46, 0.20, stone, Mat::Stone);
    beam(k, -2.84, 2.84, 6.15, 0.42, 0.20, stone, Mat::Stone);
    beam(k, -2.84, 2.84, 5.40, 0.76, 0.11, RED, Mat::Plank);
    for s in [-1.0f32, 1.0] {
        let (a, b) = ((s * 3.36).min(s * 5.49), (s * 3.36).max(s * 5.49));
        beam(k, a, b, 3.35, 0.40, 0.18, stone, Mat::Stone);
        beam(k, a, b, 4.20, 0.36, 0.18, stone, Mat::Stone);
        beam(k, a, b, 3.74, 0.47, 0.10, RED, Mat::Plank);
        k.within(by(s * 4.55, 0.0, 0.0), |k| small_roof(k, 1.95, 1.05, 4.88));
    }
    small_roof(k, 3.9, 1.35, 6.86);
    for x in [-2.35, 2.35] {
        lantern(k, v3(x, 4.95, 0.0), 0.3);
    }
    for x in [-4.55, 4.55] {
        lantern(k, v3(x, 3.35, 0.0), 0.24);
    }
}

/// Four slopes with raised corners over a beam at y.
fn small_roof(k: &mut Kit, a: f32, b: f32, y: f32) {
    k.paint(Mat::Wood, TIMBER);
    k.block(v3(-a * 0.86, y, -0.24), v3(a * 0.86, y + 0.34, 0.24), 0.02);
    for i in 0..(a * 2.4) as i32 {
        let x = -a * 0.8 + 1.6 * a * (i as f32 + 0.5) / (a * 2.4).floor();
        k.fine(1, |k| {
            k.bar(v3(x, y + 0.12, -b * 0.62), v3(x, y + 0.12, b * 0.62), 0.12, 0.14);
            k.bar(v3(x, y + 0.27, -b * 0.80), v3(x, y + 0.27, b * 0.80), 0.10, 0.12);
        });
    }
    curled(k, &rect(a, b), &rect(a * 0.72, 0.02), (y + 0.46, y + 0.46 + b * 0.78), 0.42, TIMBER);
    crest(k, a * 0.72, y + 0.46 + b * 0.78);
}

/// The ridge of a roof along x: a wall of tiles, its ends turned up.
fn crest(k: &mut Kit, a: f32, y: f32) {
    k.paint(Mat::Shingle, tone(TILE, 0.72));
    k.block(v3(-a - 0.1, y - 0.16, -0.13), v3(a + 0.1, y + 0.30, 0.13), 0.03);
    for s in [-1.0f32, 1.0] {
        let p = |x: f32, h: f32| v3(s * (a + x), y + h, 0.0);
        k.bar(p(-0.35, 0.16), p(0.16, 0.42), 0.20, 0.36);
        k.bar(p(0.10, 0.36), p(0.42, 0.95), 0.16, 0.24);
    }
}

/// A pavilion with `n` posts on a circle of `r`, on a floor of stone that goes
/// down to `low`; between two of them stands a bench, but not at `open`.
pub fn pavilion(k: &mut Kit, n: usize, r: f32, h: f32, low: f32, open: &[usize], two: bool) {
    k.paint(Mat::Stone, STONE);
    prism(k, &ring(n, r + 0.9), low, 0.0);
    k.paint(Mat::Stone, tone(STONE, 1.1));
    prism(k, &ring(n, r + 1.02), -0.14, 0.05);
    let p = ring(n, r);
    let up = |q: Vec2, y: f32| v3(q.x, y, q.y);
    for i in 0..n {
        let (a, b) = (p[i], p[(i + 1) % n]);
        post(k, up(a, 0.05), h, 0.17, RED);
        k.paint(Mat::Wood, tone(TIMBER, 1.1));
        k.bar(up(a, h - 0.20), up(b, h - 0.20), 0.17, 0.34);
        k.fine(1, |k| {
            // carved boards below the beam
            let d = (b - a).normalize();
            for (c, s) in [(a, 1.0f32), (b, -1.0)] {
                let q = c + d * s * 0.2;
                k.bar(up(q, h - 0.86), up(q + d * s * 0.75, h - 0.38), 0.05, 0.10);
            }
        });
        arms(k, up(a, h), a.normalize(), tone(TIMBER, 1.2));
        if two || i % 2 == 0 {
            lantern(k, up(a.lerp(b, 0.5), h - 0.36), 0.24);
        }
        if !open.contains(&i) {
            k.paint(Mat::Plank, tone(TIMBER, 1.3));
            let (q, t) = (a.lerp(b, 0.05) * 0.965, a.lerp(b, 0.95) * 0.965);
            k.bar(up(q, 0.47), up(t, 0.47), 0.42, 0.07);
            balusters(k, up(a.lerp(b, 0.04), 0.05), up(a.lerp(b, 0.96), 0.05), 0.85, RED);
        }
    }
    // the ceiling closes it
    k.paint(Mat::Plank, tone(TIMBER, 1.1));
    prism(k, &ring(n, r - 0.05), h + 0.02, h + 0.10);
    let y1 = h + 0.62 + r * 0.72;
    if two {
        curled(k, &ring(n, r + 1.75), &ring(n, r * 0.70), (h + 0.42, h + 1.45), 0.75, TIMBER);
        k.paint(Mat::Plank, RED);
        prism(k, &ring(n, r * 0.70), h + 0.6, h + 2.35);
        curled(k, &ring(n, r * 0.70 + 1.35), &ring(n, 0.12), (h + 2.2, h + 2.4 + r * 0.72), 0.70, TIMBER);
        knob(k, h + 2.35 + r * 0.72, 1.0);
    } else {
        curled(k, &ring(n, r + 1.75), &ring(n, 0.12), (h + 0.42, y1), 0.8, TIMBER);
        knob(k, y1 - 0.06, 1.0);
    }
}

fn knob(k: &mut Kit, y: f32, s: f32) {
    k.paint(Mat::Shingle, tone(TILE, 0.7));
    k.lathe(v3(0.0, y, 0.0), Vec3::Y, &[(0.0, -0.1), (0.36 * s, -0.1), (0.30 * s, 0.18 * s), (0.16 * s, 0.30 * s), (0.27 * s, 0.52 * s), (0.24 * s, 0.74 * s), (0.08 * s, 0.95 * s), (0.0, 1.35 * s)], 12);
}

/// How high the ground floor of the pagoda is, each other one, and how many.
pub const FLOOR: (f32, f32, usize) = (5.4, 3.9, 7);

/// A pagoda of eight sides; one goes through its ground floor both ways.
pub fn pagoda(k: &mut Kit, low: f32) {
    let r = |i: usize| 7.1 - 0.50 * i as f32;
    let y = |i: usize| if i == 0 { 0.0 } else { FLOOR.0 + FLOOR.1 * (i - 1) as f32 };
    k.paint(Mat::Stone, STONE);
    prism(k, &ring(8, 10.6), low, -0.45);
    prism(k, &ring(8, 9.4), low, 0.0);
    for i in 0..4 {
        // steps up to it
        k.within(turn(FRAC_PI_2 * i as f32), |k| {
            for j in 0..3 {
                k.paint(Mat::Stone, tone(STONE, 1.05));
                let z = 8.68 + 0.36 * j as f32;
                k.block(v3(-2.6, -0.6, z), v3(2.6, -0.02 - 0.14 * j as f32, z + 0.37), 0.015);
            }
        });
    }
    let brick = [0.60, 0.545, 0.46];
    let from = k.v.len();
    for i in 0..FLOOR.2 {
        let (r0, y0, h) = (r(i), y(i), if i == 0 { FLOOR.0 } else { FLOOR.1 });
        let inn = r0 * (PI / 8.0).cos();
        let len = 2.0 * r0 * (PI / 8.0).sin();
        for s in 0..8 {
            k.within(turn(s as f32 * PI / 4.0) * by(-len * 0.5, y0, inn), |k| {
                let door = s % 2 == 0;
                let wide = if i == 0 { 4.5 } else if door { 1.35 } else { 1.0 };
                let g = if i == 0 && door { Some(gap(len * 0.5, wide, -1.0, 5.35, 1.4)) } else if i == 0 { None } else if door { Some(gap(len * 0.5, wide, 0.12, 2.35, 0.5)) } else { Some(gap(len * 0.5, wide, 0.95, 1.2, 0.0)) };
                k.paint(Mat::Plaster, brick);
                house::wall(k, Wall { len, thick: 0.42, gaps: g.as_slice(), broken: 0.0, round: 0.0 }, &|_| 0.0, &|_| h - 0.2);
                if i > 0 {
                    // closed from below, in the boards
                    k.quad([v3(0.0, -0.05, -0.42), v3(len, -0.05, -0.42), v3(len, -0.05, 0.0), v3(0.0, -0.05, 0.0)]);
                }
                if let Some(g) = g.filter(|_| i > 0) {
                    lattice(k, &g, RED, door, i as i32 * 8 + s);
                }
                // beams let into the wall
                k.paint(Mat::Wood, RED);
                for y in [h - 1.15, h - 0.52] {
                    k.block(v3(0.1, y, 0.004), v3(len - 0.1, y + 0.2, 0.10), 0.012);
                }
            });
        }
        for p in ring(8, r0 + 0.02) {
            k.paint(Mat::Wood, RED);
            k.cone(v3(p.x, y0 + 0.001, p.y), v3(p.x, y0 + h - 0.25, p.y), 0.20, 0.19, 10, true);
            arms(k, v3(p.x, y0 + h - 0.95, p.y) + v3(p.x, 0.0, p.y).normalize() * 0.15, p.normalize(), tone(TIMBER, 1.3));
        }
        // ceiling and floor of the next one, its balcony
        k.paint(Mat::Plank, tone(TIMBER, 1.15));
        prism(k, &ring(8, r0 - 0.3), y0 + h - 0.35, y0 + h - 0.12);
        let out = if i == 0 { 3.0 } else { 2.0 };
        if i + 1 < FLOOR.2 {
            let q = r(i + 1);
            curled(k, &ring(8, r0 + out), &ring(8, q + 0.9), (y0 + h - 0.72, y0 + h - 0.16 + if i == 0 { 0.2 } else { 0.0 }), 0.55, TIMBER);
            k.paint(Mat::Plank, tone(TIMBER, 1.25));
            prism(k, &ring(8, q + 1.0), y0 + h - 0.11, y0 + h);
            let p = ring(8, q + 0.92);
            for (s, e) in ring(8, r0 + out - 0.25).into_iter().enumerate() {
                if (s + i) % 2 == 0 {
                    // (under the corner of the roof, it turns up there)
                    k.fine(1, |k| k.bar(v3(e.x, y0 + h - 0.42, e.y), v3(e.x, y0 + h - 0.10, e.y), 0.02, 0.02));
                    lantern(k, v3(e.x, y0 + h - 0.40, e.y), 0.26);
                }
            }
            for s in 0..8 {
                balusters(k, v3(p[s].x, y0 + h, p[s].y), v3(p[(s + 1) % 8].x, y0 + h, p[(s + 1) % 8].y), 0.86, RED);
            }
        } else {
            curled(k, &ring(8, r0 + out + 0.2), &ring(8, 0.35), (y0 + h - 0.6, y0 + h + 3.4), 0.75, TIMBER);
            let top = y0 + h + 3.3;
            k.paint(Mat::Metal, [0.42, 0.34, 0.18]);
            k.wear = 0.25;
            k.lathe(v3(0.0, top, 0.0), Vec3::Y, &[(0.0, -0.2), (0.75, -0.2), (0.62, 0.35), (0.30, 0.55), (0.10, 0.6), (0.09, 4.6), (0.22, 4.75), (0.26, 5.0), (0.0, 5.4)], 14);
            for j in 0..7 {
                k.lathe(v3(0.0, top + 1.0 + 0.48 * j as f32, 0.0), Vec3::Y, &[(0.0, 0.0), (0.55 - 0.055 * j as f32, 0.02), (0.55 - 0.055 * j as f32, 0.13), (0.0, 0.15)], 14);
            }
        }
    }
    k.weather(from, Mat::Plaster, 0.0, 30.0);
    // floor inside
    k.paint(Mat::Stone, tone(STONE, 0.9));
    prism(k, &ring(8, r(0) - 0.45), -0.2, 0.03);
}

/// A roofed bridge along x, `l` long, its floor at 0; under it posts of stone
/// at `piers` go down to `low`. Inside it is 5.2 m wide and 3.9 m high.
pub fn gallery(k: &mut Kit, l: f32, piers: &[f32], low: f32) {
    let w = 2.85;
    let n = (l / 3.25).round() as usize;
    let x = |i: usize| -l * 0.5 + 0.25 + (l - 0.5) * i as f32 / n as f32;
    k.paint(Mat::Stone, STONE);
    for p in piers {
        // pointed against the stream
        let q = [vec2(p + 0.8, w + 0.3), vec2(p + 0.8, -w - 0.3), vec2(*p, -w - 1.4), vec2(p - 0.8, -w - 0.3), vec2(p - 0.8, w + 0.3), vec2(*p, w + 1.4)];
        prism(k, &q, low, -0.85);
    }
    // beams of whole logs, by layers
    k.paint(Mat::Wood, tone(TIMBER, 1.1));
    for j in 0..5 {
        let z = -w + 0.2 + (2.0 * w - 0.4) * j as f32 / 4.0;
        k.bar(v3(-l * 0.5, -0.55, z), v3(l * 0.5, -0.55, z), 0.34, 0.52);
    }
    for p in piers {
        for (y, e) in [(-0.72, 2.6)] {
            k.bar(v3(p - e, y, -w - 0.04), v3(p + e, y, -w - 0.04), 0.26, 0.24);
            k.bar(v3(p - e, y, w + 0.04), v3(p + e, y, w + 0.04), 0.26, 0.24);
        }
    }
    k.paint(Mat::Plank, tone(TIMBER, 1.5));
    k.within(turn(FRAC_PI_2), |k| k.block(v3(-w - 0.25, -0.28, -l * 0.5), v3(w + 0.25, 0.0, l * 0.5), 0.0));
    let h = 4.5;
    for i in 0..=n {
        for s in [-1.0f32, 1.0] {
            k.paint(Mat::Wood, tone(TIMBER, 1.2));
            k.cone(v3(x(i), 0.0, s * w), v3(x(i), h + 0.35, s * w), 0.15, 0.14, 10, true);
            if i < n {
                balusters(k, v3(x(i) + 0.14, 0.0, s * w), v3(x(i + 1) - 0.14, 0.0, s * w), 0.92, tone(TIMBER, 1.25));
                k.paint(Mat::Wood, tone(TIMBER, 1.1));
                k.fine(1, |k| for (a, d) in [(x(i) + 0.12, 1.0f32), (x(i + 1) - 0.12, -1.0)] {
                    k.bar(v3(a, h - 0.75, s * w), v3(a + d * 0.6, h - 0.08, s * w), 0.07, 0.10);
                });
            }
        }
        // across: beam, a short post, the next one
        k.paint(Mat::Wood, tone(TIMBER, 1.1));
        k.bar(v3(x(i), h + 0.12, -w), v3(x(i), h + 0.12, w), 0.18, 0.25);
        k.bar(v3(x(i), h + 0.2, 0.0), v3(x(i), h + 1.55, 0.0), 0.15, 0.15);
        k.fine(1, |k| for s in [-1.0f32, 1.0] {
            k.bar(v3(x(i), h + 0.2, s * 1.45), v3(x(i), h + 0.92, s * 1.45), 0.13, 0.13);
            k.bar(v3(x(i), h + 0.32, s * w), v3(x(i), h + 1.6, 0.0), 0.10, 0.12);
        });
        if i % 2 == 1 {
            lantern(k, v3(x(i), h, 0.0), 0.2);
        }
    }
    for s in [-1.0f32, 1.0] {
        k.bar(v3(-l * 0.5, h + 0.30, s * w), v3(l * 0.5, h + 0.30, s * w), 0.16, 0.24);
        let y = |z: f32| h + 1.85 - z * 0.50;
        for q in [[0.0f32, 1.9], [1.9, w + 1.15]] {
            k.paint(Mat::Shingle, TILE);
            let e = l * 0.5 + 0.7;
            let c = |x: f32, z: f32| v3(x * s, y(z) + if z > 2.0 { 0.18 } else { 0.0 }, z * s);
            plate(k, [c(-e, q[1]), c(e, q[1]), c(e, q[0]), c(-e, q[0])], 0.10, (Mat::Plank, TIMBER));
        }
    }
    crest(k, l * 0.5 + 0.5, h + 1.92);
    // three little towers on it
    for (x, a, two) in [(0.0, 2.1, true), (-l * 0.36, 1.6, false), (l * 0.36, 1.6, false)] {
        k.within(by(x, 0.0, 0.0), |k| {
            k.paint(Mat::Plank, tone(TIMBER, 1.3));
            k.block(v3(-a, h + 0.75, -a), v3(a, h + 2.75, a), 0.02);
            curled(k, &rect(a + 1.0, a + 1.0), &rect(if two { a * 0.62 } else { 0.06 }, if two { a * 0.62 } else { 0.06 }), (h + 2.62, h + if two { 3.6 } else { 4.5 }), 0.55, TIMBER);
            if two {
                k.paint(Mat::Plank, tone(TIMBER, 1.3));
                k.block(v3(-a * 0.62, h + 3.0, -a * 0.62), v3(a * 0.62, h + 4.5, a * 0.62), 0.02);
                curled(k, &rect(a * 0.62 + 0.9, a * 0.62 + 0.9), &rect(0.06, 0.06), (h + 4.4, h + 6.2), 0.5, TIMBER);
            }
            knob(k, h + if two { 6.15 } else { 4.45 }, 0.75);
        });
    }
}

/// Broad steps of stone from the origin down along x, `w` wide, by `h`.
pub fn steps(k: &mut Kit, h: f32, run: f32, w: f32) {
    let n = (h / 0.155).round() as i32;
    k.paint(Mat::Stone, STONE);
    for i in 0..n {
        let (x, y) = (run * i as f32 / n as f32, -h * i as f32 / n as f32);
        k.block(v3(x + if i > 0 { 0.002 } else { 0.0 }, -h - 0.5, -w * 0.5), v3(x + run / n as f32 + 0.002, y, w * 0.5), 0.012);
    }
    for s in [-1.0f32, 1.0] {
        k.paint(Mat::Stone, tone(STONE, 1.06));
        let z = s * (w * 0.5 + 0.17);
        let l = run.hypot(h);
        k.within(by(0.0, 0.17, z) * Affine3A::from_rotation_z((-h).atan2(run)), |k| k.block(v3(-0.1, -0.5, -0.166), v3(l, 0.12, 0.166), 0.02));
    }
}

/// A low bridge of slabs on short posts, along a line; its top at `y`, posts
/// down to `low`.
pub fn zigzag(k: &mut Kit, line: &[Vec2], y: f32, low: f32) {
    for (i, w) in line.windows(2).enumerate() {
        let d = w[1] - w[0];
        let l = d.length() + 0.85;
        k.within(Affine3A::from_rotation_translation(Quat::from_rotation_y((-d.y).atan2(d.x)), v3(w[0].x, y, w[0].y)) * by(-0.85 * 0.5, 0.0, 0.0), |k| {
            let o = 0.004 * (i % 2) as f32;
            let n = (l / 2.4).ceil() as i32;
            k.paint(Mat::Stone, tone(STONE, 1.05));
            for j in 0..n {
                k.block(v3(l * j as f32 / n as f32 + 0.008, -0.20, -0.85 + o), v3(l * (j + 1) as f32 / n as f32 - 0.008, -o, 0.85 - o), 0.015);
            }
            for j in 0..n {
                let x = l * (j as f32 + 0.5) / n as f32;
                for s in [-1.0f32, 1.0] {
                    k.paint(Mat::Stone, tone(STONE, 0.9));
                    k.block(v3(x - 0.12, low - y, s * 0.6 - 0.12), v3(x + 0.12, -0.19, s * 0.6 + 0.12), 0.0);
                    k.paint(Mat::Stone, STONE);
                    k.block(v3(x - 0.09, -0.15, s * 0.74 - 0.09), v3(x + 0.09, 0.55, s * 0.74 + 0.09), 0.015);
                }
            }
            k.paint(Mat::Stone, STONE);
            for s in [-1.0f32, 1.0] {
                k.block(v3(0.9, 0.36, s * 0.74 - 0.05), v3(l - 0.9, 0.46, s * 0.74 + 0.05), 0.01);
            }
        });
    }
}

/// Half the width of a round gate, and how high its middle lies.
pub const MOON: (f32, f32) = (2.65, 2.45);

/// A garden wall along x, `len` long and `h` high, looks to both sides; with a
/// round gate at `moon`, and small windows in between.
pub fn garden_wall(k: &mut Kit, len: f32, h: f32, low: f32, moon: Option<f32>, seed: i32) {
    const T: f32 = 0.36;
    let from = k.v.len();
    let (r, c) = MOON;
    let ends = moon.map_or(vec![(0.0, len)], |m| vec![(0.0, m - r - 0.6), (m + r + 0.6, len)]);
    for (e, (a, b)) in ends.iter().enumerate() {
        if b - a < 0.05 {
            continue;
        }
        let n = ((b - a) / 4.2) as usize;
        let g: Vec<Gap> = (0..n).map(|i| gap((b - a) * (i as f32 + 0.5) / n as f32, 0.95, 1.35, 0.95, 0.0)).collect();
        k.within(by(*a, 0.0, T * 0.5), |k| {
            k.paint(Mat::Plaster, LIME);
            house::wall(k, Wall { len: b - a, thick: T, gaps: &g, broken: 0.0, round: 0.0 }, &|_| low, &|_| h);
            // windows of tiles set on edge
            for (i, g) in g.iter().enumerate() {
                k.paint(Mat::Shingle, tone(TILE, 1.15));
                let (mx, my) = ((g.x0 + g.x1) * 0.5, (g.y0 + g.y1) * 0.5);
                for (lo, hi) in [((g.x0 - 0.05, g.y0 - 0.05), (g.x0 + 0.04, g.y1 + 0.05)), ((g.x1 - 0.04, g.y0 - 0.05), (g.x1 + 0.05, g.y1 + 0.05)), ((g.x0 + 0.04, g.y0 - 0.05), (g.x1 - 0.04, g.y0 + 0.04)), ((g.x0 + 0.04, g.y1 - 0.04), (g.x1 - 0.04, g.y1 + 0.05))] {
                    k.block(v3(lo.0, lo.1, -T - 0.03), v3(hi.0, hi.1, 0.03), 0.01);
                }
                for j in 0..8 {
                    let t = TAU * j as f32 / 8.0 + (seed + e as i32 + i as i32) as f32 * 0.4;
                    let q = v3(mx + 0.43 * t.cos(), my + 0.43 * t.sin(), -T * 0.5);
                    k.bar(v3(mx, my, -T * 0.5) + (q - v3(mx, my, -T * 0.5)) * 0.35, q, 0.10, 0.035);
                }
                k.tube(v3(mx, my, -T * 0.5 - 0.05), v3(mx, my, -T * 0.5 + 0.05), 0.17, 10);
            }
        });
        let short = if moon.is_some() { 0.0 } else { 0.1 };
        coping(k, a - if e == 0 { 0.1 } else { 0.0 }, b + if e == 1 { 0.1 } else { short }, h, 0.0, T);
    }
    if let Some(m) = moon {
        // the wall around it, by strips
        let (x0, x1, top) = (-r - 0.6, r + 0.6, c + r + 0.55);
        k.within(by(m, 0.0, 0.0), |k| {
            let mut xs = vec![x0];
            xs.extend((0..=22).map(|i| -r * (i as f32 / 22.0 * PI).cos()));
            xs.push(x1);
            k.paint(Mat::Plaster, LIME);
            for w in xs.windows(2) {
                let (a, b) = (w[0], w[1]);
                let half = |x: f32| (r * r - x * x).max(0.0).sqrt();
                let inside = (a + b).abs() * 0.5 < r;
                let spans = if inside { vec![((low, low), (c - half(a), c - half(b))), ((c + half(a), c + half(b)), (top, top))] } else { vec![((low, low), (top, top))] };
                for (n, (y0, y1)) in spans.into_iter().enumerate() {
                    if y1.0.max(y1.1) < 0.02 {
                        continue;
                    }
                    let z = T * 0.5;
                    k.quad([v3(a, y0.0, z), v3(b, y0.1, z), v3(b, y1.1, z), v3(a, y1.0, z)]);
                    k.quad([v3(b, y0.1, -z), v3(a, y0.0, -z), v3(a, y1.0, -z), v3(b, y1.1, -z)]);
                    k.quad([v3(a, y1.0, z), v3(b, y1.1, z), v3(b, y1.1, -z), v3(a, y1.0, -z)]);
                    if inside && n == 1 {
                        k.quad([v3(b, y0.1, z), v3(a, y0.0, z), v3(a, y0.0, -z), v3(b, y0.1, -z)]);
                    }
                }
            }
            for (x, s) in [(x0, -1.0f32), (x1, 1.0)] {
                let z = T * 0.5 * s;
                k.quad([v3(x, low, z), v3(x, low, -z), v3(x, top, -z), v3(x, top, z)]);
            }
            // a ring of cut stone
            k.paint(Mat::Stone, tone(STONE, 0.85));
            let m = 28;
            for i in 0..m {
                let on = |t: f32, o: f32| { let a = TAU * t; (a.sin() * (r + o), c + a.cos() * (r + o)) };
                let (a, b) = ((i as f32 + 0.02) / m as f32, (i as f32 + 0.98) / m as f32);
                if on(a, 0.0).1.max(on(b, 0.0).1) < 0.1 {
                    continue;
                }
                k.slab(&[on(a, -0.03), on(a, 0.20), on(b, 0.20), on(b, -0.03)], -T * 0.5 - 0.05, T * 0.5 + 0.05);
            }
            coping(k, x0 - 0.14, x1 + 0.14, top, 0.0, T);
        });
    }
    k.weather(from, Mat::Plaster, 0.0, h);
}

/// A hall on a terrace, its front to z, one goes through it: two roofs one
/// over the other. Half its width is 8, half its depth 5.4.
pub fn hall(k: &mut Kit, low: f32) {
    let (a, b) = (8.0f32, 5.4f32);
    k.paint(Mat::Stone, STONE);
    k.block(v3(-a - 2.2, low, -b - 2.4), v3(a + 2.2, 0.0, b + 2.4), 0.03);
    k.paint(Mat::Stone, tone(STONE, 1.08));
    k.block(v3(-a - 2.3, -0.16, -b - 2.5), v3(a + 2.3, 0.03, b + 2.5), 0.02);
    for s in [0.0f32, PI] {
        k.within(turn(s), |k| for j in 0..3 {
            k.paint(Mat::Stone, tone(STONE, 1.05));
            let z = b + 2.5 + 0.34 * j as f32;
            k.block(v3(-3.0, low, z + 0.002), v3(3.0, -0.12 - 0.15 * j as f32, z + 0.342), 0.015);
        });
    }
    let h = 4.9;
    let xs = [-a, -2.95, 2.95, a];
    for z in [-b, b] {
        for x in xs {
            post(k, v3(x, 0.03, z), h, 0.24, RED);
            arms(k, v3(x, h, z), vec2(0.0, z.signum()), tone(TIMBER, 1.3));
        }
        k.paint(Mat::Wood, RED);
        k.bar(v3(-a, h - 0.22, z), v3(a, h - 0.22, z), 0.26, 0.42);
        // doors stand at both sides of the way
        for (x0, x1) in [(xs[0], xs[1]), (xs[2], xs[3])] {
            k.within(if z > 0.0 { by(x0 + 0.24, 0.03, z + 0.05) } else { turn(PI) * by(-x1 + 0.24, 0.03, -z + 0.05) }, |k| {
                let g = gap((x1 - x0 - 0.48) * 0.5, x1 - x0 - 0.48, 0.0, h - 0.5, 0.0);
                lattice(k, &g, RED, true, x0 as i32);
            });
        }
        k.paint(Mat::Plank, tone(RED, 0.8));
        k.block(v3(-1.7, h - 0.95, z - 0.05), v3(1.7, h - 0.42, z + 0.05), 0.01);
    }
    // closed at the sides
    let from = k.v.len();
    for s in [-1.0f32, 1.0] {
        k.within(turn(s * FRAC_PI_2) * by(-b, 0.0, a + 0.14), |k| {
            k.paint(Mat::Plaster, tone([0.60, 0.30, 0.22], 1.0));
            house::wall(k, Wall { len: 2.0 * b, thick: 0.3, gaps: &[], broken: 0.0, round: 0.0 }, &|_| -0.05, &|_| h);
        });
    }
    k.weather(from, Mat::Plaster, 0.0, h);
    k.paint(Mat::Plank, tone(TIMBER, 1.2));
    k.block(v3(-a + 0.1, h - 0.02, -b + 0.1), v3(a - 0.1, h + 0.14, b - 0.1), 0.0);
    curled(k, &rect(a + 2.0, b + 2.0), &rect(a - 1.7, b - 1.7), (h + 0.35, h + 2.35), 0.85, TIMBER);
    k.paint(Mat::Plank, RED);
    k.block(v3(-a + 1.72, h + 0.5, -b + 1.72), v3(a - 1.72, h + 3.7, b - 1.72), 0.02);
    curled(k, &rect(a - 0.1, b - 0.1), &rect(a - 3.6, 0.05), (h + 3.3, h + 6.6), 0.95, TIMBER);
    crest(k, a - 3.6, h + 6.6);
    for x in [-1.3f32, 1.3] {
        lantern(k, v3(x, h - 0.42, b + 0.35), 0.3);
        k.paint(Mat::Wood, TIMBER);
        k.fine(1, |k| k.bar(v3(x, h - 0.40, b - 0.1), v3(x, h - 0.40, b + 0.45), 0.06, 0.07));
    }
}

/// A roof on posts along a quay, along x from 0 to `l`, its middle at z = 0:
/// 5 m between the posts, 3.6 m high.
pub fn arcade(k: &mut Kit, l: f32) {
    let (w, h) = (2.85, 4.25);
    let n = (l / 3.4).round() as usize;
    for i in 0..=n {
        let x = 0.2 + (l - 0.4) * i as f32 / n as f32;
        for s in [-1.0f32, 1.0] {
            post(k, v3(x, 0.0, s * w), h + 0.2, 0.12, tone(TIMBER, 1.2));
        }
        k.paint(Mat::Wood, tone(TIMBER, 1.1));
        k.bar(v3(x, h + 0.12, -w), v3(x, h + 0.12, w), 0.15, 0.22);
        k.bar(v3(x, h + 0.2, 0.0), v3(x, h + 1.0, 0.0), 0.12, 0.12);
        if i % 2 == 1 {
            lantern(k, v3(x, h, 0.0), 0.2);
        }
    }
    for s in [-1.0f32, 1.0] {
        k.paint(Mat::Wood, tone(TIMBER, 1.1));
        k.bar(v3(0.0, h + 0.28, s * w), v3(l, h + 0.28, s * w), 0.14, 0.2);
        k.paint(Mat::Shingle, TILE);
        let c = |x: f32, z: f32| v3(if s > 0.0 { x } else { l - x }, h + 1.28 - 0.31 * z, z * s);
        plate(k, [c(-0.3, w + 0.55), c(l + 0.3, w + 0.55), c(l + 0.3, 0.0), c(-0.3, 0.0)], 0.09, (Mat::Plank, TIMBER));
    }
    k.paint(Mat::Shingle, tone(TILE, 0.72));
    k.block(v3(-0.34, h + 1.2, -0.12), v3(l + 0.34, h + 1.52, 0.12), 0.03);
}

/// A boat with a roof of mats, floats at 0; along x, 6.4 m long.
pub fn sampan(k: &mut Kit, roof: bool, seed: i32) {
    let col = tone([0.25, 0.20, 0.15], 0.8 + 0.6 * dice(seed, 1));
    k.within(Affine3A::from_scale(v3(1.45, 1.05, 1.02)), |k| house::boat(k, col));
    if roof {
        k.paint(Mat::Plank, [0.44, 0.36, 0.23]);
        let p = |i: usize, r: f32| { let a = PI * i as f32 / 8.0; vec2(a.cos() * 0.80 * r, 0.34 + a.sin() * 1.15 * r) };
        for i in 0..8 {
            let (a, b, c, d) = (p(i, 1.0), p(i + 1, 1.0), p(i + 1, 0.95), p(i, 0.95));
            let (x0, x1) = (-1.35, 1.05);
            k.quad([v3(x0, a.y, a.x), v3(x1, a.y, a.x), v3(x1, b.y, b.x), v3(x0, b.y, b.x)]);
            k.quad([v3(x0, c.y, c.x), v3(x1, c.y, c.x), v3(x1, d.y, d.x), v3(x0, d.y, d.x)]);
            for (x, s) in [(x0, false), (x1, true)] {
                let q = [v3(x, a.y, a.x), v3(x, d.y, d.x), v3(x, c.y, c.x), v3(x, b.y, b.x)];
                k.quad(if s { q } else { [q[3], q[2], q[1], q[0]] });
            }
        }
    }
}

/// A raft of bamboo, its bow turned up.
pub fn raft(k: &mut Kit, seed: i32) {
    for i in 0..9 {
        let z = -0.64 + 0.16 * i as f32;
        k.paint(Mat::Wood, tone([0.50, 0.46, 0.27], 0.8 + 0.35 * dice(seed + i, 1)));
        let l = 3.4 + 0.3 * dice(seed + i, 2);
        k.tube(v3(-l, -0.02, z), v3(l * 0.62, -0.02, z), 0.082, 7);
        k.cone(v3(l * 0.60, -0.02, z), v3(l, 0.42, z), 0.082, 0.06, 7, true);
    }
    k.paint(Mat::Wood, TIMBER);
    for x in [-2.6f32, -0.4, 1.8] {
        k.bar(v3(x, 0.09, -0.75), v3(x, 0.09, 0.75), 0.08, 0.06);
    }
    // a basket for the fish
    k.paint(Mat::Plank, [0.45, 0.34, 0.20]);
    k.lathe(v3(-1.6, 0.06, 0.2), Vec3::Y, &[(0.0, 0.0), (0.22, 0.0), (0.30, 0.22), (0.17, 0.42), (0.20, 0.5), (0.14, 0.5), (0.0, 0.3)], 10);
}

/// A wheel that lifts water, `r` its radius; it turns around z, its axle at `r - 0.35`.
pub fn wheel(k: &mut Kit, r: f32) {
    let wood = [0.33, 0.27, 0.20];
    let y = r - 0.35;
    k.paint(Mat::Wood, wood);
    k.tube(v3(0.0, y, -1.5), v3(0.0, y, 1.5), 0.13, 10);
    let n = 18;
    let on = |i: usize, r: f32, z: f32| { let a = TAU * i as f32 / n as f32; v3(r * a.cos(), y + r * a.sin(), z) };
    for i in 0..n {
        for z in [-0.5f32, 0.5] {
            k.bar(on(i, 0.1, z), on(i, r, z), 0.05, 0.07);
            k.bar(on(i, r * 0.93, z), on(i + 1, r * 0.93, z), 0.05, 0.09);
        }
        // paddles
        k.bar(on(i, r * 0.80, 0.0), on(i, r, 0.0), 0.95, 0.03);
    }
    for z in [-1.25f32, 1.25] {
        for x in [-0.9f32, 0.9] {
            k.bar(v3(x, -2.1, z), v3(0.0, y + 0.25, z), 0.16, 0.16);
        }
        k.bar(v3(-0.75, y * 0.4, z), v3(0.75, y * 0.4, z), 0.09, 0.12);
    }
}

/// A trader's stand: posts of bamboo, a roof of cloth, a table.
pub fn booth(k: &mut Kit, seed: i32) {
    let d = |c: i32| dice(seed, c);
    k.paint(Mat::Wood, [0.46, 0.41, 0.25]);
    for (x, z, h) in [(-1.5f32, -0.95f32, 2.45f32), (1.5, -0.95, 2.45), (-1.5, 0.95, 2.05), (1.5, 0.95, 2.05)] {
        k.cone(v3(x, -0.25, z), v3(x, h, z), 0.045, 0.04, 7, true);
    }
    k.paint(CLOTH, [[0.42, 0.16, 0.12], [0.22, 0.30, 0.36], [0.50, 0.44, 0.32], [0.26, 0.32, 0.22]][(d(1) * 3.99) as usize]);
    k.foot = -999.0;
    let y = |x: f32, z: f32| 2.27 - 0.21 * z - 0.13 * (1.0 - (x / 1.7).powi(2));
    for i in 0..6 {
        let (a, b) = (-1.7 + 3.4 * i as f32 / 6.0, -1.7 + 3.4 * (i + 1) as f32 / 6.0);
        let q = [v3(a, y(a, 1.25), 1.25), v3(b, y(b, 1.25), 1.25), v3(b, y(b, -1.1), -1.1), v3(a, y(a, -1.1), -1.1)];
        k.quad(q);
        k.quad([q[3], q[2], q[1], q[0]].map(|p| p - Vec3::Y * 0.015));
    }
    k.paint(Mat::Plank, tone(TIMBER, 1.5));
    k.block(v3(-1.3, 0.70, -0.35), v3(1.3, 0.76, 0.55), 0.01);
    for (x, z) in [(-1.2f32, -0.25f32), (1.2, -0.25), (-1.2, 0.45), (1.2, 0.45)] {
        k.block(v3(x - 0.04, -0.15, z - 0.04), v3(x + 0.04, 0.70, z + 0.04), 0.0);
    }
    lantern(k, v3(-1.32, 2.22, 0.93), 0.17);
    k.fine(1, |k| for i in 0..8 {
        // baskets with fruit and greens
        let p = v3(-1.0 + 0.66 * (i % 4) as f32, 0.76, -0.12 + 0.42 * (i / 4) as f32);
        k.paint(Mat::Plank, [0.48, 0.37, 0.22]);
        k.lathe(p, Vec3::Y, &[(0.0, 0.0), (0.17, 0.0), (0.24, 0.13), (0.21, 0.13), (0.0, 0.05)], 10);
        k.paint(CLOTH, [[0.62, 0.30, 0.06], [0.50, 0.10, 0.06], [0.28, 0.36, 0.12], [0.60, 0.50, 0.22]][(d(10 + i) * 3.99) as usize]);
        k.lathe(p + Vec3::Y * 0.09, Vec3::Y, &[(0.21, 0.0), (0.15, 0.09), (0.0, 0.14)], 9);
    });
}

/// What stands about: 0 jars, 1 crates and baskets, 2 firewood, 3 clothes to
/// dry, 4 a hand cart, 5 a bench.
pub fn things(k: &mut Kit, what: usize, seed: i32) {
    let d = |c: i32| dice(seed, c);
    match what {
        0 => for i in 0..4 {
            let h = 0.55 + 0.35 * d(i);
            let r = h * 0.42;
            k.paint(Mat::Metal, tone([0.20, 0.13, 0.09], 0.8 + 0.7 * d(10 + i)));
            k.wear = 0.15;
            k.lathe(v3(-0.95 + 0.72 * i as f32, -0.03, 0.22 * (i % 2) as f32), Vec3::Y, &[(0.0, 0.0), (r * 0.6, 0.0), (r, h * 0.45), (r * 0.94, h * 0.72), (r * 0.6, h * 0.92), (r * 0.66, h), (r * 0.5, h), (0.0, h * 0.9)], 12);
        },
        1 => for i in 0..3 {
            k.within(by(-0.75 + 0.75 * i as f32, 0.0, 0.1 * d(i)) * turn(0.5 * d(5 + i) - 0.25), |k| {
                if d(20 + i) < 0.5 {
                    k.paint(Mat::Plank, tone([0.46, 0.36, 0.24], 0.8 + 0.4 * d(8 + i)));
                    k.block(v3(-0.3, -0.03, -0.24), v3(0.3, 0.42, 0.24), 0.01);
                    k.paint(Mat::Wood, [0.34, 0.26, 0.17]);
                    for y in [0.03, 0.31] {
                        k.block(v3(-0.32, y, -0.26), v3(0.32, y + 0.07, 0.26), 0.005);
                    }
                } else {
                    k.paint(Mat::Plank, [0.47, 0.37, 0.22]);
                    k.lathe(v3(0.0, -0.02, 0.0), Vec3::Y, &[(0.0, 0.0), (0.24, 0.0), (0.33, 0.36), (0.29, 0.36), (0.0, 0.2)], 12);
                }
            });
        },
        2 => for i in 0..18 {
            let (r, c) = if i < 7 { (0, i) } else if i < 13 { (1, i - 7) } else { (2, i - 13) };
            k.paint(Mat::Wood, tone([0.40, 0.31, 0.22], 0.7 + 0.6 * d(i)));
            let x = -0.55 + 0.17 * c as f32 + 0.085 * r as f32;
            k.tube(v3(x, 0.06 + 0.15 * r as f32, -0.45 - 0.1 * d(40 + i)), v3(x, 0.06 + 0.15 * r as f32, 0.45 + 0.1 * d(60 + i)), 0.08, 6);
        },
        3 => {
            k.paint(Mat::Wood, [0.46, 0.41, 0.25]);
            for x in [-1.5f32, 1.5] {
                k.cone(v3(x, -0.25, 0.0), v3(x, 2.0, 0.0), 0.04, 0.03, 6, true);
            }
            k.bar(v3(-1.7, 1.95, 0.0), v3(1.7, 1.95, 0.0), 0.04, 0.04);
            k.foot = -999.0;
            for i in 0..5 {
                k.paint(CLOTH, [[0.20, 0.27, 0.40], [0.60, 0.57, 0.50], [0.45, 0.15, 0.12], [0.34, 0.36, 0.38], [0.55, 0.42, 0.20]][(d(i) * 4.99) as usize]);
                let (x, w, h) = (-1.35 + 0.56 * i as f32, 0.40 + 0.1 * d(10 + i), 0.7 + 0.35 * d(20 + i));
                k.block(v3(x, 1.94 - h, -0.024), v3(x + w, 1.99, 0.024), 0.0);
            }
        }
        4 => {
            k.paint(Mat::Plank, tone(TIMBER, 1.6));
            k.block(v3(-0.95, 0.55, -0.45), v3(0.95, 0.62, 0.45), 0.01);
            for z in [-0.42f32, 0.42] {
                k.block(v3(-0.95, 0.62, z - 0.03), v3(0.95, 0.86, z + 0.03), 0.008);
                k.bar(v3(0.9, 0.58, z), v3(2.0, 0.72, z), 0.05, 0.06);
                k.tube(v3(0.0, 0.40, z * 1.18), v3(0.0, 0.40, z * 1.30), 0.42, 14);
            }
            k.tube(v3(0.0, 0.40, -0.55), v3(0.0, 0.40, 0.55), 0.04, 6);
            k.bar(v3(1.7, 0.70, -0.2), v3(1.75, -0.03, -0.2), 0.05, 0.05);
        }
        _ => {
            k.paint(Mat::Stone, tone(STONE, 1.1));
            k.block(v3(-0.85, 0.36, -0.22), v3(0.85, 0.48, 0.22), 0.02);
            for x in [-0.6f32, 0.6] {
                k.block(v3(x - 0.1, -0.15, -0.17), v3(x + 0.1, 0.36, 0.17), 0.015);
            }
        }
    }
}

/// Earth in a ring of cut stone for the old tree of a square.
pub fn planter(k: &mut Kit, r: f32) {
    k.paint(Mat::Stone, STONE);
    let (o, i) = (ring(8, r), ring(8, r - 0.32));
    for n in 0..8 {
        let m = (n + 1) % 8;
        let v = |p: Vec2, y: f32| v3(p.x, y, p.y);
        for (a, b, c, d) in [(v(o[n], -0.4), v(o[m], -0.4), v(o[m], 0.52), v(o[n], 0.52)), (v(i[m], 0.2), v(i[n], 0.2), v(i[n], 0.52), v(i[m], 0.52)), (v(o[n], 0.52), v(o[m], 0.52), v(i[m], 0.52), v(i[n], 0.52))] {
            k.quad([a, b, c, d]);
        }
    }
    k.paint(Mat::Rock, [0.20, 0.155, 0.11]);
    prism(k, &ring(8, r - 0.30), -0.4, 0.36);
}
