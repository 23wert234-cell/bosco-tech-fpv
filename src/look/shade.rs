//! Light worked out once: a picture of what the sun sees, and how much open
//! sky every corner and every patch of the ground has.
use super::kit::v3;
use super::*;

const S: usize = 1024;

pub struct Sky {
    tris: Vec<[Vec3; 3]>,
    /// (first triangle, uv) of leaves: they let light through
    leaves: Vec<([Vec3; 3], [Vec2; 3])>,
    alpha: Vec<u8>,
    alpha_w: usize,
    at: Vec<(Vec3, Vec3, bool)>,
    spots: Vec<(Vec3, Vec3)>,
    color: Vec<u8>,
    /// light of the sky per corner of the kit, and the ground's picture with it in a
    pub of: Vec<u8>,
    pub air: Vec<u8>,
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
                if r.0 == 0.0 {
                    leaves.push((p, t.i.map(|i| k.v[i as usize].uv)));
                }
            } else {
                tris.push(p);
            }
        }
        let g = &s.ground;
        for j in (0..g.n).step_by(2) {
            for i in (0..g.n).step_by(2) {
                let q = [g.corner(i, j), g.corner(i, j + 2), g.corner(i + 2, j), g.corner(i + 2, j + 2)];
                tris.push([q[0], q[1], q[2]]);
                tris.push([q[2], q[1], q[3]]);
            }
        }
        let a = picture(dir(), "plants_a");
        let at = k.v.iter().map(|v| (v.position, v.normal.truncate(), false)).collect();
        let n = g.n * 2;
        let spots = (0..n * n).map(|k| {
            let (x, z) = (g.lo.x + (k % n) as f32 * 0.25 + 0.125, g.lo.y + (k / n) as f32 * 0.25 + 0.125);
            (v3(x, g.at(x, z), z), g.normal((k % n) / 2, (k / n) / 2, 1))
        }).collect();
        Sky { tris, leaves, alpha: a.bytes.iter().step_by(4).copied().collect(), alpha_w: a.width as usize, at, spots, color: g.air.clone(), of: Vec::new(), air: Vec::new() }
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

    /// The picture the shader reads: two neighbours in each dot. And its axes.
    pub fn sun(&self, sun: Vec3, (lo, hi): (Vec3, Vec3), n: usize) -> (Image, [Vec4; 3]) {
        let s = self.look(sun.normalize(), lo, hi, n);
        let mut bytes = vec![0u8; n * n * 4];
        let two = |z: f32| {
            let z = z.clamp(0.0, 254.99);
            [z as u8, (z.fract() * 255.0) as u8]
        };
        for y in 0..n {
            for x in 0..n {
                let (a, b) = (two(s.z[y * n + x]), two(s.z[y * n + (x + 1).min(n - 1)]));
                bytes[(y * n + x) * 4..][..4].copy_from_slice(&[a[0], a[1], b[0], b[1]]);
            }
        }
        (Image { bytes, width: n as u16, height: n as u16 }, [s.u, s.v, s.w])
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
            let s = self.look(*d, lo, hi, S);
            let free = |p: Vec3, n: Vec3, off: f32| {
                let q = s.on(p + n * off);
                let m = S as f32 - 1.0;
                if q.x < 0.0 || q.y < 0.0 || q.x > m || q.y > m {
                    return true;
                }
                s.z[q.y as usize * S + q.x as usize] < q.z + 0.12
            };
            let a: Vec<u8> = self.at.iter().map(|(p, n, _)| {
                // leaves take light from all sides, walls from in front
                (n.dot(*d) > 0.0 && free(*p, *n, 0.28)) as u8
            }).collect();
            let b: Vec<u8> = self.spots.iter().map(|(p, n)| free(*p, *n, 0.12) as u8).collect();
            (a, b)
        };
        let (mut sum, mut all) = (vec![0.0f32; self.at.len()], vec![0.0f32; self.at.len()]);
        let mut spot = vec![0.0f32; self.spots.len()];
        for some in dirs.chunks(12) {
            let seen = places::spread(some, part);
            for (d, (a, b)) in some.iter().zip(seen) {
                for (k, a) in a.iter().enumerate() {
                    let w = self.at[k].1.dot(*d).max(0.0);
                    all[k] += w;
                    sum[k] += w * *a as f32;
                }
                spot.iter_mut().zip(b).for_each(|(s, b)| *s += b as f32);
            }
        }
        self.of = sum.iter().zip(&all).map(|(s, a)| if *a > 0.02 { (s / a * 230.0 + 25.0) as u8 } else { 110 }).collect();
        let n = (self.spots.len() as f32).sqrt() as usize;
        // directions are few: smooth out their edges
        let mut soft = spot.clone();
        for _ in 0..2 {
            let was = soft.clone();
            for y in 1..n - 1 {
                for x in 1..n - 1 {
                    let k = y * n + x;
                    soft[k] = (was[k] * 4.0 + (was[k - 1] + was[k + 1] + was[k - n] + was[k + n]) * 2.0 + was[k - n - 1] + was[k - n + 1] + was[k + n - 1] + was[k + n + 1]) / 16.0;
                }
            }
        }
        self.air = std::mem::take(&mut self.color);
        for (c, s) in self.air.chunks_exact_mut(4).zip(&soft) {
            c[3] = (18.0 + 237.0 * s / count as f32) as u8;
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
