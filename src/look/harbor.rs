//! What stands at the water and in the streets of a harbour town: boats,
//! pontoons, palms, lamps, sunshades, a light, bridges and the great wall
//! with its vaults. Everything is made up.
use super::kit::*;
use super::parts::{dice, hull};
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use macroquad::math::Affine3A;
use macroquad::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const STEEL: [f32; 3] = [0.60, 0.61, 0.60];

/// Cross-section of a hull: half its width at the rail, height of the rail,
/// depth of the keel; from left to right below the water.
fn rib(x: f32, w: f32, up: f32, deep: f32) -> Vec<Vec3> {
    let low = (-0.06f32).max(deep * 0.4);
    [(-1.0, up), (-0.97, up * 0.45), (-0.80, low), (-0.42, deep * 0.72), (0.0, deep), (0.42, deep * 0.72), (0.80, low), (0.97, up * 0.45), (1.0, up)].iter().map(|(a, y)| v3(x, *y, a * w)).collect()
}

/// Hull with a deck, bow to +x.
fn body(k: &mut Kit, l: f32, w: f32, up: f32, deep: f32, col: [f32; 3], under: [f32; 3], deck: [f32; 3]) {
    let at = [(-0.5, 0.78, 1.0, 0.55), (-0.3, 0.95, 0.97, 0.9), (0.0, 1.0, 1.0, 1.0), (0.22, 0.84, 1.07, 0.9), (0.38, 0.52, 1.15, 0.65), (0.47, 0.18, 1.21, 0.3), (0.5, 0.015, 1.24, 0.05)];
    let r: Vec<Vec<Vec3>> = at.iter().map(|a| rib(a.0 * l, a.1 * w, a.2 * up, a.3 * deep)).collect();
    k.wear = 0.04;
    // (its faces look outward in the other order)
    let out: Vec<Vec<Vec3>> = r.iter().map(|q| q.iter().rev().copied().collect()).collect();
    hull(k, &out, false, |_, j| Some((Mat::Metal, if (2..6).contains(&j) { under } else { col })));
    // the stern, and the deck a little below the rail
    k.paint(Mat::Metal, col);
    let hub = k.vert(v3(-0.5 * l, up * 0.2, 0.0), -Vec3::X);
    let s: Vec<u32> = r[0].iter().map(|p| k.vert(*p, -Vec3::X)).collect();
    for j in 0..s.len() {
        k.tri([hub, s[j], s[(j + 1) % s.len()]]);
    }
    // and the bow
    let hub = k.vert(v3(0.5 * l, up * 0.2, 0.0), Vec3::X);
    let s: Vec<u32> = r[r.len() - 1].iter().map(|p| k.vert(*p, Vec3::X)).collect();
    for j in 0..s.len() {
        k.tri([hub, s[(j + 1) % s.len()], s[j]]);
    }
    k.paint(Mat::Metal, deck);
    for q in r.windows(2) {
        // (a finger narrower than the hull, or it peeps through)
        let d = |p: Vec3| v3(p.x, p.y - 0.05, p.z * 0.985);
        k.quad([d(q[0][8]), d(q[1][8]), d(q[1][0]), d(q[0][0])]);
    }
}

