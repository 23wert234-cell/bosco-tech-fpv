//! A made-up granite quarry in a valley: a pit in terraces cut into the hill,
//! a haul road down to its water, and the works that take the stone from the
//! crusher over sieves to heaps, silos and the railway. Ground and buildings
//! are all made here. x points east, z south, metres; the yard lies at 0.
use super::campus::{boxed, fence, flat, lamp, paint, post, stripe, Canvas, ASPHALT, CONCRETE, DIRT, DOTS, LAWN};
use super::props::{self, At, Shed};
use super::ruin::{self, Hall, CONCRETE as CAST, HALL, HOLE};
use super::*;

const HALF: f32 = 704.0;
/// axis and half width of the pit's floor, its depth, height of a terrace,
/// width of face and shelf together, width of a face
const AXIS: [Vec2; 2] = [vec2(188.0, -110.0), vec2(206.0, 50.0)];
const FLOOR: f32 = 50.0;
const DEEP: f32 = -42.0;
const STEP: f32 = 14.0;
const TREAD: f32 = 15.0;
const FACE: f32 = 3.2;
/// middle and radius of the water, and its height
const POOL: (Vec2, f32) = (vec2(222.0, 62.0), 33.0);
const LEVEL: f32 = -42.9;
/// the way from the yard to the upper terraces: both mouths, half width
const BORE: [Vec2; 2] = [vec2(34.0, -197.0), vec2(124.0, -164.0)];
const WIDE: f32 = 4.4;
const HEAD: f32 = 7.2;
/// tracks of the railway and the siding under the silos
const RAILS: [f32; 2] = [-162.0, -146.0];
const SILOS: [f32; 4] = [-88.0, -71.0, -54.0, -37.0];
const PAD: (Vec2, Vec2) = (vec2(0.0, 150.0), vec2(0.0, -1.0));

const fn v(x: f32, z: f32) -> Vec2 {
    vec2(x, z)
}

// ---- the ground ----

fn wave(x: f32, z: f32, len: f32, seed: f32) -> f32 {
    noise2(x / len, z / len, seed)
}

/// The valley before anybody dug there.
fn natural(x: f32, z: f32) -> f32 {
    let bend = 46.0 * wave(x, z, 310.0, 1.0);
    let east = smooth(48.0, 640.0, x + bend);
    let west = smooth(-262.0, -760.0, x + 0.7 * bend);
    // the ridge the tunnel leads through
    let spur = 34.0 * (-((x - 84.0) / 40.0).powi(2) - ((z + 186.0) / 44.0).powi(2)).exp();
    let hills = (east + west).min(1.0);
    if hills <= 0.0 {
        return spur + 0.5 * wave(x, z, 60.0, 5.0);
    }
    let rough = 34.0 * wave(x, z, 230.0, 2.0) + 13.0 * wave(x, z, 82.0, 3.0) + 3.0 * wave(x, z, 27.0, 4.0);
    175.0 * east + 150.0 * west + spur + rough * hills.powf(0.8) + 0.5 * wave(x, z, 60.0, 5.0)
}

/// The highest terraces end this far from the floor.
const REACH: f32 = 240.0;

/// Metres outside of the pit's floor.
fn beyond(q: Vec2) -> f32 {
    let far = along(&AXIS, q).0 - FLOOR;
    if far > REACH + 8.0 {
        return far;
    }
    far + 5.0 * wave(q.x, q.y, 48.0, 6.0) + 1.6 * wave(q.x, q.y, 15.0, 7.0)
}

/// The surface the diggers left behind, `s` metres from the floor.
fn cut(s: f32, q: Vec2) -> f32 {
    if s <= 0.0 {
        return DEEP;
    }
    // no terrace is as wide as the next one, higher up
    let calm = smooth(28.0, 62.0, s);
    let s = s + calm * (6.5 * noise3(vec3(q.x / 88.0, s / 27.0, q.y / 88.0)) + 9.0 * wave(q.x, q.y, 190.0, 15.0));
    if s <= 0.0 {
        return DEEP;
    }
    let k = (s / TREAD).floor();
    let steps = STEP * (k + smooth(0.0, FACE, s - k * TREAD));
    // here and there the faces have come down as scree
    let slid = calm * smooth(0.30, 0.46, wave(q.x, q.y, 74.0, 16.0));
    DEEP + mix(steps, STEP * (s / TREAD + 0.15), slid)
}

/// The haul road, from the yard down to the floor: around the north end.
fn ramp() -> Vec<Vec3> {
    let (a, b) = (AXIS[0], AXIS[1]);
    let d = (b - a).normalize();
    let west = vec2(-d.y, d.x);
    let (long, turn) = (a.distance(b), std::f32::consts::PI);
    let round = turn * (FLOOR + 22.0);
    let total = long + round + long * 0.70;
    (0..=90)
        .map(|k| {
            let s = k as f32 / 90.0 * total;
            let y = DEEP * smooth_line(s / total);
            let out = FLOOR + (y - DEEP - STEP) * TREAD / STEP + 9.0;
            let p = if s < long {
                b - d * s + west * out
            } else if s < long + round {
                let t = (s - long) / round * turn;
                a + west * out * t.cos() - d * out * t.sin()
            } else {
                a + d * (s - long - round) - west * out
            };
            Vec3::new(p.x, y, p.y)
        })
        .collect()
}

/// even fall, level at both ends
fn smooth_line(t: f32) -> f32 {
    ((t - 0.03) / 0.94).clamp(0.0, 1.0)
}

/// Heaps of broken stone below the sieves: middle, radius and height.
const HEAPS: [(Vec2, f32, f32); 3] = [(v(-98.0, -113.0), 17.0, 12.0), (v(-62.0, -117.0), 19.0, 13.6), (v(-25.0, -113.0), 16.0, 11.5)];

/// Settling basin for the water from the pit.
const BASIN: (Vec2, Vec2) = (v(-104.0, 172.0), v(17.0, 11.0));

fn river(z: f32) -> f32 {
    -232.0 + 21.0 * (z / 118.0).sin() + 9.0 * (z / 47.0 + 1.0).sin()
}

fn terrain() -> Relief {
    const CELL2: f32 = 2.0;
    let n = (2.0 * HALF / CELL2) as usize + 1;
    let road: Vec<Vec3> = ramp();
    let flat_road: Vec<Vec2> = road.iter().map(|p| v(p.x, p.z)).collect();
    let track = Track::new(flat_road.clone());
    let rows: Vec<usize> = (0..n).collect();
    // the valley is smooth: every other point will do
    let half: Vec<usize> = (0..=n / 2).collect();
    let line = |&j: &usize| half.iter().map(|&i| natural(i as f32 * 2.0 * CELL2 - HALF, j as f32 * 2.0 * CELL2 - HALF)).collect::<Vec<f32>>();
    let valley = Relief { w: n / 2 + 1, d: n / 2 + 1, x0: -HALF, z0: -HALF, cell: 2.0 * CELL2, h: spread(&half, line).concat(), near: None };
    let h = spread(&rows, |&j| {
        (0..n)
            .map(|i| {
                let (x, z) = (i as f32 * CELL2 - HALF, j as f32 * CELL2 - HALF);
                let q = v(x, z);
                let mut h = valley.at(x, z);
                // level ground for the works, the railway and the road
                let out = |c: Vec2, r: Vec2| ((q - c).abs() - r).max(Vec2::ZERO).length();
                let yard = out(v(-32.0, 22.0), v(112.0, 172.0)).min(out(v(16.0, -186.0), v(22.0, 40.0)));
                h = mix(h, 0.0, smooth(46.0, 0.0, yard));
                h = mix(h, 0.0, smooth(70.0, 6.0, ((x + 168.0).abs() - 34.0).max(0.0)));
                // the platform where trucks tip into the crusher, and the way up
                let tip = out(v(60.0, -60.0), v(7.0, 13.0));
                h = h.max(7.0 - 1.1 * tip);
                let way = ((z - (-47.0)) / 62.0).clamp(0.0, 1.0);
                if (z + 47.0) > 0.0 && way < 1.0 {
                    h = h.max(7.0 * (1.0 - way) - 1.1 * ((x - 61.0).abs() - 5.0).max(0.0));
                }
                // the pit, never higher than the hill was
                let s = beyond(q);
                if s < REACH {
                    let c = cut(s, q);
                    let rim = if tip < 9.0 { 1e3 } else { c };
                    h = h.min(rim + 0.35 * wave(x, z, 9.0, 8.0) * smooth(-2.0, 4.0, s));
                }
                // the haul road, cut and filled
                if s > -30.0 && s < 80.0 {
                    let (d, at) = along(&flat_road, q);
                    if d < 17.0 && at > 0.5 && at < track.len() - 0.5 {
                        let k = at / track.len() * (road.len() - 1) as f32;
                        let i = (k as usize).min(road.len() - 2);
                        let y = mix(road[i].y, road[i + 1].y, k - i as f32);
                        h = mix(h, y, smooth(12.0, 7.5, d));
                    }
                }
                // blasted stone before the face
                for (c, r, top) in [(v(226.0, -88.0), 17.0, 6.0), (v(236.0, -40.0), 14.0, 4.6), (v(170.0, -140.0), 12.0, 3.6)] {
                    let d = q.distance(c) + 2.0 * wave(x, z, 6.0, 9.0);
                    if d < r {
                        h = h.max(DEEP + top * smooth(r, 0.0, d));
                    }
                }
                let d = q.distance(POOL.0) + 3.5 * wave(x, z, 22.0, 10.0);
                h -= 7.0 * smooth(POOL.1, POOL.1 * 0.45, d);
                for (c, r, top) in HEAPS {
                    let d = q.distance(c);
                    h = h.max((top - 0.4) * (1.0 - d / r) + 0.25 * wave(x, z, 5.0, 11.0));
                }
                let o = (q - BASIN.0).abs() - BASIN.1;
                h -= 2.6 * smooth(-0.5, -3.0, o.x.max(o.y));
                // river
                let d = (x - river(z)).abs() * 0.95;
                h - 4.4 * smooth(13.0, 4.0, d)
            })
            .collect::<Vec<f32>>()
    })
    .concat();
    let mut r = Relief { w: n, d: n, x0: -HALF, z0: -HALF, cell: CELL2, h, near: None };
    // no thin rock over the tunnel, and open ground before it
    let len = BORE[0].distance(BORE[1]);
    for k in 0..r.h.len() {
        let q = v(r.x0 + (k % n) as f32 * CELL2, r.z0 + (k / n) as f32 * CELL2);
        if q.x < 0.0 || q.x > 160.0 || q.y < -230.0 || q.y > -130.0 {
            continue;
        }
        let t = (q - BORE[0]).dot(BORE[1] - BORE[0]) / len;
        let d = (q - BORE[0]).perp_dot(BORE[1] - BORE[0]).abs() / len;
        if d < 15.0 && t > 4.0 && t < len - 4.0 {
            r.h[k] = r.h[k].max(HEAD + 5.0 - 0.7 * (d - 6.0).max(0.0));
        } else if d < 6.0 && t > -26.0 && t <= 1.0 || d < 6.0 && t >= len - 1.0 && t < len + 9.0 {
            r.h[k] = r.h[k].min(0.0);
        }
    }
    r
}

