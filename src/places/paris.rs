//! Paris: the Eiffel Tower, the Champ de Mars, the Seine and the streets
//! around them. The axis of the park runs along z, the tower stands at
//! (0, -150), the Trocadéro lies north, the École Militaire south.
//! Heights are metres above the foot of the tower; the river is at -7 m.
use super::campus::{ring, triangles};
use super::*;

const WATER: f32 = -7.05;
pub(super) const HALF: f32 = 864.0;
/// the middle of the tower
const MID: Vec2 = vec2(0.0, -150.0);
const PAD: (Vec2, Vec2) = (vec2(0.0, 268.0), vec2(0.0, -1.0));

// ---- the picture of the ground ----

const DOTS: usize = 2048;
const PER_M: f32 = DOTS as f32 / (2.0 * HALF);
pub(super) const ASPHALT: usize = 0;
pub(super) const PAVING: usize = 1;
pub(super) const GRAVEL: usize = 2;
pub(super) const LAWN: usize = 3;

#[derive(Clone)]
pub(super) struct Canvas {
    px: Vec<[u8; 4]>,
}

impl Canvas {
    pub fn new(what: usize) -> Canvas {
        let mut c = [0; 4];
        c[what] = 255;
        Canvas { px: vec![c; DOTS * DOTS] }
    }

    /// Every dot by what lies in its middle.
    pub fn each(&mut self, what: impl Fn(f32, f32) -> usize) {
        let m = |k: usize| (k as f32 + 0.5) / PER_M - HALF;
        for (k, p) in self.px.iter_mut().enumerate() {
            *p = [0; 4];
            p[what(m(k % DOTS), m(k / DOTS))] = 255;
        }
    }

    /// What another picture has within four corners.
    pub fn copy(&mut self, from: &Canvas, p: &[Vec2; 4]) {
        let mut mask = Canvas { px: vec![[0; 4]; DOTS * DOTS] };
        mask.fill(p, ASPHALT);
        for ((a, b), m) in self.px.iter_mut().zip(&from.px).zip(&mask.px) {
            if m[ASPHALT] > 0 {
                *a = *b;
            }
        }
    }

    pub fn bytes(&self) -> Vec<u8> {
        self.px.concat()
    }

    pub fn at(&self, x: f32, z: f32) -> [f32; 4] {
        let k = |v: f32| ((v + HALF) * PER_M).clamp(0.0, DOTS as f32 - 1.0) as usize;
        self.px[k(z) * DOTS + k(x)].map(|b| b as f32 / 255.0)
    }