/// Sailing boat, `l` long, its bow to +x, the water at 0.
pub fn yacht(k: &mut Kit, l: f32, seed: i32) {
    let r = |i: i32| dice(seed, i);
    let col = [[0.74, 0.74, 0.72], [0.72, 0.71, 0.66], [0.10, 0.15, 0.27], [0.75, 0.75, 0.74], [0.33, 0.07, 0.08]][(r(1) * 4.99) as usize];
    let (w, up) = (l * 0.155, 0.55 + l * 0.055);
    body(k, l, w, up, -0.55, col, [[0.30, 0.10, 0.09], [0.10, 0.17, 0.28], [0.12, 0.13, 0.13]][(r(2) * 2.99) as usize], [0.66, 0.64, 0.58]);
    // cabin
    let cab = [(-0.12f32, 0.52, 0.02), (-0.10, 0.52, 0.42), (0.06, 0.50, 0.38), (0.20, 0.34, 0.26), (0.27, 0.20, 0.02)];
    let ring = |c: &(f32, f32, f32)| -> Vec<Vec3> { [(-1.0, 0.0), (-0.86, 1.0), (0.86, 1.0), (1.0, 0.0)].iter().map(|(a, y)| v3(c.0 * l, up - 0.06 + y * c.2, a * c.1 * w)).collect() };
    let rings: Vec<Vec<Vec3>> = cab.iter().map(ring).collect();
    hull(k, &rings, false, |_, _| Some((Mat::Metal, [0.72, 0.72, 0.70])));
    // (closed below as well)
    for q in rings.windows(2) {
        k.quad([q[0][0], q[1][0], q[1][3], q[0][3]]);
    }
    k.fine(1, |k| {
        k.paint(Mat::Glass, [0.5, 0.5, 0.15]);
        for s in [-1.0f32, 1.0] {
            let p = |x: f32, y: f32| v3(x * l, up + y, s * w * (0.50 - 0.22 * (y - 0.1)) + s * 0.015);
            let q = [p(-0.06, 0.12), p(0.08, 0.12), p(0.08, 0.26), p(-0.06, 0.28)];
            k.quad(if s > 0.0 { q } else { [q[1], q[0], q[3], q[2]] });
        }
    });
    // mast, boom with the sail rolled up under its cover, stays
    let h = l * 1.18 + 0.8;
    let m = v3(l * 0.08, up + 0.3, 0.0);
    k.paint(Mat::Metal, [0.64, 0.65, 0.66]);
    k.cone(m - Vec3::Y * 0.3, m + Vec3::Y * h, 0.075, 0.05, 7, true);
    let b = m + v3(-0.1, 0.75, 0.0);
    k.cone(b, b - Vec3::X * l * 0.40, 0.045, 0.045, 6, true);
    k.paint(Mat::Plaster, [[0.11, 0.19, 0.36], [0.62, 0.60, 0.53], [0.33, 0.08, 0.09], [0.13, 0.30, 0.28]][(r(3) * 3.99) as usize]);
    k.lathe(b + v3(-0.08, 0.13, 0.0), -Vec3::X, &[(0.0, 0.0), (0.17, 0.05), (0.15, l * 0.2), (0.09, l * 0.39), (0.0, l * 0.395)], 8);
    k.fine(1, |k| {
        k.paint(Mat::Metal, [0.45, 0.46, 0.47]);
        let t = m + Vec3::Y * (h - 0.1);
        let y = up;
        for e in [v3(l * 0.485, y * 1.2, 0.0), v3(-l * 0.49, y, 0.0), v3(l * 0.06, y, w * 0.98), v3(l * 0.06, y, -w * 0.98)] {
            k.cone(e, t, 0.007, 0.007, 3, false);
        }
        for f in [0.42, 0.70] {
            let c = m + Vec3::Y * h * f;
            k.cone(c - Vec3::Z * w * 0.6, c + Vec3::Z * w * 0.6, 0.018, 0.018, 4, true);
        }
        // rail around the deck
        for s in [-1.0f32, 1.0] {
            let line: Vec<Vec3> = [(-0.48, 0.78, 1.0), (-0.3, 0.93, 0.97), (0.0, 0.97, 1.0), (0.22, 0.82, 1.07), (0.38, 0.50, 1.15), (0.47, 0.17, 1.21)].iter().map(|p| v3(p.0 * l, up * p.2, s * p.1 * w)).collect();
            for q in line.windows(2) {
                k.cone(q[0] + Vec3::Y * 0.55, q[1] + Vec3::Y * 0.55, 0.008, 0.008, 3, false);
                k.cone(q[1] - Vec3::Y * 0.02, q[1] + Vec3::Y * 0.55, 0.011, 0.011, 4, false);
            }
        }
    });
}

/// Motor boat, open or with a small cabin.
pub fn launch(k: &mut Kit, l: f32, seed: i32) {
    let r = |i: i32| dice(seed, i);
    let col = [[0.73, 0.73, 0.71], [0.16, 0.26, 0.40], [0.72, 0.70, 0.64], [0.12, 0.33, 0.34], [0.55, 0.12, 0.09]][(r(1) * 4.99) as usize];
    let (w, up) = (l * 0.19, 0.42 + l * 0.05);
    body(k, l, w, up, -0.38, col, [0.13, 0.14, 0.15], [0.63, 0.60, 0.53]);
    k.sharp = true;
    if r(2) < 0.45 {
        // cabin with panes all around
        k.paint(Mat::Metal, [0.72, 0.72, 0.70]);
        k.block(v3(-l * 0.02, up - 0.06, -w * 0.62), v3(l * 0.24, up + 0.62, w * 0.62), 0.0);
        k.paint(Mat::Glass, [0.5, 0.5, 0.2]);
        k.block(v3(-l * 0.01, up + 0.62, -w * 0.58), v3(l * 0.20, up + 1.12, w * 0.58), 0.0);
        k.paint(Mat::Metal, [0.72, 0.72, 0.70]);
        k.block(v3(-l * 0.05, up + 1.12, -w * 0.66), v3(l * 0.23, up + 1.19, w * 0.66), 0.0);
    } else {
        // console, seat, screen
        k.paint(Mat::Metal, [0.70, 0.70, 0.68]);
        k.block(v3(l * 0.02, up - 0.06, -0.3), v3(l * 0.12, up + 0.55, 0.3), 0.0);
        k.paint(Mat::Rubber, [0.52, 0.48, 0.42]);
        k.block(v3(-l * 0.16, up - 0.055, -w * 0.5), v3(-l * 0.05, up + 0.30, w * 0.5), 0.0);
        if r(3) < 0.5 {
            k.fine(1, |k| {
                k.paint(Mat::Plaster, [[0.12, 0.20, 0.38], [0.62, 0.60, 0.54]][(r(4) * 1.99) as usize]);
                k.block(v3(-l * 0.2, up + 1.55, -w * 0.72), v3(l * 0.16, up + 1.59, w * 0.72), 0.0);
                k.paint(Mat::Metal, STEEL);
                for (x, z) in [(-l * 0.19, -1.0), (l * 0.15, -1.0), (-l * 0.19, 1.0), (l * 0.15, 1.0f32)] {
                    k.cone(v3(x, up - 0.05, z * w * 0.68), v3(x, up + 1.55, z * w * 0.68), 0.015, 0.015, 4, false);
                }
            });
        }
    }
    k.sharp = false;
    // outboard motor
    k.paint(Mat::Metal, [0.10, 0.10, 0.11]);
    k.block(v3(-l * 0.5 - 0.36, up - 0.1, -0.17), v3(-l * 0.5 - 0.02, up + 0.42, 0.17), 0.04);
    k.block(v3(-l * 0.5 - 0.22, -0.5, -0.06), v3(-l * 0.5 - 0.08, up - 0.1, 0.06), 0.0);
}

