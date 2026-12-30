//! Parts of a fishing village in a fjord: cabins on piles, quays, racks where
//! fish dries, boats, a church of tarred staves, a light with its keeper's
//! house, a hanging bridge, an arch of rock, falling water.
use super::house::{self, gap, plate, walls, window, Gap, House};
pub use super::iron::tone;
use super::kit::{v3, Kit, Mat};
use super::parts::{self, dice};
use super::winter::sweep;
use crate::places::noise2;
use macroquad::math::Affine3A;
use macroquad::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// In this look gravel is turf, bricks are falling water (see `FJORDS`).
pub const TURF: Mat = Mat::Gravel;
pub const FALLS: Mat = Mat::Brick;
pub const WHITE: [f32; 3] = [0.74, 0.74, 0.70];
pub const RED: [f32; 3] = [0.40, 0.095, 0.07];
pub const OCHRE: [f32; 3] = [0.60, 0.41, 0.17];
pub const GREY: [f32; 3] = [0.47, 0.44, 0.40];
const TAR: [f32; 3] = [0.270, 0.205, 0.155];
const SLATE: [f32; 3] = [0.30, 0.32, 0.34];
const SHINE: [f32; 3] = [0.80, 0.66, 0.0];
const IRON: [f32; 3] = [0.17, 0.18, 0.18];

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn by(x: f32, y: f32, z: f32) -> Affine3A {
    Affine3A::from_translation(v3(x, y, z))
}

fn turn(a: f32) -> Affine3A {
    Affine3A::from_rotation_y(a)
}

/// The corners of a square, half sizes a and b, from the front left one on.
fn ring(a: f32, b: f32, y: f32) -> [Vec3; 4] {
    [v3(-a, y, b), v3(a, y, b), v3(a, y, -b), v3(-a, y, -b)]
}

/// A roof all around: from the eaves (half sizes, height) up to the ring where it ends.
fn skirt(k: &mut Kit, low: (f32, f32, f32), high: (f32, f32, f32), t: f32, roof: (Mat, [f32; 3]), under: [f32; 3]) {
    let (c, q) = (ring(low.0, low.1, low.2), ring(high.0, high.1, high.2));
    let d = Vec3::Y * t;
    for i in 0..4 {
        let j = (i + 1) % 4;
        k.paint(roof.0, roof.1);
        k.quad([c[i], c[j], q[j], q[i]]);
        k.paint(Mat::Plank, under);
        k.quad([q[i] - d, q[j] - d, c[j] - d, c[i] - d]);
        k.quad([c[i] - d, c[j] - d, c[j], c[i]]);
    }
}

/// Deck of boards on piles, along x from 0 to `l`, `w` wide, its top at 0.
/// `bed`: height of the ground there, seen from the deck.
pub fn quay(k: &mut Kit, l: f32, w: f32, bed: &dyn Fn(f32, f32) -> f32, seed: i32) {
    let foot = k.at.translation.y;
    let rows = (w / 2.7).ceil().max(1.0) as i32;
    let n = (l / 2.9).round().max(1.0) as i32;
    k.foot = -999.0;
    for i in 0..=n {
        let x = mix(0.18, l - 0.18, i as f32 / n as f32);
        for j in 0..=rows {
            let z = mix(-w * 0.5 + 0.16, w * 0.5 - 0.16, j as f32 / rows as f32);
            let d = |c: i32| dice(seed * 211 + i * 17 + j, c);
            let low = bed(x, z).min(-0.5) - 0.5;
            k.paint(Mat::Wood, tone([0.34, 0.31, 0.26], 0.8 + 0.4 * d(1)));
            k.cone(v3(x + 0.10 * (d(2) - 0.5), low, z + 0.10 * (d(3) - 0.5)), v3(x, -0.30, z), 0.135 + 0.03 * d(4), 0.125, 9, true);
            // weed up to where the tide comes
            let wet = -foot + 0.35 + 0.15 * d(5);
            if low < wet - 0.6 {
                k.paint(Mat::Wood, [0.10, 0.105, 0.06]);
                k.fine(1, |k| k.cone(v3(x + 0.05 * (d(2) - 0.5), wet - 1.4, z + 0.05 * (d(3) - 0.5)), v3(x, wet, z), 0.187, 0.178, 9, false));
            }
        }
        k.paint(Mat::Plank, tone(GREY, 0.62));
        k.block(v3(x - 0.10, -0.34, -w * 0.5 - 0.10), v3(x + 0.10, -0.13, w * 0.5 + 0.10), 0.012);
        // struts across, where it stands high
        if i % 2 == 0 && bed(x, w * 0.5) < -1.8 {
            k.paint(Mat::Plank, tone(GREY, 0.52));
            k.bar(v3(x + 0.15, -0.45, -w * 0.5 + 0.2), v3(x + 0.15, -0.45 - (w - 0.4).min(1.6), -w * 0.5 + 0.2 + (w - 0.4).min(3.2)), 0.05, 0.15);
        }
    }
    for j in 0..=rows {
        let z = mix(-w * 0.5 + 0.16, w * 0.5 - 0.16, j as f32 / rows as f32);
        k.paint(Mat::Plank, tone(GREY, 0.6));
        k.block(v3(0.0, -0.132, z - 0.07), v3(l, -0.045, z + 0.07), 0.0);
    }
    boards(k, l, w, seed);
}

/// Old paving of a quay: long blocks of granite in rows, no two of one size,
/// sunk under what was put on them, some mended with concrete.
pub fn paving(k: &mut Kit, a: f32, b: f32) {
    // moss and earth between the setts; further off it is one floor
    k.paint(Mat::Gravel, [0.20, 0.22, 0.13]);
    k.block(v3(-a + 0.05, -0.36, -b + 0.05), v3(a - 0.05, -0.024, b - 0.05), 0.0);
    k.paint(Mat::Concrete, STONE);
    k.fine(8, |k| k.block(v3(-a + 0.12, -0.20, -b + 0.12), v3(a - 0.12, -0.0165, b - 0.12), 0.0));
    // kerb
    k.paint(Mat::Concrete, tone(STONE, 0.86));
    for s in [-1.0f32, 1.0] {
        for i in 0..11 {
            let d = |c: i32| 0.012 * dice(9400 + i * 2 + s as i32, c);
            let (l, m) = (2.0 * a / 11.0, 2.0 * (b - 0.3) / 11.0);
            let (x, z) = (-a + l * i as f32, -b + 0.3 + m * i as f32);
            k.block(v3(x + 0.006, -0.30, (s * b).min(s * (b - 0.3))), v3(x + l - 0.006, -d(1), (s * b).max(s * (b - 0.3))), 0.02);
            k.block(v3((s * a).min(s * (a - 0.3)), -0.30, z + 0.006), v3((s * a).max(s * (a - 0.3)), -d(2), z + m - 0.006), 0.02);
        }
    }
    let (a, b) = (a - 0.31, b - 0.31);
    // (one stands on the floor, the setts are for the eye)
    k.sharp = true;
    let rows = (2.0 * b / 0.27).round() as i32;
    let deep = 2.0 * b / rows as f32;
    k.fine(7, |k| for row in 0..rows {
        let z = -b + deep * row as f32;
        let (mut x, mut i) = (-a, 0);
        while x < a - 0.01 {
            let d = |c: i32| dice(9200 + row * 97 + i, c);
            let l = if i == 0 { 0.16 + 0.24 * d(1) } else { 0.30 + 0.17 * d(1) };
            let to = if a - x - l < 0.2 { a } else { x + l };
            let p = vec2((x + to) * 0.5, z);
            // carts and boots have worn a way from the quay to the shore path
            let worn = smooth(2.2, 0.4, (p.y - 0.35 * p.x + 1.0).abs() + 0.8 * noise2(p.x / 2.0, p.y / 2.0, 41.0));
            let grime = 0.5 + 0.5 * noise2(p.x / 2.7, p.y / 2.7, 42.0);
            let cool = d(4) - 0.5;
            let t = (0.72 + 0.40 * d(3)) * (0.86 + 0.20 * worn) * (0.82 + 0.26 * grime);
            k.paint(Mat::Concrete, [(STONE[0] + 0.03 * cool) * t, STONE[1] * t, (STONE[2] - 0.03 * cool) * t]);
            // (hardly uneven: one walks here)
            let y = -0.010 * d(5) * (1.0 - 0.6 * worn) - 0.004;
            k.block(v3(x + 0.010, -0.06, z + 0.010 + 0.006 * d(6)), v3(to - 0.010, y, z + deep - 0.010 - 0.006 * d(7)), 0.0);
            x = to;
            i += 1;
        }
    });
    k.sharp = false;
    // scales where fish is cleaned, bits of twine
    k.fine(1, |k| for i in 0..260 {
        let d = |c: i32| dice(9700 + i, c);
        let (c, r) = ([(-5.0f32, -4.3f32), (4.8, -4.0), (-6.4, 1.4)][i as usize % 3], 1.7 * d(1));
        let (s, e) = (TAU * d(2)).sin_cos();
        let q = v3(c.0 + e * r, 0.0005, c.1 + s * r * 0.8);
        if i % 9 == 0 {
            k.paint(Mat::Plaster, [[0.10, 0.24, 0.27], [0.62, 0.27, 0.07]][(d(3) * 1.99) as usize]);
            k.bar(q, q + v3(0.22 * d(4) - 0.11, 0.0, 0.22 * d(5) - 0.11), 0.008, 0.006);
        } else {
            k.paint(Mat::Metal, tone([0.62, 0.64, 0.66], 0.6 + 0.5 * d(3)));
            k.wear = 0.0;
            let h = 0.010 + 0.012 * d(4);
            k.block(q - v3(h, 0.004, h * 0.7), q + v3(h, 0.0015, h * 0.7), 0.0);
        }
    });
}
/// A face that looks down, hidden in what stands over water: houses are made for solid
/// ground and have none, so the room below them would count as filled.
pub fn under(k: &mut Kit, x: (f32, f32), z: (f32, f32), y: f32) {
    k.quad([v3(x.0, y, z.0), v3(x.1, y, z.0), v3(x.1, y, z.1), v3(x.0, y, z.1)]);
}
/// Granite of the setts.
const STONE: [f32; 3] = [0.262, 0.296, 0.332];

