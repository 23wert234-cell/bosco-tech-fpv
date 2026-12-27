//! What an ore mine is built of: the headframe with its wheels, the drum of
//! the winder, a heap of ore over the tunnel it is drawn from, a thickener, a
//! trestle of timber, a rope shovel, tubs. Each in the present frame of the
//! `Kit`, its floor at 0; red with dust, left to rust.
use super::house::plate;
use super::kit::*;
use super::parts::dice;
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use macroquad::math::Affine3A;
use std::f32::consts::TAU;

pub const OXIDE: [f32; 3] = [0.40, 0.24, 0.19];
const DARK: [f32; 3] = [0.24, 0.21, 0.20];
const CEMENT: [f32; 3] = [0.54, 0.49, 0.45];
const TIMBER: [f32; 3] = [0.40, 0.35, 0.31];
/// Crushed ore.
pub const ORE: [f32; 3] = [0.31, 0.185, 0.15];

pub fn tone(c: [f32; 3], t: f32) -> [f32; 3] {
    c.map(|c| c * t)
}

fn steel(k: &mut Kit, col: [f32; 3], wear: f32) {
    k.paint(Mat::Metal, col);
    k.wear = wear;
}

// ---- headframe ----

/// Half the distance of its posts, height of the axle of its wheels, and how
/// far apart the two wheels are.
pub const POSTS: f32 = 3.9;
pub const AXLE: f32 = 37.5;
pub const WHEELS: f32 = 1.35;
const WHEEL: f32 = 2.3;

/// Tower of lattice over the shaft; its raking legs stand on the side of
/// z > 0, where the winder is. Below, one flies through both ways.
pub fn headframe(k: &mut Kit) {
    let (a, top) = (POSTS, AXLE - 2.9);
    let storeys: Vec<f32> = [6.6, 11.6, 16.2, 20.8, 25.2, 29.4].into_iter().chain([top]).collect();
    let c = |i: usize, y: f32| { let (x, z) = [(-a, -a), (a, -a), (a, a), (-a, a)][i % 4]; v3(x, y, z) };
    for i in 0..4 {
        k.paint(Mat::Concrete, CEMENT);
        k.cube(c(i, 0.05), v3(1.7, 1.3, 1.7), 0.06);
        steel(k, OXIDE, 0.55);
        k.girder(c(i, 0.6), c(i, top + 0.2), 0.46, 0.50);
        for (l, y) in storeys.iter().enumerate() {
            k.bar(c(i, *y), c(i + 1, *y), 0.24, 0.36);
            if l > 0 {
                let y0 = storeys[l - 1];
                k.bar(c(i, y0 + 0.2), c(i + 1, y - 0.2), 0.13, 0.13);
                k.bar(c(i + 1, y0 + 0.2), c(i, y - 0.2), 0.12, 0.12);
            } else {
                // brackets only, the way in stays open
                for (p, q) in [(c(i, y - 2.1), c(i + 1, *y)), (c(i + 1, y - 2.1), c(i, *y))] {
                    k.bar(p, p.lerp(q, 0.26) + Vec3::Y * (y - 0.2 - p.lerp(q, 0.26).y), 0.16, 0.16);
                }
            }
        }
    }
    // raking legs, tied to the tower
    let rake = |s: f32, y: f32| v3(s * (a + 1.5 * (1.0 - y / top)), y, a + 0.35 + 15.5 * (1.0 - y / top));
    for s in [-1.0f32, 1.0] {
        let f = rake(s, 0.0);
        k.paint(Mat::Concrete, CEMENT);
        k.cube(v3(f.x, 0.0, f.z), v3(2.2, 1.6, 2.6), 0.08);
        steel(k, OXIDE, 0.56);
        k.girder(rake(s, 0.5), rake(s, top - 0.4), 0.50, 0.56);
        for y in &storeys[1..5] {
            k.bar(v3(s * a, *y, a), rake(s, *y), 0.20, 0.26);
        }
        for w in storeys[1..5].windows(2) {
            k.bar(rake(s, w[0]), v3(s * a, w[1], a), 0.12, 0.12);
        }
    }
    for w in storeys[1..6].windows(2) {
        k.bar(rake(-1.0, w[0]), rake(1.0, w[0]), 0.20, 0.28);
        k.bar(rake(-1.0, w[0] + 0.2), rake(1.0, w[1] - 0.2), 0.11, 0.11);
        k.bar(rake(1.0, w[0] + 0.2), rake(-1.0, w[1] - 0.2), 0.10, 0.10);
    }
    // landings with rails, ladders from one to the next
    for (l, y) in storeys.iter().enumerate().skip(1) {
        let e = a - 0.30;
        if l < 6 {
            // half of the tower, the cage goes up in the other
            k.deck(v3(-e, y + 0.24, -e), v3(-0.6, y + 0.24, e));
            k.rail(&[v3(-0.62, y + 0.24, -e), v3(-0.62, y + 0.24, e)]);
        }
        let y0 = storeys[l - 1] + if l > 1 { 0.24 } else { 0.0 };
        k.ladder(v3(-a + 0.9, y0, if l % 2 == 0 { -a + 0.55 } else { a - 1.05 }), y - y0);
    }
    // rails for the cage
    steel(k, DARK, 0.7);
    for (x, z) in [(0.3f32, 0.0f32), (3.2, 0.0)] {
        k.bar(v3(x, 6.4, z), v3(x, top - 0.4, z), 0.16, 0.12);
    }
    // the head: a deck, two wheels in their bearings, a roof over them
    let e = a + 1.0;
    steel(k, OXIDE, 0.5);
    for z in [-1.6f32, 1.6] {
        k.girder(v3(-e, top + 0.20, z), v3(e, top + 0.20, z), 0.34, 0.5);
    }
    k.deck(v3(-e, top + 0.62, -e), v3(e, top + 0.62, -WHEEL - 0.5));
    k.deck(v3(-e, top + 0.62, WHEEL + 0.5), v3(e, top + 0.62, e));
    for s in [-1.0f32, 1.0] {
        let (x0, x1) = if s < 0.0 { (-e, -WHEELS - 0.75) } else { (WHEELS + 0.75, e) };
        k.deck(v3(x0, top + 0.62, -WHEEL - 0.5), v3(x1, top + 0.62, WHEEL + 0.5));
    }
    let y = top + 0.62;
    k.rail(&[v3(-e, y, -e), v3(e, y, -e), v3(e, y, e), v3(-e, y, e), v3(-e, y, -e)]);
    for s in [-1.0f32, 1.0] {
        steel(k, DARK, 0.6);
        k.tube(v3(s * WHEELS - 0.62, AXLE, 0.0), v3(s * WHEELS + 0.62, AXLE, 0.0), 0.15, 12);
        for e in [-0.5f32, 0.5] {
            let x = s * WHEELS + e;
            k.block(v3(x - 0.09, top + 0.55, -0.45), v3(x + 0.09, AXLE + 0.25, 0.45), 0.03);
        }
        wheel(k, v3(s * WHEELS, AXLE, 0.0));
    }
    for (x, z) in [(-e + 0.1, -e + 0.1), (e - 0.1, -e + 0.1), (e - 0.1, e - 0.1), (-e + 0.1, e - 0.1)] {
        steel(k, OXIDE, 0.55);
        k.bar(v3(x, y, z), v3(x, AXLE + 3.5, z), 0.16, 0.16);
    }
    let (w, h) = (e + 0.35, AXLE + 3.45);
    k.paint(Mat::Sheet, [0.22, 0.155, 0.125]);
    let under = (Mat::Sheet, [0.20, 0.16, 0.14]);
    for s in [-1.0f32, 1.0] {
        k.paint(Mat::Sheet, [0.22, 0.155, 0.125]);
        let p = [v3(-w, h, s * w), v3(w, h, s * w), v3(w, h + 1.25, 0.0), v3(-w, h + 1.25, 0.0)];
        plate(k, if s > 0.0 { p } else { [p[1], p[0], p[3], p[2]] }, 0.06, under);
    }
}

