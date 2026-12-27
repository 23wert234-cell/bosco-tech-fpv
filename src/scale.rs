//! How large texts, menus and the flight display are drawn (UI SIZE and OSD
//! SIZE in OPTIONS). There is one factor for all flat drawing, in macroquad
//! (`set_screen_scale`): the size of the screen, the mouse and the letters go
//! by it. Per frame it is one of three: `window` for what belongs to the
//! picture, `osd` for the flight display, `ui` for everything else.
use macroquad::miniquad::pace::Monitor;
use macroquad::prelude::*;
use std::cell::Cell;

/// Percent; 0 stands for AUTO.
pub const STEPS: [u16; 10] = [70, 80, 90, 100, 110, 125, 140, 160, 180, 200];
/// The menus are laid out for this much room.
pub const ROOM: Vec2 = vec2(1180.0, 720.0);

/// Pixels per unit in this window, all three in the window's pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    /// what 100 % is: the system's own scale
    pub base: f32,
    pub ui: f32,
    pub osd: f32,
    /// what AUTO is for menus, before the window limits it
    pub auto: f32,
    /// the largest that fits, of the menus and of the flight display
    pub most: f32,
    pub osd_most: f32,
}

thread_local! {
    static NOW: Cell<Scale> = const { Cell::new(Scale { base: 1.0, ui: 1.0, osd: 1.0, auto: 1.0, most: 1.0, osd_most: 1.0 }) };
    /// where lists of names begin at the left, in the flight display's units
    static LIST: Cell<f32> = const { Cell::new(134.0) };
    /// the one in use
    static ON: Cell<f32> = const { Cell::new(1.0) };
}

fn put(k: f32) {
    ON.set(k);
    set_screen_scale(k);
}

pub fn now() -> Scale {
    NOW.get()
}

pub fn ui() {
    put(now().ui);
}

pub fn osd() {
    put(now().osd);
}

pub fn window() {
    put(now().base);
}

/// The window's size as it is without UI SIZE, whatever is in use now.
pub fn window_size() -> Vec2 {
    vec2(screen_width(), screen_height()) * ON.get() / now().base
}

/// From units without UI SIZE to those in use now.
pub fn from_window(v: f32) -> f32 {
    v * now().base / ON.get()
}

pub fn set_list_top(y: f32) {
    LIST.set(y);
}

/// First line of the scores at the left, below what the flight display has
/// there.
pub fn list_top() -> f32 {
    osd_to_ui(LIST.get()) + 18.0
}

/// From units of the flight display to those of the menus.
pub fn osd_to_ui(v: f32) -> f32 {
    v * now().osd / now().ui
}

/// Is what the system says about the screen's millimetres to be believed?
/// Some make them up so that they come to 96 dots per inch, some say nothing,
/// a television or a projector anything.
fn inches(m: &Monitor) -> Option<f32> {
    let px = (m.size.0 as f32, m.size.1 as f32);
    let mm = (m.mm.0 as f32, m.mm.1 as f32);
    if mm.0 < 100.0 || mm.1 < 60.0 || px.0 < 320.0 || px.1 < 200.0 {
        return None;
    }
    // (a turned screen may have only one of the two turned)
    let long = |v: (f32, f32)| v.0.max(v.1) / v.0.min(v.1);
    let dpi = |px: f32, mm: f32| px * 25.4 / mm;
    let made_up = (dpi(px.0, mm.0) - 96.0).abs() < 0.6 && (dpi(px.1, mm.1) - 96.0).abs() < 0.6;
    let diag = mm.0.hypot(mm.1) / 25.4;
    let dense = px.0.hypot(px.1) / diag;
    (!made_up && (long(px) / long(mm) - 1.0).abs() < 0.12 && (50.0..450.0).contains(&dense) && (9.0..120.0).contains(&diag)).then_some(diag)
}

