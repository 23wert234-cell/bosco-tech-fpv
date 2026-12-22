//! DOGFIGHT: health, kills, protection and rounds. A game says where it shot
//! and whom it hit on its screen; whether that counts is decided here.
use super::*;

pub const HP: u8 = 100;
pub const KILL_LIMIT: u16 = 15;
pub const ROUND_MS: u32 = 300_000;
const FIGHT_RESULTS_MS: u32 = 15_000;
/// alone for this long, the round is off
const ALONE_MS: i32 = 20_000;
pub const SAFE_MS: i32 = 3_000;
/// on the pad the protection lasts longer, but not forever
const PAD_MS: i32 = 10_000;
/// a pilot who sits in the menu can't be shot, but it is no way out of a fight
const MENU_MS: i32 = 5_000;
/// a crash this long after a hit is the shooter's kill
pub const CREDIT_MS: i32 = 6_000;
const DOWN_MS: i32 = 800;
/// ... if the game never showed the crash
const DOWN_MAX_MS: i32 = 4_000;
const LAG_MS: i32 = 1_000;

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

fn speed(s: &State) -> f32 {
    dist(s.vel, [0.0; 3])
}

/// nose of an aircraft: -Z turned by the quaternion
fn nose([x, y, z, w]: [f32; 4]) -> [f32; 3] {
    [-2.0 * (x * z + w * y), -2.0 * (y * z - w * x), -(1.0 - 2.0 * (x * x + y * y))]
}

pub struct Fight {
    pub(super) hp: u8,
    /// went down at, and its game has shown that
    down: Option<(u32, bool)>,
    spawned: u32,
    took_off: Option<u32>,
    protected: bool,
    fired: u32,
    hit: Option<(u16, u32)>,
    /// poses of the last second or so
    trail: VecDeque<State>,
    rate: Bucket,
    heat: Bucket,
}

impl Fight {
    pub fn new(now: u32) -> Fight {
        let b = |left| Bucket { left, at: now };
        Fight {
            hp: HP,
            down: None,
            spawned: now,
            took_off: None,
            protected: true,
            fired: now,
            hit: None,
            trail: VecDeque::new(),
            rate: b(5.0),
            heat: b(28.0),
        }
    }

    pub fn spawn(&mut self, now: u32) {
        (self.hp, self.down, self.spawned, self.took_off) = (HP, None, now, None);
        (self.protected, self.hit) = (true, None);
    }

    /// Where it was at `t`; a little beyond the last pose straight on.
    fn at(&self, t: u32) -> Option<[f32; 3]> {
        let i = self.trail.iter().rposition(|s| since(t, s.t) >= 0);
        let a = self.trail.get(i.unwrap_or(0))?;
        let ms = since(t, a.t).max(0) as f32;
        Some(match self.trail.get(i.map_or(1, |i| i + 1)) {
            Some(b) if i.is_some() => {
                let u = ms / since(b.t, a.t).max(1) as f32;
                [0, 1, 2].map(|k| a.pos[k] + (b.pos[k] - a.pos[k]) * u)
            }
            None if i.is_some() => [0, 1, 2].map(|k| a.pos[k] + a.vel[k] * ms.min(250.0) / 1000.0),
            _ => a.pos,
        })
    }
}

impl Room {
    fn fight_on(&self) -> bool {
        self.phase == P_RUNNING
    }

    pub(super) fn fight_state(&mut self, id: u16, s: State, now: u32) {
        let Some(p) = self.players.get_mut(&id) else { return };
        let f = &mut p.fight;
        if f.trail.is_empty() {
            f.spawn(now);
        }
        if f.trail.back().is_some_and(|l| l.jump != s.jump) {
            f.trail.clear();
        }
        f.trail.push_back(s);
        while f.trail.len() > 90 || since(s.t, f.trail[0].t) > LAG_MS + 300 {
            f.trail.pop_front();
        }
        if s.flags & F_ON_PAD == 0 && f.took_off.is_none() {
            f.took_off = Some(now);
        }
        let crashed = s.flags & F_CRASHED != 0;
        match &mut f.down {
            Some((_, shown)) if crashed => *shown = true,
            Some((at, shown)) => {
                let ms = since(now, *at);
                if ms > DOWN_MAX_MS || (*shown && ms > DOWN_MS) {
                    f.spawn(now);
                }
            }
            None if crashed => self.fight_down(id, None, now),
            None => {}
        }
    }

