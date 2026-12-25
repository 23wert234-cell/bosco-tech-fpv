//! Light worked out once: a picture of what the sun sees, and how much open
//! sky every corner and every patch of the ground has.
use super::kit::v3;
use super::*;

/// Steps of depth for a metre in the wide picture of the sun.
pub const DEEP: f32 = 0.25;

/// What throws shadows.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Shape {
    tris: Vec<[Vec3; 3]>,
    /// leaves with their uv: they let light through
    leaves: Vec<([Vec3; 3], [Vec2; 3])>,
    /// around all of them
    lo: Vec3,
    hi: Vec3,
}

#[cfg(not(target_arch = "wasm32"))]
impl Shape {
    fn bound(mut self) -> Shape {
        (self.lo, self.hi) = self.tris.iter().chain(self.leaves.iter().map(|l| &l.0)).flatten().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |b, p| (b.0.min(*p), b.1.max(*p)));
        self
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub struct Sky {
    /// as it is from close by, and from far off for the wide picture
    shape: Vec<[Shape; 2]>,
    alpha: Vec<u8>,
    alpha_w: usize,
    /// low and high corner of the map
    all: (Vec3, Vec3),
}

pub struct Strip {
    bytes: Vec<u8>,
    u: Vec4,
    v: Vec4,
    w: Vec4,
}

/// The picture of what the sun sees, and the axes of both halves.
pub struct Lit {
    pub img: Image,
    pub axes: [Vec4; 4],
    pub size: f32,
}

impl Lit {
    /// All strips below each other.
    pub fn new(s: Vec<Strip>, n: usize) -> Lit {
        let (a, b) = (&s[0], &s[s.len() / 2]);
        let f = Vec4::new(b.u.truncate().length() / a.u.truncate().length(), b.u.w, b.v.w, b.w.w * DEEP);
        let axes = [a.u, a.v, a.w, f];
        Lit { img: Image { bytes: s.into_iter().map(|s| s.bytes).collect::<Vec<_>>().concat(), width: n as u16, height: 2 * n as u16 }, axes, size: n as f32 }
    }

    /// The sun at a point, for what is lit corner by corner.
    pub fn lit(&self, p: Vec3) -> f32 {
        let (axes, size) = (&self.axes, self.size);
        let q = p.extend(1.0);
        let (mut x, mut y, mut z) = (q.dot(axes[0]), q.dot(axes[1]), q.dot(axes[2]) + 0.35);
        let out = |x: f32, y: f32| x < 2.0 || y < 2.0 || x > size - 3.0 || y > size - 3.0;
        // (what lies behind the works, seen from the sun, has no depths in the
        // sharp half, which would call it shaded)
        if out(x, y) || z < 1.0 {
            let f = axes[3];
            (x, y, z) = ((x - axes[0].w) * f.x + f.y, (y - axes[1].w) * f.x + f.z, (z - axes[2].w) * DEEP + f.w + 0.2);
            if out(x, y) {
                return 1.0;
            }
            y += size;
        }
        [(0, 0), (1, 0), (0, 1), (1, 1)].iter().filter(|o| {
            let k = ((y as usize + o.1) * self.img.width as usize + x as usize + o.0) * 4;
            z >= self.img.bytes[k] as f32 + self.img.bytes[k + 1] as f32 / 255.0
        }).count() as f32 * 0.25
    }
}

/// Depths seen along `d` (towards the light) over the box lo..hi.
struct Seen {
    n: usize,
    u: Vec4,
    v: Vec4,
    w: Vec4,
    z: Vec<f32>,
    /// the rows it has, of `n`
    rows: (usize, usize),
}

impl Seen {
    fn new(d: Vec3, lo: Vec3, hi: Vec3, n: usize, rows: (usize, usize)) -> Seen {
        let u = if d.y > 0.999 { Vec3::X } else { d.cross(Vec3::Y).normalize() };
        let v = u.cross(d).normalize();
        let span = |a: Vec3| (0..8).map(|k| v3(if k & 1 > 0 { hi.x } else { lo.x }, if k & 2 > 0 { hi.y } else { lo.y }, if k & 4 > 0 { hi.z } else { lo.z }).dot(a)).fold((f32::MAX, f32::MIN), |r, x| (r.0.min(x), r.1.max(x)));
        let (a, b, c) = (span(u), span(v), span(d));
        let k = (n as f32 - 8.0) / (a.1 - a.0).max(b.1 - b.0);
        Seen { n, u: (u * k).extend(4.0 - a.0 * k), v: (v * k).extend(4.0 - b.0 * k), w: d.extend(1.0 - c.0), z: vec![0.0; n * (rows.1 - rows.0)], rows }
    }