/// Boards across, worn by feet and weather, some of them mended.
fn boards(k: &mut Kit, l: f32, w: f32, seed: i32) {
    let m = (l / 0.21) as i32;
    let e = l / m as f32;
    for i in 0..m {
        let d = |c: i32| dice(seed * 977 + i, 80 + c);
        let t = if d(1) < 0.07 { 1.22 } else { 0.70 + 0.32 * d(2) + 0.12 * noise2(i as f32 * 0.16, seed as f32, 3.0) };
        k.paint(Mat::Wood, [GREY[0] * t, GREY[1] * t, GREY[2] * t * 0.98]);
        let x = e * i as f32;
        k.fine(7, |k| k.block(v3(x + 0.007, -0.046, -w * 0.5 - 0.07 * d(3)), v3(x + e - 0.007, -0.008 * d(4), w * 0.5 + 0.07 * d(5)), 0.0));
    }
    // (one can stand on it)
    k.paint(Mat::Wood, tone(GREY, 0.80));
    k.block(v3(0.0, -0.028, -w * 0.5), v3(l, -0.012, w * 0.5), 0.0);
}

/// Posts to tie boats to, tyres before the edge; along x at z = `z`.
pub fn fenders(k: &mut Kit, l: f32, z: f32, seed: i32) {
    let s = z.signum();
    let n = (l / 5.6) as i32;
    for i in 0..n {
        let x = l * (i as f32 + 0.5) / n as f32;
        let d = |c: i32| dice(seed * 131 + i, c);
        k.paint(Mat::Wood, tone([0.33, 0.30, 0.26], 0.9 + 0.3 * d(1)));
        k.cone(v3(x, -0.9, z + s * 0.16), v3(x, 0.72 + 0.12 * d(2), z + s * 0.16), 0.125, 0.12, 9, true);
        if d(3) < 0.75 {
            k.fine(1, |k| {
                k.paint(Mat::Metal, [0.045, 0.045, 0.047]);
                k.wear = 0.05;
                tyre(k, v3(x + 1.4, -0.72, z + s * 0.23), 0.36);
                k.paint(Mat::Plank, [0.36, 0.31, 0.22]);
                k.cone(v3(x + 1.4, -0.42, z + s * 0.23), v3(x + 1.4, 0.0, z + s * 0.08), 0.014, 0.014, 4, false);
            });
        }
    }
}

/// A tyre that hangs, seen along z.
fn tyre(k: &mut Kit, c: Vec3, r: f32) {
    k.lathe(c - Vec3::Z * 0.09, Vec3::Z, &[(r * 0.58, 0.02), (r * 0.92, 0.0), (r, 0.05), (r, 0.13), (r * 0.92, 0.18), (r * 0.58, 0.16), (r * 0.58, 0.02)], 14);
}

/// How a house of the village looks.
#[derive(Clone, Copy)]
pub struct Cabin {
    /// half its width and depth
    pub a: f32,
    pub b: f32,
    pub eaves: f32,
    pub col: [f32; 3],
    pub turf: bool,
    pub seed: i32,
}

/// Wooden house, its ridge along z, a door to z; its floor is at 0.
pub fn cabin(k: &mut Kit, c: &Cabin, stone: f32) {
    let d = |i: i32| dice(c.seed, 700 + i);
    let (a, b, e) = (c.a, c.b, c.eaves);
    let two = e > 4.0;
    let win = |m: f32, y: f32| gap(m, 0.95, y, 1.15, 0.0);
    let door = a * 2.0 * if d(1) < 0.5 { 0.27 } else { 0.73 };
    let mut front = vec![gap(door, 1.0, 0.0, 2.1, 0.0), win(2.0 * a - door, 0.95)];
    let mut back = vec![win(a * 0.62, 0.95), win(a * 1.38, 0.95)];
    if two {
        front.extend([win(a * 0.62, 3.5), win(a * 1.38, 3.5)]);
        back.extend([win(a * 0.62, 3.5), win(a * 1.38, 3.5)]);
    } else {
        front.push(gap(a, 0.8, e + 0.15, 0.95, 0.0));
        back.push(gap(a, 0.8, e + 0.15, 0.95, 0.0));
    }
    let n = ((2.0 * b) / 2.9) as usize;
    let mut side: Vec<Gap> = (0..n).map(|i| win(2.0 * b * (i as f32 + 0.5) / n as f32, 0.95)).collect();
    if two {
        side.extend((0..n).map(|i| win(2.0 * b * (i as f32 + 0.5) / n as f32, 3.5)));
    }
    let ridge = e + a * if c.turf { 0.62 } else { 0.86 };
    let trim = if c.col[0] > 0.7 { tone([0.30, 0.36, 0.33], 1.0) } else { WHITE };
    let h = House { a, b, base: 0.16, eaves: e, ridge, over: (0.38, 0.42), wall: (Mat::Wood, c.col), stone: if stone < -0.2 { (Mat::Stone, [0.42, 0.42, 0.41]) } else { (Mat::Plank, tone(GREY, 0.6)) }, roof: if c.turf { (TURF, [0.30, 0.33, 0.17]) } else { (Mat::Shingle, SLATE) }, wood: trim, shutter: None, logs: false, open: false, gaps: [&front, &side, &back, &side], seed: c.seed };
    house::house(k, &h, stone);
    // boards at the corners
    k.paint(Mat::Wood, trim);
    for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        for (x, z, w, d) in [(a - 0.075, b + 0.013, 0.075, 0.013), (a + 0.013, b - 0.049, 0.013, 0.075)] {
            k.cube(v3(sx * x, (e + 0.10) * 0.5 + 0.04, sz * z), v3(2.0 * w, e - 0.18, 2.0 * d), 0.004);
        }
    }
    let slope = (ridge - e) / a;
    let l = (1.0 + slope * slope).sqrt();
    let top = |x: f32| ridge - slope * x.abs() + 0.12 * l;
    // chimney
    let (x, z) = (a * 0.30, -b * 0.35);
    k.paint(Mat::Stone, [0.44, 0.42, 0.40]);
    k.block(v3(x - 0.32, top(x + 0.32) - 0.12, z - 0.32), v3(x + 0.32, ridge + 0.95, z + 0.32), 0.02);
    k.paint(Mat::Concrete, [0.40, 0.40, 0.39]);
    k.block(v3(x - 0.40, ridge + 0.95, z - 0.40), v3(x + 0.40, ridge + 1.04, z + 0.40), 0.015);
    if c.turf {
        sod(k, (a + 0.38, b + 0.42), &top, c.seed);
    }
    // a lamp beside the door
    let lx = door - a + if door > a { -0.95 } else { 0.95 };
    k.fine(1, |k| {
        k.paint(Mat::Metal, IRON);
        k.wear = 0.2;
        k.bar(v3(lx, 2.18, b), v3(lx, 2.24, b + 0.22), 0.03, 0.03);
    });
    super::ranch::bulb(k, v3(lx, 2.25, b + 0.22), 1.6);
}

/// Grass on a roof, and the log that keeps the turf from sliding.
fn sod(k: &mut Kit, (a, b): (f32, f32), top: &dyn Fn(f32) -> f32, seed: i32) {
    for s in [-1.0f32, 1.0] {
        k.paint(Mat::Plank, tone(GREY, 0.7));
        k.cone(v3(s * (a - 0.06), top(a) + 0.07, -b), v3(s * (a - 0.06), top(a) + 0.07, b), 0.085, 0.08, 7, true);
    }
    k.sheet = 1;
    let n = (a * b * 4.0 * 5.0) as i32;
    for i in 0..n {
        let d = |c: i32| dice(seed * 5003 + i, 400 + c);
        let (x, z) = (mix(-a + 0.18, a - 0.18, d(1)), mix(-b + 0.05, b - 0.05, d(2)));
        let dry = smooth(-0.3, 0.5, noise2(x / 1.4, z / 1.4 + seed as f32, 7.0) + 0.6 * (d(3) - 0.5));
        let t = 0.75 + 0.4 * d(4);
        let up = v3(x.signum() * 0.5, 1.0, 0.0).normalize();
        let from = k.t.len();
        parts::tussock(k, v3(x, top(x), z), (0.22, 0.20 + 0.20 * d(5)), 7, seed * 77 + i, up, [mix(0.52, 0.88, dry) * t, mix(0.68, 0.62, dry) * t, mix(0.42, 0.75, dry) * t]);
        k.t[from..].iter_mut().for_each(|t| t.reach = if d(6) < 0.5 { 1 } else { 2 });
    }
    (k.lod, k.solid) = (0, true);
}

/// Half sizes of the hall where fish is landed; one flies through it along z.
pub const LANDING: (f32, f32) = (5.6, 10.5);

