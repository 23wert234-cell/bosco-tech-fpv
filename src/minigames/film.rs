//! DRIFT CHASE and DIRT BIKES: the vehicles, and what the camera has of them.
//! What is shown as the worth of a picture is worked out like on the server.
use super::super::*;
use super::geo::*;
use super::rules::{arena::*, film::*, steady, take_factor, LOST_MS};
use super::{models::Models, sound::Snd, Hud, Stage, AMBER, GREEN, GREY, RED};
use crate::net::{proto::*, NetClient};

#[derive(Default)]
pub struct View {
    pub rides: Vec<Ride>,
    /// wheels, rad
    roll: Vec<f32>,
    ms: i32,
    /// the vehicle in the picture, how good (0..1) and points a second
    got: Option<(usize, f32, f32)>,
    /// s of the take, s since the last picture
    take: f32,
    lost: f32,
    steady: f32,
    last: Option<[f32; 4]>,
    points: u16,
    smoke: f32,
}

/// Where a vehicle is and how it lies in the air.
fn pose(a: &Arena, r: &Ride) -> Mat4 {
    let at = Vec3::from(r.pos);
    let (mut yaw, mut pitch, mut roll) = (r.yaw + r.slide, r.pitch, r.lean);
    if let Some((u, wild)) = r.air {
        let k = (u * std::f32::consts::PI).sin();
        pitch *= 0.7;
        if a.game == BIKES {
            // the rear comes round and lies flat, and back before the landing
            yaw += wild * k * 0.75;
            roll += wild * k * 0.95;
        }
    }
    Mat4::from_rotation_translation(orient(yaw, pitch, 0.0) * Quat::from_rotation_z(roll), at)
}

