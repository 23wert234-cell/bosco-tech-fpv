//! Petra, Jordan: down the Siq, a canyon 1.2 km long, to the Treasury, and
//! out through the Outer Siq to the theatre and the Royal Tombs.
//! Heights are metres above 870 m.
use super::*;

/// the floor of the canyon: metres along its path, height
const FLOOR: [(f32, f32); 8] = [(-80.0, 109.0), (0.0, 106.0), (170.0, 100.0), (700.0, 71.0), (1190.0, 42.0), (1330.0, 39.5), (1560.0, 34.0), (1684.0, 31.0)];

/// The Treasury: middle of the front at the ground, and the way it faces.
const KHAZNEH: (f32, f32) = (-286.5, 127.5);
const FRONT: (f32, f32) = (0.937, -0.349);
const BASE: f32 = 41.3;

pub const COURSE: &[(f32, f32, f32, u8)] = &include!("petra_course.in");

/// Tombs cut into cliffs: place, facing, width, height, storeys, doors.
struct Tomb {
    x: f32,
    z: f32,
    to: (f32, f32),
    w: f32,
    h: f32,
    kind: u8,
}

const fn tomb(x: f32, z: f32, to: (f32, f32), w: f32, h: f32, kind: u8) -> Tomb {
    Tomb { x, z, to, w, h, kind }
}

const TOMBS: [Tomb; 13] = [
    // the Royal Tombs: Urn, Silk, Corinthian, Palace
    tomb(-516.0, -474.0, (-0.99, 0.10), 17.0, 25.0, 1),
    tomb(-513.0, -524.0, (-0.98, -0.18), 11.0, 19.0, 2),
    tomb(-492.0, -578.0, (-0.90, -0.43), 27.0, 26.0, 3),
    tomb(-458.0, -634.0, (-0.88, -0.48), 48.0, 40.0, 4),
    tomb(-376.0, -792.0, (-0.80, -0.60), 13.0, 18.0, 1),
    // the Street of Facades and its neighbours
    tomb(-545.0, -124.0, (-0.99, 0.05), 11.0, 15.0, 0),
    tomb(-550.0, -146.0, (-0.98, 0.12), 9.0, 12.0, 0),
    tomb(-556.0, -168.0, (-0.97, 0.20), 12.0, 16.0, 0),
    tomb(-562.0, -191.0, (-0.97, 0.20), 9.0, 13.0, 0),
    tomb(-567.0, -213.0, (-0.97, 0.20), 10.0, 14.0, 0),
    tomb(-576.0, -239.0, (-0.97, 0.20), 9.0, 12.0, 0),
    tomb(-581.0, -261.0, (-0.98, 0.15), 11.0, 15.0, 0),
    tomb(-585.0, -285.0, (-0.99, 0.10), 9.0, 12.0, 0),
];

/// Theatre: middle of the orchestra, the way the audience looks.
const STAGE: (Vec2, Vec2) = (vec2(-714.0, -166.0), vec2(0.87, -0.49));
const ROWS: usize = 30;

/// A front: its foot in the middle, to the right as one looks at it, outward.
#[derive(Clone, Copy)]
struct Face {
    o: Vec3,
    t: Vec3,
    n: Vec3,
}

impl Face {
    fn new(x: f32, y: f32, z: f32, to: (f32, f32)) -> Face {
        let n = Vec3::new(to.0, 0.0, to.1).normalize();
        Face { o: Vec3::new(x, y, z), t: Vec3::new(n.z, 0.0, -n.x), n }
    }
    fn at(&self, a: f32, y: f32, k: f32) -> Vec3 {
        self.o + self.t * a + Vec3::Y * y + self.n * k
    }
    fn local(&self, p: Vec3) -> Vec3 {
        let d = p - self.o;
        Vec3::new(d.dot(self.t), d.y, d.dot(self.n))
    }
    fn slab(&self, b: &mut Build, a: (f32, f32), y: (f32, f32), k: (f32, f32)) {
        self.shaded(b, a, y, k, 0.0);
    }
    /// Block that lies in the shade of what stands before it.
    fn shaded(&self, b: &mut Build, a: (f32, f32), y: (f32, f32), k: (f32, f32), shade: f32) {
        b.block(self.at((a.0 + a.1) * 0.5, y.0, (k.0 + k.1) * 0.5), self.t * ((a.1 - a.0) * 0.5), self.n * ((k.1 - k.0) * 0.5), y.1 - y.0, Mat::Carved, Some(vec2(0.0, shade)));
    }
    /// Three mouldings, each further out.
    fn cornice(&self, b: &mut Build, a: (f32, f32), y: f32, h: f32, k: (f32, f32)) {
        for i in 0..3 {
            let e = 0.16 * (i as f32 + 1.0) * h.max(0.8);
            self.slab(b, (a.0 - e, a.1 + e), (y + h * i as f32 / 3.0, y + h * (i as f32 + 1.0) / 3.0), (k.0, k.1 + e));
        }
    }
    /// A flat shape pulled from `k.0` out to `k.1`; its corners run
    /// anticlockwise as one looks at the front.
    fn prism(&self, b: &mut Build, c: &[(f32, f32)], k: (f32, f32)) {
        let uv = [Vec2::ZERO; 4];
        let f = |i: usize, k: f32| self.at(c[i % c.len()].0, c[i % c.len()].1, k);
        for i in 1..c.len() - 1 {
            b.tri([f(0, k.1), f(i, k.1), f(i + 1, k.1)], [Vec2::ZERO; 3], Mat::Carved);
        }
        for i in 0..c.len() {
            b.quad([f(i, k.1), f(i, k.0), f(i + 1, k.0), f(i + 1, k.1)], uv, Mat::Carved);
        }
    }
    fn column(&self, b: &mut Build, a: f32, k: f32, y: (f32, f32), r: f32) {
        let h = y.1 - y.0;
        let cap = (r * 2.3).min(h * 0.2);
        self.slab(b, (a - r * 1.35, a + r * 1.35), (y.0, y.0 + r * 0.4), (k - r * 1.35, k + r * 1.35));
        let rings = [(r * 0.4, r * 1.28), (r * 0.7, r * 1.30), (r * 0.9, r * 1.02), (h * 0.5, r * 0.98), (h - cap, r * 0.86), (h - cap * 0.92, r * 1.02), (h - cap * 0.5, r * 1.06), (h - cap * 0.18, r * 1.42)];
        b.round(self.at(a, y.0, k), &rings, 14, Mat::Carved, Vec2::ZERO);
        self.slab(b, (a - r * 1.45, a + r * 1.45), (y.1 - cap * 0.18, y.1), (k - r * 1.45, k + r * 1.45));
    }
    /// Raking cornices over a triangle.
    fn gable(&self, b: &mut Build, a: (f32, f32), y: f32, h: f32, k: (f32, f32)) {
        let m = (a.0 + a.1) * 0.5;
        self.prism(b, &[(a.0, y), (a.1, y), (m, y + h)], (k.0, k.1 - 0.35));
        let s = 0.55;
        self.prism(b, &[(a.0 - 0.5, y), (a.0 + 1.0, y), (m, y + h - s), (m, y + h)], (k.0, k.1 + 0.25));
        self.prism(b, &[(a.1 - 1.0, y), (a.1 + 0.5, y), (m, y + h), (m, y + h - s)], (k.0, k.1 + 0.25));
    }
}

