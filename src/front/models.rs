//! What stands and drives on a FRONT, made here from a few shapes: posts under
//! nets, jammers, guns, carriers in cages, trucks, and what is left of them.
//! The front is -Z, the ground at 0. Colours of the side are `paint`.
use super::*;
use crate::minigames::geo::*;

pub const TEAM: [Color; 2] = [Color::new(0.16, 0.42, 0.86, 1.0), Color::new(0.95, 0.47, 0.08, 1.0)];

const WOOD: Color = Color::new(0.36, 0.27, 0.18, 1.0);
const EARTH: Color = Color::new(0.30, 0.235, 0.165, 1.0);
const DARK: Color = Color::new(0.045, 0.043, 0.04, 1.0);
const STEEL: Color = Color::new(0.24, 0.25, 0.25, 1.0);
const DRAB: Color = Color::new(0.27, 0.285, 0.20, 1.0);
const CANVAS: Color = Color::new(0.33, 0.32, 0.23, 1.0);
const SACK: Color = Color::new(0.50, 0.43, 0.31, 1.0);

/// Always the same numbers, 0 to 1.
pub struct Rnd(pub u32);
impl Rnd {
    pub fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    /// -1 to 1
    pub fn s(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }
}

pub struct Models {
    /// by kind, as `SIZE`: whole, and burnt out
    pub whole: [Geo; 7],
    pub burnt: [Geo; 7],
    /// what protects it, while it does
    pub net: Geo,
    pub cage: Geo,
    /// turns to what it aims at
    pub barrels: Geo,
    pub dish: Geo,
}

/// A sack, flattened by those on top of it.
fn sack(g: &mut Geo, at: Vec3, yaw: f32, r: &mut Rnd) {
    let (q, k) = (Quat::from_rotation_y(yaw + r.s() * 0.12), 0.82 + r.f() * 0.3);
    let ring = |x: f32, s: f32| -> Vec<Vec3> {
        [(0.0, 0.10), (0.17, 0.075), (0.20, 0.0), (0.17, -0.085), (0.0, -0.10), (-0.17, -0.085), (-0.20, 0.0), (-0.17, 0.075)].iter().map(|p| at + q * vec3(x, p.1 * s + 0.1, p.0 * s)).collect()
    };
    let c = mul(SACK, k);
    g.skin(&[ring(-0.34, 0.55), ring(-0.27, 1.0), ring(0.27, 1.0), ring(0.34, 0.55)], 0.95, |_, k| mul(c, if k == 4 { 0.55 } else { 1.0 }));
}

/// Sacks in `rows` from one place to another.
fn wall(g: &mut Geo, a: Vec3, b: Vec3, rows: usize, r: &mut Rnd) {
    let d = b - a;
    let n = (d.length() / 0.62).ceil().max(1.0) as usize;
    let yaw = (-d.z).atan2(d.x);
    for row in 0..rows {
        for k in 0..n - (row % 2).min(n - 1) {
            let u = (k as f32 + 0.5 + 0.5 * (row % 2) as f32) / n as f32;
            sack(g, a + d * u + Vec3::Y * (row as f32 * 0.17), yaw, r);
        }
    }
}

/// Heaped earth: a ridge with a rough back.
fn berm(g: &mut Geo, a: Vec3, b: Vec3, high: f32, wide: f32, r: &mut Rnd) {
    let d = b - a;
    let side = Vec3::Y.cross(d.normalize_or(Vec3::X));
    let n = (d.length() / 0.9).ceil().max(2.0) as usize;
    let rings: Vec<Vec<Vec3>> = (0..=n).map(|i| {
        let u = i as f32 / n as f32;
        let k = (u.min(1.0 - u) * n as f32 * 0.6 + 0.25).min(1.0) * (0.84 + 0.3 * r.f());
        let p = a + d * u;
        [(-1.0, -0.25), (-0.62, 0.55), (-0.15, 0.97), (0.2, 1.0), (0.66, 0.5), (1.0, -0.25)].iter().map(|q| p + side * (q.0 * wide * (0.9 + 0.2 * r.f())) + Vec3::Y * (q.1 * high * k)).collect()
    }).collect();
    let shade: Vec<f32> = (0..(n + 1) * 6).map(|_| 0.8 + r.f() * 0.4).collect();
    g.skin(&rings, 1.0, |i, k| mul(EARTH, shade[i * 6 + k] * if k == 2 || k == 3 { 1.12 } else { 0.86 }));
}

