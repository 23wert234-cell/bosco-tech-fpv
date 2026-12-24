//! Cliffs of the Palos Verdes peninsula: a public golf course on the terraces
//! above the ocean, the trails and the beach below it, houses on the hillside
//! behind. x runs east, z south; heights are metres above the water as the
//! survey has it.
use super::paris::{car, tint, v3, Axis, HALF};
use super::santa_monica::{key, matter, streets, House};
use super::*;
use ::std::collections::HashMap;

const PAD: (Vec2, Vec2) = (vec2(-446.0, -6.0), vec2(0.96, 0.28));
const ROOM: f32 = 5.0;

/// The picture from the converter, a dot a metre: asphalt, paths, sand (half:
/// bare earth) and how short the grass is (rough, fairway, green).
struct Sheet {
    px: Vec<u8>,
    n: usize,
}

impl Sheet {
    fn load() -> Sheet {
        let i = std::fs::read("data/places/PalosVerdes_ground.png").ok().and_then(|b| Image::from_file_with_format(&b, None).ok());
        match i.filter(|i| i.width == 1728 && i.height == 1728) {
            Some(i) => Sheet { n: i.width as usize, px: soft(&i.bytes, i.width as usize) },
            None => Sheet { n: 1728, px: vec![0; 1728 * 1728 * 4] },
        }
    }

    fn at(&self, x: f32, z: f32) -> [f32; 4] {
        let k = |v: f32| ((v + HALF) / (2.0 * HALF) * self.n as f32).clamp(0.0, self.n as f32 - 1.0) as usize;
        let o = (k(z) * self.n + k(x)) * 4;
        std::array::from_fn(|c| self.px[o + c] as f32 / 255.0)
    }
}

/// Softer edges, so the picture doesn't show its dots.
fn soft(px: &[u8], n: usize) -> Vec<u8> {
    let rows: Vec<usize> = (0..n).collect();
    spread(&rows, |&j| {
        let mut out = Vec::with_capacity(n * 4);
        for i in 0..n {
            for c in 0..4 {
                let g = |dj: i32, di: i32| {
                    let k = |v: usize, d: i32| (v as i32 + d).clamp(0, n as i32 - 1) as usize;
                    px[(k(j, dj) * n + k(i, di)) * 4 + c] as u32
                };
                let near = g(0, -1) + g(0, 1) + g(-1, 0) + g(1, 0);
                let far = g(-1, -1) + g(-1, 1) + g(1, -1) + g(1, 1);
                out.push(((g(0, 0) * 4 + near * 2 + far) / 16) as u8);
            }
        }
        out
    })
    .concat()
}

/// Shrubs in flower, by the shape of their crown.
const FLOWERS: f32 = 0.63;

const TAR: usize = 0;
const PATH: usize = 1;
const SAND: usize = 2;
const MOWN: usize = 3;

struct Links {
    sheet: Arc<Sheet>,
    fans: HashMap<(i32, i32), (f32, f32, f32)>,
}

impl Shape for Links {
    fn solid(&self, r: &Relief, p: Vec3) -> f32 {
        r.at(p.x, p.z) - p.y
    }

    fn detailed(&self, _lo: Vec2, _hi: Vec2) -> bool {
        false
    }

    fn paint(&self, _r: &Relief, _x: f32, _z: f32) -> [f32; 2] {
        [0.0, 0.0]
    }

    fn green(&self, x: f32, z: f32) -> f32 {
        if x.abs().max(z.abs()) > HALF {
            return 0.0;
        }
        let m = self.sheet.at(x, z);
        if m[TAR].max(m[PATH]).max(m[SAND]) > 0.3 || m[MOWN] > 0.55 {
            0.0
        } else if m[MOWN] > 0.2 {
            0.0
        } else {
            0.62
        }
    }

    fn fan(&self, x: f32, z: f32) -> Option<(f32, f32, f32)> {
        self.fans.get(&key(x, z)).copied()
    }

    fn bloom(&self, x: f32, z: f32) -> Option<[f32; 3]> {
        const LEAF: [[f32; 3]; 5] = [[0.17, 0.23, 0.10], [0.21, 0.26, 0.13], [0.27, 0.30, 0.19], [0.15, 0.20, 0.10], [0.30, 0.31, 0.17]];
        if self.fans.get(&key(x, z)).is_some_and(|p| p.2 == 1.0) {
            return Some([0.27, 0.33, 0.14]);
        }
        if self.fans.get(&key(x, z)).is_some_and(|p| p.2 == FLOWERS) {
            return Some([0.46, 0.13, 0.24]);
        }
        let h = |s: i32| hash3((x * 10.0) as i32, (z * 10.0) as i32, s);
        Some(LEAF[((h(3) * 4.99) as usize).min(4)].map(|c| c * (0.88 + 0.26 * h(4))))
    }

    fn dust(&self, x: f32, z: f32) -> Option<f32> {
        let m = self.sheet.at(x, z);
        Some(if m[MOWN] > 0.2 { 0.04 } else if m[TAR] > 0.5 { 0.05 } else if m[PATH] > 0.5 { 0.25 } else if m[SAND] > 0.3 { 0.85 } else { 0.35 })
    }
}

// ---- the clubhouse ----

/// Its middle and the way its great hall runs; heights below are above this.
const CLUB: (Vec2, f32, f32) = (vec2(-425.0, -109.0), 0.525, 73.6);
const TILE: [f32; 3] = [0.60, 0.30, 0.19];
const TRIM: [f32; 3] = [0.88, 0.82, 0.70];
/// How far the tiles stand out over what the laser saw, and how thick they are.
const OUT: f32 = 0.6;
const EDGE: f32 = 0.16;

/// A roof over a rectangle, `along` x or not: the ridge lies at `at` across,
/// eaves to both sides, hipped by so much at either end. Walls stand under it.
struct Hall {
    x: (f32, f32),
    z: (f32, f32),
    along: bool,
    ridge: (f32, f32),
    eaves: (f32, f32),
    hip: (f32, f32),
}

