//! Makes the server's maps (server/src/maps/) from the worlds of the game and
//! checks that they still agree. After a change of a world:
//! `cargo test --release make_server_maps -- --ignored`
use super::*;
use crate::{bots::tests::Land, local::MAPS, local::solid::*};

fn file(map: &str) -> String {
    format!("server/src/maps/{map}.bin")
}

/// The numbers in a file, before they are packed.
#[derive(PartialEq, Default)]
struct Raw {
    pad: [f32; 3],
    side: usize,
    bounds: [f32; 4],
    h: Vec<i32>,
    tiles: usize,
    rock: Vec<bool>,
    /// kind, lower corner, size
    boxes: Vec<(u8, [i32; 3], [i32; 3])>,
    posts: Vec<[i32; 5]>,
    nx: usize,
    nz: usize,
    corner: [f32; 2],
    runs: Vec<Vec<(i32, i32)>>,
}

fn raw(sc: &wing::Scene) -> Raw {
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
        r.h = sc.terr.h.iter().map(|h| (h / H_STEP - 0.01).floor() as i32).collect();
        r.side = (r.h.len() as f32).sqrt().round() as usize;
        let (ox, oz, sx, sz) = active_map_bounds();
        r.bounds = [ox, oz, sx, sz];
    }
    if let Some(c) = places::solid_columns::make() {
        let n = (2.0 * c.half) as usize;
        r.tiles = (2.0 * c.half / TILE) as usize;
        (r.rock, r.runs, r.nx, r.nz, r.corner) = (c.rock, c.runs, n, n, [-c.half; 2]);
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
    r.boxes.sort_by_key(|b| (b.1[0] >> 11, b.1[2], b.1[0], b.1[1]));
    // what somebody may have broken stops nothing here
    let unit = |v: f32| (v / B_STEP).round() as i32;
    r.posts = sc.obstacles.iter().filter(|o| o.hp == f32::INFINITY).map(|o| [unit(o.p.x), unit(o.p.y), unit(o.p.z), unit(o.r), unit(o.top())]).collect();
    r.posts.sort_by_key(|p| (p[0] >> 11, p[2], p[0]));
    r
}

