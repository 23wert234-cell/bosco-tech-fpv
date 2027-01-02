//! Bots that fill up a Dogfight or a mini game. This server has no flight model, so one of the
//! games in the room flies them; for the rules they are pilots like all the
//! others. Here they come and go, and find another game when theirs is gone.
use super::*;

/// pilots a room is filled up to at most, so one game flies 7 at most
pub const MAX_FILL: usize = 8;
/// another game takes over when this one has said nothing for so long
const SILENT_MS: i32 = 1_500;
/// ... and gets the same job again after this at the earliest
const FAILED_MS: i32 = 30_000;
/// nobody can fly them: they go
const LOST_MS: i32 = 5_000;
/// a pilot who left may have lost the connection only for a moment
const REFILL_MS: i32 = 3_000;
/// nothing flies faster; what jumps further isn't believed
const TOP_SPEED: f32 = 90.0;

const NAMES: [&str; 14] =
    ["RAVEN", "COBRA", "HORNET", "GHOST", "JACKAL", "FALCON", "WASP", "LYNX", "MAKO", "ORYX", "TALON", "VULTURE", "BADGER", "KESTREL"];

/// class, frame, colours ..., camera tilt: what bots fly, planes among them
const CRAFTS: [Craft; 14] = [
    [5, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1],
    [6, 1, 4, 3, 0, 1, 3, 0, 1, 1, 1],
    [9, 0, 3, 2, 0, 0, 2, 2, 1, 1, 0],
    [4, 3, 5, 1, 1, 3, 1, 2, 2, 1, 2],
    [5, 3, 1, 4, 0, 2, 2, 2, 1, 2, 2],
    [10, 0, 4, 3, 0, 0, 3, 2, 1, 1, 0],
    [7, 0, 2, 5, 0, 4, 4, 1, 1, 1, 1],
    [5, 1, 5, 2, 2, 5, 0, 0, 1, 1, 0],
    [12, 0, 2, 0, 0, 0, 1, 2, 1, 1, 0],
    [6, 0, 1, 1, 0, 3, 1, 1, 2, 1, 2],
    // a 4", a 6", an 8" and a light 5" (`craft_out`)
    [5, 0, 1, 2, 0, 2, 0x31, 2, 1, 1, 1],
    [5, 1, 4, 0, 1, 0, 0x42, 1, 1, 1, 1],
    [7, 0, 3, 4, 0, 1, 0x50, 1, 1, 1, 1],
    [5, 0, 1, 1, 1, 0, 0xa1, 2, 1, 1, 1],
];

pub struct Bots {
    fill: usize,
    /// 0..3, or MIXED
    level: u8,
    /// who flies them
    pub(super) host: u16,
    /// last word of a bot, or since when there is a host
    heard: u32,
    failed: Vec<(u16, u32)>,
    lost: Option<u32>,
    people: usize,
    left_at: Option<u32>,
    made: u16,
    told: Option<S2C>,
    rng: u64,
}

impl Bots {
    pub fn new(seed: u64) -> Bots {
        Bots { fill: 0, level: MIXED, host: 0, heard: 0, failed: Vec::new(), lost: None, people: 0, left_at: None, made: 0, told: None, rng: seed ^ 0x5bd1_e995 | 1 }
    }

    /// the last pilot has left
    pub fn reset(&mut self) {
        (self.host, self.people, self.left_at, self.lost, self.told) = (0, 0, None, None, None);
        self.failed.clear();
    }

    pub fn any(&self) -> bool {
        self.fill > 0
    }

    fn random(&mut self, n: usize) -> usize {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 20) as usize % n
    }
}

impl World {
    /// In Dogfight and the mini games bots join until there are `fill` pilots.
    pub fn with_bots(mut self, fill: usize, level: u8) -> World {
        for mode in [3, MINI] {
            let b = &mut self.rooms[mode as usize].bots;
            (b.fill, b.level) = (fill.min(MAX_FILL), level.min(MIXED));
        }
        self
    }

    /// Another number for the mini games.
    #[allow(dead_code)]
    pub fn with_mini_bots(mut self, fill: usize) -> World {
        self.rooms[MINI as usize].bots.fill = fill.min(MAX_FILL);
        self
    }

    /// Kamikaze and Dogfight start on this map.
    #[allow(dead_code)]
    pub fn on_map(mut self, map: &str) -> World {
        self.rooms[2..].iter_mut().for_each(|r| r.vote.start_on(map));
        self.rooms[2].herd_reset();
        self
    }
}