/// Pixels per unit that make texts about as large to the eye everywhere. 1 is
/// a 24" screen of 1920x1080; `system` is what the desktop asks for, and never
/// counts on top of it. `px` is the window where the screen isn't known.
pub fn auto(monitor: Option<&Monitor>, px: Vec2, system: f32, battery: bool) -> f32 {
    let px = monitor.map_or(px, |m| vec2(m.size.0 as f32, m.size.1 as f32));
    let by_pixels = (px.max_element() / 1920.0).min(px.min_element() / 1080.0).clamp(1.0, 4.0);
    let name = monitor.map_or(String::new(), |m| m.name.to_lowercase());
    let panel = ["edp", "lvds", "dsi"].iter().any(|n| name.starts_with(n));
    let cable = ["hdmi", "dp", "displayport", "dvi", "vga"].iter().any(|n| name.starts_with(n));
    let size = monitor.and_then(inches);
    let near = match size {
        Some(d) => d < 18.6,
        None => panel || battery && !cable,
    };
    let k = if near {
        // a laptop is nearer to the eyes than a screen on a desk, but not as
        // much as its dots are smaller; without a size it is one of 14.5"
        let dense = px.length() / size.unwrap_or(14.5);
        (dense / 92.0 * 0.82).clamp(1.0, 4.0)
    } else {
        by_pixels
    };
    k.max(system)
}

/// The largest size at which nothing runs out of this window.
pub fn most(px: Vec2) -> f32 {
    (px / ROOM).min_element().max(0.35)
}

fn chosen(percent: u16, base: f32, auto: f32, most: f32) -> f32 {
    let k = if percent == 0 { auto } else { base * percent as f32 * 0.01 };
    k.min(most)
}

/// `free` says whether the flight display has room at this many pixels per
/// unit; only AUTO asks, moderately larger with the menus.
pub fn work_out(px: Vec2, base: f32, auto: f32, touch: bool, ui: u16, osd: u16, free: impl Fn(f32) -> bool) -> Scale {
    if touch {
        // the page has the menus, and the sticks leave no more room
        let k = |p: u16| base * if p == 0 { 1.0 } else { (p as f32 * 0.01).min(1.0) };
        return Scale { base, ui: k(ui), osd: k(osd), auto: base, most: 1.6 * base, osd_most: base };
    }
    let most = most(px);
    let small = base.min(most);
    let mut own = (base + (auto - base) * 0.6).min(most);
    while own > small && !free(own) {
        own = (own - 0.05 * base).max(small);
    }
    Scale { base, ui: chosen(ui, base, auto, most), osd: chosen(osd, base, own, most), auto, most, osd_most: most }
}

fn fits(base: f32, most: f32, p: u16) -> bool {
    base * p as f32 * 0.01 <= most * 1.001
}

/// What this window and screen offer.
fn offered(base: f32, most: f32) -> impl Iterator<Item = u16> {
    STEPS.into_iter().filter(move |p| fits(base, most, *p))
}

/// The next choice in the menu: AUTO, then all sizes that fit.
pub fn turn(base: f32, most: f32, at: u16, dir: i32) -> u16 {
    let l: Vec<u16> = std::iter::once(0).chain(offered(base, most)).collect();
    // (from one that doesn't fit here on to AUTO, or back to the largest)
    let i = l.iter().position(|p| *p == at).map_or(if dir > 0 { l.len() - 1 } else { l.len() }, |i| i) as i32;
    l[(i + dir).rem_euclid(l.len() as i32) as usize]
}

/// The next size up or down from what is seen now, for the keys.
pub fn nudge(s: &Scale, up: bool) -> u16 {
    let at = s.ui / s.base * 100.0;
    let mut l = offered(s.base, s.most);
    let next = if up { l.find(|p| *p as f32 > at + 1.0) } else { l.filter(|p| (*p as f32) < at - 1.0).last() };
    next.unwrap_or(if up { offered(s.base, s.most).last().unwrap_or(0) } else { STEPS[0] })
}

/// "AUTO (130 %)", "110 %", or "200 % (FITS 150 %)": the choice and what is
/// made of it.
pub fn label(base: f32, most: f32, percent: u16, k: f32) -> String {
    let is = (k / base * 100.0).round() as u16;
    match percent {
        0 => format!("AUTO ({is} %)"),
        p if !fits(base, most, p) => format!("{p} % (FITS {is} %)"),
        p => format!("{p} %"),
    }
}

/// Does this computer have a battery of its own? (Those of mice and gamepads
/// have the scope Device.)
fn battery() -> bool {
    #[cfg(target_os = "linux")]
    {
        let read = |p: std::path::PathBuf| std::fs::read_to_string(p).unwrap_or_default();
        std::fs::read_dir("/sys/class/power_supply").is_ok_and(|d| d.flatten().any(|e| read(e.path().join("type")).trim() == "Battery" && read(e.path().join("scope")).trim() != "Device"))
    }
    #[cfg(not(target_os = "linux"))]
    false
}

