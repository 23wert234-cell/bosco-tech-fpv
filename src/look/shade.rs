//! Light worked out once: a picture of what the sun sees, and how much open
//! sky every corner and every patch of the ground has.
use super::kit::v3;
use super::*;

/// Steps of depth for a metre in the wide picture of the sun.
pub const DEEP: f32 = 0.25;

pub struct Sky {
    tris: Vec<[Vec3; 3]>,
    /// (first triangle, uv) of leaves: they let light through
    leaves: Vec<([Vec3; 3], [Vec2; 3])>,
    alpha: Vec<u8>,
    alpha_w: usize,
    at: Vec<(Vec3, Vec3, bool)>,
    /// dots of the squares of ground, how many along a side, and their colours
    spots: Vec<(Vec<(Vec3, Vec3)>, usize, Vec<u8>)>,
    /// light of the sky per corner of the kit, and the ground's pictures with it in a
    pub of: Vec<u8>,
    pub air: Vec<Vec<u8>>,
    /// low and high corner of the map
    all: (Vec3, Vec3),
}

/// Depths seen along `d` (towards the light) over the box lo..hi.
struct Seen {
    n: usize,
    u: Vec4,
    v: Vec4,
    w: Vec4,
    z: Vec<f32>,
}

impl Seen {
    fn new(d: Vec3, lo: Vec3, hi: Vec3, n: usize) -> Seen {
        let u = if d.y > 0.999 { Vec3::X } else { d.cross(Vec3::Y).normalize() };
        let v = u.cross(d).normalize();
        let span = |a: Vec3| (0..8).map(|k| v3(if k & 1 > 0 { hi.x } else { lo.x }, if k & 2 > 0 { hi.y } else { lo.y }, if k & 4 > 0 { hi.z } else { lo.z }).dot(a)).fold((f32::MAX, f32::MIN), |r, x| (r.0.min(x), r.1.max(x)));
        let (a, b, c) = (span(u), span(v), span(d));
        let k = (n as f32 - 8.0) / (a.1 - a.0).max(b.1 - b.0);
        Seen { n, u: (u * k).extend(4.0 - a.0 * k), v: (v * k).extend(4.0 - b.0 * k), w: d.extend(1.0 - c.0), z: vec![0.0; n * n] }
    }

    fn on(&self, p: Vec3) -> Vec3 {
        let q = p.extend(1.0);
        v3(q.dot(self.u), q.dot(self.v), q.dot(self.w))
    }

    fn fill(&mut self, t: [Vec3; 3], open: impl Fn(f32, f32) -> bool) {
        let [a, b, c] = t.map(|p| self.on(p));
        let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
        if area.abs() < 1e-6 {
            return;
        }
        let n = self.n as f32;
        let (lo, hi) = (a.min(b).min(c), a.max(b).max(c));
        if hi.x < 0.0 || hi.y < 0.0 || lo.x >= n || lo.y >= n {
            return;
        }
        let k = 1.0 / area;
        for y in lo.y.max(0.0) as usize..=(hi.y.min(n - 1.0) as usize) {
            let py = y as f32 + 0.5;
            for x in lo.x.max(0.0) as usize..=(hi.x.min(n - 1.0) as usize) {
                let px = x as f32 + 0.5;
                let i = ((b.x - px) * (c.y - py) - (c.x - px) * (b.y - py)) * k;
                let j = ((c.x - px) * (a.y - py) - (a.x - px) * (c.y - py)) * k;
                if i >= 0.0 && j >= 0.0 && i + j <= 1.0 && open(i, j) {
                    let z = a.z * i + b.z * j + c.z * (1.0 - i - j);
                    let o = &mut self.z[y * self.n + x];
                    *o = o.max(z);
                }
            }
        }
    }
}

