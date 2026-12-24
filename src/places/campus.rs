//! A college: low houses around a lawn, halls in steps, a football field
//! with a track, and baseball. Modelled on a real campus from open data, see
//! docs/PLACES.md. x points east, z south, in metres.
#[path = "campus/halls.rs"]
mod halls;
#[path = "campus/street.rs"]
mod street;

use super::*;

/// middle of the football field and the way to its north end zone
const FIELD: Vec2 = vec2(-41.0, -83.7);
const NORTH: Vec2 = vec2(0.4617, -0.8870);
const EAST: Vec2 = vec2(0.8870, 0.4617);

pub const COURSE: &[(f32, f32, f32, u8)] = &[
    // up the field and over the goal
    (-31.5, 13.5, -102.0, 0),
    (-13.0, 20.5, -138.0, 0),
    (6.0, 19.5, -168.0, 0),
    // over the last hall and along the roof of the front building,
    // well inside of the power line on the boulevard
    (41.0, 17.5, -172.0, 0),
    (78.0, 19.5, -160.0, 0),
    (114.0, 20.5, -139.0, 4),
    (150.0, 20.5, -124.5, 0),
    (184.0, 20.0, -110.0, 0),
    // around the corner and down the lane behind the low houses
    (208.0, 19.0, -92.0, 0),
    (213.0, 18.0, -70.0, 0),
    (203.0, 15.0, -42.0, 0),
    (185.0, 12.5, -4.0, 0),
    (167.0, 15.5, 30.0, 0),
    (138.0, 12.5, 49.0, 0),
    (106.0, 10.5, 36.0, 0),
    // up the lawn, over the halls
    (102.0, 11.0, -2.0, 4),
    (113.0, 11.5, -42.0, 0),
    (107.0, 15.5, -75.0, 0),
    (74.0, 19.0, -92.0, 0),
    (38.0, 17.0, -84.0, 0),
    // down the drive beside the track
    (12.0, 14.0, -58.0, 0),
    (-14.0, 13.0, -28.0, 0),
    (-39.0, 15.0, 6.0, 0),
    (-37.0, 13.5, 41.0, 0),
    (-4.0, 10.0, 64.0, 0),
    // the narrow way behind the long hall
    (32.0, 7.5, 85.0, 4),
    (66.0, 9.0, 102.0, 4),
    // around the baseball outfield
    (90.0, 18.0, 126.0, 0),
    (62.0, 12.0, 160.0, 0),
    (8.0, 9.5, 158.0, 0),
    (-46.0, 21.0, 112.0, 0),
    // home onto the turf
    (-72.0, 14.0, -26.0, 5),
];

/// Level, open ground for games: centre, way of the long side, half length
/// and half width, height. Nothing stands inside. Listed in docs/PLACES.md.
#[allow(dead_code)]
pub const AREAS: [(&str, Vec2, Vec2, f32, f32, f32); 5] = [
    ("turf", FIELD, NORTH, 54.0, 26.0, 9.2),
    ("car park", vec2(6.0, -199.5), vec2(0.888, 0.459), 28.0, 12.0, 11.3),
    ("infield", vec2(-36.0, 97.0), vec2(0.255, 0.967), 17.0, 17.0, 6.1),
    ("outfield", vec2(-32.0, 134.0), EAST, 32.0, 24.0, 5.7),
    ("lawn", vec2(113.0, -46.0), NORTH, 30.0, 14.0, 8.6),
];

const BRICK: [f32; 3] = [0.64, 0.30, 0.20];
const CREAM: [f32; 3] = [0.88, 0.79, 0.59];
const PLASTER: [f32; 3] = [0.84, 0.62, 0.53];
/// the halls
const SAND: [f32; 3] = [0.83, 0.76, 0.60];
const WHITE_ROOF: [f32; 3] = [0.84, 0.85, 0.85];
const WHITE: [f32; 3] = [0.88, 0.89, 0.88];
const SLATE: [f32; 3] = [0.20, 0.25, 0.29];

/// What the houses are called: middle, top and width on
/// the sheet of signs.
const LABELS: [(f32, f32, f32); 18] = [
    // DEPT. OF EECS
    (256.0, 256.0, 425.0),
    // DEPT. OF MEDIA ARTS
    (768.0, 256.0, 311.0),
    // DEPT. OF MATERIALS ENGINEERING
    (256.0, 320.0, 512.0),
    // DEPT. OF DIGITAL DESIGN
    (768.0, 320.0, 398.0),
    // DEPT. OF ARCHITECTURE
    (256.0, 512.0, 373.0),
    // ADMINISTRATION
    (768.0, 512.0, 493.0),
    // DEPT. OF BIOMEDICAL TECHNOLOGY
    (256.0, 576.0, 512.0),
    // STUDENT UNION
    (768.0, 576.0, 466.0),
    // BUILDING 400
    (256.0, 640.0, 402.0),
    // BUILDING 500
    (768.0, 640.0, 402.0),
    // BUILDING 600
    (256.0, 704.0, 402.0),
    // LIBRARY
    (768.0, 704.0, 258.0),
    // TECH HALL
    (256.0, 768.0, 321.0),
    // GYMNASIUM
    (768.0, 768.0, 360.0),
    // CHAPEL
    (256.0, 832.0, 238.0),
    // MAINTENANCE
    (768.0, 832.0, 415.0),
    // LECTURE HALLS
    (256.0, 896.0, 451.0),
    // BAND
    (768.0, 896.0, 182.0),
];

const fn v(x: f32, z: f32) -> Vec2 {
    vec2(x, z)
}

// ---- the painted ground ----

/// What lies on the ground of the campus, half a metre to the dot: asphalt,
/// concrete, bare dirt and lawn.
struct Canvas {
    px: Vec<[u8; 4]>,
}

const DOTS: usize = 1024;
const REACH: f32 = 256.0;
const ASPHALT: usize = 0;
const CONCRETE: usize = 1;
const DIRT: usize = 2;
const LAWN: usize = 3;

impl Canvas {
    fn at(&self, x: f32, z: f32) -> Option<[f32; 4]> {
        let (i, j) = ((x + REACH) * 2.0, (z + REACH) * 2.0);
        let ok = |k: f32| (0.0..DOTS as f32).contains(&k);
        (ok(i) && ok(j)).then(|| self.px[j as usize * DOTS + i as usize].map(|b| b as f32 / 255.0))
    }

    fn fill(&mut self, p: &[Vec2], what: usize) {
        let mut c = [0; 4];
        c[what] = 255;
        let dot = |k: f32| ((k + REACH) * 2.0 - 0.5).ceil().clamp(0.0, DOTS as f32) as usize;
        let (lo, hi) = p.iter().fold((f32::MAX, f32::MIN), |a, q| (a.0.min(q.y), a.1.max(q.y)));
        for j in dot(lo)..dot(hi) {
            let z = (j as f32 + 0.5) * 0.5 - REACH;
            let mut x: Vec<f32> = (0..p.len())
                .filter_map(|k| {
                    let (a, b) = (p[k], p[(k + 1) % p.len()]);
                    ((a.y > z) != (b.y > z)).then(|| a.x + (b.x - a.x) * (z - a.y) / (b.y - a.y))
                })
                .collect();
            x.sort_by(f32::total_cmp);
            for s in x.chunks_exact(2) {
                self.px[j * DOTS..][dot(s[0])..dot(s[1]).max(dot(s[0]))].fill(c);
            }
        }
    }

    fn disc(&mut self, c: Vec2, r: f32, what: usize) {
        self.fill(&(0..24).map(|k| c + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 24.0) * r).collect::<Vec<_>>(), what);
    }

    fn band(&mut self, line: &[Vec2], width: f32, what: usize) {
        for w in line.windows(2) {
            let d = (w[1] - w[0]).normalize_or_zero();
            let s = vec2(-d.y, d.x) * width * 0.5;
            self.fill(&[w[0] - s, w[1] - s, w[1] + s, w[0] + s], what);
        }
        for q in line.iter().skip(1).take(line.len().saturating_sub(2)) {
            self.disc(*q, width * 0.5, what);
        }
    }

    /// Softer edges, so the picture doesn't show its dots.
    fn soften(&mut self) {
        let was = self.px.clone();
        for j in 1..DOTS - 1 {
            for i in 1..DOTS - 1 {
                let k = j * DOTS + i;
                if was[k] == was[k + 1] && was[k] == was[k - 1] && was[k] == was[k + DOTS] && was[k] == was[k - DOTS] {
                    continue;
                }
                self.px[k] = std::array::from_fn(|c| {
                    let g = |q: usize| was[q][c] as u32;
                    ((g(k) * 4 + (g(k - 1) + g(k + 1) + g(k - DOTS) + g(k + DOTS)) * 2 + g(k - DOTS - 1) + g(k - DOTS + 1) + g(k + DOTS - 1) + g(k + DOTS + 1)) / 16) as u8
                });
            }
        }
    }
}

/// home plate and the way over the mound, for both diamonds
const DIAMONDS: [(Vec2, Vec2, f32); 2] = [(v(-47.5, 69.5), v(0.27, 0.963), 27.4), (v(91.5, 141.0), v(-0.94, 0.33), 25.0)];

