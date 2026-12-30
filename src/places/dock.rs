//! A small old shipyard on a lake: a drained dry dock with a freighter that is
//! being lengthened, a new piece of its hull on the quay, a gantry crane, sheds,
//! a slipway and a breakwater with a light. The shore is surveyed (open data of
//! USGS, tools/look_fetch_us.py, tools/look_land.py, docs/PLACES.md); the yard,
//! its ground and its walls are made up.
use super::scape::*;
use super::*;
use crate::look::dock as r;
use crate::look::kit::{v3, Kind, Kit};
use crate::look::parts::{self, dice, tree};
use crate::look::{iron, Ground, Scene, ASPHALT, CLIFF, DOCKS, GRASS, GRAVEL};
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const NAME: &str = "DryDock";

pub const COURSES: &[Course] = &include!("dock_courses.in");

/// The yard's frame: u runs east along the dock, w south; the map's middle is
/// at u = OUT.
const OUT: f32 = 50.0;
const TOP: f32 = r::TOP;
/// The filled ground: u and w from and to.
const FILL: [f32; 4] = [-104.0, 62.0, -62.0, 76.0];
/// Middles of the sheds, the slip (upper end), the piece of a hull.
const SHED: (f32, f32) = (-70.0, 26.0);
const HALL: (f32, f32) = (-72.0, -32.0);
const SLIP: (f32, f32) = (12.0, -48.0);
const RING: (f32, f32) = (6.0, 42.0);
const LIFT: f32 = TOP + 1.0 - r::KEEL;
const RAILS: f32 = 19.0;
const CRANE: f32 = 13.0;
const PAD: (f32, f32) = (34.0, 66.0);
#[cfg(test)]
const START: (f32, f32) = (4.0, 66.0);
/// The breakwater, on the map; the light stands at its end.
const MOLE: [(f32, f32); 5] = [(-116.0, -150.0), (-40.0, -146.0), (36.0, -124.0), (84.0, -82.0), (94.0, -38.0)];

fn at(u: f32, w: f32) -> Vec2 {
    vec2(u - OUT, w)
}

fn v(u: f32, w: f32, y: f32) -> Vec3 {
    v3(u - OUT, y, w)
}

fn uw(p: Vec2) -> Vec2 {
    vec2(p.x + OUT, p.y)
}

/// Metres outside of a box around c.
fn off(q: Vec2, c: (f32, f32), a: f32, b: f32) -> f32 {
    ((q.x - c.0).abs() - a).max((q.y - c.1).abs() - b)
}

fn n2(p: Vec2, a: f32, k: f32) -> f32 {
    noise2(p.x / a, p.y / a, k)
}

/// Metres outside of the filled ground.
fn fill(q: Vec2) -> f32 {
    (FILL[0] - q.x).max(q.x - FILL[1]).max(FILL[2] - q.y).max(q.y - FILL[3])
}

/// Metres outside of the dock's walls.
fn dock(q: Vec2) -> f32 {
    (-42.1 - q.x).max(q.x - 63.0).max(q.y.abs() - 15.6)
}

fn slip(q: Vec2) -> f32 {
    (SLIP.0 - q.x).max(q.x - SLIP.0 - 62.0).max((q.y - SLIP.1).abs() - 5.4)
}

fn slope(u: f32) -> f32 {
    TOP - 0.02 - (u - SLIP.0) * 0.0775
}

/// Metres to the nearest building, about.
fn built(q: Vec2) -> f32 {
    off(q, SHED, 21.6, 11.0).min(off(q, HALL, 18.8, 9.8)).min(off(q, RING, 6.2, 7.2)).min(dock(q)).min(slip(q)).min(off(q, (-31.0, -31.0), 7.0, 3.2))
}

fn mole() -> Vec<Vec2> {
    MOLE.map(|p| vec2(p.0, p.1)).to_vec()
}

/// The road that leads to the yard.
fn ways() -> Vec<Vec<Vec2>> {
    vec![[(-470.0, 96.0), (-380.0, 88.0), (-300.0, 60.0), (-230.0, 20.0), (-186.0, 2.0), (-152.0, -4.0), (-140.0, -4.0)].map(|p| vec2(p.0, p.1)).to_vec()]
}

/// Where water stands: middle, half sizes.
const PUDDLES: [(f32, f32, f32, f32); 7] = [(-45.5, -8.0, 0.9, 2.6), (-22.0, 20.9, 3.0, 0.7), (26.0, -24.6, 2.6, 0.9), (44.0, 27.0, 1.5, 2.2), (-40.0, 41.0, 2.4, 1.3), (-47.0, -30.0, 1.2, 2.0), (50.0, 50.0, 1.7, 1.1)];

fn pool(q: Vec2) -> f32 {
    PUDDLES.iter().map(|l| ((q - vec2(l.0, l.1)) / vec2(l.2, l.3)).length()).fold(9.0, f32::min)
}

fn cap(p: Vec2) -> f32 {
    let q = uw(p);
    // under the dock and its gate
    if q.x > -41.5 && q.x < 62.4 && q.y.abs() < 15.0 {
        return r::FLOOR - 1.7;
    }
    let s = slip(q);
    if s < -0.5 {
        return slope(q.x) - 0.95;
    }
    let e = fill(q);
    if e > -0.55 && e < 40.0 && q.x > -92.0 {
        // the lake beside the walls
        let bed = -0.3 - 5.0 * smooth(-88.0, -30.0, q.x) + 0.3 * n2(p, 5.0, 11.0);
        return bed + (e - 12.0).max(0.0) * 0.5;
    }
    f32::MAX
}

fn dig(p: Vec2) -> f32 {
    let q = uw(p);
    if fill(q) > -1.6 {
        return 0.0;
    }
    let calm = smooth(0.3, 3.5, built(q)) * smooth(-1.6, -4.0, fill(q)) * smooth(1.0, 3.0, (q.y.abs() - RAILS).abs());
    let wet = pool(q);
    0.045 * smooth(1.55, 1.05, wet) + calm * smooth(1.35, 2.2, wet) * (0.10 * n2(q, 11.0, 24.0) + 0.05 * n2(q, 3.1, 25.0)) * if paved(q) < 0.0 { 0.35 } else { 1.0 }
}

fn blend(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| mix(a[i], b[i], t.clamp(0.0, 1.0)))
}

/// Leaves on the ground of the woods, pebbles at the shore.
fn soil(c: [f32; 3], steep: f32, p: Vec2) -> (u8, f32) {
    let pale = smooth(150.0, 185.0, (c[0] + c[1]) * 0.5 + 10.0 * n2(p, 3.0, 72.0));
    if steep > 1.45 + 0.2 * n2(p, 8.0, 73.0) {
        (CLIFF, 1.0)
    } else if pale > 0.4 {
        (GRAVEL, 0.85)
    } else {
        (GRASS, 0.55 + 0.4 * n2(p, 5.0, 74.0))
    }
}

