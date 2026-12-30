//! The bots in the mini games: what each of them wants in a game. How it
//! flies there, and how well, is as in a dogfight.
use super::*;
use super::Field;
use crate::minigames::rules::{arena::*, ball, film};
use crate::minigames::{herd::Goat, ribbon::{Rib, Ribbons}, Site};

/// The game as this program knows it, in the coordinates of the arena.
pub struct Play<'a> {
    pub site: &'a Site,
    /// team or pen of everybody
    pub sides: Vec<(u16, u8)>,
    /// who flies where
    pub who: Vec<(u16, Vec3)>,
    pub ribbons: &'a Ribbons,
    pub ball: ball::Ball,
    pub pause: bool,
    /// the last touch of everybody that the server has
    pub acks: &'a [(u16, u8)],
    pub goats: &'a [Goat],
    pub rides: &'a [film::Ride],
    pub time: f32,
}

/// Where to, how fast towards it, while that place moves by `vel`.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub at: Vec3,
    pub speed: f32,
    pub vel: Vec3,
    pub look: Vec3,
}

/// What it keeps in mind of a game.
#[derive(Default)]
pub struct Mind {
    n: u8,
    touched: u32,
    cut: f32,
    /// pleased with a cut for so long
    rest: f32,
    last: Option<Vec3>,
    run: bool,
}

