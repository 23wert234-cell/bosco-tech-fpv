//! After a crash: the wreck stays, the pilot gets away by one of the two ways.
use super::down::*;
use super::phys_tests::{load, Sim, World};
use super::*;

const DT: f32 = 1.0 / 60.0;
const QUAD: usize = 6;

fn flat() -> Terrain {
    set_active_map_bounds(-1000.0, -1430.0, 2000.0, 2000.0);
    set_active_pad(Vec3::ZERO, 0.0);
    Terrain { h: vec![0.0; 161 * 161] }
}

fn gate(z: f32) -> Gate {
    Gate { c: Vec3::new(300.0, 1.0, z), yaw: std::f32::consts::PI, flash: 0.0, shape: 0 }
}

/// Racing, two gates passed.
fn racer(class: usize) -> (Drone, Vec<Gate>) {
    let gates: Vec<Gate> = (0..5).map(|i| gate(200.0 - 40.0 * i as f32)).collect();
    let mut d = Drone::new();
    (d.class, d.real, d.racing, d.on_pad, d.next, d.gates) = (class, true, true, false, 2, 2);
    (d.pos, d.vel) = (Vec3::new(330.0, 1.0, 150.0), Vec3::new(0.0, -9.0, -6.0));
    (d, gates)
}

fn fly(d: &mut Drone, gates: &mut [Gate], t: &Terrain, secs: f32, st: [f32; 4]) {
    for _ in 0..(secs / DT) as usize {
        d.update(DT, st[0], st[1], st[2], st[3], 0.0, [1.0; 3], gates, t, true, DRONE_SPECS[d.class]);
    }
}

#[test]
fn real_the_quad_stays_where_it_fell_and_flies_off_from_there() {
    let t = flat();
    for class in QUADS {
        let (mut d, mut gates) = racer(class);
        fly(&mut d, &mut gates, &t, 0.2, [0.0, 0.0, 0.0, 0.6]);
        assert!(d.crash_t > 0.0 && d.crashes == 1);
        fly(&mut d, &mut gates, &t, 3.0, [0.0, 0.0, 0.0, 0.6]);
        assert!(d.crash_t <= 0.0 && !d.ev_respawn && d.down.on, "class {class}");
        let at = d.pos;
        assert!(at.distance(Vec3::new(330.0, 0.0, 150.0)) < 12.0, "{at}");
        // the throttle is still up: nothing turns
        fly(&mut d, &mut gates, &t, 1.0, [0.0, 0.0, 0.0, 1.0]);
        assert!(d.down.lock && d.pos.distance(at) < 0.05 && d.rpm < 500.0, "class {class}: {} {}", d.pos.distance(at), d.rpm);
        // on its back, whatever it was
        (d.rot, d.pos.y) = (Quat::from_rotation_z(3.0), 0.1);
        fly(&mut d, &mut gates, &t, 0.5, [0.0; 4]);
        assert!(!d.down.lock && d.on_its_back() && d.may_go_back());
        for _ in 0..180 {
            if d.up().y < 0.7 {
                fly(&mut d, &mut gates, &t, DT, [0.0, 1.0, 0.0, 0.0]);
            }
        }
        fly(&mut d, &mut gates, &t, 0.5, [0.0; 4]);
        assert!(d.up().y > 0.9, "class {class} is still on its back: {}", d.up());
        d.acro = false;
        fly(&mut d, &mut gates, &t, 2.0, [0.0, 0.0, 0.0, 0.9]);
        assert!(d.pos.y > 2.0 && !d.down.on && !d.may_go_back(), "class {class}: {}", d.pos);
        // the clock only ran on
        assert_eq!((d.crashes, d.fined, d.next), (1, 0, 2));
        let flown = 0.2 + 3.0 + 1.0 + 0.5 + 0.5 + 2.0;
        assert!((flown - 0.1..flown + 3.1).contains(&d.race_t), "{}", d.race_t);
    }
}

#[test]
fn quick_is_what_it_always_was() {
    let t = flat();
    let (mut d, mut gates) = racer(QUAD);
    d.real = false;
    fly(&mut d, &mut gates, &t, 1.8, [0.0, 0.0, 0.0, 0.5]);
    assert!(d.ev_respawn && d.crash_t <= 0.0 && !d.down.on && !d.may_go_back());
    assert!(d.pos.distance(gates[1].c + gates[1].normal() * 2.5) < 3.0, "{}", d.pos);
    assert_eq!((d.crashes, d.fined, d.next), (1, 2000, 2));
    assert!((d.race_t - 1.8 - CRASH_PENALTY_S).abs() < 0.05);
}

#[test]
fn back_at_the_start_the_race_goes_on() {
    let t = flat();
    let (mut d, mut gates) = racer(QUAD);
    d.soc = 0.4;
    fly(&mut d, &mut gates, &t, 2.5, [0.0, 0.0, 0.0, 0.6]);
    assert!(d.may_go_back());
    let was = d.race_t;
    d.back_to_start(&gates, &t);
    assert!((d.race_t - was - CRASH_PENALTY_S).abs() < 1e-4);
    assert_eq!((d.next, d.gates, d.fined, d.soc < 0.41, d.on_pad), (2, 2, 2000, true, false));
    assert!(d.pos.distance(Vec3::Y * 0.06) < 0.01 && !d.may_go_back());
    // the motors are off, and stay so with the throttle up
    fly(&mut d, &mut gates, &t, 1.0, [0.0, 0.0, 0.0, 0.9]);
    assert!(d.pos.y < 0.1 && d.rpm < 1.0 && d.race_t > was + 2.9);
    fly(&mut d, &mut gates, &t, 0.1, [0.0; 4]);
    fly(&mut d, &mut gates, &t, 1.0, [0.0, 0.0, 0.0, 0.9]);
    assert!(d.pos.y > 1.0 && !d.down.on);
    // no gate was passed on the way there
    assert_eq!((d.next, d.crashes), (2, 1));
    // before the start gate there is no clock to add to
    let (mut d, gates) = racer(QUAD);
    (d.racing, d.next) = (false, 0);
    d.back_to_start(&gates, &t);
    assert_eq!((d.race_t, d.fined), (0.0, 0));
}

