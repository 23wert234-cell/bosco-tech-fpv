//! A small town's sports ground on the level floor of a valley. The country,
//! its trees and every house around are real (tools/look_land.py,
//! tools/look_houses.py, docs/LOOK.md); the sports ground is made up.
use super::scape::*;
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use crate::look::kit::{v3, Kind, Kit, Mat as M};
use crate::look::parts::{self, dice, tree};
use crate::look::sport::{self, Rows, HALL, TRACK};
use crate::look::{village, Scene, ASPHALT, GRASS, GRAVEL, VALLEY};
use macroquad::math::Affine3A;
use std::f32::consts::{FRAC_PI_2, PI};

const NAME: &str = "ValleyStadium";
pub const COURSES: &[Course] = &include!("arena_courses.in");

/// The field and all around it: x runs along the field, z to the main stand.
const F: Flat = Flat { x: 73.0, z: -58.0, yaw: -1.265, a: 100.0, b: 72.0, y: 0.0, rim: 14.0, worn: 0.0 };
/// Middle of the hall and of the car park, as seen from the field.
const GYM: (f32, f32) = (130.0, -22.0);
const PARK: [f32; 4] = [104.0, 166.0, 2.0, 39.0];
const PAD: (f32, f32) = (-44.0, -22.0);
/// Footbridge over the road.
const BRIDGE: (f32, f32, f32) = (-77.1, 18.3, 0.742);
const TERRACE: Rows = Rows { z: 47.4, y: 0.55, n: 6, deep: 1.0, rise: 0.36 };
const BLUE: [f32; 3] = [0.11, 0.24, 0.44];

const ROAD: [(f32, f32); 17] = [(-513.2, -478.1), (-431.9, -372.7), (-326.4, -244.1), (-262.4, -187.2), (-193.2, -107.2), (-127.4, -37.1), (-48.0, 51.2), (4.4, 108.7), (64.3, 166.2), (121.7, 211.0), (158.6, 250.5), (193.6, 300.0), (220.1, 354.4), (244.8, 409.7), (268.8, 468.8), (277.3, 491.2), (287.3, 513.2)];
const RAIL: [(f32, f32); 12] = [(-509.2, -423.3), (-478.1, -349.9), (-451.7, -270.0), (-419.7, -181.8), (-387.3, -72.1), (-348.6, 44.3), (-307.2, 182.8), (-273.1, 278.9), (-223.0, 396.7), (-193.1, 452.5), (-178.3, 483.0), (-163.9, 511.4)];

/// The river behind the wood: its middle, and how high the survey saw it.
const RIVER: [[f32; 3]; 17] = [[-535.0, -330.0, -3.6], [-504.0, -170.0, -3.4], [-496.0, -128.0, -3.32], [-484.0, -64.0, -3.13], [-470.0, 0.0, -2.92], [-451.0, 64.0, -2.65], [-429.0, 128.0, -2.41], [-407.0, 192.0, -2.14], [-397.0, 226.0, -1.99], [-394.0, 230.0, -1.63], [-385.0, 256.0, -1.60], [-369.0, 306.0, -1.51], [-365.0, 311.0, -1.06], [-340.0, 384.0, -0.82], [-314.0, 459.0, -0.58], [-311.0, 463.0, 0.38], [-284.0, 530.0, 0.38]];
/// Low sills of boulders part it: up to which z the water stands how high.
const REACHES: [(f32, f32); 9] = [(-60.0, -3.24), (30.0, -3.00), (100.0, -2.76), (165.0, -2.50), (228.0, -2.22), (308.5, -1.66), (385.0, -1.06), (461.0, -0.78), (512.0, 0.32)];

/// Middle and height of the river at z.
fn river(z: f32) -> (f32, f32) {
    let i = RIVER.iter().position(|r| r[1] > z).unwrap_or(RIVER.len() - 1).max(1);
    let (a, b) = (RIVER[i - 1], RIVER[i]);
    let t = ((z - a[1]) / (b[1] - a[1])).clamp(0.0, 1.0);
    (a[0] + (b[0] - a[0]) * t, a[2] + (b[2] - a[2]) * t)
}

/// Its water: height, x and z from and to.
fn waters() -> Vec<[f32; 5]> {
    let mut z0 = -240.0;
    REACHES.iter().map(|&(z1, y)| {
        let w = [y, (river(z0).0 - 21.0).max(-512.0), z0, river(z1).0 + 21.0, z1];
        z0 = z1;
        w
    }).collect()
}

fn pts(l: &[(f32, f32)]) -> Vec<Vec2> {
    l.iter().map(|p| vec2(p.0, p.1)).collect()
}

/// As seen from the field: along it and across.
fn local(p: Vec2) -> Vec2 {
    let (s, c) = F.yaw.sin_cos();
    let (x, z) = (p.x - F.x, p.y - F.z);
    vec2(x * c - z * s, x * s + z * c)
}

/// Metres from the middle line of the oval.
fn round(q: Vec2) -> f32 {
    (q.x.abs() - TRACK.0).max(0.0).hypot(q.y)
}

