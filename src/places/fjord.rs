//! A fishing village on piles in a fjord below walls of rock. Mountains, shore
//! and trees are surveyed (national height model of Norway, tools/look_fjord.py,
//! docs/PLACES.md); island, village, church, light and arch are made up.
use super::scape::*;
use super::*;
use crate::look::fjord::{self as f, tone, Cabin};
use crate::look::house;
use crate::look::kit::{v3, Kind, Kit, Mat as M};
use crate::look::parts::{self, dice};
use crate::look::{Ground, Scene, ASPHALT, CLIFF, FJORDS, GRASS, GRAVEL};
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const NAME: &str = "Fjordland";

pub const COURSES: &[Course] = &include!("fjord_courses.in");

/// Height of the quays over the sea.
const DECK: f32 = 2.3;
/// Made ground at the western end of the quay: everything starts here.
const PAD: (f32, f32) = (-65.0, 97.0);
const HEADING: Vec2 = vec2(0.12, -0.99);
const CHURCH: (f32, f32) = (-34.0, 175.0);
const LIGHT: (f32, f32) = (20.0, -13.0);
/// The hanging bridge, from the island to the headland.
const BRIDGE: [(f32, f32); 2] = [(49.0, -7.0), (111.0, 64.0)];
/// Feet of the arch.
const ARCH: [(f32, f32); 2] = [(80.5, 53.5), (102.5, 73.5)];
const HALL: (f32, f32) = (47.87, 98.0);
/// Decks: name, from, turn, length, width.
const DECKS: [(&str, f32, f32, f32, f32, f32); 8] = [
    ("quay", -54.5, 98.0, 0.0, 90.4, 5.6),
    ("quay west", -51.0, 106.0, 0.0, 30.6, 10.3),
    ("quay east", -10.0, 106.0, 0.0, 41.0, 10.3),
    ("quay lane", -15.2, 100.9, -FRAC_PI_2, 14.6, 3.4),
    ("quay hall", 36.0, 98.0, 0.0, 24.0, 14.4),
    ("quay jetty", -30.0, 95.1, FRAC_PI_2, 33.0, 2.8),
    ("quay head", -40.0, 60.0, 0.0, 20.0, 4.0),
    ("quay east jetty", 8.0, 95.1, FRAC_PI_2, 28.0, 2.5),
];
/// Cabins on the quay: x, half width, half depth, eaves, colour, turf.
const ROW: [(f32, f32, f32, f32, u8, bool); 7] = [
    (-45.6, 3.7, 4.6, 2.75, 0, false), (-35.6, 3.3, 4.4, 2.6, 1, false), (-26.0, 3.6, 4.6, 2.8, 0, false),
    (-4.8, 3.6, 4.6, 4.9, 2, false), (5.0, 3.3, 4.3, 2.6, 0, false), (14.6, 3.5, 4.5, 2.75, 1, false), (24.6, 3.7, 4.6, 5.0, 0, false),
];
/// Houses on the shelf: place, turn, half width and depth, eaves, colour, turf.
const HILL: [(f32, f32, f32, f32, f32, f32, u8, bool); 7] = [
    (4.0, 151.0, 3.05, 3.7, 4.9, 4.9, 2, false), (26.0, 153.0, 3.3, 3.4, 4.6, 2.7, 1, true), (49.0, 158.0, 1.75, 4.2, 6.6, 4.4, 0, false),
    (-92.0, 141.0, 2.9, 3.5, 4.7, 2.7, 0, true), (-122.0, 133.0, 3.2, 3.8, 5.0, 4.9, 2, false), (-160.0, 141.0, 3.4, 3.4, 4.4, 2.6, 1, true), (36.0, -9.5, 0.35, 3.4, 4.4, 2.7, 2, false),
];
const SHEDS: [(f32, f32); 3] = [(-140.5, 110.0), (-147.5, 110.3), (-154.5, 110.0)];
/// Racks: from, turn, length, how many of its poles are full.
const RACKS: [(f32, f32, f32, f32, f32); 4] = [(-123.0, 104.0, 0.0, 17.0, 0.95), (-101.5, 104.0, -0.12, 17.0, 0.9), (-101.0, 113.4, -0.10, 17.0, 0.55), (-2.0, 179.0, -0.05, 20.0, 0.8)];
/// The brook behind the church, from its fall to the sea.
const BROOK: [(f32, f32); 10] = [(-50.0, 205.0), (-52.5, 196.0), (-58.0, 186.0), (-66.0, 177.0), (-64.0, 165.0), (-60.5, 153.0), (-60.0, 140.0), (-60.0, 128.0), (-56.0, 117.0), (-53.0, 108.5)];

/// High falls: from where, how wide above and below. The water finds its way down.
const FALLS: [(f32, f32, f32, f32); 4] = [(-120.0, -420.0, 5.0, 13.0), (130.0, -340.0, 3.0, 7.0), (370.0, -340.0, 3.0, 7.0), (250.0, 110.0, 2.6, 6.0)];
/// The same as lines, every few metres (`print_falls`): the rock is wet there.
const WET: [&[(f32, f32)]; 4] = include!("fjord_falls.in");

fn pts(l: &[(f32, f32)]) -> Vec<Vec2> {
    l.iter().map(|p| vec2(p.0, p.1)).collect()
}

fn paint_of(i: u8) -> [f32; 3] {
    [f::RED, f::OCHRE, f::WHITE][i as usize]
}

fn brook(p: Vec2) -> f32 {
    if p.x < -75.0 || p.x > -40.0 || p.y < 100.0 || p.y > 212.0 {
        return 99.0;
    }
    off_line(&BROOK.map(|p| vec2(p.0, p.1)), p)
}