#[test]
fn a_plane_goes_to_the_launcher() {
    let t = flat();
    for class in FIRST_WING..WING_END {
        let (mut d, mut gates) = racer(class);
        d.vel = Vec3::new(0.0, -20.0, -20.0);
        fly(&mut d, &mut gates, &t, 1.9, [0.0, 0.0, 0.0, 0.8]);
        assert_eq!((d.crashes, d.fined, d.next, d.crash_t <= 0.0), (1, 2000, 2, true), "class {class}");
        assert!(d.pos.distance(Vec3::ZERO) < 4.0, "class {class}: {}", d.pos);
        // not with the throttle that was still up
        fly(&mut d, &mut gates, &t, 0.5, [0.0, 0.0, 0.0, 0.8]);
        assert!(d.pos.length() < 4.0, "class {class}: {}", d.pos);
        d.acro = false;
        fly(&mut d, &mut gates, &t, 0.3, [0.0; 4]);
        fly(&mut d, &mut gates, &t, 5.0, [0.0, 0.0, 0.0, 1.0]);
        assert!(d.wing.phase != wing::Phase::Held && d.pos.length() > 10.0, "class {class}: {} {:?} {:?} thr {} rpm {}", d.pos, d.wing.phase, d.vel, d.thr_cmd, d.rpm);
    }
}

#[test]
fn water_and_the_void_give_it_back_by_themselves() {
    let t = flat();
    let (mut d, mut gates) = racer(QUAD);
    (d.pos.y, d.vel) = (20.0, Vec3::ZERO);
    d.drown();
    fly(&mut d, &mut gates, &t, 1.4, [0.0; 4]);
    assert!(d.crash_t > 0.0 && d.fined == 0, "the crash view comes first");
    fly(&mut d, &mut gates, &t, 0.2, [0.0; 4]);
    assert!(d.pos.length() < 0.1 && d.fined == 2000 && !d.drowned);
    // hit something, then rolled in
    let (mut d, mut gates) = racer(QUAD);
    d.crash(8.0, Vec3::Y);
    d.ev_crash = false;
    d.drown();
    assert!(d.drowned && d.crashes == 1);
    fly(&mut d, &mut gates, &t, 1.6, [0.0; 4]);
    assert!(d.pos.length() < 0.1);
    // a hole in the world
    let (mut d, gates) = racer(QUAD);
    d.pos.y = -30.0;
    d.lie(DT, &t, &DRONE_SPECS[QUAD]);
    assert!(d.crash_t > 0.0 && d.crash_over(DT, &gates, &t) && d.pos.length() < 0.1);
}

#[test]
fn the_button_is_held_and_a_switch_that_is_on_does_nothing() {
    let hold = |b: &mut Back, may, button, sticks, s: f32| (0..(s / DT).round() as usize).any(|_| b.step(may, button, sticks, DT));
    let mut b = Back::default();
    assert!(!hold(&mut b, true, true, false, 5.0), "on all the time");
    assert!(!hold(&mut b, true, false, false, 0.1));
    assert!(!hold(&mut b, true, true, false, 0.7) && b.held > 0.8);
    assert!(!hold(&mut b, true, false, false, 0.1) && b.held == 0.0, "let go too early");
    assert!(hold(&mut b, true, true, false, 0.9));
    assert!(!hold(&mut b, true, true, false, 3.0), "once");
    assert!(!hold(&mut b, false, false, false, 0.1) && !hold(&mut b, false, true, false, 3.0));
    // with the sticks
    assert!(!hold(&mut b, true, false, false, 0.1) && !hold(&mut b, true, false, true, 1.4));
    assert!(hold(&mut b, true, false, true, 0.2));
    assert!(stick_sign([0.0, 0.1, -1.0, 0.0]) && stick_sign([0.0, 0.0, 1.0, 0.0]));
    assert!(!stick_sign([0.0, 1.0, 1.0, 0.0]) && !stick_sign([0.0, 0.0, 1.0, 0.5]) && !stick_sign([0.0; 4]));
}

