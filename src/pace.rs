//! VSYNC and MAX FPS: how long a frame waits, and what the menu says of it.
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::time::{Duration, Instant};

const WEB: bool = cfg!(target_arch = "wasm32");
/// A cap this close to the screen's rate is the screen's rate (59.94 Hz).
const NEAR: f32 = 1.5;

/// TRYP_NOVSYNC, which --benchmark sets as well: never wait for the screen.
pub fn never() -> bool {
    !WEB && std::env::var("TRYP_NOVSYNC").is_ok()
}

/// Whether the row has anything to choose.
pub fn free() -> bool {
    !WEB && !never()
}

#[derive(Default)]
pub struct Pace {
    /// what the window opened with, and what the driver was last asked for
    opened: Option<bool>,
    asked: Option<bool>,
    /// 0 no answer yet, 1 done, 2 not possible while the game runs
    answer: Arc<AtomicU8>,
    hz: Option<f32>,
    looked: Option<Instant>,
    /// when the last frame was let go
    last: Option<Instant>,
}

impl Pace {
    /// Once a frame. `look`: the screen may have changed, ask about it.
    pub fn frame(&mut self, vsync: bool, look: bool) {
        if WEB {
            return;
        }
        let on = vsync && !never();
        self.opened.get_or_insert(on);
        if self.asked != Some(on) {
            self.asked = Some(on);
            let answer = self.answer.clone();
            // on the thread that has the context
            unsafe { macroquad::prelude::get_internal_gl() }.quad_context.run_gl(Box::new(move |_| {
                answer.store(if macroquad::miniquad::pace::set_swap_interval(on as i32) { 1 } else { 2 }, Relaxed);
            }));
        }
        if self.looked.is_none_or(|t| look && t.elapsed().as_secs_f32() > 1.0) {
            self.looked = Some(Instant::now());
            self.hz = macroquad::miniquad::pace::screen_hz();
        }
    }

    pub fn row(&self, vsync: bool) -> String {
        let stuck = self.answer.load(Relaxed) == 2 && self.opened != Some(vsync);
        match vsync {
            _ if WEB => "SET BY THE BROWSER",
            _ if never() => "OFF (TRYP_NOVSYNC)",
            true if stuck => "ON - RESTART THE GAME",
            false if stuck => "OFF - RESTART THE GAME",
            true => "ON",
            false => "OFF",
        }
        .into()
    }

    /// One line below the rows.
    pub fn note(&self, vsync: bool) -> &'static str {
        if WEB {
            ""
        } else if vsync && !never() {
            "ON: NO TEARING, LESS HEAT. NEVER FASTER THAN THE SCREEN"
        } else {
            "OFF: SHOWS WHAT THE COMPUTER CAN DO, MAY TEAR. SOME WAYLAND DESKTOPS HOLD THE SCREEN'S RATE ANYWAY"
        }
    }

    pub fn cap_row(&self, cap: u32, vsync: bool) -> String {
        cap_label(cap, vsync && !never() && !WEB, self.hz)
    }

    /// The most frames that can come, 0 if nobody knows a limit. For who
    /// judges whether the game is slow: 50 FPS on a screen of 50 Hz are not.
    pub fn most(&self, cap: u32) -> u32 {
        match self.hz.map(|hz| hz.round() as u32) {
            Some(hz) if cap == 0 || hz < cap => hz,
            _ => cap,
        }
    }

    /// How long to sleep now, at the end of a frame.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub fn rest(&mut self, now: Instant, cap: u32, vsync: bool) -> Duration {
        if cap == 0 {
            self.last = None;
            return Duration::ZERO;
        }
        let mut fps = cap as f64;
        // The screen does it better: two that count the same frames would get
        // in each other's way and miss refreshes. Only there in case the
        // driver was told not to wait.
        if vsync && !never() && self.hz.is_some_and(|hz| cap as f32 > hz - NEAR) {
            fps *= 1.05;
        }
        let each = Duration::from_secs_f64(1.0 / fps);
        // from one frame to the next, so sleeping a little long evens out
        let due = match self.last {
            Some(t) if t <= now && t + each * 2 > now => t + each,
            Some(t) if t > now => now + each,
            _ => now,
        };
        self.last = Some(due);
        if due > now { due - now } else { Duration::ZERO }
    }
}

