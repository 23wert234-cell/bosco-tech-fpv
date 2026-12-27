//! An iron mine that was given up: its pit is a lake by now, the red flat
//! above it still has the headframe, the winder, the bins and a trestle of
//! timber out over the edge. The ground is surveyed (open data of USGS,
//! tools/look_fetch_us.py, tools/look_land.py, docs/PLACES.md); what stands on
//! it is made up.
use super::scape::*;
use super::*;
use crate::look::cement::{self as c, Storeys};
use crate::look::iron::{self, Hall, Side};
use crate::look::kit::{v3, Kind, Kit, Mat as M};
use crate::look::mine::{self as h, tone};
use crate::look::parts::{self, dice, fir, tree};
use crate::look::{Ground, Scene, GRASS, GRAVEL, LODES, CLIFF};
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use std::f32::consts::FRAC_PI_2;

const NAME: &str = "RedLode";

pub const COURSES: &[Course] = &include!("lode_courses.in");

/// Middle of the works; u runs along the pit to the east, w to the south.
const MID: Vec2 = Vec2::new(-135.0, -75.0);
const TURN: f32 = 0.20;
/// The flat lies this high above the lake.
const FLAT: f32 = 34.6;

const SHAFT: (f32, f32) = (0.0, -22.0);
const WINDER: Hall = Hall { a: 8.0, bays: 5, bay: 6.2, eaves: 7.4, ridge: 10.8, sides: [Side::Wall, Side::Wall], torn: 0.22, cross: true, seed: 21 };
const WIND: (f32, f32) = (0.0, 44.0);
const CRUSH: (f32, f32) = (-36.0, -26.0);
const HEAP: (f32, f32) = (-40.0, 20.0);
const BINS: (f32, f32) = (36.0, -58.0);
const TANK: (f32, f32, f32) = (44.0, 6.0, 13.0);
const DRY: (f32, f32) = (42.0, 47.0);
const PAD: (f32, f32) = (-4.0, 78.0);
/// The trestle, on the map: x, where it starts, how long it is, its rails.
const JETTY: (f32, f32, f32, f32) = (-82.0, 102.0, 83.6, 37.2);
/// The shovel at the edge of the pit, and its lorry.
const SHOVEL: (f32, f32) = (-138.0, 122.0);

fn at(u: f32, w: f32) -> Vec2 {
    let (s, c) = TURN.sin_cos();
    MID + vec2(u * c + w * s, w * c - u * s)
}

fn v(u: f32, w: f32, y: f32) -> Vec3 {
    let p = at(u, w);
    v3(p.x, y, p.y)
}

/// u and w of a place on the map.
fn uw(p: Vec2) -> Vec2 {
    let (s, c) = TURN.sin_cos();
    let p = p - MID;
    vec2(p.x * c - p.y * s, p.x * s + p.y * c)
}

/// Metres outside of a box around c.
fn off(q: Vec2, c: (f32, f32), a: f32, b: f32) -> f32 {
    ((q.x - c.0).abs() - a).max((q.y - c.1).abs() - b)
}

/// What nobody fetched: u, w, what, turn.
const SCRAP: [(f32, f32, usize, f32); 14] = [
    (13.0, 22.0, 0, 0.4), (-16.0, 30.0, 1, 1.2), (22.0, -36.0, 2, 0.2), (-27.0, -51.0, 0, 1.4), (-52.0, -44.0, 2, 0.8), (31.0, 27.0, 1, 2.4), (62.0, -34.0, 0, 0.1), (-20.0, -6.0, 2, 1.7),
    (8.0, 74.0, 2, 0.6), (62.0, 36.0, 0, 1.5), (-62.0, -22.0, 1, 0.3), (30.0, -14.0, 3, 0.6), (-24.0, 60.0, 0, 0.9), (14.5, 27.0, 2, 1.3),
];
const LOGS: [(f32, f32, f32); 5] = [(-20.0, -34.0, 0.2), (-19.0, -37.4, 0.1), (16.0, 8.0, 1.5), (-58.0, 58.0, 0.7), (63.0, 22.0, 1.4)];

/// Where water stands: middle, half sizes.
const PUDDLES: [(f32, f32, f32, f32); 13] = [
    (13.0, -6.0, 3.6, 1.8), (-17.0, 12.0, 1.4, 3.8), (-10.0, 24.0, 2.8, 1.4), (22.0, 16.0, 1.6, 3.4), (-20.0, -56.0, 3.4, 1.5), (46.0, 5.0, 3.4, 2.4), (38.0, 0.6, 2.2, 1.3), (4.0, 66.0, 4.0, 1.2),
    (58.0, -20.0, 2.8, 1.8), (-58.0, -4.0, 1.4, 3.0), (17.0, 70.0, 2.4, 1.1), (-22.0, 46.0, 1.5, 2.9), (-49.0, -58.0, 3.0, 1.6),
];

/// Metres to the nearest building, about.
fn built(q: Vec2) -> f32 {
    let mut d = off(q, SHAFT, 5.2, 5.2).min(off(q, WIND, 8.6, 16.1)).min(off(q, CRUSH, 7.4, 6.4)).min(off(q, HEAP, 15.0, 28.0)).min(off(q, BINS, 18.4, 4.6)).min((q - vec2(TANK.0, TANK.1)).length() - TANK.2 - 0.5).min(off(q, DRY, 15.0, 14.6)).min(off(q, (0.0, -3.0), 7.0, 1.6));
    for (u, w, r) in SCRAP.iter().map(|s| (s.0, s.1, 2.4)).chain(LOGS.map(|s| (s.0, s.1, 2.2))) {
        d = d.min(off(q, (u, w), r, r));
    }
    d
}

/// Metres outside of the works.
fn yard(q: Vec2) -> f32 {
    off(q, (0.0, 4.0), 72.0, 84.0)
}

/// Metres outside of the lanes, and from the middle of the nearest.
fn road(q: Vec2) -> (f32, f32) {
    let l = [
        (q.x - 18.0 - 1.4 * (q.y / 21.0).sin(), -78.0, 84.0, q.y),
        (q.y - 70.0 - 1.5 * (q.x / 24.0).sin(), -70.0, 70.0, q.x),
        (q.y + 42.0 - 1.2 * (q.x / 19.0).sin(), -70.0, 20.0, q.x),
        (q.x + 62.0 - 1.0 * (q.y / 17.0).sin(), -42.0, 72.0, q.y),
    ];
    l.into_iter().map(|(o, a, b, t)| ((o.abs() - 2.7).max(a - t).max(t - b), o)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap()
}

/// The rails on the ground: along the bins, and out to the trestle.
fn rails(q: Vec2, p: Vec2) -> f32 {
    ((q.y - BINS.1).abs() - 1.5).max(q.x.abs() - 70.0).min(((p.x - JETTY.0).abs() - 1.5).max(24.0 - p.y).max(p.y - JETTY.1 - 1.0))
}

/// Middle lines of the haul roads.
fn ways() -> &'static [Vec<Vec2>] {
    static WAYS: std::sync::OnceLock<Vec<Vec<Vec2>>> = std::sync::OnceLock::new();
    WAYS.get_or_init(|| vec![
        vec![vec2(-470.0, 60.0), vec2(-380.0, 20.0), vec2(-300.0, -30.0), at(-78.0, -44.0), at(-66.0, -42.0)],
        vec![at(18.0, -76.0), vec2(-100.0, -190.0), vec2(20.0, -218.0), vec2(80.0, -214.0), vec2(180.0, -190.0), vec2(300.0, -265.0), vec2(470.0, -430.0)],
        vec![at(-62.0, 72.0), vec2(-176.0, 40.0), vec2(-172.0, 90.0), vec2(-152.0, 116.0)],
    ])
}