struct Canyon {
    paint: Paint,
    /// the land as it was before the water cut into it
    whole: Relief,
    /// every 2 m: offset from the middle of the Siq (left < 0), and how far
    /// along it one is; far away a large offset
    near: Vec<[f32; 2]>,
    n: usize,
    temple: Face,
    /// the other fronts with half their width and their height
    fronts: Vec<(Face, f32, f32)>,
}

const HALF: f32 = 992.0;
const REACH: f32 = 44.0;
const NONE: f32 = 1e4;

fn floor_at(s: f32) -> f32 {
    let k = FLOOR.partition_point(|v| v.0 < s).clamp(1, FLOOR.len() - 1);
    let (a, b) = (FLOOR[k - 1], FLOOR[k]);
    mix(a.1, b.1, ((s - a.0) / (b.0 - a.0)).clamp(0.0, 1.0))
}

/// Half the width of the canyon's floor.
fn width(s: f32) -> f32 {
    let w = 4.7 + 1.5 * noise2(s * 0.021, 0.0, 1.0) + 0.9 * noise2(s * 0.063, 0.0, 2.0);
    // open country before the Siq, a wide street after the Treasury
    let open = 15.0 * smooth(150.0, 95.0, s);
    let outer = 3.0 * smooth(1215.0, 1260.0, s) + 6.0 * smooth(1330.0, 1450.0, s) + 12.0 * smooth(1470.0, 1580.0, s);
    w.max(3.7) + open + outer
}

/// Wind and water leave rounded ribs, hollows and thin beds.
fn worn(p: Vec3) -> f32 {
    let y = p.y + 3.0 * noise3(p * vec3(0.02, 0.0, 0.02));
    noise3(p * vec3(0.055, 0.075, 0.055)) * 1.9 + noise3(p * vec3(0.15, 0.24, 0.15) + 5.0) * 0.8 + noise3(vec3(1.5, y * 0.42, 6.5) + p * vec3(0.03, 0.0, 0.03)) * 0.45
}

impl Canyon {
    fn siq(&self, x: f32, z: f32) -> (f32, f32) {
        let u = ((x + HALF) * 0.5).clamp(0.0, self.n as f32 - 1.001);
        let v = ((z + HALF) * 0.5).clamp(0.0, self.n as f32 - 1.001);
        let (i, j) = (u as usize, v as usize);
        let (fu, fv) = (u - i as f32, v - j as f32);
        let g = [self.near[j * self.n + i], self.near[j * self.n + i + 1], self.near[(j + 1) * self.n + i], self.near[(j + 1) * self.n + i + 1]];
        if g.iter().any(|g| g[0].abs() > REACH) {
            return (NONE, 0.0);
        }
        let f = |k: usize| mix(mix(g[0][k], g[1][k], fu), mix(g[2][k], g[3][k], fu), fv);
        (f(0), f(1))
    }

    /// > 0 outside the open space around the Treasury
    fn plaza(&self, p: Vec3, w: f32) -> f32 {
        let q = self.temple.local(p);
        if q.x.abs() > 60.0 || q.z < -40.0 || q.z > 60.0 {
            return f32::MAX;
        }
        // the square before it, a little wider higher up
        let d = vec2((q.x.abs() - 22.0).max(0.0), (q.z - 11.0).abs().max(6.0) - 6.0);
        let yard = (d.length() - 8.0 - 0.06 * q.y.max(0.0)) - w * 0.8;
        // the niche it was cut into, with a roof of rock
        let niche = (q.x.abs() - 13.6).max(-5.6 - q.z).max(q.z - 12.0).max(q.y - 41.0 - 0.25 * w);
        let hall = (q.x.abs() - 6.2).max(-18.5 - q.z).max(q.z + 5.0).max(q.y - 11.5);
        let foot = if q.z < -5.6 { 0.9 } else { 0.0 };
        yard.min(niche).min(hall).max(foot - q.y)
    }
}

