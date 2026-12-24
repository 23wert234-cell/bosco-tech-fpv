//! The Landwasser Viaduct near Filisur, Switzerland: six arches of 20 m on
//! a curve of 100 m radius, 65 m above the river, straight into a tunnel.
//! Heights are metres above 950 m.
use super::*;

/// the track climbs 2 %
const RAIL_WEST: f32 = 101.0;
const RAIL_EXIT: f32 = 108.8;
/// half width of the tunnel and of the deck
const BORE: f32 = 2.75;
const DECK: f32 = 2.35;
const SPAN: f32 = 20.0;
const PIER: f32 = 3.3;

pub const COURSE: &[(f32, f32, f32, u8)] = &[
    (-161.0, 38.5, 162.0, 0),
    (-118.0, 40.0, 106.0, 0),
    (-68.0, 41.5, 96.0, 0),
    (-28.0, 44.0, 62.0, 0),
    (0.0, 51.0, 24.0, 0),
    // under the fourth arch, a turn over the river, back through the fifth
    (14.2, 57.0, -5.1, 4),
    (31.0, 61.0, -33.0, 0),
    (54.0, 66.0, -41.0, 0),
    (72.0, 71.0, -24.0, 0),
    (66.0, 74.0, -1.0, 0),
    (33.7, 76.0, 7.5, 4),
    (8.0, 84.0, 27.0, 0),
    (-26.0, 93.0, 36.0, 0),
    (-58.0, 101.0, 37.0, 0),
    (-86.0, 107.5, 15.0, 0),
    // along the deck into the tunnel
    (-60.0, 105.0, -10.5, 0),
    (-26.0, 102.8, -15.6, 0),
    (1.4, 103.3, -10.4, 0),
    (26.4, 103.9, 2.0, 0),
    (47.0, 104.4, 20.8, 0),
    (62.2, 104.8, 44.8, 0),
    (71.1, 105.5, 77.4, 0),
    (68.6, 106.3, 111.1, 0),
    (54.2, 107.1, 141.6, 0),
    (30.8, 107.8, 166.2, 0),
    (11.0, 108.6, 193.7, 0),
    (-0.6, 109.2, 220.2, 0),
    // out of the cliff and down to the meadow
    (-5.0, 110.2, 234.5, 0),
    (-31.0, 105.5, 262.0, 0),
    (-74.0, 84.0, 272.0, 0),
    (-118.0, 59.0, 262.0, 0),
    (-152.0, 38.0, 226.0, 5),
];

struct Valley {
    paint: Paint,
    tunnel: Track,
}

impl Valley {
    /// > 0 outside the bore of the tunnel
    fn bore(&self, p: Vec3) -> f32 {
        let (len, q) = (self.tunnel.len(), vec2(p.x, p.z));
        let (a, b) = (self.tunnel.raw(0.0), self.tunnel.raw(len));
        if q.x < -30.0 || q.y < 15.0 || q.y > 250.0 {
            return f32::MAX;
        }
        // open a little beyond both mouths
        let ends = [self.tunnel.raw(-9.0), self.tunnel.raw(len + 12.0)];
        let (mut d, s) = along(&self.tunnel.p, q);
        d = d.min(along(&[ends[0], a], q).0).min(along(&[b, ends[1]], q).0);
        let y = rail(s / len);
        (d - BORE - 0.75).max(p.y - y - 6.4).max(y - 0.75 - p.y)
    }
}

/// Height of the rails: `t` runs through the tunnel, below 0 it is the bridge.
fn rail(t: f32) -> f32 {
    let portal = RAIL_WEST + 2.9;
    if t < 0.0 { portal } else { mix(portal, RAIL_EXIT, t) }
}

impl Shape for Valley {
    fn solid(&self, r: &Relief, p: Vec3) -> f32 {
        // broken limestone: blocks, clefts, and a grain that runs down
        let n = noise3(p * vec3(0.085, 0.035, 0.085));
        let m = noise3(p * vec3(0.23, 0.11, 0.23) + 9.0);
        let k = noise3(p * 0.62 + 31.0);
        let f = displaced(r, p, 2.0 * n + 1.1 * m + 0.35 * k - 0.4);
        let c = self.bore(p);
        if c < 3.0 { f.min(c * 2.0) } else { f }
    }

