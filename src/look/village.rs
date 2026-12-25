//! Houses as a survey knows them (tools/look_houses.py): their real roofs and
//! walls, with windows, doors, shutters and chimneys made up to fit.
use super::kit::*;
use super::parts::dice;
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use macroquad::math::Affine3A;

/// One of them, everything around `at` in metres.
pub struct Real {
    pub at: Vec3,
    pub roof: Vec<[Vec3; 3]>,
    /// from, to, foot, along the top: how far along and how high
    pub walls: Vec<(Vec2, Vec2, f32, Vec<(f32, f32)>)>,
}

pub fn read(j: &serde_json::Value) -> Vec<Real> {
    let list = |v: &serde_json::Value, s: f32| -> Vec<f32> { v.as_array().map_or(Vec::new(), |a| a.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32 * s).collect()) };
    let all = |v: &serde_json::Value| -> Vec<Vec<f32>> { v.as_array().map_or(Vec::new(), |a| a.iter().map(|r| list(r, 0.01)).collect()) };
    j["houses"].as_array().map_or(Vec::new(), |a| a.iter().map(|h| {
        let at = list(&h["at"], 1.0);
        Real {
            at: v3(at[0], at[2], at[1]),
            roof: all(&h["roof"]).iter().map(|r| [0, 3, 6].map(|i| v3(r[i], r[i + 1], r[i + 2]))).collect(),
            walls: all(&h["walls"]).iter().map(|w| (vec2(w[0], w[1]), vec2(w[2], w[3]), w[4], w[5..].chunks(2).map(|c| (c[0], c[1])).collect())).collect(),
        }
    }).collect())
}

/// Half its size along x and z.
pub fn reach(h: &Real) -> Vec2 {
    h.roof.iter().flatten().fold(Vec2::ZERO, |m, p| m.max(vec2(p.x.abs(), p.z.abs())))
}

const FRAME: [f32; 3] = [0.74, 0.73, 0.70];

