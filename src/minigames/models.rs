//! What lives in the arenas: goats, the drifting cars, the dirt bikes with
//! their riders and the ball. All of it is ours, made here from a few shapes.
//! The front is -Z, the ground at 0.
use super::super::*;
use super::geo::*;

pub struct Models {
    car: [Geo; 2],
    wheel: Geo,
    bike: [Geo; 2],
    rider: [Geo; 2],
    bike_wheel: Geo,
    goat: [Geo; 2],
    leg: Geo,
    head: [Geo; 2],
    ball: [Geo; 2],
}

const BLACK: Color = Color::new(0.05, 0.05, 0.055, 1.0);
const STEEL: Color = Color::new(0.52, 0.54, 0.57, 1.0);
const GLASS: Color = Color::new(0.08, 0.11, 0.14, 1.0);

/// Half the outline of a car at one place, from the sill up; mirrored.
fn hoop(z: f32, half: &[(f32, f32)]) -> Vec<Vec3> {
    let right = half.iter().map(|p| vec3(p.0, p.1, z));
    let left = half.iter().rev().map(|p| vec3(-p.0, p.1, z));
    right.chain(left).collect()
}

fn car(far: bool) -> Geo {
    let mut g = Geo::default();
    // z, half width, height of the sill, of the shoulder and of the deck
    let st = [
        (-2.16, 0.66, 0.30, 0.46, 0.52),
        (-2.08, 0.80, 0.22, 0.52, 0.62),
        (-1.75, 0.89, 0.18, 0.58, 0.72),
        (-1.25, 0.91, 0.18, 0.66, 0.79),
        (-0.70, 0.89, 0.18, 0.70, 0.85),
        (0.20, 0.88, 0.18, 0.73, 0.87),
        (1.00, 0.92, 0.18, 0.78, 0.92),
        (1.45, 0.93, 0.20, 0.80, 0.95),
        (1.95, 0.88, 0.26, 0.78, 0.94),
        (2.14, 0.78, 0.34, 0.70, 0.86),
    ];
    let rings: Vec<Vec<Vec3>> = st.iter().map(|&(z, w, lo, sh, up)| hoop(z, &[(w * 0.92, lo), (w, lo + 0.10), (w, sh - 0.05), (w * 0.95, sh + 0.02), (w * 0.72, up)])).collect();
    let body = |_: usize, k: usize| if matches!(k, 0 | 9) { rgb(0.09, 0.09, 0.10) } else { paint(if matches!(k, 1 | 8) { 0.80 } else { 0.96 }) };
    g.skin(&rings, 0.28, body);
    // cabin: glass below, a painted roof on top
    let cab = |z: f32, w: f32, y0: f32, y1: f32| hoop(z, &[(w, y0), (w * 0.80, y1), (w * 0.40, y1 + 0.03)]);
    g.skin(&[cab(-0.72, 0.74, 0.80, 0.82), cab(-0.12, 0.78, 0.82, 1.24), cab(0.62, 0.77, 0.84, 1.27), cab(1.42, 0.72, 0.88, 0.94)], 0.24, |_, _| GLASS);
    g.cube(Mat4::from_translation(vec3(0.0, 1.275, 0.27)), vec3(0.58, 0.022, 0.42), paint(0.96), 0.3);
    for s in [-1.0f32, 1.0] {
        // pillars, mirrors, lamps, a dark arch around each wheel
        g.tube(vec3(s * 0.70, 0.82, -0.66), vec3(s * 0.60, 1.26, -0.10), 0.03, 0.03, 4, paint(0.9), 0.4);
        g.tube(vec3(s * 0.60, 1.27, 0.66), vec3(s * 0.66, 0.92, 1.38), 0.05, 0.06, 4, paint(0.9), 0.4);
        g.block(vec3(s * 0.93, 0.90, -0.42), vec3(0.09, 0.06, 0.05), 0.0, BLACK);
        g.cube(Mat4::from_rotation_translation(Quat::from_rotation_y(s * -0.45), vec3(s * 0.62, 0.53, -2.05)), vec3(0.17, 0.055, 0.05), rgb(0.95, 0.96, 1.0), 0.22);
        g.cube(Mat4::from_translation(vec3(s * 0.58, 0.74, 2.10)), vec3(0.20, 0.05, 0.05), rgb(0.85, 0.06, 0.05), 0.25);
        for z in [-1.32, 1.30] {
            g.tube(vec3(s * 0.70, 0.33, z), vec3(s * 0.935, 0.33, z), 0.40, 0.40, if far { 8 } else { 18 }, rgb(0.03, 0.03, 0.03), 0.9);
        }
        // skirt and the number on the door
        g.block(vec3(s * 0.91, 0.17, 0.0), vec3(0.04, 0.05, 0.92), 0.0, BLACK);
        g.block(vec3(s * 0.905, 0.55, 0.22), vec3(0.012, 0.15, 0.26), 0.0, rgb(0.92, 0.92, 0.90));
        g.block(vec3(s * 0.915, 0.55, 0.20), vec3(0.012, 0.10, 0.035), 0.0, BLACK);
        g.block(vec3(s * 0.915, 0.55, 0.32), vec3(0.012, 0.10, 0.035), 0.0, BLACK);
        // wing on two stands
        g.block(vec3(s * 0.52, 1.06, 1.92), vec3(0.018, 0.13, 0.08), 0.0, BLACK);
        g.block(vec3(s * 0.86, 1.20, 1.95), vec3(0.014, 0.10, 0.17), 0.0, BLACK);
        g.tube(vec3(s * 0.30, 0.27, 2.02), vec3(s * 0.30, 0.27, 2.24), 0.05, 0.05, 6, STEEL, 0.3);
    }
    g.cube(Mat4::from_rotation_translation(Quat::from_rotation_x(0.14), vec3(0.0, 1.20, 1.95)), vec3(0.86, 0.018, 0.16), BLACK, 0.4);
    // splitter, grille, stripes over the bonnet
    g.block(vec3(0.0, 0.17, -2.10), vec3(0.82, 0.018, 0.14), 0.0, BLACK);
    g.block(vec3(0.0, 0.38, -2.15), vec3(0.46, 0.07, 0.03), 0.0, BLACK);
    for x in [-0.20, 0.20] {
        g.quad([vec3(x - 0.09, 0.80, -1.75), vec3(x - 0.09, 0.875, -0.74), vec3(x + 0.09, 0.875, -0.74), vec3(x + 0.09, 0.80, -1.75)], rgb(0.95, 0.95, 0.93), 0.3);
        g.block(vec3(x, 1.302, 0.27), vec3(0.09, 0.004, 0.42), 0.0, rgb(0.95, 0.95, 0.93));
    }
    g
}

