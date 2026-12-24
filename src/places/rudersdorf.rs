//! The former chemical works at Rüdersdorf near Berlin: the kiln hall, the
//! vaulted hall, silos and chimneys, the shaft kilns of the museum next door
//! and the open limestone quarry behind them.
//! The map is turned by 10.5 degrees, so the works stand along its axes.
//! Heights are metres above 36 m; the water of the canal is at -1.5 m.
use super::ruin::*;
use super::*;

pub const HALLS: &[(f32, f32, f32, u8)] = &[
    (-36.0, 7.0, 26.0, 0),
    (-36.0, 8.0, -6.0, 0),
    (-37.0, 8.5, -44.0, 0),
    (-43.0, 8.5, -76.0, 0),
    (-58.0, 8.0, -90.0, 0),
    // in at the north gate of the vaulted hall
    (-73.0, 6.8, -80.0, 0),
    (-74.0, 6.5, -62.0, 4),
    (-74.0, 11.0, -42.0, 0),
    (-74.0, 8.5, -24.0, 0),
    (-74.0, 5.2, -5.0, 0),
    (-68.0, 6.5, 11.0, 0),
    (-44.0, 6.5, 8.5, 0),
    // the kiln hall, along between the stumps of the kilns
    (-17.0, 6.0, 6.0, 4),
    (-5.5, 7.0, -7.0, 0),
    (-4.5, 8.5, -24.0, 0),
    (-4.5, 6.5, -41.5, 4),
    (-3.0, 6.3, -58.0, 0),
    (8.0, 6.0, -69.0, 0),
    (26.0, 11.0, -73.0, 0),
    // through the second floor of the mill
    (46.0, 14.8, -73.5, 4),
    (56.0, 14.8, -73.5, 4),
    (76.0, 14.8, -73.5, 4),
    (85.5, 14.0, -58.0, 0),
    (79.5, 13.0, -36.0, 0),
    (67.0, 11.0, -13.0, 0),
    (61.0, 9.0, 18.0, 0),
    (41.0, 7.2, 45.0, 0),
    // under the silos, between their legs
    (28.5, 6.4, 56.0, 0),
    (7.5, 6.4, 56.0, 0),
    (-16.0, 6.4, 56.0, 0),
    (-33.0, 9.0, 44.0, 0),
    (-37.0, 9.0, 14.0, 5),
];

pub const QUARRY: &[(f32, f32, f32, u8)] = &[
    (-36.0, 9.0, 20.0, 0),
    (-36.0, 17.0, -24.0, 0),
    (-38.0, 24.0, -70.0, 0),
    (-58.0, 24.0, -122.0, 0),
    // low along the canal
    (-105.0, 13.0, -160.0, 0),
    (-165.0, 6.0, -181.0, 0),
    (-228.0, 7.0, -178.0, 0),
    (-286.0, 16.0, -146.0, 0),
    (-318.0, 25.0, -92.0, 0),
    (-308.0, 29.0, -30.0, 0),
    (-262.0, 27.0, 36.0, 0),
    (-200.0, 24.0, 88.0, 0),
    (-130.0, 20.0, 122.0, 0),
    (-62.0, 18.0, 128.0, 0),
    (10.0, 22.0, 130.0, 0),
    (84.0, 28.0, 146.0, 0),
    (152.0, 32.0, 184.0, 0),
    (214.0, 28.0, 236.0, 0),
    // over the edge and down
    (276.0, 10.0, 288.0, 0),
    (336.0, -14.0, 336.0, 0),
    (400.0, -30.0, 394.0, 0),
    (438.0, -34.0, 462.0, 0),
    (426.0, -26.0, 530.0, 0),
    (366.0, -24.0, 572.0, 0),
    (290.0, -28.0, 562.0, 0),
    (226.0, -28.0, 510.0, 0),
    (184.0, -16.0, 444.0, 0),
    (160.0, 8.0, 370.0, 0),
    (126.0, 30.0, 298.0, 0),
    (74.0, 40.0, 232.0, 0),
    (18.0, 38.0, 172.0, 0),
    (-26.0, 26.0, 104.0, 5),
];

const WATER: f32 = -1.54;

/// The kiln hall: 57 m of it are five storeys high, 79 m are one open room.
const KILN: Hall = Hall {
    x: (-17.0, 8.0), z: (-41.5, 37.0), base: 4.7, rows: &[9.6, 14.0, 18.4, 22.4, 26.2], bay: 6.0, open: 0.42, panes: 0.42, gone: (0.0, 0.035),
    cuts: &[(2, 0.5, 12.6, 4.0, 14.0), (0, -9.5, 0.5, 4.0, 14.0), (1, -9.5, 0.5, 4.0, 9.0), (3, -21.0, -11.0, 4.0, 9.0)],
    seed: 1, ..HALL
};
const TOWER: Hall = Hall {
    x: (-17.0, 8.0), z: (-99.0, -41.5), base: 4.7, rows: &[10.0, 15.2, 20.4, 25.6, 30.8, 36.0], floors: &[10.0, 15.2, 20.4, 25.6, 30.8], bay: 5.8, open: 0.36, panes: 0.44, gone: (0.09, 0.03),
    cuts: &[(1, -9.5, 0.5, 4.0, 14.0), (3, -74.0, -64.0, 4.0, 9.5), (0, -9.5, 0.5, 4.0, 9.5), (2, -76.0, -70.0, 25.6, 30.4)],
    // a shaft right through, the stairs, and the room behind the great gate
    shafts: &[(-9.0, 0.0, -90.0, -78.0, 5.0, 40.0), (0.6, 7.6, -98.6, -91.6, 5.0, 31.0), (-9.8, 1.0, -50.0, -41.0, 5.0, 11.0)],
    columns: (8.4, 5.8), seed: 2, ..HALL
};
const VAULT: Hall = Hall {
    x: (-92.7, -55.3), z: (-72.0, -10.0), base: 4.4, rows: &[9.6, 15.0, 20.4, 26.0], bay: 5.2, open: 0.34, panes: 0.40, roof: false,
    cuts: &[(0, -80.0, -68.0, 4.0, 15.0), (1, -80.0, -68.0, 4.0, 9.2), (3, -42.0, -36.0, 4.0, 9.2)],
    seed: 3, ..HALL
};
const FRONT: Hall = Hall {
    x: (-99.8, -51.0), z: (-10.0, 0.0), base: 4.2, rows: &[8.8, 12.6, 16.2], floors: &[8.8, 12.6], bay: 5.0, open: 0.5, panes: 0.3, gone: (0.12, 0.05),
    cuts: &[(0, -79.0, -67.0, 4.0, 8.3), (1, -79.0, -67.0, 4.0, 8.3)], seed: 4, ..HALL
};
/// The mill: a low front, five floors behind it, two silos at its back.
const MILL: Hall = Hall {
    x: (46.0, 76.0), z: (-87.0, -56.5), base: 4.9, rows: &[9.6, 13.7, 17.8, 21.8, 25.6], floors: &[9.6, 13.7, 21.8], bay: 6.0, open: 0.48, panes: 0.30, gone: (0.12, 0.08),
    cuts: &[(2, -78.0, -69.0, 13.7, 21.4), (3, -78.0, -69.0, 13.7, 21.4)],
    shafts: &[(56.0, 65.0, -68.0, -60.0, 5.0, 30.0), (68.4, 75.4, -86.4, -79.4, 5.0, 24.0)], columns: (15.0, 10.1), seed: 5, ..HALL
};

