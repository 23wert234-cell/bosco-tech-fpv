//! A mountain lake under cliffs, from the open data of swisstopo
//! (tools/look_land.py, docs/LOOK.md). The castle, the hamlet and all else
//! that is built here are made up.
use super::scape::*;
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use crate::look::house::{self as built, *};
use crate::look::kit::{v3, Kind, Kit, Mat as M};
use crate::look::parts::{dice, prop};
use crate::look::{Ground, Scene, ALPS, GRAVEL};
use macroquad::math::Affine3A;
use std::f32::consts::{PI, TAU};

const NAME: &str = "AlpineTarn";
/// height of the lake
const LAKE: f32 = 9.81;
const STONE: [f32; 3] = [0.49, 0.53, 0.59];
const CUT: [f32; 3] = [0.52, 0.54, 0.56];
const OLD: [f32; 3] = [0.44, 0.415, 0.39];
const GREY: [f32; 3] = [0.27, 0.285, 0.30];

pub const COURSES: &[Course] = &include!("alpine_courses.in");

/// Middle and floor of the castle; its x runs along the ridge.
const CASTLE: Flat = Flat { x: 71.0, z: -132.5, yaw: 0.38, a: 37.0, b: 15.0, y: 52.0, rim: 9.0, worn: 0.45 };

/// Houses: middle, turn (their gable looks to z), half sizes, kind.
const CHALETS: [(f32, f32, f32, f32, f32, u8); 6] = [
    (-52.0, -113.0, 0.55, 5.2, 6.4, 0),
    (-68.0, -128.0, 0.95, 4.2, 5.2, 1),
    (22.0, -216.0, -2.5, 4.6, 5.6, 0),
    (58.0, -206.0, 2.9, 4.0, 5.0, 1),
    (88.0, 216.0, -2.7, 4.8, 5.8, 0),
    (128.0, 196.0, -2.2, 4.0, 5.0, 1),
];
/// Barns one can fly through: middle, turn.
const BARNS: [(f32, f32, f32); 4] = [(46.0, 228.0, 1.1), (-30.0, 214.0, 0.4), (90.0, -222.0, 1.75), (222.0, 60.0, 1.35)];
const CHAPEL: (f32, f32, f32) = (52.0, 196.0, 3.0);
/// Ruined tower by the lake.
const TOWER: (f32, f32) = (196.0, -84.0);

fn spec(d: &Data) -> Spec {
    let line = |l: &[(f32, f32)]| l.iter().map(|p| vec2(p.0, p.1)).collect::<Vec<_>>();
    let mut flats = vec![CASTLE];
    let up = |x: f32, z: f32| d.land.at(x, z);
    flats.extend(CHALETS.map(|(x, z, yaw, a, b, _)| Flat { x, z, yaw, a: a + 1.6, b: b + 2.6, y: up(x, z), rim: 8.0, worn: 0.8 }));
    flats.extend(BARNS.map(|(x, z, yaw)| Flat { x, z, yaw, a: 4.0, b: 6.5, y: up(x, z), rim: 7.0, worn: 0.7 }));
    flats.push(Flat { x: CHAPEL.0, z: CHAPEL.1, yaw: CHAPEL.2, a: 5.0, b: 9.0, y: up(CHAPEL.0, CHAPEL.1), rim: 7.0, worn: 0.7 });
    flats.push(Flat { x: TOWER.0, z: TOWER.1, yaw: 0.0, a: 7.0, b: 7.0, y: up(TOWER.0, TOWER.1), rim: 8.0, worn: 0.8 });
    // where one starts
    flats.push(Flat { x: PAD.0, z: PAD.1, yaw: 0.0, a: 6.0, b: 6.0, y: up(PAD.0, PAD.1), rim: 9.0, worn: 0.6 });
    let earth = [150.0, 140.0, 122.0];
    let ways = vec![
        Way { line: line(&[(-30.0, -196.0), (-16.0, -206.0), (0.0, -208.0), (12.0, -203.0), (26.0, -192.0), (31.0, -176.0), (28.0, -160.0), (26.0, -146.0), (27.0, -132.0), (33.0, -119.5)]), w: 1.1, kind: GRAVEL, col: earth },
    ];
    Spec {
        name: NAME,
        style: &ALPS,
        sheet: 1,
        flats,
        ways,
        crags: 0.8,
        crag_at: |_| 1.0,
        treads: 0.9,
        pools: vec![[-38.0, -112.0, 2.6, 1.2, 0.6], [-33.5, -104.0, 1.5, 0.8, 1.9], [28.2, -153.0, 1.0, 0.5, 1.4], [46.0, -121.0, 1.6, 0.8, 0.3]],
        rubble: { let f = |x: f32, z: f32, r: f32| { let p = CASTLE.at(x, z); [p.x, p.y, r] }; vec![f(31.5, 5.5, 7.0), f(-10.5, -15.0, 6.0), f(-24.0, 8.0, 5.0), f(36.0, 0.0, 5.0), f(-37.0, 15.0, 7.0), f(10.0, 14.0, 5.0), [TOWER.0, TOWER.1, 7.5]] },
        clear: vec![[-44.0, -100.0, 13.0]],
        stones: (1.6, [0.62, 0.62, 0.61]),
        kind: meadow,
        own: wild,
        dig: |_| 0.0,
        cap: |_| f32::MAX,
        firs: 0.93,
        grass: true,
        sharp: (v3(-108.0, -12.0, -240.0), v3(128.0, 80.0, -40.0)),
        around: [[0.22, 0.27, 0.21], [0.37, 0.41, 0.28], [0.52, 0.51, 0.49]],
        bare: 420.0,
        lakes: d.j["lakes"].as_array().map_or(Vec::new(), |a| a.chunks(5).filter_map(|c| <[f32; 5]>::try_from(floats(&serde_json::Value::Array(c.to_vec()))).ok()).collect()),
    }
}

const PAD: (f32, f32) = (-34.0, -90.0);