/// Mountains around, to look at.
fn country() -> Relief {
    let (n, cell) = (91usize, 110.0f32);
    let o = -((n - 1) as f32) * 0.5 * cell;
    let h = (0..n * n)
        .map(|k| {
            let (x, z) = (o + (k % n) as f32 * cell, o + (k / n) as f32 * cell);
            let far = smooth(700.0, 3800.0, (x + 170.0).abs() * 0.85 + 0.2 * z.abs());
            let ridge = 1.0 - (2.0 * wave(x, z, 1500.0, 20.0)).abs().min(1.0);
            natural(x, z) + far * (190.0 + 330.0 * ridge + 120.0 * wave(x, z, 620.0, 21.0))
        })
        .collect();
    Relief { w: n, d: n, x0: o, z0: o, cell, h, near: None }
}

struct Pit {
    paint: Paint,
    canvas: Arc<Canvas>,
}

impl Pit {
    /// > 0 outside the bore of the tunnel
    fn bore(&self, p: Vec3) -> f32 {
        let len = BORE[0].distance(BORE[1]);
        let q = v(p.x, p.z) - BORE[0];
        let u = (BORE[1] - BORE[0]) / len;
        let (t, d) = (q.dot(u), q.perp_dot(u).abs());
        // walls upright, the top round
        let arch = v(d, (p.y - (HEAD - WIDE)).max(0.0)).length() - WIDE;
        arch.max(-p.y - 0.3).max(-9.0 - t).max(t - len - 9.0)
    }
}

impl Shape for Pit {
    fn solid(&self, r: &Relief, p: Vec3) -> f32 {
        let far = displaced(r, p, 0.0);
        let c = if p.x < 150.0 && p.z < -140.0 && p.x > 10.0 { self.bore(p) } else { f32::MAX };
        if far.abs() > 4.0 {
            // (nothing below reaches that far)
            return if c < 3.0 { far.min(c * 2.0) } else { far };
        }
        // upright joints and flat beds: granite breaks into blocks
        let n = noise3(p * vec3(0.13, 0.045, 0.13));
        let m = noise3(p * vec3(0.31, 0.16, 0.31) + 9.0);
        let k = noise3(p * vec3(0.75, 0.40, 0.75) + 31.0);
        let f = displaced(r, p, 0.8 * n + 0.75 * m + 0.4 * k - 0.3);
        if c < 3.0 { f.min(c * 2.0) } else { f }
    }

    fn wants_rock(&self, lo: Vec2, hi: Vec2) -> bool {
        let len = BORE[0].distance(BORE[1]);
        let u = (BORE[1] - BORE[0]) / len;
        [-8.0, 0.0, 10.0, len - 10.0, len, len + 8.0].iter().any(|&s| {
            let p = BORE[0] + u * s;
            p.distance(p.clamp(lo, hi)) < 11.0
        })
    }

    fn detailed(&self, lo: Vec2, hi: Vec2) -> bool {
        beyond((lo + hi) * 0.5) < 175.0
    }

    fn deepest(&self, lo: Vec2, hi: Vec2) -> f32 {
        if self.wants_rock(lo, hi) { -3.0 } else { f32::MAX }
    }

    fn paint(&self, _: &Relief, x: f32, z: f32) -> [f32; 2] {
        if x.abs().max(z.abs()) > self.paint.half {
            return [0.30 + 0.6 * smooth(0.05, 0.35, noise2(x * 0.0021, z * 0.0021, 3.0)), 0.0];
        }
        self.paint.at(x, z)
    }

    fn green(&self, x: f32, z: f32) -> f32 {
        let [grass, gravel] = self.paint.at(x, z);
        let worn = self.canvas.at(x, z).map_or(0.0, |c| c[0] + c[1] + c[2]);
        smooth(0.35, 0.8, grass) * (1.0 - smooth(0.1, 0.4, gravel)) * (1.0 - smooth(0.05, 0.4, worn))
    }

    fn dust(&self, x: f32, z: f32) -> Option<f32> {
        if let Some(c) = self.canvas.at(x, z).filter(|c| c.iter().sum::<f32>() > 0.3) {
            return Some(0.55 * c[ASPHALT] + 0.12 * c[CONCRETE] + 0.85 * c[DIRT] + 0.15 * c[LAWN]);
        }
        Some(mix(0.2, 0.9, self.paint.at(x, z)[1]))
    }
}

/// What lies on the ground of the yard: roads of rolled gravel, slabs of
/// concrete, dusty worn ground, grass.
fn yard() -> Canvas {
    let mut c = Canvas { px: vec![[0; 4]; DOTS * DOTS] };
    let quad = |x0: f32, x1: f32, z0: f32, z1: f32| [v(x0, z0), v(x1, z0), v(x1, z1), v(x0, z1)];
    c.fill(&quad(-142.0, 82.0, -150.0, 188.0), DIRT);
    c.fill(&quad(-5.0, 38.0, -224.0, -146.0), DIRT);
    // grass where nobody drives
    for (x0, x1, z0, z1) in [(-140.0, -131.0, 60.0, 126.0), (-88.0, -68.0, 14.0, 52.0), (-56.0, -12.0, 18.0, 50.0), (66.0, 80.0, 0.0, 84.0), (18.0, 78.0, 170.0, 186.0), (-52.0, -14.0, 140.0, 160.0), (-140.0, -122.0, -150.0, -98.0), (30.0, 38.0, -150.0, -78.0)] {
        c.fill(&quad(x0, x1, z0, z1), LAWN);
    }
    // slabs around the houses
    for (x0, x1, z0, z1) in [(-70.0, -6.0, 58.0, 104.0), (24.0, 52.0, -76.0, -40.0), (-58.0, -24.0, -78.0, -42.0), (-153.0, -139.0, -98.0, -27.0), (-132.0, -88.0, 4.0, 106.0), (-128.0, -96.0, 128.0, 150.0), (18.0, 48.0, -4.0, 64.0), (-6.0, 6.0, 140.0, 158.0), (-84.0, -70.0, 106.0, 122.0)] {
        c.fill(&quad(x0, x1, z0, z1), CONCRETE);
    }
    // the ways of the trucks
    let r = ASPHALT;
    c.band(&[v(-182.0, 166.0), v(-140.0, 166.0), v(-60.0, 163.0), v(0.0, 164.0), v(8.0, 140.0), v(9.0, 70.0), v(9.0, -20.0), v(6.0, -90.0), v(4.0, -150.0), v(12.0, -185.0), v(34.0, -197.0)], 9.0, r);
    c.band(&[v(9.0, -10.0), v(40.0, -14.0), v(61.0, 18.0), v(61.0, -52.0)], 10.0, r);
    c.band(&[v(61.0, 18.0), v(76.0, 60.0), v(88.0, 78.0), v(110.0, 74.0)], 11.0, r);
    c.band(&[v(9.0, 110.0), v(-10.0, 110.0), v(-76.0, 110.0), v(-84.0, 90.0), v(-82.0, 60.0), v(-80.0, 0.0), v(-76.0, -40.0), v(-80.0, -86.0), v(-30.0, -90.0), v(4.0, -88.0)], 8.0, r);
    c.band(&[v(-80.0, -30.0), v(-126.0, -30.0), v(-128.0, -96.0)], 7.0, r);
    c.band(&[v(9.0, 128.0), v(30.0, 128.0), v(74.0, 128.0)], 9.0, r);
    for (p, k, _) in HEAPS {
        c.disc(p, k + 3.0, DIRT);
    }
    c.soften();
    c
}

