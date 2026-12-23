//! What buildings look like: every solid box of a map gets a material and,
//! where it is a building, rows of windows of a kind that suits the place.
//! The boxes themselves stay as they are, collisions depend on them: windows,
//! doors, sills, dirt and rust are all worked out in the shader, with a depth
//! that is only seen, and fade into an even tone far away.
//!
//! A vertex carries its box's part of that in the normal: the length is the
//! kind of wall, `w` counts the windows and has a number of its own.
use super::*;

/// surface photos, assets/surface/<name>.jpg, and metres per repeat
const SURFACES: [(&str, f32); 8] =
    [("concrete", 4.2), ("brick", 1.9), ("steel", 2.6), ("plaster", 3.4), ("stone", 2.7), ("planks", 1.7), ("gravel", 3.2), ("rock", 6.0)];
const CONCRETE: usize = 0;
const BRICK: usize = 1;
const STEEL: usize = 2;
const PLASTER: usize = 3;
const STONE: usize = 4;
const PLANKS: usize = 5;
const GRAVEL: usize = 6;
pub const ROCK: usize = 7;

/// Kinds of windows; the shader has the same numbers.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look {
    Bare = 0,
    Home = 1,
    Works = 2,
    Office = 3,
    Ruin = 4,
    Slit = 5,
    Shed = 6,
    Glass = 7,
    Town = 8,
    Crate = 9,
    Roof = 10,
}

impl Look {
    /// width of a bay and height of a floor in metres, as in the shader
    fn grid(self) -> (f32, f32) {
        match self {
            Look::Home => (2.8, 3.0),
            Look::Works => (4.2, 4.5),
            Look::Office => (1.6, 3.4),
            Look::Ruin => (3.2, 3.3),
            Look::Slit => (4.4, 4.6),
            Look::Shed => (3.0, 4.8),
            Look::Glass => (1.4, 3.2),
            Look::Town => (2.2, 3.2),
            _ => (1.0, 1.0),
        }
    }
}

/// What people built in a world.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Works,
    Ruin,
    Homes,
    City,
    Castle,
    Temple,
}

fn place_of(world: &str) -> Place {
    match world {
        "MegaBando" | "Rudersdorf" | "OderTwins" | "Forges" => Place::Ruin,
        "Paris" | "Alizol" | "Luminy" | "ChinaRace" => Place::City,
        "SanCarlo" | "WinterMood" | "Bardwell" | "61RA" | "SpecialBeef" | "Fjordland" | "Stadium" => Place::Homes,
        "AlpineRide" | "Disney" => Place::Castle,
        "DesertLostTemple" => Place::Temple,
        _ => Place::Works,
    }
}

pub struct Skin {
    pub mat: usize,
    pub tint: [f32; 3],
}

/// The map data knows a dozen colours, one per material; trims and plinths are
/// darker shades of them.
fn skin(c: Vec3, sz: Vec3, col: Color, world: &str) -> Skin {
    let place = place_of(world);
    // what stands together looks alike
    let h = vn_hash((c.x / 38.0).floor(), (c.z / 38.0).floor(), 3.3);
    let own = vn_hash(c.x * 0.31, c.z * 0.23, 7.7);
    let lum = col.r * 0.3 + col.g * 0.59 + col.b * 0.11;
    let (rb, br) = (col.r / col.b.max(0.01), col.b / col.r.max(0.01));
    let flat = sz.y < 1.3 && sz.x.min(sz.z) > 2.0;
    let of = |mat: usize, t: [f32; 3], full: f32| {
        let k = (lum / full).clamp(0.62, 1.12) * (0.93 + 0.14 * own);
        Skin { mat, tint: t.map(|v| (v * k).min(1.0)) }
    };
    let pick = |l: &[[f32; 3]]| l[((h * l.len() as f32) as usize).min(l.len() - 1)];
    let grey = [0.97, 0.98, 0.98];
    // bright signal colours of the freestyle rings and pylons stay
    let sat = col.r.max(col.g).max(col.b) - col.r.min(col.g).min(col.b);
    if sat > 0.45 && !(1.9..4.0).contains(&rb) {
        return Skin { mat: STEEL, tint: [col.r, col.g, col.b].map(|v| (v * 1.35).min(1.0)) };
    }
    if rb > 2.45 {
        return match place {
            Place::Temple => of(STONE, [1.0, 0.78, 0.64], 0.40),
            _ if col.r < 0.55 && lum > 0.30 => of(STEEL, [0.80, 0.52, 0.38], 0.33),
            _ => of(BRICK, [1.0, 0.96, 0.92], 0.40),
        };
    }
    if rb > 1.85 {
        return match place {
            Place::Temple => of(STONE, [0.95, 0.80, 0.66], 0.37),
            _ => of(PLANKS, pick(&[[1.0, 0.94, 0.86], [0.86, 0.78, 0.70], [0.98, 0.86, 0.72]]), 0.37),
        };
    }
    if rb > 1.38 {
        return of(STONE, [1.0, 0.97, 0.92], 0.69);
    }
    if br > 1.10 {
        let dark = lum < 0.35;
        if flat {
            return of(CONCRETE, if dark { [0.62, 0.63, 0.65] } else { grey }, if dark { 0.30 } else { 0.46 });
        }
        return match place {
            Place::Temple => of(STONE, [0.88, 0.78, 0.68], 0.42),
            Place::Castle => of(STONE, [0.72, 0.80, 0.98], 0.46),
            Place::City if world == "Paris" => of(PLASTER, pick(&[[1.0, 0.95, 0.84], [0.98, 0.92, 0.80], [0.94, 0.91, 0.84]]), 0.46),
            Place::City if !dark => of(CONCRETE, pick(&[grey, [1.0, 0.97, 0.90], [0.88, 0.91, 0.94]]), 0.46),
            Place::Homes if !dark => of(PLASTER, pick(&[[0.96, 0.94, 0.88], [0.92, 0.86, 0.74], [0.88, 0.89, 0.90]]), 0.46),
            _ if br > 1.5 => of(STEEL, pick(&[[0.52, 0.66, 0.80], [0.60, 0.70, 0.74], [0.50, 0.60, 0.66]]), 0.29),
            _ if dark => of(STEEL, [0.60, 0.61, 0.63], 0.31),
            _ => of(STEEL, pick(&[[0.92, 0.93, 0.92], [0.84, 0.88, 0.84], [0.98, 0.93, 0.82]]), 0.46),
        };
    }
    if col.g > col.r * 1.25 {
        return of(STEEL, [0.46, 0.66, 0.62], 0.35);
    }
    let light = lum > 0.60;
    let full = if light { 0.66 } else { 0.54 };
    if flat {
        return of(CONCRETE, grey, full);
    }
    match place {
        Place::Temple => of(STONE, [1.0, 0.95, 0.88], full),
        Place::Castle => of(STONE, [0.80, 0.86, 1.0], full),
        Place::Ruin if world == "Forges" && h > 0.45 => of(BRICK, [0.94, 0.88, 0.84], full),
        Place::Ruin => of(CONCRETE, pick(&[[0.96, 0.95, 0.90], [0.86, 0.87, 0.84], [1.0, 0.96, 0.88]]), full),
        Place::Works if h > 0.62 => of(BRICK, [1.0, 0.94, 0.90], full),
        Place::Works => of(CONCRETE, pick(&[[1.0, 0.98, 0.93], [0.90, 0.92, 0.93]]), full),
        Place::City | Place::Homes => {
            let t = pick(&[[1.0, 0.96, 0.86], [0.98, 0.86, 0.68], [0.95, 0.94, 0.92], [0.94, 0.78, 0.66], [0.90, 0.92, 0.88]]);
            of(PLASTER, t, full)
        }
    }
}