impl Sky {
    pub fn new(s: &Scene) -> Sky {
        let k = &s.kit;
        let mut tris: Vec<[Vec3; 3]> = Vec::with_capacity(k.t.len());
        let mut leaves = Vec::new();
        for t in &k.t {
            let r = k.reach[t.reach as usize];
            let far = r.0 > 0.0 && !(r.1 == f32::MAX && t.mat == Mat::Plants);
            if far || r.1 < 55.0 || t.mat == Mat::Glass {
                continue;
            }
            let p = t.i.map(|i| k.v[i as usize].position);
            if t.mat == Mat::Plants {
                // (the far shape of a tree stands in only where there is no near one)
                if r.0 == 0.0 || t.reach == kit::WOOD {
                    leaves.push((p, t.i.map(|i| k.v[i as usize].uv)));
                }
            } else {
                tris.push(p);
            }
        }
        let squares = s.ground.all();
        for (q, g) in squares.iter().enumerate() {
        for j in (0..g.n).step_by(2) {
            for i in (0..g.n).step_by(2) {
                let p = g.corner(i + 1, j + 1);
                if q > 0 && !std::ptr::eq(s.ground.of(p.x, p.z), *g) {
                    continue;
                }
                let q = [g.corner(i, j), g.corner(i, j + 2), g.corner(i + 2, j), g.corner(i + 2, j + 2)];
                tris.push([q[0], q[1], q[2]]);
                tris.push([q[2], q[1], q[3]]);
            }
        }
        }
        for g in &squares {
            tris.extend(g.lids.iter().flat_map(|l| l.tris(g)));
        }
        let all = tris.iter().flatten().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |b, p| (b.0.min(*p), b.1.max(*p)));
        let a = picture(dir(), "plants_a");
        let at = k.v.iter().map(|v| (v.position, v.normal.truncate(), false)).collect();
        let spots = squares.iter().map(|g| {
            let n = g.air_n;
            let c = g.n as f32 * g.cell / n as f32;
            ((0..n * n).map(|k| {
                let (x, z) = (g.lo.x + ((k % n) as f32 + 0.5) * c, g.lo.y + ((k / n) as f32 + 0.5) * c);
                let (_, i, j) = g.index(x, z);
                let lid = g.lids.iter().find_map(|l| l.at(g, x, z));
                (v3(x, lid.unwrap_or_else(|| s.ground.at(x, z)), z), if lid.is_some() { Vec3::Y } else { g.normal(i, j, 1) })
            }).collect(), n, g.air.clone())
        }).collect();
        Sky { tris, leaves, alpha: a.bytes.iter().step_by(4).copied().collect(), alpha_w: a.width as usize, at, spots, of: Vec::new(), air: Vec::new(), all }
    }

    fn look(&self, d: Vec3, lo: Vec3, hi: Vec3, n: usize) -> Seen {
        let mut s = Seen::new(d, lo, hi, n);
        for t in &self.tris {
            s.fill(*t, |_, _| true);
        }
        let w = self.alpha_w;
        for (t, uv) in &self.leaves {
            s.fill(*t, |i, j| {
                let q = uv[0] * i + uv[1] * j + uv[2] * (1.0 - i - j);
                let (x, y) = ((q.x * w as f32) as usize, (q.y * w as f32) as usize);
                self.alpha.get(y.min(w - 1) * w + x.min(w - 1)).is_some_and(|a| *a > 100)
            });
        }
        s
    }

    /// The picture the shader reads: two neighbours in each dot, `sharp` in
    /// its upper half and the whole map below. And the axes of both.
    pub fn sun(&self, sun: Vec3, (lo, hi): (Vec3, Vec3), n: usize) -> (Image, [Vec4; 4]) {
        let d = sun.normalize();
        let s = [(lo, hi), self.all];
        let s = places::spread(&s, |b| self.look(d, b.0, b.1, n));
        let mut bytes = vec![0u8; n * n * 8];
        let two = |z: f32| {
            let z = z.clamp(0.0, 254.99);
            [z as u8, (z.fract() * 255.0) as u8]
        };
        for (h, s) in s.iter().enumerate() {
            let k = if h == 0 { 1.0 } else { DEEP };
            for y in 0..n {
                for x in 0..n {
                    let (a, b) = (two(s.z[y * n + x] * k), two(s.z[y * n + (x + 1).min(n - 1)] * k));
                    bytes[((h * n + y) * n + x) * 4..][..4].copy_from_slice(&[a[0], a[1], b[0], b[1]]);
                }
            }
        }
        let (a, b) = (&s[0], &s[1]);
        let f = Vec4::new(b.u.truncate().length() / a.u.truncate().length(), b.u.w, b.v.w, b.w.w * DEEP);
        (Image { bytes, width: n as u16, height: 2 * n as u16 }, [a.u, a.v, a.w, f])
    }

    /// Open sky from `count` directions, high ones more often.
    pub fn open(&mut self, count: usize, (lo, hi): (Vec3, Vec3)) {
        let dirs: Vec<Vec3> = (0..count).map(|k| {
            let u = (k as f32 + 0.5) / count as f32;
            let (s, c) = (k as f32 * 2.399_963).sin_cos();
            let y = (1.0 - u * 0.96).sqrt();
            let r = (1.0 - y * y).sqrt();
            v3(c * r, y, s * r)
        }).collect();
        let part = |d: &Vec3| {
            // close to the works in small dots, elsewhere in large ones
            let near = self.look(*d, lo, hi, 1024);
            let wide = self.look(*d, self.all.0, self.all.1, 2048);
            let free = |p: Vec3, n: Vec3, off: f32| {
                let inside = p.cmpge(lo).all() && p.cmple(hi).all();
                let (s, k) = if inside { (&near, 1.0) } else { (&wide, 3.2) };
                let q = s.on(p + n * off * k);
                let m = s.n as f32 - 1.0;
                if q.x < 0.0 || q.y < 0.0 || q.x > m || q.y > m {
                    return true;
                }
                s.z[q.y as usize * s.n + q.x as usize] < q.z + 0.12 * k
            };
            let a: Vec<u8> = self.at.iter().map(|(p, n, _)| {
                // leaves take light from all sides, walls from in front
                (n.dot(*d) > 0.0 && free(*p, *n, 0.28)) as u8
            }).collect();
            let b: Vec<Vec<u8>> = self.spots.iter().map(|s| s.0.iter().map(|(p, n)| free(*p, *n, 0.12) as u8).collect()).collect();
            (a, b)
        };
        let (mut sum, mut all) = (vec![0.0f32; self.at.len()], vec![0.0f32; self.at.len()]);
        let mut spot: Vec<Vec<f32>> = self.spots.iter().map(|s| vec![0.0f32; s.0.len()]).collect();
        for some in dirs.chunks(12) {
            let seen = places::spread(some, part);
            for (d, (a, b)) in some.iter().zip(seen) {
                for (k, a) in a.iter().enumerate() {
                    let w = self.at[k].1.dot(*d).max(0.0);
                    all[k] += w;
                    sum[k] += w * *a as f32;
                }
                for (spot, b) in spot.iter_mut().zip(b) {
                    spot.iter_mut().zip(b).for_each(|(s, b)| *s += b as f32);
                }
            }
        }
        self.of = sum.iter().zip(&all).map(|(s, a)| if *a > 0.02 { (s / a * 230.0 + 25.0) as u8 } else { 110 }).collect();
        for ((_, n, color), mut soft) in std::mem::take(&mut self.spots).into_iter().zip(spot) {
            // directions are few: smooth out their edges
            for _ in 0..2 {
                let was = soft.clone();
                for y in 1..n - 1 {
                    for x in 1..n - 1 {
                        let k = y * n + x;
                        soft[k] = (was[k] * 4.0 + (was[k - 1] + was[k + 1] + was[k - n] + was[k + n]) * 2.0 + was[k - n - 1] + was[k - n + 1] + was[k + n - 1] + was[k + n + 1]) / 16.0;
                    }
                }
            }
            let mut color = color;
            for (c, s) in color.chunks_exact_mut(4).zip(&soft) {
                c[3] = (18.0 + 237.0 * s / count as f32) as u8;
            }
            self.air.push(color);
        }
    }

    /// Corner of the ground: share of the second material in a, how wet in b.
    pub fn ground(&self, g: &Ground, i: usize, j: usize, step: usize, most: u8) -> Vertex {
        let k = g.kind[j * (g.n + 1) + i];
        let mut v = Vertex::new2(g.corner(i, j), Vec2::ZERO, WHITE);
        let far = |s: f32, k: f32| places::noise2(v.position.x / s, v.position.z / s, k);
        v.color = [((0.545 + 0.20 * far(9.0, 21.0) + 0.16 * far(2.2, 22.0) + 0.1 * far(27.0, 23.0)).clamp(0.0, 1.0) * 255.0) as u8, 255, k.2, if most == CLIFF { 255 } else if k.0 == most { k.1 } else { 0 }];
        v.normal = g.normal(i, j, step.max(1)).extend(1.0);
        v
    }
}
