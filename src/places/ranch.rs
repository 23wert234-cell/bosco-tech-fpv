//! A cattle ranch on the open prairie: barn, hay shed, pens, bins and an
//! elevator for grain, a ring for riders, a bridge of steel over the creek. The
//! ground is surveyed (open data of USGS, tools/look_fetch_us.py,
//! tools/look_land.py, docs/PLACES.md); what stands on it is made up.
use super::scape::*;
use super::*;
use crate::look::kit::{v3, Kind, Kit};
use crate::look::parts::{self, dice, fir, tree};
use crate::look::ranch as r;
use crate::look::{iron, Ground, Scene, ASPHALT, CLIFF, GRASS, GRAVEL, RANCHES};
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const NAME: &str = "PrairieRanch";

pub const COURSES: &[Course] = &include!("ranch_courses.in");

/// Middle of the yard, the barn; u runs east along it, w south.
const MID: Vec2 = Vec2::new(-38.0, 4.0);
const TURN: f32 = 0.10;
/// Heights of the yard, the house, the bins, the ring.
const YARD: f32 = 4.0;
const HOME: f32 = 5.6;
const BINS: f32 = 5.5;
const RING: f32 = 2.3;

const SHED: (f32, f32) = (24.0, -4.0);
const SILOS: [(f32, f32, f32, f32); 2] = [(11.8, -7.5, 2.7, 13.5), (11.8, -1.2, 2.4, 11.0)];
const HOUSE: (f32, f32) = (8.0, -51.0);
const LIFT: (f32, f32) = (-60.0, 6.0);
/// Middle of the way through the elevator.
const DRIVE: f32 = -68.35;
const TANKS: (f32, f32) = (-80.0, 14.0);
/// The ring: its middle, half sizes; the chutes stand at its north side.
const OVAL: (f32, f32, f32, f32) = (-24.0, 58.0, 22.0, 15.0);
const CHUTES: (f32, f32) = (-24.0, 41.4);
const PENS: (f32, f32, f32, f32) = (-29.0, -11.5, -17.0, 17.0);
const PUMP: (f32, f32) = (-10.0, -36.0);
const PAD: (f32, f32) = (27.0, 50.0);
/// The bridge, on the map: where it starts, z, how long, its deck.
const BRIDGE: (f32, f32, f32, f32) = (11.6, 36.0, 16.8, 2.15);
const PORTAL: (f32, f32) = (3.0, 36.0);
const POND: (f32, f32) = (24.0, 106.0);
const POOL: f32 = -0.3;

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

fn n2(p: Vec2, a: f32, k: f32) -> f32 {
    noise2(p.x / a, p.y / a, k)
}

const CREEK: [(f32, f32); 13] = [(38.0, -470.0), (60.0, -330.0), (40.0, -240.0), (29.0, -170.0), (26.0, -128.0), (23.0, -92.0), (19.0, -62.0), (22.0, -24.0), (19.0, 8.0), (20.0, 36.0), (20.5, 58.0), (25.0, 78.0), (24.0, 96.0)];

/// Metres from the middle of the creek; it winds a little.
fn creek(p: Vec2) -> f32 {
    let q = p + vec2(1.9 * (p.y / 11.0).sin() + 0.8 * (p.y / 4.3).sin(), 0.0) * smooth(4.0, 12.0, (p.y - BRIDGE.1).abs());
    off_line(&CREEK.map(|c| vec2(c.0, c.1)), q)
}

/// Below 1 in the pond.
fn pond(p: Vec2) -> f32 {
    ((p.x - POND.0) / 18.5).hypot((p.y - POND.1) / 14.5) + 0.16 * n2(p, 6.0, 16.0)
}

/// Metres outside of the ring's fence, about.
fn ring(q: Vec2) -> f32 {
    (((q.x - OVAL.0) / OVAL.2).hypot((q.y - OVAL.1) / OVAL.3) - 1.0) * (OVAL.2 + OVAL.3) * 0.5
}

fn pens(q: Vec2) -> f32 {
    off(q, ((PENS.0 + PENS.1) * 0.5, 0.0), (PENS.1 - PENS.0) * 0.5, PENS.3)
}

/// Metres to the nearest building, about.
fn built(q: Vec2) -> f32 {
    off(q, (0.0, 0.0), 7.1, 14.1)
        .min(off(q, SHED, 6.9, 15.2))
        .min(off(q, HOUSE, 7.2, 6.6))
        .min(off(q, (LIFT.0 - 3.4, LIFT.1), 8.6, 8.2))
        .min(off(q, (TANKS.0, 6.5), 5.0, 18.5))
        .min(off(q, (-20.0, 78.0), 21.0, 5.0))
        .min(off(q, PUMP, 2.6, 2.6))
        .min(SILOS.iter().map(|s| (q - vec2(s.0, s.1)).length() - s.2 - 0.3).fold(f32::MAX, f32::min))
}

/// Metres outside of what is trodden bare around the buildings.
fn yard(q: Vec2) -> f32 {
    off(q, (0.0, 2.0), 41.0, 27.0).min(off(q, (-70.0, 2.0), 19.0, 27.0)).min(off(q, (-24.0, 57.0), 28.0, 24.0)).min(off(q, (20.0, 44.0), 22.0, 14.0)).min(off(q, (8.0, -46.0), 14.0, 12.0))
}

