//! Landings, measured and checked. `cargo test --release landing_table --
//! --ignored --nocapture` prints the table.
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
enum On {
    Grid,
    Roof,
    Grass,
}

const ROOF: (Vec3, Vec3) = (Vec3::new(300.0, 5.0, 300.0), Vec3::new(60.0, 5.0, 60.0));

fn flat() -> Terrain {
    voxel::leave();
    set_active_map_bounds(-1000.0, -1430.0, 2000.0, 2000.0);
    Terrain { h: vec![0.0; 161 * 161] }
}

/// One frame as in the game, with the sticks (pitch, roll, yaw, throttle).
fn frame(d: &mut Drone, t: &Terrain, on: On, hz: f32, [p, r, y, thr]: [f32; 4], wind: f32) {
    (d.soc, d.batt_mah) = (d.soc.min(1.0), 1e9);
    let vis = DRONE_SPECS[d.class].vis_scale;
    let boxes = if on == On::Roof { vec![ROOF] } else { vec![] };
    d.feel(1.0 / hz, boxes.iter().copied(), &[], std::iter::empty());
    d.update(1.0 / hz, p, r, y, thr, wind, [1.0; 3], &mut [], t, true, DRONE_SPECS[d.class]);
    for (c, h) in boxes {
        d.collide_aabb_drone(c, h, vis);
    }
}

fn top(on: On) -> f32 {
    if on == On::Roof { 10.0 } else { 0.0 }
}

/// Just above the ground, sinking at `down` and flying at `fwd` m/s towards
/// -z, the nose `pitch` (rad, up is positive) and the bank `roll`.
fn coming(class: usize, on: On, down: f32, fwd: f32, pitch: f32, roll: f32) -> Drone {
    let vis = DRONE_SPECS[class].vis_scale;
    let mut d = Drone::new();
    (d.class, d.on_pad, d.real) = (class, false, true);
    d.pos = Vec3::new(300.0, top(on) + 0.16 * vis, 330.0);
    d.vel = Vec3::new(0.0, -down, -fwd);
    d.rot = orient(0.0, pitch, roll);
    d.mot.airmode = true;
    d.soil = if on == On::Grass { feet::Soil::GRASS } else { feet::Soil::HARD };
    d
}

struct Rest {
    time: f32,
    way: f32,
    hop: f32,
    lean: f32,
    lean_most: f32,
    crashes: u32,
    moved: f32,
}

/// Hands off, throttle down: until it lies still.
fn land(mut d: Drone, t: &Terrain, on: On, hz: f32) -> Rest {
    let vis = DRONE_SPECS[d.class].vis_scale;
    let from = d.pos;
    let mut r = Rest { time: 0.0, way: 0.0, hop: 0.0, lean: 0.0, lean_most: 0.0, crashes: 0, moved: 0.0 };
    let (mut hit, mut was) = (false, (d.pos, d.rot));
    for i in 0..(6.0 * hz) as usize {
        frame(&mut d, t, on, hz, [0.0; 4], 0.0);
        hit |= d.mot.ground.or(d.mot.roof).is_some() || d.vel.y > -0.01;
        if hit {
            r.hop = r.hop.max(d.pos.y - top(on) - motors::stand_height(d.up().y) * vis);
        }
        r.lean_most = r.lean_most.max(d.up().angle_between(Vec3::Y).to_degrees());
        if d.pos.distance(was.0) * hz > 0.02 || d.rot.angle_between(was.1) * hz > 0.05 {
            r.time = (i + 1) as f32 / hz;
        }
        if i as f32 > 5.0 * hz {
            r.moved += d.pos.distance(was.0);
        }
        was = (d.pos, d.rot);
    }
    (r.way, r.lean, r.crashes) = ((d.pos - from).with_y(0.0).length(), d.up().angle_between(Vec3::Y).to_degrees(), d.crashes);
    r
}

