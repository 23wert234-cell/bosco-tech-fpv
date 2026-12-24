//! The yards between the halls in steps, and the garden behind the front
//! building, after stills of videos.
use super::halls::airy;
use super::*;

/// Smooth plaster of the halls towards their yards; light enough to count as
/// washed in the shader.
const TAN: [f32; 3] = [0.95, 0.83, 0.74];
const FRAME: [f32; 3] = [0.15, 0.17, 0.19];
const BLUE: [f32; 3] = [0.10, 0.30, 0.50];
const GREY: [f32; 3] = [0.09, 0.11, 0.12];
const EARTH: [f32; 3] = [0.24, 0.18, 0.12];

/// A wall seen from outside: `at` is its left lower corner on the ground,
/// `t` runs along it, `n` away from it.
struct Face {
    at: Vec3,
    t: Vec2,
    n: Vec2,
    glass: [f32; 3],
}

impl Face {
    fn p(&self, s: f32, o: f32, y: f32) -> Vec3 {
        self.at + flat(self.t) * s + flat(self.n) * o + Vec3::Y * y
    }

    /// Mirrored panes in a dark frame, `nx` by `ny`. Flat on the wall, which
    /// is what one hits.
    fn window(&self, b: &mut Build, (s0, s1): (f32, f32), (y0, y1): (f32, f32), nx: usize, ny: usize) {
        let (m, half) = ((s0 + s1) * 0.5, (s1 - s0) * 0.5);
        airy(b, |b| {
            b.block(self.p(m, 0.05, y0), flat(self.t) * half, flat(self.n) * 0.04, y1 - y0, Mat::Paint, Some(vec2(pack(self.glass), 0.8)));
            for k in 0..=nx {
                let s = mix(s0, s1, k as f32 / nx as f32);
                boxed(b, self.p(s, 0.07, y0), self.t * 0.035, 0.05, y1 - y0, FRAME);
            }
            for k in 0..=ny {
                let y = mix(y0, y1, k as f32 / ny as f32);
                boxed(b, self.p(m, 0.07, y - 0.035), self.t * (half + 0.035), 0.05, 0.07, FRAME);
            }
        });
    }

    /// Cloth on a slope over a door.
    fn awning(&self, b: &mut Build, (s0, s1): (f32, f32), high: f32, low: f32, out: f32) {
        let uv = [vec2(pack([0.10, 0.10, 0.12]), 0.0); 3];
        let (hi, wall, edge) = ([s0, s1].map(|s| self.p(s, 0.06, high)), [s0, s1].map(|s| self.p(s, 0.06, low)), [s0, s1].map(|s| self.p(s, out, low)));
        let mut face = |q: [Vec3; 3], way: Vec3| {
            let ok = (q[1] - q[0]).cross(q[2] - q[0]).dot(way) > 0.0;
            b.tri(if ok { q } else { [q[0], q[2], q[1]] }, uv, Mat::Paint);
        };
        let up = flat(self.n) + Vec3::Y;
        face([hi[0], hi[1], edge[1]], up);
        face([hi[0], edge[1], edge[0]], up);
        face([wall[0], wall[1], edge[1]], -Vec3::Y);
        face([wall[0], edge[1], edge[0]], -Vec3::Y);
        face([hi[0], wall[0], edge[0]], flat(-self.t));
        face([hi[1], wall[1], edge[1]], flat(self.t));
    }

    /// Clipped into a tall block with round corners.
    fn hedge(&self, b: &mut Build, s: f32, r: f32, h: f32, green: [f32; 3]) {
        let ring = [(0.0, r * 0.45), (0.5, r * 0.85), (1.1, r), (h - 0.6, r), (h - 0.15, r * 0.75), (h, r * 0.2)];
        b.round(self.p(s, 1.15, 0.0), &ring, 9, Mat::Paint, vec2(pack(green), 0.0));
        // leaves that stand out, lighter and darker
        airy(b, |b| {
            for k in 0..90 {
                let x = |i: i32| hash3(k, (s * 10.0) as i32, i);
                let u = Vec2::from_angle(x(1) * std::f32::consts::TAU);
                let c = self.p(s, 1.15, 0.5 + (h - 1.1) * x(2)) + flat(u) * r * 0.97;
                let col = green.map(|v| v * (0.85 + 0.35 * x(3)));
                b.taper(c, flat(u) * 0.05, flat(u.perp()) * (0.05 + 0.07 * x(4)), flat(u) * 0.03, flat(u.perp()) * 0.04, 0.09, Mat::Paint, paint(col));
            }
        });
    }

