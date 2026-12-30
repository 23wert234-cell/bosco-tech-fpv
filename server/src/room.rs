//! Game state: rooms, pilots, races and blasts. No sockets here; every call
//! gets the server clock, so tests can run it in no time.
//!
//! The game includes this file too, for its offline Dogfight: hence the paths.
#[path = "room/bots.rs"]
mod bots;
#[path = "room/checks.rs"]
pub mod checks;
#[path = "room/dogfight.rs"]
mod dogfight;
#[path = "envelope.rs"]
pub mod envelope;
#[path = "room/legacy.rs"]
mod legacy;
#[path = "room/mini/mod.rs"]
pub mod mini;

use super::proto;
use super::proto::*;
use super::solid::{self, Solid};
use super::votes::{needed_votes, VoteState};
use std::collections::{BTreeMap, VecDeque};
use std::net::{Shutdown, TcpStream};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

pub const MAX_PLAYERS: usize = 32;
const MAX_QUEUE: usize = 1024;
const MAX_BLASTS: usize = 512;
/// a race waits this long for pilots who are still loading the map
const WAIT_MS: i32 = 20_000;
const COUNTDOWN_MS: u32 = 5_000;
const RESULTS_MS: u32 = 10_000;
/// others may still finish this long after the winner
const AFTER_WINNER_MS: i32 = 60_000;
const MAX_RACE_MS: i32 = 600_000;
/// a pilot who lost the connection keeps the standing this long
const SEAT_MS: i32 = 60_000;
const MIN_GATE_MS: i32 = 150;
const HIT_R: f32 = 8.0;
const TARGET_RESPAWN_MS: i32 = 10_000;

/// a - b on the wrapping clock
pub fn since(a: u32, b: u32) -> i32 {
    a.wrapping_sub(b) as i32
}

pub type Msg = Arc<[u8]>;
/// WebSocket opcode of a protocol message; others are control frames
pub const DATA: u8 = 2;

#[derive(Default)]
struct Queue {
    msgs: VecDeque<(u8, Msg)>,
    /// poses are replaced, not queued
    states: Option<Msg>,
    closed: bool,
}

/// What waits to be written to one client.
#[derive(Default)]
pub struct Out {
    q: Mutex<Queue>,
    cv: Condvar,
    sock: Option<TcpStream>,
}

impl Out {
    pub fn new(sock: TcpStream) -> Out {
        Out { sock: Some(sock), ..Out::default() }
    }

    /// for pilots who poll
    fn nobody() -> Out {
        Out { q: Mutex::new(Queue { closed: true, ..Queue::default() }), ..Out::default() }
    }

    pub fn push(&self, op: u8, m: Msg) {
        let mut q = self.q.lock().unwrap();
        if q.closed {
            return;
        }
        if q.msgs.len() >= MAX_QUEUE {
            // hopelessly behind; the shutdown also ends a blocked write
            q.closed = true;
            q.msgs.clear();
            if let Some(s) = &self.sock {
                let _ = s.shutdown(Shutdown::Both);
            }
        } else {
            q.msgs.push_back((op, m));
        }
        self.cv.notify_one();
    }

    pub fn send(&self, m: &S2C) {
        self.push(DATA, m.encode().into());
    }

    fn states(&self, m: &Msg) {
        self.q.lock().unwrap().states = Some(m.clone());
        self.cv.notify_one();
    }

    /// what is queued is still written
    pub fn close(&self) {
        self.q.lock().unwrap().closed = true;
        self.cv.notify_one();
    }

    /// What there is to write, without waiting.
    #[allow(dead_code)]
    pub fn now(&self) -> Vec<Msg> {
        let mut q = self.q.lock().unwrap();
        let mut v: Vec<Msg> = q.msgs.drain(..).map(|m| m.1).collect();
        v.extend(q.states.take());
        v
    }

    /// Everything to write next, waiting for it; None when closed.
    pub fn take(&self) -> Option<Vec<(u8, Msg)>> {
        let mut q = self.q.lock().unwrap();
        loop {
            let mut v: Vec<(u8, Msg)> = q.msgs.drain(..).collect();
            v.extend(q.states.take().map(|m| (DATA, m)));
            if !v.is_empty() {
                return Some(v);
            }
            if q.closed {
                return None;
            }
            q = self.cv.wait_timeout(q, Duration::from_secs(5)).unwrap().0;
        }
    }
}

/// Token bucket.
#[derive(Clone, Copy)]
struct Bucket {
    left: f32,
    at: u32,
}
impl Bucket {
    fn take(&mut self, now: u32, per_s: f32, burst: f32) -> bool {
        self.left = (self.left + since(now, self.at).max(0) as f32 * per_s / 1000.0).min(burst);
        self.at = now;
        let ok = self.left >= 1.0;
        if ok {
            self.left -= 1.0;
        }
        ok
    }
}

/// What a pilot keeps over a short disconnect.
#[derive(Clone, Copy, Default)]
struct Score {
    gate: u8,
    /// server clock at the last gate
    gate_at: u32,
    penalty: u32,
    /// gates of the course as this client counts them
    total: u8,
    finished: bool,
    /// Dogfight: kills
    points: u16,
    deaths: u16,
    mini: mini::Points,
}

struct Player {
    key: u64,
    name: String,
    craft: Craft,
    /// the guns it wants; those it has are in `fight`
    arms: Arms,
    out: Arc<Out>,
    state: Option<State>,
    fresh: bool,
    /// a bot that another game flies from now on, and nothing of it came yet
    anew: bool,
    score: Score,
    /// was in this very race before its connection was lost
    back: bool,
    ping: u16,
    /// caught by a blast or blown up at
    down: Option<u32>,
    b_state: Bucket,
    b_msg: Bucket,
    b_chat: Bucket,
    b_blast: Bucket,
    b_all: Bucket,
    old: Option<legacy::Old>,
    fight: dogfight::Fight,
    mine: mini::Mine,
    /// a bot, and its level
    bot: Option<u8>,
    caps: u8,
    motion: envelope::Motion,
    told_faults: [u32; envelope::FAULTS.len()],
}

