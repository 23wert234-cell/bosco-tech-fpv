//! A map of the editor, built from the parts of the modern look like the maps
//! that come with the game: ground, the country around it, and everything of
//! the catalogue (`editor/kit.rs`).
use super::scape::{crags, turf, Bare};
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use crate::editor::generate;
use crate::editor::kit::{self as list, COLORS};
use crate::editor::map::{self as em, Map, Obj};
use crate::look::house::{self as built, *};
use crate::look::kit::{v3, Fill, Hole, Kind, Kit, Mat as M};
use crate::look::parts::{self, dice, prop};
use crate::look::{live, Ground, Scene, Style, ALL, ALL_DRY, ASPHALT, CLIFF, GRASS, GRAVEL};
use macroquad::math::Affine3A;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const STONE: [f32; 3] = [0.52, 0.53, 0.55];
const CUT: [f32; 3] = [0.56, 0.56, 0.56];
const PALE: [f32; 3] = [0.62, 0.61, 0.58];
const STEEL: [f32; 3] = [0.50, 0.52, 0.52];
const OLD: [f32; 3] = [0.44, 0.415, 0.39];

// ---- which map ----

static MAP: std::sync::Mutex<Option<Arc<Map>>> = std::sync::Mutex::new(None);

// (statics: they are told apart by where they lie)
static GREEN: Style = ALL;
static DRY: Style = ALL_DRY;

/// Both, for `shaders::check`.
#[cfg(not(target_arch = "wasm32"))]
pub static STYLES: [(&str, &Style); 2] = [("own map", &GREEN), ("own map, desert", &DRY)];

fn style_of(m: &Map) -> &'static Style {
    if m.spec.land == generate::DESERT { &DRY } else { &GREEN }
}

/// What the map that is flown is made of.
pub fn style() -> &'static Style {
    MAP.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or(&GREEN, |m| style_of(m))
}

/// The map that is flown when the world is `CUSTOM`.
pub fn set(m: &Map) {
    let mut now = MAP.lock().unwrap_or_else(|e| e.into_inner());
    let same = now.as_ref().is_some_and(|n| n.size == m.size && n.spec == m.spec && n.h == m.h && n.paint == m.paint && n.water == m.water && n.objects == m.objects && n.start() == m.start());
    *now = Some(Arc::new(m.clone()));
    drop(now);
    if !same {
        super::forget_custom();
    }
}

fn current() -> Arc<Map> {
    MAP.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(|| Arc::new(Map::new(0, Default::default()))).clone()
}

pub(super) fn colors() -> ([f32; 3], [f32; 3], [f32; 3]) {
    match current().spec.land {
        generate::DESERT => ([0.36, 0.56, 0.82], [0.80, 0.68, 0.48], [0.70, 0.60, 0.46]),
        generate::SNOWY => ([0.40, 0.58, 0.82], [0.90, 0.92, 0.96], [0.62, 0.63, 0.65]),
        _ => ([0.28, 0.51, 0.85], [0.46, 0.58, 0.36], [0.62, 0.61, 0.58]),
    }
}

// ---- the ground ----

/// What the materials of the editor look like from the air (0..255).
const FROM_AIR: [[f32; 3]; 7] = [[92.0, 104.0, 64.0], [140.0, 134.0, 122.0], [88.0, 88.0, 88.0], [186.0, 166.0, 128.0], [124.0, 104.0, 80.0], [136.0, 133.0, 126.0], [226.0, 230.0, 236.0]];
/// The second material each one has, if it is not the soil in a colour of its own.
const SECOND: [Option<u8>; 7] = [Some(GRASS), Some(GRAVEL), Some(ASPHALT), None, None, Some(CLIFF), None];

/// Heights every metre: smooth between those of the map, which it goes through.
pub fn heights(m: &Map) -> (usize, Vec<f32>) {
    let (c, n) = (m.n(), m.n() * 4);
    let w = [0.0f32, 0.25, 0.5, 0.75].map(|t| [((-0.5 * t + 1.0) * t - 0.5) * t, (1.5 * t - 2.5) * t * t + 1.0, ((-1.5 * t + 2.0) * t + 0.5) * t, (0.5 * t - 0.5) * t * t]);
    let mid = |k: usize, f: &dyn Fn(usize) -> f32| {
        let (i, q) = (k / 4, &w[k % 4]);
        if k.is_multiple_of(4) { f(i) } else { q[0] * f(i.saturating_sub(1)) + q[1] * f(i) + q[2] * f((i + 1).min(c)) + q[3] * f((i + 2).min(c)) }
    };
    // along the rows of the map first
    let rows: Vec<usize> = (0..=c).collect();
    let along = spread(&rows, |&j| (0..=n).map(|i| mid(i, &|i| m.h[j * (c + 1) + i] as f32 * em::UNIT)).collect::<Vec<f32>>());
    let rows: Vec<usize> = (0..=n).collect();
    let h = spread(&rows, |&j| (0..=n).map(|i| {
        let y = mid(j, &|j| along[j][i]);
        // its rim lies on the straight lines of the country around
        let e = i.min(j).min(n - i).min(n - j);
        if e >= 8 {
            return y;
        }
        let at = |i: usize, j: usize| m.h[(j / 4).min(c) * (c + 1) + (i / 4).min(c)] as f32 * em::UNIT;
        let line = if j.min(n - j) < i.min(n - i) {
            let a = i / 8 * 8;
            mix(at(a, j), at(a + 8, j), (i - a) as f32 / 8.0)
        } else {
            let a = j / 8 * 8;
            mix(at(i, a), at(i, a + 8), (j - a) as f32 / 8.0)
        };
        mix(line, y, smooth(0.0, 8.0, e as f32))
    }).collect::<Vec<f32>>()).concat();
    (n, h)
}

/// How steep it is where grass and earth give way to rock.
const BARE: f32 = 1.42;

pub fn ground(m: &Map) -> Ground {
    let (n, h) = heights(m);
    let half = m.half();
    let mut g = Ground { lo: vec2(-half, -half), n, cell: 1.0, h, kind: Vec::new(), air: Vec::new(), air_n: 1024, under: None, lids: Vec::new(), wide: Vec::new(), wide_air: (4, vec![128; 64]) };
    // (level ground under what is built stays level)
    crags(&mut g, &spec(m, 0.55));
    paint(&mut g, m, None);
    g
}

/// For what this has in common with the surveyed maps.
fn spec(m: &Map, crags: f32) -> super::scape::Spec {
    let flats = m.objects.iter().filter(|o| !list::is_plant(o.kind)).map(|o| super::scape::Flat { x: o.x as f32 * 0.01, z: o.z as f32 * 0.01, yaw: em::radians(o.yaw), a: o.size[0] as f32 * 0.05, b: o.size[2] as f32 * 0.05, y: 0.0, rim: 0.0, worn: 0.0 }).collect();
    let half = m.half();
    super::scape::Spec {
        name: CUSTOM,
        style: style_of(m),
        sheet: 1,
        flats,
        ways: Vec::new(),
        crags,
        crag_at: |_| 1.0,
        treads: 0.0,
        pools: Vec::new(),
        rubble: Vec::new(),
        clear: Vec::new(),
        stones: (0.5, [0.62, 0.61, 0.58]),
        kind: |_, _, _| (GRASS, 0.0),
        own: super::scape::wild,
        dig: |_| 0.0,
        cap: |_| f32::MAX,
        firs: 0.0,
        grass: true,
        sharp: (Vec3::ZERO, Vec3::ZERO),
        around: [[0.0; 3]; 3],
        bare: 0.0,
        lakes: m.water_level().map(|w| [w, -half, -half, half, half]).into_iter().collect(),
    }
}

