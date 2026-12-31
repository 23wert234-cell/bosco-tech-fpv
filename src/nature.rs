//! Vegetation and water: the foliage atlas, modelled trees with distance
//! LODs, streamed grass, undergrowth, carved lakes and the water surface.
//!
//! Every plant is drawn with one alpha-cutout material from one atlas. The
//! alpha of a vertex colour is not transparency there: it is how far the wind
//! moves that vertex (0 = rooted, 1 = free tip).
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use super::*;

pub const GRASS_NAMES: [&str; 5] = ["OFF", "LOW", "MEDIUM", "HIGH", "ULTRA"];
pub const WATER_NAMES: [&str; 3] = ["LOW", "MEDIUM", "HIGH"];

// ---- per-world look ----

/// What grows in a world, and how much of it.
pub struct Biome {
    /// share of open ground that carries grass, 0..1
    pub grass: f32,
    /// blade length in metres
    pub blade: f32,
    /// fresh and dry blade colours; patches of ground mix between them
    pub fresh: [f32; 3],
    pub dry: [f32; 3],
    pub dryness: f32,
    pub flowers: f32,
    /// bushes scattered over the map
    pub bushes: usize,
    /// extra trees, planted in clumps away from the course
    pub woods: usize,
    /// lake radius in metres (0 = none) and the colour of its water
    pub lake: f32,
    pub water: [f32; 3],
}

pub fn biome(world: &str) -> Biome {
    let meadow = [0.27, 0.40, 0.12];
    let lush = [0.20, 0.36, 0.11];
    let olive = [0.36, 0.38, 0.17];
    let straw = [0.60, 0.51, 0.27];
    let b = |grass, blade, fresh, dry, dryness, flowers, bushes, woods, lake, water| Biome {
        grass, blade, fresh, dry, dryness, flowers, bushes, woods, lake, water,
    };
    let pond = [0.08, 0.21, 0.23];
    // mineral-rich quarry water
    let turquoise = [0.09, 0.36, 0.40];
    match world {
        crate::minigames::arena::DUNES => b(0.10, 0.36, olive, [0.66, 0.54, 0.30], 0.85, 0.0, 200, 30, 42.0, [0.07, 0.29, 0.33]),
        // straw poking through the snow; its lakes would be frozen over
        places::FROST => b(0.10, 0.34, [0.52, 0.47, 0.34], [0.62, 0.57, 0.44], 0.7, 0.0, 120, 200, 0.0, pond),
        // mown turf
        crate::minigames::arena::LEA => b(0.92, 0.34, meadow, straw, 0.25, 0.22, 240, 160, 60.0, pond),
        crate::minigames::arena::YARD => b(0.14, 0.32, olive, straw, 0.65, 0.02, 120, 50, 46.0, turquoise),
        // the sea and the rivers are already there
        places::LANDWASSER => b(0.96, 0.44, lush, straw, 0.16, 0.30, 380, 0, 0.0, pond),
        places::ETRETAT => b(0.97, 0.42, meadow, straw, 0.34, 0.16, 260, 0, 0.0, [0.07, 0.27, 0.31]),
        places::ODER => b(0.95, 0.36, lush, straw, 0.42, 0.12, 300, 0, 0.0, [0.09, 0.20, 0.18]),
        places::RUDERSDORF => b(0.94, 0.44, lush, straw, 0.42, 0.14, 300, 0, 0.0, [0.10, 0.20, 0.17]),
        places::PETRA => b(0.12, 0.34, olive, [0.66, 0.54, 0.30], 0.85, 0.02, 200, 0, 0.0, pond),
        places::QUARRY => b(0.80, 0.40, olive, straw, 0.55, 0.14, 300, 0, 0.0, turquoise),
        places::COVE => b(0.60, 0.34, olive, straw, 0.55, 0.10, 320, 0, 0.0, [0.05, 0.27, 0.36]),
        places::WADI => b(0.12, 0.34, olive, [0.66, 0.54, 0.30], 0.85, 0.02, 200, 0, 0.0, [0.07, 0.25, 0.24]),
        places::ARENA => b(0.98, 0.30, meadow, straw, 0.12, 0.10, 200, 0, 0.0, pond),
        places::PALOS_VERDES => b(0.92, 0.26, [0.195, 0.225, 0.110], [0.46, 0.40, 0.24], 0.50, 0.03, 70, 0, 0.0, [0.05, 0.22, 0.30]),
        places::SANTA_MONICA => b(0.90, 0.14, lush, straw, 0.44, 0.05, 160, 0, 0.0, [0.09, 0.23, 0.20]),
        places::ALPINE => b(0.98, 0.40, lush, straw, 0.14, 0.15, 260, 0, 0.0, turquoise),
        places::PARIS => b(0.92, 0.15, lush, straw, 0.26, 0.05, 160, 0, 0.0, [0.09, 0.23, 0.15]),
        places::CAMPUS => b(0.80, 0.16, meadow, straw, 0.42, 0.04, 220, 0, 0.0, pond),
        crate::minigames::arena::BOWL => b(1.0, 0.17, meadow, [0.40, 0.46, 0.18], 0.15, 0.04, 90, 110, 48.0, pond),
        crate::minigames::arena::HEATH => b(0.98, 0.42, lush, straw, 0.12, 0.15, 260, 110, 0.0, [0.05, 0.21, 0.28]),
        _ => b(0.6, 0.34, meadow, straw, 0.3, 0.1, 200, 60, 50.0, pond),
    }
}

// ---- atlas ----

/// Atlas cells, 4x4 of them, 256 px each: (column, row)
const CELL_LEAF: (u32, u32) = (0, 0);
const CELL_LEAF2: (u32, u32) = (1, 0);
const CELL_BOUGH: (u32, u32) = (2, 0);
const CELL_FROND: (u32, u32) = (3, 0);
const CELL_BARK: (u32, u32) = (0, 1);
const CELL_BARK_PALM: (u32, u32) = (1, 1);
const CELL_SHADOW: (u32, u32) = (2, 1);
const CELL_FERN: (u32, u32) = (3, 1);
const CELL_GRASS: (u32, u32) = (0, 2);
const CELL_FLOWER: (u32, u32) = (1, 2);
const CELL_REED: (u32, u32) = (2, 2);
const CELL_BUSH: (u32, u32) = (3, 2);
const CELL_IMP_BROAD: (u32, u32) = (0, 3);
const CELL_IMP_PINE: (u32, u32) = (1, 3);
const CELL_IMP_PALM: (u32, u32) = (2, 3);
const CELL_IMP_DEAD: (u32, u32) = (3, 3);

const CELL: usize = 256;
const ATLAS: usize = CELL * 4;

/// (u0, v0, u1, v1) of a cell, kept off its border so mip levels don't bleed
fn cell_uv(c: (u32, u32)) -> (f32, f32, f32, f32) {
    const PAD: f32 = 4.0 / ATLAS as f32;
    let (x, y) = (c.0 as f32 * 0.25, c.1 as f32 * 0.25);
    (x + PAD, y + PAD, x + 0.25 - PAD, y + 0.25 - PAD)
}

struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Self {
        // spread neighbouring seeds apart
        let mut h = seed.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
        h ^= h >> 15;
        h = h.wrapping_mul(0x2c1b_3c6d);
        h ^= h >> 12;
        Rng(h | 1)
    }
    /// 0..1
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

/// One atlas cell being painted, straight-alpha RGBA in 0..1
struct Canvas {
    px: Vec<[f32; 4]>,
}

impl Canvas {
    fn new() -> Self {
        Canvas { px: vec![[0.0; 4]; CELL * CELL] }
    }

    fn put(&mut self, x: i32, y: i32, c: [f32; 3], cover: f32) {
        // a clear border keeps neighbouring cells apart in the mip levels
        const EDGE: i32 = 5;
        if x < EDGE || y < EDGE || x >= CELL as i32 - EDGE || y >= CELL as i32 - EDGE || cover <= 0.0 {
            return;
        }
        let p = &mut self.px[y as usize * CELL + x as usize];
        let a = cover.min(1.0);
        let out = a + p[3] * (1.0 - a);
        for k in 0..3 {
            p[k] = (c[k] * a + p[k] * p[3] * (1.0 - a)) / out;
        }
        p[3] = out;
    }

    /// pointed leaf from `(x, y)` along `ang`, with a pale midrib
    fn leaf(&mut self, x: f32, y: f32, ang: f32, len: f32, wid: f32, col: [f32; 3]) {
        let (s, c) = ang.sin_cos();
        let (ex, ey) = (x + c * len, y + s * len);
        for py in (y.min(ey) - wid) as i32..=(y.max(ey) + wid) as i32 + 1 {
            for px in (x.min(ex) - wid) as i32..=(x.max(ex) + wid) as i32 + 1 {
                let (dx, dy) = (px as f32 - x, py as f32 - y);
                let (u, v) = ((dx * c + dy * s) / len, -dx * s + dy * c);
                if !(0.0..=1.0).contains(&u) {
                    continue;
                }
                let half = wid * 0.5 * (std::f32::consts::PI * u.powf(0.8)).sin();
                let cover = half - v.abs() + 0.5;
                if cover > 0.0 {
                    let rib = if v.abs() < 0.8 { 1.14 } else { 1.0 };
                    let k = rib * (if v > 0.0 { 0.90 } else { 1.04 }) * (0.88 + 0.2 * u);
                    self.put(px, py, [col[0] * k, col[1] * k, col[2] * k], cover);
                }
            }
        }
    }

    /// tapering stroke
    fn stroke(&mut self, a: Vec2, b: Vec2, wa: f32, wb: f32, col: [f32; 3]) {
        let w = wa.max(wb);
        let d = b - a;
        let l2 = d.length_squared().max(1e-6);
        for py in (a.y.min(b.y) - w) as i32 - 1..=(a.y.max(b.y) + w) as i32 + 1 {
            for px in (a.x.min(b.x) - w) as i32 - 1..=(a.x.max(b.x) + w) as i32 + 1 {
                let p = vec2(px as f32, py as f32);
                let t = ((p - a).dot(d) / l2).clamp(0.0, 1.0);
                let half = (wa + (wb - wa) * t) * 0.5;
                self.put(px, py, col, half - p.distance(a + d * t) + 0.5);
            }
        }
    }

    /// curved, tapering blade: root, tip, sideways bow
    fn blade(&mut self, root: Vec2, tip: Vec2, bow: f32, w: f32, lo: [f32; 3], hi: [f32; 3]) {
        const N: usize = 9;
        let side = (tip - root).perp().normalize_or_zero();
        let at = |t: f32| root.lerp(tip, t) + side * bow * (t * (1.0 - t) * 4.0);
        for i in 0..N {
            let (t0, t1) = (i as f32 / N as f32, (i + 1) as f32 / N as f32);
            let c = [0, 1, 2].map(|k| lo[k] + (hi[k] - lo[k]) * t0);
            self.stroke(at(t0), at(t1), w * (1.0 - t0 * 0.9), w * (1.0 - t1 * 0.9), c);
        }
    }

    /// clear pixels take the mean colour: filtering and mip levels would
    /// otherwise pull black into every edge
    fn finish(mut self) -> Vec<[f32; 4]> {
        let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
        for p in &self.px {
            for k in 0..3 {
                sum[k] += p[k] * p[3];
            }
            n += p[3];
        }
        let mean = sum.map(|s| s / n.max(1.0));
        for p in &mut self.px {
            for k in 0..3 {
                p[k] = p[k] * p[3] + mean[k] * (1.0 - p[3]);
            }
        }
        self.px
    }
}

/// leaf tone: near-neutral, the plant's vertex colour does the tinting
fn leaf_tone(r: &mut Rng, k: f32) -> [f32; 3] {
    let warm = r.range(-0.05, 0.05);
    [(0.86 + warm) * k, 0.96 * k, (0.72 - warm) * k]
}

const TWIG: [f32; 3] = [0.55, 0.42, 0.32];

fn paint_leaf_cluster(seed: u32, leaves: usize, len: f32) -> Vec<[f32; 4]> {
    let mut c = Canvas::new();
    let mut r = Rng::new(seed);
    let hub = vec2(128.0, 134.0);
    let mut spots = Vec::new();
    for k in 0..11 {
        let a = k as f32 / 11.0 * std::f32::consts::TAU + r.range(-0.2, 0.2);
        let reach = r.range(66.0, 98.0);
        let tip = hub + Vec2::from_angle(a) * reach;
        c.stroke(hub, tip, 3.4, 1.2, TWIG);
        for i in 0..leaves / 11 {
            let t = r.range(0.12, 1.0);
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            spots.push((hub.lerp(tip, t), a + side * r.range(0.2, 1.1), t));
        }
    }
    // inner, shaded leaves first
    spots.sort_by(|a, b| a.2.total_cmp(&b.2));
    for (p, a, t) in spots {
        let tone = leaf_tone(&mut r, 1.0).map(|v| v * (0.50 + 0.38 * t));
        let k = r.range(0.85, 1.2);
        let l = len * r.range(0.75, 1.15);
        c.leaf(p.x, p.y, a, l, l * 0.44, tone.map(|v| v * k));
    }
    c.finish()
}

/// conifer bough: grows from the bottom edge of the cell to the top
fn paint_bough() -> Vec<[f32; 4]> {
    let mut c = Canvas::new();
    let mut r = Rng::new(77);
    let (root, tip) = (vec2(128.0, 250.0), vec2(128.0, 12.0));
    let mut twigs = Vec::new();
    for i in 0..26 {
        let t = 0.04 + i as f32 / 26.0 * 0.94;
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let reach = 112.0 * (1.0 - t * 0.86) * r.range(0.82, 1.05);
        let p = root.lerp(tip, t);
        twigs.push((p, p + vec2(side * reach, -reach * 0.62)));
    }
    twigs.push((root, tip));
    for (a, b) in twigs {
        let n = (a.distance(b) / 2.0) as usize;
        let d = (b - a).normalize_or_zero();
        for i in 0..n {
            let t = i as f32 / n as f32;
            let p = a.lerp(b, t);
            for s in [-1.0f32, 1.0] {
                let dir = (d + d.perp() * s * r.range(0.6, 1.2)).normalize();
                let k = (0.55 + 0.42 * t) * r.range(0.8, 1.15);
                let l = r.range(9.0, 15.0);
                c.stroke(p, p + dir * l, 2.1, 0.8, [0.78 * k, 0.96 * k, 0.74 * k]);
            }
        }
        c.stroke(a, b, 3.0, 1.2, TWIG);
    }
    c.finish()
}

/// feather palm frond, same orientation as the bough
fn paint_frond() -> Vec<[f32; 4]> {
    let mut c = Canvas::new();
    let mut r = Rng::new(5);
    for i in 0..54 {
        let t = 0.05 + i as f32 / 54.0 * 0.93;
        let p = vec2(128.0, 250.0 - 238.0 * t);
        let reach = 104.0 * (std::f32::consts::PI * (0.12 + 0.82 * t)).sin().max(0.16);
        for s in [-1.0f32, 1.0] {
            let k = r.range(0.62, 1.0);
            let tip = p + vec2(s * reach, -reach * r.range(0.5, 0.75));
            c.blade(p, tip, s * -7.0, 6.0, [0.66 * k, 0.80 * k, 0.50 * k], [0.92 * k, 1.0 * k, 0.70 * k]);
        }
    }
    c.stroke(vec2(128.0, 250.0), vec2(128.0, 14.0), 5.0, 1.6, [0.80, 0.78, 0.48]);
    c.finish()
}

fn paint_fern() -> Vec<[f32; 4]> {
    let mut c = Canvas::new();
    let mut r = Rng::new(31);
    for f in 0..9 {
        let a = -std::f32::consts::FRAC_PI_2 + (f as f32 - 4.0) * 0.30;
        let len = 212.0 - (f as f32 - 4.0).abs() * 16.0;
        let (mut p, mut dir) = (vec2(128.0, 250.0), Vec2::from_angle(a));
        let n = 34;
        for i in 0..n {
            let t = i as f32 / n as f32;
            // the frond arches over under its own weight
            dir = (dir + vec2(0.0, 0.028 * t)).normalize();
            let q = p + dir * (len / n as f32);
            let l = 30.0 * (std::f32::consts::PI * (0.1 + 0.88 * t)).sin();
            let k = (0.52 + 0.45 * t) * r.range(0.88, 1.1);
            for s in [-1.0f32, 1.0] {
                let e = (dir * 0.45 + dir.perp() * s).normalize();
                c.leaf(q.x, q.y, e.y.atan2(e.x), l, 7.0, [0.84 * k, 0.98 * k, 0.60 * k]);
            }
            c.stroke(p, q, 2.4, 2.2, [0.52, 0.58, 0.32]);
            p = q;
        }
    }
    c.finish()
}

fn paint_grass(flowers: bool) -> Vec<[f32; 4]> {
    let mut c = Canvas::new();
    let mut r = Rng::new(if flowers { 97 } else { 13 });
    for i in 0..64 {
        let x = 14.0 + 228.0 * (i as f32 * 0.618).fract();
        // tall blades at the back, short ones in front
        let h = (232.0 - i as f32 * 2.0) * r.range(0.70, 1.0);
        let lean = r.range(-34.0, 34.0) + (x - 128.0) * 0.12;
        let k = r.range(0.78, 1.10);
        let tip = vec2((x + lean).clamp(8.0, 247.0), 250.0 - h);
        c.blade(vec2(x, 252.0), tip, r.range(-10.0, 10.0), r.range(5.0, 7.5), [0.42 * k, 0.46 * k, 0.34 * k], [0.98 * k, 1.0 * k, 0.76 * k]);
    }
    let heads = if flowers { 9 } else { 5 };
    for i in 0..heads {
        let x = 28.0 + 200.0 * (i as f32 * 0.618 + 0.2).fract();
        let top = vec2(x + r.range(-12.0, 12.0), r.range(18.0, 84.0));
        c.stroke(vec2(x, 250.0), top, 2.6, 1.6, [0.62, 0.70, 0.42]);
        if flowers {
            let petal = [[1.0, 0.98, 0.92], [1.0, 0.84, 0.18], [0.72, 0.52, 0.95], [0.98, 0.34, 0.26]][i % 4];
            for p in 0..8 {
                c.leaf(top.x, top.y, p as f32 * 0.785, 12.0, 7.5, petal);
            }
            c.stroke(top, top + vec2(0.5, 0.5), 7.0, 7.0, [0.95, 0.72, 0.15]);
        } else {
            for s in 0..9 {
                let y = top.y + s as f32 * 4.0;
                let e = if s % 2 == 0 { 1.0 } else { -1.0 };
                c.leaf(top.x, y, -1.57 + e * 0.5, 11.0, 5.0, [0.96, 0.88, 0.62]);
            }
        }
    }
    c.finish()
}

