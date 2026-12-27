//! A small town on a canal, a lake and rice fields between cones of
//! limestone. The ground is surveyed (open data of USGS, tools/look_land.py,
//! docs/PLACES.md); town, lake, garden and pagoda are made up, in the manner
//! of southern China.
use super::scape::*;
use super::*;
use crate::look::kit::{v3, Kind, Kit, Mat as M};
use crate::look::lotus::{self as l, tone, Home};
use crate::look::parts::{self, dice, tree};
use crate::look::{Ground, Scene, ASPHALT, CLIFF, GRASS, GRAVEL, KARSTS};
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use macroquad::math::Affine3A;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::OnceLock;

const NAME: &str = "KarstTown";

pub const COURSES: &[Course] = &include!("karst_courses.in");

/// Quays and streets; the water is at 0.
const QUAY: f32 = 1.4;
/// The canal, from its basin to the lake; half its width, radius of the basin.
const CANAL: [(f32, f32); 6] = [(38.0, -108.0), (34.0, -70.0), (44.0, -38.0), (48.0, -12.0), (70.0, 8.0), (98.0, 29.0)];
const HALF_W: f32 = 5.0;
const BASIN: f32 = 11.0;
/// Bridges, metres along the canal; the gallery over its mouth.
const BRIDGES: [f32; 3] = [22.0, 56.0, 84.0];
const GALLERY: f32 = 141.7;
const DECK: f32 = 4.4;
/// How wide the quays are, to the west and to the east; houses behind them, a lane.
const FRONT: [f32; 2] = [6.2, 4.7];
const DEEP: f32 = 9.0;
const LANE: f32 = 7.6;
/// The roof over the western quay: from, to.
const ARCADE: (f32, f32) = (33.0, 48.6);

const LAKE: (f32, f32, f32, f32) = (134.0, 54.0, 50.0, 42.0);
const PAD: (f32, f32) = (-0.6, -151.4);
/// Every course begins here, before the market.
const START: (f32, f32) = (9.0, -116.0);
const GATE: (f32, f32) = (13.5, -101.0);
const HALL: (f32, f32) = (76.0, -119.0);
/// On the hill west of the lake.
const PAGODA: (f32, f32, f32) = (27.0, 72.0, 26.2);
const ISLAND: (f32, f32) = (119.0, 57.0);
/// Garden: from, to, its height; the line through its round gates.
const GARDEN: [f32; 5] = [82.0, 130.0, 107.0, 135.0, 5.4];
const MOONS: f32 = 121.0;
const POND: (f32, f32) = (94.0, 129.2);
const STAIR: [(f32, f32); 6] = [(66.0, 38.0), (56.0, 42.0), (48.0, 50.0), (46.0, 60.0), (41.0, 67.0), (38.6, 71.0)];

/// Rice: middle, half sizes, height, whether it stands under water.
const PADDIES: [(f32, f32, f32, f32, f32, bool); 13] = [
    (-51.5, 37.0, 10.0, 8.5, 3.5, true), (-29.5, 36.0, 10.5, 9.0, 3.4, false), (-53.0, 57.5, 11.0, 9.5, 3.9, false), (-29.5, 58.0, 11.0, 10.0, 3.8, true), (-55.0, 79.5, 11.0, 10.0, 4.5, true),
    (-31.0, 80.5, 11.5, 10.0, 4.3, false), (-56.0, 102.0, 11.5, 10.0, 5.6, false), (-31.5, 103.0, 11.5, 10.0, 5.3, true), (-55.0, 124.5, 11.0, 10.0, 6.8, false), (-31.5, 125.5, 11.0, 10.0, 6.1, false),
    (-13.0, -166.0, 16.0, 10.0, 0.25, true), (22.0, -167.0, 16.5, 11.0, 0.25, false), (58.0, -168.0, 17.0, 11.0, 0.3, true),
];
/// Farm houses: place, turn, width, depth, floors.
const FARMS: [(f32, f32, f32, f32, f32, u8); 4] = [(-73.0, 47.0, 1.45, 9.0, 7.4, 1), (-74.5, 70.0, 1.62, 8.0, 7.0, 2), (-8.0, 118.0, -1.2, 9.4, 7.6, 1), (153.0, 139.0, 0.35, 9.0, 7.6, 2)];

fn canal() -> &'static [Vec2] {
    static C: OnceLock<Vec<Vec2>> = OnceLock::new();
    C.get_or_init(|| CANAL.iter().map(|p| vec2(p.0, p.1)).collect())
}

/// A place `s` metres along the canal, `o` to the east of its middle, and the way it runs.
fn on(s: f32, o: f32) -> (Vec2, Vec2) {
    let c = canal();
    let mut left = s.max(0.0);
    for (i, w) in c.windows(2).enumerate() {
        let len = w[0].distance(w[1]);
        if left <= len || i + 2 == c.len() {
            let d = (w[1] - w[0]) / len;
            return (w[0] + d * left + vec2(d.y, -d.x) * o, d);
        }
        left -= len;
    }
    unreachable!()
}

/// How far along the canal, and how far east of it.
fn along(p: Vec2) -> (f32, f32) {
    let (mut best, mut s) = ((f32::MAX, 0.0, 0.0), 0.0);
    for w in canal().windows(2) {
        let len = w[0].distance(w[1]);
        let d = (w[1] - w[0]) / len;
        let t = (p - w[0]).dot(d).clamp(0.0, len);
        let q = w[0] + d * t;
        let e = p.distance(q);
        if e < best.0 {
            best = (e, s + t, e * (p - q).dot(vec2(d.y, -d.x)).signum());
        }
        s += len;
    }
    (best.1, best.2)
}

/// Metres from the edge of the quay, inside it is negative.
fn edge(p: Vec2) -> f32 {
    (off_line(canal(), p) - HALF_W).min(p.distance(canal()[0]) - BASIN)
}

/// Metres outside of the lake, about.
fn shore(p: Vec2) -> f32 {
    let q = vec2((p.x - LAKE.0) / LAKE.2, (p.y - LAKE.1) / LAKE.3).length();
    if q > 2.2 {
        return 60.0;
    }
    (q - 1.0) * 46.0 + 3.4 * noise2(p.x / 19.0, p.y / 19.0, 11.0) + 1.1 * noise2(p.x / 5.0, p.y / 5.0, 12.0)
}

/// Yaw that turns z of a part to `d`, and x of it to `d`.
fn facing(d: Vec2) -> f32 {
    d.x.atan2(d.y)
}

fn running(d: Vec2) -> f32 {
    (-d.y).atan2(d.x)
}

/// A house of the town: its middle, where it looks, what it is.
pub struct Lot {
    at: Vec2,
    to: Vec2,
    home: Home,
}

impl Lot {
    /// Metres outside of its walls.
    fn off(&self, p: Vec2) -> f32 {
        let q = p - self.at;
        (q.dot(self.to).abs() - self.home.d * 0.5).max(q.perp_dot(self.to).abs() - self.home.w * 0.5)
    }

    fn corners(&self, more: f32) -> [Vec2; 4] {
        let (a, b) = (vec2(-self.to.y, self.to.x) * (self.home.w * 0.5 + more), self.to * (self.home.d * 0.5 + more));
        [self.at + a + b, self.at + a - b, self.at - a - b, self.at - a + b]
    }

    fn meets(&self, o: &Lot, more: f32) -> bool {
        let (p, q) = (self.corners(more), o.corners(0.0));
        [self.to, vec2(-self.to.y, self.to.x), o.to, vec2(-o.to.y, o.to.x)].iter().all(|n| {
            let r = |c: &[Vec2; 4]| c.iter().map(|c| c.dot(*n)).fold((f32::MAX, f32::MIN), |b, v| (b.0.min(v), b.1.max(v)));
            let (a, b) = (r(&p), r(&q));
            a.0 < b.1 && b.0 < a.1
        })
    }
}

/// Does it stand in the lane between the rows?
fn row_in_lane(lot: &Lot, side: usize) -> bool {
    let mid = HALF_W + FRONT[side] + DEEP + LANE * 0.5;
    let c = lot.corners(0.0);
    (0..4).flat_map(|i| (0..6).map(move |j| (i, j as f32 / 6.0))).any(|(i, t)| {
        let (s, o) = along(c[i].lerp(c[(i + 1) % 4], t));
        s < 128.0 && (o > 0.0) == (side == 1) && (o.abs() - mid).abs() < LANE * 0.5 - 0.1
    })
}

