//! The works of a real stone quarry at the foot of a mountain, from the open data of swisstopo (tools/look_data.py,
//! docs/LOOK.md). Not a likeness of the firm that runs it.
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use crate::look::kit::{v3, Fill, Hole, Kind, Kit, Mat as M};
use crate::look::parts::*;
use crate::look::{Ground, Scene, ASPHALT, CLIFF, GRASS, GRAVEL};
use macroquad::math::Affine3A;
use std::f32::consts::{FRAC_PI_2, PI};

const HALF: f32 = 512.0;
const ZINC: [f32; 3] = [0.60, 0.62, 0.61];
const GREEN: [f32; 3] = [0.38, 0.46, 0.42];
const PALE: [f32; 3] = [0.70, 0.69, 0.64];

mod town;

pub const COURSES: &[Course] = &include!("quarry_courses.in");

struct Bare;

impl Shape for Bare {
    fn solid(&self, r: &Relief, p: Vec3) -> f32 {
        r.at(p.x, p.z) - p.y
    }
    fn detailed(&self, _: Vec2, _: Vec2) -> bool {
        false
    }
    fn paint(&self, _: &Relief, _: f32, _: f32) -> [f32; 2] {
        [0.0; 2]
    }
    fn green(&self, _: f32, _: f32) -> f32 {
        0.0
    }
}

pub(super) fn plan() -> Plan {
    let (fine, scene) = make();
    let relief = Relief { w: 1025, d: 1025, x0: -HALF, z0: -HALF, cell: 1.0, h: fine, near: None };
    let mut b = Build::default();
    let mut of = vec![u32::MAX; scene.kit.v.len()];
    for t in scene.kit.t.iter().filter(|t| t.solid) {
        let i = t.i.map(|i| {
            let at = &mut of[i as usize];
            if *at == u32::MAX {
                let v = &scene.kit.v[i as usize];
                *at = b.vert(v.position, v.normal.truncate(), Vec2::ZERO, super::Mat::Concrete);
            }
            *at
        });
        b.t.push(i);
    }
    // (with an underside, or all below them would count as rock)
    for t in scene.ground.all().iter().flat_map(|g| g.lids.iter().flat_map(|l| l.tris(g))) {
        let low = t.map(|p| p - Vec3::Y * 0.1);
        for t in [t, [low[0], low[2], low[1]]] {
            let n = b.v.len() as u32;
            for p in t {
                b.vert(p, Vec3::Y, Vec2::ZERO, super::Mat::Concrete);
            }
            b.t.push([n, n + 1, n + 2]);
        }
    }
    // trunks of the woods, three sides are enough
    for (foot, h, _) in scene.kit.woods.iter().filter(|w| w.1 > 4.5) {
        let n = b.v.len() as u32;
        let r = 0.05 + h * 0.012;
        for i in 0..3 {
            let (s, c) = (i as f32 * 2.094).sin_cos();
            b.vert(*foot + v3(c * r, -0.4, -s * r), Vec3::Y, Vec2::ZERO, super::Mat::Concrete);
            b.vert(*foot + v3(c * r * 0.4, h * 0.72, -s * r * 0.4), Vec3::Y, Vec2::ZERO, super::Mat::Concrete);
        }
        for i in 0..3 {
            let (a, c) = (n + i * 2, n + (i + 1) % 3 * 2);
            b.t.extend([[a, c, c + 1], [a, c + 1, a + 1]]);
        }
    }
    crate::look::enter(scene);
    Plan { relief, far: Relief { w: 2, d: 2, x0: -9.0, z0: -9.0, cell: 1.0, h: vec![0.0; 4], near: None }, half: HALF, shape: Box::new(Bare), voxel: 1.0, steep: f32::MAX, build: b, caves: Vec::new(), trees: Vec::new(), woods: Vec::new(), sights: Vec::new(), water: Vec::new(), stream: Vec::new(), stream_w: 0.0, pad: (vec2(-66.0, 14.0), vec2(0.0, -1.0)), map: Vec::new(), roofs: None }
}

/// Corners and triangles of all of it, a little more than there are.
const ROOM: (usize, usize) = (3_250_000, 1_950_000);

/// Everything, and the ground every metre for what flies into it.
pub(super) fn make() -> (Vec<f32>, Scene) {
    let mut d = data();
    let g = ground(&mut d);
    // (each core builds a part of it)
    let mut kit = Kit::new().gather(ROOM, &[0, 1, 2, 3], |part| {
        let mut k = Kit::new();
        match part {
            0 => works(&mut k, &g),
            1 => town::build(&mut k, &g, &d),
            2 => town::build_more(&mut k, &g, &d),
            _ => {
                tunnel(&mut k, &g);
                railway(&mut k, &g);
                yard(&mut k, &g);
            }
        }
        k
    });
    plants(&mut kit, &g, &d);
    let rows: Vec<usize> = (0..1025).collect();
    let fine = spread(&rows, |j| (0..1025).map(|i| g.at(i as f32 - HALF, *j as f32 - HALF)).collect::<Vec<f32>>()).concat();
    (fine, Scene { kit, ground: g, sharp: (v3(-108.0, -1.0, -116.0), v3(98.0, 46.0, 76.0)), light: "Quarry_look", style: &crate::look::YARD, grass: None })
}

/// Heaps of stone the belts throw up: middle, height.
const HEAPS: [(f32, f32, f32); 6] = [(-69.3, -64.4, 5.6), (-7.8, -57.2, 3.4), (-64.0, -78.0, 3.0), (-8.0, -45.4, 2.8), (-66.0, -47.0, 2.4), (1.5, -1.0, 6.5)];
/// Level places for buildings: from and to in x and z, height.
const PADS: [(f32, f32, f32, f32, f32); 7] = [(-96.5, -86.8, -51.5, -28.0, 0.12), (-88.8, -81.4, -89.2, -79.4, 0.1), (-85.6, -74.0, -116.6, -95.4, 0.05), (-23.0, -14.2, 45.6, 54.2, 1.3), (64.8, 84.6, -6.0, 4.0, 37.2), (-42.0, -37.4, -11.8, -3.8, 0.45), (-98.8, -78.0, -20.0, -11.0, 0.35)];
/// Water in the yard: middle, half sizes, turn.
const PUDDLES: [(f32, f32, f32, f32, f32); 5] = [(-57.0, -2.0, 4.2, 3.0, 0.4), (-43.0, -38.5, 3.2, 1.6, 0.9), (-68.5, -13.0, 2.2, 1.0, 0.2), (-49.0, 12.0, 2.6, 1.1, 1.2), (-80.0, -26.5, 2.8, 1.0, 0.1)];

/// All there is about the place, unpacked on all cores.
struct Data {
    near: Relief,
    land: Relief,
    wide: Relief,
    far: Relief,
    /// from the air: the works, the map, what is around it
    pics: [(usize, Vec<u8>); 3],
    j: serde_json::Value,
}

fn data() -> Data {
    enum One {
        R(Relief),
        P((usize, Vec<u8>)),
        J(serde_json::Value),
    }
    let made = spread(&[0, 1, 2, 3, 4, 5, 6, 7], |k| match k {
        0 => One::R(Relief::load("Quarry_look_land")),
        1 => One::P(picture("Quarry_look")),
        2 => One::P(picture("Quarry_look_land")),
        3 => One::R(Relief::load("Quarry_look")),
        4 => One::P(picture("Quarry_look_wide")),
        5 => One::R(Relief::load("Quarry_look_wide")),
        6 => One::R(Relief::load("Quarry_look_far")),
        _ => One::J(read_json("Quarry_look")),
    });
    let (mut r, mut p, mut j) = (Vec::new(), Vec::new(), serde_json::Value::Null);
    for m in made {
        match m {
            One::R(q) => r.push(q),
            One::P(q) => p.push(q),
            One::J(q) => j = q,
        }
    }
    let [land, near, wide, far] = <[Relief; 4]>::try_from(r).ok().unwrap();
    Data { near, land, wide, far, pics: p.try_into().unwrap(), j }
}

fn picture(name: &str) -> (usize, Vec<u8>) {
    std::fs::read(format!("data/places/{name}.jpg")).ok().and_then(|b| jpeg::decode(&b)).map_or_else(|| {
        eprintln!("look: no picture {name}");
        (1024, vec![128; 1024 * 1024 * 4])
    }, |(w, _, b)| (w, b))
}

fn side_by_side<A: Send, B>(a: impl FnOnce() -> A + Send, b: impl FnOnce() -> B) -> (A, B) {
    #[cfg(target_arch = "wasm32")]
    return (a(), b());
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::scope(|s| {
        let a = s.spawn(a);
        let b = b();
        (a.join().unwrap(), b)
    })
}

