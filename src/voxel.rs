//! Block World: a map made of one-metre blocks.
//!
//! The blocks live in one grid that drawing, collision and Kamikaze blasts
//! share. It is drawn in chunks of 32 x 32 columns at three levels of detail,
//! meshed on a background thread as the camera moves; the browser has none and
//! meshes a little every frame instead.
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use std::collections::{HashMap, HashSet};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, RwLock};

pub const WORLD: &str = "BlockWorld";
/// blocks along x, z and up, and the world position of block 0, 0, 0
const W: i32 = 640;
const D: i32 = 1024;
const H: i32 = 96;
const OX: i32 = -320;
const OZ: i32 = -896;
/// layer of the topmost water block
const SEA: i32 = 20;
pub const WATER_TOP: f32 = SEA as f32 + 0.88;
const CHUNK: i32 = 32;
const SEED: f32 = 41.0;

const AIR: u8 = 0;
const GRASS: u8 = 1;
const DIRT: u8 = 2;
const STONE: u8 = 3;
const COBBLE: u8 = 4;
const SAND: u8 = 5;
const WATER: u8 = 6;
const LOG: u8 = 7;
const LEAVES: u8 = 8;
const PLANKS: u8 = 9;
const BRICK: u8 = 10;
const GLASS: u8 = 11;
const SNOW: u8 = 12;
const LAMP: u8 = 13;
const COAL: u8 = 14;
const GOLD: u8 = 15;
const BIRCH: u8 = 16;
const BIRCH_LEAVES: u8 = 17;
const SPRUCE_LEAVES: u8 = 18;
const CACTUS: u8 = 19;
const RED: u8 = 20;
const YELLOW: u8 = 21;
const PURPLE: u8 = 22;
const ROOF: u8 = 23;
const BEDROCK: u8 = 24;
const TALL_GRASS: u8 = 25;
const POPPY: u8 = 26;
const DAISY: u8 = 27;
const SANDSTONE: u8 = 28;
const STONE_BRICK: u8 = 29;

fn plant(b: u8) -> bool {
    (TALL_GRASS..=DAISY).contains(&b)
}
fn solid(b: u8) -> bool {
    b != AIR && b != WATER && !plant(b)
}

/// Blocks, column by column. The low 5 bits are the kind, the high 3 how
/// much daylight reaches an air block (7 = open sky).
pub struct Grid {
    b: Vec<u8>,
    /// first free height above every column
    top: Vec<u8>,
    lamps: Vec<Vec3>,
    /// chunks changed since they were last drawn
    dirty: Vec<(i32, i32)>,
}

thread_local! {
    static ACTIVE: std::cell::RefCell<Option<(u32, Arc<RwLock<Grid>>)>> = const { std::cell::RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&Grid) -> R) -> Option<R> {
    ACTIVE.with(|a| a.borrow().as_ref().map(|g| f(&g.1.read().unwrap())))
}

/// The world being played is made of blocks.
pub fn active() -> bool {
    ACTIVE.with(|a| a.borrow().is_some())
}

pub fn leave() {
    ACTIVE.with(|a| *a.borrow_mut() = None);
}

/// Top of the highest block at a spot; None in every other world.
pub fn height(x: f32, z: f32) -> Option<f32> {
    with(|g| g.top_at(x.floor() as i32 - OX, z.floor() as i32 - OZ) as f32)
}

/// Top of the ground under a point, which may be inside a cave. A point a
/// little inside a block is lifted onto it; deeper ones are left to the wall
/// collision and get a floor far below.
pub fn floor(p: Vec3) -> Option<f32> {
    with(|g| {
        let (x, y, z) = cell(p);
        if g.solid(x, y, z) {
            let top = (y + 1) as f32;
            return if !g.solid(x, y + 1, z) && top - p.y <= 0.3 { top } else { p.y - 100.0 };
        }
        (0..y.min(H)).rev().find(|&y| g.solid(x, y, z)).map_or(0.0, |y| (y + 1) as f32)
    })
}

/// Colour of the dust around a spot: of the ground beside it, since the spot
/// itself may be a fresh crater. None in every other world.
pub fn soil(p: Vec3) -> Option<[f32; 3]> {
    with(|g| {
        let (x, _, z) = cell(p);
        let mut sum = Vec3::ZERO;
        for (dx, dz) in [(11, 3), (-3, 11), (-11, -3), (3, -11)] {
            // through trees down to what they stand on
            let top = g.top_at(x + dx, z + dz);
            let b = (0..top).rev().map(|y| g.at(x + dx, y, z + dz)).find(|&b| {
                solid(b) && !matches!(b, LOG | BIRCH | LEAVES | BIRCH_LEAVES | SPRUCE_LEAVES | CACTUS)
            });
            sum += Vec3::from(match b {
                Some(SNOW) => [0.90, 0.92, 0.96],
                Some(SAND | SANDSTONE) => [0.80, 0.72, 0.52],
                Some(GRASS | DIRT) => [0.54, 0.42, 0.30],
                Some(ROOF | BRICK | RED) => [0.55, 0.36, 0.30],
                _ => [0.55, 0.54, 0.53],
            });
        }
        (sum * 0.25).to_array()
    })
}

/// What the block under a point is made of, for the rotor wash.
pub fn ground(p: Vec3) -> Option<downwash::Ground> {
    use downwash::Ground::*;
    with(|g| {
        let (x, y, z) = cell(p);
        let y = (0..=y.min(H - 1)).rev().find(|&y| g.solid(x, y, z)).unwrap_or(0);
        match g.at(x, y, z) & 31 {
            GRASS | LEAVES | BIRCH_LEAVES | SPRUCE_LEAVES => Grass,
            SNOW => Snow,
            SAND => Dust(1.0),
            DIRT => Dust(0.6),
            _ => Dust(0.1),
        }
    })
}

/// Underside of the first block above a point, at most `r` up.
pub fn roof(p: Vec3, r: f32) -> Option<f32> {
    with(|g| {
        let (x, y, z) = cell(p);
        (y + 1..=(p.y + r).floor() as i32).find(|&y| g.solid(x, y, z)).map(|y| y as f32)
    })
    .flatten()
}

/// No column within `r` of a spot is higher than this.
pub fn peak(x: f32, z: f32, r: f32) -> Option<f32> {
    with(|g| {
        let (lo, hi) = (cell(Vec3::new(x - r, 0.0, z - r)), cell(Vec3::new(x + r, 0.0, z + r)));
        (lo.0..=hi.0).flat_map(|x| (lo.2..=hi.2).map(move |z| (x, z))).map(|(x, z)| g.top_at(x, z)).max().unwrap_or(0) as f32
    })
}

/// No block reaches into the box between two corners.
pub fn is_free(lo: Vec3, hi: Vec3) -> bool {
    let (a, b) = (cell(lo), cell(hi));
    with(|g| !(a.0..=b.0).any(|x| (a.2..=b.2).any(|z| (a.1..=b.1).any(|y| g.solid(x, y, z))))).unwrap_or(true)
}

pub fn is_solid(p: Vec3) -> bool {
    let (x, y, z) = cell(p);
    with(|g| g.solid(x, y, z)).unwrap_or(false)
}

/// A tree or a cactus.
pub fn is_plant(p: Vec3) -> bool {
    let (x, y, z) = cell(p);
    with(|g| matches!(g.at(x, y, z), LOG | BIRCH | LEAVES | BIRCH_LEAVES | SPRUCE_LEAVES | CACTUS)).unwrap_or(false)
}

fn cell(p: Vec3) -> (i32, i32, i32) {
    (p.x.floor() as i32 - OX, p.y.floor() as i32, p.z.floor() as i32 - OZ)
}

/// Way out for a ball touching blocks: direction and distance.
pub fn push_out(p: Vec3, r: f32) -> Option<(Vec3, f32)> {
    with(|g| {
        let (x, y, z) = cell(p);
        if g.solid(x, y, z) {
            // the nearest face with air behind it
            let f = p - p.floor();
            let ways = [
                (Vec3::X, 1.0 - f.x),
                (Vec3::NEG_X, f.x),
                (Vec3::Y, 1.0 - f.y),
                (Vec3::NEG_Y, f.y),
                (Vec3::Z, 1.0 - f.z),
                (Vec3::NEG_Z, f.z),
            ];
            let out = ways.iter().filter_map(|&(n, d)| {
                let k = (1..5).find(|&k| !g.solid(x + n.x as i32 * k, y + n.y as i32 * k, z + n.z as i32 * k))?;
                Some((n, d + (k - 1) as f32 + r))
            });
            return Some(out.min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((Vec3::Y, g.top_at(x, z) as f32 - p.y + r)));
        }
        let (lo, hi) = (cell(p - r), cell(p + r));
        let mut best: Option<(Vec3, f32)> = None;
        for bx in lo.0..=hi.0 {
            for by in lo.1..=hi.1 {
                for bz in lo.2..=hi.2 {
                    if !g.solid(bx, by, bz) {
                        continue;
                    }
                    let c = Vec3::new((bx + OX) as f32, by as f32, (bz + OZ) as f32);
                    let d = p - p.clamp(c, c + 1.0);
                    let l = d.length();
                    if l < r && l > 1e-6 && best.is_none_or(|b| l < r - b.1) {
                        best = Some((d / l, r - l));
                    }
                }
            }
        }
        best
    })
    .flatten()
}

/// Last free point on the way from `a` to `b`, if a block is in between.
pub fn stop_at(a: Vec3, b: Vec3) -> Option<Vec3> {
    with(|g| {
        let hit = |p: Vec3| {
            let (x, y, z) = cell(p);
            g.solid(x, y, z)
        };
        if hit(a) {
            return None;
        }
        let n = (a.distance(b) / 0.08).ceil() as usize;
        (1..=n).find(|&i| hit(a.lerp(b, i as f32 / n as f32))).map(|i| a.lerp(b, (i - 1) as f32 / n as f32))
    })
    .flatten()
}