/// The windows of a box.
fn look(c: Vec3, sz: Vec3, s: &Skin, world: &str) -> Look {
    let place = place_of(world);
    let h = vn_hash((c.x / 38.0).floor() + 5.0, (c.z / 38.0).floor(), 9.1);
    if s.mat == PLANKS && (sz.x - sz.z).abs() < 0.3 && sz.y < 3.0 && sz.x < 6.0 {
        return Look::Crate;
    }
    if sz.x.min(sz.z) < 3.4 || sz.y < 5.0 {
        return Look::Bare;
    }
    // a tower much taller than wide is a chimney or a silo
    if sz.y > sz.x.max(sz.z) * 5.0 && sz.x.max(sz.z) < 11.0 && s.mat != PLASTER {
        return Look::Bare;
    }
    match (place, s.mat) {
        (_, PLANKS) => if sz.y > 6.0 { Look::Home } else { Look::Bare },
        (_, STEEL) if place == Place::City => Look::Glass,
        (_, STEEL) => if h > 0.35 && sz.y > 6.5 { Look::Shed } else { Look::Bare },
        (Place::Temple | Place::Castle, _) => Look::Slit,
        (Place::Ruin, _) => if h > 0.7 { Look::Works } else { Look::Ruin },
        (Place::Works, _) => Look::Works,
        (Place::City, _) if world == "Paris" => Look::Town,
        (Place::City, _) => if h > 0.4 { Look::Office } else { Look::Home },
        (Place::Homes, _) => Look::Home,
    }
}

/// Meshes by surface.
#[derive(Default)]
pub struct Batches {
    by: [MeshBatch; 8],
}

impl Batches {
    /// Four corners (bottom left, bottom right, top right, top left as
    /// `along` runs) with metres along the wall and above the ground.
    #[allow(clippy::too_many_arguments)]
    fn face(&mut self, mat: usize, p: [Vec3; 4], uv: [Vec2; 4], n: Vec3, col: [Color; 4], look: Look, cols: usize, rows: usize, own: f32) {
        let m = self.by[mat].mesh(4);
        let b = m.vertices.len() as u16;
        let n = n * (1.0 + look as usize as f32 + 16.0 * mat as f32);
        let w = ((own * 15.9) as usize + 16 * rows.min(31) + 512 * cols.min(63)) as f32;
        for k in 0..4 {
            let mut v = Vertex::new2(p[k], uv[k], col[k]);
            v.normal = n.extend(w);
            m.vertices.push(v);
        }
        m.indices.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }

    /// A box of a map. `ground` gives the height of the terrain.
    pub fn solid(&mut self, c: Vec3, h: Vec3, col: Color, world: &str, ground: &dyn Fn(f32, f32) -> f32) {
        let s = skin(c, h * 2.0, col, world);
        let l = look(c, h * 2.0, &s, world);
        self.block(c, h, &s, l, col.a, ground);
    }

    pub fn block(&mut self, c: Vec3, h: Vec3, s: &Skin, l: Look, alpha: f32, ground: &dyn Fn(f32, f32) -> f32) {
        let own = vn_hash(c.x * 0.7, c.z * 0.9 + c.y, 1.9);
        let t = s.tint;
        let sh = |k: f32| Color::new(t[0] * k, t[1] * k, t[2] * k, alpha);
        let (bot, height) = (c.y - h.y, h.y * 2.0);
        let (bw, fh) = l.grid();
        let windows = !matches!(l, Look::Bare | Look::Crate);
        for (n, a, half, out) in [(Vec3::X, Vec3::Z, h.z, h.x), (Vec3::NEG_X, Vec3::Z, h.z, h.x), (Vec3::Z, Vec3::X, h.x, h.z), (Vec3::NEG_Z, Vec3::X, h.x, h.z)] {
            let m = c + n * out;
            let p = [m - a * half - Vec3::Y * h.y, m + a * half - Vec3::Y * h.y, m + a * half + Vec3::Y * h.y, m - a * half + Vec3::Y * h.y];
            let wide = half * 2.0;
            let (look, cols, rows) = if windows && wide > bw + 0.5 {
                // boxes are sunk a metre into the ground
                let rows = ((height - 1.0 - 0.5) / fh).floor().max(0.0) as usize;
                let cols = ((wide - 0.5) / bw).floor() as usize;
                (if rows * cols > 0 { l } else { Look::Bare }, cols, if l == Look::Shed { rows.min(1) } else { rows })
            } else if l == Look::Crate {
                (l, (wide * 10.0) as usize, (height * 10.0) as usize)
            } else {
                (Look::Bare, 0, 0)
            };
            let uv = match look {
                Look::Bare => p.map(|q| vec2(0.0, q.y - ground(q.x, q.z))),
                Look::Crate => [vec2(0.0, 0.0), vec2(wide, 0.0), vec2(wide, height), vec2(0.0, height)],
                _ => {
                    let x0 = (cols as f32 * bw - wide) * 0.5;
                    [vec2(x0, -1.0), vec2(x0 + wide, -1.0), vec2(x0 + wide, height - 1.0), vec2(x0, height - 1.0)]
                }
            };
            // the sky reaches the top of a wall better than its foot
            let foot = if height > 3.0 { 0.84 } else { 0.92 };
            self.face(s.mat, p, uv, n, [sh(foot), sh(foot), sh(1.0), sh(1.0)], look, cols.min(63), rows, own);
        }
        let (x, z) = (Vec3::X * h.x, Vec3::Z * h.z);
        let top = c + Vec3::Y * h.y;
        let big = h.x.min(h.z) > 1.7 && height > 2.6;
        let uv = |p: [Vec3; 4]| p.map(|q| vec2(q.x - c.x + h.x, q.z - c.z + h.z));
        let p = [top - x - z, top + x - z, top + x + z, top - x + z];
        // wide roofs are gravel or felt behind a low edge
        let (mat, col) = match s.mat {
            CONCRETE | BRICK | PLASTER if big => (GRAVEL, Color::new(0.80, 0.80, 0.80, alpha)),
            _ => (s.mat, sh(1.0)),
        };
        let edge = if big && mat != STEEL { Look::Roof } else { Look::Bare };
        self.face(mat, p, if edge == Look::Roof { uv(p) } else { p.map(|_| vec2(0.0, 9.0)) }, Vec3::Y, [col; 4], edge, (h.x * 2.0).min(63.0) as usize, (h.z * 2.0).min(31.0) as usize, own);
        if bot > ground(c.x, c.z) + 0.05 {
            let low = c - Vec3::Y * h.y;
            self.face(s.mat, [low - x + z, low + x + z, low + x - z, low - x - z], [vec2(0.0, 9.0); 4], Vec3::NEG_Y, [sh(0.62); 4], Look::Bare, 0, 0, own);
        }
    }

