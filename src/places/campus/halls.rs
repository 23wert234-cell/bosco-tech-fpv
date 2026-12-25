//! The buildings with a shape of their own: the front building, the hall with
//! the gable, the chapel beside it and the gymnasium. Roofs as in the laser
//! scan; fronts of two buildings after photographs, the others guessed.
use super::*;

/// The hall with the gable: middle, along its ridge (south), across (east).
const HALL: Vec2 = v(56.4, 65.6);
const DOWN: Vec2 = v(-0.458, 0.889);
const OUT: Vec2 = v(0.889, 0.458);
const GYM: Vec2 = v(93.7, 96.7);
const PALE: [f32; 3] = [0.86, 0.82, 0.74];
const BEIGE: [f32; 3] = [0.76, 0.71, 0.60];
const PALE_WALL: [f32; 3] = [0.95, 0.91, 0.78];
const RED: [f32; 3] = [0.60, 0.07, 0.09];
const DARK_RED: [f32; 3] = [0.38, 0.10, 0.10];
const NAVY: [f32; 3] = [0.07, 0.09, 0.13];
const TILE: [f32; 3] = [0.42, 0.15, 0.13];
const BLOCKS: [f32; 3] = [0.60, 0.55, 0.45];

/// Faces of a roof, whichever way their corners run. It gets a floor at the
/// height of its edge: under an open shell all would count as solid.
fn slopes(b: &mut Build, faces: &[&[Vec3]], col: [f32; 3]) {
    let uv = [vec2(pack(col), 0.0); 3];
    let low = faces.iter().flat_map(|f| f.iter()).fold(f32::MAX, |m, q| m.min(q.y));
    for f in faces {
        for k in 1..f.len() - 1 {
            let t = [f[0], f[k], f[k + 1]];
            let up = (t[1] - t[0]).cross(t[2] - t[0]).y > 0.0;
            let t = if up { t } else { [t[0], t[2], t[1]] };
            b.tri(t, uv, Mat::Paint);
            b.tri([t[0], t[2], t[1]].map(|q| Vec3::new(q.x, low, q.z)), uv, Mat::Paint);
        }
    }
}

/// A wall of any outline seen from `n`.
fn upright(b: &mut Build, p: &[Vec3], n: Vec2, uv: impl Fn(Vec3) -> Vec2, m: Mat) {
    for k in 1..p.len() - 1 {
        let t = [p[0], p[k], p[k + 1]];
        let out = (t[1] - t[0]).cross(t[2] - t[0]).dot(flat(n)) > 0.0;
        let t = if out { t } else { [t[0], t[2], t[1]] };
        b.tri(t, t.map(&uv), m);
    }
}

/// Two leaves of a door in a light frame under a small roof; `at` is on the
/// wall, `n` points away from it.
fn door(b: &mut Build, at: Vec2, n: Vec2, half: f32, ground: &dyn Fn(f32, f32) -> f32) {
    let t = vec2(-n.y, n.x);
    let o = at + n * 0.5;
    let foot = Vec3::new(at.x, ground(o.x, o.y), at.y);
    boxed(b, foot - Vec3::Y * 0.3, t * (half + 0.10), 0.10, 2.50, [0.74, 0.74, 0.72]);
    for s in [-0.5, 0.5] {
        boxed(b, foot + flat(t) * half * s - Vec3::Y * 0.2, t * (half * 0.5 - 0.02), 0.13, 2.30, [0.20, 0.24, 0.30]);
    }
    boxed(b, foot + flat(n) * 0.6 + Vec3::Y * 2.45, t * (half + 0.4), 0.65, 0.12, PALE);
    boxed(b, foot + flat(n) * 0.7 - Vec3::Y * 0.4, t * (half + 0.3), 0.7, 0.45, [0.66, 0.65, 0.62]);
}

/// A house with a ridge: `lo` and `hi` are its corners across and along the
/// frame of the big hall, the ridge runs at `mid`.
struct Gabled {
    lo: Vec2,
    hi: Vec2,
    mid: f32,
    foot: f32,
    /// eaves west and east, ridge
    top: [f32; 3],
    wall: ([f32; 3], f32),
    over: f32,
}

impl Gabled {
    fn at(&self, e: f32, s: f32, y: f32) -> Vec3 {
        let q = HALL + OUT * e + DOWN * s;
        Vec3::new(q.x, y, q.y)
    }

    fn build(&self, b: &mut Build) {
        let (lo, hi, [west, east, ridge]) = (self.lo, self.hi, self.top);
        let p = |e: f32, s: f32| HALL + OUT * e + DOWN * s;
        let low = west.min(east);
        let (col, style) = self.wall;
        prism(b, &ring(vec![p(lo.x, lo.y), p(hi.x, lo.y), p(hi.x, hi.y), p(lo.x, hi.y)]), (self.foot, low - 0.02), (Mat::Front, col, self.foot, style), WHITE_ROOF);
        // above the lower eave
        let uv = |q: Vec3| vec2(pack(col), style.max(PLAIN) + q.y - self.foot);
        for (s, n) in [(lo.y, -DOWN), (hi.y, DOWN)] {
            upright(b, &[self.at(lo.x, s, low - 0.02), self.at(hi.x, s, low - 0.02), self.at(hi.x, s, east), self.at(self.mid, s, ridge), self.at(lo.x, s, west)], n, uv, Mat::Front);
        }
        for (e, y, n) in [(lo.x, west, -OUT), (hi.x, east, OUT)] {
            if y > low + 0.05 {
                upright(b, &[self.at(e, lo.y, low - 0.02), self.at(e, hi.y, low - 0.02), self.at(e, hi.y, y), self.at(e, lo.y, y)], n, uv, Mat::Front);
            }
        }
        // both sides of the roof are slabs that hang over
        for (e, y) in [(lo.x, west), (hi.x, east)] {
            let fall = (ridge - y) / (e - self.mid).abs();
            let e = e + (e - self.mid).signum() * self.over;
            let y = ridge - fall * (e - self.mid).abs();
            let (m, half) = ((lo.y + hi.y) * 0.5, (hi.y - lo.y) * 0.5 + self.over);
            let c = (self.at(e, m, y) + self.at(self.mid, m, ridge)) * 0.5;
            let across = (self.at(e, m, y) - self.at(self.mid, m, ridge)) * 0.5;
            b.block(c, flat(DOWN) * half, across, 0.14, Mat::Paint, paint(WHITE_ROOF));
            // a thin dark edge under it
            b.block(self.at(e, m, y - 0.12), flat(DOWN) * (half + 0.01), flat(OUT) * 0.04, 0.13, Mat::Paint, paint([0.24, 0.20, 0.18]));
        }
    }
}

