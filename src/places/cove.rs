//! A harbour town in a cove below steep hills: real ground, houses, streets
//! and railway out of open survey data (tools/look_land.py, tools/look_town.py,
//! docs/LOOK.md). What stands in the harbour, the vaults of the great wall and
//! all that is small is made up.
use super::scape::*;
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use crate::look::harbor::{self, Bay};
use crate::look::kit::{v3, Kind, Kit, Mat as M};
use crate::look::parts::{self, dice};
use crate::look::town::{self, Hold, Town};
use crate::look::{Ground, Scene, ASPHALT, CLIFF, GRASS, GRAVEL, HARBOR};
use macroquad::math::Affine3A;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::OnceLock;

const NAME: &str = "CoveTown";
pub const COURSES: &[Course] = &include!("cove_courses.in");

const PAD: (f32, f32) = (-101.0, 34.0);
const HEADING: Vec2 = vec2(0.94, -0.34);
/// The wall that carries the railway, from the far end to the bridge: where
/// the ground behind it ends, how high that is, how high the town before it.
const WALL: [[f32; 4]; 17] = [[-386.0, 213.0, 20.4, 9.6], [-377.5, 198.6, 20.8, 8.5], [-360.8, 173.7, 21.3, 7.2], [-340.8, 151.3, 21.1, 5.4], [-319.6, 130.1, 21.2, 6.0], [-299.5, 107.8, 21.2, 5.8], [-278.0, 85.0, 21.1, 4.7], [-255.7, 66.8, 21.3, 4.9], [-232.4, 47.6, 21.4, 4.2], [-207.9, 30.3, 21.5, 3.2], [-184.4, 11.7, 21.7, 2.8], [-160.0, -6.3, 21.9, 3.0], [-138.9, -25.4, 22.1, 3.4], [-118.3, -47.4, 22.3, 5.0], [-98.7, -70.1, 22.7, 6.6], [-85.8, -83.1, 22.9, 10.0], [-71.0, -93.3, 22.6, 14.6]];
/// What the survey has twice.
const TWICE: [usize; 3] = [82, 504, 823];
const DEEP: f32 = 7.0;
const BAY: f32 = 10.4;
/// Pontoons: from, to, half width.
const PIERS: [((f32, f32), (f32, f32), f32); 4] = [((-11.3, -27.5), (-10.0, 53.0), 1.2), ((29.0, -22.0), (28.0, 60.8), 1.2), ((8.0, 62.2), (47.0, 62.2), 1.35), ((58.0, -34.5), (58.0, 35.0), 1.2)];
/// Edge of the quay, the water to the right of it: x, z, height.
const QUAY: [[f32; 3]; 13] = [[-32.6, -31.9, 1.9], [-22.5, -29.6, 2.0], [-12.4, -28.2, 2.0], [-2.5, -26.6, 2.0], [6.5, -25.2, 2.0], [13.4, -24.1, 2.0], [21.7, -22.4, 2.0], [29.3, -22.6, 2.0], [36.9, -24.2, 2.0], [45.4, -27.9, 2.0], [52.5, -32.2, 2.1], [59.2, -35.8, 2.3], [75.6, -42.2, 2.4]];

fn pts(l: &[(f32, f32)]) -> Vec<Vec2> {
    l.iter().map(|p| vec2(p.0, p.1)).collect()
}

/// What the ground is made of, every metre: 0 as it grows, 1 street,
/// 2 paved, 3 beach, 4 ballast.
fn made_of(p: Vec2) -> u8 {
    static USE: OnceLock<Relief> = OnceLock::new();
    let r = USE.get_or_init(|| Relief::load(&format!("{NAME}_use")));
    let i = |v: f32, n: usize| ((v / r.cell).round().max(0.0) as usize).min(n - 1);
    r.h.get(i(p.y - r.z0, r.d) * r.w + i(p.x - r.x0, r.w)).map_or(0, |h| h.round() as u8)
}

/// The great wall without corners.
fn wall() -> &'static [[f32; 4]] {
    static W: OnceLock<Vec<[f32; 4]>> = OnceLock::new();
    W.get_or_init(|| {
        let mut l = WALL.to_vec();
        for _ in 0..3 {
            let mut m = vec![l[0]];
            m.extend(l.windows(2).flat_map(|w| [0.25f32, 0.75].map(|t| std::array::from_fn(|k| mix(w[0][k], w[1][k], t)))));
            m.push(l[l.len() - 1]);
            l = m;
        }
        l
    })
}

/// How far before the edge of the great wall, how far along it, and how high
/// the town is there. Behind it the first is negative.
fn before(p: Vec2) -> Option<(f32, f32, f32)> {
    if p.x < -400.0 || p.x > -60.0 || p.y < -105.0 || p.y > 226.0 {
        return None;
    }
    let (mut best, mut s) = ((f32::MAX, 0.0, 0.0, 0.0), 0.0);
    for w in wall().windows(2) {
        let (a, b) = (vec2(w[0][0], w[0][1]), vec2(w[1][0], w[1][1]));
        let d = b - a;
        let l = d.length();
        let t = (p - a).dot(d) / (l * l);
        let q = a + d * t.clamp(0.0, 1.0);
        let e = p.distance(q);
        if e < best.0 {
            best = (e, d.perp_dot(p - a) / l, s + l * t.clamp(0.0, 1.0), mix(w[0][3], w[1][3], t.clamp(0.0, 1.0)));
        }
        s += l;
    }
    (best.0 < 12.0).then_some((best.1, best.2, best.3))
}

/// At so many metres along the great wall: its edge, top, foot.
fn along(s: f32) -> [f32; 4] {
    let mut left = s;
    for w in wall().windows(2) {
        let l = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if left <= l {
            return std::array::from_fn(|k| mix(w[0][k], w[1][k], left / l));
        }
        left -= l;
    }
    wall()[wall().len() - 1]
}

fn long() -> f32 {
    wall().windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum()
}

/// Half the width of a bridge and its line.
fn decks() -> &'static [(f32, Vec<Vec3>)] {
    static D: OnceLock<Vec<(f32, Vec<Vec3>)>> = OnceLock::new();
    D.get_or_init(|| town::read(&data(NAME).j).decks.into_iter().map(|d| (d.0, d.2)).collect())
}

/// No higher than this: the ground before the great wall and in its vaults,
/// and under a bridge.
fn cap(p: Vec2) -> f32 {
    for (w, l) in decks() {
        if l.iter().all(|q| (q.x - p.x).abs().max((q.z - p.y).abs()) > 9.0) {
            continue;
        }
        for (i, q) in l.windows(2).enumerate() {
            let (a, d) = (vec2(q[0].x, q[0].z), vec2(q[1].x - q[0].x, q[1].z - q[0].z));
            let t = (p - a).dot(d) / d.length_squared();
            let ends = (if i == 0 { 0.3 } else { 0.0 }, if i + 2 == l.len() { 0.7 } else { 1.0 });
            if t > ends.0 && t < ends.1 && (p - a).perp_dot(d).abs() / d.length() < w + 0.5 {
                return mix(q[0].y, q[1].y, t) - 0.25;
            }
        }
    }
    match before(p) {
        Some((o, s, foot)) if s > 0.5 && s < long() - 0.5 && o > -DEEP - 0.4 && o < 5.0 => foot + (o - 3.0).max(0.0) * 1.2,
        _ => f32::MAX,
    }
}

/// How much of it is of one kind around a place, so edges are soft and uneven.
fn edge(p: Vec2, of: fn(u8) -> f32) -> f32 {
    let w = vec2(noise2(p.x / 2.3, p.y / 2.3, 35.0), noise2(p.x / 2.3, p.y / 2.3, 36.0)) * 1.1;
    [(0.0, 0.0), (1.1, 0.4), (-0.4, 1.1), (-1.1, -0.4), (0.4, -1.1)].iter().map(|q| of(made_of(p + w + vec2(q.0, q.1)))).sum::<f32>() * 0.2
}

