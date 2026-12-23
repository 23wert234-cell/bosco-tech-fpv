//! MINI GAMES: one game at a time and no end to it. The pilots vote for
//! another one whenever they like; scores run on and belong to the pilot, not
//! to a round. What a game reports is checked here, and the ball, the goats
//! and the cars are the server's own.
pub mod arena;
pub mod ball;
pub mod film;
pub mod goats;

use super::*;
use arena::*;

/// length of a whole ribbon, m
pub const RIBBON: f32 = 24.0;
/// a shorter one can't be cut
pub const SHORTEST: f32 = 4.0;
/// a cut one grows again after this, m/s from then on
pub const HEAL_MS: i32 = 3_000;
pub const GROW: f32 = 6.0;
const SAFE_MS: i32 = 3_000;
const LAG_MS: i32 = 1_000;
/// a touch may be this late and still changes what the ball did since
const LATE_MS: i32 = 400;
/// from a goal to the next ball
pub const PAUSE_MS: i32 = 3_500;
/// nobody has touched the ball: it goes back to the middle
const LONELY_MS: i32 = 25_000;
/// an aeroplane or a bad line may leave one team larger for so long
const UNFAIR_MS: i32 = 8_000;
pub const GOAL_POINTS: f64 = 3.0;
pub const PASS_POINTS: f64 = 1.0;
/// goats that come home within this are one drive
const DRIVE_MS: i32 = 12_000;
/// a take ends when nothing has been in the picture for so long
pub const LOST_MS: i32 = 1_500;
/// it is worth more and more, up to three times as much after 20 s
pub const TAKE_S: f32 = 10.0;
pub const TAKE_TOP: f32 = 3.0;

/// How much a second of a take is worth when it is that old.
pub fn take_factor(s: f32) -> f32 {
    (1.0 + s / TAKE_S).min(TAKE_TOP)
}

/// 0..1 for how steadily the camera turns, rad/s.
pub fn steady(turn: f32) -> f32 {
    1.0 - 0.75 * ((turn - 1.2) / 3.0).clamp(0.0, 1.0)
}

/// Angle between two attitudes, rad.
pub fn angle(a: [f32; 4], b: [f32; 4]) -> f32 {
    let d = (0..4).map(|i| a[i] * b[i]).sum::<f32>().abs().min(1.0);
    2.0 * d.acos()
}

/// What a pilot has, also over a short disconnect.
#[derive(Clone, Copy, Default)]
pub struct Points {
    pub(super) score: f64,
    pub(super) best: f64,
    /// cuts in a row, goats of this drive, points of this take
    run: f64,
}

pub struct Mine {
    side: u8,
    joined: u32,
    trail: VecDeque<State>,
    /// where the ribbon may hang: a point every half metre
    path: VecDeque<(u32, P3)>,
    /// its length, which grows from then on
    ribbon: f32,
    heal: u32,
    took_off: Option<u32>,
    rate: Bucket,
    touch: u8,
    run_at: u32,
    /// s
    take: f32,
}

impl Mine {
    pub fn new(now: u32) -> Mine {
        Mine {
            side: 0,
            joined: now,
            trail: VecDeque::new(),
            path: VecDeque::new(),
            ribbon: 0.0,
            heal: now,
            took_off: None,
            rate: Bucket { left: 10.0, at: now },
            touch: 0,
            run_at: now,
            take: 0.0,
        }
    }

    fn length(&self, now: u32) -> f32 {
        (self.ribbon + since(now, self.heal).max(0) as f32 / 1000.0 * GROW).min(RIBBON)
    }

    /// Where it was at `t`; a little beyond the last pose straight on.
    fn at(&self, t: u32) -> Option<P3> {
        let Some(i) = self.trail.iter().rposition(|s| since(t, s.t) >= 0) else { return self.trail.front().map(|s| s.pos) };
        let a = &self.trail[i];
        let ms = since(t, a.t) as f32;
        Some(match self.trail.get(i + 1) {
            Some(b) => add(a.pos, sub(b.pos, a.pos), ms / since(b.t, a.t).max(1) as f32),
            None => add(a.pos, a.vel, ms.min(250.0) / 1000.0),
        })
    }