#[test]
#[ignore = "table"]
fn landing_table() {
    let t = flat();
    for on in [On::Grid, On::Roof, On::Grass] {
        for (class, all) in [(5, true), (0, false), (20 - 1, false)] {
            println!("{on:?} {}: time to rest s / way m / hop cm / end lean deg (most)", DRONE_SPECS[class].name);
            for tilt in [0.0f32, 15.0, 30.0] {
                for fwd in [0.0, 3.0, 8.0, 15.0] {
                    if !all && (tilt == 15.0 || fwd == 15.0) {
                        continue;
                    }
                    // nose down when flying forward
                    let line = [0.5, 1.0, 2.0, 3.0, 4.5].map(|v| {
                        let r = land(coming(class, on, v, fwd, -tilt.to_radians(), 0.0), &t, on, 60.0);
                        format!("{:4.2}/{:4.1}/{:4.1}/{:3.0} ({:3.0}){}", r.time, r.way, r.hop * 100.0, r.lean, r.lean_most, if r.crashes > 0 { "C" } else { " " })
                    });
                    println!("LAND tilt {tilt:2} fwd {fwd:2}: {}", line.join(" | "));
                }
            }
        }
    }
}

const CLASSES: [usize; 5] = [0, 2, 5, 8, 19];
const RATES: [f32; 4] = [30.0, 60.0, 144.0, 300.0];
const ALL: [On; 3] = [On::Grid, On::Roof, On::Grass];

#[test]
fn a_soft_touchdown_settles() {
    let t = flat();
    for on in ALL {
        for class in CLASSES {
            for hz in RATES {
                for v in [0.3, 0.6, 1.0] {
                    let r = land(coming(class, on, v, 0.0, 0.0, 0.0), &t, on, hz);
                    let vis = DRONE_SPECS[class].vis_scale;
                    assert!(r.hop < 0.012 + 0.012 * vis && r.time < 0.6 && r.lean_most < 1.0, "{on:?} class {class} at {hz}, {v} m/s: hop {}, {} s, {} deg", r.hop, r.time, r.lean_most);
                    assert!(r.moved < 1e-5 && r.crashes == 0, "{on:?} class {class} at {hz}: {} m while it stands", r.moved);
                }
            }
        }
    }
}

#[test]
fn a_harder_one_hops_and_less_on_grass() {
    let t = flat();
    for class in CLASSES {
        for hz in RATES {
            for v in [2.0, 3.0, 4.5] {
                let hop = |on| land(coming(class, on, v, 0.0, 0.0, 0.0), &t, on, hz);
                let (a, b, c) = (hop(On::Grid), hop(On::Roof), hop(On::Grass));
                assert!((0.008..0.08).contains(&a.hop) && a.time < 0.7, "class {class} at {hz}, {v} m/s: {} m, {} s", a.hop, a.time);
                assert!((a.hop - b.hop).abs() < 0.012, "class {class} at {hz}: a roof is as hard, {} {}", a.hop, b.hop);
                assert!(c.hop < 0.65 * a.hop, "class {class} at {hz}, {v} m/s: {} on grass, {}", c.hop, a.hop);
                assert!(a.crashes + b.crashes + c.crashes == 0 && a.lean < 1.0);
            }
        }
    }
}

/// v²/2µg, whatever it weighs; and longer when the props carry most of it.
#[test]
fn it_slides_as_far_as_friction_lets_it() {
    let t = flat();
    for on in ALL {
        let rub = if on == On::Grass { feet::Soil::GRASS.rub } else { feet::Soil::HARD.rub };
        for class in CLASSES {
            for hz in RATES {
                for v in [3.0f32, 8.0, 15.0] {
                    let r = land(coming(class, on, 0.3, v, 0.0, 0.0), &t, on, hz);
                    let far = v * v / (2.0 * rub * G);
                    assert!((0.65 * far..1.35 * far + 0.2).contains(&r.way) && r.lean < 1.0 && r.lean_most < 6.0 && r.crashes == 0, "{on:?} class {class} at {hz}, {v} m/s: {} m, not {far}; {} deg", r.way, r.lean_most);
                }
            }
        }
    }
    let way = |thr: f32| {
        let mut d = coming(5, On::Grid, 0.3, 8.0, 0.0, 0.0);
        let z = d.pos.z;
        (0..60).for_each(|_| frame(&mut d, &t, On::Grid, 60.0, [0.0, 0.0, 0.0, thr], 0.0));
        assert!(d.pos.y < 0.1);
        z - d.pos.z
    };
    assert!(way(0.25) > 1.08 * way(0.0), "{} {}", way(0.25), way(0.0));
}