impl View {
    /// Where all of them are now.
    pub fn drive(&mut self, a: &'static Arena, ms: i32) {
        let Some(c) = a.course() else { return };
        let dt = ms.wrapping_sub(self.ms).clamp(0, 200) as f32 / 1000.0;
        self.ms = ms;
        self.rides = (0..c.field.len()).map(|k| c.ride(k, ms)).collect();
        self.roll.resize(self.rides.len(), 0.0);
        for (w, r) in self.roll.iter_mut().zip(&self.rides) {
            *w = (*w + r.speed / 0.33 * dt) % std::f32::consts::TAU;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, st: &mut Stage, a: &'static Arena, mp: &NetClient, d: &Drone, tilt: usize, live: bool, news: &[S2C], dt: f32) {
        let Some(c) = a.course() else { return };
        for m in news {
            if let S2C::Scores(l) = m {
                self.points = l.iter().find(|t| t.id == mp.id).map_or(0, |t| t.value);
            }
        }
        let rot = d.rot.to_array();
        let deg = super::tilt_deg(d.class, tilt);
        self.got = picture(a.game, c, d.pos.into(), rot, deg, self.ms).filter(|_| live);
        if let Some(l) = self.last.filter(|_| dt > 1e-4) {
            let turn = super::rules::angle(l, rot) / dt;
            self.steady += (steady(turn) - self.steady) * (dt * 6.0).min(1.0);
        }
        self.last = Some(rot);
        if self.got.is_some() {
            (self.take, self.lost) = (self.take + dt, 0.0);
        } else {
            self.lost += dt;
            if self.lost > LOST_MS as f32 / 1000.0 {
                self.take = 0.0;
            }
        }
        // smoke of the tyres, dust of the track
        self.smoke -= dt;
        if self.smoke < 0.0 {
            self.smoke = 0.035;
            for r in &self.rides {
                let at = Vec3::from(r.pos);
                if r.air.is_some() || at.distance(d.pos) > 130.0 {
                    continue;
                }
                let q = Quat::from_rotation_y(r.yaw + r.slide);
                let go = Quat::from_rotation_y(r.yaw) * Vec3::NEG_Z * r.speed * 0.18;
                if a.game == DRIFT {
                    let k = ((r.slide.abs() - 0.12) / 0.5).clamp(0.0, 1.0);
                    if k > 0.0 {
                        let side = if st.rnd() > 0.0 { 0.8 } else { -0.8 };
                        st.puff(at + q * vec3(side, 0.25, 1.4), go + Vec3::Y * 0.7, 1.7, (0.35, 2.4), Color::new(0.86, 0.87, 0.89, 0.12 + 0.30 * k));
                    }
                } else if st.rnd() > -0.2 {
                    st.puff(at + q * vec3(0.0, 0.15, 0.8), go + Vec3::Y * 0.9, 1.3, (0.2, 1.4), Color::new(0.68, 0.53, 0.37, 0.34));
                }
            }
        }
        let near = self.rides.iter().map(|r| Vec3::from(r.pos).distance(d.pos)).fold(f32::MAX, f32::min);
        st.hum(if a.game == DRIFT { Snd::Car } else { Snd::Bike }, 0.55 * (1.0 / (1.0 + near / 9.0)).powf(1.3));
    }

    pub fn draw(&self, m: &Models, a: &Arena, s: &mut Geo, g: &mut Geo, eye: Vec3, ground: &impl Fn(Vec3) -> f32, sees: &impl Fn(Vec3, f32) -> bool) {
        for (k, r) in self.rides.iter().enumerate() {
            let at = Vec3::from(r.pos);
            if !sees(at + Vec3::Y, 3.0) {
                continue;
            }
            let lift = Mat4::from_translation(Vec3::Y * (ground(at) + 0.05));
            let far = eye.distance(at) > 45.0;
            let p = lift * pose(a, r);
            if a.game == DRIFT {
                // the front wheels point where it goes, the body leans out
                m.put_car(s, k, p, self.roll[k], -r.slide * 0.9 + r.bend * 2.6, (r.bend * r.speed * 0.10).clamp(-0.05, 0.05), far);
            } else {
                m.put_bike(s, k, p, self.roll[k], if r.air.is_some() { 1.0 } else { 0.3 }, far);
            }
            let q = Quat::from_rotation_y(r.yaw + r.slide);
            let long = if a.game == DRIFT { [-1.3, 0.0, 1.3].as_slice() } else { [-0.4, 0.4].as_slice() };
            let r0 = if a.game == DRIFT { 1.35 } else { 0.7 };
            if r.air.is_none() {
                for z in long {
                    let p = at + q * vec3(0.0, 0.0, *z) + Vec3::Y * (ground(at) + 0.10);
                    g.disc(p, Vec3::Y, r0, Color::new(0.0, 0.0, 0.0, 0.34), Color::new(0.0, 0.0, 0.0, 0.0));
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn hud(&self, hud: &Hud, a: &Arena, d: &Drone, cam: &Camera3D, fpv: bool) {
        let what = if a.game == DRIFT { "CAR" } else { "BIKE" };
        // where a picture counts: 90 degrees wide, whatever the screen shows
        if fpv {
            let k = 1.0 / (cam.fovy * 0.5).tan() * hud.h * 0.5;
            let half = vec2(FRAME.0 * k, FRAME.1 * k).min(vec2(hud.w * 0.5 - 14.0, hud.h * 0.5 - 14.0));
            let mid = vec2(hud.w, hud.h) * 0.5;
            let col = fade(if self.got.is_some() { GREEN } else { WHITE }, 0.75);
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let p = mid + half * vec2(x, y);
                for leg in [vec2(x * 34.0, 0.0), vec2(0.0, y * 34.0)] {
                    let q = p - leg;
                    if hud.free(Rect::new(p.x.min(q.x) - 2.0, p.y.min(q.y) - 2.0, leg.x.abs() + 4.0, leg.y.abs() + 4.0)) {
                        draw_line(p.x, p.y, q.x, q.y, 3.0, col);
                    }
                }
            }
        }
        let y = hud.h * 0.655;
        match self.got {
            Some((k, q, rate)) => {
                let r = &self.rides[k];
                if let Some(p) = hud.spot(middle(r).into()) {
                    draw_circle_lines(p.x, p.y, 16.0, 2.0, fade(GREEN, 0.8));
                }
                let good = q * steady_or(self.steady);
                pvp::bar(hud.w * 0.5 - 100.0, y, 200.0, 8.0, good, if good > 0.7 { GREEN } else if good > 0.35 { AMBER } else { RED });
                let now = rate * self.steady * take_factor(self.take);
                hud.center(&format!("REC  {:.0} s   x{:.1}   +{now:.0}/s", self.take, take_factor(self.take)), y - 8.0, 19.0, RED);
                let does = match r.air {
                    Some((_, w)) if w != 0.0 => "TRICK x4",
                    Some(_) => "JUMP x2.5",
                    None if a.game == DRIFT && r.slide.abs() > 0.35 => "DRIFT x1.5",
                    _ if Vec3::from(r.pos).distance(d.pos) > GOOD + 4.0 => "GET CLOSER",
                    _ if self.steady < 0.6 => "HOLD IT STEADY",
                    _ => "",
                };
                hud.center(does, y + 27.0, 17.0, AMBER);
            }
            None if self.take > 0.0 => {
                let left = (LOST_MS as f32 / 1000.0 - self.lost).max(0.0);
                hud.center(&format!("LOST IT  -  {left:.1} s TO GET IT BACK"), y - 8.0, 19.0, AMBER);
            }
            None => hud.center("NOTHING IN THE PICTURE", y - 8.0, 17.0, GREY),
        }
        if self.points > 0 {
            hud.center(&format!("THIS TAKE  {}", self.points), y + 46.0, 15.0, WHITE);
        }
        // the ones that can't be seen from here
        let near = self.rides.iter().min_by(|a, b| Vec3::from(a.pos).distance_squared(hud.me).total_cmp(&Vec3::from(b.pos).distance_squared(hud.me)));
        if let Some(r) = near.filter(|_| self.got.is_none()) {
            hud.pointer(Vec3::from(middle(r)) + Vec3::Y * 1.2, what, WHITE);
        }
    }
}

fn steady_or(s: f32) -> f32 {
    s.clamp(0.0, 1.0)
}