impl Play<'_> {
    pub fn side(&self, id: u16) -> u8 {
        self.sides.iter().find(|s| s.0 == id).map_or(0, |s| s.1)
    }

    /// `top`: how fast it can fly; `up`: degrees its camera looks up now;
    /// `run`: it is on its way to hit the ball.
    pub fn plan(&self, id: u16, pos: Vec3, vel: Vec3, top: f32, up: f32, run: &mut bool) -> Plan {
        let a = self.site.at;
        match a.game {
            RIBBON => self.cut(pos, top, |i, r| i != id && r.up).unwrap_or_else(|| self.stroll(id, top)),
            BALL => self.shoot(id, pos, vel, top, run),
            GOATS => self.drive(id, pos, top),
            // they give all they have after a vehicle
            _ => self.film(id, pos, top + 4.0, up),
        }
    }

    /// Through the middle of the nearest ribbon, where it will be then.
    fn cut(&self, pos: Vec3, top: f32, may: impl Fn(u16, &Rib) -> bool) -> Option<Plan> {
        let mut best: Option<(f32, Vec3)> = None;
        for (_, r) in self.ribbons.all.iter().filter(|(i, r)| may(**i, r)) {
            let pts = r.points();
            let p = pts[pts.len() * 2 / 5];
            // the way of its pilot goes on; the cloth follows
            let t = (p.distance(pos) / top.max(4.0)).min(1.2);
            let to = p + r.vel * t * 0.8;
            let cost = to.distance(pos) + if r.free() { 0.0 } else { 60.0 };
            if best.is_none_or(|b| cost < b.0) {
                best = Some((cost, to));
            }
        }
        let edge = self.site.at.r * 0.8;
        let to = best?.1;
        // through it, not up to it
        let on = to + (to - pos).normalize_or_zero() * 5.0;
        let on = on.with_y(0.0).clamp_length_max(edge) + Vec3::Y * on.y.clamp(2.5, 40.0);
        Some(Plan { at: on, speed: top, vel: Vec3::ZERO, look: to })
    }

    fn stroll(&self, id: u16, top: f32) -> Plan {
        let r = self.site.at.r * 0.45;
        let (s, c) = (self.time * 0.25 + id as f32 * 1.7).sin_cos();
        let at = vec3(s * r, 9.0 + (id % 4) as f32 * 2.0, c * r);
        Plan { at, speed: top * 0.7, vel: Vec3::ZERO, look: at }
    }

    /// The nearest one of a team shoots, one stays back, the others wait
    /// for a pass.
    fn shoot(&self, id: u16, pos: Vec3, vel: Vec3, top: f32, run: &mut bool) -> Plan {
        let p = self.site.at.pitch().unwrap();
        let side = self.side(id) % 2;
        let to_goal = if side == 0 { -1.0 } else { 1.0 };
        let (goal, own) = (vec3(0.0, 2.6, to_goal * (p.half[2] + 2.0)), vec3(0.0, 2.6, -to_goal * p.half[2]));
        let (b, v) = (Vec3::from(self.ball.pos), Vec3::from(self.ball.vel));
        let free = |q: Vec3, m: f32| vec3(q.x.clamp(m - p.half[0], p.half[0] - m), q.y.clamp(1.7, p.half[1] - m), q.z.clamp(m - p.half[2], p.half[2] - m));
        let there = |at: Vec3| {
            // who is behind the ball has the shorter way
            let wrong = ((at.z - b.z) * to_goal).max(0.0);
            at.distance(b) + 1.5 * wrong
        };
        let mine: Vec<(u16, Vec3)> = self.who.iter().copied().filter(|w| w.0 != id && self.side(w.0) % 2 == side).collect();
        // ties are broken by number
        let ahead = mine.iter().filter(|w| (there(w.1), w.0) < (there(pos), id)).count();
        let near_own = b.distance(own) < 22.0;
        if ahead > 0 && !(ahead == 1 && near_own) {
            let at = if ahead == mine.len() && ahead > 1 || ahead == 1 && mine.len() == 1 {
                // the keeper: between ball and goal
                own + (b - own).normalize_or(Vec3::Z).with_y(0.0) * 11.0 + Vec3::Y * (b.y - 2.6).clamp(0.0, 4.5)
            } else {
                let s = if id % 2 == 0 { 1.0 } else { -1.0 };
                vec3(s * p.half[0] * 0.5 + b.x * 0.2, 4.0, b.z - to_goal * (9.0 + 5.0 * ahead as f32))
            };
            return Plan { at: free(at, 2.0), speed: top * 0.8, vel: Vec3::ZERO, look: b };
        }
        if self.pause {
            return Plan { at: free(vec3((id % 5) as f32 * 2.5 - 5.0, 3.0, -to_goal * 14.0), 2.0), speed: top * 0.7, vel: Vec3::ZERO, look: b };
        }
        // where the ball will be
        let t = (pos.distance(b) / top.max(5.0)).min(1.0) * 0.8;
        let fall = if b.y > ball::R + 0.4 { 3.5 * t * t } else { 0.0 };
        let b2 = free(b + v * t - Vec3::Y * fall, ball::R).max(Vec3::new(f32::MIN, ball::R, f32::MIN));
        let shot = (goal - b2).normalize();
        // where it is itself in a moment, seen from the ball
        let off = pos + vel * 0.2 - b2;
        let behind = off.dot(-shot);
        let aside = off + shot * behind;
        // it takes a run-up in line with ball and goal, and then goes for it
        *run = if *run { behind > 0.0 && aside.length() < behind.max(2.2) } else { behind > 2.6 && aside.length() < 0.42 * behind };
        if *run {
            // a little against the side it is off to, so that the ball goes straight
            let to = b2 + aside * 0.35 - Vec3::Y * 0.3 - pos;
            let at = pos + to.normalize_or(shot) * 25.0;
            return Plan { at: at.with_y(at.y.max(1.4)), speed: top, vel: Vec3::ZERO, look: b };
        }
        // around the ball first
        let mut at = b2 - shot * 7.0;
        if behind < 3.2 {
            let out = aside.with_y(aside.y.max(0.0)).normalize_or(Vec3::X);
            at = b2 + out * 3.6 - shot * (behind.max(-2.5) + 6.5);
        }
        Plan { at: free(at, 0.9), speed: top, vel: v.with_y(0.0), look: b }
    }

    /// Behind a goat, as seen from the pen, and then after it.
    fn drive(&self, id: u16, pos: Vec3, top: f32) -> Plan {
        let p = self.site.at.pens().unwrap();
        let (s, c) = pen_angle(self.side(id)).sin_cos();
        let mouth = vec3(s, 0.0, c) * (p.near + 3.0);
        let here = pos.with_y(0.0);
        let out = || self.goats.iter().filter(|g| !g.home).map(|g| g.at);
        let cost = |g: Vec3| g.distance(here) + 0.55 * g.distance(mouth);
        let Some(first) = out().min_by(|a, b| cost(*a).total_cmp(&cost(*b))) else {
            return Plan { at: vec3(s, 0.0, c) * 20.0 + Vec3::Y * 12.0, speed: top * 0.5, vel: Vec3::ZERO, look: Vec3::ZERO };
        };
        // with those beside it
        let (sum, n) = out().filter(|g| g.distance(first) < 7.0).fold((Vec3::ZERO, 0.0), |a, g| (a.0 + g, a.1 + 1.0));
        let g = sum / n;
        let way = (mouth - g).normalize_or(vec3(s, 0.0, c));
        let off = here - g;
        let behind = -off.dot(way);
        let aside = off + way * behind;
        if behind > 1.0 && aside.length() < 5.0 {
            // the one that breaks away to a side is pushed back from there
            let stray = first - g - way * (first - g).dot(way);
            let at = g - way * 5.0 + stray * 0.6;
            return Plan { at: at + Vec3::Y * 2.3, speed: (top * 0.55).min(9.0), vel: way * (top * 0.2).min(3.0), look: g };
        }
        // above their fear until it is there
        let at = g - way * 9.0;
        let far = at.distance(here);
        Plan { at: at + Vec3::Y * if far > 5.0 { 17.0 } else { 3.0 }, speed: top.min(5.0 + far), vel: Vec3::ZERO, look: g }
    }

    /// Beside and behind a vehicle, at the height where the camera has it.
    /// Who is too slow for that waits inside a bend and turns with it.
    fn film(&self, id: u16, pos: Vec3, top: f32, up: f32) -> Plan {
        let Some(mine) = self.rides.get(id as usize % self.rides.len().max(1)) else {
            return Plan { at: pos, speed: 1.0, vel: Vec3::ZERO, look: pos + Vec3::Z };
        };
        let chase = top > mine.speed + 1.5;
        let near = |r: &&film::Ride| Vec3::from(r.pos).distance(pos);
        let r = if chase { mine } else { self.rides.iter().min_by(|a, b| near(a).total_cmp(&near(b))).unwrap() };
        let mid = Vec3::from(film::middle(r));
        let go = Quat::from_rotation_y(r.yaw) * Vec3::NEG_Z;
        let right = go.cross(Vec3::Y);
        let look = mid + go * r.speed * 0.12;
        let k = 1.0 / (1.0 + near(&r) / 60.0);
        // clear of the ramps
        let low = if self.site.at.game == BIKES { 4.4 } else { 2.0 };
        let high = |d: f32| (mid.y - d * (up * DEG).tan() * k).clamp(low, 9.0);
        if chase {
            let s = if id % 2 == 0 { 1.0 } else { -1.0 };
            let at = mid - go * 7.5 + right * s * 3.0;
            let v = go * r.speed;
            Plan { at: at.with_y(high(8.0)), speed: (top - r.speed).max(3.0), vel: v, look }
        } else {
            // a place of its own at the track
            let c = self.site.at.course().unwrap();
            let p = c.path[(id as usize * 37) % c.path.len()];
            let at = vec3(p[0], 0.0, p[1]) * 0.86;
            Plan { at: at.with_y(high(look.distance(pos))), speed: top * 0.6, vel: Vec3::ZERO, look }
        }
    }
}

