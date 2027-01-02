//! A RadioMaster Pocket as EdgeTX and Linux make it, and a gamepad: nodes that
//! can be opened, plugged and pulled, read by the same thread as real ones.
use super::js::{exact, run, Corr};
use super::*;
use crate::{key_binds_defaults, saves::test_dir, sticks, TEST_GLOBALS};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{atomic::AtomicBool, Arc};

const POCKET: (&str, &str, &str) = ("Radiomaster Pocket Joystick", "1209", "4f54");
const XBOX: (&str, &str, &str) = ("Microsoft X-Box 360 pad", "045e", "028e");

struct Rig {
    dev: PathBuf,
    home: PathBuf,
    ends: Vec<(usize, std::fs::File)>,
    go: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
    pads: Pads,
    flying: bool,
    calibrating: bool,
    _one: std::sync::MutexGuard<'static, ()>,
}

impl Rig {
    fn new(name: &str) -> Rig {
        let one = TEST_GLOBALS.lock().unwrap_or_else(|e| e.into_inner());
        let home = test_dir(name);
        let dev = home.join("input");
        std::fs::create_dir_all(&dev).unwrap();
        ALL.lock().unwrap().clear();
        (*CAL.lock().unwrap(), *PAD_RAW.lock().unwrap()) = (None, None);
        crate::PAD_OPEN.store(0, Relaxed);
        crate::PAD_LATCH.store(false, Relaxed);
        let go = Arc::new(AtomicBool::new(true));
        let (d, g) = (dev.clone(), go.clone());
        let thread = std::thread::spawn(move || run(d.clone(), d.join("sys"), || g.load(Relaxed)));
        Rig { dev, home, ends: Vec::new(), go, thread: Some(thread), pads: Pads::default(), flying: false, calibrating: false, _one: one }
    }
    /// The state a node tells when it is opened, as joydev does.
    fn plug(&mut self, node: usize, what: (&str, &str, &str), axes: &[i16], held: u32) {
        let sys = self.dev.join(format!("sys/js{node}/device"));
        std::fs::create_dir_all(sys.join("id")).unwrap();
        std::fs::create_dir_all(sys.join("capabilities")).unwrap();
        for (f, v) in [("name", what.0), ("id/vendor", what.1), ("id/product", what.2)] {
            std::fs::write(sys.join(f), format!("{v}\n")).unwrap();
        }
        std::fs::write(sys.join("capabilities/abs"), format!("{:x}\n", (1u64 << axes.len()) - 1)).unwrap();
        unsafe extern "C" {
            fn mkfifo(path: *const std::ffi::c_char, mode: u32) -> i32;
        }
        let p = self.dev.join(format!("js{node}"));
        let c = std::ffi::CString::new(p.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { mkfifo(c.as_ptr(), 0o600) }, 0);
        self.ends.push((node, std::fs::OpenOptions::new().write(true).open(&p).unwrap()));
        for b in 0..24 {
            self.send(node, 0x81, b, (held >> b & 1) as i16);
        }
        for (i, v) in axes.iter().enumerate() {
            self.send(node, 0x82, i as u8, *v);
        }
        self.wait(0.6);
    }
    fn pull(&mut self, node: usize) {
        std::fs::remove_file(self.dev.join(format!("js{node}"))).unwrap();
        self.ends.retain(|e| e.0 != node);
        self.wait(0.3);
    }
    fn send(&mut self, node: usize, kind: u8, number: u8, v: i16) {
        let f = &mut self.ends.iter_mut().find(|e| e.0 == node).unwrap().1;
        let v = v.to_le_bytes();
        f.write_all(&[0, 0, 0, 0, v[0], v[1], kind, number]).unwrap();
    }
    /// Channels, -1..1, as the radio has them.
    fn move_to(&mut self, node: usize, axes: &[f32]) {
        for (i, v) in axes.iter().enumerate() {
            self.send(node, 2, i as u8, (v * 32767.0) as i16);
        }
        self.wait(0.05);
    }
    fn wait(&mut self, s: f32) {
        let t = Instant::now();
        while t.elapsed().as_secs_f32() < s {
            self.pads.frame(self.calibrating, self.flying);
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    /// What the aircraft gets: thrust, pitch, roll, yaw (+ left).
    fn flies(&mut self) -> [f32; 4] {
        let (mut kt, mut sm, mut r) = (0.0, [0.0; 3], (0.0, 0.0, 0.0, 0.0));
        for _ in 0..60 {
            r = sticks(&|_| false, &key_binds_defaults(), 0.0, &mut kt, 0.016, 0.016, 0.05, &mut sm);
        }
        [r.0, r.1, r.2, r.3]
    }
    fn about(&mut self, node: usize, axes: &[f32], want: [f32; 4], what: &str) {
        self.move_to(node, axes);
        let got = self.flies();
        assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 0.03), "{what}: {got:?} instead of {want:?}");
    }
    /// Every stick of a radio does what is written on it.
    fn flies_as_a_radio(&mut self, node: usize) {
        self.about(node, &[0.0, 0.0, -1.0, 0.0], [0.0; 4], "at rest");
        for (what, axes, want) in [
            ("aileron right", [1.0, 0.0, -1.0, 0.0], [0.0, 0.0, 1.0, 0.0]),
            ("elevator up", [0.0, 1.0, -1.0, 0.0], [0.0, 1.0, 0.0, 0.0]),
            ("rudder right", [0.0, 0.0, -1.0, 1.0], [0.0, 0.0, 0.0, -1.0]),
            ("throttle half", [0.0; 4], [0.5, 0.0, 0.0, 0.0]),
            ("throttle full", [0.0, 0.0, 1.0, 0.0], [1.0, 0.0, 0.0, 0.0]),
            ("throttle down", [0.0, 0.0, -1.0, 0.0], [0.0; 4]),
        ] {
            self.about(node, &axes, want, what);
        }
    }
    fn file(&self, name: &str) -> Option<PadCal> {
        read(&self.home.join(name))
    }
}
impl Drop for Rig {
    fn drop(&mut self) {
        self.go.store(false, Relaxed);
        self.ends.clear();
        let _ = self.thread.take().unwrap().join();
        ALL.lock().unwrap().clear();
        (*CAL.lock().unwrap(), *PAD_RAW.lock().unwrap()) = (None, None);
        *PAD_MAX.lock().unwrap() = [0.25; 8];
        *PAD_RANGE.lock().unwrap() = [0.0; 8];
        *PAD_REST.lock().unwrap() = StickRest::NEW;
        PAD_BTNS.store(0, Relaxed);
        crate::PAD_OPEN.store(0, Relaxed);
        crate::PAD_LATCH.store(false, Relaxed);
        crate::throttle_waits(None);
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

const LOW: i16 = -32767;
/// sticks in the middle, throttle down, switches at their ends
const LIES: [i16; 8] = [0, 0, LOW, 0, LOW, 32767, LOW, LOW];
const PAD_LIES: [i16; 8] = [0, 0, LOW, 0, 0, LOW, 0, 0];
/// of an Xbox pad: right stick 3 and 4, left stick 0 and 1, up is negative
const PAD_CAL: &str = r#"{"ver":3,"kind":0,"ch":[{"min":-32767,"max":32767},{"min":-32767,"max":32767},{"min":-32767,"max":32767},{"min":-32767,"max":32767}],"ax":[4,3,0,1],"sgn":[-1,1,-1,-1],"limit_thr":true}"#;

#[test]
fn a_radio_after_a_gamepad_does_not_get_its_calibration() {
    let mut r = Rig::new("after-pad");
    std::fs::write(r.home.join("controller.json"), PAD_CAL).unwrap();
    r.plug(0, POCKET, &LIES, 0);
    assert_eq!(r.pads.name(), Some("Radiomaster Pocket Joystick"), "the name, where Linux has it");
    assert!(list()[0].radio && !r.pads.calibrated());
    assert!(r.pads.offers() && !r.pads.offers(), "offered once");
    r.flies_as_a_radio(0);
    // calibrated, it has a file of its own; that of the gamepad is untouched
    let mut own = crate::cal_now().unwrap();
    own.ch[0].max = 30000.0;
    assert!(r.pads.save(&own).unwrap().ends_with("controller-radiomaster-pocket-joystick-1209-4f54.json"));
    assert_eq!(r.file("controller.json").unwrap().ax, [4, 3, 0, 1]);
    // the gamepad comes: the old file is its own, nobody asks
    r.pull(0);
    r.plug(0, XBOX, &PAD_LIES, 0);
    assert!(r.pads.calibrated() && !r.pads.offers());
    r.about(0, &[0.0, -1.0, -1.0, 0.0, 0.0, -1.0], [1.0, 0.0, 0.0, 0.0], "left stick up");
    r.about(0, &[0.0, 0.0, -1.0, 1.0, 0.0, -1.0], [0.0, 0.0, 1.0, 0.0], "right stick right");
    // and the radio still knows its own
    r.pull(0);
    r.plug(1, POCKET, &LIES, 0);
    assert!(r.pads.calibrated() && !r.pads.offers() && crate::cal_now().unwrap().ch[0].max == 30000.0);
}

#[test]
fn the_old_file_belongs_to_one_controller() {
    let mut r = Rig::new("belongs");
    std::fs::write(r.home.join("controller.json"), PAD_CAL).unwrap();
    r.plug(0, XBOX, &PAD_LIES, 0);
    assert!(r.pads.calibrated());
    r.pull(0);
    r.plug(0, ("Sony DualSense", "054c", "0ce6"), &PAD_LIES, 0);
    assert!(!r.pads.calibrated() && r.pads.offers(), "another kind is asked about");
    // SKIP is an answer
    r.pads.skipped();
    r.pull(0);
    r.plug(0, ("Sony DualSense", "054c", "0ce6"), &PAD_LIES, 0);
    assert!(!r.pads.offers());
    // a radio measured by an older game keeps that
    r.pull(0);
    for f in ["controller-microsoft-x-box-360-pad-045e-028e.json", "controller.json"] {
        std::fs::remove_file(r.home.join(f)).unwrap();
    }
    std::fs::write(r.home.join("controller.json"), PAD_CAL.replace("\"kind\":0", "\"kind\":1").replace("[-1,1,-1,-1]", "[1,1,-1,1]").replace("[4,3,0,1]", "[1,0,3,2]").replace("true", "false")).unwrap();
    r.plug(0, XBOX, &PAD_LIES, 0);
    assert!(!r.pads.calibrated(), "a gamepad with a radio's file has half thrust at rest");
    r.pull(0);
    r.plug(0, POCKET, &LIES, 0);
    assert!(r.pads.calibrated());
    r.flies_as_a_radio(0);
}

#[test]
fn only_one_of_two_steers() {
    let mut r = Rig::new("two");
    r.plug(0, XBOX, &PAD_LIES, 0);
    assert_eq!(r.pads.name(), Some(XBOX.0));
    r.plug(1, POCKET, &LIES, 0);
    // it is there and trembles: the one in use stays
    for v in [0.01, -0.01, 0.02] {
        r.move_to(1, &[v, -v, -1.0, v]);
    }
    assert_eq!(r.pads.name(), Some(XBOX.0));
    // somebody takes hold of it
    r.move_to(1, &[0.6, 0.0, -1.0, 0.0]);
    assert_eq!(r.pads.name(), Some(POCKET.0));
    assert!(crate::cal_now().unwrap().kind == 1);
    r.flies_as_a_radio(1);
    // in flight the other one is knocked about: nothing of it arrives
    r.flying = true;
    r.move_to(1, &[0.0, 0.0, 0.0, 0.0]);
    r.move_to(0, &[1.0, 1.0, 1.0, -1.0, 1.0, 1.0]);
    r.send(0, 1, 5, 1);
    r.wait(0.1);
    assert_eq!((r.pads.name(), PAD_BTNS.load(Relaxed)), (Some(POCKET.0), 0));
    let got = r.flies();
    assert!((got[0] - 0.5).abs() < 0.03 && got[1..].iter().all(|v| v.abs() < 0.01), "{got:?}");
    // back in the menu it may have it
    r.flying = false;
    r.wait(0.1);
    assert_eq!(r.pads.name(), Some(XBOX.0));
}

#[test]
fn pulled_out_in_flight_the_same_one_takes_over_again() {
    let mut r = Rig::new("replug");
    r.plug(0, XBOX, &PAD_LIES, 0);
    r.plug(1, POCKET, &LIES, 0);
    r.move_to(1, &[0.6, 0.0, -1.0, 0.0]);
    r.move_to(1, &[0.0, 0.0, 0.2, 0.0]);
    r.flying = true;
    r.wait(0.05);
    r.pull(1);
    assert!(r.pads.name().is_none() && PAD_RAW.lock().unwrap().is_none(), "the keyboard has it, not the pad on the desk");
    let mut lies = LIES;
    lies[2] = 20000;
    r.plug(2, POCKET, &lies, 0);
    assert_eq!(r.pads.name(), Some(POCKET.0));
    // (the main loop says where the thrust was held)
    crate::throttle_waits(Some(0.4));
    r.about(2, &[0.0, 0.0, 0.61, 0.0], [0.4, 0.0, 0.0, 0.0], "no jump");
    r.about(2, &[0.0, 0.0, -0.2, 0.0], [0.4, 0.0, 0.0, 0.0], "there");
    r.about(2, &[0.0, 0.0, 0.6, 0.0], [0.8, 0.0, 0.0, 0.0], "taken over");
}

#[test]
fn a_throttle_that_is_up_does_nothing_until_it_was_down() {
    let mut r = Rig::new("up");
    let mut lies = LIES;
    lies[2] = 32767;
    r.plug(0, POCKET, &lies, 0);
    for up in [1.0, 0.4, 0.0] {
        r.about(0, &[0.0, 0.0, up, 0.0], [0.0; 4], "still up");
    }
    r.flies_as_a_radio(0);
}

#[test]
fn a_switch_that_lies_on_a_button_is_no_press() {
    let mut r = Rig::new("held");
    r.plug(0, POCKET, &LIES, 1 << 4 | 1 << 5 | 1 << 9);
    assert_eq!(PAD_BTNS.load(Relaxed), 0);
    // thrown away from there and back again it is one
    r.send(0, 1, 5, 0);
    r.wait(0.05);
    assert_eq!(PAD_BTNS.load(Relaxed), 0);
    r.send(0, 1, 5, 1);
    r.wait(0.05);
    assert_eq!(PAD_BTNS.load(Relaxed), 1 << 5);
}

/// USB JOYSTICK MODE: ADVANCED with no channel set to an axis.
#[test]
fn a_radio_without_sticks_is_known_and_goes_on_when_they_come() {
    let mut r = Rig::new("sticks");
    r.calibrating = true;
    r.plug(0, POCKET, &[], 0);
    assert!(list()[0].radio && !list()[0].sticks && !r.pads.sticks());
    assert!(PAD_RAW.lock().unwrap().is_none(), "nothing to measure and nothing to fly with");
    // set right, and plugged in again
    r.pull(0);
    r.plug(0, POCKET, &LIES, 0);
    assert!(list()[0].sticks && list()[0].ready && r.pads.sticks());
    r.flies_as_a_radio(0);
    // with one that has sticks beside it, that one is taken
    r.pull(0);
    r.calibrating = false;
    r.plug(0, POCKET, &[], 0);
    r.plug(1, XBOX, &PAD_LIES, 0);
    r.pull(0);
    r.plug(0, POCKET, &[], 0);
    assert_eq!(r.pads.name(), Some(XBOX.0));
}

/// A page that measures the radio waits for it and does not take what else is there.
#[test]
fn the_page_waits_for_the_controller_it_measures() {
    let mut r = Rig::new("page");
    r.plug(0, XBOX, &PAD_LIES, 0);
    r.plug(1, POCKET, &LIES, 0);
    r.calibrating = true;
    *PAD_DEV.lock().unwrap() = Some(1);
    r.wait(0.05);
    assert_eq!(r.pads.name(), Some(POCKET.0));
    r.move_to(0, &[1.0, 1.0, 1.0, 1.0]);
    assert_eq!(r.pads.name(), Some(POCKET.0));
    r.pull(1);
    r.move_to(0, &[-1.0, 1.0, -1.0, 1.0]);
    assert_eq!(r.pads.name(), None);
    r.plug(1, POCKET, &LIES, 0);
    assert_eq!(r.pads.name(), Some(POCKET.0));
}

#[test]
fn other_orders_and_more_axes() {
    let mut r = Rig::new("orders");
    // TAER: the one that is down is the throttle
    r.plug(0, POCKET, &[LOW, 0, 0, 0, LOW, LOW, LOW, LOW], 0);
    r.about(0, &[-1.0, 0.0, 0.0, 0.0], [0.0; 4], "at rest");
    r.about(0, &[-1.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], "aileron");
    r.about(0, &[1.0, 0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0], "throttle");
    r.pull(0);
    // ADVANCED with sliders and a hat behind them: ten axes
    let mut lies = [0i16; 10];
    lies[..8].copy_from_slice(&LIES);
    r.plug(0, POCKET, &lies, 0);
    r.move_to(0, &[0.0, 0.0, -1.0, 0.0, 1.0, -1.0, 1.0, 1.0, 1.0, -1.0]);
    r.flies_as_a_radio(0);
}

/// What Linux does with a radio by itself (joydev_connect, joydev_correct in
/// drivers/input/joydev.c; the flat part is from drivers/hid/hid-input.c).
#[test]
fn the_middle_of_a_radio_is_no_dead_zone() {
    let correct = |v: i32, c: &Corr| {
        let v = v as i64;
        let [a, b, l, h, ..] = c.coef.map(i64::from);
        let r = if v < a { (v - a) * l } else if v > a && v > b { (v - b) * h } else { return 0 };
        (r >> 14).clamp(-32767, 32767) as i32
    };
    for max in [2047, 2048] {
        let (t, flat) = (max / 2, max >> 4);
        let k = (1 << 29) / (max / 2 - 2 * flat);
        let was = Corr { coef: [t - flat, t + flat, k, k, 0, 0, 0, 0], prec: (max >> 8) as i16, kind: 1 };
        assert!(correct(t + 120, &was) == 0 && correct(1930, &was) == 32767, "what it is about");
        let c = exact(was);
        for v in 0..=max {
            let want = (v - t) as f32 / t as f32 * 32767.0;
            assert!((correct(v, &c) as f32 - want.clamp(-32767.0, 32767.0)).abs() < 70.0, "{v} of {max}: {}", correct(v, &c));
        }
        assert_eq!(exact(c), c, "twice is once");
        let raw = Corr { kind: 0, ..was };
        assert_eq!(exact(raw), raw);
    }
    assert_eq!(exact(Corr::default()), Corr::default());
}

/// AUTO SHOOT asks for this.
#[test]
fn only_a_radio_that_is_flown_with_is_a_radio_that_steers() {
    use crate::trigger::radio;
    let mut r = Rig::new("auto-shoot");
    std::fs::write(r.home.join("controller.json"), PAD_CAL).unwrap();
    assert!(!radio(), "nothing there");
    r.plug(0, XBOX, &PAD_LIES, 0);
    r.about(0, &[0.0, -1.0, -1.0, 0.0, 0.0, -1.0], [1.0, 0.0, 0.0, 0.0], "left stick up");
    assert!(!radio(), "a gamepad");
    // in flight the gamepad keeps it, whatever is plugged in beside it
    r.flying = true;
    r.plug(1, POCKET, &LIES, 0);
    r.flies();
    assert!(!radio(), "a radio that is only plugged in");
    r.flying = false;
    r.pull(0);
    r.flies_as_a_radio(1);
    assert!(radio() && !r.pads.calibrated(), "by its name");
    // the keys take over, and the stick again
    let (mut kt, mut sm) = (0.0, [0.0; 3]);
    sticks(&|k| k == crate::KeyCode::W, &key_binds_defaults(), 0.0, &mut kt, 0.016, 0.016, 0.05, &mut sm);
    assert!(!radio(), "the keyboard");
    r.flies_as_a_radio(1);
    assert!(radio());
    // calibrated as what it is not
    CAL.lock().unwrap().as_mut().unwrap().kind = 0;
    assert!(radio());
    r.pull(1);
    assert!(!radio(), "gone");
    // a name nobody knows, calibrated as a radio
    r.plug(2, ("Model SM600", "0000", "0001"), &LIES, 0);
    r.flies();
    assert!(!radio());
    *CAL.lock().unwrap() = Some(pads::preset("edgetx", false, &[0.0, 0.0, -1.0, 0.0]).unwrap());
    r.flies_as_a_radio(2);
    assert!(radio());
}

/// A switch that is on when the radio is plugged in is no press; put on later
/// it is one for as long as it lies so (see trigger::Switch).
#[test]
fn a_switch_of_the_radio_is_a_button_that_stays() {
    let mut r = Rig::new("auto-switch");
    r.plug(0, POCKET, &LIES, 1 << 5);
    let fire = || crate::pad_btn_pressed(PAD_BTNS.load(Relaxed), crate::pad_binds_defaults().fire);
    assert!(!fire());
    r.send(0, 1, 5, 0);
    r.send(0, 1, 5, 1);
    r.wait(0.4);
    assert!(fire());
    r.wait(0.4);
    assert!(fire(), "it stays");
}
