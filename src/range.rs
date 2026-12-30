//! The gun on the DOGFIGHT LOADOUT page: the aircraft on the turntable fires
//! it at a target. Rate, heat, spread, hits, tracers and flash are those of
//! the fight (pvp.rs); only the way to the target is drawn shorter.
use super::*;

/// Metres to the target, and the class of the aircraft it stands for.
const FAR: f32 = 30.0;
const TARGET: usize = 5;
/// a metre as large as it is drawn there
const SCALE: f32 = 0.2;
/// the target on the turntable's scale
const AT: f32 = 0.95;
/// radius of every aircraft there (airframe::preview_fit)
const CRAFT: f32 = 0.175;
/// a hole in the target shows this long, s
const MARK: f32 = 1.6;

pub struct Range {
    fx: Pvp,
    arms: Option<Arms>,
    /// letting the guns cool down
    rest: bool,
    /// hits on the target, and how long ago
    marks: Vec<(Vec2, f32)>,
    /// nose down by the camera's tilt, as in flight: so the guns are level
    pose: Quat,
    lift: f32,
    /// the way it turns by itself
    back: bool,
}

impl Range {
    pub fn new() -> Range {
        let fx = Pvp { way: AT / SCALE / FAR, ..Pvp::silent() };
        Range { fx, arms: None, rest: false, marks: Vec::new(), pose: Quat::IDENTITY, lift: 0.0, back: false }
    }

    /// One frame. True when it is another gun than before.
    pub fn step(&mut self, arms: Arms, class: usize, tilt: usize, dt: f32) -> bool {
        let new = self.arms.is_some_and(|a| a[0] != arms[0]);
        if self.arms.replace(arms) != Some(arms) {
            // at once, with nothing left of the last one
            self.fx.guns = Guns::of(arms[0]);
            self.fx.tracers.clear();
            self.fx.parts.clear();
            self.marks.clear();
            self.rest = false;
        }
        let deg = tilt_deg(class, tilt).to_radians();
        self.pose = Quat::from_rotation_x(-deg);
        self.lift = CRAFT * deg.sin().abs() + 0.01;
        // fires until the next shot would lock the guns
        let heat = self.fx.guns.heat;
        self.rest = if self.rest { heat > UNJAM } else { heat + gun(arms[0]).heat >= 1.0 };
        if self.fx.guns.step(!self.rest, dt) {
            self.shoot(arms);
        }
        self.marks.iter_mut().for_each(|m| m.1 += dt);
        self.marks.retain(|m| m.1 < MARK);
        self.fx.effects(dt);
        new
    }

    fn shoot(&mut self, arms: Arms) {
        let (from, dir, up) = (Vec3::Y * self.lift / SCALE, Vec3::NEG_Z, self.pose * Vec3::Y);
        let there = from + dir * FAR;
        let mut ends = self.fx.volley(from, dir, up, |_| (gun(arms[0]).range, [(1, there, TARGET)].into_iter()));
        for (to, hit) in &mut ends {
            if hit.is_some() {
                self.marks.push((vec2(to.x, to.y - from.y) * SCALE, 0.0));
            }
            to.z *= self.fx.way;
        }
        self.fx.show_shot(from, dir, up, Vec3::ZERO, ends, tracer_color(arms[1], true), 1.0 / SCALE);
    }

    /// The turntable's own movement: to and fro behind the aircraft, where one
    /// sees the shots and the target. From elsewhere it finds back.
    pub fn sway(&mut self, yaw: f32, dt: f32) -> f32 {
        use ::std::f32::consts::{PI, TAU};
        let yaw = (yaw + PI).rem_euclid(TAU) - PI;
        let side = if yaw < 0.0 { -1.0 } else { 1.0 };
        let a = yaw.abs();
        self.back = if a > 1.0 { true } else if a < 0.45 { false } else { self.back };
        side * (a + dt * if self.back { -0.25 } else { 0.25 })
    }

    /// Eye and target of the page's camera for the turntable's angles.
    pub fn camera(&self, yaw: f32, pitch: f32, zoom: f32) -> (Vec3, Vec3) {
        // lower than for the aircraft alone, or the target hides behind the text
        let pitch = pitch * 0.6;
        // close up it looks at the aircraft, from farther away at both
        let mid = vec3(0.0, self.lift, -(0.08 + (zoom - 0.28) * 1.7).clamp(0.0, AT * 0.45));
        (mid + vec3(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()) * zoom * 2.5, mid)
    }

    /// Where the aircraft is, on a post from the stand at `low`.
    pub fn stand(&self, low: f32) -> Mat4 {
        draw_cylinder(vec3(0.0, low - 0.004, 0.0), 0.006, 0.006, self.lift - low, None, Color::new(0.30, 0.34, 0.40, 1.0));
        Mat4::from_rotation_translation(self.pose, Vec3::Y * self.lift)
    }

    pub fn draw(&self, eye: Vec3) {
        // what is behind comes first: the target or the shots
        let near = eye.z < -AT;
        if !near {
            self.draw_target();
        }
        unsafe { get_internal_gl() }.quad_gl.push_model_matrix(Mat4::from_scale(Vec3::splat(SCALE)));
        self.fx.draw(None, eye / SCALE, |_, _| true);
        unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
        if near {
            self.draw_target();
        }
    }