/// Its middle at the origin, the outside at +X.
fn wheel(r: f32, w: f32, rim: Color, sides: usize, spokes: usize) -> Geo {
    let mut g = Geo::default();
    g.tube(vec3(-w, 0.0, 0.0), vec3(w, 0.0, 0.0), r, r, sides, rgb(0.055, 0.055, 0.06), 0.9);
    g.tube(vec3(w, 0.0, 0.0), vec3(w + 0.006, 0.0, 0.0), r * 0.70, r * 0.70, sides, rgb(0.10, 0.10, 0.11), 0.6);
    for k in 0..spokes {
        let q = Quat::from_rotation_x(k as f32 / spokes as f32 * std::f32::consts::TAU);
        g.cube(Mat4::from_rotation_translation(q, q * vec3(w + 0.012, r * 0.36, 0.0)), vec3(0.012, r * 0.33, r * 0.08), rim, 0.3);
    }
    g
}

fn bike(far: bool) -> Geo {
    let mut g = Geo::default();
    let n = if far { 4 } else { 8 };
    // engine, frame, exhaust
    g.cube(Mat4::from_rotation_translation(Quat::from_rotation_x(-0.15), vec3(0.0, 0.50, -0.02)), vec3(0.12, 0.15, 0.19), STEEL, 0.4);
    g.tube(vec3(-0.15, 0.42, 0.02), vec3(0.15, 0.42, 0.02), 0.12, 0.12, n + 2, rgb(0.30, 0.31, 0.33), 0.4);
    for s in [-1.0f32, 1.0] {
        g.tube(vec3(s * 0.07, 0.92, -0.40), vec3(s * 0.10, 0.36, -0.22), 0.022, 0.022, 4, rgb(0.20, 0.21, 0.23), 0.4);
        g.tube(vec3(s * 0.10, 0.36, -0.22), vec3(s * 0.10, 0.38, 0.22), 0.022, 0.022, 4, rgb(0.20, 0.21, 0.23), 0.4);
        // swing arm and fork
        g.tube(vec3(s * 0.10, 0.40, 0.16), vec3(s * 0.09, 0.36, 0.72), 0.03, 0.024, 4, STEEL, 0.35);
        g.tube(vec3(s * 0.09, 0.98, -0.44), vec3(s * 0.09, 0.36, -0.72), 0.026, 0.032, n, STEEL, 0.25);
        // plastics: tank shrouds and side panels
        g.quad([vec3(s * 0.17, 0.66, -0.36), vec3(s * 0.19, 0.62, -0.02), vec3(s * 0.13, 0.94, 0.02), vec3(s * 0.14, 0.95, -0.34)], paint(0.95), 0.4);
        g.quad([vec3(s * 0.13, 0.60, 0.18), vec3(s * 0.10, 0.72, 0.58), vec3(s * 0.08, 0.90, 0.56), vec3(s * 0.12, 0.90, 0.16)], rgb(0.93, 0.93, 0.91), 0.45);
        // handlebar with grips
        g.tube(vec3(s * 0.05, 1.05, -0.42), vec3(s * 0.38, 1.14, -0.36), 0.014, 0.014, 4, rgb(0.15, 0.15, 0.16), 0.4);
        g.tube(vec3(s * 0.27, 1.11, -0.38), vec3(s * 0.41, 1.15, -0.35), 0.022, 0.022, 5, BLACK, 0.9);
    }
    g.tube(vec3(0.13, 0.52, -0.16), vec3(0.17, 0.60, 0.24), 0.025, 0.03, n, rgb(0.45, 0.40, 0.36), 0.35);
    g.tube(vec3(0.17, 0.62, 0.26), vec3(0.15, 0.80, 0.70), 0.05, 0.045, n, STEEL, 0.3);
    // tank, seat, fenders, number plate
    let tank = |z: f32, w: f32, lo: f32, hi: f32| hoop(z, &[(w, lo), (w, (lo + hi) * 0.5), (w * 0.5, hi)]);
    g.skin(&[tank(-0.40, 0.06, 0.80, 0.95), tank(-0.25, 0.12, 0.74, 1.00), tank(0.02, 0.09, 0.78, 0.95)], 0.35, |_, _| paint(0.95));
    g.skin(&[tank(-0.02, 0.07, 0.84, 0.96), tank(0.30, 0.09, 0.84, 0.95), tank(0.72, 0.07, 0.90, 0.97)], 0.9, |_, _| BLACK);
    g.cube(Mat4::from_rotation_translation(Quat::from_rotation_x(0.22), vec3(0.0, 0.95, 0.84)), vec3(0.09, 0.012, 0.22), paint(0.95), 0.4);
    g.cube(Mat4::from_rotation_translation(Quat::from_rotation_x(-0.12), vec3(0.0, 0.83, -0.82)), vec3(0.07, 0.012, 0.32), paint(0.95), 0.4);
    g.cube(Mat4::from_rotation_translation(Quat::from_rotation_x(0.25), vec3(0.0, 1.00, -0.53)), vec3(0.11, 0.12, 0.012), rgb(0.94, 0.94, 0.92), 0.5);
    g.cube(Mat4::from_rotation_translation(Quat::from_rotation_x(0.25), vec3(0.0, 1.00, -0.545)), vec3(0.02, 0.07, 0.008), BLACK, 0.5);
    g
}

