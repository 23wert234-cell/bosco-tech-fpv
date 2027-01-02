use super::*;
use crate::bots::tests::{Arena, Land, OPEN, TOWN};
use crate::net::proto::{GUNS, P_RUNNING};

fn flat() -> Terrain {
    Terrain { h: vec![0.0; 161 * 161] }
}

fn scene<'a>(terr: &'a Terrain, landmarks: &'a [Landmark]) -> Scene<'a> {
    Scene { gates: &[], terr, landmarks, structs: &[], obstacles: &[] }
}

const ME: Vec3 = vec3(0.0, 10.0, 0.0);

/// From `ME` to the north, turned by `off` degrees, at somebody `dist` away.
fn at(sc: &Scene, guns: &Guns, dist: f32, off: f32, ok: bool) -> bool {
    let dir = Quat::from_rotation_y(off.to_radians()) * Vec3::NEG_Z;
    let free = ray(sc, ME, dir, gun(guns.kind).range);
    aimed(sc, guns, ME, dir, Vec3::Y, free, &[(1, ME + Vec3::NEG_Z * dist, 5)], |_| ok)
}

#[test]
fn it_needs_an_opponent_in_range_and_in_sight() {
    let t = flat();
    let house = [(vec3(0.0, 10.0, -40.0), vec3(6.0, 20.0, 1.0), WHITE)];
    let (open, wall) = (scene(&t, &[]), scene(&t, &house));
    for k in 0..GUNS.len() as u8 {
        let (g, r) = (Guns::of(k), gun(k).range);
        assert!(at(&open, &g, 20.0, 0.0, true) && at(&open, &g, 30.0, 0.0, true), "{k}");
        assert!(!at(&open, &g, r + 1.0, 0.0, true), "{k}: out of range");
        assert!(!at(&open, &g, 20.0, 0.0, false), "{k}: protected");
        assert!(!at(&open, &g, 20.0, 12.0, true) && !at(&open, &g, 20.0, 180.0, true), "{k}: beside it");
        assert!(at(&wall, &g, 30.0, 0.0, true) && !at(&wall, &g, 41.5, 0.0, true) && !at(&wall, &g, 60.0, 0.0, true), "{k}: behind a wall");
    }
    // the edge of the target is the edge of the aim, near and far
    for dist in [20.0, 60.0, 150.0, 240.0] {
        let edge = (hit_radius(5, dist) / dist).atan().to_degrees();
        assert!(at(&open, &Guns::default(), dist, edge * 0.8, true) && !at(&open, &Guns::default(), dist, edge * 1.2, true), "{dist}");
    }
    // what spreads too far for the distance waits
    for (k, dist) in [(1, 155.0), (3, 88.0)] {
        let mut hot = Guns::of(k);
        hot.heat = 0.75;
        assert!(at(&open, &Guns::of(k), dist, 0.0, true) && !at(&open, &hot, dist, 0.0, true), "{k}: a hot one");
    }
}

/// Somebody protected in the way takes the shots.
#[test]
fn who_cannot_be_hit_is_no_target() {
    let t = flat();
    let sc = scene(&t, &[]);
    let all = [(1, vec3(0.0, 10.0, -20.0), 5), (2, vec3(0.0, 10.0, -40.0), 5)];
    let go = |ok: &dyn Fn(u16) -> bool| aimed(&sc, &Guns::default(), ME, Vec3::NEG_Z, Vec3::Y, 250.0, &all, ok);
    assert!(go(&|_| true) && go(&|i| i == 1) && !go(&|i| i == 2));
    assert!(fair((100, 0), 0.0) && fair((1, 0), 4.9));
    assert!(!fair((100, V_SAFE), 0.0) && !fair((0, V_DOWN), 0.0) && !fair((0, 0), 0.0) && !fair((100, 0), 5.1));
}

#[test]
fn bursts_end_before_the_guns_lock() {
    for k in 0..GUNS.len() as u8 {
        for fps in [30, 60, 144, 500] {
            let (dt, mut guns, mut auto) = (1.0 / fps as f32, Guns::of(k), Auto::default());
            let (mut n, mut most) = (0, 0.0f32);
            for _ in 0..fps * 60 {
                let go = auto.step(&guns, true, false, dt);
                n += guns.step(go, dt) as u32;
                most = most.max(guns.heat);
                assert!(!guns.jammed, "{k} at {fps}");
            }
            // about as many as the best bursts make
            let all = 60.0 / (gun(k).dt + gun(k).heat / 0.3);
            println!("T {} {fps} fps: {n} shots a minute, heat up to {most:.2}", gun(k).name);
            assert!(most <= HOT + 1e-4 && n as f32 > 0.7 * all, "{k} at {fps}: {n} of {all:.0}, {most}");
        }
    }
}

