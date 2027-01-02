//! FRONT on this side: what the server told of the field, which drone the pilot
//! takes, what it runs into, and how all of it looks. The rules are in
//! server/src/room/front, and the same code runs here; see docs/FRONT.md.
mod hud;
mod models;
mod scene;
mod sound;
#[cfg(test)]
mod tests;
pub use crate::local::room::front as rules;
use super::*;
use crate::net::{proto::*, NetClient};
use models::TEAM;
use rules::field::{self, Field, Spot, Way};
use sound::Snd;

/// s without an answer until the wish for a drone is sent again
const ASK_AGAIN: f64 = 1.0;
/// m from the starting place that are still "on it"
const ON_IT: f32 = 1.0;
/// a scout may come down this far from its starting places
const LANDS: f32 = 5.0;
/// m/s with a fibre behind it
const FIBRE_V: f32 = 24.0;
/// m between two points of a fibre
const STEP: f32 = 2.5;

/// A thing of the field as it is shown here.
pub struct Seen {
    pub kind: u8,
    pub side: u8,
    way: usize,
    pub at: Vec3,
    pub yaw: f32,
    pitch: f32,
    pub bits: u8,
    /// what the server said, and when
    s: f32,
    v: f32,
    t: u32,
    /// where on its way it is drawn
    shown: f32,
    lock: u16,
    /// where the gun looks: yaw and pitch
    aim: (f32, f32),
    /// what is left of it, and since when
    wreck: Option<(Vec3, f32, f32)>,
    /// was marked once, and stays on the map
    known: bool,
}

impl Seen {
    pub fn is(&self, bit: u8) -> bool {
        self.bits & bit != 0
    }

    /// From it: right, up, back.
    fn local(&self, p: Vec3) -> Vec3 {
        Quat::from_rotation_y(-self.yaw) * (p - self.at)
    }

    fn shut(&self) -> bool {
        self.is(rules::T_ALIVE) && !self.is(rules::T_OPEN)
    }

    /// Does a drone on its way from `a` to `b` run into it, its net or its cage?
    fn stops(&self, a: Vec3, b: Vec3) -> bool {
        if !self.is(rules::T_ALIVE) || a.distance(self.at) > 40.0 {
            return false;
        }
        let (a, b) = (self.local(a), self.local(b));
        let s = Vec3::from(field::SIZE[self.kind as usize]);
        let into = |lo: Vec3, hi: Vec3| -> Option<(f32, Vec3)> {
            // where the way enters the box, 0 if it began inside
            let d = b - a;
            let (mut from, mut to, mut n) = (0.0f32, 1.0f32, Vec3::ZERO);
            for i in 0..3 {
                if d[i].abs() < 1e-6 {
                    if a[i] < lo[i] || a[i] > hi[i] {
                        return None;
                    }
                    continue;
                }
                let (u, v) = ((lo[i] - a[i]) / d[i], (hi[i] - a[i]) / d[i]);
                if u.min(v) > from {
                    (from, n) = (u.min(v), Vec3::ZERO);
                    n[i] = -d[i].signum();
                }
                to = to.min(u.max(v));
            }
            (from <= to).then_some((from, n))
        };
        let grow = vec3(0.35, 0.3, 0.35);
        if into(vec3(-s.x, -1.0, -s.z) - grow, vec3(s.x, s.y, s.z) + grow).is_some() {
            return true;
        }
        // the open side is at the back: +Z
        let hull = |h: Vec3| into(vec3(-h.x, -1.0, -h.z), h).is_some_and(|(at, n)| at > 0.0 && n.z < 0.5);
        match self.kind {
            _ if !self.shut() => false,
            field::POST => hull(Vec3::from(rules::NET)),
            field::CARRIER | field::DECOY_CARRIER => hull(vec3(1.9, 2.8, 3.55)),
            _ => false,
        }
    }
}

/// A fibre behind a drone: places it was at, and the ground below them.
#[derive(Default)]
struct Strand {
    pts: Vec<(Vec3, f32)>,
    /// s since its drone is gone
    cut: Option<f32>,
}

/// Why this game's drone is to fall, told to the main loop.
pub struct Fell {
    pub text: String,
    /// with a blast of somebody else
    pub rammed: bool,
}

/// What the main loop does in this frame.
#[derive(Default)]
pub struct Do {
    pub fell: Option<Fell>,
    /// back to a starting place
    pub place: bool,
    /// trees were cut and planted
    pub trees: bool,
}