    fn wants_rock(&self, lo: Vec2, hi: Vec2) -> bool {
        let len = self.tunnel.len();
        [-10.0, 0.0, 12.0, len - 12.0, len, len + 12.0].iter().any(|&s| {
            let p = self.tunnel.raw(s);
            p.distance(p.clamp(lo, hi)) < 11.0
        })
    }

    fn deepest(&self, lo: Vec2, hi: Vec2) -> f32 {
        if self.wants_rock(lo, hi) { RAIL_WEST - 4.0 } else { f32::MAX }
    }

    fn paint(&self, _: &Relief, x: f32, z: f32) -> [f32; 2] {
        if x.abs().max(z.abs()) > self.paint.half {
            // the mountains around: forest with meadows between
            return [0.35 + 0.6 * smooth(0.1, 0.35, noise2(x * 0.0021, z * 0.0021, 3.0)), 0.0];
        }
        self.paint.at(x, z)
    }

    fn green(&self, x: f32, z: f32) -> f32 {
        let [grass, gravel] = self.paint.at(x, z);
        smooth(0.40, 0.85, grass) * (1.0 - smooth(0.1, 0.4, gravel))
    }
}

pub fn plan() -> Plan {
    let mut relief = Relief::load(LANDWASSER);
    let j = read_json(LANDWASSER);
    let half = 848.0;
    let piece = |id: i64| list(&j["rails"]).iter().chain(list(&j["tunnels"])).find(|r| r["id"].as_i64() == Some(id)).map(|r| pairs(&r["p"])).unwrap_or_default();
    let back = |mut v: Vec<Vec2>| {
        v.reverse();
        v
    };
    // the line from the west over the viaduct to the portal
    let mut line = back(piece(27255347));
    line.extend(back(piece(1390276331)));
    line.extend(back(piece(22986000)));
    line.dedup_by(|a, b| a.distance(*b) < 0.3);
    if line.len() < 2 {
        line = vec![vec2(-175.0, 36.7), vec2(55.5, 32.5)];
    }
    let track = Track::new(line);
    let mut bore = back(piece(22985999));
    if bore.len() < 2 {
        bore = vec![vec2(55.5, 32.5), vec2(-2.3, 225.2)];
    }
    let tunnel = Track::new(bore);

    // ---- river: its bed cut into the lidar's water surface ----
    let river = resample(&pairs(&j["river"]), 6.0);
    let mut stream: Vec<(Vec2, f32)> = Vec::new();
    for &p in river.iter().filter(|p| p.abs().max_element() < half + 90.0) {
        // it only ever runs downhill
        let low = (-2..=2).map(|k| relief.at(p.x + k as f32 * 2.0, p.y).min(relief.at(p.x, p.y + k as f32 * 2.0))).fold(f32::MAX, f32::min);
        let y = stream.last().map_or(low, |l| l.1.min(low));
        stream.push((p, y));
    }
    const RIVER: f32 = 9.0;
    for w in stream.windows(2) {
        let (lo, hi) = (w[0].0.min(w[1].0) - 12.0, w[0].0.max(w[1].0) + 12.0);
        let g = |v: f32, o: f32| (((v - o) / relief.cell).max(0.0) as usize).min(relief.w - 1);
        for zi in g(lo.y, relief.z0)..=g(hi.y, relief.z0) {
            for xi in g(lo.x, relief.x0)..=g(hi.x, relief.x0) {
                let q = vec2(relief.x0 + xi as f32 * relief.cell, relief.z0 + zi as f32 * relief.cell);
                let d = along(&[w[0].0, w[1].0], q).0;
                let bed = w[0].1 - 0.7 + 1.1 * smooth(RIVER * 0.5 - 1.0, RIVER * 0.5 + 4.0, d) + (d - RIVER * 0.5 - 4.0).max(0.0) * 0.4;
                let h = &mut relief.h[zi * relief.w + xi];
                if d < 11.0 {
                    *h = h.min(bed);
                }
            }
        }
    }

    // the cover of the tunnel is thin in places; a grid of 2 m must not open it
    for k in 0..relief.h.len() {
        let q = vec2(relief.x0 + (k % relief.w) as f32 * relief.cell, relief.z0 + (k / relief.w) as f32 * relief.cell);
        if q.x < -20.0 || q.x > 90.0 || q.y < 30.0 || q.y > 235.0 {
            continue;
        }
        let (d, s) = along(&tunnel.p, q);
        if d < 12.0 && s > 7.0 && s < tunnel.len() - 7.0 {
            let top = rail(s / tunnel.len()) + 9.5 - 0.7 * (d - 5.0).max(0.0);
            relief.h[k] = relief.h[k].max(top);
        }
    }

    // ---- what grows where ----
    let woods: Vec<Vec<Vec2>> = list(&j["woods"]).iter().map(pairs).filter(|w| w.len() > 2).collect();
    let boxes: Vec<(Vec2, Vec2)> = woods.iter().map(|w| w.iter().fold((Vec2::MAX, Vec2::MIN), |b, p| (b.0.min(*p), b.1.max(*p)))).collect();
    let in_wood = |p: Vec2| {
        woods.iter().zip(&boxes).any(|(w, b)| {
            p.cmpge(b.0).all() && p.cmple(b.1).all() && {
                let mut odd = false;
                for k in 0..w.len() {
                    let (a, c) = (w[k], w[(k + 1) % w.len()]);
                    if (a.y > p.y) != (c.y > p.y) && p.x < (c.x - a.x) * (p.y - a.y) / (c.y - a.y) + a.x {
                        odd = !odd;
                    }
                }
                odd
            }
        })
    };
    // the map has no woods in the gorge itself, but the slopes are full of them
    let wooded = |x: f32, z: f32| {
        let s = (relief.at(x + 6.0, z) - relief.at(x - 6.0, z)).hypot(relief.at(x, z + 6.0) - relief.at(x, z - 6.0)) / 12.0;
        in_wood(vec2(x, z)) || s + 0.22 * noise2(x * 0.02, z * 0.02, 1.0) > 0.46
    };
    let mut paint = Paint::new(half, |x, z| {
        let edge = 0.5 + 0.5 * noise2(x * 0.05, z * 0.05, 2.0);
        [if wooded(x, z) { 0.30 + 0.22 * edge } else { 0.80 + 0.2 * edge }, 0.0]
    });
    let bank: Vec<Vec2> = stream.iter().map(|s| s.0).collect();
    paint.line(&bank, 10.0, |d, c| c[1] = c[1].max((255.0 * smooth(9.5, 5.5, d)) as u8));
    let roads: Vec<(f32, Vec<Vec2>)> = list(&j["roads"]).iter().map(floats).filter(|r| r.len() > 4).map(|r| (r[0], r[1..].chunks_exact(2).map(|c| vec2(c[0], c[1])).collect())).collect();
    for (w, r) in &roads {
        paint.road(r, *w);
    }
    let rails: Vec<(bool, Vec<Vec2>)> = list(&j["rails"]).iter().map(|r| (r["bridge"].as_bool() == Some(true), pairs(&r["p"]))).collect();
    for (bridge, r) in rails.iter().filter(|r| r.1.len() > 1) {
        if !bridge {
            paint.line(r, 3.0, |d, c| *c = [0, (255.0 * smooth(3.0, 2.0, d)) as u8]);
        }
    }

    let mut b = Build::default();
    let ground = |x: f32, z: f32| relief.at(x, z);
    for w in stream.windows(2).collect::<Vec<_>>().chunks(12) {
        let l: Vec<Vec2> = w.iter().map(|w| w[0].0).chain(w.last().map(|w| w[1].0)).collect();
        if l.iter().any(|p| p.abs().max_element() > half - 6.0) {
            continue;
        }
        let (a, s) = (w[0][0].1, along(&bank, w[0][0].0).1);
        let end = w[w.len() - 1][1].1;
        let len = l.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
        b.ribbon(&l, RIVER, 5.0, |x, z| mix(a, end, along(&l, vec2(x, z)).1 / len) - 0.05, Mat::River, |d, e| vec2(s + d, e));
    }
    let shades = [[0.40, 0.40, 0.41], [0.55, 0.52, 0.47]];
    for (w, r) in &roads {
        let c = shades[(*w < 4.0) as usize];
        b.ribbon(r, *w, 4.0, |x, z| ground(x, z) + 0.14, Mat::Paint, |_, _| vec2(pack(c), 0.0));
    }
    for (_, r) in rails.iter().filter(|r| !r.0 && r.1.len() > 1) {
        for side in [-0.5f32, 0.5] {
            let t = Track::new(r.clone());
            let off: Vec<Vec2> = (0..=(t.len() / 4.0) as usize)
                .map(|k| {
                    let (p, d) = t.at(k as f32 * 4.0);
                    p + vec2(-d.y, d.x) * side
                })
                .collect();
            if off.len() > 1 {
                b.ribbon(&off, 0.14, 4.0, |x, z| ground(x, z) + 0.30, Mat::Paint, |_, _| vec2(pack([0.36, 0.29, 0.25]), 0.5));
            }
        }
    }
    for (k, h) in list(&j["houses"]).iter().map(floats).enumerate().filter(|h| h.1.len() == 6) {
        let r = |s: i32| hash3(k as i32, s, 7);
        let wall = [[0.90, 0.87, 0.80], [0.85, 0.80, 0.70], [0.50, 0.34, 0.22], [0.62, 0.45, 0.30]][(r(1) * 3.99) as usize];
        let roof = [[0.36, 0.33, 0.32], [0.44, 0.28, 0.22], [0.30, 0.29, 0.30]][(r(2) * 2.99) as usize];
        house(&mut b, &h, ground, wall, roof, 0.62);
    }
    viaduct(&mut b, &track, ground);
    bore_tube(&mut b, &tunnel);
    train(&mut b, &track);

    // ---- trees ----
    let mut trees = Vec::new();
    let mut far = Vec::new();
    let pad = (vec2(-181.0, 224.0), vec2(0.32, -1.0));
    let houses: Vec<Vec<f32>> = list(&j["houses"]).iter().map(floats).filter(|h| h.len() == 6).collect();
    let keep = |p: Vec2, r: f32| {
        let on = |l: &[Vec2], w: f32| along(l, p).0 < w + r;
        !(on(&bank, 6.5) || on(&track.p, 7.0) || on(&tunnel.p[..2], 8.0) || p.distance(tunnel.raw(tunnel.len() + 8.0)) < 16.0 + r
            || roads.iter().any(|l| on(&l.1, l.0 * 0.5 + 0.8))
            || rails.iter().any(|l| l.1.len() > 1 && on(&l.1, 5.0))
            || houses.iter().any(|h| p.distance(vec2(h[0], h[1])) < h[2].hypot(h[3]) + r))
    };
    let step = 8.5;
    let n = (2.0 * half / step) as i32;
    for a in 0..n * n {
        let (i, k) = (a % n, a / n);
        let q = vec2(i as f32 + hash3(i, 1, k), k as f32 + hash3(i, 2, k)) * step - half;
        let near = q.distance(vec2(-40.0, 80.0));
        let r = hash3(i, 3, k);
        // thinner far away, where a wood is only a colour
        if q.abs().max_element() > half - 20.0 || r > if near < 330.0 { 0.60 } else { 0.72 } {
            continue;
        }
        let wood = wooded(q.x, q.y);
        if !wood && hash3(i, 4, k) > 0.035 + 0.12 * smooth(0.35, 0.6, noise2(q.x * 0.03, q.y * 0.03, 5.0)) {
            continue;
        }
        let y = ground(q.x, q.y);
        let slope = (ground(q.x + 2.0, q.y) - ground(q.x - 2.0, q.y)).hypot(ground(q.x, q.y + 2.0) - ground(q.x, q.y - 2.0)) / 4.0;
        if slope > 1.15 {
            continue;
        }
        let size = hash3(i, 5, k);
        let sp = if hash3(i, 6, k) < if wood { 0.80 } else { 0.35 } { Species::Pine } else { Species::Broadleaf };
        let rad = if sp == Species::Pine { 2.3 + 2.2 * size } else { 1.9 + 2.0 * size };
        let h = rad * sp.height_k();
        let p = Vec3::new(q.x, y - 0.25, q.y);
        if !off_course(COURSE, pad, p, rad, h) || !keep(q, rad * 0.8) {
            continue;
        }
        if near < 300.0 && trees.len() < 1150 {
            trees.push((p, rad, sp));
        } else {
            far.push((p, rad, h, sp));
        }
    }

    let caves = vec![((0..=(tunnel.len() / 6.0) as usize + 1).map(|k| {
        let s = (k as f32 * 6.0).min(tunnel.len());
        let p = tunnel.at(s).0;
        Vec3::new(p.x, rail(s / tunnel.len()) - 0.3, p.y)
    }).collect(), BORE)];
    Plan {
        relief,
        far: Relief::load("Landwasser_far"),
        half,
        shape: Box::new(Valley { paint, tunnel }),
        voxel: 1.6,
        steep: 1.45,
        build: b,
        caves,
        trees,
        woods: far,
        sights: vec![(Vec3::new(0.0, 70.0, 0.0), 150.0)],
        water: Vec::new(),
        stream,
        stream_w: RIVER,
        pad,
        map: Vec::new(),
        roofs: None,
    }
}