impl Player {
    fn new(key: u64, name: String, craft: Craft, out: Arc<Out>, now: u32) -> Player {
        let b = |n: f32| Bucket { left: n, at: now };
        Player {
            key,
            name,
            craft,
            arms: [0; 2],
            out,
            state: None,
            fresh: false,
            anew: false,
            score: Score::default(),
            back: false,
            ping: 0,
            down: None,
            b_state: b(30.0),
            b_msg: b(20.0),
            b_chat: b(3.0),
            b_blast: b(2.0),
            b_all: b(400.0),
            old: None,
            fight: dogfight::Fight::new(now, 0),
            mine: mini::Mine::new(now),
            bot: None,
            caps: 0,
            motion: envelope::Motion::default(),
            told_faults: Default::default(),
        }
    }
}

struct Blast {
    seq: u64,
    id: u16,
    old_id: u32,
    pos: [f32; 3],
    look: Look,
}

struct Seat {
    key: u64,
    id: u16,
    score: Score,
    left: u32,
    round: u8,
    epoch: u8,
}

pub struct Room {
    mode: u8,
    pub epoch: u8,
    since: u32,
    pub vote: VoteState,
    players: BTreeMap<u16, Player>,
    seats: Vec<Seat>,
    pub round: u8,
    pub phase: u8,
    pub at: u32,
    first_finish: Option<u32>,
    blasts: VecDeque<Blast>,
    blast_seq: u64,
    target_dead: [Option<u32>; TARGETS as usize],
    dirty: bool,
    standings_at: u32,
    // Dogfight
    shots: Vec<(u16, [f32; 3], [f32; 3])>,
    told_vitals: Vec<(u16, u8, u8)>,
    alone: Option<u32>,
    bots: bots::Bots,
    pub mini: mini::Mini,
    checks: checks::Checks,
}

impl Room {
    fn new(mode: u8, seed: u64) -> Room {
        Room {
            mode,
            epoch: 1,
            since: 0,
            vote: VoteState::new(seed.wrapping_add(mode as u64 * 7919), mode),
            players: BTreeMap::new(),
            seats: Vec::new(),
            round: 0,
            phase: P_WAIT,
            at: 0,
            first_finish: None,
            blasts: VecDeque::new(),
            blast_seq: 0,
            target_dead: [None; TARGETS as usize],
            dirty: false,
            standings_at: 0,
            shots: Vec::new(),
            told_vitals: Vec::new(),
            alone: None,
            bots: bots::Bots::new(seed),
            mini: mini::Mini::new(seed),
            checks: checks::Checks::default(),
        }
    }

    fn all(&self, m: &S2C) {
        let m: Msg = m.encode().into();
        for p in self.players.values() {
            p.out.push(DATA, m.clone());
        }
    }

    fn player_msg(id: u16, p: &Player) -> S2C {
        S2C::Player { id, name: p.name.clone(), craft: p.craft, arms: Some([p.fight.gun, p.arms[1]]) }
    }

    /// Tells everybody how a pilot looks now.
    fn tell_player(&self, id: u16) {
        if let Some(p) = self.players.get(&id) {
            self.all(&Self::player_msg(id, p));
        }
    }

    /// Pilots without the bots, who have no vote and keep no room open.
    fn people(&self) -> usize {
        self.players.values().filter(|p| p.bot.is_none()).count()
    }

    fn map_msg(&self) -> S2C {
        let n = self.people();
        S2C::Map {
            epoch: self.epoch,
            since: self.since,
            current: self.vote.current.clone(),
            candidates: self.vote.candidates.clone(),
            votes: self.vote.counts(),
            online: n as u8,
            needed: needed_votes(n) as u8,
        }
    }

    fn race_msg(&self) -> S2C {
        S2C::Race { round: self.round, phase: self.phase, at: self.at }
    }

    /// Finished first by time, then by gates and the time at the last one.
    pub fn standings(&self) -> Vec<Standing> {
        let mut v: Vec<Standing> = self
            .players
            .iter()
            .filter(|(_, p)| self.mode != 0 || p.old.is_none())
            .filter(|(_, p)| p.state.is_some() || p.score.gate > 0 || p.score.points > 0 || p.score.deaths > 0)
            .map(|(&id, p)| Standing {
                id,
                n: if self.mode >= 2 { p.score.points } else { p.score.gate as u16 },
                flags: p.score.finished as u8,
                time: if self.mode == 3 {
                    p.score.deaths as u32
                } else if p.score.gate > 0 { since(p.score.gate_at, self.at).max(0) as u32 + p.score.penalty } else { 0 },
            })
            .collect();
        v.sort_by_key(|s| if s.flags & 1 != 0 { (0, 0, s.time, s.id) } else { (1, u16::MAX - s.n, s.time, s.id) });
        v
    }

    fn set_phase(&mut self, phase: u8, at: u32) {
        (self.phase, self.at) = (phase, at);
        self.all(&self.race_msg());
    }

    fn new_round(&mut self, now: u32) {
        self.round = self.round.wrapping_add(1);
        self.first_finish = None;
        for p in self.players.values_mut() {
            p.score = Score { total: p.score.total, ..Score::default() };
        }
        self.dirty = true;
        // everybody starts anew
        self.equip_all();
        self.set_phase(P_COUNTDOWN, now.wrapping_add(COUNTDOWN_MS));
    }