fn log(g: &mut Geo, a: Vec3, b: Vec3, rad: f32, k: f32) {
    g.tube(a, b, rad, rad * 0.9, 6, mul(WOOD, k), 0.95);
}

/// A net between four posts: strands with rags in them, seen through.
fn net(g: &mut Geo, half: Vec3, open: &[usize], step: f32, r: &mut Rnd) {
    let y = half.y;
    let c = [vec3(-half.x, 0.0, -half.z), vec3(half.x, 0.0, -half.z), vec3(half.x, 0.0, half.z), vec3(-half.x, 0.0, half.z)];
    for p in c {
        log(g, p, p + Vec3::Y * (y + 0.15), 0.06, 0.9);
    }
    let strand = |g: &mut Geo, a: Vec3, b: Vec3, sag: f32, k: f32| {
        // two flat bands across each other are seen from every side
        let m = (a + b) * 0.5 - Vec3::Y * sag;
        let col = mul(rgb(0.20, 0.215, 0.145), k);
        for (a, b) in [(a, m), (m, b)] {
            let d = (b - a).normalize_or(Vec3::X);
            let w = d.cross(Vec3::Y).normalize_or(Vec3::X) * 0.014;
            let u = d.cross(w).normalize_or(Vec3::Y) * 0.014;
            for w in [w, u] {
                g.quad([a - w, b - w, b + w, a + w], col, 1.0);
                g.quad([a + w, b + w, b - w, a - w], col, 1.0);
            }
        }
    };
    let rag = |g: &mut Geo, p: Vec3, n: Vec3, r: &mut Rnd| {
        let x = n.any_orthonormal_vector();
        let q = Quat::from_axis_angle(n, r.f() * 6.3);
        let (x, z) = (q * x * (0.16 + r.f() * 0.26), q * n.cross(x) * (0.07 + r.f() * 0.12));
        let p = p + n * 0.02 * r.s();
        let col = [rgb(0.235, 0.255, 0.145), rgb(0.31, 0.275, 0.175), rgb(0.17, 0.195, 0.115), rgb(0.37, 0.34, 0.235)][(r.f() * 3.99) as usize];
        g.quad([p - x - z, p + x - z, p + x + z, p - x + z], col, 1.0);
        g.quad([p - x + z, p + x + z, p + x - z, p - x - z], mul(col, 0.7), 1.0);
    };
    let grid = |g: &mut Geo, o: Vec3, u: Vec3, v: Vec3, sag: f32, r: &mut Rnd| {
        let (nu, nv) = ((u.length() / step).round().max(1.0) as usize, (v.length() / step).round().max(1.0) as usize);
        let n = u.cross(v).normalize_or(Vec3::Y);
        for i in 0..=nu {
            let a = o + u * (i as f32 / nu as f32);
            strand(g, a, a + v, sag, 0.85 + 0.3 * r.f());
        }
        for j in 0..=nv {
            let a = o + v * (j as f32 / nv as f32);
            strand(g, a, a + u, sag, 0.85 + 0.3 * r.f());
        }
        for _ in 0..(nu * nv) as f32 as usize * 2 / 3 {
            let (a, b) = (r.f(), r.f());
            let hang = 4.0 * sag * (a * (1.0 - a)).min(b * (1.0 - b));
            rag(g, o + u * a + v * b - Vec3::Y * hang, n, r);
        }
    };
    let up = Vec3::Y * y;
    grid(g, c[0] + up, c[1] - c[0], c[3] - c[0], 0.22, r);
    for s in (0..4).filter(|s| !open.contains(s)) {
        grid(g, c[s] + Vec3::Y * 0.25, c[(s + 1) % 4] - c[s], up - Vec3::Y * 0.25, 0.0, r);
    }
}