    fn fill(&mut self, p: &[Vec2], what: usize) {
        let mut c = [0; 4];
        c[what] = 255;
        let dot = |k: f32| ((k + HALF) * PER_M - 0.5).ceil().clamp(0.0, DOTS as f32) as usize;
        let (lo, hi) = p.iter().fold((f32::MAX, f32::MIN), |a, q| (a.0.min(q.y), a.1.max(q.y)));
        for j in dot(lo)..dot(hi) {
            let z = (j as f32 + 0.5) / PER_M - HALF;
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

    pub fn band(&mut self, line: &[Vec2], width: f32, what: usize) {
        for w in line.windows(2) {
            let d = (w[1] - w[0]).normalize_or_zero();
            // a little longer, so bends close
            let (s, e) = (vec2(-d.y, d.x) * width * 0.5, d * width * 0.25);
            self.fill(&[w[0] - s - e, w[1] - s + e, w[1] + s + e, w[0] + s - e], what);
        }
    }

    /// Softer edges, so the picture doesn't show its dots.
    pub fn soften(&mut self) {
        let was = std::mem::take(&mut self.px);
        let rows: Vec<usize> = (0..DOTS).collect();
        self.px = spread(&rows, |&j| {
            let row = &was[j * DOTS..(j + 1) * DOTS];
            if j == 0 || j == DOTS - 1 {
                return row.to_vec();
            }
            let mut out = row.to_vec();
            for i in 1..DOTS - 1 {
                let k = j * DOTS + i;
                if was[k] == was[k + 1] && was[k] == was[k - 1] && was[k] == was[k + DOTS] && was[k] == was[k - DOTS] {
                    continue;
                }
                out[i] = std::array::from_fn(|c| {
                    let g = |q: usize| was[q][c] as u32;
                    ((g(k) * 4 + (g(k - 1) + g(k + 1) + g(k - DOTS) + g(k + DOTS)) * 2 + g(k - DOTS - 1) + g(k - DOTS + 1) + g(k + DOTS - 1) + g(k + DOTS + 1)) / 16) as u8
                });
            }
            out
        })
        .concat();
    }
}

fn painted(j: &serde_json::Value) -> Canvas {
    let mut c = Canvas::new(PAVING);
    for s in list(&j["shapes"]).iter().map(floats).filter(|s| s.len() > 6) {
        c.fill(&points(&s[1..]), s[0] as usize & 3);
    }
    let streets: Vec<Vec<f32>> = list(&j["streets"]).iter().map(floats).filter(|s| s.len() > 5).collect();
    // walks first, the roads over them (4 is a paved walk)
    for s in streets.iter().filter(|s| s[0] > 0.5) {
        c.band(&points(&s[2..]), s[1], if s[0] > 3.5 { PAVING } else { s[0] as usize });
    }
    for s in streets.iter().filter(|s| s[0] < 0.5) {
        c.band(&points(&s[2..]), s[1], ASPHALT);
    }
    // the forecourt under the tower
    let r = 68.0;
    c.fill(&[vec2(-r, -r), vec2(r, -r), vec2(r, r), vec2(-r, r)].map(|q| q + MID), PAVING);
    c.soften();
    c
}

pub(super) fn points(f: &[f32]) -> Vec<Vec2> {
    f.chunks_exact(2).map(|c| vec2(c[0], c[1])).collect()
}

pub(super) fn v3(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}

pub(super) fn tint(c: [f32; 3]) -> Option<Vec2> {
    Some(vec2(pack(c), 0.0))
}

// ---- the tower ----

fn table(t: &[(f32, f32)], y: f32) -> f32 {
    let k = t.partition_point(|p| p.0 < y).clamp(1, t.len() - 1);
    let (a, b) = (t[k - 1], t[k]);
    mix(a.1, b.1, ((y - a.0) / (b.0 - a.0)).clamp(0.0, 1.0))
}

/// Half width over the outer edges, by height: the laser survey up to the
/// second floor, from there on with the published widths.
const OUTER: [(f32, f32); 21] = [
    (0.0, 61.0), (4.0, 58.8), (10.0, 55.4), (15.0, 52.2), (21.0, 48.6), (27.0, 45.0), (34.0, 41.6), (40.0, 38.9), (46.0, 36.4), (57.0, 32.6), (70.0, 28.3), (81.0, 24.8),
    (92.0, 21.8), (115.0, 17.0), (130.0, 13.9), (142.0, 12.4), (160.0, 10.6), (180.0, 9.1), (200.0, 8.0), (230.0, 6.6), (276.0, 5.0),
];
/// Width of one leg.
const LEG: [(f32, f32); 6] = [(0.0, 15.0), (57.0, 13.6), (62.0, 12.0), (115.0, 9.0), (140.0, 8.4), (190.0, 8.45)];
const FLOOR1: f32 = 57.6;
const FLOOR2: f32 = 115.7;
const FLOOR3: f32 = 276.1;
/// Half width of the opening in the first floor.
const VOID: f32 = 13.5;

fn width(y: f32) -> f32 {
    table(&OUTER, y)
}

fn leg(y: f32) -> f32 {
    table(&LEG, y).min(width(y))
}

/// An iron beam between two points, `a` across `n` and `c` along it (half
/// widths). `open` draws it as a lattice girder.
pub(super) fn beam(b: &mut Build, p: Vec3, q: Vec3, n: Vec3, (a, c): (f32, f32), open: bool, fine: bool) {
    let d = (q - p).normalize_or(Vec3::Y);
    let s = d.cross(n).normalize_or(Vec3::X);
    let m = s.cross(d).normalize_or(Vec3::Z);
    let len = p.distance(q);
    let at = |e: Vec3, i: f32, j: f32| e + s * (a * i) + m * (c * j);
    let from = b.t.len();
    let mut run = 0.0;
    for ((i0, j0), (i1, j1)) in [((-1.0, 1.0), (1.0, 1.0)), ((1.0, 1.0), (1.0, -1.0)), ((1.0, -1.0), (-1.0, -1.0)), ((-1.0, -1.0), (-1.0, 1.0))] {
        let w = if i0 == i1 { c } else { a } * 2.0;
        // uv: along, and across in halves; 10 higher where it is latticed
        let k = if open && w > 0.5 { 10.0 } else { 0.0 };
        let uv = [vec2(0.0, k), vec2(0.0, k + 1.0), vec2(len / w, k + 1.0), vec2(len / w, k)];
        b.quad([at(p, i0, j0), at(p, i1, j1), at(q, i1, j1), at(q, i0, j0)], uv, Mat::Iron);
        run += w;
    }
    let _ = run;
    let k = [Vec2::ZERO; 4];
    b.quad([at(p, -1.0, -1.0), at(p, 1.0, -1.0), at(p, 1.0, 1.0), at(p, -1.0, 1.0)], k, Mat::Iron);
    b.quad([at(q, -1.0, 1.0), at(q, 1.0, 1.0), at(q, 1.0, -1.0), at(q, -1.0, -1.0)], k, Mat::Iron);
    if fine {
        let some = b.t.split_off(from);
        b.fine.extend(some);
    }
}

/// Plate or box along the axes, middle of its foot and half sizes.
fn plate(b: &mut Build, c: Vec3, hx: f32, hz: f32, h: f32, m: Mat, uv: Vec2) {
    b.block(c, Vec3::X * hx, Vec3::Z * hz, h, m, Some(uv));
}

/// A flat square ring around the axis: half widths, height, thickness.
fn frame(b: &mut Build, (inner, outer): (f32, f32), y: f32, h: f32, m: Mat, uv: Vec2) {
    let (r, w) = ((inner + outer) * 0.5, (outer - inner) * 0.5);
    let c = |x: f32, z: f32| Vec3::new(MID.x + x, y, MID.y + z);
    for s in [-1.0, 1.0] {
        plate(b, c(0.0, r * s), outer, w, h, m, uv);
        plate(b, c(r * s, 0.0), w, inner, h, m, uv);
    }
}

fn tower(b: &mut Build, ground: impl Fn(f32, f32) -> f32) {
    let iron = Vec2::ZERO;
    let at = |x: f32, y: f32, z: f32| Vec3::new(MID.x + x, y, MID.y + z);
    let quarters = [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)];

    // ---- four legs, each a square tube of four girders ----
    let one: Vec<f32> = [2.6, 13.4, 24.0, 34.4, 44.6, 54.4].into();
    let two: Vec<f32> = [FLOOR1 + 0.3, 68.0, 77.6, 87.0, 96.2, 105.2, 113.8].into();
    let three: Vec<f32> = (0..=9).map(|k| FLOOR2 + 0.6 + k as f32 * 8.3).collect();
    for (sx, sz) in quarters {
        // corners of a leg at a height, way round
        let c = |y: f32| {
            let (o, i) = (width(y), width(y) - leg(y));
            [(o, o), (o, i), (i, i), (i, o)].map(|(x, z)| at(x * sx, y, z * sz))
        };
        for (levels, chord, brace, small) in [(&one, 0.62, 0.40, 0.17), (&two, 0.50, 0.33, 0.14), (&three, 0.40, 0.26, 0.11)] {
            for (k, w) in levels.windows(2).enumerate() {
                let (p, q) = (c(w[0]), c(w[1]));
                for e in 0..4 {
                    let f = (e + 1) % 4;
                    let out = ((p[e] + p[f]) * 0.5 - (p[0] + p[2]) * 0.5).normalize_or(Vec3::X);
                    beam(b, p[e], q[e], out, (chord, chord), true, false);
                    // once the legs touch, their inner sides are one
                    if leg(w[0]) > width(w[0]) - 0.6 && (e == 1 || e == 2) {
                        continue;
                    }
                    beam(b, p[e], q[f], out, (brace, brace * 0.7), true, false);
                    beam(b, p[f], q[e], out, (brace, brace * 0.7), true, false);
                    beam(b, q[e], q[f], out, (brace * 0.9, brace * 0.9), true, false);
                    // thinner work: a cross bar and its struts
                    let (m, n) = ((p[e] + q[e]) * 0.5, (p[f] + q[f]) * 0.5);
                    beam(b, m, n, out, (small * 1.3, small), false, true);
                    let (u, v) = ((p[e] + p[f]) * 0.5, (q[e] + q[f]) * 0.5);
                    for (g, h) in [(m, u), (n, u), (m, v), (n, v)] {
                        beam(b, g, h, out, (small, small), false, true);
                    }
                }
                // a floor of struts now and then
                if k % 2 == 1 {
                    beam(b, q[0], q[2], Vec3::Y, (small * 1.5, small), false, true);
                    beam(b, q[1], q[3], Vec3::Y, (small * 1.5, small), false, true);
                }
            }
        }
        // feet of cut stone
        for p in c(2.6) {
            let g = ground(p.x, p.z);
            let (r, h) = (3.1, 3.3 - g.min(0.0));
            b.taper(Vec3::new(p.x, g.min(0.0) - 0.4, p.z), Vec3::X * r, Vec3::Z * r, Vec3::X * (r - 1.0), Vec3::Z * (r - 1.0), h, Mat::Blocks, None);
        }
        // rails of the lift up the middle, its cabin on the way
        let mid = |y: f32, o: f32| {
            let r = width(y) - leg(y) * 0.5;
            at((r + o) * sx, y, (r - o) * sz)
        };
        let side = Vec3::new(sx, 0.6, sz);
        for o in [-1.3, 1.3] {
            for w in [(2.0, 27.0), (27.0, FLOOR1 - 0.5), (FLOOR1 + 0.5, 86.0), (86.0, FLOOR2 - 0.4)] {
                beam(b, mid(w.0, o), mid(w.1, o), side, (0.22, 0.34), false, false);
            }
        }
        if sx == sz {
            let y = if sx > 0.0 { 32.0 } else { 90.0 };
            let c = mid(y, 0.0);
            let cab = Some(vec2(pack([0.62, 0.50, 0.16]), 0.3));
            b.block(c - Vec3::Y * 1.2, Vec3::X * 1.9, Vec3::Z * 1.9, 3.4, Mat::Paint, cab);
        }
    }

    // ---- one shaft from where the legs meet ----
    let spire: Vec<f32> = (0..=11).map(|k| 191.0 + k as f32 * 7.55).collect();
    for w in spire.windows(2) {
        let (a, c) = (width(w[0]), width(w[1]));
        for k in 0..4 {
            let (n, t) = ([Vec3::X, Vec3::Z, -Vec3::X, -Vec3::Z][k], [Vec3::Z, -Vec3::X, -Vec3::Z, Vec3::X][k]);
            let p = |r: f32, s: f32, y: f32| at(0.0, y, 0.0) + n * r + t * (r * s);
            beam(b, p(a, 1.0, w[0]), p(c, 1.0, w[1]), n, (0.36, 0.36), true, false);
            beam(b, p(a, 0.0, w[0]), p(c, 0.0, w[1]), n, (0.22, 0.2), false, false);
            beam(b, p(c, -1.0, w[1]), p(c, 1.0, w[1]), n, (0.2, 0.18), false, false);
            for s in [-1.0, 1.0] {
                beam(b, p(a, 0.0, w[0]), p(c, s, w[1]), n, (0.17, 0.12), false, false);
                beam(b, p(a, s, w[0]), p(c, 0.0, w[1]), n, (0.17, 0.12), false, false);
            }
        }
    }
    // the lift in the middle runs in a cage of its own
    for (x, z) in quarters {
        beam(b, at(x * 1.9, FLOOR2 + 4.0, z * 1.9), at(x * 1.9, 274.0, z * 1.9), Vec3::X, (0.16, 0.16), false, false);
    }
    for k in 0..19 {
        let y = 124.0 + k as f32 * 8.0;
        for (s, t) in [(Vec3::X, Vec3::Z), (Vec3::Z, Vec3::X)] {
            for e in [-1.9, 1.9] {
                let o = at(0.0, y, 0.0) + t * e;
                beam(b, o - s * 1.9, o + s * 1.9, Vec3::Y, (0.1, 0.1), false, true);
            }
        }
    }

    // ---- the great arches, and the girders over them ----
    for k in 0..4 {
        let (n, t) = ([Vec3::X, Vec3::Z, -Vec3::X, -Vec3::Z][k], [Vec3::Z, -Vec3::X, -Vec3::Z, Vec3::X][k]);
        let p = |s: f32, y: f32, back: f32| at(0.0, y, 0.0) + n * (width(y) - 0.4 - back) + t * s;
        let arc = |r: f32, i: f32| {
            let a = mix(0.045, std::f32::consts::PI - 0.045, i / 30.0);
            (a.cos() * r, 2.0 + a.sin() * r)
        };
        for i in 0..30 {
            let i = i as f32;
            for back in [0.0, 3.4] {
                let q = |r: f32, i: f32| {
                    let (s, y) = arc(r, i);
                    p(s, y, back)
                };
                beam(b, q(36.9, i), q(36.9, i + 1.0), n, (0.34, 0.3), false, false);
                beam(b, q(39.6, i), q(39.6, i + 1.0), n, (0.34, 0.3), false, false);
                if back == 0.0 {
                    beam(b, q(36.9, i), q(39.6, i + 1.0), n, (0.13, 0.12), false, false);
                    beam(b, q(39.6, i), q(36.9, i + 1.0), n, (0.13, 0.12), false, true);
                }
            }
            let (s, y) = arc(37.0, i);
            beam(b, p(s, y, 0.0), p(s, y, 3.4), t, (0.16, 0.16), false, true);
        }
        // from the arch up to the girder
        for i in 9..=21 {
            let (s, y) = arc(39.8, i as f32);
            beam(b, p(s, y, 0.0), p(s, 49.6, 0.0), n, (0.17, 0.15), false, false);
        }
        // girder below the first floor and below the second
        for (y0, y1, bays, w) in [(49.4, 54.6, 14, 0.3), (107.6, 113.8, 8, 0.24)] {
            let r = width(y0);
            for i in 0..bays {
                let (s0, s1) = (mix(-r, r, i as f32 / bays as f32), mix(-r, r, (i + 1) as f32 / bays as f32));
                let up = width(y1) / r;
                beam(b, p(s0, y0, 0.0), p(s1, y0, 0.0), n, (w * 1.2, w), false, false);
                beam(b, p(s0 * up, y1, 0.0), p(s1 * up, y1, 0.0), n, (w * 1.2, w), false, false);
                beam(b, p(s0, y0, 0.0), p(s1 * up, y1, 0.0), n, (w * 0.7, w * 0.6), false, false);
                beam(b, p(s1, y0, 0.0), p(s0 * up, y1, 0.0), n, (w * 0.7, w * 0.6), false, false);
                beam(b, p(s0, y0, 0.0), p(s0 * up, y1, 0.0), n, (w * 0.7, w * 0.6), false, true);
            }
        }
        // the arcade round the first floor
        for i in 0..=18 {
            let s = -34.6 + i as f32 * 69.2 / 18.0;
            let o = at(0.0, FLOOR1, 0.0) + n * 34.7 + t * s;
            beam(b, o, o + Vec3::Y * 4.0, n, (0.14, 0.14), false, false);
        }
        // small brackets that carry its edge
        for i in 0..36 {
            let s = -34.0 + i as f32 * 68.0 / 35.0;
            let o = at(0.0, 54.6, 0.0) + n * width(54.6) + t * s;
            beam(b, o, at(0.0, FLOOR1 - 0.5, 0.0) + n * 35.0 + t * s, t, (0.1, 0.16), false, true);
        }
    }
    // stone where the arches come down
    for (sx, sz) in quarters {
        for (x, z) in [(38.6, 59.2), (59.2, 38.6)] {
            let p = at(x * sx, 0.0, z * sz);
            let g = ground(p.x, p.z).min(0.0);
            b.block(Vec3::new(p.x, g - 0.4, p.z), Vec3::X * 3.0, Vec3::Z * 3.0, 4.6 - g, Mat::Blocks, None);
        }
    }

    // ---- floors ----
    let deck = vec2(pack([0.42, 0.33, 0.24]), 0.0);
    let glass = vec2(pack([0.16, 0.22, 0.26]), 0.8);
    frame(b, (VOID, 35.3), FLOOR1 - 0.6, 0.6, Mat::Paint, deck);
    frame(b, (34.7, 35.3), FLOOR1 - 2.4, 1.8, Mat::Iron, vec2(0.0, 0.5));
    frame(b, (31.4, 35.4), FLOOR1 + 4.0, 0.45, Mat::Iron, iron);
    // rails at the edges
    for (r, y, h) in [(VOID, FLOOR1, 1.3), (35.2, FLOOR1, 1.2), (20.4, FLOOR2, 1.3), (16.4, FLOOR2 + 4.4, 1.2)] {
        frame(b, (r - 0.06, r + 0.06), y, h, Mat::Iron, iron);
    }
    // houses of glass on three sides of the first floor
    for (x, z, hx, hz) in [(0.0, -23.4, 14.0, 5.2), (23.4, 0.0, 5.2, 13.0), (-23.4, 0.0, 5.2, 13.0)] {
        plate(b, at(x, FLOOR1, z), hx, hz, 5.6, Mat::Paint, glass);
        plate(b, at(x, FLOOR1 + 5.6, z), hx + 0.5, hz + 0.5, 0.5, Mat::Iron, iron);
    }
    // the second floor: two decks, a cornice under them
    frame(b, (4.0, 20.5), FLOOR2 - 0.6, 0.6, Mat::Paint, deck);
    frame(b, (19.9, 20.5), FLOOR2 - 2.0, 1.4, Mat::Iron, vec2(0.0, 0.5));
    frame(b, (4.0, 16.5), FLOOR2 + 4.0, 0.4, Mat::Paint, deck);
    for (x, z) in quarters {
        plate(b, at(x * 12.0, FLOOR2, z * 12.0), 3.0, 3.0, 4.0, Mat::Paint, glass);
    }
    plate(b, at(0.0, FLOOR2 - 0.6, 0.0), 4.0, 4.0, 5.0, Mat::Paint, glass);
    // where one changes lifts, half way up
    frame(b, (2.4, 9.2), 196.0, 0.4, Mat::Paint, deck);
    frame(b, (9.1, 9.2), 196.4, 1.2, Mat::Iron, iron);
    // the top: a closed floor, an open one, the dome and the mast
    let c = at(0.0, 0.0, 0.0);
    b.taper(c + Vec3::Y * 270.6, Vec3::X * 5.3, Vec3::Z * 5.3, Vec3::X * 8.0, Vec3::Z * 8.0, 4.0, Mat::Iron, Some(iron));
    plate(b, c + Vec3::Y * 274.6, 8.2, 8.2, 1.5, Mat::Iron, iron);
    plate(b, c + Vec3::Y * FLOOR3, 7.7, 7.7, 2.7, Mat::Paint, glass);
    plate(b, c + Vec3::Y * (FLOOR3 + 2.7), 8.2, 8.2, 0.5, Mat::Iron, iron);
    frame(b, (7.4, 7.5), FLOOR3 + 3.2, 2.4, Mat::Iron, iron);
    plate(b, c + Vec3::Y * (FLOOR3 + 3.2), 4.6, 4.6, 4.2, Mat::Iron, iron);
    plate(b, c + Vec3::Y * (FLOOR3 + 7.4), 5.6, 5.6, 0.4, Mat::Iron, iron);
    b.round(c + Vec3::Y * (FLOOR3 + 7.8), &[(0.0, 3.4), (2.2, 3.3), (4.0, 2.7), (5.2, 1.7), (5.7, 1.3), (8.4, 1.25)], 14, Mat::Iron, iron);
    b.round(c + Vec3::Y * (FLOOR3 + 16.0), &[(0.0, 0.95), (13.0, 0.85), (13.1, 0.55), (26.0, 0.45), (26.1, 0.25), (37.9, 0.12)], 8, Mat::Iron, iron);
    for k in 0..6 {
        let y = FLOOR3 + 18.0 + k as f32 * 2.3;
        plate(b, c + Vec3::Y * y, 1.5, 0.2, 1.5, Mat::Iron, iron);
        plate(b, c + Vec3::Y * y, 0.2, 1.5, 1.5, Mat::Iron, iron);
    }
}

/// How much sun comes through the lattice of the tower.
fn veil(o: Vec3, sun: Vec3) -> f32 {
    let mut light = 1.0f32;
    let mut inside = 0;
    // heights at which the ray is looked at
    for k in 0..40 {
        let y = 4.0 + k as f32 * 7.0;
        let s = (y - o.y) / sun.y.max(0.05);
        if s < 9.0 {
            continue;
        }
        let q = vec2(o.x + sun.x * s, o.z + sun.z * s) - MID;
        let (a, w) = (q.abs(), width(y));
        if a.max_element() > 36.0f32.max(w) {
            continue;
        }
        if a.max_element() < w && a.min_element() > w - leg(y) {
            inside += 1;
        }
    }
    light -= 0.22 * (inside as f32).min(3.0);
    for (y, r, hole) in [(FLOOR1, 35.3, VOID), (FLOOR2, 20.5, 0.0), (FLOOR3, 8.2, 0.0)] {
        let s = (y - o.y) / sun.y.max(0.05);
        let a = (vec2(o.x + sun.x * s, o.z + sun.z * s) - MID).abs().max_element();
        if s > 1.0 && a < r && a >= hole {
            light = light.min(0.12);
        }
    }
    light.max(0.12)
}

// ---- houses ----

/// Tone, style and height of the eaves in one number, for the shader. The
/// styles 2 and 4 are sheds in the yards and the museum by the river.
pub(super) fn code(tone: i32, style: i32, eave: f32) -> f32 {
    (tone + 8 * style) as f32 + 64.0 * (eave * 2.0).round().clamp(1.0, 250.0)
}

const HOUSE: i32 = 0;
const MODERN: i32 = 1;
const GRAND: i32 = 3;

/// One building: style, ground, height of the eaves, rise of the roof, its
/// outline, and for every side how much of it a neighbour hides.
fn building(b: &mut Build, h: &[f32], seed: i32) {
    let n = (h.len() - 4) / 3;
    let (style, foot, tall, rise) = (h[0] as i32, h[1], h[2].max(2.2), h[3]);
    let (p, low) = (points(&h[4..4 + 2 * n]), &h[4 + 2 * n..]);
    let r = |s: i32| hash3(seed, s, 91);
    let eave = foot + tall;
    let k = code((r(1) * 7.99) as i32, style, tall);
    let hidden = |i: usize| low[i] > 2.0 && low[i] >= tall - 0.6;
    for i in 0..n {
        let (q, s) = (p[i], p[(i + 1) % n]);
        if hidden(i) || q.distance_squared(s) < 0.04 {
            continue;
        }
        let y0 = if low[i] > 0.5 { foot + low[i] - 0.3 } else { foot - 1.6 };
        let uv = |y: f32| vec2(k, y - foot);
        b.quad([v3(q, y0), v3(s, y0), v3(s, eave), v3(q, eave)], [uv(y0), uv(y0), uv(eave), uv(eave)], Mat::Stone);
    }
    // a steep roof towards street and yard, flat zinc on top
    let steep = match style {
        HOUSE if rise > 1.0 => (1.5f32, rise.min(4.6)),
        GRAND if rise > 1.5 => (rise.min(8.0) * 0.9, rise.min(8.0)),
        _ => (0.0, 0.0),
    };
    let area = |p: &[Vec2]| (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum::<f32>() * 0.5;
    let mut top = p.clone();
    let mut up = eave;
    if steep.0 > 0.0 {
        let q = drawn_in(&p, |i| if hidden(i) { 0.0 } else { steep.0 });
        // sides must not turn over
        let sound = (0..n).all(|i| {
            let (a, c) = (p[(i + 1) % n] - p[i], q[(i + 1) % n] - q[i]);
            a.length_squared() < 0.04 || a.dot(c) >= 0.0
        });
        if sound && area(&q) < area(&p) * 0.25 {
            up = eave + steep.1;
            for i in 0..n {
                let j = (i + 1) % n;
                if p[i].distance_squared(p[j]) < 0.04 {
                    continue;
                }
                let uv = |y: f32| vec2(k, y);
                b.quad([v3(p[i], eave), v3(p[j], eave), v3(q[j], up), v3(q[i], up)], [uv(0.0), uv(0.0), uv(steep.1), uv(steep.1)], Mat::Zinc);
            }
            top = q;
        }
    }
    for t in triangles(&top) {
        let [x, y, z] = t.map(|i| v3(top[i], up));
        b.tri([x, y, z], [vec2(k, 50.0); 3], Mat::Zinc);
    }
    // the four-sided dome of the military school
    if style == GRAND && foot < 5.0 && tall > 15.0 && rise > 9.0 && p[0].y > 735.0 && p[0].x.abs() < 40.0 {
        let c = p.iter().sum::<Vec2>() / n as f32;
        let slate = tint([0.27, 0.31, 0.37]);
        for (w0, w1, y0, y1) in [(8.4, 7.2, 0.0, 4.0), (7.2, 4.6, 4.0, 8.4), (4.6, 2.6, 8.4, 10.6), (1.6, 1.4, 10.6, 13.6), (1.4, 0.1, 13.6, 16.5)] {
            b.taper(v3(c, eave + y0), Vec3::X * w0, Vec3::Z * w0, Vec3::X * w1, Vec3::Z * w1, y1 - y0, Mat::Paint, slate);
        }
    }
    // chimneys stand in rows on the walls between houses
    if style == HOUSE && tall > 9.0 {
        let mut left = 2;
        for i in 0..n {
            let (q, s) = (p[i], p[(i + 1) % n]);
            let len = q.distance(s);
            if left > 0 && low[i] > 3.0 && low[i] < 90.0 && len > 7.0 {
                left -= 1;
                let d = (s - q) / len;
                let m = q.lerp(s, 0.3 + 0.4 * r(i as i32 + 5)) + vec2(d.y, -d.x) * 0.35;
                let from = b.t.len();
                let brick = tint(if r(3) < 0.5 { [0.62, 0.52, 0.42] } else { [0.60, 0.38, 0.28] });
                b.block(v3(m, up - 1.2), v3(d, 0.0) * 1.5, v3(vec2(-d.y, d.x), 0.0) * 0.3, 2.9, Mat::Paint, brick);
                for e in [-1.0, -0.35, 0.35, 1.0] {
                    b.block(v3(m + d * e, up + 1.7), v3(d, 0.0) * 0.13, v3(vec2(-d.y, d.x), 0.0) * 0.13, 0.55, Mat::Paint, tint([0.66, 0.34, 0.22]));
                }
                let some = b.t.split_off(from);
                b.fine.extend(some);
            }
        }
    }
}

/// An outline with every side moved inwards by its own measure.
fn drawn_in(p: &[Vec2], by: impl Fn(usize) -> f32) -> Vec<Vec2> {
    let n = p.len();
    (0..n)
        .map(|k| {
            let i = (k + n - 1) % n;
            let (u, w) = ((p[k] - p[i]).normalize_or(Vec2::X), (p[(k + 1) % n] - p[k]).normalize_or(Vec2::X));
            let (m, o) = (vec2(u.y, -u.x), vec2(w.y, -w.x));
            let (a, c) = (by(i), by(k));
            let turn = m.perp_dot(o);
            if turn.abs() < 0.25 {
                // nearly straight on
                return p[k] + (m + o).normalize_or(m) * a.min(c);
            }
            // where both moved lines meet
            p[k] + vec2(a * o.y - c * m.y, c * m.x - a * o.x) / turn
        })
        .collect()
}

// ---- quays and bridges ----

/// A quay: per point x, z, foot, top, height at the back, depth; land lies
/// to the right of the way in the picture, so to the left of (x, z).
struct Quay {
    p: Vec<[f32; 6]>,
}

impl Quay {
    fn read(f: &[f32]) -> Quay {
        Quay { p: f.chunks_exact(6).map(|c| [c[0], c[1], c[2], c[3], c[4], c[5]]).collect() }
    }

    fn inland(&self, k: usize) -> Vec2 {
        let g = |i: usize| vec2(self.p[i][0], self.p[i][1]);
        let d = (g((k + 1).min(self.p.len() - 1)) - g(k.saturating_sub(1))).normalize_or(Vec2::X);
        vec2(-d.y, d.x)
    }

    /// Height of its top, if the spot is on it.
    fn at(&self, q: Vec2) -> Option<f32> {
        self.p.windows(2).enumerate().find_map(|(k, w)| {
            let (a, b) = (vec2(w[0][0], w[0][1]), vec2(w[1][0], w[1][1]));
            let d = b - a;
            let t = (q - a).dot(d) / d.length_squared().max(1e-3);
            let off = (q - a - d * t).dot(self.inland(k));
            let depth = mix(w[0][5], w[1][5], t);
            ((-0.05..=1.05).contains(&t) && off > -0.2 && off < depth).then(|| {
                let g = |i: usize| mix(w[0][i], w[1][i], t);
                mix(g(3), g(4), off / depth)
            })
        })
    }

    fn build(&self, b: &mut Build) {
        let n = self.p.len();
        let row: Vec<[Vec3; 4]> = (0..n)
            .map(|k| {
                let [x, z, foot, top, back, depth] = self.p[k];
                let (a, c) = (vec2(x, z), vec2(x, z) + self.inland(k) * depth);
                [v3(a, foot - 0.8), v3(a, top), v3(c, back + 0.05), v3(c, back - 1.4)]
            })
            .collect();
        let cut = |b: &mut Build, p: [Vec3; 4]| {
            let i = p.map(|q| b.vert(q, Vec3::Y, Vec2::ZERO, Mat::Ground));
            b.t.extend([[i[0], i[1], i[2]], [i[0], i[2], i[3]]]);
        };
        let mut run = 0.0;
        for w in row.windows(2) {
            let (a, c) = (w[0], w[1]);
            let s = run;
            run += a[1].distance(c[1]);
            let uv = |p: Vec3, s: f32| vec2(s, p.y);
            // the wall, the way on top of it, a curb of stone along the edge
            b.quad([a[0], a[1], c[1], c[0]], [uv(a[0], s), uv(a[1], s), uv(c[1], run), uv(c[0], run)], Mat::Blocks);
            cut(b, [a[1], a[2], c[2], c[1]]);
            b.wall([a[2], a[3], c[3], c[2]], Mat::Blocks);
            let e = (c[1] - a[1]) * 0.5;
            let side = (a[2] - a[1]).with_y(0.0).normalize_or(Vec3::X) * 0.25;
            b.block((a[1] + c[1]) * 0.5 + side, e, side, 0.35, Mat::Blocks, None);
        }
        for (e, turn) in [(row[0], false), (row[n - 1], true)] {
            b.wall(if turn { [e[0], e[1], e[2], e[3]] } else { [e[3], e[2], e[1], e[0]] }, Mat::Blocks);
        }
    }
}

/// A frame to build along a line: from, unit vectors along and across.
#[derive(Clone, Copy)]
pub(super) struct Axis {
    pub o: Vec2,
    pub d: Vec2,
    pub s: Vec2,
}

impl Axis {
    pub fn new(a: Vec2, b: Vec2) -> Axis {
        let d = (b - a).normalize_or(Vec2::X);
        Axis { o: a, d, s: vec2(-d.y, d.x) }
    }
    pub fn at(&self, s: f32, t: f32, y: f32) -> Vec3 {
        v3(self.o + self.d * s + self.s * t, y)
    }
    /// box from s0 to s1 along and t0 to t1 across, y0 up to y1
    #[allow(clippy::too_many_arguments)]
    pub fn block(&self, b: &mut Build, (s0, s1): (f32, f32), (t0, t1): (f32, f32), (y0, y1): (f32, f32), m: Mat, uv: Option<Vec2>) {
        b.block(self.at((s0 + s1) * 0.5, (t0 + t1) * 0.5, y0), v3(self.d, 0.0) * ((s1 - s0) * 0.5), v3(self.s, 0.0) * ((t1 - t0) * 0.5), y1 - y0, m, uv);
    }
}

/// A bridge of stone or steel arches: spans are open lengths, piers between.
struct Arches<'a> {
    a: Axis,
    half: f32,
    top: f32,
    spring: f32,
    crown: f32,
    spans: &'a [(f32, f32)],
    m: Mat,
    uv: Option<Vec2>,
}

impl Arches<'_> {
    fn build(&self, b: &mut Build, len: f32) {
        let a = self.a;
        const N: usize = 14;
        let mut from = 0.0;
        for &(s0, s1) in self.spans.iter().chain(&[(len, len)]) {
            // the pier, down to the bed, with a nose against the water
            if s0 - from > 0.2 {
                a.block(b, (from, s0), (-self.half, self.half), (WATER - 3.5, self.top - 0.3), self.m, self.uv);
                if from > 0.0 && s0 < len {
                    a.block(b, (from + 0.5, s0 - 0.5), (-self.half - 2.2, self.half + 2.2), (WATER - 3.5, self.spring + 1.0), Mat::Blocks, None);
                }
            }
            from = s1;
            if s1 <= s0 {
                break;
            }
            let y = |k: usize| {
                let u = k as f32 / N as f32 * 2.0 - 1.0;
                self.spring + (self.crown - self.spring) * (1.0 - u * u).max(0.0).powf(0.62)
            };
            for k in 0..N {
                let (p, q) = (mix(s0, s1, k as f32 / N as f32), mix(s0, s1, (k + 1) as f32 / N as f32));
                let (u, w, t) = (y(k), y(k + 1), self.top - 0.3);
                let h = self.half;
                let mut face = |c: [Vec3; 4]| match self.uv {
                    Some(k) => b.flat(c, self.m, k),
                    None => b.wall(c, self.m),
                };
                face([a.at(q, h, w), a.at(q, h, t), a.at(p, h, t), a.at(p, h, u)]);
                face([a.at(p, -h, u), a.at(p, -h, t), a.at(q, -h, t), a.at(q, -h, w)]);
                face([a.at(q, -h, w), a.at(q, h, w), a.at(p, h, u), a.at(p, -h, u)]);
            }
            // (the way over it closes the vault above)
        }
        let road = tint([0.30, 0.30, 0.31]);
        let walk = tint([0.60, 0.58, 0.54]);
        a.block(b, (0.0, len), (-self.half, self.half), (self.top - 0.3, self.top), Mat::Paint, road);
        for e in [-1.0f32, 1.0] {
            let (o, i) = (self.half * e, (self.half - 3.6) * e);
            a.block(b, (0.0, len), (o.min(i), o.max(i)), (self.top, self.top + 0.14), Mat::Paint, walk);
            let i = (self.half - 0.45) * e;
            a.block(b, (0.0, len), (o.min(i), o.max(i)), (self.top + 0.14, self.top + 1.15), self.m, self.uv);
        }
    }
}