pub fn plan() -> Plan {
    let relief = terrain();
    let canvas = Arc::new(yard());
    let road = ramp();
    let mut ground = Paint::new(HALF, |x, z| {
        let q = v(x, z);
        let wild = 0.55 + 0.45 * wave(x, z, 70.0, 12.0) + 0.2 * wave(x, z, 16.0, 13.0);
        let s = beyond(q);
        let dug = s < REACH && cut(s, q) < natural(x, z) + 0.8;
        if dug {
            // grass comes back on the oldest shelves
            let old = smooth(26.0, 90.0, cut(s, q)) * smooth(0.45, 0.7, wild);
            return [0.55 * old, 0.95 - 0.55 * old];
        }
        let d = (x - river(z)).abs();
        // reeds, then stones along the river
        [wild.max(0.34) * smooth(5.0, 10.0, d), smooth(9.0, 6.0, d) * 0.8]
    });
    let near = |ground: &mut Paint, l: &[Vec2], w: f32| ground.line(l, w + 2.0, |d, c| {
        let k = smooth(w + 2.0, w * 0.8, d);
        c[0] = (c[0] as f32 * (1.0 - k)) as u8;
        c[1] = c[1].max((k * 235.0) as u8);
    });
    // tracks up the hill, and the lane by the river
    near(&mut ground, &[v(33.0, -196.0), v(20.0, -230.0), v(44.0, -270.0), v(110.0, -290.0), v(190.0, -312.0), v(290.0, -320.0), v(380.0, -270.0), v(430.0, -160.0), v(440.0, -20.0), v(420.0, 110.0)], 2.6);
    near(&mut ground, &[v(-184.0, 200.0), v(-150.0, 260.0), v(-96.0, 318.0), v(-60.0, 380.0), v(-66.0, 450.0)], 2.4);

    let mut b = Build::default();
    #[cfg(test)]
    {
        b.exact = true;
    }
    let g = |x: f32, z: f32| {
        // the height of the drawn triangles, 4 m apart
        let (u, w) = ((x + HALF) / CELL, (z + HALF) / CELL);
        let (i, k) = (u.floor(), w.floor());
        let (fu, fw) = (u - i, w - k);
        let at = |i: f32, k: f32| relief.at(i * CELL - HALF, k * CELL - HALF);
        if fu + fw <= 1.0 {
            at(i, k) + (at(i + 1.0, k) - at(i, k)) * fu + (at(i, k + 1.0) - at(i, k)) * fw
        } else {
            at(i + 1.0, k + 1.0) + (at(i, k + 1.0) - at(i + 1.0, k + 1.0)) * (1.0 - fu) + (at(i + 1.0, k) - at(i + 1.0, k + 1.0)) * (1.0 - fw)
        }
    };
    works(&mut b, &g);
    old_hall(&mut b, &g);
    yard_things(&mut b, &g);
    railway(&mut b, &g);
    pit(&mut b, &g, &relief, &road);
    village(&mut b, &g);

    // ---- river ----
    let bank: Vec<Vec2> = (-46..=46).map(|k| v(river(k as f32 * 16.0), k as f32 * 16.0)).filter(|p| p.y.abs() < HALF + 20.0).collect();
    let fall = |z: f32| -2.35 - 0.0006 * (z + HALF);
    let stream: Vec<(Vec2, f32)> = bank.iter().map(|p| (*p, fall(p.y))).collect();
    b.ribbon(&bank, 15.0, 6.0, |_, z| fall(z), Mat::River, |d, e| vec2(d, e));

    // ---- trees ----
    let mut trees: Vec<(f32, (Vec3, f32, Species))> = Vec::new();
    let mut woods = Vec::new();
    let n = (2.0 * HALF / 10.0) as i32;
    for k in 0..n * n {
        let r = |s: i32| hash3(k, s, 61);
        let q = v((k % n) as f32 + 0.1 + 0.8 * r(1), (k / n) as f32 + 0.1 + 0.8 * r(2)) * 10.0 - HALF;
        let near_yard = (q - v(-32.0, 0.0)).abs() - v(118.0, 196.0);
        let s = beyond(q);
        let dug = s < REACH && cut(s, q) < natural(q.x, q.y) + 3.0 || s < 12.0;
        let line = |x: f32, w: f32| (q.x - x).abs() < w;
        let hut = VILLAGE.iter().any(|h| q.distance(v(h.0, h.1)) < 13.0);
        if near_yard.max_element() < 0.0 || dug || line(river(q.y), 11.0) || line(-162.0, 9.0) || line(-186.0, 9.0) || line(-146.0, 5.0) || hut || (q - v(16.0, -190.0)).abs().cmplt(v(30.0, 44.0)).all() {
            continue;
        }
        let hill = smooth(-300.0, -380.0, q.x) + smooth(60.0, 160.0, q.x);
        let dense = 0.10 + 0.75 * hill * smooth(-0.35, 0.2, wave(q.x, q.y, 120.0, 14.0)) + 0.3 * smooth(26.0, 12.0, (q.x - river(q.y)).abs());
        let [_, gravel] = ground.at(q.x, q.y);
        let y = g(q.x, q.y);
        let steep = (g(q.x + 2.0, q.y) - g(q.x - 2.0, q.y)).hypot(g(q.x, q.y + 2.0) - g(q.x, q.y - 2.0)) / 4.0;
        if r(3) > dense || gravel > 0.2 || steep > 0.85 || q.abs().max_element() > HALF - 8.0 {
            continue;
        }
        let pine = r(4) < 0.18 + 0.6 * smooth(30.0, 90.0, y);
        let sp = if pine { Species::Pine } else { Species::Broadleaf };
        let rad = if pine { 2.0 + 2.2 * r(5) } else { 2.2 + 2.6 * r(5) };
        let p = Vec3::new(q.x, y - 0.2, q.y);
        if !COURSES.iter().all(|c| off_course(c.1, PAD, p, rad, rad * sp.height_k())) {
            continue;
        }
        trees.push((q.distance(v(60.0, -20.0)), (p, rad, sp)));
    }
    trees.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, (p, r, sp)) in trees.split_off(trees.len().min(950)) {
        woods.push((p, r, r * sp.height_k(), sp));
    }

    let len = BORE[0].distance(BORE[1]);
    let u = (BORE[1] - BORE[0]) / len;
    let caves = vec![((0..=16).map(|k| {
        let p = BORE[0] + u * (len * k as f32 / 16.0);
        Vec3::new(p.x, -0.3, p.y)
    }).collect(), WIDE)];
    let wet = Color::new(0.10, 0.30, 0.30, 1.0);
    let map = canvas.px.concat();
    Plan {
        relief,
        far: country(),
        half: HALF,
        shape: Box::new(Pit { paint: ground, canvas }),
        voxel: 2.0,
        steep: 1.15,
        build: b,
        caves,
        trees: trees.into_iter().map(|t| t.1).collect(),
        woods,
        sights: vec![(Vec3::new(-30.0, 10.0, 0.0), 260.0)],
        water: vec![
            (Vec3::new(POOL.0.x, LEVEL - 1.0, POOL.0.y), Vec3::new(80.0, 2.0, 80.0), wet),
            (Vec3::new(BASIN.0.x, -1.8, BASIN.0.y), Vec3::new(BASIN.1.x * 2.0, 2.0, BASIN.1.y * 2.0), wet),
        ],
        stream,
        stream_w: 13.0,
        pad: PAD,
        map,
    }
}

// ---- the works ----

const CRUSHER: Hall = Hall {
    x: (28.0, 46.0),
    z: (-71.0, -49.0),
    rows: &[6.0, 12.4, 19.0],
    floors: &[5.6],
    bay: 5.5,
    open: 0.25,
    panes: 0.55,
    gone: (0.0, 0.0),
    // the belt leaves in the west, trucks tip in the east
    cuts: &[(2, -63.5, -56.5, 5.7, 11.0), (3, -65.0, -55.0, 6.6, 12.6), (1, 33.0, 40.0, -0.5, 5.0), (0, 33.0, 40.0, -0.5, 5.0)],
    shafts: &[(39.0, 45.0, -57.0, -50.0, 1.0, 6.0)],
    seed: 5,
    ..HALL
};