/// Where rain ran off: 1 in the middle of a gully, side runs join it.
fn gully(p: Vec2) -> f32 {
    let n = |q: Vec2, a: f32, k: f32| noise2(q.x / a, q.y / a, k);
    let much = smooth(-0.35, 0.20, n(p, 61.0, 83.0));
    if much <= 0.0 {
        return 0.0;
    }
    let b = p + 8.0 * vec2(n(p, 21.0, 84.0), n(p, 21.0, 85.0)) + 1.6 * vec2(n(p, 5.0, 86.0), n(p, 5.0, 87.0));
    let (main, side) = (n(b, 36.0, 81.0).abs(), n(b, 15.0, 82.0).abs());
    let run = smooth(0.085, 0.0, main).max(0.65 * smooth(0.13, 0.0, side) * smooth(0.34, 0.12, main));
    if run <= 0.0 {
        return 0.0;
    }
    let q = uw(p);
    let off = (built(q) - 0.8).min(rails(q, p)).min(road(q).0 - 0.3).min((q - vec2(PAD.0, PAD.1)).length() - 13.0).min(p.distance(vec2(SHOVEL.0, SHOVEL.1)) - 13.0).min(p.distance(vec2(SHOVEL.0 - 3.0, SHOVEL.1 - 16.0)) - 9.0).min(ways().iter().map(|l| off_line(l, p)).fold(f32::MAX, f32::min) - 4.2);
    run * much * smooth(0.0, 3.0, off)
}

fn cap(_: Vec2) -> f32 {
    f32::MAX
}

fn dig(p: Vec2) -> f32 {
    let q = uw(p);
    if yard(q) > 4.0 {
        return 0.0;
    }
    let wash = 0.40 * gully(p);
    let (out, o) = road(q);
    let rut = if out < 0.0 { 0.08 * smooth(0.6, 0.15, (o.abs() - 1.05).abs()) * smooth(0.0, -0.8, out) } else { 0.0 };
    let near = |l: &(f32, f32, f32, f32)| ((q - vec2(l.0, l.1)) / vec2(l.2, l.3)).length();
    let pool = PUDDLES.iter().map(near).fold(9.0, f32::min);
    let hump = 0.30 * noise2(q.x / 13.0, q.y / 13.0, 24.0) + 0.10 * noise2(q.x / 3.7, q.y / 3.7, 25.0);
    0.13 * smooth(1.25, 0.35, pool) + wash * 0.8 * smooth(1.0, 2.0, pool) + (rut + hump * smooth(0.0, 1.5, out) * smooth(1.0, 2.4, pool)) * smooth(0.2, 4.0, built(q).min(rails(q, p))) * smooth(4.0, -4.0, yard(q))
}

fn blend(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| mix(a[i], b[i], t.clamp(0.0, 1.0)))
}

/// Bare ground, red gravel; grass only where the picture is green, and in thin
/// patches else.
fn soil(c: [f32; 3], steep: f32, p: Vec2) -> (u8, f32) {
    let n = |a: f32, k: f32| noise2(p.x / a, p.y / a, k);
    let green = smooth(-16.0, 10.0, c[1] - c[0] + 13.0 * n(15.0, 71.0) + 9.0 * n(3.3, 72.0));
    if steep > 1.42 || steep > 1.24 && green < 0.5 {
        (CLIFF, 1.0)
    } else if green > 0.5 {
        (GRASS, 0.35 + 0.6 * smooth(0.5, 1.0, green))
    } else {
        (GRAVEL, 0.08 + 0.80 * smooth(-0.35, 0.45, n(5.0, 73.0) + 0.5 * n(1.3, 74.0)))
    }
}

/// The bed of a gully in the yard: washed out, dark where it cuts.
fn washed(p: Vec2) -> Option<Own> {
    let g = gully(p) + 0.16 * noise2(p.x / 1.3, p.y / 1.3, 88.0);
    if g < 0.22 {
        return None;
    }
    let t = noise2(p.x / 3.1, p.y / 3.1, 89.0);
    let c = blend([116.0, 74.0, 58.0], [168.0, 126.0, 102.0], smooth(0.45, 1.0, g + 0.3 * t));
    Some(Own { kind: GRAVEL, share: 0.08 + 0.75 * smooth(0.0, 0.5, t + 0.2), col: c, much: 0.75 * smooth(0.22, 0.5, g), short: true })
}

/// Clumps of grass on the open ground, a few metres across, 0..1.
fn clump(p: Vec2) -> f32 {
    smooth(0.10, 0.40, noise2(p.x / 4.6, p.y / 4.6, 93.0) + 0.55 * noise2(p.x / 23.0, p.y / 23.0, 94.0) + 0.16 * noise2(p.x / 1.4, p.y / 1.4, 96.0))
}

/// How dry they are.
fn straw(p: Vec2) -> f32 {
    0.55 + 0.6 * noise2(p.x / 11.0, p.y / 11.0, 95.0)
}

/// Open ground around the works: fields of rock, clumps of grass.
fn open(p: Vec2) -> Option<Own> {
    let far = p.distance(MID);
    if far > 300.0 || ways().iter().any(|l| off_line(l, p) < 4.0) {
        return None;
    }
    let fade = smooth(300.0, 230.0, far);
    let (r, c) = (rocky(p), clump(p));
    if c > 0.35 && r < 0.6 {
        let green = blend([98.0, 100.0, 58.0], [150.0, 130.0, 82.0], straw(p));
        return Some(Own { kind: GRASS, share: 0.45 + 0.5 * c, col: green, much: fade * 0.62 * smooth(0.35, 0.75, c), short: false });
    }
    if r > 0.3 {
        let t = noise2(p.x / 1.7, p.y / 1.7, 97.0);
        return Some(Own { kind: GRAVEL, share: 0.55 + 0.4 * smooth(-0.3, 0.3, t), col: blend([104.0, 70.0, 57.0], [134.0, 104.0, 90.0], 0.5 + t), much: fade * 0.6 * smooth(0.3, 0.7, r), short: false });
    }
    None
}

/// Where the shovel worked, and along the rails: churned, no grass.
fn churned(p: Vec2) -> Option<Own> {
    let n = |a: f32, k: f32| noise2(p.x / a, p.y / a, k);
    let d = (off_line(&[vec2(SHOVEL.0 - 8.0, SHOVEL.1 - 14.0), vec2(SHOVEL.0, SHOVEL.1), vec2(SHOVEL.0 + 18.0, SHOVEL.1)], p) - 11.0).min(off_line(&[vec2(JETTY.0, 24.0), vec2(JETTY.0, JETTY.1)], p) - 2.6) + 4.0 * n(7.0, 75.0) + 1.5 * n(1.7, 76.0);
    if d > 0.0 {
        return None;
    }
    let col = blend([134.0, 88.0, 70.0], [104.0, 66.0, 53.0], 0.5 + 0.9 * n(4.0, 77.0) + 0.4 * n(1.1, 78.0));
    Some(Own { kind: GRAVEL, share: 0.10 + 0.8 * smooth(-0.3, 0.4, n(2.4, 79.0)), col, much: smooth(0.0, -3.0, d), short: true })
}

