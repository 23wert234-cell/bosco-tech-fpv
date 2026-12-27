//! The screen stays on while somebody flies. A radio or a controller is no
//! input for the desktop, which would dim and lock in the middle of a race.
//!
//! In the browser that is a wake lock (web/touch.js), on Linux the D-Bus
//! services below. They forget a program with its connection, so nothing is
//! left behind however the game ends. A thread of its own talks to them: no
//! frame waits, and where there is no bus nothing happens.

/// How long the screen stays on after the last flight or use of a controller.
const AFTER: f64 = 180.0;
/// So far an axis has to go to be in use: a stick at rest trembles.
const MOVED: i32 = 2500;

/// Is the game in use, as far as the desktop can't see it?
#[derive(Default)]
pub struct Use {
    last: Option<f64>,
    axes: Option<[i16; 8]>,
    btns: u32,
}

impl Use {
    /// `flying` is also watching a ghost. A menu, a pause or a finished flight
    /// that nobody comes back to lets the screen go off.
    pub fn step(&mut self, now: f64, flying: bool, axes: Option<[i16; 8]>, btns: u32, minimized: bool) -> bool {
        let far = |a: [i16; 8], b: [i16; 8]| a.iter().zip(b).any(|(a, b)| (*a as i32 - b as i32).abs() > MOVED);
        // (a controller that was just plugged in is not in use yet)
        let moved = matches!((axes, self.axes), (Some(a), Some(b)) if far(a, b));
        if moved || self.axes.is_none() || axes.is_none() {
            self.axes = axes;
        }
        if flying || moved || btns != self.btns {
            self.last = Some(now);
        }
        self.btns = btns;
        !minimized && self.last.is_some_and(|t| now - t < AFTER)
    }
}

/// Tells the system when `on` changes.
#[derive(Default)]
pub struct Awake {
    on: bool,
    #[cfg(target_os = "linux")]
    to: Option<std::sync::mpsc::Sender<bool>>,
}

impl Awake {
    pub fn set(&mut self, on: bool) {
        if std::mem::replace(&mut self.on, on) == on {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        crate::platform::awake(on);
        #[cfg(target_os = "linux")]
        {
            let to = self.to.get_or_insert_with(|| bus::start(bus::address()));
            // (without the thread there is nobody to tell)
            let _ = to.send(on);
        }
    }
}

#[cfg(target_os = "linux")]
mod bus;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_stays_on_for_who_flies_or_uses_a_controller() {
        let still = Some([0i16, 0, -32767, 0, 0, 0, 0, 0]);
        let mut u = Use::default();
        assert!(!u.step(0.0, false, still, 0, false), "a menu nobody has touched");
        // a flight, however long
        for t in 1..2000 {
            assert!(u.step(t as f64, true, still, 0, false));
        }
        // a pause that somebody forgot
        assert!(u.step(2100.0, false, still, 0, false) && !u.step(2180.0, false, still, 0, false));
        // sticks tremble at rest, and creep
        for t in 0..100 {
            let mut a = still.unwrap();
            a[1] = if t % 2 == 0 { 300 } else { -300 };
            assert!(!u.step(2200.0 + t as f64, false, Some(a), 0, false));
        }
        // the controller in a menu: a stick, then a button
        let mut a = still.unwrap();
        a[1] = 20_000;
        assert!(u.step(3000.0, false, Some(a), 0, false) && u.step(3179.0, false, Some(a), 0, false) && !u.step(3181.0, false, Some(a), 0, false));
        assert!(u.step(4000.0, false, Some(a), 1, false));
        // unplugged and back is nobody at the controller
        assert!(!u.step(5000.0, false, None, 1, false) && !u.step(5001.0, false, still, 1, false));
        // on the taskbar nobody looks, whatever goes on
        assert!(!u.step(6000.0, true, still, 1, true) && u.step(6001.0, true, still, 1, false));
    }
}