/// Wheel for the rope: a rim with a groove, spokes.
fn wheel(k: &mut Kit, c: Vec3) {
    let r = WHEEL;
    steel(k, tone(OXIDE, 0.8), 0.6);
    k.lathe(c - Vec3::X * 0.16, Vec3::X, &[(r - 0.26, 0.0), (r, 0.0), (r - 0.10, 0.16), (r, 0.32), (r - 0.26, 0.32), (r - 0.26, 0.0)], 36);
    k.lathe(c - Vec3::X * 0.24, Vec3::X, &[(0.0, 0.0), (0.36, 0.0), (0.36, 0.48), (0.0, 0.48)], 16);
    for i in 0..10 {
        let (s, co) = (TAU * i as f32 / 10.0).sin_cos();
        let d = v3(0.0, s, co);
        k.bar(c + d * 0.3 + Vec3::X * (0.07 * if i % 2 == 0 { 1.0 } else { -1.0 }), c + d * (r - 0.22), 0.09, 0.07);
    }
}

/// The rope: from the wheel at s down the shaft, and to the winder at `to`.
pub fn rope(k: &mut Kit, s: f32, low: f32, to: Vec3) {
    k.paint(Mat::Rubber, [0.13, 0.12, 0.12]);
    let r = WHEEL - 0.06;
    let x = s * WHEELS;
    let c = v3(x, AXLE, 0.0);
    // (over the top, away along the tangent)
    let d = (to - c).normalize();
    let up = v3(0.0, d.z, -d.y).normalize();
    let mut line = vec![v3(x, low, -r), v3(x, AXLE, -r)];
    let end = up.y.atan2(up.z);
    for i in 1..=8 {
        let a = mix(std::f32::consts::PI, end, i as f32 / 8.0);
        line.push(c + v3(0.0, a.sin(), a.cos()) * r);
    }
    line.push(to);
    k.pipe(&line, 0.045, 6);
}