/// Dry slopes: straw, thorny green, earth and stones.
fn slopes(c: [f32; 3], steep: f32, p: Vec2) -> (u8, f32) {
    match made_of(p) {
        1 | 2 => (ASPHALT, edge(p, |k| match k { 1 => 0.97, 2 => 0.80, _ => 0.1 }) + 0.10 * noise2(p.x / 3.0, p.y / 3.0, 31.0)),
        // (squares of one second material meet without a seam)
        3 => (ASPHALT, edge(p, |k| match k { 1 | 2 => 0.8, _ => 0.1 })),
        4 => (GRAVEL, 0.97),
        _ => {
            let green = c[1] - (c[0] + c[2]) * 0.5;
            let patch = noise2(p.x / 9.0, p.y / 9.0, 33.0) * 0.5 + 0.5;
            if steep > 1.5 {
                (CLIFF, 1.0)
            } else if green + 9.0 * patch > 5.0 {
                (GRASS, (0.45 + 0.05 * green + 0.4 * patch).clamp(0.0, 0.95))
            } else {
                (GRAVEL, 0.25 + 0.5 * patch)
            }
        }
    }
}

/// Nothing grows on what is paved.
fn own(p: Vec2) -> Option<Own> {
    let kind = made_of(p);
    let n = |s: f32, k: f32| noise2(p.x / s, p.y / s, k);
    let own = |kind: u8, col: [f32; 3], much: f32| Some(Own { kind, share: 0.0, col, much, short: true });
    match kind {
        0 => None,
        1 | 2 => {
            // worn asphalt, mended with fresher one; dust gathers at the edges
            let mid = [(0.9, 0.0), (-0.9, 0.0), (0.0, 0.9), (0.0, -0.9)].iter().filter(|o| made_of(p + vec2(o.0, o.1)) == kind).count() as f32 / 4.0;
            let v = 1.0 + 0.10 * n(5.0, 61.0) + 0.07 * n(1.3, 62.0);
            let fresh = n(6.5, 63.0) > 0.42;
            let base = if kind == 1 { if fresh { [82.0, 82.0, 83.0] } else { [112.0, 110.0, 106.0] } } else { [142.0, 136.0, 125.0] };
            let dust = (1.0 - mid) * (0.7 + 0.4 * n(1.1, 64.0));
            own(ASPHALT, [0, 1, 2].map(|k| mix(base[k] * v, [160.0, 146.0, 122.0][k], dust.clamp(0.0, 1.0))), 0.5)
        }
        // lighter and darker stones in bands the storms left
        3 => { let v = 1.0 + 0.10 * n(1.9, 65.0) + 0.12 * n(7.0, 66.0); own(GRAVEL, [158.0 * v, 148.0 * v, 130.0 * v], 0.4) }
        _ => own(GRAVEL, [0.0; 3], 0.0),
    }
}

/// Rock faces are rough only where nobody built.
fn rough(p: Vec2) -> f32 {
    let near = [(0.0, 0.0), (5.0, 0.0), (-5.0, 0.0), (0.0, 5.0), (0.0, -5.0), (9.0, 9.0), (-9.0, 9.0), (9.0, -9.0), (-9.0, -9.0)];
    if near.iter().all(|q| made_of(p + vec2(q.0, q.1)) == 0) { 1.0 } else { 0.0 }
}

fn spec() -> Spec {
    Spec {
        name: NAME,
        style: &HARBOR,
        sheet: 1,
        flats: vec![],
        ways: vec![],
        crags: 0.8,
        crag_at: rough,
        treads: 0.0,
        pools: vec![],
        rubble: vec![],
        clear: vec![[PAD.0, PAD.1, 9.0]],
        stones: (0.10, [0.50, 0.46, 0.40]),
        kind: slopes,
        own,
        dig: |_| 0.0,
        cap,
        firs: 0.0,
        grass: true,
        sharp: (v3(-205.0, -5.0, -95.0), v3(35.0, 40.0, 130.0)),
        around: [[0.17, 0.20, 0.12], [0.36, 0.32, 0.22], [0.42, 0.38, 0.32]],
        bare: 900.0,
        lakes: vec![[0.0, -14400.0, -14400.0, 14400.0, 14400.0]],
    }
}

pub(super) fn plan() -> Plan {
    let water = vec![(v3(0.0, -0.5, 0.0), v3(2.0 * HALF, 1.0, 2.0 * HALF), Color::new(0.03, 0.20, 0.27, 1.0))];
    super::scape::plan(make(), water, (vec2(PAD.0, PAD.1), HEADING))
}

/// Corners and triangles of all of it, a little more than there are.
const ROOM: (usize, usize) = (3_920_000, 2_260_000);

pub(super) fn make() -> (Vec<f32>, Scene) {
    let mut d = data(NAME);
    let mut s = spec();
    let g = ground(&mut d, &mut s);
    let t = town::read(&d.j);
    let up = |x: f32, z: f32| g.at(x, z);
    let jobs: Vec<usize> = (0..16).collect();
    let mut kit = Kit::new().gather(ROOM, &jobs, |job| {
        let mut k = Kit::new();
        match job {
            0 => {
                great_wall(&mut k, &t);
                bridges(&mut k, &t, &up);
            }
            1 => holds(&mut k, &t, &up),
            2 => mole(&mut k, &up),
            3 => boats(&mut k),
            4 => railway(&mut k, &t, &up),
            _ => {
                for (i, h) in t.homes.iter().enumerate().filter(|(i, _)| i % 11 == job - 5 && !TWICE.contains(i)) {
                    k.thing(format!("house {i}"), Kind::Stands, &["house", "hold", "great wall", "bridge"]);
                    let near = h.real.at.distance(v3(-90.0, 8.0, 40.0)) < 235.0;
                    town::build(&mut k, h, &up, i as i32, near);
                }
            }
        }
        k
    });
    kit.sheet = 1;
    kit.end();
    streets(&mut kit, &t, &g);
    prints(&mut kit, &g);
    woods(&mut kit, ROOM, &g, &d, &s);
    kit.end();
    scene(kit, g, &s)
}

/// Bays of the great wall with vaults where no house stands before them.
fn vaults(t: &Town) -> Vec<(f32, Bay)> {
    let n = (long() / BAY) as usize;
    let l = long() / n as f32;
    (0..n).map(|i| {
        let s = l * i as f32;
        let free = [0.1f32, 0.5, 0.9].iter().all(|e| {
            let (a, b) = (along(s + l * e), along(s + l * (e + 0.02)));
            let d = vec2(b[0] - a[0], b[1] - a[1]).normalize();
            let o = vec2(-d.y, d.x);
            [2.0f32, 4.5, 7.0].iter().all(|m| {
                let p = vec2(a[0], a[1]) + o * *m;
                t.homes.iter().all(|h| { let r = crate::look::village::reach(&h.real); (p.x - h.real.at.x).abs() > r.x + 0.4 || (p.y - h.real.at.z).abs() > r.y + 0.4 })
            })
        });
        (s, if free { Bay::Vault } else { Bay::Blind })
    }).collect()
}