    /// Shot down `by` somebody, or crashed.
    pub(super) fn fight_down(&mut self, id: u16, by: Option<u16>, now: u32) {
        let on = self.fight_on();
        let Some(p) = self.players.get_mut(&id).filter(|p| p.fight.down.is_none()) else { return };
        let credit = p.fight.hit.filter(|h| since(now, h.1) <= CREDIT_MS).map(|h| h.0);
        (p.fight.down, p.fight.hp, p.fight.hit) = (Some((now, by.is_none())), 0, None);
        p.score.deaths += on as u16;
        let killer = by.or(credit).filter(|k| self.players.contains_key(k));
        if let Some(k) = killer.and_then(|k| self.players.get_mut(&k)) {
            k.score.points += on as u16;
        }
        self.all(&S2C::Kill { victim: id, by: killer.unwrap_or(0), shot: by.is_some() });
        self.dirty |= on;
    }

    /// Leaving within seconds of a hit doesn't cheat the shooter.
    pub(super) fn fight_left(&mut self, id: u16, now: u32) {
        let hurt = self.players.get(&id).is_some_and(|p| p.fight.hit.is_some_and(|h| since(now, h.1) <= CREDIT_MS));
        if self.mode == 3 && self.fight_on() && hurt {
            self.fight_down(id, None, now);
        }
    }

    fn fight_safe(p: &Player, now: u32) -> bool {
        let f = &p.fight;
        let last = f.hit.map_or(f.fired, |h| if since(h.1, f.fired) > 0 { h.1 } else { f.fired });
        f.protected || (p.state.is_some_and(|s| s.flags & F_MENU != 0) && since(now, last) > MENU_MS)
    }

    pub(super) fn on_fire(&mut self, id: u16, shot: Shot, now: u32) {
        let on = self.fight_on();
        let Shot { from, to, victim, .. } = shot;
        let Some(p) = self.players.get_mut(&id).filter(|_| self.mode == 3) else { return };
        let Some(s) = p.state.filter(|s| p.fight.down.is_none() && s.flags & F_CRASHED == 0) else { return };
        let f = &mut p.fight;
        if !f.rate.take(now, 10.5, 5.0) || !f.heat.take(now, 5.0, 28.0) {
            return;
        }
        let t = if (-100..=LAG_MS).contains(&since(now, shot.t)) { shot.t } else { now };
        let len = dist(from, to);
        let n = nose(s.rot);
        let ahead = (0..3).map(|i| n[i] * (to[i] - from[i])).sum::<f32>() > 0.0;
        let here = f.at(t).is_some_and(|at| dist(at, from) < 6.0 + 0.1 * speed(&s));
        if !here || !ahead || len > GUN_RANGE + 10.0 {
            return;
        }
        (f.protected, f.fired) = (false, now);
        self.shots.push((id, from, to));
        if !on || victim == id {
            return;
        }
        let Some(v) = self.players.get_mut(&victim) else { return };
        let seen = (-100..=LAG_MS).contains(&since(now, shot.seen)) && since(shot.seen, v.fight.spawned) >= 0;
        let slack = 4.0 + 0.01 * len + 0.05 * v.state.as_ref().map_or(0.0, speed);
        if !seen || v.fight.down.is_some() || Self::fight_safe(v, now) || !v.fight.at(shot.seen).is_some_and(|at| dist(at, to) < slack) {
            return;
        }
        let f = &mut v.fight;
        f.hp = f.hp.saturating_sub(gun_damage(len));
        f.hit = Some((id, now));
        let hp = f.hp;
        self.all(&S2C::Hurt { victim, by: id, hp, from });
        if hp == 0 {
            self.fight_down(victim, Some(id), now);
        }
    }

    pub(super) fn vitals(&self) -> Vec<(u16, u8, u8)> {
        let one = |p: &Player| p.fight.protected as u8 * V_SAFE | p.fight.down.is_some() as u8 * V_DOWN;
        self.players.iter().filter(|(_, p)| p.state.is_some()).map(|(&id, p)| (id, p.fight.hp, one(p))).collect()
    }