    /// Rain pipes down the corners of a house: seen, not felt.
    fn pipes(&mut self, c: Vec3, h: Vec3, s: &Skin, ground: &dyn Fn(f32, f32) -> f32) {
        if h.x.min(h.z) < 3.0 || h.y < 3.0 || !matches!(s.mat, BRICK | PLASTER | CONCRETE) {
            return;
        }
        let k = Skin { mat: STEEL, tint: if s.mat == PLASTER { [0.62, 0.60, 0.55] } else { [0.42, 0.42, 0.42] } };
        for (sx, sz) in [(1.0, 1.0), (-1.0, -1.0)] {
            let r = 0.07;
            for at in [Vec3::new(sx * (h.x + r), 0.0, sz * (h.z - 0.35)), Vec3::new(-sx * (h.x - 0.35), 0.0, sz * (h.z + r))] {
                self.block(c + at - Vec3::Y * 0.1, Vec3::new(r, h.y - 0.1, r), &k, Look::Bare, 1.0, ground);
            }
        }
    }

    /// Any smooth body: rock, with the photo laid on from the side it faces.
    pub fn rock(&mut self, v: &[Vertex], idx: &[u16]) {
        let m = self.by[ROCK].mesh(v.len());
        let b = m.vertices.len() as u16;
        m.vertices.extend(v.iter().map(|v| {
            let mut v = *v;
            let n = v.normal.truncate().normalize_or(Vec3::Y) * (1.0 + 16.0 * ROCK as f32);
            v.normal = n.extend(0.0);
            v.uv = vec2(0.0, 9.0);
            v
        }));
        m.indices.extend(idx.iter().map(|i| i + b));
    }

    /// A lump of rock sitting on the ground, for far away.
    pub fn lump(&mut self, c: Vec3, h: Vec3, col: Color) {
        const S: usize = 9;
        let s = vn_hash(c.x * 0.37, c.z * 0.21, 4.4) * 60.0;
        let mut v = Vec::with_capacity(3 * S + 1);
        for (up, out) in [(-0.5f32, 1.0f32), (0.35, 0.88), (0.80, 0.52)] {
            for k in 0..S {
                let (sn, cs) = ((k as f32 + up) / S as f32 * std::f32::consts::TAU).sin_cos();
                let r = out * (0.72 + 0.5 * vnoise2(cs * 1.6 + s, sn * 1.6 + up * 2.0, s));
                let n = Vec3::new(cs / h.x, (0.25 + up.max(0.0)) / h.y, sn / h.z).normalize();
                let y = up * (0.75 + 0.5 * vnoise2(cs * 2.0 - s, sn * 2.0, s + 3.0));
                let mut q = Vertex::new2(c + Vec3::new(cs * r, y, sn * r) * h, Vec2::ZERO, col);
                q.normal = n.extend(0.0);
                v.push(q);
            }
        }
        let mut q = Vertex::new2(c + Vec3::Y * h.y, Vec2::ZERO, col);
        q.normal = Vec4::new(0.0, 1.0, 0.0, 0.0);
        v.push(q);
        let mut i = Vec::new();
        let r = S as u16;
        for ring in 0..2u16 {
            for k in 0..r {
                let (a, b) = (ring * r + k, ring * r + (k + 1) % r);
                i.extend_from_slice(&[a, b, b + r, a, b + r, a + r]);
            }
        }
        for k in 0..r {
            i.extend_from_slice(&[2 * r + k, 2 * r + (k + 1) % r, 3 * r]);
        }
        self.rock(&v, &i);
    }

    /// A house with a gable roof, for the country around the map only: up
    /// there the roof has no box to hit.
    pub fn house(&mut self, c: Vec3, half: Vec3, s: &Skin, l: Look, roof: [f32; 3]) {
        let y0 = c.y - half.y + 2.0;
        self.block(c, half, s, l, 1.0, &|_, _| y0);
        let along = half.x >= half.z;
        let (a, b, ha, hb) = if along { (Vec3::X, Vec3::Z, half.x, half.z) } else { (Vec3::Z, Vec3::X, half.z, half.x) };
        let top = c + Vec3::Y * half.y;
        let rise = Vec3::Y * hb * 0.75;
        let col = Color::new(roof[0], roof[1], roof[2], 1.0);
        let far = [vec2(0.0, 9.0); 4];
        for k in [-1.0, 1.0] {
            let eave = top + b * (k * (hb + 0.5)) - Vec3::Y * 0.4;
            let n = (Vec3::Y + b * (k * 0.75)).normalize();
            self.face(BRICK, [eave - a * (ha + 0.4), eave + a * (ha + 0.4), top + rise + a * (ha + 0.4), top + rise - a * (ha + 0.4)], far, n, [col; 4], Look::Bare, 0, 0, 0.5);
            let g = top + a * (k * ha);
            let w = Color::new(s.tint[0], s.tint[1], s.tint[2], 1.0);
            self.face(s.mat, [g - b * hb, g + b * hb, g + rise, g + rise], far, a * k, [w; 4], Look::Bare, 0, 0, 0.5);
        }
    }

