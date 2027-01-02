//! The solid things of the world that is loaded, as the server wants them
//! (server/src/solid.rs): for its files, see src/solid_maps.rs, and for a
//! FRONT without a server.
use super::*;
use crate::local::solid::*;

/// As the server would read it from its file.
pub fn land(sc: &wing::Scene) -> Option<Solid> {
    Solid::read(&raw(sc).pack())
}

/// The numbers in a file, before they are packed.
#[derive(PartialEq, Default)]
pub struct Raw {
    pub pad: [f32; 3],
    pub side: usize,
    bounds: [f32; 4],
    pub h: Vec<i32>,
    tiles: usize,
    rock: Vec<bool>,
    /// kind, lower corner, size
    pub boxes: Vec<(u8, [i32; 3], [i32; 3])>,
    pub posts: Vec<[i32; 5]>,
    nx: usize,
    nz: usize,
    corner: [f32; 2],
    pub runs: Vec<Vec<(i32, i32)>>,
}

pub fn raw(sc: &wing::Scene) -> Raw {
    let mut r = Raw { pad: active_pad().0.into(), ..Raw::default() };
    if voxel::active() {
        let (ox, oz, sx, sz) = active_map_bounds();
        (r.nx, r.nz, r.corner) = (sx as usize, sz as usize, [ox, oz]);
        for k in 0..r.nx * r.nz {
            let solid = |y: i32| voxel::is_solid(Vec3::new(ox + (k % r.nx) as f32 + 0.5, y as f32 + 0.5, oz + (k / r.nx) as f32 + 0.5));
            let mut runs = Vec::new();
            let mut from = solid(0).then_some(places::solid_columns::NO_FLOOR);
            for y in 1..=100 {
                match (solid(y), from) {
                    (true, None) => {
                        if runs.is_empty() {
                            runs.push((places::solid_columns::NO_FLOOR, places::solid_columns::NO_FLOOR));
                        }
                        from = Some(y);
                    }
                    (false, Some(f)) => {
                        runs.push((f, y));
                        from = None;
                    }
                    _ => {}
                }
            }
            r.runs.push(runs);
        }
    } else {
        // rounded down
        let below = places::grid_below();
        r.h = below.as_ref().unwrap_or(&sc.terr.h).iter().map(|h| (h / H_STEP - 0.01).floor() as i32).collect();
        r.side = (r.h.len() as f32).sqrt().round() as usize;
        let (ox, oz, sx, sz) = active_map_bounds();
        r.bounds = [ox, oz, sx, sz];
    }
    let mut thin = Vec::new();
    if let Some(c) = places::solid_columns::make() {
        let n = (2.0 * c.half) as usize;
        r.tiles = (2.0 * c.half / TILE) as usize;
        (r.rock, r.runs, r.nx, r.nz, r.corner) = (c.rock, c.runs, n, n, [-c.half; 2]);
        thin = c.boxes;
    }
    // rounded inwards
    let corner = |c: Vec3, h: Vec3| {
        let (lo, hi) = (((c - h) / B_STEP + 0.05).ceil().as_ivec3(), ((c + h) / B_STEP - 0.05).floor().as_ivec3());
        (lo.to_array(), (hi - lo).max(IVec3::ZERO).to_array())
    };
    for l in sc.landmarks {
        let (lo, size) = corner(l.0, l.1 * 0.5);
        r.boxes.push((if is_water(l) { WATER } else { WALL }, lo, size));
    }
    for s in sc.structs {
        let (lo, size) = corner(s.c, s.h);
        r.boxes.push((WALL, lo, size));
    }
    for (a, b) in thin {
        let (lo, size) = corner((a + b) * 0.5, (b - a) * 0.5);
        if size.iter().all(|s| *s > 0) {
            r.boxes.push((WALL, lo, size));
        }
    }
    r.boxes.sort_by_key(|b| (b.1[0] >> 11, b.1[2], b.1[0], b.1[1]));
    // what somebody may have broken stops nothing here
    let unit = |v: f32| (v / B_STEP).round() as i32;
    r.posts = sc.obstacles.iter().filter(|o| o.hp == f32::INFINITY).map(|o| [unit(o.p.x), unit(o.p.y), unit(o.p.z), unit(o.r), unit(o.top())]).collect();
    r.posts.sort_by_key(|p| (p[0] >> 11, p[2], p[0]));
    r
}

impl Raw {
    pub fn pack(&self) -> Vec<u8> {
        let mut out = b"BSL1".to_vec();
        let mut n = 0;
        let mut bit = |b: u32| {
            if n % 8 == 0 {
                out.push(0);
            }
            *out.last_mut().unwrap() |= (b as u8) << (n % 8);
            n += 1;
        };
        let bits = |v: u32, n: u32, bit: &mut dyn FnMut(u32)| (0..n).for_each(|i| bit(v >> i & 1));
        self.pad.iter().for_each(|v| bits(v.to_bits(), 32, &mut bit));
        bits(self.side as u32, 16, &mut bit);
        if self.side > 0 {
            self.bounds.iter().for_each(|v| bits(v.to_bits(), 32, &mut bit));
            let mut code = Rice::new();
            for (k, h) in self.h.iter().enumerate() {
                code.write(h - guess(&self.h, self.side, k), &mut bit);
            }
        }
        bits(self.tiles as u32, 8, &mut bit);
        self.rock.iter().for_each(|r| bit(*r as u32));
        bits(self.boxes.len() as u32, 24, &mut bit);
        let mut code: [Rice; 6] = std::array::from_fn(|_| Rice::new());
        let mut was = [0; 3];
        for (kind, lo, size) in &self.boxes {
            bit(*kind as u32);
            for i in 0..3 {
                code[i].write(lo[i] - was[i], &mut bit);
            }
            for i in 0..3 {
                code[i + 3].write(size[i], &mut bit);
            }
            was = *lo;
        }
        bits(self.posts.len() as u32, 24, &mut bit);
        let mut code: [Rice; 5] = std::array::from_fn(|_| Rice::new());
        let mut was = [0; 5];
        for p in &self.posts {
            for i in 0..5 {
                code[i].write(p[i] - was[i], &mut bit);
            }
            was = *p;
        }
        bits(self.nx as u32, 16, &mut bit);
        bits(self.nz as u32, 16, &mut bit);
        if self.nx > 0 {
            self.corner.iter().for_each(|v| bits(v.to_bits(), 32, &mut bit));
            let (mut count, mut same, mut new) = (Rice::new(), Rice::new(), Rice::new());
            let mut was: &[(i32, i32)] = &[];
            for c in &self.runs {
                count.write(c.len() as i32 - was.len() as i32, &mut bit);
                let mut end = 0;
                for (i, r) in c.iter().enumerate() {
                    if c.len() == was.len() {
                        same.write(r.0 - was[i].0, &mut bit);
                        same.write(r.1 - was[i].1, &mut bit);
                    } else {
                        new.write(r.0 - end, &mut bit);
                        new.write(r.1 - r.0, &mut bit);
                    }
                    end = r.1;
                }
                was = c;
            }
        }
        out
    }
}
