//! A lost temple below the cliffs of a dry valley: real ground out of open
//! survey data (tools/look_fetch_us.py, tools/look_land.py, docs/LOOK.md).
//! Temple, village, pyramids and oasis are made up and stand for no real place.
use super::scape::*;
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use crate::look::desert as d;
use crate::look::harbor::palm;
use crate::look::kit::{v3, Kind, Kit};
use crate::look::parts::{dice, herb, stone, thorn as thorn_bush, tree, tussock};
use crate::look::{Ground, Scene, CLIFF, GRAVEL, SANDS};
use std::f32::consts::PI;

const NAME: &str = "WadiTemple";
pub const COURSES: &[Course] = &include!("wadi_courses.in");

const PAD: (f32, f32) = (5.0, 196.0);
const HEADING: Vec2 = vec2(-0.90, -0.44);
/// The temple: its gate looks to +x; the court and the terrace behind it.
const GATE: (f32, f32, f32) = (-79.0, 6.0, 150.0);
const LOW: Flat = Flat { x: -115.0, z: 150.0, yaw: 0.0, a: 42.5, b: 34.0, y: GATE.1, rim: 17.0, worn: 0.0 };
const HIGH: Flat = Flat { x: -195.3, z: 150.0, yaw: 0.0, a: 38.7, b: 34.0, y: GATE.1 + d::UP, rim: 14.0, worn: 0.0 };
/// The village: middle and turn; its market street runs along its x.
const TOWN: Flat = Flat { x: 80.0, z: -140.0, yaw: 0.10, a: 60.0, b: 30.0, y: f32::NAN, rim: 0.0, worn: 0.0 };
const FORT: f32 = 72.0;
/// The pool: middle, half sizes, height of the water.
const POOL: [f32; 5] = [-30.0, -62.0, 23.0, 13.0, 7.6];
/// Pyramids: x, z, half width, height, what is left of it, a way through.
const PYRAMIDS: [(f32, f32, f32, f32, f32, bool); 3] = [(45.0, 352.0, 17.0, 27.0, 24.6, true), (100.0, 394.0, 11.5, 18.5, 17.0, false), (6.0, 402.0, 8.5, 13.5, 6.3, false)];
const WRECK: (f32, f32, f32) = (-75.0, 300.0, 0.6);
/// Tents: x, z, turn.
const TENTS: [(f32, f32, f32); 3] = [(-30.0, 184.0, 0.5), (-17.0, 212.0, 0.2), (-32.0, 206.0, 1.2)];
const BALLOON: (f32, f32) = (38.0, 252.0);

fn town(u: f32, w: f32) -> Vec2 {
    TOWN.at(u, w)
}

/// Below 1 in the pool, 1 at its shore.
fn pool(p: Vec2) -> f32 {
    let q = (p - vec2(POOL[0], POOL[1])) / vec2(POOL[2], POOL[3]);
    if q.abs().max_element() > 4.0 {
        return 9.0;
    }
    q.length() + 0.14 * noise2(p.x / 7.0, p.y / 7.0, 15.0) + 0.05 * noise2(p.x / 2.0, p.y / 2.0, 16.0)
}

/// Sand the wind left around the wreck.
fn drift(p: Vec2) -> f32 {
    let (s, c) = WRECK.2.sin_cos();
    let q = p - vec2(WRECK.0, WRECK.1);
    d::drift(q.x * c - q.y * s, q.x * s + q.y * c)
}

fn dig(p: Vec2) -> f32 {
    below(p) - drift(p)
}

fn below(p: Vec2) -> f32 {
    1.9 * smooth(1.16, 0.45, pool(p))
}

/// The ground before the wall of the terrace is no higher than the court.
fn cap(p: Vec2) -> f32 {
    if p.x > -156.6 && p.x < -73.0 && (p.y - LOW.z).abs() < 33.5 { GATE.1 } else { f32::MAX }
}

/// Wind lays sand into hollows and lees; elsewhere it leaves the stones.
fn kind(_: [f32; 3], steep: f32, p: Vec2) -> (u8, f32) {
    // (banks out on the plain are earth)
    if steep > 1.28 && p.x < -140.0 {
        return (CLIFF, 1.0);
    }
    let v = 0.5 + 0.42 * noise2(p.x / 31.0, p.y / 19.0, 21.0) + 0.22 * noise2(p.x / 8.0, p.y / 5.0, 22.0);
    let near = LOW.off(p.x, p.y).min(HIGH.off(p.x, p.y));
    // (never none at all: blocks of nothing but earth look different)
    (GRAVEL, smooth(0.42, 0.75, v + 0.35 * smooth(14.0, 2.0, near)).max(0.05))
}

/// Thorn bush of a cell of the ground, if there is one: middle, half width.
fn spot(i: i32, j: i32) -> Option<(Vec2, f32)> {
    let s = j.wrapping_mul(7919) + i;
    let o = vec2(i as f32 + dice(s, 61), j as f32 + dice(s, 62)) * SPOT;
    (dice(s, 64) < 0.20 + 0.60 * noise2(o.x / 40.0, o.y / 26.0, 30.0)).then(|| (o, 0.32 + 0.70 * dice(s, 63).powi(2)))
}
const SPOT: f32 = 3.9;

/// 1 in the middle of a thorn bush, 0 beside it.
fn thorn(p: Vec2) -> f32 {
    let c = (p / SPOT).floor();
    (-1..=1).flat_map(|z| (-1..=1).map(move |x| (x, z))).filter_map(|(x, z)| spot(c.x as i32 + x, c.y as i32 + z)).map(|(o, r)| 1.0 - o.distance(p) / r).fold(0.0, f32::max)
}

