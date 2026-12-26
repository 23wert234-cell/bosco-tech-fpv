//! A frozen lake behind an arched dam in a deep valley, from the open data of
//! swisstopo (tools/look_land.py, docs/PLACES.md). The dam, the village and
//! all else that is built here are made up.
use super::scape::*;
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use crate::look::kit::{v3, Kind, Kit};
use crate::look::parts::{self, dice, tussock};
use crate::look::winter as w;
use crate::look::{Ground, Scene, ASPHALT, CLIFF, GRASS, GRAVEL, SNOWS};
use macroquad::math::Affine3A;
use std::f32::consts::{FRAC_PI_2, PI};

const NAME: &str = "FrostDam";

pub const COURSES: &[Course] = &include!("frost_courses.in");

/// Centre of the arch.
const ARCH: (f32, f32) = (-37.0, 461.5);
/// Where its wall to the west ends.
const WING: (f32, f32) = (-109.0, 428.0);

/// The road through the valley.
const ROAD: [(f32, f32); 24] = [
    (-169.0, 399.0), (-191.0, 343.0), (-203.0, 300.0), (-206.0, 266.0), (-202.0, 205.0), (-197.0, 143.0), (-184.0, 92.0), (-143.0, 36.0), (-107.0, -10.0), (-72.0, -61.0), (-46.0, -113.0), (-22.0, -159.0),
    (-8.0, -190.0), (-6.0, -215.0), (6.0, -245.0), (20.0, -268.0), (41.0, -292.0), (52.0, -320.0), (62.0, -350.0), (72.0, -380.0), (88.0, -415.0), (100.0, -445.0), (108.0, -480.0), (112.0, -505.0),
];
/// Where it runs under a roof.
const GALLERY: [(f32, f32); 7] = [(-138.0, 29.7), (-125.0, 13.0), (-114.0, -1.0), (-105.0, -13.0), (-95.0, -27.5), (-85.0, -42.0), (-76.5, -54.5)];

/// Halt of the buses with the hall for them, and the building site.
const HALT: Flat = Flat { x: -243.0, z: 265.0, yaw: 0.0, a: 27.0, b: 47.0, y: 43.0, rim: 8.0, worn: 0.0 };
const SITE: Flat = Flat { x: -285.0, z: 345.0, yaw: 0.0, a: 21.0, b: 26.0, y: 58.5, rim: 10.0, worn: 0.0 };
const PARK: Flat = Flat { x: -226.0, z: 163.0, yaw: 0.0, a: 13.0, b: 17.0, y: 44.6, rim: 7.0, worn: 0.0 };

/// Where wheels go in the yard: round the platform, to the hall and to the bus
/// that waits; at the inn between the cars.
const WHEELS: [&[(f32, f32)]; 4] = [
    &[(-206.0, 265.5), (-221.0, 264.0), (-230.5, 257.0), (-236.5, 263.0), (-238.7, 276.0), (-239.0, 291.0), (-243.5, 297.5), (-247.6, 290.0), (-247.4, 268.0), (-247.0, 252.0), (-240.0, 246.0), (-229.0, 249.5), (-218.0, 262.0), (-206.0, 266.5)],
    &[(-220.0, 262.0), (-222.5, 250.0), (-223.0, 238.0), (-226.0, 229.5), (-231.5, 227.6)],
    &[(-222.0, 266.0), (-226.0, 276.0), (-227.0, 288.0), (-228.0, 297.0)],
    &[(-203.0, 160.0), (-213.0, 160.5), (-226.0, 162.0), (-226.3, 173.0)],
];

/// Edge of the ski jump, one flies to -x from it.
const JUMP: (f32, f32) = (385.0, -215.0);
/// Middle line of the half pipe, from where to where.
const PIPE: (f32, f32, f32) = (-268.0, 256.0, 344.0);

/// The cable car: stations, pylons with the height of the ropes over the ground.
const LIFT: [(f32, f32, f32); 4] = [(-232.0, 118.0, 4.4), (-160.0, 88.6, 19.0), (165.0, -44.1, 37.0), (248.0, -78.0, 4.4)];
/// The hanging bridge.
const BRIDGE: [(f32, f32); 2] = [(97.0, -303.0), (205.0, -300.0)];

/// Houses: middle, turn (their gable looks to z), half sizes, kind.
const HOMES: [(f32, f32, f32, f32, f32, u8); 19] = [
    (76.0, -322.0, 1.25, 4.6, 5.6, 0), (87.0, -352.0, 1.30, 4.2, 5.2, 1), (98.0, -384.0, 1.25, 4.8, 5.8, 2), (112.0, -417.0, 1.15, 4.2, 5.4, 0),
    (33.0, -318.0, 1.25, 4.4, 5.4, 2), (42.0, -345.0, 1.30, 4.8, 6.0, 0), (50.0, -374.0, 1.25, 4.2, 5.2, 1), (62.0, -403.0, 1.20, 5.0, 6.2, 2), (78.0, -436.0, 1.25, 4.4, 5.4, 0), (88.0, -468.0, 1.35, 4.6, 5.6, 2),
    (8.0, -330.0, 1.4, 4.2, 5.2, 0), (18.0, -362.0, 1.3, 4.6, 5.6, 1), (28.0, -392.0, 1.25, 4.4, 5.4, 0), (40.0, -424.0, 1.2, 4.2, 5.2, 0),
    (-252.0, 186.0, 1.75, 6.4, 8.2, 3), (-285.0, 168.0, 1.6, 4.4, 5.4, 0), (-262.0, 88.0, 1.4, 4.6, 5.6, 2), (-292.0, 118.0, 1.5, 4.2, 5.2, 1), (-228.0, 62.0, 1.1, 4.4, 5.6, 0),
];
const CHURCH: (f32, f32, f32) = (56.0, -462.0, 1.3);
/// Barns one can fly through: middle, turn.
const BARNS: [(f32, f32, f32); 3] = [(262.0, -140.0, 1.2), (214.0, -196.0, 0.5), (-206.0, 14.0, 0.75)];
const MAST: (f32, f32) = (-318.0, 40.0);

const PAD: (f32, f32) = (-40.0, 262.0);
const HEADING: Vec2 = Vec2::new(0.0, -1.0);

/// Metres to the middle of the road, and which piece of it.
fn road(p: Vec2) -> f32 {
    let mut best = f32::MAX;
    for l in ROAD.windows(2) {
        let (a, b) = (vec2(l[0].0, l[0].1), vec2(l[1].0, l[1].1));
        if p.x < a.x.min(b.x) - 12.0 || p.x > a.x.max(b.x) + 12.0 || p.y < a.y.min(b.y) - 12.0 || p.y > a.y.max(b.y) + 12.0 {
            continue;
        }
        let d = b - a;
        best = best.min(p.distance(a + d * ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0)));
    }
    best
}

fn roofed(p: Vec2) -> bool {
    GALLERY.windows(2).any(|l| {
        let (a, b) = (vec2(l[0].0, l[0].1), vec2(l[1].0, l[1].1));
        let d = b - a;
        p.distance(a + d * ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0)) < 6.5
    })
}

/// Metres to where wheels go.
fn wheels(l: &[(f32, f32)], p: Vec2) -> f32 {
    l.windows(2).map(|l| {
        let (a, b) = (vec2(l[0].0, l[0].1), vec2(l[1].0, l[1].1));
        let d = b - a;
        p.distance(a + d * ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0))
    }).fold(f32::MAX, f32::min)
}

/// From the centre of the arch: how far, and the angle from north to east.
fn arch(p: Vec2) -> (f32, f32) {
    let q = p - vec2(ARCH.0, ARCH.1);
    (q.length(), q.x.atan2(-q.y))
}

