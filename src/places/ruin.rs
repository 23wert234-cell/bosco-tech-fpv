//! Concrete ruins: walls, floors, roofs and drums as thin plates cut into
//! cells, some of them open. What is open can be flown through.
use super::*;

pub const HOLE: u8 = 0;
pub const CONCRETE: u8 = 1;
pub const BRICK: u8 = 2;
/// old window panes: solid, set back in their frame
pub const PANES: u8 = 3;

/// Place of a point of a plate: along it, up it, and how deep in it.
type Map<'a> = &'a dyn Fn(f32, f32, f32) -> Vec3;

fn mat(c: u8) -> Mat {
    match c {
        BRICK => Mat::Brick,
        PANES => Mat::Panes,
        _ => Mat::Concrete,
    }
}

/// A plate `d` thick with the cells between the lines `s` and `t`. The first
/// side looks towards (along x up). `light` is the share of the sky's light
/// at a point of its first or second side.
pub fn plate(b: &mut Build, map: Map, s: &[f32], t: &[f32], d: f32, cell: &dyn Fn(usize, usize) -> u8, light: &dyn Fn(Vec3, bool) -> f32) {
    let face = |b: &mut Build, p: [(f32, f32, f32); 4], m: Mat, uv: [Vec2; 4], first: bool| {
        let q = p.map(|p| map(p.0, p.1, p.2));
        let n = (q[2] - q[0]).cross(q[3] - q[1]).normalize_or_zero();
        let i = [0, 1, 2, 3].map(|k| {
            let i = b.vert(q[k], n, uv[k], m);
            b.v[i as usize].color[0] = (light(q[k], first).clamp(0.0, 1.0) * 255.0) as u8;
            i
        });
        // round things get round light
        for (k, &i) in i.iter().enumerate() {
            let (a, c, e) = (p[k].0, p[k].1, p[k].2);
            if p[0].2 == p[2].2 {
                let r = (map(a + 0.05, c, e) - map(a - 0.05, c, e)).cross(map(a, c + 0.05, e) - map(a, c - 0.05, e)).normalize_or_zero();
                let r = if first { r } else { -r };
                if r.dot(n) > 0.8 {
                    b.v[i as usize].normal = Vec4::new(r.x, r.y, r.z, m as u8 as f32);
                }
            }
        }
        b.t.push([i[0], i[1], i[2]]);
        b.t.push([i[0], i[2], i[3]]);
    };
    let (ns, nt) = (s.len() - 1, t.len() - 1);
    #[cfg(test)]
    boxes(b, map, s, t, d, cell);
    let full = |i: isize, j: isize| i >= 0 && j >= 0 && (i as usize) < ns && (j as usize) < nt && !matches!(cell(i as usize, j as usize), HOLE | PANES);
    for j in 0..nt {
        for i in 0..ns {
            let c = cell(i, j);
            if c == HOLE {
                continue;
            }
            let (a, e, l, h) = (s[i], s[i + 1], t[j], t[j + 1]);
            let m = mat(c);
            let (f, k) = if c == PANES { (d * 0.4, d * 0.4 + 0.07) } else { (0.0, d) };
            // panes count from the corner of their frame
            let o = if c == PANES { vec2(a - (hash3(i as i32, j as i32, (a * 7.0 + l) as i32) * 90.0).floor() * 0.6, l) } else { Vec2::ZERO };
            let uv = [vec2(a, l) - o, vec2(e, l) - o, vec2(e, h) - o, vec2(a, h) - o];
            face(b, [(a, l, f), (e, l, f), (e, h, f), (a, h, f)], m, uv, true);
            face(b, [(e, l, k), (a, l, k), (a, h, k), (e, h, k)], m, [uv[1], uv[0], uv[3], uv[2]], false);
            if c == PANES {
                continue;
            }
            // the edges towards holes
            let (i, j) = (i as isize, j as isize);
            for (to, p, q) in [((i, j - 1), (a, l), (e, l)), ((i + 1, j), (e, l), (e, h)), ((i, j + 1), (e, h), (a, h)), ((i - 1, j), (a, h), (a, l))] {
                if !full(to.0, to.1) {
                    let w = |p: (f32, f32), x: f32| vec2(p.0 + x, p.1);
                    face(b, [(p.0, p.1, d), (q.0, q.1, d), (q.0, q.1, 0.0), (p.0, p.1, 0.0)], Mat::Concrete, [w(p, d), w(q, d), w(q, 0.0), w(p, 0.0)], true);
                }
            }
        }
    }
}