/// Drum of the winder on its bed, x along its axle.
pub fn drum(k: &mut Kit) {
    k.paint(Mat::Concrete, CEMENT);
    for s in [-1.0f32, 1.0] {
        k.block(v3(s * 2.75 - 0.5, -0.4, -1.5), v3(s * 2.75 + 0.5, 1.75, 1.5), 0.05);
    }
    steel(k, [0.20, 0.30, 0.27], 0.45);
    k.tube(v3(-3.3, 2.0, 0.0), v3(3.3, 2.0, 0.0), 0.22, 14);
    k.lathe(v3(-2.0, 2.0, 0.0), Vec3::X, &[(0.0, 0.0), (1.85, 0.0), (1.85, 0.14), (1.5, 0.16), (1.5, 1.92), (1.85, 1.94), (1.85, 2.06), (1.5, 2.08), (1.5, 3.84), (1.85, 3.86), (1.85, 4.0), (0.0, 4.0)], 32);
    for s in [-1.0f32, 1.0] {
        k.block(v3(s * 2.75 - 0.34, 1.7, -0.5), v3(s * 2.75 + 0.34, 2.45, 0.5), 0.06);
    }
}

// ---- ore ----

/// The heap of ore: half the length of its ridge along z, height, slope.
pub const HEAP: (f32, f32, f32) = (13.0, 10.6, 0.70);
/// The tunnel under it along x: half its width, height, walls, half length.
pub const TUNNEL: (f32, f32, f32, f32) = (3.0, 5.0, 0.45, 14.5);

fn heap_at(x: f32, z: f32) -> f32 {
    let d = x.hypot((z.abs() - HEAP.0).max(0.0));
    let n = |a: f32, k: f32| crate::places::noise2(x / a, z / a, k);
    // (rounded ridge, and runs where it slid)
    let r = (d * d + 1.2).sqrt() - 0.3;
    HEAP.1 - HEAP.2 * r + 0.40 * n(4.1, 201.0) + 0.26 * n(1.5, 202.0) + 0.7 * n(9.0, 203.0) - 0.75 * (1.0 - 2.4 * crate::places::noise2(z / 2.6 + 0.4 * n(5.0, 205.0), x.signum() * 3.0 + d / 19.0, 204.0).abs()).max(0.0) * (d / 5.0).min(1.0)
}