fn ground(d: &mut Data) -> Ground {
    let mut near = Relief { h: std::mem::take(&mut d.near.h), near: None, ..d.near };
    let n = near.w - 1;
    let mut air = std::mem::take(&mut d.pics[0].1);
    let low = Relief { h: std::mem::take(&mut d.land.h), near: None, ..d.land };
    let (pic, wide_pic) = (std::mem::take(&mut d.pics[1]), std::mem::take(&mut d.pics[2]));
    // (what does not wait for each other at the same time)
    let mut near = Ground { lo: vec2(near.x0, near.z0), n, cell: 0.5, h: std::mem::take(&mut near.h), kind: vec![(GRAVEL, 0, 0); (n + 1) * (n + 1)], air: Vec::new(), air_n: 1024, under: None, lids: Vec::new(), wide: Vec::new(), wide_air: Default::default() };
    let mut crag = || if n == 512 {
        crags(&mut near, |i, j| {
            let a = ((j * 2).min(1023) * 1024 + (i * 2).min(1023)) * 4;
            [0, 1, 2].map(|c| air[a + c] as f32)
        }, 20.0);
    };
    let (mut land, around) = side_by_side(|| {
        let mut l = land(low, pic, wide_pic, &d.wide);
        dig(&mut l);
        l
    }, || {
        crag();
        around(&d.wide, &d.far)
    });
    land.wide = around;
    let (wide, wide_air) = (std::mem::take(&mut land.wide), std::mem::take(&mut land.wide_air));
    let mut g = near;
    (g.under, g.wide, g.wide_air) = (Some(Box::new(land)), wide, wide_air);
    if n != 512 {
        return g;
    }
    let mut dug = vec![0.0f32; g.h.len()];
    // level ground under what is built, a bank around it
    for (x0, x1, z0, z1, y) in PADS {
        let c = |v: f32, lo: f32| ((v - lo) * 2.0).max(0.0) as usize;
        for j in c(z0 - 3.0, g.lo.y)..=c(z1 + 3.0, g.lo.y).min(n) {
            for i in c(x0 - 3.0, g.lo.x)..=c(x1 + 3.0, g.lo.x).min(n) {
                let (x, z) = (g.lo.x + i as f32 * 0.5, g.lo.y + j as f32 * 0.5);
                let d = (x0 - x).max(x - x1).max(0.0).hypot((z0 - z).max(z - z1).max(0.0));
                let k = j * (n + 1) + i;
                g.h[k] = mix(g.h[k], y, smooth(2.4, 0.6, d));
            }
        }
    }
    // (under the heaps, before there are any)
    let bases = HEAPS.map(|(x, z, h)| g.at(x + h, z).min(g.at(x - h, z)).min(g.at(x, z + h)).min(g.at(x, z - h)));
    // its rim lies on the straight lines of the wide ground
    let wide = g.under.take().unwrap();
    for j in 0..=n {
        for i in 0..=n {
            let e = i.min(j).min(n - i).min(n - j) as f32;
            if e < 24.0 {
                let (x, z) = (g.lo.x + i as f32 * 0.5, g.lo.y + j as f32 * 0.5);
                let k = j * (n + 1) + i;
                g.h[k] = mix(wide.at(x, z), g.h[k], smooth(0.0, 24.0, e));
            }
        }
    }
    level(&mut g, town::HALLS.map(|a| wide.at(a.0, a.1) + 0.12));
    g.under = Some(wide);
    for j in 0..=n {
        for i in 0..=n {
            let k = j * (n + 1) + i;
            let (x, z) = (g.lo.x + i as f32 * 0.5, g.lo.y + j as f32 * 0.5);
            for ((hx, hz, h), base) in HEAPS.into_iter().zip(bases) {
                let d = (x - hx).hypot(z - hz);
                if d > h * 1.5 + 1.0 {
                    continue;
                }
                let y = h - d * 0.72 + 0.35 * noise2(x / 2.3, z / 2.3, hx) + 0.12 * noise2(x / 0.8, z / 0.8, hz);
                // on level ground where it lies, a soft foot and top
                let top = base + y - 0.5 * smooth(1.6, 0.0, d);
                if top > g.h[k] - 0.25 {
                    let t = smax(top, g.h[k], 0.5);
                    dug[k] = dug[k].max(smooth(0.0, 0.5, t - g.h[k]));
                    g.h[k] = t;
                }
            }
            for (px, pz, a, b, t) in PUDDLES {
                if (x - px).abs().max((z - pz).abs()) > a * 2.0 {
                    continue;
                }
                let (s, c) = t.sin_cos();
                let (u, w) = ((x - px) * c + (z - pz) * s, (z - pz) * c - (x - px) * s);
                let d = (u / a).hypot(w / b) + 0.35 * noise2(x / 1.7, z / 1.7, 5.0);
                let k2 = smooth(1.05, 0.72, d);
                if k2 > 0.0 {
                    g.kind[k].2 = g.kind[k].2.max((k2 * 255.0) as u8);
                    // level
                    g.h[k] = mix(g.h[k], g.at(px, pz) - 0.03, smooth(1.3, 0.8, d));
                }
            }
        }
    }
    // its colours pass into those of the wide picture
    if let Some(wide) = &g.under {
        for k in 0..1024 * 1024 {
            let (i, j) = (k % 1024, k / 1024);
            let e = i.min(j).min(1023 - i).min(1023 - j) as f32;
            if e < 72.0 {
                let c = wide.colour(g.lo.x + (i as f32 + 0.5) * 0.25, g.lo.y + (j as f32 + 0.5) * 0.25);
                let t = smooth(0.0, 72.0, e);
                for (n, c) in c.into_iter().enumerate() {
                    let a = &mut air[k * 4 + n];
                    *a = mix(c, *a as f32, t) as u8;
                }
            }
        }
    }
    // stone colour on the new heaps
    for k in 0..1024 * 1024 {
        let (x, z) = (k % 1024, k / 1024);
        let d = dug[(z / 2) * (n + 1) + x / 2];
        if d > 0.0 {
            for c in 0..3 {
                let a = &mut air[k * 4 + c];
                *a = mix(*a as f32, [122.0, 121.0, 121.0][c], d) as u8;
            }
        }
    }
    let rows: Vec<usize> = (0..=n).collect();
    let kinds = spread(&rows, |&j| {
        (0..=n).map(|i| {
            let k = j * (n + 1) + i;
            let a = (j * 2).min(1023) * 1024 + (i * 2).min(1023);
            let [r, gr, b] = [0, 1, 2].map(|c| air[a * 4 + c] as f32);
            let e = |i: usize, j: usize| g.h[j.min(n) * (n + 1) + i.min(n)];
            let slope = (e(i + 1, j) - e(i.saturating_sub(1), j)).hypot(e(i, j + 1) - e(i, j.saturating_sub(1)));
            let green = smooth(3.0, 16.0, gr - (r + b) * 0.5);
            let grey = smooth(17.0, 6.0, r - b) * smooth(168.0, 140.0, (r + gr + b) / 3.0);
            let (x, z) = (g.lo.x + i as f32 * 0.5, g.lo.y + j as f32 * 0.5);
            let (kind, share) = if slope > 0.95 && green < 0.7 && x > 40.0 { (CLIFF, 1.0) } else if green > 0.3 { (GRASS, green) } else { (GRAVEL, grey.max(dug[k])) };
            let hard = smooth(0.0, 1.5, 5.0 - (x + 92.0).abs().max((z + 40.0).abs() - 6.0) + 3.0);
            let (kind, share) = if hard > 0.5 && dug[k] < 0.1 && kind == GRAVEL && share < 0.5 { (ASPHALT, hard * 0.8) } else { (kind, share) };
            (kind, (share * 255.0) as u8, g.kind[k].2)
        }).collect::<Vec<_>>()
    });
    g.kind = kinds.concat();
    g.air = air;
    g
}

/// Numbers of the corners at most `r` cells from a place.
fn square(g: &Ground, x: f32, z: f32, r: f32) -> Vec<usize> {
    let n = g.n;
    let c = move |v: f32| (v.max(0.0) as usize).min(n);
    let (x, z) = ((x - g.lo.x) / g.cell, (z - g.lo.y) / g.cell);
    let (i0, i1) = (c(x - r), c(x + r));
    (c(z - r)..=c(z + r)).flat_map(move |j| (i0..=i1).map(move |i| j * (n + 1) + i)).collect()
}

/// Where machines stand in the pit.
const MACHINES: [(f32, f32); 5] = [(293.0, 226.0), (286.5, 219.0), (343.5, 238.0), (-31.0, 172.0), (-22.0, 140.0)];

/// The survey sees a rock face as a smooth slope: beds of stone that stick
/// out in ledges, broken by gullies, where it is steep and bare.
fn crags(g: &mut Ground, seen: impl Fn(usize, usize) -> [f32; 3] + Sync, from: f32) {
    let (n, e) = (g.n, (4.0 / g.cell) as usize);
    let rows: Vec<usize> = (0..=n).collect();
    let q = &*g;
    let made = spread(&rows, |&j| {
        (0..=n).map(|i| {
            let k = j * (n + 1) + i;
            let (x, z, h) = (q.lo.x + i as f32 * q.cell, q.lo.y + j as f32 * q.cell, q.h[k]);
            let steep = 1.0 / q.normal(i, j, e).y;
            if x < from || steep < 1.2 {
                return h;
            }
            let [r, gr, b] = seen(i, j);
            let rim = i.min(j).min(n - i).min(n - j) as f32 * q.cell;
            let bare = smooth(1.2, 1.5, steep) * smooth(12.0, 3.0, gr - (r + b) * 0.5) * smooth(from, from + 12.0, x) * smooth(2.0, 14.0, rim) * MACHINES.iter().map(|m| smooth(12.0, 24.0, (x - m.0).hypot(z - m.1))).fold(1.0, f32::min);
            if bare <= 0.0 {
                return h;
            }
            // the beds are tilted and not quite even
            let bed = h + 0.24 * x - 0.30 * z + 4.5 * noise2(x / 37.0, z / 37.0, 61.0) + 1.1 * noise2(x / 7.0, z / 7.0, 62.0);
            let ledge = |thick: f32| {
                let t = bed / thick;
                (smooth(0.28, 0.78, t - t.floor()) - (t - t.floor())) * thick
            };
            let large = smooth(-0.5, 0.4, noise2(x / 24.0, z / 24.0, 63.0));
            let gully = noise2(x / 13.0 + h / 60.0, z / 13.0, 64.0);
            let deep = noise2(x / 34.0 + h / 90.0, z / 34.0, 66.0);
            h + bare * (ledge(17.0) * 0.75 * large + ledge(7.3) * 0.7 + ledge(2.9) * 0.6 + 4.5 * (deep.abs() * 2.2 - 0.7).min(0.4) + 1.6 * (gully.abs() * 2.0 - 0.6).min(0.5) + 0.5 * noise2(x / 3.1, z / 3.1, 65.0))
        }).collect::<Vec<f32>>()
    });
    g.h = made.concat();
}

/// Even ground under the halls, a hand below their floors.
fn level(g: &mut Ground, floors: [f32; 3]) {
    let n = g.n;
    for ((x, z, yaw, a, b, ..), y) in town::HALLS.into_iter().zip(floors) {
        let (s, c) = yaw.sin_cos();
        for k in square(g, x, z, 41.0) {
            let (u, w) = ((k % (n + 1)) as f32 * g.cell + g.lo.x - x, (k / (n + 1)) as f32 * g.cell + g.lo.y - z);
            if u.abs().max(w.abs()) < 40.0 {
                let (u, w) = (u * c - w * s, u * s + w * c);
                let d = (u.abs() - a).max(w.abs() - b).max(0.0);
                g.h[k] = mix(g.h[k], y - 0.06 - 0.06 * smooth(0.0, -0.8, (u.abs() - a).max(w.abs() - b)), smooth(9.0, 1.5, d));
            }
        }
    }
}

/// The whole map in cells of a metre.
fn land(r: Relief, (air_n, air): (usize, Vec<u8>), wide_air: (usize, Vec<u8>), wide: &Relief) -> Ground {
    let n = r.w - 1;
    let mut g = Ground { lo: vec2(r.x0, r.z0), n, cell: r.cell, h: r.h, kind: vec![(GRAVEL, 0, 0); (n + 1) * (n + 1)], air, air_n, under: None, lids: Vec::new(), wide: Vec::new(), wide_air };
    if n != 1024 || air_n != 1024 {
        return g;
    }
    for k in 0..g.h.len() {
        let (i, j) = (k % (n + 1), k / (n + 1));
        let e = i.min(j).min(n - i).min(n - j) as f32;
        if e < 24.0 {
            let (x, z) = (g.lo.x + i as f32, g.lo.y + j as f32);
            g.h[k] = mix(line(wide, x, z, HALF, 16.0), g.h[k], smooth(0.0, 24.0, e));
        }
    }
    let pic = std::mem::take(&mut g.air);
    crags(&mut g, |i, j| {
        let a = (j.min(1023) * 1024 + i.min(1023)) * 4;
        [0, 1, 2].map(|c| pic[a + c] as f32)
    }, 20.0);
    g.air = pic;
    // machines stand on even ground, sloping as it does
    for (x, z) in MACHINES {
        let y = g.at(x, z);
        let (a, b) = ((g.at(x + 6.0, z) - g.at(x - 6.0, z)) / 12.0, (g.at(x, z + 6.0) - g.at(x, z - 6.0)) / 12.0);
        for k in square(&g, x, z, 11.0) {
            let (u, w) = ((k % (n + 1)) as f32 + g.lo.x - x, (k / (n + 1)) as f32 + g.lo.y - z);
            let d = u.hypot(w);
            if d < 10.0 {
                g.h[k] = mix(g.h[k], y + a * u + b * w, smooth(10.0, 6.0, d));
            }
        }
    }
    let floors = town::HALLS.map(|a| g.at(a.0, a.1));
    level(&mut g, floors);
    let rows: Vec<usize> = (0..=n).collect();
    let kinds = spread(&rows, |&j| (0..=n).map(|i| {
        let (x, z) = (g.lo.x + i as f32, g.lo.y + j as f32);
        let [r, gr, b] = g.colour(x, z);
        let steep = 1.0 / g.normal(i, j, 1).y;
        let green = smooth(3.0, 14.0, gr - (r + b) * 0.5);
        let grey = smooth(17.0, 6.0, r - b) * smooth(175.0, 145.0, (r + gr + b) / 3.0);
        if steep > 1.28 && green < 0.75 || steep > 1.55 {
            (CLIFF, 255, 0)
        } else if green > 0.3 {
            (GRASS, (green * 255.0) as u8, 0)
        } else if x < -212.0 {
            // streets and car parks
            (ASPHALT, (smooth(26.0, 14.0, r - b) * 255.0) as u8, 0)
        } else {
            // broken rock in the pit, trodden earth on its roads
            let pit = smooth(-20.0, 20.0, x) * smooth(200.0, 170.0, (r + gr + b) / 3.0) * 0.75;
            (GRAVEL, (grey.max(pit) * 255.0) as u8, 0)
        }
    }).collect::<Vec<_>>());
    g.kind = kinds.concat();
    g
}

