//! Kamikaze: vehicles that flee. The server tells how far each is off its
//! round, see server/src/room/flee.rs; on an older server every game works it
//! out by itself from the aircraft it sees.
use super::*;
pub use crate::local::room::flee::{Flight, Round};
use crate::net::{proto::*, NetClient};

/// Aircraft that a driver would run from.
pub fn threats(mp: &NetClient, d: &Drone) -> Vec<Vec3> {
    let bad = |f: u8| f & (F_CRASHED | F_MENU) == 0 && f & F_ARMED != 0;
    let peers = mp.peers.values().filter_map(|p| p.now).filter(|n| bad(n.flags)).map(|n| n.pos);
    peers.chain((d.armed && !d.on_pad && d.crash_t <= 0.0).then_some(d.pos)).collect()
}

/// For the server's table and rules.
pub fn round_of(t: &KamiTarget) -> Round {
    Round { kind: t.kind as u8, center: [t.center.x, t.center.z], r: [t.rx, t.rz], speed: t.speed, phase: t.phase, dir: t.dir }
}

/// Without a server that knows them.
pub fn step(targets: &mut [KamiTarget], threats: &[Vec3], now: f32, dt: f32) {
    for t in targets.iter_mut().filter(|t| t.kind != TargetKind::Sentry) {
        if !t.alive {
            t.flight = Flight::default();
            continue;
        }
        let r = round_of(t);
        // along its round, whichever way it is turned right now
        let yaw = t.yaw - t.flight.turn * std::f32::consts::PI;
        let near = threats.iter().map(|p| *p - t.pos).min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
        t.flight.step(&r, near.map(Into::into), [t.pos.x - t.center.x, t.pos.z - t.center.z], [yaw.sin(), yaw.cos()], now, dt);
    }
}

