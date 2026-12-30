//! DRONE BALL: the ball a little ahead of the server's word. It flies the same
//! steps here; own touches count at once and are taken over when the server
//! has them, or forgotten when it refused.
use super::super::*;
use super::geo::*;
use super::rules::{arena::*, ball::*};
use super::{arena::TEAM, models::Models, sound::Snd, Hud, Stage, AMBER, GREEN, TEAMS};
use crate::net::{proto::{*, Touch}, NetClient};
use ::std::collections::VecDeque;

/// ms between two touches of one aircraft, and until one is given up
pub const AGAIN: i32 = 120;
const FORGET: i32 = 700;

pub struct View {
    /// as it is shown
    pub now: Ball,
    pub pause: bool,
    goals: [u32; 2],
    msgs: VecDeque<BallMsg>,
    /// the last ones, also of bots flown here, oldest first
    pub(super) mine: VecDeque<(u16, Touch)>,
    n: u8,
    last: u32,
    /// where the last frame had it, to go on from
    was: Option<(u32, Ball)>,
    /// what is left of a correction
    off: Vec3,
    rot: Quat,
    serve: u8,
    air: f32,
    #[cfg(test)]
    pub(super) missed: f32,
}

impl Default for View {
    fn default() -> View {
        View {
            now: Ball::kickoff(),
            pause: false,
            goals: [0; 2],
            msgs: VecDeque::new(),
            mine: VecDeque::new(),
            n: 0,
            last: 0,
            was: None,
            off: Vec3::ZERO,
            rot: Quat::IDENTITY,
            serve: 0,
            air: 0.0,
            #[cfg(test)]
            missed: 0.0,
        }
    }
}

fn since(a: u32, b: u32) -> i32 {
    a.wrapping_sub(b) as i32
}

/// The ball flown from `t` to `now`, with these touches on the way.
fn run(on: &Pitch, mut b: Ball, mut t: u32, now: u32, touches: &VecDeque<(u16, Touch)>) -> (u32, Ball) {
    // a long silence isn't guessed over
    let now = if since(now, t) > 1_000 { t.wrapping_add(1_000) } else { now };
    while since(now, t) >= STEP as i32 {
        let end = t.wrapping_add(STEP);
        for (_, k) in touches.iter().filter(|(_, k)| since(k.t, t) >= 0 && since(k.t, end) < 0) {
            b.kick(k.ball, k.pos, k.vel);
        }
        b.step(on);
        t = end;
    }
    (t, b)
}

/// Has the server taken this touch over in that word, or a later one?
fn has(m: &BallMsg, (id, t): &(u16, Touch)) -> bool {
    m.acks.iter().any(|a| a.0 == *id && a.1.wrapping_sub(t.n) < 128)
}

/// The ball at `now`: from the newest word of the server that is from before
/// all touches it doesn't have, and with those.
fn ahead(on: &Pitch, msgs: &VecDeque<BallMsg>, mine: &VecDeque<(u16, Touch)>, now: u32) -> Option<(u32, Ball)> {
    let whole = |m: &&BallMsg| mine.iter().all(|k| has(m, k) || since(k.1.t, m.t) >= 0);
    let base = msgs.iter().rev().find(whole).or(msgs.back())?;
    let start = Ball { pos: base.pos, vel: base.vel, spin: base.spin };
    let open = mine.iter().filter(|t| !has(base, t)).copied().collect();
    Some(run(on, start, base.t, now, &open))
}

/// The number of the next touch after `n`. Another game may have flown this
/// bot before, or this one may have begun again: then the server knows more.
pub fn next(acks: &[(u16, u8)], id: u16, n: u8) -> u8 {
    let known = acks.iter().find(|a| a.0 == id).map(|a| a.1).filter(|a| a.wrapping_sub(n) < 128);
    known.unwrap_or(n).wrapping_add(1).max(1)
}