#[test]
fn the_help_says_what_applies_now() {
    let t = flat();
    let keys = Hands::Keys { flip: "UP OR LEFT".into(), arm: "X".into(), back: "BACKSPACE".into(), fix: "F".into() };
    let (pad, bare) = (Hands::Pad { arm: Some(0), back: Some(4), fix: None }, Hands::Pad { arm: None, back: None, fix: None });
    let say = |d: &Drone, h: &Hands| help(d, h, d.price(&[], &t)).unwrap();
    let (mut d, mut gates) = racer(QUAD);
    assert_eq!(help(&d, &keys, 0), None, "in flight");
    fly(&mut d, &mut gates, &t, 0.3, [0.0; 4]);
    assert!(d.crash_t > 0.0 && help(&d, &keys, 0).is_none(), "the crash view");
    fly(&mut d, &mut gates, &t, 2.0, [0.0, 0.0, 0.0, 0.5]);
    assert_eq!(say(&d, &keys), ("THROTTLE DOWN".into(), "HOLD BACKSPACE: BACK TO START  +2 s".into()));
    assert_eq!(say(&d, &pad).1, "HOLD BTN 4: BACK TO START  +2 s");
    assert_eq!(say(&d, &bare).1, "HOLD THROTTLE DOWN + FULL YAW: BACK TO START  +2 s");
    assert_eq!(say(&d, &Hands::Touch).1, "HOLD START: BACK TO START  +2 s");
    d.racing = false;
    (d.rot, d.pos.y) = (Quat::from_rotation_z(3.0), 0.1);
    fly(&mut d, &mut gates, &t, 0.3, [0.0; 4]);
    assert_eq!(say(&d, &keys), ("FLIP: HOLD UP OR LEFT".into(), "HOLD BACKSPACE: BACK TO START".into()));
    assert_eq!(say(&d, &pad).0, "FLIP: PUSH THE ROLL/PITCH STICK");
    // the ground is not felt in every frame
    let felt = d.mot.ground.take();
    assert_eq!(say(&d, &pad).0, "FLIP: PUSH THE ROLL/PITCH STICK");
    d.mot.ground = felt;
    d.armed = false;
    assert_eq!((say(&d, &keys).0, say(&d, &pad).0, say(&d, &Hands::Touch).0), ("X: ARM".into(), "BTN 0: ARM".into(), "TAP ARM".into()));
    (d.armed, d.rot) = (true, Quat::IDENTITY);
    assert_eq!(say(&d, &keys).0, "TAKE OFF");
    d.soc = 0.0;
    assert_eq!(say(&d, &keys).0, "BATTERY EMPTY - F: NEW ONE");
    d.soc = 1.0;
    d.back_to_start(&gates, &t);
    assert_eq!(say(&d, &keys), ("THROTTLE DOWN".into(), String::new()));
    d.real = false;
    assert_eq!(help(&d, &keys, 0), None);
}

#[test]
fn stuck_is_noticed_and_hovering_or_the_end_of_the_sky_is_not() {
    let t = flat();
    let (mut d, mut gates) = racer(QUAD);
    fly(&mut d, &mut gates, &t, 2.5, [0.0; 4]);
    d.rot = Quat::IDENTITY;
    let at = d.pos;
    for _ in 0..240 {
        fly(&mut d, &mut gates, &t, DT, [0.0, 0.0, 0.0, 0.9]);
        (d.pos, d.vel) = (at, Vec3::ZERO);
    }
    assert!(d.is_stuck() && d.may_go_back());
    // or crashes in the same place over and over
    let (mut d, mut gates) = racer(QUAD);
    for n in 1..=4 {
        assert!(!d.is_stuck());
        d.pos = Vec3::new(330.0, 1.0, 150.0);
        d.crash(6.0, Vec3::Y);
        fly(&mut d, &mut gates, &t, 2.0, [0.0; 4]);
        assert_eq!((d.is_stuck(), d.crashes), (n == 4, 1));
    }
    // wedged in without a crash as well
    let (mut d, mut gates) = racer(QUAD);
    d.vel = Vec3::ZERO;
    for _ in 0..240 {
        fly(&mut d, &mut gates, &t, DT, [0.0, 0.0, 0.0, 0.9]);
        (d.pos, d.vel, d.rot) = (at, Vec3::ZERO, Quat::IDENTITY);
    }
    assert!(d.is_stuck() && d.may_go_back() && d.crashes == 0);
    let (mut d, mut gates) = racer(QUAD);
    (d.pos.y, d.vel, d.acro) = (200.0, Vec3::ZERO, false);
    fly(&mut d, &mut gates, &t, 15.0, [0.0, 0.0, 0.0, 1.0]);
    assert!(d.pos.y > 215.0 && !d.is_stuck() && !d.down.on);
}

/// A way that is `d` m shorter from the pad.
#[test]
fn a_shorter_way_is_paid_for() {
    let t = flat();
    let gates = vec![gate(200.0), Gate { c: Vec3::new(0.0, 0.0, -20.0), ..gate(0.0) }, gate(100.0)];
    let lying = |class: usize, x: f32| {
        let mut d = Drone::new();
        (d.class, d.real, d.racing, d.on_pad, d.next) = (class, true, true, false, 1);
        (d.pos, d.race_t) = (Vec3::new(x, 0.0, -20.0), 10.0);
        d.down.on = true;
        d
    };
    let mut d = lying(QUAD, 63.2);
    assert_eq!(d.price(&gates, &t), 7400); // 43.2 m
    let keys = Hands::Keys { flip: String::new(), arm: String::new(), back: "BACKSPACE".into(), fix: String::new() };
    assert_eq!(help(&d, &keys, d.price(&gates, &t)).unwrap().1, "HOLD BACKSPACE: BACK TO START  +7.4 s");
    d.back_to_start(&gates, &t);
    assert_eq!((d.fined, d.told.0, (d.race_t * 10.0).round()), (7400, 7400, 174.0));
    // a plane goes there by itself, for the same price
    let mut p = lying(FIRST_WING, 63.2);
    p.crash_t = 1e-3;
    assert!(p.crash_over(DT, &gates, &t) && p.fined == 7400 && p.told.0 == 7400);
    // nearer to the gate than the pad is, or no gate left: the 2 s
    assert_eq!(lying(QUAD, 15.0).price(&gates, &t), 2000);
    assert_eq!(lying(QUAD, 63.2).price(&[], &t), 2000);
    // fallen out of the world: not how deep; and nowhere at all is a number, too
    let mut d = lying(QUAD, 63.2);
    d.pos.y = -900.0;
    assert_eq!(d.price(&gates, &t), 7400);
    d.pos = Vec3::NAN;
    d.down.fell = (Vec3::new(63.2, 0.0, -20.0), 1);
    assert_eq!(d.price(&gates, &t), 7400);
    // online the clock runs from GO on, here from the first gate on
    let mut d = lying(QUAD, 63.2);
    (d.racing, d.race_t) = (false, 0.0);
    assert_eq!(d.price(&gates, &t), 0);
    d.timed = true;
    d.back_to_start(&gates, &t);
    assert_eq!((d.fined, d.race_t), (7400, 0.0));
    // never more than the server counts, so that the clocks agree
    let mut d = lying(QUAD, 63.2);
    d.fine(599_000);
    d.back_to_start(&gates, &t);
    assert_eq!((d.fined, d.race_t), (600_000, 610.0));
}