/// The ground lies deeper below what has a floor of its own.
fn dig(p: Vec2) -> f32 {
    let q = local(p);
    let o = round(q);
    let track = smooth(TRACK.1 - 0.45, TRACK.1 + 0.05, o) * smooth(TRACK.2 + 0.95, TRACK.2 + 0.45, o);
    let hall = smooth(0.2, 0.8, (HALL.0 - (q.x - GYM.0).abs()).min(HALL.1 - (q.y - GYM.1).abs()));
    if p.x < -260.0 && p.y > -260.0 {
        let (x, seen) = river(p.y);
        let y = REACHES.iter().find(|r| p.y < r.0).unwrap_or(&REACHES[8]).1;
        // banks of stones, a bed that is not even
        let off = (p.x - x).abs() * 0.95 + 1.6 * noise2(p.x / 9.0, p.y / 9.0, 91.0);
        let deep = 0.62 + 0.3 * noise2(p.x / 6.0, p.y / 11.0, 92.0);
        return smooth(17.0, 12.0, off) * (seen - y + deep).max(0.0);
    }
    0.35 * track.max(hall)
}

fn own(p: Vec2) -> Option<Own> {
    let q = local(p);
    if q.x < -101.0 || q.x > 175.0 || q.y.abs() > 73.0 {
        return None;
    }
    let o = round(q);
    let rough = || noise2(p.x / 2.3, p.y / 2.3, 81.0) + 0.6 * noise2(p.x / 0.8, p.y / 0.8, 82.0);
    if o < TRACK.1 {
        // mown to and fro
        let field = q.x.abs() < 52.5 && q.y.abs() < 34.0;
        let to = ((q.x + 52.5) / 5.25).floor() as i32 % 2 == 0;
        let t = if !field { 0.98 } else if to { 1.08 } else { 0.92 } * (1.0 + 0.05 * rough());
        // bare where keepers stand, and a little in the middle
        let mouth = (q.x.abs() - 50.4).hypot(q.y * 0.62);
        let bare = smooth(3.4, 0.8, mouth + 1.0 * rough()) * 0.85;
        let bare = bare.max(smooth(3.0, 0.0, (q.x.abs() - 41.5).hypot(q.y) + rough()) * 0.55).max(smooth(3.5, 0.0, q.length() + 1.5 * rough()) * 0.35);
        let e = |d: f32| smooth(0.16, 0.04, d.abs());
        let (x, z) = (q.x.abs(), q.y.abs());
        let mut line = 0.0f32;
        if x < 52.7 && z < 34.2 {
            line = e(x - 52.5).max(e(z - 34.0)).max(e(x)).max(e(q.length() - 9.15));
            if x > 36.0 && z < 20.3 {
                line = line.max(e(x - 36.0)).max(e(z - 20.16));
            }
            if x > 47.0 && z < 9.3 {
                line = line.max(e(x - 47.0)).max(e(z - 9.16));
            }
        }
        let c = [74.0, 103.0, 44.0].map(|c| c * t);
        let c = [0, 1, 2].map(|i| mix(c[i], [131.0, 113.0, 82.0][i], bare));
        return Some(Own { kind: GRASS, share: 1.0 - bare, col: c.map(|c| mix(c, 215.0, line * 0.55)), much: 1.0, short: true });
    }
    let hard = |much: f32| Some(Own { kind: ASPHALT, share: 0.92, col: [0, 1, 2].map(|i| [116.0, 115.0, 112.0][i] * (1.0 + 0.04 * rough())), much, short: true });
    if o < TRACK.2 + 0.8 {
        return hard(1.0);
    }
    // around the track, below the stand, behind it, at the hall
    let boxed = |x0: f32, x1: f32, z0: f32, z1: f32| (q.x - x0).min(x1 - q.x).min(q.y - z0).min(z1 - q.y);
    let way = (TRACK.2 + 3.6 - o)
        .max(boxed(-52.0, 52.0, 40.0, 70.6))
        .max(boxed(-3.5, 3.5, 60.0, 74.0))
        .max(boxed(84.0, 170.0, -39.5, 40.0))
        .max(boxed(40.0, 90.0, 60.0, 65.0))
        .max(boxed(-46.0, 46.0, -47.5, -40.0))
        .max(boxed(85.0, 90.0, 20.0, 64.9));
    let t = smooth(-0.25, 0.25, way + 0.12 * rough());
    if t > 0.5 {
        return hard(t);
    }
    // the rest is lawn, mown less often
    Some(Own { kind: GRASS, share: 0.95, col: [0, 1, 2].map(|i| [82.0, 104.0, 50.0][i] * (1.0 + 0.09 * rough())), much: smooth(-101.0, -92.0, q.x) * smooth(175.0, 170.0, q.x) * smooth(73.0, 69.0, q.y.abs()), short: q.y.abs() < 66.0 && q.x > -90.0 && q.x < 172.0 })
}

/// Meadows, ploughed earth, roads.
fn fields(c: [f32; 3], steep: f32, _: Vec2) -> (u8, f32) {
    let green = smooth(-3.0, 9.0, c[1] - (c[0] + c[2]) * 0.5);
    let grey = smooth(16.0, 6.0, (c[0] - c[2]).abs());
    if green > 0.3 || steep > 1.4 {
        (GRASS, green.max(0.45))
    } else if grey > 0.4 {
        (ASPHALT, grey * 0.85)
    } else {
        (GRAVEL, 0.10)
    }
}