    /// A low bed of brick along the wall.
    fn bed(&self, b: &mut Build, s0: f32, s1: f32) {
        let (m, half) = ((s0 + s1) * 0.5, (s1 - s0) * 0.5);
        boxed(b, self.p(m, 0.95, -0.4), self.t * half, 0.85, 0.80, [0.50, 0.25, 0.19]);
        boxed(b, self.p(m, 0.95, 0.38), self.t * (half - 0.15), 0.70, 0.06, EARTH);
    }
}

/// The walls of the halls towards their three yards. The yard at the fifth
/// hall is after two stills; its place follows from two plants the survey has
/// at the same distances from the corner. The others are like it, a guess.
pub fn yards(b: &mut Build, halls: &[(&[Vec2], f32)], ground: &dyn Fn(f32, f32) -> f32) {
    for k in [5usize, 4, 3] {
        let ((p, top), (west, low)) = (halls[k], halls[k - 1]);
        let wall = |b: &mut Build, a: Vec2, c: Vec2, n: Vec2, top: f32| {
            let t = (c - a).normalize();
            let len = a.distance(c);
            let y = (0..=8).map(|i| a.lerp(c, i as f32 / 8.0) + n * 1.0).map(|q| ground(q.x, q.y)).fold(f32::MAX, f32::min);
            let f = Face { at: Vec3::new(a.x, y, a.y), t, n, glass: BLUE };
            let uv = |h: f32| vec2(pack(TAN), PLAIN + h);
            let q = [f.p(0.0, 0.04, -0.3), f.p(len, 0.04, -0.3), f.p(len, 0.04, top - 0.27 - y), f.p(0.0, 0.04, top - 0.27 - y)];
            let q = if (q[1] - q[0]).cross(q[2] - q[0]).dot(flat(n)) > 0.0 { q } else { [q[1], q[0], q[3], q[2]] };
            let h = q.map(|c| c.y - y);
            b.quad(q, [uv(h[0].max(0.0)), uv(h[1].max(0.0)), uv(h[2]), uv(h[3])], Mat::Front);
            f
        };
        // from the corner between both halls to the one with the red stripe
        let n = (p[2] - p[1]).normalize();
        let south = wall(b, p[3], p[2] - (p[2] - p[3]).normalize() * if k == 5 { 0.60 } else { 0.0 }, n, top);
        let e = (west[2] - west[3]).normalize();
        let along = (west[2] - west[1]).normalize();
        // the corner, on the line of that wall
        let from = west[1] + along * (p[3] - west[1]).dot(along);
        let side = wall(b, from, west[2] - along * 0.60, e, low);
        // joints between the panels, two and two
        airy(b, |b| {
            for s in [7.36, 14.72] {
                for d in [-0.17, 0.17] {
                    boxed(b, south.p(s + d, 0.05, 0.0), south.t * 0.02, 0.012, top - 0.3 - south.at.y, [0.70, 0.60, 0.53]);
                }
            }
        });
        south.window(b, (3.0, 6.0), (1.25, 3.50), 4, 3);
        south.window(b, (15.5, 17.7), (1.25, 3.50), 2, 3);
        side.window(b, (1.0, 5.6), (1.25, 3.10), 5, 2);
        if k == 3 {
            south.window(b, (12.0, 13.5), (1.25, 3.50), 2, 3);
        }
        if k != 4 {
            continue;
        }
        south.window(b, (8.5, 9.8), (1.25, 3.50), 2, 3);
        south.window(b, (12.0, 13.5), (1.25, 3.50), 2, 3);
        south.bed(b, 1.4, 9.5);
        south.bed(b, 12.2, 20.6);
        let (light, dark) = ([0.24, 0.36, 0.10], [0.11, 0.21, 0.08]);
        for (s, r, h, green) in [(2.2, 0.85, 3.7, light), (6.65, 0.85, 3.7, light), (8.55, 1.05, 4.1, dark), (13.4, 0.75, 3.8, light), (19.0, 1.10, 3.9, [0.21, 0.28, 0.11])] {
            south.hedge(b, s, r, h, green);
        }
        south.awning(b, (9.65, 11.9), 2.95, 2.15, 1.3);
        boxed(b, south.p(10.8, 0.06, -0.3), south.t * 0.95, 0.05, 2.45, [0.12, 0.13, 0.15]);
        // round tables; one parasol is closed
        for (s, o, open) in [(17.0, 3.6, false), (11.6, 5.2, true)] {
            let q = south.p(s, o, 0.0);
            let q = Vec3::new(q.x, ground(q.x, q.z), q.z);
            let cloth = [0.12, 0.17, 0.17];
            b.round(q, &[(0.0, 0.05), (0.70, 0.05), (0.71, 0.58), (0.76, 0.58)], 10, Mat::Paint, vec2(pack([0.62, 0.61, 0.58]), 0.0));
            let shade: &[(f32, f32)] = if open { &[(0.7, 0.025), (2.15, 0.025), (2.17, 1.45), (2.65, 0.05)] } else { &[(0.7, 0.025), (1.25, 0.03), (1.27, 0.20), (2.2, 0.12), (2.65, 0.03)] };
            b.round(q, shade, 8, Mat::Paint, vec2(pack(cloth), 0.0));
        }
    }
}

