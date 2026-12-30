//! The games and where they are played. An `Arena` is an entry in a table:
//! the rules only know its own coordinates, with the middle at the origin,
//! the ground at height 0 and -Z ahead of an aircraft with yaw 0. All that is
//! told of a game (ball, goats, cuts, touches) is in them; only the poses of
//! aircraft are in those of the map.
#![allow(dead_code)] // the game needs more of it than the server
use super::film::{Course, Jump};
use super::State;
use std::sync::OnceLock;

pub const RIBBON: u8 = 0;
pub const BALL: u8 = 1;
pub const GOATS: u8 = 2;
pub const DRIFT: u8 = 3;
pub const BIKES: u8 = 4;
pub const GAMES: usize = 5;

pub const NAMES: [&str; GAMES] = ["RIBBON CUTTING", "DRONE BALL", "GOAT HERDING", "DRIFT CHASE", "DIRT BIKES"];
/// The land of an arena of its own is level this far from the middle, m
pub const LEVEL_R: f32 = 170.0;

pub struct Arena {
    /// what the server calls it in MAP; never the name of a map
    pub name: &'static str,
    pub game: u8,
    /// a map of data/worlds.json
    pub map: &'static str,
    /// it stands on that map as it is. Otherwise on level land of its own,
    /// which only has the sky, the soil and the plants of the map
    pub on_map: bool,
    /// lawn, stands, vans: not where the map has its own
    pub dress: bool,
    /// the middle on the map; y is the height of the ground, which has to be
    /// level where the ball rolls and the vehicles drive
    pub at: P3,
    /// yaw of its -Z
    pub heading: f32,
    /// pilots should stay within this
    pub r: f32,
    /// the start pad with the pilot beside it: x, z, yaw. Out of the way.
    pub pad: (f32, f32, f32),
    pub field: Field,
}

/// What a game needs of its arena.
pub enum Field {
    /// free air
    Air,
    Pitch(Pitch),
    Pens(Pens),
    Track(Track),
}

/// DRONE BALL. The goals are at both ends of Z.
#[derive(Clone, Copy, Debug)]
pub struct Pitch {
    /// half width, height and half length of the cage
    pub half: P3,
    /// half width, height and depth of the goals
    pub goal: P3,
}

/// GOAT HERDING: eight pens around a pasture.
#[derive(Clone, Copy, Debug)]
pub struct Pens {
    /// their mouth and back wall from the middle, and half the width, m
    pub near: f32,
    pub far: f32,
    pub half: f32,
}

/// DRIFT CHASE and DIRT BIKES: the lap, and who drives it.
pub struct Track {
    /// x, z of points on the way; a smooth closed curve goes through them
    pub line: &'static [(f32, f32)],
    /// half its width
    pub half: f32,
    pub jumps: &'static [Jump],
    /// ms each vehicle is behind the first, and m beside the middle
    pub field: &'static [(u32, f32)],
    /// middle of the first row of pilots: x, z, yaw
    pub grid: (f32, f32, f32),
    pub built: OnceLock<Course>,
}

/// a ramp of this height, with this much level ground on top
const fn jump(s: f32, h: f32, top: f32) -> Jump {
    Jump { s, up: 3.4 * h, top, down: 5.0 * h, h }
}

/// No maps to fly on, only the land around an arena: green around the cage,
/// sand, a dry works yard, a mild meadow, and a windy one between cliffs.
pub const BOWL: &str = "GreenBowl";
pub const DUNES: &str = "SandPlain";
pub const YARD: &str = "DryYard";
pub const LEA: &str = "MildLea";
pub const HEATH: &str = "CliffHeath";
pub const LANDS: [&str; 5] = [BOWL, DUNES, YARD, LEA, HEATH];

