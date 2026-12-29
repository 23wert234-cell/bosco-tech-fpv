//! Parts of a shipyard: a dry dock with steps of concrete, a freighter cut in
//! two for a longer middle, a gantry crane, a slipway with a tug, sheds, a wall
//! of sheet piles, plates, pipes, reels, and a light on a breakwater.
//! In the frame of the dock x runs from its head to the lake, 0 is the water.
use super::iron;
pub use super::iron::tone;
use super::kit::{v3, Kit, Mat};
use super::parts::{self, dice};
use macroquad::math::Affine3A;
use macroquad::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const RUST: [f32; 3] = [0.36, 0.25, 0.19];
const CEMENT: [f32; 3] = [0.50, 0.485, 0.455];
const BLACK: [f32; 3] = [0.115, 0.125, 0.135];
/// Paint below the water line, primer of new steel, the house of the ship.
const RED: [f32; 3] = [0.30, 0.105, 0.075];
const PRIMER: [f32; 3] = [0.40, 0.22, 0.16];
const CREAM: [f32; 3] = [0.68, 0.65, 0.56];
const CRANE: [f32; 3] = [0.56, 0.42, 0.13];
const SHINE: [f32; 3] = [0.80, 0.66, 0.0];

/// The dock: its head, its gate, half its floor, floor, yard.
pub const HEAD: f32 = -38.0;
pub const GATE: f32 = 56.0;
pub const HALF: f32 = 11.5;
pub const FLOOR: f32 = -5.5;
pub const TOP: f32 = 2.4;
/// The ship: half as wide, keel, floor of the hold, deck.
pub const BEAM: f32 = 7.0;
pub const KEEL: f32 = -4.2;
pub const HOLD: f32 = -2.9;
pub const DECK: f32 = 4.2;

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn by(x: f32, y: f32, z: f32) -> Affine3A {
    Affine3A::from_translation(v3(x, y, z))
}

fn steel(k: &mut Kit, col: [f32; 3], wear: f32) {
    k.paint(Mat::Metal, col);
    k.wear = wear;
}

/// Section in z and height, drawn along x from x0 to x1.
fn along(k: &mut Kit, shape: &[(f32, f32)], x0: f32, x1: f32) {
    k.within(Affine3A::from_rotation_y(-FRAC_PI_2), |k| k.slab(shape, -x1, -x0));
}

/// A lamp under a shade, and its light.
pub fn bulb(k: &mut Kit, p: Vec3, much: f32) {
    super::ranch::bulb(k, p, much);
}

/// Quarried stone of a closed bank: its foot is shared with the neighbours,
/// above it breaks into uneven faces; no two are as high or lean the same way.
pub fn riprap(k: &mut Kit, mut base: [Vec3; 4], seed: i32) {
    if (base[1] - base[0]).cross(base[3] - base[0]).y < 0.0 {
        base.reverse();
    }
    let centre = base.iter().copied().sum::<Vec3>() * 0.25;
    let d = |i| dice(seed, i);
    let h = 0.24 + 0.85 * d(2) * d(2);
    let lean = v3(d(3) - 0.5, 0.0, d(4) - 0.5) * 0.9;
    let wet = if centre.y < 0.1 { 0.55 } else { 1.0 };
    let warm = 0.05 * (d(6) - 0.4);
    let tint = [0.315 + warm, 0.34 + 0.3 * warm, 0.355 - 0.3 * warm].map(|c| c * (0.62 + 0.62 * d(5)) * wet);
    let ring = |i: i32, width: f32, up: f32| [0, 1, 2, 3].map(|j| {
        let r = base[j as usize] - centre;
        let q = |c: i32| d(10 * i + 4 * c + j + 20) - 0.5;
        base[j as usize].lerp(centre, 1.0 - width * (1.0 + 0.34 * q(0))) + Vec3::Y * (h * (up + 0.36 * q(1)) + lean.dot(r) * 0.42 * up)
    });
    let rings = [base, ring(1, 0.90, 0.52), ring(2, 0.60, 1.0)];
    let mut face = |k: &mut Kit, p: [Vec3; 4], shade: f32| {
        k.paint(Mat::Rock, tone(tint, shade));
        for t in [[p[0], p[1], p[2]], [p[0], p[2], p[3]]] {
            let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
            // (worn edges)
            let i = t.map(|q| k.vert(q, (n + (q - centre).normalize_or_zero() * 0.22).normalize_or_zero()));
            k.tri(i);
        }
    };
    for (i, w) in rings.windows(2).enumerate() {
        for j in 0..4 {
            let n = (j + 1) % 4;
            face(k, [w[0][j], w[0][n], w[1][n], w[1][j]], [0.60, 0.94][i]);
        }
    }
    face(k, rings[2], 1.0);
}

/// Mast of lattice with four lamps that shine to x.
pub fn lights(k: &mut Kit, h: f32) {
    k.paint(Mat::Concrete, CEMENT);
    k.block(v3(-0.8, -0.7, -0.8), v3(0.8, 0.35, 0.8), 0.04);
    steel(k, [0.44, 0.45, 0.43], 0.6);
    let leg = |s: (f32, f32), y: f32| { let r = mix(0.55, 0.22, y / h); v3(s.0 * r, 0.35 + y, s.1 * r) };
    let c = [(1.0f32, 1.0f32), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
    for s in c {
        k.bar(leg(s, 0.0), leg(s, h), 0.09, 0.09);
    }
    let n = (h / 1.5) as usize;
    k.fine(1, |k| for i in 0..n {
        let (a, b) = (h * i as f32 / n as f32, h * (i + 1) as f32 / n as f32);
        for j in 0..4 {
            let (p, q) = if (i + j) % 2 == 0 { (c[j], c[(j + 1) % 4]) } else { (c[(j + 1) % 4], c[j]) };
            k.bar(leg(p, a), leg(q, b), 0.04, 0.04);
        }
    });
    k.block(v3(-0.5, h + 0.30, -1.5), v3(0.5, h + 0.38, 1.5), 0.0);
    for i in 0..4 {
        let z = -1.14 + 0.76 * i as f32;
        k.bar(v3(0.25, h + 0.38, z), v3(0.25, h + 0.75, z), 0.08, 0.08);
        k.within(by(0.35, h + 0.75, z) * Affine3A::from_rotation_z(-0.62), |k| {
            steel(k, [0.22, 0.23, 0.24], 0.5);
            k.block(v3(-0.14, -0.26, -0.30), v3(0.08, 0.26, 0.30), 0.02);
            k.paint(Mat::Rubber, SHINE);
            k.block(v3(0.082, -0.22, -0.26), v3(0.10, 0.22, 0.26), 0.0);
        });
    }
    // a wide field before it, a little falls behind
    for (x, m) in [(-10.0f32, 0.9f32), (-4.0, 1.2), (3.0, 2.2), (9.5, 2.8), (16.0, 2.6), (22.5, 1.8)] {
        for z in [-6.5f32, 0.0, 6.5] {
            let q = k.at.transform_point3(v3(x, 3.6, z));
            k.lamps.push((q, m * if z == 0.0 { 1.0 } else { 0.75 }));
        }
    }
}

/// Post at the edge of the quay with a lamp that hangs out to x.
pub fn quay_lamp(k: &mut Kit) {
    steel(k, tone(RUST, 0.9), 0.7);
    k.block(v3(-0.2, -0.3, -0.2), v3(0.2, 0.06, 0.2), 0.01);
    k.cone(v3(0.0, 0.0, 0.0), v3(0.0, 4.7, 0.0), 0.075, 0.055, 8, true);
    k.bar(v3(0.0, 4.6, 0.0), v3(0.95, 4.72, 0.0), 0.05, 0.05);
    bulb(k, v3(0.88, 4.70, 0.0), 1.5);
    for (x, m) in [(4.5f32, 2.0f32), (9.5, 1.8)] {
        for z in [-8.0f32, 0.0, 8.0] {
            let q = k.at.transform_point3(v3(x, 3.6, z));
            k.lamps.push((q, m));
        }
    }
}

/// How far step `i` of the dock's sides stands back, and its top.
const STEPS: [(f32, f32); 4] = [(0.0, -3.4), (0.85, -1.3), (1.70, 0.8), (2.55, TOP)];
pub const LIP: f32 = HALF + 2.55;

/// Floor, steps on three sides, the gate and the piers beside it.
pub fn dock(k: &mut Kit) {
    let from = k.v.len();
    let wet = |k: &mut Kit, i: i32, t: f32| k.paint(Mat::Concrete, tone(CEMENT, t * (0.88 + 0.20 * dice(i, 11)))).wear;
    // floor in slabs, with a gutter on both sides
    let n = 12;
    for i in 0..n {
        let (a, b) = (mix(HEAD, GATE + 0.75, i as f32 / n as f32), mix(HEAD, GATE + 0.75, (i + 1) as f32 / n as f32));
        for (j, (z0, z1)) in [(-HALF + 0.6, -3.6), (-3.6, 3.6), (3.6, HALF - 0.6)].into_iter().enumerate() {
            wet(k, i * 3 + j as i32, 0.78);
            k.block(v3(a, FLOOR - 0.6, z0), v3(b, FLOOR, z1), 0.012);
        }
        for s in [-1.0f32, 1.0] {
            wet(k, i, 0.5);
            k.block(v3(a, FLOOR - 0.6, (s * (HALF - 0.6)).min(s * HALF)), v3(b, FLOOR - 0.14, (s * (HALF - 0.6)).max(s * HALF)), 0.0);
        }
    }
    let m = 13;
    for (i, (back, top)) in STEPS.into_iter().enumerate() {
        let low = if i == 0 { FLOOR - 0.6 } else { STEPS[i - 1].1 };
        let x0 = HEAD - back;
        for j in 0..m {
            let (a, b) = (mix(x0, GATE, j as f32 / m as f32), mix(x0, GATE, (j + 1) as f32 / m as f32));
            for s in [-1.0f32, 1.0] {
                wet(k, 40 * i as i32 + 2 * j + (s > 0.0) as i32, 0.85 + 0.06 * i as f32);
                let (z0, z1) = (s * (HALF + back), s * (LIP + 1.6));
                k.block(v3(a, low, z0.min(z1)), v3(b, top, z0.max(z1)), 0.03);
            }
        }
        for j in 0..4 {
            wet(k, 300 + 7 * i as i32 + j, 0.85 + 0.06 * i as f32);
            let w = LIP + 1.6;
            k.block(v3(HEAD - LIP + HALF - 1.6, low, mix(-w, w, j as f32 / 4.0)), v3(x0, top, mix(-w, w, (j + 1) as f32 / 4.0)), 0.03);
        }
    }
    for s in [-1.0f32, 1.0] {
        for j in 0..2 {
            wet(k, 400 + j, 0.95);
            let (z0, z1) = (s * (HALF + 1.0), s * (LIP + 3.4));
            k.block(v3(GATE + 3.6 * j as f32, -9.4, z0.min(z1)), v3(GATE + 3.6 * (j + 1) as f32, TOP, z0.max(z1)), 0.05);
        }
    }
    k.weather(from, Mat::Concrete, FLOOR, TOP);
    // edges shod with steel, and what the water left on them
    steel(k, RUST, 0.8);
    for s in [-1.0f32, 1.0] {
        k.bar(v3(HEAD - 2.55, TOP + 0.02, s * (LIP + 0.10)), v3(GATE, TOP + 0.02, s * (LIP + 0.10)), 0.24, 0.10);
    }
    k.bar(v3(HEAD - 2.65, TOP + 0.02, -LIP), v3(HEAD - 2.65, TOP + 0.02, LIP), 0.24, 0.10);
    for (i, s) in [(0, -1.0f32), (1, 1.0)] {
        // steps of steel down to the floor
        let z = s * 9.7;
        k.stairs(v3(HEAD + 9.4 + i as f32, FLOOR, z), v3(HEAD - 2.0 + i as f32, TOP + 0.10, z), 0.95);
        k.deck(v3(HEAD - 2.55, TOP + 0.1, z - 0.6), v3(HEAD - 2.0 + i as f32, 0.0, z + 0.6));
        k.rail(&[v3(HEAD - 2.65, TOP + 0.05, s * 9.0), v3(HEAD - 2.65, TOP + 0.05, s * 4.0)]);
    }
    // the gate: a box of steel with ribs, water marks and a way over it
    let z = HALF + 1.0;
    for (y0, y1, c) in [(-6.0, -2.0, tone(RED, 0.8)), (-2.0, 0.3, tone(RED, 0.65)), (0.3, TOP + 0.1, tone(BLACK, 1.7))] {
        steel(k, c, 0.85);
        k.block(v3(GATE + 0.75, y0, -z), v3(GATE + 2.9, y1, z), 0.02);
    }
    steel(k, tone(RED, 0.7), 0.9);
    for i in 0..13 {
        let z = -11.4 + 1.9 * i as f32;
        for x in [GATE + 0.62, GATE + 3.03] {
            k.block(v3(x - 0.13, -5.4, z - 0.07), v3(x + 0.13, TOP - 0.2, z + 0.07), 0.0);
        }
    }
    for y in [-3.6f32, -1.6, 0.6] {
        k.bar(v3(GATE + 0.58, y, -z), v3(GATE + 0.58, y, z), 0.2, 0.12);
    }
    k.deck(v3(GATE + 0.8, TOP + 0.36, -z + 0.1), v3(GATE + 2.85, 0.0, z - 0.1));
    for x in [GATE + 0.85, GATE + 2.8] {
        k.rail(&[v3(x, TOP + 0.36, -z + 0.2), v3(x, TOP + 0.36, z - 0.2)]);
    }
    // Drain grates in short lengths, spaced along the foot of each wall.
    k.fine(1, |k| for s in [-1.0, 1.0] {
        steel(k, tone(RUST, 0.7), 0.76);
        for i in 0..13 {
            let x = HEAD + 3.5 + 7.2 * i as f32;
            let z = s * (HALF - 0.3);
            for j in 0..12 {
                let x = x + 0.09 * j as f32;
                k.block(v3(x, FLOOR - 0.14, z - 0.3), v3(x + 0.045, FLOOR + 0.004, z + 0.3), 0.0);
            }
        }
    });
    // green slime runs along the foot
    k.fine(1, |k| for i in 0..60 {
        let d = |c: i32| dice(i, 500 + c);
        let s = if i % 2 == 0 { -1.0 } else { 1.0 };
        let (x, l) = (HEAD + 3.1 * (i / 2) as f32 + 0.3 * d(2), 0.5 + 2.2 * d(3));
        k.paint(Mat::Concrete, tone([0.24, 0.25, 0.17], 0.7 + 0.5 * d(4)));
        k.block(v3(x, FLOOR - 0.01, s * (HALF - 0.75) - 0.12), v3(x + l, FLOOR + 0.012, s * (HALF - 0.75) + 0.12), 0.0);
    });
    for i in 0..5 {
        for s in [-1.0f32, 1.0] {
            let x = -30.0 + 20.0 * i as f32;
            steel(k, [0.30, 0.30, 0.29], 0.6);
            k.bar(v3(x, -1.3, s * (HALF + 1.35)), v3(x, 1.0, s * (HALF + 1.35)), 0.06, 0.06);
            k.bar(v3(x, 0.95, s * (HALF + 1.35)), v3(x, 1.05, s * (HALF + 0.2)), 0.05, 0.05);
            bulb(k, v3(x, 1.02, s * (HALF + 0.2)), 2.4);
        }
    }
}

/// Hatches of a stretch of the hull (from, to) and openings in its sides.
pub struct Cut<'a> {
    pub hatches: &'a [(f32, f32)],
    /// on both sides from keel to deck
    pub doors: &'a [(f32, f32)],
    /// walls across with a way through
    pub walls: &'a [f32],
    /// new steel, not painted yet
    pub fresh: bool,
    pub seed: i32,
}