/// Metres outside of the made ground at the start.
fn yard(p: Vec2) -> f32 {
    ((p.x - PAD.0).abs() - 9.5).max((p.y - PAD.1).abs() - 7.5)
}

/// Rock where it is grey, grass, moss and heath where anything grows.
fn soil(c: [f32; 3], steep: f32, p: Vec2) -> (u8, f32) {
    let green = smooth(5.0, 15.0, c[1] - (c[0] + c[2]) * 0.5 + 0.35 * (c[0] - c[2] - 12.0).max(0.0));
    if steep > 1.62 + 0.25 * noise2(p.x / 9.0, p.y / 9.0, 23.0) || green < 0.25 {
        (CLIFF, 1.0)
    } else {
        (GRASS, 0.30 + 0.65 * green * smooth(1.75, 1.2, steep))
    }
}

fn own(p: Vec2) -> Option<Own> {
    let n = |a: f32, k: f32| noise2(p.x / a, p.y / a, k);
    let d = yard(p) + 0.9 * n(2.1, 31.0) + 0.4 * n(0.7, 32.0);
    if d < 0.8 {
        // rubble and concrete, driven and walked on for years
        let v = 1.0 + 0.10 * n(3.3, 33.0) + 0.07 * n(0.9, 34.0);
        let moss = smooth(-1.6, 0.6, d) * smooth(-0.1, 0.4, n(1.6, 35.0));
        let c = [0, 1, 2].map(|i| mix([112.0, 109.0, 102.0][i] * v, [78.0, 82.0, 52.0][i], moss));
        return Some(Own { kind: ASPHALT, share: smooth(0.8, -0.6, d), col: c, much: 0.92 * smooth(0.8, 0.1, d), short: true });
    }
    // streaks of black rock beside the high falls
    let d = WET.iter().zip(FALLS).filter(|(l, _)| l.iter().any(|q| (q.0 - p.x).abs() < 24.0 && (q.1 - p.y).abs() < 24.0)).map(|(l, f)| off_line(&pts(l), p) - f.3 * 0.5).fold(f32::MAX, f32::min);
    let d = d + 1.6 * n(6.0, 37.0) + 0.7 * n(1.9, 38.0);
    if d < 5.0 {
        return Some(Own { kind: CLIFF, share: 1.0, col: [40.0, 43.0, 42.0], much: 0.85 * smooth(5.0, 0.5, d), short: d < 1.0 });
    }
    // turf where people go about between the racks
    let d = ((p.x + 105.0).abs() - 25.0).max((p.y - 109.0).abs() - 10.0) + 2.2 * n(4.5, 39.0) + 0.8 * n(1.4, 40.0);
    if d < 0.0 && n(3.1, 43.0) > -0.35 {
        let t = 0.5 + 0.5 * n(2.3, 44.0);
        return Some(Own { kind: GRASS, share: 0.55 + 0.35 * t, col: [mix(84.0, 70.0, t), mix(86.0, 88.0, t), mix(58.0, 52.0, t)], much: 0.85 * smooth(0.0, -1.5, d), short: false });
    }
    let d = brook(p) + 0.5 * n(1.3, 36.0);
    if d < 1.7 {
        return Some(Own { kind: CLIFF, share: 1.0, col: [66.0, 65.0, 60.0], much: 0.8 * smooth(1.7, 0.7, d), short: d < 1.2 });
    }
    None
}

fn dig(p: Vec2) -> f32 {
    0.55 * smooth(1.9, 0.5, brook(p))
}

fn spec() -> Spec {
    let flat = |x: f32, z: f32, yaw: f32, a: f32, b: f32, y: f32, rim: f32| Flat { x, z, yaw, a, b, y, rim, worn: 0.0 };
    let mut flats = vec![
        flat(PAD.0, PAD.1, 0.0, 9.0, 7.0, DECK - 0.03, 2.6),
        flat(CHURCH.0, CHURCH.1 + 2.0, 0.0, 6.0, 11.0, f32::NAN, 7.0),
        flat(LIGHT.0, LIGHT.1, 0.35, 3.6, 3.6, f32::NAN, 3.0),
        flat(-147.5, 110.0, 0.0, 11.5, 4.6, 1.25, 4.0),
    ];
    flats.extend(BRIDGE.map(|p| flat(p.0, p.1, 0.0, 3.5, 3.5, f32::NAN, 3.0)));
    flats.extend(HILL.map(|h| flat(h.0, h.1, h.2, h.3 + 0.9, h.4 + 1.3, f32::NAN, 5.0)));
    flats.extend(RACKS.map(|r| { let (s, c) = r.2.sin_cos(); flat(r.0 + c * r.3 * 0.5, r.1 - s * r.3 * 0.5, r.2, r.3 * 0.5 + 0.6, 3.4, f32::NAN, 7.0) }));
    let way = |l: &[(f32, f32)], w: f32| Way { line: pts(l), w, kind: GRAVEL, col: [104.0, 94.0, 80.0] };
    Spec {
        name: NAME,
        style: &FJORDS,
        sheet: 1,
        flats,
        ways: vec![
            way(&[(-15.2, 115.0), (-17.0, 121.0), (-5.0, 128.0), (-22.0, 136.0), (-10.0, 144.0), (-27.0, 150.0), (-34.0, 160.0), (-34.0, 165.0)], 0.75),
            way(&[(-54.0, 163.0), (-34.0, 160.0), (-12.0, 160.0), (10.0, 160.5), (30.0, 161.5), (43.0, 167.0), (66.0, 172.0)], 1.35),
            way(&[(-74.0, 101.0), (-84.0, 106.0), (-88.0, 120.0), (-100.0, 133.0), (-116.0, 140.0), (-140.0, 146.0), (-168.0, 150.0), (-240.0, 160.0)], 1.35),
            way(&[(25.0, -8.0), (32.0, -3.0), (42.0, -4.0), (49.0, -7.0)], 0.6),
        ],
        crags: 0.8,
        crag_at: |p| smooth(20.0, 40.0, p.distance(vec2(30.0, -8.0))).max(0.35),
        treads: 0.0,
        pools: vec![[-78.0, 104.0, 1.8, 0.9, 0.5]],
        rubble: vec![],
        clear: WET.iter().zip(FALLS).flat_map(|(l, f)| l.iter().map(move |p| [p.0, p.1, f.3 * 0.5 + 3.0])).chain([[PAD.0, PAD.1, 14.0], [CHURCH.0, CHURCH.1, 19.0], [30.0, -8.0, 45.0], [-15.0, 122.0, 9.0], [8.0, 180.0, 13.0]]).collect(),
        stones: (0.05, [0.44, 0.43, 0.41]),
        kind: soil,
        own,
        dig,
        cap: |_| f32::MAX,
        firs: 0.0,
        grass: true,
        sharp: (v3(-104.0, -3.0, -38.0), v3(106.0, 42.0, 186.0)),
        around: [[0.13, 0.15, 0.08], [0.22, 0.23, 0.14], [0.31, 0.31, 0.30]],
        bare: 260.0,
        lakes: vec![[0.0, -14400.0, -14400.0, 14400.0, 14400.0]],
    }
}

