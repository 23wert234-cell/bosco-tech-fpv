//! Kamikaze: the target bots shoot back. Every game works out for itself what
//! hits its own aircraft; shots at the other pilots are only shown.
use super::*;
use crate::net::{proto::*, NetClient};
use crate::pvp::{bar, health_col, ray, Pvp};
use crate::wing::Scene;

const RANGE: f32 = 95.0;
/// seconds an aircraft has to be in sight before the first shot
const NOTICE: f32 = 0.9;
const BURST: u32 = 5;
const SHOT_DT: f32 = 0.14;
const DAMAGE: f32 = 9.0;
/// unhurt for this long, the aircraft recovers
const HEAL_WAIT: f32 = 4.0;
const HEAL: f32 = 15.0;

#[derive(Clone, Copy, Default)]
struct Gun {
    /// until the next shot
    wait: f32,
    shots: u32,
    /// until the next look, and what it showed
    look: f32,
    sees: bool,
    seen: f32,
}

pub struct Sentries {
    guns: Vec<Gun>,
    hp: f32,
    unhurt: f32,
}

/// Fast and distant aircraft are hard to hit.
fn hit_chance(dist: f32, speed: f32) -> f32 {
    0.55 * (1.0 - dist / 130.0).max(0.0) / (1.0 + speed / 9.0)
}

impl Sentries {
    pub fn new() -> Sentries {
        Sentries { guns: Vec::new(), hp: 100.0, unhurt: 0.0 }
    }

    /// `me`: may they shoot at this game's own aircraft? True when it is shot down.
    pub fn step(&mut self, targets: &mut [KamiTarget], mp: &NetClient, d: &Drone, me: bool, sc: &Scene, fx: &mut Pvp, dt: f32, vol: f32) -> bool {
        self.unhurt += dt;
        if d.crash_t > 0.0 {
            self.hp = 100.0;
        } else if self.unhurt > HEAL_WAIT {
            self.hp = (self.hp + HEAL * dt).min(100.0);
        }
        let mut prey: Vec<(Vec3, Vec3, bool)> = mp
            .peers
            .values()
            .filter_map(|p| p.now)
            .filter(|n| n.flags & (F_CRASHED | F_SAFE | F_MENU) == 0 && n.flags & F_ARMED != 0)
            .map(|n| (n.pos, n.vel, false))
            .collect();
        if me && d.crash_t <= 0.0 {
            prey.push((d.pos, d.vel, true));
        }
        self.guns.resize(targets.len(), Gun::default());
        let mut heard = 0.0f32;
        for (t, g) in targets.iter_mut().zip(&mut self.guns).filter(|(t, _)| t.kind == TargetKind::Sentry) {
            let eye = t.pos + Vec3::Y * 0.7;
            let near = prey.iter().map(|p| (p.0.distance(eye), p)).filter(|p| p.0 < RANGE).min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((dist, &(at, vel, own))) = near.filter(|_| t.alive) else {
                *g = Gun::default();
                continue;
            };
            let dir = (at - eye) / dist.max(0.01);
            g.look -= dt;
            if g.look <= 0.0 {
                g.look = 0.2;
                let wet = sc.landmarks.iter().any(|l| is_water(l) && (eye - l.0).abs().cmple(l.1 * 0.5).all());
                g.sees = !wet && ray(sc, eye, dir, dist) > dist - 0.5;
            }
            g.seen = if g.sees { g.seen + dt } else { 0.0 };
            if !g.sees {
                continue;
            }
            t.yaw = dir.x.atan2(dir.z);
            g.wait -= dt;
            if g.seen < NOTICE || g.wait > 0.0 {
                continue;
            }
            g.shots += 1;
            g.wait = if g.shots % BURST == 0 { 1.5 + 0.4 * fx.rnd() } else { SHOT_DT };
            let hit = (fx.rnd() + 1.0) * 0.5 < hit_chance(dist, vel.length());
            let muzzle = eye + dir * 0.8 - Vec3::Y * 0.3;
            let to = if hit {
                at
            } else {
                // past it, but not through anything
                let side = fx.rnd3().cross(dir).normalize_or(dir.any_orthonormal_vector());
                let way = (at + side * (0.8 + dist * 0.03) - muzzle).normalize();
                muzzle + way * ray(sc, muzzle, way, RANGE * 1.4)
            };
            fx.tracer(muzzle, to, Color::new(1.0, 0.35, 0.2, 1.0), hit);
            heard = heard.max(1.0 - muzzle.distance(d.pos) / 150.0);
            if hit && own {
                self.hp -= DAMAGE;
                self.unhurt = 0.0;
                fx.shot_at(muzzle);
            }
        }
        fx.bang(0.35 * heard * vol);
        fx.effects(dt);
        let down = self.hp <= 0.0;
        if down {
            self.hp = 100.0;
        }
        down
    }

    /// Health, only while it isn't full.
    pub fn draw_hud(&self, fx: &Pvp, cam: &Camera3D, d: &Drone) {
        if d.crash_t > 0.0 {
            return;
        }
        fx.draw_hurt(cam, d.pos);
        if self.hp < 99.5 {
            let (x, y) = (screen_width() * 0.5 - 100.0, screen_height() * 0.655);
            let hp = self.hp.ceil() as u8;
            bar(x, y, 200.0, 9.0, self.hp / 100.0, health_col(hp));
            hud_text(&hp.to_string(), x + 208.0, y + 10.0, 18.0, health_col(hp));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_and_distance_protect() {
        assert!(hit_chance(30.0, 0.0) > 2.5 * hit_chance(30.0, 20.0));
        assert!(hit_chance(20.0, 10.0) > 1.5 * hit_chance(80.0, 10.0));
        assert!(hit_chance(0.0, 0.0) < 0.6 && hit_chance(500.0, 0.0) == 0.0);
    }

    #[test]
    fn target_bots_walk_and_motorcycles_are_the_fastest() {
        set_active_map_bounds(-200.0, -200.0, 400.0, 400.0);
        let terr = Terrain { h: vec![10.0; 11 * 11] };
        let mut l = spawn_kamikaze_targets(vec3(0.0, 10.0, 0.0), &terr, 5);
        assert_eq!(l.len(), TARGETS as usize);
        let was: Vec<Vec3> = l.iter().map(|t| t.pos).collect();
        step_kamikaze_targets(&mut l, &terr, 0.5);
        for (t, p) in l.iter().zip(was) {
            let m = t.pos.distance(p);
            assert!(m > 0.3, "{:?} stands still", t.kind);
            assert!(t.kind != TargetKind::Sentry || m < 3.0);
        }
        let top = |k| l.iter().filter(|t| t.kind == k).map(|t| t.speed).fold(0.0, f32::max);
        assert!(top(TargetKind::Moto) > top(TargetKind::Car) && top(TargetKind::Car) > top(TargetKind::Bus));
    }
}