/// Lines of the letters on the wall, in boxes 1 high; the first number is the
/// width.
fn glyph(c: char) -> (f32, Vec<Vec<Vec2>>) {
    let arc = |x: f32, y: f32, rx: f32, ry: f32, from: f32, to: f32, n: usize| -> Vec<Vec2> {
        (0..=n).map(|k| (from + (to - from) * k as f32 / n as f32).to_radians()).map(|a| vec2(x + rx * a.cos(), y + ry * a.sin())).collect()
    };
    let l = |p: &[(f32, f32)]| p.iter().map(|q| vec2(q.0, q.1)).collect::<Vec<_>>();
    match c {
        'B' => (0.58, vec![l(&[(0.06, 0.0), (0.06, 1.0)]), [l(&[(0.0, 1.0)]), arc(0.26, 0.76, 0.24, 0.24, 90.0, -90.0, 5), l(&[(0.06, 0.52)])].concat(), [l(&[(0.26, 0.52)]), arc(0.28, 0.26, 0.28, 0.26, 90.0, -90.0, 5), l(&[(0.0, 0.0)])].concat()]),
        'O' => (0.92, vec![arc(0.46, 0.5, 0.46, 0.5, 0.0, 360.0, 14)]),
        'S' => (0.56, vec![[arc(0.28, 0.76, 0.24, 0.24, 30.0, 250.0, 6), arc(0.27, 0.27, 0.27, 0.27, 70.0, -150.0, 6)].concat()]),
        'C' => (0.80, vec![arc(0.48, 0.5, 0.46, 0.5, 48.0, 312.0, 11)]),
        'T' => (0.64, vec![l(&[(0.0, 1.0), (0.64, 1.0)]), l(&[(0.32, 0.0), (0.32, 1.0)])]),
        'E' => (0.50, vec![l(&[(0.50, 1.0), (0.06, 1.0), (0.06, 0.0), (0.50, 0.0)]), l(&[(0.06, 0.52), (0.40, 0.52)])]),
        'H' => (0.70, vec![l(&[(0.06, 0.0), (0.06, 1.0)]), l(&[(0.64, 0.0), (0.64, 1.0)]), l(&[(0.06, 0.52), (0.64, 0.52)])]),
        _ => (0.45, Vec::new()),
    }
}