/// The ground is nowhere higher: the dam of the survey makes room for ours.
fn cap(p: Vec2) -> f32 {
    if p.x < -110.0 || p.x > 20.0 || p.y < 385.0 || p.y > 432.0 {
        return f32::MAX;
    }
    let (r, a) = arch(p);
    if r > w::RADIUS + 0.9 && r < w::RADIUS + 9.0 && a > -0.60 && a < 0.62 {
        return -0.04;
    }
    if r <= w::RADIUS + 0.9 && r > w::RADIUS - 15.0 && a > w::ENDS.0 - 0.02 && a < w::ENDS.1 + 0.03 {
        const LOW: [(f32, f32); 15] = [(-100.0, 8.0), (-90.0, 4.0), (-82.0, -4.0), (-76.0, -12.0), (-70.0, -26.0), (-60.0, -34.0), (-50.0, -44.0), (-30.0, -43.0), (-24.0, -36.0), (-20.0, -29.0), (-10.0, -18.0), (-5.0, -8.0), (0.0, -2.0), (5.0, 5.0), (13.0, 14.0)];
        let i = (1..LOW.len() - 1).find(|i| p.x < LOW[*i].0).unwrap_or(LOW.len() - 1);
        let (a, b) = (LOW[i - 1], LOW[i]);
        return mix(a.1, b.1, ((p.x - a.0) / (b.0 - a.0)).clamp(0.0, 1.0));
    }
    // (the wall beside it)
    if p.x < -72.0 && p.y > 400.0 { 9.6 } else { f32::MAX }
}

/// Heaped up: the hill below the jump, the walls of the half pipe, what the
/// plough left beside the road.
fn dig(p: Vec2) -> f32 {
    let mut up = 0.0;
    if p.x > 310.0 && p.x < 402.0 && (p.y - JUMP.1).abs() < 24.0 {
        let along = if p.x < JUMP.0 + 3.0 { smooth(318.0, 381.0, p.x) } else { smooth(401.0, 388.0, p.x) };
        up += 13.0 * along * smooth(23.0, 7.0, (p.y - JUMP.1).abs());
    }
    let u = (p.y - PIPE.0).abs();
    if u < 18.0 && p.x > PIPE.1 - 6.0 && p.x < PIPE.2 + 6.0 {
        let ends = smooth(PIPE.1 - 5.0, PIPE.1 + 6.0, p.x) * smooth(PIPE.2 + 5.0, PIPE.2 - 6.0, p.x);
        up += ends * if u < 9.0 { 4.1 * smooth(3.6, 9.4, u) - 0.5 } else { 3.5 * smooth(18.0, 11.0, u) };
    }
    let d = road(p);
    if d < 8.0 && HALT.off(p.x, p.y).min(PARK.off(p.x, p.y)) > 0.5 && !roofed(p) {
        up += smooth(3.7, 4.7, d) * smooth(7.6, 5.0, d) * (0.62 + 0.45 * noise2(p.x / 2.3, p.y / 2.3, 11.0));
    }
    -up
}

fn piste(p: Vec2) -> f32 {
    // (its edge is not a line)
    let e = 5.0 * noise2(p.x / 21.0, p.y / 21.0, 31.0);
    let run = smooth(14.0, 9.0, (p.y - JUMP.1 + e * 0.6).abs()) * smooth(206.0, 216.0, p.x) * smooth(400.0, 384.0, p.x);
    let slope = smooth(17.0, 11.0, (p.y + 308.0 + 9.0 * ((p.x - 230.0) / 60.0).sin() + e).abs()) * smooth(216.0, 226.0, p.x);
    let pipe = smooth(13.0, 10.0, (p.y - PIPE.0).abs()) * smooth(244.0, 252.0, p.x) * smooth(352.0, 344.0, p.x);
    run.max(slope).max(pipe)
}

fn own(p: Vec2) -> Option<Own> {
    let n = |a: f32, b: f32, k: f32| noise2(p.x / a, p.y / b, k);
    let white = [238.0, 242.0, 250.0];
    let blend = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| mix(a[i], b[i], t.clamp(0.0, 1.0)));
    let d = road(p);
    let rough = 0.35 * n(1.9, 1.9, 12.0) + 0.2 * n(0.7, 0.7, 13.0);
    let yard = HALT.off(p.x, p.y).min(PARK.off(p.x, p.y)).min(SITE.off(p.x, p.y) + 0.8);
    // from the road to the halt
    let lane = if (p.y - 266.0).abs() < 5.0 && p.x > -224.0 && p.x < -204.0 || (p.y - 160.0).abs() < 4.0 && p.x > -215.0 && p.x < -196.0 { 0.0 } else { 9.0f32 };
    if d + rough * 0.5 < 3.5 || lane < 1.0 {
        // two tracks are bare, snow lies in the middle and along the edge
        let track = smooth(0.95, 0.35, (d - 1.55).abs() + 0.5 * n(6.0, 6.0, 14.0));
        let left = smooth(0.25, 0.75, 0.55 + 0.8 * n(4.6, 4.6, 15.0) + 0.5 * n(1.3, 1.3, 16.0) - 0.9 * track) * if roofed(p) { 0.25 } else { 1.0 };
        let col = blend([90.0, 91.0, 95.0], [204.0, 206.0, 210.0], left);
        return Some(Own { kind: ASPHALT, share: 1.0 - left, col, much: 1.0, short: true });
    }
    if yard < 1.2 + rough * 2.0 {
        // ploughed where the buses go, else trodden snow with grit on it
        let go = WHEELS.iter().map(|l| wheels(l, p)).fold(f32::MAX, f32::min) + 1.3 * n(2.9, 2.9, 24.0) + 0.6 * rough;
        let worn = smooth(-0.35, 0.45, n(9.0, 9.0, 17.0) + 0.5 * n(2.6, 2.6, 18.0));
        let worn = if SITE.off(p.x, p.y) < 3.0 { worn } else { (smooth(4.6, 2.2, go) * (0.80 + 0.35 * n(1.7, 1.7, 25.0))).max(0.55 * worn * smooth(8.0, 4.0, go)).clamp(0.0, 1.0) };
        let col = blend([212.0, 212.0, 212.0], if SITE.off(p.x, p.y) < 3.0 { [150.0, 136.0, 118.0] } else { [128.0, 129.0, 132.0] }, worn * 0.85);
        return Some(Own { kind: if worn > 0.62 { ASPHALT } else { GRAVEL }, share: 0.35 + 0.6 * worn, col, much: 1.0, short: true });
    }
    let soft = 0.965 + 0.030 * n(23.0, 13.0, 19.0) + 0.018 * n(4.0, 2.6, 20.0);
    let mut col = white.map(|c| c * soft);
    // what the plough threw aside is grey
    let dirty = smooth(8.0, 4.0, d + 2.0 * rough) * (0.55 + 0.5 * n(3.0, 3.0, 21.0));
    col = blend(col, [168.0, 163.0, 156.0], 0.55 * dirty);
    let g = piste(p);
    if g > 0.35 + 0.3 * rough {
        return Some(Own { kind: GRASS, share: smooth(0.3, 0.8, g), col, much: 1.0, short: true });
    }
    let crust = smooth(0.05, 0.5, n(14.0, 9.0, 22.0) + 0.4 * n(3.1, 3.1, 23.0)).max(dirty);
    Some(Own { kind: GRAVEL, share: 0.05 + 0.8 * crust, col, much: 1.0, short: false })
}

fn kind(_: [f32; 3], _: f32, _: Vec2) -> (u8, f32) {
    (CLIFF, 1.0)
}