fn own(p: Vec2) -> Option<Own> {
    let q = uw(p);
    if yard(q) > 9.0 {
        return churned(p).or_else(|| open(p));
    }
    let n = |a: f32, k: f32| noise2(p.x / a, p.y / a, k);
    let rough = 0.6 * n(1.8, 31.0) + 0.3 * n(0.6, 32.0);
    let side = yard(q) + 2.2 * rough + 4.0 * n(9.0, 36.0);
    if side > 2.0 {
        return churned(p).or_else(|| open(p));
    }
    let much = smooth(2.0, -4.0, side);
    // ore, clay and grey rock by turns, all of it red with dust
    let mut c = blend([152.0, 116.0, 96.0], [120.0, 84.0, 68.0], 0.5 + 0.9 * n(11.0, 38.0) + 0.3 * n(1.4, 39.0));
    c = blend(c, [138.0, 126.0, 116.0], 0.65 * smooth(0.10, 0.55, n(7.0, 37.0) + 0.3 * n(1.9, 33.0)));
    let ore = smooth(9.0, 0.0, off(q, HEAP, 14.0, 26.0) + 3.0 * rough).max(smooth(5.0, 0.0, off(q, BINS, 18.0, 4.0) + 2.0 * rough)).max(0.8 * smooth(6.0, 0.0, off(q, CRUSH, 8.0, 7.0) + 2.0 * rough));
    c = blend(c, [112.0, 72.0, 58.0], 0.8 * ore);
    // floors under a roof, and the mud in the tank
    if off(q, WIND, 7.9, 15.4).min(off(q, DRY, 14.3, 13.9)) + 0.4 * rough < 0.0 {
        let dirt = smooth(-0.15, 0.45, n(5.0, 41.0) + 0.5 * n(1.5, 42.0));
        return Some(Own { kind: crate::look::ASPHALT, share: 0.9 - 0.75 * dirt, col: blend([164.0, 150.0, 138.0], [138.0, 108.0, 92.0], dirt), much: 1.0, short: true });
    }
    if let Some(o) = washed(p).filter(|o| o.much > 0.6) {
        return Some(o);
    }
    let tank = (q - vec2(TANK.0, TANK.1)).length() < TANK.2;
    let wet = PUDDLES.iter().map(|l| (q - vec2(l.0, l.1)).length() / l.2.max(l.3)).fold(9.0, f32::min);
    let lush = 0.40 + 0.50 * n(12.0, 45.0) + 0.30 * n(3.7, 46.0) + 0.20 * n(1.1, 51.0) - 0.06 + 0.30 * clump(p) + if tank { 0.25 } else { 0.0 };
    let lush = lush * smooth(0.9, 1.7, wet) * (1.0 - 0.9 * ore) * smooth(0.0, 1.6, rails(q, p) + 0.8 * rough);
    let meadow = blend([124.0, 112.0, 74.0], [88.0, 96.0, 56.0], 0.5 + 0.9 * n(2.3, 52.0));
    let (out, o) = road(q);
    if out + 0.9 * rough < 0.0 {
        let rut = smooth(0.75, 0.2, (o.abs() - 1.05).abs() + 0.3 * rough);
        let between = smooth(0.6, 0.1, o.abs() + 0.3 * rough).max(smooth(-0.9, -0.1, out)) * smooth(0.25, 0.7, lush);
        let c = blend(blend(c, [160.0, 126.0, 106.0], 0.6), [106.0, 72.0, 58.0], 0.75 * rut);
        if between * (1.0 - rut) > 0.5 {
            return Some(Own { kind: GRASS, share: smooth(0.5, 0.9, between), col: blend(c, meadow, 0.75 * between), much, short: true });
        }
        return Some(Own { kind: GRAVEL, share: (0.10 + 0.7 * smooth(-0.3, 0.4, n(2.6, 47.0))) * (1.0 - 0.7 * rut) + 0.05, col: c, much, short: true });
    }
    c = blend(c, [92.0, 62.0, 50.0], 0.6 * smooth(1.6, 0.8, wet));
    if lush > 0.5 {
        return Some(Own { kind: GRASS, share: smooth(0.50, 0.95, lush), col: blend(c, meadow, 0.25 + 0.65 * smooth(0.45, 0.95, lush)), much, short: false });
    }
    let gravel = smooth(-0.35, 0.35, n(4.0, 40.0) + 0.4 * n(1.2, 53.0)) * smooth(0.50, 0.25, lush);
    Some(Own { kind: GRAVEL, share: 0.05 + 0.85 * gravel.max(ore), col: blend(c, meadow, 0.25 * smooth(0.20, 0.5, lush)), much, short: true })
}

/// The water in the pit, as in RedLode.json (reading that takes a quarter of the load).
const LAKES: [[f32; 5]; 2] = [[-0.14, -312.0, -314.0, 512.0, 512.0], [18.93, -16.5, -512.0, 512.0, -287.5]];

fn spec() -> Spec {
    let flat = |(u, w): (f32, f32), a: f32, b: f32, y: f32, rim: f32| { let p = at(u, w); Flat { x: p.x, z: p.y, yaw: TURN, a, b, y, rim, worn: 0.0 } };
    let way = |line: Vec<Vec2>, w: f32| Way { line, w, kind: GRAVEL, col: [158.0, 124.0, 104.0] };
    let p = at(PAD.0, PAD.1);
    let (jx, jz, ..) = JETTY;
    Spec {
        name: NAME,
        style: &LODES,
        sheet: 1,
        flats: vec![
            flat((0.0, 2.0), 62.0, 74.0, FLAT, 24.0),
            // the bank with the rails to the trestle
            Flat { x: jx, z: jz - 38.0, yaw: 0.0, a: 2.4, b: 38.4, y: JETTY.3 - 0.33, rim: 7.0, worn: 0.0 },
            Flat { x: SHOVEL.0 + 4.0, z: SHOVEL.1, yaw: 0.0, a: 14.0, b: 7.0, y: 36.2, rim: 9.0, worn: 0.0 },
            Flat { x: SHOVEL.0 - 3.0, z: SHOVEL.1 - 16.0, yaw: 0.5, a: 6.5, b: 4.0, y: 36.2, rim: 7.0, worn: 0.0 },
            flat((PAD.0 - 4.0, PAD.1), 9.0, 6.0, FLAT, 8.0),
        ],
        // the haul road over the flat, one to the shovel
        ways: vec![
            way(ways()[0].clone(), 3.2),
            way(ways()[1].clone(), 3.2),
            way(ways()[2].clone(), 3.0),
        ],
        crags: 0.75,
        crag_at: |_| 1.0,
        treads: 0.0,
        pools: PUDDLES.iter().map(|(u, w, a, b)| { let p = at(*u, *w); [p.x, p.y, *a, *b, -TURN] }).collect(),
        rubble: vec![[SHOVEL.0 + 14.0, SHOVEL.1, 12.0], { let p = at(HEAP.0, HEAP.1); [p.x, p.y, 26.0] }, { let p = at(BINS.0, BINS.1); [p.x, p.y, 16.0] }],
        clear: std::iter::once([p.x, p.y, 14.0]).chain((0..14).map(|i| [jx, 26.0 + 12.0 * i as f32, 9.0])).chain([[SHOVEL.0, SHOVEL.1, 17.0], [SHOVEL.0 + 14.0, SHOVEL.1, 12.0]]).collect(),
        stones: (0.20, [0.50, 0.35, 0.29]),
        kind: soil,
        own,
        dig,
        cap,
        firs: 0.25,
        grass: true,
        sharp: (v3(-208.0, 4.0, -150.0), v3(-56.0, 74.0, 182.0)),
        around: [[0.13, 0.19, 0.08], [0.27, 0.31, 0.15], [0.42, 0.32, 0.26]],
        bare: 2000.0,
        lakes: LAKES.to_vec(),
    }
}

