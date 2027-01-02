//! Fields on every map, and rounds of bots and simulated pilots.
use super::super::tests::Sim;
use super::super::super::{maps, votes};
use super::*;

/// `cargo test --release fields_on_all_maps -- --nocapture`
#[test]
fn fields_on_all_maps() {
    let mut none = Vec::new();
    for m in votes::MAPS.into_iter().filter(|m| votes::allowed(m, FRONT)) {
        let land = Solid::read(maps::data(m).unwrap()).unwrap();
        let t = std::time::Instant::now();
        let f = Field::new(&land);
        let ms = t.elapsed().as_millis();
        match &f {
            Some(f) => println!("T {m}: mid {:.0?} yaw {:.2}, views {:.2} {:.2}, ways {:?} m, {ms} ms", f.mid, f.yaw, f.view(&land, 0), f.view(&land, 1), f.ways.iter().map(|w| w.long as i32).collect::<Vec<_>>()),
            None => {
                println!("T {m}: none, {ms} ms");
                none.push(m);
            }
        }
    }
    assert!(none.is_empty(), "{none:?}");
}

/// What came of one round.
#[derive(Debug)]
struct Round {
    won: u8,
    line: f32,
    secs: u32,
    broken: [[u32; KINDS]; 2],
    /// how drones ended, by `D_BLAST` ...
    ends: [u32; 7],
    /// share of the time with less than 2 drones left
    dry: [f32; 2],
}

/// Bots alone; one pilot a side who stays on the ground keeps the room open.
fn round(map: &str, seed: u64, level: u8, more: bool) -> Round {
    let mut s = Sim::new(FRONT);
    s.w = World::new(seed).with_check(checks::Check::On, maps::data).with_front_bots(12, level).on_map(map);
    s.w.rooms[FRONT as usize].front.more = more;
    s.w.wait_for_map(FRONT);
    s.now = (seed as u32).wrapping_mul(7_919);
    let (a, b) = (s.join(1), s.join(2));
    let (mut ends, mut start, mut dry) = ([0; 7], 0, [0.0; 2]);
    for _ in 0..20_000 {
        for p in [&a, &b] {
            s.pose(p, [0.0, 500.0, 0.0], F_ON_PAD);
        }
        b.got();
        s.run(50);
        let left = s.room().front.supply;
        (0..2).for_each(|i| dry[i] += if left[i] < 2.0 { 50.0 / ROUND_MS as f32 } else { 0.0 });
        for m in a.got() {
            match m {
                S2C::Down { why, .. } => ends[why as usize] += 1,
                S2C::Race { phase: P_RUNNING, at, .. } => start = at,
                S2C::Race { phase: P_RESULTS, .. } => {
                    let f = &s.room().front;
                    return Round { won: f.won, line: f.line, secs: since(s.now, start) as u32 / 1000, broken: f.broken, ends, dry };
                }
                _ => {}
            }
        }
    }
    panic!("no end");
}

/// `cargo test --release rounds_of_bots -- --nocapture`
#[test]
fn rounds_of_bots_end_and_both_sides_win() {
    let mut won = [0; 4];
    let all: Vec<&str> = votes::MAPS.into_iter().filter(|m| votes::allowed(m, FRONT)).collect();
    let some = ["OldForge", "DryKiln", "QuarryWorks", "RedLode"];
    let maps = if std::env::var("ROUNDS").is_ok() { &all[..] } else { &some };
    let n = std::env::var("ROUNDS").ok().and_then(|n| n.parse().ok()).unwrap_or(3);
    for m in maps {
        for seed in 0..n {
            let t = std::time::Instant::now();
            let more = std::env::var("MORE").is_ok();
            let r = round(m, seed * 31 + 5, MIXED, more);
            println!("T {m} {seed}: {r:?} {} ms", t.elapsed().as_millis());
            won[r.won as usize] += 1;
            assert!(r.secs <= ROUND_MS / 1000 + 1);
        }
    }
    assert!(won[1] * 4 >= won[2] && won[2] * 4 >= won[1], "{won:?}");
    println!("T blue {}, orange {}, draws {}", won[1], won[2], won[3]);
}

/// A whole round of 12 games on lines up to 150 ms with bots for the rest. The
/// games fly to what they see and let go there, as people do.
/// Every so many messages one gets lost and comes 250 to 500 ms late, with all
/// after it. `LINES=1`: bad lines too, and more rounds.
#[test]
fn a_round_with_12_games_on_real_lines() {
    let bad = std::env::var("LINES").is_ok();
    for (seed, loss) in [(77, 0.002), (78, 0.005), (79, 0.01), (80, 0.02), (81, 0.01), (82, 0.02)].into_iter().take(if bad { 6 } else { 1 }) {
        round_on_lines(seed, loss);
    }
}