fn post() -> Geo {
    let (mut g, mut r) = (Geo::default(), Rnd(5));
    // dug in: walls of sacks, a roof of logs under earth, the way in at the back
    wall(&mut g, vec3(-2.3, 0.0, -2.2), vec3(2.3, 0.0, -2.2), 5, &mut r);
    wall(&mut g, vec3(-2.3, 0.0, 2.1), vec3(-2.3, 0.0, -2.2), 5, &mut r);
    wall(&mut g, vec3(2.3, 0.0, -2.2), vec3(2.3, 0.0, 2.1), 5, &mut r);
    wall(&mut g, vec3(-2.3, 0.0, 2.1), vec3(-0.8, 0.0, 2.1), 5, &mut r);
    wall(&mut g, vec3(0.8, 0.0, 2.1), vec3(2.3, 0.0, 2.1), 5, &mut r);
    g.block(vec3(0.0, 0.42, -0.1), vec3(2.1, 0.42, 2.0), 0.0, DARK);
    for i in 0..13 {
        let x = -2.45 + i as f32 * 0.41;
        log(&mut g, vec3(x, 0.98 + 0.03 * r.s(), -2.5), vec3(x + 0.05 * r.s(), 0.98, 2.25), 0.13, 0.75 + 0.4 * r.f());
    }
    berm(&mut g, vec3(-2.3, 1.06, -0.9), vec3(2.3, 1.06, -0.9), 0.5, 1.5, &mut r);
    berm(&mut g, vec3(-2.2, 1.02, 0.9), vec3(2.2, 1.02, 0.9), 0.36, 1.2, &mut r);
    berm(&mut g, vec3(-3.6, 0.0, -3.1), vec3(3.6, 0.0, -3.1), 0.9, 1.0, &mut r);
    for s in [-1.0f32, 1.0] {
        berm(&mut g, vec3(s * 3.2, 0.0, -3.0), vec3(s * 3.3, 0.0, 2.6), 0.75, 0.9, &mut r);
        log(&mut g, vec3(s * 0.75, 0.0, 2.3), vec3(s * 0.75, 1.1, 2.3), 0.09, 0.8);
    }
    log(&mut g, vec3(-0.95, 1.05, 2.3), vec3(0.95, 1.05, 2.3), 0.1, 0.9);
    // crates, a can, an aerial, and the colour of the side on a board
    g.block(vec3(1.5, 0.22, 3.1), vec3(0.42, 0.22, 0.28), 0.3, mul(DRAB, 1.1));
    g.block(vec3(1.45, 0.58, 3.12), vec3(0.34, 0.15, 0.25), 0.12, mul(WOOD, 1.25));
    g.tube(vec3(-1.5, 0.0, 3.0), vec3(-1.5, 0.62, 3.0), 0.2, 0.2, 10, mul(STEEL, 0.9), 0.5);
    g.tube(vec3(-1.9, 1.1, -1.4), vec3(-1.95, 3.1, -1.45), 0.025, 0.012, 4, STEEL, 0.4);
    g.block(vec3(0.0, 1.34, 2.38), vec3(0.62, 0.2, 0.03), 0.0, paint(0.92));
    g
}

fn jammer() -> Geo {
    let (mut g, mut r) = (Geo::default(), Rnd(11));
    // three legs, a mast that goes up in pieces, its boxes at the foot
    for k in 0..3 {
        let a = k as f32 * 2.094 + 0.4;
        g.tube(vec3(a.sin() * 1.15, 0.0, a.cos() * 1.15), vec3(0.0, 1.9, 0.0), 0.045, 0.04, 6, STEEL, 0.45);
        g.tube(vec3(a.sin() * 2.1, 0.0, a.cos() * 2.1), vec3(0.0, 3.9, 0.0), 0.009, 0.009, 3, rgb(0.1, 0.1, 0.1), 0.6);
    }
    for (y0, y1, w) in [(0.0, 1.9, 0.075), (1.9, 3.3, 0.055), (3.3, 4.55, 0.04)] {
        g.tube(vec3(0.0, y0, 0.0), vec3(0.0, y1, 0.0), w, w, 8, mul(DRAB, 1.05), 0.5);
        g.tube(vec3(0.0, y1 - 0.06, 0.0), vec3(0.0, y1 + 0.03, 0.0), w * 1.5, w * 1.5, 8, STEEL, 0.4);
    }
    g.block(vec3(0.75, 0.42, 0.55), vec3(0.42, 0.42, 0.3), 0.35, DRAB);
    g.block(vec3(0.75, 0.86, 0.55), vec3(0.36, 0.03, 0.25), 0.35, mul(DRAB, 0.7));
    g.block(vec3(-0.7, 0.3, 0.65), vec3(0.38, 0.3, 0.28), -0.2, mul(STEEL, 1.2));
    g.tube(vec3(-0.45, 0.6, 0.7), vec3(-0.42, 0.85, 0.7), 0.04, 0.04, 6, DARK, 0.7);
    g.block(vec3(0.62, 0.45, 0.86), vec3(0.2, 0.16, 0.02), 0.35, paint(0.95));
    for (a, b) in [(vec3(0.5, 0.5, 0.45), vec3(0.05, 1.2, 0.05)), (vec3(-0.5, 0.3, 0.5), vec3(0.5, 0.06, 0.5))] {
        g.tube(a, b, 0.02, 0.02, 4, DARK, 0.8);
    }
    wall(&mut g, vec3(-1.5, 0.0, -1.25), vec3(1.5, 0.0, -1.25), 3, &mut r);
    wall(&mut g, vec3(1.5, 0.0, -1.25), vec3(1.55, 0.0, 0.4), 2, &mut r);
    wall(&mut g, vec3(-1.55, 0.0, 0.4), vec3(-1.5, 0.0, -1.25), 2, &mut r);
    g
}