/// The lorries' tunnel through the green bank between the yard and the pit:
/// ends of its floor in x, their heights, its middle in z.
const TUNNEL: (f32, f32, f32, f32, f32) = (-82.0, -28.0, -1.1, 6.2, 180.0);
/// half its width inside, its height, how thick its walls are
const BORE: (f32, f32, f32) = (3.7, 5.6, 0.5);

fn tunnel_floor(x: f32) -> f32 {
    let (a, b, ya, yb, _) = TUNNEL;
    mix(ya, yb, ((x - a) / (b - a)).clamp(0.0, 1.0))
}

/// Cut its trench, and keep the ground over it as a lid.
fn dig(g: &mut Ground) {
    let (a, b, _, _, zc) = TUNNEL;
    let half = 6usize;
    let row = (zc - g.lo.y) as usize;
    let (i0, i1) = ((a - g.lo.x) as usize, (b - g.lo.x) as usize);
    let n = g.n + 1;
    // where the bank is high enough over the roof
    let high = |g: &Ground, i: usize| (row - half..=row + half).all(|j| g.h[j * n + i] > tunnel_floor(g.lo.x + i as f32) + BORE.1 + BORE.2 + 0.35);
    let list: Vec<usize> = (i0..=i1).filter(|i| high(g, *i)).collect();
    let (Some(&p), Some(&q)) = (list.first(), list.last()) else { return };
    let h = (row - half..=row + half).flat_map(|j| (p..=q).map(move |i| (i, j))).map(|(i, j)| g.h[j * n + i]).collect();
    g.lids.push(crate::look::Lid { from: (p, row - half), size: (q - p, 2 * half), h });
    for i in i0 - 8..=i1 + 8 {
        let x = g.lo.x + i as f32;
        // it runs out level into the yards
        let k = smooth(a - 8.0, a, x) * smooth(b + 8.0, b, x);
        for j in row - 16..=row + 16 {
            let d = (j as f32 - row as f32).abs();
            let bank = (d - half as f32 + 1.0).max(0.0) * if i >= p && i <= q { 40.0 } else { 0.9 };
            let y = tunnel_floor(x) + bank;
            let o = &mut g.h[j * n + i];
            if d <= half as f32 - 1.0 {
                *o = mix(*o, y, k);
            } else if i < p || i > q {
                *o = o.min(mix(*o, y, k));
            }
            // driven bare, and the banks beside it are raw
            let bare = smooth(8.0, 5.0, d) * smooth(a - 14.0, a - 4.0, x) * smooth(b + 14.0, b + 4.0, x);
            if bare > 0.3 && (i < p || i > q) {
                g.kind[j * n + i] = (GRAVEL, 170, 0);
            }
            if i < p || i > q {
                let o = (j * g.air_n + i) * 4;
                for (c, v) in [138.0, 131.0, 122.0].into_iter().enumerate() {
                    let o = &mut g.air[o + c];
                    *o = mix(*o as f32, v, bare) as u8;
                }
            }
        }
    }
}

/// Its walls, roof and portals.
fn tunnel(k: &mut Kit, gr: &Ground) {
    let Some(l) = gr.under.as_ref().and_then(|g| g.lids.first().map(|l| (g.lo.x + l.from.0 as f32, g.lo.x + (l.from.0 + l.size.0) as f32))) else { return };
    let (w, h, t) = BORE;
    let zc = TUNNEL.4;
    k.thing("tunnel", Kind::Stands, &["tunnel"]);
    k.foot = 2.0;
    let grey = [0.60, 0.59, 0.55];
    let (x0, x1) = (l.0 - 1.2, l.1 + 1.2);
    let n = ((x1 - x0) / 4.0).ceil() as usize;
    let f = |i: usize| mix(x0, x1, i as f32 / n as f32);
    // chamfered above; seen from inside
    let ring = [(w, -0.5), (w, h - 1.4), (w - 1.2, h), (1.2 - w, h), (-w, h - 1.4), (-w, -0.5)];
    let outer = [(w + t, -0.5), (w + t, h + t), (-w - t, h + t), (-w - t, -0.5)];
    for i in 0..n {
        let (a, b) = (f(i), f(i + 1));
        let (ya, yb) = (tunnel_floor(a), tunnel_floor(b));
        let shade = 0.92 + 0.1 * dice(i as i32, 77);
        k.paint(M::Concrete, grey.map(|c| c * shade));
        for r in ring.windows(2) {
            k.quad([v3(a, ya + r[0].1, zc + r[0].0), v3(a, ya + r[1].1, zc + r[1].0), v3(b, yb + r[1].1, zc + r[1].0), v3(b, yb + r[0].1, zc + r[0].0)]);
        }
        for r in outer.windows(2) {
            k.quad([v3(b, yb + r[0].1, zc + r[0].0), v3(b, yb + r[1].1, zc + r[1].0), v3(a, ya + r[1].1, zc + r[1].0), v3(a, ya + r[0].1, zc + r[0].0)]);
        }
        // the lorries' floor
        k.paint(M::Concrete, [0.44, 0.43, 0.41]);
        k.quad([v3(a, ya + 0.03, zc + w), v3(b, yb + 0.03, zc + w), v3(b, yb + 0.03, zc - w), v3(a, ya + 0.03, zc - w)]);
        // lamps and a cable along the roof
        let m = (a + b) * 0.5;
        let y = tunnel_floor(m) + h;
        k.fine(1, |k| {
            k.paint(M::Metal, [0.30, 0.31, 0.32]);
            k.block(v3(m - 0.7, y - 0.13, zc - 0.13), v3(m + 0.7, y - 0.003, zc + 0.13), 0.01);
            k.paint(M::Glass, [0.9, 0.9, 0.95]);
            k.quad([v3(m - 0.65, y - 0.135, zc - 0.09), v3(m + 0.65, y - 0.135, zc - 0.09), v3(m + 0.65, y - 0.135, zc + 0.09), v3(m - 0.65, y - 0.135, zc + 0.09)]);
            k.paint(M::Rubber, [0.12; 3]);
            k.cone(v3(a, ya + h - 0.06, zc + 0.5), v3(b, yb + h - 0.06, zc + 0.5), 0.03, 0.03, 5, false);
        });
    }
    // portals: a wall across, wings that hold the bank
    let land = gr.under.as_ref().unwrap();
    for (x, e) in [(l.0, -1.0f32), (l.1, 1.0)] {
        let y = tunnel_floor(x);
        let top = (-6..=6).map(|j| land.lids[0].at(land, x, zc + j as f32).unwrap_or(0.0)).fold(0.0, f32::max) + 0.45;
        k.thing(format!("tunnel portal {x}"), Kind::Stands, &["tunnel"]);
        k.foot = y;
        k.paint(M::Concrete, [0.64, 0.63, 0.59]);
        let (a, b) = (x + e * 1.2, x + e * 1.75);
        let (a, b) = (a.min(b), a.max(b));
        for s in [-1.0f32, 1.0] {
            let z = |v: f32| zc + s * v;
            k.block(v3(a, y - 0.8, z(w).min(z(8.2))), v3(b, top, z(w).max(z(8.2))), 0.04);
            // lower and lower away from the bank
            let q = [(x + e * 1.76, y - 0.8), (x + e * 9.0, y - 0.8 + (tunnel_floor(x + e * 9.0) - y)), (x + e * 9.0, tunnel_floor(x + e * 9.0) + 1.0), (x + e * 1.76, top - 1.2)];
            k.within(Affine3A::from_translation(v3(0.0, 0.0, z(5.35))), |k| k.slab(&q, -0.22, 0.22));
            k.paint(M::Metal, [0.80, 0.62, 0.10]);
            k.wear = 0.4;
            k.block(v3(a - 0.02, y + 0.1, z(w + 0.06).min(z(w + 0.3))), v3(b + 0.02, y + 1.6, z(w + 0.06).max(z(w + 0.3))), 0.0);
            k.paint(M::Concrete, [0.64, 0.63, 0.59]);
        }
        k.block(v3(a, y + h - 0.02, zc - w), v3(b, top, zc + w), 0.04);
        // between portal and lid
        let (p, q) = (x.min(x + e * 1.2), x.max(x + e * 1.2));
        k.block(v3(p - 0.02, y + h + t - 0.6, zc - 6.0), v3(q + 0.02, top - 0.5, zc + 6.0), 0.0);
        // how high one may be
        k.fine(0, |k| {
            k.paint(M::Metal, [0.84, 0.84, 0.82]);
            let f = x + e * 1.752;
            k.block(v3(f.min(f + e * 0.03), y + h + 0.25, zc - 0.45), v3(f.max(f + e * 0.03), y + h + 1.0, zc + 0.45), 0.0);
        });
    }
}

/// The hillside and the mountains.
type Far = (Vec<Vertex>, Vec<[u32; 3]>);
fn around(r: &Relief, f: &Relief) -> Vec<Far> {
    const W: f32 = 1280.0;
    let add = |lo: Vec2, n: usize, cell: f32, h: &dyn Fn(f32, f32) -> f32, hole: &dyn Fn(f32, f32) -> bool, far: bool| {
        let (mut v, mut t) = (Vec::new(), Vec::new());
        for j in 0..=n {
            for i in 0..=n {
                let (x, z) = (lo.x + i as f32 * cell, lo.y + j as f32 * cell);
                let y = h(x, z);
                let nr = v3(h(x - cell, z) - h(x + cell, z), 2.0 * cell, h(x, z - cell) - h(x, z + cell)).normalize();
                let k = noise2(x / 190.0, z / 190.0, 3.0) * 0.5 + 0.5;
                let c = if y < -4.5 && far {
                    [0.36, 0.48, 0.55]
                } else {
                    let wood = [0.24 + 0.05 * k, 0.31 + 0.05 * k, 0.19];
                    let open = [0.45, 0.50, 0.30];
                    let bare = [0.56, 0.55, 0.52];
                    let flat = smooth(0.93, 0.98, nr.y) * smooth(120.0, 20.0, y);
                    let high = smooth(1050.0, 1500.0, y + 160.0 * k).max(smooth(0.72, 0.6, nr.y));
                    let m = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| mix(a[i], b[i], t));
                    m(m(wood, open, flat.max(smooth(0.72, 0.8, k) * 0.7)), bare, high)
                };
                let mut q = Vertex::new2(v3(x, y, z), Vec2::ZERO, Color::new(c[0], c[1], c[2], 1.0));
                let edge = W - x.abs().max(z.abs());
                q.normal = nr.extend(if far { 0.0 } else { smooth(0.0, 200.0, edge) });
                v.push(q);
            }
        }
        for j in 0..n {
            for i in 0..n {
                if hole(lo.x + (i as f32 + 0.5) * cell, lo.y + (j as f32 + 0.5) * cell) {
                    continue;
                }
                let k = (j * (n + 1) + i) as u32;
                let m = n as u32 + 1;
                t.extend([[k, k + m, k + 1], [k + 1, k + m, k + m + 1]]);
            }
        }
        (v, t)
    };
    let all: Vec<usize> = (0..164).collect();
    let made = spread(&all, |&k| if k < 100 {
        let lo = vec2((k % 10) as f32, (k / 10) as f32) * 256.0 - W;
        add(lo, 16, 16.0, &|x, z| if x.abs().max(z.abs()) > W - 1.0 { r.at(x, z).min(f.at(x, z)) } else { r.at(x, z) }, &|x, z| x.abs().max(z.abs()) < HALF, false)
    } else {
        let k = k - 100;
        let lo = vec2((k % 8) as f32, (k / 8) as f32) * 3600.0 - 14400.0;
        // it dips under the finer land
        add(lo, 30, 120.0, &|x, z| f.at(x, z) - 60.0 * smooth(130.0, 0.0, x.abs().max(z.abs()) - W), &|x, z| x.abs().max(z.abs()) < W - 130.0, true)
    });
    made.into_iter().filter(|m| !m.1.is_empty()).collect()
}

/// Height on the straight lines of the coarser ground that begins at `half`.
fn line(r: &Relief, x: f32, z: f32, half: f32, step: f32) -> f32 {
    let on = |v: f32| (v.abs() - half).abs() < 0.1;
    if on(x) {
        let a = (z / step).floor() * step;
        mix(r.at(x, a), r.at(x, a + step), (z - a) / step)
    } else if on(z) {
        let a = (x / step).floor() * step;
        mix(r.at(a, z), r.at(a + step, z), (x - a) / step)
    } else {
        r.at(x, z)
    }
}