const HATCH: f32 = 4.2;

/// A stretch of the hull with straight sides, x0 to x1; open at its ends.
pub fn hold(k: &mut Kit, x0: f32, x1: f32, c: &Cut) {
    let l = x1 - x0;
    let n = (l / 3.0).round() as i32;
    let x = |i: i32| x0 + l * i as f32 / n as f32;
    let hue = |i: i32, y: f32| {
        let t = 0.82 + 0.36 * dice(c.seed + i, (y * 7.0) as i32 + 3);
        if c.fresh { tone(if dice(c.seed + i, (y * 5.0) as i32) < 0.2 { RUST } else { PRIMER }, t) } else if dice(c.seed + i, (y * 9.0) as i32 + 40) < 0.13 { tone(PRIMER, t) } else if y < -0.2 { tone(RED, t) } else { tone(BLACK, t) }
    };
    let inside = |i: i32| tone([0.34, 0.27, 0.22], 0.8 + 0.4 * dice(c.seed + i, 77));
    // double bottom, its corners taken off
    for i in 0..n {
        steel(k, hue(i, -4.0), 0.62);
        along(k, &[(-5.5, KEEL), (5.5, KEEL), (BEAM, KEEL + 1.15), (BEAM, HOLD - 0.02), (-BEAM, HOLD - 0.02), (-BEAM, KEEL + 1.15)], x(i), x(i + 1));
        steel(k, inside(i), 0.55);
        k.block(v3(x(i), HOLD - 0.02, -BEAM + 0.11), v3(x(i + 1), HOLD + 0.02, BEAM - 0.11), 0.0);
    }
    let gone = |a: f32, b: f32| c.doors.iter().any(|d| a > d.0 - 0.1 && b < d.1 + 0.1);
    for i in 0..n {
        if gone(x(i), x(i + 1)) {
            continue;
        }
        for (y0, y1) in [(HOLD - 0.02, -0.1), (-0.1, 2.05), (2.05, DECK - 0.1)] {
            for s in [-1.0f32, 1.0] {
                steel(k, hue(i + if s > 0.0 { 50 } else { 0 }, y0), 0.6);
                k.block(v3(x(i), y0, (s * (BEAM - 0.11)).min(s * BEAM)), v3(x(i + 1), y1, (s * (BEAM - 0.11)).max(s * BEAM)), 0.011);
            }
        }
    }
    // deck in strips, open where the hatches are
    let mut xs: Vec<(f32, f32, bool)> = Vec::new();
    let mut at = x0;
    for h in c.hatches {
        xs.push((at, h.0, false));
        xs.push((h.0, h.1, true));
        at = h.1;
    }
    xs.push((at, x1, false));
    for (a, b, open) in xs {
        steel(k, tone(if c.fresh { PRIMER } else { [0.30, 0.20, 0.155] }, 0.9), 0.72);
        if open {
            for s in [-1.0f32, 1.0] {
                k.block(v3(a, DECK - 0.1, (s * HATCH).min(s * BEAM)), v3(b, DECK, (s * HATCH).max(s * BEAM)), 0.0);
            }
            // the frame around it, painted once
            steel(k, tone(CRANE, 0.9), 0.6);
            for s in [-1.0f32, 1.0] {
                k.block(v3(a - 0.12, DECK, s * (HATCH + 0.06) - 0.06), v3(b + 0.12, DECK + 0.62, s * (HATCH + 0.06) + 0.06), 0.01);
            }
            for e in [a - 0.06, b + 0.06] {
                k.block(v3(e - 0.06, DECK, -HATCH), v3(e + 0.06, DECK + 0.62, HATCH), 0.01);
            }
        } else {
            k.block(v3(a, DECK - 0.1, -BEAM), v3(b, DECK, BEAM), 0.0);
        }
    }
    // ribs and beams
    for i in 0..=n {
        let e = x(i).clamp(x0 + 0.12, x1 - 0.12);
        let end = i == 0 || i == n;
        steel(k, if end { tone([0.52, 0.36, 0.20], 1.0) } else { inside(i + 9) }, if end { 0.5 } else { 0.8 });
        let deep = if end { 0.42 } else { 0.30 };
        for s in [-1.0f32, 1.0] {
            if !c.doors.iter().any(|d| e > d.0 + 0.2 && e < d.1 - 0.2) {
                let (a, b) = (s * (BEAM - 0.11), s * (BEAM - 0.11 - deep));
                k.block(v3(e - 0.06, HOLD + 0.02, a.min(b)), v3(e + 0.06, DECK - 0.1, a.max(b)), 0.01);
            }
        }
        let open = c.hatches.iter().any(|h| e > h.0 - 0.1 && e < h.1 + 0.1);
        for (a, b) in if open { vec![(-BEAM + 0.2, -HATCH - 0.12), (HATCH + 0.12, BEAM - 0.2)] } else { vec![(-BEAM + 0.2, BEAM - 0.2)] } {
            k.block(v3(e - 0.06, DECK - 0.1 - deep, a), v3(e + 0.06, DECK - 0.1, b), 0.01);
        }
    }
    k.fine(1, |k| for y in [-1.6f32, -0.1, 1.0, 2.05, 3.1] {
        for s in [-1.0f32, 1.0] {
            let mut run = x0 + 0.2;
            for d in c.doors.iter().map(|d| (d.0, d.1)).chain([(x1 - 0.2, x1)]) {
                steel(k, inside((y * 4.0) as i32), 0.8);
                k.block(v3(run, y - 0.04, s * (BEAM - 0.2) - 0.10), v3(d.0, y + 0.04, s * (BEAM - 0.2) + 0.10), 0.0);
                run = d.1;
            }
        }
    });
    // cut edges of the doors: a bright frame shows the way
    for d in c.doors {
        for s in [-1.0f32, 1.0] {
            steel(k, tone(CRANE, 1.1), 0.5);
            for e in [d.0 - 0.10, d.1 + 0.10] {
                k.block(v3(e - 0.13, HOLD + 0.02, s * (BEAM + 0.02) - 0.16), v3(e + 0.13, DECK - 0.12, s * (BEAM + 0.02) + 0.16), 0.012);
            }
            k.block(v3(d.0 + 0.03, DECK - 0.42, s * (BEAM + 0.02) - 0.17), v3(d.1 - 0.03, DECK - 0.1, s * (BEAM + 0.02) + 0.17), 0.012);
        }
    }
    // Inside corners of the frames are stiffened with triangular knees.
    // Leave the side cuts and the full width of the open hatch free.
    for i in 0..=n {
        let e = x(i).clamp(x0 + 0.12, x1 - 0.12);
        if c.doors.iter().any(|d| e > d.0 && e < d.1) { continue; }
        for s in [-1.0, 1.0] {
            steel(k, inside(i + 3), 0.56);
            along(k, &[(s * 6.62, 3.84), (s * 6.62, 2.32), (s * 5.1, 3.84)], e - 0.032, e + 0.032);
            k.bar(v3(e, 2.32, s * 6.62), v3(e, 3.84, s * 5.1), 0.16, 0.075);
        }
    }
    if !c.fresh {
        for s in [-1.0, 1.0] {
            k.rail(&[v3(x0 + 0.22, DECK, s * 6.8), v3(x1 - 0.22, DECK, s * 6.8)]);
            // Faded draft marks, every two decimetres.
            k.fine(1, |k| {
                steel(k, CREAM, 0.38);
                let x = if x0 < 0.0 { x0 + 0.6 } else { x1 - 1.0 };
                for j in 0..26 {
                    let y = -2.75 + 0.2 * j as f32;
                    let w = if j % 5 == 0 { 0.44 } else { 0.18 };
                    k.block(v3(x, y, s * (BEAM + 0.005) - 0.005), v3(x + w, y + 0.06, s * (BEAM + 0.005) + 0.005), 0.0);
                }
            });
        }
    }
    for w in c.walls {
        steel(k, inside(33), 0.75);
        for (y0, y1, a, b) in [(HOLD + 0.02, DECK - 0.1, -BEAM + 0.11, -3.6), (HOLD + 0.02, DECK - 0.1, 3.6, BEAM - 0.11), (DECK - 1.2, DECK - 0.1, -3.6, 3.6)] {
            k.block(v3(w - 0.05, y0, a), v3(w + 0.05, y1, b), 0.0);
        }
        steel(k, tone(CRANE, 1.1), 0.5);
        for s in [-1.0f32, 1.0] {
            k.block(v3(w - 0.12, HOLD + 0.02, s * 3.6 - 0.10), v3(w + 0.12, DECK - 1.2, s * 3.6 + 0.10), 0.01);
        }
        k.block(v3(w - 0.12, DECK - 1.2, -3.7), v3(w + 0.12, DECK - 1.0, 3.7), 0.01);
    }
}

