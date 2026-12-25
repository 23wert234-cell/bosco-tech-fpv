//! Custom games: a map of one's own and the rules to play on it.

pub const RACE: u8 = 0;
pub const FREESTYLE: u8 = 1;

/// A way to play a custom map. A new one is a row here and what `main` does
/// when a world of that kind begins; its number goes into files.
#[allow(dead_code)] // (what only the modes with a room will ask for)
pub struct Mode {
    pub name: &'static str,
    pub about: &'static str,
    /// the game's own `race_mode`, and the kind of room if it needs one
    pub race: u8,
    pub room: Option<u8>,
    pub gates: bool,
    pub targets: bool,
    pub guns: bool,
    pub bots: bool,
}

pub const MODES: &[Mode] = &[
    Mode { name: "RACE", about: "THROUGH THE GATES AGAINST THE CLOCK AND YOUR GHOST", race: 0, room: None, gates: true, targets: false, guns: false, bots: false },
    Mode { name: "FREESTYLE", about: "FLY FREELY AND SCORE TRICKS", race: 1, room: None, gates: false, targets: false, guns: false, bots: false },
    Mode { name: "DOGFIGHT", about: "SHOOT DOWN THE BOTS", race: 1, room: Some(3), gates: false, targets: false, guns: true, bots: true },
    Mode { name: "KAMIKAZE", about: "HIT THE MOVING TARGETS", race: 1, room: Some(2), gates: false, targets: true, guns: false, bots: false },
];

/// The next mode a player can pick.
pub fn next(mode: u8, dir: i32) -> u8 {
    let n = MODES.len() as i32;
    (1..=n).map(|k| (mode as i32 + dir * k).rem_euclid(n) as u8).find(|m| MODES[*m as usize].room.is_none()).unwrap_or(RACE)
}

thread_local! {
    static LAP: std::cell::Cell<(usize, f32)> = const { std::cell::Cell::new((0, 0.0)) };
}

/// Gates of one lap, 0 on a course that is flown once, and the seconds a
/// clean run takes on a map of the editor.
pub fn set_lap(gates: usize, time: f32) {
    LAP.set((gates, time));
}

pub fn lap_time() -> f32 {
    LAP.get().1
}

/// Of a gate that comes again in every lap only one is there: the next one
/// to fly through, or the last.
pub fn is_there(i: usize, next: usize, all: usize) -> bool {
    let n = LAP.get().0;
    n == 0 || n >= all || i >= next && i < next + n || i < next && i + n >= all
}

#[cfg(test)]
#[test]
fn every_gate_is_there_once() {
    set_lap(5, 1.0);
    for next in 0..=15 {
        let mut seen: Vec<usize> = (0..15).filter(|&i| is_there(i, next, 15)).map(|i| i % 5).collect();
        seen.sort();
        assert_eq!(seen, [0, 1, 2, 3, 4], "{next}");
        assert!(next == 15 || is_there(next, next, 15));
    }
    set_lap(0, 0.0);
    assert!((0..15).all(|i| is_there(i, 7, 15)));
    for (m, d) in [(RACE, 1), (FREESTYLE, 1), (RACE, -1)] {
        assert!(MODES[next(m, d) as usize].room.is_none() && next(m, d) != m);
    }
}