#[test]
fn races_online_are_real_for_everybody() {
    for choice in 0..NAMES.len() {
        assert!(is_real(choice, Some(0), false));
        // alone, and in Freestyle online, as chosen
        assert_eq!((is_real(choice, None, false), is_real(choice, Some(1), false)), (choice == 0, choice == 0));
        // fights, mini games and the demo never
        assert!(!is_real(choice, Some(2), false) && !is_real(choice, Some(3), false) && !is_real(choice, Some(4), false) && !is_real(choice, None, true));
    }
    assert_eq!((row(0).as_str(), row(1).as_str()), ("REAL", "QUICK (REAL IN ONLINE RACES)"));
}

/// As in the main loop: the replay is shown until the wreck lies, then the
/// view is the drone's, there where it lies.
#[test]
fn the_view_returns_from_the_replay_to_the_drone_where_it_lies() {
    let t = flat();
    for real in [true, false] {
        let (mut d, mut gates) = racer(QUAD);
        d.real = real;
        (d.pos, d.vel) = (Vec3::new(330.0, 9.0, 150.0), Vec3::new(0.0, -14.0, -6.0));
        let (mut cam, mut shown, mut hit) = (CrashCam::default(), 0, Vec3::ZERO);
        for _ in 0..600 {
            fly(&mut d, &mut gates, &t, DT * 1.01, [0.0, 0.0, 0.0, 0.5]);
            cam.record(DT, &d);
            cam.end(&d);
            if std::mem::take(&mut d.ev_crash) {
                cam.start(d.vel, &|_, _| true);
                hit = d.pos;
            }
            let view = cam.view(true);
            assert_eq!(view.is_some(), d.crash_t > 0.0, "the replay is there as long as the crash");
            assert!(cam.view(false).is_none(), "CRASH REPLAY OFF: never");
            if let Some((_, p)) = view {
                assert!(p.pos.distance(hit) < 14.0);
                shown += 1;
            } else if shown > 0 {
                break;
            }
        }
        assert!(shown as f32 * DT > CRASH_RESPAWN_S - 0.1, "{shown}");
        // the place is where it fell, not the pad or a gate
        assert_eq!((d.pos.distance(hit) < 8.0, d.down.on, d.ev_respawn), (real, real, !real), "{hit} {}", d.pos);
        // and it stays the drone's view when it is turned over and flies off
        for i in 0..240 {
            let st = if i < 20 { [0.0; 4] } else { pilot(&d, i) };
            fly(&mut d, &mut gates, &t, DT * 1.01, st);
            cam.record(DT, &d);
            cam.end(&d);
            assert!(cam.view(true).is_none() || d.crash_t > 0.0);
        }
    }
}

// ---- on the maps ----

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
}

/// Where to fly to and what that is: a wall, a roof, a tree, a gate, water,
/// a slope.
fn aims(w: &World, r: &mut Rnd, n: usize) -> Vec<(&'static str, Vec3)> {
    let (ox, oz, sx, sz) = active_map_bounds();
    let mut out: Vec<(&str, Vec3)> = Vec::new();
    let pick = |r: &mut Rnd, len: usize| ((r.u() * len as f32) as usize).min(len - 1);
    let solid: Vec<(Vec3, Vec3)> = w.lm.iter().filter(|l| !is_water(l)).map(|l| (l.0, l.1 * 0.5)).chain(w.structs.iter().map(|s| (s.c, s.h))).collect();
    for _ in 0..n {
        if !solid.is_empty() {
            let (c, h) = solid[pick(r, solid.len())];
            out.push(("wall", c + Vec3::new(h.x * r.s(), h.y * r.s() * 0.9, h.z * r.s())));
            out.push(("roof", c + Vec3::new(h.x * r.s(), h.y, h.z * r.s())));
        }
        if !w.obs.is_empty() {
            let o = &w.obs[pick(r, w.obs.len())];
            out.push(("tree", o.p.lerp(o.p.with_y(o.top()), r.u())));
        }
        if !w.gates.is_empty() {
            let g = &w.gates[pick(r, w.gates.len())];
            let side = if r.u() < 0.5 { -1.0 } else { 1.0 };
            out.push(("gate", g.c + g.side() * (side * g.half_width()) + Vec3::Y * (r.u() * g.height())));
        }
        if !w.water.is_empty() {
            let p = w.water[pick(r, w.water.len())];
            out.push(("water", Vec3::new(p.x + p.hx * r.s(), p.top, p.z + p.hz * r.s())));
        }
        // the steepest of some places
        let steep = (0..40).map(|_| (ox + sx * (0.1 + 0.8 * r.u()), oz + sz * (0.1 + 0.8 * r.u())))
            .min_by(|a, b| w.terr.normal(a.0, a.1).y.total_cmp(&w.terr.normal(b.0, b.1).y)).unwrap();
        out.push(("slope", Vec3::new(steep.0, w.terr.height(steep.0, steep.1), steep.1)));
        let p = (ox + sx * (0.1 + 0.8 * r.u()), oz + sz * (0.1 + 0.8 * r.u()));
        out.push(("ground", Vec3::new(p.0, w.terr.height(p.0, p.1), p.1)));
    }
    out
}

