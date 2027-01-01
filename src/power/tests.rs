use super::*;
use crate::phys_tests::flat;

/// Bench: throttle, thrust in g, A for one 2207 motor with a 5" propeller at
/// 25.2 V: MEPS NEON 2207 V2 1950KV, SZ5145; Five33 Headsup 2207, HQ 5x4.3x3
/// (miniquadtestbench.com).
const MEPS: [(f32, f32, f32); 10] = [(0.1, 33.0, 0.4), (0.2, 143.0, 1.4), (0.3, 334.0, 3.6), (0.4, 533.0, 6.4), (0.5, 763.0, 10.4), (0.6, 1000.0, 15.5), (0.7, 1233.0, 21.5), (0.8, 1446.0, 28.7), (0.9, 1580.0, 36.8), (1.0, 1699.0, 43.0)];
const FIVE33: [(f32, f32, f32); 4] = [(0.25, 251.0, 3.76), (0.5, 720.0, 10.55), (0.75, 1352.0, 24.27), (1.0, 1960.0, 42.79)];

/// Held in the air at a stick: thrust over weight, A, V.
pub fn held(class: usize, thr: f32, soc: f32, hz: f32) -> (f32, f32, f32) {
    let (t, spec) = (flat(), DRONE_SPECS[class]);
    let mut d = Drone::new();
    (d.class, d.on_pad, d.rpm) = (class, false, rpm_target(thr, 1.0));
    let mut up = 0.0;
    for _ in 0..(3.0 * hz) as usize {
        (d.soc, d.batt_mah, d.vel, d.pos, d.rot, d.spin) = (soc, 1e9, Vec3::ZERO, Vec3::new(300.0, 100.0, 300.0), Quat::IDENTITY, Vec3::ZERO);
        d.update(1.0 / hz, 0.0, 0.0, 0.0, thr, 0.0, [1.0; 3], &mut [], &t, true, spec);
        up = d.vel.y * hz / G + 1.0;
    }
    (up, d.amps, d.pack_v)
}

#[test]
fn stick_and_motor_speed_belong_together() {
    assert_eq!((rpm_target(0.0, 1.0), rpm_target(-1.0, 1.0)), (RPM_IDLE, RPM_IDLE));
    assert!((rpm_target(1.0, 1.0) - RPM_FULL).abs() < 0.1 && (rpm_target(2.0, 1.0) - RPM_FULL).abs() < 0.1);
    for i in 0..100 {
        let s = i as f32 / 100.0;
        assert!(speed(s + 0.01) > speed(s), "always more at {s}");
        assert!((stick(speed(s)) - s).abs() < 1e-3, "{s}");
    }
    assert!(stick(-1.0) < 1e-3 && stick(1.5) == 1.0);
}

/// Between the two benches, a few percent of full thrust aside.
#[test]
fn thrust_and_current_follow_the_bench() {
    let at = |b: &[(f32, f32, f32)], s: f32| {
        let i = b.iter().rposition(|p| p.0 <= s + 1e-4).unwrap_or(0).min(b.len() - 2);
        let (p, q, full) = (b[i], b[i + 1], b[b.len() - 1]);
        let k = (s - p.0) / (q.0 - p.0);
        ((p.1 + (q.1 - p.1) * k) / full.1, (p.2 + (q.2 - p.2) * k) / full.2)
    };
    for i in 3..=10 {
        let s = i as f32 / 10.0;
        // (a bench hardly sags)
        let u = rpm_target(s, 1.0) / RPM_FULL;
        let (thrust, amps) = (u * u, u.powi(3));
        let (a, b) = (at(&MEPS, s), at(&FIVE33, s));
        println!("stick {s:.1}: thrust {thrust:.3} ({:.3} {:.3}) A {amps:.3} ({:.3} {:.3})", a.0, b.0, a.1, b.1);
        assert!(thrust > a.0.min(b.0) - 0.05 && thrust < a.0.max(b.0) + 0.05, "{s}: {thrust}, {a:?} {b:?}");
        assert!(amps > a.1.min(b.1) - 0.05 && amps < a.1.max(b.1) + 0.05, "{s}: {amps}, {a:?} {b:?}");
    }
}

/// The 5" everybody starts with, against real ones of its size.
#[test]
fn the_five_inch_is_a_real_one() {
    let full = held(5, 1.0, 1.0, 240.0);
    let half = held(5, 0.5, 1.0, 240.0);
    assert!((0.40..0.47).contains(&(half.0 / full.0)), "half stick {half:?}, full {full:?}");
    assert!((95.0..120.0).contains(&full.1) && (2.0..3.0).contains(&(25.2 - full.2)), "{full:?}");
    let hover = hover_stick(&DRONE_SPECS[5], 25.0);
    assert!((0.28..0.34).contains(&hover), "{hover}");
    let h = held(5, hover, 1.0, 240.0);
    assert!((h.0 - 1.0).abs() < 0.03 && (5.0..9.0).contains(&h.1), "{h:?}");
    // a pack that is three quarters empty still pulls well
    let tired = held(5, 1.0, 0.25, 240.0).0 / full.0;
    assert!((0.75..0.88).contains(&tired), "{tired}");
}