/// Closed plates over rings of points that go from one edge of the deck round
/// below the keel to the other; `back`: the rings follow each other to x.
fn shell(k: &mut Kit, rings: &[Vec<Vec3>], back: bool, seed: i32) {
    let r: Vec<Vec<Vec3>> = rings.iter().map(|r| if back { r.iter().rev().copied().collect() } else { r.clone() }).collect();
    parts::hull(k, &r, false, |i, j| {
        let y = (r[i][j].y + r[i][j + 1].y) * 0.5;
        // A plate spans several ribs. Stagger the butts between strakes.
        let plate = (i + j % 3) / (2 + j % 3);
        let t = 0.94 + 0.13 * dice(seed + plate as i32, j as i32 + 5);
        let old = if y < -0.1 { RED } else { BLACK };
        let patch = dice(seed + plate as i32, j as i32 + 60).powi(5) * 0.34;
        Some((Mat::Metal, tone([0, 1, 2].map(|c| mix(old[c], PRIMER[c], patch)), t)))
    });
    // what lies on top of it
    steel(k, [0.27, 0.18, 0.14], 0.72);
    for w in rings.windows(2) {
        let n = w[0].len() - 1;
        let (a, b, c, d) = (w[0][0], w[0][n], w[1][n], w[1][0]);
        k.quad(if back { [a, b, c, d] } else { [a, d, c, b] });
    }
    let end = rings.last().unwrap();
    let n = end.len() - 1;
    for j in 0..n / 2 {
        let [a, b, c, d] = [end[j], end[j + 1], end[n - j - 1], end[n - j]];
        k.quad(if back { [a, d, c, b] } else { [a, b, c, d] });
    }
}

/// The keel ends before the deck, leaving room under the counter for the screw.
fn reach(y: f32, bow: bool) -> f32 {
    let up = ((y - KEEL) / (DECK - KEEL)).clamp(0.0, 1.0);
    if bow { mix(0.86, 1.0, up) } else { mix(0.58, 1.0, up.powf(0.85)) }
}

/// Half as wide as the ship is at a height, `t` of the way to its end.
fn wide(t: f32, y: f32, bow: bool) -> f32 {
    let up = ((y - KEEL) / (DECK - KEEL)).clamp(0.0, 1.0);
    let u = (t / reach(y, bow)).min(1.0);
    let full = if bow { (1.0 - u.powf(mix(1.7, 2.6, up))).max(0.0) } else { (1.0 - u.powf(mix(1.5, 4.0, up))).max(0.0) };
    // its bilge is round
    let y = y - KEEL;
    BEAM * full * if y < 1.15 { mix(5.5 / BEAM, 1.0, y / 1.15) } else { 1.0 }
}

const LEVELS: [f32; 8] = [KEEL, KEEL + 0.45, KEEL + 1.15, -1.5, -0.1, 1.2, 2.6, DECK];

fn rings(x0: f32, x1: f32, n: usize, bow: bool) -> Vec<Vec<Vec3>> {
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let up = if bow { t * t } else { 0.3 * t * t };
            let half: Vec<Vec3> = LEVELS.iter().map(|&y| {
                let u = t * reach(y, bow);
                v3(mix(x0, x1, u), y + if y >= DECK { up } else { 0.0 }, wide(u, y, bow).max(0.05))
            }).collect();
            half.iter().rev().map(|p| v3(p.x, p.y, -p.z)).chain(half.iter().copied()).collect()
        })
        .collect()
}

/// The fore part closed by a wall at x0; its stem is at x1 (smaller).
pub fn bow(k: &mut Kit, x0: f32, x1: f32) {
    k.wear = 0.55;
    let r = rings(x0, x1, 11, true);
    shell(k, &r, false, 700);
    steel(k, [0.34, 0.27, 0.22], 0.8);
    k.block(v3(x0, HOLD + 0.02, -BEAM + 0.11), v3(x0 + 0.055, DECK - 0.1, BEAM - 0.11), 0.0);
    // bulwark
    for s in [-1.0f32, 1.0] {
        for (i, w) in r.windows(2).enumerate() {
            let p = |r: &Vec<Vec3>| if s > 0.0 { r[r.len() - 1] } else { r[0] };
            steel(k, tone(BLACK, 0.9 + 0.3 * dice(i as i32, 45)), 0.6);
            let (a, b) = (p(&w[0]), p(&w[1]));
            k.bar(a + Vec3::Y * 0.45, b + Vec3::Y * 0.45, 0.09, 1.0);
        }
    }
    // anchors, windlass, mast
    for s in [-1.0f32, 1.0] {
        let z = wide(0.62, 2.0, true);
        k.within(by(mix(x0, x1, 0.62), 1.7, s * (z + 0.12)), |k| {
            steel(k, tone(RUST, 0.8), 0.9);
            k.bar(v3(0.0, -0.9, 0.0), v3(0.0, 0.9, 0.0), 0.2, 0.2);
            k.bar(v3(-0.75, -0.55, 0.0), v3(0.0, -0.9, 0.0), 0.18, 0.24);
            k.bar(v3(0.0, -0.9, 0.0), v3(0.75, -0.55, 0.0), 0.18, 0.24);
        });
        let e = mix(x0, x1, 0.42);
        steel(k, [0.26, 0.29, 0.27], 0.7);
        k.tube(v3(e, DECK + 0.8, s * 0.5), v3(e, DECK + 0.8, s * 1.9), 0.42, 12);
        k.block(v3(e - 0.5, DECK + 0.05, s * 1.2 - 0.12), v3(e + 0.5, DECK + 0.85, s * 1.2 + 0.12), 0.02);
        for x in [0.25f32, 0.7] {
            let e = mix(x0, x1, x);
            for d in [-0.28f32, 0.28] {
                k.cone(v3(e + d, DECK, s * (wide(x, DECK, true) - 0.9)), v3(e + d, DECK + 0.6 + x * x, s * (wide(x, DECK, true) - 0.9)), 0.12, 0.12, 9, true);
            }
        }
    }
    let e = mix(x0, x1, 0.55);
    steel(k, CREAM, 0.55);
    k.cone(v3(e, DECK, 0.0), v3(e, DECK + 8.5, 0.0), 0.16, 0.08, 9, true);
    k.bar(v3(e, DECK + 6.6, -1.1), v3(e, DECK + 6.6, 1.1), 0.08, 0.08);
}

/// Round ports along a wall from a to b that looks to `n`.
fn ports(k: &mut Kit, a: Vec3, b: Vec3, n: Vec3, count: usize) {
    k.fine(1, |k| for i in 0..count {
        let p = a.lerp(b, (i as f32 + 0.5) / count as f32);
        steel(k, [0.32, 0.29, 0.22], 0.5);
        k.lathe(p, n, &[(0.27, 0.0), (0.27, 0.05), (0.20, 0.05), (0.20, 0.02)], 12);
        k.paint(Mat::Glass, [0.4, 0.5, 0.35]);
        k.disc(p + n * 0.025, n, 0.20, 12);
    });
}

