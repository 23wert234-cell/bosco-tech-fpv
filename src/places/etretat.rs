//! The chalk cliffs of Étretat, Normandy: the arch and the needle of Aval,
//! the great Manneporte, the arch of Amont and the town between them.
//! Heights are metres above mean sea level; the sea lies towards +x.
use super::*;

pub const COURSE: &[(f32, f32, f32, u8)] = &[
    // over the meadow and off the edge of the cliff
    (-225.0, 76.5, -531.0, 0),
    (-165.0, 71.0, -520.0, 0),
    (-112.0, 78.0, -511.0, 0),
    (-76.0, 60.0, -498.0, 0),
    (-50.0, 34.0, -474.0, 0),
    (-34.0, 16.0, -440.0, 0),
    (-17.0, 9.5, -402.0, 0),
    (-3.0, 9.0, -366.0, 0),
    // the arch of Aval, then around the needle
    (1.0, 9.5, -331.0, 4),
    (10.0, 13.0, -290.0, 0),
    (36.0, 18.0, -262.0, 0),
    (68.0, 22.0, -274.0, 0),
    (86.0, 22.0, -322.0, 0),
    (86.0, 19.0, -382.0, 0),
    (68.0, 15.0, -438.0, 0),
    (30.0, 11.0, -466.0, 0),
    (-8.0, 9.0, -492.0, 0),
    (-34.0, 8.5, -532.0, 0),
    (-42.0, 8.5, -588.0, 0),
    (-42.0, 8.5, -650.0, 0),
    (-41.0, 9.0, -716.0, 0),
    // the Manneporte
    (-42.0, 11.0, -788.0, 4),
    (-37.0, 14.0, -845.0, 0),
    (-10.0, 22.0, -886.0, 0),
    (30.0, 32.0, -884.0, 0),
    (52.0, 42.0, -848.0, 0),
    (50.0, 54.0, -800.0, 0),
    (28.0, 66.0, -752.0, 0),
    (-14.0, 79.0, -716.0, 0),
    (-68.0, 90.0, -690.0, 0),
    (-122.0, 88.0, -668.0, 0),
    (-178.0, 80.0, -644.0, 5),
];

/// Legs of the two smaller arches: centre line and radius. The survey from
/// the air only saw their backs.
const AVAL: [(f32, f32, f32, f32); 6] = [(-15.0, 53.0, -331.0, 9.0), (-3.0, 47.5, -331.0, 6.5), (6.5, 37.0, -330.0, 5.2), (13.0, 22.0, -330.0, 4.6), (16.0, 8.0, -330.0, 5.6), (17.0, -5.0, -330.0, 8.0)];
const AMONT: [(f32, f32, f32, f32); 7] = [(-46.0, 41.0, 850.0, 10.0), (-20.0, 34.0, 862.0, 8.5), (4.0, 31.0, 867.0, 7.0), (22.0, 27.0, 867.0, 5.6), (34.0, 19.0, 866.0, 4.4), (40.0, 8.0, 865.0, 4.6), (42.0, -5.0, 864.0, 6.5)];

/// The Manneporte: a round-headed gate through the headland.
const GATE_X: f32 = -42.0;

fn leg(p: Vec3, l: &[(f32, f32, f32, f32)]) -> f32 {
    l.windows(2)
        .map(|w| {
            let (a, b) = (Vec3::new(w[0].0, w[0].1, w[0].2), Vec3::new(w[1].0, w[1].1, w[1].2));
            let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            mix(w[0].3, w[1].3, t) - p.distance(a + (b - a) * t)
        })
        .fold(f32::MIN, f32::max)
}

struct Coast {
    paint: Paint,
}

/// Chalk weathers back between its beds of flint, and water cuts flutes.
fn weather(p: Vec3) -> f32 {
    let y = p.y + 0.8 * noise3(p * vec3(0.03, 0.0, 0.03));
    let beds = noise3(vec3(3.5, y * 0.34, 8.5)) * 0.75 + noise3(vec3(5.5, y * 0.85, 2.5) + p * vec3(0.05, 0.0, 0.05)) * 0.55;
    let flutes = noise3(p * vec3(0.075, 0.012, 0.075)) * 2.4 + noise3(p * vec3(0.19, 0.035, 0.19) + 7.0) * 1.1;
    beds + flutes + 0.4 * noise3(p * 0.45)
}

