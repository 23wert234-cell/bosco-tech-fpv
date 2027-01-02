//! What an aircraft can do at most, for the server. Not a flight model: only
//! limits no honest game gets near, whatever the line in between does to its
//! messages. See "Checks" in docs/PROTOCOL.md.
//!
//! The game includes this file as well and tests the limits with its own
//! flight model, but it checks nobody.
use super::proto::{State, F_CRASHED, F_ON_PAD};
use super::solid::{dist, dot, Solid, V3};
use std::collections::VecDeque;

/// Nothing counts for so long after an impossible movement ...
const HOLD_MS: u32 = 2_000;
/// ... or until it could have flown there, but no longer than this
const HOLD_MAX_MS: u32 = 10_000;
/// a clock may be off by this and change its mind, s
const SKEW: f32 = 0.12;
/// one message may have hurried by this, and all in a row, s
const LATE: f32 = 1.5;
const LATE_MAX: f32 = 12.0;
/// metres nobody accounts for (the game pushes aircraft out of walls by
/// several at once), and how fast they are forgotten, m/s
const SLACK: f32 = 12.0;
const FORGET: f32 = 6.0;
/// wrecks are pushed up whole cliffs
const WRECK: f32 = 50.0;
/// blocks lift who is stuck in them so far, m
const LIFT: f32 = 40.0;
/// m/s gained at once: a collision, a catapult
const KICK: f32 = 12.0;
/// a silence of this length may hide a crash and a respawn, s
const SILENCE: f32 = 1.2;
/// the lowest end of the sky, m
const SKY: f32 = 145.0;
/// starting places are this close to the pad, m
const START_R: f32 = 160.0;

/// Top speed in m/s and acceleration in m/s² of each class in DRONE_SPECS.
/// Margins: see the test in src/solid_maps.rs.
pub const LIMITS: [(f32, f32); 24] = [
    (75.0, 90.0),
    (80.0, 90.0),
    (95.0, 110.0),
    (95.0, 110.0),
    (110.0, 125.0),
    (125.0, 130.0),
    (110.0, 100.0),
    (115.0, 100.0),
    (130.0, 100.0),
    (110.0, 100.0),
    (110.0, 100.0),
    (110.0, 100.0),
    (110.0, 100.0),
    (110.0, 100.0),
    (85.0, 95.0),
    (95.0, 110.0),
    (120.0, 130.0),
    (115.0, 115.0),
    (115.0, 100.0),
    (130.0, 100.0),
    (95.0, 115.0),
    (95.0, 110.0),
    (95.0, 110.0),
    (100.0, 115.0),
];
/// a class of a later game
const ANY: (f32, f32) = (130.0, 130.0);

pub fn limits(class: u8) -> (f32, f32) {
    LIMITS.get(class as usize).copied().unwrap_or(ANY)
}

/// Classes from here on are unknown to games and servers before them, which
/// would take them for a plane. They travel as a quad all of them know, the
/// nearest in size and speed; which one it really is stands above the colour of
/// the LEDs, where an older game reads OFF. See "Encoding" in docs/PROTOCOL.md.
pub const FIRST_NEW: u8 = 14;
pub const STANDS_FOR: [u8; 10] = [1, 3, 5, 5, 7, 8, 4, 4, 5, 5];
const LED: usize = 6;

/// The craft of a message, from one with the class in it.
pub fn craft_out(mut c: [u8; 11]) -> [u8; 11] {
    if let Some(&old) = c[0].checked_sub(FIRST_NEW).and_then(|k| STANDS_FOR.get(k as usize)) {
        c[LED] = (c[0] - FIRST_NEW + 1) << 4 | c[LED] & 15;
        c[0] = old;
    }
    c
}

/// And back. What is made up, or of a later game, stays the quad it travels as.
pub fn craft_in(mut c: [u8; 11]) -> [u8; 11] {
    let k = (c[LED] >> 4).wrapping_sub(1);
    if STANDS_FOR.get(k as usize) == Some(&c[0]) {
        (c[0], c[LED]) = (FIRST_NEW + k, c[LED] & 15);
    }
    c
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    Speed,
    Jump,
    Wall,
    // of shots
    Blocked,
    Inside,
    Aim,
    /// only noted
    Rock,
}
pub const FAULTS: [&str; 7] = ["too fast", "jumped", "through a wall", "shot through a wall", "shot from inside a wall", "shot sideways", "was in a rock"];