fn spec() -> Spec {
    let side = F.at(133.0, 0.0);
    let grey = [92.0, 92.0, 92.0];
    let way = |line: &[(f32, f32)], w: f32| Way { line: pts(line), w, kind: ASPHALT, col: grey };
    let park = F.at(166.0, 21.0);
    let door = F.at(0.0, 71.0);
    Spec {
        name: NAME,
        style: &VALLEY,
        sheet: 1,
        flats: vec![F, Flat { x: side.x, z: side.y, a: 38.0, b: 45.0, rim: 9.0, ..F }],
        ways: vec![
            way(&ROAD, 4.7),
            // to the car park, from the bridge to the gate
            Way { line: vec![vec2(72.0, 171.0), vec2(88.0, 146.0), vec2(101.0, 122.0), park, F.at(160.0, 21.0)], w: 2.8, kind: ASPHALT, col: grey },
            Way { line: vec![vec2(-59.6, 16.2), vec2(-30.0, -5.0), vec2(-8.0, -26.0), door], w: 1.5, kind: ASPHALT, col: grey },
            // lanes between the farms
            way(&[(-321.8, -219.4), (-303.5, -160.9), (-285.2, -80.5), (-274.3, -36.6), (-267.0, 29.3), (-248.7, 109.7), (-234.0, 175.5), (-215.8, 230.4), (-131.7, 230.4), (36.6, 149.9)], 1.7),
            way(&[(-256.0, -193.8), (-212.1, -226.7), (-168.2, -285.2), (-131.7, -325.5), (-107.5, -373.0)], 1.5),
            way(&[(-131.7, 230.4), (-124.3, 277.9), (-80.5, 329.1), (0.0, 409.6), (32.9, 422.0), (131.7, 373.0)], 1.5),
            way(&[(168.2, 241.4), (201.1, 226.7), (241.4, 235.5), (281.6, 270.6), (314.5, 299.9), (340.1, 340.1), (365.7, 376.7), (409.6, 424.2), (460.8, 490.0)], 2.4),
            Way { line: pts(&[(135.0, -92.0), (150.0, -14.0), (164.0, 51.2), (182.8, 102.4), (219.4, 135.3), (241.0, 182.0)]), w: 1.3, kind: GRAVEL, col: [150.0, 143.0, 128.0] },
            Way { line: pts(&RAIL), w: 2.3, kind: GRAVEL, col: [128.0, 120.0, 112.0] },
        ],
        crags: 0.0,
        crag_at: |_| 1.0,
        treads: 0.35,
        pools: vec![],
        rubble: vec![],
        clear: vec![[BRIDGE.0, BRIDGE.1, 19.0]],
        stones: (0.05, [0.60, 0.59, 0.56]),
        kind: fields,
        own,
        dig,
        cap: |_| f32::MAX,
        firs: 0.42,
        grass: true,
        sharp: (v3(-70.0, -6.0, -190.0), v3(200.0, 45.0, 90.0)),
        around: [[0.20, 0.26, 0.19], [0.36, 0.43, 0.24], [0.44, 0.45, 0.40]],
        bare: 1500.0,
        lakes: waters(),
    }
}

pub(super) fn plan() -> Plan {
    let p = F.at(PAD.0, PAD.1);
    let (s, c) = F.yaw.sin_cos();
    let water = waters().iter().map(|w| (v3((w[1] + w[3]) * 0.5, w[0] - 0.5, (w[2] + w[4]) * 0.5), v3(w[3] - w[1], 1.0, w[4] - w[2]), Color::new(0.10, 0.24, 0.23, 1.0))).collect();
    super::scape::plan(make(), water, (p, vec2(c, -s)))
}

/// Boulders across the river where its water drops.
fn sills(k: &mut Kit, g: &crate::look::Ground) {
    for (n, r) in REACHES[..8].iter().enumerate() {
        for i in 0..15 {
            let d = |c: i32| dice(7000 + n as i32 * 40 + i, c);
            let (x, z) = (river(r.0).0 + (i as f32 - 7.0) * 2.05 + d(1) * 0.7 - 0.35, r.0 + d(2) * 0.9 - 0.35);
            if x < -505.0 {
                continue;
            }
            let e = 1.05 + 0.45 * d(3);
            k.thing(format!("boulder sill {n}"), Kind::Stands, &["boulder sill"]);
            let t = 0.84 + 0.22 * d(4);
            let at = Affine3A::from_scale_rotation_translation(v3(1.1, 0.8 + 0.2 * d(5), 1.0) * e, Quat::from_rotation_y(d(6) * 6.28), v3(x, g.at(x, z) - 0.25 * e, z));
            parts::prop(k, if d(9) < 0.5 { "boulder_a" } else { "boulder_b" }, at, [0.70 * t, 0.71 * t, 0.68 * t]);
        }
    }
}

/// Corners and triangles of all of it, a little more than there are.
const ROOM: (usize, usize) = (1_420_000, 815_000);