/// The garden behind the front building: a wall with the name of the school,
/// the pale fields between the windows, shrubs in pots, and the corner with
/// parasols behind a wall of brick. The wall with the name stands where a
/// photograph from the lawn has a low pale wall of that size.
pub fn garden(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let on = |p: Vec2| Vec3::new(p.x, ground(p.x, p.y), p.y);
    // along the building, and away from it
    let (t, n) = (v(0.9626, 0.2710), v(-0.2710, 0.9626));
    let c = v(151.8, -102.4);
    let half = 2.9;
    let foot = [-half, 0.0, half].map(|s| on(c + t * s).y).into_iter().fold(f32::MAX, f32::min);
    let f = Face { at: Vec3::new(c.x, foot, c.y), t, n, glass: GREY };
    b.block(f.p(0.0, 0.0, -0.4), flat(t) * half, flat(n) * 0.17, 1.82, Mat::Front, Some(vec2(pack([0.95, 0.87, 0.68]), PLAIN + 1.0)));
    boxed(b, f.p(0.0, 0.0, 1.42), t * (half + 0.05), 0.22, 0.08, BRICK);
    // read from the lawn in the south: west is on the left
    let (size, gap) = (0.52, 0.10);
    let word = "BOSCO TECH";
    let long: f32 = word.chars().map(|c| (glyph(c).0 + gap * 2.0) * size).sum::<f32>() - gap * 2.0 * size;
    let mut s = -long * 0.5;
    airy(b, |b| {
        for c in word.chars() {
            let (w, lines) = glyph(c);
            for line in &lines {
                for q in line.windows(2) {
                    let [p0, p1] = [q[0], q[1]].map(|q| f.p(s + q.x * size, 0.0, 1.53 + q.y * size));
                    street::strut(b, p0, p1, 0.026, [0.10, 0.09, 0.09]);
                }
            }
            s += (w + gap * 2.0) * size;
        }
        // river pebbles at its foot
        for k in 0..44 {
            let r = |s: i32| hash3(k, s, 77);
            let q = on(c + t * ((k as f32 + r(1)) / 44.0 * 2.0 - 1.0) * half + n * (0.24 + 0.30 * r(2)));
            let (w, g) = (0.06 + 0.05 * r(3), 0.42 + 0.25 * r(4));
            let d = Vec2::from_angle(r(5) * 3.0);
            b.taper(q - Vec3::Y * 0.02, flat(d) * w * 1.4, flat(d.perp()) * w, flat(d) * w * 0.7, flat(d.perp()) * w * 0.5, 0.09, Mat::Paint, paint([g, g * 0.98, g * 0.95]));
        }
    });

    // pale fields between the windows of the ground floor, as wide as the
    // brick the shader leaves there
    let (a, e) = (v(108.6, -126.2), v(181.4, -105.7));
    let d = (e - a).normalize();
    let out = vec2(-d.y, d.x);
    let wall = a - out * 0.9;
    let way = -vec2(out.y, -out.x);
    let first = (wall.dot(way) / 4.7).ceil() as i32;
    let sign = way.dot(d).signum();
    for k in -24..=24 {
        let s = (((first + k) as f32) * 4.7 - wall.dot(way)) * sign;
        let q = wall + d * s;
        if !(139.0..176.5).contains(&q.x) {
            continue;
        }
        let y = on(q + out * 1.0).y;
        let g = Face { at: Vec3::new(q.x, 8.7, q.y), t: d, n: out, glass: GREY };
        airy(b, |b| {
            for (y, h) in [(1.05, 1.55), (4.42, 1.55)] {
                boxed(b, g.p(0.0, 0.02, y), d * 1.05, 0.03, h, [0.90, 0.85, 0.72]);
            }
        });
        if k % 2 != 0 {
            continue;
        }
        for x in [-1.15, 1.15] {
            let p = g.p(x, 0.95, 0.0);
            let p = Vec3::new(p.x, y, p.z);
            b.round(p, &[(0.0, 0.22), (0.45, 0.30), (0.46, 0.24)], 8, Mat::Paint, vec2(pack([0.10, 0.10, 0.11]), 0.0));
            b.round(p, &[(0.44, 0.15), (0.85, 0.50), (1.45, 0.52), (1.85, 0.12)], 7, Mat::Paint, vec2(pack([0.20, 0.27, 0.12]), 0.0));
            airy(b, |b| {
                for i in 0..34 {
                    let r = |s: i32| hash3(i, k * 2 + (x > 0.0) as i32, s);
                    let u = Vec2::from_angle(r(1) * std::f32::consts::TAU);
                    boxed(b, p + flat(u) * 0.49 + Vec3::Y * (0.80 + 0.75 * r(2)), u * 0.04, 0.05, 0.09, [0.90, 0.89, 0.82]);
                }
            });
        }
    }

    // the corner between both wings, behind a wall of brick
    let (p0, p1) = (v(173.9, -106.9), v(171.9, -99.8));
    let y = on(p0).y.min(on(p1).y);
    let (m, h) = ((p0 + p1) * 0.5, (p1 - p0) * 0.5);
    boxed(b, Vec3::new(m.x, y - 0.4, m.y), h, 0.12, 2.25, BRICK);
    for q in [v(176.7, -103.6), v(175.6, -99.6)] {
        b.round(on(q), &[(0.0, 0.03), (2.05, 0.03), (2.07, 1.35), (2.50, 0.05)], 8, Mat::Paint, vec2(pack([0.88, 0.88, 0.85]), 0.0));
        b.round(on(q), &[(0.0, 0.06), (0.70, 0.06), (0.71, 0.55), (0.76, 0.55)], 10, Mat::Paint, vec2(pack([0.62, 0.61, 0.58]), 0.0));
    }
}