/// Floating walkway from a to b with posts it rises and falls on.
pub fn pontoon(k: &mut Kit, a: Vec2, b: Vec2, w: f32) {
    let d = b - a;
    let l = d.length();
    let yaw = (-d.y).atan2(d.x);
    k.within(Affine3A::from_rotation_translation(Quat::from_rotation_y(yaw), v3(a.x, 0.0, a.y)), |k| {
        let n = (l / 9.0).round().max(1.0) as i32;
        for i in 0..n {
            let (x0, x1) = (l * i as f32 / n as f32 + 0.03, l * (i + 1) as f32 / n as f32 - 0.03);
            k.paint(Mat::Concrete, [0.50, 0.50, 0.48]);
            k.block(v3(x0, -0.45, -w * 0.46), v3(x1, 0.42, w * 0.46), 0.0);
            k.paint(Mat::Metal, [0.55, 0.56, 0.56]);
            k.wear = 0.2;
            for s in [-1.0f32, 1.0] {
                let z = s * w * 0.5;
                k.block(v3(x0, 0.40, z.min(z - s * 0.10)), v3(x1, 0.56, z.max(z - s * 0.10)), 0.012);
            }
            k.paint(Mat::Plank, [0.44, 0.37, 0.29]);
            k.block(v3(x0, 0.42, -w * 0.5 + 0.105), v3(x1, 0.545, w * 0.5 - 0.105), 0.0);
        }
        for i in 0..=(l / 12.0) as i32 {
            let x = 1.2 + i as f32 * 12.0;
            if x > l {
                break;
            }
            let z = (w * 0.5 + 0.17) * if i % 2 == 0 { 1.0 } else { -1.0 };
            k.paint(Mat::Metal, [0.36, 0.33, 0.30]);
            k.wear = 0.6;
            k.tube(v3(x, -9.5, z), v3(x, 2.1, z), 0.15, 10);
            k.paint(Mat::Metal, [0.70, 0.70, 0.68]);
            k.lathe(v3(x, 2.1, z), Vec3::Y, &[(0.165, 0.0), (0.165, 0.05), (0.0, 0.24)], 10);
            // water and power for the boats
            k.fine(1, |k| {
                k.paint(Mat::Metal, [0.68, 0.69, 0.68]);
                k.block(v3(x + 4.0, 0.545, -z.signum() * (w * 0.5 - 0.36) - 0.11), v3(x + 4.24, 1.42, -z.signum() * (w * 0.5 - 0.36) + 0.11), 0.03);
                k.paint(Mat::Metal, [0.12, 0.24, 0.42]);
                k.block(v3(x + 3.99, 1.20, -z.signum() * (w * 0.5 - 0.36) - 0.12), v3(x + 4.25, 1.34, -z.signum() * (w * 0.5 - 0.36) + 0.12), 0.0);
            });
        }
    });
}

