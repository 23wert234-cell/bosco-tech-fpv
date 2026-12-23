//! DRIFT CHASE and DIRT BIKES: where the vehicles are at any moment, and what
//! a picture of them is worth. They drive the same laps over and over, so
//! their place follows from the clock alone: every game and the server have
//! it exactly, however slow the line is.
use super::arena::*;
use std::sync::OnceLock;

/// after so many laps everything repeats, tricks too
pub const PATTERN: u32 = 8;
const G: f32 = 9.81;

/// half the picture's width and height at a distance of 1: 90 degrees, 16:9
pub const FRAME: (f32, f32) = (1.0, 0.5625);
/// full marks from .. to, and nothing from there on, m
pub const NEAR: f32 = 2.0;
pub const GOOD: f32 = 13.0;
pub const FAR: f32 = 60.0;
/// points a second for a perfect picture
pub const RATE: f32 = 10.0;

/// A ramp up, a top and a ramp down.
#[derive(Clone, Copy, Debug)]
pub struct Jump {
    /// from the start line, m
    pub s: f32,
    pub up: f32,
    pub top: f32,
    pub down: f32,
    pub h: f32,
}

pub struct Course {
    /// every metre or so: x, z, heading (yaw), curvature (1/m, + is left)
    pub path: Vec<[f32; 4]>,
    /// distance between two of them
    pub ds: f32,
    /// half its width
    pub half: f32,
    pub jumps: Vec<Jump>,
    /// ms from the start line to each point, and one more for the whole lap
    at: Vec<f32>,
    speed: Vec<f32>,
    /// height of the wheels, and the jump they are in the air from
    lift: Vec<(f32, Option<u8>, f32)>,
    slide: Vec<f32>,
    pub lap: u32,
    /// ms each vehicle is behind the first, and m beside the middle
    pub field: &'static [(u32, f32)],
    bikes: bool,
}

/// A vehicle at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ride {
    /// on the ground under its middle
    pub pos: P3,
    /// where it goes and how far the nose is turned away from that
    pub yaw: f32,
    pub slide: f32,
    pub pitch: f32,
    pub lean: f32,
    pub speed: f32,
    /// a jump: how far through it (0..1), and how wild (-1..1)
    pub air: Option<(f32, f32)>,
    /// steering, 1/m
    pub bend: f32,
}

const DRIFT_LINE: [(f32, f32); 16] = [
    (-58.0, 74.0), (0.0, 82.0), (58.0, 74.0), (92.0, 40.0), (74.0, 4.0), (34.0, 14.0), (2.0, 34.0), (-26.0, 18.0),
    (-10.0, -12.0), (34.0, -24.0), (76.0, -40.0), (74.0, -80.0), (26.0, -92.0), (-30.0, -84.0), (-78.0, -50.0), (-92.0, 18.0),
];
const DIRT_LINE: [(f32, f32); 18] = [
    (-60.0, 82.0), (0.0, 84.0), (60.0, 82.0), (92.0, 62.0), (74.0, 42.0), (30.0, 40.0), (-20.0, 42.0), (-46.0, 24.0),
    (-20.0, 6.0), (30.0, 6.0), (78.0, 4.0), (96.0, -24.0), (72.0, -46.0), (20.0, -44.0), (-34.0, -48.0), (-74.0, -62.0),
    (-98.0, -20.0), (-94.0, 40.0),
];
/// two pairs, door to door
const DRIFTERS: [(u32, f32); 4] = [(0, -1.2), (620, 1.3), (17_000, 1.0), (17_700, -1.4)];
const RIDERS: [(u32, f32); 6] = [(0, -1.6), (900, 1.4), (6_000, 0.2), (15_000, -1.0), (16_100, 1.6), (27_000, 0.0)];