/// The metro above the street: x, z, height of its deck.
const METRO: [(f32, f32, f32); 13] = [
    (-512.2, -526.0, 8.2), (-600.3, -128.8, 8.0), (-618.0, -48.0, 7.9), (-632.5, 22.0, 7.4), (-688.3, 272.0, 5.8), (-694.2, 303.0, 5.7), (-695.6, 321.0, 5.7), (-694.0, 335.0, 5.7), (-691.0, 347.0, 5.7),
    (-646.5, 477.0, 5.8), (-577.5, 687.0, 6.0), (-556.0, 749.0, 6.3), (-518.0, 858.0, 6.9),
];

fn metro(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let steel = tint([0.40, 0.46, 0.44]);
    let line = Track::new(METRO.iter().map(|m| vec2(m.0, m.1)).collect());
    let deck = |s: f32| {
        let k = line.s.partition_point(|v| *v < s).clamp(1, METRO.len() - 1);
        mix(METRO[k - 1].2, METRO[k].2, ((s - line.s[k - 1]) / (line.s[k] - line.s[k - 1])).clamp(0.0, 1.0))
    };
    let step = 7.4;
    let n = (line.len() / step) as usize;
    for k in 0..n {
        let (s0, s1) = (k as f32 * step, (k + 1) as f32 * step);
        let (p, q) = (line.raw(s0), line.raw(s1));
        let a = Axis::new(p, q);
        let l = p.distance(q);
        let y = (deck(s0) + deck(s1)) * 0.5;
        a.block(b, (-0.1, l + 0.1), (-3.9, 3.9), (y - 0.9, y), Mat::Paint, steel);
        for e in [-1.0f32, 1.0] {
            let (o, i) = (3.9 * e, 3.6 * e);
            a.block(b, (-0.1, l + 0.1), (o.min(i), o.max(i)), (y, y + 1.0), Mat::Paint, steel);
        }
        // columns in pairs; stone piers at the river
        let g = ground(p.x, p.y);
        let bridge = p.y > -425.0 && p.y < -205.0;
        let g = if bridge { 1.9 } else { g };
        if y - g > 2.5 {
            for e in [-2.6, 2.6] {
                let c = a.at(0.0, e, g - 0.5);
                b.round(c, &[(0.0, 0.42), (0.9, 0.42), (1.0, 0.26), (y - g - 1.2, 0.22), (y - g - 0.5, 0.6)], 8, Mat::Paint, steel.unwrap_or_default());
            }
            // the girder between them bends into an arch
            a.block(b, (-0.25, 0.25), (-3.6, 3.6), (y - 1.5, y - 0.9), Mat::Paint, steel);
        }
        // the station has a roof
        if p.y > -126.0 && p.y < -30.0 {
            a.block(b, (0.0, l), (-7.6, 7.6), (y + 5.0, y + 5.35), Mat::Paint, tint([0.36, 0.40, 0.40]));
            for e in [-1.0f32, 1.0] {
                let (o, i) = (7.6 * e, 3.9 * e);
                a.block(b, (0.0, l), (o.min(i), o.max(i)), (y - 0.2, y + 1.0), Mat::Paint, tint([0.62, 0.58, 0.52]));
                let i = 7.35 * e;
                a.block(b, (0.0, l), (o.min(i), o.max(i)), (y + 1.0, y + 5.0), Mat::Paint, Some(vec2(pack([0.20, 0.27, 0.28]), 0.6)));
            }
        }
    }
}