pub(super) fn plan() -> Plan {
    let water = vec![(v3(0.0, -0.5, 0.0), v3(2.0 * HALF, 1.0, 2.0 * HALF), Color::new(0.020, 0.125, 0.150, 1.0))];
    super::scape::plan(make(), water, (vec2(PAD.0, PAD.1), HEADING))
}

/// Corners and triangles of all of it, a little more than there are.
const ROOM: (usize, usize) = (3_600_000, 2_100_000);

pub(super) fn make() -> (Vec<f32>, Scene) {
    let mut d = data(NAME);
    let mut s = spec();
    let g = ground(&mut d, &mut s);
    let jobs: Vec<usize> = (0..11).collect();
    let mut kit = Kit::new().gather(ROOM, &jobs, |job| {
        let mut k = Kit::new();
        match job {
            0 => quays(&mut k, &g),
            1..=3 => village(&mut k, &g, *job - 1),
            4 => racks(&mut k, &g),
            5 => churchyard(&mut k, &g),
            6 => island(&mut k, &g),
            7 => afloat(&mut k),
            8 => waters(&mut k, &g),
            9 => small(&mut k, &g),
            _ => arch(&mut k, &g),
        }
        k
    });
    kit.sheet = 1;
    stones(&mut kit, &g, &s);
    woods(&mut kit, ROOM, &g, &d, &s);
    kit.end();
    scene(kit, g, &s)
}

fn quays(k: &mut Kit, g: &Ground) {
    for (i, (name, x, z, yaw, l, w)) in DECKS.into_iter().enumerate() {
        k.thing(name, Kind::Stands, &["quay", "boulder"]);
        // (no two lie at the same height)
        k.place(v3(x, DECK - 0.018 * (i % 4) as f32, z), yaw);
        let at = k.at;
        f::quay(k, l, w, &|x, z| { let p = at.transform_point3(v3(x, 0.0, z)); g.at(p.x, p.z) - DECK }, 10 + i as i32);
        if i == 0 || i == 4 {
            f::fenders(k, l, -w * 0.5, 30 + i as i32);
        }
    }
    k.thing("slabs", Kind::Stands, &["quay", "boulder"]);
    k.place(v3(PAD.0, DECK + 0.05, PAD.1), 0.0);
    f::paving(k, 8.4, 6.6);
    // big stones hold the made ground
    let line = resample(&pts(&[(-56.0, 104.0), (-55.2, 101.4), (-55.2, 94.0), (-56.5, 88.6), (-65.0, 88.0), (-73.6, 88.8), (-74.6, 95.0), (-74.4, 103.0)]), 1.35);
    for (i, p) in line.iter().enumerate() {
        for row in 0..3 {
            let n = i as i32 * 3 + row;
            let d = |c: i32| dice(8100 + n, c);
            let o = (*p - vec2(PAD.0, PAD.1)).normalize();
            let e = 0.62 + 0.42 * d(1);
            let q = *p + o * (row as f32 * 1.15 + 0.5 * d(2)) + vec2(d(3) - 0.5, d(4) - 0.5) * 0.6;
            if q.x > -54.9 && q.y > 94.5 {
                continue;
            }
            let y = (DECK - 0.55 - 1.05 * row as f32 + 0.4 * d(5)).min(g.at(q.x, q.y) + 0.35 * e);
            k.thing(format!("boulder of the yard {n}"), Kind::Stands, &["boulder", "quay"]);
            k.place(Vec3::ZERO, 0.0);
            let t = 0.80 + 0.3 * d(6);
            let at = Affine3A::from_scale_rotation_translation(v3(1.0, 0.8 + 0.3 * d(7), 1.0) * e, Quat::from_rotation_y(d(8) * TAU) * Quat::from_rotation_x((d(9) - 0.5) * 0.9), v3(q.x, y - 0.4 * e, q.y));
            parts::prop(k, if d(10) < 0.5 { "boulder_a" } else { "boulder_b" }, at, [0.34 * t, 0.43 * t, 0.55 * t]);
        }
    }
}
use macroquad::math::Affine3A;

