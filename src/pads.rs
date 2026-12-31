//! Which axis of a controller is what without a calibration: in the browser of
//! all of them, on the desktop of radios; and the touch sticks as one more.
//! An axis is -1..1 here, up is negative as browsers have it.
use super::{pad_binds_defaults, AxisCal, PadBinds, PadCal};

const FULL: AxisCal = AxisCal { min: -32767.0, max: 32767.0 };

/// Name parts of FPV radios and of modules that act as a joystick.
const RADIOS: [&str; 24] = [
    "radiomaster", "jumper", "edgetx", "opentx", "expresslrs", "elrs", "frsky", "taranis", "horus", "flysky", "betafpv", "literadio", "iflight", "commando", "tbs", "tango", "mambo", "tx16", "tx12", "tx15",
    "boxer", "zorro", "t-lite", "t-pro",
];

/// USB ids as devices.rs writes them (no browser does): EdgeTX and OpenTX, and
/// OpenTX before it had one of its own.
const RADIO_IDS: [&str; 2] = ["1209:4f54", "0483:5710"];

/// Name parts of what is a gamepad for certain.
const GAMEPADS: [&str; 11] = ["xbox", "x-box", "playstation", "dualshock", "dualsense", "wireless controller", "nintendo", "pro controller", "8bitdo", "gamepad", "game controller"];

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn is_gamepad(id: &str) -> bool {
    let id = id.to_lowercase();
    !is_radio(&id) && GAMEPADS.iter().any(|g| id.contains(g))
}

pub fn is_radio(id: &str) -> bool {
    let id = id.to_lowercase();
    RADIOS.iter().chain(&RADIO_IDS).any(|r| id.contains(r))
}

/// The axes of a radio, in the order pitch, roll, yaw, throttle: AETR as nearly
/// all have it. But if one of the first four lies at its bottom, that is the
/// throttle, and the others follow in the order aileron, elevator, rudder.
fn channels(axes: &[f32]) -> [usize; 4] {
    let mut low = (0..4).filter(|&i| axes.get(i).is_some_and(|v| *v < -0.8));
    let thr = match (low.next(), low.next()) {
        (Some(i), None) => i,
        _ => 2,
    };
    let mut rest = (0..4).filter(|&i| i != thr);
    let [roll, pitch, yaw] = std::array::from_fn(|_| rest.next().unwrap());
    [pitch, roll, yaw, thr]
}

fn cal(kind: u8, ax: [usize; 4], sgn: [f32; 4]) -> PadCal {
    // a radio's throttle uses its whole travel, that of a pad, which springs
    // back, only the upper half
    PadCal { ver: 3, kind, ch: [FULL; 4], ax, sgn, limit_thr: kind == 0 }
}

/// The sticks on the glass: axes as on a pad, throttle as on a radio.
pub fn touch() -> PadCal {
    cal(1, [3, 2, 0, 1], [-1.0, 1.0, -1.0, -1.0])
}

/// What to use for a controller nobody calibrated; None for the browser's
/// standard layout, which the game knows. `id` is the browser's name for it,
/// `axes` are its first values. In the order pitch, roll, yaw, throttle.
pub fn preset(id: &str, standard: bool, axes: &[f32]) -> Option<PadCal> {
    let n = axes.len();
    let at = |i: usize| axes.get(i).copied().unwrap_or(0.0);
    if is_radio(id) && n >= 4 {
        let [pitch, roll, yaw, thr] = if standard {
            // Android took it for a gamepad and has put four axes in order
            [1, 0, 3, 2]
        } else if id.to_lowercase().contains("expresslrs") && n >= 6 {
            // the module sends channel 5 and 6 in between, 3.x and 4.x in
            // different places; the throttle is the one that is down
            if at(3) < -0.8 && at(4).abs() < 0.2 { [1, 0, 4, 3] } else { [1, 0, 5, 4] }
        } else {
            channels(axes)
        };
        // up is up on a radio
        return Some(cal(1, [pitch, roll, yaw, thr], [1.0, 1.0, -1.0, 1.0]));
    }
    if standard || n < 4 {
        return None;
    }
    let low = id.to_lowercase();
    let has = |v: &str| low.contains(v);
    let [lx, ly, rx, ry] = if has("054c") || has("dualsense") || has("dualshock") {
        // PlayStation without a mapping: the triggers are 3 and 4
        [0, 1, 2, if n > 5 { 5 } else { 3 }]
    } else if has("045e") || has("xbox") {
        // Xbox: 2 and 5 are the triggers
        if n >= 6 { [0, 1, 3, 4] } else { [0, 1, 2, 3] }
    } else {
        // triggers and hats lie at an end when nobody touches them
        let mut free = (0..n.min(8)).filter(|&i| at(i).abs() < 0.9);
        match [free.next(), free.next(), free.next(), free.next()] {
            [Some(a), Some(b), Some(c), Some(d)] => [a, b, c, d],
            _ => [0, 1, 2, 3],
        }
    };
    Some(cal(0, [ry, rx, lx, ly], [-1.0, 1.0, -1.0, -1.0]))
}

/// Buttons of the standard layout on a phone or tablet, which has no keys:
/// A arms, B starts over, X angle or acro, Y camera, Menu pauses, cross up
/// flies home, cross down repairs, right shoulder fires.
pub fn phone_binds() -> PadBinds {
    PadBinds { arm: 0, restart: 1, acro_mode: 2, camera: 3, pause: PAUSE, rth: 12, repair: 13, detonate: 5, ..pad_binds_defaults() }
}

/// Menu, Options or + in the standard layout
pub const PAUSE: i8 = 9;