/// A pilot who does what the help says.
fn pilot(d: &Drone, k: usize) -> [f32; 4] {
    if d.down.lock {
        return [0.0; 4];
    }
    if d.lies_over() {
        // another way every two seconds
        let way = [[0.0, 1.0], [1.0, 0.0], [0.0, -1.0], [-1.0, 0.0]][(k / 120) % 4];
        return [way[0], way[1], 0.0, 0.0];
    }
    [0.0, 0.0, 0.0, 0.85]
}

/// Crashes into everything there is, on all maps: the wreck comes to rest,
/// above the ground, and lies still; then the pilot flies away, or is offered
/// the way back, and that one works.
#[test]
fn the_pilot_always_gets_away() {
    let _g = TEST_GLOBALS.lock().unwrap_or_else(|e| e.into_inner());
    let set = |k: &str, d: &str| std::env::var(k).unwrap_or(d.into());
    let n: usize = set("DOWN_N", "6").parse().unwrap();
    let mut bad = Vec::new();
    let all: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
    let all: Vec<String> = all.into_iter().map(|w| w.world).collect();
    for map in set("DOWN_MAPS", &all.join(",")).split(',') {
        let mut r = Rnd(map.bytes().fold(7, |a, b| a * 31 + b as u32) | 1);
        for course in [false, true] {
            let ws: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
            let name = ws.iter().find(|w| w.world == map).and_then(|w| course_list(w).into_iter().find(|c| c != "FREESTYLE"));
            if course && name.is_none() {
                continue;
            }
            let mut w = load(map, name.as_deref().filter(|_| course));
            let mut sum: std::collections::BTreeMap<&str, [u32; 5]> = Default::default();
            for (i, (what, aim)) in aims(&w, &mut r, n).into_iter().enumerate() {
                w.obs.iter_mut().for_each(|o| o.restore());
                let class = [0, 2, 4, 6, 8][i % 5];
                let mut s = Sim::new(class, &w);
                let dir = Vec3::new(r.s(), if matches!(what, "roof" | "ground" | "water" | "slope") { -0.6 - r.u() } else { -0.3 * r.u() }, r.s()).normalize();
                let from = aim - dir * (4.0 + 6.0 * r.u());
                (s.d.on_pad, s.d.real, s.d.racing, s.d.acro) = (false, true, true, false);
                (s.d.pos, s.d.vel, s.block_from) = (from, dir * (9.0 + 16.0 * r.u()), from);
                s.d.rot = Quat::from_euler(EulerRot::YXZ, r.s() * 3.0, r.s() * 3.0, r.s() * 3.0);
                if s.d.pos.y < w.terr.floor(from) + 0.5 {
                    continue;
                }
                let c = sum.entry(what).or_default();
                let mut k = 0;
                while s.d.crash_t <= 0.0 && k < 240 {
                    s.frame(&mut w, DT, [0.0, 0.0, 0.0, 0.3], 1.0, [1.0; 3]);
                    k += 1;
                }
                if s.d.crash_t <= 0.0 {
                    continue; // missed it
                }
                c[0] += 1;
                let mut say = |why: &str, d: &Drone| bad.push(format!("{map} {what} class {class} aim {aim:.1}: {why}; at {:.2} up {:.2} v {:.2} ground {:?} roof {:?} tried {}", d.pos, d.up().y, d.vel.length(), d.mot.ground, d.mot.roof, d.is_stuck()));
                let mut deep = 0;
                k = 0;
                while s.d.crash_t > 0.0 && k < 700 {
                    s.frame(&mut w, DT, [0.0, 0.0, 0.0, 0.5], 1.0, [1.0; 3]);
                    k += 1;
                    // (a building may push it into the ground for a moment)
                    deep = if s.d.pos.y < w.terr.floor(s.d.pos) - 1.0 { deep + 1 } else { 0 };
                    if deep > 150 {
                        say("under the ground", &s.d);
                        break;
                    }
                }
                if s.d.crash_t > 0.0 {
                    say("never came to rest", &s.d);
                    continue;
                }
                if s.d.fined > 0 {
                    c[1] += 1; // lost in water
                    let buried = s.left.is_some_and(|(p, _)| p.y < w.terr.floor(p) - 0.5);
                    c[4] += buried as u32;
                    if !buried && !s.left.is_some_and(|(_, wet)| wet) {
                        say(&format!("sent back without water, from {:?}", s.left), &s.d);
                    }
                } else {
                    // hands off: it may slide on a moment, then it lies still
                    // (or falls on down a cliff; the walls of the quarry are
                    // 200 m of steep slope, which takes a minute)
                    let mut still = 0;
                    for _ in 0..12000 {
                        s.frame(&mut w, DT, [0.0, 0.0, 0.0, 0.5], 1.0, [1.0; 3]);
                        still = if s.d.vel.length() < 0.2 && s.d.crash_t <= 0.0 { still + 1 } else { 0 };
                        if still > 100 || s.d.fined > 0 {
                            break;
                        }
                    }
                    if s.d.pos.y < w.terr.floor(s.d.pos) - 0.5 {
                        say("lies under the ground", &s.d);
                    }
                    let (at, rot, mut way, mut turn) = (s.d.pos, s.d.rot, 0.0f32, 0.0f32);
                    for _ in 0..120 {
                        s.frame(&mut w, DT, [0.0, 0.0, 0.0, 0.5], 1.0, [1.0; 3]);
                        way = way.max(s.d.pos.distance(at));
                        turn = turn.max(s.d.rot.angle_between(rot));
                    }
                    if (way > 0.05 || turn > 0.1) && s.d.crash_t <= 0.0 && s.d.fined == 0 {
                        say(&format!("moves by itself {way:.2} m {turn:.2} rad"), &s.d);
                    }
                }
                let mut k = 0;
                while s.d.down.on && s.d.fined == 0 && k < 3600 {
                    let st = pilot(&s.d, k);
                    s.frame(&mut w, DT, st, 1.0, [1.0; 3]);
                    k += 1;
                    if s.d.is_stuck() && k > 400 {
                        break;
                    }
                }
                if s.d.fined == 0 && !s.d.down.on {
                    c[2] += 1;
                    continue;
                }
                if s.d.fined == 0 {
                    c[3] += 1;
                    if !s.d.is_stuck() {
                        say("neither gets away nor is told to be stuck", &s.d);
                    }
                    if !s.d.may_go_back() && s.d.crash_t <= 0.0 && s.d.pos.distance(active_pad().0) > 4.0 {
                        say("no way back", &s.d);
                    }
                    s.d.back_to_start(&w.gates, &w.terr);
                    s.block_from = s.d.pos;
                }
                let pad = s.d.pos;
                (0..20).for_each(|_| s.frame(&mut w, DT, [0.0; 4], 1.0, [1.0; 3]));
                let off = (0..120).any(|_| {
                    s.frame(&mut w, DT, [0.0, 0.0, 0.0, 0.7], 1.0, [1.0; 3]);
                    !s.d.down.on && s.d.pos.y > pad.y + 1.0
                });
                if !off {
                    say("does not take off from the pad", &s.d);
                }
            }
            println!("T {map}{}: crashes, lost in water, flown away, sent back, buried: {sum:?}", if course { " (course)" } else { "" });
        }
    }
    voxel::leave();
    places::leave();
    bad.iter().for_each(|b| println!("B {b}"));
    assert!(bad.is_empty(), "{} of them", bad.len());
}