pub(super) fn plan() -> Plan {
    let col = Color::new(0.06, 0.17, 0.30, 1.0);
    let water = spec().lakes.iter().map(|l| (v3((l[1] + l[3]) * 0.5, l[0] - 0.5, (l[2] + l[4]) * 0.5), v3(l[3] - l[1], 1.0, l[4] - l[2]), col)).collect();
    super::scape::plan(make(), water, (at(PAD.0, PAD.1), at(PAD.0 - 1.0, PAD.1) - at(PAD.0, PAD.1)))
}

/// Years in the sun: what was yellow went dull and brown.
fn dull(k: &mut Kit) {
    for v in k.v.iter_mut().filter(|v| v.color[0] > 90 && (v.color[2] as f32) < v.color[0] as f32 * 0.3) {
        let t = 0.42 + 0.30 * noise2(v.position.y * 0.9 + v.position.x * 0.4, v.position.z * 0.5, 71.0);
        let c = [v.color[0] as f32 * (0.52 + 0.3 * t), v.color[1] as f32 * (0.36 + 0.42 * t), v.color[2] as f32 * 0.9 + 14.0];
        (v.color[0], v.color[1], v.color[2]) = (c[0] as u8, c[1] as u8, c[2] as u8);
    }
}

/// Corners and triangles of all of it, a little more than there are.
const ROOM: (usize, usize) = (3_000_000, 1_800_000);

/// The belts: from the headframe to the crusher, from there onto the heap,
/// and along the bins.
const BELTS: [((f32, f32, f32), (f32, f32, f32)); 3] = [((-6.2, -23.0, 12.2), (-30.6, -26.0, 16.6)), ((-37.0, -20.8, 9.0), (-40.0, 9.0, 14.2)), ((56.5, -58.0, 12.2), (18.5, -58.0, 12.2))];

pub(super) fn make() -> (Vec<f32>, Scene) {
    let mut d = data(NAME);
    let mut s = spec();
    let g = ground(&mut d, &mut s);
    let jobs: Vec<usize> = (0..11).collect();
    let mut kit = Kit::new().gather(ROOM, &jobs, |job| {
        let mut k = Kit::new();
        let put = |k: &mut Kit, (u, w): (f32, f32), y: f32, yaw: f32| k.place(v(u, w, y), TURN + yaw);
        let low = |u: f32, w: f32| { let p = at(u, w); g.at(p.x, p.y) };
        match job {
            0 => {
                k.thing("headframe", Kind::Stands, &["rope", "belt"]);
                put(&mut k, SHAFT, FLAT, 0.0);
                h::headframe(&mut k);
                // hopper: the skip tipped into it, the belt starts below
                k.paint(M::Sheet, [0.30, 0.20, 0.16]);
                k.block(v3(-6.7, 10.9, -2.0), v3(-4.2, 13.6, 0.0), 0.04);
                // the shaft was capped
                k.paint(M::Concrete, [0.52, 0.45, 0.40]);
                k.block(v3(0.0, -0.4, -1.9), v3(3.5, 0.12, 1.9), 0.05);
                k.thing("rope", Kind::Held, &["headframe", "winder", "drum"]);
                put(&mut k, SHAFT, FLAT, 0.0);
                for s in [-1.0f32, 1.0] {
                    h::rope(&mut k, s, 0.1, v3(s * 1.0, 3.6, WIND.1 - SHAFT.1 - 6.0));
                }
            }
            1 => {
                k.thing("winder", Kind::Stands, &["rope"]);
                put(&mut k, WIND, FLAT, 0.0);
                iron::hall(&mut k, &WINDER);
                // a box of sheets where the ropes go in
                k.thing("hatch", Kind::Held, &["rope", "winder"]);
                put(&mut k, WIND, FLAT, 0.0);
                k.paint(M::Sheet, [0.30, 0.20, 0.16]);
                k.block(v3(-1.6, 7.5, -16.65), v3(1.6, 10.3, -15.3), 0.03);
                k.thing("drum", Kind::Stands, &["rope"]);
                put(&mut k, (WIND.0, WIND.1 - 6.0), FLAT, 0.0);
                h::drum(&mut k);
            }
            2 => {
                k.thing("crusher", Kind::Stands, &["belt"]);
                put(&mut k, CRUSH, FLAT, 0.0);
                c::storeys(&mut k, &Storeys { a: 7.0, b: 6.0, n: (2, 2), floors: &[6.6, 13.2, 20.4], clad: &[1, 2], col: [0.40, 0.29, 0.24], heavy: true, holes: &[(1, 0.0, 1.7), (0, 0.0, 1.7)], seed: 23 });
            }
            3 => {
                k.thing("heap", Kind::Stands, &["tunnel", "belt"]);
                put(&mut k, HEAP, FLAT, 0.0);
                h::heap(&mut k);
                k.thing("tunnel", Kind::Stands, &["heap"]);
                put(&mut k, HEAP, FLAT, 0.0);
                h::reclaim(&mut k);
            }
            4 => {
                k.thing("bins", Kind::Stands, &["belt", "rails"]);
                put(&mut k, BINS, FLAT, 0.0);
                iron::bins(&mut k, 6);
            }
            5 => {
                k.thing("tank", Kind::Stands, &[]);
                put(&mut k, (TANK.0, TANK.1), FLAT, 0.35);
                h::thickener(&mut k, TANK.2);
            }
            6 => {
                k.thing("dry", Kind::Stands, &[]);
                put(&mut k, DRY, FLAT, 0.0);
                iron::sawtooth(&mut k, 4, 7.2, 28.0, 5.6, 8.4, 31);
            }
            7 => {
                k.thing("trestle", Kind::Stands, &["tub"]);
                let (x, z, l, y) = JETTY;
                k.place(v3(x, y, z), 0.0);
                h::trestle(&mut k, l, &|a, b| g.at(x + a, z + b) - y);
                for (i, dz) in [18.0f32, 21.4, 24.8, 62.0].into_iter().enumerate() {
                    k.thing(format!("tub {i}"), Kind::Held, &["trestle"]);
                    k.place(v3(x, y + 0.05, z + dz), FRAC_PI_2);
                    h::tub(&mut k, i % 2 == 0, i as i32);
                }
            }
            8 => {
                for (i, (a, b)) in BELTS.into_iter().enumerate() {
                    k.thing(format!("belt {i}"), if i < 2 { Kind::Stands } else { Kind::Held }, &["headframe", "crusher", "heap", "bins"]);
                    k.place(Vec3::ZERO, 0.0);
                    let (p, q) = (v(a.0, a.1, FLAT + a.2), v(b.0, b.1, FLAT + b.2));
                    parts::belt(&mut k, p, q, 1.0, h::OXIDE, i < 2, i == 1);
                    for t in [&[0.5f32][..], &[0.42], &[0.0658, 0.5395, 0.855]][i] {
                        let m = p.lerp(q, *t) - Vec3::Y * 0.9;
                        if i < 2 {
                            parts::trestle(&mut k, m, q - p, 1.5, 1.6, &|x, z| g.at(x, z), h::OXIDE);
                        } else {
                            // on the walls of the bins
                            parts::trestle(&mut k, m, q - p, 1.5, 0.0, &|_, _| FLAT + 9.9, h::OXIDE);
                        }
                    }
                }
            }
            9 => {
                k.thing("rails", Kind::Stands, &["wagon", "tub", "bins"]);
                k.place(Vec3::ZERO, 0.0);
                let line: Vec<Vec3> = (0..=12).map(|i| v(-66.0 + 11.0 * i as f32, BINS.1, FLAT + 0.2)).collect();
                parts::track(&mut k, &line);
                let (x, z, _, y) = JETTY;
                parts::track(&mut k, &[v3(x, y + 0.02, z - 74.0), v3(x, y + 0.02, z - 38.0), v3(x, y + 0.02, z - 0.3)]);
                for (i, u) in [-26.0f32, -39.6].into_iter().enumerate() {
                    k.thing(format!("wagon {i}"), Kind::Held, &["rails"]);
                    let p = v(u, BINS.1, FLAT + 0.2);
                    parts::wagon(&mut k, p, TURN, tone(h::OXIDE, 0.9 + 0.2 * i as f32), 0.4 * i as f32);
                }
            }
            _ => {
                k.thing("shovel", Kind::Stands, &[]);
                k.place(v3(SHOVEL.0, g.at(SHOVEL.0, SHOVEL.1), SHOVEL.1), 0.0);
                h::shovel(&mut k, 0.25);
                k.thing("lorry", Kind::Stands, &[]);
                let p = vec2(SHOVEL.0 - 3.0, SHOVEL.1 - 16.0);
                k.place(v3(p.x, g.at(p.x, p.y), p.y), 0.5);
                k.twice(|k| parts::dumper(k, false));
                for (i, (u, w, what, yaw)) in SCRAP.into_iter().enumerate() {
                    k.thing(format!("scrap {i}"), Kind::Stands, &[]);
                    let p = at(u, w);
                    k.place(v3(p.x, low(u, w), p.y), TURN + yaw);
                    iron::scrap(&mut k, what, 40 + i as i32);
                }
                for (i, (u, w, yaw)) in LOGS.into_iter().enumerate() {
                    k.thing(format!("logs {i}"), Kind::Stands, &[]);
                    let p = at(u, w);
                    k.place(v3(p.x, low(u, w), p.y), TURN + yaw);
                    h::logs(&mut k, 4.6, 50 + i as i32);
                }
            }
        }
        dull(&mut k);
        k
    });
    kit.sheet = 1;
    woods(&mut kit, ROOM, &g, &d, &s);
    pioneers(&mut kit, &g);
    kit.end();
    let full = boxes(&kit);
    let (fine, mut scene) = scene(kit, g, &s);
    let hills = scene.grass.take();
    scene.grass = Some(Box::new(move |k, g, lo, side| {
        if let Some(t) = &hills {
            t(k, g, lo, side);
        }
        weeds(k, g, lo, side, &full);
    }));
    (fine, scene)
}