/// The rows of the menu.
pub fn rows(ui: u16, osd: u16) -> [String; 2] {
    let s = now();
    [label(s.base, s.most, ui, s.ui), label(s.base, s.osd_most, osd, s.osd)]
}

/// Looks at the window, and now and then at the screen it is on.
#[derive(Default)]
pub struct Watch {
    battery: Option<bool>,
    monitor: Option<Monitor>,
    seen: Option<(Vec2, f64)>,
}

impl Watch {
    /// At the start of every frame.
    pub fn step(&mut self, ui: u16, osd: u16, free: impl Fn(f32, Vec2) -> bool) {
        let (w, h) = macroquad::miniquad::window::screen_size();
        let (px, base, t) = (vec2(w, h).max(vec2(1.0, 1.0)), macroquad::miniquad::window::dpi_scale().max(0.1), get_time());
        if self.seen.is_none_or(|(was, at)| was != px || t - at > 3.0) {
            self.seen = Some((px, t));
            let m = macroquad::miniquad::pace::monitor();
            if m != self.monitor || self.battery.is_none() {
                let b = *self.battery.get_or_insert_with(battery);
                eprintln!("ui: window {w}x{h}, system scale {base:.2}, screen {m:?}, battery {b}, auto {:.2}", auto(m.as_ref(), px, base, b));
                self.monitor = m;
            }
        }
        // a browser counts in units that have the system's scale in them
        let auto = if cfg!(target_arch = "wasm32") { base * auto(None, px / base, 1.0, false) } else { auto(self.monitor.as_ref(), px, base, self.battery == Some(true)) };
        NOW.set(work_out(px, base, auto, crate::touch::on(), ui, osd, |k| free(k, px / k)));
        self::ui();
    }
}