fn paint_reeds() -> Vec<[f32; 4]> {
    let mut c = Canvas::new();
    let mut r = Rng::new(41);
    for i in 0..30 {
        let x = 18.0 + 220.0 * (i as f32 * 0.618).fract();
        let k = r.range(0.72, 1.05);
        let tip = vec2((x + r.range(-26.0, 26.0)).clamp(8.0, 247.0), r.range(16.0, 110.0));
        c.blade(vec2(x, 252.0), tip, r.range(-9.0, 9.0), 6.5, [0.44 * k, 0.50 * k, 0.32 * k], [0.90 * k, 0.94 * k, 0.60 * k]);
    }
    for i in 0..5 {
        let x = 40.0 + i as f32 * 42.0;
        let y = r.range(24.0, 60.0);
        c.stroke(vec2(x, 250.0), vec2(x + 3.0, y), 3.0, 2.0, [0.60, 0.62, 0.36]);
        c.stroke(vec2(x + 3.0, y), vec2(x + 3.0, y + 34.0), 9.0, 9.0, [0.46, 0.29, 0.17]);
    }
    c.finish()
}

fn paint_bush() -> Vec<[f32; 4]> {
    let mut c = Canvas::new();
    let mut r = Rng::new(19);
    for k in 0..7 {
        let x = 128.0 + (k as f32 - 3.0) * 26.0;
        c.stroke(vec2(128.0, 250.0), vec2(x, 110.0), 5.0, 2.0, TWIG);
    }
    let mut spots: Vec<(Vec2, f32)> = (0..520)
        .map(|_| {
            let (a, d) = (r.f() * std::f32::consts::TAU, r.f().sqrt());
            (vec2(128.0 + a.cos() * d * 104.0, 142.0 + a.sin() * d * 98.0), d)
        })
        .collect();
    spots.sort_by(|a, b| a.1.total_cmp(&b.1));
    for (p, d) in spots {
        // lit from above, dark at the heart
        let k = (0.42 + 0.26 * d + 0.30 * (1.0 - p.y / 250.0)) * r.range(0.82, 1.18);
        let tone = leaf_tone(&mut r, k);
        let a = (p.y - 150.0).atan2(p.x - 128.0) + r.range(-0.9, 0.9);
        c.leaf(p.x, p.y, a, r.range(13.0, 21.0), 8.5, tone);
    }
    c.finish()
}

/// tileable bark: every wave runs a whole number of times across the cell
fn paint_bark(palm: bool) -> Vec<[f32; 4]> {
    let tau = std::f32::consts::TAU;
    let mut out = vec![[0.0; 4]; CELL * CELL];
    for y in 0..CELL {
        for x in 0..CELL {
            let (u, v) = (x as f32 / CELL as f32, y as f32 / CELL as f32);
            let grain = vn_hash(x as f32, y as f32, 3.0) * 0.10;
            let k = if palm {
                let ring = (v * 9.0 + 0.05 * (u * tau * 2.0).sin()).fract();
                0.52 + 0.40 * ring + grain + 0.06 * (u * tau * 14.0).sin()
            } else {
                // plates split by dark, wandering fissures
                let w = 0.9 * (v * tau * 2.0).sin() + 0.5 * (v * tau * 5.0 + 1.0).sin();
                let a = (u * tau * 7.0 + w).sin().abs();
                let b = (u * tau * 4.0 - w * 1.3 + (v * tau * 3.0).cos()).sin().abs();
                0.34 + 0.46 * a.min(b).powf(0.45) + grain
            };
            let base = if palm { [0.60, 0.50, 0.37] } else { [0.50, 0.42, 0.34] };
            out[y * CELL + x] = [base[0] * k, base[1] * k, base[2] * k, 1.0];
        }
    }
    out
}

/// soft dappled blob for the shadow under a tree
fn paint_shadow() -> Vec<[f32; 4]> {
    let mut out = vec![[0.0; 4]; CELL * CELL];
    for y in 0..CELL {
        for x in 0..CELL {
            let (dx, dy) = (x as f32 / 127.5 - 1.0, y as f32 / 127.5 - 1.0);
            let wob = 0.16 * (vnoise2(x as f32 * 0.035, y as f32 * 0.035, 4.0) - 0.5);
            let d = (dx * dx + dy * dy).sqrt() + wob;
            let edge = ((0.90 - d) / 0.42).clamp(0.0, 1.0);
            let gaps = 0.72 + 0.28 * vnoise2(x as f32 * 0.10, y as f32 * 0.10, 9.0);
            out[y * CELL + x] = [0.05, 0.06, 0.07, edge * edge * (3.0 - 2.0 * edge) * gaps];
        }
    }
    out
}

/// Side view of a whole tree for the far LOD. The proportions match the
/// modelled trees, so the switch doesn't change the silhouette.
fn paint_impostor(sp: Species) -> Vec<[f32; 4]> {
    let mut c = Canvas::new();
    let mut r = Rng::new(200 + sp as u32);
    let bark = [0.42, 0.34, 0.27];
    match sp {
        Species::Pine => {
            c.stroke(vec2(128.0, 252.0), vec2(128.0, 20.0), 10.0, 2.0, bark);
            let n = 1500;
            for i in 0..n {
                // bottom up: upper boughs overlap the ones below
                let t = i as f32 / n as f32;
                let y = 214.0 - 204.0 * t;
                let half = 112.0 * (1.0 - t).powf(0.85) + 3.0;
                let tier = 0.76 + 0.24 * ((t * 11.0).fract());
                let x = r.range(-1.0, 1.0);
                let k = (0.48 + 0.30 * (1.0 - x.abs()) + 0.24 * (t * 11.0).fract()) * r.range(0.8, 1.15);
                let p = vec2(128.0 + x * half * tier, y + x.abs() * half * 0.24);
                c.stroke(p, p + vec2(x.signum() * r.range(6.0, 13.0), 6.0), 4.0, 1.4, [0.78 * k, 0.96 * k, 0.74 * k]);
            }
        }
        Species::Palm => {
            let hub = vec2(128.0, 62.0);
            c.blade(vec2(124.0, 252.0), hub, 6.0, 12.0, [0.52, 0.43, 0.32], [0.46, 0.38, 0.28]);
            c.stroke(vec2(127.0, 160.0), hub, 9.0, 9.0, [0.48, 0.40, 0.30]);
            for i in 0..15 {
                let a = std::f32::consts::PI * (1.0 + i as f32 / 14.0) + r.range(-0.1, 0.1);
                let dir = Vec2::from_angle(a);
                let reach = 108.0;
                let k0 = r.range(0.62, 1.0);
                let mut p = hub;
                for s in 1..=18 {
                    let t = s as f32 / 18.0;
                    let q = hub + dir * reach * t + vec2(0.0, 78.0 * t * t);
                    let d = (q - p).normalize_or_zero();
                    for e in [-1.0f32, 1.0] {
                        let tip = q + (d * 0.6 + d.perp() * e) * 13.0 + vec2(0.0, 5.0);
                        c.stroke(q, tip, 3.2, 1.0, [0.82 * k0, 0.94 * k0, 0.60 * k0]);
                    }
                    c.stroke(p, q, 3.0, 2.0, [0.72, 0.74, 0.44]);
                    p = q;
                }
            }
        }
        Species::DeadTree => {
            fn grow(c: &mut Canvas, r: &mut Rng, p: Vec2, a: f32, len: f32, w: f32, depth: u32) {
                let q = p + Vec2::from_angle(a) * len;
                c.stroke(p, q, w, w * 0.65, [0.62, 0.58, 0.53]);
                if depth > 0 {
                    for s in [-1.0f32, 1.0] {
                        let k = r.range(0.62, 0.80);
                        let turn = s * r.range(0.25, 0.70);
                        grow(c, r, q, a + turn, len * k, w * 0.62, depth - 1);
                    }
                }
            }
            grow(&mut c, &mut r, vec2(128.0, 252.0), -std::f32::consts::FRAC_PI_2, 84.0, 17.0, 5);
        }
        _ => {
            c.stroke(vec2(128.0, 252.0), vec2(128.0, 120.0), 17.0, 8.0, bark);
            for s in [-1.0f32, 1.0] {
                c.stroke(vec2(128.0, 176.0), vec2(128.0 + s * 52.0, 104.0), 8.0, 3.0, bark);
            }
            // ragged clumps, each bright on top and dark below
            let lobes = [(150.0, 150.0, 34.0), (92.0, 148.0, 32.0), (52.0, 124.0, 32.0), (204.0, 120.0, 34.0), (126.0, 118.0, 44.0), (84.0, 88.0, 40.0), (176.0, 80.0, 40.0), (120.0, 46.0, 34.0), (150.0, 54.0, 28.0)];
            let mut spots = Vec::new();
            for i in 0..1900 {
                let (lx, ly, lr) = lobes[i * lobes.len() / 1900];
                let (a, d) = (r.f() * std::f32::consts::TAU, r.f().sqrt() * r.range(0.8, 1.12));
                spots.push((vec2(lx + a.cos() * d * lr, ly + a.sin() * d * lr * 0.86), a, a.sin() * d));
            }
            for (p, a, lift) in spots {
                let k = (0.60 - 0.27 * lift + 0.14 * (1.0 - p.y / 180.0)) * r.range(0.70, 1.18);
                let tone = leaf_tone(&mut r, k);
                c.leaf(p.x, p.y, a, r.range(7.0, 12.0), 6.0, tone);
            }
        }
    }
    c.finish()
}

/// Short grass, in cards of any width: the upper half is mown, the lower one
/// left alone. It repeats sideways, twice as wide as high.
pub fn lawn_image() -> Image {
    let mut c = Canvas::new();
    let mut r = Rng::new(59);
    for (foot, blades) in [(123.0, 46), (251.0, 34)] {
        let mown = foot < 200.0;
        for i in 0..blades {
            let x = 8.0 + 240.0 * (i as f32 * 0.618).fract();
            let h = if mown { r.range(84.0, 114.0) } else { r.range(38.0, 116.0) };
            let lean = if mown { r.range(-20.0, 20.0) } else { r.range(-52.0, 52.0) };
            let k = r.range(0.74, 1.12);
            let tip = vec2((x + lean).clamp(7.0, 249.0), foot - h);
            c.blade(vec2(x, foot), tip, r.range(-7.0, 7.0), r.range(5.5, 8.0), [0.44 * k, 0.48 * k, 0.40 * k], [0.98 * k, 1.0 * k, 0.86 * k]);
        }
    }
    let bytes = c.finish().iter().flat_map(|p| p.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8)).collect();
    Image { bytes, width: CELL as u16, height: CELL as u16 }
}

/// The whole atlas as RGBA8.
pub fn atlas_image() -> Image {
    let cells: Vec<((u32, u32), Box<dyn Fn() -> Vec<[f32; 4]> + Send>)> = vec![
        (CELL_LEAF, Box::new(|| paint_leaf_cluster(1, 150, 40.0))),
        (CELL_LEAF2, Box::new(|| paint_leaf_cluster(2, 230, 29.0))),
        (CELL_BOUGH, Box::new(paint_bough)),
        (CELL_FROND, Box::new(paint_frond)),
        (CELL_BARK, Box::new(|| paint_bark(false))),
        (CELL_BARK_PALM, Box::new(|| paint_bark(true))),
        (CELL_SHADOW, Box::new(paint_shadow)),
        (CELL_FERN, Box::new(paint_fern)),
        (CELL_GRASS, Box::new(|| paint_grass(false))),
        (CELL_FLOWER, Box::new(|| paint_grass(true))),
        (CELL_REED, Box::new(paint_reeds)),
        (CELL_BUSH, Box::new(paint_bush)),
        (CELL_IMP_BROAD, Box::new(|| paint_impostor(Species::Broadleaf))),
        (CELL_IMP_PINE, Box::new(|| paint_impostor(Species::Pine))),
        (CELL_IMP_PALM, Box::new(|| paint_impostor(Species::Palm))),
        (CELL_IMP_DEAD, Box::new(|| paint_impostor(Species::DeadTree))),
    ];
    let mut img = Image::gen_image_color(ATLAS as u16, ATLAS as u16, Color::new(0.0, 0.0, 0.0, 0.0));
    let painted: Vec<_> = std::thread::scope(|s| {
        let jobs: Vec<_> = cells.into_iter().map(|(at, f)| (at, s.spawn(f))).collect();
        jobs.into_iter().map(|(at, j)| (at, j.join().unwrap())).collect()
    });
    for ((cx, cy), px) in painted {
        for (i, p) in px.iter().enumerate() {
            let x = cx as usize * CELL + i % CELL;
            let y = cy as usize * CELL + i / CELL;
            let o = (y * ATLAS + x) * 4;
            for k in 0..4 {
                img.bytes[o + k] = (p[k].clamp(0.0, 1.0) * 255.0) as u8;
            }
        }
    }
    img
}

// ---- mesh building ----

#[derive(Default)]
pub struct Geo {
    pub v: Vec<Vertex>,
    pub i: Vec<u32>,
}

impl Geo {
    pub fn upload(&self, tex: &Texture2D) -> Option<StaticRanges> {
        (!self.i.is_empty()).then(|| StaticRanges::new(&self.v, &self.i, Some(tex.clone())))
    }

    /// Cards only, in meshes small enough for 16 bits.
    pub fn meshes(&self) -> Vec<Mesh> {
        self.v
            .chunks(60_000)
            .map(|v| Mesh { vertices: v.to_vec(), indices: self.i[..v.len() / 4 * 6].iter().map(|&i| i as u16).collect(), texture: None })
            .collect()
    }
}

fn rgba(c: [f32; 3], sway: f32) -> Color {
    Color::new(c[0].clamp(0.0, 1.0), c[1].clamp(0.0, 1.0), c[2].clamp(0.0, 1.0), sway.clamp(0.0, 1.0))
}

impl Geo {
    fn vert(&mut self, p: Vec3, uv: Vec2, c: Color, n: Vec3) {
        let mut v = Vertex::new2(p, uv, c);
        v.normal = Vec4::new(n.x, n.y, n.z, 0.7);
        self.v.push(v);
    }

    /// four corners: bottom left, bottom right, top right, top left
    fn quad(&mut self, p: [Vec3; 4], cell: (u32, u32), c: [Color; 4], n: Vec3) {
        let b = self.v.len() as u32;
        let (u0, v0, u1, v1) = cell_uv(cell);
        let uv = [vec2(u0, v1), vec2(u1, v1), vec2(u1, v0), vec2(u0, v0)];
        for k in 0..4 {
            self.vert(p[k], uv[k], c[k], n);
        }
        self.i.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }

    /// card centred at `c` spanning +-u and +-v
    fn card(&mut self, c: Vec3, u: Vec3, v: Vec3, cell: (u32, u32), col: Color, n: Vec3) {
        self.quad([c - u - v, c + u - v, c + u + v, c - u + v], cell, [col; 4], n);
    }

    /// card standing on `base`: the wind moves its top, not its root
    fn standing(&mut self, base: Vec3, half: Vec3, up: Vec3, cell: (u32, u32), lo: [f32; 3], hi: [f32; 3], n: Vec3, sway: f32) {
        self.quad(
            [base - half, base + half, base + half + up, base - half + up],
            cell,
            [rgba(lo, 0.0), rgba(lo, 0.0), rgba(hi, sway), rgba(hi, sway)],
            n,
        );
    }