    pub(super) fn fight(&mut self, now: u32) {
        self.fill_up(now);
        for p in self.players.values_mut() {
            let f = &mut p.fight;
            let flown = f.took_off.map_or(0, |t| since(now, t));
            f.protected &= flown < SAFE_MS && since(now, f.spawned) < PAD_MS;
        }
        if !self.shots.is_empty() {
            // 255 of them would be 6.6 kB
            for list in std::mem::take(&mut self.shots).chunks(255) {
                self.all(&S2C::Shots(list.to_vec()));
            }
        }
        let v = self.vitals();
        if v != self.told_vitals {
            self.all(&S2C::Vitals(v.clone()));
            self.told_vitals = v;
        }
        let ready = self.players.values().filter(|p| p.state.is_some()).count();
        if ready >= 2 {
            self.alone = None;
        }
        match self.phase {
            P_WAIT => {
                if ready >= 2 && (ready == self.players.len() || since(now, self.at) > WAIT_MS) {
                    self.new_round(now);
                }
            }
            P_COUNTDOWN => {
                if since(now, self.at) >= 0 {
                    for p in self.players.values_mut().filter(|p| p.fight.down.is_none()) {
                        p.fight.spawn(now);
                    }
                    self.set_phase(P_RUNNING, self.at);
                }
            }
            P_RUNNING => {
                let alone = ready < 2 && since(now, *self.alone.get_or_insert(now)) > ALONE_MS;
                let won = self.players.values().any(|p| p.score.points >= KILL_LIMIT);
                if won || since(now, self.at) >= ROUND_MS as i32 {
                    self.all(&S2C::Standings { round: self.round, list: self.standings() });
                    self.dirty = false;
                    self.set_phase(P_RESULTS, now.wrapping_add(FIGHT_RESULTS_MS));
                } else if alone {
                    self.set_phase(P_WAIT, now);
                }
            }
            _ => {
                if since(now, self.at) >= 0 {
                    // the vote may have been decided before by a majority
                    if self.vote.close() {
                        self.change_map(now);
                    } else {
                        self.set_phase(P_WAIT, now);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Client, Sim};
    use super::*;

    const Z: [f32; 3] = [0.0; 3];
    const FAR: [f32; 3] = [0.0, 0.0, -50.0];

    /// Pilots 50 m apart in a running round, protection over.
    fn fight(n: u64) -> (Sim, Vec<Client>) {
        let mut s = Sim::new(3);
        let c: Vec<Client> = (1..=n).map(|k| s.join(k)).collect();
        hover(&mut s, &c, 9_000);
        assert_eq!(s.room().phase, P_RUNNING);
        c.iter().for_each(|c| drop(c.got()));
        (s, c)
    }

    /// everybody stays in place: at 0, 50, 100 ... m ahead of the first
    fn hover(s: &mut Sim, c: &[Client], ms: u32) {
        for _ in 0..ms / 50 {
            for (i, c) in c.iter().enumerate() {
                s.pose(c, [0.0, 0.0, -50.0 * i as f32], F_ARMED);
            }
            s.run(50);
        }
    }

    fn shot(s: &Sim, victim: u16, to: [f32; 3]) -> Shot {
        Shot { t: s.now, from: Z, to, victim, seen: s.now.wrapping_sub(100) }
    }

    fn hp(s: &Sim, c: &Client) -> u8 {
        s.room().players[&c.id].fight.hp
    }

    fn score(s: &Sim, c: &Client) -> (u16, u16) {
        let p = &s.room().players[&c.id].score;
        (p.points, p.deaths)
    }

    #[test]
    fn nose_turns_with_the_aircraft() {
        assert_eq!(nose([0.0, 0.0, 0.0, 1.0]), [0.0, 0.0, -1.0]);
        let h = 0.5f32.sqrt();
        // a quarter turn left, a quarter up
        for (q, want) in [([0.0, h, 0.0, h], [-1.0, 0.0, 0.0]), ([h, 0.0, 0.0, h], [0.0, 1.0, 0.0])] {
            assert!(dist(nose(q), want) < 1e-5, "{:?}", nose(q));
        }
    }

    #[test]
    fn ten_hits_make_a_kill_and_everybody_hears_of_it() {
        let (mut s, c) = fight(2);
        for i in 1..=10 {
            let m = shot(&s, c[1].id, FAR);
            s.send(&c[0], C2S::Fire(m));
            assert_eq!(hp(&s, &c[1]), 100 - 10 * i);
            hover(&mut s, &c, 100);
        }
        assert_eq!((score(&s, &c[0]), score(&s, &c[1])), ((1, 0), (0, 1)));
        let got = c[1].got();
        assert_eq!(got.iter().filter(|m| matches!(m, S2C::Hurt { by, .. } if *by == c[0].id)).count(), 10);
        assert!(got.contains(&S2C::Kill { victim: c[1].id, by: c[0].id, shot: true }));
        assert!(got.iter().any(|m| matches!(m, S2C::Shots(l) if l[0] == (c[0].id, Z, FAR))));
        assert_eq!(s.order(), [(c[0].id, 1, 0), (c[1].id, 0, 0)]);
        // the wreck can't shoot or be shot, and flying on doesn't bring it back at once
        let m = Shot { from: FAR, ..shot(&s, c[0].id, Z) };
        s.send(&c[1], C2S::Fire(m));
        assert_eq!((hp(&s, &c[0]), hp(&s, &c[1])), (100, 0));
        s.pose(&c[1], FAR, F_ARMED | F_CRASHED);
        assert_eq!(score(&s, &c[1]).1, 1, "one death only");
        hover(&mut s, &c, 1_000);
        assert_eq!((hp(&s, &c[1]), s.room().vitals()[1].2), (100, V_SAFE));
    }

    #[test]
    fn damage_falls_with_the_distance() {
        assert_eq!([0.0, 100.0, 175.0, 250.0, 900.0].map(gun_damage), [10, 10, 8, 5, 5]);
    }

    #[test]
    fn faster_than_the_guns_can_shoot_does_not_count() {
        let (mut s, c) = fight(2);
        for _ in 0..50 {
            let m = shot(&s, c[1].id, FAR);
            s.send(&c[0], C2S::Fire(m));
        }
        assert_eq!(hp(&s, &c[1]), 50, "a burst of 5 at once at most");
        // held down for 20 s: the heat of the guns allows 28 + 5 per second
        let m = shot(&s, 0, FAR);
        c[1].got();
        for _ in 0..400 {
            s.send(&c[0], C2S::Fire(Shot { t: s.now, ..m }));
            hover(&mut s, &c, 50);
        }
        let n: usize = c[1].got().iter().map(|m| if let S2C::Shots(l) = m { l.len() } else { 0 }).sum();
        assert!((100..=128).contains(&n), "{n}");
    }

    #[test]
    fn impossible_hits_are_refused() {
        let (mut s, c) = fight(3);
        let v = c[1].id;
        let good = shot(&s, v, FAR);
        let bad = [
            ("not where the victim is", Shot { to: [12.0, 0.0, -50.0], ..good }),
            ("shot from elsewhere", Shot { from: [30.0, 0.0, 0.0], ..good }),
            ("backwards", Shot { from: [0.0, 0.0, -3.0], to: [0.0, 0.0, 2.0], victim: v, ..good }),
            ("out of range", Shot { to: [0.0, 0.0, -300.0], ..good }),
            ("seen long ago", Shot { seen: s.now.wrapping_sub(1_500), ..good }),
            ("seen in the future", Shot { seen: s.now.wrapping_add(500), ..good }),
            ("oneself", Shot { victim: c[0].id, to: [0.0, 0.0, -0.1], ..good }),
            ("nobody", Shot { victim: 999, ..good }),
        ];
        for (why, m) in bad {
            hover(&mut s, &c, 500);
            let d = s.now.wrapping_sub(good.t);
            s.send(&c[0], C2S::Fire(Shot { t: m.t.wrapping_add(d), seen: m.seen.wrapping_add(d), ..m }));
            assert!(c.iter().all(|c| hp(&s, c) == 100), "{why}");
        }
        hover(&mut s, &c, 500);
        let m = shot(&s, v, FAR);
        s.send(&c[0], C2S::Fire(m));
        assert_eq!(hp(&s, &c[1]), 90);
        // other modes have no guns
        for mode in 0..3 {
            let mut s = Sim::new(mode);
            let (a, b) = (s.join(1), s.join(2));
            s.pose(&a, Z, 0);
            s.pose(&b, FAR, 0);
            s.run(8_000);
            b.got();
            let m = shot(&s, b.id, FAR);
            s.send(&a, C2S::Fire(m));
            s.run(100);
            assert!(!b.got().iter().any(|m| matches!(m, S2C::Shots(_) | S2C::Hurt { .. })));
        }
    }

    #[test]
    fn a_hit_counts_where_the_shooter_saw_the_victim() {
        let (mut s, c) = fight(2);
        // 40 m/s to the side
        let mut x = 0.0;
        for _ in 0..20 {
            x += 2.0;
            s.pose(&c[0], Z, F_ARMED);
            let epoch = s.room().epoch;
            s.send(&c[1], C2S::State(State { t: s.now, epoch, pos: [x, 0.0, -50.0], vel: [40.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], ..Default::default() }));
            s.run(50);
        }
        let m = Shot { seen: s.now.wrapping_sub(350), ..shot(&s, c[1].id, [x - 12.0, 0.0, -50.0]) };
        s.send(&c[0], C2S::Fire(Shot { seen: s.now, ..m }));
        assert_eq!(hp(&s, &c[1]), 100);
        s.send(&c[0], C2S::Fire(m));
        assert_eq!(hp(&s, &c[1]), 90);
    }

    #[test]
    fn protection_ends_with_time_or_the_first_shot() {
        let (mut s, c) = fight(2);
        let respawn = |s: &mut Sim| {
            s.pose(&c[1], FAR, F_ARMED | F_CRASHED);
            s.run(1_000);
            s.pose(&c[1], FAR, F_ARMED);
            assert_eq!(s.room().vitals()[1], (c[1].id, 100, V_SAFE));
        };
        let hit = |s: &mut Sim| {
            let before = hp(s, &c[1]);
            let m = shot(s, c[1].id, FAR);
            s.send(&c[0], C2S::Fire(m));
            hp(s, &c[1]) < before
        };
        respawn(&mut s);
        hover(&mut s, &c, 1_000);
        assert!(!hit(&mut s));
        hover(&mut s, &c, 2_100);
        assert!(hit(&mut s));
        respawn(&mut s);
        hover(&mut s, &c, 500);
        let m = Shot { from: FAR, ..shot(&s, 0, [0.0, 0.0, -90.0]) };
        s.send(&c[1], C2S::Fire(m));
        assert!(hit(&mut s), "who shoots can be shot");
        // on the pad it lasts, up to 10 s
        respawn(&mut s);
        for i in 0..11 {
            assert_eq!(hit(&mut s), i > 9, "{i} s");
            for _ in 0..20 {
                s.pose(&c[0], Z, F_ARMED);
                s.pose(&c[1], FAR, F_ARMED | F_ON_PAD);
                s.run(50);
            }
        }
        // the menu is no way out of a fight, but nobody is shot there for long
        for _ in 0..140 {
            s.pose(&c[0], Z, F_ARMED);
            s.pose(&c[1], FAR, F_ARMED | F_MENU);
            s.run(50);
            if s.now % 1000 < 50 && hp(&s, &c[1]) > 70 {
                hit(&mut s);
            }
        }
        let left = hp(&s, &c[1]);
        assert!(left <= 80 && !hit(&mut s), "{left}");
    }

    #[test]
    fn a_crash_is_a_kill_only_soon_after_a_hit() {
        let (mut s, c) = fight(2);
        s.pose(&c[1], FAR, F_ARMED | F_CRASHED);
        assert!(c[0].got().contains(&S2C::Kill { victim: c[1].id, by: 0, shot: false }));
        assert_eq!((score(&s, &c[0]), score(&s, &c[1])), ((0, 0), (0, 1)));
        s.run(1_000);
        hover(&mut s, &c, 4_000);
        for (wait, kills) in [(5_000, 1), (7_000, 1)] {
            let m = shot(&s, c[1].id, FAR);
            s.send(&c[0], C2S::Fire(m));
            hover(&mut s, &c, wait);
            s.pose(&c[1], FAR, F_ARMED | F_CRASHED);
            assert_eq!(score(&s, &c[0]).0, kills);
            s.run(1_000);
            hover(&mut s, &c, 4_000);
        }
        // pulling the plug doesn't help either
        let m = shot(&s, c[1].id, FAR);
        s.send(&c[0], C2S::Fire(m));
        s.w.leave(3, c[1].id, &c[1].out, s.now);
        assert_eq!(score(&s, &c[0]).0, 2);
    }

    #[test]
    fn a_round_from_waiting_to_the_vote() {
        let mut s = Sim::new(3);
        let a = s.join(1);
        for _ in 0..30 {
            s.pose(&a, Z, F_ARMED);
            s.run(1_000);
        }
        assert_eq!(s.room().phase, P_WAIT, "nobody to fight with");
        // alone the guns work all the same
        a.got();
        let m = shot(&s, 0, FAR);
        s.send(&a, C2S::Fire(m));
        s.run(50);
        assert!(a.got().iter().any(|m| matches!(m, S2C::Shots(_))));
        let mut c = vec![a, s.join(2)];
        hover(&mut s, &c, 200);
        assert_eq!((s.room().phase, s.room().round), (P_COUNTDOWN, 1));
        let m = shot(&s, c[1].id, FAR);
        s.send(&c[0], C2S::Fire(m));
        assert_eq!(hp(&s, &c[1]), 100, "no damage before the start");
        hover(&mut s, &c, 60_000);
        assert_eq!(s.room().phase, P_RUNNING);
        // a late one gets the whole picture and flies along
        c.push(s.join(3));
        let got = c[2].got();
        assert!(got.iter().any(|m| matches!(m, S2C::Race { round: 1, phase: P_RUNNING, .. })));
        assert!(got.contains(&S2C::Rules { kills: KILL_LIMIT, time: ROUND_MS }));
        assert!(got.iter().any(|m| matches!(m, S2C::Vitals(v) if v.len() == 2)));
        assert!(got.iter().any(|m| matches!(m, S2C::Standings { .. })));
        hover(&mut s, &c, 4_000);
        assert_eq!((s.room().phase, s.order().len()), (P_RUNNING, 3));
        let m = shot(&s, c[2].id, [0.0, 0.0, -100.0]);
        s.send(&c[0], C2S::Fire(m));
        assert_eq!(hp(&s, &c[2]), 90);
        // one kill short of the limit
        s.w.rooms[3].players.get_mut(&c[0].id).unwrap().score.points = KILL_LIMIT - 1;
        s.pose(&c[2], [0.0, 0.0, -100.0], F_CRASHED);
        c[1].got();
        s.run(100);
        assert_eq!(s.room().phase, P_RESULTS);
        let got = c[1].got();
        assert!(got.iter().any(|m| matches!(m, S2C::Standings { list, .. } if list[0].n == KILL_LIMIT)));
        // one vote of three is no majority, but the most there are
        let want = s.room().vote.candidates[1].clone();
        s.send(&c[1], C2S::Vote(1));
        assert_eq!(s.room().epoch, 1);
        hover(&mut s, &c, 14_000);
        assert_eq!((s.room().phase, s.room().epoch), (P_RESULTS, 1));
        hover(&mut s, &c, 2_000);
        assert_eq!((&s.room().vote.current, s.room().epoch), (&want, 2));
        assert_eq!((s.room().round, score(&s, &c[0])), (2, (0, 0)));
    }

    #[test]
    fn time_limit_no_votes_and_a_lone_pilot() {
        let (mut s, mut c) = fight(2);
        hover(&mut s, &c, ROUND_MS);
        assert_eq!(s.room().phase, P_RESULTS);
        hover(&mut s, &c, FIGHT_RESULTS_MS + 200);
        assert_eq!((s.room().phase, s.room().round, s.room().epoch), (P_COUNTDOWN, 2, 1), "same map again");
        hover(&mut s, &c, 6_000);
        let b = c.pop().unwrap();
        s.w.leave(3, b.id, &b.out, s.now);
        hover(&mut s, &c, 15_000);
        assert_eq!(s.room().phase, P_RUNNING, "it may come back");
        hover(&mut s, &c, 6_000);
        assert_eq!(s.room().phase, P_WAIT);
    }
}
