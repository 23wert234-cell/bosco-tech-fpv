//! What lies around the quarry: houses with their real roofs, the motorway on
//! its viaduct, car parks, vineyards, the pit's roads and machines.
use super::*;

/// A place seen from above.
fn on(g: &Ground, x: f32, z: f32) -> Vec3 {
    v3(x, g.at(x, z), z)
}

/// Frame at `a` whose x runs level to `b`, z looks to the right of it.
fn along(a: Vec3, b: Vec3) -> (Affine3A, f32) {
    let d = v3(b.x - a.x, 0.0, b.z - a.z);
    let l = d.length();
    let d = d / l.max(1e-4);
    (Affine3A::from_mat3_translation(macroquad::math::Mat3::from_cols(d, Vec3::Y, d.cross(Vec3::Y)), a), l)
}

struct House {
    p: Vec<Vec3>,
    t: Vec<[usize; 3]>,
    col: [f32; 3],
    /// share of the roof under solar panels
    sun: f32,
    open: bool,
    tank: bool,
    lo: Vec3,
    hi: Vec3,
    area: f32,
}

impl House {
    /// Height of the roof here, the highest if there are several.
    fn top(&self, x: f32, z: f32) -> Option<f32> {
        if x < self.lo.x || x > self.hi.x || z < self.lo.z || z > self.hi.z {
            return None;
        }
        self.t.iter().filter_map(|t| {
            let [a, b, c] = t.map(|i| self.p[i]);
            let d = (b.z - c.z) * (a.x - c.x) + (c.x - b.x) * (a.z - c.z);
            if d.abs() < 1e-4 {
                return None;
            }
            let u = ((b.z - c.z) * (x - c.x) + (c.x - b.x) * (z - c.z)) / d;
            let v = ((c.z - a.z) * (x - c.x) + (a.x - c.x) * (z - c.z)) / d;
            (u >= -1e-3 && v >= -1e-3 && u + v <= 1.001).then(|| a.y * u + b.y * v + c.y * (1.0 - u - v))
        }).reduce(f32::max)
    }

    /// The rim of its roofs in straight pieces, clockwise as a map shows it.
    fn rim(&self) -> Vec<(Vec3, Vec3)> {
        let mut edges: std::collections::BTreeMap<(usize, usize), i32> = Default::default();
        for t in &self.t {
            for k in 0..3 {
                *edges.entry((t[k], t[(k + 1) % 3])).or_default() += 1;
            }
        }
        let mut next: std::collections::BTreeMap<usize, usize> = Default::default();
        for (a, b) in edges.keys() {
            if !edges.contains_key(&(*b, *a)) {
                next.insert(*a, *b);
            }
        }
        let mut out: Vec<(Vec3, Vec3)> = Vec::new();
        while let Some((&first, _)) = next.iter().next() {
            let mut line = vec![first];
            let mut at = first;
            while let Some(b) = next.remove(&at) {
                line.push(b);
                at = b;
            }
            let from = out.len();
            for w in line.windows(2) {
                let (a, b) = (self.p[w[0]], self.p[w[1]]);
                if v3(b.x - a.x, 0.0, b.z - a.z).length() < 0.15 {
                    continue;
                }
                if out.len() > from {
                    let last = out.last_mut().unwrap();
                    let (d, e) = ((last.1 - last.0).normalize(), (b - a).normalize());
                    if d.dot(e) > 0.9994 && last.1.distance(a) < 0.3 {
                        last.1 = b;
                        continue;
                    }
                }
                out.push((a, b));
            }
        }
        out
    }
}

fn read(j: &serde_json::Value) -> Vec<House> {
    j["houses"].as_array().map(Vec::as_slice).unwrap_or_default().iter().map(|h| {
        let q = floats(&h["p"]);
        let p: Vec<Vec3> = q.chunks_exact(3).map(|q| v3(q[0] / 5.0, q[1] / 10.0, q[2] / 5.0)).collect();
        let mut area = 0.0;
        let t = floats(&h["t"]).chunks_exact(3).filter_map(|t| {
            let t = [0, 1, 2].map(|k| t[k] as usize);
            let n = (p[t[1]] - p[t[0]]).cross(p[t[2]] - p[t[0]]);
            area += n.y.abs() * 0.5;
            // upright ones are walls
            (n.y.abs() > 0.02 * n.length().max(0.01)).then_some(if n.y > 0.0 { t } else { [t[0], t[2], t[1]] })
        }).collect();
        let c = floats(&h["c"]);
        let (lo, hi) = p.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |b, p| (b.0.min(*p), b.1.max(*p)));
        House { p, t, col: [c[0] / 255.0, c[1] / 255.0, c[2] / 255.0], sun: h["sun"].as_f64().unwrap_or(0.0) as f32, // (stores are filed as open, too)
        open: h["open"] == 1 && area < 700.0, tank: h["tank"] == 1, lo, hi, area }
    }).collect()
}

/// Halls one can fly through; the houses of the data there are left out.
pub const HALLS: [(f32, f32, f32, f32, f32, f32, [f32; 3]); 3] = [
    // middle, turn, half sizes, height at the eaves
    (-102.6, -267.0, 0.80, 13.0, 11.6, 9.0, [0.72, 0.72, 0.70]),
    (-142.0, -149.6, 0.0, 21.6, 7.4, 7.4, [0.60, 0.63, 0.65]),
    (-59.0, -123.4, 0.05, 7.6, 8.4, 8.6, [0.70, 0.70, 0.67]),
];

pub fn build(k: &mut Kit, g: &Ground, d: &Data) {
    (k.grain, k.sharp) = (11.0, true);
    motorway(k, g, &d.wide);
    houses(k, g, &read(&d.j));
}

/// The rest of it, for another core.
pub fn build_more(k: &mut Kit, g: &Ground, d: &Data) {
    k.sharp = true;
    halls(k, g);
    away(k, &floats(&d.j["away"]), &d.wide);
    cars(k, g);
    pit(k, g);
    lamps(k, g);
}

