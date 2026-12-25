//! Streets of a southern town out of survey data (tools/look_town.py): the
//! real outlines and roofs; plaster, windows, shutters, balconies, awnings
//! and all else is made up to fit.
use super::kit::*;
use super::parts::dice;
use super::village::{front, Real};
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use macroquad::math::Affine3A;

type High<'a> = &'a dyn Fn(f32, f32) -> f32;

pub struct Home {
    pub real: Real,
    /// parts of one building have the same number
    pub of: i32,
    /// 0 home, 1 shop, 2 church, 3 works
    pub used: u8,
}

/// A wall that holds back the ground: where its face stands, height of its top
/// and foot, how far behind it the ground is level.
pub struct Hold(pub Vec<(Vec2, f32, f32, f32)>);

pub struct Town {
    pub homes: Vec<Home>,
    pub holds: Vec<Hold>,
    /// half its width, 0 street, 1 path, 2 stairs
    pub roads: Vec<(f32, u8, Vec<Vec2>)>,
    /// bridges: half the width, kind, line with heights
    pub decks: Vec<(f32, u8, Vec<Vec3>)>,
    /// how many tracks
    pub rails: Vec<(u8, Vec<Vec3>)>,
}

/// A wall ends where it turns sharply, and the next begins.
fn bends(l: Vec<(Vec2, f32, f32, f32)>) -> Vec<Hold> {
    let mut out = vec![Hold(Vec::new())];
    for (i, c) in l.iter().enumerate() {
        let last = out.len() - 1;
        out[last].0.push(*c);
        if i > 0 && i + 1 < l.len() && (c.0 - l[i - 1].0).normalize_or_zero().dot((l[i + 1].0 - c.0).normalize_or_zero()) < 0.5 {
            out.push(Hold(vec![*c]));
        }
    }
    out.retain(|h| h.0.len() > 1 && h.0.windows(2).map(|w| w[0].0.distance(w[1].0)).sum::<f32>() > 4.0);
    out
}

pub fn read(j: &serde_json::Value) -> Town {
    let rows = |n: &str| -> Vec<Vec<f32>> { j[n].as_array().map_or(Vec::new(), |a| a.iter().map(|r| r.as_array().map_or(Vec::new(), |r| r.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32 * 0.01).collect())).collect()) };
    let extra: Vec<(i32, u8)> = j["houses"].as_array().map_or(Vec::new(), |a| a.iter().map(|h| (h["of"].as_i64().unwrap_or(0) as i32, h["use"].as_i64().unwrap_or(0) as u8)).collect());
    Town {
        homes: village::read(j).into_iter().zip(extra).map(|(real, (of, used))| Home { real, of, used }).collect(),
        holds: rows("holds").iter().flat_map(|r| bends(r.chunks_exact(5).map(|c| (vec2(c[0], c[1]), c[2], c[3], c[4])).collect())).collect(),
        roads: rows("roads").iter().map(|r| (r[0], (r[1] * 100.0).round() as u8, r[2..].chunks_exact(2).map(|c| vec2(c[0], c[1])).collect())).collect(),
        decks: rows("decks").iter().map(|r| (r[0], (r[1] * 100.0).round() as u8, r[2..].chunks_exact(3).map(|c| v3(c[0], c[2], c[1])).collect())).collect(),
        rails: rows("rails").iter().map(|r| ((r[0] * 100.0).round() as u8, r[1..].chunks_exact(3).map(|c| v3(c[0], c[2], c[1])).collect())).collect(),
    }
}

/// Those that would still lie in one plane with a neighbour.
const NUDGED: [i32; 25] = [10, 187, 210, 773, 418, 27, 312, 766, 617, 245, 399, 322, 436, 420, 888, 624, 812, 481, 827, 94, 127, 570, 314, 195, 373];
const WHITE: [f32; 3] = [0.72, 0.71, 0.68];
const IRON: [f32; 3] = [0.10, 0.10, 0.11];

/// Iron railing along x from a to b at z, standing on y.
fn iron(k: &mut Kit, a: f32, b: f32, y: f32, z: f32, back: f32) {
    k.fine(1, |k| {
        k.paint(Mat::Metal, IRON);
        k.wear = 0.12;
        for (p, q) in [((a, back), (a, z)), ((a, z), (b, z)), ((b, z), (b, back))] {
            let (p, q) = (v3(p.0, y, p.1), v3(q.0, y, q.1));
            for h in [0.08, 1.0] {
                k.bar(p + Vec3::Y * h, q + Vec3::Y * h, 0.03, 0.02);
            }
            let n = (p.distance(q) / 0.13) as usize;
            for i in 1..=n {
                let c = p.lerp(q, i as f32 / n.max(1) as f32);
                k.cone(c + Vec3::Y * 0.08, c + Vec3::Y * 1.0, 0.007, 0.007, 3, false);
            }
        }
    });
}