pub(super) fn plan() -> Plan {
    let water = vec![(v3(27.0, LAKE - 0.5, 43.0), v3(366.0, 1.0, 270.0), Color::new(0.08, 0.27, 0.30, 1.0))];
    super::scape::plan(make(), water, (vec2(PAD.0, PAD.1), vec2(0.52, 0.85)))
}

/// Corners and triangles of all of it, a little more than there are.
const ROOM: (usize, usize) = (1_130_000, 510_000);

pub(super) fn make() -> (Vec<f32>, Scene) {
    let mut d = data(NAME);
    let mut s = spec(&d);
    let g = ground(&mut d, &mut s);
    let mut kit = Kit::new().gather(ROOM, &[0, 1, 2], |part| {
        let mut k = Kit::new();
        match part {
            0 => castle(&mut k),
            1 => hamlet(&mut k, &g),
            _ => {
                shore(&mut k, &g);
                boulders(&mut k, &g, &s, 48, (330.0, 40.0, 130.0), (0.7, 2.6), [0.82, 0.82, 0.80], 1);
                boulders(&mut k, &g, &s, 40, (-60.0, 210.0, 110.0), (0.5, 1.9), [0.80, 0.81, 0.78], 2);
                boulders(&mut k, &g, &s, 40, (-190.0, 70.0, 90.0), (0.6, 2.2), [0.82, 0.82, 0.80], 3);
                boulders(&mut k, &g, &s, 44, (27.0, 43.0, 195.0), (0.35, 1.5), [0.72, 0.74, 0.74], 5);
                boulders(&mut k, &g, &s, 14, (60.0, -190.0, 60.0), (0.5, 1.3), [0.78, 0.80, 0.76], 4);
            }
        }
        k
    });
    kit.sheet = 1;
    woods(&mut kit, ROOM, &g, &d, &s);
    scene(kit, g, &s)
}

// ---- the castle ----

