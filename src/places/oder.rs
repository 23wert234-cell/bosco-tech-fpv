//! Two chimneys by the Oder: the ruin of the Vogelsang power station near
//! Eisenhüttenstadt, most likely the place the map is named after. It was
//! built in 1943-45 by forced labourers and prisoners of war and never went
//! into service. Two long houses, pump house and crusher house still stand;
//! the river with its groynes flows behind the dike.
//! The map is turned by 7.2 degrees, so the works stand along its axes.
//! Heights are metres above 30 m; the river is at -1.75 m.
use super::ruin::*;
use super::*;

pub const HALLS: &[(f32, f32, f32, u8)] = &[
    (8.0, 6.0, 92.0, 0),
    (4.0, 6.0, 70.0, 0),
    // the length of the bunker house, under the bunkers
    (-6.7, 3.6, 46.0, 4),
    (-6.7, 3.6, 27.0, 0),
    (-6.7, 5.0, 6.0, 0),
    (-6.7, 5.0, -15.0, 0),
    (-6.7, 3.6, -34.0, 0),
    (-8.0, 5.0, -53.0, 0),
    (-18.0, 7.5, -68.0, 4),
    (-32.0, 9.3, -69.0, 4),
    // the upper floor of the narrow house
    (-40.4, 9.7, -53.0, 4),
    (-40.4, 9.7, -34.0, 0),
    (-40.4, 9.7, -13.0, 0),
    (-40.4, 9.7, 8.0, 0),
    (-40.4, 9.7, 28.0, 0),
    (-39.0, 9.6, 49.0, 0),
    (-28.0, 10.0, 66.0, 4),
    (-10.0, 10.0, 73.0, 0),
    (12.0, 9.0, 75.0, 0),
    (31.0, 6.0, 73.0, 4),
    // between the columns of the pump house
    (39.7, 3.0, 60.0, 4),
    (39.7, 2.4, 45.0, 0),
    (38.5, 3.0, 28.0, 4),
    (30.0, 5.0, 8.0, 0),
    (20.0, 11.0, -36.0, 0),
    (8.0, 13.0, -56.0, 4),
    (-10.0, 13.0, -62.0, 4),
    // back through the yard where the boilers stood
    (-23.5, 9.0, -48.0, 4),
    (-24.0, 6.0, -26.0, 0),
    (-24.0, 5.0, 0.0, 0),
    (-24.0, 5.0, 27.0, 0),
    (-20.0, 6.0, 52.0, 5),
];

pub const RIVER: &[(f32, f32, f32, u8)] = &[
    (8.0, 7.0, 88.0, 0),
    (26.0, 13.0, 62.0, 0),
    // over the dike and down to the water
    (74.0, 14.0, 44.0, 0),
    (128.0, 9.0, 22.0, 0),
    (182.0, 5.0, -18.0, 0),
    (226.0, 3.5, -76.0, 0),
    (252.0, 3.0, -148.0, 0),
    (262.0, 3.0, -226.0, 0),
    (260.0, 3.0, -308.0, 0),
    (250.0, 3.0, -390.0, 0),
    (228.0, 5.0, -470.0, 0),
    (190.0, 9.0, -536.0, 0),
    (134.0, 15.0, -582.0, 0),
    (68.0, 21.0, -588.0, 0),
    (12.0, 25.0, -554.0, 0),
    (-20.0, 28.0, -492.0, 0),
    (-26.0, 32.0, -416.0, 0),
    (-14.0, 37.0, -336.0, 0),
    (10.0, 43.0, -258.0, 0),
    (38.0, 50.0, -182.0, 0),
    (64.0, 56.0, -112.0, 0),
    (66.0, 58.0, -50.0, 0),
    // between the two chimneys
    (42.0, 58.0, -10.0, 0),
    (7.3, 56.0, -2.0, 0),
    // a wide turn over the woods and home
    (-38.0, 50.0, 12.0, 0),
    (-86.0, 43.0, 46.0, 0),
    (-105.0, 35.0, 102.0, 0),
    (-86.0, 27.0, 157.0, 0),
    (-39.0, 20.0, 188.0, 0),
    (16.0, 13.0, 186.0, 5),
];