    fn change_map(&mut self, now: u32) {
        self.epoch = self.epoch.wrapping_add(1);
        self.since = now;
        self.blasts.clear();
        self.target_dead = [None; TARGETS as usize];
        self.seats.clear();
        for p in self.players.values_mut() {
            (p.state, p.fresh, p.down, p.score) = (None, false, None, Score::default());
            p.fight = dogfight::Fight::new(now, p.fight.gun);
            p.motion.forget();
        }
        self.equip_all();
        self.all(&self.map_msg());
        self.dirty = true;
        self.shots.clear();
        if matches!(self.mode, 0 | 3) {
            self.set_phase(P_WAIT, now);
        }
    }

    /// the gate count most pilots agree on
    fn course_len(&self) -> u8 {
        let mut n: BTreeMap<u8, usize> = BTreeMap::new();
        for p in self.players.values().filter(|p| p.score.total > 0) {
            *n.entry(p.score.total).or_default() += 1;
        }
        n.into_iter().max_by_key(|&(_, c)| c).map_or(0, |(t, _)| t)
    }

    /// those who take part in the race
    fn racers(&self) -> impl Iterator<Item = &Player> {
        self.players.values().filter(|p| p.old.is_none())
    }

    fn tick(&mut self, now: u32, tick: u32) {
        self.drop_old(now);
        if self.players.is_empty() {
            self.forget_solid();
            return;
        }
        self.load_solid();
        self.log_checks(now);
        let list: Vec<(u16, State)> = self
            .players
            .iter_mut()
            .filter_map(|(&id, p)| if std::mem::take(&mut p.fresh) { p.state.map(|s| (id, s)) } else { None })
            .collect();
        if !list.is_empty() {
            let m: Msg = S2C::States { now, list }.encode().into();
            for p in self.players.values() {
                // a long round trip means a full line: send less often
                if p.ping < 800 || tick % 4 == 0 {
                    p.out.states(&m);
                }
            }
        }
        if tick % 60 == 0 {
            self.all(&S2C::Pings(self.players.iter().map(|(&id, p)| (id, p.ping)).collect()));
            self.seats.retain(|s| since(now, s.left) < SEAT_MS);
        }
        if self.mode == 0 {
            self.race(now);
        } else if self.mode == 3 {
            self.fight(now);
        } else if self.mode == MINI {
            self.mini_tick(now);
            // it has standings of its own
            return;
        }
        if self.dirty && since(now, self.standings_at) >= 200 {
            self.dirty = false;
            self.standings_at = now;
            if self.mode != 1 {
                self.all(&S2C::Standings { round: self.round, list: self.standings() });
            }
        }
    }

    fn race(&mut self, now: u32) {
        let ready = self.racers().filter(|p| p.state.is_some()).count();
        match self.phase {
            P_WAIT => {
                if (ready > 0 && ready == self.racers().count()) || (ready > 0 && since(now, self.at) > WAIT_MS) {
                    self.new_round(now);
                }
            }
            P_COUNTDOWN => {
                if since(now, self.at) >= 0 {
                    self.set_phase(P_RUNNING, self.at);
                }
            }
            P_RUNNING => {
                let all_in = ready > 0 && self.racers().all(|p| p.state.is_none() || p.score.finished);
                if all_in
                    || self.first_finish.is_some_and(|t| since(now, t) > AFTER_WINNER_MS)
                    || since(now, self.at) > MAX_RACE_MS
                {
                    // the standings' times count from the start: send them before `at` changes
                    self.all(&S2C::Standings { round: self.round, list: self.standings() });
                    self.dirty = false;
                    self.set_phase(P_RESULTS, now.wrapping_add(RESULTS_MS));
                }
            }
            _ => {
                self.dirty = false;
                if since(now, self.at) >= 0 {
                    self.set_phase(P_WAIT, now);
                }
            }
        }
    }

    /// true: that decided it
    fn on_vote(&mut self, id: u16, choice: usize, now: u32) -> bool {
        let changed = self.vote.cast(id, choice, self.people());
        if changed {
            self.change_map(now);
        } else {
            self.all(&self.map_msg());
        }
        changed
    }

    fn unique_name(&self, id: u16, raw: &str) -> String {
        let mut base = clean_text(raw, MAX_NAME);
        if base.is_empty() {
            base = format!("PILOT-{id}");
        }
        let taken = |n: &str| self.players.iter().any(|(&i, p)| i != id && p.name.eq_ignore_ascii_case(n));
        let mut name = base.clone();
        let mut k = 2;
        while taken(&name) {
            let tail = format!("-{k}");
            name = base.chars().take(MAX_NAME - tail.len()).collect::<String>() + &tail;
            k += 1;
        }
        name
    }

    fn on_state(&mut self, id: u16, mut s: State, now: u32) {
        // (nobody, if the last one left while this one was loading)
        let alone = self.racers().filter(|p| p.state.is_some()).count() <= 1;
        if self.bot_leaps(id, &s) {
            return;
        }
        let Some(p) = self.players.get_mut(&id) else { return };
        if !p.b_state.take(now, 60.0, 30.0) || s.epoch != self.epoch {
            return;
        }
        p.motion.note(s);
        // also those that are too late for the others: one may tell of a crash
        self.check_state(id, &s, now);
        let Some(p) = self.players.get_mut(&id) else { return };
        let late = since(now, s.t);
        if !(-100..=1000).contains(&late) {
            s.t = now;
        }
        let first = p.state.is_none();
        if p.state.is_some_and(|l| since(s.t, l.t) <= 0) {
            return;
        }
        s.gate = p.score.gate;
        if s.flags & F_CRASHED == 0 && p.down.is_some_and(|d| since(now, d) > 1500) {
            p.down = None;
        }
        (p.state, p.fresh, p.anew) = (Some(s), true, false);
        if self.mode == 3 {
            self.fight_state(id, s, now);
        } else if self.mode == MINI {
            self.mini_state(id, s, now);
        }
        let Some(p) = self.players.get(&id) else { return };
        if first {
            self.dirty = true;
            // don't leave the second pilot waiting for a lone one to finish
            if self.mode == 0 && self.phase == P_RUNNING && alone && p.old.is_none() && !p.back && self.first_finish.is_none() {
                self.new_round(now);
            }
        }
    }