/// Blow a hole. Blocks under the water line stay, and so does the pad.
pub fn blast(at: Vec3, r: f32, pad: Option<Vec3>) {
    ACTIVE.with(|a| {
        let a = a.borrow();
        let Some((_, g)) = a.as_ref() else { return };
        let mut g = g.write().unwrap();
        let (c, n) = (cell(at), r.ceil() as i32 + 1);
        for x in c.0 - n..=c.0 + n {
            for z in c.2 - n..=c.2 + n {
                if !(0..W).contains(&x) || !(0..D).contains(&z) {
                    continue;
                }
                let (wx, wz) = ((x + OX) as f32 + 0.5, (z + OZ) as f32 + 0.5);
                if pad.is_some_and(|p| (p.x - wx).hypot(p.z - wz) < 9.0) {
                    continue;
                }
                for y in (SEA + 1).max(c.1 - n)..(c.1 + n + 1).min(H) {
                    let d = Vec3::new(wx, y as f32 + 0.5, wz).distance(at);
                    if d < r * (0.82 + 0.30 * vn_hash(x as f32, z as f32, y as f32)) {
                        g.set(x, y, z, AIR | 5 << 5);
                    }
                }
                g.find_top(x, z);
            }
        }
        g.lamps.retain(|l| l.distance(at) > r);
        for x in (c.0 - n - 1).div_euclid(CHUNK)..=(c.0 + n + 1).div_euclid(CHUNK) {
            for z in (c.2 - n - 1).div_euclid(CHUNK)..=(c.2 + n + 1).div_euclid(CHUNK) {
                if (0..W / CHUNK).contains(&x) && (0..D / CHUNK).contains(&z) {
                    g.dirty.push((x, z));
                }
            }
        }
    });
}

// ---- world generator ----

/// Run `f(z, blocks, tops)` for `n` rows of columns from `z0` on, on several
/// threads where there are some.
fn rows(b: &mut [u8], top: &mut [u8], z0: i32, n: i32, f: impl Fn(i32, &mut [u8], &mut [u8]) + Sync) {
    let rows = b.chunks_mut((W * H) as usize).zip(top.chunks_mut(W as usize)).enumerate().skip(z0 as usize).take(n as usize);
    #[cfg(target_arch = "wasm32")]
    rows.for_each(|(z, (b, top))| f(z as i32, b, top));
    #[cfg(not(target_arch = "wasm32"))]
    {
        let rows = std::sync::Mutex::new(rows);
        std::thread::scope(|s| {
            for _ in 0..threads() {
                s.spawn(|| {
                    loop {
                        let next = rows.lock().unwrap().next();
                        let Some((z, (b, top))) = next else { break };
                        f(z as i32, b, top);
                    }
                });
            }
        });
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn threads() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get()).min(8)
}

/// first free height above the solid blocks of a column
fn top_of(column: &[u8]) -> u8 {
    column.iter().rposition(|&b| solid(b & 31)).map_or(0, |y| y as u8 + 1)
}

impl Grid {
    fn at(&self, x: i32, y: i32, z: i32) -> u8 {
        if (0..W).contains(&x) && (0..D).contains(&z) && (0..H).contains(&y) {
            self.b[((z * W + x) * H + y) as usize]
        } else if y < SEA - 3 {
            STONE
        } else {
            7 << 5
        }
    }

    fn solid(&self, x: i32, y: i32, z: i32) -> bool {
        solid(self.at(x, y, z) & 31)
    }

    fn set(&mut self, x: i32, y: i32, z: i32, b: u8) {
        if (0..W).contains(&x) && (0..D).contains(&z) && (1..H).contains(&y) {
            self.b[((z * W + x) * H + y) as usize] = b;
        }
    }

    /// world coordinates
    fn put(&mut self, x: i32, y: i32, z: i32, b: u8) {
        self.set(x - OX, y, z - OZ, b);
    }

    /// leaves and such don't replace what is there
    fn grow(&mut self, x: i32, y: i32, z: i32, b: u8) {
        let old = self.at(x - OX, y, z - OZ) & 31;
        if old == AIR || plant(old) {
            self.put(x, y, z, b);
        }
    }

    fn fill(&mut self, a: (i32, i32, i32), b: (i32, i32, i32), k: u8) {
        for x in a.0..=b.0 {
            for z in a.2..=b.2 {
                for y in a.1..=b.1 {
                    self.put(x, y, z, k);
                }
            }
        }
    }

    fn top_at(&self, x: i32, z: i32) -> i32 {
        if (0..W).contains(&x) && (0..D).contains(&z) { self.top[(z * W + x) as usize] as i32 } else { SEA - 3 }
    }

    fn ground(&self, x: i32, z: i32) -> i32 {
        self.top_at(x - OX, z - OZ)
    }

    fn find_top(&mut self, x: i32, z: i32) {
        let t = (0..H).rev().find(|&y| self.solid(x, y, z)).map_or(0, |y| y + 1);
        self.top[(z * W + x) as usize] = t as u8;
    }