fn clubhouse(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let (o, a, y0) = CLUB;
    let (u, w) = (Vec2::from_angle(a), Vec2::from_angle(a + std::f32::consts::FRAC_PI_2));
    let at = |x: f32, z: f32| o + u * x + w * z;
    let halls = [
        // as the laser met the roofs: great hall, its lower sides, the rooms
        // above the terrace, the two wings, the porch with its passage
        Hall { x: (-41.6, -12.4), z: (-9.0, 9.2), along: true, ridge: (0.2, 0.2), eaves: (-2.0, -2.1), hip: (0.0, 0.0) },
        Hall { x: (-41.6, -5.0), z: (-19.0, -8.0), along: true, ridge: (-8.2, -2.2), eaves: (-5.4, -2.3), hip: (0.0, 0.0) },
        Hall { x: (-41.6, -11.0), z: (8.2, 15.4), along: true, ridge: (8.4, -2.7), eaves: (-2.8, -4.5), hip: (0.0, 0.0) },
        Hall { x: (-12.0, 7.4), z: (8.4, 19.0), along: true, ridge: (12.0, -1.1), eaves: (-2.2, -2.8), hip: (0.0, 0.0) },
        Hall { x: (6.8, 23.0), z: (-1.0, 24.4), along: false, ridge: (14.0, 0.5), eaves: (-1.5, -1.7), hip: (0.0, 1.4) },
        Hall { x: (22.6, 35.0), z: (-17.6, 15.0), along: true, ridge: (1.0, -1.4), eaves: (-6.0, -5.2), hip: (0.0, 0.0) },
        Hall { x: (31.4, 40.0), z: (10.6, 17.4), along: true, ridge: (13.8, -2.6), eaves: (-3.7, -3.8), hip: (3.0, 3.0) },
        Hall { x: (9.0, 21.4), z: (-27.0, -14.6), along: true, ridge: (-20.8, -1.6), eaves: (-3.3, -3.3), hip: (6.0, 6.0) },
        Hall { x: (11.6, 17.4), z: (-15.4, -0.4), along: false, ridge: (14.4, -3.2), eaves: (-4.2, -4.2), hip: (0.0, 0.0) },
    ];
    let tone = vec2(pack(TILE), 0.0);
    for h in &halls {
        let (l, c) = if h.along { (h.x, h.z) } else { (h.z, h.x) };
        // the tiles reach out over the walls
        let fall = [(h.ridge.1 - h.eaves.0) / (h.ridge.0 - c.0), (h.ridge.1 - h.eaves.1) / (c.1 - h.ridge.0)];
        let walls = [(l.0 + 0.5, c.0 + 0.5), (l.1 - 0.5, c.0 + 0.5), (l.1 - 0.5, c.1 - 0.5), (l.0 + 0.5, c.1 - 0.5)];
        let rise = [fall[0] * (0.5 + OUT), fall[1] * (0.5 + OUT)];
        let h = Hall { eaves: (h.eaves.0 - fall[0] * OUT, h.eaves.1 - fall[1] * OUT), hip: (h.hip.0, h.hip.1), ..*h };
        let (l, c) = ((l.0 - OUT, l.1 + OUT), (c.0 - OUT, c.1 + OUT));
        let p = |s: f32, t: f32, y: f32| v3(if h.along { at(s, t) } else { at(t, s) }, y0 + y);
        let (e, f) = (p(l.0 + h.hip.0, h.ridge.0, h.ridge.1), p(l.1 - h.hip.1, h.ridge.0, h.ridge.1));
        let q = [p(l.0, c.0, h.eaves.0), p(l.1, c.0, h.eaves.0), p(l.1, c.1, h.eaves.1), p(l.0, c.1, h.eaves.1)];
        // both faces, whichever way round it lies
        let mut face = |v: &[Vec3], m: Mat, uv: &[Vec2], out: Vec3| {
            let turn = (v[1] - v[0]).cross(v[2] - v[0]).dot(out) < 0.0;
            for k in 1..v.len() - 1 {
                let i = if turn { [0, k + 1, k] } else { [0, k, k + 1] };
                b.tri(i.map(|i| v[i]), i.map(|i| uv[i]), m);
            }
        };
        let mid = (q[0] + q[1] + q[2] + q[3]) * 0.25;
        face(&[q[0], q[1], f, e], Mat::Roof, &[tone; 4], Vec3::Y);
        face(&[q[2], q[3], e, f], Mat::Roof, &[tone; 4], Vec3::Y);
        let k = |_: f32, _: f32| vec2(pack([0.79, 0.69, 0.54]), 0.0);
        for (i, j, top, hip) in [(3, 0, e, h.hip.0), (1, 2, f, h.hip.1)] {
            if hip > 0.0 {
                face(&[q[i], q[j], top], Mat::Roof, &[tone; 3], Vec3::Y);
            }
        }
        // walls half a metre in, down into the ground
        let g = q.map(|v| ground(v.x, v.z));
        let low = g.iter().copied().fold(f32::MAX, f32::min);
        let r: [Vec3; 4] = std::array::from_fn(|i| p(walls[i].0, walls[i].1, if i < 2 { h.eaves.0 } else { h.eaves.1 } - EDGE));
        for i in 0..4 {
            let (s, t) = (r[i], r[(i + 1) % 4]);
            let out = ((s + t) * 0.5 - mid) * vec3(1.0, 0.0, 1.0);
            let (s0, t0) = (vec3(s.x, low - 0.6, s.z), vec3(t.x, low - 0.6, t.z));
            face(&[s0, t0, t, s], Mat::Paint, &[k(s0.y, low), k(t0.y, low), k(t.y, low), k(s.y, low)], out);
            // gables, up to the tiles
            let end = if i == 1 { Some((f, h.hip.1)) } else if i == 3 { Some((e, h.hip.0)) } else { None };
            if let Some((top, _)) = end.filter(|x| x.1 == 0.0) {
                let up = |v: Vec3, side: usize| v + Vec3::Y * (rise[side] + EDGE - 0.05);
                let top = vec3(top.x, top.y - 0.05, top.z) + (s + t - (q[i] + q[(i + 1) % 4])) * vec3(0.5, 0.0, 0.5);
                let (su, tu) = if i == 1 { (up(s, 0), up(t, 1)) } else { (up(s, 1), up(t, 0)) };
                face(&[s, t, tu, top, su], Mat::Paint, &[k(0.0, 0.0); 5], out);
            }
        }
        // the edge of the tiles
        let dark = vec2(pack([0.47, 0.22, 0.14]), 0.0);
        for (i, j) in [(0, 1), (2, 3)] {
            let down = Vec3::Y * EDGE;
            face(&[q[i] - down, q[j] - down, q[j], q[i]], Mat::Paint, &[dark; 4], (q[i] + q[j]) * 0.5 - mid);
        }
        for (i, j, top, hip) in [(3, 0, e, h.hip.0), (1, 2, f, h.hip.1)] {
            let down = Vec3::Y * EDGE;
            let line: &[(Vec3, Vec3)] = if hip > 0.0 { &[(q[i], q[j])] } else { &[(q[i], top), (top, q[j])] };
            for &(v, w) in line {
                face(&[v - down, w - down, w, v], Mat::Paint, &[dark; 4], (q[i] + q[j]) * 0.5 - mid);
            }
        }
        // the eaves from below
        face(&q.map(|v| v - Vec3::Y * EDGE), Mat::Paint, &[vec2(pack([0.62, 0.52, 0.40]), 0.0); 4], -Vec3::Y);
        // a cornice under the long eaves
        for (i, j) in [(0, 1), (2, 3)] {
            let (v, w) = (r[i], r[j]);
            let a = Axis::new(vec2(v.x, v.z), vec2(w.x, w.z));
            let out = if (vec2(v.x, v.z) - vec2(mid.x, mid.z)).dot(a.s) > 0.0 { 1.0 } else { -1.0 };
            for (d, y, tall) in [(0.24f32, 0.16, 0.16), (0.13, 0.36, 0.20)] {
                let t = (d * out).min(0.0)..(d * out).max(0.0);
                a.block(b, (-0.1, v.distance(w) + 0.1), (t.start, t.end), (v.y - y, v.y - y + tall), Mat::Paint, tint(TRIM));
            }
        }
    }
    // the sunken deck with the machines, and three chimneys
    let ax = Axis::new(at(-12.4, 0.0), at(8.0, 0.0));
    ax.block(b, (0.2, 19.6), (-12.4, 8.6), (y0 - 12.0, y0 - 4.3), Mat::Paint, tint([0.56, 0.55, 0.52]));
    for (x, z, l, d, h) in [(-8.0, -4.0, 1.6, 1.0, 1.4), (-7.2, 2.6, 1.7, 1.2, 1.3), (-2.4, -3.0, 1.0, 1.2, 1.4), (-2.6, 3.8, 1.4, 0.8, 1.1), (1.0, -7.0, 1.6, 1.0, 1.6), (3.0, 1.0, 1.4, 1.4, 1.5)] {
        ax.block(b, (x + 12.4 - l, x + 12.4 + l), (z - d, z + d), (y0 - 4.3, y0 - 4.3 + h), Mat::Paint, tint([0.70, 0.71, 0.70]));
    }
    for (x, z, top) in [(-12.0, 0.6, 1.4), (5.6, 5.0, 1.5), (18.4, 3.0, 1.5)] {
        let (s, y) = (x + 12.4, y0 + top);
        ax.block(b, (s - 0.75, s + 0.75), (z - 1.15, z + 1.15), (y0 - 4.5, y - 0.75), Mat::Paint, tint([0.80, 0.71, 0.57]));
        ax.block(b, (s - 0.88, s + 0.88), (z - 1.28, z + 1.28), (y - 0.75, y - 0.60), Mat::Paint, tint(TRIM));
        // open below a small roof of its own
        ax.block(b, (s - 0.62, s + 0.62), (z - 1.02, z + 1.02), (y - 0.60, y - 0.10), Mat::Paint, tint([0.10, 0.09, 0.08]));
        for (i, j) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
            ax.block(b, (s + i * 0.65 - 0.12, s + i * 0.65 + 0.12), (z + j * 1.05 - 0.12, z + j * 1.05 + 0.12), (y - 0.60, y - 0.08), Mat::Paint, tint([0.80, 0.71, 0.57]));
        }
        let (d, w) = (v3(ax.d, 0.0), v3(ax.s, 0.0));
        b.taper(ax.at(s, z, y - 0.08), d * 1.0, w * 1.4, d * 0.10, w * 0.5, 0.42, Mat::Roof, Some(tone));
    }
    // to the sea and to the drive: arcades in front of terrace doors, on the
    // quiet sides framed windows. (Walls stand half a metre in from the roofs
    // as the laser saw them.)
    for (p, q, n, wide, rows, arcade) in [
        (at(-39.6, 14.9), at(-13.0, 14.9), 7, 1.30, 1, true),
        (at(-11.0, 18.5), at(6.4, 18.5), 5, 1.25, 2, true),
        (at(8.0, 23.9), at(21.8, 23.9), 4, 1.25, 2, true),
        (at(22.5, 15.4), at(22.5, 23.2), 2, 1.25, 2, true),
        (at(34.5, -15.0), at(34.5, 9.4), 6, 1.35, 1, true),
        (at(-41.1, -17.0), at(-41.1, 13.4), 7, 0.85, 1, false),
        (at(-39.0, -18.5), at(-7.0, -18.5), 8, 0.80, 1, false),
        (at(9.8, -26.5), at(20.6, -26.5), 3, 1.35, 1, true),
        (at(20.9, -26.1), at(20.9, -15.6), 3, 1.25, 1, true),
        (at(9.5, -26.1), at(9.5, -15.6), 3, 1.25, 1, true),
        (at(39.5, 11.4), at(39.5, 16.6), 2, 0.90, 1, true),
        (at(35.4, 16.9), at(39.2, 16.9), 1, 1.10, 1, true),
        (at(35.4, 11.1), at(39.2, 11.1), 1, 1.10, 1, true),
    ] {
        let g = (0..=8).map(|k| p.lerp(q, k as f32 / 8.0)).map(|p| ground(p.x, p.y));
        let (low, high) = g.fold((f32::MAX, f32::MIN), |a, y| (a.0.min(y), a.1.max(y)));
        for r in 0..rows {
            let foot = high + 0.08 + r as f32 * 4.4;
            if arcade {
                arches(b, p, q, o, n, (if r > 0 { foot - 0.35 } else { low - 0.3 }, foot), if r > 0 { 1.55 } else { 2.05 }, wide, r > 0);
            } else {
                windows(b, p, q, o, n, foot + 0.9, 1.7, wide);
            }
        }
    }
}