/// The big hall with its front to the courts, and the chapel at its side.
pub fn tech_hall(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let main = Gabled { lo: v(-11.2, -24.2), hi: v(11.1, 24.0), mid: -0.17, foot: 3.8, top: [14.1, 14.2, 15.9], wall: (PALE_WALL, HIGH), over: 0.12 };
    main.build(b);
    // the part that stands forward, 14 m wide under the same roof
    let (l, r) = (-7.0, 6.55);
    let front = Gabled { lo: v(l, -27.4), hi: v(r, -24.0), mid: -0.17, foot: 6.7, top: [14.82, 14.82, 15.9], wall: (BRICK, BARE), over: 0.75 };
    front.build(b);
    let at = |e: f32, s: f32, y: f32| main.at(e, s, y);
    let g = |e: f32, s: f32| {
        let q = at(e, s, 0.0);
        ground(q.x, q.z)
    };
    // gable field, set forward to the front of the piers
    let s = -28.0;
    let deep = [at(l, s, 14.10), at(r, s, 14.10), at(r, s, 14.82), at(-0.17, s, 15.88), at(l, s, 14.82)];
    upright(b, &deep, -DOWN, |_| vec2(pack(NAVY), 0.0), Mat::Paint);
    boxed(b, at((l + r) * 0.5, -26.2, 14.05), OUT * (r - l) * 0.5, 1.80, 0.05, NAVY);
    let word = |e: f32, y: f32| at(e, s - 0.03, y);
    // read from the courts, looking south: east is on the left
    sign(b, [word(2.95, 14.36), word(-3.29, 14.36), word(-3.29, 15.02), word(2.95, 15.02)], (208.0, 64.0, 816.0, 128.0), false);
    // four piers in dark red tiles, a word down each of them, and patterned
    // blocks between
    let piers = [-6.55, -2.3, 1.95, 6.1];
    let words = [(820.0, 97.0), (820.0, 65.0), (4.0, 97.0), (4.0, 65.0)];
    for (k, e) in piers.into_iter().enumerate() {
        let foot = g(e, s - 0.3).min(g(e, s + 0.5)) - 0.5;
        let uv = |y: f32| vec2(pack(TILE), BARE + y);
        let q = [at(e + 0.37, s, foot), at(e - 0.37, s, foot), at(e - 0.37, s, 14.11), at(e + 0.37, s, 14.11)];
        b.quad(q, [uv(0.0), uv(0.0), uv(14.11 - foot), uv(14.11 - foot)], Mat::Front);
        boxed(b, at(e, s + 0.31, foot), OUT * 0.37, 0.30, 14.09 - foot, TILE);
        let (x, y) = words[k];
        let p = |i: f32, h: f32| at(e - i * 0.33, s - 0.04, h);
        boxed(b, at(e, s - 0.01, 9.35), OUT * 0.33, 0.02, 2.6, NAVY);
        sign(b, [p(-1.0, 11.95), p(-1.0, 9.35), p(1.0, 9.35), p(1.0, 11.95)], (x, y, x + 200.0, y + 30.0), false);
        if let Some(n) = piers.get(k + 1) {
            let (e0, e1) = (e + 0.37, n - 0.37);
            let uv = |y: f32| vec2(pack(BLOCKS), SCREEN + y);
            let q = [at(e1, -27.45, foot), at(e0, -27.45, foot), at(e0, -27.45, 14.11), at(e1, -27.45, 14.11)];
            b.quad(q, [uv(0.0), uv(0.0), uv(14.11 - foot), uv(14.11 - foot)], Mat::Front);
        }
    }
    // the school's emblem before the screen in the middle; no other picture
    // reads past the edge of the sheet
    let (c, half) = (-0.175, 1.18);
    let p = |i: f32, j: f32| at(c - half * i, -27.60, 11.45 + half * j);
    let uv = [vec2(0.0, 3.0), vec2(1.0, 3.0), vec2(1.0, 2.0), vec2(0.0, 2.0)];
    b.quad([p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0)], uv, Mat::Sign);
    // a foot of the same tiles at both sides
    for (e0, e1) in [(-11.2, -7.0), (6.55, 11.1)] {
        let y = g(e0, -24.6).min(g(e1, -24.6));
        boxed(b, at((e0 + e1) * 0.5, -24.2, y - 0.6), OUT * (e1 - e0) * 0.5, 0.06, 2.3, TILE);
    }
    // cables along the roof, on small feet
    for (e, s0, s1) in [(-2.6, -20.0, 18.0), (3.4, -16.0, 8.0)] {
        let y = |e: f32| 15.9 + 0.14 - (e + 0.17).abs() * 0.158;
        boxed(b, at(e, (s0 + s1) * 0.5, y(e) - 0.02), DOWN * (s1 - s0) * 0.5, 0.03, 0.09, [0.20, 0.20, 0.20]);
    }
    let on = |e: f32, s: f32| HALL + OUT * e + DOWN * s;
    door(b, on(-11.2, -14.0), -OUT, 0.95, ground);
    door(b, on(-11.2, 14.0), -OUT, 0.95, ground);
    door(b, on(11.1, -14.0), OUT, 0.95, ground);

    // ---- the chapel: lower, with its ridge along the same way ----
    let chapel = Gabled { lo: v(11.0, -1.4), hi: v(23.9, 24.0), mid: 16.3, foot: 3.8, top: [12.65, 12.25, 13.3], wall: (PALE_WALL, HIGH), over: 0.10 };
    chapel.build(b);
    let low = ring(vec![on(11.0, -5.1), on(20.6, -5.1), on(20.6, -1.3), on(11.0, -1.3)]);
    prism(b, &low, (4.0, 10.6), (Mat::Front, BRICK, 4.0, BARE), WHITE_ROOF);
    prism(b, &ring(vec![on(10.9, -5.5), on(21.0, -5.5), on(21.0, -1.3), on(10.9, -1.3)]), (10.6, 10.85), (Mat::Paint, PALE, 0.0, 0.0), WHITE_ROOF);
    // blocks as at the hall, beside its door
    let y0 = ground(on(18.0, -5.6).x, on(18.0, -5.6).y) - 0.3;
    let uv = |y: f32| vec2(pack(BEIGE), SCREEN + y);
    let p = |e: f32, y: f32| at(e, -5.13, y);
    b.quad([p(20.1, y0), p(17.4, y0), p(17.4, 10.3), p(20.1, 10.3)], [uv(0.0), uv(0.0), uv(10.3 - y0), uv(10.3 - y0)], Mat::Front);
    door(b, on(14.6, -5.1), -DOWN, 0.95, ground);
    door(b, on(23.9, 18.0), OUT, 0.95, ground);
    boxed(b, at(14.2, 20.2, 12.9), DOWN * 2.0, 2.0, 2.55, [0.70, 0.71, 0.71]);
}

pub fn gymnasium(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let on = |e: f32, s: f32| GYM + OUT * e + DOWN * s;
    let at = |e: f32, s: f32, y: f32| {
        let q = on(e, s);
        Vec3::new(q.x, y, q.y)
    };
    let (n, s, w) = (-17.8, 14.5, 14.6);
    let body = ring(vec![on(-w, n), on(w, n), on(w, s), on(-w, s)]);
    prism(b, &body, (3.2, 14.0), (Mat::Front, [0.90, 0.85, 0.77], 3.2, TALL), WHITE_ROOF);
    // hipped, very shallow, inside a low rim
    let c = [at(-w, n, 14.05), at(w, n, 14.05), at(w, s, 14.05), at(-w, s, 14.05)];
    let (r0, r1) = (at(0.0, -12.0, 15.2), at(0.0, 9.0, 15.2));
    slopes(b, &[&[c[0], c[1], r0], &[c[1], c[2], r1, r0], &[c[2], c[3], r1], &[c[3], c[0], r0, r1]], WHITE_ROOF);
    for k in 0..4 {
        let (p, q) = (c[k], c[(k + 1) % 4]);
        b.block((p + q) * 0.5 - Vec3::Y * 0.15, (q - p) * 0.5, (q - p).normalize().cross(Vec3::Y) * 0.09, 0.42, Mat::Paint, paint(PALE));
    }
    // round vents on the roof
    for (e, s) in [(-4.8, -7.0), (4.8, -7.0), (-4.8, 4.0), (4.8, 4.0)] {
        b.round(at(e, s, 14.75), &[(0.0, 0.32), (0.35, 0.32), (0.40, 0.55), (0.72, 0.50), (0.88, 0.08)], 10, Mat::Paint, vec2(pack([0.72, 0.72, 0.70]), 0.1));
    }
    door(b, on(w, -4.0), OUT, 0.95, ground);
    door(b, on(w, 9.0), OUT, 0.95, ground);
    door(b, on(-w, 8.0), -OUT, 0.95, ground);
    // the small shed at its corner
    let q = on(w + 1.3, s - 3.0);
    boxed(b, Vec3::new(q.x, ground(q.x, q.y) - 0.4, q.y), DOWN * 2.2, 1.3, 3.2, [0.66, 0.66, 0.63]);
}

/// The front building: brick, two storeys, a low roof far over the walls.
pub fn front(b: &mut Build, p: &[Vec2]) {
    let p = ring(p.to_vec());
    let brown = [0.55, 0.45, 0.38];
    prism(b, &inset(&p, 0.9), (7.4, 14.85), (Mat::Front, BRICK, 8.7, OFFICE), brown);
    prism(b, &p, (14.85, 14.95), (Mat::Paint, PALE, 0.0, 0.0), PALE);
    prism(b, &p, (14.95, 15.10), (Mat::Paint, [0.20, 0.15, 0.13], 0.0, 0.0), brown);
    // hipped: both ridges are 1.1 m above the edge
    let up = |q: Vec2, y: f32| Vec3::new(q.x, y, q.y);
    let e = |x: f32, z: f32| up(v(x, z), 15.10);
    let (r0, r1, r2) = (up(v(120.2, -132.2), 16.1), up(v(190.4, -110.2), 16.15), up(v(186.9, -95.2), 16.15));
    let [a, c, d, f, g, h, i, j] = [e(111.2, -143.0), e(145.0, -133.0), e(144.4, -130.7), e(200.4, -114.9), e(193.0, -88.6), e(178.2, -92.8), e(181.4, -105.7), e(108.6, -126.2)];
    slopes(b, &[&[a, c, r0], &[c, d, r0], &[d, r1, r0], &[d, f, r1], &[f, g, r2, r1], &[g, h, r2], &[h, i, r1, r2], &[i, j, r0, r1], &[j, a, r0]], brown);
}