/// The head of a jammer, which turns slowly.
fn dish() -> Geo {
    let mut g = Geo::default();
    for k in 0..4 {
        let q = Quat::from_rotation_y(k as f32 * std::f32::consts::FRAC_PI_2);
        g.cube(Mat4::from_rotation_translation(q, q * vec3(0.0, 0.25, -0.24)), vec3(0.19, 0.42, 0.035), mul(CANVAS, 1.5), 0.6);
        g.cube(Mat4::from_rotation_translation(q, q * vec3(0.0, 0.25, -0.28)), vec3(0.15, 0.37, 0.01), mul(CANVAS, 1.2), 0.5);
        let a = q * vec3(0.3, 0.72, -0.3);
        g.tube(a * vec3(0.4, 1.0, 0.4), a + Vec3::Y * 0.65, 0.016, 0.01, 4, DARK, 0.5);
    }
    g
}

fn gun(decoy: bool) -> Geo {
    let (mut g, mut r) = (Geo::default(), Rnd(23));
    for k in 0..7 {
        // a ring with a gap at the back
        let a = |k: f32| (k - 3.5) * 0.76 + std::f32::consts::PI;
        let p = |k: f32| vec3(a(k).sin() * 1.75, 0.0, a(k).cos() * 1.75);
        wall(&mut g, p(k as f32), p(k as f32 + 1.0), 4, &mut r);
    }
    for k in 0..4 {
        let a = k as f32 * 1.571 + 0.785;
        g.tube(vec3(0.0, 0.75, 0.0), vec3(a.sin() * 1.1, 0.03, a.cos() * 1.1), 0.06, 0.05, 5, if decoy { mul(WOOD, 1.2) } else { STEEL }, 0.5);
    }
    g.tube(vec3(0.0, 0.5, 0.0), vec3(0.0, 1.5, 0.0), 0.2, 0.16, 10, if decoy { mul(WOOD, 1.3) } else { DRAB }, 0.5);
    g.block(vec3(0.95, 0.25, 0.85), vec3(0.3, 0.22, 0.2), 0.5, mul(DRAB, 1.1));
    g
}

/// What turns on it; the middle is 2 m up.
fn barrels() -> Geo {
    let mut g = Geo::default();
    g.block(Vec3::ZERO, vec3(0.3, 0.26, 0.42), 0.0, DRAB);
    g.block(vec3(0.0, 0.3, 0.12), vec3(0.2, 0.1, 0.2), 0.0, mul(DRAB, 0.75));
    for s in [-1.0f32, 1.0] {
        g.tube(vec3(s * 0.2, 0.02, -0.4), vec3(s * 0.2, 0.02, -1.75), 0.045, 0.035, 8, mul(STEEL, 0.6), 0.35);
        g.tube(vec3(s * 0.2, 0.02, -1.7), vec3(s * 0.2, 0.02, -1.92), 0.06, 0.06, 8, mul(STEEL, 0.5), 0.35);
        g.block(vec3(s * 0.5, -0.06, 0.08), vec3(0.17, 0.2, 0.26), 0.0, mul(DRAB, 0.9));
        g.block(vec3(s * 0.34, 0.1, -0.5), vec3(0.02, 0.36, 0.5), 0.0, paint(0.62));
    }
    // its eye
    g.tube(vec3(0.0, 0.42, 0.0), vec3(0.0, 0.42, -0.26), 0.13, 0.16, 10, rgb(0.12, 0.13, 0.14), 0.3);
    g
}