    /// The ribbon behind the pose of `t`: how far back it passes `p`, and how
    /// close.
    fn along(&self, t: u32, p: P3) -> Option<(f32, f32)> {
        let mut last = self.at(t)?;
        let (mut gone, mut best) = (0.0, (0.0, f32::MAX));
        for (_, q) in self.path.iter().rev().filter(|x| since(t, x.0) > 0) {
            let d = sub(*q, last);
            let l = len(d);
            if l > 1e-3 {
                let u = (dot(sub(p, last), d) / (l * l)).clamp(0.0, 1.0);
                let off = dist(add(last, d, u), p);
                if off < best.1 {
                    best = (gone + l * u, off);
                }
            }
            gone += l;
            last = *q;
            if gone > RIBBON + 2.0 {
                break;
            }
        }
        (best.1 < f32::MAX).then_some(best)
    }
}

pub struct Mini {
    /// where, and by that which game
    pub here: &'static Arena,
    /// how often each game has been voted for: its places take turns
    tours: [u8; GAMES],
    votes: BTreeMap<u16, u8>,
    ball: ball::Ball,
    /// clock of `ball`
    ball_at: u32,
    /// the ball at the start of each step, oldest first
    was: VecDeque<(u32, ball::Ball)>,
    touches: VecDeque<(u16, Touch)>,
    /// the last ones who had it, newest last
    had: Vec<(u16, u8, u32)>,
    serve: u8,
    pause: Option<u32>,
    pub goals: [u32; 2],
    unfair: Option<u32>,
    flock: goats::Flock,
    flock_at: u32,
    told: u32,
    rng: u64,
}

impl Mini {
    pub fn new(seed: u64) -> Mini {
        Mini {
            here: &ARENAS[0],
            tours: [0; GAMES],
            votes: BTreeMap::new(),
            ball: ball::Ball::kickoff(),
            ball_at: 0,
            was: VecDeque::new(),
            touches: VecDeque::new(),
            had: Vec::new(),
            serve: 0,
            pause: None,
            goals: [0; 2],
            unfair: None,
            flock: goats::Flock::new(seed as u32),
            flock_at: 0,
            told: 0,
            rng: seed | 1,
        }
    }

    /// Nothing has happened yet in this game.
    fn fresh(&mut self, now: u32) {
        self.goals = [0; 2];
        self.unfair = None;
        self.kickoff(now);
        self.rng = self.rng.wrapping_mul(6364136223846793005).wrapping_add(now as u64 | 1);
        self.flock = goats::Flock::new((self.rng >> 32) as u32);
        (self.flock_at, self.told) = (now, now);
    }

    fn kickoff(&mut self, now: u32) {
        (self.ball, self.ball_at, self.pause) = (ball::Ball::kickoff(), now, None);
        self.was.clear();
        self.touches.clear();
        self.had.clear();
        self.serve = self.serve.wrapping_add(1);
    }

    /// Flies the ball up to `now`; the goal it is in, if any.
    fn fly(&mut self, now: u32) -> Option<u8> {
        let pitch = self.here.pitch()?;
        while since(now, self.ball_at) >= ball::STEP as i32 {
            self.was.push_back((self.ball_at, self.ball));
            if self.was.len() as i32 > LATE_MS / ball::STEP as i32 {
                self.was.pop_front();
            }
            let end = self.ball_at.wrapping_add(ball::STEP);
            for (_, t) in self.touches.iter().filter(|(_, t)| since(t.t, self.ball_at) >= 0 && since(t.t, end) < 0) {
                self.ball.kick(t.ball, t.pos, t.vel);
            }
            self.ball.step(pitch);
            self.ball_at = end;
            if self.pause.is_none() {
                if let Some(g) = self.ball.goal(pitch) {
                    return Some(g);
                }
            }
        }
        while self.touches.front().is_some_and(|t| since(now, t.1.t) > 2 * LATE_MS) {
            self.touches.pop_front();
        }
        None
    }