/// Fan of a date palm: arching fronds of narrow leaves over a rough trunk.
pub fn palm(k: &mut Kit, foot: Vec3, h: f32, seed: i32) {
    let r = |i: i32| dice(seed, i);
    k.place(foot, r(1) * TAU);
    let lean = 0.05 * h * r(2);
    let mid = |y: f32| v3(lean * (y / h).powi(2), y, 0.0);
    k.paint(Mat::Rock, [0.22, 0.28, 0.36]);
    let n = (h / 0.55) as i32;
    for i in 0..n {
        let (a, b) = (h * i as f32 / n as f32, h * (i + 1) as f32 / n as f32);
        let w = 0.21 + 0.05 * (1.0 - a / h).powi(3);
        k.cone(mid(a) - Vec3::Y * if i == 0 { 0.3 } else { 0.0 }, mid(b), w * 0.92, w * 1.08, 9, i == n - 1);
    }
    let top = mid(h);
    k.fine(7, |k| {
        k.paint(Mat::Rock, [0.22, 0.26, 0.30]);
        k.lathe(top - Vec3::Y * 0.45, Vec3::Y, &[(0.24, 0.0), (0.36, 0.25), (0.32, 0.6), (0.0, 0.9)], 9);
    });
    let count = 36;
    for i in 0..count {
        let a = i as f32 * 2.399 + r(10 + i) * 0.4;
        let old = i as f32 / count as f32;
        // young ones stand, old ones hang
        let rise = 1.15 - 1.75 * old + 0.2 * r(40 + i);
        let l = 2.7 + 0.8 * r(70 + i);
        let (s, c) = a.sin_cos();
        let spine = |t: f32| {
            let out = l * (rise.cos() * t + 0.12 * t * t);
            let y = l * (rise.sin() * t - 0.62 * t * t);
            top + v3(c * out.max(0.12), y + 0.25, -s * out.max(0.12))
        };
        let side = v3(s, 0.0, c);
        let g = 0.85 + 0.3 * r(100 + i);
        let col = if old > 0.92 { [0.33, 0.26, 0.14] } else { [0.175 * g, 0.240 * g, 0.085 * g] };
        // further off a folded strip each side
        k.paint(Mat::Plaster, col);
        for (lod, parts) in [(8u8, 8usize), (7, 21)] {
            k.fine(lod, |k| for j in 0..parts {
                let (t0, t1) = (0.10 + 0.9 * j as f32 / parts as f32, 0.10 + 0.9 * (j + 1) as f32 / parts as f32);
                let (p, q) = (spine(t0), spine(t1));
                let w = |t: f32| 0.62 * (PI * (0.12 + 0.86 * t)).sin().max(0.05);
                for e in [-1.0f32, 1.0] {
                    let tip = |p: Vec3, t: f32| p + side * e * w(t) - Vec3::Y * 0.30 * w(t) + (q - p).normalize_or_zero() * 0.28;
                    let v = if lod == 7 {
                        // one leaf of many: it ends in a point
                        let m = p.lerp(q, 0.9);
                        [p, m, tip(p.lerp(q, 0.3), t0)]
                    } else {
                        [p, q, tip(p.lerp(q, 0.5), (t0 + t1) * 0.5)]
                    };
                    // (from afar one closed strip on each side)
                    let more = [q, tip(q, t1), tip(p.lerp(q, 0.5), (t0 + t1) * 0.5)];
                    let both = [v, [v[0], v[2], v[1]], more, [more[0], more[2], more[1]]];
                    for v in both.into_iter().take(if lod == 7 { 2 } else { 4 }) {
                        let n = (v[1] - v[0]).cross(v[2] - v[0]).normalize_or_zero();
                        let n = if n.y < 0.0 { (n * 0.4 + Vec3::Y * 0.35).normalize() } else { (n + Vec3::Y * 0.3).normalize() };
                        let i = v.map(|p| k.vert(p, n));
                        k.tri(i);
                    }
                }
            });
        }
    }
}

/// Lamp of a promenade, `h` high, its arm to +x.
pub fn lamp(k: &mut Kit, h: f32) {
    k.paint(Mat::Metal, [0.13, 0.17, 0.18]);
    k.wear = 0.15;
    k.cone(v3(0.0, -0.18, 0.0), v3(0.0, 0.7, 0.0), 0.10, 0.085, 9, true);
    k.cone(v3(0.0, 0.7, 0.0), v3(0.0, h, 0.0), 0.055, 0.04, 8, true);
    k.fine(1, |k| {
        k.pipe(&[v3(0.0, h - 0.35, 0.0), v3(0.35, h - 0.02, 0.0), v3(0.85, h + 0.08, 0.0)], 0.024, 6);
        k.lathe(v3(0.85, h - 0.10, 0.0), Vec3::Y, &[(0.20, 0.0), (0.17, 0.07), (0.06, 0.15), (0.03, 0.22), (0.0, 0.22)], 12);
        k.paint(Mat::Glass, [1.0, 0.95, 0.8]);
        k.disc(v3(0.85, h - 0.101, 0.0), -Vec3::Y, 0.17, 12);
    });
}