fn carrier(decoy: bool) -> Geo {
    let mut g = Geo::default();
    let body = if decoy { mul(rgb(0.37, 0.36, 0.27), 1.0) } else { DRAB };
    let hull: Vec<Vec<Vec3>> = [(-3.05, 0.62, 0.95, 1.05), (-2.35, 0.5, 1.42, 1.24), (-1.2, 0.46, 1.72, 1.3), (2.75, 0.46, 1.74, 1.3), (3.0, 0.6, 1.62, 1.26)]
        .iter()
        .map(|&(z, lo, hi, w)| [(w * 0.72, lo), (w, lo + 0.32), (w, hi - 0.32), (w * 0.8, hi), (-w * 0.8, hi), (-w, hi - 0.32), (-w, lo + 0.32), (-w * 0.72, lo)].iter().map(|p| vec3(p.0, p.1, z)).collect())
        .collect();
    g.skin(&hull, 0.7, |i, k| mul(body, if matches!(k, 0 | 7) { 0.45 } else if matches!(k, 1 | 6) { 0.72 } else { 1.0 + 0.06 * (i % 2) as f32 }));
    for s in [-1.0f32, 1.0] {
        // tracks: a band around the wheels
        g.block(vec3(s * 1.08, 0.5, 0.0), vec3(0.22, 0.42, 2.55), 0.0, rgb(0.10, 0.095, 0.085));
        for z in 0..5 {
            let z = -2.0 + z as f32;
            g.tube(vec3(s * 1.28, 0.4, z), vec3(s * 1.34, 0.4, z), 0.34, 0.32, 12, mul(body, 0.8), 0.7);
            g.tube(vec3(s * 1.33, 0.4, z), vec3(s * 1.36, 0.4, z), 0.12, 0.1, 8, mul(STEEL, 0.9), 0.5);
        }
        for (z, y) in [(-2.5, 0.62), (2.5, 0.6)] {
            g.tube(vec3(s * 0.86, y, z), vec3(s * 1.3, y, z), 0.36, 0.36, 12, rgb(0.11, 0.105, 0.095), 0.9);
        }
        g.block(vec3(s * 1.2, 1.0, 0.0), vec3(0.2, 0.03, 2.7), 0.0, mul(body, 0.85));
        g.block(vec3(s * 1.31, 1.2, 0.9), vec3(0.06, 0.14, 0.5), 0.0, mul(CANVAS, 1.1));
        g.cube(Mat4::from_translation(vec3(s * 0.8, 1.12, -2.72)), vec3(0.11, 0.07, 0.05), rgb(0.7, 0.68, 0.55), 0.3);
        g.block(vec3(s * 1.315, 1.34, -0.5), vec3(0.012, 0.16, 0.3), 0.0, paint(0.85));
    }
    // hatches, a box of stores, a spare track, a small turret
    g.tube(vec3(-0.45, 1.7, -0.9), vec3(-0.45, 1.8, -0.9), 0.34, 0.32, 12, mul(body, 1.1), 0.6);
    g.tube(vec3(0.3, 1.7, 0.1), vec3(0.3, 2.05, 0.1), 0.55, 0.45, 12, mul(body, 1.05), 0.6);
    g.tube(vec3(0.3, 1.92, -0.3), vec3(0.3, 1.98, -1.5), 0.04, 0.03, 6, mul(STEEL, 0.6), 0.4);
    g.block(vec3(-0.4, 1.86, 1.6), vec3(0.6, 0.14, 0.5), 0.08, mul(CANVAS, 1.15));
    g.tube(vec3(-1.0, 2.0, 2.2), vec3(0.2, 2.0, 2.2), 0.15, 0.15, 8, mul(CANVAS, 0.9), 0.95);
    g.block(vec3(0.0, 1.05, 3.0), vec3(0.62, 0.5, 0.05), 0.0, mul(body, 0.7));
    g.tube(vec3(1.0, 1.7, 2.3), vec3(1.05, 3.5, 2.5), 0.018, 0.008, 4, DARK, 0.5);
    g
}

