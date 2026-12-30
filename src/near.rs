//! The solid things around the aircraft. A world has up to 5000 boxes and
//! 1300 trees and rocks, of which a handful can be touched in any one frame.
use super::*;

/// how far around `at` things are listed, and how far the aircraft may get
/// from there before the lists are made anew. The difference has to cover its
/// own size, a frame of flight and being pushed out of something.
const LISTED: f32 = 30.0;
const ROAM: f32 = 15.0;

#[derive(Default)]
pub struct Near {
    /// where the lists were made and for what: world and list lengths (blasts
    /// only ever remove things)
    made: Option<(Vec3, [usize; 4])>,
    /// indices of trees and rocks, in their order
    pub obstacles: Vec<usize>,
    /// (centre, half size) of structures and buildings, in their order
    pub boxes: Vec<(Vec3, Vec3)>,
}

impl Near {
    pub fn update(&mut self, at: Vec3, world: u32, obstacles: &[Obstacle], structs: &[Prop], landmarks: &[Landmark]) {
        let of = [world as usize, obstacles.len(), structs.len(), landmarks.len()];
        if self.made.is_some_and(|(p, was)| was == of && p.distance_squared(at) < ROAM * ROAM) {
            return;
        }
        self.made = Some((at, of));
        let close = |c: Vec3, h: Vec3| (c - at).abs().cmple(h + LISTED).all();
        self.obstacles.clear();
        self.obstacles.extend(obstacles.iter().enumerate().filter_map(|(i, o)| {
            // the crown is a little wider than the radius it is named by
            let h = Vec3::new(o.r * 1.2, o.top() - o.p.y, o.r * 1.2);
            close(o.p, h).then_some(i)
        }));
        self.boxes.clear();
        let all = structs.iter().map(|s| (s.c, s.h)).chain(landmarks.iter().filter(|l| !is_water(l)).map(|l| (l.0, l.1 * 0.5)));
        self.boxes.extend(all.filter(|&(c, h)| close(c, h)));
    }

    /// The start platform of a course is a slab on ground that isn't level:
    /// the spot for the pad on the ground can be inside it or underneath, with
    /// no way out. A quad waiting there is put on top.
    pub fn seat(&self, d: &mut Drone) {
        let pad = spawn::home().0;
        if is_wing(d.class) || !(d.on_pad || d.ev_respawn) || (d.pos.x - pad.x).hypot(d.pos.z - pad.z) > 2.0 {
            return;
        }
        let over = |&&(c, h): &&(Vec3, Vec3)| (d.pos.x - c.x).abs() < h.x + 0.2 && (d.pos.z - c.z).abs() < h.z + 0.2 && c.y - h.y < d.pos.y + 1.0;
        let top = self.boxes.iter().filter(over).map(|(c, h)| c.y + h.y).filter(|t| *t < d.pos.y + 1.2).fold(f32::MIN, f32::max);
        if top + 0.06 > d.pos.y {
            d.pos.y = top + 0.06;
            d.from = None; // not a way it flew
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_what_is_close_and_notices_changes() {
        let obs: Vec<Obstacle> = (0..100).map(|i| Obstacle::new(Vec3::X * i as f32 * 10.0, 2.0, Species::Pine)).collect();
        let hut = |x: f32| (Vec3::X * x, Vec3::splat(4.0), WHITE);
        let mut lm = vec![hut(0.0), hut(28.0), hut(500.0)];
        let sea: Landmark = (Vec3::ZERO, Vec3::new(40.0, 1.0, 40.0), Color::new(0.1, 0.3, 0.6, 1.0));
        lm.push(sea);
        let ramp = Prop { c: Vec3::X * 5.0, h: Vec3::ONE, col: WHITE };
        let mut n = Near::default();
        n.update(Vec3::ZERO, 0, &obs, &[ramp], &lm);
        assert_eq!(n.obstacles, [0, 1, 2, 3]);
        assert_eq!(n.boxes.iter().map(|b| b.0.x).collect::<Vec<_>>(), [5.0, 0.0, 28.0], "structures first, no water");
        // still good for a while, then made anew
        let whole = n.boxes.clone();
        n.update(Vec3::X * 14.0, 0, &obs, &[], &lm);
        assert_ne!(n.boxes, whole, "a structure is gone");
        n.update(Vec3::X * 500.0, 0, &obs, &[], &lm);
        assert_eq!(n.boxes.len(), 1);
        // a building is blown up; another world with as many things
        lm.remove(2);
        n.update(Vec3::X * 500.0, 0, &obs, &[], &lm);
        assert!(n.boxes.is_empty());
        lm[0].0.x = 510.0;
        n.update(Vec3::X * 500.0, 1, &obs, &[], &lm);
        assert_eq!(n.boxes.len(), 1);
    }

    /// Nothing outside the lists can be reached before they are made anew.
    #[test]
    fn covers_every_aircraft() {
        for (class, spec) in DRONE_SPECS.iter().enumerate() {
            let size = if is_wing(class) { let s = wing::size(class); s.half.max(s.nose).max(s.tail) } else { (QUAD_ARM + PROP_R + 0.08) * spec.vis_scale };
            // 90 m/s for the longest frame, forth and back
            assert!(size + 90.0 * 0.05 * 2.0 < LISTED - ROAM, "{}", spec.name);
        }
    }
}