/// Ore in a long heap; `ground` lies at 0, the tunnel stays free below it.
pub fn heap(k: &mut Kit) {
    let (w, h, t, _) = TUNNEL;
    let (side, roof) = (w + t * 0.5, h + t * 0.5);
    k.paint(Mat::Gravel, ORE);
    let from = k.v.len();
    let grid = |k: &mut Kit, xs: &[f32], zs: &[f32], at: &dyn Fn(f32, f32) -> Vec3| {
        for x in xs.windows(2) {
            for z in zs.windows(2) {
                let p = [at(x[0], z[1]), at(x[1], z[1]), at(x[1], z[0]), at(x[0], z[0])];
                if p.iter().all(|p| p.y <= -0.59) {
                    continue;
                }
                let n = |p: Vec3| { let e = 0.4; v3(heap_at(p.x - e, p.z) - heap_at(p.x + e, p.z), 2.0 * e, heap_at(p.x, p.z - e) - heap_at(p.x, p.z + e)).normalize() };
                k.sheet(p, p.map(n));
            }
        }
    };
    let xs: Vec<f32> = (-20..=20).map(|i| i as f32 * 0.92).collect();
    let free = |x: f32, z: f32| v3(x, heap_at(x, z).max(-0.6), z);
    for s in [-1.0f32, 1.0] {
        let mut zs: Vec<f32> = (0..=27).map(|i| s * (side + i as f32 * 0.98)).collect();
        zs.sort_by(f32::total_cmp);
        grid(k, &xs, &zs, &free);
    }
    // over the tunnel: from edge to edge of its roof, closed below
    let zs: Vec<f32> = (-3..=3).map(|i| side * i as f32 / 3.0).collect();
    let edge = |z: f32, s: f32| { let mut x = 0.0; while heap_at(s * (x + 0.05), z) > roof && x < 14.0 { x += 0.05; } s * x };
    let us: Vec<f32> = (0..=16).map(|i| i as f32 / 16.0).collect();
    let at = |u: f32, z: f32| { let x = mix(edge(z, -1.0), edge(z, 1.0), u); v3(x, if u <= 0.0 || u >= 1.0 { roof } else { heap_at(x, z).max(roof) }, z) };
    grid(k, &us, &zs, &at);
    for z in zs.windows(2) {
        let (a, b) = (at(0.0, z[0]), at(1.0, z[0]));
        let (c, d) = (at(1.0, z[1]), at(0.0, z[1]));
        k.quad([a, b, c, d]);
    }
    // (by its slope the picture would jump from piece to piece: laid on from above)
    for v in &mut k.v[from..] {
        v.uv = vec2(v.position.x, v.position.z * 1.1);
        let t = 0.86 + 0.34 * crate::places::noise2(v.position.x / 2.3, v.position.z / 2.3, 206.0) + 0.25 * crate::places::noise2(v.position.x / 6.7, v.position.z / 6.7, 207.0);
        for c in 0..3 {
            v.color[c] = (v.color[c] as f32 * t) as u8;
        }
    }
    // the coarse pieces rolled down the furthest
    for i in 0..620 {
        let q = |c: i32| dice(i, 240 + c);
        let d = 1.0 + 15.0 * q(1).powf(0.6);
        let a = q(2) * TAU;
        let p = vec2(a.cos() * d, a.sin() * d + (a.sin()).signum() * HEAP.0 * q(3));
        let y = heap_at(p.x, p.y);
        if y < -0.1 || p.y.abs() < side + 0.9 && y < roof + 0.8 {
            continue;
        }
        let size = 0.12 + 0.75 * q(4).powi(4) * (d / 12.0).min(1.0) + 0.1 * q(5);
        super::parts::stone(k, v3(p.x, y - 0.02, p.y), size, 6000 + i, tone([0.27, 0.165, 0.135], 0.7 + 0.7 * q(6)));
    }
    (k.lod, k.solid) = (0, true);
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The tunnel below it: walls and roof, chutes that let the ore out, lamps.
pub fn reclaim(k: &mut Kit) {
    let from = k.v.len();
    let foot = k.at.translation.y;
    let (w, h, t, l) = TUNNEL;
    let n = 8;
    for i in 0..n {
        // cast in lengths, a joint between them
        let (a, b) = (mix(-l, l, i as f32 / n as f32) + 0.008, mix(-l, l, (i + 1) as f32 / n as f32) - 0.008);
        k.paint(Mat::Concrete, tone(CEMENT, 0.90 + 0.16 * dice(i, 211)));
        for s in [-1.0f32, 1.0] {
            let (p, q) = (s * w, s * (w + t));
            k.block(v3(a, -0.7, p.min(q)), v3(b, h, p.max(q)), 0.0);
        }
        k.block(v3(a, h, -w - t), v3(b, h + t, w + t), 0.0);
        // haunches
        for s in [-1.0f32, 1.0] {
            let z = s * w;
            let p = [v3(a, h - 0.7, z), v3(b, h - 0.7, z), v3(b, h, z - s * 0.7), v3(a, h, z - s * 0.7)];
            k.quad(if s > 0.0 { [p[1], p[0], p[3], p[2]] } else { p });
        }
        k.fine(1, |k| {
            steel(k, DARK, 0.5);
            let x = (a + b) * 0.5;
            k.block(v3(x - 0.5, h - 0.14, -0.09), v3(x + 0.5, h + 0.01, 0.09), 0.01);
        });
    }
    // heads of the portals, a kerb holds the ore back
    for s in [-1.0f32, 1.0] {
        let x = s * (l - 0.2);
        k.paint(Mat::Concrete, tone(CEMENT, 1.06));
        k.block(v3((x - 0.35).min(x + 0.35), h + t - 0.02, -w - t - 0.5), v3((x - 0.35).max(x + 0.35), h + t + 0.9, w + t + 0.5), 0.04);
        for e in [-1.0f32, 1.0] {
            let z = e * (w + t + 0.24);
            k.block(v3(x - 0.35, -0.7, z - 0.26), v3(x + 0.35, h + t, z + 0.26), 0.04);
            steel(k, [0.66, 0.50, 0.12], 0.5);
            let (p, q) = (x + s * 0.34, x + s * 0.37);
            k.block(v3(p.min(q), 0.2, e * (w + 0.18) - 0.1), v3(p.max(q), 1.6, e * (w + 0.18) + 0.1), 0.0);
            k.paint(Mat::Concrete, tone(CEMENT, 1.06));
        }
    }
    k.weather(from, Mat::Concrete, foot, foot + 6.0);
}

/// Tank where the mud settles: a round wall, a bridge over it that turns the
/// rakes. It is empty, its floor is the ground.
pub fn thickener(k: &mut Kit, r: f32) {
    let from = k.v.len();
    let foot = k.at.translation.y;
    let h = 2.7;
    k.paint(Mat::Concrete, CEMENT);
    k.lathe(Vec3::ZERO, Vec3::Y, &[(r - 0.4, -0.7), (r, -0.7), (r, h), (r - 0.4, h), (r - 0.4, -0.7)], 56);
    for i in 0..28 {
        k.within(Affine3A::from_rotation_y(TAU * i as f32 / 28.0), |k| k.block(v3(r - 0.05, -0.7, -0.2), v3(r + 0.42, h - 0.3, 0.2), 0.03));
    }
    // the gutter it ran over into
    k.paint(Mat::Concrete, tone(CEMENT, 0.92));
    k.lathe(Vec3::ZERO, Vec3::Y, &[(r - 1.2, h - 1.0), (r - 0.38, h - 1.0), (r - 0.38, h - 0.85), (r - 1.05, h - 0.85), (r - 1.05, h - 0.25), (r - 1.2, h - 0.25), (r - 1.2, h - 1.0)], 56);
    k.weather(from, Mat::Concrete, foot, foot + 3.0);
    // the column in the middle, the drive on it
    k.paint(Mat::Concrete, CEMENT);
    k.lathe(Vec3::ZERO, Vec3::Y, &[(0.0, -0.6), (1.3, -0.6), (1.3, 0.3), (0.7, 0.5), (0.7, h + 0.75), (0.0, h + 0.75)], 24);
    let y = h + 1.35;
    steel(k, [0.42, 0.38, 0.20], 0.55);
    k.lathe(Vec3::ZERO, Vec3::Y, &[(0.0, y + 0.10), (1.0, y + 0.10), (1.0, y + 0.75), (0.45, y + 1.1), (0.45, y + 1.7), (0.0, y + 1.7)], 20);
    // the bridge: two trusses, a walk between them
    for s in [-1.0f32, 1.0] {
        let z = s * 0.85;
        steel(k, OXIDE, 0.55);
        k.bar(v3(-r - 0.2, y - 0.1, z), v3(r + 0.2, y - 0.1, z), 0.14, 0.24);
        k.bar(v3(-r - 0.2, y - 1.0, z), v3(r + 0.2, y - 1.0, z), 0.12, 0.18);
        let n = 20;
        for i in 0..=n {
            let x = mix(-r, r, i as f32 / n as f32);
            k.bar(v3(x, y - 0.95, z), v3(x, y - 0.12, z), 0.08, 0.08);
            if i < n {
                let x1 = mix(-r, r, (i + 1) as f32 / n as f32);
                let (a, b) = if i % 2 == 0 { (y - 0.95, y - 0.15) } else { (y - 0.15, y - 0.95) };
                k.bar(v3(x, a, z), v3(x1, b, z), 0.06, 0.06);
            }
        }
        k.rail(&[v3(-r - 0.2, y + 0.06, z), v3(r + 0.2, y + 0.06, z)]);
        for x in [-r - 0.2, r + 0.2] {
            k.paint(Mat::Concrete, CEMENT);
            k.block(v3(x - 0.42, h - 0.5, z - 0.3), v3(x + 0.42, y - 1.08, z + 0.3), 0.03);
        }
    }
    k.deck(v3(-r - 0.3, y + 0.06, -0.80), v3(r + 0.3, y + 0.06, 0.80));
    // two arms with their blades, they rest near the floor
    for s in [-1.0f32, 1.0] {
        let turn = Affine3A::from_rotation_y(0.62 + if s > 0.0 { 0.0 } else { std::f32::consts::PI });
        k.within(turn, |k| {
            steel(k, tone(OXIDE, 0.9), 0.7);
            let q = r - 1.7;
            k.bar(v3(0.6, 0.62, 0.0), v3(q, 0.75, 0.0), 0.16, 0.2);
            k.bar(v3(0.6, 1.7, 0.0), v3(q, 0.82, 0.0), 0.12, 0.14);
            for i in 1..8 {
                let x = q * i as f32 / 8.0;
                k.bar(v3(x, 0.7, 0.0), v3(x, 1.7 - 0.88 * x / q, 0.0), 0.08, 0.08);
                k.within(Affine3A::from_rotation_translation(Quat::from_rotation_y(0.6), v3(x, 0.0, 0.0)), |k| k.block(v3(-0.45, 0.22, -0.03), v3(0.45, 0.72, 0.03), 0.0));
            }
        });
    }
}

// ---- timber ----

/// Trestle of round timber along z from 0 to `len`, its rails at 0; the
/// ground below it is at `g(z)`. Each frame leans outwards, 7.6 m apart.
pub const SPAN: f32 = 7.6;

pub fn trestle(k: &mut Kit, len: f32, g: &dyn Fn(f32, f32) -> f32) {
    let n = (len / SPAN).round() as usize;
    let step = len / n as f32;
    let deck = -0.42f32;
    let wood = |k: &mut Kit, s: i32| { k.paint(Mat::Wood, tone(TIMBER, 0.78 + 0.40 * dice(s, 221))); };
    // posts of a frame: where they start, how much they lean
    let posts = [(-2.3f32, -0.20f32), (-0.85, -0.055), (0.85, 0.055), (2.3, 0.20)];
    let at = |z: f32, (x, lean): (f32, f32), y: f32| v3(x + lean * (deck - 0.55 - y), y, z);
    let low = |z: f32, p: (f32, f32)| { let mut y = -6.0; for _ in 0..5 { let q = at(z, p, y); y = g(q.x, z); } y };
    const ROW: f32 = 6.4;
    for i in 0..=n {
        let z = step * i as f32;
        let feet = posts.map(|p| low(z, p));
        let ground = feet.into_iter().fold(f32::MAX, f32::min);
        for (j, p) in posts.into_iter().enumerate() {
            wood(k, (i * 8 + j) as i32);
            k.cone(at(z, p, feet[j] - 0.9), at(z, p, deck - 0.52), 0.24, 0.19, 9, true);
        }
        wood(k, i as i32 * 8 + 5);
        k.block(v3(-3.0, deck - 0.54, z - 0.18), v3(3.0, deck - 0.16, z + 0.18), 0.02);
        // storeys: a beam across on both sides, and a cross between them
        let rows = ((deck - 0.55 - ground) / ROW) as usize;
        let mut above = deck - 0.75;
        for r in 1..=rows + 1 {
            let y = if r <= rows { deck - 0.55 - ROW * r as f32 } else { feet[0].max(feet[3]) + 0.5 };
            if above - y < 1.6 {
                break;
            }
            wood(k, (i * 32 + r) as i32);
            if r <= rows {
                let (a, b) = (at(z, posts[0], y), at(z, posts[3], y));
                for e in [-0.27f32, 0.27] {
                    k.bar(a + v3(-0.4, 0.0, e), b + v3(0.4, 0.0, e), 0.10, 0.28);
                }
            }
            let gone = dice((i * 32 + r) as i32, 222) < 0.10;
            for (e, (p, q)) in [(-0.27f32, (posts[0], posts[3])), (0.27, (posts[3], posts[0]))] {
                if gone && e > 0.0 {
                    continue;
                }
                k.bar(at(z, p, y + 0.2) + Vec3::Z * e, at(z, q, above - 0.2) + Vec3::Z * e, 0.08, 0.24);
            }
            above = y;
        }
        // from frame to frame
        if i < n {
            let z1 = z + step;
            let next = posts.map(|p| low(z1, p)).into_iter().fold(f32::MIN, f32::max).max(feet.into_iter().fold(f32::MIN, f32::max));
            for r in 1..=6 {
                let y = deck - 0.55 - ROW * r as f32;
                if y < next + 3.0 {
                    break;
                }
                for p in [posts[0], posts[3]] {
                    let o = v3(p.1.signum() * 0.30, 0.14, 0.0);
                    wood(k, (i * 64 + r) as i32 + p.0 as i32);
                    k.bar(at(z, p, y) + o, at(z1, p, y) + o, 0.14, 0.24);
                }
            }
            for (j, x) in [-2.1f32, -0.76, 0.76, 2.1].into_iter().enumerate() {
                wood(k, (i * 16 + j) as i32 + 4000);
                k.block(v3(x - 0.15, deck - 0.17, z + 0.004), v3(x + 0.15, deck + 0.24, z1 - 0.004), 0.02);
            }
        }
    }
    // sleepers and boards, some rotted away
    let m = (len / 0.62) as i32;
    for i in 0..m {
        let z = (i as f32 + 0.5) * len / m as f32;
        if dice(i, 223) < 0.07 {
            continue;
        }
        let y = deck + 0.235;
        k.paint(Mat::Plank, tone(TIMBER, 0.85 + 0.45 * dice(i, 224)));
        let (a, b) = (-2.55 - 0.25 * dice(i, 225), 2.55 + 0.25 * dice(i, 226));
        k.block(v3(a, y, z - 0.13), v3(b, y + 0.16, z + 0.13), 0.01);
    }
    steel(k, [0.36, 0.26, 0.22], 0.75);
    for x in [-0.76f32, 0.76] {
        k.girder(v3(x, -0.02, 0.05), v3(x, -0.02, len - 0.3), 0.11, 0.13);
    }
    // what stops a wagon at the end
    let z = len - 1.1;
    wood(k, 9000);
    for x in [-0.95f32, 0.95] {
        k.block(v3(x - 0.16, 0.0, z - 0.16), v3(x + 0.16, 1.25, z + 0.16), 0.02);
        k.bar(v3(x, 0.05, z - 1.5), v3(x, 0.95, z - 0.1), 0.2, 0.2);
    }
    k.block(v3(-1.35, 0.72, z - 0.40), v3(1.35, 1.10, z - 0.10), 0.02);
    // rails of wood along both sides, with gaps
    for s in [-1.0f32, 1.0] {
        for i in 0..(len / 2.4) as i32 {
            let z = 0.6 + 2.4 * i as f32;
            if dice(i, 227 + s as i32) < 0.16 {
                continue;
            }
            wood(k, i + 5000);
            k.fine(0, |k| k.block(v3(s * 2.42 - 0.05, deck + 0.3, z - 0.05), v3(s * 2.42 + 0.05, 0.98, z + 0.05), 0.0));
            if dice(i, 231 + s as i32) > 0.14 && z + 2.45 < len {
                for y in [0.45f32, 0.92] {
                    k.bar(v3(s * 2.50, y, z - 0.02), v3(s * 2.50, y - 0.06 * dice(i, 233), z + 2.38), 0.04, 0.13);
                }
            }
        }
    }
}

/// Logs in a stack, x along them.
pub fn logs(k: &mut Kit, l: f32, seed: i32) {
    for row in 0..3 {
        for i in 0..6 - row {
            let s = seed * 64 + row * 8 + i;
            let r = 0.15 + 0.03 * dice(s, 2);
            let z = (i as f32 - (5 - row) as f32 * 0.5) * 0.37;
            let o = 0.5 * (dice(s, 3) - 0.5);
            k.paint(Mat::Wood, tone(TIMBER, 0.75 + 0.5 * dice(s, 1)));
            k.cone(v3(-l * 0.5 + o, 0.13 + 0.30 * row as f32, z), v3(l * 0.5 + o, 0.13 + 0.30 * row as f32, z), r, r * 0.92, 9, true);
        }
    }
}

// ---- machines ----

/// Tub for ore on its four wheels, x along the rails (0: top of the rails).
pub fn tub(k: &mut Kit, full: bool, seed: i32) {
    let col = tone(OXIDE, 0.8 + 0.4 * dice(seed, 1));
    steel(k, DARK, 0.7);
    for s in [-1.0f32, 1.0] {
        k.girder(v3(-1.5, 0.52, s * 0.42), v3(1.5, 0.52, s * 0.42), 0.12, 0.18);
        for x in [-0.75f32, 0.75] {
            k.lathe(v3(x, 0.28, s * 0.70), Vec3::Z * s, &[(0.0, 0.0), (0.31, 0.0), (0.31, 0.03), (0.28, 0.035), (0.28, 0.12), (0.0, 0.12)], 16);
        }
        k.block(v3(s * 1.5 - 0.06, 0.42, -0.5), v3(s * 1.5 + 0.06, 0.64, 0.5), 0.02);
    }
    for x in [-0.75f32, 0.75] {
        k.tube(v3(x, 0.28, -0.71), v3(x, 0.28, 0.71), 0.06, 8);
    }
    steel(k, col, 0.62);
    // a trough, hollow: sides, ends, and the floor
    let line = [(-0.62f32, 1.62f32), (-0.55, 0.92), (-0.30, 0.62), (0.30, 0.62), (0.55, 0.92), (0.62, 1.62)];
    for w in line.windows(2) {
        let (a, b) = (w[0], w[1]);
        plate(k, [v3(-1.38, a.1, a.0), v3(-1.38, b.1, b.0), v3(1.38, b.1, b.0), v3(1.38, a.1, a.0)], 0.03, (Mat::Metal, tone(col, 0.85)));
    }
    for s in [-1.0f32, 1.0] {
        let x = s * 1.36;
        k.within(Affine3A::from_rotation_y(-std::f32::consts::FRAC_PI_2), |k| k.slab(&line, -(x + 0.025), -(x - 0.025)));
        k.bar(v3(-1.42, 1.60, s * 0.65), v3(1.42, 1.60, s * 0.65), 0.05, 0.07);
    }
    if full {
        k.paint(Mat::Gravel, ORE);
        let y = 1.35;
        let top = [v3(-1.33, y, 0.585), v3(1.33, y, 0.585), v3(1.33, y, -0.585), v3(-1.33, y, -0.585)];
        let c = v3(0.1, y + 0.42, 0.0);
        for i in 0..4 {
            k.quad([top[i], top[(i + 1) % 4], c, c]);
        }
        k.quad([top[3], top[2], top[1], top[0]]);
    }
}

/// Rope shovel that loaded the lorries: x is where it digs, `turn` that of
/// its house on the tracks. Its bucket rests on the ground.
pub fn shovel(k: &mut Kit, turn: f32) {
    let paint = [0.50, 0.30, 0.17];
    for s in [-1.0f32, 1.0] {
        let z = s * 2.35;
        let r = 0.72;
        let mut line: Vec<(f32, f32)> = Vec::new();
        for (x, from) in [(2.9f32, -0.25f32), (-2.9, 0.25)] {
            for i in 0..=6 {
                let (d, c) = ((from + if x > 0.0 { 0.5 } else { 0.0 } * i as f32 / 6.0 + if x > 0.0 { 0.0 } else { 0.5 * i as f32 / 6.0 }) * TAU).sin_cos();
                line.push((x + c * r, r - 0.06 + d * r));
            }
        }
        steel(k, DARK, 0.75);
        k.slab(&line, z - 0.55, z + 0.55);
        k.fine(1, |k| for i in 0..15 {
            let x = -2.9 + 5.8 * i as f32 / 14.0;
            k.block(v3(x - 0.13, 2.0 * r - 0.08, z - 0.6), v3(x + 0.13, 2.0 * r + 0.02, z + 0.6), 0.0);
        });
    }
    steel(k, tone(paint, 0.7), 0.65);
    k.block(v3(-2.14, 0.75, -1.9), v3(2.14, 1.55, 1.9), 0.08);
    k.lathe(v3(0.0, 1.5, 0.0), Vec3::Y, &[(0.0, 0.0), (1.9, 0.0), (1.9, 0.42), (0.0, 0.42)], 28);
    k.within(Affine3A::from_rotation_y(turn), |k| {
        steel(k, paint, 0.6);
        k.block(v3(-5.4, 1.88, -2.6), v3(2.7, 2.45, 2.6), 0.05);
        // the house: sheets, a rounded roof, a louvre on each side
        k.paint(Mat::Sheet, tone([0.50, 0.33, 0.20], 0.62));
        k.block(v3(-5.3, 2.44, -2.5), v3(1.2, 5.6, 2.5), 0.04);
        k.paint(Mat::Sheet, [0.22, 0.17, 0.14]);
        k.within(Affine3A::from_rotation_y(std::f32::consts::FRAC_PI_2), |k| k.slab(&[(-2.65, 5.58), (2.65, 5.58), (1.7, 6.2), (-1.7, 6.2)], -5.42, 1.32));
        steel(k, DARK, 0.5);
        for s in [-1.0f32, 1.0] {
            for i in 0..5 {
                let y = 3.2 + 0.34 * i as f32;
                k.fine(1, |k| k.block(v3(-4.4, y, (s * 2.49).min(s * 2.56)), v3(-2.2, y + 0.2, (s * 2.49).max(s * 2.56)), 0.0));
            }
        }
        // the driver's place, forward on the right
        steel(k, paint, 0.55);
        k.block(v3(1.2, 2.44, 1.0), v3(2.75, 3.4, 2.5), 0.04);
        k.block(v3(1.2, 4.6, 1.0), v3(2.75, 4.78, 2.5), 0.04);
        for (x, z) in [(1.27f32, 1.07f32), (2.68, 1.07), (2.68, 2.43), (1.27, 2.43)] {
            k.block(v3(x - 0.06, 3.38, z - 0.06), v3(x + 0.06, 4.62, z + 0.06), 0.0);
        }
        k.paint(Mat::Glass, [0.4, 0.42, 0.3]);
        k.quad([v3(2.70, 3.4, 2.38), v3(2.70, 3.4, 1.12), v3(2.70, 4.6, 1.12), v3(2.70, 4.6, 2.38)]);
        // A-frame, boom, stick, bucket, ropes
        steel(k, tone(paint, 0.9), 0.62);
        let (heel, tip, peak) = (v3(2.2, 2.6, 0.0), v3(13.4, 12.4, 0.0), v3(-1.6, 8.4, 0.0));
        for s in [-1.0f32, 1.0] {
            let e = Vec3::Z * s;
            k.bar(v3(0.6, 5.9, 0.0) + e * 1.3, peak + e * 0.4, 0.2, 0.2);
            k.bar(v3(-4.2, 5.9, 0.0) + e * 1.3, peak + e * 0.4, 0.18, 0.18);
            k.girder(heel + e * 1.25, tip + e * 0.45, 0.32, 0.62);
            for i in 1..5 {
                let t = i as f32 / 5.0;
                if s > 0.0 {
                    k.bar(heel.lerp(tip, t) - Vec3::Z * (1.25 - 0.8 * t), heel.lerp(tip, t) + Vec3::Z * (1.25 - 0.8 * t), 0.2, 0.24);
                }
            }
        }
        k.lathe(tip - Vec3::Z * 0.4, Vec3::Z, &[(0.0, 0.0), (0.85, 0.0), (0.75, 0.2), (0.75, 0.6), (0.85, 0.8), (0.0, 0.8)], 20);
        let pivot = heel.lerp(tip, 0.48);
        let hand = v3(12.6, 1.6, 0.0);
        let back = pivot + (pivot - hand).normalize() * 3.4;
        k.bar(back, hand, 0.42, 0.5);
        k.tube(pivot - Vec3::Z * 1.0, pivot + Vec3::Z * 1.0, 0.34, 14);
        steel(k, tone(OXIDE, 0.85), 0.72);
        // the bucket is open to the front and above
        let c = v3(13.6, 0.0, 0.0);
        for s in [-1.0f32, 1.0] {
            let z = s * 1.05;
            k.within(Affine3A::from_translation(c), |k| k.slab(&[(-1.2, 0.05), (1.2, -0.05), (1.35, 1.6), (-1.1, 2.0)], z - 0.07, z + 0.07));
        }
        k.block(c + v3(-1.22, 0.04, -0.98), c + v3(-1.02, 2.0, 0.98), 0.02);
        k.block(c + v3(-1.02, -0.08, -0.98), c + v3(1.2, 0.08, 0.98), 0.0);
        for i in 0..5 {
            let z = -0.8 + 0.4 * i as f32;
            k.fine(1, |k| k.bar(c + v3(1.1, 0.0, z), c + v3(1.65, 0.04, z), 0.16, 0.12));
        }
        k.paint(Mat::Rubber, [0.13, 0.12, 0.12]);
        for s in [-1.0f32, 1.0] {
            let e = Vec3::Z * s * 0.3;
            k.pipe(&[peak + e, tip + v3(-0.3, 0.8, 0.0) + e], 0.035, 5);
            k.pipe(&[tip + v3(0.76, 0.0, 0.0) + e, c + v3(0.1, 1.8, 0.0) + Vec3::Z * s * 1.0], 0.035, 5);
        }
    });
}
