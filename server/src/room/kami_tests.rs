//! Kamikaze on lines like those of real players.
use super::lines::*;
use super::tests::Sim;
use super::*;

const RING: f32 = 14.0;
/// s from a blast to the next start
const BACK: f32 = 3.6;

#[derive(Default, Debug)]
struct Tally {
    rams: u32,
    hits: u32,
    /// both flew into each other
    duels: u32,
    /// ... and only one of them got anything for it
    one_sided: u32,
    lives: u32,
    /// caught within 3 s after leaving the place where they start
    fresh: u32,
    blasts: u32,
    shown: u32,
}

/// `n` pilots hunt each other for `secs`. Lines from 15 to `lag` ms one way.
fn hunt(n: u64, lag: u32, stalls: f32, secs: u32, seed: u64) -> Tally {
    let mut s = Sim::new(2);
    let mut r = Rng(seed * 7919 + 1);
    let mut g: Vec<Game> = (1..=n).map(|k| Game::join(&mut s, k, 15 + (lag - 15) * (k as u32 - 1) / (n as u32 - 1).max(1), stalls)).collect();
    let mut t = Tally::default();
    let mut wait = vec![0.0f32; g.len()];
    let mut away = vec![f32::MAX; g.len()];
    let mut boomed: Vec<Option<(u32, u16)>> = vec![None; g.len()];
    let mut paid: BTreeMap<(u16, u16), u32> = BTreeMap::new();
    let ids: Vec<u16> = g.iter().map(|g| g.c.id).collect();
    let place = |id: u16| {
        let a = (id % 12) as f32 * std::f32::consts::TAU / 12.0;
        [a.cos() * RING, 1.0, a.sin() * RING]
    };
    g.iter_mut().for_each(|g| g.pos = place(g.c.id));
    let dt = STEP as f32 / 1000.0;
    for i in 0..secs * 1000 / STEP {
        s.now = s.now.wrapping_add(STEP);
        if i % 3 == 0 {
            s.w.tick(s.now, i / 3);
        }
        let now = s.now;
        for (i, g) in g.iter_mut().enumerate() {
            g.step(&mut s, &mut r);
            for m in std::mem::take(&mut g.news) {
                match m {
                    S2C::Hit { victim, by } => {
                        if by == g.c.id {
                            t.hits += 1;
                            paid.insert((by, victim), now);
                        }
                        if victim == g.c.id && wait[i] <= 0.0 {
                            t.fresh += (away[i] < 3.0) as u32;
                            (wait[i], g.flags) = (BACK, F_ARMED | F_CRASHED);
                        }
                    }
                    S2C::Blast { old: false, .. } => t.shown += 1,
                    _ => {}
                }
            }
            if wait[i] > 0.0 {
                g.vel = [0.0; 3];
                wait[i] -= dt;
                if wait[i] <= 0.0 {
                    (g.pos, g.jump, g.flags, away[i]) = (place(g.c.id), g.jump.wrapping_add(1), F_ARMED | F_SAFE, 0.0);
                    t.lives += 1;
                }
                continue;
            }
            let near = g.pos[0].hypot(g.pos[2]) < RING + 4.0;
            g.flags = F_ARMED | if near { F_SAFE } else { 0 };
            away[i] += if near { 0.0 } else { dt };
            // the nearest one outside of the ring, or a turn around the pad
            let prey = ids.iter().filter(|id| **id != g.c.id).filter_map(|&id| Some((id, g.sees(id, now)?))).filter(|p| p.1.flags & (F_CRASHED | F_SAFE) == 0);
            let prey = prey.min_by(|a, b| dist(a.1.pos, g.pos).total_cmp(&dist(b.1.pos, g.pos)));
            let round = now as f32 / 4000.0 + i as f32 * 2.0;
            let idle = [round.cos() * 60.0, 12.0 + 8.0 * (round * 1.7).sin(), round.sin() * 60.0];
            // half of them only fly about
            let to = match prey {
                Some((_, p)) if i % 2 == 0 => plus(p.pos, p.vel, (dist(p.pos, g.pos) / 30.0).min(0.6)),
                _ => idle,
            };
            g.fly(to, 20.0 + 3.0 * (i % 4) as f32, dt);
            if let Some((id, _)) = prey.filter(|p| dist(p.1.pos, g.pos) < 4.5) {
                t.rams += 1;
                t.blasts += 1;
                let m = C2S::Blast { pos: g.pos, mask: 0, look: LOOK_PLAIN };
                g.say(m, now, &mut r);
                (wait[i], g.flags) = (BACK, F_ARMED | F_CRASHED);
                boomed[i] = Some((now, id));
            }
        }
        // who blew up for whom of late
        for a in 0..g.len() {
            for b in 0..a {
                let (Some((ta, va)), Some((tb, vb))) = (boomed[a], boomed[b]) else { continue };
                if va == ids[b] && vb == ids[a] && since(ta, tb).abs() < 600 && since(now, ta.max(tb)) == 1500 {
                    t.duels += 1;
                    let got = |x: u16, y: u16| paid.get(&(x, y)).is_some_and(|p| since(now, *p) < 2500);
                    t.one_sided += (got(ids[a], ids[b]) != got(ids[b], ids[a])) as u32;
                }
            }
        }
    }
    t
}

