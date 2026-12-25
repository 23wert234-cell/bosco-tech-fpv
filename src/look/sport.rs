//! What a sports ground is made of: a stand with a roof, steps to stand on,
//! a running track, goals, floodlights, a hall, a footbridge. Each in the
//! present frame of the `Kit`; along the field is x, its middle is at 0.
use super::kit::*;
use super::parts::dice;
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use macroquad::math::Affine3A;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const CONCRETE: [f32; 3] = [0.60, 0.59, 0.565];
const STEEL: [f32; 3] = [0.70, 0.71, 0.71];
const WHITE: [f32; 3] = [0.84, 0.84, 0.82];

/// Rows of steps: where they begin, how high, how many, how deep and high each.
#[derive(Clone, Copy)]
pub struct Rows {
    pub z: f32,
    pub y: f32,
    pub n: usize,
    pub deep: f32,
    pub rise: f32,
}

impl Rows {
    pub fn end(&self) -> (f32, f32) {
        (self.z + self.deep * self.n as f32, self.y + self.rise * (self.n - 1) as f32)
    }

    /// Its section, z to the right: the steps and what is below them.
    fn shape(&self, thick: Option<f32>) -> Vec<(f32, f32)> {
        let mut s = Vec::new();
        for i in 0..self.n {
            let (z, y) = (self.z + self.deep * i as f32, self.y + self.rise * i as f32);
            s.extend([(z, y), (z + self.deep, y)]);
        }
        let (z, y) = self.end();
        match thick {
            Some(t) => s.extend([(z, y - t), (self.z, self.y - t)]),
            None => s.extend([(z, -0.5), (self.z, -0.5)]),
        }
        s
    }
}

/// Something with a section in z and y, from x0 to x1.
fn along(k: &mut Kit, shape: &[(f32, f32)], x0: f32, x1: f32) {
    k.within(Affine3A::from_rotation_y(-FRAC_PI_2), |k| k.slab(shape, -x1, -x0));
}

/// Steps of concrete from x0 to x1, closed below or a thin shell.
pub fn steps(k: &mut Kit, r: Rows, x0: f32, x1: f32, shell: bool) {
    k.paint(Mat::Concrete, CONCRETE);
    let n = ((x1 - x0) / 9.0).ceil().max(1.0) as usize;
    let e = if shell { 0.22 } else { 0.0 };
    let shape = r.shape(shell.then_some(0.56));
    for i in 0..n {
        let at = |i: usize| x0 + e + (x1 - x0 - 2.0 * e) * i as f32 / n as f32;
        // (a joint between the pieces)
        along(k, &shape, at(i) + 0.008, at(i + 1) - 0.008);
    }
    if shell {
        k.paint(Mat::Concrete, CONCRETE.map(|c| c * 0.94));
        for x in [x0, x1 - 0.2] {
            along(k, &r.shape(None), x, x + 0.2);
        }
    }
}

/// Seats on the rows from x0 to x1, with gangways left free.
pub fn seats(k: &mut Kit, r: Rows, x0: f32, x1: f32, col: [f32; 3], seed: i32) {
    let was = (k.sharp, k.solid);
    (k.sharp, k.solid) = (true, false);
    let len = x1 - x0;
    let parts = (len / 11.0).round().max(1.0) as usize;
    for i in 0..r.n {
        let (z, y) = (r.z + r.deep * i as f32 + r.deep * 0.62, r.y + r.rise * i as f32);
        for p in 0..parts {
            let a = x0 + len * p as f32 / parts as f32 + 0.65;
            let b = x0 + len * (p + 1) as f32 / parts as f32 - 0.65;
            let n = ((b - a) / 0.5) as usize;
            for s in 0..n {
                let q = seed * 7919 + (i * 64 + p) as i32 * 97 + s as i32;
                let x = a + (b - a) * (s as f32 + 0.5) / n as f32;
                let t = 0.86 + 0.26 * dice(q, 1);
                // some were bleached by the sun, a few are newer
                let c = if dice(q, 2) < 0.03 { [0.45, 0.46, 0.46] } else { [0, 1, 2].map(|k| (col[k] * t).min(1.0) + 0.05 * dice(q, 3)) };
                k.paint(Mat::Rubber, c);
                k.lod = 7;
                k.block(v3(x - 0.21, y + 0.40, z - 0.21), v3(x + 0.21, y + 0.44, z + 0.17), 0.0);
                k.block(v3(x - 0.21, y + 0.44, z + 0.14), v3(x + 0.21, y + 0.80, z + 0.18), 0.0);
                k.lod = 10;
                k.block(v3(x - 0.03, y, z + 0.02), v3(x + 0.03, y + 0.40, z + 0.08), 0.0);
            }
            k.paint(Mat::Rubber, col.map(|c| c * 0.97 + 0.02));
            (k.lod, k.plain) = (8, true);
            k.block(v3(a, y + 0.40, z - 0.21), v3(b, y + 0.44, z + 0.17), 0.0);
            k.block(v3(a, y + 0.44, z + 0.14), v3(b, y + 0.80, z + 0.18), 0.0);
            (k.lod, k.plain) = (0, false);
        }
    }
    (k.sharp, k.solid) = was;
}

/// The frames of the main stand; between the 4th and 5th, and the 8th and
/// 9th, one can go (and fly) through it.
pub const FRAMES: [f32; 12] = [-48.0, -38.4, -28.8, -19.2, -12.8, -4.3, 4.3, 12.8, 19.2, 28.8, 38.4, 48.0];
pub const STAND: Rows = Rows { z: 48.2, y: 1.0, n: 16, deep: 0.8, rise: 0.42 };