#[test]
fn a_tilted_one_turns_down_onto_the_feet() {
    let t = flat();
    for on in ALL {
        for class in [2, 5, 8, 19] {
            for hz in RATES {
                for (p, r) in [(15f32, 0f32), (-15.0, 0.0), (0.0, 20.0), (10.0, -10.0), (30.0, 0.0)] {
                    for (v, fwd) in [(0.5, 0.0), (1.5, 2.0), (2.5, 0.0)] {
                        let mut d = coming(class, on, v, fwd, p.to_radians(), r.to_radians());
                        let mut was = (d.pos, d.rot);
                        for _ in 0..(3.0 * hz) as usize {
                            frame(&mut d, &t, on, hz, [0.0; 4], 0.0);
                            // no jumps of the picture
                            assert!(d.pos.distance(was.0) < 4.5 / hz + 0.012 && d.rot.angle_between(was.1) < 45.0 / hz + 0.02, "{on:?} class {class} at {hz}: {} m, {} rad at once", d.pos.distance(was.0), d.rot.angle_between(was.1));
                            was = (d.pos, d.rot);
                        }
                        assert!(d.up().y > 0.9998 && d.crashes == 0 && d.spin == Vec3::ZERO, "{on:?} class {class} at {hz}, tilt {p} {r}, {v} m/s: up {}", d.up());
                    }
                }
            }
        }
    }
}

/// Dropped with a tilt a whoop comes down on its ducts and stays upright.
#[test]
fn ducts_carry_a_whoop() {
    let t = flat();
    for on in ALL {
        for class in [0, 1, 3, 14, 15] {
            for hz in RATES {
                for v in [1.0, 2.0, 3.0, 4.5] {
                    for (p, r) in [(30f32, 0f32), (-30.0, 0.0), (0.0, 30.0), (20.0, 20.0)] {
                        let l = land(coming(class, on, v, 0.0, p.to_radians(), r.to_radians()), &t, on, hz);
                        assert!(l.lean < 1.0 && l.lean_most < 60.0 && l.crashes == 0, "{on:?} class {class} at {hz}, {v} m/s, {p} {r}: {} deg, most {}", l.lean, l.lean_most);
                    }
                }
            }
        }
    }
}

/// The nose dug into the grass at speed: over it goes. Not when flat, nor on
/// asphalt.
#[test]
fn it_trips_when_the_nose_digs_in() {
    let t = flat();
    // (whoops slide on their ducts)
    for class in [2, 5, 8, 19] {
        for hz in RATES {
            let most = |on, tilt: f32| land(coming(class, on, 1.0, 10.0, -tilt.to_radians(), 0.0), &t, on, hz);
            assert!(most(On::Grass, 32.0).lean_most > 90.0, "class {class} at {hz}");
            assert!(most(On::Grass, 5.0).lean_most < 25.0 && most(On::Grid, 20.0).lean_most < 40.0, "class {class} at {hz}: {} {}", most(On::Grass, 5.0).lean_most, most(On::Grid, 20.0).lean_most);
            // tail first it slides
            assert!(most(On::Grass, -15.0).lean < 1.0);
        }
    }
}

fn slope(deg: f32) -> Terrain {
    let mut t = flat();
    t.h = (0..161 * 161).map(|i| (i % 161) as f32 * 12.5 * deg.to_radians().tan()).collect();
    t
}