/// The plate as few boxes, if it is flat and lies along the axes.
#[cfg(test)]
fn boxes(b: &mut Build, map: Map, s: &[f32], t: &[f32], d: f32, cell: &dyn Fn(usize, usize) -> u8) {
    let (ns, nt) = (s.len() - 1, t.len() - 1);
    let (o, mid, end) = (map(s[0], t[0], 0.0), map(mix(s[0], s[ns], 0.5), mix(t[0], t[nt], 0.5), 0.0), map(s[ns], t[nt], 0.0));
    if mid.distance((o + end) * 0.5) > 0.01 {
        return;
    }
    let kind = |i: usize, j: usize| match cell(i, j) {
        HOLE => 0,
        PANES => 2,
        _ => 1,
    };
    let mut done = vec![false; ns * nt];
    for j in 0..nt {
        for i in 0..ns {
            let c = kind(i, j);
            let open = |done: &[bool], i: usize, j: usize| !done[j * ns + i] && kind(i, j) == c;
            if c == 0 || !open(&done, i, j) {
                continue;
            }
            let i1 = (i..ns).find(|&k| !open(&done, k, j)).unwrap_or(ns);
            let j1 = (j..nt).find(|&l| !(i..i1).all(|k| open(&done, k, l))).unwrap_or(nt);
            (j..j1).for_each(|l| done[l * ns + i..l * ns + i1].fill(true));
            let (f, k) = if c == 2 { (d * 0.4, d * 0.4 + 0.07) } else { (0.0, d) };
            let o = map(s[i], t[j], f);
            b.boxed(o, [map(s[i1], t[j], f) - o, map(s[i], t[j1], f) - o, map(s[i], t[j], k) - o]);
        }
    }
}

/// Lines `w` apart at most.
pub fn lines(a: f32, b: f32, w: f32) -> Vec<f32> {
    let n = ((b - a) / w - 0.01).ceil().max(1.0) as usize;
    (0..=n).map(|k| mix(a, b, k as f32 / n as f32)).collect()
}

/// A hall or a house of floors, its sides along x and z.
#[derive(Clone, Copy)]
pub struct Hall {
    pub x: (f32, f32),
    pub z: (f32, f32),
    pub base: f32,
    /// tops of the rows of windows, the last one is the edge of the roof
    pub rows: &'static [f32],
    /// heights of the floors above the lowest
    pub floors: &'static [f32],
    pub bay: f32,
    /// shares of windows that are open and that still have panes; the rest is
    /// walled up
    pub open: f32,
    pub panes: f32,
    /// shares of holes in floors and roof
    pub gone: (f32, f32),
    /// height of the roof, if it has a flat one
    pub roof: bool,
    /// gates cut into a wall (north, south, west, east): from and to along
    /// it, from and to in height
    pub cuts: &'static [(u8, f32, f32, f32, f32)],
    /// open through floors and roof: x, z, height from and to
    pub shafts: &'static [(f32, f32, f32, f32, f32, f32)],
    /// columns this far apart, 0 for none
    pub columns: (f32, f32),
    /// walls without any windows, one bit for each side
    pub shut: u8,
    pub seed: i32,
}

pub const HALL: Hall = Hall {
    x: (0.0, 0.0), z: (0.0, 0.0), base: 0.0, rows: &[], floors: &[], bay: 6.0, open: 0.45, panes: 0.35, gone: (0.06, 0.03), roof: true, cuts: &[], shafts: &[], columns: (0.0, 0.0), shut: 0, seed: 1,
};

impl Hall {
    fn top(&self) -> f32 {
        self.rows[self.rows.len() - 1]
    }

    /// Light from the windows reaches some metres into the house.
    pub fn light(&self, p: Vec3) -> f32 {
        let d = (p.x - self.x.0).min(self.x.1 - p.x).min(p.z - self.z.0).min(self.z.1 - p.z).max(0.0);
        let hole = self.shafts.iter().map(|s| vec2(p.x, p.z).distance(vec2(p.x.clamp(s.0, s.1), p.z.clamp(s.2, s.3)))).fold(f32::MAX, f32::min);
        0.44 + 0.30 * (-d / 6.0).exp() + 0.16 * (-hole / 4.0).exp()
    }