/// Concrete of the main stand, seats, roof.
pub fn stand(k: &mut Kit, blue: [f32; 3]) {
    let r = STAND;
    let (ze, ye) = r.end();
    let blocks = [(-48.0, -19.0), (-13.0, 13.0), (19.0, 48.0)];
    for (i, (a, b)) in blocks.into_iter().enumerate() {
        steps(k, r, a, b, true);
        // wall in front of the lowest row
        k.paint(Mat::Concrete, CONCRETE);
        k.block(v3(a, -0.5, r.z - 0.18), v3(b, 1.75, r.z - 0.006), 0.012);
        k.rail(&[v3(a + 0.1, 1.75 - 0.45, r.z - 0.09), v3(b - 0.1, 1.75 - 0.45, r.z - 0.09)]);
        seats(k, Rows { z: r.z, ..r }, a + 0.3, b - 0.3, blue, i as i32 + 1);
        // handrails beside the way down
        for x in [a + 0.1, b - 0.1] {
            k.rail(&[v3(x, r.y, r.z + 0.3), v3(x, ye, ze - 0.5)]);
        }
    }
    // way along the top, over the passages too
    k.paint(Mat::Concrete, CONCRETE);
    for w in FRAMES.windows(2) {
        k.block(v3(w[0] + 0.006, ye - 0.30, ze + 0.006), v3(w[1] - 0.006, ye, 63.42), 0.01);
    }
    for (a, b) in [(-19.0, -13.0), (13.0, 19.0)] {
        k.rail(&[v3(a, ye, ze + 0.1), v3(b, ye, ze + 0.1)]);
    }
    for (i, x) in FRAMES.into_iter().enumerate() {
        // beams under the steps, on two columns
        let free = [3, 4, 7, 8].contains(&i);
        let x0 = match i { 3 | 7 => x + if i == 3 { -0.45 } else { -0.45 }, 4 | 8 => x + 0.45, 0 => x + 0.55, 11 => x - 0.55, _ => x };
        k.paint(Mat::Concrete, CONCRETE.map(|c| c * 0.96));
        let under = |z: f32| r.y - 0.56 + r.rise / r.deep * (z - r.z) * (r.n as f32 - 1.0) / r.n as f32;
        k.bar(v3(x0, under(49.4) - 0.30, 49.4), v3(x0, under(60.4) - 0.30, 60.4), 0.36, 0.52);
        for z in [54.6f32, 60.6] {
            k.block(v3(x0 - 0.22, -0.6, z - 0.22), v3(x0 + 0.22, under(z) - 0.42, z + 0.22), 0.03);
        }
        let _ = free;
        // steel of the roof: a pair of columns, a truss that reaches out
        k.paint(Mat::Metal, STEEL);
        k.wear = 0.12;
        let s = if i == 0 { 0.2 } else if i == 11 { -0.2 } else { 0.0 };
        let x = x + s;
        k.paint(Mat::Concrete, CONCRETE);
        k.block(v3(x - 0.3, -0.6, 63.45), v3(x + 0.3, 0.12, 64.15), 0.02);
        k.paint(Mat::Metal, STEEL);
        k.wear = 0.12;
        k.girder(v3(x, 0.12, 63.8), v3(x, 15.0, 63.8), 0.26, 0.40);
        k.girder(v3(x, ye + 0.003, 61.5), v3(x, 12.95, 61.5), 0.22, 0.26);
        let (top, low) = (|z: f32| 15.2 - (64.0 - z) * 0.055, |z: f32| 13.0 + (64.0 - z) * 0.048);
        let (a, b) = (46.2f32, 64.05f32);
        k.bar(v3(x, top(a), a), v3(x, top(b), b), 0.18, 0.18);
        k.bar(v3(x, low(a), a), v3(x, low(b), b), 0.16, 0.16);
        let n = 9;
        k.sharp = true;
        for j in 0..=n {
            let z = a + 0.1 + (b - a - 0.2) * j as f32 / n as f32;
            k.bar(v3(x, low(z) + 0.07, z), v3(x, top(z) - 0.08, z), 0.08, 0.08);
            if j < n {
                let q = a + 0.1 + (b - a - 0.2) * (j + 1) as f32 / n as f32;
                k.bar(v3(x, low(z) + 0.1, z + 0.05), v3(x, top(q) - 0.1, q - 0.05), 0.07, 0.07);
            }
        }
        k.sharp = false;
        // cables hold the columns together lengthwise
        if i % 4 == 0 && i + 1 < FRAMES.len() {
            let q = FRAMES[i + 1];
            for (y0, y1) in [(7.9, 12.8), (12.8, 7.9)] {
                k.cone(v3(x + 0.2, y0, 63.8), v3(q - 0.2, y1, 63.8), 0.02, 0.02, 6, false);
            }
        }
    }
    roof(k);
    // glass boxes for the press between the columns
    for (i, w) in FRAMES[4..8].windows(2).enumerate() {
        let (a, b) = (w[0] + 0.2, w[1] - 0.2);
        k.paint(Mat::Metal, [0.30, 0.33, 0.36]);
        k.wear = 0.05;
        k.block(v3(a, 9.2, 61.75), v3(b, 9.34, 63.5), 0.01);
        k.block(v3(a, 11.7, 61.75), v3(b, 11.84, 63.5), 0.01);
        k.within(Affine3A::from_translation(v3(b, 9.34, 61.8)) * Affine3A::from_rotation_y(PI), |k| {
            k.paint(Mat::Metal, [0.30, 0.33, 0.36]);
            k.wall(b - a, |_| 2.36, 0.1, &[Hole { x0: 0.3, x1: b - a - 0.3, y0: 0.7, y1: 2.05, fill: Fill::Window(5, 1) }], None);
        });
        k.paint(Mat::Sheet, [0.55, 0.57, 0.58]);
        k.quad([v3(a, 9.34, 63.49), v3(b, 9.34, 63.49), v3(b, 11.7, 63.49), v3(a, 11.7, 63.49)]);
        for (x, d) in [(a, -1.0f32), (b, 1.0)] {
            let p = [v3(x, 9.34, 63.49), v3(x, 9.34, 61.8), v3(x, 11.7, 61.8), v3(x, 11.7, 63.49)];
            k.quad(if d > 0.0 { p } else { [p[1], p[0], p[3], p[2]] });
        }
        // what it stands on
        k.paint(Mat::Metal, STEEL);
        for x in [a + 0.3, b - 0.3] {
            for z in [62.0, 63.2] {
                k.bar(v3(x, ye, z), v3(x, 9.2, z), 0.1, 0.1);
            }
        }
        let _ = i;
    }
    // rail and sheets at the back
    let rear: Vec<(f32, f32)> = FRAMES.windows(2).enumerate().filter(|(i, _)| !(4..7).contains(i)).map(|(_, w)| (w[0], w[1])).collect();
    for (a, b) in rear {
        k.paint(Mat::Sheet, [0.50, 0.53, 0.55]);
        let (a, b) = (a + 0.24, b - 0.24);
        let (y0, y1, z) = (ye + 0.1, ye + 1.5, 63.47);
        k.quad([v3(a, y0, z), v3(b, y0, z), v3(b, y1, z), v3(a, y1, z)]);
        k.quad([v3(b, y0, z - 0.04), v3(a, y0, z - 0.04), v3(a, y1, z - 0.04), v3(b, y1, z - 0.04)]);
        k.paint(Mat::Metal, STEEL);
        k.bar(v3(a, y1 + 0.03, z - 0.02), v3(b, y1 + 0.03, z - 0.02), 0.08, 0.06);
    }
    k.rail(&[v3(-12.5, ye, 63.35), v3(12.5, ye, 63.35)]);
    // stairs up from behind, beside the passages
    for s in [-1.0f32, 1.0] {
        let x = 33.6 * s;
        k.stairs(v3(x - 6.4 * s, 0.0, 65.1), v3(x + 3.0 * s, ye, 65.1), 1.8);
        k.deck(v3((x + 3.0 * s).min(x + 4.6 * s), ye, 64.16), v3((x + 3.0 * s).max(x + 4.6 * s), ye + 0.001, 66.0));
        for z in [64.4, 65.8] {
            k.paint(Mat::Metal, STEEL);
            k.bar(v3(x + 4.4 * s, -0.3, z), v3(x + 4.4 * s, ye - 0.27, z), 0.14, 0.14);
        }
        k.rail(&[v3(x + 3.0 * s, ye, 65.95), v3(x + 4.55 * s, ye, 65.95), v3(x + 4.55 * s, ye, 64.2)]);
    }
}