pub(super) fn make() -> (Vec<f32>, Scene) {
    let mut d = data(NAME);
    let mut s = spec();
    let g = ground(&mut d, &mut s);
    let homes: Vec<(usize, village::Real)> = village::read(&d.j).into_iter().enumerate().filter(|(_, h)| F.off(h.at.x, h.at.z) > 12.0).collect();
    let parts: Vec<usize> = (0..8).collect();
    let mut kit = Kit::new().gather(ROOM, &parts, |part| {
        let mut k = Kit::new();
        let up = |x: f32, z: f32| g.at(x, z);
        match part {
            0 => {
                thing(&mut k, "stand", &["dugout", "roof"]);
                sport::stand(&mut k, BLUE);
            }
            1 => {
                field(&mut k);
                sills(&mut k, &g);
            }
            2 => around(&mut k, &up),
            3 => {
                thing(&mut k, "hall", &[]);
                k.within(Affine3A::from_translation(v3(GYM.0, 0.0, GYM.1)), sport::hall);
                cars(&mut k);
            }
            4 => {
                railway(&mut k, &up);
                markings(&mut k, &up);
                k.thing("footbridge", Kind::Stands, &[]);
                let y = up(BRIDGE.0, BRIDGE.1);
                k.place(v3(BRIDGE.0, y, BRIDGE.1), BRIDGE.2);
                let (s, c) = BRIDGE.2.sin_cos();
                let end = |e: f32| up(BRIDGE.0 + c * e, BRIDGE.1 - s * e) - y;
                sport::footbridge(&mut k, [end(-14.3), end(14.3)]);
            }
            _ => {
                for (i, h) in homes.iter().filter(|(i, _)| i % 3 == part - 5) {
                    k.thing(format!("real house {i}"), Kind::Stands, &["real house"]);
                    village::build(&mut k, h, &up, *i as i32);
                }
            }
        }
        k
    });
    kit.sheet = 1;
    woods(&mut kit, ROOM, &g, &d, &s);
    // planted in rows
    kit.thing("avenue", Kind::Grows, &[]);
    for (i, (u, w)) in (0..11).map(|i| (-50.0 + i as f32 * 10.0, -61.5)).chain((0..5).map(|i| (-92.0, -48.0 + i as f32 * 13.0))).chain([(-24.0, 68.6), (-12.0, 68.6), (12.0, 68.6), (24.0, 68.6)]).chain((0..6).map(|i| (107.0 + i as f32 * 11.0, 42.2))).enumerate() {
        let p = F.at(u, w);
        let i = 5000 + i as i32;
        tree(&mut kit, v3(p.x, g.at(p.x, p.y), p.y), 7.0 + 3.0 * dice(i, 1) + if w < -50.0 { 3.0 } else { 0.0 }, i, false);
    }
    kit.end();
    scene(kit, g, &s)
}

/// A thing that stands on the ground of the stadium.
fn thing(k: &mut Kit, name: &str, joins: &[&str]) {
    k.thing(name, Kind::Stands, joins);
    k.place(v3(F.x, 0.0, F.z), F.yaw);
}