fn great_wall(k: &mut Kit, t: &Town) {
    let bays = vaults(t);
    let l = long() / bays.len() as f32;
    k.thing("great wall", Kind::Stands, &["great wall", "house", "hold", "railway"]);
    // its face stands a metre before the edge
    let corner = |s: f32| {
        let (a, b, c) = (along((s - 1.0).max(0.0)), along((s + 1.0).min(long())), along(s));
        let d = vec2(b[0] - a[0], b[1] - a[1]).normalize();
        (vec2(c[0], c[1]) + vec2(-d.y, d.x) * 1.0, vec2(-d.y, d.x), c[2], c[3])
    };
    for (i, (s, kind)) in bays.iter().enumerate() {
        let (a, na, t0, f0) = corner(*s);
        let (b, nb, t1, f1) = corner(s + l);
        // seen from the town its left end is the far one
        let d = (b - a).normalize();
        let n = vec2(-d.y, d.x);
        debug_assert!(n.dot(na) > 0.9 && n.dot(nb) > 0.9);
        let len = a.distance(b);
        let yaw = (-d.y).atan2(d.x);
        k.place(v3(a.x, 0.0, a.y), yaw);
        let vault = |j: Option<usize>| j.and_then(|j| bays.get(j)).is_some_and(|b| b.1 == Bay::Vault);
        harbor::bay(k, len, [f0, f1], [t0 + 0.05, t1 + 0.05], DEEP, *kind, [vault(i.checked_sub(1)), vault(Some(i + 1))]);
        // ballast up to where the ground goes on
        k.place(Vec3::ZERO, 0.0);
        k.paint(M::Gravel, [0.25, 0.215, 0.175]);
        k.foot = -999.0;
        let p = |c: Vec2, n: Vec2, o: f32, y: f32| { let q = c - n * o; v3(q.x, y + 0.04, q.y) };
        let back = DEEP + 3.2;
        k.quad([p(a, na, 0.0, t0), p(b, nb, 0.0, t1), p(b, nb, back, t1), p(a, na, back, t0)]);
    }
}

/// (small ones between houses, and stairs that the survey calls bridges, stay away)
fn bridges(k: &mut Kit, t: &Town, up: &dyn Fn(f32, f32) -> f32) {
    for (i, (w, kind, line)) in t.decks.iter().enumerate().filter(|d| (d.1 .1 == 0 || d.0 == 3) && [0, d.1 .2.len() - 1].iter().all(|e| { let q = d.1 .2[*e]; q.y - up(q.x, q.z) < 2.0 }) && d.1 .2.iter().all(|p| p.x.abs().max(p.z.abs()) < 440.0)) {
        k.thing(format!("bridge {i}"), Kind::Stands, &["house", "hold", "great wall", "railway"]);
        harbor::bridge(k, line, *w, up, *kind != 0);
    }
}

fn holds(k: &mut Kit, t: &Town, up: &dyn Fn(f32, f32) -> f32) {
    for (i, h) in t.holds.iter().enumerate() {
        // (the great wall stands there already)
        let far = h.0.iter().filter(|c| before(c.0).is_some_and(|b| b.0 > -9.0 && b.0 < 7.5 && (c.1 > 18.0 || c.1 - c.2 > 4.0))).count() * 2 > h.0.len();
        if far {
            continue;
        }
        k.thing(format!("hold {i}"), Kind::Stands, &["hold", "house", "railway"]);
        town::hold(k, h, up, i as i32, None);
    }
    let bed = |x: f32, z: f32| [(0.0, 0.0), (3.0, 0.0), (-3.0, 0.0), (0.0, 3.0), (0.0, -3.0)].iter().map(|o| up(x + o.0, z + o.1)).fold(-2.5, f32::min) - 0.6;
    k.thing("hold quay", Kind::Stands, &["hold"]);
    let line = Hold(QUAY.iter().map(|q| (vec2(q[0], q[1]), q[2], bed(q[0], q[1]), 3.2)).collect());
    town::hold(k, &line, up, 1, Some((M::Concrete, [0.50, 0.48, 0.44], 0.12)));
    // rings and fenders on it
    k.fine(1, |k| {
        for (i, w) in QUAY.windows(2).enumerate() {
            let (a, b) = (v3(w[0][0], w[0][2], w[0][1]), v3(w[1][0], w[1][2], w[1][1]));
            let d = (b - a).normalize();
            let n = v3(-d.z, 0.0, d.x);
            for t in [0.3f32, 0.8] {
                let p = a.lerp(b, t) + n * 0.02;
                if up(p.x + n.x * 0.3, p.z + n.z * 0.3) > p.y - 1.6 {
                    continue;
                }
                k.paint(M::Rubber, [0.09, 0.09, 0.09]);
                k.cone(p - Vec3::Y * 1.5 + n * 0.12, p - Vec3::Y * 0.3 + n * 0.12, 0.11, 0.11, 8, true);
                if i % 2 == 0 {
                    // bollard
                    let q = p - n * 0.75 + Vec3::Y * 0.12;
                    k.paint(M::Metal, [0.16, 0.16, 0.17]);
                    k.wear = 0.5;
                    k.lathe(q - Vec3::Y * 0.1, Vec3::Y, &[(0.15, 0.0), (0.11, 0.12), (0.10, 0.36), (0.19, 0.42), (0.19, 0.50), (0.0, 0.55)], 12);
                }
            }
        }
    });
}

/// The mole with its light and the rocks before it.
fn mole(k: &mut Kit, up: &dyn Fn(f32, f32) -> f32) {
    let bed = |x: f32, z: f32| [(0.0, 0.0), (3.0, 0.0), (-3.0, 0.0), (0.0, 3.0), (0.0, -3.0)].iter().map(|o| up(x + o.0, z + o.1)).fold(-2.5, f32::min) - 0.6;
    k.thing("hold mole", Kind::Stands, &["hold", "boulder", "light"]);
    let l = [[73.6, -44.0, 2.6], [76.0, -36.0, 2.7], [81.0, -18.5, 2.8], [86.0, -1.0, 2.8], [89.6, 12.0, 2.8], [89.8, 24.0, 2.8], [92.0, 30.0, 2.8]];
    town::hold(k, &Hold(l.iter().map(|q| (vec2(q[0], q[1]), q[2], bed(q[0], q[1]), 2.2)).collect()), up, 2, Some((M::Concrete, [0.52, 0.50, 0.46], 0.10)));
    // a wall to the sea
    let w = [[86.0, -42.0, 2.8], [91.0, -22.0, 2.8], [96.5, 0.0, 2.8], [101.0, 12.0, 2.8], [106.0, 17.5, 2.8], [107.0, 26.0, 2.8]];
    for q in w.windows(2) {
        let (a, b) = (vec2(q[0][0], q[0][1]), vec2(q[1][0], q[1][1]));
        k.place(v3(a.x, q[0][2], a.y), { let d = b - a; (-d.y).atan2(d.x) });
        k.paint(M::Concrete, [0.54, 0.52, 0.47]);
        k.block(v3(-0.05, -1.5, -0.5), v3(a.distance(b) + 0.05, 1.15, 0.0), 0.03);
    }
    k.thing("light", Kind::Stands, &["hold", "boulder"]);
    k.place(v3(98.5, up(98.5, 25.0), 25.0), 0.0);
    harbor::light(k, [0.12, 0.38, 0.22]);
    // rocks, thrown there one on the other
    let out = pts(&[(80.0, -52.0), (89.5, -44.0), (94.5, -22.0), (100.0, -1.5), (105.0, 9.0), (110.5, 16.5), (111.0, 28.0), (104.0, 35.5), (94.0, 35.0)]);
    for (i, p) in resample(&out, 1.55).into_iter().enumerate() {
        for row in 0..4 {
            let i = i as i32 * 4 + row;
            let d = |c: i32| dice(9100 + i, c);
            let e = 0.95 + 0.75 * d(1);
            let mid = vec2(98.0, 20.0 - (20.0 - p.y).clamp(0.0, 72.0));
            let o = (p - vec2(mid.x - (20.0 - mid.y) * 0.24, mid.y)).normalize_or_zero();
            let q = p + o * (row as f32 * 1.75 + 0.7 * d(2)) + vec2(d(3) - 0.5, d(4) - 0.5);
            let y = (1.9 - row as f32 * 1.15 + 0.5 * d(5)).min(up(q.x, q.y) + 0.55 * e);
            k.thing(format!("boulder {i}"), Kind::Stands, &["boulder", "hold"]);
            let t = 0.86 + 0.24 * d(6);
            let at = Affine3A::from_scale_rotation_translation(v3(1.0, 0.8 + 0.3 * d(7), 1.0) * e, Quat::from_rotation_y(d(8) * TAU) * Quat::from_rotation_x((d(9) - 0.5) * 0.9), v3(q.x, y - 0.6 * e, q.y));
            parts::prop(k, if d(10) < 0.5 { "boulder_a" } else { "boulder_b" }, at, [0.50 * t, 0.56 * t, 0.62 * t]);
        }
    }
}