/// Metres outside of the concrete: around the dock, along the quay, a lane.
fn paved(q: Vec2) -> f32 {
    let around = (-50.0 - q.x).max(q.y.abs() - 22.5);
    let quay = (50.0 - q.x).max(q.y - 74.0).max(-60.0 - q.y);
    let lane = (q.y + 3.0).abs().max(0.0) - 5.0;
    let pads = off(q, (0.0, PAD.1), 54.0, 6.0).min(off(q, SHED, 23.0, 12.4)).min(off(q, HALL, 20.0, 11.0));
    around.min(quay).min(lane.max(q.x + 45.0)).min(pads)
}

fn own(p: Vec2) -> Option<Own> {
    let n = |a: f32, k: f32| n2(p, a, k);
    let make = |kind: u8, share: f32, col: [f32; 3], much: f32, short: bool| Some(Own { kind, share, col, much, short });
    let rough = 0.6 * n(1.8, 31.0) + 0.3 * n(0.6, 32.0);
    let m = off_line(&mole(), p);
    if m < 13.0 && p.x > -108.0 {
        return make(GRAVEL, 0.9, blend([132.0, 128.0, 118.0], [92.0, 92.0, 82.0], 0.5 + 0.8 * n(3.0, 33.0)), 0.9, true);
    }
    let q = uw(p);
    let e = fill(q) + 1.6 * rough + 3.0 * n(8.0, 34.0) * smooth(-90.0, -100.0, q.x);
    if e > 0.5 {
        return None;
    }
    let much = smooth(0.5, -2.0, e);
    let wet = pool(q);
    // rust that ran off the plates, and oil
    let rust = smooth(0.1, 0.7, n(9.0, 41.0) + 0.5 * n(2.3, 42.0) + 0.5 * smooth(14.0, 2.0, off(q, (20.0, 28.0), 22.0, 6.0)));
    // Spills near machinery, broken up by the aggregate. The launch lane is swept.
    let shop = smooth(8.0, 1.0, built(q)) * smooth(3.0, 8.0, (q.y - PAD.1).abs());
    let oil = shop * smooth(0.46, 0.64, n(1.4, 43.0) + 0.46 * n(0.51, 44.0) + 0.32 * rough);
    let pave = paved(q) + 0.7 * rough;
    if pave < 0.0 {
        // slabs of 6 m, their joints dark, some mended
        let cell = (q / 6.0).floor();
        let slab = dice(cell.x as i32 * 57 + cell.y as i32, 91);
        let j = (q / 6.0 - cell - Vec2::splat(0.5)).abs();
        let joint = smooth(0.485, 0.496, j.x.max(j.y) + 0.004 * rough);
        let worn = smooth(-0.1, 0.5, n(6.0, 46.0) + 0.6 * n(1.4, 47.0) + 0.4 * smooth(-1.6, 0.0, pave));
        let base = blend([134.0, 130.0, 121.0], [112.0, 109.0, 102.0], slab);
        let c = blend(blend(base, [104.0, 92.0, 76.0], 0.75 * worn), [126.0, 88.0, 62.0], 0.38 * rust);
        let c = blend(c, [52.0, 49.0, 46.0], (0.16 * oil).max(0.7 * joint).max(0.55 * smooth(1.7, 0.8, wet)));
        return make(ASPHALT, 0.99 - 0.24 * worn * (1.0 - oil), c, much, true);
    }
    let c = blend(blend([124.0, 110.0, 90.0], [96.0, 86.0, 72.0], 0.5 + 0.9 * n(10.0, 48.0) + 0.3 * n(1.3, 49.0)), [122.0, 82.0, 58.0], 0.45 * rust);
    let c = blend(c, [58.0, 53.0, 47.0], (0.30 * oil).max(0.6 * smooth(1.7, 0.8, wet)));
    let lush = 0.10 + 0.5 * n(9.0, 51.0) + 0.3 * n(2.9, 52.0) + 0.45 * smooth(-60.0, -100.0, q.x) + 0.35 * smooth(6.0, 1.0, built(q));
    if lush > 0.5 && oil < 0.3 && wet > 1.6 {
        return make(GRASS, smooth(0.45, 0.85, lush), blend(c, [100.0, 104.0, 60.0], 0.4 + 0.5 * smooth(0.5, 0.9, lush)), much, false);
    }
    make(GRAVEL, 0.25 + 0.55 * smooth(-0.3, 0.4, n(4.0, 53.0) + 0.4 * n(1.2, 54.0)), c, much, true)
}

fn spec() -> Spec {
    let c = at((FILL[0] + FILL[1]) * 0.5, (FILL[2] + FILL[3]) * 0.5);
    let mut flats = vec![Flat { x: c.x, z: c.y, yaw: 0.0, a: (FILL[1] - FILL[0]) * 0.5, b: (FILL[3] - FILL[2]) * 0.5, y: TOP, rim: 14.0, worn: 0.0 }];
    flats.extend(mole().windows(2).map(|w| {
        let (m, d) = ((w[0] + w[1]) * 0.5, w[1] - w[0]);
        Flat { x: m.x, z: m.y, yaw: (-d.y).atan2(d.x), a: d.length() * 0.5 + 1.0, b: 1.7, y: 0.7, rim: 11.0, worn: 0.0 }
    }));
    let e = 14400.0;
    Spec {
        name: NAME,
        style: &DOCKS,
        sheet: 1,
        flats,
        ways: ways().into_iter().map(|line| Way { line, w: 2.6, kind: GRAVEL, col: [128.0, 118.0, 102.0] }).collect(),
        crags: 0.6,
        crag_at: |_| 1.0,
        treads: 0.0,
        pools: PUDDLES.iter().map(|(u, w, a, b)| { let p = at(*u, *w); [p.x, p.y, *a, *b, 0.0] }).collect(),
        rubble: vec![],
        clear: (0..8).flat_map(|i| (0..7).map(move |j| [FILL[0] - OUT - 4.0 + 24.0 * i as f32, FILL[2] + 23.0 * j as f32, 17.0])).chain(MOLE.map(|p| [p.0, p.1, 14.0])).collect(),
        stones: (0.10, [0.56, 0.55, 0.51]),
        kind: soil,
        own,
        dig,
        cap,
        firs: 0.25,
        grass: true,
        sharp: (v3(-160.0, -8.0, -68.0), v3(20.0, 28.0, 82.0)),
        around: [[0.10, 0.17, 0.06], [0.30, 0.31, 0.16], [0.42, 0.41, 0.36]],
        bare: 2000.0,
        // (not in the dock)
        lakes: vec![[0.0, 8.2, -e, e, e], [0.0, -e, -e, 8.2, SLIP.1 + 5.8], [0.0, -e, 71.0, 8.2, e]],
    }
}