/// Hall on the quay, its ridge along z, open at both gables; the floor is at 0.
pub fn fish_hall(k: &mut Kit, seed: i32) {
    let (a, b) = LANDING;
    let gate = [gap(a, 5.4, 0.0, 4.3, 0.0), gap(a, 1.5, 6.3, 1.5, 0.0)];
    let win: Vec<Gap> = (0..5).map(|i| gap(2.1 + 4.2 * i as f32, 1.5, 1.7, 1.4, 0.0)).collect();
    let h = House { a, b, base: 0.16, eaves: 5.3, ridge: 9.4, over: (0.45, 0.7), wall: (Mat::Wood, tone(RED, 1.02)), stone: (Mat::Plank, tone(GREY, 0.6)), roof: (Mat::Sheet, [0.42, 0.43, 0.42]), wood: WHITE, shutter: None, logs: false, open: true, gaps: [&gate, &win, &gate, &win], seed };
    house::house(k, &h, -0.03);
    // frames inside
    for i in 0..5 {
        let z = -b + 2.1 + 4.2 * i as f32;
        k.paint(Mat::Plank, tone(GREY, 0.95));
        for s in [-1.0f32, 1.0] {
            k.block(v3((s * 4.95).min(s * 5.17), 0.0, z + 1.99), v3((s * 4.95).max(s * 5.17), 5.0, z + 2.21), 0.012);
        }
        if i < 4 {
            k.block(v3(-5.18, 4.98, z + 1.99), v3(5.18, 5.22, z + 2.21), 0.012);
        }
        if i < 4 {
            super::ranch::bulb(k, v3(0.0, 4.98, z + 2.1), 4.6);
        }
    }
    // the beam for the hoist over the seaward gate
    k.paint(Mat::Metal, IRON);
    k.wear = 0.5;
    k.girder(v3(0.0, 8.35, b - 0.3), v3(0.0, 8.35, b + 2.0), 0.16, 0.24);
    k.fine(1, |k| {
        k.cone(v3(0.0, 8.2, b + 1.75), v3(0.0, 6.5, b + 1.75), 0.02, 0.02, 5, false);
        k.block(v3(-0.08, 6.2, b + 1.68), v3(0.08, 6.5, b + 1.82), 0.02);
    });
}

/// Shed for a boat at the shore: grey boards, turf, open to z.
pub fn boathouse(k: &mut Kit, seed: i32) {
    let (a, b) = (2.3, 3.9);
    let gate = [gap(a, 3.2, 0.0, 2.35, 0.0)];
    let col = tone(GREY, 0.75 + 0.25 * dice(seed, 1));
    let h = House { a, b, base: 0.35, eaves: 2.35, ridge: 4.0, over: (0.3, 0.35), wall: (Mat::Wood, col), stone: (Mat::Stone, [0.44, 0.43, 0.41]), roof: (TURF, [0.30, 0.32, 0.17]), wood: tone(GREY, 0.7), shutter: None, logs: false, open: true, gaps: [&gate, &[], &[], &[]], seed };
    house::house(k, &h, -1.6);
    let slope = (4.0 - 2.35) / a;
    let l = (1.0f32 + slope * slope).sqrt();
    sod(k, (a + 0.3, b + 0.35), &|x: f32| 4.0 - slope * x.abs() + 0.12 * l, seed);
}

/// Rack where fish dries in the wind: poles crossed at the top, along x; one
/// flies through below. `g`: height of the ground, seen from its foot.
pub const RACK: (f32, f32) = (3.4, 6.2);

pub fn rack(k: &mut Kit, l: f32, g: &dyn Fn(f32, f32) -> f32, full: f32, seed: i32) {
    let (w, h) = RACK;
    let n = (l / 2.8).round() as i32;
    let side = |y: f32| w * (1.0 - y / (h - 0.45));
    let old = |d: f32| tone([0.45, 0.42, 0.37], 0.75 + 0.45 * d);
    for i in 0..=n {
        let x = l * i as f32 / n as f32;
        for s in [-1.0f32, 1.0] {
            let d = |c: i32| dice(seed * 97 + i * 2 + (s > 0.0) as i32, c);
            k.paint(Mat::Wood, old(d(1)));
            let low = g(x, s * w).min(0.3) - 0.35;
            let f = |y: f32| v3(x + s * 0.075, y, s * side(y));
            k.cone(f(low), f(h + 0.25 * d(2)), 0.095, 0.06, 7, true);
        }
        k.paint(Mat::Plank, old(dice(seed + i, 3)));
        let y = 4.15;
        k.bar(v3(x, y, -side(y) - 0.25), v3(x, y, side(y) + 0.25), 0.09, 0.11);
    }
    // poles along it, fish over them
    let mut rows: Vec<(f32, f32)> = Vec::new();
    for s in [-1.0f32, 1.0] {
        rows.extend([1.75f32, 2.75, 3.75, 4.75].map(|y| (s * (side(y) + 0.10), y)));
        rows.push((s * 0.48, 4.27));
    }
    rows.push((0.0, h - 0.35));
    for (r, (z, y)) in rows.iter().enumerate() {
        let d = |c: i32| dice(seed * 61 + r as i32, 20 + c);
        k.paint(Mat::Plank, old(d(1)));
        k.cone(v3(-0.5 - 0.4 * d(2), *y, *z), v3(l + 0.4 + 0.5 * d(3), *y, *z), 0.045, 0.04, 6, true);
        if d(4) > full || *y > h - 0.5 {
            continue;
        }
        let m = (l / 0.24) as i32;
        k.fine(1, |k| {
            k.sharp = true;
            let solid = std::mem::replace(&mut k.solid, false);
            for i in 0..m {
                let q = |c: i32| dice(seed * 4001 + r as i32 * 257 + i, 30 + c);
                if q(1) > 0.88 {
                    continue;
                }
                let x = 0.12 + 0.24 * i as f32 + 0.05 * q(2);
                let long = 0.46 + 0.22 * q(3);
                let t = 0.8 + 0.5 * q(4);
                k.paint(Mat::Plank, [0.50 * t, 0.43 * t, 0.31 * t]);
                for e in [-1.0f32, 1.0] {
                    k.within(by(x, *y + 0.02, z + e * 0.055) * Affine3A::from_rotation_x(e * (0.05 + 0.12 * q(5))) * turn(q(6) * 2.0), |k| {
                        k.block(v3(-0.055, -long, -0.022), v3(0.055, -0.05, 0.022), 0.0);
                    });
                }
            }
            k.solid = solid;
            k.sharp = false;
        });
    }
}

