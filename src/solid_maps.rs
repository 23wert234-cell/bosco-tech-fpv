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
    let mut targets = String::new();
    for m in MAPS {
        let land = Land::new(m);
        let t = std::time::Instant::now();
        let r = raw(&land.scene());
        let b = r.pack();
        sum += b.len();
        targets.extend(rounds(m, &land));
        let t1 = t.elapsed();
        let t = std::time::Instant::now();
        let s = Solid::read(&b).expect("it can be read again");
        println!("T {m}: {} bytes, {} boxes, {} trees and rocks, {} solid stretches; made in {t1:.1?}, read in {:.1?}, {} kB in memory", b.len(), r.boxes.len(), r.posts.len(), r.runs.iter().map(Vec::len).sum::<usize>(), t.elapsed(), s.size() / 1024);
        std::fs::write(file(m), b).unwrap();
    }
    // of maps that are gone
    for f in std::fs::read_dir("server/src/maps").unwrap().flatten() {
        let name = f.file_name().into_string().unwrap();
        if name.strip_suffix(".bin").is_some_and(|m| !MAPS.contains(&m)) {
            std::fs::remove_file(f.path()).unwrap();
        }
    }
    let list: String = MAPS.iter().map(|m| format!("    (\"{m}\", include_bytes!(\"{m}.bin\")),\n")).collect();
    std::fs::write("server/src/maps/list.in", format!("&[\n{list}]\n")).unwrap();
    std::fs::write("server/src/maps/rounds.in", format!("&[\n{targets}]\n")).unwrap();
    println!("T {sum} bytes in all");
    voxel::leave();
    places::leave();
}

/// The targets of Kamikaze on this map, as the server has them.
fn rounds(map: &str, land: &Land) -> Option<String> {
    use std::fmt::Write;
    if !crate::local::allowed(map, 2) {
        return None;
    }
    let (ox, oz, sx, sz) = active_map_bounds();
    let mut s = format!("    (\"{map}\", [{ox:?}, {oz:?}, {sx:?}, {sz:?}], &[\n");
    let seed = world_hash_u32(map) ^ course_seed(map, "FREESTYLE").to_bits();
    for t in spawn_kamikaze_targets(active_pad().0, land.scene().terr, seed) {
        writeln!(s, "        t({}, [{:?}, {:?}], [{:?}, {:?}], {:?}, {:?}, {:?}),", t.kind as u8, t.center.x, t.center.z, t.rx, t.rz, t.speed, t.phase, t.dir).unwrap();
    }
    Some(s + "    ]),\n")
}