fn boats(k: &mut Kit) {
    for (i, (a, b, w)) in PIERS.iter().enumerate() {
        k.thing(format!("pontoon {i}"), Kind::Floats, &["pontoon", "hold"]);
        k.foot = 0.0;
        harbor::pontoon(k, vec2(a.0, a.1), vec2(b.0, b.1), w * 2.0);
    }
    let mut n = 0;
    for (i, (a, b, w)) in PIERS.iter().enumerate() {
        let (a, b) = (vec2(a.0, a.1), vec2(b.0, b.1));
        let l = a.distance(b);
        let d = (b - a) / l;
        for s in [-1.0f32, 1.0] {
            // (the one across has boats only outside)
            if i == 2 && s < 0.0 {
                continue;
            }
            let mut x = if i == 2 { 2.2 } else { 5.0 };
            while x < l - if i == 1 { 7.5 } else { 1.8 } {
                let q = 300 * i as i32 + if s > 0.0 { 150 } else { 0 } + n;
                let r = |c: i32| dice(q, c);
                n += 1;
                let sail = r(1) < if i == 0 { 0.30 } else { 0.62 };
                let long = if sail { 6.6 + 3.6 * r(2) } else { 4.8 + 2.6 * r(2) };
                let wide = if sail { long * 0.155 } else { long * 0.19 } * 2.0;
                x += wide * 0.5 + 0.28;
                if r(3) < 0.90 && x < l - if i == 1 { 6.5 } else { 1.0 } {
                    let o = vec2(-d.y, d.x) * s;
                    let p = a + d * x + o * (w + 0.55 + long * 0.5);
                    let turn = if r(4) < 0.7 { 1.0 } else { -1.0 };
                    // (a motor needs room behind it)
                    let p = p + o * if turn > 0.0 { 0.0 } else { 0.4 };
                    let h = o * turn;
                    k.thing(format!("boat {i} {q}"), Kind::Floats, &[]);
                    k.place(v3(p.x, 0.0, p.y), (-h.y).atan2(h.x) + 0.03 * (r(5) - 0.5));
                    k.within(Affine3A::from_rotation_x(0.04 * (r(6) - 0.5)), |k| if sail { harbor::yacht(k, long, q) } else { harbor::launch(k, long, q) });
                }
                x += wide * 0.5 + 0.28;
            }
        }
    }
}

/// Tracks where the survey has them, with wires over the main ones.
fn railway(k: &mut Kit, t: &Town, up: &dyn Fn(f32, f32) -> f32) {
    let mut taken: Vec<Vec2> = Vec::new();
    let in_house = |p: Vec2| t.homes.iter().any(|h| {
        let r = crate::look::village::reach(&h.real);
        let q = vec2(p.x - h.real.at.x, p.y - h.real.at.z);
        q.x.abs() < r.x + 2.0 && q.y.abs() < r.y + 2.0 && h.real.walls.iter().any(|w| { let d = (w.1 - w.0).normalize_or_zero(); let s = (q - w.0).dot(d).clamp(0.0, w.0.distance(w.1)); (w.0 + d * s).distance(q) < 2.2 })
    });
    // (not into the bank where a tunnel begins)
    let even = |p: Vec2| { let y = up(p.x, p.y); [(2.0, 0.0), (-2.0, 0.0), (0.0, 2.0), (0.0, -2.0), (0.0, 7.0), (0.0, -7.0), (7.0, 0.0), (-7.0, 0.0)].iter().all(|q| up(p.x + q.0, p.y + q.1) - y < 0.45) };
    let mut n = 0;
    for (many, line) in &t.rails {
        let flat: Vec<Vec2> = line.iter().map(|p| vec2(p.x, p.z)).collect();
        if flat.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() < 9.0 {
            continue;
        }
        let mid = resample(&flat, 4.0);
        for o in if *many > 1 { vec![-1.95f32, 1.95] } else { vec![0.0] } {
            let line: Vec<Vec2> = (0..mid.len()).map(|i| { let d = (mid[(i + 1).min(mid.len() - 1)] - mid[i.saturating_sub(1)]).normalize_or_zero(); mid[i] + vec2(-d.y, d.x) * o }).collect();
            let ok: Vec<bool> = line.iter().map(|p| p.x.abs().max(p.y.abs()) < 500.0 && taken.iter().all(|q| q.distance(*p) > 3.05) && up(p.x, p.y) > 15.0 && even(*p) && !in_house(*p)).collect();
            let mut i = 0;
            while i < line.len() {
                let j = (i..line.len()).find(|j| !ok[*j]).unwrap_or(line.len());
                if j - i > 3 {
                    let run = &line[i..j];
                    let raw: Vec<f32> = run.iter().map(|p| up(p.x, p.y)).collect();
                    let rail: Vec<Vec3> = run.iter().enumerate().map(|(a, p)| { let q = &raw[a.saturating_sub(5)..(a + 6).min(raw.len())]; v3(p.x, q.iter().sum::<f32>() / q.len() as f32 + 0.26, p.y) }).collect();
                    k.thing(format!("railway {n}"), Kind::Stands, &["railway", "great wall", "bridge", "house", "wire"]);
                    parts::track(k, &rail);
                    taken.extend(run);
                    if *many > 1 && o > 0.0 {
                        for (c, w) in rail.windows(2).enumerate().skip(2).step_by(11) {
                            let d = (w[1] - w[0]).with_y(0.0).normalize();
                            let s = d.cross(Vec3::Y);
                            // over both tracks, one mast beside them
                            k.thing(format!("wire {n} {c}"), Kind::Stands, &["railway"]);
                            k.at = Affine3A::from_rotation_translation(Quat::from_rotation_y((-s.z).atan2(s.x)), w[0]);
                            k.foot = w[0].y;
                            k.paint(M::Metal, [0.34, 0.36, 0.35]);
                            k.wear = 0.4;
                            let e = 2.55;
                            if in_house(vec2(w[0].x + s.x * e, w[0].z + s.z * e)) {
                                continue;
                            }
                            let low = up(w[0].x + s.x * e, w[0].z + s.z * e) - w[0].y;
                            k.girder(v3(e, low - 0.05, 0.0), v3(e, 7.6, 0.0), 0.18, 0.18);
                            k.girder(v3(e, 7.1, 0.0), v3(-5.2, 7.1, 0.0), 0.12, 0.16);
                            k.fine(1, |k| for x in [0.0f32, -3.9] {
                                k.cone(v3(x, 7.05, 0.0), v3(x, 5.75, 0.0), 0.02, 0.02, 5, false);
                                k.cone(v3(x - 0.3, 5.75, 0.0), v3(x + 0.3, 5.75, 0.0), 0.02, 0.02, 5, false);
                            });
                        }
                    }
                    n += 1;
                }
                i = j + 1;
            }
        }
    }
}

