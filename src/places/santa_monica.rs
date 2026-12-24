//! Santa Monica: a college between Pico Boulevard and Pearl Street, the low
//! houses around it, the freeway in its cut to the north, the ocean two and a
//! half kilometres to the south-west. x runs along Pico Boulevard to the
//! north-east, z to the south-east; heights are metres above the sports field.
use super::campus::{ring, triangles};
use super::paris::{car, ground_of, points, tint, v3, Axis, Canvas, ASPHALT, GRAVEL as EARTH, HALF, LAWN, PAVING};
use super::*;
use ::std::collections::HashMap;

const PAD: (Vec2, Vec2) = (vec2(-132.4, 120.0), vec2(-0.116, -0.993));

/// How far a tree has to stand from the line of a course: less than
/// elsewhere, or the avenues would lose theirs.
const ROOM: f32 = 5.5;

// ---- the ground ----

/// The picture from the converter, two bits a metre, with crisp streets on it.
fn painted(j: &serde_json::Value, bridges: &[Bridge]) -> Canvas {
    let mut c = Canvas::new(PAVING);
    let sheet = std::fs::read("data/places/SantaMonica_ground.png").ok().and_then(|b| Image::from_file_with_format(&b, None).ok());
    if let Some(s) = sheet.filter(|s| s.width > 64 && s.width == s.height) {
        let n = s.width as usize;
        c.each(|x, z| {
            let k = |v: f32| (((v + HALF) / (2.0 * HALF) * n as f32) as usize).min(n - 1);
            let p = &s.bytes[(k(z) * n + k(x)) * 4..][..3];
            if p[0] > 127 { ASPHALT } else if p[1] > 127 { PAVING } else if p[2] > 127 { EARTH } else { LAWN }
        });
    }
    let was = c.clone();
    let streets = streets(j);
    // walks beside the wider ones, behind a strip of green
    for s in streets.iter().filter(|s| s.0 < 0.5) {
        for e in [-1.0, 1.0] {
            c.band(&beside(&s.2, e * (s.1 * 0.5 + 2.6)), 1.5, PAVING);
        }
    }
    for s in &streets {
        // (walks and drives on the campus are in the picture already)
        for w in s.2.windows(2).filter(|w| s.0 < 0.5 || !campus((w[0] + w[1]) * 0.5)) {
            c.band(w, s.1, ASPHALT);
        }
    }
    // under the bridges runs the freeway, not the street
    for b in bridges {
        c.copy(&was, &b.corners(0.0));
    }
    c.soften();
    c
}

/// On the grounds of the college (`yard` in the shader).
fn campus(p: Vec2) -> bool {
    (p - vec2(-15.0, -10.0)).abs().cmplt(vec2(221.0, 176.0)).all()
}

pub(super) type Street = (f32, f32, Vec<Vec2>);

pub(super) fn streets(j: &serde_json::Value) -> Vec<Street> {
    list(&j["streets"]).iter().map(floats).filter(|s| s.len() > 5).map(|s| (s[0], s[1], points(&s[2..]))).collect()
}

/// The same line, moved sideways.
fn beside(p: &[Vec2], by: f32) -> Vec<Vec2> {
    (0..p.len())
        .map(|k| {
            let d = (p[(k + 1).min(p.len() - 1)] - p[k.saturating_sub(1)]).normalize_or(Vec2::X);
            p[k] + vec2(-d.y, d.x) * by
        })
        .collect()
}

// ---- the sports field ----

/// Its middle, and the way it points: to the south goal.
const FIELD: (Vec2, Vec2) = (vec2(-137.6, 75.4), vec2(0.1159, 0.9933));

/// Across and along the field (`f` in the shader).
fn on_field(p: Vec2) -> Vec2 {
    let q = p - FIELD.0;
    vec2(q.dot(vec2(FIELD.1.y, -FIELD.1.x)), q.dot(FIELD.1))
}

/// Turf 0, track 1, nothing 2; the shader has the same sums.
fn sports(p: Vec2) -> u8 {
    let f = on_field(p);
    let q = f.abs() - vec2(35.5, 59.0) + 10.0;
    if q.max(Vec2::ZERO).length() + q.max_element().min(0.0) < 10.0 {
        0
    } else if f.x > -45.6 && f.x < 48.0 && p.y > -10.0 && (f.y < 41.0 || vec2(f.x, f.y - 41.0).length() < 45.6) {
        1
    } else {
        2
    }
}

fn stadium(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let steel = tint([0.62, 0.64, 0.66]);
    let bench = tint([0.45, 0.50, 0.55]);
    // the stand: rows of benches climb away from the field, open underneath
    let (front, back) = ([vec2(-192.6, 32.0), vec2(-183.0, 131.5)], [vec2(-213.6, 34.0), vec2(-203.6, 133.0)]);
    let rows = 16;
    for k in 0..rows {
        let at = |t: f32| (front[0].lerp(back[0], t), front[1].lerp(back[1], t));
        let ((p, q), (r, s)) = (at(k as f32 / rows as f32), at((k + 1) as f32 / rows as f32));
        let y = mix(0.2, 9.4, k as f32 / (rows - 1) as f32);
        let a = Axis::new((p + r) * 0.5, (q + s) * 0.5);
        let (l, w) = (a.o.distance((q + s) * 0.5), p.distance(r) * 0.5);
        a.block(b, (0.0, l), (-w, w), (y - 0.12, y), Mat::Paint, tint([0.50, 0.53, 0.56]));
        a.block(b, (0.0, l), (-0.16, 0.16), (y + 0.02, y + 0.42), Mat::Paint, bench);
        a.block(b, (0.0, l), (-w - 0.03, -w + 0.03), (y - 0.62, y), Mat::Paint, steel);
    }
    // posts and girders under it, a rail around it
    for k in 0..=12 {
        let t = k as f32 / 12.0;
        let (p, q) = (front[0].lerp(front[1], t), back[0].lerp(back[1], t));
        for (u, top) in [(0.35f32, 2.8), (0.68, 5.9), (0.98, 8.7)] {
            let c = p.lerp(q, u);
            let g = ground(c.x, c.y);
            b.block(v3(c, g - 0.3), Vec3::X * 0.14, Vec3::Z * 0.14, top - g + 0.3, Mat::Paint, steel);
        }
        super::paris::beam(b, v3(p, -0.3), v3(q, 8.9), Vec3::Y, (0.12, 0.2), false, false);
    }
    let a = Axis::new(back[0], back[1]);
    let l = back[0].distance(back[1]);
    for y in [10.0, 10.5, 11.0] {
        a.block(b, (0.0, l), (-0.04, 0.04), (y - 0.04, y + 0.04), Mat::Paint, steel);
    }
    for k in 0..=33 {
        let s = k as f32 / 33.0 * l;
        a.block(b, (s - 0.04, s + 0.04), (-0.04, 0.04), (9.3, 11.0), Mat::Paint, steel);
    }
    // the cabin for the reporters stands on its upper edge
    a.block(b, (41.0, 53.0), (0.3, 3.4), (8.6, 11.9), Mat::Paint, tint([0.74, 0.78, 0.80]));
    a.block(b, (41.5, 52.5), (0.22, 0.32), (10.2, 11.4), Mat::Paint, Some(vec2(pack([0.10, 0.14, 0.17]), 0.8)));
    // four masts with floodlights
    for (x, z, h) in [(-101.2, 10.2, 30.8), (-192.2, 27.0, 30.7), (-87.2, 126.8, 30.8), (-179.2, 132.8, 31.3)] {
        let (p, g) = (vec2(x, z), ground(x, z));
        b.round(v3(p, g - 0.4), &[(0.0, 0.34), (h * 0.5, 0.25), (h + 0.4, 0.15)], 8, Mat::Paint, steel.unwrap_or_default());
        let look = (FIELD.0 - p).normalize_or(Vec2::X);
        let side = v3(vec2(-look.y, look.x), 0.0);
        for (k, n) in [(0, 5), (1, 5), (2, 4)] {
            let y = g + h - 0.5 - k as f32 * 1.15;
            b.block(v3(p, y - 0.1), side * 2.5, v3(look, 0.0) * 0.07, 0.14, Mat::Paint, steel);
            for i in 0..n {
                let o = v3(p, y - 0.05) + side * ((i as f32 - (n - 1) as f32 * 0.5) * 1.05) + v3(look, 0.0) * 0.32;
                b.block(o, side * 0.30, v3(look, 0.0) * 0.22, 0.52, Mat::Paint, tint([0.30, 0.31, 0.33]));
                b.block(o + v3(look, 0.0) * 0.23, side * 0.27, v3(look, 0.0) * 0.02, 0.48, Mat::Paint, Some(vec2(pack([0.94, 0.94, 0.88]), 2.0)));
            }
        }
    }
    // goals: a post with a fork
    for s in [-1.0f32, 1.0] {
        let p = FIELD.0 + FIELD.1 * (s * 55.6);
        let g = ground(p.x, p.y);
        let yellow = tint([0.86, 0.84, 0.80]);
        let side = vec2(FIELD.1.y, -FIELD.1.x);
        b.block(v3(p, g - 0.3), Vec3::X * 0.09, Vec3::Z * 0.09, 3.35, Mat::Paint, yellow);
        b.block(v3(p, g + 3.05), v3(side, 0.0) * 3.56, v3(FIELD.1, 0.0) * 0.06, 0.12, Mat::Paint, yellow);
        for e in [-3.5, 3.5] {
            b.block(v3(p + side * e, g + 3.05), Vec3::X * 0.06, Vec3::Z * 0.06, 6.1, Mat::Paint, yellow);
        }
    }
}

