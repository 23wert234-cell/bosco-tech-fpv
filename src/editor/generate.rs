//! The landscapes a new map can begin with. Files only keep what differs from
//! them, so this must give the same numbers for ever and on every machine:
//! nothing but sums, products, quotients and roots, which are exact by
//! standard; no sines, no powers. A test holds the results. To change a
//! landscape add a new one.
use super::kit;
use super::map::*;
use std::cell::RefCell;
use std::rc::Rc;

pub const LANDS: [&str; 6] = ["PLAIN", "HILLS", "MOUNTAINS", "ISLAND", "DESERT", "SNOW"];
/// (0 is the plain, the case of everything else)
pub const HILLS: u8 = 1;
pub const MOUNTAINS: u8 = 2;
pub const ISLAND: u8 = 3;
pub const DESERT: u8 = 4;
pub const SNOWY: u8 = 5;

/// The choices of the page for a new map.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Spec {
    pub land: u8,
    /// 0..=100
    pub rough: u8,
    /// 0 none, else the level is 2 m times (sea - 8)
    pub sea: u8,
    pub seed: u32,
    /// 0..=100
    pub green: u8,
}

impl Spec {
    pub fn water(&self) -> Option<i16> {
        (self.sea > 0).then(|| (self.sea.min(16) as i16 - 8) * 32)
    }
}

pub struct Base {
    pub h: Vec<i16>,
    pub paint: Vec<u8>,
}

fn hash(x: i32, z: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (z as u32).wrapping_mul(0xcb1a_b31f) ^ s.wrapping_mul(0xd816_3841);
    h = (h ^ (h >> 13)).wrapping_mul(0x5bd1_e995);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    ((h ^ (h >> 14)) & 0xff_ffff) as f32 / 16_777_215.0
}

/// Smooth noise, -1..1.
fn noise(x: f32, z: f32, s: u32) -> f32 {
    let down = |v: f32| v as i32 - (v < 0.0) as i32;
    let (i, j) = (down(x), down(z));
    let (u, v) = (x - i as f32, z - j as f32);
    let e = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (e(u), e(v));
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    2.0 * l(l(hash(i, j, s), hash(i + 1, j, s), u), l(hash(i, j + 1, s), hash(i + 1, j + 1, s), u), v) - 1.0
}

/// Four octaves; each turned a little against the last.
fn waves(x: f32, z: f32, s: u32) -> f32 {
    let (mut x, mut z, mut v, mut a) = (x, z, 0.0, 0.533);
    for o in 0..4 {
        v += a * noise(x, z, s.wrapping_add(o * 101));
        a *= 0.5;
        (x, z) = (1.6 * x + 1.2 * z + 3.7, -1.2 * x + 1.6 * z + 9.2);
    }
    v
}

/// Sharp crests, 0..1.
fn ridges(x: f32, z: f32, s: u32) -> f32 {
    let (mut x, mut z, mut v, mut a, mut w) = (x, z, 0.0, 0.5, 1.0);
    for o in 0..5 {
        let r = 1.0 - noise(x, z, s.wrapping_add(o * 57)).abs();
        let r = r * r * w;
        w = (r * 1.6).min(1.0);
        v += a * r;
        a *= 0.5;
        (x, z) = (1.6 * x + 1.2 * z + 5.1, -1.2 * x + 1.6 * z + 1.3);
    }
    v
}

