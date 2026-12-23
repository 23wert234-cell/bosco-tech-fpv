//! Custom games: a map of one's own and the rules to play on it.

pub const RACE: u8 = 0;
pub const FREESTYLE: u8 = 1;
pub const DOGFIGHT: u8 = 2;
pub const KAMIKAZE: u8 = 3;

/// A way to play a custom map. A new one is a row here and what `main` does
/// when a world of that kind begins; its number goes into files.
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