fn painted(streets: &[Street]) -> Canvas {
    let mut c = Canvas { px: vec![[0; 4]; DOTS * DOTS] };
    // pavements, then the streets themselves
    for s in streets.iter().filter(|s| s.kind < 2) {
        c.band(&s.p, s.w + if s.kind == 1 { 6.0 } else { 3.6 }, CONCRETE);
    }
    for s in streets {
        // between the two directions there is only paint
        c.band(&s.p, s.w + if s.kind == 1 && s.oneway { 3.5 } else { 0.0 }, ASPHALT);
    }
    let mut on = |what: usize, p: &[Vec2]| c.fill(p, what);
    // lawns
    on(LAWN, &[v(110.0, -104.0), v(142.0, -96.0), v(163.0, -79.0), v(119.5, 17.0), v(73.5, -2.5), v(64.0, -24.0), v(88.0, -70.0)]);
    on(LAWN, &[v(135.0, -117.0), v(178.0, -105.0), v(175.0, -82.0), v(142.0, -96.0), v(112.0, -104.0)]);
    on(LAWN, &[v(-56.0, -204.0), v(46.0, -160.0), v(19.0, -104.0), v(-12.0, -44.0), v(-45.0, 6.0), v(-105.0, -10.0), v(-120.0, -80.0)]);
    on(LAWN, &[v(-14.0, -16.0), v(5.0, 3.0), v(14.0, 18.0), v(24.0, 27.0), v(16.0, 40.0), v(-30.0, 24.0), v(-42.0, 15.0), v(-25.0, -4.0)]);
    on(LAWN, &[v(-52.0, 62.0), v(36.0, 101.0), v(105.0, 133.0), v(105.0, 150.0), v(62.0, 190.0), v(-30.0, 189.0), v(-60.0, 176.0), v(-94.0, 150.0), v(-70.0, 100.0)]);
    on(LAWN, &[v(116.0, -168.0), v(156.0, -148.0), v(202.0, -128.0), v(200.0, -117.0), v(156.0, -130.0)]);
    // the car parks of the college and its neighbour, drives, courts
    on(ASPHALT, &[v(-37.0, -243.0), v(62.0, -194.0), v(50.0, -161.0), v(-53.0, -208.0)]);
    on(ASPHALT, &[v(63.0, -192.0), v(75.0, -188.0), v(120.0, -168.0), v(158.0, -147.0), v(150.0, -138.0), v(125.0, -141.0), v(100.0, -146.0), v(90.0, -166.0), v(64.0, -157.0), v(51.0, -162.0)]);
    on(ASPHALT, &[v(46.0, -160.0), v(63.0, -157.0), v(69.0, -137.0), v(54.0, -126.0), v(60.0, -110.0), v(41.0, -100.0), v(45.0, -89.0), v(25.0, -79.0), v(12.0, -54.0), v(-6.0, -38.0), v(-12.0, -29.0), v(-24.0, -26.0), v(-12.0, -48.0), v(20.0, -107.0)]);
    on(ASPHALT, &[v(-24.0, -28.0), v(-12.0, -29.0), v(-18.0, -20.0), v(-34.0, 3.0), v(-46.0, 11.0), v(-58.0, 22.0), v(-66.0, 16.0), v(-50.0, 5.0), v(-37.0, -4.0)]);
    on(ASPHALT, &[v(-140.0, -20.0), v(-125.0, -17.0), v(-75.0, 12.0), v(-62.0, 19.0), v(-66.0, 38.0), v(-68.0, 44.0), v(-100.0, 112.0), v(-108.0, 128.0), v(-135.0, 110.0), v(-150.0, 20.0)]);
    on(ASPHALT, &[v(-62.0, 18.0), v(-42.0, 30.0), v(-5.0, 50.0), v(8.0, 68.0), v(22.0, 77.0), v(38.0, 82.0), v(66.0, 98.0), v(74.0, 103.0), v(100.0, 117.0), v(112.0, 124.0), v(106.0, 140.0), v(99.0, 126.0), v(62.0, 104.0), v(36.0, 92.0), v(14.0, 78.0), v(2.0, 72.0), v(-46.0, 48.0), v(-56.0, 34.0)]);
    on(ASPHALT, &[v(-100.0, -140.0), v(-62.0, -204.0), v(-46.0, -243.0), v(-70.0, -254.0), v(-118.0, -160.0), v(-112.0, -138.0)]);
    on(CONCRETE, &[v(104.0, -125.0), v(114.0, -107.0), v(62.0, -23.0), v(76.0, -12.0), v(68.0, 16.0), v(56.0, 34.0), v(36.0, 30.0), v(14.0, 18.0), v(36.0, 8.0), v(52.0, -18.0), v(45.0, -35.0), v(66.0, -44.0), v(58.0, -61.0), v(79.0, -70.0), v(72.0, -87.0), v(92.0, -96.0), v(85.0, -113.0)]);
    on(ASPHALT, &[v(73.0, -4.0), v(118.0, 15.0), v(104.0, 47.0), v(99.0, 55.0), v(88.0, 78.0), v(79.0, 99.0), v(70.0, 100.0), v(82.0, 74.0), v(88.0, 58.0), v(77.0, 50.0), v(73.0, 46.0), v(62.0, 37.0), v(55.0, 34.0), v(62.0, 14.0)]);
    on(LAWN, &[v(118.0, 14.5), v(148.0, 37.0), v(138.0, 60.0), v(103.6, 46.0)]);
    on(CONCRETE, &[v(100.0, 53.0), v(105.0, 47.0), v(138.0, 60.0), v(150.0, 66.0), v(144.0, 76.0), v(128.0, 66.0), v(120.0, 80.0), v(91.0, 65.0)]);
    on(ASPHALT, &[v(147.0, 38.0), v(163.0, 42.0), v(152.0, 65.0), v(138.0, 60.0)]);
    on(ASPHALT, &[v(121.0, 82.0), v(136.0, 90.0), v(146.0, 78.0), v(128.0, 122.0), v(101.0, 117.0)]);
    on(ASPHALT, &[v(199.0, -114.0), v(206.0, -108.0), v(232.0, -96.0), v(219.0, -72.0), v(196.0, -78.0), v(190.0, -88.0)]);
    on(CONCRETE, &[v(-70.0, 62.0), v(-57.0, 53.0), v(-44.0, 53.0), v(-24.0, 63.0), v(-27.0, 69.0), v(-46.0, 59.0), v(-55.0, 62.0), v(-70.0, 92.0), v(-78.0, 88.0)]);
    // the lane behind the low houses, walks, the drive to the south
    c.band(&[v(216.0, -76.0), v(213.0, -52.0), v(195.0, -15.0), v(183.0, 9.0), v(166.0, 43.0), v(147.0, 80.0), v(126.0, 120.0), v(108.0, 128.0)], 7.5, ASPHALT);
    c.band(&[v(-68.0, 46.0), v(-103.0, 128.0), v(-126.0, 168.0)], 7.0, ASPHALT);
    c.band(&[v(114.0, -112.0), v(141.0, -96.0), v(166.0, -77.0), v(192.0, -68.0)], 2.6, CONCRETE);
    c.band(&[v(160.6, -71.0), v(119.8, 9.6)], 4.8, CONCRETE);
    for (p, r) in [(v(126.0, 30.0), 3.2), (v(134.5, 41.0), 3.8), (v(121.5, 40.0), 1.8)] {
        c.disc(p, r, DIRT);
    }
    // bare earth under the big trees at the other side of the lawn
    for t in ROW {
        c.disc(t + v(0.8, 0.3), 2.3, DIRT);
    }
    c.fill(&[v(-119.0, -63.5), v(-100.0, -62.0), v(-96.0, -54.0), v(-103.0, -42.0), v(-124.0, -51.0)], CONCRETE);
    // under the open way at the front building, and beside the courts
    c.band(&[v(108.4, -143.5), v(105.6, -127.0), v(107.0, -122.0)], 4.6, CONCRETE);
    c.band(&[v(74.4, -6.2), v(68.0, 5.4), v(61.8, 16.0)], 1.9, CONCRETE);
    c.band(&[v(162.0, -146.0), v(148.0, -134.0)], 5.0, CONCRETE);
    // strips and islands of the car parks
    c.band(&[v(-52.0, -206.0), v(47.0, -157.8)], 3.0, CONCRETE);
    c.band(&[v(-20.0, -236.6), v(59.5, -194.8)], 2.8, LAWN);
    c.band(&[v(-23.0, -229.0), v(-20.8, -234.0)], 2.6, LAWN);
    c.band(&[v(-36.0, -240.0), v(-32.6, -235.4)], 5.0, DIRT);
    c.band(&[v(50.2, -165.6), v(60.2, -184.6)], 2.4, LAWN);
    c.fill(&[v(60.0, -188.0), v(62.0, -192.6), v(67.4, -190.2), v(67.2, -180.6), v(60.2, -183.8)], LAWN);
    c.band(&[v(55.0, -169.8), v(61.4, -166.6)], 1.2, LAWN);
    c.fill(&[v(46.0, -161.0), v(55.0, -157.0), v(51.5, -150.0), v(43.0, -155.0)], LAWN);
    c.band(&[v(-69.0, 46.5), v(-85.6, 73.5)], 1.7, DIRT);
    c.band(&[v(-91.6, 83.5), v(-108.6, 116.5)], 1.7, DIRT);
    c.band(&[v(-46.5, 48.6), v(0.0, 70.8)], 2.4, CONCRETE);
    c.band(&[v(-40.0, 54.6), v(-27.0, 61.0)], 2.0, LAWN);
    c.band(&[v(-23.0, 63.0), v(-8.0, 70.6)], 2.4, LAWN);
    c.fill(&[v(1.0, 70.0), v(12.0, 73.0), v(20.0, 82.0), v(18.0, 84.0)], LAWN);
    // before the chapel, and the yard at the halls
    c.fill(&[v(78.5, 56.5), v(82.0, 53.5), v(88.5, 57.0), v(81.5, 72.0), v(71.5, 68.5)], LAWN);
    c.band(&[v(84.0, 52.5), v(74.0, 71.5)], 1.6, CONCRETE);
    c.fill(&[v(13.4, -59.6), v(17.2, -68.5), v(21.0, -76.8), v(25.6, -78.6), v(32.0, -63.0), v(19.0, -58.0)], CONCRETE);
    // where the drive meets the street in the south
    c.disc(v(-131.0, 176.0), 6.0, ASPHALT);
    // a run-up beside the track, and the strip along the outfield fence
    c.band(&[v(-35.0, -183.0), v(-50.0, -152.0), v(-72.0, -112.0)], 5.0, DIRT);
    c.band(&[v(-40.0, 62.0), v(33.0, 97.0), v(13.0, 150.0), v(3.0, 165.0), v(-10.0, 174.0), v(-27.0, 177.0), v(-46.0, 172.0), v(-70.0, 160.0), v(-94.0, 147.0), v(-66.0, 88.0)], 3.6, DIRT);
    for (home, to, base) in DIAMONDS {
        let side = vec2(-to.y, to.x);
        let g = |a: f32, b: f32| home + to * a * base + side * b * base;
        // first, second and third base are the corners of a square
        let k = std::f32::consts::FRAC_1_SQRT_2;
        let skin: Vec<Vec2> = (0..=16).map(|q| home + to * 18.4 + Vec2::from_angle(to.to_angle() + (q as f32 / 8.0 - 1.0) * 1.62) * 28.0).collect();
        let mut p = vec![g(0.62, -0.78), g(0.5 * k, -0.56 * k)];
        p.extend([g(0.5 * k, 0.56 * k), g(0.62, 0.78)]);
        p.extend(skin.into_iter().rev());
        c.fill(&p, DIRT);
        for s in [-1.0, 1.0] {
            c.band(&[home, g(k, k * s)], 2.4, DIRT);
        }
        c.disc(home, 4.2, DIRT);
        c.fill(&[g(0.13, 0.0), g(k, 0.86 * k), g(1.27, 0.0), g(k, -0.86 * k)], LAWN);
        c.disc(home + to * 18.0, 2.8, DIRT);
    }
    c.soften();
    c
}

// ---- walls and roofs ----

/// Corner list turned so that it faces the sky.
fn ring(mut p: Vec<Vec2>) -> Vec<Vec2> {
    let turn: f32 = (0..p.len()).map(|k| p[k].perp_dot(p[(k + 1) % p.len()])).sum();
    if turn > 0.0 {
        p.reverse();
    }
    p
}

/// Every edge moved inwards by `d`.
fn inset(p: &[Vec2], d: f32) -> Vec<Vec2> {
    let n = p.len();
    (0..n)
        .map(|k| {
            let (a, b, c) = (p[(k + n - 1) % n], p[k], p[(k + 1) % n]);
            let (u, w) = ((b - a).normalize_or(Vec2::X), (c - b).normalize_or(Vec2::X));
            let (m, o) = (vec2(u.y, -u.x), vec2(w.y, -w.x));
            let s = m + o;
            b + s * (2.0 * d / s.length_squared().max(0.5))
        })
        .collect()
}

/// Ear clipping.
fn triangles(p: &[Vec2]) -> Vec<[usize; 3]> {
    let mut left: Vec<usize> = (0..p.len()).collect();
    let mut out = Vec::new();
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n).find(|&k| {
            let t = [left[(k + n - 1) % n], left[k], left[(k + 1) % n]];
            let [a, b, c] = t.map(|i| p[i]);
            let turn = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);
            turn(a, b, c) < 0.0 && !left.iter().any(|&i| !t.contains(&i) && turn(a, b, p[i]) <= 0.0 && turn(b, c, p[i]) <= 0.0 && turn(c, a, p[i]) <= 0.0)
        });
        let k = ear.unwrap_or(0);
        out.push([left[(k + n - 1) % n], left[k], left[(k + 1) % n]]);
        left.remove(k);
    }
    out.push([left[0], left[1], left[2]]);
    out
}

/// A closed body on an outline that `ring` turned. Walls get their colour in
/// uv.x and the height above `foot` in uv.y, `style` hundreds added.
fn prism(b: &mut Build, p: &[Vec2], (lo, hi): (f32, f32), wall: (Mat, [f32; 3], f32, f32), top: [f32; 3]) {
    if p.len() < 3 {
        return;
    }
    let (m, c, foot, kind) = wall;
    let k = pack(c);
    let at = |q: Vec2, y: f32| Vec3::new(q.x, y, q.y);
    for i in 0..p.len() {
        let (q, r) = (p[i], p[(i + 1) % p.len()]);
        // some houses have another face towards the yard or the lawn
        let n = (r - q).perp().normalize_or_zero();
        let style = match kind {
            STEPS if n.x > 0.5 || n.y > 0.5 => SMOOTH,
            LONG if n.x > 0.5 => GLASS,
            HIGH if n.x < -0.5 => BAYS,
            HIGH if n.y < -0.5 => SMOOTH,
            BLOCK if n.x.abs() > 0.5 => BASED,
            _ => kind,
        };
        let uv = |y: f32| vec2(k, if m == Mat::Paint { 0.0 } else { (y - foot).max(-0.5) + style });
        b.quad([at(q, lo), at(r, lo), at(r, hi), at(q, hi)], [uv(lo), uv(lo), uv(hi), uv(hi)], m);
    }
    let roof = [vec2(pack(top), 0.0); 3];
    for t in triangles(p) {
        let [x, y, z] = t.map(|i| p[i]);
        b.tri([at(x, hi), at(y, hi), at(z, hi)], roof, Mat::Paint);
        b.tri([at(x, lo), at(z, lo), at(y, lo)], roof, Mat::Paint);
    }
}

/// Styles of a wall, see `Mat::Front`.
const GLASS: f32 = 0.0;
const STEPS: f32 = 100.0;
const PLAIN: f32 = 200.0;
const OFFICE: f32 = 300.0;
const HIGH: f32 = 400.0;
const SCREEN: f32 = 500.0;
const BARE: f32 = 600.0;
/// smooth plaster; on halls in steps, only towards the yard
const SMOOTH: f32 = 700.0;
const LONG: f32 = 800.0;
const TALL: f32 = 900.0;
/// tall dark bays, plaster over a foot of brick, long cream walls
const BAYS: f32 = 1000.0;
const BASED: f32 = 1100.0;
const BLOCK: f32 = 1200.0;

/// Walls under a flat roof that hangs over them.
struct Hall {
    foot: f32,
    eave: f32,
    slab: f32,
    over: f32,
    wall: [f32; 3],
    style: f32,
    roof: [f32; 3],
}

impl Hall {
    fn build(&self, b: &mut Build, outline: &[Vec2]) {
        let p = ring(outline.to_vec());
        prism(b, &inset(&p, self.over), (self.foot - 1.2, self.eave), (Mat::Front, self.wall, self.foot, self.style), self.roof);
        let edge = if self.style == LONG { [0.25, 0.19, 0.16] } else if self.over > 0.05 { [0.90, 0.88, 0.82] } else { self.wall };
        prism(b, &p, (self.eave, self.eave + self.slab), (Mat::Paint, edge, 0.0, 0.0), self.roof);
    }
}

fn paint(c: [f32; 3]) -> Option<Vec2> {
    Some(vec2(pack(c), 0.0))
}

fn flat(d: Vec2) -> Vec3 {
    Vec3::new(d.x, 0.0, d.y)
}

/// A box: middle of the foot, half axes on the ground, height.
fn boxed(b: &mut Build, c: Vec3, u: Vec2, w: f32, h: f32, col: [f32; 3]) {
    let side = vec2(-u.y, u.x).normalize_or_zero() * w;
    b.block(c, flat(u), flat(side), h, Mat::Paint, paint(col));
}

fn post(b: &mut Build, at: Vec3, r: f32, h: f32, col: [f32; 3]) {
    boxed(b, at - Vec3::Y * 0.4, vec2(r, 0.0), r, h + 0.4, col);
}