/// Metres outside of the lanes, and from the middle of the nearest.
fn road(q: Vec2) -> (f32, f32) {
    let l = [
        (q.y - 29.5 - 0.9 * (q.x / 17.0).sin(), -66.0, 44.0, q.x),
        (q.x - 36.5 - 0.8 * (q.y / 13.0).sin(), -30.0, 30.0, q.y),
        (q.x + 34.5 - 0.8 * (q.y / 13.0).sin(), -26.0, 30.0, q.y),
        (q.y + 29.0 - 1.1 * (q.x / 15.0).sin(), -36.0, 37.0, q.x),
        (q.x - DRIVE, -24.0, 30.0, q.y),
    ];
    l.into_iter().map(|(o, a, b, t)| ((o.abs() - 2.4).max(a - t).max(t - b), o)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap()
}

/// Middle lines of the ways across the prairie.
fn ways() -> Vec<Vec<Vec2>> {
    let l = |l: &[(f32, f32)]| l.iter().map(|p| vec2(p.0, p.1)).collect::<Vec<_>>();
    vec![
        l(&[(470.0, -96.0), (380.0, -40.0), (300.0, 4.0), (200.0, 34.0), (110.0, 41.0), (60.0, 37.0), (44.0, 36.0), (28.0, 36.0)]),
        l(&[(12.0, 36.0), (3.0, 36.0), (-4.0, 34.0)]),
        vec![at(-66.0, 29.5), vec2(-150.0, 44.0), vec2(-240.0, 60.0), vec2(-330.0, 30.0), vec2(-470.0, 44.0)],
        vec![at(36.0, -30.0), vec2(2.0, -60.0), vec2(4.0, -120.0), vec2(-20.0, -220.0), vec2(-10.0, -330.0), vec2(-40.0, -470.0)],
        l(&[(60.0, 37.0), (66.0, 70.0), (58.0, 110.0), (64.0, 170.0), (90.0, 260.0), (80.0, 470.0)]),
    ]
}

/// Where water stands: middle, half sizes.
const PUDDLES: [(f32, f32, f32, f32); 11] = [
    (-20.0, -9.5, 3.4, 1.5), (-24.0, 12.5, 1.5, 2.6), (-33.6, 6.0, 1.3, 3.4), (36.2, 13.0, 1.2, 3.8), (15.0, 24.0, 2.8, 1.4), (-46.0, 29.6, 4.0, 1.2),
    (30.0, 31.0, 3.0, 1.1), (-68.4, 20.5, 1.1, 2.4), (-37.0, 48.0, 2.4, 1.6), (10.0, 21.0, 1.8, 1.0), (-5.0, -36.0, 2.2, 1.5),
];

/// The bank stays below the steel of the bridge.
fn cap(p: Vec2) -> f32 {
    let (x, z, l, y) = BRIDGE;
    if p.x > x - 0.4 && p.x < x + l + 0.4 { y - 0.75 + 0.7 * ((p.y - z).abs() - 3.4).max(0.0) } else { f32::MAX }
}

fn dig(p: Vec2) -> f32 {
    let w = pond(p);
    if w < 1.25 {
        return 1.75 * smooth(1.05, 0.78, w);
    }
    let c = creek(p);
    if c < 6.0 {
        let deep = mix(1.65, 0.35, smooth(56.0, 78.0, p.y)) * smooth(-330.0, -200.0, p.y);
        let wide = 3.4 + 0.9 * n2(p, 9.0, 17.0);
        return deep * smooth(wide, 0.9, c) + 0.10 * n2(p, 1.7, 18.0) * smooth(4.0, 2.0, c);
    }
    let q = uw(p);
    if yard(q) > 5.0 {
        return 0.0;
    }
    let (out, o) = road(q);
    let rut = if out < 0.0 { 0.09 * smooth(0.6, 0.15, (o.abs() - 1.0).abs()) * smooth(0.0, -0.8, out) } else { 0.0 };
    let near = |l: &(f32, f32, f32, f32)| ((q - vec2(l.0, l.1)) / vec2(l.2, l.3)).length();
    let pool = PUDDLES.iter().map(near).fold(9.0, f32::min);
    let hump = 0.22 * n2(q, 13.0, 24.0) + 0.08 * n2(q, 3.7, 25.0);
    // hooves
    let hoof = if pens(q) < 0.0 { 0.05 * n2(p, 0.8, 26.0) } else { 0.0 };
    0.12 * smooth(1.25, 0.35, pool) + (rut + hoof + hump * smooth(0.0, 1.5, out) * smooth(1.0, 2.4, pool)) * smooth(0.3, 4.0, built(q)) * smooth(5.0, -4.0, yard(q))
}

fn blend(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| mix(a[i], b[i], t.clamp(0.0, 1.0)))
}

/// Straw nearly everywhere, bare soil in washes, rock at the bluffs.
fn soil(c: [f32; 3], steep: f32, p: Vec2) -> (u8, f32) {
    let bare = smooth(150.0, 190.0, (c[0] + c[1]) * 0.5 + 24.0 * n2(p, 14.0, 71.0) + 12.0 * n2(p, 3.1, 72.0));
    if steep > 1.40 + 0.2 * n2(p, 8.0, 73.0) {
        (CLIFF, 1.0)
    } else if bare < 0.5 {
        (GRASS, 0.95 - 0.7 * bare)
    } else {
        (GRAVEL, 0.10 + 0.6 * smooth(-0.3, 0.4, n2(p, 4.0, 74.0)))
    }
}