impl Shape for Coast {
    fn solid(&self, r: &Relief, p: Vec3) -> f32 {
        let w = weather(p);
        let mut f = displaced(r, p, w - 0.6);
        // the relief has bits of the legs in it: they are made whole here
        if (p.z + 330.0).abs() < 30.0 && p.x > -32.0 && p.x < 45.0 {
            if p.x > -4.0 {
                f = f.min(-2.4 + 0.3 * w - p.y);
            }
            f = smax(f, leg(p, &AVAL) + w * 0.45, 4.0);
        } else if (p.z - 862.0).abs() < 40.0 && p.x > -72.0 && p.x < 66.0 {
            if p.x > 3.0 {
                f = f.min(mix(3.5, -1.8, smooth(3.0, 30.0, p.x)) + 0.3 * w - p.y);
            }
            let trunk = leg(p, &AMONT);
            f = smax(f, trunk + w * 0.45, 4.0);
            // landward of the opening the spur stands on the ground
            let ridge = vec2(p.x, mix(850.0, 867.0, smooth(-46.0, 0.0, p.x)));
            let wall = (6.0 + (30.0 - p.y).max(0.0) * 0.12 - (p.z - ridge.y).abs()).min(4.0 - p.x).min(30.0 - p.y).min(p.x + 60.0);
            f = smax(f, wall + w * 0.45, 3.0);
        }
        if p.z > -872.0 && p.z < -732.0 && (p.x - GATE_X).abs() < 40.0 {
            // it narrows a little towards the foot and leans landward
            let dx = p.x - GATE_X + (p.y - 25.0) * 0.05;
            let head = (p.y - 21.0).max(0.0) / 29.0;
            let foot = (12.0 - p.y).max(0.0) * 0.16;
            let hole = (dx.hypot(head * 18.5) - 18.5 + foot) + 0.5 * w;
            let floor = mix(1.8, -2.4, smooth(-62.0, -30.0, p.x)) + 0.35 * w - p.y;
            f = f.min(hole.max(floor));
        }
        f
    }

    fn wants_rock(&self, lo: Vec2, hi: Vec2) -> bool {
        [(-42.0, -790.0, 38.0), (-42.0, -755.0, 24.0), (10.0, -330.0, 22.0), (10.0, 866.0, 30.0), (42.0, 865.0, 14.0), (-30.0, 858.0, 20.0)].iter().any(|&(x, z, r)| {
            let c = vec2(x, z);
            c.distance(c.clamp(lo, hi)) < r
        })
    }

    fn deepest(&self, lo: Vec2, hi: Vec2) -> f32 {
        if self.wants_rock(lo, hi) { -7.0 } else { f32::MAX }
    }

    fn highest(&self, lo: Vec2, hi: Vec2) -> f32 {
        if self.wants_rock(lo, hi) { 60.0 } else { f32::MIN }
    }

    fn paint(&self, r: &Relief, x: f32, z: f32) -> [f32; 2] {
        if x.abs().max(z.abs()) > self.paint.half {
            // fields, each with its own crop
            let q = vec2(x * 0.8 + z * 0.6, z * 0.8 - x * 0.6) / 260.0;
            return [0.45 + 0.5 * hash3(q.x.floor() as i32, 3, q.y.floor() as i32), 0.0];
        }
        let [grass, mut gravel] = self.paint.at(x, z);
        // beaches lie below the cliffs, wherever those are
        if r.at(x, z) > 11.0 {
            gravel *= 0.0;
        }
        [grass, gravel]
    }

    fn green(&self, x: f32, z: f32) -> f32 {
        let [grass, gravel] = self.paint.at(x, z);
        smooth(0.45, 0.80, grass) * (1.0 - smooth(0.1, 0.4, gravel))
    }
}

