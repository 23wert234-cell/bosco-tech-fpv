//! DRONE BALL: how the ball flies. The game runs the same steps ahead of the
//! server's word, so both see it in the same place between two touches.
use super::arena::*;

/// as large as a car
pub const R: f32 = 1.9;
/// ms of a step
pub const STEP: u32 = 10;
const FALL: f32 = 7.0;
const TOP: f32 = 38.0;
const AIR: f32 = 0.16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ball {
    pub pos: P3,
    pub vel: P3,
    /// rad/s
    pub spin: P3,
}

impl Ball {
    pub fn kickoff() -> Ball {
        Ball { pos: [0.0, R, 0.0], vel: [0.0; 3], spin: [0.0; 3] }
    }

    pub fn step(&mut self, on: &Pitch) {
        let dt = STEP as f32 / 1000.0;
        let (w, h, l) = (on.half[0] - R, on.half[1] - R, on.half[2] - R);
        let (gw, gh, gl) = (on.goal[0] - R, on.goal[1] - R, on.half[2] + on.goal[2] - R);
        let b = self;
        b.vel[1] -= FALL * dt;
        for v in &mut b.vel {
            *v *= 1.0 - AIR * dt;
        }
        let was = b.pos;
        b.pos = add(b.pos, b.vel, dt);
        // in the net it hardly bounces
        let inside = was[2].abs() > l + 0.01;
        let mouth = b.pos[0].abs() <= gw && b.pos[1] <= gh;
        let (bw, bh, soft) = if inside { (gw, gh, 0.25) } else { (w, h, 0.78) };
        let mut wall = |i: usize, lim: f32, soft: f32| {
            if b.pos[i].abs() > lim {
                let s = b.pos[i].signum();
                b.pos[i] = s * lim;
                if b.vel[i] * s > 0.0 {
                    b.vel[i] *= -soft;
                }
            }
        };
        wall(0, bw, soft);
        if inside || mouth {
            wall(2, gl, 0.15);
        } else {
            wall(2, l, 0.78);
        }
        if b.pos[1] > bh {
            b.pos[1] = bh;
            b.vel[1] = -b.vel[1].abs() * soft;
        }
        if b.pos[1] < R {
            b.pos[1] = R;
            if b.vel[1] < 0.0 {
                b.vel[1] = if b.vel[1] < -1.0 { -b.vel[1] * 0.68 } else { 0.0 };
            }
            // rolling
            let k = 1.0 - 0.45 * dt;
            (b.vel[0], b.vel[2]) = (b.vel[0] * k, b.vel[2] * k);
            let roll = [b.vel[2] / R, 0.0, -b.vel[0] / R];
            for i in 0..3 {
                b.spin[i] += (roll[i] - b.spin[i]) * (6.0 * dt);
            }
        }
        for s in &mut b.spin {
            *s *= 1.0 - 0.2 * dt;
        }
    }

    /// An aircraft at `pos` with `vel` runs into it; it sees the ball at
    /// `seen`. What the ball takes of it.
    pub fn kick(&mut self, seen: P3, pos: P3, vel: P3) {
        let d = sub(seen, pos);
        let l = len(d);
        let n = if l > 1e-3 { [d[0] / l, d[1] / l, d[2] / l] } else { [0.0, 1.0, 0.0] };
        let rel = sub(vel, self.vel);
        let into = dot(rel, n).max(0.0);
        let along = add(rel, n, -dot(rel, n));
        self.vel = add(add(self.vel, n, into * 1.35 + 1.5), along, 0.12);
        self.spin = add(self.spin, cross(n, along), -0.25 / R);
        let v = len(self.vel);
        if v > TOP {
            self.vel = self.vel.map(|x| x * TOP / v);
        }
    }

    /// Whose goal it is in: 0 the one at +Z.
    pub fn goal(&self, on: &Pitch) -> Option<u8> {
        (self.pos[2].abs() > on.half[2] + R * 0.5).then_some((self.pos[2] < 0.0) as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ball_stays_in_the_cage_and_comes_to_rest() {
        let on = &Pitch { half: [30.0, 20.0, 50.0], goal: [8.0, 7.0, 6.0] };
        let mut b = Ball::kickoff();
        b.vel = [31.0, 17.0, 12.0];
        for i in 0..60_000 {
            b.step(on);
            assert!(b.pos[0].abs() <= on.half[0] && (R - 0.01..=on.half[1]).contains(&b.pos[1]) && b.pos[2].abs() <= on.half[2] + on.goal[2], "{i} {b:?}");
        }
        assert!(len(b.vel) < 0.1 && b.pos[1] == R, "{b:?}");
        // straight ahead into the goal, not past the posts
        for (x, want) in [(0.0, Some(1)), (20.0, None)] {
            let mut b = Ball { pos: [x, R, -30.0], vel: [0.0, 0.0, -25.0], spin: [0.0; 3] };
            let seen = (0..300).any(|_| {
                b.step(on);
                b.goal(on) == Some(1)
            });
            assert_eq!(seen, want.is_some());
        }
    }

    #[test]
    fn a_kick_goes_away_from_the_aircraft_and_has_an_end() {
        let mut b = Ball::kickoff();
        b.kick(b.pos, [0.0, R, 2.0], [0.0, 0.0, -15.0]);
        assert!(b.vel[2] < -18.0 && b.vel[0].abs() < 0.01);
        for _ in 0..20 {
            b.kick(b.pos, [0.0, R, 2.0], [0.0, 0.0, -45.0]);
        }
        assert!(len(b.vel) <= TOP + 0.1);
        // from behind the direction it flies it is never slowed
        let v = b.vel[2];
        b.kick(b.pos, [0.0, R, 2.0], [0.0; 3]);
        assert!(b.vel[2] <= v + 0.1);
    }
}