#[test]
fn what_stands_stays() {
    for (class, hz) in CLASSES.into_iter().flat_map(|c| RATES.map(|hz| (c, hz))) {
        for (deg, armed, wind, thr) in [(0.0, true, 3.0, 0.0), (0.0, false, 5.0, 0.0), (10.0, true, 1.0, 0.0), (22.0, false, 1.0, 0.0), (22.0, true, 1.0, 0.0), (5.0, true, 0.0, 0.12)] {
            let t = slope(deg);
            let mut d = coming(class, On::Grid, 0.3, 0.0, 0.0, -deg.to_radians());
            d.pos.y += t.height(300.0, 330.0);
            d.armed = armed;
            (0..(2.0 * hz) as usize).for_each(|_| frame(&mut d, &t, On::Grid, hz, [0.0, 0.0, 0.0, thr], wind));
            let (pos, rot) = (d.pos, d.rot);
            assert!(d.up().angle_between(t.normal(300.0, 330.0)) < 0.02, "class {class} at {hz} on {deg} deg: up {}", d.up());
            (0..(4.0 * hz) as usize).for_each(|_| frame(&mut d, &t, On::Grid, hz, [0.0, 0.0, 0.0, thr], wind));
            assert!(d.pos.distance(pos) < 1e-3 && d.rot.angle_between(rot) < 1e-3, "class {class} at {hz} on {deg} deg, armed {armed}, wind {wind}, throttle {thr}: {} m", d.pos.distance(pos));
        }
    }
    // too steep
    let t = slope(45.0);
    let mut d = coming(5, On::Grid, 0.3, 0.0, 0.0, -45f32.to_radians());
    d.pos.y += t.height(300.0, 330.0);
    let from = d.pos;
    (0..90).for_each(|_| frame(&mut d, &t, On::Grid, 60.0, [0.0; 4], 0.0));
    assert!(d.pos.x < from.x - 0.5, "{} {}", d.pos, from);
}

/// The same limit as ever: 5 m/s into what is hit, once.
#[test]
fn crashes_begin_where_they_did() {
    let t = flat();
    for on in ALL {
        for class in CLASSES {
            for tilt in [0.0f32, -15.0, -30.0] {
                for fwd in [0.0, 3.0, 8.0, 15.0] {
                    let mut at = |v: f32| {
                        let mut d = coming(class, on, v, fwd, tilt.to_radians(), 0.0);
                        d.pos.y -= 0.05 * DRONE_SPECS[class].vis_scale * (tilt == 0.0) as u8 as f32;
                        land(d, &t, on, 60.0).crashes
                    };
                    assert_eq!((at(1.0), at(3.0), at(4.5)), (0, 0, 0), "{on:?} class {class}, tilt {tilt}, {fwd} m/s");
                    assert!(at(5.6) >= 1, "{on:?} class {class}, tilt {tilt}, {fwd} m/s");
                }
            }
        }
    }
}

/// With some throttle left on, in both modes, and up again.
#[test]
fn no_twitching_and_off_again() {
    let t = flat();
    for class in CLASSES {
        for hz in RATES {
            for acro in [true, false] {
                let mut d = coming(class, On::Grid, 0.8, 0.5, 0.05, -0.04);
                d.acro = acro;
                // as after a flight
                d.pos.y = 0.6;
                (0..(0.2 * hz) as usize).for_each(|_| frame(&mut d, &t, On::Grid, hz, [0.0, 0.0, 0.0, 0.45], 0.0));
                (0..(1.5 * hz) as usize).for_each(|_| frame(&mut d, &t, On::Grid, hz, [0.0, 0.0, 0.0, 0.15], 0.0));
                let (mut most, y) = (0.0f32, d.pos.y);
                for _ in 0..hz as usize {
                    frame(&mut d, &t, On::Grid, hz, [0.0, 0.0, 0.0, 0.15], 0.0);
                    most = most.max(d.spin.length());
                    assert!((d.pos.y - y).abs() < 1e-3, "class {class} at {hz}, acro {acro}: hops");
                }
                assert!(most < 0.02, "class {class} at {hz}, acro {acro}: turns at {most}");
                (0..(0.8 * hz) as usize).for_each(|_| frame(&mut d, &t, On::Grid, hz, [0.0, 0.0, 0.0, 0.65], 0.0));
                assert!(d.pos.y > 0.5 && d.up().y > 0.99 && d.crashes == 0, "class {class} at {hz}, acro {acro}: {} {}", d.pos, d.up());
            }
        }
    }
}