    /// The ball flies again from the moment of a touch that came late.
    fn rewind(&mut self, t: u32) {
        while let Some(&(at, b)) = self.was.back().filter(|w| since(w.0.wrapping_add(ball::STEP), t) > 0) {
            (self.ball_at, self.ball) = (at, b);
            self.was.pop_back();
        }
    }
}

impl World {
    /// The mini games begin with this one.
    #[allow(dead_code)]
    pub fn on_game(self, game: u8) -> World {
        self.on_arena(of_game(game, 0))
    }

    pub fn on_arena(mut self, a: &'static Arena) -> World {
        let r = &mut self.rooms[MINI as usize];
        r.mini.here = a;
        r.vote.current = a.name.into();
        self
    }
}

impl Room {
    pub(super) fn game_msg(&self) -> S2C {
        let mut votes = vec![0u8; GAMES];
        for &v in self.mini.votes.values() {
            votes[v as usize] += 1;
        }
        S2C::Game { game: self.game(), votes }
    }

    fn game(&self) -> u8 {
        self.mini.here.game
    }

    /// The first pilot is there: nothing is left of those before.
    pub(super) fn mini_open(&mut self, now: u32) {
        self.seats.clear();
        self.mini.votes.clear();
        self.mini.fresh(now);
        (self.phase, self.since, self.blast_seq) = (P_RUNNING, now, 0);
    }

    /// All that somebody new has to know, and the place on a side.
    pub(super) fn mini_join(&mut self, id: u16, now: u32) {
        self.players.get_mut(&id).unwrap().mine = Mine::new(now);
        self.pick_side(id);
        let out = self.players[&id].out.clone();
        out.send(&self.game_msg());
        self.all(&self.scores_msg(now));
        if self.game() == BALL {
            out.send(&self.ball_msg());
        }
        if self.bots.any() {
            out.send(&self.bots_msg());
        }
    }

    /// The smaller team, or the pen with the fewest owners.
    fn pick_side(&mut self, id: u16) {
        let n = match self.game() {
            BALL => 2,
            GOATS => PENS,
            _ => 1,
        };
        // people are shared out evenly, not only pilots
        let person = self.players[&id].bot.is_none();
        let count = |s: u8| {
            let there = || self.players.iter().filter(|(i, p)| **i != id && p.mine.side == s);
            (there().filter(|p| person && p.1.bot.is_none()).count(), there().count())
        };
        // in the order in which neighbours are far apart
        let side = (0..n).map(|i| if n == PENS { [0, 4, 2, 6, 1, 5, 3, 7][i as usize] } else { i }).min_by_key(|&s| count(s));
        self.players.get_mut(&id).unwrap().mine.side = side.unwrap_or(0);
    }

    pub(super) fn mini_left(&mut self, id: u16, now: u32) {
        self.mini.votes.remove(&id);
        self.mini.had.retain(|h| h.0 != id);
        // the others may be a majority now
        if self.people() > 0 {
            self.count_votes(now);
        }
    }

    pub(super) fn mini_vote(&mut self, id: u16, game: u8, now: u32) {
        if game as usize >= GAMES || self.players.get(&id).is_none_or(|p| p.bot.is_some()) {
            return;
        }
        // a vote for what is on takes the last one back
        if game == self.game() {
            self.mini.votes.remove(&id);
        } else {
            self.mini.votes.insert(id, game);
        }
        self.count_votes(now);
    }

    fn count_votes(&mut self, now: u32) {
        let S2C::Game { votes, .. } = self.game_msg() else { return };
        let need = needed_votes(self.people());
        match votes.iter().position(|&v| v as usize >= need) {
            Some(g) => self.set_game(g as u8, now),
            None => self.all(&self.game_msg()),
        }
    }