    /// Rings of light as large as what counts as a hit.
    fn draw_target(&self) {
        const SEG: usize = 40;
        let mut m = Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None };
        let mut ring = |c: Vec2, r: f32, wide: f32, seg: usize, col: Color| {
            let first = m.vertices.len() as u16;
            for k in 0..=seg {
                let v = Vec2::from_angle(k as f32 / seg as f32 * std::f32::consts::TAU);
                for r in [r - wide, r] {
                    let p = c + v * r;
                    m.vertices.push(Vertex::new2(vec3(p.x, self.lift + p.y, -AT), Vec2::ZERO, col));
                }
            }
            for k in 0..seg as u16 {
                let i = first + 2 * k;
                m.indices.extend([i, i + 1, i + 3, i, i + 3, i + 2]);
            }
        };
        let r = hit_radius(TARGET, FAR) * SCALE;
        let col = Color::new(0.26, 0.75, 0.60, 1.0);
        ring(Vec2::ZERO, r, r, SEG, alpha(col, 0.10));
        for k in [1.0, 0.66, 0.33] {
            ring(Vec2::ZERO, r * k, 0.005, SEG, alpha(col, 0.75));
        }
        for (p, age) in &self.marks {
            ring(*p, 0.009, 0.009, 8, Color::new(1.0, 0.86, 0.55, 0.9 * (1.0 - age / MARK)));
        }
        draw_mesh(&m);
    }

    /// Heat of the guns, as in the fight.
    pub fn draw_heat(&self, x: f32, y: f32, w: f32) {
        let grey = Color::new(0.80, 0.85, 0.90, 1.0);
        draw_rectangle(x - 10.0, y - 15.0, w, 47.0, Color::new(0.06, 0.08, 0.11, 0.8));
        draw_text("HEAT", x, y, 14.0, grey);
        heat_bar(x + 40.0, y - 7.0, 130.0, &self.fx.guns);
        let (t, col) = if self.rest { ("COOLING DOWN", Color::new(1.0, 0.7, 0.25, 1.0)) } else { ("TARGET AT 30 m", grey) };
        draw_text(t, x + 184.0, y, 14.0, col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_fires_like_the_gun_and_never_locks() {
        for kind in 0..GUNS.len() as u8 {
            let (mut r, dt, g) = (Range::new(), 1.0 / 60.0, gun(kind));
            let (mut shots, mut rests, mut was) = (0, 0, false);
            assert!(!r.step([kind, 0], 5, 3, dt), "the first one is no change");
            for _ in 0..60 * 12 {
                let wait = r.fx.guns.wait;
                r.step([kind, 0], 5, 3, dt);
                shots += (r.fx.guns.wait > wait) as usize;
                rests += (r.rest && !was) as usize;
                was = r.rest;
                assert!(!r.fx.guns.jammed);
                assert!(r.fx.tracers.len() < 40 && r.fx.parts.len() < 200);
            }
            assert!(rests >= 2 && shots > 8 && shots as f32 <= 12.0 / g.dt, "{}: {shots} shots, {rests} rests", g.name);
        }
    }

    #[test]
    fn another_gun_or_colour_shows_at_once() {
        let mut r = Range::new();
        (0..30).for_each(|_| _ = r.step([0, 0], 5, 3, 1.0 / 60.0));
        assert!(!r.step([0, 3], 5, 3, 0.02));
        assert!(!r.fx.tracers.is_empty() && r.fx.tracers.iter().all(|t| t.col == tracer_color(3, true)));
        assert!(r.step([3, 3], 5, 3, 0.02));
        assert_eq!((r.fx.tracers.len(), r.fx.guns.kind), (gun(3).pellets as usize, 3));
    }

    #[test]
    fn it_turns_where_the_target_is_in_view() {
        for start in [-9.0, -3.1, -0.8, 0.0, 0.65, 2.0, 3.1, 30.0] {
            let (mut r, mut yaw) = (Range::new(), start);
            for i in 0..60 * 40 {
                let next = r.sway(yaw, 1.0 / 60.0);
                assert!(((next - yaw).sin()).abs() < 0.005, "no jump");
                yaw = next;
                assert!(i < 60 * 9 || (0.44..1.01).contains(&yaw.abs()), "{start}: {yaw}");
            }
        }
    }

    #[test]
    fn shots_leave_level_and_hit_the_target() {
        for tilt in 0..CAM_TILTS.len() {
            let mut r = Range::new();
            r.step([0, 0], 5, tilt, 0.02);
            let mut d = Drone::new();
            (d.class, d.rot) = (5, r.pose);
            assert!(gun_dir(&d, tilt).distance(Vec3::NEG_Z) < 1e-4);
            let t = &r.fx.tracers[0];
            assert!(t.metal && (t.b.z * SCALE + AT).abs() < 0.01 && t.a.z < 0.0, "{} {}", t.a, t.b);
        }
    }
}