// ---- houses ----

/// Houses whose roofs lie over each other in the survey: plainer edges.
const ODD: [usize; 13] = [0, 2, 3, 8, 12, 24, 30, 38, 39, 42, 52, 71, 79];

fn houses(k: &mut Kit, g: &Ground, all: &[House]) {
    for (n, h) in all.iter().enumerate() {
        let c = (h.lo + h.hi) * 0.5;
        // the works are built by hand
        let mine = c.x > -108.0 && c.x < 98.0 && c.z > -118.0 && c.z < 90.0;
        // a shed over the rails
        let rails = c.x > -206.0 && c.x < -188.0 && c.z > -366.0 && c.z < -346.0;
        if mine || rails || h.t.is_empty() || HALLS.iter().any(|a| vec2(a.0 - c.x, a.1 - c.z).length() < a.3.max(a.4)) {
            continue;
        }
        k.thing(format!("house {n}"), Kind::Stands, &["house", "silo", "motorway"]);
        let s = n as i32;
        if h.tank {
            silo(k, g, h);
            continue;
        }
        let foot = h.rim().iter().map(|e| g.at(e.0.x, e.0.z).min(g.at(e.1.x, e.1.z))).fold(f32::MAX, f32::min);
        k.foot = foot;
        let hall = h.area > 330.0;
        let red = h.col[0] > h.col[2] * 1.3;
        let roof = h.col.map(|c| (c * 1.02).clamp(0.14, 0.86));
        let wall = if hall {
            [[0.68, 0.68, 0.65], [0.60, 0.63, 0.65], [0.74, 0.72, 0.66], [0.50, 0.54, 0.57], [0.70, 0.66, 0.58]][(dice(s, 1) * 5.0) as usize % 5]
        } else {
            [[0.80, 0.76, 0.66], [0.78, 0.77, 0.73], [0.72, 0.64, 0.52], [0.68, 0.67, 0.64]][(dice(s, 1) * 4.0) as usize % 4]
        };
        // the roof
        k.paint(if hall && !red { M::Sheet } else { M::Concrete }, roof);
        let odd = ODD.contains(&n);
        for t in &h.t {
            let p = t.map(|i| h.p[i] + if odd { Vec3::Y * 0.003 * (i % 17) as f32 } else { Vec3::ZERO });
            let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
            let i = p.map(|p| k.vert(p, n));
            k.tri(i);
            if h.open {
                let i = [p[0], p[2], p[1]].map(|p| k.vert(p - Vec3::Y * 0.14, -n));
                k.tri(i);
            }
        }
        let flat = h.t.iter().all(|t| { let p = t.map(|i| h.p[i]); (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero().y > 0.985 });
        let rim = h.rim();
        let mut set = Vec::new();
        for (i, (a, b)) in rim.iter().copied().enumerate() {
            let (at, l) = along(a, b);
            // the wall of a higher part of the house is there already
            let d = (b - a).with_y(0.0).normalize_or_zero();
            let covered = rim.iter().enumerate().any(|(j, (c, e))| {
                let f = (*e - *c).with_y(0.0);
                let on = |p: Vec3| { let q = (p - *c).with_y(0.0); (q.dot(f.normalize_or_zero()), q.cross(f.normalize_or_zero()).length()) };
                let (p, q) = (on(a), on(b));
                j != i && f.normalize_or_zero().dot(d) > 0.998 && p.1.max(q.1) < 0.12 && p.0 > -0.25 && q.0 < f.length() + 0.25 && (c.y.min(e.y), j) > (a.y.min(b.y), i)
            });
            let low = v3(a.x, foot, a.z);
            let s = s * 131 + i as i32;
            // what covers a step inside the house needs no windows
            let out = at.transform_vector3(Vec3::Z);
            let q = (a + b) * 0.5 + out * 0.7;
            let hidden = all.iter().filter_map(|h| h.top(q.x, q.z)).any(|t| t > a.y.min(b.y) - 0.6);
            // two walls in one line: no windows where they overlap
            let double = rim.iter().enumerate().any(|(j, (c, e))| {
                let f = (*e - *c).with_y(0.0);
                let u = f.normalize_or_zero();
                let on = |p: Vec3| { let q = (p - *c).with_y(0.0); (q.dot(u), q.cross(u).length()) };
                let (p, q) = (on(a), on(b));
                j != i && u.dot(d) > 0.985 && p.1.min(q.1) < if odd { 1.5 } else { 0.4 } && q.0.min(f.length()) - p.0.max(0.0) > 0.3
            });
            if h.open {
                if !double {
                    posts(k, g, a, b, i, &mut set);
                }
            } else if !covered {
                k.paint(if hall { M::Sheet } else { M::Concrete }, wall);
                // (walls in one line lie a hair behind each other)
                let o = out * -0.0031 * (i % if odd { 31 } else { 9 }) as f32;
                k.quad([v3(a.x, foot - 0.6, a.z) + o, v3(b.x, foot - 0.6, b.z) + o, b + o, a + o]);
            }
            // the edge of the roof
            if l > 1.0 && !odd {
                k.paint(M::Metal, if red { [0.42, 0.33, 0.28] } else { [0.50, 0.51, 0.50] });
                k.wear = 0.25;
                let up = if flat && hall { 0.42 } else { 0.05 };
                let o = out * (0.05 + 0.0029 * (i % 31) as f32) + Vec3::Y * 0.0029 * (i % 29) as f32;
                let e = d * (0.04 + 0.0029 * (i % 23) as f32);
                k.bar(a - e + o + Vec3::Y * (up * 0.5 - 0.1), b + e + o + Vec3::Y * (up * 0.5 - 0.1), 0.22, up + 0.24);
            }
            let high = a.y.min(b.y) - foot;
            if hidden || covered || double || h.open || high < 2.3 || l < if [2, 8, 38].contains(&n) { 40.0 } else if odd { 14.0 } else { 2.6 } {
                continue;
            }
            let (at, _) = along(low, v3(b.x, foot, b.z));
            k.within(at, |k| if hall { hall_front(k, l, high, s) } else { house_front(k, l, high, s) });
        }
        on_top(k, h, s, flat);
    }
}

/// A pane with a frame, stuck to a wall.
fn pane(k: &mut Kit, x0: f32, x1: f32, y0: f32, y1: f32, s: i32) {
    k.paint(M::Metal, [0.34, 0.36, 0.37]);
    k.wear = 0.12;
    // (nobody sees its narrow sides)
    k.fine(1, |k| for (a, b) in [((x0 - 0.07, y0 - 0.07), (x1 + 0.07, y0)), ((x0 - 0.07, y1), (x1 + 0.07, y1 + 0.07)), ((x0 - 0.07, y0), (x0, y1)), ((x1, y0), (x1 + 0.07, y1))] {
        k.quad([v3(a.0, a.1, 0.045), v3(b.0, a.1, 0.045), v3(b.0, b.1, 0.045), v3(a.0, b.1, 0.045)]);
    });
    k.paint(M::Glass, [0.5 + 0.2 * dice(s, 71), 0.5, if dice(s, 72) > 0.62 { 0.9 } else { 0.2 }]);
    k.quad([v3(x0, y0, 0.03), v3(x1, y0, 0.03), v3(x1, y1, 0.03), v3(x0, y1, 0.03)]);
    if x1 - x0 > 1.6 {
        k.paint(M::Metal, [0.34, 0.36, 0.37]);
        k.fine(1, |k| {
            let n = ((x1 - x0) / 1.2) as i32;
            for i in 1..n {
                let x = mix(x0, x1, i as f32 / n as f32);
                k.quad([v3(x - 0.03, y0, 0.045), v3(x + 0.03, y0, 0.045), v3(x + 0.03, y1, 0.045), v3(x - 0.03, y1, 0.045)]);
            }
        });
    }
}

fn door(k: &mut Kit, x: f32, w: f32, h: f32, col: [f32; 3], sheet: bool) {
    k.paint(M::Metal, [0.40, 0.41, 0.41]);
    k.wear = 0.3;
    for (a, b) in [((x - 0.12, -0.1), (x, h)), ((x + w, -0.1), (x + w + 0.12, h)), ((x - 0.12, h), (x + w + 0.12, h + 0.14))] {
        k.block(v3(a.0, a.1, 0.007), v3(b.0, b.1, 0.1), 0.0);
    }
    k.paint(if sheet { M::Sheet } else { M::Metal }, col);
    // (in front of the plinth)
    k.quad([v3(x, -0.1, 0.083), v3(x + w, -0.1, 0.083), v3(x + w, h, 0.083), v3(x, h, 0.083)]);
}

fn hall_front(k: &mut Kit, l: f32, h: f32, s: i32) {
    // a plinth, gates, and panes high up between them
    k.paint(M::Concrete, [0.58, 0.57, 0.54]);
    k.block(v3(-0.047, -0.6 - 0.007 * (s % 19) as f32, -0.02 - 0.004 * (s % 7) as f32), v3(l + 0.047, 0.55 + 0.0031 * (s % 23) as f32, 0.056 + 0.0029 * (s % 8) as f32), 0.0);
    let n = (l / 7.0).floor().max(1.0);
    let step = l / n;
    let tint = [[0.55, 0.57, 0.58], [0.30, 0.40, 0.50], [0.62, 0.60, 0.55], [0.52, 0.24, 0.18]][(dice(s, 3) * 4.0) as usize % 4];
    for i in 0..n as i32 {
        let x = (i as f32 + 0.5) * step;
        let d = dice(s, 10 + i);
        if h > 4.4 && step > 5.0 && d < 0.34 {
            door(k, x - 1.9, 3.8, 3.9, tint, true);
            // a lamp over it
            k.fine(1, |k| {
                k.paint(M::Metal, [0.25; 3]);
                k.block(v3(x - 0.2, 4.35, 0.002), v3(x + 0.2, 4.5, 0.3), 0.02);
            });
        } else {
            if d > 0.86 {
                door(k, x - 0.55, 1.1, 2.1, [0.35, 0.40, 0.43], false);
            } else if h < 7.0 || d > 0.6 {
                pane(k, x - step * 0.36, x + step * 0.36, 1.2, (h - 0.5).min(2.5), s + i);
            }
            if h > 5.2 {
                pane(k, x - step * 0.4, x + step * 0.4, h - 1.9, h - 0.8, s + i + 50);
            }
        }
    }
    // rain pipes
    k.paint(M::Metal, ZINC);
    k.wear = 0.2;
    k.fine(1, |k| for x in [0.4, l - 0.4] {
        k.cone(v3(x, 0.05, 0.12), v3(x, h - 0.3, 0.12), 0.06, 0.06, 6, false);
    });
}

fn house_front(k: &mut Kit, l: f32, h: f32, s: i32) {
    let floors = ((h - 0.3) / 2.8).floor().max(1.0) as i32;
    let n = (l / 3.3).floor().max(1.0) as i32;
    for f in 0..floors {
        for i in 0..n {
            let x = (i as f32 + 0.5) * l / n as f32;
            let y = f as f32 * 2.8;
            let d = dice(s, 20 + i + f * 17);
            if f == 0 && i == (dice(s, 5) * n as f32) as i32 && dice(s, 6) > 0.45 {
                door(k, x - 0.5, 1.0, 2.05, [0.36, 0.26, 0.19], false);
            } else if d > 0.16 && y + 2.3 < h {
                pane(k, x - 0.55, x + 0.55, y + 0.95, y + 2.15, s + i + f * 9);
                // shutters folded back
                if dice(s, 7) > 0.5 {
                    let c = [[0.24, 0.36, 0.30], [0.42, 0.24, 0.18], [0.45, 0.46, 0.44]][(dice(s / 131, 8) * 3.0) as usize % 3];
                    k.paint(M::Metal, c);
                    k.wear = 0.2;
                    for (a, b) in [(x - 1.18, x - 0.64), (x + 0.64, x + 1.18)] {
                        k.block(v3(a, y + 0.9, 0.011), v3(b, y + 2.2, 0.05), 0.0);
                    }
                }
            }
        }
    }
}

fn posts(k: &mut Kit, g: &Ground, a: Vec3, b: Vec3, i: usize, set: &mut Vec<Vec3>) {
    let l = a.distance(b);
    if l < 2.0 {
        return;
    }
    let n = (l / 6.0).ceil().max(1.0) as usize;
    // (none in line with its neighbours)
    let down = Vec3::Y * 0.0043 * (i % 7) as f32;
    let into = (b - a).normalize().cross(Vec3::Y) * -(0.25 + 0.0037 * (i % 5) as f32) - down;
    k.paint(M::Metal, [0.42, 0.44, 0.44]);
    k.wear = 0.4;
    let d = (b - a) / l * 0.2;
    k.girder(a + d + into - Vec3::Y * 0.28, b - d + into - Vec3::Y * 0.28, 0.16, 0.24);
    for i in 0..n {
        let p = (a + d).lerp(b - d, i as f32 / n as f32) + into;
        if set.iter().any(|q: &Vec3| q.distance(p.with_y(0.0)) < 1.2) {
            continue;
        }
        set.push(p.with_y(0.0));
        k.girder(v3(p.x, g.at(p.x, p.z) - 0.1, p.z), p - Vec3::Y * 0.42, 0.18, 0.18);
    }
}

/// Solar panels, skylights and vents.
fn on_top(k: &mut Kit, h: &House, s: i32, flat: bool) {
    let rim = h.rim();
    let Some((a, b)) = rim.iter().max_by(|a, b| a.0.distance(a.1).total_cmp(&b.0.distance(b.1))) else { return };
    let u = v3(b.x - a.x, 0.0, b.z - a.z).normalize();
    let w = v3(-u.z, 0.0, u.x);
    let mid = (h.lo + h.hi) * 0.5;
    let r = (h.hi - h.lo).length() * 0.5;
    let place = |x: f32, y: f32| mid + u * x + w * y;
    // the roof is even under all four corners
    let even = |x: f32, y: f32, dx: f32, dy: f32| -> Option<[Vec3; 4]> {
        let q = [(-dx, dy), (dx, dy), (dx, -dy), (-dx, -dy)].map(|(a, b)| { let p = place(x + a, y + b); (p, h.top(p.x, p.z)) });
        let q = [q[0].1.map(|y| q[0].0.with_y(y))?, q[1].1.map(|y| q[1].0.with_y(y))?, q[2].1.map(|y| q[2].0.with_y(y))?, q[3].1.map(|y| q[3].0.with_y(y))?];
        let c = place(x, y);
        let m = h.top(c.x, c.z)?;
        ((q[0].y + q[2].y) * 0.5 - m).abs().max(((q[1].y + q[3].y) * 0.5 - m).abs()).lt(&0.06).then_some(q)
    };
    let mut full: Vec<Vec3> = Vec::new();
    if h.sun > 0.22 {
        let (dx, dy) = (6.0, 2.1);
        for i in (-r / dx) as i32..=(r / dx) as i32 {
            for j in (-r / dy) as i32..=(r / dy) as i32 {
                if (i.rem_euclid(5) == 4) || dice(s, 300 + i * 40 + j) < 0.04 {
                    continue;
                }
                let Some(q) = even(i as f32 * dx, j as f32 * dy, dx * 0.5 + 0.3, dy * 0.5 + 0.35) else { continue };
                let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or_zero();
                let n = if n.y < 0.0 { -n } else { n };
                let m = (q[0] + q[1] + q[2] + q[3]) * 0.25;
                let (e, f) = ((q[1] - q[0]).normalize(), (q[3] - q[0]).normalize());
                let q = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)].map(|(a, b): (f32, f32)| m + e * a * (dx * 0.5 - 0.14) + f * b * (dy * 0.5 - 0.07) + n * 0.14);
                let q = if (q[1] - q[0]).cross(q[3] - q[0]).y > 0.0 { q } else { [q[3], q[2], q[1], q[0]] };
                k.paint(M::Glass, [0.02, 0.03, 0.0]);
                k.quad(q);
                k.paint(M::Metal, [0.55, 0.56, 0.57]);
                k.wear = 0.0;
                k.fine(1, |k| for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
                    let (a, b) = (q[0].lerp(q[1], t) + n * 0.01, q[3].lerp(q[2], t) + n * 0.01);
                    let e = (q[1] - q[0]).normalize() * 0.025;
                    k.quad([a - e, a + e, b + e, b - e]);
                });
                full.push(m);
            }
        }
    }
    if flat && h.area > 260.0 {
        let step = 11.0;
        for i in (-r / step) as i32..=(r / step) as i32 {
            for j in (-r / step) as i32..=(r / step) as i32 {
                let (x, y) = (i as f32 * step, j as f32 * step);
                let Some(q) = even(x, y, 1.6, 1.6) else { continue };
                let m = (q[0] + q[2]) * 0.5;
                if full.iter().any(|f| f.distance(m) < 5.0) {
                    continue;
                }
                let d = dice(s, 500 + i * 31 + j);
                k.within(along(m, m + u).0, |k| {
                    if d < 0.62 {
                        k.paint(M::Metal, [0.62, 0.63, 0.62]);
                        k.wear = 0.15;
                        k.block(v3(-0.9, -0.1, -0.9), v3(0.9, 0.34, 0.9), 0.0);
                        k.paint(M::Glass, [0.8, 0.8, 0.6]);
                        k.quad([v3(-0.78, 0.38, 0.78), v3(0.78, 0.38, 0.78), v3(0.78, 0.38, -0.78), v3(-0.78, 0.38, -0.78)]);
                    } else if d < 0.78 {
                        k.paint(M::Metal, [0.66, 0.67, 0.66]);
                        k.wear = 0.2;
                        k.block(v3(-1.5, 0.25, -0.8), v3(1.5, 1.5, 0.8), 0.04);
                        for x in [-1.2, 1.2] {
                            k.block(v3(x - 0.1, -0.1, -0.7), v3(x + 0.1, 0.26, 0.7), 0.0);
                        }
                        k.paint(M::Metal, [0.16; 3]);
                        k.disc(v3(-0.7, 1.52, 0.0), Vec3::Y, 0.55, 14);
                        k.disc(v3(0.7, 1.52, 0.0), Vec3::Y, 0.55, 14);
                    }
                });
            }
        }
    }
}