/// Colours and materials, of all or of some metres (from and to in x and z).
pub fn paint(g: &mut Ground, m: &Map, part: Option<[usize; 4]>) {
    let (n, half, w) = (g.n, m.half(), 2 * m.n() + 1);
    let at = |i: isize, j: isize| m.paint[j.clamp(0, w as isize - 1) as usize * w + i.clamp(0, w as isize - 1) as usize] as usize;
    // share of each material at a place: that of the nine points around it,
    // which rounds the steps of the grid, on a ragged line
    let shares = |x: f32, z: f32| {
        let r = |k: f32| 0.55 * noise2(x / 3.1, z / 3.1, k) + 0.35 * noise2(x / 0.9, z / 0.9, k + 1.0);
        let (u, v) = ((x + half + r(41.0)) * 0.5 + 0.5, (z + half + r(43.0)) * 0.5 + 0.5);
        let (i, j) = (u.floor(), v.floor());
        let w = |t: f32| [0.5 * (1.0 - t) * (1.0 - t), 0.5 + t * (1.0 - t), 0.5 * t * t];
        let (a, b, i, j) = (w(u - i), w(v - j), i as isize - 1, j as isize - 1);
        let mut s = [0.0f32; 7];
        for (q, b) in b.iter().enumerate() {
            for (p, a) in a.iter().enumerate() {
                s[at(i + p as isize, j + q as isize)] += a * b;
            }
        }
        // (a clear edge, not one of metres)
        let mut out = [0, 1, 2, 3, 4, 5, 6].map(|k| (k, s[k] * s[k] * s[k] * s[k]));
        let sum: f32 = out.iter().map(|o| o.1).sum();
        out.iter_mut().for_each(|o| o.1 /= sum);
        out
    };
    let whole = part.is_none();
    let [i0, j0, i1, j1] = part.unwrap_or([0, 0, n, n]);
    let lakes = m.water_level();
    let q = &*g;
    // rock comes out where it is steep, whatever was painted
    let bare = |i: usize, j: usize, x: f32, z: f32| smooth(BARE - 0.10, BARE + 0.10, 1.0 / q.normal(i, j, 2).y + 0.10 * noise2(x / 5.0, z / 5.0, 47.0));
    let a = q.air_n;
    let per = n as f32 / a as f32;
    let rows: Vec<usize> = ((j0 as f32 / per) as usize..((j1 as f32 / per).ceil() as usize).min(a)).collect();
    let cols = (i0 as f32 / per) as usize..((i1 as f32 / per).ceil() as usize).min(a);
    let air = spread(&rows, |&j| cols.clone().flat_map(|i| {
        let (x, z) = ((i as f32 + 0.5) * per - half, (j as f32 + 0.5) * per - half);
        let mut c = [0.0f32; 3];
        for (k, s) in shares(x, z) {
            (0..3).for_each(|n| c[n] += FROM_AIR[k][n] * s);
        }
        let t = bare(((i as f32 + 0.5) * per) as usize, ((j as f32 + 0.5) * per) as usize, x, z);
        // no meadow is the same green all over
        let (wide, fine) = (noise2(x / 47.0, z / 47.0, 31.0), noise2(x / 9.0, z / 9.0, 32.0));
        let v = 1.0 + 0.09 * wide + 0.07 * fine + 0.05 * noise2(x / 2.1, z / 2.1, 33.0);
        let green = c[1] > c[0] + 4.0;
        let warm = if green { [1.0 + 0.14 * wide, 1.0, 1.0 - 0.06 * wide] } else { [1.0; 3] };
        [0, 1, 2, 3].map(|n| if n == 3 { 255 } else { (mix(c[n] * warm[n], FROM_AIR[em::ROCK as usize][n], t * 0.85) * v).clamp(0.0, 255.0) as u8 })
    }).collect::<Vec<u8>>());
    let rows_k: Vec<usize> = (j0..=j1).collect();
    let kinds = spread(&rows_k, |&j| (i0..=i1).map(|i| {
        let (x, z) = (i as f32 - half, j as f32 - half);
        let t = bare(i, j, x, z);
        if t > 0.5 {
            return (CLIFF, 255, 0);
        }
        let y = q.h[j * (n + 1) + i];
        if lakes.is_some_and(|l| y < l + 0.35 + 0.3 * noise2(x / 3.0, z / 3.0, 48.0) && y > l - 2.5) {
            return (GRAVEL, 200, 0);
        }
        let s = shares(x, z);
        let share = |k: u8| s.iter().filter(|s| SECOND[s.0] == Some(k)).map(|s| s.1).sum::<f32>();
        let (k, much) = [GRASS, GRAVEL, ASPHALT, CLIFF].map(|k| (k, share(k))).into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        // bare patches in the grass
        let thin = if k == GRASS { 0.80 + 0.35 * noise2(x / 13.0, z / 13.0, 49.0) } else { 0.94 };
        (k, ((much * 1.6 - 0.6).max(0.0) * thin.min(1.0) * (1.0 - t) * 255.0) as u8, 0)
    }).collect::<Vec<_>>());
    if whole {
        g.air = air.concat();
        g.kind = kinds.concat();
        return;
    }
    for (row, new) in rows.iter().zip(air) {
        g.air[(row * a + cols.start) * 4..][..new.len()].copy_from_slice(&new);
    }
    for (row, new) in rows_k.iter().zip(kinds) {
        g.kind[row * (n + 1) + i0..][..new.len()].copy_from_slice(&new);
    }
}

/// The landscape goes on beyond the map, up to the horizon.
fn around(g: &mut Ground, m: &Map) {
    const W: f32 = 1280.0;
    let (half, p) = (m.half(), m.spec);
    let c = m.n();
    let base = generate::base(m.size, p);
    // what was changed at the rim runs out over 120 m
    let off: Vec<f32> = m.h.iter().zip(&base.h).map(|(a, b)| (*a - *b) as f32 * em::UNIT).collect();
    let high = |x: f32, z: f32| {
        let y = generate::height(&p, half, x, z).clamp(em::LOW, em::HIGH);
        let (a, b) = (x.clamp(-half, half), z.clamp(-half, half));
        let far = (x - a).hypot(z - b);
        if far >= 120.0 {
            return y;
        }
        let i = |v: f32| (((v + half) * 0.25).round() as usize).min(c);
        y + off[i(b) * (c + 1) + i(a)] * smooth(120.0, 0.0, far)
    };
    let mut jobs: Vec<(Vec2, usize, f32, bool)> = Vec::new();
    for k in 0..100 {
        jobs.push((vec2((k % 10) as f32, (k / 10) as f32) * 256.0 - W, 32, 8.0, false));
    }
    for k in 0..64 {
        jobs.push((vec2((k % 8) as f32, (k / 8) as f32) * 2200.0 - 8800.0, 22, 100.0, true));
    }
    jobs.retain(|(lo, n, cell, _)| { let l = *n as f32 * cell; !(lo.x >= -half && lo.y >= -half && lo.x + l <= half && lo.y + l <= half) });
    let made = spread(&jobs, |&(lo, n, cell, far)| {
        let w = n + 3;
        let h: Vec<f32> = (0..w * w).map(|k| {
            let (x, z) = (lo.x + ((k % w) as f32 - 1.0) * cell, lo.y + ((k / w) as f32 - 1.0) * cell);
            let y = high(x, z);
            // the coarse land dips under the finer one
            if far { y - 25.0 * smooth(100.0, 0.0, x.abs().max(z.abs()) - W) } else { y }
        }).collect();
        let (mut v, mut t) = (Vec::with_capacity((n + 1) * (n + 1)), Vec::new());
        for j in 0..=n {
            for i in 0..=n {
                let (x, z) = (lo.x + i as f32 * cell, lo.y + j as f32 * cell);
                let q = |a: usize, b: usize| h[b * w + a];
                let nr = v3(q(i, j + 1) - q(i + 2, j + 1), 2.0 * cell, q(i + 1, j) - q(i + 1, j + 2)).normalize();
                let y = q(i + 1, j + 1);
                let k = generate::cover(&p, x, z, y, nr.x.hypot(nr.z) / nr.y) as usize;
                let shade = 1.0 + 0.10 * noise2(x / 190.0, z / 190.0, 3.0);
                let c = FROM_AIR[k].map(|c| c / 255.0 * shade);
                let mut q = Vertex::new2(v3(x, y, z), Vec2::ZERO, Color::new(c[0], c[1], c[2], 1.0));
                q.normal = nr.extend(0.0);
                v.push(q);
            }
        }
        let r = if far { W - 100.0 } else { half };
        for j in 0..n {
            for i in 0..n {
                let (x, z) = (lo.x + (i as f32 + 0.5) * cell, lo.y + (j as f32 + 0.5) * cell);
                if x.abs().max(z.abs()) > r {
                    let k = (j * (n + 1) + i) as u32;
                    let m = n as u32 + 1;
                    t.extend([[k, k + m, k + 1], [k + 1, k + m, k + m + 1]]);
                }
            }
        }
        (v, t)
    });
    g.wide = made.into_iter().filter(|p| !p.1.is_empty()).collect();
}

// ---- what stands on it ----

/// Where an object stands: its foot, and the way up of the ground there.
fn foot(o: &Obj, g: &Ground) -> (Vec3, f32) {
    let (x, z) = (o.x as f32 * 0.01, o.z as f32 * 0.01);
    let y = o.y as f32 * 0.01 + if o.ground { g.at(x, z) } else { 0.0 };
    // how far its corners hang over the ground
    let (s, c) = em::radians(o.yaw).sin_cos();
    let (a, b) = (o.size[0] as f32 * 0.05, o.size[2] as f32 * 0.05);
    let low = [(-a, -b), (a, -b), (a, b), (-a, b), (0.0, -b), (0.0, b), (a, 0.0), (-a, 0.0)].iter().map(|(u, w)| g.at(x + u * c + w * s, z - u * s + w * c)).fold(y, f32::min);
    (v3(x, y, z), (low - y - 0.4).max(-40.0))
}