/// Stands on the pegs with bent knees; in the space of the bike.
fn rider(far: bool) -> Geo {
    let mut g = Geo::default();
    let n = if far { 4 } else { 8 };
    let trousers = rgb(0.16, 0.17, 0.20);
    let hip = vec3(0.0, 1.16, 0.34);
    let neck = vec3(0.0, 1.62, -0.02);
    for s in [-1.0f32, 1.0] {
        let (h, knee, foot) = (hip + Vec3::X * s * 0.10, vec3(s * 0.21, 0.86, 0.0), vec3(s * 0.18, 0.40, 0.14));
        g.tube(h, knee, 0.095, 0.07, n, trousers, 0.85);
        g.tube(knee, foot, 0.068, 0.06, n, rgb(0.92, 0.92, 0.90), 0.6);
        g.block(foot + vec3(0.0, -0.02, -0.06), vec3(0.05, 0.05, 0.14), 0.0, BLACK);
        let (sh, elbow, hand) = (neck + vec3(s * 0.20, -0.08, 0.02), vec3(s * 0.45, 1.36, -0.16), vec3(s * 0.34, 1.15, -0.36));
        g.tube(sh, elbow, 0.062, 0.05, n, paint(0.90), 0.85);
        g.tube(elbow, hand, 0.05, 0.04, n, paint(0.90), 0.85);
        g.ball(hand, Vec3::splat(0.05), 4, |_| BLACK, 0.9);
    }
    // back and chest
    let ring = |c: Vec3, w: f32, d: f32| -> Vec<Vec3> {
        let up = (neck - hip).normalize();
        let f = Vec3::X.cross(up);
        (0..8).map(|k| { let (s, co) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos(); c + Vec3::X * co * w + f * s * d }).collect()
    };
    g.skin(&[ring(hip, 0.15, 0.11), ring(hip.lerp(neck, 0.45), 0.18, 0.13), ring(hip.lerp(neck, 0.82), 0.22, 0.13), ring(neck, 0.10, 0.08)], 0.85, |r, _| if r == 1 { rgb(0.93, 0.93, 0.92) } else { paint(0.92) });
    // helmet: peak, chin bar, goggles
    let c = vec3(0.0, 1.80, -0.10);
    g.ball(c, vec3(0.135, 0.15, 0.165), if far { 5 } else { 9 }, |_| paint(0.98), 0.3);
    g.cube(Mat4::from_rotation_translation(Quat::from_rotation_x(0.18), c + vec3(0.0, 0.11, -0.20)), vec3(0.11, 0.012, 0.12), rgb(0.93, 0.93, 0.92), 0.4);
    g.cube(Mat4::from_translation(c + vec3(0.0, -0.085, -0.17)), vec3(0.07, 0.045, 0.06), rgb(0.93, 0.93, 0.92), 0.4);
    g.cube(Mat4::from_translation(c + vec3(0.0, 0.015, -0.135)), vec3(0.10, 0.045, 0.035), rgb(0.10, 0.08, 0.05), 0.22);
    g
}