/// The way in: sign, glass, steps, column and flagpole.
pub fn entrance(b: &mut Build, foot: f32) {
    let a = v(0.9614, 0.2752);
    let n = v(0.2752, -0.9614);
    // on the wall under the roof, in the middle of the sign
    let wall = v(151.6, -128.7) - n * 0.9;
    let p = |s: f32, o: f32, y: f32| {
        let q = wall + a * s + n * o;
        Vec3::new(q.x, foot + y, q.y)
    };
    let white = [0.90, 0.90, 0.87];
    let put = |b: &mut Build, s: f32, o: f32, y: f32, half: f32, deep: f32, h: f32, c: [f32; 3]| boxed(b, p(s, o, y), a * half, deep, h, c);
    // a wide, shallow band in a white frame, white below
    put(b, 0.0, 1.75, 2.95, 6.6, 1.72, 1.65, white);
    put(b, 0.0, 3.46, 3.07, 6.45, 0.06, 1.41, NAVY);
    // read from the street, looking south: east is on the left
    let face = |s0: f32, s1: f32, y0: f32, y1: f32| [p(s0, 3.54, y0), p(s1, 3.54, y0), p(s1, 3.54, y1), p(s0, 3.54, y1)];
    sign(b, face(6.2, -6.2, 3.39, 4.165), (0.0, 0.0, 1024.0, 64.0), false);
    // five bays of dark glass, a transom, the door in the middle; the street
    // sees them left of the middle
    let (mid, bay) = (0.9, 1.36);
    b.block(p(mid, 0.04, 0.42), flat(a) * bay * 2.5, flat(n) * 0.05, 2.53, Mat::Paint, Some(vec2(pack([0.05, 0.07, 0.08]), 0.95)));
    let steel = [0.78, 0.78, 0.76];
    for k in 0..=5 {
        put(b, mid + (k as f32 - 2.5) * bay, 0.10, 0.42, 0.035, 0.05, 2.53, steel);
    }
    for y in [0.42, 2.28, 2.90] {
        put(b, mid, 0.10, y, bay * 2.5, 0.05, 0.06, steel);
    }
    put(b, mid, 0.10, 0.42, 0.03, 0.05, 1.86, steel);
    for s in [-0.12, 0.12] {
        put(b, mid + s, 0.17, 1.20, 0.02, 0.03, 0.55, steel);
    }
    // four wide steps
    for k in 0..4 {
        let o = k as f32;
        put(b, mid, 1.9 - o * 0.17, -0.6, 4.4, 2.6 - o * 0.17, 0.66 + o * 0.12, [0.66 + 0.02 * o, 0.65 + 0.02 * o, 0.62 + 0.02 * o]);
    }
    // the column in small tiles, and the wall beside the glass
    let tile = [0.24, 0.55, 0.55];
    let c = p(5.9, 2.95, -0.6);
    for k in 0..11 {
        // rows of tiles, no two of quite the same colour
        let t = 0.90 + 0.22 * hash3(k, 5, 3);
        b.round(c, &[(k as f32 * 0.323, 0.26), ((k + 1) as f32 * 0.323, 0.26)], 12, Mat::Paint, vec2(pack(tile.map(|v| v * t)), 0.35));
    }
    for i in 0..5 {
        for k in 0..8 {
            let t = 0.90 + 0.18 * hash3(i, k, 9);
            put(b, 4.75 + i as f32 * 0.34, 0.05, 0.42 + k as f32 * 0.316, 0.165, 0.045, 0.306, [0.62, 0.71, 0.75].map(|v| v * t));
        }
    }
    // low planters of brick at the left
    for (s, o, half, deep, h) in [(8.6, 1.9, 2.1, 1.5, 0.75), (8.9, 4.6, 2.4, 0.9, 0.45)] {
        put(b, s, o, -0.8, half, deep, 0.8 + h, BRICK);
        put(b, s, o, h - 0.02, half - 0.15, deep - 0.15, 0.05, [0.24, 0.18, 0.12]);
        for k in 0..5 {
            let r = hash3(k, h as i32 * 7 + 1, 4);
            let q = p(s + (k as f32 - 2.0) * half * 0.38, o, h);
            b.round(q, &[(0.0, 0.10), (0.25 + 0.25 * r, 0.30 + 0.12 * r), (0.5 + 0.4 * r, 0.05)], 6, Mat::Paint, vec2(pack([0.16 + 0.06 * r, 0.27, 0.11]), 0.0));
        }
    }
    // flagpole, 16 m, on its base of concrete
    let f = p(-4.0, 6.6, 0.0);
    let f = Vec3::new(f.x, foot - 0.2, f.z);
    boxed(b, f - Vec3::Y * 0.8, a * 1.0, 0.8, 1.8, [0.68, 0.67, 0.64]);
    b.round(f, &[(0.9, 0.09), (16.0, 0.045)], 8, Mat::Paint, vec2(pack([0.80, 0.81, 0.82]), 0.4));
    b.round(f, &[(16.0, 0.02), (16.1, 0.11), (16.25, 0.02)], 8, Mat::Paint, vec2(pack(WHITE), 0.5));
}

/// The small yard between the second hall and the drive: a wall around it, a
/// roof along the hall, a sail and a parasol over the tables.
pub fn yard(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let on = |p: Vec2| Vec3::new(p.x, ground(p.x, p.y), p.y);
    for w in [v(13.0, -60.0), v(16.8, -68.5), v(20.8, -77.2), v(25.0, -79.3)].windows(2) {
        let (m, d) = ((w[0] + w[1]) * 0.5, (w[1] - w[0]) * 0.5);
        boxed(b, on(m) - Vec3::Y * 0.5, d, 0.08, 2.7, [0.50, 0.42, 0.35]);
    }
    let roof = [v(13.0, -59.0), v(18.0, -60.3), v(19.0, -58.4), v(31.6, -63.8), v(32.0, -62.6), v(14.8, -54.9)];
    let y = on(v(17.0, -58.0)).y + 3.2;
    prism(b, &ring(roof.to_vec()), (y, y + 0.18), (Mat::Paint, [0.50, 0.38, 0.29], 0.0, 0.0), [0.56, 0.42, 0.32]);
    for q in [v(13.6, -58.8), v(17.7, -60.0), v(24.0, -60.3), v(30.5, -63.0)] {
        post(b, on(q), 0.07, y - on(q).y, [0.44, 0.33, 0.26]);
    }
    // the sail: four corners at two heights, on posts
    let c = [(v(24.4, -69.2), 3.3), (v(29.2, -67.9), 2.8), (v(28.4, -65.0), 3.3), (v(24.0, -65.8), 2.8)].map(|(q, h)| (q, on(q) + Vec3::Y * h));
    let cloth = vec2(pack([0.86, 0.70, 0.36]), 0.0);
    let top = c.map(|q| q.1 + Vec3::Y * 0.02);
    let low = c.map(|q| q.1);
    let up = (top[1] - top[0]).cross(top[2] - top[0]).y > 0.0;
    let turn = |q: [Vec3; 4], up: bool| if up { q } else { [q[0], q[3], q[2], q[1]] };
    b.flat(turn(top, up), Mat::Paint, cloth);
    b.flat(turn(low, !up), Mat::Paint, cloth);
    for (q, t) in c {
        post(b, on(q), 0.05, t.y - on(q).y, [0.55, 0.56, 0.57]);
    }
    for (q, col) in [(v(19.6, -62.6), [0.20, 0.27, 0.33]), (v(20.8, -66.8), [0.20, 0.27, 0.33])] {
        let p = on(q);
        b.round(p, &[(0.0, 0.03), (2.1, 0.03), (2.12, 1.45), (2.65, 0.04)], 8, Mat::Paint, vec2(pack(col), 0.0));
        b.round(p, &[(0.0, 0.06), (0.68, 0.06), (0.69, 0.55), (0.75, 0.55)], 10, Mat::Paint, vec2(pack([0.62, 0.61, 0.58]), 0.0));
    }
}

/// Rims, roof lights and lean-tos of the halls in steps.
pub fn hall_roofs(b: &mut Build, halls: &[(&[Vec2], f32)], ground: &dyn Fn(f32, f32) -> f32) {
    for (p, top) in halls.iter().take(6) {
        for k in 0..p.len() {
            let (a, c) = (p[k], p[(k + 1) % p.len()]);
            let m = (a + c) * 0.5;
            // low, or it would shade the corners the light is taken at
            boxed(b, Vec3::new(m.x, top - 0.25, m.y), (c - a) * 0.5, 0.12, 0.31, [0.56, 0.56, 0.54]);
        }
    }
    let long = v(0.407, 0.913);
    for (x, z, y) in [
        (17.4, -42.0, 13.9),
        (18.6, -31.6, 13.9),
        (20.2, -26.0, 13.9),
        (21.8, -20.0, 13.9),
        (24.4, -14.4, 13.9),
        (27.6, -36.4, 14.0),
        (30.0, -30.4, 14.0),
        (35.0, -20.0, 14.0),
        (46.6, -73.4, 14.1),
        (49.0, -65.0, 14.1),
        (45.0, -64.0, 14.1),
        (52.0, -59.0, 14.1),
    ] {
        boxed(b, Vec3::new(x, y - 0.05, z), long * 1.6, 0.55, 0.30, [0.60, 0.60, 0.57]);
        b.block(Vec3::new(x, y + 0.2, z), flat(long) * 1.48, flat(vec2(-long.y, long.x)) * 0.45, 0.08, Mat::Paint, Some(vec2(pack([0.42, 0.45, 0.46]), 0.6)));
    }
    for (hall, from, to, deep) in [(4usize, 0.07, 0.37, 3.0), (3, 0.05, 0.27, 2.6)] {
        let p = halls[hall].0;
        let (a, c) = (p[0].lerp(p[3], from), p[0].lerp(p[3], to));
        let out = (p[0] - p[1]).normalize();
        let y = ground(a.x + out.x, a.y + out.y);
        let q = ring(vec![a + out * deep, c + out * deep, c, a]);
        prism(b, &q, (y - 1.0, y + 3.4), (Mat::Front, CREAM, y, PLAIN), [0.55, 0.42, 0.36]);
    }
}