/// Chain link or netting between posts. It is 6 cm thick, so that nothing
/// gets behind it.
fn fence(b: &mut Build, line: &[Vec2], ground: &dyn Fn(f32, f32) -> f32, h: f32, dark: bool) {
    let tint = if dark { 1000.0 } else { 0.0 };
    let col = if dark { [0.10, 0.10, 0.11] } else { [0.52, 0.54, 0.55] };
    let mut run = 0.0;
    for w in line.windows(2) {
        let len = w[0].distance(w[1]);
        let n = (len / if h > 4.0 { 5.0 } else { 3.2 }).ceil().max(1.0);
        let side = flat(vec2(-(w[1] - w[0]).y, (w[1] - w[0]).x) / len) * 0.03;
        for k in 0..n as usize {
            let (p, q) = (w[0].lerp(w[1], k as f32 / n), w[0].lerp(w[1], (k + 1) as f32 / n));
            let (a, c) = (Vec3::new(p.x, ground(p.x, p.y), p.y), Vec3::new(q.x, ground(q.x, q.y), q.y));
            let (s, t) = (run, run + len / n);
            run = t;
            post(b, a, 0.04, h, col);
            let up = Vec3::Y * h;
            // down into the hollows between two posts
            let dip = (1..6).map(|i| i as f32 / 6.0).map(|f| mix(a.y, c.y, f) - ground(mix(p.x, q.x, f), mix(p.y, q.y, f))).fold(0.0, f32::max);
            let lo = tint - 0.2 - dip;
            let hi = tint + h;
            let down = Vec3::Y * (0.2 + dip);
            for (e, f, x, y) in [(a + side, c + side, s, t), (c - side, a - side, t, s)] {
                b.net([e - down, f - down, f + up, e + up], [vec2(x, lo), vec2(y, lo), vec2(y, hi), vec2(x, hi)]);
            }
            let k = [vec2(s, hi); 4];
            b.net([a + side + up, c + side + up, c - side + up, a - side + up], k);
            b.net([a - side - down, c - side - down, c + side - down, a + side - down], k);
            // rail along the top
            if h < 4.0 {
                let mid = (a + c) * 0.5 + up;
                let d = (c - a) * 0.5;
                b.block(mid, d, side, 0.05, Mat::Paint, paint(col));
            }
        }
        let end = w[1];
        post(b, Vec3::new(end.x, ground(end.x, end.y), end.y), 0.04, h, col);
    }
}

const CARS: [[f32; 3]; 9] = [[0.86, 0.87, 0.88], [0.86, 0.87, 0.88], [0.55, 0.57, 0.60], [0.10, 0.10, 0.12], [0.10, 0.10, 0.12], [0.30, 0.31, 0.34], [0.45, 0.07, 0.07], [0.09, 0.17, 0.36], [0.62, 0.56, 0.46]];

/// A car on its wheels: it leans the way the ground under it does.
fn car(b: &mut Build, at: Vec2, d: Vec2, seed: i32, ground: &dyn Fn(f32, f32) -> f32) {
    let r = |s: i32| hash3(seed, s, 77);
    let col = CARS[(r(1) * 8.99) as usize];
    let (tall, len) = if r(2) < 0.4 { (1.25, 1.04) } else { (1.0, 1.0) };
    let d = d.normalize_or(Vec2::X);
    let s = vec2(-d.y, d.x);
    let gloss = Some(vec2(pack(col), 0.55));
    // where the four wheels stand
    let y = |a: f32, e: f32| ground(at.x + d.x * a + s.x * e, at.y + d.y * a + s.y * e);
    let (l, t) = (2.25 * len * 0.62, 0.81);
    let feet = [y(l, t), y(l, -t), y(-l, t), y(-l, -t)];
    let c = Vec3::new(at.x, feet.iter().sum::<f32>() * 0.25, at.y);
    let (u, w) = (flat(d) + Vec3::Y * (feet[0] + feet[1] - feet[2] - feet[3]) / (4.0 * l), flat(s) + Vec3::Y * (feet[0] + feet[2] - feet[1] - feet[3]) / (4.0 * t));
    let (ahead, aside) = (u, w);
    let (u, w) = (u * 2.25 * len, w * 0.90);
    let up = |y: f32| c + Vec3::Y * y;
    b.taper(up(0.26), u, w, u * 0.985, w * 0.97, 0.36, Mat::Paint, gloss);
    b.taper(up(0.62), u * 0.985, w * 0.97, u * 0.95, w * 0.90, 0.26 * tall, Mat::Paint, gloss);
    let back = ahead * -0.28;
    b.taper(up(0.86 * tall) + back, u * 0.66, w * 0.86, u * 0.44, w * 0.70, 0.54 * tall, Mat::Paint, Some(vec2(pack([0.07, 0.08, 0.10]), 0.9)));
    b.taper(up(1.40 * tall) + back, u * 0.45, w * 0.72, u * 0.40, w * 0.66, 0.05, Mat::Paint, gloss);
    for (x, z) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        b.block(c + u * 0.62 * x + w * 0.90 * z - Vec3::Y * 0.05, ahead * 0.32, aside * 0.11, 0.66, Mat::Paint, paint([0.05, 0.05, 0.05]));
    }
}

/// A flat strip on the ground: paint on asphalt.
fn stripe(b: &mut Build, p: Vec2, q: Vec2, w: f32, y: &dyn Fn(f32, f32) -> f32, col: [f32; 3]) {
    let n = (p.distance(q) / 4.0).ceil().max(1.0) as usize;
    let d = (q - p).normalize_or_zero();
    let s = vec2(-d.y, d.x) * w * 0.5;
    let at = |v: Vec2| Vec3::new(v.x, y(v.x, v.y), v.y);
    let uv = [vec2(pack(col), 0.0); 4];
    for k in 0..n {
        let (a, c) = (p.lerp(q, k as f32 / n as f32), p.lerp(q, (k + 1) as f32 / n as f32));
        b.decal([at(a - s), at(a + s), at(c + s), at(c - s)], uv, Mat::Paint);
    }
}

const LINE: [f32; 3] = [0.80, 0.80, 0.78];

/// Parking bays: marks beside a line, `n` of them, `depth` long; returns the
/// middle of every bay and which way a car stands in it.
fn bays(b: &mut Build, from: Vec2, dir: Vec2, n: usize, depth: f32, y: &dyn Fn(f32, f32) -> f32) -> Vec<(Vec2, Vec2)> {
    let s = vec2(-dir.y, dir.x);
    for k in 0..=n {
        let p = from + dir * (k as f32 * 2.7);
        stripe(b, p, p + s * depth, 0.11, y, LINE);
    }
    (0..n).map(|k| (from + dir * ((k as f32 + 0.5) * 2.7) + s * depth * 0.5, s)).collect()
}

/// Picture from the sheet of signs; corners as for `quad`, box in its dots.
fn sign(b: &mut Build, p: [Vec3; 4], (x0, y0, x1, y1): (f32, f32, f32, f32), decal: bool) {
    let uv = [(x0, y1), (x1, y1), (x1, y0), (x0, y0)].map(|(x, y)| vec2(x / 1024.0, y / 1024.0));
    if decal {
        b.decal(p, uv, Mat::Sign);
    } else {
        b.quad(p, uv, Mat::Sign);
    }
}

/// Roofs of the houses around; which one, the aerial photograph says where it
/// reaches.
const ROOFS: [[f32; 3]; 7] = [[0.42, 0.35, 0.29], [0.36, 0.33, 0.31], [0.50, 0.42, 0.34], [0.58, 0.33, 0.23], [0.47, 0.42, 0.37], [0.60, 0.56, 0.50], [0.80, 0.79, 0.76]];

/// Trees with leaves or blossom of their own colour, as in the photographs:
/// middle, reach, colour. Jacarandas in purple, then two reds and yellows.
const BLOOM: [(Vec2, f32, [f32; 3]); 10] = [
    (v(160.5, -132.0), 5.5, PURPLE),
    (v(173.0, -125.5), 5.5, PURPLE),
    (v(186.0, -119.5), 4.5, PURPLE),
    (v(-171.0, 37.0), 4.0, PURPLE),
    (v(156.5, -41.5), 2.0, [0.56, 0.21, 0.08]),
    (v(177.5, -77.5), 1.5, [0.60, 0.24, 0.07]),
    (v(173.5, -79.5), 1.5, [0.56, 0.38, 0.08]),
    (v(169.5, -70.5), 2.5, [0.46, 0.40, 0.12]),
    (v(75.5, 59.5), 3.0, [0.52, 0.42, 0.12]),
    (v(84.5, 60.5), 2.0, [0.56, 0.42, 0.11]),
];
const PURPLE: [f32; 3] = [0.47, 0.38, 0.62];

/// The row of big trees along the lawn, and the cypresses at the big hall.
const ROW: [Vec2; 6] = [v(74.0, -26.4), v(83.5, -39.5), v(90.5, -56.5), v(101.5, -71.5), v(105.5, -86.5), v(115.5, -102.5)];
const CYPRESS: [Vec2; 8] = [v(45.0, 47.6), v(43.1, 51.9), v(40.7, 55.6), v(38.4, 59.9), v(36.4, 64.4), v(35.0, 67.6), v(32.5, 72.5), v(30.4, 76.0)];

pub struct Street {
    w: f32,
    /// 0 residential, 1 main road, 2 freeway, 3 drive
    kind: usize,
    oneway: bool,
    p: Vec<Vec2>,
}

struct Campus {
    canvas: Arc<Canvas>,
    /// where no mower gets to, 0..255 for every metre: fences and trees
    wild: Vec<u8>,
    paint: Paint,
}

/// Distance to the oval of the track, from the middle of its lane.
fn oval(p: Vec2) -> f32 {
    let q = p - FIELD;
    let (x, y) = (q.dot(EAST), q.dot(NORTH));
    x.hypot((y.abs() - 48.0).max(0.0))
}

/// The football field: a nap of a finger's breadth, none on lines, numbers and
/// letters, so they stay sharp. Measures as in the shader.
fn nap(p: Vec2) -> Option<Turf> {
    let q = p - FIELD;
    let f = vec2(q.dot(EAST), q.dot(NORTH));
    let a = f.abs();
    let near = |v: f32, step: f32| ((v / step + 0.5).rem_euclid(1.0) - 0.5).abs() * step;
    let mut paint = (a.x - 24.45).abs() < 0.22 && a.y < 55.1 || (a.y - 54.8).abs() < 0.22 && a.x < 24.7;
    if a.x < 24.4 && a.y < 54.8 {
        let ten = near(f.y, 9.144);
        paint |= (a.y - 45.72).abs() < 0.2;
        paint |= if a.y > 45.72 { a.x < 16.0 && (a.y - 50.29).abs() < 3.3 } else { near(f.y, 4.572) < 0.16 || (a.x - 16.4).abs() < 1.2 && ten < 2.0 };
        paint |= ((a.x - 8.13).abs() < 0.45 || a.x > 23.6) && near(f.y, 0.9144) < 0.14;
    }
    // the white border, and the lines of other games in gold and blue
    paint |= (a.x > 24.2 || a.y > 54.6) && a.x < 26.55 && a.y < 57.0;
    paint |= ((a.x - 27.3).max(a.y - 50.0)).abs() < 0.14 || (a.x - 9.2).max(44.5 - a.y).abs() < 0.14 && a.y < 50.0 || (a.x - 18.0).max(36.0 - a.y).abs() < 0.14 && a.y < 54.9;
    // the red run-ups
    paint |= f.y < -64.8 && f.distance(vec2(0.0, -64.0)) < 15.8 || (f.y - 63.3).abs() < 0.85 && (-25.2..20.2).contains(&f.x) || (f.x - 28.7).abs() < 0.85 && (-43.2..42.4).contains(&f.y);
    paint |= (f.x - 28.9).abs() < 1.7 && (a.y - 48.0).abs() < 4.2;
    let color = if a.y > 45.72 && a.y < 54.86 && a.x < 24.4 {
        [0.05, 0.05, 0.055]
    } else if (f.y / 9.144).rem_euclid(1.0) < 0.5 {
        [0.10, 0.23, 0.09]
    } else {
        [0.13, 0.28, 0.11]
    };
    Some(Turf { cover: if paint { 0.0 } else { 1.0 }, blade: 0.016, uneven: 0.1, color })
}

impl Shape for Campus {
    fn solid(&self, r: &Relief, p: Vec3) -> f32 {
        r.at(p.x, p.z) - p.y
    }

    fn detailed(&self, _lo: Vec2, _hi: Vec2) -> bool {
        false
    }

    fn paint(&self, r: &Relief, x: f32, z: f32) -> [f32; 2] {
        if x.abs().max(z.abs()) > self.paint.half {
            // a city as far as the hills, then brush
            return [0.35 * smooth(60.0, 20.0, r.at(x, z)), 0.0];
        }
        self.paint.at(x, z)
    }

    fn green(&self, x: f32, z: f32) -> f32 {
        if oval(vec2(x, z)) < 42.0 {
            return 0.0;
        }
        match self.canvas.at(x, z) {
            // mown
            Some(c) if c[0] + c[1] + c[2] > 0.04 => 0.0,
            Some(c) => 0.12 * c[3],
            None => {
                let [g, a] = self.paint.at(x, z);
                0.5 * smooth(0.35, 0.8, g) * (1.0 - smooth(0.05, 0.3, a))
            }
        }
    }

