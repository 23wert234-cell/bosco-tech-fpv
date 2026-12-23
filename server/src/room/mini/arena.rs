//! The games, their arenas and the places in them. All of them lie around the
//! origin on level ground at height 0, so that a server that knows no terrain
//! can judge what happens there. -Z is ahead of an aircraft with yaw 0.

pub const RIBBON: u8 = 0;
pub const BALL: u8 = 1;
pub const GOATS: u8 = 2;
pub const DRIFT: u8 = 3;
pub const BIKES: u8 = 4;
pub const GAMES: usize = 5;

pub const NAMES: [&str; GAMES] = ["RIBBON CUTTING", "DRONE BALL", "GOAT HERDING", "DRIFT CHASE", "DIRT BIKES"];
/// The map of each game.
pub const ARENAS: [&str; GAMES] = ["WindyMeadow", "TheCage", "GoatPasture", "DriftYard", "DirtPark"];
/// The ground is level this far from the middle, m
pub const LEVEL_R: f32 = 170.0;
/// Pilots should stay within this
pub const AREA_R: [f32; GAMES] = [130.0, 80.0, 105.0, 135.0, 135.0];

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

/// The start pad with the pilot beside it: x, z, yaw. Out of the way of the game.
pub fn pad(game: u8) -> (f32, f32, f32) {
    match game {
        RIBBON => (0.0, 0.0, 0.0),
        BALL => (44.0, 0.0, 1.571),
        GOATS => (0.0, 104.0, 0.0),
        _ => (0.0, 112.0, 0.0),
    }
}

/// Where a pilot starts: x, z, yaw. `k` spreads those of one side.
pub fn start(game: u8, side: u8, k: u32) -> (f32, f32, f32) {
    let row = |n: u32| ((k % n) as f32 - (n - 1) as f32 * 0.5, (k / n % 4) as f32);
    match game {
        RIBBON => {
            // the golden angle spreads any number
            let a = k as f32 * 2.399_963;
            let r = 70.0 + (k % 3) as f32 * 14.0;
            (a.sin() * r, a.cos() * r, a % std::f32::consts::TAU)
        }
        BALL => {
            let (x, back) = row(5);
            let (s, yaw) = if side == 0 { (1.0, 0.0) } else { (-1.0, std::f32::consts::PI) };
            (x * 8.0 * s, s * (24.0 + back * 6.0), yaw)
        }
        GOATS => {
            let a = pen_angle(side);
            let (x, back) = row(3);
            let r = 58.0 - back * 4.0;
            (a.sin() * r + a.cos() * x * 4.0, a.cos() * r - a.sin() * x * 4.0, a)
        }
        // the paddock at the edge of the course
        _ => {
            let (x, back) = row(8);
            (x * 5.0, 104.0 + back * 5.0, 0.0)
        }
    }
}

// ---- the pens of the goats ----

pub const PENS: u8 = 8;
/// their mouth and back wall from the middle, and half the width, m
pub const PEN: (f32, f32, f32) = (77.0, 88.0, 5.0);

/// Direction of a pen: (sin, cos) of it are x and z.
pub fn pen_angle(side: u8) -> f32 {
    (side % PENS) as f32 * std::f32::consts::FRAC_PI_4 + 0.3927
}

// ---- the pitch of the ball ----

/// half length (z), half width (x) and height of the cage
pub const PITCH: P3 = [30.0, 20.0, 50.0];
/// half width, height and depth of the goals
pub const GOAL: P3 = [8.0, 7.0, 6.0];

// ---- cameras ----

/// First class of the aeroplanes, and the camera tilts of quads and planes in
/// degrees; the game has a test that they are its own.
pub const FIRST_PLANE: u8 = 9;
pub const TILTS: [[f32; 6]; 2] = [[15.0, 20.0, 25.0, 30.0, 35.0, 45.0], PLANE_TILTS];
const PLANE_TILTS: [f32; 6] = [0.0, 3.0, 6.0, 9.0, 12.0, 18.0];

pub fn tilt(class: u8, i: u8) -> f32 {
    TILTS[(class >= FIRST_PLANE) as usize][(i as usize).min(5)]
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