fn castle(k: &mut Kit) {
    let c = CASTLE;
    let frame = |k: &mut Kit| k.place(v3(c.x, c.y, c.z), c.yaw);
    let low = -7.0;
    let at = |x: f32, z: f32, yaw: f32| Affine3A::from_rotation_translation(Quat::from_rotation_y(yaw), v3(x, 0.0, z));
    let teeth = |x: f32| if (x / 1.75).rem_euclid(1.0) < 0.5 { 0.95 } else { 0.0 };

    // wall to the lake with the windows of the great hall
    k.thing("castle south", Kind::Stands, &["castle"]);
    frame(k);
    k.foot = c.y;
    let win = |x: f32| gap(x, 1.7, 2.6, 4.4, 0.85);
    let gaps = [gap(9.0, 3.0, 0.02, 4.0, 1.5), win(17.0), win(22.0), win(27.0), win(32.0), gap(48.0, 4.4, 0.02, 4.8, 2.2), gap(60.0, 2.2, 1.2, 3.0, 1.1)];
    let w = Wall { len: 74.0, thick: 1.7, gaps: &gaps, broken: 0.875, round: 0.0 };
    k.within(at(-37.0, 15.0, 0.0), |k| {
        k.paint(M::Stone, STONE);
        wall(k, w, &|_| low, &|x| {
            let whole = decay(x, 11.0);
            if (13.0..36.5).contains(&x) { 8.6 - 2.4 * (whole - 0.6).abs() } else if x < 13.0 { 5.4 + 2.6 * whole } else { (3.2 + 6.0 * whole).max(if x < 50.5 { 5.6 } else { 5.0 }).min(6.9) + if whole > 0.52 { teeth(x) } else { 0.0 } }
        });
        dress(k, w, CUT);
    });

    k.thing("castle north", Kind::Stands, &["castle"]);
    frame(k);
    k.foot = c.y;
    let gaps = [gap(16.0, 2.6, 1.2, 3.2, 1.3), gap(33.0, 4.6, 0.02, 5.0, 2.3), gap(62.0, 1.0, 2.2, 1.8, 0.5)];
    let w = Wall { len: 74.0, thick: 1.7, gaps: &gaps, broken: 0.875, round: 0.0 };
    k.within(at(37.0, -15.0, PI), |k| {
        k.paint(M::Stone, STONE);
        wall(k, w, &|_| low, &|x| {
            let whole = decay(x, 17.0);
            // a breach one can fly through
            let gone = (1.0 - ((x - 47.5) / 7.0).abs()).max(0.0);
            ((4.6 + 3.4 * whole).max(5.7) - 7.4 * gone.powf(0.6)).max(0.7) + if whole > 0.55 && gone == 0.0 { teeth(x) } else { 0.0 }
        });
        dress(k, w, CUT);
    });
    k.thing("castle east", Kind::Stands, &["castle"]);
    frame(k);
    k.foot = c.y;
    k.within(at(37.0, 13.3, PI / 2.0), |k| {
        k.paint(M::Stone, STONE);
        let gaps = [gap(5.0, 1.6, 2.4, 2.6, 0.8)];
        let w = Wall { len: 26.6, thick: 1.7, gaps: &gaps, broken: 0.875, round: 0.0 };
        wall(k, w, &|_| low, &|x| 5.8 + 1.4 * decay(x, 23.0));
        dress(k, w, CUT);
    });
    // gate tower: a way through with an arch at both ends
    k.thing("castle gate", Kind::Stands, &["castle"]);
    frame(k);
    k.foot = c.y;
    k.within(at(-33.0, 0.0, 0.0), |k| {
        k.paint(M::Stone, STONE);
        let way = [gap(4.6, 3.5, 0.02, 4.4, 1.75), gap(4.6, 1.5, 7.4, 2.4, 0.75)];
        let slit = [gap(2.6, 0.5, 6.0, 1.6, 0.25), gap(5.6, 0.5, 6.0, 1.6, 0.25)];
        walls(k, 4.0, 4.6, 1.4, [&slit, &way, &slit, &way], 0.875, low, &|i, x| 12.2 + teeth(x + i as f32 * 0.3) - if i == 2 { 3.2 * decay(x, 31.0) } else { 0.0 }, Some(CUT));
        // vault over the way, a floor of beams above
        k.paint(M::Stone, STONE);
        k.block(v3(-2.62, 5.0, -3.22), v3(2.62, 5.5, 3.22), 0.0);
    });
    for (i, (z0, z1)) in [(-13.3f32, -4.6f32), (4.6, 13.3)].into_iter().enumerate() {
        k.thing(format!("castle west {i}"), Kind::Stands, &["castle"]);
        frame(k);
        k.foot = c.y;
        k.within(at(-35.0, z0, -PI / 2.0), |k| {
            k.paint(M::Stone, STONE);
            wall(k, Wall { len: z1 - z0, thick: 1.7, gaps: &[], broken: 0.875, round: 0.0 }, &|_| low, &|x| 5.6 + 1.6 * decay(x + z0, 29.0));
        });
    }
    // round tower at the corner over the lake
    k.thing("castle round", Kind::Stands, &["castle"]);
    frame(k);
    k.foot = c.y;
    k.within(at(-37.0, 15.0, 0.0), |k| {
        k.paint(M::Stone, STONE);
        let r = 4.6;
        let len = TAU * r;
        let gaps = [gap(len * 0.02 + 1.0, 1.5, 5.0, 2.6, 0.75), gap(len * 0.78, 1.5, 5.0, 2.6, 0.75), gap(len * 0.9, 1.0, 9.6, 2.0, 0.5), gap(len * 0.40, 2.4, 6.6, 3.0, 1.2)];
        let w = Wall { len, thick: 1.3, gaps: &gaps, broken: 0.80, round: r };
        wall(k, w, &|_| low, &|x| { let a = x / len; let d = (a - 0.42).abs().min(1.0 - (a - 0.42).abs()); 9.9 + 5.4 * smooth(0.10, 0.36, d) - 1.2 * decay(x, 37.0) });
        dress(k, w, CUT);
    });

    // the keep: four storeys high, one corner has come down
    k.thing("castle keep", Kind::Stands, &["castle"]);
    frame(k);
    k.foot = c.y;
    k.within(at(24.0, -3.4, 0.0), |k| {
        k.paint(M::Stone, STONE);
        let (a, b) = (6.6f32, 6.2f32);
        let door = |m: f32| gap(m, 3.4, 0.02, 4.4, 1.7);
        let tall = |m: f32, y: f32| gap(m, 2.4, y, 3.6, 1.2);
        let south = [door(6.6), tall(6.6, 8.0), gap(6.6, 1.0, 15.0, 2.0, 0.5)];
        let east = [door(6.2), tall(6.2, 14.6)];
        let north = [door(6.6), tall(6.6, 8.0), tall(6.6, 14.6)];
        let west = [door(6.2), tall(6.2, 8.0), tall(6.2, 14.6)];
        let top = |i: usize, x: f32| {
            // how far from the fallen corner (+x, +z)
            let d = match i {
                0 => 2.0 * a - x,
                1 => x,
                2 => x + 2.0 * b,
                _ => 2.0 * a + 2.0 * b - x,
            };
            (6.4 + 1.65 * d.powf(0.92) + 2.2 * (decay(d, 41.0) - 0.5)).min(21.6 + teeth(d))
        };
        walls(k, a, b, 1.6, [&south, &east, &north, &west], 0.875, low, &top, Some(CUT));
        // beams of a floor that is gone, and corbels
        for (y, n) in [(6.3f32, 2), (12.9, 3)] {
            for i in 0..n {
                let z = -3.7 + i as f32 * 2.1;
                k.paint(M::Plank, OLD);
                k.bar(v3(-a + 0.9, y, z), v3(if i == 1 { a - 0.9 } else { -a + 4.0 + i as f32 }, y - if i == 1 { 0.0 } else { 0.25 }, z), 0.24, 0.28);
            }
        }
    });

    // the great hall against the wall to the lake: gables and a wall to the yard
    k.thing("castle hall", Kind::Stands, &["castle"]);
    frame(k);
    k.foot = c.y;
    k.within(at(-13.0, 7.8, 0.0), |k| {
        k.paint(M::Stone, STONE);
        let g0 = [gap(4.3, 2.8, 0.02, 3.8, 1.4), gap(4.3, 1.8, 6.2, 2.6, 0.9)];
        for (x, yaw) in [(11.8, PI / 2.0), (-11.8, -PI / 2.0)] {
            let z = if yaw > 0.0 { 5.6 } else { -5.6 };
            k.within(at(x, z, yaw), |k| {
                let w = Wall { len: 11.1, thick: 1.0, gaps: &g0, broken: 0.62, round: 0.0 };
                wall(k, w, &|_| -1.5, &|u| (7.2 + 5.6 * (1.0 - ((u - 5.55) / 5.55).abs()) - if yaw < 0.0 { 3.4 * decay(u, 47.0) } else { 0.5 + 1.7 * decay(u * 1.4, 83.0) }).max(4.2));
                dress(k, w, CUT);
            });
        }
        k.within(at(10.8, -4.6, PI), |k| {
            let gaps = [gap(4.0, 2.6, 0.02, 3.6, 1.3), gap(10.8, 1.6, 1.8, 3.0, 0.8), gap(16.6, 2.6, 0.02, 3.6, 1.3)];
            let w = Wall { len: 21.6, thick: 1.0, gaps: &gaps, broken: 0.875, round: 0.0 };
            wall(k, w, &|_| -1.5, &|u| 4.4 + 2.2 * decay(u, 53.0));
            dress(k, w, CUT);
        });
    });
    // well in the yard
    k.thing("castle well", Kind::Stands, &[]);
    frame(k);
    k.within(at(5.0, -5.4, 0.0), |k| {
        k.paint(M::Stone, CUT);
        wall(k, Wall { len: TAU * 1.15, thick: 0.35, gaps: &[], broken: 0.0, round: 1.15 }, &|_| -0.6, &|_| 0.85);
        k.paint(M::Rubber, [0.05, 0.06, 0.06]);
        k.disc(v3(0.0, 0.08, 0.0), Vec3::Y, 0.9, 16);
        k.paint(M::Wood, OLD);
        for s in [-1.0f32, 1.0] {
            k.block(v3(s * 0.98 - 0.07, 0.82, -0.07), v3(s * 0.98 + 0.07, 2.2, 0.07), 0.01);
        }
        k.paint(M::Plank, OLD);
        k.cone(v3(-1.15, 1.75, 0.0), v3(1.15, 1.75, 0.0), 0.10, 0.10, 8, true);
        for s in [-1.0f32, 1.0] {
            k.paint(M::Shingle, GREY);
            let p = [v3(-1.35, 2.1, s * 0.85), v3(1.35, 2.1, s * 0.85), v3(1.35, 2.7, 0.0), v3(-1.35, 2.7, 0.0)];
            plate(k, if s > 0.0 { p } else { [p[1], p[0], p[3], p[2]] }, 0.05, (M::Wood, OLD));
        }
    });
    // stones that came down
    for (i, (x, z, e)) in [(33.0, 4.4, 0.8f32), (31.2, 6.6, 0.55), (28.2, 5.2, 0.4), (-9.5, -10.2, 0.6), (-12.4, -9.0, 0.4), (-6.6, -11.4, 0.5), (12.0, 10.4, 0.45), (-25.0, -10.8, 0.4)].into_iter().enumerate() {
        k.thing(format!("rubble {i}"), Kind::Stands, &[]);
        let p = c.at(x, z);
        let f = Affine3A::from_scale_rotation_translation(Vec3::splat(e), Quat::from_rotation_y(i as f32 * 2.1), v3(p.x, c.y - 0.28 * e, p.y));
        prop(k, if i % 2 == 0 { "boulder_a" } else { "boulder_b" }, f, [0.66, 0.69, 0.72]);
    }
}