/// The houses: a row on each quay, another one behind the lane.
fn lots() -> &'static [Lot] {
    static L: OnceLock<Vec<Lot>> = OnceLock::new();
    L.get_or_init(|| {
        let mut v: Vec<Lot> = Vec::new();
        for (row, side) in [(0, 0usize), (0, 1), (1, 0), (1, 1), (2, 1)] {
            let mut s = if row == 0 { 13.0 } else { 10.0 };
            let sign = if side == 0 { -1.0f32 } else { 1.0 };
            let mut n = 0;
            while s < 130.0 {
                let i = row * 200 + side as i32 * 100 + n;
                n += 1;
                let d = |c: i32| dice(4000 + i, c);
                // the seventh of its row stands open
                let kind = if (row, side, n) == (0, 1, 3) || (row, side, n) == (1, 0, 5) { 2 } else if row == 0 && d(1) < 0.62 { 1 } else { 0 };
                let wish = if kind == 2 { 7.6 } else { 6.6 + 4.0 * d(2) };
                let deep = if row == 0 { DEEP - 0.9 * d(3) } else { 7.0 + 1.5 * d(3) };
                let from = HALF_W + FRONT[side] + [0.0, DEEP + LANE, DEEP + LANE + 13.0][row as usize];
                // a narrower one where that has no room
                let fit = [wish, 7.0, 5.7].into_iter().filter(|w| *w <= wish).find_map(|w| {
                    let m = s + w * 0.5;
                    let (at, way) = on(m, sign * (from + deep * 0.5));
                    let to = vec2(way.y, -way.x) * -sign;
                    let lot = Lot { at, to, home: Home { w, d: deep, floors: if kind == 2 || d(4) < 0.42 { 1 } else { 2 }, kind, seed: 700 + i } };
                    // cross lanes run on from the bridges
                    let lane = BRIDGES.iter().any(|b| (b - m).abs() < w * 0.5 + 2.9);
                    let out = lot.corners(0.5).iter().any(|c| c.x < -3.0 || c.x > 93.0 || c.y > 14.0 || c.y < -99.0 || edge(*c) < FRONT[side] - 0.9 || shore(*c) < 6.0)
                        // nor in the lanes where the canal bends
                        || row_in_lane(&lot, side)
                        || lot.off(vec2(GATE.0, GATE.1)) < 7.5
                        || [0.0f32, 10.0, 21.0].iter().any(|o| lot.off(on(GALLERY, *o).0) < 5.5);
                    let shut = v.iter().any(|o| o.meets(&lot, 0.55));
                    (!(lane || out || shut)).then_some((lot, m, w))
                });
                let Some((lot, m, w)) = fit else {
                    s += 0.8;
                    n -= 1;
                    continue;
                };
                let yard = row > 0 && d(5) < [0.0, 0.10, 0.30][row as usize];
                if !yard {
                    v.push(lot);
                }
                s = m + w * 0.5 + 0.5 + if d(6) < 0.2 { 1.4 } else { 0.0 };
            }
        }
        v
    })
}

/// Metres outside of what is paved.
fn paved(p: Vec2) -> f32 {
    if p.y > 24.0 || p.x < -5.0 || p.x > 97.0 || p.y < -127.4 + 0.5 * noise2(p.x / 5.0, 0.5, 48.0) {
        return 99.0;
    }
    let (s, o) = along(p);
    let e = edge(p);
    let side = (o > 0.0) as usize;
    let mut d = 99.0f32;
    if s > 9.0 && s < 146.0 {
        d = d.min(e - FRONT[side] - 0.4);
        if s < 128.0 {
            let mid = HALF_W + FRONT[side] + DEEP + LANE * 0.5;
            d = d.min((o.abs() - mid).abs() - 3.0);
        }
        d = d.min(BRIDGES.iter().map(|b| (s - b).abs() - 2.6).fold(99.0, f32::min).max(o.abs() - 27.0));
    }
    d.min(((p.x - 40.0).abs() - 41.0).max((p.y + 118.0).abs() - 17.5)).min(((p.x - PAD.0).abs() - 7.0).max((p.y - PAD.1).abs() - 7.0)).min(((p.x - 4.0).abs() - 2.4).max((p.y + 134.0).abs() - 9.0))
}

fn garden(p: Vec2) -> f32 {
    ((p.x - (GARDEN[0] + GARDEN[1]) * 0.5).abs() - (GARDEN[1] - GARDEN[0]) * 0.5).max((p.y - (GARDEN[2] + GARDEN[3]) * 0.5).abs() - (GARDEN[3] - GARDEN[2]) * 0.5)
}

/// Below 1 in the pond of the garden.
fn pond(p: Vec2) -> f32 {
    ((p.x - POND.0) / 7.6).hypot((p.y - POND.1) / 4.2) + 0.22 * noise2(p.x / 3.1, p.y / 3.1, 16.0)
}

/// Metres outside of a rice field, and which.
fn paddy(p: Vec2) -> (f32, usize) {
    PADDIES.iter().enumerate().map(|(i, f)| (((p.x - f.0).abs() - f.2).max((p.y - f.1).abs() - f.3), i)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap()
}

/// Ground around the town, 1.4 m over the water.
fn town(p: Vec2) -> f32 {
    ((p.x - 45.0).abs() - 50.0).max((p.y + 59.0).abs() - 81.0)
}

fn cap(p: Vec2) -> f32 {
    let mut h = f32::MAX;
    if p.x > 15.0 && p.x < 200.0 && p.y > -125.0 && p.y < 120.0 {
        let e = edge(p);
        if e < 0.40 {
            return -1.7 + 0.12 * noise2(p.x / 2.6, p.y / 2.6, 13.0);
        }
        h = QUAY - 0.02 + (e - 1.2).max(0.0) * 0.5 + (e - 16.0).max(0.0) * 4.0;
        let d = shore(p);
        let bed = if d < 0.0 { -0.15 - 1.75 * smooth(0.0, -9.0, d) } else { -0.15 + 0.40 * d * smooth(-1.0, 5.0, d) + (d - 14.0).max(0.0) * 4.0 };
        h = h.min(bed);
    }
    h
}

fn dig(p: Vec2) -> f32 {
    let (d, i) = paddy(p);
    if d < 1.0 {
        // dikes of earth between the fields, trodden uneven
        let up = 0.34 + 0.07 * noise2(p.x / 2.1, p.y / 2.1, 14.0) + if PADDIES[i].5 { 0.06 } else { 0.0 };
        return -up * smooth(1.0, 0.45, d) * smooth(-0.45, 0.1, d);
    }
    if garden(p) < 0.0 {
        return 0.95 * smooth(1.06, 0.72, pond(p));
    }
    if town(p) < 0.0 && edge(p) > 1.2 {
        let bare = smooth(0.0, 1.2, paved(p));
        return 0.02 + (0.10 + 0.14 * noise2(p.x / 6.0, p.y / 6.0, 15.0)) * bare;
    }
    0.0
}

fn blend(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| mix(a[i], b[i], t.clamp(0.0, 1.0)))
}

/// Green nearly everywhere, grey rock where it is steep, red earth on tracks.
fn soil(c: [f32; 3], steep: f32, p: Vec2) -> (u8, f32) {
    let n = |a: f32, k: f32| noise2(p.x / a, p.y / a, k);
    let green = smooth(-20.0, 4.0, c[1] - c[0] + 9.0 * n(13.0, 21.0) + 7.0 * n(3.1, 22.0));
    if steep > 1.50 + 0.30 * n(9.0, 23.0) + 0.16 * n(2.7, 25.0) {
        (CLIFF, 1.0)
    } else if green > 0.35 {
        (GRASS, 0.35 + 0.6 * smooth(0.35, 0.8, green))
    } else {
        (GRAVEL, 0.06 + 0.5 * smooth(-0.3, 0.4, n(4.0, 24.0)))
    }
}

