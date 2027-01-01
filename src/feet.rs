//! A quad standing up touches the ground with its feet: every one of them
//! presses, bounces and rubs by itself, on terrain, blocks and roofs alike. So
//! a tilted landing turns down onto the feet, a flat fast one slides as far as
//! the friction of its weight lets it, and one that digs its nose in trips.
//! (Lying on its side or back, and wrecks: `Drone::step`.)
use super::*;

/// The feet are the ends of the arms. From the middle, at size 1: half their
/// distance, and how far down.
const OUT: f32 = QUAD_ARM * std::f32::consts::FRAC_1_SQRT_2;
const DOWN: f32 = 0.06;
/// Whoops stand on the ducts round their props, which reach further out.
const DUCTED: [usize; 5] = [0, 1, 3, 14, 15];
const DUCT: f32 = OUT + (PROP_R + 0.011) * std::f32::consts::FRAC_1_SQRT_2;

fn out(class: usize) -> f32 {
    if DUCTED.contains(&class) { DUCT } else { OUT }
}

/// the belly, for ground that comes up between them
const BELLY: f32 = 0.046;
/// the weight sits this far below the middle that is drawn
const LOW: f32 = DOWN - motors::WEIGHT_H;
/// less than this under a foot is touching (size 1, m)
const SLOP: f32 = 0.0015;
/// slower hits don't bounce (m/s), and nothing springs back faster than this:
/// the harder the hit, the more of it the frame swallows
const DEAD: f32 = 0.3;
const BACK: f32 = 1.0;
/// what is left of that when only one edge hits: the frame gives
const EDGE: f32 = 0.1;
/// what stands still holds a little better than what slides
const STICKS: f32 = 1.3;
/// an edge digs in from the first of these speeds on, fully from the second
const DIGS: (f32, f32) = (2.5, 7.0);
/// slower than this (m/s, rad/s) and held by its feet: it stands
const STILL: (f32, f32) = (0.03, 0.08);

/// What the feet stand on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Soil {
    /// share of the speed that comes back
    pub bounce: f32,
    pub rub: f32,
    /// how much more it holds an edge that is pushed into it (upright)
    pub dig: f32,
}

impl Soil {
    pub const HARD: Soil = Soil { bounce: 0.34, rub: 0.55, dig: 1.0 };
    pub const GRASS: Soil = Soil { bounce: 0.15, rub: 0.75, dig: 4.5 };
    pub const SAND: Soil = Soil { bounce: 0.04, rub: 0.80, dig: 4.5 };
    pub const SNOW: Soil = Soil { bounce: 0.06, rub: 0.60, dig: 3.0 };

    pub fn of(g: downwash::Ground) -> Soil {
        match g {
            downwash::Ground::Grass => Soil::GRASS,
            downwash::Ground::Snow => Soil::SNOW,
            downwash::Ground::Dust(loose) => {
                let (a, b, k) = (Soil::HARD, Soil::SAND, ((loose - 0.1) / 0.9).clamp(0.0, 1.0));
                let mix = |a: f32, b: f32| a + (b - a) * k;
                Soil { bounce: mix(a.bounce, b.bounce), rub: mix(a.rub, b.rub), dig: mix(a.dig, b.dig) }
            }
            downwash::Ground::Water => Soil::HARD,
        }
    }
}

struct Touch {
    /// from the middle of the quad
    r: Vec3,
    /// speed along the normal it shall have afterwards
    to: f32,
    push: f32,
    rub: Vec3,
}

impl Drone {
    /// It would land on its feet.
    pub fn is_upright(&self) -> bool {
        self.crash_t <= 0.0 && !self.mot.turtle && self.up().y > motors::OVER
    }