// ---- where people live ----

fn chalet(k: &mut Kit, a: f32, b: f32, kind: u8, seed: i32) {
    let dark = [[0.56, 0.44, 0.33], [0.47, 0.38, 0.30], [0.64, 0.52, 0.39]][seed as usize % 3];
    let w = |m: f32, y: f32| gap(m, 0.95, y, 1.15, 0.0);
    let sh = [[0.20, 0.36, 0.26], [0.50, 0.14, 0.11], [0.22, 0.32, 0.40]][seed as usize % 3];
    let up = 3.65;
    let front = [w(1.7, 1.75), w(a, 1.75), w(2.0 * a - 1.7, 1.75), w(a - 2.03, up + 0.75), gap(a, 0.95, up + 0.02, 1.95, 0.0), w(a + 2.03, up + 0.75)];
    let side = [w(2.0, 1.75), gap(b + 0.6, 1.0, 0.04, 2.05, 0.0), w(2.0 * b - 1.9, 1.75)];
    let back = [w(1.9, 1.75), w(2.0 * a - 1.9, 1.75)];
    let other = [w(2.0, 1.75), w(b, 1.75), w(2.0 * b - 2.0, 1.75)];
    let h = House {
        a, b, base: if kind == 0 { 1.15 } else { 0.7 }, eaves: if kind == 0 { 4.75 } else { 3.05 }, ridge: if kind == 0 { 4.75 } else { 3.05 } + a * 0.46, over: (1.15, 1.7),
        wall: (M::Plank, dark), stone: (M::Stone, STONE), roof: (M::Shingle, [0.27, 0.27, 0.275]), wood: dark.map(|c| c * 0.86), shutter: Some(sh), logs: true, open: false,
        gaps: if kind == 0 { [&front, &side, &back, &other] } else { [&front[..3], &side, &back, &other] }, seed,
    };
    built::house(k, &h, -1.6);
    if kind == 0 {
        balcony(k, 0.35 - a, a - 0.35, up, b, 1.15, dark.map(|c| c * 1.12));
    }
    let slope = (h.ridge - h.eaves) / a;
    chimney(k, a * 0.42, -b * 0.35, h.ridge - slope * (a * 0.42 + 0.4) - 0.1, h.ridge + 0.75, (M::Stone, STONE));
    // a bench at the wall, wood stacked under the eaves
    k.paint(M::Plank, GREY);
    k.block(v3(0.8 - a, 0.42, b + 0.35), v3(3.0 - a, 0.47, b + 0.72), 0.01);
    k.paint(M::Wood, GREY);
    for x in [1.0 - a, 2.7 - a] {
        k.block(v3(x, -0.3, b + 0.4), v3(x + 0.08, 0.42, b + 0.68), 0.01);
    }
    k.within(Affine3A::from_translation(v3(-a - 0.12, 0.0, 0.0)), |k| {
        for i in 0..11 {
            for j in 0..6 {
                let q = seed * 100 + i * 7 + j;
                let r = 0.075 + 0.02 * dice(q, 3);
                let c = v3(-0.55 - 0.04 * dice(q, 4), 0.09 + j as f32 * 0.165, -b + 2.6 + (i as f32 + 0.5 * (j % 2) as f32) * 0.18);
                k.paint(M::Plank, [0.62, 0.50, 0.36]);
                k.fine(1, |k| k.cone(c, c + Vec3::X * 0.5, r, r, 7, true));
            }
        }
    });
}