    fn on(&self, p: Vec3) -> Vec3 {
        let q = p.extend(1.0);
        v3(q.dot(self.u), q.dot(self.v), q.dot(self.w))
    }

    /// Its depths, `k` steps for a metre, as the shader reads them.
    fn strip(self, k: f32) -> Strip {
        let (s, n) = (&self, self.n);
        let two = |z: f32| {
            let z = z.clamp(0.0, 254.99);
            [z as u8, (z.fract() * 255.0) as u8]
        };
        let mut bytes = Vec::with_capacity(s.z.len() * 4);
        for row in s.z.chunks_exact(n) {
            let mut a = two(row[0] * k);
            for x in 1..=n {
                let b = two(row[x.min(n - 1)] * k);
                bytes.extend([a[0], a[1], b[0], b[1]]);
                a = b;
            }
        }
        Strip { bytes, u: s.u, v: s.v, w: s.w }
    }

    fn fill(&mut self, t: [Vec3; 3], open: impl Fn(f32, f32) -> bool) {
        let [a, b, c] = t.map(|p| self.on(p));
        let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
        if area.abs() < 1e-6 {
            return;
        }
        let n = self.n as f32;
        let (y0, y1) = (self.rows.0 as f32, self.rows.1 as f32);
        let (lo, hi) = (a.min(b).min(c), a.max(b).max(c));
        if hi.x < 0.0 || hi.y < y0 || lo.x >= n || lo.y >= y1 {
            return;
        }
        let k = 1.0 / area;
        // how the shares of a and b change along a row and from row to row
        let (ix, iy) = ((b.y - c.y) * k, (c.x - b.x) * k);
        let (jx, jy) = ((c.y - a.y) * k, (a.x - c.x) * k);
        for y in lo.y.max(y0) as usize..=(hi.y.min(y1 - 1.0) as usize) {
            let py = y as f32 + 0.5 - c.y;
            let (i0, j0) = (py * iy - c.x * ix, py * jy - c.x * jx);
            // from where to where all three are positive
            let (mut from, mut to) = (lo.x.max(0.0), hi.x.min(n - 1.0));
            for (at, d) in [(i0, ix), (j0, jx), (1.0 - i0 - j0, -ix - jx)] {
                let x = -at / d;
                if d > 0.0 {
                    from = from.max(x - 0.51);
                } else if d < 0.0 {
                    to = to.min(x + 0.01);
                } else if at < 0.0 {
                    to = -1.0;
                }
            }
            if to < from {
                continue;
            }
            let row = (y - self.rows.0) * self.n;
            for x in from as usize..=to as usize {
                let px = x as f32 + 0.5;
                let (i, j) = (i0 + px * ix, j0 + px * jx);
                if i >= 0.0 && j >= 0.0 && i + j <= 1.0 && open(i, j) {
                    let z = a.z * i + b.z * j + c.z * (1.0 - i - j);
                    let o = &mut self.z[row + x];
                    *o = o.max(z);
                }
            }
        }
    }
}

/// Says of every triangle that throws shadows in which of the two shapes of
/// `Sky` it is, and the uv of leaves. A job is `usize::MAX` and which triangles
/// of the kit, or a square of ground and a strip of it.
fn each((q, part): (usize, usize), s: &Scene, squares: &[&Ground], mut put: impl FnMut([bool; 2], [Vec3; 3], Option<[Vec2; 3]>)) {
    let k = &s.kit;
    if q == usize::MAX {
        for t in k.t.iter().skip(part * SOME).take(SOME) {
            let r = k.reach[t.reach as usize];
            // (woods stand close by only as single trees)
            let on = [r.1 > 55.0 && (r.0 == 0.0 || t.reach == kit::WOOD), r.1 == f32::MAX];
            if t.mat == Mat::Glass || on == [false; 2] {
                continue;
            }
            put(on, t.i.map(|i| k.v[i as usize].position), (t.mat == Mat::Plants).then(|| t.i.map(|i| k.v[i as usize].uv)));
        }
        return;
    }
    let g = squares[q];
    for j in (part * 64..g.n.min(part * 64 + 64)).step_by(2) {
        for i in (0..g.n).step_by(2) {
            let p = g.corner(i + 1, j + 1);
            if q > 0 && !std::ptr::eq(s.ground.of(p.x, p.z), g) {
                continue;
            }
            let c = [g.corner(i, j), g.corner(i, j + 2), g.corner(i + 2, j), g.corner(i + 2, j + 2)];
            put([true; 2], [c[0], c[1], c[2]], None);
            put([true; 2], [c[2], c[1], c[3]], None);
        }
    }
    if part == 0 {
        g.lids.iter().flat_map(|l| l.tris(g)).for_each(|t| put([true; 2], t, None));
    }
}

/// Triangles of the kit in one job.
const SOME: usize = 10000;

/// What is built in pieces, then the squares of ground in strips.
fn jobs(s: &Scene, squares: &[&Ground]) -> Vec<(usize, usize)> {
    let mut jobs: Vec<(usize, usize)> = (0..s.kit.t.len().div_ceil(SOME)).map(|i| (usize::MAX, i)).collect();
    jobs.extend(squares.iter().enumerate().flat_map(|(q, g)| (0..g.n.div_ceil(64)).map(move |i| (q, i))));
    jobs
}

/// Where the leaves of its sheet are, and how wide that picture is.
fn leaves(s: &Scene) -> (Vec<u8>, usize) {
    // (the small one tells well enough where a leaf is)
    let a = picture("assets/look/low", &format!("{}_a", s.style.plants));
    (a.bytes.iter().step_by(4).copied().collect(), a.width as usize)
}

/// Is there a leaf at this place in its triangle?
fn leaf(alpha: &[u8], w: usize, uv: &[Vec2; 3], i: f32, j: f32) -> bool {
    let q = uv[0] * i + uv[1] * j + uv[2] * (1.0 - i - j);
    let (x, y) = ((q.x * w as f32) as usize, (q.y * w as f32) as usize);
    alpha.get(y.min(w - 1) * w + x.min(w - 1)).is_some_and(|a| *a > 100)
}

/// The same as `Sky::lit` without keeping the triangles, for one core and
/// little memory; some jobs at a time.
#[cfg(target_arch = "wasm32")]
pub struct Slow {
    jobs: Vec<(usize, usize)>,
    /// the next one, and whether they are drawn already or only measured
    at: (usize, bool),
    all: (Vec3, Vec3),
    seen: Vec<Seen>,
    leaves: (Vec<u8>, usize),
    sun: Vec3,
    sharp: (Vec3, Vec3),
    side: usize,
}

#[cfg(target_arch = "wasm32")]
impl Slow {
    pub fn new(s: &Scene, sun: Vec3, sharp: (Vec3, Vec3), low: bool) -> Slow {
        Slow { jobs: jobs(s, &s.ground.all()), at: (0, false), all: (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), seen: Vec::new(), leaves: leaves(s), sun, sharp, side: if low { 1024 } else { 2048 } }
    }