/// Sunshade over a table with chairs.
pub fn table(k: &mut Kit, cloth: Option<[f32; 3]>, seed: i32) {
    let r = |i: i32| dice(seed, i);
    k.paint(Mat::Metal, STEEL);
    k.wear = 0.1;
    k.cone(v3(0.0, 0.0, 0.0), v3(0.0, if cloth.is_some() { 2.55 } else { 0.7 }, 0.0), 0.025, 0.02, 6, true);
    k.lathe(v3(0.0, 0.0, 0.0), Vec3::Y, &[(0.28, 0.0), (0.28, 0.04), (0.04, 0.09)], 12);
    k.paint(Mat::Plank, [0.36, 0.27, 0.19]);
    k.lathe(v3(0.0, 0.70, 0.0), Vec3::Y, &[(0.0, 0.0), (0.42, 0.0), (0.42, 0.035), (0.0, 0.035)], 14);
    if let Some(c) = cloth {
        k.paint(Mat::Plaster, c);
        for i in 0..8 {
            let a = |i: i32| { let (s, c) = (i as f32 * TAU / 8.0).sin_cos(); v3(c * 1.45, 2.12, s * 1.45) };
            let (p, q, t) = (a(i + 1), a(i), v3(0.0, 2.6, 0.0));
            for v in [[p, q, t], [q, p, t]] {
                let n = (v[1] - v[0]).cross(v[2] - v[0]).normalize();
                let i = v.map(|p| k.vert(p, n));
                k.tri(i);
            }
            for v in [[p - Vec3::Y * 0.16, q - Vec3::Y * 0.16, q, p], [q - Vec3::Y * 0.16, p - Vec3::Y * 0.16, p, q]] {
                k.quad(v);
            }
        }
    }
    for i in 0..4 {
        if r(i) < 0.2 {
            continue;
        }
        let a = i as f32 * FRAC_PI_2 + 0.5 * (r(10 + i) - 0.5);
        k.within(Affine3A::from_rotation_y(a) * Affine3A::from_translation(v3(0.78, 0.0, 0.0)), |k| k.fine(1, |k| {
            k.sharp = true;
            k.paint(Mat::Plank, [0.42, 0.33, 0.23]);
            k.block(v3(-0.2, 0.43, -0.2), v3(0.2, 0.46, 0.2), 0.0);
            k.block(v3(0.17, 0.62, -0.2), v3(0.2, 0.86, 0.2), 0.0);
            k.paint(Mat::Metal, [0.12, 0.12, 0.12]);
            for (x, z, h) in [(-0.18, -0.18, 0.43), (-0.18, 0.18, 0.43), (0.185, -0.18, 0.86), (0.185, 0.18, 0.86)] {
                k.cone(v3(x, 0.0, z), v3(x, h, z), 0.011, 0.011, 4, false);
            }
            k.sharp = false;
        }));
    }
}

/// Bench that looks to z.
pub fn bench(k: &mut Kit) {
    k.sharp = true;
    k.paint(Mat::Concrete, [0.52, 0.50, 0.46]);
    for x in [-0.75, 0.75] {
        k.block(v3(x - 0.07, -0.1, -0.22), v3(x + 0.07, 0.42, 0.22), 0.0);
    }
    k.paint(Mat::Plank, [0.38, 0.29, 0.20]);
    for z in [-0.19, -0.03, 0.13] {
        k.block(v3(-1.0, 0.421, z - 0.065), v3(1.0, 0.465, z + 0.065), 0.0);
    }
    k.sharp = false;
}

/// The small light at the end of a mole, 7 m.
pub fn light(k: &mut Kit, col: [f32; 3]) {
    k.paint(Mat::Concrete, [0.56, 0.55, 0.52]);
    k.lathe(v3(0.0, -0.5, 0.0), Vec3::Y, &[(1.5, 0.0), (1.5, 1.0), (1.35, 1.1), (0.0, 1.1)], 20);
    k.paint(Mat::Plaster, [0.74, 0.73, 0.70]);
    k.lathe(v3(0.0, 0.6, 0.0), Vec3::Y, &[(0.85, 0.0), (0.66, 4.2)], 20);
    k.paint(Mat::Plaster, col);
    k.lathe(v3(0.0, 4.8, 0.0), Vec3::Y, &[(0.66, 0.0), (0.95, 0.18), (0.95, 0.30), (0.0, 0.30)], 20);
    k.lathe(v3(0.0, 5.1, 0.0), Vec3::Y, &[(0.42, 0.0), (0.42, 0.3)], 16);
    k.paint(Mat::Glass, [0.4, 0.9, 0.5]);
    k.lathe(v3(0.0, 5.4, 0.0), Vec3::Y, &[(0.36, 0.0), (0.36, 0.7)], 14);
    k.paint(Mat::Plaster, col);
    k.lathe(v3(0.0, 6.1, 0.0), Vec3::Y, &[(0.0, 0.0), (0.46, 0.0), (0.44, 0.12), (0.0, 0.5)], 16);
    k.fine(1, |k| {
        k.paint(Mat::Metal, [0.70, 0.70, 0.68]);
        k.wear = 0.2;
        for i in 0..12 {
            let (s, c) = (i as f32 * TAU / 12.0).sin_cos();
            let (s1, c1) = ((i + 1) as f32 * TAU / 12.0).sin_cos();
            k.cone(v3(c * 0.9, 5.1, s * 0.9), v3(c * 0.9, 6.0, s * 0.9), 0.014, 0.014, 4, false);
            for y in [5.55, 6.0] {
                k.cone(v3(c * 0.9, y, s * 0.9), v3(c1 * 0.9, y, s1 * 0.9), 0.014, 0.014, 4, false);
            }
        }
        k.paint(Mat::Wood, [0.22, 0.30, 0.24]);
        k.block(v3(0.72, 0.62, -0.38), v3(0.875, 2.5, 0.38), 0.0);
    });
}