    fn on_gate(&mut self, id: u16, round: u8, n: u8, total: u8, t: u32, penalty: u32, now: u32) {
        if self.mode != 0 || self.phase != P_RUNNING || round != self.round || n > total {
            return;
        }
        let at = self.at;
        let Some(p) = self.players.get_mut(&id) else { return };
        p.score.total = total;
        let s = p.score;
        // the client knows best when it crossed, within reason
        let t = if (0..=1500).contains(&since(now, t)) { t } else { now };
        let from = if s.gate > 0 { s.gate_at } else { at };
        if s.finished || n <= s.gate || since(t, from) < MIN_GATE_MS * (n - s.gate) as i32 {
            return;
        }
        let len = self.course_len();
        let p = self.players.get_mut(&id).unwrap();
        p.score = Score { gate: n, gate_at: t, penalty: penalty.clamp(s.penalty, 600_000), finished: n == total && n == len, ..p.score };
        if p.score.finished {
            self.first_finish.get_or_insert(now);
        }
        self.dirty = true;
    }

    fn on_blast(&mut self, id: u16, pos: [f32; 3], mask: u32, look: Look, now: u32) {
        let dist = |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt();
        let Some(p) = self.players.get_mut(&id) else { return };
        let near = p.state.is_some_and(|s| dist(s.pos, pos) < 80.0);
        if self.mode != 2 || !near || !p.b_blast.take(now, 1.0, 2.0) {
            return;
        }
        // everybody shall see the same holes, but it hits nothing
        let is_dud = self.is_dud(id, pos, now);
        let mask = if is_dud && mask != MASK_UNKNOWN { 0 } else { mask };
        let Some(p) = self.players.get_mut(&id) else { return };
        p.down = Some(now);
        let old_id = legacy::old_id(id, p);
        let mut points = 0;
        let mut hit_mask = 0;
        let known = mask != MASK_UNKNOWN;
        for (i, dead) in self.target_dead.iter_mut().enumerate() {
            if known && mask & 1 << i != 0 && dead.is_none_or(|d| since(now, d) > TARGET_RESPAWN_MS - 500) {
                *dead = Some(now);
                hit_mask |= 1 << i;
                points += 1;
            }
        }
        let m = S2C::Blast { id, old: false, pos, mask: if known { hit_mask } else { MASK_UNKNOWN }, look }.encode();
        let m: Msg = m.into();
        for (_, o) in self.players.iter().filter(|p| *p.0 != id) {
            o.out.push(DATA, m.clone());
        }
        let mut victims = Vec::new();
        for (&vid, v) in self.players.iter_mut().filter(|p| *p.0 != id && !is_dud) {
            let Some(s) = v.state else { continue };
            // where it is by now
            let dt = since(now, s.t).clamp(0, 250) as f32 / 1000.0;
            let at = [0, 1, 2].map(|i| s.pos[i] + s.vel[i] * dt);
            // an old client wouldn't know that it was hit
            if v.old.is_none() && s.flags & (F_CRASHED | F_SAFE) == 0 && v.down.is_none() && dist(at, pos) < HIT_R {
                v.down = Some(now);
                victims.push(vid);
            }
        }
        for victim in victims {
            points += 3;
            self.all(&S2C::Hit { victim, by: id });
        }
        if let Some(p) = self.players.get_mut(&id) {
            p.score.points = p.score.points.saturating_add(points);
        }
        self.dirty |= points > 0;
        if self.blasts.len() == MAX_BLASTS {
            self.blasts.pop_front();
        }
        self.blast_seq += 1;
        self.blasts.push_back(Blast { seq: self.blast_seq, id, old_id, pos, look });
    }
}

pub struct World {
    pub rooms: [Room; MODES as usize],
    next_id: u16,
}

impl World {
    pub fn new(seed: u64) -> World {
        World { rooms: [0, 1, 2, 3, MINI].map(|m| Room::new(m, seed)), next_id: 0 }.on_game(0)
    }