    /// Goes on by so many jobs; `true` when there are no more.
    pub fn step(&mut self, s: &Scene, count: usize) -> bool {
        let squares = s.ground.all();
        for _ in 0..count {
            let Some(j) = self.jobs.get(self.at.0) else {
                if self.at.1 {
                    return true;
                }
                self.at = (0, true);
                self.seen = [self.sharp, self.all].map(|(lo, hi)| Seen::new(self.sun.normalize(), lo, hi, self.side, (0, self.side))).into();
                continue;
            };
            self.at.0 += 1;
            if !self.at.1 {
                let all = &mut self.all;
                each(*j, s, &squares, |on, t, uv| if on[1] && uv.is_none() {
                    *all = t.iter().fold(*all, |b, p| (b.0.min(*p), b.1.max(*p)));
                });
                continue;
            }
            let (seen, (alpha, w)) = (&mut self.seen, &self.leaves);
            each(*j, s, &squares, |on, t, uv| for (seen, _) in seen.iter_mut().zip(on).filter(|s| s.1) {
                match &uv {
                    Some(uv) => seen.fill(t, |i, j| leaf(alpha, *w, uv, i, j)),
                    None => seen.fill(t, |_, _| true),
                }
            });
        }
        false
    }

    pub fn lit(self) -> Lit {
        let strips = self.seen.into_iter().zip([1.0, DEEP]).map(|(s, k)| s.strip(k)).collect();
        Lit::new(strips, self.side)
    }
}

#[cfg(target_arch = "wasm32")]
pub fn lit(s: &Scene, sun: Vec3, sharp: (Vec3, Vec3), low: bool) -> Lit {
    let mut q = Slow::new(s, sun, sharp, low);
    while !q.step(s, 100) {}
    q.lit()
}

#[cfg(not(target_arch = "wasm32"))]
impl Sky {
    pub fn new(s: &Scene) -> Sky {
        let squares = s.ground.all();
        let shape = places::spread(&jobs(s, &squares), |job| {
            let mut shape: [Shape; 2] = Default::default();
            each(*job, s, &squares, |on, t, uv| for (shape, _) in shape.iter_mut().zip(on).filter(|s| s.1) {
                match uv {
                    Some(uv) => shape.leaves.push((t, uv)),
                    None => shape.tris.push(t),
                }
            });
            shape.map(Shape::bound)
        });
        let all = shape.iter().flat_map(|s| &s[1].tris).flatten().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |b, p| (b.0.min(*p), b.1.max(*p)));
        let (alpha, alpha_w) = leaves(s);
        Sky { shape, alpha, alpha_w, all }
    }