const GLASS: [f32; 3] = [0.10, 0.135, 0.15];

/// A wall seen from outside: along it, and out from it whichever way it runs.
fn outer(from: Vec2, to: Vec2, middle: Vec2) -> (Axis, impl Fn(f32, f32) -> (f32, f32)) {
    let a = Axis::new(from, to);
    let out = if (a.o + a.s - middle).length_squared() > (a.o - middle).length_squared() { 1.0 } else { -1.0 };
    (a, move |x: f32, y: f32| ((x * out).min(y * out), (x * out).max(y * out)))
}

/// Round arches on piers, with depth, and doors of glass behind them; `foot`
/// is where the piers start and where one walks, `tall` where the arch begins.
#[allow(clippy::too_many_arguments)]
fn arches(b: &mut Build, from: Vec2, to: Vec2, middle: Vec2, n: usize, foot: (f32, f32), tall: f32, wide: f32, rail: bool) {
    const DEEP: f32 = 0.62;
    let (a, side) = outer(from, to, middle);
    let step = from.distance(to) / n as f32;
    let wide = wide.min(step * 0.5 - 0.22);
    let (glass, wall, trim) = (Some(vec2(pack(GLASS), 1.0)), tint([0.81, 0.72, 0.57]), tint(TRIM));
    let top = foot.1 + tall + wide;
    for k in 0..n {
        let m = (k as f32 + 0.5) * step;
        a.block(b, (m - wide, m + wide), side(-0.1, 0.05), (foot.0, top), Mat::Paint, glass);
        // frames: two leaves, a light above them
        for x in [-wide + 0.05, -0.5 * wide, 0.0, 0.5 * wide, wide - 0.05] {
            a.block(b, (m + x - 0.035, m + x + 0.035), side(0.05, 0.11), (foot.1, foot.1 + tall + (wide * wide - x * x).max(0.0).sqrt()), Mat::Paint, trim);
        }
        for y in [0.0, 0.85, tall - 0.04] {
            a.block(b, (m - wide, m + wide), side(0.05, 0.11), (foot.1 + y, foot.1 + y + 0.09), Mat::Paint, trim);
        }
        for e in [-1.0f32, 1.0] {
            let along = |x: f32, y: f32| ((m + e * x).min(m + e * y), (m + e * x).max(m + e * y));
            a.block(b, along(wide, step * 0.5), side(0.0, DEEP), (foot.0, top + 0.12), Mat::Paint, wall);
            // where the arch springs, and the foot of the pier
            a.block(b, along(wide - 0.07, step * 0.5), side(0.0, DEEP + 0.07), (foot.1 + tall - 0.16, foot.1 + tall), Mat::Paint, trim);
            if !rail {
                a.block(b, along(wide - 0.05, step * 0.5), side(0.0, DEEP + 0.05), (foot.0, foot.1 + 0.28), Mat::Paint, trim);
            }
            const N: usize = 6;
            for i in 0..N {
                let (s, t) = (i as f32 / N as f32, (i + 1) as f32 / N as f32);
                let half = wide * (1.0 - ((s + t) * 0.5).powi(2)).sqrt();
                a.block(b, along(half, wide), side(0.0, DEEP), (foot.1 + tall + s * wide, foot.1 + tall + t * wide), Mat::Paint, wall);
            }
        }
        a.block(b, (m - step * 0.5, m + step * 0.5), side(0.0, DEEP), (top, top + 0.12), Mat::Paint, wall);
        a.block(b, (m - step * 0.5, m + step * 0.5), side(0.0, DEEP + 0.08), (top + 0.12, top + 0.30), Mat::Paint, trim);
        if rail {
            a.block(b, (m - step * 0.5, m + step * 0.5), side(0.0, DEEP + 0.08), (foot.0, foot.1), Mat::Paint, trim);
            a.block(b, (m - wide, m + wide), side(DEEP - 0.20, DEEP - 0.06), (foot.1 + 0.88, foot.1 + 0.98), Mat::Paint, trim);
            for i in 0..7 {
                let x = m + (i as f32 / 3.0 - 1.0) * (wide - 0.16);
                a.block(b, (x - 0.045, x + 0.045), side(DEEP - 0.17, DEEP - 0.08), (foot.1, foot.1 + 0.88), Mat::Paint, trim);
            }
        }
    }
}