/// What a photograph all around the lawn shows of the houses at its far end:
/// door and windows of the tall house of brick, the pale field at the end of
/// the front building, a light on a pole, two bins.
pub fn around(b: &mut Build, north: &[Vec2], ground: &dyn Fn(f32, f32) -> f32) {
    let on = |p: Vec2| Vec3::new(p.x, ground(p.x, p.y), p.y);
    let middle = north.iter().sum::<Vec2>() / north.len() as f32;
    let face = |a: Vec2, c: Vec2| {
        let t = (c - a).normalize();
        let n = if t.perp().dot(a - middle) > 0.0 { t.perp() } else { -t.perp() };
        // the wall stands back under the roof
        let q = a - n * 1.1;
        Face { at: Vec3::new(q.x, on((a + c) * 0.5 + n).y, q.y), t, n, glass: GREY }
    };
    let dark = [0.13, 0.12, 0.11];
    // the long side to the lawn, from the west
    let long = face(north[2], north[1]);
    boxed(b, long.p(20.9, 0.05, -0.3), long.t * 0.95, 0.05, 2.75, [0.34, 0.20, 0.16]);
    boxed(b, long.p(20.9, 0.08, -0.3), long.t * 0.80, 0.05, 2.62, dark);
    // the end to the garden: one window above, two below, one more at the edge
    let end = face(north[1], north[0]);
    for (s, y) in [(3.0, 1.35), (7.0, 1.35), (7.4, 5.30), (11.2, 5.30)] {
        end.window(b, (s - 0.75, s + 0.75), (y, y + 1.25), 2, 1);
    }
    // the dark edge of its roof
    for k in 0..4 {
        let (p, q) = (north[k], north[(k + 1) % 4]);
        let m = (p + q) * 0.5;
        airy(b, |b| boxed(b, Vec3::new(m.x, 17.18, m.y), (q - p) * 0.5, 0.05, 0.40, [0.16, 0.14, 0.13]));
    }
    // the south end of the front building: pale, with a window, brick beside
    let (a, c) = (v(178.2, -92.8), v(193.0, -88.6));
    let t = (c - a).normalize();
    let n = vec2(-t.y, t.x);
    let g = Face { at: Vec3::new(a.x - n.x * 0.9, 8.7, a.y - n.y * 0.9), t, n, glass: GREY };
    airy(b, |b| {
        boxed(b, g.p(8.6, 0.02, 3.55), t * 3.6, 0.03, 2.55, [0.90, 0.85, 0.72]);
    });
    g.window(b, (8.0, 9.6), (4.35, 5.55), 2, 1);

    let p = v(150.3, -92.0);
    let grey = [0.72, 0.72, 0.70];
    post(b, on(p), 0.06, 8.4, grey);
    boxed(b, on(p) + Vec3::Y * 8.3, v(0.89, 0.46) * 0.9, 0.04, 0.08, grey);
    for s in [-0.85, 0.85] {
        boxed(b, on(p + v(0.89, 0.46) * s) + Vec3::Y * 8.36, v(0.89, 0.46) * 0.20, 0.14, 0.22, grey);
    }
    for q in [v(163.0, -76.2), v(160.4, -70.6)] {
        b.round(on(q) - Vec3::Y * 0.1, &[(0.0, 0.28), (0.95, 0.31), (1.10, 0.20), (1.12, 0.02)], 10, Mat::Paint, vec2(pack([0.84, 0.83, 0.79]), 0.0));
    }
}
