//! What stands and is painted along the streets: walks, crossings, signals,
//! stop signs, arrows, lines on masts. Where, comes from OpenStreetMap; what
//! they look like is a guess.
use super::*;

const AMBER: [f32; 3] = [0.82, 0.62, 0.12];
const STEEL: [f32; 3] = [0.46, 0.47, 0.48];

type Height<'a> = &'a dyn Fn(f32, f32) -> f32;

/// A round or cornered plate seen from both sides.
fn plate(b: &mut Build, c: Vec3, n: Vec2, r: f32, seg: usize, col: [f32; 3]) {
    let side = flat(vec2(-n.y, n.x));
    let p = |k: usize| {
        let a = (k as f32 + 0.5) / seg as f32 * std::f32::consts::TAU;
        side * a.cos() * r + Vec3::Y * a.sin() * r
    };
    for e in [1.0f32, -1.0] {
        let o = c + flat(n) * 0.012 * e;
        for k in 1..seg - 1 {
            let t = [o + p(0), o + p(k), o + p(k + 1)];
            let out = (t[1] - t[0]).cross(t[2] - t[0]).dot(flat(n) * e) > 0.0;
            b.tri(if out { t } else { [t[0], t[2], t[1]] }, [vec2(pack(col), 0.0); 3], Mat::Paint);
        }
    }
}

/// A triangle painted on the road.
fn wedge(b: &mut Build, tip: Vec2, d: Vec2, long: f32, half: f32, y: Height, col: [f32; 3]) {
    let s = vec2(-d.y, d.x) * half;
    let at = |p: Vec2| Vec3::new(p.x, y(p.x, p.y), p.y);
    let q = tip - d * long;
    b.decal([at(tip), at(q - s), at(q), at(q + s)].map(|p| p + Vec3::Y * 0.004), [vec2(pack(col), 0.0); 4], Mat::Paint);
}

/// An arrow of a lane: 1 left, 2 ahead, 4 right.
#[inline(never)]
pub fn arrow(b: &mut Build, p: Vec2, d: Vec2, kind: i32, y: Height) {
    let right = vec2(-d.y, d.x);
    let end = if kind & 2 > 0 { 1.4 } else { 0.5 };
    stripe(b, p - d * 1.5, p + d * end, 0.16, y, LINE);
    if kind & 2 > 0 {
        wedge(b, p + d * 2.3, d, 1.0, 0.40, y, LINE);
    }
    for (bit, s) in [(1, -1.0), (4, 1.0)] {
        if kind & bit > 0 {
            let q = p + d * 0.42;
            stripe(b, q, q + right * s * 0.5, 0.16, y, LINE);
            wedge(b, q + right * s * 1.25, right * s, 0.8, 0.40, y, LINE);
        }
    }
}

fn signal(b: &mut Build, f: &[f32], ground: Height) {
    let [x, z, dx, dz, w] = f[..5] else { return };
    let d = vec2(dx, dz).normalize_or(Vec2::X);
    let left = vec2(d.y, -d.x);
    let foot = Vec3::new(x, ground(x, z), z);
    b.round(foot - Vec3::Y * 0.4, &[(0.0, 0.14), (6.4, 0.10)], 8, Mat::Paint, vec2(pack(STEEL), 0.2));
    let arm = (w * 0.75).clamp(3.0, 8.5);
    boxed(b, foot + flat(left) * arm * 0.5 + Vec3::Y * 5.75, left * arm * 0.5, 0.06, 0.12, STEEL);
    let head = |b: &mut Build, c: Vec3| {
        boxed(b, c, left * 0.17, 0.13, 1.05, [0.09, 0.09, 0.08]);
        for (k, col) in [[0.16, 0.42, 0.24], [0.45, 0.33, 0.10], [0.62, 0.10, 0.08]].into_iter().enumerate() {
            boxed(b, c - flat(d) * 0.13 + Vec3::Y * (0.09 + 0.32 * k as f32), left * 0.10, 0.02, 0.21, col);
        }
    };
    for t in [0.55, 0.97] {
        head(b, foot + flat(left) * arm * t + Vec3::Y * 4.72);
    }
    head(b, foot + flat(left) * 0.32 + Vec3::Y * 2.7);
}