fn field(k: &mut Kit) {
    thing(k, "track", &["kerb"]);
    sport::track(k);
    thing(k, "lines", &["goal"]);
    sport::lines(k);
    for (i, s) in [-1.0f32, 1.0].into_iter().enumerate() {
        thing(k, &format!("goal {i}"), &["lines"]);
        k.within(Affine3A::from_translation(v3(52.5 * s, 0.0, 0.0)) * Affine3A::from_rotation_y(if s > 0.0 { PI } else { 0.0 }), sport::goal);
        thing(k, &format!("dugout {i}"), &["stand", "barrier"]);
        k.within(Affine3A::from_translation(v3(9.0 * s, 0.0, 46.75)), |k| sport::dugout(k, 5.6));
        // corner flags
        for z in [-34.0f32, 34.0] {
            thing(k, &format!("corner {i} {z}"), &["lines"]);
            k.within(Affine3A::from_translation(v3(52.5 * s, 0.0, z)), |k| {
                k.paint(M::Metal, [0.85, 0.80, 0.25]);
                k.cone(v3(0.0, -0.2, 0.0), v3(0.0, 1.5, 0.0), 0.014, 0.012, 6, true);
                k.fine(2, |k| {
                    k.paint(M::Rubber, [0.75, 0.16, 0.10]);
                    let q = [v3(0.014, 1.1, 0.0), v3(0.42, 1.2, 0.03), v3(0.42, 1.42, 0.03), v3(0.014, 1.48, 0.0)];
                    k.quad(q);
                    k.quad([q[1], q[0], q[3], q[2]]);
                });
            });
        }
    }
    thing(k, "barrier", &["dugout"]);
    sport::barrier(k, 45.3, &[(vec2(16.0, 45.3), 3.2), (vec2(-16.0, 45.3), 3.2), (vec2(87.5, 0.0), 4.0)]);
    // plain boards along the far side
    for i in 0..26 {
        let x = -39.0 + i as f32 * 3.12;
        thing(k, &format!("side board {i}"), &["side board"]);
        k.within(Affine3A::from_translation(v3(x, 0.0, -44.98)), |k| {
            let c = [[0.13, 0.27, 0.48], [0.72, 0.71, 0.67], [0.52, 0.15, 0.11], [0.72, 0.71, 0.67], [0.18, 0.36, 0.24], [0.74, 0.60, 0.17]][i / 2 % 6];
            k.paint(M::Metal, c.map(|c| c * (0.92 + 0.12 * dice(i as i32, 4))));
            k.wear = 0.16 + 0.12 * dice(i as i32, 5);
            k.block(v3(-1.53, 0.12, -0.03), v3(1.53, 1.0, 0.0), 0.01);
            k.paint(M::Metal, [0.6, 0.61, 0.61]);
            for x in [-1.2, 1.2] {
                k.block(v3(x - 0.025, -0.2, -0.08), v3(x + 0.025, 0.95, -0.034), 0.0);
            }
        });
    }
    // mats and posts for the high jump, hurdles
    thing(k, "mats", &[]);
    k.within(Affine3A::from_translation(v3(63.0, 0.0, 4.0)), |k| {
        k.paint(M::Rubber, [0.15, 0.30, 0.50]);
        for (a, b) in [(-2.5, -0.01), (0.01, 2.5)] {
            k.block(v3(-1.5, 0.06, a), v3(1.5, 0.70, b), 0.05);
        }
        k.paint(M::Plank, [0.5, 0.42, 0.32]);
        k.block(v3(-1.55, -0.05, -2.55), v3(1.55, 0.055, 2.55), 0.0);
        k.paint(M::Metal, [0.8, 0.8, 0.78]);
        for z in [-2.05f32, 2.05] {
            k.block(v3(-2.05, -0.02, z - 0.25), v3(-1.65, 0.05, z + 0.25), 0.0);
            k.cone(v3(-1.85, 0.05, z), v3(-1.85, 2.4, z), 0.025, 0.02, 7, true);
        }
        k.cone(v3(-1.85, 1.7, -2.03), v3(-1.85, 1.7, 2.03), 0.015, 0.015, 6, false);
    });
    for i in 0..9 {
        thing(k, &format!("hurdle {i}"), &[]);
        k.within(Affine3A::from_translation(v3(58.0 + i as f32 * 0.45, 0.0, -20.0 + 0.1 * dice(i, 8))), |k| {
            k.paint(M::Metal, [0.72, 0.73, 0.73]);
            for z in [-0.55f32, 0.55] {
                k.bar(v3(0.0, 0.0, z), v3(0.0, 0.92, z), 0.03, 0.03);
                k.bar(v3(-0.32, 0.02, z), v3(0.0, 0.021, z), 0.03, 0.03);
            }
            k.paint(M::Rubber, [0.83, 0.82, 0.78]);
            k.block(v3(-0.012, 0.9, -0.6), v3(0.018, 0.985, 0.6), 0.0);
        });
    }
}