fn bridges(b: &mut Build) {
    // Pont d'Iéna: five arches of stone
    let a = Axis::new(vec2(-0.7, -478.5), vec2(-0.7, -317.0));
    let spans: Vec<(f32, f32)> = (0..5).map(|k| (6.0 + k as f32 * 31.2, 33.8 + k as f32 * 31.2)).collect();
    Arches { a, half: 18.3, top: 2.55, spring: WATER + 1.6, crown: 0.6, spans: &spans, m: Mat::Blocks, uv: None }.build(b, 161.5);
    // Pont de Bir-Hakeim: steel arches to both sides of the island
    let steel = Some(vec2(pack([0.40, 0.46, 0.44]), 0.0));
    let (p, q, r) = (vec2(-533.0, -431.5), vec2(-560.0, -308.0), vec2(-583.5, -201.0));
    let a = Axis::new(p, q);
    Arches { a, half: 12.4, top: 1.55, spring: WATER + 1.4, crown: 0.4, spans: &[(5.0, 36.0), (40.0, 86.0), (90.0, 121.0)], m: Mat::Paint, uv: steel }.build(b, p.distance(q));
    let a = Axis::new(q, r);
    Arches { a, half: 12.4, top: 1.95, spring: WATER + 1.4, crown: 0.7, spans: &[(10.0, 34.0), (38.0, 72.0), (76.0, 100.0)], m: Mat::Paint, uv: steel }.build(b, q.distance(r));
    // Pont de l'Alma: flat steel on one pier
    let (p, q) = (vec2(736.5, -118.5), vec2(832.5, -225.5));
    let a = Axis::new(p, q);
    Arches { a, half: 21.0, top: 2.2, spring: WATER + 4.6, crown: 0.6, spans: &[(5.0, 46.0), (51.0, 136.0)], m: Mat::Paint, uv: Some(vec2(pack([0.55, 0.56, 0.54]), 0.0)) }.build(b, p.distance(q));

    // Passerelle Debilly: a way for walkers, hung in two steel arches
    let a = Axis::new(vec2(444.5, -287.0), vec2(489.6, -425.0));
    let len = 145.2;
    let green = vec2(pack([0.24, 0.32, 0.28]), 0.1);
    let y = |s: f32| 0.4 + 1.3 * (1.0 - (s / len * 2.0 - 1.0).powi(2));
    let n = 24;
    for k in 0..n {
        let (s0, s1) = (len * k as f32 / n as f32, len * (k + 1) as f32 / n as f32);
        let h = (y(s0) + y(s1)) * 0.5;
        a.block(b, (s0 - 0.02, s1 + 0.02), (-4.0, 4.0), (h - 0.35, h), Mat::Paint, tint([0.46, 0.37, 0.28]));
        for e in [-4.05, 4.05] {
            a.block(b, (s0, s1), (e - 0.05, e + 0.05), (h, h + 1.1), Mat::Paint, Some(green));
        }
    }
    let (s0, s1) = (35.1, 110.1);
    let from = b.v.len();
    let arch = |u: f32, up: f32| WATER + 1.2 + (up - WATER - 1.2) * (1.0 - (u * 2.0 - 1.0).powi(2));
    for e in [-4.6, 4.6] {
        for k in 0..20 {
            let (u, w) = (k as f32 / 20.0, (k + 1) as f32 / 20.0);
            let p = |u: f32, up: f32| a.at(mix(s0, s1, u), e, arch(u, up));
            let n = v3(a.s, 0.0);
            beam(b, p(u, 7.4), p(w, 7.4), n, (0.24, 0.24), false, false);
            beam(b, p(u, 5.0), p(w, 5.0), n, (0.24, 0.24), false, false);
            beam(b, p(u, 7.4), p(w, 5.0), n, (0.1, 0.1), false, false);
            beam(b, p(u, 5.0), p(w, 7.4), n, (0.1, 0.1), false, false);
            // hangers, or posts where the arch runs below the way
            let h = y(mix(s0, s1, u));
            beam(b, p(u, 5.0).with_y(arch(u, 5.0).min(h)), p(u, 5.0).with_y(arch(u, 5.0).max(h)), n, (0.09, 0.09), false, false);
        }
    }
    for v in &mut b.v[from..] {
        (v.normal.w, v.uv) = (Mat::Paint as u8 as f32, green);
    }
    for s in [s0 - 2.0, s1 + 2.0] {
        a.block(b, (s - 2.0, s + 2.0), (-6.0, 6.0), (WATER - 3.5, y(s) - 0.35), Mat::Blocks, None);
    }
}