fn spec(d: &Data) -> Spec {
    let level = |x: f32, z: f32, yaw: f32, a: f32, b: f32, rim: f32| Flat { x, z, yaw, a, b, y: f32::NAN, rim, worn: 0.0 };
    let mut flats = vec![HALT, SITE, PARK, level(PAD.0, PAD.1, 0.0, 5.0, 5.0, 4.0)];
    flats.extend(HOMES.map(|(x, z, yaw, a, b, _)| level(x, z, yaw, a + 1.8, b + 2.6, 8.0)));
    flats.push(level(CHURCH.0, CHURCH.1, CHURCH.2, 7.0, 13.0, 9.0));
    flats.extend(BARNS.map(|(x, z, yaw)| level(x, z, yaw, 5.0, 9.0, 8.0)));
    for i in [0, 3] {
        let (x, z, _) = LIFT[i];
        flats.push(level(x, z, lift_yaw(), 11.0, 8.0, 9.0));
    }
    for i in [1, 2] {
        flats.push(level(LIFT[i].0, LIFT[i].1, 0.0, 2.5, 2.5, 5.0));
    }
    flats.extend(BRIDGE.map(|(x, z)| level(x, z, 0.0, 3.0, 3.0, 5.0)));
    flats.push(level(MAST.0, MAST.1, 0.0, 3.0, 3.0, 5.0));
    flats.push(level(-209.5, 128.0, 0.0, 6.0, 4.5, 5.0));
    let ways = vec![Way { line: ROAD.iter().map(|p| vec2(p.0, p.1)).collect(), w: 4.4, kind: ASPHALT, col: [90.0, 91.0, 95.0] }];
    // aisles for the cable car, the slopes, the bridge
    let mut clear = vec![[PAD.0, PAD.1, 12.0], [345.0, JUMP.1 - 21.0, 14.0], [BRIDGE[0].0, BRIDGE[0].1, 9.0], [BRIDGE[1].0, BRIDGE[1].1, 11.0], [-36.0, 420.0, 30.0], [-84.0, 417.0, 9.0], [-98.0, 423.0, 9.0], [-112.0, 429.0, 9.0]];
    for l in LIFT.windows(2) {
        clear.extend((0..=20).map(|i| { let t = i as f32 / 20.0; [mix(l[0].0, l[1].0, t), mix(l[0].1, l[1].1, t), 11.0] }));
    }
    clear.extend((0..20).map(|i| [220.0 + 14.0 * i as f32, JUMP.1, 15.0]));
    clear.extend((0..20).map(|i| [226.0 + 14.0 * i as f32, -308.0, 20.0]));
    clear.extend((0..10).map(|i| [250.0 + 12.0 * i as f32, PIPE.0, 20.0]));
    Spec {
        name: NAME,
        style: &SNOWS,
        sheet: 1,
        flats,
        ways,
        crags: 0.9,
        crag_at: |p| if arch(p).0 < 60.0 || arch(p).0 > 78.0 { 1.0 } else { 0.0 },
        treads: 0.0,
        // the ice somebody sweeps
        pools: vec![[RINK.0, RINK.1, 12.5, 22.0, 0.35]],
        rubble: vec![],
        clear,
        stones: (0.0, [0.5; 3]),
        kind,
        own,
        dig,
        cap,
        firs: 0.95,
        grass: false,
        sharp: (v3(-262.0, -46.0, 190.0), v3(20.0, 62.0, 440.0)),
        around: [[0.42, 0.47, 0.49], [0.93, 0.95, 0.99], [0.50, 0.51, 0.54]],
        bare: 1200.0,
        lakes: d.j["lakes"].as_array().map_or(Vec::new(), |a| a.chunks(5).filter_map(|c| <[f32; 5]>::try_from(floats(&serde_json::Value::Array(c.to_vec()))).ok()).collect()),
    }
}

const RINK: (f32, f32) = (-62.0, 208.0);

fn lift_yaw() -> f32 {
    (-(LIFT[3].1 - LIFT[0].1)).atan2(LIFT[3].0 - LIFT[0].0)
}

/// Middle between the ropes at each station and pylon.
fn lift(g: &dyn Fn(f32, f32) -> f32) -> [Vec3; 4] {
    LIFT.map(|(x, z, h)| v3(x, g(x, z) + h, z))
}

pub(super) fn plan() -> Plan {
    super::scape::plan(make(), Vec::new(), (vec2(PAD.0, PAD.1), HEADING))
}

/// Corners and triangles of all of it, a little more than there are.
const ROOM: (usize, usize) = (3_000_000, 1_800_000);

pub(super) fn make() -> (Vec<f32>, Scene) {
    let mut d = data(NAME);
    let mut s = spec(&d);
    let g = ground(&mut d, &mut s);
    let up = |x: f32, z: f32| g.at(x, z);
    let jobs: Vec<usize> = (0..12).collect();
    let mut kit = Kit::new().gather(ROOM, &jobs, |job| {
        let mut k = Kit::new();
        match job {
            0 => barrage(&mut k, &up),
            1..=4 => homes(&mut k, &up, job - 1),
            5 => hall(&mut k, &up),
            6 => site(&mut k, &up),
            7 => slopes(&mut k, &up),
            8 => cable(&mut k, &up),
            9 => covered(&mut k, &up),
            10 => small(&mut k, &up),
            _ => {
                boulders(&mut k, &g, &s, 40, (70.0, 330.0, 110.0), (0.6, 2.4), [0.50, 0.58, 0.70], 1);
                boulders(&mut k, &g, &s, 46, (120.0, -120.0, 190.0), (0.5, 2.2), [0.50, 0.58, 0.70], 2);
                boulders(&mut k, &g, &s, 40, (-200.0, 0.0, 180.0), (0.4, 1.8), [0.50, 0.58, 0.70], 3);
            }
        }
        k
    });
    kit.sheet = 1;
    woods(&mut kit, ROOM, &g, &d, &s);
    kit.end();
    let full = boxes(&kit);
    let (fine, mut scene) = scene(kit, g, &s);
    scene.grass = Some(Box::new(move |k, g, lo, side| stalks(k, g, lo, side, &full)));
    (fine, scene)
}

/// Dry grass that looks out of the snow, more of it here than there.
fn stalks(k: &mut Kit, g: &Ground, lo: Vec2, side: f32, full: &Boxes) {
    const E: f32 = 0.8;
    let n = (side / E).round() as i32;
    let e = side / n as f32;
    let (i0, j0) = ((lo.x / e).round() as i32, (lo.y / e).round() as i32);
    for j in j0..j0 + n {
        for i in i0..i0 + n {
            let s = j.wrapping_mul(4099) + i;
            let d = |c: i32| dice(s, c);
            let q = vec2((i as f32 + d(41)) * e, (j as f32 + d(42)) * e);
            if q.x.abs().max(q.y.abs()) > HALF - 1.0 {
                continue;
            }
            let patch = 0.5 + 0.55 * noise2(q.x / 5.3, q.y / 5.3, 91.0) + 0.4 * noise2(q.x / 19.0, q.y / 19.0, 92.0);
            if d(43) > 0.50 * smooth(0.55, 1.0, patch) + 0.012 || own(q).is_some_and(|o| o.short) {
                continue;
            }
            let p = v3(q.x, g.at(q.x, q.y), q.y);
            if p.y < 0.25 || g.slope(q.x, q.y).y < 0.62 || !free(full, p, 0.15, 0.5) {
                continue;
            }
            let z = 0.6 + 0.9 * d(45);
            let t = 0.75 + 0.35 * d(46);
            tussock(k, p - Vec3::Y * 0.04, (0.20 * z, 0.42 * z), 7, s, Vec3::Y, [1.05 * t, 0.72 * t, 0.95 * t].map(|c| c.min(1.0)));
        }
    }
}

