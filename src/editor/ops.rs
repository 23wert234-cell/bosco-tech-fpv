//! The tools that change the ground. Each returns the cells it touched.
use super::map::*;

#[derive(Clone, Copy, Debug)]
pub struct Brush {
    pub x: f32,
    pub z: f32,
    pub r: f32,
    /// 0 a sharp edge, 1 fading from the middle
    pub soft: f32,
    /// share of the full effect this time, 0..1
    pub power: f32,
}

type Area = Option<[usize; 4]>;

/// How much of the brush is at a distance from its middle, 0..1.
fn weight(b: &Brush, d: f32) -> f32 {
    let from = b.r * (1.0 - b.soft.clamp(0.02, 1.0));
    let t = ((b.r - d) / (b.r - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

thread_local! {
    /// What the rounding to a sixteenth of a metre left over in this stroke:
    /// without it the soft edge does nothing at a high frame rate.
    static REST: std::cell::RefCell<Vec<f32>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A new stroke begins.
pub fn begin() {
    REST.with_borrow_mut(|r| r.clear());
}

/// Changes the heights under a brush; `f` gets a height in metres with its
/// place in the grid, and how much of the brush is there.
fn each(m: &mut Map, b: &Brush, mut f: impl FnMut(usize, usize, f32, f32) -> f32) -> Area {
    let (n, half) = (m.n(), m.half());
    let g = |v: f32| ((v + half) * 0.25).clamp(0.0, n as f32);
    let (i0, i1) = (g(b.x - b.r).ceil() as usize, g(b.x + b.r) as usize);
    let (j0, j1) = (g(b.z - b.r).ceil() as usize, g(b.z + b.r) as usize);
    let mut any = false;
    let mut rest = REST.take();
    rest.resize(m.h.len(), 0.0);
    for j in j0..=j1 {
        for i in i0..=i1 {
            let d = (i as f32 * 4.0 - half - b.x).hypot(j as f32 * 4.0 - half - b.z);
            let w = weight(b, d);
            if w > 0.0 {
                let (h, rest) = (&mut m.h[j * (n + 1) + i], &mut rest[j * (n + 1) + i]);
                let to = f(i, j, (*h as f32 + *rest) * UNIT, w).clamp(LOW, HIGH) / UNIT;
                *h = to.round() as i16;
                *rest = to - to.round();
                any = true;
            }
        }
    }
    REST.set(rest);
    any.then(|| [i0.saturating_sub(1), j0.saturating_sub(1), (i1 + 1).min(n), (j1 + 1).min(n)])
}

/// By so many metres; downwards with a minus.
pub fn raise(m: &mut Map, b: &Brush, by: f32) -> Area {
    each(m, b, |_, _, h, w| h + by * w * b.power)
}

pub fn smooth(m: &mut Map, b: &Brush) -> Area {
    let n = m.n();
    let was = m.h.clone();
    each(m, b, |i, j, h, w| {
        let (mut sum, mut k) = (0.0, 0.0);
        for q in j.saturating_sub(1)..=(j + 1).min(n) {
            for p in i.saturating_sub(1)..=(i + 1).min(n) {
                sum += was[q * (n + 1) + p] as f32 * UNIT;
                k += 1.0;
            }
        }
        h + (sum / k - h) * w * b.power
    })
}

/// Towards one height.
pub fn flatten(m: &mut Map, b: &Brush, to: f32) -> Area {
    each(m, b, |_, _, h, w| h + (to - h) * (w * b.power * 1.6).min(1.0))
}

pub fn noise(m: &mut Map, b: &Brush, seed: u32) -> Area {
    each(m, b, |i, j, h, w| h + super::generate::rough(i as i32, j as i32, seed) * 2.2 * w * b.power)
}

/// An even slope from one point to another, `width` wide.
pub fn ramp(m: &mut Map, a: (f32, f32), z: (f32, f32), width: f32) -> Area {
    begin();
    let len = (z.0 - a.0).hypot(z.1 - a.1);
    if len < 2.0 {
        return None;
    }
    let (ya, yz) = (m.ground(a.0, a.1), m.ground(z.0, z.1));
    let mid = ((a.0 + z.0) * 0.5, (a.1 + z.1) * 0.5);
    let half = m.half();
    let b = Brush { x: mid.0, z: mid.1, r: len * 0.5 + width, soft: 0.02, power: 1.0 };
    let (dx, dz) = ((z.0 - a.0) / len, (z.1 - a.1) / len);
    each(m, &b, |i, j, h, _| {
        let (x, y) = (i as f32 * 4.0 - half - a.0, j as f32 * 4.0 - half - a.1);
        let (s, side) = (x * dx + y * dz, (y * dx - x * dz).abs());
        let out = (-s).max(s - len).max(side - width * 0.5).max(0.0);
        let t = (1.0 - out / 9.0).clamp(0.0, 1.0);
        h + (ya + (yz - ya) * (s / len).clamp(0.0, 1.0) - h) * t * t * (3.0 - 2.0 * t)
    })
}

pub fn paint(m: &mut Map, b: &Brush, with: u8, seed: u32) -> Area {
    let (n, half) = (m.n(), m.half());
    let w = 2 * n + 1;
    let g = |v: f32| ((v + half) * 0.5).clamp(0.0, w as f32 - 1.0);
    let r = b.r.max(1.5);
    let (i0, i1) = (g(b.x - r).ceil() as usize, g(b.x + r) as usize);
    let (j0, j1) = (g(b.z - r).ceil() as usize, g(b.z + r) as usize);
    let mut any = false;
    for j in j0..=j1 {
        for i in i0..=i1 {
            let d = (i as f32 * 2.0 - half - b.x).hypot(j as f32 * 2.0 - half - b.z);
            // a soft edge of a paint is a ragged one
            let edge = r * (1.0 - 0.55 * b.soft * (0.5 + 0.5 * super::generate::rough(i as i32, j as i32, seed)));
            if d <= edge && m.paint[j * w + i] != with {
                m.paint[j * w + i] = with;
                any = true;
            }
        }
    }
    any.then(|| [(i0 / 2).saturating_sub(1), (j0 / 2).saturating_sub(1), (i1 / 2 + 1).min(n), (j1 / 2 + 1).min(n)])
}

/// Level ground under a building, a little wider than it is.
pub fn level(m: &mut Map, o: &Obj) -> Area {
    let (x, z) = (o.x as f32 * 0.01, o.z as f32 * 0.01);
    begin();
    let to = m.ground(x, z);
    let (hw, hd) = (o.size[0] as f32 * 0.05 + 3.0, o.size[2] as f32 * 0.05 + 3.0);
    let b = Brush { x, z, r: hw.hypot(hd) + 14.0, soft: 0.02, power: 1.0 };
    let (sn, cs) = radians(o.yaw).sin_cos();
    let half = m.half();
    each(m, &b, |i, j, h, _| {
        let (dx, dz) = (i as f32 * 4.0 - half - x, j as f32 * 4.0 - half - z);
        let out = ((dx * cs - dz * sn).abs() - hw).max((dx * sn + dz * cs).abs() - hd).max(0.0);
        let t = (1.0 - (out - 1.0).max(0.0) / 11.0).clamp(0.0, 1.0);
        h + (to - h) * t * t * (3.0 - 2.0 * t)
    })
}

#[cfg(test)]
mod tests {
    use super::super::generate::Spec;
    use super::*;

    #[test]
    fn a_stroke_is_the_same_at_every_frame_rate() {
        let dig = |fps: usize| {
            let mut m = Map::new(0, Spec { rough: 40, seed: 3, ..Default::default() });
            begin();
            for _ in 0..fps {
                raise(&mut m, &Brush { x: 20.0, z: 60.0, r: 20.0, soft: 0.8, power: 0.5 / fps as f32 }, -9.0);
            }
            m.h
        };
        let slow = dig(20);
        assert!(slow.iter().zip(dig(400)).all(|(a, b)| (a - b).abs() <= 1));
    }

    #[test]
    fn tools_do_what_they_say() {
        let mut m = Map::new(0, Spec { rough: 40, seed: 3, ..Default::default() });
        let b = Brush { x: 100.0, z: 60.0, r: 20.0, soft: 0.5, power: 1.0 };
        let (was, far) = (m.ground(100.0, 60.0), m.ground(160.0, 60.0));
        raise(&mut m, &b, 5.0);
        assert!((m.ground(100.0, 60.0) - was - 5.0).abs() < 0.1);
        assert_eq!(m.ground(160.0, 60.0), far);
        for _ in 0..12 {
            flatten(&mut m, &b, 9.0);
        }
        assert!((m.ground(104.0, 60.0) - 9.0).abs() < 0.1);
        paint(&mut m, &b, ASPHALT, 0);
        assert_eq!((m.paint_at(100.0, 60.0), m.paint_at(130.0, 60.0) == ASPHALT), (ASPHALT, false));
        let (a, z) = ((-100.0, -100.0), (-40.0, -100.0));
        raise(&mut m, &Brush { x: -40.0, z: -100.0, r: 10.0, soft: 0.1, power: 1.0 }, 20.0);
        let (ya, yz) = (m.ground(a.0, a.1), m.ground(z.0, z.1));
        ramp(&mut m, a, z, 12.0);
        assert!((m.ground(-70.0, -100.0) - (ya + yz) * 0.5).abs() < 0.4);
        // over the edge of the map
        for s in [-1.0, 1.0] {
            let b = Brush { x: s * 256.0, z: s * 300.0, r: 60.0, ..b };
            raise(&mut m, &b, 900.0);
            smooth(&mut m, &b);
            noise(&mut m, &b, 1);
            paint(&mut m, &b, SNOW, 1);
        }
        assert!(m.h.iter().all(|h| (LOW..=HIGH).contains(&(*h as f32 * UNIT))));
    }
}
