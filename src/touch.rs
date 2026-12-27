//! Phones and tablets. The page draws the menus and the buttons there
//! (web/platform.js): the game tells it what is on the screen, `show`, and
//! hears what was tapped, `row` to `did`. Without a touch screen, and in the
//! native game, `on` is false and nothing here has an effect.
use macroquad::prelude::*;
use std::cell::RefCell;

/// What a tap asked for. Taps that only stand for a key arrive as that key.
/// Only the wasm build constructs these (the page's messages arrive there
/// and nowhere else), so the plain-bin compile the integration tests force
/// calls them dead; they stay.
#[derive(Clone, Debug, Default, PartialEq)]
#[allow(dead_code)]
pub enum Act {
    #[default]
    None,
    /// this row of the list is meant, by the key that comes with it
    Row(usize),
    Tab(usize),
    /// a new text for a row
    Text(usize, String),
    Do(String),
}

impl Act {
    /// Wasm-only caller: the page's tap messages. Dead in the plain-bin
    /// compile on purpose, see the enum above.
    #[allow(dead_code)]
    pub fn read(s: &str) -> Act {
        let (what, rest) = s.split_once(' ').unwrap_or((s, ""));
        let (n, text) = rest.split_once(' ').unwrap_or((rest, ""));
        match (what, n.parse()) {
            ("row", Ok(i)) => Act::Row(i),
            ("tab", Ok(i)) => Act::Tab(i),
            ("text", Ok(i)) => Act::Text(i, text.to_string()),
            ("do", _) if !n.is_empty() => Act::Do(n.to_string()),
            _ => Act::None,
        }
    }
}

/// What the page knows, in units of the game's screen.
#[derive(Clone, Debug, Default)]
pub struct State {
    /// the fingers are in use: the page draws the menus
    pub on: bool,
    /// a phone or tablet, whatever is in use now
    pub device: bool,
    /// the touch sticks are shown
    pub sticks: bool,
    /// it is the fingers that fly, not a controller or a keyboard
    pub glass: bool,
    /// a finger is on the trigger
    pub fire: bool,
    /// a finger is on START, the way back after a crash
    pub back: bool,
    /// the controller that was flying has gone
    pub lost: bool,
    /// what the sticks and buttons leave free at the bottom: left, right,
    /// lowest line
    pub free: [f32; 3],
    /// the page's place for a turning model
    pub hole: Option<Rect>,
    pub act: Act,
}