fn round_on_lines(seed: u64, loss: f32) {
    use super::super::lines::*;
    let mut s = Sim::new(FRONT);
    s.w = World::new(3).with_check(checks::Check::On, maps::data).with_front_bots(12, MIXED).with_front_more().on_map("OldForge");
    s.w.wait_for_map(FRONT);
    let land = Solid::read(maps::data("OldForge").unwrap()).unwrap();
    let mut r = Rng(seed);
    let mut g: Vec<Game> = (1..=12u64).map(|k| Game::join(&mut s, k, 15 + 12 * (k as u32 - 1), loss)).collect();
    #[derive(Default, Clone)]
    struct Me {
        layout: Option<Layout>,
        alive: BTreeMap<u8, (u8, u16)>,
        phase: u8,
        flying: bool,
        asked: u32,
        target: Option<u8>,
        told: Vec<(u8, u32, u8)>,
        wait: f32,
        boomed: u32,
    }
    let mut me = vec![Me::default(); 12];
    let (mut late, mut ended, mut lost) = (None, false, 0);
    let dt = STEP as f32 / 1000.0;
    for i in 0..(ROUND_MS + 40_000) / STEP {
        s.now = s.now.wrapping_add(STEP);
        if i % 3 == 0 {
            s.w.tick(s.now, i / 3);
        }
        // one of them loses its connection, and is back after 5 s
        if i == 9_000 {
            let now = s.now;
            s.w.leave(FRONT, g[4].c.id, &g[4].c.out, now);
        }
        if i == 9_500 {
            (g[4], me[4]) = (Game::join(&mut s, 5, 60, loss), Me::default());
        }
        let now = s.now;
        for k in 0..12 {
            if k == 4 && (9_000..9_500).contains(&i) {
                continue;
            }
            let side = s.room().players.get(&g[k].c.id).map_or(0, |p| p.front.side);
            let (g, m) = (&mut g[k], &mut me[k]);
            g.step(&mut s, &mut r);
            for n in std::mem::take(&mut g.news) {
                match n {
                    S2C::Layout(l) => m.layout = Some(l),
                    S2C::Things { list, .. } => list.iter().for_each(|t| _ = m.alive.insert(t.0, (t.1, t.2))),
                    S2C::Race { phase, .. } => m.phase = phase,
                    S2C::Go { id, why, .. } if id == g.c.id && why == GO => (m.flying, m.wait) = (true, 1.0 + k as f32 * 0.3),
                    S2C::Down { id, why, .. } if id == g.c.id => {
                        lost += (why != D_BLAST) as u32;
                        (m.flying, m.asked, g.flags) = (false, now, F_ARMED | F_CRASHED);
                    }
                    S2C::Blasted { mask, pilots, why } => m.told.push((why, mask, pilots)),
                    _ => {}
                }
            }
            let Some(l) = m.layout.clone() else { continue };
            let map = |p: [i16; 2]| {
                let (x, z) = (l.mid[0] + p[0] as f32 / 10.0, l.mid[1] + p[1] as f32 / 10.0);
                [x, land.floor(x, z).unwrap(), z]
            };
            if !m.flying {
                g.vel = [0.0; 3];
                if since(now, m.asked) > 2_100 {
                    // at the starting place again
                    (g.pos, g.jump, g.flags, m.asked) = (map(l.starts[side as usize][k]), g.jump.wrapping_add(1), F_ARMED | F_ON_PAD, now);
                    g.say(C2S::Launch(if k == 3 { SCOUT } else if k % 4 == 1 { FIBRE } else { RADIO }), now, &mut r);
                }
                continue;
            }
            if m.phase != P_RUNNING || m.wait > 0.0 {
                m.wait -= dt;
                continue;
            }
            let open = |t: u8| m.alive.get(&t).is_some_and(|a| a.0 & T_ALIVE != 0);
            if m.target.is_none_or(|t| !open(t)) {
                let all: Vec<u8> = (0..l.things.len() as u8).filter(|&t| l.things[t as usize].1 != side && !drives(l.things[t as usize].0) && open(t)).collect();
                m.target = (!all.is_empty()).then(|| all[(r.f() * all.len() as f32) as usize]);
            }
            let Some(t) = m.target else { continue };
            let at = map(l.things[t as usize].2);
            let far = flat(at, g.pos);
            g.flags = F_ARMED;
            let high = if far > 25.0 { land.floor(g.pos[0], g.pos[2]).unwrap() + 14.0 } else { at[1] + 1.0 };
            g.fly([at[0], high, at[2]], 20.0, dt);
            if k != 3 && dist(at, g.pos) < 3.5 && since(now, m.boomed) > 1_000 {
                m.boomed = now;
                let b = C2S::Blast { pos: g.pos, mask: 0, look: LOOK_PLAIN };
                g.say(b, now, &mut r);
                (m.flying, m.asked, g.flags, m.target) = (false, now, F_ARMED | F_CRASHED, None);
            }
        }
        if s.room().phase == P_RESULTS && late.is_none() {
            late = Some(s.room().front.won);
        }
        ended |= late.is_some() && s.room().phase == P_WAIT;
    }
    let told: Vec<_> = me.iter().flat_map(|m| m.told.clone()).collect();
    let n = |f: &dyn Fn(&(u8, u32, u8)) -> bool| told.iter().filter(|t| f(t)).count();
    let faults: u32 = g.iter().map(|g| s.w.faults(FRONT, g.c.id).iter().sum::<u32>()).sum();
    println!("T loss {loss}: {} blasts: {} hit, {} held by nets, {} drones, {} didn't count; {lost} ended otherwise, {faults} faults, won {late:?}", told.len(), n(&|t| t.1 != 0), n(&|t| t.0 == B_HELD), n(&|t| t.2 > 0), n(&|t| t.0 == B_NOT_COUNTED || t.0 == B_NOT_THERE));
    assert!(ended && told.len() > 60);
    assert!(n(&|t| t.0 == B_NOT_COUNTED || t.0 == B_NOT_THERE) * 20 < told.len());
    assert!(n(&|t| t.1 != 0 || t.0 == B_HELD) * 10 > told.len() * 8, "what is near is hit");
}