impl Shape for Canyon {
    fn solid(&self, _: &Relief, p: Vec3) -> f32 {
        let w = worn(p);
        let mut f = displaced(&self.whole, p, w - 0.3);
        let (e, s) = self.siq(p.x, p.z);
        if e.abs() < REACH {
            let up = p.y - floor_at(s);
            // the walls lean over the path, now this way, now that
            let k = smooth(3.0, 22.0, up);
            let lean = k * (4.2 * noise2(s * 0.017, up * 0.030, 4.0) + 1.6 * noise2(s * 0.05, up * 0.07, 6.0));
            let wide = width(s) + 0.035 * up.max(0.0) + w * (0.25 + 0.75 * smooth(1.0, 7.0, up));
            f = f.min(((e - lean).abs() - wide).max(-up + 0.12 * w * smooth(1.5, 3.5, e.abs())));
        }
        for (t, w2, h) in &self.fronts {
            let d = p - t.o;
            if d.x.abs().max(d.z.abs()) < w2 + 22.0 {
                // each front stands back in a recess of its own
                let q = t.local(p);
                f = f.min((q.x.abs() - w2 - 0.5).max(q.y - h - 0.7).max(-2.9 - q.z).max(q.z - 14.0).max(0.02 - q.y));
            }
        }
        f.min(self.plaza(p, w))
    }

    fn wants_rock(&self, lo: Vec2, hi: Vec2) -> bool {
        let mut any = false;
        for j in 0..=4 {
            for i in 0..=4 {
                let q = lo + (hi - lo) * vec2(i as f32, j as f32) / 4.0;
                let (e, s) = self.siq(q.x, q.y);
                any |= e.abs() < width(s) + 9.0 && (90.0..1520.0).contains(&s);
            }
        }
        let c = vec2(KHAZNEH.0, KHAZNEH.1);
        any || c.distance(c.clamp(lo, hi)) < 34.0
    }

    fn detailed(&self, lo: Vec2, hi: Vec2) -> bool {
        let q = (lo + hi) * 0.5;
        let (e, s) = self.siq(q.x, q.y);
        e.abs() < REACH && s > 90.0 || TOMBS.iter().any(|t| q.distance(vec2(t.x, t.z)) < t.w * 0.5 + 30.0) || q.distance(STAGE.0) < 62.0
    }

    fn deepest(&self, lo: Vec2, hi: Vec2) -> f32 {
        // walls lean over ground that is still high in the relief
        let mut low = f32::MAX;
        for k in 0..25 {
            let q = lo + (hi - lo) * vec2((k % 5) as f32, (k / 5) as f32) / 4.0;
            let (e, s) = self.siq(q.x, q.y);
            if e.abs() < REACH {
                low = low.min(floor_at(s) - 1.5);
            }
        }
        let c = vec2(KHAZNEH.0, KHAZNEH.1);
        if c.distance(c.clamp(lo, hi)) < 40.0 { low.min(BASE - 2.0) } else { low }
    }

    fn highest(&self, lo: Vec2, hi: Vec2) -> f32 {
        (0..81).map(|k| lo + (hi - lo) * vec2((k % 9) as f32, (k / 9) as f32) / 8.0).map(|q| self.whole.at(q.x, q.y)).fold(f32::MIN, f32::max) + 2.0
    }

    fn paint(&self, _: &Relief, x: f32, z: f32) -> [f32; 2] {
        if x.abs().max(z.abs()) > HALF { [0.12, 0.25] } else { self.paint.at(x, z) }
    }

    fn green(&self, x: f32, z: f32) -> f32 {
        let c = self.paint.at(x, z);
        if self.siq(x, z).0.abs() < 16.0 { 0.0 } else { smooth(0.15, 0.6, c[0]) }
    }
}

