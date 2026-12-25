//! Triangles with normals, for things that are built in code. What moves is
//! stamped into one mesh a frame: the world's shader takes normals as they
//! are, so they have to be turned here.
use super::super::*;

#[derive(Default, Clone)]
pub struct Geo {
    pub v: Vec<Vertex>,
    pub i: Vec<u16>,
    /// what the next corners are made of, for the shader of the arenas:
    /// 0, or a `Mat` + 2. Added to the roughness.
    pub kind: f32,
}

pub fn rgb(r: f32, g: f32, b: f32) -> Color {
    Color::new(r, g, b, 1.0)
}

pub fn mul(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.0), (c.g * k).min(1.0), (c.b * k).min(1.0), c.a)
}

/// The same, seen through.
pub fn fade(c: Color, a: f32) -> Color {
    Color { a: c.a * a, ..c }
}

/// Where points of a plane are on its texture, m.
fn on_plane<const N: usize>(p: [Vec3; N], n: Vec3) -> [Vec2; N] {
    let t = if n.y.abs() > 0.95 { Vec3::X } else { Vec3::Y.cross(n).normalize_or(Vec3::X) };
    p.map(|q| vec2(q.dot(t), q.dot(t.cross(n))))
}

impl Geo {
    pub fn vert(&mut self, p: Vec3, uv: Vec2, c: Color, n: Vec3, rough: f32) -> u16 {
        let mut v = Vertex::new2(p, uv, c);
        v.normal = n.extend(rough + self.kind);
        self.v.push(v);
        (self.v.len() - 1) as u16
    }