/// What the server remembers of a pilot's movement.
#[derive(Default)]
pub struct Motion {
    /// the last pose, and when it came
    last: Option<(State, u32)>,
    /// time the messages were late by, which may come back when they hurry, s
    late: f32,
    /// the last poses with the times its game gave them, also those that came
    /// too late for anything else
    pub poses: VecDeque<State>,
    /// way it made beyond its speed, m
    debt: f32,
    /// top speed, which falls slowly after a change of the aircraft
    top: f32,
    /// round of the last start, and where that was
    round: u8,
    start: V3,
    crashed: Option<u32>,
    /// metres it was lifted of late
    lifted: f32,
    held: Option<(u32, u32)>,
    /// shots in a row that went somewhere else than it looked
    pub aside: u8,
    pub counts: [u32; FAULTS.len()],
}

/// The surroundings of a pose.
pub struct Around<'a> {
    pub class: u8,
    pub round: u8,
    /// it began only just now
    pub is_new: bool,
    /// None: unknown, or not to be looked at
    pub solid: Option<&'a Solid>,
    /// places where something was blown up
    pub holes: &'a dyn Fn(V3) -> bool,
    /// starting places are known
    pub starts: bool,
    /// ... and these instead of the pad
    pub homes: &'a [V3],
}

fn is_start(p: V3, a: &Around) -> bool {
    if !a.homes.is_empty() {
        return a.homes.iter().any(|h| dist(*h, p) < 12.0);
    }
    a.solid.is_none_or(|m| (p[0] - m.pad[0]).hypot(p[2] - m.pad[2]) < START_R)
}

fn ms(a: u32, b: u32) -> f32 {
    a.wrapping_sub(b) as i32 as f32 / 1000.0
}

impl Motion {
    /// A new map.
    pub fn forget(&mut self) {
        *self = Motion { counts: self.counts, held: self.held, ..Motion::default() };
    }

    /// Nothing it does counts now.
    pub fn is_held(&self, now: u32) -> bool {
        self.held.is_some_and(|(at, ms)| now.wrapping_sub(at) < ms)
    }

    fn hold(&mut self, now: u32, metres: f32, top: f32) {
        let ms = ((metres / top * 1000.0) as u32).clamp(HOLD_MS, HOLD_MAX_MS);
        // one that is longer goes on
        if !self.held.is_some_and(|(at, was)| was.saturating_sub(now.wrapping_sub(at)) > ms) {
            self.held = Some((now, ms));
        }
    }

    pub fn note(&mut self, s: State) {
        if self.poses.len() >= 16 {
            self.poses.pop_front();
        }
        self.poses.push_back(s);
    }

    /// It was blown up or shot down: the next jump is a respawn.
    pub fn down(&mut self, now: u32) {
        self.crashed = Some(now);
    }

    /// After a crash, for a new round, or when nothing was heard of it.
    fn may_start(&self, l: &State, dt: f32, now: u32, a: &Around) -> bool {
        self.crashed.is_some_and(|c| ms(now, c) < 20.0) || l.flags & F_ON_PAD != 0 && dist(l.pos, self.start) < SLACK || self.round != a.round && a.is_new || dt > SILENCE
    }

    /// Kamikaze: can it have blown itself up there?
    pub fn can_blast(&self, pos: V3, now: u32, a: &Around) -> bool {
        let Some((l, at)) = self.last else { return true };
        let gap = ms(now, at).max(0.0);
        dist(l.pos, pos) < SLACK + self.top * (gap + 0.15) || self.may_start(&l, gap, now, a) && is_start(pos, a)
    }