/// Silo on legs with a cone below.
fn silo(k: &mut Kit, g: &Ground, h: &House) {
    let c = (h.lo + h.hi) * 0.5;
    let r = (h.hi.x - h.lo.x).min(h.hi.z - h.lo.z) * 0.5;
    let y = g.at(c.x, c.z);
    let high = h.hi.y - y;
    k.foot = y;
    k.paint(M::Metal, [0.74, 0.74, 0.71]);
    k.wear = 0.26;
    if high < 6.0 {
        k.lathe(v3(c.x, y - 0.3, c.z), Vec3::Y, &[(r, 0.0), (r, high + 0.1), (r * 0.7, high + 0.3), (0.0, high + 0.36)], 24);
        return;
    }
    k.lathe(v3(c.x, y + 2.3, c.z), Vec3::Y, &[(0.0, 0.0), (0.3, 0.0), (0.32, 0.4), (r, 0.4 + r * 1.2), (r, high - 2.5), (r * 0.75, high - 2.3), (0.0, high - 2.2)], 24);
    for i in 0..4 {
        let (s, e) = (i as f32 * FRAC_PI_2 + 0.785).sin_cos();
        let p = v3(c.x + e * r * 0.9, 0.0, c.z + s * r * 0.9);
        let y0 = g.at(p.x, p.z);
        k.paint(M::Metal, [0.44, 0.46, 0.46]);
        k.girder(v3(p.x, y0 - 0.1, p.z), v3(p.x, y + 3.4 + r * 1.2, p.z), 0.2, 0.2);
        k.paint(M::Concrete, [0.6, 0.59, 0.56]);
        k.block(v3(p.x - 0.35, y0 - 0.6, p.z - 0.35), v3(p.x + 0.35, y0 + 0.12, p.z + 0.35), 0.03);
    }
    k.paint(M::Metal, [0.74, 0.62, 0.20]);
    k.fine(1, |k| for i in 0..16 {
        let a = |i: i32| { let (s, e) = (i as f32 / 16.0 * PI * 2.0).sin_cos(); v3(c.x + e * r * 0.97, h.hi.y + 1.0, c.z + s * r * 0.97) };
        k.cone(a(i), a(i + 1), 0.025, 0.025, 5, false);
        k.cone(a(i) - Vec3::Y * 1.05, a(i), 0.025, 0.025, 5, false);
    });
}