const SIEVES: Hall = Hall {
    x: (-54.0, -30.0),
    z: (-73.0, -47.0),
    rows: &[7.0, 14.0, 21.0, 29.0],
    floors: &[7.0, 14.0, 21.0],
    bay: 6.0,
    open: 0.30,
    panes: 0.45,
    gone: (0.0, 0.0),
    cuts: &[
        (3, -64.0, -56.0, 21.2, 27.4),
        (2, -64.0, -56.0, 14.2, 20.2),
        (2, -64.0, -56.0, 21.2, 27.4),
        (0, -46.0, -38.0, 14.2, 20.0),
        (2, -56.0, -49.0, -0.5, 6.0),
        (3, -56.0, -49.0, -0.5, 6.0),
        (1, -46.0, -39.0, 7.2, 13.0),
        (1, -46.0, -38.0, 14.2, 20.0),
    ],
    // the stone falls from sieve to sieve
    shafts: &[(-52.0, -44.0, -72.0, -65.0, 1.0, 22.0)],
    columns: (12.0, 13.0),
    seed: 9,
    ..HALL
};

fn works(b: &mut Build, g: &dyn Fn(f32, f32) -> f32) {
    let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    CRUSHER.build(b);
    SIEVES.build(b);
    // wall that holds the platform, hopper and bumper for the trucks
    b.block(p(47.2, -0.6, -60.0), Vec3::X * 1.0, Vec3::Z * 14.0, 7.5, Mat::Concrete, None);
    for z in [-67.5, -52.5] {
        b.block(p(49.0, 6.6, z), Vec3::X * 0.5, Vec3::Z * 2.0, 1.0, Mat::Concrete, None);
    }
    // the crusher itself: a cone between two floors
    b.round(p(42.0, 0.0, -53.5), &[(0.0, 2.2), (1.4, 2.2), (2.0, 1.5), (4.4, 2.6), (5.4, 2.6)], 16, Mat::Steel, vec2(pack(props::YELLOW), 0.0));
    // sieves on their floors
    for (y, z) in [(7.1, -55.0), (14.1, -51.5), (21.1, -51.0)] {
        let at = At { c: p(-36.0, y, z), d: Vec2::X };
        at.shape(b, (0.0, 0.0, 0.5), (3.4, 1.4), (3.4, 1.4), 0.35, Mat::Steel, vec2(pack(props::GREY), 0.0));
        at.shape(b, (0.0, 0.0, 0.95), (3.2, 1.3), (3.4, 1.5), 1.0, Mat::Steel, vec2(pack(props::RED), 0.0));
        for a in [-2.8, 2.8] {
            at.steel(b, (a, 0.0, 0.0), (0.15, 1.3, 0.5), props::DARK);
        }
    }
    // stone up from the crusher, and on to the silos
    props::gallery(b, p(28.0, 5.9, -60.0), p(-30.0, 21.4, -60.0), 6.2, 4.8, 1, 3);
    props::gallery(b, p(-54.0, 14.4, -60.0), p(-142.0, 33.6, -60.0), 6.2, 4.8, 0, 4);
    for (x, y) in [(13.0, 9.4), (-14.0, 16.6)] {
        props::trestle(b, p(x, g(x, -60.0), -60.0), v(1.0, 2.4), y - g(x, -60.0), 0.9, props::GREY);
    }
    for (x, y) in [(-72.0, 17.8), (-93.0, 22.4), (-114.0, 27.0), (-130.0, 30.4)] {
        props::trestle(b, p(x, g(x, -60.0), -60.0), v(1.2, 2.4), y - g(x, -60.0), 1.3, props::GREY);
    }
    // belts out to the heaps
    for ((q, _, top), x) in HEAPS.into_iter().zip([-50.0, -42.0, -34.0]) {
        let (from, to) = (p(x, 14.6, -73.4), p(q.x, top + 2.4, q.y));
        props::stacker(b, from, to);
        let m = from.lerp(to, 0.45);
        props::trestle(b, p(m.x, g(m.x, m.z), m.z), v(0.8, 0.9), m.y - 1.5 - g(m.x, m.z), 0.8, props::YELLOW);
    }
    // ---- silos over the siding, a house for the belt on top ----
    for (k, z) in SILOS.into_iter().enumerate() {
        let c = p(-146.0, 0.0, z);
        for i in 0..8 {
            let a = v(5.0, 0.0).rotate(Vec2::from_angle((i as f32 + 0.5) * std::f32::consts::FRAC_PI_4));
            b.block(c + flat(a) - Vec3::Y * 0.6, Vec3::X * 0.42, Vec3::Z * 0.42, 7.9, Mat::Concrete, None);
        }
        ruin::lid(b, c + Vec3::Y * 7.6, (if k == 3 { 3.6 } else { 0.9 }, 5.6), 0.5, 24);
        // the last one was cut open to be mended
        let shell = |a: f32, y: f32| {
            let from_x = (a.fract() - 0.5).abs().min(a.fract().min(1.0 - a.fract()));
            if k == 3 && from_x < 0.105 && y > 10.0 && y < 18.0 { HOLE } else { CAST }
        };
        ruin::tube(b, c, &[(7.4, 5.6), (10.0, 5.6), (14.0, 5.6), (18.0, 5.6), (24.0, 5.6), (30.0, 5.6)], 0.35, 24, &shell);
        ruin::lid(b, c + Vec3::Y * 30.2, (0.6, 5.7), 0.4, 24);
        if k != 3 {
            b.round(c + Vec3::Y * 5.6, &[(0.0, 0.7), (1.7, 2.2)], 12, Mat::Steel, vec2(pack(props::GREY), 0.0));
        }
        for y in [12.0, 21.0] {
            for i in 0..12 {
                let at = |i: i32| c + flat(Vec2::from_angle(i as f32 * std::f32::consts::TAU / 12.0) * 5.85) + Vec3::Y * y;
                if k != 3 || y > 20.0 {
                    props::beam(b, at(i), at(i + 1), 0.07, props::GREY);
                }
            }
        }
    }
    Hall { x: (-150.0, -142.0), z: (-95.0, -30.0), base: 30.3, rows: &[32.8, 38.8], floors: &[], bay: 6.5, open: 0.35, panes: 0.55, gone: (0.0, 0.0), cuts: &[(3, -64.0, -56.0, 30.6, 38.0), (0, -149.0, -143.0, 30.6, 36.6), (1, -149.0, -143.0, 30.6, 36.6)], seed: 13, ..HALL }.build(b);
    props::stairs(b, p(-139.0, 0.0, -101.0), p(-139.0, 15.0, -78.0), 1.2);
    props::stairs(b, p(-137.4, 15.0, -78.0), p(-137.4, 30.3, -101.0), 1.2);
    b.block(p(-138.2, 14.8, -76.6), Vec3::X * 1.6, Vec3::Z * 1.4, 0.2, Mat::Steel, Some(vec2(pack(props::GREY), 0.0)));
    b.block(p(-140.0, 30.1, -100.0), Vec3::X * 4.0, Vec3::Z * 5.0, 0.2, Mat::Steel, Some(vec2(pack(props::GREY), 0.0)));
    props::trestle(b, p(-138.2, 0.0, -76.6), v(1.2, 1.0), 14.8, 0.0, props::GREY);
    props::trestle(b, p(-138.2, 0.0, -102.4), v(1.4, 1.2), 30.1, 0.0, props::GREY);

    // ---- workshop for the trucks ----
    Shed {
        x: (-62.0, -14.0),
        z: (62.0, 98.0),
        base: 0.0,
        eave: 11.0,
        ridge: 15.0,
        colour: 4,
        roof: 0,
        doors: &[(0, 74.0, 86.0, 7.4), (1, 74.0, 86.0, 7.4), (3, -53.1, -46.5, 7.0), (3, -37.4, -30.8, 7.0), (3, -21.7, -15.1, 7.0), (2, -37.4, -30.8, 7.0)],
        seed: 3,
    }
    .build(b);
    b.block(p(-38.0, -0.5, 80.0), Vec3::X * 23.8, Vec3::Z * 17.8, 0.62, Mat::Concrete, None);
    let from = b.v.len();
    // a crane that runs along the hall, a truck and an engine under repair
    for z in [62.9, 97.1] {
        b.block(p(-38.0, 8.9, z), Vec3::X * 23.4, Vec3::Z * 0.25, 0.5, Mat::Steel, Some(vec2(pack(props::GREY), 0.0)));
    }
    b.block(p(-50.0, 9.3, 80.0), Vec3::X * 0.5, Vec3::Z * 17.0, 0.9, Mat::Steel, Some(vec2(pack(props::YELLOW), 0.0)));
    b.block(p(-50.0, 7.9, 69.0), Vec3::X * 0.2, Vec3::Z * 0.2, 1.5, Mat::Steel, Some(vec2(pack(props::DARK), 0.0)));
    props::dumper(b, At { c: p(-24.0, 0.12, 68.0), d: v(-1.0, 0.0) }, false);
    props::loader(b, At { c: p(-58.0, 0.12, 91.5), d: v(0.0, 1.0) });
    for (x, z, l) in [(-44.0, 63.6, 5.0), (-56.0, 64.0, 3.0), (-20.0, 96.0, 1.2)] {
        boxed(b, p(x, 0.1, z), v(l, 0.0), 0.5, 0.95, props::TIMBER);
        boxed(b, p(x, 0.1, z), v(l * 0.9, 0.0), 0.35, 1.5, [0.40, 0.15, 0.11]);
    }
    props::tyres(b, p(-59.5, 0.12, 70.5), 3);
    ruin::dim(b, from, 0.6);
}