    fn lamp(&mut self, x: i32, y: i32, z: i32) {
        self.put(x, y, z, LAMP);
        self.lamps.push(Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5));
    }

    /// Bare land: heights, soil, sand, snow and water.
    fn land() -> Grid {
        let mut g = Grid::empty();
        g.shape(0, D);
        g
    }

    fn empty() -> Grid {
        Grid { b: vec![AIR; (W * D * H) as usize], top: vec![0; (W * D) as usize], lamps: Vec::new(), dirty: Vec::new() }
    }

    /// `n` rows of land from row `z0` on.
    fn shape(&mut self, z0: i32, n: i32) {
        let ss = |t: f32| {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        rows(&mut self.b, &mut self.top, z0, n, |z, b, top| {
            // one memory per noise below, told apart by its seed
            let mut noise = [Noise::default(); 29];
            for x in 0..W {
                let (wx, wz) = ((x + OX) as f32, (z + OZ) as f32);
                let mut n = |f: f32, s: f32| noise[s as usize].at(wx * f, wz * f, SEED + s);
                let hills = 13.0 * (n(0.011, 0.0) - 0.32) + 6.0 * (n(0.031, 3.0) - 0.5) + 2.4 * (n(0.08, 7.0) - 0.5);
                let mask = ss((n(0.0062, 9.0) - 0.50) / 0.22) * ss(((wx * wx + wz * wz).sqrt() - 70.0) / 90.0);
                let ridge = 1.0 - (2.0 * n(0.017, 12.0) - 1.0).abs();
                let peaks = mask * (6.0 + 42.0 * ridge * ridge * (0.55 + 0.45 * n(0.05, 15.0)));
                // the land ends in the sea on all sides
                let edge = (wx - OX as f32).min((OX + W) as f32 - wx).min(wz - OZ as f32).min((OZ + D) as f32 - wz);
                let shore = ss((edge - 8.0 - 26.0 * n(0.02, 18.0)) / 46.0);
                let low = SEA as f32 - 2.6;
                let h = low + (SEA as f32 + 4.5 + hills + peaks - low) * shore;
                let h = (h as i32).clamp(SEA - 3, H - 14);
                let warm = n(0.0045, 20.0) + 0.05 * (n(0.06, 21.0) - 0.5);
                let cap = h > SEA + 30 + (6.0 * n(0.04, 25.0)) as i32 || (warm < 0.24 && h > SEA + 2);
                let desert = warm > 0.70;
                let (skin, under) = if h <= SEA + 2 || desert { (SAND, SAND) } else if cap { (SNOW, DIRT) } else { (GRASS, DIRT) };
                // steep faces show rock
                let bare = mask > 0.35 && ridge > 0.55 && n(0.09, 28.0) > 0.52;
                for y in 0..h {
                    let deep = h - y;
                    let k = if y == 0 {
                        BEDROCK
                    } else if deep == 1 && !(bare && !cap) {
                        skin
                    } else if deep <= 4 && !bare {
                        under
                    } else {
                        let r = vn_hash(x as f32 * 1.3, z as f32 * 1.7, y as f32 + SEED);
                        if r > 0.988 { COAL } else if r < 0.004 { GOLD } else if desert && deep < 12 { SANDSTONE } else { STONE }
                    };
                    b[(x * H + y) as usize] = k;
                }
                for y in h..=SEA {
                    b[(x * H + y) as usize] = WATER;
                }
                top[x as usize] = h as u8;
            }
        });
    }

    /// Winding caves wide enough to fly, lit by lamps.
    fn caves(&mut self) {
        for i in 0..26 {
            let r = |k: f32| vn_hash(i as f32 * 3.1, k, SEED);
            let mut p = Vec3::new(-250.0 + 500.0 * r(1.0), 0.0, -840.0 + 880.0 * r(2.0));
            let h = self.ground(p.x as i32, p.z as i32);
            if h < SEA + 12 || p.x.hypot(p.z) < 80.0 {
                continue;
            }
            p.y = SEA as f32 + 7.0 + r(3.0) * (h - SEA - 12) as f32 * 0.7;
            let start = p;
            for side in [0.0, std::f32::consts::PI] {
                p = start;
                for k in 0..120 {
                    let s = k as f32 * 0.03;
                    let yaw = side + r(4.0) * 6.28 + 2.2 * (vnoise2(s, i as f32, 3.0) - 0.5) * 2.0;
                    p += Vec3::new(yaw.sin(), (vnoise2(s * 1.7, i as f32, 8.0) - 0.5) * 0.5, yaw.cos());
                    p.y = p.y.max(SEA as f32 + 6.0);
                    let rad = 3.3 + 1.6 * vnoise2(s * 4.0, i as f32, 11.0);
                    self.ball(p, rad, AIR);
                    if k % 16 == 8 {
                        let (x, z) = (p.x as i32, p.z as i32);
                        let roof = (p.y as i32..H).find(|&y| self.solid(x - OX, y, z - OZ));
                        if let Some(y) = roof.filter(|&y| y < self.ground(x, z)) {
                            self.lamp(x, y, z);
                        }
                    }
                }
            }
        }
    }

    fn ball(&mut self, p: Vec3, r: f32, k: u8) {
        let (lo, hi) = ((p - r).floor(), (p + r).ceil());
        for x in lo.x as i32..=hi.x as i32 {
            for z in lo.z as i32..=hi.z as i32 {
                for y in (lo.y as i32).max(1)..=hi.y as i32 {
                    if Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5).distance(p) < r {
                        if k == AIR {
                            if y > SEA + 1 {
                                self.put(x, y, z, AIR);
                            }
                        } else {
                            self.grow(x, y, z, k);
                        }
                    }
                }
            }
        }
    }

    fn house(&mut self, x: i32, z: i32, w: i32, d: i32, wall: u8, roof: u8) {
        let y = self.ground(x, z).max(SEA + 2);
        for a in -w..=w {
            for b in -d..=d {
                let g = self.ground(x + a, z + b);
                self.fill((x + a, g.min(y - 1), z + b), (x + a, y - 1, z + b), COBBLE);
                self.fill((x + a, y, z + b), (x + a, y + 5 + w, z + b), AIR);
                let edge = (a.abs() == w) as i32 + (b.abs() == d) as i32;
                if edge == 2 {
                    self.fill((x + a, y, z + b), (x + a, y + 4, z + b), LOG);
                } else if edge == 1 {
                    self.put(x + a, y, z + b, COBBLE);
                    self.fill((x + a, y + 1, z + b), (x + a, y + 4, z + b), wall);
                    let along = if a.abs() == w { b } else { a };
                    if along.rem_euclid(4) < 2 {
                        self.fill((x + a, y + 2, z + b), (x + a, y + 3, z + b), GLASS);
                    }
                } else {
                    self.put(x + a, y - 1, z + b, PLANKS);
                }
            }
        }
        // open doors on both gable ends: a way through
        for s in [-d, d] {
            self.fill((x - 1, y, z + s), (x + 1, y + 3, z + s), AIR);
        }
        for k in 0..=w + 1 {
            for s in [-1, 1] {
                let a = s * (w + 1 - k);
                self.fill((x + a, y + 5 + k - 1, z - d - 1), (x + a, y + 5 + k - 1, z + d + 1), roof);
            }
            for e in [-d, d] {
                if k < w {
                    self.fill((x - (w - k), y + 5 + k - 1, z + e), (x + w - k, y + 5 + k - 1, z + e), wall);
                }
            }
        }
        self.lamp(x, y + 5, z);
    }

    fn tower(&mut self, x: i32, z: i32, r: i32, y: i32, h: i32) {
        for a in -r..=r {
            for b in -r..=r {
                let g = self.ground(x + a, z + b).min(y);
                self.fill((x + a, g, z + b), (x + a, y - 1, z + b), STONE_BRICK);
                self.fill((x + a, y, z + b), (x + a, y + h + 2, z + b), AIR);
                if a.abs() == r || b.abs() == r {
                    self.fill((x + a, y, z + b), (x + a, y + h, z + b), STONE_BRICK);
                    if (a + b).rem_euclid(2) == 0 {
                        self.put(x + a, y + h + 1, z + b, STONE_BRICK);
                    }
                }
            }
        }
        // openings on every side, floor by floor
        for f in (y..y + h - 4).step_by(8) {
            for (a, b) in [(-r, 0), (r, 0), (0, -r), (0, r)] {
                let (u, v) = if a == 0 { (1, 0) } else { (0, 1) };
                self.fill((x + a - u, f, z + b - v), (x + a + u, f + 3, z + b + v), AIR);
            }
            self.lamp(x + r - 1, f + 6, z + r - 1);
        }
    }

    fn castle(&mut self, x: i32, z: i32) {
        let y = self.ground(x, z).max(SEA + 3);
        const R: i32 = 24;
        for a in -R..=R {
            for b in -R..=R {
                let g = self.ground(x + a, z + b).min(y - 1);
                self.fill((x + a, g, z + b), (x + a, y - 1, z + b), STONE_BRICK);
                self.fill((x + a, y, z + b), (x + a, H - 1, z + b), AIR);
                if a.abs() == R || b.abs() == R {
                    self.fill((x + a, y, z + b), (x + a, y + 9, z + b), STONE_BRICK);
                    if (a + b).rem_euclid(3) != 0 {
                        self.put(x + a, y + 10, z + b, STONE_BRICK);
                    }
                }
            }
        }
        for s in [-R, R] {
            // gate houses
            self.fill((x - 3, y, z + s), (x + 3, y + 6, z + s), AIR);
            for k in [-5, 5] {
                self.fill((x + k, y + 3, z + s - s.signum()), (x + k, y + 7, z + s - s.signum()), RED);
                self.lamp(x + k, y + 8, z + s - s.signum());
            }
            for t in [-R, R] {
                self.tower(x + s, z + t, 4, y, 17);
            }
        }
        self.tower(x, z, 8, y, 27);
        for (a, c) in [(-8, RED), (8, YELLOW)] {
            self.fill((x + a, y + 28, z), (x + a, y + 35, z), LOG);
            self.fill((x + a, y + 32, z + 1), (x + a, y + 35, z + 6), c);
        }
    }

    fn arch(&mut self, x: i32, z: i32, r: f32, along_x: bool) {
        let y = self.ground(x, z) as f32 - 2.0;
        for i in 0..=60 {
            let (s, c) = (i as f32 / 60.0 * std::f32::consts::PI).sin_cos();
            let off = c * r;
            let p = if along_x { Vec3::new(x as f32 + off, y + s * r, z as f32) } else { Vec3::new(x as f32, y + s * r, z as f32 + off) };
            self.ball(p, 2.2 + 1.6 * c.abs(), STONE);
            self.ball(p + Vec3::Y * 1.6, 1.6, GRASS);
        }
    }

    /// a ring to fly through, on a post
    fn ring(&mut self, x: i32, y: i32, z: i32, along_x: bool) {
        for a in -4..=4i32 {
            for b in -4..=4i32 {
                let m = a.abs().max(b.abs());
                let corner = a.abs() == 4 && b.abs() == 4;
                if m < 4 || corner {
                    continue;
                }
                let (px, pz) = if along_x { (x + a, z) } else { (x, z + a) };
                if a.abs() == 3 || b.abs() == 3 {
                    self.lamp(px, y + b, pz);
                } else {
                    self.put(px, y + b, pz, PURPLE);
                }
            }
        }
        let g = self.ground(x, z);
        self.fill((x, g, z), (x, y - 5, z), STONE_BRICK);
    }

    fn island(&mut self, x: i32, y: i32, z: i32, r: i32) {
        for a in -r..=r {
            for b in -r..=r {
                let d = ((a * a + b * b) as f32).sqrt() / (r as f32 * (0.8 + 0.3 * vnoise2((x + a) as f32 * 0.2, (z + b) as f32 * 0.2, SEED)));
                if d < 1.0 {
                    let deep = ((1.0 - d * d) * r as f32 * 0.9 + 1.0) as i32;
                    self.fill((x + a, y - deep, z + b), (x + a, y - 1, z + b), STONE);
                    self.fill((x + a, y - 2, z + b), (x + a, y - 1, z + b), DIRT);
                    self.put(x + a, y, z + b, GRASS);
                }
            }
        }
        self.tree(x, y + 1, z, 0, 0.8);
    }

    fn pyramid(&mut self, x: i32, z: i32, r: i32) {
        let y = self.ground(x, z).max(SEA + 1);
        for k in 0..r {
            let e = r - k;
            for a in -e..=e {
                for b in -e..=e {
                    let g = if k == 0 { self.ground(x + a, z + b).min(y) } else { y + k };
                    self.fill((x + a, g, z + b), (x + a, y + k, z + b), SANDSTONE);
                }
            }
        }
        // a hall through the middle, both ways
        self.fill((x - r, y + 1, z - 2), (x + r, y + 5, z + 2), AIR);
        self.fill((x - 2, y + 1, z - r), (x + 2, y + 5, z + r), AIR);
        self.fill((x - 6, y + 1, z - 6), (x + 6, y + 9, z + 6), AIR);
        for (a, b) in [(-6, -6), (6, -6), (-6, 6), (6, 6)] {
            self.lamp(x + a, y + 7, z + b);
        }
        self.put(x, y + r, z, GOLD);
    }

    /// 0 oak, 1 birch, 2 spruce, 3 cactus
    fn tree(&mut self, x: i32, y: i32, z: i32, kind: u8, size: f32) {
        match kind {
            2 => {
                let h = 7 + (size * 6.0) as i32;
                self.fill((x, y, z), (x, y + h - 1, z), LOG);
                for k in 2..=h + 1 {
                    let r = if k > h { 0 } else { ((h - k) / 2 + 1 - (k % 2)).clamp(0, 3) };
                    for a in -r..=r {
                        for b in -r..=r {
                            if a.abs() + b.abs() <= r + 1 {
                                self.grow(x + a, y + k, z + b, SPRUCE_LEAVES);
                            }
                        }
                    }
                }
            }
            3 => self.fill((x, y, z), (x, y + 1 + (size * 3.0) as i32, z), CACTUS),
            _ => {
                let (log, leaf) = if kind == 1 { (BIRCH, BIRCH_LEAVES) } else { (LOG, LEAVES) };
                let h = 4 + (size * 4.0) as i32;
                self.fill((x, y, z), (x, y + h - 1, z), log);
                for k in -2..=2i32 {
                    let r: i32 = if k > 0 { 1 } else { 2 };
                    for a in -r..=r {
                        for b in -r..=r {
                            let corner = a.abs() == r && b.abs() == r;
                            if !(corner && (k == 2 || vn_hash((x + a) as f32, (z + b) as f32, k as f32) > 0.5)) {
                                self.grow(x + a, y + h + k - 1, z + b, leaf);
                            }
                        }
                    }
                }
            }
        }
    }

    fn giant_tree(&mut self, x: i32, z: i32) {
        let y = self.ground(x, z);
        for k in 0..34 {
            let r = if k < 4 { 4.4 - k as f32 * 0.4 } else { 2.7 };
            for a in -4..=4 {
                for b in -4..=4 {
                    if ((a * a + b * b) as f32).sqrt() < r {
                        self.put(x + a, y + k - 2, z + b, LOG);
                    }
                }
            }
        }
        for i in 0..11 {
            let a = i as f32 * 2.4;
            let d = if i == 0 { 0.0 } else { 6.0 + (i % 3) as f32 * 2.0 };
            let c = Vec3::new(x as f32 + a.cos() * d, y as f32 + 27.0 + (i % 4) as f32 * 3.0, z as f32 + a.sin() * d);
            self.ball(c, 5.5, LEAVES);
        }
    }

    /// Everything that stands on the land. `line` is the race course, kept
    /// clear with a flyable cut; `pad` is where drones start.
    fn dress(&mut self, line: &[Vec3], pad: Vec3) {
        let near_line = |x: f32, z: f32, r: f32| {
            line.windows(2).any(|s| closest_on_segment(Vec3::new(x, 0.0, z), s[0] * Vec3::new(1.0, 0.0, 1.0), s[1] * Vec3::new(1.0, 0.0, 1.0)).distance(Vec3::new(x, 0.0, z)) < r)
        };
        self.caves();
        self.tops();
        for (i, &(x, z, w, d)) in [(66, -40, 5, 7), (90, -62, 4, 6), (62, -84, 4, 5), (96, -104, 6, 8), (70, -122, 5, 6), (124, -80, 5, 7), (128, -34, 4, 6), (122, -124, 4, 5)].iter().enumerate() {
            self.house(x, z, w, d, [PLANKS, BRICK, STONE_BRICK][i % 3], [ROOF, RED, ROOF, PLANKS][i % 4]);
        }
        for (x, z) in [(80, -50), (76, -100), (108, -92), (110, -50), (104, -124)] {
            let y = self.ground(x, z);
            self.fill((x, y, z), (x, y + 3, z), LOG);
            self.lamp(x, y + 4, z);
        }
        self.castle(-125, -300);
        self.pyramid(170, -540, 26);
        for (x, z, r, a) in [(-60, -110, 13.0, true), (70, -230, 16.0, false), (-90, -470, 18.0, true), (110, -400, 14.0, true), (-150, -640, 17.0, false)] {
            self.arch(x, z, r, a);
        }
        for (x, y, z, r) in [(-70, 62, -40, 11), (-110, 70, -80, 14), (-60, 74, -170, 9), (100, 66, -300, 13), (150, 76, -360, 10), (-90, 72, -560, 14), (80, 70, -660, 12)] {
            self.island(x, y, z, r);
        }
        for (x, z, a) in [(-52, -60, true), (52, -170, false), (-75, -220, true), (90, -330, true), (-60, -400, false), (62, -470, true), (-100, -560, true), (100, -720, false)] {
            let y = self.ground(x, z) + 12;
            self.ring(x, y.min(H - 6), z, a);
        }
        self.giant_tree(-105, -150);
        self.giant_tree(140, -230);
        self.tops();
        // woods
        for cz in 0..D / 6 {
            for cx in 0..W / 6 {
                let r = |k: f32| vn_hash(cx as f32, cz as f32, SEED + k);
                let (x, z) = (cx * 6 + (r(1.0) * 5.0) as i32 + OX, cz * 6 + (r(2.0) * 5.0) as i32 + OZ);
                let (fx, fz) = (x as f32, z as f32);
                let y = self.ground(x, z);
                let on = self.at(x - OX, y - 1, z - OZ) & 31;
                let woods = vnoise2(fx * 0.013, fz * 0.013, SEED + 30.0);
                let (kind, chance) = match on {
                    GRASS => ((woods * 37.0).fract().round() as u8, ((woods - 0.42) * 2.2).clamp(0.05, 0.75)),
                    SNOW => (2, ((woods - 0.35) * 1.8).clamp(0.04, 0.6)),
                    SAND if y > SEA + 3 => (3, 0.10),
                    _ => continue,
                };
                if r(3.0) < chance && y < H - 16 && !near_line(fx, fz, 11.0) && (fx - pad.x).hypot(fz - pad.z) > 16.0 {
                    self.tree(x, y, z, kind, r(4.0));
                }
            }
        }
        // the course: open sky or a tunnel, whatever is in the way
        for s in line.windows(2) {
            let n = s[0].distance(s[1]).ceil().max(1.0) as i32;
            for i in 0..=n {
                let p = s[0].lerp(s[1], i as f32 / n as f32);
                let (px, pz) = (p.x.floor() as i32, p.z.floor() as i32);
                for a in -7..=7i32 {
                    for b in -7..=7i32 {
                        let flat = a * a + b * b;
                        for y in 0..9 {
                            let yy = p.y.floor() as i32 + y;
                            if flat + (y - 3) * (y - 3) < 46 && yy > SEA {
                                self.put(px + a, yy, pz + b, AIR);
                            }
                        }
                    }
                }
                if i == n / 2 {
                    let roof = (p.y as i32 + 6..H).find(|&y| self.solid(px - OX, y, pz - OZ));
                    if let Some(y) = roof {
                        self.lamp(px, y, pz);
                    }
                }
            }
        }
        // start field
        let y = pad.y.floor() as i32;
        for a in -8..=8i32 {
            for b in -8..=8i32 {
                if a * a + b * b > 70 {
                    continue;
                }
                let (x, z) = (pad.x.floor() as i32 + a, pad.z.floor() as i32 + b);
                let deep = (1..y).rev().find(|&y| self.solid(x - OX, y, z - OZ)).unwrap_or(1);
                self.fill((x, deep, z), (x, y - 2, z), DIRT);
                self.put(x, y - 1, z, if a.abs().max(b.abs()) <= 2 { STONE_BRICK } else { GRASS });
                self.fill((x, y, z), (x, H - 1, z), AIR);
            }
        }
        let mut lamps = std::mem::take(&mut self.lamps);
        lamps.retain(|&l| {
            let (x, y, z) = cell(l);
            self.at(x, y, z) & 31 == LAMP
        });
        self.lamps = lamps;
        self.tops();
        // meadow plants
        rows(&mut self.b, &mut self.top, 0, D, |z, b, top| {
            let mut noise = Noise::default();
            for (x, (column, &y)) in b.chunks_exact_mut(H as usize).zip(&*top).enumerate() {
                let y = y as usize;
                if (1..H as usize).contains(&y) && column[y - 1] & 31 == GRASS && column[y] & 31 == AIR {
                    let (fx, fz) = (x as f32, z as f32);
                    let r = vn_hash(fx * 0.7, fz * 1.1, SEED + 40.0);
                    let lush = noise.at(fx * 0.05, fz * 0.05, SEED + 41.0);
                    if r < lush * 0.34 {
                        column[y] = if r > lush * 0.04 { TALL_GRASS } else if vnoise2(fx * 0.03, fz * 0.03, 5.0) > 0.5 { POPPY } else { DAISY };
                    }
                }
            }
        });
        self.light();
    }

    fn tops(&mut self) {
        rows(&mut self.b, &mut self.top, 0, D, |_, b, top| {
            for (column, top) in b.chunks_exact(H as usize).zip(top) {
                *top = top_of(column);
            }
        });
    }

    /// Daylight: full under the open sky, fading by one step per block
    /// under roofs, trees and in caves.
    fn light(&mut self) {
        let mut dark = Vec::new();
        for z in 0..D {
            for x in 0..W {
                let (col, top) = (((z * W + x) * H) as usize, self.top_at(x, z));
                let (below, above) = self.b[col..col + H as usize].split_at_mut(top as usize);
                above.iter_mut().for_each(|b| *b |= 7 << 5);
                dark.extend((0..top).zip(below).filter(|(_, b)| !solid(**b & 31)).map(|(y, _)| (x, y, z)));
            }
        }
        for want in (1..7u8).rev() {
            let mut lit = Vec::new();
            dark.retain(|&(x, y, z)| {
                let near = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)];
                let yes = near.iter().any(|d| self.at(x + d.0, y + d.1, z + d.2) >> 5 == want + 1);
                if yes {
                    lit.push((x, y, z));
                }
                !yes
            });
            for (x, y, z) in lit {
                self.b[((z * W + x) * H + y) as usize] |= want << 5;
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    /// land made by `prepare` for the next `enter`
    static LAND: std::cell::RefCell<Option<Grid>> = const { std::cell::RefCell::new(None) };
}