    fn turf(&self, x: f32, z: f32) -> Option<Turf> {
        let p = vec2(x, z);
        let none = Some(Turf::default());
        let c = self.canvas.at(x, z)?;
        let o = oval(p);
        if o < 40.6 {
            return if o < 30.7 { nap(p) } else { none };
        }
        if c[ASPHALT] + c[CONCRETE] + c[DIRT] > 0.03 {
            return none;
        }
        // the same sums as in the shader
        let (big, mid) = (p * 0.0061 + 0.17, p * 0.043 + 0.3);
        let dry = nz(big, 0) * 0.35 + nz(mid, 2) * 0.45 + nz(p * 0.019, 1) * 0.30;
        let blend = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|k| mix(a[k], b[k], t));
        let long = self.wild[(z + REACH) as usize * 512 + (x + REACH) as usize] as f32 / 255.0;
        if c[LAWN] < 0.5 {
            let some = smooth(0.40, 0.58, nz(mid, 3) * 0.55 + nz(big, 2) * 0.45);
            let color = blend([0.24, 0.29, 0.11], [0.47, 0.41, 0.24], smooth(0.30, 0.62, dry));
            return Some(Turf { cover: (0.10 + 0.72 * some).max(0.75 * long), blade: 0.11 + 0.08 * some, uneven: 1.0, color });
        }
        let t = smooth(0.50, 0.98, dry);
        // worn through to the earth in places
        let bare = smooth(0.80, 0.86, nz(p * 0.027 + 0.6, 0));
        let color = blend(blend([0.225, 0.315, 0.095], [0.34, 0.355, 0.150], t), [0.42, 0.33, 0.20], bare);
        let outfield = z > 60.0 && x < 108.0;
        let (blade, cover, uneven) = if outfield { (0.035, 1.0 - 0.15 * t, 0.15) } else { (0.060, (1.0 - 0.25 * t) * (1.0 - 0.8 * bare), 0.25) };
        Some(Turf { cover: cover.max(long), blade: mix(blade, 0.13, long), uneven: mix(uneven, 1.0, long), color })
    }

    fn bloom(&self, x: f32, z: f32) -> Option<[f32; 3]> {
        BLOOM.iter().find(|b| b.0.distance(vec2(x, z)) < b.1).map(|b| b.2)
    }

    fn dust(&self, x: f32, z: f32) -> Option<f32> {
        let o = oval(vec2(x, z));
        if o < 40.0 {
            return Some(if o < 31.0 { 0.03 } else { 0.6 });
        }
        let c = self.canvas.at(x, z)?;
        Some(0.10 * (c[ASPHALT] + c[CONCRETE]) + 0.85 * c[DIRT] + 0.12 * c[LAWN] + 0.45 * (1.0 - c.iter().sum::<f32>()).max(0.0))
    }
}

pub fn plan() -> Plan {
    let mut relief = Relief::load(CAMPUS);
    relief.refine("CollegeCampus_near");
    let far = Relief::load("CollegeCampus_far");
    let j = read_json(CAMPUS);
    let half = 704.0;
    let streets: Vec<Street> = list(&j["streets"])
        .iter()
        .map(floats)
        .filter(|s| s.len() > 6)
        .map(|s| Street { w: s[0], kind: s[1] as usize, oneway: s[2] > 0.0, p: s[3..].chunks_exact(2).map(|c| vec2(c[0], c[1])).collect() })
        .collect();
    let houses: Vec<Vec<f32>> = list(&j["houses"]).iter().map(floats).filter(|h| h.len() == 6).collect();
    let blocks: Vec<Vec<f32>> = list(&j["blocks"]).iter().map(floats).filter(|h| h.len() > 6).collect();
    // the drives of the college are painted, not laid
    let campus = |s: &Street| s.kind == 3 && s.p.iter().all(|p| p.x > -165.0 && p.x < 235.0 && p.y > -250.0 && p.y < 190.0);
    let streets: Vec<Street> = streets.into_iter().filter(|s| !campus(s)).collect();
    let canvas = Arc::new(painted(&streets));

    let mut ground_paint = Paint::new(half, |x, z| {
        let n = 0.5 + 0.5 * noise2(x * 0.03, z * 0.03, 2.0);
        [0.30 + 0.45 * n, 0.0]
    });
    for s in &streets {
        // around the shops everything is car park
        let shops = s.kind == 3 && s.p.iter().any(|p| p.y > 330.0 && p.x > -120.0);
        let r = s.w * 0.5 + if shops { 8.0 } else { 0.0 };
        ground_paint.line(&s.p, r + 2.0, |d, c| c[1] = c[1].max((255.0 * smooth(r + 2.0, r, d)) as u8));
    }
    for h in &houses {
        // paths and yards around the houses are bare in places
        let d = Vec2::from_angle(h[4]) * h[2];
        let c = vec2(h[0], h[1]);
        ground_paint.line(&[c - d, c + d], h[3] + 3.0, |_, c| c[0] = c[0].min(70));
    }

    let mut b = Build::default();
    let ground = |x: f32, z: f32| relief.drawn(x, z);
    let inner = |p: Vec2| p.abs().max_element() < REACH - 6.0;
    for s in &streets {
        if s.p.iter().all(|p| inner(*p)) {
            continue;
        }
        let c = match s.kind {
            2 => [0.56, 0.56, 0.55],
            3 => [0.27, 0.27, 0.28],
            _ => [0.31, 0.31, 0.32],
        };
        b.ribbon(&s.p, s.w, 5.0, |x, z| ground(x, z) + 0.14, Mat::Paint, |_, _| vec2(pack(c), 0.0));
    }
    let paint_at = |x: f32, z: f32| ground(x, z) + if inner(vec2(x, z)) { 0.05 } else { 0.20 };
    marks(&mut b, &streets, &paint_at);
    street::furnish(&mut b, &j, &paint_at, &ground);
    // the painted island between the two ways of the boulevard
    for (p, q, w) in [(v(116.0, -185.8), v(122.0, -181.8), 1.6), (v(122.0, -181.8), v(136.0, -174.2), 3.6), (v(136.0, -174.2), v(150.0, -166.8), 4.0), (v(150.0, -166.8), v(158.0, -162.6), 2.8)] {
        stripe(&mut b, p, q, w, &|x, z| paint_at(x, z) + 0.05, [0.52, 0.30, 0.23]);
    }
    for f in list(&j["bridges"]).iter().map(floats).filter(|f| f.len() > 4) {
        let p: Vec<Vec2> = f[1..].chunks_exact(2).map(|c| vec2(c[0], c[1])).collect();
        if p.iter().all(|p| p.abs().max_element() < half - 2.0) {
            bridge(&mut b, &p, f[0], &ground);
        }
    }

    // ---- the neighbourhood ----
    let digits = |name: &str| j[name].as_str().unwrap_or("").as_bytes().to_vec();
    let (roofs, tops, uses, kinds) = (digits("roofs"), digits("tops"), digits("uses"), digits("kinds"));
    let seen = |s: &[u8], k: usize| s.get(k).and_then(|d| ROOFS.get(d.wrapping_sub(b'0') as usize)).copied();
    let real: Vec<Vec2> = list(&j["lamps"]).iter().map(floats).filter(|l| l.len() == 2).map(|l| vec2(l[0], l[1])).collect();
    for q in &real {
        let near = streets.iter().filter(|s| s.kind < 2).flat_map(|s| s.p.windows(2)).map(|w| {
            let d = w[1] - w[0];
            w[0] + d * ((*q - w[0]).dot(d) / d.length_squared().max(0.01)).clamp(0.0, 1.0)
        });
        let to = near.min_by(|a, b| a.distance(*q).total_cmp(&b.distance(*q))).unwrap_or(Vec2::ZERO);
        lamp(&mut b, Vec3::new(q.x, ground(q.x, q.y), q.y), to - *q, 8.8, 2.2);
    }
    for (k, h) in houses.iter().enumerate() {
        let r = |s: i32| hash3(k as i32, s, 23);
        let wall = [[0.86, 0.80, 0.68], [0.80, 0.71, 0.58], [0.88, 0.86, 0.80], [0.66, 0.68, 0.66], [0.78, 0.66, 0.56]][(r(1) * 4.99) as usize];
        let roof = seen(&roofs, k).unwrap_or(ROOFS[(r(2) * 4.99) as usize]);
        house(&mut b, h, ground, wall, roof, 0.38);
        // a plinth where the ground falls away under a wall
        let (u, w) = (Vec2::from_angle(h[4]) * h[2], Vec2::from_angle(h[4]).perp() * h[3]);
        let corners = [vec2(1.0, 1.0), vec2(1.0, -1.0), vec2(-1.0, -1.0), vec2(-1.0, 1.0)].map(|k| vec2(h[0], h[1]) + u * k.x + w * k.y);
        let low = |p: Vec2| ground(p.x, p.y);
        let lo = corners.iter().map(|p| low(*p)).fold(low(vec2(h[0], h[1])), f32::min) - 0.6;
        let least = (0..64).map(|i| low(corners[i / 16].lerp(corners[(i / 16 + 1) % 4], (i % 16) as f32 / 16.0))).fold(f32::MAX, f32::min);
        if least < lo + 0.05 {
            prism(&mut b, &ring(corners.to_vec()), (least - 0.3, lo + 0.02), (Mat::Paint, [0.62, 0.60, 0.56], 0.0, 0.0), roof);
        }
    }
    for (k, h) in blocks.iter().enumerate() {
        let p: Vec<Vec2> = h[1..].chunks_exact(2).map(|c| vec2(c[0], c[1])).collect();
        let g: Vec<f32> = p.iter().map(|q| ground(q.x, q.y)).collect();
        let (lo, foot) = (g.iter().copied().fold(f32::MAX, f32::min), g.iter().sum::<f32>() / g.len() as f32);
        let r = hash3(k as i32, 4, 23);
        let wall = [[0.84, 0.79, 0.69], [0.76, 0.68, 0.57], [0.87, 0.85, 0.80], [0.70, 0.64, 0.56]][(r * 3.99) as usize];
        let area: f32 = (0..p.len()).map(|k| p[k].perp_dot(p[(k + 1) % p.len()])).sum::<f32>().abs() * 0.5;
        // shops and schools have glass fronts, homes windows, the rest walls
        let digit = |s: &[u8]| s.get(k).map_or(0, |d| d.wrapping_sub(b'0'));
        let style = match digit(&uses) {
            1 | 4 | 6 if area < 9000.0 => 1,
            2 => 0,
            _ if area > 3000.0 || digit(&uses) == 3 => 2,
            _ => 0,
        };
        let roof = seen(&tops, k).unwrap_or(if area > 1500.0 { WHITE_ROOF } else { [0.62, 0.59, 0.54] });
        let p = ring(p);
        prism(&mut b, &p, (lo - 0.8, foot + h[0]), (if style == 0 { Mat::House } else { Mat::Front }, wall, foot, if style == 2 { PLAIN } else { GLASS }), roof);
    }
    college(&mut b, &j["campus"], &j["units"], &canvas, &ground);

    // ---- cars along the streets, lamps ----
    let mut seed = 0;
    for s in streets.iter().filter(|s| s.kind < 2) {
        let t = Track::new(s.p.clone());
        let step = if s.kind == 0 { 19.0 } else { 42.0 };
        let mut at = 9.0;
        while at < t.len() - 8.0 {
            seed += 1;
            let (p, d) = t.at(at);
            let side = vec2(-d.y, d.x) * if seed % 2 == 0 { 1.0 } else { -1.0 };
            at += step;
            if p.abs().max_element() > half - 20.0 {
                continue;
            }
            if s.kind == 0 && hash3(seed, 1, 31) < 0.55 {
                let q = p + side * (s.w * 0.5 - 1.1);
                car(&mut b, q, d * side.dot(vec2(-d.y, d.x)), seed, &|x, z| ground(x, z) + if inner(q) { 0.02 } else { 0.14 });
            } else if s.kind == 1 || seed % 3 == 0 {
                let q = p + side * (s.w * 0.5 + 0.8);
                let away = (!s.oneway || side.dot(vec2(-d.y, d.x)) > 0.0) && real.iter().all(|r| r.distance(q) > 25.0);
                if away && blocks.iter().all(|h| h[1..].chunks_exact(2).all(|c| vec2(c[0], c[1]).distance(q) > 2.5)) {
                    lamp(&mut b, Vec3::new(q.x, ground(q.x, q.y), q.y), -side, 8.3, 1.8);
                }
            }
        }
    }

    // ---- trees where the survey measured them ----
    let pad = (FIELD - NORTH * 40.0, NORTH);
    let mut near: Vec<(f32, (Vec3, f32, Species))> = Vec::new();
    let mut woods = Vec::new();
    for (k, t) in floats(&j["trees"]).chunks_exact(4).enumerate() {
        let (q, h, wide) = (vec2(t[0], t[1]), t[2].clamp(3.0, 28.0), t[3]);
        let r = hash3(k as i32, 1, 5);
        // tall with a small crown: a palm; wide or low: a leafy tree
        let slim = kinds.get(k) == Some(&b'2');
        // the cypresses beside the big hall are built, see `halls::cypresses`
        if [v(44.5, 47.5), v(42.5, 51.5), v(38.5, 59.5), v(30.5, 75.5)].iter().any(|c| c.distance(q) < 0.8) {
            continue;
        }
        let sp = if slim { Species::Pine } else if h > 8.0 && wide < 1.9 { Species::Palm } else if h > 15.0 && r < 0.12 && q.length() > 260.0 { Species::Pine } else { Species::Broadleaf };
        let rad = (h / sp.height_k()).min(5.2);
        let p = Vec3::new(q.x, ground(q.x, q.y) - 0.15, q.y);
        if !off_course(COURSE, pad, p, rad, h) || q.abs().max_element() > half - 8.0 || oval(q) < 44.0 {
            continue;
        }
        let far = q.distance(vec2(40.0, -10.0));
        near.push((far, (p, rad, sp)));
        // the big ones along the lawn fork low, into several stems
        if let Some(t) = ROW.iter().find(|t| t.distance(q) < 1.8) {
            for (a, s) in [(0.9, 0.80), (3.0, 0.72), (5.0, 0.66)] {
                let q = *t + Vec2::from_angle(a + r) * 1.0;
                near.push((far, (Vec3::new(q.x, ground(q.x, q.y) - 0.15, q.y), rad * s, sp)));
            }
            continue;
        }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, (p, r, sp)) in near.split_off(near.len().min(900)) {
        woods.push((p, r, r * sp.height_k(), sp));
    }
    let map = canvas.px.concat();
    let mut wild = vec![0u8; 512 * 512];
    let mut leave = |c: Vec2, r: f32| {
        let g = |v: f32| (v + REACH).clamp(0.0, 511.0) as usize;
        for j in g(c.y - r - 1.0)..=g(c.y + r + 1.0) {
            for i in g(c.x - r - 1.0)..=g(c.x + r + 1.0) {
                let d = vec2(i as f32 + 0.5 - REACH, j as f32 + 0.5 - REACH).distance(c);
                let w = &mut wild[j * 512 + i];
                *w = (*w).max((255.0 * smooth(r + 0.7, r - 0.2, d)) as u8);
            }
        }
    };
    for t in &b.nets {
        let [p, q, _] = t.map(|i| b.v[i as usize].position);
        for k in 0..=(p.distance(q) as usize) {
            let c = p.lerp(q, k as f32 / p.distance(q).max(1.0));
            if c.y < ground(c.x, c.z) + 0.6 {
                leave(vec2(c.x, c.z), 0.6);
            }
        }
    }
    for t in &near {
        leave(vec2(t.1.0.x, t.1.0.z), 1.0);
    }
    Plan {
        relief,
        far,
        half,
        shape: Box::new(Campus { canvas, wild, paint: ground_paint }),
        voxel: 2.0,
        steep: 99.0,
        build: b,
        caves: Vec::new(),
        trees: near.into_iter().map(|t| t.1).collect(),
        woods,
        sights: vec![(Vec3::new(40.0, 10.0, -20.0), 260.0)],
        water: Vec::new(),
        stream: Vec::new(),
        stream_w: 0.0,
        pad,
        map,
    }
}