/// Blocks, meshes and grids: the pad of every kind of world.
#[test]
fn the_same_in_other_worlds() {
    for name in [voxel::WORLD, places::PARIS, places::FROST, "Fjordland"] {
        let mut w = phys_tests::load(name, None);
        for class in [0, 5, 19] {
            let mut s = phys_tests::Sim::new(class, &w);
            s.d.on_pad = false;
            s.d.real = true;
            let vis = DRONE_SPECS[class].vis_scale;
            // (some pads are slabs)
            for _ in 0..90 {
                s.frame(&mut w, 1.0 / 60.0, [0.0; 4], 0.0, [1.0; 3]);
            }
            let floor = s.d.pos.y;
            (s.d.pos.y, s.d.vel) = (floor + 0.02 * vis, Vec3::new(0.0, -3.0, 0.0));
            let mut hop = 0.0f32;
            for i in 0..120 {
                s.frame(&mut w, 1.0 / 60.0, [0.0; 4], 0.0, [1.0; 3]);
                hop = hop.max(if i > 1 { s.d.pos.y - floor } else { 0.0 });
            }
            assert!((0.01..0.09).contains(&hop) && (s.d.pos.y - floor).abs() < 0.01 && s.d.crashes == 0, "{name} class {class}: hop {hop}, ends {} off, up {}", s.d.pos.y - floor, s.d.up());
            assert!(s.d.vel == Vec3::ZERO, "{name} class {class}: {}", s.d.vel);
        }
    }
    voxel::leave();
}

/// The server's own checks (server/src/envelope.rs, as they have been for long)
/// take every landing: hops, slides and somersaults.
#[test]
fn servers_take_every_landing() {
    use crate::local::room::envelope::{can_aim, Around, Motion};
    let t = flat();
    let holes = |_: [f32; 3]| false;
    for on in ALL {
        for class in CLASSES {
            for hz in [60.0, 144.0] {
                for (down, fwd, tilt) in [(3.0, 0.0, 0.0), (4.9, 15.0, 0.0), (1.0, 25.0, 0.0), (2.0, 15.0, -32.0f32), (4.9, 25.0, -40.0), (4.0, 12.0, 25.0), (3.0, 0.0, 30.0)] {
                    let mut d = coming(class, on, down, fwd, tilt.to_radians(), 0.0);
                    let (mut m, mut at, mut gun, mut aside) = (Motion::default(), 0.0, 0.0, [0u8; 6]);
                    for i in 0..(4.0 * hz) as usize {
                        frame(&mut d, &t, on, hz, [0.0; 4], 0.0);
                        let now = i as f32 / hz;
                        // the fastest gun, all the way down: a blow may turn
                        // a shot or two aside, but the third in a row is refused
                        if now >= gun {
                            gun += net::proto::GUNS[1].dt;
                            for (tilt, n) in aside.iter_mut().enumerate() {
                                let ok = can_aim(&m.poses, (now * 1000.0) as u32 + 1000, pvp::gun_dir(&d, tilt).to_array());
                                *n = if ok { 0 } else { *n + 1 };
                                assert!(*n < 3, "{on:?} class {class} at {hz}, {down} {fwd} m/s, {tilt}: shots refused after {now} s");
                            }
                        }
                        if now < at {
                            continue;
                        }
                        at += 1.0 / 30.0;
                        let s = net::state_of(&d, (now * 1000.0) as u32 + 1000, 1, 0, 0, [0.0; 3]);
                        let a = Around { class: class as u8, round: 1, is_new: false, solid: None, holes: &holes, starts: true, homes: &[] };
                        m.note(s);
                        let bad = m.step(&s, s.t, &a);
                        assert!(bad.is_none() && !m.is_held(s.t), "{on:?} class {class} at {hz}, {down} {fwd} m/s, {tilt} deg: {bad:?} after {now} s");
                    }
                }
            }
        }
    }
}

/// Whirling through the air a wreck doesn't get faster and faster.
#[test]
fn a_cartwheel_slows_down() {
    let t = flat();
    for class in CLASSES {
        for hz in RATES {
            let mut d = coming(class, On::Grid, 0.0, 5.0, 0.0, 0.0);
            (d.pos.y, d.spin) = (60.0, Vec3::new(90.0, 60.0, -120.0));
            let was = d.spin.length();
            for _ in 0..(1.5 * hz) as usize {
                frame(&mut d, &t, On::Grid, hz, [0.0; 4], 0.0);
                assert!(d.spin.length() < 1.4 * was && d.rot.is_finite(), "class {class} at {hz}: {}", d.spin);
            }
        }
    }
}