pub fn plan() -> Plan {
    let coarse = Relief::load(PETRA);
    let j = read_json(PETRA);
    let mut path = pairs(&j["siq"]);
    if path.len() < 2 {
        path = vec![vec2(632.0, 132.0), vec2(-656.0, -124.0)];
    }
    let siq = Track::new(path.clone());
    let n = HALF as usize + 1;
    let temple = Face::new(KHAZNEH.0, BASE, KHAZNEH.1, FRONT);

    // ---- where the Siq runs ----
    let mut near = vec![[NONE, 0.0]; n * n];
    let mut line = vec![siq.raw(-80.0)];
    line.extend(&siq.p);
    let mut s0 = -80.0;
    for w in line.windows(2) {
        let (a, d) = (w[0], w[1] - w[0]);
        let len = d.length();
        let g = |v: f32| ((v + HALF) * 0.5).clamp(0.0, n as f32 - 1.0) as usize;
        let (lo, hi) = (w[0].min(w[1]) - REACH, w[0].max(w[1]) + REACH);
        for zi in g(lo.y)..=g(hi.y) {
            for xi in g(lo.x)..=g(hi.x) {
                let q = vec2(xi as f32, zi as f32) * 2.0 - HALF - a;
                let t = (q.dot(d) / (len * len)).clamp(0.0, 1.0);
                let e = (q - d * t).length();
                let c = &mut near[zi * n + xi];
                if e < REACH && e < c[0].abs() {
                    *c = [if d.perp_dot(q) < 0.0 { -e } else { e }, s0 + t * len];
                }
            }
        }
        s0 += len;
    }

    // ---- the land, from heights every 20 m ----
    // the satellite blurs a canyon this narrow; its rim is what stands around
    let mut rim = coarse.clone();
    for zi in 0..coarse.d {
        for xi in 0..coarse.w {
            let q = vec2(coarse.x0 + xi as f32 * coarse.cell, coarse.z0 + zi as f32 * coarse.cell);
            let (d, s) = along(&siq.p, q);
            if d < 70.0 && s > 150.0 {
                let mut top = f32::MIN;
                for b in zi.saturating_sub(2)..(zi + 3).min(coarse.d) {
                    for a in xi.saturating_sub(2)..(xi + 3).min(coarse.w) {
                        top = top.max(coarse.h[b * coarse.w + a]);
                    }
                }
                let k = smooth(70.0, 35.0, d) * smooth(150.0, 200.0, s) * smooth(1500.0, 1400.0, s);
                let h = &mut rim.h[zi * coarse.w + xi];
                *h = mix(*h, top, k);
            }
        }
    }
    let billow = |x: f32, z: f32, k: f32, s: f32| 1.0 - noise2(x * k, z * k, s).abs() * 2.0;
    let land = |x: f32, z: f32| {
        let h = rim.cubic(x, z);
        let slope = (rim.cubic(x + 9.0, z) - rim.cubic(x - 9.0, z)).hypot(rim.cubic(x, z + 9.0) - rim.cubic(x, z - 9.0)) / 18.0;
        // sand lies flat, sandstone stands in domes and steps
        let rock = smooth(0.16, 0.42, slope + 0.25 * smooth(85.0, 130.0, h) + 0.10 * noise2(x * 0.012, z * 0.012, 7.0));
        let domes = 7.5 * billow(x + 14.0 * noise2(x * 0.013, z * 0.013, 8.0), z, 0.0135, 1.0) + 4.0 * billow(x, z, 0.036, 2.0) + 1.3 * billow(x, z, 0.09, 3.0);
        // gullies along the joints of the rock
        let joint = noise2((x * 0.8 + z * 0.6) * 0.021, (z * 0.8 - x * 0.6) * 0.0065, 5.0).abs();
        let gully = 11.0 * smooth(0.13, 0.0, joint);
        let t = h + rock * (domes - gully);
        let step = 21.0;
        let v = (t + 7.0 * noise2(x * 0.008, z * 0.008, 9.0)) / step;
        let stair = (v.floor() + smooth(0.32, 0.78, v.fract()) - v) * step;
        t + stair * rock * 0.72 * smooth(0.25, 0.6, slope) + 0.35 * noise2(x * 0.05, z * 0.05, 3.0)
    };
    let rows: Vec<usize> = (0..n).collect();
    let mut whole = Relief {
        w: n,
        d: n,
        x0: -HALF,
        z0: -HALF,
        cell: 2.0,
        h: spread(&rows, |&zi| (0..n).map(|xi| land(xi as f32 * 2.0 - HALF, zi as f32 * 2.0 - HALF)).collect::<Vec<f32>>()).concat(),
        near: None,
    };
    // the approach and the street after the canyon are level across
    for (c, h) in near.iter().zip(whole.h.iter_mut()) {
        let k = smooth(170.0, 110.0, c[1]).max(smooth(1450.0, 1560.0, c[1]));
        if c[0].abs() < REACH && k > 0.0 {
            let w = width(c[1]);
            *h = mix(*h, floor_at(c[1]) + 0.55 * (c[0].abs() - w).max(0.0), k * smooth(REACH, w, c[0].abs()));
        }
    }

    // ---- terraces for the tombs, the bowl of the theatre ----
    let mut fronts = Vec::new();
    for t in &TOMBS {
        let f = Face::new(t.x, 0.0, t.z, t.to);
        let p = f.at(0.0, 0.0, 17.0);
        fronts.push(Face { o: Vec3::new(t.x, whole.at(p.x, p.z), t.z), ..f });
    }
    for (t, f) in TOMBS.iter().zip(&fronts) {
        shape_box(&mut whole, vec2(t.x, t.z), t.w + 34.0, |p, h| {
            let q = f.local(p);
            let side = smooth(t.w * 0.5 + 12.0, t.w * 0.5 + 1.0, q.x.abs());
            let fore = smooth(26.0, 14.0, q.z) * side;
            if q.z > -1.0 {
                mix(h, f.o.y, fore)
            } else {
                // the cliff behind stands higher than the front
                h.max(mix(h, f.o.y + t.h + 4.0 + 0.4 * (-q.z).min(12.0), side * smooth(-34.0, -20.0, q.z)))
            }
        });
    }
    let (mid, look) = STAGE;
    let pit = 32.5;
    shape_box(&mut whole, mid, 70.0, |p, h| {
        let q = vec2(p.x, p.z) - mid;
        let (r, front) = (q.length(), q.dot(look));
        if front > 0.0 {
            return mix(h, pit, smooth(38.0, 26.0, r));
        }
        let top = 11.0 + ROWS as f32;
        if r < top + 1.5 { pit + ((r - 11.0).max(0.0)) * 0.62 - 0.7 } else { h.max(mix(h, pit + 27.0, smooth(top + 22.0, top + 8.0, r))) }
    });

    // now the canyon, for everything that only asks for heights
    let mut relief = whole.clone();
    for (k, (c, h)) in near.iter().zip(relief.h.iter_mut()).enumerate() {
        if c[0].abs() < width(c[1]) + 0.8 {
            *h = h.min(floor_at(c[1]));
        }
        let p = Vec3::new((k % n) as f32 * 2.0 - HALF, BASE + 30.0, (k / n) as f32 * 2.0 - HALF);
        let q = temple.local(p);
        let d = vec2((q.x.abs() - 22.0).max(0.0), (q.z - 11.0).abs().max(6.0) - 6.0);
        if d.length() < 9.0 {
            *h = h.min(BASE);
        }
    }

    // ---- sand, tracks, a little scrub ----
    let mut paint = Paint::new(HALF, |x, z| {
        let g = (relief.at(x + 3.0, z) - relief.at(x - 3.0, z)).hypot(relief.at(x, z + 3.0) - relief.at(x, z - 3.0)) / 6.0;
        let flat = smooth(0.42, 0.18, g);
        let low = smooth(110.0, 60.0, relief.at(x, z)) + 0.4 * smooth(0.0, 0.6, noise2(x * 0.02, z * 0.02, 4.0));
        [0.65 * smooth(0.0, 0.55, noise2(x * 0.03, z * 0.03, 6.0)) * flat, (flat * low).min(1.0)]
    });
    paint.line(&line, 26.0, |d, c| if d < 24.0 { *c = [0, 255] });
    for r in list(&j["roads"]).iter().map(floats).filter(|r| r.len() > 4) {
        let l: Vec<Vec2> = r[1..].chunks_exact(2).map(|c| vec2(c[0], c[1])).collect();
        paint.line(&l, r[0] * 0.5 + 1.5, |_, c| *c = [0, 255]);
    }

    let mut b = Build::default();
    treasury(&mut b, &temple);
    for (t, f) in TOMBS.iter().zip(&fronts) {
        facade(&mut b, f, t);
    }
    seats(&mut b, pit);
    // paper lanterns along the path, lit at night
    for k in 0..80 {
        let s = 160.0 + k as f32 * 13.0;
        let (p, d) = siq.at(s);
        let q = p + vec2(-d.y, d.x) * (width(s) - 1.0) * if k % 2 == 0 { 1.0 } else { -1.0 };
        b.block(Vec3::new(q.x, floor_at(s) - 0.1, q.y), Vec3::X * 0.14, Vec3::Z * 0.14, 0.5, Mat::Paint, Some(vec2(pack([0.85, 0.78, 0.62]), 2.0)));
        let k = b.t.len() - 12;
        b.ghost.extend(b.t.drain(k..).collect::<Vec<_>>());
    }

    // ---- junipers, oleanders and boulders ----
    let start = siq.at(14.0);
    let pad = (start.0, siq.raw(95.0) - start.0);
    let mut trees = Vec::new();
    let mut woods = Vec::new();
    for k in 0..2600 {
        let q = vec2(hash3(k, 1, 0), hash3(k, 2, 0)) * 2.0 * (HALF - 12.0) - (HALF - 12.0);
        let y = whole.at(q.x, q.y);
        let g = (whole.at(q.x + 2.0, q.y) - whole.at(q.x - 2.0, q.y)).hypot(whole.at(q.x, q.y + 2.0) - whole.at(q.x, q.y - 2.0)) / 4.0;
        let (d, s) = along(&line, q);
        if g > 0.45 || d < width(s - 80.0) + 8.0 && s > 230.0 || d < 15.0 || q.distance(mid) < 62.0 || q.distance(vec2(KHAZNEH.0, KHAZNEH.1)) < 50.0 {
            continue;
        }
        if TOMBS.iter().any(|t| q.distance(vec2(t.x, t.z)) < t.w * 0.5 + 26.0) {
            continue;
        }
        let size = hash3(k, 3, 0);
        let (sp, r) = if hash3(k, 4, 0) < 0.55 { (Species::Boulder, 0.7 + 1.6 * size * size) } else { (Species::Broadleaf, 0.7 + 0.7 * size) };
        let p = Vec3::new(q.x, y - 0.15, q.y);
        let h = r * sp.height_k();
        if !off_course(COURSE, pad, p, r, h) {
            continue;
        }
        if trees.len() < 620 { trees.push((p, r, sp)) } else if sp != Species::Boulder { woods.push((p, r, h, sp)) }
    }

    Plan {
        relief,
        far: Relief::load("Petra_far"),
        half: HALF,
        shape: Box::new(Canyon { paint, whole, near, n, temple, fronts: fronts.iter().zip(&TOMBS).map(|(f, t)| (*f, t.w * 0.5, t.h)).collect() }),
        voxel: 4.0 / 3.0,
        steep: 2.0,
        build: b,
        caves: Vec::new(),
        trees,
        woods,
        sights: vec![(Vec3::new(KHAZNEH.0, 60.0, KHAZNEH.1), 60.0)],
        water: Vec::new(),
        stream: Vec::new(),
        stream_w: 0.0,
        pad,
        map: Vec::new(),
        roofs: None,
    }
}