/// What the pilot pressed.
#[derive(Default, Clone, Copy)]
pub struct Keys {
    /// 1 to 4
    pub pick: Option<u8>,
    /// the button of the blast, on the ground: the next kind
    pub next: bool,
    /// the roll stick while the throttle is down
    pub roll: f32,
    pub idle: bool,
}

pub struct FrontGame {
    field: Option<Field>,
    pub things: Vec<Seen>,
    epoch: u8,
    side: u8,
    line: f32,
    shown_line: f32,
    supply: [u8; 2],
    pushed: [u16; 2],
    won: u8,
    /// the drone wanted, and the one the server gave
    pub want: u8,
    pub have: Option<u8>,
    asked: Option<(u8, f64)>,
    why: u8,
    /// left the starting place
    off: bool,
    spawn: Option<(Vec3, Quat, u8)>,
    placed: f32,
    rolled: f32,
    /// told by the server, and shown smoothly
    link: (f32, f32),
    jam: (f32, f32),
    fibre: u16,
    corners: u8,
    hp: u8,
    strands: Vec<(u16, Strand)>,
    last: Vec3,
    lock_t: f32,
    note: (String, Color, f32),
    time: f32,
    scene: scene::Scenery,
    snd: sound::Sounds,
    vol: f32,
    dressed: bool,
}

impl FrontGame {
    pub async fn new() -> FrontGame {
        FrontGame { snd: sound::Sounds::load().await, ..Self::silent() }
    }

    pub fn silent() -> FrontGame {
        FrontGame {
            field: None, things: Vec::new(), epoch: 0, side: 0, line: 0.0, shown_line: 0.0, supply: [0; 2], pushed: [0; 2], won: 0,
            want: rules::RADIO, have: None, asked: None, why: 0, off: false, spawn: None, placed: 0.0, rolled: 0.0,
            link: (1.0, 1.0), jam: (0.0, 0.0), fibre: 0, corners: 0, hp: 100, strands: Vec::new(), last: Vec3::ZERO, lock_t: 0.0,
            note: (String::new(), WHITE, 0.0), time: 0.0, scene: Default::default(), snd: Default::default(), vol: 0.0, dressed: false,
        }
    }

    /// Another world has been set up, or the mode was left.
    pub fn leave(&mut self) {
        self.snd.hiss(0.0);
        let (want, snd, scene) = (self.want, std::mem::take(&mut self.snd), std::mem::take(&mut self.scene));
        *self = FrontGame { want, snd, scene: scene.empty(), ..Self::silent() };
    }

    /// No server with a FRONT any more.
    pub fn leave_mode(&mut self) {
        if self.field.is_some() {
            self.leave();
        }
    }

    pub fn shake(&self) -> f32 {
        self.scene.shake
    }

    /// The aerial of the own side, for the arrow home.
    pub fn home(&self) -> Option<Vec3> {
        Some(Vec3::from(self.field.as_ref()?.mast(self.side)))
    }

    /// A drone that blows up; a scout has no charge.
    pub fn charged(&self) -> bool {
        self.off && self.have.is_some_and(|k| k != rules::SCOUT)
    }

    /// It stays where it is until the server has given it out and the round runs.
    pub fn holds(&self, mp: &NetClient) -> bool {
        !self.off && (self.have != Some(self.want) || mp.start_in().is_none_or(|t| t > 0.0) || mp.moment().3 != P_RUNNING)
    }

    /// Scouts, interceptors and guns: servers with them have guns on the field.
    fn more(&self) -> bool {
        self.field.as_ref().is_some_and(|f| f.spots.iter().any(|s| s.kind == field::GUN))
    }

    /// Aircraft that fly forwards only are too fast for a fibre.
    fn offers(&self, class: usize, k: u8) -> bool {
        match k {
            rules::RADIO => true,
            rules::FIBRE => !is_wing(class),
            _ => k < 4 && self.more(),
        }
    }

    fn next_kind(&self, class: usize, dir: u8) -> u8 {
        (1..=4).map(|i| (self.want + dir * i) % 4).find(|k| self.offers(class, *k)).unwrap_or(rules::RADIO)
    }