/// Builds one thing of the catalogue. `name` is for the check.
pub fn build(k: &mut Kit, o: &Obj, g: &Ground, name: usize) {
    let Some(kind) = list::kind(o.kind) else { return };
    let (p, low) = foot(o, g);
    let yaw = em::radians(o.yaw);
    let col = COLORS[o.color as usize % COLORS.len()].1;
    let seed = (o.x.wrapping_mul(31) ^ o.z).rem_euclid(1 << 20);
    let [w, h, d] = o.size.map(|s| s as f32 * 0.1);
    let n = o.n as usize;
    let as_large = o.size[1] as f32 / kind.size[1] as f32;
    k.thing(format!("{} {name}", kind.name), if list::is_plant(o.kind) && o.kind != list::BOULDER { Kind::Grows } else { Kind::Stands }, &[]);
    // things that lie on the slope they stand on
    let lie = || {
        let up = if o.ground { g.slope(p.x, p.z) } else { Vec3::Y };
        Affine3A::from_rotation_translation(Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(yaw), p) * Affine3A::from_scale(Vec3::splat(as_large))
    };
    // (vehicles are made along x)
    let along = Affine3A::from_rotation_y(-FRAC_PI_2);
    k.place(p, yaw);
    match o.kind {
        list::HALL => hall(k, w, h, d, n, o.style, col, low),
        list::HOUSE => dwelling(k, w, h, d, o.style, col, low, seed),
        list::BARN => barn(k, w, h, d, o.style, low, seed),
        list::TOWER => tower(k, w, h, o.style, low, seed),
        list::RUIN => shell(k, w, h, d, n.max(1), o.style, low, seed),
        list::CABIN => set_down(k, lie(), |k| parts::cabin_box(k, Vec3::ZERO, 0.0, col, o.style == 0)),
        list::WALL => {
            let (mat, paint, stone) = masonry(o.style, col);
            let pier = w / n.max(1) as f32;
            let holes: Vec<Gap> = (0..n).filter(|_| pier > 1.6 && h > 1.6).map(|i| gap((i as f32 + 0.5) * pier, (pier * 0.6).min(6.0), if h > 5.0 { 1.0 } else { 0.02 }, (h * 0.6).min(6.0), if stone { (pier * 0.3).min(h * 0.25).min(3.0) } else { 0.0 })).collect();
            k.paint(mat, paint);
            k.within(Affine3A::from_translation(v3(-w * 0.5, 0.0, d * 0.5)), |k| {
                let m = Wall { len: w, thick: d, gaps: &holes, broken: 0.0, round: 0.0 };
                wall(k, m, &|_| low, &|_| h);
                dress(k, m, CUT);
            });
            // coping
            k.paint(M::Concrete, PALE);
            k.block(v3(-w * 0.5 - 0.04, h - 0.01, -d * 0.5 - 0.05), v3(w * 0.5 + 0.04, h + 0.1, d * 0.5 + 0.05), 0.02);
        }
        list::FENCE => {
            let (s, c) = yaw.sin_cos();
            let line = [vec2(p.x - c * w * 0.5, p.z + s * w * 0.5), vec2(p.x + c * w * 0.5, p.z - s * w * 0.5)];
            k.at = Affine3A::IDENTITY;
            let up = if o.ground { o.y as f32 * 0.01 } else { p.y - g.at(p.x, p.z) };
            let at = |x: f32, z: f32| g.at(x, z) + up;
            if o.style == 0 { fence(k, &line, &at, seed) } else { dry_wall(k, &line, &at, h, STONE, seed as f32) }
        }
        list::GATEWAY => {
            let (mat, paint, _) = masonry(o.style, col);
            let open = w - 2.0 * (w * 0.14).clamp(0.5, 3.0);
            let high = (h - (h * 0.14).clamp(0.5, 3.0)).max(1.5);
            let holes = [gap(w * 0.5, open, 0.02, high, if o.style == 0 { 0.0 } else { (open * 0.5).min(high * 0.6) })];
            k.paint(mat, paint);
            k.within(Affine3A::from_translation(v3(-w * 0.5, 0.0, d * 0.5)), |k| {
                let m = Wall { len: w, thick: d, gaps: &holes, broken: 0.0, round: 0.0 };
                wall(k, m, &|_| low, &|_| h);
                dress(k, m, CUT);
            });
            k.paint(M::Concrete, PALE);
            k.block(v3(-w * 0.5 - 0.08, h - 0.01, -d * 0.5 - 0.08), v3(w * 0.5 + 0.08, h + 0.16, d * 0.5 + 0.08), 0.03);
        }
        list::CONTAINER => {
            for i in 0..n.max(1) {
                k.within(Affine3A::from_translation(Vec3::Y * i as f32 * 2.60), |k| container(k, w, d, o.style, [col, col.map(|c| c * 0.8), [0.16, 0.30, 0.44], col, PALE][i % 5]));
            }
            if low < -0.42 {
                k.paint(M::Concrete, PALE);
                for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    k.block(v3(x * w * 0.5 - 0.2 * x - 0.2, low, z * d * 0.5 - 0.2 * z - 0.2), v3(x * w * 0.5 - 0.2 * x + 0.2, 0.0, z * d * 0.5 - 0.2 * z + 0.2), 0.03);
                }
            }
        }
        list::BLOCK => {
            solid(k, o.style, col);
            k.block(v3(-w * 0.5, low, -d * 0.5), v3(w * 0.5, h, d * 0.5), 0.03);
        }
        list::RAMP => {
            solid(k, o.style, col);
            // it rises along its depth
            k.within(Affine3A::from_rotation_y(-FRAC_PI_2), |k| {
                k.slab(&[(-d * 0.5, low), (d * 0.5, low), (d * 0.5, h), (d * 0.5 - 0.4, h), (-d * 0.5, 0.02)], -w * 0.5, w * 0.5);
            });
        }
        list::TUNNEL => tunnel(k, w, h, d, o.style, col, low),
        list::BRIDGE => bridge(k, w, h, d, n.max(1), o.style, col, low),
        list::HOOP => hoop(k, w, h, d, o.style, col, low),
        list::PIPE => {
            let (r, y) = (w * 0.5, (h - w * 0.5).max(w * 0.5));
            k.paint(M::Metal, col);
            k.wear = 0.42;
            if o.style == 1 {
                let t = (r * 0.08).max(0.03);
                ring(k, v3(0.0, y, -d * 0.5), r, r - t, d, 20);
                for i in 0..=(d / 6.0) as usize {
                    let z = -d * 0.5 + (d - 0.1) * i as f32 / ((d / 6.0) as usize).max(1) as f32;
                    ring(k, v3(0.0, y, z), r + 0.05, r - 0.001, 0.1, 20);
                }
            } else {
                k.tube(v3(0.0, y, -d * 0.5), v3(0.0, y, d * 0.5), r, 18);
                for i in 0..=(d / 6.0) as usize {
                    let z = -d * 0.5 + 0.1 + (d - 0.3) * i as f32 / ((d / 6.0) as usize).max(1) as f32;
                    k.tube(v3(0.0, y, z), v3(0.0, y, z + 0.09), r + 0.05, 18);
                }
            }
            if y - r > 0.02 {
                k.paint(M::Metal, STEEL);
                for i in 0..n.max(2) {
                    let z = -d * 0.5 + 0.4 + (d - 0.8) * i as f32 / (n.max(2) - 1) as f32;
                    k.girder(v3(0.0, low, z), v3(0.0, y - r - 0.12, z), 0.18, 0.18);
                    k.block(v3(-r * 0.8 - 0.1, y - r - 0.12, z - 0.12), v3(r * 0.8 + 0.1, y - r + 0.02, z + 0.12), 0.01);
                }
            }
        }
        list::POLE => pole(k, w * 0.5, h, n, o.style, col, low),
        list::CRANE => crane(k, w, h, d, col, low),
        list::LAMP => {
            k.at = Affine3A::IDENTITY;
            parts::mast(k, p, h, yaw);
        }
        list::MAST => {
            lattice(k, w, if o.style == 0 { w * 0.35 } else { w * 0.12 }, h, col, low);
            if o.style == 1 {
                k.paint(M::Metal, col);
                for (y, l) in [(0.66, 1.0), (0.80, 0.8), (0.93, 0.6)] {
                    let l = l * h * 0.17;
                    for s in [-1.0, 1.0] {
                        k.bar(v3(0.0, h * y, 0.0), v3(s * l, h * y + 0.4, 0.0), 0.16, 0.16);
                        k.bar(v3(0.0, h * y + l * 0.22, 0.0), v3(s * l, h * y + 0.4, 0.0), 0.12, 0.12);
                        k.cone(v3(s * l, h * y + 0.4, 0.0), v3(s * l, h * y - 1.2, 0.0), 0.08, 0.08, 6, true);
                    }
                }
            }
        }
        list::TANK => tank(k, w * 0.5, h, o.style, col, low),
        list::TREE | list::FIR | list::BUSH => {
            k.at = Affine3A::IDENTITY;
            let q = p - Vec3::Y * 0.05;
            if o.kind == list::FIR { parts::fir(k, q, h, seed, false) } else { parts::tree(k, q, if o.kind == list::BUSH { h.min(4.4) } else { h.max(4.6) }, seed, false) }
        }
        list::BOULDER => {
            let t = 0.86 + 0.24 * dice(seed, 4);
            // (the scans are 1 m and 1.5 m high)
            let (name, high) = if dice(seed, 9) < 0.5 { ("boulder_a", 0.99) } else { ("boulder_b", 1.47) };
            let e = h * 1.25 / high;
            k.at = Affine3A::IDENTITY;
            let up = if o.ground { Quat::from_rotation_arc(Vec3::Y, g.slope(p.x, p.z)) } else { Quat::IDENTITY };
            prop(k, name, Affine3A::from_scale_rotation_translation(Vec3::splat(e), up * Quat::from_rotation_y(yaw), p - Vec3::Y * h * 0.25), [0.74 * t, 0.74 * t, 0.72 * t]);
        }
        list::CAR => set_down(k, lie() * along, |k| parts::car(k, col, o.style)),
        list::TIPPER => set_down(k, lie() * along, |k| parts::tipper(k, Vec3::ZERO, 0.0, col, o.style == 0)),
        list::DUMPER => set_down(k, lie() * along, |k| k.twice(|k| parts::dumper(k, o.style == 0))),
        list::LOADER => set_down(k, lie() * along, |k| parts::loader(k, Vec3::ZERO, 0.0)),
        list::DIGGER => set_down(k, lie() * along, |k| parts::digger(k, Vec3::ZERO, 0.0, 0.5, col)),
        list::WAGON => set_down(k, lie() * along, |k| parts::wagon(k, Vec3::ZERO, 0.0, col, if o.style == 0 { 1.0 } else { 0.0 })),
        list::BOAT => set_down(k, lie() * along * Affine3A::from_translation(Vec3::Y * 0.2), |k| k.twice(|k| boat(k, col))),
        list::BARREL => {
            k.at = Affine3A::IDENTITY;
            prop(k, "barrel", lie(), col.map(|c| (c * 1.35).min(1.0)));
        }
        list::BARRIER => {
            k.at = Affine3A::IDENTITY;
            prop(k, if o.style == 0 { "barrier" } else { "striped" }, lie(), [1.0; 3]);
        }
        list::TYRES => {
            k.at = Affine3A::IDENTITY;
            for i in 0..n.max(1) {
                let turn = Affine3A::from_rotation_y(yaw + i as f32) * Affine3A::from_rotation_x(FRAC_PI_2);
                let j = |c: i32| 0.05 * (dice(seed + i as i32, c) - 0.5);
                prop(k, "tyre", Affine3A::from_translation(p + v3(j(1), 0.115 + i as f32 * 0.252, j(2))) * turn * Affine3A::from_scale(Vec3::splat(1.5)) * Affine3A::from_translation(v3(0.0, -0.3, 0.0)), [1.0; 3]);
            }
        }
        _ => {}
    }
    k.at = Affine3A::IDENTITY;
}

/// Something made at the origin, then set down with the mud of the way on it.
fn set_down(k: &mut Kit, at: Affine3A, f: impl Fn(&mut Kit)) {
    k.at = Affine3A::IDENTITY;
    k.foot = 0.0;
    let from = k.v.len();
    f(k);
    for v in &mut k.v[from..] {
        let (p, n) = (at.transform_point3(v.position), at.transform_vector3(v.normal.truncate()).normalize_or_zero());
        let t = if n.x.hypot(n.z) < 0.02 { Vec3::X } else { v3(n.z, 0.0, -n.x).normalize() };
        let d = 0.45 * (-(v.position.y - 0.2).max(0.0) * 1.6).exp();
        for (c, k) in v.color.iter_mut().zip([142.0, 130.0, 112.0]) {
            *c = mix(*c as f32, k, d) as u8;
        }
        v.position = p;
        v.uv = vec2(p.dot(t), -p.dot(n.cross(t)));
        v.normal = n.extend(v.normal.w);
    }
    k.at = Affine3A::IDENTITY;
}