fn shape_box(r: &mut Relief, c: Vec2, reach: f32, f: impl Fn(Vec3, f32) -> f32) {
    let g = |v: f32| (((v + HALF) / r.cell).max(0.0) as usize).min(r.w - 1);
    let (x0, x1, z0, z1) = (g(c.x - reach), g(c.x + reach), g(c.y - reach), g(c.y + reach));
    for zi in z0..=z1 {
        for xi in x0..=x1 {
            let h = &mut r.h[zi * r.w + xi];
            *h = f(Vec3::new(xi as f32 * r.cell - HALF, 0.0, zi as f32 * r.cell - HALF), *h);
        }
    }
}

/// The Treasury, 25 m wide and 39 m high.
fn treasury(b: &mut Build, f: &Face) {
    // steps, and the two walled bays beside the porch
    f.slab(b, (-13.2, 13.2), (-1.0, 0.45), (-5.8, 1.6));
    f.slab(b, (-12.9, 12.9), (0.45, 0.9), (-5.8, 1.1));
    for s in [-1.0f32, 1.0] {
        let bay = |a: f32, b: f32| if s > 0.0 { (a, b) } else { (-b, -a) };
        f.shaded(b, bay(6.9, 13.6), (0.9, 12.6), (-5.8, -0.9), 0.6);
        // a rider in relief, weathered to a shape
        f.slab(b, bay(8.0, 10.4), (2.2, 2.9), (-0.9, -0.45));
        f.slab(b, bay(8.7, 9.8), (2.9, 5.4), (-0.9, -0.62));
        f.slab(b, bay(8.0, 10.5), (3.4, 4.4), (-0.9, -0.66));
        // the back of the porch with its doorway to the hall
        f.shaded(b, bay(2.0, 7.0), (0.9, 12.6), (-6.6, -5.0), 1.0);
        f.slab(b, bay(2.0, 2.6), (0.9, 9.6), (-5.0, -4.7));
    }
    f.slab(b, (-2.0, 2.0), (8.6, 12.6), (-6.6, -5.0));
    f.cornice(b, (-2.6, 2.6), 8.9, 0.7, (-5.0, -4.7));
    for a in [-11.4f32, -7.0, -2.95, 2.95, 7.0, 11.4] {
        f.column(b, a, -0.05, (0.9, 12.6), 0.72);
    }
    // ceiling of the porch, beam, cornice, gable over the middle four
    f.slab(b, (-13.6, 13.6), (12.6, 13.6), (-6.6, 0.75));
    f.cornice(b, (-12.6, 12.6), 13.6, 0.75, (-6.6, 0.75));
    f.gable(b, (-7.6, 7.6), 14.35, 2.9, (-6.0, 1.0));
    f.slab(b, (-12.9, 12.9), (14.35, 17.6), (-6.6, 0.0));
    f.cornice(b, (-12.6, 12.6), 17.6, 0.8, (-6.6, 0.15));
    // upper storey: two kiosks and the round one between them
    f.shaded(b, (-13.6, 13.6), (18.4, 33.0), (-6.6, -4.0), 1.0);
    for s in [-1.0f32, 1.0] {
        let bay = |a: f32, b: f32| if s > 0.0 { (a, b) } else { (-b, -a) };
        f.shaded(b, bay(6.7, 12.3), (18.4, 28.6), (-5.0, -1.4), 0.6);
        f.slab(b, bay(8.4, 10.6), (19.4, 20.6), (-1.4, -0.7));
        f.slab(b, bay(9.0, 10.0), (20.6, 24.2), (-1.4, -0.9));
        f.slab(b, bay(8.4, 10.6), (22.2, 23.0), (-1.4, -1.0));
        for a in [7.3f32, 11.7] {
            f.column(b, s * a, -0.9, (18.4, 28.0), 0.58);
        }
        f.slab(b, bay(6.6, 12.4), (28.0, 29.6), (-5.0, -0.25));
        f.cornice(b, bay(6.8, 12.2), 29.6, 0.7, (-5.0, -0.3));
        // half a gable each, rising to the middle
        let c = if s > 0.0 { [(6.4, 30.3), (12.9, 30.3), (7.6, 34.2), (6.4, 34.2)] } else { [(-12.9, 30.3), (-6.4, 30.3), (-6.4, 34.2), (-7.6, 34.2)] };
        f.prism(b, &c, (-5.6, -0.1));
        let e = if s > 0.0 { [(12.0, 30.2), (13.2, 30.2), (7.6, 34.6), (7.6, 33.9)] } else { [(-13.2, 30.2), (-12.0, 30.2), (-7.6, 33.9), (-7.6, 34.6)] };
        f.prism(b, &e, (-5.6, 0.35));
        // the blocks the rock was left standing on
        f.slab(b, bay(6.6, 8.6), (34.2, 41.8), (-6.0, -1.2));
        // pilasters in the recesses
        f.slab(b, bay(4.6, 5.4), (18.4, 28.0), (-4.0, -3.5));
    }
    f.cornice(b, (-6.6, 6.6), 28.4, 1.0, (-5.0, -3.9));
    // the tholos
    let k = -1.9;
    let ring = |b: &mut Build, y: f32, r: &[(f32, f32)]| b.round(f.at(0.0, y, k), r, 28, Mat::Carved, Vec2::ZERO);
    ring(b, 18.4, &[(0.0, 3.5), (0.9, 3.5), (1.0, 3.3)]);
    b.round(f.at(0.0, 19.3, k), &[(0.0, 2.3), (8.8, 2.3)], 28, Mat::Carved, vec2(0.0, 0.7));
    for i in 0..6 {
        let (s, c) = ((i as f32 - 2.5) * 0.62).sin_cos();
        f.column(b, s * 2.9, k + c * 2.9, (19.3, 28.0), 0.46);
    }
    // a goddess in the middle
    f.slab(b, (-0.8, 0.8), (19.3, 20.4), (k + 2.0, k + 2.9));
    b.round(f.at(0.0, 20.4, k + 2.45), &[(0.0, 0.55), (1.6, 0.42), (2.9, 0.52), (3.3, 0.25), (3.9, 0.30), (4.2, 0.1)], 10, Mat::Carved, Vec2::ZERO);
    ring(b, 28.0, &[(0.0, 3.4), (1.1, 3.4), (1.15, 3.7), (1.6, 3.8), (1.65, 4.1), (2.1, 4.15)]);
    ring(b, 30.1, &[(0.0, 4.0), (1.4, 2.9), (2.7, 1.7), (3.6, 0.75), (3.9, 0.7)]);
    // the urn
    ring(b, 34.0, &[(0.0, 0.95), (0.5, 0.95), (0.6, 0.5), (1.0, 0.55), (1.9, 1.45), (2.9, 1.65), (3.6, 1.15), (3.9, 0.7), (4.4, 0.95), (4.7, 0.3), (5.0, 0.1)]);
    // lamps of the evening are lit inside
}