/// Ribbed sheets on purlins, the row next to the edge lets light through.
fn roof(k: &mut Kit) {
    let y = |z: f32| 15.42 - (64.0 - z) * 0.055;
    let (a, b) = (45.7f32, 64.9f32);
    k.paint(Mat::Metal, STEEL.map(|c| c * 0.95));
    k.wear = 0.1;
    k.sharp = true;
    for i in 0..10 {
        let z = 46.5 + i as f32 * 1.93;
        for w in FRAMES.windows(2) {
            k.bar(v3(w[0], y(z) - 0.10, z), v3(w[1], y(z) - 0.10, z), 0.08, 0.14);
        }
    }
    k.sharp = false;
    k.paint(Mat::Sheet, [0.62, 0.64, 0.65]);
    for (i, w) in FRAMES.windows(2).enumerate() {
        let x0 = if i == 0 { -48.9 } else { w[0] };
        let x1 = if i == FRAMES.len() - 2 { 48.9 } else { w[1] };
        k.quad([v3(x0, y(b), b), v3(x1, y(b), b), v3(x1, y(a), a), v3(x0, y(a), a)]);
        let e = 0.03;
        k.quad([v3(x0, y(a) - e, a), v3(x1, y(a) - e, a), v3(x1, y(b) - e, b), v3(x0, y(b) - e, b)]);
    }
    k.paint(Mat::Metal, [0.16, 0.24, 0.36]);
    k.wear = 0.08;
    // a folded edge in front, the gutter behind
    k.block(v3(-48.95, y(a) - 0.42, a - 0.06), v3(48.95, y(a) + 0.06, a - 0.003), 0.012);
    k.block(v3(-48.95, y(b) - 0.2, b + 0.003), v3(48.95, y(b) + 0.05, b + 0.16), 0.012);
    for x in [-48.97f32, 48.92] {
        k.bar(v3(x + 0.02, y(a) - 0.05, a), v3(x + 0.02, y(b) - 0.05, b), 0.05, 0.24);
    }
    for x in [-38.6, 38.6] {
        k.paint(Mat::Metal, [0.45, 0.46, 0.47]);
        k.cone(v3(x, 0.05, 64.98), v3(x, y(b) - 0.2, 64.98), 0.06, 0.06, 8, false);
    }
    // lamps below it
    for x in FRAMES.windows(2).map(|w| (w[0] + w[1]) * 0.5) {
        for z in [50.0f32, 56.0] {
            k.fine(1, |k| {
                k.paint(Mat::Metal, [0.75; 3]);
                k.block(v3(x - 0.65, 13.92, z - 0.08), v3(x + 0.65, 14.0, z + 0.08), 0.01);
                k.cone(v3(x - 0.5, 14.0, z), v3(x - 0.5, 14.6, z), 0.01, 0.01, 4, false);
                k.cone(v3(x + 0.5, 14.0, z), v3(x + 0.5, 14.6, z), 0.01, 0.01, 4, false);
            });
        }
    }
}