fn own(p: Vec2) -> Option<Own> {
    let n = |a: f32, k: f32| n2(p, a, k);
    let make = |kind: u8, share: f32, col: [f32; 3], much: f32, short: bool| Some(Own { kind, share, col, much, short });
    let rough = 0.6 * n(1.8, 31.0) + 0.3 * n(0.6, 32.0);
    let w = pond(p) + 0.05 * rough;
    if w < 1.22 {
        // mud the cattle trod, green behind it
        let c = blend([104.0, 88.0, 66.0], [66.0, 60.0, 46.0], smooth(1.06, 0.92, w));
        return if w > 1.10 && n(2.3, 33.0) > -0.1 { make(GRASS, 0.8, [102.0, 112.0, 62.0], 0.85, false) } else { make(GRAVEL, 0.12, c, 0.95, true) };
    }
    let c = creek(p) + 0.9 * rough;
    if c < 7.0 && p.y > -300.0 && p.y < 100.0 {
        if c < 1.3 {
            let wet = smooth(-0.1, 0.35, n(3.1, 34.0));
            return make(GRAVEL, 0.35 + 0.5 * n(2.1, 35.0).abs(), blend([122.0, 108.0, 86.0], [70.0, 62.0, 48.0], wet), 0.92, true);
        }
        if c < 3.0 && n(2.7, 36.0) > 0.12 {
            // the bank broke off
            return make(GRAVEL, 0.08, [142.0, 118.0, 90.0], 0.85, true);
        }
        let green = smooth(7.0, 4.0, c);
        return make(GRASS, 0.9, blend([128.0, 122.0, 74.0], [86.0, 104.0, 52.0], 0.5 + 0.8 * n(5.0, 37.0)), 0.75 * green, false);
    }
    let q = uw(p);
    let side = yard(q) + 2.2 * rough + 5.0 * n(9.0, 38.0);
    if side > 2.0 {
        return None;
    }
    let much = smooth(2.0, -5.0, side);
    // floors of concrete below the elevator and the bins, trodden straw in the shed
    let slab = off(q, (LIFT.0 - 3.4, LIFT.1), 9.2, 9.6).min(off(q, (TANKS.0, 6.5), 5.6, 19.4)) + 0.5 * rough;
    if slab < 0.0 {
        let dirt = smooth(-0.15, 0.45, n(5.0, 41.0) + 0.5 * n(1.5, 42.0) + 0.3 * smooth(-1.5, 0.0, slab));
        return make(ASPHALT, 0.9 - 0.7 * dirt, blend([158.0, 152.0, 140.0], [134.0, 114.0, 88.0], dirt), 1.0, true);
    }
    let wet = PUDDLES.iter().map(|l| ((q - vec2(l.0, l.1)) / vec2(l.2, l.3)).length()).fold(9.0, f32::min);
    let mut c = blend([156.0, 132.0, 100.0], [126.0, 104.0, 78.0], 0.5 + 0.9 * n(11.0, 43.0) + 0.3 * n(1.4, 44.0));
    if ring(q) < 0.3 {
        // sand of the ring, raked by hooves
        let c = blend([170.0, 146.0, 110.0], [146.0, 122.0, 92.0], 0.5 + 0.7 * n(4.0, 45.0) + 0.3 * n(0.9, 46.0));
        return make(GRAVEL, 0.05, c, 1.0, true);
    }
    let straw = smooth(3.4, 0.4, off(q, SHED, 5.0, 16.0)).max(0.7 * smooth(3.0, 0.0, off(q, (0.0, 0.0), 6.0, 16.0))) * smooth(-0.35, 0.25, n(2.6, 47.0) + 0.4 * n(0.8, 48.0));
    let mud = smooth(1.0, -1.0, pens(q)) * smooth(-0.3, 0.3, n(6.0, 49.0) + 0.2);
    c = blend(c, [96.0, 78.0, 58.0], 0.8 * mud.max(smooth(1.6, 0.8, wet)));
    if straw > 0.5 {
        return make(GRASS, 0.35 + 0.5 * straw, blend(c, [192.0, 168.0, 112.0], 0.75 * straw), much, true);
    }
    let (out, o) = road(q);
    let lush = (0.36 + 0.5 * n(12.0, 51.0) + 0.3 * n(3.7, 52.0) + 0.2 * n(1.1, 53.0) + 0.35 * smooth(-6.0, 1.0, side)) * smooth(0.9, 1.7, wet) * (1.0 - mud);
    if out + 0.8 * rough < 0.0 {
        let rut = smooth(0.75, 0.2, (o.abs() - 1.0).abs() + 0.3 * rough);
        let c = blend(blend(c, [166.0, 142.0, 110.0], 0.6), [116.0, 94.0, 70.0], 0.7 * rut);
        if smooth(0.6, 0.1, o.abs() + 0.3 * rough) * smooth(0.25, 0.7, lush) > 0.5 {
            return make(GRASS, 0.7, blend(c, [150.0, 138.0, 88.0], 0.7), much, true);
        }
        return make(GRAVEL, 0.10 + 0.6 * smooth(-0.3, 0.4, n(2.6, 54.0)) * (1.0 - rut), c, much, true);
    }
    if lush > 0.5 {
        let green = blend([168.0, 152.0, 98.0], [110.0, 116.0, 64.0], 0.35 + 0.9 * n(5.0, 55.0) + 0.3 * smooth(0.0, 6.0, -q.y - 38.0));
        return make(GRASS, smooth(0.45, 0.9, lush), blend(c, green, 0.4 + 0.55 * smooth(0.5, 0.9, lush)), much, false);
    }
    make(GRAVEL, 0.05 + 0.45 * smooth(-0.2, 0.4, n(4.0, 56.0) + 0.4 * n(1.2, 57.0)), c, much, true)
}

fn spec() -> Spec {
    let flat = |(u, w): (f32, f32), a: f32, b: f32, y: f32, rim: f32| { let p = at(u, w); Flat { x: p.x, z: p.y, yaw: TURN, a, b, y, rim, worn: 0.0 } };
    let p = at(PAD.0, PAD.1);
    let (bx, bz, bl, by) = BRIDGE;
    let mut pools: Vec<[f32; 5]> = PUDDLES.iter().map(|(u, w, a, b)| { let p = at(*u, *w); [p.x, p.y, *a, *b, -TURN] }).collect();
    // what is left of the creek
    pools.extend([(-120.0, 6.0), (-97.0, 5.0), (-70.0, 7.0), (-44.0, 5.0), (-18.0, 6.5), (6.0, 5.0), (30.0, 6.0), (52.0, 5.0), (70.0, 6.0)].map(|(z, l): (f32, f32)| {
        let x = (0..160).map(|i| 5.0 + 0.2 * i as f32).min_by(|a, b| creek(vec2(*a, z)).total_cmp(&creek(vec2(*b, z)))).unwrap();
        [x, z, 0.85, l, 0.0]
    }));
    Spec {
        name: NAME,
        style: &RANCHES,
        sheet: 1,
        flats: vec![
            flat((0.0, 0.0), 42.0, 24.0, YARD, 9.0),
            flat(HOUSE, 12.0, 10.0, HOME, 8.0),
            flat(PUMP, 4.6, 3.6, 5.6, 5.0),
            flat((-70.0, 2.0), 19.0, 26.0, BINS, 9.0),
            flat((-24.0, 60.0), 30.0, 28.0, RING, 9.0),
            flat(PAD, 7.0, 6.0, 1.7, 8.0),
            Flat { x: bx - 4.0, z: bz, yaw: 0.0, a: 3.4, b: 3.0, y: by - 0.03, rim: 6.0, worn: 0.0 },
            Flat { x: bx + bl + 4.0, z: bz, yaw: 0.0, a: 3.4, b: 3.0, y: by - 0.03, rim: 6.0, worn: 0.0 },
            // the dam holds it
            Flat { x: POND.0, z: POND.1, yaw: 0.0, a: 22.0, b: 18.0, y: 0.15, rim: 9.0, worn: 0.0 },
        ],
        ways: ways().into_iter().map(|line| Way { line, w: 2.2, kind: GRAVEL, col: [172.0, 148.0, 114.0] }).collect(),
        crags: 0.9,
        crag_at: |_| 1.0,
        treads: 0.0,
        pools,
        rubble: vec![[18.0, -70.0, 9.0], [21.0, -20.0, 7.0], [20.0, 20.0, 7.0]],
        clear: std::iter::once([p.x, p.y, 14.0]).chain((0..6).map(|i| [-104.0 + 22.0 * i as f32, 10.0, 34.0])).collect(),
        stones: (0.06, [0.56, 0.52, 0.45]),
        kind: soil,
        own,
        dig,
        cap,
        firs: 0.0,
        grass: true,
        sharp: (v3(-134.0, -2.0, -66.0), v3(48.0, 34.0, 92.0)),
        around: [[0.13, 0.17, 0.08], [0.36, 0.33, 0.20], [0.46, 0.42, 0.34]],
        bare: 2000.0,
        lakes: vec![[POOL, POND.0 - 20.5, POND.1 - 16.5, POND.0 + 20.5, POND.1 + 16.5]],
    }
}

pub(super) fn plan() -> Plan {
    let col = Color::new(0.09, 0.18, 0.25, 1.0);
    let water = spec().lakes.iter().map(|l| (v3((l[1] + l[3]) * 0.5, l[0] - 0.5, (l[2] + l[4]) * 0.5), v3(l[3] - l[1], 1.0, l[4] - l[2]), col)).collect();
    super::scape::plan(make(), water, (at(PAD.0, PAD.1), at(PAD.0, PAD.1 - 1.0) - at(PAD.0, PAD.1)))
}