    /// Some rows of the picture with `n` dots along a side.
    fn look(&self, d: Vec3, lo: Vec3, hi: Vec3, n: usize, rows: (usize, usize), far: bool) -> Seen {
        let mut s = Seen::new(d, lo, hi, n, rows);
        // only what reaches these rows
        let parts: Vec<&Shape> = self.shape.iter().map(|p| &p[far as usize]).filter(|p| {
            let y = (0..8).map(|k| s.on(v3(if k & 1 > 0 { p.hi.x } else { p.lo.x }, if k & 2 > 0 { p.hi.y } else { p.lo.y }, if k & 4 > 0 { p.hi.z } else { p.lo.z })).y).fold((f32::MAX, f32::MIN), |r, y| (r.0.min(y), r.1.max(y)));
            p.lo.x <= p.hi.x && y.1 >= rows.0 as f32 - 1.0 && y.0 <= rows.1 as f32 + 1.0
        }).collect();
        for t in parts.iter().flat_map(|p| &p.tris) {
            s.fill(*t, |_, _| true);
        }
        let w = self.alpha_w;
        for (t, uv) in parts.iter().flat_map(|p| &p.leaves) {
            s.fill(*t, |i, j| leaf(&self.alpha, w, uv, i, j));
        }
        s
    }

    /// One strip of the picture the shader reads: two neighbours in each dot,
    /// `sharp` in its upper half and the whole map below.
    pub fn strip(&self, sun: Vec3, (lo, hi): (Vec3, Vec3), n: usize, (k, cut): (usize, usize)) -> Strip {
        let far = k >= cut;
        let (lo, hi) = if far { self.all } else { (lo, hi) };
        let s = self.look(sun.normalize(), lo, hi, n, (k % cut * n / cut, (k % cut + 1) * n / cut), far);
        s.strip(if far { DEEP } else { 1.0 })
    }