impl Room {
    pub(super) fn bots_msg(&self) -> S2C {
        S2C::Bots { host: self.bots.host, list: self.players.iter().filter_map(|(&id, p)| Some((id, p.bot?))).collect() }
    }

    /// Does `id` fly this bot? Then this is a sign of life.
    pub(super) fn flies(&mut self, id: u16, bot: u16, now: u32) -> bool {
        let ok = self.bots.host == id && self.players.get(&bot).is_some_and(|p| p.bot.is_some());
        if ok {
            self.bots.heard = now;
        }
        ok
    }

    /// A bot is moved like an aircraft: a leap is only possible to a starting
    /// place, in a new round or after it went down.
    pub(super) fn bot_leaps(&self, id: u16, s: &State) -> bool {
        let Some(p) = self.players.get(&id).filter(|p| p.bot.is_some()) else { return false };
        let Some(l) = p.state else { return false };
        let far = (0..3).map(|i| (s.pos[i] - l.pos[i]).powi(2)).sum::<f32>().sqrt();
        let ms = since(s.t, l.t).clamp(0, 1000) as f32;
        // who has just taken over may never have seen where it is
        if p.anew && s.flags & F_ON_PAD != 0 {
            return false;
        }
        far > 6.0 + TOP_SPEED * ms / 1000.0 && self.phase == P_RUNNING && l.flags & (F_CRASHED | F_ON_PAD) == 0
    }

    /// Lets bots in and out and finds a game to fly them.
    pub(super) fn fill_up(&mut self, now: u32) {
        if self.bots.fill == 0 {
            return;
        }
        let people = self.people();
        if people < self.bots.people {
            self.bots.left_at = Some(now);
        }
        self.bots.people = people;
        let b = &mut self.bots;
        b.failed.retain(|f| since(now, f.1) < FAILED_MS);
        let ready = |p: &Player| p.bot.is_none() && p.caps & CAN_HOST != 0 && p.state.is_some();
        let flown: Vec<u16> = self.players.iter().filter(|(_, p)| p.bot.is_some()).map(|p| *p.0).collect();
        let here = self.players.get(&b.host).is_some_and(ready);
        let silent = since(now, b.heard) > SILENT_MS && !flown.is_empty();
        if !here || silent {
            if b.host != 0 && silent {
                b.failed.push((b.host, now));
            }
            // the quickest line, but rather anybody than one that has just failed
            let rank = |(id, p): (&u16, &Player)| (b.failed.iter().any(|f| f.0 == *id), p.ping, *id);
            let next = self.players.iter().filter(|p| ready(p.1)).map(rank).min().map_or(0, |r| r.2);
            if next != b.host {
                // that game counts their touches of the ball from 1 again
                for p in self.players.values_mut().filter(|p| p.bot.is_some()) {
                    (p.anew, p.mine.touch) = (true, 0);
                }
            }
            (b.host, b.heard) = (next, now);
        }
        // while a map is loading nobody has a pose, and nothing is lost
        let able = self.players.values().any(|p| p.bot.is_none() && p.caps & CAN_HOST != 0);
        let afloat = flown.iter().any(|id| self.players[id].state.is_some());
        if b.host != 0 && !silent || !afloat {
            b.lost = None;
        }
        let stranded = (b.host == 0 || silent) && afloat && since(now, *b.lost.get_or_insert(now)) > LOST_MS;
        let want = if able && !stranded { b.fill.saturating_sub(people) } else { 0 };
        let wait = b.left_at.is_some_and(|t| since(now, t) < REFILL_MS);
        if flown.len() > want {
            // the one with the least to lose
            let least = flown.iter().min_by_key(|id| (self.players[id].score.points, **id)).copied();
            if let Some(id) = least {
                self.leave(id, now);
            }
        } else if flown.len() < want && !wait {
            self.add_bot(now);
        }
        let m = self.bots_msg();
        if self.bots.told.as_ref() != Some(&m) {
            self.all(&m);
            self.bots.told = Some(m);
        }
    }