/// Corners and triangles of all of it, a little more than there are.
const ROOM: (usize, usize) = (2_600_000, 1_600_000);

/// Fences of boards: around the pens and between them, and at the ring.
fn corral() -> Vec<Vec<(f32, f32)>> {
    let (a, b, c, d) = PENS;
    let mut l = vec![
        vec![(a + 4.2, c), (b, c), (b, -3.6)],
        vec![(b, 0.6), (b, d), (a, d), (a, 4.0)],
        vec![(a, -1.4), (a, c), (a + 0.05, c)],
        vec![(a + 0.05, -5.0), (b - 6.0, -5.0)],
        vec![(a + 6.0, 6.0), (b - 0.05, 6.0)],
    ];
    // the ring: from the chutes round to its gate, on both sides
    for s in [-1.0f32, 1.0] {
        let mut e = vec![(OVAL.0 + s * 11.25, CHUTES.1 + 0.55)];
        for i in 0..=11 {
            let t = mix(-0.86, FRAC_PI_2 - 0.17, i as f32 / 11.0);
            e.push((OVAL.0 + s * OVAL.2 * t.cos(), OVAL.1 + OVAL.3 * t.sin()));
        }
        l.push(e);
    }
    l
}

pub(super) fn make() -> (Vec<f32>, Scene) {
    let mut d = data(NAME);
    let mut s = spec();
    let g = ground(&mut d, &mut s);
    let jobs: Vec<usize> = (0..11).collect();
    let mut kit = Kit::new().gather(ROOM, &jobs, |job| {
        let mut k = Kit::new();
        let put = |k: &mut Kit, (u, w): (f32, f32), y: f32, yaw: f32| k.place(v(u, w, y), TURN + yaw);
        let low = |u: f32, w: f32| { let p = at(u, w); g.at(p.x, p.y) };
        let on = |k: &mut Kit, u: f32, w: f32, yaw: f32| { let p = at(u, w); k.place(v3(p.x, g.at(p.x, p.y), p.y), TURN + yaw) };
        match job {
            0 => {
                k.thing("barn", Kind::Stands, &[]);
                put(&mut k, (0.0, 0.0), YARD, 0.0);
                r::barn(&mut k, -0.8);
            }
            1 => {
                k.thing("hay shed", Kind::Stands, &[]);
                put(&mut k, SHED, YARD, 0.0);
                r::hay_shed(&mut k, -0.7);
            }
            2 => {
                k.thing("elevator", Kind::Stands, &[]);
                put(&mut k, LIFT, BINS, 0.0);
                r::elevator(&mut k, -0.8);
            }
            3 => {
                k.thing("bins", Kind::Stands, &[]);
                put(&mut k, TANKS, BINS, FRAC_PI_2);
                r::bins(&mut k, -0.7);
            }
            4 => {
                for (i, (u, w, a, h)) in SILOS.into_iter().enumerate() {
                    k.thing(format!("silo {i}"), Kind::Stands, &[]);
                    put(&mut k, (u, w), YARD, 0.4 + PI * i as f32);
                    r::silo(&mut k, a, h, -0.7);
                }
                k.thing("house", Kind::Stands, &[]);
                put(&mut k, HOUSE, HOME, 0.0);
                r::homestead(&mut k, -0.8);
            }
            5 => {
                let (x, z, l, y) = BRIDGE;
                k.thing("bridge", Kind::Stands, &[]);
                k.place(v3(x, y, z), 0.0);
                r::truss(&mut k, l, &|e| g.at(x + e, z) - y);
                k.thing("portal", Kind::Stands, &[]);
                k.place(v3(PORTAL.0, g.at(PORTAL.0, PORTAL.1), PORTAL.1), FRAC_PI_2);
                r::portal(&mut k, 4.2, 5.8);
            }
            6 => {
                k.thing("chutes", Kind::Stands, &["rails"]);
                put(&mut k, CHUTES, RING, 0.0);
                r::chutes(&mut k);
                for (i, (u, l)) in [(-9.0f32, 11.2f32), (-28.6, 11.2)].into_iter().enumerate() {
                    k.thing(format!("stand {i}"), Kind::Stands, &[]);
                    put(&mut k, (u, 76.0), RING, PI);
                    r::stand(&mut k, l, 30 + 9 * i as i32);
                }
                for (i, (u, w)) in [(-46.5f32, 45.0f32), (-1.5, 45.0), (-46.5, 71.0), (-1.5, 71.0)].into_iter().enumerate() {
                    k.thing(format!("light {i}"), Kind::Stands, &[]);
                    let to = vec2(OVAL.0 - u, OVAL.1 - w);
                    on(&mut k, u, w, (-to.y).atan2(to.x));
                    r::flood(&mut k, 8.5);
                }
            }
            7 => {
                for (i, l) in corral().into_iter().enumerate() {
                    k.thing(format!("rails {i}"), Kind::Stands, &["rails", "chutes", "gate"]);
                    k.place(Vec3::ZERO, 0.0);
                    r::rails(&mut k, &l.iter().map(|p| at(p.0, p.1)).collect::<Vec<_>>(), &|x, z| g.at(x, z), 3 + i as i32);
                }
                for (i, (u, w, yaw, wide, open)) in [(PENS.1, -3.6f32, -FRAC_PI_2, 4.2f32, 1.9f32), (PENS.0, 4.0, FRAC_PI_2, 5.4, -1.7), (PENS.1 - 6.0, -5.0, 0.0, 5.7, 1.2), (PENS.0, 6.0, 0.0, 6.0, -1.0)].into_iter().enumerate() {
                    k.thing(format!("gate {i}"), Kind::Stands, &["rails"]);
                    on(&mut k, u, w, yaw);
                    r::pen_gate(&mut k, wide, open);
                }
                for (i, (u, w, l)) in [(-25.0f32, -14.6f32, 9.0f32), (-21.5, 2.2, 7.5), (-25.6, 14.4, 11.0)].into_iter().enumerate() {
                    k.thing(format!("bunk {i}"), Kind::Stands, &[]);
                    on(&mut k, u, w, 0.0);
                    r::bunk(&mut k, l, 5 + i as i32);
                }
                for (i, (u, w, a)) in [(-13.4f32, -14.2f32, 1.25f32), (-14.0, 9.6, 1.3), (PUMP.0 + 4.6, PUMP.1 + 0.4, 1.9)].into_iter().enumerate() {
                    k.thing(format!("tank {i}"), Kind::Stands, &[]);
                    on(&mut k, u, w, 0.0);
                    r::tank(&mut k, a);
                }
                k.thing("ramp", Kind::Stands, &["gate", "rails"]);
                on(&mut k, PENS.0 - 1.0, 9.8, PI);
                r::ramp(&mut k);
                k.thing("trailer", Kind::Stands, &["ramp"]);
                on(&mut k, PENS.0 - 9.9, 9.8, -FRAC_PI_2);
                r::trailer(&mut k, [0.50, 0.49, 0.46]);
            }
            8 => {
                k.thing("wind pump", Kind::Stands, &[]);
                on(&mut k, PUMP.0, PUMP.1, 0.0);
                r::windpump(&mut k, 11.0, 0.7);
                k.thing("tractor", Kind::Stands, &[]);
                on(&mut k, 13.4, 14.0, 2.6);
                r::tractor(&mut k, [0.42, 0.13, 0.08]);
                for (i, (u, w, what, yaw)) in [(-49.5f32, -14.0f32, 0usize, 0.4f32), (40.5, -21.0, 1, 1.2), (-90.5, 24.0, 2, 0.2), (15.0, 9.0, 3, 0.6), (-34.0, -23.5, 2, 1.4)].into_iter().enumerate() {
                    k.thing(format!("scrap {i}"), Kind::Stands, &[]);
                    on(&mut k, u, w, yaw);
                    iron::scrap(&mut k, what, 90 + i as i32);
                }
                // bales: a row in the yard, others where they fell from the press
                for i in 0..7 {
                    k.thing(format!("bale {i}"), Kind::Stands, &["bale"]);
                    on(&mut k, 40.9 + 0.1 * (i % 2) as f32, -12.0 + 1.86 * i as f32, 0.04 * (i % 3) as f32);
                    r::round_bale(&mut k, i);
                }
                for i in 0..34 {
                    let d = |c: i32| dice(i, 760 + c);
                    let row = i % 5;
                    let p = vec2(62.0 + 17.0 * row as f32 + 3.0 * d(1), -96.0 + 27.0 * (i / 5) as f32 + 14.0 * d(2) - 8.0);
                    if p.y > 24.0 {
                        continue;
                    }
                    k.thing(format!("bale {}", 20 + i), Kind::Stands, &["bale"]);
                    k.place(v3(p.x, g.at(p.x, p.y) - 0.11, p.y), 0.25 + 0.5 * d(3) + if d(4) < 0.2 { 1.3 } else { 0.0 });
                    r::round_bale(&mut k, 20 + i);
                }
            }
            9 => {
                // wire along the road and around the meadow
                for (i, l) in [
                    vec![(40.0f32, 29.4f32), (60.0, 30.4), (110.0, 34.4), (200.0, 27.4)],
                    vec![(72.0, 44.6), (110.0, 48.0), (200.0, 41.0)],
                    vec![(40.0, 29.4), (39.0, -20.0), (42.0, -110.0), (60.0, -128.0), (150.0, -124.0), (152.0, 24.0)],
                    vec![(-6.0, 88.0), (-60.0, 98.0), (-128.0, 84.0), (-134.0, 48.0)],
                    vec![(-136.0, 38.0), (-132.0, -44.0), (-70.0, -86.0), (-8.0, -84.0)],
                ].into_iter().enumerate() {
                    k.thing(format!("wire {i}"), Kind::Stands, &["wire"]);
                    k.place(Vec3::ZERO, 0.0);
                    r::wire(&mut k, &l.iter().map(|p| vec2(p.0, p.1)).collect::<Vec<_>>(), &|x, z| g.at(x, z), 50 + i as i32);
                }
                // poles that bring the current
                let feet: Vec<Vec3> = [(196.0f32, 45.5f32), (150.0, 50.2), (104.0, 50.6), (56.0, 46.4), (8.0, 44.6)].iter().map(|p| v3(p.0, g.at(p.0, p.1), p.1)).chain([v(45.0, 4.0, low(45.0, 4.0)), v(18.0, -36.0, low(18.0, -36.0))]).collect();
                k.thing("current", Kind::Stands, &[]);
                k.place(Vec3::ZERO, 0.0);
                r::poles(&mut k, &feet);
            }
            _ => {
                k.thing("jetty", Kind::Stands, &[]);
                k.place(v3(POND.0 - 17.5, 0.2, POND.1 + 2.0), 0.0);
                r::landing(&mut k, 7.5, &|x| g.at(POND.0 - 17.5 + x, POND.1 + 2.0) - 0.2);
            }
        }
        k
    });
    kit.sheet = 1;
    woods(&mut kit, ROOM, &g, &d, &s);
    planted(&mut kit, &g);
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

/// From gate to gate, on the map: no tree stands there.
fn lines() -> &'static [Vec<Vec2>] {
    static L: std::sync::OnceLock<Vec<Vec<Vec2>>> = std::sync::OnceLock::new();
    L.get_or_init(|| {
        let f = |l: &[(f32, f32)]| l.iter().map(|p| at(p.0, p.1)).collect::<Vec<_>>();
        let m = |l: &[(f32, f32)]| l.iter().map(|p| vec2(p.0, p.1)).collect::<Vec<_>>();
        vec![
            f(&[(27.0, 50.0), (24.0, 22.0), (24.0, -34.0), (10.0, -36.0), (0.0, -27.0), (0.0, 28.0), (24.0, 30.0)]),
            f(&[(24.0, -34.0), (34.0, -46.0), (30.0, -66.0), (8.0, -70.0), (-14.0, -62.0), (-20.0, -44.0), (0.0, -27.0)]),
            f(&[(-24.0, 28.0), (-24.0, 90.0), (0.0, 88.0), (12.0, 66.0), (27.0, 50.0)]),
            f(&[(DRIVE, -40.0), (DRIVE, 44.0), (-52.0, 40.0)]),
            f(&[(-44.0, -30.0), (-44.0, 40.0)]),
            f(&[(DRIVE, -34.0), (-44.0, -38.0), (-20.0, -44.0)]),
            m(&[(64.0, 36.0), (-10.0, 36.0)]),
            CREEK[3..11].iter().map(|p| vec2(p.0, p.1)).collect(),
            m(&[(20.0, 20.0), (8.0, 24.0), (4.0, 0.0), (8.0, -60.0), (20.0, -100.0)]),
            m(&[(44.0, 110.0), (52.0, 90.0), (50.0, 60.0), (46.0, 38.0)]),
            m(&[(0.0, 60.0), (-2.0, 96.0), (22.0, 128.0), (48.0, 118.0)]),
        ]
    })
}