/// Bars all round, open at the back.
fn cage() -> Geo {
    let (mut g, mut r) = (Geo::default(), Rnd(37));
    let bar = |g: &mut Geo, a: Vec3, b: Vec3, w: f32| g.tube(a, b, w, w, 4, mul(STEEL, 0.95 + 0.3 * r.f()), 0.6);
    let mut bar = bar;
    let (x, y0, y1, z0, z1) = (1.85, 0.75, 2.75, -3.5, 3.2);
    for s in [-1.0f32, 1.0] {
        for i in 0..8 {
            let y = y0 + (y1 - y0) * i as f32 / 7.0;
            bar(&mut g, vec3(s * x, y, z0), vec3(s * x, y, z1), 0.018);
        }
        for z in [z0, -1.2, 1.1, z1] {
            bar(&mut g, vec3(s * x, y0, z), vec3(s * x, y1, z), 0.032);
            bar(&mut g, vec3(s * 1.2, 1.15, z * 0.85), vec3(s * x, 1.15, z), 0.025);
        }
    }
    for i in 0..8 {
        let y = y0 + (y1 - y0) * i as f32 / 7.0;
        bar(&mut g, vec3(-x, y, z0), vec3(x, y, z0), 0.018);
    }
    for i in 0..14 {
        let z = z0 + (z1 - z0) * i as f32 / 13.0;
        bar(&mut g, vec3(-x, y1, z), vec3(x, y1, z), 0.018);
    }
    for i in 0..5 {
        let v = -x + 2.0 * x * i as f32 / 4.0;
        bar(&mut g, vec3(v, y1, z0), vec3(v, y1, z1), 0.026);
    }
    g
}

fn truck() -> Geo {
    let mut g = Geo::default();
    let body = mul(DRAB, 1.12);
    g.block(vec3(0.0, 0.78, 0.1), vec3(0.42, 0.12, 3.3), 0.0, rgb(0.13, 0.13, 0.12));
    // the cab, with its bonnet in front
    let cab: Vec<Vec<Vec3>> = [(-3.5, 0.72, 1.3, 1.0), (-2.75, 0.68, 1.5, 1.08), (-2.55, 0.68, 2.25, 1.1), (-1.45, 0.68, 2.3, 1.1)]
        .iter()
        .map(|&(z, lo, hi, w)| [(w, lo), (w, hi - 0.18), (w * 0.86, hi), (-w * 0.86, hi), (-w, hi - 0.18), (-w, lo)].iter().map(|p| vec3(p.0, p.1, z)).collect())
        .collect();
    g.skin(&cab, 0.6, |_, k| mul(body, if matches!(k, 0 | 5) { 0.6 } else { 1.0 }));
    let glass = rgb(0.07, 0.09, 0.10);
    g.quad([vec3(-0.85, 1.6, -2.77), vec3(0.85, 1.6, -2.77), vec3(0.82, 2.14, -2.63), vec3(-0.82, 2.14, -2.63)].map(|p| vec3(-p.x, p.y, p.z)), glass, 0.15);
    g.block(vec3(0.0, 1.05, -3.52), vec3(0.6, 0.2, 0.03), 0.0, rgb(0.08, 0.08, 0.075));
    g.block(vec3(0.0, 0.68, -3.62), vec3(1.1, 0.1, 0.07), 0.0, mul(STEEL, 1.1));
    for s in [-1.0f32, 1.0] {
        g.quad(if s > 0.0 { [vec3(1.115, 1.55, -1.6), vec3(1.115, 1.55, -2.45), vec3(1.10, 2.05, -2.4), vec3(1.10, 2.05, -1.6)] } else { [vec3(-1.115, 1.55, -2.45), vec3(-1.115, 1.55, -1.6), vec3(-1.10, 2.05, -1.6), vec3(-1.10, 2.05, -2.4)] }, glass, 0.15);
        g.cube(Mat4::from_translation(vec3(s * 0.8, 1.02, -3.54)), vec3(0.12, 0.1, 0.04), rgb(0.75, 0.73, 0.6), 0.25);
        g.block(vec3(s * 1.1, 1.25, -2.0), vec3(0.02, 0.17, 0.28), 0.0, paint(0.85));
        for z in [-2.75, 1.0, 2.25] {
            g.tube(vec3(s * 0.72, 0.52, z), vec3(s * 1.16, 0.52, z), 0.52, 0.52, 14, rgb(0.055, 0.053, 0.05), 0.95);
            g.tube(vec3(s * 1.15, 0.52, z), vec3(s * 1.18, 0.52, z), 0.27, 0.24, 10, mul(body, 0.8), 0.6);
        }
        g.block(vec3(s * 1.0, 1.1, -2.75), vec3(0.2, 0.05, 0.68), 0.0, mul(body, 0.8));
        g.tube(vec3(s * 1.15, 1.6, -2.6), vec3(s * 1.35, 1.9, -2.65), 0.015, 0.015, 4, DARK, 0.6);
        g.block(vec3(s * 1.38, 1.95, -2.66), vec3(0.03, 0.16, 0.09), 0.0, DARK);
    }
    // the bed under canvas, drawn over hoops
    g.block(vec3(0.0, 1.12, 1.15), vec3(1.2, 0.22, 2.35), 0.0, mul(WOOD, 0.95));
    let hoop = |z: f32, k: f32| -> Vec<Vec3> { [(1.2, 1.3), (1.2, 2.25), (0.95, 2.62), (0.0, 2.76), (-0.95, 2.62), (-1.2, 2.25), (-1.2, 1.3)].iter().map(|p| vec3(p.0 * k, 1.3 + (p.1 - 1.3) * k, z)).collect() };
    let rings: Vec<Vec<Vec3>> = (0..9).map(|i| hoop(-1.2 + i as f32 * 0.5875, if i % 2 == 0 { 1.0 } else { 0.965 })).collect();
    g.skin(&rings, 0.95, |i, k| mul(CANVAS, if i % 2 == 0 { 1.1 } else { 0.9 } * if matches!(k, 0 | 6) { 0.75 } else { 1.0 }));
    g.block(vec3(0.0, 1.95, 3.52), vec3(0.95, 0.5, 0.012), 0.0, DARK);
    g
}