    /// tapered tube through `path` (centre, radius)
    fn tube(&mut self, path: &[(Vec3, f32)], sides: usize, cell: (u32, u32), tint: [f32; 3], sway: f32) {
        let (u0, v0, u1, v1) = cell_uv(cell);
        let base = self.v.len() as u32;
        let mut run = 0.0;
        for (k, &(p, r)) in path.iter().enumerate() {
            let d = if k + 1 < path.len() { path[k + 1].0 - p } else { p - path[k - 1].0 };
            let d = d.normalize_or(Vec3::Y);
            let a = d.cross(if d.x.abs() < 0.9 { Vec3::X } else { Vec3::Z }).normalize();
            let b = d.cross(a);
            if k > 0 {
                run += p.distance(path[k - 1].0);
            }
            // the bark cell can't repeat, so v bounces between its ends
            let m = (run * 0.28).rem_euclid(2.0);
            let t = if m > 1.0 { 2.0 - m } else { m };
            let f = k as f32 / (path.len() - 1) as f32;
            for s in 0..=sides {
                let (sn, cs) = (s as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
                let n = a * cs + b * sn;
                let uv = vec2(u0 + (u1 - u0) * s as f32 / sides as f32, v0 + (v1 - v0) * t);
                self.vert(p + n * r, uv, rgba(tint, sway * f), n);
            }
        }
        let ring = sides as u32 + 1;
        for k in 0..path.len() as u32 - 1 {
            for s in 0..sides as u32 {
                let q = base + k * ring + s;
                self.i.extend_from_slice(&[q, q + 1, q + ring + 1, q, q + ring + 1, q + ring]);
            }
        }
    }

    /// A trunk or branch through `path`: grown, so it wavers a little, and with
    /// `foot` it spreads into roots there. As it was drawn, unless `fine`.
    fn limb(&mut self, path: &[(Vec3, f32)], sides: usize, tint: [f32; 3], sway: f32, foot: Option<f32>, detail: bool) {
        if !fine() || !detail {
            return self.tube(path, sides, CELL_BARK, tint, sway);
        }
        let s = path[0].0;
        let mut line: Vec<(Vec3, f32)> = Vec::new();
        for k in 0..path.len() - 1 {
            let at = |i: isize| path[(k as isize + i).clamp(0, path.len() as isize - 1) as usize];
            let (a, b, c, d) = (at(-1), at(0), at(1), at(2));
            let n = if b.0.distance(c.0) > 6.0 * b.1 { 3 } else { 1 };
            for i in 0..n {
                let t = i as f32 / n as f32;
                let q = (b.0 * 2.0 + (c.0 - a.0) * t + (a.0 * 2.0 - b.0 * 5.0 + c.0 * 4.0 - d.0) * t * t + (b.0 * 3.0 - a.0 - c.0 * 3.0 + d.0) * t * t * t) * 0.5;
                let r = b.1 + (c.1 - b.1) * t;
                let j = (k * 3 + i) as f32;
                let off = Vec3::new(vn_hash(s.x + j, s.z, 1.7) - 0.5, 0.0, vn_hash(s.x, s.z + j, 4.1) - 0.5);
                line.push((q + if i > 0 { off * b.1.max(0.04) * 1.3 } else { Vec3::ZERO }, r * (0.94 + 0.12 * vn_hash(s.z, j, s.x))));
            }
        }
        line.push(path[path.len() - 1]);
        let first = self.v.len();
        let sides = if foot.is_some() { sides + 3 } else { sides };
        self.tube(&line, sides, CELL_BARK, tint, sway);
        if let Some(y) = foot {
            let w = path[1].1;
            for (i, v) in self.v[first..].iter_mut().enumerate() {
                let c = line[i / (sides + 1)].0;
                let low = (1.0 - (v.position.y - y) / (w * 3.2)).clamp(0.0, 1.0);
                let a = (i % (sides + 1)) as f32 / sides as f32 * std::f32::consts::TAU;
                let k = 1.0 + low * low * low * (0.16 + 0.26 * (a * 4.0 + s.x).cos());
                v.position = c + (v.position - c) * k;
            }
        }
    }

    /// A card of leaves; at the edge of a crown two small ones that cross, for
    /// one large one looks like a sheet of paper there.
    fn spray(&mut self, c: Vec3, u: Vec3, v: Vec3, cell: (u32, u32), col: Color, n: Vec3, edge: bool) {
        if !fine() || !edge {
            return self.card(c, u, v, cell, col, n);
        }
        let out = u.cross(v).normalize_or(Vec3::Y) * u.length();
        self.card(c, u * 0.62, v * 0.62, cell, col, n);
        self.card(c, out * 0.60, v * 0.60, cell, col, n);
    }

    /// leaf or bough that starts at `root` and bends down along its length
    fn bough(&mut self, root: Vec3, dir: Vec3, len: f32, half_w: f32, droop: f32, roll: f32, segs: usize, cell: (u32, u32), lo: [f32; 3], hi: [f32; 3], sway: f32) {
        let (u0, v0, u1, v1) = cell_uv(cell);
        let base = self.v.len() as u32;
        let flat = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::X);
        let side = Vec3::new(-flat.z, 0.0, flat.x);
        let across = side * roll.cos() + Vec3::Y * roll.sin();
        for k in 0..=segs {
            let t = k as f32 / segs as f32;
            let p = root + dir * (len * t) - Vec3::Y * (droop * len * t * t);
            let c = rgba([0, 1, 2].map(|i| lo[i] + (hi[i] - lo[i]) * t), sway * t);
            let n = (Vec3::Y + flat * (0.35 + 0.5 * t)).normalize();
            let v = v1 + (v0 - v1) * t;
            self.vert(p - across * half_w, vec2(u0, v), c, n);
            self.vert(p + across * half_w, vec2(u1, v), c, n);
        }
        for k in 0..segs as u32 {
            let q = base + k * 2;
            self.i.extend_from_slice(&[q, q + 1, q + 3, q, q + 3, q + 2]);
        }
    }
}

// ---- trees ----

/// Trees with bent, flared limbs and smaller leaves at the edge of the crown,
/// for the light of light.rs. What stops a drone is the same either way.
pub static FINE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn fine() -> bool {
    FINE.load(std::sync::atomic::Ordering::Relaxed)
}

/// Leaf cards per tree and how far the modelled trees reach, per quality tier.
const TREE_CARDS: [usize; 4] = [34, 58, 92, 150];
const TREE_NEAR: [f32; 4] = [45.0, 85.0, 130.0, 200.0];
const TREE_MID: [f32; 4] = [120.0, 220.0, 340.0, 520.0];
/// soft shadows under the trees reach this far
const SHADOW_DIST: [f32; 4] = [0.0, 110.0, 200.0, 320.0];

/// Leaf colour of one tree: by species and world, varied per tree.
fn leaf_color(sp: Species, pal: &Palette, h1: f32, h2: f32, age: f32) -> [f32; 3] {
    let base = match sp {
        Species::Pine if pal.snow => [0.30, 0.42, 0.34],
        Species::Pine => [0.165, 0.255, 0.150],
        Species::Palm => [0.36, 0.47, 0.18],
        _ if pal.snow => [0.80, 0.84, 0.86],
        _ => match pal.kind {
            WorldKind::Desert => [0.46, 0.48, 0.24],
            _ => {
                // oak, beech, ash, birch
                let kinds = [[0.235, 0.315, 0.125], [0.27, 0.375, 0.145], [0.255, 0.33, 0.175], [0.345, 0.41, 0.175]];
                kinds[(h2 * 3.99) as usize]
            }
        },
    };
    // young trees are fresher, old ones deeper; a few lean toward yellow
    let k = 1.14 - 0.26 * age + (h1 - 0.5) * 0.18;
    let warm = if h2 > 0.95 && !pal.snow { 0.10 } else { (h2 - 0.5) * 0.06 };
    [base[0] * k + warm, base[1] * k + warm * 0.4, base[2] * k]
}

/// -0.5..0.5 beside the crown's own dice, which must keep their order.
fn rng_free(p: Vec3, k: usize, i: usize) -> f32 {
    vn_hash(p.x + k as f32 * 1.7, p.z + i as f32 * 3.3, 2.9) - 0.5
}

/// A high crown like a fan on many stems that part near the ground, with gaps
/// one sees the sky through: `h` high, `wide` from the middle to the edge.
fn fan_tree(g: &mut Geo, p: Vec3, (h, wide): (f32, f32), leaf: [f32; 3], cards: usize, detail: bool) {
    let mut rng = Rng::new((p.x * 91.7) as i32 as u32 ^ ((p.z * 57.3) as i32 as u32).rotate_left(16));
    let bark = [0.62, 0.55, 0.48];
    // the same number near and far, or the leaves of the missing ones would float
    let stems = 11;
    let w = h * 0.012;
    let mut lobes = Vec::new();
    for k in 0..stems {
        let a = k as f32 * 2.39996;
        // the ones in the middle go up, the outer ones lean out and stay lower
        let out = ((k as f32 + 0.6) / stems as f32).sqrt();
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let tip = p + d * wide * 0.80 * out + Vec3::Y * h * (0.93 - 0.36 * out.powi(3)) * rng.range(0.95, 1.0);
        let low = p + d * h * 0.02 + Vec3::Y * h * 0.10;
        let mid = p + d * wide * 0.42 * out + Vec3::Y * h * 0.42;
        let way = Vec3::new(rng_free(p, k, 1), 0.0, rng_free(p, k, 2)) * wide * 0.10;
        let bent = |q: Vec3, s: f32| if fine() { q + way * s } else { q };
        g.limb(&[(p - Vec3::Y * 0.5, w * 1.5), (low, w), (bent(mid, 1.0), w * 0.62), (bent(mid.lerp(tip, 0.55), -0.5), w * 0.34), (tip, w * 0.08)], if detail { 5 } else { 3 }, bark, 0.06, None, true);
        for t in [0.30, 0.62, 0.95] {
            let side = Vec3::new(rng.f() - 0.5, 0.25 * (rng.f() - 0.5), rng.f() - 0.5) * wide * 0.32;
            let c = mid.lerp(tip, t) + side + d * wide * 0.10 * out;
            if detail {
                g.tube(&[(mid.lerp(tip, t * 0.7), w * 0.26), (c, w * 0.06)], 3, CELL_BARK, bark, 0.10);
            }
            lobes.push((c, wide * rng.range(0.19, 0.30)));
        }
    }
    if fine() {
        // the stems part above one short foot
        g.limb(&[(p - Vec3::Y * 0.5, w * 3.6), (p + Vec3::Y * h * 0.03, w * 3.0), (p + Vec3::Y * h * 0.10, w * 2.7), (p + Vec3::Y * h * 0.17, w * 1.6)], 7, bark, 0.0, Some(p.y), true);
    }
    let heart = p + Vec3::Y * h * 0.58;
    let size = wide * 0.150 * (240.0 / cards.max(1) as f32).powf(0.42).min(1.7);
    for k in 0..cards {
        let (c, lr) = lobes[k % lobes.len()];
        let dir = Vec3::new(rng.f() - 0.5, rng.f() - 0.5, rng.f() - 0.5).normalize_or(Vec3::Y);
        let at = c + dir * lr * rng.range(0.25, 0.80);
        let face = (dir + Vec3::new(rng.f() - 0.5, rng.f() - 0.5, rng.f() - 0.5) * 1.3).normalize_or(Vec3::Y);
        let u = face.cross(if face.y.abs() < 0.9 { Vec3::Y } else { Vec3::X }).normalize();
        let v = u.cross(face);
        let n = ((at - heart).normalize_or(Vec3::Y) + Vec3::Y * 0.35).normalize();
        let up = ((at.y - p.y) / h).clamp(0.0, 1.0);
        let col = leaf.map(|c| c * (0.52 + 0.52 * up) * rng.range(0.86, 1.16));
        let sz = size * rng.range(0.75, 1.2);
        let edge = ((at - heart) / Vec3::new(wide * 0.9, h * 0.40, wide * 0.9)).length() > 0.72;
        g.spray(at, u * sz, v * sz, if k % 2 == 0 { CELL_LEAF } else { CELL_LEAF2 }, rgba(col, 0.50), n, edge);
    }
}

/// Twigs over one face of a clipped hedge, close enough to hide it.
pub fn twigs(g: &mut Geo, q: [Vec3; 3], out: Vec3, area: f32, col: [f32; 3]) {
    const EACH: f32 = 0.040;
    let mut r = Rng::new((q[0].x * 331.7) as i32 as u32 ^ ((q[1].z * 157.3) as i32 as u32).rotate_left(11) ^ ((q[2].y * 911.0) as i32 as u32).rotate_left(21));
    let n = (area / EACH + r.f()) as usize;
    for _ in 0..n {
        let (a, b) = (r.f().sqrt(), r.f());
        let at = q[0] * (1.0 - a) + (q[1] * (1.0 - b) + q[2] * b) * a;
        let dir = (out + Vec3::new(r.f() - 0.5, r.f() - 0.5, r.f() - 0.5) * 1.1).normalize_or(Vec3::Y);
        let u = dir.cross(Vec3::new(r.f() - 0.5, 1.0, r.f() - 0.5)).normalize_or(Vec3::X);
        let (s, c) = (r.f() * std::f32::consts::TAU).sin_cos();
        let w = u.cross(dir);
        let (u, w) = (u * c + w * s, w * c - u * s);
        let size = r.range(0.16, 0.27);
        let tone = r.range(0.95, 1.5);
        g.card(at + out * r.range(-0.03, 0.05), u * size, w * size, if r.f() < 0.7 { CELL_LEAF } else { CELL_LEAF2 }, rgba(col.map(|c| c * tone), 0.06), (out + dir * 0.6 + Vec3::Y * 0.2).normalize());
    }
}

/// A slender tree: one pale trunk, tufts of leaves up along it.
fn slender_tree(g: &mut Geo, p: Vec3, (h, wide): (f32, f32), leaf: [f32; 3], cards: usize, detail: bool) {
    let mut rng = Rng::new((p.x * 91.7) as i32 as u32 ^ ((p.z * 57.3) as i32 as u32).rotate_left(16));
    let bark = [0.72, 0.66, 0.58];
    let w = h * 0.014 + 0.05;
    let lean = Vec3::new(rng.f() - 0.5, 0.0, rng.f() - 0.5) * wide * 0.7;
    let at = |t: f32| p + lean * t * t + Vec3::Y * h * t;
    g.tube(&[(at(0.0) - Vec3::Y * 0.5, w * 1.6), (at(0.12), w), (at(0.5), w * 0.65), (at(0.93), w * 0.15)], if detail { 6 } else { 3 }, CELL_BARK, bark, 0.06);
    // the same number near and far
    const TUFTS: usize = 11;
    let low = rng.range(0.20, 0.36);
    let tufts: Vec<(Vec3, f32)> = (0..TUFTS)
        .map(|k| {
            let t = k as f32 / (TUFTS - 1) as f32;
            let a = k as f32 * 2.39996 + p.x;
            let swell = (0.55 + 0.75 * t - 1.05 * t * t).max(0.20) * 1.35;
            let c = at(low + (0.92 - low) * t) + Vec3::new(a.cos(), 0.0, a.sin()) * wide * 0.48 * swell * rng.range(0.7, 1.1);
            (c, wide * 0.52 * swell * rng.range(0.85, 1.15))
        })
        .collect();
    if detail {
        for (k, (c, _)) in tufts.iter().enumerate() {
            let t = low + (0.92 - low) * k as f32 / (TUFTS - 1) as f32 - 0.09;
            g.tube(&[(at(t), w * 0.35), (*c, w * 0.08)], 3, CELL_BARK, bark, 0.10);
        }
    }
    let size = wide * 0.40 * (92.0 / cards.max(1) as f32).powf(0.42).min(1.7);
    for k in 0..cards {
        let (c, lr) = tufts[k % TUFTS];
        let dir = Vec3::new(rng.f() - 0.5, rng.f() - 0.5, rng.f() - 0.5).normalize_or(Vec3::Y);
        let q = c + dir * Vec3::new(1.0, 1.5, 1.0) * lr * rng.range(0.35, 0.9);
        let face = (dir + Vec3::new(rng.f() - 0.5, rng.f() - 0.5, rng.f() - 0.5) * 1.3).normalize_or(Vec3::Y);
        let u = face.cross(if face.y.abs() < 0.9 { Vec3::Y } else { Vec3::X }).normalize();
        let v = u.cross(face);
        let axis = at(((q.y - p.y) / h).clamp(0.0, 1.0));
        let n = ((q - axis).normalize_or(Vec3::Y) + Vec3::Y * 0.4).normalize();
        let up = ((q.y - p.y) / h).clamp(0.0, 1.0);
        let col = leaf.map(|c| c * (0.58 + 0.42 * up) * rng.range(0.86, 1.14));
        let sz = size * rng.range(0.75, 1.15);
        g.card(q, u * sz, v * sz, if k % 2 == 0 { CELL_LEAF } else { CELL_LEAF2 }, rgba(col, 0.45), n);
    }
}

/// The head of a tall palm: green leaves all around, dead ones hang below.
fn palm_crown(g: &mut Geo, p: Vec3, h: f32, wide: f32, leaf: [f32; 3]) {
    let mut rng = Rng::new((p.x * 91.7) as i32 as u32 ^ ((p.z * 57.3) as i32 as u32).rotate_left(16));
    let hub = p + Vec3::Y * (h - wide * 0.45);
    for k in 0..15 {
        let a = k as f32 * 2.39996;
        let t = k as f32 / 15.0;
        let dir = Vec3::new(a.cos(), 1.0 - 1.35 * t, a.sin()).normalize();
        let shade = rng.range(0.85, 1.1) * (1.0 - 0.18 * t);
        g.bough(hub, dir, wide * rng.range(1.05, 1.3), wide * 0.36, 0.35 + 0.25 * t, rng.range(-0.4, 0.4), 2, CELL_FROND, leaf.map(|c| c * shade * 0.75), leaf.map(|c| c * shade * 1.12), 0.5);
    }
    for k in 0..6 {
        let a = k as f32 * 1.05 + p.x;
        let dir = Vec3::new(a.cos() * 0.34, -0.94, a.sin() * 0.34);
        g.bough(hub + Vec3::Y * wide * 0.05, dir, wide * 1.15, wide * 0.30, 0.1, 0.0, 1, CELL_FROND, [0.27, 0.20, 0.13], [0.36, 0.27, 0.17], 0.2);
    }
}