/// Poplars around the house and along the creek, willows below them, sagebrush
/// and a few junipers on the slopes.
fn planted(k: &mut Kit, g: &Ground) {
    k.end();
    let full = boxes(k);
    k.thing("trees of the ranch", Kind::Grows, &[]);
    let mut done: Vec<(Vec2, f32)> = Vec::new();
    let ways = ways();
    let bad = |p: Vec2, h: f32| lines().iter().any(|l| off_line(l, p) < 3.2 + 0.16 * h) || road(uw(p)).0 < 0.8 + 0.08 * h || ways.iter().any(|l| off_line(l, p) < 3.4 + 0.1 * h) || uw(p).distance(vec2(PAD.0, PAD.1)) < 15.0;
    let mut one = |k: &mut Kit, p: Vec2, h: f32, seed: i32, evergreen: bool| {
        let foot = v3(p.x, g.at(p.x, p.y), p.y);
        if p.x.abs().max(p.y.abs()) > 500.0 || pond(p) < 1.08 || pond(p) < 1.6 && foot.y < POOL + 0.2 || bad(p, h) || !free(&full, foot, 0.5 + h * 0.20, h) || done.iter().any(|q| q.0.distance(p) < 0.6 + 0.17 * (h + q.1)) || g.slope(p.x, p.y).y < 0.62 {
            return;
        }
        done.push((p, h));
        if evergreen { fir(k, foot, h, seed, false) } else { tree(k, foot, h, seed, false) }
    };
    // shelter for the house, two rows of it to the north
    for i in 0..26 {
        let d = |c: i32| dice(i, 800 + c);
        let p = at(-14.0 + 3.6 * (i / 2) as f32 + d(1), -63.5 - 4.6 * (i % 2) as f32 - 1.4 * d(2));
        one(k, p, 7.5 + 5.0 * d(3), 30000 + i, false);
    }
    for (i, (u, w, h)) in [(21.5f32, -47.0f32, 13.0f32), (-5.5, -50.0, 12.0), (20.0, -57.0, 9.5), (-4.5, -58.0, 8.0), (45.0, -14.0, 9.0), (-47.0, 14.0, 8.5), (-46.0, -20.0, 10.0), (6.5, 57.0, 9.0), (9.0, 70.0, 11.0)].into_iter().enumerate() {
        one(k, at(u, w), h, 30100 + i as i32, false);
    }
    // along the creek: tall ones in groups, bushes between
    for i in 0..900 {
        let d = |c: i32| dice(i, 820 + c);
        let z = mix(-300.0, 200.0, d(1));
        let mid = (0..200).map(|j| 0.4 * j as f32).min_by(|a, b| creek(vec2(*a, z.min(94.0))).total_cmp(&creek(vec2(*b, z.min(94.0))))).unwrap();
        let thick = n2(vec2(0.0, z), 26.0, 65.0);
        let far = 3.2 + 9.0 * d(2) * d(3);
        let p = vec2(mid + if d(4) < 0.5 { -far } else { far }, z);
        if d(5) > 0.25 + 0.9 * smooth(-0.2, 0.4, thick) {
            continue;
        }
        let h = if d(6) < 0.34 * smooth(0.0, 0.4, thick) { mix(7.0, 14.0, d(7)) } else { mix(0.9, 3.4, d(7) * d(7)) };
        one(k, p, h, 31000 + i, false);
    }
    // around the pond
    for i in 0..240 {
        let d = |c: i32| dice(i, 840 + c);
        let a = TAU * d(1);
        let p = vec2(POND.0, POND.1) + vec2(a.cos() * 18.5, a.sin() * 14.5) * (1.12 + 0.5 * d(2));
        if n2(p, 11.0, 66.0) < 0.05 {
            continue;
        }
        one(k, p, if d(3) < 0.12 { mix(6.0, 11.0, d(4)) } else { mix(0.8, 2.8, d(4) * d(4)) }, 32000 + i, false);
    }
    // junipers where rock breaks through, low bushes in hollows
    for i in 0..5200 {
        let d = |c: i32| dice(i, 860 + c);
        let p = vec2(mix(-500.0, 500.0, d(1)), mix(-500.0, 500.0, d(2)));
        let steep = 1.0 - g.slope(p.x, p.y).y;
        let much = n2(p, 34.0, 67.0) + 0.5 * n2(p, 9.0, 68.0);
        if yard(uw(p)) < 10.0 || creek(p) < 12.0 && p.y < 200.0 {
            continue;
        }
        if steep > 0.035 && d(3) < smooth(0.0, 0.5, much) * smooth(0.03, 0.12, steep) {
            one(k, p, mix(1.4, 5.5, d(4) * d(4)), 33000 + i, d(5) < 0.75);
        } else if d(3) < 0.16 * smooth(0.25, 0.6, much) {
            one(k, p, mix(0.7, 1.7, d(4)), 33000 + i, false);
        }
    }
}