/// Where the first of the six arches begins, along the track.
fn first_arch(t: &Track) -> f32 {
    t.len() - (6.0 * SPAN + 5.0 * PIER)
}

fn rail_on(t: &Track, s: f32) -> f32 {
    RAIL_WEST + 2.9 * ((s - first_arch(t)) / (t.len() - first_arch(t))).clamp(0.0, 1.0)
}

fn viaduct(b: &mut Build, t: &Track, ground: impl Fn(f32, f32) -> f32) {
    let (s0, end) = (first_arch(t), t.len());
    let at = |s: f32, side: f32, y: f32| {
        let (p, d) = t.at(s);
        Vec3::new(p.x - d.y * side, y, p.y + d.x * side)
    };
    let top = |s: f32| rail_on(t, s) - 0.45;
    // the crown is 1.5 m below the deck
    let spring = |s: f32| top(s) - 1.5 - SPAN * 0.5;
    // stations along the bridge with the height of the underside
    let mut under: Vec<(f32, f32)> = vec![(s0 - 12.0, 80.0), (s0 - 0.05, 80.0)];
    for k in 0..6 {
        let c = s0 + SPAN * 0.5 + k as f32 * (SPAN + PIER);
        for a in 0..=14 {
            let (sn, cs) = (a as f32 / 14.0 * std::f32::consts::PI).sin_cos();
            let s = c - cs * SPAN * 0.5;
            under.push((s, spring(c) + sn * SPAN * 0.5));
        }
    }
    under.push((end + 3.0, spring(end)));
    let uv = |s: f32, y: f32| vec2(s, y);
    for w in under.windows(2) {
        let ((a, ya), (c, yc)) = (w[0], w[1]);
        let on_pier = c - a > PIER * 0.9 && a > s0 && c <= end;
        for side in [-DECK, DECK] {
            let q = [at(a, side, ya), at(c, side, yc), at(c, side, top(c)), at(a, side, top(a))];
            let u = [uv(a, ya), uv(c, yc), uv(c, top(c)), uv(a, top(a))];
            if side > 0.0 { b.quad(q, u, Mat::Blocks) } else { b.quad([q[1], q[0], q[3], q[2]], [u[1], u[0], u[3], u[2]], Mat::Blocks) }
        }
        if !on_pier && ya > 81.0 {
            b.quad([at(a, -DECK, ya), at(c, -DECK, yc), at(c, DECK, yc), at(a, DECK, ya)], [uv(-DECK, a), uv(-DECK, c), uv(DECK, c), uv(DECK, a)], Mat::Blocks);
        }
    }
    // deck: ballast between two low walls on a cornice
    let n = ((end - s0 + 12.0) / 3.0).ceil() as usize;
    let grey = |c: [f32; 3]| vec2(pack(c), 0.0);
    for k in 0..n {
        let (a, c) = (s0 - 12.0 + k as f32 * 3.0, (s0 - 12.0 + (k + 1) as f32 * 3.0).min(end + 1.5));
        let q = |s: f32, side: f32, up: f32| at(s, side, top(s) + up);
        b.flat([q(a, DECK - 0.22, 0.12), q(c, DECK - 0.22, 0.12), q(c, 0.22 - DECK, 0.12), q(a, 0.22 - DECK, 0.12)], Mat::Paint, grey([0.47, 0.44, 0.41]));
        for e in [-1.0f32, 1.0] {
            // cross section of cornice and wall, from the outside round to the inside
            let ring = [(DECK, -0.30), (DECK + 0.32, -0.05), (DECK + 0.32, 0.12), (DECK + 0.10, 0.16), (DECK + 0.10, 0.80), (DECK - 0.22, 0.80), (DECK - 0.22, 0.10)];
            for w in ring.windows(2) {
                let ((x0, y0), (x1, y1)) = (w[0], w[1]);
                let p = [q(a, e * x0, y0), q(c, e * x0, y0), q(c, e * x1, y1), q(a, e * x1, y1)];
                let u = [uv(a, y0 + x0), uv(c, y0 + x0), uv(c, y1 + x1), uv(a, y1 + x1)];
                if e > 0.0 { b.quad(p, u, Mat::Blocks) } else { b.quad([p[1], p[0], p[3], p[2]], [u[1], u[0], u[3], u[2]], Mat::Blocks) }
            }
        }
        for r in [-0.5f32, 0.5] {
            for (p, m) in [([(r - 0.05, 0.30), (r + 0.05, 0.30)], 0.6f32), ([(r + 0.05, 0.12), (r + 0.05, 0.30)], 0.0), ([(r - 0.05, 0.30), (r - 0.05, 0.12)], 0.0)] {
                let f = [q(a, p[1].0, p[1].1), q(c, p[1].0, p[1].1), q(c, p[0].0, p[0].1), q(a, p[0].0, p[0].1)];
                b.flat(f, Mat::Paint, vec2(pack([0.40, 0.33, 0.29]), m));
                // too thin to matter to a drone
                let k = b.t.len() - 2;
                b.ghost.extend(b.t.drain(k..).collect::<Vec<_>>());
            }
        }
    }
    // tapering piers down to the rock
    for k in 0..5 {
        let s = s0 + SPAN + PIER * 0.5 + k as f32 * (SPAN + PIER);
        let (p, d) = t.at(s);
        let (u, w) = (Vec3::new(d.x, 0.0, d.y), Vec3::new(-d.y, 0.0, d.x));
        let foot = [(4.0, 6.0), (-4.0, 6.0), (4.0, -6.0), (-4.0, -6.0), (0.0, 0.0)].iter().map(|c| {
            let q = p + d * c.0 + vec2(-d.y, d.x) * c.1;
            ground(q.x, q.y)
        }).fold(f32::MAX, f32::min) - 1.5;
        let head = spring(s);
        let steps = ((head - foot) / 5.0).ceil().max(1.0);
        let size = |y: f32| (PIER * 0.5 + (head - y) * 0.032, DECK + (head - y) * 0.052);
        for i in 0..steps as usize {
            let (y0, y1) = (mix(foot, head, i as f32 / steps), mix(foot, head, (i + 1) as f32 / steps));
            let ((a0, b0), (a1, b1)) = (size(y0), size(y1));
            let c = |a: f32, l: f32, y: f32| Vec3::new(p.x, y, p.y) + u * a + w * l;
            for (n, m, e) in [(u, w, 0), (-u, -w, 0), (w, -u, 1), (-w, u, 1)] {
                let ((h0, l0), (h1, l1)) = if e == 0 { ((a0, b0), (a1, b1)) } else { ((b0, a0), (b1, a1)) };
                let o = c(0.0, 0.0, 0.0);
                let q = [o + n * h0 - m * l0 + Vec3::Y * y0, o + n * h0 + m * l0 + Vec3::Y * y0, o + n * h1 + m * l1 + Vec3::Y * y1, o + n * h1 - m * l1 + Vec3::Y * y1];
                let v = [vec2(-l0, y0), vec2(l0, y0), vec2(l1, y1), vec2(-l1, y1)];
                b.quad([q[1], q[0], q[3], q[2]], [v[1], v[0], v[3], v[2]], Mat::Blocks);
            }
        }
        // a ledge where the arches spring
        b.block(Vec3::new(p.x, head - 0.35, p.y), u * (PIER * 0.5 + 0.22), w * (DECK + 0.22), 0.45, Mat::Blocks, None);
    }
}