/// The aft part behind a wall at x0, its stern at x1; the house stands on it.
pub fn stern(k: &mut Kit, x0: f32, x1: f32) {
    k.wear = 0.55;
    shell(k, &rings(x0, x1, 9, false), true, 760);
    steel(k, [0.34, 0.27, 0.22], 0.8);
    k.block(v3(x0 - 0.055, HOLD + 0.02, -BEAM + 0.11), v3(x0, DECK - 0.1, BEAM - 0.11), 0.0);
    // screw and rudder below the counter
    let e = mix(x0, x1, 0.80);
    steel(k, tone(RUST, 0.9), 0.85);
    k.tube(v3(e - 2.5, -2.35, 0.0), v3(e + 0.5, -2.35, 0.0), 0.28, 10);
    k.block(v3(e + 0.95, KEEL + 0.1, -0.08), v3(e + 2.15, -0.5, 0.08), 0.04);
    k.tube(v3(e + 1.25, -0.5, 0.0), v3(e + 1.25, 2.4, 0.0), 0.09, 10);
    k.within(by(e + 0.35, -2.35, 0.0) * Affine3A::from_rotation_y(FRAC_PI_2), |k| screw(k, 1.55));
    // house: three floors, each a little smaller
    let l = x1 - x0;
    let tier = [(x0 + 0.7, x0 + l * 0.80, 5.4, DECK - 0.02, DECK + 2.5), (x0 + 0.7, x0 + l * 0.66, 4.6, DECK + 2.62, DECK + 5.0), (x0 + 0.9, x0 + 4.6, 3.9, DECK + 5.12, DECK + 7.6)];
    for (i, (a, b, w, y0, y1)) in tier.into_iter().enumerate() {
        steel(k, tone(CREAM, 0.95 + 0.05 * i as f32), 0.43);
        k.block(v3(a, y0, -w), v3(b, y1, w), 0.04);
        steel(k, tone([0.34, 0.25, 0.20], 1.0), 0.66);
        k.block(v3(a - 0.5, y1, -w - if i < 2 { 0.9 } else { 0.3 }), v3(b + 0.5, y1 + 0.12, w + if i < 2 { 0.9 } else { 0.3 }), 0.01);
        if i < 2 {
            let y = y1 + 0.12;
            let (a, b, w) = (a - 0.42, b + 0.42, w + 0.82);
            k.rail(&[v3(a, y, -w), v3(b, y, -w), v3(b, y, w), v3(a, y, w)]);
            for s in [-1.0f32, 1.0] {
                ports(k, v3(tier[i].0 + 0.5, y0 + 1.55, s * tier[i].2), v3(tier[i].1 - 0.5, y0 + 1.55, s * tier[i].2), Vec3::Z * s, 4);
            }
            ports(k, v3(tier[i].0, y0 + 1.55, -tier[i].2 + 0.6), v3(tier[i].0, y0 + 1.55, tier[i].2 - 0.6), -Vec3::X, 5);
            for (z, x) in [(-w + 0.1, a + 0.1), (w - 0.1, a + 0.1), (-w + 0.1, b - 0.1), (w - 0.1, b - 0.1)] {
                steel(k, CREAM, 0.6);
                k.cone(v3(x, y0, z), v3(x, y1, z), 0.05, 0.05, 6, false);
            }
        } else {
            // the bridge has windows all round
            k.fine(1, |k| {
                k.paint(Mat::Glass, [0.35, 0.5, 0.2]);
                for j in 0..5 {
                    let z = -3.2 + 1.6 * j as f32;
                    k.quad([v3(a - 0.012, y0 + 1.15, z - 0.62), v3(a - 0.012, y0 + 1.15, z + 0.62), v3(a - 0.012, y0 + 2.0, z + 0.62), v3(a - 0.012, y0 + 2.0, z - 0.62)]);
                }
                for s in [-1.0f32, 1.0] {
                    for j in 0..2 {
                        let x = a + 0.95 + 1.6 * j as f32;
                        let q = [v3(x - 0.6, y0 + 1.15, s * (w + 0.012)), v3(x + 0.6, y0 + 1.15, s * (w + 0.012)), v3(x + 0.6, y0 + 2.0, s * (w + 0.012)), v3(x - 0.6, y0 + 2.0, s * (w + 0.012))];
                        k.quad(if s > 0.0 { q } else { [q[1], q[0], q[3], q[2]] });
                    }
                }
            });
        }
    }
    // funnel
    let f = x0 + l * 0.52;
    steel(k, tone(BLACK, 1.1), 0.7);
    k.lathe(v3(f, DECK + 5.1, 0.0), v3(0.10, 1.0, 0.0).normalize(), &[(1.25, 0.0), (1.12, 4.2), (1.20, 4.25), (1.20, 4.5), (1.0, 4.5), (1.0, 3.9), (0.0, 3.9)], 18);
    steel(k, tone(RED, 1.3), 0.6);
    k.lathe(v3(f + 0.18, DECK + 7.0, 0.0), v3(0.10, 1.0, 0.0).normalize(), &[(1.225, 0.0), (1.20, 1.0)], 18);
    steel(k, CREAM, 0.55);
    k.cone(v3(x0 + 2.4, DECK + 7.7, 0.0), v3(x0 + 2.4, DECK + 12.6, 0.0), 0.12, 0.05, 8, true);
    k.bar(v3(x0 + 2.4, DECK + 10.4, -1.2), v3(x0 + 2.4, DECK + 10.4, 1.2), 0.06, 0.06);
    bulb(k, v3(x0 + 0.35, DECK + 2.5, 3.0), 1.2);
    bulb(k, v3(x0 + 0.35, DECK + 2.5, -3.0), 1.2);
}

/// Ship's screw of bronze, looking to z, four blades.
pub fn screw(k: &mut Kit, r: f32) {
    let col = [0.46, 0.35, 0.17];
    steel(k, col, 0.35);
    k.lathe(v3(0.0, 0.0, -0.3 * r), Vec3::Z, &[(0.0, 0.0), (0.24 * r, 0.02), (0.22 * r, 0.5 * r), (0.0, 0.62 * r)], 12);
    for i in 0..4 {
        k.within(Affine3A::from_rotation_z(i as f32 * FRAC_PI_2 + 0.3) * Affine3A::from_rotation_y(0.55), |k| {
            let s = [(-0.10, 0.12), (0.10, 0.12), (0.34, 0.45), (0.36, 0.75), (0.16, 0.98), (-0.08, 0.95), (-0.28, 0.65), (-0.26, 0.35)];
            k.slab(&s.map(|p: (f32, f32)| (p.0 * r, p.1 * r)), -0.03 * r, 0.03 * r);
        });
    }
}

/// Blocks the keel lies on, from x0 to x1; `floor` below, `keel` above.
pub fn blocks(k: &mut Kit, x0: f32, x1: f32, z: &[f32], floor: f32, keel: f32, seed: i32) {
    let n = ((x1 - x0) / 2.6).round() as i32;
    for i in 0..=n {
        let x = mix(x0, x1, i as f32 / n as f32);
        for (j, z) in z.iter().enumerate() {
            let d = |c: i32| dice(seed + i * 7 + j as i32, c);
            let z = z + 0.12 * (d(1) - 0.5);
            k.paint(Mat::Concrete, tone(CEMENT, 0.8 + 0.3 * d(2)));
            k.block(v3(x - 0.45, floor - 0.02, z - 0.62), v3(x + 0.45, keel - 0.5, z + 0.62), 0.03);
            for l in 0..2 {
                k.paint(Mat::Plank, tone([0.42, 0.34, 0.26], 0.7 + 0.5 * d(3 + l)));
                k.block(v3(x - 0.36, keel - 0.5 + 0.25 * l as f32, z - 0.6 + 0.1 * d(6)), v3(x + 0.36, keel - 0.25 + 0.25 * l as f32, z + 0.55), 0.012);
            }
        }
    }
}

/// Timber that props the ship against the steps.
pub fn shore(k: &mut Kit, a: Vec3, b: Vec3, seed: i32) {
    k.paint(Mat::Plank, tone([0.46, 0.38, 0.28], 0.7 + 0.5 * dice(seed, 8)));
    k.bar(a, b, 0.24, 0.24);
    k.block(b - v3(0.25, 0.3, 0.05), b + v3(0.25, 0.3, 0.05), 0.0);
}