#[cfg(test)]
pub fn set(s: Scale, on: f32) {
    NOW.set(s);
    ON.set(on);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(name: &str, size: (u32, u32), mm: (u32, u32)) -> Monitor {
        Monitor { name: name.into(), size, mm }
    }

    fn of(m: &Monitor, system: f32, battery: bool) -> f32 {
        auto(Some(m), vec2(m.size.0 as f32, m.size.1 as f32), system, battery)
    }

    #[test]
    fn a_laptop_gets_larger_texts_and_a_desk_what_it_had() {
        let hd = (1920, 1080);
        // the panel's millimetres, 14" to 15.6"
        for mm in [(309, 174), (344, 193)] {
            let k = of(&screen("eDP-1", hd, mm), 1.0, true);
            assert!((1.25..=1.42).contains(&k), "{mm:?}: {k}");
        }
        // none or made-up ones: by its name, or by the battery
        for (name, mm) in [("eDP-1", (0, 0)), ("eDP-1", (508, 286)), ("XWAYLAND0", (508, 286)), ("LVDS-1", (160, 90))] {
            let k = of(&screen(name, hd, mm), 1.0, true);
            assert!((1.25..=1.42).contains(&k), "{name} {mm:?}: {k}");
        }
        // 24" at a desk, also one plugged into a laptop, and a television
        for (name, mm, battery) in [("DP-1", (531, 299), false), ("HDMI-A-1", (531, 299), true), ("HDMI-A-1", (508, 286), true), ("DP-3", (0, 0), true), ("XWAYLAND0", (0, 0), false), ("HDMI-1", (1210, 680), true)] {
            assert_eq!(of(&screen(name, hd, mm), 1.0, battery), 1.0, "{name} {mm:?}");
        }
        assert_eq!(auto(None, vec2(1920.0, 1080.0), 1.0, false), 1.0, "a window on an unknown screen");
        // more dots
        assert!((of(&screen("DP-1", (2560, 1440), (597, 336)), 1.0, false) - 1.333).abs() < 0.01);
        assert_eq!(of(&screen("DP-1", (3840, 2160), (597, 336)), 1.0, false), 2.0);
        assert_eq!(of(&screen("DP-1", (1080, 1920), (299, 531)), 1.0, false), 1.0, "upright");
        let small = of(&screen("eDP-1", (1366, 768), (309, 174)), 1.0, true);
        assert!((1.0..1.1).contains(&small), "{small}");
    }

    #[test]
    fn a_scale_is_not_counted_twice() {
        let laptop = |size| screen("eDP-1", size, (309, 174));
        let whole = of(&laptop((1920, 1080)), 1.0, true);
        // the desktop tells programs to be larger
        assert_eq!(of(&laptop((1920, 1080)), 1.25, true), whole);
        assert_eq!(of(&laptop((1920, 1080)), 2.0, true), 2.0);
        // it enlarges the window itself, which then has fewer pixels
        let k = of(&laptop((1536, 864)), 1.0, true) * 1.25;
        assert!((k - whole).abs() < 0.02, "{k} {whole}");
        let k = of(&screen("DP-1", (2560, 1440), (597, 336)), 1.0, false) * 1.5;
        assert!((k - 2.0).abs() < 0.01, "a 4K screen at 150 %: {k}");
    }

    /// At every size there is the room the menus are made for, or the window
    /// itself is too small and all of it is seen, smaller.
    #[test]
    fn nothing_is_larger_than_the_window() {
        for (w, h) in [(1280.0, 720.0), (1366.0, 768.0), (1920.0, 1080.0), (2560.0, 1440.0), (3840.0, 2160.0), (800.0, 600.0), (1000.0, 500.0), (3440.0, 1440.0), (1080.0, 1920.0)] {
            for base in [1.0, 1.25, 2.0] {
                for p in std::iter::once(0).chain(STEPS) {
                    let px = vec2(w, h);
                    let s = work_out(px, base, base * 1.3, false, p, p, |_| true);
                    for k in [s.ui, s.osd] {
                        let room = px / k;
                        assert!(room.x > ROOM.x - 0.5 && room.y > ROOM.y - 0.5, "{w}x{h} {p}: {room}");
                    }
                    assert!(s.osd <= s.ui + 1e-4 || p == 0 && s.osd <= s.most);
                }
            }
        }
        let s = work_out(vec2(1920.0, 1080.0), 1.0, 1.0, false, 0, 0, |_| true);
        assert_eq!((s.ui, s.osd), (1.0, 1.0), "as it always was");
    }

    #[test]
    fn steps_go_round_and_end_at_what_fits() {
        let s = work_out(vec2(1920.0, 1080.0), 1.0, 1.35, false, 0, 0, |_| true);
        let mut at = 0;
        let round: Vec<u16> = (0..8).map(|_| { at = turn(s.base, s.most, at, 1); at }).collect();
        assert_eq!(round, [70, 80, 90, 100, 110, 125, 140, 0]);
        assert_eq!(turn(s.base, s.most, 0, -1), 140);
        // saved on a larger screen
        assert_eq!((turn(s.base, s.most, 200, 1), turn(s.base, s.most, 200, -1)), (0, 140));
        // the keys go on from what is seen
        assert_eq!((nudge(&s, true), nudge(&s, false)), (140, 125));
        let at = |p| work_out(vec2(1920.0, 1080.0), 1.0, 1.35, false, p, p, |_| true);
        assert_eq!((nudge(&at(140), true), nudge(&at(70), false), nudge(&at(200), false)), (140, 70, 140));
        assert_eq!(label(1.0, 1.5, 0, 1.35), "AUTO (135 %)");
        assert_eq!(label(1.0, 1.5, 110, 1.1), "110 %");
        assert_eq!(label(1.0, 1.5, 200, 1.5), "200 % (FITS 150 %)");
    }

    /// What the page of a phone says stays at its place.
    #[test]
    fn places_of_the_page_are_converted() {
        set(Scale { base: 2.0, ui: 1.5, osd: 2.0, auto: 2.0, most: 3.0, osd_most: 2.0 }, 1.5);
        assert_eq!(from_window(30.0), 40.0);
        crate::touch::set(crate::touch::State { on: true, hole: Some(Rect::new(30.0, 60.0, 90.0, 120.0)), ..Default::default() });
        assert_eq!(crate::touch::hole(), Some(Rect::new(40.0, 80.0, 120.0, 160.0)));
        crate::touch::set(Default::default());
        set(Scale { base: 1.0, ui: 1.0, osd: 1.0, auto: 1.0, most: 1.0, osd_most: 1.0 }, 1.0);
        // on a phone the page grows, not the picture's texts
        let s = work_out(vec2(1800.0, 800.0), 1.5, 1.5, true, 140, 140, |_| true);
        assert_eq!((s.ui, s.osd), (1.5, 1.5));
        assert_eq!(label(s.base, s.most, 140, s.ui), "140 %");
    }
}