fn village(k: &mut Kit, g: &Ground, part: usize) {
    for (i, (x, a, b, eaves, col, sod)) in ROW.into_iter().enumerate().filter(|(i, _)| i % 3 == part) {
        k.thing(format!("house {i}"), Kind::Held, &["quay"]);
        k.place(v3(x, DECK, 105.9 + 0.25 * dice(i as i32, 7)), PI);
        let t = 0.88 + 0.22 * dice(i as i32, 8);
        f::cabin(k, &Cabin { a, b, eaves, col: tone(paint_of(col), t), turf: sod, seed: 500 + i as i32 }, -0.12);
        k.paint(M::Plank, [0.3; 3]);
        f::under(k, (-a - 0.3, a + 0.3), (-b - 0.3, b + 0.7), -0.021);
        f::under(k, (-a - 0.3, a + 0.3), (-b - 0.3, b + 0.7), -0.023);
    }
    for (i, (x, z, yaw, a, b, eaves, col, sod)) in HILL.into_iter().enumerate().filter(|(i, _)| i % 3 == part) {
        k.thing(format!("house on the hill {i}"), Kind::Stands, &[]);
        k.place(v3(x, g.at(x, z) + 0.18, z), yaw);
        let t = 0.88 + 0.22 * dice(i as i32, 9);
        f::cabin(k, &Cabin { a, b, eaves, col: tone(paint_of(col), t), turf: sod, seed: 540 + i as i32 }, -1.4);
    }
    if part == 0 {
        k.thing("hall", Kind::Held, &["quay"]);
        k.place(v3(HALL.0, DECK - 0.04, HALL.1), -FRAC_PI_2);
        f::fish_hall(k, 71);
        k.paint(M::Plank, [0.3; 3]);
        f::under(k, (-5.9, 5.9), (-10.95, 10.95), 0.019);
        f::under(k, (-5.9, 5.9), (-10.95, 10.95), 0.017);
        for (i, (x, z)) in SHEDS.into_iter().enumerate() {
            k.thing(format!("house for a boat {i}"), Kind::Stands, &[]);
            k.place(v3(x, 1.27, z), PI + 0.06 * (dice(i as i32, 10) - 0.5));
            f::boathouse(k, 80 + i as i32);
        }
    }
}

fn racks(k: &mut Kit, g: &Ground) {
    for (i, (x, z, yaw, l, full)) in RACKS.into_iter().enumerate() {
        k.thing(format!("rack {i}"), Kind::Stands, &[]);
        k.place(v3(x, g.at(x, z), z), yaw);
        let (at, y) = (k.at, g.at(x, z));
        f::rack(k, l, &|x, z| { let p = at.transform_point3(v3(x, 0.0, z)); g.at(p.x, p.z) - y }, full, 90 + i as i32);
    }
}

fn churchyard(k: &mut Kit, g: &Ground) {
    k.thing("church", Kind::Stands, &[]);
    let y = g.at(CHURCH.0, CHURCH.1) + 0.25;
    k.place(v3(CHURCH.0, y, CHURCH.1), PI);
    f::church(k, -1.6);
    let up = |x: f32, z: f32| g.at(x, z);
    let col = [0.42, 0.42, 0.40];
    for (i, l) in [&[(-35.6, 163.2), (-45.5, 163.0), (-47.4, 176.0), (-45.0, 191.0)][..], &[(-32.4, 163.2), (-21.0, 163.4), (-20.0, 178.0), (-21.5, 191.0)]].into_iter().enumerate() {
        k.thing(format!("wall of the churchyard {i}"), Kind::Stands, &[]);
        k.place(Vec3::ZERO, 0.0);
        house::dry_wall(k, &pts(l), &up, 0.85, col, 5.0 + i as f32);
    }
    let mut done: Vec<Vec2> = Vec::new();
    for i in 0..60 {
        let d = |c: i32| dice(8300 + i, c);
        let side = if d(1) < 0.5 { -1.0 } else { 1.0 };
        let p = vec2(CHURCH.0 + side * mix(6.6, 10.6, d(2)), mix(166.0, 189.0, (d(3) * 9.0).floor() / 9.0) + 0.3 * d(4));
        if done.iter().any(|q| q.distance(p) < 1.5) || done.len() > 22 {
            continue;
        }
        done.push(p);
        k.thing(format!("grave {i}"), Kind::Stands, &[]);
        k.place(v3(p.x, g.at(p.x, p.y), p.y), PI + 0.15 * (d(5) - 0.5));
        f::graves(k, i);
    }
    // a line of poles along the shelf
    k.thing("wires", Kind::Stands, &[]);
    k.place(Vec3::ZERO, 0.0);
    let feet: Vec<Vec3> = [(-112.0, 147.0), (-80.0, 157.0), (-49.5, 159.5), (-17.0, 157.0), (14.5, 163.5), (37.0, 166.0), (68.0, 175.5)].iter().map(|p| v3(p.0, g.at(p.0, p.1), p.1)).collect();
    crate::look::ranch::poles(k, &feet);
}

fn island(k: &mut Kit, g: &Ground) {
    k.thing("light", Kind::Stands, &[]);
    k.place(v3(LIGHT.0, g.at(LIGHT.0, LIGHT.1) + 0.05, LIGHT.1), 0.35);
    f::beacon(k, -2.2);
    k.thing("bridge", Kind::Stands, &[]);
    let [mut a, mut b] = BRIDGE.map(|p| v3(p.0, g.at(p.0, p.1) + 0.12, p.1));
    // (it hangs through: its ends stand on piers, clear of the edge)
    a.y += 0.8;
    b.y += 1.0;
    k.place(Vec3::ZERO, 0.0);
    f::hanging(k, a, b, [a.y - 2.0, b.y - 2.0]);
}