/// Canvas over a shop window: along x from a to b, from height y down.
fn awning(k: &mut Kit, a: f32, b: f32, y: f32, out: f32, col: [f32; 3]) {
    k.sharp = true;
    let n = ((b - a) / 0.24).round().max(1.0) as i32;
    for i in 0..n {
        let x = |i: i32| a + (b - a) * i as f32 / n as f32;
        k.paint(Mat::Plaster, if i % 2 == 0 { col } else { [0.70, 0.68, 0.62] });
        let (p, q) = (v3(x(i), y, 0.02), v3(x(i + 1), y, 0.02));
        let d = v3(0.0, -0.42 * out, out);
        k.quad([p + d, q + d, q, p]);
        k.quad([q + d, p + d, p, q].map(|v| v - Vec3::Y * 0.012));
        let e = Vec3::Y * 0.2;
        k.quad([p + d - e, q + d - e, q + d, p + d]);
        k.quad([q + d - e, p + d - e, p + d, q + d]);
    }
    k.sharp = false;
}

/// Where the rain runs off the ends of a sill or over the eaves the plaster
/// is darker: it fades into the wall, whose material it has.
fn stains(k: &mut Kit, len: f32, holes: &[(f32, f32, f32, f32, bool)], top: &dyn Fn(f32) -> f32, seed: i32) {
    let col = k.col;
    let r = |i: i32| dice(seed, i);
    let mut marks: Vec<(f32, f32, f32, f32, f32)> = Vec::new();
    for (i, h) in holes.iter().enumerate().filter(|h| !h.1 .4) {
        let q = i as i32 * 8;
        for (e, x) in [h.0 - 0.02, h.1 + 0.02, (h.0 + h.1) * 0.5].into_iter().enumerate() {
            let e = e as i32;
            if r(q + e) < 0.75 {
                marks.push((x, h.2 - 0.07, 0.07 + 0.13 * r(q + 3 + e), 0.35 + 1.0 * r(q + 90 + e), 0.60 + 0.25 * r(q + 6 + e)));
            }
        }
    }
    for i in 0..(len / 1.7) as i32 {
        let x = 0.3 + (len - 0.6) * r(700 + i);
        marks.push((x, top(x) - 0.27, 0.10 + 0.22 * r(720 + i), 0.5 + 1.3 * r(740 + i), 0.66 + 0.2 * r(760 + i)));
    }
    let mut done: Vec<[f32; 4]> = Vec::new();
    k.fine(1, |k| for (x, y, w, l, dark) in marks {
        // (not over another window)
        let low = holes.iter().filter(|h| x + w > h.0 - 0.02 && x - w < h.1 + 0.02 && h.3 < y).map(|h| h.3 + 0.03).fold(y - l, f32::max);
        if x - w < 0.05 || x + w > len - 0.05 || y - low < 0.3 || holes.iter().any(|h| x + w > h.0 && x - w < h.1 && h.2 < y - 0.08 && h.3 > y - 0.08) {
            continue;
        }
        // nor over each other
        if done.iter().any(|d| x + w > d[0] && x - w < d[1] && y > d[2] && low < d[3]) {
            continue;
        }
        done.push([x - w, x + w, low, y]);
        let z = 0.007;
        k.paint(Mat::Plaster, col);
        let rim = [v3(x - w, y, z), v3(x - w * 0.7, y - (y - low) * 0.5, z), v3(x, low, z), v3(x + w * 0.7, y - (y - low) * 0.5, z), v3(x + w, y, z)].map(|p| k.vert(p, Vec3::Z));
        k.paint(Mat::Plaster, col.map(|c| c * dark));
        let mid = k.vert(v3(x, y, z), Vec3::Z);
        for e in rim.windows(2) {
            k.tri([mid, e[0], e[1]]);
        }
    });
    k.paint(Mat::Plaster, col);
}

struct Wear {
    plaster: [f32; 3],
    base: [f32; 3],
    trim: [f32; 3],
    shutter: [f32; 3],
    cloth: [f32; 3],
    tiles: [f32; 3],
}