/// Tree models span the collision shape in `Obstacle::effective_radius`:
/// bare trunk below, crown of radius ~r up to `height_k * r`.
fn grow_tree(g: &mut Geo, o: &Obstacle, pal: &Palette, cards: usize, detail: bool) {
    let (p, r) = (o.p, o.r);
    let age = tree_age_at(p.x, p.z);
    let h1 = vn_hash(p.x * 0.13, p.z * 0.17, 5.3);
    let h2 = vn_hash(p.x * 0.29, p.z * 0.11, 8.1);
    let mut rng = Rng::new((p.x * 91.7) as i32 as u32 ^ ((p.z * 57.3) as i32 as u32).rotate_left(16));
    let leaf = crate::places::bloom(p.x, p.z).unwrap_or_else(|| leaf_color(o.sp, pal, h1, h2, age));
    let white = [0.95, 0.97, 1.0];
    let mix = |a: [f32; 3], b: [f32; 3], k: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k);
    let sides = if detail { 7 } else { 4 };
    let tau = std::f32::consts::TAU;
    match o.sp {
        Species::Broadleaf if crate::places::fan(p.x, p.z).is_some() => {
            let (h, wide, fill) = crate::places::fan(p.x, p.z).unwrap_or((r * 3.6, r, 1.0));
            fan_tree(g, p, (h, wide), leaf, (cards as f32 * 2.6 * fill) as usize, detail);
        }
        Species::Broadleaf => {
            let bark = [0.95, 0.92, 0.88].map(|c| c * (0.80 + 0.3 * h2));
            let bend = Vec3::new((h1 - 0.5) * r * 0.35, 0.0, (h2 - 0.5) * r * 0.35);
            let w = r * (0.13 + 0.05 * age);
            let fork = p + bend * 0.6 + Vec3::Y * r * 1.45;
            let mut trunk = vec![(p - Vec3::Y * 0.8, w * if fine() { 1.45 } else { 1.9 }), (p + Vec3::Y * r * 0.12, w * if fine() { 1.2 } else { 1.35 })];
            if detail {
                trunk.push((p + bend * 0.15 + Vec3::Y * r * 0.6, w));
            }
            trunk.push((fork, w * 0.80));
            trunk.push((p + bend + Vec3::Y * r * 2.7, w * 0.30));
            g.limb(&trunk, sides, bark, 0.06, Some(p.y), detail);
            // crown: overlapping lobes, each on its own branch
            // tall and narrow, round, or wide and open
            let (tall, wide) = [(1.10, 0.74), (1.0, 0.95), (0.86, 1.04)][(h1 * 2.99) as usize];
            let n = 7 + (age * 4.0) as usize;
            let mut lobes = vec![(p + bend + Vec3::Y * r * (2.50 + 0.28 * tall), r * 0.52)];
            for k in 0..n {
                let a = k as f32 * 2.39 + h2 * tau;
                let f = (k as f32 * 0.618 + h1).fract();
                let up = 1.50 + 1.22 * f * tall;
                let out = r * wide * (0.42 + 0.46 * (f * 2.6 + 0.35).sin().max(0.0)) * rng.range(0.76, 1.0);
                let c = p + bend + Vec3::new(a.cos() * out, r * up, a.sin() * out);
                lobes.push((c, r * rng.range(0.32, 0.50)));
                if detail || k < 3 {
                    let mid = fork.lerp(c, 0.55) - Vec3::Y * r * 0.08;
                    let from = fork - Vec3::Y * r * 0.25 * rng.f();
                    g.limb(&[(from, w * 0.46), (mid, w * 0.28), (c, w * 0.10)], if detail { 5 } else { 3 }, bark, 0.10, None, detail);
                }
            }
            let heart = p + bend + Vec3::Y * r * 2.35;
            let size = r * 0.52 * (92.0 / cards as f32).powf(0.42).min(1.7);
            for k in 0..cards {
                let (c, lr) = lobes[k % lobes.len()];
                // points spread evenly over the lobe, pulled to its shell
                let i = (k / lobes.len()) as f32 + 0.5;
                let y = 1.0 - 2.0 * (i * 0.618 + k as f32 * 0.137).fract();
                let a = i * 2.39 + k as f32 * 1.3;
                let ring = (1.0 - y * y).sqrt();
                let dir = Vec3::new(ring * a.cos(), y, ring * a.sin());
                let at = c + dir * lr * rng.range(0.60, 0.98);
                // cards face roughly outward, never edge-on in one direction
                let face = (dir + Vec3::new(rng.f() - 0.5, rng.f() - 0.5, rng.f() - 0.5) * 1.3).normalize_or(Vec3::Y);
                let u = face.cross(if face.y.abs() < 0.9 { Vec3::Y } else { Vec3::X }).normalize();
                let v = u.cross(face);
                let (s, cs) = (rng.f() * tau).sin_cos();
                let (u, v) = (u * cs + v * s, v * cs - u * s);
                let n = ((at - heart).normalize_or(Vec3::Y) + Vec3::Y * 0.25).normalize();
                // darker inside and underneath
                let depth = (at.distance(heart) / (r * 1.25)).clamp(0.0, 1.0);
                let under = ((at.y - c.y) / lr).clamp(-1.0, 1.0);
                let ao = 0.44 + 0.32 * depth + 0.18 * (0.5 + 0.5 * n.y) + 0.16 * under;
                let mut col = leaf.map(|c| c * ao * rng.range(0.90, 1.12));
                if pal.snow {
                    col = mix(col.map(|c| c * 0.8), white, (n.y * 0.9).clamp(0.0, 0.85));
                }
                let sz = size * rng.range(0.82, 1.18);
                // no leaf hangs out further than the crown's share of the tree
                let flat = |q: Vec3| Vec2::new(q.x - p.x, q.z - p.z);
                let reach = [u + v, u - v, v - u, -u - v].map(|k| flat(at + k * sz).length()).into_iter().fold(0.0, f32::max);
                let pull = flat(at).normalize_or_zero() * (reach - r * 2.2).clamp(0.0, flat(at).length());
                let at = at - Vec3::new(pull.x, 0.0, pull.y);
                g.spray(at, u * sz, v * sz, if h1 > 0.5 { CELL_LEAF } else { CELL_LEAF2 }, rgba(col, 0.32 + 0.25 * depth), n, depth > 0.86);
            }
        }
        Species::Pine if crate::places::fan(p.x, p.z).is_some() => {
            let (h, wide, _) = crate::places::fan(p.x, p.z).unwrap_or((r * 4.4, r, 1.0));
            slender_tree(g, p, (h, wide), leaf, cards, detail);
        }
        Species::Pine => {
            let bark = [0.92, 0.76, 0.62].map(|c| c * (0.80 + 0.25 * h2));
            let top = p + Vec3::Y * r * 4.35;
            let w = r * 0.12;
            g.tube(&[(p - Vec3::Y * 0.8, w * 1.6), (p + Vec3::Y * r * 0.3, w), (p + Vec3::Y * r * 2.4, w * 0.6), (top, 0.02)], sides, CELL_BARK, bark, 0.08);
            let per = if detail { 6 } else { 4 };
            let levels = (cards / per).max(5);
            for l in 0..levels {
                let t = l as f32 / (levels - 1) as f32;
                let y = r * (0.80 + 3.30 * t.powf(0.92));
                let reach = r * (1.22 - 1.02 * t) * rng.range(0.88, 1.08);
                let wide = (reach * 0.50).max(r * 0.16) * (15.0 / levels as f32).powf(0.4);
                for k in 0..per {
                    let a = k as f32 / per as f32 * tau + l as f32 * 1.1 + rng.range(-0.2, 0.2);
                    let rise = -0.10 + 0.55 * t;
                    let dir = Vec3::new(a.cos(), rise, a.sin());
                    let shade = (0.66 + 0.34 * t) * rng.range(0.88, 1.12);
                    let lo = leaf.map(|c| c * shade * 0.62);
                    let mut hi = leaf.map(|c| c * shade * 1.10);
                    let mut lo2 = lo;
                    if pal.snow {
                        hi = mix(hi, white, 0.62);
                        lo2 = mix(lo, white, 0.30);
                    }
                    let segs = if detail { 2 } else { 1 };
                    let roll = rng.range(-0.55, 0.55);
                    g.bough(p + Vec3::Y * y, dir, reach, wide, 0.34, roll, segs, CELL_BOUGH, lo2, hi, 0.40);
                }
            }
            // leader
            for a in [0.0f32, 1.57] {
                let u = Vec3::new(a.cos(), 0.0, a.sin()) * r * 0.20;
                g.quad(
                    [top - u - Vec3::Y * r * 0.55, top + u - Vec3::Y * r * 0.55, top + u + Vec3::Y * r * 0.05, top - u + Vec3::Y * r * 0.05],
                    CELL_BOUGH,
                    [rgba(leaf, 0.3); 4],
                    Vec3::Y,
                );
            }
        }
        Species::Palm => {
            // same lean as `tree_parts`, so shafts still find the crown
            let lean = h1 * tau;
            let ld = Vec3::new(lean.cos(), 0.0, lean.sin()) * r * (0.25 + 0.35 * h2);
            let segs = if detail { 7 } else { 3 };
            let path: Vec<_> = (0..=segs)
                .map(|k| {
                    let f = k as f32 / segs as f32;
                    (p + ld * f * f + Vec3::Y * (r * 3.95 * f - 0.5 * (1.0 - f)), r * (0.17 - 0.075 * f) * if k == 0 { 1.5 } else { 1.0 })
                })
                .collect();
            g.tube(&path, sides, CELL_BARK_PALM, [1.0, 0.95, 0.88], 0.10);
            let hub = path[segs].0;
            let n = (cards / 5).clamp(9, 22);
            for k in 0..n {
                let a = k as f32 * 2.39996 + h2 * 3.0;
                // new fronds stand up, old ones hang
                let t = k as f32 / n as f32;
                let dir = Vec3::new(a.cos(), 0.85 - 1.05 * t, a.sin());
                let shade = rng.range(0.85, 1.1) * (1.0 - 0.18 * t);
                let len = r * rng.range(1.25, 1.5);
                g.bough(hub, dir, len, r * 0.40, 0.60 + 0.25 * t, rng.range(-0.3, 0.3), if detail { 4 } else { 2 }, CELL_FROND, leaf.map(|c| c * shade * 0.75), leaf.map(|c| c * shade * 1.12), 0.6);
            }
            if age > 0.45 {
                for k in 0..if detail { 8 } else { 4 } {
                    let a = k as f32 * 0.9;
                    g.bough(hub - Vec3::Y * r * 0.1, Vec3::new(a.cos() * 0.45, -0.75, a.sin() * 0.45), r * 0.95, r * 0.22, 0.2, 0.0, 1, CELL_FROND, [0.50, 0.38, 0.22], [0.58, 0.45, 0.27], 0.25);
                }
            }
        }
        Species::DeadTree => {
            let wood = [1.22, 1.24, 1.26].map(|c: f32| (c * (0.72 + 0.2 * h2)).min(1.0));
            let w = r * 0.15;
            let lean = Vec3::new((h1 - 0.5) * r * 0.4, 0.0, (h2 - 0.5) * r * 0.4);
            let top = p + lean + Vec3::Y * r * 3.3;
            g.tube(&[(p - Vec3::Y * 0.8, w * 1.8), (p + Vec3::Y * r * 0.25, w), (p + lean * 0.4 + Vec3::Y * r * 1.7, w * 0.7), (top, w * 0.12)], sides, CELL_BARK, wood, 0.05);
            for k in 0..if detail { 9 } else { 4 } {
                let t = 0.30 + 0.62 * (k as f32 * 0.618).fract();
                let a = k as f32 * 2.39 + h1 * tau;
                let from = p + lean * t * t + Vec3::Y * r * 3.3 * t;
                let len = r * (1.05 - 0.75 * t) * rng.range(0.8, 1.2);
                let dir = Vec3::new(a.cos(), rng.range(0.35, 0.9), a.sin()).normalize();
                let elbow = from + dir * len * 0.55;
                let tip = elbow + (dir + Vec3::new(rng.f() - 0.5, 0.2, rng.f() - 0.5)).normalize() * len * 0.5;
                g.tube(&[(from, w * 0.42 * (1.1 - t)), (elbow, w * 0.24 * (1.1 - t)), (tip, 0.01)], if detail { 5 } else { 3 }, CELL_BARK, wood, 0.12);
                if detail {
                    let twig = elbow + Vec3::new(-dir.z, 0.6, dir.x).normalize() * len * 0.36;
                    g.tube(&[(elbow, w * 0.16 * (1.1 - t)), (twig, 0.01)], 3, CELL_BARK, wood, 0.12);
                }
            }
        }
        _ => {}
    }
}

/// Crossed side views of a tree plus a cap so it holds up from above.
fn impostor(g: &mut Geo, base: Vec3, r: f32, h: f32, sp: Species, col: [f32; 3], turn: f32) {
    let (cell, half, cap) = match sp {
        Species::Pine => (CELL_IMP_PINE, 1.25, None),
        Species::Palm => (CELL_IMP_PALM, 1.45, Some((0.88, 0.85, CELL_LEAF2))),
        Species::DeadTree => (CELL_IMP_DEAD, 1.05, None),
        _ => (CELL_IMP_BROAD, 1.20, Some((0.70, 0.95, CELL_LEAF2))),
    };
    let lo = col.map(|c| c * 0.86);
    let up = Vec3::Y * h * 1.02;
    for k in 0..2 {
        let a = turn + k as f32 * std::f32::consts::FRAC_PI_2;
        let u = Vec3::new(a.cos(), 0.0, a.sin()) * r * half;
        // lit like a rounded crown, not like a flat wall
        let n = Vec3::new(0.0, 0.8, 0.0) + Vec3::new(-a.sin(), 0.0, a.cos()) * 0.3;
        g.standing(base - Vec3::Y * 0.3, u, up, cell, lo, col, n.normalize(), 0.12);
    }
    if let Some((y, s, cell)) = cap {
        g.card(base + Vec3::Y * h * y, Vec3::X * r * s, Vec3::Z * r * s, cell, rgba(col.map(|c| c * 0.95), 0.12), Vec3::Y);
    }
}

/// Outer-world scenery tree: the same side views the far LOD uses.
pub fn outer_tree(g: &mut Geo, x: f32, y: f32, z: f32, r: f32, h: f32, sp: Species, pal: &Palette) {
    let h1 = vn_hash(x * 0.13, z * 0.17, 5.3);
    if let (Species::Palm, Some((h, wide, _)), Some(leaf)) = (sp, crate::places::fan(x, z), crate::places::bloom(x, z)) {
        return palm_crown(g, Vec3::new(x, y, z), h, wide, leaf);
    }
    if let (Species::Pine, Some((h, wide, _)), Some(col)) = (sp, crate::places::fan(x, z), crate::places::bloom(x, z)) {
        return impostor(g, Vec3::new(x, y, z), wide, h, Species::Broadleaf, col, h1 * 3.0);
    }
    if let (Some((h, wide, fill)), Some(leaf)) = (crate::places::fan(x, z), crate::places::bloom(x, z)) {
        return fan_tree(g, Vec3::new(x, y, z), (h, wide), leaf, (240.0 * fill) as usize, true);
    }
    let col = crate::places::bloom(x, z).unwrap_or_else(|| leaf_color(sp, pal, h1, vn_hash(x * 0.29, z * 0.11, 8.1), h1));
    impostor(g, Vec3::new(x, y, z), r, h, sp, col, h1 * 3.0);
}

/// An irregular rounded boulder.
fn grow_boulder(g: &mut Geo, o: &Obstacle, pal: &Palette) {
    const RINGS: usize = 6;
    const SEGS: usize = 9;
    let k = if pal.snow { [0.66, 0.67, 0.70] } else { pal.cliff.map(|c| c * 0.62) };
    let (p, r) = (o.p, o.r);
    let s = vn_hash(p.x * 0.31, p.z * 0.17, 6.1) * 40.0;
    let bump = |d: Vec3| {
        0.84 + 0.30 * (vnoise2(d.x * 1.7 + s, d.y * 1.7 + d.z * 0.9, s) - 0.5) + 0.22 * (vnoise2(d.z * 3.1 + s, d.x * 2.9 - d.y * 2.0, s + 3.0) - 0.5)
    };
    let at = |d: Vec3| p + Vec3::new(d.x * r * 1.02, d.y * r * 0.66 + r * 0.30, d.z * r * 0.94) * bump(d);
    let base = g.v.len() as u32;
    for i in 0..=RINGS {
        let (sy, cy) = (i as f32 / RINGS as f32 * std::f32::consts::PI).sin_cos();
        for j in 0..=SEGS {
            let (sa, ca) = ((j % SEGS) as f32 / SEGS as f32 * std::f32::consts::TAU).sin_cos();
            let d = Vec3::new(sy * ca, cy, sy * sa);
            let n = (d + Vec3::new(vn_hash(d.x, d.z, s) - 0.5, 0.0, vn_hash(d.z, d.y, s) - 0.5) * 0.45).normalize();
            let shade = 0.74 + 0.30 * (0.5 + 0.5 * d.y);
            let c = if pal.snow && d.y > 0.45 { [0.95, 0.97, 1.0] } else { k.map(|c| c * shade) };
            let q = at(d);
            let mut v = Vertex::new2(q, vec2(j as f32 / SEGS as f32 * 2.0, i as f32 / RINGS as f32), rgba(c, 1.0));
            v.normal = Vec4::new(n.x, n.y, n.z, 0.9);
            g.v.push(v);
        }
    }
    let ring = SEGS as u32 + 1;
    for i in 0..RINGS as u32 {
        for j in 0..SEGS as u32 {
            let q = base + i * ring + j;
            g.i.extend_from_slice(&[q, q + 1, q + ring + 1, q, q + ring + 1, q + ring]);
        }
    }
}

type Span = (i32, i32);

/// Many plants in one vertex buffer. Any of them go into a single draw call.
///
/// Where the driver takes many ranges in one call it gets those, the indices
/// are on the card already; elsewhere they are gathered every frame.
struct Plants {
    #[cfg(not(target_arch = "wasm32"))]
    all: StaticRanges,
    #[cfg(target_arch = "wasm32")]
    verts: StaticVertices,
    #[cfg(target_arch = "wasm32")]
    index: Vec<u32>,
}