thread_local! {
    static NOW: RefCell<State> = RefCell::default();
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub fn set(s: State) {
    NOW.replace(s);
}

pub fn on() -> bool {
    NOW.with_borrow(|s| s.on)
}

pub fn device() -> bool {
    NOW.with_borrow(|s| s.device)
}

pub fn sticks() -> bool {
    NOW.with_borrow(|s| s.sticks)
}

pub fn glass() -> bool {
    NOW.with_borrow(|s| s.glass)
}

pub fn fire() -> bool {
    NOW.with_borrow(|s| s.fire)
}

pub fn back() -> bool {
    NOW.with_borrow(|s| s.back)
}

pub fn lost_pad() -> bool {
    NOW.with_borrow(|s| s.lost)
}

pub fn hole() -> Option<Rect> {
    let u = crate::scale::from_window;
    NOW.with_borrow(|s| s.hole.filter(|_| s.on)).map(|r| Rect::new(u(r.x), u(r.y), u(r.w), u(r.h)))
}

pub fn row() -> Option<usize> {
    NOW.with_borrow(|s| if let Act::Row(i) = s.act { Some(i) } else { None })
}

pub fn tab() -> Option<usize> {
    NOW.with_borrow(|s| if let Act::Tab(i) = s.act { Some(i) } else { None })
}

pub fn text() -> Option<(usize, String)> {
    NOW.with_borrow(|s| if let Act::Text(i, t) = &s.act { Some((*i, t.clone())) } else { None })
}

/// Was this button of the page tapped?
pub fn did(what: &str) -> bool {
    NOW.with_borrow(|s| matches!(&s.act, Act::Do(d) if d == what))
}

/// The throttle on the glass, see `platform::touch_throttle`.
pub fn throttle(v: f32, set: bool) {
    #[cfg(target_arch = "wasm32")]
    crate::platform::touch_throttle(v, set);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (v, set);
}

/// One text with a finger on the glass, another one without.
pub fn say<'a>(finger: &'a str, else_: &'a str) -> &'a str {
    if on() { finger } else { else_ }
}

/// A new flight: the throttle goes down unless a thumb holds it.
pub fn rest() {
    #[cfg(target_arch = "wasm32")]
    crate::platform::touch_rest();
}

/// Tells the page what is on the screen.
pub fn show(screen: &serde_json::Value) {
    #[cfg(target_arch = "wasm32")]
    crate::platform::touch_show(&screen.to_string());
    #[cfg(not(target_arch = "wasm32"))]
    let _ = screen;
}

/// "LABEL           VALUE" of a menu page in two. The rows of most pages have
/// their value from the 17th letter on.
pub fn split(row: &str) -> (&str, Option<&str>) {
    if let Some((name, key)) = row.split_once(" [") {
        return (name.trim_end(), Some(key.trim_end_matches(']')));
    }
    const BOOM: [&str; 4] = ["EXPLOSION TYPE ", "EXPLOSION SIZE ", "EXPLOSION PARTICLES ", "REDUCED FLASHES "];
    let at = BOOM.iter().find(|l| row.starts_with(**l)).map_or(16, |l| l.len());
    match (row.get(..at), row.get(at..)) {
        (Some(a), Some(b)) if !b.trim().is_empty() && a.ends_with(' ') => (a.trim_end(), Some(b.trim())),
        _ => (row.trim_end(), None),
    }
}

/// Side of the minimap between the sticks.
pub fn map_size() -> f32 {
    if narrow() { 116.0 } else { 140.0 }
}

/// `State::free` in the units that are drawn in now.
fn free() -> [f32; 3] {
    NOW.with_borrow(|s| s.free).map(crate::scale::from_window)
}

/// Is there no room for the texts beside the minimap?
fn narrow() -> bool {
    let [l, r, _] = free();
    r - l < 500.0
}

/// Corner of the minimap: at the right end of the free part, or over the
/// texts.
pub fn map_at() -> Vec2 {
    let [l, r, b] = free();
    let m = map_size();
    if narrow() { vec2((l + r - m) * 0.5, b - 136.0 - m) } else { vec2(r - 8.0 - m, b - 8.0 - m) }
}

/// Where the lines above the block at the bottom begin.
pub fn block_top() -> Vec2 {
    let [l, _, b] = free();
    vec2(l + 8.0, b - 128.0 - if narrow() { 8.0 + map_size() } else { 24.0 })
}

/// Place of an OSD element that is still where it was at first: the thumbs
/// would hide the corners. As in `osd_widget_box`: left end and base line.
pub fn osd(idx: usize, sw: f32, w: f32) -> Option<(f32, f32)> {
    let [l, r, b] = sticks().then(free)?;
    let x = if narrow() { ((l + r - 340.0) * 0.5).max(l + 4.0) } else { l + 8.0 };
    Some(match idx {
        // beside the compass, over the outer edge of the picture's middle
        // (right of RSSI and HOME)
        4 => ((sw * 0.5 - 330.0 - w * 0.5).max(252.0), 64.0),
        5 => (sw * 0.5 + 185.0, 130.0),
        6 => (x, b - 74.0),
        7 => (x, b - 43.0),
        8 => (x, b - 106.0),
        9 => (x, b - 12.0),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taps_are_read_and_nonsense_is_not() {
        assert_eq!(Act::read("row 12"), Act::Row(12));
        assert_eq!(Act::read("tab 3"), Act::Tab(3));
        assert_eq!(Act::read("text 5 my name  x"), Act::Text(5, "my name  x".into()));
        assert_eq!(Act::read("text 5 "), Act::Text(5, String::new()));
        assert_eq!(Act::read("do arm"), Act::Do("arm".into()));
        for s in ["", "row", "row -1", "row x", "tab ", "do ", "do", "nonsense 4"] {
            assert_eq!(Act::read(s), Act::None, "{s:?}");
        }
    }

    #[test]
    fn nothing_happens_without_a_page() {
        set(State::default());
        assert!(!on() && !device() && !sticks() && !lost_pad() && !fire() && !did("arm"));
        assert_eq!((row(), tab(), text(), hole()), (None, None, None, None));
        assert!((0..10).all(|i| osd(i, 1280.0, 200.0).is_none()));
        assert_eq!(say("a", "b"), "b");
    }

    #[test]
    fn rows_fall_into_label_and_value() {
        assert_eq!(split("MASTER VOLUME   80%"), ("MASTER VOLUME", Some("80%")));
        assert_eq!(split("GRAPHICS PRESET LOW"), ("GRAPHICS PRESET", Some("LOW")));
        assert_eq!(split("EXPLOSION PARTICLES HIGH"), ("EXPLOSION PARTICLES", Some("HIGH")));
        assert_eq!(split("EXPLOSION TYPE BIG ONE"), ("EXPLOSION TYPE", Some("BIG ONE")));
        assert_eq!(split("REDUCED FLASHES ON"), ("REDUCED FLASHES", Some("ON")));
        assert_eq!(split("ARM / DISARM   [BTN 3]"), ("ARM / DISARM", Some("BTN 3")));
        assert_eq!(split("PITCH UP     [UP]"), ("PITCH UP", Some("UP")));
        assert_eq!(split("QUICK FLY"), ("QUICK FLY", None));
        assert_eq!(split("START THE DOGFIGHT"), ("START THE DOGFIGHT", None));
        assert_eq!(split("PILOT NAME      "), ("PILOT NAME", None));
    }

    fn sticks_at(l: f32, r: f32, b: f32) {
        set(State { on: true, device: true, sticks: true, free: [l, r, b], ..Default::default() });
    }

    /// The sticks of a phone held sideways, a small one, a tablet and a
    /// tablet upright: nothing lies under them, on each other or outside.
    #[test]
    fn the_osd_stays_between_the_sticks() {
        for (sw, sh, l, r) in [(1363.0, 630.0, 290.0, 1073.0), (1120.0, 630.0, 292.0, 828.0), (1280.0, 720.0, 330.0, 950.0), (1120.0, 1612.0, 340.0, 780.0)] {
            sticks_at(l, r, sh);
            let size = [(0.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0), (145.0, 66.0), (145.0, 66.0), (275.0, 30.0), (250.0, 30.0), (190.0, 30.0), (340.0, 30.0)];
            let mut boxes: Vec<(usize, Rect)> = (6..10).map(|i| {
                let (x, y) = osd(i, sw, size[i].0).unwrap();
                (i, Rect::new(x, y - 22.0, size[i].0, 28.0))
            }).collect();
            let m = map_at();
            boxes.push((99, Rect::new(m.x, m.y, map_size(), map_size())));
            for (i, a) in &boxes {
                assert!(a.x >= l && a.right() <= r && a.bottom() <= sh, "{sw}x{sh}: {i} {a:?}");
                for (j, b) in boxes.iter().filter(|b| b.0 > *i) {
                    assert!(a.intersect(*b).is_none(), "{sw}x{sh}: {i} {a:?} on {j} {b:?}");
                }
            }
            // the middle of the picture stays free
            assert!(boxes.iter().all(|b| b.1.y > sh * 0.5), "{sw}x{sh}");
            // left and right of the compass, which is 520 wide
            for i in [4, 5] {
                let (x, y) = osd(i, sw, 145.0).unwrap();
                assert!(x > 0.0 && x + 145.0 < sw && y < 200.0);
            }
        }
        set(State::default());
    }
}