pub fn plan() -> Plan {
    let mut relief = Relief::load(ETRETAT);
    let mut far = Relief::load("Etretat_far");
    let j = read_json(ETRETAT);
    let half = 1152.0;
    // the coarse heights end in a flat sea; its floor belongs out of sight
    for h in far.h.iter_mut().filter(|h| **h < 1.5) {
        *h = -25.0;
    }
    let houses: Vec<Vec<f32>> = list(&j["houses"]).iter().map(floats).filter(|h| h.len() == 6).collect();
    let roads: Vec<(f32, Vec<Vec2>)> = list(&j["roads"]).iter().map(floats).filter(|r| r.len() > 4).map(|r| (r[0], r[1..].chunks_exact(2).map(|c| vec2(c[0], c[1])).collect())).collect();
    // nothing on land may lie below the sea
    for (k, h) in relief.h.iter_mut().enumerate() {
        if relief.x0 + (k % relief.w) as f32 * relief.cell < -335.0 {
            *h = h.max(0.8);
        }
    }

    // a level strip on the meadow to start from
    let pad = (vec2(-290.0, -540.0), vec2(1.0, 0.12));
    let (level, run) = (relief.at(pad.0.x, pad.0.y), pad.1.normalize());
    for (k, h) in relief.h.iter_mut().enumerate() {
        let q = vec2(relief.x0 + (k % relief.w) as f32 * relief.cell, relief.z0 + (k / relief.w) as f32 * relief.cell) - pad.0;
        let (s, side) = (q.dot(run), q.perp_dot(run).abs());
        *h = mix(*h, level, smooth(20.0, 8.0, side) * smooth(-26.0, -12.0, s) * smooth(62.0, 34.0, s));
    }

    let mut paint = Paint::new(half, |x, z| {
        let h = relief.at(x, z);
        let edge = 0.5 + 0.5 * noise2(x * 0.04, z * 0.04, 2.0);
        let beach = if x > -335.0 { smooth(9.6, 7.6, h) * smooth(-326.0, -300.0, x) } else { 0.0 };
        [0.62 + 0.38 * edge, beach]
    });
    // streets and yards of the town
    for h in &houses {
        let d = Vec2::from_angle(h[4]) * h[2];
        let c = vec2(h[0], h[1]);
        paint.line(&[c - d, c + d], h[3] + 6.0, |d, c| c[0] = c[0].min((130.0 + 60.0 * smooth(h[3], h[3] + 6.0, d)) as u8));
    }
    for (w, r) in &roads {
        paint.road(r, *w);
    }

    let mut b = Build::default();
    let ground = |x: f32, z: f32| relief.at(x, z);
    for (w, r) in roads.iter().filter(|r| r.0 >= 3.0) {
        let c = if *w >= 5.0 { [0.36, 0.36, 0.38] } else { [0.52, 0.48, 0.42] };
        if r.iter().all(|p| p.abs().max_element() < half - 4.0) {
            b.ribbon(r, *w, 5.0, |x, z| ground(x, z) + 0.16, Mat::Paint, |_, _| vec2(pack(c), 0.0));
        }
    }
    let chapel = vec2(-232.7, 588.0);
    for (k, h) in houses.iter().enumerate() {
        // the oyster beds on the beach are no house
        if vec2(h[0], h[1]).distance(chapel) < 8.0 || h[0] > -320.0 && ground(h[0], h[1]) < 6.0 {
            continue;
        }
        let r = |s: i32| hash3(k as i32, s, 11);
        // brick, flint, plaster; slate and tiles
        let wall = [[0.62, 0.36, 0.27], [0.74, 0.68, 0.58], [0.88, 0.84, 0.75], [0.56, 0.50, 0.44], [0.80, 0.70, 0.56]][(r(1) * 4.99) as usize];
        let roof = [[0.29, 0.31, 0.36], [0.35, 0.36, 0.40], [0.52, 0.29, 0.21], [0.33, 0.31, 0.32]][(r(2) * 3.99) as usize];
        house(&mut b, h, ground, wall, roof, 0.95);
    }
    church(&mut b, chapel, ground(chapel.x, chapel.y));

    // ---- trees where the survey measured them ----
    let mut near: Vec<(f32, (Vec3, f32, Species))> = Vec::new();
    let mut woods = Vec::new();
    for (k, t) in floats(&j["trees"]).chunks_exact(3).enumerate() {
        let r = hash3(k as i32, 1, 5);
        let sp = if r < 0.10 { Species::Pine } else { Species::Broadleaf };
        let (q, h) = (vec2(t[0], t[1]), t[2].clamp(3.0, 19.0));
        let rad = (h / sp.height_k()).min(4.6);
        let p = Vec3::new(q.x, ground(q.x, q.y) - 0.2, q.y);
        if !off_course(COURSE, pad, p, rad, h) || q.abs().max_element() > half - 8.0 || p.y < 5.0 {
            continue;
        }
        // what looks like a tree on the cliff is the cliff
        let g = (ground(q.x + 4.0, q.y) - ground(q.x - 4.0, q.y)).hypot(ground(q.x, q.y + 4.0) - ground(q.x, q.y - 4.0)) / 8.0;
        if g > 0.9 || q.x > -110.0 {
            continue;
        }
        if houses.iter().any(|h| q.distance(vec2(h[0], h[1])) < h[2].max(h[3]) + rad * 0.5) || roads.iter().any(|l| along(&l.1, q).0 < l.0 * 0.5 + 0.6) {
            continue;
        }
        // those one meets on the way along the coast are solid
        near.push((q.distance(vec2(-260.0, q.y.clamp(-700.0, 700.0))), (p, rad, sp)));
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, (p, r, sp)) in near.split_off(near.len().min(1000)) {
        woods.push((p, r, r * sp.height_k(), sp));
    }

    // sea and shore
    let west = -335.0;
    let water = vec![(Vec3::new((west + half) * 0.5, -0.5, 0.0), Vec3::new(half - west, 1.0, 2.0 * half), Color::new(0.10, 0.36, 0.44, 1.0))];
    Plan {
        relief,
        far,
        half,
        shape: Box::new(Coast { paint }),
        voxel: 1.6,
        steep: 1.5,
        build: b,
        caves: Vec::new(),
        trees: near.into_iter().map(|t| t.1).collect(),
        woods,
        sights: vec![(Vec3::new(-20.0, 30.0, -790.0), 110.0), (Vec3::new(10.0, 25.0, -350.0), 100.0), (Vec3::new(0.0, 25.0, 860.0), 90.0)],
        water,
        stream: Vec::new(),
        stream_w: 0.0,
        pad,
        map: Vec::new(),
        roofs: None,
    }
}