fn around(k: &mut Kit, up: &dyn Fn(f32, f32) -> f32) {
    thing(k, "terrace", &[]);
    k.within(Affine3A::from_rotation_y(PI), |k| {
        sport::terrace(k, TERRACE, -41.0, 41.0);
        let (z, y) = TERRACE.end();
        k.rail(&[v3(-41.0, y, z - 0.08), v3(41.0, y, z - 0.08)]);
    });
    for (i, (x, z)) in [(62.0f32, 54.0f32), (-62.0, 54.0), (-62.0, -50.0), (62.0, -50.0)].into_iter().enumerate() {
        thing(k, &format!("floodlight {i}"), &[]);
        let f = (-z).atan2(x);
        k.within(Affine3A::from_translation(v3(x, 0.0, z)) * Affine3A::from_rotation_y(f), |k| sport::floodlight(k, 31.0));
    }
    thing(k, "scoreboard", &[]);
    k.within(Affine3A::from_translation(v3(91.5, 0.0, 0.0)), sport::board);
    for i in 0..6 {
        thing(k, &format!("flag {i}"), &[]);
        let c = [[0.62, 0.12, 0.10], [0.80, 0.80, 0.77], [0.13, 0.30, 0.52], [0.78, 0.62, 0.14], [0.16, 0.38, 0.22], [0.80, 0.80, 0.77]][i];
        k.within(Affine3A::from_translation(v3(-20.0 + 8.0 * i as f32, 0.0, -56.8)), |k| sport::flag(k, 8.5, c, i as i32));
    }
    // the gate: a frame of steel between two booths
    thing(k, "portal", &["booth"]);
    k.within(Affine3A::from_translation(v3(0.0, 0.0, 69.2)), |k| {
        k.paint(M::Concrete, [0.6, 0.59, 0.565]);
        for x in [-3.6f32, 3.6] {
            k.block(v3(x - 0.4, -0.6, -0.4), v3(x + 0.4, 0.15, 0.4), 0.03);
        }
        k.paint(M::Metal, [0.17, 0.26, 0.38]);
        k.wear = 0.12;
        for x in [-3.6f32, 3.6] {
            k.block(v3(x - 0.16, 0.15, -0.16), v3(x + 0.16, 5.0, 0.16), 0.015);
        }
        k.block(v3(-4.3, 5.003, -0.22), v3(4.3, 6.1, 0.22), 0.02);
    });
    for (i, x) in [-6.6f32, 6.6].into_iter().enumerate() {
        k.thing(format!("booth {i}"), Kind::Stands, &["portal", "fence"]);
        let p = F.at(x, 69.2);
        parts::cabin_box(k, v3(p.x, 0.0, p.y), F.yaw, [[0.56, 0.58, 0.58], [0.40, 0.47, 0.52]][i], true);
    }
    // fence: closed to the road, open at the gate and in the north
    let f = |l: &[(f32, f32)]| l.iter().map(|p| F.at(p.0, p.1)).collect::<Vec<_>>();
    for (i, l) in [f(&[(-10.6, 71.0), (-70.0, 71.0), (-97.0, 60.0), (-97.0, 5.0)]), f(&[(10.6, 71.0), (70.0, 71.0), (96.0, 60.0), (96.0, 46.0)]), f(&[(-97.0, -5.0), (-97.0, -60.0), (-60.0, -67.0), (60.0, -67.0), (96.0, -60.0), (96.0, -44.0)])].into_iter().enumerate() {
        k.thing(format!("fence {i}"), Kind::Stands, &["booth"]);
        sport::mesh_fence(k, &l, up, 2.0);
    }
    // bins and benches
    for (i, (x, z)) in [(-50.5f32, 58.0f32), (50.5, 58.0), (48.0, -52.0), (-48.0, -52.0), (100.5, -10.0), (100.5, 12.0)].into_iter().enumerate() {
        thing(k, &format!("bench {i}"), &[]);
        k.within(Affine3A::from_translation(v3(x, 0.0, z)) * Affine3A::from_rotation_y(FRAC_PI_2), |k| {
            k.paint(M::Concrete, [0.58, 0.57, 0.55]);
            for x in [-0.8, 0.8] {
                k.block(v3(x - 0.08, -0.15, -0.22), v3(x + 0.08, 0.40, 0.22), 0.012);
            }
            k.paint(M::Plank, [0.47, 0.37, 0.26]);
            for z in [-0.17, 0.0, 0.17] {
                k.block(v3(-1.05, 0.403, z - 0.07), v3(1.05, 0.45, z + 0.07), 0.008);
            }
            k.paint(M::Metal, [0.22, 0.30, 0.26]);
            k.lathe(v3(1.7, -0.02, 0.0), Vec3::Y, &[(0.0, 0.0), (0.24, 0.01), (0.27, 0.85), (0.29, 0.86), (0.29, 0.91), (0.10, 1.02), (0.0, 1.02)], 14);
        });
    }
}

fn cars(k: &mut Kit) {
    let [x0, x1, z0, z1] = PARK;
    let n = ((x1 - x0 - 4.0) / 2.7) as i32;
    thing(k, "bays", &["car"]);
    k.paint(M::Rubber, [0.74, 0.74, 0.71]);
    k.fine(2, |k| {
        for z in [z0 + 5.4, z1 - 10.4] {
            for i in 0..=n {
                let x = x0 + 2.0 + i as f32 * 2.7;
                k.quad([v3(x - 0.05, 0.014, z + 5.0), v3(x + 0.05, 0.014, z + 5.0), v3(x + 0.05, 0.014, z), v3(x - 0.05, 0.014, z)]);
            }
        }
    });
    let paints = [[0.62, 0.63, 0.64], [0.10, 0.11, 0.12], [0.75, 0.75, 0.73], [0.12, 0.20, 0.34], [0.42, 0.07, 0.06], [0.33, 0.35, 0.36], [0.16, 0.24, 0.17]];
    for (r, z) in [z0 + 7.9, z1 - 7.9].into_iter().enumerate() {
        for i in 0..n {
            let q = i + r as i32 * 50;
            if dice(q, 31) > [0.62, 0.35][r] {
                continue;
            }
            let p = F.at(x0 + 2.0 + (i as f32 + 0.5) * 2.7, z + 0.3 * (dice(q, 32) - 0.5));
            k.thing(format!("car {q}"), Kind::Stands, &["bays"]);
            k.place(v3(p.x, 0.0, p.y), F.yaw + FRAC_PI_2 * if dice(q, 33) < 0.6 { 1.0 } else { -1.0 } + 0.03 * (dice(q, 34) - 0.5));
            let kind = if dice(q, 35) < 0.1 { 2 } else { (dice(q, 36) < 0.45) as u8 };
            parts::car(k, paints[(dice(q, 37) * 6.99) as usize], kind);
        }
    }
    for (i, (x, z)) in [(118.0, 21.0), (150.0, 21.0), (100.8, 30.0), (100.5, -39.0)].into_iter().enumerate() {
        k.thing(format!("lamp {i}"), Kind::Stands, &[]);
        let p = F.at(x, z);
        parts::mast(k, v3(p.x, 0.0, p.y), 7.5, F.yaw + i as f32);
    }
}

