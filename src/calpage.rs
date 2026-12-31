//! The pages that measure a controller: which one it is, which way its sticks
//! go, how far they go. Only drawing and the places of the buttons; what is
//! measured and saved is in src/calwalk.rs.
use macroquad::prelude::*;

const ORANGE: Color = Color::new(1.0, 0.55, 0.0, 1.0);
const BLUE: Color = Color::new(0.0, 0.53, 1.0, 1.0);
const GREEN: Color = Color::new(0.4, 1.0, 0.5, 1.0);
const FAINT: Color = Color::new(1.0, 1.0, 1.0, 0.22);
const SOFT: Color = Color::new(1.0, 1.0, 1.0, 0.72);
const PANEL: Color = Color::new(0.10, 0.14, 0.22, 0.9);

/// Width of the column everything stands in.
const COLUMN: f32 = 720.0;
/// Edge of the field of one stick.
const FIELD: f32 = 210.0;
/// What the controller can be, in the order of `cal_sel`.
const KINDS: [(&str, &str); 3] = [("GAMEPAD", "two thumb sticks"), ("FPV RADIO", "transmitter on USB"), ("SKIP", "fly with the keyboard")];

fn left(sw: f32) -> f32 {
    ((sw - COLUMN) / 2.0).max(16.0)
}

fn wide(sw: f32) -> f32 {
    COLUMN.min(sw - 32.0)
}

/// Leaves without saving (last page).
pub fn discard(sw: f32, sh: f32) -> Rect {
    Rect::new(left(sw) + wide(sw) - 330.0, sh - 84.0, 155.0, 42.0)
}

/// On to the next page, or saves on the last one.
pub fn next(sw: f32, sh: f32) -> Rect {
    Rect::new(left(sw) + wide(sw) - 155.0, sh - 84.0, 155.0, 42.0)
}

/// Switches "no thrust in the middle" (last page).
pub fn middle(sw: f32, sh: f32) -> Rect {
    Rect::new(left(sw), sh - 84.0, 330.0, 42.0)
}

fn centred(t: &str, x: f32, y: f32, size: f32, col: Color) {
    let w = measure_text(t, None, size as u16, 1.0).width;
    draw_text(t, x - w / 2.0, y, size, col);
}

fn button(r: Rect, t: &str, main: bool) {
    if main {
        draw_rectangle(r.x, r.y, r.w, r.h, ORANGE);
    } else {
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, SOFT);
    }
    centred(t, r.x + r.w / 2.0, r.y + 28.0, 20.0, if main { BLACK } else { WHITE });
}

/// Title and the three steps, the present one lit.
pub fn head(step: usize, title: &str, say: &str) {
    let sw = screen_width();
    let (x, w) = (left(sw), wide(sw));
    for (i, t) in ["1  CONTROLLER", "2  DIRECTIONS", "3  TRAVEL"].iter().enumerate() {
        let x = x + i as f32 * w / 3.0;
        let col = if i + 1 == step { ORANGE } else if i + 1 < step { BLUE } else { FAINT };
        draw_rectangle(x, 34.0, w / 3.0 - 8.0, 4.0, col);
        draw_text(t, x, 60.0, 16.0, if i + 1 == step { WHITE } else { SOFT });
    }
    draw_text(title, x, 108.0, 32.0, WHITE);
    draw_text(say, x, 136.0, 18.0, SOFT);
}

/// A radio that is there and sends no sticks.
pub const NO_STICKS: [&str; 5] = [
    "It is found, but it sends no sticks.",
    "On a radio with EdgeTX: MODEL SETUP > USB JOYSTICK > MODE: CLASSIC.",
    "(ADVANCED only sends the channels that are set to AXIS there.)",
    "Then pull the cable, plug it in again and choose USB JOYSTICK (HID).",
    "This page goes on by itself.",
];
/// A radio that is not there.
const NOT_THERE: [&str; 2] = ["Switch the radio on first, then plug it in at its USB socket for data", "and choose USB JOYSTICK (HID) on its screen, not STORAGE or SERIAL."];
/// The arrow has been there for a while and nothing moved.
const STUCK_RADIO: [&str; 3] = [
    "Nothing moves. On the radio: is a model chosen whose channels 1 to 4 are the sticks?",
    "MODEL SETUP > USB JOYSTICK > MODE has to be CLASSIC. Then plug it in again.",
    "BACKSPACE: choose another controller.",
];
const STUCK_PAD: [&str; 2] = ["Nothing moves. Is it switched on, and is it the right one?", "BACKSPACE: choose another controller."];

fn say_all(lines: &[&str], x: f32, y: f32, col: Color) {
    for (i, t) in lines.iter().enumerate() {
        draw_text(t, x, y + i as f32 * 22.0, 17.0, col);
    }
}