/// Windows with a frame, a cross of bars, a sill and a lintel.
#[allow(clippy::too_many_arguments)]
fn windows(b: &mut Build, from: Vec2, to: Vec2, middle: Vec2, n: usize, foot: f32, tall: f32, wide: f32) {
    let (a, side) = outer(from, to, middle);
    let step = from.distance(to) / n as f32;
    let trim = tint(TRIM);
    for k in 0..n {
        let m = (k as f32 + 0.5) * step;
        a.block(b, (m - wide, m + wide), side(-0.1, 0.04), (foot, foot + tall), Mat::Paint, Some(vec2(pack(GLASS), 1.0)));
        for x in [-wide, 0.0, wide] {
            let w = if x == 0.0 { 0.035 } else { 0.10 };
            a.block(b, (m + x - w, m + x + w), side(0.0, if x == 0.0 { 0.09 } else { 0.16 }), (foot, foot + tall), Mat::Paint, trim);
        }
        a.block(b, (m - wide, m + wide), side(0.0, 0.09), (foot + tall * 0.62, foot + tall * 0.62 + 0.07), Mat::Paint, trim);
        a.block(b, (m - wide - 0.2, m + wide + 0.2), side(0.0, 0.26), (foot - 0.12, foot), Mat::Paint, trim);
        a.block(b, (m - wide - 0.2, m + wide + 0.2), side(0.0, 0.20), (foot + tall, foot + tall + 0.2), Mat::Paint, trim);
    }
}

/// Clipped hedges: how high, and where they run.
const HEDGES: [(f32, &[Vec2]); 6] = [
    (0.9, &[vec2(-449.2, -82.4), vec2(-441.6, -73.6), vec2(-406.8, -56.4)]),
    (1.6, &[vec2(-380.4, -99.0), vec2(-362.4, -124.4)]),
    (1.2, &[vec2(-379.6, -94.8), vec2(-354.0, -74.4)]),
    (1.1, &[vec2(-424.0, -166.0), vec2(-401.6, -155.8), vec2(-377.6, -147.0)]),
    (0.8, &[vec2(-469.6, -115.0), vec2(-468.2, -99.0), vec2(-463.2, -91.0), vec2(-452.4, -97.2)]),
    (1.1, &[vec2(-457.6, -211.0), vec2(-457.2, -197.0), vec2(-452.0, -185.2), vec2(-441.0, -175.2)]),
];
/// Beds of shrubs, some of them in flower.
const BEDS: [&[Vec2]; 6] = [
    &[vec2(-498.0, -196.0), vec2(-495.6, -187.0), vec2(-491.0, -177.0), vec2(-483.0, -165.6), vec2(-475.0, -158.0)],
    &[vec2(-476.4, -206.4), vec2(-476.4, -193.0), vec2(-472.4, -182.4), vec2(-464.0, -172.0), vec2(-461.0, -170.0)],
    &[vec2(-450.8, -190.8), vec2(-439.0, -177.6), vec2(-418.0, -166.4), vec2(-400.0, -158.8), vec2(-378.0, -149.6)],
    &[vec2(-405.6, -135.2), vec2(-395.6, -126.0), vec2(-387.6, -122.0)],
    &[vec2(-450.0, -81.0), vec2(-442.8, -72.0), vec2(-430.0, -65.0), vec2(-407.6, -54.4)],
    &[vec2(-450.0, -155.0), vec2(-436.0, -147.0), vec2(-418.0, -138.0)],
];
const PALMS: &[Vec2] = &[vec2(-407.6, -130.0), vec2(-398.0, -132.4), vec2(-385.6, -127.0), vec2(-379.6, -115.0), vec2(-375.6, -110.0), vec2(-390.0, -113.0), vec2(-449.0, -85.6), vec2(-442.4, -75.0), vec2(-430.0, -68.8), vec2(-418.0, -62.8), vec2(-407.6, -57.6), vec2(-398.0, -63.6), vec2(-382.4, -81.6), vec2(-364.8, -140.4), vec2(-363.6, -129.6), vec2(-350.0, -142.4), vec2(-348.4, -130.4), vec2(-498.8, -195.6), vec2(-488.4, -170.0), vec2(-476.4, -204.0), vec2(-471.6, -182.8), vec2(-452.4, -96.4), vec2(-465.6, -93.6)];
/// Lamps along the terrace, the court, the drive and the path below.
const LAMPS: &[Vec2] = &[vec2(-447.2, -83.2), vec2(-436.0, -74.4), vec2(-422.0, -67.6), vec2(-408.8, -61.4), vec2(-397.2, -68.8), vec2(-383.2, -84.8), vec2(-378.6, -109.2), vec2(-394.4, -110.8), vec2(-411.6, -140.4), vec2(-426.4, -148.8), vec2(-441.6, -157.6), vec2(-406.4, -134.0), vec2(-385.6, -128.4), vec2(-458.0, -69.5), vec2(-440.0, -64.0), vec2(-424.0, -56.0), vec2(-408.0, -47.0)];
/// Kerbs of the drive, the car parks and the lawns between them.
const KERBS: [&[Vec2]; 4] = [
    &[vec2(-512.0, -178.0), vec2(-515.0, -194.0), vec2(-512.0, -208.0), vec2(-500.0, -216.0), vec2(-480.0, -221.0), vec2(-468.0, -220.0), vec2(-464.0, -210.0), vec2(-460.0, -196.0), vec2(-455.0, -184.0), vec2(-442.0, -173.0), vec2(-426.0, -164.0), vec2(-402.0, -154.0), vec2(-378.0, -145.0), vec2(-367.0, -137.6), vec2(-342.0, -139.0)],
    &[vec2(-361.0, -128.0), vec2(-370.0, -126.0), vec2(-376.0, -118.0), vec2(-386.0, -112.0), vec2(-394.0, -113.0), vec2(-395.0, -118.0), vec2(-398.0, -122.0), vec2(-410.0, -128.0), vec2(-413.0, -142.0), vec2(-426.0, -147.0), vec2(-440.0, -154.0), vec2(-450.0, -163.0), vec2(-460.0, -156.0), vec2(-470.0, -150.0), vec2(-486.0, -142.0), vec2(-500.0, -156.0), vec2(-512.0, -178.0)],
    &[vec2(-409.0, -136.0), vec2(-405.0, -137.0), vec2(-390.0, -135.0), vec2(-383.0, -130.0), vec2(-383.0, -124.0), vec2(-387.0, -120.0), vec2(-392.0, -119.0), vec2(-397.0, -126.0), vec2(-407.0, -129.0), vec2(-409.0, -136.0)],
    &[vec2(-330.0, -100.0), vec2(-344.0, -82.0), vec2(-354.0, -76.0), vec2(-381.0, -97.0), vec2(-362.0, -124.0), vec2(-354.0, -127.0)],
];