    /// All of it, in strips on all cores.
    pub fn lit(&self, sun: Vec3, sharp: (Vec3, Vec3), low: bool) -> Lit {
        let side = if low { 1024 } else { 2048 };
        let cut = cores().min(8);
        let jobs: Vec<usize> = (0..2 * cut).collect();
        Lit::new(places::spread(&jobs, |k| self.strip(sun, sharp, side, (*k, cut))), side)
    }
}

/// Corner of the ground: share of the second material in a, how wet in b.
pub fn corner(g: &Ground, i: usize, j: usize, step: usize, most: u8) -> Vertex {
    Vertex { color: colours(g, i, j, most), ..bare(g, i, j, step) }
}

pub fn bare(g: &Ground, i: usize, j: usize, step: usize) -> Vertex {
    let mut v = Vertex::new2(g.corner(i, j), Vec2::ZERO, WHITE);
    v.normal = g.normal(i, j, step.max(1)).extend(1.0);
    v
}

pub fn colours(g: &Ground, i: usize, j: usize, most: u8) -> [u8; 4] {
    let k = g.kind[j * (g.n + 1) + i];
    let (x, z) = (g.lo.x + i as f32 * g.cell, g.lo.y + j as f32 * g.cell);
    let far = |s: f32, k: f32| places::noise2(x / s, z / s, k);
    [((0.545 + 0.20 * far(9.0, 21.0) + 0.16 * far(2.2, 22.0) + 0.1 * far(27.0, 23.0)).clamp(0.0, 1.0) * 255.0) as u8, 255, k.2, if most == CLIFF { 255 } else if k.0 == most { k.1 } else { 0 }]
}

/// Open sky by place: worked out once and stored, as it takes minutes to do
/// well (`bake`). Cubes of a metre, half that around the works, for each of
/// the six ways a face can look.
pub struct Open {
    /// key and light, the next free place after its own if that is taken
    table: Vec<(u32, u8)>,
    works: (Vec3, Vec3),
}

/// (x and z of the map, height, way it looks, near the works)
fn key(p: Vec3, n: Vec3, works: &(Vec3, Vec3)) -> Option<u32> {
    let a = n.abs();
    let way = if a.y >= a.x && a.y >= a.z { (n.y < 0.0) as u32 } else if a.x >= a.z { 2 + (n.x < 0.0) as u32 } else { 4 + (n.z < 0.0) as u32 };
    // (nothing is built on the seams between the cubes)
    let p = p + n * 0.05 + v3(0.137, 0.113, 0.171);
    let fine = p.cmpge(works.0).all() && p.cmplt(works.1).all();
    let (q, high) = if fine { ((p - works.0) * 2.0, 128.0) } else { (p + v3(512.0, 16.0, 512.0), 384.0) };
    if q.min_element() < 0.0 || q.x >= 1024.0 || q.z >= 1024.0 || q.y >= high {
        return None;
    }
    // sorted by this, neighbours follow each other
    let y = q.y as u32 + if fine { 384 } else { 0 };
    Some(((way * 512 + y) * 1024 + q.z as u32) * 1024 + q.x as u32)
}

impl Open {
    fn slot(k: u32, n: usize) -> usize {
        (k.wrapping_mul(0x9E37_79B1) >> 7) as usize & (n - 1)
    }

    /// Nothing was worked out: maps of the editor.
    pub fn none(works: (Vec3, Vec3)) -> Open {
        Open { table: vec![(u32::MAX, 0); 2], works }
    }

    /// The key of a cube out of the order the files of large maps have: by
    /// blocks of 16 cubes, then the way it looks, height, z and x in the block.
    fn unblock(b: u32) -> u32 {
        let (x, z) = ((b >> 20 & 63) << 4 | b & 15, (b >> 26) << 4 | b >> 4 & 15);
        (b >> 17 & 7) << 29 | (b >> 8 & 511) << 20 | z << 10 | x
    }