/// The other fronts, from plain ones with steps on top to the palace.
fn facade(b: &mut Build, f: &Face, t: &Tomb) {
    let (w, h) = (t.w * 0.5, t.h);
    let back = -4.0;
    let deep = 0.75;
    // a wall with one or more dark doorways
    let doors: &[f32] = if t.kind == 4 { &[-0.72, -0.25, 0.25, 0.72] } else if t.kind == 3 { &[-0.6, 0.0, 0.55] } else { &[0.0] };
    let dw = if t.kind == 0 { 1.0 } else { 1.5 };
    let dh = (h * 0.24).clamp(3.0, 7.0);
    let mut a = -w;
    for d in doors {
        f.shaded(b, (a, d * w - dw), (-2.0, dh), (back, 0.0), deep);
        f.slab(b, (d * w - dw, d * w + dw), (-2.0, 0.15), (back, 0.3));
        // the dark room behind
        b.block(f.at(d * w, 0.0, -2.6), f.t * dw, f.n * 0.2, dh, Mat::Paint, Some(vec2(pack([0.10, 0.06, 0.05]), 0.0)));
        for s in [-1.0f32, 1.0] {
            f.slab(b, (d * w + s * (dw + 0.35) - 0.35, d * w + s * (dw + 0.35) + 0.35), (0.0, dh + 0.3), (0.0, 0.3));
        }
        f.cornice(b, (d * w - dw - 0.6, d * w + dw + 0.6), dh + 0.3, 0.5, (0.0, 0.3));
        if t.kind == 4 {
            f.gable(b, (d * w - dw - 0.8, d * w + dw + 0.8), dh + 0.8, 1.6, (0.0, 0.4));
        }
        a = d * w + dw;
    }
    f.shaded(b, (a, w), (-2.0, dh), (back, 0.0), deep);
    f.shaded(b, (-w, w), (dh, h * 0.98), (back, 0.0), deep);
    match t.kind {
        0 => {
            // two bands and the stairs of the crow-steps
            for a in [-w + 0.6, w - 0.6] {
                f.slab(b, (a - 0.6, a + 0.6), (0.0, h * 0.60), (0.0, 0.35));
            }
            f.cornice(b, (-w, w), h * 0.60, 0.7, (0.0, 0.35));
            f.cornice(b, (-w, w), h * 0.74, 0.8, (0.0, 0.35));
            for s in [-1.0f32, 1.0] {
                for k in 0..4 {
                    let (i, o) = (w * (0.06 + 0.17 * k as f32), w * 0.98);
                    let y = h * 0.80 + k as f32 * h * 0.045;
                    f.slab(b, if s > 0.0 { (i, o) } else { (-o, -i) }, (y, y + h * 0.045), (-0.5, 0.35));
                }
            }
        }
        1 | 2 => {
            let n = 4;
            for i in 0..n {
                let a = (i as f32 / (n - 1) as f32 * 2.0 - 1.0) * (w - 1.0);
                f.column(b, a, 0.35, (0.0, h * 0.62), 0.62);
            }
            f.slab(b, (-w, w), (h * 0.62, h * 0.67), (0.0, 1.0));
            f.cornice(b, (-w, w), h * 0.67, 0.8, (0.0, 0.9));
            f.slab(b, (-w * 0.94, w * 0.94), (h * 0.67, h * 0.80), (0.0, 0.5));
            f.gable(b, (-w * 0.94, w * 0.94), h * 0.80, h * 0.13, (-0.5, 0.9));
            b.round(f.at(0.0, h * 0.925, 0.1), &[(0.0, 0.5), (0.4, 0.3), (1.0, 0.8), (1.5, 0.75), (1.9, 0.3)], 12, Mat::Carved, Vec2::ZERO);
            if t.kind == 1 {
                // the terrace on vaults before it
                for s in [-1.0f32, 1.0] {
                    for i in 0..5 {
                        f.column(b, s * (w + 1.4), 2.4 + i as f32 * 2.8, (-1.0, 5.0), 0.42);
                    }
                    f.slab(b, if s > 0.0 { (w + 0.7, w + 2.1) } else { (-w - 2.1, -w - 0.7) }, (5.0, 5.8), (0.0, 14.4));
                }
            }
        }
        3 => {
            for i in 0..8 {
                f.column(b, (i as f32 / 7.0 * 2.0 - 1.0) * (w - 1.0), 0.3, (0.0, h * 0.42), 0.7);
            }
            f.cornice(b, (-w, w), h * 0.42, 1.2, (0.0, 0.8));
            f.gable(b, (-w * 0.5, w * 0.5), h * 0.42 + 1.2, 2.4, (0.0, 0.8));
            for s in [-1.0f32, 1.0] {
                for a in [0.42f32, 0.88] {
                    f.column(b, s * w * a, 0.2, (h * 0.58, h * 0.84), 0.5);
                }
                let e = if s > 0.0 { (w * 0.38, w * 0.94) } else { (-w * 0.94, -w * 0.38) };
                f.cornice(b, e, h * 0.84, 0.9, (0.0, 0.6));
                f.gable(b, e, h * 0.84 + 0.9, 2.2, (-0.5, 0.6));
            }
            b.round(f.at(0.0, h * 0.56, -0.6), &[(0.0, 2.4), (h * 0.28, 2.4), (h * 0.28 + 0.1, 3.0), (h * 0.31, 3.0), (h * 0.40, 0.8), (h * 0.44, 0.9), (h * 0.46, 0.2)], 24, Mat::Carved, Vec2::ZERO);
            f.cornice(b, (-w, w), h * 0.55, 0.6, (0.0, 0.5));
        }
        _ => {
            for i in 0..12 {
                let a = [-0.98, -0.88, -0.56, -0.46, -0.42, -0.08, 0.08, 0.42, 0.46, 0.56, 0.88, 0.98][i] * w;
                f.column(b, a, 0.3, (0.0, h * 0.34), 0.75);
            }
            f.cornice(b, (-w, w), h * 0.34, 1.6, (0.0, 0.8));
            for (y, dy) in [(0.41f32, 0.20f32), (0.66, 0.15)] {
                for i in 0..18 {
                    f.column(b, (i as f32 / 17.0 * 2.0 - 1.0) * (w - 0.9), 0.15, (h * y, h * (y + dy)), 0.5);
                }
                f.cornice(b, (-w, w), h * (y + dy), 1.3, (0.0, 0.6));
            }
            f.slab(b, (-w * 0.55, w), (h * 0.86, h * 0.97), (0.0, 0.3));
        }
    }
}