/// Lanes on the main roads and the freeway.
fn marks(b: &mut Build, streets: &[Street], y: &dyn Fn(f32, f32) -> f32) {
    for s in streets.iter().filter(|s| s.kind == 1 || s.kind == 2) {
        let t = Track::new(s.p.clone());
        let lanes = ((s.w - if s.kind == 2 { 6.0 } else { 1.6 }) / 3.5).round().max(1.0) as i32;
        for k in 0..=lanes {
            let off = (k as f32 - lanes as f32 * 0.5) * 3.5;
            let edge = k == 0 || k == lanes;
            let middle = !s.oneway && k * 2 == lanes;
            if edge && s.kind == 1 {
                continue;
            }
            let (dash, gap) = if edge || middle { (12.0, 0.0) } else { (3.0, 9.0) };
            let col = if middle || edge && k == 0 { [0.82, 0.62, 0.12] } else { LINE };
            let mut at = 0.0;
            while at + dash < t.len() {
                let ((p, d), (q, e)) = (t.at(at), t.at(at + dash));
                let side = |d: Vec2, o: f32| vec2(-d.y, d.x) * o;
                if middle {
                    for o in [-0.14, 0.14] {
                        stripe(b, p + side(d, o), q + side(e, o), 0.11, y, col);
                    }
                } else {
                    stripe(b, p + side(d, off), q + side(e, off), 0.13, y, col);
                }
                at += dash + gap;
            }
        }
    }
}

/// A road bridge: a level way from bank to bank.
fn bridge(b: &mut Build, p: &[Vec2], w: f32, ground: &dyn Fn(f32, f32) -> f32) {
    let t = Track::new(p.to_vec());
    let n = (t.len() / 10.0).ceil() as usize;
    let end = |s: f32| {
        let q = t.raw(s);
        ground(q.x, q.y)
    };
    let (h0, h1) = (end(-4.0), end(t.len() + 4.0));
    let at = |k: usize| {
        let s = mix(-2.0, t.len() + 2.0, k as f32 / n as f32);
        let q = t.raw(s);
        Vec3::new(q.x, mix(h0, h1, k as f32 / n as f32) + 0.15, q.y)
    };
    let road = vec2(pack([0.42, 0.42, 0.42]), 0.0);
    let stone = vec2(pack([0.66, 0.65, 0.62]), 0.0);
    for k in 0..n {
        let (a, c) = (at(k), at(k + 1));
        let d = vec2(c.x - a.x, c.z - a.z).normalize_or(Vec2::X);
        let s = flat(vec2(-d.y, d.x)) * w * 0.5;
        let deep = Vec3::Y * 1.5;
        b.flat([a - s, a + s, c + s, c - s], Mat::Paint, road);
        b.flat([a + s - deep, a - s - deep, c - s - deep, c + s - deep], Mat::Paint, stone);
        b.flat([a + s - deep, c + s - deep, c + s, a + s], Mat::Paint, stone);
        b.flat([c - s - deep, a - s - deep, a - s, c - s], Mat::Paint, stone);
        for (e, on) in [(-1.0, k == 0), (1.0, k + 1 == n)] {
            if on {
                let q = if e < 0.0 { a } else { c };
                b.flat([q - s * e - deep, q + s * e - deep, q + s * e, q - s * e], Mat::Paint, stone);
            }
        }
        for e in [-1.0, 1.0] {
            b.block((a + c) * 0.5 + s * e * 0.98, (c - a) * 0.5, s.normalize() * 0.15, 0.95, Mat::Paint, Some(stone));
        }
        if k > 0 && k % 3 == 0 {
            let foot = ground(a.x, a.z);
            if a.y - foot > 3.0 {
                b.block(Vec3::new(a.x, foot - 1.0, a.z), s * 0.8, flat(d) * 0.5, a.y - foot - 0.2, Mat::Paint, Some(stone));
            }
        }
    }
}

/// A street lamp with its arm towards `to`.
fn lamp(b: &mut Build, at: Vec3, to: Vec2, h: f32, arm: f32) {
    let grey = [0.46, 0.47, 0.48];
    post(b, at, 0.08, h, grey);
    let d = to.normalize_or(Vec2::X);
    let top = at + Vec3::Y * h;
    boxed(b, top + flat(d) * arm * 0.5, d * arm * 0.5, 0.05, 0.10, grey);
    boxed(b, top + flat(d) * arm - Vec3::Y * 0.02, d * 0.34, 0.14, 0.14, grey);
    let side = vec2(-d.y, d.x) * 0.12;
    let c = top + flat(d) * arm - Vec3::Y * 0.04;
    let (u, w) = (flat(d) * 0.28, flat(side));
    b.flat([c - u + w, c - u - w, c + u - w, c + u + w], Mat::Paint, vec2(pack([0.86, 0.84, 0.76]), 2.0));
}

/// The buildings and grounds of the college.
fn college(b: &mut Build, outlines: &serde_json::Value, units: &serde_json::Value, canvas: &Canvas, ground: &dyn Fn(f32, f32) -> f32) {
    let at = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
    let on = |p: Vec2| at(p, ground(p.x, p.y));
    let shape = |name: &str| pairs(&outlines[name]);

    // ---- six halls in steps, white roofs ----
    let halls: [(&[Vec2], f32); 7] = [
        (&[v(-6.5, -38.8), v(14.2, -48.2), v(39.1, 7.3), v(18.3, 16.7)], 13.9),
        (&[v(11.8, -53.6), v(32.5, -62.9), v(52.5, -18.5), v(31.7, -9.1)], 14.0),
        (&[v(25.0, -79.5), v(45.7, -88.9), v(65.6, -44.5), v(45.0, -35.2)], 14.1),
        (&[v(40.7, -100.0), v(61.5, -109.4), v(79.1, -70.3), v(58.2, -60.9)], 14.2),
        (&[v(54.0, -125.9), v(74.9, -135.3), v(92.3, -96.4), v(71.6, -87.0)], 14.3),
        (&[v(64.9, -157.5), v(85.6, -166.8), v(105.5, -122.3), v(84.8, -113.0)], 14.5),
        (&[v(-12.5, -29.4), v(-4.0, -33.2), v(3.3, -16.5), v(-5.0, -12.7)], 12.9),
    ];
    for (p, top) in halls {
        let c = p.iter().sum::<Vec2>() / p.len() as f32;
        Hall { foot: ground(c.x, c.y), eave: top - 0.4, slab: 0.4, over: 0.0, wall: SAND, style: STEPS, roof: WHITE_ROOF }.build(b, p);
    }
    // ---- the front building: brick, two storeys, flat roof far over ----
    let brick = |foot: f32, eave: f32, over: f32| Hall { foot, eave, slab: 0.35, over, wall: BRICK, style: OFFICE, roof: [0.55, 0.45, 0.38] };
    let front = [v(111.2, -143.0), v(145.0, -133.0), v(144.4, -130.7), v(200.4, -114.9), v(193.0, -88.6), v(178.2, -92.8), v(181.4, -105.7), v(108.6, -126.2)];
    halls::front(b, &front);
    // a low house of brick beside it, and the open way between both
    brick(8.9, 12.75, 0.0).build(b, &[v(99.2, -136.8), v(98.0, -140.6), v(101.8, -142.7), v(105.7, -141.7), v(103.0, -128.3)]);
    halls::breezeway(b, ground);
    brick(8.4, 11.6, 0.5).build(b, &[v(178.0, -92.0), v(187.2, -89.5), v(184.1, -78.9), v(175.5, -81.3)]);
    halls::entrance(b, 8.9);
    halls::hall_roofs(b, &halls, ground);
    halls::yard(b, ground);
    // the covered walk along its back
    let (a, c) = (v(108.5, -124.6), v(136.5, -116.7));
    let d = (c - a).normalize();
    let out = vec2(-d.y, d.x);
    prism(b, &ring(vec![a, c, c + out * 2.2, a + out * 2.2]), (11.65, 11.85), (Mat::Paint, [0.86, 0.84, 0.78], 0.0, 0.0), [0.60, 0.52, 0.45]);
    for k in 0..8 {
        let p = a.lerp(c, k as f32 / 7.0) + out * 2.05;
        post(b, on(p), 0.07, 11.65 - ground(p.x, p.y), [0.86, 0.84, 0.78]);
    }

    // ---- low houses around the lawn, and the smaller buildings ----
    // the two long ones have a flat roof with a dark edge
    for (name, foot) in [("row1", 9.4), ("row2", 9.2)] {
        let p = shape(name);
        Hall { foot, eave: foot + 3.6, slab: 0.32, over: 0.1, wall: PLASTER, style: LONG, roof: [0.86, 0.82, 0.73] }.build(b, &p);
        halls::awnings(b, p[3], p[0], ground);
    }
    halls::stripes(b, &halls, ground);
    Hall { foot: 8.9, eave: 12.5, slab: 0.32, over: 0.8, wall: PLASTER, style: GLASS, roof: [0.86, 0.82, 0.73] }.build(b, &shape("row3"));
    // three blocks with an uneven gable towards the lawn
    halls::block(b, [v(162.4, -69.4), v(198.0, -51.3), v(188.1, -32.2), v(152.7, -50.2)], 8.2, [12.1, 12.7, 11.7], ground);
    halls::block(b, [v(147.4, -40.0), v(180.8, -23.0), v(170.1, -1.9), v(136.7, -18.9)], 7.9, [11.8, 12.35, 11.5], ground);
    halls::block(b, [v(131.9, -9.9), v(167.4, 8.3), v(157.5, 27.4), v(122.1, 9.3)], 7.6, [11.4, 12.05, 11.2], ground);
    for (foot, top, p) in [
        (8.2, 12.0, [v(198.0, -51.3), v(201.5, -58.0), v(209.8, -53.8), v(192.0, -18.7), v(183.5, -23.0), v(188.1, -32.2)]),
        (7.6, 11.4, [v(167.4, 8.3), v(171.0, 1.4), v(179.4, 5.7), v(161.3, 40.9), v(152.9, 36.6), v(157.5, 27.4)]),
    ] {
        Hall { foot, eave: top - 0.25, slab: 0.25, over: 0.3, wall: CREAM, style: BLOCK, roof: [0.86, 0.82, 0.73] }.build(b, &p);
    }
    // tall, of brick, without windows, its roof far over
    let north = shape("north");
    Hall { foot: 9.4, eave: 17.25, slab: 0.3, over: 1.1, wall: BRICK, style: BARE, roof: WHITE_ROOF }.build(b, &north);
    for k in 0..4 {
        let (p, q) = (north[k], north[(k + 1) % 4]);
        let d = (q - p).normalize();
        let n = if d.perp().dot(p - (north[0] + north[2]) * 0.5) > 0.0 { d.perp() } else { -d.perp() };
        for t in [0.2, 0.75] {
            let w = p.lerp(q, t) - n * 1.03;
            boxed(b, at(w, ground(w.x, w.y) - 0.3), d * 0.05, 0.05, 17.4 - ground(w.x, w.y), [0.16, 0.13, 0.12]);
        }
    }
    Hall { foot: 6.8, eave: 10.5, slab: 0.3, over: 0.5, wall: BRICK, style: GLASS, roof: [0.42, 0.40, 0.38] }.build(b, &shape("small"));
    Hall { foot: 9.6, eave: 12.7, slab: 0.2, over: 0.0, wall: [0.78, 0.77, 0.72], style: PLAIN, roof: WHITE_ROOF }.build(b, &shape("shed"));
    let s = [v(10.7, -92.0), v(16.2, -89.2), v(-4.8, -48.4), v(-10.3, -51.2)];
    let (m, n) = ((s[0] + s[3]) * 0.5, (s[1] + s[2]) * 0.5);
    for (p, foot, top) in [([s[0], s[1], n, m], 8.9, 12.4), ([m, n, s[2], s[3]], 8.6, 11.4)] {
        Hall { foot, eave: top - 0.15, slab: 0.15, over: 0.0, wall: [0.70, 0.70, 0.68], style: PLAIN, roof: [0.74, 0.74, 0.73] }.build(b, &p);
    }
    for (name, foot, top) in [("dugout1", 6.4, 11.7), ("dugout2", 6.1, 9.0), ("dugout3", 6.0, 9.1), ("dugout4", 5.2, 10.0), ("dugout5", 5.1, 9.8)] {
        Hall { foot, eave: top - 0.2, slab: 0.2, over: 0.15, wall: [0.62, 0.60, 0.56], style: PLAIN, roof: [0.76, 0.76, 0.74] }.build(b, &shape(name));
    }

    // ---- the big hall, the chapel, the gymnasium and its side rooms ----
    let (e, s) = (vec2(0.889, 0.458), vec2(-0.458, 0.889));
    halls::tech_hall(b, ground);
    halls::gymnasium(b, ground);
    let tall = |foot: f32, top: f32| Hall { foot, eave: top - 0.35, slab: 0.35, over: 0.0, wall: [0.83, 0.81, 0.76], style: GLASS, roof: WHITE_ROOF };
    let tall2 = [v(91.9, 65.3), v(121.0, 80.2), v(115.6, 91.4), v(86.6, 78.8)];
    Hall { foot: 6.6, eave: 10.3, slab: 0.5, over: 0.9, wall: CREAM, style: SMOOTH, roof: WHITE_ROOF }.build(b, &tall2);
    halls::lobby(b, &tall2, ground);
    let tall3 = [v(128.2, 66.2), v(143.5, 74.0), v(135.7, 89.2), v(120.7, 81.5)];
    tall(6.7, 9.9).build(b, &tall3);
    halls::tower(b, ground);
    halls::patio(b, ground);
    halls::mast(b, ground);
    halls::white_sign(b, ground);
    halls::cypresses(b, ground);
    halls::terrace(b, ground);
    halls::lawn_things(b, ground);
    halls::eating_court(b, &tall2, &tall3, ground);
    boxed(b, at(v(130.8, 76.2), 9.85), v(-3.4, 7.2), 0.28, 0.20, [0.30, 0.31, 0.32]);
    let q = v(132.8, 92.2);
    boxed(b, on(q) - Vec3::Y * 0.4, s * 2.6, 1.3, 3.2, [0.80, 0.80, 0.78]);

    // ---- names on the houses ----
    // five of the halls, from the front building on; the sixth comes later
    let mut sites: Vec<(Vec<Vec2>, f32)> = halls[1..6].iter().rev().map(|h| (h.0.to_vec(), h.1)).collect();
    sites.push((front.to_vec(), 15.3));
    for (name, top) in [("row2", 13.12), ("row3", 12.82), ("block1", 12.22), ("block2", 11.92), ("block3", 11.62), ("north", 17.5)] {
        sites.push((shape(name), top));
    }
    // the big hall with its forward part, the gymnasium, the chapel between
    let from = |c: Vec2, p: &[(f32, f32)]| p.iter().map(|q| c + e * q.0 + s * q.1).collect::<Vec<_>>();
    let hall = v(56.4, 65.6);
    sites.push((from(hall, &[(-11.2, -24.2), (-7.0, -24.2), (-7.0, -28.0), (6.6, -28.0), (6.6, -24.2), (11.1, -24.2), (11.1, 24.0), (-11.2, 24.0)]), 14.4));
    sites.push((from(v(93.7, 96.7), &[(-14.6, -17.8), (14.6, -17.8), (14.6, 14.5), (-14.6, 14.5)]), 14.35));
    sites.push((from(hall, &[(11.0, -5.1), (20.6, -5.1), (20.6, -1.4), (23.9, -1.4), (23.9, 24.0), (11.0, 24.0)]), 12.6));
    sites.push((halls[0].0.to_vec(), halls[0].1));
    sites.push((shape("row1"), 13.32));
    sites.push((shape("small"), 10.8));
    let others = [halls[6].0.to_vec(), tall2.to_vec(), tall3.to_vec(), shape("shed"), shape("stand")];
    names(b, &sites, &others, canvas, ground);

    // ---- what stands on the roofs ----
    for (k, u) in floats(units).chunks_exact(3).enumerate() {
        let (p, up) = (vec2(u[0], u[1]), u[2].clamp(0.6, 1.8));
        let Some(top) = roof_at(b, p) else { continue };
        let size = 0.6 + 0.55 * hash3(k as i32, 3, 8);
        let d = Vec2::from_angle(if p.x < 100.0 && p.y < 20.0 { 1.148 } else { 0.48 });
        let (c, shade) = (at(p, top - 0.05), 0.60 + 0.16 * hash3(k as i32, 4, 8));
        boxed(b, c, d * size * 1.25, size, up, [shade, shade, shade * 0.98]);
    }

    field(b, &on);
    halls::beside_the_field(b, ground);
    diamonds(b, ground);
    courts(b, ground);
    grounds(b, ground);
    power_lines(b, ground);
}