impl Bot {
    /// To a starting place of its side.
    pub(super) fn place_mini(&mut self, v: &View, p: &Play, start: bool) {
        let class = self.d.class;
        self.d = Drone::new();
        (self.d.class, self.d.on_pad) = (class, false);
        place_on_pad(&mut self.d, v.sc.terr);
        let others: Vec<Vec3> = p.who.iter().filter(|w| w.0 != self.id).map(|w| w.1).collect();
        let first = if start { self.id as u32 } else { self.rng >> 8 & 1023 };
        self.rnd();
        crate::minigames::put(&mut self.d, p.site.at, p.side(self.id), first, if start { &[] } else { &others }, v.sc.terr);
        self.spawn = self.d.pos;
        self.placed = true;
        self.jump = self.jump.wrapping_add(1);
        (self.trim, self.turn, self.send, self.mind) = (0.0, Vec3::ZERO, 0.0, Mind { n: self.mind.n, ..Mind::default() });
        self.still = (self.d.pos, 0.0);
        self.go_at = self.clock + self.lv().react * (0.8 + 0.7 * self.rnd().abs());
    }

    pub(super) fn act_mini(&mut self, v: &View, f: &Field, p: &Play, dt: f32, turns: &mut u32) {
        self.clock += dt;
        self.think -= dt;
        let a = p.site.at;
        let lv = self.lv();
        if self.think <= 0.0 && *turns > 0 {
            *turns -= 1;
            self.think = (self.think + THINK_DT).max(0.0);
            // lapses of attention, as in a dogfight
            self.blunder -= THINK_DT;
            if self.blunder < -0.9 {
                self.blunder = lv.blunder * (1.0 + 0.5 * self.rnd());
                if a.game == GOATS {
                    // it lets the goats out of its eyes
                    self.mind.rest = [6.0, 3.0, 1.0, 0.0][self.level];
                }
            }
            let (pos, vel) = (Vec3::from(a.local(self.d.pos.into())), Vec3::from(a.local_dir(self.d.vel.into())));
            let nose = self.d.rot * Quat::from_rotation_x(CAM_TILTS[self.tilt] * DEG) * Vec3::NEG_Z;
            let up = nose.y.clamp(-0.5, 0.5).asin() / DEG;
            self.aim_up += (up - self.aim_up) * 0.15;
            let q = if self.mind.rest > 0.0 { p.stroll(self.id, lv.speed) } else { p.plan(self.id, pos, vel, lv.speed, self.aim_up, &mut self.mind.run) };
            // nobody aims better than its level
            let (t, k) = (self.clock, self.id as f32);
            let err = vec3((t * 1.1 + k).sin(), (t * 0.9 + k * 2.0).sin() * 0.5, (t * 1.3 + k * 3.0).cos()) * lv.aim * if a.game == GOATS { 0.8 } else { 0.22 };
            let at = q.at + err;
            if at.distance(pos) < 4.0 {
                // it is where it wants to be
                self.still = (self.d.pos, 0.0);
            }
            let to = ((at - pos) * 1.7).clamp_length_max(q.speed) + q.vel;
            let mut want = Vec3::from(a.world_dir(to.clamp_length_max(lv.speed.max(q.vel.length() + 5.0)).into()));
            if self.blunder < 0.0 {
                want = self.way * 0.8;
            }
            self.goal = Vec3::from(a.world(q.look.into()));
            self.goal_t = at.distance(pos) / want.length().max(1.0);
            if a.game == BALL {
                // nothing stands in the cage, and its nets are soft
                (self.way, self.way_free) = (want, 2.0);
            } else {
                self.find_way(v, f, want);
            }
        }
        let face = flat(self.goal - self.d.pos).normalize_or(Vec3::NEG_Z);
        self.sticks = self.hands_quad(v, Want::Go(self.way, face), dt);
    }