impl Plants {
    #[cfg(not(target_arch = "wasm32"))]
    fn new(g: Geo, tex: &Texture2D) -> Self {
        Plants { all: StaticRanges::new(&g.v, &g.i, Some(tex.clone())) }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn draw(&self, spans: impl Iterator<Item = Span>) {
        let mut picked: Vec<Span> = Vec::new();
        for (a, n) in spans.filter(|s| s.1 > 0) {
            match picked.last_mut() {
                Some(l) if l.0 + l.1 == a => l.1 += n,
                _ => picked.push((a, n)),
            }
        }
        self.all.draw(&picked);
    }

    #[cfg(target_arch = "wasm32")]
    fn new(g: Geo, tex: &Texture2D) -> Self {
        Plants { verts: StaticVertices::new(&g.v, Some(tex.clone())), index: g.i }
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&self, spans: impl Iterator<Item = Span>) {
        // (up to a million a frame: copied in one piece per plant)
        let mut picked: Vec<u32> = Vec::new();
        for (a, n) in spans {
            picked.extend_from_slice(&self.index[a as usize..(a + n) as usize]);
        }
        self.verts.draw(&picked);
    }
}

/// Every tree and boulder of a world at every LOD, uploaded once.
pub struct ScatterMesh {
    trees: Plants,
    boulders: Plants,
    shadows: Plants,
    /// per obstacle: near, mid and far model (boulders use one)
    spans: Vec<[Span; 3]>,
    shade: Vec<Span>,
    key: (u32, usize, Vec3, bool),
}

pub fn build_scatter(obstacles: &[Obstacle], pal: &Palette, terr: &Terrain, tier: usize) -> (Geo, Geo, Geo, Vec<[Span; 3]>, Vec<Span>) {
    let (mut trees, mut boulders, mut shadows) = (Geo::default(), Geo::default(), Geo::default());
    let mut spans = Vec::with_capacity(obstacles.len());
    let mut shade = Vec::with_capacity(obstacles.len());
    let cards = TREE_CARDS[tier];
    let track = |g: &mut Geo, f: &mut dyn FnMut(&mut Geo)| {
        let a = g.i.len() as i32;
        f(g);
        (a, g.i.len() as i32 - a)
    };
    for o in obstacles {
        let mut sh = (0, 0);
        spans.push(if o.tree {
            let near = track(&mut trees, &mut |g| grow_tree(g, o, pal, cards, true));
            let mid = track(&mut trees, &mut |g| grow_tree(g, o, pal, (cards * 2 / 5).max(18), false));
            let far = track(&mut trees, &mut |g| {
                let age = tree_age_at(o.p.x, o.p.z);
                let (h1, h2) = (vn_hash(o.p.x * 0.13, o.p.z * 0.17, 5.3), vn_hash(o.p.x * 0.29, o.p.z * 0.11, 8.1));
                let col = if o.sp == Species::DeadTree { [0.9, 0.9, 0.9] } else { crate::places::bloom(o.p.x, o.p.z).unwrap_or_else(|| leaf_color(o.sp, pal, h1, h2, age)) };
                // (slender ones are drawn narrower than they are wide to bump into)
                match crate::places::fan(o.p.x, o.p.z).filter(|_| o.sp == Species::Pine) {
                    Some((h, wide, _)) => impostor(g, o.p, wide, h, Species::Broadleaf, col, h1 * 3.0),
                    None => impostor(g, o.p, o.r, o.r * o.sp.height_k(), o.sp, col, h1 * 3.0),
                }
            });
            if SHADOW_DIST[tier] > 0.0 {
                sh = track(&mut shadows, &mut |g| tree_shadow(g, o, pal, terr));
            }
            [near, mid, far]
        } else if o.sp == Species::Boulder {
            [track(&mut boulders, &mut |g| grow_boulder(g, o, pal)); 3]
        } else {
            [(0, 0); 3]
        });
        shade.push(sh);
    }
    (trees, boulders, shadows, spans, shade)
}

/// a patch of darkened ground, laid over the terrain away from the sun
fn tree_shadow(g: &mut Geo, o: &Obstacle, pal: &Palette, terr: &Terrain) {
    const N: usize = 4;
    let sun = pal.sun;
    let away = Vec3::new(-sun.x, 0.0, -sun.z) / sun.y.max(0.35);
    let size = match o.sp {
        Species::DeadTree => 0.6,
        Species::Pine => 1.15,
        _ => 1.35,
    } * o.r;
    // follow the light from the crown down to the ground
    let crown = o.p + Vec3::Y * o.r * o.sp.height_k() * 0.6;
    let step = -sun * o.r * 0.35;
    let mut c = crown;
    let hit = (0..36).any(|_| {
        c += step;
        c.y <= terr.height(c.x, c.z)
    });
    if !hit {
        return;
    }
    let (u0, v0, u1, v1) = cell_uv(CELL_SHADOW);
    let long = Vec3::new(away.x, 0.0, away.z);
    let stretch = (1.0 + long.length() * 0.5).min(1.9);
    let a = long.normalize_or(Vec3::X);
    let b = Vec3::new(-a.z, 0.0, a.x);
    let base = g.v.len() as u32;
    for j in 0..=N {
        for i in 0..=N {
            let (s, t) = (i as f32 / N as f32, j as f32 / N as f32);
            let q = c + a * ((s * 2.0 - 1.0) * size * stretch) + b * ((t * 2.0 - 1.0) * size);
            let y = terr.height(q.x, q.z) + 0.05;
            g.vert(Vec3::new(q.x, y, q.z), vec2(u0 + (u1 - u0) * s, v0 + (v1 - v0) * t), WHITE, Vec3::Y);
        }
    }
    let ring = N as u32 + 1;
    for j in 0..N as u32 {
        for i in 0..N as u32 {
            let q = base + j * ring + i;
            g.i.extend_from_slice(&[q, q + 1, q + ring + 1, q, q + ring + 1, q + ring]);
        }
    }
}

/// A hit plant rocks about its base while the flash fades.
pub fn shaken(o: &Obstacle, t: f32) -> Mat4 {
    let a = 0.05 * o.flash.clamp(0.0, 1.0) * (t * 38.0).sin();
    Mat4::from_translation(o.p) * Mat4::from_rotation_z(a) * Mat4::from_rotation_x(a * 0.6) * Mat4::from_translation(-o.p)
}

/// Ranges picked for one frame.
#[derive(Default)]
pub struct ScatterPick {
    trees: Vec<(f32, Span)>,
    boulders: Vec<Span>,
    shadows: Vec<Span>,
}

impl ScatterMesh {
    pub fn new(obstacles: &[Obstacle], pal: &Palette, terr: &Terrain, world_id: u32, tier: usize, tex: &Texture2D, rock: &Texture2D) -> Self {
        let (t, b, s, spans, shade) = build_scatter(obstacles, pal, terr, tier);
        ScatterMesh { trees: Plants::new(t, tex), boulders: Plants::new(b, rock), shadows: Plants::new(s, tex), spans, shade, key: (world_id, tier, pal.sun, fine()) }
    }

    pub fn is_for(&self, world_id: u32, tier: usize, pal: &Palette) -> bool {
        self.key == (world_id, tier, pal.sun, fine())
    }

    pub fn has(&self, o: &Obstacle) -> bool {
        o.tree || o.sp == Species::Boulder
    }

    /// queue a standing obstacle at `d` metres from the camera
    pub fn pick(&self, i: usize, o: &Obstacle, d: f32, out: &mut ScatterPick) {
        let tier = self.key.1;
        if o.sp == Species::Boulder {
            out.boulders.push(self.spans[i][0]);
            return;
        }
        // big trees keep their detail further out
        let k = d * (2.6 / o.r.max(1.2)).clamp(0.7, 1.3);
        let lod = if k < TREE_NEAR[tier] { 0 } else if k < TREE_MID[tier] { 1 } else { 2 };
        out.trees.push((d, self.spans[i][lod]));
        if d < SHADOW_DIST[tier] {
            out.shadows.push(self.shade[i]);
        }
    }

    pub fn draw_boulders(&self, pick: &ScatterPick) {
        self.boulders.draw(pick.boulders.iter().copied());
    }

    pub fn draw_shadows(&self, pick: &ScatterPick) {
        self.shadows.draw(pick.shadows.iter().copied());
    }

    /// nearest first, so hidden leaves behind them are rejected early
    pub fn draw_trees(&self, pick: &mut ScatterPick) {
        pick.trees.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.trees.draw(pick.trees.iter().map(|t| t.1));
    }

    /// one tree or boulder on its own: toppled, or shaking from a hit
    pub fn draw_one(&self, i: usize, o: &Obstacle) {
        let m = if o.tree { &self.trees } else { &self.boulders };
        m.draw(std::iter::once(self.spans[i][0]));
    }
}

// ---- grass ----

/// side of a grass chunk, metres
const CHUNK: f32 = 16.0;
/// tufts per square metre on full cover, and how far they reach
const GRASS_DENSITY: [f32; 5] = [0.0, 0.8, 1.4, 2.2, 3.2];
pub const GRASS_DIST: [f32; 5] = [0.0, 34.0, 52.0, 76.0, 115.0];

/// On kept lawns two more layers of short blades stand around the camera, the
/// closer the denser and in the smaller chunks.
pub struct LawnRing {
    side: f32,
    /// tufts per square metre, by quality as above
    density: [f32; 5],
    pub reach: [f32; 5],
    /// half the width of a card of mown grass
    card: f32,
}
pub const LAWN: [LawnRing; 2] = [
    LawnRing { side: 8.0, density: [0.0, 4.0, 10.0, 15.0, 22.0], reach: [0.0, 16.0, 25.0, 34.0, 52.0], card: 0.11 },
    LawnRing { side: 4.0, density: [0.0, 36.0, 75.0, 115.0, 160.0], reach: [0.0, 6.5, 8.2, 10.0, 14.0], card: 0.05 },
];

/// What the ground scatter has to respect.
pub struct GroundCtx<'a> {
    pub pal: &'a Palette,
    pub terr: &'a Terrain,
    pub landmarks: &'a [Landmark],
    pub structs: &'a [Prop],
    pub water: &'a [WaterRect],
    pub pad: Vec3,
    /// the ground mesh, whose first vertices are the height grid
    pub relief: &'a [Vertex],
    /// average colour of the ground texture
    pub soil: [f32; 3],
}

impl GroundCtx<'_> {
    /// colour the ground shows at a spot, before lighting
    fn ground_color(&self, x: f32, z: f32) -> [f32; 3] {
        let n = self.terr.h.len().isqrt();
        let (ox, oz, sx, sz) = active_map_bounds();
        let cell = |v: f32, s: f32| ((v / s * (n - 1) as f32).round().max(0.0) as usize).min(n - 1);
        let c = self.relief.get(cell(z - oz, sz) * n + cell(x - ox, sx)).map_or([255; 4], |v| v.color);
        [0, 1, 2].map(|k| c[k] as f32 / 255.0 * self.soil[k])
    }
}

/// How grassy the ground is at a spot, 0..1: patches, thinning on slopes.
pub fn cover_at(b: &Biome, pal: &Palette, terr: &Terrain, x: f32, z: f32) -> f32 {
    let c = most_cover(b, pal, x, z);
    if c <= 0.0 {
        return 0.0;
    }
    c * ((terr.normal(x, z).y - 0.72) / 0.14).clamp(0.0, 1.0)
}

/// The same on level ground, without asking for its height.
fn most_cover(b: &Biome, pal: &Palette, x: f32, z: f32) -> f32 {
    let patch = 0.65 * vnoise2(x * 0.045, z * 0.045, pal.seed + 3.0) + 0.35 * vnoise2(x * 0.17, z * 0.17, pal.seed + 8.0);
    // full cover keeps small gaps, sparse cover gathers in clumps
    let edge = 1.0 - b.grass;
    let c = ((patch - edge * 0.80 + 0.10) / 0.22).clamp(0.0, 1.0);
    if c > 0.0 { c * places::green(x, z) } else { 0.0 }
}

/// Greener soil under the grass, browner between it.
pub fn tint_ground(relief: &mut Mesh, pal: &Palette, terr: &Terrain) {
    if pal.snow {
        return;
    }
    let b = biome(&pal.world);
    let amount = 0.35 + 0.65 * b.grass;
    for v in relief.vertices.iter_mut().take(terr.h.len()) {
        let c = cover_at(&b, pal, terr, v.position.x, v.position.z);
        let (bare, green) = ([1.05, 0.98, 0.90], [0.86, 1.04, 0.76]);
        for k in 0..3 {
            let t = 1.0 + (bare[k] + (green[k] - bare[k]) * c - 1.0) * amount;
            v.color[k] = (v.color[k] as f32 * t).min(255.0) as u8;
        }
    }
}

/// boxes that could cover ground inside a square
fn boxes_near(ctx: &GroundCtx, x0: f32, z0: f32, size: f32) -> Vec<(Vec3, Vec3)> {
    let hit = |c: Vec3, h: Vec3| c.x + h.x > x0 && c.x - h.x < x0 + size && c.z + h.z > z0 && c.z - h.z < z0 + size;
    ctx.landmarks
        .iter()
        .filter(|l| !is_water(l))
        .map(|l| (l.0, l.1 * 0.5))
        .chain(ctx.structs.iter().map(|s| (s.c, s.h)))
        .filter(|&(c, h)| hit(c, h))
        .collect()
}

/// something stands on this spot (a bridge overhead doesn't count)
fn built_over(boxes: &[(Vec3, Vec3)], p: Vec3) -> bool {
    boxes.iter().any(|(c, h)| {
        (p.x - c.x).abs() < h.x + 0.15 && (p.z - c.z).abs() < h.z + 0.15 && c.y + h.y > p.y - 0.1 && c.y - h.y < p.y + 0.8
    })
}

/// Tufts of a place that says how its grass is kept; `size` is the side of the
/// chunk and `n` how many are tried. Short grass is lit as the ground it hides:
/// its colour and shadow are the ones of the ground.
fn build_turf(ctx: &GroundCtx, s: &mut Sprouting, (x0, z0): (f32, f32), size: f32, n: usize, card: f32, until: Until) -> bool {
    const S: usize = 9;
    s.sun.resize(S * S, f32::NAN);
    let Sprouting { g, r, sun, i: done } = s;
    let step = size / (S - 1) as f32;
    let mut lit = |x: f32, z: f32| {
        let (u, v) = ((x - x0) / step, (z - z0) / step);
        let (i, j) = ((u as usize).min(S - 2), (v as usize).min(S - 2));
        let mut at = |i: usize, j: usize| {
            let k = j * S + i;
            if sun[k].is_nan() {
                let (x, z) = (x0 + i as f32 * step, z0 + j as f32 * step);
                sun[k] = places::sunlit(Vec3::new(x, ctx.terr.height(x, z), z), ctx.pal.sun);
            }
            sun[k]
        };
        let (fu, fv) = (u - i as f32, v - j as f32);
        (at(i, j) * (1.0 - fu) + at(i + 1, j) * fu) * (1.0 - fv) + (at(i, j + 1) * (1.0 - fu) + at(i + 1, j + 1) * fu) * fv
    };
    let from = *done;
    while *done < n {
        if *done > from && *done % 8 == 0 && over(until) {
            return false;
        }
        *done += 1;
        let (x, z) = (x0 + r.f() * size, z0 + r.f() * size);
        let (chance, turn, tall, tone) = (r.f(), r.f() * std::f32::consts::TAU, r.f(), r.f());
        // the wide layer is there for long grass: short blades don't show from afar
        let share = |t: &places::Turf| if size < CHUNK || t.uneven > 0.6 { t.cover } else { t.cover * (t.blade * 5.0 - 0.12).max(0.0) };
        let Some(t) = places::turf(x, z).filter(|t| chance < share(t)) else { continue };
        if (x - ctx.pad.x).hypot(z - ctx.pad.z) < 1.6 {
            continue;
        }
        let p = Vec3::new(x, ctx.terr.height(x, z), z);
        if places::stands_at(p, 0.10) {
            continue;
        }
        let up = ctx.terr.normal(x, z);
        let h = t.blade * (1.0 + t.uneven * (1.3 * tall - 0.55));
        let w = card * (0.7 + 0.6 * tone) * if t.blade < 0.02 { 0.45 } else if t.uneven < 0.6 { 1.0 } else { 1.7 };
        let shade = (0.42 + 0.58 * lit(x, z)) * (0.94 + 0.12 * tone);
        // (a nap shows more of its feet)
        let k = if t.blade < 0.02 { 1.25 } else { 1.0 };
        let hi = t.color.map(|c| c * 1.95 * k * shade);
        // the feet of mown grass are the ground, or each card would stand out
        let mown = t.uneven < 0.6 && t.blade >= 0.02;
        let lo = t.color.map(|c| c * if mown { 1.62 } else { 1.15 } * k * shade);
        // and its blades spread from there
        let (narrow, wide) = if mown { (0.55, 1.10) } else { (1.0, 1.0) };
        // which half of the picture, and how much of its width
        let (v0, v1) = if t.uneven < 0.6 { (6.0, 123.0) } else { (134.0, 251.0) };
        let long = w / h.max(0.01) * 0.5 * (v1 - v0) / 117.0;
        // the dense layers have single cards, turned anyhow
        for k in 0..if size < CHUNK { 1 } else { 2 } {
            let a = turn + k as f32 * (1.1 + tall);
            let u = Vec3::new(a.cos(), 0.0, a.sin()) * w;
            // side by side, not a cross
            let p = p + Vec3::new(a.sin(), 0.0, -a.cos()) * (w * (k as f32 * 1.6 - 0.8));
            // the root line follows a slope
            let u = u - Vec3::Y * (u.dot(up) / up.y.max(0.3));
            let lean = Vec3::new(-a.sin(), 0.0, a.cos()) * h * (if size < CHUNK { 0.5 * (tone - 0.5) } else if k == 0 { 0.65 } else { -0.70 } - 0.4 * (tone - 0.5));
            // short blades hardly give way to the wind
            let sway = (h * 2.4).min(0.55);
            let (foot, top) = (p - Vec3::Y * 0.004, Vec3::Y * h + lean);
            let b = g.v.len() as u32;
            for (at, u, v, c, s) in [(foot - u * narrow, 0.0, v1, lo, 0.0), (foot + u * narrow, long, v1, lo, 0.0), (foot + u * wide + top, long, v0, hi, sway), (foot - u * wide + top, 0.0, v0, hi, sway)] {
                g.vert(at, vec2(u + (tone + k as f32 * 0.37) * 7.0, v / CELL as f32), rgba(c, s), up);
            }
            g.i.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        }
    }
    true
}