fn halls(k: &mut Kit, g: &Ground) {
    k.grain = 7.0;
    for (n, (x, z, yaw, a, b, h, wall)) in HALLS.into_iter().enumerate() {
        k.thing(format!("hall {n}"), Kind::Stands, &[]);
        let foot = g.at(x, z) + 0.04;
        k.place(v3(x, 0.0, z), yaw);
        let s = Shed { lo: vec2(-a, -b), hi: vec2(a, b), foot, top: (foot + h, foot + h + 1.1), base: 1.0, out: [0.5, 0.5], wall };
        let gate = |c: f32, w: f32| hole(c, w, 0.0, h - 2.6, Fill::Open);
        let n = (a / 3.2) as i32;
        let mut long: Vec<Hole> = vec![gate(a * 0.55, 5.0), gate(a * 1.45, 5.0)];
        long.extend((0..n).map(|i| hole((i as f32 + 0.5) * 2.0 * a / n as f32, 2.6, h - 1.9, h - 0.9, Fill::Window(4, 1))));
        s.build(k, [&long, &long, &[gate(b, 5.4)], &[gate(b, 5.4)]], &[]);
    }
    k.grain = 2.6;
}

/// Houses outside the map: a box and its roof each.
fn away(k: &mut Kit, list: &[f32], r: &Relief) {
    k.thing("town", Kind::Grows, &[]);
    k.solid = false;
    k.grain = 400.0;
    for (i, a) in list.chunks_exact(9).enumerate() {
        let (x, z, w, d, top) = (a[0], a[1], a[2] * 0.5, a[3] * 0.5, a[5]);
        // (the turn grows from x to z)
        k.at = Affine3A::from_rotation_translation(Quat::from_rotation_y(-a[4].to_radians()), v3(x, 0.0, z));
        let y = r.at(x, z);
        k.foot = y;
        let h = (top - y).clamp(3.0, 30.0);
        let small = a[2] * a[3] < 260.0;
        let ridge = if small { 1.0 } else { 0.0 };
        let (e, t) = (y + h - ridge * 2.0, y + h);
        let t0 = 0.60 + 0.2 * dice(i as i32, 3);
        k.paint(M::Concrete, [t0, t0 * 0.97, t0 * 0.90]);
        let c = [v3(-w, 0.0, d), v3(w, 0.0, d), v3(w, 0.0, -d), v3(-w, 0.0, -d)];
        for i in 0..4 {
            let (a, b) = (c[i], c[(i + 1) % 4]);
            k.quad([a + Vec3::Y * (y - 1.0), b + Vec3::Y * (y - 1.0), b + Vec3::Y * e, a + Vec3::Y * e]);
        }
        let floors = ((h - ridge * 2.0) / 3.0) as i32;
        k.paint(M::Glass, [0.5, 0.5, if i % 3 == 0 { 0.9 } else { 0.2 }]);
        for f in 0..floors.min(4) {
            let y = y + 1.0 + f as f32 * 3.0;
            for s in [-1.0f32, 1.0] {
                let q = [v3(-w * 0.86, y, d + 0.08), v3(w * 0.86, y, d + 0.08), v3(w * 0.86, y + 1.0, d + 0.08), v3(-w * 0.86, y + 1.0, d + 0.08)];
                k.quad(q.map(|p| v3(p.x * s, p.y, p.z * s)));
            }
        }
        k.paint(M::Concrete, [a[6], a[7], a[8]].map(|c| (c / 255.0).clamp(0.2, 0.8)));
        if small {
            let (p, q) = (v3(-w, t, 0.0), v3(w, t, 0.0));
            k.quad([c[0] + Vec3::Y * e, c[1] + Vec3::Y * e, q, p]);
            k.quad([c[2] + Vec3::Y * e, c[3] + Vec3::Y * e, p, q]);
            for (a, b, m) in [(c[1], c[2], q), (c[3], c[0], p)] {
                let n = (b - a).cross(Vec3::Y).normalize();
                let i = [a + Vec3::Y * e, b + Vec3::Y * e, m].map(|v| k.vert(v, n));
                k.tri(i);
            }
        } else {
            k.quad(c.map(|p| p + Vec3::Y * t));
        }
    }
    k.at = Affine3A::IDENTITY;
    k.grain = 2.6;
}