    pub fn players(&self) -> usize {
        self.rooms.iter().map(Room::people).sum()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn join(&mut self, mode: u8, key: u64, name: &str, craft: Craft, caps: u8, arms: Arms, out: Arc<Out>, now: u32) -> Result<u16, (u8, &'static str)> {
        let r = &mut self.rooms[mode.min(MODES - 1) as usize];
        // the same program again: it lost its connection before we noticed
        if let Some((&id, _)) = r.players.iter().find(|(_, p)| key != 0 && p.key == key) {
            let old = r.players[&id].out.clone();
            old.send(&S2C::Reject { code: R_REPLACED, why: "CONNECTED AGAIN ELSEWHERE".into() });
            old.close();
            if let Some(s) = &old.sock {
                let _ = s.shutdown(Shutdown::Read);
            }
            // (it never left: the others don't decide a vote in between)
            r.remove(id, now);
        }
        if r.people() >= MAX_PLAYERS {
            return Err((R_FULL, "SERVER FULL"));
        }
        r.seats.retain(|s| since(now, s.left) < SEAT_MS);
        let seat = r.seats.iter().position(|s| key != 0 && s.key == key).map(|i| r.seats.swap_remove(i));
        let id = seat.as_ref().map_or_else(
            || loop {
                self.next_id = self.next_id.wrapping_add(1);
                let id = self.next_id;
                if id != 0 && !r.players.contains_key(&id) && r.seats.iter().all(|s| s.id != id) {
                    break id;
                }
            },
            |s| s.id,
        );
        if r.players.is_empty() && seat.is_none() {
            // an empty room starts over
            (r.phase, r.at, r.since) = (P_WAIT, now, now);
            // (after weeks its clock would seem to be in the future)
            r.standings_at = now.wrapping_sub(1000);
            r.target_dead = [None; TARGETS as usize];
            if r.mode == MINI {
                r.mini_open(now);
            }
        }
        let score = seat.filter(|s| s.round == r.round && s.epoch == r.epoch).map(|s| s.score);
        let name = r.unique_name(id, name);
        out.send(&S2C::Welcome { version: VERSION, id, mode: r.mode, now });
        let fight = dogfight::Fight::new(now, dogfight::known(arms[0]));
        let me = Player { score: score.unwrap_or_default(), back: score.is_some(), caps, arms, fight, ..Player::new(key, name, craft, out.clone(), now) };
        r.all(&Room::player_msg(id, &me));
        r.players.insert(id, me);
        for (&id, p) in &r.players {
            out.send(&Room::player_msg(id, p));
        }
        r.all(&r.map_msg());
        if matches!(r.mode, 0 | 3) {
            out.send(&r.race_msg());
        }
        if r.mode == 3 {
            out.send(&S2C::Rules { kills: dogfight::KILL_LIMIT, time: dogfight::ROUND_MS });
            out.send(&S2C::Vitals(r.vitals()));
            if r.bots.any() {
                out.send(&r.bots_msg());
            }
        }
        if r.mode == MINI {
            r.mini_join(id, now);
        } else if mode != 1 {
            out.send(&S2C::Standings { round: r.round, list: r.standings() });
        }
        for b in &r.blasts {
            out.send(&S2C::Blast { id: b.id, old: true, pos: b.pos, mask: 0, look: b.look });
        }
        Ok(id)
    }

    /// Only if `out` is still that player's connection.
    pub fn leave(&mut self, mode: u8, id: u16, out: &Arc<Out>, now: u32) {
        let r = &mut self.rooms[mode.min(MODES - 1) as usize];
        if r.players.get(&id).is_some_and(|p| Arc::ptr_eq(&p.out, out)) {
            r.leave(id, now);
        }
    }

    /// false: this client floods the server
    pub fn message(&mut self, mode: u8, id: u16, m: C2S, now: u32) -> bool {
        let r = &mut self.rooms[mode.min(MODES - 1) as usize];
        // a bot has limits of its own, like any pilot
        let (id, m) = match m {
            C2S::Bot(bot, m) if r.flies(id, bot, now) => (bot, *m),
            m => (id, m),
        };
        let Some(p) = r.players.get_mut(&id) else { return true };
        if !p.b_all.take(now, 200.0, 400.0) {
            return false;
        }
        // shots have a limit of their own
        if !matches!(m, C2S::State(_) | C2S::Nop | C2S::Fire(_) | C2S::Touch(_) | C2S::Cut { .. } | C2S::Bot(..)) && !p.b_msg.take(now, 10.0, 20.0) {
            return true;
        }
        match m {
            // also the last words of a client whose bots somebody else flies now
            C2S::Nop | C2S::Hello { .. } | C2S::Bot(..) => {}
            C2S::State(s) => r.on_state(id, s, now),
            C2S::Ping { t, rtt } => {
                p.ping = rtt.min(9999);
                p.out.send(&S2C::Pong { t, now });
            }
            C2S::Profile { name, craft, arms } => {
                let name = r.unique_name(id, &name);
                let p = r.players.get_mut(&id).unwrap();
                // another gun is only noted, see `equip`
                let changed = (&p.name, p.craft, p.arms[1]) != (&name, craft, arms[1]);
                (p.name, p.craft, p.arms) = (name, craft, arms);
                if changed {
                    r.tell_player(id);
                }
            }
            C2S::Vote(c) if r.mode == MINI => r.mini_vote(id, c, now),
            C2S::Vote(c) => {
                r.on_vote(id, c as usize, now);
            }
            C2S::Gate { round, n, total, t, penalty } => r.on_gate(id, round, n, total, t, penalty, now),
            C2S::Blast { pos, mask, look } => r.on_blast(id, pos, mask, look, now),
            C2S::Fire(s) => r.on_fire(id, s, now),
            C2S::Touch(t) if r.mode == MINI => r.on_touch(id, t, now),
            C2S::Cut { t, victim, seen, at } if r.mode == MINI => r.on_cut(id, t, victim, seen, at, now),
            C2S::Touch(_) | C2S::Cut { .. } => {}
            C2S::Chat(t) => {
                let text = clean_text(&t, MAX_CHAT);
                if !text.is_empty() && p.b_chat.take(now, 1.0, 3.0) {
                    r.all(&S2C::Chat { id, text });
                }
            }
        }
        true
    }

    pub fn tick(&mut self, now: u32, tick: u32) {
        for r in &mut self.rooms {
            r.tick(now, tick);
        }
    }
}

impl Room {
    fn leave(&mut self, id: u16, now: u32) {
        self.remove(id, now);
        // the others may be a majority now
        match self.mode {
            _ if self.people() == 0 => {}
            MINI => self.count_votes(now),
            0..=3 if self.vote.recount(self.people()) => self.change_map(now),
            _ => {}
        }
    }