/// A wall from 0 to `len` along x that looks to z, with windows let in:
/// left, right, bottom, top, whether it is a door.
pub(super) fn front(k: &mut Kit, len: f32, low: f32, top: &dyn Fn(f32) -> f32, bends: &[(f32, f32)], holes: &[(f32, f32, f32, f32, bool)], trim: [f32; 3], shutter: Option<[f32; 3]>, seed: i32) {
    const DEEP: f32 = 0.11;
    let mut xs = vec![0.0, len];
    let mut ys = vec![low];
    xs.extend(bends.iter().map(|b| b.0.clamp(0.0, len)));
    for h in holes {
        xs.extend([h.0, h.1]);
        ys.extend([h.2, h.3]);
    }
    for v in [&mut xs, &mut ys] {
        v.sort_by(f32::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    }
    for x in xs.windows(2) {
        // (what lies over each other without a window between is one piece)
        let m = (x[0] + x[1]) * 0.5;
        let mut from = low;
        let mut own: Vec<_> = holes.iter().filter(|h| m > h.0 && m < h.1).collect();
        own.sort_by(|a, b| a.2.total_cmp(&b.2));
        let t = [top(x[0]), top(x[1])];
        for h in own {
            if h.2 > from + 0.01 {
                k.quad([v3(x[0], from, 0.0), v3(x[1], from, 0.0), v3(x[1], h.2, 0.0), v3(x[0], h.2, 0.0)]);
            }
            from = h.3;
        }
        if t[0].max(t[1]) > from + 0.01 {
            k.quad([v3(x[0], from, 0.0), v3(x[1], from, 0.0), v3(x[1], t[1].max(from), 0.0), v3(x[0], t[0].max(from), 0.0)]);
        }
    }
    let was = (k.mat, k.col, k.sharp);
    k.sharp = true;
    for (i, &(a, b, c, d, door)) in holes.iter().enumerate() {
        for (p, q) in [((a, c), (a, d)), ((a, d), (b, d)), ((b, d), (b, c)), ((b, c), (a, c))] {
            k.quad([v3(q.0, q.1, 0.0), v3(p.0, p.1, 0.0), v3(p.0, p.1, -DEEP), v3(q.0, q.1, -DEEP)]);
        }
        if door {
            k.paint(Mat::Wood, [0.30, 0.22, 0.16]);
        } else {
            k.paint(Mat::Glass, [0.5, 0.5, if dice(seed, i as i32) > 0.6 { 0.9 } else { 0.2 }]);
        }
        k.quad([v3(a, c, -DEEP), v3(b, c, -DEEP), v3(b, d, -DEEP), v3(a, d, -DEEP)]);
        k.fine(1, |k| {
            k.paint(if door { Mat::Wood } else { Mat::Metal }, FRAME);
            k.wear = 0.05;
            let z = (-DEEP + 0.002, -DEEP + 0.05);
            for (lo, hi) in [((a, c), (a + 0.07, d)), ((b - 0.07, c), (b, d)), ((a + 0.07, d - 0.07), (b - 0.07, d))] {
                k.block(v3(lo.0, lo.1, z.0), v3(hi.0, hi.1, z.1), 0.0);
            }
            if !door {
                k.block(v3((a + b) * 0.5 - 0.035, c, z.0), v3((a + b) * 0.5 + 0.035, d - 0.07, z.1), 0.0);
                k.block(v3(a + 0.07, c, z.0), v3((a + b) * 0.5 - 0.035, c + 0.06, z.1), 0.0);
                k.block(v3((a + b) * 0.5 + 0.035, c, z.0), v3(b - 0.07, c + 0.06, z.1), 0.0);
                k.paint(Mat::Concrete, trim);
                k.block(v3(a - 0.08, c - 0.07, 0.002), v3(b + 0.08, c - 0.002, 0.07), 0.0);
            }
        });
        if let Some(s) = shutter.filter(|_| !door) {
            k.fine(1, |k| {
                k.paint(Mat::Wood, s);
                let w = (b - a) * 0.5;
                for x in [a - w - 0.02, b + 0.02] {
                    k.block(v3(x, c, 0.004), v3(x + w, d, 0.045), 0.0);
                }
            });
        }
        (k.mat, k.col) = (was.0, was.1);
    }
    (k.mat, k.col, k.sharp) = was;
}

/// Build one; `g` is the height of the ground.
pub fn build(k: &mut Kit, h: &Real, g: &dyn Fn(f32, f32) -> f32, seed: i32) {
    let r = |i: i32| dice(seed * 31 + 7, i);
    // the survey's ground isn't everywhere the same as that of the map
    let gap = h.walls.iter().map(|w| { let m = (w.0 + w.1) * 0.5; h.at.y + w.2 - g(h.at.x + m.x, h.at.z + m.y) }).fold(f32::MAX, f32::min);
    let h = &Real { at: h.at + v3(r(8) - 0.5, r(9) - 0.5, r(10) - 0.5) * 0.24 - Vec3::Y * if gap < f32::MAX { (gap + 0.05).max(0.0) } else { 0.0 }, roof: h.roof.clone(), walls: h.walls.clone() };
    k.place(h.at, 0.0);
    let half = reach(h);
    let area = half.x * half.y * 4.0;
    let high = h.roof.iter().flatten().fold(0.0f32, |m, p| m.max(p.y));
    let shed = area < 60.0 && high < 5.5;
    // a flat roof on low walls: a garage
    let garage = !shed && high < 4.2 || shed && h.roof.iter().flatten().all(|p| p.y > high - 0.5);
    let farm = area > 330.0 && high > 8.0;
    let plaster = [[0.66, 0.64, 0.58], [0.70, 0.69, 0.66], [0.62, 0.56, 0.45], [0.64, 0.61, 0.55], [0.58, 0.58, 0.56]][(r(1) * 4.99) as usize];
    let timber = [[0.27, 0.19, 0.13], [0.34, 0.25, 0.18], [0.24, 0.20, 0.17]][(r(2) * 2.99) as usize];
    let shutter = [[0.17, 0.26, 0.19], [0.36, 0.13, 0.10], [0.30, 0.28, 0.25], [0.22, 0.27, 0.33]][(r(3) * 3.99) as usize];
    let tiles = [[0.33, 0.205, 0.155], [0.29, 0.20, 0.165], [0.37, 0.215, 0.15], [0.235, 0.215, 0.205]][(r(4) * 3.99) as usize];
    // the longest front of a home has its door
    let door = (0..h.walls.len()).max_by(|a, b| { let l = |i: &usize| h.walls[*i].0.distance(h.walls[*i].1); l(a).total_cmp(&l(b)) });
    for (i, (a, b, foot, t)) in h.walls.iter().enumerate() {
        let len = a.distance(*b);
        let d = (*b - *a) / len;
        let f = Affine3A::from_rotation_translation(Quat::from_rotation_y((-d.y).atan2(d.x)), v3(a.x, 0.0, a.y));
        let at = |x: f32| { let p = *a + d * x; g(h.at.x + p.x, h.at.z + p.y) - h.at.y };
        let ground = (0..=4).map(|q| at(len * q as f32 / 4.0)).fold(f32::MAX, f32::min);
        let above = (0..=4).map(|q| at(len * q as f32 / 4.0)).fold(f32::MIN, f32::max).max(*foot);
        // walls that stand on a lower roof begin where they do
        let hangs = *foot > above + 1.2;
        let low = if hangs { *foot } else { ground.min(*foot) - 0.5 };
        let line = |x: f32| {
            let w = t.windows(2).find(|w| x <= w[1].0).unwrap_or(&t[t.len() - 2..]);
            w[0].1 + (w[1].1 - w[0].1) * ((x - w[0].0) / (w[1].0 - w[0].0).max(0.01)).clamp(0.0, 1.0)
        };
        let eaves = t[0].1.min(t[t.len() - 1].1);
        let ridge = t.iter().fold(0.0f32, |m, p| m.max(p.1));
        let mut holes = Vec::new();
        if !shed && !hangs && len > 3.0 {
            let floors = ((eaves - above - 0.3) / 2.65).floor().max(0.0) as i32;
            let n = ((len - 1.0) / if farm { 2.7 } else { 2.9 }).floor().max(1.0) as i32;
            for y in 0..floors + ((ridge - eaves > 2.6) as i32) {
                let c = above + 0.95 + 2.65 * y as f32;
                for q in 0..n {
                    let m = len * (q as f32 + 0.5) / n as f32;
                    let w = if y == floors { 0.40 } else { 0.48 };
                    if line(m - 0.9).min(line(m + 0.9)) < c + 1.65 || r(100 + i as i32 * 64 + q * 8 + y) < 0.16 {
                        continue;
                    }
                    if y == 0 && q == n / 2 && Some(i) == door {
                        holes.push((m - 0.55, m + 0.55, above + 0.12, above + 2.25, true));
                    } else {
                        holes.push((m - w, m + w, c, c + 1.3, false));
                    }
                }
            }
        }
        k.within(f, |k| {
            k.foot = h.at.y + ground;
            let split = above + if farm { 3.1 } else { 2.9 };
            if garage {
                k.paint(Mat::Plaster, plaster);
                front(k, len, low, &line, t, &[], FRAME, None, seed);
                if Some(i) == door && !hangs && len > 3.2 && eaves > above + 2.1 {
                    let n = ((len - 0.5) / 3.0).floor().min(3.0) as i32;
                    for q in 0..n {
                        let m = len * (q as f32 + 0.5) / n as f32;
                        k.paint(Mat::Sheet, shutter.map(|c| c * 0.6 + 0.2));
                        k.block(v3(m - 1.2, above + 0.04, 0.003), v3(m + 1.2, above + 2.08, 0.045), 0.0);
                    }
                }
                return;
            }
            if shed {
                k.paint(Mat::Wood, timber.map(|c| c * 1.25));
                front(k, len, low, &line, t, &[], FRAME, None, seed);
                if Some(i) == door && !hangs && len > 2.6 && eaves > above + 2.0 {
                    k.paint(Mat::Wood, timber.map(|c| c * 0.8));
                    let w = (len * 0.3).min(1.3);
                    k.block(v3(len * 0.5 - w, above + 0.05, 0.003), v3(len * 0.5 + w, (above + 2.15).min(eaves - 0.1), 0.05), 0.0);
                }
                return;
            }
            // below masonry, above it timber on old farms and some homes
            let wooden = farm || r(5) < 0.30;
            if wooden && eaves > split + 1.0 && !hangs {
                let (below, over): (Vec<_>, Vec<_>) = holes.iter().partition(|h| h.2 < split - 1.0);
                k.paint(Mat::Plaster, plaster);
                front(k, len, low, &|_| split, &[], &below, plaster, Some(shutter).filter(|_| r(6) < 0.7), seed + i as i32);
                k.paint(Mat::Wood, timber);
                let over: Vec<_> = over.into_iter().map(|h| (h.0, h.1, h.2.max(split + 0.1), h.3, h.4)).collect();
                front(k, len, split, &line, t, &over, timber, Some(shutter).filter(|_| r(6) < 0.7), seed + i as i32);
                k.sharp = true;
                k.paint(Mat::Plank, timber.map(|c| c * 0.9));
                let e = 0.037 * (i % 5) as f32 + 0.013;
                k.block(v3(0.0, split - 0.12 - e, 0.003), v3(len, split + 0.06 + e, 0.05 + e * 0.5), 0.0);
                k.sharp = false;
            } else {
                k.paint(if wooden && hangs { Mat::Wood } else { Mat::Plaster }, if wooden && hangs { timber } else { plaster });
                front(k, len, low, &line, t, &holes, plaster, Some(shutter).filter(|_| r(6) < 0.7), seed + i as i32);
            }
        });
    }
    // the roof: tiles on top, boards below, a rim where no other piece follows
    const T: f32 = 0.14;
    let key = |p: Vec3| ((p.x * 50.0).round() as i32, (p.y * 50.0).round() as i32, (p.z * 50.0).round() as i32);
    let mut edges = std::collections::HashMap::new();
    let tris: Vec<[Vec3; 3]> = h.roof.iter().filter_map(|t| {
        let n = (t[1] - t[0]).cross(t[2] - t[0]);
        if n.length() < 0.02 || n.y.abs() < 0.02 * n.length() { None } else if n.y < 0.0 { Some([t[0], t[2], t[1]]) } else { Some(*t) }
    }).collect();
    for t in &tris {
        for i in 0..3 {
            let (a, b) = (key(t[i]), key(t[(i + 1) % 3]));
            *edges.entry(if a < b { (a, b) } else { (b, a) }).or_insert(0) += 1;
        }
    }
    // tiles reach a little over the walls everywhere
    let mut out: std::collections::HashMap<_, Vec3> = Default::default();
    for t in &tris {
        for i in 0..3 {
            let (p, q) = (t[i], t[(i + 1) % 3]);
            let (a, b) = (key(p), key(q));
            if edges[&if a < b { (a, b) } else { (b, a) }] == 1 {
                let n = (q - p).cross(Vec3::Y).with_y(0.0).normalize_or_zero();
                *out.entry(a).or_default() += n;
                *out.entry(b).or_default() += n;
            }
        }
    }
    let tris: Vec<[Vec3; 3]> = tris.iter().map(|t| t.map(|p| p + out.get(&key(p)).map_or(Vec3::ZERO, |n| n.normalize_or_zero() * 0.12))).collect();
    let edges: std::collections::HashMap<_, i32> = tris.iter().flat_map(|t| (0..3).map(|i| { let (a, b) = (key(t[i]), key(t[(i + 1) % 3])); if a < b { (a, b) } else { (b, a) } })).fold(Default::default(), |mut m, e| { *m.entry(e).or_insert(0) += 1; m });
    k.foot = -999.0;
    let was = k.at;
    for t in &tris {
        let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize();
        k.paint(if n.y > 0.995 { Mat::Concrete } else { Mat::Shingle }, if n.y > 0.995 { [0.42, 0.42, 0.41] } else { tiles });
        let up = Vec3::Y * T;
        let i = t.map(|p| k.vert(p + up, n));
        k.tri(i);
        k.paint(Mat::Wood, timber);
        let i = [t[0], t[2], t[1]].map(|p| k.vert(p, -n));
        k.tri(i);
        for i in 0..3 {
            let (p, q) = (t[i], t[(i + 1) % 3]);
            let (a, b) = (key(p), key(q));
            if edges[&if a < b { (a, b) } else { (b, a) }] == 1 {
                k.quad([p, q, q + up, p + up]);
            }
        }
    }
    k.at = was;
    // only a roof: on posts
    if h.walls.is_empty() {
        let mut at: Vec<Vec3> = Vec::new();
        for p in h.roof.iter().flatten().filter(|p| out.contains_key(&key(**p))) {
            let q = *p - p.with_y(0.0).normalize_or_zero() * 0.35;
            if at.iter().all(|a| a.distance(q) > 1.0) {
                at.push(q);
            }
        }
        for p in at {
            let y = g(h.at.x + p.x, h.at.z + p.z) - h.at.y;
            k.foot = h.at.y + y;
            k.paint(Mat::Wood, timber);
            k.block(v3(p.x - 0.09, y - 0.3, p.z - 0.09), v3(p.x + 0.09, p.y + 0.04, p.z + 0.09), 0.01);
        }
    }
    // smoke goes out beside the ridge
    if !shed && !garage && !h.walls.is_empty() {
        if let Some(t) = tris.iter().filter(|t| (t[1] - t[0]).cross(t[2] - t[0]).length() > 12.0).max_by(|a, b| { let y = |t: &[Vec3; 3]| t.iter().map(|p| p.y).fold(0.0, f32::max); y(a).total_cmp(&y(b)) }) {
            let top = t.iter().copied().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
            let c = top.lerp((t[0] + t[1] + t[2]) / 3.0, 0.45);
            k.sharp = true;
            k.paint(Mat::Plaster, [0.52, 0.49, 0.45]);
            k.block(v3(c.x - 0.32, c.y - 0.6, c.z - 0.32), v3(c.x + 0.32, top.y + 0.75, c.z + 0.32), 0.0);
            k.paint(Mat::Concrete, [0.4, 0.4, 0.4]);
            k.block(v3(c.x - 0.40, top.y + 0.751, c.z - 0.40), v3(c.x + 0.40, top.y + 0.84, c.z + 0.40), 0.0);
            k.sharp = false;
        }
    }
}
