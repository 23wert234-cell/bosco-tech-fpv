//! The pause screen on a server. It lies over the flight and stops nothing:
//! aircraft, clock, damage and the others go on behind it. Alone the game
//! really stands still, that is `paused` in main.rs.
use macroquad::prelude::*;

/// Under the title, so that nobody takes it for a real pause.
pub const GOES_ON: &str = "THE GAME GOES ON";

/// Below both kinds of pause.
pub const SIZE: &str = "TEXT TOO SMALL OR TOO LARGE?  CTRL + / -   OR   OPTIONS > SCREEN & TEXT";

/// `paused` (everything stands) and `open` (only this screen lies over the
/// flight), as they may be with or without a server. A server waits for nobody,
/// and whoever loses it with the screen open finds the game paused.
pub fn settle(paused: bool, open: bool, online: bool) -> (bool, bool) {
    if online { (false, paused || open) } else { (paused || open, false) }
}

/// What the player has set, unless it is fixed on a server.
pub fn always(own: bool, online: bool) -> bool {
    own || online
}

pub fn always_row(own: bool, online: bool) -> &'static str {
    match (online, own) {
        (true, _) => "ON (ALWAYS ON ONLINE)",
        (_, true) => "ON",
        _ => "OFF",
    }
}

/// A longer gap between two frames than this is a window that was not drawn
/// (another desktop, a sleeping tab), not a slow computer.
const GAP: f32 = 0.25;

/// What the clock of a race has missed when the last frame was `real` seconds
/// ago and the flight goes on by `dt`: standing still may not make a record.
pub fn missed(real: f32, dt: f32) -> f32 {
    if real > GAP { real - dt } else { 0.0 }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Resume,
    /// another place to start, see spawn.rs
    Start,
    Options,
    Leave,
    Vote(usize),
}

const ROWS: [(Hit, &str); 4] = [(Hit::Resume, "RESUME  [ESC]"), (Hit::Start, "PLACE TO START  [P]"), (Hit::Options, "OPTIONS  [O]"), (Hit::Leave, "LEAVE  [Q]")];