    pub fn build(&self, b: &mut Build) {
        let (x, z, y) = (self.x, self.z, self.base);
        let light = |p: Vec3, first: bool| if first { 1.0 } else { self.light(p) };
        for side in 0..4u8 {
            let along_x = side < 2;
            let len = if along_x { x.1 - x.0 } else { z.1 - z.0 };
            let at = |s: f32, t: f32, d: f32| match side {
                0 => Vec3::new(x.1 - s, y + t, z.0 + d),
                1 => Vec3::new(x.0 + s, y + t, z.1 - d),
                2 => Vec3::new(x.0 + d, y + t, z.0 + s),
                _ => Vec3::new(x.1 - d, y + t, z.1 - s),
            };
            let n = (len / self.bay).round().max(1.0);
            let mut s = vec![0.0, 0.42];
            for k in 1..n as usize {
                s.extend([k as f32 * len / n - 0.28, k as f32 * len / n + 0.28]);
            }
            s.extend([len - 0.42, len]);
            // every row: sill, window, lintel
            let mut t = vec![-0.8];
            let mut low = 0.0;
            for r in self.rows {
                let h = r - y - low;
                t.extend([low + if low == 0.0 { 1.2 } else { (h * 0.24).min(1.2) }, low + h - 0.55, low + h]);
                low += h;
            }
            let cell = |i: usize, j: usize| {
                let p = at((s[i] + s[i + 1]) * 0.5, (t[j] + t[j + 1]) * 0.5, 0.0);
                let a = if along_x { p.x } else { p.z };
                if p.y > y && self.cuts.iter().any(|c| c.0 == side && a > c.1 && a < c.2 && p.y > c.3 && p.y < c.4) {
                    return HOLE;
                }
                if i % 2 == 0 || j % 3 == 2 || self.shut >> side & 1 == 1 {
                    return CONCRETE;
                }
                let h = |k: i32| hash3(self.seed * 8 + side as i32, i as i32 * 3 + k, j as i32 / 3);
                let door = j < 3 && h(1) < 0.16;
                match j % 3 {
                    0 if !door => BRICK,
                    0 => CONCRETE,
                    _ if h(0) < self.open => HOLE,
                    _ if h(0) < self.open + self.panes => PANES,
                    _ => BRICK,
                }
            };
            plate(b, &at, &s, &t, 0.36, &cell, &light);
        }
        let top = self.top();
        self.deck(b, y + 0.12, 0.5, 0.0, 0.05, 3.0);
        for &f in self.floors {
            self.deck(b, f, 0.32, self.gone.0, 0.3, 3.0);
        }
        if self.roof {
            self.deck(b, top + 0.12, 0.34, self.gone.1, -0.4, 4.0);
        }
        let (cx, cz) = self.columns;
        if cx > 0.0 {
            let inner = |r: (f32, f32), w: f32| -> Vec<f32> { let l = lines(r.0, r.1, w); l[1..l.len() - 1].to_vec() };
            let mut levels = vec![y];
            levels.extend(self.floors);
            levels.push(top);
            for px in inner(x, cx) {
                for pz in inner(z, cz) {
                    for w in levels.windows(2) {
                        if self.shafts.iter().any(|s| px > s.0 - 0.5 && px < s.1 + 0.5 && pz > s.2 - 0.5 && pz < s.3 + 0.5 && w[1] > s.4 && w[0] < s.5) {
                            continue;
                        }
                        let from = b.v.len();
                        b.block(Vec3::new(px, w[0] - 0.05, pz), Vec3::X * 0.26, Vec3::Z * 0.26, w[1] - w[0], Mat::Concrete, None);
                        dim(b, from, 0.58);
                    }
                }
            }
        }
    }