    fn set_game(&mut self, game: u8, now: u32) {
        self.mini.votes.clear();
        let k = &mut self.mini.tours[game as usize];
        self.mini.here = of_game(game, *k as usize);
        *k = k.wrapping_add(1);
        self.vote.current = self.mini.here.name.into();
        self.mini.fresh(now);
        // before the map, so that every game knows what it loads
        self.all(&self.game_msg());
        self.change_map(now);
        self.phase = P_RUNNING;
        for p in self.players.values_mut() {
            p.mine = Mine { side: u8::MAX, ..Mine::new(now) };
        }
        for id in self.players.keys().copied().collect::<Vec<_>>() {
            self.pick_side(id);
        }
        self.all(&self.scores_msg(now));
    }

    fn scores_msg(&self, now: u32) -> S2C {
        let g = self.game();
        let mut v: Vec<Tally> = self
            .players
            .iter()
            .map(|(&id, p)| Tally {
                id,
                side: p.mine.side,
                score: p.score.mini.score as u32,
                best: p.score.mini.best as u32,
                value: if g == arena::RIBBON { (p.mine.length(now) * 10.0) as u16 } else { p.score.mini.run as u16 },
            })
            .collect();
        v.sort_by_key(|t| (u32::MAX - t.score, u32::MAX - t.best, t.id));
        S2C::Scores(v)
    }

    fn ball_msg(&self) -> S2C {
        let m = &self.mini;
        S2C::Ball(BallMsg {
            t: m.ball_at,
            serve: m.serve,
            pause: m.pause.is_some() as u8,
            goals: m.goals,
            pos: m.ball.pos,
            vel: m.ball.vel,
            spin: m.ball.spin,
            acks: self.players.iter().filter(|p| p.1.mine.touch != 0).map(|(&id, p)| (id, p.mine.touch)).collect(),
        })
    }

    /// In the air and not just begun.
    fn plays(p: &Player, now: u32) -> bool {
        p.state.is_some_and(|s| s.flags & (F_CRASHED | F_ON_PAD | F_MENU) == 0 && since(now, s.t) < LAG_MS)
    }

    pub(super) fn mini_state(&mut self, id: u16, s: State, now: u32) {
        let (game, start) = (self.game(), self.since);
        let s = self.mini.here.state(s);
        let Some(p) = self.players.get_mut(&id) else { return };
        let m = &mut p.mine;
        let last = m.trail.back().copied();
        let grounded = s.flags & (F_CRASHED | F_ON_PAD) != 0;
        let leap = last.is_none_or(|l| l.jump != s.jump || dist(l.pos, s.pos) > 6.0 + 0.09 * since(s.t, l.t) as f32);
        if leap || grounded {
            m.trail.clear();
            m.path.clear();
            // without wind there is no ribbon
            (m.ribbon, m.heal) = (0.0, now);
            m.took_off = None;
        }
        m.trail.push_back(s);
        while m.trail.len() > 90 || since(s.t, m.trail[0].t) > LAG_MS + 300 {
            m.trail.pop_front();
        }
        if !grounded && m.took_off.is_none() {
            m.took_off = Some(now);
        }
        if m.path.back().is_none_or(|q| dist(q.1, s.pos) > 0.5) {
            m.path.push_back((s.t, s.pos));
            if m.path.len() > 256 {
                m.path.pop_front();
            }
        }
        let crash = s.flags & F_CRASHED != 0 && last.is_some_and(|l| l.flags & F_CRASHED == 0);
        if crash && game == arena::RIBBON {
            // the series is over
            p.score.mini.run = 0.0;
            self.dirty = true;
        }
        if let (DRIFT | BIKES, false, Some(l)) = (game, leap, last) {
            self.film(id, l, s, since(s.t, start));
        }
    }