/// Make the land ahead of `enter`, a slice per frame, behind a loading bar.
/// The old world goes first: two of them would take 120 MB.
#[cfg(target_arch = "wasm32")]
pub async fn prepare(field: &mut Field) {
    leave();
    *field = Field::default();
    let mut g = Grid::empty();
    for z in (0..D).step_by(CHUNK as usize) {
        crate::look::loading("LOADING WORLD", z as f32 / D as f32 * 0.5);
        next_frame().await;
        g.shape(z, CHUNK);
    }
    crate::look::loading("LOADING WORLD", 0.5);
    next_frame().await;
    LAND.set(Some(g));
}

/// Build the world for a course and make it the active one. The gates are
/// set down on the land; returns the start pad and its yaw.
pub fn enter(gates: &mut [Gate]) -> (Terrain, Vec3, f32) {
    // two maps at once would be drawn into each other
    crate::places::leave();
    let t0 = std::time::Instant::now();
    set_active_map_bounds(OX as f32, OZ as f32, W as f32, D as f32);
    #[cfg(target_arch = "wasm32")]
    let mut g = LAND.take().unwrap_or_else(Grid::land);
    #[cfg(not(target_arch = "wasm32"))]
    let mut g = Grid::land();
    // gates ride over the land's average height, so the line between them
    // stays gentle and cuts through hills
    let ground: Vec<f32> = gates.iter().map(|q| g.ground(q.c.x.floor() as i32, q.c.z.floor() as i32).max(SEA + 2) as f32).collect();
    for i in 0..gates.len() {
        let near = &ground[i.saturating_sub(2)..(i + 3).min(ground.len())];
        gates[i].c.y = (near.iter().sum::<f32>() / near.len() as f32 + gates[i].c.y * 0.6).floor() + 0.05;
    }
    let (at, yaw) = match gates.first() {
        Some(q) => (q.c - q.normal() * 14.0, q.yaw + std::f32::consts::PI),
        None => (Vec3::ZERO, 0.0),
    };
    let land = g.ground(at.x.floor() as i32, at.z.floor() as i32).max(SEA + 2) as f32;
    let y = gates.first().map_or(land, |q| land.clamp(q.c.y.floor() - 4.0, q.c.y.floor()));
    let pad = Vec3::new(at.x, y, at.z);
    let mut line: Vec<Vec3> = gates.iter().map(|q| q.c).collect();
    if let [.., a, b] = line[..] {
        line.push(b + (b - a).normalize_or_zero() * 14.0);
        line.insert(0, pad);
    }
    g.dress(&line, pad);
    let h = (0..251 * 251).map(|i| {
        let (x, z) = ((i % 251) as f32 / 250.0 * (W - 1) as f32, (i / 251) as f32 / 250.0 * (D - 1) as f32);
        g.top_at(x as i32, z as i32) as f32
    });
    let terr = Terrain { h: h.collect() };
    eprintln!("blocks: world ready in {:.2} s, {} lamps", t0.elapsed().as_secs_f32(), g.lamps.len());
    ACTIVE.with(|a| {
        let id = a.borrow().as_ref().map_or(1, |a| a.0.wrapping_add(1)) ^ t0.elapsed().subsec_nanos() << 8;
        *a.borrow_mut() = Some((id, Arc::new(RwLock::new(g))));
    });
    (terr, pad + Vec3::Y * 0.06, yaw)
}

/// The sea as the rest of the game knows water: one flat blue slab.
pub fn sea() -> Landmark {
    (Vec3::new(0.0, WATER_TOP - 1.0, (OZ + D / 2) as f32), Vec3::new(6000.0, 2.0, 6000.0), Color::new(0.05, 0.24, 0.36, 1.0))
}