/// Lining and the two mouths.
fn bore_tube(b: &mut Build, t: &Track) {
    let len = t.len();
    // from the floor up one wall, over the roof and down the other
    let mut ring: Vec<Vec2> = vec![vec2(-BORE, -0.35), vec2(-BORE, 1.6), vec2(-BORE, 3.1)];
    for a in 1..8 {
        let (s, c) = (a as f32 / 8.0 * std::f32::consts::PI).sin_cos();
        ring.push(vec2(-BORE * c, 3.1 + BORE * s));
    }
    ring.extend([vec2(BORE, 3.1), vec2(BORE, 1.6), vec2(BORE, -0.35)]);
    let at = |s: f32, q: Vec2| {
        let (p, d) = t.at(s);
        Vec3::new(p.x - d.y * q.x, rail(s / len) + q.y, p.y + d.x * q.x)
    };
    let (from, to) = (-1.2, len + 0.8);
    let n = ((to - from) / 4.0).ceil() as usize;
    for k in 0..n {
        let (a, c) = (from + (to - from) * k as f32 / n as f32, from + (to - from) * (k + 1) as f32 / n as f32);
        let mut l = 0.0;
        for w in ring.windows(2) {
            let m = l + w[0].distance(w[1]);
            b.quad([at(a, w[0]), at(c, w[0]), at(c, w[1]), at(a, w[1])], [vec2(a, l), vec2(c, l), vec2(c, m), vec2(a, m)], Mat::Blocks);
            l = m;
        }
        let q = |s: f32, x: f32, y: f32| at(s, vec2(x, y));
        b.flat([q(a, BORE, -0.33), q(c, BORE, -0.33), q(c, -BORE, -0.33), q(a, -BORE, -0.33)], Mat::Paint, vec2(pack([0.40, 0.38, 0.36]), 0.0));
        for r in [-0.5f32, 0.5] {
            b.flat([q(a, r + 0.05, -0.16), q(c, r + 0.05, -0.16), q(c, r - 0.05, -0.16), q(a, r - 0.05, -0.16)], Mat::Paint, vec2(pack([0.40, 0.33, 0.29]), 0.5));
        }
    }
    // mouths: a frame of dressed stone
    for (s, inward) in [(from, 4.0f32), (to, -7.0)] {
        let wide = |q: Vec2| vec2(q.x * 1.36, if q.y > 0.0 { q.y * 1.18 + 0.15 } else { q.y - 1.2 });
        for w in ring.windows(2) {
            let (a, c) = (w[0], w[1]);
            let uv = [a, c, wide(c), wide(a)];
            let f = [at(s, a), at(s, c), at(s, wide(c)), at(s, wide(a))];
            let g = [at(s, wide(a)), at(s, wide(c)), at(s + inward, wide(c)), at(s + inward, wide(a))];
            let v = [vec2(0.0, a.y), vec2(0.0, c.y), vec2(4.0, c.y), vec2(4.0, a.y)];
            if inward < 0.0 {
                b.quad([f[3], f[2], f[1], f[0]], [uv[3], uv[2], uv[1], uv[0]], Mat::Blocks);
                b.quad([g[3], g[2], g[1], g[0]], [v[3], v[2], v[1], v[0]], Mat::Blocks);
            } else {
                b.quad(f, uv, Mat::Blocks);
                b.quad(g, v, Mat::Blocks);
            }
        }
    }
}