    /// After every step of flight. `clear`: far above the terrain.
    pub fn stand_on_feet(&mut self, dt: f32, clear: bool, terr: &Terrain, vis: f32) {
        self.mot.feet = false;
        let near = 0.35 * vis + self.vel.length() * dt;
        let roofs = self.air.roofs(self.pos, near);
        if clear && roofs == 0 || roofs == 0 && self.pos.y - terr.floor(self.pos) > near.max(0.5) {
            return;
        }
        // deeper than this it is beside a block, not on it
        let step = 0.03 * vis + 1.5 * self.vel.length() * dt;
        let o = out(self.class);
        let part = |k: usize| self.rot * (if k == 4 { Vec3::NEG_Y * BELLY } else { Vec3::new([o, o, -o, -o][k], -DOWN, [o, -o, -o, o][k]) } * vis);
        let mut on_roof = false;
        let ground: [(Vec3, f32); 5] = std::array::from_fn(|k| {
            let r = part(k);
            let p = self.pos + r;
            let mut h = if clear { f32::MIN } else { terr.floor(p.with_y(self.pos.y)) };
            if k < 4 && solid::active() && h - p.y > step {
                h = f32::MIN;
            }
            if let Some(top) = self.air.roof(p, step).filter(|t| *t > h) {
                (h, on_roof) = (top, true);
            }
            (r, h)
        });
        let y = self.pos.y;
        let gap = |&(r, h): &(Vec3, f32)| y + r.y - h;
        let deep = -ground.iter().map(gap).fold(f32::MAX, f32::min);
        if deep < -SLOP * vis {
            return;
        }
        let whole = if on_roof { Vec3::Y } else { terr.normal(self.pos.x, self.pos.z) };
        // the feet stand on a plane, if that is not an edge
        let at = |k: usize| ground[k].0.with_y(ground[k].1);
        let n = (at(0) - at(2)).cross(at(1) - at(3));
        let n = if n.is_finite() { (n * n.y.signum()).normalize_or(whole) } else { whole };
        let n = if n.y > 0.6 && (n.y > 0.85 || !on_roof && !solid::active()) { n } else { whole };

        self.pos.y += deep.max(0.0);
        self.mot.ground = Some(n);
        self.mot.feet = true;
        let impact = -self.vel.dot(whole);
        if impact > CRASH_GROUND_V {
            self.crash(impact, whole);
            if self.crash_t > 0.0 {
                self.vel += whole * impact;
                return;
            }
        }

        let k = (motors::GYRATION * vis).powf(2.0);
        let (rot, back) = (self.rot, self.rot.conjugate());
        let turns = |arm: Vec3| rot * ((back * arm) / k);
        let mass = |r: Vec3, u: Vec3| {
            let arm = r.cross(u);
            1.0 / (1.0 + arm.dot(turns(arm)))
        };
        let (mut vel, mut spin) = (self.vel, rot * self.spin);
        let low = rot * Vec3::Y * (LOW * vis);
        let slide = |v: Vec3| v - n * v.dot(n);
        let whole_frame = ground[..4].iter().filter(|g| gap(g) + deep < 0.01 * vis).count() > 2;
        let some = if whole_frame { 1.0 } else { EDGE };
        let mut hits: [Option<Touch>; 5] = std::array::from_fn(|i| {
            // (how far each was from it before the middle was lifted)
            let g = gap(&ground[i]);
            if g > SLOP * vis {
                return None;
            }
            let r = ground[i].0 + low;
            let v = (vel + spin.cross(r)).dot(n);
            let to = if v < -DEAD { (-v * self.soil.bounce).min(BACK) * some } else { -(g + deep).max(0.0) * n.y / dt };
            Some(Touch { r, to: to.max(if v < -DEAD { 0.0 } else { v.min(0.0) }), push: 0.0, rub: Vec3::ZERO })
        });
        let was = slide(vel);
        // an edge pushed along in front of it ploughs
        let into = (rot * Vec3::Y).dot(was.normalize_or_zero()).max(0.0);
        let digs = ((was.length() - DIGS.0) / (DIGS.1 - DIGS.0)).clamp(0.0, 1.0);
        let rub = self.soil.rub * if was.length() < 0.05 { STICKS } else { 1.0 + self.soil.dig * digs * into * into };
        let mut slips = false;
        for round in 0..12 {
            for h in hits.iter_mut().flatten() {
                let v = vel + spin.cross(h.r);
                let push = (h.push + (h.to - v.dot(n)) * mass(h.r, n)).max(0.0);
                let j = n * (push - h.push);
                h.push = push;
                vel += j;
                spin += turns(h.r.cross(j));

                let v = slide(vel + spin.cross(h.r));
                let fast = v.length();
                if fast > 1e-6 {
                    let want = h.rub - v * mass(h.r, v / fast);
                    let to = want.clamp_length_max(rub * h.push);
                    // (one that carries nothing holds nothing, and what 0.3 m/s2
                    // add in a step is not slipping)
                    slips |= round == 11 && to != want && fast > 0.3 * dt && h.push > 0.0;
                    let j = to - h.rub;
                    h.rub = to;
                    vel += j;
                    spin += turns(h.r.cross(j));
                }
            }
        }
        // (on a floor that is not quite flat it rocks on two of the three)
        let feet = || hits[..4].iter().flatten();
        let held = feet().count() >= 3 && feet().filter(|h| h.push > 0.0).count() >= 2;
        if held && !slips && vel.length() < STILL.0 && spin.length() < STILL.1 {
            (vel, spin) = (Vec3::ZERO, Vec3::ZERO);
        }
        (self.vel, self.spin) = (vel, back * spin);
        if impact > 0.5 && self.mot.jolt <= 0.0 {
            self.ev_bump |= impact > 1.0;
            self.mot.jolt = 0.1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoops_have_ducts() {
        for (c, s) in DRONE_SPECS.iter().enumerate() {
            assert_eq!(out(c) > OUT, s.name.contains("WHOOP"), "{}", s.name);
        }
    }
}