    /// A pilot films from the pose `a` to `b`.
    fn film(&mut self, id: u16, a: State, b: State, ms: i32) {
        let game = self.game();
        let (Some(c), Some(p)) = (self.mini.here.course(), self.players.get_mut(&id)) else { return };
        let dt = since(b.t, a.t).min(250) as f32 / 1000.0;
        let on = b.flags & (F_CRASHED | F_ON_PAD | F_MENU) == 0;
        let tilt = tilt(p.craft[0], p.craft[10]);
        let got = film::picture(game, c, b.pos, b.rot, tilt, ms).filter(|_| on);
        let (m, s) = (&mut p.mine, &mut p.score.mini);
        match got {
            Some((_, _, rate)) => {
                let turn = angle(a.rot, b.rot) / (since(b.t, a.t).max(1) as f32 / 1000.0);
                let pts = (rate * steady(turn) * take_factor(m.take) * dt) as f64;
                m.take = (m.take + dt).min(1000.0);
                m.run_at = b.t;
                s.score += pts;
                s.run += pts;
                s.best = s.best.max(s.run);
                self.dirty = true;
            }
            None if s.run > 0.0 && since(b.t, m.run_at) > LOST_MS => {
                (s.run, m.take) = (0.0, 0.0);
                self.dirty = true;
            }
            None => {}
        }
    }

    pub(super) fn on_cut(&mut self, id: u16, t: u32, victim: u16, seen: u32, at: P3, now: u32) {
        if self.game() != arena::RIBBON || id == victim {
            return;
        }
        let near = |x: u32| (-100..=LAG_MS).contains(&since(now, x));
        let Some(p) = self.players.get_mut(&id).filter(|p| Self::plays(p, now)) else { return };
        let v = p.state.map_or(0.0, |s| len(s.vel));
        if !p.mine.rate.take(now, 4.0, 4.0) || !near(t) || !near(seen) || p.mine.at(t).is_none_or(|x| dist(x, at) > 2.5 + 0.08 * v) {
            return;
        }
        let Some(o) = self.players.get_mut(&victim).filter(|p| Self::plays(p, now)) else { return };
        let long = o.mine.length(now);
        let safe = o.mine.took_off.is_none_or(|t| since(now, t) < SAFE_MS);
        let slack = 2.0 + 0.05 * o.state.map_or(0.0, |s| len(s.vel));
        let Some((along, _)) = o.mine.along(seen, at).filter(|x| x.1 < slack && x.0 < long + 2.0) else { return };
        if safe || long < SHORTEST {
            return;
        }
        // what is left of it
        let left = along.clamp(1.0, long);
        (o.mine.ribbon, o.mine.heal) = (left, now.wrapping_add(HEAL_MS as u32));
        o.score.mini.run = 0.0;
        let s = &mut self.players.get_mut(&id).unwrap().score.mini;
        s.score += 1.0;
        s.run += 1.0;
        s.best = s.best.max(s.run);
        let n = s.run as u16;
        self.dirty = true;
        // a series of n; the length that is left is in the scores
        self.all(&S2C::Event { what: E_CUT, who: id, whom: victim, at, n });
        self.all(&self.scores_msg(now));
    }