/// What loose rock there is of: ore, dark ore, grey waste.
const LOOSE: [[f32; 3]; 3] = [[0.43, 0.28, 0.22], [0.34, 0.21, 0.17], [0.47, 0.41, 0.37]];

/// How thick loose rock lies: in fields, and along the gullies, 0..1.
fn rocky(p: Vec2) -> f32 {
    let field = smooth(0.18, 0.62, noise2(p.x / 14.0, p.y / 14.0, 91.0) + 0.4 * noise2(p.x / 4.0, p.y / 4.0, 92.0));
    field.max(if yard(uw(p)) < 4.0 { let g = gully(p); 0.9 * smooth(0.05, 0.3, g) * smooth(1.0, 0.7, g) } else { 0.0 })
}

/// The same outside of the works: rock in fields, grass in clumps between.
fn open_ground(k: &mut Kit, g: &Ground, lo: Vec2, side: f32, full: &Boxes) {
    const E: f32 = 0.75;
    let c = lo + side * 0.5;
    if c.distance(MID) > 260.0 {
        return;
    }
    let n = (side / E).round() as i32;
    let e = side / n as f32;
    let (i0, j0) = ((lo.x / e).round() as i32, (lo.y / e).round() as i32);
    for j in j0..j0 + n {
        for i in i0..i0 + n {
            let s = j.wrapping_mul(4099) + i;
            let d = |c: i32| dice(s, 100 + c);
            let p = vec2((i as f32 + d(61)) * e, (j as f32 + d(62)) * e);
            if k.v.len() > 62_000 {
                return;
            }
            if yard(uw(p)) < 0.0 || ways().iter().any(|l| off_line(l, p) < 3.4) {
                continue;
            }
            let foot = v3(p.x, g.at(p.x, p.y), p.y);
            if foot.y < 0.3 {
                continue;
            }
            let rock = rocky(p);
            if d(65) < 0.02 + 0.42 * rock * rock {
                if free(full, foot, 0.05, 0.3) {
                    parts::stone(k, foot, 0.07 + (0.22 + 0.80 * rock) * d(67).powi(4), s, LOOSE[(d(66) * 2.99) as usize]);
                }
                continue;
            }
            // clumps, a few metres across, dry ones and green ones
            let clump = clump(p);
            if d(64) > 0.75 * clump + 0.015 || !free(full, foot, 0.10, 0.4) {
                continue;
            }
            let dry = (straw(p) + 0.3 * (d(68) - 0.5)).clamp(0.0, 1.0);
            let t = 0.80 + 0.35 * d(69);
            let tint = [mix(0.50, 0.92, dry) * t, mix(0.54, 0.62, dry) * t, mix(0.50, 0.86, dry) * t];
            let z = (0.65 + 0.8 * d(70)) * (0.75 + 0.45 * clump);
            let slope = g.slope(p.x, p.y);
            let from = k.t.len();
            parts::tussock(k, foot, (0.40 * z, 0.42 * z), if dry > 0.5 { 10 } else { 13 }, s, slope, tint);
            if d(71) < 0.4 {
                // these are seen from further off too
                for t in &mut k.t[from..] {
                    t.reach = 6;
                }
            }
            if d(72) < 0.22 {
                parts::herb(k, foot, (0.46 * z, 0.70 * z), [8, 9, 10, 15, 12][(d(73) * 4.99) as usize], s, slope, tint);
            }
        }
    }
}