/// With the battery switched off in the options every size has the power it
/// always had that way, and the autopilots' trim still fits.
#[test]
fn without_a_battery_the_power_stays() {
    let (t, hz) = (flat(), 240.0);
    for c in QUADS {
        let spec = DRONE_SPECS[c];
        let up = |thr: f32| {
            let mut d = Drone::new();
            (d.class, d.on_pad, d.steady, d.rpm) = (c, false, true, rpm_target(thr, 1.0));
            (0..240).fold(0.0, |_, _| {
                (d.vel, d.pos, d.rot) = (Vec3::ZERO, Vec3::new(300.0, 100.0, 300.0), Quat::IDENTITY);
                d.update(1.0 / hz, 0.0, 0.0, 0.0, thr, 0.0, [1.0; 3], &mut [], &t, true, spec);
                assert_eq!(d.pack_v, 25.2);
                d.vel.y * hz + G
            })
        };
        let full = spec.max_thrust / spec.mass * (25.2f32 / 22.2).powi(2);
        assert!((up(1.0) / full - 1.0).abs() < 0.02, "class {c}: {} {full}", up(1.0));
        let trim = (IDLE + (1.0 - IDLE) * HOVER_TRM).powi(2) * full * (AUTO_V / 25.2).powi(2);
        let mut d = Drone::new();
        (d.class, d.steady) = (c, true);
        assert!((up(autopilot_stick(&d, HOVER_TRM)) / trim - 1.0).abs() < 0.03, "class {c}");
    }
}

/// A small pack with thin leads gives in more, a big one less, and a bigger
/// pack on the same quad less as well.
#[test]
fn small_packs_sag_more() {
    let sag = |c: usize| 25.2 - held(c, 1.0, 1.0, 240.0).2;
    assert!(sag(0) > 1.4 * sag(5) && sag(5) > 1.4 * sag(17) && sag(17) > 1.4 * sag(19), "{:?}", QUADS.map(sag));
    let mut b = DroneBuild::default();
    let small = ohms(&effective_drone_spec(DRONE_SPECS[5], b));
    b.batt_spec = 3;
    assert!((small / ohms(&effective_drone_spec(DRONE_SPECS[5], b)) - 2.0).abs() < 0.01);
}

#[test]
fn a_cell_rests_level_and_falls_at_the_end() {
    assert!((rest_v(1.0) - 25.2).abs() < 1e-4 && rest_v(2.0) == rest_v(1.0) && rest_v(-1.0) == rest_v(0.0));
    let c = |s: f32| rest_v(s) / 6.0;
    assert!((3.80..3.85).contains(&c(0.5)) && (3.7..3.8).contains(&c(0.2)) && c(0.0) < 3.4);
    assert!(c(0.6) - c(0.2) < 0.2 && c(0.1) - c(0.0) > 0.3);
    assert!((0..100).all(|i| c(i as f32 / 100.0) < c((i + 1) as f32 / 100.0)));
}

/// Every quad hovers where `hover_stick` says, fresh or tired.
#[test]
fn every_quad_hovers_within_the_stick() {
    for c in QUADS {
        for soc in [1.0, 0.5, 0.25] {
            let (_, _, v) = held(c, hover_stick(&DRONE_SPECS[c], rest_v(soc)), soc, 240.0);
            let h = hover_stick(&DRONE_SPECS[c], v);
            let up = held(c, h, soc, 240.0).0;
            assert!((up - 1.0).abs() < 0.03 && (0.22..0.60).contains(&h), "class {c} at {soc}: {h}, {up}");
        }
    }
}

/// `cargo test --release power_table -- --ignored --nocapture`: docs/DRONES.md
#[test]
#[ignore = "table"]
fn power_table() {
    for i in 0..=20 {
        let s = i as f32 / 20.0;
        let (up, a, v) = held(5, s, 1.0, 240.0);
        println!("N {s:.2} {:.4} {a:.1} {v:.2}", up / held(5, 1.0, 1.0, 240.0).0);
    }
    for c in QUADS {
        let (full, a, v) = held(c, 1.0, 1.0, 240.0);
        let tired = held(c, 1.0, 0.25, 240.0).0 / full;
        println!("Q {c} {:24} hover {:.0} % full {full:.2} g {a:.0} A sag {:.1} V, at 25 % left {:.0} %", DRONE_SPECS[c].name, 100.0 * hover_stick(&DRONE_SPECS[c], 25.0), 25.2 - v, tired * 100.0);
    }
}