/// Material and colour of a wall, and whether its openings have arches.
fn masonry(style: u8, col: [f32; 3]) -> (M, [f32; 3], bool) {
    match style {
        0 => (M::Concrete, col, false),
        1 => (M::Brick, [0.55, 0.40, 0.33], true),
        _ => (M::Stone, STONE, true),
    }
}

fn solid(k: &mut Kit, style: u8, col: [f32; 3]) {
    match style {
        0 => k.paint(M::Concrete, col),
        1 => k.paint(M::Plank, [0.60, 0.50, 0.38]),
        2 => k.paint(M::Metal, col),
        _ => k.paint(M::Brick, [0.55, 0.40, 0.33]),
    };
    k.wear = 0.4;
}

/// Hollow and round along z from `a`: outer and inner radius, how long.
fn ring(k: &mut Kit, a: Vec3, r: f32, inner: f32, l: f32, n: usize) {
    let cuts = (l / 5.0).ceil().max(1.0) as usize;
    let mut line: Vec<(f32, f32)> = (0..=cuts).map(|i| (r, l * i as f32 / cuts as f32)).collect();
    line.extend((0..=cuts).rev().map(|i| (inner, l * i as f32 / cuts as f32)));
    line.push((r, 0.0));
    k.lathe(a, Vec3::Z, &line, n);
}

/// Steel hall with a pitched roof; its gables look along z.
#[allow(clippy::too_many_arguments)]
fn hall(k: &mut Kit, w: f32, h: f32, d: f32, bays: usize, style: u8, col: [f32; 3], low: f32) {
    let (a, b) = (w * 0.5, d * 0.5);
    let rise = (w * 0.10).min(h * 0.3);
    let eaves = h - rise;
    let bays = bays.max(2);
    k.paint(M::Concrete, PALE);
    k.block(v3(-a - 0.15, low, -b - 0.15), v3(a + 0.15, 0.06, b + 0.15), 0.03);
    k.paint(M::Metal, STEEL);
    k.wear = 0.4;
    let post = (w * 0.02).clamp(0.22, 0.6);
    let up = |x: f32| eaves + rise * (1.0 - x.abs() / a);
    for i in 0..=bays {
        let z = (-b + 0.4) + (d - 0.8) * i as f32 / bays as f32;
        for s in [-1.0f32, 1.0] {
            let x = s * (a - 0.12 - post * 0.5);
            k.girder(v3(x, 0.05, z), v3(x, up(x) - 0.2, z), post, post);
            // (they cross under the ridge)
            let z = z + s * 0.004;
            k.girder(v3(x, up(x) - 0.22 - post * 0.5, z), v3(0.0, h - 0.22 - post * 0.5, z), post * 0.7, post);
        }
        if w > 14.0 {
            k.bar(v3(-a + 0.3, eaves - post - 0.4, z), v3(a - 0.3, eaves - post - 0.4, z), 0.10, 0.10);
        }
    }
    for s in [-1.0f32, 1.0] {
        for t in [0.33f32, 0.66] {
            let x = s * a * t;
            k.bar(v3(x, up(x) - 0.16, -b + 0.1), v3(x, up(x) - 0.16, b - 0.1), 0.10, 0.12);
        }
        // roof
        let e = a + 0.35;
        let c = b + 0.3;
        let y = |x: f32| up(x) + 0.02;
        let q = [v3(s * e, eaves - rise * 0.35 / a, s * c), v3(s * e, eaves - rise * 0.35 / a, -s * c), v3(0.0, y(0.0), -s * c), v3(0.0, y(0.0), s * c)];
        k.paint(M::Sheet, [0.60, 0.61, 0.60]);
        plate(k, q, 0.07, (M::Sheet, [0.66, 0.67, 0.66]));
        k.paint(M::Metal, STEEL);
    }
    k.paint(M::Metal, [0.55, 0.56, 0.56]);
    k.bar(v3(0.0, h + 0.05, -b - 0.31), v3(0.0, h + 0.05, b + 0.31), 0.5, 0.06);
    let inner = Some((M::Sheet, [0.62, 0.63, 0.62]));
    if style != 2 {
        // long sides with a band of windows
        for s in [0.0f32, 1.0] {
            let step = d / bays as f32;
            let holes: Vec<Hole> = if eaves > 3.6 { (0..bays).map(|i| Hole { x0: (i as f32 + 0.2) * step, x1: (i as f32 + 0.8) * step, y0: eaves * 0.55, y1: eaves * 0.80, fill: Fill::Window(((step * 0.6 / 1.1) as u8).clamp(1, 8), 1) }).collect() } else { Vec::new() };
            k.within(Affine3A::from_rotation_y(FRAC_PI_2 + PI * s) * Affine3A::from_translation(v3(-b, 0.05, a)), |k| {
                k.paint(M::Sheet, col);
                k.wall(d, |_| eaves - 0.10, 0.10, &holes, inner);
            });
        }
    }
    if style == 1 {
        let gate = (w * 0.45).min(8.0);
        for s in [0.0f32, 1.0] {
            let high = (eaves * 0.72).min(7.0);
            let door = [gap(a, gate, 0.0, high, 0.0)];
            k.within(Affine3A::from_rotation_y(PI * s) * Affine3A::from_translation(v3(-a, 0.05, b)), |k| {
                k.paint(M::Sheet, col);
                // (between the long sides)
                let short = [Gap { x0: door[0].x0 - 0.11, x1: door[0].x1 - 0.11, ..door[0] }];
                k.within(Affine3A::from_translation(Vec3::X * 0.11), |k| wall(k, Wall { len: w - 0.22, thick: 0.10, gaps: &short, broken: 0.0, round: 0.0 }, &|_| 0.0, &|x| up(x + 0.11 - a) - 0.10));
                k.paint(M::Sheet, [0.50, 0.53, 0.54]);
                k.block(v3(a - gate * 0.5, 0.0, -0.07), v3(a + gate * 0.5, high, -0.03), 0.0);
                k.paint(M::Metal, [0.72, 0.60, 0.18]);
                k.wear = 0.5;
                for (lo, hi) in [(v3(a - gate * 0.5 - 0.12, 0.0, -0.02), v3(a - gate * 0.5 + 0.01, high + 0.12, 0.05)), (v3(a + gate * 0.5 - 0.01, 0.0, -0.02), v3(a + gate * 0.5 + 0.12, high + 0.12, 0.05)), (v3(a - gate * 0.5 + 0.01, high - 0.01, -0.02), v3(a + gate * 0.5 - 0.01, high + 0.12, 0.05))] {
                    k.block(lo, hi, 0.01);
                }
            });
        }
    }
}

/// Windows along a side `l` long, in rows a storey apart.
fn windows(l: f32, base: f32, top: f32, door: bool) -> Vec<Gap> {
    let n = ((l - 1.0) / 2.5).floor().max(1.0) as usize;
    let mut v = Vec::new();
    let floors = ((top - base) / 2.7).floor().max(1.0) as usize;
    for f in 0..floors {
        for i in 0..n {
            let m = l * (i as f32 + 0.5) / n as f32;
            if f == 0 && door && i == n / 2 {
                v.push(gap(m, 1.0, 0.04, 2.1, 0.0));
            } else {
                v.push(gap(m, 0.95, base + 0.75 + f as f32 * 2.7, 1.25, 0.0));
            }
        }
    }
    v.retain(|g| g.y1 < top - 0.15);
    v
}

#[allow(clippy::too_many_arguments)]
fn dwelling(k: &mut Kit, w: f32, h: f32, d: f32, style: u8, col: [f32; 3], low: f32, seed: i32) {
    let over = (0.6f32, 0.6f32);
    let (a, b) = (w * 0.5 - over.0, d * 0.5 - over.1);
    let base = 0.5;
    let eaves = (h - a * 0.75).max(3.0).min(h - 0.8);
    let tone = 0.9 + 0.2 * dice(seed, 3);
    let (gable, side) = (windows(2.0 * a, base, eaves, true), windows(2.0 * b, base, eaves, false));
    let back = windows(2.0 * a, base, eaves, false);
    let dark = [[0.56, 0.44, 0.33], [0.47, 0.38, 0.30], [0.64, 0.52, 0.39]][seed as usize % 3];
    let paint = match style {
        0 => (M::Plank, dark),
        1 => (M::Plaster, col.map(|c| (c * tone).min(0.9))),
        _ => (M::Brick, [0.55 * tone, 0.40 * tone, 0.33 * tone]),
    };
    let shutter = (style != 2).then_some([[0.20, 0.36, 0.26], [0.50, 0.14, 0.11], [0.22, 0.32, 0.40]][seed as usize / 3 % 3]);
    let form = House { a, b, base, eaves, ridge: h - 0.12, over, wall: paint, stone: (M::Stone, STONE), roof: (M::Shingle, [[0.30, 0.30, 0.31], [0.42, 0.24, 0.18]][(style > 0) as usize]), wood: OLD, shutter, logs: style == 0, open: false, gaps: [&gable, &side, &back, &side], seed };
    built::house(k, &form, low.min(-0.6));
    let slope = (form.ridge - eaves) / a;
    chimney(k, a * 0.42, -b * 0.35, form.ridge - slope * (a * 0.42 + 0.4) - 0.1, h + 0.6, (M::Stone, STONE));
}