/// `cargo test --release kamikaze_on_real_lines -- --nocapture`. Before the
/// server went by what the attacker saw, 84, 76 and 54 % of the rams hit, each
/// duel had one winner, and up to 17 % died within 3 s of their start.
#[test]
fn kamikaze_on_real_lines() {
    for (lag, stalls) in [(20, 0.0), (80, 0.002), (150, 0.005)] {
        let mut a = Tally::default();
        for seed in 1..=4 {
            let t = hunt(8, lag, stalls, 180, seed);
            (a.rams, a.hits, a.duels, a.one_sided) = (a.rams + t.rams, a.hits + t.hits, a.duels + t.duels, a.one_sided + t.one_sided);
            (a.lives, a.fresh, a.blasts, a.shown) = (a.lives + t.lives, a.fresh + t.fresh, a.blasts + t.blasts, a.shown + t.shown);
        }
        println!("one way 15 to {lag} ms: {a:?}, {:.0} % of the rams hit, every blast shown {:.1} times of 7", 100.0 * a.hits as f32 / a.rams as f32, a.shown as f32 / a.blasts as f32);
        assert!(a.hits * 10 >= a.rams * 9 && a.fresh == 0 && a.one_sided * 5 <= a.duels);
    }
}

const Z: [f32; 3] = [0.0; 3];

fn boom(s: &mut Sim, c: &super::tests::Client, pos: [f32; 3], mask: u32) {
    s.send(c, C2S::Blast { pos, mask, look: LOOK_PLAIN });
}

/// Everybody is judged by what the one who blew up had on the screen.
#[test]
fn a_ram_counts_on_a_slow_line_too() {
    for (rtt, want) in [(0, 0), (300, 3)] {
        let mut s = Sim::new(2);
        let (a, b) = (s.join(1), s.join(2));
        s.send(&a, C2S::Ping { t: 0, rtt });
        // b crosses at 40 m/s and is at 0 half a second before now
        for i in 0..=20 {
            s.now = s.now.wrapping_add(33);
            let x = (i as f32 - 9.0) * 0.033 * 40.0 + if rtt == 0 { 20.0 } else { 0.0 };
            s.pose(&a, Z, 0);
            s.pose(&b, [x, 0.0, 0.0], 0);
        }
        boom(&mut s, &a, Z, 0);
        assert_eq!(s.room().players[&a.id].score.points, want, "{rtt}");
    }
}

#[test]
fn who_ram_each_other_both_get_the_points() {
    let mut s = Sim::new(2);
    let (a, b, c) = (s.join(1), s.join(2), s.join(3));
    for p in [&a, &b] {
        s.pose(p, Z, 0);
    }
    s.pose(&c, [300.0, 0.0, 0.0], 0);
    boom(&mut s, &a, Z, 0);
    s.now = s.now.wrapping_add(80);
    boom(&mut s, &b, Z, 0);
    let points = |s: &Sim, c: &super::tests::Client| s.room().players[&c.id].score.points;
    assert_eq!((points(&s, &a), points(&s, &b)), (3, 3));
    // a wreck of a while ago is worth nothing
    s.now = s.now.wrapping_add(600);
    s.pose(&c, Z, 0);
    boom(&mut s, &c, Z, 0);
    assert_eq!(points(&s, &c), 0);
}

#[test]
fn nobody_is_caught_right_after_the_start() {
    let mut s = Sim::new(2);
    let (a, b) = (s.join(1), s.join(2));
    s.pose(&a, Z, 0);
    s.pose(&b, [3.0, 0.0, 0.0], F_ON_PAD);
    s.now = s.now.wrapping_add(33);
    s.pose(&b, [3.0, 1.0, 0.0], 0);
    a.got();
    s.run(50);
    let told = a.got().into_iter().find_map(|m| if let S2C::States { list, .. } = m { list.into_iter().find(|l| l.0 == b.id) } else { None });
    assert!(told.unwrap().1.flags & F_SAFE != 0, "the others are told");
    boom(&mut s, &a, Z, 0);
    assert_eq!(s.room().players[&a.id].score.points, 0);
    s.run(3_100);
    s.pose(&b, [3.0, 1.0, 0.0], 0);
    boom(&mut s, &a, Z, 0);
    assert_eq!(s.room().players[&a.id].score.points, 3);
}