/// A red train waiting on the western approach.
fn train(b: &mut Build, t: &Track) {
    let mut s = first_arch(t) - 14.0;
    let red = [0.78, 0.07, 0.07];
    for k in 0..5 {
        let (len, tall) = if k == 0 { (15.5, 3.5) } else { (17.6, 3.45) };
        let (p, q) = (t.at(s).0, t.at(s - len).0);
        let (c, d) = ((p + q) * 0.5, (p - q).normalize_or(Vec2::X));
        let y = rail_on(t, s) + 0.02;
        let (u, w) = (Vec3::new(d.x, 0.0, d.y), Vec3::new(-d.y, 0.0, d.x));
        let o = Vec3::new(c.x, y, c.y);
        let l = len * 0.5 - 0.35;
        let mut part = |lo: f32, hi: f32, l: f32, w0: f32, w1: f32, c: [f32; 3], shine: f32| {
            b.taper(o + Vec3::Y * lo, u * l, w * w0, u * (l - 0.02), w * w1, hi - lo, Mat::Paint, Some(vec2(pack(c), shine)));
        };
        part(0.15, 0.85, l - 1.2, 1.0, 1.0, [0.14, 0.14, 0.15], 0.0);
        part(0.85, 1.75, l, 1.32, 1.32, red, 0.35);
        if k == 0 {
            part(1.75, 2.85, l, 1.32, 1.27, red, 0.35);
            // the windscreen and the machine room's grilles
            part(1.95, 2.65, l + 0.03, 1.15, 1.10, [0.08, 0.10, 0.12], 0.8);
            part(2.0, 2.5, l - 3.0, 1.34, 1.31, [0.55, 0.06, 0.06], 0.2);
        } else {
            part(1.75, 2.80, l, 1.31, 1.28, [0.09, 0.11, 0.13], 0.8);
            for e in 0..9 {
                let x = (e as f32 / 8.0 * 2.0 - 1.0) * (l - 0.18);
                b.block(o + u * x + Vec3::Y * 1.74, u * 0.17, w * 1.325, 1.08, Mat::Paint, Some(vec2(pack(red), 0.35)));
            }
        }
        let mut roof = |lo: f32, hi: f32, a: f32, z: f32| b.taper(o + Vec3::Y * lo, u * l, w * a, u * (l - 0.1), w * z, hi - lo, Mat::Paint, Some(vec2(pack([0.60, 0.61, 0.62]), 0.2)));
        roof(2.80, 3.20, 1.32, 1.05);
        roof(3.20, tall, 1.05, 0.45);
        s -= len;
    }
}