// ---- the motorway ----

/// Middle of the deck and its height.
const DECK: [(f32, f32, f32); 17] = [
    (-120.0, -900.0, 26.0), (-140.0, -700.0, 19.6), (-151.0, -590.0, 16.7), (-165.0, -512.0, 16.3), (-182.0, -463.0, 15.2), (-199.0, -415.0, 14.8), (-226.0, -364.0, 14.1), (-255.0, -318.0, 13.6),
    (-289.0, -279.0, 12.9), (-328.0, -240.0, 12.4), (-376.0, -197.0, 11.7), (-432.0, -153.0, 11.0), (-512.0, -102.0, 10.0), (-600.0, -47.0, 9.2), (-700.0, 14.0, 8.4), (-800.0, 76.0, 7.0), (-900.0, 138.0, 5.0),
];

/// Points through all corners of the line, every `step` metres.
pub fn smooth_line(p: &[Vec3], step: f32) -> Vec<Vec3> {
    let mut out = vec![p[0]];
    for i in 0..p.len() - 1 {
        let q = [p[i.saturating_sub(1)], p[i], p[i + 1], p[(i + 2).min(p.len() - 1)]];
        let n = (q[1].distance(q[2]) / step).ceil().max(1.0) as usize;
        for j in 1..=n {
            let t = j as f32 / n as f32;
            out.push(0.5 * (2.0 * q[1] + (q[2] - q[0]) * t + (2.0 * q[0] - 5.0 * q[1] + 4.0 * q[2] - q[3]) * t * t + (3.0 * q[1] - q[0] - 3.0 * q[2] + q[3]) * t * t * t));
        }
    }
    out
}