fn arch(k: &mut Kit, g: &Ground) {
    k.thing("arch", Kind::Stands, &["bridge"]);
    k.place(Vec3::ZERO, 0.0);
    let [a, b] = ARCH.map(|p| v3(p.0, g.at(p.0, p.1).min(1.0) - 5.0, p.1));
    f::arch(k, a, b, 14.2, 5.4, 9.5, 3);
}

fn afloat(k: &mut Kit) {
    const BLUE: [f32; 3] = [0.17, 0.27, 0.36];
    const GREEN: [f32; 3] = [0.16, 0.27, 0.22];
    for (i, (x, z, yaw, l, col)) in [(49.0, 87.6, 0.02, 14.0, BLUE), (-26.3, 76.0, FRAC_PI_2, 12.0, f::WHITE), (-33.4, 84.5, -FRAC_PI_2, 9.0, GREEN), (11.6, 79.0, FRAC_PI_2, 10.0, f::WHITE), (-104.0, 58.0, 0.7, 11.0, tone(f::RED, 1.1)), (-31.0, 55.4, 0.05, 11.0, BLUE)].into_iter().enumerate() {
        k.thing(format!("cutter {i}"), Kind::Floats, &[]);
        k.place(v3(x, 0.0, z), yaw);
        k.within(Affine3A::from_rotation_x(0.05 * (dice(i as i32, 11) - 0.5)), |k| f::cutter(k, l, col, 20 + i as i32));
    }
    for (i, (x, z, yaw)) in [(5.4, 88.0, 1.62), (5.3, 80.5, 1.5), (5.5, 73.0, -1.5), (-46.0, 93.2, 0.1), (-20.0, 93.0, 3.1), (-41.8, 63.6, 1.9), (-128.0, 88.0, 0.6), (30.0, 92.6, 0.05), (26.0, 13.6, 0.4)].into_iter().enumerate() {
        k.thing(format!("boat {i}"), Kind::Floats, &[]);
        k.place(v3(x, 0.02, z), yaw);
        house::boat(k, [[0.70, 0.69, 0.64], [0.20, 0.31, 0.33], [0.42, 0.12, 0.08], [0.60, 0.42, 0.20]][i % 4]);
    }
    for (i, (x, z)) in [(-168.0, 26.0), (-192.0, 34.0), (-178.0, 4.0)].into_iter().enumerate() {
        k.thing(format!("pen {i}"), Kind::Floats, &[]);
        k.place(v3(x, 0.0, z), 0.0);
        f::pen(k, 9.0);
    }
    for (i, (x, z)) in [(-60.0, 40.0), (-150.0, 60.0), (30.0, 40.0), (-88.0, 12.0), (100.0, 20.0)].into_iter().enumerate() {
        k.thing(format!("buoy {i}"), Kind::Floats, &[]);
        k.place(v3(x, -0.25, z), 0.0);
        k.paint(M::Plaster, [0.62, 0.22, 0.06]);
        k.lathe(Vec3::ZERO, Vec3::Y, &[(0.0, 0.0), (0.42, 0.18), (0.52, 0.5), (0.40, 0.85), (0.12, 1.0), (0.10, 1.2), (0.0, 1.2)], 14);
    }
}

/// Down from a place as water runs, to the sea.
fn descent(g: &Ground, from: Vec2, most: f32) -> Vec<Vec2> {
    let mut l = vec![from];
    let (mut p, mut v) = (from, Vec2::ZERO);
    for _ in 0..400 {
        let e = 5.0;
        let d = vec2(g.at(p.x - e, p.y) - g.at(p.x + e, p.y), g.at(p.x, p.y - e) - g.at(p.x, p.y + e)).normalize_or_zero();
        v = (v * 0.6 + d).normalize_or_zero();
        p += v * 1.5;
        l.push(p);
        if g.at(p.x, p.y) < -0.4 || p.abs().max_element() > most {
            break;
        }
    }
    l
}

fn waters(k: &mut Kit, g: &Ground) {
    let up = |x: f32, z: f32| g.at(x, z).max(-0.1);
    k.thing("brook", Kind::Grows, &[]);
    k.place(Vec3::ZERO, 0.0);
    f::falls(k, &resample(&pts(&BROOK), 1.0), &|t| 2.6 - 0.8 * smooth(0.0, 0.25, t), 0.0, &up);
    // over the great wall, the headland, and from the shelf in the west
    for (i, (x, z, w0, w1)) in FALLS.into_iter().enumerate() {
        k.thing(format!("fall {i}"), Kind::Grows, &[]);
        k.place(Vec3::ZERO, 0.0);
        let l = resample(&descent(g, vec2(x, z), HALF - 4.0), 0.75);
        f::falls(k, &l, &|t| mix(w0, w1, t), 1.3, &up);
    }
}