fn wear(of: i32, used: u8) -> Wear {
    let r = |i: i32| dice(of * 37 + 11, i);
    const WALLS: [[f32; 3]; 12] = [[0.70, 0.64, 0.52], [0.73, 0.69, 0.60], [0.68, 0.53, 0.37], [0.71, 0.58, 0.44], [0.69, 0.50, 0.40], [0.75, 0.73, 0.69], [0.66, 0.58, 0.44], [0.72, 0.62, 0.42], [0.74, 0.71, 0.65], [0.62, 0.47, 0.38], [0.71, 0.66, 0.57], [0.66, 0.62, 0.55]];
    let v = 0.92 + 0.12 * r(2);
    let p = if used == 2 { [0.66, 0.60, 0.48] } else { WALLS[(r(1) * 11.99) as usize].map(|c| c * v) };
    let t = 0.88 + 0.3 * r(3);
    Wear {
        plaster: p,
        base: if r(4) < 0.4 { p.map(|c| c * 0.80) } else { [0.50, 0.48, 0.44] },
        trim: if r(5) < 0.5 { WHITE } else { p.map(|c| (c * 1.12).min(0.76)) },
        shutter: [[0.16, 0.28, 0.33], [0.20, 0.31, 0.22], [0.31, 0.19, 0.12], [0.42, 0.47, 0.47], [0.62, 0.61, 0.57], [0.17, 0.24, 0.40], [0.38, 0.16, 0.12]][(r(6) * 6.99) as usize],
        cloth: [[0.50, 0.12, 0.10], [0.13, 0.26, 0.42], [0.62, 0.42, 0.12], [0.16, 0.33, 0.24]][(r(7) * 3.99) as usize],
        // from fresh to bleached to brown
        tiles: { let (u, o) = (0.80 + 0.45 * r(3), r(9)); [0.28 * u, (0.30 + 0.035 * r(8) + 0.02 * o) * u, (0.37 + 0.06 * r(8) + 0.05 * o * o) * u] },
    }
}