fn motorway(k: &mut Kit, g: &Ground, r: &Relief) {
    let land = |x: f32, z: f32| if x.abs().max(z.abs()) < HALF { g.at(x, z) } else { r.at(x, z) };
    let line = smooth_line(&DECK.map(|d| v3(d.0, d.2, d.1)), 12.0);
    let side = |i: usize| (line[(i + 1).min(line.len() - 1)] - line[i.saturating_sub(1)]).with_y(0.0).normalize().cross(Vec3::Y);
    k.thing("motorway", Kind::Stands, &["pier", "house"]);
    // its section, clockwise as one looks along it: deck with walls at both sides, a hollow beam under each half
    let half: [(f32, f32); 14] = [(0.0, 0.0), (0.0, 0.85), (0.35, 0.85), (0.45, 0.0), (12.6, -0.12), (12.7, 0.95), (13.0, 0.95), (13.05, -0.55), (9.9, -0.75), (8.6, -2.1), (4.0, -2.1), (2.7, -0.75), (0.0, -0.7), (0.0, -0.7)];
    let tar = [0.36, 0.36, 0.37];
    let stone = [0.66, 0.65, 0.61];
    for i in 0..line.len() - 1 {
        k.foot = -999.0;
        let (a, b, sa, sb) = (line[i], line[i + 1], side(i), side(i + 1));
        for s in [1.0f32, -1.0] {
            for w in half.windows(2) {
                let (p, q) = (w[0], w[1]);
                if p == q || p.0 == 0.0 && q.0 == 0.0 {
                    continue;
                }
                let at = |o: Vec3, d: Vec3, p: (f32, f32)| o + d * p.0 * s + Vec3::Y * p.1;
                let road = p == (0.45, 0.0);
                k.paint(if road { M::Gravel } else { M::Concrete }, if road { tar } else { stone });
                let f = [at(a, sa, p), at(b, sb, p), at(b, sb, q), at(a, sa, q)];
                k.quad(if s < 0.0 { f } else { [f[1], f[0], f[3], f[2]] });
            }
            // lines: solid at the edges, dashes between the lanes
            k.paint(M::Metal, [0.86, 0.86, 0.84]);
            k.wear = 0.0;
            k.solid = false;
            let mark = |k: &mut Kit, x: f32, t0: f32, t1: f32| {
                let y = -0.12 * (x - 0.45) / 12.15 + 0.025;
                let at = |t: f32, x: f32| a.lerp(b, t) + sa.lerp(sb, t) * x * s + Vec3::Y * y;
                let f = [at(t0, x - 0.09), at(t1, x - 0.09), at(t1, x + 0.09), at(t0, x + 0.09)];
                k.quad(if s < 0.0 { f } else { [f[1], f[0], f[3], f[2]] });
            };
            mark(k, 1.2, 0.0, 1.0);
            mark(k, 9.0, 0.0, 1.0);
            mark(k, 5.1, 0.0, 0.5);
            // guard rail in the middle
            k.paint(M::Metal, [0.60, 0.61, 0.60]);
            k.wear = 0.2;
            k.lod = 1;
            let (p, q) = (a + sa * s * 12.86 + Vec3::Y * 1.35, b + sb * s * 12.86 + Vec3::Y * 1.35);
            k.cone(p, q, 0.05, 0.05, 6, false);
            for t in [0.0, 0.25, 0.5, 0.75] {
                let c = p.lerp(q, t);
                k.cone(c - Vec3::Y * 0.42, c, 0.035, 0.035, 5, false);
            }
            k.lod = 0;
            k.solid = true;
        }
    }
    // pillars in pairs every third piece
    for i in (1..line.len() - 1).step_by(3) {
        let (p, s) = (line[i], side(i));
        for e in [-6.3f32, 6.3] {
            let c = p + s * e;
            let y = land(c.x, c.z);
            if p.y - y < 4.0 {
                continue;
            }
            k.thing(format!("pier {i} {e}"), Kind::Stands, &["motorway"]);
            k.foot = y;
            k.paint(M::Concrete, stone);
            k.grain = 4.0;
            k.at = along(v3(c.x, 0.0, c.z), v3(c.x + s.x, 0.0, c.z + s.z)).0;
            let t = p.y - 2.1;
            k.block(v3(-1.5, y - 1.0, -0.65), v3(1.5, t - 0.9, 0.65), 0.18);
            k.slab(&[(-1.5, t - 0.901), (1.5, t - 0.901), (2.3, t - 0.05), (2.3, t + 0.03), (-2.3, t + 0.03), (-2.3, t - 0.05)], -0.8, 0.8);
            k.grain = 11.0;
        }
    }
}