    /// A new one for a side of the FRONT.
    pub(super) fn front_bot(&mut self, side: u8, now: u32) -> Option<u16> {
        let m = self.front.made.wrapping_add(1) % 4000;
        self.front.made = m;
        let id = 0xf000 + m;
        if self.players.contains_key(&id) {
            return None;
        }
        let used = |n: &str| self.players.values().any(|p| p.name == n);
        let name = (0..NAMES.len()).map(|i| format!("BOT {}", NAMES[(m as usize * 5 + i) % NAMES.len()])).find(|n| !used(n));
        let name = self.unique_name(id, &name.unwrap_or_default());
        let level = if self.front.level < MIXED {
            self.front.level
        } else {
            // the same mixture on both sides
            let has = |l: u8| self.players.values().filter(|p| p.front.side == side && p.bot == Some(l)).count();
            [1, 2, 0, 3].into_iter().min_by_key(|l| has(*l)).unwrap_or(1)
        };
        // attack drones are quads
        let quads: Vec<Craft> = CRAFTS.into_iter().filter(|c| c[0] < mini::arena::FIRST_PLANE).collect();
        let mut p = Player { bot: Some(level), ..Player::new(0, name, quads[m as usize % quads.len()], Arc::new(Out::nobody()), now) };
        p.front.side = side;
        self.players.insert(id, p);
        self.tell_player(id);
        Some(id)
    }

