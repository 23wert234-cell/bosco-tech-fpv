//! The server's own look at what games tell: free ways for shots, possible
//! movements (../envelope.rs, ../solid.rs). What can't be is not counted;
//! nobody is thrown out for it.
use super::envelope::{can_aim, craft_in, limits, Around, Fault, FAULTS};
use super::front::field::Field;
use super::*;
use std::sync::OnceLock;

/// `MP_CHECK`
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Check {
    #[default]
    Off,
    /// only counted, for the log
    Log,
    On,
}

/// Where the data of a map comes from; None: there is none.
pub type Source = fn(&str) -> Option<&'static [u8]>;

const LOG_MS: i32 = 10_000;
/// games start a new round so soon after it began
const NEW_MS: i32 = 10_000;
/// so many shots in a row to a side are too many
const ASIDE: u8 = 3;
/// Kamikaze: walls and ground so close to a blast may be gone, m
const HOLE: f32 = 30.0;

#[derive(Default)]
pub struct Checks {
    pub check: Check,
    source: Option<Source>,
    /// the map whose solid things are here or being read
    map: Option<(String, Arc<OnceLock<Option<Solid>>>)>,
    log_at: u32,
    /// FRONT: its field, and the same with the ends swapped
    fields: Arc<OnceLock<[Option<Field>; 2]>>,
}

impl Checks {
    /// Land that is not read from a file.
    pub(super) fn put(&mut self, map: String, land: Solid) {
        self.fields = Arc::new(OnceLock::from(Self::both(&land)));
        let slot = OnceLock::from(Some(land));
        self.map = Some((map, Arc::new(slot)));
    }

    fn both(land: &Solid) -> [Option<Field>; 2] {
        let f = Field::new(land);
        let g = f.as_ref().map(Field::swapped);
        [f, g]
    }

    /// Of the map that is in `solid`.
    pub(super) fn field(&self, turned: bool) -> Option<&Field> {
        self.fields.get()?[turned as usize].as_ref()
    }

    pub(super) fn solid(&self, map: &str) -> Option<&Solid> {
        self.map.as_ref().filter(|m| m.0 == map)?.1.get()?.as_ref()
    }
}

impl World {
    pub fn with_check(mut self, check: Check, source: Source) -> World {
        for r in &mut self.rooms {
            r.checks = Checks { check, source: Some(source), ..Checks::default() };
        }
        self
    }