/// White paint on the main road: dashes in the middle, a line at both edges;
/// beside it runs a way for bicycles.
fn markings(k: &mut Kit, up: &dyn Fn(f32, f32) -> f32) {
    let line = resample(&pts(&ROAD), 3.0);
    k.thing("road paint", Kind::Stands, &["road paint"]);
    let n = line.len();
    let way = |i: usize| (line[(i + 1).min(n - 1)] - line[i.saturating_sub(1)]).normalize();
    let on = |i: usize, o: f32| { let d = way(i); let p = line[i] + vec2(-d.y, d.x) * o; v3(p.x, up(p.x, p.y) + 0.028, p.y) };
    k.fine(2, |k| for i in 0..n - 1 {
        for (o, w, some) in [(-1.0f32, 0.075f32, i % 3 == 0), (-4.3, 0.06, true), (2.3, 0.06, true)] {
            let q = [on(i, o + w), on(i + 1, o + w), on(i + 1, o - w), on(i, o - w)];
            if some && q.iter().all(|p| p.x.abs().max(p.z.abs()) < 505.0) {
                k.paint(M::Rubber, [0.66 + 0.10 * dice(i as i32, 9); 3]);
                k.quad(q);
            }
        }
    });
}

fn railway(k: &mut Kit, up: &dyn Fn(f32, f32) -> f32) {
    // round bends
    let mut line = pts(&RAIL);
    for _ in 0..3 {
        let mut l = vec![line[0]];
        l.extend(line.windows(2).flat_map(|w| [w[0].lerp(w[1], 0.25), w[0].lerp(w[1], 0.75)]));
        l.push(line[line.len() - 1]);
        line = l;
    }
    let line = resample(&line, 6.0);
    let raw: Vec<f32> = line.iter().map(|p| up(p.x, p.y)).collect();
    let line: Vec<Vec3> = line.iter().enumerate().map(|(i, p)| {
        let q = &raw[i.saturating_sub(5)..(i + 6).min(raw.len())];
        v3(p.x, q.iter().sum::<f32>() / q.len() as f32 + 0.27, p.y)
    }).filter(|p| p.x.abs().max(p.z.abs()) < 508.0).collect();
    k.thing("railway", Kind::Stands, &["railway"]);
    parts::track(k, &line);
    for (i, w) in line.windows(2).step_by(9).enumerate() {
        let d = (w[1] - w[0]).normalize();
        k.thing(format!("catenary {i}"), Kind::Stands, &["railway"]);
        let s = d.cross(Vec3::Y).normalize();
        k.at = Affine3A::from_rotation_translation(Quat::from_rotation_y((-s.z).atan2(s.x)), w[0]);
        k.foot = w[0].y;
        k.paint(M::Metal, [0.42, 0.44, 0.43]);
        k.wear = 0.35;
        let low = up(w[0].x + s.x * 3.1, w[0].z + s.z * 3.1) - w[0].y;
        k.girder(v3(3.1, low + 0.12, 0.0), v3(3.1, 7.2, 0.0), 0.2, 0.2);
        k.paint(M::Concrete, [0.55, 0.54, 0.52]);
        k.block(v3(2.75, low - 0.5, -0.35), v3(3.45, low + 0.12, 0.35), 0.02);
        k.paint(M::Metal, [0.42, 0.44, 0.43]);
        k.cone(v3(3.0, 6.9, 0.0), v3(0.3, 6.6, 0.0), 0.03, 0.03, 6, false);
        k.cone(v3(3.0, 5.5, 0.0), v3(0.3, 5.7, 0.0), 0.03, 0.03, 6, false);
        k.cone(v3(0.3, 5.7, 0.0), v3(0.3, 6.6, 0.0), 0.02, 0.02, 5, false);
    }
}