/// Terrace to stand on, with bars to lean at.
pub fn terrace(k: &mut Kit, r: Rows, x0: f32, x1: f32) {
    steps(k, r, x0, x1, false);
    k.paint(Mat::Metal, STEEL);
    k.wear = 0.35;
    for i in (1..r.n).step_by(2) {
        let (z, y) = (r.z + r.deep * i as f32 + 0.15, r.y + r.rise * i as f32);
        let n = ((x1 - x0) / 5.4) as usize;
        for j in 0..n {
            let a = x0 + (x1 - x0) * (j as f32 + 0.2 + 0.25 * (i / 2 % 2) as f32) / n as f32;
            k.fine(1, |k| {
                k.pipe(&[v3(a, y - 0.05, z), v3(a, y + 1.08, z), v3(a + 2.6, y + 1.08, z), v3(a + 2.6, y - 0.05, z)], 0.03, 8);
                k.cone(v3(a + 1.3, y - 0.05, z), v3(a + 1.3, y + 1.08, z), 0.024, 0.024, 6, false);
            });
        }
    }
}

/// Points round the field at `o` metres from the middle line of the ends.
fn oval(half: f32, o: f32) -> Vec<Vec2> {
    let mut p = Vec::new();
    for s in [1.0f32, -1.0] {
        for i in 0..8 {
            p.push(vec2(-half + 2.0 * half * i as f32 / 8.0, -o) * s);
        }
        for i in 0..28 {
            let a = PI * i as f32 / 28.0;
            p.push(vec2(half + a.sin() * o, -a.cos() * o) * s);
        }
    }
    p
}

/// A flat strip of the track between two distances.
fn strip(k: &mut Kit, half: f32, a: f32, b: f32, y: f32) {
    let (p, q) = (oval(half, a), oval(half, b));
    let first = k.v.len() as u32;
    let n = p.len() as u32;
    for (p, q) in p.iter().zip(&q) {
        k.vert(v3(p.x, y, p.y), Vec3::Y);
        k.vert(v3(q.x, y, q.y), Vec3::Y);
    }
    for i in 0..n {
        let (i, j) = (first + i * 2, first + (i + 1) % n * 2);
        k.tri([i, j + 1, i + 1]);
        k.tri([i, j, j + 1]);
    }
}

pub const TRACK: (f32, f32, f32) = (42.2, 36.5, 43.82);

/// Running track of six lanes. The ground below it lies deeper.
pub fn track(k: &mut Kit) {
    let (half, a, b) = TRACK;
    let red = [0.43, 0.165, 0.115];
    let lane = (b - a) / 6.0;
    // lanes and their lines lie side by side, so nothing flickers from afar
    for i in 0..6 {
        let o = a + lane * i as f32;
        let t = 0.95 + 0.09 * dice(i, 3);
        k.paint(Mat::Rubber, red.map(|c| c * t));
        strip(k, half, o + 0.05, o + lane, 0.0);
        k.paint(Mat::Rubber, [0.68, 0.67, 0.64]);
        strip(k, half, o, o + 0.05, 0.0);
    }
    k.paint(Mat::Rubber, [0.68, 0.67, 0.64]);
    strip(k, half, b, b + 0.05, 0.0);
    k.paint(Mat::Rubber, red.map(|c| c * 0.9));
    strip(k, half, b + 0.05, b + 0.5, 0.0);
    // kerbs
    k.paint(Mat::Concrete, [0.66, 0.65, 0.62]);
    for (o0, o1, y) in [(a - 0.16, a, 0.05f32), (b + 0.5, b + 0.62, 0.03)] {
        strip(k, half, o0, o1, y);
        let (p, q) = (oval(half, o0), oval(half, o1));
        let n = p.len();
        for i in 0..n {
            let j = (i + 1) % n;
            let v = |p: Vec2, y: f32| v3(p.x, y, p.y);
            k.quad([v(p[i], -0.35), v(p[i], y), v(p[j], y), v(p[j], -0.35)]);
            k.quad([v(q[j], -0.35), v(q[j], y), v(q[i], y), v(q[i], -0.35)]);
        }
    }
}

/// Railing around the track.
pub fn barrier(k: &mut Kit, o: f32, gaps: &[(Vec2, f32)]) {
    k.paint(Mat::Metal, WHITE);
    k.wear = 0.22;
    let p = oval(TRACK.0, o);
    let open = |q: Vec2| gaps.iter().any(|(g, r)| g.distance(q) < *r);
    k.fine(1, |k| {
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            let n = (a.distance(b) / 2.4).ceil() as usize;
            for j in 0..n {
                let (u, w) = (a.lerp(b, j as f32 / n as f32), a.lerp(b, (j + 1) as f32 / n as f32));
                if open(u) || open(w) {
                    continue;
                }
                k.cone(v3(u.x, -0.2, u.y), v3(u.x, 1.06, u.y), 0.026, 0.026, 6, false);
                for y in [0.55, 1.06] {
                    k.cone(v3(u.x, y, u.y), v3(w.x, y, w.y), 0.024, 0.024, 6, false);
                }
            }
        }
    });
}

/// White lines of the field: exact ones close by, further off the ground
/// itself is painted.
pub fn lines(k: &mut Kit) {
    k.paint(Mat::Rubber, [0.80, 0.81, 0.79]);
    let was = std::mem::replace(&mut k.grain, 1000.0);
    k.fine(2, |k| {
        let y = 0.016;
        let mut flat = |x0: f32, z0: f32, x1: f32, z1: f32| k.quad([v3(x0, y, z1), v3(x1, y, z1), v3(x1, y, z0), v3(x0, y, z0)]);
        let (l, w, e) = (52.5f32, 34.0f32, 0.06f32);
        for s in [-1.0f32, 1.0] {
            flat(-l - e, w * s - e, l + e, w * s + e);
            let mut up = |x: f32, z0: f32, z1: f32| flat(x * s - e, z0, x * s + e, z1);
            up(l, e - w, w - e);
            up(l - 16.5, -20.16, 20.16);
            up(l - 5.5, -9.16, 9.16);
            for (d, z) in [(16.5, 20.16), (5.5, 9.16)] {
                for q in [-1.0f32, 1.0] {
                    let (a, b) = ((l - d + e) * s, (l - e) * s);
                    flat(a.min(b), z * q - e, a.max(b), z * q + e);
                }
            }
        }
        for (a, b) in [(e - w, -9.22), (-9.08, 9.08), (9.22, w - e)] {
            flat(-e, a, e, b);
        }
        for i in 0..48 {
            let (a, b) = (TAU * i as f32 / 48.0, TAU * (i + 1) as f32 / 48.0);
            let p = |a: f32, r: f32| v3(a.cos() * r, 0.017, -a.sin() * r);
            k.quad([p(a, 9.09), p(a, 9.21), p(b, 9.21), p(b, 9.09)]);
        }
    });
    k.grain = was;
}

