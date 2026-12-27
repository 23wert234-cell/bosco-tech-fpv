//! The server's rules inside this program: Dogfight and the mini games against
//! bots without a server. `NetClient` talks to it like to any other.
use crate::net::{proto, proto::*, Ev};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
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
    w: RefCell<World>,
    mode: u8,
    out: Arc<Out>,
    id: Cell<u16>,
    /// its clock stands still while the game is paused
    ms: Cell<f64>,
    ticks: Cell<u32>,
    inbox: RefCell<VecDeque<Ev>>,
}

impl Local {
    pub fn new(map: &str, bots: usize, level: u8, seed: u64) -> Local {
        Self::of(3, World::new(seed).with_bots(bots + 1, level).on_map(map))
    }

    /// One of the mini games.
    pub fn mini(at: &'static room::mini::arena::Arena, bots: usize, level: u8, seed: u64) -> Local {
        Self::of(MINI, World::new(seed).with_bots(bots + 1, level).on_arena(at))
    }

    fn of(mode: u8, w: World) -> Local {
        Local {
            w: RefCell::new(w),
            mode,
            out: Arc::default(),
            id: Cell::new(0),
            ms: Cell::new(1000.0),
            ticks: Cell::new(0),
            inbox: RefCell::new(VecDeque::from([Ev::Open])),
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
    }

    pub fn send(&self, m: &[u8]) {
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
        let mut q = self.inbox.borrow_mut();
        if q.is_empty() {
            q.extend(self.out.now().into_iter().map(|m| Ev::Msg(self.ms.get() / 1000.0, m.to_vec())));
        }
        q.pop_front()
    }
}