/// A chunk of one of the dense layers close to the camera.
fn grow_lawn(ctx: &GroundCtx, s: &mut Sprouting, (cx, cz): (i32, i32), tier: usize, ring: usize, until: Until) -> bool {
    let l = &LAWN[ring];
    build_turf(ctx, s, (cx as f32 * l.side, cz as f32 * l.side), l.side, (l.density[tier] * l.side * l.side) as usize, l.card, until)
}

/// Plants of one chunk. Tufts come in random order, so drawing only the
/// first half of the indices thins the chunk evenly.
fn grow_chunk(ctx: &GroundCtx, s: &mut Sprouting, (cx, cz): (i32, i32), tier: usize, until: Until) -> bool {
    let b = biome(&ctx.pal.world);
    let (x0, z0) = (cx as f32 * CHUNK, cz as f32 * CHUNK);
    let (ox, oz, sx, sz) = active_map_bounds();
    if x0 < ox || z0 < oz || x0 + CHUNK > ox + sx || z0 + CHUNK > oz + sz {
        return true;
    }
    let boxes = boxes_near(ctx, x0, z0, CHUNK);
    let wet: Vec<&WaterRect> = ctx
        .water
        .iter()
        .filter(|w| (x0 + CHUNK * 0.5 - w.x).abs() < w.hx + CHUNK && (z0 + CHUNK * 0.5 - w.z).abs() < w.hz + CHUNK)
        .collect();
    let n = (GRASS_DENSITY[tier] * CHUNK * CHUNK) as usize;
    if places::turf(x0 + 0.5 * CHUNK, z0 + 0.5 * CHUNK).is_some() {
        return build_turf(ctx, s, (x0, z0), CHUNK, n, 0.15, until);
    }
    let Sprouting { g, r, i: done, .. } = s;
    let tau = std::f32::consts::TAU;
    let from = *done;
    while *done < n {
        if *done > from && *done % 8 == 0 && over(until) {
            return false;
        }
        *done += 1;
        let (x, z) = (x0 + r.f() * CHUNK, z0 + r.f() * CHUNK);
        let (chance, turn, size, kind, tone) = (r.f(), r.f() * tau, r.f(), r.f(), r.f());
        if Vec2::new(x - ctx.pad.x, z - ctx.pad.z).length() < 5.0 {
            continue;
        }
        // heights among rock are dear, and most tufts end here
        if places::active() && chance > most_cover(&b, ctx.pal, x, z) {
            continue;
        }
        let p = Vec3::new(x, ctx.terr.height(x, z), z);
        // depth below the nearest water surface: < 0 on dry land
        let below = wet
            .iter()
            .filter(|w| (x - w.x).abs() <= w.hx && (z - w.z).abs() <= w.hz)
            .map(|w| w.top - p.y)
            .fold(f32::NEG_INFINITY, f32::max);
        if below > 0.55 {
            continue;
        }
        if below > -0.55 {
            // reed belt along the shore, in clumps
            if !places::active() && chance < 0.55 && vnoise2(x * 0.16, z * 0.16, 2.0) > 0.42 {
                let h = 1.0 + 0.9 * size;
                let c = [0.46, 0.50, 0.24].map(|c| c * (0.8 + 0.35 * tone));
                for k in 0..2 {
                    let a = turn + k as f32 * 1.57;
                    let u = Vec3::new(a.cos(), 0.0, a.sin()) * 0.55;
                    g.standing(p - Vec3::Y * 0.1, u, Vec3::Y * h, CELL_REED, c.map(|c| c * 0.7), c, Vec3::Y, 0.75);
                }
            }
            continue;
        }
        let cover = cover_at(&b, ctx.pal, ctx.terr, x, z);
        if chance > cover || built_over(&boxes, p) || minigames::arena::bare(x, z) {
            continue;
        }
        let dry = (vnoise2(x * 0.06, z * 0.06, ctx.pal.seed + 21.0) * 0.9 + (tone - 0.5) * 0.35 + b.dryness - 0.45).clamp(0.0, 1.0);
        let c = [0, 1, 2].map(|i| b.fresh[i] + (b.dry[i] - b.fresh[i]) * dry);
        let c = c.map(|c| c * (0.86 + 0.28 * size));
        // plants on dark soil and shaded slopes are darker too, and their
        // roots take the colour of the ground they stand in
        let ground = ctx.ground_color(x, z);
        let lum = |c: [f32; 3]| c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
        let k = (0.35 + 0.65 * lum(ground) / (lum(c) * 0.70)).clamp(0.55, 1.08);
        let c = c.map(|c| c * k);
        let lo = [0, 1, 2].map(|i| c[i] * 0.40 + ground[i] * 0.55);
        let up = ctx.terr.normal(x, z);
        let undergrowth = 0.012 + 0.00006 * b.bushes as f32;
        if kind < undergrowth && b.blade > 0.2 {
            let s = 0.45 + 0.55 * size;
            let c = c.map(|c| c * 0.92);
            for k in 0..3 {
                let a = turn + k as f32 * 1.05;
                let u = Vec3::new(a.cos(), 0.0, a.sin()) * s;
                g.standing(p - Vec3::Y * 0.05, u, Vec3::Y * s * 1.15, CELL_FERN, lo, c, up, 0.5);
            }
            continue;
        }
        let flower = kind > 1.0 - b.flowers * 0.45 * vnoise2(x * 0.08, z * 0.08, 14.0) * 2.0;
        let (cell, hi) = if flower { (CELL_FLOWER, c.map(|c| c * 0.4 + 0.55)) } else { (CELL_GRASS, c) };
        let h = b.blade * (0.62 + 0.76 * size) * (0.75 + 0.5 * vnoise2(x * 0.09, z * 0.09, 5.0)) * (0.6 + 0.4 * cover);
        let w = 0.34 + 0.16 * tone;
        for k in 0..2 {
            let a = turn + k as f32 * 1.4;
            let u = Vec3::new(a.cos(), 0.0, a.sin()) * w;
            // the two fans lean apart, so a tuft has body from above too
            let lean = Vec3::new(-a.sin(), 0.0, a.cos()) * h * (if k == 0 { 0.30 } else { -0.45 } - 0.25 * (tone - 0.5));
            g.standing(p - Vec3::Y * 0.03, u, Vec3::Y * h + lean, cell, lo, hi, up, 0.55);
        }
    }
    true
}

/// A chunk on its way. Some take 20 ms, so they grow over several frames, and
/// look as if done at once.
struct Sprouting {
    g: Geo,
    r: Rng,
    /// places tried so far
    i: usize,
    /// sunlight on a grid, where it was asked for
    sun: Vec<f32>,
}

type Until = Option<std::time::Instant>;

fn over(until: Until) -> bool {
    until.is_some_and(|t| std::time::Instant::now() > t)
}

impl Sprouting {
    fn new(ctx: &GroundCtx, (cx, cz): (i32, i32), ring: Option<usize>) -> Sprouting {
        let (cx, cz) = (cx as u32, cz as u32);
        let r = match ring {
            Some(_) => Rng::new(cx.wrapping_mul(0x2f0b_4c47) ^ cz.wrapping_mul(0x4cf5_ad43) ^ 0x51ed),
            None => Rng::new(cx.wrapping_mul(0x1f1f_1f1f) ^ cz.wrapping_mul(0x5f35_6495) ^ (ctx.pal.seed * 97.0) as i32 as u32),
        };
        Sprouting { g: Geo::default(), r, i: 0, sun: Vec::new() }
    }

    /// True when all of it is there.
    fn grow(&mut self, ctx: &GroundCtx, k: (i32, i32), tier: usize, ring: Option<usize>, until: Until) -> bool {
        match ring {
            Some(ring) => grow_lawn(ctx, self, k, tier, ring, until),
            None => grow_chunk(ctx, self, k, tier, until),
        }
    }
}

#[cfg(test)]
pub fn build_chunk(ctx: &GroundCtx, cx: i32, cz: i32, tier: usize) -> Geo {
    let mut s = Sprouting::new(ctx, (cx, cz), None);
    s.grow(ctx, (cx, cz), tier, None, None);
    s.g
}

#[cfg(test)]
fn build_lawn(ctx: &GroundCtx, cx: i32, cz: i32, tier: usize, ring: usize) -> Geo {
    let mut s = Sprouting::new(ctx, (cx, cz), Some(ring));
    s.grow(ctx, (cx, cz), tier, Some(ring), None);
    s.g
}

struct Chunk {
    mesh: Option<StaticRanges>,
    n: i32,
    min: Vec3,
    max: Vec3,
}

/// Grass around the camera, built chunk by chunk as it moves.
#[derive(Default)]
pub struct Grass {
    chunks: std::collections::HashMap<(i32, i32), Chunk>,
    key: (u32, usize, u32),
    /// one of the dense layers on kept lawns
    ring: Option<usize>,
    /// the one being built
    next: Option<((i32, i32), Sprouting)>,
    /// not a fresh world any more
    grown: bool,
}

impl Grass {
    pub fn lawn(ring: usize) -> Grass {
        Grass { ring: Some(ring), ..Default::default() }
    }

    /// how far it is drawn, 0 = not at all
    pub fn reach(&self, tier: usize) -> f32 {
        match self.ring {
            Some(_) if !places::has_turf() => 0.0,
            Some(k) => LAWN[k].reach[tier],
            None => GRASS_DIST[tier],
        }
    }

    /// forget everything: the ground or what stands on it has changed
    pub fn clear(&mut self) {
        self.chunks.clear();
        self.next = None;
        self.grown = false;
    }

    /// Build missing chunks, nearest first, for at most `budget` seconds.
    pub fn update(&mut self, ctx: &GroundCtx, cam: Vec3, world_id: u32, tier: usize, tex: [&Texture2D; 2], budget: f64) {
        let kept = places::has_turf();
        // the shadows are in the blades there
        let sun = if kept { ctx.pal.sun.x.to_bits() ^ ctx.pal.sun.y.to_bits().rotate_left(9) } else { 0 };
        if self.key != (world_id, tier, sun) {
            self.clear();
            self.key = (world_id, tier, sun);
        }
        let far = self.reach(tier);
        let side = self.ring.map_or(CHUNK, |k| LAWN[k].side);
        let height = cam.y - ctx.terr.height(cam.x, cam.z);
        if far <= 0.0 || height > far {
            return;
        }
        let (cx, cz) = ((cam.x / side).floor() as i32, (cam.z / side).floor() as i32);
        let reach = (far / side).ceil() as i32;
        self.chunks.retain(|k, _| (k.0 - cx).abs() <= reach + 2 && (k.1 - cz).abs() <= reach + 2);
        let mut want: Vec<(i32, (i32, i32))> = Vec::new();
        for z in -reach..=reach {
            for x in -reach..=reach {
                let k = (cx + x, cz + z);
                if x * x + z * z <= (reach + 1) * (reach + 1) && !self.chunks.contains_key(&k) {
                    want.push((x * x + z * z, k));
                }
            }
        }
        want.sort_unstable();
        // a fresh world fills in at once, flight only tops up; a little faster
        // where next to nothing grows yet, as after a dive
        let budget = if !self.grown { 0.15 } else if self.chunks.len() < 9 { budget * 3.0 } else { budget };
        self.grown = true;
        let until = Some(std::time::Instant::now() + std::time::Duration::from_secs_f64(budget));
        // first what was begun, unless it is out of reach by now
        self.next.take_if(|n| !want.iter().any(|w| w.1 == n.0));
        if let Some(n) = &self.next {
            want.retain(|w| w.1 != n.0);
            want.insert(0, (0, n.0));
        }
        for (_, k) in want {
            let (_, mut s) = self.next.take().unwrap_or_else(|| (k, Sprouting::new(ctx, k, self.ring)));
            if !s.grow(ctx, k, tier, self.ring, until) {
                self.next = Some((k, s));
                break;
            }
            let g = s.g;
            let (mut min, mut max) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
            for v in &g.v {
                min = min.min(v.position);
                max = max.max(v.position);
            }
            let n = g.i.len() as i32;
            self.chunks.insert(k, Chunk { mesh: g.upload(tex[places::turf((k.0 as f32 + 0.5) * side, (k.1 as f32 + 0.5) * side).is_some() as usize]), n, min, max });
            if over(until) {
                break;
            }
        }
    }

    pub fn draw(&self, cam: Vec3, tier: usize, sees: impl Fn(Vec3, Vec3) -> bool) {
        let far = self.reach(tier);
        let mut near: Vec<(f32, &Chunk)> = self
            .chunks
            .values()
            .filter(|c| c.mesh.is_some())
            .map(|c| (cam.distance(cam.clamp(c.min, c.max)), c))
            .filter(|(d, c)| *d < far && sees(c.min, c.max))
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (d, c) in near {
            // thin out with distance: a full field reads the same from afar
            let keep = if self.ring.is_some() { (1.15 - d / far).clamp(0.25, 1.0) } else { (1.15 - 0.85 * d / far).clamp(0.3, 1.0) };
            // whole plants only: every one is made of 6-index cards, in
            // pairs or triples, so a multiple of 36 ends between plants
            let n = ((c.n as f32 * keep) as i32 / 36 * 36).max(36).min(c.n);
            if let Some(m) = &c.mesh {
                m.draw(&[(0, n)]);
            }
        }
    }
}

/// Bushes over the whole map: one static mesh.
pub fn build_bushes(ctx: &GroundCtx, gates: &[Gate]) -> Mesh {
    let mut g = Geo::default();
    let b = biome(&ctx.pal.world);
    let (ox, oz, sx, sz) = active_map_bounds();
    let mut r = Rng::new((ctx.pal.seed * 311.0) as i32 as u32 ^ 0xB05);
    let boxes = boxes_near(ctx, ox, oz, sx.max(sz));
    // most of them where the flying happens
    let span = 520.0f32.min(sx * 0.45);
    for i in 0..b.bushes * 3 {
        let (x, z) = if i % 4 == 0 {
            (ox + (0.03 + 0.94 * r.f()) * sx, oz + (0.03 + 0.94 * r.f()) * sz)
        } else {
            (ctx.pad.x + (r.f() * 2.0 - 1.0) * span, ctx.pad.z + (r.f() * 2.0 - 1.0) * span)
        };
        let (chance, turn, size, tone) = (r.f(), r.f() * 6.28, r.f(), r.f());
        if x < ox || z < oz || x > ox + sx || z > oz + sz || vnoise2(x * 0.02, z * 0.02, ctx.pal.seed + 40.0) < 0.35 + 0.3 * chance {
            continue;
        }
        let p = Vec3::new(x, ctx.terr.height(x, z), z);
        // see-through but in the way of nobody: clear of the race line
        if pt_blocks_course(p, 7.0, gates, ctx.pad) || ctx.terr.normal(x, z).y < 0.74 || places::green(x, z) < 0.5 {
            continue;
        }
        if water_surface(ctx.water, p).is_some_and(|t| p.y < t + 0.4) || built_over(&boxes, p) || minigames::arena::taken(p, 0.0) {
            continue;
        }
        let s = 0.7 + 1.1 * size * size;
        let c = if ctx.pal.snow {
            [0.72, 0.76, 0.78]
        } else {
            let k = 0.80 + 0.35 * tone;
            [0, 1, 2].map(|i| (b.fresh[i] * 0.72 + b.dry[i] * 0.28 * b.dryness) * k * 1.05)
        };
        for k in 0..4 {
            let a = turn + k as f32 * 0.785;
            let u = Vec3::new(a.cos(), 0.0, a.sin()) * s;
            let n = Vec3::new(-a.sin(), 2.2, a.cos()).normalize();
            g.standing(p - Vec3::Y * 0.12, u, Vec3::Y * s * 1.45, CELL_BUSH, c.map(|c| c * 0.72), c, n, 0.22);
        }
        g.card(p + Vec3::Y * s * 0.85, Vec3::X * s * 0.8, Vec3::Z * s * 0.8, CELL_LEAF2, rgba(c, 0.2), Vec3::Y);
        if g.v.len() > 60_000 {
            break;
        }
    }
    Mesh { vertices: g.v, indices: g.i.iter().map(|&i| i as u16).collect(), texture: None }
}

/// Extra trees in clumps, clear of the course, buildings and water.
pub fn plant_woods(out: &mut Vec<Obstacle>, pal: &Palette, terr: &Terrain, landmarks: &[Landmark], structs: &[Prop], gates: &[Gate], pad: Vec3) {
    let b = biome(&pal.world);
    let list = obstacle_profile(pal.kind).tree_sp;
    let (ox, oz, sx, sz) = active_map_bounds();
    let mut r = Rng::new((pal.seed * 577.0) as i32 as u32 ^ 0x700D);
    let want = out.len() + b.woods;
    let span = 480.0f32.min(sx * 0.42);
    for _ in 0..b.woods * 6 {
        if out.len() >= want {
            break;
        }
        let (x, z) = (pad.x + (r.f() * 2.0 - 1.0) * span, pad.z + (r.f() * 2.0 - 1.0) * span);
        let (pick, size) = (r.f(), r.f());
        if x < ox + 20.0 || z < oz + 20.0 || x > ox + sx - 20.0 || z > oz + sz - 20.0 {
            continue;
        }
        if vnoise2(x * 0.014, z * 0.014, pal.seed + 60.0) < 0.52 {
            continue;
        }
        let rad = (1.7 + size * 1.5) * age_scale(tree_age_at(x, z)).max(0.75);
        let p = Vec3::new(x, terr.height(x, z), z);
        if pt_blocks_course(p, rad + 11.0, gates, pad)
            || terr.normal(x, z).y < 0.80
            || scatter_blocked(p, rad, landmarks, structs)
            || out.iter().any(|o| Vec2::new(o.p.x - x, o.p.z - z).length() < (o.r + rad) * 0.9)
        {
            continue;
        }
        let sp = list[((pick * list.len() as f32) as usize).min(list.len() - 1)];
        out.push(Obstacle::new(p, rad, sp));
    }
}