/// Goal on the line x = 0 that opens to +x.
pub fn goal(k: &mut Kit) {
    k.paint(Mat::Metal, [0.88, 0.88, 0.86]);
    k.wear = 0.04;
    let (h, w) = (2.44f32, 3.66f32);
    for z in [-w - 0.06, w + 0.06] {
        k.tube(v3(0.0, -0.3, z), v3(0.0, h + 0.12, z), 0.06, 12);
    }
    k.tube(v3(0.0, h + 0.06, -w), v3(0.0, h + 0.06, w), 0.06, 12);
    k.fine(1, |k| {
        k.paint(Mat::Metal, [0.5, 0.52, 0.53]);
        for z in [-w - 0.06, w + 0.06] {
            k.pipe(&[v3(-0.05, h + 0.02, z), v3(-1.1, h - 0.02, z), v3(-2.0, 0.03, z), v3(-0.06, 0.03, z)], 0.02, 6);
        }
        k.cone(v3(-2.0, 0.03, -w), v3(-2.0, 0.03, w), 0.02, 0.02, 6, false);
        k.cone(v3(-1.1, h - 0.02, -w), v3(-1.1, h - 0.02, w), 0.012, 0.012, 5, false);
    });
    // the net
    k.fine(2, |k| {
        k.paint(Mat::Rubber, [0.80, 0.80, 0.78]);
        let t = 0.006;
        let net = [(-0.05f32, h), (-1.1, h - 0.04), (-1.4, 1.62), (-1.7, 0.82), (-1.98, 0.05)];
        let mut z = -w;
        while z <= w + 0.01 {
            for p in net.windows(2) {
                k.cone(v3(p[0].0, p[0].1, z), v3(p[1].0, p[1].1, z), t, t, 3, false);
            }
            z += 0.305;
        }
        for i in 1..14 {
            let u = i as f32 / 14.0 * 4.0;
            let (a, b) = (net[u as usize], net[(u as usize + 1).min(4)]);
            let f = u.fract();
            let (x, y) = (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
            k.cone(v3(x, y, -w), v3(x, y, w), t, t, 3, false);
            for s in [-w - 0.03, w + 0.03] {
                k.cone(v3(x, y, s), v3(-0.05, y, s), t, t, 3, false);
            }
        }
    });
}

/// Floodlights on a lattice mast `h` high that shines to -x.
pub fn floodlight(k: &mut Kit, h: f32) {
    k.paint(Mat::Concrete, CONCRETE);
    k.block(v3(-1.9, -0.8, -1.9), v3(1.9, 0.25, 1.9), 0.04);
    let wide = |y: f32| 1.25 - 0.75 * y / h;
    let c = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let at = |i: usize, y: f32| { let (x, z) = c[i % 4]; v3(x * wide(y), y, z * wide(y)) };
    k.paint(Mat::Metal, STEEL);
    k.wear = 0.2;
    k.sharp = true;
    for i in 0..4 {
        k.bar(at(i, 0.25), at(i, h), 0.13, 0.13);
    }
    let mut y = 0.9;
    while y < h - 1.0 {
        let l = 2.0 * wide(y) * 1.05;
        let n = (y + l).min(h - 0.3);
        for i in 0..4 {
            k.bar(at(i, y), at(i + 1, y), 0.06, 0.06);
            k.bar(at(i, y + 0.05), at(i + 1, n - 0.05), 0.055, 0.055);
        }
        y = n;
    }
    // platform and three rows of lamps
    k.paint(Mat::Metal, [0.42, 0.44, 0.45]);
    k.block(v3(-1.3, h, -2.6), v3(1.3, h + 0.07, 2.6), 0.0);
    k.paint(Mat::Metal, STEEL);
    for z in [-2.5f32, 0.0, 2.5] {
        k.bar(v3(-1.0, h + 0.07, z), v3(-1.0, h + 4.4, z), 0.12, 0.12);
        k.bar(v3(0.9, h + 0.07, z), v3(-0.95, h + 3.0, z), 0.08, 0.08);
    }
    k.sharp = false;
    for j in 0..4 {
        let y = h + 1.0 + j as f32 * 1.05;
        k.paint(Mat::Metal, STEEL);
        k.bar(v3(-1.12, y, -2.9), v3(-1.12, y, 2.9), 0.09, 0.09);
        for i in 0..6 {
            let z = -2.5 + i as f32;
            k.within(Affine3A::from_translation(v3(-1.32, y + 0.1, z)) * Affine3A::from_rotation_z(0.42), |k| {
                k.paint(Mat::Metal, [0.30, 0.31, 0.32]);
                k.block(v3(-0.16, -0.30, -0.36), v3(0.14, 0.34, 0.36), 0.03);
                k.paint(Mat::Glass, [0.9, 0.9, 0.9]);
                k.quad([v3(-0.168, -0.24, -0.30), v3(-0.168, -0.24, 0.30), v3(-0.168, 0.28, 0.30), v3(-0.168, 0.28, -0.30)]);
            });
        }
    }
    k.rail(&[v3(1.25, h + 0.07, -2.5), v3(1.25, h + 0.07, 2.5)]);
    k.within(Affine3A::from_translation(v3(1.32, 0.0, 0.0)) * Affine3A::from_rotation_y(FRAC_PI_2), |k| k.ladder(v3(0.0, 0.3, 0.0), 6.0));
}

/// Scoreboard on two legs that looks to -x; one can fly through below it.
pub fn board(k: &mut Kit) {
    k.paint(Mat::Metal, [0.32, 0.34, 0.36]);
    k.wear = 0.12;
    for z in [-4.4f32, 4.4] {
        k.paint(Mat::Concrete, CONCRETE);
        k.block(v3(-0.45, -0.5, z - 0.45), v3(0.45, 0.1, z + 0.45), 0.03);
        k.block(v3(2.0, -0.5, z - 0.3), v3(2.7, 0.12, z + 0.3), 0.03);
        k.paint(Mat::Metal, [0.32, 0.34, 0.36]);
        k.girder(v3(0.0, 0.1, z), v3(0.0, 10.4, z), 0.34, 0.42);
        k.bar(v3(0.25, 5.4, z), v3(2.3, 0.0, z), 0.12, 0.12);
    }
    k.block(v3(-0.62, 5.6, -5.4), v3(-0.24, 10.2, 5.4), 0.03);
    k.paint(Mat::Rubber, [0.035, 0.037, 0.04]);
    k.quad([v3(-0.625, 5.8, -5.2), v3(-0.625, 5.8, 5.2), v3(-0.625, 10.0, 5.2), v3(-0.625, 10.0, -5.2)]);
    // figures of seven bars
    let mut digit = |z: f32, y: f32, h: f32, n: usize| {
        const ON: [u8; 10] = [0b1110111, 0b0100100, 0b1011101, 0b1101101, 0b0101110, 0b1101011, 0b1111011, 0b0100101, 0b1111111, 0b1101111];
        let (w, t) = (h * 0.55, h * 0.11);
        let bars = [(0.0, h - t, w, t), (0.0, h * 0.5 + t, t, h * 0.5 - 2.0 * t), (w - t, h * 0.5 + t, t, h * 0.5 - 2.0 * t), (0.0, h * 0.5, w, t), (0.0, t, t, h * 0.5 - t), (w - t, t, t, h * 0.5 - t), (0.0, 0.0, w, t)];
        for (i, b) in bars.into_iter().enumerate() {
            if ON[n] >> i & 1 > 0 {
                k.paint(Mat::Rubber, [1.0, 0.62, 0.12]);
                k.quad([v3(-0.64, y + b.1, z + b.0), v3(-0.64, y + b.1, z + b.0 + b.2), v3(-0.64, y + b.1 + b.3, z + b.0 + b.2), v3(-0.64, y + b.1 + b.3, z + b.0)]);
            }
        }
    };
    digit(-3.6, 6.4, 1.7, 2);
    digit(2.6, 6.4, 1.7, 1);
    for (i, n) in [6usize, 7, 2, 4].into_iter().enumerate() {
        digit(-1.5 + i as f32 * 0.75 + if i > 1 { 0.3 } else { 0.0 }, 8.6, 0.9, n);
    }
}

/// Hall for sports, 46 m along x and 28 m wide, its floor at 0.05; both ends
/// and one side have gates that stand open.
pub const HALL: (f32, f32) = (23.0, 14.0);

pub fn hall(k: &mut Kit) {
    let (a, b) = HALL;
    let eaves = 7.2f32;
    let high = |z: f32| eaves + 2.6 * (1.0 - (z / b) * (z / b));
    let wood = [0.60, 0.47, 0.31];
    let t = 0.3;
    // ends: gate in the middle, windows high up
    let win = |x0: f32, x1: f32| Hole { x0, x1, y0: 4.2, y1: 6.3, fill: Fill::Window(4, 1) };
    let gate = |m: f32, w: f32| Hole { x0: m - w * 0.5, x1: m + w * 0.5, y0: 0.0, y1: 4.7, fill: Fill::Shutter(0.06) };
    for s in [-1.0f32, 1.0] {
        k.within(Affine3A::from_rotation_y(FRAC_PI_2 * s) * Affine3A::from_translation(v3(-b, 0.0, a)), |k| {
            k.paint(Mat::Concrete, [0.66, 0.65, 0.63]);
            k.wall(2.0 * b, |x| high(x - b) - 0.12, t, &[win(2.0, 8.6), win(19.4, 26.0), gate(b, 6.0)], Some((Mat::Plaster, [0.72, 0.71, 0.68])));
        });
    }
    // long sides
    for s in [0.0f32, 1.0] {
        k.within(Affine3A::from_rotation_y(PI * s) * Affine3A::from_translation(v3(-a + t, 0.0, b)), |k| {
            k.paint(Mat::Concrete, [0.66, 0.65, 0.63]);
            let l = 2.0 * (a - t);
            let mut h: Vec<Hole> = (0..4).map(|i| { let m = l * (i as f32 + 0.5) / 4.0; win(m - 4.4, m + 4.4) }).collect();
            if s == 0.0 {
                // (the panes over the side gate are left out)
                h.remove(1);
                h.push(gate(l * 0.375, 5.6));
            }
            k.wall(l, |_| eaves - 0.12, t, &h, Some((Mat::Plaster, [0.72, 0.71, 0.68])));
        });
    }
    // floor with its lines
    k.paint(Mat::Rubber, [0.26, 0.38, 0.40]);
    k.quad([v3(-a + t, 0.05, b - t), v3(a - t, 0.05, b - t), v3(a - t, 0.05, t - b), v3(t - a, 0.05, t - b)]);
    k.fine(2, |k| {
        let mut flat = |x0: f32, z0: f32, x1: f32, z1: f32, c: [f32; 3]| {
            k.paint(Mat::Rubber, c);
            k.quad([v3(x0, 0.062, z1), v3(x1, 0.062, z1), v3(x1, 0.062, z0), v3(x0, 0.062, z0)]);
        };
        let c = [0.82, 0.82, 0.78];
        for z in [-10.0f32, 10.0] {
            flat(-20.0, z - 0.03, 20.0, z + 0.03, c);
        }
        for x in [-20.0f32, 0.0, 20.0] {
            flat(x - 0.03, -9.97, x + 0.03, 9.97, c);
        }
        for x in [-11.0f32, 11.0] {
            flat(x - 0.03, -9.0, x + 0.03, 9.0, [0.85, 0.65, 0.2]);
        }
    });
    // beams of glued wood
    let n = 8;
    for i in 0..=n {
        let x = (-a + t + 0.12) + (2.0 * (a - t) - 0.24) * i as f32 / n as f32;
        k.paint(Mat::Plank, wood);
        let m = 10;
        let mut s: Vec<(f32, f32)> = (0..=m).map(|j| { let z = -b + t + 0.004 + (2.0 * (b - t) - 0.008) * j as f32 / m as f32; (z, high(z) - 0.16) }).collect();
        s.extend((0..=m).rev().map(|j| { let z = -b + t + 0.004 + (2.0 * (b - t) - 0.008) * j as f32 / m as f32; (z, high(z) - 0.62 - 0.5 * (1.0 - (z / b) * (z / b))) }));
        k.within(Affine3A::from_rotation_y(-FRAC_PI_2), |k| k.slab(&s, -x - 0.1, -x + 0.1));
    }
    // roof
    let m = 14;
    let e = 0.7f32;
    let z = |j: usize| -(b + e) + 2.0 * (b + e) * j as f32 / m as f32;
    for j in 0..m {
        let (p, q) = (z(j), z(j + 1));
        let (x, up) = (a + 0.6, |z: f32| high(z));
        k.paint(Mat::Sheet, [0.55, 0.57, 0.58]);
        k.quad([v3(-x, up(q), q), v3(x, up(q), q), v3(x, up(p), p), v3(-x, up(p), p)]);
        k.paint(Mat::Plank, wood.map(|c| c * 1.05));
        k.quad([v3(-x, up(p) - 0.12, p), v3(x, up(p) - 0.12, p), v3(x, up(q) - 0.12, q), v3(-x, up(q) - 0.12, q)]);
        k.paint(Mat::Metal, [0.35, 0.37, 0.39]);
        k.wear = 0.08;
        for s in [-1.0f32, 1.0] {
            let c = [v3(x * s, up(p) - 0.12, p), v3(x * s, up(q) - 0.12, q), v3(x * s, up(q), q), v3(x * s, up(p), p)];
            k.quad(if s < 0.0 { c } else { [c[1], c[0], c[3], c[2]] });
        }
    }
    k.paint(Mat::Metal, [0.35, 0.37, 0.39]);
    for s in [-1.0f32, 1.0] {
        let z = (b + e) * s;
        let y = high(z);
        k.block(v3(-a - 0.6, y - 0.16, (z + 0.003 * s).min(z + 0.17 * s)), v3(a + 0.6, y + 0.03, (z + 0.003 * s).max(z + 0.17 * s)), 0.01);
    }
    // bars along a wall, baskets, lamps
    k.fine(1, |k| {
        k.paint(Mat::Plank, wood);
        for i in 0..5 {
            let x0 = 2.0 + i as f32 * 2.6;
            for x in [x0, x0 + 1.2, x0 + 2.4] {
                k.block(v3(x - 0.03, 0.06, t - b + 0.004), v3(x + 0.03, 2.6, t - b + 0.16), 0.0);
            }
            for j in 0..12 {
                let y = 0.3 + j as f32 * 0.19;
                k.cone(v3(x0 + 0.03, y, t - b + 0.12), v3(x0 + 2.37, y, t - b + 0.12), 0.018, 0.018, 6, false);
            }
        }
        for x in [-17.0f32, -8.5, 0.0, 8.5, 17.0] {
            for z in [-7.0f32, 0.0, 7.0] {
                k.paint(Mat::Metal, [0.8; 3]);
                k.block(v3(x - 0.75, 6.75, z - 0.09), v3(x + 0.75, 6.84, z + 0.09), 0.01);
                for e in [-0.6, 0.6] {
                    k.cone(v3(x + e, 6.84, z), v3(x + e, high(z) - 0.14, z), 0.008, 0.008, 4, false);
                }
            }
        }
    });
    for s in [-1.0f32, 1.0] {
        // beside the way of those who fly through
        let x = s * 6.0;
        let z = -b + t;
        k.paint(Mat::Metal, [0.72, 0.73, 0.73]);
        k.bar(v3(x, 3.5, z + 0.004), v3(x, 3.5, z + 1.6), 0.08, 0.08);
        k.paint(Mat::Rubber, [0.85, 0.85, 0.82]);
        k.block(v3(x - 0.9, 2.9, z + 1.605), v3(x + 0.9, 3.95, z + 1.645), 0.0);
        k.paint(Mat::Metal, [0.75, 0.30, 0.10]);
        k.fine(2, |k| {
            for i in 0..14 {
                let q = |i: i32| { let (s, c) = (TAU * i as f32 / 14.0).sin_cos(); v3(x + c * 0.225, 3.05, z + 1.9 + s * 0.225) };
                k.cone(q(i), q(i + 1), 0.01, 0.01, 5, false);
            }
        });
    }
}

/// Footbridge along x over a road: 24 m free, 5.2 m high, stairs to z.
pub fn footbridge(k: &mut Kit, low: [f32; 2]) {
    let (h, l, w) = (5.6f32, 13.0f32, 1.3f32);
    k.paint(Mat::Metal, [0.36, 0.44, 0.40]);
    k.wear = 0.3;
    for z in [-w, w] {
        for y in [h - 0.12, h + 1.25] {
            k.bar(v3(-l, y, z), v3(l, y, z), 0.14, 0.14);
        }
        let n = 13;
        k.sharp = true;
        for i in 0..=n {
            let x = -l + 0.07 + (2.0 * l - 0.14) * i as f32 / n as f32;
            k.bar(v3(x, h - 0.05, z), v3(x, h + 1.18, z), 0.09, 0.09);
            if i < n {
                let q = -l + 0.07 + (2.0 * l - 0.14) * (i + 1) as f32 / n as f32;
                let (a, b) = if i * 2 < n { (h + 1.12, h) } else { (h, h + 1.12) };
                k.bar(v3(x + 0.05, a, z), v3(q - 0.05, b, z), 0.06, 0.06);
            }
        }
        k.sharp = false;
        k.fine(1, |k| for y in [0.35, 0.65, 0.95] {
            k.cone(v3(-l, h + y, z * 0.95), v3(l, h + y, z * 0.95), 0.012, 0.012, 5, false);
        });
    }
    k.paint(Mat::Concrete, CONCRETE);
    k.block(v3(-l - 0.1, h - 0.06, -w + 0.075), v3(l + 0.1, h + 0.04, w - 0.075), 0.012);
    for (i, s) in [-1.0f32, 1.0].into_iter().enumerate() {
        let x = s * (l + 1.3);
        k.paint(Mat::Concrete, CONCRETE);
        k.block(v3(x - 1.15, h - 0.16, -w - 0.1), v3(x + 1.15, h + 0.04, w + 0.1), 0.012);
        for z in [-0.9f32, 0.9] {
            k.block(v3(x - 0.2, low[i] - 0.7, z - 0.2), v3(x + 0.2, h - 0.166, z + 0.2), 0.03);
        }
        k.stairs(v3(x, low[i], w + 0.1 + (h - low[i]) * 1.28), v3(x, h + 0.04, w + 0.1), 2.0);
        k.rail(&[v3(x + s * 1.1, h + 0.04, w), v3(x + s * 1.1, h + 0.04, -w), v3(x - s * 1.1, h + 0.04, -w)]);
    }
}

/// Shelter for the bench, open to -z.
pub fn dugout(k: &mut Kit, l: f32) {
    let h = l * 0.5;
    k.paint(Mat::Metal, [0.25, 0.30, 0.36]);
    k.wear = 0.1;
    for x in [-h, 0.0, h] {
        k.pipe(&[v3(x, 0.0, 0.55), v3(x, 1.5, 0.55), v3(x, 2.05, 0.1), v3(x, 2.1, -0.75)], 0.035, 8);
    }
    k.paint(Mat::Glass, [0.7, 0.75, 0.2]);
    for (a, b) in [((1.52f32, 0.58f32), (2.08f32, 0.12f32)), ((2.08, 0.12), (2.135, -0.8)), ((0.35, 0.60), (1.50, 0.60))] {
        let p = [v3(-h, a.0, a.1), v3(h, a.0, a.1), v3(h, b.0, b.1), v3(-h, b.0, b.1)];
        k.quad(p);
        k.quad([p[1], p[0], p[3], p[2]].map(|q| q - v3(0.0, 0.012, 0.012)));
    }
    k.paint(Mat::Plank, [0.45, 0.36, 0.26]);
    k.block(v3(-h + 0.1, 0.42, 0.05), v3(h - 0.1, 0.47, 0.42), 0.008);
    k.paint(Mat::Metal, STEEL);
    for x in [-h + 0.4, h - 0.4] {
        k.block(v3(x - 0.03, -0.1, 0.1), v3(x + 0.03, 0.42, 0.36), 0.0);
    }
}

/// Pole with a cloth in one colour.
pub fn flag(k: &mut Kit, h: f32, col: [f32; 3], seed: i32) {
    k.paint(Mat::Metal, [0.80, 0.81, 0.81]);
    k.wear = 0.05;
    k.cone(v3(0.0, -0.3, 0.0), v3(0.0, h, 0.0), 0.05, 0.03, 8, true);
    k.fine(1, |k| {
        k.paint(Mat::Rubber, col);
        let n = 8;
        let p = |i: usize, y: f32| { let u = i as f32 / n as f32; v3(0.05 + u * 1.9, h - 0.1 - y - 0.35 * u * u, 0.16 * (u * 5.5 + seed as f32).sin() * u) };
        for i in 0..n {
            let q = [p(i, 1.3), p(i + 1, 1.3), p(i + 1, 0.0), p(i, 0.0)];
            k.quad(q);
            k.quad([q[1], q[0], q[3], q[2]]);
        }
    });
}

/// Fence of wire mesh along a line on the ground.
pub fn mesh_fence(k: &mut Kit, line: &[Vec2], g: &dyn Fn(f32, f32) -> f32, h: f32) {
    k.foot = -999.0;
    for (s, w) in line.windows(2).enumerate() {
        let l = w[0].distance(w[1]);
        let n = (l / 2.5).ceil().max(1.0) as usize;
        let at = |i: usize| { let p = w[0].lerp(w[1], i as f32 / n as f32); v3(p.x, g(p.x, p.y), p.y) };
        k.paint(Mat::Metal, [0.27, 0.34, 0.30]);
        k.wear = 0.1;
        for i in 0..=n {
            let p = at(i);
            // (the corner has its post already)
            if i > 0 || s == 0 {
                k.cone(p - Vec3::Y * 0.3, p + Vec3::Y * (h + 0.05), 0.03, 0.03, 6, true);
            }
            if i == n {
                break;
            }
            let q = at(i + 1);
            k.fine(1, |k| for y in [0.06, h * 0.5, h] {
                k.cone(p + Vec3::Y * y, q + Vec3::Y * y, 0.009, 0.009, 4, false);
            });
            k.fine(2, |k| {
                for j in 1..12 {
                    let c = p.lerp(q, j as f32 / 12.0);
                    k.cone(c + Vec3::Y * 0.06, c + Vec3::Y * h, 0.004, 0.004, 3, false);
                }
                for j in 1..(h / 0.2) as usize {
                    let y = Vec3::Y * (0.06 + j as f32 * 0.2);
                    k.cone(p + y, q + y, 0.004, 0.004, 3, false);
                }
            });
        }
    }
}