/// Where the single letters stand on the sheet of signs.
fn letter(c: char) -> (f32, f32, f32, f32) {
    let k = "CSEMATID".find(c).unwrap_or(0);
    let (x, y) = (670.0 + 80.0 * (k % 4) as f32, 387.0 + 58.0 * (k / 4) as f32);
    (x + 1.0, y + 1.0, x + 79.0, y + 57.0)
}

/// A red stripe from the ground to the roof at the corner of a hall, with its
/// letters one below the other. One of them after a photograph; on which
/// corner the others have theirs is estimated.
pub fn stripes(b: &mut Build, halls: &[(&[Vec2], f32)], ground: &dyn Fn(f32, f32) -> f32) {
    const HALF: f32 = 0.31;
    for (k, word) in [(1usize, "ACE"), (2, "IDEA"), (3, "MSET"), (4, "MAT"), (5, "CSEE")] {
        let (p, top) = halls[k];
        // on the long wall to the yard; the first hall has a house there
        let (corner, along) = if k == 5 { (p[2], p[3] - p[2]) } else { (p[2], p[1] - p[2]) };
        let along = along.normalize();
        let n = if k == 5 { (p[2] - p[1]).normalize() } else { (p[2] - p[3]).normalize() };
        let mid = corner + along * (HALF - 0.05);
        let foot = ground(mid.x + n.x, mid.y + n.y);
        let c = Vec3::new(mid.x, foot - 0.6, mid.y);
        boxed(b, c, along * HALF, 0.09, top + 0.04 - c.y, RED);
        // seen from outside, the left end first
        let left = vec2(-n.y, n.x) * HALF;
        let left = if flat(left).cross(Vec3::Y).dot(flat(n)) < 0.0 { left } else { -left };
        let mut face = |y0: f32, y1: f32, uv: (f32, f32, f32, f32)| {
            let q = mid + n * 0.105;
            let e = |s: f32, y: f32| Vec3::new(q.x + left.x * s, y, q.y + left.y * s);
            sign(b, [e(1.0, y0), e(-1.0, y0), e(-1.0, y1), e(1.0, y1)], uv, false);
        };
        let blank = (1000.0, 392.0, 1016.0, 440.0);
        let (first, high) = (mix(foot, top, 0.63), 0.445);
        face(first, top + 0.04, blank);
        for (i, l) in word.chars().enumerate() {
            let y = first - high * i as f32;
            face(y - high, y, letter(l));
        }
        face(foot - 0.6, first - high * word.len() as f32, blank);
        // a floodlight on an arm
        let q = mid - along * (HALF + 0.35);
        let y = foot + 3.4;
        boxed(b, Vec3::new(mid.x, y, mid.y) - flat(along) * (HALF + 0.15), along * 0.32, 0.025, 0.05, RED);
        boxed(b, Vec3::new(q.x, y, q.y), along * 0.025, 0.025, 0.35, RED);
        boxed(b, Vec3::new(q.x, y + 0.35, q.y), along * 0.20, 0.13, 0.32, [0.16, 0.15, 0.15]);
        if k == 5 {
            continue;
        }
        // a low bed of brick along the wall
        let m = corner + along * 5.2 + n * 0.75;
        let g = Vec3::new(m.x, ground(m.x, m.y), m.y);
        boxed(b, g - Vec3::Y * 0.5, along * 3.0, 0.65, 0.95, [0.46, 0.22, 0.18]);
        boxed(b, g + Vec3::Y * 0.40, along * 2.85, 0.52, 0.08, [0.24, 0.18, 0.12]);
        for i in 0..5 {
            let r = |s: i32| hash3(i, k as i32, s);
            let q = g + flat(along) * (i as f32 - 2.0) * 1.1 + Vec3::Y * 0.4;
            let (w, h) = (0.38 + 0.22 * r(1), 0.6 + 0.9 * r(2));
            b.round(q, &[(0.0, 0.12), (h * 0.5, w), (h * 0.85, w * 0.75), (h, 0.06)], 7, Mat::Paint, vec2(pack([0.17 + 0.05 * r(3), 0.26 + 0.05 * r(4), 0.12]), 0.0));
        }
    }
}

/// Doors under awnings of cloth, along the wall from `a` to `c` of a long
/// house; the yard is to the west.
pub fn awnings(b: &mut Build, a: Vec2, c: Vec2, ground: &dyn Fn(f32, f32) -> f32) {
    let t = (c - a).normalize();
    let n = if t.perp().x < 0.0 { t.perp() } else { -t.perp() };
    let cloth = [0.27, 0.25, 0.20];
    for f in [0.12, 0.37, 0.63, 0.88] {
        let p = a.lerp(c, f) - n * 0.1;
        let foot = ground(p.x + n.x, p.y + n.y);
        let at = |s: f32, o: f32, y: f32| Vec3::new(p.x + t.x * s + n.x * o, foot + y, p.y + t.y * s + n.y * o);
        boxed(b, at(0.0, 0.0, -0.3), t * 0.62, 0.05, 2.45, [0.80, 0.78, 0.72]);
        boxed(b, at(0.0, 0.0, -0.3), t * 0.48, 0.08, 2.36, [0.30, 0.25, 0.22]);
        // high at the wall, its lower edge out over the way
        let w = 1.05;
        let (hi, wall, out) = ([at(-w, 0.02, 3.05), at(w, 0.02, 3.05)], [at(-w, 0.02, 2.2), at(w, 0.02, 2.2)], [at(-w, 1.35, 2.2), at(w, 1.35, 2.2)]);
        let uv = [vec2(pack(cloth), 0.0); 3];
        let mut face = |q: [Vec3; 3], way: Vec3| {
            let out = (q[1] - q[0]).cross(q[2] - q[0]).dot(way) > 0.0;
            b.tri(if out { q } else { [q[0], q[2], q[1]] }, uv, Mat::Paint);
        };
        let up = flat(n) + Vec3::Y;
        face([hi[0], hi[1], out[1]], up);
        face([hi[0], out[1], out[0]], up);
        face([wall[0], wall[1], out[1]], -Vec3::Y);
        face([wall[0], out[1], out[0]], -Vec3::Y);
        face([hi[0], wall[0], out[0]], flat(-t));
        face([hi[1], wall[1], out[1]], flat(t));
    }
}