/// Tall straw and weeds along walls and fences, tufts and crumbs of stone in
/// the yard, rushes at the water.
fn weeds(k: &mut Kit, g: &Ground, lo: Vec2, side: f32, full: &Boxes) {
    const E: f32 = 0.60;
    let mid = lo + side * 0.5;
    let wet = pond(mid) < 2.6 || creek(mid) < side && mid.y < 100.0 && mid.y > -260.0;
    if yard(uw(mid)) > side && !wet {
        return;
    }
    let n = (side / E).round() as i32;
    let e = side / n as f32;
    let (i0, j0) = ((lo.x / e).round() as i32, (lo.y / e).round() as i32);
    for j in j0..j0 + n {
        for i in i0..i0 + n {
            let s = j.wrapping_mul(4099) + i;
            let d = |c: i32| dice(s, c);
            let p = vec2((i as f32 + d(61)) * e, (j as f32 + d(62)) * e);
            if k.v.len() > 62_000 {
                return;
            }
            let q = uw(p);
            let foot = v3(p.x, g.at(p.x, p.y), p.y);
            let slope = g.slope(p.x, p.y);
            let t = 0.80 + 0.35 * d(69);
            let w = pond(p);
            if w < 1.5 {
                // rushes stand in the shallows, in clumps
                if foot.y > POOL - 0.45 && w < 1.16 && w > 0.86 && n2(p, 3.6, 75.0) > 0.0 && d(64) < 0.75 {
                    let z = 0.8 + 0.6 * d(70);
                    parts::tussock(k, foot, (0.26 * z, 1.15 * z), 12, s, Vec3::Y, [0.52 * t, 0.56 * t, 0.40 * t]);
                }
                continue;
            }
            let c = creek(p);
            let bank = p.y < 100.0 && p.y > -260.0 && c < 6.0;
            if !bank && yard(q) > 1.0 {
                continue;
            }
            if bank {
                if d(64) < 0.42 * smooth(0.8, 2.6, c) * smooth(-0.35, 0.25, n2(p, 3.0, 76.0)) && free(full, foot, 0.10, 0.4) {
                    let z = 0.7 + 0.8 * d(70);
                    let dry = d(68) * smooth(1.0, 6.0, c);
                    parts::tussock(k, foot, (0.28 * z, 0.52 * z), 11, s, slope, [mix(0.50, 0.95, dry) * t, mix(0.58, 0.72, dry) * t, 0.46 * t]);
                } else if c < 1.8 && d(65) < 0.10 && free(full, foot, 0.05, 0.3) {
                    parts::stone(k, foot, 0.06 + 0.34 * d(67).powi(3), s, [0.54, 0.51, 0.45]);
                }
                continue;
            }
            let Some(o) = own(p) else { continue };
            let (out, off) = road(q);
            let track = out < 0.0 && off.abs() > 0.5 && off.abs() < 1.5;
            let grass = o.kind == GRASS && !o.short;
            let patch = 0.5 + 0.4 * n2(p, 2.9, 77.0) + 0.3 * n2(p, 9.0, 78.0);
            let wall = d(63) < 0.85 && !free(full, foot, 0.70, 0.4);
            let bare = ring(q) < -1.0 || pens(q) < -0.6;
            let many = if wall { 0.62 } else if track || bare { 0.015 } else if grass { 0.34 } else { 0.03 + 0.30 * smooth(0.5, 0.95, patch) };
            if d(64) > many {
                if !grass && d(65) < 0.10 * patch && free(full, foot, 0.04, 0.2) {
                    parts::stone(k, foot, 0.03 + 0.14 * d(67).powi(4), s, [0.56, 0.52, 0.45]);
                }
                continue;
            }
            if !free(full, foot, 0.10, 0.4) {
                continue;
            }
            let dry = d(68);
            let tint = [mix(0.54, 1.0, dry) * t, mix(0.58, 0.78, dry) * t, mix(0.46, 0.60, dry) * t];
            let z = (0.6 + 0.75 * d(70)) * if wall { 1.5 } else { 1.0 };
            if d(72) < 0.26 {
                parts::herb(k, foot, (0.46 * z, 0.62 * z), [8, 9, 10, 15, 12][(d(73) * 4.99) as usize], s, slope, tint);
            } else {
                parts::tussock(k, foot, (0.24 * z, 0.38 * z), 9, s, slope, tint);
            }
        }
    }
}