/// One can fly through it.
fn barn(k: &mut Kit, w: f32, h: f32, d: f32, style: u8, low: f32, seed: i32) {
    let over = (0.7f32, 0.8f32);
    let (a, b) = (w * 0.5 - over.0, d * 0.5 - over.1);
    let eaves = (h - a * 0.62).max(2.8).min(h - 0.8);
    let gate = [gap(a, (a * 1.25).min(6.0), 0.02, (eaves - 0.35).min(5.5), 0.0)];
    let hay = [gap(b, (b * 0.5).min(3.0), (eaves * 0.45).max(1.2), (eaves * 0.36).min(1.6), 0.0)];
    let wall = if style == 0 { (M::Plank, OLD) } else { (M::Stone, STONE) };
    let form = House { a, b, base: 0.35, eaves, ridge: h - 0.12, over, wall, stone: (M::Stone, STONE), roof: (M::Shingle, [0.30, 0.295, 0.29]), wood: OLD.map(|c| c * 0.9), shutter: None, logs: style == 0, open: true, gaps: [&gate, &hay, &gate, &hay], seed };
    built::house(k, &form, low.min(-0.6));
}

fn tower(k: &mut Kit, w: f32, h: f32, style: u8, low: f32, seed: i32) {
    let r = w * 0.5;
    let thick = (r * 0.24).clamp(0.6, 1.8);
    let teeth = |x: f32| if (x / 1.75).rem_euclid(1.0) < 0.5 { 0.0 } else { -0.95 };
    let fallen = |x: f32| (1.0 - 0.45 * decay(x, seed as f32 % 97.0)) * h;
    k.paint(M::Stone, STONE);
    let door = (r * 0.8).clamp(1.6, 4.0);
    let rows = ((h - 3.0) / 6.0).floor().max(0.0) as usize;
    let win = (r * 0.4).clamp(0.8, 2.6);
    if style == 1 {
        let side = |two: bool| {
            let mut g: Vec<Gap> = if two { vec![gap(r, door, 0.02, (door * 1.4).min(h * 0.7), door * 0.45)] } else { Vec::new() };
            g.extend((1..=rows).map(|i| gap(r, win, i as f32 * 6.0, 3.0, win * 0.45)).filter(|g| g.y0 + 4.2 < h && g.y0 > door * 1.4 + 0.6));
            g
        };
        let (s, e) = (side(true), side(false));
        walls(k, r, r, thick, [&s, &e, &s, &e], 0.875, low.min(-0.5), &|i, x| h + teeth(x + i as f32 * 0.4), Some(CUT));
    } else {
        let len = TAU * r;
        let mut g = vec![gap(len * 0.25, door, 0.02, (door * 1.4).min(h * 0.7), door * 0.45), gap(len * 0.75, door, 0.02, (door * 1.4).min(h * 0.7), door * 0.45)];
        g.extend((1..=rows).map(|i| gap(len * if i % 2 == 0 { 0.25 } else { 0.5 }, win, i as f32 * 6.0, 3.0, win * 0.45)).filter(|g| g.y0 + 4.2 < h * if style == 2 { 0.55 } else { 1.0 } && g.y0 > door * 1.4 + 0.6));
        let m = Wall { len, thick, gaps: &g, broken: 0.85, round: r };
        wall(k, m, &|_| low.min(-0.5), &|x| if style == 2 { fallen(x).max(door * 1.4 + 1.2) } else { h + teeth(x) });
        dress(k, m, CUT);
    }
}

/// A building that was never finished: floors on columns.
#[allow(clippy::too_many_arguments)]
fn shell(k: &mut Kit, w: f32, h: f32, d: f32, floors: usize, style: u8, low: f32, seed: i32) {
    let (a, b) = (w * 0.5, d * 0.5);
    let high = h / floors as f32;
    let (nx, nz) = ((w / 6.0).round().max(1.0) as usize, (d / 6.0).round().max(1.0) as usize);
    let (sx, sz) = ((w - 0.9) / nx as f32, (d - 0.9) / nz as f32);
    k.paint(M::Concrete, PALE);
    k.block(v3(-a, low, -b), v3(a, 0.05, b), 0.03);
    // a shaft through all floors, for diving
    let well = (nx >= 3 && nz >= 3).then_some((nx / 2, nz / 2));
    for f in 0..floors {
        let (y0, y1) = (f as f32 * high + if f == 0 { 0.05 } else { 0.0 }, (f + 1) as f32 * high);
        let t = 0.24;
        k.paint(M::Concrete, [0.60, 0.59, 0.56]);
        match well {
            Some((i, j)) => {
                let (x0, x1) = (0.45 - a + i as f32 * sx + 0.25, 0.45 - a + (i + 1) as f32 * sx - 0.25);
                let (z0, z1) = (0.45 - b + j as f32 * sz + 0.25, 0.45 - b + (j + 1) as f32 * sz - 0.25);
                for (lo, hi) in [((-a, -b), (a, z0)), ((-a, z1), (a, b)), ((-a, z0), (x0, z1)), ((x1, z0), (a, z1))] {
                    k.block(v3(lo.0, y1 - t, lo.1), v3(hi.0, y1, hi.1), 0.0);
                }
            }
            None => k.block(v3(-a, y1 - t, -b), v3(a, y1, b), 0.03),
        }
        for j in 0..=nz {
            for i in 0..=nx {
                let (x, z) = (0.45 - a + i as f32 * sx, 0.45 - b + j as f32 * sz);
                k.block(v3(x - 0.2, y0, z - 0.2), v3(x + 0.2, y1 - t, z + 0.2), 0.02);
            }
        }
        if style == 0 {
            continue;
        }
        // brick between the outer columns
        for side in 0..4usize {
            let (n, s, l, off) = if side % 2 == 0 { (nx, sx, a, b) } else { (nz, sz, b, a) };
            k.within(Affine3A::from_rotation_y(FRAC_PI_2 * side as f32) * Affine3A::from_translation(v3(0.45 - l, 0.0, off - 0.33)), |k| {
                for i in 0..n {
                    let q = seed + (f * 97 + side * 31 + i) as i32;
                    let whole = dice(q, 1);
                    if style == 1 && whole < 0.45 {
                        continue;
                    }
                    let free = s - 0.4;
                    let hole = [gap(free * 0.5, (free * 0.55).min(3.0), if dice(q, 2) < 0.3 { 0.0 } else { 0.85 }, (high - t) * 0.55, 0.0)];
                    let g: &[Gap] = if dice(q, 3) < 0.75 { &hole } else { &[] };
                    k.paint(M::Brick, [0.56, 0.42, 0.35]);
                    k.within(Affine3A::from_translation(v3(i as f32 * s + 0.2, y0, 0.12)), |k| {
                        let hole: Vec<Gap> = g.to_vec();
                        wall(k, Wall { len: free, thick: 0.24, gaps: &hole, broken: 0.0, round: 0.0 }, &|_| 0.0, &|_| (high - t - (y0 - f as f32 * high)) * if style == 1 && whole < 0.65 { 0.45 } else { 1.0 });
                    });
                }
            });
        }
    }
}

fn container(k: &mut Kit, w: f32, l: f32, style: u8, col: [f32; 3]) {
    let (a, b, y, h) = (w * 0.5, l * 0.5, 0.16, 2.59f32);
    k.paint(M::Metal, col.map(|c| c * 0.92));
    k.wear = 0.5;
    for (x, z) in [(-a, -b), (a, -b), (a, b), (-a, b)] {
        k.block(v3(x - 0.09 * x.signum() - 0.09, 0.0, z - 0.09 * z.signum() - 0.09), v3(x - 0.09 * x.signum() + 0.09, h, z - 0.09 * z.signum() + 0.09), 0.012);
    }
    for (y0, y1) in [(0.02, y), (h - 0.12, h - 0.01)] {
        for s in [-1.0f32, 1.0] {
            k.block(v3(s * (a - 0.055) - 0.045, y0, 0.18 - b), v3(s * (a - 0.055) + 0.045, y1, b - 0.18), 0.01);
            k.block(v3(0.18 - a, y0, s * (b - 0.055) - 0.045), v3(a - 0.18, y1, s * (b - 0.055) + 0.045), 0.01);
        }
    }
    let inner = Some((M::Sheet, [0.55, 0.55, 0.53]));
    for s in [0.0f32, 1.0] {
        k.within(Affine3A::from_rotation_y(FRAC_PI_2 + PI * s) * Affine3A::from_translation(v3(0.1 - b, y - 0.02, a - 0.05)), |k| {
            k.paint(M::Sheet, col);
            k.wall(l - 0.2, |_| h - y - 0.06, 0.056, &[], inner);
        });
        // doors at one end, a plain wall at the other
        if style == 0 || style == 2 && s > 0.0 {
            k.within(Affine3A::from_rotation_y(PI * s) * Affine3A::from_translation(v3(0.1 - a, y - 0.02, b - 0.05)), |k| {
                k.paint(M::Sheet, col);
                k.wall(w - 0.2, |_| h - y - 0.06, 0.056, &[], inner);
                if s == 0.0 {
                    k.paint(M::Metal, [0.62, 0.62, 0.60]);
                    k.fine(1, |k| for x in [0.35, 0.85, w - 1.05, w - 0.55] {
                        k.cone(v3(x, 0.05, 0.05), v3(x, h - y - 0.12, 0.05), 0.022, 0.022, 6, false);
                    });
                }
            });
        }
    }
    k.paint(M::Sheet, col.map(|c| c * 0.95));
    k.block(v3(0.05 - a, h - 0.07, 0.05 - b), v3(a - 0.05, h - 0.03, b - 0.05), 0.0);
    k.paint(M::Plank, [0.36, 0.29, 0.22]);
    k.block(v3(0.1 - a, y - 0.04, 0.1 - b), v3(a - 0.1, y, b - 0.1), 0.0);
}