/// Church of staves with a gallery around it, roofs over roofs, tarred black.
/// Its ridge runs along z, the door looks to z.
pub fn church(k: &mut Kit, low: f32) {
    let tar = |t: f32| (Mat::Wood, tone(TAR, t));
    let roof = (Mat::Plank, tone(TAR, 0.62));
    let bark = tone(TAR, 0.8);
    k.paint(Mat::Stone, [0.40, 0.40, 0.39]);
    k.block(v3(-5.3, low, -7.6), v3(5.3, 0.0, 7.6), 0.04);
    k.block(v3(-2.7, low, -12.3), v3(2.7, 0.0, -7.55), 0.04);
    // gallery: low walls of staves, small arches over them
    let arch = |l: f32, door: bool| -> Vec<Gap> {
        let n = (l / 1.12).floor();
        (0..n as i32).map(|i| gap(l * (i as f32 + 0.5) / n, 0.72, 1.15, 1.05, 0.34)).filter(|g| !door || ((g.x0 + g.x1) * 0.5 - l * 0.5).abs() > 1.35).chain(door.then_some(gap(l * 0.5, 1.7, 0.02, 2.35, 0.7))).collect()
    };
    let (ga, gb) = (4.9f32, 7.2f32);
    let (f, s) = (arch(2.0 * ga, true), arch(2.0 * gb, false));
    let b = arch(2.0 * ga, false).into_iter().filter(|g| ((g.x0 + g.x1) * 0.5 - ga).abs() > 3.1).collect::<Vec<_>>();
    k.paint(tar(1.25).0, tar(1.25).1);
    walls(k, ga, gb, 0.14, [&f, &s, &b, &s], 0.0, 0.0, &|_, _| 2.62, None);
    skirt(k, (ga + 0.45, gb + 0.45, 2.55), (3.35, 5.75, 4.15), 0.12, roof, bark);
    // nave
    k.paint(tar(1.0).0, tar(1.0).1);
    let (na, nb) = (3.4f32, 5.8f32);
    let up = |l: f32| (0..(l / 1.7) as i32).map(|i| gap(l * (i as f32 + 0.5) / ((l / 1.7) as i32) as f32, 0.42, 5.1, 0.62, 0.2)).collect::<Vec<_>>();
    let (e, r) = (6.6f32, 12.0f32);
    let slope = (r - e) / na;
    let door = [gap(na, 1.5, 0.02, 2.6, 0.7)];
    let sides = up(2.0 * nb);
    walls(k, na, nb, 0.24, [&door, &sides, &[], &sides], 0.0, 0.0, &|i, x| if i % 2 == 0 { e + slope * (na - (x - na).abs()) - 0.05 } else { e - 0.02 }, None);
    k.within(by(-na, 0.0, nb), |k| window(k, &Gap { y1: 2.55, arch: 0.0, ..door[0] }, tone(TAR, 1.6), None, true, 3));
    // (dark behind the small openings)
    k.paint(Mat::Glass, [0.5, 0.5, 0.9]);
    for s in [-1.0f32, 1.0] {
        let x = s * (na - 0.15);
        let q = [v3(x, 5.0, -s * (0.3 - nb)), v3(x, 5.0, s * (0.3 - nb)), v3(x, 5.95, s * (0.3 - nb)), v3(x, 5.95, -s * (0.3 - nb))];
        k.quad(q);
    }
    let gabled = |k: &mut Kit, a: f32, z0: f32, z1: f32, e: f32, r: f32, over: f32| {
        let slope = (r - e) / a;
        let y = |x: f32| r - slope * x.abs() + 0.14;
        let x = a + over;
        for s in [1.0f32, -1.0] {
            k.paint(roof.0, roof.1);
            let (z0, z1) = if s > 0.0 { (z0, z1) } else { (z1, z0) };
            plate(k, [v3(s * x, y(x), z1), v3(s * x, y(x), z0), v3(0.0, y(0.0), z0), v3(0.0, y(0.0), z1)], 0.12, (Mat::Plank, bark));
        }
        k.paint(Mat::Plank, tone(TAR, 0.9));
        k.block(v3(-0.09, y(0.0) - 0.06, z0 - 0.05), v3(0.09, y(0.0) + 0.16, z1 + 0.05), 0.02);
        y(0.0)
    };
    let ridge = gabled(k, na, -nb - 0.55, nb + 0.55, e, r, 0.5);
    // chancel, a gallery roof of its own
    k.within(by(0.0, 0.0, -9.4), |k| {
        k.paint(tar(1.05).0, tar(1.05).1);
        let (a, b) = (2.1f32, 2.5f32);
        let g = up(2.0 * b);
        let g: Vec<Gap> = g.iter().map(|g| Gap { y0: g.y0 - 1.4, y1: g.y1 - 1.4, ..*g }).collect();
        walls(k, a, b, 0.2, [&[], &g, &[], &g], 0.0, 0.0, &|i, x| if i % 2 == 0 { 4.9 + 1.6 * (a - (x - a).abs()) - 0.05 } else { 4.88 }, None);
        k.paint(Mat::Glass, [0.5, 0.5, 0.2]);
        for s in [-1.0f32, 1.0] {
            let x = s * (a - 0.13);
            k.quad([v3(x, 3.6, -s * (0.25 - b)), v3(x, 3.6, s * (0.25 - b)), v3(x, 4.55, s * (0.25 - b)), v3(x, 4.55, -s * (0.25 - b))]);
        }
        gabled(k, a, -b - 0.45, b + 0.9, 4.9, 4.9 + 1.6 * a, 0.42);
    });
    // turret over the ridge, two roofs, the spire
    k.paint(tar(1.1).0, tar(1.1).1);
    let t = 1.45f32;
    let bell: Vec<Gap> = [0.85f32, 2.05].iter().map(|x| gap(*x, 0.62, 13.0, 1.15, 0.31)).collect();
    walls(k, t, t, 0.14, [&bell, &bell, &bell, &bell], 0.0, 10.6, &|_, _| 14.75, None);
    skirt(k, (t + 0.45, t + 0.45, 14.6), (0.95, 0.95, 16.0), 0.1, roof, bark);
    k.paint(tar(1.1).0, tar(1.1).1);
    walls(k, 0.95, 0.95, 0.12, [&[], &[], &[], &[]], 0.0, 15.7, &|_, _| 17.0, None);
    skirt(k, (1.3, 1.3, 16.9), (0.55, 0.55, 18.6), 0.1, roof, bark);
    skirt(k, (0.55, 0.55, 18.6), (0.03, 0.03, 22.2), 0.05, roof, bark);
    k.paint(Mat::Metal, [0.30, 0.25, 0.14]);
    k.wear = 0.3;
    k.cone(v3(0.0, 22.0, 0.0), v3(0.0, 23.4, 0.0), 0.04, 0.02, 6, true);
    k.lathe(v3(0.0, 22.25, 0.0), Vec3::Y, &[(0.0, 0.0), (0.12, 0.10), (0.0, 0.22)], 8);
    k.block(v3(-0.36, 22.9, -0.025), v3(0.36, 22.95, 0.025), 0.0);
    // carved heads at the ends of the ridges look out over the fjord
    for (y, z, s, m) in [(ridge, nb + 0.5, 1.0f32, 1.0f32), (ridge, -nb - 0.5, -1.0, 1.0), (4.9 + 1.6 * 2.1 + 0.14, -12.3, -1.0, 0.75)] {
        let p = [(0.0f32, 0.0f32), (0.35, 0.45), (0.55, 0.95), (0.62, 1.45), (0.85, 1.75), (1.25, 1.72)];
        k.paint(Mat::Plank, tone(TAR, 1.1));
        for (i, w) in p.windows(2).enumerate() {
            let e = [0.24, 0.21, 0.18, 0.20, 0.13][i] * m;
            k.bar(v3(0.0, y + (w[0].1 - 0.08) * m, z + s * w[0].0 * m), v3(0.0, y + (w[1].1 + 0.02) * m, z + s * w[1].0 * m), 0.09 * m, e);
        }
    }
}

/// The light on the island: a square tower of white boards on a foot of stone
/// with a lantern of iron, and the keeper's house against it.
pub fn beacon(k: &mut Kit, low: f32) {
    k.paint(Mat::Stone, [0.50, 0.50, 0.48]);
    k.block(v3(-2.9, low, -2.9), v3(2.9, 1.1, 2.9), 0.05);
    let half = |y: f32| 2.45 - 0.085 * (y - 1.1);
    let h = 12.2f32;
    let from = k.v.len();
    for i in 0..4 {
        k.within(turn(FRAC_PI_2 * i as f32), |k| {
            let c = |s: f32, y: f32| v3(s * half(y), y, half(y));
            k.paint(Mat::Wood, WHITE);
            for j in 0..4 {
                let (y0, y1) = (mix(1.1, h, j as f32 / 4.0), mix(1.1, h, (j + 1) as f32 / 4.0));
                k.quad([c(-1.0, y0), c(1.0, y0), c(1.0, y1), c(-1.0, y1)]);
            }
            k.paint(Mat::Plank, tone(WHITE, 0.93));
            for s in [-1.0f32, 1.0] {
                k.bar(c(s, 1.1) + v3(-s * 0.08, 0.0, 0.012), c(s, h) + v3(-s * 0.08, 0.0, 0.012), 0.17, 0.05);
            }
            // windows one over the other, smaller higher up
            for (y, w) in [(3.0f32, 0.55f32), (6.2, 0.48), (9.3, 0.42)] {
                if i == 1 && y < 6.5 || i == 3 && y < 4.0 {
                    continue;
                }
                let z = half(y) + 0.05;
                k.paint(Mat::Wood, [0.20, 0.27, 0.24]);
                k.block(v3(-w - 0.12, y - 0.12, z - 0.20), v3(w + 0.12, y + 1.42, z + 0.03), 0.01);
                k.paint(Mat::Glass, [0.5, 0.5, if y > 6.0 { 0.9 } else { 0.2 }]);
                k.quad([v3(-w, y, z + 0.036), v3(w, y, z + 0.036), v3(w, y + 1.3, z + 0.036), v3(-w, y + 1.3, z + 0.036)]);
                k.paint(Mat::Wood, WHITE);
                k.fine(1, |k| {
                    k.block(v3(-0.025, y, z + 0.03), v3(0.025, y + 1.3, z + 0.06), 0.0);
                    k.block(v3(-w, y + 0.62, z + 0.032), v3(w, y + 0.67, z + 0.056), 0.0);
                });
            }
        });
    }
    k.weather(from, Mat::Wood, 1.1, h);
    // cornice, gallery, lantern
    let e = half(h);
    k.paint(Mat::Plank, tone(WHITE, 0.95));
    k.block(v3(-e - 0.22, h - 0.05, -e - 0.22), v3(e + 0.22, h + 0.20, e + 0.22), 0.02);
    k.paint(Mat::Metal, [0.13, 0.15, 0.145]);
    k.wear = 0.35;
    k.block(v3(-e - 0.62, h + 0.20, -e - 0.62), v3(e + 0.62, h + 0.33, e + 0.62), 0.02);
    let g = e + 0.55;
    k.fine(1, |k| for i in 0..4 {
        k.within(turn(FRAC_PI_2 * i as f32), |k| {
            for j in 0..6 {
                let x = mix(-g, g, j as f32 / 6.0);
                k.cone(v3(x, h + 0.3, g), v3(x, h + 1.36, g), 0.018, 0.018, 5, false);
            }
            for y in [0.62f32, 0.98, 1.34] {
                k.cone(v3(-g, h + y, g), v3(g, h + y, g), 0.016, 0.016, 5, false);
            }
        });
    });
    k.lathe(v3(0.0, h + 0.32, 0.0), Vec3::Y, &[(1.14, 0.0), (1.14, 0.75), (1.02, 0.80), (0.0, 0.80)], 8);
    k.paint(Mat::Glass, [0.5, 0.5, 0.2]);
    k.lathe(v3(0.0, h + 1.1, 0.0), Vec3::Y, &[(0.98, 0.0), (0.98, 1.65)], 8);
    // (the lamp shows on the panes)
    k.paint(Mat::Rubber, SHINE);
    for i in 0..8 {
        let a = TAU * (i as f32 + 0.5) / 8.0;
        k.within(turn(a), |k| {
            let r = 0.98 * (PI / 8.0).cos() + 0.012;
            k.quad([v3(-0.24, h + 1.45, r), v3(0.24, h + 1.45, r), v3(0.24, h + 2.40, r), v3(-0.24, h + 2.40, r)]);
        });
    }
    let q = k.at.transform_point3(v3(0.0, h + 1.9, 0.0));
    k.lamps.push((q, 6.0));
    k.paint(Mat::Metal, [0.13, 0.15, 0.145]);
    for i in 0..8 {
        let (s, c) = (TAU * i as f32 / 8.0).sin_cos();
        k.cone(v3(s * 1.0, h + 1.05, c * 1.0), v3(s * 1.0, h + 2.8, c * 1.0), 0.035, 0.035, 5, false);
    }
    k.paint(Mat::Metal, [0.22, 0.36, 0.30]);
    k.lathe(v3(0.0, h + 2.72, 0.0), Vec3::Y, &[(0.0, 0.0), (1.22, 0.0), (1.22, 0.10), (0.86, 0.52), (0.36, 0.84), (0.14, 0.92), (0.14, 1.12), (0.22, 1.24), (0.0, 1.42)], 16);
    k.paint(Mat::Metal, IRON);
    k.cone(v3(0.0, h + 4.0, 0.0), v3(0.0, h + 5.3, 0.0), 0.025, 0.012, 5, true);
}