const WATER: f32 = -1.75;

/// The bunker house in two parts: a nave as high as the bunker floor in the
/// west, floors for the pipes and fans in the east.
const SOUTH: Hall = Hall {
    x: (-12.4, 11.6), z: (-17.0, 38.3), base: 1.0, rows: &[4.5, 9.5, 14.5, 18.5, 24.0], floors: &[4.5, 9.5, 14.5, 18.5], bay: 4.6, open: 0.72, panes: 0.0, gone: (0.09, 0.0), roof: false,
    cuts: &[
        (1, -12.0, -1.0, 0.9, 9.4), (0, -12.0, -0.8, 0.9, 18.4), (0, -12.0, 0.4, 18.6, 23.4),
        // around the chimneys
        (0, 2.2, 11.2, 0.0, 25.0), (3, 11.0, 20.6, 0.0, 25.0),
        // the open top floor in the south
        (1, -12.0, -7.9, 18.6, 23.4), (1, -7.3, -3.1, 18.6, 23.4), (1, -2.5, 1.7, 18.6, 23.4), (1, 2.3, 6.5, 18.6, 23.4), (1, 7.1, 11.2, 18.6, 23.4),
        (2, 12.0, 18.8, 0.9, 8.9), (2, 12.0, 18.8, 9.6, 13.9),
    ],
    shafts: &[(-12.1, -1.0, -17.0, 38.3, 2.0, 18.0), (2.6, 11.6, 11.0, 20.6, 0.0, 25.0), (2.4, 11.6, -17.0, -15.3, 0.0, 25.0), (5.0, 9.0, -9.0, 4.0, 17.0, 19.0), (3.6, 10.6, 30.4, 37.4, 2.0, 19.0)],
    columns: (12.0, 9.2), shut: 4, seed: 41, ..HALL
};
const NORTH: Hall = Hall {
    x: (-12.4, 0.3), z: (-40.2, -17.0), base: 1.0, rows: &[4.5, 9.5, 14.5, 18.5, 24.0], floors: &[18.5], bay: 4.6, open: 0.72, panes: 0.0, gone: (0.09, 0.0), roof: false,
    cuts: &[(1, -12.4, 0.3, 0.0, 25.0), (0, -12.0, -1.0, 0.9, 9.4), (2, -22.8, -17.4, 0.9, 8.9), (2, -22.8, -17.4, 9.6, 13.9)],
    shut: 4, seed: 42, ..HALL
};
/// The narrow house between the boilers and the turbines.
const THIN: Hall = Hall {
    x: (-44.4, -36.4), z: (-40.4, 35.8), base: 1.0, rows: &[8.5, 15.3, 19.7], floors: &[8.5], bay: 4.75, open: 0.80, panes: 0.0, gone: (0.05, 0.0), roof: false,
    cuts: &[(0, -44.0, -36.8, 8.6, 14.9), (1, -44.0, -36.8, 8.6, 14.9), (0, -44.0, -36.8, 0.9, 7.9), (1, -44.0, -36.8, 0.9, 7.9)],
    seed: 43, ..HALL
};
const HOUSES: [Hall; 4] = [
    // a low end where the third chimney would have come
    Hall { x: (0.3, 11.6), z: (-41.5, -25.4), base: 1.0, rows: &[4.6], open: 0.65, panes: 0.0, gone: (0.0, 0.16), seed: 44, ..HALL },
    // the crusher house for the coal
    Hall {
        x: (-11.9, -1.4), z: (85.9, 102.2), base: 2.2, rows: &[7.2, 12.6, 17.9], floors: &[7.2, 12.6], bay: 3.6, open: 0.42, panes: 0.10, gone: (0.12, 0.04),
        cuts: &[(0, -8.3, -5.0, 2.1, 6.6), (1, -8.3, -5.0, 2.1, 6.6)], shafts: &[(-9.4, -4.0, 91.0, 97.0, 3.0, 13.0)], seed: 45, ..HALL
    },
    Hall { x: (-109.8, -98.8), z: (0.8, 17.4), base: 1.2, rows: &[4.4], bay: 4.2, open: 0.6, panes: 0.0, gone: (0.0, 0.40), seed: 46, ..HALL },
    Hall { x: (-105.7, -96.7), z: (35.1, 47.1), base: 1.2, rows: &[4.4], bay: 4.0, open: 0.6, panes: 0.0, gone: (0.0, 0.40), seed: 47, ..HALL },
];