fn pools(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    for p in [
        vec![vec2(-228.0, -135.2), vec2(-203.4, -136.6), vec2(-201.0, -105.4), vec2(-207.6, -105.0), vec2(-208.0, -109.6), vec2(-224.8, -109.0)],
        vec![vec2(-220.6, -76.4), vec2(-192.0, -79.4), vec2(-191.6, -73.4), vec2(-197.4, -72.8), vec2(-192.2, -29.0), vec2(-215.2, -26.0)],
    ] {
        let p = ring(p);
        let y = p.iter().map(|q| ground(q.x, q.y)).fold(f32::MIN, f32::max) + 0.10;
        for t in triangles(&p) {
            let i = t.map(|i| b.vert(v3(p[i], y), Vec3::Y, p[i] * 0.4, Mat::River));
            b.ghost.push(i);
        }
        for i in 0..p.len() {
            let a = Axis::new(p[i], p[(i + 1) % p.len()]);
            a.block(b, (-0.9, p[i].distance(p[(i + 1) % p.len()]) + 0.9), (-0.05, 0.95), (y - 1.2, y + 0.07), Mat::Paint, tint([0.80, 0.80, 0.77]));
        }
    }
}

// ---- houses ----

/// What a roof is like without the sun that shone on the photograph.
pub(super) fn matter(c: [f32; 3]) -> [f32; 3] {
    c.map(|v| (v / 255.0).powf(1.45) * 0.80)
}

/// Tone, style and height of the eaves in one number, as `paris::code`.
pub(super) fn code(tone: i32, style: i32, eave: f32) -> f32 {
    super::paris::code(tone, style, eave)
}

const HOME: i32 = 0;
const FLATS: i32 = 1;
const SHED: i32 = 2;
const HALL: i32 = 3;
const BLANK: i32 = 4;
const FINS: i32 = 5;
const SHOP: i32 = 6;
const GLASS: i32 = 7;

/// One rectangle of a house out of the survey: middle, half sizes, the way
/// its ridge runs, height of the eaves, rise of the roof, hipped or not.
pub(super) struct House {
    pub c: Vec2,
    pub half: Vec2,
    pub u: Vec2,
    pub eave: f32,
    pub rise: f32,
    pub hip: bool,
    pub tone: [f32; 3],
    /// may have a shop front
    pub shop: bool,
}

impl House {
    fn corners(&self, k: f32) -> [Vec2; 4] {
        let (u, w) = (self.u * (self.half.x - k), vec2(-self.u.y, self.u.x) * (self.half.y - k));
        [self.c - u + w, self.c + u + w, self.c + u - w, self.c - u - w]
    }

    pub fn build(&self, b: &mut Build, ground: &dyn Fn(f32, f32) -> f32, seed: i32) {
        let small = self.half.min_element();
        // walls stand back under the eaves
        let back = if self.rise > 0.0 { (small * 0.2).min(0.45) } else { 0.0 };
        let p = self.corners(back);
        let g = p.map(|q| ground(q.x, q.y));
        let (lo, foot) = (g.iter().copied().fold(f32::MAX, f32::min), g.iter().sum::<f32>() / 4.0);
        let tall = self.eave - foot;
        let r = |s: i32| hash3(seed, s, 57);
        let style = if self.half.x * self.half.y < 13.0 || tall < 2.3 {
            SHED
        } else if self.shop && self.rise == 0.0 && self.half.max_element() > 6.0 {
            SHOP
        } else if tall > 5.2 || self.half.max_element() > 13.0 {
            FLATS
        } else {
            HOME
        };
        let k = code((r(1) * 7.99) as i32, style, tall.max(1.0));
        let uv = |y: f32| vec2(k, y - foot);
        let top = if self.rise > 0.0 { self.eave - 0.1 } else { self.eave };
        for i in 0..4 {
            let (q, s) = (p[i], p[(i + 1) % 4]);
            b.quad([v3(q, lo - 0.5), v3(s, lo - 0.5), v3(s, top), v3(q, top)], [uv(lo - 0.5), uv(lo - 0.5), uv(top), uv(top)], Mat::Stone);
        }
        if self.c.length() < 480.0 && (style == HOME || style == FLATS) {
            let from = b.t.len();
            self.dress(b, p, foot, style, &r);
            let some = b.t.split_off(from);
            b.fine.extend(some);
        }
        let c = vec2(pack(self.tone), 0.0);
        let q = self.corners(0.0);
        if self.rise == 0.0 {
            b.flat([v3(q[0], self.eave), v3(q[1], self.eave), v3(q[2], self.eave), v3(q[3], self.eave)], Mat::Paint, c);
            // a low wall around larger ones, machines for the air on them
            if small > 5.0 && self.c.length() < 640.0 {
                let from = b.t.len();
                for i in 0..4 {
                    let a = Axis::new(q[i], q[(i + 1) % 4]);
                    a.block(b, (0.0, q[i].distance(q[(i + 1) % 4])), (-0.12, 0.12), (self.eave, self.eave + 0.4), Mat::Paint, tint([0.72, 0.70, 0.66]));
                }
                for n in 0..(self.half.x * self.half.y / 45.0).min(4.0) as i32 {
                    let o = self.c + self.u * (self.half.x * (r(n + 9) * 1.3 - 0.65)) + vec2(-self.u.y, self.u.x) * (self.half.y * (r(n + 19) * 1.3 - 0.65));
                    b.block(v3(o, self.eave), v3(self.u, 0.0) * (0.5 + 0.6 * r(n + 29)), v3(vec2(-self.u.y, self.u.x), 0.0) * 0.5, 0.8 + 0.4 * r(n), Mat::Paint, tint([0.62, 0.63, 0.63]));
                }
                let some = b.t.split_off(from);
                b.fine.extend(some);
            }
            return;
        }
        // the ridge; a hipped one is shorter
        let run = if self.hip { (self.half.x - self.half.y).max(0.0) } else { self.half.x };
        let up = self.eave + self.rise;
        let (e, f) = (v3(self.c - self.u * run, up), v3(self.c + self.u * run, up));
        let at = q.map(|q| v3(q, self.eave));
        let side = |b: &mut Build, p: [Vec3; 4]| {
            if p[2].distance_squared(p[3]) < 0.01 { b.tri([p[0], p[1], p[2]], [c; 3], Mat::Roof) } else { b.quad(p, [c; 4], Mat::Roof) }
        };
        side(b, [at[0], at[1], f, e]);
        side(b, [at[2], at[3], e, f]);
        // underneath
        b.flat([at[0], at[3], at[2], at[1]], Mat::Paint, vec2(pack([0.66, 0.63, 0.58]), 0.0));
        for (x, y, o) in [(at[1], at[2], f), (at[3], at[0], e)] {
            if self.hip {
                b.tri([x, y, o], [c; 3], Mat::Roof);
            } else {
                b.tri([x, y, o], [vec2(k, 4.0); 3], Mat::Stone);
            }
        }
    }
}