    /// The next pose, with the time its game gave it.
    pub fn step(&mut self, s: &State, now: u32, a: &Around) -> Option<Fault> {
        let is_down = s.flags & F_CRASHED != 0;
        if is_down {
            self.crashed = Some(now);
        }
        let (class_top, acc) = limits(a.class);
        let Some((l, at)) = self.last.replace((*s, now)) else {
            // who comes back after a lost connection may be anywhere
            (self.top, self.round, self.late, self.start) = (class_top, a.round, LATE, s.pos);
            return None;
        };
        // Poses can be late, all at once, or by a clock that was just set. The
        // longer of the two times is right or in the pilot's favour.
        // But all in all a game has no more time than the server.
        let came = ms(now, at).clamp(0.0, 60.0);
        let more = if ms(now, s.t) > -0.1 { ms(s.t, l.t).max(0.0) - came } else { 0.0 };
        let dt = came + more.clamp(0.0, self.late.min(LATE));
        self.late = (self.late - more).clamp(0.0, LATE_MAX);
        self.top = class_top.max(self.top - 10.0 * dt);
        self.debt = (self.debt - FORGET * dt).max(0.0);
        // the sky ends 220 m above the ground, and pushes down where that falls
        let drop = if l.pos[1] > SKY { (l.pos[1] - s.pos[1]).max(0.0) } else { 0.0 };
        let far = dist(s.pos, [l.pos[0], l.pos[1] - drop, l.pos[2]]);
        // who is stuck in blocks is lifted out, 8 m at once, and again in a
        // tall building
        self.lifted = (self.lifted - FORGET * dt).max(0.0);
        let still = |v: V3| dot(v, v) < 1.0;
        let up = s.pos[1] - l.pos[1];
        if far > 1.0 && (0.0..8.5).contains(&up) && far - up < 0.5 && still(s.vel) && self.lifted < LIFT {
            self.lifted += up;
            return None;
        }
        // to the pad, however near
        let back = s.flags & F_ON_PAD != 0 && l.flags & F_ON_PAD == 0;
        if (s.jump != l.jump || back) && !(is_down && far < WRECK) {
            let may = self.may_start(&l, dt, now, a) && is_start(s.pos, a);
            if may {
                self.start = s.pos;
            }
            if a.starts && !may && back && far > 2.0 && is_start(s.pos, a) {
                // started again from the menu, or with another aircraft: fine,
                // but no way to get behind somebody
                (self.start, self.debt) = (s.pos, 0.0);
                self.hold(now, 0.0, class_top);
                return None;
            }
            if far > SLACK && a.starts && !may {
                self.hold(now, far, class_top);
                return Some(Fault::Jump);
            }
            if far > SLACK || may && a.starts {
                // a crash is good for one start, and so is a new round
                if self.crashed.take().is_none() && l.flags & F_ON_PAD == 0 {
                    self.round = a.round;
                }
                self.debt = 0.0;
                return None;
            }
        }
        let (v0, v1) = (dot(l.vel, l.vel).sqrt(), dot(s.vel, s.vel).sqrt());
        let gain = acc * (dt + SKEW);
        if !is_down && (v1 > self.top || v1 > v0 + gain + KICK) {
            self.hold(now, 0.0, class_top);
            return Some(Fault::Speed);
        }
        // as fast as it was at either end, and faster in between
        let v = (v0.max(v1) + gain * 0.5).min(self.top);
        let over = far - v * dt;
        if over > 0.0 {
            // a clock that was off explains some of it every time, not all the time
            self.debt += over;
            let slack = if is_down { WRECK } else { SLACK };
            if self.debt > slack + v * SKEW {
                self.debt = 0.0;
                self.hold(now, far, class_top);
                return Some(if far > 50.0 { Fault::Jump } else { Fault::Speed });
            }
        }
        let m = a.solid?;
        if is_down || l.flags & F_CRASHED != 0 {
            return None;
        }
        // how far aside a way of this length can lead between the two places
        let long = v * (dt + 0.02);
        let wide = 0.6 + 0.5 * (long * long - far * far).max(0.0).sqrt();
        let wall = m.is_inside(s.pos) || (far > 0.05 && m.is_through(l.pos, s.pos, wide));
        if wall && !(a.holes)(s.pos) && !(a.holes)(l.pos) {
            if m.has_seams() {
                return Some(Fault::Rock);
            }
            self.hold(now, 0.0, class_top);
            return Some(Fault::Wall);
        }
        None
    }
}

/// `v` turned by the quaternion.
fn turn(q: [f32; 4], v: V3) -> V3 {
    let cross = |a: V3, b: V3| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let u = [q[0], q[1], q[2]];
    let c = cross(u, v);
    let d = cross(u, [c[0] + q[3] * v[0], c[1] + q[3] * v[1], c[2] + q[3] * v[2]]);
    [v[0] + 2.0 * d[0], v[1] + 2.0 * d[1], v[2] + 2.0 * d[2]]
}

/// tan of the angle from the nose to the middle of all camera tilts: 0 to 45°
/// for quads, 0 to 18° for planes. The option can be changed at any time.
const TILT: f32 = 0.4;
/// degrees any aim may be off: half the range of tilts, spread, and some
const AIM: f32 = 50.0;
/// degrees a second an aircraft may turn at once, unseen
const TURN: f32 = 800.0;