    /// To a free starting place of the own side.
    pub fn place(&mut self, d: &mut Drone, mp: &NetClient, terr: &Terrain) {
        (self.have, self.asked, self.off, self.placed) = (None, None, false, 0.0);
        (self.link, self.jam, self.hp, self.corners) = ((1.0, 1.0), (0.0, 0.0), 100, 0);
        self.cut(mp.id);
        let Some(f) = &self.field else {
            self.spawn = Some((d.pos, d.rot, self.side));
            return;
        };
        let all = &f.starts[self.side as usize % 2];
        let others = mp.positions();
        let room = |p: &[f32; 3]| others.iter().map(|o| vec2(o.x - p[0], o.z - p[2]).length()).fold(6.0, f32::min);
        let n = all.len().max(1);
        let at = (0..n).map(|k| all[(mp.seat() as usize + k) % n]).fold(None, |b: Option<([f32; 3], f32)>, p| {
            let r = room(&p);
            if b.is_none_or(|b| r > b.1) { Some((p, r)) } else { b }
        });
        let Some((p, _)) = at else { return };
        // an aeroplane stands on its launcher
        let up = (d.pos.y - terr.height(d.pos.x, d.pos.z)).clamp(0.06, 5.0);
        d.pos = vec3(p[0], terr.height(p[0], p[2]) + up, p[2]);
        let turn = Quat::from_rotation_y(f.ahead(self.side) - d.yaw());
        (d.rot, d.vel) = (turn * d.rot, Vec3::ZERO);
        d.wing.prev = d.pos;
        d.from = None;
        d.repair();
        self.spawn = Some((d.pos, d.rot, self.side));
        self.last = d.pos;
        eprintln!("front: starting place {:.0}, side {}", d.pos, self.side);
    }

    /// Before its first step into the air nothing moves it.
    pub fn keep(&self, d: &mut Drone, mp: &NetClient) {
        if let Some((at, rot, _)) = self.spawn.filter(|_| self.holds(mp) && d.crash_t <= 0.0) {
            (d.pos, d.rot, d.vel) = (at, rot, Vec3::ZERO);
        }
    }

    /// Dev hook BOSCO_DEMO: flies to things of the others by itself, without a
    /// flight model; BOSCO_DEMO=1 takes the fibre.
    pub fn demo(&mut self, d: &mut Drone, mp: &NetClient, terr: &Terrain, tilt: usize, dt: f32) {
        let Ok(v) = hook::var("BOSCO_DEMO") else { return };
        self.want = if v == "1" && !is_wing(d.class) { rules::FIBRE } else { rules::RADIO };
        if self.field.is_none() || self.holds(mp) || d.crash_t > 0.0 {
            return;
        }
        let first = self.things.iter().filter(|t| t.side != self.side && t.is(rules::T_ALIVE) && !field::drives(t.kind));
        let Some(t) = first.min_by(|a, b| a.at.distance(d.pos).total_cmp(&b.at.distance(d.pos))) else { return };
        let (far, behind) = ((t.at - d.pos).with_y(0.0).length(), t.at + Quat::from_rotation_y(t.yaw) * vec3(0.0, 1.0, 20.0));
        // round to the open side, then in
        let q = t.local(d.pos);
        let to = if q.z > 9.0 && q.x.abs() < 3.0 { t.at + Vec3::Y } else { behind };
        let high = (terr.height(d.pos.x, d.pos.z) + if far > 40.0 { 9.0 } else { 5.0 }).max(to.y);
        let to = if to == behind { to.with_y(high) } else { to };
        let want = (to - d.pos).normalize_or(Vec3::Y) * 15.0;
        d.vel += (want - d.vel).clamp_length_max(26.0 * dt);
        d.pos += d.vel * dt;
        (d.on_pad, d.armed, d.rpm) = (false, true, RPM_FULL * 0.55);
        let v = d.vel;
        let deg = if is_wing(d.class) { wing::CAM_TILTS[tilt] } else { CAM_TILTS[tilt] };
        let q = orient((-v.x).atan2(-v.z), v.y.atan2(v.x.hypot(v.z)) - deg.to_radians() - 0.08, 0.0);
        d.rot = d.rot.slerp(q, (5.0 * dt).min(1.0)).normalize();
    }

    /// What is heavier flies slower; outside of the flight model.
    pub fn slow(&self, d: &mut Drone, dt: f32) {
        let v = d.vel.length();
        if self.have == Some(rules::FIBRE) && v > FIBRE_V {
            d.vel *= (FIBRE_V + (v - FIBRE_V) * (-5.0 * dt).exp()) / v;
        }
    }