// ---- the works ----

/// A building with a roof that falls to one side.
struct Shed {
    lo: Vec2,
    hi: Vec2,
    foot: f32,
    /// eaves at lo.x and at hi.x
    top: (f32, f32),
    base: f32,
    out: [f32; 2],
    wall: [f32; 3],
}

impl Shed {
    /// Holes of the walls to south (z), north, east (x) and west, each from
    /// its left corner as seen from outside.
    fn build(&self, k: &mut Kit, holes: [&[Hole]; 4], floors: &[f32]) {
        let (w, d) = (self.hi.x - self.lo.x, self.hi.y - self.lo.y);
        let (a, b) = (self.top.0 - self.foot, self.top.1 - self.foot);
        let thick = 0.14;
        k.foot = self.foot;
        let frames = [
            (v3(self.lo.x, self.foot, self.hi.y), 0.0, w, 0),
            (v3(self.hi.x, self.foot, self.lo.y), PI, w, 1),
            (v3(self.hi.x, self.foot, self.hi.y), FRAC_PI_2, d, 2),
            (v3(self.lo.x, self.foot, self.lo.y), -FRAC_PI_2, d, 3),
        ];
        for (p, yaw, len, side) in frames {
            let at = Affine3A::from_rotation_translation(Quat::from_rotation_y(yaw), p);
            let top = |x: f32| match side {
                0 => mix(a, b, x / w),
                1 => mix(b, a, x / w),
                2 => b,
                _ => a,
            };
            k.within(at, |k| {
                k.paint(M::Sheet, self.wall);
                k.wall(len, top, thick, holes[side], Some((M::Sheet, self.wall.map(|c| c * 0.8))));
                // a plinth of concrete, cut out where one drives in
                k.paint(M::Concrete, [0.60, 0.59, 0.56]);
                // (one pair reaches around the corners, the other butts against it)
                let (from, to) = if side < 2 { (-0.06, len + 0.06) } else { (0.1, len - 0.1) };
                let mut x = from;
                let mut gaps: Vec<&Hole> = holes[side].iter().filter(|h| h.y0 < self.base).collect();
                gaps.sort_by(|a, b| a.x0.total_cmp(&b.x0));
                for (x1, next) in gaps.iter().map(|h| (h.x0 - 0.075, h.x1 + 0.075)).chain([(to, 0.0)]) {
                    if x1 - x > 0.1 {
                        k.block(v3(x, -0.8, -0.1), v3(x1, self.base, 0.06), 0.025);
                    }
                    x = next;
                }
                // a drip edge over it, corner flashing
                k.paint(M::Metal, self.wall.map(|c| c * 0.75));
                k.wear = 0.3;
                let e = if side < 2 { 0.04 } else { -0.088 };
                k.block(v3(-e, 0.0, -0.088), v3(0.16, top(0.1) - 0.02, 0.035), 0.01);
                k.block(v3(len - 0.16, 0.0, -0.088), v3(len + e, top(len - 0.1) - 0.02, 0.035), 0.01);
            });
        }
        // frame inside
        let n = (d / 5.5).round().max(1.0) as usize;
        // (no post in the middle of a gate)
        let gate = holes[2].iter().chain(holes[3]).any(|h| h.y0 < self.base && h.x0 < d * 0.5 && h.x1 > d * 0.5);
        let n = if gate { n | 1 } else { n };
        for i in 0..=n {
            let z = mix(self.lo.y + 0.3, self.hi.y - 0.3, i as f32 / n as f32);
            k.paint(M::Metal, GREEN);
            k.wear = 0.4;
            for (x, t) in [(self.lo.x + 0.3, self.top.0), (self.hi.x - 0.3, self.top.1)] {
                k.girder(v3(x, self.foot - 0.1, z), v3(x, t - 0.42, z), 0.24, 0.24);
            }
            k.girder(v3(self.lo.x + 0.18, self.top.0 - 0.28, z), v3(self.hi.x - 0.18, self.top.1 - 0.28, z), 0.18, 0.3);
        }
        for y in floors {
            k.paint(M::Metal, [0.42, 0.43, 0.43]);
            k.wear = 0.5;
            k.block(v3(self.lo.x + 0.45, self.foot + y - 0.06, self.lo.y + 0.45), v3(self.hi.x - 0.45, self.foot + y, self.hi.y - 0.45), 0.01);
            for i in 0..=n {
                let z = mix(self.lo.y + 0.55, self.hi.y - 0.55, i as f32 / n as f32);
                k.girder(v3(self.lo.x + 0.45, self.foot + y - 0.21, z), v3(self.hi.x - 0.45, self.foot + y - 0.21, z), 0.16, 0.3);
            }
        }
        k.paint(M::Concrete, [0.55, 0.54, 0.51]);
        k.quad([v3(self.lo.x + 0.14, self.foot + 0.06, self.hi.y - 0.14), v3(self.hi.x - 0.14, self.foot + 0.06, self.hi.y - 0.14), v3(self.hi.x - 0.14, self.foot + 0.06, self.lo.y + 0.14), v3(self.lo.x + 0.14, self.foot + 0.06, self.lo.y + 0.14)]);
        // the roof
        let s = (self.top.1 - self.top.0) / w;
        let (x0, x1, z0, z1) = (self.lo.x - self.out[0], self.hi.x + self.out[1], self.lo.y - 0.5, self.hi.y + 0.5);
        let y = |x: f32| self.top.0 + (x - self.lo.x) * s;
        let t = 0.16;
        k.paint(M::Sheet, [0.63, 0.62, 0.59]);
        k.quad([v3(x0, y(x0) + t, z1), v3(x1, y(x1) + t, z1), v3(x1, y(x1) + t, z0), v3(x0, y(x0) + t, z0)]);
        k.quad([v3(x0, y(x0), z0), v3(x1, y(x1), z0), v3(x1, y(x1), z1), v3(x0, y(x0), z1)]);
        k.paint(M::Metal, [0.46, 0.45, 0.43]);
        k.wear = 0.42;
        for z in [z0, z1] {
            k.bar(v3(x0, y(x0) + 0.07, z), v3(x1, y(x1) + 0.07, z), 0.05, 0.26);
        }
        let low = if s < 0.0 { x1 } else { x0 };
        for x in [x0, x1] {
            k.bar(v3(x, y(x) + 0.07, z0), v3(x, y(x) + 0.07, z1), 0.05, 0.26);
        }
        // gutter and down pipes at the low side
        let e = if s < 0.0 { 1.0 } else { -1.0 };
        k.paint(M::Metal, ZINC);
        k.wear = 0.22;
        let gy = y(low) - 0.06;
        k.slab_along(low + e * 0.11, gy, z0, z1);
        let wx = if e > 0.0 { self.hi.x + 0.14 } else { self.lo.x - 0.14 };
        for z in [self.lo.y + 0.45, self.hi.y - 0.45] {
            k.pipe(&[v3(low + e * 0.11, gy - 0.02, z), v3(low + e * 0.11, gy - 0.22, z), v3(wx, gy - 0.7, z), v3(wx, self.foot + 0.15, z)], 0.05, 8);
        }
    }
}

trait Gutter {
    fn slab_along(&mut self, x: f32, y: f32, z0: f32, z1: f32);
}

impl Gutter for Kit {
    /// A half round gutter along z.
    fn slab_along(&mut self, x: f32, y: f32, z0: f32, z1: f32) {
        for i in 0..6 {
            let a = |i: usize, r: f32| { let (s, c) = (PI * i as f32 / 6.0).sin_cos(); v3(x + c * r, y - s * r, 0.0) };
            let (p, q) = (a(i, 0.09), a(i + 1, 0.09));
            let (u, w) = (Vec3::Z * z0, Vec3::Z * z1);
            self.quad([p + u, p + w, q + w, q + u]);
            self.quad([p + w, p + u, q + u, q + w]);
        }
    }
}

fn hole(c: f32, w: f32, y0: f32, y1: f32, fill: Fill) -> Hole {
    Hole { x0: c - w * 0.5, x1: c + w * 0.5, y0, y1, fill }
}

/// From the middle of a belt down to the under side of its girders.
fn under(a: Vec3, b: Vec3) -> f32 {
    0.875 * (b - a).length() / (b.x - a.x).hypot(b.z - a.z)
}