// ---- cars and lamps ----

const PAINT: [[f32; 3]; 9] = [[0.80, 0.80, 0.79], [0.12, 0.12, 0.13], [0.45, 0.46, 0.48], [0.62, 0.63, 0.65], [0.55, 0.10, 0.08], [0.12, 0.22, 0.42], [0.24, 0.25, 0.27], [0.70, 0.69, 0.66], [0.16, 0.24, 0.22]];

/// Rows of parked cars: from, to, how far apart, which way they look, how many of the places are taken.
const ROWS: [(f32, f32, f32, f32, f32, f32, f32); 26] = [
    (-452.0, 72.5, -372.0, 72.5, 2.6, 1.571, 0.62),
    (-452.0, 77.8, -372.0, 77.8, 2.6, -1.571, 0.6),
    (-440.0, 89.0, -372.0, 89.0, 2.6, 1.571, 0.5),
    (-440.0, 94.3, -372.0, 94.3, 2.6, -1.571, 0.45),
    (-346.0, 72.5, -308.0, 72.5, 2.6, 1.571, 0.55),
    (-346.0, 77.8, -308.0, 77.8, 2.6, -1.571, 0.5),
    (-452.0, 107.5, -372.0, 107.5, 2.6, 1.571, 0.3),
    (-346.0, 107.5, -258.0, 107.5, 2.6, 1.571, 0.3),
    (-468.0, 121.0, -372.0, 121.0, 2.6, 1.571, 0.3),
    (-468.0, 126.2, -372.0, 126.2, 2.6, -1.571, 0.35),
    (-346.0, 121.0, -258.0, 121.0, 2.6, 1.571, 0.3),
    (-346.0, 142.5, -258.0, 142.5, 2.6, 1.571, 0.55),
    (-468.0, 142.5, -372.0, 142.5, 2.6, 1.571, 0.5),
    (-259.0, 160.0, -259.0, 240.0, 2.6, 0.0, 0.4),
    (-246.0, 160.0, -246.0, 240.0, 2.6, 0.0, 0.35),
    (-509.0, 200.0, -509.0, 250.0, 2.6, 0.0, 0.6),
    (-404.0, 253.0, -382.0, 253.0, 2.6, 1.571, 0.8),
    (-478.0, 258.0, -454.0, 258.0, 2.6, 1.571, 0.7),
    (-448.0, -412.0, -388.0, -410.0, 2.7, 1.5, 0.8),
    (-300.0, -425.0, -272.0, -420.0, 2.7, 1.3, 0.85),
    (-302.0, -414.0, -270.0, -409.0, 2.7, 1.3, 0.85),
    (-304.0, -403.0, -272.0, -398.0, 2.7, 1.3, 0.85),
    (-444.0, -282.0, -412.0, -230.0, 2.7, 0.55, 0.8),
    (-209.0, -213.5, -174.0, -213.5, 2.6, 1.45, 0.75),
    (-198.0, -199.8, -180.0, -199.8, 2.5, 1.571, 0.95),
    (-146.0, -191.5, -118.0, -191.5, 2.6, 1.571, 0.95),
];