/// Where blocks were sawn a hundred years ago: brick, half its windows gone.
fn old_hall(b: &mut Build, g: &dyn Fn(f32, f32) -> f32) {
    Hall {
        x: (-126.0, -94.0),
        z: (10.0, 100.0),
        rows: &[7.2, 13.0],
        floors: &[],
        bay: 6.0,
        open: 0.42,
        panes: 0.30,
        gone: (0.0, 0.16),
        cuts: &[(0, -115.0, -105.0, -0.5, 8.0), (1, -115.0, -105.0, -0.5, 8.0), (2, 46.0, 56.0, -0.5, 7.0), (3, 46.0, 56.0, -0.5, 7.0)],
        columns: (10.7, 15.0),
        seed: 21,
        ..HALL
    }
    .build(b);
    let from = b.v.len();
    // frame saws that were left behind, with a block in one of them
    for z in [27.0, 73.0] {
        for s in [-1.0, 1.0] {
            props::trestle(b, Vec3::new(-100.0 + 1.8 * s, 0.1, z), v(0.3, 2.0), 3.6, 0.0, props::RED);
        }
        b.block(Vec3::new(-100.0, 3.6, z), Vec3::X * 2.6, Vec3::Z * 2.3, 0.5, Mat::Steel, Some(vec2(pack(props::RED), 0.0)));
        props::blocks(b, Vec3::new(-101.2, 0.1, z), v(1.0, 0.0), 1, z as i32);
    }
    ruin::dim(b, from, 0.6);
    ruin::rubble(b, Vec3::new(-119.0, 0.2, 88.0), 4.0, 26, 3);
    // its chimney
    let c = Vec3::new(-84.0, g(-84.0, 32.0), 32.0);
    b.block(c - Vec3::Y * 0.5, Vec3::X * 2.4, Vec3::Z * 2.4, 4.5, Mat::Brick, None);
    ruin::tube(b, c, &[(4.0, 1.9), (12.0, 1.7), (20.0, 1.5), (27.0, 1.3), (28.2, 1.55)], 0.35, 14, &|_, _| ruin::BRICK);
}

// ---- what stands about ----

/// Containers beside the lane between them: x, z, height in containers,
/// colour, open at the ends.
const BOXES: [(f32, f32, usize, usize, bool); 12] = [
    (22.5, 6.5, 2, 3, false), (22.5, 19.3, 1, 1, true), (22.5, 32.1, 2, 2, false), (22.5, 44.9, 2, 4, false), (22.5, 57.7, 1, 0, false),
    (31.5, 6.5, 1, 5, false), (31.5, 19.3, 2, 3, false), (31.5, 32.1, 2, 1, false), (31.5, 44.9, 1, 3, true), (31.5, 57.7, 2, 2, false),
    (34.2, 19.3, 1, 4, false), (34.2, 32.1, 1, 0, false),
];