/// Weeds on bare soil, thickest along walls, brambles between them, crumbs of
/// stone.
fn weeds(k: &mut Kit, g: &Ground, lo: Vec2, side: f32, full: &Boxes) {
    const E: f32 = 0.62;
    if yard(uw(lo + side * 0.5)) > side {
        return open_ground(k, g, lo, side, full);
    }
    let n = (side / E).round() as i32;
    let e = side / n as f32;
    let (i0, j0) = ((lo.x / e).round() as i32, (lo.y / e).round() as i32);
    for j in j0..j0 + n {
        for i in i0..i0 + n {
            let s = j.wrapping_mul(4099) + i;
            let d = |c: i32| dice(s, c);
            let p = vec2((i as f32 + d(61)) * e, (j as f32 + d(62)) * e);
            let q = uw(p);
            if yard(q) > 0.0 || k.v.len() > 64_000 {
                continue;
            }
            let Some(o) = own(p) else { continue };
            let (out, off) = road(q);
            let track = out < 0.0 && off.abs() > 0.5 && off.abs() < 1.6;
            let foot = v3(p.x, g.at(p.x, p.y), p.y);
            let grass = o.kind == GRASS;
            let patch = 0.5 + 0.4 * noise2(p.x / 2.9, p.y / 2.9, 71.0) + 0.3 * noise2(p.x / 9.0, p.y / 9.0, 72.0);
            let wall = d(63) < 0.8 && !free(full, foot, 0.75, 0.4);
            let many = if wall { 0.55 } else if track { 0.02 } else if grass { 0.20 } else { 0.05 + 0.42 * smooth(0.45, 0.95, patch) };
            if d(64) > many {
                let rocky = rocky(p);
                if !grass && d(65) < 0.14 * patch + 0.34 * rocky && free(full, foot, 0.04, 0.2) {
                    parts::stone(k, foot, 0.05 + (0.20 + 0.45 * rocky * smooth(0.6, 2.5, out)) * d(67).powi(4), s, LOOSE[(d(66) * 2.99) as usize]);
                }
                continue;
            }
            if !free(full, foot, 0.10, 0.4) {
                continue;
            }
            let dry = d(68);
            let t = 0.80 + 0.35 * d(69);
            let tint = [mix(0.48, 0.86, dry) * t, mix(0.52, 0.58, dry) * t, mix(0.50, 0.86, dry) * t];
            let z = (0.55 + 0.75 * d(70)) * if wall { 1.35 } else { 1.0 };
            let slope = g.slope(p.x, p.y);
            if wall && d(71) < 0.36 {
                parts::herb(k, foot, (1.5 * z, 1.0 * z), 6, s, slope, [0.44 * t, 0.50 * t, 0.46 * t]);
            } else if d(72) < 0.45 {
                parts::herb(k, foot, (0.46 * z, 0.62 * z), [8, 9, 10, 15, 12][(d(73) * 4.99) as usize], s, slope, tint);
            } else {
                parts::tussock(k, foot, (0.22 * z, 0.32 * z), 9, s, slope, tint);
            }
        }
    }
}

/// From gate to gate, between what one flies through.
const LINES: [&[(f32, f32)]; 7] = [
    &[(-17.0, 78.0), (-26.0, 70.0), (-20.0, 60.0), (-3.0, 66.0), (12.0, 60.0), (24.0, 47.0)],
    &[(-17.0, 78.0), (-29.0, 85.0), (-26.0, 106.0)],
    &[(-17.0, 78.0), (-46.0, 66.0), (-64.0, 54.0), (-74.0, 38.0), (-73.0, 24.0), (-63.0, 20.0), (-52.0, 20.0)],
    &[(-28.0, 20.0), (-11.0, 20.0), (8.0, 24.0), (13.0, 4.0), (24.0, -18.0), (22.0, -22.0), (-4.0, -22.0), (-11.5, -25.5), (-18.0, -37.0), (-13.0, -50.0), (1.0, -57.0), (10.0, -58.0)],
    &[(54.0, -58.0), (70.0, -56.0), (68.0, -34.0), (64.0, -8.0), (66.0, 24.0), (74.0, 42.0), (56.0, 47.0), (18.0, 47.0), (18.0, 66.0), (44.0, 71.0), (70.0, 66.0), (70.0, 47.0)],
    &[(-17.0, 78.0), (-34.0, 70.0), (-38.0, 56.0), (-31.0, 45.0), (-20.0, 44.0), (23.0, 44.0), (21.0, 30.0), (24.0, 10.0), (24.0, -20.0)],
    &[(-20.0, 60.0), (-14.0, 30.0), (-14.0, -18.0), (-14.0, -44.0), (0.0, -46.0), (0.0, 14.0), (12.0, 26.0), (19.0, 40.0)],
];

/// Where one flies through gates: nothing grows there.
fn lane(q: Vec2) -> bool {
    // from, to, half width
    [
        ((0.0f32, -84.0f32), (0.0f32, 30.0f32), 4.6f32),
        ((-28.0, -22.0), (26.0, -22.0), 4.6),
        ((-22.0, 44.0), (26.0, 44.0), 4.2),
        ((-70.0, 20.0), (-10.0, 20.0), 4.4),
        ((-36.0, -46.0), (-36.0, -8.0), 4.4),
        ((-12.0, -58.0), (72.0, -58.0), 4.4),
        ((20.0, 47.0), (72.0, 47.0), 4.2),
        ((42.0, 30.0), (42.0, 72.0), 0.0),
        ((-26.0, 78.0), (-2.0, 78.0), 9.0),
    ].iter().any(|(a, b, r)| off_line(&[vec2(a.0, a.1), vec2(b.0, b.1)], q) < *r) || road(q).0 < 1.4 || LINES.iter().any(|l| l.windows(2).any(|w| off_line(&[vec2(w[0].0, w[0].1), vec2(w[1].0, w[1].1)], q) < 3.8))
}

