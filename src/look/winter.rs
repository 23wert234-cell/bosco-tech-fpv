//! What stands in a snowed in valley: snow that lies on roofs and rails,
//! chalets, an arched dam with a gallery inside, galleries against
//! avalanches, a ski jump, a cable car, a hanging bridge, a bus station, a
//! building site with its crane. Each in the present frame of the `Kit`.
use super::desert::shell;
use super::house::*;
use super::kit::*;
use super::parts::{dice, hull};
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// (`Mat::Gravel` is snow in the style of this land)
pub const SNOW: [f32; 3] = [0.665, 0.69, 0.735];
const ICE: [f32; 3] = [0.62, 0.77, 0.86];
const CONCRETE: [f32; 3] = [0.425, 0.445, 0.465];
const STEEL: [f32; 3] = [0.42, 0.45, 0.47];
const DARK: [f32; 3] = [0.33, 0.25, 0.185];
const BEAM: [f32; 3] = [0.52, 0.38, 0.25];

fn by(x: f32, y: f32, z: f32) -> Affine3A {
    Affine3A::from_translation(v3(x, y, z))
}

fn turned(p: Vec3, yaw: f32) -> Affine3A {
    Affine3A::from_rotation_translation(Quat::from_rotation_y(yaw), p)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn tone(c: [f32; 3], t: f32) -> [f32; 3] {
    c.map(|c| c * t)
}

/// To the right of a way at each of its points, level and of length 1 (more
/// where it bends).
fn sides(p: &[Vec3]) -> Vec<Vec3> {
    let n = p.len();
    let d = |i: usize| (p[i + 1] - p[i]).with_y(0.0).normalize_or_zero();
    (0..n).map(|i| {
        let (a, b) = (d(i.saturating_sub(1).min(n - 2)), d(i.min(n - 2)));
        let m = (a + b).normalize_or_zero();
        v3(-m.z, 0.0, m.x) / m.dot(b).max(0.5)
    }).collect()
}

/// A section (right of the way, up) drawn along it, closed at both ends.
pub fn sweep(k: &mut Kit, path: &[Vec3], section: &[(f32, f32)], mat: Mat, col: [f32; 3]) {
    let s = sides(path);
    let rings: Vec<Vec<Vec3>> = path.iter().zip(&s).map(|(p, s)| section.iter().map(|(u, y)| *p + *s * *u + Vec3::Y * *y).collect()).collect();
    shell(k, &rings, true, mat, col);
    k.paint(mat, col);
    let last = path.len() - 1;
    let area: f32 = (0..section.len()).map(|i| { let (a, b) = (section[i], section[(i + 1) % section.len()]); a.0 * b.1 - b.0 * a.1 }).sum();
    for (r, d) in [(&rings[0], path[0] - path[1]), (&rings[last], path[last] - path[last - 1])] {
        // ears of a shape that may be hollow
        let mut left: Vec<usize> = (0..section.len()).collect();
        if area < 0.0 {
            left.reverse();
        }
        let cross = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
        while left.len() > 2 {
            let n = left.len();
            let i = (0..n).find(|&i| {
                let (a, b, c) = (section[left[(i + n - 1) % n]], section[left[i]], section[left[(i + 1) % n]]);
                cross(a, b, c) > 1e-6 && left.iter().all(|&q| { let p = section[q]; p == a || p == b || p == c || cross(a, b, p) < 0.0 || cross(b, c, p) < 0.0 || cross(c, a, p) < 0.0 })
            }).unwrap_or(0);
            let t = [left[(i + n - 1) % n], left[i], left[(i + 1) % n]].map(|q| r[q]);
            let nr = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
            let t = if nr.dot(d) > 0.0 { t } else { [t[0], t[2], t[1]] };
            let nr = if nr.dot(d) > 0.0 { nr } else { -nr };
            let q = t.map(|p| k.vert(p, nr));
            k.tri(q);
            left.remove(i);
        }
    }
}

// ---- snow ----

/// Snow along a way: from `a` to `b` beside it, lying on `base` (height over
/// the way there), `t` thick, round at its edges, higher here and lower there.
pub fn lay(k: &mut Kit, path: &[Vec3], (a, b): (f32, f32), base: &dyn Fn(f32) -> f32, t: f32, seed: i32) {
    let mut p: Vec<Vec3> = Vec::new();
    for w in path.windows(2) {
        let n = (w[0].distance(w[1]) / 1.3).ceil().max(1.0) as usize;
        p.extend((0..n).map(|i| w[0].lerp(w[1], i as f32 / n as f32)));
    }
    p.push(path[path.len() - 1]);
    // short pieces for its round ends
    let d0 = (p[1] - p[0]).normalize_or_zero();
    let m = p.len();
    let d1 = (p[m - 2] - p[m - 1]).normalize_or_zero();
    let l = p[0].distance(p[m - 1]).min(1.0);
    p.insert(1, p[0] + d0 * (0.16 * l).min(0.16));
    p.insert(m, p[m] + d1 * (0.16 * l).min(0.16));
    let s = sides(&p);
    let m = p.len();
    let noise = |x: f32, y: f32| places::noise2(x, y, seed as f32 * 0.37 + 3.0);
    let wide = b - a;
    let n = ((wide / 0.75).ceil() as usize).clamp(4, 14);
    let mut us = vec![0.0, (0.10 / wide).min(0.1), (0.32 / wide).min(0.2)];
    us.extend((1..n).map(|i| i as f32 / n as f32).filter(|u| *u > 0.7 / wide.max(2.6) && *u < 1.0 - 0.7 / wide.max(2.6)));
    us.extend([1.0 - (0.32 / wide).min(0.2), 1.0 - (0.10 / wide).min(0.1), 1.0]);
    let mut run = 0.0;
    let rings: Vec<Vec<Vec3>> = (0..m).map(|i| {
        if i > 0 {
            run += p[i].distance(p[i - 1]);
        }
        let end = if i == 0 || i == m - 1 { 0.0 } else if i == 1 || i == m - 2 { 0.72 } else { 1.0 };
        let q = |u: f32, up: f32| p[i] + s[i] * (a + wide * u) + Vec3::Y * (base(a + wide * u) + up);
        let mut r: Vec<Vec3> = us.iter().enumerate().map(|(j, u)| {
            let e = j.min(us.len() - 1 - j);
            let edge = [0.45f32, 0.80, 0.97][e.min(2)].min(if e > 2 { 1.0 } else { 0.97 });
            let h = t * end * edge * (0.86 + 0.34 * noise(run / 2.7, u * wide / 1.9) + 0.14 * noise(run / 0.8, u * wide / 0.8 + 7.0));
            // it leans out a little
            let lean = if e == 0 { (u - 0.5).signum() * 0.03 } else { 0.0 };
            q(*u, -0.02) + s[i] * lean + Vec3::Y * (h + 0.02) * if end == 0.0 { 0.0 } else { 1.0 }
        }).collect();
        r.push(q(1.0, -0.02));
        r.extend(us.iter().rev().skip(1).step_by(2).filter(|u| **u > 0.02 && **u < 0.98).map(|u| q(*u, -0.02)));
        r.push(q(0.0, -0.02));
        r
    }).collect();
    shell(k, &rings, true, Mat::Gravel, SNOW);
}

/// Snow on something level between two corners (x, z).
pub fn pillow(k: &mut Kit, x: (f32, f32), z: (f32, f32), y: f32, t: f32, seed: i32) {
    if x.1 - x.0 > z.1 - z.0 {
        let c = (z.0 + z.1) * 0.5;
        lay(k, &[v3(x.0, y, c), v3(x.1, y, c)], (z.0 - c, z.1 - c), &|_| 0.0, t, seed);
    } else {
        let c = (x.0 + x.1) * 0.5;
        lay(k, &[v3(c, y, z.1), v3(c, y, z.0)], (x.0 - c, x.1 - c), &|_| 0.0, t, seed);
    }
}

/// Icicles from a to b, the longest `l`.
pub fn icicles(k: &mut Kit, a: Vec3, b: Vec3, l: f32, seed: i32) {
    let was = k.solid;
    k.solid = false;
    k.fine(1, |k| {
        k.paint(Mat::Gravel, ICE);
        let n = (a.distance(b) / 0.21) as i32;
        for i in 0..n {
            let d = |c: i32| dice(seed * 613 + i, c);
            if d(1) < 0.30 {
                continue;
            }
            let p = a.lerp(b, (i as f32 + d(2)) / n as f32);
            let l = l * (0.18 + 0.82 * d(3) * d(4));
            k.cone(p, p - Vec3::Y * l, 0.016 + 0.030 * l, 0.002, 5, false);
        }
    });
    k.solid = was;
}

/// Snow on the roof of a house (see `roof` in house.rs): thicker towards the
/// eaves, its edge ragged; here and there a piece has slid off and lies below
/// (`fallen`), icicles where it still hangs over; it melts around a chimney.
pub fn cap(k: &mut Kit, h: &House, t: f32, flue: Option<(f32, f32)>, fallen: bool) {
    let slope = (h.ridge - h.eaves) / h.a;
    let l = (1.0 + slope * slope).sqrt();
    let (e, z) = (h.a + h.over.0 - 0.02, h.b + h.over.1 + 0.02);
    let top = |x: f32| (h.ridge - slope * x.abs() + 0.12 * l + 0.03 - 0.10 * (1.0 - (x.abs() / 0.5).min(1.0))).min(h.ridge + 0.12 * l + 0.03);
    let d = |c: i32| dice(h.seed * 37 + 11, c);
    let noise = |x: f32, y: f32| places::noise2(x, y, h.seed as f32 * 0.37 + 3.0);
    // side, middle, half as wide, from how far down
    let slid: Vec<(f32, f32, f32, f32)> = (0..3).filter(|i| d(10 + i) < [0.92, 0.72, 0.35][*i as usize]).map(|i| {
        let w = 0.9 + 1.7 * d(20 + i);
        (if (d(30) < 0.5) == (i != 1) { 1.0 } else { -1.0 }, (z - 1.0) * (2.0 * d(40 + i) - 1.0), w, e * (0.18 + 0.55 * d(50 + i)))
    }).collect();
    let bare = |x: f32, c: f32| slid.iter().filter(|s| s.0 * x > 0.0).map(|s| {
        let m = (s.2 - (c - s.1).abs()).min(x.abs() - s.3) + 0.45 * noise(x / 1.1, c / 1.1) + 0.2 * noise(x / 0.45, c / 0.45);
        (m / 0.28).clamp(0.0, 1.0)
    }).fold(0.0, f32::max);
    let (n, m) = ((2.0 * e / 0.46).ceil() as usize, (2.0 * z / 0.5).ceil() as usize);
    let mut us: Vec<f32> = vec![0.0, 0.07 / e, 0.2 / e];
    us.extend((1..n).map(|i| 2.0 * i as f32 / n as f32).filter(|u| *u > 0.38 / e && *u < 2.0 - 0.38 / e));
    us.extend([2.0 - 0.2 / e, 2.0 - 0.07 / e, 2.0]);
    let mut vs: Vec<f32> = vec![0.0, 0.0, 0.14 / z];
    vs.extend((1..m).map(|i| 2.0 * i as f32 / m as f32).filter(|v| *v > 0.34 / z && *v < 2.0 - 0.34 / z));
    vs.extend([2.0 - 0.14 / z, 2.0, 2.0]);
    let last = vs.len() - 1;
    const LOW: f32 = -0.075;
    let rings: Vec<Vec<Vec3>> = vs.iter().enumerate().map(|(i, v)| {
        let c = z * (1.0 - v);
        let end = [0.0f32, 0.55, 0.86][i.min(last - i).min(2)];
        let end = if i.min(last - i) > 2 { 1.0 } else { end };
        // (x, how far out of the slope)
        let at = |u: f32, up: f32| {
            let s = u - 1.0;
            let out = s.signum() * (0.16 * noise(c / 1.5, s.signum() * 9.0) + 0.07 * noise(c / 0.5, s.signum() * 5.0)) * smooth(0.90, 1.0, s.abs());
            let x = e * s + out;
            let gable = -c.signum() * (0.13 + 0.13 * noise(x / 1.2, c.signum() * 4.0)).max(0.035) * smooth(z - 0.5, z, c.abs());
            v3(x, top(x) - 0.03 + up, c + gable)
        };
        let mut r: Vec<Vec3> = us.iter().enumerate().map(|(j, u)| {
            let q = j.min(us.len() - 1 - j);
            let edge = if q > 2 { 1.0 } else { [0.42f32, 0.80, 0.96][q] };
            let x = e * (u - 1.0);
            let mut y = t * edge * (0.78 + 0.34 * (x / e).powi(2) + 0.60 * noise(x / 2.6, c / 3.1) + 0.34 * noise(x / 1.0, c / 1.15));
            if let Some((a, b)) = flue {
                y *= 0.12 + 0.88 * smooth(0.55, 1.15, vec2(x - a, (c - b) * 0.85).length() + 0.15 * noise(x / 0.4, c / 0.4));
            }
            // (where it is gone the skin runs below the shingles)
            let gone = bare(x, c);
            let y = 0.012 + y.max(0.0);
            at(*u, if i == 0 || i == last { LOW } else { (y * end) * (1.0 - gone) + (LOW + 0.03) * gone })
        }).collect();
        r.extend(us.iter().rev().step_by(2).filter(|u| **u > 0.0).map(|u| at(*u, LOW)));
        r.push(at(0.0, LOW));
        r
    }).collect();
    shell(k, &rings, true, Mat::Gravel, SNOW);
    for s in [-1.0f32, 1.0] {
        let y = top(e) - 0.17;
        let n = (2.0 * z / 0.9) as i32;
        for i in 0..n {
            let (a, b) = (-z + 2.0 * z * i as f32 / n as f32, -z + 2.0 * z * (i + 1) as f32 / n as f32);
            // more of them in some places
            let much = noise((a + b) * 0.2, 20.0 + s) + 0.35;
            if bare(s * (e - 0.1), (a + b) * 0.5) < 0.3 && much > 0.0 {
                icicles(k, v3(s * (e + 0.02), y, a), v3(s * (e + 0.02), y, b), 0.45 + 0.75 * much.min(1.0), h.seed * 40 + i * 2 + s as i32 + 300);
            }
        }
    }
    if fallen {
        for (i, s) in slid.iter().enumerate() {
            let x = s.0 * (h.a + h.over.0 + 0.35);
            let (a, b) = ((s.1 - s.2).max(-z), (s.1 + s.2).min(z));
            heap(k, &[v3(x, 0.0, a), v3(x + 0.1, 0.0, (a + b) * 0.5), v3(x, 0.0, b)], 0.95, 0.55 + 0.3 * d(60 + i as i32), 0.53, SNOW, h.seed * 5 + i as i32);
        }
    }
}

/// What a plough or a roof left: a ridge along a way on the ground, `w` half as
/// wide, `h` high, rough with clods; its foot lies `deep` below the way.
pub fn heap(k: &mut Kit, path: &[Vec3], w: f32, h: f32, deep: f32, col: [f32; 3], seed: i32) {
    let noise = |x: f32, y: f32| places::noise2(x, y, seed as f32 * 0.61 + 40.0);
    let mut p: Vec<Vec3> = Vec::new();
    for q in path.windows(2) {
        let n = (q[0].distance(q[1]) / 0.4).ceil().max(2.0) as usize;
        p.extend((0..n).map(|i| q[0].lerp(q[1], i as f32 / n as f32)));
    }
    p.push(path[path.len() - 1]);
    let s = sides(&p);
    let m = p.len() - 1;
    // (on a high one the same clods are less of its height)
    let rough = (1.1 / h).min(1.0);
    const N: usize = 14;
    let long = m as f32 * 0.4;
    let rings: Vec<Vec<Vec3>> = (0..=m).map(|i| {
        let run = i as f32 * 0.4;
        // round ends
        let e = ((run.min(long - run) + 0.02) / (1.6 * w)).clamp(0.0, 1.0);
        let e = (e * (2.0 - e)).sqrt().max(0.03);
        let (w, h) = (w * e * (1.0 + 0.22 * noise(run / 1.7, 1.0)), h * e * (0.86 + 0.40 * noise(run / 2.3, 2.0)));
        let mut r: Vec<Vec3> = (0..=N).map(|j| {
            let u = 2.0 * j as f32 / N as f32 - 1.0;
            let y = (1.0 - u * u).powf(0.85) * h * (1.0 + rough * (0.42 * noise(run / 0.85, u * w / 0.7) + 0.26 * noise(run / 0.42, u * w / 0.4 + 9.0)));
            p[i] + s[i] * (u * w) + Vec3::Y * (y - 0.02)
        }).collect();
        r.push(p[i] + s[i] * (w * 1.02) - Vec3::Y * deep);
        r.push(p[i] - s[i] * (w * 1.02) - Vec3::Y * deep);
        r
    }).collect();
    shell(k, &rings, true, Mat::Gravel, col);
    // clods that rolled down
    let was = k.solid;
    k.solid = false;
    k.fine(1, |k| {
        for i in 0..(long * 4.0 * w) as i32 {
            let d = |c: i32| dice(seed * 311 + i, c);
            let j = (d(1) * m as f32) as usize;
            let r = 0.05 + 0.15 * d(2).powi(2);
            let c = p[j] + s[j] * ((d(3) - 0.5).signum() * w * (0.95 + 0.55 * d(4) * d(4))) + Vec3::Y * r * 0.45;
            clod(k, c, r, col, seed * 311 + i);
        }
    });
    k.solid = was;
}

/// A lump of snow.
fn clod(k: &mut Kit, c: Vec3, r: f32, col: [f32; 3], seed: i32) {
    let d = |c: i32| 0.75 + 0.5 * dice(seed, 20 + c);
    let ring = |y: f32, w: f32, n: i32| -> Vec<Vec3> { (0..6).map(|i| { let a = TAU * i as f32 / 6.0; c + v3(a.cos() * w * d(n + i), y, -a.sin() * w * d(n + i)) * r }).collect() };
    shell(k, &[ring(-0.8, 0.5, 0), ring(-0.1, 1.0, 7), ring(0.6, 0.62, 14), ring(0.85, 0.05, 21)], true, Mat::Gravel, col);
}

/// Two wheels went along here: dark wet ruts, and slush they pressed aside.
/// `y`: how high the ruts lie over the ground.
pub fn ruts(k: &mut Kit, path: &[Vec3], y: f32, seed: i32) {
    let noise = |x: f32, y: f32| places::noise2(x, y, seed as f32 * 0.43 + 60.0);
    let mut p: Vec<Vec3> = Vec::new();
    for i in 0..path.len() - 1 {
        // round bends
        let q = |j: i32| path[(i as i32 + j).clamp(0, path.len() as i32 - 1) as usize];
        let n = (q(0).distance(q(1)) / 0.7).ceil().max(2.0) as usize;
        p.extend((0..n).map(|j| {
            let t = j as f32 / n as f32;
            0.5 * (2.0 * q(0) + (q(1) - q(-1)) * t + (2.0 * q(-1) - 5.0 * q(0) + 4.0 * q(1) - q(2)) * t * t + (3.0 * q(0) - q(-1) - 3.0 * q(1) + q(2)) * t * t * t)
        }));
    }
    p.push(path[path.len() - 1]);
    let s = sides(&p);
    let was = k.solid;
    k.solid = false;
    for e in [-1.0f32, 1.0] {
        let at = |i: usize, u: f32| p[i] + s[i] * (e * 1.02 + u + 0.05 * noise(i as f32 / 5.0, e));
        // it breaks off where the ground was dry
        let there = |i: usize| noise(i as f32 / 7.0, e * 3.0 + 7.0) > -0.32;
        for i in 0..p.len() - 1 {
            if !there(i) || !there(i + 1) {
                continue;
            }
            let w = |i: usize, c: f32| 0.17 + 0.07 * noise(i as f32 * 0.9, c);
            let col = tone([0.36, 0.37, 0.39], 0.9 + 0.35 * noise(i as f32 / 3.0, 4.0 + e));
            k.paint(Mat::Gravel, col);
            let q = [at(i, w(i, 1.0)), at(i + 1, w(i + 1, 1.0)), at(i + 1, -w(i + 1, 2.0)), at(i, -w(i, 2.0))].map(|q| q + Vec3::Y * y);
            let up = (q[1] - q[0]).cross(q[3] - q[0]).y > 0.0;
            k.quad(if up { q } else { [q[3], q[2], q[1], q[0]] });
        }
        // slush in crumbs beside them
        k.fine(1, |k| {
            for i in 0..(p.len() as f32 * 1.1) as i32 {
                let d = |c: i32| dice(seed * 1711 + i * 2 + (e > 0.0) as i32, c);
                let j = (d(1) * (p.len() - 1) as f32) as usize;
                if there(j) && noise(j as f32 / 4.0, 11.0 + e) > -0.1 {
                    let r = 0.035 + 0.075 * d(2) * d(2);
                    let o = (d(3) - 0.5).signum() * (0.24 + 0.22 * d(4) * d(4));
                    clod(k, at(j, o) + p[(j + 1).min(p.len() - 1)] * 0.5 * d(5) - p[j] * 0.5 * d(5) + Vec3::Y * r * 0.3, r, tone([0.56, 0.57, 0.59], 0.75 + 0.45 * d(6)), seed * 1711 + i);
                }
            }
        });
    }
    k.solid = was;
}

/// Box with grit for the winter service, its lid under snow; a shovel leans on it.
pub fn grit_box(k: &mut Kit, seed: i32) {
    k.paint(Mat::Plaster, [0.70, 0.52, 0.08]);
    k.block(v3(-0.62, -0.05, -0.40), v3(0.62, 0.62, 0.40), 0.03);
    k.paint(Mat::Rubber, [0.10, 0.10, 0.11]);
    k.block(v3(-0.66, 0.62, -0.44), v3(0.66, 0.70, 0.44), 0.02);
    pillow(k, (-0.62, 0.62), (-0.40, 0.40), 0.70, 0.20, seed);
    k.paint(Mat::Wood, BEAM);
    k.bar(v3(0.80, 0.0, 0.30), v3(0.69, 1.35, 0.12), 0.035, 0.035);
    k.paint(Mat::Metal, STEEL);
    k.bar(v3(0.83, -0.02, 0.35), v3(0.79, 0.34, 0.285), 0.24, 0.02);
}

/// Pole that shows the plough where the yard ends.
pub fn pole(k: &mut Kit) {
    for (a, b, c) in [(-0.4, 0.9, [0.62, 0.20, 0.05]), (0.9, 1.2, [0.10, 0.10, 0.11]), (1.2, 1.9, [0.62, 0.20, 0.05])] {
        k.paint(Mat::Plank, c);
        k.cone(v3(0.0, a, 0.0), v3(0.0, b, 0.0), 0.035, 0.035, 7, b > 1.5);
    }
}

// ---- where people live ----

/// 0 and 1: log houses of two storeys and one, 2: plaster with a gable of
/// boards, 3: an inn.
pub fn chalet(k: &mut Kit, a: f32, b: f32, kind: u8, seed: i32, low: f32) {
    let d = |c: i32| dice(seed * 71, c);
    let dark = [[0.50, 0.36, 0.25], [0.40, 0.30, 0.22], [0.58, 0.44, 0.31], [0.34, 0.27, 0.21]][(d(1) * 3.99) as usize];
    let sh = [[0.20, 0.36, 0.26], [0.50, 0.14, 0.11], [0.22, 0.32, 0.40], [0.42, 0.36, 0.28]][(d(2) * 3.99) as usize];
    let stone = [0.52, 0.53, 0.54];
    let white = [[0.74, 0.73, 0.70], [0.72, 0.68, 0.60], [0.70, 0.71, 0.72]][(d(3) * 2.99) as usize];
    let w = |m: f32, y: f32| gap(m, 1.0, y, 1.2, 0.0);
    let floors = [2, 1, 2, 3][kind as usize % 4];
    let base = [1.1, 0.7, 0.45, 0.6][kind as usize % 4];
    let eaves = base + floors as f32 * 2.62 + 0.25;
    let row = |len: f32, y: f32| -> Vec<Gap> {
        let n = ((len - 1.4) / 2.35).floor().max(1.0) as usize;
        (0..n).map(|i| w(len * (i as f32 + 0.5) / n as f32, y)).collect()
    };
    let mut gaps: [Vec<Gap>; 4] = Default::default();
    for (i, g) in gaps.iter_mut().enumerate() {
        let len = if i % 2 == 0 { 2.0 * a } else { 2.0 * b };
        for f in 0..floors {
            let mut r = row(len, base + 0.85 + 2.62 * f as f32);
            if i == 1 && f == 0 {
                let m = r.len() / 2;
                let x = (r[m].x0 + r[m].x1) * 0.5;
                r[m] = gap(x, 1.1, 0.04, base + 2.1, 0.0);
            }
            g.extend(r);
        }
        // under the ridge
        if i % 2 == 0 && a > 4.2 {
            g.push(gap(a, 1.0, eaves + 0.35, 1.05, 0.0));
        }
    }
    let plaster = kind >= 2;
    let h = House {
        a, b, base, eaves, ridge: eaves + a * (0.42 + 0.10 * d(4)), over: (1.15, 1.45),
        wall: if plaster { (Mat::Plaster, white) } else { (Mat::Plank, dark) }, stone: (Mat::Stone, stone), roof: (Mat::Shingle, [0.27, 0.27, 0.275]), wood: tone(dark, 0.9), shutter: Some(sh), logs: !plaster, open: false,
        gaps: [&gaps[0], &gaps[1], &gaps[2], &gaps[3]], seed,
    };
    house(k, &h, low);
    cap(k, &h, 0.36 + 0.16 * d(5), Some((a * 0.42, -b * 0.35)), true);
    for f in 1..floors {
        let y = base + 2.62 * f as f32 + 0.02;
        balcony(k, 0.4 - a, a - 0.4, y, b, 1.15, tone(dark, 1.1));
        pillow(k, (0.42 - a, a - 0.42), (b + 1.0, b + 1.14), y + 1.05, 0.10, seed + 9 + f as i32);
    }
    let slope = (h.ridge - h.eaves) / a;
    let top = h.ridge + 0.85;
    chimney(k, a * 0.42, -b * 0.35, h.ridge - slope * (a * 0.42 + 0.4) - 0.1, top, (Mat::Stone, stone));
    pillow(k, (a * 0.42 - 0.40, a * 0.42 + 0.40), (-b * 0.35 - 0.48, -b * 0.35 + 0.48), top + 0.27, 0.22, seed + 3);
    // steps to the door, wood under the eaves
    k.paint(Mat::Concrete, CONCRETE);
    let door = gaps[1].iter().find(|g| g.y0 < 0.1).map_or(b, |g| (g.x0 + g.x1) * 0.5);
    k.block(v3(a + 0.02, -0.6, b - door - 0.8), v3(a + 1.0, 0.03, b - door + 0.8), 0.02);
    k.within(by(-a - 0.12, 0.0, 0.0), |k| {
        for i in 0..11 {
            for j in 0..6 {
                let q = seed * 100 + i * 7 + j;
                let r = 0.075 + 0.02 * dice(q, 3);
                let c = v3(-0.55 - 0.04 * dice(q, 4), 0.09 + j as f32 * 0.165, -b + 2.6 + (i as f32 + 0.5 * (j % 2) as f32) * 0.18);
                k.paint(Mat::Plank, [0.62, 0.50, 0.36]);
                k.fine(1, |k| k.cone(c, c + Vec3::X * 0.5, r, r, 7, true));
            }
        }
        pillow(k, (-0.62, 0.0), (-b + 2.5, -b + 4.7), 1.06, 0.16, seed + 5);
    });
}

/// Barn of beams one can fly through along z.
pub fn barn(k: &mut Kit, a: f32, b: f32, high: f32, col: [f32; 3], seed: i32, low: f32) {
    let door = [gap(a, 2.0 * a - 1.5, 0.03, high - 0.5, 0.0)];
    let h = House { a, b, base: 0.4, eaves: high, ridge: high + a * 0.42, over: (0.9, 1.0), wall: (Mat::Wood, col), stone: (Mat::Stone, [0.5, 0.5, 0.5]), roof: (Mat::Shingle, [0.3; 3]), wood: tone(col, 0.85), shutter: None, logs: false, open: true, gaps: [&door, &[], &door, &[]], seed };
    house(k, &h, low);
    cap(k, &h, 0.42, None, true);
}

/// Church with a tower to z, its spire under snow.
pub fn church(k: &mut Kit, low: f32) {
    let white = [0.73, 0.73, 0.71];
    let w = |m: f32| gap(m, 1.0, 2.0, 3.2, 0.5);
    let g = [w(2.6), w(6.0), w(9.4), w(12.8)];
    let h = House { a: 4.6, b: 7.8, base: 0.5, eaves: 6.2, ridge: 11.0, over: (0.5, 0.35), wall: (Mat::Plaster, white), stone: (Mat::Stone, [0.5, 0.51, 0.53]), roof: (Mat::Shingle, [0.30, 0.31, 0.325]), wood: DARK, shutter: None, logs: false, open: false, gaps: [&[], &g, &[], &g], seed: 3 };
    house(k, &h, low);
    cap(k, &h, 0.30, None, false);
    k.within(by(0.0, 0.0, 10.2), |k| {
        k.paint(Mat::Plaster, white);
        let bell = [gap(2.2, 1.7, 14.2, 3.0, 0.8)];
        let door = [gap(2.2, 1.7, 0.05, 3.2, 0.8), gap(2.2, 1.7, 14.2, 3.0, 0.8)];
        walls(k, 2.2, 2.2, 0.5, [&door, &bell, &bell, &bell], 0.0, low, &|_, _| 18.6, Some([0.52, 0.52, 0.51]));
        k.within(by(-2.2, 0.0, 2.2), |k| {
            let g = Gap { y1: door[0].y1 + 0.1, arch: 0.7, ..door[0] };
            window(k, &g, [0.40, 0.26, 0.17], None, true, 9);
        });
        let (e, y0, y1) = (2.6f32, 18.45f32, 32.0f32);
        let ring = |e: f32, y: f32| [v3(-e, y, e), v3(e, y, e), v3(e, y, -e), v3(-e, y, -e)];
        for (r, mat, col, o) in [(1.0f32, Mat::Shingle, [0.30, 0.31, 0.325], 0.0f32), (1.0, Mat::Gravel, SNOW, 0.10)] {
            let (c, q) = (ring(e * r, y0), ring(e * 0.42, y0 + 2.6));
            k.paint(mat, col);
            for i in 0..4 {
                // the wind leaves snow on two of them
                if mat == Mat::Gravel && i > 1 {
                    continue;
                }
                let j = (i + 1) % 4;
                let n = (c[j] - c[i]).cross(q[i] - c[i]).normalize() * o;
                let t = v3(0.0, y1, 0.0);
                k.quad([c[i] + n, c[j] + n, q[j] + n, q[i] + n]);
                k.quad([q[i] + n, q[j] + n, t + (q[j] - t) * 0.02 + n * 0.3, t + (q[i] - t) * 0.02 + n * 0.3]);
            }
        }
        let c = ring(e, y0);
        k.paint(Mat::Wood, DARK);
        k.quad([c[3], c[2], c[1], c[0]]);
        k.paint(Mat::Metal, [0.75, 0.62, 0.25]);
        k.wear = 0.1;
        k.lathe(v3(0.0, y1 - 0.08, 0.0), Vec3::Y, &[(0.03, 0.0), (0.2, 0.17), (0.03, 0.36), (0.025, 1.6), (0.0, 1.62)], 10);
        k.bar(v3(-0.45, y1 + 1.05, 0.0), v3(0.45, y1 + 1.05, 0.0), 0.05, 0.05);
        k.paint(Mat::Plank, DARK);
        k.block(v3(-1.7, 14.0, -1.7), v3(1.7, 14.12, 1.7), 0.0);
        k.bar(v3(-1.7, 16.9, 0.0), v3(1.7, 16.9, 0.0), 0.2, 0.22);
        k.paint(Mat::Metal, [0.46, 0.36, 0.17]);
        k.lathe(v3(0.0, 15.7, 0.0), Vec3::Y, &[(0.60, 0.0), (0.52, 0.1), (0.37, 0.58), (0.30, 0.95), (0.06, 1.12)], 16);
    });
}

// ---- the dam ----

/// Radius of the middle of its crest, and how high that is over the lake.
pub const RADIUS: f32 = 66.0;
pub const CREST: f32 = 10.2;
/// From where to where it stands, seen from its centre; from north to east.
pub const ENDS: (f32, f32) = (-0.62, 0.86);
/// The arcade in its face: from where to where, its floor and ceiling.
pub const ARCADE: (f32, f32, f32, f32) = (-0.36, 0.34, -9.6, -4.9);
/// The openings the lake runs over: their middles, how wide, sill and lintel.
pub const SPILL: ([f32; 3], f32, f32, f32) = ([-0.17, 0.0, 0.17], 8.2, 3.2, 8.9);

/// Radius of the face to the valley.
pub fn face(y: f32) -> f32 {
    RADIUS - 2.4 - (CREST - y).max(0.0) * 0.155
}

pub fn arc(r: f32, a: f32, y: f32) -> Vec3 {
    let (s, c) = a.sin_cos();
    v3(r * s, y, -r * c)
}

/// Piece of a ring wall: angles, heights, inner and outer radius at both.
fn sector(k: &mut Kit, (a0, a1): (f32, f32), (y0, y1): (f32, f32), low: (f32, f32), high: (f32, f32)) {
    let n = ((a1 - a0) / 0.045).ceil().max(1.0) as usize;
    let rows = ((y1 - y0) / 6.0).ceil().max(1.0) as usize;
    let at = |i: usize| a0 + (a1 - a0) * i as f32 / n as f32;
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    for i in 0..n {
        let (a, b) = (at(i), at(i + 1));
        let (na, nb) = (arc(1.0, a, 0.0), arc(1.0, b, 0.0));
        for j in 0..rows {
            let (t, u) = (j as f32 / rows as f32, (j + 1) as f32 / rows as f32);
            let (y, z) = (mix(y0, y1, t), mix(y0, y1, u));
            let (o0, o1, i0, i1) = (mix(low.1, high.1, t), mix(low.1, high.1, u), mix(low.0, high.0, t), mix(low.0, high.0, u));
            // (seen from outside north lies behind: from b to a)
            k.sheet([arc(o0, b, y), arc(o0, a, y), arc(o1, a, z), arc(o1, b, z)], [nb, na, na, nb]);
            k.sheet([arc(i0, a, y), arc(i0, b, y), arc(i1, b, z), arc(i1, a, z)], [-na, -nb, -nb, -na]);
        }
        k.quad([arc(high.0, a, y1), arc(high.0, b, y1), arc(high.1, b, y1), arc(high.1, a, y1)]);
        k.quad([arc(low.0, b, y0), arc(low.0, a, y0), arc(low.1, a, y0), arc(low.1, b, y0)]);
    }
    let q = |a: f32| [arc(low.0, a, y0), arc(low.1, a, y0), arc(high.1, a, y1), arc(high.0, a, y1)];
    let (p, q) = (q(a0), q(a1));
    k.quad([p[3], p[2], p[1], p[0]]);
    k.quad(q);
}

/// The arched dam around the origin, its crest to the north; `low`: how deep
/// it goes. Water would stand outside at 0.
pub fn dam(k: &mut Kit, low: f32) {
    let r1 = RADIUS + 2.4;
    let (e0, e1) = ENDS;
    let (g0, g1, gy0, gy1) = ARCADE;
    let (mids, wide, sy0, sy1) = SPILL;
    let from = k.v.len();
    let grey = |t: f32| tone(CONCRETE, t);
    k.paint(Mat::Concrete, grey(1.0));
    sector(k, (e0, e1), (low, gy0), (face(low), r1), (face(gy0), r1));
    // the storey of the arcade: whole beside it, a wall to the lake, piers
    for (a, b) in [(e0, g0), (g1, e1)] {
        sector(k, (a, b), (gy0, gy1), (face(gy0), r1), (face(gy1), r1));
    }
    sector(k, (g0, g1), (gy0, gy1), (r1 - 2.0, r1), (r1 - 2.0, r1));
    let n = 5;
    for i in 1..n {
        let a = g0 + (g1 - g0) * i as f32 / n as f32;
        let w = 0.55 / RADIUS;
        sector(k, (a - w, a + w), (gy0, gy1), (face(gy0), face(gy0) + 1.5), (face(gy1), face(gy1) + 1.5));
    }
    sector(k, (e0, e1), (gy1, sy0), (face(gy1), r1), (face(sy0), r1));
    // between the openings
    let half = wide * 0.5 / RADIUS;
    let mut a = e0;
    for m in mids {
        sector(k, (a, m - half), (sy0, sy1), (face(sy0), r1), (face(sy1), r1));
        a = m + half;
    }
    sector(k, (a, e1), (sy0, sy1), (face(sy0), r1), (face(sy1), r1));
    sector(k, (e0, e1), (sy1, CREST), (RADIUS - 3.0, RADIUS + 3.0), (RADIUS - 3.0, RADIUS + 3.0));
    k.weather(from, Mat::Concrete, low, CREST);
    // seams of the blocks it was poured in, and of its layers
    k.solid = false;
    k.fine(0, |k| {
        k.paint(Mat::Concrete, grey(0.62));
        // (the wall is made of flat pieces, see `sector`)
        let m = ((e1 - e0) / 0.045).ceil();
        let flat = |a: f32| { let h = (e1 - e0) / m; (h * 0.5).cos() / (((a - e0) / h).fract() * h - h * 0.5).cos() };
        let mut a = e0 + 0.02;
        while a < e1 {
            for (y0, y1) in [(-46.0, gy0 - 0.1), (gy1 + 0.1, sy0 - 0.1)] {
                if y0 < -20.0 || mids.iter().all(|m| (a - m).abs() > half + 0.01) || y1 < sy0 {
                    let w = 0.03 / RADIUS;
                    let f = |a: f32, y: f32| arc((face(y) - 0.014) * flat(a), a, y);
                    k.quad([f(a - w, y0), f(a + w, y0), f(a + w, y1), f(a - w, y1)]);
                }
            }
            a += 0.155;
        }
        for j in 0..12 {
            let y = -44.0 + j as f32 * 3.1;
            if y > gy0 - 0.3 {
                break;
            }
            let m = m as i32;
            for i in 0..m {
                let (a, b) = (e0 + (e1 - e0) * i as f32 / m as f32, e0 + (e1 - e0) * (i + 1) as f32 / m as f32);
                let f = |a: f32, y: f32| arc(face(y) - 0.011, a, y);
                k.quad([f(a, y - 0.02), f(b, y - 0.02), f(b, y + 0.02), f(a, y + 0.02)]);
            }
        }
    });
    k.solid = true;
    // parapets, their snow and that of the road
    k.paint(Mat::Concrete, grey(1.06));
    for r in [RADIUS - 2.95, RADIUS + 2.6] {
        sector(k, (e0 + 0.002, e1 - 0.002), (CREST - 0.05, CREST + 1.0), (r, r + 0.35), (r, r + 0.35));
    }
    let line = |r: f32, y: f32| -> Vec<Vec3> { (0..=40).map(|i| arc(r, e0 + 0.004 + (e1 - e0 - 0.008) * i as f32 / 40.0, y)).collect() };
    for r in [RADIUS - 2.775, RADIUS + 2.775] {
        lay(k, &line(r, CREST + 1.0), (-0.19, 0.19), &|_| 0.0, 0.17, 61 + r as i32);
    }
    lay(k, &line(RADIUS, CREST), (-2.55, 2.55), &|u| -0.02 * u.abs(), 0.16, 60);
    // rails in the arcade, lamps on the crest
    for i in 0..n {
        let w = 0.62 / RADIUS;
        let (a, b) = (g0 + (g1 - g0) * i as f32 / n as f32 + if i > 0 { w } else { 0.002 }, g0 + (g1 - g0) * (i + 1) as f32 / n as f32 - if i + 1 < n { w } else { 0.002 });
        k.rail(&[arc(face(gy0) + 0.3, a, gy0), arc(face(gy0) + 0.3, b, gy0)]);
        icicles(k, arc(face(gy1) + 0.05, a, gy1), arc(face(gy1) + 0.05, b, gy1), 0.9, 700 + i as i32);
    }
    for i in 0..6 {
        let a = e0 + 0.10 + 0.215 * i as f32;
        k.within(turned(arc(RADIUS + 2.775, a, CREST + 0.98), -a), |k| lamp(k, 4.6));
    }
    // what ran over froze to the wall
    for (i, m) in mids.into_iter().enumerate() {
        fall(k, m, half, i as i32);
    }
}

/// Lamp that hangs over a road towards z.
pub fn lamp(k: &mut Kit, h: f32) {
    k.paint(Mat::Metal, [0.25, 0.28, 0.29]);
    k.wear = 0.2;
    k.cone(v3(0.0, -0.05, 0.0), v3(0.0, h, 0.0), 0.07, 0.045, 8, true);
    k.bar(v3(0.0, h - 0.06, 0.0), v3(0.0, h + 0.06, 1.3), 0.05, 0.06);
    k.block(v3(-0.12, h, 0.9), v3(0.12, h + 0.09, 1.55), 0.02);
    k.paint(Mat::Glass, [0.9, 0.9, 0.9]);
    k.quad([v3(-0.09, h - 0.004, 0.95), v3(0.09, h - 0.004, 0.95), v3(0.09, h - 0.004, 1.5), v3(-0.09, h - 0.004, 1.5)]);
    k.fine(1, |k| pillow(k, (-0.12, 0.12), (0.9, 1.55), h + 0.09, 0.09, 4));
}

/// Water that froze below an opening: columns grown together, fringed below.
fn fall(k: &mut Kit, m: f32, half: f32, seed: i32) {
    let (.., sill, _) = SPILL;
    let end = ARCADE.3 + 0.9;
    let n = 15;
    let rows = 12;
    k.solid = false;
    let bump = |i: usize, j: usize| dice(seed * 997 + i as i32 * 31 + j as i32, 5);
    let deep = |i: usize| end + (sill - end) * 0.42 * dice(seed * 77 + i as i32, 2);
    let p = |i: usize, j: usize| {
        let t = j as f32 / rows as f32;
        let u = i as f32 / n as f32 * 2.0 - 1.0;
        let y = sill + 0.10 - t * (sill + 0.1 - deep(i));
        // each column stands out in its middle
        let thick = (0.10 + 0.34 * (i as f32 * 2.4).sin().abs() + 0.18 * bump(i, j)) * (1.0 - u.powi(6)) * (0.35 + 0.65 * (t * 5.0).min(1.0)) * (1.0 - t).powf(0.35);
        arc(face(y) - 0.02 - thick, m + u * half * 0.97, y)
    };
    for i in 0..n {
        for j in 0..rows {
            let q = [p(i, j + 1), p(i + 1, j + 1), p(i + 1, j), p(i, j)];
            let nr = |i: usize, j: usize| {
                let (a, b) = (p((i + 1).min(n), j) - p(i.saturating_sub(1), j), p(i, j.saturating_sub(1)) - p(i, (j + 1).min(rows)));
                a.cross(b).normalize_or_zero()
            };
            let c = if (i * 7 + j) % 3 == 0 { SNOW } else { tone(ICE, 0.92 + 0.2 * bump(i, j + 40)) };
            k.paint(Mat::Gravel, c);
            k.sheet(q, [nr(i, j + 1), nr(i + 1, j + 1), nr(i + 1, j), nr(i, j)]);
        }
        icicles(k, p(i, rows - 1), p(i + 1, rows - 1), 1.1, seed * 50 + i as i32);
    }
    k.solid = true;
    // a tongue of ice in the opening
    let a = |t: f32| m + (t * 2.0 - 1.0) * half * 0.97;
    let line: Vec<Vec3> = (0..=8).map(|i| arc(RADIUS - 1.0, a(i as f32 / 8.0), sill)).collect();
    lay(k, &line, (-1.35, 3.3), &|_| 0.0, 0.30, seed + 90);
}

/// Tower in the lake where water is let in, a foot bridge to the crest.
pub fn intake(k: &mut Kit) {
    k.paint(Mat::Concrete, CONCRETE);
    let from = k.v.len();
    k.lathe(v3(0.0, -1.6, 0.0), Vec3::Y, &[(3.0, 0.0), (3.0, 13.4), (3.3, 13.7), (3.3, 14.2), (0.0, 14.2)], 24);
    k.weather(from, Mat::Concrete, 0.0, 12.0);
    k.lathe(v3(0.0, 12.59, 0.0), Vec3::Y, &[(2.5, 0.0), (2.5, 3.0), (0.0, 3.0)], 16);
    k.fine(1, |k| {
        k.paint(Mat::Glass, [0.5, 0.5, 0.2]);
        for i in 0..6 {
            let a = i as f32 * TAU / 6.0 + 0.5;
            k.within(Affine3A::from_rotation_y(a), |k| k.block(v3(-0.55, 13.4, 2.40), v3(0.55, 14.6, 2.52), 0.0));
        }
    });
    k.paint(Mat::Shingle, [0.30, 0.31, 0.32]);
    k.lathe(v3(0.0, 15.5, 0.0), Vec3::Y, &[(0.0, 0.0), (3.1, 0.0), (3.1, 0.12), (0.0, 2.3)], 16);
    k.paint(Mat::Gravel, SNOW);
    k.lathe(v3(0.0, 15.6, 0.0), Vec3::Y, &[(3.06, 0.0), (3.14, 0.16), (2.9, 0.42), (1.2, 1.75), (0.35, 2.44), (0.0, 2.52)], 16);
    icicles(k, v3(-2.9, 15.5, 1.0), v3(-1.0, 15.5, 2.9), 0.7, 31);
    icicles(k, v3(1.0, 15.5, 2.9), v3(2.9, 15.5, 1.0), 0.7, 32);
}

// ---- roads and ways ----

/// Roof over a road below a slope: a wall to the left of the way, columns to
/// the right. The way is that of its floor.
pub fn gallery(k: &mut Kit, path: &[Vec3], seed: i32) {
    let from = k.v.len();
    let c = tone(CONCRETE, 1.02);
    sweep(k, path, &[(-4.6, -1.6), (-3.9, -1.6), (-3.9, 5.35), (-4.6, 5.35)], Mat::Concrete, c);
    // (its roof reaches out a little)
    let mut long = path.to_vec();
    let m = path.len() - 1;
    long[0] += (path[0] - path[1]).normalize() * 0.4;
    long[m] += (path[m] - path[m - 1]).normalize() * 0.4;
    sweep(k, &long, &[(-5.2, 5.33), (4.7, 4.93), (4.7, 5.55), (4.45, 5.55), (4.45, 5.95), (4.2, 5.95), (4.2, 5.6), (-5.2, 6.1)], Mat::Concrete, tone(c, 1.05));
    // kerb and beam under the columns
    sweep(k, path, &[(3.45, -1.4), (4.35, -1.4), (4.35, 0.75), (3.45, 0.75)], Mat::Concrete, tone(c, 0.96));
    k.weather(from, Mat::Concrete, path[0].y, path[0].y + 6.0);
    let s = sides(path);
    for (i, (p, s)) in path.iter().zip(&s).enumerate() {
        let yaw = (-s.z).atan2(s.x);
        k.within(turned(*p, yaw), |k| {
            k.paint(Mat::Concrete, tone(c, 0.93 + 0.1 * dice(seed + i as i32, 1)));
            // it leans out below
            k.slab(&[(3.55, 0.74), (4.25, 0.74), (4.25, 5.05), (3.55, 5.05)], -0.32, 0.32);
            if i > 0 && i + 1 < path.len() {
                k.slab(&[(-3.92, 4.4), (-3.0, 5.3), (-3.92, 5.3)], -0.2, 0.2);
            }
            k.fine(1, |k| {
                if i % 2 == 0 {
                    k.paint(Mat::Metal, [0.3, 0.31, 0.32]);
                    k.block(v3(-1.0, 5.02, -0.14), v3(-0.4, 5.12, 0.14), 0.0);
                    k.paint(Mat::Glass, [0.9, 0.9, 0.9]);
                    k.quad([v3(-0.95, 5.015, -0.1), v3(-0.45, 5.015, -0.1), v3(-0.45, 5.015, 0.1), v3(-0.95, 5.015, 0.1)]);
                }
            });
        });
    }
    lay(k, path, (-5.1, 4.15), &|u| 5.6 + (4.2 - u) * 0.0532, 0.85, seed + 11);
    for w in path.windows(2).zip(s.windows(2)) {
        let q = |i: usize| w.0[i] + w.1[i] * 4.66 + Vec3::Y * 4.94;
        icicles(k, q(0), q(1), 1.5, seed + (w.0[0].x * 3.0) as i32);
    }
}

/// Hanging bridge for people on foot, from a to b, 1.9 m wide.
pub fn hanging(k: &mut Kit, a: Vec3, b: Vec3, low: [f32; 2]) {
    let l = (b - a).with_y(0.0).length();
    let yaw = (-(b.z - a.z)).atan2(b.x - a.x);
    let rise = b.y - a.y;
    let sag = l * 0.028;
    let deck = |x: f32| { let t = x / l; rise * t - 4.0 * sag * t * (1.0 - t) };
    let tall = l * 0.075 + 2.4;
    let rope = |x: f32| { let t = x / l; rise * t + tall - (tall - 1.55 + sag) * 4.0 * t * (1.0 - t) };
    k.within(turned(a, yaw), |k| {
        // gates of concrete on both banks
        for (x, y, low) in [(0.0f32, 0.0f32, low[0] - a.y), (l, rise, low[1] - a.y)] {
            let from = k.v.len();
            k.paint(Mat::Concrete, tone(CONCRETE, 1.02));
            k.block(v3(x - 1.6, low.min(y - 1.0), -2.4), v3(x + 1.6, y - 0.02, 2.4), 0.05);
            for s in [-1.0f32, 1.0] {
                k.block(v3(x - 0.42, y - 0.05, (s * 1.3).min(s * 2.0)), v3(x + 0.42, y + tall + 0.25, (s * 1.3).max(s * 2.0)), 0.04);
            }
            k.block(v3(x - 0.4, y + tall - 1.1, -1.32), v3(x + 0.4, y + tall - 0.35, 1.32), 0.03);
            k.weather(from, Mat::Concrete, a.y + y - 1.0, a.y + y + tall);
            pillow(k, (x - 0.4, x + 0.4), (-1.28, 1.28), y + tall - 0.35, 0.28, 21);
            for s in [-1.0f32, 1.0] {
                pillow(k, (x - 0.42, x + 0.42), (s * 1.65 - 0.35, s * 1.65 + 0.35), y + tall + 0.25, 0.25, 22 + s as i32);
            }
        }
        k.paint(Mat::Metal, [0.33, 0.35, 0.36]);
        k.wear = 0.25;
        let n = (l / 3.0).round() as usize;
        let x = |i: usize| l * i as f32 / n as f32;
        for s in [-1.0f32, 1.0] {
            let z = s * 1.12;
            for i in 0..n {
                k.cone(v3(x(i), rope(x(i)), s * 1.65 + (z - s * 1.65) * (4.0 * x(i) / l * (1.0 - x(i) / l)).min(1.0)), v3(x(i + 1), rope(x(i + 1)), s * 1.65 + (z - s * 1.65) * (4.0 * x(i + 1) / l * (1.0 - x(i + 1) / l)).min(1.0)), 0.045, 0.045, 6, false);
                k.girder(v3(x(i), deck(x(i)) - 0.14, s * 0.95), v3(x(i + 1), deck(x(i + 1)) - 0.14, s * 0.95), 0.12, 0.18);
                k.fine(1, |k| for y in [0.12, 0.45, 0.8, 1.1] {
                    k.cone(v3(x(i), deck(x(i)) + y, z * 0.97), v3(x(i + 1), deck(x(i + 1)) + y, z * 0.97), 0.014, 0.014, 4, false);
                });
            }
            for i in 1..n {
                let t = 4.0 * x(i) / l * (1.0 - x(i) / l);
                k.cone(v3(x(i), deck(x(i)) - 0.2, z), v3(x(i), rope(x(i)), s * 1.65 + (z - s * 1.65) * t.min(1.0)), 0.018, 0.018, 5, false);
            }
            // back to the rock
            for (x0, y, e) in [(0.0f32, 0.0f32, -1.0f32), (l, rise, 1.0)] {
                k.cone(v3(x0, y + tall, s * 1.65), v3(x0 + e * 1.5, y - 0.1, s * 1.9), 0.045, 0.045, 6, false);
            }
        }
        for i in 1..n {
            k.bar(v3(x(i), deck(x(i)) - 0.24, -1.2), v3(x(i), deck(x(i)) - 0.24, 1.2), 0.09, 0.12);
        }
        let line: Vec<Vec3> = (0..=n).map(|i| v3(x(i), deck(x(i)), 0.0)).collect();
        sweep(k, &line, &[(-1.0, -0.05), (1.0, -0.05), (1.0, 0.0), (-1.0, 0.0)], Mat::Plank, [0.44, 0.36, 0.28]);
        lay(k, &line, (-0.92, 0.92), &|_| 0.0, 0.09, 33);
    });
}

// ---- ski jump ----

/// In-run along x: how high it is over the edge where one takes off.
pub fn inrun(x: f32) -> f32 {
    const P: [(f32, f32); 8] = [(0.0, 0.0), (6.5, 1.15), (12.0, 2.9), (18.0, 5.9), (24.0, 9.7), (30.0, 13.9), (78.0, 47.6), (90.0, 47.6)];
    let i = (1..P.len() - 1).find(|i| x < P[*i].0).unwrap_or(P.len() - 1);
    let (a, b) = (P[i - 1], P[i]);
    a.1 + (b.1 - a.1) * ((x - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
}

/// The jump, its edge 3 m over the ground at the origin; one starts at x = 84
/// and flies towards -x. `g`: height of the ground there.
pub fn jump(k: &mut Kit, g: &dyn Fn(f32, f32) -> f32) {
    let xs = [0.0, 6.5, 12.0, 18.0, 24.0, 30.0, 36.0, 42.0, 48.0, 54.0, 60.0, 66.0, 72.0, 78.0, 79.98];
    let up = |x: f32| 3.0 + inrun(x);
    let line: Vec<Vec3> = xs.iter().map(|x| v3(*x, up(*x), 0.0)).collect();
    let red = [0.55, 0.13, 0.10];
    // the table: concrete with a front of boards
    k.paint(Mat::Concrete, CONCRETE);
    let from = k.v.len();
    k.slab(&[(0.0, -1.5), (13.0, -1.5), (13.0, up(12.0) - 0.62), (6.5, up(6.5) - 0.42), (0.0, up(0.0) - 0.42)], -2.4, 2.4);
    k.weather(from, Mat::Concrete, 0.0, 6.0);
    sweep(k, &line, &[(-2.45, -0.40), (2.45, -0.40), (2.45, 0.0), (-2.45, 0.0)], Mat::Plank, tone(BEAM, 0.9));
    for s in [-1.0f32, 1.0] {
        let (a, b) = ((s * 2.45).min(s * 2.62), (s * 2.45).max(s * 2.62));
        sweep(k, &line, &[(a, -0.44), (b, -0.44), (b, 0.85), (a, 0.85)], Mat::Wood, tone(BEAM, 1.05));
        let m = s * 2.535;
        lay(k, &line.iter().map(|p| *p + Vec3::Z * m).collect::<Vec<_>>(), (-0.10, 0.10), &|_| 0.85, 0.10, 40 + s as i32);
    }
    // (the snow is cut into two tracks)
    lay(k, &line, (-2.4, 2.4), &|_| 0.0, 0.16, 44);
    k.solid = false;
    for z in [-0.26f32, 0.26] {
        let l: Vec<Vec3> = line.iter().map(|p| *p + v3(0.0, 0.235, z)).collect();
        sweep(k, &l, &[(-0.07, -0.03), (0.07, -0.03), (0.07, 0.0), (-0.07, 0.0)], Mat::Gravel, tone(ICE, 0.78));
    }
    k.solid = true;
    // beams below and frames on the slope
    k.paint(Mat::Metal, red);
    k.wear = 0.22;
    for s in [-1.0f32, 1.0] {
        for w in line[3..].windows(2) {
            k.girder(w[0] + v3(0.0, -0.72, s * 1.9), w[1] + v3(0.0, -0.72, s * 1.9), 0.26, 0.62);
        }
    }
    for (i, x) in [18.0f32, 30.0, 42.0, 54.0, 66.0, 78.0].into_iter().enumerate() {
        let top = up(x) - 0.95;
        let foot = |s: f32| { let z = s * (1.9 + (top - g(x, 0.0)).max(0.0) * 0.10); v3(x, g(x, z), z) };
        let (p, q) = (foot(-1.0), foot(1.0));
        for (f, s) in [(p, -1.0f32), (q, 1.0)] {
            k.paint(Mat::Concrete, CONCRETE);
            k.block(f + v3(-0.8, -1.2, -0.8), f + v3(0.8, 0.35, 0.8), 0.04);
            k.paint(Mat::Metal, red);
            k.girder(f + Vec3::Y * 0.3, v3(x, top, s * 1.9), 0.34, 0.34);
        }
        k.girder(v3(x, top + 0.1, -2.5), v3(x, top + 0.1, 2.5), 0.22, 0.30);
        // (crossed where one does not fly through)
        let h = top - p.y.max(q.y);
        if h > 6.0 && i != 3 {
            let at = |s: f32, t: f32| (if s < 0.0 { p } else { q }).lerp(v3(x, top, s * 1.9), t);
            let m = (h / 6.0).round().max(1.0);
            for j in 0..m as i32 {
                let (a, b) = ((j as f32 + 0.06) / m, (j as f32 + 0.94) / m);
                k.fine(0, |k| {
                    k.bar(at(-1.0, a), at(1.0, b), 0.08, 0.08);
                    k.bar(at(1.0, a) + Vec3::X * 0.1, at(-1.0, b) + Vec3::X * 0.1, 0.08, 0.08);
                });
            }
        }
    }
    // the house one starts from, on a trunk of concrete with a stair in it
    let t = up(84.0);
    let gy = g(88.0, 0.0);
    let from = k.v.len();
    k.paint(Mat::Concrete, tone(CONCRETE, 1.04));
    k.block(v3(85.6, gy - 2.0, -2.1), v3(90.4, t - 0.3, 2.1), 0.06);
    k.weather(from, Mat::Concrete, gy, t);
    k.block(v3(80.0, t - 0.32, -4.6), v3(94.0, t, 4.6), 0.04);
    k.paint(Mat::Metal, [0.30, 0.33, 0.35]);
    for z in [-4.45f32, 4.45] {
        for x in [84.3f32, 89.0, 93.8] {
            k.block(v3(x - 0.11, t - 0.02, z - 0.11), v3(x + 0.11, t + 3.5, z + 0.11), 0.0);
        }
    }
    k.paint(Mat::Glass, [0.5, 0.5, 0.2]);
    k.quad([v3(84.42, t, 4.42), v3(93.7, t, 4.42), v3(93.7, t + 3.4, 4.42), v3(84.42, t + 3.4, 4.42)]);
    k.quad([v3(93.7, t, -4.42), v3(84.42, t, -4.42), v3(84.42, t + 3.4, -4.42), v3(93.7, t + 3.4, -4.42)]);
    k.quad([v3(93.72, t, 4.34), v3(93.72, t, -4.34), v3(93.72, t + 3.4, -4.34), v3(93.72, t + 3.4, 4.34)]);
    k.paint(Mat::Wood, BEAM);
    k.block(v3(84.2, t - 0.01, -4.38), v3(84.42, t + 3.4, -1.6), 0.0);
    k.block(v3(84.2, t - 0.01, 1.6), v3(84.42, t + 3.4, 4.38), 0.0);
    k.paint(Mat::Concrete, tone(CONCRETE, 0.9));
    k.block(v3(83.0, t + 3.38, -5.4), v3(95.0, t + 3.72, 5.4), 0.05);
    pillow(k, (83.1, 94.9), (-5.3, 5.3), t + 3.72, 0.55, 71);
    icicles(k, v3(83.02, t + 3.4, -5.3), v3(83.02, t + 3.4, 5.3), 1.0, 72);
    k.rail(&[v3(80.1, t, 2.7), v3(80.1, t, 4.5), v3(84.1, t, 4.5)]);
    k.rail(&[v3(80.1, t, -2.7), v3(80.1, t, -4.5), v3(84.1, t, -4.5)]);
}

/// Tower of the judges: rooms behind glass, one above the other, facing z.
pub fn judges(k: &mut Kit, low: f32) {
    k.paint(Mat::Concrete, CONCRETE);
    k.block(v3(-3.2, low, -2.4), v3(3.2, 1.2, 2.4), 0.05);
    for i in 0..5 {
        let y = 1.2 + 2.75 * i as f32;
        let z = 2.4 - 0.75 * (4 - i) as f32 * 0.2;
        k.paint(Mat::Wood, tone(BEAM, 0.86 + 0.04 * i as f32));
        k.block(v3(-3.1, y, -2.3), v3(3.1, y + 0.95, z), 0.02);
        k.block(v3(-3.1, y + 2.35, -2.3), v3(3.1, y + 2.752, z), 0.02);
        k.block(v3(-3.1, y + 0.94, -2.3), v3(3.1, y + 2.36, -0.4), 0.0);
        for x in [-3.0f32, -1.05, 1.05, 3.0] {
            k.block(v3(x - 0.08, y + 0.94, z - 0.2), v3(x + 0.08, y + 2.36, z - 0.03), 0.0);
        }
        k.paint(Mat::Glass, [0.5, 0.5, if i % 2 == 0 { 0.9 } else { 0.2 }]);
        for x in [-3.0f32, -1.05, 1.05] {
            let e = if x == -1.05 { 2.1 } else { 1.95 };
            k.quad([v3(x + 0.08, y + 0.95, z - 0.12), v3(x + e - 0.08, y + 0.95, z - 0.12), v3(x + e - 0.08, y + 2.35, z - 0.12), v3(x + 0.08, y + 2.35, z - 0.12)]);
        }
        for s in [-1.0f32, 1.0] {
            let q = [v3(s * 3.02, y + 0.95, z - 0.2), v3(s * 3.02, y + 0.95, -0.4), v3(s * 3.02, y + 2.35, -0.4), v3(s * 3.02, y + 2.35, z - 0.2)];
            k.quad(if s > 0.0 { q } else { [q[1], q[0], q[3], q[2]] });
        }
    }
    let t = 1.2 + 2.75 * 5.0;
    k.paint(Mat::Concrete, tone(CONCRETE, 0.9));
    k.block(v3(-3.7, t, -2.8), v3(3.7, t + 0.22, 3.2), 0.03);
    pillow(k, (-3.6, 3.6), (-2.7, 3.1), t + 0.22, 0.45, 77);
    icicles(k, v3(-3.6, t, 3.2), v3(3.6, t, 3.2), 0.7, 78);
}

// ---- cable car ----

/// Height of a rope between a and b at the share `t` of its way.
pub fn sagging(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    let l = a.distance(b);
    a.lerp(b, t) - Vec3::Y * (l * 0.022 * 4.0 * t * (1.0 - t))
}

/// Half the distance between the ropes up and down.
pub const LANE: f32 = 2.3;

pub fn ropes(k: &mut Kit, a: Vec3, b: Vec3) {
    let side = (b - a).cross(Vec3::Y).normalize() * LANE;
    k.paint(Mat::Metal, [0.13, 0.14, 0.15]);
    k.wear = 0.1;
    let n = (a.distance(b) / 9.0).ceil() as usize;
    for s in [side, -side] {
        for i in 0..n {
            k.cone(sagging(a, b, i as f32 / n as f32) + s, sagging(a, b, (i + 1) as f32 / n as f32) + s, 0.032, 0.032, 6, false);
        }
    }
}

/// Cabin for eight, its rope passes the origin along x.
pub fn cabin(k: &mut Kit, col: [f32; 3], seed: i32) {
    k.paint(Mat::Metal, [0.30, 0.32, 0.33]);
    k.wear = 0.12;
    k.block(v3(-0.42, -0.14, -0.10), v3(0.42, 0.10, 0.10), 0.03);
    k.pipe(&[v3(0.0, -0.05, 0.0), v3(0.0, -0.3, 0.34), v3(0.0, -1.5, 0.34), v3(0.0, -1.95, 0.0)], 0.045, 8);
    // a rounded box in slices, panes in the upper half
    let ring = |y: f32, a: f32, b: f32| -> Vec<Vec3> {
        let c = 0.34f32;
        let mut p = Vec::new();
        for (sx, sz, a0) in [(1.0f32, -1.0f32, 0.0f32), (-1.0, -1.0, FRAC_PI_2), (-1.0, 1.0, PI), (1.0, 1.0, 1.5 * PI)] {
            for i in 0..4 {
                let (s, q) = (a0 + FRAC_PI_2 * i as f32 / 3.0).sin_cos();
                p.push(v3(sx * (a - c) + c * q, y, sz * (b - c) - c * s));
            }
        }
        p
    };
    let rows = [(-4.10f32, 0.70f32, 0.62f32), (-4.02, 0.98, 0.86), (-3.75, 1.06, 0.94), (-3.28, 1.09, 0.97), (-3.22, 1.075, 0.955), (-2.28, 1.0, 0.88), (-2.22, 1.02, 0.90), (-2.02, 0.94, 0.82), (-1.94, 0.60, 0.50)];
    let rings: Vec<Vec<Vec3>> = rows.iter().map(|r| ring(r.0, r.1, r.2)).collect();
    hull(k, &rings, true, |i, j| Some(if i == 4 && j % 4 == 3 { (Mat::Glass, [0.5, 0.5, 0.2]) } else if i == 4 { (Mat::Metal, [0.12, 0.13, 0.14]) } else if i < 2 { (Mat::Metal, [0.22, 0.23, 0.24]) } else { (Mat::Metal, col) }));
    k.paint(Mat::Metal, col);
    for (r, n) in [(&rings[0], -Vec3::Y), (&rings[8], Vec3::Y)] {
        let i: Vec<u32> = r.iter().map(|p| k.vert(*p, n)).collect();
        for j in 1..i.len() - 1 {
            let t = [i[0], i[j], i[j + 1]];
            let p = [r[0], r[j], r[j + 1]];
            k.tri(if (p[1] - p[0]).cross(p[2] - p[0]).dot(n) > 0.0 { t } else { [t[0], t[2], t[1]] });
        }
    }
    k.fine(1, |k| {
        // racks for skis, the gap of the doors
        k.paint(Mat::Metal, [0.35, 0.37, 0.38]);
        for s in [-1.0f32, 1.0] {
            k.block(v3(s * 0.5 - 0.3, -3.55, 0.98), v3(s * 0.5 + 0.3, -3.35, 1.10), 0.02);
        }
        k.paint(Mat::Metal, [0.08; 3]);
        k.block(v3(-0.012, -3.7, 0.93), v3(0.012, -2.2, 0.985), 0.0);
        pillow(k, (-0.62, 0.62), (-0.5, 0.5), -1.98, 0.16, seed);
    });
}

/// Pylon whose ropes pass at height `h` along x.
pub fn pylon(k: &mut Kit, h: f32) {
    k.paint(Mat::Concrete, CONCRETE);
    k.block(v3(-1.7, -2.2, -1.7), v3(1.7, 0.45, 1.7), 0.05);
    k.paint(Mat::Metal, [0.46, 0.49, 0.50]);
    k.wear = 0.24;
    let r = 0.34 + h * 0.011;
    k.cone(v3(0.0, 0.4, 0.0), v3(0.0, h + 0.7, 0.0), r, 0.30, 16, true);
    k.fine(0, |k| for i in 1..(h / 7.0) as i32 {
        let y = i as f32 * 7.0;
        let q = r + (0.30 - r) * y / h + 0.03;
        k.cone(v3(0.0, y - 0.07, 0.0), v3(0.0, y + 0.07, 0.0), q + 0.05, q + 0.05, 16, true);
    });
    for s in [-1.0f32, 1.0] {
        k.bar(v3(0.0, h + 0.35, 0.0), v3(0.0, h - 0.30, s * (LANE + 0.25)), 0.32, 0.38);
        // a row of wheels the rope runs over
        let z = s * LANE;
        k.block(v3(-1.7, h - 0.36, z - 0.05 + s * 0.17), v3(1.7, h - 0.22, z + 0.05 + s * 0.17), 0.01);
        for i in 0..6 {
            let x = -1.5 + 0.6 * i as f32;
            k.paint(Mat::Rubber, [0.10, 0.10, 0.11]);
            k.cone(v3(x, h - 0.265, z - 0.07), v3(x, h - 0.265, z + 0.13), 0.22, 0.22, 12, true);
            k.paint(Mat::Metal, [0.46, 0.49, 0.50]);
        }
    }
    k.within(by(r + 0.12, 0.45, 0.0) * Affine3A::from_rotation_y(FRAC_PI_2), |k| k.ladder(Vec3::ZERO, h - 1.6));
    k.deck(v3(-0.7, h - 1.0, -LANE - 0.9), v3(0.7, h - 0.95, -0.35));
    k.deck(v3(-0.7, h - 1.0, 0.35), v3(0.7, h - 0.95, LANE + 0.9));
}

/// Station of the cable car: a hall open towards x, where the ropes leave at
/// height `h`; one can fly in and out at its sides.
pub fn terminal(k: &mut Kit, h: f32, low: f32, seed: i32) {
    k.paint(Mat::Concrete, CONCRETE);
    k.block(v3(-9.0, low, -6.2), v3(6.0, 0.05, 6.2), 0.04);
    k.paint(Mat::Plank, BEAM);
    // machine room behind
    k.block(v3(-9.0, 0.03, -6.0), v3(-5.2, h + 1.3, 6.0), 0.03);
    k.fine(1, |k| {
        k.paint(Mat::Glass, [0.5, 0.5, 0.9]);
        for z in [-3.9f32, 0.0, 3.9] {
            k.block(v3(-9.04, 1.4, z - 1.2), v3(-8.9, 2.9, z + 1.2), 0.0);
        }
    });
    k.paint(Mat::Wood, tone(BEAM, 0.9));
    for x in [-1.4f32, 4.6] {
        for z in [-5.6f32, 5.6] {
            k.block(v3(x - 0.2, 0.03, z - 0.2), v3(x + 0.2, h + 1.32, z + 0.2), 0.02);
            k.bar(v3(x, h - 0.9, z), v3(x, h + 1.3, z - z.signum() * 2.0), 0.18, 0.2);
        }
        k.block(v3(x - 0.2, h + 1.3, -6.3), v3(x + 0.2, h + 1.75, 6.3), 0.02);
    }
    // roof: rises towards the ropes
    let line = [v3(-9.8, h + 1.3, 0.0), v3(8.4, h + 2.6, 0.0)];
    sweep(k, &line, &[(-7.0, 0.0), (7.0, 0.0), (7.0, 0.34), (-7.0, 0.34)], Mat::Sheet, [0.36, 0.38, 0.40]);
    lay(k, &line, (-6.9, 6.9), &|_| 0.34, 0.6, seed);
    icicles(k, v3(8.42, h + 2.6, -6.9), v3(8.42, h + 2.6, 6.9), 0.9, seed + 1);
    // the wheel the rope turns around
    k.paint(Mat::Metal, [0.75, 0.62, 0.12]);
    k.wear = 0.2;
    k.lathe(v3(-2.9, h - 0.16, 0.0), Vec3::Y, &[(0.0, 0.0), (LANE - 0.1, 0.0), (LANE, 0.06), (LANE - 0.06, 0.16), (LANE, 0.26), (LANE - 0.1, 0.32), (0.0, 0.32)], 28);
    k.paint(Mat::Metal, [0.30, 0.32, 0.33]);
    k.cone(v3(-2.9, h + 0.14, 0.0), v3(-2.9, h + 1.85, 0.0), 0.34, 0.34, 14, true);
    k.block(v3(-5.3, h + 0.55, -0.4), v3(-2.6, h + 1.0, 0.4), 0.03);
}

// ---- buses, cars, machines ----

/// Bus along x, 11.8 m long.
pub fn bus(k: &mut Kit, col: [f32; 3], seed: i32) {
    let (l, w) = (5.9f32, 1.27f32);
    k.paint(Mat::Metal, col);
    k.wear = 0.12;
    let arch = |m: f32| -> Vec<(f32, f32)> { (0..=6).map(|i| { let (s, c) = (PI * i as f32 / 6.0).sin_cos(); (m - 0.62 * c, 0.36 + 0.60 * s) }).collect() };
    let mut p = vec![(-l, 0.36)];
    p.extend(arch(-3.2));
    p.extend(arch(3.4));
    p.extend([(l, 0.36), (l + 0.04, 1.25), (-l, 1.25)]);
    k.slab(&p, -w, w);
    // roof and pillars, dark panes between
    k.slab(&[(-l, 2.62), (l - 0.18, 2.62), (l - 0.28, 2.92), (l - 0.5, 3.02), (0.2 - l, 3.02), (-l, 2.92)], -w, w);
    k.paint(Mat::Metal, [0.08, 0.085, 0.09]);
    k.slab(&[(-l + 0.02, 1.249), (l + 0.0, 1.249), (l - 0.20, 2.621), (-l + 0.02, 2.621)], -w + 0.05, w - 0.05);
    k.paint(Mat::Glass, [0.5, 0.5, if dice(seed, 1) > 0.5 { 0.9 } else { 0.2 }]);
    for s in [-1.0f32, 1.0] {
        for i in 0..7 {
            let (a, b) = (-l + 0.16 + 1.64 * i as f32, -l + 1.70 + 1.64 * i as f32);
            let b = b.min(l - 0.3);
            let z = s * (w - 0.035);
            let q = [v3(a, 1.30, z), v3(b, 1.30, z), v3(b, 2.56, z), v3(a, 2.56, z)];
            k.quad(if s > 0.0 { q } else { [q[1], q[0], q[3], q[2]] });
        }
    }
    k.quad([v3(l + 0.02, 1.30, w - 0.12), v3(l + 0.02, 1.30, 0.12 - w), v3(l - 0.165, 2.56, 0.12 - w), v3(l - 0.165, 2.56, w - 0.12)]);
    k.quad([v3(-l + 0.005, 1.6, 0.2 - w), v3(-l + 0.005, 1.6, w - 0.2), v3(-l + 0.005, 2.5, w - 0.2), v3(-l + 0.005, 2.5, 0.2 - w)]);
    for x in [-3.2f32, 3.4] {
        for s in [-1.0f32, 1.0] {
            k.paint(Mat::Rubber, [0.09, 0.09, 0.095]);
            k.cone(v3(x, 0.47, s * (w - 0.33)), v3(x, 0.47, s * (w - 0.03)), 0.48, 0.48, 16, true);
            k.paint(Mat::Metal, [0.45, 0.46, 0.47]);
            k.cone(v3(x, 0.47, s * (w - 0.1)), v3(x, 0.47, s * (w - 0.01)), 0.26, 0.20, 10, true);
        }
    }
    k.fine(1, |k| {
        k.paint(Mat::Metal, [0.10, 0.10, 0.11]);
        k.block(v3(l - 0.02, 0.36, -w + 0.1), v3(l + 0.09, 0.62, w - 0.1), 0.02);
        for s in [-1.0f32, 1.0] {
            k.block(v3(l - 0.1, 1.9, s * (w + 0.12) - 0.1), v3(l + 0.02, 2.3, s * (w + 0.12) + 0.1), 0.02);
            k.bar(v3(l - 0.15, 2.4, s * (w - 0.05)), v3(l - 0.05, 2.25, s * (w + 0.1)), 0.03, 0.03);
        }
        k.paint(Mat::Glass, [0.9, 0.9, 0.9]);
        for s in [-1.0f32, 1.0] {
            k.block(v3(l, 0.72, s * 0.85 - 0.22), v3(l + 0.045, 0.94, s * 0.85 + 0.22), 0.0);
        }
        k.paint(Mat::Metal, [0.6, 0.07, 0.05]);
        for s in [-1.0f32, 1.0] {
            k.block(v3(-l - 0.02, 0.8, s * 1.0 - 0.12), v3(-l + 0.03, 1.1, s * 1.0 + 0.12), 0.0);
        }
    });
    pillow(k, (0.25 - l, l - 0.55), (0.12 - w, w - 0.12), 3.02, 0.20, seed + 5);
}

/// Halt for buses: roofs on trunks of steel, benches behind glass, 34 m along x.
pub fn platform(k: &mut Kit, seed: i32) {
    k.paint(Mat::Concrete, CONCRETE);
    k.block(v3(-17.0, -1.2, -2.0), v3(17.0, 0.18, 2.0), 0.03);
    for i in 0..5 {
        let x = -14.0 + 7.0 * i as f32;
        k.paint(Mat::Metal, [0.27, 0.31, 0.33]);
        k.wear = 0.15;
        k.cone(v3(x, 0.17, 0.0), v3(x, 4.35, 0.0), 0.15, 0.13, 12, false);
        for s in [-1.0f32, 1.0] {
            k.bar(v3(x, 3.6, s * 0.1), v3(x, 4.62, s * 3.0), 0.12, 0.2);
        }
    }
    let line = [v3(-17.5, 4.45, 0.0), v3(17.5, 4.45, 0.0)];
    sweep(k, &line, &[(-3.5, 0.42), (0.0, 0.0), (3.5, 0.42), (3.5, 0.58), (0.0, 0.20), (-3.5, 0.58)], Mat::Plank, BEAM);
    lay(k, &line, (-3.42, 3.42), &|u| 0.20 + u.abs() * 0.1086, 0.42, seed);
    for s in [-1.0f32, 1.0] {
        icicles(k, v3(-17.4, 4.87, s * 3.5), v3(17.4, 4.87, s * 3.5), 0.7, seed + 3 + s as i32);
    }
    for i in [0usize, 2] {
        let x = -10.5 + 7.0 * i as f32;
        k.paint(Mat::Plank, tone(BEAM, 1.1));
        k.block(v3(x - 1.6, 0.58, -0.25), v3(x + 1.6, 0.64, 0.25), 0.01);
        k.paint(Mat::Metal, STEEL);
        for e in [-1.2f32, 1.2] {
            k.block(v3(x + e - 0.05, 0.17, -0.2), v3(x + e + 0.05, 0.59, 0.2), 0.0);
        }
    }
}

/// Hall of steel with ribbed sheet, both ends open: half sizes, height at the
/// eaves; one flies through along x.
pub fn depot(k: &mut Kit, a: f32, b: f32, h: f32, low: f32, col: [f32; 3], seed: i32) {
    k.paint(Mat::Concrete, CONCRETE);
    k.block(v3(-a - 0.1, low, -b - 0.1), v3(a + 0.1, 0.06, b + 0.1), 0.0);
    let rise = b * 0.16;
    let doors = [Hole { x0: 1.6, x1: b - 0.5, y0: 0.05, y1: h - 0.9, fill: Fill::Open }, Hole { x0: b + 0.5, x1: 2.0 * b - 1.6, y0: 0.05, y1: h - 0.9, fill: Fill::Open }];
    let shut = [Hole { x0: 1.6, x1: b - 0.5, y0: 0.05, y1: h - 0.9, fill: Fill::Open }, Hole { x0: b + 0.5, x1: 2.0 * b - 1.6, y0: 0.05, y1: h - 0.9, fill: Fill::Shutter(0.96) }];
    let win: Vec<Hole> = (0..(a / 2.6) as usize).map(|i| Hole { x0: 1.5 + 5.2 * i as f32, x1: 4.4 + 5.2 * i as f32, y0: h - 2.2, y1: h - 0.9, fill: Fill::Window(3, 1) }).collect();
    let inner = Some((Mat::Metal, [0.55, 0.56, 0.55]));
    for (f, len, holes, gable) in [(turned(v3(-a, 0.06, b), 0.0), 2.0 * a, &win[..], false), (turned(v3(a, 0.06, b), FRAC_PI_2), 2.0 * b, &doors[..], true), (turned(v3(a, 0.06, -b), PI), 2.0 * a, &win[..], false), (turned(v3(-a, 0.06, -b), -FRAC_PI_2), 2.0 * b, &shut[..], true)] {
        k.within(f, |k| {
            k.paint(Mat::Sheet, col);
            k.wall(len, |x| if gable { h + rise * (1.0 - ((x - b) / b).abs()) } else { h }, 0.22, holes, inner);
        });
    }
    let line = [v3(-a - 0.5, 0.0, 0.0), v3(a + 0.5, 0.0, 0.0)];
    let y = |u: f32| h + 0.09 + rise * (1.0 - u.abs() / b);
    let e = b + 0.6;
    sweep(k, &line, &[(-e, y(e)), (0.0, y(0.0)), (e, y(e)), (e, y(e) + 0.2), (0.0, y(0.0) + 0.2), (-e, y(e) + 0.2)], Mat::Sheet, tone(col, 0.7));
    lay(k, &line, (0.08 - e, e - 0.08), &|u| y(u) + 0.2, 0.5, seed);
    for s in [-1.0f32, 1.0] {
        icicles(k, v3(-a, y(e), s * e), v3(a, y(e), s * e), 0.8, seed + 3 + s as i32);
    }
    // frames inside
    k.paint(Mat::Metal, [0.42, 0.20, 0.13]);
    k.wear = 0.3;
    let n = (a / 3.0) as i32;
    for i in 1..n {
        let x = -a + 2.0 * a * i as f32 / n as f32;
        for s in [-1.0f32, 1.0] {
            k.girder(v3(x, 0.05, s * (b - 0.42)), v3(x, h - 0.12, s * (b - 0.42)), 0.2, 0.32);
            k.girder(v3(x, h - 0.2, s * (b - 0.42)), v3(x, h + rise - 0.22, 0.0), 0.2, 0.32);
        }
    }
}

/// Machine that rolls the pistes, along x.
pub fn groomer(k: &mut Kit, seed: i32) {
    let red = [0.62, 0.12, 0.09];
    for s in [-1.0f32, 1.0] {
        let z = s * 1.45;
        let p: Vec<(f32, f32)> = (0..16).map(|i| { let (n, c) = (i as f32 * TAU / 16.0).sin_cos(); (c.signum() * 1.75 + 0.42 * c, 0.44 + 0.42 * n) }).collect();
        k.paint(Mat::Rubber, [0.09, 0.09, 0.10]);
        k.slab(&p, z - 0.55, z + 0.55);
        k.paint(Mat::Metal, [0.55, 0.56, 0.57]);
        k.wear = 0.2;
        k.fine(1, |k| for i in 0..24 {
            let t = i as f32 / 24.0 * 2.0;
            let (x, y) = if t < 1.0 { (-1.75 + 3.5 * t, 0.875) } else { (1.75 - 3.5 * (t - 1.0), -0.012) };
            k.block(v3(x - 0.03, y, z - 0.62), v3(x + 0.03, y + 0.045, z + 0.62), 0.0);
        });
    }
    k.paint(Mat::Metal, red);
    k.wear = 0.15;
    k.slab(&[(-2.0, 0.62), (2.1, 0.62), (2.2, 1.0), (1.9, 1.35), (-2.0, 1.35)], -0.88, 0.88);
    // the cabin
    k.slab(&[(-0.2, 1.34), (1.75, 1.34), (1.45, 2.62), (0.0, 2.68)], -0.95, 0.95);
    k.paint(Mat::Glass, [0.5, 0.5, 0.2]);
    k.quad([v3(1.735, 1.46, 0.85), v3(1.735, 1.46, -0.85), v3(1.50, 2.48, -0.85), v3(1.50, 2.48, 0.85)]);
    for s in [-1.0f32, 1.0] {
        let q = [v3(0.05, 1.5, s * 0.956), v3(1.55, 1.5, s * 0.956), v3(1.36, 2.48, s * 0.956), v3(0.12, 2.52, s * 0.956)];
        k.quad(if s > 0.0 { q } else { [q[1], q[0], q[3], q[2]] });
    }
    pillow(k, (0.05, 1.4), (-0.85, 0.85), 2.68, 0.14, seed);
    pillow(k, (-1.9, -0.35), (-0.8, 0.8), 1.35, 0.20, seed + 1);
    // blade before it, tiller behind
    k.paint(Mat::Metal, [0.30, 0.32, 0.34]);
    for s in [-1.0f32, 1.0] {
        k.bar(v3(1.9, 0.75, s * 0.6), v3(3.0, 0.5, s * 0.6), 0.12, 0.16);
        k.bar(v3(-1.9, 0.8, s * 0.6), v3(-3.0, 0.45, s * 0.6), 0.12, 0.16);
    }
    k.paint(Mat::Metal, red);
    k.slab(&[(2.95, 0.03), (3.25, 0.0), (3.05, 0.45), (3.12, 0.95), (3.0, 0.95), (2.92, 0.45)], -2.3, 2.3);
    k.paint(Mat::Metal, [0.16, 0.17, 0.18]);
    k.slab(&[(-3.7, 0.03), (-2.95, 0.03), (-2.95, 0.5), (-3.4, 0.62), (-3.75, 0.3)], -2.2, 2.2);
}

// ---- building site ----

/// Height of its storeys.
pub const STOREY: f32 = 4.4;

/// House of concrete in the making: slabs on columns, a core with stairs,
/// walls begun, scaffolds: half sizes, storeys.
pub fn shell_house(k: &mut Kit, a: f32, b: f32, floors: usize, low: f32, seed: i32) {
    const H: f32 = STOREY;
    let from = k.v.len();
    k.paint(Mat::Concrete, tone(CONCRETE, 1.05));
    k.block(v3(-a, low, -b), v3(a, 0.12, b), 0.03);
    for f in 1..=floors {
        let y = 0.12 + H * f as f32;
        // (the last one is not finished)
        let x1 = if f == floors { a * 0.35 } else { a };
        k.paint(Mat::Concrete, tone(CONCRETE, 1.0 + 0.04 * f as f32));
        k.block(v3(-a, y - 0.26, -b), v3(x1, y, b), 0.02);
    }
    let cols = (2.0 * a / 6.2).round() as usize;
    for f in 0..=floors {
        let y = 0.12 + H * f as f32;
        for i in 0..=cols {
            for j in 0..3 {
                let (x, z) = (-a + 0.35 + (2.0 * a - 0.7) * i as f32 / cols as f32, (b - 0.35) * (j as f32 - 1.0));
                if f >= floors - 1 && x > a * 0.35 + 6.0 || f == floors && x > a * 0.35 {
                    continue;
                }
                k.paint(Mat::Concrete, tone(CONCRETE, 0.95 + 0.12 * dice(seed + (f * 40 + i * 3 + j) as i32, 1)));
                if f < floors {
                    k.block(v3(x - 0.17, y - 0.01, z - 0.17), v3(x + 0.17, y + H - 0.25, z + 0.17), 0.012);
                } else {
                    // bars wait for the next storey
                    k.fine(1, |k| {
                        k.paint(Mat::Metal, [0.36, 0.20, 0.12]);
                        k.wear = 0.7;
                        for (u, w) in [(-0.11f32, -0.11f32), (0.11, -0.11), (0.11, 0.11), (-0.11, 0.11)] {
                            k.cone(v3(x + u, y - 0.02, z + w), v3(x + u * 1.2, y + 1.0, z + w * 1.2), 0.012, 0.012, 4, false);
                        }
                    });
                }
            }
        }
    }
    k.weather(from, Mat::Concrete, 0.0, H * floors as f32);
    // red blocks of clay fill the first bays
    for (f, i, z) in [(0usize, 0usize, 1.0f32), (0, 1, 1.0), (1, 0, 1.0), (0, 0, -1.0), (1, 1, -1.0), (0, 2, -1.0)] {
        let w = (2.0 * a - 0.7) / cols as f32;
        let x = -a + 0.35 + w * i as f32;
        let y = 0.12 + H * f as f32;
        k.within(turned(v3(if z > 0.0 { x + 0.17 } else { x + w - 0.17 }, y, z * (b - 0.20)), if z > 0.0 { 0.0 } else { PI }), |k| {
            k.paint(Mat::Brick, [0.66, 0.36, 0.25]);
            let g = [gap((w - 0.34) * 0.5, 1.5, 0.9, 1.5, 0.0)];
            let high = if i == 1 { 1.7 } else { H - 0.27 };
            wall(k, Wall { len: w - 0.34, thick: 0.3, gaps: if i == 1 { &[] } else { &g }, broken: if i == 1 { 0.5 } else { 0.0 }, round: 0.0 }, &|_| -0.01, &|x| if i == 1 { high - 0.24 * (x * 1.3).floor() * 0.6 } else { high });
        });
    }
    // props under the youngest slab
    k.fine(1, |k| {
        k.paint(Mat::Metal, [0.70, 0.55, 0.14]);
        k.wear = 0.4;
        let y = 0.12 + H * (floors - 1) as f32;
        for i in 0..9 {
            for z in [-b * 0.5, b * 0.5] {
                let x = -a + 1.7 + i as f32 * 1.45;
                if x < a * 0.35 - 0.3 {
                    k.cone(v3(x, y, z), v3(x, y + H - 0.26, z), 0.035, 0.025, 6, false);
                }
            }
        }
    });
    let top = 0.12 + H * floors as f32;
    pillow(k, (-a + 0.9, a * 0.35 - 0.3), (-b + 0.9, -0.6), top, 0.32, seed + 1);
    pillow(k, (-a + 0.9, a * 0.35 - 0.3), (0.6, b - 0.9), top, 0.36, seed + 2);
    pillow(k, (a * 0.35 + 0.5, a - 0.3), (-b + 0.6, b - 0.6), top - H, 0.30, seed + 3);
    // scaffold along z = -b
    k.paint(Mat::Metal, [0.55, 0.57, 0.58]);
    k.wear = 0.35;
    let n = (2.0 * a / 2.5) as usize;
    let g = |f: usize| 0.4 + 2.0 * f as f32;
    let lifts = ((top + 1.0) / 2.0) as usize;
    for i in 0..=n {
        let x = -a + 2.5 * i as f32;
        for z in [-b - 0.45, -b - 1.35] {
            k.cone(v3(x, low.max(-0.3), z), v3(x, g(lifts) + 1.0, z), 0.028, 0.028, 6, false);
        }
        for f in 0..=lifts {
            k.fine(1, |k| k.cone(v3(x, g(f) - 0.05, -b - 0.45), v3(x, g(f) - 0.05, -b - 1.35), 0.022, 0.022, 5, false));
        }
    }
    for f in 1..=lifts {
        k.paint(Mat::Plank, [0.56, 0.45, 0.31]);
        k.block(v3(-a, g(f) - 0.02, -b - 1.30), v3(-a + 2.5 * n as f32, g(f) + 0.03, -b - 0.52), 0.0);
        pillow(k, (-a + 0.1, -a + 2.5 * n as f32 - 0.1), (-b - 1.26, -b - 0.56), g(f) + 0.03, if f == lifts { 0.2 } else { 0.05 }, seed + 10 + f as i32);
        k.fine(1, |k| {
            k.paint(Mat::Metal, [0.55, 0.57, 0.58]);
            for y in [0.5, 1.0] {
                k.cone(v3(-a, g(f) + y, -b - 1.35), v3(-a + 2.5 * n as f32, g(f) + y, -b - 1.35), 0.02, 0.02, 5, false);
            }
        });
    }
}

/// Mast of four posts with crossed bars, `w` wide, from y0 to y1.
pub fn lattice(k: &mut Kit, w: f32, y0: f32, y1: f32, thick: f32) {
    let c = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| (x * w * 0.5, z * w * 0.5));
    let at = |i: usize, y: f32| v3(c[i % 4].0, y, c[i % 4].1);
    for i in 0..4 {
        k.bar(at(i, y0), at(i, y1), thick, thick);
    }
    let n = ((y1 - y0) / (w * 1.05)).round().max(1.0) as usize;
    k.fine(0, |k| for j in 0..n {
        let (a, b) = (y0 + (y1 - y0) * j as f32 / n as f32, y0 + (y1 - y0) * (j + 1) as f32 / n as f32);
        for i in 0..4 {
            let (p, q) = if (i + j) % 2 == 0 { (at(i, a), at(i + 1, b)) } else { (at(i + 1, a), at(i, b)) };
            k.cone(p, q, thick * 0.26, thick * 0.26, 5, false);
            k.cone(at(i, b), at(i + 1, b), thick * 0.26, thick * 0.26, 5, false);
        }
    });
}

/// Tower crane: hook height `h`, its arm along x, `r` long; what it holds
/// hangs `out` away, `deep` below.
pub fn crane(k: &mut Kit, h: f32, r: f32, out: f32, deep: f32) {
    let yellow = [0.74, 0.55, 0.10];
    k.paint(Mat::Concrete, CONCRETE);
    k.block(v3(-2.6, -1.4, -2.6), v3(2.6, 0.5, 2.6), 0.05);
    k.paint(Mat::Metal, yellow);
    k.wear = 0.26;
    lattice(k, 1.7, 0.45, h, 0.17);
    k.paint(Mat::Metal, [0.28, 0.30, 0.31]);
    k.cone(v3(0.0, h - 0.05, 0.0), v3(0.0, h + 0.55, 0.0), 1.25, 1.25, 18, true);
    k.paint(Mat::Metal, yellow);
    lattice(k, 1.3, h + 0.5, h + 7.4, 0.14);
    // the arm: a triangle of three tubes
    let y = h + 1.5;
    let (n, l) = ((r / 1.8) as usize, r);
    for (a, b) in [(v3(0.6, y, 0.65), v3(l, y, 0.65)), (v3(0.6, y, -0.65), v3(l, y, -0.65)), (v3(0.6, y + 1.35, 0.0), v3(l - 1.0, y + 1.35, 0.0))] {
        k.cone(a, b, 0.07, 0.06, 7, true);
    }
    k.fine(0, |k| for i in 0..n {
        let (a, b) = (0.6 + (l - 1.6) * i as f32 / n as f32, 0.6 + (l - 1.6) * (i + 1) as f32 / n as f32);
        for s in [-0.65f32, 0.65] {
            k.cone(v3(a, y, s), v3((a + b) * 0.5, y + 1.35, 0.0), 0.028, 0.028, 5, false);
            k.cone(v3((a + b) * 0.5, y + 1.35, 0.0), v3(b, y, s), 0.028, 0.028, 5, false);
        }
        k.cone(v3(a, y, -0.65), v3(b, y, 0.65), 0.024, 0.024, 5, false);
    });
    // and the one that keeps it level
    let back = r * 0.32;
    for s in [-0.6f32, 0.6] {
        k.bar(v3(-0.5, y, s), v3(-back, y, s), 0.14, 0.22);
    }
    k.fine(0, |k| for i in 1..6 {
        let x = -0.5 - (back - 0.5) * i as f32 / 6.0;
        k.bar(v3(x, y, -0.6), v3(x, y, 0.6), 0.08, 0.10);
    });
    k.paint(Mat::Concrete, tone(CONCRETE, 0.92));
    for i in 0..4 {
        let x = -back + 0.35 + 0.62 * i as f32;
        k.block(v3(x - 0.28, y - 1.9, -0.52), v3(x + 0.28, y + 0.35, 0.52), 0.02);
    }
    k.paint(Mat::Metal, [0.30, 0.32, 0.33]);
    let top = v3(0.0, h + 7.4, 0.0);
    k.block(top - v3(0.35, 0.1, 0.35), top + v3(0.35, 0.35, 0.35), 0.03);
    for p in [v3(l * 0.62, y + 1.40, 0.0), v3(l * 0.30, y + 1.40, 0.0), v3(-back + 1.2, y + 0.1, 0.5), v3(-back + 1.2, y + 0.1, -0.5)] {
        k.cone(top + Vec3::Y * 0.2, p, 0.03, 0.03, 5, false);
    }
    // the driver sits beside the mast
    k.paint(Mat::Metal, [0.80, 0.80, 0.78]);
    k.block(v3(0.55, h + 0.0, 0.85), v3(2.1, h + 0.9, 2.1), 0.03);
    k.block(v3(0.55, h + 2.05, 0.85), v3(2.1, h + 2.2, 2.1), 0.03);
    k.block(v3(0.55, h + 0.85, 0.85), v3(0.75, h + 2.1, 2.1), 0.0);
    k.paint(Mat::Glass, [0.5, 0.5, 0.2]);
    k.block(v3(0.74, h + 0.88, 0.90), v3(2.06, h + 2.07, 2.06), 0.0);
    k.fine(1, |k| pillow(k, (0.6, 2.05), (0.9, 2.05), h + 2.2, 0.2, 5));
    k.within(by(0.0, 0.5, 0.2), |k| k.ladder(Vec3::ZERO, h - 1.0));
    // trolley, ropes, hook, a skip for concrete
    k.paint(Mat::Metal, [0.30, 0.32, 0.33]);
    k.block(v3(out - 0.7, y - 0.28, -0.72), v3(out + 0.7, y - 0.08, 0.72), 0.02);
    let low = y - deep;
    for (x, z) in [(-0.3f32, -0.25f32), (0.3, -0.25), (-0.3, 0.25), (0.3, 0.25)] {
        k.cone(v3(out + x, low + 1.0, z * 0.6), v3(out + x, y - 0.2, z), 0.016, 0.016, 5, false);
    }
    k.paint(Mat::Metal, yellow);
    k.block(v3(out - 0.42, low + 0.55, -0.2), v3(out + 0.42, low + 1.1, 0.2), 0.04);
    k.paint(Mat::Metal, [0.33, 0.36, 0.38]);
    for s in [-0.45f32, 0.45] {
        k.cone(v3(out, low + 0.6, 0.0), v3(out + s, low - 0.6, 0.0), 0.02, 0.02, 5, false);
    }
    k.lathe(v3(out, low - 2.3, 0.0), Vec3::Y, &[(0.0, 0.0), (0.22, 0.0), (0.28, 0.35), (0.78, 1.15), (0.80, 1.75), (0.74, 1.75), (0.70, 1.2), (0.0, 1.0)], 14);
}

/// Site cabins on top of each other, sacks and boards under snow.
pub fn cabins(k: &mut Kit, seed: i32) {
    for i in 0..3 {
        let (x, y) = ([0.0, 6.4, 0.0][i], [0.12, 0.12, 2.80][i]);
        k.paint(Mat::Metal, [[0.20, 0.34, 0.46], [0.62, 0.62, 0.58], [0.20, 0.34, 0.46]][i]);
        k.wear = 0.3;
        k.block(v3(x - 3.0, y, -1.22), v3(x + 3.0, y + 2.62, 1.22), 0.03);
        k.paint(Mat::Glass, [0.5, 0.5, 0.9]);
        k.quad([v3(x - 2.2, y + 1.0, 1.228), v3(x - 0.6, y + 1.0, 1.228), v3(x - 0.6, y + 2.0, 1.228), v3(x - 2.2, y + 2.0, 1.228)]);
        k.paint(Mat::Metal, [0.48, 0.50, 0.50]);
        k.block(v3(x + 0.8, y + 0.08, 1.20), v3(x + 1.75, y + 2.15, 1.26), 0.0);
        if i > 0 {
            pillow(k, (x - 2.95, x + 2.95), (-1.18, 1.18), y + 2.62, 0.34, seed + i as i32);
        }
        k.paint(Mat::Plank, [0.50, 0.42, 0.32]);
        if i < 2 {
            for e in [-2.4f32, 2.4] {
                k.block(v3(x + e - 0.15, -0.5, -1.2), v3(x + e + 0.15, 0.125, 1.2), 0.0);
            }
        }
    }
    k.stairs(v3(-6.6, 0.0, 1.9), v3(-3.3, 2.85, 1.9), 0.9);
    k.deck(v3(-3.4, 2.83, 1.3), v3(3.0, 2.88, 2.4));
}

/// Ski rack, a sign and a hut for tickets.
pub fn kiosk(k: &mut Kit, col: [f32; 3], seed: i32) {
    let front = [gap(1.6, 1.8, 1.05, 1.15, 0.0)];
    let h = House { a: 1.6, b: 1.6, base: 0.2, eaves: 2.6, ridge: 3.2, over: (0.6, 0.7), wall: (Mat::Plank, col), stone: (Mat::Stone, [0.5; 3]), roof: (Mat::Shingle, [0.3; 3]), wood: tone(col, 0.8), shutter: None, logs: true, open: false, gaps: [&front, &[], &[], &[]], seed };
    house(k, &h, -0.8);
    cap(k, &h, 0.35, None, false);
    k.paint(Mat::Wood, tone(col, 1.1));
    for x in [3.2f32, 6.4] {
        k.block(v3(x - 0.06, -0.4, -0.3), v3(x + 0.06, 1.1, -0.18), 0.01);
    }
    k.bar(v3(3.0, 1.0, -0.24), v3(6.6, 1.0, -0.24), 0.08, 0.1);
    k.fine(1, |k| for i in 0..11 {
        let d = |c: i32| dice(seed * 7 + i, c);
        if d(1) < 0.25 {
            continue;
        }
        let x = 3.4 + 0.27 * i as f32;
        k.paint(Mat::Metal, [[0.60, 0.12, 0.10], [0.15, 0.30, 0.55], [0.12, 0.13, 0.14], [0.75, 0.66, 0.15], [0.80, 0.80, 0.78]][(d(2) * 4.99) as usize]);
        k.bar(v3(x, 0.0, 0.12), v3(x + 0.05 * d(3), 1.62 + 0.15 * d(4), -0.30), 0.08, 0.02);
    });
}

/// Jump of snow: along x, `l` long, `h` high, `w` wide.
pub fn kicker(k: &mut Kit, l: f32, h: f32, w: f32) {
    let up: Vec<(f32, f32)> = (0..=8).map(|i| { let t = i as f32 / 8.0; (-l + l * t, h * t * t * 1.0) }).collect();
    let mut p = vec![(-l, -0.8)];
    p.extend(up);
    p.extend([(0.9, h - 0.05), (1.9, h * 0.62), (2.4 + h, -0.8)]);
    p.dedup();
    k.paint(Mat::Gravel, SNOW);
    // sides slope out
    let n = p.len();
    let at = |i: usize, s: f32| { let q = p[i % n]; let o = (h - q.1.max(0.0)) * 0.32; v3(q.0, q.1, s * (w * 0.5 + o)) };
    for i in 0..n {
        let j = (i + 1) % n;
        k.quad([at(i, -1.0), at(i, 1.0), at(j, 1.0), at(j, -1.0)].map(|v| v));
    }
    for s in [-1.0f32, 1.0] {
        for i in 1..n - 1 {
            let t = [at(0, s), at(i, s), at(i + 1, s)];
            let m = (t[1] - t[0]).cross(t[2] - t[0]);
            if m.length() < 1e-6 {
                continue;
            }
            let t = if m.z * s > 0.0 { t } else { [t[0], t[2], t[1]] };
            let q = t.map(|p| k.vert(p, m.normalize() * (m.z * s).signum()));
            k.tri(q);
        }
    }
    // a painted lip
    k.solid = false;
    k.paint(Mat::Gravel, [0.25, 0.42, 0.72]);
    k.quad([v3(-0.35, h - 0.085 * h + 0.03, w * 0.5 - 0.05), v3(-0.02, h + 0.012, w * 0.5 - 0.05), v3(-0.02, h + 0.012, 0.05 - w * 0.5), v3(-0.35, h - 0.085 * h + 0.03, 0.05 - w * 0.5)]);
    k.solid = true;
}

/// Rail to slide on, along x.
pub fn rail(k: &mut Kit, l: f32, h: f32, col: [f32; 3]) {
    k.paint(Mat::Metal, col);
    k.wear = 0.25;
    k.cone(v3(-l * 0.5, h * 0.82, 0.0), v3(l * 0.5, h, 0.0), 0.09, 0.09, 10, true);
    let n = (l / 2.2) as i32;
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let x = -l * 0.5 + 0.2 + (l - 0.4) * t;
        k.block(v3(x - 0.05, -0.14, -0.04), v3(x + 0.05, h * (0.82 + 0.18 * t), 0.04), 0.0);
    }
}