/// First page. `names`: the controllers found, `dev` and `kind` the chosen
/// ones, `alarm`: somebody chose a controller although there is none.
/// `no_sticks`: the chosen one has no axes at all.
pub fn choose(names: &[String], dev: usize, kind: usize, alarm: bool, no_sticks: bool) {
    let (sw, sh) = (screen_width(), screen_height());
    let (x, w) = (left(sw), wide(sw));
    head(1, "WHAT DO YOU FLY WITH?", "Choose your controller and what kind it is.");
    let tw = (w - 24.0) / 3.0;
    for (i, (t, say)) in KINDS.iter().enumerate() {
        let x = x + i as f32 * (tw + 12.0);
        draw_rectangle(x, 166.0, tw, 84.0, PANEL);
        if i == kind {
            draw_rectangle(x, 166.0, tw, 5.0, ORANGE);
            draw_rectangle_lines(x, 166.0, tw, 84.0, 2.0, ORANGE);
        }
        centred(t, x + tw / 2.0, 206.0, 22.0, if i == kind { WHITE } else { SOFT });
        centred(say, x + tw / 2.0, 232.0, 15.0, SOFT);
    }
    for (i, t) in names.iter().enumerate() {
        let y = 270.0 + i as f32 * 40.0;
        draw_rectangle(x, y, w, 34.0, PANEL);
        if i == dev {
            draw_rectangle(x, y, 5.0, 34.0, ORANGE);
        }
        draw_text(t, x + 18.0, y + 23.0, 18.0, if i == dev { WHITE } else { SOFT });
    }
    if names.is_empty() {
        draw_text("No controller found. Plug one in, or choose SKIP.", x, 294.0, 18.0, if alarm { ORANGE } else { SOFT });
        if kind == 1 {
            say_all(&NOT_THERE, x, 322.0, SOFT);
        }
    } else if no_sticks {
        say_all(&NO_STICKS, x, 288.0 + names.len() as f32 * 40.0, ORANGE);
    }
    draw_text("A/D KIND    W/S CONTROLLER    ENTER GOES ON    ESC SKIPS", x, sh - 40.0, 14.0, SOFT);
}

/// The two fields for the sticks: their middles.
fn fields(sw: f32) -> [Vec2; 2] {
    let (x, w) = (left(sw), wide(sw));
    [vec2(x + w * 0.25, 300.0), vec2(x + w * 0.75, 300.0)]
}

/// What is wrong on the second page.
#[derive(Clone, Copy, PartialEq)]
pub enum Trouble {
    None,
    Gone,
    NoSticks,
    Stuck,
    /// a radio that did not begin with the throttle at the bottom
    High,
}

/// Second page. `radio`: its throttle has to start at the bottom. `step`: 0 left up, 1 left right, 2 right up, 3 right right;
/// `found`: axis and direction for each stick, up and right.
pub fn directions(step: usize, found: [[Option<(usize, bool)>; 2]; 2], radio: bool, trouble: Trouble) {
    let (sw, sh) = (screen_width(), screen_height());
    let (stick, up) = ((step / 2).min(1), step % 2 == 0);
    // (the hands of a radio may have it the other way round)
    let say = if radio {
        ["Push the THROTTLE up.", "Push the YAW stick to the right.", "Push the PITCH stick up, away from you.", "Push the ROLL stick to the right."]
    } else {
        ["Push the LEFT stick up.", "Push the LEFT stick to the right.", "Push the RIGHT stick up.", "Push the RIGHT stick to the right."]
    }[step.min(3)];
    let how = if radio && step == 0 { "Begin with the throttle all the way down. Leave the switches alone." } else if radio { "The arrow shows it for mode 2. Then let it go back." } else { "Then let it go back. The next one follows by itself." };
    head(2, say, if trouble == Trouble::Gone { "The controller is gone. Plug it in again, and it goes on from here." } else { how });
    for (s, c) in fields(sw).into_iter().enumerate() {
        let r = FIELD / 2.0;
        let on = s == stick;
        draw_circle(c.x, c.y, r, PANEL);
        draw_circle_lines(c.x, c.y, r, 3.0, if on { ORANGE } else { FAINT });
        draw_line(c.x - r, c.y, c.x + r, c.y, 1.0, FAINT);
        draw_line(c.x, c.y - r, c.x, c.y + r, 1.0, FAINT);
        let d = if !on { Vec2::ZERO } else if up { vec2(0.0, -1.0) } else { vec2(1.0, 0.0) };
        if on {
            let (tip, n) = (c + d * (r - 10.0), d.perp());
            let neck = tip - d * 26.0;
            draw_line(c.x, c.y, neck.x, neck.y, 12.0, ORANGE);
            draw_triangle(tip, neck + n * 22.0, neck - n * 22.0, ORANGE);
        }
        draw_circle(c.x, c.y, 16.0, if on { WHITE } else { FAINT });
        for (k, t) in ["up", "right"].iter().enumerate() {
            let (t, col) = match found[s][k] {
                Some((a, plus)) => (format!("{t}: axis {a}{}", if plus { "" } else { ", reversed" }), GREEN),
                None => (format!("{t}: not yet"), SOFT),
            };
            centred(&t, c.x, c.y + r + 28.0 + k as f32 * 24.0, 17.0, col);
        }
    }
    let y = 484.0;
    match trouble {
        Trouble::NoSticks => say_all(&NO_STICKS, left(sw), y, ORANGE),
        Trouble::Stuck if radio => say_all(&STUCK_RADIO, left(sw), y, ORANGE),
        Trouble::Stuck => say_all(&STUCK_PAD, left(sw), y, ORANGE),
        Trouble::High => say_all(&["The throttle seems to be at the top. Pull it down, then BACKSPACE and ENTER."], left(sw), y, ORANGE),
        _ => {}
    }
    button(next(sw, sh), "SKIP THIS", false);
    draw_text("ENTER SKIPS THIS PAGE    BACKSPACE GOES BACK", left(sw), sh - 58.0, 14.0, SOFT);
}