/// What the server told, `ago` seconds old: they go on like that, and a new
/// message doesn't make them jump.
pub fn follow(targets: &mut [KamiTarget], told: &[(u8, Flight)], ago: f32, dt: f32) {
    for (i, t) in targets.iter_mut().enumerate() {
        let f = told.iter().find(|f| f.0 as usize == i).map_or(Flight::default(), |f| f.1);
        let want = f.ahead + f.boost * ago.min(0.4);
        let lap = round_of(t).radius() * std::f32::consts::TAU;
        let near = (10.0 * dt).min(1.0);
        let is = &mut t.flight;
        // (the shorter way round)
        let mut off = want - is.ahead - is.boost * dt;
        off -= lap * (off / lap).round();
        // no long way there for one that was blown up or is new here
        let ahead = if off.abs() > 25.0 || !t.alive { want } else { is.ahead + is.boost * dt + off * near };
        (is.ahead, is.boost) = (ahead - lap * (ahead / lap).round(), f.boost);
        is.side += (f.side - is.side) * near;
        is.turn += (f.turn - is.turn) * near;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local::maps;

    fn town() -> (Terrain, Vec<KamiTarget>) {
        set_active_map_bounds(-400.0, -400.0, 800.0, 800.0);
        let terr = Terrain { h: vec![0.0; 11 * 11] };
        let l = spawn_kamikaze_targets(Vec3::ZERO, &terr, 5);
        (terr, l)
    }

    /// seconds until a drone that follows at `v` m/s from `off` has caught it
    fn chase(i: usize, off: f32, v: f32, flee: bool) -> f32 {
        let (terr, mut l) = town();
        let way = vec3(l[i].yaw.sin(), 0.0, l[i].yaw.cos());
        let mut p = l[i].pos + way * off + Vec3::Y * 4.0;
        let dt = 1.0 / 60.0;
        for n in 0..60 * 20 {
            if flee {
                step(&mut l, &[p], n as f32 * dt, dt);
            }
            step_kamikaze_targets(&mut l, &terr, dt);
            p += (l[i].pos - p).normalize_or_zero() * v * dt;
            if p.distance(l[i].pos) < 2.0 {
                return n as f32 * dt;
            }
        }
        20.0
    }

    #[test]
    fn a_vehicle_that_flees_is_harder_to_catch() {
        let mut sum = [0.0; 2];
        for i in (0..12).chain(18..24) {
            for off in [-45.0, -25.0, 40.0] {
                let t = [false, true].map(|flee| chase(i, off, 32.0, flee));
                sum = [sum[0] + t[0], sum[1] + t[1]];
            }
            // but none outruns a fast aircraft for ever
            assert!(chase(i, -45.0, 60.0, true) < 12.0, "target {i}");
        }
        assert!(sum[1] > 1.4 * sum[0], "{sum:?}");
    }

    #[test]
    fn it_turns_round_for_one_from_ahead_and_returns_to_its_round() {
        let (terr, mut l) = town();
        let t0 = l[0].clone();
        let p = t0.pos + vec3(t0.yaw.sin(), 0.0, t0.yaw.cos()) * 35.0;
        let dt = 1.0 / 60.0;
        for n in 0..130 {
            step(&mut l, &[p], n as f32 * dt, dt);
            step_kamikaze_targets(&mut l, &terr, dt);
        }
        assert!(l[0].flight.boost < -l[0].speed && l[0].flight.turn > 0.5, "{:?}", l[0].flight);
        for n in 0..60 * 60 {
            step(&mut l, &[], n as f32 * dt, dt);
            step_kamikaze_targets(&mut l, &terr, dt);
        }
        let f = l[0].flight;
        assert!(f.ahead.abs() < 0.5 && f.side == 0.0 && f.turn == 0.0, "{f:?}");
    }

    #[test]
    fn nobody_near_changes_nothing() {
        let (terr, mut a) = town();
        let mut b = a.clone();
        for n in 0..300 {
            step(&mut a, &[vec3(0.0, 300.0, 0.0)], n as f32 / 60.0, 1.0 / 60.0);
            step_kamikaze_targets(&mut a, &terr, 1.0 / 60.0);
            step_kamikaze_targets(&mut b, &terr, 1.0 / 60.0);
        }
        assert!(a.iter().zip(&b).all(|(a, b)| a.pos == b.pos && a.yaw == b.yaw));
    }

    /// Two games, one of which comes later, with lines of 20 and 140 ms: a
    /// vehicle that flees is in the same place in both.
    #[test]
    fn two_games_show_a_fleeing_vehicle_in_one_place() {
        let map = "OldForge";
        let (_, rounds) = maps::rounds(map).unwrap();
        let (terr, mut first) = town();
        for (t, r) in first.iter_mut().zip(rounds) {
            (t.center, t.rx, t.rz, t.speed, t.phase, t.dir) = (vec3(r.center[0], 0.0, r.center[1]), r.r[0], r.r[1], r.speed, r.phase, r.dir);
        }
        let mut a = NetClient::solo_kamikaze(map);
        let mut b = a.beside("B");
        a.server_here().lag(20.0);
        b.server_here().lag(140.0);
        let (mut la, mut lb) = (first.clone(), first.clone());
        let dt = 1.0 / 60.0;
        let mut d = Drone::new();
        let (mut off, mut n, mut worst, mut fled) = (0.0, 0, 0.0f32, 0.0f32);
        for i in 0..60 * 90 {
            a.poll(dt);
            b.poll(dt);
            if i == 60 {
                a.loaded(map, &la);
            }
            if i == 60 * 30 {
                b.loaded(map, &lb);
            }
            let t = i as f32 * dt;
            let c = first[0].center;
            let at = c + vec3((t * 0.35).cos() * 55.0, 9.0, (t * 0.5).sin() * 70.0);
            (d.vel, d.pos, d.on_pad, d.armed) = ((at - d.pos) / dt, at, false, true);
            a.send_state(&d, 0, 0, [0.0; 3]);
            b.send_state(&Drone { pos: c + vec3(40.0, 15.0, 0.0), on_pad: false, armed: true, ..Drone::new() }, 0, 0, [0.0; 3]);
            a.sync_targets(&mut la, &terr, &d, dt);
            b.sync_targets(&mut lb, &terr, &d, dt);
            if i < 60 * 31 {
                continue;
            }
            for (x, y) in la.iter().zip(&lb).filter(|p| p.0.flight != Flight::default()) {
                let d = x.pos.distance(y.pos);
                (off, n, worst) = (off + d, n + 1, worst.max(d));
                fled = fled.max(x.flight.ahead.abs());
            }
        }
        println!("fleeing: {:.2} m apart, at worst {worst:.1} m; {fled:.0} m from their rounds", off / n as f32);
        assert!(off / (n as f32) < 3.5 && fled > 20.0);
    }
}
