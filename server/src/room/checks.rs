//! The server's own look at what games tell: free ways for shots, possible
//! movements (../envelope.rs, ../solid.rs). What can't be is not counted;
//! nobody is thrown out for it.
use super::envelope::{can_aim, limits, Around, Fault, FAULTS};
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
/// Kamikaze: walls and ground so close to a blast may be gone, m
const HOLE: f32 = 30.0;

#[derive(Default)]
pub struct Checks {
    pub check: Check,
    source: Option<Source>,
    /// the map whose solid things are here or being read
    map: Option<(String, Arc<OnceLock<Option<Solid>>>)>,
    log_at: u32,
}

impl Checks {
    fn solid(&self, map: &str) -> Option<&Solid> {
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
        let Some(source) = c.source.filter(|_| c.check != Check::Off && self.mode >= 2) else { return };
        // one at a time, however fast the maps change
        if c.map.as_ref().is_some_and(|m| m.0 == self.vote.current || m.1.get().is_none()) {
            return;
        }
        let slot = Arc::new(OnceLock::new());
        c.map = Some((self.vote.current.clone(), slot.clone()));
        let map = self.vote.current.clone();
        let read = move || {
            let s = source(&map).and_then(Solid::read);
            if s.is_none() {
                eprintln!("check: no data for {map}, walls are not checked there");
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
        if self.checks.check == Check::Off || self.mode == 1 {
            return;
        }
        // Freestyle has no rules; the courses of a race have other worlds
        let solid = if self.mode >= 2 { self.checks.solid(&self.vote.current) } else { None };
        let full = self.blasts.len() >= MAX_BLASTS;
        let blasts = &self.blasts;
        let holes = |p: [f32; 3]| full || blasts.iter().any(|b| solid::dist(b.pos, p) < HOLE);
        let Some(p) = self.players.get_mut(&id).filter(|p| p.old.is_none()) else { return };
        if let Some(d) = p.down.or(p.fight.down_at()) {
            p.motion.down(d);
        }
        let a = Around { class: p.craft[0], round: self.round, solid, holes: &holes, starts: self.mode >= 2 };
        if let Some(f) = p.motion.step(s, now, &a) {
            self.fault(id, f);
        }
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
        self.shot_fault(id, shot).is_some_and(|f| self.fault(id, f))
    }

    fn shot_fault(&self, id: u16, shot: &Shot) -> Option<Fault> {
        let Shot { t, from, to, victim, seen, .. } = *shot;
        let p = self.players.get(&id)?;
        if !can_aim(p.motion.poses.iter(), t, [0, 1, 2].map(|i| to[i] - from[i])) {
            return Some(Fault::Aim);
        }
        let m = self.solid()?;
        if m.is_inside(from) {
            return Some(Fault::Inside);
        }
        // the muzzle is on this pilot's side of the wall
        let poses = &p.motion.poses;
        if let Some(l) = poses.iter().rev().find(|s| since(t, s.t) >= 0).or(poses.front()) {
            let gap = (since(t, l.t).abs() as f32 / 1000.0).min(0.3);
            if m.is_through(l.pos, from, 1.0 + 0.3 * (limits(p.craft[0]).0 * gap)) {
                return Some(Fault::Blocked);
            }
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
        eprintln!("check: {} pilot {id} {}: {}", ["RACING", "FREESTYLE", "KAMIKAZE", "DOGFIGHT"][mode as usize & 3], p.name, list.join(", "));
    }
}