/// Where the way back is a short cut: gates that are nearer to the pad than to
/// the gate before them. `cargo test --release short_cuts -- --ignored --nocapture`
#[test]
#[ignore = "a table"]
fn short_cuts_over_the_pad() {
    let _g = TEST_GLOBALS.lock().unwrap_or_else(|e| e.into_inner());
    let ws: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
    for w in &ws {
        for c in course_list(w).into_iter().filter(|c| c != "FREESTYLE") {
            let w = load(&w.world, Some(&c));
            let pad = active_pad().0;
            let saved: Vec<(usize, f32)> = (1..w.gates.len())
                .map(|i| (i, w.gates[i].c.distance(w.gates[i - 1].c) - w.gates[i].c.distance(pad)))
                .filter(|s| s.1 > 0.0).collect();
            let best = saved.iter().copied().fold((0, 0.0), |a, b| if b.1 > a.1 { b } else { a });
            println!("S {c}: {} of {} gates, at most {:.0} m (gate {})", saved.len(), w.gates.len(), best.1, best.0);
        }
    }
    voxel::leave();
    places::leave();
}

/// On every course, at every gate: crashing on purpose and going back to the
/// start is never faster than flying on, neither at a usual speed nor at that
/// of a bronze medal there.
#[test]
fn a_crash_on_purpose_never_pays() {
    let _g = TEST_GLOBALS.lock().unwrap_or_else(|e| e.into_inner());
    let ws: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
    let mut r = Rnd(77);
    let (mut courses, mut places, mut closest, mut dearest) = (0, 0, (f32::MAX, String::new()), (0, String::new()));
    for e in &ws {
        for c in course_list(e).into_iter().filter(|c| c != "FREESTYLE") {
            let w = load(&e.world, Some(&c));
            let pad = active_pad().0;
            let way: f32 = w.gates.windows(2).map(|g| g[0].c.distance(g[1].c)).sum();
            let bronze = e.challenge_targets.get(&c).copied().map(|t| way / t);
            courses += 1;
            for i in 0..w.gates.len() {
                let g = &w.gates[i];
                let from = if i > 0 { w.gates[i - 1].c } else { pad };
                // at the gate before, on the way, and far off it
                let mut at: Vec<(Vec3, bool)> = (0..5).map(|k| (from.lerp(g.c, k as f32 * 0.2), true)).collect();
                at.extend((0..6).map(|_| (from + Vec3::new(r.s(), 0.0, r.s()) * 250.0, false)));
                for (p, on_way) in at {
                    let mut d = Drone::new();
                    (d.real, d.on_pad, d.next, d.class) = (true, false, i, [QUAD, FIRST_WING][places % 2]);
                    // (before the first gate only a race online has a clock)
                    (d.racing, d.timed, d.pos) = (i > 0, i == 0, p.with_y(p.y.max(w.terr.floor(p))));
                    let p = d.pos;
                    let price = d.price(&w.gates, &w.terr);
                    d.back_to_start(&w.gates, &w.terr);
                    assert_eq!((d.fined, price % 100), (price, 0));
                    if price > dearest.0 && on_way {
                        dearest = (price, format!("{c} gate {i}"));
                    }
                    // no way is shorter than the crash view and the button
                    let over = if d.class == QUAD { CRASH_RESPAWN_S + 0.8 } else { CRASH_RESPAWN_S };
                    for v in [PACE, 10.0, 15.0, 25.0, 40.0].into_iter().chain(bronze.filter(|_| on_way)) {
                        let on = p.distance(g.c) / v;
                        let back = price as f32 / 1000.0 + over + pad.distance(g.c) / v;
                        assert!(back > on + 1.0, "{c} gate {i} from {p} at {v:.1} m/s: on {on:.1} s, back {back:.1} s");
                        if back - on < closest.0 {
                            closest = (back - on, format!("{c} gate {i} at {v:.1} m/s"));
                        }
                    }
                    places += 1;
                }
            }
        }
    }
    voxel::leave();
    places::leave();
    println!("P {courses} courses, {places} places; closest {closest:?}; dearest {dearest:?}");
    assert!(courses > 100);
}