// ---- the small things ----

const CARS: [[f32; 3]; 7] = [[0.84, 0.85, 0.86], [0.84, 0.85, 0.86], [0.52, 0.54, 0.57], [0.08, 0.08, 0.10], [0.10, 0.10, 0.12], [0.30, 0.31, 0.34], [0.12, 0.20, 0.36]];

pub(super) fn car(b: &mut Build, c: Vec3, d: Vec2, seed: i32) {
    let r = |s: i32| hash3(seed, s, 77);
    let gloss = Some(vec2(pack(CARS[(r(1) * 6.99) as usize]), 0.5));
    let tall = if r(2) < 0.3 { 1.25 } else { 1.0 };
    let (u, w) = (v3(d, 0.0) * 2.05, v3(vec2(-d.y, d.x), 0.0) * 0.88);
    b.block(c + Vec3::Y * 0.02, u * 0.92, w * 0.9, 0.3, Mat::Paint, tint([0.05, 0.05, 0.05]));
    b.taper(c + Vec3::Y * 0.3, u, w, u * 0.95, w * 0.92, 0.58 * tall, Mat::Paint, gloss);
    b.taper(c + Vec3::Y * (0.3 + 0.58 * tall) - u * 0.1, u * 0.66, w * 0.86, u * 0.42, w * 0.7, 0.52, Mat::Paint, Some(vec2(pack([0.07, 0.08, 0.10]), 0.9)));
}