/// Hull with a sheer line: half length, half width, side over the water, depth.
/// Returns the height of its side at x.
fn hull(k: &mut Kit, l: f32, w: f32, up: f32, deep: f32, col: [f32; 3]) -> impl Fn(f32) -> (f32, f32) + use<> {
    let edge = move |x: f32| {
        let t = x / l;
        (up * (1.0 + 0.85 * t.max(0.0).powi(2) + 0.22 * t.min(0.0).powi(2)), (w * (1.0 - t.max(0.0).powf(2.7)) * (1.0 - 0.34 * (-t).max(0.0).powf(2.4))).max(0.03))
    };
    let shape = |x: f32, e: f32| {
        let t = x / l;
        let (y, w) = edge(x);
        let w = (w - e).max(0.012);
        let keel = -deep * (1.0 - t.max(0.0).powi(5) * 1.25) + e;
        let full = 1.0 - 0.30 * t.max(0.0).powi(2);
        // (at the stem the keel comes up out of the water)
        let bilge = if keel > 0.0 { keel * 1.1 } else { keel * 0.55 };
        let line = (bilge + 0.03).max(0.10);
        vec![v3(x, y, -w), v3(x, y * 0.5, -w * 0.985 * full.powf(0.5)), v3(x, line, -w * 0.93 * full), v3(x, bilge, -w * 0.62 * full), v3(x, keel, -(w * 0.3).min(0.05)), v3(x, keel, (w * 0.3).min(0.05)), v3(x, bilge, w * 0.62 * full), v3(x, line, w * 0.93 * full), v3(x, y * 0.5, w * 0.985 * full.powf(0.5)), v3(x, y, w)]
    };
    let xs: Vec<f32> = (0..=14).map(|i| -l + 2.0 * l * (i as f32 / 14.0).powf(0.92)).collect();
    let rings: Vec<Vec<Vec3>> = xs.iter().map(|x| shape(*x, 0.0)).collect();
    let paint = |j: usize| match j { 0 | 8 => (Mat::Plank, col), 1 | 7 => (Mat::Plank, tone(col, 0.94)), _ => (Mat::Plank, [0.30, 0.085, 0.06]) };
    k.foot = -999.0;
    parts::hull(k, &rings, false, |_, j| Some(paint(j)));
    k.paint(Mat::Plank, tone(col, 0.92));
    let v: Vec<u32> = rings[0].iter().map(|p| k.vert(*p, -Vec3::X)).collect();
    for j in 1..v.len() - 1 {
        k.tri([v[0], v[j], v[j + 1]]);
    }
    // (bulkheads for whoever counts roofs and ceilings: `under`)
    for x in xs.windows(2) {
        let w = edge(x[0]).1.min(edge(x[1]).1) * 0.96;
        under(k, (x[0], x[1]), (-w, w), up * 0.35);
        under(k, (x[0], x[1]), (-w, w), up * 0.36);
        under(k, (x[0], x[1]), (-w, w), up * 0.37);
    }
    // bulwark inside, deck, rail and a rubbing strake
    let deck = move |x: f32| edge(x).0 - 0.42 * up.min(1.0);
    for s in [-1.0f32, 1.0] {
        for (a, b) in xs.windows(2).map(|x| (x[0], x[1])) {
            let p = |x: f32, y: f32| v3(x, y, s * (edge(x).1 - 0.07).max(0.01));
            k.paint(Mat::Plank, tone(WHITE, 0.82));
            let q = [p(a, deck(a) - 0.02), p(b, deck(b) - 0.02), p(b, edge(b).0), p(a, edge(a).0)];
            // (at the bow both sides meet)
            if edge(b).1 > 0.12 {
                k.quad(if s < 0.0 { q } else { [q[1], q[0], q[3], q[2]] });
            }
            k.paint(Mat::Plank, tone(GREY, 0.75));
            let r = |x: f32, y: f32, o: f32| v3(x, y, s * (edge(x).1 + o));
            k.bar(r(a, edge(a).0 + 0.02, -0.035), r(b, edge(b).0 + 0.02, -0.035), 0.12, 0.05);
            k.paint(Mat::Plank, tone(col, 0.55));
            k.bar(r(a, edge(a).0 * 0.72, 0.005), r(b, edge(b).0 * 0.72, 0.005), 0.05, 0.09);
        }
    }
    k.paint(Mat::Plank, [0.40, 0.36, 0.30]);
    for x in xs.windows(2) {
        let p = |x: f32, s: f32| v3(x, deck(x), s * (edge(x).1 - 0.05).max(0.01));
        k.quad([p(x[0], 1.0), p(x[1], 1.0), p(x[1], -1.0), p(x[0], -1.0)]);
    }
    move |x| (deck(x), edge(x).1)
}

/// Fishing boat of wood, `l` long: wheelhouse behind, mast with a boom.
pub fn cutter(k: &mut Kit, l: f32, col: [f32; 3], seed: i32) {
    let d = |i: i32| dice(seed, 40 + i);
    let h = l * 0.5;
    let up = 0.62 + l * 0.045;
    let at = hull(k, h, l * 0.165, up, 0.35 + l * 0.05, col);
    // wheelhouse
    let (x0, x1) = (-h * 0.72, -h * 0.72 + 2.0 + l * 0.05);
    let y = at(x0).0 - 0.03;
    let w = l * 0.092;
    let t = y + 2.15;
    k.paint(Mat::Wood, WHITE);
    k.block(v3(x0, y, -w), v3(x1, t, w), 0.03);
    k.paint(Mat::Plank, tone(if d(1) < 0.5 { OCHRE } else { col }, 0.9));
    k.block(v3(x0 - 0.12, t, -w - 0.14), v3(x1 + 0.28, t + 0.10, w + 0.14), 0.02);
    let lit = if d(2) < 0.5 { 0.9 } else { 0.2 };
    k.paint(Mat::Glass, [0.5, 0.5, lit]);
    let (a, b) = (t - 0.92, t - 0.24);
    for i in 0..3 {
        let z = w * (i as f32 - 1.0) * 0.64;
        let e = w * 0.26;
        k.quad([v3(x1 + 0.012, a, z + e), v3(x1 + 0.012, a, z - e), v3(x1 + 0.012, b, z - e), v3(x1 + 0.012, b, z + e)]);
    }
    for s in [-1.0f32, 1.0] {
        for i in 0..2 {
            let (p, q) = (mix(x0, x1, 0.12 + 0.44 * i as f32), mix(x0, x1, 0.46 + 0.44 * i as f32));
            let z = s * (w + 0.012);
            let f = [v3(p, a, z), v3(q, a, z), v3(q, b, z), v3(p, b, z)];
            k.quad(if s > 0.0 { f } else { [f[1], f[0], f[3], f[2]] });
        }
    }
    // a low house and a hatch before it
    let c = |x: f32| at(x).0 - 0.03;
    k.paint(Mat::Wood, tone(WHITE, 0.95));
    k.block(v3(x1 + 0.45, c(x1 + 0.5), -w * 0.62), v3(x1 + 1.5, c(x1 + 0.5) + 0.62, w * 0.62), 0.02);
    k.paint(Mat::Plank, tone(GREY, 0.9));
    k.block(v3(x1 + 0.40, c(x1 + 0.5) + 0.62, -w * 0.68), v3(x1 + 1.55, c(x1 + 0.5) + 0.68, w * 0.68), 0.01);
    // mast, boom, stays
    let m = h * 0.30;
    let top = c(m) + l * 0.52;
    k.paint(Mat::Plank, [0.55, 0.42, 0.26]);
    k.cone(v3(m, c(m), 0.0), v3(m, top, 0.0), 0.10, 0.055, 9, true);
    k.cone(v3(m - 0.10, c(m) + 1.5, 0.0), v3(m - l * 0.34, c(m) + l * 0.30, 0.0), 0.06, 0.04, 8, true);
    k.fine(1, |k| {
        k.paint(Mat::Metal, [0.10, 0.10, 0.10]);
        for (a, b) in [(v3(m, top - 0.2, 0.0), v3(h * 0.93, at(h * 0.93).0 + 0.4, 0.0)), (v3(m, top - 0.2, 0.0), v3(m - l * 0.33, c(m) + l * 0.30, 0.0)), (v3(m, top - 0.5, 0.0), v3(m - 0.5, c(m) + 0.3, at(m).1 - 0.06)), (v3(m, top - 0.5, 0.0), v3(m - 0.5, c(m) + 0.3, 0.06 - at(m).1)), (v3(m - l * 0.33, c(m) + l * 0.30, 0.0), v3(x0 + 0.2, t + 0.1, 0.0))] {
            k.cone(a, b, 0.012, 0.012, 4, false);
        }
        // wheel for the lines, a box of tackle, fenders
        k.paint(Mat::Metal, [0.36, 0.40, 0.40]);
        k.wear = 0.4;
        k.lathe(v3(h * 0.52, c(h * 0.5) + 0.55, -0.42), Vec3::Z, &[(0.0, 0.0), (0.34, 0.0), (0.34, 0.06), (0.16, 0.10), (0.16, 0.74), (0.34, 0.78), (0.34, 0.84), (0.0, 0.84)], 14);
        k.block(v3(h * 0.52 - 0.08, c(h * 0.5) - 0.02, -0.52), v3(h * 0.52 + 0.08, c(h * 0.5) + 0.62, -0.43), 0.01);
        k.block(v3(h * 0.52 - 0.08, c(h * 0.5) - 0.02, 0.43), v3(h * 0.52 + 0.08, c(h * 0.5) + 0.62, 0.52), 0.01);
        for (i, x) in [-0.45f32, -0.05, 0.4].iter().enumerate() {
            for s in [-1.0f32, 1.0] {
                let (y, w) = at(h * x);
                k.paint(Mat::Plaster, if (i + seed as usize) % 2 == 0 { [0.62, 0.20, 0.06] } else { [0.70, 0.68, 0.62] });
                k.lathe(v3(h * x, y - 0.55, s * (w + 0.15)), Vec3::Y, &[(0.0, 0.0), (0.13, 0.08), (0.15, 0.26), (0.10, 0.46), (0.0, 0.52)], 9);
            }
        }
    });
    super::ranch::bulb(k, v3(x1 + 0.16, t, 0.0), 1.5);
}

