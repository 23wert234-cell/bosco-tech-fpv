//! AUTO SHOOT: while a radio steers, which has no button a thumb can reach, the
//! guns of a Dogfight fire by themselves when they point at an opponent. They
//! don't help with that: where a shot goes is for the pilot and the spread.
use super::*;
use crate::net::proto::{gun, V_DOWN, V_SAFE};
use crate::pvp::{first_hit, hit_radius, ray, Guns};
use crate::wing::Scene;

/// s on the target before the first shot, as somebody with a button needs
const DELAY: f32 = 0.15;
/// it stops before a shot that makes the guns hotter than this (they lock at
/// 1), and goes on when they are down here
const HOT: f32 = 0.8;
const COOLED: f32 = 0.4;
/// s after a start in which the server's word about the protection may still
/// be on its way
const FRESH: f32 = 1.0;
/// s in the menu after which the server lets nobody be hit any more
const AWAY: f32 = 5.0;

/// Does a radio steer? No gamepad, keys or glass, and not one that is only
/// plugged in.
pub fn radio() -> bool {
    use ::std::sync::atomic::Ordering::Relaxed;
    let there = PAD_RAW.lock().unwrap().is_some();
    there && PAD_LATCH.load(Relaxed) && !touch::glass() && (pad_kind() == 1 || PAD_RADIO.load(Relaxed))
}

/// May the guns fire at somebody with these flags in `Vitals`, so long in the
/// menu?
pub fn fair(vital: (u8, u8), away: f32) -> bool {
    vital.0 > 0 && vital.1 & (V_SAFE | V_DOWN) == 0 && away < AWAY
}

/// Would at least half of all shots along `dir`, or a quarter of the pellets, hit one of `targets` (id,
/// place, class) that is `fair`? `free` is the way in that direction.
#[allow(clippy::too_many_arguments)]
pub fn aimed(sc: &Scene, guns: &Guns, at: Vec3, dir: Vec3, up: Vec3, free: f32, targets: &[(u16, Vec3, usize)], fair: impl Fn(u16) -> bool) -> bool {
    let range = gun(guns.kind).range;
    let seen = |&&(id, p, class): &&(u16, Vec3, usize)| {
        let (to, t) = (p - at, (p - at).dot(dir));
        let far = to.length();
        t > 0.0 && far < range && (to - dir * t).length() < hit_radius(class, t) + 1.5 * guns.spread() * t && fair(id)
            // (half a metre: it may lie on the ground)
            && ray(sc, at, to / far, far) > far - 0.5
    };
    let good: Vec<u16> = targets.iter().filter(seen).map(|t| t.0).collect();
    if good.is_empty() {
        return false;
    }
    const AT: [f32; 5] = [-0.8, -0.4, 0.0, 0.4, 0.8];
    let hits = |x: f32, y: f32| first_hit(at, guns.scatter(dir, up, x, y), free, targets.iter().copied()).is_some_and(|h| good.contains(&h.0));
    let n = AT.iter().flat_map(|&x| AT.map(|y| (x, y))).filter(|&(x, y)| hits(x, y)).count();
    n * if gun(guns.kind).pellets > 1 { 4 } else { 2 } > 25
}

#[derive(Default)]
pub struct Auto {
    /// s the guns have pointed at somebody
    on: f32,
    /// they cool down
    rest: bool,
    fresh: f32,
}

impl Auto {
    /// At a new place.
    pub fn start(&mut self) {
        *self = Auto { fresh: FRESH, ..Auto::default() };
    }

    /// Does it pull the trigger? `safe`: one's own protection, which a shot ends.
    pub fn step(&mut self, guns: &Guns, aimed: bool, safe: bool, dt: f32) -> bool {
        self.fresh = if safe { 0.0 } else { self.fresh - dt };
        self.on = if aimed { self.on + dt } else { 0.0 };
        self.rest = if self.rest { guns.heat > COOLED } else { guns.heat + gun(guns.kind).heat > HOT };
        // (1e-4: sums of frame times)
        self.on > DELAY - 1e-4 && !self.rest && !guns.jammed && !safe && self.fresh <= 0.0
    }
}

/// The button of a radio, which may be a switch that stays where it is put. One
/// that was on before the guns were ready, or until they locked, fires again
/// only after it has been off.
#[derive(Default)]
pub struct Switch {
    stuck: bool,
}

impl Switch {
    pub fn step(&mut self, held: bool, ready: bool, jammed: bool) -> bool {
        self.stuck = held && (self.stuck || !ready || jammed);
        held && !self.stuck
    }
}

#[cfg(test)]
mod tests;