    pub fn flags(&self, d: &Drone) -> u8 {
        if d.crash_t > 0.0 {
            return 0;
        }
        let near = |p: Vec3, r: f32| p.distance(d.pos) < r;
        let on = if !self.off {
            self.spawn.is_some_and(|s| near(s.0, ON_IT))
        } else {
            // home again: it costs nothing then
            self.have == Some(rules::SCOUT) && d.vel.length() < 1.5 && self.field.as_ref().is_some_and(|f| f.starts[self.side as usize % 2].iter().any(|p| near((*p).into(), LANDS) && d.pos.y - p[1] < 1.5))
        };
        if on { F_ON_PAD } else { 0 }
    }

    fn say(&mut self, t: impl Into<String>, col: Color) {
        self.note = (t.into(), col, 2.8);
    }

    /// Radio drones hear how good the link is; None without one.
    fn radio(&self) -> Option<f32> {
        self.have.filter(|k| self.off && *k != rules::FIBRE).map(|_| self.link.1)
    }

    /// For the sticks, in the percent of `rc_link_filter`: it gets through
    /// less and less below 20 %, and the last that did is held.
    pub fn lq(&self) -> u32 {
        self.radio().map_or(100, |l| if l >= 0.2 { 100 } else { 18 + (l * 285.0) as u32 })
    }

    /// For the flight display.
    pub fn percent(&self) -> u32 {
        self.radio().map_or(100, |l| (l * 100.0) as u32)
    }

    /// Of the picture, 0 to 1, for the shader of the analog video. `soft`: no
    /// flicker.
    pub fn signal(&self, soft: bool) -> Option<f32> {
        let l = self.radio()?;
        let s = (l / 0.45).min(1.0);
        if soft {
            return Some(0.35 + 0.65 * s);
        }
        // whole stretches of it are missing at last
        let t = self.time;
        let gap = (t * 5.3).sin() * (t * 13.1).sin() * (t * 2.9).cos();
        let gone = l < 0.2 && gap > 0.12 + 1.6 * l;
        // (a good link is clean: no flicker at all)
        Some(if gone { 0.02 } else { 0.06 + 0.94 * s * (1.0 - 0.12 * (1.0 - s) * (1.0 + (t * 31.0).sin())) })
    }

    fn cut(&mut self, id: u16) {
        for s in self.strands.iter_mut().filter(|s| s.0 == id) {
            s.1.cut.get_or_insert(0.0);
        }
    }

    fn lay(&mut self, l: &Layout, terr: &Terrain) {
        let up = |p: &Spot2| {
            let (x, z) = (l.mid[0] + p[0] as f32 * 0.1, l.mid[1] + p[1] as f32 * 0.1);
            [x, terr.height(x, z), z]
        };
        let spots: Vec<Spot> = l.things.iter().map(|t| Spot { kind: t.0.min(field::KINDS as u8 - 1), side: t.1 & 1, at: up(&t.2), yaw: t.3 as f32 / 10_000.0 }).collect();
        let ways = l
            .ways
            .iter()
            .map(|w| {
                let mut way = Way::new(w.0.iter().map(up).collect());
                way.cover = w.1.iter().map(|c| *c as f32 * 0.1).collect();
                way
            })
            .collect();
        let f = Field { mid: l.mid, yaw: l.yaw, spots, ways, starts: [0, 1].map(|s| l.starts[s].iter().map(up).collect()) };
        let mut n = [[0usize; field::KINDS]; 2];
        self.things = f
            .spots
            .iter()
            .map(|s| {
                let k = &mut n[s.side as usize][s.kind as usize];
                let way = Field::way_of(s.side, *k, s.kind);
                *k += 1;
                Seen {
                    kind: s.kind, side: s.side, way, at: s.at.into(), yaw: s.yaw, pitch: 0.0, bits: 0, s: 0.0, v: 0.0, t: 0, shown: 0.0,
                    lock: 0, aim: (0.0, 0.0), wreck: None, known: false,
                }
            })
            .collect();
        (self.field, self.epoch, self.dressed) = (Some(f), l.epoch, false);
        self.scene = std::mem::take(&mut self.scene).empty();
        self.strands.clear();
    }