fn barn(k: &mut Kit) {
    // on stones shaped like mushrooms, to keep the mice out
    let (a, b) = (2.9f32, 3.8f32);
    let door = [gap(a, 3.2, 0.62, 2.9, 0.0)];
    let hay = [gap(b, 1.8, 1.7, 1.2, 0.0)];
    let h = House { a, b, base: 0.62, eaves: 3.75, ridge: 5.25, over: (0.9, 1.0), wall: (M::Plank, OLD), stone: (M::Stone, STONE), roof: (M::Shingle, GREY), wood: OLD.map(|c| c * 0.9), shutter: None, logs: true, open: true, gaps: [&door, &hay, &door, &hay], seed: 1 };
    k.within(Affine3A::IDENTITY, |k| {
        k.paint(M::Stone, STONE);
        for x in [-a + 0.3, 0.0, a - 0.3] {
            for z in [-b + 0.3, 0.0, b - 0.3] {
                k.block(v3(x - 0.18, -0.9, z - 0.18), v3(x + 0.18, 0.34, z + 0.18), 0.03);
                k.lathe(v3(x, 0.33, z), Vec3::Y, &[(0.0, 0.0), (0.34, 0.01), (0.38, 0.05), (0.34, 0.09), (0.0, 0.10)], 10);
            }
        }
        k.paint(M::Plank, OLD);
        k.block(v3(-a - 0.02, 0.43, -b - 0.02), v3(a + 0.02, 0.60, b + 0.02), 0.012);
        // walls and roof as those of a house without its stone
        let t = 0.18;
        for (i, gaps) in h.gaps.into_iter().enumerate() {
            let gable = i % 2 == 0;
            let (len, off) = if gable { (2.0 * a, b) } else { (2.0 * b, a) };
            let short = if gable { 0.0 } else { t };
            let f = Affine3A::from_rotation_y(PI * 0.5 * i as f32) * Affine3A::from_translation(v3(-len * 0.5 + short, 0.0, off));
            let list: Vec<Gap> = gaps.iter().map(|g| Gap { x0: g.x0 - short, x1: g.x1 - short, ..*g }).collect();
            k.within(f, |k| {
                k.paint(M::Plank, OLD);
                wall(k, Wall { len: len - 2.0 * short, thick: t, gaps: &list, broken: 0.0, round: 0.0 }, &|_| 0.598, &|x| if gable { h.eaves + (h.ridge - h.eaves) * (1.0 - ((x - a) / a).abs()) } else { h.eaves } - 0.02);
            });
        }
        roof(k, &h);
    });
}

fn hamlet(k: &mut Kit, gr: &Ground) {
    let g = |x: f32, z: f32| gr.at(x, z);
    for (i, (x, z, yaw, a, b, kind)) in CHALETS.into_iter().enumerate() {
        k.thing(format!("house {i}"), Kind::Stands, &[]);
        k.place(v3(x, g(x, z), z), yaw);
        chalet(k, a, b, kind, i as i32);
    }
    for (i, (x, z, yaw)) in BARNS.into_iter().enumerate() {
        k.thing(format!("barn {i}"), Kind::Stands, &[]);
        k.place(v3(x, g(x, z), z), yaw);
        barn(k);
    }
    // the chapel
    let (x, z, yaw) = CHAPEL;
    k.thing("chapel", Kind::Stands, &[]);
    k.place(v3(x, g(x, z), z), yaw);
    let white = [0.70, 0.71, 0.71];
    let w = |m: f32| gap(m, 0.8, 1.7, 2.2, 0.4);
    let (l, r) = ([w(3.0), w(6.0), w(9.0)], [w(3.0), w(6.0), w(9.0)]);
    let h = House { a: 3.5, b: 6.0, base: 0.35, eaves: 4.7, ridge: 8.3, over: (0.45, 0.35), wall: (M::Plaster, white), stone: (M::Stone, STONE), roof: (M::Shingle, [0.30, 0.31, 0.325]), wood: OLD, shutter: None, logs: false, open: false, gaps: [&[], &r, &[], &l], seed: 3 };
    built::house(k, &h, -1.4);
    k.within(Affine3A::from_translation(v3(0.0, 0.0, 7.62)), |k| {
        k.paint(M::Plaster, white);
        let bell = [gap(1.6, 1.3, 9.2, 2.2, 0.65)];
        let door = [gap(1.6, 1.5, 0.05, 2.8, 0.75), gap(1.6, 1.3, 9.2, 2.2, 0.65)];
        walls(k, 1.6, 1.6, 0.45, [&door, &bell, &bell, &bell], 0.0, -1.4, &|_, _| 12.4, Some(CUT));
        k.within(Affine3A::from_translation(v3(-1.6, 0.0, 1.6)), |k| {
            let g = Gap { y1: door[0].y1 + 0.1, arch: 0.55, ..door[0] };
            window(k, &g, [0.40, 0.26, 0.17], None, true, 9);
        });
        // spire
        k.paint(M::Shingle, [0.30, 0.31, 0.325]);
        let (e, y0, y1) = (1.95f32, 12.3f32, 17.6f32);
        let c = [v3(-e, y0, e), v3(e, y0, e), v3(e, y0, -e), v3(-e, y0, -e)];
        let q = c.map(|p| v3(p.x * 0.55, y0 + 1.5, p.z * 0.55));
        for i in 0..4 {
            let j = (i + 1) % 4;
            k.quad([c[i], c[j], q[j], q[i]]);
            let t = v3(0.0, y1, 0.0);
            k.quad([q[i], q[j], t + (q[j] - t) * 0.02, t + (q[i] - t) * 0.02]);
        }
        k.paint(M::Wood, OLD);
        k.quad([c[3], c[2], c[1], c[0]]);
        k.paint(M::Metal, [0.75, 0.62, 0.25]);
        k.lathe(v3(0.0, y1 - 0.08, 0.0), Vec3::Y, &[(0.03, 0.0), (0.14, 0.12), (0.03, 0.26), (0.02, 1.2), (0.0, 1.22)], 10);
        k.bar(v3(-0.32, y1 + 0.75, 0.0), v3(0.32, y1 + 0.75, 0.0), 0.04, 0.04);
        // the bell on its beam
        k.paint(M::Plank, OLD);
        k.bar(v3(-1.2, 11.15, 0.0), v3(1.2, 11.15, 0.0), 0.16, 0.18);
        k.paint(M::Metal, [0.46, 0.36, 0.17]);
        k.lathe(v3(0.0, 10.25, 0.0), Vec3::Y, &[(0.44, 0.0), (0.38, 0.08), (0.27, 0.42), (0.22, 0.7), (0.05, 0.82)], 16);
        k.paint(M::Plank, OLD);
        k.block(v3(-1.2, 9.05, -1.2), v3(1.2, 9.14, 1.2), 0.0);
    });

    // fences and walls of the meadows
    let f = |l: &[(f32, f32)]| l.iter().map(|p| vec2(p.0, p.1)).collect::<Vec<_>>();
    for (i, l) in [f(&[(-8.0, 228.0), (-4.0, 246.0), (6.0, 262.0), (24.0, 268.0), (42.0, 262.0)]), f(&[(100.0, 232.0), (84.0, 240.0), (66.0, 238.0)]), f(&[(6.0, -228.0), (22.0, -232.0), (42.0, -226.0), (66.0, -221.0)])].into_iter().enumerate() {
        k.thing(format!("fence {i}"), Kind::Stands, &[]);
        fence(k, &l, &g, i as i32 + 1);
    }
    for (i, l) in [f(&[(-70.0, -100.0), (-84.0, -112.0), (-92.0, -128.0)]), f(&[(112.0, 178.0), (138.0, 172.0), (160.0, 160.0), (176.0, 142.0)]), f(&[(-60.0, 186.0), (-48.0, 196.0), (-44.0, 214.0), (-48.0, 232.0)])].into_iter().enumerate() {
        k.thing(format!("field wall {i}"), Kind::Stands, &[]);
        dry_wall(k, &l, &g, 1.05, STONE, 60.0 + i as f32 * 9.0);
    }
    // a hollow log full of water
    k.thing("trough", Kind::Stands, &[]);
    let p = vec2(-39.0, -121.0);
    k.place(v3(p.x, g(p.x, p.y), p.y), 1.25);
    k.paint(M::Plank, OLD);
    k.slab(&[(-1.7, 0.05), (1.7, 0.05), (1.7, 0.14), (-1.7, 0.14)], -0.3, 0.3);
    for (a, b) in [(v3(-1.7, 0.14, -0.3), v3(1.7, 0.55, -0.2)), (v3(-1.7, 0.14, 0.2), v3(1.7, 0.55, 0.3)), (v3(-1.7, 0.14, -0.199), v3(-1.55, 0.55, 0.199)), (v3(1.55, 0.14, -0.199), v3(1.7, 0.55, 0.199))] {
        k.block(a, b, 0.01);
    }
    k.paint(M::Glass, [0.4, 0.5, 0.2]);
    k.quad([v3(-1.55, 0.48, 0.2), v3(1.55, 0.48, 0.2), v3(1.55, 0.48, -0.2), v3(-1.55, 0.48, -0.2)]);
    k.paint(M::Wood, OLD);
    k.block(v3(-0.08, -0.4, -0.48), v3(0.08, 1.25, -0.33), 0.015);
    k.paint(M::Metal, [0.42, 0.40, 0.36]);
    k.pipe(&[v3(0.0, 1.05, -0.35), v3(0.0, 1.05, -0.1), v3(0.0, 0.92, -0.04)], 0.025, 7);
    for x in [-1.2, 1.2] {
        k.paint(M::Stone, STONE);
        k.block(v3(x - 0.18, -0.4, -0.34), v3(x + 0.18, 0.055, 0.34), 0.03);
    }
}