fn cap_label(cap: u32, vsync: bool, hz: Option<f32>) -> String {
    let own = if cap == 0 { "UNLIMITED".to_string() } else { format!("{cap} FPS") };
    match hz {
        Some(hz) if vsync && (cap == 0 || cap as f32 > hz + NEAR) => format!("{own} (SCREEN: {hz:.0} HZ)"),
        None if vsync && cap == 0 => format!("{own} (VSYNC)"),
        _ => own,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cap_promises_no_more_than_the_screen_gives() {
        let l = |cap, vsync, hz| cap_label(cap, vsync, hz);
        assert_eq!(l(0, true, Some(59.94)), "UNLIMITED (SCREEN: 60 HZ)");
        assert_eq!(l(240, true, Some(144.0)), "240 FPS (SCREEN: 144 HZ)");
        assert_eq!(l(60, true, Some(59.94)), "60 FPS");
        assert_eq!(l(60, true, Some(144.0)), "60 FPS");
        assert_eq!(l(0, true, None), "UNLIMITED (VSYNC)");
        assert_eq!(l(0, false, Some(60.0)), "UNLIMITED");
        assert_eq!(l(240, false, Some(60.0)), "240 FPS");
    }

    /// Frames per second of 1000 frames that need `work` ms, asleep 0.1 ms
    /// longer than asked; `screen` lets them go only at its refreshes.
    fn fps(p: &mut Pace, cap: u32, vsync: bool, work: f64, screen: Option<f64>) -> f64 {
        let ms = |v: f64| Duration::from_secs_f64(v / 1000.0);
        let from = Instant::now();
        let mut now = from;
        for _ in 0..1000 {
            now += ms(work);
            let rest = p.rest(now, cap, vsync);
            if rest > Duration::ZERO {
                now += rest + ms(0.1);
            }
            if let Some(hz) = screen {
                let n = ((now - from).as_secs_f64() * hz - 1e-6).ceil();
                now = from + Duration::from_secs_f64(n / hz);
            }
        }
        1000.0 / (now - from).as_secs_f64()
    }

    #[test]
    fn the_cap_is_kept_and_does_not_fight_the_screen() {
        let mut p = Pace { hz: Some(59.94), ..Default::default() };
        for cap in [60, 120, 144, 240] {
            let f = fps(&mut p, cap, false, 1.0, None);
            assert!((f / cap as f64 - 1.0).abs() < 0.01, "{cap}: {f}");
        }
        assert!((fps(&mut p, 0, false, 2.0, None) - 500.0).abs() < 1.0);
        // slower than the cap: no rest, and no debt that is paid by a rush
        assert!((fps(&mut p, 240, false, 10.0, None) - 100.0).abs() < 0.1);
        assert!(p.rest(Instant::now() + Duration::from_secs(60), 240, false) <= Duration::from_millis(5));
        // 60 FPS on a screen of 59.94 Hz: every refresh has its frame
        for cap in [0, 60, 240] {
            let f = fps(&mut p, cap, true, 3.0, Some(59.94));
            assert!((f - 59.94).abs() < 0.1, "{cap}: {f}");
        }
        // and if the driver was told not to wait, the cap still holds
        assert!(fps(&mut p, 60, true, 3.0, None) < 64.0);
    }

    #[test]
    fn a_slow_screen_is_no_slow_game() {
        let p = |hz| Pace { hz, ..Default::default() };
        assert_eq!([p(Some(50.0)).most(0), p(Some(50.0)).most(60), p(Some(144.0)).most(60), p(None).most(0), p(None).most(120)], [50, 50, 60, 0, 120]);
        let mut w = crate::light::Watch::default();
        let most = p(Some(48.0)).most(0);
        assert!(!(0..2000).any(|_| w.slow(1.0 / 48.0, 1, most)), "48 FPS on a screen of 48 Hz");
        let mut w = crate::light::Watch::default();
        assert!((0..2000).any(|_| w.slow(1.0 / 40.0, 1, most)), "40 FPS there are slow");
    }
}
