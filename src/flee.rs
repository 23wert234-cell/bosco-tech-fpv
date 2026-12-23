//! Kamikaze: vehicles that notice an aircraft try to get away from it. Their
//! round is a function of the server's clock; this only moves them ahead of or
//! behind their place on it, and to the side, and lets them return later.
use super::*;
use crate::net::{proto::*, NetClient};

/// metres from which a driver looks up
const SEES: f32 = 75.0;
/// ... and turns round for one that comes from ahead
const TURNS: f32 = 48.0;
const ACCEL: f32 = 24.0;
const BRAKE: f32 = 42.0;
const REACTION: f32 = 0.35;
/// goes on after the aircraft is out of sight
const FEAR: f32 = 1.6;
const MAX_SIDE: f32 = 9.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Flight {
    /// metres ahead of its place on the round, and how fast that changes
    ahead: f32,
    boost: f32,
    /// metres out of its lane
    side: f32,
    /// 0 forwards, 1 turned round
    turn: f32,
    alarm: f32,
    fear: f32,
    back: bool,
}

/// How much faster it can go than on its round.
fn spurt(kind: TargetKind) -> f32 {
    match kind {
        TargetKind::Moto => 0.35,
        TargetKind::Car | TargetKind::Suv => 0.5,
        _ => 0.4,
    }
}

impl Flight {
    /// Phase and radius on the round, and the extra turn of its nose.
    pub fn place(&self, r: f32) -> (f32, f32, f32) {
        (self.ahead / r, self.side, self.turn * std::f32::consts::PI)
    }
}

/// Aircraft that a driver would run from.
pub fn threats(mp: &NetClient, d: &Drone) -> Vec<Vec3> {
    let bad = |f: u8| f & (F_CRASHED | F_MENU) == 0 && f & F_ARMED != 0;
    let peers = mp.peers.values().filter_map(|p| p.now).filter(|n| bad(n.flags)).map(|n| n.pos);
    peers.chain((d.armed && !d.on_pad && d.crash_t <= 0.0).then_some(d.pos)).collect()
}

pub fn step(targets: &mut [KamiTarget], threats: &[Vec3], now: f32, dt: f32) {
    for t in targets.iter_mut().filter(|t| t.kind != TargetKind::Sentry) {
        if !t.alive {
            t.flight = Flight::default();
            continue;
        }
        let f = &mut t.flight;
        // along its round, whichever way it is turned right now
        let yaw = t.yaw - f.turn * std::f32::consts::PI;
        let way = vec3(yaw.sin(), 0.0, yaw.cos());
        let near = threats.iter().map(|p| (p.distance(t.pos), *p)).filter(|p| p.0 < SEES).min_by(|a, b| a.0.total_cmp(&b.0));
        let mut side = 0.0;
        if let Some((dist, at)) = near {
            f.alarm += dt;
            if f.alarm > REACTION {
                f.fear = FEAR;
                let to = at - t.pos;
                // makes up its mind once, not again with every metre
                if f.back == (to.dot(way) < -6.0) {
                    f.back = to.dot(way) > 6.0 && dist < TURNS;
                }
                // out of the aircraft's line, in curves
                let out = vec3(t.pos.x - t.center.x, 0.0, t.pos.z - t.center.z).normalize_or(Vec3::X);
                let away = if to.dot(out) > 0.0 { -1.0 } else { 1.0 };
                side = away * 4.0 + 5.0 * (now * 2.4 + t.rx).sin();
            }
        } else {
            f.alarm = 0.0;
        }
        f.fear = (f.fear - dt).max(0.0);
        let scared = f.fear > 0.0;
        if !scared {
            f.back = false;
        }
        let k = spurt(t.kind);
        let want = match (scared, f.back) {
            (true, false) => t.speed * k,
            (true, true) => -t.speed * (1.6 + k),
            // back to its place on the round
            _ => (-f.ahead * 0.25).clamp(-0.35 * t.speed, 0.35 * t.speed),
        };
        f.boost += (want - f.boost).clamp(-BRAKE * dt, ACCEL * dt);
        let r = ((t.rx + t.rz) * 0.5).max(8.0);
        f.ahead += f.boost * dt;
        // half way round, the shorter way back is on
        let lap = r * std::f32::consts::TAU;
        f.ahead -= lap * (f.ahead / lap).round();
        f.side += (side.clamp(-MAX_SIDE, MAX_SIDE) - f.side).clamp(-8.0 * dt, 8.0 * dt);
        let turned = if t.speed + f.boost < 0.0 { 1.0 } else { 0.0 };
        f.turn += (turned - f.turn).clamp(-3.0 * dt, 3.0 * dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