/// Damp earth around the pool, and what else colours the ground.
fn own(p: Vec2) -> Option<Own> {
    let q = pool(p);
    let far = q + 0.16 * noise2(p.x / 3.5, p.y / 3.5, 17.0);
    if far > 1.75 {
        let sand = smooth(0.0, 0.22, drift(p) + 0.05 * noise2(p.x / 0.8, p.y / 0.8, 21.0));
        if sand > 0.02 {
            return Some(Own { kind: GRAVEL, share: 0.0, col: [204.0, 184.0, 150.0], much: 0.75 * sand, short: true });
        }
        // stones dark from the sun, pale dust where rain ran together, thorn bushes
        let n = |a: f32, b: f32, k: f32| noise2(p.x / a, p.y / b, k);
        let v = n(37.0, 29.0, 25.0) + 0.5 * n(9.0, 9.0, 26.0) + 0.35 * n(2.3, 2.3, 27.0);
        let run = smooth(0.10, 0.0, (n(43.0, 21.0, 28.0) + 0.25 * n(7.0, 7.0, 29.0)).abs());
        let dark = smooth(0.0, 0.9, v) * (1.0 - run);
        let bush = thorn(p);
        let col = [0, 1, 2].map(|k| mix(mix(mix([188.0, 170.0, 140.0][k], [134.0, 112.0, 88.0][k], dark), [206.0, 194.0, 170.0][k], 0.8 * run), [92.0, 90.0, 62.0][k], bush));
        return Some(Own { kind: GRAVEL, share: 0.0, col, much: 0.16 + 0.26 * dark + 0.16 * run + 0.42 * bush.min(0.8), short: false });
    }
    let t = smooth(1.75, 1.15, far);
    let v = 1.0 + 0.10 * noise2(p.x / 1.4, p.y / 1.4, 18.0);
    let col = [0, 1, 2].map(|n| mix([150.0, 134.0, 102.0][n], [98.0, 88.0, 62.0][n], t) * v);
    Some(Own { kind: GRAVEL, share: 0.25, col, much: 0.45 + 0.45 * t, short: true })
}

/// Nobody walks here, and nothing was built.
fn clear(p: Vec2) -> bool {
    LOW.off(p.x, p.y).min(HIGH.off(p.x, p.y)) > 1.0 && TOWN.off(p.x, p.y) > 0.5
}

/// Rock breaks into ledges in the cliffs, not where somebody built.
fn rough(p: Vec2) -> f32 {
    smooth(6.0, 22.0, LOW.off(p.x, p.y).min(HIGH.off(p.x, p.y)))
}

fn spec() -> Spec {
    let level = |x: f32, z: f32, a: f32, rim: f32| Flat { x, z, yaw: 0.0, a, b: a, y: f32::NAN, rim, worn: 0.0 };
    let fort = town(FORT, 0.0);
    let mut flats = vec![
        LOW,
        HIGH,
        Flat { x: POOL[0], z: POOL[1], yaw: 0.0, a: 31.0, b: 21.0, y: POOL[4] + 0.42, rim: 16.0, worn: 0.0 },
        Flat { yaw: TOWN.yaw, rim: 9.0, ..level(fort.x, fort.y, 18.5, 0.0) },
        Flat { yaw: WRECK.2, ..level(WRECK.0, WRECK.1, 15.0, 8.0) },
        level(PAD.0, PAD.1, 5.0, 8.0),
        level(BALLOON.0, BALLOON.1, 5.5, 5.0),
    ];
    flats.extend(TENTS.iter().map(|t| level(t.0, t.1, 3.2, 3.0)));
    flats.extend(PYRAMIDS.iter().map(|p| level(p.0, p.1, p.2 + 3.0, 9.0)));
    let line = |l: &[(f32, f32)]| l.iter().map(|p| vec2(p.0, p.1)).collect::<Vec<_>>();
    let tread = |line: Vec<Vec2>, w: f32| Way { line, w, kind: GRAVEL, col: [186.0, 170.0, 142.0] };
    let (west, east) = (town(-62.0, 0.0), town(50.0, 0.0));
    Spec {
        name: NAME,
        style: &SANDS,
        sheet: 1,
        flats,
        // paths people trod: temple, village, pyramids
        ways: vec![
            tread(line(&[(-72.0, 150.0), (-40.0, 150.0), (-6.0, 150.0), (18.0, 158.0), (34.0, 196.0), (38.0, 270.0), (62.0, 314.0), (72.0, 348.0)]), 3.0),
            tread(line(&[(12.0, 153.0), (-6.0, 110.0), (-14.0, 60.0), (-2.0, 6.0), (6.0, -50.0), (6.0, -100.0), (west.x, west.y)]), 1.7),
            tread(vec![west, town(-30.0, 0.0), town(0.0, 0.0), east], 2.6),
        ],
        crags: 0.9,
        crag_at: rough,
        treads: 0.0,
        pools: vec![],
        rubble: vec![],
        clear: vec![[PAD.0, PAD.1, 9.0]],
        stones: (0.10, [0.66, 0.58, 0.46]),
        kind,
        own,
        dig,
        cap,
        firs: 0.0,
        grass: false,
        sharp: (v3(-235.0, 0.0, -10.0), v3(20.0, 34.0, 215.0)),
        around: [[0.50, 0.42, 0.31], [0.60, 0.52, 0.40], [0.52, 0.42, 0.31]],
        bare: 40.0,
        lakes: vec![[POOL[4], POOL[0] - 26.5, POOL[1] - 15.5, POOL[0] + 26.5, POOL[1] + 15.5]],
    }
}

pub(super) fn plan() -> Plan {
    let water = vec![(v3(POOL[0], POOL[4] - 0.5, POOL[1]), v3(53.0, 1.0, 31.0), Color::new(0.08, 0.20, 0.30, 1.0))];
    super::scape::plan(make(), water, (vec2(PAD.0, PAD.1), HEADING))
}

/// Corners and triangles of all of it, a little more than there are.
const ROOM: (usize, usize) = (3_000_000, 1_800_000);

