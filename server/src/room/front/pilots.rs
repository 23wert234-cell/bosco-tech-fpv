//! Bots of the FRONT. The server flies them: no flight model, only a point
//! that is pulled along and keeps off the ground. For the rules they are
//! pilots like the others, with a drone out of the supply, a link and a life.
use super::*;
use crate_rot::*;

/// What a level can: m/s, metres off the aim, and how often it does the right
/// thing (way in, kind of drone).
const SKILL: [(f32, f32, f32); 4] = [(15.0, 5.0, 0.35), (18.0, 3.6, 0.55), (21.0, 2.6, 0.75), (24.0, 1.8, 0.9)];

mod crate_rot {
    use super::V3;
    /// Nose (-Z) along `d`, no roll.
    pub fn facing(d: V3) -> [f32; 4] {
        let yaw = (-d[0]).atan2(-d[2]) * 0.5;
        let pitch = d[1].atan2(d[0].hypot(d[2])) * 0.5;
        let ((sy, cy), (sp, cp)) = (yaw.sin_cos(), pitch.sin_cos());
        [cy * sp, sy * cp, -sy * sp, cy * cp]
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Prey {
    Thing(usize),
    Pilot(u16),
}

#[derive(Default)]
pub struct Brain {
    kind: u8,
    prey: Option<Prey>,
    /// takes off, or asks for the next drone
    at: u32,
    pos: V3,
    vel: V3,
    miss: V3,
    /// knows the way in
    wise: bool,
    /// is on its last stretch
    dives: bool,
    jump: u8,
    down: bool,
    high: f32,
    turn: f32,
}

fn add(a: V3, b: V3, k: f32) -> V3 {
    [0, 1, 2].map(|i| a[i] + b[i] * k)
}

impl Room {
    /// Bots come and go; both sides stay equally large.
    pub(super) fn front_fill(&mut self, now: u32) {
        let fill = self.front.fill;
        if fill == 0 || self.front.field.is_none() {
            return;
        }
        let n = |bot: bool, s: u8| self.players.values().filter(|p| p.bot.is_some() == bot && p.front.side == s).count();
        let (people, bots) = ([n(false, 0), n(false, 1)], [n(true, 0), n(true, 1)]);
        let each = (fill / 2).max(people[0]).max(people[1]);
        let mut changed = false;
        for s in [BLUE, ORANGE] {
            let want = each - people[s as usize];
            if bots[s as usize] > want {
                // rather one that has nothing in the air
                let list = self.players.iter().filter(|p| p.1.bot.is_some() && p.1.front.side == s);
                if let Some(id) = list.min_by_key(|p| (p.1.front.sortie.as_ref().is_some_and(|o| o.off), *p.0)).map(|p| *p.0) {
                    self.leave(id, now);
                    changed = true;
                }
            } else if bots[s as usize] < want {
                if let Some(id) = self.front_bot(s, now) {
                    self.players.get_mut(&id).unwrap().front.side = s;
                    changed = true;
                }
            }
        }
        if changed {
            self.all(&self.bots_msg());
            self.dirty = true;
        }
    }

    pub(super) fn front_bots_fly(&mut self, now: u32, dt: f32) {
        let ids: Vec<u16> = self.players.iter().filter(|p| p.1.bot.is_some()).map(|p| *p.0).collect();
        for id in ids {
            let Some(mut b) = self.players.get_mut(&id).map(|p| p.front.brain.take().unwrap_or_default()) else { continue };
            self.front_bot_step(id, &mut b, now, dt);
            if let Some(p) = self.players.get_mut(&id) {
                p.front.brain = Some(b);
            }
        }
    }

    fn front_bot_step(&mut self, id: u16, b: &mut Brain, now: u32, dt: f32) {
        let Some(p) = self.players.get(&id) else { return };
        let (side, level) = (p.front.side, p.bot.unwrap_or(0).min(3) as usize);
        let (speed, miss, wise) = SKILL[level];
        let Some(o) = p.front.sortie.clone() else {
            let gone = p.front.gone.map_or(i32::MAX, |g| since(now, g));
            // a wreck for a moment
            if gone < 1_200 {
                b.down = true;
                return self.front_bot_pose(id, b, [0.0, 0.0, -1.0], F_ARMED | F_CRASHED, now);
            }
            if b.down || b.pos == [0.0; 3] {
                // back at a starting place of its own
                let (n, r) = ((id as usize * 5) % STARTS, self.front.f());
                let Some(f) = self.front.field.as_ref() else { return };
                let at = f.starts[side as usize][n];
                (b.pos, b.vel, b.down, b.dives) = (add(at, [0.0, 0.35, 0.0], 1.0), [0.0; 3], false, false);
                b.jump = b.jump.wrapping_add(1);
                b.at = now.wrapping_add(900 + (r * 3_500.0) as u32 + 700 * (3 - level as u32));
                (b.kind, b.prey) = self.front_plan(id, side, wise, now);
                b.wise = self.front.f() < wise;
                let m = [0; 3].map(|_| (self.front.f() - 0.5) * 2.0 * miss);
                b.miss = m;
                b.high = 9.0 + self.front.f() * 14.0;
                b.turn = self.front.f() * 6.3;
            }
            if since(now, b.at) >= 0 && self.players[&id].front.wants.is_none() {
                self.players.get_mut(&id).unwrap().front.wants = Some(b.kind);
                self.equip_front(id, now);
            }
            return self.front_bot_pose(id, b, self.front_ahead(side), F_ARMED | F_ON_PAD, now);
        };
        if !o.off && (self.phase != P_RUNNING || since(now, b.at) < 600) {
            if self.phase != P_RUNNING {
                b.at = now.wrapping_add((id as u32 * 377) % 4_000);
            }
            return self.front_bot_pose(id, b, self.front_ahead(side), F_ARMED | F_ON_PAD, now);
        }
        // what it was after is gone
        let there = match b.prey {
            Some(Prey::Thing(i)) => self.front.things.get(i).is_some_and(|t| t.alive && !(t.known && b.kind != SCOUT)),
            Some(Prey::Pilot(v)) => self.players.get(&v).is_some_and(Self::flies_front),
            None => false,
        };
        if !there {
            (b.prey, b.dives) = (self.front_prey(b.kind, side, b.pos, now), false);
        }
        let scout = b.kind == SCOUT;
        let (goal, last) = match b.prey {
            Some(Prey::Thing(i)) => {
                let t = self.front.things[i].clone();
                if scout {
                    b.turn += dt * 0.16;
                    let (s, c) = b.turn.sin_cos();
                    (add(t.at, [c * 62.0, 34.0, s * 62.0], 1.0), Some(t.at))
                } else {
                    // there it will be
                    let far = solid::dist(t.at, b.pos);
                    let ahead = self.front.field.as_ref().filter(|_| t.v > 0.0).map_or(t.at, |f| f.ways[t.way].at(t.s + t.v * (far / speed).min(3.0)).0);
                    let th = Thing { at: ahead, ..t.clone() };
                    let (gate, mark) = match t.kind {
                        POST if b.wise => (outer(&th, [0.0, 2.2, NET[2] + 11.0]), outer(&th, [0.0, 1.3, 1.0])),
                        CARRIER | DECOY_CARRIER if b.wise => (outer(&th, [0.0, 4.0, 17.0]), outer(&th, [0.0, 1.5, 3.0])),
                        _ => (add(ahead, [0.0, 9.0, 0.0], 1.0), add(ahead, [0.0, 1.4, 0.0], 1.0)),
                    };
                    if !b.dives && solid::dist(gate, b.pos) < if b.wise { 3.5 } else { 26.0 } {
                        b.dives = true;
                    } else if b.dives && far > 60.0 {
                        b.dives = false;
                    }
                    let off = if t.kind == POST && b.wise { 0.45 } else { 1.0 };
                    if b.dives { (add(mark, b.miss, off), None) } else { (gate, None) }
                }
            }
            Some(Prey::Pilot(v)) => {
                let s = self.players[&v].state.unwrap_or_default();
                let far = solid::dist(s.pos, b.pos);
                b.dives = far < 60.0;
                (add(add(s.pos, s.vel, (far / 30.0).min(1.2)), b.miss, 0.8), None)
            }
            None => {
                // above the own half
                b.turn += dt * 0.3;
                let f = self.front.field.as_ref().unwrap();
                let u = if side == BLUE { -60.0 } else { 60.0 };
                let [x, z] = f.to_map(u + 25.0 * b.turn.cos(), 40.0 * b.turn.sin());
                ([x, b.pos[1], z], None)
            }
        };
        let map = self.vote.current.clone();
        let land = self.checks.solid(&map);
        let floor = |p: V3| land.and_then(|l| l.floor(p[0], p[2])).unwrap_or(f32::MIN);
        let fast = speed * match b.kind { INTERCEPTOR => 1.35, SCOUT => 0.75, FIBRE => 0.9, _ => 1.0 } * if b.dives && b.kind != FIBRE { 1.15 } else { 1.0 };
        let d = add(goal, b.pos, -1.0);
        let l = solid::dot(d, d).sqrt().max(0.1);
        let flat = [d[0] / l, 0.0, d[2] / l];
        let mut want = d.map(|x| x / l * fast.min(l * 2.2 + 3.0));
        // over the ground, and over what stands in the way
        if !b.dives {
            let high = (0..4).map(|i| floor(add(b.pos, flat, i as f32 * 14.0))).fold(f32::MIN, f32::max) + if scout { 30.0 } else { b.high };
            let high = if l < 34.0 && !scout { goal[1].max(floor(b.pos) + 2.0) } else { high };
            want[1] = ((high - b.pos[1]) * 1.4).clamp(-9.0, 11.0);
        }
        if land.is_some_and(|g| !b.dives && g.stops_line(b.pos, add(add(b.pos, b.vel, 0.9), [0.0, 0.01, 0.0], 1.0))) {
            want = [want[0] * 0.3, 12.0, want[2] * 0.3];
        }
        let dv = add(want, b.vel, -1.0);
        let k = (34.0 * dt / solid::dot(dv, dv).sqrt().max(0.01)).min(1.0);
        b.vel = add(b.vel, dv, k);
        let was = b.pos;
        b.pos = add(b.pos, b.vel, dt);
        let ground = floor(b.pos);
        // (it lifts off from there)
        let hit_ground = b.pos[1] < ground + 0.3 && solid::dist(b.pos, o.from) > 12.0;
        let hit_wall = land.is_some_and(|g| g.stops_line(was, add(b.pos, b.vel, 0.02)));
        if hit_ground {
            b.pos[1] = ground + 0.3;
        }
        if scout {
            (b.pos[1], b.vel[1]) = if hit_ground { (ground + 1.5, 4.0) } else { (b.pos[1], b.vel[1]) };
        }
        let look = last.map_or(b.vel, |t| add(t, b.pos, -1.0));
        // the camera looks up from the nose by its tilt
        let tilt = mini::arena::tilt(self.players[&id].craft[0], self.players[&id].craft[10]).to_radians();
        let look = if scout {
            let (flat, up) = (look[0].hypot(look[2]), look[1]);
            let a = up.atan2(flat) - tilt;
            [look[0] / flat.max(0.1) * a.cos(), a.sin(), look[2] / flat.max(0.1) * a.cos()]
        } else {
            [look[0], look[1] * 0.5 - fast * 0.3, look[2]]
        };
        self.front_bot_pose(id, b, look, F_ARMED, now);
        if scout || self.players[&id].front.sortie.is_none() {
            return;
        }
        // against a net or a vehicle, or as near as it gets
        let boom = match b.prey {
            _ if hit_ground || hit_wall => true,
            Some(Prey::Pilot(v)) => self.players[&v].state.is_some_and(|s| {
                let (is, past) = (solid::dist(s.pos, b.pos), solid::dot(add(s.pos, b.pos, -1.0), add(b.vel, s.vel, -1.0)) < 0.0);
                is < 1.5 || is < CATCH_WIDE * 0.8 && past
            }),
            _ => self.front.things.iter().any(|t| {
                t.alive && t.side != side && (Front::off(t, b.pos) < 0.3 || Front::under_net(t, b.pos) && !Front::under_net(t, was) && local(t, was)[2] < NET[2] - 1.5)
            }) || b.dives && l < 1.2,
        };
        if boom {
            self.front_blast(id, b.pos, LOOK_PLAIN, now);
        }
    }

    fn front_ahead(&self, side: u8) -> V3 {
        let yaw = self.front.field.as_ref().map_or(0.0, |f| f.ahead(side));
        [-yaw.sin(), 0.0, -yaw.cos()]
    }

    fn front_bot_pose(&mut self, id: u16, b: &Brain, look: V3, flags: u8, now: u32) {
        let epoch = self.epoch;
        let Some(p) = self.players.get_mut(&id) else { return };
        let fly = flags & (F_CRASHED | F_ON_PAD) == 0;
        let s = State { t: now, epoch, flags, jump: b.jump, gate: 0, pos: b.pos, rot: facing(look), vel: if fly { b.vel } else { [0.0; 3] }, rpm: if fly { 0.6 } else { 0.1 }, ctl: [0.0; 3] };
        (p.state, p.fresh) = (Some(s), true);
        self.front_state(id, &s, now);
    }

    /// The next drone, and what for.
    fn front_plan(&mut self, id: u16, side: u8, wise: f32, now: u32) -> (u8, Option<Prey>) {
        let team = |k: u8| self.players.iter().filter(|(i, p)| **i != id && p.front.side == side && p.front.sortie.as_ref().is_some_and(|s| s.kind == k)).count();
        let (scouts, hunters) = (team(SCOUT), team(INTERCEPTOR));
        let (a, b) = (self.front.f(), self.front.f());
        let at = self.front.field.as_ref().map_or([0.0; 3], |f| f.starts[side as usize][0]);
        if self.front.more && scouts == 0 && a < 0.3 {
            return (SCOUT, self.front_prey(SCOUT, side, at, now));
        }
        // somebody is over the own half
        if self.front.more && hunters == 0 && b < 0.3 {
            if let p @ Some(Prey::Pilot(_)) = self.front_prey(INTERCEPTOR, side, at, now) {
                return (INTERCEPTOR, p);
            }
        }
        let prey = self.front_prey(RADIO, side, at, now);
        let jammed = matches!(prey, Some(Prey::Thing(i)) if {
            let t = &self.front.things[i];
            self.front.things.iter().any(|j| j.alive && j.kind == JAMMER && j.side != side && solid::dist(j.at, t.at) < JAM_R * 0.8)
        });
        let fibre = jammed && self.front.f() < wise && self.front.supply[side as usize] > 8.0;
        (if fibre { FIBRE } else { RADIO }, prey)
    }

    fn front_prey(&mut self, kind: u8, side: u8, from: V3, now: u32) -> Option<Prey> {
        if kind == INTERCEPTOR {
            let f = self.front.field.as_ref()?;
            let own = |p: V3| {
                let u = f.from_map(p[0], p[2])[0];
                if side == BLUE { -u } else { u }
            };
            let all = self.players.iter().filter(|(_, p)| p.front.side != side && Self::flies_front(p)).filter_map(|(id, p)| Some((*id, p.state?.pos)));
            return all.filter(|p| own(p.1) > -10.0).min_by(|a, b| solid::dist(a.1, from).total_cmp(&solid::dist(b.1, from))).map(|p| Prey::Pilot(p.0));
        }
        let mut best = (0.0, None);
        for i in 0..self.front.things.len() {
            let r = 0.25 + self.front.f();
            let t = &self.front.things[i];
            if !t.alive || t.side == side || t.known {
                continue;
            }
            // (a decoy looks like the real one)
            let worth = match t.kind { DECOY_GUN => PUSH[GUN as usize], DECOY_CARRIER => PUSH[CARRIER as usize], k => PUSH[k as usize] };
            let marked = t.mark.is_some_and(|m| since(now, m.1) < MARK_MS);
            let k = if kind == SCOUT { if marked { 0.1 } else { 1.0 } } else if marked { 2.2 } else { 1.0 };
            let w = worth * k * r / (1.0 + solid::dist(t.at, from) / 160.0);
            if w > best.0 {
                best = (w, Some(Prey::Thing(i)));
            }
        }
        best.1
    }
}
