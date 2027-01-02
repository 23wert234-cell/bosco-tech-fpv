//! Kamikaze: the targets and their rounds. Vehicles that notice an aircraft
//! try to get away from it. A round is a function of the server's clock; this
//! only moves them ahead of or behind their place on it, and to the side, and
//! lets them return later.
//!
//! The server works it out and tells everybody, so a vehicle is in the same
//! place on every screen, and it knows what a blast can have reached. A game on
//! an older server does it by itself.
use super::*;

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
/// kept away from the edge of the map
const MARGIN: f32 = 14.0;
pub const TELL_MS: i32 = 100;
/// a blast reaches this far, m; `KAMIKAZE_BLAST_R` of the game and the half of
/// a bus
const REACH: f32 = 13.0 + 5.2;
/// what a line may hide
const SLACK: f32 = 15.0;
/// games that work out the flight by themselves may have a vehicle this far off
const SLACK_OLD: f32 = 160.0;

/// kinds in the order of `TargetKind` of the game
pub const SUV: u8 = 1;
pub const SENTRY: u8 = 5;
pub const MOTO: u8 = 6;

/// A target and its round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    pub kind: u8,
    pub center: [f32; 2],
    pub r: [f32; 2],
    pub speed: f32,
    /// at the start of the map, rad
    pub phase: f32,
    /// 1 or -1
    pub dir: f32,
}

/// x and z of the corner of a map and its size, and its targets.
pub type Rounds = ([f32; 4], &'static [Round]);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flight {
    /// metres ahead of its place on the round, and how fast that changes
    pub ahead: f32,
    pub boost: f32,
    /// metres out of its lane
    pub side: f32,
    /// 0 forwards, 1 turned round
    pub turn: f32,
    alarm: f32,
    fear: f32,
    back: bool,
}

/// How much faster it can go than on its round.
fn spurt(kind: u8) -> f32 {
    match kind {
        MOTO => 0.35,
        0 | SUV => 0.5,
        _ => 0.4,
    }
}

impl Flight {
    /// Angle and radius on the round, and the extra turn of its nose.
    pub fn place(&self, r: f32) -> (f32, f32, f32) {
        (self.ahead / r, self.side, self.turn * std::f32::consts::PI)
    }

    /// As it is told: dm, cm/s, dm, 255ths.
    pub fn pack(&self) -> (i16, i16, i8, u8) {
        ((self.ahead * 10.0) as i16, (self.boost * 100.0) as i16, (self.side * 10.0) as i8, (self.turn * 255.0) as u8)
    }

    /// And back, for the game.
    #[allow(dead_code)]
    pub fn told((ahead, boost, side, turn): (i16, i16, i8, u8)) -> Flight {
        Flight { ahead: ahead as f32 / 10.0, boost: boost as f32 / 100.0, side: side as f32 / 10.0, turn: turn as f32 / 255.0, ..Flight::default() }
    }