/// The chimneys: x, z, and where the flue opens at their foot (0..1, height).
const STACKS: [(f32, f32, f32, f32); 2] = [(7.25, 15.85, 0.5, 4.2), (7.25, -20.2, 0.0, 6.4)];
/// Their height above the ground and the outer radius, as surveyed.
const TALL: f32 = 99.7;
fn stack_r(y: f32) -> f32 {
    4.70 - 0.0168 * y
}

/// The bays of the roof over the bunkers, from and to along z.
const BAYS: [(f32, f32); 4] = [(-34.0, -25.0), (-15.7, -7.0), (2.4, 11.0), (20.3, 29.0)];

struct Works {
    paint: Paint,
}

impl Shape for Works {
    fn solid(&self, r: &Relief, p: Vec3) -> f32 {
        displaced(r, p, 0.0)
    }

    fn detailed(&self, _: Vec2, _: Vec2) -> bool {
        false
    }

    fn paint(&self, _: &Relief, x: f32, z: f32) -> [f32; 2] {
        if x.abs().max(z.abs()) > self.paint.half {
            // woods on the hills, fields and meadows in the valley
            let wood = noise2(x * 0.0016, z * 0.0016, 3.0);
            return [0.42 + 0.53 * smooth(-0.1, 0.3, wood), 0.0];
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
    [SOUTH, NORTH, THIN].iter().chain(&HOUSES).map(|h| (h.x, h.z, h.base)).collect()
}

const PUMPS: ((f32, f32), (f32, f32)) = ((24.0, 55.8), (36.8, 53.4));
const PAD: (Vec2, Vec2) = (vec2(8.0, 118.0), vec2(0.0, -1.0));

fn relief() -> Relief {
    let (mut relief, feet, pad) = (Relief::load(ODER), footprints(), PAD);
    for (k, h) in relief.h.iter_mut().enumerate() {
        let q = vec2(relief.x0 + (k % relief.w) as f32 * relief.cell, relief.z0 + (k / relief.w) as f32 * relief.cell);
        for (x, z, y) in &feet {
            let d = q.distance(vec2(q.x.clamp(x.0, x.1), q.y.clamp(z.0, z.1)));
            *h = mix(*h, *y, smooth(11.0, 5.7, d));
        }
        let (s, side) = (pad.0.y - q.y, (q.x - pad.0.x).abs());
        *h = mix(*h, 2.2, smooth(11.0, 6.0, side) * smooth(-14.0, -8.0, s) * smooth(34.0, 22.0, s));
    }
    relief
}

pub fn plan() -> Plan {
    let (relief, feet) = (relief(), footprints());
    let bare = Relief::load("OderPowerhouse_bare");
    let j = read_json(ODER);
    let half = 864.0;
    let pad = PAD;
    let houses: Vec<Vec<f32>> = list(&j["houses"]).iter().map(floats).filter(|h| h.len() == 7).collect();
    let roads: Vec<(f32, Vec<Vec2>)> = list(&j["roads"])
        .iter()
        .map(|v| {
            let r = floats(v);
            (r.first().copied().unwrap_or(0.0), r.get(1..).unwrap_or(&[]).chunks_exact(2).map(|c| vec2(c[0], c[1])).collect::<Vec<Vec2>>())
        })
        .filter(|r| r.1.len() > 1)
        .collect();
    let trees_at: Vec<Vec3> = floats(&j["trees"]).chunks_exact(3).map(|t| Vec3::new(t[0], t[2], t[1])).collect();

    // ---- ground cover: bare or green as in the aerial photograph ----
    let mut paint = Paint::new(half, |x, z| {
        let edge = 0.5 + 0.5 * noise2(x * 0.05, z * 0.05, 2.0);
        // what is bare beyond the river are stubble fields
        let b = bare.at(x, z);
        let inside = feet.iter().any(|(u, w, _)| x > u.0 - 1.0 && x < u.1 + 1.0 && z > w.0 - 1.0 && z < w.1 + 1.0);
        [if inside { 0.38 } else { (0.66 + 0.34 * edge) * (1.0 - 0.55 * b) }, if x > 560.0 { 0.0 } else { b * 0.9 }]
    });
    for t in &trees_at {
        let q = vec2(t.x, t.z);
        paint.line(&[q, q + 0.1], 7.0, |d, c| c[0] = c[0].min((95.0 + 130.0 * smooth(3.0, 7.0, d)) as u8));
    }
    for (w, r) in &roads {
        paint.road(r, *w);
    }

    let mut b = Build::default();
    let ground = |x: f32, z: f32| relief.at(x, z);
    works(&mut b, ground);
    for (w, r) in &roads {
        let c = if *w >= 5.0 { [0.34, 0.34, 0.35] } else { [0.52, 0.50, 0.46] };
        b.ribbon(r, *w, 5.0, |x, z| ground(x, z) + 0.15, Mat::Paint, |_, _| vec2(pack(c), 0.0));
    }
    houses_of(&mut b, &houses, ground);

    // ---- trees where the survey found them ----
    let mut near: Vec<(f32, (Vec3, f32, Species))> = Vec::new();
    for (k, t) in trees_at.iter().enumerate() {
        let q = vec2(t.x, t.z);
        // pines on the hill, willows and poplars in the lowland
        let hill = q.x < -430.0 && ground(q.x, q.y) > 1.5;
        let sp = if hash3(k as i32, 1, 5) < if hill { 0.8 } else { 0.03 } { Species::Pine } else { Species::Broadleaf };
        let h = t.y.clamp(3.5, 24.0);
        // of the saplings every third is enough
        if t.y < 7.0 && k % 3 != 0 {
            continue;
        }
        let rad = (h / sp.height_k() * 1.12).min(6.2);
        let p = Vec3::new(q.x, ground(q.x, q.y) - 0.2, q.y);
        if !off_course(HALLS, pad, p, rad, h) || !off_course(RIVER, pad, p, rad, h) || q.abs().max_element() > half - 8.0 {
            continue;
        }
        let near_wall = feet.iter().any(|(x, z, _)| q.distance(vec2(q.x.clamp(x.0, x.1), q.y.clamp(z.0, z.1))) < rad * 0.6 + 0.5);
        let pumps = q.distance(vec2(q.x.clamp(PUMPS.0 .0, PUMPS.0 .1), q.y.clamp(PUMPS.1 .0, PUMPS.1 .1))) < rad * 0.6 + 0.5;
        let stack = STACKS.iter().any(|s| q.distance(vec2(s.0, s.1)) < 5.0 + rad * 0.6);
        if near_wall || pumps || stack || houses.iter().any(|h| q.distance(vec2(h[0], h[1])) < h[2].max(h[3]) + rad * 0.3) || roads.iter().any(|l| along(&l.1, q).0 < l.0 * 0.5 + 0.6) {
            continue;
        }
        near.push((q.distance(vec2(-10.0, 20.0)), (p, rad, sp)));
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let woods = near.split_off(near.len().min(1000)).into_iter().map(|(_, (p, r, sp))| (p, r, r * sp.height_k(), sp)).collect();

    let water = list(&j["water"])
        .iter()
        .map(floats)
        .filter(|r| r.len() == 4)
        .map(|r| (Vec3::new((r[0] + r[1]) * 0.5, WATER - 0.5, (r[2] + r[3]) * 0.5), Vec3::new(r[1] - r[0], 1.0, r[3] - r[2]), Color::new(0.10, 0.24, 0.25, 1.0)))
        .collect();
    Plan {
        relief,
        far: Relief::load("OderPowerhouse_far"),
        half,
        shape: Box::new(Works { paint }),
        voxel: 1.6,
        steep: 1.5,
        build: b,
        caves: Vec::new(),
        trees: near.into_iter().map(|t| t.1).collect(),
        woods,
        sights: vec![(Vec3::new(-15.0, 15.0, 5.0), 120.0)],
        water,
        stream: Vec::new(),
        stream_w: 0.0,
        map: Vec::new(),
        roofs: None,
        pad,
    }
}

fn works(b: &mut Build, ground: impl Fn(f32, f32) -> f32) {
    for h in [SOUTH, NORTH, THIN].iter().chain(&HOUSES) {
        h.build(b);
    }
    stairwell(b, vec2(7.1, 33.9), &[1.1, 4.5, 9.5, 14.5, 18.5]);
    roofs(b);
    pumps(b, &ground);

    // ---- the chimneys, hollow and open at the top ----
    for (x, z, door, high) in STACKS {
        let c = Vec3::new(x, 0.3, z);
        let r: Vec<(f32, f32)> = [0.0, 1.1, high].into_iter().chain((1..=15).map(|k| mix(high, TALL, k as f32 / 15.0))).map(|y| (y, stack_r(y))).collect();
        tube(b, c, &r, 0.42, 24, &|a, y| {
            let d = (a - door + 0.5).rem_euclid(1.0) - 0.5;
            if y > 1.1 && y < high && d.abs() < 0.105 { HOLE } else { CONCRETE }
        });
        lid(b, c + Vec3::Y * 0.8, (0.05, 4.4), 0.5, 24);
        // iron bands and the way up for the sweep
        let rust = vec2(pack([0.34, 0.25, 0.20]), 0.2);
        for k in 0..32 {
            let y = 26.0 + k as f32 * 2.3;
            let out = if door < 0.25 { 1.0 } else { -1.0 };
            b.block(Vec3::new(x + out * (stack_r(y) + 0.22), y, z), Vec3::X * 0.24, Vec3::Z * 0.28, 0.07, Mat::Paint, Some(rust));
        }
    }

    // ---- the sluice under the dike and the walls of its mouths ----
    for (x, z, long) in [(101.0f32, 124.0f32, 5.5f32), (106.5, 125.5, 4.5), (124.5, 129.5, 4.0)] {
        let g = ground(x, z).min(WATER) - 0.6;
        b.block(Vec3::new(x, g, z), Vec3::X * 0.35, Vec3::Z * long, 0.9 - g, Mat::Concrete, None);
        for k in -1..=1 {
            b.block(Vec3::new(x + 0.9, g, z + k as f32 * (long - 0.4)), Vec3::X * 0.9, Vec3::Z * 0.3, 0.6 - g, Mat::Concrete, None);
        }
    }
    for (k, (x, z, r)) in [(-24.0, -20.0, 4.0), (-29.0, 16.0, 5.0), (-18.0, 34.0, 4.0), (16.5, -33.0, 4.0), (18.0, 27.0, 5.0), (-60.0, -10.0, 5.0), (-57.0, 24.0, 4.0), (-4.5, -30.0, 2.2), (-9.5, 12.0, 2.2), (14.0, 60.0, 4.0)].into_iter().enumerate() {
        rubble(b, Vec3::new(x, ground(x, z) + 0.2, z), r, 24, 50 + k as i32);
    }
    for (x, y, z) in LAMPS {
        b.block(Vec3::new(x, y, z), Vec3::X * 0.22, Vec3::Z * 0.22, 0.3, Mat::Paint, Some(vec2(pack([0.95, 0.88, 0.72]), 2.0)));
    }
}

const LAMPS: [(f32, f32, f32); 18] = [
    (-11.8, 11.0, 34.0), (-1.5, 11.0, 34.0), (-11.8, 11.0, 6.0), (-1.5, 11.0, 6.0), (-11.8, 11.0, -13.0), (-1.5, 11.0, -13.0), (-11.8, 11.0, -36.0),
    (-43.9, 14.0, -30.0), (-36.9, 14.0, -30.0), (-43.9, 14.0, -2.0), (-36.9, 14.0, -2.0), (-43.9, 14.0, 26.0), (-36.9, 14.0, 26.0),
    (-6.7, 22.6, 32.0), (-6.7, 22.6, -21.0), (30.0, 8.2, 45.0), (43.0, 8.2, 45.0), (3.0, 13.6, 6.0),
];

/// Roofs of the two long houses, with the holes seen from above.
fn roofs(b: &mut Build) {
    let inside = |p: Vec3, first: bool| if first { 1.0 } else { SOUTH.light(p) };
    let slope = |x: f32| 24.75 - 0.033 * (x + 12.4);
    // open: x and z, from and to
    let mut open: Vec<[f32; 4]> = BAYS.iter().map(|z| [-12.0, 0.0, z.0, z.1]).collect();
    // over the hoppers beside the bunkers, then small ones along the front
    open.extend([[0.6, 3.8, -16.6, -8.0], [0.6, 3.8, 2.8, 10.0], [0.6, 3.8, 20.6, 27.8], [5.0, 9.3, -8.7, -5.5], [5.0, 9.3, 0.5, 4.0], [5.0, 9.3, 27.5, 30.0]]);
    // chimneys, and the end that was never built
    open.extend([[2.6, 12.2, 11.2, 20.5], [2.4, 12.2, -17.2, -15.4], [0.3, 12.2, -41.0, -17.0]]);
    let cuts = |a: usize, first: f32, last: f32, more: &[f32]| {
        let mut l: Vec<f32> = open.iter().flat_map(|o| [o[a], o[a + 1]]).chain(more.iter().copied()).filter(|v| *v > first + 0.05 && *v < last - 0.05).chain([first, last]).collect();
        l.sort_by(f32::total_cmp);
        l.dedup_by(|a, b| (*a - *b).abs() < 0.04);
        l
    };
    let (s, t) = (cuts(2, -40.6, 38.7, &[-38.0, 14.0, 17.0, 24.0, 33.5]), cuts(0, -12.8, 12.0, &[-8.0, -4.0, 7.4]));
    plate(
        b,
        &|s, t, d| Vec3::new(t, slope(t) - d, s),
        &s,
        &t,
        0.3,
        &|i, j| {
            let (z, x) = ((s[i] + s[i + 1]) * 0.5, (t[j] + t[j + 1]) * 0.5);
            if open.iter().any(|o| x > o[0] && x < o[1] && z > o[2] && z < o[3]) { HOLE } else { CONCRETE }
        },
        &inside,
    );
    // a frame of beams lies a little lower in each open bay
    for (z0, z1) in BAYS {
        let mid = (z0 + z1) * 0.5;
        let (s, t) = ([z0 - 0.3, z0 + 0.1, mid - 0.4, mid + 0.4, z1 - 0.1, z1 + 0.3], [-12.1, -10.1, -6.5, -5.3, -2.0, 0.2]);
        plate(b, &|s, t, d| Vec3::new(t, 23.45 - d, s), &s, &t, 0.7, &|i, j| if i % 2 == 1 && j % 2 == 1 { HOLE } else { CONCRETE }, &inside);
        let from = b.v.len();
        for z in [z0 - 0.15, z1 + 0.15] {
            b.block(Vec3::new(-6.0, 23.3, z), Vec3::X * 6.1, Vec3::Z * 0.14, 1.12, Mat::Concrete, None);
        }
        dim(b, from, 0.8);
    }
    // wall beam under the high edge
    b.block(Vec3::new(-12.22, 23.9, -0.95), Vec3::X * 0.18, Vec3::Z * 39.2, 0.62, Mat::Concrete, None);

    let light = |p: Vec3, first: bool| if first { 1.0 } else { THIN.light(p) };
    let mut s = vec![-40.8];
    for k in 0..16 {
        let c = -38.0 + k as f32 * 4.76;
        s.extend([c - 0.8, c + 0.8]);
    }
    s.push(36.2);
    plate(b, &|s, t, d| Vec3::new(t, 19.95 - d, s), &s, &[-44.9, -42.0, -40.9, -39.9, -38.8, -36.0], 0.32, &|i, j| if i % 2 == 1 && (j == 1 || j == 3) { HOLE } else { CONCRETE }, &light);
    // ledges: a rail for the crane inside, a step outside, a walk to the yard
    let from = b.v.len();
    for x in [-43.6, -37.2] {
        b.block(Vec3::new(x, 14.9, -2.3), Vec3::X * 0.45, Vec3::Z * 37.7, 0.42, Mat::Concrete, None);
    }
    dim(b, from, 0.6);
    b.block(Vec3::new(-44.8, 16.1, -2.3), Vec3::X * 0.42, Vec3::Z * 38.1, 0.35, Mat::Concrete, None);
    b.block(Vec3::new(-35.35, 8.35, -2.3), Vec3::X * 1.06, Vec3::Z * 38.1, 0.36, Mat::Concrete, None);
    for k in 0..9 {
        b.block(Vec3::new(-35.4, 7.5, -40.0 + k as f32 * 9.4), Vec3::X * 1.0, Vec3::Z * 0.2, 0.9, Mat::Concrete, None);
    }
}

/// The pump house at the basin: a tub of concrete and a bare frame on it.
fn pumps(b: &mut Build, ground: &impl Fn(f32, f32) -> f32) {
    let (x, z) = PUMPS;
    let floor = 1.1;
    let light = |p: Vec3, first: bool| if first { 1.0 } else { 0.40 + 0.2 * smooth(6.0, 0.0, (p.z - z.0).min(z.1 - p.z)) };
    let (s, t) = (lines(z.0, z.1, 2.8), lines(x.0, x.1, 3.2));
    let gap = |i: usize, j: usize| (3..8).contains(&j) && hash3(i as i32, j as i32, 77) < 0.30;
    plate(b, &|s, t, d| Vec3::new(t, floor - d, s), &s, &t, 0.4, &|i, j| if gap(i, j) { HOLE } else { CONCRETE }, &light);
    let foot = -4.2;
    let up = [foot, WATER - 0.4, 0.2, floor - 0.02];
    // the mouth for the water is in the south, near the deep end
    let l = [0.0, 22.6, 24.4, 28.2, 30.0, x.1 - x.0];
    plate(b, &|s, t, d| Vec3::new(x.0 + s, t, z.1 - d), &l, &up, 0.6, &|i, j| if j == 1 && (i == 1 || i == 2 || i == 3) { HOLE } else { CONCRETE }, &light);
    plate(b, &|s, t, d| Vec3::new(x.1 - s, t, z.0 + d), &[0.0, x.1 - x.0], &up, 0.6, &|_, _| CONCRETE, &light);
    plate(b, &|s, t, d| Vec3::new(x.0 + d, t, z.0 + s), &[0.0, z.1 - z.0], &up, 0.6, &|_, _| CONCRETE, &light);
    plate(b, &|s, t, d| Vec3::new(x.1 - d, t, z.1 - s), &[0.0, z.1 - z.0], &up, 0.6, &|_, _| CONCRETE, &light);
    let (cx, cz) = ([24.5, 30.2, 36.5, 43.0, 49.5, 55.3], [37.3, 45.1, 52.9]);
    for (i, px) in cx.into_iter().enumerate() {
        for (k, pz) in cz.into_iter().enumerate() {
            let h = if i < 2 && k == 1 { 3.2 } else { 8.6 };
            b.block(Vec3::new(px, floor - 0.05, pz), Vec3::X * 0.24, Vec3::Z * 0.24, h - floor, Mat::Concrete, None);
        }
        if i > 0 {
            b.block(Vec3::new(px, 8.45, 45.1), Vec3::X * 0.2, Vec3::Z * 8.04, 0.55, Mat::Concrete, None);
        }
    }
    for pz in [cz[0], cz[2]] {
        b.block(Vec3::new(39.9, 8.45, pz), Vec3::X * 15.64, Vec3::Z * 0.2, 0.55, Mat::Concrete, None);
    }
    b.block(Vec3::new(52.4, 8.45, cz[1]), Vec3::X * 3.1, Vec3::Z * 0.2, 0.55, Mat::Concrete, None);
    let (s, t) = (lines(z.0 + 0.3, z.1 - 0.3, 3.0), lines(47.6, x.1 - 0.3, 2.7));
    plate(b, &|s, t, d| Vec3::new(t, 5.0 - d, s), &s, &t, 0.3, &|i, j| if i == 2 && j == 1 { HOLE } else { CONCRETE }, &light);
    // the wall that held back the slope
    let g = ground(23.5, 46.0).min(1.0) - 1.0;
    b.block(Vec3::new(23.6, g, 45.0), Vec3::X * 0.3, Vec3::Z * 8.6, 2.5 - g, Mat::Concrete, None);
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
            // the bunker house from end to end, the narrow one on two floors
            (v(-6.7, 7.0, 52.0), v(-6.7, 7.0, -52.0)),
            (v(-40.4, 11.5, 50.0), v(-40.4, 11.5, -52.0)),
            (v(-40.4, 5.0, 50.0), v(-40.4, 5.0, -52.0)),
            // down both chimneys and out at the foot
            (v(7.25, 110.0, 15.85), v(7.25, 3.0, 15.85)),
            (v(7.25, 3.0, 15.85), v(1.5, 3.0, 15.85)),
            (v(7.25, 110.0, -20.2), v(7.25, 4.0, -20.2)),
            (v(7.25, 4.0, -20.2), v(18.0, 4.0, -20.2)),
            // through the roof onto the bunker floor, and the open south side
            (v(-8.3, 40.0, 4.6), v(-8.3, 20.0, 4.6)),
            (v(-5.2, 21.0, 32.0), v(-5.2, 21.0, 50.0)),
            // the eye of the stairs
            (v(7.1, 17.8, 34.4), v(7.1, 2.5, 34.4)),
            // through the pump house both ways
            (v(39.7, 4.5, 64.0), v(39.7, 4.5, 30.0)),
            (v(20.0, 3.6, 49.0), v(46.0, 3.6, 49.0)),
            // the crusher house
            (v(-6.7, 5.0, 82.0), v(-6.7, 5.0, 106.0)),
        ],
        vec![v(-12.2, 12.0, -10.0), v(-6.0, 18.35, -11.4), v(-6.0, 24.4, 14.0), v(11.05, 40.0, 15.85), v(-40.4, 8.3, 6.0), v(40.0, 0.9, 38.0), v(40.0, 8.7, 37.3)],
    )
}