/// The other houses: x, z, ground, rows, floors, share open.
const HOUSES: [Hall; 19] = [
    Hall { x: (47.5, 80.0), z: (-108.3, -87.0), base: 4.9, rows: &[11.6], open: 0.6, panes: 0.2, gone: (0.0, 0.06), columns: (8.0, 7.0), seed: 11, ..HALL },
    // the laboratory in the west with its stair tower
    Hall { x: (-157.0, -131.0), z: (-91.5, -49.3), base: 3.9, rows: &[8.6, 16.4], floors: &[8.6], open: 0.72, panes: 0.10, gone: (0.10, 0.06), columns: (8.7, 7.0), seed: 12, ..HALL },
    Hall { x: (-131.0, -120.0), z: (-88.0, -49.3), base: 3.9, rows: &[8.6, 16.4, 23.8], floors: &[8.6, 16.4], open: 0.62, panes: 0.18, gone: (0.12, 0.05), seed: 13, ..HALL },
    Hall { x: (-128.0, -119.8), z: (-95.4, -88.0), base: 3.9, rows: &[8.6, 13.5, 18.5, 24.0, 30.0], bay: 7.0, open: 0.35, panes: 0.2, gone: (0.0, 0.0), shafts: &[(-127.4, -120.4, -95.2, -88.2, 5.0, 26.0)], seed: 14, ..HALL },
    Hall { x: (-114.6, -102.2), z: (-44.8, 0.0), base: 4.1, rows: &[8.2, 12.6, 16.6], floors: &[8.2, 12.6], bay: 5.6, open: 0.30, panes: 0.30, gone: (0.14, 0.06), seed: 15, ..HALL },
    Hall { x: (-102.2, -95.0), z: (-24.7, -0.3), base: 4.1, rows: &[8.2, 12.6], floors: &[8.2], open: 0.4, seed: 16, ..HALL },
    Hall { x: (-132.0, -102.0), z: (18.0, 50.0), base: 4.0, rows: &[9.4, 15.4], floors: &[9.4], open: 0.45, gone: (0.10, 0.07), columns: (10.0, 8.0), seed: 17, ..HALL },
    Hall { x: (-102.0, -88.2), z: (18.5, 50.0), base: 4.0, rows: &[9.4], open: 0.5, gone: (0.0, 0.16), seed: 18, ..HALL },
    // in the east
    Hall { x: (92.7, 110.4), z: (-40.2, -14.0), base: 5.0, rows: &[9.8, 15.0], floors: &[9.8], open: 0.42, seed: 19, ..HALL },
    Hall { x: (92.7, 105.0), z: (-14.0, -6.0), base: 5.0, rows: &[11.7], open: 0.5, seed: 20, ..HALL },
    Hall { x: (92.3, 111.0), z: (-69.5, -60.3), base: 5.0, rows: &[10.0, 15.2, 20.5], floors: &[10.0, 15.2], bay: 4.6, open: 0.5, gone: (0.2, 0.1), seed: 21, ..HALL },
    Hall { x: (96.0, 106.0), z: (-60.3, -53.2), base: 5.0, rows: &[10.0, 15.6], floors: &[10.0], open: 0.5, seed: 22, ..HALL },
    Hall { x: (112.4, 120.0), z: (-90.0, -75.0), base: 5.1, rows: &[9.4, 13.6, 17.6], floors: &[9.4, 13.6], bay: 5.0, open: 0.6, panes: 0.1, gone: (0.2, 0.2), seed: 23, ..HALL },
    Hall { x: (37.3, 68.2), z: (51.5, 69.4), base: 4.8, rows: &[9.6, 15.0, 20.4], bay: 6.0, open: 0.30, panes: 0.36, cuts: &[(2, 56.0, 66.0, 4.0, 9.2), (3, 56.0, 66.0, 4.0, 9.2)], seed: 24, ..HALL },
    // the one half torn down
    Hall { x: (13.0, 39.0), z: (12.0, 37.5), base: 4.9, rows: &[8.9, 12.6], floors: &[8.9], bay: 5.2, open: 0.85, panes: 0.0, gone: (0.30, 0.42), columns: (6.5, 6.4), seed: 25, ..HALL },
    // low ones along the kiln hall and by the road
    Hall { x: (-23.9, -17.0), z: (-99.5, -44.5), base: 4.6, rows: &[9.0], open: 0.5, seed: 26, ..HALL },
    Hall { x: (-26.0, -17.0), z: (15.5, 38.8), base: 4.4, rows: &[8.8], open: 0.5, seed: 27, ..HALL },
    Hall { x: (-61.8, -50.4), z: (18.0, 54.0), base: 4.1, rows: &[10.0], bay: 5.1, open: 0.35, panes: 0.3, seed: 28, ..HALL },
    Hall { x: (-21.8, -10.4), z: (70.4, 83.0), base: 4.3, rows: &[10.3], open: 0.5, seed: 29, ..HALL },
];

/// Silos: x, z, foot, a hole in the lid and a door at the foot (angle 0..1).
const SILOS: [(f32, f32, f32, f32, f32); 12] = [
    (-7.0, 49.2, 11.0, 0.0, -1.0), (8.0, 49.2, 11.0, 0.0, -1.0), (21.2, 49.4, 11.0, 0.0, -1.0), (-7.0, 63.0, 11.0, 0.0, -1.0), (8.0, 63.2, 11.0, 0.0, -1.0), (21.6, 63.2, 11.0, 0.0, -1.0),
    (54.6, -51.4, 5.0, 0.0, -1.0), (69.0, -51.4, 5.0, 2.6, -1.0),
    // two of these four can be dived into, and left at the foot
    (82.8, -17.2, 5.0, 3.4, 0.5), (82.7, -3.4, 5.0, 0.0, -1.0), (82.8, 13.4, 5.0, 3.4, 0.5), (82.6, 27.4, 5.0, 0.0, -1.0),
];
const SILO_R: f32 = 6.6;
const SILO_TOP: f32 = 30.1;