/// Gantry over the dock: `w` half its span, girders at `h`, along z; foot at 0.
pub fn gantry(k: &mut Kit, w: f32, h: f32) {
    for s in [-1.0f32, 1.0] {
        let z = s * w;
        // two legs on bogies, spread along the rail
        for e in [-1.0f32, 1.0] {
            steel(k, tone(CRANE, 0.95 + 0.05 * e), 0.62);
            k.bar(v3(e * 5.2, 1.38, z), v3(e * 1.9, h + 0.08, z), 0.75, 0.62);
            steel(k, [0.22, 0.23, 0.24], 0.7);
            k.block(v3(e * 5.2 - 1.5, 0.45, z - 0.33), v3(e * 5.2 + 1.5, 1.45, z + 0.33), 0.03);
            for o in [-0.85f32, 0.85] {
                k.tube(v3(e * 5.2 + o, 0.42, z - 0.12), v3(e * 5.2 + o, 0.42, z + 0.12), 0.40, 16);
            }
        }
        steel(k, CRANE, 0.62);
        k.bar(v3(-5.2, 1.85, z), v3(5.2, 1.85, z), 0.4, 0.6);
        k.bar(v3(-3.7, h * 0.52, z), v3(3.7, h * 0.52, z), 0.34, 0.45);
        k.fine(1, |k| {
            k.bar(v3(-3.6, h * 0.53, z), v3(2.1, h - 0.4, z), 0.16, 0.16);
            k.bar(v3(3.6, h * 0.53, z), v3(-2.1, h - 0.4, z), 0.16, 0.161);
        });
        k.ladder(v3(-3.48, 1.95, z + 0.6), h - 0.55);
        for y in [2.25, h * 0.52, h + 0.9] {
            let x = if y > h { -2.2 } else if y < 3.0 { -5.0 } else { -3.55 };
            k.bar(v3(x, y, z), v3(-3.48, y, z + 0.6), 0.10, 0.09);
            k.bar(v3(-3.76, y, z + 0.6), v3(-3.2, y, z + 0.6), 0.09, 0.08);
        }
        let q = k.at.transform_point3(v3(0.0, 4.0, z * 0.9));
        k.lamps.push((q, 2.2));
    }
    // two girders of boxes with ribs, longer than the span
    let out = w + 6.0;
    for x in [-1.9f32, 1.9] {
        let n = 9;
        for i in 0..n {
            steel(k, tone(CRANE, 0.86 + 0.24 * dice(i, 640 + x as i32)), 0.58);
            k.block(v3(x - 0.42, h, mix(-out, out, i as f32 / n as f32)), v3(x + 0.42, h + 1.7, mix(-out, out, (i + 1) as f32 / n as f32)), 0.02);
        }
        k.fine(1, |k| for i in 0..28 {
            let z = -out + 0.8 + (2.0 * out - 1.6) * i as f32 / 27.0;
            k.block(v3(x - 0.47, h + 0.05, z - 0.04), v3(x + 0.47, h + 1.65, z + 0.04), 0.0);
        });
        steel(k, [0.25, 0.23, 0.22], 0.7);
        k.bar(v3(x, h + 1.76, -out + 0.4), v3(x, h + 1.76, out - 0.4), 0.10, 0.13);
        let s = x.signum();
        k.deck(v3(x + s * 0.44 - if s < 0.0 { 0.8 } else { 0.0 }, h + 1.4, -out + 0.2), v3(x + s * 0.44 + if s > 0.0 { 0.8 } else { 0.0 }, 0.0, out - 0.2));
        for i in -6..=6 {
            let z = i as f32 * 4.0;
            k.bar(v3(x + s * 0.40, h + 0.3, z), v3(x + s * 1.2, h + 1.2, z), 0.09, 0.1);
        }
        let ends = (-out + 0.3, out - 0.3);
        let rail = |k: &mut Kit, a, b| k.rail(&[v3(x + s * 1.2, h + 1.4, a), v3(x + s * 1.2, h + 1.4, b)]);
        if s < 0.0 {
            rail(k, ends.0, -w + 0.1);
            rail(k, -w + 1.1, w + 0.1);
            rail(k, w + 1.1, ends.1);
        } else {
            rail(k, ends.0, ends.1);
        }
        for z in [-w, 0.0, w] {
            bulb(k, v3(x, h, z), 2.5);
        }
    }
    for z in [-out + 0.4, out - 0.4] {
        steel(k, CRANE, 0.6);
        k.block(v3(-1.48, h + 0.2, z - 0.35), v3(1.48, h + 1.4, z + 0.35), 0.02);
    }
    // the crab, its ropes and the block
    let z = 6.0;
    steel(k, [0.28, 0.34, 0.33], 0.6);
    for x in [-1.9, 1.9] {
        for dz in [-1.4, 1.4] {
            k.tube(v3(x - 0.12, h + 1.98, z + dz), v3(x + 0.12, h + 1.98, z + dz), 0.16, 12);
        }
    }
    k.block(v3(-2.3, h + 1.9, z - 1.8), v3(2.3, h + 2.2, z + 1.8), 0.03);
    k.block(v3(-1.5, h + 2.2, z - 1.4), v3(1.5, h + 4.0, z + 1.2), 0.05);
    k.tube(v3(-1.7, h + 2.7, z + 1.5), v3(1.7, h + 2.7, z + 1.5), 0.36, 14);
    steel(k, [0.12, 0.12, 0.12], 0.4);
    let low = h - 4.2;
    for o in [-0.32f32, -0.12, 0.12, 0.32] {
        k.cone(v3(o, low + 0.9, z), v3(o, h + 1.95, z), 0.028, 0.028, 5, false);
    }
    steel(k, tone(CRANE, 1.0), 0.5);
    k.block(v3(-0.5, low, z - 0.22), v3(0.5, low + 0.95, z + 0.22), 0.05);
    steel(k, [0.20, 0.20, 0.20], 0.6);
    k.pipe(&[v3(0.0, low, z), v3(0.0, low - 0.35, z), v3(0.32, low - 0.62, z), v3(0.05, low - 0.98, z), v3(-0.32, low - 0.75, z)], 0.075, 8);
    // cabin below a girder
    let z = -w + 4.0;
    steel(k, tone(CREAM, 0.9), 0.5);
    k.block(v3(2.4, h - 2.5, z - 1.1), v3(4.4, h - 0.1, z + 1.1), 0.05);
    steel(k, CRANE, 0.6);
    k.block(v3(1.6, h - 0.1, z - 0.9), v3(4.2, h, z + 0.9), 0.0);
    k.fine(1, |k| {
        k.paint(Mat::Glass, [0.4, 0.5, 0.3]);
        k.quad([v3(4.41, h - 1.7, z + 0.95), v3(4.41, h - 1.7, z - 0.95), v3(4.41, h - 0.4, z - 0.95), v3(4.41, h - 0.4, z + 0.95)]);
        k.quad([v3(2.55, h - 1.7, z + 1.11), v3(4.25, h - 1.7, z + 1.11), v3(4.25, h - 0.4, z + 1.11), v3(2.55, h - 0.4, z + 1.11)]);
    });
}

/// Rail for the crane along x, let into a strip of concrete; top at 0.
pub fn runway(k: &mut Kit, x0: f32, x1: f32) {
    let n = ((x1 - x0) / 7.0) as i32;
    for i in 0..n {
        k.paint(Mat::Concrete, tone(CEMENT, 0.85 + 0.25 * dice(i, 620)));
        k.block(v3(mix(x0, x1, i as f32 / n as f32), -0.6, -0.55), v3(mix(x0, x1, (i + 1) as f32 / n as f32), 0.035, 0.55), 0.01);
    }
    steel(k, [0.32, 0.27, 0.24], 0.6);
    k.block(v3(x0 + 0.3, 0.03, -0.05), v3(x1 - 0.3, 0.13, 0.05), 0.01);
}

/// Wall of sheet piles along x that looks to z, its cap at `top`.
pub fn piling(k: &mut Kit, l: f32, g: &super::Ground, top: f32, side: i32) {
    let seed = 1000 * side;
    let at = k.at;
    let bed = |x, z| {
        let p = at.transform_point3(v3(x, 0.0, z));
        g.at(p.x, p.z) - 0.08
    };
    let n = (l / 1.2).round() as i32;
    let e = l / n as f32;
    for i in 0..n {
        let x = i as f32 * e;
        let p = [(0.0, 0.0), (0.30, 0.0), (0.42, -0.32), (0.88, -0.32), (1.0, 0.0)].map(|q: (f32, f32)| (x + q.0 * e, q.1));
        let t = 0.75 + 0.4 * dice(seed + i, 31);
        for w in p.windows(2) {
            // dark where the waves reach
            let [a, b] = [w[0], w[1]].map(|(x, z)| bed(x, z).min(0.49));
            for (lo, hi, y1, c) in [(a, b, 0.5, tone([0.20, 0.17, 0.13], t)), (0.5, 0.5, top - 0.6, tone(RUST, t))] {
                steel(k, c, 0.85);
                k.quad([v3(w[0].0, lo, w[0].1), v3(w[1].0, hi, w[1].1), v3(w[1].0, y1, w[1].1), v3(w[0].0, y1, w[0].1)]);
            }
        }
    }
    let m = (l / 6.0).round().max(1.0) as i32;
    let from = k.v.len();
    for i in 0..m {
        k.paint(Mat::Concrete, tone(CEMENT, 0.88 + 0.24 * dice(seed + i, 32)));
        let a = if i == 0 && side == 3 { 1.3 } else { l * i as f32 / m as f32 };
        let b = if i == m - 1 && side == 4 { l - 1.3 } else { l * (i + 1) as f32 / m as f32 };
        k.block(v3(a, top - 0.62, -1.3), v3(b, top + 0.06, 0.16), 0.03);
    }
    k.weather(from, Mat::Concrete, top - 0.7, top + 0.1);
    // fenders of old timber, bollards
    for i in 0..(l / 8.0) as i32 {
        let x = 4.0 + 8.0 * i as f32;
        k.paint(Mat::Wood, tone([0.30, 0.25, 0.20], 0.7 + 0.5 * dice(seed + i, 33)));
        k.block(v3(x - 0.16, bed(x, 0.3).max(-1.6), 0.15), v3(x + 0.16, top - 0.05 + 0.2 * dice(seed + i, 34), 0.47), 0.02);
        if i % 2 == 0 {
            steel(k, [0.16, 0.16, 0.16], 0.55);
            k.lathe(v3(x + 3.0, top + 0.05, -0.6), Vec3::Y, &[(0.36, 0.0), (0.36, 0.05), (0.19, 0.08), (0.19, 0.42), (0.30, 0.50), (0.28, 0.58), (0.0, 0.62)], 12);
        }
    }
}

/// Slip down into the lake, along x from 0 at `y0` to `l` at `y1`, `w` half as
/// wide, with rails; a wall on both sides up to `top`.
pub fn slip(k: &mut Kit, l: f32, (y0, y1): (f32, f32), w: f32, top: f32, wall: f32) {
    let y = |x: f32| mix(y0, y1, x / l);
    let n = 14;
    let from = k.v.len();
    for i in 0..n {
        let (a, b) = (l * i as f32 / n as f32, l * (i + 1) as f32 / n as f32);
        k.paint(Mat::Concrete, tone(CEMENT, 0.75 + 0.25 * dice(i, 650)));
        k.slab(&[(a, y(a)), (a, y(a) - 0.9), (b, y(b) - 0.9), (b, y(b))], -w, w);
    }
    for i in 0..(wall / 6.0) as i32 {
        let (a, b) = (6.0 * i as f32, 6.0 * (i + 1) as f32);
        for s in [-1.0f32, 1.0] {
            k.paint(Mat::Concrete, tone(CEMENT, 0.85 + 0.25 * dice(i, 652 + s as i32)));
            let (p, q) = (s * w, s * (w + 0.9));
            k.block(v3(a, y(b) - 1.0, p.min(q)), v3(b, top + 0.05, p.max(q)), 0.03);
        }
    }
    k.weather(from, Mat::Concrete, y1, top);
    for s in [-1.0f32, 1.0] {
        steel(k, tone(RUST, 0.9), 0.8);
        k.bar(v3(0.5, y(0.5) + 0.06, s * 1.7), v3(l - 0.5, y(l - 0.5) + 0.06, s * 1.7), 0.10, 0.14);
    }
}