/// To add a place: one more entry. A game with several of them takes the
/// next one each time it is voted for.
pub static ARENAS: [Arena; 6] = [
    Arena {
        name: "WindyMeadow",
        game: RIBBON,
        map: HEATH,
        on_map: false,
        dress: true,
        at: [0.0; 3],
        heading: 0.0,
        r: 130.0,
        pad: (0.0, 0.0, 0.0),
        field: Field::Air,
    },
    Arena {
        name: "TheCage",
        game: BALL,
        map: BOWL,
        on_map: false,
        dress: true,
        at: [0.0; 3],
        heading: 0.0,
        r: 80.0,
        pad: (44.0, 0.0, 1.571),
        field: Field::Pitch(Pitch { half: [30.0, 20.0, 50.0], goal: [8.0, 7.0, 6.0] }),
    },
    // the football field of a real campus: `AREAS` in src/places/campus.rs
    Arena {
        name: "CampusTurf",
        game: BALL,
        map: "CollegeCampus",
        on_map: true,
        dress: false,
        at: [-41.0, 9.2, -83.7],
        heading: -0.4799,
        r: 75.0,
        pad: (31.0, 0.0, 1.571),
        field: Field::Pitch(Pitch { half: [24.0, 16.0, 45.0], goal: [7.0, 6.5, 5.0] }),
    },
    Arena {
        name: "GoatPasture",
        game: GOATS,
        map: LEA,
        on_map: false,
        dress: true,
        at: [0.0; 3],
        heading: 0.0,
        r: 105.0,
        pad: (0.0, 104.0, 0.0),
        field: Field::Pens(Pens { near: 77.0, far: 88.0, half: 5.0 }),
    },
    Arena {
        name: "DriftYard",
        game: DRIFT,
        map: YARD,
        on_map: false,
        dress: true,
        at: [0.0; 3],
        heading: 0.0,
        r: 135.0,
        pad: (0.0, 112.0, 0.0),
        field: Field::Track(Track {
            line: &[
                (-58.0, 74.0), (0.0, 82.0), (58.0, 74.0), (92.0, 40.0), (74.0, 4.0), (34.0, 14.0), (2.0, 34.0), (-26.0, 18.0),
                (-10.0, -12.0), (34.0, -24.0), (76.0, -40.0), (74.0, -80.0), (26.0, -92.0), (-30.0, -84.0), (-78.0, -50.0), (-92.0, 18.0),
            ],
            half: 6.5,
            jumps: &[],
            // two pairs, door to door
            field: &[(0, -1.2), (620, 1.3), (17_000, 1.0), (17_700, -1.4)],
            grid: (0.0, 104.0, 0.0),
            built: OnceLock::new(),
        }),
    },
    Arena {
        name: "DirtPark",
        game: BIKES,
        map: DUNES,
        on_map: false,
        dress: true,
        at: [0.0; 3],
        heading: 0.0,
        r: 135.0,
        pad: (0.0, 112.0, 0.0),
        field: Field::Track(Track {
            line: &[
                (-60.0, 82.0), (0.0, 84.0), (60.0, 82.0), (92.0, 62.0), (74.0, 42.0), (30.0, 40.0), (-20.0, 42.0), (-46.0, 24.0),
                (-20.0, 6.0), (30.0, 6.0), (78.0, 4.0), (96.0, -24.0), (72.0, -46.0), (20.0, -44.0), (-34.0, -48.0), (-74.0, -62.0),
                (-98.0, -20.0), (-94.0, 40.0),
            ],
            half: 4.5,
            jumps: &[
                jump(36.0, 2.2, 7.0), jump(82.0, 2.6, 8.0), jump(196.0, 2.4, 8.0), jump(258.0, 2.6, 8.0),
                jump(390.0, 2.4, 8.0), jump(528.0, 2.0, 6.0), jump(588.0, 2.6, 8.0), jump(730.0, 2.4, 8.0),
            ],
            field: &[(0, -1.6), (900, 1.4), (6_000, 0.2), (15_000, -1.0), (16_100, 1.6), (27_000, 0.0)],
            grid: (0.0, 104.0, 0.0),
            built: OnceLock::new(),
        }),
    },
];