/// Black and brown, sunk, and fallen in.
fn burnt(g: &Geo, seed: u32) -> Geo {
    let (mut g, mut r) = (g.clone(), Rnd(seed));
    for v in &mut g.v {
        let high = v.position.y.max(0.0);
        // the same corner goes the same way in every triangle that has it
        let h = (v.position.x * 12.9 + v.position.z * 78.2 + v.position.y * 37.7).sin() * 43758.5;
        let h = h - h.floor();
        v.position.y = high * (0.62 - 0.14 * h) - 0.06;
        v.position.x += (h - 0.5) * 0.22 * high.min(1.5);
        let rust = 0.5 + 0.5 * r.f();
        let k = 0.10 + 0.13 * h;
        v.color = Color::new(k * (1.0 + 0.9 * rust * h), k, k * (1.0 - 0.25 * h), 1.0).into();
    }
    g
}

impl Models {
    pub fn new() -> Models {
        let whole = [post(), jammer(), gun(false), carrier(false), truck(), gun(true), carrier(true)];
        let burnt = [0, 1, 2, 3, 4, 5, 6].map(|i| burnt(&whole[i], 91 + i as u32));
        let mut n = Geo::default();
        net(&mut n, Vec3::from(rules::NET), &[2], 0.62, &mut Rnd(3));
        Models { whole, burnt, net: n, cage: cage(), barrels: barrels(), dish: dish() }
    }
}

/// A roof of net over a way, open at both ends.
pub fn tunnel() -> Geo {
    let mut g = Geo::default();
    net(&mut g, vec3(2.9, 3.9, 5.0), &[0, 2], 0.75, &mut Rnd(7));
    g
}

/// The dugout of a side: sheds in the earth, a table with aerials.
pub fn dugout() -> Geo {
    let (mut g, mut r) = (Geo::default(), Rnd(53));
    for x in [-4.2f32, 4.2] {
        g.block(vec3(x, 0.6, 0.0), vec3(2.6, 0.6, 2.0), 0.0, DARK);
        for i in 0..15 {
            let u = x - 2.75 + i as f32 * 0.39;
            log(&mut g, vec3(u, 1.32 + 0.03 * r.s(), -2.3), vec3(u, 1.32, 2.5), 0.14, 0.7 + 0.4 * r.f());
        }
        for s in [-1.0f32, 1.0] {
            berm(&mut g, vec3(x - 2.6, 1.38, s * 0.9), vec3(x + 2.6, 1.38, s * 0.9), 0.5, 1.3, &mut r);
            wall(&mut g, vec3(x + s * 2.7, 0.0, 2.1), vec3(x + s * 1.0, 0.0, 2.1), 7, &mut r);
            berm(&mut g, vec3(x + s * 3.1, 0.0, -2.6), vec3(x + s * 3.1, 0.0, 1.9), 1.2, 1.0, &mut r);
        }
        berm(&mut g, vec3(x - 3.2, 0.0, -2.8), vec3(x + 3.2, 0.0, -2.8), 1.35, 1.1, &mut r);
        log(&mut g, vec3(x - 1.0, 0.0, 2.3), vec3(x - 1.0, 1.4, 2.3), 0.1, 0.8);
        log(&mut g, vec3(x + 1.0, 0.0, 2.3), vec3(x + 1.0, 1.4, 2.3), 0.1, 0.8);
        g.block(vec3(x, 1.72, 2.52), vec3(0.8, 0.22, 0.03), 0.0, paint(0.95));
    }
    for (x, z, s) in [(-0.6, 1.6, 0.4), (0.25, 1.9, 0.34), (-0.15, 1.75, 0.3)] {
        g.block(vec3(x, if s < 0.31 { 0.95 } else { s * 0.6 }, z), vec3(s * 1.2, s * 0.6, s * 0.8), x, mul(WOOD, 1.1 + s * 0.4));
    }
    g
}