pub(super) fn make() -> (Vec<f32>, Scene) {
    let mut data = data(NAME);
    let mut s = spec();
    let g = ground(&mut data, &mut s);
    let up = |x: f32, z: f32| g.at(x, z);
    let jobs: Vec<usize> = (0..11).collect();
    let mut kit = Kit::new().gather(ROOM, &jobs, |job| {
        let mut k = Kit::new();
        match job {
            0 => temple(&mut k, 0),
            1 => temple(&mut k, 1),
            2 => temple(&mut k, 2),
            3 => avenue(&mut k, &up),
            4..=6 => graves(&mut k, job - 4, &up),
            7 => village(&mut k, &up, 0),
            8 => village(&mut k, &up, 1),
            9 => market(&mut k, &up),
            _ => camp(&mut k, &up),
        }
        k
    });
    kit.sheet = 1;
    kit.end();
    let loose = [((-250.0, 40.0, 90.0), 46, (0.6, 2.8)), ((-150.0, -180.0, 90.0), 46, (0.6, 3.0)), ((150.0, 20.0, 110.0), 40, (0.5, 1.8)), ((-60.0, 240.0, 120.0), 34, (0.4, 1.3)), ((40.0, 330.0, 130.0), 30, (0.4, 1.2)), ((0.0, -20.0, 60.0), 16, (0.4, 1.0))];
    for (i, (at, n, size)) in loose.into_iter().enumerate() {
        boulders(&mut kit, &g, &s, n, at, size, [0.72, 0.85, 1.0], 20 + i as i32);
    }
    green(&mut kit, &g);
    kit.end();
    let full = boxes(&kit);
    let (fine, mut scene) = scene(kit, g, &s);
    scene.grass = Some(Box::new(move |k, g, lo, side| barren(k, g, lo, side, &full)));
    (fine, scene)
}

fn temple(k: &mut Kit, part: usize) {
    let at = v3(GATE.0, GATE.1, GATE.2);
    match part {
        0 => {
            k.thing("temple gate", Kind::Stands, &["temple"]);
            k.place(at, PI);
            d::pylon(k);
        }
        1 => {
            k.thing("temple court", Kind::Stands, &["temple"]);
            k.place(at, PI);
            d::court(k);
            k.thing("temple ramp", Kind::Stands, &["temple"]);
            k.place(at, PI);
            d::ramp(k);
            k.thing("temple floor", Kind::Stands, &["temple"]);
            k.place(at, PI);
            d::pave(k, [9.4, 55.6, -15.6, 15.6], 0.0, 3, Some([27.8, 31.4, -1.8, 1.8]));
        }
        _ => {
            k.thing("temple hall", Kind::Stands, &["temple"]);
            k.place(at + Vec3::Y * d::UP, PI);
            d::hall(k);
            k.thing("temple floor above", Kind::Stands, &["temple"]);
            k.place(at + Vec3::Y * d::UP, PI);
            d::pave(k, [87.8, 116.2, -18.0, 18.0], 0.0, 4, None);
        }
    }
}

/// What lines the way to the gate, and stones that fell beside the walls.
fn avenue(k: &mut Kit, up: &dyn Fn(f32, f32) -> f32) {
    for (i, z) in [-8.6f32, 8.6].into_iter().enumerate() {
        let (x, z) = (GATE.0 + 7.5, GATE.2 + z);
        k.thing(format!("obelisk {i}"), Kind::Stands, &["obelisk"]);
        k.place(v3(x, up(x, z), z), 0.0);
        d::obelisk(k, 15.0, if i == 0 { 1.0 } else { 0.38 });
    }
    // the rest of one lies in the sand
    k.thing("obelisk piece", Kind::Stands, &["obelisk"]);
    let (x, z) = (GATE.0 + 16.5, GATE.2 + 15.0);
    // (it lies as the ground does)
    let tilt = ((up(x + 4.4, z + 1.6) - up(x - 3.5, z - 1.3)) / 8.4).atan();
    k.at = macroquad::math::Affine3A::from_rotation_translation(Quat::from_rotation_y(-0.35) * Quat::from_rotation_z(-PI * 0.5 + tilt), v3(x - 3.5, up(x - 3.5, z - 1.3) + 0.55, z - 1.3));
    k.foot = up(x, z);
    k.paint(crate::look::kit::Mat::Concrete, [0.76, 0.60, 0.46]);
    d::taper(k, [-0.9, 0.9, -0.9, 0.9], [-0.68, 0.68, -0.68, 0.68], 0.0, 8.4, true);
    k.quad([v3(-0.9, 0.0, -0.9), v3(0.9, 0.0, -0.9), v3(0.9, 0.0, 0.9), v3(-0.9, 0.0, 0.9)]);
    for i in 0..14 {
        let x = GATE.0 + 17.5 + 8.2 * (i / 2) as f32;
        let s = if i % 2 == 0 { 1.0f32 } else { -1.0 };
        let z = GATE.2 + s * 6.2;
        if i == 5 || i == 10 {
            continue;
        }
        k.thing(format!("lion {i}"), Kind::Stands, &[]);
        k.place(v3(x, up(x, z), z), 0.06 * (dice(i, 5) - 0.5) + if s > 0.0 { PI * 0.5 } else { -PI * 0.5 });
        d::lion(k, 50 + i);
    }
    for (i, (x, z, r, n, big)) in [(-83.0, 121.0, 5.5, 26, 1.0), (-70.0, 124.0, 5.0, 12, 0.9), (-128.0, 178.0, 5.5, 18, 0.8), (-180.0, 184.0, 5.0, 14, 0.9), (-100.0, 180.0, 4.0, 9, 0.7)].into_iter().enumerate() {
        k.thing(format!("rubble {i}"), Kind::Stands, &["temple"]);
        k.place(v3(x, 0.0, z), 0.0);
        d::rubble(k, r, n, big, &|u, w| up(x + u, z + w), 60 + i as i32);
    }
}