fn works(k: &mut Kit, gr: &Ground) {
    let g = |x: f32, z: f32| gr.at(x, z);
    let win = |c: f32, y: f32| hole(c, 2.4, y, y + 1.3, Fill::Window(4, 2));

    // ---- tall screening hall ----
    k.thing("hall", Kind::Stands, &["main belt", "north belt", "stacker", "hall stairs"]);
    let hall = Shed { lo: vec2(-96.0, -51.0), hi: vec2(-88.6, -30.0), foot: 0.12, top: (21.3, 20.75), base: 1.5, out: [2.0, 0.5], wall: [0.66, 0.65, 0.60] };
    let south = [hole(3.7, 4.2, 0.0, 4.6, Fill::Shutter(0.45)), win(2.0, 7.4), win(5.4, 7.4), win(2.0, 13.4), win(5.4, 13.4)];
    // seen from outside: x runs to -x; the belts leave here
    let north = [hole(-88.6 + 93.1, 1.9, 12.3, 15.1, Fill::Open), hole(-88.6 + 90.4, 1.9, 8.8, 11.6, Fill::Open), hole(5.6, 1.1, 0.0, 2.2, Fill::Door), win(3.7, 5.2)];
    let mut east = vec![hole(3.76, 2.5, 17.0, 20.2, Fill::Open), hole(-30.0 + 46.7, 3.2, 3.0, 5.9, Fill::Open), hole(11.6, 1.1, 0.0, 2.2, Fill::Door)];
    let mut west = vec![hole(5.0, 4.4, 0.0, 4.8, Fill::Shutter(1.0)), hole(14.5, 4.4, 0.0, 4.8, Fill::Shutter(0.12))];
    for i in 0..5 {
        for y in [7.4, 13.4] {
            west.push(win(2.6 + i as f32 * 3.95, y));
            if y > 8.0 || i < 4 {
                east.push(win(2.6 + i as f32 * 3.95, y));
            }
        }
    }
    hall.build(k, [&south, &north, &east, &west], &[6.4, 12.3]);
    // pipes, a cable tray and lamps on the walls
    k.paint(M::Metal, ZINC);
    k.wear = 0.3;
    k.pipe(&[v3(-88.35, 0.3, -36.2), v3(-88.35, 11.2, -36.2), v3(-88.35, 11.2, -44.0), v3(-88.35, 19.6, -44.0)], 0.11, 12);
    for y in [2.0, 5.5, 9.0] {
        k.block(v3(-88.6, y, -36.38), v3(-88.2, y + 0.06, -36.02), 0.005);
    }
    k.block(v3(-96.32, 5.9, -50.4), v3(-96.02, 5.98, -30.6), 0.005);
    k.fine(1, |k| {
        k.paint(M::Rubber, [0.14; 3]);
        for i in 0..4 {
            k.cone(v3(-96.27 + i as f32 * 0.07, 6.0, -50.4), v3(-96.27 + i as f32 * 0.07, 6.0, -30.6), 0.022, 0.022, 5, false);
        }
        for z in [-46.0, -36.4] {
            k.paint(M::Metal, [0.25; 3]);
            k.bar(v3(-96.0, 5.4, z), v3(-96.9, 5.6, z), 0.04, 0.04);
            k.block(v3(-97.05, 5.45, z - 0.18), v3(-96.7, 5.56, z + 0.18), 0.02);
        }
    });
    // stairs outside to the first floor, south of the main belt
    k.thing("hall stairs", Kind::Stands, &["hall"]);
    k.foot = 0.1;
    k.deck(v3(-88.54, 6.5, -39.2), v3(-87.2, 6.5, -37.4));
    k.stairs(v3(-87.85, 0.15, -29.4), v3(-87.85, 6.5, -37.4), 0.9);
    k.rail(&[v3(-87.24, 6.5, -37.4), v3(-87.24, 6.5, -39.16), v3(-88.4, 6.5, -39.16)]);
    k.paint(M::Metal, GREEN);
    for (x, z) in [(-87.3, -39.1), (-87.3, -37.5)] {
        k.girder(v3(x, g(x, z) - 0.05, z), v3(x, 6.24, z), 0.14, 0.14);
        k.paint(M::Concrete, [0.6, 0.59, 0.56]);
        k.block(v3(x - 0.25, g(x, z) - 0.6, z - 0.25), v3(x + 0.25, g(x, z) + 0.12, z + 0.25), 0.02);
        k.paint(M::Metal, GREEN);
    }
    k.paint(M::Concrete, [0.6, 0.59, 0.56]);
    k.block(v3(-88.5, g(-87.8, -29.2) - 0.5, -29.6), v3(-87.2, 0.16, -28.3), 0.03);

    // ---- the long belt over the yard ----
    let (a, b) = (v3(-29.4, 4.5, -26.6), v3(-91.4, 19.0, -34.1));
    let d = (b - a).normalize();
    let on = |x: f32| a + (b - a) * ((x - a.x) / (b.x - a.x));
    let low = under(a, b);
    k.thing("main belt", Kind::Runs, &["trestle", "hopper", "hall"]);
    belt(k, a, b, 1.0, ZINC, true, true);
    walk(k, on(-31.0), on(-87.9), 0.72);
    for x in [-41.0, -55.8, -76.2] {
        let p = on(x) - Vec3::Y * low;
        k.thing(format!("trestle {x}"), Kind::Stands, &["main belt"]);
        trestle(k, p, d, 1.6, if x < -50.0 { 1.8 } else { 0.0 }, &g, GREEN);
    }
    // where it is fed
    k.thing("hopper", Kind::Stands, &["main belt", "feeder"]);
    k.foot = 0.4;
    let c = v3(-28.0, 0.0, -26.45);
    k.paint(M::Metal, [0.50, 0.25, 0.20]);
    for (x, z) in [(-1.7, -1.7), (1.7, -1.7), (-1.7, 1.7), (1.7, 1.7)] {
        let q = v3(c.x + x, g(c.x + x, c.z + z), c.z + z);
        k.paint(M::Metal, [0.50, 0.25, 0.20]);
        k.girder(q + Vec3::Y * 0.1, v3(q.x, 8.9, q.z), 0.22, 0.22);
        k.paint(M::Concrete, [0.6, 0.59, 0.56]);
        k.block(q - v3(0.4, 0.7, 0.4), q + v3(0.4, 0.14, 0.4), 0.03);
    }
    k.paint(M::Metal, [0.50, 0.25, 0.20]);
    k.wear = 0.5;
    for y in [6.0, 8.8] {
        for (a, b) in [((-1.59, -1.7), (1.59, -1.7)), ((1.7, -1.59), (1.7, 1.59)), ((1.59, 1.7), (-1.59, 1.7)), ((-1.7, 1.59), (-1.7, -1.59))] {
            k.girder(v3(c.x + a.0, y, c.z + a.1), v3(c.x + b.0, y, c.z + b.1), 0.18, 0.22);
        }
    }
    let ring = |r: f32, y: f32| [v3(c.x - r, y, c.z - r), v3(c.x + r, y, c.z - r), v3(c.x + r, y, c.z + r), v3(c.x - r, y, c.z + r)];
    let (t, m, l) = (ring(1.55, 8.75), ring(1.55, 7.4), ring(0.42, 5.75));
    for i in 0..4 {
        let j = (i + 1) % 4;
        k.quad([m[j], m[i], t[i], t[j]]);
        k.quad([l[j], l[i], m[i], m[j]]);
        k.quad([m[i], m[j], t[j], t[i]].map(|p| p + (c - p) * v3(0.02, 0.0, 0.02)));
        k.quad([l[i], l[j], m[j], m[i]].map(|p| p + (c - p) * v3(0.02, 0.0, 0.02)));
        k.bar(m[i], m[j], 0.1, 0.1);
    }
    k.ladder(v3(c.x + 1.0, g(c.x, c.z + 2.0) + 0.02, c.z + 1.92), 8.6);

    // ---- two belts down to the northern transfer house ----
    k.thing("transfer house", Kind::Stands, &["north belt", "cross belt"]);
    let th = Shed { lo: vec2(-88.2, -88.6), hi: vec2(-82.0, -80.0), foot: 0.15, top: (8.3, 7.9), base: 0.7, out: [0.4, 0.4], wall: [0.60, 0.62, 0.61] };
    th.build(k, [
        &[hole(1.75, 1.9, 2.0, 4.6, Fill::Open), hole(4.45, 1.9, 1.95, 4.6, Fill::Open), hole(3.1, 2.2, 5.6, 6.8, Fill::Window(4, 2))],
        &[hole(2.6, 2.5, 3.9, 6.8, Fill::Open), hole(0.95, 1.0, 0.0, 2.15, Fill::Door)],
        &[win(2.4, 4.4), win(6.2, 4.4), hole(4.3, 3.2, 0.0, 3.4, Fill::Shutter(0.7))],
        &[win(2.4, 4.4), win(6.2, 4.4), hole(6.9, 1.0, 0.0, 2.15, Fill::Door)],
    ], &[]);
    for (i, (x0, y0, x1)) in [(-93.2f32, 14.0f32, -86.4f32), (-90.5, 10.45, -83.7)].into_iter().enumerate() {
        let (a, b) = (v3(x1, 3.3, -81.4), v3(x0, y0, -49.4));
        k.thing(format!("north belt {i}"), Kind::Runs, &["north legs", "hall", "transfer house"]);
        belt(k, a, b, 0.8, [0.54, 0.56, 0.54], i == 0, true);
    }
    for z in [-60.0f32, -70.0] {
        let t = (z + 81.4) / 32.0;
        let (p, q) = (v3(-86.4, 3.3, -81.4).lerp(v3(-93.2, 14.0, -49.4), t), v3(-83.7, 3.3, -81.4).lerp(v3(-90.5, 10.45, -49.4), t));
        for (i, p) in [p, q].into_iter().enumerate() {
            k.thing(format!("north legs {i} {z}"), Kind::Stands, &["north belt"]);
            trestle(k, p - Vec3::Y * if i == 0 { 0.93 } else { 0.905 }, v3(-6.8, 0.0, 32.0), 1.25, 0.0, &g, GREEN);
        }
    }
    k.thing("cross belt", Kind::Runs, &["transfer house", "north hall"]);
    belt(k, v3(-85.1, 5.4, -87.4), v3(-80.6, 8.0, -98.0), 0.9, ZINC, true, false);

    // ---- another hall further north ----
    k.thing("north hall", Kind::Stands, &["cross belt"]);
    let nh = Shed { lo: vec2(-85.0, -116.0), hi: vec2(-74.6, -96.0), foot: 0.1, top: (13.2, 14.4), base: 1.2, out: [0.5, 0.8], wall: [0.68, 0.67, 0.62] };
    let row: Vec<Hole> = (0..5).map(|i| win(2.4 + i as f32 * 3.8, 8.6)).chain([hole(6.0, 4.4, 0.0, 4.8, Fill::Shutter(0.6)), hole(14.0, 4.4, 0.0, 4.8, Fill::Shutter(1.0))]).collect();
    nh.build(k, [&[hole(85.0 - 81.5, 2.5, 6.1, 9.0, Fill::Open), hole(7.6, 4.0, 0.0, 4.6, Fill::Shutter(0.95)), win(7.8, 8.6)], &[], &row, &row], &[]);

    // ---- stacker behind the hall ----
    let (a, b) = (v3(-91.0, 4.1, -44.65), v3(-70.6, 8.9, -63.2));
    k.thing("stacker", Kind::Runs, &["stacker legs", "hall"]);
    belt(k, a, b, 0.75, [0.72, 0.58, 0.22], false, true);
    k.thing("stacker legs", Kind::Stands, &["stacker"]);
    trestle(k, a.lerp(b, 0.62) - Vec3::Y * under(a, b), b - a, 1.2, 1.2, &g, [0.72, 0.58, 0.22]);

    // ---- screens at the foot of the hill ----
    k.thing("screen house", Kind::Stands, &["feeder", "side belt"]);
    let f = g(-22.0, -56.0);
    k.foot = f;
    let (lo, hi) = (v3(-25.2, f, -63.0), v3(-18.8, f, -50.0));
    for x in [lo.x, hi.x] {
        for i in 0..4 {
            let z = mix(lo.z, hi.z, i as f32 / 3.0);
            k.paint(M::Metal, GREEN);
            k.girder(v3(x, g(x, z) + 0.2, z), v3(x, f + 10.3, z), 0.26, 0.26);
            k.paint(M::Concrete, [0.6, 0.59, 0.56]);
            k.block(v3(x - 0.45, g(x, z) - 0.8, z - 0.45), v3(x + 0.45, g(x, z) + 0.24, z + 0.45), 0.03);
            k.paint(M::Metal, GREEN);
            if i < 3 {
                let e = mix(lo.z, hi.z, (i + 1) as f32 / 3.0);
                for y in [3.3, 7.0, 10.2] {
                    k.girder(v3(x, f + y, z), v3(x, f + y, e), 0.18, 0.24);
                }
                if i != 1 {
                    k.bar(v3(x, f + 0.4, z), v3(x, f + 3.2, e), 0.09, 0.09);
                    k.bar(v3(x, f + 3.2, z), v3(x, f + 0.4, e), 0.09, 0.09);
                }
            }
        }
    }
    for i in 0..4 {
        let z = mix(lo.z, hi.z, i as f32 / 3.0);
        k.paint(M::Metal, GREEN);
        for y in [3.05, 6.75, 10.2] {
            k.girder(v3(lo.x, f + y, z), v3(hi.x, f + y, z), 0.18, 0.26);
        }
    }
    k.deck(v3(lo.x - 1.1, f + 3.45, lo.z + 0.15), v3(hi.x + 1.1, f + 3.45, hi.z - 0.15));
    k.rail(&[v3(lo.x - 1.05, f + 3.45, hi.z - 0.2), v3(lo.x - 1.05, f + 3.45, lo.z + 0.2), v3(hi.x + 1.05, f + 3.45, lo.z + 0.2), v3(hi.x + 1.05, f + 3.45, hi.z - 0.2)]);
    k.stairs(v3(lo.x - 0.6, g(lo.x - 0.6, hi.z + 4.4) + 0.05, hi.z + 4.4), v3(lo.x - 0.6, f + 3.45, hi.z - 0.1), 0.85);
    // three screens on springs, one behind the other
    for i in 0..3 {
        let z = mix(lo.z + 2.2, hi.z - 2.2, i as f32 / 2.0);
        k.within(Affine3A::from_translation(v3(-22.0, f + 5.2, z)) * Affine3A::from_rotation_z(0.2), |k| {
            k.paint(M::Metal, [0.17, 0.33, 0.45]);
            k.wear = 0.5;
            for s in [-1.0f32, 1.0] {
                k.slab(&[(-2.3, -0.5), (2.3, -0.5), (2.3, 0.5), (1.2, 1.0), (-1.2, 1.0), (-2.3, 0.55)], s * 1.35 - 0.03, s * 1.35 + 0.03);
                k.tube(v3(0.0, 0.35, s * 1.4), v3(0.0, 0.35, s * 1.75), 0.33, 16);
            }
            k.paint(M::Metal, [0.35, 0.35, 0.35]);
            k.tube(v3(0.0, 0.35, -1.32), v3(0.0, 0.35, 1.32), 0.14, 10);
            for y in [-0.25, 0.65] {
                k.block(v3(-2.2, y - 0.03, -1.31), v3(2.2, y, 1.31), 0.005);
            }
            for x in [-2.0, 2.0] {
                for s in [-1.0f32, 1.0] {
                    k.lathe(v3(x, -1.4 - x * 0.2, s * 1.35), Vec3::Y, &[(0.13, 0.0), (0.16, 0.12), (0.13, 0.24), (0.16, 0.36), (0.13, 0.48), (0.16, 0.6), (0.13, 0.9 + x * 0.2)], 10);
                }
            }
        });
    }
    // half height cladding under a light roof
    k.paint(M::Sheet, [0.58, 0.61, 0.62]);
    let (x0, x1, z0, z1, y0, y1) = (lo.x - 0.24, hi.x + 0.24, lo.z - 0.24, hi.z + 0.24, f + 7.2, f + 10.32);
    for (p, q, skip) in [((x0, z1), (x1, z1), true), ((x1, z0), (x0, z0), false), ((x1, z1), (x1, z0), false), ((x0, z0), (x0, z1), false)] {
        if skip {
            continue;
        }
        k.paint(M::Sheet, [0.58, 0.61, 0.62]);
        k.quad([v3(p.0, y0, p.1), v3(q.0, y0, q.1), v3(q.0, y1, q.1), v3(p.0, y1, p.1)]);
        k.quad([v3(q.0, y0, q.1), v3(p.0, y0, p.1), v3(p.0, y1, p.1), v3(q.0, y1, q.1)].map(|v| v3(mix(v.x, -22.0, 0.012), v.y, mix(v.z, -56.5, 0.006))));
        k.paint(M::Metal, [0.42, 0.44, 0.44]);
        k.bar(v3(p.0, y0, p.1), v3(q.0, y0, q.1), 0.09, 0.09);
    }
    k.paint(M::Sheet, [0.63, 0.65, 0.66]);
    let e = 0.55;
    let ridge = f + 11.5;
    for s in [-1.0f32, 1.0] {
        let x = if s > 0.0 { x1 + e } else { x0 - e };
        let q = [v3(x, y1 - 0.12, z1 + e), v3(x, y1 - 0.12, z0 - e), v3(-22.0, ridge, z0 - e), v3(-22.0, ridge, z1 + e)];
        k.quad(if s > 0.0 { q } else { [q[1], q[0], q[3], q[2]] });
        let q = q.map(|p| p - Vec3::Y * 0.07);
        k.quad(if s > 0.0 { [q[1], q[0], q[3], q[2]] } else { q });
        k.paint(M::Metal, ZINC);
        k.slab_along(x + s * 0.09, y1 - 0.2, z0 - e, z1 + e);
        for z in [z0 - e, z1 + e] {
            k.bar(v3(x, y1 - 0.16, z), v3(-22.0, ridge - 0.03, z), 0.05, 0.2);
        }
        k.paint(M::Sheet, [0.63, 0.65, 0.66]);
    }
    k.paint(M::Metal, ZINC);
    k.bar(v3(-22.0, ridge + 0.02, z0 - e), v3(-22.0, ridge + 0.02, z1 + e), 0.4, 0.05);

    k.thing("feeder", Kind::Runs, &["feeder legs", "screen house", "hopper"]);
    let (a, b) = (v3(-22.0, f + 1.9, -30.0), v3(-22.0, f + 8.6, -51.8));
    belt(k, a, b, 1.0, [0.54, 0.56, 0.54], false, true);
    walk(k, a.lerp(b, 0.06), a.lerp(b, 0.93), -0.72);
    for t in [0.34, 0.68] {
        k.thing(format!("feeder legs {t}"), Kind::Stands, &["feeder"]);
        trestle(k, a.lerp(b, t) - Vec3::Y * under(a, b), b - a, 1.4, 0.0, &g, GREEN);
    }
    k.thing("feeder foot", Kind::Stands, &["feeder"]);
    k.foot = g(-22.0, -29.5);
    k.paint(M::Concrete, [0.6, 0.59, 0.56]);
    let y = g(-22.0, -30.0);
    k.block(v3(-23.4, y - 0.8, -31.0), v3(-20.6, f + 1.02, -29.2), 0.04);
    for z in [-57.0f32, -53.0] {
        let (a, b) = (v3(-19.6, f + 2.4, z), v3(-9.4, f + 5.0 - if z > -55.0 { 1.0 } else { 0.0 }, if z > -55.0 { -46.0 } else { z }));
        k.thing(format!("side belt {z}"), Kind::Runs, &["screen house", "side legs"]);
        belt(k, a, b, 0.65, [0.54, 0.56, 0.54], false, true);
        k.thing(format!("side legs {z}"), Kind::Stands, &["side belt"]);
        trestle(k, a.lerp(b, 0.66) - Vec3::Y * under(a, b), b - a, 1.05, 0.0, &g, GREEN);
    }

    // ---- belt onto the large heap ----
    let (a, b) = (v3(-18.4, 5.6, 50.0), v3(-11.6, 19.6, -0.5));
    k.thing("heap belt", Kind::Runs, &["heap legs", "feed house"]);
    belt(k, a, b, 0.9, [0.50, 0.52, 0.52], false, true);
    walk(k, a.lerp(b, 0.12), a.lerp(b, 0.985), 0.66);
    for t in [0.3, 0.55, 0.8] {
        k.thing(format!("heap legs {t}"), Kind::Stands, &["heap belt"]);
        trestle(k, a.lerp(b, t) - Vec3::Y * under(a, b), b - a, 1.35, if t > 0.5 { 1.8 } else { 0.0 }, &g, GREEN);
    }
    k.thing("feed house", Kind::Stands, &["heap belt"]);
    let fh = Shed { lo: vec2(-22.4, 47.4), hi: vec2(-14.8, 53.6), foot: 1.3, top: (10.6, 9.9), base: 2.6, out: [0.4, 0.6], wall: [0.62, 0.40, 0.34] };
    fh.build(k, [&[], &[hole(-14.8 + 18.05, 1.95, 3.1, 5.9, Fill::Open), hole(6.2, 1.8, 5.2, 6.4, Fill::Window(3, 2)), hole(6.2, 1.0, 0.0, 2.1, Fill::Door)], &[hole(3.1, 2.2, 5.4, 6.7, Fill::Window(4, 2))], &[hole(3.1, 2.2, 5.4, 6.7, Fill::Window(4, 2))]], &[]);

    // ---- bridge from the upper bench ----
    let (a, b) = (v3(-0.5, 31.0, -1.0), v3(66.0, 42.3, -1.0));
    let d = (b - a).normalize();
    k.thing("bridge", Kind::Runs, &["bridge tower", "crusher house"]);
    belt(k, a + v3(0.4, 0.95, -0.35), b + v3(1.4, 1.15, -0.35), 1.0, [0.54, 0.56, 0.54], false, true);
    let len = (b - a).length();
    let n = 28;
    let col = [0.72, 0.71, 0.66];
    k.paint(M::Metal, col);
    k.wear = 0.36;
    let up = v3(-d.y, d.x, 0.0);
    let at = |t: f32, z: f32, h: f32| a + d * t + up * h + Vec3::Z * z;
    for z in [-1.35, 1.35] {
        for h in [0.0, 2.35] {
            k.girder(at(0.0, z, h), at(len, z, h), 0.18, 0.2);
        }
        for i in 0..=n {
            let t = len * i as f32 / n as f32;
            k.bar(at(t.clamp(0.06, len - 0.06), z, 0.1), at(t.clamp(0.06, len - 0.06), z, 2.25), 0.1, 0.1);
            if i < n {
                let e = len * (i + 1) as f32 / n as f32;
                let (p, q) = if i < n / 2 { (2.25, 0.1) } else { (0.1, 2.25) };
                k.bar(at(t, z, p), at(e, z, q), 0.075, 0.075);
            }
        }
    }
    for i in 0..=n {
        let t = (len * i as f32 / n as f32).clamp(0.06, len - 0.06);
        for h in [0.0, 2.35] {
            k.bar(at(t, -1.35, h), at(t, 1.35, h), 0.1, 0.12);
        }
        if i < n {
            let e = len * (i + 1) as f32 / n as f32;
            k.bar(at(t, -1.35, 2.35), at(e, 1.35, 2.35), 0.05, 0.05);
        }
    }
    k.paint(M::Metal, [0.42, 0.44, 0.44]);
    k.wear = 0.5;
    k.bar(at(0.2, 0.86, 0.12), at(len - 0.2, 0.86, 0.12), 0.8, 0.04);
    k.rail(&[at(0.2, 0.46, 0.14), at(len - 0.2, 0.46, 0.14)]);
    // a hut around the head
    k.paint(M::Sheet, [0.62, 0.64, 0.63]);
    let (l, w) = (4.0, 1.5);
    let (p, q) = (at(0.0, 0.0, 2.6), at(l, 0.0, 2.6));
    k.quad([p + Vec3::Z * w, q + Vec3::Z * w, q - Vec3::Z * w, p - Vec3::Z * w]);
    k.quad([p - Vec3::Z * w, q - Vec3::Z * w, q + Vec3::Z * w, p + Vec3::Z * w].map(|v| v - Vec3::Y * 0.04));
    for s in [-1.0f32, 1.0] {
        let z = Vec3::Z * s * w;
        let r = [at(0.0, 0.0, 0.9) + z, at(l, 0.0, 0.9) + z, q + z, p + z];
        k.quad(if s > 0.0 { r } else { [r[1], r[0], r[3], r[2]] });
        k.quad(if s > 0.0 { [r[1], r[0], r[3], r[2]] } else { r }.map(|v| v - Vec3::Z * s * 0.03));
    }
    let x = 28.0;
    let p = a + d * ((x - a.x) / d.x);
    k.thing("bridge tower", Kind::Stands, &["bridge"]);
    trestle(k, p - Vec3::Y * 0.11, d, 3.0, 2.4, &g, col);
    let (cx, cz) = (75.0, -1.0);
    let f = g(cx, cz) + 0.2;
    k.thing("crusher house", Kind::Stands, &["bridge", "bench belt"]);
    let ch = Shed { lo: vec2(65.4, -5.4), hi: vec2(84.0, 3.4), foot: f - 0.2, top: (f + 9.6, f + 8.6), base: 1.2, out: [0.6, 0.6], wall: PALE };
    let y = a.y + (65.4 - a.x) * d.y / d.x - (f - 0.2);
    ch.build(k, [
        &[hole(6.0, 4.6, 0.0, 5.0, Fill::Shutter(0.5)), win(11.0, 5.4), win(15.0, 5.4), hole(12.0, 1.1, 0.0, 2.2, Fill::Door)],
        &[win(4.0, 5.4), win(9.0, 5.4), win(14.0, 5.4)],
        &[hole(4.4, 5.0, 0.0, 5.2, Fill::Shutter(0.3))],
        &[hole(5.4 - 1.0, 3.3, y - 0.3, y + 2.95, Fill::Open)],
    ], &[]);

    // ---- low belt along the bench ----
    let pts = [vec2(63.0, 8.5), vec2(54.5, 37.0), vec2(46.0, 66.0)];
    let (a, b) = (v3(pts[0].x, g(pts[0].x, pts[0].y).max(g(55.0, 36.0)) + 2.1, pts[0].y), v3(pts[2].x, g(pts[2].x, pts[2].y).max(g(50.0, 50.0)) + 2.0, pts[2].y));
    k.thing("bench belt", Kind::Runs, &["bench legs"]);
    belt(k, a, b, 0.8, [0.42, 0.50, 0.56], true, true);
    for i in 0..7 {
        let q = a.lerp(b, 0.04 + 0.92 * i as f32 / 6.0) - Vec3::Y * under(a, b);
        k.thing(format!("bench legs {i}"), Kind::Stands, &["bench belt"]);
        if q.y - g(q.x, q.z) > 0.6 {
            trestle(k, q, b - a, 1.2, 0.0, &g, GREEN);
        } else {
            k.foot = g(q.x, q.z);
            k.paint(M::Concrete, [0.6, 0.59, 0.56]);
            k.place(v3(q.x, 0.0, q.z), (-(b - a).z).atan2((b - a).x));
            k.block(v3(-0.4, g(q.x, q.z) - 0.8, -0.9), v3(0.4, q.y + 0.02, 0.9), 0.03);
        }
    }
}