    fn add_bot(&mut self, now: u32) {
        let b = &mut self.bots;
        b.made = b.made.wrapping_add(1) % 4000;
        let id = 0xf000 + b.made;
        if self.players.contains_key(&id) {
            return;
        }
        let used = |f: &dyn Fn(&Player) -> bool| self.players.values().any(|p| p.bot.is_some() && f(p));
        // of a mixture all levels before one comes twice
        let count = |l: u8| self.players.values().filter(|p| p.bot == Some(l)).count();
        let level = if b.level < MIXED {
            b.level
        } else {
            let first = b.random(4) as u8;
            (0..4).map(|i| (first + i) % 4).min_by_key(|&l| count(l)).unwrap_or(1)
        };
        let (n, c) = (b.random(NAMES.len()), b.random(CRAFTS.len()));
        let name = (0..NAMES.len()).map(|i| format!("BOT {}", NAMES[(n + i) % NAMES.len()])).find(|n| !used(&|p| p.name == *n));
        // no aeroplanes in the mini games: some are played in a cage
        let may = |c: &Craft| self.mode != MINI || c[0] < mini::arena::FIRST_PLANE;
        let craft = (0..CRAFTS.len()).map(|i| CRAFTS[(c + i) % CRAFTS.len()]).find(|c| may(c) && !used(&|p| p.craft == *c));
        let name = self.unique_name(id, &name.unwrap_or_default());
        let craft = craft.unwrap_or(CRAFTS[0]);
        let bot = Player { bot: Some(level), ..Player::new(0, name, craft, Arc::new(Out::nobody()), now) };
        self.players.insert(id, bot);
        self.tell_player(id);
        if self.mode == MINI {
            self.mini_join(id, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Client, Sim};
    use super::*;

    fn sim(fill: usize) -> Sim {
        let mut s = Sim::new(3);
        s.w = World::new(1).with_bots(fill, MIXED);
        s
    }

    fn enter(s: &mut Sim, key: u64, caps: u8) -> Client {
        let out = Arc::new(Out::default());
        let id = s.w.join(3, key, "ACE", [0; 11], caps, [0; 2], out.clone(), s.now).unwrap();
        Client { id, out }
    }

    fn bots(s: &Sim) -> Vec<u16> {
        s.room().players.iter().filter(|p| p.1.bot.is_some()).map(|p| *p.0).collect()
    }

    fn at(s: &Sim, x: f32, flags: u8) -> C2S {
        C2S::State(State { t: s.now, epoch: s.room().epoch, pos: [x, 9.0, 0.0], flags, rot: [0.0, 0.0, 0.0, 1.0], ..Default::default() })
    }

    /// everybody flies on the spot, `host` the bots as well
    fn fly(s: &mut Sim, c: &[&Client], host: Option<&Client>, ms: u32) {
        for _ in 0..ms / 50 {
            for c in c {
                s.pose(c, [c.id as f32, 0.0, 0.0], F_ARMED);
            }
            if let Some(h) = host {
                for (i, id) in bots(s).into_iter().enumerate() {
                    let m = C2S::Bot(id, Box::new(at(s, 100.0 + 10.0 * i as f32, F_ARMED)));
                    s.send(h, m);
                }
            }
            s.run(50);
        }
    }

    #[test]
    fn bots_fill_the_room_and_make_way() {
        let mut s = sim(4);
        s.run(1_000);
        assert_eq!((bots(&s).len(), s.w.players()), (0, 0), "nobody there, no bots");
        let a = enter(&mut s, 1, CAN_HOST);
        fly(&mut s, &[&a], Some(&a), 500);
        assert_eq!((bots(&s).len(), s.w.players(), s.room().bots.host), (3, 1, a.id));
        let got = a.got();
        let named = got.iter().filter(|m| matches!(m, S2C::Player { name, .. } if name.starts_with("BOT "))).count();
        assert_eq!(named, 3);
        assert!(got.iter().any(|m| matches!(m, S2C::Bots { host, list } if *host == a.id && list.len() == 3)));
        let mut levels: Vec<u8> = s.room().players.values().filter_map(|p| p.bot).collect();
        levels.sort();
        levels.dedup();
        assert_eq!(levels.len(), 3, "a mixture");
        // with bots alone a round goes on
        fly(&mut s, &[&a], Some(&a), 30_000);
        assert_eq!(s.room().phase, P_RUNNING);
        // others join: a bot goes for each, the one with the fewest kills first
        let keep = bots(&s)[0];
        s.w.rooms[3].players.get_mut(&keep).unwrap().score.points = 5;
        let (b, c) = (enter(&mut s, 2, 0), enter(&mut s, 3, 0));
        assert!(b.got().iter().any(|m| matches!(m, S2C::Bots { list, .. } if list.len() == 3)), "who joins is told");
        fly(&mut s, &[&a, &b, &c], Some(&a), 200);
        assert_eq!(bots(&s), [keep]);
        let more = [enter(&mut s, 4, 0), enter(&mut s, 5, 0)];
        fly(&mut s, &[&a, &b, &c, &more[0], &more[1]], Some(&a), 200);
        assert_eq!((bots(&s).len(), s.w.players()), (0, 5));
        // and come back a little later
        for x in more.iter().chain([&c]) {
            s.w.leave(3, x.id, &x.out, s.now);
        }
        fly(&mut s, &[&a, &b], Some(&a), 2_000);
        assert_eq!(bots(&s).len(), 0);
        fly(&mut s, &[&a, &b], Some(&a), 2_000);
        assert_eq!(bots(&s).len(), 2);
        // the last pilot turns off the light
        s.w.leave(3, b.id, &b.out, s.now);
        s.w.leave(3, a.id, &a.out, s.now);
        assert!(s.room().players.is_empty());
    }

    #[test]
    fn another_game_takes_over_in_the_middle_of_a_round() {
        let mut s = sim(4);
        let (a, b) = (enter(&mut s, 1, CAN_HOST), enter(&mut s, 2, CAN_HOST));
        fly(&mut s, &[&a, &b], Some(&a), 8_000);
        assert_eq!((s.room().phase, s.room().bots.host), (P_RUNNING, a.id));
        let list = bots(&s);
        s.w.rooms[3].players.get_mut(&list[0]).unwrap().score.points = 4;
        // only the host may move or fire them
        let was = s.room().players[&list[0]].state.unwrap().pos;
        let m = C2S::Bot(list[0], Box::new(at(&s, 101.0, F_ARMED)));
        s.now = s.now.wrapping_add(20);
        s.send(&b, m);
        assert_eq!(s.room().players[&list[0]].state.unwrap().pos, was);
        // nor does the host move a person
        let m = C2S::Bot(b.id, Box::new(at(&s, 500.0, F_ARMED)));
        s.send(&a, m);
        assert!(s.room().players[&b.id].state.unwrap().pos[0] < 100.0);
        // a leaves
        b.got();
        s.w.leave(3, a.id, &a.out, s.now);
        fly(&mut s, &[&b], None, 50);
        assert_eq!(s.room().bots.host, b.id);
        assert!(b.got().iter().any(|m| matches!(m, S2C::Bots { host, list } if *host == b.id && list.len() == 2)));
        fly(&mut s, &[&b], Some(&b), 2_000);
        assert_eq!((bots(&s), s.room().phase), (list.clone(), P_RUNNING));
        assert_eq!(s.room().players[&list[0]].score.points, 4, "it keeps its kills");
        // b's game hangs while c could fly them
        let c = enter(&mut s, 3, CAN_HOST);
        fly(&mut s, &[&b, &c], Some(&b), 500);
        fly(&mut s, &[&b, &c], None, 1_700);
        assert_eq!(s.room().bots.host, c.id);
        fly(&mut s, &[&b, &c], Some(&c), 500);
        assert_eq!((s.room().bots.host, bots(&s).len()), (c.id, 2));
        // nobody left who can: they go instead of hanging in the air
        let d = enter(&mut s, 4, 0);
        for x in [&b, &c] {
            s.w.leave(3, x.id, &x.out, s.now);
        }
        fly(&mut s, &[&d], None, 300);
        assert_eq!((bots(&s).len(), s.w.players()), (0, 1));
    }

    /// A game that has just joined and gets the job doesn't know where the bots
    /// are, so it begins with them at a starting place.
    #[test]
    fn who_takes_over_blindly_may_begin_at_a_starting_place() {
        let mut s = sim(3);
        let a = enter(&mut s, 1, CAN_HOST);
        fly(&mut s, &[&a], Some(&a), 8_000);
        assert_eq!(s.room().phase, P_RUNNING);
        // a's game hangs, and b joins
        s.run(1_600);
        let b = enter(&mut s, 2, CAN_HOST);
        fly(&mut s, &[&b], None, 1_700);
        assert_eq!(s.room().bots.host, b.id);
        let id = bots(&s)[0];
        let x = |s: &Sim| s.room().players[&id].state.unwrap().pos[0];
        let to = |s: &mut Sim, x: f32, flags: u8| {
            s.now = s.now.wrapping_add(33);
            let m = C2S::Bot(id, Box::new(at(s, x, flags)));
            s.send(&b, m);
        };
        let was = x(&s);
        to(&mut s, was + 400.0, F_ARMED);
        assert_eq!(x(&s), was, "not to anywhere");
        to(&mut s, was + 400.0, F_ARMED | F_ON_PAD);
        assert_eq!(x(&s), was + 400.0);
        // from there on it flies like any other
        to(&mut s, was + 401.0, F_ARMED);
        to(&mut s, was, F_ARMED | F_ON_PAD);
        assert_eq!(x(&s), was + 401.0, "only once");
    }

    #[test]
    fn bots_neither_vote_nor_count_for_a_majority() {
        let mut s = sim(6);
        let (a, b) = (enter(&mut s, 1, CAN_HOST), enter(&mut s, 2, 0));
        fly(&mut s, &[&a, &b], Some(&a), 500);
        assert_eq!(bots(&s).len(), 4);
        let S2C::Map { online, needed, .. } = s.room().map_msg() else { panic!() };
        assert_eq!((online, needed), (2, 2));
        // a vote in a bot's name isn't even a message
        let id = bots(&s)[0];
        assert!(C2S::decode(&C2S::Bot(id, Box::new(C2S::Vote(1))).encode()).is_none());
        s.send(&a, C2S::Vote(1));
        assert_eq!((s.room().epoch, s.room().vote.counts()), (1, [0, 1, 0]));
        s.send(&b, C2S::Vote(1));
        assert_eq!(s.room().epoch, 2);
        // on the new map nobody is thrown out while it loads
        s.run(12_000);
        assert_eq!(bots(&s).len(), 4);
    }

    #[test]
    fn a_bot_obeys_the_rules_of_a_pilot() {
        let mut s = sim(2);
        let a = enter(&mut s, 1, CAN_HOST);
        fly(&mut s, &[&a], Some(&a), 10_000);
        assert_eq!(s.room().phase, P_RUNNING);
        let id = bots(&s)[0];
        // no leaps
        s.now = s.now.wrapping_add(33);
        let m = C2S::Bot(id, Box::new(at(&s, 900.0, F_ARMED)));
        s.send(&a, m);
        assert_eq!(s.room().players[&id].state.unwrap().pos[0], 100.0);
        // no more shots than the guns have, and only from where it is
        let hp = |s: &Sim| s.room().players[&a.id].fight.hp;
        let shot = |s: &Sim, x: f32| {
            let shot = Shot { t: s.now, from: [x, 9.0, 0.0], to: [a.id as f32, 0.0, -0.1], victim: a.id, seen: s.now, pellets: 1 };
            C2S::Bot(id, Box::new(C2S::Fire(shot)))
        };
        let m = shot(&s, 200.0);
        s.send(&a, m);
        assert_eq!(hp(&s), 100);
        s.now = s.now.wrapping_add(500);
        for _ in 0..50 {
            let m = shot(&s, 100.0);
            s.send(&a, m);
        }
        assert_eq!(hp(&s), 50);
    }

    #[test]
    fn other_modes_have_no_bots() {
        for mode in 0..3 {
            let mut s = Sim::new(mode);
            s.w = World::new(1).with_bots(8, 0);
            let out = Arc::new(Out::default());
            let id = s.w.join(mode, 1, "ACE", [0; 11], CAN_HOST, [0; 2], out.clone(), s.now).unwrap();
            let a = Client { id, out };
            s.pose(&a, [0.0; 3], 0);
            s.run(3_000);
            assert_eq!(s.room().players.len(), 1);
            assert!(!a.got().iter().any(|m| matches!(m, S2C::Bots { .. })));
        }
    }
}