    fn told(&mut self, m: S2C, mp: &NetClient, d: &Drone, out: &mut Do) {
        let ours = |s: u8| s == self.side;
        match m {
            S2C::Things { t, list } => {
                for (i, bits, s, v, lock) in list {
                    let Some(o) = self.things.get_mut(i as usize) else { continue };
                    let back = bits & !o.bits & rules::T_ALIVE != 0;
                    (o.bits, o.s, o.v, o.t, o.lock) = (bits, s as f32 * 0.1, v as f32 * 0.1, t, lock);
                    o.known |= o.is(rules::T_MARKED) || o.side == self.side;
                    if back {
                        (o.wreck, o.shown) = (None, o.s);
                        o.known = o.side == self.side;
                    }
                }
            }
            S2C::Front { line, supply, pushed, won } => {
                (self.line, self.supply, self.pushed, self.won) = (line as f32 * 0.1, supply, pushed, won);
            }
            S2C::Go { id, kind, why } if id == mp.id => {
                if self.asked.is_some_and(|a| a.0 == kind) {
                    self.why = why;
                    if why == rules::GO {
                        (self.have, self.fibre) = (Some(kind), rules::FIBRE_M as u16);
                    }
                }
            }
            S2C::Link { link, jam, fibre, corners, hp } => {
                if corners > self.corners {
                    self.say(format!("FIBRE SNAGGED  {corners} OF {}", rules::CORNERS), hud::AMBER);
                }
                if hp < self.hp {
                    self.scene.shake = 0.3;
                }
                (self.link.0, self.jam.0, self.fibre, self.corners, self.hp) = (link as f32 / 100.0, jam as f32 / 100.0, fibre, corners, hp);
            }
            S2C::Down { id, by, why } => {
                self.cut(id);
                if id == mp.id && self.have.is_some() {
                    let flew = std::mem::take(&mut self.off);
                    self.have = None;
                    let text = match why {
                        rules::D_SHOT => "SHOT DOWN BY A GUN".to_string(),
                        rules::D_LINK => "LINK LOST".into(),
                        rules::D_FIBRE => "FIBRE BROKEN".into(),
                        rules::D_RAMMED => format!("TAKEN OUT BY {}", mp.name_of(by)),
                        rules::D_HOME => {
                            self.say("SCOUT BACK HOME", hud::GREEN);
                            out.place = true;
                            return;
                        }
                        _ => String::new(),
                    };
                    if flew && d.crash_t <= 0.0 {
                        out.fell = Some(Fell { text, rammed: why == rules::D_RAMMED });
                    }
                } else if by == mp.id && why == rules::D_RAMMED {
                    self.say(format!("+3   {} TAKEN OUT", mp.name_of(id)), hud::GREEN);
                }
            }
            S2C::Event { what, who, whom, n, .. } => {
                let kind = (n as usize).min(field::KINDS - 1);
                let Some(o) = self.things.get_mut(whom as usize) else { return };
                match what {
                    E_BROKEN => {
                        o.wreck = Some((o.at, o.yaw, self.time));
                        o.bits &= !rules::T_ALIVE;
                        let m = rules::PUSH[kind];
                        let own = ours(o.side);
                        if who == mp.id {
                            let t = if m > 0.0 { format!("{} DESTROYED   +{m:.0} m", hud::NAMES[kind]) } else { "THAT WAS A DECOY".into() };
                            self.say(t, if m > 0.0 { hud::GREEN } else { hud::AMBER });
                        } else if m > 0.0 && own {
                            self.say(format!("{} LOST   -{m:.0} m", hud::NAMES[kind]), hud::RED);
                        } else if m > 0.0 {
                            self.say(format!("{}: {}   +{m:.0} m", mp.name_of(who), hud::NAMES[kind]), hud::GREEN);
                        }
                        if m > 0.0 {
                            self.snd.play(if own { Snd::Loss } else { Snd::Gain }, self.vol * 0.5);
                        }
                    }
                    E_ARRIVED => {
                        o.bits &= !rules::T_ALIVE;
                        let own = ours(o.side);
                        let t = match (kind as u8 == field::TRUCK, own) {
                            (true, true) => "SUPPLY HAS ARRIVED",
                            (true, false) => return,
                            (_, true) => "OUR CARRIER IS AT THE LINE   +5 m",
                            _ => "THEIR CARRIER IS AT THE LINE   -5 m",
                        };
                        self.say(t, if own { hud::GREEN } else { hud::RED });
                    }
                    E_MARKED => {
                        o.known = true;
                        self.snd.play(Snd::Mark, self.vol * 0.4);
                        if who == mp.id {
                            self.say(format!("{} MARKED   +1", hud::NAMES[kind]), hud::GREEN);
                        }
                    }
                    _ => {}
                }
            }
            S2C::Blasted { mask, pilots, why } => {
                if why == B_HELD {
                    self.say("HELD BY THE NET - IT IS OPEN NOW, OR COME FROM BEHIND", hud::AMBER);
                } else if why == B_NOT_COUNTED || why == B_NOT_THERE {
                    self.say("NOT COUNTED BY THE SERVER", hud::GREY);
                } else if mask == 0 && pilots == 0 && why == B_COUNTED {
                    self.say("NOTHING HIT", hud::GREY);
                }
            }
            _ => {}
        }
    }