    pub fn tri(&mut self, p: [Vec3; 3], c: Color, rough: f32) {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y);
        let uv = on_plane(p, n);
        let [a, b, d] = ::std::array::from_fn(|i| self.vert(p[i], uv[i], c, n, rough));
        self.i.extend([a, b, d]);
    }

    /// Corners in order around it; the normal is on the side from which they
    /// run anticlockwise.
    pub fn quad(&mut self, p: [Vec3; 4], c: Color, rough: f32) {
        let (e, f) = (p[1] - p[0], p[3] - p[0]);
        let n = e.cross(f).normalize_or(Vec3::Y);
        let uv = if n.y > 0.95 && e.length().min(f.length()) > 1.0 {
            on_plane(p, n)
        } else {
            // the grain runs along the longer side
            let long = if e.length_squared() > f.length_squared() { e } else { f }.normalize_or(Vec3::X);
            let from = p[0].dot(vec3(0.37, 0.71, 0.53));
            p.map(|q| vec2((q - p[0]).dot(long) + from, (q - p[0]).dot(n.cross(long)) + from * 1.7))
        };
        self.quad_uv(p, uv, c, rough);
    }

    pub fn quad_uv(&mut self, p: [Vec3; 4], uv: [Vec2; 4], c: Color, rough: f32) {
        let n = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or(Vec3::Y);
        let k: [u16; 4] = std::array::from_fn(|i| self.vert(p[i], uv[i], c, n, rough));
        self.i.extend([k[0], k[1], k[2], k[0], k[2], k[3]]);
    }

    /// A box of half size `h` in the space of `m`.
    pub fn cube(&mut self, m: Mat4, h: Vec3, c: Color, rough: f32) {
        for (n, u) in [(Vec3::X, Vec3::Y), (Vec3::NEG_X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::NEG_Y, Vec3::Z), (Vec3::Z, Vec3::Y), (Vec3::NEG_Z, Vec3::Y)] {
            let r = u.cross(n);
            let p = |a: f32, b: f32| m.transform_point3((n + r * a + u * b) * h);
            self.quad([p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0)], c, rough);
        }
    }

    pub fn block(&mut self, at: Vec3, h: Vec3, yaw: f32, c: Color) {
        self.cube(Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), at), h, c, 0.8);
    }

    /// From `a` to `b`, with closed ends.
    pub fn tube(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, sides: usize, c: Color, rough: f32) {
        let d = (b - a).normalize_or(Vec3::Y);
        let u = d.any_orthonormal_vector();
        let w = d.cross(u);
        let first = self.v.len() as u16;
        for k in 0..=sides {
            let (s, co) = (k as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
            let n = u * co + w * s;
            let round = k as f32 / sides as f32 * std::f32::consts::TAU * ra.max(rb) + a.x;
            self.vert(a + n * ra, vec2(a.y, round), c, n, rough);
            self.vert(b + n * rb, vec2(a.y + a.distance(b), round), c, n, rough);
        }
        for k in 0..sides as u16 {
            let i = first + k * 2;
            self.i.extend([i, i + 1, i + 3, i, i + 3, i + 2]);
        }
        for (p, r, n) in [(a, ra, -d), (b, rb, d)] {
            if r < 0.004 {
                continue;
            }
            let mid = self.vert(p, Vec2::ZERO, c, n, rough);
            for k in 0..=sides {
                let (s, co) = (k as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
                self.vert(p + (u * co + w * s) * r, Vec2::ZERO, c, n, rough);
            }
            for k in 1..=sides as u16 {
                self.i.extend([mid, mid + k, mid + k + 1]);
            }
        }
    }

    /// A skin over closed rings of as many points each, smooth along and
    /// around; `col` by ring and point. Both ends are closed.
    pub fn skin(&mut self, rings: &[Vec<Vec3>], rough: f32, col: impl Fn(usize, usize) -> Color) {
        let n = rings[0].len();
        let first = self.v.len() as u16;
        let mid = |r: &Vec<Vec3>| r.iter().sum::<Vec3>() / n as f32;
        for (r, ring) in rings.iter().enumerate() {
            let (prev, next) = (&rings[r.saturating_sub(1)], &rings[(r + 1).min(rings.len() - 1)]);
            for k in 0..=n {
                let k0 = k % n;
                let along = next[k0] - prev[k0];
                let around = ring[(k0 + 1) % n] - ring[(k0 + n - 1) % n];
                let mut nn = around.cross(along).normalize_or(Vec3::Y);
                if nn.dot(ring[k0] - mid(ring)) < 0.0 {
                    nn = -nn;
                }
                self.vert(ring[k0], Vec2::ZERO, col(r, k0), nn, rough);
            }
        }
        let w = n as u16 + 1;
        for r in 0..rings.len() as u16 - 1 {
            for k in 0..n as u16 {
                let i = first + r * w + k;
                self.i.extend([i, i + 1, i + w + 1, i, i + w + 1, i + w]);
            }
        }
        for (r, out) in [(0, 1), (rings.len() - 1, rings.len() - 2)] {
            let c = mid(&rings[r]);
            let nn = (c - mid(&rings[out])).normalize_or(Vec3::Z);
            let m = self.vert(c, Vec2::ZERO, col(r, 0), nn, rough);
            for k in 0..=n {
                self.vert(rings[r][k % n], Vec2::ZERO, col(r, k % n), nn, rough);
            }
            for k in 1..=n as u16 {
                self.i.extend([m, m + k, m + k + 1]);
            }
        }
    }

    pub fn ball(&mut self, at: Vec3, r: Vec3, rings: usize, c: impl Fn(Vec3) -> Color, rough: f32) {
        let first = self.v.len() as u16;
        let sides = rings * 2;
        for i in 0..=rings {
            let (s, y) = (i as f32 / rings as f32 * std::f32::consts::PI).sin_cos();
            for k in 0..=sides {
                let (a, b) = (k as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
                let n = vec3(a * s, y, b * s);
                self.vert(at + n * r, Vec2::ZERO, c(n), (n / r).normalize_or(Vec3::Y), rough);
            }
        }
        let w = sides as u16 + 1;
        for i in 0..rings as u16 {
            for k in 0..sides as u16 {
                let a = first + i * w + k;
                self.i.extend([a, a + 1, a + w + 1, a, a + w + 1, a + w]);
            }
        }
    }

    /// Another one at a place of its own, without mirroring or skewing.
    pub fn stamp(&mut self, g: &Geo, m: Mat4, tint: Option<Color>) {
        if self.v.len() + g.v.len() > 65_000 {
            return;
        }
        let first = self.v.len() as u16;
        // all models are only turned and scaled evenly, so one factor does
        // for all normals
        let even = 1.0 / m.x_axis.truncate().length().max(1e-6);
        self.v.extend(g.v.iter().map(|v| {
            let mut v = *v;
            v.position = m.transform_point3(v.position);
            v.normal = (m.transform_vector3(v.normal.truncate()) * even).extend(v.normal.w);
            // white with an alpha of 254 stands for the colour of the owner
            if let Some(t) = tint.filter(|_| v.color[3] == PAINT) {
                let k = v.color[0] as f32;
                v.color = [(t.r * k) as u8, (t.g * k) as u8, (t.b * k) as u8, 255];
            }
            v
        }));
        self.i.extend(g.i.iter().map(|i| i + first));
    }

    /// All of it at another place.
    pub fn moved(mut self, m: Mat4) -> Geo {
        if m != Mat4::IDENTITY {
            for v in &mut self.v {
                v.position = m.transform_point3(v.position);
                v.normal = m.transform_vector3(v.normal.truncate()).extend(v.normal.w);
            }
        }
        self
    }

    /// The same in place.
    pub fn turn(&mut self, m: Mat4) {
        if m != Mat4::IDENTITY {
            *self = std::mem::take(self).moved(m);
        }
    }

    /// A round spot that looks along `n`.
    pub fn disc(&mut self, p: Vec3, n: Vec3, r: f32, mid: Color, rim: Color) {
        if self.v.len() > 64_000 {
            return;
        }
        let x = n.any_orthonormal_vector() * r;
        let y = n.cross(x);
        let i = self.vert(p, Vec2::ZERO, mid, Vec3::Y, 0.9);
        for k in 0..12u16 {
            let (s, c) = (k as f32 / 12.0 * std::f32::consts::TAU).sin_cos();
            self.vert(p + x * c + y * s, Vec2::ZERO, rim, Vec3::Y, 0.9);
            self.i.extend([i, i + 1 + k, i + 1 + (k + 1) % 12]);
        }
    }

    /// A flat ring on the ground.
    pub fn ring(&mut self, p: Vec3, r: f32, wide: f32, c: Color) {
        let first = self.v.len() as u16;
        for k in 0..=32 {
            let (s, co) = (k as f32 / 32.0 * std::f32::consts::TAU).sin_cos();
            for r in [r - wide, r] {
                self.vert(p + vec3(s, 0.0, co) * r, Vec2::ZERO, c, Vec3::Y, 0.9);
            }
        }
        for k in 0..32u16 {
            let i = first + k * 2;
            self.i.extend([i, i + 1, i + 3, i, i + 3, i + 2]);
        }
    }

    /// `per_m`: how often the texture is repeated on a metre.
    pub fn mesh(mut self, texture: Option<Texture2D>, per_m: f32) -> Mesh {
        for v in &mut self.v {
            v.uv *= per_m;
        }
        Mesh { vertices: self.v, indices: self.i, texture }
    }

    pub fn clear(&mut self) {
        self.v.clear();
        self.i.clear();
    }
}

/// Alpha of vertices that take the tint of `stamp`.
const PAINT: u8 = 254;

/// As bright as this, in the colour of the owner.
pub fn paint(k: f32) -> Color {
    Color::new(k, k, k, (PAINT as f32 + 0.5) / 255.0)
}