fn goat(far: bool) -> Geo {
    let mut g = Geo::default();
    let n = if far { 6 } else { 10 };
    let ring = |z: f32, y: f32, w: f32, h: f32| -> Vec<Vec3> {
        (0..n).map(|k| { let (s, c) = (k as f32 / n as f32 * std::f32::consts::TAU).sin_cos(); vec3(c * w, y + s * h, z) }).collect()
    };
    let st = [(-0.52, 0.80, 0.07, 0.10), (-0.42, 0.76, 0.15, 0.19), (-0.15, 0.72, 0.19, 0.22), (0.20, 0.71, 0.20, 0.23), (0.42, 0.76, 0.16, 0.18), (0.54, 0.80, 0.06, 0.08)];
    // the belly lighter, the back in the colour of the goat
    g.skin(&st.map(|s| ring(s.0, s.1, s.2, s.3)), 0.92, |r, k| {
        let up = (k as f32 / n as f32 * std::f32::consts::TAU).sin();
        let patch = if (r * 7 + k * 3) % 5 == 0 { 0.80 } else { 0.92 };
        paint(if up < -0.5 { 1.0 } else { patch })
    });
    // tail up
    g.tube(vec3(0.0, 0.84, 0.50), vec3(0.0, 0.99, 0.60), 0.045, 0.015, 5, paint(1.0), 0.9);
    g
}