fn graves(k: &mut Kit, i: usize, up: &dyn Fn(f32, f32) -> f32) {
    let p = PYRAMIDS[i];
    k.thing(format!("pyramid {i}"), Kind::Stands, &["pyramid"]);
    k.place(v3(p.0, up(p.0, p.1), p.1), 0.0);
    d::pyramid(k, p.2, p.3, p.4, p.5, 5 + i as i32);
    k.thing(format!("pyramid stones {i}"), Kind::Stands, &["pyramid"]);
    let (x, z) = (p.0 - p.2 * 0.3, p.1 + p.2 + 2.6);
    k.place(v3(x, 0.0, z), 0.0);
    d::rubble(k, 3.6, [12, 9, 20][i], 0.95, &|u, w| up(x + u, z + w), 90 + i as i32);
}

/// Houses in rows of two on each side of the market street.
fn village(k: &mut Kit, up: &dyn Fn(f32, f32) -> f32, half: usize) {
    for row in [half * 2, half * 2 + 1] {
        let s = if row % 2 == 0 { 1.0f32 } else { -1.0 };
        let (w0, w1) = if row < 2 { (3.2f32, 12.4f32) } else { (17.0, 26.0) };
        let mut u = -45.5f32;
        let mut n = 0;
        while u < 44.0 {
            let q = row as i32 * 100 + n;
            let r = |c: i32| dice(8800 + q, c);
            n += 1;
            let l = 7.2 + 3.6 * r(1);
            // two lanes lead across
            if let Some(lane) = [-16.5f32, 14.5].iter().find(|c| u < **c + 4.8 && u + l > **c) {
                if *lane - u < 5.6 {
                    u = lane + 4.8;
                    continue;
                }
            }
            let l = [-16.5f32, 14.5, 45.5].iter().filter(|c| **c > u).fold(l, |l, c| if c - u < l + 5.6 { (c - u).min(11.4) } else { l });
            if row >= 2 && r(2) < 0.12 {
                u += l;
                continue;
            }
            let (deep, h) = (w1 - w0 - 1.2 * r(3) * (row / 2) as f32, if row < 2 { [6.3, 6.3, 9.4][(r(4) * 2.99) as usize] } else { [3.4, 3.4, 6.3, 9.4][(r(4) * 3.99) as usize] } + 0.3 * r(5));
            let (cu, cw) = (u + l * 0.5, s * (w0 + deep * 0.5));
            let c = town(cu, cw);
            let door = town(cu, s * (w0 - 0.6));
            let y = up(door.x, door.y).max(up(c.x, c.y) - 0.5) + 0.06;
            let low = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().map(|e| { let p = town(cu + e.0 * l * 0.5, cw + e.1 * deep * 0.5); up(p.x, p.y) }).fold(y, f32::min) - y - 0.5;
            k.thing(format!("house {q}"), Kind::Stands, &["house", "shade", "stall"]);
            k.place(v3(c.x, y, c.y), TOWN.yaw + if s > 0.0 { PI } else { 0.0 });
            d::dwelling(k, l * 0.5 - 0.05, deep * 0.5, h, low, 8800 + q, true);
            u += l;
        }
    }
}

fn market(k: &mut Kit, up: &dyn Fn(f32, f32) -> f32) {
    let floor = |u: f32| { let p = town(u, 0.0); up(p.x, p.y) };
    for (i, u) in [-49.5f32, 49.5].into_iter().enumerate() {
        k.thing(format!("village gate {i}"), Kind::Stands, &["village gate"]);
        let p = town(u, 0.0);
        k.place(v3(p.x, floor(u), p.y), TOWN.yaw);
        d::arch(k, 6.0, 6.5, -1.6, 970 + 10 * i as i32);
    }
    for (i, (a, b)) in [(-44.0f32, -17.5f32), (-10.5, 13.5), (20.5, 44.0)].into_iter().enumerate() {
        k.thing(format!("shade {i}"), Kind::Held, &["house"]);
        let p = town(a, 0.0);
        k.place(v3(p.x, 0.0, p.y), TOWN.yaw);
        d::shades(k, b - a, 3.32, 4.75, &|x| floor(a + x), 30 + i as i32);
    }
    let mut n = 0;
    let mut u = -42.0;
    while u < 43.0 {
        let q = 7700 + n;
        let s = if n % 2 == 0 { 1.0f32 } else { -1.0 };
        n += 1;
        if ![-16.5f32, 14.5].iter().any(|c| u > c - 1.6 && u < c + 6.4) {
            let p = town(u, s * 3.1);
            k.thing(format!("stall {n}"), Kind::Stands, &["house"]);
            k.place(v3(p.x, up(p.x, p.y), p.y), TOWN.yaw + if s > 0.0 { PI } else { 0.0 });
            d::stall(k, 7700 + n);
        }
        u += 3.4 + 2.6 * dice(q, 1);
    }
    let f = town(FORT, 0.0);
    k.thing("fort", Kind::Stands, &["fort"]);
    k.place(v3(f.x, up(f.x, f.y), f.y), TOWN.yaw);
    d::stronghold(k, -1.0);
    for (i, (u, w, h)) in [(-60.0f32, 17.0f32, 9.5f32), (-63.0, -15.0, 8.0), (20.0, 38.0, 10.5)].into_iter().enumerate() {
        let p = town(u, w);
        k.thing(format!("dovecote {i}"), Kind::Stands, &[]);
        k.place(v3(p.x, up(p.x, p.y), p.y), 0.0);
        d::dovecote(k, -0.8, h, 40 + i as i32);
    }
    k.thing("well", Kind::Stands, &[]);
    let p = town(-68.0, 9.0);
    k.place(v3(p.x, up(p.x, p.y), p.y), 0.4);
    d::well(k);
}

