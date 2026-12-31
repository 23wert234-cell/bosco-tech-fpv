//! What the pages of src/calpage.rs measure: which axis each stick has, which
//! way it goes and how far, and what is saved of it.
use super::*;

/// A walk through the pages, for the eight axes a controller can have.
pub struct Walk {
    /// the arrow that is shown: left up, left right, right up, right right
    pub step: usize,
    /// for each stick, up and right: the axis (usize::MAX before it is found)
    /// and its sign
    pub ax: [[usize; 2]; 2],
    pub sgn: [[f32; 2]; 2],
    /// everything the axes have shown
    pub lo: [f32; 8],
    pub hi: [f32; 8],
    /// where they lay at the start
    pub rest: [f32; 8],
    armed: bool,
    /// the found axes as they were, and for how long
    still: ([f32; 8], f32),
    /// for how long it has been here again; None as long as it is gone
    here: Option<f32>,
    /// a radio: what jumps from one end to the other is a switch
    pub switches: bool,
    /// the axes a frame ago, and those that jumped and have not come back
    was: Option<[f32; 8]>,
    thrown: [bool; 8],
    /// where the axes lay when one last moved, and for how long since
    quiet: ([f32; 8], f32),
}

/// As fast as no thumb: more than half of the travel from one frame to the next.
const JUMP: f32 = 0.45 * 65534.0;
/// Without any movement for so long somebody needs help.
const LONG: f32 = 10.0;

/// A controller that comes back tells its axes one by one.
const SETTLES: f32 = 0.3;

impl Walk {
    pub const NEW: Walk = Walk {
        step: 0,
        ax: [[usize::MAX; 2]; 2],
        sgn: [[0.0; 2]; 2],
        lo: [f32::MAX; 8],
        hi: [f32::MIN; 8],
        rest: [0.0; 8],
        armed: false,
        still: ([0.0; 8], 0.0),
        here: None,
        switches: false,
        was: None,
        thrown: [false; 8],
        quiet: ([0.0; 8], 0.0),
    };

    /// From the start, with the sticks as they lie now.
    pub fn start(raw: Option<[i16; 8]>) -> Walk {
        let mut w = Walk { rest: raw.map_or([0.0; 8], |r| r.map(f32::from)), here: raw.map(|_| SETTLES), armed: raw.is_some(), ..Self::NEW };
        w.record(raw);
        w
    }

    /// For a radio or not.
    pub fn of(self, radio: bool) -> Walk {
        Walk { switches: radio, ..self }
    }

    /// The arrow is there, and nothing at all has moved for a long time.
    pub fn stuck(&self) -> bool {
        self.quiet.1 >= LONG
    }

    /// Does one of the first axes lie at the top, although a radio has to begin
    /// with its throttle at the bottom?
    pub fn starts_high(&self) -> bool {
        self.switches && self.step == 0 && self.rest[..4].iter().any(|v| *v > 0.8 * 32767.0)
    }

    /// Every axis is recorded on all pages, so nothing that is moved is lost.
    pub fn record(&mut self, raw: Option<[i16; 8]>) {
        for (a, v) in raw.into_iter().flatten().enumerate() {
            self.lo[a] = self.lo[a].min(v as f32);
            self.hi[a] = self.hi[a].max(v as f32);
        }
    }