fn lamp(b: &mut Build, at: Vec3) {
    let dark = tint([0.10, 0.13, 0.12]);
    b.block(at - Vec3::Y * 0.4, Vec3::X * 0.14, Vec3::Z * 0.14, 1.4, Mat::Paint, dark);
    b.block(at + Vec3::Y, Vec3::X * 0.06, Vec3::Z * 0.06, 3.3, Mat::Paint, dark);
    b.taper(at + Vec3::Y * 4.3, Vec3::X * 0.16, Vec3::Z * 0.16, Vec3::X * 0.27, Vec3::Z * 0.27, 0.6, Mat::Paint, Some(vec2(pack([0.95, 0.88, 0.72]), 2.0)));
    b.taper(at + Vec3::Y * 4.9, Vec3::X * 0.3, Vec3::Z * 0.3, Vec3::X * 0.05, Vec3::Z * 0.05, 0.25, Mat::Paint, dark);
}

/// Long boats for looking at the town, moored or on their way: middle, the
/// way they point, half length.
const BOATS: [(f32, f32, f32, f32, f32); 9] = [
    (-150.0, -352.0, 1.0, 0.03, 26.0), (-240.0, -348.0, 1.0, -0.12, 22.0), (112.0, -362.0, 1.0, 0.0, 30.0), (238.0, -360.0, 1.0, 0.03, 28.0), (330.0, -350.0, 1.0, 0.16, 20.0),
    (-300.0, -405.0, 1.0, -0.06, 27.0), (610.0, -255.0, 0.78, 0.62, 24.0), (180.0, -476.0, -1.0, 0.0, 19.0), (-760.0, -215.0, 1.0, -0.03, 21.0),
];

fn boat(b: &mut Build, (x, z, dx, dz, l): (f32, f32, f32, f32, f32)) {
    let d = vec2(dx, dz).normalize_or(Vec2::X);
    let (u, w) = (v3(d, 0.0), v3(vec2(-d.y, d.x), 0.0));
    let c = Vec3::new(x, WATER - 0.6, z);
    let hull = Some(vec2(pack([0.86, 0.87, 0.87]), 0.2));
    b.taper(c, u * (l - 1.0), w * 2.9, u * l, w * 3.4, 1.9, Mat::Paint, hull);
    // a nose
    let f = c + u * (l - 0.02);
    b.taper(f + u * 1.4, u * 1.4, w * 1.9, u * 2.4, w * 1.0, 2.0, Mat::Paint, hull);
    b.taper(c + Vec3::Y * 1.9 - u * 1.5, u * (l - 4.0), w * 2.9, u * (l - 4.8), w * 2.5, 2.1, Mat::Paint, Some(vec2(pack([0.14, 0.20, 0.23]), 0.85)));
    b.block(c + Vec3::Y * 4.0 - u * 1.5, u * (l - 4.6), w * 2.6, 0.15, Mat::Paint, hull);
}

// ---- all of it ----

struct City {
    canvas: Arc<Canvas>,
}

impl Shape for City {
    fn solid(&self, r: &Relief, p: Vec3) -> f32 {
        r.at(p.x, p.z) - p.y
    }

    fn detailed(&self, _lo: Vec2, _hi: Vec2) -> bool {
        false
    }

    fn paint(&self, _r: &Relief, _x: f32, _z: f32) -> [f32; 2] {
        [1.0, 0.0]
    }

    fn green(&self, x: f32, z: f32) -> f32 {
        // mown
        if x.abs().max(z.abs()) > HALF { 0.0 } else { 0.16 * self.canvas.at(x, z)[LAWN] }
    }

    fn dust(&self, x: f32, z: f32) -> Option<f32> {
        let c = self.canvas.at(x, z);
        Some(0.05 * (c[ASPHALT] + c[PAVING]) + 0.62 * c[GRAVEL] + 0.10 * c[LAWN])
    }

    fn veil(&self, p: Vec3, sun: Vec3) -> f32 {
        veil(p, sun)
    }
}

/// The ground as it is drawn, on its coarse grid.
pub(super) fn ground_of(relief: &Relief, x: f32, z: f32) -> f32 {
    let (u, w) = ((x - relief.x0) / relief.cell, (z - relief.z0) / relief.cell);
    let (i, k) = ((u.max(0.0) as usize).min(relief.w - 2), (w.max(0.0) as usize).min(relief.d - 2));
    let (fu, fw) = ((u - i as f32).min(1.0), (w - k as f32).min(1.0));
    let at = |i: usize, k: usize| relief.h[k * relief.w + i];
    if fu + fw <= 1.0 {
        at(i, k) + (at(i + 1, k) - at(i, k)) * fu + (at(i, k + 1) - at(i, k)) * fw
    } else {
        at(i + 1, k + 1) + (at(i, k + 1) - at(i + 1, k + 1)) * (1.0 - fu) + (at(i + 1, k) - at(i + 1, k + 1)) * (1.0 - fw)
    }
}