#[test]
fn it_waits_a_moment_and_for_the_end_of_the_protection() {
    for fps in [30, 60, 144, 1000] {
        let (dt, guns) = (1.0 / fps as f32, Guns::default());
        let first = |a: &mut Auto, aimed: bool, safe: bool| (0..fps * 5).find(|_| a.step(&guns, aimed, safe, dt)).map(|i| (i + 1) as f32 * dt);
        let mut a = Auto::default();
        let t = first(&mut a, true, false).unwrap();
        assert!((DELAY - 1e-3..DELAY + dt + 1e-3).contains(&t), "{fps}: {t}");
        // off the target: from the start again
        assert!(!a.step(&guns, false, false, dt) && !a.step(&guns, true, false, dt));
        // a new life: the server's word about the protection is not there yet
        a.start();
        assert!((0..fps / 2).all(|_| !a.step(&guns, true, false, dt)), "{fps}: before it came");
        assert_eq!(first(&mut a, true, true), None, "{fps}: protected");
        assert!(a.step(&guns, true, false, dt), "{fps}: and over");
        // and if it never comes
        a.start();
        assert!(first(&mut a, true, false).unwrap() < FRESH + 2.0 * dt);
    }
}

#[test]
fn a_switch_that_stays_on_is_no_trigger() {
    let fps = 60;
    let run = |on: &dyn Fn(f32) -> bool, ready: &dyn Fn(f32) -> bool| {
        let (mut s, mut g) = (Switch::default(), Guns::default());
        (0..fps * 20).filter(|&i| {
            let t = i as f32 / fps as f32;
            let go = s.step(on(t), ready(t), g.jammed);
            g.step(go, 1.0 / fps as f32)
        }).map(|i| i as f32 / fps as f32).collect::<Vec<_>>()
    };
    // put on in flight and left there: until the guns lock, then never again
    let l = run(&|t| t > 1.0, &|_| true);
    assert!(l.len() > 15 && *l.last().unwrap() < 3.6, "{l:?}");
    // on before the guns are ready: not at all, until it was off
    assert!(run(&|_| true, &|t| t > 1.0).is_empty());
    let l = run(&|t| !(5.0..5.1).contains(&t), &|t| t > 1.0);
    assert!(l[0] > 5.0 && l.len() > 15, "{l:?}");
    // pressed as a button it is one
    let (a, b) = (run(&|t| t % 1.3 < 0.5, &|_| true), { let mut g = Guns::default(); (0..fps * 20).filter(|&i| g.step(i as f32 / fps as f32 % 1.3 < 0.5, 1.0 / fps as f32)).count() });
    assert_eq!(a.len(), b);
}

/// Who pulls the trigger of guns that somebody else points.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Who {
    Auto,
    /// without the moment before the first shot
    AtOnce,
    /// with a button: sees with 0.2 s delay that the mark is at the target or
    /// just beside it, and is as late with letting go; bursts of 0.9 s
    Person,
    /// the bot itself
    Bot,
}

struct Hand {
    guns: Guns,
    auto: Auto,
    seen: std::collections::VecDeque<bool>,
    burst: f32,
    rest: bool,
    seed: u32,
    shots: u32,
    hits: u32,
    damage: f32,
}