// ---- lakes and water ----

const LAKE_DEPTH: f32 = 4.0;

/// shoreline distance by direction, so no lake is a circle
fn shore(r: f32, a: f32, s: f32) -> f32 {
    r * (1.0 + 0.13 * (a * 2.0 + s).sin() + 0.08 * (a * 3.0 + s * 2.3).sin() + 0.04 * (a * 5.0 - s).sin())
}

/// Dig this world's lake: pick open, fairly level ground near the pad and
/// clear of the course, hollow out the terrain and add the water slab.
pub fn carve_lake(terr: &mut Terrain, relief: &mut Mesh, landmarks: &mut Vec<Landmark>, structs: &[Prop], pal: &Palette, gates: &[Gate], pad: Vec3) -> bool {
    let b = biome(&pal.world);
    let side = (terr.h.len() as f32).sqrt().round() as usize;
    if b.lake <= 0.0 || side < 3 || relief.vertices.len() < terr.h.len() {
        return false;
    }
    let (ox, oz, sx, sz) = active_map_bounds();
    let (cell_x, cell_z) = (sx / (side - 1) as f32, sz / (side - 1) as f32);
    // the grid has to be able to show a shoreline
    let radius = b.lake.max(cell_x.max(cell_z) * 3.6);
    let seed = pal.seed;
    let reach = radius * 1.30;
    // buildings close to the shore are fine, in the water they aren't
    let solid: Vec<_> = landmarks.iter().filter(|l| l.1.y < 200.0).map(|l| (l.0, l.1 * 0.5)).chain(structs.iter().map(|s| (s.c, s.h))).collect();
    let mut best: Option<(f32, f32, f32, f32)> = None;
    for step in 0..900 {
        // spiral outward from the pad
        let a = step as f32 * 2.39996;
        let d = radius + 40.0 + 19.0 * (step as f32).sqrt();
        let (x, z) = (pad.x + a.cos() * d, pad.z + a.sin() * d);
        let m = reach + 3.0 * cell_x.max(cell_z);
        if x - m < ox || z - m < oz || x + m > ox + sx || z + m > oz + sz {
            continue;
        }
        if pt_blocks_course(Vec3::new(x, 0.0, z), reach + 14.0, gates, pad) {
            continue;
        }
        if solid.iter().any(|(c, h)| (c.x - x).abs() < h.x + reach + 3.0 && (c.z - z).abs() < h.z + reach + 3.0) {
            continue;
        }
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        for i in 0..=8 {
            for j in 0..=8 {
                let h = terr.height(x + (i as f32 / 4.0 - 1.0) * reach, z + (j as f32 / 4.0 - 1.0) * reach);
                lo = lo.min(h);
                hi = hi.max(h);
            }
        }
        // level ground first, then close to the action
        let score = (hi - lo) * 14.0 + d * 0.25;
        if hi - lo < 14.0 && best.is_none_or(|b| score < b.0) {
            best = Some((score, x, z, lo));
        }
    }
    let Some((_, x, z, lo)) = best else {
        eprintln!("lake: no room in {}", pal.world);
        return false;
    };
    let top = lo - 0.35;
    let (cols, rows) = (side, side);
    let old = terr.h.clone();
    for j in 0..rows {
        let vz = oz + cell_z * j as f32;
        for i in 0..cols {
            let vx = ox + cell_x * i as f32;
            let (dx, dz) = (vx - x, vz - z);
            let s = (dx * dx + dz * dz).sqrt() / shore(radius, dz.atan2(dx), seed);
            if s >= 1.75 {
                continue;
            }
            let k = j * side + i;
            let bowl = if s < 1.0 { top - LAKE_DEPTH * (1.0 - s * s).powf(0.8) } else { top + (s - 1.0) * radius * 0.16 };
            let t = ((s - 0.95) / 0.75).clamp(0.0, 1.0);
            let t = t * t * (3.0 - 2.0 * t);
            terr.h[k] = (bowl + (old[k] - bowl) * t).min(old[k]);
            relief.vertices[k].position.y = terr.h[k];
            // wet sand and mud at the waterline, dark silt below
            let damp = (1.0 - ((terr.h[k] - top) / 0.9).clamp(0.0, 1.0)) * 0.42;
            let c = relief.vertices[k].color;
            relief.vertices[k].color = [0, 1, 2, 3].map(|n| if n == 3 { c[3] } else { (c[n] as f32 * (1.0 - damp)) as u8 });
        }
    }
    let n = side - 1;
    for j in 0..rows {
        for i in 0..cols {
            let (vx, vz) = (ox + cell_x * i as f32, oz + cell_z * j as f32);
            if (vx - x).abs() > radius * 2.6 || (vz - z).abs() > radius * 2.6 {
                continue;
            }
            let (il, ir, jl, jr) = (i.saturating_sub(1), (i + 1).min(n), j.saturating_sub(1), (j + 1).min(n));
            let gx = (terr.h[j * side + ir] - terr.h[j * side + il]) / ((ir - il) as f32 * cell_x);
            let gz = (terr.h[jr * side + i] - terr.h[jl * side + i]) / ((jr - jl) as f32 * cell_z);
            let nm = Vec3::new(-gx, 1.0, -gz).normalize();
            relief.vertices[j * side + i].normal = Vec4::new(nm.x, nm.y, nm.z, 0.86);
        }
    }
    let w = b.water;
    let half = reach.min(radius * 1.30);
    landmarks.push((Vec3::new(x, top - 0.25, z), Vec3::new(half * 2.0, 0.5, half * 2.0), Color::new(w[0], w[1], w[2], 1.0)));
    eprintln!("lake: r {radius:.0} m at {x:.0},{z:.0}, surface {top:.1}");
    true
}

/// The visible water: one flat sheet per slab, only where the ground is
/// below it, each vertex carrying the water depth (uv.x, 1 = 8 m) for the
/// shader's shallows and foam. A single sheet can't flicker against itself.
pub fn build_water(landmarks: &[Landmark], terr: &Terrain) -> Vec<Mesh> {
    let (ox, oz, sx, sz) = active_map_bounds();
    let native = (sx / 250.0).max(sz / 250.0);
    let mut out: Vec<Mesh> = Vec::new();
    let slabs: Vec<&Landmark> = landmarks.iter().filter(|l| is_water(l)).collect();
    for (si, l) in slabs.iter().enumerate() {
        let (hx, hz) = (l.1.x * 0.5, l.1.z * 0.5);
        let y = l.0.y + l.1.y * 0.5;
        let (x0, x1, z0, z1) = (l.0.x - hx, l.0.x + hx, l.0.z - hz, l.0.z + hz);
        let small = hx.max(hz) < 200.0;
        // fine over the map, coarse for open sea beyond it
        let lines = |a: f32, b: f32, m0: f32, m1: f32| {
            let mut v = vec![a];
            let (f0, f1) = (a.max(m0), b.min(m1));
            if f1 > f0 {
                let step = if small { native.min((f1 - f0) / 24.0) } else { native };
                let n = ((f1 - f0) / step).ceil() as usize;
                v.extend((0..=n).map(|k| f0 + (f1 - f0) * k as f32 / n as f32));
            }
            v.push(b);
            v.dedup_by(|a, b| (*a - *b).abs() < 0.01);
            v
        };
        let (xs, zs) = (lines(x0, x1, ox, ox + sx), lines(z0, z1, oz, oz + sz));
        let depth = |x: f32, z: f32| y - outer_ground_height(x, z, terr);
        let row = |z: f32| xs.iter().map(|&x| depth(x, z)).collect::<Vec<f32>>();
        let mut lo = row(zs[0]);
        for j in 0..zs.len() - 1 {
            let hi = row(zs[j + 1]);
            for i in 0..xs.len() - 1 {
                let d = [lo[i], lo[i + 1], hi[i + 1], hi[i]];
                if d.iter().all(|d| *d < -0.6) {
                    continue;
                }
                let mid = Vec3::new((xs[i] + xs[i + 1]) * 0.5, y, (zs[j] + zs[j + 1]) * 0.5);
                // where two slabs overlap only the first is drawn
                if slabs[..si].iter().any(|o| {
                    (mid.x - o.0.x).abs() < o.1.x * 0.5 && (mid.z - o.0.z).abs() < o.1.z * 0.5 && (o.0.y + o.1.y * 0.5 - y).abs() < 1.0
                }) {
                    continue;
                }
                if out.last().is_none_or(|m| m.vertices.len() > 60_000) {
                    out.push(Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None });
                }
                let m = out.last_mut().unwrap();
                let b = m.vertices.len() as u16;
                for (k, (x, z)) in [(xs[i], zs[j]), (xs[i + 1], zs[j]), (xs[i + 1], zs[j + 1]), (xs[i], zs[j + 1])].into_iter().enumerate() {
                    m.vertices.push(Vertex::new2(Vec3::new(x, y, z), vec2(d[k] / 8.0, 0.0), l.2));
                }
                m.indices.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
            }
            lo = hi;
        }
    }
    out
}

/// Colour and range of the murk around a camera under water.
pub fn murk(night: bool) -> (Vec3, Vec2) {
    (Vec3::new(0.07, 0.24, 0.26) * if night { 0.25 } else { 1.0 }, vec2(-1.5, 9.0))
}

/// Under the surface of a slab. Slabs are a few metres deep, so flying below
/// an elevated pool stays dry.
pub fn in_water(rects: &[WaterRect], p: Vec3) -> bool {
    const DEEP: f32 = 4.5;
    places::in_stream(p) || rects.iter().any(|w| (p.x - w.x).abs() <= w.hx && (p.z - w.z).abs() <= w.hz && p.y < w.top && p.y > w.top - DEEP)
}

pub const WATER_FS: &str = r#"#version 100
#ifdef GL_ES
precision highp float;
#endif
varying lowp vec4 color;
varying highp vec2 uv;
varying highp vec3 wpos;
uniform vec3 CamPos;
uniform vec3 FogColor;
uniform vec2 FogRange;
uniform vec3 SunDir;
uniform vec3 SunColor;
uniform vec3 SkyColor;
// time, quality 0..2, night 0/1, wind
uniform vec4 WatCfg;
// rotor wash: x, z, radius, strength
uniform vec4 Blow[4];

//NOISE
// rings running outward (slope xy) and the white water between them (z)
vec3 rings(vec2 p, vec4 b) {
    vec2 to = p - b.xy;
    float r = length(to) + 0.001;
    float q = r / (b.z + 0.25);
    // unused, or too far out to see
    if (b.w <= 0.0 || q > 9.0) return vec3(0.0);
    float k = b.w * smoothstep(0.1, 0.8, q) * exp(-0.55 * max(q - 1.0, 0.0));
    float t = atan(to.y, to.x);
    float a = r * 17.0 - WatCfg.x * 21.0 + 0.5 * sin(t * 3.0 + r * 2.0) + 0.4 * sin(t * 7.0 - r * 3.1 + WatCfg.x * 1.7);
    return vec3(to / r * (cos(a) * 0.34 * k), k * exp(-1.1 * abs(q - 1.1)) * (0.55 + 0.45 * sin(a)));
}
vec2 wave(vec2 p, vec2 dir, float len, float speed, float amp) {
    return dir * (cos(dot(p, dir) * (6.2832 / len) + WatCfg.x * speed) * amp);
}

void main() {
    vec3 to = CamPos - wpos;
    float d = length(to);
    vec3 V = to / max(d, 0.001);
    vec3 L = normalize(SunDir);
    float depth = uv.x * 8.0;
    vec2 p = wpos.xz;

    // long swells bent by noise so no pattern repeats, then fine ripples
    float warp = noise(p * 0.07);
    vec2 q = p + vec2(warp, -warp) * 5.0;
    vec2 g = wave(q, vec2(0.80, 0.60), 9.0, 1.1, 0.030) + wave(q, vec2(-0.45, 0.89), 5.3, 1.7, 0.028);
    if (WatCfg.y > 0.5) {
        g += wave(q, vec2(0.98, -0.20), 2.7, 2.6, 0.026) + wave(q, vec2(-0.70, -0.71), 1.6, 3.4, 0.022);
    }
    if (WatCfg.y > 1.5 && d < 120.0) {
        vec2 r = p * 1.9 + vec2(WatCfg.x * 0.55, -WatCfg.x * 0.4);
        float n0 = noise(r);
        g += vec2(noise(r + vec2(0.35, 0.0)) - n0, noise(r + vec2(0.0, 0.35)) - n0) * (0.22 * (1.0 - d / 120.0));
    }
    // waves smaller than a pixel only sparkle: calm them with distance
    g *= WatCfg.w / (1.0 + d * 0.006);
    float white = 0.0;
    if (Blow[0].w + Blow[1].w + Blow[2].w + Blow[3].w > 0.0) {
        vec3 b = rings(p, Blow[0]) + rings(p, Blow[1]) + rings(p, Blow[2]) + rings(p, Blow[3]);
        g += b.xy / (1.0 + d * 0.03);
        white = clamp(b.z, 0.0, 1.0);
    }
    // the open sea at a beach: breakers roll in where it gets shallow, steep
    // and white in front, foam in shreds behind them
    if (color.a < 0.5 && depth < 3.6 && depth > -0.1 && CamPos.y > wpos.y) {
        float run = depth + (noise(p * 0.021) - 0.5) * 1.5 + (warp - 0.5) * 0.35;
        float at = run * 0.85 + WatCfg.x * 0.10;
        float f = fract(at);
        float some = smoothstep(0.30, 0.58, noise(p * 0.028 + floor(at) * 7.31));
        float lace = noise(p * 0.55 + WatCfg.x * 0.05) * 0.55 + noise(p * 1.7 - WatCfg.x * 0.08) * 0.45;
        float crest = smoothstep(0.0, 0.03, f) * exp(-f * 9.0) * 1.5;
        float trail = exp(-f * 2.6) * smoothstep(0.42, 0.66, lace) * 0.9;
        float surf = (crest + trail) * some * smoothstep(3.4, 1.8, depth);
        surf = max(surf, smoothstep(0.42, 0.05, depth) * smoothstep(0.30, 0.55, lace));
        white = max(white, clamp(surf, 0.0, 1.0) * 1.7);
    }
    vec3 N = normalize(vec3(-g.x, 1.0, -g.y));

    float night = (mod(WatCfg.z, 2.0) > 0.5) ? 0.30 : 1.0;
    float ndv = max(dot(N, V), 0.0);
    float fres = 0.03 + 0.97 * pow(1.0 - ndv, 5.0);

    // reflected sky: haze low down, blue higher up
    vec3 R = reflect(-V, N);
    vec3 sky = mix(FogColor, SkyColor, smoothstep(0.0, 0.55, max(R.y, 0.0)));

    // the water's own colour: light and clear in the shallows
    float deep = clamp(1.0 - exp(-max(depth, 0.0) * 0.55), 0.0, 1.0);
    vec3 shallow = color.rgb * 1.7 + vec3(0.05, 0.08, 0.06);
    vec3 body = mix(shallow, color.rgb, deep) * (0.55 + 0.55 * max(L.y, 0.0)) * SunColor * night;
    vec3 col = mix(body, sky, fres);

    float spec = pow(max(dot(R, L), 0.0), 220.0) * 1.6 + pow(max(dot(R, L), 0.0), 28.0) * 0.14;
    col += SunColor * (spec * night);

    float alpha = mix(0.35 + 0.60 * deep, 1.0, fres);
    if (WatCfg.y > 0.5 && WatCfg.z < 1.5) {
        // foam lapping at the shore
        float lap = 0.16 + 0.07 * sin(WatCfg.x * 0.9 + warp * 12.0);
        float foam = (1.0 - smoothstep(lap * 0.4, lap * 1.9, depth)) * smoothstep(0.30, 0.65, noise(p * 2.3 + WatCfg.x * 0.12));
        col = mix(col, vec3(0.92, 0.95, 0.96) * (0.35 + 0.65 * night), foam * 0.65);
        alpha = max(alpha, foam * 0.8);
    }
    col = mix(col, vec3(0.88, 0.94, 0.97) * (0.35 + 0.65 * night), white * 0.5);
    alpha = max(alpha, white * 0.6);
    // the sheet melts into the bank instead of cutting it
    alpha *= WatCfg.z < 1.5 ? smoothstep(-0.04, 0.10, depth) : smoothstep(0.0, 0.42, depth);

    if (CamPos.y < wpos.y) {
        // from below: daylight only comes through the window overhead
        vec3 B = normalize(vec3(g.x * 3.0, 1.0, g.y * 3.0));
        float window = smoothstep(0.58, 0.80, -dot(B, V));
        col = mix(FogColor * 0.8, (SkyColor * 0.6 + SunColor * 0.4) * night, window);
        alpha = 1.0;
    }

    float f = clamp((d - FogRange.x) / (FogRange.y - FogRange.x), 0.0, 1.0);
    f = f * f * (3.0 - 2.0 * f);
    gl_FragColor = vec4(mix(col, FogColor, f * 0.92), alpha);
}
"#;