    /// Made by tools/look_light.py: how many, how many bytes the steps from
    /// key to key take (255: four bytes follow), those, and then the light,
    /// each as the difference from the one before; as a grey picture.
    pub fn load(name: &str, works: (Vec3, Vec3)) -> Open {
        if name == places::CUSTOM {
            return Open::none(works);
        }
        let b: Vec<u8> = std::fs::read(format!("data/places/{name}.sky")).ok().and_then(|b| Image::from_file_with_format(&b, Some(ImageFormat::Png)).ok()).map_or_else(Vec::new, |i| i.bytes.into_iter().step_by(4).collect());
        let word = |i: usize| b.get(i..i + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()));
        let (n, long) = ((word(0) & 0x7FFF_FFFF) as usize, word(4) as usize);
        let blocks = word(0) >> 31 == 1;
        if b.len() < 8 + long + n * (1 + blocks as usize) || n == 0 {
            eprintln!("look: no light {name}");
            return Open { table: vec![(u32::MAX, 0); 2], works };
        }
        let size = (n * 2).next_power_of_two();
        let mut table = vec![(u32::MAX, 0u8); size];
        let (mut at, mut k, mut light) = (8, 0u32, 0u8);
        if blocks {
            let mut far = 8 + n;
            for i in 0..n {
                let more = match b[8 + i] { 254 => 2, 255 => 4, _ => 0 };
                let step = if more == 0 { b[8 + i] as u32 } else { b[far..(far + more).min(b.len())].iter().fold(0, |a, b| a << 8 | *b as u32) };
                far += more;
                k = k.wrapping_add(step);
                light = light.wrapping_add(b[8 + n + long + i]);
                let q = Self::unblock(k);
                let mut s = Self::slot(q, size);
                while table[s].0 != u32::MAX {
                    s = (s + 1) & (size - 1);
                }
                table[s] = (q, light);
            }
            return Open { table, works };
        }
        for i in 0..n {
            let step = b[at] as u32;
            at += 1;
            k = k.wrapping_add(if step < 255 { step } else { at += 4; word(at - 4) });
            light = light.wrapping_add(b[8 + long + i]);
            let mut s = Self::slot(k, size);
            while table[s].0 != u32::MAX {
                s = (s + 1) & (size - 1);
            }
            table[s] = (k, light);
        }
        Open { table, works }
    }

    fn get(&self, k: u32) -> Option<u8> {
        let mut s = Self::slot(k, self.table.len());
        loop {
            match self.table[s] {
                (q, l) if q == k => return Some(l),
                (u32::MAX, _) => return None,
                _ => s = (s + 1) & (self.table.len() - 1),
            }
        }
    }

    /// Open sky of a corner that looks along `n`.
    pub fn of(&self, p: Vec3, n: Vec3) -> u8 {
        let Some(k) = key(p, n, &self.works) else { return 235 };
        // (another machine may round to the next cube)
        self.get(k).or_else(|| [1, 1 << 10, 1 << 20].iter().find_map(|d| self.get(k + d).or_else(|| self.get(k.wrapping_sub(*d))))).unwrap_or(190)
    }
}