/// The water surface: strips of equal depth, and the open sea around them.
pub fn water_mesh() -> Vec<Mesh> {
    let mut out: Vec<Mesh> = Vec::new();
    let mut quad = |x0: f32, z0: f32, x1: f32, z1: f32, depth: f32| {
        if out.last().is_none_or(|m| m.vertices.len() > 65_000) {
            out.push(Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None });
        }
        let m = out.last_mut().unwrap();
        let i = m.vertices.len() as u16;
        for (x, z) in [(x0, z0), (x1, z0), (x1, z1), (x0, z1)] {
            m.vertices.push(Vertex::new2(Vec3::new(x, WATER_TOP, z), vec2(depth / 8.0, 0.0), sea().2));
        }
        m.indices.extend_from_slice(&[i, i + 1, i + 2, i, i + 2, i + 3]);
    };
    with(|g| {
        for z in 0..D {
            let depth = |x: i32| if g.at(x, SEA, z) & 31 == WATER { SEA + 1 - g.top_at(x, z) } else { 0 };
            let mut x = 0;
            while x < W {
                let d = depth(x);
                let x0 = x;
                while x < W && depth(x) == d {
                    x += 1;
                }
                if d > 0 {
                    quad((x0 + OX) as f32, (z + OZ) as f32, (x + OX) as f32, (z + OZ + 1) as f32, d as f32);
                }
            }
        }
    });
    let (x0, z0, x1, z1, far) = (OX as f32, OZ as f32, (OX + W) as f32, (OZ + D) as f32, 2600.0);
    quad(x0 - far, z0 - far, x1 + far, z0, 8.0);
    quad(x0 - far, z1, x1 + far, z1 + far, 8.0);
    quad(x0 - far, z0, x0, z1, 8.0);
    quad(x1, z0, x1 + far, z1, 8.0);
    out
}

// ---- drawing ----

/// what a chunk looks like: solid faces, and plants
type Built = (Mesh, Mesh);

/// tiles of a block: top, sides, bottom
fn tiles(b: u8) -> [u8; 3] {
    match b {
        GRASS => [0, 1, 2],
        DIRT => [2; 3],
        STONE => [3; 3],
        COBBLE => [4; 3],
        SAND => [5; 3],
        LOG => [6, 7, 6],
        LEAVES => [8; 3],
        PLANKS => [9; 3],
        BRICK => [10; 3],
        GLASS => [11; 3],
        SNOW => [12, 13, 2],
        LAMP => [14; 3],
        COAL => [15; 3],
        GOLD => [16; 3],
        BIRCH => [6, 17, 6],
        BIRCH_LEAVES => [18; 3],
        SPRUCE_LEAVES => [19; 3],
        CACTUS => [20; 3],
        RED => [21; 3],
        YELLOW => [22; 3],
        PURPLE => [23; 3],
        ROOF => [24; 3],
        BEDROCK => [25; 3],
        TALL_GRASS => [26; 3],
        POPPY => [27; 3],
        DAISY => [28; 3],
        SANDSTONE => [29; 3],
        _ => [30; 3],
    }
}

/// Everything about a face that has to match for two to become one.
#[derive(Clone, Copy, PartialEq, Default)]
struct Face {
    tile: u8,
    ao: [u8; 4],
    sky: u8,
    sun: bool,
    lamp: u8,
}

/// Mesh chunk (cx, cz) with cells of `s` blocks.
fn build(g: &Grid, cx: i32, cz: i32, s: i32, sun: Vec3) -> Built {
    let mut m = Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None };
    let mut plants = Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None };
    let (x0, z0) = (cx * CHUNK, cz * CHUNK);
    let (n, nh) = (CHUNK / s, H / s);
    // cells with a border of one, so neighbours are at hand
    let side = n + 2;
    let ix = |i: i32, k: i32, j: i32| (((j + 1) * side + i + 1) * (nh + 2) + k + 1) as usize;
    let mut c = vec![AIR; (side * side * (nh + 2)) as usize];
    let (mut lo, mut hi) = (nh, 0);
    for j in -1..=n {
        for i in -1..=n {
            let (x, z) = (x0 + i * s + s / 2, z0 + j * s + s / 2);
            let border = i < 0 || j < 0 || i == n || j == n;
            // chunks beside this one may be drawn coarser or finer: close
            // the last few blocks of the edge so no gap can open
            let shy = if border { g.top_at(x, z) - 4 } else { H };
            for k in 0..nh {
                let b = if s == 1 {
                    g.at(x, k, z)
                } else {
                    (0..s).rev().map(|d| g.at(x, k * s + d, z)).find(|b| solid(b & 31)).unwrap_or(7 << 5)
                };
                let b = if border && solid(b & 31) && k * s >= shy { 7 << 5 } else { b };
                c[ix(i, k, j)] = b;
                if !border {
                    if !solid(b & 31) {
                        lo = lo.min(k);
                    } else {
                        hi = hi.max(k + 1);
                    }
                }
            }
            c[ix(i, -1, j)] = BEDROCK;
            c[ix(i, nh, j)] = 7 << 5;
        }
    }
    let lo = (lo - 1).max(0);
    let lamps: Vec<Vec3> = g
        .lamps
        .iter()
        .copied()
        .filter(|l| {
            let (x, z) = (l.x - (x0 + OX) as f32, l.z - (z0 + OZ) as f32);
            x > -12.0 && z > -12.0 && x < CHUNK as f32 + 12.0 && z < CHUNK as f32 + 12.0
        })
        .collect();
    let glow = |p: Vec3| lamps.iter().map(|l| 1.0 - l.distance(p) / 12.0).fold(0.0, f32::max);
    let lit = |p: Vec3| {
        let mut q = p;
        for _ in 0..56 {
            q += sun * 0.9;
            if q.y >= H as f32 {
                break;
            }
            let (x, y, z) = cell(q);
            if g.solid(x, y, z) {
                return false;
            }
        }
        true
    };
    let see_through = |b: u8| !solid(b & 31) || b & 31 == GLASS;
    let base = Vec3::new((x0 + OX) as f32, 0.0, (z0 + OZ) as f32);
    for axis in 0..3usize {
        // u and v span the face; layers run along `axis`
        let (ua, va) = [(2, 1), (0, 2), (0, 1)][axis];
        let dims = [n, nh, n];
        let from = |a: usize| if a == 1 { lo } else { 0 };
        let to = |a: usize| if a == 1 { hi } else { dims[a] };
        let (u0, u1, v0, v1) = (from(ua), to(ua), from(va), to(va));
        let (nu, nv) = ((u1 - u0).max(0) as usize, (v1 - v0).max(0) as usize);
        let mut mask: Vec<Option<Face>> = vec![None; nu * nv];
        for dir in [1i32, -1] {
            let mut nrm = Vec3::ZERO;
            nrm[axis] = dir as f32;
            for layer in from(axis)..to(axis) {
                let mut any = false;
                for v in 0..nv {
                    for u in 0..nu {
                        let mut p = [0i32; 3];
                        (p[axis], p[ua], p[va]) = (layer, u as i32 + u0, v as i32 + v0);
                        let b = c[ix(p[0], p[1], p[2])] & 31;
                        let slot = &mut mask[v * nu + u];
                        *slot = None;
                        if !solid(b) {
                            continue;
                        }
                        let mut q = p;
                        q[axis] += dir;
                        let out = c[ix(q[0], q[1], q[2])];
                        if !see_through(out) || (b == GLASS && out & 31 == GLASS) {
                            continue;
                        }
                        // corners are darker where blocks meet
                        let block = |du: i32, dv: i32| {
                            let mut r = q;
                            r[ua] += du;
                            r[va] += dv;
                            let inside = r[1] >= 0 && r[1] < nh && r[0] >= -1 && r[0] <= n && r[2] >= -1 && r[2] <= n;
                            (inside && !see_through(c[ix(r[0], r[1], r[2])])) as u8
                        };
                        let corner = |du: i32, dv: i32| {
                            let (a, b) = (block(du, 0), block(0, dv));
                            if a + b == 2 { 0 } else { 3 - a - b - block(du, dv) }
                        };
                        let mid = base + (Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) + 0.5 + nrm * 0.52) * s as f32;
                        let t = tiles(b);
                        *slot = Some(Face {
                            tile: if axis != 1 { t[1] } else if dir > 0 { t[0] } else { t[2] },
                            ao: [corner(-1, -1), corner(1, -1), corner(1, 1), corner(-1, 1)],
                            sky: if s == 1 { out >> 5 } else { 7 },
                            sun: nrm.dot(sun) > 0.0 && lit(mid),
                            lamp: if b == LAMP { 7 } else { (glow(mid) * 7.0).round() as u8 },
                        });
                        any = true;
                    }
                }
                if !any {
                    continue;
                }
                for v in 0..nv {
                    let mut u = 0;
                    while u < nu {
                        let Some(f) = mask[v * nu + u] else {
                            u += 1;
                            continue;
                        };
                        // grow the quad while faces match; uneven corners can't
                        let flat = f.ao.iter().all(|&a| a == f.ao[0]);
                        let same = |u: usize, v: usize, mask: &[Option<Face>]| mask[v * nu + u] == Some(f);
                        let mut w = 1;
                        while flat && u + w < nu && same(u + w, v, &mask) {
                            w += 1;
                        }
                        let mut h = 1;
                        while flat && v + h < nv && (u..u + w).all(|u| same(u, v + h, &mask)) {
                            h += 1;
                        }
                        for y in v..v + h {
                            mask[y * nu + u..y * nu + u + w].fill(None);
                        }
                        let i = m.vertices.len() as u16;
                        for (k, (du, dv)) in [(0, 0), (w, 0), (w, h), (0, h)].into_iter().enumerate() {
                            let mut p = Vec3::ZERO;
                            p[axis] = (layer + (dir > 0) as i32) as f32;
                            p[ua] = (u + du) as f32 + u0 as f32;
                            p[va] = (v + dv) as f32 + v0 as f32;
                            let p = base + p * s as f32;
                            let uv = if axis == 1 { vec2(p.x, p.z) } else { vec2(p[ua], -p.y) };
                            let mut vert = Vertex::new2(p, uv, WHITE);
                            vert.color = [120 + f.ao[k] * 45, f.sky * 36, f.sun as u8 * 255, f.lamp * 36];
                            vert.normal = nrm.extend(f.tile as f32);
                            m.vertices.push(vert);
                        }
                        // split along the brighter diagonal
                        let q = if f.ao[0] + f.ao[2] >= f.ao[1] + f.ao[3] { [0, 1, 2, 0, 2, 3] } else { [1, 2, 3, 1, 3, 0] };
                        m.indices.extend(q.map(|k| i + k));
                        u += w;
                    }
                }
            }
        }
    }
    if s == 1 {
        for j in 0..CHUNK {
            for i in 0..CHUNK {
                let y = g.top_at(x0 + i, z0 + j);
                let b = g.at(x0 + i, y, z0 + j) & 31;
                if !plant(b) {
                    continue;
                }
                let mid = base + Vec3::new(i as f32 + 0.5, y as f32, j as f32 + 0.5);
                let sun = lit(mid + Vec3::Y * 0.5);
                let lamp = (glow(mid) * 7.0).round() as u8;
                for d in [vec2(0.45, 0.45), vec2(0.45, -0.45)] {
                    let k = plants.vertices.len() as u16;
                    for (a, h) in [(-1.0, 0.0), (1.0, 0.0), (1.0, 0.95), (-1.0, 0.95)] {
                        let p = mid + Vec3::new(d.x * a, h, d.y * a);
                        let mut v = Vertex::new2(p, vec2((a * 0.5 + 0.5) * 0.98 + 0.01, 0.99 - h), WHITE);
                        v.color = [if h > 0.0 { 255 } else { 190 }, 252, sun as u8 * 255, lamp * 36];
                        v.normal = Vec4::new(0.0, 1.0, 0.0, tiles(b)[0] as f32);
                        plants.vertices.push(v);
                    }
                    plants.indices.extend([0, 1, 2, 0, 2, 3].map(|q| k + q));
                }
            }
        }
    }
    (m, plants)
}