pub fn plan() -> Plan {
    let mut relief = Relief::load(PARIS);
    let j = read_json(PARIS);
    // level ground for the start
    for (k, h) in relief.h.iter_mut().enumerate() {
        let q = vec2(relief.x0 + (k % relief.w) as f32 * relief.cell, relief.z0 + (k / relief.w) as f32 * relief.cell);
        *h = mix(*h, 1.9, smooth(13.0, 7.0, q.distance(PAD.0)));
    }
    let ground = |x: f32, z: f32| ground_of(&relief, x, z);
    let canvas = painted(&j);
    let houses: Vec<Vec<f32>> = list(&j["houses"]).iter().map(floats).filter(|h| h.len() >= 13 && (h.len() - 4) % 3 == 0).collect();
    let quays: Vec<Quay> = ["quays", "banks"].iter().flat_map(|k| list(&j[*k])).map(|q| Quay::read(&floats(q))).filter(|q| q.p.len() > 1).collect();
    // the way one walks on: ground, or a quay
    let level = |x: f32, z: f32| {
        let g = ground(x, z);
        quays.iter().filter_map(|q| q.at(vec2(x, z))).fold(g, f32::max)
    };

    let mut b = Build::default();
    tower(&mut b, ground);
    let from = b.v.len();
    for q in &quays {
        q.build(&mut b);
    }
    // (their tops are ground: paving, roads and lawns from the picture)
    for v in &mut b.v[from..] {
        if v.normal.w < 0.5 {
            v.color = [255, 255, 255, 0];
        }
    }
    bridges(&mut b);
    metro(&mut b, &level);
    for (k, h) in houses.iter().enumerate() {
        building(&mut b, h, k as i32);
    }
    for f in BOATS {
        boat(&mut b, f);
    }

    // ---- basins ----
    for p in list(&j["basins"]).iter().map(pairs).filter(|p| p.len() > 2) {
        let p = ring(p);
        let small = p.len() < 60;
        let y = |q: Vec2| ground(q.x, q.y) + 0.35;
        let flat = p.iter().map(|q| y(*q)).fold(f32::MIN, f32::max);
        // the fountains fall towards the river in steps: one slope for them
        let steps = p.iter().map(|q| y(*q)).fold(f32::MAX, f32::min) < flat - 1.6;
        let n = p.len() as f32;
        let (mz, my) = (p.iter().map(|q| q.y).sum::<f32>() / n, p.iter().map(|q| y(*q)).sum::<f32>() / n);
        let fall = p.iter().map(|q| (q.y - mz) * (y(*q) - my)).sum::<f32>() / p.iter().map(|q| (q.y - mz).powi(2)).sum::<f32>().max(1.0);
        let at = |q: Vec2| v3(q, if steps { my + 0.25 + fall * (q.y - mz) } else { flat });
        for t in triangles(&p) {
            let i = t.map(|i| b.vert(at(p[i]), Vec3::Y, vec2(p[i].x * 0.4, 0.2), Mat::River));
            b.ghost.push(i);
        }
        for i in 0..p.len() {
            let (q, r) = (p[i], p[(i + 1) % p.len()]);
            if small && q.distance(r) > 0.3 {
                let d = (r - q) * 0.5;
                let w = vec2(-d.y, d.x).normalize_or_zero() * 0.3;
                let c = at(q).lerp(at(r), 0.5);
                b.block(c - Vec3::Y * 1.2, v3(d, 0.0), v3(w, 0.0), 1.45, Mat::Blocks, None);
            }
        }
    }

    // ---- the streets beyond, only to look at ----
    let far = Relief::load("ParisSeine_far");
    let solid = b.t.len();
    for (k, h) in list(&j["blocks"]).iter().map(floats).filter(|h| h.len() > 6).enumerate() {
        let p = points(&h[1..]);
        let foot = p.iter().map(|q| far.at(q.x, q.y)).sum::<f32>() / p.len() as f32;
        let tall = h[0].clamp(5.0, 40.0);
        let c = code((hash3(k as i32, 1, 3) * 7.99) as i32, HOUSE, tall);
        for i in 0..p.len() {
            let (q, s) = (p[i], p[(i + 1) % p.len()]);
            let uv = |y: f32| vec2(c, y);
            b.quad([v3(q, foot - 8.0), v3(s, foot - 8.0), v3(s, foot + tall), v3(q, foot + tall)], [uv(-8.0), uv(-8.0), uv(tall), uv(tall)], Mat::Stone);
        }
        for t in triangles(&p) {
            b.tri(t.map(|i| v3(p[i], foot + tall)), [vec2(c, 60.0); 3], Mat::Zinc);
        }
    }
    for h in list(&j["towers"]).iter().map(floats).filter(|h| h.len() == 6) {
        let u = Vec2::from_angle(h[4]);
        let foot = far.at(h[0], h[1]) - 5.0;
        let c = code(3, MODERN, h[5]);
        let (u, w) = (v3(u, 0.0) * h[2], v3(vec2(-u.y, u.x), 0.0) * h[3]);
        let o = Vec3::new(h[0], foot, h[1]);
        for (n, e) in [(u, w), (w, -u), (-u, -w), (-w, u)] {
            let (p, q) = (o + n + e, o + n - e);
            let up = Vec3::Y * (h[5] + 5.0);
            b.quad([p, q, q + up, p + up], [vec2(c, 0.0), vec2(c, 0.0), vec2(c, h[5]), vec2(c, h[5])], Mat::Stone);
        }
        let up = o + Vec3::Y * (h[5] + 5.0);
        b.quad([up - u - w, up - u + w, up + u + w, up + u - w], [vec2(c, 60.0); 4], Mat::Zinc);
    }
    let rest = b.t.split_off(solid);
    b.ghost.extend(rest);

    // ---- cars along the kerbs, lamps ----
    let from = b.t.len();
    let near = |q: Vec2| q.x.abs() < 300.0 && q.y > -330.0 && q.y < 760.0 || q.length() < 420.0;
    let blocked = |q: Vec2| houses.iter().any(|h| {
        let n = (h.len() - 4) / 3;
        let p = &h[4..4 + 2 * n];
        (p[0] - q.x).abs() < 90.0 && (p[1] - q.y).abs() < 90.0 && points(p).windows(2).any(|w| along(w, q).0 < 1.6)
    });
    let mut seed = 0;
    let mut stand: Vec<Vec2> = Vec::new();
    for s in list(&j["streets"]).iter().map(floats).filter(|s| s.len() > 5 && s[0] < 0.5 && s[1] > 5.0) {
        let t = Track::new(points(&s[2..]));
        let mut at = 8.0;
        while at < t.len() - 7.0 {
            seed += 1;
            let (p, d) = t.at(at);
            let side = vec2(-d.y, d.x) * if seed % 2 == 0 { 1.0 } else { -1.0 };
            at += 5.6;
            let q = p + side * (s[1] * 0.5 - 1.0);
            if !near(q) || (q - MID).abs().max_element() < 72.0 {
                continue;
            }
            if hash3(seed, 1, 31) < 0.42 && stand.iter().all(|o| o.distance_squared(q) > 26.0) {
                stand.push(q);
                car(&mut b, v3(q, level(q.x, q.y) + 0.03), d, seed);
            } else if seed % 6 == 0 {
                let q = p + side * (s[1] * 0.5 + 0.7);
                if !blocked(q) {
                    lamp(&mut b, v3(q, level(q.x, q.y)));
                }
            }
        }
    }
    // rows of lamps along the park and across the bridge
    for k in 0..26 {
        for x in [-27.5, 27.5] {
            let z = -20.0 + k as f32 * 26.0;
            if !(170.0..230.0).contains(&z) {
                lamp(&mut b, Vec3::new(x, ground(x, z), z));
            }
        }
    }
    for k in 0..6 {
        for x in [-15.4, 14.0] {
            lamp(&mut b, Vec3::new(x, 2.69, -465.0 + k as f32 * 27.0));
        }
    }
    let some = b.t.split_off(from);
    b.fine.extend(some);

    // ---- trees where the survey has them ----
    let mut near: Vec<(f32, (Vec3, f32, Species))> = Vec::new();
    let mut woods = Vec::new();
    for (k, t) in floats(&j["trees"]).chunks_exact(3).enumerate() {
        let (q, h) = (vec2(t[0], t[1]), t[2].clamp(4.0, 26.0));
        let sp = if hash3(k as i32, 1, 5) < 0.006 { Species::Pine } else { Species::Broadleaf };
        // planted in rows, cut to size
        let rad = (h / sp.height_k()).min(4.3);
        let g = ground(q.x, q.y);
        let y = level(q.x, q.y);
        let p = v3(q, y - 0.15);
        if q.abs().max_element() > HALF - 8.0 || COURSES.iter().any(|c| !off_course(c, PAD, p, rad, h)) {
            continue;
        }
        if (y - g).abs() > 0.6 {
            woods.push((p, rad, rad * sp.height_k(), sp));
        } else {
            near.push((q.distance(vec2(0.0, 120.0)), (p, rad, sp)));
        }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, (p, r, sp)) in near.split_off(near.len().min(1150)) {
        woods.push((p, r, r * sp.height_k(), sp));
    }

    // heights with the houses on them, for light and shade
    let n = (2.0 * HALF / 2.0) as usize + 1;
    let mut roofs = Relief { w: n, d: n, x0: -HALF, z0: -HALF, cell: 2.0, h: Vec::with_capacity(n * n), near: None };
    for k in 0..n * n {
        roofs.h.push(ground((k % n) as f32 * 2.0 - HALF, (k / n) as f32 * 2.0 - HALF));
    }
    for h in &houses {
        let m = (h.len() - 4) / 3;
        let p = points(&h[4..4 + 2 * m]);
        let top = h[1] + h[2] + h[3] * 0.6;
        let (lo, hi) = p.iter().fold((Vec2::MAX, Vec2::MIN), |a, q| (a.0.min(*q), a.1.max(*q)));
        for k in ((lo.y + HALF) / 2.0).ceil() as usize..=((hi.y + HALF) / 2.0) as usize {
            for i in ((lo.x + HALF) / 2.0).ceil() as usize..=((hi.x + HALF) / 2.0) as usize {
                let q = vec2(i as f32 * 2.0 - HALF, k as f32 * 2.0 - HALF);
                let inside = (0..m).filter(|&e| {
                    let (a, c) = (p[e], p[(e + 1) % m]);
                    (a.y > q.y) != (c.y > q.y) && q.x < a.x + (c.x - a.x) * (q.y - a.y) / (c.y - a.y)
                });
                if i < n && k < n && inside.count() % 2 == 1 {
                    let r = &mut roofs.h[k * n + i];
                    *r = r.max(top);
                }
            }
        }
    }
    let map = canvas.bytes();
    Plan {
        relief,
        far,
        half: HALF,
        shape: Box::new(City { canvas: Arc::new(canvas) }),
        voxel: 2.0,
        steep: 99.0,
        build: b,
        caves: Vec::new(),
        trees: near.into_iter().map(|t| t.1).collect(),
        woods,
        sights: Vec::new(),
        water: vec![(Vec3::new(0.0, WATER - 0.5, -215.0), Vec3::new(2.0 * HALF, 1.0, 660.0), Color::new(0.10, 0.27, 0.24, 1.0))],
        stream: Vec::new(),
        stream_w: 0.0,
        pad: PAD,
        map,
        roofs: Some(roofs),
    }
}