    /// Follow the arrows for a frame; true when the last one is done. The
    /// largest way from the rest counts, so sticks with other axes or other
    /// directions than usual end up right.
    pub fn follow(&mut self, raw: Option<[i16; 8]>, max: &[f32; 8], dt: f32) -> bool {
        let moved = raw.is_some_and(|r| r.iter().zip(self.quiet.0).any(|(v, q)| (*v as f32 - q).abs() > 2500.0));
        self.quiet = if moved { (raw.unwrap().map(f32::from), 0.0) } else { (self.quiet.0, self.quiet.1 + dt) };
        let Some(r) = raw.map(|r| r.map(f32::from)) else {
            self.was = None;
            self.here = None;
            self.armed = false;
            return false;
        };
        let here = self.here.map_or(0.0, |t| t + dt);
        if here < SETTLES {
            self.here = Some(here);
            return false;
        }
        if self.here.replace(here).is_some_and(|t| t < SETTLES) {
            self.rest = r;
        }
        if self.switches {
            for a in 0..8 {
                let back = (r[a] - self.rest[a]).abs() < 0.1 * 32767.0;
                let jumps = (r[a] - self.was.unwrap_or(self.rest)[a]).abs() > JUMP;
                self.thrown[a] = !back && (self.thrown[a] || jumps);
            }
            self.was = Some(r);
        }
        let th = (max.iter().copied().fold(0.25, f32::max) * 0.2).max(100.0);
        let known = |a: usize| self.ax.iter().flatten().any(|&k| k == a);
        // an axis that has its place can't be the next one too
        let (mut best, mut d) = (None, 0.0f32);
        for a in (0..8).filter(|&a| !known(a) && !self.thrown[a]) {
            if (r[a] - self.rest[a]).abs() > d.abs() {
                (best, d) = (Some(a), r[a] - self.rest[a]);
            }
        }
        // the next arrow waits until the stick is back, or stays where it is:
        // most throttles don't spring back
        let back = (0..8).filter(|&a| known(a)).all(|a| (r[a] - self.rest[a]).abs() < th * 0.3);
        if (0..8).filter(|&a| known(a)).any(|a| (r[a] - self.still.0[a]).abs() > th * 0.1) {
            self.still = (r, 0.0);
        }
        self.still.1 += dt;
        self.armed |= d.abs() < th * 0.3 && (back || self.still.1 > 0.4);
        if let Some(a) = best.filter(|_| self.armed && d.abs() > th) {
            let (stick, way) = (self.step / 2, self.step % 2);
            self.ax[stick][way] = a;
            self.sgn[stick][way] = d.signum();
            self.step += 1;
            self.armed = false;
            self.still = (r, 0.0);
        }
        self.step >= 4
    }