fn yard_things(b: &mut Build, g: &dyn Fn(f32, f32) -> f32) {
    let on = |x: f32, z: f32| Vec3::new(x, g(x, z), z);
    let south = v(0.0, 1.0);
    for (x, z, n, c, open) in BOXES {
        for k in 0..n {
            props::container(b, At { c: on(x, z) + Vec3::Y * (2.6 * k as f32), d: south }, c + k, open);
        }
    }
    // ---- blocks for masons under the portal crane ----
    for z in [110.0, 146.0] {
        let c = Vec3::new(50.0, g(50.0, z), z);
        boxed(b, c - Vec3::Y * 0.4, v(32.5, 0.0), 0.7, 0.47, [0.55, 0.53, 0.50]);
        b.block(c, Vec3::X * 32.0, Vec3::Z * 0.08, 0.22, Mat::Steel, Some(vec2(pack([0.40, 0.30, 0.24]), 0.0)));
    }
    props::gantry(b, 46.0, (110.0, 146.0), 0.2, 13.0);
    for (k, (x, z)) in [(20.0, 115.0), (20.0, 120.0), (56.0, 115.0), (56.0, 120.5), (20.0, 137.0), (20.0, 142.0), (54.0, 137.0), (57.0, 142.0)].into_iter().enumerate() {
        props::blocks(b, on(x, z), v(1.0, 0.0), 6, k as i32 + 40);
    }
    props::lorry(b, At { c: on(36.0, 128.0), d: v(-1.0, 0.0) }, [0.16, 0.28, 0.42], false);

    // ---- gatehouse, scales, office, parking ----
    Hall { x: (-128.0, -106.0), z: (132.0, 146.0), rows: &[3.4, 6.8], floors: &[3.5], bay: 3.1, open: 0.0, panes: 0.86, gone: (0.0, 0.0), seed: 33, ..HALL }.build(b);
    props::board(b, At { c: on(-120.0, 156.0), d: south }, 5.0, 2.0, [0.16, 0.30, 0.26]);
    let scale = At { c: on(-112.0, 165.0), d: v(1.0, 0.0) };
    scale.steel(b, (0.0, 0.0, -0.2), (9.0, 1.6, 0.42), props::GREY);
    props::lorry(b, At { c: scale.c + Vec3::Y * 0.2, d: v(-1.0, 0.0) }, [0.62, 0.62, 0.58], true);
    props::cabins(b, At { c: on(-128.0, 158.5), d: v(1.0, 0.0) }, 1);
    for (k, x) in (0..7).map(|k| (k, -102.0 + k as f32 * 2.8)) {
        let y = |x: f32, z: f32| g(x, z) + 0.05;
        stripe(b, v(x - 1.4, 134.0), v(x - 1.4, 139.0), 0.1, &y, [0.75, 0.75, 0.72]);
        if hash3(k, 4, 4) < 0.7 {
            super::campus::car(b, v(x, 136.4), south, 300 + k, &|x, z| on(x, z).y);
        }
    }
    // the bar at the entrance
    boxed(b, on(-137.0, 160.6), v(0.25, 0.0), 0.25, 1.15, props::YELLOW);
    props::beam(b, on(-137.0, 160.6) + Vec3::Y, on(-136.6, 164.4) + Vec3::Y * 4.6, 0.06, props::RED);
    fence(b, &[v(-136.0, 159.0), v(-136.0, 104.0), v(-136.0, 40.0), v(-136.0, -24.0)], g, 2.2, false);
    fence(b, &[v(-136.0, 173.0), v(-136.0, 186.0), v(-60.0, 188.0), v(20.0, 188.0), v(82.0, 186.0), v(88.0, 150.0)], g, 2.2, false);
    // the edge of the pit
    fence(b, &[v(82.0, 48.0), v(80.0, 10.0), v(77.0, -36.0)], g, 1.2, false);
    fence(b, &[v(77.0, -80.0), v(80.0, -110.0), v(88.0, -134.0)], g, 1.2, false);
    props::barriers(b, &[v(67.5, -72.0), v(67.5, -47.0)], g);
    props::barriers(b, &[v(54.0, 12.0), v(54.5, -12.0)], g);

    // ---- fuel, water, current ----
    for k in 0..2 {
        let c = on(-80.0 + k as f32 * 6.4, 113.6);
        b.round(c + Vec3::Y * 0.4, &[(0.0, 2.3), (6.2, 2.3), (6.9, 0.6)], 18, Mat::Steel, vec2(pack(props::WHITE), 0.0));
    }
    let (c, l, w) = (on(-76.8, 113.6), 7.4, 4.0);
    for (a, s, u, t) in [(l, 0.0, 0.15, w), (-l, 0.0, 0.15, w), (0.0, w, l, 0.15), (0.0, -w, l, 0.15)] {
        b.block(c + Vec3::new(a, -0.4, s), Vec3::X * u, Vec3::Z * t, 1.4, Mat::Concrete, None);
    }
    let c = on(-70.0, 32.0);
    props::trestle(b, c, v(2.4, 2.4), 17.0, 1.4, props::GREY);
    b.round(c + Vec3::Y * 17.0, &[(0.0, 1.0), (1.6, 3.6), (6.0, 3.6), (7.4, 0.3)], 18, Mat::Steel, vec2(pack([0.42, 0.52, 0.54]), 0.0));
    let c = on(20.0, -40.0);
    for (x, z, h) in [(0.0, 0.0, 2.4), (3.4, 0.0, 2.9), (0.0, 3.6, 2.4)] {
        boxed(b, c + Vec3::new(x, 0.0, z), v(1.3, 0.0), 1.0, h, [0.40, 0.45, 0.42]);
    }
    fence(b, &[v(17.0, -43.0), v(26.0, -43.0), v(26.0, -33.0), v(17.0, -33.0), v(17.0, -43.0)], g, 2.0, false);

    // ---- sorted stone in bays, pipes, a shunter ----
    let wall = |b: &mut Build, x: f32, z: f32, l: f32, w: f32, h: f32| b.block(Vec3::new(x, g(x, z) - 0.4, z), Vec3::X * l, Vec3::Z * w, h + 0.4, Mat::Concrete, None);
    wall(b, -34.0, -24.0, 22.2, 0.25, 3.2);
    for k in 0..6 {
        wall(b, -56.0 + 8.8 * k as f32, -18.0, 0.25, 6.0, if k % 2 == 0 { 3.0 } else { 2.6 });
    }
    for k in 0..5 {
        let c = on(-51.6 + 8.8 * k as f32, -19.0) - Vec3::Y * 0.2;
        let (r, h) = (3.9, 1.5 + 1.7 * hash3(k, 5, 5));
        b.round(c, &[(0.0, r), (h * 0.55, r * 0.52), (h * 0.9, r * 0.16), (h, 0.05)], 16, Mat::Granite, vec2(0.75 + 0.12 * k as f32, 0.0));
    }
    for (n, y) in [(5, 0.0), (4, 0.95), (3, 1.9)] {
        for i in 0..n {
            let x = -8.0 - 1.1 * (5 - n) as f32 * 0.5 - 1.1 * i as f32;
            let c = Vec3::new(x, g(-10.0, 34.0) + 0.55 + y, 34.0);
            // open pipes of concrete
            ruin::tube(b, c - Vec3::Y * 0.55, &[(0.0, 0.5), (1.05, 0.5)], 0.08, 10, &|_, _| CAST);
        }
    }
    let c = Vec3::new(RAILS[1], g(RAILS[1], 62.0).max(-0.2) + 0.27, 5.0);
    let at = At { c, d: south };
    for a in [-1.9, 0.0, 1.9] {
        for s in [-0.75, 0.75] {
            props::wheel(b, at.p(a, s, 0.46), south, 0.46, 0.07);
        }
    }
    at.steel(b, (0.0, 0.0, 0.7), (3.9, 1.3, 0.4), props::DARK);
    at.steel(b, (0.9, 0.0, 1.1), (2.6, 0.8, 1.5), [0.62, 0.32, 0.10]);
    at.steel(b, (-2.4, 0.0, 1.1), (1.2, 1.3, 1.3), [0.62, 0.32, 0.10]);
    at.shape(b, (-2.4, 0.0, 2.4), (1.15, 1.25), (1.1, 1.2), 0.9, Mat::Paint, vec2(pack([0.10, 0.12, 0.14]), 0.7));
    at.steel(b, (-2.4, 0.0, 3.3), (1.35, 1.45, 0.12), props::DARK);
    for a in [-3.92, 3.92] {
        at.steel(b, (a, 0.0, 0.7), (0.05, 1.3, 0.45), props::YELLOW);
    }

    // ---- vehicles, tyres, light ----
    props::dumper(b, At { c: on(60.0, -59.0), d: v(1.0, 0.0) }, true);
    props::dumper(b, At { c: on(72.0, 40.0), d: v(-0.35, -0.94).normalize() }, true);
    props::dumper(b, At { c: on(-46.0, 117.5), d: v(1.0, 0.0) }, false);
    props::loader(b, At { c: on(-44.0, -97.0), d: v(-0.5, -0.86) });
    props::loader(b, At { c: on(-81.0, -101.0), d: v(-0.8, -0.6) });
    props::lorry(b, At { c: on(-72.0, -92.0), d: v(-1.0, 0.0) }, [0.52, 0.15, 0.10], true);
    props::lorry(b, At { c: on(-116.0, -30.0), d: v(1.0, 0.0) }, [0.20, 0.33, 0.24], false);
    for (k, x) in (0..9).map(|k| (k, -66.0 + k as f32 * 5.5)) {
        // a lane of old tyres behind the workshop
        props::tyres(b, on(x, 45.5), 1 + (hash3(k, 7, 7) * 2.4) as usize);
        props::tyres(b, on(x + 1.0, 54.0), 1 + (hash3(k, 8, 7) * 2.4) as usize);
    }
    for (x, z, d) in [(15.5, 84.0, v(-1.0, 0.0)), (14.5, -24.0, v(-1.0, 0.0)), (-88.0, -82.0, v(1.0, 0.0)), (-70.0, 58.0, v(-1.0, 0.0)), (70.0, -40.0, v(-0.7, -0.7)), (14.0, 152.0, v(-1.0, 0.0)), (-12.0, -80.0, v(0.0, -1.0))] {
        props::mast(b, on(x, z), 14.0, d);
    }
    for z in [120.0, 40.0, 0.0] {
        lamp(b, on(-131.0, z), v(1.0, 0.0), 7.5, 1.4);
    }
    props::stand(b, At { c: on(13.5, 141.0), d: v(-1.0, 0.0) });
    // pallets
    for (k, (x, z)) in [(54.0, 30.0), (57.0, 31.0), (54.5, 35.0), (-10.0, 60.0)].into_iter().enumerate() {
        for i in 0..2 + k % 3 {
            boxed(b, on(x, z) + Vec3::Y * (i as f32 * 0.62), v(0.6, 0.1), 0.5, 0.14, props::TIMBER);
            boxed(b, on(x, z) + Vec3::Y * (i as f32 * 0.62 + 0.14), v(0.55, 0.09), 0.46, 0.46, [0.56, 0.54, 0.50]);
        }
    }
    // edge of the basin
    let (c, r) = BASIN;
    for (x, z, l, w) in [(0.0, r.y, r.x + 0.4, 0.4), (0.0, -r.y, r.x + 0.4, 0.4), (r.x, 0.0, 0.4, r.y), (-r.x, 0.0, 0.4, r.y)] {
        b.block(Vec3::new(c.x + x, -3.2, c.y + z), Vec3::X * l, Vec3::Z * w, 3.5, Mat::Concrete, None);
    }
}

fn railway(b: &mut Build, g: &dyn Fn(f32, f32) -> f32) {
    let y = |x: f32, z: f32| g(x, z).max(-0.2);
    props::track(b, &[v(RAILS[0], -HALF + 4.0), v(RAILS[0], HALF - 4.0)], &y);
    props::track(b, &[v(RAILS[0], 150.0), v(RAILS[0] + 5.0, 118.0), v(RAILS[1] - 4.0, 84.0), v(RAILS[1], 52.0), v(RAILS[1], -128.0)], &y);
    let rust = [[0.36, 0.22, 0.16], [0.30, 0.32, 0.33], [0.40, 0.25, 0.17]];
    for (k, z) in [-98.0, -85.6, -73.2, -60.8].into_iter().enumerate() {
        props::wagon(b, At { c: Vec3::new(RAILS[1], y(RAILS[1], z) + 0.27, z), d: v(0.0, 1.0) }, rust[k % 3], k > 1);
    }
    for (k, z) in [18.0, 30.4, 42.8].into_iter().enumerate() {
        props::wagon(b, At { c: Vec3::new(RAILS[1], y(RAILS[1], z) + 0.27, z), d: v(0.0, 1.0) }, rust[(k + 1) % 3], false);
    }
    // buffer, crossing and the lane beside the line
    let c = Vec3::new(RAILS[1], y(RAILS[1], -129.0), -129.0);
    b.block(c, Vec3::X * 1.3, Vec3::Z * 0.4, 1.3, Mat::Steel, Some(vec2(pack(props::YELLOW), 1.0)));
    boxed(b, Vec3::new(RAILS[0], g(RAILS[0], 166.0), 166.0) - Vec3::Y * 0.1, v(1.6, 0.0), 4.6, 0.36, [0.42, 0.42, 0.41]);
    for (x, s) in [(-169.0, 1.0), (-154.0, -1.0)] {
        let p = Vec3::new(x, g(x, 160.0), 160.0);
        post(b, p, 0.07, 3.0, props::WHITE);
        for t in [-1.0, 1.0] {
            props::beam(b, p + Vec3::new(0.1 * s, 2.3, -0.6), p + Vec3::new(0.1 * s, 2.3 + 0.7 * t, 0.6), 0.07, props::RED);
        }
    }
    b.ribbon(&[v(-184.0, -HALF + 3.0), v(-184.0, 200.0), v(-184.0, HALF - 3.0)], 6.5, 8.0, |x, z| g(x, z) + 0.10, Mat::Paint, |_, _| vec2(pack([0.27, 0.27, 0.28]), 0.0));
    let line = |x: f32, z: f32| g(x, z) + 0.15;
    let mut z = -HALF + 8.0;
    while z < HALF - 14.0 {
        stripe(b, v(-184.0, z), v(-184.0, z + 4.0), 0.14, &line, [0.78, 0.78, 0.75]);
        z += 12.0;
    }
    // telegraph poles, wires between them
    let top = |z: f32| Vec3::new(-176.0, g(-176.0, z) + 8.6, z);
    let mut z = -HALF + 24.0;
    while z < HALF - 60.0 {
        let p = top(z);
        b.round(p - Vec3::Y * 9.2, &[(0.0, 0.16), (9.6, 0.11)], 7, Mat::Paint, paint(props::TIMBER).unwrap());
        b.block(p, Vec3::X * 0.9, Vec3::Z * 0.06, 0.12, Mat::Paint, paint(props::TIMBER));
        for s in [-0.8, 0.8] {
            props::wire(b, p + Vec3::X * s + Vec3::Y * 0.2, top(z + 52.0) + Vec3::X * s + Vec3::Y * 0.2, 0.7);
        }
        z += 52.0;
    }
}