/// What the medal times mean as average speeds: from gate to gate in straight
/// lines over the time. `cargo test --release medal_speeds -- --ignored --nocapture`
#[test]
#[ignore = "a table"]
fn medal_speeds() {
    let _g = TEST_GLOBALS.lock().unwrap_or_else(|e| e.into_inner());
    let ws: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
    for w in &ws {
        for c in course_list(w).into_iter().filter(|c| w.challenge_targets.contains_key(c)) {
            let l: f32 = load(&w.world, Some(&c)).gates.windows(2).map(|g| g[0].c.distance(g[1].c)).sum();
            let t: Vec<f32> = w.challenge_targets.get(&c).map_or(Vec::new(), |t| vec![0.8 * t, 0.9 * t, *t]);
            println!("V {c}: {l:.0} m, {:.1?} m/s", t.iter().map(|t| l / t).collect::<Vec<_>>());
        }
    }
    voxel::leave();
    places::leave();
}

// ---- light crashes ----

fn light(class: usize, real: bool) -> (Drone, Vec<Gate>) {
    let (mut d, gates) = racer(class);
    (d.real, d.light.on, d.armed, d.acro) = (real, true, true, false);
    (d.pos, d.vel) = (Vec3::new(330.0, 20.0, 150.0), Vec3::ZERO);
    (d, gates)
}

#[test]
fn a_light_crash_ends_where_the_props_crack() {
    for class in QUADS {
        for real in [true, false] {
            let hit = |v: f32| {
                let (mut d, _) = light(class, real);
                d.crash(v, Vec3::Y);
                d
            };
            let d = hit(HARD_CRASH_V - 0.01);
            assert!(d.ev_light && !d.ev_crash && !d.damaged && !d.down.lock && d.crashes == 1);
            assert!(if real { d.crash_t <= 0.0 } else { d.crash_t < 0.01 && d.light.back });
            let d = hit(HARD_CRASH_V);
            assert!(!d.ev_light && d.ev_crash && d.damaged && d.crash_t == CRASH_RESPAWN_S && d.crashes == 1);
        }
    }
    // as ever: aeroplanes, water, no power, and where they are not allowed
    let normal = |f: &dyn Fn(&mut Drone)| {
        let (mut d, _) = light(QUAD, true);
        f(&mut d);
        d.crash(7.0, Vec3::Y);
        assert!(d.ev_crash && !d.ev_light && d.crash_t == CRASH_RESPAWN_S);
    };
    normal(&|d| d.class = FIRST_WING);
    normal(&|d| d.soc = 0.0);
    normal(&|d| d.light.on = false);
    normal(&|d| d.down.deep = 0.1);
    normal(&|d| d.drown());
    let on: Vec<bool> = [None, Some(0), Some(1), Some(2), Some(3), Some(4)].into_iter().map(|m| may_be_light(m, false)).collect();
    assert_eq!(on, [true, true, true, false, false, false]);
    assert!(!may_be_light(None, true));
}

/// Falls at 7 m/s, the throttle up all the time: it hits and is under way again
/// at once, or, on its back, turned over right away.
#[test]
fn real_the_pilot_keeps_the_drone() {
    let t = flat();
    for class in QUADS {
        let (mut d, mut gates) = light(class, true);
        (d.pos.y, d.vel) = (0.25, Vec3::new(3.0, -8.0, 0.0));
        let mut hit = None;
        for i in 0..240 {
            fly(&mut d, &mut gates, &t, DT * 1.01, [0.0, 0.0, 0.0, 0.8]);
            hit = hit.or(d.light.all.gt(&0).then_some(i));
            assert!(d.crash_t <= 0.0 && !d.down.lock && !d.ev_respawn, "class {class}");
        }
        assert!(hit.is_some_and(|i| i < 20) && d.pos.y > 3.0 && d.pos.x > 330.0 && d.fined == 0, "class {class}: {hit:?} {}", d.pos);
        // onto its back
        let (mut d, mut gates) = light(class, true);
        (d.pos.y, d.vel, d.rot) = (0.25, Vec3::new(0.0, -8.0, 0.0), Quat::from_rotation_z(3.0));
        d.acro = true;
        fly(&mut d, &mut gates, &t, 0.4, [0.0; 4]);
        assert!(d.light.all == 1 && d.lies_over() && !d.down.lock && d.crash_t <= 0.0, "class {class}");
        let turned = (0..300).position(|i| {
            let st = pilot(&d, i);
            fly(&mut d, &mut gates, &t, DT * 1.01, st);
            !d.lies_over()
        });
        assert!(turned.is_some(), "class {class}: turtle mode turns it over");
    }
}