pub(super) fn plan() -> Plan {
    let col = Color::new(0.05, 0.17, 0.21, 1.0);
    let half = |a: f32| a.clamp(-HALF, HALF);
    let water = spec().lakes.iter().map(|l| { let (a, b, c, d) = (half(l[1]), half(l[2]), half(l[3]), half(l[4])); (v3((a + c) * 0.5, l[0] - 0.5, (b + d) * 0.5), v3(c - a, 1.0, d - b), col) }).collect();
    super::scape::plan(make(), water, (at(PAD.0, PAD.1), vec2(-1.0, 0.0)))
}

/// Corners and triangles of all of it, a little more than there are.
const ROOM: (usize, usize) = (1_420_000, 850_000);

/// Masts with lamps: place, and where they shine.
const MASTS: [(f32, f32, f32); 12] = [
    (-22.0, -17.0, 1.0), (39.0, -23.6, 1.0), (-19.0, 17.0, -1.0), (37.0, 23.6, -1.0),
    (-8.0, 51.5, -1.0), (55.5, 57.0, -1.0), (-56.0, 12.0, -1.0), (-78.0, 42.0, 1.0),
    (-58.0, -46.0, 1.0), (-12.0, -56.0, 1.0), (31.0, -57.0, 1.0), (57.0, -39.5, 1.0),
];

/// Gear in the yard: what, u, w, turn.
const GEAR: &[(usize, f32, f32, f32)] = &[
    (0, 20.0, 27.5, 0.0), (0, 27.5, 27.8, 0.06), (0, 21.0, 32.4, 1.62), (6, 28.5, 32.0, 1.5), (7, -10.0, 27.0, 0.2), (7, -2.0, 27.2, 0.1),
    (1, -21.0, 29.5, 1.6), (1, -21.5, 33.8, 1.55), (2, -36.0, 26.0, 0.5), (2, -33.2, 27.0, 1.2), (2, -35.0, 29.0, 2.1), (3, 46.0, -27.0, 0.6),
    (4, -44.5, 36.5, 0.2), (5, 17.0, 50.5, 0.1), (5, -5.0, 34.0, 2.9), (4, 16.5, 36.0, 1.4), (0, -30.0, -44.0, 0.1), (0, -22.0, -43.5, 0.0),
    (6, -13.0, -44.0, 1.4), (1, -4.0, -36.5, 1.5), (0, 8.0, -28.5, 1.6), (6, 2.0, -28.0, 0.1), (3, -14.0, -28.5, 2.0), (2, 14.5, -29.0, 0.3),
    (6, -96.0, 50.0, 0.4), (0, -84.0, 48.0, 0.3), (1, -74.0, 50.0, 0.1), (6, -98.0, -48.0, 1.0), (7, 42.0, 34.0, 1.7), (4, -46.0, -24.0, 1.5),
    // Stores and cutting stations along the back of the slip.
    (8, -39.0, -53.0, 0.0), (8, -31.8, -53.0, 0.0), (1, -24.0, -53.0, 1.57), (1, -23.8, -57.0, 1.57),
    (9, -40.0, -46.0, -0.28), (2, -34.0, -47.0, 1.43), (2, -31.4, -47.0, 1.44), (7, -17.0, -51.0, 0.0),
    (8, 2.0, -56.5, 0.02), (8, 9.0, -56.5, 0.0), (0, 18.0, -57.0, 0.0), (4, 22.5, -56.0, 0.1),
    (7, 36.0, -57.0, 1.57), (7, 40.5, -57.0, 1.57), (1, 49.0, -56.5, 1.57), (2, 54.0, -56.0, 1.3),
    (10, 5.0, -45.5, 0.1), (4, 8.0, -46.0, 0.1), (9, 19.0, -34.0, 0.25), (0, 22.0, -39.5, 0.0),
    (5, 37.0, -32.0, 0.0), (4, 40.5, -32.0, 0.0), (2, 36.0, -29.5, 0.4), (10, 51.5, -39.0, 0.0),
    // Finished sections, stock and pallets; leave the southern strip clear.
    (8, -68.0, 43.0, 0.0), (8, -61.0, 43.0, 0.0), (9, -61.5, 48.0, 2.9), (2, -55.0, 43.0, 0.2),
    (8, -82.0, 60.0, 0.0), (7, -76.5, 60.0, 0.0), (0, -69.0, 60.0, 0.0), (1, -69.0, 56.0, 1.54),
    (10, -28.0, 48.0, 0.0), (4, -31.0, 48.0, 0.0), (2, -25.0, 49.0, 1.2), (9, 29.0, 51.0, 2.8),
    (8, 56.0, 32.0, 1.57), (8, 56.0, 39.0, 1.57), (1, 56.0, 47.0, 0.0), (4, 53.0, 38.0, 0.0),
];