/// What lies on quays: 0 crates for fish, 1 barrels, 2 pots, 3 a net in a heap, 4 floats, 5 a box of tackle.
pub fn gear(k: &mut Kit, what: usize, seed: i32) {
    let d = |i: i32| dice(seed, 60 + i);
    match what {
        0 => {
            let cols = [[0.62, 0.60, 0.55], [0.16, 0.30, 0.42], [0.56, 0.20, 0.08]];
            for i in 0..3 + (d(1) * 4.0) as i32 {
                let (row, up) = (i % 2, i / 2);
                k.paint(Mat::Plaster, tone(cols[(dice(seed + i, 61) * 2.99) as usize], 0.9));
                let c = v3(row as f32 * 0.92 - 0.45, up as f32 * 0.335, 0.04 * (dice(seed + i, 62) - 0.5));
                k.block(c + v3(-0.42, 0.0, -0.30), c + v3(0.42, 0.33, 0.30), 0.03);
                k.paint(Mat::Plaster, [0.10, 0.10, 0.10]);
                k.fine(2, |k| for s in [-1.0f32, 1.0] {
                    k.block(c + v3(-0.10, 0.20, s * 0.302 - 0.006), c + v3(0.10, 0.25, s * 0.302 + 0.006), 0.0);
                });
            }
        }
        1 => for i in 0..2 + (d(1) * 2.0) as i32 {
            k.paint(Mat::Plank, tone([0.42, 0.34, 0.25], 0.8 + 0.4 * dice(seed + i, 63)));
            let c = v3(0.66 * (i % 2) as f32, 0.0, 0.58 * (i / 2) as f32 + 0.1 * i as f32);
            k.lathe(c, Vec3::Y, &[(0.24, 0.0), (0.30, 0.25), (0.31, 0.42), (0.30, 0.60), (0.24, 0.85), (0.22, 0.85), (0.21, 0.80), (0.0, 0.80)], 14);
            k.paint(Mat::Metal, [0.20, 0.17, 0.15]);
            k.wear = 0.8;
            k.fine(1, |k| for y in [0.12f32, 0.68] {
                k.lathe(c + Vec3::Y * y, Vec3::Y, &[(0.283, 0.0), (0.296, 0.03), (0.283, 0.06)], 14);
            });
        },
        2 => for i in 0..4 {
            // pots of laths and net, stacked
            let c = v3(0.02 * i as f32, 0.46 * (i / 2) as f32, 0.62 * (i % 2) as f32);
            k.within(Affine3A::from_translation(c), |k| {
                k.paint(Mat::Plank, tone(GREY, 0.8 + 0.3 * dice(seed + i, 64)));
                for z in [-0.25f32, 0.0, 0.25] {
                    k.block(v3(-0.42, 0.0, z - 0.03), v3(0.42, 0.03, z + 0.03), 0.0);
                }
                k.fine(1, |k| for x in [-0.40f32, 0.0, 0.40] {
                    let p: Vec<Vec3> = (0..=8).map(|j| { let (s, c) = (PI * j as f32 / 8.0).sin_cos(); v3(x, 0.03 + 0.40 * s, 0.27 * c) }).collect();
                    k.pipe(&p, 0.016, 5);
                });
                for j in 0..7 {
                    let (s, c) = (PI * (j as f32 + 0.5) / 7.0).sin_cos();
                    k.fine(1, |k| k.bar(v3(-0.42, 0.03 + 0.415 * s, 0.285 * c), v3(0.42, 0.03 + 0.415 * s, 0.285 * c), 0.035, 0.014));
                }
            });
        },
        3 => {
            let r = 0.8 + 0.4 * d(1);
            let col = if d(2) < 0.5 { [0.10, 0.20, 0.16] } else { [0.28, 0.22, 0.14] };
            let p = |i: i32, j: i32| {
                let (s, c) = (TAU * i as f32 / 16.0).sin_cos();
                let e = j as f32 / 6.0;
                let n = noise2(c * 1.8 + seed as f32, s * 1.8 + e * 2.0, 5.0);
                v3(c * r * e * (1.0 + 0.22 * n), 0.52 * (1.0 - e.powf(2.6)) * (1.0 + 0.5 * noise2(c * e * 3.0, s * e * 3.0 + seed as f32, 6.0)) - 0.02, s * r * 0.8 * e * (1.0 + 0.22 * n))
            };
            k.paint(Mat::Rubber, col);
            let n = |i: i32, j: i32| { let (a, b) = (p(i + 1, j) - p(i - 1, j), p(i, j + 1) - p(i, (j - 1).max(0))); a.cross(b).normalize_or(Vec3::Y) };
            for i in 0..16 {
                for j in 0..6 {
                    let q = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)];
                    let m = [n(i, j.max(1)), n(i + 1, j.max(1)), n(i + 1, j + 1), n(i, j + 1)].map(|v| if v.y < 0.0 { -v } else { v });
                    let f = [0usize, 3, 2, 1].map(|c| k.vert(q[c], m[c]));
                    for t in [[0usize, 1, 2], [0, 2, 3]] {
                        let t = t.map(|c| f[c]);
                        k.tri([t[0], t[2], t[1]]);
                    }
                }
            }
            k.fine(1, |k| for i in 0..9 {
                let (s, c) = (TAU * i as f32 / 9.0 + d(i)).sin_cos();
                k.paint(Mat::Plaster, [0.62, 0.27, 0.07]);
                let e = 0.55 + 0.35 * dice(seed + i, 66);
                k.lathe(v3(c * r * e, 0.50 * (1.0 - e * e * e), s * r * 0.8 * e), Vec3::Y, &[(0.0, -0.06), (0.06, 0.0), (0.0, 0.07)], 7);
            });
        }
        4 => for i in 0..5 {
            let r = 0.19 + 0.12 * dice(seed + i, 67);
            let c = v3((i % 3) as f32 * 0.52, r, (i / 3) as f32 * 0.55 + 0.1 * dice(seed + i, 68));
            k.paint(Mat::Plaster, [[0.66, 0.24, 0.06], [0.70, 0.67, 0.58], [0.60, 0.13, 0.08]][(dice(seed + i, 69) * 2.99) as usize]);
            k.lathe(c - Vec3::Y * r, Vec3::Y, &[(0.0, 0.0), (r * 0.7, r * 0.28), (r, r), (r * 0.7, r * 1.72), (r * 0.18, r * 2.0), (r * 0.18, r * 2.3), (0.0, r * 2.3)], 12);
        },
        _ => {
            k.paint(Mat::Wood, tone(GREY, 0.9));
            k.block(v3(-0.8, 0.0, -0.4), v3(0.8, 0.62, 0.4), 0.02);
            k.paint(Mat::Plank, tone([0.22, 0.30, 0.30], 0.9));
            k.within(by(0.0, 0.62, -0.42) * Affine3A::from_rotation_x(0.08), |k| k.block(v3(-0.86, 0.0, 0.0), v3(0.86, 0.05, 0.88), 0.01));
        }
    }
}