/// Kayaks side by side on the beach.
pub fn kayak(k: &mut Kit, col: [f32; 3]) {
    let r: Vec<Vec<Vec3>> = [(-0.5f32, 0.03f32, 0.9f32), (-0.35, 0.6, 1.0), (0.0, 1.0, 1.0), (0.35, 0.6, 1.0), (0.5, 0.03, 0.9)].iter().map(|a| (0..10).map(|i| { let (s, c) = (-(i as f32) * TAU / 10.0).sin_cos(); v3(a.0 * 3.4, 0.17 + s * 0.16 * a.1.max(0.2) + (1.0 - a.1) * 0.06, c * 0.37 * a.1) }).collect()).collect();
    k.wear = 0.03;
    hull(k, &r, true, |_, _| Some((Mat::Metal, col)));
}

/// Slate and field stone, as it comes out of these hills.
pub const STONE: [f32; 3] = [0.31, 0.37, 0.46];

/// How one bay of the great wall is: closed, or a vault one can fly into.
#[derive(Clone, Copy, PartialEq)]
pub enum Bay {
    Blind,
    Vault,
}

/// One bay of the wall that carries the railway: from 0 to `l` along x, it
/// looks to z. `foot` and `top` at both ends; `open`: a way through its pier
/// to the next bay, at its beginning and its end.
pub fn bay(k: &mut Kit, l: f32, foot: [f32; 2], top: [f32; 2], deep: f32, kind: Bay, open: [bool; 2]) {
    let at = |v: [f32; 2], x: f32| v[0] + (v[1] - v[0]) * x / l;
    let from = k.v.len();
    let stone = STONE;
    let f = foot[0].min(foot[1]);
    let low = |x: f32| at(foot, x) - 0.9;
    // cap and a string course
    k.paint(Mat::Concrete, [0.55, 0.52, 0.46]);
    let c = |x0: f32, x1: f32, y0: f32, y1: f32, z: f32, back: f32, k: &mut Kit| {
        let p = |x: f32, y: f32, z: f32| v3(x, at(top, x) + y, z);
        k.quad([p(x0, y0, z), p(x1, y0, z), p(x1, y1, z), p(x0, y1, z)]);
        k.quad([p(x0, y1, z), p(x1, y1, z), p(x1, y1, back), p(x0, y1, back)]);
        k.quad([p(x0, y0, 0.0), p(x1, y0, 0.0), p(x1, y0, z), p(x0, y0, z)]);
        if back < 0.0 {
            // (closed below, or the way through a vault would count as solid)
            k.quad([p(x0, y0, back), p(x1, y0, back), p(x1, y0, 0.0), p(x0, y0, 0.0)]);
            k.quad([p(x1, y0 - 1.0, back), p(x0, y0 - 1.0, back), p(x0, y1, back), p(x1, y1, back)]);
        }
    };
    k.foot = -999.0;
    c(0.0, l, 0.85, 1.0, 0.09, -0.5, k);
    c(0.0, l, -0.35, -0.12, 0.13, 0.0, k);
    if kind == Bay::Blind {
        // every few metres a course of cut stone: so high they built in a year
        let n = ((at(top, l * 0.5) - at(foot, l * 0.5)) / 5.2) as i32;
        for i in 1..=n {
            let y = -0.35 - 4.9 * i as f32;
            if top[0].min(top[1]) + y > foot[0].max(foot[1]) + 1.2 {
                c(0.0, l, y, y + 0.30, 0.05, 0.0, k);
            }
        }
    }
    k.foot = f;
    // the pier stands out at the end of each bay
    let pier = 0.75;
    let high = at(top, l * 0.5) - at(foot, l * 0.5);
    let half = l * 0.5 - 1.15;
    let mid = l * 0.5;
    let round = half.min(high - 2.6);
    let spring = at(top, mid) - 1.7 - round;
    if kind == Bay::Blind || round < half || spring < f + 1.5 {
        k.paint(Mat::Stone, stone);
        k.quad([v3(0.0, low(0.0), 0.0), v3(l, low(l), 0.0), v3(l, top[1] + 0.85, 0.0), v3(0.0, top[0] + 0.85, 0.0)]);
    } else {
        let (x0, x1) = (mid - half, mid + half);
        const N: usize = 14;
        let arc: Vec<(f32, f32)> = (0..=N).map(|i| { let a = PI * (1.0 - i as f32 / N as f32); (mid + a.cos() * half, spring + a.sin() * round) }).collect();
        k.paint(Mat::Stone, stone);
        for (a, b) in [(0.0, x0), (x1, l)] {
            k.quad([v3(a, low(a), 0.0), v3(b, low(b), 0.0), v3(b, at(top, b) + 0.85, 0.0), v3(a, at(top, a) + 0.85, 0.0)]);
        }
        for w in arc.windows(2) {
            let ((a, y), (b, z)) = (w[0], w[1]);
            k.quad([v3(a, y, 0.0), v3(b, z, 0.0), v3(b, at(top, b) + 0.85, 0.0), v3(a, at(top, a) + 0.85, 0.0)]);
        }
        // the ring of cut stones around the arch
        k.paint(Mat::Concrete, [0.52, 0.48, 0.41]);
        for i in 0..N {
            let q = |i: usize, r: f32| { let a = PI * (1.0 - i as f32 / N as f32); v3(mid + a.cos() * (half + r), spring + a.sin() * (round + r), 0.0) };
            let e = 0.012;
            let (a, b, c, d) = (q(i, 0.0), q(i + 1, 0.0), q(i + 1, 0.52), q(i, 0.52));
            let out = Vec3::Z * 0.07;
            let (b, c) = (b.lerp(a, e), c.lerp(d, e));
            k.quad([a + out, b + out, c + out, d + out]);
            k.quad([d + out, c + out, c, d]);
            // the vault behind it
            k.paint(Mat::Stone, STONE.map(|c| c * 0.9));
            let (a, b) = (q(i, 0.0), q(i + 1, 0.0));
            let back = -Vec3::Z * deep;
            k.quad([b + out, a + out, a + back, b + back]);
            k.paint(Mat::Concrete, [0.52, 0.48, 0.41]);
        }
        // its sides, with a way through to the next one
        k.paint(Mat::Stone, STONE.map(|c| c * 0.92));
        let (gate, tall) = ((-deep + 0.75, -0.85), 5.0f32);
        for (e, x) in [x0, x1].into_iter().enumerate() {
            let y0 = low(x);
            let s = |z0: f32, z1: f32, y0: f32, y1: f32, k: &mut Kit| {
                let q = [v3(x, y0, z0), v3(x, y0, z1), v3(x, y1, z1), v3(x, y1, z0)];
                k.quad(if e == 0 { [q[1], q[0], q[3], q[2]].map(|p| p) } else { q });
            };
            // (the left side looks to +x, the right one to -x)
            let s = |a: f32, b: f32, c: f32, d: f32, k: &mut Kit| if e == 0 { let q = [v3(x, c, b), v3(x, c, a), v3(x, d, a), v3(x, d, b)]; k.quad(q) } else { s(a, b, c, d, k) };
            if open[e] && spring > at(foot, x) + 2.0 {
                let t = (at(foot, x) + tall).min(spring - 0.02);
                s(-deep, gate.0, y0, spring, k);
                s(gate.1, 0.0, y0, spring, k);
                s(gate.0, gate.1, t, spring, k);
                // half of the passage belongs to each bay
                let to = if e == 0 { 0.0 } else { l };
                let t1 = t;
                let q = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, k: &mut Kit| k.quad([a, b, c, d]);
                let (a, b) = (x.min(to), x.max(to));
                q(v3(a, y0, gate.0), v3(b, y0, gate.0), v3(b, t1, gate.0), v3(a, t1, gate.0), k);
                q(v3(b, y0, gate.1), v3(a, y0, gate.1), v3(a, t1, gate.1), v3(b, t1, gate.1), k);
                q(v3(b, t1, gate.0), v3(b, t1, gate.1), v3(a, t1, gate.1), v3(a, t1, gate.0), k);
            } else {
                s(-deep, 0.0, y0, spring, k);
            }
        }
        // the back
        k.quad([v3(x0, low(x0), -deep), v3(x1, low(x1), -deep), v3(x1, spring, -deep), v3(x0, spring, -deep)]);
        let hub = k.vert(v3(mid, spring, -deep), Vec3::Z);
        let i: Vec<u32> = arc.iter().map(|p| k.vert(v3(p.0, p.1, -deep), Vec3::Z)).collect();
        for w in i.windows(2) {
            k.tri([hub, w[1], w[0]]);
        }
    }
    // buttress between two bays
    k.paint(Mat::Stone, STONE.map(|c| c * 0.95));
    let (y0, y1) = (low(0.0), top[0] - 1.6);
    let z = 0.55;
    let p = |x: f32, y: f32, z: f32| v3(x, y, z);
    k.quad([p(-pier, y0, z + 0.45), p(pier, y0, z + 0.45), p(pier, y1, z - 0.1), p(-pier, y1, z - 0.1)]);
    k.quad([p(pier, y0, z + 0.45), p(pier, y0, 0.0), p(pier, y1, 0.0), p(pier, y1, z - 0.1)]);
    k.quad([p(-pier, y0, 0.0), p(-pier, y0, z + 0.45), p(-pier, y1, z - 0.1), p(-pier, y1, 0.0)]);
    k.paint(Mat::Concrete, [0.53, 0.50, 0.44]);
    k.quad([p(-pier, y1, z - 0.1), p(pier, y1, z - 0.1), p(pier, y1 + 0.5, 0.0), p(-pier, y1 + 0.5, 0.0)]);
    for (a, b, c) in [(p(pier, y1, z - 0.1), p(pier, y1, 0.0), p(pier, y1 + 0.5, 0.0)), (p(-pier, y1, 0.0), p(-pier, y1, z - 0.1), p(-pier, y1 + 0.5, 0.0))] {
        let n = (b - a).cross(c - a).normalize();
        let i = [a, b, c].map(|p| k.vert(p, n));
        k.tri(i);
    }
    k.weather(from, Mat::Stone, foot[0].min(foot[1]), top[0].max(top[1]));
}