    /// A floor or the roof, its top at `y`.
    fn deck(&self, b: &mut Build, y: f32, d: f32, gone: f32, inset: f32, step: f32) {
        let (x, z) = ((self.x.0 + inset, self.x.1 - inset), (self.z.0 + inset, self.z.1 - inset));
        let roof = inset < 0.0;
        let (mut s, mut t) = (lines(z.0, z.1, step), lines(x.0, x.1, step));
        // shafts have straight edges
        for c in self.shafts.iter().filter(|c| y > c.4 && y < c.5) {
            for (l, a) in [(&mut t, [c.0, c.1]), (&mut s, [c.2, c.3])] {
                for v in a {
                    let k = (1..l.len() - 1).min_by(|&i, &j| (l[i] - v).abs().total_cmp(&(l[j] - v).abs()));
                    if let Some(k) = k {
                        l[k] = v;
                    }
                }
                l.sort_by(f32::total_cmp);
            }
        }
        let cell = |i: usize, j: usize| {
            let (pz, px) = ((s[i] + s[i + 1]) * 0.5, (t[j] + t[j + 1]) * 0.5);
            let shaft = self.shafts.iter().any(|c| px > c.0 && px < c.1 && pz > c.2 && pz < c.3 && y > c.4 && y < c.5);
            // holes are a few cells wide
            let h = hash3(i as i32 / 2, (y * 4.0) as i32 + self.seed * 64, j as i32 / 2);
            let rim = i == 0 || j == 0 || i + 2 == s.len() || j + 2 == t.len();
            if shaft || h < gone && !rim { HOLE } else { CONCRETE }
        };
        let light = |p: Vec3, first: bool| if first && roof { 1.0 } else { self.light(p) * if first { 1.0 } else { 0.85 } };
        plate(b, &|s, t, d| Vec3::new(t, y - d, s), &s, &t, d, &cell, &light);
    }
}

/// Everything built since `from` gets this share of the light.
pub fn dim(b: &mut Build, from: usize, k: f32) {
    b.v[from..].iter_mut().for_each(|v| v.color[0] = (k * 255.0) as u8);
}

/// An upright tube: outer radius at every height of `t` (above `c`), open
/// cells by angle (0..1) and height.
pub fn tube(b: &mut Build, c: Vec3, t: &[(f32, f32)], d: f32, seg: usize, cell: &dyn Fn(f32, f32) -> u8) {
    let big = t[0].1;
    let radius = |h: f32| {
        let k = t.partition_point(|p| p.0 < h).clamp(1, t.len() - 1);
        mix(t[k - 1].1, t[k].1, ((h - t[k - 1].0) / (t[k].0 - t[k - 1].0)).clamp(0.0, 1.0))
    };
    let at = |s: f32, h: f32, e: f32| {
        let (sn, cs) = (-s / big).sin_cos();
        c + Vec3::new(cs * (radius(h) - e), h, sn * (radius(h) - e))
    };
    let s = lines(0.0, std::f32::consts::TAU * big, std::f32::consts::TAU * big / seg as f32);
    let h: Vec<f32> = t.iter().map(|p| p.0).collect();
    let end = h[h.len() - 1];
    // it goes round: the seam has no edge
    let hole = |i: usize, j: usize| cell((i as f32 + 0.5) / seg as f32, (h[j] + h[j + 1]) * 0.5);
    plate(b, &at, &s, &h, d, &hole, &|p, first| if first { 1.0 } else { 0.36 + 0.4 * smooth(12.0, 0.0, c.y + end - p.y) });
}

/// A round lid with a hole of radius `r.0`.
pub fn lid(b: &mut Build, c: Vec3, r: (f32, f32), d: f32, seg: usize) {
    let at = |s: f32, t: f32, e: f32| c + Vec3::new((s / r.1).cos() * (r.0 + t), -e, (s / r.1).sin() * (r.0 + t));
    let s = lines(0.0, std::f32::consts::TAU * r.1, std::f32::consts::TAU * r.1 / seg as f32);
    plate(b, &at, &s, &[0.0, r.1 - r.0], d, &|_, _| CONCRETE, &|_, first| if first { 1.0 } else { 0.35 });
}

/// Steps from `a` to `b` (their middle, at the floor), `w` wide.
pub fn steps(b: &mut Build, a: Vec3, e: Vec3, w: f32, light: f32) {
    let from = b.v.len();
    let n = ((e.y - a.y) / 0.42).ceil().max(1.0);
    let d = Vec3::new(e.x - a.x, 0.0, e.z - a.z) / n;
    let side = Vec3::new(-d.z, 0.0, d.x).normalize_or_zero() * w * 0.5;
    let rise = (e.y - a.y) / n;
    for k in 0..n as usize {
        let p = a + d * (k as f32 + 0.5) + Vec3::Y * (rise * (k as f32 + 1.0) - 0.5);
        b.block(p, d * 0.62, side, 0.5, Mat::Concrete, None);
    }
    dim(b, from, light);
}