/// Height of the topmost roof over a spot, from what is built so far.
fn roof_at(b: &Build, p: Vec2) -> Option<f32> {
    let mut best: Option<f32> = None;
    for t in &b.t {
        let q = t.map(|i| b.v[i as usize].position);
        if q.iter().all(|c| c.x < p.x) || q.iter().all(|c| c.x > p.x) || q.iter().all(|c| c.z < p.y) || q.iter().all(|c| c.z > p.y) {
            continue;
        }
        if (q[1] - q[0]).cross(q[2] - q[0]).y < 0.5 {
            continue;
        }
        let f = q.map(|c| vec2(c.x, c.z));
        let turn = |a: Vec2, b: Vec2| (b - a).perp_dot(p - a);
        if turn(f[0], f[1]) <= 0.0 && turn(f[1], f[2]) <= 0.0 && turn(f[2], f[0]) <= 0.0 {
            let n = (q[1] - q[0]).cross(q[2] - q[0]);
            let y = q[0].y - (n.x * (p.x - q[0].x) + n.z * (p.y - q[0].z)) / n.y;
            best = Some(best.map_or(y, |b: f32| b.max(y)));
        }
    }
    best
}

/// A panel with the name of a house on both sides; `foot` is the middle of
/// its lower edge, `n` where it faces, `dot` the size of a dot of the sheet.
fn panel(b: &mut Build, foot: Vec3, n: Vec2, dot: f32, (x, y, w): (f32, f32, f32)) {
    let left = vec2(-n.y, n.x) * w * 0.5 * dot;
    let up = Vec3::Y * 64.0 * dot;
    boxed(b, foot - Vec3::Y * 0.04, left * (1.0 + 0.04 / left.length()), 0.05, up.y + 0.08, [0.70, 0.71, 0.71]);
    for k in [1.0, -1.0] {
        let (p, l) = (foot + flat(n) * 0.07 * k, flat(left) * k);
        sign(b, [p + l, p - l, p - l + up, p + l + up], (x - w * 0.5, y, x + w * 0.5, y + 64.0), false);
    }
}

/// Names at the edges of the roofs, where a wall is free, and small ones
/// beside the way to it. `sites` are the outlines and heights of the houses,
/// in the order of `LABELS`.
fn names(b: &mut Build, sites: &[(Vec<Vec2>, f32)], others: &[Vec<Vec2>], canvas: &Canvas, ground: &dyn Fn(f32, f32) -> f32) {
    let within = |p: &[Vec2], q: Vec2| {
        (0..p.len()).fold(false, |odd, k| {
            let (a, c) = (p[k], p[(k + 1) % p.len()]);
            odd ^ ((a.y > q.y) != (c.y > q.y) && q.x < (c.x - a.x) * (q.y - a.y) / (c.y - a.y) + a.x)
        })
    };
    let taken = |q: Vec2| sites.iter().any(|s| within(&s.0, q)) || others.iter().any(|o| within(o, q));
    for ((p, top), label) in sites.iter().zip(LABELS) {
        // free stretches of its walls: length, middle, way out
        let mut runs: Vec<(f32, Vec2, Vec2)> = Vec::new();
        for k in 0..p.len() {
            let (a, c) = (p[k], p[(k + 1) % p.len()]);
            let t = (c - a).normalize_or_zero();
            let mut n = vec2(-t.y, t.x);
            if within(p, (a + c) * 0.5 + n * 0.3) {
                n = -n;
            }
            let steps = a.distance(c) as usize;
            let mut from = None;
            for i in 0..=steps + 1 {
                let free = i <= steps && ![1.5, 5.0].iter().any(|&d| taken(a + t * i as f32 + n * d));
                match (free, from) {
                    (true, None) => from = Some(i),
                    (false, Some(f)) => {
                        runs.push(((i - 1 - f) as f32, a + t * (f + i - 1) as f32 * 0.5, n));
                        from = None;
                    }
                    _ => {}
                }
            }
        }
        runs.sort_by(|a, b| b.0.total_cmp(&a.0));
        let Some(&(long, m, n)) = runs.first() else { continue };
        let dot = 0.025f32.min((long - 0.4) / label.2);
        panel(b, Vec3::new(m.x, top - 0.45, m.y) + flat(n) * 0.13, n, dot, label);
        if let Some(&(long, m, n)) = runs.iter().find(|r| (r.2.dot(n) < 0.5 || r.1.distance(m) > 30.0) && r.0 > label.2 * 0.016) {
            let dot = 0.025f32.min((long - 0.4) / label.2);
            panel(b, Vec3::new(m.x, top - 0.45, m.y) + flat(n) * 0.13, n, dot, label);
        }
        // the small one stands on grass or bare ground, off the areas for games
        let t = vec2(-n.y, n.x);
        let spot = (0..45).map(|k| m + n * (3.0 + (k / 9) as f32) + t * ((k % 9) as f32 - 4.0) * 2.0).find(|&q| {
            [-2.4, 0.0, 2.4].iter().all(|&s| {
                let q = q + t * s;
                let paved = canvas.at(q.x, q.y).is_none_or(|c| c[ASPHALT] + c[CONCRETE] > 0.2);
                let game = AREAS.iter().any(|a| {
                    let d = q - a.1;
                    let w = a.2.normalize();
                    d.dot(w).abs() < a.3 + 1.0 && d.perp_dot(w).abs() < a.4 + 1.0
                });
                !paved && !game && !taken(q)
            })
        });
        if let Some(q) = spot {
            let foot = Vec3::new(q.x, ground(q.x, q.y), q.y);
            boxed(b, foot - Vec3::Y * 0.4, t * (label.2 * 0.0042 + 0.15), 0.16, 0.95, BRICK);
            panel(b, foot + Vec3::Y * 0.60, n, 0.0084, label);
        }
    }
}

/// Goals, benches and numbers of the football field; its lines and
/// the words in the end zones are drawn by the shader.
fn field(b: &mut Build, on: &dyn Fn(Vec2) -> Vec3) {
    let g = |x: f32, y: f32| FIELD + EAST * x + NORTH * y;
    for s in [-1.0f32, 1.0] {
        // a curved foot behind the end line, bar at 3.05 m, 7.1 m wide
        let foot = on(g(0.0, s * 56.9));
        let bar = on(g(0.0, s * 54.9)) + Vec3::Y * 3.05;
        b.round(foot, &[(-0.3, 0.09), (2.6, 0.09)], 8, Mat::Paint, vec2(pack(WHITE), 0.0));
        let knee = foot + Vec3::Y * 2.6;
        let mid = (knee + bar) * 0.5;
        b.block(mid, (bar - knee) * 0.5, flat(EAST) * 0.09, 0.18, Mat::Paint, paint(WHITE));
        boxed(b, bar, EAST * 3.56, 0.07, 0.15, WHITE);
        for e in [-1.0, 1.0] {
            b.block(bar + flat(EAST) * 3.55 * e, flat(EAST) * 0.05, flat(NORTH) * 0.05, 6.1, Mat::Paint, paint(WHITE));
        }
        b.round(foot, &[(0.0, 0.24), (1.8, 0.24)], 10, Mat::Paint, vec2(pack(SLATE), 0.1));
    }
    // numbers every ten yards, read from the side line
    for e in [-1.0, 1.0] {
        for k in -4i32..=4 {
            for (digit, shift) in [(5 - k.abs(), 1.0), (0, -1.0)] {
                let c = g(e * 16.4, k as f32 * 9.144 + shift * e * 0.95);
                let (u, w) = (NORTH * -e * 0.72, EAST * -e * 0.95);
                let at = |p: Vec2| on(p) + Vec3::Y * 0.05;
                let x = 262.0 + digit as f32 * 70.0;
                sign(b, [at(c - u - w), at(c + u - w), at(c + u + w), at(c - u + w)], (x, 420.0, x + 50.0, 499.0), true);
            }
        }
    }
    // the scoreboard behind the north goal, on three posts
    let (l, r) = (v(-0.8, -169.2), v(5.7, -165.6));
    for t in [0.0, 0.5, 1.0] {
        let p = on(l.lerp(r, t));
        boxed(b, p - Vec3::Y * 0.4, vec2(0.12, 0.0), 0.12, 10.9, [0.50, 0.51, 0.52]);
    }
    let (m, u) = (l.lerp(r, 0.5), (r - l).normalize());
    let (n, y) = (vec2(-u.y, u.x), on(m).y);
    boxed(b, Vec3::new(m.x, y + 6.0, m.y) + flat(n) * 0.24, u * 3.9, 0.10, 4.4, SLATE);
    for (x0, half, x) in [(-1.95, 1.7, 269.0), (1.95, 1.7, 784.0)] {
        let c = Vec3::new(m.x, y + 9.1, m.y) + flat(n) * 0.36 + flat(u) * x0;
        let (e, h) = (flat(u) * half, Vec3::Y * 0.8);
        sign(b, [c - e, c + e, c + e + h, c - e + h], (x - 220.0, 140.0, x + 220.0, 243.0), false);
        boxed(b, Vec3::new(m.x, y + 6.8, m.y) + flat(n) * 0.36 + flat(u) * x0, u * 1.2, 0.02, 1.8, [0.05, 0.06, 0.06]);
    }
    // benches of both teams, and low stands seen in the survey
    for (x, y, n) in [(31.0, 6.0, 5), (31.0, -10.0, 5), (-30.0, 22.0, 4)] {
        for k in 0..n {
            let p = on(g(x + if x > 0.0 { 0.9 } else { -0.9 }, y + k as f32 * 2.6));
            boxed(b, p + Vec3::Y * 0.38, NORTH * 1.2, 0.17, 0.06, [0.74, 0.75, 0.76]);
            for s in [-0.9, 0.9] {
                boxed(b, p + flat(NORTH) * s, NORTH * 0.04, 0.12, 0.38, [0.5, 0.5, 0.5]);
            }
        }
    }
}