/// The course of a game that has one.
pub fn course(game: u8) -> Option<&'static Course> {
    static BOTH: [OnceLock<Course>; 2] = [const { OnceLock::new() }; 2];
    match game {
        DRIFT => Some(BOTH[0].get_or_init(|| Course::new(&DRIFT_LINE, 6.5, &[], &DRIFTERS))),
        BIKES => Some(BOTH[1].get_or_init(|| {
            let j = |s: f32, h: f32, top: f32| Jump { s, up: 3.4 * h, top, down: 5.0 * h, h };
            Course::new(&DIRT_LINE, 4.5, &[j(36.0, 2.2, 7.0), j(82.0, 2.6, 8.0), j(196.0, 2.4, 8.0), j(258.0, 2.6, 8.0), j(390.0, 2.4, 8.0), j(528.0, 2.0, 6.0), j(588.0, 2.6, 8.0), j(730.0, 2.4, 8.0)], &RIDERS)
        })),
        _ => None,
    }
}

fn hash(a: u32, b: u32, c: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9e37_79b9) ^ b.wrapping_mul(0x85eb_ca6b) ^ c.wrapping_mul(0xc2b2_ae35) ^ 0x27d4_eb2f;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 13;
    (h >> 8) as f32 / 16_777_216.0
}

impl Course {
    fn new(line: &[(f32, f32)], half: f32, jumps: &[Jump], field: &'static [(u32, f32)]) -> Course {
        let bikes = !jumps.is_empty();
        // a smooth closed curve through the points, then evenly spaced
        let n = line.len();
        let mut fine: Vec<(f32, f32)> = Vec::new();
        for i in 0..n {
            let p = |k: usize| line[(i + k + n - 1) % n];
            let (a, b, c, d) = (p(0), p(1), p(2), p(3));
            for k in 0..64 {
                let t = k as f32 / 64.0;
                let f = |a: f32, b: f32, c: f32, d: f32| {
                    0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t)
                };
                fine.push((f(a.0, b.0, c.0, d.0), f(a.1, b.1, c.1, d.1)));
            }
        }
        let gap = |a: (f32, f32), b: (f32, f32)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
        let whole: f32 = (0..fine.len()).map(|i| gap(fine[i], fine[(i + 1) % fine.len()])).sum();
        let m = whole.round() as usize;
        let ds = whole / m as f32;
        let mut pts = Vec::with_capacity(m);
        let (mut i, mut gone) = (0, 0.0);
        for k in 0..m {
            let want = k as f32 * ds;
            loop {
                let (a, b) = (fine[i % fine.len()], fine[(i + 1) % fine.len()]);
                let g = gap(a, b);
                if gone + g >= want {
                    let u = (want - gone) / g.max(1e-6);
                    pts.push((a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u));
                    break;
                }
                gone += g;
                i += 1;
            }
        }
        let wrap = |a: f32| (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let yaw: Vec<f32> = (0..m).map(|i| {
            let (a, b) = (pts[(i + m - 1) % m], pts[(i + 1) % m]);
            (a.0 - b.0).atan2(a.1 - b.1)
        }).collect();
        let bend: Vec<f32> = (0..m).map(|i| wrap(yaw[(i + 1) % m] - yaw[(i + m - 1) % m]) / (2.0 * ds)).collect();
        let smooth = |v: &[f32], r: usize| -> Vec<f32> {
            (0..m).map(|i| (0..=2 * r).map(|k| v[(i + m + k - r) % m]).sum::<f32>() / (2 * r + 1) as f32).collect()
        };
        let bend = smooth(&bend, 3);
        // as fast as the corners allow, braking and speeding up in time
        let (top, grip, push, brake) = if bikes { (13.5, 6.0, 4.0, 5.0) } else { (18.0, 8.0, 4.0, 6.0) };
        let mut speed: Vec<f32> = bend.iter().map(|k| (grip / k.abs().max(1e-3)).sqrt().min(top)).collect();
        for i in 0..2 * m {
            let (a, b) = (speed[i % m], speed[(i + 1) % m]);
            speed[(i + 1) % m] = b.min((a * a + 2.0 * push * ds).sqrt());
        }
        for i in (0..2 * m).rev() {
            let (a, b) = (speed[i % m], speed[(i + 1) % m]);
            speed[i % m] = a.min((b * b + 2.0 * brake * ds).sqrt());
        }
        let mut at = vec![0.0];
        for i in 0..m {
            at.push(at[i] + ds / (0.5 * (speed[i] + speed[(i + 1) % m])) * 1000.0);
        }
        let lap = at[m].round() as u32;
        let stretch = lap as f32 / at[m];
        at.iter_mut().for_each(|t| *t *= stretch);
        let path = (0..m).map(|i| [pts[i].0, pts[i].1, yaw[i], bend[i]]).collect();
        // a drifting car hangs out long before the corner and after it
        let slide = if bikes { vec![0.0; m] } else { smooth(&bend, 9).iter().map(|k| (k * 17.0).clamp(-0.8, 0.8)).collect() };
        let mut c = Course { path, ds, half, jumps: jumps.to_vec(), at, speed, lift: Vec::new(), slide, lap, field, bikes };
        c.fly();
        c
    }

