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
const PALE_WALL: [f32; 3] = [0.85, 0.83, 0.77];
const RED: [f32; 3] = [0.60, 0.07, 0.09];
const DARK_RED: [f32; 3] = [0.38, 0.10, 0.10];
const NAVY: [f32; 3] = [0.07, 0.09, 0.13];

/// Faces of a roof, whichever way their corners run.
fn slopes(b: &mut Build, faces: &[&[Vec3]], col: [f32; 3]) {
    let uv = [vec2(pack(col), 0.0); 3];
    for f in faces {
        for k in 1..f.len() - 1 {
            let t = [f[0], f[k], f[k + 1]];
            let up = (t[1] - t[0]).cross(t[2] - t[0]).y > 0.0;
            b.tri(if up { t } else { [t[0], t[2], t[1]] }, uv, Mat::Paint);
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
    let main = Gabled { lo: v(-11.2, -24.2), hi: v(11.1, 24.0), mid: 0.55, foot: 3.8, top: [14.1, 14.2, 15.9], wall: (PALE_WALL, HIGH), over: 0.12 };
    main.build(b);
    // the part that stands forward, 14 m wide under the same roof
    let (l, r) = (-7.0, 6.55);
    let front = Gabled { lo: v(l, -27.4), hi: v(r, -24.0), mid: 0.55, foot: 6.7, top: [14.78, 14.88, 15.9], wall: (BRICK, BARE), over: 0.55 };
    front.build(b);
    let at = |e: f32, s: f32, y: f32| main.at(e, s, y);
    let g = |e: f32, s: f32| {
        let q = at(e, s, 0.0);
        ground(q.x, q.z)
    };
    // gable field, set forward to the front of the piers
    let s = -28.0;
    let deep = [at(l, s, 14.05), at(r, s, 14.05), at(r, s, 14.88), at(0.55, s, 15.88), at(l, s, 14.78)];
    upright(b, &deep, -DOWN, |_| vec2(pack(NAVY), 0.0), Mat::Paint);
    let c = at((l + r) * 0.5, (s - 24.0) * 0.5 - 1.5, 13.80);
    boxed(b, c, OUT * (r - l) * 0.5, 0.52, 0.27, BEIGE);
    let word = |e: f32, y: f32| at(e, s - 0.03, y);
    // read from the courts, looking south: east is on the left
    sign(b, [word(4.73, 14.14), word(-3.63, 14.14), word(-3.63, 15.02), word(4.73, 15.02)], (208.0, 64.0, 816.0, 128.0), false);
    // four piers of brick, and patterned blocks between them
    let piers = [-6.55, -2.3, 1.95, 6.1];
    for (k, e) in piers.into_iter().enumerate() {
        let foot = g(e, s - 0.3).min(g(e, s + 0.5)) - 0.5;
        let p = at(e, s + 0.30, foot);
        let uv = |y: f32| vec2(pack(BRICK), BARE + y);
        let q = [at(e + 0.45, s, foot), at(e - 0.45, s, foot), at(e - 0.45, s, 13.82), at(e + 0.45, s, 13.82)];
        b.quad(q, [uv(0.0), uv(0.0), uv(13.82 - foot), uv(13.82 - foot)], Mat::Front);
        boxed(b, p + flat(DOWN) * 0.01, OUT * 0.45, 0.30, 13.80 - foot, BRICK);
        boxed(b, at(e, s - 0.03, foot + 0.75), OUT * 0.34, 0.03, 1.75, [0.13, 0.15, 0.18]);
        for i in 0..3 {
            boxed(b, at(e, s - 0.065, foot + 0.95 + i as f32 * 0.5), OUT * 0.17, 0.02, 0.34, [0.36, 0.40, 0.45]);
        }
        if let Some(n) = piers.get(k + 1) {
            let (e0, e1) = (e + 0.45, n - 0.45);
            let uv = |e: f32, y: f32| vec2(pack(BEIGE), SCREEN + y + 0.0 * e);
            let q = [at(e1, -27.45, foot), at(e0, -27.45, foot), at(e0, -27.45, 13.82), at(e1, -27.45, 13.82)];
            b.quad(q, [uv(e1, 0.0), uv(e0, 0.0), uv(e0, 13.82 - foot), uv(e1, 13.82 - foot)], Mat::Front);
        }
    }
    // a low rail before it
    for k in 0..=10 {
        let e = mix(-7.2, 6.8, k as f32 / 10.0);
        boxed(b, at(e, -30.2, g(e, -30.2) - 0.3), OUT * 0.025, 0.025, 1.30, [0.12, 0.12, 0.13]);
        if k < 10 && k != 5 {
            let f = mix(-7.2, 6.8, (k + 1) as f32 / 10.0);
            for y in [0.45, 0.95] {
                let (p, q) = (at(e, -30.2, g(e, -30.2) + y), at(f, -30.2, g(f, -30.2) + y));
                b.block((p + q) * 0.5, (q - p) * 0.5, flat(DOWN) * 0.02, 0.045, Mat::Paint, paint([0.12, 0.12, 0.13]));
            }
        }
    }
    // cables along the roof, on small feet
    for (e, s0, s1) in [(-2.6, -20.0, 18.0), (3.4, -16.0, 8.0)] {
        let y = |e: f32| 15.9 + 0.14 - if e < 0.55 { (0.55 - e) * 0.153 } else { (e - 0.55) * 0.161 };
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
    prism(b, &body, (3.2, 14.0), (Mat::Front, [0.86, 0.85, 0.81], 3.2, TALL), WHITE_ROOF);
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
        put(b, s, o, -0.6, half, deep, 0.6 + h, BRICK);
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
    let wood = [0.56, 0.47, 0.37];
    for i in 0..2 {
        for k in 0..5 {
            let p = v(108.4, 60.6) + OUT * (k as f32 * 2.7 + 0.6) + DOWN * (i as f32 * 4.9 - 1.6);
            let q = on(p);
            boxed(b, q + Vec3::Y * 0.70, DOWN * 1.8, 0.36, 0.06, wood);
            for e in [-0.72, 0.72] {
                boxed(b, q + flat(OUT) * e + Vec3::Y * 0.41, DOWN * 1.8, 0.14, 0.05, wood);
            }
            for e in [-1.3, 1.3] {
                boxed(b, q + flat(DOWN) * e - Vec3::Y * 0.2, OUT * 0.70, 0.04, 0.62, [0.36, 0.36, 0.36]);
                boxed(b, q + flat(DOWN) * e - Vec3::Y * 0.2, OUT * 0.04, 0.04, 0.90, [0.36, 0.36, 0.36]);
            }
        }
    }
    // tubs with shrubs before the square of earth
    for k in 0..9 {
        let p = on(v(114.6, 21.6).lerp(v(105.6, 40.6), k as f32 / 8.0));
        let h = 0.35 + 0.35 * hash3(k, 2, 6);
        b.round(p - Vec3::Y * 0.2, &[(0.0, 0.36), (0.75, 0.46), (0.75, 0.38), (0.70, 0.30)], 9, Mat::Paint, vec2(pack([0.62, 0.59, 0.54]), 0.0));
        b.round(p + Vec3::Y * 0.5, &[(0.0, 0.18), (h * 0.6, 0.36), (h, 0.06)], 6, Mat::Paint, vec2(pack([0.20, 0.28, 0.12]), 0.0));
    }
}