const LODS: [i32; 3] = [1, 2, 4];
type Key = (i32, i32, usize);

/// The chunks on the graphics card, and natively the thread that builds them.
#[derive(Default)]
pub struct Field {
    id: u32,
    sun: Vec3,
    have: HashMap<Key, [Option<StaticMesh>; 2]>,
    atlas: Option<Texture2D>,
    #[cfg(not(target_arch = "wasm32"))]
    asked: HashSet<Key>,
    /// changed since they were asked for (built, in the browser)
    stale: HashSet<Key>,
    grid: Option<Arc<RwLock<Grid>>>,
    #[cfg(not(target_arch = "wasm32"))]
    jobs: Option<Sender<Key>>,
    #[cfg(not(target_arch = "wasm32"))]
    done: Option<Receiver<(Key, Built)>>,
    /// seconds of meshing still to be made up for
    #[cfg(target_arch = "wasm32")]
    debt: f32,
}

impl Field {
    /// Start over for a new world or another sun.
    #[cfg(not(target_arch = "wasm32"))]
    fn reset(&mut self, id: u32, grid: Arc<RwLock<Grid>>, sun: Vec3) {
        *self = Field { id, sun, grid: Some(grid.clone()), atlas: self.atlas.take(), ..Default::default() };
        let (jobs, todo) = channel::<Key>();
        let theirs = grid.clone();
        let (tx, done) = channel();
        (self.jobs, self.done) = (Some(jobs), Some(done));
        // ends when this field forgets its side of the channels
        std::thread::spawn(move || {
            for k in todo {
                let built = build(&theirs.read().unwrap(), k.0, k.1, LODS[k.2], sun);
                if tx.send((k, built)).is_err() {
                    break;
                }
            }
        });
        // the whole map in its coarsest form right away
        let next = std::sync::atomic::AtomicI32::new(0);
        let (next, grid, (tx, built)) = (&next, &grid, channel());
        std::thread::scope(|s| {
            for _ in 0..threads() {
                let tx = tx.clone();
                s.spawn(move || {
                    let g = grid.read().unwrap();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let k = (i % (W / CHUNK), i / (W / CHUNK), 2);
                        if k.1 >= D / CHUNK || tx.send((k, build(&g, k.0, k.1, LODS[2], sun))).is_err() {
                            break;
                        }
                    }
                });
            }
            drop(tx);
            for (k, b) in built {
                self.keep(k, b);
            }
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn ask(&mut self, k: Key) {
        if !self.asked.insert(k) {
            return;
        }
        if let Some(j) = &self.jobs {
            let _ = j.send(k);
        }
    }

    fn keep(&mut self, k: Key, (solid, plants): Built) {
        #[cfg(not(target_arch = "wasm32"))]
        self.asked.remove(&k);
        let ready = [solid, plants].map(|mut m| {
            m.texture = self.atlas.clone();
            (!m.indices.is_empty()).then(|| StaticMesh::new(&m))
        });
        self.have.insert(k, ready);
    }

    /// Mesh what the camera needs most, until `secs` are used up; at least
    /// one chunk. False when there was nothing left to do.
    #[cfg(target_arch = "wasm32")]
    fn mesh(&mut self, grid: &RwLock<Grid>, cam: Vec3, reach: f32, secs: f32) -> bool {
        let t = std::time::Instant::now();
        // holes first, then blasted chunks in view, finer detail, the rest;
        // each time from the camera outwards
        let mut todo: Vec<(u8, f32, Key)> = Vec::new();
        for z in 0..D / CHUNK {
            for x in 0..W / CHUNK {
                let d = distance(x, z, cam);
                let want = (x, z, wanted(d, reach));
                if !(0..3).any(|l| self.have.contains_key(&(x, z, l))) {
                    todo.push((0, d, (x, z, 2)));
                } else if !self.have.contains_key(&want) {
                    todo.push((2, d, want));
                }
                todo.extend((0..3).map(|l| (x, z, l)).filter(|k| self.stale.contains(k)).map(|k| (if k == want { 1 } else { 3 }, d, k)));
            }
        }
        todo.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        for &(_, _, k) in &todo {
            let b = build(&grid.read().unwrap(), k.0, k.1, LODS[k.2], self.sun);
            self.stale.remove(&k);
            self.keep(k, b);
            if t.elapsed().as_secs_f32() >= secs {
                break;
            }
        }
        self.debt += t.elapsed().as_secs_f32();
        !todo.is_empty()
    }

    /// Mesh a new world behind the loading bar.
    #[cfg(target_arch = "wasm32")]
    pub async fn load(&mut self, atlas: &Texture2D, cam: Vec3, sun: Vec3, reach: f32) {
        let Some((id, grid)) = ACTIVE.with(|a| a.borrow().clone()) else { return };
        *self = Field { id, sun, grid: Some(grid.clone()), atlas: Some(atlas.clone()), ..Default::default() };
        while self.mesh(&grid, cam, reach, 0.03) {
            crate::look::loading("LOADING WORLD", 0.6 + 0.4 * self.have.len() as f32 / 800.0);
            next_frame().await;
        }
        self.debt = 0.0;
    }

    /// Bring the chunks around the camera up to date.
    #[cfg(target_arch = "wasm32")]
    pub fn update(&mut self, atlas: &Texture2D, cam: Vec3, sun: Vec3, reach: f32) {
        let Some((id, grid)) = ACTIVE.with(|a| a.borrow().clone()) else {
            if self.grid.is_some() {
                *self = Field::default();
            }
            return;
        };
        if self.id != id {
            *self = Field { id, sun, grid: Some(grid.clone()), atlas: Some(atlas.clone()), ..Default::default() };
        }
        if self.sun != sun {
            // the old light stays until the new meshes are there
            self.sun = sun;
            self.stale.extend(self.have.keys());
        }
        for (x, z) in std::mem::take(&mut grid.write().unwrap().dirty) {
            self.stale.extend((0..3).map(|l| (x, z, l)).filter(|k| self.have.contains_key(k)));
        }
        // 3 ms a frame on average; a chunk that took longer is made up for
        // by frames without any
        const BUDGET: f32 = 0.003;
        self.debt = (self.debt - BUDGET).max(0.0);
        if self.debt == 0.0 {
            self.mesh(&grid, cam, reach, BUDGET);
        }
        self.have.retain(|k, _| k.2 == 2 || distance(k.0, k.1, cam) < RANGE[k.2] * reach * 1.4 + 40.0);
        self.stale.retain(|k| self.have.contains_key(k));
    }

    /// Bring the chunks around the camera up to date.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn update(&mut self, atlas: &Texture2D, cam: Vec3, sun: Vec3, reach: f32) {
        let Some((id, grid)) = ACTIVE.with(|a| a.borrow().clone()) else {
            if self.grid.is_some() {
                *self = Field::default();
            }
            return;
        };
        if self.id != id || self.sun != sun {
            self.atlas = Some(atlas.clone());
            self.reset(id, grid.clone(), sun);
        }
        for _ in 0..3 {
            let Some((k, b)) = self.done.as_ref().and_then(|d| d.try_recv().ok()) else { break };
            self.keep(k, b);
        }
        let dirty = grid.try_write().map(|mut g| std::mem::take(&mut g.dirty)).unwrap_or_default();
        for (x, z) in dirty {
            self.stale.extend((0..3).map(|l| (x, z, l)).filter(|k| self.have.contains_key(k) || self.asked.contains(k)));
        }
        let ready: Vec<Key> = self.stale.iter().filter(|k| !self.asked.contains(k)).copied().collect();
        for k in ready {
            self.stale.remove(&k);
            self.ask(k);
        }
        // the nearest missing chunk first, a few at a time
        let mut missing: Vec<(f32, Key)> = Vec::new();
        for z in 0..D / CHUNK {
            for x in 0..W / CHUNK {
                let d = distance(x, z, cam);
                let k = (x, z, wanted(d, reach));
                if !self.have.contains_key(&k) && !self.asked.contains(&k) {
                    missing.push((d, k));
                }
            }
        }
        missing.sort_by(|a, b| a.0.total_cmp(&b.0));
        let room = if self.jobs.is_some() { 6usize.saturating_sub(self.asked.len()) } else { 1 };
        for (_, k) in missing.into_iter().take(room) {
            self.ask(k);
        }
        self.have.retain(|k, _| k.2 == 2 || distance(k.0, k.1, cam) < RANGE[k.2] * reach * 1.4 + 40.0);
    }

    /// how many pieces are there; more of them, more shadows
    pub fn built(&self) -> usize {
        self.have.len()
    }

    pub fn draw(&self, cam: Vec3, reach: f32, plants: bool, sees: impl Fn(Vec3, Vec3) -> bool) {
        let mut near: Vec<(f32, i32, i32)> = (0..D / CHUNK)
            .flat_map(|z| (0..W / CHUNK).map(move |x| (x, z)))
            .filter(|&(x, z)| {
                let lo = Vec3::new((x * CHUNK + OX) as f32, 0.0, (z * CHUNK + OZ) as f32);
                sees(lo, lo + Vec3::new(CHUNK as f32, H as f32, CHUNK as f32))
            })
            .map(|(x, z)| (distance(x, z, cam), x, z))
            .collect();
        // nearest first: what it hides is not shaded
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (d, x, z) in near {
            let want = wanted(d, reach);
            // whatever is there until the right one is built
            let found = [want, 1, 2, 0].iter().find_map(|&l| self.have.get(&(x, z, l)));
            if let Some([m, p]) = found {
                if let Some(m) = m {
                    m.draw_visible(&sees);
                }
                if let Some(p) = p.as_ref().filter(|_| plants && d < 90.0 * reach) {
                    p.draw_visible(&sees);
                }
            }
        }
    }
}

/// how far the two finer levels of detail reach
const RANGE: [f32; 3] = [110.0, 260.0, f32::INFINITY];

fn wanted(d: f32, reach: f32) -> usize {
    RANGE.iter().position(|r| d < r * reach).unwrap_or(2)
}

fn distance(x: i32, z: i32, cam: Vec3) -> f32 {
    let lo = vec2((x * CHUNK + OX) as f32, (z * CHUNK + OZ) as f32);
    let c = vec2(cam.x, cam.z);
    c.distance(c.clamp(lo, lo + CHUNK as f32))
}

/// Flat blocky clouds; a mesh around the origin, moved with the wind.
pub fn clouds(night: bool) -> Mesh {
    let tint = if night { [0.10, 0.12, 0.17] } else { [1.0; 3] };
    let mut m = Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None };
    const N: i32 = 40;
    const S: f32 = 16.0;
    let on = |i: i32, j: i32| {
        // repeats every N cells so the drift can wrap around
        let (i, j) = (i.rem_euclid(N), j.rem_euclid(N));
        let t = std::f32::consts::TAU / N as f32;
        let (a, b) = (i as f32 * t, j as f32 * t);
        vnoise2(a.cos() * 2.6 + b.sin() * 1.7, a.sin() * 2.6 + b.cos() * 1.7, 77.0) > 0.60
    };
    for j in -N * 3 / 2..N * 3 / 2 {
        for i in -N * 3 / 2..N * 3 / 2 {
            if !on(i, j) {
                continue;
            }
            let lo = Vec3::new(i as f32 * S, 0.0, j as f32 * S);
            let mut face = |a: Vec3, u: Vec3, v: Vec3, k: f32| {
                let q = m.vertices.len() as u16;
                for p in [a, a + u, a + u + v, a + v] {
                    m.vertices.push(Vertex::new2(p, Vec2::ZERO, Color::new(k * tint[0], k * tint[1], k * tint[2], 0.82)));
                }
                m.indices.extend([0, 1, 2, 0, 2, 3].map(|n| q + n));
            };
            let (x, y, z) = (Vec3::X * S, Vec3::Y * 5.0, Vec3::Z * S);
            face(lo, x, z, 0.90);
            face(lo + y, x, z, 1.0);
            for (di, dj, a, u) in [(-1, 0, lo, z), (1, 0, lo + x, z), (0, -1, lo, x), (0, 1, lo + z, x)] {
                if !on(i + di, j + dj) {
                    face(a, u, y, 0.95);
                }
            }
        }
    }
    m
}