/// Everything planted and paved around the clubhouse. Where which bed lies is
/// from the aerial photograph; what grows there is made up.
fn garden(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let on = |p: Vec2| v3(p, ground(p.x, p.y));
    for (h, (tall, line)) in HEDGES.iter().enumerate() {
        let t = Track::new(line.to_vec());
        let n = (t.len() / 1.5).ceil();
        for k in 0..n as i32 {
            let r = |s: i32| hash3(k, s, 400 + h as i32);
            let (p, d) = t.at((k as f32 + 0.5) * t.len() / n);
            let (d, side) = (v3(d * (0.54 * t.len() / n), 0.0), v3(vec2(-d.y, d.x) * (0.44 + 0.05 * r(4)), 0.0));
            let c = [0.135 + 0.04 * r(5), 0.205 + 0.05 * r(6), 0.075];
            b.taper(on(p) - Vec3::Y * 0.3, d, side, d * 0.98, side * 0.86, tall + 0.3 + 0.08 * r(7), Mat::Roof, tint(c));
        }
    }
    // kerbs follow the ground in short pieces
    for line in KERBS {
        let t = Track::new(line.to_vec());
        let n = (t.len() / 2.5).ceil();
        for k in 0..n as i32 {
            let (p, q) = (t.at(k as f32 * t.len() / n).0, t.at((k + 1) as f32 * t.len() / n).0);
            let (d, y) = ((q - p) * 0.51, on(p).y.max(on(q).y));
            b.block(v3((p + q) * 0.5, y - 0.35), v3(d, 0.0), v3(d.perp().normalize_or_zero() * 0.09, 0.0), 0.47, Mat::Paint, tint([0.66, 0.64, 0.59]));
        }
    }
    // the edge of the terrace: a low wall with a cap
    let t = Track::new(vec![vec2(-450.0, -84.4), vec2(-442.0, -76.0), vec2(-406.4, -58.8)]);
    let n = (t.len() / 3.0).ceil();
    for k in 0..n as i32 {
        let (p, q) = (t.at(k as f32 * t.len() / n).0, t.at((k + 1) as f32 * t.len() / n).0);
        let (d, y, side) = ((q - p) * 0.5, on(p).y.max(on(q).y), (q - p).perp().normalize_or_zero());
        b.block(v3((p + q) * 0.5, y - 0.6), v3(d, 0.0), v3(side * 0.16, 0.0), 1.3, Mat::Paint, tint([0.81, 0.72, 0.57]));
        b.block(v3((p + q) * 0.5, y + 0.7), v3(d, 0.0), v3(side * 0.23, 0.0), 0.10, Mat::Paint, tint(TRIM));
        b.block(v3(p, y - 0.6), v3(d.normalize_or_zero() * 0.24, 0.0), v3(side * 0.24, 0.0), 1.62, Mat::Paint, tint(TRIM));
    }
    // plain lamps on posts
    for p in LAMPS {
        let (p, dark) = (on(*p), tint([0.13, 0.13, 0.12]));
        b.block(p - Vec3::Y * 0.3, Vec3::X * 0.10, Vec3::Z * 0.10, 0.75, Mat::Paint, dark);
        b.block(p + Vec3::Y * 0.4, Vec3::X * 0.045, Vec3::Z * 0.045, 2.7, Mat::Paint, dark);
        b.block(p + Vec3::Y * 3.1, Vec3::X * 0.13, Vec3::Z * 0.13, 0.34, Mat::Paint, Some(vec2(pack([0.93, 0.88, 0.75]), 2.0)));
        b.taper(p + Vec3::Y * 3.44, Vec3::X * 0.20, Vec3::Z * 0.20, Vec3::X * 0.04, Vec3::Z * 0.04, 0.16, Mat::Paint, dark);
    }
    // tables under plain sunshades
    for (k, p) in [vec2(-443.6, -87.6), vec2(-436.8, -81.2), vec2(-430.8, -77.6), vec2(-424.4, -74.4), vec2(-418.0, -71.2), vec2(-411.6, -68.0)].into_iter().enumerate() {
        let p = on(p);
        b.block(p - Vec3::Y * 0.1, Vec3::X * 0.03, Vec3::Z * 0.03, 2.5, Mat::Paint, tint([0.42, 0.31, 0.21]));
        b.round(p, &[(0.70, 0.55), (0.75, 0.55), (0.751, 0.0)], 10, Mat::Paint, vec2(pack([0.52, 0.40, 0.28]), 0.0));
        let c = vec2(pack(if k % 2 == 0 { [0.86, 0.81, 0.70] } else { [0.80, 0.74, 0.62] }), 0.0);
        b.round(p, &[(2.12, 0.0), (2.10, 1.55), (2.18, 1.55), (2.62, 0.05)], 8, Mat::Paint, c);
        for e in [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
            let side = vec3(e.z, 0.0, e.x);
            b.block(p + e * 0.95 - Vec3::Y * 0.05, e * 0.2, side * 0.2, 0.50, Mat::Paint, tint([0.46, 0.35, 0.25]));
            b.block(p + e * 1.13 + Vec3::Y * 0.45, e * 0.03, side * 0.2, 0.42, Mat::Paint, tint([0.46, 0.35, 0.25]));
        }
    }
}

/// Under the roofs of the clubhouse?
fn in_club(q: Vec2) -> bool {
    let q = Vec2::from_angle(-CLUB.1).rotate(q - CLUB.0);
    [(-42.5, 36.0, -19.8, 19.8), (6.0, 41.0, 10.0, 25.2), (8.2, 22.2, -27.8, -14.0)].iter().any(|r| q.x > r.0 && q.x < r.1 && q.y > r.2 && q.y < r.3)
}

