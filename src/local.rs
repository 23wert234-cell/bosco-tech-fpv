//! The server's rules inside this program: Dogfight and the mini games against
//! bots without a server. `NetClient` talks to it like to any other.
use crate::net::{proto, proto::*, Ev};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;

#[cfg(test)]
#[path = "../server/src/maps.rs"]
pub mod maps;
#[allow(dead_code)]
#[path = "../server/src/room.rs"]
pub mod room;
#[allow(dead_code)]
#[path = "../server/src/solid.rs"]
pub mod solid;
#[allow(dead_code)]
#[path = "../server/src/votes.rs"]
mod votes;
pub use votes::{allowed, name_now, name_shown, name_typed, needed_votes, MAPS};
#[cfg(test)]
pub use votes::{PEACEFUL, REMADE};
use room::{Out, World};

const TICK_MS: f64 = 33.0;

pub struct Local {
    w: Rc<RefCell<World>>,
    mode: u8,
    out: Arc<Out>,
    id: Cell<u16>,
    /// its clock stands still while the game is paused
    ms: Cell<f64>,
    ticks: Rc<Cell<u32>>,
    inbox: RefCell<VecDeque<Ev>>,
    #[cfg(test)]
    line: line::Line,
}

impl Local {
    pub fn new(map: &str, bots: usize, level: u8, seed: u64) -> Local {
        Self::of(3, World::new(seed).with_bots(bots + 1, level).on_map(map))
    }

    /// One of the mini games.
    pub fn mini(at: &'static room::mini::arena::Arena, bots: usize, level: u8, seed: u64) -> Local {
        Self::of(MINI, World::new(seed).with_bots(bots + 1, level).on_arena(at))
    }

    pub fn front(map: &str, bots: usize, level: u8, seed: u64) -> Local {
        Self::of(FRONT, World::new(seed).with_front_bots(bots + 1, level).on_map(map))
    }

    /// The ground of this map, which the game has itself.
    pub fn put_land(&self, map: &str, land: solid::Solid) {
        self.w.borrow_mut().put_land(map, land);
    }

    #[cfg(test)]
    pub fn kamikaze(map: &str) -> Local {
        Self::of(2, World::new(1).with_targets(maps::rounds).on_map(map))
    }

    fn of(mode: u8, w: World) -> Local {
        Local {
            w: Rc::new(RefCell::new(w)),
            mode,
            out: Arc::default(),
            id: Cell::new(0),
            ms: Cell::new(1000.0),
            ticks: Rc::default(),
            inbox: RefCell::new(VecDeque::from([Ev::Open])),
            #[cfg(test)]
            line: Default::default(),
        }
    }

    pub fn ms(&self) -> f64 {
        self.ms.get()
    }

    pub fn advance(&self, dt: f32) {
        self.ms.set(self.ms.get() + dt as f64 * 1000.0);
        while self.ms.get() > 1000.0 + self.ticks.get() as f64 * TICK_MS {
            self.ticks.set(self.ticks.get() + 1);
            self.w.borrow_mut().tick(self.ms.get() as u32, self.ticks.get());
        }
        #[cfg(test)]
        self.carry();
    }

    pub fn send(&self, m: &[u8]) {
        #[cfg(test)]
        if self.line.lag.get() > 0.0 {
            self.line.up.borrow_mut().push_back((self.ms.get() + self.line.lag.get(), m.to_vec()));
            return;
        }
        self.take(m);
    }

    fn take(&self, m: &[u8]) {
        let (now, mut w) = (self.ms.get() as u32, self.w.borrow_mut());
        match C2S::decode(m) {
            Some(C2S::Hello { key, name, craft, caps, arms, .. }) => {
                if let Ok(id) = w.join(self.mode, key, &name, craft, caps, arms, self.out.clone(), now) {
                    self.id.set(id);
                }
            }
            Some(m) => {
                w.message(self.mode, self.id.get(), m, now);
            }
            None => {}
        }
    }

    pub fn recv(&self) -> Option<Ev> {
        #[cfg(test)]
        if self.line.lag.get() > 0.0 {
            return self.late();
        }
        let mut q = self.inbox.borrow_mut();
        if q.is_empty() {
            q.extend(self.out.now().into_iter().map(|m| Ev::Msg(self.ms.get() / 1000.0, m.to_vec())));
        }
        q.pop_front()
    }
}

/// For tests: more than one game on this server, and a line that takes time.
#[cfg(test)]
mod line {
    use super::*;

    #[derive(Default)]
    pub struct Line {
        pub lag: Cell<f64>,
        pub up: RefCell<VecDeque<(f64, Vec<u8>)>>,
        down: RefCell<VecDeque<(f64, Vec<u8>)>>,
    }

    impl Local {
        /// A second game on the same server.
        pub fn beside(&self) -> Local {
            Local {
                w: self.w.clone(),
                mode: self.mode,
                out: Arc::default(),
                id: Cell::new(0),
                ms: self.ms.clone(),
                ticks: self.ticks.clone(),
                inbox: RefCell::new(VecDeque::from([Ev::Open])),
                line: Line::default(),
            }
        }

        /// ms that everything takes from now on, there as well as back.
        pub fn lag(&self, ms: f64) {
            self.line.lag.set(ms);
        }

        pub fn quit(&self) {
            self.w.borrow_mut().leave(self.mode, self.id.get(), &self.out, self.ms.get() as u32);
        }

        pub(super) fn carry(&self) {
            let due = |q: &RefCell<VecDeque<(f64, Vec<u8>)>>| {
                let mut q = q.borrow_mut();
                if q.front().is_some_and(|m| m.0 <= self.ms.get()) { q.pop_front() } else { None }
            };
            while let Some((_, m)) = due(&self.line.up) {
                self.take(&m);
            }
        }

        pub(super) fn late(&self) -> Option<Ev> {
            if let Some(e) = self.inbox.borrow_mut().pop_front() {
                return Some(e);
            }
            let mut q = self.line.down.borrow_mut();
            q.extend(self.out.now().into_iter().map(|m| (self.ms.get() + self.line.lag.get(), m.to_vec())));
            if q.front().is_some_and(|m| m.0 <= self.ms.get()) {
                q.pop_front().map(|m| Ev::Msg(self.ms.get() / 1000.0, m.1))
            } else {
                None
            }
        }
    }
}
