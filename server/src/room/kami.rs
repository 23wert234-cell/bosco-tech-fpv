//! KAMIKAZE, the free-for-all: blasts, who is caught in them, and rounds.
//! Everybody is judged by what was on the screen of the one who blew up: on a
//! long line the others are somewhere else by the time a blast arrives.
use super::*;

pub const KAMI_ROUND_MS: u32 = 480_000;
const KAMI_RESULTS_MS: u32 = 12_000;
const HIT_R: f32 = 8.0;
pub const TARGET_RESPAWN_MS: i32 = 10_000;
/// can't be caught for so long after leaving the starting place
const FRESH_MS: i32 = 3_000;
/// what a game shows of the others is behind by this, beside the line: two
/// ticks and the poses in between
const SHOWN_MS: u32 = 90;
/// ... and for how long around that moment one may have been there
const ABOUT_MS: u32 = 120;
/// nobody is judged by a moment before this
const LATEST_MS: u32 = 700;
/// one blast doesn't reach more targets than that
const MOST_TARGETS: u32 = 12;
pub const PILOT_POINTS: u16 = 3;

/// The start of a life.
#[derive(Default)]
pub struct Start {
    jump: u8,
    /// at the starting place, or left it at
    here: bool,
    left: Option<u32>,
}

impl Start {
    pub(super) fn saw(&mut self, s: &State, first: bool, now: u32) {
        if first || s.jump != self.jump {
            (self.jump, self.left) = (s.jump, None);
        }
        let here = s.flags & (F_ON_PAD | F_SAFE) != 0 && s.flags & F_CRASHED == 0;
        if self.here && !here {
            self.left = Some(now);
        }
        self.here = here;
    }

    pub(super) fn is_fresh(&self, now: u32) -> bool {
        self.here || self.left.is_some_and(|t| since(now, t) < FRESH_MS)
    }

    /// Who attacks needs no protection.
    fn over(&mut self) {
        (self.here, self.left) = (false, None);
    }
}

impl Room {
    /// Kamikaze: notes a pose, and tells everybody who is protected.
    pub(super) fn kami_state(&mut self, id: u16, s: &mut State, first: bool, now: u32) {
        let Some(p) = self.players.get_mut(&id) else { return };
        p.start.saw(s, first, now);
        if p.start.is_fresh(now) && s.flags & F_CRASHED == 0 {
            s.flags |= F_SAFE;
        }
        p.fight.keep(*s);
    }

    /// How old the picture of `v` is on the screen of `k`.
    fn behind(k: &Player, v: &Player) -> u32 {
        (k.ping as u32 + v.ping as u32 / 2 + SHOWN_MS).min(LATEST_MS)
    }

    fn was_near(v: &Player, pos: [f32; 3], r: f32, ago: u32, now: u32) -> bool {
        v.fight.at(now.wrapping_sub(ago)).is_some_and(|at| solid::dist(at, pos) < r)
    }

    fn was_seen_near(v: &Player, pos: [f32; 3], r: f32, behind: u32, now: u32) -> bool {
        (0..=6).any(|i| Self::was_near(v, pos, r, (behind + ABOUT_MS).saturating_sub(i * ABOUT_MS / 3), now))
    }

    /// FRONT: was `id` within `r` for `by`, or is it?
    pub(super) fn is_near_then(&self, id: u16, by: u16, pos: [f32; 3], r: f32, now: u32) -> bool {
        let (Some(v), Some(k)) = (self.players.get(&id), self.players.get(&by)) else { return false };
        Self::was_near(v, pos, r, 0, now) || Self::was_seen_near(v, pos, r, Self::behind(k, v), now)
    }

    /// Where the pilot was who is hit by the blast of `by` at `pos`; also one
    /// whose own blast came a moment before this one.
    fn is_caught(&self, id: u16, by: u16, pos: [f32; 3], now: u32) -> bool {
        let (Some(v), Some(k)) = (self.players.get(&id), self.players.get(&by)) else { return false };
        let Some(s) = v.state else { return false };
        // an old client wouldn't know that it was hit
        if v.old.is_some() || s.flags & F_SAFE != 0 || v.start.is_fresh(now) {
            return false;
        }
        let behind = Self::behind(k, v);
        let near = |ago: u32| Self::was_near(v, pos, HIT_R, ago, now);
        let seen = || Self::was_seen_near(v, pos, HIT_R, behind, now);
        match v.down {
            // it took itself along, into this one: both did it
            Some(d) => v.down_by.is_none() && since(now, d) <= (behind + ABOUT_MS) as i32 && seen(),
            None => s.flags & F_CRASHED == 0 && (near(0) || seen()),
        }
    }