/// Tug 15 m long on a cradle, its bow to x; the rails are at 0.
pub fn tug(k: &mut Kit) {
    steel(k, tone(RUST, 0.9), 0.8);
    for s in [-1.0f32, 1.0] {
        k.girder(v3(-5.6, 0.62, s * 1.7), v3(5.6, 0.62, s * 1.7), 0.24, 0.34);
        for x in [-4.6f32, 0.0, 4.6] {
            k.tube(v3(x, 0.25, s * 1.7 - 0.09), v3(x, 0.25, s * 1.7 + 0.09), 0.26, 12);
        }
    }
    for x in [-4.6f32, 0.0, 4.6] {
        k.bar(v3(x, 0.70, -1.7), v3(x, 0.70, 1.7), 0.2, 0.2);
        k.paint(Mat::Plank, [0.36, 0.29, 0.22]);
        k.block(v3(x - 0.2, 0.8, -0.4), v3(x + 0.2, 1.0, 0.4), 0.01);
    }
    let half = |t: f32, up: f32| 2.45 * (1.0 - t.max(0.0).powf(mix(1.8, 2.8, up))).max(0.0) * (1.0 - 0.25 * (-t).max(0.0).powf(3.0)) * mix(0.28, 1.0, up.powf(0.45));
    let n = 12;
    let r: Vec<Vec<Vec3>> = (0..=n)
        .map(|i| {
            let t = -1.0 + 2.0 * i as f32 / n as f32;
            let h = 3.9 + 0.8 * t.max(0.0).powi(2) + 0.2 * t * t;
            let side: Vec<Vec3> = [0.0f32, 0.25, 0.5, 0.78, 1.0].iter().map(|u| v3(7.4 * t * mix(0.92, 1.0, *u), mix(1.0, h, *u), half(t, *u).max(0.04))).collect();
            side.iter().rev().map(|p| v3(p.x, p.y, -p.z)).chain(side.iter().copied()).collect()
        })
        .collect();
    let flip: Vec<Vec<Vec3>> = r.iter().map(|r| r.iter().rev().copied().collect()).collect();
    k.wear = 0.5;
    parts::hull(k, &flip, false, |i, j| Some((Mat::Metal, if (2..=6).contains(&j) { tone(RED, 0.9 + 0.2 * dice(i as i32, j as i32)) } else { tone([0.10, 0.17, 0.15], 0.9 + 0.3 * dice(i as i32, j as i32)) })));
    steel(k, tone(RED, 0.8), 0.6);
    let (a, b, z) = (&r[0], &r[n], r[0].len() - 1);
    // Flat stern and the narrow stem.
    for j in 0..z / 2 {
        k.quad([a[j], a[j + 1], a[z - j - 1], a[z - j]]);
        k.quad([b[j], b[z - j], b[z - j - 1], b[j + 1]]);
    }
    steel(k, [0.33, 0.24, 0.18], 0.6);
    for w in r.windows(2) {
        let y = Vec3::Y * 0.55;
        k.quad([w[0][0] - y, w[0][z] - y, w[1][z] - y, w[1][0] - y]);
        k.quad([w[0][0], w[1][0], w[1][0] - y, w[0][0] - y]);
        k.quad([w[1][z], w[0][z], w[0][z] - y, w[1][z] - y]);
    }
    // The cradle meets the bilge at the actual frames, narrower near the bow.
    for s in [-1.0f32, 1.0] {
        let side = |p: Vec3| v3(p.x, p.y, s * p.z);
        for (x, i) in [(-4.6, 2), (0.0, 6), (4.6, 10)] {
            let p = side(r[i][z - 2]);
            let shoe = p + Vec3::Z * (s * 0.08);
            steel(k, RUST, 0.76);
            k.bar(v3(x, 0.75, s * 1.7), shoe, 0.16, 0.16);
            k.paint(Mat::Plank, [0.36, 0.29, 0.22]);
            k.cube(shoe, v3(0.36, 0.24, 0.19), 0.018);
        }
        // Rubbing strake, tyre fenders and their hangers.
        steel(k, BLACK, 0.36);
        for w in r.windows(2) {
            k.bar(side(w[0][z]), side(w[1][z]), 0.13, 0.12);
        }
        for i in [1, 4, 7, 9] {
            let p = side(r[i][z]);
            let hub = p + v3(0.0, -0.66, s * 0.09);
            steel(k, BLACK, 0.18);
            k.lathe(hub, Vec3::Z * s, &[(0.24, -0.08), (0.40, -0.08), (0.46, -0.03), (0.46, 0.13), (0.40, 0.18), (0.24, 0.18), (0.24, -0.08)], 16);
            for dx in [-0.15, 0.15] {
                k.tube(p + Vec3::X * dx, hub + v3(dx, 0.32, s * 0.045), 0.027, 6);
            }
        }
        steel(k, CREAM, 0.39);
        k.bar(v3(-2.8, 5.45, s * 1.42), v3(2.82, 5.45, s * 1.42), 0.22, 0.10);
        k.rail(&[v3(-3.1, 5.5, s * 1.35), v3(0.15, 5.5, s * 1.35)]);
        bulb(k, v3(1.3, 7.5, s * 1.36), 1.3);
    }
    steel(k, CREAM, 0.55);
    k.block(v3(-3.2, 3.3, -1.45), v3(2.8, 5.5, 1.45), 0.05);
    k.block(v3(0.2, 5.5, -1.25), v3(2.7, 7.5, 1.25), 0.05);
    steel(k, [0.30, 0.22, 0.17], 0.6);
    k.block(v3(0.0, 7.5, -1.45), v3(3.0, 7.6, 1.45), 0.02);
    k.fine(1, |k| {
        k.paint(Mat::Glass, [0.35, 0.5, 0.2]);
        k.quad([v3(2.712, 6.35, 1.1), v3(2.712, 6.35, -1.1), v3(2.712, 7.2, -1.1), v3(2.712, 7.2, 1.1)]);
        k.quad([v3(0.45, 6.35, 1.262), v3(2.45, 6.35, 1.262), v3(2.45, 7.2, 1.262), v3(0.45, 7.2, 1.262)]);
        k.quad([v3(2.45, 6.35, -1.262), v3(0.45, 6.35, -1.262), v3(0.45, 7.2, -1.262), v3(2.45, 7.2, -1.262)]);
    });
    for s in [-1.0f32, 1.0] {
        ports(k, v3(-2.8, 4.7, s * 1.45), v3(2.4, 4.7, s * 1.45), Vec3::Z * s, 4);
    }
    steel(k, tone(BLACK, 1.2), 0.6);
    k.lathe(v3(-1.6, 5.45, 0.0), v3(-0.12, 1.0, 0.0).normalize(), &[(0.62, 0.0), (0.56, 2.3), (0.62, 2.32), (0.62, 2.5), (0.48, 2.5), (0.48, 2.1), (0.0, 2.1)], 14);
    steel(k, CREAM, 0.5);
    k.cone(v3(0.6, 7.55, 0.0), v3(0.6, 10.6, 0.0), 0.07, 0.04, 7, true);
    k.bar(v3(0.6, 9.5, -0.9), v3(0.6, 9.5, 0.9), 0.07, 0.08);
    k.paint(Mat::Rubber, SHINE);
    k.tube(v3(0.6, 10.6, 0.0), v3(0.6, 10.78, 0.0), 0.08, 10);
}

/// Half a shed: width, length, eaves, ridge.
pub const SHED: (f32, f32, f32, f32) = (10.5, 21.0, 9.6, 12.6);

/// Shed of steel frames in ribbed sheets, open at both ends; its ridge runs
/// along x. Plates over it are loose or gone.
pub fn shed(k: &mut Kit, low: f32) {
    let (w, l, e, r) = SHED;
    let n = 7;
    let x = |i: i32| mix(-l, l, i as f32 / n as f32);
    let slope = |z: f32| r - (r - e) * z.abs() / w;
    for i in 0..=n {
        let x = x(i).clamp(-l + 0.2, l - 0.2);
        for s in [-1.0f32, 1.0] {
            k.paint(Mat::Concrete, CEMENT);
            k.block(v3(x - 0.45, low + 0.05, s * w - 0.22), v3(x + 0.45, 0.25, s * w + 0.22), 0.03);
            steel(k, [0.30, 0.36, 0.33], 0.66);
            k.girder(v3(x, 0.25, s * w), v3(x, e - 0.05, s * w), 0.24, 0.42);
            k.girder(v3(x, e - 0.28, s * (w + 0.1)), v3(x, r - 0.28, 0.0), 0.20, 0.40);
            k.bar(v3(x, e - 1.9, s * (w - 0.2)), v3(x, e + 0.35, s * (w - 2.3)), 0.14, 0.14);
            // brackets of the crane
            k.block(v3(x - 0.12, 6.9, (s * (w - 0.2)).min(s * (w - 1.0))), v3(x + 0.12, 7.25, (s * (w - 0.2)).max(s * (w - 1.0))), 0.01);
        }
    }
    for s in [-1.0f32, 1.0] {
        steel(k, tone(CRANE, 0.8), 0.7);
        k.girder(v3(-l + 0.1, 7.45, s * (w - 0.75)), v3(l - 0.1, 7.45, s * (w - 0.75)), 0.26, 0.4);
        steel(k, [0.32, 0.30, 0.27], 0.7);
        for f in [0.12f32, 0.5, 0.88] {
            let z = s * w * (1.0 - f);
            k.bar(v3(-l - 0.3, slope(z) - 0.02, z), v3(l + 0.3, slope(z) - 0.02, z), 0.10, 0.16);
        }
        for y in [3.2f32, 6.2] {
            k.bar(v3(-l, y, s * (w + 0.18)), v3(l, y, s * (w + 0.18)), 0.09, 0.14);
        }
    }
    // the crane inside
    steel(k, CRANE, 0.6);
    for o in [-0.8f32, 0.8] {
        k.bar(v3(9.0 + o, 7.95, -w + 0.4), v3(9.0 + o, 7.95, w - 0.4), 0.3, 0.6);
    }
    k.block(v3(8.0, 8.25, -5.6), v3(10.0, 8.9, -4.0), 0.04);
    // sheets: walls and roof in panels
    let p = |a: Vec3, b: Vec3, up: Vec3, n: Vec3, k: &mut Kit| {
        let (q, t) = ([a, b, b + up, a + up], n * 0.03);
        let q = if (q[1] - q[0]).cross(q[3] - q[0]).dot(n) > 0.0 { q } else { [q[1], q[0], q[3], q[2]] };
        k.quad(q.map(|p| p + t));
        k.quad([q[1], q[0], q[3], q[2]]);
    };
    let m = 14;
    for i in 0..m {
        let (a, b) = (mix(-l - 0.35, l + 0.35, i as f32 / m as f32), mix(-l - 0.35, l + 0.35, (i + 1) as f32 / m as f32));
        for s in [-1.0f32, 1.0] {
            let d = |c: i32| dice(i * 2 + (s > 0.0) as i32, 900 + c);
            let wash = |t: f32| if t < 0.18 { tone([0.42, 0.29, 0.22], 1.0) } else if t < 0.3 { tone([0.62, 0.64, 0.62], 1.0) } else { tone([0.37, 0.45, 0.45], 0.85 + 0.3 * t) };
            let out = Vec3::Z * s;
            // skirt of concrete, sheets above it; some hang short
            k.paint(Mat::Concrete, tone(CEMENT, 0.8 + 0.3 * d(1)));
            k.block(v3(a.max(-l), low, (s * (w + 0.22)).min(s * (w + 0.45))), v3(b.min(l), 1.05, (s * (w + 0.22)).max(s * (w + 0.45))), 0.01);
            k.paint(Mat::Sheet, wash(d(2)));
            if d(3) > 0.07 {
                p(v3(a, 1.05 + 0.15 * d(4), s * (w + 0.27)), v3(b, 1.05 + 0.15 * d(4), s * (w + 0.27)), Vec3::Y * 4.0, out, k);
            }
            k.paint(Mat::Sheet, wash(d(5)));
            // a band of light: panes, some broken
            if d(6) > 0.35 {
                p(v3(a, 5.3, s * (w + 0.25)), v3(b, 5.3, s * (w + 0.25)), Vec3::Y * (e - 5.35), out, k);
            } else {
                k.paint(Mat::Glass, [0.45, 0.5, 0.25]);
                p(v3(a, 5.3, s * (w + 0.25)), v3(b, 5.3, s * (w + 0.25)), Vec3::Y * 2.4, out, k);
                k.paint(Mat::Sheet, wash(d(7)));
                p(v3(a, 7.7, s * (w + 0.25)), v3(b, 7.7, s * (w + 0.25)), Vec3::Y * (e - 7.75), out, k);
            }
            let n = v3(0.0, w, s * (r - e)).normalize();
            for h in 0..2 {
                if d(10 + h) < 0.08 {
                    continue;
                }
                let (f0, f1) = ([1.05f32, 0.48][h as usize], [0.5f32, 0.0][h as usize]);
                let lift = 0.10 + 0.035 * h as f32;
                k.paint(Mat::Sheet, wash(0.8 * d(13 + h) + 0.08));
                let (y0, y1) = (r - (r - e) * f0 + lift, r - (r - e) * f1 + lift);
                p(v3(a, y0, s * w * f0), v3(b, y0, s * w * f0), v3(0.0, y1 - y0, -s * w * (f0 - f1)), n, k);
            }
        }
    }
    steel(k, [0.36, 0.34, 0.31], 0.6);
    k.bar(v3(-l - 0.4, r + 0.17, 0.0), v3(l + 0.4, r + 0.17, 0.0), 0.5, 0.07);
    for x in [-15.0f32, -3.0, 3.0, 15.0] {
        for z in [-4.5f32, 4.5] {
            steel(k, [0.3, 0.3, 0.3], 0.5);
            k.cone(v3(x, 7.6, z), v3(x, slope(z) - 0.28, z), 0.012, 0.012, 4, false);
            bulb(k, v3(x, 7.6, z), 1.7);
        }
    }
}