/// Lines that must be free and spots that must not, for the tests.
#[cfg(test)]
pub fn probes() -> (Vec<(Vec3, Vec3)>, Vec<Vec3>) {
    let j = read_json(LANDWASSER);
    let bore = list(&j["tunnels"]).iter().find(|r| r["id"].as_i64() == Some(22985999)).map(|r| pairs(&r["p"])).unwrap();
    let t = Track::new(bore.into_iter().rev().collect());
    let at = |s: f32| {
        let p = t.at(s).0;
        Vec3::new(p.x, rail(s / t.len()) + 2.4, p.y)
    };
    // through the tunnel, both mouths included
    let mut open: Vec<(Vec3, Vec3)> = (-1..=36).map(|k| (at(k as f32 * 6.0), at(k as f32 * 6.0 + 6.0))).collect();
    let mut shut = Vec::new();
    for (k, a) in spans().iter().enumerate().skip(1) {
        // under each arch but the first, which stands in the slope
        let far = if k == 1 { 7.0 } else { 14.0 };
        let up = if k == 1 { Vec3::Y * 4.0 } else { Vec3::ZERO };
        open.push((a.0 + up - a.1 * far, a.0 + up + a.1 * far));
        shut.push(a.0 + Vec3::Y * 7.7);
        if k < 5 {
            shut.push(a.2);
        }
    }
    (open, shut)
}

/// Crown of each arch a little below its top, the way through it, and the
/// pier after it.
#[cfg(test)]
fn spans() -> Vec<(Vec3, Vec3, Vec3)> {
    let j = read_json(LANDWASSER);
    let mut line = Vec::new();
    for id in [27255347, 1390276331, 22986000] {
        let mut p = list(&j["rails"]).iter().find(|r| r["id"].as_i64() == Some(id)).map(|r| pairs(&r["p"])).unwrap();
        p.reverse();
        line.extend(p);
    }
    line.dedup_by(|a, b| a.distance(*b) < 0.3);
    let t = Track::new(line);
    (0..6)
        .map(|k| {
            let s = first_arch(&t) + SPAN * 0.5 + k as f32 * (SPAN + PIER);
            let ((p, d), (q, _)) = (t.at(s), t.at(s + (SPAN + PIER) * 0.5));
            let y = rail_on(&t, s) - 0.45 - 1.5 - 7.0;
            (Vec3::new(p.x, y, p.y), Vec3::new(-d.y, 0.0, d.x), Vec3::new(q.x, y - 8.0, q.y))
        })
        .collect()
}
