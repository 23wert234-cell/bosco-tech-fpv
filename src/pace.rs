//! VSYNC and MAX FPS: how long a frame waits, and what the menu says of it.
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::time::{Duration, Instant};

const WEB: bool = cfg!(target_arch = "wasm32");
/// A cap this close to the screen's rate is the screen's rate (59.94 Hz).
const NEAR: f32 = 1.5;
/// Frames a second of a menu nobody sees: the music goes on.
const AWAY: u32 = 10;

/// BOSCO_NOVSYNC, which --benchmark sets as well: never wait for the screen.
pub fn never() -> bool {
    !WEB && crate::hook::var("BOSCO_NOVSYNC").is_ok()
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
    /// slow frames in a row, and since when nobody waits for the screen
    slow: u8,
    unseen: Option<Instant>,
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

    /// Whether the desktop holds back a window that is covered, minimised or on
    /// another desktop: waiting for the screen then takes a second a frame or
    /// longer, and on a server the flight goes on. `real`: seconds since the
    /// last frame. Now and then it is tried again.
    pub fn unseen(&mut self, online: bool, real: f32) -> bool {
        self.unseen_at(Instant::now(), online, real)
    }

    fn unseen_at(&mut self, now: Instant, online: bool, real: f32) -> bool {
        self.slow = if real > 0.4 { self.slow.saturating_add(1) } else { 0 };
        if !online || self.unseen.is_some_and(|t| now - t > Duration::from_secs(10)) {
            // the first slow frame of the next try is enough
            self.slow = if online { 2 } else { 0 };
            self.unseen = None;
        } else if self.slow >= 3 && self.unseen.is_none() {
            self.unseen = Some(now);
        }
        self.unseen.is_some()
    }

    /// MAX FPS, and a limit for a window that waits for nothing. `still`:
    /// nobody flies, there is only a menu, and whether its window is put away.
    /// Then more pictures than the screen shows are nothing but heat.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub fn cap(&self, cap: u32, still: Option<bool>) -> u32 {
        let most = match (still, self.hz) {
            _ if never() => 0,
            (Some(true), _) => AWAY,
            (Some(false), Some(hz)) => (hz.ceil() as u32).max(60),
            _ if self.unseen.is_some() => 60,
            _ => 0,
        };
        if most > 0 && (cap == 0 || cap > most) { most } else { cap }
    }

    /// What [`Pace::cap`] calls still. `ui`: a menu, a pause or the editor.
    /// With others on a server, or while something is recorded, it isn't: that
    /// goes on whoever looks.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub fn still(ui: bool, online: bool, recorded: bool, hidden: bool) -> Option<bool> {
        (ui && !online && !recorded).then_some(hidden)
    }

    pub fn row(&self, vsync: bool) -> String {
        let stuck = self.answer.load(Relaxed) == 2 && self.opened != Some(vsync);
        match vsync {
            _ if WEB => "SET BY THE BROWSER",
            _ if never() => "OFF (BOSCO_NOVSYNC)",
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
    fn a_window_nobody_sees_flies_on_on_a_server() {
        let (t, s) = (Instant::now(), Duration::from_secs);
        // one slow frame is a map that loads
        let mut p = Pace::default();
        assert!(!p.unseen_at(t, true, 3.0) && !p.unseen_at(t, true, 0.016));
        assert_eq!(p.cap(0, None), 0);
        // one a second
        assert!(!p.unseen_at(t, true, 1.0) && !p.unseen_at(t, true, 1.0) && p.unseen_at(t, true, 1.0));
        assert_eq!((p.cap(0, None), p.cap(240, None), p.cap(30, None)), (60, 60, 30));
        assert!(p.unseen_at(t + s(5), true, 0.016));
        // tried again: still hidden, or back
        assert!(!p.unseen_at(t + s(11), true, 0.016) && p.unseen_at(t + s(12), true, 1.0));
        assert!(!p.unseen_at(t + s(23), true, 0.016) && !p.unseen_at(t + s(24), true, 0.016));
        // alone it is as it was
        for _ in 0..9 {
            assert!(!p.unseen_at(t + s(30), false, 1.0));
        }
    }

    #[test]
    fn a_menu_draws_what_the_screen_shows_and_hardly_anything_when_put_away() {
        let p = Pace { hz: Some(143.98), ..Default::default() };
        let menu = |cap| p.cap(cap, Some(false));
        assert_eq!((menu(0), menu(240), menu(144), menu(60)), (144, 144, 144, 60));
        assert_eq!((p.cap(0, Some(true)), p.cap(60, Some(true))), (10, 10));
        // a flight is as fast as it was
        assert_eq!((p.cap(0, None), p.cap(240, None)), (0, 240));
        // a slow or unknown screen is no reason for a sluggish pointer
        assert_eq!(Pace { hz: Some(30.0), ..Default::default() }.cap(0, Some(false)), 60);
        assert_eq!(Pace::default().cap(0, Some(false)), 0);
    }

    #[test]
    fn only_a_menu_of_ones_own_is_still() {
        assert_eq!((Pace::still(true, false, false, false), Pace::still(true, false, false, true)), (Some(false), Some(true)));
        // a flight; a lobby or a server; a recording
        assert_eq!([Pace::still(false, false, false, true), Pace::still(true, true, false, true), Pace::still(true, false, true, true)], [None; 3]);
    }

    #[test]
    fn a_menu_waits_after_its_picture_is_shown_and_only_once() {
        use macroquad::miniquad::pace::{rest_until, shown};
        let (t, s) = (Instant::now(), Duration::from_millis);
        rest_until(t + s(60));
        assert!(t.elapsed() < s(50));
        shown();
        assert!(t.elapsed() >= s(60));
        let t = Instant::now();
        shown();
        assert!(t.elapsed() < s(50));
        // and there: with the picture out, before the next events
        for (file, swap) in [
            (include_str!("../vendor-miniquad/src/native/linux_x11.rs"), "swap(egl_display, egl_surface);"),
            (include_str!("../vendor-miniquad/src/native/linux_x11.rs"), "glx.swap_buffers(display.display, glx_window);"),
            (include_str!("../vendor-miniquad/src/native/linux_wayland.rs"), "(libegl.eglSwapBuffers)(egl_display, egl_surface);"),
            (include_str!("../vendor-miniquad/src/native/windows.rs"), "SwapBuffers(display.dc);"),
        ] {
            let after = file.rsplit(swap).next().unwrap();
            assert!(after.find("crate::pace::shown();").is_some_and(|at| at < 160), "{swap}");
        }
    }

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
        let cap = p(Some(48.0)).most(0);
        let slow = |fps: f32| {
            let mut w = crate::light::Watch::default();
            (0..2000).any(|_| w.frame(&crate::light::Flown { dt: 1.0 / fps, work: None, level: 1, cap, map: "", busy: false }))
        };
        assert!(!slow(48.0), "48 FPS on a screen of 48 Hz");
        assert!(slow(40.0), "40 FPS there are slow");
    }
}