/// Everything along the streets; `y` is the height of paint on them.
pub fn furnish(b: &mut Build, j: &serde_json::Value, y: Height, ground: Height) {
    let rows = |name: &str| -> Vec<Vec<f32>> { list(&j[name]).iter().map(floats).collect() };
    let points = |f: &[f32]| -> Vec<Vec2> { f.chunks_exact(2).map(|c| vec2(c[0], c[1])).collect() };
    let inner = |p: &Vec2| p.abs().max_element() < REACH - 6.0;
    let concrete = [0.64, 0.62, 0.57];
    for w in rows("walks") {
        let p = points(&w);
        if p.len() > 1 && !p.iter().any(inner) {
            b.ribbon(&p, 1.7, 5.0, |x, z| ground(x, z) + 0.12, Mat::Paint, |_, _| vec2(pack(concrete), 0.0));
        }
    }
    for f in rows("cross").iter().filter(|f| f.len() == 5) {
        let (p, q) = (vec2(f[0], f[1]), vec2(f[2], f[3]));
        let d = (q - p).normalize_or(Vec2::X);
        let s = vec2(-d.y, d.x);
        // yellow where children cross
        let col = if p.length() < 330.0 { AMBER } else { LINE };
        for e in [-1.5, 1.5] {
            stripe(b, p + s * e, q + s * e, 0.30, y, col);
        }
        if f[4] > 1.5 {
            for k in 0..(p.distance(q) / 1.2) as usize {
                let m = p + d * (0.6 + k as f32 * 1.2);
                stripe(b, m - s * 1.5, m + s * 1.5, 0.40, y, col);
            }
        }
    }
    for f in rows("signals") {
        signal(b, &f, ground);
        if let [x, z, dx, dz, w] = f[..] {
            let d = vec2(dx, dz);
            let p = vec2(x, z) - d * 1.0;
            stripe(b, p + vec2(d.y, -d.x) * 1.0, p + vec2(d.y, -d.x) * w, 0.40, y, LINE);
        }
    }
    for f in rows("stops") {
        let [x, z, dx, dz, w] = f[..] else { continue };
        let (p, d) = (vec2(x, z), vec2(dx, dz).normalize_or(Vec2::X));
        let foot = Vec3::new(x, ground(x, z), z);
        post(b, foot, 0.035, 2.45, STEEL);
        let c = foot + Vec3::Y * 2.12 - flat(d) * 0.06;
        plate(b, c, -d, 0.40, 8, [0.90, 0.90, 0.88]);
        plate(b, c - flat(d) * 0.015, -d, 0.365, 8, [0.62, 0.07, 0.08]);
        let left = vec2(d.y, -d.x);
        stripe(b, p + left * 1.0, p + left * (w + 0.8), 0.35, y, LINE);
    }
    for f in rows("bus").iter().filter(|f| f.len() == 2) {
        let foot = Vec3::new(f[0], ground(f[0], f[1]), f[1]);
        post(b, foot, 0.04, 2.7, STEEL);
        boxed(b, foot + Vec3::Y * 2.1, vec2(0.23, 0.0), 0.02, 0.55, [0.16, 0.27, 0.47]);
    }
    for f in rows("arrows").iter().filter(|f| f.len() == 5) {
        arrow(b, vec2(f[0], f[1]), vec2(f[2], f[3]).normalize_or(Vec2::X), f[4] as i32, y);
    }
    for f in rows("areas") {
        let p = points(&f[1..]);
        match f[0] as i32 {
            5 => {
                // a pool: water a little under its rim
                let c = p.iter().sum::<Vec2>() / p.len() as f32;
                let top = ground(c.x, c.y) + 0.22;
                prism(b, &ring(p.clone()), (top - 0.8, top), (Mat::Paint, concrete, 0.0, 0.0), concrete);
                prism(b, &inset(&ring(p), 0.5), (top - 0.3, top + 0.01), (Mat::Paint, [0.2, 0.5, 0.6], 0.0, 0.0), [0.18, 0.52, 0.64]);
            }
            4 if p.len() >= 4 => tennis(b, &p, ground),
            _ => {}
        }
    }
    for f in rows("lines").iter().filter(|f| f.len() > 4) {
        masts(b, f[0], &points(&f[1..]), ground);
    }
}

fn tennis(b: &mut Build, p: &[Vec2], ground: Height) {
    let c = (p[0] + p[1] + p[2] + p[3]) * 0.25;
    let (mut u, mut w) = ((p[1] - p[0]) * 0.5, (p[2] - p[1]) * 0.5);
    if u.length() < w.length() {
        std::mem::swap(&mut u, &mut w);
    }
    let y = |x: f32, z: f32| ground(x, z) + 0.13;
    stripe(b, c - u, c + u, w.length() * 2.0, &y, [0.20, 0.34, 0.27]);
    let (d, s) = (u.normalize_or(Vec2::X), w.normalize_or(Vec2::Y));
    let line = |x: f32, z: f32| y(x, z) + 0.02;
    let g = |a: f32, e: f32| c + d * a + s * e;
    for (p, q) in [((-11.9, -5.5), (11.9, -5.5)), ((-11.9, 5.5), (11.9, 5.5)), ((-11.9, -4.1), (11.9, -4.1)), ((-11.9, 4.1), (11.9, 4.1)), ((-11.9, -5.5), (-11.9, 5.5)), ((11.9, -5.5), (11.9, 5.5)), ((-6.4, -4.1), (-6.4, 4.1)), ((6.4, -4.1), (6.4, 4.1)), ((-6.4, 0.0), (6.4, 0.0))] {
        stripe(b, g(p.0, p.1), g(q.0, q.1), 0.09, &line, LINE);
    }
    fence(b, &[g(0.0, -6.2), g(0.0, 6.2)], ground, 1.0, true);
    let (l, k) = (u.length(), w.length());
    fence(b, &[g(-l, -k), g(l, -k), g(l, k), g(-l, k), g(-l, -k)], ground, 3.0, false);
}