/// Tables, beds and a roof between the gymnasium and the square of bare earth.
pub fn eating_court(b: &mut Build, low: &[Vec2; 4], side: &[Vec2; 4], ground: &dyn Fn(f32, f32) -> f32) {
    let on = |p: Vec2| Vec3::new(p.x, ground(p.x, p.y), p.y);
    // the dark red panel at the corner of the low front
    let t = (low[0] - low[3]).normalize();
    let m = low[3] + t * 1.2;
    boxed(b, Vec3::new(m.x, ground(m.x - 1.0, m.y) - 0.6, m.y), t * 1.2, 0.10, 11.0 - ground(m.x - 1.0, m.y) + 0.6, DARK_RED);
    // a roof along the house in the east
    let (a, c) = (side[3].lerp(side[0], 0.30), side[3].lerp(side[0], 0.98));
    let out = (side[3] - side[2]).normalize();
    let y = 9.35;
    prism(b, &ring(vec![a, c, c + out * 3.4, a + out * 3.4]), (y, y + 0.16), (Mat::Paint, [0.55, 0.45, 0.36], 0.0, 0.0), [0.62, 0.53, 0.43]);
    for k in 0..4 {
        let p = a.lerp(c, k as f32 / 3.0) + out * 3.2;
        post(b, on(p), 0.07, y - on(p).y, [0.44, 0.36, 0.30]);
    }
    // benches and tables in rows
    for i in 0..2 {
        for k in 0..5 {
            table(b, v(108.4, 60.6) + OUT * (k as f32 * 2.7 + 0.6) + DOWN * (i as f32 * 4.9 - 1.6), DOWN, ground);
        }
    }
    // big round tubs and light bins in turn along the edge of the asphalt
    for (k, p) in [v(120.5, 14.7), v(116.7, 21.8), v(113.0, 28.8), v(109.4, 35.6), v(107.8, 38.6)].into_iter().enumerate() {
        let p = on(p);
        let h = 0.35 + 0.55 * hash3(k as i32, 2, 6);
        b.round(p - Vec3::Y * 0.2, &[(0.0, 0.70), (1.05, 0.82), (1.05, 0.72), (0.98, 0.62)], 14, Mat::Paint, vec2(pack([0.66, 0.59, 0.50]), 0.0));
        b.round(p + Vec3::Y * 0.75, &[(0.0, 0.25), (h * 0.6, 0.50), (h, 0.10)], 7, Mat::Paint, vec2(pack([0.20, 0.28, 0.12]), 0.0));
    }
    for p in [v(118.6, 18.2), v(114.9, 25.3), v(111.2, 32.3), v(106.6, 40.8), HALL + OUT * 8.0 + DOWN * -25.2] {
        b.round(on(p) - Vec3::Y * 0.1, &[(0.0, 0.28), (0.85, 0.32)], 10, Mat::Paint, vec2(pack([0.80, 0.76, 0.68]), 0.0));
        b.round(on(p) + Vec3::Y * 0.75, &[(0.0, 0.33), (0.20, 0.32), (0.30, 0.20), (0.33, 0.02)], 10, Mat::Paint, vec2(pack([0.45, 0.47, 0.50]), 0.0));
    }
}

/// What `f` builds is only to look at: wires nobody should hang in.
pub fn airy(b: &mut Build, f: impl FnOnce(&mut Build)) {
    let n = b.t.len();
    f(b);
    let wires = b.t.split_off(n);
    b.ghost.extend(wires);
}

/// The covered way between the front building and the low house beside it. It
/// is open at both ends, 3 m high and well over 4 m wide.
pub fn breezeway(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let roof = ring(vec![v(105.7, -141.7), v(110.6, -140.4), v(107.9, -127.2), v(104.8, -124.6), v(103.0, -128.3)]);
    prism(b, &roof, (12.05, 12.30), (Mat::Paint, [0.24, 0.20, 0.18], 0.0, 0.0), [0.50, 0.46, 0.41]);
    for p in [v(103.4, -127.9), v(107.7, -127.6), v(105.9, -141.3), v(110.2, -140.2)] {
        post(b, Vec3::new(p.x, ground(p.x, p.y), p.y), 0.06, 12.1 - ground(p.x, p.y), [0.17, 0.14, 0.13]);
    }
}

/// A low block: cream plaster over a foot of brick, a gable whose ridge runs away from the lawn. Corners from the north-west on, `top` is
/// the height of the eaves in the north, the ridge, the eaves in the south;
/// `front` where its door is and how wide, and the windows.
pub fn block(b: &mut Build, r: [Vec2; 4], foot: f32, top: [f32; 3], front: (f32, f32, &[(f32, f32)]), ground: &dyn Fn(f32, f32) -> f32) {
    let roof = [0.86, 0.82, 0.73];
    let [north, ridge, south] = top.map(|t| t - 0.14);
    let up = |q: Vec2, y: f32| Vec3::new(q.x, y, q.y);
    let low = north.min(south);
    prism(b, &ring(r.to_vec()), (foot - 1.6, low), (Mat::Front, CREAM, foot, BLOCK), roof);
    let away = (r[1] - r[0]).normalize();
    let across = (r[3] - r[0]).normalize();
    let (m0, m1) = (r[0].lerp(r[3], 0.46), r[1].lerp(r[2], 0.46));
    let uv = |q: Vec3| vec2(pack(CREAM), BASED + q.y - foot);
    for (n, a, m, c) in [(-away, r[0], m0, r[3]), (away, r[1], m1, r[2])] {
        upright(b, &[up(a, low), up(c, low), up(c, south), up(m, ridge), up(a, north)], n, uv, Mat::Front);
    }
    if north > low {
        upright(b, &[up(r[0], low), up(r[1], low), up(r[1], north), up(r[0], north)], -across, uv, Mat::Front);
    }
    let along = flat(r[1] - r[0]) * 0.5 + flat(away) * 0.55;
    for (a, y) in [(r[0], north), (r[3], south)] {
        let m = a + (r[1] - r[0]) * 0.5;
        let top = (m0 + m1) * 0.5;
        let k = 1.0 + 0.55 / top.distance(m);
        let edge = up(top, ridge).lerp(up(m, y), k);
        b.block((up(top, ridge) + edge) * 0.5, along, (edge - up(top, ridge)) * 0.5, 0.14, Mat::Paint, paint(roof));
        b.block(edge - Vec3::Y * 0.10, along, flat(across) * 0.04, 0.12, Mat::Paint, paint([0.30, 0.25, 0.22]));
        // and at both gables
        for e in [-1.0, 1.0] {
            b.block((up(top, ridge) + edge) * 0.5 + along * e - Vec3::Y * 0.10, flat(away) * 0.04, (edge - up(top, ridge)) * 0.5, 0.12, Mat::Paint, paint([0.30, 0.25, 0.22]));
        }
    }
    // the dark slot along the ridge
    boxed(b, up((m0 + m1) * 0.5 + across * 0.4, ridge + 0.13), away * (r[0].distance(r[1]) * 0.5 - 2.6), 0.55, 0.05, [0.24, 0.24, 0.25]);
    // the gable towards the lawn: a door set back, windows, benches, a bin
    let on = |t: f32, o: f32| r[0].lerp(r[3], t) - away * o;
    let y = |q: Vec2| ground(q.x, q.y);
    let (at, half, windows) = front;
    let d = on(at, 0.0);
    let f = y(on(at, 0.6));
    boxed(b, up(d, f - 0.3), across * (half + 0.08), 0.05, 2.62, [0.34, 0.30, 0.24]);
    boxed(b, up(d, f - 0.3), across * half, 0.08, 2.54, [0.07, 0.07, 0.07]);
    // a metre of brick below, whatever the ground does
    let long = r[0].distance(r[3]);
    for (s0, s1) in [(0.0, at - half / long), (at + half / long, 1.0)] {
        let [p, q] = [s0, s1].map(|s| on(s, 0.04));
        let uv = |c: Vec3| vec2(pack(BRICK), BARE + c.y - f + 0.6);
        airy(b, |b| upright(b, &[up(p, f - 0.6), up(q, f - 0.6), up(q, f + 1.02), up(p, f + 1.02)], -away, uv, Mat::Front));
    }
    for &(t, half) in windows {
        // flat on the wall, which is what one hits
        airy(b, |b| {
            boxed(b, up(on(t, 0.0), f + 0.98), across * (half + 0.07), 0.04, 1.08, [0.17, 0.15, 0.11]);
            b.block(up(on(t, 0.0), f + 1.05), flat(across) * half, flat(away) * 0.07, 0.94, Mat::Paint, Some(vec2(pack([0.10, 0.12, 0.11]), 0.6)));
        });
    }
    for t in [0.17, 0.33, 0.64, 0.88] {
        let q = on(t, 0.75);
        boxed(b, up(q, y(q) + 0.42), across * 0.95, 0.17, 0.06, [0.52, 0.34, 0.24]);
        for e in [-0.75, 0.75] {
            boxed(b, up(q + across * e, y(q) - 0.2), across * 0.05, 0.14, 0.62, [0.55, 0.53, 0.50]);
        }
    }
    let q = on(0.97, 1.0);
    b.round(up(q, y(q)), &[(0.0, 0.26), (0.95, 0.29), (0.98, 0.10)], 10, Mat::Paint, vec2(pack([0.13, 0.30, 0.56]), 0.1));
}