/// Travelling bridge and a pair of plate rolls along the brick shop's walls.
pub fn machine_shop(k: &mut Kit) {
    steel(k, RUST, 0.7);
    for x in [-8.5, 8.5] {
        for z in [-12.0, -6.0, 0.0, 6.0, 12.0] {
            k.bar(v3(x, -0.1, z), v3(x, 5.7, z), 0.22, 0.24);
        }
        k.girder(v3(x, 5.85, -16.0), v3(x, 5.85, 16.0), 0.35, 0.30);
    }
    steel(k, CRANE, 0.55);
    for z in [3.7, 5.1] {
        k.girder(v3(-8.7, 6.33, z), v3(8.7, 6.33, z), 0.38, 0.66);
    }
    k.block(v3(-6.3, 6.66, 3.45), v3(-4.3, 7.25, 5.35), 0.05);
    for x in [-5.6, -5.0] {
        steel(k, BLACK, 0.45);
        k.tube(v3(x, 3.5, 4.4), v3(x, 6.66, 4.4), 0.035, 6);
    }
    steel(k, CRANE, 0.55);
    k.block(v3(-5.8, 3.15, 4.2), v3(-4.8, 3.6, 4.6), 0.06);
    k.bar(v3(-5.3, 3.15, 4.4), v3(-5.3, 2.8, 4.4), 0.10, 0.10);
    k.bar(v3(-5.3, 2.8, 4.4), v3(-4.95, 2.93, 4.4), 0.10, 0.10);
    for (x, z) in [(6.3, -4.0), (-6.3, 4.4)] {
        k.within(by(x, 0.0, z), |k| {
            steel(k, [0.18, 0.32, 0.29], 0.54);
            k.block(v3(-0.95, -0.1, -2.1), v3(0.95, 0.68, 2.1), 0.06);
            for s in [-1.0, 1.0] {
                k.block(v3(-0.84, 0.68, s * 1.8 - 0.18), v3(0.84, 1.94, s * 1.8 + 0.18), 0.08);
            }
            steel(k, [0.56, 0.53, 0.48], 0.24);
            for (a, b) in [(-0.38, 1.04), (0.38, 1.04), (0.0, 1.63)] {
                k.tube(v3(a, b, -1.62), v3(a, b, 1.62), 0.31, 12);
                for s in [-1.0, 1.0] {
                    k.tube(v3(a, b, 1.98 * s), v3(a, b, 2.13 * s), 0.16, 8);
                }
            }
        });
    }
    for (x, z, what) in [(-6.6, -12.0, 5), (-6.6, -8.0, 4), (6.6, 1.0, 5), (6.6, 13.0, 10)] {
        k.within(by(x, 0.0, z) * Affine3A::from_rotation_y(FRAC_PI_2), |k| gear(k, what, 139));
    }
}

/// Things that lie about in a shipyard.
pub fn gear(k: &mut Kit, what: usize, seed: i32) {
    let d = |c: i32| dice(seed * 31, c);
    match what {
        // plates in a stack on timbers
        0 => {
            for x in [-1.8f32, 0.0, 1.8] {
                k.paint(Mat::Plank, tone([0.38, 0.31, 0.24], 0.8 + 0.3 * d(1)));
                k.block(v3(x - 0.1, -0.12, -1.2), v3(x + 0.1, 0.12, 1.2), 0.0);
            }
            let n = 4 + (5.0 * d(2)) as i32;
            for i in 0..n {
                let q = |c: i32| dice(seed * 13 + i, c);
                steel(k, tone(if q(1) < 0.4 { PRIMER } else { RUST }, 0.75 + 0.5 * q(2)), 0.8);
                let (x, z) = (0.25 * (q(3) - 0.5), 0.16 * (q(4) - 0.5));
                k.block(v3(x - 2.9, 0.12 + 0.05 * i as f32, z - 1.2), v3(x + 2.9, 0.17 + 0.05 * i as f32, z + 1.2), 0.004);
            }
        }
        // pipes in a rack
        1 => {
            steel(k, [0.32, 0.33, 0.30], 0.7);
            for z in [-2.0f32, 2.0] {
                for x in [-1.3f32, 1.3] {
                    k.bar(v3(x, -0.1, z), v3(x, 1.7, z), 0.12, 0.12);
                }
                k.bar(v3(-1.3, 0.2, z), v3(1.3, 0.2, z), 0.12, 0.14);
            }
            for i in 0..11 {
                let q = |c: i32| dice(seed * 17 + i, c);
                let (row, at) = if i < 5 { (0, i) } else if i < 9 { (1, i - 5) } else { (2, i - 9) };
                let p = v3((at as f32 - 2.0 + 0.5 * row as f32) * 0.47, 0.50 + 0.41 * row as f32, 0.5 * (q(1) - 0.5));
                steel(k, tone(if q(2) < 0.3 { [0.30, 0.34, 0.33] } else { RUST }, 0.8 + 0.4 * q(3)), 0.7);
                k.lathe(p - Vec3::Z * 3.0, Vec3::Z, &[(0.23, 0.0), (0.23, 6.0), (0.20, 6.0), (0.20, 0.0), (0.23, 0.0)], 12);
            }
        }
        // reel of cable
        2 => {
            for s in [-1.0f32, 1.0] {
                k.paint(Mat::Plank, tone([0.45, 0.37, 0.27], 0.8 + 0.3 * d(3)));
                k.lathe(v3(0.0, 1.05, s * 0.52), Vec3::Z * s, &[(0.0, 0.0), (1.08, 0.0), (1.08, 0.09), (0.0, 0.09)], 20);
            }
            k.paint(Mat::Metal, [0.10, 0.10, 0.10]);
            k.lathe(v3(0.0, 1.05, -0.52), Vec3::Z, &[(0.78, 0.0), (0.82, 0.25), (0.76, 0.6), (0.80, 1.04)], 20);
        }
        // anchor and its chain
        3 => {
            steel(k, tone(RUST, 0.8), 0.85);
            k.bar(v3(-1.6, 0.35, 0.0), v3(1.4, 0.25, 0.0), 0.28, 0.24);
            for s in [-1.0f32, 1.0] {
                k.bar(v3(-1.6, 0.22, 0.0), v3(-0.4, 0.45, s * 1.0), 0.34, 0.26);
            }
            k.bar(v3(-1.75, 0.2, -0.75), v3(-1.75, 0.2, 0.75), 0.5, 0.38);
            for i in 0..26 {
                let q = |c: i32| dice(seed * 19 + i, c);
                let a = i as f32 * 0.75;
                let r = 0.35 + 0.03 * i as f32;
                let p = v3(2.6 + r * a.cos(), 0.07 + 0.06 * q(1), r * a.sin());
                let t = v3(-a.sin(), 0.12 * (q(2) - 0.5), a.cos()) * 0.17;
                k.bar(p - t, p + t, if i % 2 == 0 { 0.20 } else { 0.07 }, if i % 2 == 0 { 0.07 } else { 0.18 });
            }
        }
        // bottles of gas in a cage
        4 => {
            steel(k, [0.35, 0.36, 0.34], 0.6);
            k.block(v3(-0.75, 0.02, -0.5), v3(0.75, 0.1, 0.5), 0.0);
            for (x, z) in [(-0.72f32, -0.47f32), (0.72, -0.47), (-0.72, 0.47), (0.72, 0.47)] {
                k.bar(v3(x, -0.1, z), v3(x, 1.75, z), 0.05, 0.05);
            }
            for y in [0.6f32, 1.2, 1.74] {
                k.bar(v3(-0.72, y, -0.47), v3(0.72, y, -0.47), 0.03, 0.05);
                for x in [-0.72f32, 0.72] {
                    k.bar(v3(x, y, -0.47), v3(x, y, 0.47), 0.03, 0.05);
                }
            }
            for i in 0..8 {
                let c = [[0.36, 0.10, 0.08], [0.12, 0.22, 0.30], [0.45, 0.45, 0.42]][i % 3];
                steel(k, c, 0.5);
                k.lathe(v3(-0.51 + 0.34 * (i % 4) as f32, 0.1, if i < 4 { -0.2 } else { 0.18 }), Vec3::Y, &[(0.0, 0.0), (0.115, 0.01), (0.115, 1.2), (0.05, 1.36), (0.05, 1.5), (0.0, 1.5)], 10);
            }
        }
        // welder's bench with a shield
        5 => {
            steel(k, [0.30, 0.29, 0.27], 0.7);
            k.block(v3(-1.1, 0.82, -0.5), v3(1.1, 0.88, 0.5), 0.01);
            for (x, z) in [(-1.0f32, -0.4f32), (1.0, -0.4), (-1.0, 0.4), (1.0, 0.4)] {
                k.bar(v3(x, -0.05, z), v3(x, 0.82, z), 0.07, 0.07);
            }
            steel(k, [0.42, 0.20, 0.09], 0.4);
            k.block(v3(1.5, 0.12, -0.4), v3(2.3, 1.0, 0.35), 0.04);
            steel(k, [0.2, 0.2, 0.2], 0.4);
            for z in [-0.42f32, 0.38] {
                k.tube(v3(1.65, 0.14, z - 0.03), v3(1.65, 0.14, z + 0.03), 0.14, 10);
                k.tube(v3(2.15, 0.14, z - 0.03), v3(2.15, 0.14, z + 0.03), 0.14, 10);
            }
            steel(k, tone(RUST, 0.8), 0.8);
            k.bar(v3(-0.6, 0.93, -0.1), v3(0.5, 0.93, 0.1), 0.1, 0.1);
        }
        // beams
        6 => iron::scrap(k, 0, seed),
        // Corrugated stores with paired locking bars.
        8 => {
            let col = [[0.23, 0.32, 0.32], PRIMER, [0.43, 0.38, 0.28]][seed as usize % 3];
            k.paint(Mat::Sheet, col);
            k.block(v3(-3.0, -0.08, -1.2), v3(3.0, 2.55, 1.2), 0.04);
            k.fine(1, |k| {
                steel(k, tone(col, 0.75), 0.65);
                for s in [-1.0, 1.0] {
                    for y in [0.12, 2.50] {
                        k.bar(v3(-3.0, y, s * 1.22), v3(3.0, y, s * 1.22), 0.06, 0.12);
                    }
                    for z in [0.22, 0.91] {
                        k.bar(v3(3.04, 0.08, s * z), v3(3.04, 2.51, s * z), 0.08, 0.08);
                    }
                }
            });
        }
        // Counterbalanced fork truck, forks parked on the ground.
        9 => {
            steel(k, CRANE, 0.62);
            k.block(v3(-1.47, 0.32, -0.65), v3(1.1, 0.69, 0.65), 0.08);
            k.block(v3(-1.47, 0.69, -0.65), v3(-0.48, 1.32, 0.65), 0.09);
            k.block(v3(-0.85, 2.28, -0.72), v3(0.84, 2.38, 0.72), 0.025);
            steel(k, BLACK, 0.35);
            k.block(v3(-0.45, 0.69, -0.32), v3(0.16, 1.07, 0.32), 0.04);
            k.block(v3(-0.45, 1.07, -0.32), v3(-0.33, 1.55, 0.32), 0.04);
            for s in [-1.0, 1.0] {
                for x in [-1.0, 0.81] {
                    k.paint(Mat::Rubber, BLACK);
                    k.tube(v3(x, 0.38, s * 0.65), v3(x, 0.38, s * 0.93), 0.42, 12);
                    steel(k, CRANE, 0.45);
                    k.tube(v3(x, 0.38, s * 0.93), v3(x, 0.38, s * 0.97), 0.21, 10);
                    steel(k, BLACK, 0.45);
                    k.bar(v3(x, 0.69, s * 0.59), v3(x * 0.78, 2.28, s * 0.59), 0.10, 0.10);
                }
                k.girder(v3(1.16, 0.16, s * 0.45), v3(1.16, 3.0, s * 0.45), 0.17, 0.2);
                k.bar(v3(1.26, 0.11, s * 0.45), v3(1.26, 0.92, s * 0.45), 0.12, 0.12);
                k.bar(v3(1.26, 0.11, s * 0.45), v3(2.66, 0.11, s * 0.45), 0.16, 0.08);
            }
            k.bar(v3(1.16, 2.92, -0.45), v3(1.16, 2.92, 0.45), 0.12, 0.15);
        }
        10 => {
            steel(k, CRANE, 0.72);
            for x in [-1.35, 1.35] {
                for z in [-0.72, 0.72] {
                    k.bar(v3(x, -0.12, z), v3(x, 1.02, z * 0.58), 0.12, 0.12);
                }
                k.bar(v3(x, 1.06, -0.85), v3(x, 1.06, 0.85), 0.18, 0.12);
            }
            steel(k, PRIMER, 0.67);
            k.girder(v3(-2.1, 1.32, 0.0), v3(2.1, 1.32, 0.0), 0.26, 0.40);
        }
        // frames of a ship, leaning on each other
        _ => for i in 0..4 {
            let x = 0.5 * i as f32;
            steel(k, tone(if i == 2 { PRIMER } else { RUST }, 0.8 + 0.1 * i as f32), 0.75);
            k.bar(v3(x, 0.05, -1.6), v3(x + 0.25, 2.6, -1.4), 0.12, 0.3);
            k.bar(v3(x, 0.12, -1.7), v3(x, 0.12, 1.9), 0.12, 0.3);
            k.bar(v3(x + 0.12, 1.2, -1.45), v3(x, 0.25, -0.3), 0.08, 0.2);
        },
    }
}