/// QUICK: no waiting, but on the clock it is what a crash always cost, with
/// the same pose and no speed.
#[test]
fn quick_a_light_crash_is_no_short_cut() {
    let t = flat();
    let run = |on: bool| {
        let (mut d, mut gates) = light(QUAD, false);
        d.light.on = on;
        let was = d.race_t;
        d.crash(7.0, Vec3::Y);
        let mut frames = 0;
        while !d.ev_respawn {
            fly(&mut d, &mut gates, &t, DT * 1.01, [0.0, 0.0, 0.0, 0.8]);
            frames += 1;
        }
        (frames, d.race_t - was, d.fined, d.pos, d.vel, d.next, d.crashes)
    };
    let (a, b) = (run(true), run(false));
    assert!(a.0 == 1 && b.0 > 80, "{} {}", a.0, b.0);
    assert!((a.1 - b.1).abs() < 0.03 && a.1 > 3.49, "{} s, was {} s", a.1, b.1);
    assert_eq!((a.2, b.2), (3500, 2000));
    assert_eq!((a.3, a.4, a.5, a.6), (b.3, b.4, b.5, b.6));
    // and the price is paid once
    let (mut d, mut gates) = light(QUAD, false);
    d.crash(7.0, Vec3::Y);
    fly(&mut d, &mut gates, &t, 0.1, [0.0; 4]);
    d.crash(20.0, Vec3::Y);
    fly(&mut d, &mut gates, &t, 1.6, [0.0; 4]);
    assert_eq!(d.fined, 5500);
}

/// Full throttle into a wall and under a roof: the third within a moment is a
/// crash like any other.
#[test]
fn light_crashes_in_a_row_become_a_real_one() {
    let t = flat();
    for real in [true, false] {
        let (mut d, mut gates) = light(QUAD, real);
        for want in [true, true, false] {
            fly(&mut d, &mut gates, &t, 0.5, [0.0, 0.0, 0.0, 0.5]);
            d.crash(7.0, Vec3::Y);
            assert_eq!((std::mem::take(&mut d.ev_light), std::mem::take(&mut d.ev_crash)), (want, !want));
        }
        assert_eq!((d.crash_t, d.crashes), (CRASH_RESPAWN_S, 3));
        // with time between them each is a light one
        let (mut d, mut gates) = light(QUAD, real);
        for _ in 0..4 {
            d.pos.y = 60.0;
            fly(&mut d, &mut gates, &t, 4.2, [0.0, 0.0, 0.0, 0.5]);
            d.crash(7.0, Vec3::Y);
            assert!(std::mem::take(&mut d.ev_light) && !d.ev_crash);
        }
    }
    // the same blow, felt by several parts, is one
    let (mut d, _) = light(QUAD, true);
    (0..5).for_each(|_| d.crash(7.0, Vec3::Y));
    assert_eq!((d.crashes, d.light.all, d.crash_t), (1, 1, 0.0));
    // a pilot who only pushes on
    let mut times = vec![];
    let (mut d, mut gates) = light(QUAD, true);
    d.pos.y = 5.0;
    let (c, h) = (Vec3::new(330.0, 10.0, 120.0), Vec3::new(40.0, 40.0, 5.0));
    for i in 0..60 * 40 {
        let st = if d.down.on { pilot(&d, i) } else { [-1.0, 0.0, 0.0, 1.0] };
        fly(&mut d, &mut gates, &t, DT * 1.01, st);
        d.collide_aabb_drone(c, h, DRONE_SPECS[QUAD].vis_scale);
        if std::mem::take(&mut d.ev_light) {
            times.push(i as f32 * DT);
        }
        d.ev_crash = false;
        assert!(d.pos.is_finite());
    }
    assert!(times.windows(3).all(|w| w[2] - w[0] > 1.0), "{times:?}");
}

/// The server looks for impossible flights (server/src/envelope.rs, the same
/// for years): neither the bounce nor the way back to the gate is one.
#[test]
fn servers_take_light_crashes() {
    use crate::local::room::envelope::{Around, Motion};
    let t = flat();
    let holes = |_: [f32; 3]| false;
    let watch = |real: bool, tell: bool, late: u32| {
        let (mut d, mut gates) = light(QUAD, real);
        (d.pos, d.vel) = (Vec3::new(330.0, 1.2, 60.0), Vec3::new(9.0, -9.0, 0.0));
        let (mut m, mut jump, mut seen, mut last, mut bad) = (Motion::default(), 0, 0, d.pos, vec![]);
        for i in 0..240u32 {
            fly(&mut d, &mut gates, &t, DT * 1.01, [0.0, 0.0, 0.0, 0.7]);
            if i % 2 == late {
                jump += (d.pos.distance(last) > 5.0) as u8;
                last = d.pos;
                let fell = tell && !real && d.light.all != std::mem::replace(&mut seen, d.light.all);
                let s = net::state_of(&d, i * 1000 / 60, 1, if fell { net::proto::F_CRASHED } else { 0 }, jump, [0.0; 3]);
                let s = net::proto::State { flags: if tell { s.flags } else { s.flags & !net::proto::F_CRASHED }, ..s };
                let a = Around { class: QUAD as u8, round: 1, is_new: false, solid: None, holes: &holes, starts: true, homes: &[] };
                bad.extend(m.step(&s, i * 1000 / 60, &a).map(|f| f as usize));
            }
        }
        assert!(d.light.all > 0 && d.ev_respawn != real, "{real}");
        bad
    };
    // told in the frame of the crash, or only after the way back
    for late in [0, 1] {
        assert_eq!((watch(true, true, late), watch(false, true, late)), (vec![], vec![]));
        assert!(!watch(false, false, late).is_empty(), "it has to be told");
    }
}