    /// A round brick stack with a dark mouth, `p` its foot.
    pub fn chimney(&mut self, p: Vec3, r: f32, h: f32) {
        const S: usize = 8;
        let far = [vec2(0.0, 9.0); 4];
        let dir = |k: usize| Vec3::new((k as f32 / S as f32 * std::f32::consts::TAU).cos(), 0.0, (k as f32 / S as f32 * std::f32::consts::TAU).sin());
        for k in 0..S {
            let (a, b) = (dir(k), dir(k + 1));
            let n = (a + b).normalize();
            for (y0, y1, k0, k1, c) in [(0.0, 0.94, 1.0, 0.78, 0.95), (0.94, 1.0, 0.86, 0.84, 0.45)] {
                let at = |d: Vec3, y: f32, k: f32| p + d * (r * k) + Vec3::Y * (h * y);
                self.face(BRICK, [at(a, y0, k0), at(b, y0, k0), at(b, y1, k1), at(a, y1, k1)], far, n, [Color::new(c, c * 0.92, c * 0.88, 1.0); 4], Look::Bare, 0, 0, 0.5);
            }
        }
    }

    pub fn finish(self, tex: &Surfaces) -> Vec<Mesh> {
        let of = |(mat, b): (usize, MeshBatch)| {
            b.out.into_iter().map(move |mut m| {
                m.texture = Some(tex.0[mat].clone());
                m
            })
        };
        self.by.into_iter().enumerate().flat_map(of).collect()
    }

    #[cfg(test)]
    pub fn meshes(&self) -> impl Iterator<Item = &Mesh> {
        self.by.iter().flat_map(|b| &b.out)
    }
}

/// Skin and windows of a far building, picked by a number 0..1.
pub fn outer_skin(world: &str, r: f32) -> (Skin, Look) {
    let pick = |l: &[[f32; 3]]| l[((r * 7.3).fract() * l.len() as f32) as usize % l.len()];
    let pale = pick(&[[0.98, 0.95, 0.88], [0.92, 0.88, 0.80], [0.88, 0.90, 0.92], [0.96, 0.84, 0.70]]);
    match place_of(world) {
        Place::City if r > 0.55 => (Skin { mat: STEEL, tint: [0.62, 0.68, 0.74] }, Look::Glass),
        Place::City => (Skin { mat: PLASTER, tint: pale }, if world == "Paris" { Look::Town } else { Look::Office }),
        Place::Works | Place::Ruin if r > 0.5 => (Skin { mat: STEEL, tint: pick(&[[0.80, 0.82, 0.80], [0.56, 0.66, 0.74], [0.86, 0.80, 0.70]]) }, Look::Shed),
        Place::Works | Place::Ruin => (Skin { mat: CONCRETE, tint: [0.92, 0.91, 0.87] }, Look::Works),
        Place::Temple => (Skin { mat: STONE, tint: [1.0, 0.92, 0.82] }, Look::Slit),
        _ => (Skin { mat: PLASTER, tint: pale }, Look::Home),
    }
}

/// The surface photos.
pub struct Surfaces(Vec<Texture2D>);

impl Surfaces {
    /// Starts decoding them; the result finishes on the thread that draws.
    pub fn load() -> impl FnOnce() -> Surfaces {
        let jobs = SURFACES.map(|(name, _)| {
            later(move || {
                let b = std::fs::read(format!("assets/surface/{name}.jpg")).ok();
                b.and_then(|b| jpeg::decode(&b)).and_then(|(w, h, bytes)| Some(Image { width: w.try_into().ok()?, height: h.try_into().ok()?, bytes }))
            })
        });
        move || {
            Surfaces(
                jobs.into_iter()
                    .map(|j| {
                        let img = j().unwrap_or_else(|| Image::gen_image_color(2, 2, Color::new(0.62, 0.61, 0.58, 1.0)));
                        let t = Texture2D::from_image(&img);
                        t.set_trilinear_mipmaps();
                        set_anisotropy(&t, 4);
                        set_repeat(&t);
                        t
                    })
                    .collect(),
            )
        }
    }

    /// what `thing` is made of
    pub fn of(&self, crates: bool) -> &Texture2D {
        &self.0[if crates { PLANKS } else { CONCRETE }]
    }
}

/// A crate, or a part of a concrete barrier: six faces of four corners.
pub fn thing(c: Vec3, sz: Vec3, col: Color, crates: bool) -> Vec<Vertex> {
    let mut b = Batches::default();
    let k = if crates { 2.0 } else { 1.4 };
    let s = Skin { mat: if crates { PLANKS } else { CONCRETE }, tint: [col.r, col.g, col.b].map(|v| (v * k).min(1.0)) };
    let foot = c.y - sz.y * 0.5;
    b.block(c, sz * 0.5, &s, if crates && sz.y > sz.x * 0.5 { Look::Crate } else { Look::Bare }, 1.0, &|_, _| foot + 0.2);
    std::mem::take(&mut b.by[s.mat].out[0].vertices)
}

/// All solid boxes of a world: buildings, freestyle structures, crags.
pub fn build(landmarks: &[Landmark], structs: &[Prop], pal: &Palette, terr: &Terrain) -> Batches {
    let mut b = Batches::default();
    let ground = |x: f32, z: f32| terr.height(x, z);
    for l in landmarks {
        if is_water(l) || placement::is_crag(l) {
            continue;
        }
        b.solid(l.0, l.1 * 0.5, l.2, &pal.world, &ground);
        if is_building(l) {
            b.pipes(l.0, l.1 * 0.5, &skin(l.0, l.1, l.2, &pal.world), &ground);
        }
    }
    for s in structs {
        b.solid(s.c, s.h, s.col, &pal.world, &ground);
    }
    if pal.kind == WorldKind::City {
        roofs(&mut b, landmarks, pal);
    }
    for m in placement::build_crags(landmarks, pal) {
        // a crag at a time: a mesh takes 16k vertices
        const V: usize = 11 * 17;
        const I: usize = 10 * 16 * 6;
        for (k, (v, i)) in m.vertices.chunks(V).zip(m.indices.chunks(I)).enumerate() {
            let i: Vec<u16> = i.iter().map(|i| i - (k * V) as u16).collect();
            b.rock(v, &i);
        }
    }
    b
}