/// Bridge of ropes and boards from a to b, 1.9 m wide, between gates of timber.
pub fn hanging(k: &mut Kit, a: Vec3, b: Vec3, low: [f32; 2]) {
    let l = (b - a).with_y(0.0).length();
    let yaw = (-(b.z - a.z)).atan2(b.x - a.x);
    let rise = b.y - a.y;
    let sag = l * 0.035;
    let deck = |x: f32| { let t = x / l; rise * t - 4.0 * sag * t * (1.0 - t) };
    let tall = l * 0.07 + 2.2;
    let rope = |x: f32| { let t = x / l; rise * t + tall - (tall - 1.45 + sag) * 4.0 * t * (1.0 - t) };
    k.within(Affine3A::from_rotation_translation(Quat::from_rotation_y(yaw), a), |k| {
        for (x, y, low) in [(0.0f32, 0.0f32, low[0] - a.y), (l, rise, low[1] - a.y)] {
            k.paint(Mat::Stone, [0.46, 0.46, 0.44]);
            k.block(v3(x - 1.5, low.min(y - 0.8), -2.2), v3(x + 1.5, y - 0.03, 2.2), 0.05);
            k.paint(Mat::Wood, [0.36, 0.31, 0.25]);
            for s in [-1.0f32, 1.0] {
                k.bar(v3(x, y - 0.05, s * 1.75), v3(x, y + tall + 0.35, s * 1.42), 0.30, 0.30);
                for e in [-1.0f32, 1.0] {
                    k.bar(v3(x + e * 1.25, y - 0.05, s * 1.75), v3(x + e * 0.12, y + tall * 0.66, s * 1.52), 0.16, 0.18);
                }
            }
            k.paint(Mat::Plank, [0.38, 0.33, 0.27]);
            for h in [tall - 0.25, tall - 1.35] {
                k.block(v3(x - 0.11, y + h, -1.9), v3(x + 0.11, y + h + 0.24, 1.9), 0.015);
            }
        }
        // steps down to the ground behind the piers
        k.paint(Mat::Stone, [0.42, 0.42, 0.40]);
        for i in 0..2 {
            let (x, y) = (l + 1.5 + 0.62 * i as f32, rise - 0.38 - 0.34 * i as f32);
            k.block(v3(x - 0.02, y - 1.6, -1.1), v3(x + 0.62, y, 1.1), 0.03);
            k.block(v3(l - x - 0.62, y - rise - 1.6, -1.1), v3(l - x + 0.02, y - rise, 1.1), 0.03);
        }
        let n = (l / 2.4).round() as usize;
        let x = |i: usize| l * i as f32 / n as f32;
        for s in [-1.0f32, 1.0] {
            let z = |x: f32| { let t = x / l; mix(1.44, 1.06, (4.0 * t * (1.0 - t)).min(1.0)) * s };
            k.paint(Mat::Metal, [0.24, 0.22, 0.20]);
            k.wear = 0.55;
            for i in 0..n {
                k.cone(v3(x(i), rope(x(i)), z(x(i))), v3(x(i + 1), rope(x(i + 1)), z(x(i + 1))), 0.042, 0.042, 6, false);
                k.fine(1, |k| for y in [0.18f32, 0.58, 1.02] {
                    k.cone(v3(x(i), deck(x(i)) + y, s * 1.06), v3(x(i + 1), deck(x(i + 1)) + y, s * 1.06), 0.013, 0.013, 4, false);
                });
            }
            for i in 1..n {
                k.cone(v3(x(i), deck(x(i)) - 0.16, s * 1.06), v3(x(i), rope(x(i)), z(x(i))), 0.016, 0.016, 5, false);
            }
            for (x0, y, e) in [(0.0f32, 0.0f32, -1.0f32), (l, rise, 1.0)] {
                k.cone(v3(x0, y + tall, s * 1.44), v3(x0 + e * 1.45, y - 0.04, s * 1.95), 0.042, 0.042, 6, false);
            }
            k.paint(Mat::Plank, tone(GREY, 0.7));
            for i in 0..n {
                k.bar(v3(x(i), deck(x(i)) - 0.10, s * 0.72), v3(x(i + 1), deck(x(i + 1)) - 0.10, s * 0.72), 0.10, 0.13);
            }
        }
        k.paint(Mat::Plank, tone(GREY, 0.65));
        for i in 1..n {
            k.bar(v3(x(i), deck(x(i)) - 0.21, -1.16), v3(x(i), deck(x(i)) - 0.21, 1.16), 0.09, 0.10);
        }
        let line: Vec<Vec3> = (0..=n).map(|i| v3(x(i), deck(x(i)), 0.0)).collect();
        sweep(k, &line, &[(-0.90, -0.03), (0.90, -0.03), (0.90, -0.012), (-0.90, -0.012)], Mat::Plank, tone(GREY, 0.8));
        // boards, one here and there is missing its colour
        let m = (l / 0.24) as i32;
        k.sharp = true;
        for i in 0..m {
            let c = l * (i as f32 + 0.5) / m as f32;
            let t = (deck(c + 0.1) - deck(c - 0.1)) / 0.2;
            k.paint(Mat::Wood, tone(GREY, 0.7 + 0.45 * dice(i, 88)));
            k.fine(1, |k| {
                k.solid = false;
                k.within(by(c, deck(c), 0.0) * Affine3A::from_rotation_z(t.atan()), |k| k.block(v3(-0.108, -0.010, -0.95 - 0.05 * dice(i, 89)), v3(0.108, 0.016, 0.95 + 0.05 * dice(i, 90)), 0.0));
                k.solid = true;
            });
        }
        k.sharp = false;
        // lamps on the ropes, over the water in turns on both sides
        for i in (2..n - 1).step_by(4) {
            let s = if i % 8 == 2 { 1.35 } else { -1.35 };
            k.paint(Mat::Metal, IRON);
            k.bar(v3(x(i), deck(x(i)) + 1.75, s * 0.80), v3(x(i), deck(x(i)) + 1.75, s), 0.03, 0.03);
            super::ranch::bulb(k, v3(x(i), deck(x(i)) + 1.75, s), 3.0);
        }
        for (x, y) in [(0.0, 0.0), (l, rise)] {
            super::ranch::bulb(k, v3(x, y + tall - 1.35, 1.0), 3.6);
        }
    });
}

/// An arch of rock from the ground at `a` to that at `b`, its middle `high`
/// over the sea, `deep` metres through. Beds of stone run level across it.
pub fn arch(k: &mut Kit, a: Vec3, b: Vec3, high: f32, thick: f32, deep: f32, seed: i32) {
    const N: usize = 72;
    const M: usize = 44;
    let along = (b - a).with_y(0.0);
    let across = v3(-along.z, 0.0, along.x).normalize();
    let mid = |t: f32| {
        let u = 1.0 - t;
        // steep legs, a flat back
        let y = 1.0 - (2.0 * t - 1.0).abs().powf(2.7);
        a * u + b * t + Vec3::Y * (high - (a.y * u + b.y * t)) * y
    };
    let s = seed as f32 * 17.3;
    let at = |i: usize, j: usize| {
        let t = i as f32 / N as f32;
        let c = mid(t);
        let d = (mid((t + 0.01).min(1.0)) - mid((t - 0.01).max(0.0))).normalize();
        let out = across.cross(d).normalize();
        let out = if out.y < 0.0 || out.dot(c - (a + b) * 0.5) < 0.0 && out.y < 0.2 { -out } else { out };
        let q = TAU * j as f32 / M as f32;
        let leg = (2.0 * t - 1.0).abs();
        // nearly square, wider at its feet
        let sq = |v: f32| v.signum() * v.abs().powf(0.62);
        let r = thick * 0.5 * (1.0 + 0.55 * leg.powi(3));
        let w = deep * 0.5 * (1.0 + 0.30 * leg.powi(3) + 0.22 * noise2(t * 5.0, s, 21.0));
        let p = c + out * (sq(q.sin()) * r) + across * (sq(q.cos()) * w);
        let n = (out * q.sin() + across * q.cos()).normalize();
        // beds, cracks, lumps; under the arch the sea has worn it smoother
        let rough = mix(0.45, 1.0, smooth(-0.6, 0.3, q.sin()));
        let bed = (p.y + 0.16 * p.x + 0.5 * noise2(p.x / 5.0 + s, p.z / 5.0, 22.0)) / 1.35;
        let f = bed - bed.floor();
        let ledge = (smooth(0.0, 0.25, f) - smooth(0.72, 1.0, f)) * 0.42 * (1.0 - 0.7 * n.y.abs());
        let big = noise2(p.x / 4.3 + p.y / 5.1 + s, p.z / 4.3 - p.y / 6.0, 23.0) * 0.95 + noise2(p.x / 1.7 + p.y / 1.9, p.z / 1.7 + p.y / 2.3 + s, 24.0) * 0.42 + noise2(p.x / 0.7 + p.y / 0.8, p.z / 0.7 - p.y / 0.9 + s, 25.0) * 0.16;
        let crack = (noise2(p.x / 2.6 + p.z / 3.1 + s, p.y / 9.0, 26.0).abs() * 6.0).min(1.0) - 1.0;
        p + n * ((ledge + big) * rough + 0.45 * crack)
    };
    let pts: Vec<Vec<Vec3>> = (0..=N).map(|i| (0..M).map(|j| at(i, j)).collect()).collect();
    let nr = |i: usize, j: usize| {
        let (u, w) = (pts[(i + 1).min(N)][j] - pts[i.max(1) - 1][j], pts[i][(j + 1) % M] - pts[i][(j + M - 1) % M]);
        u.cross(w).normalize_or(Vec3::Y)
    };
    // (which way round the skin lies)
    let c0 = mid(0.5);
    let sign = if nr(N / 2, M / 4).dot(pts[N / 2][M / 4] - c0) > 0.0 { 1.0 } else { -1.0 };
    k.mat = Mat::Rock;
    let mut id = Vec::new();
    for (i, ring) in pts.iter().enumerate() {
        for (j, p) in ring.iter().enumerate() {
            let n = nr(i, j) * sign;
            let v = noise2(p.x / 3.0 + s, p.z / 3.0 + p.y / 4.0, 27.0) * 0.5 + 0.5;
            let run = noise2((p.x + p.z) / 1.3 + s, p.y / 11.0, 28.0) * 0.5 + 0.5;
            let base = [0.285, 0.288, 0.278].map(|c| c * (0.72 + 0.45 * v) * (1.0 - 0.42 * smooth(0.5, 0.8, run) * (1.0 - n.y.max(0.0))));
            let to = |c: [f32; 3], o: [f32; 3], t: f32| [0, 1, 2].map(|q| mix(c[q], o[q], t));
            // moss above, black lichen and weed towards the sea
            let c = to(base, [0.225, 0.240, 0.195], 0.6 * smooth(0.45, 0.8, noise2(p.x / 2.1 - s, p.z / 2.1 + p.y / 2.6, 29.0) * 0.5 + 0.5));
            let c = to(c, [0.21, 0.25, 0.12], smooth(0.45, 0.85, n.y + 0.4 * (v - 0.5)) * smooth(3.0, 5.5, p.y));
            let c = to(c, [0.070, 0.074, 0.072], 0.92 * smooth(4.4, 2.8, p.y + 1.2 * v));
            let c = to(c, [0.052, 0.058, 0.026], smooth(1.7, 1.1, p.y + 0.5 * v));
            k.col = c;
            id.push(k.vert(*p, n));
        }
    }
    for i in 0..N {
        for j in 0..M {
            let q = |i: usize, j: usize| id[i * M + j % M];
            let f = [q(i, j), q(i + 1, j), q(i + 1, j + 1), q(i, j + 1)];
            for t in [[f[0], f[1], f[2]], [f[0], f[2], f[3]]] {
                k.tri(if sign > 0.0 { t } else { [t[0], t[2], t[1]] });
            }
        }
    }
    // lamps on iron arms in the opening, two on each leg
    let c = (a + b) * 0.5;
    for side in [0usize, 1] {
        for j in [3 * M / 4 - 5, 3 * M / 4 + 5] {
            let ring = |n: usize| if side == 0 { n } else { N - n };
            let Some(i) = (2..N / 2).map(ring).find(|i| pts[*i][j].y > 5.4) else { continue };
            let p = pts[i][j];
            let to = (c - p).with_y(0.0);
            let to = (along * along.dot(to)).normalize();
            k.paint(Mat::Metal, IRON);
            k.bar(p - to * 0.5, p + to * 0.55, 0.05, 0.05);
            super::ranch::bulb(k, p + to * 0.52, 6.0);
        }
    }
}