/// Name of the file with the calibration of this controller.
pub fn file(id: &str) -> String {
    let mut s: String = id.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    while s.contains("--") {
        s = s.replace("--", "-");
    }
    s.truncate(80);
    format!("controller-{}.json", s.trim_matches('-'))
}

/// Has the controller been used since `was`? Noise of a resting stick and
/// slow drift don't count.
pub fn used(was: &[f32; 8], now: &[f32; 8], new_buttons: u32) -> bool {
    new_buttons != 0 || was.iter().zip(now).any(|(a, b)| (a - b).abs() > 0.15)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [pitch, roll, yaw, throttle] the game makes of these axes
    fn read(c: &PadCal, axes: &[f32]) -> [f32; 4] {
        std::array::from_fn(|i| axes[c.ax[i]] * c.sgn[i])
    }

    #[test]
    fn touch_sticks_use_the_whole_throttle() {
        let c = touch();
        assert!(!c.limit_thr && c.kind == 1);
        // axes: yaw, throttle, roll, pitch; up is negative, yaw right is -1
        assert_eq!(read(&c, &[1.0, -1.0, 1.0, -1.0]), [1.0, 1.0, -1.0, 1.0]);
        assert_eq!(read(&c, &[0.0, 1.0, 0.0, 0.0])[3], -1.0, "down is zero throttle");
    }

    #[test]
    fn known_layouts_need_no_preset() {
        for id in ["Xbox Wireless Controller", "DualSense Wireless Controller", "Pro Controller", "8BitDo"] {
            assert!(preset(id, true, &[0.0; 4]).is_none(), "{id}");
        }
        assert!(preset("Pedals", false, &[0.0; 3]).is_none(), "too few axes");
    }

    #[test]
    fn pads_the_browser_does_not_know() {
        let ax = |id: &str, a: &[f32]| preset(id, false, a).unwrap().ax;
        // pitch, roll, yaw, throttle
        assert_eq!(ax("054c-0ce6-Wireless Controller", &[0.0, 0.0, 0.0, -1.0, -1.0, 0.0]), [5, 2, 0, 1]);
        assert_eq!(ax("Xbox (Vendor: 045e Product: 0b13)", &[0.0, 0.0, -1.0, 0.0, 0.0, -1.0]), [4, 3, 0, 1]);
        assert_eq!(ax("057e-2009-Pro Controller", &[0.0; 4]), [3, 2, 0, 1]);
        // any other: triggers at their end are passed over
        assert_eq!(ax("Generic", &[0.0, 0.1, -1.0, 0.0, 0.0, -1.0]), [4, 3, 0, 1]);
        assert_eq!(ax("Generic", &[0.0, 0.0, 0.0, 0.0, 1.0, 1.0]), [3, 2, 0, 1]);
        // the throttle of a pad springs back: only the upper half counts
        assert!(preset("Generic", false, &[0.0; 4]).unwrap().limit_thr);
    }

    #[test]
    fn radios_are_aetr() {
        for id in ["EdgeTX Radiomaster Boxer Joystick", "OpenTX Jumper T-Lite", "RadioMaster Pocket (Vendor: 1209 Product: 4f54)"] {
            let c = preset(id, false, &[0.0, 0.0, -1.0, 0.0, -1.0, -1.0, -1.0, -1.0]).unwrap();
            assert_eq!((c.ax, c.kind, c.limit_thr), ([1, 0, 3, 2], 1, false), "{id}");
            // aileron right, elevator up, throttle full, rudder right
            assert_eq!(read(&c, &[1.0, 1.0, 1.0, 1.0]), [1.0, 1.0, -1.0, 1.0]);
        }
        // the Bluetooth joystick of ExpressLRS 3.x and 4.x, throttle down
        let elrs = |a: &[f32]| preset("ExpressLRS Joystick", false, a).unwrap().ax;
        assert_eq!(elrs(&[0.0, 0.0, -1.0, -1.0, 0.0, -1.0, 0.0, 0.0]), [1, 0, 4, 3]);
        assert_eq!(elrs(&[0.0, 0.0, -1.0, -1.0, -1.0, 0.0, 0.0, 0.0]), [1, 0, 5, 4]);
        assert!(is_radio("Joystick 1209:4F54") && !is_radio("Joystick 1209:0001"));
        assert!(!is_radio("Xbox Wireless Controller") && !is_radio("Pro Controller") && !is_radio("DualSense Wireless Controller"));
    }

    #[test]
    fn each_controller_has_its_file() {
        assert_eq!(file("Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e)"), "controller-xbox-wireless-controller-standard-gamepad-vendor-045e.json");
        assert_eq!(file("../../x\"y"), "controller-x-y.json");
        assert_ne!(file("A 1"), file("A 2"));
        assert!(file(&"x".repeat(500)).len() < 110);
    }

    #[test]
    fn no_button_does_two_things_in_flight() {
        let b = phone_binds();
        let mut v = [b.arm, b.restart, b.acro_mode, b.camera, b.pause, b.rth, b.repair, b.fire];
        v.sort();
        assert!(v.windows(2).all(|w| w[0] != w[1]) && v[0] >= 0, "{v:?}");
        // guns and the charge are never aboard together
        assert_eq!(b.fire, b.detonate);
    }

    #[test]
    fn noise_is_no_use() {
        let a = [0.02f32; 8];
        let mut b = a;
        b[3] = -0.05;
        assert!(!used(&a, &b, 0));
        b[3] = -0.4;
        assert!(used(&a, &b, 0) && used(&a, &a, 1));
    }
}