/// Rows of bays at the clubhouse: how many of them are taken, and their middle.
const ROWS: [(f32, &[Vec2]); 14] = [
    (0.80, &[vec2(-460.6, -213.0), vec2(-459.6, -204.0), vec2(-455.6, -194.0), vec2(-449.6, -184.4), vec2(-444.4, -177.6)]),
    (0.75, &[vec2(-483.6, -217.6), vec2(-472.0, -218.4)]),
    (0.85, &[vec2(-497.0, -213.6), vec2(-507.6, -205.6), vec2(-511.6, -194.0), vec2(-510.6, -185.6), vec2(-506.4, -174.0), vec2(-503.6, -167.6)]),
    (0.70, &[vec2(-499.6, -159.6), vec2(-488.0, -144.0)]),
    (0.80, &[vec2(-500.8, -191.6), vec2(-497.6, -181.6), vec2(-490.4, -167.6), vec2(-485.6, -160.8)]),
    (0.80, &[vec2(-492.8, -201.6), vec2(-489.6, -186.0), vec2(-482.4, -173.0), vec2(-477.6, -165.6)]),
    (0.80, &[vec2(-480.8, -205.6), vec2(-480.0, -193.0), vec2(-474.8, -181.0), vec2(-468.4, -171.2)]),
    (0.80, &[vec2(-472.4, -204.0), vec2(-470.0, -192.0), vec2(-464.4, -182.0), vec2(-457.6, -173.6)]),
    (0.40, &[vec2(-438.8, -170.0), vec2(-421.6, -160.0), vec2(-398.0, -150.4), vec2(-372.0, -140.6)]),
    (0.55, &[vec2(-449.0, -159.6), vec2(-436.0, -151.6)]),
    (0.65, &[vec2(-364.8, -119.6), vec2(-376.8, -101.6)]),
    (0.55, &[vec2(-350.4, -113.0), vec2(-360.8, -97.6)]),
    (0.55, &[vec2(-339.6, -96.4), vec2(-346.8, -85.6)]),
    (0.40, &[vec2(-374.4, -89.6), vec2(-361.6, -80.0)]),
];

/// Hole and flag: a stick and a plain cloth.
fn pin(b: &mut Build, p: Vec3, k: i32) {
    b.block(p - Vec3::Y * 0.1, Vec3::X * 0.018, Vec3::Z * 0.018, 2.25, Mat::Paint, tint([0.88, 0.86, 0.78]));
    // (a plain cloth: red, white or yellow by how far back the hole is)
    let c = [[0.78, 0.13, 0.11], [0.90, 0.89, 0.86], [0.90, 0.76, 0.18]][k as usize % 3];
    let (u, w) = (vec3(0.94, 0.0, 0.34), Vec3::Y);
    let q = [p + w * 1.75, p + u * 0.48 + w * 1.82, p + u * 0.48 + w * 2.10, p + w * 2.12];
    let uv = [vec2(pack(c), 0.0); 4];
    b.quad(q, uv, Mat::Paint);
    b.quad([q[3], q[2], q[1], q[0]], uv, Mat::Paint);
}