/// Lamps, and what lies about on the quays and behind the houses.
fn small(k: &mut Kit, g: &Ground) {
    let on = |x: f32, z: f32| {
        DECKS.iter().enumerate().filter(|(_, d)| { let (s, c) = d.3.sin_cos(); let (u, w) = (x - d.1, z - d.2); let (u, w) = (u * c - w * s, u * s + w * c); u > 0.0 && u < d.4 && w.abs() < d.5 * 0.5 }).map(|(i, _)| DECK - 0.018 * (i % 4) as f32 - 0.012).fold(if yard(vec2(x, z)) < -1.0 { DECK + 0.035 } else { g.at(x, z) }, f32::max)
    };
    for (i, (x, z, yaw)) in [(-53.6, 95.5, -FRAC_PI_2), (-41.0, 95.5, -FRAC_PI_2), (-19.0, 95.5, -FRAC_PI_2), (-7.5, 95.5, -FRAC_PI_2), (18.0, 95.5, -FRAC_PI_2), (32.5, 95.5, -FRAC_PI_2), (-31.1, 70.0, 0.0), (-39.6, 61.6, 0.0), (-20.4, 61.6, PI), (7.0, 68.0, 0.0), (-73.0, 103.0, 0.6), (-13.8, 113.5, PI), (-36.8, 161.8, -0.4), (18.0, 158.6, FRAC_PI_2), (45.0, -2.0, 2.0), (35.2, 94.0, -FRAC_PI_2), (59.0, 95.2, FRAC_PI_2), (59.0, 101.2, FRAC_PI_2), (116.5, 66.5, 2.6)].into_iter().enumerate() {
        k.thing(format!("lamp {i}"), if on(x, z) > g.at(x, z) + 0.05 { Kind::Held } else { Kind::Stands }, &["quay", "boulder", "slabs"]);
        k.place(v3(x, on(x, z), z), yaw + PI * (yaw == -FRAC_PI_2) as u8 as f32 * 0.0);
        f::quay_lamp(k, 3.5);
    }
    let spots = [(-52.6, 100.2, 1), (-49.6, 100.0, 3), (-40.4, 100.1, 0), (-31.0, 100.2, 2), (-21.0, 100.1, 0), (-10.4, 100.2, 4), (0.4, 100.1, 5), (9.8, 100.2, 2), (19.8, 100.1, 0), (30.0, 101.6, 3), (29.6, 104.6, 1), (29.7, 107.8, 0), (-37.0, 61.3, 0), (-23.0, 61.3, 3), (-27.0, 60.9, 4), (-71.5, 91.5, 3), (-69.0, 91.6, 0), (-58.0, 91.2, 2), (-72.6, 97.0, 5), (-58.2, 103.0, 4), (43.0, 94.6, 0), (43.0, 101.4, 1), (53.5, 101.5, 0), (52.0, 94.4, 2), (-19.4, 108.0, 1), (-9.6, 109.8, 5), (-106.0, 108.6, 0), (-100.0, 99.2, 5), (-150.8, 105.2, 3), (-143.5, 105.0, 4), (30.0, 146.0, 1), (43.0, 151.0, 0), (31.0, -4.5, 1)];
    for (i, (x, z, what)) in spots.into_iter().enumerate() {
        k.thing(format!("gear {i}"), if on(x, z) > g.at(x, z) + 0.05 { Kind::Held } else { Kind::Stands }, &["quay", "slabs", "hall"]);
        k.place(v3(x, on(x, z), z), 0.5 * (dice(i as i32, 12) - 0.5));
        f::gear(k, what, 300 + i as i32);
    }
}

fn stones(k: &mut Kit, g: &Ground, s: &Spec) {
    let grey = [0.36, 0.45, 0.57];
    boulders(k, g, s, 26, (-15.0, 116.0, 48.0), (0.35, 1.3), grey, 1);
    boulders(k, g, s, 22, (-110.0, 112.0, 40.0), (0.4, 1.6), grey, 2);
    boulders(k, g, s, 14, (30.0, -8.0, 34.0), (0.35, 1.2), grey, 3);
    boulders(k, g, s, 80, (52.0, 172.0, 68.0), (0.5, 2.8), grey, 4);
    boulders(k, g, s, 34, (-190.0, 128.0, 38.0), (0.4, 2.4), grey, 6);
    boulders(k, g, s, 30, (120.0, 100.0, 60.0), (0.5, 2.2), grey, 5);
}

#[test]
#[ignore]
fn bake_fjord() {
    crate::look::shade::bake(&make().1, &std::env::var("LIGHT").expect("LIGHT: where to write"));
}