/// The museum's kilns: x, z, top.
const KILNS: [(f32, f32, f32); 18] = [
    (-14.0, 153.0, 23.4), (-26.0, 156.0, 39.0), (-37.7, 161.0, 27.7), (-49.0, 165.0, 27.7), (-60.2, 169.0, 27.7), (-71.6, 173.0, 27.7), (-83.0, 177.0, 27.7), (-94.0, 181.0, 27.7), (-104.5, 185.0, 27.6), (-115.0, 188.0, 27.6), (-125.4, 192.0, 27.5), (-139.5, 197.5, 27.5),
    (-9.5, 168.0, 27.5), (-20.0, 172.0, 27.5), (-32.0, 176.0, 27.5), (-43.5, 180.0, 27.0), (-54.0, 184.0, 26.9), (-66.0, 188.0, 26.9),
];

struct Works {
    paint: Paint,
}

impl Shape for Works {
    fn solid(&self, r: &Relief, p: Vec3) -> f32 {
        // benches blasted out of the limestone
        let n = noise3(p * vec3(0.11, 0.05, 0.11)) * 1.5 + noise3(p * vec3(0.31, 0.22, 0.31) + 5.0) * 0.8;
        displaced(r, p, n - 0.3)
    }

    fn detailed(&self, lo: Vec2, hi: Vec2) -> bool {
        // only the edge the course dives over
        let c = vec2(300.0, 320.0);
        c.distance(c.clamp(lo, hi)) < 300.0 && lo.x > 30.0 && lo.y > 60.0
    }

    fn paint(&self, r: &Relief, x: f32, z: f32) -> [f32; 2] {
        if x.abs().max(z.abs()) > self.paint.half {
            let wood = noise2(x * 0.0016, z * 0.0016, 3.0);
            // the quarry goes on to the east
            return if r.at(x, z) < -6.0 { [0.0, 1.0] } else { [0.45 + 0.5 * smooth(0.0, 0.3, wood), 0.0] };
        }
        self.paint.at(x, z)
    }

    fn green(&self, x: f32, z: f32) -> f32 {
        let [grass, gravel] = self.paint.at(x, z);
        smooth(0.42, 0.8, grass) * (1.0 - smooth(0.25, 0.55, gravel))
    }
}

/// Footprints that need level ground: x, z, height.
fn footprints() -> Vec<((f32, f32), (f32, f32), f32)> {
    let mut f: Vec<_> = [KILN, TOWER, VAULT, FRONT, MILL].iter().chain(&HOUSES).map(|h| (h.x, h.z, h.base)).collect();
    f.push(((-17.0, 29.0), (41.5, 70.5), 4.6));
    f.push(((75.0, 90.5), (-25.0, 35.0), 4.9));
    f.push(((46.0, 77.0), (-60.0, -37.0), 4.9));
    f
}

const PAD: (Vec2, Vec2) = (vec2(-36.0, 66.0), vec2(0.0, -1.0));

/// The ground, even under the buildings and round the pad.
fn relief() -> Relief {
    let (mut relief, feet, pad) = (Relief::load(RUDERSDORF), footprints(), PAD);
    for (k, h) in relief.h.iter_mut().enumerate() {
        let q = vec2(relief.x0 + (k % relief.w) as f32 * relief.cell, relief.z0 + (k / relief.w) as f32 * relief.cell);
        for (x, z, y) in &feet {
            let d = q.distance(vec2(q.x.clamp(x.0, x.1), q.y.clamp(z.0, z.1)));
            // reaches as far as the coarser grid that is drawn
            *h = mix(*h, *y, smooth(11.0, 5.7, d));
        }
        let (s, side) = (pad.0.y - q.y, (q.x - pad.0.x).abs());
        *h = mix(*h, 4.1, smooth(11.0, 6.0, side) * smooth(-14.0, -8.0, s) * smooth(60.0, 40.0, s));
    }
    relief
}