    fn remove(&mut self, id: u16, now: u32) {
        self.fight_left(id, now);
        let Some(mut p) = self.players.remove(&id) else { return };
        Self::log_one(self.mode, id, &mut p);
        self.vote.votes.remove(&id);
        if p.key != 0 {
            self.seats.push(Seat { key: p.key, id, score: p.score, left: now, round: self.round, epoch: self.epoch });
            if self.seats.len() > 2 * MAX_PLAYERS {
                self.seats.remove(0);
            }
        }
        self.all(&S2C::Left(id));
        self.all(&self.map_msg());
        self.dirty = true;
        if self.people() == 0 {
            self.players.clear();
            self.bots.reset();
        }
        if self.mode == MINI {
            self.mini_left(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) struct Sim {
        pub(super) w: World,
        pub(super) now: u32,
        mode: u8,
    }
    pub(super) struct Client {
        pub(super) id: u16,
        pub(super) out: Arc<Out>,
    }
    impl Client {
        pub(super) fn got(&self) -> Vec<S2C> {
            self.out.now().iter().map(|m| S2C::decode(m).unwrap()).collect()
        }
    }
    impl Sim {
        pub(super) fn new(mode: u8) -> Sim {
            // the clock wraps during the test
            Sim { w: World::new(1), now: u32::MAX - 3000, mode }
        }
        pub(super) fn join(&mut self, key: u64) -> Client {
            let out = Arc::new(Out::default());
            let id = self.w.join(self.mode, key, "ACE", [0; 11], 0, [0; 2], out.clone(), self.now).unwrap();
            Client { id, out }
        }
        pub(super) fn run(&mut self, ms: u32) {
            for _ in 0..ms / 50 {
                self.now = self.now.wrapping_add(50);
                self.w.tick(self.now, self.now / 33);
            }
        }
        pub(super) fn send(&mut self, c: &Client, m: C2S) {
            assert!(self.w.message(self.mode, c.id, m, self.now));
        }
        pub(super) fn pose(&mut self, c: &Client, pos: [f32; 3], flags: u8) {
            let epoch = self.room().epoch;
            self.send(c, C2S::State(State { t: self.now, epoch, pos, flags, rot: [0.0, 0.0, 0.0, 1.0], ..Default::default() }));
        }
        fn gate(&mut self, c: &Client, n: u8, total: u8) {
            let round = self.room().round;
            self.send(c, C2S::Gate { round, n, total, t: self.now, penalty: 0 });
        }
        pub(super) fn room(&self) -> &Room {
            &self.w.rooms[self.mode as usize]
        }
        pub(super) fn order(&self) -> Vec<(u16, u16, u8)> {
            self.room().standings().iter().map(|s| (s.id, s.n, s.flags)).collect()
        }
    }

    #[test]
    fn race_from_countdown_to_results_and_next_round() {
        let mut s = Sim::new(0);
        let (a, b) = (s.join(1), s.join(2));
        s.run(1000);
        assert_eq!(s.room().phase, P_WAIT, "nobody has loaded the map yet");
        s.pose(&a, [0.0; 3], 0);
        s.run(1000);
        assert_eq!(s.room().phase, P_WAIT, "b is still loading");
        s.pose(&b, [1.0; 3], 0);
        s.run(100);
        assert_eq!((s.room().phase, s.room().round), (P_COUNTDOWN, 1));
        s.gate(&a, 1, 3);
        assert_eq!(s.room().standings()[0].n, 0, "no gates before the start");
        s.run(5000);
        assert_eq!(s.room().phase, P_RUNNING);
        s.run(1000);
        s.gate(&a, 1, 3);
        s.run(200);
        s.gate(&b, 1, 3);
        assert_eq!(s.order(), [(a.id, 1, 0), (b.id, 1, 0)]);
        s.run(1000);
        s.gate(&b, 2, 3);
        assert_eq!(s.order(), [(b.id, 2, 0), (a.id, 1, 0)]);
        s.gate(&b, 3, 3);
        assert_eq!(s.order()[0], (b.id, 2, 0), "two gates at once are impossible");
        s.gate(&b, 1, 3);
        assert_eq!(s.order()[0], (b.id, 2, 0), "never backwards");
        s.run(1000);
        s.gate(&a, 2, 3);
        s.run(1000);
        s.gate(&a, 3, 3);
        assert_eq!(s.order(), [(a.id, 3, 1), (b.id, 2, 0)], "finished comes first");
        s.run(2000);
        s.gate(&b, 3, 3);
        s.run(200);
        assert_eq!(s.room().phase, P_RESULTS);
        let last = b.got().into_iter().filter_map(|m| if let S2C::Standings { list, .. } = m { Some(list) } else { None }).last().unwrap();
        assert_eq!((last[0].id, last[1].id), (a.id, b.id));
        assert!((4000..4500).contains(&last[0].time) && last[1].time > last[0].time, "{last:?}");
        s.run(10_200);
        assert_eq!((s.room().phase, s.room().round), (P_COUNTDOWN, 2));
        assert_eq!(s.room().standings()[0].n, 0);
    }

    #[test]
    fn slow_racers_are_not_waited_for_forever() {
        let mut s = Sim::new(0);
        let (a, b) = (s.join(1), s.join(2));
        s.pose(&a, [0.0; 3], 0);
        s.run(21_000);
        assert_eq!(s.room().phase, P_COUNTDOWN, "b never loaded");
        s.pose(&b, [0.0; 3], 0);
        s.run(6000);
        s.gate(&a, 1, 1);
        assert!(s.room().standings()[0].flags == 1);
        s.run(59_000);
        assert_eq!(s.room().phase, P_RUNNING);
        s.run(2000);
        assert_eq!(s.room().phase, P_RESULTS);
    }

    #[test]
    fn second_pilot_restarts_a_lone_race_and_a_lost_one_gets_the_standing_back() {
        let mut s = Sim::new(0);
        let a = s.join(1);
        s.pose(&a, [0.0; 3], 0);
        s.run(8000);
        assert_eq!((s.room().phase, s.room().round), (P_RUNNING, 1));
        let b = s.join(2);
        s.pose(&b, [0.0; 3], 0);
        assert_eq!((s.room().phase, s.room().round), (P_COUNTDOWN, 2));
        s.run(7000);
        s.gate(&a, 1, 5);
        s.gate(&b, 1, 5);
        let (w, now) = (&mut s.w, s.now);
        w.leave(0, a.id, &a.out, now);
        assert!(b.got().contains(&S2C::Left(a.id)));
        s.run(3000);
        let a2 = s.join(1);
        assert_eq!(a2.id, a.id);
        assert_eq!(s.order()[0], (a.id, 1, 0));
        // the old connection ending late must not remove the new one
        s.w.leave(0, a.id, &a.out, s.now);
        assert_eq!(s.w.players(), 2);
        // connected twice: the first one is told
        let a3 = s.join(1);
        assert_eq!((a3.id, s.w.players()), (a.id, 2));
        assert!(a2.got().iter().any(|m| matches!(m, S2C::Reject { code: R_REPLACED, .. })));
    }

    /// (epoch, votes) of the room
    fn vote(s: &Sim) -> (u8, [u8; 3]) {
        (s.room().epoch, s.room().vote.counts())
    }

    #[test]
    fn votes_are_counted_again_when_somebody_leaves() {
        for mode in 0..3 {
            let mut s = Sim::new(mode);
            let c = [1, 2, 3, 4].map(|k| s.join(k));
            let want = s.room().vote.candidates[1].clone();
            s.send(&c[0], C2S::Vote(1));
            s.send(&c[1], C2S::Vote(1));
            assert_eq!(vote(&s), (1, [0, 2, 0]), "three of four are needed");
            c[0].got();
            s.w.leave(mode, c[3].id, &c[3].out, s.now);
            assert_eq!((vote(&s), &s.room().vote.current), ((2, [0; 3]), &want), "two of three are enough");
            assert!(c[0].got().iter().any(|m| matches!(m, S2C::Map { epoch: 2, current, online: 3, .. } if *current == want)));
            // who leaves takes the own vote along
            s.send(&c[2], C2S::Vote(0));
            s.w.leave(mode, c[2].id, &c[2].out, s.now);
            assert_eq!(vote(&s), (2, [0; 3]));
        }
    }

    #[test]
    fn a_vote_for_something_else_or_none_decides_nothing_when_somebody_leaves() {
        for mode in 0..3 {
            let mut s = Sim::new(mode);
            let c = [1, 2, 3, 4].map(|k| s.join(k));
            s.send(&c[0], C2S::Vote(1));
            s.send(&c[1], C2S::Vote(2));
            s.w.leave(mode, c[3].id, &c[3].out, s.now);
            s.w.leave(mode, c[2].id, &c[2].out, s.now);
            assert_eq!(vote(&s), (1, [0, 1, 1]));
            // the last one's own vote is a majority
            let want = s.room().vote.candidates[2].clone();
            s.w.leave(mode, c[0].id, &c[0].out, s.now);
            assert_eq!((vote(&s), &s.room().vote.current), ((2, [0; 3]), &want));
            // without one nothing changes, nor when the room gets empty
            let d = s.join(5);
            s.w.leave(mode, d.id, &d.out, s.now);
            assert_eq!(vote(&s), (2, [0; 3]));
            s.w.leave(mode, c[1].id, &c[1].out, s.now);
            assert_eq!((vote(&s), s.w.players()), ((2, [0; 3]), 0));
        }
    }

    /// Whoever comes back over a new connection before the old one was given
    /// up has never left: the others' votes decide nothing in between.
    #[test]
    fn a_reconnect_is_no_leaving_for_the_vote() {
        for mode in 0..3 {
            let mut s = Sim::new(mode);
            let (a, b) = (s.join(1), s.join(2));
            s.send(&a, C2S::Vote(1));
            let b2 = s.join(2);
            assert_eq!((b2.id, vote(&s)), (b.id, (1, [0, 1, 0])));
            // the end of the old connection comes later and is nobody's leaving
            s.w.leave(mode, b.id, &b.out, s.now);
            assert_eq!((vote(&s), s.w.players()), ((1, [0, 1, 0]), 2));
            // given up first: that counts, and the one who is back has its
            // seat in the room of the new map
            s.w.leave(mode, b.id, &b2.out, s.now);
            assert_eq!(vote(&s), (2, [0; 3]));
            s.run(1000);
            let b3 = s.join(2);
            s.send(&b3, C2S::Vote(0));
            assert_eq!(vote(&s), (2, [1, 0, 0]));
        }
    }

    #[test]
    fn a_short_connection_loss_does_not_restart_the_race() {
        let mut s = Sim::new(0);
        let (a, b) = (s.join(1), s.join(2));
        s.pose(&a, [0.0; 3], 0);
        s.pose(&b, [0.0; 3], 0);
        s.run(8000);
        s.gate(&a, 1, 5);
        s.gate(&b, 1, 5);
        let now = s.now;
        s.w.leave(0, a.id, &a.out, now);
        s.run(3000);
        let a2 = s.join(1);
        s.pose(&a2, [0.0; 3], 0);
        assert_eq!((s.room().phase, s.room().round), (P_RUNNING, 1));
        assert!(s.order().contains(&(a.id, 1, 0)));
    }

    #[test]
    fn who_is_still_loading_does_not_land_in_a_race_everybody_left() {
        let mut s = Sim::new(0);
        let a = s.join(1);
        s.pose(&a, [0.0; 3], 0);
        s.run(60_000);
        let b = s.join(2);
        let now = s.now;
        s.w.leave(0, a.id, &a.out, now);
        s.run(3000);
        s.pose(&b, [0.0; 3], 0);
        s.run(100);
        assert_eq!((s.room().phase, s.room().round), (P_COUNTDOWN, 2));
    }

    #[test]
    fn standings_come_after_weeks_without_anybody() {
        let mut s = Sim::new(2);
        let a = s.join(1);
        s.pose(&a, [0.0; 3], 0);
        s.run(1000);
        let now = s.now;
        s.w.leave(2, a.id, &a.out, now);
        // 30 days
        s.now = s.now.wrapping_add(30 * 86_400_000);
        let b = s.join(2);
        b.got();
        s.pose(&b, [0.0; 3], 0);
        s.run(1000);
        assert!(b.got().iter().any(|m| matches!(m, S2C::Standings { .. })), "no standings");
    }

    /// Two gates in one go after the line stood still: the first counts from
    /// its arrival, so the last one seems to come before it.
    #[test]
    fn a_finish_after_a_stall_counts_when_it_is_told_again() {
        let mut s = Sim::new(0);
        let a = s.join(1);
        s.pose(&a, [0.0; 3], 0);
        s.run(8000);
        s.gate(&a, 1, 3);
        s.run(4000);
        let t = |ago| s.now.wrapping_sub(ago);
        let m = |n, t| C2S::Gate { round: 1, n, total: 3, t, penalty: 0 };
        let (two, three) = (m(2, t(2500)), m(3, t(500)));
        s.send(&a, two);
        s.send(&a, three.clone());
        assert_eq!(s.order(), [(a.id, 2, 0)]);
        // once a second, as the game does. The first still names a time before
        // gate 2; the next is so old that its arrival counts
        s.run(1000);
        s.send(&a, three.clone());
        assert_eq!(s.order(), [(a.id, 2, 0)]);
        s.run(1000);
        s.send(&a, three);
        assert_eq!(s.order(), [(a.id, 3, 1)]);
    }

    #[test]
    fn a_liar_about_the_course_neither_wins_nor_blocks() {
        let mut s = Sim::new(0);
        let (a, b, c) = (s.join(1), s.join(2), s.join(3));
        for p in [&a, &b, &c] {
            s.pose(p, [0.0; 3], 0);
        }
        s.run(8000);
        s.gate(&a, 1, 2);
        s.gate(&b, 1, 2);
        s.gate(&c, 1, 1);
        assert!(s.room().standings().iter().all(|x| x.flags == 0));
        s.run(1000);
        s.gate(&a, 2, 2);
        assert_eq!(s.order()[0], (a.id, 2, 1));
    }

    #[test]
    fn blasts_hit_and_score() {
        let mut s = Sim::new(2);
        let (a, b, c) = (s.join(1), s.join(2), s.join(3));
        s.pose(&a, [0.0; 3], 0);
        s.pose(&b, [5.0, 0.0, 0.0], 0);
        s.pose(&c, [0.0, 5.0, 0.0], F_SAFE);
        for x in [&a, &b, &c] {
            x.got();
        }
        s.send(&a, C2S::Blast { pos: [500.0, 0.0, 0.0], mask: 0, look: LOOK_PLAIN });
        assert!(b.got().is_empty(), "too far from the pilot");
        s.send(&a, C2S::Blast { pos: [0.0; 3], mask: 0x7f80_0001, look: [7, 3] });
        let got = b.got();
        assert_eq!(got, [S2C::Blast { id: a.id, old: false, pos: [0.0; 3], mask: 0x3f80_0001, look: [7, 3] }, S2C::Hit { victim: b.id, by: a.id }]);
        assert_eq!(s.order()[0], (a.id, 11, 0));
        s.run(1000);
        s.send(&a, C2S::Blast { pos: [0.0; 3], mask: 1, look: [2, 0] });
        assert_eq!(s.order()[0].1, 11, "vehicle and pilot are already gone");
        let d = s.join(4);
        // who comes later is told how they looked
        let looks = d.got().iter().filter_map(|m| if let S2C::Blast { old: true, look, .. } = m { Some(*look) } else { None }).collect::<Vec<_>>();
        assert_eq!(looks, [[7, 3], [2, 0]]);
    }

    #[test]
    fn votes_names_and_limits() {
        let mut s = Sim::new(1);
        let (a, b) = (s.join(1), s.join(2));
        let names: Vec<String> = b.got().into_iter().filter_map(|m| if let S2C::Player { name, .. } = m { Some(name) } else { None }).collect();
        assert_eq!(names, ["ACE", "ACE-2"]);
        s.pose(&a, [0.0; 3], 0);
        s.run(50);
        a.got();
        s.send(&a, C2S::Vote(0));
        assert_eq!(s.room().epoch, 1);
        let want = s.room().vote.candidates[0].clone();
        s.send(&b, C2S::Vote(0));
        assert_eq!((s.room().epoch, &s.room().vote.current), (2, &want));
        // a pose from the old map is not passed on
        s.now = s.now.wrapping_add(50);
        s.send(&a, C2S::State(State { t: s.now, epoch: 1, rot: [0.0, 0.0, 0.0, 1.0], ..Default::default() }));
        b.got();
        s.run(100);
        assert!(!b.got().iter().any(|m| matches!(m, S2C::States { .. })));
        for _ in 0..10 {
            s.send(&a, C2S::Chat("\u{7}spam".into()));
        }
        let chat = b.got();
        assert_eq!(chat.len(), 3);
        assert_eq!(chat[0], S2C::Chat { id: a.id, text: "spam".into() });
        assert!((0..500).any(|_| !s.w.message(1, a.id, C2S::Nop, s.now)), "a flood is noticed");
        for k in 3..=MAX_PLAYERS as u64 {
            s.join(k);
        }
        assert!(s.w.join(1, 99, "X", [0; 11], 0, [0; 2], Arc::new(Out::default()), s.now).is_err());
        // nobody reads: the queue has an end
        for _ in 0..2 * MAX_QUEUE {
            b.out.send(&S2C::Left(1));
        }
        assert!(b.out.q.lock().unwrap().closed && b.out.take().is_none());
    }
}