/// What the courses pass, see route.rs.
#[cfg(test)]
pub fn routes(g: &dyn Fn(f32, f32) -> f32) -> (Vec<super::route::Route>, f32, Option<f32>, &'static str) {
    let p = |u: f32, w: f32, h: f32| { let q = at(u, w); v3(q.x, g(q.x, q.y).max(0.0) + h, q.y) };
    let f = |u: f32, w: f32, y: f32| v(u, w, y);
    let m = |x: f32, z: f32, h: f32| v3(x, g(x, z).max(0.0) + h, z);
    let a = |x: f32, z: f32, y: f32| v3(x, y, z);
    let run = |l: &[&[Vec3]]| std::iter::once(p(PAD.0, PAD.1 - 10.0, 3.0)).chain(l.iter().flat_map(|l| l.iter().copied())).collect::<Vec<_>>();
    let back = |l: &[Vec3]| l.iter().rev().copied().collect::<Vec<_>>();
    let hay = [f(24.0, 22.0, YARD + 3.4), f(24.0, 12.0, YARD + 2.7), f(24.0, -4.0, YARD + 2.8), f(24.0, -20.6, YARD + 2.7), f(23.0, -33.0, YARD + 4.4)];
    // northwards
    let barn = [f(0.17, 27.0, YARD + 3.4), f(0.17, 16.8, YARD + 2.6), f(0.17, 0.0, YARD + 2.5), f(0.17, -16.8, YARD + 2.6), f(0.17, -28.0, YARD + 4.4)];
    let loft = [f(0.17, 32.0, YARD + 7.0), f(0.17, 18.2, YARD + 7.55), f(0.17, 0.0, YARD + 7.6), f(0.17, -18.2, YARD + 7.55), f(0.17, -32.0, YARD + 7.4)];
    let mill = [f(DRIVE, 29.0, BINS + 3.4), f(DRIVE, 16.6, BINS + 2.6), f(DRIVE, 6.0, BINS + 2.6), f(DRIVE, -4.6, BINS + 2.6), f(DRIVE, -18.0, BINS + 4.0)];
    // southwards
    let ring = [f(-24.0, 29.0, YARD + 1.6), f(-24.0, 38.0, RING + 2.6), f(-24.0, 45.4, RING + 2.6), f(-24.0, 58.0, RING + 3.0), f(-24.0, 74.0, RING + 3.0)];
    let (bx, bz, bl, by) = BRIDGE;
    // westwards
    let bridge = [m(50.0, bz, 4.4), a(bx + bl + 1.6, bz, by + 2.6), a(bx + bl * 0.5, bz, by + 2.6), a(bx - 1.6, bz, by + 2.6), a(-3.0, bz, by + 2.9)];
    let creek = [m(20.0, -96.0, 3.4), m(19.5, -74.0, 2.7), m(20.0, -52.0, 2.7), m(21.0, -30.0, 2.7), m(20.0, -8.0, 2.8), m(19.0, 10.0, 3.2)];
    let orbit = |c: Vec2, r: f32, from: f32, n: usize, y0: f32, y1: f32| (0..=n).map(|i| { let t = from + FRAC_PI_2 * i as f32; a(c.x + r * t.cos(), c.y + r * t.sin(), mix(y0, y1, i as f32 / n as f32)) }).collect::<Vec<_>>();
    let lift = at(LIFT.0 - 8.0, 6.0);
    let north = [p(12.0, -37.0, 4.4)];
    let list: Vec<(&str, Vec<Vec3>)> = vec![
        ("HaymakerMile", run(&[&hay, &north, &back(&barn)[1..], &[p(-14.0, 30.0, 4.4), p(-44.0, 31.0, 4.0), p(-60.0, 36.0, 3.6)], &mill[1..], &[p(-54.0, -34.0, 4.6), p(-44.0, -20.0, 4.6), p(-43.0, 4.0, 4.4), p(-40.0, 24.0, 4.4)], &ring[1..], &[p(-14.0, 89.0, 4.4), p(6.0, 80.0, 4.4), p(14.0, 60.0, 4.4)]])),
        ("CreekAndTruss", run(&[&[p(37.0, 18.0, 4.6), p(37.0, -10.0, 4.8), m(-6.0, -60.0, 4.6), m(-6.0, -88.0, 4.6), m(4.0, -107.0, 4.6), m(20.0, -104.0, 4.2)], &creek[1..], &[m(28.0, 14.0, 5.2), m(48.0, 18.0, 5.0), m(58.0, 32.0, 4.8)], &bridge, &[p(14.0, 31.0, 4.4)], &barn, &[p(-14.0, -42.0, 5.0), p(-34.0, -30.0, 4.6), p(-43.0, -6.0, 4.4), p(-38.0, 26.0, 4.4)]])),
        ("SilverSilos", run(&[&[p(10.0, 32.0, 6.0), p(-14.0, 30.0, 7.0), p(-40.0, 20.0, 12.0)], &orbit(lift, 27.0, 0.3, 5, 16.0, 26.0), &[f(-30.0, -34.0, 17.0), f(-6.0, -40.0, 12.0)], &back(&loft), &[p(-12.0, 44.0, 6.0), p(-24.0, 62.0, 5.6), p(-10.0, 88.0, 5.0), p(10.0, 70.0, 4.6), p(26.0, 32.0, 4.6)], &hay[1..]])),
        ("RodeoRoundup", run(&[&[p(8.0, 31.0, 4.0), p(-12.0, 29.0, 4.2)], &ring[1..], &[p(-36.0, 88.0, 4.4), p(-56.0, 78.0, 4.4), p(-60.0, 52.0, 4.2)], &mill, &[p(-52.0, -36.0, 5.0), p(-28.0, -34.0, 5.0), p(-8.0, -48.0, 6.0), p(6.0, -37.0, 5.0)], &back(&barn)[1..], &[p(14.0, 34.0, 4.4)], &hay[1..]])),
        ("HayTunnel", run(&[&hay, &[p(34.0, -44.0, 5.0), p(28.0, -66.0, 6.0), p(8.0, -72.0, 7.0), p(-14.0, -62.0, 6.0), p(-18.0, -46.0, 5.0), p(-14.0, -30.0, 5.0)]])),
        ("LoftAndFound", run(&[&[p(37.0, 18.0, 6.0), p(37.0, -8.0, 8.0), p(26.0, -34.0, 10.0), p(8.0, -44.0, 9.5)], &back(&loft), &[p(12.0, 44.0, 11.0), p(24.0, 34.0, 15.0), p(18.0, 10.0, 18.0), p(18.0, -14.0, 17.0)]])),
        ("ThroughTheAisle", run(&[&[p(14.0, 33.0, 4.4)], &barn, &[p(-12.0, -44.0, 5.0), p(-32.0, -32.0, 5.0), p(-36.0, -10.0, 4.8), p(-35.0, 14.0, 4.8), p(-20.0, 30.0, 4.6)]])),
        ("GrainRun", run(&[&[p(10.0, 32.0, 4.4), p(-14.0, 30.0, 4.4), p(-40.0, 31.0, 4.2), p(-58.0, 37.0, 3.8)], &mill[1..], &[p(-60.0, -34.0, 5.0), p(-44.0, -28.0, 5.0)]])),
        ("EightSeconds", run(&[&[p(8.0, 31.0, 4.0), p(-12.0, 29.0, 4.2)], &ring[1..], &[p(-12.0, 88.0, 4.4), p(6.0, 80.0, 4.4), p(12.0, 62.0, 4.4)]])),
        ("BridgeToll", run(&[&[p(38.0, 24.0, 5.0), m(6.0, 12.0, 6.0), m(24.0, 6.0, 7.0), m(46.0, 14.0, 5.6), m(58.0, 30.0, 4.8)], &bridge, &[p(18.0, 32.0, 4.2)]])),
        ("DownTheDraw", run(&[&[p(37.0, 18.0, 4.6), p(37.0, -10.0, 4.8), m(-6.0, -60.0, 4.6), m(-6.0, -88.0, 4.6), m(4.0, -107.0, 4.6), m(20.0, -104.0, 4.2)], &creek[1..]])),
        ("WindPumpWaltz", run(&[&[p(36.0, 20.0, 5.0), p(37.0, -8.0, 6.0), p(28.0, -32.0, 7.0)], &orbit(at(PUMP.0, PUMP.1), 12.0, 0.0, 5, 12.0, 16.0)])),
        ("CorralCrawl", run(&[&[p(10.0, 32.0, 4.0), p(-9.0, 26.0, 4.0), p(-20.0, 11.5, 3.6), p(-20.0, -1.0, 3.6), p(-20.0, -11.0, 3.6), p(-20.0, -26.0, 4.0), p(-34.5, -24.0, 4.0), p(-35.0, -4.0, 4.0), p(-39.0, 22.0, 4.2)]])),
        ("BinSlalom", run(&[&[p(0.0, 32.0, 5.0), p(-30.0, 32.0, 6.0), p(-56.0, 36.0, 7.0)], &orbit(at(-72.0, 8.0), 28.0, 0.6, 5, 13.0, 17.0)])),
        ("SupperBell", run(&[&[p(37.0, 14.0, 4.6), p(37.0, -12.0, 4.6), p(34.0, -42.0, 5.0), p(30.0, -64.0, 7.0), p(8.0, -74.0, 9.0), p(-14.0, -62.0, 7.0), p(-18.0, -46.0, 5.0), p(-2.0, -39.0, 4.4), p(14.0, -38.0, 4.4)]])),
        ("PondAndBack", run(&[&[m(-10.0, 66.0, 4.6), m(-4.0, 94.0, 4.6), m(8.0, 118.0, 4.2), m(26.0, 126.0, 4.2), m(46.0, 118.0, 4.2), m(52.0, 92.0, 4.4), m(50.0, 62.0, 4.6)], &bridge])),
    ];
    (list, 13.0, None, "src/places/ranch_courses.in")
}