/// Road or path over a gap: its line with heights, half its width.
pub fn bridge(k: &mut Kit, line: &[Vec3], w: f32, g: &dyn Fn(f32, f32) -> f32, steel: bool) {
    let n = line.len();
    let side: Vec<Vec3> = (0..n).map(|i| {
        let d = (line[(i + 1).min(n - 1)] - line[i.saturating_sub(1)]).with_y(0.0).normalize_or_zero();
        v3(-d.z, 0.0, d.x)
    }).collect();
    let deep = if steel { 0.12 } else { 0.85 };
    k.place(Vec3::ZERO, 0.0);
    k.foot = -999.0;
    let q = |i: usize, o: f32, y: f32| line[i] + side[i] * o + Vec3::Y * y;
    for i in 0..n - 1 {
        let j = i + 1;
        k.paint(if steel { Mat::Plank } else { Mat::Gravel }, if steel { [0.40, 0.35, 0.29] } else { [0.17, 0.168, 0.162] });
        k.quad([q(i, w - 0.3, 0.02), q(j, w - 0.3, 0.02), q(j, 0.3 - w, 0.02), q(i, 0.3 - w, 0.02)]);
        k.paint(if steel { Mat::Metal } else { Mat::Concrete }, if steel { [0.20, 0.27, 0.27] } else { [0.52, 0.50, 0.45] });
        k.wear = 0.4;
        k.quad([q(j, w, -deep), q(i, w, -deep), q(i, -w, -deep), q(j, -w, -deep)]);
        let up = if steel { 0.10 } else { 0.85 };
        for s in [-1.0f32, 1.0] {
            let f = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, k: &mut Kit| k.quad(if s > 0.0 { [a, b, c, d] } else { [b, a, d, c] });
            f(q(i, s * w, -deep), q(j, s * w, -deep), q(j, s * w, up), q(i, s * w, up), k);
            f(q(j, s * (w - 0.3), 0.0), q(i, s * (w - 0.3), 0.0), q(i, s * (w - 0.3), up), q(j, s * (w - 0.3), up), k);
            f(q(i, s * w, up), q(j, s * w, up), q(j, s * (w - 0.3), up), q(i, s * (w - 0.3), up), k);
            if steel {
                k.fine(1, |k| {
                    k.paint(Mat::Metal, [0.20, 0.27, 0.27]);
                    let (a, b) = (q(i, s * (w - 0.15), 0.1), q(j, s * (w - 0.15), 0.1));
                    let m = (a.distance(b) / 0.16) as usize;
                    for t in 0..m {
                        let p = a.lerp(b, t as f32 / m.max(1) as f32);
                        if p.y > g(p.x, p.z) - 0.25 {
                            k.cone(p, p + Vec3::Y * 1.0, 0.009, 0.009, 3, false);
                        }
                    }
                    if a.y.min(b.y) > g(a.x, a.z).max(g(b.x, b.z)) - 0.25 {
                        k.bar(a + Vec3::Y, b + Vec3::Y, 0.05, 0.04);
                    }
                });
                k.paint(Mat::Metal, [0.20, 0.27, 0.27]);
            }
        }
    }
    // piers where it is high above the ground
    let mut left = 5.0;
    for i in 0..n - 1 {
        let l = line[i].distance(line[i + 1]);
        let d = (line[i + 1] - line[i]).with_y(0.0).normalize_or_zero();
        let mut x = left;
        while x < l {
            let p = line[i].lerp(line[i + 1], x / l);
            let y = g(p.x, p.z);
            if p.y - deep - y > 2.0 && !steel {
                k.within(Affine3A::from_rotation_translation(Quat::from_rotation_y((-d.z).atan2(d.x)), v3(p.x, 0.0, p.z)), |k| {
                    k.foot = y;
                    k.paint(Mat::Stone, STONE);
                    k.block(v3(-0.6, y - 1.0, -w + 0.5), v3(0.6, p.y - deep, w - 0.5), 0.0);
                    k.foot = -999.0;
                });
            }
            x += 13.0;
        }
        left = x - l;
    }
}