/// What the last page shows of one direction of a stick, all in shares of its
/// full travel from the middle: where it has been and where it is.
#[derive(Clone, Copy, Default)]
pub struct Travel {
    pub low: f32,
    pub high: f32,
    pub now: f32,
}

impl Travel {
    /// How much of the way from end to end has been seen.
    pub fn done(self) -> f32 {
        ((self.high - self.low) / 2.0).clamp(0.0, 1.0)
    }
}

/// Third page. `sticks`: for the left and the right one, sideways and up.
pub fn travel(sticks: [[Travel; 2]; 2], connected: bool, middle_off: bool) {
    let (sw, sh) = (screen_width(), screen_height());
    head(3, "ROUND THE EDGES", "Lead both sticks slowly round the edge, until each field is painted.");
    for (c, s) in fields(sw).into_iter().zip(sticks) {
        let (r, k) = (FIELD / 2.0, FIELD / 2.0 - 12.0);
        draw_rectangle(c.x - r, c.y - r, FIELD, FIELD, PANEL);
        let full = s.iter().all(|t| t.done() >= 0.95);
        let col = if full { GREEN } else { BLUE };
        let (x0, x1) = (c.x + s[0].low.clamp(-1.0, 1.0) * k, c.x + s[0].high.clamp(-1.0, 1.0) * k);
        let (y0, y1) = (c.y - s[1].high.clamp(-1.0, 1.0) * k, c.y - s[1].low.clamp(-1.0, 1.0) * k);
        draw_rectangle(x0, y0, x1 - x0, y1 - y0, Color::new(col.r, col.g, col.b, 0.38));
        draw_rectangle_lines(c.x - r, c.y - r, FIELD, FIELD, 2.0, if full { GREEN } else { FAINT });
        draw_line(c.x - r, c.y, c.x + r, c.y, 1.0, FAINT);
        draw_line(c.x, c.y - r, c.x, c.y + r, 1.0, FAINT);
        let p = vec2(c.x + s[0].now.clamp(-1.0, 1.0) * k, c.y - s[1].now.clamp(-1.0, 1.0) * k);
        draw_circle(p.x, p.y, 10.0, ORANGE);
        draw_circle_lines(p.x, p.y, 10.0, 2.0, WHITE);
        for (i, t) in ["sideways", "up and down"].iter().enumerate() {
            let d = s[i].done();
            centred(&format!("{t}  {} %", (d * 100.0) as u32), c.x, c.y + r + 28.0 + i as f32 * 24.0, 17.0, if d >= 0.95 { GREEN } else { SOFT });
        }
    }
    if !connected {
        draw_text("The controller is gone. Plug it in again, and it goes on from here.", left(sw), 166.0, 16.0, ORANGE);
    }
    let m = middle(sw, sh);
    draw_rectangle(m.x, m.y + 8.0, 48.0, 26.0, if middle_off { ORANGE } else { FAINT });
    draw_rectangle(m.x + if middle_off { 25.0 } else { 3.0 }, m.y + 11.0, 20.0, 20.0, WHITE);
    draw_text("No thrust in the middle  (L)", m.x + 60.0, m.y + 19.0, 17.0, WHITE);
    draw_text("for a throttle stick that springs back", m.x + 60.0, m.y + 38.0, 14.0, SOFT);
    button(discard(sw, sh), "DISCARD", false);
    button(next(sw, sh), "SAVE", true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_lie_side_by_side_on_every_screen() {
        for (w, h) in [(800.0, 480.0), (1280.0, 720.0), (1920.0, 1080.0), (3840.0, 1080.0)] {
            let all = [middle(w, h), discard(w, h), next(w, h)];
            for (i, a) in all.iter().enumerate() {
                assert!(a.x >= 0.0 && a.y >= 0.0 && a.right() <= w && a.bottom() <= h, "{w}x{h}: {a:?}");
                assert!(all[i + 1..].iter().all(|b| !a.overlaps(b)), "{w}x{h}: {a:?}");
            }
        }
    }

    /// A field counts as painted from end to end, not when one side was seen.
    #[test]
    fn travel_counts_both_sides() {
        let t = |low, high| Travel { low, high, now: 0.0 }.done();
        assert_eq!((t(0.0, 1.0), t(-1.0, 1.0), t(-1.2, 1.1), t(-1.0, 0.0), t(0.0, 0.0)), (0.5, 1.0, 1.0, 0.5, 0.0));
    }
}