impl House {
    /// Porches and chimneys of small houses, galleries of flats.
    fn dress(&self, b: &mut Build, p: [Vec2; 4], foot: f32, style: i32, r: &dyn Fn(i32) -> f32) {
        let white = tint([0.80, 0.78, 0.73]);
        // (the corners run so that the outside is to the left of each wall)
        let i = (r(41) * 3.99) as usize;
        let (q, s) = (p[i], p[(i + 1) % 4]);
        let (a, l) = (Axis::new(q, s), q.distance(s));
        let e = if (a.o + a.d * (l * 0.5) + a.s - self.c).length_squared() > (a.o + a.d * (l * 0.5) - self.c).length_squared() { 1.0 } else { -1.0 };
        let out = |x: f32, y: f32| ((x * e).min(y * e), (x * e).max(y * e));
        if style == HOME {
            if r(42) < 0.55 && l > 6.0 && self.eave - foot > 2.5 {
                let m = l * (0.35 + 0.3 * r(43));
                let w = 1.3 + 0.9 * r(44);
                a.block(b, (m - w, m + w), out(0.0, 1.7), (foot + 2.36, foot + 2.52), Mat::Paint, Some(vec2(pack(self.tone), 0.0)));
                for k in [m - w + 0.12, m + w - 0.12] {
                    a.block(b, (k - 0.07, k + 0.07), out(1.5, 1.64), (foot - 0.3, foot + 2.36), Mat::Paint, white);
                }
                a.block(b, (m - w, m + w), out(0.0, 1.8), (foot - 0.4, foot + 0.16), Mat::Paint, tint([0.55, 0.53, 0.49]));
            }
            if r(45) < 0.40 && self.rise > 0.5 {
                let o = self.c + self.u * (self.half.x * (r(46) - 0.5)) + vec2(-self.u.y, self.u.x) * (self.half.y * 0.45);
                b.block(v3(o, self.eave - 0.3), v3(self.u, 0.0) * 0.38, v3(vec2(-self.u.y, self.u.x), 0.0) * 0.32, self.rise + 1.3, Mat::Paint, tint([0.44, 0.29, 0.22]));
            }
            return;
        }
        let tall = self.eave - foot;
        if tall > 5.2 && l > 9.0 && r(47) < 0.6 {
            let n = (tall / 2.9).round().max(1.0);
            for f in 1..n as i32 {
                let y = foot + tall / n * f as f32;
                a.block(b, (0.6, l - 0.6), out(0.0, 1.25), (y - 0.18, y), Mat::Paint, tint([0.66, 0.64, 0.59]));
                a.block(b, (0.6, l - 0.6), out(1.19, 1.25), (y + 0.92, y + 1.0), Mat::Paint, tint([0.30, 0.30, 0.31]));
                for k in 0..=(l / 2.4) as i32 {
                    let s = (0.65 + k as f32 * 2.4).min(l - 0.65);
                    a.block(b, (s - 0.03, s + 0.03), out(1.19, 1.25), (y, y + 0.95), Mat::Paint, tint([0.30, 0.30, 0.31]));
                }
            }
        }
    }
}

/// Holes become part of the outline by cuts to them, the nearest one first.
fn joined(mut p: Vec<Vec2>, holes: &[Vec<Vec2>]) -> Vec<Vec2> {
    let mut left: Vec<Vec<Vec2>> = holes
        .iter()
        .map(|h| {
            let mut h = ring(h.clone());
            h.reverse();
            h
        })
        .collect();
    while !left.is_empty() {
        let mut best = (f32::MAX, 0, 0, 0);
        for (n, h) in left.iter().enumerate() {
            for (i, a) in p.iter().enumerate() {
                for (k, c) in h.iter().enumerate() {
                    let d = a.distance_squared(*c);
                    if d < best.0 {
                        best = (d, n, i, k);
                    }
                }
            }
        }
        let (_, n, i, k) = best;
        let h = left.remove(n);
        let mut way: Vec<Vec2> = h[k..].iter().chain(&h[..=k]).copied().collect();
        way.push(p[i]);
        p.splice(i + 1..i + 1, way);
    }
    p
}