#[allow(clippy::too_many_arguments)]
fn tunnel(k: &mut Kit, w: f32, h: f32, d: f32, style: u8, col: [f32; 3], low: f32) {
    let (a, b) = (w * 0.5, d * 0.5);
    if style == 1 {
        let t = (w * 0.06).clamp(0.2, 0.6);
        k.paint(M::Concrete, col);
        k.block(v3(-a, low, -b), v3(a, 0.08, b), 0.02);
        for s in [-1.0f32, 1.0] {
            k.block(v3((s * a).min(s * (a - t)), 0.079, -b), v3((s * a).max(s * (a - t)), h - t, b), 0.02);
        }
        k.block(v3(-a, h - t - 0.001, -b), v3(a, h, b), 0.03);
        return;
    }
    // it lies a little in the ground
    let r = a.min(h * 0.5);
    let t = if style == 0 { (r * 0.10).clamp(0.12, 0.4) } else { 0.08 };
    k.paint(if style == 0 { M::Concrete } else { M::Sheet }, if style == 0 { col } else { [0.60, 0.61, 0.60] });
    let y = r - (r * 0.12).min(0.5);
    ring(k, v3(0.0, y, -b), r, r - t, d, 28);
    // feet, or it would roll away
    k.paint(M::Concrete, PALE);
    let n = (d / 5.0).round().max(1.0) as usize;
    for i in 0..n {
        let z = -b + (i as f32 + 0.5) * d / n as f32;
        for s in [-1.0f32, 1.0] {
            let x = s * r * 0.72;
            k.block(v3(x - 0.25, low, z - 0.3), v3(x + 0.25, y - (r * r - x * x).max(0.0).sqrt() + t * 0.5, z + 0.3), 0.02);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn bridge(k: &mut Kit, w: f32, h: f32, d: f32, spans: usize, style: u8, col: [f32; 3], low: f32) {
    let (a, b) = (w * 0.5, d * 0.5);
    let step = d / spans as f32;
    if style == 1 {
        let pier = (step * 0.18).clamp(0.8, 4.0);
        let deck = 1.2f32.min(h * 0.25);
        let open = step - pier;
        let top = h - deck;
        let holes: Vec<Gap> = (0..spans).map(|i| gap((i as f32 + 0.5) * step, open, 0.02, top, (open * 0.5).min(top * 0.8))).collect();
        k.paint(M::Stone, STONE);
        k.within(Affine3A::from_rotation_y(FRAC_PI_2) * Affine3A::from_translation(v3(-b, 0.0, a)), |k| {
            let m = Wall { len: d, thick: w, gaps: &holes, broken: 0.0, round: 0.0 };
            wall(k, m, &|_| low.min(-0.5), &|_| h - 0.25);
            dress(k, m, CUT);
        });
        k.paint(M::Concrete, PALE);
        k.block(v3(-a - 0.15, h - 0.26, -b), v3(a + 0.15, h, b), 0.03);
        k.paint(M::Stone, CUT);
        for s in [-1.0f32, 1.0] {
            k.block(v3(s * (a - 0.2) - 0.2, h - 0.01, 0.01 - b), v3(s * (a - 0.2) + 0.2, h + 0.95, b - 0.01), 0.04);
        }
        return;
    }
    let deep = (step * 0.05).clamp(0.35, 1.6);
    k.paint(M::Concrete, [0.60, 0.59, 0.56]);
    k.block(v3(-a, h - 0.30, -b), v3(a, h, b), 0.03);
    let beams = (w / 2.6).ceil().max(2.0) as usize;
    if style == 0 {
        for i in 0..beams {
            let x = (0.5 - a) + (w - 1.0) * i as f32 / (beams - 1) as f32;
            k.block(v3(x - 0.2, h - 0.29 - deep, 0.02 - b), v3(x + 0.2, h - 0.29, b - 0.02), 0.03);
        }
    } else {
        k.paint(M::Metal, col);
        k.wear = 0.45;
        let tall = (h * 0.6).min(w * 0.9).clamp(1.6, 7.0);
        let n = (d / tall).round().max(1.0) as usize;
        let e = d / n as f32;
        for s in [-1.0f32, 1.0] {
            let x = s * (a + 0.14);
            for y in [h - 0.2, h + tall] {
                k.girder(v3(x, y, -b), v3(x, y, b), 0.26, 0.3);
            }
            for i in 0..=n {
                let z = -b + 0.14 + (d - 0.28) * i as f32 / n as f32;
                k.girder(v3(x, h - 0.1, z), v3(x, h + tall - 0.12, z), 0.2, 0.2);
                if i < n {
                    let (z0, z1) = (-b + i as f32 * e + 0.2, -b + (i + 1) as f32 * e - 0.2);
                    let (y0, y1) = if i * 2 < n { (h, h + tall - 0.1) } else { (h + tall - 0.1, h) };
                    k.bar(v3(x, y0, z0), v3(x, y1, z1), 0.14, 0.14);
                }
            }
        }
        for i in 0..=n {
            let z = -b + 0.14 + (d - 0.28) * i as f32 / n as f32;
            k.girder(v3(-a, h - 0.45, z), v3(a, h - 0.45, z), 0.2, 0.3);
            if tall > 4.0 {
                k.girder(v3(-a, h + tall, z), v3(a, h + tall, z), 0.2, 0.24);
            }
        }
    }
    let under = if style == 0 { h - 0.28 - deep } else { h - 0.59 };
    for i in 0..=spans {
        let z = (-b + 0.8) + (d - 1.6) * i as f32 / spans as f32;
        if under < 1.0 {
            continue;
        }
        k.paint(M::Concrete, col.map(|c| c * 0.98));
        k.block(v3(-a + 0.1, under - 0.7, z - 0.6), v3(a - 0.1, under, z + 0.6), 0.04);
        let legs = if w > 5.0 { &[-0.6f32, 0.6][..] } else { &[0.0][..] };
        for x in legs {
            k.cone(v3(x * a, low.min(-0.4), z), v3(x * a, under - 0.69, z), 0.45, 0.45, 16, false);
        }
    }
    if style == 0 {
        for s in [-1.0f32, 1.0] {
            k.rail(&[v3(s * (a - 0.1), h, 0.1 - b), v3(s * (a - 0.1), h, b - 0.1)]);
        }
    }
}

/// A ring to fly through, on two legs.
#[allow(clippy::too_many_arguments)]
fn hoop(k: &mut Kit, w: f32, h: f32, d: f32, style: u8, col: [f32; 3], low: f32) {
    let r = (w * 0.5).min(h * 0.5);
    let e = (d * 0.5).max(0.1);
    let y = h - r;
    k.paint(M::Metal, col);
    k.wear = 0.35;
    if style == 0 {
        let line: Vec<(f32, f32)> = (0..=10).map(|i| { let (s, c) = (i as f32 / 10.0 * TAU).sin_cos(); (r - e + e * c, e * s) }).collect();
        k.lathe(v3(0.0, y, 0.0), Vec3::Z, &line, 40);
    } else {
        let at = |i: usize| { let (s, c) = (i as f32 / 6.0 * TAU).sin_cos(); v3(c * (r - e), y + s * (r - e), 0.0) };
        for i in 0..6 {
            k.tube(at(i), at(i + 1), e, 10);
            k.lathe(at(i) - Vec3::Y * e * 1.1, Vec3::Y, &[(0.0, 0.0), (e * 0.85, e * 0.3), (e * 1.14, e * 1.1), (e * 0.85, e * 1.9), (0.0, e * 2.2)], 10);
        }
    }
    k.paint(M::Metal, STEEL);
    let x = r * 0.62;
    let on = y - ((r - e).powi(2) - x * x).max(0.0).sqrt();
    if on > 0.1 {
        for s in [-1.0f32, 1.0] {
            k.tube(v3(s * x, -0.05, 0.0), v3(s * x, on, 0.0), e * 0.8, 10);
        }
    }
    k.paint(M::Concrete, PALE);
    for s in [-1.0f32, 1.0] {
        k.block(v3(s * x - 0.4, low.min(-0.3), -0.4), v3(s * x + 0.4, 0.12, 0.4), 0.03);
    }
}

fn pole(k: &mut Kit, r: f32, h: f32, arms: usize, style: u8, col: [f32; 3], low: f32) {
    let low = low.min(-0.4);
    if style == 2 {
        k.wear = 0.2;
        let n = (h / 1.2).ceil().max(2.0) as usize;
        for i in 0..n {
            k.paint(M::Metal, if i % 2 == 0 { [0.62, 0.10, 0.08] } else { [0.82, 0.82, 0.80] });
            k.wear = 0.2;
            k.cone(v3(0.0, if i == 0 { low } else { h * i as f32 / n as f32 }, 0.0), v3(0.0, h * (i + 1) as f32 / n as f32, 0.0), r, r, 12, i + 1 == n);
        }
    } else {
        if style == 1 { k.paint(M::Wood, [0.42, 0.35, 0.28]) } else { k.paint(M::Metal, col) };
        k.wear = 0.35;
        k.cone(v3(0.0, low, 0.0), v3(0.0, h, 0.0), r, r * 0.7, 12, true);
    }
    for i in 0..arms {
        let y = h - 0.35 - i as f32 * 0.9;
        if y < 1.0 {
            break;
        }
        let l = 1.1 + r * 2.0;
        if style == 1 { k.paint(M::Plank, [0.42, 0.35, 0.28]) } else { k.paint(M::Metal, STEEL) };
        k.bar(v3(-l, y, r * 0.9 + 0.05), v3(l, y, r * 0.9 + 0.05), 0.1, 0.12);
        k.paint(M::Glass, [0.4, 0.5, 0.2]);
        k.fine(1, |k| for x in [-l + 0.1, -l * 0.5, l * 0.5, l - 0.1] {
            k.lathe(v3(x, y + 0.06, r * 0.9 + 0.05), Vec3::Y, &[(0.05, 0.0), (0.06, 0.08), (0.03, 0.12), (0.05, 0.18), (0.0, 0.22)], 8);
        });
    }
}

/// Four legs with ties between them, narrower towards the top.
fn lattice(k: &mut Kit, w0: f32, w1: f32, h: f32, col: [f32; 3], low: f32) {
    k.paint(M::Concrete, PALE);
    let a = w0 * 0.5;
    for (x, z) in [(-a, -a), (a, -a), (a, a), (-a, a)] {
        k.block(v3(x - 0.3, low.min(-0.4), z - 0.3), v3(x + 0.3, 0.15, z + 0.3), 0.03);
    }
    k.paint(M::Metal, col);
    k.wear = 0.4;
    let leg = (w0 * 0.05).clamp(0.08, 0.3);
    let half = |y: f32| (w0 + (w1 - w0) * y / h) * 0.5;
    let corner = |i: usize, y: f32| { let e = half(y); v3([-e, e, e, -e][i % 4], y, [-e, -e, e, e][i % 4]) };
    let mut y = 0.1;
    for i in 0..4 {
        k.bar(corner(i, y), corner(i, h), leg, leg);
    }
    while y < h - 0.3 {
        let next = (y + (half(y) * 2.2).clamp(1.2, 9.0)).min(h);
        for i in 0..4 {
            k.bar(corner(i, next), corner(i + 1, next), leg * 0.6, leg * 0.6);
            let (p, q) = if (i + (y * 10.0) as usize).is_multiple_of(2) { (corner(i, y), corner(i + 1, next)) } else { (corner(i + 1, y), corner(i, next)) };
            k.bar(p, q, leg * 0.5, leg * 0.5);
        }
        y = next;
    }
}

fn crane(k: &mut Kit, w: f32, h: f32, d: f32, col: [f32; 3], low: f32) {
    // the mast stands a third from the short end
    let (back, front) = (-w * 0.27, w * 0.73);
    let jib = h * 0.88;
    k.within(Affine3A::from_translation(v3(-w * 0.23, 0.0, 0.0)), |k| {
        lattice(k, d, d, jib, col, low);
        let e = d * 0.4;
        k.paint(M::Metal, col);
        k.wear = 0.4;
        for z in [-e, e] {
            k.bar(v3(back, jib + 0.2, z), v3(front, jib + 0.2, z), 0.14, 0.14);
        }
        k.bar(v3(0.0, jib + 1.4, 0.0), v3(front, jib + 1.4, 0.0), 0.14, 0.14);
        let n = (front / 2.4) as usize;
        for i in 0..n {
            let x = front * i as f32 / n as f32;
            let next = front * (i + 1) as f32 / n as f32;
            for z in [-e, e] {
                k.bar(v3(x, jib + 0.2, z), v3((x + next) * 0.5, jib + 1.4, 0.0), 0.06, 0.06);
                k.bar(v3((x + next) * 0.5, jib + 1.4, 0.0), v3(next, jib + 0.2, z), 0.06, 0.06);
            }
            k.bar(v3(next, jib + 0.2, -e), v3(next, jib + 0.2, e), 0.06, 0.06);
        }
        // top, ties, counterweight, cab
        for z in [-e, e] {
            k.bar(v3(z * 0.01, jib, z), v3(z * 0.01, h, 0.0), 0.16, 0.16);
        }
        for x in [back + 1.0, front * 0.62] {
            k.tube(v3(0.0, h - 0.1, 0.0), v3(x, jib + if x > 0.0 { 1.45 } else { 0.25 }, 0.0), 0.04, 5);
        }
        k.paint(M::Concrete, PALE);
        k.block(v3(back, jib - 1.6, -e * 0.9), v3(back + 2.2, jib + 0.14, e * 0.9), 0.04);
        k.paint(M::Metal, [0.80, 0.80, 0.78]);
        k.block(v3(d * 0.55, jib - 2.0, e * 0.2), v3(d * 0.55 + 1.5, jib + 0.1, e * 0.2 + 1.3), 0.06);
        k.paint(M::Glass, [0.4, 0.5, 0.2]);
        k.quad([v3(d * 0.55 + 1.505, jib - 1.5, e * 0.2 + 1.2), v3(d * 0.55 + 1.505, jib - 1.5, e * 0.2 + 0.1), v3(d * 0.55 + 1.505, jib - 0.3, e * 0.2 + 0.1), v3(d * 0.55 + 1.505, jib - 0.3, e * 0.2 + 1.2)]);
        // hook on its rope
        k.paint(M::Metal, STEEL);
        let x = front * 0.7;
        k.tube(v3(x, jib * 0.55, 0.0), v3(x, jib + 0.2, 0.0), 0.03, 5);
        k.block(v3(x - 0.3, jib * 0.55 - 0.7, -0.15), v3(x + 0.3, jib * 0.55, 0.15), 0.04);
    });
}

fn tank(k: &mut Kit, r: f32, h: f32, style: u8, col: [f32; 3], low: f32) {
    k.paint(M::Concrete, PALE);
    if style == 2 {
        // open at the bottom and the top: one can dive through
        let t = (r * 0.03).clamp(0.2, 0.6);
        let foot = h * 0.10;
        let wide = |y: f32| r * (0.62 + 0.38 * ((h * 0.74 - y) / (h * 0.74)).powi(2)).min(1.0);
        let n = 12;
        let mut line: Vec<(f32, f32)> = (0..=n).map(|i| { let y = foot + (h - foot) * i as f32 / n as f32; (wide(y), y) }).collect();
        line.extend((0..=n).rev().map(|i| { let y = foot + (h - foot) * i as f32 / n as f32; (wide(y) - t, y) }));
        line.push((wide(foot), foot));
        k.paint(M::Concrete, [0.62, 0.61, 0.59]);
        k.lathe(Vec3::ZERO, Vec3::Y, &line, 36);
        for i in 0..16 {
            let (s, c) = (i as f32 / 16.0 * TAU).sin_cos();
            let e = wide(foot) - t * 0.5;
            k.cone(v3(c * r, low.min(-0.4), s * r), v3(c * e, foot + 0.1, s * e), 0.35, 0.3, 8, false);
        }
        return;
    }
    k.cone(v3(0.0, low, 0.0), v3(0.0, 0.2, 0.0), r + 0.25, r + 0.25, 32, true);
    if style == 1 {
        let roof = (r * 0.55).min(h * 0.3);
        k.paint(M::Sheet, col);
        k.lathe(Vec3::ZERO, Vec3::Y, &[(r, 0.19), (r, h * 0.33), (r, h * 0.66), (r, h - roof)], 32);
        k.paint(M::Metal, [0.60, 0.61, 0.60]);
        k.wear = 0.35;
        k.lathe(Vec3::ZERO, Vec3::Y, &[(0.0, h - roof - 0.05), (r + 0.12, h - roof - 0.04), (r + 0.12, h - roof), (0.3, h - 0.3), (0.3, h), (0.0, h)], 32);
    } else {
        k.paint(M::Metal, col);
        k.wear = 0.42;
        let dome = (r * 0.28).min(h * 0.25);
        k.lathe(Vec3::ZERO, Vec3::Y, &[(r, 0.19), (r, h * 0.33), (r, h * 0.66), (r, h - dome), (r * 0.93, h - dome * 0.55), (r * 0.68, h - dome * 0.2), (0.0, h)], 36);
        for y in [0.33, 0.66] {
            k.lathe(Vec3::ZERO, Vec3::Y, &[(r - 0.01, h * y - 0.06), (r + 0.05, h * y - 0.05), (r + 0.05, h * y + 0.05), (r - 0.01, h * y + 0.06)], 36);
        }
    }
    if h > 3.0 {
        k.ladder(v3(0.0, 0.2, r + 0.12), h - 0.2 - if style == 1 { (r * 0.55).min(h * 0.3) } else { (r * 0.28).min(h * 0.25) });
    }
}

// ---- all of it ----

/// Triangles one object costs, for the budget. The same object is asked for often.
pub fn cost(o: &Obj) -> usize {
    type Known = std::collections::HashMap<(u8, [u16; 3], u8, u8), usize>;
    thread_local! {
        static KNOWN: std::cell::RefCell<Known> = std::cell::RefCell::new(Known::default());
        static FLAT: Ground = Ground { lo: vec2(-512.0, -512.0), n: 64, cell: 16.0, h: vec![0.0; 65 * 65], kind: Vec::new(), air: Vec::new(), air_n: 0, under: None, lids: Vec::new(), wide: Vec::new(), wide_air: (0, Vec::new()) };
    }
    // (trees of a kind cost nearly the same)
    let plant = list::is_plant(o.kind);
    let key = (o.kind, if plant { [0; 3] } else { o.size }, o.style, o.n);
    if let Some(c) = KNOWN.with_borrow(|k| k.get(&key).copied()) {
        return c;
    }
    let c = FLAT.with(|g| {
        let mut k = Kit::new();
        k.sheet = 1;
        build(&mut k, &Obj { x: 0, y: 0, z: 0, ..*o }, g, 0);
        k.t.len()
    });
    KNOWN.with_borrow_mut(|k| {
        if k.len() > 20_000 {
            k.clear();
        }
        k.insert(key, c)
    });
    c
}

pub fn triangles(m: &Map) -> usize {
    m.objects.iter().map(cost).sum()
}

/// Whether a map costs more than `most`, without building all of it to know.
pub fn more_than(m: &Map, most: usize) -> bool {
    let mut sum = 0;
    m.objects.iter().any(|o| {
        sum += cost(o);
        sum > most
    })
}

/// Everything that stands on a map, but `leave` (numbers of objects).
pub fn kit(m: &Map, g: &Ground, leave: &[usize]) -> Kit {
    let parts: Vec<usize> = (0..m.objects.len().div_ceil(24)).collect();
    let tris = triangles(m) + 1000;
    let mut k = Kit::new().gather((tris * 8 / 5, tris), &parts, |p| {
        let mut k = Kit::new();
        k.sheet = 1;
        for (i, o) in m.objects.iter().enumerate().skip(p * 24).take(24) {
            if !leave.contains(&i) {
                build(&mut k, o, g, i);
            }
        }
        k
    });
    k.sheet = 1;
    k
}

/// Where shadows are worth the most: around what was built.
fn sharp(m: &Map, g: &Ground) -> (Vec3, Vec3) {
    let mut at: Vec<Vec2> = m.objects.iter().filter(|o| !list::is_plant(o.kind)).map(|o| vec2(o.x as f32, o.z as f32) * 0.01).collect();
    if at.is_empty() {
        let s = m.start();
        at.push(vec2(s.0, s.1));
    }
    let mid = |v: &mut Vec<f32>| { v.sort_by(f32::total_cmp); v[v.len() / 2] };
    let (x, z) = (mid(&mut at.iter().map(|p| p.x).collect()), mid(&mut at.iter().map(|p| p.y).collect()));
    let y = g.at(x, z);
    (v3(x - 110.0, y - 25.0, z - 110.0), v3(x + 110.0, y + 60.0, z + 110.0))
}

fn grass(m: &Map, kit: &Kit) -> crate::look::Grow {
    let half = m.half();
    let grow = turf(kit, &spec(m, 0.0));
    Box::new(move |k, g, lo, side| {
        // (nothing grows beyond the rim)
        if lo.x >= -half && lo.y >= -half && lo.x + side <= half && lo.y + side <= half {
            grow(k, g, lo, side);
        }
    })
}

pub fn scene(m: &Map, g: Ground, kit: Kit) -> Scene {
    let sharp = sharp(m, &g);
    let grass = grass(m, &kit);
    Scene { kit, ground: g, sharp, light: CUSTOM, style: style_of(m), grass: Some(grass) }
}

// ---- changes while it is shown ----

/// Everything that stands on the map anew, but `leave`.
pub fn show_objects(m: &Map, leave: &[usize]) {
    live::build(|g| {
        let k = kit(m, g, leave);
        let grass = grass(m, &k);
        (k, Some(grass))
    });
}

/// The shadows of the sun after changes.
pub fn show_shadows(m: &Map) {
    live::shadows(|g| sharp(m, g));
}

/// What the pointer holds.
pub fn show_held(held: &[Obj]) {
    live::hold(|g| {
        let mut k = Kit::new();
        k.sheet = 1;
        for (i, o) in held.iter().enumerate() {
            build(&mut k, o, g, i);
        }
        k.end();
        k
    });
}

/// The ground after a change to these cells of the map. While a brush still
/// works on it, it is `rough`: without the ledges of steep rock.
pub fn show_ground(m: &Map, area: [usize; 4], rough: bool) {
    let n = m.n();
    // (a point of the map bends the ground two cells around it)
    let lo = [area[0], area[1]].map(|v| v.saturating_sub(2) * 4);
    let hi = [area[2], area[3]].map(|v| (v + 2).min(n) * 4);
    let whole = (!rough).then(|| ground(m));
    live::dig([lo[0], lo[1], hi[0], hi[1]], rough, |g| {
        let w = g.n + 1;
        if let Some(new) = whole {
            for j in lo[1]..=hi[1] {
                let row = j * w + lo[0]..j * w + hi[0] + 1;
                g.h[row.clone()].copy_from_slice(&new.h[row]);
            }
            (g.kind, g.air) = (new.kind, new.air);
        } else {
            let at = between(m);
            for j in lo[1]..=hi[1] {
                for i in lo[0]..=hi[0] {
                    g.h[j * w + i] = at(i, j);
                }
            }
            paint(g, m, Some([lo[0], lo[1], hi[0], hi[1]]));
        }
    });
}

/// Heights every metre one by one, as `heights` has them.
fn between(m: &Map) -> impl Fn(usize, usize) -> f32 + '_ {
    let (c, n) = (m.n(), m.n() * 4);
    let w = [0.0f32, 0.25, 0.5, 0.75].map(|t| [((-0.5 * t + 1.0) * t - 0.5) * t, (1.5 * t - 2.5) * t * t + 1.0, ((-1.5 * t + 2.0) * t + 0.5) * t, (0.5 * t - 0.5) * t * t]);
    move |i, j| {
        // (the rim itself is made with the country around)
        let (i, j) = (i.min(n), j.min(n));
        let mut y = 0.0;
        for (b, q) in w[j % 4].iter().enumerate() {
            for (a, p) in w[i % 4].iter().enumerate() {
                let (u, v) = ((i / 4 + a).saturating_sub(1).min(c), (j / 4 + b).saturating_sub(1).min(c));
                y += p * q * m.h[v * (c + 1) + u] as f32 * em::UNIT;
            }
        }
        y
    }
}

pub(super) fn make(m: &Map) -> Scene {
    let mut g = ground(m);
    around(&mut g, m);
    let kit = kit(m, &g, &[]);
    scene(m, g, kit)
}

/// The water of a map, as wide as it is.
pub fn water(m: &Map) -> Vec<Landmark> {
    let l = m.half() * 2.0;
    m.water_level().map(|w| (v3(0.0, w - 0.5, 0.0), v3(l, 1.0, l), Color::new(0.08, 0.27, 0.32, 1.0))).into_iter().collect()
}

pub(super) fn plan() -> Plan {
    let m = current();
    let s = make(&m);
    let (x, z, yaw) = m.start();
    let dir = yaw - PI;
    let n = s.ground.n;
    let near = Near { n, h: s.ground.h.clone(), off: Vec::new() };
    let half = m.half();
    let mut p = super::scape::plan((Vec::new(), s), water(&m), (vec2(x, z), vec2(dir.sin(), dir.cos())));
    p.relief = Relief { w: n + 1, d: n + 1, x0: -half, z0: -half, cell: 1.0, h: near.h.clone(), near: Some(Box::new(near)) };
    p.half = half;
    p.shape = Box::new(Bare);
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::generate::Spec;

    fn flat() -> Map {
        let mut m = Map::new(0, Spec { land: 0, rough: 0, sea: 0, seed: 1, green: 0 });
        m.h.fill(0);
        m.objects.clear();
        m
    }

    /// Every kind in every style and in its least, usual and largest size.
    fn all() -> Vec<Obj> {
        let mut v = Vec::new();
        for k in list::KINDS {
            for style in 0..k.styles.len().max(1) as u8 {
                for (size, n) in [(k.min, k.count.1), (k.size, k.count.0), (k.max, k.count.2)] {
                    v.push(Obj { size, n, style, ..list::fresh(k.id) });
                }
            }
        }
        v
    }

    /// Maps full to the brim for measuring: `ED_FULL=<folder> ED_TRIS=<number>`.
    #[test]
    #[ignore]
    fn full_maps() {
        use crate::editor::map::{Spot, MAX_OBJECTS, MAX_PLANTS, MAX_TRIS};
        let Ok(dir) = std::env::var("ED_FULL") else { return };
        let most = std::env::var("ED_TRIS").ok().and_then(|t| t.parse().ok()).unwrap_or(MAX_TRIS);
        let town: Vec<u8> = list::KINDS.iter().filter(|k| k.group == 0).map(|k| k.id).collect();
        let props: Vec<u8> = list::KINDS.iter().filter(|k| k.group == 5 || k.group == 2).map(|k| k.id).collect();
        let every: Vec<u8> = list::KINDS.iter().map(|k| k.id).collect();
        for (name, kinds, green, land) in [("town", town.clone(), 0u8, 1u8), ("props", props, 0, 1), ("every", every, 50, 1), ("woods", vec![list::TREE, list::FIR, list::HOUSE], 100, 1), ("desert", town, 50, generate::DESERT)] {
            let mut m = Map::new(0, Spec { land, rough: 25, sea: 0, seed: 7, green });
            m.name = name.to_uppercase();
            m.objects.retain(|o| (o.x as f32).hypot(o.z as f32) > 16000.0);
            m.gates = (0..8).map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                Spot { x: (a.cos() * 7000.0) as i32, z: (a.sin() * 7000.0) as i32, y: 150, yaw: ((-a.to_degrees() + 360.0) * 10.0) as u16 % 3600, kind: 0 }
            }).collect();
            m.rules.tod = 1;
            let mut r = 77u32;
            let mut dice = |n: u32| {
                r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (r >> 8) % n
            };
            let (mut tris, mut miss) = (triangles(&m), 0);
            for i in 0.. {
                let o = list::fresh(kinds[i % kinds.len()]);
                let (x, z) = (dice(30000) as i32 - 15000, dice(30000) as i32 - 15000);
                let wide = o.size[0].max(o.size[2]) as f32 * 5.0;
                if ((x as f32).hypot(z as f32) - 7000.0).abs() < 500.0 + wide {
                    continue;
                }
                let o = Obj { x, z, yaw: dice(3600) as u16, style: dice(list::kind(o.kind).unwrap().styles.len().max(1) as u32) as u8, color: dice(16) as u8, ..o };
                let c = cost(&o);
                if tris + c > most || list::is_plant(o.kind) && m.plants() >= MAX_PLANTS {
                    miss += 1;
                    if miss > 200 {
                        break;
                    }
                    continue;
                }
                tris += c;
                m.objects.push(o);
                if m.objects.len() >= MAX_OBJECTS {
                    break;
                }
            }
            m.tidy();
            let b = crate::editor::pack::write(&m, false);
            println!("{name}: {} objects, {} plants, {tris} triangles, {} KB", m.objects.len(), m.plants(), b.len() / 1000);
            std::fs::write(format!("{dir}/{name}.bosco"), b).unwrap();
        }
    }

    #[test]
    fn single_heights_are_those_of_the_whole() {
        let m = Map::new(0, Spec { land: 2, rough: 80, sea: 0, seed: 5, green: 0 });
        let (n, h) = heights(&m);
        let at = between(&m);
        for (i, j) in [(100, 203), (77, 78), (300, 15), (256, 499), (401, 122)] {
            assert!((at(i, j) - h[j * (n + 1) + i]).abs() < 1e-3);
        }
    }

    /// Nothing is inside out, floats or lies in one plane with something else.
    #[test]
    fn the_catalogue_is_built_well() {
        let g = ground(&flat());
        let mut bad = Vec::new();
        for o in all() {
            let mut k = Kit::new();
            k.sheet = 1;
            build(&mut k, &o, &g, 0);
            k.end();
            assert!(!k.t.is_empty(), "{} is empty", list::kind(o.kind).unwrap().name);
            assert!(k.v.iter().all(|v| v.position.is_finite() && v.normal.is_finite()), "{o:?}");
            if o.size == list::kind(o.kind).unwrap().size {
                println!("{:>14} style {} {:>6} triangles", list::kind(o.kind).unwrap().name, o.style, k.t.len());
            }
            if !list::is_plant(o.kind) {
                // (what has no foundation goes into the ground)
                bad.extend(crate::look::check::faults(&k, |_, _| 0.0).into_iter().filter(|f| !f.contains("is sunk")).map(|f| format!("{:?} style {}: {f}", o.size, o.style)));
            }
        }
        assert!(bad.is_empty(), "{} faults:\n{}", bad.len(), bad.join("\n"));
    }
}