fn barrage(k: &mut Kit, up: &dyn Fn(f32, f32) -> f32) {
    k.thing("dam", Kind::Stands, &["dam"]);
    k.place(v3(ARCH.0, 0.0, ARCH.1), 0.0);
    k.foot = -50.0;
    w::dam(k, -50.0);
    // straight wall to the west
    let a = v3(ARCH.0, 0.0, ARCH.1) + w::arc(w::RADIUS, w::ENDS.0, 0.0);
    let b = v3(WING.0, 0.0, WING.1);
    let l = a.distance(b);
    k.thing("dam wing", Kind::Stands, &["dam"]);
    k.at = Affine3A::from_rotation_translation(Quat::from_rotation_y((-(b.z - a.z)).atan2(b.x - a.x)), a);
    k.foot = -12.0;
    let from = k.v.len();
    use crate::look::kit::Mat as M;
    k.paint(M::Concrete, [0.48, 0.475, 0.46]);
    k.block(v3(-1.2, -16.0, -2.3), v3(l, w::CREST - 0.31, 2.3), 0.0);
    k.block(v3(0.35, w::CREST - 0.32, -2.9), v3(l + 0.4, w::CREST - 0.02, 2.9), 0.0);
    for z in [-2.87f32, 2.52] {
        k.block(v3(1.3, w::CREST - 0.03, z), v3(l + 0.4, w::CREST + 0.98, z + 0.35), 0.02);
        w::pillow(k, (1.35, l + 0.35), (z + 0.01, z + 0.34), w::CREST + 0.98, 0.16, 5);
    }
    k.weather(from, M::Concrete, -4.0, w::CREST);
    w::pillow(k, (1.3, l + 0.3), (-2.48, 2.48), w::CREST - 0.02, 0.15, 6);
    // the tower in the lake
    let a = 0.33;
    let t = v3(ARCH.0, 0.0, ARCH.1) + w::arc(w::RADIUS + 10.0, a, 0.0);
    k.thing("dam intake", Kind::Stands, &["dam"]);
    k.place(t, 0.0);
    w::intake(k);
    k.place(v3(ARCH.0, 0.0, ARCH.1), -a);
    k.paint(M::Concrete, [0.47, 0.465, 0.45]);
    k.block(v3(-0.75, 11.22, -(w::RADIUS + 7.2)), v3(0.75, 11.42, -(w::RADIUS + 2.7)), 0.02);
    k.rail(&[v3(-0.7, 11.42, -(w::RADIUS + 7.0)), v3(-0.7, 11.42, -(w::RADIUS + 2.75))]);
    k.rail(&[v3(0.7, 11.42, -(w::RADIUS + 7.0)), v3(0.7, 11.42, -(w::RADIUS + 2.75))]);
    let _ = up;
}