fn cars(k: &mut Kit, g: &Ground) {
    let mut n = 0;
    let mut put = |k: &mut Kit, x: f32, z: f32, yaw: f32, s: i32, big: bool| {
        k.thing(format!("car {n}"), Kind::Stands, &[]);
        n += 1;
        let c = PAINT[(dice(s, 91) * 9.0) as usize % 9];
        let (sn, cs) = yaw.sin_cos();
        let h = |a: f32, b: f32| g.at(x + cs * a + sn * b, z - sn * a + cs * b);
        let up = v3(-(h(1.3, 0.0) - h(-1.3, 0.0)) / 2.6, 1.0, -(h(0.0, 0.7) - h(0.0, -0.7)) / 1.4).normalize();
        let y = (h(1.3, 0.7) + h(1.3, -0.7) + h(-1.3, 0.7) + h(-1.3, -0.7)) * 0.25;
        k.at = Affine3A::from_rotation_translation(Quat::from_rotation_y(yaw), v3(x, y, z)) * Affine3A::from_quat(Quat::from_rotation_arc(Vec3::Y, up));
        k.foot = y;
        // it is dark under a car
        k.paint(M::Concrete, [0.03; 3]);
        k.quad([v3(-1.75, 0.03, 0.72), v3(1.75, 0.03, 0.72), v3(1.75, 0.03, -0.72), v3(-1.75, 0.03, -0.72)]);
        car(k, c, if big { 2 } else { (dice(s, 92) * 2.0) as u8 });
    };
    for (r, (x0, z0, x1, z1, step, yaw, full)) in ROWS.into_iter().enumerate() {
        let l = vec2(x1 - x0, z1 - z0).length();
        for i in 0..(l / step) as i32 {
            let s = r as i32 * 100 + i;
            if dice(s, 90) > full {
                continue;
            }
            let t = i as f32 * step / l;
            let flip = if dice(s, 93) > 0.7 { PI } else { 0.0 };
            put(k, mix(x0, x1, t), mix(z0, z1, t) + 0.25 * (dice(s, 94) - 0.5), yaw + flip + 0.05 * (dice(s, 95) - 0.5), s, dice(s, 96) > 0.92);
        }
    }
}

fn lamps(k: &mut Kit, g: &Ground) {
    let mut n = 10;
    let mut put = |k: &mut Kit, x: f32, z: f32, h: f32, yaw: f32| {
        k.thing(format!("mast {n}"), Kind::Stands, &[]);
        n += 1;
        mast(k, on(g, x, z), h, yaw);
    };
    for i in 0..9 {
        put(k, -237.5, 20.0 - i as f32 * 26.0, 8.0, PI);
    }
    for i in 0..5 {
        put(k, -455.0 + i as f32 * 48.0, 100.6, 10.0, 0.0);
        put(k, -455.0 + i as f32 * 48.0, 134.0, 10.0, 0.0);
    }
    for (x, z, yaw) in [(-172.0, -216.0, 0.5), (-150.0, -270.0, 1.0), (-118.0, -205.0, 2.0), (-168.0, -40.0, 0.0), (-160.0, 70.0, 0.4), (-30.0, 205.0, 2.6)] {
        put(k, x, z, 12.0, yaw);
    }
}

// ---- the pit ----

/// The road up through the pit, and along its upper bench.
const HAUL: [(f32, f32); 26] = [
    (-38.0, 150.0), (-32.0, 190.0), (-50.0, 226.0), (232.0, 74.0), (243.0, 125.0), (252.0, 146.0), (274.0, 158.0), (296.0, 172.0), (318.0, 198.0), (338.0, 230.0), (346.0, 244.0), (340.0, 262.0), (322.0, 284.0), (300.0, 291.0), (286.0, 282.0), (276.0, 264.0), (288.0, 249.0),
    (247.0, 60.0), (250.0, 20.0), (300.0, -20.0), (330.0, -30.0), (312.0, 0.0), (316.0, 70.0), (330.0, 130.0), (345.0, 60.0), (360.0, 40.0),
];

fn pit(k: &mut Kit, g: &Ground) {
    let mut n = 100;
    // large stones along the outer edge of the road, so nobody drives over it
    for (from, to) in [(3usize, 10usize)] {
        let line: Vec<Vec3> = smooth_line(&HAUL[from..=to].iter().map(|p| v3(p.0, 0.0, p.1)).collect::<Vec<_>>(), 3.2);
        for (i, w) in line.windows(2).enumerate() {
            let d = (w[1] - w[0]).normalize();
            // the side that falls away
            let s = d.cross(Vec3::Y);
            let s = if g.at(w[0].x + s.x * 9.0, w[0].z + s.z * 9.0) < g.at(w[0].x - s.x * 9.0, w[0].z - s.z * 9.0) { s } else { -s };
            let p = w[0] + s * (4.6 + 0.5 * dice(i as i32, 61));
            if dice(i as i32, 60) > 0.86 {
                continue;
            }
            k.thing(format!("rim stone {n}"), Kind::Stands, &["rim stone"]);
            stone(k, g, p.x, p.z, 0.55 + 0.45 * dice(i as i32, 62), n, false);
            n += 1;
        }
    }
    // what the blasting left: more at the foot of the slope
    for i in 0..900 {
        let (a, b) = (dice(i, 63), dice(i, 64));
        let (x, z) = (-22.0 + 125.0 * a, 112.0 + 125.0 * b);
        let slope = g.slope(x, z).y;
        let foot = smooth(95.0, -5.0, x);
        if dice(i, 65) > 0.25 + 0.6 * foot || !(0.55..0.97).contains(&slope) {
            continue;
        }
        k.thing(format!("rubble {n}"), Kind::Stands, &["rubble"]);
        stone(k, g, x, z, 0.35 + 1.1 * dice(i, 66).powi(3), n, true);
        n += 1;
    }
    // where they load: a heap, stones and machines on the upper bench
    for i in 0..60 {
        let (x, z) = (262.0 + 34.0 * dice(i, 67), 205.0 + 45.0 * dice(i, 68));
        if vec2(x - 288.0, z - 221.0).length() < 9.0 {
            continue;
        }
        k.thing(format!("rubble {n}"), Kind::Stands, &["rubble"]);
        stone(k, g, x, z, 0.3 + 0.8 * dice(i, 69).powi(2), n, true);
        n += 1;
    }
}

fn stone(k: &mut Kit, g: &Ground, x: f32, z: f32, size: f32, n: i32, loose: bool) {
    let up = g.slope(x, z);
    let at = Affine3A::from_rotation_translation(Quat::from_rotation_arc(Vec3::Y, up.lerp(Vec3::Y, 0.4).normalize()) * Quat::from_rotation_y(dice(n, 70) * 6.28), on(g, x, z));
    let t = 0.56 + 0.12 * dice(n, 73);
    let _ = loose;
    rock(k, at * Affine3A::from_scale(Vec3::splat(size)), n, [t, t * 1.02, t * 1.03]);
}