pub const CLOUD_Y: f32 = 122.0;

/// where the cloud mesh is drawn
pub fn cloud_offset(cam: Vec3, drift: Vec3) -> Vec3 {
    const P: f32 = 640.0;
    let near = |c: f32, d: f32| ((c - d) / P).round() * P + d;
    Vec3::new(near(cam.x, drift.x), CLOUD_Y, near(cam.z, drift.z))
}

// ---- textures ----

const TILE: usize = 16;
/// tiles per row of the atlas
const ROW: usize = 8;

/// Pixel art made here: 16 x 16 tiles on the left, the same in 4 x 4 and as
/// a single average pixel on the right, for blocks further away.
fn atlas_image() -> Image {
    let (w, h) = (192usize, 128usize);
    let mut img = Image { bytes: vec![0; w * h * 4], width: w as u16, height: h as u16 };
    for t in 0..31usize {
        let (tx, ty) = (t % ROW, t / ROW);
        let px: Vec<[f32; 4]> = (0..TILE * TILE).map(|i| pixel(t as u8, (i % TILE) as i32, (i / TILE) as i32)).collect();
        let mut put = |x: usize, y: usize, c: [f32; 4]| {
            for k in 0..4 {
                img.bytes[(y * w + x) * 4 + k] = (c[k].clamp(0.0, 1.0) * 255.0) as u8;
            }
        };
        let mean = |x0: usize, y0: usize, n: usize| {
            let mut s = [0.0f32; 4];
            for i in 0..n * n {
                let p = px[(y0 + i / n) * TILE + x0 + i % n];
                (0..3).for_each(|k| s[k] += p[k] * p[3]);
                s[3] += p[3];
            }
            let a = s[3].max(1e-3);
            [s[0] / a, s[1] / a, s[2] / a, s[3] / (n * n) as f32]
        };
        for i in 0..TILE * TILE {
            put(tx * TILE + i % TILE, ty * TILE + i / TILE, px[i]);
        }
        for i in 0..16 {
            put(128 + tx * 4 + i % 4, ty * 4 + i / 4, mean(i % 4 * 4, i / 4 * 4, 4));
        }
        put(160 + tx, ty, mean(0, 0, TILE));
    }
    img
}

fn pixel(t: u8, x: i32, y: i32) -> [f32; 4] {
    let r = |s: f32| vn_hash(x as f32 + t as f32 * 17.0, y as f32, s);
    // blotches two and four pixels wide
    let r2 = vn_hash((x / 2) as f32 + t as f32 * 5.0, (y / 2) as f32, 2.0);
    let r4 = vn_hash((x / 4) as f32 + t as f32 * 3.0, (y / 4) as f32, 4.0);
    let mix = |c: [f32; 3], k: f32| [c[0] * k, c[1] * k, c[2] * k, 1.0];
    let grain = 0.86 + 0.16 * r(1.0) + 0.10 * r2;
    let green = [0.36, 0.60, 0.22];
    let dirt = [0.50, 0.36, 0.24];
    let rock = [0.52, 0.52, 0.54];
    let clear = [0.0; 4];
    let bricks = |c: [f32; 3], joint: [f32; 3], w: i32, h: i32| {
        let row = y / h;
        let off = if row % 2 == 0 { 0 } else { w / 2 };
        if y % h == h - 1 || (x + off) % w == w - 1 {
            mix(joint, 0.9 + 0.15 * r(1.0))
        } else {
            mix(c, 0.84 + 0.10 * r(1.0) + 0.20 * vn_hash(((x + off) / w) as f32, row as f32, t as f32))
        }
    };
    let leaf = |c: [f32; 3]| mix(c, if r(3.0) < 0.22 { 0.45 } else { 0.70 + 0.35 * r(1.0) + 0.15 * r2 });
    let bark = |c: [f32; 3]| mix(c, 0.72 + 0.35 * vn_hash(x as f32, (y / 5) as f32, 9.0) + 0.08 * r(1.0));
    let ore = |c: [f32; 3]| if r2 > 0.72 && (2..14).contains(&x) && (2..14).contains(&y) { mix(c, 0.8 + 0.3 * r(1.0)) } else { mix(rock, 0.80 + 0.12 * r(1.0) + 0.14 * r4) };
    let lip = 3 + (vn_hash(x as f32, 0.0, 6.0) * 3.0) as i32;
    match t {
        0 => mix(green, grain),
        1 => if y < lip { mix(green, grain * 0.95) } else { mix(dirt, grain) },
        2 => mix(dirt, grain),
        3 => mix(rock, 0.80 + 0.12 * r(1.0) + 0.14 * r4),
        4 => {
            // rounded stones in dark joints
            let (cx, cy) = (x % 5, (y + (x / 5) * 2) % 5);
            if cx == 4 || cy == 4 { mix(rock, 0.55) } else { mix(rock, 0.88 + 0.12 * r(1.0) + if cy == 0 { 0.14 } else { 0.0 }) }
        }
        5 => mix([0.88, 0.80, 0.58], 0.92 + 0.08 * r(1.0) + 0.04 * r2),
        6 => {
            let d = (x * 2 - 15).abs().max((y * 2 - 15).abs()) / 2;
            if d >= 7 { bark([0.42, 0.31, 0.19]) } else { mix([0.70, 0.55, 0.34], if d % 2 == 0 { 0.86 } else { 1.04 }) }
        }
        7 => bark([0.42, 0.31, 0.19]),
        8 => leaf([0.27, 0.50, 0.16]),
        9 => {
            let seam = y % 4 == 3 || (x + (y / 4) * 5) % 16 == 0;
            mix([0.70, 0.54, 0.33], if seam { 0.66 } else { 0.90 + 0.12 * vn_hash((x / 5) as f32, y as f32, 3.0) })
        }
        10 => bricks([0.66, 0.33, 0.26], [0.74, 0.70, 0.66], 8, 4),
        11 => {
            if x == 0 || y == 0 || x == 15 || y == 15 {
                [0.80, 0.90, 0.93, 1.0]
            } else if (x + y == 9 || x + y == 10) && x > 2 && y > 2 {
                [0.92, 0.97, 1.0, 1.0]
            } else {
                clear
            }
        }
        12 => mix([0.94, 0.96, 1.0], 0.95 + 0.05 * r(1.0)),
        13 => if y < lip + 1 { mix([0.94, 0.96, 1.0], 0.95 + 0.05 * r(1.0)) } else { mix(dirt, grain) },
        14 => {
            let edge = x == 0 || y == 0 || x == 15 || y == 15 || x == 7 || y == 7;
            if edge { mix([0.62, 0.42, 0.18], 1.0) } else { mix([1.0, 0.86, 0.52], 0.92 + 0.12 * r(1.0)) }
        }
        15 => ore([0.13, 0.13, 0.14]),
        16 => ore([0.98, 0.82, 0.24]),
        17 => if vn_hash((x / 3) as f32, y as f32, 12.0) > 0.86 { mix([0.16, 0.16, 0.15], 1.0) } else { mix([0.86, 0.86, 0.82], 0.92 + 0.08 * r(1.0)) },
        18 => leaf([0.48, 0.62, 0.24]),
        19 => leaf([0.18, 0.36, 0.22]),
        20 => if x % 5 == 2 { mix([0.20, 0.44, 0.16], 0.85) } else if r(5.0) > 0.93 { [0.92, 0.92, 0.80, 1.0] } else { mix([0.24, 0.52, 0.20], grain) },
        21 => mix([0.72, 0.16, 0.15], 0.90 + 0.14 * r(1.0)),
        22 => mix([0.93, 0.74, 0.16], 0.90 + 0.14 * r(1.0)),
        23 => mix([0.36, 0.18, 0.56], 0.65 + 0.35 * r2 + 0.45 * r(1.0)),
        24 => mix([0.34, 0.21, 0.17], if y % 5 == 4 || (x + (y / 5) * 4) % 8 == 0 { 0.62 } else { 0.92 + 0.14 * r(1.0) }),
        25 => mix([0.30, 0.30, 0.32], 0.45 + 0.9 * r2),
        26 => {
            let top = 2 + (vn_hash((x / 2) as f32, 1.0, 7.0) * 9.0) as i32;
            if x % 2 == (y / 6) % 2 && y >= top { mix([0.38, 0.62, 0.22], 0.75 + 0.35 * (15 - y) as f32 / 15.0 + 0.1 * r(1.0)) } else { clear }
        }
        27 | 28 => {
            let c = if t == 27 { [0.86, 0.15, 0.12] } else { [0.98, 0.93, 0.70] };
            let (dx, dy) = (x - 7, y - 5);
            if dx * dx + dy * dy <= 1 && t == 28 {
                [0.95, 0.72, 0.12, 1.0]
            } else if dx * dx + dy * dy <= 8 {
                mix(c, 0.85 + 0.2 * r(1.0))
            } else if (x == 7 && y > 7) || (y == 11 && (x == 6 || x == 8)) || (y == 10 && x == 5) {
                [0.24, 0.48, 0.16, 1.0]
            } else {
                clear
            }
        }
        29 => mix([0.84, 0.75, 0.53], if y % 8 == 7 { 0.80 } else { 0.92 + 0.08 * r(1.0) + 0.04 * vn_hash(1.0, y as f32, 3.0) }),
        _ => bricks([0.56, 0.56, 0.58], [0.36, 0.36, 0.38], 8, 8),
    }
}