    pub fn len(&self) -> f32 {
        self.path.len() as f32 * self.ds
    }

    /// Height of the track at a distance from the start line.
    pub fn ground(&self, s: f32) -> f32 {
        let s = s.rem_euclid(self.len());
        self.jumps.iter().map(|j| {
            let x = s - j.s;
            if x <= 0.0 || x >= j.up + j.top + j.down {
                0.0
            } else if x < j.up {
                // steeper and steeper up to the lip
                j.h * (x / j.up).powf(1.5)
            } else if x < j.up + j.top {
                j.h
            } else {
                let u = (x - j.up - j.top) / j.down;
                j.h * (1.0 - u * u * (3.0 - 2.0 * u))
            }
        }).fold(0.0, f32::max)
    }

    /// Works out the flights over the jumps.
    fn fly(&mut self) {
        let m = self.path.len();
        self.lift = (0..m).map(|i| (self.ground(i as f32 * self.ds), None, 0.0)).collect();
        for (k, j) in self.jumps.clone().iter().enumerate() {
            let i0 = ((j.s + j.up) / self.ds).floor() as usize;
            let v = self.speed[i0 % m];
            let mut y = self.ground(i0 as f32 * self.ds);
            let mut vy = v * (1.5 * j.h / j.up) * 0.86;
            let mut arc = vec![(i0, y)];
            for i in i0 + 1..i0 + 60 {
                let dt = self.ds / self.speed[i % m];
                vy -= G * dt;
                y += vy * dt;
                if y <= self.ground(i as f32 * self.ds) {
                    break;
                }
                arc.push((i, y));
            }
            let n = arc.len() as f32;
            for (a, (i, y)) in arc.into_iter().enumerate() {
                self.lift[i % m] = (y, Some(k as u8), a as f32 / n);
            }
        }
    }