/// Aircraft and ball meet: what the server is told, and the aircraft
/// bounces off. `vel` is that before.
pub fn meet(ball: &Ball, d: &mut Drone, t: u32, n: u8) -> Option<Touch> {
    let at = Vec3::from(ball.pos);
    let to = d.pos - at;
    let deep = R + super::arena::reach(d) - to.length();
    if deep <= 0.0 {
        return None;
    }
    let out = Touch { n, t, pos: d.pos.into(), vel: d.vel.into(), ball: ball.pos };
    super::arena::bump(d, to.normalize_or(Vec3::Y), deep, ball.vel.into(), 0.15, true);
    Some(out)
}

impl View {
    fn hear(&mut self, st: &mut Stage, mp: &NetClient, on: &Pitch, side: u8, news: &[S2C]) {
        for m in news {
            match m {
                S2C::Ball(b) => {
                    if b.serve != self.serve {
                        self.serve = b.serve;
                        self.msgs.clear();
                        self.mine.clear();
                        (self.was, self.off) = (None, Vec3::ZERO);
                        st.confetti(Ball::kickoff().pos.into(), 10, 3.0, &[WHITE]);
                    }
                    (self.goals, self.pause) = (b.goals, b.pause != 0);
                    self.msgs.push_back(b.clone());
                    if self.msgs.len() > 40 {
                        self.msgs.pop_front();
                    }
                }
                S2C::Event { what: E_GOAL, who, whom, at, n } => {
                    let team = *n as usize % 2;
                    let at = Vec3::from(*at);
                    for x in [-0.6, 0.0, 0.6] {
                        st.confetti(vec3(at.x + x * on.goal[0], 2.5, at.z), 60, 9.0, &[TEAM[team], WHITE, TEAM[team]]);
                    }
                    st.play(Snd::Horn, 0.8);
                    let by = match (*who, *whom) {
                        (0, 0) => String::new(),
                        (0, o) => format!("  -  OWN GOAL BY {}", mp.name_of(o)),
                        (w, 0) => format!("  -  {}", mp.name_of(w)),
                        (w, p) => format!("  -  {}, PASS {}", mp.name_of(w), mp.name_of(p)),
                    };
                    st.say(format!("GOAL FOR {}{by}", TEAMS[team]), if team == side as usize { GREEN } else { AMBER });
                }
                _ => {}
            }
        }
    }

    /// What the server has taken over last, of everybody.
    pub fn acks(&self) -> &[(u16, u8)] {
        self.msgs.back().map_or(&[], |m| &m.acks)
    }

    /// A bot of this game had it.
    pub fn also(&mut self, id: u16, t: Touch) {
        self.mine.push_back((id, t));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, st: &mut Stage, on: &Pitch, mp: &NetClient, d: &mut Drone, live: bool, side: u8, news: &[S2C], dt: f32) {
        self.hear(st, mp, on, side, news);
        let now = mp.moment().0;
        // another game flies the bots now, and nothing of these is taken
        if !mp.hosting() {
            self.mine.retain(|t| t.0 == mp.id);
        }
        while self.mine.front().is_some_and(|t| since(now, t.1.t) > FORGET) {
            self.mine.pop_front();
        }
        let Some((t, b)) = ahead(on, &self.msgs, &self.mine, now) else { return };
        let speed = Vec3::from(self.now.vel).length();
        // what the last frame would have made of it: the difference is
        // taken away over a moment
        if let Some((t0, b0)) = self.was.filter(|w| since(now, w.0) < 1_000) {
            let (_, old) = run(on, b0, t0, now, &self.mine);
            let miss = Vec3::from(old.pos) - Vec3::from(b.pos);
            #[cfg(test)]
            (self.missed = miss.length());
            self.off = if miss.length() < 8.0 { self.off + miss } else { Vec3::ZERO };
        }
        self.was = Some((t, b));
        self.off *= (-dt / 0.10).exp();
        self.now = b;
        // between two steps straight on
        let rest = since(now, t).clamp(0, STEP as i32) as f32 / 1000.0;
        self.now.pos = add(add(b.pos, b.vel, rest), self.off.into(), 1.0);
        self.rot = (Quat::from_scaled_axis(Vec3::from(b.spin) * dt) * self.rot).normalize();
        // somebody else's touch, or a hard landing
        let jolt = (Vec3::from(b.vel).length() - speed).abs();
        self.air -= dt;
        if jolt > 5.0 && self.air < 0.0 {
            self.air = 0.15;
            let near = 1.0 - d.pos.distance(b.pos.into()) / 90.0;
            st.play(Snd::Thump, 0.7 * near * (jolt / 14.0).min(1.0));
        }
        if !live || is_wing(d.class) {
            return;
        }
        if let Some(touch) = meet(&self.now, d, now, next(self.acks(), mp.id, self.n)) {
            if !self.pause && since(now, self.last) >= AGAIN {
                (self.last, self.n) = (now, touch.n);
                mp.send_mini(C2S::Touch(touch));
                self.mine.push_back((mp.id, touch));
                if self.air < 0.0 {
                    self.air = 0.15;
                    st.play(Snd::Thump, (0.35 + Vec3::from(touch.vel).length() / 20.0).min(1.0));
                }
            }
        }
    }