/// is the top of this building covered by another box (a mansard, a
/// stepped tier) so roof clutter would clip into it
fn roof_covered(l: &Landmark, landmarks: &[Landmark]) -> bool {
    let top = l.0.y + l.1.y * 0.5;
    landmarks.iter().any(|o| {
        !std::ptr::eq(o, l)
            && (o.0.x - l.0.x).abs() < l.1.x * 0.5
            && (o.0.z - l.0.z).abs() < l.1.z * 0.5
            && (o.0.y - o.1.y * 0.5 - top).abs() < 0.6
            && o.1.x * o.1.z > l.1.x * l.1.z * 0.3
    })
}

/// Roof crowns for city skylines (issue #216): a parapet round every open
/// flat roof, plant boxes and, on some, a timber water tank on legs.
fn roofs(b: &mut Batches, landmarks: &[Landmark], pal: &Palette) {
    let seed = pal.seed;
    let steel = |k: f32| Skin { mat: STEEL, tint: [0.86 * k, 0.88 * k, 0.90 * k] };
    let up = |_: f32, _: f32| f32::MIN;
    for (n, l) in landmarks.iter().enumerate() {
        if !is_building(l) || is_water(l) || roof_covered(l, landmarks) {
            continue;
        }
        let (c, sz) = (l.0, l.1);
        let s = skin(c, sz, l.2, &pal.world);
        let top = c.y + sz.y * 0.5;
        let (hx, hz, t, ph) = (sz.x * 0.5, sz.z * 0.5, 0.15, 0.45);
        let mut cube = |c: Vec3, h: Vec3, s: &Skin| b.block(c, h, s, Look::Bare, 1.0, &up);
        cube(Vec3::new(c.x, top + ph, c.z + hz - t), Vec3::new(hx, ph, t), &s);
        cube(Vec3::new(c.x, top + ph, c.z - hz + t), Vec3::new(hx, ph, t), &s);
        cube(Vec3::new(c.x + hx - t, top + ph, c.z), Vec3::new(t, ph, hz - 2.0 * t), &s);
        cube(Vec3::new(c.x - hx + t, top + ph, c.z), Vec3::new(t, ph, hz - 2.0 * t), &s);
        let h = vn_hash(n as f32 * 2.9, 0.37, seed + 21.0);
        // plant boxes: one to three, kept inside the parapet
        for k in 0..(1 + (h * 3.0) as usize).min(3) {
            let u = vn_hash(k as f32 * 1.7, n as f32, seed + 4.0) - 0.5;
            let v = vn_hash(n as f32, k as f32 * 2.3, seed + 5.0) - 0.5;
            let p = Vec3::new(c.x + u * (hx - 2.0).max(0.0), top + 0.55, c.z + v * (hz - 2.0).max(0.0));
            cube(p, Vec3::new(0.8, 0.55, 0.6), &steel(1.0));
            cube(p + Vec3::Y * 0.62, Vec3::new(0.35, 0.07, 0.35), &steel(0.4));
        }
        // timber water tank on legs, on roughly a third of the wider roofs
        if h < 0.35 && sz.x >= 8.0 && sz.z >= 8.0 {
            let tc = Vec3::new(c.x - hx * 0.35, top, c.z + hz * 0.3);
            for (dx, dz) in [(-0.9, -0.9), (0.9, -0.9), (-0.9, 0.9), (0.9, 0.9)] {
                cube(tc + Vec3::new(dx, 0.9, dz), Vec3::new(0.1, 0.9, 0.1), &steel(0.4));
            }
            // octagonal barrel with a low conical cap
            let (r, y0, y1) = (1.3, tc.y + 1.8, tc.y + 4.0);
            let dir = |k: usize| {
                let a = k as f32 / 8.0 * std::f32::consts::TAU;
                Vec3::new(a.cos(), 0.0, a.sin())
            };
            let at = |d: Vec3, rr: f32, y: f32| Vec3::new(tc.x + d.x * rr, y, tc.z + d.z * rr);
            let wood = Color::new(0.80, 0.66, 0.54, 1.0);
            for k in 0..8 {
                let (d0, d1) = (dir(k), dir((k + 1) % 8));
                let n = (d0 + d1).normalize();
                let far = [vec2(0.0, 9.0); 4];
                b.face(PLANKS, [at(d0, r, y0), at(d1, r, y0), at(d1, r, y1), at(d0, r, y1)], far, n, [wood; 4], Look::Bare, 0, 0, h);
                let apex = Vec3::new(tc.x, y1 + 0.7, tc.z);
                b.face(STEEL, [at(d0, r + 0.1, y1), at(d1, r + 0.1, y1), apex, apex], far, (n * 0.5 + Vec3::Y).normalize(), [wood; 4], Look::Bare, 0, 0, h);
            }
        }
        // stairwell head and an aerial on larger buildings
        if sz.x >= 10.0 && sz.z >= 10.0 && h > 0.42 {
            let mut cube = |c: Vec3, h: Vec3, s: &Skin| b.block(c, h, s, Look::Bare, 1.0, &up);
            let p = Vec3::new(c.x + hx * 0.25, top + 1.1, c.z - hz * 0.22);
            cube(p, Vec3::new(1.8, 1.1, 1.5), &s);
            cube(p + Vec3::new(0.0, -0.1, 1.52), Vec3::new(0.55, 0.75, 0.05), &steel(0.4));
            if sz.y >= 18.0 {
                cube(Vec3::new(p.x + 1.1, top + 4.2, p.z - 0.8), Vec3::new(0.07, 2.2, 0.07), &steel(0.9));
            }
        }
    }
}