/// Every course: the trees keep clear of all of them.
const COURSES: [&[(f32, f32, f32, u8)]; 4] = [DIVE, SEINE, MARS, ROOFS];

/// Up around the tower and down again, through the hole in its first floor.
pub const DIVE: &[(f32, f32, f32, u8)] = &[
    (0.0, 8.0, 190.0, 0),
    (0.0, 11.0, 110.0, 0),
    (12.0, 16.0, 30.0, 0),
    (56.0, 36.0, -40.0, 0),
    (86.0, 62.0, -112.0, 0),
    (80.0, 88.0, -190.0, 0),
    (28.0, 114.0, -232.0, 0),
    (-38.0, 140.0, -218.0, 0),
    (-62.0, 162.0, -158.0, 0),
    (-42.0, 180.0, -98.0, 0),
    (-36.0, 170.0, -44.0, 0),
    (-8.0, 157.0, -2.0, 0),
    (30.0, 141.0, -6.0, 0),
    (28.0, 122.0, -56.0, 0),
    (2.0, 100.0, -104.0, 0),
    (0.0, 43.0, -160.0, 0),
    (0.0, 24.0, -190.0, 0),
    (0.0, 12.0, -228.0, 0),
    (6.0, 9.0, -272.0, 0),
    (20.0, 9.0, -318.0, 0),
    (66.0, 13.0, -352.0, 0),
    (120.0, 22.0, -318.0, 0),
    (136.0, 28.0, -250.0, 0),
    (116.0, 20.0, -180.0, 0),
    (64.0, 13.0, -150.0, 0),
    (0.0, 13.0, -150.0, 0),
    (-64.0, 13.0, -150.0, 0),
    (-116.0, 22.0, -126.0, 0),
    (-112.0, 28.0, -50.0, 0),
    (-60.0, 20.0, 16.0, 0),
    (-14.0, 12.0, 66.0, 0),
    (0.0, 8.0, 130.0, 5),
];

/// Along the river and under three of its bridges; 3 m and more above the
/// water, as who restarts at a gate first drops a little.
pub const SEINE: &[(f32, f32, f32, u8)] = &[
    (0.0, 8.0, 190.0, 0),
    (0.0, 11.0, 110.0, 0),
    (0.0, 12.0, 20.0, 0),
    (0.0, 13.0, -86.0, 0),
    (0.0, 13.0, -222.0, 0),
    (20.0, 12.0, -278.0, 0),
    (78.0, 6.0, -332.0, 0),
    (142.0, -1.0, -392.0, 0),
    (232.0, -3.0, -408.0, 0),
    (330.0, -3.0, -394.0, 0),
    (410.0, -3.4, -372.0, 0),
    (466.0, -3.8, -355.0, 0),
    (530.0, -3.0, -326.0, 0),
    (606.0, 0.0, -296.0, 0),
    (676.0, 8.0, -262.0, 0),
    (722.0, 18.0, -206.0, 0),
    (694.0, 27.0, -150.0, 0),
    (616.0, 28.0, -172.0, 0),
    (520.0, 27.0, -240.0, 0),
    (420.0, 26.0, -292.0, 0),
    (310.0, 22.0, -330.0, 0),
    (200.0, 10.0, -368.0, 0),
    (100.0, -2.0, -390.0, 0),
    (29.0, -3.6, -396.2, 0),
    (-32.0, -3.6, -396.2, 0),
    (-130.0, -2.0, -398.0, 0),
    (-250.0, -2.0, -392.0, 0),
    (-370.0, -2.0, -380.0, 0),
    (-470.0, -3.0, -372.0, 0),
    (-546.0, -3.6, -370.0, 0),
    (-620.0, -2.0, -368.0, 0),
    (-710.0, 4.0, -366.0, 5),
];

/// Fast and wide: between the feet of the tower, over the gardens across
/// the river and back over the park.
pub const MARS: &[(f32, f32, f32, u8)] = &[
    (0.0, 8.0, 190.0, 0),
    (0.0, 11.0, 110.0, 0),
    (0.0, 13.0, 10.0, 0),
    (0.0, 13.0, -86.0, 0),
    (0.0, 13.0, -222.0, 0),
    (0.0, 16.0, -320.0, 0),
    (0.0, 22.0, -430.0, 0),
    (6.0, 32.0, -540.0, 0),
    (40.0, 39.0, -630.0, 0),
    (110.0, 48.0, -676.0, 0),
    (184.0, 53.0, -640.0, 0),
    (222.0, 52.0, -556.0, 0),
    (228.0, 46.0, -450.0, 0),
    (208.0, 36.0, -350.0, 0),
    (172.0, 36.0, -250.0, 0),
    (142.0, 36.0, -140.0, 0),
    (126.0, 32.0, -30.0, 0),
    (112.0, 28.0, 80.0, 0),
    (98.0, 26.0, 180.0, 0),
    (84.0, 26.0, 290.0, 0),
    (72.0, 25.0, 400.0, 0),
    (56.0, 23.0, 500.0, 0),
    (14.0, 21.0, 580.0, 0),
    (-44.0, 21.0, 590.0, 0),
    (-74.0, 22.0, 520.0, 0),
    (-72.0, 22.0, 410.0, 0),
    (-52.0, 17.0, 310.0, 0),
    (-20.0, 11.0, 220.0, 0),
    (0.0, 9.0, 120.0, 5),
];

/// Down the streets beside the park and back over the zinc roofs.
pub const ROOFS: &[(f32, f32, f32, u8)] = &[
    (0.0, 6.0, 200.0, 0),
    (-24.0, 9.0, 140.0, 0),
    (-66.0, 20.0, 74.0, 0),
    (-116.0, 22.0, 36.0, 0),
    (-150.0, 12.0, 34.0, 0),
    (-172.0, 8.0, 54.0, 0),
    (-174.0, 8.0, 120.0, 0),
    (-174.0, 8.0, 190.0, 0),
    (-174.0, 8.0, 262.0, 0),
    (-175.0, 11.0, 331.0, 0),
    (-207.0, 29.0, 335.0, 0),
    (-238.0, 38.0, 308.0, 0),
    (-226.0, 38.0, 240.0, 0),
    (-210.0, 38.0, 130.0, 0),
    (-190.0, 37.0, 30.0, 0),
    (-150.0, 30.0, -60.0, 0),
    (-112.0, 20.0, -128.0, 0),
    (-64.0, 13.0, -150.0, 0),
    (0.0, 13.0, -150.0, 0),
    (64.0, 13.0, -150.0, 0),
    (116.0, 24.0, -128.0, 0),
    (160.0, 35.0, -60.0, 0),
    (200.0, 38.0, 20.0, 0),
    (210.0, 38.0, 120.0, 0),
    (204.0, 36.0, 205.0, 0),
    (182.0, 21.0, 262.0, 0),
    (174.0, 9.0, 318.0, 0),
    (174.0, 8.0, 378.0, 0),
    (168.0, 10.0, 418.0, 0),
    (140.0, 13.0, 433.0, 0),
    (90.0, 14.0, 428.0, 0),
    (24.0, 9.0, 372.0, 5),
];

/// Walls and floors too thin for the columns of the server's map.
#[cfg(test)]
pub fn boxes() -> Vec<(Vec3, Vec3)> {
    let (mut b, relief) = (Build::default(), Relief::load(PARIS));
    tower(&mut b, |x, z| ground_of(&relief, x, z));
    b.boxes
}

/// Ways that must be free and spots that must not, for the tests.
#[cfg(test)]
pub fn probes() -> (Vec<(Vec3, Vec3)>, Vec<Vec3>) {
    let v = Vec3::new;
    (
        vec![
            // under the tower both ways
            (v(0.0, 14.0, -40.0), v(0.0, 14.0, -260.0)),
            (v(-120.0, 14.0, -150.0), v(120.0, 14.0, -150.0)),
            // down through the first floor
            (v(9.0, 104.0, -150.0), v(9.0, 5.0, -150.0)),
            // under the bridge
            (v(-60.0, -3.6, -397.5), v(60.0, -3.6, -397.5)),
        ],
        vec![v(0.0, FLOOR1 - 0.3, -150.0 + 20.0), v(0.0, 2.3, -400.0), v(0.0, FLOOR2 - 0.3, -138.0)],
    )
}