/// Birches and poplars that came by themselves, bushes along the walls.
fn pioneers(k: &mut Kit, g: &Ground) {
    k.end();
    let full = boxes(k);
    k.thing("trees of the site", Kind::Grows, &[]);
    let mut done: Vec<Vec2> = Vec::new();
    let (jx, jz, l, _) = JETTY;
    let routes = [vec![vec2(-147.0, 14.0), vec2(-139.0, 34.0), vec2(-116.0, 62.0), vec2(-114.0, 130.0), vec2(-104.0, 175.0)], vec![vec2(-66.0, 26.0), vec2(-56.0, 96.0), vec2(-26.0, 132.0), vec2(-20.0, 170.0)], vec![vec2(-56.0, 96.0), vec2(-46.0, 120.0), vec2(-46.0, 155.0)], vec![vec2(-118.0, 40.0), vec2(-152.0, 40.0), vec2(-168.0, 80.0), vec2(-164.0, 114.0), vec2(-154.0, 140.0), vec2(-130.0, 146.0), vec2(-108.0, 134.0), vec2(-102.0, 106.0), vec2(-116.0, 70.0)], vec![vec2(jx, jz - 80.0), vec2(jx, jz + l)]];
    // they stand in groups, the oldest in the middle: many where the ground
    // breaks off and along the water, few on the open flat, hardly one alone
    let y = |p: Vec2| g.at(p.x, p.y);
    let edge = |p: Vec2| {
        let h = y(p);
        h < 6.0 || (0..8).any(|i| { let (s, c) = (i as f32 * 0.785).sin_cos(); h - y(p + 13.0 * vec2(c, s)) > 4.5 })
    };
    let bad = |p: Vec2| {
        let q = uw(p);
        if yard(q) < 14.0 { lane(q) || rails(q, p) < 1.2 || (q - vec2(PAD.0, PAD.1)).length() < 15.0 || road(q).0 < 0.4 } else { routes.iter().any(|l| off_line(l, p) < 8.0) || ways().iter().any(|l| off_line(l, p) < 4.0) }
    };
    let mut mids: Vec<(Vec2, f32)> = Vec::new();
    for i in 0..6000 {
        let d = |c: i32| dice(i, 500 + c);
        let p = vec2(mix(-360.0, 80.0, d(1)), mix(-265.0, 200.0, d(2)));
        if y(p) < 0.7 || bad(p) {
            continue;
        }
        let rim = edge(p);
        let r = if rim { mix(4.0, 9.0, d(3)) } else { mix(3.0, 11.0, d(3) * d(4)) };
        let apart = if rim { 4.0 } else { 24.0 + 22.0 * noise2(p.x / 60.0, p.y / 60.0, 66.0) };
        if d(5) > if rim { 0.55 } else { 0.30 } || mids.iter().any(|m| m.0.distance(p) < m.1 + r + apart) {
            continue;
        }
        mids.push((p, r));
        // mostly of one kind
        let firs = if d(6) < 0.30 { 0.85 } else { 0.06 };
        let old = mix(3.0, 10.5, d(7).powi(2)) * if rim { 0.8 } else { 1.0 };
        let n = (r * r * mix(0.22, 0.42, d(8))) as i32 + 3;
        for j in 0..n * 2 {
            let e = |c: i32| dice(i * 97 + j, 520 + c);
            let (l, a) = (e(1).powf(0.65), e(2) * std::f32::consts::TAU);
            let o = p + l * r * vec2(a.cos() * 1.25, a.sin() * 0.85);
            let h = (old * (1.0 - 0.75 * l) * mix(0.55, 1.15, e(3))).max(0.5);
            let foot = v3(o.x, y(o), o.y);
            let steep = g.slope(o.x, o.y).y;
            if foot.y < 0.6 || steep < if h < 3.0 { 0.60 } else { 0.74 } || bad(o) || done.iter().any(|q| q.distance(o) < 0.55 + 0.21 * h) || !free(&full, foot, 0.5 + h * 0.18, h) {
                continue;
            }
            done.push(o);
            if e(4) < firs && h > 1.2 { fir(k, foot, h, 24000 + i * 97 + j, false) } else { tree(k, foot, h, 24000 + i * 97 + j, false) }
        }
    }
    for i in 0..9000 {
        let d = |c: i32| dice(i, 400 + c);
        let q = vec2(mix(-72.0, 72.0, d(1)), mix(-80.0, 88.0, d(2)));
        let p = at(q.x, q.y);
        let foot = v3(p.x, g.at(p.x, p.y), p.y);
        let h = 0.8 + 1.5 * d(3).powi(2);
        let near = !free(&full, foot, 1.9, 0.6) && free(&full, foot, 0.25 + 0.30 * h, h);
        if !near || lane(q) || rails(q, p) < 0.8 || PUDDLES.iter().any(|l| ((q - vec2(l.0, l.1)) / vec2(l.2, l.3)).length() < 1.2) || d(4) > 0.85 * smooth(0.0, 0.45, noise2(p.x / 7.0, p.y / 7.0, 63.0)) || g.slope(p.x, p.y).y < 0.8 || done.iter().any(|o| o.distance(p) < 0.9 + 0.3 * h) {
            continue;
        }
        done.push(p);
        tree(k, foot, h, 14000 + i, false);
    }
}