fn pit(b: &mut Build, g: &dyn Fn(f32, f32) -> f32, relief: &Relief, road: &[Vec3]) {
    let on = |x: f32, z: f32| Vec3::new(x, relief.at(x, z) - 0.1, z);
    // where stone is loaded
    props::excavator(b, At { c: on(209.0, -84.0), d: v(0.95, -0.2).normalize() }, 9.5);
    props::dumper(b, At { c: on(207.0, -73.0), d: v(0.2, -0.98).normalize() }, true);
    props::dumper(b, At { c: on(196.0, -60.0), d: v(0.45, -0.89) }, false);
    props::excavator(b, At { c: on(222.0, -34.0), d: v(0.9, -0.35).normalize() }, 9.0);
    props::loader(b, At { c: on(180.0, -128.0), d: v(-0.8, -0.6) });
    for (x, z, r, n, size, s) in [(226.0, -88.0, 15.0, 80, 1.7, 1), (236.0, -40.0, 12.0, 54, 1.5, 2), (170.0, -140.0, 10.0, 40, 1.3, 3), (168.0, 60.0, 5.0, 16, 1.1, 4), (243.0, 22.0, 6.0, 20, 1.3, 5)] {
        props::lumps(b, on(x, z) - Vec3::Y * 1.0, r, n, size, s);
    }
    // holes for the next blast
    for (x, z) in [(304.0, -70.0), (300.0, -52.0)] {
        props::drill(b, At { c: on(x, z), d: v(-1.0, 0.1).normalize() });
    }
    // trucks on their way, boulders along the drop
    let t = Track::new(road.iter().map(|p| v(p.x, p.z)).collect());
    for (s, k) in [(0.30, 1.0f32), (0.62, -1.0)] {
        let (p, d) = t.at(t.len() * s);
        let q = p + vec2(-d.y, d.x) * 2.9 * k;
        props::dumper(b, At { c: on(q.x, q.y), d: d * k }, k < 0.0);
    }
    let mut s = 26.0;
    while s < t.len() - 14.0 {
        let (p, d) = t.at(s);
        // the pit is on the right on the way down
        let q = p + vec2(-d.y, d.x) * 7.2;
        let r = hash3(s as i32, 3, 3);
        let turn = Vec2::from_angle(r * 7.0);
        let size = 0.65 + 0.35 * r;
        b.taper(on(q.x, q.y) - Vec3::Y * 0.3, flat(turn) * size, flat(vec2(-turn.y, turn.x)) * size * 0.8, flat(turn) * size * 0.7, flat(vec2(-turn.y, turn.x)) * size * 0.6, 1.35, Mat::Granite, Some(vec2(0.8 + 0.3 * r, 0.0)));
        s += 6.5;
    }
    // the pump on its raft, and the pipe up to the basin
    let raft = Vec3::new(214.0, LEVEL + 0.05, 52.0);
    boxed(b, raft, v(2.6, 0.0), 1.8, 0.35, props::TIMBER);
    b.block(raft + Vec3::Y * 0.35, Vec3::X * 1.1, Vec3::Z * 0.8, 1.3, Mat::Steel, Some(vec2(pack([0.20, 0.34, 0.46]), 0.0)));
    let line = [v(214.0, 52.0), v(190.0, 40.0), v(160.0, 34.0), v(146.0, 33.0), v(131.0, 32.0), v(116.0, 30.0), v(100.0, 28.0), v(84.0, 28.0)];
    for w in line.windows(2) {
        let up = |q: Vec2, d: f32| Vec3::new(q.x, relief.at(q.x, q.y).max(LEVEL) + 0.35 + d, q.y);
        props::beam(b, up(w[0], 0.0), up(w[1], 0.0), 0.14, [0.16, 0.17, 0.19]);
    }
    // frames of timber at both ends of the tunnel, lamps inside
    let len = BORE[0].distance(BORE[1]);
    let u = (BORE[1] - BORE[0]) / len;
    let side = vec2(-u.y, u.x);
    for s in [1.0, len * 0.25, len * 0.5, len * 0.75, len - 1.0] {
        let c = BORE[0] + u * s;
        for k in [-1.0, 1.0] {
            let q = c + side * (WIDE - 0.35) * k;
            boxed(b, Vec3::new(q.x, -0.6, q.y), u * 0.22, 0.22, 6.0, props::TIMBER);
        }
        boxed(b, Vec3::new(c.x, 5.35, c.y), side * WIDE, 0.24, 0.45, props::TIMBER);
        let q = c + side * (WIDE - 0.75);
        b.block(Vec3::new(q.x, 4.9, q.y), Vec3::X * 0.14, Vec3::Z * 0.14, 0.2, Mat::Paint, Some(vec2(pack([0.95, 0.82, 0.55]), 2.0)));
    }
    // a hut with the drill steel by the upper way
    let c = on(20.0, -212.0);
    props::container(b, At { c: Vec3::new(c.x, g(c.x, c.z), c.z), d: v(1.0, 0.0) }, 3, false);
}

/// x, z, half length, half width, angle, height
const VILLAGE: [(f32, f32, f32, f32, f32, f32); 11] = [
    (-122.0, 300.0, 6.0, 4.4, 0.7, 6.8), (-98.0, 292.0, 5.5, 4.0, 0.6, 6.2), (-110.0, 330.0, 6.5, 4.2, 0.9, 7.2), (-78.0, 326.0, 5.4, 4.2, 0.8, 6.4), (-88.0, 358.0, 6.0, 4.6, 1.2, 7.4),
    (-46.0, 352.0, 5.2, 4.0, 1.1, 6.0), (-78.0, 392.0, 6.4, 4.2, 1.5, 6.8), (-44.0, 392.0, 5.6, 4.4, 1.6, 6.6), (-84.0, 428.0, 5.8, 4.2, 1.7, 7.0), (-48.0, 430.0, 5.0, 4.0, 1.5, 6.2), (-206.0, 322.0, 7.0, 4.6, 0.0, 7.0),
];

fn village(b: &mut Build, g: &dyn Fn(f32, f32) -> f32) {
    for (k, h) in VILLAGE.iter().enumerate() {
        let r = |s: i32| hash3(k as i32, s, 29);
        let wall = [[0.80, 0.76, 0.66], [0.70, 0.66, 0.60], [0.62, 0.42, 0.33], [0.84, 0.82, 0.76]][(r(1) * 3.99) as usize];
        let roof = [[0.46, 0.24, 0.17], [0.34, 0.29, 0.27], [0.50, 0.29, 0.20]][(r(2) * 2.99) as usize];
        house(b, &[h.0, h.1, h.2, h.3, h.4, h.5], g, wall, roof, 0.75);
    }
}

// ---- courses ----

/// Five races, then the challenges.
pub const COURSES: &[Course] = &include!("quarry_courses.in");

/// Ways that must be free, and spots that must be solid.
#[cfg(test)]
pub fn probes() -> (Vec<(Vec3, Vec3)>, Vec<Vec3>) {
    let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    let u = (BORE[1] - BORE[0]).normalize();
    let bore = |s: f32| p(BORE[0].x + u.x * s, 2.6, BORE[0].y + u.y * s);
    (
        vec![
            // tunnel, workshop, old hall both ways
            (bore(-8.0), bore(104.0)),
            (p(-8.0, 3.0, 80.0), p(-68.0, 3.0, 80.0)),
            (p(-110.0, 3.0, 4.0), p(-110.0, 3.0, 106.0)),
            (p(-88.0, 3.0, 51.0), p(-132.0, 3.0, 51.0)),
            // through both galleries and the house between them
            (p(26.0, 8.6, -60.0), p(-30.0, 23.6, -60.0)),
            (p(-55.0, 16.9, -60.0), p(-141.0, 35.7, -60.0)),
            // between silos, through the open one, over them
            (p(-137.0, 12.0, -62.5), p(-156.0, 12.0, -62.5)),
            (p(-137.0, 14.0, -37.0), p(-156.0, 14.0, -37.0)),
            (p(-146.0, 33.5, -26.0), p(-146.0, 33.5, -99.0)),
            // the lane between the containers, under the crane
            (p(27.0, 1.8, -2.0), p(27.0, 1.8, 66.0)),
            (p(80.0, 5.0, 128.0), p(16.0, 5.5, 131.5)),
        ],
        vec![p(262.0, -34.0, -30.0), p(100.0, -20.0, -40.0), p(80.0, 9.2, -180.1), p(-84.0, 2.0, 32.0), p(47.2, 3.0, -60.0), p(22.5, 1.4, 6.5)],
    )
}