fn own(p: Vec2) -> Option<Own> {
    let n = |a: f32, k: f32| noise2(p.x / a, p.y / a, k);
    let rough = 0.6 * n(1.7, 31.0) + 0.3 * n(0.6, 32.0);
    let make = |kind: u8, share: f32, col: [f32; 3], much: f32, short: bool| Some(Own { kind, share, col, much, short });
    // rice
    let (d, i) = paddy(p);
    if d < 1.1 {
        let f = PADDIES[i];
        if d + 0.25 * rough > 0.0 {
            let much = smooth(1.1, 0.6, d);
            return if n(2.3, 33.0) + 0.5 * n(0.7, 34.0) > 0.12 { make(GRAVEL, 0.06, [122.0, 98.0, 72.0], much, true) } else { make(GRASS, 0.85, [104.0, 112.0, 62.0], much, false) };
        }
        let mud = blend([92.0, 78.0, 60.0], [70.0, 62.0, 50.0], 0.5 + n(3.0, 35.0));
        return make(GRAVEL, 0.05, if f.5 { mud } else { blend(mud, [104.0, 112.0, 58.0], 0.45) }, 0.95, true);
    }
    let g = garden(p);
    if g < 0.6 {
        let path = ((p.y - MOONS).abs() - 1.9).min(((p.x - 94.0).abs() - 1.7).max(p.y - MOONS)).min(vec2(p.x - 118.0, p.y - MOONS).length() - 7.4);
        if path + 0.5 * rough < 0.0 {
            return make(ASPHALT, 0.85 + 0.3 * n(2.7, 36.0), blend([148.0, 143.0, 130.0], [112.0, 112.0, 88.0], 0.4 + n(3.3, 37.0)), 0.95, true);
        }
        if pond(p) < 1.02 {
            return make(GRAVEL, 0.3, [84.0, 80.0, 58.0], 0.95, true);
        }
        let moss = n(4.4, 38.0) + 0.5 * n(1.3, 39.0);
        return if moss > -0.12 { make(GRASS, 0.55 + 0.4 * smooth(-0.1, 0.3, moss), blend([98.0, 108.0, 58.0], [78.0, 98.0, 48.0], 0.5 + moss), 0.9, false) } else { make(GRAVEL, 0.55, [150.0, 142.0, 124.0], 0.9, true) };
    }
    let e = edge(p);
    if e < 0.6 {
        return make(GRAVEL, 0.3, [88.0, 86.0, 66.0], 0.95, true);
    }
    let t = town(p) + 2.0 * rough;
    if t < 1.5 && shore(p) > 4.0 {
        let much = smooth(1.5, -3.0, t);
        let d = paved(p) + 0.8 * rough;
        if d < 0.0 {
            // slabs, worn pale where people walk, moss and earth along the sides
            let worn = smooth(-0.2, -1.6, d) * (0.55 + 0.5 * n(5.0, 41.0));
            let c = blend([128.0, 124.0, 110.0], [160.0, 154.0, 141.0], worn + 0.25 * n(1.6, 42.0));
            let c = blend(c, [98.0, 102.0, 74.0], 0.75 * smooth(0.12, 0.55, n(3.7, 43.0) + 0.4 * n(1.1, 44.0)) * (1.0 - 0.6 * worn));
            // (the market ends in trodden earth)
            return make(ASPHALT, 0.72 + 0.35 * worn + 0.25 * n(2.2, 45.0), c, much, true);
        }
        let lush = 0.5 + 0.7 * n(8.0, 46.0) + 0.35 * n(2.1, 47.0) + 0.05 * d.min(6.0);
        return if lush > 0.5 { make(GRASS, 0.35 + 0.6 * smooth(0.5, 0.95, lush), blend([116.0, 112.0, 70.0], [90.0, 106.0, 54.0], lush), 0.8 * much, false) } else { make(GRAVEL, 0.06 + 0.4 * smooth(-0.2, 0.4, n(2.9, 48.0)), blend([134.0, 110.0, 84.0], [108.0, 90.0, 68.0], 0.5 + n(3.9, 49.0)), 0.85 * much, true) };
    }
    let w = shore(p) + 1.2 * rough;
    if w < 1.4 {
        return make(GRAVEL, 0.25 + 0.5 * smooth(-0.2, 0.4, n(3.1, 51.0)), blend([132.0, 116.0, 90.0], [82.0, 78.0, 58.0], smooth(1.4, -2.0, w)), 0.9, true);
    }
    None
}

fn ways() -> Vec<Vec<Vec2>> {
    let l = |l: &[(f32, f32)]| l.iter().map(|p| vec2(p.0, p.1)).collect::<Vec<_>>();
    vec![
        // around the hill to the fields, on to the garden and the other houses
        l(&[(-2.0, -126.0), (-22.0, -138.0), (-60.0, -148.0), (-120.0, -80.0), (-128.0, -40.0), (-90.0, -10.0), (-68.0, 18.0), (-68.5, 48.0), (-69.0, 90.0), (-70.0, 136.0), (-40.0, 141.0), (-6.0, 131.0), (30.0, 118.0), (62.0, 113.0), (78.0, 121.0)]),
        l(&[(134.0, 121.0), (146.0, 128.0), (176.0, 128.0), (240.0, 150.0), (330.0, 160.0), (470.0, 170.0)]),
        l(&[(66.0, 38.0), (78.0, 46.0), (81.0, 70.0), (76.0, 92.0), (77.0, 112.0)]),
        l(&[(-120.0, -80.0), (-190.0, -90.0), (-300.0, -110.0), (-470.0, -120.0)]),
        l(&[(76.0, -138.0), (84.0, -152.0), (92.0, -200.0), (60.0, -300.0), (40.0, -470.0)]),
    ]
}

fn spec() -> Spec {
    let flat = |x: f32, z: f32, yaw: f32, a: f32, b: f32, y: f32, rim: f32| Flat { x, z, yaw, a, b, y, rim, worn: 0.0 };
    let (gp, gd) = on(GALLERY, -(13.0 + 3.6));
    let mut flats = vec![
        flat(45.0, -59.0, 0.0, 50.0, 81.0, QUAY, 10.0),
        flat(gp.x, gp.y, running(vec2(gd.y, -gd.x)), 3.4, 4.0, DECK, 7.0),
        flat(PAGODA.0, PAGODA.1, 0.0, 11.0, 11.0, PAGODA.2 - 0.8, 7.0),
        flat((GARDEN[0] + GARDEN[1]) * 0.5, (GARDEN[2] + GARDEN[3]) * 0.5, 0.0, (GARDEN[1] - GARDEN[0]) * 0.5 + 1.5, (GARDEN[3] - GARDEN[2]) * 0.5 + 1.5, GARDEN[4], 8.0),
    ];
    flats.push(flat(PAD.0, PAD.1, 0.0, 8.0, 8.0, QUAY, 9.0));
    // before the garden
    flats.push(flat(74.0, MOONS, 0.0, 7.0, 4.0, GARDEN[4], 5.0));
    flats.extend(PADDIES.map(|f| flat(f.0, f.1, 0.0, f.2 + 0.9, f.3 + 0.9, f.4, 2.4)));
    flats.extend(FARMS.map(|f| flat(f.0, f.1, f.2, f.3 * 0.5 + 1.5, f.4 * 0.5 + 2.5, f32::NAN, 5.0)));
    let mut lakes = vec![[0.0, 20.0, -122.0, 62.0, 14.0], [0.0, 62.0, -4.0, 192.0, 106.0]];
    lakes.push([GARDEN[4] - 0.12, POND.0 - 8.5, POND.1 - 5.1, POND.0 + 8.5, POND.1 + 5.1]);
    // fields under water shine like puddles
    let mut pools = vec![[-0.5, -112.0, 2.4, 1.4, 0.7], [84.0, -60.0, 2.2, 3.6, 0.2], [58.0, -128.0, 2.8, 1.3, 0.1]];
    pools.extend(PADDIES.iter().filter(|f| f.5).map(|f| [f.0, f.1, f.2 + 0.4, f.3 + 0.4, SQUARE]));
    Spec {
        name: NAME,
        style: &KARSTS,
        sheet: 1,
        flats,
        ways: ways().into_iter().map(|line| Way { line, w: 1.7, kind: GRAVEL, col: [150.0, 118.0, 88.0] }).collect(),
        crags: 1.0,
        crag_at: |_| 1.0,
        treads: 0.0,
        pools,
        rubble: vec![],
        clear: std::iter::once([PAD.0, PAD.1, 14.0]).chain([[PAGODA.0, PAGODA.1, 26.0], [ISLAND.0, ISLAND.1, 12.0], [106.0, 114.0, 24.0], [92.0, 126.0, 14.0], [120.0, 126.0, 14.0]]).chain(STAIR.map(|p| [p.0, p.1, 4.5])).chain((0..8).map(|i| [45.0, -130.0 + 20.0 * i as f32, 48.0])).collect(),
        stones: (0.10, [0.52, 0.50, 0.46]),
        kind: soil,
        own,
        dig,
        cap,
        firs: 0.0,
        grass: true,
        sharp: (v3(-8.0, -2.0, -140.0), v3(136.0, 64.0, 136.0)),
        around: [[0.10, 0.17, 0.07], [0.24, 0.30, 0.13], [0.42, 0.41, 0.37]],
        bare: 2000.0,
        lakes,
    }
}