// ---- rails ----

fn railway(k: &mut Kit, gr: &Ground) {
    let on = [vec2(-215.0, -376.0), vec2(-202.0, -367.0), vec2(-188.0, -359.0), vec2(-173.0, -350.6), vec2(-147.0, -335.0), vec2(-126.0, -323.0), vec2(-108.5, -311.0), vec2(-91.0, -295.0), vec2(-77.4, -280.0), vec2(-67.0, -264.0), vec2(-55.0, -245.0), vec2(-46.0, -224.0), vec2(-40.0, -205.0), vec2(-35.8, -177.0), vec2(-35.2, -150.0), vec2(-35.4, -127.0), vec2(-35.6, -110.0), vec2(-36.0, -94.0), vec2(-37.4, -78.0), vec2(-39.4, -64.0), vec2(-42.0, -52.0), vec2(-44.6, -42.0)];
    let mut line: Vec<Vec3> = Vec::new();
    let on: Vec<Vec2> = town::smooth_line(&on.map(|p| v3(p.x, 0.0, p.y)), 4.0).iter().map(|p| vec2(p.x, p.z)).collect();
    for w in resample(&on, 4.0) {
        let y = if w.y > -130.0 { gr.at(w.x, w.y).min(0.35).max(0.0) } else { gr.at(w.x, w.y) };
        line.push(v3(w.x, y, w.y));
    }
    // even, as a track is
    let flat: Vec<Vec3> = (0..line.len()).map(|i| {
        let s = &line[i.saturating_sub(3)..(i + 4).min(line.len())];
        v3(line[i].x, s.iter().map(|p| p.y).sum::<f32>() / s.len() as f32 + 0.24, line[i].z)
    }).collect();
    k.thing("track", Kind::Stands, &["wagon", "shunter", "buffer stop"]);
    track(k, &flat);
    let at = |s: f32| {
        // metres from the southern end
        let mut left = s;
        for w in flat.windows(2).rev() {
            let l = w[0].distance(w[1]);
            if left <= l {
                return (w[1].lerp(w[0], left / l), (w[0] - w[1]) / l);
            }
            left -= l;
        }
        (flat[0], (flat[0] - flat[1]).normalize())
    };
    let set = |s: f32, half: f32| {
        // both bogies on the rails
        let (a, b) = (at(s - half).0, at(s + half).0);
        let d = b - a;
        ((a + b) * 0.5, (-d.z).atan2(d.x))
    };
    let (p, yaw) = set(17.0, 1.5);
    k.thing("shunter", Kind::Held, &["track", "wagon 0"]);
    k.twice(|k| shunter(k, p, yaw));
    // a second string waits in the bend
    for i in (0..5).chain(15..21) {
        let (p, yaw) = set(27.2 + i as f32 * 12.5, 3.9);
        k.thing(format!("wagon {i}"), Kind::Held, &["track", "wagon", "shunter"]);
        k.twice(|k| wagon(k, p, yaw, if i == 3 { [0.40, 0.33, 0.28] } else { [0.33, 0.44, 0.37] }, [0.75, 0.6, 0.0, 0.8, 0.5][i % 5]));
    }
    let (p, d) = at(0.6);
    k.thing("buffer stop", Kind::Stands, &["track"]);
    k.place(p, (-d.z).atan2(d.x));
    k.paint(M::Concrete, [0.62, 0.61, 0.58]);
    k.block(v3(-0.6, -0.7, -1.3), v3(0.3, 1.0, 1.3), 0.06);
    k.paint(M::Metal, [0.66, 0.16, 0.12]);
    k.block(v3(0.29, 0.85, -1.2), v3(0.42, 1.2, 1.2), 0.02);
}