/// What the courses pass, see route.rs.
#[cfg(test)]
pub fn routes(g: &dyn Fn(f32, f32) -> f32) -> (Vec<super::route::Route>, f32, Option<f32>, &'static str) {
    let p = |u: f32, w: f32, h: f32| { let q = at(u, w); v3(q.x, g(q.x, q.y).max(0.0) + h, q.y) };
    let m = |x: f32, z: f32, h: f32| v3(x, g(x, z).max(0.0) + h, z);
    let a = |x: f32, z: f32, y: f32| v3(x, y, z);
    let run = |l: &[&[Vec3]]| std::iter::once(p(PAD.0 - 13.0, PAD.1, 3.4)).chain(l.iter().flat_map(|l| l.iter().copied())).collect::<Vec<_>>();
    let back = |l: &[Vec3]| l.iter().rev().copied().collect::<Vec<_>>();
    // through the tunnel, the bins, the winder house, the changing house, below the crusher and the tower
    let ore = [p(-63.0, 20.0, 3.4), p(-52.6, 20.0, 2.6), p(-40.0, 20.0, 2.6), p(-27.4, 20.0, 2.6), p(-11.0, 20.0, 3.8)];
    let bins = [p(4.0, -58.0, 3.6), p(18.0, -58.0, 2.5), p(36.0, -58.0, 2.5), p(54.0, -58.0, 2.5), p(70.0, -58.0, 4.2)];
    let wind = [p(-20.0, 44.0, 3.4), p(-8.2, 44.0, 2.6), p(8.2, 44.0, 2.6), p(21.0, 44.0, 3.8)];
    let dry = [p(18.0, 47.0, 3.8), p(27.4, 47.0, 2.5), p(42.0, 47.0, 2.6), p(56.6, 47.0, 2.5), p(70.0, 47.0, 4.0)];
    let mill = [p(-39.5, -48.0, 3.8), p(-39.5, -32.0, 2.8), p(-39.5, -20.0, 2.8), p(-38.4, -13.0, 3.6), p(-28.0, -5.0, 4.8)];
    let shaft = [p(0.0, -44.0, 4.4), p(0.0, -26.0, 3.0), p(0.0, -18.0, 3.0), p(0.0, -2.0, 4.0), p(0.0, 14.0, 4.6)];
    let cross = [p(22.0, -22.0, 4.2), p(4.0, -22.0, 3.0), p(-4.0, -22.0, 3.0), p(-11.5, -25.5, 4.2), p(-18.0, -37.0, 4.6)];
    // between the frames of the trestle: below its second and third storey
    let (jx, jz, ..) = JETTY;
    let bay = |i: f32| jz + h::SPAN * (i + 0.5);
    let under = |i: f32, y: f32, e: f32| [a(jx - 20.0 * e, bay(i), y), a(jx, bay(i), y), a(jx + 20.0 * e, bay(i), y)];
    let ring = |c: Vec2, r: f32, from: f32, n: usize, y0: f32, y1: f32| (0..=n).map(|i| { let t = from + FRAC_PI_2 * i as f32; a(c.x + r * t.cos(), c.y + r * t.sin(), mix(y0, y1, i as f32 / n as f32)) }).collect::<Vec<_>>();
    let (tower, tank) = (at(SHAFT.0, SHAFT.1 + 3.0), at(TANK.0, TANK.1));
    let out = [m(-118.0, 60.0, 5.0), m(-114.0, 100.0, 5.0), m(-112.0, 134.0, 4.0)];
    let home = [m(-50.0, 128.0, 5.0), m(-56.0, 96.0, 5.0), m(-60.0, 60.0, 5.0), m(-66.0, 26.0, 5.0)];
    let list: Vec<(&str, Vec<Vec3>)> = vec![
        ("RedDustRun", run(&[&[p(-46.0, 66.0, 4.0), p(-64.0, 54.0, 4.2), p(-74.0, 38.0, 4.2), p(-73.0, 24.0, 4.0)], &ore, &[p(8.0, 24.0, 4.4), p(12.0, 4.0, 4.4)], &cross[1..], &[p(-13.0, -50.0, 4.4), p(1.0, -57.0, 4.0)], &bins[1..], &[p(68.0, -34.0, 5.0), p(64.0, -8.0, 5.0), p(66.0, 24.0, 5.0), p(74.0, 42.0, 4.6)], &back(&dry)[1..], &[p(18.0, 60.0, 4.0)]])),
        ("HeadframeHustle", run(&[&[p(-34.0, 70.0, 4.2), p(-38.0, 56.0, 4.2), p(-31.0, 45.5, 4.0)], &wind, &[p(21.0, 30.0, 4.6), p(24.0, 10.0, 4.6), p(24.0, -12.0, 4.4)], &cross[1..], &[p(-13.0, -49.0, 4.6), p(-2.0, -48.0, 4.6)], &shaft[1..], &[p(12.0, 24.0, 4.6), p(20.0, 38.0, 4.2)], &dry[1..]])),
        ("TrestleTangle", run(&[&[p(-29.0, 85.0, 4.6), p(-26.0, 106.0, 5.0)], &out, &under(7.0, 33.0, 1.0), &[a(-45.0, 166.0, 27.0), a(-46.0, 180.0, 21.0)], &under(10.0, 20.2, -1.0), &[a(-122.0, 188.0, 24.0), a(-136.0, 176.0, 33.0), a(-152.0, 150.0, 42.0), m(-158.0, 118.0, 6.0), m(-150.0, 84.0, 5.0), m(-134.0, 58.0, 5.0)], &[p(-34.0, 62.0, 5.0)]])),
        ("CageDrop", run(&[&[p(-30.0, 60.0, 6.0), p(-26.0, 34.0, 14.0), p(-22.0, 8.0, 23.0)], &ring(tower, 17.0, std::f32::consts::PI, 6, FLAT + 28.0, FLAT + 44.0), &[p(30.0, -20.0, 26.0), p(34.0, 6.0, 14.0), p(26.0, 28.0, 7.0), p(18.0, 38.0, 4.6)], &dry[1..], &[p(66.0, 66.0, 4.6), p(40.0, 70.0, 4.4), p(16.0, 66.0, 4.0)]])),
        ("OreRoad", run(&[&[p(-46.0, 66.0, 4.0), p(-64.0, 54.0, 4.2), p(-74.0, 38.0, 4.2), p(-73.0, 24.0, 4.0)], &ore, &[p(8.0, 24.0, 4.4), p(14.0, 40.0, 4.2)]])),
        ("BinRunner", run(&[&[p(-20.0, 56.0, 5.0), p(-14.0, 30.0, 5.0), p(-14.0, 4.0, 5.0), p(-14.0, -18.0, 5.0), p(-13.0, -42.0, 4.6), p(-4.0, -56.0, 4.2)], &bins])),
        ("WindersWindow", run(&[&[p(-34.0, 70.0, 4.2), p(-38.0, 56.0, 4.2), p(-31.0, 45.5, 4.0)], &wind, &[p(21.0, 30.0, 4.6), p(24.0, 10.0, 4.6), p(12.0, 2.0, 4.6), p(-10.0, 12.0, 4.6), p(-16.0, 32.0, 4.6)]])),
        ("ChangeOfShift", run(&[&[p(-26.0, 70.0, 4.0), p(-20.0, 60.0, 4.0), p(-3.0, 66.0, 4.4), p(12.0, 60.0, 4.2)], &dry[1..], &[p(70.0, 66.0, 4.6), p(44.0, 70.0, 4.4), p(20.0, 70.0, 4.0)]])),
        ("CrusherCrawl", run(&[&[p(-30.0, 66.0, 5.0), p(-60.0, 54.0, 5.0), p(-64.0, 20.0, 5.0), p(-64.0, -14.0, 5.0), p(-56.0, -44.0, 5.0)], &mill])),
        ("RakesAndRust", run(&[&[p(-24.0, 60.0, 5.0), p(-16.0, 30.0, 6.0), p(8.0, 20.0, 7.0)], &ring(tank, 17.5, 2.6, 6, FLAT + 5.0, FLAT + 9.0)])),
        ("UpTheTower", run(&[&[p(-30.0, 60.0, 6.0), p(-26.0, 34.0, 14.0), p(-22.0, 8.0, 22.0)], &ring(tower, 17.0, std::f32::consts::PI, 8, FLAT + 27.0, FLAT + 49.0)])),
        ("LakesideLoop", run(&[&[p(-29.0, 85.0, 4.6), p(-26.0, 106.0, 5.0)], &out, &[a(-108.0, 172.0, 24.0), a(-96.0, 206.0, 10.0), a(-66.0, 214.0, 7.0), a(-34.0, 196.0, 12.0), a(-20.0, 166.0, 26.0), m(-26.0, 132.0, 6.0)], &home[1..]])),
        ("ThreadTheTimber", run(&[&[p(-29.0, 85.0, 4.6), p(-26.0, 106.0, 5.0)], &out, &under(7.0, 33.0, 1.0), &[a(-46.0, 150.0, 37.0), m(-47.0, 120.0, 6.0)], &home[1..]])),
        ("ShovelShuffle", run(&[&[p(-30.0, 62.0, 5.0), m(-150.0, 40.0, 5.0), m(-166.0, 78.0, 5.0), m(-164.0, 112.0, 5.0), m(-156.0, 136.0, 6.0), m(-132.0, 142.0, 6.0), m(-110.0, 134.0, 6.0), m(-104.0, 108.0, 5.0), m(-116.0, 76.0, 5.0), m(-118.0, 46.0, 5.0)]])),
        ("UnderTheWheels", run(&[&[p(-26.0, 60.0, 5.0), p(-15.0, 34.0, 5.0), p(-14.0, 6.0, 5.0), p(-15.0, -20.0, 5.0), p(-14.0, -44.0, 5.0), p(-4.0, -56.0, 4.8)], &shaft[..], &[p(12.0, 26.0, 4.6)]])),
        ("NightShift", run(&[&[p(-46.0, 68.0, 4.4), p(-62.0, 48.0, 4.4), p(-62.0, 0.0, 4.4), p(-56.0, -40.0, 4.4), p(-24.0, -42.0, 4.4), p(4.0, -46.0, 4.6), p(18.0, -30.0, 4.6), p(22.0, 0.0, 4.6), p(20.0, 34.0, 4.4), p(18.0, 60.0, 4.4), p(4.0, 70.0, 4.0)]])),
    ];
    (list, 13.0, None, "src/places/lode_courses.in")
}

#[test]
#[ignore]
fn bake_lode() {
    crate::look::shade::bake(&make().1, &std::env::var("LIGHT").expect("LIGHT: where to write"));
}

#[test]
fn the_lake_is_the_one_of_the_data() {
    assert_eq!(floats(&data(NAME).j["lakes"]), LAKES.concat());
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

#[cfg(test)]
pub fn probes() -> (Vec<(Vec3, Vec3)>, Vec<Vec3>) {
    let open = vec![
        // through the tunnel, the bins, the winder house, the changing house, the tower, the crusher, the trestle
        (v(-54.0, 20.0, FLAT + 2.6), v(-26.0, 20.0, FLAT + 2.6)),
        (v(18.0, -58.0, FLAT + 2.6), v(54.0, -58.0, FLAT + 2.6)),
        (v(-10.0, 44.0, FLAT + 2.6), v(10.0, 44.0, FLAT + 2.6)),
        (v(28.0, 47.0, FLAT + 2.6), v(56.0, 47.0, FLAT + 2.6)),
        (v(0.0, -30.0, FLAT + 3.0), v(0.0, -10.0, FLAT + 3.0)),
        (v(-39.5, -36.0, FLAT + 2.8), v(-39.5, -16.0, FLAT + 2.8)),
        (v3(JETTY.0 - 9.0, 33.0, JETTY.1 + h::SPAN * 7.5), v3(JETTY.0 + 9.0, 33.0, JETTY.1 + h::SPAN * 7.5)),
    ];
    (open, vec![v(0.0, 20.0, FLAT - 3.0), v(HEAP.0, HEAP.1 + 12.0, FLAT + 4.0)])
}