/// Stairs round an open well of 7 x 7 m through the floors `y`: two flights
/// from each to the next. The floors need a shaft there.
pub fn stairwell(b: &mut Build, c: Vec2, y: &[f32]) {
    for w in y.windows(2) {
        let half = (w[0] + w[1]) * 0.5;
        let at = |x: f32, y: f32, z: f32| Vec3::new(c.x + x, y, c.y + z);
        steps(b, at(-2.75, w[0], 1.9), at(-2.75, half, -1.9), 1.5, 0.5);
        steps(b, at(2.75, half, -1.9), at(2.75, w[1], 1.9), 1.5, 0.5);
        let from = b.v.len();
        b.block(at(0.0, half - 0.25, -2.7), Vec3::X * 3.5, Vec3::Z * 0.8, 0.25, Mat::Concrete, None);
        dim(b, from, 0.5);
    }
}

/// Broken concrete in a heap.
pub fn rubble(b: &mut Build, c: Vec3, r: f32, n: usize, seed: i32) {
    for k in 0..n as i32 {
        let h = |i: i32| hash3(k, seed, i);
        let (sn, cs) = (h(0) * 7.0).sin_cos();
        let d = h(1).sqrt();
        let size = 0.35 + 1.1 * h(2) * (1.2 - d);
        let turn = Vec2::from_angle(h(3) * 7.0);
        let lean = (h(4) - 0.5) * 0.9;
        let (u, w) = (Vec3::new(turn.x, lean, turn.y) * size, Vec3::new(-turn.y, 0.0, turn.x) * size * (0.4 + 0.6 * h(5)));
        b.block(c + Vec3::new(cs * d * r, (1.0 - d) * r * 0.28 - 0.5, sn * d * r), u, w, 0.5 + 0.7 * h(6), Mat::Concrete, None);
    }
}

/// The houses around the ruins: x, z, half sizes, direction, height, flat roof.
pub fn houses_of(b: &mut Build, houses: &[Vec<f32>], ground: impl Fn(f32, f32) -> f32 + Copy) {
    for (k, h) in houses.iter().enumerate() {
        let r = |s: i32| hash3(k as i32, s, 13);
        let wall = [[0.82, 0.78, 0.70], [0.74, 0.70, 0.64], [0.66, 0.44, 0.34], [0.86, 0.84, 0.80], [0.62, 0.62, 0.61]][(r(1) * 4.99) as usize];
        if h[6] > 0.5 || h[2].min(h[3]) > 9.0 {
            // flat roofs: works and stores
            let (u, w) = (Vec2::from_angle(h[4]) * h[2], vec2(-h[4].sin(), h[4].cos()) * h[3]);
            let g = [u + w, u - w, -u + w, -u - w].map(|d| ground(h[0] + d.x, h[1] + d.y));
            let (lo, hi) = (g.iter().copied().fold(f32::MAX, f32::min), g.iter().copied().fold(f32::MIN, f32::max));
            let (u, w) = (Vec3::new(u.x, 0.0, u.y), Vec3::new(w.x, 0.0, w.y));
            let c = Vec3::new(h[0], lo - 0.6, h[1]);
            let tall = hi + h[5].max(2.6) - lo + 0.2;
            b.block(c, u, w, tall, Mat::Paint, Some(vec2(pack(wall), 0.0)));
            b.block(c + Vec3::Y * tall, u * (1.0 + 0.25 / u.length()), w * (1.0 + 0.25 / w.length()), 0.35, Mat::Paint, Some(vec2(pack([0.42, 0.42, 0.43]), 0.0)));
        } else {
            let roof = [[0.50, 0.27, 0.20], [0.42, 0.24, 0.19], [0.32, 0.31, 0.32], [0.55, 0.33, 0.24]][(r(2) * 3.99) as usize];
            house(b, &h[..6], ground, wall, roof, 0.85);
        }
    }
}