/// Only the targets: `cargo test --release make_server_rounds -- --ignored`
#[test]
#[ignore]
fn make_server_rounds() {
    let _g = lock();
    let list: String = MAPS.iter().filter_map(|m| rounds(m, &Land::new(m))).collect();
    std::fs::write("server/src/maps/rounds.in", format!("&[\n{list}]\n")).unwrap();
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
    let only = std::env::var("SM_ONLY").unwrap_or_default();
    for m in MAPS.into_iter().filter(|m| only.is_empty() || only.split(',').any(|o| o == *m)) {
        let land = Land::new(m);
        let sc = land.scene();
        let Ok(data) = std::fs::read(file(m)) else {
            println!("T {m} has no data and won't be checked: cargo test --release make_server_maps -- --ignored");
            continue;
        };
        let has = std::fs::read_to_string("server/src/maps/rounds.in").unwrap();
        if !same(&data, &raw(&sc)) || rounds(m, &land).is_some_and(|r| !has.contains(&r)) {
            old.push(m);
            continue;
        }
        let s = Solid::read(&data).unwrap();
        let pad = active_pad().0;
        let mut r = Rnd(0x1234_5677);
        let boxes: Vec<(Vec3, Vec3)> = sc.landmarks.iter().map(|l| (l.0, l.1 * 0.5)).chain(sc.structs.iter().map(|s| (s.c, s.h))).filter(|b| b.1.x < 200.0).collect();
        let wet = water_rects(&sc.landmarks);
        let (mut leaks, mut wrong, mut wall, mut caught, mut cost, mut worst) = (0, 0, 0, 0, 0.0, String::new());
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
            // (nobody shoots from under the sea)
            if wet.iter().any(|w| from.y < w.top && (from.x - w.x).abs() < w.hx && (from.z - w.z).abs() < w.hz && w.hx > 500.0) {
                continue;
            }
            let free = pvp::ray(&sc, from, dir, max);
            // a line can slip through the seam of two squares of rock, and then
            // the game lets it pass through the whole mountain
            let in_rock = || (0..(free * 10.0) as u32).filter(|k| places::active() && places::solid::is_solid(from + dir * (*k as f32 * 0.1))).count() > 5;
            let stopped = s.stops_shot(from.into(), (from + dir * free).into());
            if stopped && in_rock() {
                leaks += 1;
            } else if stopped {
                wrong += 1;
                let far = (1..(free * 5.0) as u32).map(|k| k as f32 * 0.2).find(|k| s.stops_shot(from.into(), (from + dir * *k).into())).unwrap_or(free);
                println!("T   {m}: shot from {from} along {dir} is stopped at {}", from + dir * far);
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
        println!("T {m:<16} {n} shots, wrongly stopped {wrong}, through a seam {leaks}; {wall} into something, stopped {:.2} %, {:.2} us each", 100.0 * caught as f32 / wall as f32, cost * 1e6 / wall as f64);
        assert!(wrong == 0, "{m}: {wrong} free shots stopped, e.g. {worst}");
        assert!(leaks * 1000 < n, "{m}: {leaks} through seams");
        // (a town full of eaves, chimneys and masts: more edges to graze)
        let least = if m == places::COVE { 0.8 } else { 0.9 };
        assert!(caught as f32 > least * wall as f32, "{m}: only {caught} of {wall} stopped");
        all = [all[0] + n, all[1] + wall, all[2] + caught];
    }
    voxel::leave();
    places::leave();
    println!("T in all {} shots, {} of {} into something stopped", all[0], all[2], all[1]);
    assert!(old.is_empty(), "the server has other worlds: {old:?}. Run cargo test --release make_server_maps -- --ignored");
}

const GUNS_MAX: f32 = 400.0;

// ---- honest pilots, and others ----

use crate::bots::tests::Arena;
use crate::local::{maps, room::checks::Check, room::envelope::*, room::*};
use crate::net::{proto::*, state_of};
use std::sync::Arc;

/// Everything some pilots told the server: when, who, what.
#[derive(Default)]
struct Tape {
    said: Vec<(u32, u16, C2S)>,
    /// from then on it is this round
    rounds: Vec<(u32, u8)>,
    class: std::collections::BTreeMap<u16, usize>,
}

/// What a line does to it.
struct Net {
    name: &'static str,
    /// ms one way, and how much it varies
    delay: f32,
    jitter: f32,
    /// share of messages that have to be sent again
    loss: f32,
    /// ms the clock is off, another way every few seconds
    skew: f32,
}

const NETS: [Net; 4] = [
    Net { name: "at home", delay: 1.0, jitter: 1.0, loss: 0.0, skew: 1.0 },
    Net { name: "300 ms ping", delay: 150.0, jitter: 20.0, loss: 0.0, skew: 20.0 },
    Net { name: "300 ms, 5 % loss", delay: 150.0, jitter: 60.0, loss: 0.05, skew: 60.0 },
    Net { name: "awful", delay: 250.0, jitter: 250.0, loss: 0.08, skew: 100.0 },
];

fn checked(map: &str, mode: u8) -> World {
    let mut w = World::new(5).on_map(map).with_check(Check::Log, maps::data);
    w.wait_for_map(mode);
    w
}

/// Plays a tape to a server over a line: what it noted about each pilot, and
/// the shots it passed on.
fn play(map: &str, mode: u8, tape: &Tape, net: &Net, seed: u32) -> (Vec<(usize, [u32; FAULTS.len()])>, usize) {
    let mut w = checked(map, mode);
    let mut r = Rnd(seed | 1);
    let outs: Vec<(u16, u16, usize, Arc<Out>)> = tape.class.iter().map(|(&id, &class)| {
        let out = Arc::new(Out::default());
        let mut craft = [0u8; 11];
        (craft[0], craft[10]) = (class as u8, 1);
        (id, w.join(mode, id as u64 + 1, "P", craft, 0, [0; 2], out.clone(), 900).unwrap(), class, out)
    }).collect();
    let mut mail: Vec<(u32, u16, C2S)> = Vec::new();
    for (id, new, ..) in &outs {
        let (mut last, mut off, mut turn) = (0.0f32, 0.0f32, 0);
        for (at, _, m) in tape.said.iter().filter(|m| m.1 == *id) {
            if *at > turn {
                (off, turn) = (r.s() * net.skew, at + 2_000 + (r.u() * 5_000.0) as u32);
            }
            let again = if r.u() < net.loss { 200.0 + 2.0 * net.delay } else { 0.0 };
            // nothing overtakes on one connection
            last = last.max(*at as f32 + net.delay + r.u() * net.jitter + again);
            let by = |t: u32| t.wrapping_add_signed(off as i32);
            let m = match m.clone() {
                C2S::State(s) => C2S::State(State { t: by(s.t), ..s }),
                C2S::Fire(s) => C2S::Fire(Shot { t: by(s.t), seen: by(s.seen), victim: outs.iter().find(|o| o.0 == s.victim).map_or(0, |o| o.1), ..s }),
                m => m,
            };
            // as it comes out at the other end
            mail.push((last as u32, *new, C2S::decode(&m.encode()).unwrap()));
        }
    }
    mail.sort_by_key(|m| m.0);
    let (mut ticks, mut shots) = (0, 0);
    for (at, id, m) in mail {
        while ticks * 33 < at {
            ticks += 1;
            w.tick(ticks * 33, ticks);
            for m in outs[0].3.now() {
                shots += if let Some(S2C::Shots(l)) = S2C::decode(&m) { l.len() } else { 0 };
            }
            outs[1..].iter().for_each(|o| drop(o.3.now()));
        }
        let room = &mut w.rooms[mode as usize];
        let (began, round) = tape.rounds.iter().rev().find(|r| r.0 <= at).copied().unwrap_or((0, 1));
        (room.round, room.phase, room.at) = (round, P_RUNNING, began);
        w.message(mode, id, m, at);
    }
    (outs.iter().map(|o| (o.2, w.faults(mode, o.1))).collect(), shots)
}

/// Sticks held for a while at random: full throttle, dives, flips, walls.
#[derive(Clone, Copy, Default)]
struct Wild {
    until: f32,
    st: [f32; 4],
    acro: bool,
}

/// All classes at once, for `secs`, at `fps`; now and then a new round, and
/// a window in the background.
fn wild(map: &str, secs: f32, fps: f32, seed: u32) -> (Tape, Vec<(f32, f32, u32, f32, u32)>) {
    let mut w = crate::phys_tests::load(map, None);
    let mut r = Rnd(seed);
    let mut tape = Tape { rounds: vec![(0, 1)], ..Tape::default() };
    let n = DRONE_SPECS.len();
    let mut sims: Vec<_> = (0..n).map(|c| crate::phys_tests::Sim::new(c, &w)).collect();
    let mut how = vec![Wild::default(); n];
    // jump, next state, next shot, way asleep until, start place, new round at
    let mut more = vec![(0u8, 0.0f32, 0.0f32, 0.0f32, Vec3::ZERO, 0.0f32); n];
    let mut told: Vec<Option<(f32, State)>> = vec![None; n];
    let mut top = vec![(0.0f32, 0.0f32, 0u32, 0.0f32, 0u32); n];
    let (mut t, mut round_at, mut round) = (0.0f32, 30.0, 1u8);
    for (i, s) in sims.iter_mut().enumerate() {
        tape.class.insert(i as u16 + 1, i);
        let sc = wing::Scene { gates: &[], terr: &w.terr, landmarks: &w.lm, structs: &w.structs, obstacles: &w.obs };
        pvp::settle(&mut s.d, &sc, i as u32, None);
        (s.d.on_pad, s.block_from, more[i].4) = (is_wing(i), s.d.pos, s.d.pos);
    }
    while t < secs {
        // the game stretches time below 20 frames a second
        let dt = (1.0 / fps * (0.7 + 0.6 * r.u())).min(0.1);
        t += dt;
        let now = 1000 + (t * 1000.0) as u32;
        if t > round_at {
            (round_at, round) = (t + 30.0, round + 1);
            tape.rounds.push((now, round));
            more.iter_mut().for_each(|m| m.5 = t + r.u() * 0.4);
        }
        for i in 0..n {
            if t < more[i].3 {
                continue;
            }
            if r.u() < 0.0003 {
                more[i].3 = t + r.u() * 8.0;
            }
            let h = &mut how[i];
            if t > h.until {
                h.until = t + 0.2 + r.u() * 2.0;
                let full = |v: f32| (v * 1.6).clamp(-1.0, 1.0);
                let dive = r.u() < 0.2;
                h.st = [full(r.s()), full(r.s()), r.s(), if dive { 0.0 } else { (r.u() * 1.4).min(1.0) }];
                h.acro = r.u() < 0.5;
                if r.u() < 0.35 {
                    // straight on, as fast as it goes
                    h.st = [if h.acro { 0.0 } else { -1.0 }, 0.0, 0.0, 1.0];
                    h.until += 3.0;
                }
            }
            let s = &mut sims[i];
            // back to the fight before it is over the hills
            if s.d.pos.y > active_pad().0.y + 140.0 {
                h.st[3] = 0.0;
            }
            s.d.acro = h.acro;
            s.d.soc = 1.0;
            if s.d.on_pad && t > 1.0 {
                s.d.on_pad = false;
            }
            let turtle = s.d.mot.turtle;
            let (was, v, was_rot) = (s.d.crash_t, s.d.vel, s.d.rot);
            // the fastest rates there are, for every other class
            let k = if i % 2 == 0 { SENS_LEVELS[SENS_LEVELS.len() - 1] } else { 1.0 };
            s.frame(&mut w, dt.min(0.05), h.st, 2.0, RATE_PROFILE_MULT[0].map(|r| r * k));
            top[i].3 = top[i].3.max(if s.d.crash_t > 0.0 { 0.0 } else { was_rot.angle_between(s.d.rot).to_degrees() / dt.min(0.05) });
            if was <= 0.0 && s.d.crash_t > 0.0 {
                top[i].2 += 1;
                // what Kamikaze makes of it
                tape.said.push((now, i as u16 + 1, C2S::Blast { pos: s.d.pos.into(), mask: MASK_UNKNOWN, look: [1, 1] }));
            } else if s.d.crash_t <= 0.0 && was <= 0.0 {
                top[i].0 = top[i].0.max(s.d.vel.length());
                top[i].1 = top[i].1.max((s.d.vel.length() - v.length()) / dt.min(0.05));
            }
            top[i].4 += (s.d.mot.turtle && !turtle) as u32;
            let again = more[i].5 > 0.0 && t > more[i].5;
            if was > 0.0 && s.d.crash_t <= 0.0 || again {
                let sc = wing::Scene { gates: &[], terr: &w.terr, landmarks: &w.lm, structs: &w.structs, obstacles: &w.obs };
                if again {
                    let (class, d) = (s.d.class, Drone::new());
                    s.d = d;
                    s.d.class = class;
                    place_on_pad(&mut s.d, &w.terr);
                    s.d.on_pad = false;
                    more[i].5 = 0.0;
                }
                pvp::settle(&mut s.d, &sc, (r.u() * 1000.0) as u32, None);
                (s.block_from, more[i].4) = (s.d.pos, s.d.pos);
            }
            let d = &sims[i].d;
            let id = i as u16 + 1;
            if t > more[i].2 && d.crash_t <= 0.0 {
                more[i].2 = t + 0.12;
                let sc = wing::Scene { gates: &[], terr: &w.terr, landmarks: &w.lm, structs: &w.structs, obstacles: &w.obs };
                let dir = pvp::gun_dir(d, i % 6);
                let free = pvp::ray(&sc, d.pos, dir, GUNS[0].range);
                let all = sims.iter().enumerate().filter(|o| o.0 != i && o.1.d.crash_t <= 0.0).map(|(k, o)| (k as u16 + 1, o.d.pos, k));
                let hit = pvp::first_hit(d.pos, dir, free, all);
                let to = hit.map_or(d.pos + dir * free, |h| h.1);
                tape.said.push((now, id, C2S::Fire(Shot { t: now, from: d.pos.into(), to: to.into(), victim: hit.map_or(0, |h| h.0), seen: now, pellets: 1 })));
            }
            if t > more[i].1 {
                more[i].1 = (more[i].1 + 1.0 / 30.0).max(t);
                let flags = if d.pos.distance(more[i].4) < 1.0 && d.crash_t <= 0.0 { F_ON_PAD } else { 0 };
                // as `NetClient::send_state` does it
                let far = |(at, l): (f32, State)| d.pos.distance(l.pos.into()) > 2.0 + 2.0 * (t - at) * d.vel.length().max(Vec3::from(l.vel).length());
                more[i].0 = more[i].0.wrapping_add(told[i].is_some_and(far) as u8);
                let s = state_of(d, now, 1, flags, more[i].0, [0.0; 3]);
                told[i] = Some((t, s));
                tape.said.push((now, id, C2S::State(s)));
            }
        }
    }
    (tape, top)
}

/// SM_MAPS, SM_SECS, SM_RUNS: more of it.
fn setting(k: &str, d: &str) -> String {
    std::env::var(k).unwrap_or(d.into())
}

fn honest(what: &str, map: &str, tape: &Tape) {
    let states = tape.said.iter().filter(|m| matches!(m.2, C2S::State(_))).count();
    let hits = tape.said.iter().filter(|m| matches!(m.2, C2S::Fire(Shot { victim: 1.., .. }))).count();
    for (k, (mode, net)) in [3, 2].into_iter().flat_map(|m| NETS.iter().map(move |n| (m, n))).enumerate() {
        let (noted, shots) = play(map, mode, tape, net, 77 + k as u32);
        println!("T {map:<12} mode {mode} {what:<8} {:<17} {states} poses, {} others, {hits} hits; {shots} shots passed on, alarms {:?}", net.name, tape.said.len() - states, noted.iter().fold([0; FAULTS.len()], |a, n| std::array::from_fn::<u32, { FAULTS.len() }, _>(|i| a[i] + n.1[i])));
        for (class, f) in noted {
            assert!(f[..Fault::Rock as usize] == [0; Fault::Rock as usize], "{map}, {what}, {}: class {class}, {:?}", net.name, FAULTS.iter().zip(f).filter(|f| f.1 > 0).collect::<Vec<_>>());
        }
    }
}

/// Whatever honest pilots do on whatever line: nothing is ever noted.
#[test]
fn honest_pilots_never_notice_the_checks() {
    let _g = lock();
    let secs: f32 = setting("SM_SECS", "45").parse().unwrap();
    let runs: u32 = setting("SM_RUNS", "1").parse().unwrap();
    for map in setting("SM_MAPS", "ParisSeine,OldForge,FrostDam,BlockWorld,Petra").split(',') {
        for run in 0..runs {
            for fps in [60.0, 15.0, 144.0] {
                let (tape, top) = wild(map, secs, fps, 11 + run * 1000 + fps as u32);
                println!("T {map} at {fps} fps, class: m/s, m/s2, crashes, deg/s, turtles: {}", top.iter().enumerate().map(|(i, t)| format!("{i}: {:.0} {:.0} {} {:.0} {}", t.0, t.1, t.2, t.3, t.4)).collect::<Vec<_>>().join(", "));
                honest("wild", map, &tape);
            }
        }
    }
    voxel::leave();
    places::leave();
}

fn bot_fight(map: &str, secs: f32, seed: u64) -> Tape {
    let all = [(3, 5), (2, 9), (1, 6), (3, 4), (0, 10), (2, 12), (3, 8)];
    let mut a = Arena::new(Land::new(map), &all, seed);
    a.w = std::mem::replace(&mut a.w, World::new(0)).on_map(map).with_check(Check::On, maps::data);
    a.w.wait_for_map(3);
    // the one of this arena knows no blocks or rocks, and flies through them
    let me = (!places::solid::active()).then(|| a.beginner(true));
    a.w = std::mem::replace(&mut a.w, World::new(0)).with_bots(all.len() + 1 + me.is_some() as usize, 0);
    let mut tape = Tape::default();
    for _ in 0..(secs * 62.5) as usize {
        a.step(0.016);
        let round = a.w.rooms[3].round;
        if tape.rounds.last().is_none_or(|r| r.1 != round) {
            tape.rounds.push((a.now, round));
        }
    }
    tape.said = std::mem::take(&mut a.tape);
    tape.class = a.jobs.iter().map(|j| (j.id, j.class)).chain(me.map(|m| (m, 5))).collect();
    for id in tape.class.keys() {
        assert_eq!(a.w.faults(3, *id)[..Fault::Rock as usize], [0; Fault::Rock as usize], "{map}: {id} in the very room");
    }
    println!("T {map}: {} kills, {} hits", a.kills.len(), a.hurts.len());
    tape
}

#[test]
fn bots_pass_the_checks_like_pilots() {
    let _g = lock();
    let secs: f32 = setting("SM_SECS", "60").parse().unwrap();
    for map in setting("SM_MAPS", "ParisSeine,OldForge,BlockWorld,Landwasser").split(',') {
        honest("bots", map, &bot_fight(map, secs, 3));
    }
    voxel::leave();
    places::leave();
}

/// AFTER A CRASH: REAL in a race and in Freestyle, as the server of today sees
/// it: a wreck that lies for long, a flight on from there, the way back to the
/// start. It notes nothing, and takes the gates and the seconds.
#[test]
fn staying_down_after_a_crash_is_fine_for_the_server() {
    let _g = lock();
    let mut w = crate::phys_tests::load("QuarryValley", None);
    let mut s = crate::phys_tests::Sim::new(5, &w);
    let (mut tape, mut told, mut jump, mut t) = (Tape { rounds: vec![(0, 1)], ..Tape::default() }, None::<(f32, State)>, 0u8, 0.0f32);
    tape.class.insert(1, 5);
    (s.d.on_pad, s.d.real, s.d.racing, s.d.acro) = (false, true, true, false);
    let mut fly = |s: &mut crate::phys_tests::Sim, w: &mut crate::phys_tests::World, secs: f32, st: [f32; 4]| {
        for i in 0..(secs * 60.0) as usize {
            t += 1.0 / 60.0;
            s.frame(w, 1.0 / 60.0, st, 0.0, [1.0; 3]);
            if i % 2 == 0 {
                let d = &s.d;
                jump += told.is_some_and(|(at, l)| d.pos.distance(l.pos.into()) > 2.0 + 2.0 * (t - at) * d.vel.length().max(Vec3::from(l.vel).length())) as u8;
                let m = state_of(d, 1000 + (t * 1000.0) as u32, 1, 0, jump, [0.0; 3]);
                told = Some((t, m));
                tape.said.push((1000 + (t * 1000.0) as u32, 1, C2S::State(m)));
            }
        }
    };
    fly(&mut s, &mut w, 2.0, [0.0, 0.0, 0.0, 0.8]);
    fly(&mut s, &mut w, 3.0, [-0.8, 0.0, 0.0, 0.7]);
    s.d.crash(12.0, Vec3::Y);
    fly(&mut s, &mut w, 30.0, [0.0; 4]);
    assert!(s.d.down.on && s.d.fined == 0 && s.d.pos.distance(active_pad().0) > 13.0, "{}", s.d.pos);
    s.d.back_to_start(&w.gates, &w.terr);
    fly(&mut s, &mut w, 1.0, [0.0; 4]);
    fly(&mut s, &mut w, 3.0, [-0.5, 0.0, 0.0, 0.8]);
    assert!(!s.d.down.on && s.d.fined == 2000);
    for (mode, net) in [0, 1].into_iter().flat_map(|m| NETS.iter().map(move |n| (m, n))) {
        let (noted, _) = play("QuarryValley", mode, &tape, net, 5);
        assert!(noted.iter().all(|n| n.1 == [0; FAULTS.len()]), "mode {mode}, {}: {noted:?}", net.name);
    }
}

/// The time for a shorter way back goes to the server with the next gate; what
/// it makes of it is the result, and all pilots get the same.
#[test]
fn the_price_of_a_way_back_counts_the_same_for_everybody() {
    let mut w = World::new(5);
    let outs: Vec<_> = (0..3u64).map(|i| {
        let out = Arc::new(Out::default());
        (w.join(0, i + 1, "P", [0; 11], 0, [0; 2], out.clone(), 900).unwrap(), out)
    }).collect();
    (w.rooms[0].round, w.rooms[0].phase, w.rooms[0].at) = (1, P_RUNNING, 1000);
    // the first is the fastest, but went back twice; the third in an old
    // version that is always 2 s
    let fined = [[0, 36_300, 43_700], [0, 0, 0], [0, 2000, 2000]];
    let mut d = Drone::new();
    for gate in 1..=3usize {
        for (i, (id, _)) in outs.iter().enumerate() {
            let t = 1000 + gate as u32 * 10_000 + i as u32 * 1000;
            (d.next, d.fined) = (gate, fined[i][gate - 1]);
            let m = crate::net::gate_of(&d, 1, 3, t);
            w.message(0, *id, C2S::decode(&m.encode()).unwrap(), t + 40);
        }
    }
    w.tick(33_100, 1);
    let want: Vec<(u16, u8, u32)> = vec![(outs[1].0, 1, 31_000), (outs[2].0, 1, 34_000), (outs[0].0, 1, 73_700)];
    for (_, out) in &outs {
        let last = out.now().iter().filter_map(|m| match S2C::decode(m) { Some(S2C::Standings { list, .. }) => Some(list), _ => None }).last().unwrap();
        assert_eq!(last.iter().map(|s| (s.id, s.flags, s.time)).collect::<Vec<_>>(), want);
    }
}

/// The limits are well above what each class reaches in its fastest build,
/// whatever its attitude, in a storm.
#[test]
fn limits_leave_room_for_every_aircraft() {
    let _g = lock();
    voxel::leave();
    places::leave();
    set_active_map_bounds(-1000.0, -1430.0, 2000.0, 2000.0);
    let terr = Terrain { h: vec![-90_000.0; 161 * 161] };
    for class in 0..DRONE_SPECS.len() {
        let (mut v, mut a) = (0.0f32, 0.0f32);
        for (frame, batt, prop) in [(3, 0, 1), (0, 1, 0)] {
            let build = DroneBuild { frame_style: frame, batt_spec: batt, prop_style: prop, motor_kv: 2, cam_mount: 2, ..DroneBuild::default() };
            let spec = effective_drone_spec(DRONE_SPECS[class], wing::build_for(class, build));
            // a fresh pack, and one that isn't simulated (never sags)
            for (tilt, steady) in (0..=180).step_by(10).flat_map(|t| [(t, false), (t, true)]) {
                let mut d = Drone::new();
                (d.class, d.on_pad, d.pos, d.steady) = (class, false, Vec3::Y * 100.0, steady);
                d.wing.phase = wing::Phase::Air;
                let rot = orient(0.0, -(tilt as f32).to_radians(), 0.0);
                d.vel = rot * Vec3::NEG_Z * if is_wing(class) { 20.0 } else { 0.0 };
                for _ in 0..1500 {
                    (d.rot, d.soc) = (rot, 1.0);
                    if is_wing(class) {
                        d.pack_v = 25.2;
                    }
                    d.gust = Vec3::new(3.0, 0.0, -3.0);
                    // (below the ceiling)
                    d.pos.y = 100.0;
                    let was = d.vel;
                    d.update(1.0 / 60.0, 0.0, 0.0, 0.0, 1.0, 2.0, [1.0; 3], &mut [], &terr, true, spec);
                    v = v.max(d.vel.length());
                    a = a.max((d.vel.length() - was.length()) * 60.0);
                }
            }
        }
        let (top, acc) = limits(class as u8);
        println!("T class {class:>2}: {v:.0} m/s of {top}, {a:.0} m/s2 of {acc}");
        assert!(v * 1.2 < top, "class {class}: {v} m/s, limit {top}. Adjust LIMITS in server/src/envelope.rs");
        assert!(a * 1.1 < acc, "class {class}: {a} m/s2, limit {acc}. Adjust LIMITS in server/src/envelope.rs");
        // a server that does not know the class measures it by the one it travels as
        let (top, acc) = limits(craft_out([class as u8; 11])[0]);
        assert!(v * 1.15 < top && a * 1.1 < acc, "class {class}: {v} m/s, {a} m/s2, on an older server {top} and {acc}");
    }
    assert_eq!(LIMITS.len(), DRONE_SPECS.len(), "a new class needs its limits");
}