/// Ear clipping for outlines that touch themselves where they were cut.
fn ears(p: &[Vec2]) -> Vec<[Vec2; 3]> {
    let mut left = p.to_vec();
    let mut out = Vec::new();
    let turn = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);
    while left.len() > 3 {
        let n = left.len();
        let at = |k: usize| [left[(k + n - 1) % n], left[k], left[(k + 1) % n]];
        let free = |[a, b, c]: [Vec2; 3]| !left.iter().any(|&q| q != a && q != b && q != c && turn(a, b, q) <= 0.0 && turn(b, c, q) <= 0.0 && turn(c, a, q) <= 0.0);
        // the best shaped one; what has no area may always go
        let k = (0..n)
            .filter_map(|k| {
                let [a, b, c] = at(k);
                let t = turn(a, b, c);
                let long = a.distance(b).max(b.distance(c)).max(c.distance(a)).max(1e-3);
                (t < -1e-4 && free([a, b, c])).then_some((k, -t / (long * long))).or((t.abs() <= 1e-4).then_some((k, 9.0)))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(0, |k| k.0);
        let t = at(k);
        if turn(t[0], t[1], t[2]) < -1e-4 {
            out.push(t);
        }
        left.remove(k);
    }
    out.push([left[0], left[1], left[2]]);
    out
}

/// A level of a campus building: outline, light wells, height, colour.
struct Level {
    y: f32,
    tone: [f32; 3],
    p: Vec<Vec2>,
    holes: Vec<Vec<Vec2>>,
}

impl Level {
    fn read(v: &serde_json::Value) -> Option<Level> {
        let a = list(v);
        let n = |k: usize| a.get(k).and_then(|v| v.as_f64()).map(|v| v as f32);
        let mut l = a.get(4..)?.iter().map(|p| points(&floats(p))).filter(|p| p.len() > 2);
        Some(Level { y: n(0)?, tone: matter([n(1)?, n(2)?, n(3)?]), p: ring(l.next()?), holes: l.collect() })
    }

    fn mid(&self) -> Vec2 {
        self.p.iter().sum::<Vec2>() / self.p.len() as f32
    }

    fn holds(&self, q: Vec2) -> bool {
        let odd = |p: &[Vec2]| {
            (0..p.len()).filter(|&i| {
                let (a, c) = (p[i], p[(i + 1) % p.len()]);
                (a.y > q.y) != (c.y > q.y) && q.x < a.x + (c.x - a.x) * (q.y - a.y) / (c.y - a.y)
            })
            .count()
                % 2
                == 1
        };
        odd(&self.p) && !self.holes.iter().any(|h| odd(h))
    }

    /// Top or underside of a slab in its shape.
    fn sheet(&self, b: &mut Build, y: f32, up: bool, uv: Vec2) {
        let p = joined(self.p.clone(), &self.holes);
        let mut todo = ears(&p);
        while let Some(t) = todo.pop() {
            // small ones on top, as the light is worked out at their corners
            let k = (0..3).max_by(|&i, &k| t[i].distance_squared(t[(i + 1) % 3]).total_cmp(&t[k].distance_squared(t[(k + 1) % 3]))).unwrap_or(0);
            let (a, c, d) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            if up && a.distance(c) > 5.0 {
                let m = (a + c) * 0.5;
                todo.extend([[a, m, d], [m, c, d]]);
                continue;
            }
            let [a, c, d] = [a, c, d].map(|q| v3(q, y));
            b.tri(if up { [a, c, d] } else { [a, d, c] }, [uv; 3], Mat::Paint);
        }
    }

    fn sides(&self, b: &mut Build, y: (f32, f32), uv: impl Fn(f32) -> Vec2, m: Mat) {
        let mut turn = |p: &[Vec2]| {
            for i in 0..p.len() {
                let (q, s) = (p[i], p[(i + 1) % p.len()]);
                b.quad([v3(q, y.0), v3(s, y.0), v3(s, y.1), v3(q, y.1)], [uv(y.0), uv(y.0), uv(y.1), uv(y.1)], m);
            }
        };
        turn(&self.p);
        for h in &self.holes {
            let mut h = ring(h.clone());
            h.reverse();
            turn(&h);
        }
    }

    fn build(&self, b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
        let g: Vec<f32> = self.p.iter().map(|q| ground(q.x, q.y)).collect();
        let (lo, foot) = (g.iter().copied().fold(f32::MAX, f32::min), g.iter().sum::<f32>() / g.len() as f32);
        let tall = self.y - foot;
        let (style, tone) = if tall < 3.0 { (BLANK, 0) } else { self.kind() };
        let k = code(tone, style, tall.max(1.0));
        self.sides(b, (lo - 0.5, self.y), |y| vec2(k, y - foot), Mat::Stone);
        self.sheet(b, self.y, true, vec2(pack(self.tone), 0.0));
        // the edge of the roof stands up a little
        if self.p.len() < 40 && tall > 3.0 && style != FINS {
            let from = b.t.len();
            for i in 0..self.p.len() {
                let (q, s) = (self.p[i], self.p[(i + 1) % self.p.len()]);
                if q.distance(s) > 1.5 {
                    Axis::new(q, s).block(b, (0.0, q.distance(s)), (0.0, 0.25), (self.y - 0.2, self.y + 0.45), Mat::Paint, tint([0.82, 0.81, 0.78]));
                }
            }
            let some = b.t.split_off(from);
            b.fine.extend(some);
        }
    }

    /// What its fronts are made of: a guess that fits its use and shape.
    fn kind(&self) -> (i32, i32) {
        let m = self.mid();
        let near = |x: f32, z: f32, r: Vec2| (m - vec2(x, z)).abs().cmple(r).all();
        if m.distance(vec2(125.0, 125.0)) < 45.0 {
            (FINS, 0)
        } else if near(154.0, -121.0, vec2(44.0, 48.0)) {
            (GLASS, 0)
        } else if near(15.0, 98.0, vec2(30.0, 72.0)) {
            (GLASS, if m.y > 128.0 { 2 } else { 1 })
        } else if near(-62.0, 60.0, vec2(34.0, 34.0)) {
            (BLANK, 0)
        } else if near(-57.0, 134.0, vec2(34.0, 36.0)) {
            (BLANK, 1)
        } else if near(74.0, -70.0, vec2(34.0, 34.0)) {
            (BLANK, 2)
        } else if self.p[0].x < -225.0 || m.y > 190.0 && m.x > 0.0 {
            (HOME, 0)
        } else if near(-137.0, -98.0, vec2(42.0, 26.0)) || near(-62.0, 12.0, vec2(34.0, 22.0)) {
            (HALL, 2)
        } else if near(-16.0, -56.0, vec2(24.0, 48.0)) {
            (HALL, 3)
        } else if near(88.0, 14.0, vec2(42.0, 46.0)) {
            (HALL, 1)
        } else if near(164.0, 44.0, vec2(36.0, 68.0)) {
            (HALL, 4)
        } else if near(160.0, -46.0, vec2(36.0, 26.0)) {
            (HALL, 5)
        } else {
            (HALL, 0)
        }
    }

    /// What stands out from the walls: a plinth, blades against the sun, fins,
    /// piers, one entrance under a roof, a tower with stairs.
    fn dress(&self, b: &mut Build, ground: &dyn Fn(f32, f32) -> f32, all: &[Level]) {
        let (style, tone) = self.kind();
        let foot = self.p.iter().map(|q| ground(q.x, q.y)).sum::<f32>() / self.p.len() as f32;
        let tall = self.y - foot;
        if tall < 3.4 || style == HOME || style == FINS {
            return;
        }
        let gray = |v: f32| tint([0.64 * v, 0.62 * v, 0.57 * v]);
        let metal = tint([0.66, 0.67, 0.67]);
        let sun = vec2(-0.90, -0.40);
        // free stretches of wall, and from which height on
        let mut free: Vec<(Axis, f32, f32)> = Vec::new();
        for i in 0..self.p.len() {
            let (q, s) = (self.p[i], self.p[(i + 1) % self.p.len()]);
            let l = q.distance(s);
            // (backwards, so that what lies before the wall is negative)
            let a = Axis::new(s, q);
            if l < 6.0 || self.holds(a.o + a.d * (l * 0.5) - a.s * 0.6) {
                continue;
            }
            let mut low = f32::MIN;
            for t in [0.05f32, 0.3, 0.5, 0.7, 0.95] {
                let o = a.o + a.d * (l * t) - a.s * 1.2;
                low = all.iter().filter(|k| !std::ptr::eq(*k, self) && k.holds(o)).map(|k| k.y).fold(low.max(ground(o.x, o.y)), f32::max);
            }
            if low < self.y - 3.0 {
                free.push((a, l, low));
            }
        }
        let floors = (tall / if style == GLASS { 4.4 } else { 4.3 }).round().max(1.0);
        let high = (tall / floors).max(3.0);
        for (a, l, low) in &free {
            let onto = |y0: f32, y1: f32| (y0.max(*low), y1);
            let grounded = *low < foot + 2.5;
            if grounded {
                a.block(b, (-0.05, l + 0.05), (-0.07, 0.0), (*low - 0.4, low + 0.45), Mat::Paint, gray(0.72));
            }
            if style == BLANK {
                // broad panels, some of them set forward
                let mut s = 2.75;
                while s < l - 2.0 {
                    a.block(b, (s - 0.2, s + 0.2), (-0.18, 0.0), onto(foot, self.y - 0.3), Mat::Paint, gray(if tone == 2 { 0.86 } else { 1.12 }));
                    s += 5.5;
                }
                continue;
            }
            let facing = (-a.s).dot(sun);
            for f in 0..floors as i32 {
                let y = foot + high * (f + 1) as f32 - if style == GLASS { 0.30 } else { 0.80 };
                if y < low + 2.0 || y > self.y - 0.2 {
                    continue;
                }
                if style == GLASS || tone < 2 || tone > 3 {
                    if facing > 0.25 {
                        a.block(b, (0.4, l - 0.4), (-if style == GLASS { 1.0 } else { 0.7 }, 0.0), (y, y + 0.09), Mat::Paint, metal);
                    } else if style != GLASS {
                        a.block(b, (0.2, l - 0.2), (-0.16, 0.0), (y, y + 0.16), Mat::Paint, gray(1.2));
                    }
                }
            }
            if tone == 2 && style == HALL {
                let n = (l / 6.0).floor().max(1.0);
                for k in 0..=n as i32 {
                    let s = k as f32 * l / n;
                    a.block(b, (s - 0.28, s + 0.28), (-0.42, 0.0), onto(foot - 0.4, self.y + 0.1), Mat::Paint, gray(0.96));
                }
            } else if style == GLASS && facing < 0.0 {
                let n = (l / 3.2).floor().max(1.0);
                for k in 0..=n as i32 {
                    let s = k as f32 * l / n;
                    a.block(b, (s - 0.04, s + 0.04), (-0.32, 0.0), onto(foot + 3.6, self.y), Mat::Paint, metal);
                }
            }
        }
        // the way in, on the longest wall that stands on the ground
        let Some((a, l, low)) = free.iter().filter(|f| f.2 < foot + 1.6 && f.1 > 12.0).max_by(|p, q| p.1.total_cmp(&q.1)) else { return };
        let (m, w) = (l * 0.5, 3.4);
        a.block(b, (m - w, m + w), (-2.6, 0.0), (low + 3.05, low + 3.35), Mat::Paint, gray(if tone == 1 { 1.2 } else { 1.05 }));
        for s in [m - w + 0.3, m + w - 0.3] {
            a.block(b, (s - 0.09, s + 0.09), (-2.45, -2.27), (low - 0.3, low + 3.05), Mat::Paint, metal);
        }
        a.block(b, (m - 2.2, m + 2.2), (-0.10, 0.0), (*low, low + 2.75), Mat::Paint, tint([0.30, 0.31, 0.32]));
        for k in 0..4 {
            let s = m - 1.56 + k as f32 * 1.04;
            a.block(b, (s - 0.46, s + 0.46), (-0.14, -0.09), (low + 0.12, low + 2.6), Mat::Paint, Some(vec2(pack([0.10, 0.14, 0.16]), 0.7)));
        }
        // stairs in a tower of their own, at the end of the same wall
        if tall > 7.0 && *l > 26.0 && style != BLANK {
            let k = code(if style == GLASS { 0 } else { tone.min(2) }, BLANK, tall + 1.4);
            let (s0, s1, t) = (l - 5.4, l - 0.8, -1.5);
            let c = [a.at(s0, 0.0, 0.0), a.at(s0, t, 0.0), a.at(s1, t, 0.0), a.at(s1, 0.0, 0.0)].map(|v| vec2(v.x, v.z));
            let top = self.y + 1.4;
            for (p, q) in [(c[1], c[0]), (c[2], c[1]), (c[3], c[2]), (c[0], c[3])] {
                let uv = |y: f32| vec2(k, y - low + 3.0);
                b.quad([v3(p, low - 0.4), v3(q, low - 0.4), v3(q, top), v3(p, top)], [uv(low - 0.4), uv(low - 0.4), uv(top), uv(top)], Mat::Stone);
            }
            b.flat([v3(c[3], top), v3(c[2], top), v3(c[1], top), v3(c[0], top)], Mat::Paint, vec2(pack([0.62, 0.61, 0.58]), 0.0));
            // a slit of glass up its middle
            a.block(b, ((s0 + s1) * 0.5 - 0.35, (s0 + s1) * 0.5 + 0.35), (t - 0.05, t), (low + 3.0, top - 1.0), Mat::Paint, Some(vec2(pack([0.13, 0.18, 0.20]), 0.7)));
        }
    }

    /// A house for cars: open floors on columns, one can fly through.
    fn garage(&self, b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
        let foot = self.p.iter().map(|q| ground(q.x, q.y)).sum::<f32>() / self.p.len() as f32;
        let n = ((self.y - foot) / 3.3).round().max(1.0);
        let high = (self.y - foot) / n;
        let raw = |v: f32| vec2(pack([0.84 * v, 0.82 * v, 0.77 * v]), 0.0);
        let from = b.v.len();
        for k in 1..=n as i32 {
            let y = foot + high * k as f32;
            self.sheet(b, y, true, if k as f32 == n { vec2(pack(self.tone), 0.0) } else { raw(0.8) });
            self.sheet(b, y - 0.45, false, raw(0.9));
            self.sides(b, (y - 0.45, y), |_| raw(1.05), Mat::Paint);
            for i in 0..self.p.len() {
                let (q, s) = (self.p[i], self.p[(i + 1) % self.p.len()]);
                if q.distance(s) > 1.0 {
                    Axis::new(q, s).block(b, (0.0, q.distance(s)), (0.0, 0.2), (y, y + 1.05), Mat::Paint, Some(raw(1.08)));
                }
            }
        }
        // columns in the grid of the parking bays, along its longest side
        let u = (0..self.p.len()).map(|i| self.p[(i + 1) % self.p.len()] - self.p[i]).fold(Vec2::X, |a, d| if d.length() > a.length() { d } else { a }).normalize();
        let w = vec2(-u.y, u.x);
        let m = self.mid();
        for i in -9..=9 {
            for k in -4..=4 {
                let c = m + u * (i as f32 * 9.0) + w * ((k as f32 + 0.5) * 8.4);
                if [u, -u, w, -w].iter().all(|d| self.holds(c + *d * 0.8)) {
                    b.block(v3(c, foot - 0.6), v3(u, 0.0) * 0.3, v3(w, 0.0) * 0.3, self.y - foot + 0.2, Mat::Paint, Some(raw(0.95)));
                }
            }
        }
        // what lies deep inside gets little of the sky
        for v in &mut b.v[from..] {
            if v.position.y < self.y - 0.4 {
                v.color[0] = 200;
            }
        }
    }

    /// Cells for sunlight on a thin roof over the cars.
    fn canopy(&self, b: &mut Build, deck: f32) {
        let cell = vec2(pack([0.13, 0.18, 0.27]), 0.45);
        self.sheet(b, self.y, true, cell);
        self.sheet(b, self.y - 0.22, false, vec2(pack([0.60, 0.61, 0.60]), 0.0));
        self.sides(b, (self.y - 0.22, self.y), |_| vec2(pack([0.62, 0.63, 0.64]), 0.0), Mat::Paint);
        let a = (0..self.p.len()).map(|i| (self.p[i], self.p[(i + 1) % self.p.len()])).fold((Vec2::ZERO, Vec2::X), |a, d| if d.0.distance(d.1) > a.0.distance(a.1) { d } else { a });
        let (l, u) = (a.0.distance(a.1), (a.1 - a.0).normalize_or(Vec2::X));
        let mut s = 3.0;
        while s < l - 1.0 {
            for t in [2.6f32, -2.6] {
                let q = a.0 + u * s + vec2(-u.y, u.x) * t;
                if self.holds(q) {
                    b.block(v3(q, deck), Vec3::X * 0.12, Vec3::Z * 0.12, self.y - deck - 0.2, Mat::Paint, tint([0.70, 0.71, 0.71]));
                }
            }
            s += 8.0;
        }
    }
}

/// A street over the freeway.
struct Bridge {
    a: Axis,
    len: f32,
    y: (f32, f32),
    half: f32,
}

impl Bridge {
    fn read(f: &[f32]) -> Option<Bridge> {
        let [x, y, z, u, v, w, half] = *f else { return None };
        let (p, q) = (vec2(x, z), vec2(u, w));
        Some(Bridge { a: Axis::new(p, q), len: p.distance(q), y: (y, v), half })
    }

    fn corners(&self, more: f32) -> [Vec2; 4] {
        [(-more, -1.0), (self.len + more, -1.0), (self.len + more, 1.0), (-more, 1.0)].map(|(s, e)| self.a.o + self.a.d * s + self.a.s * (self.half * e))
    }

    fn build(&self, b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
        let gray = |v: f32| tint([0.64 * v, 0.63 * v, 0.59 * v]);
        let n = 8;
        let y = |s: f32| mix(self.y.0, self.y.1, s / self.len) + 0.12;
        for k in 0..n {
            let (s0, s1) = (mix(-3.0, self.len + 3.0, k as f32 / n as f32), mix(-3.0, self.len + 3.0, (k + 1) as f32 / n as f32));
            let h = y((s0 + s1) * 0.5);
            let e = self.half;
            self.a.block(b, (s0, s1), (-e, e), (h - 1.3, h), Mat::Paint, tint([0.30, 0.30, 0.31]));
            for m in [-1.0f32, 1.0] {
                let side = |i: f32, o: f32| ((i * m).min(o * m), (i * m).max(o * m));
                self.a.block(b, (s0, s1), side(e - 2.2, e), (h, h + 0.16), Mat::Paint, gray(1.05));
                self.a.block(b, (s0, s1), side(e - 0.25, e + 0.02), (h - 1.35, h + 1.05), Mat::Paint, gray(1.1));
            }
        }
        for t in [0.28f32, 0.5, 0.72] {
            let s = t * self.len;
            for e in [-0.6f32, 0.0, 0.6] {
                let c = self.a.at(s, e * self.half, 0.0);
                let g = ground(c.x, c.z);
                if y(s) - g > 3.0 {
                    b.round(c.with_y(g - 0.5), &[(0.0, 0.6), (y(s) - g - 0.7, 0.6)], 10, Mat::Paint, gray(0.95).unwrap_or_default());
                }
            }
        }
    }
}

/// The pier two and a half kilometres away, only to look at: the deck where
/// the photograph has it; what stands on it is simplified and its height guessed.
fn pier(b: &mut Build) {
    let a = Axis::new(vec2(-2290.0, -716.0), vec2(-2800.0, -648.0));
    let sea = -45.6;
    let wood = tint([0.42, 0.34, 0.27]);
    a.block(b, (0.0, 515.0), (-6.0, 6.0), (sea + 5.4, sea + 6.6), Mat::Paint, wood);
    a.block(b, (60.0, 350.0), (-52.0, 6.0), (sea + 5.4, sea + 6.6), Mat::Paint, wood);
    a.block(b, (478.0, 520.0), (-16.0, 16.0), (sea + 5.4, sea + 6.6), Mat::Paint, wood);
    for k in 0..26 {
        let s = 6.0 + k as f32 * 20.0;
        let wide = if (60.0..350.0).contains(&s) { -50.0 } else { -5.0 };
        for t in [wide, 5.0] {
            a.block(b, (s - 0.4, s + 0.4), (t - 0.4, t + 0.4), (sea - 1.0, sea + 5.4), Mat::Paint, wood);
        }
    }
    for (s, t, w, h, c) in [(90.0, -26.0, 20.0, 9.0, [0.78, 0.74, 0.66]), (150.0, -12.0, 16.0, 6.0, [0.62, 0.36, 0.28]), (290.0, -34.0, 14.0, 6.5, [0.74, 0.72, 0.68]), (330.0, -14.0, 12.0, 5.0, [0.40, 0.52, 0.56]), (499.0, 0.0, 9.0, 7.5, [0.76, 0.74, 0.70])] {
        a.block(b, (s - w, s + w), (t - 9.0, t + 9.0), (sea + 6.6, sea + 6.6 + h), Mat::Paint, tint(c));
    }
    // a wheel, seen from the campus almost from its side
    let (hub, r) = (a.at(225.0, -34.0, sea + 24.0), 14.0f32);
    let along = v3(a.s, 0.0);
    let rim = |k: i32| hub + (along * (k as f32 * std::f32::consts::TAU / 20.0).cos() + Vec3::Y * (k as f32 * std::f32::consts::TAU / 20.0).sin()) * r;
    let side = v3(a.d, 0.0);
    for k in 0..20 {
        super::paris::beam(b, rim(k), rim(k + 1), side, (0.55, 0.55), false, false);
        if k % 2 == 0 {
            super::paris::beam(b, hub, rim(k), side, (0.22, 0.22), false, false);
            b.block(rim(k) - Vec3::Y * 1.6, along * 0.9, side * 0.9, 1.7, Mat::Paint, tint(if k % 4 == 0 { [0.70, 0.28, 0.22] } else { [0.80, 0.68, 0.28] }));
        }
    }
    for e in [-7.0, 7.0] {
        super::paris::beam(b, hub, hub + along * e - Vec3::Y * 17.4, side, (0.6, 0.6), false, false);
    }
}

/// A street light on a long arm, over the road.
fn lamp(b: &mut Build, at: Vec3, over: Vec2) {
    let gray = tint([0.52, 0.53, 0.52]);
    let o = v3(over, 0.0);
    b.block(at - Vec3::Y * 0.4, Vec3::X * 0.09, Vec3::Z * 0.09, 8.6, Mat::Paint, gray);
    b.block(at + Vec3::Y * 8.0 + o * 1.1, o * 1.1, v3(vec2(-over.y, over.x), 0.0) * 0.05, 0.1, Mat::Paint, gray);
    b.block(at + Vec3::Y * 7.96 + o * 2.4, o * 0.35, v3(vec2(-over.y, over.x), 0.0) * 0.13, 0.14, Mat::Paint, Some(vec2(pack([0.95, 0.88, 0.72]), 2.0)));
}

// ---- all of it ----

struct Town {
    canvas: Arc<Canvas>,
    /// palms, wide and slender trees by the decimetre: height, reach of the
    /// crown, and how full it is (1 for palms)
    palms: HashMap<(i32, i32), (f32, f32, f32)>,
}

pub(super) fn key(x: f32, z: f32) -> (i32, i32) {
    ((x * 10.0).round() as i32, (z * 10.0).round() as i32)
}

impl Shape for Town {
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
        if x.abs().max(z.abs()) > HALF || sports(vec2(x, z)) < 2 { 0.0 } else {
            0.20 * self.canvas.at(x, z)[LAWN]
        }
    }

    fn fan(&self, x: f32, z: f32) -> Option<(f32, f32, f32)> {
        self.palms.get(&key(x, z)).copied()
    }

    fn bloom(&self, x: f32, z: f32) -> Option<[f32; 3]> {
        // figs, eucalyptus, olives, magnolias, a few turning yellow
        const LEAF: [[f32; 3]; 6] = [[0.17, 0.24, 0.10], [0.20, 0.26, 0.12], [0.27, 0.31, 0.19], [0.24, 0.29, 0.13], [0.30, 0.33, 0.15], [0.40, 0.36, 0.17]];
        if self.palms.get(&key(x, z)).is_some_and(|p| p.2 == 1.0) {
            return Some([0.27, 0.33, 0.14]);
        }
        let h = |s: i32| hash3((x * 10.0) as i32, (z * 10.0) as i32, s);
        let k = LEAF[((h(3) * 6.6) as usize).min(5) % 6];
        Some(k.map(|c| c * (0.88 + 0.26 * h(4))))
    }

    fn dust(&self, x: f32, z: f32) -> Option<f32> {
        if sports(vec2(x, z)) < 2 {
            return Some(0.02);
        }
        let c = self.canvas.at(x, z);
        Some(0.05 * (c[ASPHALT] + c[PAVING]) + 0.70 * c[EARTH] + 0.10 * c[LAWN])
    }
}