    pub(super) fn on_blast(&mut self, id: u16, pos: [f32; 3], mask: u32, look: Look, now: u32) {
        if self.mode == FRONT {
            return self.front_blast(id, pos, look, now);
        }
        let Some(p) = self.players.get_mut(&id).filter(|_| self.mode == 2) else { return };
        let near = p.state.is_some_and(|s| solid::dist(s.pos, pos) < 80.0);
        if !near || !p.b_blast.take(now, 1.0, 2.0) {
            p.out.send(&S2C::Blasted { mask: 0, pilots: 0, why: B_NOT_THERE });
            let m = self.targets_msg(now);
            self.players[&id].out.send(&m);
            return;
        }
        // everybody shall see the same holes, but it hits nothing
        let is_dud = self.is_dud(id, pos, now);
        let over = self.phase == P_RESULTS;
        let known = mask != MASK_UNKNOWN;
        let mask = if (is_dud || over || (mask & (1 << TARGETS) - 1).count_ones() > MOST_TARGETS) && known { 0 } else { mask };
        let mask = if known { self.in_reach(id, mask, pos, now) } else { mask };
        let Some(p) = self.players.get_mut(&id) else { return };
        // who was hit before is down already, whatever its game has seen so far
        let was_hit = p.down_by.is_some() && p.down.is_some_and(|d| since(now, d) < LATEST_MS as i32);
        if !was_hit {
            (p.down, p.down_by) = (Some(now), None);
        }
        p.start.over();
        let old_id = legacy::old_id(id, p);
        let mut points = 0;
        let mut hit_mask = 0;
        for (i, dead) in self.target_dead.iter_mut().enumerate() {
            if known && mask & 1 << i != 0 && dead.is_none_or(|d| since(now, d) > TARGET_RESPAWN_MS - 500) {
                *dead = Some(now);
                hit_mask |= 1 << i;
                points += 1;
            }
        }
        let m: Msg = S2C::Blast { id, old: false, pos, mask: if known { hit_mask } else { MASK_UNKNOWN }, look }.encode().into();
        for (_, o) in self.players.iter().filter(|p| *p.0 != id) {
            o.out.push(DATA, m.clone());
        }
        let victims: Vec<u16> = self.players.keys().copied().filter(|&v| v != id && !is_dud && !over && self.is_caught(v, id, pos, now)).collect();
        for &victim in &victims {
            points += PILOT_POINTS;
            let v = self.players.get_mut(&victim).unwrap();
            if v.down.is_none() {
                v.down = Some(now);
            }
            v.down_by = Some(id);
            self.all(&S2C::Hit { victim, by: id });
        }
        if let Some(p) = self.players.get_mut(&id) {
            p.score.points = p.score.points.saturating_add(points);
            let why = if is_dud { B_NOT_COUNTED } else if over { B_ROUND_OVER } else { B_COUNTED };
            p.out.send(&S2C::Blasted { mask: hit_mask, pilots: victims.len() as u8, why });
        }
        self.tell_targets(now);
        self.dirty |= points > 0;
        if self.blasts.len() == MAX_BLASTS {
            self.blasts.pop_front();
        }
        self.blast_seq += 1;
        self.blasts.push_back(Blast { seq: self.blast_seq, id, old_id, pos, look });
    }

    /// Which targets are gone, and for how long already.
    pub(super) fn targets_msg(&self, now: u32) -> S2C {
        let gone = |(i, d): (usize, &Option<u32>)| {
            let ms = since(now, (*d)?);
            (0..TARGET_RESPAWN_MS).contains(&ms).then_some((i as u8, ms as u16))
        };
        S2C::Targets(self.target_dead.iter().enumerate().filter_map(gone).collect())
    }

    fn tell_targets(&self, now: u32) {
        self.all(&self.targets_msg(now));
    }

    pub(super) fn kami_rules() -> S2C {
        S2C::Rules { kills: 0, time: KAMI_ROUND_MS }
    }

    /// A round begins with the first pilot there, and ends by the clock; the
    /// next one is on a map without holes.
    pub(super) fn kami_tick(&mut self, now: u32) {
        match self.phase {
            P_WAIT => {
                if self.players.values().any(|p| p.state.is_some()) {
                    self.round = self.round.wrapping_add(1);
                    self.set_phase(P_RUNNING, now);
                }
            }
            P_RUNNING => {
                if since(now, self.at) >= KAMI_ROUND_MS as i32 {
                    self.all(&S2C::Standings { round: self.round, list: self.standings() });
                    self.dirty = false;
                    self.set_phase(P_RESULTS, now.wrapping_add(KAMI_RESULTS_MS));
                }
            }
            _ => {
                if since(now, self.at) >= 0 {
                    // (it may be the same one again)
                    self.vote.close();
                    self.change_map(now);
                }
            }
        }
    }
}