/// The arena with this name.
pub fn named(name: &str) -> Option<&'static Arena> {
    ARENAS.iter().find(|a| a.name == name)
}

/// The `k`th place of a game, round and round.
pub fn of_game(game: u8, k: usize) -> &'static Arena {
    let n = ARENAS.iter().filter(|a| a.game == game).count().max(1);
    ARENAS.iter().filter(|a| a.game == game).nth(k % n).unwrap_or(&ARENAS[0])
}

/// `v` turned to the left by `a`, as yaw turns.
fn spin(v: P3, a: f32) -> P3 {
    let (s, c) = a.sin_cos();
    [v[0] * c + v[2] * s, v[1], v[2] * c - v[0] * s]
}

impl Arena {
    /// From the map's coordinates to its own, and back; the `dir`s for
    /// speeds and directions.
    pub fn local(&self, p: P3) -> P3 {
        self.local_dir(sub(p, self.at))
    }
    pub fn local_dir(&self, v: P3) -> P3 {
        if self.heading == 0.0 { v } else { spin(v, -self.heading) }
    }
    pub fn world(&self, p: P3) -> P3 {
        add(self.world_dir(p), self.at, 1.0)
    }
    pub fn world_dir(&self, v: P3) -> P3 {
        if self.heading == 0.0 { v } else { spin(v, self.heading) }
    }

    /// A pose of the map in its own coordinates.
    pub fn state(&self, s: State) -> State {
        if self.heading == 0.0 {
            return State { pos: self.local(s.pos), ..s };
        }
        // the turn about Y before the attitude
        let (y, w) = (-self.heading * 0.5).sin_cos();
        let q = s.rot;
        let rot = [w * q[0] + y * q[2], w * q[1] + y * q[3], w * q[2] - y * q[0], w * q[3] - y * q[1]];
        State { pos: self.local(s.pos), vel: self.local_dir(s.vel), rot, ..s }
    }