/// Lowest ground under a house, seen from its floor.
fn under(up: &dyn Fn(f32, f32) -> f32, (x, z, yaw): (f32, f32, f32), (a, b): (f32, f32)) -> f32 {
    let f = Flat { x, z, yaw, a, b, y: 0.0, rim: 0.0, worn: 0.0 };
    let y = up(x, z);
    [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().map(|e| { let p = f.at(e.0 * a, e.1 * b); up(p.x, p.y) - y }).fold(0.0, f32::min) - 0.7
}

fn homes(k: &mut Kit, up: &dyn Fn(f32, f32) -> f32, part: usize) {
    for (i, (x, z, yaw, a, b, kind)) in HOMES.into_iter().enumerate().filter(|h| h.0 % 4 == part) {
        k.thing(format!("house {i}"), Kind::Stands, &[]);
        k.place(v3(x, up(x, z), z), yaw);
        w::chalet(k, a, b, kind, i as i32 + 1, under(up, (x, z, yaw), (a + 0.3, b + 0.3)));
    }
    if part == 0 {
        let (x, z, yaw) = CHURCH;
        k.thing("house church", Kind::Stands, &[]);
        k.place(v3(x, up(x, z), z), yaw);
        w::church(k, under(up, CHURCH, (5.0, 13.0)));
    }
    for (i, (x, z, yaw)) in BARNS.into_iter().enumerate().filter(|b| b.0 == part) {
        k.thing(format!("house barn {i}"), Kind::Stands, &[]);
        k.place(v3(x, up(x, z), z), yaw);
        w::barn(k, 3.7, 5.6, 5.2, [[0.42, 0.32, 0.23], [0.37, 0.30, 0.24], [0.47, 0.37, 0.27]][i], 80 + i as i32, under(up, (x, z, yaw), (4.0, 6.0)));
    }
}

const PAINT: [[f32; 3]; 7] = [[0.55, 0.09, 0.07], [0.12, 0.22, 0.40], [0.62, 0.63, 0.64], [0.10, 0.11, 0.12], [0.78, 0.78, 0.76], [0.16, 0.27, 0.20], [0.35, 0.36, 0.38]];

fn hall(k: &mut Kit, up: &dyn Fn(f32, f32) -> f32) {
    let (x, y) = (HALT.x, HALT.y);
    k.thing("halt", Kind::Stands, &[]);
    k.place(v3(x, y, 272.0), FRAC_PI_2);
    w::platform(k, 3);
    for (i, (u, z, yaw, col)) in [(4.3f32, 270.0f32, FRAC_PI_2, [0.72, 0.62, 0.12]), (-4.3, 276.0, -FRAC_PI_2, [0.60, 0.11, 0.08]), (15.0, 300.0, 1.75, [0.72, 0.62, 0.12])].into_iter().enumerate() {
        k.thing(format!("bus {i}"), Kind::Stands, &[]);
        k.place(v3(x + u, up(x + u, z) + 0.01, z), yaw);
        w::bus(k, col, 40 + i as i32);
    }
    k.thing("depot", Kind::Stands, &[]);
    k.place(v3(x - 3.0, y, 231.5), 0.0);
    w::depot(k, 13.0, 8.4, 6.4, -1.0, [0.40, 0.46, 0.49], 50);
    // heaps of the plough along the edges of both yards, grit and poles
    let on = |l: &[(f32, f32)]| -> Vec<Vec3> { l.iter().map(|p| v3(p.0, up(p.0, p.1), p.1)).collect() };
    let grey = |t: f32| [0.70 * t, 0.715 * t, 0.745 * t];
    let heaps: [(&[(f32, f32)], f32, f32, f32); 11] = [
        (&[(-265.5, 249.0), (-266.0, 262.0), (-265.0, 274.0)], 2.3, 1.7, 1.0), (&[(-266.0, 277.5), (-265.0, 288.0), (-266.0, 299.0)], 2.7, 2.2, 0.96),
        (&[(-259.0, 308.5), (-250.0, 309.5), (-241.0, 308.0)], 2.2, 1.5, 0.98), (&[(-237.5, 309.0), (-232.0, 308.5)], 1.7, 1.0, 0.9),
        (&[(-219.0, 274.0), (-218.6, 283.0), (-219.2, 291.0)], 1.4, 0.95, 0.88), (&[(-219.0, 294.5), (-218.8, 305.0)], 1.7, 1.25, 0.94),
        (&[(-254.5, 251.0), (-255.0, 262.0), (-254.0, 270.0)], 0.9, 0.45, 0.84), (&[(-233.0, 281.0), (-233.6, 290.0)], 0.8, 0.40, 0.80),
        (&[(-236.0, 178.4), (-228.0, 179.0), (-219.0, 178.2)], 1.4, 1.0, 0.95), (&[(-237.8, 153.0), (-238.2, 163.0), (-237.8, 174.0)], 1.1, 0.8, 0.98),
        (&[(-232.0, 147.6), (-222.0, 147.4)], 1.1, 0.75, 0.92),
    ];
    for (i, (l, w_, h, t)) in heaps.into_iter().enumerate() {
        k.thing(format!("heap {i}"), Kind::Stands, &[]);
        k.place(Vec3::ZERO, 0.0);
        k.foot = -999.0;
        w::heap(k, &on(l), w_, h, 0.5, grey(t), 720 + i as i32);
    }
    k.thing("ruts", Kind::Stands, &["bus", "car", "grit"]);
    k.place(Vec3::ZERO, 0.0);
    k.foot = -999.0;
    for (i, l) in WHEELS.iter().enumerate() {
        w::ruts(k, &on(l), 0.012 + 0.004 * i as f32, 30 + i as i32);
    }
    for (i, (px, pz, yaw)) in [(-221.0f32, 243.5f32, 1.4f32), (-232.0, 243.8, 0.2), (-215.0, 178.0, 2.9)].into_iter().enumerate() {
        k.thing(format!("grit {i}"), Kind::Stands, &[]);
        k.place(v3(px, up(px, pz), pz), yaw);
        w::grit_box(k, 60 + i as i32);
    }
    for (i, (px, pz)) in [(-217.2f32, 271.0f32), (-217.2, 292.6), (-217.2, 308.0), (-238.6, 311.2), (-262.0, 311.0), (-268.8, 275.8), (-268.8, 247.0)].into_iter().enumerate() {
        k.thing(format!("pole {i}"), Kind::Stands, &[]);
        k.place(v3(px, up(px, pz), pz), 0.0);
        w::pole(k);
    }
    for (i, (u, w_)) in [(-7.5f32, -11.0f32), (-7.5, -7.6), (-7.5, 3.0), (-7.5, 9.8), (7.0, -9.4), (7.0, -2.0), (7.0, 5.2)].into_iter().enumerate() {
        let p = vec2(PARK.x + u, PARK.z + w_);
        k.thing(format!("car {i}"), Kind::Stands, &[]);
        k.place(v3(p.x, up(p.x, p.y) + 0.01, p.y), if u < 0.0 { 0.03 * (i as f32 - 1.0) } else { PI + 0.02 });
        let kind = [0u8, 1, 0, 2, 1, 0, 2][i];
        parts::car(k, PAINT[i], kind);
        let (a, b, y) = [(-1.15f32, 0.15f32, 1.47f32), (-0.95, 0.35, 1.41), (-2.4, 0.7, 2.03)][kind as usize];
        k.solid = false;
        w::pillow(k, (a, b), (-0.56, 0.56), y, 0.17, 90 + i as i32);
        k.solid = true;
    }
    for (i, (x, z, yaw)) in [(-212.0f32, 212.0f32, PI), (-212.0, 246.0, PI), (-213.0, 290.0, PI), (-207.0, 176.0, PI), (-191.0, 118.0, PI * 0.85), (34.0, -300.0, 0.3), (55.0, -345.0, 1.1), (78.0, -376.0, -1.9), (80.0, -412.0, 1.1), (106.0, -445.0, -1.9)].into_iter().enumerate() {
        k.thing(format!("lamp {i}"), Kind::Stands, &[]);
        k.place(v3(x, up(x, z), z), yaw - FRAC_PI_2);
        w::lamp(k, 6.0);
    }
}

fn site(k: &mut Kit, up: &dyn Fn(f32, f32) -> f32) {
    k.thing("shell", Kind::Stands, &[]);
    k.place(v3(-288.0, SITE.y, 352.0), 0.0);
    w::shell_house(k, 12.6, 7.4, 3, -2.0, 7);
    k.thing("crane", Kind::Stands, &[]);
    k.place(v3(-270.5, up(-270.5, 335.0), 335.0), 2.35);
    w::crane(k, 36.0, 38.0, 24.0, 13.0);
    k.thing("cabins", Kind::Stands, &[]);
    k.place(v3(-297.0, SITE.y, 324.5), 0.05);
    w::cabins(k, 60);
}

fn slopes(k: &mut Kit, up: &dyn Fn(f32, f32) -> f32) {
    let (x, z) = JUMP;
    let y = up(x - 1.0, z);
    k.thing("jump", Kind::Stands, &[]);
    k.place(v3(x, y, z), 0.0);
    k.foot = y - 13.0;
    w::jump(k, &|u, w_| up(x + u, z + w_) - y);
    k.thing("judges", Kind::Stands, &[]);
    let p = (346.0, z - 21.5);
    k.place(v3(p.0, up(p.0, p.1), p.1), 0.0);
    w::judges(k, -4.0);
    for (i, (x, z, yaw)) in [(372.0f32, -190.0f32, -2.2f32), (300.0, -237.5, 1.9), (262.0, -196.0, -1.9)].into_iter().enumerate() {
        k.thing(format!("floodlight {i}"), Kind::Stands, &[]);
        k.place(v3(x, up(x, z), z), yaw);
        crate::look::sport::floodlight(k, 22.0);
    }
    // the park beside it
    for (i, (x, z, l, h, w_)) in [(322.0f32, -316.0f32, 9.0f32, 2.3f32, 6.0f32), (276.0, -314.0, 8.0, 1.9, 5.0), (246.0, -306.0, 7.0, 1.6, 5.0)].into_iter().enumerate() {
        k.thing(format!("kicker {i}"), Kind::Stands, &[]);
        k.at = Affine3A::from_rotation_translation(Quat::from_rotation_y(PI) * Quat::from_rotation_z(-((up(x + 5.0, z) - up(x - 5.0, z)) / 10.0).atan()), v3(x, up(x, z) - 0.08, z));
        k.foot = -999.0;
        w::kicker(k, l, h, w_);
    }
    for (i, (x, z, l, h, col)) in [(300.0f32, -300.0f32, 9.0f32, 0.9f32, [0.16, 0.30, 0.52]), (292.0, -322.0, 7.0, 1.2, [0.62, 0.13, 0.09]), (258.0, -296.0, 8.0, 0.8, [0.70, 0.55, 0.12])].into_iter().enumerate() {
        k.thing(format!("slide {i}"), Kind::Stands, &[]);
        k.at = Affine3A::from_rotation_translation(Quat::from_rotation_y(PI + 0.08) * Quat::from_rotation_z(-((up(x + 5.0, z) - up(x - 5.0, z)) / 10.0).atan()), v3(x, up(x, z), z));
        k.foot = -999.0;
        w::rail(k, l, h, col);
    }
    for (i, (x, z, yaw)) in [(238.0f32, -232.0f32, 2.9f32), (232.0, -100.0, 0.7), (-213.0, 98.0, 2.2)].into_iter().enumerate() {
        k.thing(format!("groomer {i}"), Kind::Stands, &[]);
        // (it leans as the slope does)
        let (s, c) = yaw.sin_cos();
        let t = ((up(x + 2.0 * c, z - 2.0 * s) - up(x - 2.0 * c, z + 2.0 * s)) / 4.0).atan();
        let r = ((up(x + 1.5 * s, z + 1.5 * c) - up(x - 1.5 * s, z - 1.5 * c)) / 3.0).atan();
        k.at = Affine3A::from_rotation_translation(Quat::from_rotation_y(yaw) * Quat::from_rotation_z(t) * Quat::from_rotation_x(-r), v3(x, up(x, z) - 0.03, z));
        k.foot = up(x, z);
        w::groomer(k, 95 + i as i32);
    }
    let line: Vec<Vec2> = (0..=9).map(|i| vec2(222.0 + 12.0 * i as f32, -287.0 + 2.0 * (i as f32 * 0.9).sin())).collect();
    k.thing("fence park", Kind::Stands, &[]);
    crate::look::house::fence(k, &line, up, 3);
}

fn cable(k: &mut Kit, up: &dyn Fn(f32, f32) -> f32) {
    let at = lift(up);
    let yaw = lift_yaw();
    for (i, e) in [(0usize, 0.0f32), (3, PI)] {
        k.thing(format!("lift station {i}"), Kind::Stands, &["lift"]);
        k.place(at[i].with_y(up(at[i].x, at[i].z)), yaw + e);
        w::terminal(k, LIFT[i].2, -4.5, 20 + i as i32);
    }
    for i in [1, 2] {
        k.thing(format!("lift pylon {i}"), Kind::Stands, &["lift"]);
        k.place(at[i].with_y(up(at[i].x, at[i].z)), yaw);
        w::pylon(k, LIFT[i].2);
    }
    let end = |i: usize| if i == 0 { at[0] + (at[3] - at[0]).with_y(0.0).normalize() * -2.9 } else if i == 3 { at[3] + (at[0] - at[3]).with_y(0.0).normalize() * -2.9 } else { at[i] };
    k.thing("lift ropes", Kind::Held, &["lift"]);
    k.place(Vec3::ZERO, 0.0);
    k.foot = -999.0;
    for i in 0..3 {
        w::ropes(k, end(i), end(i + 1));
    }
    let side = (at[3] - at[0]).cross(Vec3::Y).normalize() * w::LANE;
    let mut n = 0;
    for (i, ts) in [(0usize, &[0.42f32][..]), (1, &[0.07, 0.22, 0.37, 0.52, 0.67, 0.82, 0.95][..]), (2, &[0.35, 0.72][..])] {
        for (j, t) in ts.iter().enumerate() {
            for s in [1.0f32, -1.0] {
                // (those that come and those that go do not meet all at once)
                let t = if s > 0.0 { *t } else { (t + 0.065).min(0.90 + 0.02 * j as f32 / 7.0) };
                if i == 0 && s < 0.0 {
                    continue;
                }
                let p = w::sagging(end(i), end(i + 1), t) + side * s;
                k.thing(format!("lift cabin {n}"), Kind::Held, &["lift ropes"]);
                k.place(p, yaw + if s > 0.0 { 0.0 } else { PI });
                k.foot = -999.0;
                w::cabin(k, [[0.60, 0.10, 0.08], [0.76, 0.77, 0.76], [0.14, 0.28, 0.44]][n % 3], 200 + n as i32);
                n += 1;
            }
        }
    }
    let (x, z) = (-212.0, 128.0);
    k.thing("house kiosk", Kind::Stands, &[]);
    k.place(v3(x, up(x, z), z), 1.6);
    w::kiosk(k, [0.50, 0.36, 0.24], 71);
}

fn covered(k: &mut Kit, up: &dyn Fn(f32, f32) -> f32) {
    // a column every few metres
    let line: Vec<Vec2> = resample(&GALLERY.map(|p| vec2(p.0, p.1)), 4.9);
    let path: Vec<Vec3> = line.iter().map(|p| v3(p.x, up(p.x, p.y) + 0.01, p.y)).collect();
    k.thing("gallery", Kind::Stands, &[]);
    k.place(Vec3::ZERO, 0.0);
    k.foot = -999.0;
    w::gallery(k, &path, 12);
    k.thing("bridge", Kind::Stands, &[]);
    let [a, b] = BRIDGE.map(|(x, z)| v3(x, up(x, z) + 0.8, z));
    k.place(Vec3::ZERO, 0.0);
    w::hanging(k, a, b, [a.y - 4.0, b.y - 4.0]);
}

fn small(k: &mut Kit, up: &dyn Fn(f32, f32) -> f32) {
    use crate::look::kit::Mat as M;
    // boards around the rink, open at its ends
    k.thing("rink", Kind::Stands, &[]);
    k.place(v3(RINK.0, 0.0, RINK.1), -0.35);
    k.foot = -999.0;
    let y = -0.05;
    for s in [-1.0f32, 1.0] {
        for i in 0..9 {
            let z = -18.0 + 4.0 * i as f32;
            k.paint(M::Wood, [0.62, 0.62, 0.60]);
            k.block(v3(s * 10.5 - 0.04, y, z + 0.02), v3(s * 10.5 + 0.04, 0.95, z + 3.98), 0.01);
            k.paint(M::Wood, [0.55, 0.12, 0.09]);
            k.block(v3(s * 10.5 - 0.06, 0.95, z + 0.02), v3(s * 10.5 + 0.06, 1.02, z + 3.98), 0.01);
        }
        w::pillow(k, (s * 11.6 - 0.8, s * 11.6 + 0.8), (-18.0, 18.0), y + 0.02, 0.7, 14 + s as i32);
        // goals
        k.paint(M::Metal, [0.62, 0.10, 0.08]);
        k.wear = 0.1;
        let z = s * 16.0;
        k.pipe(&[v3(-0.95, y, z), v3(-0.95, 1.2, z), v3(0.95, 1.2, z), v3(0.95, y, z)], 0.04, 8);
        k.pipe(&[v3(-0.95, 1.2, z), v3(-0.8, y + 0.05, z + s * 1.0), v3(0.8, y + 0.05, z + s * 1.0), v3(0.95, 1.2, z)], 0.025, 6);
    }
    // the mast
    k.thing("mast", Kind::Stands, &[]);
    k.place(v3(MAST.0, up(MAST.0, MAST.1), MAST.1), 0.4);
    k.paint(M::Concrete, [0.47, 0.465, 0.45]);
    k.block(v3(-1.6, -1.6, -1.6), v3(1.6, 0.4, 1.6), 0.04);
    k.paint(M::Metal, [0.55, 0.12, 0.09]);
    k.wear = 0.3;
    w::lattice(k, 1.7, 0.35, 18.0, 0.13);
    k.paint(M::Metal, [0.72, 0.72, 0.70]);
    w::lattice(k, 1.7, 18.0, 34.0, 0.13);
    k.paint(M::Metal, [0.55, 0.12, 0.09]);
    k.cone(v3(0.0, 33.9, 0.0), v3(0.0, 43.0, 0.0), 0.12, 0.05, 8, true);
    k.deck(v3(-1.5, 34.1, -1.5), v3(1.5, 34.1, 1.5));
    k.paint(M::Metal, [0.70, 0.71, 0.70]);
    for (y, a) in [(24.0f32, 0.0f32), (27.0, 2.1), (30.5, 4.0)] {
        k.within(Affine3A::from_rotation_y(a), |k| {
            k.lathe(v3(0.0, y, 0.95), Vec3::Z, &[(0.0, 0.0), (0.75, 0.0), (0.80, 0.08), (0.80, 0.42), (0.0, 0.42)], 18);
            k.bar(v3(0.0, y, 0.7), v3(0.0, y, 1.0), 0.12, 0.12);
        });
    }
    // fences of the meadows
    let f = |l: &[(f32, f32)]| l.iter().map(|p| vec2(p.0, p.1)).collect::<Vec<_>>();
    for (i, l) in [f(&[(-150.0, -30.0), (-170.0, -52.0), (-176.0, -84.0), (-160.0, -112.0)]), f(&[(240.0, -165.0), (270.0, -160.0), (296.0, -150.0)]), f(&[(-300.0, 140.0), (-312.0, 116.0), (-306.0, 90.0)])].into_iter().enumerate() {
        k.thing(format!("fence {i}"), Kind::Stands, &[]);
        crate::look::house::fence(k, &l, up, i as i32 + 5);
    }
}

/// What the courses pass, see route.rs.
#[cfg(test)]
pub fn routes(g: &dyn Fn(f32, f32) -> f32) -> (Vec<super::route::Route>, f32, Option<f32>, &'static str) {
    let up = |x: f32, z: f32, y: f32| v3(x, g(x, z) + y, z);
    // at the dam: how far from its centre, the angle
    let a = |r: f32, a: f32, y: f32| v3(ARCH.0, 0.0, ARCH.1) + w::arc(r, a, y);
    let run = |l: &[&[Vec3]]| std::iter::once(up(PAD.0, PAD.1 - 13.0, 3.6)).chain(l.iter().flat_map(|l| l.iter().copied())).collect::<Vec<_>>();
    let back = |l: &[Vec3]| l.iter().rev().copied().collect::<Vec<_>>();
    // under the roof against avalanches, with the lake to the right
    let mut roof: Vec<Vec3> = [0usize, 2, 4, 5].iter().map(|i| up(GALLERY[*i].0, GALLERY[*i].1, 2.8)).collect();
    roof.insert(0, up(-150.0, 44.0, 3.2));
    roof.push(up(-66.0, -73.0, 3.4));
    let depot = |u: f32| v3(HALT.x - 3.0 + u, HALT.y + 2.5, 227.6);
    let depots = [depot(-17.0) + Vec3::Y * 1.3, depot(-13.0), depot(0.0), depot(13.0), depot(20.0) + Vec3::Y * 0.6];
    let barn = |i: usize, e: f32| { let (x, z, t) = BARNS[i]; v3(x + t.sin() * e, g(x, z) + 2.7, z + t.cos() * e) };
    let far = |p: Vec3| p.with_y((p.y + 1.2).max(g(p.x, p.z) + 4.2));
    let through = |i: usize, e: f32| [far(barn(i, 13.0 * e)), barn(i, 5.6 * e), barn(i, -5.6 * e), far(barn(i, -13.0 * e))];
    // across a station of the cable car, between its posts
    let hall = |i: usize, e: f32| { let t = lift_yaw() + if i == 3 { PI } else { 0.0 }; let (x, z, _) = LIFT[i]; let (s, c) = t.sin_cos(); let p = v3(x + 1.6 * c + e * s, g(x, z) + 2.4, z - 1.6 * s + e * c); if e == 0.0 { p } else { far(p) } };
    let storey = |u: f32, y: f32| v3(-288.0 + u, SITE.y + 0.12 + w::STOREY + y, 355.6);
    let under = [up(140.0, -258.0, 5.0), up(148.0, -284.0, 5.0), up(151.0, -302.0, 5.0), up(152.0, -324.0, 5.0)];
    let j = |u: f32, w_: f32, y: f32| up(JUMP.0 + u, JUMP.1 + w_, y);
    let pipe: Vec<Vec3> = [352.0f32, 328.0, 300.0, 272.0, 250.0].iter().map(|x| up(*x, PIPE.0, 3.0)).collect();
    let over = |m: f32| [a(80.0, m, 5.6), a(68.0, m, 6.0), a(60.0, m, 5.8)];
    let lane = [up(41.0, -292.0, 3.0), up(55.0, -328.0, 3.0), up(68.0, -366.0, 3.0), up(84.0, -406.0, 3.0), up(100.0, -445.0, 3.2)];
    let home = [up(-30.0, 120.0, 4.0), up(-44.0, 190.0, 4.0)];
    let list: Vec<(&str, Vec<Vec3>)> = vec![
        ("WhiteoutMile", run(&[&[up(30.0, 20.0, 4.0), up(110.0, -160.0, 4.0)], &under, &[up(122.0, -352.0, 6.0), up(84.0, -337.0, 6.0), up(41.0, -292.0, 4.0)], &[up(4.0, -236.0, 7.0), up(-30.0, -160.0, 9.0), up(-62.0, -86.0, 8.0)]])),
        ("AvalancheAlley", run(&[&[up(-70.0, 190.0, 4.0), up(-130.0, 150.0, 6.0), up(-190.0, 100.0, 5.0)], &roof, &[up(-34.0, -156.0, 7.0), up(20.0, -120.0, 5.0), up(50.0, -30.0, 4.0), up(20.0, 80.0, 4.0)], &home])),
        ("CrestLine", run(&[&[up(-10.0, 230.0, 4.0), up(-14.0, 300.0, 4.0)], &over(0.0), &[a(46.0, -0.05, 1.0), a(34.0, 0.35, 3.0), a(46.0, 0.75, 14.0), a(66.0, 0.62, 18.0), a(92.0, 0.42, 12.0), up(10.0, 330.0, 5.0), up(-60.0, 330.0, 4.0), up(-90.0, 270.0, 5.0), up(-80.0, 220.0, 5.0)]])),
        ("HighWire", run(&[&[up(-90.0, 190.0, 5.0), up(-150.0, 160.0, 6.0), up(-214.0, 146.0, 5.0), hall(0, 12.0), hall(0, 0.0), hall(0, -12.0), up(-216.0, 84.0, 6.0), up(-170.0, 66.0, 8.0), up(-60.0, 46.0, 7.0), up(100.0, -20.0, 5.0), up(180.0, -36.0, 6.0), up(246.0, -50.0, 6.0), hall(3, -12.0), hall(3, 0.0), hall(3, 12.0), up(220.0, -110.0, 6.0), up(150.0, -80.0, 5.0)]])),
        ("TimberlineTour", run(&[&[up(0.0, 130.0, 4.0), up(110.0, -40.0, 5.0), up(180.0, -70.0, 6.0)], &through(0, -1.0), &[up(300.0, -170.0, 6.0), up(326.0, -206.0, 8.0), up(286.0, -216.0, 9.0), up(236.0, -222.0, 7.0)], &through(1, -1.0), &[up(180.0, -140.0, 6.0), up(110.0, -110.0, 5.0)]])),
        ("FrostbiteRun", run(&[&[up(-80.0, 200.0, 4.0), up(-140.0, 190.0, 7.0), up(-196.0, 200.0, 5.0), depot(26.0) + Vec3::Y * 1.6], &back(&depots)[1..4], &[depot(-22.0) + Vec3::Y * 2.0, up(-270.0, 270.0, 10.0), up(-246.0, 296.0, 17.0), up(-252.0, 330.0, 12.0), storey(26.0, 3.6), storey(12.6, 2.4), storey(-2.0, 2.4), storey(-12.6, 2.5), up(-314.0, 340.0, 9.0), up(-300.0, 300.0, 9.0), up(-250.0, 312.0, 10.0), up(-196.0, 300.0, 6.0), up(-120.0, 280.0, 8.0), up(-70.0, 280.0, 4.0)]])),
        ("ArcadeThread", run(&[&[up(-10.0, 230.0, 4.0), up(-10.0, 300.0, 4.0), a(84.0, -0.17, 5.6), a(66.0, -0.17, 6.0), a(49.0, -0.24, 2.0), a(40.0, -0.52, -4.0), a(46.0, -0.66, -7.0), a(55.0, -0.44, -7.2), a(57.0, -0.18, -7.0), a(57.4, 0.0, -7.0), a(57.0, 0.18, -7.0), a(50.0, 0.32, -5.0), a(40.0, 0.12, 0.0), a(52.0, 0.02, 5.4), a(66.0, 0.0, 6.0), a(84.0, 0.0, 5.6)]])),
        ("SpillwaySplit", run(&[&[up(-10.0, 230.0, 4.0), up(-12.0, 300.0, 4.0)], &over(-0.17), &[a(48.0, -0.05, 4.0), a(52.0, 0.12, 5.0), a(60.0, 0.17, 6.0), a(68.0, 0.17, 6.0), a(84.0, 0.17, 5.6), a(98.0, 0.0, 5.0)]])),
        ("IcefallClimb", run(&[&[up(-10.0, 230.0, 4.0), up(-14.0, 300.0, 4.0)], &over(0.0), &[a(46.0, -0.2, -4.0), a(38.0, 0.1, -10.0), a(48.0, 0.32, -4.0), a(50.0, 0.0, 6.0), a(46.0, -0.3, 14.0), a(66.0, -0.2, 17.0), a(88.0, 0.0, 10.0)]])),
        ("TableTop", run(&[&[up(60.0, 60.0, 5.0), up(130.0, -80.0, 6.0), up(216.0, -170.0, 7.0), up(240.0, -214.0, 4.0), up(310.0, -216.0, 4.0), up(352.0, -196.0, 7.0), j(48.0, 20.0, 6.0), j(48.0, 0.0, 5.0), j(48.0, -20.0, 6.0), j(14.0, -24.0, 8.0), j(-12.0, 0.0, 6.0), up(320.0, -215.0, 5.4)]])),
        ("PipeDream", run(&[&[up(60.0, 60.0, 5.0), up(130.0, -80.0, 6.0), up(216.0, -170.0, 7.0), up(270.0, -214.0, 5.0), up(330.0, -222.0, 5.0), up(368.0, -250.0, 5.0)], &pipe, &[up(226.0, -262.0, 4.0)]])),
        ("KickerLine", run(&[&[up(60.0, 60.0, 5.0), up(130.0, -80.0, 6.0), up(204.0, -180.0, 7.0), up(216.0, -240.0, 5.0), up(230.0, -292.0, 5.0), up(262.0, -304.0, 5.0), up(292.0, -310.0, 5.0), up(326.0, -306.0, 6.0), up(346.0, -286.0, 6.0), up(328.0, -268.0, 2.4), up(300.0, -268.0, 2.2), up(262.0, -268.0, 2.2)]])),
        ("SteeplePass", run(&[&[up(-10.0, 100.0, 4.0), up(20.0, -40.0, 5.0), up(0.0, -160.0, 5.0), up(6.0, -238.0, 8.0)], &lane[..4], &[up(112.0, -474.0, 8.0), up(92.0, -491.0, 11.0), up(62.0, -492.0, 13.0)]])),
        ("HayloftHop", run(&[&[up(0.0, 130.0, 4.0), up(110.0, -40.0, 5.0), up(190.0, -80.0, 6.0)], &through(0, -1.0), &[up(280.0, -186.0, 6.0), up(244.0, -224.0, 5.0)], &through(1, -1.0)])),
        ("CraneSwing", run(&[&[up(-90.0, 240.0, 6.0), up(-160.0, 270.0, 7.0), up(-214.0, 300.0, 10.0), up(-240.0, 318.0, 18.0), storey(26.0, 3.6), storey(12.6, 2.4), storey(-2.0, 2.4), storey(-12.6, 2.5), up(-312.0, 334.0, 9.0), up(-286.0, 312.0, 12.0), up(-254.0, 334.0, 13.0), up(-262.0, 366.0, 13.0), up(-290.0, 366.0, 18.0)]])),
        ("DepotDoors", run(&[&[up(-90.0, 220.0, 6.0), up(-150.0, 230.0, 7.0), up(-200.0, 236.0, 4.0)], &back(&depots)[1..], &[up(-276.0, 256.0, 7.0), up(-262.0, 296.0, 5.0), up(-232.0, 300.0, 4.0), up(-226.0, 270.0, 4.0), up(-228.0, 246.0, 4.0)]])),
        ("RopewayRide", run(&[&[up(-90.0, 190.0, 5.0), up(-150.0, 160.0, 6.0), up(-214.0, 146.0, 5.0), hall(0, 12.0), hall(0, 0.0), hall(0, -12.0), up(-216.0, 84.0, 6.0), up(-160.0, 72.0, 8.0), up(-90.0, 62.0, 9.0), up(-10.0, 34.0, 8.0), up(70.0, -2.0, 7.0), up(150.0, -30.0, 6.0)]])),
        ("GorgeSpan", run(&[&[up(0.0, 110.0, 4.0), up(60.0, -40.0, 4.0), up(110.0, -170.0, 4.0), up(134.0, -230.0, 5.0)], &under, &[up(168.0, -346.0, 7.0), up(186.0, -322.0, 7.0), up(176.0, -300.0, 14.0), up(150.0, -276.0, 13.0)]])),
        ("RinkRush", run(&[&[up(-44.0, 236.0, 3.0), up(-55.0, 226.0, 2.4), up(-62.0, 208.0, 2.2), up(-69.0, 188.0, 2.4), up(-90.0, 160.0, 3.4), up(-104.0, 190.0, 3.4), up(-90.0, 230.0, 3.4), up(-66.0, 252.0, 3.0), up(-44.0, 246.0, 3.4), up(-36.0, 210.0, 3.4)]])),
        ("ChaletSlalom", run(&[&[up(-10.0, 60.0, 4.0), up(10.0, -130.0, 5.0), up(8.0, -250.0, 5.0), up(41.0, -292.0, 3.2), up(60.0, -336.0, 3.2), up(82.0, -368.0, 5.0), up(110.0, -396.0, 6.0), up(98.0, -430.0, 5.0), up(74.0, -420.0, 5.0)]])),
        ("ColdStart", run(&[&[up(-20.0, 190.0, 4.0), up(10.0, 120.0, 4.0), up(0.0, 50.0, 4.0), up(-50.0, 40.0, 4.0), up(-80.0, 90.0, 4.0), up(-66.0, 150.0, 4.0), up(-30.0, 170.0, 4.0)]])),
        ("MastCircle", run(&[&[up(-90.0, 180.0, 5.0), up(-150.0, 150.0, 7.0), up(-200.0, 110.0, 6.0), up(-240.0, 70.0, 8.0), up(-290.0, 62.0, 8.0), up(-336.0, 50.0, 10.0), up(-328.0, 24.0, 13.0), up(-302.0, 30.0, 15.0), up(-306.0, 58.0, 18.0), up(-270.0, 60.0, 14.0)]])),
    ];
    (list, 14.0, None, "src/places/frost_courses.in")
}

#[test]
#[ignore]
fn bake_frost() {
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
    let ground = make().1.ground;
    let g = |x: f32, z: f32| ground.at(x, z);
    let c = v3(ARCH.0, 0.0, ARCH.1);
    let depot = |x: f32| v3(HALT.x - 3.0 + x, HALT.y + 2.4, 231.5 - 4.0);
    let open = vec![
        // over the lake through the dam, along its arcade, the gallery, the depot
        (c + crate::look::winter::arc(crate::look::winter::RADIUS + 9.0, 0.0, 6.0), c + crate::look::winter::arc(crate::look::winter::RADIUS - 12.0, 0.0, 6.0)),
        (c + crate::look::winter::arc(crate::look::winter::RADIUS - 1.6, -0.03, -7.2), c + crate::look::winter::arc(crate::look::winter::RADIUS - 1.6, 0.06, -7.2)),
        (v3(-105.0, g(-105.0, -13.0) + 2.4, -13.0), v3(-95.0, g(-95.0, -27.5) + 2.4, -27.5)),
        (depot(-18.0), depot(18.0)),
    ];
    // the dam, and under the hill
    (open, vec![c + crate::look::winter::arc(crate::look::winter::RADIUS, 0.0, -2.0), v3(300.0, 20.0, 60.0)])
}
