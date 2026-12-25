//! RIBBON CUTTING: the ribbons behind everybody, and who flies through them.
use super::super::*;
use super::geo::*;
use super::rules::{GROW, HEAL_MS, RIBBON, SHORTEST};
use super::{between, sound::Snd, Flyer, Hud, Stage, AMBER, GREEN, RED};
use crate::net::{proto::*, NetClient};
use ::std::collections::{BTreeMap, VecDeque};

/// one flies through it within this, m
const REACH: f32 = 0.9;
const SAFE_S: f32 = 3.0;

#[derive(Default)]
pub struct Rib {
    /// newest last, half a metre apart
    path: VecDeque<Vec3>,
    pub at: Vec3,
    pub vel: Vec3,
    pub len: f32,
    heal: f32,
    /// s until it can be cut
    pub safe: f32,
    jump: u8,
    pub up: bool,
    /// cut a moment ago: the server says next how much is left
    cut: bool,
    /// no second cut at once
    wait: f32,
}

/// What was cut off sails down.
struct Loose {
    pts: Vec<Vec3>,
    age: f32,
    col: Color,
}

#[derive(Default)]
pub struct Ribbons {
    pub all: BTreeMap<u16, Rib>,
    loose: Vec<Loose>,
    last: Option<Vec3>,
    clock: f32,
}

pub fn color(id: u16) -> Color {
    super::arena::PEN_COL[id as usize % 8]
}

impl Rib {
    /// From the aircraft backwards, as long as it is.
    pub fn points(&self) -> Vec<Vec3> {
        let mut out = vec![self.at];
        let mut left = self.len;
        for &p in self.path.iter().rev() {
            let q = *out.last().unwrap();
            let l = p.distance(q);
            if l < 1e-3 {
                continue;
            }
            if l >= left {
                out.push(q + (p - q) * (left / l));
                break;
            }
            left -= l;
            out.push(p);
        }
        out
    }

    pub fn free(&self) -> bool {
        self.safe <= 0.0 && self.len >= SHORTEST
    }

    fn step(&mut self, f: &Flyer, dt: f32) {
        let leap = self.jump != f.jump || self.at.distance(f.pos) > 6.0 + 90.0 * dt;
        if leap || !f.up || !self.up {
            self.path.clear();
            (self.len, self.heal, self.safe) = (0.0, 0.0, SAFE_S);
        }
        (self.jump, self.up, self.at, self.vel) = (f.jump, f.up, f.pos, f.vel);
        self.wait -= dt;
        if !f.up {
            return;
        }
        self.safe -= dt;
        self.heal -= dt;
        if self.heal <= 0.0 {
            self.len = (self.len + GROW * dt).min(RIBBON);
        }
        if self.path.back().is_none_or(|p| p.distance(f.pos) > 0.5) {
            self.path.push_back(f.pos);
            if self.path.len() > 56 {
                self.path.pop_front();
            }
        }
    }
}

impl Ribbons {
    /// A bot sent word of a cut: no second one at once.
    pub fn wait(&mut self, victim: u16) {
        if let Some(r) = self.all.get_mut(&victim) {
            r.wait = 0.3;
        }
    }

    /// Set down elsewhere.
    pub fn leap(&mut self, id: u16) {
        self.all.remove(&id);
        self.last = None;
    }

    /// Whose ribbon is on the way from `a` to `b`, and where. The same for a
    /// pilot and for a bot.
    pub fn crossed(&self, me: u16, a: Vec3, b: Vec3) -> Option<(u16, Vec3)> {
        let near = self.all.iter().filter(|(id, r)| **id != me && r.up && r.free() && r.wait <= 0.0 && r.at.distance(b) < RIBBON + 8.0);
        near.flat_map(|(&id, r)| {
            let pts = r.points();
            // not right behind the rotors
            let from = pts.iter().position(|p| p.distance(r.at) > 1.2).unwrap_or(pts.len());
            pts[from..].windows(2).map(|w| between(a, b, w[0], w[1])).filter(|x| x.0 < REACH).map(|x| (id, x.1)).collect::<Vec<_>>()
        })
        .next()
    }