/// What stands in the streets and at the beach, where there is room for it.
/// Tracks of people on the beach: dents in the small stones.
fn prints(k: &mut Kit, g: &Ground) {
    k.thing("prints", Kind::Stands, &["prints", "kayak", "palm", "bench"]);
    k.solid = false;
    let ways = [pts(&[(-83.5, -14.0), (-86.0, 10.0), (-86.5, 36.0), (-84.0, 66.0), (-78.0, 92.0)]), pts(&[(-97.0, 20.0), (-88.0, 24.0), (-82.0, 31.0)]), pts(&[(-97.0, 58.0), (-87.0, 55.0), (-80.5, 50.0)]), pts(&[(-94.0, 80.0), (-84.0, 74.0), (-79.0, 62.0)]), pts(&[(-96.0, 2.0), (-88.0, -2.0), (-82.0, 6.0)])];
    k.fine(1, |k| for (w, way) in ways.iter().enumerate() {
        for i in 0..if w == 0 { 3 } else { 2 } {
            let line = resample(way, 0.71);
            for (n, q) in line.windows(2).enumerate() {
                let s = (w * 7 + i) as i32 * 1000 + n as i32;
                let d = (q[1] - q[0]).normalize_or_zero();
                let o = vec2(-d.y, d.x);
                let p = q[0] + o * ((n % 2) as f32 * 0.24 - 0.12 + (i as f32 - 0.5) * 1.3 + 0.8 * noise2(n as f32 / 9.0, (w * 3 + i) as f32, 81.0)) + d * 0.1 * dice(s, 1);
                if made_of(p) != 3 || g.at(p.x, p.y) < 0.25 || dice(s, 2) < 0.12 {
                    continue;
                }
                let at = |a: f32, r: f32| { let (s, c) = a.sin_cos(); let e = p + d * c * 0.16 * r + o * s * 0.07 * r; v3(e.x, g.at(e.x, e.y) + 0.012, e.y) };
                k.paint(M::Gravel, [0.40, 0.37, 0.32]);
                let up = g.slope(p.x, p.y);
                let rim: Vec<u32> = (0..7).map(|i| { let a = -TAU * i as f32 / 7.0; let v = at(a, 1.0); let m = at(a, 0.0); k.vert(v, (up * 1.2 + (m - v).normalize_or_zero()).normalize()) }).collect();
                k.paint(M::Gravel, [0.23, 0.21, 0.18]);
                let mid = k.vert(at(0.0, 0.0), up);
                for i in 0..7 {
                    k.tri([mid, rim[i], rim[(i + 1) % 7]]);
                }
            }
        }
    });
    k.end();
}

fn streets(k: &mut Kit, t: &Town, g: &Ground) {
    let full = boxes(k);
    let level = |p: Vec2, r: f32| {
        let h = [(0.0, 0.0), (r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)].map(|q| g.at(p.x + q.0, p.y + q.1));
        h.iter().fold(f32::MIN, |a, b| a.max(*b)) - h.iter().fold(f32::MAX, |a, b| a.min(*b)) < 0.16 * r + 0.05
    };
    let mut done: Vec<(Vec2, f32)> = vec![(vec2(PAD.0, PAD.1), 7.0)];
    let place = |p: Vec2, r: f32, h: f32, done: &mut Vec<(Vec2, f32)>| {
        let f = v3(p.x, g.at(p.x, p.y), p.y);
        // (planes take off that way)
        let way = p - vec2(PAD.0, PAD.1);
        let ahead = way.dot(HEADING) / HEADING.length();
        let ok = !(h > 2.0 && ahead > 0.0 && ahead < 70.0 && way.perp_dot(HEADING).abs() < 7.0) && level(p, r) && free(&full, f, r, h) && done.iter().all(|d| d.0.distance(p) > d.1 + r);
        if ok {
            done.push((p, r));
        }
        ok.then_some(f)
    };
    // palms along the beach
    for (i, p) in resample(&pts(&[(-83.0, -22.0), (-91.0, 2.0), (-92.5, 30.0), (-92.0, 62.0), (-86.0, 88.0), (-78.0, 104.0)]), 9.0).into_iter().enumerate() {
        let d = |c: i32| dice(4000 + i as i32, c);
        let p = p + vec2(d(1) - 0.5, d(2) - 0.5) * 1.5;
        if let Some(f) = place(p, 0.7, 8.0, &mut done) {
            k.thing(format!("palm {i}"), Kind::Grows, &[]);
            harbor::palm(k, f, 5.5 + 3.5 * d(3), 4000 + i as i32);
        }
    }
    // tables before the houses at the front
    let cloth = [[0.60, 0.56, 0.46], [0.46, 0.11, 0.09], [0.13, 0.27, 0.40]];
    for (n, (x, z, a, b)) in [(-116.0f32, 20.0f32, 4, 3), (-120.0, 52.0, 4, 3), (-112.0, 92.0, 3, 3), (-104.0, -12.0, 4, 2)].into_iter().enumerate() {
        for i in 0..a * b {
            let d = |c: i32| dice(4200 + n as i32 * 20 + i, c);
            let p = vec2(x + (i % a) as f32 * 3.3 + 0.4 * d(1), z + (i / a) as f32 * 3.3 + 0.4 * d(2));
            if made_of(p) != 2 {
                continue;
            }
            if let Some(f) = place(p, 1.5, 2.7, &mut done) {
                k.thing(format!("table {n} {i}"), Kind::Stands, &[]);
                k.place(f, d(3) * TAU);
                harbor::table(k, (d(4) < 0.75).then_some(cloth[n % 3]), 4200 + n as i32 * 20 + i);
            }
        }
    }
    for (i, p) in resample(&pts(&[(-93.5, -16.0), (-97.5, 6.0), (-98.0, 60.0), (-90.0, 92.0)]), 12.5).into_iter().enumerate() {
        if let Some(f) = place(p, 1.1, 1.0, &mut done) {
            k.thing(format!("bench {i}"), Kind::Stands, &[]);
            k.place(f, FRAC_PI_2);
            harbor::bench(k);
        }
    }
    // boats one can hire
    for i in 0..9 {
        let p = vec2(-80.5 + 0.2 * i as f32, 46.0 + i as f32 * 1.15);
        if let Some(f) = place(p, 0.5, 0.6, &mut done) {
            k.thing(format!("kayak {i}"), Kind::Stands, &[]);
            k.place(f + Vec3::Y * 0.02, 0.12 + 0.05 * dice(i, 77));
            harbor::kayak(k, [[0.62, 0.40, 0.05], [0.55, 0.11, 0.06], [0.08, 0.33, 0.42]][i as usize % 3]);
        }
    }
    // lamps and cars along the streets
    let paints = [[0.62, 0.63, 0.64], [0.10, 0.11, 0.12], [0.75, 0.75, 0.73], [0.12, 0.20, 0.34], [0.42, 0.07, 0.06], [0.33, 0.35, 0.36], [0.55, 0.52, 0.45]];
    let mut n = 0;
    for (w, kind, line) in &t.roads {
        if *kind != 0 || line.len() < 2 {
            continue;
        }
        let way = resample(line, 5.6);
        for (i, q) in way.windows(2).enumerate() {
            n += 1;
            let d = (q[1] - q[0]).normalize_or_zero();
            let o = vec2(-d.y, d.x);
            if q[0].length() > 420.0 {
                continue;
            }
            let c = |x: i32| dice(5000 + n, x);
            let side = if c(1) < 0.5 { 1.0 } else { -1.0 };
            if i % 5 == 2 {
                let p = q[0] + o * side * (w + 0.35);
                if let Some(f) = place(p, 0.35, 5.6, &mut done) {
                    k.thing(format!("lamp {n}"), Kind::Stands, &[]);
                    let to = -o * side;
                    k.place(f, (-to.y).atan2(to.x));
                    harbor::lamp(k, 5.2);
                }
            }
            if c(2) < if q[0].distance(vec2(-60.0, 40.0)) < 330.0 { 0.30 } else { 0.12 } && *w > 1.8 {
                let p = q[0] + o * side * (w + 0.55);
                let kind = [0, 0, 0, 1, 1, 2][(c(3) * 5.99) as usize];
                // (two circles are as long as a car)
                let ends = [p - d * 1.35, p + d * 1.35];
                let y = ends.map(|e| g.at(e.x, e.y));
                let ok = ends.iter().all(|e| { let f = v3(e.x, g.at(e.x, e.y), e.y); level(*e, 0.9) && free(&full, f, 1.0, 1.7) && done.iter().all(|d| d.0.distance(*e) > d.1 + 1.45) && matches!(made_of(*e), 1 | 2) });
                if ok {
                    done.extend(ends.map(|e| (e, 1.3)));
                    k.thing(format!("car {n}"), Kind::Stands, &[]);
                    let turn = if c(4) < 0.5 { 0.0 } else { PI };
                    let tilt = ((y[1] - y[0]) / 2.7).atan() * if turn > 0.0 { -1.0 } else { 1.0 };
                    k.at = Affine3A::from_rotation_translation(Quat::from_rotation_y((-d.y).atan2(d.x) + turn) * Quat::from_rotation_z(tilt), v3(p.x, (y[0] + y[1]) * 0.5 + 0.01, p.y));
                    k.foot = (y[0] + y[1]) * 0.5;
                    parts::car(k, paints[(c(5) * 6.99) as usize], kind);
                }
            }
        }
    }
    k.end();
}