/// Steel masts and their wires; heights and sag are guessed.
fn masts(b: &mut Build, high: f32, line: &[Vec2], ground: Height) {
    let big = high > 30.0;
    let grey = [0.50, 0.52, 0.53];
    let arm = |k: usize| (line[(k + 1).min(line.len() - 1)] - line[k.saturating_sub(1)]).normalize_or(Vec2::X).perp();
    let hang = if big { vec![(5.5, 0.62), (4.2, 0.76), (3.4, 0.90)] } else { vec![(1.6, 0.80), (1.4, 0.88), (1.2, 0.96)] };
    let foot = |k: usize| Vec3::new(line[k].x, ground(line[k].x, line[k].y), line[k].y);
    for k in 0..line.len() {
        let (f, a) = (foot(k), arm(k));
        if big {
            // four legs that lean together, tied by crosses
            let (d, wide) = (a.perp(), 3.6);
            for (x, z) in [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)] {
                let o = |y: f32| {
                    let r = mix(wide, 0.7, (y / (high * 0.62)).min(1.0));
                    f + (flat(a) * x + flat(d) * z) * r + Vec3::Y * y
                };
                for i in 0..6 {
                    let (p, q) = (o(high / 6.0 * i as f32 - if i == 0 { 0.8 } else { 0.0 }), o(high / 6.0 * (i + 1) as f32));
                    b.block(p, flat(a) * 0.11, flat(d) * 0.11, 0.01, Mat::Paint, paint(grey));
                    strut(b, p, q, 0.10, grey);
                    let next = |y: f32| {
                        let r = mix(wide, 0.7, (y / (high * 0.62)).min(1.0));
                        f + (flat(a) * -z + flat(d) * x) * r + Vec3::Y * y
                    };
                    strut(b, o(high / 6.0 * i as f32), next(high / 6.0 * (i + 1) as f32), 0.05, grey);
                }
            }
        } else {
            b.round(f - Vec3::Y * 0.5, &[(0.0, 0.32), (high + 0.5, 0.15)], 8, Mat::Paint, vec2(pack(grey), 0.1));
        }
        for &(out, at) in &hang {
            boxed(b, f + Vec3::Y * high * at, a * out, 0.10, 0.18, grey);
        }
    }
    for k in 1..line.len() {
        let far = line[k].distance(line[k - 1]);
        let sag = (far * far / 9000.0).min(9.0);
        for &(out, at) in &hang {
            for e in [-1.0, 1.0] {
                let end = |k: usize| foot(k) + flat(arm(k)) * out * e * 0.96 + Vec3::Y * (high * at - if big { 1.6 } else { 0.3 });
                let (p, q) = (end(k - 1), end(k));
                let n = 10;
                let w = |i: usize| {
                    let t = i as f32 / n as f32;
                    p.lerp(q, t) - Vec3::Y * 4.0 * sag * t * (1.0 - t)
                };
                for i in 0..n {
                    strut(b, w(i), w(i + 1), 0.035, [0.10, 0.10, 0.11]);
                }
            }
        }
    }
}

/// A thin bar between two points.
#[inline(never)]
pub fn strut(b: &mut Build, p: Vec3, q: Vec3, r: f32, col: [f32; 3]) {
    let d = (q - p).normalize_or(Vec3::Y);
    let side = if d.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
    let (u, w) = (d.cross(side).normalize() * r, d.cross(d.cross(side)).normalize() * r);
    let c = [u + w, u - w, -u - w, -u + w];
    for k in 0..4 {
        let (s, t) = (c[k], c[(k + 1) % 4]);
        let f = [p + s, p + t, q + t, q + s];
        let out = (f[1] - f[0]).cross(f[2] - f[0]).dot(s + t) > 0.0;
        b.flat(if out { f } else { [f[1], f[0], f[3], f[2]] }, Mat::Paint, vec2(pack(col), 0.0));
    }
}