/// The seamen's chapel on the northern cliff.
fn church(b: &mut Build, c: Vec2, y: f32) {
    let d = Vec2::from_angle(0.62);
    let (u, w) = (Vec3::new(d.x, 0.0, d.y), Vec3::new(-d.y, 0.0, d.x));
    let o = Vec3::new(c.x, y, c.y);
    let slate = [0.40, 0.42, 0.46];
    let stone = vec2(pack([0.66, 0.62, 0.54]), 0.0);
    let grey = vec2(pack(slate), 0.0);
    let gable = |b: &mut Build, o: Vec3, u: Vec3, w: Vec3, wall: f32, rise: f32| {
        b.block(o - Vec3::Y * 1.5, u, w, wall + 1.5, Mat::Paint, Some(stone));
        let (e, r) = (o + Vec3::Y * wall, Vec3::Y * rise);
        let t = [e + u - w, e + u + w, e + u + r];
        let s = [e - u + w, e - u - w, e - u + r];
        b.tri([t[1], t[0], t[2]], [stone; 3], Mat::Paint);
        b.tri([s[1], s[0], s[2]], [stone; 3], Mat::Paint);
        let (u, w1) = (u * 1.04, w * 1.10);
        let low = Vec3::Y * (-rise * 0.10 + 0.1);
        for k in [1.0, -1.0] {
            let q = [e + u * k + w1 * k + low, e - u * k + w1 * k + low, e - u * k + r + Vec3::Y * 0.1, e + u * k + r + Vec3::Y * 0.1];
            b.flat([q[1], q[0], q[3], q[2]].map(|p| p - Vec3::Y * 0.12), Mat::Roof, grey);
            b.flat(q, Mat::Roof, grey);
        }
    };
    gable(b, o, u * 7.5, w * 3.6, 5.2, 4.2);
    gable(b, o - u * 2.0, w * 6.0, u * 2.6, 4.6, 3.2);
    let t = o + u * 8.8;
    b.block(t - Vec3::Y * 1.5, u * 1.9, w * 1.9, 11.0, Mat::Paint, Some(stone));
    b.block(t + Vec3::Y * 9.5, u * 2.1, w * 2.1, 0.35, Mat::Paint, Some(stone));
    b.taper(t + Vec3::Y * 9.85, u * 1.9, w * 1.9, u * 0.06, w * 0.06, 8.0, Mat::Roof, Some(grey));
}