    pub fn pitch(&self) -> Option<&Pitch> {
        if let Field::Pitch(p) = &self.field { Some(p) } else { None }
    }
    pub fn pens(&self) -> Option<&Pens> {
        if let Field::Pens(p) = &self.field { Some(p) } else { None }
    }
    pub fn course(&'static self) -> Option<&'static Course> {
        if let Field::Track(t) = &self.field { Some(t.built.get_or_init(|| Course::new(t))) } else { None }
    }

    /// Where a pilot starts: x, z, yaw. `k` spreads those of one side.
    pub fn start(&self, side: u8, k: u32) -> (f32, f32, f32) {
        let row = |n: u32| ((k % n) as f32 - (n - 1) as f32 * 0.5, (k / n % 4) as f32);
        match &self.field {
            Field::Air => {
                // the golden angle spreads any number
                let a = k as f32 * 2.399_963;
                let r = self.r * (0.54 + (k % 3) as f32 * 0.108);
                (a.sin() * r, a.cos() * r, a % std::f32::consts::TAU)
            }
            Field::Pitch(p) => {
                let (x, back) = row(5);
                let (s, yaw) = if side == 0 { (1.0, 0.0) } else { (-1.0, std::f32::consts::PI) };
                (x * p.half[0] * 0.267 * s, s * p.half[2] * (0.48 + back * 0.12), yaw)
            }
            Field::Pens(p) => {
                let a = pen_angle(side);
                let (x, back) = row(3);
                let r = p.near * 0.753 - back * 4.0;
                (a.sin() * r + a.cos() * x * 4.0, a.cos() * r - a.sin() * x * 4.0, a)
            }
            Field::Track(t) => {
                let (x, back) = row(8);
                let (gx, gz, yaw) = t.grid;
                let v = spin([x * 5.0, 0.0, back * 5.0], yaw);
                (gx + v[0], gz + v[2], yaw)
            }
        }
    }
}

pub type P3 = [f32; 3];

pub fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn add(a: P3, b: P3, k: f32) -> P3 {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}
pub fn dot(a: P3, b: P3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn len(a: P3) -> f32 {
    dot(a, a).sqrt()
}
pub fn dist(a: P3, b: P3) -> f32 {
    len(sub(a, b))
}

// ---- the pens of the goats ----

pub const PENS: u8 = 8;

/// Direction of a pen: (sin, cos) of it are x and z.
pub fn pen_angle(side: u8) -> f32 {
    (side % PENS) as f32 * std::f32::consts::FRAC_PI_4 + 0.3927
}

// ---- cameras ----

/// First class of the aeroplanes, and the camera tilts of quads and planes in
/// degrees; the game has a test that they are its own.
pub const FIRST_PLANE: u8 = 9;
const LAST_PLANE: u8 = 13;
pub const TILTS: [[f32; 6]; 2] = [[15.0, 20.0, 25.0, 30.0, 35.0, 45.0], PLANE_TILTS];
const PLANE_TILTS: [f32; 6] = [0.0, 3.0, 6.0, 9.0, 12.0, 18.0];

pub fn tilt(class: u8, i: u8) -> f32 {
    TILTS[(FIRST_PLANE..=LAST_PLANE).contains(&class) as usize][(i as usize).min(5)]
}

/// `v` turned by a quaternion x y z w.
pub fn turn(q: [f32; 4], v: P3) -> P3 {
    let u = [q[0], q[1], q[2]];
    let c = cross(u, v);
    let c2 = cross(u, add(c, v, q[3]));
    add(v, c2, 2.0)
}
pub fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A pitch somewhere on a map, turned and higher up.
    pub static ELSEWHERE: Arena = Arena {
        name: "Elsewhere",
        game: BALL,
        map: "Paris",
        on_map: true,
        dress: false,
        at: [500.0, 37.5, -210.0],
        heading: 0.7,
        r: 60.0,
        pad: (30.0, 0.0, 1.571),
        field: Field::Pitch(Pitch { half: [22.0, 15.0, 40.0], goal: [7.0, 6.0, 5.0] }),
    };

    #[test]
    fn the_table_makes_sense() {
        for (i, a) in ARENAS.iter().enumerate() {
            assert!(ARENAS[..i].iter().all(|b| b.name != a.name) && a.name != a.map && a.name.is_ascii());
            let ok = match a.game {
                RIBBON => matches!(a.field, Field::Air),
                BALL => a.pitch().is_some(),
                GOATS => a.pens().is_some(),
                _ => a.course().is_some(),
            };
            assert!(ok, "{}", a.name);
            assert!(a.on_map || a.at == [0.0; 3] && a.heading == 0.0, "land of its own is around the origin");
        }
        assert!((0..GAMES as u8).all(|g| (0..9).all(|k| of_game(g, k).game == g)));
    }

    #[test]
    fn coordinates_turn_like_an_aircraft() {
        let a = &ELSEWHERE;
        let p = [3.0, 2.0, -17.0];
        let w = a.world(p);
        assert!(dist(a.local(w), p) < 1e-3 && (w[1] - 39.5).abs() < 1e-4);
        // -Z of the arena is ahead of an aircraft with its heading
        let q = [0.0, (a.heading * 0.5).sin(), 0.0, (a.heading * 0.5).cos()];
        assert!(dist(turn(q, [0.0, 0.0, -1.0]), a.world_dir([0.0, 0.0, -1.0])) < 1e-5);
        // what the nose points at is the same in both
        let q = [0.1826, 0.3651, 0.5477, 0.7303];
        let s = a.state(State { pos: w, rot: q, vel: [1.0, 2.0, 3.0], ..Default::default() });
        for v in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
            assert!(dist(turn(s.rot, v), a.local_dir(turn(q, v))) < 1e-3);
        }
        assert!(dist(s.pos, p) < 1e-3 && dist(a.world_dir(s.vel), [1.0, 2.0, 3.0]) < 1e-5);
    }
}