fn camp(k: &mut Kit, up: &dyn Fn(f32, f32) -> f32) {
    for (i, (x, z, yaw)) in TENTS.into_iter().enumerate() {
        k.thing(format!("tent {i}"), Kind::Stands, &[]);
        let low = [(0.0, 0.0), (2.5, 0.0), (-2.5, 0.0), (0.0, 1.9), (0.0, -1.9)].iter().map(|o| up(x + o.0, z + o.1)).fold(f32::MAX, f32::min);
        k.place(v3(x, low + 0.03, z), yaw);
        d::tent(k, 80 + i as i32);
    }
    for (i, (x, z)) in [(-25.0f32, 211.0f32), (-64.0, 131.0), (30.0, 262.0)].into_iter().enumerate() {
        k.thing(format!("goods {i}"), Kind::Stands, &[]);
        k.place(v3(x, up(x, z), z), i as f32 * 1.7);
        d::goods(k, 85 + i as i32);
    }
    k.thing("balloon", Kind::Stands, &[]);
    k.place(v3(BALLOON.0, up(BALLOON.0, BALLOON.1), BALLOON.1), 0.3);
    d::balloon(k);
    k.thing("wreck", Kind::Stands, &[]);
    k.place(v3(WRECK.0, up(WRECK.0, WRECK.1) - drift(vec2(WRECK.0, WRECK.1)), WRECK.1), WRECK.2);
    d::wreck(k);
}

/// Palms and bushes where there is water.
fn green(k: &mut Kit, g: &Ground) {
    let full = boxes(k);
    let mut done: Vec<Vec2> = Vec::new();
    let mut put = |k: &mut Kit, p: Vec2, h: f32, i: i32, date: bool| {
        let f = v3(p.x, g.at(p.x, p.y), p.y);
        let way = p - vec2(PAD.0, PAD.1);
        let ahead = way.dot(HEADING);
        if !free(&full, f, 0.8, h) || f.y < POOL[4] + 0.08 && pool(p) < 2.0 || done.iter().any(|q| q.distance(p) < 2.6) || ahead > -5.0 && ahead < 80.0 && way.perp_dot(HEADING).abs() < 8.0 {
            return;
        }
        done.push(p);
        k.thing(format!("palm {i}"), Kind::Grows, &[]);
        if date { palm(k, f, h, i) } else { tree(k, f, h, i, false) }
    };
    for i in 0..58 {
        let r = |c: i32| dice(6000 + i, c);
        let a = i as f32 * 2.399 + r(1);
        let e = 1.14 + 0.75 * r(2) * r(2);
        let p = vec2(POOL[0], POOL[1]) + vec2(a.cos() * POOL[2], a.sin() * POOL[3]) * e;
        put(k, p, if i % 4 == 3 { 2.2 + 2.2 * r(3) } else { 5.5 + 5.0 * r(3) }, 6000 + i, i % 4 != 3);
    }
    for (i, (x, z, h)) in [(25.0f32, -112.0f32, 8.0f32), (3.0, -128.0, 6.5), (12.0, -146.0, 9.0), (24.0, -96.0, 7.0), (-22.0, 176.0, 7.5), (-26.0, 181.0, 9.0), (-18.0, 126.0, 6.0), (96.0, -98.0, 7.0), (44.0, -104.0, 6.0)].into_iter().enumerate() {
        put(k, vec2(x, z), h, 6100 + i as i32, true);
    }
}

/// Desert: stones, a dry tussock here and there, thorny bushes along the
/// washes, reeds and grass at the pool.
fn barren(k: &mut Kit, g: &Ground, lo: Vec2, side: f32, full: &Boxes) {
    // bushes first: they are seen from furthest
    let c = |v: f32| (v / SPOT).floor() as i32;
    for j in c(lo.y) - 1..=c(lo.y + side) {
        for i in c(lo.x) - 1..=c(lo.x + side) {
            let Some((q, r)) = spot(i, j) else { continue };
            let s = j.wrapping_mul(7919) + i;
            if q.x < lo.x || q.y < lo.y || q.x >= lo.x + side || q.y >= lo.y + side || q.abs().max_element() > HALF - 1.0 || !clear(q) || pool(q) < 1.9 {
                continue;
            }
            let kind = { let c = g.of(q.x, q.y); c.kind[c.index(q.x, q.y).0].0 };
            let p = v3(q.x, g.at(q.x, q.y), q.y);
            if kind == CLIFF || !free(full, p, r + 0.1, 1.0) {
                continue;
            }
            // grey green, some dried up
            let t = 0.75 + 0.35 * dice(s, 65);
            let dry = dice(s, 66).powi(2);
            let tint = [mix(0.80, 0.98, dry), mix(0.545, 0.56, dry), mix(1.0, 0.95, dry)].map(|c| c * t);
            thorn_bush(k, p, (r, r * (0.75 + 0.5 * dice(s, 67))), s, g.slope(q.x, q.y), tint);
        }
    }
    const E: f32 = 0.55;
    let n = (side / E).round() as i32;
    let e = side / n as f32;
    let (i0, j0) = ((lo.x / e).round() as i32, (lo.y / e).round() as i32);
    for j in j0..j0 + n {
        for i in i0..i0 + n {
            let s = j.wrapping_mul(4099) + i;
            let q = vec2((i as f32 + dice(s, 41)) * e, (j as f32 + dice(s, 42)) * e);
            if q.x.abs().max(q.y.abs()) > HALF - 1.0 {
                continue;
            }
            let d = dice(s, 43);
            let wet = pool(q);
            let y = g.at(q.x, q.y);
            let p = v3(q.x, y, q.y);
            if wet < 1.9 {
                let lush = smooth(1.8, 1.05, wet + 0.25 * noise2(q.x / 4.0, q.y / 4.0, 19.0));
                if y < POOL[4] - 0.28 || d > 0.85 * lush || !free(full, p, 0.12, 0.4) {
                    continue;
                }
                let slope = g.slope(q.x, q.y);
                let t = 0.8 + 0.35 * dice(s, 44);
                if k.v.len() > 65_000 {
                    return;
                }
                // reeds stand in the water
                let reed = y < POOL[4] + 0.12 && noise2(q.x / 5.0, q.y / 5.0, 20.0) > -0.05;
                if y < POOL[4] && !reed {
                    continue;
                }
                let h = if reed { 1.1 + 0.7 * dice(s, 45) } else { 0.30 + 0.25 * dice(s, 45) };
                tussock(k, p, (if reed { 0.7 } else { 0.42 }, h), 15, s, slope, [0.60 * t, 0.70 * t, 0.50 * t]);
                if !reed && dice(s, 46) < 0.3 {
                    herb(k, p, (0.5, 0.45), [8, 9, 10, 15][(dice(s, 47) * 3.99) as usize], s, slope, [0.62 * t, 0.68 * t, 0.55 * t]);
                }
                continue;
            }
            let (kind, share, _) = { let c = g.of(q.x, q.y); c.kind[c.index(q.x, q.y).0] };
            let sand = if kind == GRAVEL { share as f32 / 255.0 } else { 0.0 };
            let patch = 0.5 + 0.5 * noise2(q.x / 11.0, q.y / 11.0, 23.0);
            // (a bush of its own stands there)
            if kind != CLIFF && clear(q) && thorn(q) > 0.0 {
                continue;
            }
            let stones = if kind == CLIFF { 0.05 } else { (1.0 - 0.75 * sand) * (0.16 + 0.44 * smooth(0.40, 0.90, patch)) };
            let bush = if kind == CLIFF { 0.0 } else { 0.05 * smooth(0.52, 0.85, patch) };
            if d < stones {
                if free(full, p, 0.05, 0.3) {
                    stone(k, p, 0.05 + 0.07 * dice(s, 50) + 0.42 * dice(s, 48).powi(7), s, [0.52, 0.56, 0.60].map(|c| c * (0.62 + 0.55 * dice(s, 49))));
                }
            } else if d < stones + bush && free(full, p, 0.2, 0.5) {
                if k.v.len() > 65_000 {
                    return;
                }
                let slope = g.slope(q.x, q.y);
                let t = 0.8 + 0.35 * dice(s, 44);
                let z = 0.7 + 0.8 * dice(s, 45);
                if dice(s, 46) < 0.42 {
                    thorn_bush(k, p, (0.24 * z, 0.26 * z), s, slope, [0.80 * t, 0.58 * t, 0.85 * t]);
                }
                tussock(k, p, (0.42 * z, 0.38 * z), 17, s, slope, [1.0 * t, 0.72 * t, 0.95 * t]);
            }
        }
    }
}