/// Neck and head; turns about where the neck begins.
fn head(far: bool) -> Geo {
    let mut g = Geo::default();
    let n = if far { 5 } else { 8 };
    let (top, nose) = (vec3(0.0, 0.32, -0.20), vec3(0.0, 0.22, -0.45));
    g.tube(Vec3::ZERO, top, 0.12, 0.075, n, paint(0.92), 0.92);
    g.tube(top + vec3(0.0, 0.02, 0.05), nose, 0.085, 0.048, n, paint(0.95), 0.92);
    g.ball(nose, Vec3::splat(0.05), 4, |_| rgb(0.18, 0.13, 0.12), 0.7);
    // beard
    g.tube(nose + vec3(0.0, -0.03, 0.06), nose + vec3(0.0, -0.19, 0.08), 0.035, 0.006, 4, paint(1.0), 0.95);
    for s in [-1.0f32, 1.0] {
        // ears hang to the side, horns sweep back
        g.tube(top + vec3(s * 0.06, 0.02, 0.0), top + vec3(s * 0.19, -0.03, 0.02), 0.035, 0.012, 4, paint(0.80), 0.92);
        let (a, b, c) = (top + vec3(s * 0.035, 0.07, 0.0), top + vec3(s * 0.07, 0.23, 0.06), top + vec3(s * 0.12, 0.29, 0.20));
        let horn = rgb(0.42, 0.36, 0.28);
        g.tube(a, b, 0.030, 0.022, if far { 4 } else { 6 }, horn, 0.6);
        g.tube(b, c, 0.022, 0.005, if far { 4 } else { 6 }, horn, 0.6);
        if !far {
            g.ball(top + vec3(s * 0.066, 0.02, -0.10), Vec3::splat(0.018), 4, |_| rgb(0.75, 0.55, 0.12), 0.25);
        }
    }
    g
}

fn leg() -> Geo {
    let mut g = Geo::default();
    g.tube(vec3(0.0, 0.06, 0.0), vec3(0.0, -0.28, 0.02), 0.062, 0.034, 5, paint(0.90), 0.92);
    g.tube(vec3(0.0, -0.28, 0.02), vec3(0.0, -0.56, 0.0), 0.032, 0.026, 5, paint(0.80), 0.92);
    g.tube(vec3(0.0, -0.56, 0.0), vec3(0.0, -0.64, -0.01), 0.036, 0.040, 5, rgb(0.10, 0.09, 0.08), 0.7);
    g
}