/// Rows of the theatre, cut in the rock.
fn seats(b: &mut Build, pit: f32) {
    let (mid, look) = STAGE;
    let turn = (-look).to_angle();
    let seg = 26;
    let p = |r: f32, i: usize, y: f32| {
        let d = Vec2::from_angle(turn + (0.5 - i as f32 / seg as f32) * 3.0) * r + mid;
        Vec3::new(d.x, y, d.y)
    };
    for k in 0..ROWS {
        let (r0, r1) = (11.0 + k as f32, 12.0 + k as f32);
        // two walks split the rows in three
        let y0 = pit + k as f32 * 0.62;
        for i in 0..seg {
            // stairs between the blocks
            let cut = if i % 5 == 3 { 0.31 } else { 0.0 };
            let y1 = y0 + 0.62 - cut;
            b.quad([p(r0, i + 1, y0 - 0.4), p(r0, i, y0 - 0.4), p(r0, i, y1), p(r0, i + 1, y1)], [Vec2::ZERO; 4], Mat::Carved);
            b.quad([p(r0, i + 1, y1), p(r0, i, y1), p(r1, i, y1), p(r1, i + 1, y1)], [Vec2::ZERO; 4], Mat::Carved);
        }
        // both ends, and the blocks' sides along the stairs
        let mut side = |i: usize, low: f32, first: bool| {
            let q = [p(r0, i, low), p(r1, i, low), p(r1, i, y0 + 0.62), p(r0, i, y0 + 0.62)];
            b.quad(if first { q } else { [q[1], q[0], q[3], q[2]] }, [Vec2::ZERO; 4], Mat::Carved);
        };
        side(0, y0 - 3.0, true);
        side(seg, y0 - 3.0, false);
        for i in (3..seg).step_by(5) {
            side(i, y0 + 0.2, false);
            side(i + 1, y0 + 0.2, true);
        }
    }
}