/// The slim tower of brick beside the chapel: a screen of blocks towards the
/// courts, a cap like half a barrel, and a thin cross.
pub fn tower(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let c = v(78.3, 71.9);
    let half = 1.0;
    let at = |e: f32, s: f32, y: f32| {
        let q = c + OUT * e + DOWN * s;
        Vec3::new(q.x, y, q.y)
    };
    let foot = ground(c.x, c.y);
    let (l, w) = (OUT * half, DOWN * half);
    prism(b, &ring(vec![c - l - w, c + l - w, c + l + w, c - l + w]), (foot - 0.8, 17.6), (Mat::Front, BRICK, foot, BARE), PALE);
    let uv = |y: f32| vec2(pack(BLOCKS), SCREEN + y);
    let p = |e: f32, y: f32| at(e, -half - 0.03, y);
    let (y0, y1) = (foot + 0.6, 17.3);
    b.quad([p(0.72, y0), p(-0.72, y0), p(-0.72, y1), p(0.72, y1)], [uv(0.0), uv(0.0), uv(y1 - y0), uv(y1 - y0)], Mat::Front);
    // the cap, its round ends towards north and south
    let r = half + 0.10;
    let arc: Vec<Vec2> = (0..=8).map(|k| Vec2::from_angle(std::f32::consts::PI * k as f32 / 8.0) * vec2(r, 1.40)).collect();
    let cream = [0.60, 0.51, 0.42];
    for k in arc.windows(2) {
        let q = |i: usize, s: f32| at(k[i].x, s, 17.6 + k[i].y);
        let f = [q(0, -r), q(0, r), q(1, r), q(1, -r)];
        let out = (f[1] - f[0]).cross(f[2] - f[0]).dot(f[0] + f[2] - at(0.0, -r, 17.6) - at(0.0, r, 17.6)) > 0.0;
        b.flat(if out { f } else { [f[1], f[0], f[3], f[2]] }, Mat::Paint, vec2(pack(cream), 0.0));
    }
    for s in [-r, r] {
        let end: Vec<Vec3> = arc.iter().map(|q| at(q.x, s, 17.6 + q.y)).collect();
        upright(b, &end, DOWN * s.signum(), |_| vec2(pack(cream.map(|v| v * 0.9)), 0.0), Mat::Paint);
    }
    let grey = [0.55, 0.55, 0.53];
    boxed(b, at(0.0, -r - 0.05, 17.0), OUT * 0.04, 0.04, 3.7, grey);
    boxed(b, at(0.0, -r - 0.05, 20.05), OUT * 0.36, 0.04, 0.08, grey);
}

/// Where the yard of the halls ends in the north: a bed with a round tree, a
/// table under a parasol.
pub fn patio(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let on = |p: Vec2| Vec3::new(p.x, ground(p.x, p.y), p.y);
    let along = (v(105.5, -122.3) - v(84.8, -113.0)).normalize();
    let out = v(0.407, 0.913);
    let m = v(97.0, -118.5) + out * 1.0;
    boxed(b, on(m) - Vec3::Y * 0.5, along * 5.2, 0.95, 1.05, [0.58, 0.31, 0.25]);
    boxed(b, on(m) + Vec3::Y * 0.50, along * 5.05, 0.80, 0.08, [0.24, 0.18, 0.12]);
    for k in 0..7 {
        let r = |s: i32| hash3(k, 41, s);
        let q = on(m + along * ((k as f32 - 3.0) * 1.35)) + Vec3::Y * 0.5;
        let (w, h) = (0.45 + 0.2 * r(1), 0.5 + 0.7 * r(2));
        b.round(q, &[(0.0, 0.15), (h * 0.5, w), (h * 0.85, w * 0.7), (h, 0.06)], 7, Mat::Paint, vec2(pack([0.20, 0.29 + 0.05 * r(4), 0.11]), 0.0));
    }
    // a dark window in the wall of the hall behind
    let q = v(94.5, -117.36) + out * 0.02;
    b.block(Vec3::new(q.x, on(m).y + 2.0, q.y), flat(along) * 1.5, flat(out) * 0.05, 1.7, Mat::Paint, Some(vec2(pack([0.06, 0.09, 0.11]), 0.7)));
    let p = on(v(97.6, -109.0));
    let white = [0.80, 0.80, 0.77];
    b.round(p, &[(0.0, 0.05), (0.72, 0.05), (0.73, 0.62), (0.78, 0.62), (0.79, 0.03), (2.2, 0.025), (2.22, 1.55), (2.72, 0.05)], 8, Mat::Paint, vec2(pack([0.62, 0.62, 0.68]), 0.0));
    for k in 0..4 {
        let d = Vec2::from_angle(k as f32 * 1.571 + 0.4);
        boxed(b, p + flat(d) * 1.0 + Vec3::Y * 0.42, d.perp() * 0.45, 0.14, 0.05, white);
        boxed(b, p + flat(d) * 0.75, d * 0.30, 0.03, 0.40, [0.25, 0.26, 0.27]);
    }
}

/// The radio mast in the corner of two halls. One can hit the mast; its wires
/// are only to look at.
pub fn mast(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let c = v(11.4, -49.9);
    let foot = ground(c.x, c.y);
    let grey = [0.50, 0.51, 0.52];
    let leg = |k: usize, y: f32| {
        let d = Vec2::from_angle(k as f32 * 2.094) * 0.20;
        Vec3::new(c.x + d.x, y, c.y + d.y)
    };
    let top = 18.9;
    for k in 0..3 {
        let p = leg(k, foot - 0.5);
        boxed(b, p, vec2(0.022, 0.0), 0.022, top + 0.5 - foot, grey);
    }
    let n = 16;
    airy(b, |b| {
        for i in 0..n {
            let y = |i: usize| foot + (top - foot) * i as f32 / n as f32;
            for k in 0..3 {
                street::strut(b, leg(k, y(i)), leg((k + 1) % 3, y(i + 1)), 0.012, grey);
            }
        }
        for k in 0..3 {
            let d = Vec2::from_angle(k as f32 * 2.094 + 0.5);
            let q = c + d * 9.0;
            street::strut(b, leg(k, 17.0), Vec3::new(q.x, 14.0, q.y), 0.010, [0.35, 0.35, 0.36]);
        }
    });
    // a pole with the beam: a boom and rods across it
    let d = v(0.82, -0.57);
    boxed(b, Vec3::new(c.x, top - 0.3, c.y), vec2(0.03, 0.0), 0.03, 2.4, grey);
    boxed(b, Vec3::new(c.x, 19.4, c.y), d * 2.4, 0.03, 0.06, grey);
    for (x, half) in [(-2.3, 3.6), (-0.8, 3.3), (0.9, 3.1), (2.3, 2.9)] {
        let q = c + d * x;
        airy(b, |b| boxed(b, Vec3::new(q.x, 19.42, q.y), d.perp() * half, 0.014, 0.028, grey));
    }
}

/// A white board in a bed of brick before the gymnasium, read from the courts.
pub fn white_sign(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let c = v(101.9, 57.7);
    let y = ground(c.x, c.y);
    let p = Vec3::new(c.x, y, c.y);
    boxed(b, p - Vec3::Y * 0.5, OUT * 2.5, 0.75, 1.0, [0.50, 0.24, 0.19]);
    for k in 0..6 {
        let q = p + flat(OUT) * ((k as f32 - 2.5) * 0.80);
        b.taper(q + Vec3::Y * 0.45, flat(OUT) * 0.42, flat(DOWN) * 0.55, flat(OUT) * 0.40, flat(DOWN) * 0.48, 0.38 + 0.08 * hash3(k, 7, 2), Mat::Roof, paint([0.17, 0.26, 0.10]));
    }
    let half = 0.80;
    let m = p;
    boxed(b, m + Vec3::Y * 0.75, OUT * (half + 0.03), 0.05, 0.82, [0.88, 0.88, 0.86]);
    let q = |s: f32, h: f32| m + flat(OUT) * half * s - flat(DOWN) * 0.07 + Vec3::Y * h;
    sign(b, [q(1.0, 0.83), q(-1.0, 0.83), q(-1.0, 1.52), q(1.0, 1.52)], (2.0, 388.0, 254.0, 498.0), false);
}