/// Who comes later, or whose blast didn't count, is told what is gone.
#[test]
fn everybody_has_the_same_targets() {
    let mut s = Sim::new(2);
    let (a, b) = (s.join(1), s.join(2));
    s.pose(&a, Z, 0);
    s.pose(&b, [60.0, 0.0, 0.0], 0);
    boom(&mut s, &a, Z, 1 << 4 | 1);
    s.run(1000);
    let late = s.join(3);
    assert!(late.got().contains(&S2C::Targets(vec![(0, 1000), (4, 1000)])));
    b.got();
    boom(&mut s, &b, [60.0, 0.0, 0.0], 1 << 4 | 2);
    let got = b.got();
    assert!(got.contains(&S2C::Blasted { mask: 2, pilots: 0, why: B_COUNTED }), "{got:?}");
    assert!(got.contains(&S2C::Targets(vec![(0, 1000), (1, 0), (4, 1000)])));
    // all of them at once is nonsense
    s.run(2000);
    s.pose(&b, [60.0, 0.0, 0.0], 0);
    b.got();
    boom(&mut s, &b, [60.0, 0.0, 0.0], (1 << 30) - 1);
    assert!(b.got().contains(&S2C::Blasted { mask: 0, pilots: 0, why: B_COUNTED }));
    s.run(9000);
    assert_eq!(s.room().targets_msg(s.now), S2C::Targets(vec![]));
}

#[test]
fn a_round_ends_with_a_winner_and_the_next_map_has_no_holes() {
    let mut s = Sim::new(2);
    let a = s.join(1);
    s.run(1000);
    assert_eq!(s.room().phase, P_WAIT, "nobody has the map yet");
    s.pose(&a, Z, 0);
    s.run(100);
    assert_eq!(s.room().phase, P_RUNNING);
    assert!(a.got().contains(&S2C::Rules { kills: 0, time: kami::KAMI_ROUND_MS }));
    boom(&mut s, &a, Z, 1);
    s.run(kami::KAMI_ROUND_MS);
    assert_eq!((s.room().phase, s.order()), (P_RESULTS, vec![(a.id, 1, 0)]));
    s.pose(&a, Z, 0);
    boom(&mut s, &a, Z, 2);
    assert_eq!(s.order()[0].1, 1, "the round is over");
    let (epoch, map) = (s.room().epoch, s.room().vote.current.clone());
    let b = s.join(2);
    s.send(&b, C2S::Vote(1));
    let want = s.room().vote.candidates[1].clone();
    s.run(12_100);
    assert_eq!((s.room().epoch, s.room().phase, s.room().blasts.len()), (epoch + 1, P_WAIT, 0));
    assert!(s.room().vote.current == want && want != map, "most votes win");
    assert!(s.order().is_empty());
}

/// A vehicle flees, all are told, and a blast only counts for what it reached.
#[test]
fn the_server_knows_where_the_vehicles_are() {
    let map = "OldForge";
    let (_, rounds) = super::super::maps::rounds(map).unwrap();
    let mut s = Sim::new(2);
    s.w = World::new(1).with_targets(super::super::maps::rounds).on_map(map);
    let a = s.join(1);
    s.w.rooms[2].players.get_mut(&a.id).unwrap().caps = SEES_FLIGHTS;
    let car = rounds[0];
    let near = [car.center[0] + car.r[0], 5.0, car.center[1]];
    for _ in 0..200 {
        s.pose(&a, near, F_ARMED);
        s.run(50);
    }
    let told: Vec<_> = a.got().into_iter().filter_map(|m| if let S2C::Flights { list, .. } = m { Some(list) } else { None }).collect();
    assert!(told.iter().flatten().any(|f| f.0 == 0 && f.1.0.abs() > 50), "{told:?}");
    // those far off are not hit, whatever its game says
    let far = rounds.iter().position(|t| (t.center[0] - near[0]).hypot(t.center[1] - near[2]) > t.r[0] + 60.0).unwrap();
    boom(&mut s, &a, near, 1 << far);
    assert!(a.got().contains(&S2C::Blasted { mask: 0, pilots: 0, why: B_COUNTED }));
    // at the place where it is, it is
    s.run(5_000);
    let r = s.room();
    let hit = (0..30).filter(|&i| r.in_reach(a.id, 1 << i, near, s.now) != 0).count();
    assert!(hit < 6, "{hit}");
}