/// The same flights for all: damage a minute and hits a shot, for each gun.
fn compare(world: &str, class: usize, secs: f32, seed: u64) -> Vec<[(f32, u32, u32); 4]> {
    const ALL: [Who; 4] = [Who::Auto, Who::AtOnce, Who::Person, Who::Bot];
    const DT: f32 = 0.016;
    let land = Land::new(world);
    let look = Land::new(world);
    let sc = look.scene();
    let mut a = Arena::new(land, &[(2, class), (3, class), (1, class), (2, class), (3, 5), (2, 5)], seed);
    let mut hands: std::collections::HashMap<(u16, u8, usize), Hand> = Default::default();
    for _ in 0..(secs / DT) as usize {
        a.step(DT);
        if a.race.1 != P_RUNNING {
            continue;
        }
        let aims = a.aims();
        let vital = |id: u16| a.vitals.iter().find(|v| v.0 == id).map_or((100, 0), |v| (v.1, v.2));
        for &(id, d, dir, pulls) in &aims {
            let all: Vec<_> = aims.iter().filter(|o| o.0 != id).map(|o| (o.0, o.1.pos, o.1.class)).collect();
            let safe = vital(id).1 & V_SAFE != 0;
            for k in 0..GUNS.len() as u8 {
                let g = gun(k);
                let free = ray(&sc, d.pos, dir, g.range);
                let near = all.iter().any(|&(o, p, class)| {
                    let (to, t) = (p - d.pos, (p - d.pos).dot(dir));
                    t > 0.0 && to.length() < g.range && (to - dir * t).length() < 1.5 * hit_radius(class, t) && fair(vital(o), 0.0) && ray(&sc, d.pos, to.normalize(), to.length()) > to.length() - 0.5
                });
                for (w, who) in ALL.iter().enumerate() {
                    let h = hands.entry((id, k, w)).or_insert_with(|| Hand { guns: Guns::of(k), auto: Auto::default(), seen: vec![false; 12].into(), burst: 0.0, rest: false, seed: 9, shots: 0, hits: 0, damage: 0.0 });
                    let pull = match who {
                        Who::Auto | Who::AtOnce => {
                            let on = aimed(&sc, &h.guns, d.pos, dir, d.up(), free, &all, |o| fair(vital(o), 0.0));
                            if *who == Who::AtOnce && on {
                                h.auto.on += DELAY;
                            }
                            h.auto.step(&h.guns, on, safe, DT)
                        }
                        Who::Person => {
                            h.seen.push_back(near);
                            let on = h.seen.pop_front().unwrap();
                            h.rest = if h.rest { h.guns.heat > 0.4 } else { h.guns.heat > 0.8 };
                            // a burst, then half a second without
                            h.burst = if h.burst < 0.0 { h.burst + DT } else if on { h.burst + DT } else { 0.0 };
                            if h.burst > 0.9 {
                                h.burst = -0.5;
                            }
                            on && h.burst > 0.0 && !h.rest && !safe
                        }
                        Who::Bot => pulls,
                    };
                    if h.guns.step(pull, DT) {
                        h.shots += 1;
                        let mut any = false;
                        for _ in 0..g.pellets {
                            let mut rnd = || {
                                h.seed = h.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                                (h.seed >> 8) as f32 / 8_388_608.0 - 1.0
                            };
                            let (x, y) = (rnd(), rnd());
                            let way = h.guns.scatter(dir, d.up(), x, y);
                            if let Some((o, p)) = first_hit(d.pos, way, ray(&sc, d.pos, way, g.range), all.iter().copied()) {
                                any = true;
                                if fair(vital(o), 0.0) {
                                    h.damage += g.damage(p.distance(d.pos)) as f32;
                                }
                            }
                        }
                        h.hits += any as u32;
                    }
                }
            }
        }
    }
    (0..GUNS.len() as u8)
        .map(|k| {
            std::array::from_fn(|w| hands.iter().filter(|h| (h.0 .1, h.0 .2) == (k, w)).fold((0.0, 0, 0), |s, (_, h)| (s.0 + h.damage, s.1 + h.shots, s.2 + h.hits)))
        })
        .collect()
}

#[test]
fn it_is_no_better_than_a_finger() {
    let _g = TEST_GLOBALS.lock().unwrap_or_else(|e| e.into_inner());
    let secs: f32 = std::env::var("AUTO_SECS").map_or(90.0, |s| s.parse().unwrap());
    let mut sum = vec![[(0.0f32, 0u32, 0u32); 4]; GUNS.len()];
    let mut minutes = 0.0;
    for (world, class, seed) in [(TOWN, 5, 1), (OPEN, 5, 2), (TOWN, 9, 3), (OPEN, 2, 4)] {
        for (s, n) in sum.iter_mut().zip(compare(world, class, secs, seed)) {
            s.iter_mut().zip(n).for_each(|(s, n)| *s = (s.0 + n.0, s.1 + n.1, s.2 + n.2));
        }
        minutes += secs / 60.0 * 6.0;
    }
    places::leave();
    for (k, s) in sum.iter().enumerate() {
        println!("T {:<11} damage a minute / hits per shot: {}", GUNS[k].name, ["auto", "at once", "person", "bot"].iter().zip(s).map(|(n, s)| format!("{n} {:.0} / {:.0} % ({})", s.0 / minutes, 100.0 * s.2 as f32 / s.1.max(1) as f32, s.1)).collect::<Vec<_>>().join(", "));
        assert!(s[0].0 > 0.5 * s[2].0 && s[0].0 < 1.2 * s[2].0, "{}: {} damage, a person {}", GUNS[k].name, s[0].0, s[2].0);
    }
}