pub fn load_water_material(noise: &Texture2D, lit: bool) -> Option<Material> {
    use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Comparison, Equation, PipelineParams, UniformType};
    let params = MaterialParams {
        pipeline_params: PipelineParams {
            depth_write: true,
            depth_test: Comparison::LessOrEqual,
            color_blend: Some(BlendState::new(
                Equation::Add,
                BlendFactor::Value(BlendValue::SourceAlpha),
                BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
            )),
            // (the picture stays opaque, as with the leaves)
            alpha_blend: Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::OneMinusValue(BlendValue::SourceAlpha))),
            ..Default::default()
        },
        uniforms: vec![
            UniformDesc::new("CamPos", UniformType::Float3),
            UniformDesc::new("FogColor", UniformType::Float3),
            UniformDesc::new("FogRange", UniformType::Float2),
            UniformDesc::new("SunDir", UniformType::Float3),
            UniformDesc::new("SunColor", UniformType::Float3),
            UniformDesc::new("SkyColor", UniformType::Float3),
            UniformDesc::new("WatCfg", UniformType::Float4),
            UniformDesc::new("Blow", UniformType::Float4).array(downwash::AIRCRAFT),
        ],
        textures: vec!["Noise".to_string()],
    };
    let vs = FOG_VS.replace("varying lowp vec2 uv", "varying highp vec2 uv");
    if lit {
        return crate::light::load(crate::light::Kind::Water, &vs, &WATER_FS.replace("//NOISE", NOISE_GLSL), params).inspect(|m| m.set_texture("Noise", noise.clone()));
    }
    load_material(ShaderSource::Glsl { vertex: &vs, fragment: &WATER_FS.replace("//NOISE", NOISE_GLSL) }, params)
        .inspect(|m| m.set_texture("Noise", noise.clone()))
        .map_err(|e| eprintln!("water: material failed ({e:?})"))
        .ok()
}

/// Ground shadows: same vertices as the plants, pulled toward the camera a
/// little so they never fight with the ground they lie on.
pub fn load_shadow_material() -> Option<Material> {
    use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Comparison, Equation, PipelineParams, UniformType};
    let params = MaterialParams {
        pipeline_params: PipelineParams {
            depth_write: false,
            // without this they would show through walls
            depth_read_only: true,
            depth_test: Comparison::LessOrEqual,
            color_blend: Some(BlendState::new(
                Equation::Add,
                BlendFactor::Value(BlendValue::SourceAlpha),
                BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
            )),
            // (the picture stays opaque, as with the leaves)
            alpha_blend: Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::OneMinusValue(BlendValue::SourceAlpha))),
            ..Default::default()
        },
        uniforms: vec![UniformDesc::new("CamPos", UniformType::Float3), UniformDesc::new("Shade", UniformType::Float2)],
        ..Default::default()
    };
    let vs = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
varying highp vec2 uv;
varying highp float dist;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec3 CamPos;
void main() {
    vec3 to = CamPos - position;
    dist = length(to);
    // lift by a fixed share of the distance: constant in depth-buffer terms
    vec3 p = position + to * min(0.004, 0.25 / max(dist, 0.01));
    gl_Position = Projection * vec4(p, 1.0);
    uv = texcoord;
}"#;
    let fs = r#"#version 100
#ifdef GL_ES
precision highp float;
#endif
varying highp vec2 uv;
varying highp float dist;
uniform sampler2D Texture;
// strength, reach
uniform vec2 Shade;
void main() {
    vec4 t = texture2D(Texture, uv);
    gl_FragColor = vec4(t.rgb, t.a * Shade.x * (1.0 - smoothstep(Shade.y * 0.6, Shade.y, dist)));
}"#;
    load_material(ShaderSource::Glsl { vertex: vs, fragment: fs }, params)
        .map_err(|e| eprintln!("shadow: material failed ({e:?})"))
        .ok()
}

pub fn shadow_reach(tier: usize) -> f32 {
    SHADOW_DIST[tier]
}

/// Dev hook BOSCO_AUDIT: count what stands in the wrong place.
pub fn audit(ctx: &GroundCtx, obstacles: &[Obstacle], gates: &[Gate]) {
    let grid = |c: Vec3, h: Vec3| -> Vec<f32> {
        (0..49).map(|k| ctx.terr.height(c.x + ((k % 7) as f32 / 3.0 - 1.0) * h.x * 0.95, c.z + ((k / 7) as f32 / 3.0 - 1.0) * h.z * 0.95)).collect()
    };
    let boxes: Vec<(Vec3, Vec3)> = ctx.landmarks.iter().filter(|l| !is_water(l) && !placement::is_crag(l)).map(|l| (l.0, l.1 * 0.5)).chain(ctx.structs.iter().map(|s| (s.c, s.h))).collect();
    let (mut hidden, mut half, mut deep, mut float, mut wet) = (0, 0, 0, 0, 0);
    let mut ex: Vec<String> = Vec::new();
    for (i, (c, h)) in boxes.iter().enumerate() {
        let mut g = grid(*c, *h);
        g.sort_by(f32::total_cmp);
        let (b, t) = (c.y - h.y, c.y + h.y);
        let under = g.iter().filter(|v| **v > t - 0.05).count();
        let tag = if under == 49 { hidden += 1; "hidden" } else if under > 16 { half += 1; "half" }
        else if h.y > 1.0 && g[48] - b > 0.7 * h.y * 2.0 && g[24] - b > 0.5 * h.y * 2.0 { deep += 1; "deep" }
        else if b - g[48] > 1.0 && !boxes.iter().enumerate().any(|(j, (o, k))| j != i && (o.x - c.x).abs() < k.x + h.x + 0.6 && (o.z - c.z).abs() < k.z + h.z + 0.6 && o.y - k.y < b + 0.3 && o.y + k.y > b - 1.2) { float += 1; "float" }
        else { "" };
        if water_surface(ctx.water, *c).is_some_and(|w| g[24] < w - 0.3 && b < w) { wet += 1; }
        if !tag.is_empty() && ex.len() < 14 { ex.push(format!("{tag} c {:.0} h {:.1} terr {:.1}..{:.1}..{:.1}", c, h, g[0], g[24], g[48])); }
    }
    let (mut tw, mut ts, mut ti, mut tn) = (0, 0, 0, 0);
    for o in obstacles {
        tn += 1;
        if water_surface(ctx.water, o.p).is_some_and(|w| o.p.y < w) { tw += 1; }
        if ctx.terr.normal(o.p.x, o.p.z).y < 0.72 { ts += 1; }
        if boxes.iter().any(|(c, h)| (o.p.x - c.x).abs() < h.x + o.r * 0.5 && (o.p.z - c.z).abs() < h.z + o.r * 0.5 && o.p.y < c.y + h.y - 0.2 && o.top() > c.y - h.y) { ti += 1; }
    }
    let mut gb = 0;
    for g in gates {
        if g.c.y < ctx.terr.height(g.c.x, g.c.z) || in_water(ctx.water, g.c) || boxes.iter().any(|(c, h)| (g.c.x - c.x).abs() < h.x && (g.c.y - c.y).abs() < h.y && (g.c.z - c.z).abs() < h.z) { gb += 1; }
    }
    println!("AUDIT {:16} boxes {:4} hidden {hidden:3} half {half:3} deep {deep:3} float {float:3} wet {wet:3} | scatter {tn:4} wet {tw} steep {ts} in-box {ti} | gates {} bad {gb}", ctx.pal.world, boxes.len(), gates.len());
    for e in ex { println!("      {e}"); }
    for w in ctx.landmarks.iter().filter(|l| is_water(l)) { println!("      dwater c {:.1} sz {:.1} col {:.2} {:.2} {:.2}", w.0, w.1, w.2.r, w.2.g, w.2.b); }
    for (k, g) in gates.iter().enumerate() {
        let gy = ctx.terr.height(g.c.x, g.c.z);
        let inb = boxes.iter().find(|(c, h)| (g.c.x - c.x).abs() < h.x && (g.c.y - c.y).abs() < h.y && (g.c.z - c.z).abs() < h.z);
        if g.c.y < gy + 0.8 || in_water(ctx.water, g.c) || inb.is_some() { println!("      dgate {k} shape {} at {:.1} ground {gy:.1} box {:?}", g.shape, g.c, inb); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worlds() -> Vec<String> {
        let ws: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
        ws.into_iter().map(|w| w.world).collect()
    }

    fn flat() -> Terrain {
        set_active_map_bounds(-1000.0, -1430.0, 2000.0, 2000.0);
        Terrain { h: vec![0.0; 251 * 251] }
    }

    #[test]
    fn atlas_cells_are_painted_and_keep_a_clear_border() {
        let img = atlas_image();
        let a = |x: usize, y: usize| img.bytes[(y * ATLAS + x) * 4 + 3];
        for cy in 0..4u32 {
            for cx in 0..4u32 {
                let (x0, y0) = (cx as usize * CELL, cy as usize * CELL);
                let solid = (0..CELL * CELL).filter(|i| a(x0 + i % CELL, y0 + i / CELL) > 90).count();
                assert!(solid > CELL * CELL / 14, "cell {cx},{cy} is nearly empty: {solid}");
                if (cx, cy) != CELL_BARK && (cx, cy) != CELL_BARK_PALM {
                    assert!((0..CELL).all(|i| a(x0 + i, y0) < 40 && a(x0, y0 + i) < 40), "cell {cx},{cy} bleeds");
                }
            }
        }
    }

    #[test]
    fn trees_fill_their_collision_shape_and_lods_get_cheaper() {
        let t = flat();
        for w in [crate::minigames::arena::HEATH, crate::places::FROST, crate::minigames::arena::DUNES] {
            let pal = palette_for(w);
            for sp in [Species::Broadleaf, Species::Pine, Species::Palm, Species::DeadTree] {
                for (x, z) in [(10.0, 20.0), (-55.0, 31.0), (140.0, -90.0)] {
                    let o = Obstacle::new(Vec3::new(x, 0.0, z), 2.5, sp);
                    for tier in 0..4 {
                        let (g, _, _, spans, _) = build_scatter(std::slice::from_ref(&o), &pal, &t, tier);
                        let [near, mid, far] = spans[0];
                        assert!(near.1 > mid.1 && mid.1 > far.1 && far.1 > 0, "{sp:?} tier {tier}: {spans:?}");
                        let top = g.v.iter().map(|v| v.position.y).fold(0.0, f32::max);
                        let k = top / o.top();
                        assert!((0.85..1.25).contains(&k), "{sp:?} is {k} of its collision height");
                        let wide = g.v.iter().map(|v| Vec2::new(v.position.x - x, v.position.z - z).length()).fold(0.0, f32::max);
                        assert!(wide < o.r * 2.3, "{sp:?} spreads {wide} for r {}", o.r);
                        assert!(g.v.iter().all(|v| v.position.is_finite() && v.normal.is_finite()));
                    }
                }
            }
        }
    }

    #[test]
    fn grass_stays_off_buildings_pad_and_water() {
        let t = flat();
        let pal = palette_for(crate::minigames::arena::LEA);
        let hall: Landmark = (Vec3::new(8.0, 3.0, 8.0), Vec3::new(8.0, 8.0, 16.0), GRAY);
        let deck: Landmark = (Vec3::new(24.0, 9.0, 8.0), Vec3::new(16.0, 1.0, 16.0), GRAY);
        let lake = WaterRect { x: 40.0, z: 8.0, hx: 8.0, hz: 8.0, top: 2.0 };
        let ctx = GroundCtx { pal: &pal, terr: &t, landmarks: &[hall, deck], structs: &[], water: &[lake], pad: Vec3::new(56.0, 0.0, 8.0), relief: &[], soil: [0.5; 3] };
        let total: usize = (0..4).map(|c| build_chunk(&ctx, c, 0, 3).v.len()).sum();
        assert!(total > 2000, "a meadow has grass: {total}");
        for v in build_chunk(&ctx, 0, 0, 3).v {
            assert!((v.position.x - 8.0).abs() > 3.4, "grass in the hall at {:?}", v.position);
        }
        assert!(!build_chunk(&ctx, 1, 0, 3).v.is_empty(), "grass grows under a bridge");
        assert!(build_chunk(&ctx, 2, 0, 3).v.is_empty(), "no grass under two metres of water");
        for v in build_chunk(&ctx, 3, 0, 3).v {
            assert!(Vec2::new(v.position.x - 56.0, v.position.z - 8.0).length() > 4.0);
        }
        // grown a few tufts a frame it comes out the same
        let k = (1, 0);
        let (mut s, mut frames) = (Sprouting::new(&ctx, k, None), 1);
        let now = std::time::Instant::now();
        while !s.grow(&ctx, k, 3, None, Some(now)) {
            frames += 1;
        }
        let g = build_chunk(&ctx, 1, 0, 3);
        assert!(frames > 9 && s.g.i == g.i, "{frames}");
        assert!(s.g.v.iter().zip(&g.v).all(|(a, b)| a.position == b.position && a.color == b.color));
        // more quality, more grass
        let n: Vec<usize> = (0..5).map(|q| build_chunk(&ctx, 0, 1, q).v.len()).collect();
        assert!(n[0] == 0 && n.windows(2).all(|w| w[0] < w[1]), "{n:?}");
    }

    /// Kept lawns: short blades where grass is, nothing on hard ground, on the
    /// track, on the lines of the field or in walls; none of it elsewhere.
    #[test]
    fn lawns_of_the_campus_are_grass_only() {
        let pal = palette_for(places::CAMPUS);
        let (_, t, _, pad, _) = places::enter(places::CAMPUS);
        let ctx = GroundCtx { pal: &pal, terr: &t, landmarks: &[], structs: &[], water: &[], pad, relief: &[], soil: [0.5; 3] };
        let at = |x: f32, z: f32, ring: usize, q: usize| {
            let s = LAWN[ring].side;
            build_lawn(&ctx, (x / s).floor() as i32, (z / s).floor() as i32, q, ring)
        };
        for ring in [0, 1] {
            // lawn, outfield and football field are green, more so with quality
            for (x, z) in [(113.0, -46.0), (-20.0, 130.0), (-41.0, -80.0)] {
                let n: Vec<usize> = (0..5).map(|q| at(x, z, ring, q).v.len()).collect();
                assert!(n[0] == 0 && n.windows(2).all(|w| w[0] < w[1]), "{x} {z}: {n:?}");
            }
            // car park, track, infield, a roof
            for (x, z) in [(6.0, -199.5), (-8.0, -66.0), (30.0, -30.0), (90.0, 28.0)] {
                let near = at(x, z, ring, 4).v.iter().filter(|v| (v.position.x - x).hypot(v.position.z - z) < 2.5).count();
                assert_eq!(near, 0, "grass at {x} {z}");
            }
        }
        let mut n = 0;
        for i in -20..20 {
            for j in -20..20 {
                for v in build_lawn(&ctx, i, j, 3, 0).v.chunks_exact(4) {
                    let p = (v[0].position + v[1].position) * 0.5;
                    let h = t.height(p.x, p.z);
                    n += 1;
                    assert!((p.y - h).abs() < 0.25, "tuft {:.2} m off the ground at {p}", p.y - h);
                    assert!((v[2].position.y - v[1].position.y) < 0.40, "too long at {p}");
                }
            }
        }
        assert!(n > 100_000, "{n}");
        places::leave();
        assert!(Grass::lawn(0).reach(3) == 0.0 && Grass::default().reach(3) == GRASS_DIST[3]);
    }

    #[test]
    fn lakes_hold_water_and_keep_clear_of_the_course() {
        for w in worlds() {
            let pal = palette_for(&w);
            if biome(&w).lake <= 0.0 {
                continue;
            }
            let mut t = flat();
            for (i, h) in t.h.iter_mut().enumerate() {
                *h = 2.0 * ((i % 251) as f32 * 0.05).sin();
            }
            let blank = Vertex::new2(Vec3::ZERO, Vec2::ZERO, WHITE);
            let mut relief = Mesh { vertices: vec![blank; t.h.len()], indices: vec![], texture: None };
            let gates: Vec<Gate> = (0..6).map(|k| Gate { c: Vec3::new(0.0, 2.0, -40.0 * k as f32), yaw: 0.0, flash: 0.0, shape: 0 }).collect();
            let mut lm = Vec::new();
            assert!(carve_lake(&mut t, &mut relief, &mut lm, &[], &pal, &gates, Vec3::ZERO), "{w}");
            let rect = water_rects(&lm)[0];
            let c = Vec3::new(rect.x, rect.top, rect.z);
            assert!(t.height(c.x, c.z) < rect.top - 2.0, "{w}: deep in the middle");
            for k in 0..64 {
                // no water stands above its bank
                let (s, cs) = (k as f32 / 64.0 * std::f32::consts::TAU).sin_cos();
                let m = s.abs().max(cs.abs());
                let e = c + Vec3::new(cs * rect.hx / m, 0.0, s * rect.hz / m);
                assert!(t.height(e.x, e.z) > rect.top, "{w}: open edge at {e:?}");
            }
            for g in &gates {
                assert!(!in_water(&[rect], g.c) && (g.c.x - c.x).hypot(g.c.z - c.z) > rect.hx + 10.0);
            }
            let m = build_water(&lm, &t);
            assert!(m.iter().map(|m| m.indices.len()).sum::<usize>() > 300);
            assert!(m.iter().flat_map(|m| &m.vertices).all(|v| (v.position.y - rect.top).abs() < 1e-3), "one flat sheet");
        }
    }

    #[test]
    fn overlapping_slabs_are_drawn_once() {
        let t = Terrain { h: vec![-5.0; 251 * 251] };
        set_active_map_bounds(-1000.0, -1430.0, 2000.0, 2000.0);
        let blue = Color::new(0.1, 0.3, 0.4, 1.0);
        let a: Landmark = (Vec3::ZERO, Vec3::new(60.0, 0.5, 60.0), blue);
        let one: usize = build_water(&[a], &t).iter().map(|m| m.indices.len()).sum();
        let two: usize = build_water(&[a, a], &t).iter().map(|m| m.indices.len()).sum();
        assert_eq!(one, two);
    }

    #[test]
    fn water_swallows_only_what_is_in_it() {
        let w = [WaterRect { x: 0.0, z: 0.0, hx: 20.0, hz: 20.0, top: 2.0 }];
        assert!(in_water(&w, Vec3::new(1.0, 1.9, 1.0)));
        assert!(!in_water(&w, Vec3::new(1.0, 2.1, 1.0)), "above the surface");
        assert!(!in_water(&w, Vec3::new(21.0, 1.0, 1.0)), "beside it");
        assert!(!in_water(&w, Vec3::new(1.0, -4.0, 1.0)), "below an elevated pool");
    }
}