/// Lines that must be free and spots that must not, for the tests.
#[cfg(test)]
pub fn probes() -> (Vec<(Vec3, Vec3)>, Vec<Vec3>) {
    let f = Face::new(KHAZNEH.0, BASE, KHAZNEH.1, FRONT);
    let siq = Track::new(pairs(&read_json(PETRA)["siq"]));
    let at = |s: f32, y: f32| Vec3::new(siq.at(s).0.x, floor_at(s) + y, siq.at(s).0.y);
    // all the way down the canyon, low and high
    let mut open: Vec<(Vec3, Vec3)> = (12..=100).flat_map(|k| [2.0, 5.0].map(|y| (at(k as f32 * 12.0, y), at(k as f32 * 12.0 + 12.0, y)))).collect();
    // into the Treasury and behind its columns
    open.push((f.at(0.0, 4.0, 14.0), f.at(0.0, 4.0, -16.0)));
    open.push((f.at(-5.0, 4.0, -2.6), f.at(5.0, 4.0, -2.6)));
    let shut = vec![f.at(0.0, 15.0, -1.0), f.at(7.0, 8.0, -0.05), f.at(10.0, 6.0, -3.0), f.at(0.0, 24.0, -1.9), f.at(0.0, 60.0, -12.0), at(600.0, -3.0)];
    // under a seat of the theatre
    let q = STAGE.0 - STAGE.1.normalize() * 25.4;
    let shut = [shut, vec![Vec3::new(q.x, 41.0, q.y)]].concat();
    (open, shut)
}