const FS: &str = r#"#version 100
#ifdef GL_ES
precision highp float;
#endif
varying highp vec2 uv;
varying highp vec4 color;
varying highp vec3 wpos;
varying highp vec4 v_nrm;
uniform sampler2D Texture;
uniform vec3 CamPos;
uniform vec3 FogColor;
uniform vec2 FogRange;
uniform vec3 SunDir;
uniform vec3 SunColor;
uniform float Night;
uniform vec4 BoomAt;
uniform vec3 BoomCol;
void main() {
    float t = floor(v_nrm.w + 0.5);
    vec2 cell = vec2(mod(t, 8.0), floor(t / 8.0));
    vec2 f = clamp(fract(uv), 0.01, 0.99);
    const vec2 S = vec2(1.0 / 192.0, 1.0 / 128.0);
    vec4 near = texture2D(Texture, (cell + f) * 16.0 * S);
    if (near.a < 0.5) discard;
    vec3 view = wpos - CamPos;
    float d = length(view);
    vec3 vdir = view / max(d, 0.001);
    vec3 N = normalize(v_nrm.xyz);
    // surfaces seen at a shallow angle need the coarser picture sooner
    float far = d * (1.0 + 1.6 * (1.0 - abs(dot(N, vdir))));
    vec3 albedo = near.rgb;
    if (far > 26.0) {
        vec3 four = texture2D(Texture, (vec2(128.0, 0.0) + (cell + f) * 4.0) * S).rgb;
        albedo = mix(albedo, four, smoothstep(26.0, 60.0, far));
        if (far > 90.0) {
            vec3 one = texture2D(Texture, (vec2(160.5, 0.5) + cell) * S).rgb;
            albedo = mix(albedo, one, smoothstep(90.0, 210.0, far));
        }
    }
    float night = (Night > 0.5) ? 0.26 : 1.0;
    float sky = pow(color.g, 1.5);
    vec3 L = normalize(SunDir);
    vec3 amb = mix(FogColor, vec3(0.55, 0.74, 1.0), 0.5) * ((0.50 + 0.16 * N.y) * sky * night) + vec3(0.035);
    vec3 sun = SunColor * (0.80 * max(dot(N, L) * 0.85 + 0.15, 0.0) * color.b * night);
    vec3 lamp = vec3(1.0, 0.70, 0.36) * (color.a * color.a * (1.9 - 1.3 * sky * night));
    vec3 lit = albedo * (amb + sun + lamp) * color.r;
    if (t > 13.5 && t < 14.5) lit = max(lit, albedo * 1.05);
    vec3 x = lit * 1.15;
    lit = mix(lit, clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0), 0.5);
    // an explosion close by
    if (BoomCol.r > 0.0) {
        vec3 bl = BoomAt.xyz - wpos;
        float bk = max(1.0 - length(bl) / BoomAt.w, 0.0);
        lit += albedo * BoomCol * (bk * bk * (0.35 + 0.65 * max(dot(N, normalize(bl)), 0.0)));
    }
    float k = clamp((d - FogRange.x) / (FogRange.y - FogRange.x), 0.0, 1.0);
    k = k * k * (3.0 - 2.0 * k);
    float glow = pow(max(dot(vdir, L), 0.0), 6.0);
    vec3 fog = mix(FogColor, mix(FogColor, SunColor, 0.42), glow * 0.55 * night);
    gl_FragColor = vec4(mix(lit, fog, k * 0.96), 1.0);
}
"#;

pub struct Look {
    mat: Option<Material>,
    lit: Option<Material>,
    pub atlas: Texture2D,
}

impl Look {
    pub fn of(&self, lit: bool) -> Option<&Material> {
        self.lit.as_ref().filter(|_| lit).or(self.mat.as_ref())
    }
}

/// The second material, with the light of light.rs.
pub fn light_up(l: &mut Look) {
    l.lit = crate::light::load(crate::light::Kind::Block, &FOG_VS.replace("varying lowp", "varying highp"), FS, params());
}

pub fn look() -> Look {
    let atlas = Texture2D::from_image(&atlas_image());
    atlas.set_filter(FilterMode::Nearest);
    let vs = FOG_VS.replace("varying lowp", "varying highp");
    let mat = load_material(ShaderSource::Glsl { vertex: &vs, fragment: FS }, params())
        .map_err(|e| eprintln!("blocks: material failed ({e:?})"))
        .ok();
    Look { mat, lit: None, atlas }
}

fn params() -> MaterialParams {
    use macroquad::miniquad::{Comparison, PipelineParams, UniformType};
    MaterialParams {
        pipeline_params: PipelineParams { depth_write: true, depth_test: Comparison::LessOrEqual, ..Default::default() },
        uniforms: vec![
            UniformDesc::new("CamPos", UniformType::Float3),
            UniformDesc::new("FogColor", UniformType::Float3),
            UniformDesc::new("FogRange", UniformType::Float2),
            UniformDesc::new("SunDir", UniformType::Float3),
            UniformDesc::new("SunColor", UniformType::Float3),
            UniformDesc::new("Night", UniformType::Float1),
            UniformDesc::new("BoomAt", UniformType::Float4),
            UniformDesc::new("BoomCol", UniformType::Float3),
        ],
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn course() -> Vec<Gate> {
        let mut pal = palette_for(WORLD);
        pal.seed = course_seed(WORLD, "Block_Run");
        build_gates(pal.seed, &pal.course)
    }

    #[test]
    fn course_is_open_and_the_pad_is_on_the_ground() {
        for free in [false, true] {
            let mut gates = if free { Vec::new() } else { course() };
            let (terr, pad, _) = enter(&mut gates);
            assert!((terr.height(pad.x, pad.z) + 0.06 - pad.y).abs() < 1e-3, "pad {pad}");
            assert!((terr.floor(pad) + 0.06 - pad.y).abs() < 1e-3);
            for w in gates.windows(2) {
                let up = Vec3::Y * 2.0;
                assert!(stop_at(w[0].c + up, w[1].c + up).is_none(), "blocked after {}", w[0].c);
            }
            for q in &gates {
                assert!(terr.floor(q.c + Vec3::Y) <= q.c.y + 0.01, "gate in the ground: {}", q.c);
                assert!(q.c.y > WATER_TOP);
            }
        }
        leave();
        assert!(!active() && height(0.0, 0.0).is_none());
    }

    #[test]
    fn blocks_push_out_stop_and_carry() {
        enter(&mut []);
        ACTIVE.with(|a| {
            let a = a.borrow();
            let mut g = a.as_ref().unwrap().1.write().unwrap();
            g.fill((-20, 60, -20), (20, 90, 20), AIR);
            // a wall one block thick, and a slab with a roof over it
            g.fill((5, 60, -5), (5, 70, 5), STONE);
            g.fill((-10, 62, -10), (-6, 62, -6), STONE);
            g.fill((-10, 68, -10), (-6, 68, -6), STONE);
        });
        let (n, d) = push_out(Vec3::new(4.95, 65.5, 0.5), 0.1).unwrap();
        assert!(n == Vec3::NEG_X && (d - 0.05).abs() < 1e-4, "{n} {d}");
        let (n, d) = push_out(Vec3::new(5.1, 65.5, 0.5), 0.1).unwrap();
        assert!(n == Vec3::NEG_X && (d - 0.2).abs() < 1e-4, "{n} {d}");
        assert!(push_out(Vec3::new(3.0, 65.5, 0.5), 0.1).is_none());
        // a fast drone doesn't skip the wall
        let p = stop_at(Vec3::new(3.0, 65.5, 0.5), Vec3::new(9.0, 65.5, 0.5)).unwrap();
        assert!(p.x < 5.0 && p.x > 4.8, "{p}");
        // the floor under a roof is the slab, not the roof
        assert_eq!(floor(Vec3::new(-8.0, 65.0, -8.0)), Some(63.0));
        assert_eq!(floor(Vec3::new(-8.0, 62.9, -8.0)), Some(63.0));
        assert_eq!(floor(Vec3::new(-8.0, 75.0, -8.0)), Some(69.0));
        let mut dr = Drone::new();
        (dr.pos, dr.vel) = (Vec3::new(5.0, 65.5, 0.5), Vec3::new(25.0, 0.0, 0.0));
        dr.collide_blocks(Vec3::new(4.0, 65.5, 0.5), 1.0);
        assert!(dr.crash_t > 0.0 && dr.pos.x < 5.0, "flying into a wall crashes");
        // and a blast opens it
        blast(Vec3::new(5.0, 65.0, 0.0), 5.0, None);
        assert!(!is_solid(Vec3::new(5.5, 65.5, 0.5)));
        leave();
    }

    #[test]
    fn chunks_mesh_within_limits() {
        enter(&mut course());
        with(|g| {
            let mut total = [0usize; 3];
            for (l, s) in LODS.into_iter().enumerate() {
                for z in 0..D / CHUNK {
                    for x in 0..W / CHUNK {
                        let (m, p) = build(g, x, z, s, Vec3::new(0.4, 0.7, 0.5).normalize());
                        assert!(m.vertices.len() < 65_000 && p.vertices.len() < 65_000);
                        assert!(m.vertices.iter().all(|v| v.position.is_finite()));
                        total[l] += m.indices.len() / 3;
                    }
                }
            }
            eprintln!("triangles by detail {total:?}");
            assert!(total[2] < total[1] && total[1] < total[0]);
        });
        assert!(clouds(false).vertices.len() < 65_000);
        leave();
    }
}