// ---- what stands about, each where it would be put ----

fn yard(k: &mut Kit, gr: &Ground) {
    let g = |x: f32, z: f32| gr.at(x, z);
    let on = |x: f32, z: f32| v3(x, g(x, z), z);
    // level with the ground under its four wheels
    let stand = |x: f32, z: f32, yaw: f32, l: f32, w: f32| {
        let (s, c) = yaw.sin_cos();
        let q = |a: f32, b: f32| on(x + c * a + s * b, z - s * a + c * b);
        let (f, r) = ((q(l, w) + q(l, -w)) * 0.5, (q(-l, w) + q(-l, -w)) * 0.5);
        let (i, o) = ((q(l, -w) + q(-l, -w)) * 0.5, (q(l, w) + q(-l, w)) * 0.5);
        let (a, b) = ((f - r).normalize(), (o - i).normalize());
        let up = b.cross(a).normalize();
        let m = macroquad::math::Mat3::from_cols(a, up, a.cross(up));
        Affine3A::from_mat3_translation(m, (f + r) * 0.5)
    };
    type Machine<'a> = (&'a str, (f32, f32), f32, (f32, f32), &'a dyn Fn(&mut Kit));
    let list: [Machine; 18] = [
        ("loader", (-75.5, 34.0), 1.15, (1.65, 1.1), &|k| loader(k, Vec3::ZERO, 0.0)),
        ("tipper yard", (-61.5, -16.5), 2.75, (3.2, 1.0), &|k| tipper(k, Vec3::ZERO, 0.0, [0.80, 0.80, 0.78], true)),
        ("tipper wait", (-46.0, -20.0), 2.95, (3.2, 1.0), &|k| tipper(k, Vec3::ZERO, 0.0, [0.55, 0.13, 0.10], false)),
        ("tipper bench", (72.0, 11.0), 1.45, (3.2, 1.0), &|k| tipper(k, Vec3::ZERO, 0.0, [0.80, 0.80, 0.78], true)),
        ("digger", (-21.0, 31.0), -0.7, (1.7, 1.1), &|k| digger(k, Vec3::ZERO, 0.0, 0.5, [0.16, 0.50, 0.46])),
        ("loader heap", (-59.0, -56.2), 2.5, (1.65, 1.1), &|k| loader(k, Vec3::ZERO, 0.0)),
        ("dumper face", (293.0, 226.0), 1.1, (2.2, 1.5), &|k| dumper(k, false)),
        ("digger face", (286.5, 219.0), 0.75, (1.7, 1.1), &|k| digger(k, Vec3::ZERO, 0.0, 0.5, crate::look::parts::YELLOW)),
        ("dumper road", (343.5, 238.0), 1.95, (2.2, 1.5), &|k| dumper(k, true)),
        ("dumper foot", (-31.0, 172.0), 1.5, (2.2, 1.5), &|k| dumper(k, true)),
        ("loader pit", (-22.0, 140.0), 0.4, (1.65, 1.1), &|k| loader(k, Vec3::ZERO, 0.0)),
        ("tipper way", (-141.0, 157.0), 1.2, (3.2, 1.0), &|k| tipper(k, Vec3::ZERO, 0.0, [0.16, 0.30, 0.46], true)),
        ("tipper heap", (-158.0, 186.0), 0.35, (3.2, 1.0), &|k| tipper(k, Vec3::ZERO, 0.0, [0.80, 0.80, 0.78], false)),
        ("digger heap", (-133.0, 203.0), 2.2, (1.7, 1.1), &|k| digger(k, Vec3::ZERO, 0.0, 0.3, crate::look::parts::YELLOW)),
        ("loader north", (-160.0, -300.0), 0.9, (1.65, 1.1), &|k| loader(k, Vec3::ZERO, 0.0)),
        ("tipper plant", (-94.0, -196.0), 1.9, (3.2, 1.0), &|k| tipper(k, Vec3::ZERO, 0.0, [0.80, 0.80, 0.78], false)),
        ("tipper gate", (-196.0, -28.0), 0.05, (3.2, 1.0), &|k| tipper(k, Vec3::ZERO, 0.0, [0.55, 0.13, 0.10], true)),
        ("digger bench", (74.0, -14.5), 2.9, (1.7, 1.1), &|k| digger(k, Vec3::ZERO, 0.0, -0.4, crate::look::parts::YELLOW)),
    ];
    for (name, (x, z), yaw, (l, w), f) in list {
        k.thing(name, Kind::Stands, &[]);
        let at = stand(x, z, yaw, l, w);
        k.twice(|k| machine(k, at, f));
    }

    // offices, stores and what the fitters need, by the road
    for (i, (x, z, yaw, col, office)) in [(-95.0, -17.4, 0.06, [0.70, 0.69, 0.64], true), (-87.9, -17.2, 0.06, [0.30, 0.40, 0.44], false), (-91.2, -13.4, 0.06, [0.50, 0.27, 0.20], false), (-39.7, -7.8, 1.68, [0.66, 0.66, 0.63], true)].into_iter().enumerate() {
        k.thing(format!("box {i}"), Kind::Stands, &[]);
        cabin_box(k, v3(x, g(x, z) + 0.1, z), yaw, col, office);
    }
    // a tank on its saddles in a tray
    k.thing("diesel tank", Kind::Stands, &[]);
    k.place(on(-83.4, -13.0) + Vec3::Y * 0.02, 0.08);
    k.paint(M::Concrete, [0.6, 0.59, 0.56]);
    k.block(v3(-2.6, -0.5, -1.3), v3(2.6, 0.14, 1.3), 0.04);
    for (a, b) in [(v3(-2.6, 0.14, -1.3), v3(2.6, 0.45, -1.16)), (v3(-2.6, 0.14, 1.16), v3(2.6, 0.45, 1.3)), (v3(-2.6, 0.14, -1.16), v3(-2.46, 0.45, 1.16)), (v3(2.46, 0.14, -1.16), v3(2.6, 0.45, 1.16))] {
        k.block(a, b, 0.02);
    }
    k.paint(M::Metal, [0.62, 0.62, 0.58]);
    k.wear = 0.46;
    k.lathe(v3(-2.05, 1.42, 0.0), Vec3::X, &[(0.0, 0.0), (0.55, 0.07), (0.82, 0.24), (0.86, 0.4), (0.86, 3.7), (0.82, 3.86), (0.55, 4.03), (0.0, 4.1)], 24);
    for x in [-1.2, 1.2] {
        k.slab(&[(x - 0.1, 0.14), (x + 0.1, 0.14), (x + 0.1, 0.9), (x - 0.1, 0.9)], -0.7, 0.7);
    }
    k.paint(M::Metal, [0.15, 0.35, 0.5]);
    k.block(v3(1.7, 0.14, -1.05), v3(2.2, 1.5, -0.88 + 0.35), 0.03);

    let put = |k: &mut Kit, name: &str, i: usize, x: f32, z: f32, yaw: f32, s: f32, down: f32, col: [f32; 3]| {
        k.thing(format!("{name} {i}"), Kind::Stands, &[]);
        let at = stand(x, z, yaw, 0.3, 0.3);
        prop(k, name, at * Affine3A::from_scale(Vec3::splat(s)) * Affine3A::from_translation(-Vec3::Y * down), col);
    };
    // drums beside the tank, on their own patch
    for (i, (x, z)) in [(-80.2, -13.9), (-79.3, -13.7), (-80.0, -13.0), (-79.1, -12.8)].into_iter().enumerate() {
        put(k, "barrel", i, x, z, i as f32 * 1.7, 1.0, 0.01, [[0.5, 0.7, 0.9], [0.9, 0.55, 0.35], [0.5, 0.7, 0.9], [0.8, 0.8, 0.8]][i]);
    }
    put(k, "cabinet", 0, -87.9, -28.0 + 0.6, 1.57, 1.3, 0.02, [1.0; 3]);
    put(k, "tank", 0, -92.8, -19.9, 0.4, 1.4, 0.01, [0.9, 0.9, 0.9]);
    put(k, "tank", 1, -92.1, -19.8, 1.4, 1.4, 0.01, [0.8, 0.4, 0.3]);
    // barriers in a row where the lorries pass the rails and the belt's legs
    for i in 0..7 {
        let t = i as f32 * 1.72;
        put(k, "barrier", i, -51.8 + t * 0.35, -36.0 - t * 0.93, 1.21, 1.0, 0.03, [1.0; 3]);
    }
    for i in 0..4 {
        put(k, "striped", i, -70.2 + i as f32 * 2.1, -26.2 - i as f32 * 0.12, 0.05, 1.0, 0.03, [1.0; 3]);
    }
    // tyres: a stack by the store, a row along the drop of the road
    for i in 0..4 {
        k.thing(format!("tyre {i}"), if i == 0 { Kind::Stands } else { Kind::Held }, &["tyre"]);
        let p = on(-86.6, -10.6);
        prop(k, "tyre", Affine3A::from_translation(p + Vec3::Y * (0.115 + i as f32 * 0.252)) * Affine3A::from_rotation_y(i as f32) * Affine3A::from_rotation_x(FRAC_PI_2) * Affine3A::from_scale(Vec3::splat(1.5)) * Affine3A::from_translation(v3(0.0, -0.3, 0.0)), [1.0; 3]);
    }
    // large blocks keep lorries off the edge of the bench and off the slope
    let mut n = 0;
    for i in 0..16 {
        let t = i as f32 / 15.0;
        let (x, z) = (mix(63.5, 60.5, t) - 6.0 * (t * PI).sin() + 0.8 * dice(i, 1), mix(-46.0, -12.0, t));
        put(k, if i % 2 == 0 { "boulder_a" } else { "boulder_b" }, n, x, z, dice(i, 2) * 6.0, 0.55 + 0.4 * dice(i, 3), 0.25, [0.62, 0.64, 0.66]);
        n += 1;
    }
    for i in 0..6 {
        let (x, z) = (-46.6 + 0.6 * dice(i, 9), 13.0 + i as f32 * 5.2);
        put(k, if i % 3 == 0 { "boulder_b" } else { "boulder_a" }, n, x, z, dice(i, 5) * 6.0, 0.35 + 0.35 * dice(i, 6), 0.2, [0.62, 0.64, 0.66]);
        n += 1;
    }
    // walls of stacked blocks between the kinds of stone
    for (w, (x, z, yaw, l)) in [(-76.0f32, -54.6f32, -0.12f32, 8), (-72.0, -73.0, -0.12, 8), (-71.0, -83.6, -0.12, 8), (-14.5, -47.0 - 4.5, 0.0, 6)].into_iter().enumerate() {
        k.thing(format!("block wall {w}"), Kind::Stands, &[]);
        let y = (0..l).map(|i| g(x + yaw.cos() * 1.62 * i as f32, z - yaw.sin() * 1.62 * i as f32)).fold(f32::MAX, f32::min);
        k.place(v3(x, y, z), yaw);
        for r in 0..3 {
            for i in 0..l - (r % 2) - if r == 2 { 2 } else { 0 } {
                let j = |s: i32| (dice(i as i32 * 7 + r as i32 * 31 + w as i32 * 131, s) - 0.5) * 0.05;
                let c = v3((i as f32 + 0.5 + (r % 2) as f32 * 0.5) * 1.62 + j(1), -0.12 + r as f32 * 0.805, j(2));
                let t = 0.60 + 0.14 * dice(i as i32 + r as i32 * 17, w as i32);
                k.paint(M::Concrete, [t, t * 0.985, t * 0.95]);
                k.block(c - v3(0.795, 0.0, 0.4), c + v3(0.795, 0.8, 0.4), 0.05);
                // the studs they lock with
                k.fine(1, |k| for s in [-0.4, 0.4] {
                    if r == 2 || i == 0 {
                        k.cone(c + v3(s, 0.8, 0.0), c + v3(s, 0.9, 0.0), 0.14, 0.11, 10, true);
                    }
                });
            }
        }
    }
    for (i, (x, z, h, yaw)) in [(-50.5, -26.0, 11.0, 2.6), (-78.0, -7.4, 11.0, 0.8), (-32.0, -45.0, 10.0, 3.4), (58.6, -9.0, 10.0, 0.4)].into_iter().enumerate() {
        k.thing(format!("mast {i}"), Kind::Stands, &[]);
        mast(k, on(x, z), h, yaw);
    }
}