pub fn plan() -> Plan {
    let (relief, feet) = (relief(), footprints());
    let bare = Relief::load("RudersdorfWorks_bare");
    let j = read_json(RUDERSDORF);
    let half = 864.0;
    let pad = PAD;
    let houses: Vec<Vec<f32>> = list(&j["houses"]).iter().map(floats).filter(|h| h.len() == 7).collect();
    let line = |v: &serde_json::Value| {
        let r = floats(v);
        (r.first().copied().unwrap_or(0.0), r.get(1..).unwrap_or(&[]).chunks_exact(2).map(|c| vec2(c[0], c[1])).collect::<Vec<Vec2>>())
    };
    let roads: Vec<(f32, Vec<Vec2>)> = list(&j["roads"]).iter().map(line).filter(|r| r.1.len() > 1).collect();
    let rails: Vec<(f32, Vec<Vec2>)> = list(&j["rails"]).iter().map(line).filter(|r| r.1.len() > 1).collect();
    let trees_at: Vec<Vec3> = floats(&j["trees"]).chunks_exact(3).map(|t| Vec3::new(t[0], t[2], t[1])).collect();

    // ---- ground cover: bare or green as in the aerial photograph ----
    let mut paint = Paint::new(half, |x, z| {
        let (h, b) = (relief.at(x, z), bare.at(x, z));
        let edge = 0.5 + 0.5 * noise2(x * 0.05, z * 0.05, 2.0);
        // concrete slabs around the halls, limestone in the quarry and on its heaps
        let works = smooth(200.0, 175.0, (x + 10.0).abs()) * smooth(126.0, 112.0, z.abs());
        let white = b * (1.0 - works) * (if h < 0.0 { 1.0 } else { smooth(-60.0, 60.0, x) * smooth(-420.0, -330.0, z) });
        // no turf under a roof
        let inside = feet.iter().any(|(u, w, _)| x > u.0 - 1.0 && x < u.1 + 1.0 && z > w.0 - 1.0 && z < w.1 + 1.0);
        [if inside { 0.38 } else { (0.62 + 0.38 * edge) * (1.0 - white) }, (b * 1.15).min(1.0)]
    });
    for t in &trees_at {
        let q = vec2(t.x, t.z);
        paint.line(&[q, q + 0.1], 7.0, |d, c| c[0] = c[0].min((95.0 + 130.0 * smooth(3.0, 7.0, d)) as u8));
    }
    for (w, r) in &roads {
        paint.road(r, *w);
    }
    for (_, r) in &rails {
        paint.line(r, 3.0, |d, c| *c = [c[0].max(100), (235.0 * smooth(3.2, 1.8, d)) as u8]);
    }

    let mut b = Build::default();
    let ground = |x: f32, z: f32| relief.at(x, z);
    works(&mut b, ground);
    museum(&mut b, ground);
    for (w, r) in &roads {
        let c = if *w >= 5.0 { [0.34, 0.34, 0.35] } else { [0.52, 0.50, 0.46] };
        b.ribbon(r, *w, 5.0, |x, z| ground(x, z) + 0.15, Mat::Paint, |_, _| vec2(pack(c), 0.0));
    }
    let steel = vec2(pack([0.33, 0.27, 0.24]), 0.4);
    for (bridge, r) in &rails {
        let t = Track::new(r.clone());
        let ends = [r[0], r[r.len() - 1]].map(|p| ground(p.x, p.y).max(3.6));
        let deck = |x: f32, z: f32| mix(ends[0], ends[1], along(r, vec2(x, z)).1 / t.len()) + 0.25;
        if *bridge > 0.5 {
            let n = (t.len() / 8.0).ceil().max(1.0);
            for k in 0..n as usize {
                let (p, d) = t.at((k as f32 + 0.5) * t.len() / n);
                let (u, w) = (Vec3::new(d.x, 0.0, d.y) * (t.len() / n * 0.5 + 0.05), Vec3::new(-d.y, 0.0, d.x));
                let o = Vec3::new(p.x, deck(p.x, p.y), p.y);
                b.block(o - Vec3::Y * 0.9, u, w * 2.3, 0.85, Mat::Concrete, None);
                for e in [-2.2, 2.2] {
                    b.block(o + w * e - Vec3::Y * 0.1, u, w * 0.12, 1.2, Mat::Paint, Some(steel));
                }
            }
        }
        for side in [-0.72f32, 0.72] {
            let off: Vec<Vec2> = (0..=(t.len() / 4.0) as usize)
                .map(|k| {
                    let (p, d) = t.at(k as f32 * 4.0);
                    p + vec2(-d.y, d.x) * side
                })
                .collect();
            if off.len() > 1 {
                b.ribbon(&off, 0.16, 4.0, |x, z| if *bridge > 0.5 { deck(x, z) + 0.05 } else { ground(x, z) + 0.28 }, Mat::Paint, |_, _| steel);
            }
        }
    }
    for (k, h) in houses.iter().enumerate() {
        let r = |s: i32| hash3(k as i32, s, 13);
        let wall = [[0.82, 0.78, 0.70], [0.74, 0.70, 0.64], [0.66, 0.44, 0.34], [0.86, 0.84, 0.80], [0.62, 0.62, 0.61]][(r(1) * 4.99) as usize];
        if h[6] > 0.5 || h[2].min(h[3]) > 9.0 {
            // flat roofs: works and stores
            let (u, w) = (Vec2::from_angle(h[4]) * h[2], vec2(-h[4].sin(), h[4].cos()) * h[3]);
            let g = [u + w, u - w, -u + w, -u - w].map(|d| ground(h[0] + d.x, h[1] + d.y));
            let (lo, hi) = (g.iter().copied().fold(f32::MAX, f32::min), g.iter().copied().fold(f32::MIN, f32::max));
            let (u, w) = (Vec3::new(u.x, 0.0, u.y), Vec3::new(w.x, 0.0, w.y));
            let c = Vec3::new(h[0], lo - 0.6, h[1]);
            let tall = hi + h[5].max(2.6) - lo + 0.2;
            b.block(c, u, w, tall, Mat::Paint, Some(vec2(pack(wall), 0.0)));
            b.block(c + Vec3::Y * tall, u * (1.0 + 0.25 / u.length()), w * (1.0 + 0.25 / w.length()), 0.35, Mat::Paint, Some(vec2(pack([0.42, 0.42, 0.43]), 0.0)));
        } else {
            let roof = [[0.50, 0.27, 0.20], [0.42, 0.24, 0.19], [0.32, 0.31, 0.32], [0.55, 0.33, 0.24]][(r(2) * 3.99) as usize];
            house(&mut b, &h[..6], ground, wall, roof, 0.85);
        }
    }

    // ---- trees where the survey found them ----
    let mut near: Vec<(f32, (Vec3, f32, Species))> = Vec::new();
    for (k, t) in trees_at.iter().enumerate() {
        let r = hash3(k as i32, 1, 5);
        let sp = if r < 0.10 { Species::Pine } else { Species::Broadleaf };
        let q = vec2(t.x, t.z);
        let h = t.y.clamp(3.5, 24.0);
        // crowns close in the woods
        let rad = (h / sp.height_k() * 1.12).min(6.2);
        let p = Vec3::new(q.x, ground(q.x, q.y) - 0.2, q.y);
        if !off_course(HALLS, pad, p, rad, h) || !off_course(QUARRY, pad, p, rad, h) || q.abs().max_element() > half - 8.0 {
            continue;
        }
        let near_wall = feet.iter().any(|(x, z, _)| q.distance(vec2(q.x.clamp(x.0, x.1), q.y.clamp(z.0, z.1))) < rad * 0.6 + 0.5);
        let on = |l: &[(f32, Vec<Vec2>)], w: f32| l.iter().any(|l| along(&l.1, q).0 < l.0 * w + 0.6);
        if near_wall || KILNS.iter().any(|c| q.distance(vec2(c.0, c.1)) < 11.0) || houses.iter().any(|h| q.distance(vec2(h[0], h[1])) < h[2].max(h[3]) + rad * 0.3) || on(&roads, 0.5) || on(&rails, 0.0) {
            continue;
        }
        near.push((q.distance(vec2(-20.0, 0.0)), (p, rad, sp)));
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let woods = near.split_off(near.len().min(1000)).into_iter().map(|(_, (p, r, sp))| (p, r, r * sp.height_k(), sp)).collect();

    let water = list(&j["water"])
        .iter()
        .map(floats)
        .filter(|r| r.len() == 4)
        .map(|r| (Vec3::new((r[0] + r[1]) * 0.5, WATER - 0.5, (r[2] + r[3]) * 0.5), Vec3::new(r[1] - r[0], 1.0, r[3] - r[2]), Color::new(0.11, 0.27, 0.25, 1.0)))
        .collect();
    Plan {
        relief,
        far: Relief::load("RudersdorfWorks_far"),
        half,
        shape: Box::new(Works { paint }),
        voxel: 1.6,
        steep: 1.5,
        build: b,
        caves: Vec::new(),
        trees: near.into_iter().map(|t| t.1).collect(),
        woods,
        sights: vec![(Vec3::new(-20.0, 15.0, -15.0), 175.0), (Vec3::new(-70.0, 15.0, 178.0), 95.0)],
        water,
        stream: Vec::new(),
        stream_w: 0.0,
        map: Vec::new(),
        roofs: None,
        pad,
    }
}

fn works(b: &mut Build, ground: impl Fn(f32, f32) -> f32) {
    for h in [KILN, TOWER, VAULT, FRONT, MILL].iter().chain(&HOUSES) {
        h.build(b);
    }
    let rust = |c: [f32; 3]| Some(vec2(pack(c), 0.1));
    // roof lights along the tower of the kiln hall
    long_light(b, (-7.3, -1.7), (-90.5, -78.0), 36.1, 38.4, true);
    long_light(b, (-7.3, -1.7), (-77.0, -49.8), 36.1, 38.4, false);
    stairwell(b, vec2(4.1, -95.1), &[4.8, 10.0, 15.2, 20.4, 25.6, 30.8]);
    stairwell(b, vec2(71.9, -82.9), &[5.0, 9.6, 13.7, 21.8]);
    stairwell(b, vec2(-123.9, -91.7), &[4.0, 8.6, 13.5, 18.5, 24.0]);
    // the stumps two rotary kilns lay on, and the trusses above
    for k in 0..5 {
        let z = 26.0 - k as f32 * 16.5;
        for x in [-11.8, 3.2] {
            let from = b.v.len();
            b.taper(Vec3::new(x, 4.6, z), Vec3::X * 2.3, Vec3::Z * 1.5, Vec3::X * 1.9, Vec3::Z * 1.1, 5.2 - 0.5 * k as f32, Mat::Concrete, None);
            dim(b, from, 0.62);
        }
    }
    for k in 1..13 {
        let z = -41.5 + k as f32 * 78.5 / 13.0;
        b.block(Vec3::new(-4.5, 24.3, z), Vec3::X * 12.2, Vec3::Z * 0.16, 0.5, Mat::Concrete, None);
    }
    vault(b);

    // ---- the six silos on their table ----
    let (x, z) = ((-17.0, 29.0), (41.5, 70.5));
    let light = |p: Vec3, first: bool| if first { 1.0 } else { 0.44 + 0.3 * smooth(9.0, 0.0, (p.x - x.0).min(x.1 - p.x).min(p.z - z.0).min(z.1 - p.z)) };
    let table = |s: f32, t: f32, d: f32| Vec3::new(x.0 + t, 11.0 - d, z.0 + s);
    let (s, t) = (vec![0.0, 4.0, 8.0, 11.6, 17.4, 21.0, 25.0, 29.0], vec![0.0, 4.0, 8.0, 12.0, 14.6, 20.4, 25.0, 29.0, 33.0, 38.0, 42.0, 46.0]);
    // the well between the silos goes down through the table
    plate(b, &table, &s, &t, 0.6, &|i, j| if i == 3 && j == 4 { HOLE } else { CONCRETE }, &light);
    plate(b, &|s, t, d| Vec3::new(x.0 + t, 4.75 - d, z.0 + s), &s, &t, 0.7, &|_, _| CONCRETE, &|p, _| light(p, false));
    for px in [-16.4, -10.6, -3.4, 4.0, 11.6, 17.6, 25.2, 28.4] {
        for pz in [42.2, 47.6, 52.0, 60.4, 65.0, 69.8] {
            let from = b.v.len();
            b.block(Vec3::new(px, 4.6, pz), Vec3::X * 0.4, Vec3::Z * 0.4, 6.0, Mat::Concrete, None);
            dim(b, from, 0.62);
        }
    }
    for (k, &(x, z, y, hole, door)) in SILOS.iter().enumerate() {
        silo(b, Vec3::new(x, y - 0.3, z), SILO_TOP - y + 0.3, hole, door, k as i32);
    }
    // the gallery on top runs round three sides, a tower at its end
    for (x, z, open) in [((-10.6, 24.4), (45.6, 52.4), 0.55), ((-10.6, 1.0), (59.6, 66.6), 0.6), ((17.4, 24.4), (52.4, 66.6), 0.6)] {
        Hall { x, z, base: SILO_TOP - 0.05, rows: &[34.0], bay: 3.5, open, panes: 0.2, gone: (0.0, 0.05), seed: 31 + x.0 as i32 + z.0 as i32, ..HALL }.build(b);
    }
    Hall { x: (-16.6, -10.6), z: (45.6, 66.6), base: 11.0, rows: &[15.8, 20.6, 25.4, SILO_TOP, 35.4], floors: &[15.8, 20.6, 25.4, SILO_TOP], bay: 5.2, open: 0.5, panes: 0.2, gone: (0.25, 0.0), shafts: &[(-16.0, -11.2, 53.0, 59.0, 10.0, 31.0)], seed: 36, ..HALL }.build(b);
    // steps wind up the corner silo
    let c = Vec3::new(21.6, 0.0, 63.2);
    let n = 46;
    for k in 0..n {
        let a = k as f32 * 0.105 - 0.9;
        let (d, y) = (Vec3::new(a.cos(), 0.0, a.sin()), 11.0 + (k + 1) as f32 * (SILO_TOP - 11.0) / n as f32);
        b.block(c + d * (SILO_R + 0.62) + Vec3::Y * (y - 0.3), d * 0.7, Vec3::new(-d.z, 0.0, d.x) * 0.44, 0.3, Mat::Concrete, None);
    }
    // the belt from the hall up to the gallery
    for k in 0..4 {
        let (z, y) = (37.2 + k as f32 * 2.2, 27.4 + k as f32 * 1.1);
        b.block(Vec3::new(-5.2, y, z + 1.0), Vec3::X * 1.1, Vec3::Z * 1.15, 1.7, Mat::Concrete, None);
    }
    // bridges between the row of four, and the shed at the feet of the pair
    for z in [-10.3, 5.0, 20.4] {
        b.block(Vec3::new(82.7, 28.6, z), Vec3::X * 1.2, Vec3::Z * 2.4, 1.3, Mat::Concrete, None);
    }
    Hall { x: (50.4, 73.6), z: (-45.6, -38.9), base: 4.9, rows: &[8.8, 12.6], floors: &[8.8], bay: 4.6, open: 0.5, seed: 37, ..HALL }.build(b);

    // ---- chimneys ----
    for (x, z) in [(-10.9, -104.8), (32.1, -104.8)] {
        let c = Vec3::new(x, ground(x, z) - 0.6, z);
        b.block(c, Vec3::X * 4.2, Vec3::Z * 4.2, 2.6, Mat::Concrete, None);
        let r: Vec<(f32, f32)> = (0..=11).map(|k| (k as f32 * 6.0, 3.75 - 0.105 * k as f32)).collect();
        tube(b, c, &r, 0.5, 20, &|_, _| CONCRETE);
        // the head with its walk around, and the thin end
        tube(b, c + Vec3::Y * 65.8, &[(0.0, 2.62), (1.2, 3.5), (1.9, 3.5), (1.95, 2.7), (5.4, 2.55), (5.45, 1.05), (10.6, 0.9)], 0.45, 20, &|_, _| CONCRETE);
    }
    // the broken one of brick is hollow, with the flue gate at its foot
    let c = Vec3::new(52.5, ground(52.5, -23.4) - 0.6, -23.4);
    let r: Vec<(f32, f32)> = [0.0, 1.4, 3.4, 5.8, 9.0, 14.0, 19.0, 24.0, 29.0, 34.0, 37.5, 39.4, 40.8].iter().map(|&h| (h, 3.35 - 0.022 * h)).collect();
    tube(b, c, &r, 0.42, 24, &|a, h| {
        let k = hash3((a * 24.0) as i32, 3, 8);
        // a quarter of its width is open below, towards the south
        if (h > 1.4 && h < 5.8 && (a - 0.75).abs() < 0.13) || h > 40.0 && k < 0.62 || h > 38.0 && k < 0.22 { HOLE } else { BRICK }
    });
    b.block(c + Vec3::Y * 0.2, Vec3::X * 2.7, Vec3::Z * 2.7, 0.55, Mat::Concrete, None);

    // ---- two newer tanks, the belt over the railway, the canal bridge ----
    for x in [102.4, 120.8] {
        let c = Vec3::new(x, 3.2, -122.0);
        let white = vec2(pack([0.80, 0.82, 0.83]), 0.25);
        b.round(c, &[(0.0, 5.9), (11.0, 5.9), (13.8, 0.9), (14.0, 0.8)], 24, Mat::Paint, white);
    }
    b.block(Vec3::new(111.6, 13.4, -122.0), Vec3::X * 4.0, Vec3::Z * 0.8, 0.9, Mat::Paint, rust([0.62, 0.62, 0.60]));
    let (p, q) = (Vec3::new(-33.6, 5.4, 87.0), Vec3::new(-3.6, 9.0, 139.6));
    let d = q - p;
    let w = Vec3::new(-d.z, 0.0, d.x).normalize() * 1.05;
    for k in 0..12 {
        let c = p + d * ((k as f32 + 0.5) / 12.0);
        let u = d / 24.0;
        b.block(c - Vec3::Y * 0.3, u, w, 0.3, Mat::Concrete, None);
        b.block(c + Vec3::Y * 1.75, u, w * 1.1, 0.12, Mat::Paint, rust([0.40, 0.28, 0.22]));
        for e in [-1.0, 1.0] {
            b.block(c + w * e, u * 0.06, w * 0.05, 1.8, Mat::Paint, rust([0.36, 0.26, 0.21]));
            b.block(c + w * e, u, w * 0.03, 0.75, Mat::Paint, rust([0.40, 0.28, 0.22]));
        }
        if k % 3 == 1 {
            let g = ground(c.x, c.z) - 0.8;
            b.block(Vec3::new(c.x, g, c.z), Vec3::X * 0.3, Vec3::Z * 0.3, c.y - 0.2 - g, Mat::Concrete, None);
        }
    }
    let (z0, z1) = (-184.0, -142.0);
    let (y0, y1) = (ground(-30.0, z0), ground(-29.0, z1));
    let road = |s: f32, t: f32, d: f32| Vec3::new(-33.0 + t, mix(y0, y1, s / (z1 - z0)).max(3.2) + 0.35 - d, z0 + s);
    plate(b, &road, &lines(0.0, z1 - z0, 6.0), &[0.0, 7.4], 0.8, &|_, _| CONCRETE, &|_, first| if first { 1.0 } else { 0.5 });
    for x in [-33.1, -25.5] {
        for k in 0..7 {
            let p = road((k as f32 + 0.5) * (z1 - z0) / 7.0, 0.0, 0.0);
            b.block(Vec3::new(x, p.y - 0.8, p.z), Vec3::X * 0.18, Vec3::Z * (z1 - z0) * 0.0715, 1.8, Mat::Concrete, None);
        }
    }

    for (k, (x, z, r)) in [(26.0, -32.0, 6.0), (20.0, -48.0, 5.0), (33.0, 4.0, 4.0), (118.0, -66.0, 6.0), (40.0, 80.0, 5.0), (-30.0, -84.0, 3.5), (-0.5, -20.0, 2.0), (-85.0, -50.0, 2.6)].into_iter().enumerate() {
        rubble(b, Vec3::new(x, ground(x, z) + 0.2, z), r, 26, k as i32);
    }
    // a few lamps, for those who fly at night
    for (x, y, z) in LAMPS {
        b.block(Vec3::new(x, y, z), Vec3::X * 0.22, Vec3::Z * 0.22, 0.3, Mat::Paint, Some(vec2(pack([0.95, 0.88, 0.72]), 2.0)));
    }
}

const LAMPS: [(f32, f32, f32); 26] = [
    (-81.0, 13.6, -72.5), (-67.0, 13.6, -72.5), (-88.0, 12.0, -55.0), (-60.0, 12.0, -55.0), (-88.0, 12.0, -30.0), (-60.0, 12.0, -30.0), (-80.0, 7.9, -9.0), (-68.0, 7.9, -9.0),
    (-17.6, 12.0, 0.3), (-17.6, 12.0, 12.9), (-11.8, 9.3, 9.5), (3.2, 8.8, -7.0), (-11.8, 8.3, -23.5), (3.2, 8.3, -23.5), (-10.0, 12.0, -41.0), (1.0, 12.0, -41.0), (8.4, 9.8, -63.6), (8.4, 9.8, -74.4),
    (45.6, 19.0, -68.5), (45.6, 19.0, -78.5), (75.0, 20.0, -68.6), (-10.6, 10.0, 52.6), (4.0, 10.0, 59.8), (17.6, 10.0, 52.6), (28.9, 10.0, 60.4), (28.9, 10.0, 52.0),
];

/// A raised strip of roof with panes along its sides, or only its curb.
fn long_light(b: &mut Build, x: (f32, f32), z: (f32, f32), y: f32, top: f32, open: bool) {
    let h = Hall { x, z, base: y, rows: &[], bay: 5.0, ..HALL };
    let light = |p: Vec3, first: bool| if first { 1.0 } else { h.light(p) };
    let (l, w) = (lines(0.0, z.1 - z.0, 4.6), x.1 - x.0);
    let t = [0.0, 0.5, top - y];
    let side = |i: usize, j: usize| if j == 0 || i == 99 { CONCRETE } else if open { HOLE } else { PANES };
    plate(b, &|s, t, d| Vec3::new(x.0 + d, y + t, z.0 + s), &l, &t, 0.2, &side, &light);
    plate(b, &|s, t, d| Vec3::new(x.1 - d, y + t, z.1 - s), &l, &t, 0.2, &side, &light);
    plate(b, &|s, t, d| Vec3::new(x.1 - s, y + t, z.0 + d), &[0.0, w], &t, 0.2, &side, &light);
    plate(b, &|s, t, d| Vec3::new(x.0 + s, y + t, z.1 - d), &[0.0, w], &t, 0.2, &side, &light);
    if !open {
        plate(b, &|s, t, d| Vec3::new(x.0 - 0.3 + t, top + 0.15 - d, z.0 - 0.3 + s), &lines(0.0, z.1 - z.0 + 0.6, 4.6), &[0.0, w * 0.5 + 0.3, w + 0.6], 0.2, &|_, _| CONCRETE, &light);
    }
}

/// The vaulted hall: a shell of 29 m between two flat aisles, with cross
/// strips of roof lights; two of them have lost their glass.
fn vault(b: &mut Build) {
    let (x, z, foot) = ((-88.5f32, -59.5f32), (-72.0f32, -10.0f32), 26.0);
    let (half, rise) = ((x.1 - x.0) * 0.5, 7.7);
    let r = (half * half + rise * rise) / (2.0 * rise);
    let mid = vec2((x.0 + x.1) * 0.5, foot + rise - r);
    let a = (half / r).asin();
    // along the hall: the strips are 3.6 m wide
    let mut s = vec![z.0];
    for k in 0..6 {
        let c = -65.8 + k as f32 * 9.0;
        s.extend([c - 1.8, c + 1.8]);
    }
    s.extend([-14.0, z.1]);
    let t = lines(-a * r, a * r, 2.8);
    let n = t.len() - 1;
    let shell = |s: f32, t: f32, d: f32| Vec3::new(mid.x + (t / r).sin() * (r - d), mid.y + (t / r).cos() * (r - d), s);
    let strip = |i: usize, j: usize| i % 2 == 1 && i < 13 && j >= n / 2 - 3 && j < n / 2 + 3;
    let light = |p: Vec3, first: bool| if first { 1.0 } else { 0.52 + 0.16 * smooth(foot, foot + rise, p.y) };
    plate(b, &shell, &s, &t, 0.35, &|i, j| if strip(i, j) { HOLE } else { CONCRETE }, &light);
    for k in 0..6 {
        let (z0, z1) = (s[1 + 2 * k], s[2 + 2 * k]);
        let (x0, x1) = (shell(0.0, t[n / 2 - 3], 0.0).x, shell(0.0, t[n / 2 + 3], 0.0).x);
        let low = shell(0.0, t[n / 2 - 3], 0.0).y - 0.4;
        // glass stands on both long sides, following the shell
        if k == 1 || k == 4 {
            continue;
        }
        for (at, turn) in [(z0, false), (z1, true)] {
            let m = |s: f32, u: f32, d: f32| {
                let px = if turn { x0 + s } else { x1 - s };
                let y = mid.y + (r * r - (px - mid.x).powi(2)).max(0.0).sqrt();
                Vec3::new(px, mix(y - 0.3, 35.1, u - 30.0), if turn { at - d } else { at + d })
            };
            plate(b, &m, &lines(0.0, x1 - x0, 2.9), &[30.0, 31.0], 0.15, &|_, _| PANES, &light);
        }
        for (px, turn) in [(x0, true), (x1, false)] {
            b.block(Vec3::new(px + if turn { 0.1 } else { -0.1 }, low, (z0 + z1) * 0.5), Vec3::X * 0.1, Vec3::Z * 1.8, 35.1 - low, Mat::Concrete, None);
        }
        plate(b, &|s, t, d| Vec3::new(x0 - 0.3 + t, 35.3 - d, z0 - 0.3 + s), &[0.0, z1 - z0 + 0.6], &lines(0.0, x1 - x0 + 0.6, 4.0), 0.2, &|_, _| CONCRETE, &light);
    }
    // gables over the end walls
    for (at, south) in [(z.0, false), (z.1, true)] {
        let m = |s: f32, u: f32, d: f32| {
            let px = if south { x.0 + s } else { x.1 - s };
            let y = mid.y + (r * r - (px - mid.x).powi(2)).max(0.0).sqrt() - 0.05;
            Vec3::new(px, mix(foot, y, u - 30.0), if south { at - d } else { at + d })
        };
        plate(b, &m, &lines(0.0, x.1 - x.0, 2.42), &[30.0, 31.0], 0.36, &|_, _| CONCRETE, &light);
    }
    // aisles: flat roofs, the wall of the nave above, columns and a gallery
    for (x0, x1, wall) in [(-93.1, -88.2, -88.5), (-59.8, -54.9, -59.5)] {
        plate(b, &|s, t, d| Vec3::new(x0 + t, 26.1 - d, z.0 + s), &lines(0.0, 62.0, 5.2), &[0.0, x1 - x0], 0.35, &|_, _| CONCRETE, &light);
        plate(b, &|s, t, d| Vec3::new(x0 + 0.5 + t, 15.0 - d, z.0 + 0.4 + s), &lines(0.0, 61.2, 5.1), &[0.0, x1 - x0 - 0.8], 0.3, &|i, _| if i == 4 || i == 9 { HOLE } else { CONCRETE }, &|p, _| VAULT.light(p));
        let from = b.v.len();
        for k in 1..12 {
            b.block(Vec3::new(wall, 4.3, z.0 + k as f32 * 62.0 / 12.0), Vec3::X * 0.35, Vec3::Z * 0.3, 21.6, Mat::Concrete, None);
        }
        // the rail of the crane
        b.block(Vec3::new(wall, 21.0, -41.0), Vec3::X * 0.3, Vec3::Z * 30.6, 0.7, Mat::Concrete, None);
        dim(b, from, 0.58);
    }
    let from = b.v.len();
    for k in 1..7 {
        b.block(Vec3::new(mid.x, 25.6, z.0 + k as f32 * 62.0 / 7.0), Vec3::X * 14.3, Vec3::Z * 0.10, 0.28, Mat::Paint, Some(vec2(pack([0.16, 0.14, 0.13]), 0.1)));
    }
    dim(b, from, 0.62);
}

/// `door` is the angle (0..1) the door looks to, below 0 for none.
fn silo(b: &mut Build, c: Vec3, h: f32, hole: f32, door: f32, seed: i32) {
    let rings: Vec<(f32, f32)> = [0.0, 0.9, 4.0, 6.6].into_iter().chain((1..=4).map(|k| mix(6.6, h - 0.35, k as f32 / 4.0))).map(|h| (h, SILO_R)).collect();
    tube(b, c, &rings, 0.35, 28, &|a, y| if door >= 0.0 && (a - door).abs() < 0.075 && y > 0.9 && y < 6.6 { HOLE } else { CONCRETE });
    lid(b, c + Vec3::Y * h, (if hole > 0.0 { hole } else { 0.05 }, SILO_R + 0.15), 0.35, 28);
    lid(b, c + Vec3::Y * 0.55, (0.05, SILO_R - 0.1), 0.5, 28);
    // a small house on some of them
    if seed == 6 || seed == 9 {
        b.block(c + Vec3::Y * h, Vec3::X * 2.0, Vec3::Z * 1.6, 2.6, Mat::Concrete, None);
    }
}

/// The battery of shaft kilns from 1871 on, today a museum.
fn museum(b: &mut Build, ground: impl Fn(f32, f32) -> f32) {
    let u = vec2(-0.943, 0.333);
    let w = vec2(-u.y, u.x);
    let (du, dw) = (Vec3::new(u.x, 0.0, u.y), Vec3::new(w.x, 0.0, w.y));
    let slate = Some(vec2(pack([0.33, 0.35, 0.37]), 0.05));
    let at = |s: f32, d: f32, y: f32| {
        let p = vec2(-12.0, 160.5) + u * s + w * d;
        Vec3::new(p.x, y, p.y)
    };
    // two long sheds with brick arches, a raised way between them
    for (s, len, d, wide) in [(67.0f32, 72.0f32, 7.4f32, 7.6f32), (29.0, 33.0, -9.6, 7.6)] {
        let n = (len / 6.0) as i32;
        for k in 0..n {
            let c = s - len + (k as f32 + 0.5) * 2.0 * len / n as f32;
            b.block(at(c, d, 2.6), du * (len / n as f32 + 0.02), dw * wide, 7.2, Mat::Brick, None);
        }
        let ridge = if d > 0.0 { -wide } else { wide };
        let c = at(s, d, 9.8);
        let (a, e, f) = (du * (len + 0.4), dw * -ridge * 1.05, Vec3::Y * 2.3);
        let q = [c - a + e, c + a + e, c + a - e + f, c - a - e + f];
        let q = if (q[1] - q[0]).cross(q[3] - q[0]).y > 0.0 { q } else { [q[1], q[0], q[3], q[2]] };
        b.flat(q, Mat::Roof, slate.unwrap_or_default());
        b.flat([q[1], q[0], q[3], q[2]].map(|p| p - Vec3::Y * 0.3), Mat::Roof, slate.unwrap_or_default());
    }
    for k in 0..12 {
        let c = at(k as f32 * 10.6 + 2.0, -1.4, 2.6);
        b.block(c, du * 5.35, dw * 2.0, 14.6, Mat::Brick, None);
    }
    for (x, z, top) in KILNS {
        let c = Vec3::new(x, 8.4, z);
        let h = top - 8.4;
        let r: Vec<(f32, f32)> = [(0.0, 3.5), (0.28, 3.3), (0.45, 2.2), (0.6, 1.5), (0.96, 1.05), (0.965, 1.35), (1.0, 1.35)].iter().map(|p| (p.0 * h, p.1)).collect();
        tube(b, c, &r, 0.4, 16, &|_, _| BRICK);
        lid(b, c + Vec3::Y * 0.3, (0.05, 3.4), 0.3, 16);
    }
    let c = Vec3::new(-65.3, ground(-65.3, 202.3) - 0.6, 202.3);
    tube(b, c, &[(0.0, 4.1), (8.0, 4.05), (16.0, 4.0), (24.0, 3.95), (27.5, 3.95)], 0.4, 24, &|a, h| if h > 8.0 && h < 16.0 && (a * 6.0).fract() < 0.2 { PANES } else { BRICK });
    b.round(c + Vec3::Y * 27.4, &[(0.0, 4.4), (0.4, 4.4), (1.1, 0.3)], 24, Mat::Roof, slate.unwrap_or_default());
}

/// Walls and floors of the works, for the server.
#[cfg(test)]
pub fn boxes() -> Vec<(Vec3, Vec3)> {
    let (mut b, relief) = (Build::default(), relief());
    works(&mut b, |x, z| relief.at(x, z));
    b.boxes
}

/// Ways that must be free and spots that must not, for the tests.
#[cfg(test)]
pub fn probes() -> (Vec<(Vec3, Vec3)>, Vec<Vec3>) {
    let v = Vec3::new;
    (
        vec![
            // the vaulted hall from end to end, the front house included
            (v(-74.0, 7.5, -82.0), v(-74.0, 7.0, 6.0)),
            // down through a strip of roof light that has lost its glass
            (v(-74.0, 44.0, -56.8), v(-74.0, 7.0, -56.8)),
            // the kiln hall, both parts, and out at the north
            (v(-4.5, 7.0, 44.0), v(-4.5, 7.0, -97.0)),
            // the shaft of the tower from the roof to the ground
            (v(-4.5, 50.0, -84.0), v(-4.5, 6.0, -84.0)),
            // the eyes of three stairwells
            (v(4.1, 29.5, -94.6), v(4.1, 6.0, -94.6)),
            (v(71.9, 20.5, -82.4), v(71.9, 6.5, -82.4)),
            (v(-123.9, 23.0, -91.2), v(-123.9, 6.0, -91.2)),
            // floors of the mill
            (v(60.5, 34.0, -64.0), v(60.5, 6.5, -64.0)),
            (v(40.0, 16.5, -73.5), v(82.0, 16.5, -73.5)),
            // under the silos, and down between them
            (v(34.0, 7.5, 56.0), v(-22.0, 7.5, 56.0)),
            (v(0.5, 40.0, 56.1), v(0.5, 6.5, 56.1)),
            // into two silos from above, out at the foot
            (v(82.8, 40.0, -17.2), v(82.8, 8.0, -17.2)),
            (v(82.8, 8.0, 13.4), v(72.0, 8.0, 13.4)),
            // the broken chimney
            (v(52.5, 56.0, -23.4), v(52.5, 7.5, -23.4)),
            (v(52.5, 7.6, -23.4), v(52.5, 7.6, -16.0)),
            // under the bridge
            (v(-60.0, 0.6, -163.0), v(0.0, 0.6, -163.0)),
        ],
        vec![v(-4.5, 36.05, -60.0), v(-11.8, 6.0, 26.0), v(48.2, 14.0, -51.4), v(-4.5, 4.6, -20.0), v(-26.0, 9.0, 159.2), v(102.4, 8.0, -122.0)],
    )
}