    pub(super) fn on_touch(&mut self, id: u16, t: Touch, now: u32) {
        if self.game() != BALL {
            return;
        }
        let Some(p) = self.players.get_mut(&id).filter(|p| p.craft[0] < FIRST_PLANE && Self::plays(p, now)) else { return };
        let fresh = t.n != 0 && t.n != p.mine.touch;
        if !fresh || !p.mine.rate.take(now, 9.0, 9.0) {
            return;
        }
        let ago = since(now, t.t);
        let v = p.mine.trail.back().map_or([0.0; 3], |s| s.vel);
        let here = p.mine.at(t.t).is_some_and(|x| dist(x, t.pos) < 2.0 + 0.08 * len(v));
        let side = p.mine.side;
        // the ball as it was then; both saw it about there
        let b = &self.mini;
        let then = b.was.iter().rev().find(|w| since(t.t, w.0) >= 0).map_or(b.ball, |w| w.1);
        let known = ago <= LATE_MS && (b.was.front().is_none_or(|w| since(t.t, w.0) >= 0));
        let slack = 2.0 + 0.12 * len(then.vel);
        if !(-60..=LATE_MS).contains(&ago) || b.pause.is_some() || !known || !here || !(dist(t.vel, v) <= 14.0) {
            return;
        }
        if !(dist(t.ball, t.pos) <= ball::R + 1.3 && dist(then.pos, t.ball) <= slack) {
            return;
        }
        let m = &mut self.mini;
        // not into the future of the ball
        let t = Touch { t: if since(t.t, m.ball_at) > 0 { m.ball_at } else { t.t }, ..t };
        m.rewind(t.t);
        let i = m.touches.iter().position(|x| since(x.1.t, t.t) > 0).unwrap_or(m.touches.len());
        m.touches.insert(i, (id, t));
        if m.touches.len() > 256 {
            m.touches.pop_front();
        }
        m.had.retain(|h| h.0 != id);
        m.had.push((id, side, now));
        if m.had.len() > 6 {
            m.had.remove(0);
        }
        self.players.get_mut(&id).unwrap().mine.touch = t.n;
        self.ball_flies(now);
    }

    fn ball_flies(&mut self, now: u32) {
        if let Some(g) = self.mini.fly(now) {
            self.goal(1 - g, now);
            self.mini.fly(now);
        }
    }

    fn goal(&mut self, team: u8, now: u32) {
        let m = &mut self.mini;
        m.goals[team as usize] = m.goals[team as usize].saturating_add(1);
        m.pause = Some(now);
        let own: Vec<u16> = m.had.iter().rev().filter(|h| h.1 == team && since(now, h.2) < 12_000).map(|h| h.0).collect();
        // nobody of the team had it: the other one did it to itself
        let (who, whom) = match own.first() {
            Some(&w) => (w, own.get(1).copied().unwrap_or(0)),
            None => (0, m.had.last().map_or(0, |h| h.0)),
        };
        let at = m.ball.pos;
        if let Some(p) = self.players.get_mut(&who) {
            p.score.mini.score += GOAL_POINTS;
            p.score.mini.best += 1.0;
        }
        if let Some(p) = self.players.get_mut(&whom).filter(|_| who != 0) {
            p.score.mini.score += PASS_POINTS;
        }
        self.dirty = true;
        self.all(&S2C::Event { what: E_GOAL, who, whom, at, n: team as u16 });
    }

    /// One pilot changes sides when a team has two more. It is the bot or the
    /// pilot who came last.
    fn balance(&mut self, now: u32, at_once: bool) {
        let n = [0, 1].map(|s| self.players.values().filter(|p| p.mine.side == s).count() as i32);
        // people are shared out first, then bots fill up
        let p = [0, 1].map(|s| self.players.values().filter(|p| p.mine.side == s && p.bot.is_none()).count() as i32);
        let (d, bots) = if (n[0] - n[1]).abs() >= 2 { (n[0] - n[1], true) } else { (p[0] - p[1], false) };
        if d.abs() < 2 {
            self.mini.unfair = None;
            return;
        }
        let from = (d < 0) as u8;
        // nobody minds a bot that does
        let bot = bots && self.players.values().any(|p| p.mine.side == from && p.bot.is_some());
        if !at_once && !bot && since(now, *self.mini.unfair.get_or_insert(now)) < UNFAIR_MS {
            return;
        }
        self.mini.unfair = None;
        let last = |bot: bool| {
            let all = self.players.iter().filter(move |(_, p)| p.mine.side == from && p.bot.is_some() == bot);
            all.min_by_key(|x| (since(now, x.1.mine.joined), *x.0)).map(|x| *x.0)
        };
        let mv = if bots { last(true).or_else(|| last(false)) } else { last(false) };
        if let Some(p) = mv.and_then(|id| self.players.get_mut(&id)) {
            p.mine.side = 1 - from;
        }
        if !bots {
            // a bot goes the other way
            let other = 1 - from;
            let b = self.players.iter().filter(|(_, p)| p.mine.side == other && p.bot.is_some()).map(|x| *x.0).next();
            if let Some(p) = b.and_then(|id| self.players.get_mut(&id)) {
                p.mine.side = from;
            }
        }
        self.dirty = true;
    }