/// Fences, backstops, nets and bases of the two baseball fields.
fn diamonds(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let on = |p: Vec2| Vec3::new(p.x, ground(p.x, p.y), p.y);
    // backstops, close to 10 m high as surveyed
    fence(b, &[v(-65.8, 80.0), v(-57.0, 62.5), v(-45.0, 58.8), v(-25.0, 68.0)], ground, 9.7, true);
    fence(b, &[v(82.5, 123.8), v(103.0, 133.8), v(106.2, 145.0), v(97.5, 160.0)], ground, 9.6, true);
    // the fence around the outfield, and the ones around the grounds
    fence(b, &[v(38.0, 106.2), v(30.0, 123.8), v(20.0, 142.5), v(12.0, 157.5), v(3.8, 168.8), v(-11.2, 179.5), v(-26.2, 181.2), v(-38.8, 178.8), v(-53.8, 172.5), v(-72.5, 162.5), v(-93.0, 151.0)], ground, 3.1, false);
    fence(b, &[v(-59.5, 50.0), v(-80.0, 91.2), v(-97.5, 125.0), v(-101.8, 138.8), v(-101.8, 164.5), v(-50.0, 186.2), v(-28.8, 191.2), v(5.0, 191.2), v(30.0, 189.2), v(50.0, 193.8), v(66.2, 197.8)], ground, 2.4, false);
    fence(b, &[v(35.0, 100.8), v(82.5, 123.8)], ground, 4.7, true);
    // long nets for batting practice
    for (p, q) in [(v(-77.0, 95.0), v(-98.5, 137.0)), (v(-13.0, 71.5), v(33.0, 94.5))] {
        let d = (q - p).normalize();
        let s = vec2(-d.y, d.x) * 2.1;
        for e in [-1.0, 1.0] {
            fence(b, &[p + s * e, q + s * e], ground, 3.1, true);
        }
        fence(b, &[p - s, p + s], ground, 3.1, true);
        fence(b, &[q - s, q + s], ground, 3.1, true);
        let n = (p.distance(q) / 4.0).ceil() as usize;
        for k in 0..n {
            let (a, c) = (p.lerp(q, k as f32 / n as f32), p.lerp(q, (k + 1) as f32 / n as f32));
            let up = |w: Vec2, y: f32| on(w) + Vec3::Y * y;
            let r = [a - s, a + s, c + s, c - s];
            let uv = [vec2(0.0, 1000.0), vec2(4.2, 1000.0), vec2(4.2, 1004.0), vec2(0.0, 1004.0)];
            let top = r.map(|w| up(w, 3.16));
            let low = [r[1], r[0], r[3], r[2]].map(|w| up(w, 3.10));
            let turned = (top[1] - top[0]).cross(top[2] - top[0]).y < 0.0;
            let f = |q: [Vec3; 4]| if turned { [q[1], q[0], q[3], q[2]] } else { q };
            b.net(f(top), uv);
            b.net(f(low), uv);
            boxed(b, on((r[0] + r[1]) * 0.5) + Vec3::Y * 3.05, s, 0.035, 0.07, [0.12, 0.12, 0.13]);
        }
    }
    for (home, to, base) in DIAMONDS {
        let side = vec2(-to.y, to.x);
        let k = std::f32::consts::FRAC_1_SQRT_2 * base;
        for p in [to * k + side * k, to * k * 2.0, to * k - side * k] {
            boxed(b, on(home + p), to * 0.19, 0.19, 0.08, [0.93, 0.93, 0.92]);
        }
        boxed(b, on(home) - Vec3::Y * 0.05, to * 0.22, 0.22, 0.08, [0.93, 0.93, 0.92]);
        let y = |x: f32, z: f32| ground(x, z) + 0.04;
        for s in [-1.0, 1.0] {
            stripe(b, home, home + (to + side * s).normalize() * base * 1.55, 0.10, &y, [0.90, 0.90, 0.88]);
        }
    }
}

/// Basketball on the asphalt south of the lawn: four courts side by side and
/// two across, their posts where the survey and the photograph show them.
fn courts(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let y = |x: f32, z: f32| ground(x, z) + 0.04;
    let faint = [0.62, 0.62, 0.60];
    let arc = |b: &mut Build, m: Vec2, r: f32, a0: f32, a1: f32| {
        let p = |t: f32| m + Vec2::from_angle(mix(a0, a1, t)) * r;
        for i in 0..14 {
            stripe(b, p(i as f32 / 14.0), p((i + 1) as f32 / 14.0), 0.08, &y, faint);
        }
    };
    // a fan-shaped board and a ring on an arm, over the court towards `d`
    let hoop = |b: &mut Build, p: Vec2, d: Vec2, white: bool| {
        let q = Vec3::new(p.x, ground(p.x, p.y), p.y);
        let (u, side) = (flat(d), flat(vec2(-d.y, d.x)));
        boxed(b, q + u * 0.6 + Vec3::Y * 3.32, d * 0.6, 0.03, 0.07, [0.14, 0.15, 0.17]);
        let (lo, hi) = (q + Vec3::Y * 2.45, q + u * 1.05 + Vec3::Y * 3.30);
        b.block((lo + hi) * 0.5, (hi - lo) * 0.5, side * 0.025, 0.05, Mat::Paint, paint([0.14, 0.15, 0.17]));
        let col = if white { [0.86, 0.85, 0.80] } else { [0.10, 0.12, 0.15] };
        let fan: Vec<Vec3> = [(-0.45, 0.0), (0.45, 0.0), (0.68, 0.30), (0.62, 0.62), (0.36, 0.86), (0.0, 0.94), (-0.36, 0.86), (-0.62, 0.62), (-0.68, 0.30)]
            .iter()
            .map(|&(s, y)| q + u * 1.2 + side * s + Vec3::Y * (2.92 + y))
            .collect();
        for (n, o) in [(u, 0.02), (-u, -0.02)] {
            for k in 1..fan.len() - 1 {
                let t = [fan[0], fan[k], fan[k + 1]].map(|p| p + u * o);
                let out = (t[1] - t[0]).cross(t[2] - t[0]).dot(n) > 0.0;
                b.tri(if out { t } else { [t[0], t[2], t[1]] }, [vec2(pack(col), 0.0); 3], Mat::Paint);
            }
        }
        // a dark ring and its net
        halls::airy(b, |b| {
            let on = |k: usize, r: f32, y: f32| {
                let a = Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * r;
                q + u * (1.47 + a.x) + side * a.y + Vec3::Y * y
            };
            for k in 0..8 {
                street::strut(b, on(k, 0.23, 3.05), on(k + 1, 0.23, 3.05), 0.012, [0.12, 0.12, 0.13]);
                street::strut(b, on(k, 0.23, 3.04), on(k + 1, 0.11, 2.60), 0.006, [0.72, 0.72, 0.70]);
                street::strut(b, on(k + 1, 0.23, 3.04), on(k, 0.11, 2.60), 0.006, [0.72, 0.72, 0.70]);
            }
        });
    };
    let yellow = [0.68, 0.56, 0.34];
    // one court: middle of its first end, way to the other, length, half width
    let court = |b: &mut Build, o: Vec2, d: Vec2, l: f32, w: f32| {
        let g = |x: f32, e: f32| o + d * x + d.perp() * e;
        for (p, q) in [(g(0.4, -w), g(l - 0.4, -w)), (g(l - 0.4, -w), g(l - 0.4, w)), (g(l - 0.4, w), g(0.4, w)), (g(0.4, w), g(0.4, -w)), (g(l * 0.5, -w), g(l * 0.5, w))] {
            stripe(b, p, q, 0.08, &y, faint);
        }
        arc(b, g(l * 0.5, 0.0), 1.8, 0.0, std::f32::consts::TAU);
        // another game in yellow over it
        let e = w - 0.9;
        for (p, q) in [(g(1.6, -e), g(l - 1.6, -e)), (g(l - 1.6, -e), g(l - 1.6, e)), (g(l - 1.6, e), g(1.6, e)), (g(1.6, e), g(1.6, -e))] {
            stripe(b, p, q, 0.08, &y, yellow);
        }
        for (x, k) in [(0.0, 1.0), (l, -1.0)] {
            for e in [-1.8, 1.8] {
                stripe(b, g(x + k * 0.4, e), g(x + k * 5.8, e), 0.08, &y, faint);
            }
            stripe(b, g(x + k * 5.8, -1.8), g(x + k * 5.8, 1.8), 0.08, &y, faint);
            let a = (d * k).to_angle();
            arc(b, g(x + k * 5.8, 0.0), 1.8, a - 1.57, a + 1.57);
        }
    };
    let cream = [0.80, 0.73, 0.52];
    let pole = |b: &mut Build, p: Vec2| post(b, Vec3::new(p.x, ground(p.x, p.y), p.y), 0.08, 3.55, cream);
    // four side by side, as wide as the asphalt
    let (row, long) = (vec2(-4.93, 9.93), 22.0);
    for k in 0..4 {
        let o = v(82.2, 4.2) + row * k as f32;
        court(b, o, EAST, long, 5.1);
        for (p, d) in [(o, EAST), (o + EAST * long, -EAST)] {
            pole(b, p);
            hoop(b, p, d, false);
        }
    }
    // and two across them in the east
    let (o, d) = (v(111.1, 14.0), v(-0.4617, 0.887));
    court(b, o, d, 22.0, 4.4);
    court(b, o + d * 22.0, d, 20.0, 4.4);
    for (p, dirs, white) in [(o, &[1.0][..], false), (o + d * 22.0, &[1.0, -1.0][..], true)] {
        pole(b, p);
        for k in dirs {
            hoop(b, p, d * *k, white);
        }
    }
}

/// Poles of the overhead lines along two roads, as surveyed: x, z and height
/// over the ground. Four wires on each, 13 m up.
const POLES: [&[(f32, f32, f32)]; 2] = [
    &[(-180.4, -318.8, 13.3), (-149.3, -302.8, 13.5), (-119.9, -287.7, 13.1), (-62.1, -258.0, 13.2), (-18.5, -235.6, 13.2), (26.0, -212.7, 12.9), (63.3, -193.5, 13.0), (113.1, -167.9, 13.2), (175.4, -136.0, 12.9), (243.0, -101.2, 13.2)],
    &[(-251.1, 136.1, 13.3), (-215.7, 150.1, 13.3), (-183.5, 161.3, 13.1), (-148.7, 173.9, 13.2), (-111.5, 186.7, 13.2), (-75.2, 199.8, 13.2), (-41.1, 211.5, 13.3), (-8.2, 220.3, 12.8)],
];

fn power_lines(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let wood = [0.33, 0.27, 0.21];
    let dark = [0.10, 0.10, 0.11];
    for line in POLES {
        let q: Vec<Vec2> = line.iter().map(|p| v(p.0, p.1)).collect();
        // each cross arm halves the angle at its pole
        let arm = |k: usize| {
            let d = (q[(k + 1).min(q.len() - 1)] - q[k.saturating_sub(1)]).normalize();
            vec2(-d.y, d.x)
        };
        let top = |k: usize| ground(q[k].x, q[k].y) + line[k].2;
        for k in 0..q.len() {
            let foot = Vec3::new(q[k].x, ground(q[k].x, q[k].y) - 0.5, q[k].y);
            b.round(foot, &[(0.0, 0.17), (line[k].2 + 0.3, 0.11)], 8, Mat::Paint, vec2(pack(wood), 0.0));
            boxed(b, Vec3::new(q[k].x, top(k) - 0.32, q[k].y), arm(k) * 1.7, 0.06, 0.13, wood);
            for o in [-1.55, -0.55, 0.55, 1.55] {
                let p = q[k] + arm(k) * o;
                boxed(b, Vec3::new(p.x, top(k) - 0.19, p.y), vec2(0.04, 0.0), 0.04, 0.17, [0.55, 0.50, 0.45]);
            }
        }
        for k in 1..q.len() {
            let sag = 0.9 * (q[k - 1].distance(q[k]) / 45.0).powi(2);
            for o in [-1.55, -0.55, 0.55, 1.55] {
                let (a, c) = (q[k - 1] + arm(k - 1) * o, q[k] + arm(k) * o);
                let p = |t: f32| {
                    let m = a.lerp(c, t);
                    Vec3::new(m.x, mix(top(k - 1), top(k), t) - 4.0 * sag * t * (1.0 - t), m.y)
                };
                for i in 0..8 {
                    let (e, f) = (p(i as f32 / 8.0), p((i + 1) as f32 / 8.0));
                    b.block((e + f) * 0.5 - Vec3::Y * 0.02, (f - e) * 0.5, flat(arm(k)) * 0.03, 0.06, Mat::Paint, paint(dark));
                }
            }
        }
    }
}