/// Rock of the pit and the ground around it.
pub const ROCK_FS: &str = r#"
            // granite: grey with a warm tinge, dark seeps, half pipes left by
            // the drill on the fresh faces, iron along the joints
#ifdef FLAT
#define EARTHY 1.0
            rock = vec3(0.0);
#else
#define EARTHY smoothstep(0.50, 0.68, up)
            float bench = fract((wpos.y + 42.0) / 14.0);
            float joint = big.x;
            float slab = nz(vec2(floor(side.x * 0.21 + joint * 3.0) * 0.137, floor(side.y * 0.27 + joint * 2.0) * 0.219)).y;
            rock = mix(vec3(0.40, 0.385, 0.37), vec3(0.67, 0.63, 0.57), 0.38 * slab + 0.62 * mid.x);
            vec4 run = nz(side * vec2(0.043, 0.0085));
            rock = mix(rock, vec3(0.56, 0.45, 0.33), smoothstep(0.56, 0.80, run.z) * 0.50);
            rock = mix(rock, vec3(0.24, 0.235, 0.225), smoothstep(0.56, 0.78, run.w) * 0.42);
            float drill = abs(fract(side.x * 0.62) - 0.5);
            float fresh = smoothstep(0.42, 0.60, big.z) * smoothstep(0.06, 0.14, bench) * (1.0 - smoothstep(0.80, 0.97, bench));
            rock *= 1.0 - 0.26 * (1.0 - smoothstep(0.02, 0.10, drill)) * fresh * clamp(1.5 - d / 130.0, 0.0, 1.0);
            rock *= 0.74 + 0.36 * fine.w + 0.16 * grit.z;
            // where nothing grows on level ground there is earth, not a face
#endif
            rock = mix(rock, mix(vec3(0.36, 0.31, 0.22), vec3(0.52, 0.47, 0.37), fine.x * 0.5 + mid.y * 0.5), EARTHY);
            // lichen on what was dug long ago
            rock = mix(rock, vec3(0.40, 0.41, 0.31), smoothstep(30.0, 90.0, wpos.y) * smoothstep(0.45, 0.7, mid.w) * 0.45);
            turf = mix(vec3(0.21, 0.31, 0.10), vec3(0.47, 0.47, 0.22), clamp(big.x * 0.9 + mid.z * 0.6 - 0.35, 0.0, 1.0));
            turf = mix(mix(vec3(0.16, 0.18, 0.08), vec3(0.28, 0.24, 0.14), mid.w), turf, smoothstep(0.30, 0.70, grass));
            loose = mix(vec3(0.47, 0.44, 0.39), vec3(0.66, 0.61, 0.54), fine.x * 0.45 + mid.y * 0.35 + big.y * 0.2);
            // blown clean and dusty by turns, tracks of wheels, and wet below the pump
            loose *= 1.0 - 0.13 * smoothstep(0.5, 0.75, mid.w);
            loose = mix(loose, loose * vec3(0.52, 0.55, 0.55), smoothstep(-42.2, -42.9, wpos.y + (mid.x - 0.5) * 1.0));
            green = smoothstep(0.58, 0.76, up);
#ifdef AWAY
            float away = smoothstep(704.0, 800.0, max(abs(wpos.x), abs(wpos.z)));
            if (away > 0.0) {
                // woods and meadows of the hills around
                vec4 t = nz(wpos.xz * 0.0027 + big.yz * 0.4);
                vec3 land = mix(vec3(0.15, 0.21, 0.10), vec3(0.38, 0.42, 0.20), smoothstep(0.50, 0.66, t.x));
                land = mix(land, vec3(0.46, 0.45, 0.42), smoothstep(260.0, 520.0, wpos.y + t.y * 180.0));
                turf = mix(turf, land, away);
                rock = mix(rock, land, away);
                flat_ = away * 0.7;
            }
#endif
"#;

/// The yard, from the picture of its ground.
pub const YARD_FS: &str = r#"
#ifndef NO_YARD
        if (Cfg.x > 4.5) {
            vec2 q = wpos.xz / 512.0 + 0.5;
            if (min(q.x, q.y) > 0.002 && max(q.x, q.y) < 0.998 && wpos.y > -4.0 && wpos.y < 9.0) {
                // its edges are frayed
                vec4 m = smoothstep(0.25, 0.75, texture2D(Map, q + (vec2(mid.x, mid.z) - 0.5) * 0.004 + (vec2(fine.x, fine.z) - 0.5) * 0.0016));
                // worn ground: dust, stones, weeds where it is quiet
                vec3 worn = mix(vec3(0.42, 0.38, 0.32), vec3(0.60, 0.55, 0.47), fine.x * 0.4 + mid.x * 0.4 + big.z * 0.2) * (0.86 + 0.26 * grit.y);
                worn = mix(worn, turf * 0.95, smoothstep(0.66, 0.86, mid.z * 0.6 + big.w * 0.45) * 0.55);
                c = mix(c, worn, m.b);
                vec3 lawn = mix(vec3(0.24, 0.31, 0.12), vec3(0.50, 0.46, 0.25), smoothstep(0.35, 0.75, mid.z * 0.7 + big.x * 0.35)) * (0.78 + 0.34 * fine.z);
                c = mix(c, lawn, m.a);
                // concrete in fields of 5 m, stained by oil and dust
                vec2 f = abs(fract(wpos.xz / 5.0) - 0.5);
                vec3 slab2 = mix(vec3(0.44, 0.43, 0.40), vec3(0.62, 0.60, 0.55), 0.4 * big.w + 0.6 * fine.y);
                slab2 = mix(slab2, vec3(0.19, 0.18, 0.17), smoothstep(0.66, 0.84, mid.w) * 0.6);
                slab2 *= 1.0 - 0.45 * smoothstep(0.490, 0.497, max(f.x, f.y)) * close;
                c = mix(c, slab2, m.g);
                // ways rolled hard by trucks, darker where they are kept wet
                vec3 way = mix(vec3(0.33, 0.31, 0.28), vec3(0.49, 0.46, 0.41), mid.x * 0.5 + fine.y * 0.35 + big.y * 0.15) * (0.90 + 0.18 * grit.z);
                c = mix(c, way, m.r);
                bump *= 1.0 - 0.45 * max(m.r, m.g);
            }
        }
#endif
"#;

#[cfg(test)]
mod tests {
    use super::*;

    /// Seconds a sure pilot needs: 17 m/s on straights, 9 m/s2 to speed up,
    /// brake and turn, 9 m/s at most in climbs and dives.
    fn ideal(world: &str, course: &str) -> (f32, f32) {
        let (_, gates, ..) = wing::tests::world(world, course);
        let mut p = vec![active_pad().0];
        p.extend(gates.iter().map(|g| g.c));
        const A: f32 = 9.0;
        let n = p.len();
        let long = |i: usize| p[i].distance(p[i + 1]).max(0.1);
        let mut v = vec![17.0f32; n];
        v[0] = 0.0;
        for i in 1..n - 1 {
            let half = (p[i] - p[i - 1]).angle_between(p[i + 1] - p[i]) * 0.5;
            v[i] = 17.0f32.min((A * long(i - 1).min(long(i)) * 0.5 / half.tan().max(1e-3)).sqrt()).max(4.0);
        }
        for i in 1..n {
            v[i] = v[i].min((v[i - 1] * v[i - 1] + 2.0 * A * long(i - 1)).sqrt());
        }
        for i in (0..n - 1).rev() {
            v[i] = v[i].min((v[i + 1] * v[i + 1] + 2.0 * A * long(i)).sqrt());
        }
        let mut t = 0.0;
        for i in 0..n - 1 {
            let l = long(i);
            let top = 17.0f32.min(((v[i] * v[i] + v[i + 1] * v[i + 1]) * 0.5 + A * l).sqrt());
            let ramps = (2.0 * top * top - v[i] * v[i] - v[i + 1] * v[i + 1]) / (2.0 * A);
            t += ((2.0 * top - v[i] - v[i + 1]) / A + (l - ramps).max(0.0) / top).max((p[i].y - p[i + 1].y).abs() / 9.0);
        }
        (t, (0..n - 1).map(long).sum())
    }

    /// Table to set the targets of the challenges by.
    #[test]
    #[ignore]
    fn challenge_times() {
        let mut all = old_worlds();
        all.extend(world_list().into_iter().filter(|w| w.world == QUARRY));
        for w in &all {
            for c in w.races.iter().chain(&w.challenges) {
                let (t, len) = ideal(&w.world, c);
                println!("T {}/{c}: {t:.1} s, {len:.0} m, target {:?}, {:.2}", w.world, w.challenge_targets.get(c), w.challenge_targets.get(c).map_or(0.0, |x| x / t));
            }
        }
    }
}