/// Can these guns shoot that way? `poses`: the last ones as they came, all
/// times as the game gave them.
pub fn can_aim(poses: &VecDeque<State>, t: u32, dir: V3) -> bool {
    let len = dot(dir, dir).sqrt();
    if !(len > 0.5) || poses.is_empty() {
        return true;
    }
    // A shot comes right after the pose before it. Only if poses got lost or
    // the clock was set another one is nearer.
    let near = (0..poses.len()).min_by_key(|&i| (t.wrapping_sub(poses[i].t) as i32).unsigned_abs()).unwrap_or(0);
    [poses.len() - 1, near].iter().any(|&i| {
        let s = &poses[i];
        // as fast as it turned before that, and faster: a blow can make it spin
        let rate = (i.saturating_sub(4)..i).map(|k| turned(&poses[k], &poses[k + 1]) / ms(poses[k + 1].t, poses[k].t).max(0.01)).fold(0.0, f32::max);
        let look = turn(s.rot, [0.0, TILT, -1.0]);
        let c = dot(look, dir) / (len * dot(look, look).sqrt());
        c.clamp(-1.0, 1.0).acos().to_degrees() < AIM + (TURN + 1.5 * rate) * ms(t, s.t).abs().min(0.15)
    })
}

/// degrees
fn turned(a: &State, b: &State) -> f32 {
    2.0 * (0..4).map(|i| a.rot[i] * b.rot[i]).sum::<f32>().abs().min(1.0).acos().to_degrees()
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::proto::F_ARMED;

    #[test]
    fn new_sizes_travel_as_quads_that_everybody_knows() {
        for class in 0..LIMITS.len() as u8 {
            for led in 0..6 {
                let mut c = [1; 11];
                (c[0], c[LED]) = (class, led);
                let w = craft_out(c);
                assert_eq!(craft_in(w), c);
                assert!(w[0] < FIRST_NEW, "an old game knows it");
                assert_eq!(w == c, class < FIRST_NEW, "the old ones as ever");
                if class >= FIRST_NEW {
                    // never a plane, and the LEDs off there
                    assert!(w[0] < 9 && w[LED] >= 5);
                }
            }
        }
        // made up, or of a game after this one
        for c in [[255; 11], [9, 0, 0, 0, 0, 0, 0x10, 0, 0, 0, 0], [1, 0, 0, 0, 0, 0, 0x7f, 0, 0, 0, 0], [5, 0, 0, 0, 0, 0, 0x10, 0, 0, 0, 0]] {
            assert_eq!(craft_in(c), c);
        }
    }

    fn at(t: u32, pos: V3, vel: V3) -> State {
        State { t, epoch: 1, flags: F_ARMED, pos, vel, rot: [0.0, 0.0, 0.0, 1.0], ..Default::default() }
    }

    fn go(m: &mut Motion, s: State) -> Option<Fault> {
        go_at(m, s, s.t)
    }

    fn go_at(m: &mut Motion, s: State, now: u32) -> Option<Fault> {
        m.step(&s, now, &Around { class: 5, round: 1, is_new: true, solid: None, holes: &|_| false, starts: true, homes: &[] })
    }

    #[test]
    fn plain_flight_passes_and_hurry_does_not() {
        let mut m = Motion::default();
        for i in 0..300u32 {
            assert_eq!(go(&mut m, at(i * 33, [i as f32 * 1.32, 5.0, 0.0], [40.0, 0.0, 0.0])), None, "{i}");
        }
        // twice as fast as it says
        let mut m = Motion::default();
        let n = (0..300u32).filter(|i| go(&mut m, at(i * 33, [*i as f32 * 2.64, 5.0, 0.0], [40.0, 0.0, 0.0])).is_some()).count();
        assert!(n >= 10, "{n}");
        assert!(m.is_held(300 * 33));
        // it says it is a rocket
        let mut m = Motion::default();
        assert_eq!(go(&mut m, at(0, [0.0; 3], [100.0, 0.0, 0.0])), None);
        assert_eq!(go(&mut m, at(33, [6.0, 0.0, 0.0], [180.0, 0.0, 0.0])), Some(Fault::Speed));
        // from standing to 60 m/s at once
        let mut m = Motion::default();
        assert_eq!(go(&mut m, at(0, [0.0; 3], [0.0; 3])), None);
        assert_eq!(go(&mut m, at(33, [2.0, 0.0, 0.0], [60.0, 0.0, 0.0])), Some(Fault::Speed));
        // it says a second went by each time
        let mut m = Motion::default();
        let n = (0..300u32).filter(|i| go_at(&mut m, at(if i % 2 == 0 { 9_000 } else { 10_000 } + i * 33, [*i as f32 * 20.0, 5.0, 0.0], [40.0, 0.0, 0.0]), 10_000 + i * 33).is_some()).count();
        assert!(n >= 10, "{n}");
        // creeping three metres a pose without a word
        let mut m = Motion::default();
        assert!((0..30u32).any(|i| go(&mut m, at(i * 33, [i as f32 * 3.0, 0.0, 0.0], [0.0; 3])).is_some()));
    }

    #[test]
    fn a_jump_needs_a_reason() {
        let there = |t: u32, x: f32, jump: u8, flags: u8| State { jump, flags, ..at(t, [x, 0.0, 0.0], [0.0; 3]) };
        let mut m = Motion::default();
        go(&mut m, there(0, 0.0, 0, 0));
        // the first one of a round is a new start, the next one isn't
        m.round = 0;
        assert_eq!(go(&mut m, there(33, 90.0, 1, 0)), None);
        assert_eq!(go(&mut m, there(66, 20.0, 2, 0)), Some(Fault::Jump));
        assert!(m.is_held(1_900) && !m.is_held(2_200));
        // far away takes longer to get to
        assert_eq!(go(&mut m, there(3_000, 20.0, 2, 0)), None);
        assert_eq!(go(&mut m, there(3_033, 520.0, 2, 0)), Some(Fault::Jump));
        assert!(m.is_held(6_500) && !m.is_held(13_100));
        // back to the pad by the menu
        let mut k = Motion::default();
        k.round = 1;
        go(&mut k, there(0, 60.0, 0, 0));
        assert_eq!((go(&mut k, there(33, 0.0, 1, F_ON_PAD)), k.is_held(1_000), k.is_held(2_100)), (None, true, false));
        // after a crash
        for (t, x, jump, flags, want) in [(20_000, 520.0, 2, F_CRASHED), (21_500, 40.0, 3, 0), (21_533, 90.0, 4, 0)].into_iter().zip([None, None, Some(Fault::Jump)]).map(|((t, x, j, f), w)| (t, x, j, f, w)) {
            assert_eq!(go(&mut m, there(t, x, jump, flags)), want, "{t}");
        }
    }

    #[test]
    fn a_line_may_stop_and_deliver_all_at_once() {
        let mut m = Motion::default();
        let fly = |i: u32| at(i * 33, [i as f32 * 1.32, 5.0, 0.0], [40.0, 0.0, 0.0]);
        for i in 0..400u32 {
            // nothing from 100 to 200, then all of it at 200
            let now = if (100..200).contains(&i) { 200 * 33 } else { i * 33 + i * 7 % 90 };
            assert_eq!(go_at(&mut m, fly(i), now), None, "{i}");
        }
        // the clock is set back and forth by 200 ms
        let mut m = Motion::default();
        for i in 0..400u32 {
            let mut s = fly(i);
            s.t = s.t + 1000 + if i / 50 % 2 == 1 { 200 } else { 0 };
            if m.last.is_some_and(|l| l.0.t >= s.t) {
                continue;
            }
            assert_eq!(go_at(&mut m, s, i * 33 + 1300), None, "{i}");
        }
    }

    #[test]
    fn guns_do_not_shoot_sideways() {
        let still = VecDeque::from([at(0, [0.0; 3], [0.0; 3]), at(33, [0.0; 3], [0.0; 3])]);
        let can = |d: V3| can_aim(&still, 40, d);
        for deg in [0.0f32, 15.0, 45.0] {
            assert!(can([0.0, 50.0 * deg.to_radians().tan(), -50.0]), "{deg}");
        }
        assert!(can([20.0, 10.0, -50.0]) && can([0.0; 3]));
        for d in [[50.0, 0.0, -5.0], [0.0, -50.0, -5.0], [0.0, 0.0, 50.0], [-50.0, 9.0, 0.0]] {
            assert!(!can(d), "{d:?}");
        }
        assert!(can_aim(&VecDeque::new(), 0, [1.0, 0.0, 0.0]));
        // in a flip it may be anywhere a moment later
        let half = |deg: f32| (deg.to_radians() * 0.5).sin_cos();
        let (s, c) = half(33.0);
        let flip = VecDeque::from([still[0], State { rot: [s, 0.0, 0.0, c], ..still[1] }]);
        assert!(can_aim(&flip, 70, [0.0, 50.0, 10.0]));
    }

    #[test]
    fn hostile_numbers_are_only_numbers() {
        let odd = [0.0, f32::NAN, f32::INFINITY, -1e38, 49_999.0, 1e-30];
        let mut m = Motion::default();
        let mut k = 1u32;
        let mut next = || {
            k = k.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            k >> 8
        };
        for _ in 0..20_000 {
            let mut v = || odd[next() as usize % 6];
            let s = State { pos: [v(), v(), v()], vel: [v(), v(), v()], rot: [v(), v(), v(), v()], t: 0, ..Default::default() };
            let (t, now) = (next() << 9, next() << 9);
            let s = State { t, jump: next() as u8 & 1, flags: next() as u8, ..s };
            go_at(&mut m, s, now);
            can_aim(&[s, s].into(), now, s.pos);
        }
    }
}