// ---- by the lake ----

fn shore(k: &mut Kit, gr: &Ground) {
    let g = |x: f32, z: f32| gr.at(x, z);
    // landing with boats
    let (x, z, yaw) = (8.0f32, 158.0f32, 1.45f32);
    k.thing("jetty", Kind::Stands, &["boat"]);
    k.place(v3(x, 0.0, z), yaw);
    let (s, c) = yaw.sin_cos();
    let on = |u: f32| vec2(x + c * u, z - s * u);
    jetty(k, 16.0, 1.9, LAKE + 0.55, &|u| { let p = on(u); g(p.x, p.y) });
    for (i, (u, w, col)) in [(8.5f32, 2.1f32, [0.22, 0.40, 0.50]), (12.6, -2.1, [0.55, 0.20, 0.14])].into_iter().enumerate() {
        k.thing(format!("boat {i}"), Kind::Held, &["jetty"]);
        let p = v3(x + c * u + s * w, LAKE + 0.0, z - s * u + c * w);
        k.place(p, yaw + 0.06 - i as f32 * 0.13);
        k.foot = -999.0;
        k.twice(|k| boat(k, col));
        // a line to the post
        k.place(v3(x, 0.0, z), yaw);
        k.paint(M::Rubber, [0.62, 0.58, 0.48]);
        k.cone(v3(u + 2.05, LAKE + 0.60, w * 0.98), v3([10.6, 15.8][i], LAKE + 1.05, w.signum() * 0.95), 0.014, 0.014, 5, false);
    }
    // the tower at the outlet of the brook: half of it stands
    let (x, z) = TOWER;
    k.thing("shore tower", Kind::Stands, &["shore"]);
    k.place(v3(x, g(x, z), z), 0.6);
    k.paint(M::Stone, STONE);
    let r = 5.4;
    let len = TAU * r;
    let gaps = [gap(len * 0.06, 3.0, 0.02, 4.0, 1.5), gap(len * 0.56, 3.0, 0.02, 4.0, 1.5), gap(len * 0.40, 1.8, 6.2, 2.8, 0.9), gap(len * 0.72, 1.8, 6.2, 2.8, 0.9)];
    let w = Wall { len, thick: 1.35, gaps: &gaps, broken: 0.85, round: r };
    wall(k, w, &|_| -4.0, &|x| { let a = x / len; let d = (a - 0.06).abs().min(1.0 - (a - 0.06).abs()); 5.4 + 9.0 * smooth(0.10, 0.36, d) - 1.6 * decay(x, 71.0) });
    dress(k, w, CUT);
}