/// One of them. `near`: 0 among the houses one flies between, 1 further off,
/// where windows are only drawn on.
pub fn build(k: &mut Kit, h: &Home, g: High, seed: i32, near: bool) {
    let r = |i: i32| dice(seed * 31 + 7, i);
    let c = wear(h.of, h.used);
    let one = |i: i32| dice(h.of * 37 + 11, i);
    let h_ = &h.real;
    // (a few millimetres, so nothing of two neighbours lies in one plane)
    k.place(h_.at + v3((seed % 5) as f32 - 2.0, (seed % 3) as f32, (seed % 7) as f32 - 3.0) * 0.004 + if seed == 420 { v3(-0.012, 0.0, 0.012) } else if NUDGED.contains(&seed) { v3(0.013, 0.006, 0.009) } else { Vec3::ZERO }, 0.0);
    k.grain = if near { 3.4 } else { 9.0 };
    let half = village::reach(h_);
    let area = half.x * half.y * 4.0;
    let high = h_.roof.iter().flatten().fold(0.0f32, |m, p| m.max(p.y));
    // sheds and halls of the railway, barracks
    let hall = half.x.max(half.y) > 24.0;
    let shed = area < 26.0 && high < 4.2;
    let free: Vec<usize> = (0..h_.walls.len()).filter(|i| { let w = &h_.walls[*i]; w.2 < 0.6 && w.0.distance(w.1) > 2.2 }).collect();
    let door = free.iter().copied().max_by(|a, b| { let l = |i: &usize| h_.walls[*i].0.distance(h_.walls[*i].1); l(a).total_cmp(&l(b)) });
    // (what the survey saw hang in the air stands on the ground)
    let held = h_.walls.iter().all(|w| w.2 > 0.6);
    for (i, (a, b, foot, t)) in h_.walls.iter().enumerate() {
        let len = a.distance(*b);
        let d = (*b - *a) / len;
        let f = Affine3A::from_rotation_translation(Quat::from_rotation_y((-d.y).atan2(d.x)), v3(a.x, 0.0, a.y));
        // (the street is what lies before the wall)
        let n = vec2(-d.y, d.x) * 0.6;
        let at = |x: f32| { let p = *a + d * x + n; g(h_.at.x + p.x, h_.at.z + p.y) - h_.at.y };
        let all = (0..=4).map(|q| at(len * q as f32 / 4.0));
        let ground = all.clone().fold(f32::MAX, f32::min);
        let above = all.fold(f32::MIN, f32::max);
        let hangs = *foot > 0.6 && !held;
        let low = if hangs { *foot - 0.3 } else { ground.min(*foot) - 0.6 };
        let line = |x: f32| {
            let w = t.windows(2).find(|w| x <= w[1].0).unwrap_or(&t[t.len() - 2..]);
            w[0].1 + (w[1].1 - w[0].1) * ((x - w[0].0) / (w[1].0 - w[0].0).max(0.01)).clamp(0.0, 1.0)
        };
        let eaves = t[0].1.min(t[t.len() - 1].1);
        let ridge = t.iter().fold(0.0f32, |m, p| m.max(p.1));
        let w = |q: i32| r(100 + i as i32 * 97 + q);
        // floors from the street up; long walls without a street have few windows
        let start = if hangs { foot + 0.2 } else { above };
        const FLOOR: f32 = 2.95;
        let floors = ((eaves - start - 0.25) / FLOOR + 0.12).floor().max(0.0) as i32;
        let blind = shed || hangs && r(40 + i as i32) < 0.5 || w(0) < 0.10 && Some(i) != door;
        let shop = !hangs && !hall && (h.used == 1 || one(9) < 0.30) && Some(i) == door && len > 4.0 && above - ground < 0.7 && eaves > above + 3.0;
        let mut holes: Vec<(f32, f32, f32, f32, bool)> = Vec::new();
        let (mut shops, mut gates, mut balconies) = (Vec::new(), Vec::new(), Vec::new());
        if !blind && len > 1.9 && h.used != 2 {
            let every = if h.used == 3 || hall { 4.2 } else { 2.7 + 0.7 * one(10) };
            let n = ((len - 0.5) / every).round().max(1.0) as i32;
            for q in 0..n {
                let m = len * (q as f32 + 0.5) / n as f32;
                for y in 0..floors + (ridge - eaves > 2.4) as i32 {
                    let c0 = start + FLOOR * y as f32;
                    let top = line(m - 0.7).min(line(m + 0.7));
                    if y == 0 && !hangs {
                        if shop && q != n / 2 && len / n as f32 > 2.5 {
                            holes.push((m - 1.05, m + 1.05, c0 + 0.45, c0 + 2.45, false));
                            shops.push(m);
                        } else if Some(i) == door && q == n / 2 {
                            holes.push((m - 0.5, m + 0.5, c0 + 0.10, c0 + 2.25, true));
                        } else if w(200 + q) < 0.16 && len / n as f32 > 2.7 && above - ground < 0.6 {
                            gates.push((m, c0));
                        } else if w(210 + q) < 0.70 && c0 + 2.4 < top {
                            holes.push((m - 0.42, m + 0.42, c0 + 1.05, c0 + 2.25, false));
                        }
                        continue;
                    }
                    if w(220 + q * 9 + y) < 0.10 {
                        continue;
                    }
                    if y == floors {
                        if c0 + 1.7 < top {
                            holes.push((m - 0.34, m + 0.34, c0 + 0.75, c0 + 1.5, false));
                        }
                    } else if near && !hangs && !hall && one(11) < 0.6 && w(260 + q) < 0.62 && c0 + 2.5 < top {
                        // a door out to a balcony
                        holes.push((m - 0.5, m + 0.5, c0 + 0.08, c0 + 2.25, false));
                        balconies.push((m, c0));
                    } else if c0 + 2.4 < top {
                        holes.push((m - 0.46, m + 0.46, c0 + 0.85, c0 + 2.25, false));
                    }
                }
            }
        }
        if h.used == 2 && len > 4.0 && !hangs {
            // tall narrow windows, one big door
            let n = (len / 4.5).round().max(1.0) as i32;
            for q in 0..n {
                let m = len * (q as f32 + 0.5) / n as f32;
                if Some(i) == door && q == n / 2 {
                    holes.push((m - 0.9, m + 0.9, above + 0.12, above + 3.2, true));
                } else if line(m) > above + 6.0 {
                    holes.push((m - 0.4, m + 0.4, above + 3.0, above + 5.4, false));
                }
            }
        }
        holes.retain(|h| h.0 > 0.12 && h.1 < len - 0.12 && line(h.0).min(line(h.1)) > h.3 + 0.12);
        k.within(f, |k| {
            k.foot = h_.at.y + ground;
            let shut = Some(c.shutter).filter(|_| h.used < 2 && one(12) < 0.86 && shops.is_empty());
            k.paint(Mat::Plaster, if h.used == 3 { [0.60, 0.59, 0.56] } else { c.plaster });
            if near {
                // shop windows have no shutters
                front(k, len, low, &line, t, &holes, c.trim, shut, seed + i as i32);
                // (where a neighbour's gate or shutter lies in the same plane)
                if ![4, 12, 459, 460].contains(&seed) {
                    stains(k, len, &holes, &line, seed * 7 + i as i32);
                }
            } else {
                front(k, len, low, &line, t, &[], c.trim, None, seed);
                k.sharp = true;
                for (q, h) in holes.iter().enumerate() {
                    let quad = |k: &mut Kit, x0: f32, x1: f32, y0: f32, y1: f32, z: f32| k.quad([v3(x0, y0, z), v3(x1, y0, z), v3(x1, y1, z), v3(x0, y1, z)]);
                    k.solid = false;
                    if h.4 {
                        k.paint(Mat::Wood, [0.30, 0.22, 0.16]);
                    } else {
                        k.paint(Mat::Glass, [0.5, 0.5, if w(300 + q as i32) > 0.6 { 0.9 } else { 0.2 }]);
                    }
                    quad(k, h.0, h.1, h.2, h.3, 0.02);
                    if let Some(s) = shut.filter(|_| !h.4) {
                        k.paint(Mat::Wood, s);
                        let e = (h.1 - h.0) * 0.5;
                        quad(k, h.0 - e, h.0 - 0.01, h.2, h.3, 0.035);
                        quad(k, h.1 + 0.01, h.1 + e, h.2, h.3, 0.035);
                    }
                    k.solid = true;
                }
                k.sharp = false;
            }
            for (m, y) in gates {
                k.fine(7, |k| {
                    k.paint(Mat::Sheet, c.shutter.map(|c| c * 0.6 + 0.2));
                    k.block(v3(m - 1.15, y + 0.03, 0.004), v3(m + 1.15, y + 2.15, 0.05), 0.0);
                });
                k.fine(1, |k| {
                    k.paint(Mat::Concrete, c.trim);
                    k.block(v3(m - 1.32, y + 2.17, -0.03), v3(m + 1.32, y + 2.33, 0.075), 0.0);
                });
            }
            if !near {
                return;
            }
            for (m, y) in balconies {
                if m < 0.85 || m > len - 0.85 {
                    continue;
                }
                k.sharp = true;
                k.paint(Mat::Concrete, c.trim.map(|c| c * 0.9));
                k.block(v3(m - 0.80, y - 0.09, -0.03), v3(m + 0.80, y + 0.05, 0.72), 0.0);
                k.sharp = false;
                iron(k, m - 0.77, m + 0.77, y + 0.05, 0.69, 0.02);
                let pots = dice(seed + i as i32 * 5, (m * 9.0) as i32);
                if pots < 0.45 {
                    k.fine(2, |k| for e in [-0.55, -0.2, 0.4] {
                        k.paint(Mat::Plaster, [0.45, 0.23, 0.15]);
                        k.cone(v3(m + e, y + 0.05, 0.5), v3(m + e, y + 0.27, 0.5), 0.09, 0.13, 9, true);
                        k.paint(Mat::Plaster, if pots < 0.2 { [0.42, 0.10, 0.12] } else { [0.13, 0.22, 0.08] });
                        k.lathe(v3(m + e, y + 0.27, 0.5), Vec3::Y, &[(0.06, 0.0), (0.17, 0.10), (0.15, 0.22), (0.0, 0.32)], 7);
                    });
                }
            }
            if !shops.is_empty() {
                // stone below the windows, cloth above
                let (x0, x1) = (0.15, len - 0.15);
                k.fine(7, |k| awning(k, x0, x1, start + 2.92, 1.35, c.cloth));
            }
            if !hangs && !shed && len > 2.4 {
                // a darker foot, chipped by cars, and what the rain runs down
                k.fine(1, |k| {
                    if t.len() == 2 && (t[0].1 - t[1].1).abs() < 0.15 {
                        // two rows of tiles under the eaves
                        k.sharp = true;
                        for (n, e) in [0.10, 0.20].into_iter().enumerate() {
                            k.paint(Mat::Plaster, if n == 0 { [0.47, 0.30, 0.21] } else { c.trim });
                            let y = eaves - 0.24 + 0.11 * n as f32;
                            k.block(v3(0.02, y, 0.004), v3(len - 0.02, y + 0.10, e), 0.0);
                        }
                        k.sharp = false;
                        if w(70) < 0.7 && eaves > above + 2.0 {
                            k.paint(Mat::Metal, [0.42, 0.36, 0.30]);
                            k.wear = 0.3;
                            k.tube(v3(0.12, ground.max(at(0.12)) + 0.02, 0.07), v3(0.12, eaves - 0.26, 0.07), 0.045, 7);
                        }
                    }
                });
                if w(71) < 0.35 && floors > 1 {
                    // cooler of a flat
                    let (x, y) = (len - 0.75, start + FLOOR + 0.2);
                    if holes.iter().all(|h| h.1 + 0.55 < x - 0.4 || h.0 - 0.55 > x + 0.4 || h.3 < y || h.2 > y + 0.6) {
                        k.fine(1, |k| {
                            k.paint(Mat::Metal, [0.66, 0.66, 0.64]);
                            k.wear = 0.15;
                            k.block(v3(x - 0.4, y, 0.08), v3(x + 0.4, y + 0.55, 0.36), 0.01);
                            k.paint(Mat::Metal, IRON);
                            k.disc(v3(x - 0.08, y + 0.28, 0.364), Vec3::Z, 0.21, 14);
                        });
                    }
                }
            }
        });
    }
    // ---- the roof
    let key = |p: Vec3| ((p.x * 50.0).round() as i32, (p.y * 50.0).round() as i32, (p.z * 50.0).round() as i32);
    let edge = |a, b| if a < b { (a, b) } else { (b, a) };
    let tris: Vec<([Vec3; 3], Vec3)> = h_.roof.iter().filter_map(|t| {
        let n = (t[1] - t[0]).cross(t[2] - t[0]);
        if n.length() < 0.02 || n.y.abs() < 0.02 * n.length() { None } else if n.y < 0.0 { Some(([t[0], t[2], t[1]], -n.normalize())) } else { Some((*t, n.normalize())) }
    }).collect();
    let mut edges = std::collections::HashMap::new();
    for (t, _) in &tris {
        for i in 0..3 {
            *edges.entry(edge(key(t[i]), key(t[(i + 1) % 3]))).or_insert(0) += 1;
        }
    }
    // it reaches over the walls that stand free, and not into the neighbours
    let walled = |p: Vec3, q: Vec3| {
        let m = vec2(p.x + q.x, p.z + q.z) * 0.5;
        h_.walls.iter().any(|w| { let d = (w.1 - w.0).normalize(); let s = (m - w.0).dot(d); s > -0.05 && s < w.0.distance(w.1) + 0.05 && (m - w.0).perp_dot(d).abs() < 0.06 })
    };
    let level = tris.iter().all(|t| t.1.y > 0.995);
    let over = if level || shed { 0.0 } else { 0.28 + 0.007 * (seed % 7) as f32 };
    let mut out: std::collections::HashMap<_, Vec<Vec3>> = Default::default();
    for (t, _) in &tris {
        for i in 0..3 {
            let (p, q) = (t[i], t[(i + 1) % 3]);
            if edges[&edge(key(p), key(q))] == 1 && walled(p, q) {
                let n = (q - p).cross(Vec3::Y).with_y(0.0).normalize_or_zero();
                for a in [key(p), key(q)] {
                    let l = out.entry(a).or_default();
                    if l.iter().all(|m| m.dot(n) < 0.8) {
                        l.push(n);
                    }
                }
            }
        }
    }
    let off = |p: Vec3| out.get(&key(p)).map_or(Vec3::ZERO, |l| {
        let s: Vec3 = l.iter().copied().sum();
        if l.len() < 2 { s * over } else { (s / l.iter().map(|n| n.dot(s)).fold(0.0, f32::max).max(0.4)) * over }
    });
    k.foot = -999.0;
    let thick = if level { 0.05 } else { 0.13 };
    let up = Vec3::Y * thick;
    for (t, n) in &tris {
        let q = t.map(|p| { let o = off(p); (o, (n.x * o.x + n.z * o.z) / n.y) });
        // (little steep ones stay as they are)
        let o: [Vec3; 3] = std::array::from_fn(|i| t[i] + q[i].0);
        let far = q.iter().any(|q| q.1.abs() > 0.5) || (o[1] - o[0]).with_y(0.0).cross((o[2] - o[0]).with_y(0.0)).y < 0.01;
        let q: [Vec3; 3] = std::array::from_fn(|i| if far { t[i] } else { t[i] + q[i].0 - Vec3::Y * q[i].1 });
        let tiled = n.y < 0.992;
        k.paint(if tiled { Mat::Shingle } else { Mat::Concrete }, if tiled { c.tiles } else if one(13) < 0.5 { [0.50, 0.44, 0.38] } else { [0.52, 0.51, 0.49] });
        let i = q.map(|p| k.vert(p + up, *n));
        k.tri(i);
        k.paint(Mat::Plaster, c.trim);
        let i = [q[0], q[2], q[1]].map(|p| k.vert(p, -*n));
        k.tri(i);
        k.paint(if tiled { Mat::Plaster } else { Mat::Concrete }, if tiled { [0.40, 0.25, 0.17] } else { [0.52, 0.51, 0.49] });
        for i in 0..3 {
            let (p, s) = (q[i], q[(i + 1) % 3]);
            if edges[&edge(key(t[i]), key(t[(i + 1) % 3]))] == 1 {
                k.quad([p, s, s + up, p + up]);
            }
        }
    }
    if level && area > 20.0 {
        // a wall to lean on around the terrace
        k.sharp = true;
        for (a, b, _, t) in h_.walls.iter().filter(|w| w.0.distance(w.1) > 0.7) {
            let len = a.distance(*b);
            let d = (*b - *a) / len;
            let y = t[0].1 + thick;
            let f = Affine3A::from_rotation_translation(Quat::from_rotation_y((-d.y).atan2(d.x)), v3(a.x, 0.0, a.y));
            let tall = if one(14) < 0.4 { 0.9 } else { 0.35 };
            k.within(f, |k| {
                k.paint(Mat::Plaster, c.plaster);
                k.block(v3(0.21, y, -0.20), v3(len - 0.004, y + tall, -0.004), 0.0);
            });
        }
        k.sharp = false;
    }
    if shed || h.used == 2 {
        return;
    }
    // ---- on it
    if let Some((t, _)) = tris.iter().filter(|t| (t.0[1] - t.0[0]).cross(t.0[2] - t.0[0]).length() > 14.0).max_by(|a, b| { let y = |t: &[Vec3; 3]| t.iter().map(|p| p.y).fold(0.0, f32::max); y(&a.0).total_cmp(&y(&b.0)) }) {
        let top = t.iter().copied().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
        let c0 = top.lerp((t[0] + t[1] + t[2]) / 3.0, 0.5 + 0.2 * r(50));
        let ang = { let e = (t[1] - t[0]).with_y(0.0).normalize_or_zero(); (-e.z).atan2(e.x) };
        k.within(Affine3A::from_rotation_translation(Quat::from_rotation_y(ang), v3(c0.x, 0.0, c0.z)), |k| {
            k.sharp = true;
            let (lo, hi) = (c0.y - 0.7, top.y.max(c0.y) + 0.65);
            k.paint(Mat::Plaster, c.plaster.map(|c| c * 0.92));
            k.block(v3(-0.24, lo, -0.34), v3(0.24, hi, 0.34), 0.0);
            k.paint(Mat::Plaster, [0.44, 0.27, 0.19]);
            k.block(v3(-0.30, hi + 0.001, -0.40), v3(0.30, hi + 0.07, 0.40), 0.0);
            k.sharp = false;
            if near {
                k.fine(1, |k| for z in [-0.18, 0.18] {
                    k.cone(v3(0.0, hi + 0.07, z), v3(0.0, hi + 0.36, z), 0.10, 0.085, 9, true);
                });
                if r(51) < 0.6 {
                    // an aerial tied to it
                    k.fine(1, |k| {
                        k.paint(Mat::Metal, [0.50, 0.50, 0.50]);
                        k.wear = 0.3;
                        let p = v3(0.27, hi - 0.4, 0.0);
                        k.cone(p, p + Vec3::Y * 2.4, 0.018, 0.018, 5, true);
                        k.cone(p + v3(-0.5, 2.25, 0.0), p + v3(0.55, 2.25, 0.0), 0.009, 0.009, 4, true);
                        for i in 0..7 {
                            let x = -0.45 + i as f32 * 0.15;
                            let l = 0.32 - 0.02 * i as f32;
                            k.cone(p + v3(x, 2.262, -l), p + v3(x, 2.262, l), 0.006, 0.006, 3, true);
                        }
                    });
                }
            }
        });
    }
}