pub fn plan() -> Plan {
    let mut relief = Relief::load(SANTA_MONICA);
    let far = Relief::load("SantaMonica_far");
    let j = read_json(SANTA_MONICA);
    // level ground for the start
    let (start, level) = (PAD.0, relief.at(PAD.0.x, PAD.0.y));
    for (k, h) in relief.h.iter_mut().enumerate() {
        let q = vec2(relief.x0 + (k % relief.w) as f32 * relief.cell, relief.z0 + (k / relief.w) as f32 * relief.cell);
        *h = mix(*h, level, smooth(13.0, 7.0, q.distance(start)));
    }
    let ground = |x: f32, z: f32| ground_of(&relief, x, z);
    let bridges: Vec<Bridge> = list(&j["bridges"]).iter().filter_map(|f| Bridge::read(&floats(f))).collect();
    let canvas = painted(&j, &bridges);
    let tones: Vec<[f32; 3]> = floats(&j["tones"]).chunks_exact(3).map(|c| matter([c[0], c[1], c[2]])).collect();
    let houses: Vec<House> = floats(&j["houses"])
        .chunks_exact(9)
        .map(|h| House {
            c: vec2(h[0], h[1]),
            half: vec2(h[2], h[3]),
            u: Vec2::from_angle(h[4]),
            eave: h[5],
            rise: h[6],
            hip: h[7] > 0.5,
            tone: tones.get(h[8] as usize).copied().unwrap_or([0.5; 3]),
            // along Pico Boulevard
            shop: h[1] > -262.0 && h[1] < -165.0,
        })
        .collect();
    let levels: Vec<Level> = list(&j["flats"]).iter().filter_map(Level::read).collect();

    let mut b = Build::default();
    // the two houses for cars, and what stands on them
    let decks: Vec<&Level> = levels.iter().filter(|l| l.holds(vec2(-140.0, -166.0)) || l.holds(vec2(-100.0, -40.0)) && l.y < 9.0).collect();
    for l in &levels {
        if decks.iter().any(|d| std::ptr::eq(*d, l)) {
            l.garage(&mut b, &ground);
            continue;
        }
        let m = l.mid();
        let on = decks.iter().find(|d| l.y > d.y + 1.5 && l.tone[2] > l.tone[0] && d.p.iter().any(|q| q.distance(m) < 60.0) && m.x < -58.0);
        // (the stand is built by `stadium`)
        if m.distance(vec2(-198.0, 82.0)) < 12.0 || m.distance(vec2(-208.0, 82.0)) < 4.0 {
            continue;
        }
        match on {
            Some(d) => l.canopy(&mut b, d.y),
            None => {
                l.build(&mut b, &ground);
                let from = b.t.len();
                l.dress(&mut b, &ground, &levels);
                let some = b.t.split_off(from);
                b.fine.extend(some);
            }
        }
    }
    for (k, h) in houses.iter().enumerate() {
        h.build(&mut b, &ground, k as i32);
    }
    for f in &bridges {
        f.build(&mut b, &ground);
    }
    stadium(&mut b, &ground);
    pools(&mut b, &ground);

    // ---- the streets beyond, only to look at ----
    let solid = b.t.len();
    for (k, h) in floats(&j["beyond"]).chunks_exact(7).enumerate() {
        let house = House {
            c: vec2(h[0], h[1]),
            half: vec2(h[2], h[3]),
            u: Vec2::from_angle(h[4]),
            eave: far.at(h[0], h[1]) + h[5],
            rise: 0.0,
            hip: false,
            tone: tones.get(h[6] as usize).copied().unwrap_or([0.5; 3]),
            shop: h[1] > -262.0 && h[1] < -165.0,
        };
        house.build(&mut b, &|x, z| far.at(x, z) - 1.0, k as i32);
    }
    pier(&mut b);
    let rest = b.t.split_off(solid);
    b.ghost.extend(rest);

    // ---- cars along the kerbs, lamps, lines ----
    let ways = streets(&j);
    let from = b.t.len();
    let blocked = |q: Vec2| houses.iter().any(|h| {
        let d = q - h.c;
        d.dot(h.u).abs() < h.half.x + 0.7 && d.perp_dot(h.u).abs() < h.half.y + 0.7
    });
    let bridged = |q: Vec2, more: f32| bridges.iter().any(|b| {
        let d = q - b.a.o;
        (-more..b.len + more).contains(&d.dot(b.a.d)) && d.dot(b.a.s).abs() < b.half + 2.0
    });
    let crossing = |k: usize, q: Vec2, more: f32| ways.iter().enumerate().any(|(i, s)| i != k && along(&s.2, q).0 < s.1 * 0.5 + more);
    let mut seed = 0;
    let mut stand: Vec<Vec2> = Vec::new();
    for (i, s) in ways.iter().enumerate().filter(|(_, s)| s.0 < 0.5) {
        let t = Track::new(s.2.clone());
        let mut at = 8.0;
        while at < t.len() - 7.0 {
            seed += 1;
            let (p, d) = t.at(at);
            let side = vec2(-d.y, d.x) * if seed % 2 == 0 { 1.0 } else { -1.0 };
            at += 3.2;
            let q = p + side * (s.1 * 0.5 - 1.1);
            if q.abs().max_element() > HALF - 12.0 || bridged(p, 6.0) {
                continue;
            }
            let y = |q: Vec2| v3(q, ground(q.x, q.y));
            if hash3(seed, 1, 31) < 0.34 && q.length() < 420.0 && stand.iter().all(|o| o.distance_squared(q) > 30.0) && !crossing(i, q, 5.0) {
                stand.push(q);
                car(&mut b, y(q) + Vec3::Y * 0.03, d, seed);
            } else if seed % 26 < 2 && q.length() < 620.0 {
                let q = p + side * (s.1 * 0.5 + 0.8);
                if !blocked(q) && !crossing(i, q, 1.0) {
                    lamp(&mut b, y(q), -side);
                }
            }
        }
        // a double yellow line, and white dashes on the wide ones
        if s.1 < 9.5 {
            continue;
        }
        let paint = |b: &mut Build, s0: f32, s1: f32, off: f32, c: [f32; 3]| {
            let ((p, d), (q, e)) = (t.at(s0), t.at(s1));
            let (n, m) = (vec2(-d.y, d.x), vec2(-e.y, e.x));
            let y = |q: Vec2| v3(q, ground(q.x, q.y) + 0.035);
            let k = [p + n * (off - 0.06), p + n * (off + 0.06), q + m * (off + 0.06), q + m * (off - 0.06)].map(y);
            b.decal(k, [vec2(pack(c), 0.0); 4], Mat::Paint);
        };
        let mut at = 2.0;
        while at < t.len() - 4.0 {
            let (p, _) = t.at(at + 1.5);
            if p.length() < 560.0 && !crossing(i, p, 2.0) && !bridged(p, 1.0) {
                for off in [-0.13, 0.13] {
                    paint(&mut b, at, at + 3.05, off, [0.80, 0.62, 0.16]);
                }
                if s.1 > 15.0 && (at / 3.0) as i32 % 4 == 0 {
                    for off in [-3.4, 3.4] {
                        paint(&mut b, at, at + 3.0, off, [0.82, 0.82, 0.80]);
                    }
                }
            }
            at += 3.0;
        }
    }
    let some = b.t.split_off(from);
    b.fine.extend(some);

    // ---- trees where the survey has them ----
    let mut near: Vec<(f32, (Vec3, f32, Species))> = Vec::new();
    let mut woods = Vec::new();
    let mut palms = HashMap::new();
    for t in floats(&j["trees"]).chunks_exact(4) {
        let (q, h) = (vec2(t[0], t[1]), t[2].clamp(2.2, 34.0));
        let y = ground(q.x, q.y);
        if q.abs().max_element() > HALF - 8.0 || sports(q) < 2 {
            continue;
        }
        if t[3] < 0.0 {
            // palms: the trunk is solid, the leaves give way
            let wide = (-t[3] * 1.3).clamp(2.0, 3.4);
            if COURSES.iter().any(|c| !clear_by(ROOM, c, PAD, v3(q, y), wide, h)) {
                continue;
            }
            b.round(v3(q, y - 0.4), &[(0.0, 0.34), (1.2, 0.22), (h - 0.4, 0.15)], 6, Mat::Paint, vec2(pack([0.47, 0.41, 0.34]), 0.0));
            palms.insert(key(q.x, q.y), (h, wide, 1.0));
            woods.push((v3(q, y), wide, h, Species::Palm));
            continue;
        }
        // broad crowns: such a tree stands a little deeper, or it would be too slim
        let slim = h / t[3].max(0.5);
        if slim > 3.3 && h > 6.0 {
            // slender ones: cypresses, pines, young eucalyptus
            let p = v3(q, y - 0.1);
            if COURSES.iter().all(|c| clear_by(ROOM, c, PAD, p, h / 4.4, h)) {
                palms.insert(key(p.x, p.z), (h, (t[3] * 1.05).clamp(h / 5.5, h / 3.4), 0.5));
                near.push((q.length(), (p, h / 4.4, Species::Pine)));
            }
            continue;
        }
        let rad = (t[3] / 1.12).clamp(h / 3.6, h / 2.7);
        let p = v3(q, y - (rad * 3.6 - h).min(1.2 + rad * 0.5) - 0.1);
        if COURSES.iter().any(|c| !clear_by(ROOM, c, PAD, p, rad, rad * 3.6)) {
            continue;
        }
        if slim < 2.0 && h > 5.0 && q.length() < 420.0 {
            // wide open crowns as surveyed, on many stems
            palms.insert(key(p.x, p.z), (rad * 3.6, (t[3] * 1.05).min(rad * 1.45), 0.62));
        }
        near.push((q.length(), (p, rad, Species::Broadleaf)));
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    // more of them outside, on the rougher ground there
    for (k, t) in floats(&j["woods"]).chunks_exact(3).enumerate() {
        let r = (t[2] / 3.0).min(6.0) * (0.85 + 0.3 * hash3(k as i32, 1, 5));
        woods.push((Vec3::new(t[0], far.at(t[0], t[1]) - 0.8, t[1]), r, t[2], Species::Broadleaf));
    }
    for (_, (p, r, sp)) in near.split_off(near.len().min(1150)) {
        if sp != Species::Pine {
            palms.remove(&key(p.x, p.z));
        }
        woods.push((p, r, r * sp.height_k(), sp));
    }

    // heights with the houses on them, for light and shade
    let n = (2.0 * HALF / 2.0) as usize + 1;
    let mut roofs = Relief { w: n, d: n, x0: -HALF, z0: -HALF, cell: 2.0, h: Vec::with_capacity(n * n), near: None };
    for k in 0..n * n {
        roofs.h.push(ground((k % n) as f32 * 2.0 - HALF, (k / n) as f32 * 2.0 - HALF));
    }
    let mut lift = |lo: Vec2, hi: Vec2, top: f32, inside: &dyn Fn(Vec2) -> bool| {
        for k in ((lo.y + HALF) / 2.0).ceil().max(0.0) as usize..=((hi.y + HALF) / 2.0) as usize {
            for i in ((lo.x + HALF) / 2.0).ceil().max(0.0) as usize..=((hi.x + HALF) / 2.0) as usize {
                if i < n && k < n && inside(vec2(i as f32 * 2.0 - HALF, k as f32 * 2.0 - HALF)) {
                    let r = &mut roofs.h[k * n + i];
                    *r = r.max(top);
                }
            }
        }
    };
    for h in &houses {
        let e = Vec2::splat(h.half.length());
        lift(h.c - e, h.c + e, h.eave + h.rise * 0.5, &|q| {
            let d = q - h.c;
            d.dot(h.u).abs() < h.half.x && d.perp_dot(h.u).abs() < h.half.y
        });
    }
    for l in &levels {
        let (lo, hi) = l.p.iter().fold((Vec2::MAX, Vec2::MIN), |a, q| (a.0.min(*q), a.1.max(*q)));
        lift(lo, hi, l.y, &|q| l.holds(q));
    }
    let map = canvas.bytes();
    Plan {
        relief,
        far,
        half: HALF,
        shape: Box::new(Town { canvas: Arc::new(canvas), palms }),
        voxel: 2.0,
        steep: 99.0,
        build: b,
        caves: Vec::new(),
        trees: near.into_iter().map(|t| t.1).collect(),
        woods,
        sights: Vec::new(),
        water: Vec::new(),
        stream: Vec::new(),
        stream_w: 0.0,
        pad: PAD,
        map,
        roofs: Some(roofs),
    }
}

/// Every course: the trees keep clear of all of them.
const COURSES: [&[(f32, f32, f32, u8)]; 4] = [CAMPUS_RUN, DECKS, STREETS, LOOP];

/// Between the halls: the alley south of the parking deck, the quad, the
/// curved house and Pearl Street.
pub const CAMPUS_RUN: &[(f32, f32, f32, u8)] = &[
    (-136.0, 6.0, 86.0, 0),
    (-142.0, 7.0, 38.0, 0),
    (-140.0, 8.0, 8.0, 0),
    (-118.0, 8.0, -7.0, 0),
    (-90.0, 7.0, -10.5, 0),
    (-62.0, 7.0, -11.0, 0),
    (-44.0, 8.0, -20.0, 0),
    (-46.0, 9.0, -48.0, 0),
    (-49.0, 9.0, -82.0, 0),
    (-39.0, 9.0, -102.0, 0),
    (-4.0, 9.0, -105.5, 0),
    (30.0, 9.0, -98.0, 0),
    (34.0, 8.0, -70.0, 0),
    (24.0, 8.0, -40.0, 0),
    (26.0, 7.0, -4.0, 0),
    (42.0, 7.0, 22.0, 0),
    (48.0, 7.0, 50.0, 0),
    (58.0, 7.0, 78.0, 0),
    (60.0, 8.0, 118.0, 0),
    (62.0, 9.0, 156.0, 0),
    (44.0, 9.0, 177.0, 0),
    (8.0, 8.0, 176.0, 0),
    (-40.0, 8.0, 175.0, 0),
    (-88.0, 9.0, 173.0, 0),
    (-112.0, 9.0, 152.0, 0),
    (-126.0, 7.0, 122.0, 5),
];

/// Stadium, the upper parking deck, the lane behind it, both pools and back
/// over the stand.
pub const DECKS: &[(f32, f32, f32, u8)] = &[
    (-137.0, 5.0, 84.0, 0),
    (-143.0, 7.0, 36.0, 0),
    (-150.0, 12.0, -2.0, 0),
    (-160.0, 16.0, -24.0, 0),
    (-150.0, 12.0, -41.0, 0),
    (-126.0, 12.0, -42.0, 0),
    (-104.0, 17.0, -52.0, 0),
    (-90.0, 12.0, -76.0, 0),
    (-95.0, 9.0, -104.0, 0),
    (-104.0, 8.0, -128.0, 0),
    (-128.0, 7.0, -134.0, 0),
    (-160.0, 7.0, -134.0, 0),
    (-190.0, 8.0, -138.0, 0),
    (-214.0, 8.0, -130.0, 0),
    (-232.0, 9.0, -104.0, 0),
    (-226.0, 9.0, -76.0, 0),
    (-207.0, 8.0, -52.0, 0),
    (-204.0, 9.0, -18.0, 0),
    (-205.0, 13.0, 14.0, 0),
    (-200.0, 14.0, 50.0, 0),
    (-192.0, 14.0, 96.0, 0),
    (-176.0, 10.0, 130.0, 0),
    (-152.0, 7.0, 146.0, 0),
    (-124.0, 6.0, 138.0, 0),
    (-110.0, 6.0, 108.0, 0),
    (-114.0, 6.0, 66.0, 0),
    (-122.0, 6.0, 36.0, 0),
    (-140.0, 6.0, 24.0, 0),
    (-152.0, 6.0, 44.0, 0),
    (-146.0, 6.0, 84.0, 5),
];

/// Along Pico Boulevard and up the hill, down into the cut of the freeway,
/// under one bridge, over the next and home between the palms.
pub const STREETS: &[(f32, f32, f32, u8)] = &[
    (-136.0, 6.0, 86.0, 0),
    (-143.0, 10.0, 34.0, 0),
    (-128.0, 17.0, -52.0, 0),
    (-106.0, 14.0, -88.0, 0),
    (-96.0, 11.0, -132.0, 0),
    (-92.0, 11.0, -172.0, 0),
    (-66.0, 11.0, -196.0, 0),
    (0.0, 11.0, -198.0, 0),
    (180.0, 12.0, -191.0, 0),
    (246.0, 13.0, -206.0, 0),
    (266.0, 14.0, -262.0, 0),
    (232.0, 16.0, -440.0, 0),
    (212.0, 18.0, -640.0, 0),
    (238.0, 12.0, -700.0, 0),
    (242.0, 2.0, -742.0, 0),
    (214.0, -7.8, -754.0, 0),
    (152.0, -8.4, -753.6, 0),
    (14.0, -9.0, -765.0, 0),
    (-130.0, -11.0, -749.0, 0),
    (-172.0, -4.0, -749.0, 0),
    (-212.0, 4.0, -744.0, 0),
    (-250.0, 9.0, -724.0, 0),
    (-266.0, 13.0, -688.0, 0),
    (-236.0, 14.0, -652.0, 0),
    (-184.0, 14.0, -646.0, 0),
    (-160.0, 14.0, -560.0, 0),
    (-139.0, 15.0, -460.0, 0),
    (-97.0, 13.0, -180.0, 0),
    (-108.0, 15.0, -86.0, 0),
    (-128.0, 17.0, -44.0, 0),
    (-138.0, 11.0, 6.0, 0),
    (-138.0, 6.0, 60.0, 5),
];

/// A wide round over the roofs, for planes too: along Pico Boulevard, over the
/// park and back above Pearl Street, the ocean ahead.
pub const LOOP: &[(f32, f32, f32, u8)] = &[
    (-138.0, 9.0, 76.0, 0),
    (-146.0, 17.0, 14.0, 0),
    (-154.0, 26.0, -60.0, 0),
    (-150.0, 34.0, -140.0, 0),
    (-104.0, 38.0, -208.0, 0),
    (-20.0, 38.0, -240.0, 0),
    (90.0, 36.0, -244.0, 0),
    (210.0, 35.0, -240.0, 0),
    (340.0, 34.0, -240.0, 0),
    (470.0, 34.0, -226.0, 0),
    (562.0, 34.0, -160.0, 0),
    (600.0, 33.0, -60.0, 0),
    (594.0, 32.0, 50.0, 0),
    (540.0, 32.0, 140.0, 0),
    (450.0, 32.0, 190.0, 0),
    (340.0, 32.0, 204.0, 0),
    (220.0, 33.0, 206.0, 0),
    (110.0, 34.0, 212.0, 0),
    (0.0, 33.0, 232.0, 0),
    (-76.0, 27.0, 238.0, 0),
    (-122.0, 18.0, 200.0, 0),
    (-136.0, 11.0, 150.0, 0),
    (-137.0, 8.0, 104.0, 5),
];

/// Ways that must be free and spots that must not, for the tests.
#[cfg(test)]
pub fn probes() -> (Vec<(Vec3, Vec3)>, Vec<Vec3>) {
    let v = Vec3::new;
    (
        vec![
            // the alley by the parking deck, and under two bridges
            (v(-100.0, 7.0, -10.5), v(-52.0, 7.0, -10.8)),
            (v(214.0, -8.0, -752.6), v(140.0, -8.0, -752.6)),
            (v(-160.0, -12.4, -751.4), v(-228.0, -12.0, -751.4)),
            // down into the court of the curved house, over the upper deck
            (v(108.0, 40.0, 122.0), v(108.0, 8.0, 122.0)),
            (v(-150.0, 10.4, -42.0), v(-124.0, 10.4, -42.0)),
        ],
        // a deck, the gymnasium, a roof, the bridge
        vec![v(-140.0, 8.1, -41.0), v(-55.0, 6.0, 60.0), v(170.0, 10.0, 130.0), v(178.0, -4.8, -757.0)],
    )
}

#[cfg(test)]
#[test]
fn roofs_cover_their_outline_and_no_more() {
    let area = |p: &[Vec2]| ((0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum::<f32>() * 0.5).abs();
    let j = read_json(SANTA_MONICA);
    let levels: Vec<Level> = list(&j["flats"]).iter().filter_map(Level::read).collect();
    assert!(levels.len() > 100 && levels.iter().any(|l| l.holes.len() > 3));
    for l in &levels {
        let want = area(&l.p) - l.holes.iter().map(|h| area(h)).sum::<f32>();
        let t = ears(&joined(l.p.clone(), &l.holes));
        let got: f32 = t.iter().map(|t| area(t)).sum();
        assert!((want - got).abs() < 1.0 + want * 0.004, "{want} {got} at {}", l.mid());
    }
}