    /// What it does to ribbons and ball, and what it runs into.
    pub(super) fn meet_mini(&mut self, v: &View, p: &Play, dt: f32, out: &mut Vec<(u16, C2S)>) {
        p.site.collide(&mut self.d, p.rides);
        self.mind.cut -= dt;
        self.mind.rest -= dt;
        if self.d.crash_t > 0.0 {
            self.mind.last = None;
            return;
        }
        let a = p.site.at;
        match a.game {
            RIBBON => {
                let pos = Vec3::from(a.local(self.d.pos.into()));
                if let Some(from) = self.mind.last.filter(|f| f.distance(pos) < 8.0 && self.mind.cut < 0.0) {
                    if let Some((victim, at)) = p.ribbons.crossed(self.id, from, pos) {
                        self.mind.cut = 0.4;
                        self.mind.rest = [7.0, 5.0, 3.0, 1.5][self.level];
                        // the host fills in when the other one was seen there
                        out.push((self.id, C2S::Cut { t: v.now, victim, seen: v.now, at: at.into() }));
                    }
                }
                self.mind.last = Some(pos);
            }
            BALL => {
                let (id, m) = (self.id, &mut self.mind);
                let n = crate::minigames::ball::next(p.acks, id, m.n);
                let hit = p.site.inside(&mut self.d, |_, d| crate::minigames::ball::meet(&p.ball, d, v.now, n));
                if let Some(t) = hit.filter(|_| !p.pause && v.now.wrapping_sub(m.touched) as i32 >= crate::minigames::ball::AGAIN) {
                    (m.n, m.touched) = (t.n, v.now);
                    out.push((id, C2S::Touch(t)));
                }
            }
            _ => {}
        }
    }
}