#[test]
#[ignore]
fn bake_ranch() {
    crate::look::shade::bake(&make().1, &std::env::var("LIGHT").expect("LIGHT: where to write"));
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
    let (bx, bz, bl, by) = BRIDGE;
    let open = vec![
        // through the barn below and above, the shed, the elevator, the chutes, the bridge, the gate
        (v(0.0, 20.0, YARD + 2.6), v(0.0, -20.0, YARD + 2.6)),
        (v(0.0, 20.0, YARD + 7.5), v(0.0, -20.0, YARD + 7.5)),
        (v(24.0, 14.0, YARD + 2.8), v(24.0, -22.0, YARD + 2.8)),
        (v(DRIVE, 18.0, BINS + 2.6), v(DRIVE, -8.0, BINS + 2.6)),
        (v(-24.0, 37.0, RING + 2.6), v(-24.0, 46.0, RING + 2.6)),
        (v3(bx - 3.0, by + 2.6, bz), v3(bx + bl + 3.0, by + 2.6, bz)),
        (v3(PORTAL.0 + 4.0, by + 2.8, bz), v3(PORTAL.0 - 4.0, by + 2.8, bz)),
    ];
    (open, vec![v(SHED.0, SHED.1, YARD - 3.0), v(SILOS[0].0, SILOS[0].1, YARD + 5.0), v(LIFT.0, LIFT.1, BINS + 9.0)])
}