/// A wall against the ground. `like`: material, colour, how high it stands
/// over the ground behind it; as it comes if not given.
pub fn hold(k: &mut Kit, h: &Hold, g: High, seed: i32, like: Option<(Mat, [f32; 3], f32)>) {
    let l = &h.0;
    if l.len() < 2 {
        return;
    }
    let n = l.len();
    // which way it looks: to the right of its line
    let side: Vec<Vec2> = (0..n).map(|i| {
        let d = |a: usize, b: usize| (l[b].0 - l[a].0).normalize_or_zero();
        let (p, q) = (if i > 0 { d(i - 1, i) } else { d(0, 1) }, if i + 1 < n { d(i, i + 1) } else { d(n - 2, n - 1) });
        let m = (p + q).normalize_or_zero();
        vec2(-m.y, m.x) / m.dot(p).clamp(0.7, 1.0)
    }).collect();
    let stone = dice(seed, 1) < 0.72;
    let t = 0.86 + 0.25 * dice(seed, 2);
    let col = if stone { super::harbor::STONE.map(|c| c * t) } else { [0.56 * t, 0.53 * t, 0.47 * t] };
    let mat = if stone { Mat::Stone } else { Mat::Plaster };
    let tall = (0..n).map(|i| l[i].1 - l[i].2).fold(0.0, f32::max);
    let ledge = if tall > 2.4 && dice(seed, 3) < 0.6 { 0.75 } else { 0.14 };
    let (mat, col, ledge) = like.unwrap_or((mat, col, ledge));
    k.place(Vec3::ZERO, 0.0);
    let from = k.v.len();
    let mut along = 0.0;
    let at = |i: usize, o: f32, y: f32| { let p = l[i].0 + side[i] * o; v3(p.x, y, p.y) };
    for i in 0..n - 1 {
        let foot = |i: usize| l[i].2.min({ let p = l[i].0 + side[i] * 0.3; g(p.x, p.y) }) - 0.7;
        let top = |i: usize| l[i].1 + ledge;
        let (a, b) = (i, i + 1);
        if at(a, 0.0, 0.0).distance(at(b, 0.0, 0.0)) < 0.05 || (at(b, -0.6, 0.0) - at(a, -0.6, 0.0)).dot(at(b, 0.05, 0.0) - at(a, 0.05, 0.0)) <= 0.0 {
            continue;
        }
        k.foot = l[a].2;
        k.paint(mat, col);
        k.quad([at(a, 0.0, foot(a)), at(b, 0.0, foot(b)), at(b, 0.0, top(b)), at(a, 0.0, top(a))]);
        // a joint every nine metres
        let (p, q) = (at(a, 0.0, 0.0), at(b, 0.0, 0.0));
        let len = p.distance(q);
        let mut x = 9.0 - along % 9.0;
        while tall > 2.4 && x < len - 0.2 && len > 0.5 {
            if x > 0.2 {
                let (t, d) = (x / len, (q - p) / len);
                let o = p.lerp(q, t) + v3(-d.z, 0.0, d.x) * 0.006;
                let (y0, y1) = (foot(a) + (foot(b) - foot(a)) * t, top(a) + (top(b) - top(a)) * t);
                k.fine(1, |k| {
                    k.paint(mat, col.map(|c| c * 0.35));
                    k.quad([o + v3(0.0, y0, 0.0), o + d * 0.05 + v3(0.0, y0, 0.0), o + d * 0.05 + v3(0.0, y1, 0.0), o + v3(0.0, y1, 0.0)]);
                });
            }
            x += 9.0;
        }
        along += len;
        let w = |i: usize| l[i].3.clamp(0.35, 0.55);
        k.quad([at(b, -w(b), top(b) - 1.6), at(a, -w(a), top(a) - 1.6), at(a, -w(a), top(a)), at(b, -w(b), top(b))]);
        // its cap stands out a little
        let c = 0.045;
        k.paint(Mat::Concrete, [0.55, 0.53, 0.48]);
        k.foot = -999.0;
        let q = |i: usize, o: f32, y: f32| at(i, o, top(i) + y);
        k.quad([q(a, c, 0.07), q(b, c, 0.07), q(b, -w(b) - c, 0.07), q(a, -w(a) - c, 0.07)]);
        k.quad([q(a, c, 0.0), q(b, c, 0.0), q(b, c, 0.07), q(a, c, 0.07)]);
        k.quad([q(b, -w(b) - c, 0.0), q(a, -w(a) - c, 0.0), q(a, -w(a) - c, 0.07), q(b, -w(b) - c, 0.07)]);
        k.quad([q(b, c, 0.0), q(a, c, 0.0), q(a, 0.0, 0.0), q(b, 0.0, 0.0)]);
        // both ends
        for (e, s) in [(a, true), (b, false)] {
            if e != 0 && e != n - 1 {
                continue;
            }
            let v = [at(e, -w(e), foot(e)), at(e, 0.0, foot(e)), at(e, 0.0, top(e)), at(e, -w(e), top(e))];
            let v2 = [q(e, -w(e) - c, 0.0), q(e, c, 0.0), q(e, c, 0.07), q(e, -w(e) - c, 0.07)];
            let turn = |v: [Vec3; 4]| if s { v } else { [v[1], v[0], v[3], v[2]] };
            k.quad(turn(v2));
            k.paint(mat, col);
            k.quad(turn(v));
            k.paint(Mat::Concrete, [0.55, 0.53, 0.48]);
        }
        // what lies behind the wall is filled up to it
        let back = |i: usize| at(i, -l[i].3 - 0.1, 0.0);
        if l[a].3.max(l[b].3) > 0.55 && (back(b) - back(a)).dot(at(b, 0.0, 0.0) - at(a, 0.0, 0.0)) > 0.0 {
            k.paint(Mat::Concrete, [0.30, 0.285, 0.26]);
            let y = |i: usize| l[i].1 + 0.02;
            k.quad([at(a, -w(a), y(a)), at(b, -w(b), y(b)), at(b, -l[b].3 - 0.1, y(b)), at(a, -l[a].3 - 0.1, y(a))]);
        }
    }
    let low = l.iter().map(|c| c.2).fold(f32::MAX, f32::min);
    k.weather(from, mat, low.max(-0.5), low + tall);
}