    /// `range`: how far the system says the axes go, 0 if it doesn't.
    pub fn result(&self, kind: u8, limit_thr: bool, range: &[f32; 8]) -> PadCal {
        let (ax, sgn) = cal_axes_sgn(kind, &self.ax, &self.sgn);
        let ch = ax.map(|a| match swept(self.lo[a], self.hi[a], self.rest[a]) {
            Some(c) => c,
            // joydev axes are centred: -range..+range (min 0 put the centre
            // of a never-walked axis at half travel)
            None if range[a] > 1.0 => AxisCal { min: -range[a], max: range[a] },
            None => AxisCal { min: 0.0, max: 0.0 },
        });
        PadCal { ver: 3, kind, ch, ax, sgn, limit_thr }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;
    const FULL: f32 = 32767.0;

    /// A controller on the desk: which axis and sign its sticks have (pitch,
    /// roll, yaw, throttle; up and right are +1), how far its axes go, and if
    /// its throttle springs back.
    #[derive(Clone, Copy)]
    struct Pad {
        ax: [usize; 4],
        up: [f32; 4],
        far: f32,
        springs: bool,
        axes: usize,
        plugged: bool,
        at: [f32; 4],
        max: [f32; 8],
    }

    const GAMEPAD: Pad = Pad { ax: [3, 2, 0, 1], up: [-1.0, 1.0, 1.0, -1.0], far: FULL, springs: true, axes: 6, plugged: true, at: [0.0; 4], max: [0.25; 8] };
    const RADIO: Pad = Pad { ax: [3, 0, 1, 2], up: [1.0; 4], springs: false, axes: 8, at: [0.0, 0.0, 0.0, -1.0], ..GAMEPAD };

    impl Pad {
        fn raw(&mut self) -> Option<[i16; 8]> {
            let mut r = [0i16; 8];
            for i in (0..4).filter(|&i| self.ax[i] < self.axes) {
                r[self.ax[i]] = (self.at[i] * self.up[i] * self.far) as i16;
                self.max[self.ax[i]] = self.max[self.ax[i]].max((r[self.ax[i]] as f32).abs());
            }
            self.plugged.then_some(r)
        }
        fn range(&self) -> [f32; 8] {
            std::array::from_fn(|a| if a < self.axes { FULL } else { 0.0 })
        }
        /// Moves a stick to a place in a quarter of a second and waits as long.
        fn go(&mut self, w: &mut Walk, i: usize, to: f32) -> bool {
            let from = self.at[i];
            let mut done = false;
            for f in 1..=45 {
                self.at[i] = from + (to - from) * (f as f32 / 15.0).min(1.0);
                let raw = self.raw();
                w.record(raw);
                done |= w.step < 4 && w.follow(raw, &self.max, DT);
            }
            done
        }
        /// Does what the arrows ask for.
        fn arrows(&mut self, w: &mut Walk) -> bool {
            let mut done = false;
            for i in [3, 2, 0, 1] {
                done = self.go(w, i, 1.0);
                if i != 3 || self.springs {
                    done |= self.go(w, i, 0.0);
                }
            }
            done
        }
        fn round(&mut self, w: &mut Walk) {
            for i in 0..4 {
                for to in [1.0, -1.0, if i == 3 && !self.springs { -1.0 } else { 0.0 }] {
                    self.go(w, i, to);
                }
            }
        }
        /// What the drone gets of the sticks: thrust, pitch, roll, yaw (+ left).
        fn flies(&mut self, cal: PadCal, at: [f32; 4]) -> [f32; 4] {
            *CAL.lock().unwrap() = Some(cal);
            *PAD_MAX.lock().unwrap() = self.max;
            PAD_REST.lock().unwrap().seen = [true; 3];
            PAD_LATCH.store(true, std::sync::atomic::Ordering::Relaxed);
            self.at = at;
            *PAD_RAW.lock().unwrap() = self.raw();
            let (mut kt, mut sm) = (0.0, [0.0; 3]);
            let mut r = (0.0, 0.0, 0.0, 0.0);
            for _ in 0..60 {
                r = sticks(&|_| false, &key_binds_defaults(), 0.0, &mut kt, DT, DT, 0.0, &mut sm);
            }
            *PAD_RAW.lock().unwrap() = None;
            *CAL.lock().unwrap() = None;
            *PAD_MAX.lock().unwrap() = [0.25; 8];
            *PAD_REST.lock().unwrap() = StickRest::NEW;
            PAD_LATCH.store(false, std::sync::atomic::Ordering::Relaxed);
            [r.0, r.1, r.2, r.3]
        }
        /// Every stick does what it should, alone and both ways.
        fn right(&mut self, cal: PadCal, name: &str) {
            let none = if self.springs { 0.0 } else { -1.0 };
            for (i, to) in [(0, 1.0), (0, -1.0), (1, 1.0), (1, -1.0), (2, 1.0), (2, -1.0)] {
                let mut at = [0.0, 0.0, 0.0, none];
                at[i] = to;
                let mut want = [0.0; 4];
                want[i + 1] = if i == 2 { -to } else { to };
                let got = self.flies(cal, at);
                assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 0.03), "{name}, stick {i} to {to}: {got:?}");
            }
            for (at, thrust) in [(none, 0.0), (1.0, 1.0), (0.0, if self.springs { 0.0 } else { 0.5 })] {
                let got = self.flies(cal, [0.0, 0.0, 0.0, at])[0];
                assert!((got - thrust).abs() < 0.03, "{name}, throttle at {at}: {got}");
            }
        }
    }

    fn quiet() -> std::sync::MutexGuard<'static, ()> {
        TEST_GLOBALS.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The whole way, then a flight: usual ones, reversed axes, axes in
    /// another order, radios that don't use their whole range.
    #[test]
    fn every_controller_flies_right_after_the_pages() {
        let _g = quiet();
        let pads = [
            ("gamepad", 0, GAMEPAD),
            ("gamepad, all reversed", 0, Pad { up: [1.0, -1.0, -1.0, 1.0], ..GAMEPAD }),
            ("gamepad, other axes", 0, Pad { ax: [4, 3, 0, 1], ..GAMEPAD }),
            ("radio", 1, RADIO),
            ("radio, all reversed", 1, Pad { up: [-1.0; 4], ..RADIO }),
            ("radio, throttle and pitch reversed, other axes", 1, Pad { ax: [1, 0, 3, 2], up: [-1.0, 1.0, 1.0, -1.0], ..RADIO }),
            ("radio of little travel", 1, Pad { far: 8191.0, ..RADIO }),
        ];
        for (name, kind, pad) in pads {
            for sweep in [true, false] {
                let mut p = pad;
                let mut w = Walk::start(p.raw());
                assert!(p.arrows(&mut w), "{name}: stuck at arrow {}", w.step);
                if sweep {
                    p.round(&mut w);
                }
                p.right(w.result(kind, kind == 0, &p.range()), name);
            }
        }
    }

    /// The throttle of a radio stays up after the first arrow: the next one
    /// has to work all the same, and going back has to as well.
    #[test]
    fn a_throttle_that_stays_does_not_hold_up_the_arrows() {
        let mut p = RADIO;
        let mut w = Walk::start(p.raw());
        p.go(&mut w, 3, 1.0);
        assert_eq!(w.step, 1);
        p.go(&mut w, 2, 1.0);
        assert_eq!((w.step, w.ax[0]), (2, [2, 1]));
        // back, with the throttle up: it is brought down, and up again
        p.go(&mut w, 2, 0.0);
        let mut w = Walk::start(p.raw());
        assert_eq!(w.step, 0);
        p.go(&mut w, 2, 0.0);
        assert_eq!(w.step, 0);
        w = Walk::start({
            p.at[3] = -1.0;
            p.raw()
        });
        assert!(p.arrows(&mut w));
    }

    /// A stick that is held doesn't run through the arrows.
    #[test]
    fn a_stick_that_is_held_counts_once() {
        let mut p = GAMEPAD;
        let mut w = Walk::start(p.raw());
        for _ in 0..5 {
            p.go(&mut w, 3, 1.0);
        }
        p.go(&mut w, 3, 0.0);
        assert_eq!((w.step, w.ax), (1, [[1, usize::MAX], [usize::MAX; 2]]));
    }

    #[test]
    fn unplugged_half_way_it_goes_on_where_it_was() {
        let _g = quiet();
        for (name, kind, pad) in [("gamepad", 0, GAMEPAD), ("radio", 1, RADIO)] {
            let mut p = pad;
            let mut w = Walk::start(p.raw());
            let spring = p.springs;
            p.go(&mut w, 3, 1.0);
            if spring {
                p.go(&mut w, 3, 0.0);
            }
            assert_eq!(w.step, 1, "{name}");
            p.plugged = false;
            p.go(&mut w, 2, 0.0);
            // the axes come back one by one, first as zeros
            w.follow(Some([0; 8]), &p.max, DT);
            p.plugged = true;
            p.go(&mut w, 2, 0.0);
            assert_eq!(w.step, 1, "{name}");
            for i in [2, 0, 1] {
                p.go(&mut w, i, 1.0);
                p.go(&mut w, i, 0.0);
            }
            assert_eq!(w.step, 4, "{name}");
            // and once more while going round, saved while it is gone
            p.round(&mut w);
            p.plugged = false;
            p.round(&mut w);
            let cal = w.result(kind, kind == 0, &p.range());
            p.plugged = true;
            p.right(cal, name);
        }
    }

    /// Skipping every page is the usual table with the whole range.
    #[test]
    fn skipping_gives_the_usual_axes() {
        let _g = quiet();
        for (name, kind, mut p) in [("gamepad", 0, GAMEPAD), ("radio", 1, Pad { ax: [1, 0, 3, 2], ..RADIO })] {
            let mut w = Walk::start(p.raw());
            w.record(p.raw());
            p.right(w.result(kind, kind == 0, &p.range()), name);
        }
    }

    /// A joystick with two axes: they work, nothing is made up for the others,
    /// and the throttle stays with the keys instead of at half.
    #[test]
    fn too_few_axes_leave_the_rest_alone() {
        let _g = quiet();
        // both pages skipped: the axis for the throttle of a radio is not there
        let mut p = Pad { ax: [6, 0, 1, 7], up: [1.0; 4], axes: 2, ..RADIO };
        let cal = Walk::start(p.raw()).result(1, false, &p.range());
        let got = p.flies(cal, [0.0, 1.0, 0.0, 0.0]);
        assert_eq!(got, [0.0, 0.0, 1.0, 0.0]);
        // its stick is the left one, then the page is skipped: the right one
        // does not get an axis of the left one
        for kind in [0, 1] {
            let mut p = Pad { ax: [6, 7, 0, 1], axes: 2, ..GAMEPAD };
            let mut w = Walk::start(p.raw());
            assert!(!p.arrows(&mut w) && w.step == 2);
            let got = p.flies(w.result(kind, true, &p.range()), [0.0, 0.0, 1.0, 1.0]);
            assert_eq!(got, [1.0, 0.0, 0.0, -1.0], "kind {kind}");
        }
        // never plugged in at all
        let got = p.flies(Walk::start(None).result(0, true, &[0.0; 8]), [0.0; 4]);
        assert_eq!(got, [0.0; 4]);
    }

    /// Who has a saved calibration keeps the throttle they had, whichever way
    /// "no thrust in the middle" was set: that it is off for a radio now is
    /// only for new ones. The files are as the game wrote them before.
    #[test]
    fn a_saved_radio_keeps_its_throttle() {
        let _g = quiet();
        let file = |limit: &str| format!(r#"{{"ver":3,"kind":1,"ch":[{{"min":-32767.0,"max":32767.0}},{{"min":-32767.0,"max":32767.0}},{{"min":-32767.0,"max":32767.0}},{{"min":-32767.0,"max":32767.0}}],"ax":[3,0,1,2],"sgn":[1.0,1.0,-1.0,1.0]{limit}}}"#);
        // (the oldest files don't say it)
        for (say, limit) in [(r#","limit_thr":true"#, true), (r#","limit_thr":false"#, false), ("", false)] {
            let cal: PadCal = serde_json::from_str(&file(say)).unwrap();
            assert_eq!(cal.limit_thr, limit);
            for k in -20..=20 {
                let at = k as f32 / 20.0;
                let want = if !limit { (at + 1.0) / 2.0 } else if at < 0.02 { 0.0 } else { at };
                let got = { RADIO }.flies(cal, [0.0, 0.0, 0.0, at])[0];
                assert!((got - want).abs() < 1e-4, "limit {limit}, stick at {at}: {got} instead of {want}");
            }
        }
    }

    /// AETR with switches on the channels above, as EdgeTX has it.
    const EDGETX: Pad = Pad { ax: [1, 0, 3, 2], ..RADIO };

    /// Somebody throws switches while the arrows are followed, one stays there;
    /// the sticks tremble as real ones do.
    #[test]
    fn a_switch_is_no_stick() {
        let _g = quiet();
        let mut p = EDGETX;
        let mut sw = [-FULL, FULL, -FULL, 0.0];
        let raw = |p: &mut Pad, sw: &[f32; 4], f: usize| {
            p.raw().map(|mut r| {
                (0..4).for_each(|i| r[4 + i] = sw[i] as i16);
                (0..4).for_each(|i| r[i] = (r[i] as i32 + if f % 2 == 0 { 200 } else { -200 }).clamp(-32767, 32767) as i16);
                r
            })
        };
        let mut w = Walk::start(raw(&mut p, &sw, 0)).of(true);
        for (k, i) in [3, 2, 0, 1].into_iter().enumerate() {
            // thrown between the arrows: from end to end, to the middle, back
            sw[k] = if sw[k] == 0.0 { FULL } else { -sw[k] };
            for f in 0..60 {
                let r = raw(&mut p, &sw, f);
                w.record(r);
                w.follow(r, &p.max, DT);
            }
            assert_eq!(w.step, k, "switch {k} was taken for a stick");
            if k == 1 {
                sw[k] = 0.0;
            }
            for to in [1.0, if i == 3 { 1.0 } else { 0.0 }] {
                let from = p.at[i];
                for f in 1..=45 {
                    p.at[i] = from + (to - from) * (f as f32 / 15.0).min(1.0);
                    let r = raw(&mut p, &sw, f);
                    w.record(r);
                    if w.step < 4 {
                        w.follow(r, &p.max, DT);
                    }
                }
            }
            assert_eq!(w.step, k + 1, "stick {i}");
        }
        assert_eq!(w.ax, [[2, 3], [1, 0]]);
        p.right(w.result(1, false, &p.range()), "radio with switches");
    }

    /// In all four modes the channel is what counts, not the hand.
    #[test]
    fn skipping_the_arrows_never_turns_the_throttle_round() {
        let _g = quiet();
        let mut p = EDGETX;
        let cal = Walk::start(p.raw()).of(true).result(1, false, &p.range());
        assert_eq!((cal.ax, cal.sgn), ([1, 0, 3, 2], [1.0, 1.0, -1.0, 1.0]));
        assert_eq!(p.flies(cal, [0.0, 0.0, 0.0, -1.0])[0], 0.0);
    }

    #[test]
    fn the_page_says_when_nothing_moves() {
        let mut p = EDGETX;
        let mut w = Walk::start(p.raw()).of(true);
        let wait = |w: &mut Walk, raw: Option<[i16; 8]>, s: f32| (0..(s / DT) as usize).for_each(|_| _ = w.follow(raw, &[0.25; 8], DT));
        wait(&mut w, p.raw(), 9.0);
        assert!(!w.stuck());
        wait(&mut w, p.raw(), 1.5);
        assert!(w.stuck() && !w.starts_high());
        p.go(&mut w, 3, 1.0);
        assert!(!w.stuck() && w.step == 1);
        // nor does it wait in silence for one that sends nothing at all
        wait(&mut w, None, 11.0);
        assert!(w.stuck());
        // a throttle that lies at the top
        p.at[3] = 1.0;
        assert!(Walk::start(p.raw()).of(true).starts_high());
    }

    /// Files saved before stay as they are.
    #[test]
    fn an_old_file_is_still_read() {
        let c: PadCal = serde_json::from_str(r#"{"ver":3,"kind":1,"ch":[{"min":-1,"max":1},{"min":-2,"max":2},{"min":-3,"max":3},{"min":-4,"max":4}],"ax":[3,0,1,2],"sgn":[1,1,-1,1]}"#).unwrap();
        assert!(c.kind == 1 && !c.limit_thr && c.ax == [3, 0, 1, 2] && c.ch[3].max == 4.0);
    }
}