    /// Vehicle `k`, `ms` after the course began. Any time will do, but it
    /// should be less than some hours for a smooth picture.
    pub fn ride(&self, k: usize, ms: i32) -> Ride {
        let (behind, side) = self.field[k % self.field.len()];
        let whole = (self.lap * PATTERN) as i64;
        let t = (ms as i64 - behind as i64).rem_euclid(whole) as u32;
        let (lap, t) = (t / self.lap, (t % self.lap) as f32);
        let m = self.path.len();
        let i = self.at.partition_point(|a| *a <= t).clamp(1, m) - 1;
        let u = ((t - self.at[i]) / (self.at[i + 1] - self.at[i])).clamp(0.0, 1.0);
        let j = (i + 1) % m;
        let (a, b) = (self.path[i], self.path[j]);
        let mix = |a: f32, b: f32| a + (b - a) * u;
        let turn = (b[2] - a[2] + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let yaw = a[2] + turn * u;
        let bend = mix(a[3], b[3]);
        let (la, lb) = (self.lift[i], self.lift[j]);
        let y = mix(la.0, lb.0);
        // to the right of where it goes
        let (rx, rz) = (yaw.cos(), -yaw.sin());
        let speed = mix(self.speed[i], self.speed[j]);
        let air = la.1.map(|n| {
            let u = if lb.1 == la.1 { mix(la.2, lb.2) } else { la.2 + (1.0 - la.2) * u };
            let h = hash(k as u32, n as u32, lap) * 2.0 - 1.0;
            // half of them are just jumps
            (u, if h.abs() < 0.45 { 0.0 } else { h.signum() * (0.55 + 0.45 * (h.abs() - 0.45) / 0.55) })
        });
        let slope = (lb.0 - la.0) / self.ds;
        Ride {
            pos: [mix(a[0], b[0]) + rx * side, y, mix(a[1], b[1]) + rz * side],
            yaw,
            slide: mix(self.slide[i], self.slide[j]),
            pitch: slope.atan(),
            lean: if self.bikes { (speed * speed * bend / G).atan() } else { 0.0 },
            speed,
            air,
            bend,
        }
    }

    /// The nearest point of the track: distance from the start line, and to
    /// the side.
    pub fn nearest(&self, x: f32, z: f32) -> (f32, f32) {
        let d = |p: &[f32; 4]| (p[0] - x).powi(2) + (p[1] - z).powi(2);
        let i = (0..self.path.len()).min_by(|&a, &b| d(&self.path[a]).total_cmp(&d(&self.path[b]))).unwrap_or(0);
        let p = self.path[i];
        let (dx, dz) = (x - p[0], z - p[1]);
        let ahead = -dx * p[2].sin() - dz * p[2].cos();
        (i as f32 * self.ds + ahead, dx * p[2].cos() - dz * p[2].sin())
    }

    /// ms after which everything is as it was
    pub fn whole(&self) -> u32 {
        self.lap * PATTERN
    }
}

/// What a camera has of a vehicle: right and up of the middle (1 is the edge
/// of the picture) and the distance. None behind it.
pub fn seen(cam: P3, rot: [f32; 4], tilt_deg: f32, at: P3) -> Option<(f32, f32, f32)> {
    let d = sub(at, cam);
    let q = [-rot[0], -rot[1], -rot[2], rot[3]];
    let v = turn(q, d);
    // the camera looks up from the nose
    let (s, c) = tilt_deg.to_radians().sin_cos();
    let (y, z) = (v[1] * c + v[2] * s, v[2] * c - v[1] * s);
    (z < -0.5).then(|| (v[0] / -z / FRAME.0, y / -z / FRAME.1, len(d)))
}

/// 0..1 for a picture with the vehicle there.
pub fn quality((x, y, d): (f32, f32, f32)) -> f32 {
    let off = x.abs().max(y.abs());
    if off > 1.0 || d > FAR || d < 0.8 {
        return 0.0;
    }
    let mid = 1.0 - 0.75 * ((off - 0.45) / 0.55).clamp(0.0, 1.0);
    let near = if d < NEAR { (d - 0.8) / (NEAR - 0.8) } else if d < GOOD { 1.0 } else { (GOOD / d).powf(1.4) * ((FAR - d) / 10.0).min(1.0) };
    mid * near
}

/// What the vehicle does while it is filmed: times as many points.
pub fn action(game: u8, r: &Ride) -> f32 {
    match (game, r.air) {
        (BIKES, Some((_, w))) if w != 0.0 => 4.0,
        (BIKES, Some(_)) => 2.5,
        (DRIFT, _) if r.slide.abs() > 0.35 => 1.5,
        _ => 1.0,
    }
}

/// Middle of the picture for a vehicle.
pub fn middle(r: &Ride) -> P3 {
    [r.pos[0], r.pos[1] + 0.7, r.pos[2]]
}

/// Points a second of a picture, before how smooth it is, and the vehicle
/// that gives the most. A second one in it adds half of its own.
pub fn picture(game: u8, c: &Course, cam: P3, rot: [f32; 4], tilt_deg: f32, ms: i32) -> Option<(usize, f32, f32)> {
    let mut best: Option<(usize, f32, f32)> = None;
    let (mut first, mut second) = (0.0f32, 0.0f32);
    for k in 0..c.field.len() {
        let r = c.ride(k, ms);
        let q = seen(cam, rot, tilt_deg, middle(&r)).map_or(0.0, quality);
        if q <= 0.0 {
            continue;
        }
        let v = q * action(game, &r);
        if v > first {
            (second, first) = (first, v);
            best = Some((k, q, v));
        } else {
            second = second.max(v);
        }
    }
    best.map(|(k, q, v)| (k, q, (v + 0.5 * second) * RATE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn courses_are_closed_smooth_and_do_not_cross() {
        for game in [DRIFT, BIKES] {
            let c = course(game).unwrap();
            let m = c.path.len();
            let gap = |i: usize, j: usize| dist([c.path[i][0], 0.0, c.path[i][1]], [c.path[j][0], 0.0, c.path[j][1]]);
            for i in 0..m {
                assert!((0.5..1.5).contains(&gap(i, (i + 1) % m)), "{game} {i}");
                assert!(1.0 / c.path[i][3].abs().max(1e-6) > c.half + 1.0, "{game}: too tight at {i}: {:?}", c.path[i]);
                assert!(c.path[i][0].hypot(c.path[i][1]) < 116.0, "{:?}", c.path[i]);
                for j in i + 40..m.min(i + m - 40) {
                    assert!(gap(i, j) > 2.0 * c.half + 3.0, "{game}: {:?} meets {:?}: {}", c.path[i], c.path[j], gap(i, j));
                }
            }
            println!("{game}: {} m, lap {} ms", c.len(), c.lap);
            // jumps begin and end on the straights
            for j in &c.jumps {
                for x in 0..(j.up + j.top + j.down) as usize + 8 {
                    let k = c.path[(((j.s + x as f32) / c.ds) as usize) % m][3];
                    assert!(k.abs() < 0.035, "jump at {} in a bend, {x}: {k}", j.s);
                }
            }
            // nobody starts on the track
            for k in 0..32 {
                let (x, z, _) = start(game, 0, k);
                assert!(c.nearest(x, z).1.abs() > c.half + 4.0, "{k}");
            }
        }
    }

    #[test]
    fn rides_are_smooth_and_repeat() {
        for game in [DRIFT, BIKES] {
            let c = course(game).unwrap();
            for k in 0..c.field.len() {
                let mut last = c.ride(k, 0);
                let mut flown = 0;
                for ms in (10..(c.lap * 2) as i32).step_by(10) {
                    let r = c.ride(k, ms);
                    let v = dist(r.pos, last.pos) / 0.01;
                    assert!(v < 24.0, "{game} {k} at {ms}: {v} m/s, {r:?}");
                    assert!(r.pos[1] >= -0.01 && r.pos[1] < 7.0);
                    flown += (last.air.is_none() && r.air.is_some()) as usize;
                    last = r;
                }
                assert_eq!(flown, 2 * c.jumps.len());
                assert_eq!(c.ride(k, 1234), c.ride(k, 1234 + c.whole() as i32));
            }
        }
        let c = course(BIKES).unwrap();
        let wild = (0..c.whole() as i32).step_by(50).filter(|&t| c.ride(0, t).air.is_some_and(|a| a.1 != 0.0)).count();
        assert!(wild > 20);
    }

    #[test]
    fn a_picture_is_worth_what_it_shows() {
        let level = [0.0, 0.0, 0.0, 1.0];
        let q = |at: P3| seen([0.0; 3], level, 0.0, at).map_or(0.0, quality);
        assert_eq!(q([0.0, 0.0, -8.0]), 1.0);
        assert_eq!(q([0.0, 0.0, 8.0]), 0.0);
        assert!(q([0.0, 0.0, -30.0]) < 0.4 && q([0.0, 0.0, -30.0]) > 0.1);
        assert!(q([6.0, 0.0, -8.0]) < 0.8 && q([9.0, 0.0, -8.0]) == 0.0);
        assert_eq!(q([0.0, 5.0, -8.0]), 0.0);
        // the camera looks up: something ahead is low in the picture
        let (_, y, _) = seen([0.0; 3], level, 25.0, [0.0, 0.0, -8.0]).unwrap();
        assert!((y + 25f32.to_radians().tan() / FRAME.1).abs() < 1e-4);
        // a quarter turn to the left looks along -X
        let left = [0.0, std::f32::consts::FRAC_1_SQRT_2, 0.0, std::f32::consts::FRAC_1_SQRT_2];
        assert!(seen([0.0; 3], left, 0.0, [-8.0, 0.0, 0.0]).unwrap().0.abs() < 1e-4);
    }
}