/// Stands on the bank, barriers, goals and poles around the football field;
/// bulbs on wires over the courts; the fence along the halls.
pub fn beside_the_field(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let g = |x: f32, y: f32| FIELD + EAST * x + NORTH * y;
    let on = |p: Vec2| Vec3::new(p.x, ground(p.x, p.y), p.y);
    let metal = [0.70, 0.71, 0.72];
    // three low stands of aluminium
    for k in 0..3 {
        let n = -17.0 + k as f32 * 10.0;
        for i in 0..5 {
            let e = -46.6 - 0.72 * i as f32;
            let y = on(g(-46.6, n)).y + 0.42 + 0.36 * i as f32;
            let p = g(e, n);
            boxed(b, Vec3::new(p.x, y, p.y), NORTH * 4.4, 0.14, 0.05, metal);
            let p = g(e + 0.36, n);
            boxed(b, Vec3::new(p.x, y - 0.36, p.y), NORTH * 4.4, 0.13, 0.04, metal);
            for s in [-4.2, 0.0, 4.2] {
                let p = g(e, n + s);
                let f = ground(p.x, p.y) - 0.2;
                if y - f > 0.05 {
                    boxed(b, Vec3::new(p.x, f, p.y), NORTH * 0.03, 0.10, y - f, [0.5, 0.5, 0.5]);
                }
            }
        }
    }
    // barriers inside the track, north of the field
    let arc: Vec<Vec2> = (0..=22).map(|k| 0.42 + 2.3 * k as f32 / 22.0).map(|a| g(30.2 * a.cos(), 48.0 + 30.2 * a.sin())).collect();
    fence(b, &arc, ground, 1.05, false);
    for e in [-6.0, -2.5, 1.0] {
        let p = on(g(e, 91.6));
        b.round(p, &[(-0.3, 0.06), (8.5, 0.035)], 6, Mat::Paint, vec2(pack([0.62, 0.62, 0.60]), 0.1));
    }
    // goals of another game
    for (e, n, s) in [(-12.0, 58.6, 1.0), (12.0, -58.6, -1.0)] {
        for x in [-3.66, 3.66] {
            boxed(b, on(g(e + x, n)) - Vec3::Y * 0.1, EAST * 0.06, 0.06, 2.54, WHITE);
            let (hi, lo) = (on(g(e + x, n + s * 0.8)) + Vec3::Y * 2.4, on(g(e + x, n + s * 2.0)));
            street::strut(b, hi, lo, 0.03, WHITE);
            boxed(b, on(g(e + x, n + s * 0.4)) + Vec3::Y * 2.38, NORTH * 0.4, 0.03, 0.06, WHITE);
        }
        boxed(b, on(g(e, n)) + Vec3::Y * 2.40, EAST * 3.72, 0.06, 0.12, WHITE);
    }
    // curbs of the pits are painted; white posts at the fence of the halls
    let line = [v(19.5, -104.0), v(-10.0, -50.0)];
    for k in 0..=19 {
        let p = on(line[0].lerp(line[1], k as f32 / 19.0));
        boxed(b, p - Vec3::Y * 0.3, vec2(0.05, 0.0), 0.05, 2.45, [0.84, 0.84, 0.81]);
    }
    let p = on(v(4.6, -78.6));
    b.round(p - Vec3::Y * 0.4, &[(0.0, 0.33), (1.15, 0.33), (1.15, 0.05)], 10, Mat::Paint, vec2(pack([0.62, 0.60, 0.56]), 0.0));
    lamp(b, p, -EAST, 8.2, 0.9);

    // bulbs from hoop to hoop, both ends at the piers of the big hall, and
    // from pole to pole over the terrace of the long house
    let up = |p: Vec2, y: f32| on(p) + Vec3::Y * y;
    let pier = |e: f32| {
        let p = HALL + OUT * e + DOWN * -28.05;
        Vec3::new(p.x, 10.6, p.y)
    };
    let courts = [pier(6.1), up(v(86.9, 44.2), 3.5), up(v(91.9, 34.2), 3.5), up(v(96.8, 24.3), 3.5), up(v(77.3, 14.1), 3.5), up(v(72.3, 24.1), 3.5), up(v(67.4, 34.0), 3.5), pier(-6.55)];
    let poles = [v(60.3, 13.5), v(62.6, 10.6), v(65.2, 6.6), v(67.0, 3.0), v(69.5, 0.8), v(71.8, -7.0)];
    for p in poles {
        post(b, on(p), 0.025, 4.2, [0.13, 0.13, 0.14]);
    }
    let terrace = poles.map(|p| up(p, 4.15));
    for w in courts.windows(2).chain(terrace.windows(2)) {
        let n = (w[0].distance(w[1]) / 1.1).ceil() as usize;
        let sag = (w[0].distance(w[1]) * 0.16).min(2.2);
        let at = |t: f32| w[0].lerp(w[1], t) - Vec3::Y * sag * t * (1.0 - t);
        airy(b, |b| {
            for i in 0..n {
                let (s, t) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
                street::strut(b, at(s), at(t), 0.008, [0.10, 0.10, 0.10]);
                b.round(at(t) - Vec3::Y * 0.22, &[(0.0, 0.01), (0.05, 0.04), (0.12, 0.03), (0.22, 0.02)], 5, Mat::Paint, vec2(pack([0.92, 0.86, 0.70]), 2.0));
            }
        });
    }
}

/// A long table with its benches; `d` is the way of the boards.
fn table(b: &mut Build, p: Vec2, d: Vec2, ground: &dyn Fn(f32, f32) -> f32) {
    let wood = [0.56, 0.47, 0.37];
    let q = Vec3::new(p.x, ground(p.x, p.y), p.y);
    let side = d.perp();
    boxed(b, q + Vec3::Y * 0.70, d * 1.8, 0.36, 0.06, wood);
    for e in [-0.72, 0.72] {
        boxed(b, q + flat(side) * e + Vec3::Y * 0.41, d * 1.8, 0.14, 0.05, wood);
    }
    for e in [-1.3, 1.3] {
        boxed(b, q + flat(d) * e - Vec3::Y * 0.2, side * 0.70, 0.04, 0.62, [0.36, 0.36, 0.36]);
        boxed(b, q + flat(d) * e - Vec3::Y * 0.2, side * 0.04, 0.04, 0.90, [0.36, 0.36, 0.36]);
    }
}

/// Eight cypresses in a row beside the big hall, close to 18 m high.
pub fn cypresses(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    for k in 0..8 {
        let r = |s: i32| hash3(k, s, 91);
        let p = CYPRESS[k as usize];
        let h = 16.6 + 2.4 * r(3);
        let foot = Vec3::new(p.x, ground(p.x, p.y) - 0.3, p.y);
        b.round(foot, &[(0.0, 0.24), (1.2, 0.22)], 7, Mat::Paint, vec2(pack([0.27, 0.21, 0.16]), 0.0));
        let w = 1.15 + 0.25 * r(4);
        let rings: Vec<(f32, f32)> = [(0.05, 0.25), (0.10, 0.80), (0.24, 1.0), (0.42, 0.96), (0.60, 0.80), (0.77, 0.55), (0.90, 0.27), (1.0, 0.03)]
            .iter()
            .enumerate()
            .map(|(i, &(y, f))| (y * h, f * w * (0.90 + 0.20 * hash3(k, i as i32, 17))))
            .collect();
        let g = 0.85 + 0.3 * r(5);
        b.round(foot, &rings, 9, Mat::Roof, vec2(pack([0.09 * g, 0.16 * g, 0.075 * g]), 0.0));
    }
}

/// Around the lawn: a lamp and strings of pennants at the path, tables in the
/// shade at its end, and the white statue before the long house.
pub fn lawn_things(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let on = |p: Vec2| Vec3::new(p.x, ground(p.x, p.y), p.y);
    lamp(b, on(v(141.5, -98.6)), v(0.3, 0.95), 7.6, 0.5);
    for (p, d) in [(v(166.0, -83.0), v(0.88, 0.47)), (v(171.5, -84.5), v(0.95, 0.30)), (v(165.5, -76.0), v(0.88, 0.47))] {
        table(b, p, d, ground);
    }
    for (p, q) in [(v(126.0, -111.0), v(150.0, -105.5)), (v(127.5, -108.6), v(149.0, -100.5))] {
        let (a, c) = (on(p) + Vec3::Y * 3.6, on(q) + Vec3::Y * 3.4);
        for q in [p, q] {
            post(b, on(q), 0.035, 3.6, [0.45, 0.45, 0.46]);
        }
        let at = |t: f32| a.lerp(c, t) - Vec3::Y * 3.2 * t * (1.0 - t);
        let n = 30;
        airy(b, |b| {
            for i in 0..n {
                let (s, t) = (at(i as f32 / n as f32), at((i + 1) as f32 / n as f32));
                street::strut(b, s, t, 0.006, [0.8, 0.8, 0.8]);
                let col = [[0.62, 0.08, 0.08], [0.88, 0.88, 0.86], [0.07, 0.07, 0.08]][i % 3];
                let (l, r) = (s.lerp(t, 0.18), s.lerp(t, 0.72));
                let tip = (l + r) * 0.5 - Vec3::Y * 0.36;
                let uv = [vec2(pack(col), 0.0); 3];
                b.tri([l, r, tip], uv, Mat::Paint);
                b.tri([r, l, tip], uv, Mat::Paint);
            }
        });
    }
    let p = on(v(64.3, -2.9));
    boxed(b, p - Vec3::Y * 0.3, EAST * 0.42, 0.42, 1.25, [0.70, 0.62, 0.52]);
    let white = vec2(pack([0.88, 0.88, 0.86]), 0.1);
    b.round(p + Vec3::Y * 0.95, &[(0.0, 0.30), (0.45, 0.25), (0.95, 0.22), (1.25, 0.25), (1.42, 0.17), (1.48, 0.07), (1.54, 0.09), (1.66, 0.11), (1.77, 0.05)], 10, Mat::Paint, white);
    for (s, y) in [(-1.0, 0.98), (1.0, 1.50)] {
        let (a, c) = (p + flat(NORTH) * s * 0.18 + Vec3::Y * 2.28, p + flat(NORTH) * s * 0.34 + flat(EAST) * 0.24 + Vec3::Y * (0.95 + y));
        b.block((a + c) * 0.5, (c - a) * 0.5, flat(EAST) * 0.05, 0.10, Mat::Paint, Some(white));
    }
}