pub(super) fn make() -> (Vec<f32>, Scene) {
    let mut d = data(NAME);
    let mut s = spec();
    let g = ground(&mut d, &mut s);
    let jobs: Vec<usize> = (0..10).collect();
    let mut kit = Kit::new().gather(ROOM, &jobs, |job| {
        let mut k = Kit::new();
        let on = |k: &mut Kit, u: f32, w: f32, yaw: f32| { let p = at(u, w); k.place(v3(p.x, g.at(p.x, p.y), p.y), yaw) };
        let yard = |k: &mut Kit, y: f32| { k.place(v(0.0, 0.0, y), 0.0); k.foot = TOP };
        match job {
            0 => {
                k.thing("dock", Kind::Stands, &["quay", "runway"]);
                yard(&mut k, 0.0);
                r::dock(&mut k);
                for (i, s) in [-1.0f32, 1.0].into_iter().enumerate() {
                    k.thing(format!("runway {i}"), Kind::Stands, &["dock", "quay"]);
                    k.place(v(0.0, s * RAILS, TOP), 0.0);
                    r::runway(&mut k, -45.0, 60.0);
                }
            }
            1 => {
                k.thing("fore ship", Kind::Held, &["keel blocks", "shores", "staging"]);
                yard(&mut k, 0.0);
                r::hold(&mut k, -18.0, 6.0, &r::Cut { hatches: &[(-15.0, -3.0)], doors: &[], walls: &[], fresh: false, seed: 11 });
                r::bow(&mut k, -18.0, -32.0);
                for (x, z) in [(3.0f32, 4.4f32), (3.0, -4.4), (-14.0, 4.4), (-14.0, -4.4)] {
                    r::bulb(&mut k, v3(x, r::DECK - 0.1, z), 2.1);
                }
            }
            2 => {
                k.thing("aft ship", Kind::Held, &["keel blocks", "shores", "staging"]);
                yard(&mut k, 0.0);
                r::hold(&mut k, 20.0, 41.0, &r::Cut { hatches: &[], doors: &[(26.0, 35.0)], walls: &[], fresh: false, seed: 47 });
                r::stern(&mut k, 41.0, 52.5);
                for (x, z) in [(23.0f32, 4.4f32), (23.0, -4.4), (30.5, 0.0), (38.5, 3.0), (38.5, -3.0)] {
                    r::bulb(&mut k, v3(x, r::DECK - 0.1, z), 2.1);
                }
            }
            3 => {
                k.thing("keel blocks", Kind::Held, &["dock", "fore", "aft"]);
                yard(&mut k, 0.0);
                r::blocks(&mut k, -16.5, 4.6, &[-3.6, 0.0, 3.6], r::FLOOR, r::KEEL, 100);
                r::blocks(&mut k, -27.0, -19.4, &[0.0], r::FLOOR, r::KEEL, 200);
                r::blocks(&mut k, 21.4, 39.6, &[-3.6, 0.0, 3.6], r::FLOOR, r::KEEL, 300);
                r::blocks(&mut k, 42.2, 45.0, &[0.0], r::FLOOR, r::KEEL, 400);
                k.thing("shores", Kind::Held, &["dock", "fore", "aft"]);
                yard(&mut k, 0.0);
                for (i, x) in [-13.5f32, -7.5, -1.5, 4.0, 22.5, 38.0].into_iter().enumerate() {
                    for s in [-1.0f32, 1.0] {
                        r::shore(&mut k, v3(x, -1.18, s * 12.9), v3(x, 0.9, s * 7.05), 9 * i as i32 + s as i32);
                    }
                }
            }
            4 => {
                let (u, w) = RING;
                k.thing("new hull", Kind::Held, &["blocks of the new hull"]);
                k.place(v(u, w, LIFT), 0.0);
                r::hold(&mut k, -6.0, 6.0, &r::Cut { hatches: &[], doors: &[], walls: &[], fresh: true, seed: 83 });
                for x in [-3.0f32, 3.0] {
                    r::bulb(&mut k, v3(x, r::DECK - 0.1, 0.0), 1.8);
                }
                k.thing("blocks of the new hull", Kind::Stands, &["new hull"]);
                k.place(v(u, w, 0.0), 0.0);
                r::blocks(&mut k, -5.2, 5.2, &[-3.8, 0.0, 3.8], TOP, TOP + 1.0, 500);
                k.thing("scaffold", Kind::Stands, &[]);
                k.place(v(u - 6.0, w + 7.6, TOP), 0.0);
                r::scaffold(&mut k, 5, 4);
                k.thing("scaffold 1", Kind::Stands, &[]);
                k.place(v(u - 4.8, w - 8.7, TOP), 0.0);
                r::scaffold(&mut k, 4, 3);
            }
            5 => {
                k.thing("crane", Kind::Held, &["runway"]);
                k.place(v(CRANE, 0.0, TOP + 0.11), 0.0);
                r::gantry(&mut k, RAILS, 17.0);
            }
            6 => {
                // walls of the filled ground: to the lake, north, south
                for (i, (u, w, l, yaw)) in [
                    (FILL[1], FILL[3], FILL[3] - 17.4, FRAC_PI_2),
                    (FILL[1], -17.4, -17.4 - SLIP.1 - 5.4, FRAC_PI_2),
                    (FILL[1], SLIP.1 - 5.4, SLIP.1 - 5.4 - FILL[2], FRAC_PI_2),
                    (FILL[1], FILL[2], FILL[1] + 91.0, PI),
                    (-91.0, FILL[3], FILL[1] + 91.0, 0.0),
                ].into_iter().enumerate() {
                    k.thing(format!("quay {i}"), Kind::Stands, &["quay", "dock", "slip"]);
                    k.place(v(u, w, 0.0), yaw);
                    r::piling(&mut k, l, &g, TOP, i as i32);
                }
                k.thing("slip", Kind::Stands, &["quay"]);
                k.place(v(SLIP.0, SLIP.1, 0.0), 0.0);
                r::slip(&mut k, 62.0, (slope(SLIP.0), slope(SLIP.0 + 62.0)), 4.5, TOP, 48.0);
                k.thing("tug", Kind::Held, &["slip"]);
                k.at = Affine3A::from_translation(v(SLIP.0 + 20.0, SLIP.1, slope(SLIP.0 + 20.0) + 0.14)) * Affine3A::from_rotation_z(-0.0775f32.atan());
                k.foot = TOP - 1.5;
                r::tug(&mut k);
                k.thing("pontoon", Kind::Floats, &[]);
                k.place(v(FILL[1] + 4.4, 42.0, 0.0), FRAC_PI_2);
                r::pontoon(&mut k, 9.0, 2.9);
            }
            7 => {
                k.thing("shed", Kind::Stands, &[]);
                k.place(v(SHED.0, SHED.1, TOP), 0.0);
                r::shed(&mut k, -0.7);
                for (i, (x, z, what)) in [(-16.0, 7.6, 1), (-10.0, 7.7, 5), (1.0, 7.5, 10), (13.0, 7.3, 9),
                    (-14.0, -7.6, 8), (-7.0, -7.5, 4), (4.0, -7.6, 5), (12.0, -7.5, 0)].into_iter().enumerate() {
                    k.within(Affine3A::from_translation(v3(x, 0.0, z)), |k| r::gear(k, what, 121 + i as i32));
                }
                k.thing("hall", Kind::Stands, &[]);
                k.place(v(HALL.0, HALL.1, TOP), FRAC_PI_2);
                iron::hall(&mut k, &iron::Hall { a: 9.0, bays: 6, bay: 6.0, eaves: 7.4, ridge: 11.2, sides: [iron::Side::Wall, iron::Side::Wall], torn: 0.12, cross: false, seed: 31 });
                for z in [-12.0, 0.0, 12.0] {
                    k.paint(crate::look::kit::Mat::Metal, r::RUST);
                    k.bar(v3(-8.88, 6.7, z), v3(8.88, 6.7, z), 0.11, 0.17);
                    for x in [-4.5, 4.5] {
                        r::bulb(&mut k, v3(x, 6.62, z), 2.3);
                    }
                }
                for (i, z) in [-13.0, -3.0, 8.0, 13.0].into_iter().enumerate() {
                    k.within(Affine3A::from_translation(v3(if i % 2 == 0 { 6.5 } else { -6.5 }, 0.0, z)), |k| r::gear(k, [1, 5, 2, 4][i], 81 + i as i32));
                }
                r::machine_shop(&mut k);
                for (i, (u, w, yaw)) in [(-34.0f32, -31.0f32, 0.0f32), (-27.4, -31.0, 0.0)].into_iter().enumerate() {
                    k.thing(format!("office {i}"), Kind::Stands, &["office"]);
                    let p = v(u, w, g.at(u - OUT, w));
                    parts::cabin_box(&mut k, p, yaw, [[0.46, 0.50, 0.50], [0.52, 0.42, 0.28]][i], true);
                }
            }
            8 => {
                k.thing("mole", Kind::Stands, &["armour", "light"]);
                k.place(Vec3::ZERO, 0.0);
                breakwater(&mut k, &g);
                k.thing("light", Kind::Stands, &["mole", "armour"]);
                let (a, b) = (vec2(MOLE[3].0, MOLE[3].1), vec2(MOLE[4].0, MOLE[4].1));
                let d = b - a;
                k.place(v3(b.x, 0.9, b.y), (-d.y).atan2(d.x));
                r::beacon(&mut k, -1.6);
            }
            _ => {
                for (i, (u, w, s)) in MASTS.into_iter().enumerate() {
                    k.thing(format!("mast {i}"), Kind::Stands, &[]);
                    on(&mut k, u, w, -s * FRAC_PI_2);
                    r::lights(&mut k, 13.0);
                }
                for (i, u) in [-66.0f32, -40.0, -14.0, 12.0, 39.0, 58.0].into_iter().enumerate() {
                    k.thing(format!("quay lamp {i}"), Kind::Stands, &["quay"]);
                    on(&mut k, u, 74.2, FRAC_PI_2);
                    r::quay_lamp(&mut k);
                }
                for (i, &(what, u, w, yaw)) in GEAR.iter().enumerate() {
                    k.thing(format!("gear {i}"), Kind::Stands, &[]);
                    on(&mut k, u, w, yaw);
                    r::gear(&mut k, what, 60 + i as i32);
                }
                k.thing("screw", Kind::Stands, &[]);
                on(&mut k, -8.0, -32.5, 0.0);
                let f = k.at * Affine3A::from_translation(v3(0.0, 0.42, 0.0)) * Affine3A::from_rotation_x(-FRAC_PI_2);
                k.at = f;
                r::screw(&mut k, 1.7);
                for i in 0..9 {
                    let c = |c: i32| dice(i, 700 + c);
                    let (u, w) = [(-46.0, 31.0), (-45.2, 31.7), (-46.2, 32.4), (19.0, 22.9), (19.8, 23.4), (-39.5, -26.5), (-40.4, -26.2), (48.5, -24.0), (-52.0, -20.6)][i as usize];
                    k.thing(format!("barrel {i}"), Kind::Stands, &[]);
                    on(&mut k, u, w, TAU * c(1));
                    parts::prop(&mut k, "barrel", Affine3A::from_scale(Vec3::splat(0.98)), [[0.55, 0.30, 0.20], [0.30, 0.42, 0.50], [0.60, 0.58, 0.52]][i as usize % 3]);
                }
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

/// A way of concrete on a bank of stones, larger ones where the waves break.
fn breakwater(k: &mut Kit, g: &Ground) {
    let line = mole();
    for (i, w) in line.windows(2).enumerate() {
        let d = w[1] - w[0];
        let l = d.length();
        let n = (l / 5.0).round() as i32;
        k.place(v3(w[0].x, 0.0, w[0].y), (-d.y).atan2(d.x));
        for j in 0..n {
            let q = |c: i32| dice(i as i32 * 40 + j, 800 + c);
            if i == 0 && j < 2 {
                continue;
            }
            k.paint(crate::look::kit::Mat::Concrete, iron::tone([0.50, 0.485, 0.455], 0.85 + 0.25 * q(1)));
            let (a, b) = (l * j as f32 / n as f32, l * (j + 1) as f32 / n as f32);
            k.block(v3(a + 0.02, 0.1, -1.3), v3(b - 0.02 - if i < 3 && j == n - 1 { 0.75 } else { 0.0 }, 1.30 + 0.07 * q(2), 1.3), 0.05);
        }
    }
    // The two shoulders share the mitre at each bend. Carry the same courses
    // around the foot of the light with finer stones on the last reach.
    k.thing("armour", Kind::Stands, &[]);
    k.place(Vec3::ZERO, 0.0);
    let dir = |i: usize| (line[i + 1] - line[i]).normalize();
    let normal = |i: usize| {
        let a = dir(i.saturating_sub(1)).perp();
        let b = dir(i.min(line.len() - 2)).perp();
        (a + b) / (1.0 + a.dot(b))
    };
    let mut bank = Vec::new();
    for (i, w) in line.windows(2).enumerate() {
        let n = (w[0].distance(w[1]) / if i == 3 { 1.3 } else { 1.7 }).round() as usize;
        for j in 0..n {
            if i == 0 && j < 4 { continue; }
            let t = j as f32 / n as f32;
            bank.push((w[0].lerp(w[1], t), normal(i).lerp(normal(i + 1), t)));
        }
    }
    let mut edge = bank.clone();
    for i in 0..=10 {
        let t = PI * i as f32 / 10.0;
        edge.push((line[4], normal(4) * t.cos() + dir(3) * t.sin()));
    }
    edge.extend(bank.iter().rev().map(|&(p, d)| (p, -d)));
    let mut prev: Option<[Vec3; 4]> = None;
    for (i, (p, d)) in edge.into_iter().enumerate() {
        let row = [0, 1, 2, 3].map(|j| {
            let rand = |n| dice(i as i32 * 7 + j, 830 + n) - 0.5;
            let foot = smooth(7.0, 0.0, p.distance(line[4]));
            let r = mix(1.31 + 1.3 * j as f32, 2.60 + 1.06 * j as f32, foot);
            // (laid in bond: every other course half a stone on)
            let along = if j % 2 == 1 { 0.62 } else { 0.0 } + 0.85 * rand(2);
            let q = p + d * (r + if j == 0 { 0.0 } else { 0.62 * rand(1) }) + d.perp() * along;
            let y = g.at(q.x, q.y).max(0.83 - 0.40 * j as f32) - 0.08;
            v3(q.x, y, q.y)
        });
        if let Some(last) = prev {
            for j in 0..3 {
                r::riprap(k, [last[j], row[j], row[j + 1], last[j + 1]], (i * 3 + j) as i32);
            }
        }
        prev = Some(row);
    }
}

/// From gate to gate, on the map: no tree stands there.
fn lines() -> &'static [Vec<Vec2>] {
    static L: std::sync::OnceLock<Vec<Vec<Vec2>>> = std::sync::OnceLock::new();
    L.get_or_init(|| {
        let f = |l: &[(f32, f32)]| l.iter().map(|p| at(p.0, p.1)).collect::<Vec<_>>();
        vec![f(&[(-40.0, 26.0), (-96.0, 26.0), (-112.0, 10.0), (-112.0, -16.0), (-98.0, -32.0), (-40.0, -32.0)]), f(&[(-112.0, 26.0), (-96.0, 26.0)]), f(&[(-112.0, -32.0), (-96.0, -32.0)]), f(&[(-60.0, 58.0), (-100.0, 50.0), (-112.0, 30.0)])]
    })
}

/// Birches and willows at the edge of the yard and behind the sheds.
fn planted(k: &mut Kit, g: &Ground) {
    k.end();
    let full = boxes(k);
    k.thing("trees of the yard", Kind::Grows, &[]);
    let mut done: Vec<(Vec2, f32)> = Vec::new();
    for i in 0..900 {
        let d = |c: i32| dice(i, 860 + c);
        let p = vec2(mix(-196.0, -100.0, d(1)), mix(-96.0, 112.0, d(2)));
        let q = uw(p);
        let e = fill(q);
        let thick = n2(p, 13.0, 66.0) + 0.5 * n2(p, 4.0, 67.0);
        if e < -9.0 || q.x > -66.0 && e < 2.0 || thick < 0.05 && d(3) < 0.8 {
            continue;
        }
        let h = if d(4) < 0.25 { mix(5.0, 10.0, d(5)) } else { mix(0.8, 3.2, d(5) * d(5)) };
        let foot = v3(p.x, g.at(p.x, p.y), p.y);
        let bad = lines().iter().any(|l| off_line(l, p) < 3.4 + 0.18 * h) || ways().iter().any(|l| off_line(l, p) < 3.6 + 0.1 * h);
        if bad || foot.y < 0.5 || !free(&full, foot, 0.6 + h * 0.2, h) || done.iter().any(|q| q.0.distance(p) < 0.6 + 0.17 * (h + q.1)) {
            continue;
        }
        done.push((p, h));
        tree(k, foot, h, 30000 + i, false);
    }
}

/// Weeds in the joints, along walls and where nobody walks; crumbs of stone.
fn weeds(k: &mut Kit, g: &Ground, lo: Vec2, side: f32, full: &Boxes) {
    const E: f32 = 0.62;
    if fill(uw(lo + side * 0.5)) > side {
        return;
    }
    let n = (side / E).round() as i32;
    let e = side / n as f32;
    let (i0, j0) = ((lo.x / e).round() as i32, (lo.y / e).round() as i32);
    for j in j0..j0 + n {
        for i in i0..i0 + n {
            let s = j.wrapping_mul(4099) + i;
            let d = |c: i32| dice(s, c);
            let mut p = vec2((i as f32 + d(61)) * e, (j as f32 + d(62)) * e);
            if k.v.len() > 62_000 {
                return;
            }
            let mut q = uw(p);
            if fill(q) > -1.5 || dock(q) < 0.1 || slip(q) < 0.1 || pool(q) < 1.3 || off(q, PAD, 6.0, 4.0) < 0.0 {
                continue;
            }
            let hard = paved(q) < -0.6;
            if hard && d(74) < 0.35 {
                // into the joint
                let c = (q / 6.0).round() * 6.0;
                if (c.x - q.x).abs() < 0.7 {
                    p.x += c.x - q.x;
                } else if (c.y - q.y).abs() < 0.7 {
                    p.y += c.y - q.y;
                }
                q = uw(p);
            }
            let foot = v3(p.x, g.at(p.x, p.y), p.y);
            let Some(o) = own(p) else { continue };
            let j = (q / 6.0 - (q / 6.0).round()).abs();
            let seam = hard && j.x.min(j.y) < 0.012;
            let grass = o.kind == GRASS && !o.short;
            let wall = d(63) < 0.8 && !free(full, foot, 0.70, 0.4);
            let patch = 0.5 + 0.5 * n2(p, 5.0, 77.0) + 0.2 * n2(p, 1.7, 78.0);
            let many = if wall { 0.45 } else if grass { 0.55 } else if seam { 0.55 * patch } else if hard { 0.004 } else { 0.02 + 0.16 * smooth(0.55, 1.0, patch) };
            if d(64) > many {
                if !grass && d(65) < if hard { 0.02 } else { 0.10 * patch } && free(full, foot, 0.04, 0.2) {
                    parts::stone(k, foot, 0.02 + 0.10 * d(67).powi(4), s, [0.52, 0.50, 0.46]);
                }
                continue;
            }
            if !free(full, foot, 0.10, 0.4) {
                continue;
            }
            let t = 0.80 + 0.35 * d(69);
            let dry = 0.8 * d(68);
            let tint = [mix(0.50, 0.95, dry) * t, mix(0.60, 0.76, dry) * t, mix(0.40, 0.55, dry) * t];
            let z = (0.55 + 0.7 * d(70)) * if wall { 1.4 } else if seam { 0.6 } else { 1.0 };
            if d(72) < 0.35 {
                parts::herb(k, foot, (0.46 * z, 0.60 * z), [8, 9, 10, 15, 12][(d(73) * 4.99) as usize], s, g.slope(p.x, p.y), tint);
            } else {
                parts::tussock(k, foot, (0.22 * z, 0.38 * z), 9, s, g.slope(p.x, p.y), tint);
            }
        }
    }
}

/// What the courses pass, see route.rs.
#[cfg(test)]
pub fn routes(_: &dyn Fn(f32, f32) -> f32) -> (Vec<super::route::Route>, f32, Option<f32>, &'static str) {
    // over the yard, and at a height over the lake
    let p = |u: f32, w: f32, h: f32| v(u, w, TOP + h);
    let a = |u: f32, w: f32, y: f32| v(u, w, y);
    let run = |l: &[&[Vec3]]| std::iter::once(p(START.0, START.1, 3.0)).chain(l.iter().flat_map(|l| l.iter().copied())).collect::<Vec<_>>();
    let back = |l: &[Vec3]| l.iter().rev().copied().collect::<Vec<_>>();
    // westwards through the shed, and on through the hall eastwards
    let shed = [p(-40.0, 26.0, 3.4), p(-52.0, 26.0, 3.0), p(-70.0, 26.0, 3.0), p(-90.0, 26.0, 3.0)];
    let west = [p(-107.0, 14.0, 4.4), p(-107.0, -18.0, 4.4)];
    let hall = [p(-93.0, -32.0, 2.8), p(-72.0, -32.0, 2.8), p(-51.0, -32.0, 2.8)];
    // through the ship: into the gap, the fore hold, up out of its hatch
    let hatch = [p(CRANE, 25.0, 5.0), a(13.0, 6.0, 2.4), a(-3.5, 0.0, 1.1), a(-13.0, 0.0, 7.4), a(-33.0, -9.0, 9.4)];
    // across the ship from the south
    let across = [p(30.5, 26.0, 5.4), a(30.5, 8.0, 1.5), a(30.5, -8.0, 1.5), p(30.5, -26.0, 5.4)];
    let ring = [p(26.0, 42.0, 5.0), p(13.4, 42.0, 5.0), p(-1.4, 42.0, 5.0), p(-14.0, 42.0, 5.0)];
    let gap = [p(CRANE, 27.0, 4.9), a(CRANE, 9.0, 4.0), a(CRANE, -9.0, 4.0), p(CRANE, -27.0, 4.9)];
    let light = |r: f32, y: f32, n: usize| (0..n).map(|i| { let t = 2.6 - FRAC_PI_2 * i as f32; a(MOLE[4].0 + OUT + r * t.cos(), MOLE[4].1 + r * t.sin(), y) }).collect::<Vec<_>>();
    let out = [a(76.0, 10.0, 4.0), a(100.0, 0.0, 4.4)];
    let home = [a(122.0, -70.0, 5.0), a(98.0, -58.0, 4.6), a(76.0, -48.0, 4.4)];
    let list: Vec<(&str, Vec<Vec3>)> = vec![
        ("SplitHull", run(&[&[p(-20.0, 62.0, 4.0), p(-44.0, 38.0, 3.8)], &shed[1..], &west, &hall, &[p(-34.0, -21.0, 4.4), p(26.0, -39.0, 5.4), p(30.5, -25.0, 4.2)], &back(&across)[1..], &[p(24.0, 34.0, 5.4), p(14.0, 30.0, 5.6)], &hatch[1..], &[p(-46.0, -4.0, 6.0), p(-46.0, 16.0, 5.0), p(-30.0, 36.0, 5.0)], &back(&ring)[..3]])),
        ("OutToTheLight", run(&[&[p(-14.0, 54.0, 4.4)], &back(&ring), &[p(44.0, 38.0, 4.6), a(68.0, 24.0, 4.4)], &out[1..], &light(15.0, 6.0, 4), &home[1..], &[p(48.0, -36.0, 5.0)], &back(&across)[1..], &[p(44.0, 40.0, 5.0), p(48.0, 58.0, 4.6)]])),
        ("PlateShopTour", run(&[&[p(-20.0, 60.0, 4.0), p(-50.0, 52.0, 4.6), p(-84.0, 50.0, 4.8), p(-104.0, 40.0, 4.6)], &back(&shed), &[p(-28.0, 38.0, 4.6), p(-14.0, 42.0, 5.0)], &back(&ring)[1..], &[p(40.0, 32.0, 5.0)], &gap, &[p(-6.0, -30.0, 5.4), p(-30.0, -23.0, 5.4)], &back(&hall), &west[1..], &[p(-106.0, 30.0, 4.6), p(-94.0, 50.0, 4.8), p(-60.0, 52.0, 4.6), p(-26.0, 56.0, 4.2)]])),
        ("GraveyardShift", run(&[&[p(-26.0, 58.0, 4.4), p(-36.0, 40.0, 5.0), p(-30.0, 24.0, 6.6), a(-20.0, 12.0, 9.0), a(4.0, 12.0, 12.4), a(24.0, 12.0, 12.4), a(48.0, 13.0, 9.0), a(72.0, 4.0, 5.0), a(76.0, -26.0, 4.6)], &back(&across), &[p(24.0, 34.0, 5.2)], &ring[1..], &[p(-34.0, 40.0, 4.6)], &shed[1..], &west, &hall, &[p(-34.0, -22.0, 5.0), p(-46.0, 0.0, 5.0), p(-22.0, 54.0, 4.4)]])),
        ("KeelHaul", run(&[&[p(24.0, 58.0, 4.4), p(31.0, 44.0, 5.0)], &across, &[p(44.0, -36.0, 6.0), a(72.0, -28.0, 5.0), a(76.0, 0.0, 4.6), a(72.0, 28.0, 4.6), p(46.0, 40.0, 4.6), p(40.0, 58.0, 4.4)]])),
        ("HatchHopper", run(&[&[p(20.0, 58.0, 4.4), p(26.0, 40.0, 5.0)], &hatch, &[p(-46.0, -2.0, 7.0), p(-46.0, 20.0, 5.0), p(-34.0, 44.0, 4.6), p(-18.0, 58.0, 4.2)]])),
        ("ThroughTheRing", run(&[&[p(-18.0, 58.0, 4.4)], &back(&ring), &[p(44.0, 40.0, 5.0), p(46.0, 56.0, 4.6), p(28.0, 60.0, 4.4), p(4.0, 58.0, 4.4), p(-18.0, 56.0, 4.4)]])),
        ("ShedLight", run(&[&[p(-20.0, 60.0, 4.0), p(-38.0, 44.0, 4.2)], &shed, &[p(-107.0, 38.0, 4.6), p(-90.0, 51.0, 4.8), p(-60.0, 52.0, 4.6)]])),
        ("BrickAndIron", run(&[&[p(-22.0, 56.0, 4.6), p(-39.0, 45.0, 4.6), p(-43.0, 12.0, 4.6), p(-43.0, -14.0, 4.6)], &back(&hall), &back(&west), &back(&shed), &[p(-30.0, 40.0, 4.4)]])),
        ("UnderTheCrane", run(&[&[p(18.0, 57.0, 4.4), p(22.0, 40.0, 5.4)], &gap, &[p(28.0, -30.0, 6.0), p(48.0, -20.0, 7.0), a(70.0, 0.0, 6.0), a(70.0, 26.0, 5.0), p(48.0, 42.0, 4.6), p(40.0, 57.0, 4.4)]])),
        ("BeaconBound", run(&[&[p(28.0, 58.0, 4.4), p(48.0, 48.0, 4.4), a(70.0, 26.0, 4.2)], &out[1..], &light(14.0, 5.6, 4), &home])),
        ("LeewardLine", run(&[&[p(40.0, 58.0, 4.4), a(72.0, 44.0, 3.4), a(76.0, 18.0, 3.4), a(76.0, -10.0, 3.4), a(77.0, -36.0, 3.4), a(74.0, -66.0, 3.4), a(48.0, -76.0, 3.6), a(20.0, -76.0, 3.6), a(-10.0, -74.0, 4.4), p(-26.0, -52.0, 4.6)]])),
        ("RiveterRow", run(&[&[p(-18.0, 58.0, 4.4), p(-32.0, 44.0, 4.4), p(-28.0, 26.0, 5.4), p(-10.0, 24.0, 6.4), p(6.0, 28.5, 5.6), p(28.0, 26.0, 5.4), p(46.0, 32.0, 4.8), p(48.0, 52.0, 4.6), p(30.0, 60.0, 4.4)]])),
        ("TugboatTwist", run(&[&[p(28.0, 58.0, 4.4), p(48.0, 44.0, 4.6), a(72.0, 22.0, 4.6), a(76.0, -8.0, 4.6), a(76.0, -36.0, 4.4), p(56.0, -48.0, 3.8), p(32.0, -38.5, 6.0), p(8.0, -38.0, 5.6), p(-18.0, -36.0, 5.0), p(-34.0, -22.0, 4.8)]])),
        ("BowAndStern", run(&[&[p(-22.0, 56.0, 4.6), p(-38.0, 38.0, 5.6), p(-46.0, 14.0, 6.4), p(-44.0, -10.0, 7.0), a(-24.0, -13.0, 9.6), a(0.0, -13.0, 11.4), a(24.0, -13.0, 12.0), a(48.0, -12.0, 9.0), a(70.0, 0.0, 6.0), a(68.0, 26.0, 5.0), p(46.0, 44.0, 4.6)]])),
        ("CaissonHop", run(&[&[p(28.0, 58.0, 4.4), p(46.0, 44.0, 4.8), p(48.0, 26.0, 5.0), a(66.0, 10.0, 5.0), a(76.0, -8.0, 4.6), a(74.0, -30.0, 4.4), p(50.0, -34.0, 5.0), p(24.0, -30.0, 6.0), p(-2.0, -25.0, 6.0), p(-24.0, -26.0, 5.6)]])),
    ];
    (list, 13.0, None, "src/places/dock_courses.in")
}

#[test]
#[ignore]
fn bake_dock() {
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
    let open = vec![
        // along the fore hold, across the aft one, the new piece, shed, hall, below the crane
        (v(10.0, 0.0, 0.4), v(-16.0, 0.0, 0.4)),
        (v(30.5, 12.0, 1.8), v(30.5, -12.0, 1.8)),
        (v(16.0, 0.0, 0.4), v(39.0, 0.0, 0.4)),
        (v(20.0, RING.1, TOP + 5.0), v(-8.0, RING.1, TOP + 5.0)),
        (v(-46.0, SHED.1, TOP + 3.0), v(-94.0, SHED.1, TOP + 3.0)),
        (v(-50.0, HALL.1, TOP + 2.8), v(-94.0, HALL.1, TOP + 2.8)),
        (v(CRANE, 26.0, TOP + 5.0), v(CRANE, 12.0, TOP + 5.0)),
        (v(-9.0, 0.0, 1.0), v(-9.0, 0.0, 12.0)),
        // Down alongside the ship, below the timber shores, then across the dry floor.
        (v(-23.0, 9.3, -3.8), v(44.0, 9.3, -3.8)),
        (v(-23.0, -9.3, -3.8), v(44.0, -9.3, -3.8)),
        (v(CRANE, -10.0, -3.8), v(CRANE, 10.0, -3.8)),
        (v(PAD.0, PAD.1, TOP + 0.9), v(START.0, START.1, TOP + 3.0)),
    ];
    (open, vec![v(-25.0, 0.0, 0.0), v(47.0, 0.0, 1.0), v(-20.0, 26.0, TOP - 3.0),
        v(25.0, 6.95, 1.3), v(36.0, -6.95, 1.3), v(-8.0, 5.0, r::DECK - 0.05),
        v(CRANE, 0.0, r::FLOOR - 0.2), v(r::GATE + 1.6, 2.0, -1.0)])
}

/// Sweep through each cut and just outside it. The lake must stop at the caisson.
#[test]
fn ship_openings() {
    let (_, _, marks, pad, _) = enter(NAME);
    assert!(solid::stop_at(pad, pad + Vec3::Y * 12.0).is_none());
    for side in [-2.0, 0.0, 2.0] {
        let a = pad + Vec3::Y * 0.8 + Vec3::Z * side;
        let b = v(START.0, START.1 + side, TOP + 3.0);
        assert!(solid::stop_at(a, b).is_none(), "blocked climb from {a}");
    }
    let lake = water_rects(&marks);
    assert_eq!(lake.len(), 3);
    assert!(crate::water_surface(&lake, v(r::GATE - 0.1, 0.0, r::FLOOR)).is_none());
    assert_eq!(crate::water_surface(&lake, v(r::GATE + 4.0, 0.0, -0.1)), Some(0.0));
    // Between the vertical stiffeners, so only the floor can stop the sweep.
    for z in [-8.0, 0.6, 8.0] {
        let p = v(r::GATE + 0.68, z, r::FLOOR + 0.3);
        let hit = solid::stop_at(p, p - Vec3::Y * 0.5).expect("gap at the gate sill");
        assert!((hit.y - r::FLOOR).abs() < 0.05, "uneven sill at {hit}");
    }
    let (open, shut) = probes();
    for (a, b) in open {
        assert!(solid::stop_at(a, b).is_none(), "{a} to {b}");
        let n = (a.distance(b) * 4.0).ceil() as usize;
        for i in 0..=n {
            let p = a.lerp(b, i as f32 / n as f32);
            assert!(!solid::is_solid(p) && solid::push_out(p, 0.6).is_none(), "blocked at {p}");
        }
    }
    for p in shut {
        assert!(solid::is_solid(p), "hole at {p}");
    }
    for z in [-1.0, 1.0] {
        for x in [25.5, 26.5, 30.5, 34.5, 35.5] {
            for y in [-2.0, 0.5, 3.0] {
                let hit = solid::stop_at(v(x, z * 9.0, y), v(x, 0.0, y));
                assert_eq!(hit.is_none(), x > 26.0 && x < 35.0, "door {x}, {y}, {z}");
            }
        }
        for x in [-15.5, -14.5, -9.0, -3.5, -2.5] {
            for w in [3.8, 4.6] {
                let hit = solid::stop_at(v(x, z * w, 6.0), v(x, z * w, 1.0));
                assert_eq!(hit.is_none(), x > -15.0 && x < -3.0 && w < 4.2, "hatch {x}, {z}, {w}");
            }
        }
    }
    leave();
}