pub fn plan() -> Plan {
    let mut relief = Relief::load(PALOS_VERDES);
    let mut far = Relief::load("PalosVerdes_far");
    let j = read_json(PALOS_VERDES);
    for h in far.h.iter_mut().filter(|h| **h < 0.6) {
        *h = -25.0;
    }
    let level = relief.at(PAD.0.x, PAD.0.y);
    for (k, h) in relief.h.iter_mut().enumerate() {
        let q = vec2(relief.x0 + (k % relief.w) as f32 * relief.cell, relief.z0 + (k / relief.w) as f32 * relief.cell);
        *h = mix(*h, level, smooth(13.0, 7.0, q.distance(PAD.0)));
    }
    let ground = |x: f32, z: f32| paris::ground_of(&relief, x, z);
    let sheet = Arc::new(Sheet::load());
    let tones: Vec<[f32; 3]> = floats(&j["tones"]).chunks_exact(3).map(|c| matter([c[0], c[1], c[2]])).collect();
    let tone = |k: f32| tones.get(k as usize).copied().unwrap_or([0.5; 3]);
    let houses: Vec<House> = floats(&j["houses"])
        .chunks_exact(9)
        .map(|h| House { c: vec2(h[0], h[1]), half: vec2(h[2], h[3]), u: Vec2::from_angle(h[4]), eave: h[5], rise: h[6], hip: h[7] > 0.5, tone: tone(h[8]), shop: false })
        .collect();
    let mut b = Build::default();
    for (k, h) in houses.iter().enumerate() {
        h.build(&mut b, &ground, k as i32);
    }

    clubhouse(&mut b, &ground);
    garden(&mut b, &ground);

    // ---- the hillside beyond, only to look at ----
    let solid = b.t.len();
    for (k, h) in floats(&j["beyond"]).chunks_exact(7).enumerate() {
        let house = House { c: vec2(h[0], h[1]), half: vec2(h[2], h[3]), u: Vec2::from_angle(h[4]), eave: far.at(h[0], h[1]) + h[5], rise: 0.0, hip: false, tone: tone(h[6]), shop: false };
        house.build(&mut b, &|x, z| far.at(x, z) - 2.0, k as i32);
    }
    // ponds
    for p in list(&j["ponds"]).iter().map(floats).filter(|p| p.len() > 7) {
        let q = campus::ring(paris::points(&p[1..]));
        for t in campus::triangles(&q) {
            let i = t.map(|i| b.vert(v3(q[i], p[0]), Vec3::Y, q[i] * 0.4, Mat::River));
            b.ghost.push(i);
        }
    }
    let rest = b.t.split_off(solid);
    b.ghost.extend(rest);

    // ---- flags, cars ----
    let from = b.t.len();
    for (k, p) in floats(&j["pins"]).chunks_exact(2).enumerate() {
        pin(&mut b, Vec3::new(p[0], ground(p[0], p[1]), p[1]), k as i32);
    }
    let blocked = |q: Vec2| {
        houses.iter().any(|h| {
            let d = q - h.c;
            d.dot(h.u).abs() < h.half.x + 0.7 && d.perp_dot(h.u).abs() < h.half.y + 0.7
        })
    };
    let ways = streets(&j);
    let mut seed = 0;
    let mut stand: Vec<Vec2> = Vec::new();
    for s in ways.iter().filter(|s| s.0 < 0.5 && s.1 > 7.0) {
        let t = Track::new(s.2.clone());
        let mut at = 8.0;
        while at < t.len() - 7.0 {
            seed += 1;
            let (p, d) = t.at(at);
            let q = p + vec2(-d.y, d.x) * if seed % 2 == 0 { 1.0 } else { -1.0 } * (s.1 * 0.5 - 1.1);
            at += 5.0;
            if q.abs().max_element() < HALF - 12.0 && hash3(seed, 1, 31) < 0.16 && q.length() < 700.0 && !blocked(q) && stand.iter().all(|o| o.distance_squared(q) > 30.0) {
                stand.push(q);
                car(&mut b, v3(q, ground(q.x, q.y) + 0.03), d, seed);
            }
        }
    }
    // the car parks: bays where the photograph has them, most of them taken
    let white = [vec2(pack([0.74, 0.74, 0.71]), 0.0); 4];
    for (r, (full, row)) in ROWS.iter().enumerate() {
        let t = Track::new(row.to_vec());
        for k in 0..=(t.len() / 2.75) as i32 {
            let (p, d) = t.at(k as f32 * 2.75);
            let side = vec2(-d.y, d.x);
            let y = |q: Vec2| v3(q, ground(q.x, q.y) + 0.035);
            b.decal([p - side * 2.6 - d * 0.05, p - side * 2.6 + d * 0.05, p + side * 2.6 + d * 0.05, p + side * 2.6 - d * 0.05].map(y), white, Mat::Paint);
            let (q, id) = (p + d * 1.37, 9000 + r as i32 * 100 + k);
            if hash3(id, 3, 7) < *full && k < (t.len() / 2.75) as i32 {
                car(&mut b, v3(q + side * (hash3(id, 5, 7) * 0.5 - 0.25), ground(q.x, q.y) + 0.03), if hash3(id, 4, 7) < 0.5 { side } else { -side }, id);
            }
        }
    }
    let some = b.t.split_off(from);
    b.fine.extend(some);

    // ---- trees where the survey has them ----
    let mut near: Vec<(f32, (Vec3, f32, Species))> = Vec::new();
    let mut woods = Vec::new();
    let mut fans = HashMap::new();
    let palm = |q: Vec2, h: f32, wide: f32, b: &mut Build, fans: &mut HashMap<_, _>, woods: &mut Vec<_>| {
        let y = ground(q.x, q.y);
        if COURSES.iter().any(|c| !clear_by(ROOM, c, PAD, v3(q, y), wide, h)) {
            return;
        }
        b.round(v3(q, y - 0.4), &[(0.0, 0.34), (1.2, 0.22), (h - 0.4, 0.15)], 6, Mat::Paint, vec2(pack([0.47, 0.41, 0.34]), 0.0));
        fans.insert(key(q.x, q.y), (h, wide, 1.0));
        woods.push((v3(q, y), wide, h, Species::Palm));
    };
    for (k, q) in PALMS.iter().enumerate() {
        palm(*q, 7.0 + 3.5 * hash3(k as i32, 1, 77), 2.7, &mut b, &mut fans, &mut woods);
    }
    for (r, bed) in BEDS.iter().enumerate() {
        let t = Track::new(bed.to_vec());
        for k in 0..(t.len() / 3.2) as i32 {
            let h = |s: i32| hash3(k, s, 500 + r as i32);
            let (p, d) = t.at(k as f32 * 3.2 + 1.0 + h(1));
            let q = p + vec2(-d.y, d.x) * (h(2) - 0.5);
            let rad = 0.30 + 0.16 * h(3);
            let p = v3(q, ground(q.x, q.y) - 0.1);
            fans.insert(key(p.x, p.z), (rad * 3.6, rad * (2.0 + h(4)), if h(5) < 0.35 { FLOWERS } else { 0.62 }));
            near.push((0.0, (p, rad, Species::Broadleaf)));
        }
    }
    for t in floats(&j["trees"]).chunks_exact(4) {
        let (q, h) = (vec2(t[0], t[1]), t[2].clamp(2.2, 30.0));
        let y = ground(q.x, q.y);
        // (none on the edge of a cliff or in a gully, where the rock is rounded off)
        let steep = (0..8).any(|k| { let d = q + Vec2::from_angle(k as f32 * 0.785) * 3.0; (ground(d.x, d.y) - y).abs() > 1.9 });
        if q.abs().max_element() > HALF - 8.0 || y < 2.0 || steep || in_club(q) {
            continue;
        }
        if t[3] < 0.0 {
            let wide = (-t[3] * 1.3).clamp(2.0, 3.4);
            palm(q, h, wide, &mut b, &mut fans, &mut woods);
            continue;
        }
        let rad = (t[3] / 1.12).clamp(h / 3.6, h / 2.4);
        let p = v3(q, y - (rad * 3.6 - h).min(1.2 + rad * 0.5) - 0.1);
        if COURSES.iter().any(|c| !clear_by(ROOM, c, PAD, p, rad, rad * 3.6)) {
            continue;
        }
        if h > 4.0 && q.length() < 520.0 {
            // crowns the wind keeps low and wide
            fans.insert(key(p.x, p.z), (rad * 3.6, (t[3] * 1.05).min(rad * 1.45), 0.62));
        }
        near.push((q.length(), (p, rad, Species::Broadleaf)));
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    for t in floats(&j["woods"]).chunks_exact(3) {
        woods.push((Vec3::new(t[0], far.at(t[0], t[1]) - 0.8, t[1]), (t[2] / 3.0).min(6.0), t[2], Species::Broadleaf));
    }
    for (_, (p, r, sp)) in near.split_off(near.len().min(1100)) {
        fans.remove(&key(p.x, p.z));
        woods.push((p, r, r * sp.height_k(), sp));
    }

    // heights with the houses on them, for light and shade
    let n = (2.0 * HALF / 2.0) as usize + 1;
    let mut roofs = Relief { w: n, d: n, x0: -HALF, z0: -HALF, cell: 2.0, h: Vec::with_capacity(n * n), near: None };
    for k in 0..n * n {
        roofs.h.push(ground((k % n) as f32 * 2.0 - HALF, (k / n) as f32 * 2.0 - HALF));
    }
    for h in &houses {
        let e = Vec2::splat(h.half.length());
        let k = |v: f32| ((v + HALF) / 2.0).clamp(0.0, n as f32 - 1.0) as usize;
        for z in k(h.c.y - e.y)..=k(h.c.y + e.y) {
            for x in k(h.c.x - e.x)..=k(h.c.x + e.x) {
                let d = vec2(x as f32 * 2.0 - HALF, z as f32 * 2.0 - HALF) - h.c;
                if d.dot(h.u).abs() < h.half.x && d.perp_dot(h.u).abs() < h.half.y {
                    roofs.h[z * n + x] = roofs.h[z * n + x].max(h.eave + h.rise * 0.5);
                }
            }
        }
    }
    // the clubhouse, roughly
    for (k, h) in roofs.h.iter_mut().enumerate() {
        let d = vec2((k % n) as f32 * 2.0 - HALF, (k / n) as f32 * 2.0 - HALF) - CLUB.0;
        let q = vec2(d.dot(Vec2::from_angle(CLUB.1)), Vec2::from_angle(CLUB.1).perp_dot(d));
        if q.x > -41.0 && q.x < 34.0 && q.y > -17.0 && q.y < if q.x > 6.0 { 23.0 } else { 15.0 } {
            *h = h.max(CLUB.2 - 3.0);
        }
    }
    let map = sheet.px.clone();
    Plan {
        relief,
        far,
        half: HALF,
        shape: Box::new(Links { sheet, fans }),
        voxel: 2.0,
        steep: 99.0,
        build: b,
        caves: Vec::new(),
        trees: near.into_iter().map(|t| t.1).collect(),
        woods,
        sights: Vec::new(),
        water: vec![(Vec3::new(0.0, -0.5, 0.0), Vec3::new(2.0 * HALF, 1.0, 2.0 * HALF), Color::new(0.06, 0.27, 0.36, 0.4))],
        stream: Vec::new(),
        stream_w: 0.0,
        pad: PAD,
        map,
        roofs: Some(roofs),
    }
}

/// Every course: the trees keep clear of all of them.
const COURSES: [&[(f32, f32, f32, u8)]; 4] = [LINKS, BEACH, HILL, SWEEP];

/// Along the fairways from the first tee to the ponds and home.
pub const LINKS: &[(f32, f32, f32, u8)] = &[
    (-418.0, 59.4, 10.0, 0),
    (-364.0, 64.4, 29.0, 0),
    (-204.0, 65.6, 41.0, 0),
    (-52.0, 70.0, 80.0, 0),
    (16.0, 67.5, 111.0, 0),
    (121.0, 71.3, 81.0, 0),
    (126.0, 75.2, 36.0, 0),
    (76.0, 75.9, 8.0, 0),
    (-94.0, 75.1, -44.0, 0),
    (-174.0, 75.0, -79.0, 0),
    (-254.0, 74.9, -69.0, 0),
    (-264.0, 81.8, -152.0, 0),
    (-204.0, 85.9, -204.0, 0),
    (-89.0, 101.0, -279.0, 0),
    (-4.0, 101.7, -259.0, 0),
    (196.0, 104.3, -209.0, 0),
    (286.0, 102.7, -164.0, 0),
    (396.0, 104.7, -74.0, 0),
    (466.0, 108.1, -34.0, 0),
    (500.0, 104.1, 8.0, 0),
    (461.0, 96.6, 52.0, 0),
    (376.0, 94.1, 28.0, 0),
    (306.0, 92.9, -39.0, 0),
    (116.0, 87.8, -109.0, 0),
    (16.0, 84.1, -94.0, 0),
    (-104.0, 76.8, -64.0, 0),
    (-224.0, 74.7, -24.0, 0),
    (-324.0, 68.0, -4.0, 0),
    (-394.0, 62.1, 8.0, 5),
];

/// Over the edge, along the beach below the cliffs, up again and home on the trail.
pub const BEACH: &[(f32, f32, f32, u8)] = &[
    (-418.0, 60.4, 10.0, 0),
    (-380.0, 64.3, 32.0, 0),
    (-370.0, 56.1, 68.0, 0),
    (-402.0, 46.7, 100.0, 0),
    (-524.0, 33.6, 124.0, 0),
    (-624.0, 21.2, 154.0, 0),
    (-632.0, 14.0, 186.0, 0),
    (-592.0, 10.0, 206.0, 0),
    (-519.0, 7.0, 198.0, 0),
    (-444.0, 19.0, 188.0, 0),
    (-254.0, 14.4, 198.0, 0),
    (-74.0, 8.4, 254.0, 0),
    (26.0, 14.8, 270.0, 0),
    (126.0, 17.2, 278.0, 0),
    (286.0, 9.3, 341.0, 0),
    (341.0, 17.2, 398.0, 0),
    (381.0, 20.8, 448.0, 0),
    (428.0, 35.8, 478.0, 0),
    (474.0, 68.1, 436.0, 0),
    (508.0, 73.1, 371.0, 0),
    (466.0, 72.1, 316.0, 0),
    (406.0, 73.8, 266.0, 0),
    (351.0, 75.4, 221.0, 0),
    (266.0, 70.1, 196.0, 0),
    (96.0, 63.5, 218.0, 0),
    (-4.0, 56.8, 206.0, 0),
    (-64.0, 65.6, 151.0, 0),
    (-164.0, 59.0, 118.0, 0),
    (-274.0, 57.8, 101.0, 0),
    (-409.0, 57.8, 36.0, 0),
    (-434.0, 59.1, 4.0, 5),
];

/// Up through the streets on the hillside and down again.
pub const HILL: &[(f32, f32, f32, u8)] = &[
    (-416.0, 61.0, 1.0, 0),
    (-364.0, 69.6, -4.0, 0),
    (-324.0, 77.5, -124.0, 0),
    (-184.0, 94.3, -254.0, 0),
    (-196.0, 102.5, -454.0, 0),
    (-174.0, 109.3, -564.0, 0),
    (-214.0, 119.0, -664.0, 0),
    (-224.0, 128.8, -754.0, 0),
    (-190.0, 143.0, -806.0, 0),
    (-140.0, 146.0, -798.0, 0),
    (-139.0, 133.0, -694.0, 0),
    (-94.0, 130.9, -639.0, 0),
    (-14.0, 138.2, -584.0, 0),
    (136.0, 154.3, -479.0, 0),
    (196.0, 159.7, -534.0, 0),
    (266.0, 170.8, -574.0, 0),
    (386.0, 185.7, -504.0, 0),
    (426.0, 189.0, -444.0, 0),
    (366.0, 181.0, -414.0, 0),
    (281.0, 166.0, -374.0, 0),
    (206.0, 143.0, -308.0, 0),
    (136.0, 132.0, -294.0, 0),
    (-64.0, 116.3, -344.0, 0),
    (-146.0, 110.0, -270.0, 0),
    (-222.0, 98.0, -176.0, 0),
    (-304.0, 83.0, -49.0, 0),
    (-354.0, 73.7, -14.0, 0),
    (-409.0, 61.7, 10.0, 5),
];

/// A wide round over the course and out over the water, for planes too.
pub const SWEEP: &[(f32, f32, f32, u8)] = &[
    (-418.0, 60.4, 10.0, 0),
    (-344.0, 74.4, 26.0, 0),
    (-244.0, 83.4, 41.0, 0),
    (-124.0, 93.4, 56.0, 0),
    (16.0, 99.4, 51.0, 0),
    (146.0, 106.6, 26.0, 0),
    (276.0, 114.6, -4.0, 0),
    (396.0, 122.0, 16.0, 0),
    (486.0, 119.4, 96.0, 0),
    (526.0, 117.1, 206.0, 0),
    (506.0, 110.4, 316.0, 0),
    (426.0, 101.6, 396.0, 0),
    (306.0, 58.0, 426.0, 0),
    (176.0, 52.0, 406.0, 0),
    (36.0, 46.0, 376.0, 0),
    (-104.0, 40.0, 346.0, 0),
    (-244.0, 36.0, 316.0, 0),
    (-384.0, 34.0, 286.0, 0),
    (-514.0, 34.0, 246.0, 0),
    (-609.0, 32.0, 176.0, 0),
    (-649.0, 56.0, 76.0, 0),
    (-624.0, 67.0, -24.0, 0),
    (-574.0, 75.8, -94.0, 0),
    (-519.0, 73.5, -64.0, 0),
    (-464.0, 60.8, -14.0, 5),
];

/// Ways that must be free and spots that must not, for the tests.
#[cfg(test)]
pub fn probes() -> (Vec<(Vec3, Vec3)>, Vec<Vec3>) {
    let v = Vec3::new;
    (
        vec![
            // along the beach, over the first fairway
            (v(-344.0, 6.0, 186.0), v(-254.0, 6.0, 198.0)),
            (v(-300.0, 74.0, 30.0), v(-120.0, 74.0, 60.0)),
        ],
        // the roof of the great hall, the hill
        vec![v(-448.4, 72.6, -122.5), v(600.0, 100.0, -300.0)],
    )
}