/// Works out the open sky and writes it as it is; tools/look_light.py packs it.
#[cfg(test)]
pub fn bake(s: &Scene, to: &str) {
    const COUNT: usize = 160;
    let sky = Sky::new(s);
    let (lo, hi) = s.sharp;
    let mut at: std::collections::BTreeMap<u32, Vec<(Vec3, Vec3)>> = Default::default();
    let built: std::collections::HashSet<u32> = s.kit.t.iter().filter(|t| !matches!(t.mat, Mat::Plants)).flat_map(|t| t.i).collect();
    for i in built {
        let v = &s.kit.v[i as usize];
        let n = v.normal.truncate();
        if let Some(k) = key(v.position, n, &s.sharp) {
            at.entry(k).or_default().push((v.position, n));
        }
    }
    let spots: Vec<(Vec3, Vec3, usize)> = at.values().enumerate().flat_map(|(i, l)| l.iter().map(move |(p, n)| (*p, *n, i))).collect();
    let squares = s.ground.all();
    let ground: Vec<(Vec3, Vec3)> = squares.iter().flat_map(|g| {
        let n = g.air_n;
        let c = g.n as f32 * g.cell / n as f32;
        (0..n * n).map(move |k| {
            let (x, z) = (g.lo.x + ((k % n) as f32 + 0.5) * c, g.lo.y + ((k / n) as f32 + 0.5) * c);
            let (_, i, j) = g.index(x, z);
            let lid = g.lids.iter().find_map(|l| l.at(g, x, z));
            (v3(x, lid.unwrap_or_else(|| s.ground.at(x, z)), z), if lid.is_some() { Vec3::Y } else { g.normal(i, j, 1) })
        })
    }).collect();
    let dirs: Vec<Vec3> = (0..COUNT).map(|k| {
        let u = (k as f32 + 0.5) / COUNT as f32;
        let (s, c) = (k as f32 * 2.399_963).sin_cos();
        let y = (1.0 - u * 0.96).sqrt();
        let r = (1.0 - y * y).sqrt();
        v3(c * r, y, s * r)
    }).collect();
    let (mut sum, mut all, mut open) = (vec![0.0f32; at.len()], vec![0.0f32; at.len()], vec![0u32; ground.len()]);
    for some in dirs.chunks(8) {
        let seen = places::spread(some, |d| {
            let near = sky.look(*d, lo, hi, 2048, (0, 2048), false);
            let wide = sky.look(*d, sky.all.0, sky.all.1, 6144, (0, 6144), false);
            let free = |p: Vec3, n: Vec3, off: f32| {
                let inside = p.cmpge(lo).all() && p.cmple(hi).all();
                let (s, k) = if inside { (&near, 1.0) } else { (&wide, 1.6) };
                let q = s.on(p + n * off * k);
                let m = s.n as f32 - 1.0;
                q.x < 0.0 || q.y < 0.0 || q.x > m || q.y > m || s.z[q.y as usize * s.n + q.x as usize] < q.z + 0.12 * k
            };
            let a: Vec<bool> = spots.iter().map(|(p, n, _)| n.dot(*d) > 0.0 && free(*p, *n, 0.28)).collect();
            let b: Vec<bool> = ground.iter().map(|(p, n)| free(*p, *n, 0.12)).collect();
            (a, b)
        });
        for (d, (a, b)) in some.iter().zip(seen) {
            for ((_, n, i), a) in spots.iter().zip(a) {
                let w = n.dot(*d).max(0.0);
                all[*i] += w;
                sum[*i] += w * a as u8 as f32;
            }
            open.iter_mut().zip(b).for_each(|(o, b)| *o += b as u32);
        }
    }
    let mut out = (at.len() as u32).to_le_bytes().to_vec();
    out.extend(at.keys().flat_map(|k| k.to_le_bytes()));
    out.extend(sum.iter().zip(&all).map(|(s, a)| if *a > 0.02 { (s / a * 230.0 + 25.0) as u8 } else { 110 }));
    out.extend(open.iter().map(|o| (18.0 + 237.0 * *o as f32 / COUNT as f32) as u8));
    std::fs::write(to, out).unwrap();
    eprintln!("{} corners in {} cubes, {} dots of ground", spots.len(), at.len(), ground.len());
}

/// A key comes back out of the block order as it went in (tools/look_light.py).
#[test]
fn keys_of_large_maps_come_back() {
    for (way, y, z, x) in [(0u32, 0u32, 0u32, 0u32), (5, 511, 1023, 1023), (3, 129, 700, 37), (1, 384, 16, 1008)] {
        let block = (z >> 4) << 26 | (x >> 4) << 20 | way << 17 | y << 8 | (z & 15) << 4 | x & 15;
        assert_eq!(Open::unblock(block), ((way * 512 + y) * 1024 + z) * 1024 + x);
    }
}