    /// One step of `dt`. `to`: the way to the nearest aircraft, None without
    /// one; `way`: along the round.
    pub fn step(&mut self, t: &Round, to: Option<[f32; 3]>, out: [f32; 2], way: [f32; 2], now: f32, dt: f32) {
        let f = self;
        let mut side = 0.0;
        if let Some(to) = to.filter(|d| solid::dot(*d, *d) < SEES * SEES) {
            f.alarm += dt;
            if f.alarm > REACTION {
                f.fear = FEAR;
                let along = to[0] * way[0] + to[2] * way[1];
                // makes up its mind once, not again with every metre
                if f.back == (along < -6.0) {
                    f.back = along > 6.0 && solid::dot(to, to) < TURNS * TURNS;
                }
                // out of the aircraft's line, in curves
                let away = if to[0] * out[0] + to[2] * out[1] > 0.0 { -1.0 } else { 1.0 };
                side = away * 4.0 + 5.0 * (now * 2.4 + t.r[0]).sin();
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
        f.ahead += f.boost * dt;
        // half way round, the shorter way back is on
        let lap = t.radius() * std::f32::consts::TAU;
        f.ahead -= lap * (f.ahead / lap).round();
        f.side += (side.clamp(-MAX_SIDE, MAX_SIDE) - f.side).clamp(-8.0 * dt, 8.0 * dt);
        let turned = if t.speed + f.boost < 0.0 { 1.0 } else { 0.0 };
        f.turn += (turned - f.turn).clamp(-3.0 * dt, 3.0 * dt);
    }

    fn is_calm(&self) -> bool {
        self.ahead.abs() < 0.05 && self.side.abs() < 0.1 && self.turn == 0.0 && self.fear == 0.0
    }
}

impl Round {
    pub fn radius(&self) -> f32 {
        ((self.r[0] + self.r[1]) * 0.5).max(8.0)
    }

    /// Where it is on the map `ms` after that began, and which way is along.
    fn at(&self, f: &Flight, ms: i32, b: [f32; 4]) -> ([f32; 2], [f32; 2]) {
        let r = self.radius();
        let (ahead, side, _) = f.place(r);
        let turn = self.phase as f64 + (self.speed * self.dir / r) as f64 * ms as f64 / 1000.0;
        let (s, c) = ((turn.rem_euclid(std::f64::consts::TAU)) as f32 + ahead * self.dir).sin_cos();
        let inside = |v: f32, o: f32, size: f32| v.clamp(o + MARGIN, (o + size - MARGIN).max(o + MARGIN));
        let at = [inside(self.center[0] + (self.r[0] + side) * c, b[0], b[2]), inside(self.center[1] + (self.r[1] + side) * s, b[1], b[3])];
        let way = [-self.r[0] * s * self.dir, self.r[1] * c * self.dir];
        let l = way[0].hypot(way[1]).max(1e-3);
        (at, way.map(|v| v / l))
    }
}

/// The targets of the map that is on.
#[derive(Default)]
pub struct Herd {
    source: Option<fn(&str) -> Option<Rounds>>,
    rounds: Option<Rounds>,
    flights: Vec<Flight>,
    at: u32,
    told: u32,
    /// the last message named some
    any: bool,
}

impl World {
    /// Where the targets of each map drive; without it the games decide alone.
    pub fn with_targets(mut self, source: fn(&str) -> Option<Rounds>) -> World {
        self.rooms[2].herd.source = Some(source);
        self.rooms[2].herd_reset();
        self
    }
}

impl Room {
    /// All on their rounds, on the map that is on now.
    pub(super) fn herd_reset(&mut self) {
        let h = &mut self.herd;
        h.rounds = h.source.and_then(|s| s(&self.vote.current));
        h.flights = vec![Flight::default(); h.rounds.map_or(0, |r| r.1.len())];
    }

    /// Aircraft fly about, vehicles run.
    pub(super) fn herd_tick(&mut self, now: u32) {
        let h = &mut self.herd;
        let Some((bounds, list)) = h.rounds else { return };
        let dt = since(now, h.at).clamp(0, 100) as f32 / 1000.0;
        h.at = now;
        let ms = since(now, self.since);
        let bad: Vec<[f32; 3]> = self
            .players
            .values()
            .filter_map(|p| p.state)
            .filter(|s| s.flags & (F_CRASHED | F_MENU | F_ON_PAD) == 0 && s.flags & F_ARMED != 0)
            .map(|s| [0, 1, 2].map(|i| s.pos[i] + s.vel[i] * since(now, s.t).clamp(0, 250) as f32 / 1000.0))
            .collect();
        for (i, (t, f)) in list.iter().zip(&mut h.flights).enumerate().filter(|t| t.1 .0.kind != SENTRY) {
            if self.target_dead.get(i).copied().flatten().is_some_and(|d| since(now, d) < kami::TARGET_RESPAWN_MS) {
                *f = Flight::default();
                continue;
            }
            let (at, way) = t.at(f, ms, bounds);
            // (how high it is nobody here knows: the ground is not always there)
            let ground = self.checks.solid(&self.vote.current).and_then(|s| s.ground(at[0], at[1]));
            let to = bad.iter().map(|p| [p[0] - at[0], ground.map_or(0.0, |g| p[1] - g), p[2] - at[1]]);
            let near = to.min_by(|a, b| solid::dot(*a, *a).total_cmp(&solid::dot(*b, *b)));
            let out = [at[0] - t.center[0], at[1] - t.center[1]];
            f.step(t, near, out, way, ms as f32 / 1000.0, dt);
        }
        if since(now, h.told) >= TELL_MS {
            h.told = now;
            let m = self.flights_msg(now);
            let any = !matches!(&m, S2C::Flights { list, .. } if list.is_empty());
            // once more when all are back
            if any || self.herd.any {
                self.all(&m);
            }
            self.herd.any = any;
        }
    }

    pub(super) fn flights_msg(&self, now: u32) -> S2C {
        let away = self.herd.flights.iter().enumerate().filter(|f| !f.1.is_calm());
        S2C::Flights { t: now, list: away.map(|(i, f)| (i as u8, f.pack())).collect() }
    }

    pub(super) fn knows_targets(&self) -> bool {
        self.herd.rounds.is_some()
    }

    /// Those of the targets in `mask` that a blast at `pos` can have reached.
    pub(super) fn in_reach(&self, id: u16, mask: u32, pos: [f32; 3], now: u32) -> u32 {
        let (Some((bounds, list)), Some(p)) = (self.herd.rounds, self.players.get(&id)) else { return mask };
        let new = p.caps & SEES_FLIGHTS != 0;
        let ms = since(now, self.since);
        let near = |i: &usize| {
            let Some(t) = list.get(*i) else { return false };
            let fixed = new || t.kind == SENTRY;
            // when the pilot saw it, or now
            let ago = (p.ping as i32).min(1000);
            let d = |ago: i32| {
                let f = &self.herd.flights[*i];
                let then = Flight { ahead: f.ahead - f.boost * ago as f32 / 1000.0, ..*f };
                let a = t.at(&then, ms - ago, bounds).0;
                (a[0] - pos[0]).hypot(a[1] - pos[2])
            };
            d(0).min(d(ago)) < REACH + if fixed { SLACK + 0.03 * ago as f32 } else { SLACK_OLD }
        };
        (0..TARGETS as usize).filter(|i| mask & 1 << i != 0).filter(near).fold(0, |m, i| m | 1 << i)
    }
}