pub(super) fn plan() -> Plan {
    let water = spec().lakes.iter().enumerate().map(|(i, l)| {
        let col = if i < 2 { Color::new(0.07, 0.17, 0.21, 1.0) } else { Color::new(0.14, 0.22, 0.27, 1.0) };
        (v3((l[1] + l[3]) * 0.5, l[0] - 0.5, (l[2] + l[4]) * 0.5), v3(l[3] - l[1], 1.0, l[4] - l[2]), col)
    }).collect();
    super::scape::plan(make(), water, (vec2(PAD.0, PAD.1), vec2(0.27, 0.96)))
}

/// Corners and triangles of all of it, a little more than there are.
const ROOM: (usize, usize) = (3_600_000, 2_100_000);

pub(super) fn make() -> (Vec<f32>, Scene) {
    let mut d = data(NAME);
    let mut s = spec();
    let g = ground(&mut d, &mut s);
    let jobs: Vec<usize> = (0..21).collect();
    let mut kit = Kit::new().gather(ROOM, &jobs, |job| {
        let mut k = Kit::new();
        match job {
            0 => quays(&mut k),
            1 => crossings(&mut k, &g),
            2 => {
                k.thing("pagoda", Kind::Stands, &[]);
                k.place(v3(PAGODA.0, PAGODA.2, PAGODA.1), 0.0);
                l::pagoda(&mut k, -4.5);
            }
            3 => lakeside(&mut k, &g),
            4 => walled(&mut k),
            5 => square(&mut k, &g),
            6 => small(&mut k, &g),
            7 => afloat(&mut k),
            20 => lanterns(&mut k, &g),
            8 => {
                for (i, f) in FARMS.iter().enumerate() {
                    k.thing(format!("house farm {i}"), Kind::Stands, &[]);
                    k.place(v3(f.0, g.at(f.0, f.1), f.1), f.2);
                    l::home(&mut k, &Home { w: f.3, d: f.4, floors: f.5, kind: 0, seed: 950 + i as i32 });
                }
            }
            _ => {
                for (i, h) in lots().iter().enumerate().filter(|(i, _)| i % 11 == job - 9) {
                    k.thing(format!("house {i}"), Kind::Stands, &["arcade"]);
                    k.place(v3(h.at.x, QUAY, h.at.y), facing(h.to));
                    l::home(&mut k, &h.home);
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

/// Walls along the water, a kerb of slabs on them, steps down.
fn quays(k: &mut Kit) {
    k.thing("quay", Kind::Stands, &["quay", "landing", "bridge", "gallery"]);
    k.place(Vec3::ZERO, 0.0);
    let mut line = canal().to_vec();
    let d = (line[1] - line[0]).normalize();
    line[0] += d * (BASIN * BASIN - HALF_W * HALF_W).sqrt();
    let c = canal()[0];
    let from = (HALF_W / BASIN).asin();
    let turn = (-d.x).atan2(d.y);
    let round: Vec<Vec2> = (0..=18).map(|i| { let a = from + turn + (TAU - 2.0 * from) * i as f32 / 18.0; c + BASIN * vec2(-a.sin(), a.cos()) }).collect();
    let fine = |l: &[Vec2]| resample(l, 6.0);
    for (line, sides) in [(fine(&line), &[1.0f32, -1.0][..]), (round, &[1.0][..])] {
        for s in sides {
            let o = |a: f32, b: f32| { let e = if line.len() == 19 { 0.0 } else { HALF_W }; if *s > 0.0 { (e + a, e + b) } else { (-e - b, -e - a) } };
            let from = k.v.len();
            k.paint(M::Stone, tone(l::STONE, 0.95));
            k.foot = 0.0;
            l::band(k, &line, o(0.0, 0.9), (-2.2, QUAY - 0.05));
            k.weather(from, M::Stone, 0.0, QUAY);
            k.paint(M::Stone, tone(l::STONE, 1.12));
            l::band(k, &line, o(-0.07, 0.98), (QUAY - 0.05, QUAY + 0.05));
        }
    }
    for (i, (s, side)) in [(33.0f32, 1.0f32), (68.0, -1.0), (99.0, 1.0), (116.0, -1.0)].into_iter().enumerate() {
        let (p, d) = on(s, side * HALF_W);
        k.thing(format!("landing {i}"), Kind::Stands, &["quay"]);
        k.place(v3(p.x, 0.0, p.y), facing(vec2(d.y, -d.x) * -side));
        l::landing(k, QUAY);
    }
}

/// Bridges, the gallery, the roof over the quay.
fn crossings(k: &mut Kit, g: &Ground) {
    for (i, (s, high)) in BRIDGES.into_iter().zip([4.3f32, 4.6, 4.2]).enumerate() {
        let (p, d) = on(s, 0.0);
        k.thing(format!("bridge {i}"), Kind::Stands, &["quay"]);
        k.place(v3(p.x, 0.0, p.y), running(vec2(d.y, -d.x)));
        l::hump_bridge(k, 4.75, high, 13.0, QUAY - 0.03, 1.75 + 0.25 * (i == 1) as u8 as f32);
    }
    let (p, d) = on(GALLERY, 0.0);
    let n = vec2(d.y, -d.x);
    k.thing("gallery", Kind::Stands, &["quay", "stairs"]);
    k.place(v3(p.x, DECK, p.y), running(n));
    l::gallery(k, 26.0, &[-6.9, 6.9], -DECK - 0.4);
    k.thing("stairs", Kind::Stands, &["gallery", "quay"]);
    let q = p + n * 13.01;
    k.place(v3(q.x, DECK, q.y), running(n));
    l::steps(k, DECK - g.at(q.x + n.x * 6.0, q.y + n.y * 6.0), 6.4, 4.6);
    k.thing("stairs to the hill", Kind::Stands, &["gallery"]);
    let q = p - n * 13.01;
    k.place(v3(q.x, DECK, q.y), running(-n));
    k.paint(M::Stone, l::STONE);
    k.block(v3(0.0, -0.8, -2.6), v3(1.6, -0.01, 2.6), 0.02);
    // in as many straight pieces as the canal has
    k.thing("arcade", Kind::Stands, &["arcade", "quay", "house"]);
    let c = canal();
    let bend = c[0].distance(c[1]);
    for (a, b) in [(ARCADE.0, bend - 0.9), (bend + 0.9, ARCADE.1)] {
        let (p, d) = on(a, -(HALF_W + 3.35));
        k.place(v3(p.x, QUAY, p.y), running(d));
        l::arcade(k, b - a);
    }
}

fn lakeside(k: &mut Kit, g: &Ground) {
    k.thing("pavilion", Kind::Stands, &["causeway"]);
    k.place(v3(ISLAND.0, 0.85, ISLAND.1), PI / 6.0);
    l::pavilion(k, 6, 5.1, 4.1, -3.2, &[1, 4], true);
    k.thing("causeway", Kind::Stands, &["pavilion"]);
    k.place(Vec3::ZERO, 0.0);
    let line = CAUSEWAY.map(|p| vec2(p.0, p.1));
    l::zigzag(k, &line, 0.82, -2.4);
    // a pole with a lantern at every bend
    for (i, w) in line.windows(3).enumerate() {
        let out = ((w[1] - w[0]).normalize() - (w[2] - w[1]).normalize()).normalize();
        k.thing(format!("lantern at the bend {i}"), Kind::Held, &["causeway"]);
        let p = w[1] + out * 0.55;
        k.place(v3(p.x, 0.80, p.y), running(out));
        l::lamp_pole(k, 2.5, 40 + i as i32);
    }
    // stones up the hill
    k.thing("way up", Kind::Stands, &[]);
    let line = resample(&STAIR.map(|p| vec2(p.0, p.1)), 0.52);
    for (i, w) in line.windows(2).enumerate() {
        let d = (w[1] - w[0]).normalize_or_zero();
        let (p, r) = (w[0], |c: i32| dice(i as i32, 900 + c));
        // (no two that touch lie at the same height)
        let up = (g.at(p.x, p.y) / 0.105).round() * 0.105 + 0.015 * (i % 7) as f32;
        k.place(v3(p.x, up, p.y), running(d) + 0.08 * (r(1) - 0.5));
        k.paint(M::Stone, tone(l::STONE, 0.85 + 0.3 * r(2)));
        k.block(v3(-0.29, -0.40 - 0.1 * r(5), -0.85 - 0.12 * r(3)), v3(0.29, 0.04, 0.85 + 0.12 * r(4)), 0.02);
    }
}

fn walled(k: &mut Kit) {
    let [x0, x1, z0, z1, y] = GARDEN;
    let mut wall = |i: usize, x: f32, z: f32, yaw: f32, len: f32, h: f32, moon: Option<f32>| {
        k.thing(format!("garden {i}"), Kind::Stands, &["garden"]);
        k.place(v3(x, y, z), yaw);
        l::garden_wall(k, len, h, -1.4, moon, i as i32);
    };
    let (w, d) = (x1 - x0, z1 - z0);
    wall(0, x0, z0, 0.0, w, 3.3, Some(94.0 - x0));
    wall(1, x0, z1, 0.0, w, 3.3, None);
    for (i, x) in [x0, 106.0, x1].into_iter().enumerate() {
        // (these stop at the others)
        wall(2 + i, x, z0 + 0.19, -FRAC_PI_2, d - 0.38, if i == 1 { 3.05 } else { 3.2 }, Some(MOONS - z0 - 0.19));
    }
    k.thing("tea house", Kind::Stands, &[]);
    k.place(v3(118.0, y + 0.12, MOONS), PI / 6.0);
    l::pavilion(k, 6, 5.0, 4.2, -0.9, &[1, 4], false);
    // rocks set on end, as scholars liked them
    let mut n = 0;
    for (x, z, e) in [(90.5, 111.0, 1.5f32), (99.8, 116.0, 1.1), (101.0, 110.6, 1.9), (84.4, 126.4, 1.7), (103.4, 132.0, 1.3), (102.6, 125.6, 1.0), (124.8, 111.6, 1.8), (127.0, 113.4, 1.0), (110.6, 131.0, 1.5)] {
        for j in 0..2 {
            let d = |c: i32| dice(n, 930 + c);
            k.thing(format!("rock {n}"), Kind::Stands, &["rock"]);
            let s = e * if j == 0 { 0.62 } else { 0.40 };
            let at = Affine3A::from_scale_rotation_translation(v3(s * 0.8, s * (1.5 - 0.5 * j as f32), s * 0.8), Quat::from_rotation_y(6.28 * d(1)) * Quat::from_rotation_z(0.3 * (d(2) - 0.5)), v3(x + 0.9 * j as f32 * e, y - 0.12 * s, z + 0.5 * j as f32));
            k.place(Vec3::ZERO, 0.0);
            parts::prop(k, if j == 0 { "boulder_a" } else { "boulder_b" }, at, [0.60, 0.60, 0.58]);
            n += 1;
        }
    }
}

const BOOTHS: [(f32, f32, f32); 11] = [(65.5, -133.4, 0.05), (39.0, -134.5, -0.08), (80.0, -101.5, 3.2), (3.0, -110.0, 1.5), (54.5, -133.0, 0.1), (60.0, -132.6, -0.1), (45.0, -134.0, 0.05), (24.0, -133.5, 0.15), (18.0, -134.0, -0.05), (57.5, -105.0, 3.0), (-1.5, -118.0, 1.6)];

fn square(k: &mut Kit, g: &Ground) {
    k.thing("hall", Kind::Stands, &[]);
    k.place(v3(HALL.0, QUAY + 0.75, HALL.1), -FRAC_PI_2);
    l::hall(k, -1.4);
    k.thing("street gate", Kind::Stands, &[]);
    k.place(v3(GATE.0, QUAY, GATE.1), 0.0);
    l::street_gate(k);
    for (i, (x, z, yaw)) in BOOTHS.into_iter().enumerate() {
        k.thing(format!("booth {i}"), Kind::Stands, &[]);
        k.place(v3(x, g.at(x, z), z), yaw);
        l::booth(k, i as i32);
    }
    for (i, (x, z, _)) in OLD.into_iter().enumerate() {
        k.thing(format!("planter {i}"), Kind::Stands, &[]);
        k.place(v3(x, QUAY, z), 0.2 * i as f32);
        l::planter(k, 1.7);
    }
}

/// Old trees of the square.
const OLD: [(f32, f32, f32); 4] = [(31.0, -136.0, 8.6), (73.5, -134.8, 7.6), (24.5, -96.5, 7.0), (4.5, -102.0, 7.6)];

/// What people left before their doors and behind the houses.
fn small(k: &mut Kit, g: &Ground) {
    let mut n = 0;
    let mut put = |p: Vec2, yaw: f32, what: usize| {
        k.thing(format!("thing {n}"), Kind::Stands, &[]);
        k.place(v3(p.x, g.at(p.x, p.y), p.y), yaw);
        l::things(k, what, 60 + n);
        n += 1;
    };
    for (i, h) in lots().iter().enumerate() {
        let d = |c: i32| dice(i as i32, 960 + c);
        let x = vec2(h.to.y, -h.to.x);
        if d(1) < 0.55 && h.home.kind != 2 {
            // at the wall, beside the door
            let p = h.at + h.to * (h.home.d * 0.5 + 1.05) + x * (d(2) - 0.5) * (h.home.w - 3.4);
            put(p, facing(h.to), [0, 1, 5, 1][(d(3) * 3.99) as usize]);
        }
        let p = h.at - h.to * (h.home.d * 0.5 + 1.5) + x * (d(4) - 0.5) * (h.home.w - 3.6);
        if d(5) < 0.6 && h.home.kind != 2 && lots().iter().all(|o| o.off(p) > 1.2) && paved(p) > 0.3 && town(p) < -1.0 && edge(p) > 3.0 {
            put(p, facing(h.to), [0, 2, 3, 1][(d(6) * 3.99) as usize]);
        }
    }
    for (x, z, yaw, what) in [(50.0, -131.0, 0.4, 4), (15.0, -121.0, 1.2, 1), (63.0, -110.5, 1.6, 5), (63.0, -127.5, 1.6, 5), (-66.0, 61.0, 0.3, 2), (-4.0, 109.0, 0.6, 4), (30.0, -121.5, 0.2, 0), (20.0, -108.0, 0.4, 5)] {
        put(vec2(x, z), yaw, what);
    }
}

/// Lanterns: on lines along the quays, on poles around the lake and at the
/// causeway, and some set out on the water.
fn lanterns(k: &mut Kit, g: &Ground) {
    let mut n = 0;
    for side in [-1.0f32, 1.0] {
        let mut row: Vec<Vec3> = Vec::new();
        let mut put = |row: &mut Vec<Vec3>, n: &mut i32| {
            if row.len() > 1 {
                k.thing(format!("lanterns {n}"), Kind::Held, &["quay"]);
                k.place(Vec3::ZERO, 0.0);
                l::lamp_line(k, row, 3.1, 0.2, 400 + 20 * *n);
            }
            row.clear();
            *n += 1;
        };
        for i in 0..23 {
            let s = 12.0 + 5.4 * i as f32;
            let shut = BRIDGES.iter().any(|b| (s - b).abs() < 3.6)
                || [(33.0f32, 1.0f32), (68.0, -1.0), (99.0, 1.0), (116.0, -1.0)].iter().any(|q| q.1 == side && (s - q.0).abs() < 2.6)
                // the arcade has its own, and one flies in and out there
                || side < 0.0 && s > 23.0 && s < 55.0;
            let p = on(s, side * (HALF_W + 0.45)).0;
            if shut {
                put(&mut row, &mut n);
                continue;
            }
            if row.last().is_some_and(|q| q.distance(v3(p.x, QUAY + 0.05, p.y)) > 8.0) {
                put(&mut row, &mut n);
            }
            row.push(v3(p.x, QUAY + 0.05, p.y));
        }
        put(&mut row, &mut n);
    }
    // around the lake, a pace from the water
    let mid = vec2(LAKE.0, LAKE.1);
    let mut last = vec2(-999.0, 0.0);
    for i in 0..720 {
        let a = TAU * i as f32 / 720.0;
        let Some(p) = (0..240).map(|j| mid + vec2(a.cos(), a.sin()) * (20.0 + 0.25 * j as f32)).find(|p| shore(*p) > 1.7) else { continue };
        let y = g.at(p.x, p.y);
        if p.distance(last) < 7.5 || y < 0.12 || y > 3.0 || edge(p) < 3.0 || lane(p) || shore(p) > 3.0 {
            continue;
        }
        last = p;
        k.thing(format!("lantern {i}"), Kind::Stands, &[]);
        k.place(v3(p.x, y, p.y), running(mid - p) + 0.3 * (dice(i, 971) - 0.5));
        l::lamp_pole(k, 2.5 + 0.3 * dice(i, 972), i);
    }
    // around the basin, where nobody flies in or out
    for (i, a) in [-0.55f32, -0.05, 0.45, 0.95, 2.25, 2.70].into_iter().enumerate() {
        let p = canal()[0] + (BASIN + 1.7) * vec2(a.cos(), a.sin());
        k.thing(format!("lantern at the basin {i}"), Kind::Stands, &[]);
        k.place(v3(p.x, g.at(p.x, p.y), p.y), running(vec2(a.cos(), a.sin()) * -1.0));
        l::lamp_pole(k, 2.9, 60 + i as i32);
    }
    // set out on the water, most of them together
    let mut set: Vec<Vec2> = Vec::new();
    for i in 0..90 {
        let d = |c: i32| dice(i, 980 + c);
        let c = [(108.0, 40.0), (139.0, 45.0), (131.0, 70.0), (101.0, 78.0), (157.0, 58.0), (119.0, 36.0)][i as usize % 6];
        let far = 13.0 * d(1).powf(0.7);
        let p = vec2(c.0, c.1) + far * vec2((TAU * d(2)).cos(), (TAU * d(2)).sin());
        if shore(p) > -2.2 || p.distance(vec2(ISLAND.0, ISLAND.1)) < 7.6 || off_line(&CAUSEWAY.map(|p| vec2(p.0, p.1)), p) < 1.7 || set.iter().any(|q| q.distance(p) < 1.1) {
            continue;
        }
        set.push(p);
        k.thing(format!("light {i}"), Kind::Floats, &["light", "raft"]);
        k.place(v3(p.x, 0.0, p.y), TAU * d(3));
        l::afloat(k, i);
    }
}

const CAUSEWAY: [(f32, f32); 6] = [(84.5, 73.0), (95.0, 72.0), (95.0, 64.0), (104.5, 64.0), (104.5, 57.0), (113.4, 57.0)];

fn afloat(k: &mut Kit) {
    for (i, (s, o, roof)) in [(14.0f32, 3.6f32, true), (30.5, -3.6, false), (44.0, 3.7, true), (63.0, 3.6, true), (74.0, -3.7, true), (93.0, -3.6, false), (106.0, 3.7, true), (122.0, 3.6, false), (127.0, -3.6, true)].into_iter().enumerate() {
        let (p, d) = on(s, o);
        k.thing(format!("boat {i}"), Kind::Floats, &[]);
        k.place(v3(p.x, 0.0, p.y), running(d) + 0.06 * (dice(i as i32, 8) - 0.5) + if i % 2 == 0 { PI } else { 0.0 });
        l::sampan(k, roof, i as i32);
    }
    for (i, (x, z, yaw, raft)) in [(32.0, -114.0, 0.7, false), (45.0, -111.0, 2.2, true), (103.0, 47.0, 0.5, true), (131.0, 34.0, 2.6, true), (147.0, 66.0, 1.1, false), (110.0, 78.0, 2.9, true), (126.0, 62.0, 1.8, false)].into_iter().enumerate() {
        k.thing(format!("raft {i}"), Kind::Floats, &[]);
        k.place(v3(x, 0.0, z), yaw);
        if raft { l::raft(k, 20 + i as i32) } else { l::sampan(k, i % 3 == 0, 20 + i as i32) }
    }
    k.thing("wheel", Kind::Stands, &[]);
    k.place(v3(38.0, 0.0, -115.6), 0.0);
    l::wheel(k, 2.6);
}

/// Where one flies between houses: along the lanes and quays, out of them.
fn lane(p: Vec2) -> bool {
    let (s, o) = along(p);
    let side = (o > 0.0) as usize;
    let mid = HALF_W + FRONT[side] + DEEP + LANE * 0.5;
    let near = |a: (f32, f32), b: (f32, f32), r: f32| off_line(&[vec2(a.0, a.1), vec2(b.0, b.1)], p) < r;
    s < 130.0 && s > 5.0 && ((o.abs() - mid).abs() < 3.2 || edge(p) < FRONT[side] + 0.3)
        || BRIDGES.iter().any(|b| (s - b).abs() < 3.6) && o.abs() < 32.0
        || paved(p) < 0.8
        || near((GATE.0, GATE.1 - 26.0), (GATE.0, GATE.1 + 14.0), 5.5)
        || near((50.0, HALL.1), (100.0, HALL.1), 5.0)
        || garden(p) < 12.0 && (p.y - MOONS).abs() < 4.6
        || near((94.0, 90.0), (94.0, MOONS), 4.4)
        || { let (a, b) = (on(GALLERY, -30.0).0, on(GALLERY, 34.0).0); near((a.x, a.y), (b.x, b.y), 4.8) }
        || near((ISLAND.0 - 30.0, ISLAND.1), (ISLAND.0 + 30.0, ISLAND.1), 4.0)
        || near((95.0, -100.0), (88.0, -6.0), 4.0)
}

/// Bamboo in groves, trees by the water, in yards and in the garden.
fn planted(k: &mut Kit, g: &Ground) {
    k.end();
    let full = boxes(k);
    k.thing("trees of the town", Kind::Grows, &[]);
    k.place(Vec3::ZERO, 0.0);
    let ways = ways();
    let bad = |p: Vec2| lane(p) || edge(p) < 0.8 || paddy(p).0 < 1.2 || ways.iter().any(|w| off_line(w, p) < 3.2) || p.distance(vec2(PAD.0, PAD.1)) < 15.0 || off_line(&[vec2(PAD.0, PAD.1), vec2(START.0, START.1)], p) < 9.0 || off_line(&[vec2(18.0, -127.0), vec2(42.0, -128.5), vec2(62.0, -122.0)], p) < 3.4 || off_line(&STAIR.map(|p| vec2(p.0, p.1)), p) < 3.0;
    let mut done: Vec<(Vec2, f32)> = Vec::new();
    // groves: middle, radius
    for (n, (x, z, r)) in [(88.0f32, -84.0f32, 7.0f32), (86.0, -44.0, 8.0), (84.0, -22.0, 5.0), (3.0, -88.0, 5.0), (-1.0, -46.0, 5.0), (12.0, -4.0, 8.0), (28.0, 8.0, 6.0), (78.0, 60.0, 6.0), (84.6, 131.8, 1.6), (104.0, 111.0, 1.8), (126.0, 131.0, 3.0), (72.0, 100.0, 6.0), (-14.0, 46.0, 6.0), (-12.0, 104.0, 7.0), (-80.0, 90.0, 7.0), (150.0, 104.0, 7.0), (178.0, 40.0, 8.0), (-15.0, -146.0, 5.0), (70.0, -90.0, 5.0)].into_iter().enumerate() {
        for i in 0..(r * r * 0.5) as i32 + 4 {
            let d = |c: i32| dice(n as i32 * 71 + i, 300 + c);
            let (a, e) = (TAU * d(1), r * d(2).sqrt());
            let p = vec2(x + e * a.cos(), z + e * a.sin());
            let h = mix(6.0, 11.0, d(3)) * (1.0 - 0.35 * e / r);
            let foot = v3(p.x, g.at(p.x, p.y), p.y);
            if foot.y < 0.25 || bad(p) || !free(&full, foot, 1.7, h) || done.iter().any(|q| q.0.distance(p) < 1.7) {
                continue;
            }
            done.push((p, 1.7));
            parts::bamboo(k, foot, 0.55 + 0.35 * d(4), h, n as i32 * 71 + i);
        }
    }
    for (i, (x, z, h)) in OLD.into_iter().enumerate() {
        tree(k, v3(x, QUAY + 0.34, z), h, 33000 + i as i32, false);
    }
    let mut trees = 0;
    for i in 0..5000 {
        let d = |c: i32| dice(i, 340 + c);
        let p = vec2(mix(-14.0, 190.0, d(1)), mix(-146.0, 146.0, d(2)));
        let (s, t, y) = (shore(p), town(p), garden(p));
        let likes = if s > 1.5 && s < 11.0 { 0.35 } else if y < -1.5 { 0.10 } else if t < -1.0 && paved(p) > 1.0 { 0.20 } else { 0.0 };
        if d(3) > likes || bad(p) {
            continue;
        }
        let h = if d(4) < 0.35 { mix(1.2, 3.4, d(5)) } else { mix(5.0, 10.0, d(5)) } * if y < 0.0 { 0.62 } else { 1.0 };
        let foot = v3(p.x, g.at(p.x, p.y), p.y);
        let r = 0.5 + 0.2 * h;
        if foot.y < 0.3 || !free(&full, foot, r + 0.4, h) || done.iter().any(|q| q.0.distance(p) < r + q.1) {
            continue;
        }
        done.push((p, r));
        tree(k, foot, h, 31000 + i, false);
        trees += 1;
        if trees > 260 {
            break;
        }
    }
}

/// Rice in rows, lotus and reeds, moss and weeds between the slabs.
fn weeds(k: &mut Kit, g: &Ground, lo: Vec2, side: f32, full: &Boxes) {
    const E: f32 = 0.42;
    let c = lo + side * 0.5;
    let near = |d: f32| d < side * 0.75;
    if !(near(paddy(c).0) || near(shore(c)) || near(town(c)) || near(garden(c))) {
        return;
    }
    let n = (side / E).round() as i32;
    let e = side / n as f32;
    let (i0, j0) = ((lo.x / e).round() as i32, (lo.y / e).round() as i32);
    for j in j0..j0 + n {
        for i in i0..i0 + n {
            if k.v.len() > 64_000 {
                return;
            }
            let s = j.wrapping_mul(4099) + i;
            let d = |c: i32| dice(s, 200 + c);
            let p = vec2((i as f32 + d(1)) * e, (j as f32 + d(2)) * e);
            let (f, which) = paddy(p);
            if f < 0.0 {
                // planted by hand: in rows, not quite straight
                let field = PADDIES[which];
                let q = vec2((i as f32 + 0.5 + 0.16 * (d(1) - 0.5)) * e, (j as f32 + 0.5 + 0.22 * (d(2) - 0.5)) * e);
                if paddy(q).0 > -0.35 || d(3) < 0.05 || field.5 && noise2(q.x / 9.0, q.y / 9.0, 61.0) > 0.30 {
                    continue;
                }
                let t = 0.85 + 0.3 * d(4);
                let ripe = smooth(-0.3, 0.5, noise2(q.x / 30.0 + which as f32 * 3.0, q.y / 30.0, 62.0));
                let tint = if field.5 { [0.55 * t, 0.86 * t, 0.42 * t] } else { [mix(0.62, 0.95, ripe) * t, mix(0.86, 0.72, ripe) * t, 0.45 * t] };
                let h = if field.5 { 0.38 } else { 0.62 };
                let from = k.t.len();
                parts::tussock(k, v3(q.x, g.at(q.x, q.y), q.y), (0.22, h * (0.8 + 0.4 * d(5))), if field.5 { 7 } else { 8 }, s, Vec3::Y, tint);
                if d(6) < 0.6 {
                    k.t[from..].iter_mut().for_each(|t| t.reach = 6);
                }
                continue;
            }
            let y = g.at(p.x, p.y);
            let foot = v3(p.x, y, p.y);
            let w = shore(p);
            if w < 2.5 && y < 0.7 {
                let bed = noise2(p.x / 13.0, p.y / 13.0, 63.0) + 0.4 * noise2(p.x / 4.0, p.y / 4.0, 64.0);
                if w > -4.0 && y > -1.0 && bed < 0.12 && d(3) < 0.42 * smooth(-4.0, -1.0, w) {
                    // reeds
                    let z = 0.8 + 0.7 * d(4);
                    let t = 0.8 + 0.35 * d(5);
                    if free(full, foot, 0.2, 0.8) {
                        parts::tussock(k, foot, (0.42 * z, 1.25 * z), 11, s, Vec3::Y, [0.66 * t, 0.74 * t, 0.46 * t]);
                        k.t.iter_mut().rev().take(11).for_each(|t| t.reach = 6);
                    }
                } else if w < -1.0 && bed > 0.20 && d(3) < 0.55 && free(full, v3(p.x, 0.0, p.y), 0.5, 0.8) {
                    let up = if d(6) < 0.45 { 0.02 + 0.03 * d(7) } else { 0.2 + 0.55 * d(7) };
                    parts::lotus(k, v3(p.x, up, p.y), 0.20 + 0.22 * d(8), s, [0.42, 0.74, 0.44]);
                }
                continue;
            }
            let in_town = town(p) < 0.0 && edge(p) > 1.1;
            if !in_town && garden(p) > 0.0 || y < 0.3 {
                continue;
            }
            let Some(o) = own(p) else { continue };
            let slab = o.kind == ASPHALT;
            let wall = d(3) < 0.8 && !free(full, foot, 0.6, 0.4);
            let moss = noise2(p.x / 3.7, p.y / 3.7, 43.0);
            let many = if wall { 0.34 } else if slab { 0.02 + 0.10 * smooth(0.1, 0.5, moss) } else if o.kind == GRASS { 0.34 } else { 0.10 };
            if d(4) > many || !free(full, foot, 0.09, 0.4) {
                if !slab && d(5) < 0.05 && free(full, foot, 0.05, 0.2) {
                    parts::stone(k, foot, 0.05 + 0.22 * d(6).powi(4), s, [0.50, 0.48, 0.43]);
                }
                continue;
            }
            let z = (0.55 + 0.7 * d(7)) * if slab { 0.55 } else if wall { 1.25 } else { 1.0 };
            let (t, dry) = (0.8 + 0.35 * d(8), 0.6 * d(9));
            let tint = [mix(0.52, 0.86, dry) * t, mix(0.66, 0.62, dry) * t, mix(0.42, 0.80, dry) * t];
            let up = g.slope(p.x, p.y);
            if !slab && d(10) < if wall { 0.45 } else { 0.22 } {
                parts::herb(k, foot, (0.55 * z, 0.62 * z), [8, 9, 10, 13, 12, 13][(d(11) * 5.99) as usize], s, up, tint);
            } else {
                parts::tussock(k, foot, (0.24 * z, 0.32 * z), if slab { 7 } else { 10 }, s, up, tint);
            }
        }
    }
}

/// What the courses pass, see route.rs.
#[cfg(test)]
pub fn routes(g: &dyn Fn(f32, f32) -> f32) -> (Vec<super::route::Route>, f32, Option<f32>, &'static str) {
    let m = |x: f32, z: f32, h: f32| v3(x, g(x, z).max(0.0) + h, z);
    let a = |x: f32, z: f32, y: f32| v3(x, y, z);
    // along the canal: metres along it, east of its middle, height over the water
    let c = |s: f32, o: f32, y: f32| { let p = on(s, o).0; v3(p.x, y, p.y) };
    let run = |l: &[&[Vec3]]| std::iter::once(m(START.0, START.1, 3.2)).chain(l.iter().flat_map(|l| l.iter().copied())).collect::<Vec<_>>();
    let back = |l: &[Vec3]| l.iter().rev().copied().collect::<Vec<_>>();
    let (west, east) = (-(HALF_W + FRONT[0] + DEEP + LANE * 0.5), HALF_W + FRONT[1] + DEEP + LANE * 0.5);
    let gate = [m(GATE.0, GATE.1 - 1.0, 2.7), c(18.0, west, 4.2)];
    let lane_w = [c(34.0, west, 4.4), c(56.0, west, 4.6), c(74.0, west, 4.6)];
    let lane_e = [a(82.5, -10.6, 5.0), a(71.0, -21.6, 5.0), c(74.0, east, 4.8), c(54.0, east, 4.8), c(34.0, east, 4.8), c(14.0, east, 4.8)];
    let quay_w = [c(22.0, 0.0, 7.8), c(28.5, -5.0, 4.8), c(34.6, -8.35, 3.75), c(47.0, -8.35, 3.75), c(51.5, -4.0, 6.2), c(58.0, 0.0, 8.2)];
    let water = [c(3.0, 0.0, 2.4), c(22.0, 0.0, 2.1), c(40.0, 0.0, 2.3), c(56.0, 0.0, 2.2), c(71.0, 0.0, 2.3), c(84.0, 0.0, 2.1), c(98.0, 0.0, 2.3), c(116.0, 0.0, 2.2), c(130.0, 0.0, 1.9)];
    // (a little beside the ridge: right below it the sides of the roof can't be told)
    let mid = GALLERY + 0.17;
    let gal = [c(mid, 25.0, 5.6), c(mid, 12.0, DECK + 2.25), c(mid, -12.0, DECK + 2.25), a(68.5, 36.5, DECK + 5.4)];
    let hall = [m(56.0, HALL.1, 3.6), m(HALL.0 - 5.4, HALL.1, 3.0), m(HALL.0 + 5.4, HALL.1, 3.0), m(92.0, HALL.1, 3.8)];
    let y = GARDEN[4] + crate::look::lotus::MOON.1;
    // (either side of the walls: a frame doesn't fit in a round opening)
    let moons = [a(74.0, MOONS, y), a(94.0, MOONS, y), a(118.0, MOONS, y), a(142.0, MOONS, y + 0.2)];
    let island = [a(104.0, 51.0, 3.0), a(110.3, ISLAND.1, 3.5), a(127.7, ISLAND.1, 3.5), a(138.0, 60.0, 3.2)];
    let (px, pz, py) = PAGODA;
    let through = [a(px + 24.0, pz, py + 4.6), a(px + 9.6, pz, py + 2.5), a(px - 9.6, pz, py + 2.5), a(px - 22.0, pz, py + 4.6)];
    let ring = |r: f32, from: f32, n: usize, y0: f32, y1: f32| (0..=n).map(|i| { let t = from - FRAC_PI_2 * i as f32; a(px + r * t.cos(), pz + r * t.sin(), mix(y0, y1, i as f32 / n as f32)) }).collect::<Vec<_>>();
    let square = [m(60.0, -104.0, 4.4), m(38.0, -100.0, 5.0), m(20.0, -112.0, 4.4)];
    let home = [c(104.0, west + 4.0, 9.0), c(84.0, west, 5.0), c(60.0, west, 4.6), c(36.0, west, 4.4), m(GATE.0, GATE.1 - 1.0, 2.7), m(GATE.0 - 1.0, -115.0, 3.8)];
    let list: Vec<(&str, Vec<Vec3>)> = vec![
        ("LanternLane", run(&[&gate, &lane_w, &[c(84.0, west, 5.2), c(84.0, -12.0, 5.4), c(84.0, 2.0, 7.4), a(63.5, -29.0, 5.4)], &lane_e[2..], &[m(56.0, -106.0, 4.4)], &[m(50.0, HALL.1, 4.0)], &hall[1..], &[m(90.0, -103.0, 5.0), m(70.0, -101.5, 5.0), m(50.0, -101.0, 5.0), c(12.0, 1.0, 5.6)], &quay_w, &[c(74.0, 0.0, 4.4)]])),
        ("LakeAndMoons", run(&[&[m(22.0, -122.0, 4.0), m(28.0, -112.0, 3.4)], &[water[0], water[1], water[3], water[5], water[7], water[8]], &island, &[a(152.0, 84.0, 5.0), a(158.0, 103.0, 8.6), a(151.0, 118.5, 8.4)], &back(&moons)[..], &[m(66.0, 100.0, 5.0), m(72.0, 74.0, 5.0)], &back(&gal), &[a(93.5, -8.0, 5.3)], &lane_e[..2]])),
        ("UnderTheArches", run(&[&[m(22.0, -122.0, 4.0), m(28.0, -112.0, 3.4)], &water, &[a(103.0, 33.5, 2.5), a(97.0, 47.0, 4.6), m(76.0, 48.0, 5.0)], &back(&gal)[..], &[a(93.5, -8.0, 5.3)], &lane_e, &square])),
        ("PagodaSpiral", run(&[&gate, &lane_w, &[m(14.0, -2.0, 9.0), a(1.0, 34.0, 18.0)], &ring(23.0, PI, 3, py + 2.0, py + 15.0), &[a(4.0, 48.0, py + 12.0), a(-9.0, 60.0, py + 8.0), a(2.0, pz, py + 4.6)], &back(&through)[1..], &[a(62.0, 56.0, 24.0), a(52.0, 28.0, 17.0), a(27.0, -2.0, 7.0)], &home[1..]])),
        ("ThreeMoons", run(&[&[c(20.0, west, 14.0), c(70.0, west, 18.0), a(20.0, 8.0, 22.0), a(52.0, 40.0, 22.0), a(66.0, 80.0, 14.0), a(62.0, 108.0, 9.4)], &moons])),
        ("GalleryGallop", run(&[&[m(30.0, -124.0, 6.0), m(58.0, -103.0, 6.0)], &back(&lane_e)[..], &[a(94.0, -9.0, 5.4)], &gal])),
        ("ThroughThePagoda", run(&[&[c(20.0, west, 14.0), c(60.0, west, 16.0), a(14.0, -10.0, 20.0), a(50.0, 20.0, 28.0), a(64.0, 50.0, 33.0), a(62.0, 70.0, 33.0)], &through])),
        ("ThreeArches", run(&[&[m(22.0, -122.0, 4.0), m(28.0, -112.0, 3.4)], &water[..7]])),
        ("ArcadeDash", run(&[&[m(22.0, -114.0, 5.0), c(4.0, -2.0, 5.0)], &quay_w, &[c(74.0, 0.0, 4.4), c(84.0, 0.0, 8.0), c(100.0, 0.0, 4.4)]])),
        ("HallOfRedPosts", run(&[&[m(24.0, -124.0, 4.0), m(40.0, -126.0, 4.4)], &hall, &[m(92.0, -100.0, 5.0), m(80.0, -98.0, 5.0), m(60.0, -101.0, 4.6), m(40.0, -98.0, 5.0)]])),
        ("PaddyPatrol", run(&[&[m(-4.0, -111.0, 6.0), m(-13.0, -126.0, 5.6), m(-14.0, -148.0, 4.4), m(-4.0, -164.0, 3.4), m(20.0, -168.0, 3.2), m(56.0, -168.0, 3.2), m(80.0, -152.0, 4.0), m(70.0, -136.0, 5.0), m(40.0, -130.0, 5.0), m(22.0, -128.0, 4.0)]])),
        ("PavilionPrivate", run(&[&[c(20.0, east, 12.0), c(70.0, east, 14.0), a(98.0, -4.0, 14.0), a(104.0, 24.0, 6.0), a(98.0, 44.0, 3.4)], &island[1..], &[a(150.0, 74.0, 4.0), a(130.0, 84.0, 3.4), a(108.0, 80.0, 3.4)]])),
        ("OverAndUnder", run(&[&[m(22.0, -122.0, 4.0), m(28.0, -112.0, 3.4), c(3.0, 0.0, 2.4), c(22.0, 0.0, 2.1), c(40.0, 0.0, 6.4), c(56.0, 0.0, 8.2), c(72.0, 0.0, 4.0), c(84.0, 0.0, 2.1), c(98.0, 0.0, 2.3), c(114.0, 0.0, 6.0)]])),
        ("BackLaneBlues", run(&[&gate, &lane_w, &[c(84.0, west, 4.8), a(25.0, -3.0, 5.2), a(33.0, 11.0, 11.0), a(52.0, 6.0, 13.0), c(94.0, 1.0, 8.2), a(63.5, -29.0, 5.4)], &lane_e[2..5]])),
        ("GardenVisit", run(&[&[c(20.0, west, 14.0), c(70.0, west, 18.0), a(20.0, 8.0, 22.0), a(60.0, 34.0, 18.0), a(110.0, 60.0, 11.0), a(152.0, 84.0, 9.0), a(158.0, 103.0, 8.8), a(151.0, 118.5, 8.4), a(139.0, MOONS, y + 0.1), a(118.0, MOONS, y), a(97.0, MOONS, y), a(94.0, 97.0, y), a(90.0, 76.0, 6.6)]])),
        ("CloseOfMarket", run(&[&[m(22.0, -127.0, 3.8), m(42.0, -128.5, 3.8), m(62.0, -122.0, 4.0), m(58.0, -110.0, 4.0), m(44.0, -95.0, 4.8), m(24.0, -103.0, 4.4), m(18.0, -116.0, 4.0), m(30.0, -127.0, 4.2)]])),
    ];
    (list, 13.0, None, "src/places/karst_courses.in")
}

#[test]
#[ignore]
fn bake_karst() {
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
    let c = |s: f32, o: f32, y: f32| { let p = on(s, o).0; v3(p.x, y, p.y) };
    let y = GARDEN[4] + crate::look::lotus::MOON.1;
    let open = vec![
        // under the bridges, through the gallery, the arcade, the hall, the gates, the garden, the pagoda, the pavilion
        (c(15.0, 0.0, 2.1), c(30.0, 0.0, 2.1)),
        (c(49.0, 0.0, 2.1), c(63.0, 0.0, 2.1)),
        (c(GALLERY + 0.1, 15.0, DECK + 2.0), c(GALLERY + 0.1, -15.0, DECK + 2.0)),
        (c(31.0, -8.35, QUAY + 2.2), c(37.0, -8.35, QUAY + 2.2)),
        (v3(HALL.0 - 9.0, QUAY + 3.0, HALL.1), v3(HALL.0 + 9.0, QUAY + 3.0, HALL.1)),
        (v3(GATE.0, QUAY + 2.6, GATE.1 - 5.0), v3(GATE.0, QUAY + 2.6, GATE.1 + 5.0)),
        (v3(78.0, y, MOONS), v3(134.0, y, MOONS)),
        (v3(PAGODA.0 - 10.0, PAGODA.2 + 2.3, PAGODA.1), v3(PAGODA.0 + 10.0, PAGODA.2 + 2.3, PAGODA.1)),
        (v3(ISLAND.0 - 8.0, 2.9, ISLAND.1), v3(ISLAND.0 + 8.0, 2.9, ISLAND.1)),
    ];
    (open, vec![v3(10.0, QUAY - 3.0, -60.0), v3(PAGODA.0, PAGODA.2 - 5.0, PAGODA.1)])
}