#[test]
#[ignore]
fn bake_wadi() {
    crate::look::shade::bake(&make().1, &std::env::var("LIGHT").expect("LIGHT: where to write"));
}

/// Nothing clips, floats or flickers.
#[test]
fn built_well() {
    let (_, s) = make();
    println!("{} corners, {} triangles", s.kit.v.len(), s.kit.t.len());
    let f = crate::look::check::faults(&s.kit, |x, z| s.ground.at(x, z));
    assert!(f.is_empty(), "{} faults:\n{}", f.len(), f.join("\n"));
}

#[cfg(test)]
pub fn probes() -> (Vec<(Vec3, Vec3)>, Vec<Vec3>) {
    let g = make().1.ground;
    let up = |x: f32, z: f32, y: f32| v3(x, g.at(x, z) + y, z);
    let t = |u: f32, w: f32, y: f32| { let p = town(u, w); up(p.x, p.y, y) };
    let (y, z) = (GATE.1, GATE.2);
    let p = PYRAMIDS[0];
    (
        vec![
            // through the gate, along both covered walks, the hall and out at the back
            (v3(-70.0, y + 3.0, z), v3(-120.0, y + 3.0, z)),
            (v3(-91.0, y + 3.0, z - 20.0), v3(-126.0, y + 3.0, z - 20.0)),
            (v3(-156.0, y + d::UP + 3.0, z), v3(-222.0, y + d::UP + 3.0, z)),
            // (the street follows the slope)
            (t(-56.0, 0.0, 2.8), t(-20.0, 0.0, 2.8)),
            (t(-20.0, 0.0, 2.8), t(6.0, 0.0, 2.8)),
            (t(6.0, 0.0, 2.8), t(44.0, 0.0, 2.8)),
            (t(46.0, 0.0, 2.8), t(94.0, 0.0, 2.8)),
            (up(p.0 - 24.0, p.1, 2.7), up(p.0 + 24.0, p.1, 2.7)),
        ],
        vec![v3(-83.0, y + 6.0, z + 14.0), v3(-215.0, y + d::UP + 3.0, z + 3.4), up(p.0, p.1 + 9.0, 5.0)],
    )
}