/// What the courses pass, see route.rs.
#[cfg(test)]
pub fn routes(g: &dyn Fn(f32, f32) -> f32) -> (Vec<super::route::Route>, f32, Option<f32>, &'static str) {
    let up = |x: f32, z: f32, y: f32| v3(x, g(x, z) + y, z);
    let f = |u: f32, w: f32, y: f32| { let p = F.at(u, w); v3(p.x, y.max(g(p.x, p.y) + 1.2), p.y) };
    let hall = |x: f32, z: f32, y: f32| f(GYM.0 + x, GYM.1 + z, y);
    // under the footbridge, along the road
    let (s, c) = BRIDGE.2.sin_cos();
    let under = |e: f32| up(BRIDGE.0 + s * e, BRIDGE.1 + c * e, 2.7);
    let start = f(PAD.0 + 14.0, PAD.1, 3.0);
    let list: Vec<(&str, Vec<Vec3>)> = vec![
        ("TrackLap", vec![start, f(20.0, -38.0, 3.0), f(62.0, -32.0, 3.5), f(83.0, 0.0, 3.5), f(62.0, 32.0, 3.5), f(0.0, 39.5, 3.0), f(-62.0, 32.0, 3.5), f(-83.0, 0.0, 3.5), f(-66.0, -28.0, 3.5)]),
        ("GrandstandRun", vec![start, f(0.0, 0.0, 3.0), f(16.0, 28.0, 3.0), f(16.0, 46.0, 3.0), f(16.0, 66.0, 3.0), f(34.0, 76.0, 6.0), f(62.0, 74.0, 9.0), f(76.0, 50.0, 8.0), f(56.0, 30.0, 4.0), f(20.0, 20.0, 4.0), f(-16.0, 28.0, 3.0), f(-16.0, 46.0, 3.0), f(-16.0, 66.0, 3.0), f(-40.0, 76.0, 6.0), f(-78.0, 60.0, 9.0), f(-80.0, 10.0, 5.0)]),
        ("GymCircuit", vec![start, f(30.0, -10.0, 3.0), f(70.0, 0.0, 3.0), f(91.5, 0.0, 3.0), f(99.0, -14.0, 3.0), hall(-26.0, 0.0, 2.6), hall(-20.0, 0.0, 2.4), hall(20.0, 0.0, 2.4), hall(30.0, 2.0, 3.0), f(172.0, 4.0, 5.0), f(152.0, 16.0, 5.0), f(108.0, 16.0, 5.0), f(86.0, 44.0, 6.0), f(50.0, 30.0, 4.0), f(0.0, 10.0, 4.0), f(-60.0, 0.0, 4.0)]),
        ("FloodlightChase", vec![start, f(30.0, -36.0, 8.0), f(66.0, -62.0, 14.0), f(82.0, -40.0, 14.0), f(80.0, 30.0, 14.0), f(66.0, 68.0, 16.0), f(44.0, 52.0, 21.0), f(0.0, 56.0, 21.0), f(-44.0, 54.0, 21.0), f(-68.0, 68.0, 16.0), f(-82.0, 40.0, 13.0), f(-80.0, -36.0, 11.0), f(-60.0, -64.0, 9.0), f(-30.0, -58.0, 8.0)]),
        ("ValleyMile", vec![start, f(60.0, 0.0, 10.0), f(120.0, 60.0, 14.0), up(30.0, 190.0, 12.0), up(-60.0, 190.0, 10.0), up(-150.0, 90.0, 10.0), up(-190.0, -30.0, 10.0), up(-170.0, -150.0, 10.0), up(-90.0, -230.0, 10.0), up(0.0, -190.0, 10.0), f(-120.0, 0.0, 10.0)]),
        ("RoadAndRail", vec![start, f(-20.0, 20.0, 5.0), f(-16.0, 46.0, 3.0), f(-16.0, 66.0, 3.0), f(-30.0, 88.0, 5.0), up(-60.0, -30.0, 5.0), up(-112.0, -30.0, 4.0), under(-14.0), under(0.0), under(14.0), up(-20.0, 74.0, 5.0), up(20.0, 40.0, 6.0), f(60.0, 82.0, 8.0), f(80.0, 40.0, 7.0), f(40.0, 10.0, 5.0)]),
    ];
    (list, 14.0, None, "src/places/arena_courses.in")
}

#[test]
#[ignore]
fn bake_arena() {
    crate::look::shade::bake(&make().1, &std::env::var("LIGHT").expect("LIGHT: where to write"));
}

/// Nothing clips, floats or flickers.
#[test]
fn built_well() {
    let (_, s) = make();
    let mut f = crate::look::check::faults(&s.kit, |x, z| s.ground.at(x, z));
    // (the survey has a few pieces of roof and wall twice, smaller than a pane)
    let small = |l: &String| l.starts_with("real house") && l.split_once("in one plane, ").and_then(|p| p.1.split(' ').next()?.parse::<f32>().ok()).is_some_and(|a| a < 0.6);
    f.retain(|l| !small(l));
    assert!(f.is_empty(), "{} faults:\n{}", f.len(), f.join("\n"));
}

#[cfg(test)]
pub fn probes() -> (Vec<(Vec3, Vec3)>, Vec<Vec3>) {
    let f = |u: f32, w: f32, y: f32| { let p = F.at(u, w); v3(p.x, y, p.y) };
    let y = make().1.ground.at(BRIDGE.0, BRIDGE.1);
    let (s, c) = BRIDGE.2.sin_cos();
    let open = vec![
        // both ways through the stand and along below it, the scoreboard, the hall
        (f(16.0, 44.0, 2.6), f(16.0, 68.0, 2.6)),
        (f(-16.0, 44.0, 2.6), f(-16.0, 68.0, 2.6)),
        (f(-46.0, 57.8, 1.8), f(-20.0, 57.8, 1.8)),
        (f(84.0, 0.0, 3.0), f(98.0, 0.0, 3.0)),
        (f(GYM.0 - 28.0, GYM.1, 2.4), f(GYM.0 + 28.0, GYM.1, 2.4)),
        (f(GYM.0 - 5.68, GYM.1, 2.4), f(GYM.0 - 5.68, GYM.1 + 18.0, 2.4)),
        (v3(BRIDGE.0 - s * 9.0, y + 2.6, BRIDGE.1 - c * 9.0), v3(BRIDGE.0 + s * 9.0, y + 2.6, BRIDGE.1 + c * 9.0)),
    ];
    // the wall in front of the stand, the lowest step of the terrace, below the field
    (open, vec![f(0.0, 48.1, 1.0), f(2.0, -48.0, 0.2), v3(60.0, -6.0, -60.0)])
}