/// Where the courses go (route.rs finds the way between these places).
#[cfg(test)]
pub fn routes(g: &dyn Fn(f32, f32) -> f32) -> (Vec<super::route::Route>, f32, Option<f32>, &'static str) {
    let m = |x: f32, z: f32, h: f32| v3(x, g(x, z).max(0.0) + h, z);
    let a = |x: f32, z: f32, y: f32| v3(x, y, z);
    let run = |l: &[&[Vec3]]| std::iter::once(a(PAD.0 + 0.5, PAD.1 - 6.0, 5.6)).chain(l.iter().flat_map(|l| l.iter().copied())).collect::<Vec<_>>();
    let back = |l: &[Vec3]| l.iter().rev().copied().collect::<Vec<_>>();
    let jetty = [a(-47.0, 66.0, 4.0), a(-30.0, 50.0, 3.6)];
    // from the harbour out, from the sea to the village, from the quay to the arch
    let bridge = [a(66.0, 41.0, 3.4), a(80.0, 28.5, 3.2), a(94.0, 16.0, 3.6)];
    let arch = [a(102.0, 52.0, 5.2), a(91.5, 63.5, 4.6), a(81.0, 75.0, 5.0)];
    let hall = [a(66.0, HALL.1, 5.2), a(59.5, HALL.1, 4.6), a(36.5, HALL.1, 4.6), a(30.0, 97.6, 5.0)];
    let quay = [a(9.0, 97.8, 5.6), a(-20.0, 97.8, 5.6), a(-46.0, 97.6, 5.6)];
    let light = [m(3.0, -30.0, 5.0), a(20.0, -45.0, 6.0), a(50.0, -40.0, 6.0), m(52.0, 10.0, 6.0)];
    let racks = [m(-127.0, 109.0, 3.2), m(-105.0, 108.9, 3.2), m(-84.0, 109.6, 3.6)];
    let church = [m(-15.0, 163.0, 5.0), m(-14.0, 185.0, 5.0), m(-34.0, 194.0, 11.0), m(-53.0, 186.0, 7.0), m(-53.0, 165.0, 5.0)];
    let brook = [m(-52.0, 190.0, 9.0), m(-62.0, 180.0, 5.0), m(-64.0, 165.0, 6.0), m(-60.5, 150.0, 5.0), m(-60.0, 133.0, 5.0), m(-57.0, 118.0, 5.0)];
    let shelf = [m(-110.0, 137.0, 4.0), m(-78.0, 150.0, 4.6), m(-47.0, 157.0, 5.0), m(-12.0, 156.0, 4.6), m(14.0, 158.0, 4.6), m(40.0, 163.0, 8.0)];
    let pens = [a(-150.0, 14.0, 4.0), a(-178.0, 20.0, 4.0), a(-207.0, 18.0, 4.0), a(-205.0, 52.0, 4.0), a(-172.0, 48.0, 4.0)];
    let home = [a(-60.0, 70.0, 5.0)];
    let list: Vec<(&str, Vec<Vec3>)> = vec![
        ("HarbourLap", run(&[&jetty, &[a(8.0, 50.0, 3.6)], &bridge, &[a(112.0, 28.0, 5.0)], &arch, &hall, &quay])),
        ("Stormfjord", run(&[&[a(-92.0, 62.0, 4.0), a(-140.0, 46.0, 4.0), a(-178.0, 20.0, 4.0), a(-150.0, -16.0, 5.0), a(-60.0, -40.0, 4.6)], &light[..3], &back(&bridge)[..], &[a(36.0, 62.0, 4.0), a(-8.0, 56.0, 4.0)], &home])),
        ("ChurchBells", run(&[&[a(-92.0, 80.0, 5.0), m(-82.0, 118.0, 5.0)], &shelf[1..2], &back(&church)[..], &shelf[4..], &[m(66.0, 150.0, 6.0), a(74.0, 104.0, 7.0)], &hall, &quay])),
        ("WallOfWater", run(&[&[a(-72.0, 20.0, 5.0), a(-86.0, -60.0, 5.0), a(-98.0, -150.0, 5.0), a(-134.0, -240.0, 8.0), a(-108.0, -274.0, 13.0), a(-66.0, -250.0, 9.0), a(0.0, -190.0, 5.0), a(26.0, -110.0, 5.0)], &light[1..2], &light[..1], &[a(-24.0, 6.0, 4.4), a(-58.0, 46.0, 4.6)], &home])),
        ("ThroughTheArch", run(&[&jetty[1..], &[a(20.0, 66.0, 4.0), a(62.0, 84.0, 5.0)], &back(&arch)[..], &[a(118.0, 34.0, 5.0)]])),
        ("HallOfNets", run(&[&[a(-46.0, 86.0, 4.6), a(-8.0, 62.0, 4.4), a(30.0, 84.0, 4.6), a(28.0, 97.6, 5.0)], &back(&hall)[1..], &[a(74.0, 84.0, 5.0), a(52.0, 70.0, 4.0), a(24.0, 76.0, 4.0)]])),
        ("KeepersRound", run(&[&[a(-40.0, 40.0, 4.0), a(-12.0, 8.0, 4.4)], &light, &[a(30.0, 34.0, 5.0)]])),
        ("UnderTheRopes", run(&[&jetty[1..], &[a(22.0, 56.0, 3.8)], &bridge, &[a(84.0, -2.0, 4.0), a(62.0, 6.0, 3.6), a(58.0, 24.0, 4.0)]])),
        ("StockfishRow", run(&[&[a(-82.0, 78.0, 4.6), a(-118.0, 82.0, 4.6), a(-138.0, 92.0, 4.4)], &racks, &home])),
        ("DownTheBrook", run(&[&[a(-92.0, 84.0, 6.0), m(-82.0, 130.0, 8.0), m(-48.0, 157.0, 8.0), m(-43.0, 182.0, 8.0)], &brook, &[a(-50.0, 86.0, 5.0)]])),
        ("ShelfRoad", run(&[&[a(-96.0, 86.0, 5.0), m(-112.0, 124.0, 10.0)], &shelf])),
        ("BoathouseBay", run(&[&[a(-96.0, 74.0, 4.0), a(-126.0, 78.0, 3.6), a(-147.0, 94.0, 3.6), a(-172.0, 86.0, 3.6), a(-160.0, 62.0, 3.6), a(-124.0, 56.0, 3.6), a(-86.0, 62.0, 4.0)]])),
        ("SkerrySlalom", run(&[&[a(-78.0, 50.0, 3.6), a(-94.0, 32.0, 3.6), a(-120.0, 10.0, 4.0), a(-84.0, -8.0, 3.6), a(-48.0, -14.0, 3.6), a(-28.0, -8.0, 3.6), a(-10.0, -40.0, 3.6), a(24.0, -48.0, 4.0)]])),
        ("PenPatrol", run(&[&[a(-100.0, 52.0, 4.0)], &pens, &[a(-130.0, 62.0, 4.0)]])),
        ("HeadlandFalls", run(&[&[a(-30.0, 52.0, 4.0), a(36.0, 58.0, 4.0)], &bridge, &[a(130.0, 20.0, 5.0), a(178.0, 28.0, 5.0), a(214.0, 58.0, 9.0), a(222.0, 40.0, 8.0), a(180.0, 8.0, 5.0)]])),
        ("PaintedRow", run(&[&[a(-50.0, 86.0, 5.0)], &back(&quay)[..], &[a(32.0, 98.0, 5.8), a(32.2, 111.0, 6.4), m(26.0, 120.0, 6.5), m(6.0, 125.0, 6.5), m(-22.0, 124.0, 6.0), m(-48.0, 124.0, 5.0)]])),
    ];
    (list, 13.0, Some(0.0), "src/places/fjord_courses.in")
}