/// Scaffold of tubes along x: bays, floors.
pub fn scaffold(k: &mut Kit, bays: usize, floors: usize) {
    let (b, h) = (2.4, 2.0);
    let l = bays as f32 * b;
    for i in 0..=bays {
        for z in [0.0f32, 1.1] {
            steel(k, [0.45, 0.45, 0.42], 0.6);
            k.cone(v3(i as f32 * b, -0.05, z), v3(i as f32 * b, h * floors as f32 + 1.1, z), 0.03, 0.03, 6, false);
        }
        for f in 1..=floors {
            k.bar(v3(i as f32 * b, h * f as f32 - 0.06, 0.0), v3(i as f32 * b, h * f as f32 - 0.06, 1.1), 0.045, 0.045);
        }
    }
    for f in 1..=floors {
        let y = h * f as f32;
        steel(k, [0.45, 0.45, 0.42], 0.6);
        for z in [0.14, 0.96] {
            k.bar(v3(0.0, y - 0.067, z), v3(l, y - 0.067, z), 0.055, 0.074);
        }
        for i in 0..bays * 2 {
            k.paint(Mat::Plank, tone([0.50, 0.42, 0.31], 0.7 + 0.5 * dice(i as i32, f as i32)));
            let x = i as f32 * b * 0.5;
            k.block(v3(x + 0.01, y - 0.03, 0.05), v3(x + b * 0.5 - 0.01, y + 0.02, 1.05), 0.0);
        }
        steel(k, [0.45, 0.45, 0.42], 0.6);
        for z in [0.0f32, 1.1] {
            for up in [0.0f32, 1.0] {
                k.cone(v3(0.0, y + up - 0.06, z), v3(l, y + up - 0.06, z), 0.026, 0.026, 5, false);
            }
        }
        k.fine(1, |k| for i in 0..bays {
            let (a, c) = (i as f32 * b, (i + 1) as f32 * b);
            let (a, c) = if (i + f) % 2 == 0 { (a, c) } else { (c, a) };
            k.cone(v3(a, y - h, 1.13), v3(c, y, 1.13), 0.024, 0.024, 5, false);
        });
    }
}

/// Light at the end of the breakwater: tower, gallery, lantern; `low` its foot.
pub fn beacon(k: &mut Kit, low: f32) {
    let from = k.v.len();
    k.paint(Mat::Concrete, tone(CEMENT, 1.0));
    k.block(v3(-2.6, low, -2.6), v3(2.6, 0.5, 2.6), 0.08);
    k.weather(from, Mat::Concrete, low, 0.6);
    let from = k.v.len();
    k.paint(Mat::Plaster, [0.74, 0.73, 0.68]);
    k.lathe(v3(0.0, 0.48, 0.0), Vec3::Y, &[(1.75, 0.0), (1.68, 0.6), (1.35, 5.2)], 20);
    k.paint(Mat::Plaster, [0.40, 0.11, 0.08]);
    k.lathe(v3(0.0, 5.68, 0.0), Vec3::Y, &[(1.35, 0.0), (1.18, 2.4)], 20);
    k.weather(from, Mat::Plaster, 0.5, 8.0);
    steel(k, tone(BLACK, 1.4), 0.6);
    k.lathe(v3(0.0, 8.06, 0.0), Vec3::Y, &[(1.15, 0.0), (1.85, 0.28), (1.85, 0.40), (0.0, 0.40)], 20);
    let r: Vec<Vec3> = (0..=10).map(|i| { let (s, c) = (TAU * i as f32 / 10.0).sin_cos(); v3(1.72 * c, 8.46, 1.72 * s) }).collect();
    k.rail(&r);
    k.paint(Mat::Rubber, SHINE);
    k.lathe(v3(0.0, 8.46, 0.0), Vec3::Y, &[(0.82, 0.0), (0.82, 1.55)], 10);
    steel(k, BLACK, 0.32);
    for i in 0..10 {
        let (s, c) = (i as f32 * TAU / 10.0).sin_cos();
        k.bar(v3(0.82 * c, 8.46, 0.82 * s), v3(0.82 * c, 10.0, 0.82 * s), 0.065, 0.065);
    }
    steel(k, [0.40, 0.11, 0.08], 0.55);
    k.lathe(v3(0.0, 10.0, 0.0), Vec3::Y, &[(0.0, 0.0), (1.02, 0.0), (0.98, 0.1), (0.35, 0.75), (0.16, 0.8), (0.16, 1.05), (0.0, 1.12)], 14);
    let q = k.at.transform_point3(v3(0.0, 9.2, 0.0));
    k.lamps.push((q, 6.0));
    // a door towards the land
    k.fine(1, |k| {
        steel(k, [0.16, 0.24, 0.20], 0.6);
        k.block(v3(-1.80, 0.5, -0.5), v3(-1.60, 2.5, 0.5), 0.02);
    });
}

/// Mooring float: an old pontoon with tyres, along x, its deck at 0.5.
pub fn pontoon(k: &mut Kit, l: f32, w: f32) {
    steel(k, tone(RUST, 0.8), 0.8);
    k.block(v3(-l, -0.9, -w), v3(l, 0.42, w), 0.05);
    k.paint(Mat::Plank, [0.36, 0.31, 0.25]);
    k.block(v3(-l + 0.1, 0.42, -w + 0.1), v3(l - 0.1, 0.5, w - 0.1), 0.01);
    for i in 0..(l / 1.6) as i32 {
        let x = -l + 1.2 + 3.2 * i as f32;
        for s in [-1.0f32, 1.0] {
            k.paint(Mat::Metal, [0.07, 0.07, 0.07]);
            k.lathe(v3(x, 0.05, s * w), Vec3::Z * s, &[(0.22, 0.0), (0.42, 0.02), (0.45, 0.10), (0.42, 0.18), (0.24, 0.20)], 14);
        }
    }
    let _ = PI;
}