    fn herd(&mut self, now: u32) {
        let drones: Vec<P3> = self.players.values().filter(|p| Self::plays(p, now)).filter_map(|p| p.mine.trail.back().map(|s| s.pos)).collect();
        let mut open = [false; PENS as usize];
        self.players.values().for_each(|p| open[(p.mine.side % PENS) as usize] = true);
        let Some(pens) = self.mini.here.pens() else { return };
        self.mini.flock.fill(self.players.len());
        let dt = since(now, self.mini.flock_at).clamp(0, 100) as f32 / 1000.0;
        self.mini.flock_at = now;
        for (pen, at) in self.mini.flock.step(pens, dt, &drones, open) {
            // the owner who is nearest drove it there
            let d = |p: &Player| p.mine.trail.back().map_or(f32::MAX, |s| dist(s.pos, at));
            let owners = self.players.iter().filter(|(_, p)| p.mine.side == pen);
            let Some(id) = owners.min_by(|a, b| d(a.1).total_cmp(&d(b.1))).map(|x| *x.0) else { continue };
            let p = self.players.get_mut(&id).unwrap();
            let s = &mut p.score.mini;
            s.run = if since(now, p.mine.run_at) < DRIVE_MS { s.run + 1.0 } else { 1.0 };
            p.mine.run_at = now;
            s.score += 1.0;
            s.best = s.best.max(s.run);
            let n = s.run as u16;
            self.dirty = true;
            self.all(&S2C::Event { what: E_GOAT, who: id, whom: pen as u16, at, n });
        }
        if since(now, self.mini.told) >= 100 {
            self.mini.told = now;
            let cm = |x: f32| (x * 100.0) as i16;
            let list = self.mini.flock.goats.iter().map(|g| GoatMsg {
                x: cm(g.x),
                z: cm(g.z),
                yaw: (g.yaw / std::f32::consts::TAU * 256.0) as i32 as u8,
                state: if g.home.is_some() { 2 } else { (g.vx.hypot(g.vz) > 1.8) as u8 },
            });
            let m = S2C::Goats { t: now, list: list.collect() };
            self.all(&m);
        }
    }

    pub(super) fn mini_tick(&mut self, now: u32) {
        self.fill_up(now);
        match self.game() {
            BALL => {
                // the program hung, or the room was empty
                if since(now, self.mini.ball_at) > 1_000 {
                    self.mini.ball_at = now;
                    self.mini.was.clear();
                }
                self.ball_flies(now);
                let m = &mut self.mini;
                if m.pause.is_some_and(|t| since(now, t) > PAUSE_MS) {
                    m.kickoff(now);
                    self.balance(now, true);
                } else if m.pause.is_none() && dist(m.ball.pos, ball::Ball::kickoff().pos) > 3.0 {
                    let last = m.had.last().map(|h| h.2);
                    if last.is_none_or(|t| since(now, t) > LONELY_MS) && len(m.ball.vel) < 1.0 {
                        m.kickoff(now);
                    }
                }
                self.balance(now, false);
                self.all(&self.ball_msg());
            }
            GOATS => self.herd(now),
            _ => {}
        }
        if self.dirty && since(now, self.standings_at) >= 250 {
            (self.dirty, self.standings_at) = (false, now);
            self.all(&self.scores_msg(now));
        }
    }
}

#[cfg(test)]
mod tests;
