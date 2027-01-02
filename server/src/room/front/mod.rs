//! FRONT: two sides, one line between them, see docs/FRONT.md. Everything that
//! counts is decided here: supply, links, hits, marks and the line. A game
//! tells where its pilot is and when the drone blew up, nothing else.
pub mod field;
mod pilots;

use super::*;
use field::*;
use solid::V3;

pub const BLUE: u8 = 0;
pub const ORANGE: u8 = 1;

// drones
pub const RADIO: u8 = 0;
pub const FIBRE: u8 = 1;
pub const SCOUT: u8 = 2;
pub const INTERCEPTOR: u8 = 3;
pub const DRONES: [&str; 4] = ["RADIO", "FIBRE", "SCOUT", "INTERCEPTOR"];
/// what one takes out of the supply
pub const COST: [u8; 4] = [1, 2, 1, 1];

pub const ROUND_MS: u32 = 540_000;
const FRONT_COUNTDOWN_MS: u32 = 10_000;
const FRONT_RESULTS_MS: u32 = 12_000;
/// the line ends here, m from the middle
pub const END: f32 = 100.0;
/// less than this after the time is a draw
pub const DRAW: f32 = 3.0;
pub const SUPPLY: f32 = 30.0;
pub const SUPPLY_MAX: f32 = 40.0;
/// Drones that come without a truck, per s, for so many pilots on a side.
fn trickle(n: usize) -> f32 {
    0.05 + 0.01 * n as f32
}
/// ... and with one
pub fn truck_brings(n: usize) -> f32 {
    (2.0 + 0.5 * n as f32).clamp(4.0, 12.0).round()
}
/// m the line moves for each kind of `field`
pub const PUSH: [f32; KINDS] = [9.0, 7.0, 5.0, 8.0, 5.0, 0.0, 0.0];
/// ... and for a carrier that gets to the line
const ARRIVED: f32 = 5.0;
/// s until a new one is there
const BACK_S: [f32; KINDS] = [60.0, 55.0, 50.0, 45.0, 45.0, 40.0, 40.0];
/// m/s
const DRIVE: f32 = 7.0;
/// out of the blast: m from the side of a thing
pub const BLAST: f32 = 4.0;
/// drones in it, and in that of an INTERCEPTOR
const CATCH: f32 = 3.0;
pub const CATCH_WIDE: f32 = 7.0;
/// half width, height and half length of a net
pub const NET: [f32; 3] = [5.0, 3.6, 5.0];
/// open at the back from here on, and so deep
const SMOKE_MS: i32 = 7_000;
pub const MARK_MS: i32 = 20_000;
const MARK_R: f32 = 130.0;
/// cos of the angle a scout looks at something with
const MARK_LOOK: f32 = 0.94;
/// a scout knows a decoy from here
const KNOWN_R: f32 = 30.0;
/// radio link
pub const RANGE: f32 = 420.0;
const SCOUT_RANGE: f32 = 620.0;
pub const JAM_R: f32 = 75.0;
/// without a link for so long the drone is lost
pub const LOST_MS: i32 = 1_500;
pub const FIBRE_M: f32 = 600.0;
pub const CORNERS: u8 = 6;
/// guns
pub const GUN_R: f32 = 80.0;
pub const LOCK_MS: i32 = 1_500;
const GUN_MS: i32 = 250;
const GUN_HURT: f32 = 20.0;
/// id of the first thing as a shooter in SHOTS
pub const THING: u16 = 0xe000;
/// ms between two looks at links, guns and marks
const LOOK_MS: i32 = 200;
/// a new drone so soon after the last one
const NEXT_MS: i32 = 2_000;
const TOLD_MS: i32 = 1_000;

// why a drone is gone
pub const D_BLAST: u8 = 0;
pub const D_SHOT: u8 = 1;
pub const D_LINK: u8 = 2;
pub const D_FIBRE: u8 = 3;
pub const D_CRASH: u8 = 4;
pub const D_RAMMED: u8 = 5;
pub const D_HOME: u8 = 6;

// answers to LAUNCH
pub const GO: u8 = 0;
pub const GO_WAIT: u8 = 1;
pub const GO_EMPTY: u8 = 2;
/// this server has no such drone
pub const GO_NONE: u8 = 3;

// bits of a thing in THINGS
pub const T_ALIVE: u8 = 1;
pub const T_MARKED: u8 = 2;
pub const T_SMOKE: u8 = 4;
/// net or cage is open
pub const T_OPEN: u8 = 8;
/// a decoy, and the side it is told to knows it
pub const T_KNOWN: u8 = 16;
/// aims at somebody
pub const T_LOCK: u8 = 32;
/// behind the line: not replaced while it is there
pub const T_TAKEN: u8 = 64;

/// What becomes of the radio, 0 to 1.
pub fn link(dist: f32, clear: bool, jam: f32, scout: bool) -> f32 {
    let r = if scout { SCOUT_RANGE } else { RANGE };
    (1.0 - (dist / r).powi(2) - if clear { 0.0 } else { 0.3 } - 1.2 * jam).clamp(0.0, 1.0)
}

/// How much of a jammer there is at this distance.
pub fn jam(dist: f32) -> f32 {
    (1.0 - dist / JAM_R).max(0.0)
}