    pub fn draw(&self, m: &Models, s: &mut Geo, g: &mut Geo, eye: Vec3, sees: &impl Fn(Vec3, f32) -> bool) {
        let at = Vec3::from(self.now.pos);
        if sees(at, R) {
            m.put_ball(s, at, self.rot, R, at.distance(eye) > 30.0);
        }
        // its shadow, and how high it is above it
        let high = (at.y - R).max(0.0);
        let k = 0.5 * (1.0 - high / 26.0).max(0.25);
        let on = vec3(at.x, 0.07, at.z);
        g.disc(on, Vec3::Y, R * (1.05 + high * 0.02), Color::new(0.0, 0.0, 0.0, k), Color::new(0.0, 0.0, 0.0, 0.0));
        if high > 1.5 {
            g.ring(on + Vec3::Y * 0.02, R, 0.14, Color::new(1.0, 1.0, 1.0, 0.55));
        }
    }

    /// Returns the place of the score.
    pub fn hud(&self, hud: &Hud, on: &Pitch, side: usize) -> Rect {
        // the score, large in the middle, but clear of the speed beside it
        let k = ((hud.w * 0.125 - 14.0) / 160.0).clamp(0.6, 1.0);
        let (x, y) = (hud.w * 0.5, 74.0);
        let nums = format!("{} : {}", self.goals[0], self.goals[1]);
        hud.center(&nums, y, 40.0 * k, WHITE);
        let half = measure_text(&nums, None, (40.0 * k) as u16, 1.0).width * 0.5 + 16.0 * k;
        let small = (24.0 * k).round();
        for t in 0..2 {
            let tw = measure_text(TEAMS[t], None, small as u16, 1.0).width;
            hud_text(TEAMS[t], if t == 0 { x - half - tw } else { x + half }, y - 6.0 * k, small, TEAM[t]);
        }
        hud.center(&format!("YOU PLAY FOR {}", TEAMS[side]), y + 19.0, 16.0, TEAM[side]);
        let z = if side == 0 { -on.half[2] } else { on.half[2] };
        let col = fade(TEAM[1 - side], 0.9);
        if let Some(p) = hud.spot(vec3(0.0, on.goal[1] + 1.0, z)) {
            let t = "SHOOT HERE";
            let tw = measure_text(t, None, 16, 1.0).width;
            if hud.free(Rect::new(p.x - tw * 0.5, p.y - 20.0, tw, 13.0)) {
                hud_text(t, p.x - tw * 0.5, p.y - 8.0, 16.0, col);
            }
        }
        let at = Vec3::from(self.now.pos);
        if at.distance(hud.me) > 7.0 {
            hud.pointer(at + Vec3::Y * (R + 0.3), "BALL", WHITE);
        }
        Rect::new(x - 165.0 * k, 34.0, 330.0 * k, 64.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_touches_count_at_once_and_agree_with_the_server() {
        let on = of_game(BALL, 0).pitch().unwrap();
        let hit = Touch { n: 1, t: 1_035, pos: [0.0, R, 2.1], vel: [0.0, 0.0, -14.0], ball: [0.0, R, 0.0] };
        let (_, here) = run(on, Ball::kickoff(), 1_000, 1_500, &VecDeque::from([(7, hit)]));
        assert!(here.vel[2] < -12.0 && here.pos[2] < -4.0);
        // the same from another moment: steps are counted from the message
        let (t, half) = run(on, Ball::kickoff(), 1_000, 1_200, &VecDeque::from([(7, hit)]));
        let (_, then) = run(on, half, t, 1_500, &VecDeque::from([(7, hit)]));
        assert_eq!(here, then);
        let (t, _) = run(on, here, 1_500, 90_000, &VecDeque::new());
        assert_eq!(t, 2_500, "a lost line lets it rest");
    }

    /// Two bump into it shortly after one another, and the server's word about
    /// the first comes before the one about the second.
    #[test]
    fn a_touch_stays_until_the_word_it_is_flown_from_has_it() {
        let on = of_game(BALL, 0).pitch().unwrap();
        let hit = |id: u16, t: u32, z: f32| (id, Touch { n: 1, t, pos: [0.0, R, z], vel: [0.0, 0.0, -7.0 * z], ball: [0.0, R, 0.0] });
        let mine = VecDeque::from([hit(7, 1_035, 2.1), hit(8, 1_075, 2.1)]);
        let word = |t: u32, n: usize| {
            let known = mine.iter().take(n).copied().collect();
            let (t, b) = run(on, Ball::kickoff(), 1_000, t, &known);
            BallMsg { t, serve: 1, pause: 0, goals: [0; 2], pos: b.pos, vel: b.vel, spin: b.spin, acks: known.iter().map(|k| (k.0, 1)).collect() }
        };
        let mut msgs = VecDeque::from([word(1_000, 0), word(1_050, 0)]);
        let (_, want) = run(on, Ball::kickoff(), 1_000, 1_300, &mine);
        for m in [word(1_100, 1), word(1_150, 2)] {
            assert_eq!(ahead(on, &msgs, &mine, 1_300).unwrap().1, want);
            msgs.push_back(m);
        }
        assert_eq!(ahead(on, &msgs, &mine, 1_300).unwrap().1, want);
        // the server refused the second one: without it when it is given up
        msgs.truncate(3);
        let first = VecDeque::from([mine[0]]);
        assert_eq!(ahead(on, &msgs, &first, 1_300).unwrap().1, run(on, Ball::kickoff(), 1_000, 1_300, &first).1);
    }

    /// Where the server knows more than this game, that counts.
    #[test]
    fn touches_are_numbered_on_from_the_servers_word() {
        let acks = [(7, 57), (8, 255), (9, 3)];
        assert_eq!([7, 8, 9, 10].map(|id| next(&acks, id, 0)), [58, 1, 4, 1]);
        assert_eq!((next(&acks, 7, 60), next(&acks, 8, 255), next(&acks, 9, 250)), (61, 1, 4));
    }

    #[test]
    fn whoever_flies_into_it_bounces_off() {
        let b = Ball { pos: [0.0, 5.0, 0.0], ..Ball::kickoff() };
        let mut d = Drone::new();
        (d.pos, d.vel) = (vec3(0.0, 5.0, 2.0), vec3(0.0, 0.0, -12.0));
        let t = meet(&b, &mut d, 7, 3).unwrap();
        assert_eq!((t.n, t.t, t.vel[2]), (3, 7, -12.0));
        assert!(d.vel.z > 0.0 && d.pos.z > 2.0 && d.crash_t <= 0.0);
        assert!(meet(&b, &mut d, 7, 3).is_none());
    }
}