    pub fn step(&mut self, st: &mut Stage, mp: &NetClient, me: Flyer, others: &[Flyer], news: &[S2C], dt: f32) {
        self.clock += dt;
        self.all.retain(|id, _| *id == me.id || others.iter().any(|o| o.id == *id));
        for f in others.iter().chain([&me]) {
            self.all.entry(f.id).or_default().step(f, dt);
        }
        for m in news {
            match m {
                S2C::Event { what: E_CUT, who, whom, at, n } => {
                    let at = Vec3::from(*at);
                    if let Some(r) = self.all.get_mut(whom) {
                        // all behind the place comes down
                        let pts = r.points();
                        let i = (0..pts.len()).min_by(|&a, &b| pts[a].distance(at).total_cmp(&pts[b].distance(at))).unwrap_or(0);
                        self.loose.push(Loose { pts: pts[i..].to_vec(), age: 0.0, col: color(*whom) });
                        (r.len, r.heal, r.cut, r.wait) = (pts[..=i].windows(2).map(|w| w[0].distance(w[1])).sum(), HEAL_MS as f32 / 1000.0, true, 1.0);
                    }
                    st.confetti(at, 16, 4.0, &[color(*whom), WHITE]);
                    let near = 1.0 - at.distance(me.pos) / 120.0;
                    if *who == mp.id {
                        st.play(Snd::Snip, 0.9);
                        st.play(Snd::Ding, 0.5);
                        let t = if *n > 1 { format!("{n} IN A ROW") } else { "CUT!".into() };
                        st.say(format!("{t}  -  {}", mp.name_of(*whom)), GREEN);
                    } else if *whom == mp.id {
                        st.play(Snd::Snip, 0.8);
                        st.say(format!("{} CUT YOUR RIBBON", mp.name_of(*who)), RED);
                    } else {
                        st.play(Snd::Snip, 0.4 * near);
                    }
                }
                S2C::Scores(l) => {
                    for t in l {
                        if let Some(r) = self.all.get_mut(&t.id) {
                            let told = t.value as f32 / 10.0;
                            // ours runs on by itself; only a real difference counts
                            if std::mem::take(&mut r.cut) || (r.len - told).abs() > 4.0 && r.up {
                                r.len = told;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if me.up {
            if let Some(a) = self.last.filter(|a| a.distance(me.pos) < 8.0) {
                if let Some((victim, at)) = self.crossed(me.id, a, me.pos) {
                    mp.send_mini(C2S::Cut { t: mp.moment().0, victim, seen: mp.seen(victim), at: at.into() });
                    self.all.get_mut(&victim).unwrap().wait = 0.3;
                }
            }
        }
        self.last = me.up.then_some(me.pos);
        for l in &mut self.loose {
            l.age += dt;
            for (i, p) in l.pts.iter_mut().enumerate() {
                let sway = vec3((self.clock * 3.0 + i as f32 * 0.5).sin(), 0.0, (self.clock * 2.3 + i as f32 * 0.4).cos());
                *p += (sway * 0.7 - Vec3::Y * 2.2) * dt;
                p.y = p.y.max(0.05);
            }
        }
        self.loose.retain(|l| l.age < 4.0);
    }

    pub fn draw(&self, s: &mut Geo, g: &mut Geo, eye: Vec3, sees: &impl Fn(Vec3, f32) -> bool) {
        for (&id, r) in &self.all {
            if r.len < 0.5 || !r.up || !sees(r.at, RIBBON + 1.0) {
                continue;
            }
            // pale as long as nobody can cut it
            let free = r.free();
            let col = if free { color(id) } else { mul(color(id), 0.8) };
            strip(if free { s } else { g }, &r.points(), if free { col } else { fade(col, 0.45) }, self.clock + id as f32, eye);
        }
        for l in &self.loose {
            if l.pts.len() > 1 && sees(l.pts[0], RIBBON) {
                strip(g, &l.pts, fade(l.col, (4.0 - l.age).min(1.0)), self.clock * 0.5, eye);
            }
        }
    }

    pub fn hud(&self, hud: &Hud, me: u16) {
        // the nearest one that can be cut
        let free = self.all.iter().filter(|(id, r)| **id != me && r.up && r.free());
        let near = free.min_by(|a, b| a.1.at.distance(hud.me).total_cmp(&b.1.at.distance(hud.me)));
        if let Some((&id, r)) = near {
            let pts = r.points();
            hud.pointer(pts[pts.len() / 2] + Vec3::Y * 0.4, "RIBBON", color(id));
        }
        if let Some(r) = self.all.get(&me) {
            let (w, x, y) = (180.0, hud.w * 0.5 - 90.0, hud.h * 0.655);
            let col = if r.free() { color(me) } else { AMBER };
            pvp::bar(x, y, w, 7.0, r.len / RIBBON, col);
            let t = if r.up && r.safe > 0.0 { "SAFE FOR A MOMENT".into() } else { format!("YOUR RIBBON  {:.0} m", r.len) };
            hud.center(&t, y - 6.0, 15.0, col);
        }
    }
}

/// Cloth that flutters more the further back it is.
fn strip(g: &mut Geo, pts: &[Vec3], col: Color, t: f32, eye: Vec3) {
    let first = g.v.len();
    if first + pts.len() * 2 > 64_000 {
        return;
    }
    let mut s = 0.0f32;
    for (i, &p) in pts.iter().enumerate() {
        let (a, b) = (pts[i.saturating_sub(1)], pts[(i + 1).min(pts.len() - 1)]);
        s += p.distance(a);
        let along = (a - b).normalize_or(Vec3::Z);
        let side = along.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = side.cross(along);
        let loose = (s / 6.0).min(1.0);
        let q = p + up * (s * 1.3 - t * 9.0).sin() * 0.16 * loose + side * (s * 0.9 - t * 7.0).sin() * 0.20 * loose;
        let (sn, cs) = ((s * 0.8 - t * 5.0).sin() * 0.9 * loose).sin_cos();
        let wide = side * cs + up * sn;
        // still to be seen from afar
        let half = 0.17f32.max(0.0014 * eye.distance(q));
        let mut n = wide.cross(along);
        if n.dot(eye - q) < 0.0 {
            n = -n;
        }
        let c = Color { a: col.a, ..mul(col, if (s * 0.8) as i32 % 2 == 0 { 1.0 } else { 0.86 }) };
        g.vert(q + wide * half, Vec2::ZERO, c, n, 0.6);
        g.vert(q - wide * half, Vec2::ZERO, c, n, 0.6);
        if i > 0 {
            let k = (first + i * 2) as u16;
            g.i.extend([k - 2, k - 1, k + 1, k - 2, k + 1, k]);
        }
    }
}