    /// For tests: the map of a room has been read.
    #[allow(dead_code)]
    pub fn wait_for_map(&mut self, mode: u8) {
        let r = &mut self.rooms[mode as usize];
        r.load_solid();
        while r.checks.map.as_ref().is_some_and(|m| m.1.get().is_none()) {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// For tests: what was noted about somebody in a room.
    #[allow(dead_code)]
    pub fn faults(&self, mode: u8, id: u16) -> [u32; FAULTS.len()] {
        self.rooms[mode as usize].players.get(&id).map_or([0; FAULTS.len()], |p| p.motion.counts)
    }
}

impl Room {
    /// Has the current map read by another thread; until then, and without
    /// data, nobody is checked against it.
    pub(super) fn load_solid(&mut self) {
        let c = &mut self.checks;
        let Some(source) = c.source.filter(|_| c.check != Check::Off && matches!(self.mode, 2 | 3) || self.mode == FRONT) else { return };
        // one at a time, however fast the maps change
        if c.map.as_ref().is_some_and(|m| m.0 == self.vote.current || m.1.get().is_none()) {
            return;
        }
        let slot = Arc::new(OnceLock::new());
        c.map = Some((self.vote.current.clone(), slot.clone()));
        let fields = (self.mode == FRONT).then(Arc::default);
        if let Some(f) = &fields {
            c.fields = Arc::clone(f);
        }
        let map = self.vote.current.clone();
        let read = move || {
            let s = source(&map).and_then(Solid::read);
            if s.is_none() {
                eprintln!("check: no data for {map}, walls are not checked there");
            }
            if let (Some(f), Some(s)) = (fields, &s) {
                let _ = f.set(Checks::both(s));
            }
            let _ = slot.set(s);
        };
        if std::thread::Builder::new().spawn(read).is_err() {
            c.map = None;
        }
    }

    pub(super) fn forget_solid(&mut self) {
        self.checks.map = None;
    }

    fn solid(&self) -> Option<&Solid> {
        self.checks.solid(&self.vote.current)
    }

    /// Notes it; true if it has consequences.
    fn fault(&mut self, id: u16, f: Fault) -> bool {
        if let Some(p) = self.players.get_mut(&id) {
            p.motion.counts[f as usize] = p.motion.counts[f as usize].saturating_add(1);
        }
        self.checks.check == Check::On
    }

    /// Every pose of a pilot, with the time its game gave it.
    pub(super) fn check_state(&mut self, id: u16, s: &State, now: u32) {
        if self.checks.check == Check::Off || matches!(self.mode, 1 | MINI) {
            return;
        }
        if let Some(f) = self.around(id, now, |m, a| m.step(s, now, a)).flatten() {
            #[cfg(test)]
            if let Some(l) = self.players[&id].motion.poses.iter().nth_back(1) {
                println!("{f:?} of {id} at {now}: {:?}\n  {l:?}\n  {s:?}", self.checks.check);
            }
            self.fault(id, f);
        }
    }

    /// Asks the motion of a pilot something about its surroundings.
    fn around<T>(&mut self, id: u16, now: u32, ask: impl FnOnce(&mut envelope::Motion, &Around) -> T) -> Option<T> {
        // Freestyle has no rules; the courses of a race have other worlds
        let solid = if self.mode >= 2 { self.checks.solid(&self.vote.current) } else { None };
        let full = self.blasts.len() >= MAX_BLASTS;
        let blasts = &self.blasts;
        let homes = self.front.field.as_ref().zip(self.players.get(&id)).map_or(&[][..], |(f, p)| &f.starts[p.front.side as usize]);
        let holes = |p: [f32; 3]| full || blasts.iter().any(|b| solid::dist(b.pos, p) < HOLE);
        let p = self.players.get_mut(&id).filter(|p| p.old.is_none())?;
        if let Some(d) = p.down.or(p.fight.down_at()) {
            p.motion.down(d);
        }
        let a = Around { class: craft_in(p.craft)[0], round: self.round, is_new: since(now, self.at) < NEW_MS, solid, holes: &holes, starts: self.mode >= 2, homes };
        Some(ask(&mut p.motion, &a))
    }

    /// This explosion is only to be looked at.
    pub(super) fn is_dud(&mut self, id: u16, pos: [f32; 3], now: u32) -> bool {
        if self.checks.check == Check::Off {
            return false;
        }
        let can = self.around(id, now, |m, a| m.can_blast(pos, now, a)).unwrap_or(true);
        self.is_held(id, now) || !can && self.fault(id, Fault::Jump)
    }

    /// An impossible movement of late: nothing this pilot does counts.
    pub(super) fn is_held(&self, id: u16, now: u32) -> bool {
        self.checks.check == Check::On && self.mode >= 2 && self.players.get(&id).is_some_and(|p| p.motion.is_held(now))
    }

    /// This shot wasn't possible, or doesn't count.
    pub(super) fn refuses(&mut self, id: u16, shot: &Shot, now: u32) -> bool {
        if self.checks.check == Check::Off {
            return false;
        }
        if self.is_held(id, now) {
            return true;
        }
        if let Some(f) = self.shot_fault(id, shot) {
            return self.fault(id, f);
        }
        let Some(p) = self.players.get_mut(&id) else { return false };
        let ok = can_aim(&p.motion.poses, shot.t, [0, 1, 2].map(|i| shot.to[i] - shot.from[i]));
        p.motion.aside = if ok { 0 } else { p.motion.aside.saturating_add(1) };
        // somebody rammed it: once or twice proves nothing
        p.motion.aside >= ASIDE && self.fault(id, Fault::Aim)
    }

    fn shot_fault(&self, id: u16, shot: &Shot) -> Option<Fault> {
        let Shot { t, from, to, victim, seen, .. } = *shot;
        let p = self.players.get(&id)?;
        let m = self.solid()?;
        // in a rock a shot goes nowhere, in the game too
        if solid::dist(from, to) < 1.0 {
            return None;
        }
        if m.is_inside(from) {
            return Some(Fault::Inside);
        }
        // the muzzle is on this pilot's side of the wall
        let behind = |l: &State| {
            let gap = (since(t, l.t).abs() as f32 / 1000.0).min(0.3);
            m.is_through(l.pos, from, 1.0 + 0.3 * limits(craft_in(p.craft)[0]).0 * gap)
        };
        let mut near = p.motion.poses.iter().rev().filter(|l| since(t, l.t).abs() < 250).peekable();
        if near.peek().is_some() && near.all(behind) {
            return Some(Fault::Blocked);
        }
        // Honest games have looked along this very line. If their world isn't
        // quite this one, any part of the victim will do, also where it was a
        // moment before or after.
        let v = self.players.get(&victim).filter(|_| victim != id)?;
        if !m.stops_shot(from, to) {
            return None;
        }
        const BODY: [[f32; 3]; 7] = [[0.0; 3], [0.0, 1.2, 0.0], [0.0, -1.0, 0.0], [1.2, 0.0, 0.0], [-1.2, 0.0, 0.0], [0.0, 0.0, 1.2], [0.0, 0.0, -1.2]];
        let free = |ago: u32, part: &[f32; 3]| v.fight.at(seen.wrapping_sub(ago).wrapping_add(150)).is_none_or(|at| !m.stops_shot(from, [0, 1, 2].map(|i| at[i] + part[i])));
        let seen_at_all = BODY.iter().any(|b| free(150, b)) || free(0, &BODY[0]) || free(300, &BODY[0]);
        (!seen_at_all).then_some(Fault::Blocked)
    }

    /// A line for each pilot with something new, now and then.
    pub(super) fn log_checks(&mut self, now: u32) {
        if self.checks.check == Check::Off || since(now, self.checks.log_at) < LOG_MS {
            return;
        }
        self.checks.log_at = now;
        let mode = self.mode;
        for (id, p) in &mut self.players {
            Self::log_one(mode, *id, p);
        }
    }

    pub(super) fn log_one(mode: u8, id: u16, p: &mut Player) {
        if p.motion.counts == p.told_faults {
            return;
        }
        p.told_faults = p.motion.counts;
        let list: Vec<String> = FAULTS.iter().zip(p.motion.counts).filter(|f| f.1 > 0).map(|(f, n)| format!("{f} {n}x")).collect();
        eprintln!("check: {} pilot {id} {}: {}", ["RACING", "FREESTYLE", "KAMIKAZE", "DOGFIGHT", "MINIGAMES", "FRONT"][mode as usize % 6], p.name, list.join(", "));
    }
}

/// Games that cheat, in a real Paris.
#[cfg(test)]
mod tests {
    use super::super::super::maps;
    use super::super::tests::{Client, Sim};
    use super::*;

    type V = [f32; 3];
    fn plus(a: V, b: V, k: f32) -> V {
        [0, 1, 2].map(|i| a[i] + b[i] * k)
    }

    struct Ring {
        s: Sim,
        c: Vec<Client>,
        /// where they hover, and what the first one looks at
        at: Vec<V>,
    }

    /// Turned from straight on to `d`.
    fn look(d: V) -> [f32; 4] {
        let l = solid::dot(d, d).sqrt();
        let q = [d[1] / l, -d[0] / l, 0.0, 1.0 - d[2] / l];
        let n = q.iter().map(|x| x * x).sum::<f32>().sqrt();
        q.map(|x| x / n)
    }

    impl Ring {
        /// Two of them at the given places for so long that both are in the
        /// fight and their protection is over.
        fn new(mode: u8, check: Check, a: V, b: V) -> Ring {
            let mut s = Sim::new(mode);
            s.w = World::new(1).on_map("OldForge").with_check(check, maps::data);
            s.w.wait_for_map(mode);
            let c = vec![s.join(1), s.join(2)];
            let mut r = Ring { s, c, at: vec![a, b] };
            r.wait(20_000);
            assert!(mode == 2 || r.s.room().phase == P_RUNNING);
            r
        }

        fn wait(&mut self, ms: u32) {
            for _ in 0..ms / 50 {
                for i in 0..2 {
                    self.pose(i, 0, [0.0; 3]);
                }
                self.s.run(50);
            }
        }

        fn pose(&mut self, i: usize, jump: u8, vel: V) {
            let rot = look(plus(self.at[1 - i], self.at[i], -1.0));
            let epoch = self.s.room().epoch;
            let s = State { t: self.s.now, epoch, pos: self.at[i], rot, vel, jump, flags: F_ARMED, ..Default::default() };
            self.s.send(&self.c[i], C2S::State(s));
        }

        /// The first shoots at the second; what that costs it.
        fn fire(&mut self, from: V, to: V) -> u8 {
            let was = self.hp();
            let shot = Shot { t: self.s.now, from, to, victim: self.c[1].id, seen: self.s.now.wrapping_sub(100), pellets: 1 };
            self.s.send(&self.c[0], C2S::Fire(shot));
            let is = self.hp();
            self.wait(150);
            was - is
        }

        fn hp(&self) -> u8 {
            self.s.room().players[&self.c[1].id].fight.hp
        }

        fn noted(&self, f: Fault) -> u32 {
            self.s.w.faults(self.s.room().mode, self.c[0].id)[f as usize]
        }
    }

    /// Two places near the pad, 40 to 80 m apart, with or without something
    /// solid between them, and nothing next to them.
    fn places(wall: bool) -> (V, V) {
        let m = Solid::read(maps::data("OldForge").unwrap()).unwrap();
        let mut r = 1u32;
        let mut u = || {
            r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (r >> 8) as f32 / (1 << 24) as f32
        };
        let open = |p: V| (0..26).all(|i| !m.stops_shot(p, plus(p, look([i as f32 - 13.0, (i % 5) as f32 - 2.0, (i % 7) as f32 - 3.0]).first_chunk().copied().unwrap(), 9.0)));
        for _ in 0..200_000 {
            let mut p = || plus(m.pad, [u() * 200.0 - 100.0, 3.0 + 20.0 * u(), u() * 200.0 - 100.0], 1.0);
            let (a, b) = (p(), p());
            let around = [[0.0, 3.0, 0.0], [3.0, 0.0, 0.0], [-3.0, 0.0, 0.0], [0.0, 0.0, 3.0], [0.0, 0.0, -3.0], [0.0, -2.0, 0.0]];
            if (40.0..80.0).contains(&solid::dist(a, b)) && !m.is_inside(a) && !m.is_inside(b) && open(a) && open(b)
                && m.stops_shot(a, b) == wall && around.iter().all(|&d| m.stops_shot(a, plus(b, d, 1.0)) == wall)
            {
                return (a, b);
            }
        }
        panic!("no such places");
    }

    #[test]
    fn walls_stop_shots() {
        let (a, b) = places(true);
        let mut r = Ring::new(3, Check::On, a, b);
        r.c[1].got();
        for i in 1..=10 {
            assert_eq!(r.fire(a, b), 0);
            assert_eq!(r.noted(Fault::Blocked), i);
        }
        assert!(!r.c[1].got().iter().any(|m| matches!(m, S2C::Shots(_) | S2C::Hurt { .. })), "nobody hears of them");
        // it says its guns are on the other side
        assert_eq!(r.fire(plus(a, plus(b, a, -1.0), 7.0 / solid::dist(a, b)), b), 0);
        // only noted, or not even that
        for (check, n) in [(Check::Log, 1), (Check::Off, 0)] {
            let mut r = Ring::new(3, check, a, b);
            assert_eq!((r.fire(a, b), r.noted(Fault::Blocked)), (10, n));
        }
        let (a, b) = places(false);
        let mut r = Ring::new(3, Check::On, a, b);
        assert_eq!((1..=5).map(|_| r.fire(a, b)).sum::<u8>(), 50);
        assert_eq!(r.s.w.faults(3, r.c[0].id), [0; FAULTS.len()]);
    }

    #[test]
    fn guns_are_where_the_pilot_is_and_look_where_it_looks() {
        let (a, b) = places(false);
        let mut r = Ring::new(3, Check::On, a, b);
        // the pilot looks away from what it hits
        let there = r.at[1];
        let aside = plus(plus(a, [b[2] - a[2], 0.0, a[0] - b[0]], 1.0), plus(b, a, -1.0), 0.05);
        for _ in 0..12 {
            for i in 0..2 {
                r.at[1] = if i == 0 { aside } else { there };
                r.pose(i, 0, [0.0; 3]);
            }
            r.s.run(50);
        }
        // (the pose is 20 ms old)
        for (hp, n) in [(90, 0), (80, 0), (80, 1), (80, 2)] {
            let shot = Shot { t: r.s.now.wrapping_sub(30), from: a, to: b, victim: r.c[1].id, seen: r.s.now.wrapping_sub(100), pellets: 1 };
            r.s.send(&r.c[0], C2S::Fire(shot));
            assert_eq!((r.hp(), r.noted(Fault::Aim)), (hp, n));
            for _ in 0..4 {
                for i in 0..2 {
                    r.at[1] = if i == 0 { aside } else { there };
                    r.pose(i, 0, [0.0; 3]);
                }
                r.s.run(50);
            }
        }
        // out of the ground
        let mut r = Ring::new(3, Check::On, a, b);
        let m = Solid::read(maps::data("OldForge").unwrap()).unwrap();
        let deep = (0..60).map(|k| plus(a, [0.0, -0.5, 0.0], k as f32)).find(|p| m.is_inside(*p)).unwrap();
        r.at[0] = deep;
        r.wait(300);
        assert_eq!(r.fire(deep, b), 0);
        // (maps made of meshes have seams: there it is called Rock)
        assert!(r.noted(Fault::Wall) + r.noted(Fault::Rock) > 0);
    }

    #[test]
    fn who_teleports_or_hurries_hits_nothing_for_a_while() {
        let (a, b) = places(false);
        let away = plus(b, plus(a, b, -1.0), 0.3);
        // with and without a word
        for jump in [0, 1] {
            let mut r = Ring::new(3, Check::On, a, b);
            r.at[0] = away;
            r.pose(0, jump, [0.0; 3]);
            assert_eq!(r.noted(Fault::Jump) + r.noted(Fault::Speed), 1);
            for _ in 0..10 {
                let was = r.hp();
                let shot = Shot { t: r.s.now, from: away, to: b, victim: r.c[1].id, seen: r.s.now.wrapping_sub(100), pellets: 1 };
                r.s.send(&r.c[0], C2S::Fire(shot));
                assert_eq!(r.hp(), was);
                r.pose(1, 0, [0.0; 3]);
                r.pose(0, jump, [0.0; 3]);
                r.s.run(150);
            }
            for _ in 0..20 {
                r.pose(1, 0, [0.0; 3]);
                r.pose(0, jump, [0.0; 3]);
                r.s.run(50);
            }
            let shot = Shot { t: r.s.now, from: away, to: b, victim: r.c[1].id, seen: r.s.now.wrapping_sub(100), pellets: 1 };
            r.s.send(&r.c[0], C2S::Fire(shot));
            assert_eq!(r.hp(), 90, "and then it is a pilot like others");
        }
        // three times as fast as it says it is, up and down
        let mut r = Ring::new(3, Check::On, a, b);
        let mut held = 0;
        for i in 0..100 {
            let k = (i % 20) as f32;
            r.at[0] = plus(a, [0.0, 1.0, 0.0], 7.0 * k.min(20.0 - k));
            r.pose(0, 0, [0.0, 45.0, 0.0]);
            r.pose(1, 0, [0.0; 3]);
            r.s.run(50);
            held += r.s.room().is_held(r.c[0].id, r.s.now) as u32;
        }
        assert!(held > 70, "{held}");
    }

    #[test]
    fn kamikaze_needs_a_real_flight() {
        let (a, b) = places(false);
        let points = |r: &Ring| r.s.room().players[&r.c[0].id].score.points;
        // an explosion next to somebody else than the pilot
        let mut r = Ring::new(2, Check::On, a, b);
        r.c[1].got();
        r.s.send(&r.c[0], C2S::Blast { pos: b, mask: 7, look: [1, 1] });
        r.s.run(50);
        assert_eq!((points(&r), r.noted(Fault::Jump)), (0, 1));
        let got = r.c[1].got();
        assert!(got.iter().any(|m| matches!(m, S2C::Blast { mask: 0, .. })), "but it is seen");
        assert!(!got.iter().any(|m| matches!(m, S2C::Hit { .. })));
        // a leap to it
        let mut r = Ring::new(2, Check::On, a, b);
        r.at[0] = plus(b, [0.0, 1.5, 0.0], 1.0);
        r.pose(0, 1, [0.0; 3]);
        r.s.send(&r.c[0], C2S::Blast { pos: r.at[0], mask: 7, look: [1, 1] });
        assert_eq!(points(&r), 0);
        // a flight there
        let mut r = Ring::new(2, Check::On, a, b);
        let end = plus(b, [0.0, 1.5, 0.0], 1.0);
        let vel = plus(end, a, -1.0).map(|x| x / 4.0);
        for i in 1..=80 {
            r.at[0] = plus(a, vel, i as f32 * 0.05);
            r.pose(0, 0, vel);
            r.pose(1, 0, [0.0; 3]);
            r.s.run(50);
        }
        r.s.send(&r.c[0], C2S::Blast { pos: end, mask: 7, look: [1, 1] });
        assert_eq!((points(&r), r.s.w.faults(2, r.c[0].id)), (6, [0; FAULTS.len()]));
    }

    /// Freestyle: a flight may start anywhere on the map (PLACE TO START), and
    /// go there from anywhere without a crash.
    #[test]
    fn freestyle_starts_anywhere() {
        let mut s = Sim::new(1);
        s.w = World::new(1).on_map("OldForge").with_check(Check::On, maps::data);
        let c = [s.join(1), s.join(2)];
        let mut r = Ring { s, c: c.into(), at: vec![[0.0, 30.0, 0.0], [5.0, 30.0, 0.0]] };
        r.wait(5_000);
        for (i, far) in [[480.0, 90.0, -470.0], [-490.0, 60.0, 300.0], [0.0, 30.0, 0.0]].into_iter().enumerate() {
            r.at[0] = far;
            r.pose(0, i as u8 + 1, [0.0; 3]);
            r.c[1].got();
            r.wait(1_000);
            let seen = r.c[1].got().into_iter().filter_map(|m| match m {
                S2C::States { list, .. } => list.into_iter().find(|l| l.0 == r.c[0].id).map(|l| l.1.pos),
                _ => None,
            });
            let last = seen.last().expect("the others see it");
            assert!(solid::dist(last, far) < 0.1, "it is at {far:?}, seen at {last:?}");
        }
        assert_eq!(r.s.w.faults(1, r.c[0].id), [0; FAULTS.len()]);
        assert!(!r.s.w.rooms[1].is_held(r.c[0].id, r.s.now));
    }

    #[test]
    fn maps_come_and_go_and_may_be_unknown() {
        let (a, b) = places(true);
        let mut r = Ring::new(3, Check::On, a, b);
        r.s.w.rooms[3].vote.current = "Arena of tomorrow".into();
        r.s.w.wait_for_map(3);
        assert!(r.s.room().solid().is_none());
        r.wait(20_000);
        assert_eq!(r.fire(a, b), 10, "nothing is known there");
        assert_eq!(r.s.w.faults(3, r.c[0].id), [0; FAULTS.len()]);
        for c in &r.c {
            r.s.w.leave(3, c.id, &c.out, r.s.now);
        }
        r.s.run(100);
        assert!(r.s.room().checks.map.is_none(), "an empty room keeps nothing");
    }

    /// `cargo test --release cost -- --ignored --nocapture`: a full room, all
    /// with the fastest gun, 30 poses a second each.
    #[test]
    #[ignore]
    fn cost() {
        for map in ["ParisSeine", "Petra"] {
            let m = Solid::read(maps::data(map).unwrap()).unwrap();
            let mut took = [0.0; 2];
            for (k, check) in [Check::Off, Check::On].into_iter().enumerate() {
                let mut s = Sim::new(3);
                s.w = World::new(1).on_map(map).with_check(check, maps::data);
                s.w.wait_for_map(3);
                let c: Vec<Client> = (1..=32).map(|k| s.join(k)).collect();
                for c in &c {
                    s.w.message(3, c.id, C2S::Profile { name: "ACE".into(), craft: [0; 11], arms: [1, 0] }, s.now);
                }
                let (mut spent, mut worst, mut shots) = (0.0f64, 0.0f64, 0);
                for i in 0..60 * 30u32 {
                    s.now = s.now.wrapping_add(33);
                    let epoch = s.room().epoch;
                    let at = |k: usize| {
                        let w = i as f32 * 0.02 + k as f32 * 0.6;
                        plus(m.pad, [(20.0 + 2.0 * k as f32) * w.cos(), 12.0 + (k % 7) as f32 * 3.0, (20.0 + 2.0 * k as f32) * w.sin()], 1.0)
                    };
                    let begin = std::time::Instant::now();
                    for (k, c) in c.iter().enumerate() {
                        let (a, b) = (at(k), at((k + 5) % 32));
                        s.w.message(3, c.id, C2S::State(State { t: s.now, epoch, pos: a, rot: look(plus(b, a, -1.0)), flags: F_ARMED, ..Default::default() }), s.now);
                        if (i + k as u32) % 2 == 0 {
                            shots += 1;
                            s.w.message(3, c.id, C2S::Fire(Shot { t: s.now, from: a, to: b, victim: (k as u16 + 5) % 32 + 1, seen: s.now, pellets: 1 }), s.now);
                        }
                    }
                    let one = begin.elapsed().as_secs_f64();
                    (spent, worst) = (spent + one, worst.max(one));
                    s.w.tick(s.now, i);
                    c.iter().for_each(|c| drop(c.out.now()));
                }
                took[k] = spent / 60.0 * 100.0;
                println!("T {map} {check:?}: {shots} shots, all messages of 32 pilots: {:.3} % of a core, longest 33 ms: {:.2} ms, noted {:?}", took[k], worst * 1000.0, s.w.faults(3, c[0].id));
            }
            assert!(took[1] < 5.0);
        }
    }

    /// Nonsense from games that are not one: no panic.
    #[test]
    fn nonsense_is_survived() {
        let (a, b) = places(false);
        let mut r = Ring::new(3, Check::On, a, b);
        r.s.w.rooms[2] = Ring::new(2, Check::On, a, b).s.w.rooms.into_iter().nth(2).unwrap();
        let odd = [0.0, -0.0, f32::NAN, f32::INFINITY, f32::MIN, 1e-30, 49_999.0, -49_999.0, a[0], a[1], a[2], b[0], b[2], 0.7, -0.7, 90.0];
        let mut k = 1u32;
        let mut next = || {
            k = k.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            k >> 9
        };
        for i in 0..200_000 {
            let mut v = || std::array::from_fn::<f32, 4, _>(|_| odd[next() as usize % odd.len()]);
            let (p, q, rot) = (v(), v(), v());
            let (p, q): (V, V) = ([p[0], p[1], p[2]], [q[0], q[1], q[2]]);
            let t = r.s.now.wrapping_add(next() % 3000).wrapping_sub(1500);
            let id = r.c[i % 2].id;
            let mode = 2 + (i / 2 % 2) as u8;
            let epoch = r.s.w.rooms[mode as usize].epoch;
            let m = match next() % 3 {
                0 => C2S::State(State { t, epoch, pos: p, vel: q, rot, jump: next() as u8 & 1, flags: next() as u8, ..Default::default() }),
                1 => C2S::Fire(Shot { t, from: p, to: q, victim: r.c[1 - i % 2].id, seen: t, pellets: next() as u8 }),
                _ => C2S::Blast { pos: p, mask: next(), look: [1, 1] },
            };
            // straight into the room, and as far as the decoder lets it
            r.s.w.message(mode, id, m.clone(), r.s.now);
            if let Some(m) = C2S::decode(&m.encode()) {
                r.s.w.message(mode, id, m, r.s.now);
            }
            if i % 9 == 0 {
                r.s.run(50);
            }
        }
    }
}