/// The part of the world shader that is only for walls: it sets the colour of
/// the surface and leaves `glass` and `glow` for after the lighting.
const WALL_FS: &str = r#"
    float kind = v_face.x;
    float mat = v_face.w;
    float cols = floor(v_face.y + 0.5);
    float rows = floor(v_face.z + 0.5);
    float own = v_own.x;
    float TileM = v_own.y;
    rough = abs(mat - 2.0) < 0.5 ? 0.48 : 0.84;
    float up = step(0.5, abs(N.y));
    vec3 along = abs(N.x) > abs(N.z) ? vec3(0.0, 0.0, 1.0) : vec3(1.0, 0.0, 0.0);
    float a = dot(wpos, along);
    vec2 at = up > 0.5 ? wpos.xz : vec2(a, -wpos.y);
    float h = uv.y;
    bump_uv = at * TileM;
    tex_c = texture2D(Texture, bump_uv);
    bump_l = dot(tex_c.rgb, vec3(0.299, 0.587, 0.114));
    bump_step = 0.007;
    vec3 wall = tex_c.rgb * color.rgb * 1.22;
    float big = noise(at * 0.13 + own * 31.0);
    float run = up > 0.5 || (RtCfg.x < 0.5 && d > 60.0) ? big : noise(vec2(a * 1.1 + own * 57.0, wpos.y * 0.07));
    // rain runs down a wall, dirt splashes up its foot
    wall *= 0.80 + 0.30 * big;
    wall *= 1.0 - (0.36 - 0.12 * step(2.5, mat) * step(mat, 3.5)) * smoothstep(0.50, 0.92, run);
    if (up < 0.5) wall *= 1.0 - 0.42 * exp(-max(h, 0.0) * (1.1 + 1.5 * run));
    if (abs(mat - 2.0) < 0.5) {
        float rust = smoothstep(0.50, 0.86, run * 0.6 + big * 0.5 + 0.14 * exp(-max(h, 0.0) * 0.5) + 0.10 * (bump_l - 0.6));
        wall = mix(wall, vec3(0.34, 0.17, 0.09) * (0.55 + 0.8 * bump_l), rust * 0.72);
    }
    float px = d * 0.0011 / clamp(abs(dot(vdir, N)), 0.25, 1.0) + 0.012;
    if (kind > 0.5 && kind < 8.5) {
        // bay and floor, opening: half width, sill, head; depth of the wall
        vec2 cell = vec2(2.8, 3.0);
        vec4 w = vec4(0.56, 0.95, 2.36, 0.14);
        vec2 pane = vec2(0.56, 0.71);
        vec3 frame = vec3(0.80, 0.79, 0.75);
        float lit_k = 0.22;
        if (kind > 7.5) { cell = vec2(2.2, 3.2); w = vec4(0.52, 0.30, 2.62, 0.18); pane = vec2(0.52, 0.80); lit_k = 0.32; }
        else if (kind > 6.5) { cell = vec2(1.4, 3.2); w = vec4(0.66, 0.05, 3.12, 0.03); pane = vec2(9.0, 2.2); frame = vec3(0.30, 0.32, 0.34); lit_k = 0.32; }
        else if (kind > 5.5) { cell = vec2(3.0, 4.8); w = vec4(1.30, 3.30, 4.25, 0.06); pane = vec2(0.65, 9.0); frame = vec3(0.42, 0.44, 0.45); lit_k = 0.10; }
        else if (kind > 4.5) { cell = vec2(4.4, 4.6); w = vec4(0.24, 1.50, 3.05, 0.34); pane = vec2(9.0); lit_k = 0.10; }
        else if (kind > 3.5) { cell = vec2(3.2, 3.3); w = vec4(0.84, 0.92, 2.62, 0.30); pane = vec2(0.56, 0.85); frame = vec3(0.36, 0.33, 0.29); lit_k = 0.0; }
        else if (kind > 2.5) { cell = vec2(1.6, 3.4); w = vec4(0.74, 0.92, 2.76, 0.10); pane = vec2(9.0, 1.35); frame = vec3(0.40, 0.42, 0.44); lit_k = 0.32; }
        else if (kind > 1.5) { cell = vec2(4.2, 4.5); w = vec4(1.62, 1.35, 3.92, 0.16); pane = vec2(0.54, 0.515); frame = vec3(0.24, 0.27, 0.27); lit_k = 0.12; }
        vec2 g = uv / cell;
        vec2 id = floor(g);
        float on = step(0.0, id.x) * step(id.x, cols - 0.5) * step(0.0, id.y) * step(id.y, rows - 0.5);
        vec2 p = vec2((g.x - id.x - 0.5) * cell.x, (g.y - id.y) * cell.y);
        vec3 dice = fract(sin(vec3(dot(id, vec2(12.99, 78.23)), dot(id, vec2(39.35, 11.14)), dot(id, vec2(73.16, 52.24))) + own * 91.7) * 43758.55);
        // one door on the ground floor
        float door = step(id.y, 0.5) * step(abs(id.x - floor(own * cols)), 0.5) * step(kind, 6.5);
        if (kind > 5.5) door *= step(4.5, cols);
        if (door > 0.5) {
            w.yz = vec2(0.0, kind > 1.5 && kind < 2.5 ? 3.6 : 2.2);
            if (kind > 5.5) w = vec4(1.40, 0.0, 3.0, 0.05);
        }
        float far = 1.0 - smoothstep(0.10, 0.34, px / w.x);
        // floors: a ledge between them, a sill, and what the rain washed off
        if (kind < 4.5 || kind > 7.5) {
            float ledge = smoothstep(0.10 + px, 0.10, abs(p.y - 0.06)) * step(0.5, id.y) * step(id.y, rows + 0.5);
            wall *= 1.0 + (kind > 7.5 || kind < 1.5 ? 0.12 : -0.16) * ledge * far;
            wall *= 1.0 - 0.30 * far * smoothstep(0.16 + px, 0.16, abs(p.y + 0.12)) * step(0.5, id.y) * step(id.y, rows + 0.5);
        }
        vec2 V = vec2(dot(vdir, along), vdir.y) / max(-dot(vdir, N), 0.22);
        float deep = w.w * (1.0 - smoothstep(40.0, 110.0, d));
        vec2 q = p + V * deep;
        // openings with pixel wide edges
#define OPEN(s) (clamp((w.x - abs(s.x)) / px + 0.5, 0.0, 1.0) * clamp((s.y - w.y) / px + 0.5, 0.0, 1.0) * clamp((w.z - s.y) / px + 0.5, 0.0, 1.0))
        float hole = OPEN(p) * on;
        if (kind > 4.5 && kind < 5.5) hole *= step(length(vec2(p.x, max(p.y - w.z + 0.30, 0.0))), 0.31);
        float back = OPEN(q) * on;
        float sill = on * (1.0 - door) * smoothstep(px + 0.05, 0.05, abs(p.y - w.y + 0.06)) * step(abs(p.x), w.x + 0.12) * step(0.09, w.w);
        wall = mix(wall, wall * 1.25 + 0.05, sill * 0.7 * far);
        wall *= 1.0 - 0.34 * far * on * step(abs(p.x), w.x) * smoothstep(w.y - 1.0, w.y - 0.12, p.y) * step(p.y, w.y - 0.10) * (0.4 + run);
        if (kind < 1.5 && own > 0.45 && door < 0.5) {
            // shutters
            float s = smoothstep(0.27 + px, 0.27, abs(abs(p.x) - 0.88)) * step(w.y, p.y) * step(p.y, w.z) * on;
            vec3 paint = own > 0.8 ? vec3(0.20, 0.30, 0.24) : own > 0.62 ? vec3(0.38, 0.24, 0.17) : vec3(0.36, 0.44, 0.50);
            wall = mix(wall, paint * (0.80 + 0.28 * step(0.5, fract(p.y * 9.0)) * far), s * 0.9);
        }
        // the reveal: dark under the lintel, light on the sill
        vec3 cut = wall * (q.y > w.z ? 0.38 : q.y < w.y ? 0.95 : 0.58);
        vec2 pq = vec2(q.x + w.x, q.y - w.y);
        vec2 e = abs(fract(pq / pane + 0.5) - 0.5) * pane;
        vec2 rim = vec2(w.x - abs(q.x), min(q.y - w.y, w.z - q.y));
        float bar = max(clamp((0.032 - min(e.x, e.y)) / px + 0.5, 0.0, 1.0), clamp((0.065 - min(rim.x, rim.y)) / px + 0.5, 0.0, 1.0));
        vec2 pn = floor(pq / pane);
        float pd = fract(sin(dot(pn + id * 7.0, vec2(41.3, 17.9)) + own * 13.0) * 9731.7);
        // the room behind: darker below, now and then a curtain
        vec3 room = vec3(0.045, 0.050, 0.055) * (0.6 + 0.9 * dice.x);
        float curtain = kind < 1.5 || kind > 7.5 ? step(0.62, dice.y) : 0.0;
        room = mix(room, vec3(0.42, 0.40, 0.36) * (0.8 + 0.2 * sin(q.x * 40.0)), curtain * step(w.x * (0.35 + 0.5 * dice.z), abs(q.x)));
        glass = 1.0;
        if (kind > 3.5 && kind < 4.5) {
            // empty, a few panes left, some boarded up
            glass = step(0.80, pd) * step(0.45, dice.x);
            bar *= step(0.35, dice.z);
            room *= 0.55;
            if (dice.y > 0.80) {
                room = vec3(0.34, 0.28, 0.20) * (0.72 + 0.4 * noise(vec2(q.x * 1.3, q.y * 14.0))) * (0.6 + 0.4 * step(0.08, fract(q.y * 4.2)));
                glass = 0.0; bar = 0.0;
            }
        } else if (kind > 1.5 && kind < 2.5) {
            // blind, broken and painted panes
            glass = step(0.16, pd);
            room = mix(room, vec3(0.30, 0.35, 0.33), step(0.55, pd) * 0.5);
        } else if (kind > 4.5 && kind < 5.5) {
            glass = 0.0; bar = 0.0; room *= 0.35;
        }
        if (door > 0.5) {
            glass = 0.0;
            vec3 leaf = own > 0.6 ? vec3(0.27, 0.19, 0.13) : own > 0.3 ? vec3(0.23, 0.29, 0.31) : vec3(0.33, 0.33, 0.32);
            if (kind > 1.5) leaf = leaf * (0.75 + 0.35 * smoothstep(0.05, 0.35, fract(q.y * 3.3)));
            room = leaf * (0.8 + 0.4 * big);
            bar *= step(rim.x, 0.066);
        }
        vec3 inside = mix(room, frame * (0.72 + 0.4 * big), bar);
        glass *= (1.0 - bar) * back * hole;
        wall = mix(wall, mix(cut, inside, back), hole);
        if (kind > 7.5 && (id.y == 1.0 || id.y == 4.0)) {
            // iron balconies
            float rail = step(p.y, 1.02) * step(0.06, p.y) * on;
            float iron = max(step(0.96, p.y), step(0.62, fract(p.x * 8.0)) * far + 0.38 * (1.0 - far));
            wall = mix(wall, vec3(0.07, 0.07, 0.08), rail * iron * 0.9);
            glass *= 1.0 - rail * iron;
        }
        if (RtCfg.z > 0.5) {
            float who = step(1.0 - lit_k, dice.z) * (1.0 - door) * back * hole * (1.0 - bar) * max(glass, 0.0);
            vec3 lamp = dice.x > 0.92 ? vec3(0.62, 0.78, 1.0) : vec3(1.0, 0.60 + 0.24 * dice.y, 0.27 + 0.26 * dice.y);
            glow = lamp * (who * (0.62 + 0.38 * smoothstep(w.y, w.z, q.y)) * (curtain > 0.5 ? 0.62 : 1.0));
        }
    } else if (kind > 8.5 && kind < 9.5) {
        // crate: a frame of boards and one across
        vec2 s = vec2(cols, rows) * 0.1;
        vec2 e = min(uv, s - uv);
        float rim = min(e.x, e.y);
        float slope = abs((uv.x * s.y - uv.y * s.x) / length(s));
        float board = max(step(rim, 0.13), step(slope, 0.09));
        wall *= mix(0.72, 1.06, board) * (1.0 - 0.45 * smoothstep(0.04, 0.0, abs(rim - 0.145)));
    } else if (kind > 9.5) {
        // flat roof: a raised rim, seams of the felt, pools that dried
        vec2 s = vec2(cols, rows);
        vec2 e = min(uv, vec2(cols > 62.5 ? 1e3 : s.x, rows > 30.5 ? 1e3 : s.y) - uv);
        float rim = min(e.x, e.y);
        wall *= 1.0 - 0.30 * smoothstep(0.55, 0.75, big);
        wall *= 0.88 + 0.12 * smoothstep(0.0, 0.05 + px, abs(fract(uv.x * 0.45) - 0.5) - 0.02);
        wall = mix(wall, wall * 0.62, smoothstep(1.3, 0.42, rim));
        wall = mix(wall, vec3(0.56, 0.55, 0.52) * (0.8 + 0.3 * big), step(rim, 0.36));
    }
    tex_c.rgb = min(wall, vec3(1.0));
    tex_c.a = 1.0;
