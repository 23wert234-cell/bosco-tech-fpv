//! For tests: several games on lines with delay, jitter and stalls, each with
//! its own late picture of the others. They fly like points that are pulled
//! towards something; what they see and when they let go is as in the game.
use super::tests::{Client, Sim};
use super::*;

pub type V = [f32; 3];
pub fn plus(a: V, b: V, k: f32) -> V {
    [0, 1, 2].map(|i| a[i] + b[i] * k)
}
pub fn dist(a: V, b: V) -> f32 {
    solid::dist(a, b)
}

pub struct Rng(pub u64);
impl Rng {
    /// 0..1
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / 16_777_216.0
    }
}

pub const STEP: u32 = 10;

/// One game and its line. TCP loses nothing: what gets lost comes late, and
/// everything after it too.
pub struct Game {
    pub c: Client,
    pub key: u64,
    pub lag: u32,
    jitter: f32,
    stalls: f32,
    up: VecDeque<(u32, C2S)>,
    down: VecDeque<(u32, S2C)>,
    pub seen: BTreeMap<u16, VecDeque<State>>,
    pub pos: V,
    pub vel: V,
    pub flags: u8,
    pub jump: u8,
    pub epoch: u8,
    next: u32,
    pub news: Vec<S2C>,
    asked: u32,
}

impl Game {
    pub fn join(s: &mut Sim, key: u64, lag: u32, stalls: f32) -> Game {
        let c = s.join(key);
        Game {
            c, key, lag, stalls,
            jitter: lag as f32 * 0.3,
            up: VecDeque::new(),
            down: VecDeque::new(),
            seen: BTreeMap::new(),
            pos: [0.0; 3],
            vel: [0.0; 3],
            flags: F_ARMED,
            jump: 0,
            epoch: 1,
            next: 0,
            news: Vec::new(),
            asked: 0,
        }
    }

    fn due(&self, q: Option<u32>, now: u32, r: &mut Rng) -> u32 {
        let late = if r.f() < self.stalls { 250 + (r.f() * 250.0) as u32 } else { 0 };
        let t = now.wrapping_add(self.lag + (r.f() * self.jitter) as u32 + late);
        q.map_or(t, |l| if since(l, t) > 0 { l } else { t })
    }

    pub fn say(&mut self, m: C2S, now: u32, r: &mut Rng) {
        let t = self.due(self.up.back().map(|m| m.0), now, r);
        self.up.push_back((t, m));
    }

    /// Carries what is due, tells the own pose 30 times a second.
    pub fn step(&mut self, s: &mut Sim, r: &mut Rng) {
        let now = s.now;
        for m in self.c.got() {
            let t = self.due(self.down.back().map(|m| m.0), now, r);
            self.down.push_back((t, m));
        }
        while self.down.front().is_some_and(|m| since(now, m.0) >= 0) {
            match self.down.pop_front().unwrap().1 {
                S2C::States { list, .. } => {
                    for (id, st) in list {
                        let q = self.seen.entry(id).or_default();
                        q.push_back(st);
                        if q.len() > 40 {
                            q.pop_front();
                        }
                    }
                }
                S2C::Left(id) => drop(self.seen.remove(&id)),
                S2C::Map { epoch, .. } if epoch != self.epoch => {
                    self.epoch = epoch;
                    self.seen.clear();
                }
                m => self.news.push(m),
            }
        }
        if since(now, self.next) >= 0 {
            self.next = now.wrapping_add(33);
            let st = State { t: now, epoch: self.epoch, pos: self.pos, vel: self.vel, flags: self.flags, jump: self.jump, rot: [0.0, 0.0, 0.0, 1.0], ..Default::default() };
            self.say(C2S::State(st), now, r);
        }
        if since(now, self.asked) >= 1000 {
            self.asked = now;
            self.say(C2S::Ping { t: now, rtt: (2 * self.lag) as u16 }, now, r);
        }
        while self.up.front().is_some_and(|m| since(now, m.0) >= 0) {
            let m = self.up.pop_front().unwrap().1;
            s.send(&self.c, m);
        }
    }

    /// Another pilot as it is on this screen: as far behind as `Peer::step`
    /// shows it.
    pub fn sees(&self, id: u16, now: u32) -> Option<State> {
        let q = self.seen.get(&id)?;
        let t = now.wrapping_sub(self.lag * 2 + self.jitter as u32 + 60);
        let i = q.iter().rposition(|s| since(t, s.t) >= 0)?;
        let a = q[i];
        let pos = match q.get(i + 1) {
            Some(b) if b.jump == a.jump => plus(a.pos, plus(b.pos, a.pos, -1.0), since(t, a.t) as f32 / since(b.t, a.t).max(1) as f32),
            Some(_) => a.pos,
            None => plus(a.pos, a.vel, since(t, a.t).min(250) as f32 / 1000.0),
        };
        Some(State { pos, ..a })
    }

    pub fn fly(&mut self, to: V, speed: f32, dt: f32) {
        let d = plus(to, self.pos, -1.0);
        let l = dist(to, self.pos).max(0.01);
        let want = d.map(|x| x / l * speed);
        let dv = plus(want, self.vel, -1.0);
        let k = (45.0 * dt / dist(want, self.vel).max(0.01)).min(1.0);
        self.vel = plus(self.vel, dv, k);
        self.pos = plus(self.pos, self.vel, dt);
        self.pos[1] = self.pos[1].max(1.0);
    }
}