impl Raw {
    fn pack(&self) -> Vec<u8> {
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

fn lock() -> std::sync::MutexGuard<'static, ()> {
    TEST_GLOBALS.lock().unwrap_or_else(|e| e.into_inner())
}

#[test]
#[ignore]
fn make_server_maps() {
    let _g = lock();
    let mut sum = 0;
    for m in MAPS {
        let land = Land::new(m);
        let t = std::time::Instant::now();
        let r = raw(&land.scene());
        let b = r.pack();
        sum += b.len();
        let t1 = t.elapsed();
        let t = std::time::Instant::now();
        let s = Solid::read(&b).expect("it can be read again");
        println!("T {m}: {} bytes, {} boxes, {} trees and rocks, {} solid stretches; made in {t1:.1?}, read in {:.1?}, {} kB in memory", b.len(), r.boxes.len(), r.posts.len(), r.runs.iter().map(Vec::len).sum::<usize>(), t.elapsed(), s.size() / 1024);
        std::fs::write(file(m), b).unwrap();
    }
    println!("T {sum} bytes in all");
    voxel::leave();
    places::leave();
}

struct Rnd(u32);
impl Rnd {
    fn u(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    fn s(&mut self) -> f32 {
        self.u() * 2.0 - 1.0
    }
    fn dir(&mut self) -> Vec3 {
        Vec3::new(self.s(), self.s() * 0.5, self.s()).normalize_or(Vec3::X)
    }
}

/// Is this what the game has now? Another machine may round differently.
fn same(old: &[u8], new: &Raw) -> bool {
    let b = new.pack();
    let far = |a: &Solid, b: &Solid| dist(a.pad, b.pad) > 0.1 || a.differs(b);
    old == b || Solid::read(old).zip(Solid::read(&b)).is_some_and(|(a, b)| !far(&a, &b))
}

/// Two answers for shots at random, along the ground, and past edges.
/// SM_N: how many on each map.
#[test]
fn the_server_knows_the_worlds_and_stops_no_free_shot() {
    let _g = lock();
    let n: u32 = std::env::var("SM_N").ok().and_then(|n| n.parse().ok()).unwrap_or(15_000);
    let (mut old, mut all) = (Vec::new(), [0u32; 3]);
    for m in MAPS {
        let land = Land::new(m);
        let sc = land.scene();
        let Ok(data) = std::fs::read(file(m)) else { panic!("{m} is missing: cargo test --release make_server_maps -- --ignored") };
        if !same(&data, &raw(&sc)) {
            old.push(m);
            continue;
        }
        let s = Solid::read(&data).unwrap();
        let pad = active_pad().0;
        let mut r = Rnd(0x1234_5677);
        let boxes: Vec<(Vec3, Vec3)> = sc.landmarks.iter().map(|l| (l.0, l.1 * 0.5)).chain(sc.structs.iter().map(|s| (s.c, s.h))).filter(|b| b.1.x < 200.0).collect();
        let (mut wrong, mut wall, mut caught, mut cost, mut worst) = (0, 0, 0, 0.0, String::new());
        for i in 0..n {
            let reach = if i % 3 == 0 { 700.0 } else { 160.0 };
            let mut from = pad + Vec3::new(r.s() * reach, 0.0, r.s() * reach);
            from.y = sc.terr.under(from.with_y(pad.y + r.u() * 60.0)) + 0.1 + r.u() * r.u() * 60.0;
            let mut dir = r.dir();
            let max = GUNS_MAX * (0.1 + 0.9 * r.u());
            match i % 4 {
                // past the edge of a box, a hair beside it or not
                0 | 1 if !boxes.is_empty() => {
                    let (c, h) = boxes[(r.u() * boxes.len() as f32) as usize];
                    let mut q = Vec3::new(r.s(), r.s(), r.s());
                    let k = (r.u() * 3.0) as usize % 3;
                    for a in (0..3).filter(|a| *a != k) {
                        q[a] = q[a].signum() * (1.0 + r.s() * r.u() * 0.4 / h[a].max(0.1));
                    }
                    let q = c + h * q;
                    from = q + r.dir() * (2.0 + r.u() * 120.0);
                    dir = (q - from).normalize_or(Vec3::X);
                }
                2 => {
                    // over the ground, just so or not
                    let mut q = from + dir * max * 0.7;
                    q.y = sc.terr.height(q.x, q.z) + r.s() * 1.5;
                    dir = (q - from).normalize_or(Vec3::X);
                }
                _ => {}
            }
            let free = pvp::ray(&sc, from, dir, max);
            if s.stops_shot(from.into(), (from + dir * free).into()) {
                wrong += 1;
                worst = format!("from {from} to {} ({free} m)", from + dir * free);
            }
            // somebody well behind the wall
            if free + 5.0 < max {
                let t = std::time::Instant::now();
                let stopped = s.stops_shot(from.into(), (from + dir * (free + 5.0 + r.u() * (max - free - 5.0))).into());
                cost += t.elapsed().as_secs_f64();
                wall += 1;
                caught += stopped as u32;
            }
        }
        println!("T {m:<16} {n} shots, wrongly stopped {wrong}; {wall} into something, stopped {:.2} %, {:.2} us each", 100.0 * caught as f32 / wall as f32, cost * 1e6 / wall as f64);
        assert!(wrong == 0, "{m}: {wrong} free shots stopped, e.g. {worst}");
        assert!(caught as f32 > 0.9 * wall as f32, "{m}: only {caught} of {wall} stopped");
        all = [all[0] + n, all[1] + wall, all[2] + caught];
    }
    voxel::leave();
    places::leave();
    println!("T in all {} shots, {} of {} into something stopped", all[0], all[2], all[1]);
    assert!(old.is_empty(), "the server has other worlds: {old:?}. Run cargo test --release make_server_maps -- --ignored");
}

const GUNS_MAX: f32 = 400.0;