/// What the courses pass, see route.rs.
#[cfg(test)]
pub fn routes(g: &dyn Fn(f32, f32) -> f32) -> (Vec<super::route::Route>, f32, Option<f32>, &'static str) {
    // so high over ground or sea, where there is room next to the place
    let at = |x: f32, z: f32, y: f32| {
        let p = |q: Vec2| v3(q.x, g(q.x, q.y).max(0.0) + y, q.y);
        [5.5f32, 4.2, 3.2].into_iter().find_map(|r| (0..60).map(|i| { let (s, c) = (i as f32 * 2.4).sin_cos(); p(vec2(x, z) + vec2(c, s) * (i as f32).sqrt() * 1.1) }).find(|q| solid::push_out(*q, r).is_none() && !solid::is_solid(*q))).unwrap_or(p(vec2(x, z)))
    };
    // in the vaults of the great wall, seen from the sea, and before it
    let t = town::read(&data(NAME).j);
    let bays = vaults(&t);
    let l = long() / bays.len() as f32;
    let before = |s: f32, o: f32, y: f32| { let (a, b) = (along(s), along(s + 0.5)); let d = vec2(b[0] - a[0], b[1] - a[1]).normalize(); let q = vec2(a[0], a[1]) + vec2(-d.y, d.x) * (o + 1.0); v3(q.x, a[3].max(if o > 0.0 { g(q.x, q.y) } else { a[3] }) + y, q.y) };
    let open: Vec<f32> = { let n = |i: usize| bays.get(i).is_some_and(|b| b.1 == Bay::Vault); let mut best = 0..0; let mut i = 0; while i < bays.len() { let j = (i..=bays.len()).find(|j| !n(*j)).unwrap(); if j - i > best.len() { best = i..j; } i = j + 1; } best.step_by(2).map(|i| bays[i].0 + l * 0.5).collect() };
    println!("vaults in a row: {:?}", open.iter().map(|s| before(*s, -3.5, 0.0)).collect::<Vec<_>>());
    let (first, last) = (open[0], open[open.len() - 1]);
    let inside = |s: f32| before(s, -3.05, 2.6);
    let arcade: Vec<Vec3> = [before(first, 9.0, 3.2), before(first, 3.0, 2.8)].into_iter().chain(open.iter().map(|s| inside(*s))).chain([before(last, 3.0, 2.8), before(last, 9.0, 3.4)]).collect();
    let back: Vec<Vec3> = arcade.iter().rev().copied().collect();
    // under the footbridge and the road bridge
    let foot = [v3(-44.0, g(-44.0, -136.5) + 2.9, -136.5)];
    // the cutting the main line runs through, on under two more bridges
    let cut: Vec<Vec3> = [(-19.0, -159.5), (13.0, -196.0), (31.0, -224.5), (48.5, -259.5), (61.5, -297.0)].iter().map(|p| v3(p.0, g(p.0, p.1) + 3.0, p.1)).collect();
    let road = [v3(64.0, 6.6, -99.0)];
    let start = v3(PAD.0 + 13.0, g(PAD.0 + 13.0, PAD.1 - 4.7) + 2.6, PAD.1 - 4.7);
    let run = |l: &[&[Vec3]]| std::iter::once(start).chain(l.iter().flat_map(|l| l.iter().copied())).collect::<Vec<_>>();
    let light = [at(84.0, 50.0, 4.0), at(104.0, 46.0, 4.0), at(121.0, 24.0, 4.0), at(112.0, -14.0, 4.0)];
    let list: Vec<(&str, Vec<Vec3>)> = vec![
        ("BeachDash", run(&[&[at(-78.0, 0.0, 3.0), at(-76.0, -22.0, 3.0), at(-50.0, -16.0, 3.0), at(-36.0, 20.0, 3.0), at(-30.0, 62.0, 3.0), at(-26.0, 100.0, 3.5), at(-40.0, 124.0, 4.0), at(-58.0, 104.0, 3.5), at(-72.0, 74.0, 3.0), at(-64.0, 40.0, 3.0), at(-50.0, 10.0, 3.0), at(-40.0, -20.0, 3.5), at(-20.0, 10.0, 3.0), at(-32.0, 50.0, 3.0)]])),
        ("PontoonLoop", run(&[&[at(-40.0, -20.0, 4.0), at(0.0, -40.0, 5.0), at(40.0, -38.0, 6.0), at(74.0, -34.0, 6.0), at(74.0, 0.0, 4.0), at(74.0, 44.0, 3.0), at(50.0, 82.0, 3.0), at(0.0, 76.0, 3.0), at(-34.0, 50.0, 3.0), at(-56.0, 10.0, 3.0)]])),
        ("MastAlley", run(&[&[at(-44.0, 50.0, 3.0), at(-8.0, 70.0, 3.0), at(9.0, 44.0, 3.0), at(9.0, 0.0, 3.0), at(12.0, -40.0, 5.0), at(-24.0, -40.0, 5.0), at(-32.0, 0.0, 3.0), at(-34.0, 50.0, 3.0), at(-60.0, 60.0, 3.0)]])),
        ("MoleRun", run(&[&[at(-40.0, -20.0, 4.0), at(20.0, -34.0, 6.0), at(72.0, -50.0, 5.0), at(84.0, -20.0, 3.0), at(93.0, 4.0, 5.5), at(98.0, 52.0, 7.0), at(70.0, 60.0, 3.5), at(0.0, 74.0, 3.5), at(-50.0, 40.0, 3.5)]])),
        ("LighthouseTurn", run(&[&[at(-30.0, 70.0, 4.0), at(40.0, 78.0, 4.0)], &light, &[at(98.0, -60.0, 8.0), at(60.0, -48.0, 8.0), at(0.0, -42.0, 7.0), at(-50.0, -30.0, 5.0)]])),
        ("ArcadeRun", run(&[&[at(-80.0, 0.0, 4.0), at(-84.0, -34.0, 4.0)], &back, &[at(-172.0, 26.0, 4.5), at(-194.0, 56.0, 4.5), at(-160.0, 60.0, 4.5), at(-130.0, 57.0, 4.5), at(-112.0, 84.0, 4.0), at(-76.0, 96.0, 3.5), at(-64.0, 40.0, 3.0)]])),
        ("WallToWall", run(&[&[at(-70.0, 60.0, 3.0), at(-88.0, 100.0, 3.5), at(-112.0, 84.0, 4.0), at(-136.0, 57.0, 5.5), at(-164.0, 58.0, 6.0), at(-188.0, 58.0, 6.0), at(-176.0, 32.0, 5.0), at(-160.0, 10.0, 5.0)], &arcade, &[at(-84.0, -34.0, 4.0), at(-60.0, -20.0, 4.0), at(-54.0, 20.0, 3.5), at(-66.0, 56.0, 3.0)]])),
        ("FreightYard", run(&[&[at(-66.0, 0.0, 4.0), at(-82.0, -36.0, 6.0), at(-98.0, -56.0, 19.0), at(-140.0, -50.0, 3.5), at(-190.0, -10.0, 3.5), at(-240.0, 38.0, 3.5), at(-290.0, 84.0, 3.5), at(-330.0, 122.0, 4.0), at(-384.0, 112.0, 5.0), at(-392.0, 40.0, 5.0), at(-330.0, -6.0, 5.0), at(-250.0, -36.0, 4.0), at(-180.0, -48.0, 4.0), at(-120.0, -76.0, 4.0), at(-99.0, -56.0, 18.0), at(-80.0, -30.0, 5.0), at(-58.0, 0.0, 4.0)]])),
        ("FootbridgeDive", run(&[&[at(-60.0, -10.0, 4.0), at(-82.0, -36.0, 6.0), at(-97.0, -58.0, 20.0), at(-92.0, -88.0, 3.5), at(-66.0, -118.0, 3.0)], &foot, &cut, &[at(76.0, -345.0, 5.0), at(60.0, -380.0, 10.0), at(10.0, -360.0, 14.0), at(-14.0, -290.0, 12.0), at(0.0, -200.0, 14.0), at(-60.0, -128.0, 8.0), at(-96.0, -86.0, 5.0), at(-98.0, -56.0, 18.0), at(-70.0, -20.0, 5.0)]])),
        ("ViaductWeave", run(&[&[at(-30.0, 0.0, 4.0), at(-30.0, 66.0, 4.0), at(60.0, 80.0, 5.0), at(118.0, 40.0, 5.0), at(126.0, -40.0, 5.0), at(96.0, -88.0, 5.0)], &road, &[at(46.0, -90.0, 10.0), at(48.0, -62.0, 6.0), at(20.0, -34.0, 7.0), at(-30.0, -28.0, 5.0), at(-56.0, 10.0, 4.0)]])),
        ("CoastRoad", run(&[&[at(-20.0, -40.0, 6.0), at(40.0, -46.0, 7.0), at(66.0, -84.0, 8.0), at(76.0, -150.0, 8.0), at(108.0, -210.0, 9.0), at(150.0, -170.0, 8.0), at(134.0, -90.0, 5.0), at(118.0, -30.0, 5.0), at(112.0, 40.0, 5.0), at(40.0, 82.0, 4.0), at(-50.0, 60.0, 4.0)]])),
        ("SouthShore", run(&[&[at(-60.0, 80.0, 4.0), at(-30.0, 120.0, 4.0), at(10.0, 140.0, 4.0), at(60.0, 150.0, 5.0), at(110.0, 160.0, 6.0), at(170.0, 150.0, 6.0), at(180.0, 110.0, 5.0), at(110.0, 100.0, 5.0), at(30.0, 90.0, 4.0), at(-50.0, 50.0, 4.0)]])),
        ("HeadlandTour", run(&[&[at(0.0, 110.0, 4.0), at(100.0, 120.0, 6.0), at(200.0, 100.0, 7.0), at(290.0, 90.0, 8.0), at(330.0, 150.0, 9.0), at(280.0, 200.0, 10.0), at(180.0, 190.0, 10.0), at(90.0, 180.0, 9.0), at(10.0, 130.0, 6.0), at(-60.0, 60.0, 4.0)]])),
        ("OldTownLanes", run(&[&[at(-70.0, 0.0, 4.0), at(-84.0, -36.0, 4.0), at(-112.0, -42.0, 5.0), at(-128.0, -26.0, 4.5), at(-150.0, -2.0, 4.5), at(-172.0, 26.0, 4.5), at(-194.0, 56.0, 4.5), at(-216.0, 92.0, 4.5), at(-244.0, 130.0, 4.5), at(-282.0, 156.0, 4.5), at(-322.0, 157.0, 5.0), at(-350.0, 190.0, 8.0), at(-300.0, 212.0, 14.0), at(-220.0, 180.0, 17.0), at(-150.0, 130.0, 18.0), at(-92.0, 96.0, 8.0), at(-66.0, 50.0, 4.0)]])),
        ("RoofSkimmer", run(&[&[at(-60.0, 40.0, 4.0), at(-66.0, 84.0, 5.0), at(-96.0, 112.0, 18.0), at(-140.0, 124.0, 21.0), at(-190.0, 120.0, 19.0), at(-230.0, 110.0, 19.0), at(-268.0, 104.0, 19.0), at(-240.0, 66.0, 20.0), at(-190.0, 28.0, 20.0), at(-146.0, -6.0, 20.0), at(-114.0, -40.0, 18.0), at(-86.0, -36.0, 8.0), at(-66.0, -10.0, 5.0), at(-58.0, 20.0, 4.0)]])),
        ("TerraceClimb", run(&[&[at(-56.0, -16.0, 5.0), at(-20.0, -34.0, 8.0), at(44.0, -52.0, 9.0), at(60.0, -112.0, 14.0), at(82.0, -160.0, 9.0), at(96.0, -210.0, 10.0), at(104.0, -260.0, 9.0), at(70.0, -284.0, 15.0), at(30.0, -236.0, 14.0), at(0.0, -180.0, 14.0), at(-40.0, -128.0, 12.0), at(-76.0, -100.0, 8.0), at(-99.0, -58.0, 20.0), at(-78.0, -20.0, 5.0)]])),
        ("HilltopTour", run(&[&[at(-60.0, -10.0, 4.0), at(-82.0, -36.0, 6.0), at(-98.0, -58.0, 20.0), at(-130.0, -96.0, 9.0), at(-150.0, -190.0, 10.0), at(-190.0, -215.0, 9.0), at(-232.0, -290.0, 9.0), at(-160.0, -292.0, 9.0), at(-80.0, -262.0, 9.0), at(-14.0, -288.0, 14.0), at(4.0, -240.0, 17.0), at(-24.0, -190.0, 14.0), at(-62.0, -126.0, 7.0), at(-96.0, -84.0, 5.0), at(-98.0, -60.0, 19.0), at(-84.0, -34.0, 12.0), at(-62.0, -12.0, 6.0), at(-40.0, 10.0, 4.0)]])),
        ("QuaysideSprint", run(&[&[at(-60.0, -28.0, 3.0), at(-34.0, -44.0, 3.5), at(0.0, -40.0, 3.5), at(40.0, -38.0, 3.5), at(76.0, -44.0, 4.0), at(96.0, -60.0, 5.0), at(120.0, -20.0, 5.0), at(112.0, 50.0, 4.0), at(50.0, 80.0, 4.0), at(-40.0, 66.0, 4.0)]])),
        ("BayCrossing", run(&[&[at(-40.0, 80.0, 3.0), at(30.0, 110.0, 3.0), at(110.0, 90.0, 3.0), at(170.0, 40.0, 3.0), at(180.0, -40.0, 3.5), at(150.0, -80.0, 4.0), at(120.0, 0.0, 3.0), at(110.0, 60.0, 3.0), at(40.0, 82.0, 3.0), at(-50.0, 40.0, 3.0)]])),
        ("GullyDrop", run(&[&[at(-50.0, -20.0, 4.0), at(-20.0, -34.0, 7.0), at(20.0, -34.0, 8.0), at(50.0, -62.0, 6.0), at(46.0, -90.0, 10.0)], &road, &[at(96.0, -88.0, 5.0), at(128.0, -30.0, 5.0), at(118.0, 44.0, 4.0), at(30.0, 84.0, 4.0), at(-50.0, 30.0, 4.0)]])),
        ("StationLoop", run(&[&[at(-60.0, -10.0, 4.0), at(-82.0, -36.0, 6.0), at(-98.0, -58.0, 20.0), at(-120.0, -76.0, 4.0), at(-180.0, -50.0, 4.0), at(-250.0, -36.0, 4.0), at(-320.0, -10.0, 5.0), at(-392.0, 36.0, 5.0), at(-384.0, 110.0, 5.0), at(-330.0, 124.0, 4.0), at(-280.0, 76.0, 4.0), at(-225.0, 20.0, 4.0), at(-160.0, -36.0, 4.0), at(-104.0, -52.0, 18.0), at(-80.0, -24.0, 5.0), at(-60.0, 20.0, 4.0)]])),
        ("PalmSlalom", run(&[&[at(-82.0, 4.0, 3.0), at(-94.0, -10.0, 3.0), at(-80.0, -26.0, 3.0), at(-60.0, -4.0, 3.0), at(-86.0, 40.0, 3.0), at(-96.0, 62.0, 3.0), at(-82.0, 82.0, 3.0), at(-60.0, 96.0, 3.0), at(-40.0, 70.0, 3.0), at(-56.0, 40.0, 3.0), at(-78.0, 20.0, 3.0), at(-60.0, 0.0, 3.0), at(-36.0, -10.0, 3.0), at(-32.0, 30.0, 3.0)]])),
        ("WestValley", run(&[&[at(-60.0, 60.0, 4.0), at(-84.0, 110.0, 10.0), at(-150.0, 130.0, 20.0), at(-230.0, 150.0, 18.0), at(-300.0, 170.0, 18.0), at(-370.0, 230.0, 14.0), at(-420.0, 300.0, 13.0), at(-360.0, 330.0, 13.0), at(-280.0, 290.0, 13.0), at(-200.0, 270.0, 14.0), at(-120.0, 230.0, 17.0), at(-72.0, 168.0, 15.0), at(-40.0, 110.0, 5.0), at(-56.0, 40.0, 4.0)]])),
        ("SlateSteps", run(&[&[at(-58.0, 60.0, 4.0), at(-66.0, 124.0, 5.0), at(-54.0, 172.0, 6.0), at(-24.0, 206.0, 7.0), at(-60.0, 222.0, 10.0), at(-100.0, 206.0, 10.0), at(-130.0, 216.0, 10.0), at(-124.0, 242.0, 10.0), at(-90.0, 240.0, 9.0), at(-62.0, 260.0, 9.0), at(-48.0, 304.0, 9.0), at(-20.0, 320.0, 9.0), at(14.0, 296.0, 12.0), at(40.0, 246.0, 16.0), at(60.0, 200.0, 16.0), at(76.0, 150.0, 8.0), at(30.0, 112.0, 5.0), at(-40.0, 90.0, 4.0)]])),
        ("TwinBridges", run(&[&[at(-60.0, -10.0, 4.0), at(-82.0, -36.0, 6.0), at(-97.0, -58.0, 20.0), at(-92.0, -88.0, 3.5), at(-68.0, -116.0, 3.0)], &foot, &cut, &[at(76.0, -345.0, 5.0), at(150.0, -330.0, 9.0), at(176.0, -260.0, 7.0), at(140.0, -150.0, 6.0), at(126.0, -40.0, 5.0), at(118.0, 44.0, 4.0), at(40.0, 84.0, 4.0), at(-40.0, 50.0, 4.0)]])),
        ("CliffLine", run(&[&[at(60.0, 90.0, 4.0), at(130.0, 20.0, 5.0), at(140.0, -80.0, 6.0), at(150.0, -170.0, 7.0), at(150.0, -260.0, 8.0), at(120.0, -300.0, 9.0), at(110.0, -230.0, 9.0), at(130.0, -130.0, 6.0), at(128.0, -40.0, 5.0), at(124.0, 40.0, 4.0), at(80.0, 90.0, 4.0), at(10.0, 86.0, 4.0)]])),
        ("LastFerry", run(&[&[at(-20.0, 90.0, 3.0), at(50.0, 130.0, 3.0), at(140.0, 120.0, 3.0), at(230.0, 60.0, 3.5), at(240.0, -20.0, 3.5), at(180.0, -70.0, 3.5), at(124.0, -30.0, 3.5), at(116.0, 30.0, 3.5), at(70.0, 76.0, 3.5), at(0.0, 80.0, 3.5), at(-50.0, 40.0, 3.5)]])),
        ("GrandTour", run(&[&[at(-84.0, -34.0, 4.0)], &back, &[at(-172.0, 26.0, 5.0), at(-188.0, 58.0, 6.0), at(-164.0, 58.0, 6.0), at(-136.0, 57.0, 5.5), at(-70.0, 60.0, 4.0), at(-30.0, -16.0, 5.0), at(14.0, -28.0, 9.0), at(50.0, -62.0, 7.0), at(46.0, -90.0, 10.0)], &road, &[at(96.0, -88.0, 5.0), at(126.0, -30.0, 5.0), at(118.0, 44.0, 4.0), at(30.0, 84.0, 4.0), at(-50.0, 40.0, 4.0)]])),
    ];
    (list, 14.0, Some(0.0), "src/places/cove_courses.in")
}