/// Where everything is, for `votes` things to vote for. `start`: this flight
/// may begin anywhere.
pub struct Place {
    pub top: f32,
    pub rows: Vec<(Rect, Hit, &'static str)>,
    pub votes: Vec<Rect>,
}

pub fn place(sw: f32, sh: f32, votes: usize, start: bool) -> Place {
    let (w, h, gap) = (260.0, 42.0, 10.0);
    let pw = (sw - 32.0).min(if votes > 3 { 900.0 } else { 620.0 });
    let pics: Vec<Rect> = (0..votes).map(|i| crate::maps::vote_rect(i, votes, (sw - pw) * 0.5, 0.0, pw)).collect();
    let vote_h = pics.first().map_or(0.0, |r| r.h + 62.0);
    let head = 92.0;
    let which = ROWS.into_iter().filter(|r| start || r.0 != Hit::Start);
    let n = which.clone().count() as f32;
    let top = ((sh - head - n * (h + gap) - vote_h) * 0.5).max(4.0);
    let rows = which.enumerate().map(|(i, (hit, t))| (Rect::new((sw - w) * 0.5, top + head + i as f32 * (h + gap), w, h), hit, t)).collect();
    let y = top + head + n * (h + gap) + 38.0;
    Place { top, rows, votes: pics.into_iter().map(|r| Rect { y, ..r }).collect() }
}

impl Place {
    pub fn at(&self, p: Vec2) -> Option<Hit> {
        let row = self.rows.iter().find(|r| r.0.contains(p)).map(|r| r.1);
        row.or_else(|| self.votes.iter().position(|r| r.contains(p)).map(Hit::Vote))
    }
}

/// How many things there are to vote for in what `NetClient::vote_for_page` says.
pub fn ballots(vote: &Option<serde_json::Value>) -> usize {
    vote.as_ref().and_then(|v| v["maps"].as_array()).map_or(0, Vec::len)
}

pub fn draw(vote: &Option<serde_json::Value>, start: bool) {
    let (sw, sh) = (screen_width(), screen_height());
    let mouse = Vec2::from(mouse_position());
    let mid = |t: &str, y: f32, size: f32, col: Color| {
        draw_text(t, (sw - measure_text(t, None, size as u16, 1.0).width) * 0.5, y, size, col);
    };
    draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.02, 0.02, 0.05, 0.55));
    let p = place(sw, sh, ballots(vote), start);
    // (nothing of the flight between the words)
    draw_rectangle((sw - 320.0) * 0.5, p.top - 2.0, 320.0, p.rows[p.rows.len() - 1].0.bottom() - p.top + 12.0, Color::new(0.03, 0.04, 0.06, 0.82));
    mid("PAUSE", p.top + 44.0, 56.0, WHITE);
    mid(GOES_ON, p.top + 74.0, 24.0, Color::new(1.0, 0.72, 0.25, 1.0));
    if p.votes.last().is_none_or(|r| r.bottom() + 50.0 < sh) {
        mid(SIZE, sh - 14.0, 16.0, Color::new(1.0, 1.0, 1.0, 0.7));
    }
    for (r, _, t) in &p.rows {
        let blue = |a| Color::new(0.4, 0.9, 1.0, a);
        draw_rectangle(r.x, r.y, r.w, r.h, blue(if r.contains(mouse) { 0.34 } else { 0.18 }));
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, blue(0.9));
        mid(t, r.y + 28.0, 24.0, WHITE);
    }
    let Some(v) = vote.as_ref().filter(|_| !p.votes.is_empty()) else { return };
    let (maps, needed) = (v["maps"].as_array().unwrap(), v["needed"].as_u64().unwrap_or(0));
    let first = p.votes[0];
    let pw = (sw - 32.0).min(if maps.len() > 3 { 900.0 } else { 620.0 });
    mid(&format!("{}  -  PRESS [1] TO [{}]", v["title"].as_str().unwrap_or("Vote for the next map").to_uppercase(), maps.len()), first.y - 12.0, 18.0, WHITE);
    let names: Vec<&str> = maps.iter().map(|m| m["map"].as_str().unwrap_or("")).collect();
    let mine = maps.iter().position(|m| m["mine"] == true);
    crate::maps::draw_vote(&names, mine, (sw - pw) * 0.5, first.y, pw);
    for (r, m) in p.votes.iter().zip(maps) {
        let n = &m["n"];
        let mut t = format!("{}  {n}{}", m["t"].as_str().unwrap_or(""), if needed > 0 { format!("/{needed}") } else { String::new() });
        let mut size = 16.0;
        while measure_text(&t, None, size as u16, 1.0).width > r.w && size > 11.0 {
            size -= 1.0;
        }
        while measure_text(&t, None, size as u16, 1.0).width > r.w && !t.is_empty() {
            t.pop();
        }
        draw_text(&t, r.x, r.y + r.h + 17.0, size, WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_waits_for_nobody() {
        // alone the pause is one, on a server only the screen
        assert_eq!(settle(true, false, false), (true, false));
        assert_eq!(settle(true, false, true), (false, true));
        assert_eq!(settle(false, true, true), (false, true));
        // the server is gone, or left through the menu
        assert_eq!(settle(false, true, false), (true, false));
        for online in [false, true] {
            assert_eq!(settle(false, false, online), (false, false));
        }
    }

    #[test]
    fn damage_and_sag_are_always_on_on_a_server() {
        for own in [false, true] {
            assert!(always(own, true) && always_row(own, true).starts_with("ON"));
            // and offline as it was set
            assert_eq!(always(own, false), own);
            assert_eq!(always_row(own, false), if own { "ON" } else { "OFF" });
        }
    }

    #[test]
    fn a_window_that_is_not_drawn_wins_no_time() {
        assert!((missed(20.0, 0.05) - 19.95).abs() < 1e-4);
        assert!((missed(1.0, 0.05) - 0.95).abs() < 1e-4, "once a second, as some desktops do");
        // a slow computer flies as it did
        for real in [0.004, 0.016, 0.05, 0.12, 0.2] {
            assert_eq!(missed(real, f32::min(real, 0.05)), 0.0);
        }
    }

    #[test]
    fn everything_on_the_screen_can_be_seen_and_hit() {
        for (sw, sh) in [(1280.0, 720.0), (1920.0, 1080.0), (800.0, 480.0), (640.0, 480.0)] {
            for (n, start) in [0, 3, 5].into_iter().flat_map(|n| [(n, false), (n, true)]) {
                let p = place(sw, sh, n, start);
                let rows = 3 + start as usize;
                assert_eq!(p.rows.iter().any(|r| r.1 == Hit::Start), start);
                let all: Vec<Rect> = p.rows.iter().map(|r| r.0).chain(p.votes.iter().copied()).collect();
                assert_eq!(all.len(), rows + n);
                for (i, r) in all.iter().enumerate() {
                    assert!(r.x >= 0.0 && r.right() <= sw && r.y >= p.top + 80.0 && r.bottom() + 17.0 <= sh, "{sw}x{sh}, {n}: {r:?}");
                    let hit = p.at(r.center());
                    assert_eq!(hit, Some(if i < rows { p.rows[i].1 } else { Hit::Vote(i - rows) }));
                    assert!(all[..i].iter().all(|o| !o.overlaps(r)));
                }
                assert_eq!(p.at(vec2(1.0, 1.0)), None);
            }
        }
    }
}