/// Seeds that are close to each other shall not give the same start.
fn mix(mut h: u64) -> u64 {
    h = (h ^ h >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ h >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^ h >> 31
}

#[derive(Clone, Debug)]
pub struct Thing {
    pub kind: u8,
    pub side: u8,
    pub home: V3,
    pub yaw: f32,
    pub at: V3,
    pub alive: bool,
    /// net or cage still holds
    pub shut: bool,
    gone: u32,
    /// vehicles: m along the way, and m/s
    pub s: f32,
    pub v: f32,
    way: usize,
    smoke: Option<u32>,
    smoked: bool,
    hides: Option<u32>,
    /// who marked it for the other side, and when
    mark: Option<(u16, u32)>,
    pub known: bool,
    /// guns: whom they aim at, since when
    lock: Option<(u16, u32)>,
    shot: u32,
}

/// A drone in the air or ready on the ground.
#[derive(Clone, Debug)]
pub struct Sortie {
    pub kind: u8,
    since: u32,
    /// left the starting place
    off: bool,
    from: V3,
    hp: f32,
    no_link: Option<u32>,
    pub link: f32,
    pub jam: f32,
    used: f32,
    corners: u8,
    /// where the fibre is caught, and the last place from which it was free
    anchor: V3,
    free: V3,
    last: V3,
    looks: Option<(usize, u32)>,
}

/// A pilot of the FRONT.
#[derive(Default)]
pub struct Soldier {
    pub side: u8,
    pub sortie: Option<Sortie>,
    /// asked for and not there yet
    wants: Option<u8>,
    gone: Option<u32>,
    pub points: f32,
    pub kills: u16,
    pub brain: Option<pilots::Brain>,
    joined: u32,
}

#[derive(Default)]
pub struct Front {
    pub field: Option<Field>,
    /// the map was looked at and has no room
    pub none: bool,
    pub things: Vec<Thing>,
    /// of BLUE's favour, m
    pub line: f32,
    pub supply: [f32; 2],
    pub pushed: [f32; 2],
    pub won: u8,
    at: u32,
    looked: u32,
    told: u32,
    told_all: u32,
    told_front: Option<S2C>,
    was: Vec<[(u8, i16); 2]>,
    /// with scouts, interceptors and guns; without them LAYOUT has no gun, by
    /// which a game knows
    pub more: bool,
    pub fill: usize,
    pub level: u8,
    rng: u64,
    pub(super) made: u16,
    /// things destroyed by each side, for tests and the log
    pub broken: [[u32; KINDS]; 2],
}

impl Front {
    fn f(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / 16_777_216.0
    }

    /// Of a side, towards the enemy.
    fn line_of(&self, side: u8) -> f32 {
        if side == BLUE { self.line } else { -self.line }
    }

    /// m in front of its own half a thing stands, < 0 behind the middle
    fn depth(&self, t: &Thing) -> f32 {
        let u = self.field.as_ref().map_or(0.0, |f| f.from_map(t.at[0], t.at[2])[0]);
        if t.side == BLUE { u } else { -u }
    }

    fn push(&mut self, side: u8, m: f32) {
        self.pushed[side as usize] += m;
        self.line = (self.line + if side == BLUE { m } else { -m }).clamp(-END, END);
    }

    fn begin(&mut self, now: u32) {
        (self.line, self.supply, self.pushed, self.won) = (0.0, [SUPPLY; 2], [0.0; 2], 0);
        self.broken = Default::default();
        self.things.clear();
        self.was.clear();
        let Some(f) = &self.field else { return };
        let mut n = [[0usize; KINDS]; 2];
        for s in &f.spots {
            let k = &mut n[s.side as usize][s.kind as usize];
            let way = Field::way_of(s.side, *k, s.kind);
            let mut t = Thing {
                kind: s.kind, side: s.side, home: s.at, yaw: s.yaw, at: s.at, alive: true, shut: matches!(s.kind, POST | CARRIER | DECOY_CARRIER),
                gone: now, s: 0.0, v: 0.0, way, smoke: None, smoked: false, hides: None, mark: None, known: false, lock: None, shot: now,
            };
            if drives(s.kind) {
                // the second one comes later; carriers go in a convoy
                t.s = 0.0;
                if *k > 0 && s.kind == TRUCK {
                    (t.alive, t.gone) = (false, now.wrapping_sub(25_000));
                }
                (t.at, t.yaw) = f.ways[way].at(t.s);
            }
            *k += 1;
            self.things.push(t);
        }
    }

    /// Distance from `p` to the sides of a thing, 0 inside.
    fn off(t: &Thing, p: V3) -> f32 {
        let q = local(t, p);
        let s = SIZE[t.kind as usize];
        let d = [(q[0].abs() - s[0]).max(0.0), (q[1] - s[1]).max(-q[1]).max(0.0), (q[2].abs() - s[2]).max(0.0)];
        solid::dot(d, d).sqrt()
    }

    /// Is this inside of a net, and which one?
    fn under_net(t: &Thing, p: V3) -> bool {
        let q = local(t, p);
        t.kind == POST && t.alive && t.shut && q[0].abs() < NET[0] && q[1] < NET[1] && q[1] > -1.0 && q[2].abs() < NET[2]
    }
}

/// From a thing: right, up, back.
pub fn local(t: &Thing, p: V3) -> V3 {
    let (s, c) = t.yaw.sin_cos();
    let d = [p[0] - t.at[0], p[1] - t.at[1], p[2] - t.at[2]];
    [c * d[0] - s * d[2], d[1], s * d[0] + c * d[2]]
}

/// And back to the map.
pub fn outer(t: &Thing, q: V3) -> V3 {
    let (s, c) = t.yaw.sin_cos();
    [t.at[0] + c * q[0] + s * q[2], t.at[1] + q[1], t.at[2] - s * q[0] + c * q[2]]
}

impl World {
    /// Bots fill both sides of the FRONT up to so many pilots together.
    #[allow(dead_code)]
    pub fn with_front_bots(mut self, fill: usize, level: u8) -> World {
        let f = &mut self.rooms[FRONT as usize].front;
        (f.fill, f.level) = (fill.min(24), level.min(MIXED));
        self
    }

    /// Scouts, interceptors and guns are for a later release.
    #[allow(dead_code)]
    pub fn with_front_more(mut self) -> World {
        self.rooms[FRONT as usize].front.more = true;
        self
    }

    /// For SOLO: the ground of the map, which the game has itself.
    #[allow(dead_code)]
    pub fn put_land(&mut self, map: &str, land: Solid) {
        let r = &mut self.rooms[FRONT as usize];
        if r.vote.current == map {
            r.checks.put(map.to_string(), land);
        }
    }
}

impl Room {
    fn front_solid(&self) -> Option<&Solid> {
        self.checks.solid(&self.vote.current)
    }

    /// Another map, or the first pilot.
    pub(super) fn front_reset(&mut self, now: u32) {
        let f = &mut self.front;
        (f.field, f.none, f.told_front) = (None, false, None);
        f.things.clear();
        (f.at, f.looked, f.told, f.told_all) = (now, now, now, now);
        f.rng = mix(self.vote.current.bytes().fold(now as u64 | 1, |h, b| h.wrapping_mul(1_099_511_628_211) ^ b as u64)) | 1;
        for p in self.players.values_mut() {
            (p.front.sortie, p.front.wants, p.front.gone) = (None, None, None);
            (p.front.points, p.front.kills) = (0.0, 0);
        }
    }

    /// On the smaller side; people are shared out first.
    pub(super) fn front_join(&mut self, id: u16, now: u32) {
        let person = self.players[&id].bot.is_none();
        let n = |s: u8, all: bool| self.players.iter().filter(|(i, p)| **i != id && p.front.side == s && (all || p.bot.is_none() == person)).count();
        let side = [BLUE, ORANGE].into_iter().min_by_key(|&s| (n(s, false), n(s, true), s ^ (self.round & 1))).unwrap_or(BLUE);
        let p = self.players.get_mut(&id).unwrap();
        p.front = Soldier { side, joined: now, points: p.front.points, kills: p.front.kills, ..Soldier::default() };
        let out = p.out.clone();
        if let Some(m) = self.layout_msg() {
            out.send(&m);
            out.send(&self.things_msg(side, None, now));
        }
        if let Some(m) = &self.front.told_front {
            out.send(m);
        }
        if let Some(m) = self.front_bots_msg() {
            self.all(&m);
        }
        self.all(&self.front_scores());
    }

    fn front_bots_msg(&self) -> Option<S2C> {
        (self.front.fill > 0).then(|| self.bots_msg())
    }

    pub(super) fn front_scores(&self) -> S2C {
        let mut v: Vec<proto::Tally> = self
            .players
            .iter()
            .map(|(&id, p)| proto::Tally {
                id,
                side: p.front.side,
                score: p.front.points as u32,
                best: p.front.kills as u32,
                value: p.front.sortie.as_ref().map_or(0, |s| s.kind as u16 + 1),
            })
            .collect();
        v.sort_by_key(|t| (u32::MAX - t.score, u32::MAX - t.best, t.id));
        S2C::Scores(v)
    }

    fn layout_msg(&self) -> Option<S2C> {
        let f = self.front.field.as_ref()?;
        let dm = |p: &V3| [((p[0] - f.mid[0]) * 10.0) as i16, ((p[2] - f.mid[1]) * 10.0) as i16];
        Some(S2C::Layout(Layout {
            epoch: self.epoch,
            mid: f.mid,
            yaw: f.yaw,
            things: f.spots.iter().map(|s| (s.kind, s.side, dm(&s.at), (s.yaw.rem_euclid(std::f32::consts::TAU) * 10_000.0) as u16)).collect(),
            ways: f.ways.iter().map(|w| (w.pts.iter().map(dm).collect(), w.cover.iter().map(|c| (c * 10.0) as u16).collect())).collect(),
            starts: [0, 1].map(|s| f.starts[s].iter().map(dm).collect()),
        }))
    }

    fn bits(t: &Thing, to: u8, now: u32, taken: bool) -> u8 {
        let marked = t.side != to && t.mark.is_some_and(|m| since(now, m.1) < MARK_MS);
        let on = |b: bool, v: u8| if b { v } else { 0 };
        on(t.alive, T_ALIVE) | on(marked, T_MARKED) | on(t.smoke.is_some_and(|s| since(now, s) < SMOKE_MS), T_SMOKE) | on(!t.shut, T_OPEN)
            | on(t.known || t.side == to, T_KNOWN) | on(t.lock.is_some(), T_LOCK) | on(taken, T_TAKEN)
    }

    /// Behind the enemy's line: it stays gone.
    fn is_taken(&self, t: &Thing) -> bool {
        !drives(t.kind) && self.front.depth(&Thing { at: t.home, ..t.clone() }) > self.front.line_of(t.side) + 1.0
    }

    /// Those that changed, or all of them.
    fn things_msg(&self, to: u8, only: Option<&[bool]>, now: u32) -> S2C {
        let list = self.front.things.iter().enumerate().filter(|(i, _)| only.is_none_or(|o| o[*i]));
        let list = list.map(|(i, t)| (i as u8, Self::bits(t, to, now, self.is_taken(t)), (t.s * 10.0) as u16, (t.v * 10.0) as i8, t.lock.map_or(0, |l| l.0))).collect();
        S2C::Things { t: now, list }
    }

    fn to_side(&self, side: u8, m: &S2C) {
        let m: Msg = m.encode().into();
        for p in self.players.values().filter(|p| p.front.side == side) {
            p.out.push(DATA, m.clone());
        }
    }

    /// A pilot is at the starting place and wants a drone.
    pub(super) fn on_launch(&mut self, id: u16, kind: u8, now: u32) {
        let Some(p) = self.players.get_mut(&id).filter(|_| self.mode == FRONT && (kind as usize) < DRONES.len()) else { return };
        if !self.front.more && matches!(kind, SCOUT | INTERCEPTOR) {
            return p.out.send(&S2C::Go { id, kind, why: GO_NONE });
        }
        p.front.wants = Some(kind);
        self.equip_front(id, now);
    }

    fn equip_front(&mut self, id: u16, now: u32) {
        let phase = self.phase;
        let Some(p) = self.players.get_mut(&id) else { return };
        let Some(kind) = p.front.wants else { return };
        let side = p.front.side as usize;
        let why = if phase == P_RESULTS || phase == P_WAIT || p.front.gone.is_some_and(|g| since(now, g) < NEXT_MS - 300) {
            GO_WAIT
        } else {
            // another one than that on the ground: put back first
            if p.front.sortie.as_ref().is_some_and(|s| !s.off) {
                let old = p.front.sortie.take().unwrap();
                self.front.supply[side] += COST[old.kind as usize] as f32;
            }
            if p.front.sortie.is_some() {
                // still in the air, says its pose
                return;
            }
            if self.front.supply[side] >= COST[kind as usize] as f32 { GO } else { GO_EMPTY }
        };
        if why == GO {
            self.front.supply[side] -= COST[kind as usize] as f32;
            let at = p.state.map_or([0.0; 3], |s| s.pos);
            p.front.wants = None;
            p.front.sortie = Some(Sortie {
                kind, since: now, off: false, from: at, hp: 100.0, no_link: None, link: 1.0, jam: 0.0, used: 0.0, corners: 0, anchor: at, free: at, last: at, looks: None,
            });
            self.dirty = true;
            self.all(&S2C::Go { id, kind, why });
        } else {
            p.out.send(&S2C::Go { id, kind, why });
        }
    }

    /// The end of a drone.
    pub(super) fn front_down(&mut self, id: u16, by: u16, why: u8, now: u32) {
        let Some(p) = self.players.get_mut(&id) else { return };
        let Some(s) = p.front.sortie.take() else { return };
        p.front.gone = Some(now);
        (p.down, p.down_by) = (Some(now), (by != 0 && by < THING).then_some(by));
        if why == D_HOME {
            self.front.supply[p.front.side as usize] += COST[s.kind as usize] as f32;
            (p.down, p.front.gone) = (None, None);
        }
        for t in &mut self.front.things {
            if t.lock.is_some_and(|l| l.0 == id) {
                t.lock = None;
            }
        }
        self.dirty = true;
        self.all(&S2C::Down { id, by, why });
    }

    pub(super) fn front_state(&mut self, id: u16, s: &State, now: u32) {
        let phase = self.phase;
        let Some(p) = self.players.get_mut(&id) else { return };
        p.fight.keep(*s);
        let Some(o) = &mut p.front.sortie else { return };
        let moved = solid::dist(o.last, s.pos);
        let on_ground = s.flags & F_ON_PAD != 0;
        if !o.off {
            if on_ground || phase != P_RUNNING {
                (o.last, o.anchor, o.free, o.from) = (s.pos, s.pos, s.pos, s.pos);
                return;
            }
            o.off = true;
            o.since = now;
        } else if s.flags & F_CRASHED != 0 {
            // (an attack tells of its blast first)
            return self.front_down(id, 0, D_CRASH, now);
        } else if on_ground && since(now, o.since) > 1_000 {
            let why = if o.kind == SCOUT { D_HOME } else { D_CRASH };
            return self.front_down(id, 0, why, now);
        }
        o.last = s.pos;
        if o.kind == FIBRE {
            o.used += moved;
            if o.used > FIBRE_M {
                self.front_down(id, 0, D_FIBRE, now);
            }
        }
    }

    /// Is a pilot of the FRONT flying a drone it was given?
    fn flies_front(p: &Player) -> bool {
        p.front.sortie.as_ref().is_some_and(|s| s.off) && p.state.is_some_and(|s| s.flags & F_CRASHED == 0)
    }

    /// Where its picture of a vehicle was when it blew up.
    fn then(&self, t: &Thing, ago: f32) -> Thing {
        let mut t = t.clone();
        if let Some(f) = self.front.field.as_ref().filter(|_| drives(t.kind)) {
            (t.at, t.yaw) = f.ways[t.way].at(t.s - t.v * ago);
        }
        t
    }

    /// Did this drone come in through the open side?
    fn came_from_behind(p: &Player, t: &Thing) -> bool {
        let out = |s: &&State| {
            let q = local(t, s.pos);
            !(q[0].abs() < NET[0] && q[1] < NET[1] && q[2].abs() < NET[2])
        };
        p.fight.back().find(out).is_none_or(|s| local(t, s.pos)[2] > NET[2] - 1.5)
    }

    pub(super) fn front_blast(&mut self, id: u16, pos: V3, look: Look, now: u32) {
        let Some(p) = self.players.get_mut(&id) else { return };
        let near = p.state.is_some_and(|s| solid::dist(s.pos, pos) < 30.0);
        let armed = p.front.sortie.as_ref().is_some_and(|s| s.off && s.kind != SCOUT);
        if !near || !p.b_blast.take(now, 1.0, 3.0) {
            p.out.send(&S2C::Blasted { mask: 0, pilots: 0, why: B_NOT_THERE });
            return;
        }
        let dud = self.is_dud(id, pos, now) || !armed;
        let over = self.phase != P_RUNNING;
        let (p, old_id) = (&self.players[&id], legacy::old_id(id, &self.players[&id]));
        let (side, ping, kind) = (p.front.side, p.ping as u32, p.front.sortie.as_ref().map_or(RADIO, |s| s.kind));
        let m: Msg = S2C::Blast { id, old: false, pos, mask: 0, look }.encode().into();
        for (_, o) in self.players.iter().filter(|p| *p.0 != id) {
            o.out.push(DATA, m.clone());
        }
        let (mut hits, mut held) = (Vec::new(), Vec::new());
        if !dud && !over {
            let ago = (ping.min(600) + SHOWN) as f32 / 1000.0;
            for (i, t) in self.front.things.iter().enumerate().filter(|(_, t)| t.alive && t.side != side) {
                let th = self.then(t, ago);
                if Front::off(&th, pos).min(Front::off(t, pos)) > BLAST {
                    continue;
                }
                let stops = match t.kind {
                    POST if t.shut => !(Front::under_net(&th, pos) && Self::came_from_behind(p, &th)),
                    // not from behind: what is there can't be closed
                    CARRIER | DECOY_CARRIER if t.shut => {
                        let q = local(&th, pos);
                        q[2] < (q[0].hypot(q[2])) * 0.5
                    }
                    _ => false,
                };
                if stops { held.push(i) } else { hits.push(i) }
            }
        }
        for &i in &held {
            self.front.things[i].shut = false;
        }
        let mut mask = 0u32;
        for i in hits.iter().copied() {
            mask |= 1 << i;
            self.front_break(i, id, now);
        }
        let wide = if kind == INTERCEPTOR { CATCH_WIDE } else { CATCH };
        let others: Vec<u16> = self.players.iter().filter(|(_, o)| !dud && !over && o.front.side != side && Self::flies_front(o)).map(|o| *o.0).collect();
        let caught: Vec<u16> = others.into_iter().filter(|&v| self.is_near_then(v, id, pos, wide, now)).collect();
        for &v in &caught {
            self.front_down(v, id, D_RAMMED, now);
            self.front_points(id, 3.0, true);
        }
        let why = if dud { B_NOT_COUNTED } else if over { B_ROUND_OVER } else if !held.is_empty() && mask == 0 { B_HELD } else { B_COUNTED };
        self.players[&id].out.send(&S2C::Blasted { mask, pilots: caught.len() as u8, why });
        self.front_down(id, 0, D_BLAST, now);
        if self.blasts.len() == MAX_BLASTS {
            self.blasts.pop_front();
        }
        self.blast_seq += 1;
        self.blasts.push_back(Blast { seq: self.blast_seq, id, old_id, pos, look });
    }

    fn front_points(&mut self, id: u16, n: f32, kill: bool) {
        if let Some(p) = self.players.get_mut(&id) {
            p.front.points += n;
            p.front.kills += kill as u16;
            self.dirty = true;
        }
    }

    /// A thing is destroyed by somebody.
    fn front_break(&mut self, i: usize, by: u16, now: u32) {
        let t = &mut self.front.things[i];
        (t.alive, t.gone, t.lock, t.smoke, t.v) = (false, now, None, None, 0.0);
        let (kind, side, at, mark) = (t.kind, t.side, t.at, t.mark.take());
        t.known = false;
        self.front.broken[1 - side as usize][kind as usize] += 1;
        let m = PUSH[kind as usize];
        self.front.push(1 - side, m);
        self.front_points(by, m, m > 0.0);
        if let Some((scout, _)) = mark.filter(|k| since(now, k.1) < MARK_MS && k.0 != by) {
            self.front_points(scout, m * 0.5, false);
        }
        self.all(&S2C::Event { what: E_BROKEN, who: by, whom: i as u16, at, n: kind as u16 });
    }

    /// The line, for who won so far: 1 BLUE, 2 ORANGE, 3 nobody.
    fn front_winner(&self) -> u8 {
        let l = self.front.line;
        if l > DRAW { 1 } else if l < -DRAW { 2 } else { 3 }
    }

    pub(super) fn front_tick(&mut self, now: u32) {
        self.front_field(now);
        self.front_fill(now);
        match self.phase {
            P_WAIT => {
                let ready = self.players.values().any(|p| p.bot.is_none() && p.state.is_some());
                let all = self.players.values().filter(|p| p.bot.is_none()).all(|p| p.state.is_some());
                if self.front.field.is_some() && ready && (all || since(now, self.at) > WAIT_MS) {
                    self.round = self.round.wrapping_add(1);
                    self.front_begin(now);
                    self.set_phase(P_COUNTDOWN, now.wrapping_add(FRONT_COUNTDOWN_MS));
                }
            }
            P_COUNTDOWN => {
                if since(now, self.at) >= 0 {
                    self.set_phase(P_RUNNING, self.at);
                }
            }
            P_RUNNING => {
                let done = self.front.line.abs() >= END;
                if done || since(now, self.at) >= ROUND_MS as i32 {
                    self.front.won = self.front_winner();
                    self.tell_front(now, true);
                    self.all(&self.front_scores());
                    self.set_phase(P_RESULTS, now.wrapping_add(FRONT_RESULTS_MS));
                    // nobody flies on
                    for p in self.players.values_mut() {
                        (p.front.sortie, p.front.wants) = (None, None);
                    }
                }
            }
            _ => {
                if since(now, self.at) >= 0 {
                    self.vote.close();
                    self.change_map(now);
                    return;
                }
            }
        }
        let dt = since(now, self.front.at).clamp(0, 200) as f32 / 1000.0;
        self.front.at = now;
        if self.phase == P_RUNNING {
            let n = [0, 1].map(|s| self.players.values().filter(|p| p.front.side == s).count());
            for (s, n) in self.front.supply.iter_mut().zip(n) {
                *s = (*s + trickle(n) * dt).min(SUPPLY_MAX);
            }
            self.front_drive(now, dt);
        }
        if since(now, self.front.looked) >= LOOK_MS {
            self.front.looked = now;
            if self.phase == P_RUNNING {
                self.front_look(now);
            }
            for id in self.players.iter().filter(|p| p.1.front.wants.is_some()).map(|p| *p.0).collect::<Vec<_>>() {
                self.equip_front(id, now);
            }
        }
        if matches!(self.phase, P_COUNTDOWN | P_RUNNING) {
            self.front_bots_fly(now, dt);
        }
        if !self.shots.is_empty() {
            let m = S2C::Shots(std::mem::take(&mut self.shots).into_iter().take(255).collect());
            self.all(&m);
        }
        self.tell_front(now, false);
        if self.dirty && since(now, self.standings_at) >= 300 {
            (self.dirty, self.standings_at) = (false, now);
            self.all(&self.front_scores());
        }
    }

    /// Lays the field as soon as the ground is known.
    fn front_field(&mut self, now: u32) {
        if self.front.field.is_some() || self.front.none {
            return;
        }
        if self.front_solid().is_none() {
            return;
        }
        // no ground is as good from both ends: they are drawn anew each time
        let turned = self.front.f() < 0.5;
        let mut f = self.checks.field(turned).cloned();
        if let Some(f) = f.as_mut().filter(|_| !self.front.more) {
            f.spots.retain(|s| !matches!(s.kind, GUN | DECOY_GUN));
        }
        if f.is_none() {
            eprintln!("front: no room on {}", self.vote.current);
        }
        (self.front.none, self.front.field) = (f.is_none(), f);
        self.front.begin(now);
        if let Some(m) = self.layout_msg() {
            self.all(&m);
        }
    }

    fn front_begin(&mut self, now: u32) {
        self.front.begin(now);
        // even sides: who came last changes, bots first
        loop {
            let n = [0, 1].map(|s| self.players.values().filter(|p| p.front.side == s && p.bot.is_none()).count() as i32);
            if (n[0] - n[1]).abs() < 2 {
                break;
            }
            let from = (n[1] > n[0]) as u8;
            let last = self.players.iter().filter(|(_, p)| p.front.side == from && p.bot.is_none()).min_by_key(|(id, p)| (since(now, p.front.joined), **id)).map(|p| *p.0);
            let Some(p) = last.and_then(|id| self.players.get_mut(&id)) else { break };
            p.front.side = 1 - from;
        }
        for p in self.players.values_mut() {
            (p.front.sortie, p.front.gone) = (None, None);
            (p.front.points, p.front.kills) = (0.0, 0);
            p.front.brain = None;
        }
        self.dirty = true;
        for s in [BLUE, ORANGE] {
            self.to_side(s, &self.things_msg(s, None, now));
        }
    }

    /// Vehicles drive, hide and arrive; what is gone comes back.
    fn front_drive(&mut self, now: u32, dt: f32) {
        let foes: [Vec<V3>; 2] = [0, 1].map(|s| self.players.values().filter(|p| p.front.side != s && Self::flies_front(p)).filter_map(|p| p.state.map(|s| s.pos)).collect());
        let taken: Vec<bool> = self.front.things.iter().map(|t| self.is_taken(t)).collect();
        let (mut came, mut brought) = (Vec::new(), Vec::new());
        let fr = &mut self.front;
        let Some(field) = &fr.field else { return };
        let line = fr.line;
        // the one ahead in a convoy
        let ahead: Vec<Option<f32>> = (0..fr.things.len()).map(|i| {
            let t = &fr.things[i];
            fr.things.iter().filter(|o| t.alive && o.alive && drives(o.kind) && o.way == t.way && o.s > t.s).map(|o| o.s).min_by(f32::total_cmp)
        }).collect();
        for (i, t) in fr.things.iter_mut().enumerate() {
            if !t.alive {
                if since(now, t.gone) as f32 > BACK_S[t.kind as usize] * 1000.0 && !taken[i] {
                    (t.alive, t.shut) = (true, matches!(t.kind, POST | CARRIER | DECOY_CARRIER));
                    (t.smoked, t.smoke, t.hides, t.mark, t.known, t.s, t.v) = (false, None, None, None, false, 0.0, 0.0);
                    (t.at, t.yaw) = if drives(t.kind) { field.ways[t.way].at(0.0) } else { (t.home, t.yaw) };
                }
                continue;
            }
            // overrun: lost, but nobody's kill
            if taken[i] {
                (t.alive, t.gone, t.lock) = (false, now, None);
                continue;
            }
            if !drives(t.kind) {
                continue;
            }
            let way = &field.ways[t.way];
            let d = foes[t.side as usize].iter().map(|p| solid::dist(*p, t.at)).fold(f32::MAX, f32::min);
            let cover = way.cover.iter().any(|c| (c - t.s).abs() < 3.0);
            if t.kind == CARRIER && d < 40.0 && !t.smoked {
                (t.smoked, t.smoke, t.mark) = (true, Some(now), None);
            }
            // under a net it waits until they are gone, but not for ever
            if cover && d < 90.0 && t.hides.is_none_or(|h| since(now, h) > 14_000) {
                t.hides = Some(now);
            }
            let hides = cover && d < 110.0 && t.hides.is_some_and(|h| since(now, h) < 6_000);
            let close = ahead[i].is_some_and(|s| s - t.s < 12.0);
            let want = if hides || close { 0.0 } else if d < 50.0 { DRIVE * 1.35 } else { DRIVE };
            t.v += (want - t.v).clamp(-9.0 * dt, 4.0 * dt);
            t.s += t.v * dt;
            (t.at, t.yaw) = way.at(t.s);
            let u = field.from_map(t.at[0], t.at[2])[0];
            let u = if t.side == BLUE { u - line } else { line - u };
            if t.kind == CARRIER && u > -6.0 {
                came.push(i);
            } else if t.s >= way.long - 0.5 {
                if t.kind == TRUCK { brought.push(i) } else { came.push(i) }
            }
        }
        for i in came {
            let side = self.front.things[i].side;
            self.front.push(side, ARRIVED);
            self.front_arrived(i, now);
        }
        for i in brought {
            let side = self.front.things[i].side as usize;
            let n = self.players.values().filter(|p| p.front.side as usize == side).count();
            self.front.supply[side] = (self.front.supply[side] + truck_brings(n)).min(SUPPLY_MAX);
            self.front_arrived(i, now);
        }
    }

    fn front_arrived(&mut self, i: usize, now: u32) {
        let t = &mut self.front.things[i];
        (t.alive, t.gone, t.v, t.mark) = (false, now.wrapping_sub(20_000), 0.0, None);
        let (at, kind, side) = (t.at, t.kind as u16, t.side as u16);
        self.all(&S2C::Event { what: E_ARRIVED, who: side, whom: i as u16, at, n: kind });
    }

    /// Links, guns and marks, five times a second.
    fn front_look(&mut self, now: u32) {
        let Some(field) = self.front.field.take() else { return };
        let ids: Vec<u16> = self.players.iter().filter(|p| Self::flies_front(p.1)).map(|p| *p.0).collect();
        let (mut ends, mut marks) = (Vec::new(), Vec::new());
        let map = self.vote.current.clone();
        for id in ids {
            let land = self.checks.solid(&map);
            let p = self.players.get_mut(&id).unwrap();
            let (Some(s), Some(o)) = (p.state, p.front.sortie.as_mut()) else { continue };
            let side = p.front.side;
            if o.kind == FIBRE {
                (o.link, o.jam) = (1.0, 0.0);
                if land.is_some_and(|l| l.stops_line(o.anchor, s.pos)) {
                    // around the last place from which it was free
                    if solid::dist(o.free, o.anchor) > 0.5 {
                        o.anchor = o.free;
                        o.corners += 1;
                    }
                } else {
                    o.free = s.pos;
                }
                if o.corners >= CORNERS {
                    ends.push((id, 0, D_FIBRE));
                }
            } else {
                let mast = field.mast(side);
                let jams = self.front.things.iter().filter(|t| t.alive && t.kind == JAMMER && t.side != side);
                o.jam = jams.map(|t| jam(solid::dist([t.at[0], t.at[1] + 3.0, t.at[2]], s.pos))).fold(0.0, f32::max);
                let clear = land.is_none_or(|l| !l.stops_shot(mast, s.pos));
                o.link = link(solid::dist(mast, s.pos), clear, o.jam, o.kind == SCOUT);
                if o.link > 0.0 {
                    o.no_link = None;
                } else if since(now, *o.no_link.get_or_insert(now)) >= LOST_MS {
                    ends.push((id, 0, D_LINK));
                }
            }
            if o.kind == SCOUT {
                // the middle of its camera's picture
                let tilt = mini::arena::tilt(p.craft[0], p.craft[10]).to_radians();
                let look = mini::arena::turn(s.rot, [0.0, tilt.sin(), -tilt.cos()]);
                let seen = self.front.things.iter().enumerate().filter(|(_, t)| t.alive && t.side != side);
                let seen = seen.filter_map(|(i, t)| {
                    let to = [t.at[0] - s.pos[0], t.at[1] + 1.2 - s.pos[1], t.at[2] - s.pos[2]];
                    let d = solid::dot(to, to).sqrt().max(0.1);
                    let c = solid::dot(to, look) / d;
                    let smoke = t.smoke.is_some_and(|s| since(now, s) < SMOKE_MS);
                    // those without a mark first
                    let old = t.mark.is_some_and(|m| since(now, m.1) < MARK_MS - 4_000);
                    let clear = d < MARK_R && c > MARK_LOOK && !smoke && land.is_none_or(|l| !l.stops_shot(s.pos, [t.at[0], t.at[1] + 1.8, t.at[2]]));
                    clear.then_some((old, d, i))
                });
                match seen.min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))) {
                    Some((old, d, i)) => {
                        if o.looks.is_none_or(|l| l.0 != i) {
                            o.looks = Some((i, now));
                        } else if !old && o.looks.is_some_and(|l| since(now, l.1) >= 1_000) {
                            marks.push((id, i, d < KNOWN_R));
                            o.looks = None;
                        }
                    }
                    None => o.looks = None,
                }
            }
            let left = (FIBRE_M - o.used).max(0.0) as u16;
            p.out.send(&S2C::Link { link: (o.link * 100.0) as u8, jam: (o.jam * 100.0) as u8, fibre: left, corners: o.corners, hp: o.hp.max(0.0) as u8 });
        }
        for (id, i, near) in marks {
            let t = &mut self.front.things[i];
            let new = t.mark.is_none_or(|m| since(now, m.1) >= MARK_MS);
            t.mark = Some((id, now));
            t.known |= near && matches!(t.kind, DECOY_GUN | DECOY_CARRIER);
            if new {
                let (at, kind) = (t.at, t.kind as u16);
                self.front_points(id, 1.0, false);
                let side = self.players[&id].front.side;
                self.to_side(side, &S2C::Event { what: E_MARKED, who: id, whom: i as u16, at, n: kind });
            }
        }
        self.front_guns(now, &mut ends);
        self.front.field = Some(field);
        for (id, by, why) in ends {
            self.front_down(id, by, why, now);
        }
    }

    fn front_guns(&mut self, now: u32, ends: &mut Vec<(u16, u16, u8)>) {
        let prey: Vec<(u16, u8, V3, f32)> = self
            .players
            .iter()
            .filter(|p| Self::flies_front(p.1))
            .filter_map(|(&id, p)| p.state.map(|s| (id, p.front.side, s.pos, solid::dot(s.vel, s.vel).sqrt())))
            .collect();
        for i in 0..self.front.things.len() {
            let t = &self.front.things[i];
            if t.kind != GUN || !t.alive {
                continue;
            }
            let eye = [t.at[0], t.at[1] + 2.4, t.at[2]];
            let land = self.front_solid();
            let sees = |p: &&(u16, u8, V3, f32)| p.1 != t.side && solid::dist(p.2, eye) < GUN_R && land.is_none_or(|l| !l.stops_shot(eye, p.2));
            // it stays with the one it has
            let held = t.lock.and_then(|l| prey.iter().find(|p| p.0 == l.0).filter(sees));
            let next = held.or_else(|| prey.iter().filter(sees).min_by(|a, b| solid::dist(a.2, eye).total_cmp(&solid::dist(b.2, eye))));
            let lock = next.map(|p| (p.0, t.lock.filter(|l| l.0 == p.0).map_or(now, |l| l.1)));
            let fires = lock.is_some_and(|l| since(now, l.1) >= LOCK_MS) && since(now, t.shot) >= GUN_MS;
            let chance = next.map_or(0.0, |p| 0.9 * (1.0 - solid::dist(p.2, eye) / 110.0) / (1.0 + p.3 / 22.0));
            let prey = next.copied();
            let hit = fires && self.front.f() < chance;
            let wild = [0; 3].map(|_| (self.front.f() - 0.5) * 7.0);
            let t = &mut self.front.things[i];
            t.lock = lock;
            let Some((id, _, at, _)) = prey.filter(|_| fires) else { continue };
            t.shot = now;
            let to = if hit { at } else { [0, 1, 2].map(|k| at[k] + wild[k]) };
            self.shots.push((THING + i as u16, eye, to));
            if let Some(o) = self.players.get_mut(&id).and_then(|p| p.front.sortie.as_mut()).filter(|_| hit) {
                o.hp -= GUN_HURT;
                if o.hp <= 0.0 && !ends.iter().any(|e| e.0 == id) {
                    ends.push((id, THING + i as u16, D_SHOT));
                }
            }
        }
    }

    /// The line and what changed of the things.
    fn tell_front(&mut self, now: u32, at_once: bool) {
        if !at_once && since(now, self.front.told) < LOOK_MS {
            return;
        }
        self.front.told = now;
        let f = &self.front;
        if f.field.is_none() {
            return;
        }
        let m = S2C::Front { line: (f.line * 10.0) as i16, supply: f.supply.map(|s| s as u8), pushed: f.pushed.map(|p| p as u16), won: f.won };
        if f.told_front.as_ref() != Some(&m) {
            self.all(&m);
            self.front.told_front = Some(m);
        }
        // all of them now and then: where they are follows from their speed
        let whole = since(now, self.front.told_all) >= TOLD_MS;
        if whole {
            self.front.told_all = now;
        }
        let is: Vec<[(u8, i16); 2]> = self.front.things.iter().map(|t| [0, 1].map(|s| (Self::bits(t, s, now, self.is_taken(t)), (t.v * 2.0) as i16))).collect();
        for side in [BLUE, ORANGE] {
            let s = side as usize;
            let new: Vec<bool> = is.iter().enumerate().map(|(i, n)| self.front.was.get(i).is_none_or(|w| w[s] != n[s]) || whole && self.front.things[i].v > 0.0).collect();
            if new.contains(&true) {
                self.to_side(side, &self.things_msg(side, Some(&new), now));
            }
        }
        self.front.was = is;
    }

    pub(super) fn front_left(&mut self, id: u16) {
        // what was not used goes back
        if let Some(p) = self.players.get(&id) {
            if let Some(o) = p.front.sortie.as_ref().filter(|s| !s.off) {
                self.front.supply[p.front.side as usize] += COST[o.kind as usize] as f32;
            }
        }
        for t in &mut self.front.things {
            if t.lock.is_some_and(|l| l.0 == id) {
                t.lock = None;
            }
        }
    }
}

/// how far behind the others are shown, beside the line (see ../kami.rs)
const SHOWN: u32 = 90;

#[cfg(test)]
mod tests;