/// The aerial of a side: 12 m.
pub fn mast() -> Geo {
    let mut g = Geo::default();
    for k in 0..3 {
        let a = k as f32 * 2.094;
        let foot = |y: f32| vec3(a.sin() * 0.22, y, a.cos() * 0.22);
        let b = (k + 1) as f32 * 2.094;
        let next = |y: f32| vec3(b.sin() * 0.22, y, b.cos() * 0.22);
        g.tube(foot(0.0), foot(11.0), 0.025, 0.025, 5, mul(STEEL, 1.5), 0.5);
        for i in 0..11 {
            g.tube(foot(i as f32), next(i as f32 + 1.0), 0.012, 0.012, 3, mul(STEEL, 1.4), 0.5);
        }
        g.tube(vec3(a.sin() * 5.0, 0.0, a.cos() * 5.0), vec3(0.0, 9.5, 0.0), 0.01, 0.01, 3, DARK, 0.6);
    }
    g.tube(vec3(0.0, 11.0, 0.0), vec3(0.0, 12.4, 0.0), 0.03, 0.02, 6, STEEL, 0.4);
    for s in [-1.0f32, 1.0] {
        g.block(vec3(s * 0.34, 11.3, 0.0), vec3(0.14, 0.4, 0.05), 0.0, rgb(0.7, 0.7, 0.66));
    }
    g.block(vec3(0.0, 9.2, 0.26), vec3(0.45, 0.3, 0.02), 0.0, paint(0.95));
    g
}

/// A trench as it is seen from above: earth thrown up on both sides of a dark
/// cut with boards in it. `at` gives points on the ground.
pub fn trench(g: &mut Geo, pts: &[Vec3], ground: &dyn Fn(f32, f32) -> f32, r: &mut Rnd) {
    for w in pts.windows(2) {
        let d = (w[1] - w[0]).with_y(0.0);
        let side = Vec3::Y.cross(d.normalize_or(Vec3::X));
        let n = (d.length() / 1.4).ceil().max(1.0) as usize;
        let on = |p: Vec3, up: f32| vec3(p.x, ground(p.x, p.z) + up, p.z);
        for i in 0..n {
            let (a, b) = (w[0] + d * (i as f32 / n as f32), w[0] + d * ((i + 1) as f32 / n as f32));
            g.quad([on(a - side * 0.72, 0.05), on(b - side * 0.72, 0.05), on(b + side * 0.72, 0.05), on(a + side * 0.72, 0.05)], mul(DARK, 1.3), 1.0);
            // boards, some missing
            if r.f() < 0.75 {
                let m = (a + b) * 0.5;
                g.quad([on(m - side * 0.45 - d.normalize() * 0.28, 0.075), on(m - side * 0.45 + d.normalize() * 0.28, 0.075), on(m + side * 0.45 + d.normalize() * 0.28, 0.075), on(m + side * 0.45 - d.normalize() * 0.28, 0.075)], mul(WOOD, 0.45 + 0.3 * r.f()), 1.0);
            }
        }
        for s in [-1.0f32, 1.0] {
            let (a, b) = (w[0] + side * s * 1.25, w[1] + side * s * 1.25);
            berm(g, on(a, 0.0), on(b, 0.0), 0.62 + 0.25 * r.f(), 0.72, r);
        }
    }
}