/// Fences, car parks, hedges and lamps.
fn grounds(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let on = |p: Vec2| Vec3::new(p.x, ground(p.x, p.y), p.y);
    let y = |x: f32, z: f32| ground(x, z) + 0.05;
    // around the track and the car park north of it, traced from the survey
    fence(b, &[v(47.8, -161.5), v(19.5, -104.0), v(-10.0, -50.0), v(-17.5, -35.0), v(-26.2, -18.2), v(-34.5, -7.0), v(-46.2, 0.0), v(-60.0, 3.5), v(-72.5, 2.5), v(-82.0, 0.0), v(-90.0, -4.5), v(-100.0, -18.2), v(-105.0, -30.8), v(-106.0, -40.8), v(-126.0, -51.2)], ground, 2.0, false);
    fence(b, &[v(-53.8, -203.5), v(-34.2, -241.5), v(64.0, -190.7), v(47.8, -161.5), v(63.0, -153.2)], ground, 2.3, false);
    fence(b, &[v(-102.5, -112.0), v(-82.5, -148.0), v(-67.5, -177.0), v(-57.5, -198.0), v(-53.8, -203.5), v(43.8, -154.0)], ground, 2.4, false);
    fence(b, &[v(-56.2, 18.0), v(-40.0, 26.8), v(-47.0, 41.2)], ground, 2.0, false);
    // towards the gardens in the east: a wall of blocks
    for w in [v(216.0, -50.0), v(203.0, -22.0), v(188.0, 8.0), v(172.0, 40.0), v(154.0, 77.0), v(133.0, 119.0), v(118.0, 148.0)].windows(2) {
        let n = 8;
        for k in 0..n {
            let (p, q) = (w[0].lerp(w[1], k as f32 / n as f32), w[0].lerp(w[1], (k + 1) as f32 / n as f32));
            // it stands on a bank: from its lowest foot to a level top
            let side = (q - p).perp().normalize_or_zero() * 0.1;
            let foot = (0..12).map(|i| p.lerp(q, (i / 2) as f32 / 5.0) + side * [1.0, -1.0][i % 2]).map(|e| ground(e.x, e.y)).fold(f32::MAX, f32::min) - 0.3;
            let m = (p + q) * 0.5;
            boxed(b, Vec3::new(m.x, foot, m.y), (q - p) * 0.5, 0.10, on(m).y + 1.8 - foot, [0.70, 0.65, 0.57]);
        }
    }
    // low walls around the beds by the low houses
    for (p, q) in [(v(66.6, -11.2), v(71.4, -10.0)), (v(71.4, -10.0), v(73.2, -7.6)), (v(73.2, -7.6), v(72.7, -4.6)), (v(72.7, -4.6), v(66.0, 6.6)), (v(66.0, 6.6), v(60.6, 15.5)), (v(57.0, 24.6), v(54.6, 29.6))] {
        // a clipped hedge on a low wall of brick, its young leaves are red
        boxed(b, on((p + q) * 0.5) - Vec3::Y * 0.3, (q - p) * 0.5, 0.32, 0.85, [0.80, 0.58, 0.42]);
        let n = (p.distance(q) / 1.5).ceil() as usize;
        for k in 0..n {
            let r = |s: i32| hash3(k as i32, s, p.x as i32);
            let m = p.lerp(q, (k as f32 + 0.5) / n as f32);
            let d = (q - p) * (0.52 / n as f32);
            let side = (q - p).perp().normalize() * (0.36 + 0.05 * r(4));
            let c = [0.24 + 0.26 * r(5) * r(6), 0.36 - 0.08 * r(5), 0.13];
            b.taper(on(m) + Vec3::Y * 0.42, flat(d), flat(side), flat(d) * 0.98, flat(side) * 0.88, 0.72 + 0.10 * r(7), Mat::Roof, paint(c));
        }
    }
    for (p, q) in [(v(80.0, 53.0), v(87.5, 57.0)), (v(87.5, 57.0), v(82.0, 69.0))] {
        boxed(b, on((p + q) * 0.5) - Vec3::Y * 0.3, (q - p) * 0.5, 0.14, 1.15, CREAM);
    }
    // a light roof on posts over the tables
    let (c, u, w) = (v(50.6, 25.6), EAST * 3.1, NORTH * 3.0);
    let foot = on(c).y;
    for (i, k) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        post(b, on(c + u * i + w * k), 0.17, foot + 3.3 - on(c + u * i + w * k).y, [0.74, 0.60, 0.46]);
    }
    for k in 0..9 {
        let p = c + w * (k as f32 / 4.0 - 1.0);
        boxed(b, Vec3::new(p.x, foot + 3.3, p.y), u * 1.12, 0.06, 0.18, [0.30, 0.17, 0.14]);
    }
    for (x, z) in [(-1.4, 0.0), (1.4, 0.0)] {
        let p = on(c + EAST * x + NORTH * z);
        boxed(b, p + Vec3::Y * 0.70, NORTH * 0.95, 0.38, 0.06, [0.50, 0.38, 0.28]);
        boxed(b, p, NORTH * 0.10, 0.10, 0.70, [0.40, 0.40, 0.40]);
        for e in [-0.75, 0.75] {
            boxed(b, p + flat(EAST) * e + Vec3::Y * 0.40, NORTH * 0.95, 0.14, 0.05, [0.50, 0.38, 0.28]);
            boxed(b, p + flat(EAST) * e, NORTH * 0.06, 0.06, 0.40, [0.40, 0.40, 0.40]);
        }
    }
    // hedges between the car park and the boulevard
    for w in [v(76.0, -186.0), v(98.0, -176.0), v(110.0, -169.5), v(128.0, -161.0), v(147.0, -150.0)].windows(2) {
        if w[0].x == 98.0 {
            continue;
        }
        let n = (w[0].distance(w[1]) / 2.4) as usize;
        for k in 0..n {
            let r = |s: i32| hash3(k as i32, s, w[0].x as i32);
            let p = w[0].lerp(w[1], (k as f32 + 0.5) / n as f32);
            let d = (w[1] - w[0]).normalize() * 1.3;
            let side = vec2(-d.y, d.x).normalize() * (0.95 + 0.12 * r(4));
            let c = [0.15 + 0.03 * r(5), 0.23 + 0.04 * r(6), 0.09];
            b.taper(on(p) - Vec3::Y * 0.3, flat(d), flat(side), flat(d) * 0.98, flat(side) * 0.88, 1.75 + 0.18 * r(7), Mat::Roof, paint(c));
        }
    }
    // ---- parking: rows, angles and islands as in the aerial photograph ----
    let along = v(0.9025, 0.4307);
    let mut cars: Vec<(Vec2, Vec2)> = Vec::new();
    let mut lot = |b: &mut Build, from: Vec2, dir: Vec2, n: usize, share: f32, s: i32| {
        for (k, c) in bays(b, from, dir, n, 5.3, &y).into_iter().enumerate() {
            if hash3(k as i32, s, 50) < share {
                cars.push(c);
            }
        }
    };
    // north: one row along the street, one along the wall, two back to back,
    // one along the walk; its middle stays free for games
    lot(b, v(-19.5, -232.0), along, 31, 0.0, 1);
    lot(b, v(-50.5, -209.0), v(0.46, -0.888), 10, 0.0, 2);
    let (o, d) = (v(-30.0, -216.8), v(0.897, 0.442));
    lot(b, o, d, 30, 0.0, 3);
    lot(b, o + d * 81.0, -d, 30, 0.0, 4);
    lot(b, v(44.0, -160.3), v(-0.905, -0.425), 25, 0.0, 5);
    // west of the first hall, and before the front building
    lot(b, v(54.5, -168.5), v(0.46, -0.888), 5, 0.0, 6);
    lot(b, v(150.0, -146.5), v(-0.905, -0.425), 13, 0.0, 7);
    lot(b, v(143.0, -138.8), v(-0.962, -0.275), 9, 0.0, 8);
    // along the fence of the track, on the side of the halls
    lot(b, v(17.0, -97.6), v(0.4447, -0.8957), 24, 0.33, 9);
    lot(b, v(144.0, 51.0), v(0.889, 0.458), 4, 0.5, 10);
    lot(b, v(1.0, 69.5), v(-0.905, -0.425), 15, 0.0, 11);
    // south-west: three double rows, one beside the island, one at the trees
    let d = v(0.886, 0.464);
    for (k, (o, n)) in [(v(-137.0, 0.3), 26), (v(-131.0, 24.6), 19), (v(-131.0, 45.6), 16)].into_iter().enumerate() {
        lot(b, o, d, n, if k == 1 { 0.1 } else { 0.05 }, 20 + k as i32);
        lot(b, o + d * 2.7 * n as f32, -d, n, 0.0, 30);
    }
    let d = v(-0.455, 0.890);
    lot(b, v(-68.5, 36.0), d, 15, 0.0, 31);
    lot(b, v(-93.5, 85.0), d, 12, 0.10, 32);
    lot(b, v(-133.5, 118.0), -d, 12, 0.15, 33);
    // the lot in the east: its bays lie askew
    let askew = |b: &mut Build, from: Vec2, dir: Vec2, line: Vec2, n: usize| {
        for k in 0..=n {
            let p = from + dir * k as f32;
            stripe(b, p, p + line, 0.11, &y, LINE);
        }
    };
    let step = v(2.70, 1.35);
    askew(b, v(207.0, -106.0), step, v(0.5, 5.3), 6);
    askew(b, v(198.0, -90.3), step, v(-0.5, -5.2), 8);
    askew(b, v(198.0, -90.3), step, v(0.5, 5.2), 8);
    // south of the gymnasium: at an angle along the wall, level ones opposite
    askew(b, v(117.6, 93.0), v(-1.30, 2.52), v(3.0, 5.0), 8);
    askew(b, v(122.6, 101.3), v(-1.18, 2.75), v(6.8, 0.1), 6);
    // where cars stood when the photograph was taken
    let north = v(-0.43, 0.90);
    for (x, z, d) in [
        (37.0, -201.0, north),
        (42.0, -197.4, north),
        (46.8, -195.3, north),
        (51.3, -193.0, north),
        (55.8, -190.6, north),
        (35.3, -186.7, north),
        (38.0, -185.4, north),
        (34.0, -181.2, north),
        (36.6, -180.0, north),
        (39.0, -178.8, north),
        (41.5, -177.6, north),
        (15.5, -177.0, north),
        (20.4, -174.2, north),
        (23.0, -173.0, north),
        (25.6, -171.8, north),
        (28.2, -170.6, north),
        (32.0, -168.4, north),
        (38.0, -165.4, north),
        (43.4, -162.9, north),
        (112.0, -162.2, v(0.0, 1.0)),
        (117.2, -160.2, v(0.0, 1.0)),
        (128.2, -154.0, v(0.1, 1.0)),
        (120.2, -142.3, v(-0.4, 1.0)),
        (124.8, -141.9, v(-0.4, 1.0)),
        (127.4, -141.2, v(-0.4, 1.0)),
        (130.0, -140.5, v(-0.4, 1.0)),
        (132.6, -139.8, v(-0.4, 1.0)),
        (77.0, -168.6, v(0.9, -0.43)),
        (-135.6, 4.0, north),
        (-132.6, 5.6, north),
        (-127.0, 9.0, north),
        (-122.2, 11.4, north),
        (-127.8, 29.6, north),
        (-125.0, 31.0, north),
        (-122.2, 32.4, north),
        (-119.6, 33.6, north),
        (-113.6, 35.4, north),
        (-3.6, 65.0, north),
        (-0.9, 66.2, north),
        (200.4, -85.6, v(0.1, 1.0)),
        (205.8, -83.0, v(0.1, 1.0)),
        (208.5, -81.6, v(0.1, 1.0)),
        (205.6, -89.4, v(0.1, 1.0)),
        (208.6, -87.9, v(0.1, 1.0)),
        (211.3, -86.5, v(0.1, 1.0)),
        (219.3, -76.6, v(0.1, 1.0)),
        (211.0, -103.0, v(0.1, 1.0)),
        (219.4, -98.6, v(0.1, 1.0)),
        (222.6, -96.8, v(0.1, 1.0)),
    ] {
        cars.push((v(x, z), d));
    }
    let free = |p: Vec2| {
        !AREAS.iter().any(|a| {
            let (d, w) = (p - a.1, a.2.normalize());
            d.dot(w).abs() < a.3 + 3.0 && d.perp_dot(w).abs() < a.4 + 3.0
        })
    };
    for (k, (p, d)) in cars.into_iter().enumerate() {
        if free(p) {
            car(b, p, d * if k % 5 == 0 { -1.0 } else { 1.0 }, 900 + k as i32, &|x, z| ground(x, z) + 0.02);
        }
    }
    // the bed at the way to the south lot
    let q = on(v(-61.3, 21.5));
    b.round(q - Vec3::Y * 0.4, &[(0.0, 2.9), (0.75, 2.9), (0.75, 2.6), (0.68, 2.5)], 14, Mat::Paint, vec2(pack([0.62, 0.36, 0.29]), 0.0));
    b.round(q + Vec3::Y * 0.2, &[(0.0, 0.5), (0.5, 0.9), (1.1, 0.7), (1.5, 0.1)], 9, Mat::Paint, vec2(pack([0.18, 0.28, 0.11]), 0.0));
    // lamps where the survey shows thin posts of this height
    for (p, h, d) in [
        (v(-137.0, 1.0), 7.8, EAST),
        (v(-130.5, 24.5), 7.8, EAST),
        (v(-77.5, 31.5), 7.8, EAST),
        (v(-86.0, 47.5), 7.9, -EAST),
        (v(-94.0, 64.0), 7.7, -EAST),
        (v(-103.0, 112.5), 7.6, -EAST),
        (v(-115.7, 76.0), 7.5, EAST),
        (v(-23.0, -8.5), 7.2, -NORTH),
    ] {
        lamp(b, on(p), d, h, 0.9);
    }
}

/// Ways that must be free, and spots that must be solid.
#[cfg(test)]
pub fn probes() -> (Vec<(Vec3, Vec3)>, Vec<Vec3>) {
    let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    (
        vec![
            // between the two long halls
            (p(84.0, 8.0, 74.0), p(70.0, 8.0, 101.0)),
            // behind the long hall
            (p(28.0, 8.5, 85.5), p(68.0, 7.5, 104.0)),
            // between the low houses and the garden wall
            (p(209.0, 10.5, -44.0), p(168.0, 10.0, 38.0)),
            // under the light roof
            (p(47.4, 9.7, 31.8), p(53.8, 9.7, 19.4)),
            // under the bar of the north goal
            (p(-17.3, 10.8, -123.9), p(-11.3, 10.8, -135.4)),
        ],
        vec![p(20.0, 11.0, -15.0), p(85.0, 11.0, -140.0), p(130.0, 12.0, -131.0), p(188.0, 12.0, -100.0), p(56.0, 10.0, 66.0), p(98.0, 10.0, 98.0), p(98.0, 11.0, -92.0), p(160.0, 10.0, -21.0)],
    )
}