/// Built at the origin, then set down.
fn machine(k: &mut Kit, at: Affine3A, f: &dyn Fn(&mut Kit)) {
    let from = k.v.len();
    f(k);
    for v in &mut k.v[from..] {
        let (p, n) = (at.transform_point3(v.position), at.transform_vector3(v.normal.truncate()).normalize_or_zero());
        let t = if n.x.hypot(n.z) < 0.02 { Vec3::X } else { v3(n.z, 0.0, -n.x).normalize() };
        // the dust it drives through
        let d = 0.72 * (-(v.position.y - 0.25).max(0.0) * 1.05).exp() + 0.10;
        if v.normal.w >= 0.0 {
            for (c, k) in v.color.iter_mut().zip([148.0, 136.0, 118.0]) {
                *c = mix(*c as f32, k, d) as u8;
            }
        }
        v.position = p;
        v.uv = vec2(p.dot(t), -p.dot(n.cross(t)));
        v.normal = n.extend(v.normal.w);
    }
    k.at = Affine3A::IDENTITY;
}

// ---- what grows ----

fn plants(k: &mut Kit, g: &Ground, d: &Data) {
    // boxes around everything built, by squares of 8 m
    let mut full: std::collections::HashMap<(i32, i32), Vec<(Vec3, Vec3)>> = Default::default();
    k.end();
    let cell = |v: f32| (v / 8.0).floor() as i32;
    for t in &k.things {
        if t.kind == Kind::Grows {
            continue;
        }
        // long slanted things in pieces
        for c in k.t[t.from..t.to].chunks(if t.to - t.from > 6000 { 64 } else { 256 }) {
            let b = c.iter().flat_map(|t| t.i).fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |b, i| (b.0.min(k.v[i as usize].position), b.1.max(k.v[i as usize].position)));
            for x in cell(b.0.x - 7.0)..=cell(b.1.x + 7.0) {
                for z in cell(b.0.z - 7.0)..=cell(b.1.z + 7.0) {
                    full.entry((x, z)).or_default().push(b);
                }
            }
        }
    }
    let free = |p: Vec3, r: f32, h: f32| full.get(&(cell(p.x), cell(p.z))).is_none_or(|l| l.iter().all(|(a, b)| p.x < a.x - r || p.x > b.x + r || p.z < a.z - r || p.z > b.z + r || p.y + h < a.y - 0.5 || p.y > b.y + 0.5));
    let list = floats(&d.j["trees"]);
    let wide = &d.wide;
    const SOME: usize = 700;
    let trees = |k: &mut Kit, part: usize| for (i, t) in list.chunks_exact(3).enumerate().skip(part * SOME).take(SOME) {
        let (x, z, h) = (t[0] / 2.0 - 600.0, t[1] / 2.0 - 600.0, t[2] / 6.0);
        let own = x.abs().max(z.abs()) < 127.0;
        let inside = x.abs().max(z.abs()) < HALF - 1.0;
        let foot = v3(x, if inside { g.at(x, z) } else { wide.at(x, z) }, z);
        if inside {
            let q = g.of(x, z);
            let kind = q.kind[q.index(x, z).0].0;
            // stray points over stone, wires and machines are no trees
            if kind != GRASS && h < 12.0 && x < 50.0 || !free(foot, (h * 0.24).clamp(0.6, 6.0), h) {
                continue;
            }
            if (z - TUNNEL.4).abs() < 9.0 && x > TUNNEL.0 - 12.0 && x < TUNNEL.1 + 4.0 {
                continue;
            }
        }
        if !own && h < 3.0 && i % 2 != 0 {
            continue;
        }
        tree(k, foot, h.max(1.2), i as i32, own);
    };
    let n = g.n;
    let tufts = |k: &mut Kit, part: usize| for j in (part * 32..n).take(32) {
        for i in 0..n {
            let q = j * (n + 1) + i;
            let (kind, share, wet) = g.kind[q];
            let s = (j * n + i) as i32;
            let (a, b) = (dice(s, 41), dice(s, 42));
            let (x, z) = (g.lo.x + (i as f32 + a) * 0.5, g.lo.y + (j as f32 + b) * 0.5);
            if x < -104.0 || x > 92.0 || z < -100.0 || z > 72.0 || wet > 40 {
                continue;
            }
            let lush = if kind == GRASS { share as f32 / 255.0 } else { 0.0 };
            let patch = noise2(x / 6.0, z / 6.0, 9.0) * 0.5 + 0.5;
            // weeds hold on in the gravel where nobody drives: at walls
            let edge = if kind == GRASS || patch < 0.62 { 0.0 } else if free(v3(x, g.at(x, z), z), 0.9, 1.0) { 0.0 } else { 0.25 };
            if dice(s, 43) > lush * lush * 0.9 + edge {
                continue;
            }
            let p = v3(x, g.at(x, z), z);
            if !free(p, 0.12, 0.4) {
                continue;
            }
            let c = dice(s, 44);
            let (cell, size) = if lush < 0.6 {
                ([12, 14, 15, 13][(c * 4.0) as usize % 4], 0.55)
            } else if patch > 0.66 {
                ([7, 13, 13, 11, 6][(c * 5.0) as usize % 5], 1.35)
            } else {
                ([8, 9, 10, 8, 9, 11, 15, 12][(c * 8.0) as usize % 8], 1.25)
            };
            let t = 0.85 + 0.3 * dice(s, 46);
            // as green as the ground it stands on
            let c = g.colour(x, z).map(|c| (c / 255.0).powi(2));
            let m = 0.72 * t / c[1].max(0.05);
            let m = if cell == 7 || cell == 13 { m * 0.75 } else { m };
            let tint = [(c[0] * m * 1.15).clamp(0.4, 0.95), 0.72 * t, (c[2] * m).clamp(0.25, 0.7)];
            let nr = g.slope(x, z);
            tuft(k, p, size * (0.75 + 0.6 * dice(s, 45)), cell, s, nr, tint);
        }
    };
    let jobs: Vec<(bool, usize)> = (0..list.len().div_ceil(3 * SOME)).map(|i| (true, i)).chain((0..n.div_ceil(32)).map(|i| (false, i))).collect();
    *k = std::mem::replace(k, Kit::new()).gather(ROOM, &jobs, |(tall, part)| {
        let mut k = Kit::new();
        k.thing(if *tall { "trees" } else { "tufts" }, Kind::Grows, &[]);
        if *tall { trees(&mut k, *part) } else { tufts(&mut k, *part) }
        k
    });
}

/// Ways that are open, and points in something solid.
#[cfg(test)]
pub fn probes() -> (Vec<(Vec3, Vec3)>, Vec<Vec3>) {
    let open = vec![
        // the lorries' tunnel, two halls, under the long belt, under the motorway
        (v3(-90.0, 0.6, 180.0), v3(-22.0, 9.0, 180.0)),
        (v3(-170.0, 2.5, -149.6), v3(-114.0, 2.5, -149.6)),
        (v3(-55.6, 3.0, -106.0), v3(-55.6, 3.0, -140.0)),
        (v3(-64.0, 5.0, -10.0), v3(-64.0, 5.0, -50.0)),
        (v3(-238.0, 6.0, -343.0), v3(-287.0, 6.0, -281.0)),
    ];
    // hillside, hall, a house, a heap
    let shut = vec![v3(120.0, 40.0, 0.0), v3(-320.0, 4.0, 20.0), v3(-190.0, 3.0, -170.0), v3(-69.3, 2.0, -64.4)];
    (open, shut)
}

/// Light of the sky for tools/look_light.py, a few minutes:
/// `LIGHT=/tmp/light cargo test --release bake_quarry -- --ignored`
#[test]
#[ignore]
fn bake_quarry() {
    crate::look::shade::bake(&make().1, &std::env::var("LIGHT").expect("LIGHT: where to write"));
}

/// Nothing clips, floats or flickers.
#[test]
fn built_well() {
    let (_, s) = make();
    let f = crate::look::check::faults(&s.kit, |x, z| s.ground.at(x, z));
    assert!(f.is_empty(), "{} faults:\n{}", f.len(), f.join("\n"));
}