fn ease(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Height in metres before the middle is made level; also beyond the map.
fn wild(p: &Spec, half: f32, x: f32, z: f32) -> f32 {
    let s = p.seed;
    let k = 0.25 + 0.015 * p.rough as f32;
    let d = (x * x + z * z).sqrt();
    let small = 1.6 * waves(x / 38.0, z / 38.0, s ^ 77) * k;
    match p.land {
        HILLS => 34.0 * k * waves(x / 230.0, z / 230.0, s) + 6.0 * k * waves(x / 80.0, z / 80.0, s ^ 5) + small,
        MOUNTAINS => {
            // a valley with peaks around it
            let rim = ease(0.12, 0.95, d / half + 0.25 * noise(x / 300.0, z / 300.0, s ^ 9));
            26.0 * k * waves(x / 210.0, z / 210.0, s) + 230.0 * k * rim * ridges(x / 460.0, z / 460.0, s ^ 3) + small
        }
        ISLAND => {
            let e = d / half + 0.22 * waves(x / 260.0, z / 260.0, s ^ 21);
            let dome = 1.0 - ease(0.15, 0.95, e);
            -22.0 + 46.0 * dome + dome * k * (22.0 * waves(x / 170.0, z / 170.0, s) + 26.0 * ease(0.1, 0.6, waves(x / 120.0, z / 120.0, s ^ 4))) + 0.4 * small
        }
        DESERT => {
            let (a, b) = (0.8 * x + 0.6 * z, -0.6 * x + 0.8 * z);
            let r = 1.0 - noise(a / 85.0 + 0.6 * noise(b / 190.0, a / 190.0, s ^ 8), b / 330.0, s).abs();
            let mesa = ease(0.16, 0.24, waves(x / 260.0, z / 260.0, s ^ 31)) * ease(0.18, 0.40, d / half);
            11.0 * k * r * r * (1.0 - mesa) + 8.0 * k * waves(x / 300.0, z / 300.0, s ^ 6) + 40.0 * k * mesa + 0.6 * small
        }
        SNOWY => {
            let rim = ease(0.25, 1.1, d / half);
            26.0 * k * waves(x / 240.0, z / 240.0, s) + 120.0 * k * rim * ridges(x / 420.0, z / 420.0, s ^ 3) + small
        }
        _ => 5.0 * k * waves(x / 260.0, z / 260.0, s) + 1.3 * k * waves(x / 70.0, z / 70.0, s ^ 5) + 0.4 * small,
    }
}

/// Height in metres, anywhere.
pub fn height(p: &Spec, half: f32, x: f32, z: f32) -> f32 {
    let y = wild(p, half, x, z);
    let d = (x * x + z * z).sqrt();
    if d >= 90.0 {
        return y;
    }
    let dry = p.water().map_or(-1e3, |w| w as f32 * UNIT + 2.5);
    let mid = wild(p, half, 0.0, 0.0).max(dry);
    mid + (y - mid) * ease(28.0, 90.0, d)
}

pub fn cover(p: &Spec, x: f32, z: f32, y: f32, steep: f32) -> u8 {
    let s = p.seed;
    let fine = noise(x / 9.0, z / 9.0, s ^ 200);
    let wide = waves(x / 60.0, z / 60.0, s ^ 300);
    let steep = steep + 0.16 * fine;
    if p.sea > 0 && p.land != SNOWY {
        let over = y - p.water().unwrap_or(0) as f32 * UNIT;
        if over < 1.5 + 1.1 * fine {
            return if steep > 0.6 { ROCK } else { SAND };
        }
    }
    if steep > 0.80 {
        return ROCK;
    }
    match p.land {
        DESERT => {
            if steep > 0.62 { ROCK } else if wide > 0.34 { GRAVEL } else { SAND }
        }
        SNOWY => {
            if steep > 0.70 { ROCK } else { SNOW }
        }
        MOUNTAINS => {
            if y > 120.0 + 34.0 * wide {
                if steep > 0.66 { ROCK } else { SNOW }
            } else if steep > 0.56 || y > 95.0 + 30.0 * wide {
                GRAVEL
            } else {
                GRASS
            }
        }
        _ => {
            if wide > 0.46 && fine > -0.2 { DIRT } else { GRASS }
        }
    }
}

thread_local! {
    static LAST: RefCell<Option<(u8, Spec, Rc<Base>)>> = const { RefCell::new(None) };
}

/// Heights and materials of a map without any change; the last one is kept.
pub fn base(size: u8, spec: Spec) -> Rc<Base> {
    if let Some(b) = LAST.with_borrow(|l| l.as_ref().filter(|l| l.0 == size && l.1 == spec).map(|l| l.2.clone())) {
        return b;
    }
    let n = SIDES[size as usize];
    let half = n as f32 * 2.0;
    let mut h = Vec::with_capacity((n + 1) * (n + 1));
    for j in 0..=n {
        for i in 0..=n {
            let y = height(&spec, half, i as f32 * 4.0 - half, j as f32 * 4.0 - half);
            h.push((y.clamp(LOW, HIGH) * 16.0).round() as i16);
        }
    }
    let w = 2 * n + 1;
    let mut paint = Vec::with_capacity(w * w);
    let at = |i: usize, j: usize| h[j.min(n) * (n + 1) + i.min(n)] as i32;
    for j in 0..w {
        for i in 0..w {
            // twice the height, between two or four points
            let (a, b) = (i / 2, j / 2);
            let y = at(a, b) + at(a + i % 2, b + j % 2);
            let l = i.saturating_sub(1) / 2;
            let t = j.saturating_sub(1) / 2;
            let dx = (at(l + 1, b) - at(l, b)) as f32 / 64.0;
            let dz = (at(a, t + 1) - at(a, t)) as f32 / 64.0;
            let (x, z) = (i as f32 * 2.0 - half, j as f32 * 2.0 - half);
            paint.push(cover(&spec, x, z, y as f32 / 32.0, (dx * dx + dz * dz).sqrt()));
        }
    }
    let b = Rc::new(Base { h, paint });
    LAST.set(Some((size, spec, b.clone())));
    b
}

/// The trees and boulders a new map begins with. These are objects like all
/// others and go into the file.
pub fn plants(m: &Map) -> Vec<Obj> {
    let (p, half) = (&m.spec, m.half());
    let mut found: Vec<(f32, Obj)> = Vec::new();
    const STEP: f32 = 9.0;
    let n = (half / STEP) as i32 - 1;
    let dry = m.water_level().map_or(f32::MIN, |w| w + 0.7);
    for j in -n..=n {
        for i in -n..=n {
            let r = |k: u32| hash(i, j, p.seed ^ (0x5000 + k));
            let x = (i as f32 + 0.8 * r(1) - 0.4) * STEP;
            let z = (j as f32 + 0.8 * r(2) - 0.4) * STEP;
            let d = (x * x + z * z).sqrt();
            let y = m.ground(x, z);
            let slope = (m.ground(x + 2.0, z) - m.ground(x - 2.0, z)).abs().max((m.ground(x, z + 2.0) - m.ground(x, z - 2.0)).abs()) * 0.25;
            if d < 34.0 || y < dry || slope > 0.62 {
                continue;
            }
            // woods and clearings
            let wood = ease(-0.35, 0.45, waves(x / 130.0, z / 130.0, p.seed ^ 900));
            let on = m.paint_at(x, z);
            let (chance, kind) = match (p.land, on) {
                (DESERT, _) => (0.05, if r(3) < 0.55 { kit::BUSH } else { kit::BOULDER }),
                (ISLAND, SAND) => (0.06, if r(3) < 0.6 { kit::BUSH } else { kit::BOULDER }),
                (ISLAND, _) => (0.5 * wood, if r(3) < 0.25 { kit::BUSH } else { kit::TREE }),
                (_, ROCK | GRAVEL | SAND) => (0.05, kit::BOULDER),
                (MOUNTAINS | SNOWY, _) => (0.75 * wood, if r(3) < 0.93 { kit::FIR } else { kit::BUSH }),
                (HILLS, _) => (0.6 * wood, if r(3) < 0.35 { kit::FIR } else if r(3) < 0.5 { kit::BUSH } else { kit::TREE }),
                _ => (0.42 * wood, if r(3) < 0.12 { kit::FIR } else if r(3) < 0.3 { kit::BUSH } else { kit::TREE }),
            };
            let chance = chance * p.green as f32 / 50.0;
            if r(4) >= chance {
                continue;
            }
            // as a whole from 6 to 15 tenths of the usual size
            let usual = kit::kind(kind).unwrap().size;
            let big = (6.0 + 9.0 * r(5)) as u16;
            let o = Obj {
                kind,
                x: (x * 100.0) as i32,
                z: (z * 100.0) as i32,
                ground: true,
                yaw: (r(6) * 3599.0) as u16,
                size: usual.map(|s| s * big / 10),
                ..Default::default()
            };
            found.push((r(7), o));
        }
    }
    // too many: every second or third one goes, evenly
    let keep = 900;
    if found.len() > keep {
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.truncate(keep);
        found.sort_by_key(|f| (f.1.z, f.1.x));
    }
    found.into_iter().map(|f| f.1).collect()
}

/// Unevenness for the brush, -1..1 at a point of the grid.
pub fn rough(i: i32, j: i32, seed: u32) -> f32 {
    noise(i as f32 / 2.3 + 0.2, j as f32 / 2.3 + 0.7, seed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Files are read against these landscapes: never change these numbers.
    #[test]
    fn landscapes_stay_what_they_are() {
        let sum = |land: u8| {
            let spec = Spec { land, rough: 60, sea: if land == ISLAND { 8 } else { 0 }, seed: 1234, green: 50 };
            let b = base(0, spec);
            let mut h = 0xcbf2_9ce4_8422_2325u64;
            b.h.iter().flat_map(|v| v.to_le_bytes()).chain(b.paint.iter().copied()).for_each(|v| h = (h ^ v as u64).wrapping_mul(0x0100_0000_01b3));
            h
        };
        let now: [u64; 6] = std::array::from_fn(|k| sum(k as u8));
        assert_eq!(now, GOLDEN, "{now:#018x?}");
    }

    const GOLDEN: [u64; 6] =
        [0x8e0ca7a5ca82962b, 0x6225ba8c8c0b4399, 0xf73a2c5984c1c4a0, 0x5235abee0ef2a05d, 0x6ca886d876e378b2, 0x8252b364fa65a181];

    #[test]
    fn new_maps_can_be_started_from() {
        for land in 0..6 {
            for seed in 0..5 {
                for size in 0..2 {
                    let spec = Spec { land, rough: 100, sea: if land == ISLAND { 8 } else { 0 }, seed, green: 100 };
                    let m = Map::new(size, spec);
                    let (x, z, _) = m.start();
                    let y = m.ground(x, z);
                    assert!(x.hypot(z) < 90.0, "land {land} seed {seed}: start at {x} {z}");
                    assert!(m.water_level().is_none_or(|w| y > w + 0.5), "land {land} seed {seed}: under water");
                    assert!((m.ground(x + 3.0, z) - y).abs() < 1.6, "land {land} seed {seed}: steep");
                    let (lo, hi) = m.h.iter().fold((i16::MAX, i16::MIN), |a, h| (a.0.min(*h), a.1.max(*h)));
                    assert!(hi as f32 * UNIT < 600.0 && lo as f32 * UNIT > -110.0);
                }
            }
        }
    }
}