/// Twelve dark patches of five sides and twenty light ones of six, sewn
/// together: an icosahedron with its corners cut off, blown up.
fn big_ball(far: bool) -> Geo {
    let mut g = Geo::default();
    let p = 1.618_034f32;
    let ico: Vec<Vec3> = [(1.0f32, p), (-1.0, p), (1.0, -p), (-1.0, -p)]
        .iter()
        .flat_map(|&(a, b)| [vec3(0.0, a, b), vec3(a, b, 0.0), vec3(b, 0.0, a)])
        .collect();
    let beside = |a: Vec3, b: Vec3| (a.distance(b) - 2.0).abs() < 0.01;
    // corners in order around the middle
    let sorted = |mid: Vec3, mut v: Vec<Vec3>| {
        let x = (v[0] - mid).normalize();
        let y = mid.normalize().cross(x);
        v.sort_by(|a, b| (*a - mid).dot(y).atan2((*a - mid).dot(x)).total_cmp(&(*b - mid).dot(y).atan2((*b - mid).dot(x))));
        v
    };
    let mut patch = |pts: Vec<Vec3>, col: Color| {
        let mid = pts.iter().sum::<Vec3>() / pts.len() as f32;
        let n = pts.len();
        let (rings, parts) = if far { (2, 2) } else { (5, 5) };
        let first = g.v.len() as u16;
        let round = n * parts;
        for r in 0..=rings + 1 {
            // the last ring but one is the edge, the last the seam, sunk in
            let out = if r <= rings { 0.955 * r as f32 / rings as f32 } else { 1.0 };
            for k in 0..=round {
                let (c, f) = (k / parts % n, (k % parts) as f32 / parts as f32);
                let edge = pts[c].lerp(pts[(c + 1) % n], f);
                let q = mid.lerp(edge, out).normalize();
                let (deep, col) = if r <= rings { (1.0, col) } else { (0.982, rgb(0.20, 0.20, 0.21)) };
                g.vert(q * deep, Vec2::ZERO, col, q, 0.42);
            }
        }
        let w = round as u16 + 1;
        for r in 0..rings as u16 + 1 {
            for k in 0..round as u16 {
                let i = first + r * w + k;
                g.i.extend([i, i + w, i + w + 1, i, i + w + 1, i + 1]);
            }
        }
    };
    for a in &ico {
        let pts: Vec<Vec3> = ico.iter().filter(|b| beside(*a, **b)).map(|b| a.lerp(*b, 1.0 / 3.0)).collect();
        let mid = pts.iter().sum::<Vec3>() / 5.0;
        patch(sorted(mid, pts), rgb(0.07, 0.08, 0.10));
    }
    for i in 0..12 {
        for j in i + 1..12 {
            for k in j + 1..12 {
                let t = [ico[i], ico[j], ico[k]];
                if beside(t[0], t[1]) && beside(t[1], t[2]) && beside(t[2], t[0]) {
                    let pts = (0..3).flat_map(|n| [t[n].lerp(t[(n + 1) % 3], 1.0 / 3.0), t[n].lerp(t[(n + 1) % 3], 2.0 / 3.0)]).collect();
                    patch(sorted((t[0] + t[1] + t[2]) / 3.0, pts), rgb(0.90, 0.90, 0.88));
                }
            }
        }
    }
    g
}

const COATS: [Color; 6] = [
    Color::new(0.90, 0.88, 0.83, 1.0),
    Color::new(0.45, 0.31, 0.21, 1.0),
    Color::new(0.80, 0.74, 0.64, 1.0),
    Color::new(0.20, 0.17, 0.16, 1.0),
    Color::new(0.63, 0.45, 0.30, 1.0),
    Color::new(0.93, 0.91, 0.88, 1.0),
];
pub const LIVERY: [Color; 6] = [
    Color::new(0.82, 0.10, 0.09, 1.0),
    Color::new(0.10, 0.33, 0.78, 1.0),
    Color::new(0.95, 0.62, 0.06, 1.0),
    Color::new(0.12, 0.58, 0.30, 1.0),
    Color::new(0.93, 0.36, 0.06, 1.0),
    Color::new(0.45, 0.20, 0.68, 1.0),
];

impl Models {
    pub fn new() -> Models {
        Models {
            car: [car(false), car(true)],
            wheel: wheel(0.33, 0.115, rgb(0.78, 0.79, 0.80), 18, 7),
            bike: [bike(false), bike(true)],
            rider: [rider(false), rider(true)],
            bike_wheel: wheel(0.34, 0.045, STEEL, 16, 9),
            goat: [goat(false), goat(true)],
            leg: leg(),
            head: [head(false), head(true)],
            ball: [big_ball(false), big_ball(true)],
        }
    }

    pub fn put_ball(&self, out: &mut Geo, at: Vec3, rot: Quat, r: f32, far: bool) {
        out.stamp(&self.ball[far as usize], Mat4::from_scale_rotation_translation(Vec3::splat(r), rot, at), None);
    }

    /// `far`: from where nobody sees the details.
    pub fn put_car(&self, out: &mut Geo, k: usize, m: Mat4, roll: f32, steer: f32, lean: f32, far: bool) {
        let body = m * Mat4::from_translation(Vec3::Y * 0.02) * Mat4::from_rotation_z(lean);
        out.stamp(&self.car[far as usize], body, Some(LIVERY[k % LIVERY.len()]));
        for (s, z) in [(1.0f32, -1.32), (-1.0, -1.32), (1.0, 1.30), (-1.0, 1.30)] {
            let turn = if z < 0.0 { steer } else { 0.0 } + if s < 0.0 { std::f32::consts::PI } else { 0.0 };
            let q = Quat::from_rotation_y(turn) * Quat::from_rotation_x(-roll * s);
            out.stamp(&self.wheel, m * Mat4::from_rotation_translation(q, vec3(s * 0.83, 0.33, z)), None);
        }
    }