#[test]
#[ignore]
fn bake_cove() {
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
    let g = make().1.ground;
    let up = |x: f32, z: f32, y: f32| v3(x, g.at(x, z) + y, z);
    let t = town::read(&data(NAME).j);
    let bays = vaults(&t);
    let l = long() / bays.len() as f32;
    let mid: Vec<Vec3> = bays.iter().filter(|b| b.1 == Bay::Vault).map(|b| { let (a, b) = (along(b.0 + l * 0.5), along(b.0 + l * 0.5 + 0.5)); let d = vec2(b[0] - a[0], b[1] - a[1]).normalize(); v3(a[0] + d.y * 3.05, a[3] + 2.6, a[1] - d.x * 3.05) }).collect();
    // from vault to vault, under the footbridge and the road bridge, between the boats
    let mut open: Vec<(Vec3, Vec3)> = mid.windows(2).filter(|w| w[0].distance(w[1]) < l * 1.3).map(|w| (w[0], w[1])).collect();
    assert!(open.len() >= 5, "{} vaults in a row", open.len());
    open.extend([(up(-55.0, -127.0, 3.0), up(-34.0, -146.0, 3.0)), (v3(80.0, 6.0, -99.0), v3(58.0, 7.6, -99.0)), (v3(9.0, 3.0, -15.0), v3(9.0, 3.0, 50.0))]);
    // (a step into the wall, above all arches)
    let deep = |s: f32| { let (a, b) = (along(s), along(s + 0.5)); let d = vec2(b[0] - a[0], b[1] - a[1]).normalize(); v3(a[0] + d.y * 0.6, a[2] - 1.0, a[1] - d.x * 0.6) };
    (open, vec![deep(long() * 0.25), deep(long() * 0.75), v3(98.5, 3.4, 25.0)])
}