"#;

/// Glass and lamps go over the finished light of the wall.
const WALL_LIT: &str = r#"
    if (glass > 0.01) {
        vec3 R = reflect(vdir, normalize(N0 + (N - N0) * 0.12));
        float fr = 0.10 + 0.90 * pow(1.0 - clamp(-dot(vdir, N0), 0.0, 1.0), 4.0);
        vec3 sky = mix(FogColor, FogColor * vec3(0.42, 0.62, 0.92), clamp(R.y * 1.6, 0.0, 1.0));
        sky = mix(FogColor * vec3(0.34, 0.36, 0.30), sky, smoothstep(-0.10, 0.04, R.y));
        float s = max(dot(R, sdir), 0.0);
        s *= s; s *= s; s *= s; s *= s; s *= s;
        lit = mix(lit, sky * (night_k * 0.92), glass * clamp(fr, 0.0, 0.85)) + SunColor * (s * s * s * glass * 0.7 * night_k);
    }
    lit = mix(lit, glow, step(0.01, glow.r));
"#;

/// The world shaders with walls in them. The positions stay exactly the
/// ones of `vs`, the depth pass uses that.
pub fn wall_shaders(vs: &str, fs: &str) -> (String, String) {
    let own = "varying highp vec4 v_face;\nvarying highp vec2 v_own;\n";
    let hi = |s: &str| s.replace("varying lowp vec2 uv;", &format!("varying highp vec2 uv;\n{own}"));
    let tile: String = SURFACES.iter().enumerate().skip(1).map(|(k, t)| format!("    if (m > {k}.0 - 0.5) t = {:.4};\n", 1.0 / t.1)).collect();
    let unpack = format!(
        r#"    v_nrm = normal;
    // see `face`
    float f_k = floor(length(normal.xyz) - 0.5);
    float m = floor(f_k / 16.0);
    float f_c = floor(normal.w + 0.5);
    float f_w = floor(f_c / 512.0);
    float f_r = floor((f_c - f_w * 512.0) / 16.0);
    float t = {:.4};
{tile}    v_face = vec4(f_k - m * 16.0, f_w, f_r, m);
    v_own = vec2((f_c - f_w * 512.0 - f_r * 16.0) / 16.0, t);"#,
        1.0 / SURFACES[0].1
    );
    let vs = hi(vs).replace("    v_nrm = normal;", &unpack);
    let fs = hi(fs).replace("#version 100", "#version 100\n#define WALL").replace("//WALL\n", WALL_FS).replace("//LIT\n", WALL_LIT);
    (vs, fs)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUSE: Landmark = (Vec3::new(30.0, 9.0, -100.0), Vec3::new(16.0, 20.0, 12.0), Color::new(0.68, 0.66, 0.62, 1.0));

    fn all(b: &Batches) -> Vec<Vertex> {
        b.meshes().flat_map(|m| m.vertices.clone()).collect()
    }

    /// kind, columns and rows as the vertex shader unpacks them
    fn unpack(v: &Vertex) -> (usize, usize, usize) {
        let k = (v.normal.truncate().length() - 0.5).floor() as usize;
        let c = (v.normal.w + 0.5).floor() as usize;
        (k % 16, c / 512, c % 512 / 16)
    }

    #[test]
    fn what_is_seen_is_what_is_hit() {
        let t = Terrain { h: vec![0.0; 251 * 251] };
        for world in ["QuarryValley", "WinterMood", "DesertLostTemple", "AlpineRide"] {
            let b = build(&[HOUSE], &[], &palette_for(world), &t);
            assert!(b.meshes().all(|m| m.vertices.len() <= 16_000 && m.indices.iter().all(|&i| (i as usize) < m.vertices.len())));
            let v = all(&b);
            // the underside is in the ground
            assert!(v.len() >= 20);
            for v in v {
                let d = (v.position - HOUSE.0).abs() - HOUSE.1 * 0.5;
                assert!(d.max_element() <= 0.25, "{world}: {:?} stands off the wall", v.position);
            }
        }
    }

    #[test]
    fn windows_fit_the_wall_and_survive_the_packing() {
        let t = Terrain { h: vec![0.0; 251 * 251] };
        for world in ["QuarryValley", "WinterMood", "MegaBando", "ChinaRace", "DesertLostTemple"] {
            let v = all(&build(&[HOUSE], &[], &palette_for(world), &t));
            let walls: Vec<_> = v.iter().filter(|v| v.normal.y.abs() < 0.1).map(unpack).filter(|w| (1..=8).contains(&w.0)).collect();
            assert!(!walls.is_empty(), "{world}: a blind building");
            for (k, cols, rows) in walls {
                let l = [Look::Home, Look::Works, Look::Office, Look::Ruin, Look::Slit, Look::Shed, Look::Glass, Look::Town][k - 1];
                assert_eq!(l as usize, k);
                let (w, h) = l.grid();
                assert!(cols >= 1 && rows >= 1 && cols as f32 * w <= 16.0 && rows as f32 * h <= 19.0, "{world} {l:?} {cols}x{rows}");
            }
        }
        // no windows on sheds and poles
        let pole = (Vec3::new(0.0, 10.0, 0.0), Vec3::new(1.0, 21.0, 1.0), HOUSE.2);
        let low = (Vec3::new(50.0, 1.0, 0.0), Vec3::new(8.0, 4.0, 8.0), HOUSE.2);
        assert!(all(&build(&[pole, low], &[], &palette_for("QuarryValley"), &t)).iter().map(unpack).all(|w| !(1..=8).contains(&w.0)));
    }

    #[test]
    fn parapets_only_on_open_roofs() {
        let crown = |lm: &[Landmark]| {
            let mut b = Batches::default();
            roofs(&mut b, lm, &palette_for("ChinaRace"));
            all(&b).len()
        };
        let mansard = (Vec3::new(30.0, 20.5, -100.0), Vec3::new(14.4, 3.0, 10.8), HOUSE.2);
        assert!(crown(&[HOUSE]) > 0);
        assert_eq!(crown(&[HOUSE, mansard]), 0);
    }

    #[test]
    fn shaders_get_their_walls() {
        let (vs, fs) = wall_shaders(FOG_VS, FOG_FS);
        assert!(vs.contains("v_face = vec4") && vs.contains("invariant gl_Position") && vs.contains("gl_Position = Projection * w;"));
        assert!(fs.contains("#define WALL") && !fs.contains("//WALL\n") && !fs.contains("//LIT\n"));
    }

    #[test]
    fn every_surface_has_its_photo() {
        for (name, _) in SURFACES {
            let b = std::fs::read(format!("assets/surface/{name}.jpg")).unwrap();
            let (w, h, _) = jpeg::decode(&b).expect(name);
            assert!((w, h) == (512, 512) && b.len() < 110_000, "{name}");
        }
    }
}