    /// One frame: news, the wish for a drone, vehicles on their ways.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, mp: &mut NetClient, d: &Drone, k: Keys, terr: &Terrain, obstacles: &mut Vec<Obstacle>, fx: &mut pvp::Pvp, dt: f32, vol: f32) -> Do {
        let mut out = Do::default();
        self.vol = vol;
        self.time += dt;
        self.note.2 -= dt;
        self.placed += dt;
        if let Some(l) = mp.mini.layout.as_ref().filter(|l| l.epoch == mp.epoch && mp.is_ready() && (self.field.is_none() || l.epoch != self.epoch)).cloned() {
            self.lay(&l, terr);
            self.scene.build(self.field.as_ref().unwrap(), terr);
            out.place = true;
        }
        if let Some(s) = mp.mini.scores.iter().find(|t| t.id == mp.id).map(|t| t.side & 1).filter(|s| *s != self.side) {
            if self.spawn.is_some_and(|p| p.2 != s) && self.field.is_some() {
                self.say(format!("YOU ARE ON {}'S SIDE", hud::SIDES[s as usize]), TEAM[s as usize]);
            }
            self.side = s;
            out.place |= !self.off && d.crash_t <= 0.0;
        }
        for m in std::mem::take(&mut mp.mini.news) {
            self.told(m, mp, d, &mut out);
        }
        mp.mini.tints = mp.mini.scores.iter().map(|t| (t.id, TEAM[t.side as usize & 1])).collect();
        // names of the other side only from near
        let side = self.side;
        let foes: Vec<u16> = mp.mini.scores.iter().filter(|t| t.side != side).map(|t| t.id).collect();
        mp.mini.far = foes.iter().copied().filter(|i| mp.peers.get(i).and_then(|p| p.now).is_some_and(|n| n.pos.distance(d.pos) > 60.0)).collect();
        if self.field.is_none() {
            return out;
        }
        if !self.dressed {
            self.dressed = true;
            self.scene.dress(self.field.as_ref().unwrap(), terr, obstacles);
            out.trees = true;
        }
        self.wish(mp, d, k, dt);
        self.drive(mp, d, terr, dt);
        // the gun that aims at this drone
        let mine = self.off && self.things.iter().any(|t| t.is(rules::T_ALIVE) && t.is(rules::T_LOCK) && t.lock == mp.id);
        self.lock_t = if mine { self.lock_t + dt } else { 0.0 };
        if mine && (self.lock_t % 0.5) < dt {
            self.snd.play(Snd::Lock, vol * 0.55);
        }
        for m in std::mem::take(&mut mp.fight) {
            let S2C::Shots(l) = m else { continue };
            for (who, a, b) in l {
                let (a, b): (Vec3, Vec3) = (a.into(), b.into());
                let at_me = self.off && b.distance(d.pos) < 2.5;
                fx.tracer(a, b, Color::new(1.0, 0.72, 0.3, 1.0), at_me);
                fx.bang(0.3 * (1.0 - a.distance(d.pos) / 260.0).max(0.0) * vol);
                if at_me {
                    fx.shot_at(a);
                }
                if let Some(t) = self.things.get_mut(who.wrapping_sub(rules::THING) as usize) {
                    self.scene.flash(t.at + Vec3::Y * 2.0 + (b - a).normalize_or(Vec3::Y) * 1.9);
                }
            }
        }
        fx.effects(dt);
        for (v, to) in [(&mut self.link, 5.0), (&mut self.jam, 6.0)] {
            v.1 += (v.0 - v.1) * (to * dt).min(1.0);
        }
        self.shown_line += (self.line - self.shown_line) * (2.0 * dt).min(1.0);
        let bad = self.radio().map_or(0.0, |l| (0.5 - l).max(0.0) * 2.0);
        self.snd.hiss(if d.crash_t > 0.0 { 0.0 } else { bad * 0.35 * vol });
        self.pull(mp, d, terr, dt);
        self.scene.step(&self.things, self.time, dt);
        out
    }

    /// Which drone it shall be, and has the server given it out?
    fn wish(&mut self, mp: &NetClient, d: &Drone, k: Keys, dt: f32) {
        let ready = d.crash_t <= 0.0 && !self.off;
        if !ready {
            return;
        }
        self.rolled = if k.idle && k.roll.abs() > 0.7 { self.rolled + dt } else { 0.0 };
        let stick = self.rolled >= 0.25 && self.rolled - dt < 0.25;
        if let Some(p) = k.pick.filter(|p| self.offers(d.class, *p)) {
            self.want = p;
        } else if k.next || stick && k.roll > 0.0 {
            self.want = self.next_kind(d.class, 1);
        } else if stick {
            self.want = self.next_kind(d.class, 3);
        }
        if !self.offers(d.class, self.want) || self.why == rules::GO_NONE {
            (self.want, self.why) = (rules::RADIO, 0);
        }
        let t = mp.seconds();
        // its first pose there has to be with the server
        let due = self.placed > 0.2 && self.have != Some(self.want) && self.asked.is_none_or(|a| a.0 != self.want || t - a.1 > ASK_AGAIN);
        if due && mp.online() && self.spawn.is_some() {
            if self.have.is_some() {
                self.have = None;
            }
            self.asked = Some((self.want, t));
            mp.send_mini(C2S::Launch(self.want));
        }
        if self.have.is_some() && !self.holds(mp) && self.spawn.is_some_and(|s| s.0.distance(d.pos) > ON_IT) {
            self.off = true;
        }
    }

    fn drive(&mut self, mp: &NetClient, d: &Drone, terr: &Terrain, dt: f32) {
        let Some(f) = &self.field else { return };
        let now = mp.moment().0;
        for o in &mut self.things {
            if field::drives(o.kind) && o.is(rules::T_ALIVE) {
                let ago = (now.wrapping_sub(o.t) as i32 as f32 / 1000.0).clamp(0.0, 1.6);
                let s = o.s + o.v * ago;
                o.shown += o.v * dt;
                o.shown = if (s - o.shown).abs() > 12.0 { s } else { o.shown + (s - o.shown) * (3.0 * dt).min(1.0) };
                let way = &f.ways[o.way.min(f.ways.len() - 1)];
                let (at, yaw) = way.at(o.shown);
                let turn = (yaw - o.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                o.yaw += turn * if turn.abs() > 2.0 { 1.0 } else { (3.5 * dt).min(1.0) };
                let ahead = Quat::from_rotation_y(o.yaw) * Vec3::NEG_Z * 2.2;
                let h = |k: f32| terr.height(at[0] + ahead.x * k, at[2] + ahead.z * k);
                let (a, b) = (h(1.0), h(-1.0));
                let to = vec3(at[0], ((a + b) * 0.5).max(h(0.0) - 0.15), at[2]);
                // over the steps of a map of blocks it rolls
                let y = if (to.y - o.at.y).abs() > 3.0 { to.y } else { o.at.y + (to.y - o.at.y) * (6.0 * dt).min(1.0) };
                o.at = to.with_y(y);
                o.pitch += ((a - b).atan2(4.4).clamp(-0.5, 0.5) - o.pitch) * (5.0 * dt).min(1.0);
            }
            if o.kind == field::GUN {
                let eye = o.at + Vec3::Y * 2.0;
                let prey = if o.lock == mp.id { Some(d.pos) } else { mp.peers.get(&o.lock).and_then(|p| p.now).map(|n| n.pos) };
                let (yaw, pitch) = match prey.filter(|_| o.is(rules::T_LOCK)) {
                    Some(p) => {
                        let v = p - eye;
                        ((-v.x).atan2(-v.z) - o.yaw, v.y.atan2(v.x.hypot(v.z)))
                    }
                    // it looks around
                    None => ((self.time * 0.3 + o.at.x).sin() * 1.1, 0.35),
                };
                let turn = (yaw - o.aim.0 + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                o.aim.0 += turn * (7.0 * dt).min(1.0);
                o.aim.1 += (pitch - o.aim.1) * (7.0 * dt).min(1.0);
            }
        }
    }

    /// Fibres grow behind their drones and sink to the ground.
    fn pull(&mut self, mp: &NetClient, d: &Drone, terr: &Terrain, dt: f32) {
        let mut heads: Vec<(u16, Vec3)> = Vec::new();
        if self.have == Some(rules::FIBRE) && self.off && d.crash_t <= 0.0 {
            heads.push((mp.id, d.pos - Vec3::Y * 0.08));
        }
        for t in mp.mini.scores.iter().filter(|t| t.value == rules::FIBRE as u16 + 1 && t.id != mp.id) {
            if let Some(n) = mp.peers.get(&t.id).and_then(|p| p.now).filter(|n| n.flags & (F_CRASHED | F_ON_PAD) == 0) {
                heads.push((t.id, n.pos));
            }
        }
        for s in &mut self.strands {
            if s.1.cut.is_none() && !heads.iter().any(|h| h.0 == s.0) {
                s.1.cut = Some(0.0);
            }
            if let Some(c) = &mut s.1.cut {
                *c += dt;
            }
            for (p, low) in &mut s.1.pts {
                p.y = (p.y - 1.6 * dt).max(*low).min(p.y);
            }
        }
        self.strands.retain(|s| s.1.cut.is_none_or(|c| c < 25.0));
        while self.strands.len() > 24 {
            self.strands.remove(0);
        }
        let low = |p: Vec3| terr.height(p.x, p.z) + 0.05;
        for (id, p) in heads {
            match self.strands.iter_mut().find(|s| s.0 == id && s.1.cut.is_none()) {
                Some((_, s)) => {
                    let end = s.pts.last().map_or(Vec3::MAX, |e| e.0);
                    let far = p.distance(end.with_y(p.y.min(end.y + 4.0)));
                    if far > 60.0 {
                        s.cut = Some(0.0);
                    } else if far > STEP {
                        s.pts.push((p, low(p).min(p.y)));
                    }
                }
                None => self.strands.push((id, Strand { pts: vec![(p, low(p).min(p.y))], cut: None })),
            }
        }
    }

    /// Does this drone run into something that ends its flight: an enemy, a
    /// thing, a net? Only since the last call.
    pub fn hits(&mut self, d: &Drone, mp: &NetClient) -> bool {
        let from = std::mem::replace(&mut self.last, d.pos);
        if !self.off || d.crash_t > 0.0 || from.distance(d.pos) > 15.0 {
            return false;
        }
        if self.things.iter().any(|t| t.stops(from, d.pos)) {
            return true;
        }
        let near = if self.have == Some(rules::INTERCEPTOR) { rules::CATCH_WIDE - 1.5 } else { 2.4 };
        self.charged() && mp.mini.scores.iter().filter(|t| t.side != self.side).any(|t| {
            mp.peers.get(&t.id).and_then(|p| p.now).is_some_and(|n| n.flags & (F_CRASHED | F_ON_PAD) == 0 && closest(from, d.pos, n.pos) < near)
        })
    }

    /// Dev hook BOSCO_CAM=front:<n>: what a picture of this thing is taken from.
    pub fn view(&self, n: usize) -> Option<(Vec3, Vec3)> {
        let t = self.things.get(n)?;
        Some((t.at + Quat::from_rotation_y(t.yaw) * vec3(8.0, 4.5, -11.0), t.at + Vec3::Y))
    }

    pub fn draw(&mut self, mp: &NetClient, eye: Vec3, sees: impl Fn(Vec3, f32) -> bool) {
        if self.field.is_some() {
            self.scene.draw(&self.things, self.time, eye, &sees);
            self.scene.fibres(self.strands.iter().map(|s| (s.1.pts.as_slice(), s.1.cut.is_none().then(|| mp.peers.get(&s.0).and_then(|p| p.now).map(|n| n.pos)).flatten())), eye, &sees);
        }
    }
}

/// From a way between two points to a third.
fn closest(a: Vec3, b: Vec3, p: Vec3) -> f32 {
    let d = b - a;
    let k = ((p - a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
    (a + d * k).distance(p)
}