/// What the courts see of the rooms before the gymnasium: a way in of glass
/// between piers of brick, a brick wall, all under the cream roof.
pub fn lobby(b: &mut Build, p: &[Vec2; 4], ground: &dyn Fn(f32, f32) -> f32) {
    let len = p[0].distance(p[1]);
    let at = |e: f32, o: f32, y: f32| {
        let q = p[0] + (p[1] - p[0]) * (e / len) - DOWN * o;
        Vec3::new(q.x, y, q.y)
    };
    let foot = |e: f32| ground(at(e, 0.8, 0.0).x, at(e, 0.8, 0.0).z);
    let uv = |y: f32| vec2(pack([0.56, 0.24, 0.18]), BARE + y);
    let (e0, y0) = (8.4, foot(8.4).min(foot(len)) - 0.4);
    let h = 10.3 - y0;
    b.quad([at(len, 0.04, y0), at(e0, 0.04, y0), at(e0, 0.04, 10.3), at(len, 0.04, 10.3)], [uv(0.0), uv(0.0), uv(h), uv(h)], Mat::Front);
    for e in [4.9, 8.0] {
        boxed(b, at(e, 0.2, foot(e) - 0.4), OUT * 0.45, 0.24, 10.3 - foot(e) + 0.4, [0.52, 0.22, 0.17]);
    }
    let dark = Some(vec2(pack([0.07, 0.08, 0.09]), 0.7));
    let f = foot(6.4);
    b.block(at(6.45, 0.03, f - 0.1), flat(OUT) * 1.1, flat(DOWN) * 0.05, 2.7, Mat::Paint, dark);
    for e in [5.4, 6.45, 7.5] {
        boxed(b, at(e, 0.08, f), OUT * 0.04, 0.04, 2.7, [0.55, 0.53, 0.50]);
    }
    for e in [15.0, 22.0, 27.0] {
        let y = foot(e) + 1.9;
        airy(b, |b| {
            boxed(b, at(e, 0.05, y - 0.72), OUT * 1.05, 0.05, 1.44, [0.32, 0.14, 0.11]);
            b.block(at(e, 0.09, y - 0.62), flat(OUT) * 0.95, flat(DOWN) * 0.05, 1.24, Mat::Paint, dark);
        });
    }
}

/// Before the long house by the courts: broad steps with their rails up to
/// the terrace, a dark railing behind the hedge, and at the corner of the
/// lawn a big bush in white blossom.
pub fn terrace(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let (d, n) = (v(-0.517, 0.856), v(0.856, 0.517));
    let a = v(60.0, 15.4);
    let (lo, hi) = (ground(62.3, 21.6), ground(58.6, 19.5) + 0.05);
    let rise = (hi - lo) / 5.0;
    for k in 0..5 {
        let half = 0.8 + 0.23 * (4 - k) as f32;
        let c = a + d * 4.2 + n * (1.1 + half);
        let y = lo + rise * (k + 1) as f32;
        boxed(b, Vec3::new(c.x, lo - 0.5, c.y), d * 3.9, half, y - lo + 0.5, [0.80, 0.70, 0.57]);
    }
    let dark = [0.10, 0.10, 0.11];
    for t in [2.2, 6.4] {
        let p = |o: f32, y: f32| {
            let q = a + d * t + n * o;
            Vec3::new(q.x, y, q.y)
        };
        for (o, y) in [(2.5, hi), (4.7, lo)] {
            boxed(b, p(o, y - 0.1), n * 0.025, 0.025, 1.05, dark);
        }
        for h in [0.92, 0.50] {
            street::strut(b, p(2.5, hi + h), p(4.7, lo + h), 0.025, dark);
        }
    }
    for t in [-0.1, 8.5] {
        let q = a + d * t + n * 2.3;
        boxed(b, Vec3::new(q.x, lo - 0.3, q.y), d * 0.3, 0.3, hi - lo + 1.2, [0.78, 0.62, 0.48]);
    }
    fence(b, &[v(71.6, -6.2), v(71.3, -4.2), v(64.9, 6.3), v(59.6, 15.0)], ground, 1.05, true);

    // the big trees along the lawn fork low, into several stems
    for (i, t) in ROW.into_iter().enumerate() {
        let foot = Vec3::new(t.x, ground(t.x, t.y) - 0.3, t.y);
        for k in 0..4 {
            let r = |s: i32| hash3(i as i32, k, s);
            let d = flat(Vec2::from_angle((k as f32 + 0.7 * r(1)) * 1.571));
            let side = d.cross(Vec3::Y);
            let ring = |o: f32, y: f32, w: f32| (0..6).map(|a| Vec2::from_angle(a as f32 * 1.0472) * w).map(|a| foot + d * (o + a.x) + side * a.y + Vec3::Y * y).collect::<Vec<_>>();
            let rows = [ring(0.35, 0.0, 0.50), ring(0.75, 2.2, 0.34), ring(1.2 + 0.4 * r(2), 5.0, 0.25), ring(1.7 + 0.5 * r(3), 7.8, 0.14)];
            for w in rows.windows(2) {
                for a in 0..6 {
                    let c = (a + 1) % 6;
                    let f = [w[0][a], w[0][c], w[1][c], w[1][a]];
                    let out = (f[1] - f[0]).cross(f[2] - f[0]).dot(f[0] + f[1] - w[0][0] - w[0][3]) > 0.0;
                    b.flat(if out { f } else { [f[1], f[0], f[3], f[2]] }, Mat::Paint, vec2(pack([0.33, 0.25, 0.18]), 0.0));
                }
            }
        }
    }

    let p = v(69.6, -21.6);
    let foot = Vec3::new(p.x, ground(p.x, p.y), p.y);
    b.round(foot, &[(0.0, 0.5), (0.5, 0.9), (0.8, 2.1), (1.7, 2.45), (2.5, 1.9), (3.0, 0.9), (3.15, 0.1)], 11, Mat::Roof, vec2(pack([0.13, 0.22, 0.08]), 0.0));
    airy(b, |b| {
        for k in 0..70 {
            let r = |s: i32| hash3(k, s, 63);
            let (a, y) = (r(1) * std::f32::consts::TAU, 0.8 + 2.0 * r(2));
            let w = if y < 1.7 { mix(2.1, 2.45, (y - 0.8) / 0.9) } else { mix(2.45, 1.45, (y - 1.7) / 1.1) };
            let q = foot + flat(Vec2::from_angle(a)) * (w * 0.99) + Vec3::Y * y;
            boxed(b, q, Vec2::from_angle(a) * 0.05, 0.08, 0.13, [0.90, 0.90, 0.82]);
        }
    });
}

/// Lattice pylons far off in the south-east, on the bearings of a photograph;
/// how far they stand is a guess. Only to look at.
pub fn pylons(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let grey = [0.46, 0.48, 0.50];
    let at = [v(264.0, 365.0), v(560.0, 295.0)];
    let along = (at[1] - at[0]).normalize();
    let arms = [(30.0, 7.5), (36.0, 6.0), (42.0, 4.5)];
    airy(b, |b| {
        for p in at {
            let foot = ground(p.x, p.y) - 0.5;
            let leg = |k: usize, y: f32| {
                let w = mix(4.0, 0.8, (y / 28.0).min(1.0));
                let (s, t) = ([1.0, 1.0, -1.0, -1.0][k % 4], [1.0, -1.0, -1.0, 1.0][k % 4]);
                let q = p + (along * s + along.perp() * t) * w;
                Vec3::new(q.x, foot + y, q.y)
            };
            let rows = [0.0, 9.0, 17.0, 23.0, 28.0, 34.0, 40.0, 46.0];
            for y in rows.windows(2) {
                for k in 0..4 {
                    street::strut(b, leg(k, y[0]), leg(k, y[1]), 0.16, grey);
                    street::strut(b, leg(k, y[0]), leg(k + 1, y[1]), 0.08, grey);
                }
            }
            for (y, half) in arms {
                boxed(b, Vec3::new(p.x, foot + y, p.y), along.perp() * half, 0.18, 0.35, grey);
            }
        }
        for (y, half) in arms {
            for s in [-1.0, 1.0] {
                let q = |i: usize| {
                    let c = at[i] + along.perp() * half * s;
                    Vec3::new(c.x, ground(at[i].x, at[i].y) + y - 2.0, c.y)
                };
                let wire = |t: f32| q(0).lerp(q(1), t) - Vec3::Y * 36.0 * t * (1.0 - t);
                for k in 0..12 {
                    street::strut(b, wire(k as f32 / 12.0), wire((k + 1) as f32 / 12.0), 0.05, [0.25, 0.26, 0.27]);
                }
            }
        }
    });
}
