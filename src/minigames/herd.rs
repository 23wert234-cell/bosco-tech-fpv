//! GOAT HERDING: the server's goats, shown a moment late so that they walk
//! evenly.
use super::super::*;
use super::geo::*;
use super::rules::arena::*;
use super::{arena::PEN_COL, models::Models, sound::Snd, Flyer, Hud, Stage, GREEN};
use crate::net::{proto::*, NetClient};
use ::std::collections::VecDeque;

/// The herd told at a moment, s.
type Told = (f64, Vec<GoatMsg>);

#[derive(Clone, Copy, Default)]
pub struct Goat {
    pub at: Vec3,
    yaw: f32,
    v: f32,
    /// phase of its steps
    gait: f32,
    run: f32,
    graze: f32,
    pub home: bool,
}

#[derive(Default)]
pub struct View {
    told: VecDeque<Told>,
    pub goats: Vec<Goat>,
    /// how late the news were lately, s
    age: f64,
    late: f64,
    bleat: f32,
    clock: f32,
}

fn place(g: &GoatMsg) -> Vec3 {
    vec3(g.x as f32 / 100.0, 0.0, g.z as f32 / 100.0)
}

/// From `a` to `b` by the shorter way.
fn turn(a: f32, b: f32, k: f32) -> f32 {
    use ::std::f32::consts::{PI, TAU};
    a + ((b - a + PI).rem_euclid(TAU) - PI) * k
}

impl View {
    pub fn step(&mut self, st: &mut Stage, mp: &NetClient, me: Flyer, news: &[S2C], dt: f32) {
        let now = mp.local(mp.moment().0);
        self.clock += dt;
        for m in news {
            match m {
                S2C::Goats { t, list } => {
                    let at = mp.local(*t);
                    self.age = self.age.max((now - at).clamp(0.0, 0.5));
                    if self.told.back().is_none_or(|b| b.0 < at) {
                        self.told.push_back((at, list.clone()));
                    }
                }
                S2C::Event { what: E_GOAT, who, whom, at, n } => {
                    let at = Vec3::from(*at);
                    let col = PEN_COL[*whom as usize % 8];
                    st.confetti(at + Vec3::Y, 14, 4.0, &[col, WHITE]);
                    let near = 1.0 - at.distance(me.pos) / 130.0;
                    if *who == mp.id {
                        st.play(Snd::Ding, 0.6);
                        st.play(Snd::Bleat, 0.4);
                        let t = if *n > 1 { format!("{n} GOATS IN ONE DRIVE") } else { "A GOAT IS HOME".into() };
                        st.say(t, GREEN);
                    } else {
                        st.play(Snd::Bleat, 0.4 * near);
                    }
                }
                _ => {}
            }
        }
        // ten a second, and later on a bad line
        self.age -= 0.02 * dt as f64;
        let want = (self.age + 0.11).clamp(0.12, 0.6);
        self.late = if self.late == 0.0 { want } else { self.late + (want - self.late).clamp(-0.05 * dt as f64, 0.2 * dt as f64) };
        let t = now - self.late;
        while self.told.len() > 2 && self.told[1].0 <= t {
            self.told.pop_front();
        }
        let (Some(a), b) = (self.told.front(), self.told.get(1).or(self.told.front()).unwrap_or(&(0.0, Vec::new())).clone()) else { return };
        let u = if b.0 > a.0 { ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) as f32 } else { 0.0 };
        self.goats.resize(b.1.len(), Goat::default());
        for (i, g) in self.goats.iter_mut().enumerate() {
            let to = &b.1[i];
            // new ones, and those that come back to the middle, appear there
            let from = a.1.get(i).filter(|f| place(f).distance(place(to)) < 5.0).unwrap_or(to);
            let at = place(from).lerp(place(to), u);
            let yaw = |g: &GoatMsg| g.yaw as f32 / 256.0 * std::f32::consts::TAU;
            let moved = at.distance(g.at);
            let v = if moved > 3.0 { 0.0 } else { moved / dt.max(1e-3) };
            g.v += (v - g.v) * (dt * 8.0).min(1.0);
            (g.at, g.yaw, g.home) = (at, turn(yaw(from), yaw(to), u), to.state == 2);
            g.run = (g.v / 6.5).min(1.0);
            g.gait = (g.gait + g.v * dt * (3.6 - 1.6 * g.run)) % 1000.0;
            // left alone it eats
            let eats = g.v < 0.15 && (self.clock * 0.13 + i as f32 * 1.7).sin() > -0.4;
            g.graze += (eats as u8 as f32 - g.graze) * (dt * 2.5).min(1.0);
        }
        // one of those that run complains now and then
        self.bleat -= dt;
        if self.bleat < 0.0 {
            self.bleat = 1.5 + 2.5 * st.rnd().abs();
            let near = self.goats.iter().filter(|g| g.run > 0.5).map(|g| g.at.distance(me.pos)).fold(f32::MAX, f32::min);
            st.play(Snd::Bleat, 0.35 * (1.0 - near / 45.0));
        }
        if let Some(g) = self.goats.iter().filter(|g| g.run > 0.6).nth((st.rnd().abs() * 8.0) as usize) {
            if st.rnd() > 1.0 - 14.0 * dt {
                st.puff(g.at + Vec3::Y * 0.1, Vec3::Y * 0.4, 0.9, (0.15, 0.7), Color::new(0.62, 0.54, 0.42, 0.30));
            }
        }
    }

    pub fn draw(&self, m: &Models, s: &mut Geo, g: &mut Geo, eye: Vec3, ground: &impl Fn(Vec3) -> f32, sees: &impl Fn(Vec3, f32) -> bool) {
        for (i, x) in self.goats.iter().enumerate() {
            if !sees(x.at + Vec3::Y * 0.7, 1.4) {
                continue;
            }
            let at = x.at + Vec3::Y * ground(x.at);
            m.put_goat(s, i, at, x.yaw, x.gait, x.run, x.graze, eye.distance(at) > 28.0);
            g.disc(at + Vec3::Y * 0.05, Vec3::Y, 0.85, Color::new(0.0, 0.0, 0.0, 0.42), Color::new(0.0, 0.0, 0.0, 0.0));
        }
    }

    pub fn hud(&self, hud: &Hud, pens: &Pens, side: u8) {
        let (s, c) = pen_angle(side).sin_cos();
        let col = PEN_COL[side as usize % 8];
        hud.pointer(vec3(s * pens.near, 6.4, c * pens.near), "YOUR PEN", col);
        // the nearest one that is still out, if none is near
        let out = self.goats.iter().filter(|g| !g.home);
        if let Some(g) = out.min_by(|a, b| a.at.distance_squared(hud.me).total_cmp(&b.at.distance_squared(hud.me))) {
            if hud.spot(g.at).is_none() || g.at.distance(hud.me) > 40.0 {
                hud.pointer(g.at + Vec3::Y * 1.6, "GOAT", WHITE);
            }
        }
        let n = self.goats.iter().filter(|g| !g.home).count();
        hud.center(&format!("{n} GOATS OUTSIDE"), hud.h * 0.655, 16.0, WHITE);
    }
}