/// What the courses pass, see route.rs.
#[cfg(test)]
pub fn routes(g: &dyn Fn(f32, f32) -> f32) -> (Vec<super::route::Route>, f32, Option<f32>, &'static str) {
    let h = |x: f32, z: f32| g(x, z).max(LAKE);
    let up = |x: f32, z: f32, y: f32| v3(x, h(x, z) + y, z);
    // in the castle: along the ridge, towards the lake, over its floor
    let c = |u: f32, w: f32, y: f32| { let p = CASTLE.at(u, w); v3(p.x, CASTLE.y + y, p.y) };
    let barn = |i: usize, e: f32| { let (x, z, a) = BARNS[i]; v3(x + a.sin() * 10.0 * e, h(x, z) + 2.15, z + a.cos() * 10.0 * e) };
    let tower = |e: f32| v3(TOWER.0 + 0.829 * 11.0 * e, h(TOWER.0 + 0.5, TOWER.1) + if e > 0.0 { 2.7 } else { 2.3 }, TOWER.1 + 0.559 * 11.0 * e);
    let start = up(PAD.0 + 13.0, PAD.1 + 2.6, 3.7);
    // through the gate into the yard
    let (g0, g1) = (c(-46.0, 0.0, 3.2), c(-22.0, 0.0, 2.3));
    let list: Vec<(&str, Vec<Vec3>)> = vec![
        ("TarnCircuit", vec![start, up(30.0, -40.0, 4.0), up(110.0, -40.0, 4.0), tower(-2.1), tower(-1.0), tower(0.75), up(212.0, -62.0, 6.0), up(200.0, -20.0, 6.0), up(178.0, 50.0, 4.0), up(120.0, 120.0, 3.0), up(30.0, 140.0, 3.0), up(6.0, 200.0, 5.0), up(-60.0, 170.0, 5.0), up(-150.0, 90.0, 4.0), up(-100.0, 0.0, 4.0), up(-20.0, -60.0, 4.0)]),
        ("RidgeAndShore", vec![start, g0, g1, c(-15.0, -6.5, 3.0), c(-9.0, -24.0, 5.0), up(120.0, -190.0, 6.0), up(158.0, -140.0, 6.0), up(150.0, -108.0, 6.0), tower(-2.1), tower(-1.0), tower(0.75), up(212.0, -62.0, 6.0), up(204.0, -26.0, 7.0), up(110.0, -40.0, 4.0), up(40.0, -44.0, 4.0), up(-20.0, -70.0, 4.0)]),
        ("CastleKeys", vec![start, g0, g1, c(8.5, -3.4, 2.4), c(23.0, -2.6, 2.4), c(24.0, 9.6, 2.8), c(8.0, 10.0, 9.4), c(4.0, 26.0, 11.0), c(-10.0, 30.0, 6.0), up(-20.0, -60.0, 5.0), up(-24.0, -130.0, 7.0), up(2.0, -210.0, 6.0), c(-10.5, -24.0, 5.0), c(-10.5, -8.0, 4.0), c(2.0, -9.0, 5.0), c(10.0, 10.0, 10.0), c(17.0, 23.0, 11.5), c(24.0, 12.0, 10.0), c(24.0, -15.5, 9.8), c(4.0, -26.0, 8.0)]),
        ("MeadowSprint", vec![start, up(20.0, -10.0, 4.0), up(20.0, 130.0, 4.0), up(6.0, 200.0, 5.0), barn(1, 2.4), barn(1, 1.0) + v3(0.0, 0.4, 0.0), barn(1, -1.0) + v3(0.0, 0.3, 0.0), up(-60.0, 180.0, 4.0), up(-20.0, 160.0, 4.0), up(84.0, 160.0, 5.0), up(110.0, 190.0, 5.0), up(84.0, 236.0, 5.0), up(40.0, 262.0, 5.0)]),
        ("HighTrail", vec![start, up(-14.0, -104.0, 5.0), up(-20.0, -150.0, 6.0), up(0.0, -212.0, 6.0), up(40.0, -240.0, 6.0), up(110.0, -215.0, 6.0), up(200.0, -190.0, 7.0), up(280.0, -140.0, 7.0), up(312.0, -60.0, 11.0), up(270.0, 10.0, 10.0), up(200.0, 40.0, 7.0), up(120.0, -36.0, 5.0), up(20.0, -40.0, 5.0)]),
        ("FarShore", vec![start, up(-20.0, -40.0, 3.0), up(-100.0, 10.0, 3.0), up(-170.0, 60.0, 5.0), up(-190.0, 110.0, 6.0), up(-120.0, 150.0, 4.0), up(-60.0, 170.0, 5.0), up(10.0, 190.0, 5.0), up(24.0, 130.0, 3.0), up(40.0, 50.0, 3.0), up(20.0, -30.0, 3.0), up(-20.0, -70.0, 4.0)]),
        ("ArchHopper", vec![start, g0, g1, c(4.0, -9.8, 2.5), c(4.0, -23.0, 3.0), c(-10.5, -24.0, 5.0), c(-10.5, -8.0, 4.0), c(8.5, -3.4, 2.4), c(23.0, -2.6, 2.4), c(24.0, 9.6, 2.8), c(11.5, 5.0, 3.4), c(11.0, 23.0, 3.6)]),
        ("BarnStorm", vec![start, up(-16.0, -150.0, 5.0), up(4.0, -212.0, 6.0), up(50.0, -222.0, 5.0), up(70.0, -218.4, 4.4), barn(2, -1.0) + v3(0.0, 0.7, 0.0), barn(2, 1.0), up(118.0, -210.0, 5.0), up(104.0, -192.0, 5.0), up(80.0, -194.0, 5.0), up(50.0, -200.0, 5.0)]),
        ("BoatLanding", vec![start, up(0.0, -20.0, 3.0), up(6.0, 100.0, 3.0), up(12.0, 128.0, 2.6), up(-14.0, 144.0, 3.0), up(-30.0, 120.0, 3.0), up(30.0, 90.0, 2.6), up(90.0, 130.0, 3.0), up(60.0, 160.0, 4.0)]),
        ("ChapelRound", vec![start, up(10.0, 0.0, 4.0), up(20.0, 140.0, 5.0), up(26.0, 200.0, 6.0), up(52.0, 214.0, 7.0), up(72.0, 206.0, 6.0), up(68.0, 180.0, 6.0), up(40.0, 178.0, 6.0), up(30.0, 196.0, 8.0), up(16.0, 212.0, 9.0)]),
        ("CliffHanger", vec![start, up(6.0, -76.0, 6.0), up(36.0, -80.0, 8.0), up(80.0, -84.0, 9.0), up(120.0, -104.0, 9.0), up(150.0, -126.0, 8.0), up(172.0, -152.0, 7.0), up(150.0, -186.0, 7.0)]),
        ("FirstLight", vec![start, up(0.0, -60.0, 4.0), up(40.0, -44.0, 4.0), up(80.0, -40.0, 4.0), up(110.0, -20.0, 4.0), up(84.0, 4.0, 4.0), up(40.0, 0.0, 4.0), up(0.0, -30.0, 4.0), up(-14.0, -64.0, 4.0)]),
        ("ForestLane", vec![start, up(-14.0, -104.0, 5.0), up(-20.0, -150.0, 5.0), up(-24.0, -200.0, 5.0), up(-50.0, -250.0, 6.0), up(0.0, -255.0, 7.0), up(40.0, -240.0, 8.0), up(66.0, -226.0, 7.0), up(57.0, -203.0, 8.0)]),
        ("HamletSlalom", vec![start, up(-26.0, -116.0, 3.5), up(-44.0, -132.0, 5.0), up(-62.0, -150.0, 7.0), up(-90.0, -140.0, 6.0), up(-86.0, -108.0, 6.0), up(-66.0, -86.0, 5.0), up(-44.0, -74.0, 5.0), up(-16.0, -74.0, 4.0)]),
        ("HighPasture", vec![start, up(-60.0, -70.0, 6.0), up(-110.0, -80.0, 7.0), up(-160.0, -50.0, 7.0), up(-190.0, 20.0, 7.0), up(-190.0, 90.0, 6.0), up(-130.0, 60.0, 4.0), up(-80.0, 20.0, 4.0), up(-30.0, -30.0, 3.0)]),
        ("KeepSpiral", vec![start, g0, g1, c(8.5, -3.4, 2.4), c(23.0, -2.6, 2.4), c(24.0, 9.6, 2.8), c(8.0, 10.0, 9.4), c(4.0, 25.0, 11.0), c(15.0, 29.0, 11.5), c(24.0, 19.0, 10.4), c(24.0, -15.5, 9.8), c(14.0, -20.0, 12.5), c(4.0, -14.0, 15.0), c(1.0, -3.4, 16.4), c(38.0, -3.4, 16.4), c(44.0, 6.0, 19.0), c(34.0, 16.0, 22.0), c(14.0, 16.0, 24.0), c(-4.0, 6.0, 22.0)]),
        ("LakeSkimmer", vec![start, up(20.0, -10.0, 2.6), up(30.0, 110.0, 2.6), up(-30.0, 90.0, 2.4), up(-90.0, 60.0, 2.4), up(-60.0, 0.0, 2.4), up(10.0, -30.0, 2.4), up(90.0, -10.0, 2.4), up(130.0, 30.0, 2.4)]),
        ("OuterWard", vec![start, c(-75.0, 45.0, -14.0), c(-50.0, 27.0, 17.0), c(-20.0, 23.0, 17.0), c(6.0, 23.0, 17.0), c(34.0, 22.0, 17.0), c(46.0, 2.0, 14.0), c(36.0, -20.0, 14.0), c(20.0, -25.0, 9.0), c(-2.0, -24.0, 6.0), c(-15.0, -6.5, 3.2), g1, g0]),
        ("ShoreTower", vec![start, up(30.0, -40.0, 3.0), up(120.0, -40.0, 3.0), up(170.0, -60.0, 4.0), tower(-2.1), tower(-1.0), tower(0.75), up(212.0, -62.0, 6.0), up(204.0, -26.0, 7.0), up(180.0, -10.0, 6.0), up(152.0, -24.0, 5.0), up(148.0, -56.0, 4.0)]),
        ("YardLoop", vec![start, g0, g1, c(-12.0, -8.0, 3.0), c(9.0, -10.0, 3.4), c(12.0, 5.0, 4.0), c(3.0, 9.0, 8.0), c(-13.0, 7.8, 14.0), c(-25.0, -4.0, 10.0), c(0.0, -10.0, 9.0), c(8.0, 6.0, 10.0)]),
    ];
    (list, 14.0, Some(LAKE), "src/places/alpine_courses.in")
}