/// What the courses pass, see route.rs.
#[cfg(test)]
pub fn routes(g: &dyn Fn(f32, f32) -> f32) -> (Vec<super::route::Route>, f32, Option<f32>, &'static str) {
    let h = |x: f32, z: f32| if pool(vec2(x, z)) < 1.2 { g(x, z).max(POOL[4]) } else { g(x, z) };
    let up = |x: f32, z: f32, y: f32| v3(x, h(x, z) + y, z);
    // in the temple: into it, to the right as one flies out, over its floor; the same on the terrace
    let t = |a: f32, b: f32, y: f32| v3(GATE.0 - a, GATE.1 + y, GATE.2 - b);
    let o = |a: f32, b: f32, y: f32| t(a, b, d::UP + y);
    let m = |u: f32, w: f32, y: f32| { let p = town(u, w); up(p.x, p.y, y) };
    // the way through the large pyramid, the gap in the wreck
    let p = |e: f32| up(PYRAMIDS[0].0 + e, PYRAMIDS[0].1, 0.0) * v3(1.0, 0.0, 1.0) + Vec3::Y * (h(PYRAMIDS[0].0, PYRAMIDS[0].1).max(h(PYRAMIDS[0].0 + e, PYRAMIDS[0].1)) + 2.6);
    let gap = |w: f32, y: f32| { let (s, c) = WRECK.2.sin_cos(); let u = -4.0; up(WRECK.0 + u * c + w * s, WRECK.1 - u * s + w * c, y) };
    let start = up(PAD.0 - 12.0, PAD.1 - 5.9, 3.0);
    let inn = [t(-14.0, 0.0, 3.4), t(4.5, 0.0, 3.0), t(20.0, 0.0, 4.4)];
    let hall = [t(50.0, 0.0, 4.6), o(79.0, 0.0, 3.4), o(90.5, 0.0, 3.0), o(108.2, 0.0, 3.0), o(128.0, 0.0, 3.0), o(145.0, 0.0, 3.4)];
    let walk = [t(13.0, 7.0, 3.4), t(20.0, 19.4, 4.3), t(36.0, 19.9, 3.0), t(54.5, 17.5, 3.6)];
    let street = [m(-68.0, 0.0, 3.4), m(-49.5, 0.0, 2.8), m(-30.0, 0.0, 2.8), m(0.0, 0.0, 2.8), m(30.0, 0.0, 2.8), m(49.5, 0.0, 2.8)];
    let fort = [m(58.0, 0.0, 2.9), m(72.0, 0.0, 3.0), m(86.0, 0.0, 2.9), m(98.0, 0.0, 4.0)];
    let tomb = [p(26.0), p(17.0), p(0.0), p(-17.0), p(-26.0)];
    let bmot: Vec<Vec3> = tomb.iter().rev().copied().collect();
    let run = |l: &[&[Vec3]]| std::iter::once(start).chain(l.iter().flat_map(|l| l.iter().copied())).collect::<Vec<_>>();
    let around = |x: f32, z: f32, r: f32, y: f32, from: f32, n: i32| (0..n).map(|i| { let a = from + i as f32 * PI / 3.0; up(x + r * a.cos(), z - r * a.sin(), y) }).collect::<Vec<_>>();
    let west = [up(-236.0, 124.0, 6.0), up(-206.0, 108.0, 8.0), up(-170.0, 104.0, 8.0), up(-124.0, 84.0, 7.0)];
    let home = [up(20.0, 120.0, 5.0), up(24.0, 170.0, 4.0)];
    let list: Vec<(&str, Vec<Vec3>)> = vec![
        ("PharaohsMile", run(&[&inn, &hall, &west, &[up(-70.0, 40.0, 5.0), up(-60.0, -20.0, 5.0), up(-30.0, -62.0, 3.0), up(10.0, -80.0, 4.0), up(24.0, -30.0, 5.0), up(10.0, 40.0, 5.0)], &home])),
        ("BazaarDash", run(&[&[up(-20.0, 130.0, 4.0), up(-14.0, 60.0, 4.0), up(6.0, 0.0, 4.0), up(20.0, -60.0, 4.0), up(-2.0, -98.0, 4.0), up(-8.0, -122.0, 4.0)], &street, &fort, &[m(104.0, 24.0, 6.0), m(70.0, 44.0, 7.0), up(60.0, -20.0, 6.0), up(40.0, 50.0, 5.0)], &home])),
        ("ThreeTombs", run(&[&[up(-24.0, 226.0, 4.0), up(-44.0, 270.0, 4.0), gap(12.0, 2.7), gap(0.0, 2.7), gap(-12.0, 3.2), up(-104.0, 312.0, 4.0), up(-106.0, 338.0, 5.0), up(-74.0, 364.0, 5.0), up(-24.0, 362.0, 4.0)], &bmot, &[up(96.0, 366.0, 5.0), up(124.0, 394.0, 5.0), up(100.0, 418.0, 5.0), up(56.0, 400.0, 5.0), up(6.0, 420.0, 5.0), up(-16.0, 398.0, 5.0), up(-6.0, 330.0, 5.0), up(14.0, 270.0, 5.0), up(28.0, 220.0, 5.0)]])),
        ("CaravanTrail", run(&[&[up(-46.0, 168.0, 5.0), up(-60.0, 100.0, 5.0), up(-66.0, 20.0, 5.0), up(-92.0, -50.0, 6.0), up(-60.0, -104.0, 5.0), up(-10.0, -106.0, 5.0), m(-40.0, 36.0, 6.0), m(30.0, 38.0, 6.0), up(150.0, -80.0, 7.0), up(140.0, 30.0, 8.0), up(100.0, 90.0, 7.0), up(90.0, 150.0, 6.0), up(84.0, 220.0, 6.0), up(70.0, 262.0, 5.0), up(38.0, 280.0, 5.0), up(8.0, 262.0, 5.0), up(8.0, 232.0, 5.0)]])),
        ("CliffShadow", run(&[&[up(-60.0, 214.0, 5.0), up(-130.0, 214.0, 6.0), up(-190.0, 214.0, 6.0), up(-250.0, 200.0, 7.0), up(-260.0, 150.0, 7.0), up(-236.0, 90.0, 8.0), up(-180.0, 60.0, 8.0), up(-130.0, 10.0, 8.0), up(-110.0, -60.0, 8.0), up(-90.0, -130.0, 7.0), up(-50.0, -190.0, 6.0), up(-10.0, -150.0, 5.0), up(10.0, -90.0, 4.0), up(-10.0, -20.0, 5.0), up(0.0, 60.0, 5.0)], &home])),
        ("LostValleyTour", run(&[&inn[..2], &[hall[1], hall[3], hall[4], hall[5]], &west[..3], &[up(-84.0, -50.0, 6.0), up(-40.0, -104.0, 5.0)], &street, &[fort[1], fort[3], up(150.0, -60.0, 8.0), up(80.0, 60.0, 7.0)]])),
        ("AltarHop", run(&[&inn, &[t(38.0, 0.0, 5.0), t(46.0, 9.0, 4.0), t(30.0, 11.0, 4.0), t(18.0, 6.0, 6.0), t(17.0, -8.0, 9.0), t(4.0, -18.0, 21.0), t(-16.0, -14.0, 10.0)]])),
        ("BalloonRound", run(&[&[up(10.0, 224.0, 4.0)], &around(BALLOON.0, BALLOON.1, 13.0, 6.0, 2.4, 5), &around(BALLOON.0, BALLOON.1, 14.0, 12.0, 2.4 + 5.0 * PI / 3.0, 6)])),
        ("BrokenWing", run(&[&[up(-24.0, 226.0, 4.0), up(-44.0, 270.0, 4.0), gap(12.0, 2.7), gap(0.0, 2.7), gap(-12.0, 3.2), up(-104.0, 312.0, 4.0), up(-100.0, 336.0, 5.0), up(-66.0, 340.0, 5.0), up(-44.0, 316.0, 5.0)]])),
        ("CapstoneClimb", run(&[&[up(20.0, 262.0, 6.0), up(30.0, 318.0, 6.0), up(18.0, 352.0, 8.0), up(45.0, 384.0, 10.0), up(76.0, 352.0, 14.0), up(45.0, 326.0, 19.0), up(26.0, 352.0, 25.0), up(45.0, 372.0, 29.0)]])),
        ("HighAltar", run(&[&inn, &hall, &[up(-238.0, 126.0, 7.0), up(-216.0, 110.0, 10.0), o(100.0, 32.0, 14.0), o(84.0, 14.0, 16.0), t(58.0, 0.0, 15.0)]])),
        ("DateGrove", run(&[&[up(-16.0, 120.0, 4.0), up(-14.0, 40.0, 4.0), up(-2.0, -20.0, 4.0), up(2.0, -56.0, 4.0), up(-10.0, -92.0, 5.0), up(-40.0, -94.0, 5.0), up(-68.0, -70.0, 5.0), up(-60.0, -36.0, 5.0), up(-30.0, -30.0, 5.0)]])),
        ("DuneRunner", run(&[&[up(-30.0, 236.0, 3.0), up(-40.0, 300.0, 3.0), up(-20.0, 360.0, 3.0), up(-50.0, 410.0, 3.5), up(-110.0, 400.0, 3.5), up(-130.0, 340.0, 3.5), up(-120.0, 270.0, 3.5), up(-70.0, 230.0, 3.5)]])),
        ("FortressLoop", run(&[&[up(30.0, 120.0, 5.0), up(60.0, 20.0, 6.0), up(80.0, -50.0, 6.0), m(100.0, 34.0, 6.0), m(100.0, 10.0, 4.0), fort[2], fort[1], fort[0], m(52.0, 24.0, 6.0), m(72.0, 32.0, 14.0), m(92.0, 14.0, 17.0), m(80.0, -26.0, 16.0)]])),
        ("GateKeeper", run(&[&inn, &[t(26.0, -10.0, 9.0), t(6.0, -16.0, 21.0), t(-14.0, -26.0, 17.0), t(-34.0, -22.0, 11.0), t(-46.0, -8.0, 6.0), t(-34.0, 0.0, 3.6), t(-14.0, 0.0, 3.4), t(4.5, 0.0, 3.0), t(22.0, 0.0, 4.0)]])),
        ("LionAlley", run(&[&[up(-14.0, 172.0, 4.0), up(-4.0, 150.0, 3.4), up(-30.0, 150.0, 3.4), up(-60.0, 150.0, 3.4), up(-82.0, 116.0, 5.0), up(-50.0, 126.0, 4.0), up(-14.0, 132.0, 4.0), up(6.0, 160.0, 4.0)]])),
        ("MarketRush", run(&[&[up(10.0, 90.0, 5.0), up(10.0, -10.0, 5.0), up(-6.0, -96.0, 4.0), up(-8.0, -122.0, 4.0)], &street, &fort])),
        ("OasisSkim", run(&[&[up(-10.0, 110.0, 4.0), up(-14.0, 40.0, 4.0), up(-12.0, -16.0, 4.0), up(-18.0, -58.0, 2.5), up(-40.0, -66.0, 2.5), up(-66.0, -60.0, 4.0), up(-74.0, -30.0, 5.0), up(-44.0, -10.0, 5.0)]])),
        ("PillarWalk", run(&[&inn, &walk, &[t(60.0, 10.0, 6.0), t(58.0, -8.0, 7.0), t(40.0, -8.0, 5.0), t(22.0, -4.0, 4.0)]])),
        ("RoofRunner", run(&[&[up(10.0, 60.0, 6.0), up(4.0, -50.0, 6.0), m(-60.0, 26.0, 10.0), m(-30.0, 20.0, 13.0), m(0.0, 20.0, 13.0), m(30.0, 20.0, 13.0), m(52.0, 4.0, 14.0), m(30.0, -20.0, 13.0), m(0.0, -20.0, 13.0), m(-30.0, -20.0, 13.0)]])),
        ("SanctumKey", run(&[&inn, &hall, &[up(-236.0, 124.0, 6.0), up(-206.0, 108.0, 8.0), up(-170.0, 106.0, 8.0)]])),
        ("TombRaid", run(&[&[up(40.0, 214.0, 5.0), up(84.0, 270.0, 5.0), up(92.0, 330.0, 5.0)], &tomb, &[up(6.0, 372.0, 5.0), up(4.0, 420.0, 6.0), up(40.0, 416.0, 5.0)]])),
        ("WellSpring", run(&[&[up(-6.0, 90.0, 4.0), up(-10.0, 0.0, 4.0), up(0.0, -70.0, 4.0), m(-77.0, 17.0, 4.0), m(-60.0, 31.0, 5.0), m(-53.0, 14.0, 6.0), m(-58.0, -1.0, 3.4), m(-74.0, -8.0, 4.0), m(-64.0, -28.0, 5.0)]])),
    ];
    (list, 14.0, None, "src/places/wadi_courses.in")
}

/// Picture of what is solid 2.5 m above the ground: SOLID=<file> .. solid_wadi
#[test]
#[ignore]
fn solid_wadi() {
    let (_, ground, ..) = crate::places::enter(NAME);
    let mut out = b"P5 1000 1000 255\n".to_vec();
    for j in 0..1000 {
        for i in 0..1000 {
            let (x, z) = (-280.0 + i as f32 * 0.5, -210.0 + j as f32 * 0.7);
            let y = ground.height(x, z);
            out.push([2.5f32, 5.0].iter().map(|h| if super::solid::is_solid(v3(x, y + h, z)) { 100u8 } else { 0 }).sum());
        }
    }
    std::fs::write(std::env::var("SOLID").unwrap(), out).unwrap();
}