#[cfg(test)]
pub fn probes() -> (Vec<(Vec3, Vec3)>, Vec<Vec3>) {
    let open = vec![
        // through the arch, through the fish hall, below and above the hanging bridge,
        // along the racks, past the cabins, into a shed for boats
        (v3(103.0, 5.0, 50.5), v3(80.0, 5.0, 76.5)),
        (v3(32.0, 4.8, HALL.1), v3(66.0, 4.8, HALL.1)),
        (v3(68.0, 3.2, 39.0), v3(92.0, 3.2, 18.0)),
        (v3(-127.0, 9.0, 109.0), v3(-84.0, 9.0, 109.4)),
        (v3(26.0, 5.4, 97.6), v3(-50.0, 5.4, 97.6)),
        (v3(SHEDS[1].0, 2.9, 98.0), v3(SHEDS[1].0, 2.9, SHEDS[1].1)),
    ];
    // rock of the arch, the pier of the bridge, below the church
    (open, vec![v3(91.5, 13.0, 63.5), v3(49.0, 7.0, -7.0), v3(CHURCH.0, 10.0, CHURCH.1)])
}

/// The ways of the high falls, for `FALLS`.
#[test]
#[ignore]
fn print_falls() {
    let mut d = data(NAME);
    let g = ground(&mut d, &mut spec());
    for (x, z, ..) in FALLS {
        let l = descent(&g, vec2(x, z), HALF - 4.0);
        println!("FALL &{:?},", l.iter().enumerate().filter(|(i, _)| i % 4 == 0 || i + 1 == l.len()).map(|(_, p)| (p.x.round(), p.y.round())).collect::<Vec<_>>());
    }
}

/// What takes place below something is open: every solid thing has as many
/// ceilings as roofs over any spot under it (`Tris::inside` counts them).
#[test]
fn all_is_closed_from_below() {
    let (_, s) = make();
    let k = &s.kit;
    let mut bad = Vec::new();
    // (what stands on the ground may be open there)
    for t in k.things.iter().filter(|t| t.name == "hall" || t.name.starts_with("cutter") || t.name.starts_with("house") && t.kind == Kind::Held) {
        let tris: Vec<[Vec3; 3]> = k.t[t.from..t.to].iter().filter(|q| q.solid).map(|q| q.i.map(|i| k.v[i as usize].position)).collect();
        let (lo, hi) = tris.iter().flatten().fold((Vec3::MAX, Vec3::MIN), |b, p| (b.0.min(*p), b.1.max(*p)));
        let (mut n, mut off, mut spot) = (0, 0, Vec3::ZERO);
        let e = 0.23f32.max((hi - lo).x.max((hi - lo).z) / 150.0);
        let mut x = lo.x + 0.1137;
        while x < hi.x {
            let mut z = lo.z + 0.0931;
            while z < hi.z {
                let mut sum = 0i32;
                for [a, b, c] in tris.iter().filter(|q| q.iter().any(|p| p.x >= x) && q.iter().any(|p| p.x <= x) && q.iter().any(|p| p.z >= z) && q.iter().any(|p| p.z <= z)) {
                    let h = |p: &Vec3, q: &Vec3| (q.x - p.x) * (z - p.z) - (q.z - p.z) * (x - p.x);
                    let (u, v, w) = (h(b, c), h(c, a), h(a, b));
                    if u > 0.0 && v > 0.0 && w > 0.0 {
                        sum -= 1;
                    } else if u < 0.0 && v < 0.0 && w < 0.0 {
                        sum += 1;
                    }
                }
                n += 1;
                if sum > 0 {
                    off += 1;
                    spot = v3(x, lo.y, z);
                }
                z += e;
            }
            x += e;
        }
        // (a rail stands out over the side of a boat)
        if off * if t.kind == Kind::Floats { 10 } else { 200 } > n {
            bad.push(format!("{}: {off} of {n} columns, as at {spot:.2}", t.name));
        }
    }
    assert!(bad.is_empty(), "{} open:\n{}", bad.len(), bad.join("\n"));
}

/// Nothing clips, floats or flickers.
#[test]
fn built_well() {
    let (_, s) = make();
    // (its depth along the sun is stored in a byte)
    let deep = (super::sun(NAME).unwrap().normalize().abs() * (s.sharp.1 - s.sharp.0)).element_sum();
    assert!(deep < 250.0, "{deep} m");
    let f = crate::look::check::faults(&s.kit, |x, z| s.ground.at(x, z));
    assert!(f.is_empty(), "{} faults:\n{}", f.len(), f.join("\n"));
}

/// Clouds and spray are only drawn on ground, rock, boulders, water that falls and plants
/// (`high` in look.rs): what is built has to stand below the clouds
/// (light/mist.glsl) and away from the high falls.
#[test]
fn what_is_built_is_below_the_clouds() {
    let (_, s) = make();
    let k = &s.kit;
    for t in k.t.iter().filter(|t| !matches!(t.mat, M::Rock | M::Brick | M::Plants | M::Props)) {
        let p = k.v[t.i[0] as usize].position;
        let foot = [(-113.0, -303.0, 26.0), (137.0, -325.0, 15.0), (334.0, -265.0, 14.0), (223.0, 74.0, 14.0)].iter().any(|f| vec2(p.x - f.0, p.z - f.1).length() < 2.0 * f.2);
        // (from 45 m on there are a few wisps; the spire of the church and the poles above it have none)
        assert!(p.y < 70.0 && !foot, "{:?} at {p}", t.mat as u8);
    }
}