#[test]
#[ignore]
fn bake_alpine() {
    crate::look::shade::bake(&make().1, &std::env::var("LIGHT").expect("LIGHT: where to write"));
}

/// Nothing clips, floats or flickers.
#[test]
fn built_well() {
    let (_, s) = make();
    let f = crate::look::check::faults(&s.kit, |x, z| s.ground.at(x, z));
    assert!(f.is_empty(), "{} faults:\n{}", f.len(), f.join("\n"));
}

#[cfg(test)]
pub fn probes() -> (Vec<(Vec3, Vec3)>, Vec<Vec3>) {
    let c = |u: f32, w: f32, y: f32| { let p = CASTLE.at(u, w); v3(p.x, CASTLE.y + y, p.y) };
    let ground = make().1.ground;
    let g = |x: f32, z: f32| ground.at(x, z);
    let barn = |i: usize, e: f32| { let (x, z, a) = BARNS[i]; v3(x + a.sin() * e, g(x, z) + 2.1, z + a.cos() * e) };
    let tower = |e: f32| v3(TOWER.0 + 0.829 * e, g(TOWER.0, TOWER.1) + 2.2, TOWER.1 + 0.559 * e);
    let open = vec![
        // the gate, the keep both ways and higher up, the breach, the doors of the yard
        (c(-42.0, 0.0, 2.4), c(-24.0, 0.0, 2.4)),
        (c(13.0, -3.4, 2.4), c(34.0, -3.4, 2.4)),
        (c(24.0, 8.0, 9.8), c(24.0, -14.0, 9.8)),
        (c(-10.5, -9.0, 4.0), c(-10.5, -20.0, 4.0)),
        (c(4.0, -11.0, 2.6), c(4.0, -20.0, 2.6)),
        (barn(0, 7.0), barn(0, -7.0)),
        (barn(1, 7.0), barn(1, -7.0)),
        (tower(8.0), tower(-8.0)),
    ];
    // two walls of the castle, under the hill
    (open, vec![c(0.0, 14.2, 2.0), c(30.0, -14.2, 2.0), v3(60.0, 30.0, -130.0)])
}