    pub fn put_bike(&self, out: &mut Geo, k: usize, m: Mat4, roll: f32, crouch: f32, far: bool) {
        let col = Some(LIVERY[(k + 2) % LIVERY.len()]);
        out.stamp(&self.bike[far as usize], m, col);
        out.stamp(&self.rider[far as usize], m * Mat4::from_rotation_translation(Quat::from_rotation_x(-0.10 * crouch), vec3(0.0, -0.10 * crouch, 0.05 * crouch)), col);
        for z in [-0.72, 0.72] {
            out.stamp(&self.bike_wheel, m * Mat4::from_rotation_translation(Quat::from_rotation_x(-roll), vec3(0.0, 0.34, z)), None);
        }
    }

    /// `gait`: phase of its steps, `run`: 0 grazing .. 1 at full speed.
    pub fn put_goat(&self, out: &mut Geo, k: usize, at: Vec3, yaw: f32, gait: f32, run: f32, graze: f32, far: bool) {
        let col = Some(COATS[k % COATS.len()]);
        let size = 0.92 + 0.05 * (k * 7 % 5) as f32;
        let hop = (gait * 2.0).sin().abs() * 0.10 * run;
        let m = Mat4::from_scale_rotation_translation(Vec3::splat(size), Quat::from_rotation_y(yaw) * Quat::from_rotation_x(gait.sin() * 0.07 * run), at + Vec3::Y * hop);
        out.stamp(&self.goat[far as usize], m, col);
        let nod = -1.25 * graze + 0.12 * run * gait.cos();
        out.stamp(&self.head[far as usize], m * Mat4::from_rotation_translation(Quat::from_rotation_x(nod), vec3(0.0, 0.82, -0.44)), col);
        for (i, (x, z)) in [(0.11, -0.36), (-0.11, -0.36), (0.11, 0.38), (-0.11, 0.38)].into_iter().enumerate() {
            let a = (gait + [0.0, 0.5, 2.7, 3.2][i]).sin() * (0.15 + 0.75 * run) * if run > 0.03 { 1.0 } else { 0.0 };
            out.stamp(&self.leg, m * Mat4::from_rotation_translation(Quat::from_rotation_x(a), vec3(x, 0.65, z)), col);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_stand_on_the_ground_and_stay_cheap() {
        let m = Models::new();
        let size = |g: &Geo| {
            let (a, b) = g.v.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), v| (a.min(v.position), b.max(v.position)));
            assert!(g.i.iter().all(|&i| (i as usize) < g.v.len()));
            assert!(g.v.iter().all(|v| v.position.is_finite() && (v.normal.truncate().length() - 1.0).abs() < 0.01));
            (a, b)
        };
        for far in [false, true] {
            let mut g = Geo::default();
            m.put_car(&mut g, 0, Mat4::IDENTITY, 0.3, 0.2, 0.0, far);
            let (a, b) = size(&g);
            assert!((a.y.abs() < 0.05) && (1.2..1.5).contains(&b.y) && (4.2..4.8).contains(&(b.z - a.z)), "{a} {b}");
            println!("car {}", g.v.len());
            let mut g = Geo::default();
            m.put_bike(&mut g, 0, Mat4::IDENTITY, 0.3, 0.0, far);
            let (a, b) = size(&g);
            assert!(a.y.abs() < 0.05 && (1.8..2.1).contains(&b.y), "{a} {b}");
            println!("bike {}", g.v.len());
            let mut g = Geo::default();
            m.put_goat(&mut g, 0, Vec3::ZERO, 0.0, 0.0, 0.0, 0.0, far);
            let (a, b) = size(&g);
            assert!(a.y.abs() < 0.05 && (1.0..1.6).contains(&b.y), "{a} {b}");
            println!("goat {}", g.v.len());
            assert!(g.v.len() < 1_500);
        }
    }
}