/// Falling water along a line down the rock, `w` wide; where it is steep it is
/// white. `g`: height of the ground.
pub fn falls(k: &mut Kit, line: &[Vec2], w: &dyn Fn(f32) -> f32, off: f32, g: &dyn Fn(f32, f32) -> f32) {
    k.solid = false;
    k.paint(FALLS, [0.5, 0.5, 0.5]);
    let n = line.len();
    let mut s = 0.0;
    const M: usize = 6;
    let mut rows: Vec<Vec<Vec3>> = Vec::new();
    let mut way = vec![0.0f32];
    let total: f32 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
    for i in 0..n {
        if i > 0 {
            s += line[i].distance(line[i - 1]);
        }
        // (a high one bends slowly)
        let far = if off > 0.0 { 9 } else { 1 };
        let d = (line[(i + far).min(n - 1)] - line[i.saturating_sub(far)]).normalize_or_zero();
        let o = vec2(-d.y, d.x);
        let h = w(s / total) * 0.5;
        // level across, over the highest stone below it
        let up: Vec<f32> = (0..=M).map(|j| { let e = (j as f32 / M as f32 * 2.0 - 1.0) * h; let p = line[i] + o * e; g(p.x, p.y) }).collect();
        let most = up.iter().fold(f32::MIN, |a, b| a.max(*b));
        let mean = up.iter().sum::<f32>() / up.len() as f32;
        // high falls hang clear of the wall (from afar it is drawn coarser)
        let (a, b) = (line[i.saturating_sub(6)], line[(i + 6).min(n - 1)]);
        let run = a.distance(b).max(0.1);
        let out = vec2(g(a.x, a.y) - g(b.x, b.y), run).normalize() * off * smooth(0.0, 6.0, s) * smooth(0.0, 2.0, total - s);
        rows.push((0..=M).map(|j| {
            let u = j as f32 / M as f32 * 2.0 - 1.0;
            let p = line[i] + o * u * h;
            if off > 0.0 {
                let e = 1.0 - 0.6 * u * u;
                let q = p + d * out.x * e;
                return v3(q.x, up[j].max(mean) + out.y * e + 0.1, q.y);
            }
            let y = up[j].max(mix(mean, most, 0.6)) + 0.16 * (1.0 - u * u) + 0.05;
            v3(p.x, if u.abs() > 0.9 { up[j] - 0.12 } else { y }, p.y)
        }).collect());
        if i > 0 {
            way.push(way[i - 1] + rows[i][M / 2].distance(rows[i - 1][M / 2]));
        }
    }
    for i in 0..n - 1 {
        let steep = |i: usize| { let (a, b) = (rows[i][M / 2], rows[(i + 1).min(n - 1)][M / 2]); ((a.y - b.y) / a.distance(b).max(0.01)).clamp(0.0, 1.0) };
        let (s0, s1) = (steep(i), steep((i + 1).min(n - 2)));
        let m = [rows[i][0], rows[i][M], rows[i + 1][M], rows[i + 1][0]];
        let nr = (m[1] - m[0]).cross(m[2] - m[1]).normalize_or(Vec3::Y);
        let nr = if nr.y < 0.0 { -nr } else { nr };
        for j in 0..M {
            let q = [(i, j, s0), (i, j + 1, s0), (i + 1, j + 1, s1), (i + 1, j, s1)].map(|(a, b, t)| {
                k.col = [t, (b as f32 / M as f32), if off > 0.0 { 1.0 } else { 0.0 }];
                let v = k.vert(rows[a][b], nr);
                k.v.last_mut().unwrap().uv = vec2(b as f32 / M as f32 * w(0.7), way[a]);
                v
            });
            let (a, b, c) = (rows[i][j], rows[i][j + 1], rows[i + 1][j + 1]);
            let up = (b - a).cross(c - a).dot(nr) > 0.0;
            for t in [[0usize, 1, 2], [0, 2, 3]] {
                let t = t.map(|c| q[c]);
                k.tri(if up { t } else { [t[0], t[2], t[1]] });
            }
        }
    }
    k.solid = true;
}

/// Ring that floats, with a net below it and a rail to walk along: fish are kept in it.
pub fn pen(k: &mut Kit, r: f32) {
    const N: usize = 28;
    let p = |i: usize, r: f32, y: f32| { let (s, c) = (TAU * i as f32 / N as f32).sin_cos(); v3(c * r, y, s * r) };
    k.paint(Mat::Metal, [0.07, 0.075, 0.08]);
    k.wear = 0.0;
    for i in 0..N {
        for (r, e, y) in [(r, 0.19f32, 0.05f32), (r + 0.62, 0.19, 0.05), (r + 0.1, 0.055, 1.05)] {
            k.cone(p(i + 1, r, y), p(i, r, y), e, e, 9, false);
        }
        if i % 2 == 0 {
            k.bar(p(i, r - 0.18, 0.24), p(i, r + 0.80, 0.24), 0.22, 0.06);
            k.cone(p(i, r + 0.1, 0.2), p(i, r + 0.1, 1.05), 0.05, 0.045, 7, false);
        }
    }
    k.fine(1, |k| {
        k.paint(Mat::Metal, [0.10, 0.12, 0.12]);
        for i in 0..N * 2 {
            let q = |i: usize, y: f32| { let (s, c) = (TAU * i as f32 / (N * 2) as f32).sin_cos(); v3(c * (r + 0.1), y, s * (r + 0.1)) };
            k.cone(q(i, 1.05), q(i, -0.3), 0.009, 0.009, 3, false);
        }
        for y in [0.35f32, 0.6, 0.85] {
            for i in 0..N {
                k.cone(p(i + 1, r + 0.1, y), p(i, r + 0.1, y), 0.008, 0.008, 3, false);
            }
        }
    });
}

/// Pole with a lamp under a tin shade that lights a quay.
pub fn quay_lamp(k: &mut Kit, h: f32) {
    k.paint(Mat::Wood, tone(GREY, 0.7));
    k.cone(v3(0.0, -0.4, 0.0), v3(0.0, h, 0.0), 0.10, 0.08, 9, true);
    k.paint(Mat::Metal, IRON);
    k.wear = 0.3;
    k.bar(v3(0.0, h - 0.12, 0.0), v3(0.62, h + 0.02, 0.0), 0.035, 0.035);
    super::ranch::bulb(k, v3(0.62, h + 0.02, 0.0), 2.6);
}

/// Low wall with a gate before a churchyard and old stones in the grass.
pub fn graves(k: &mut Kit, seed: i32) {
    let d = |i: i32| dice(seed, 30 + i);
    let h = 0.55 + 0.5 * d(1);
    k.paint(Mat::Stone, tone([0.42, 0.43, 0.42], 0.8 + 0.3 * d(2)));
    k.within(Affine3A::from_rotation_x(0.10 * (d(3) - 0.5)) * Affine3A::from_rotation_z(0.12 * (d(4) - 0.5)), |k| {
        if d(5) < 0.3 {
            k.block(v3(-0.10, -0.35, -0.07), v3(0.10, h + 0.35, 0.07), 0.02);
            k.block(v3(-0.36, h - 0.12, -0.065), v3(0.36, h + 0.08, 0.065), 0.02);
        } else {
            k.block(v3(-0.30, -0.35, -0.06), v3(0.30, h, 0.06), 0.03);
        }
    });
}
