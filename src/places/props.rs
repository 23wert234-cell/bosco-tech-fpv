//! What stands about on works and building sites: vehicles, containers,
//! rails, cranes, conveyors. All sizes in metres; what looks open is open.
use super::campus::{boxed, flat, paint};
use super::ruin::{lines, plate, HOLE, PANES, SHEET, SHEETS};
use super::*;

pub const YELLOW: [f32; 3] = [0.80, 0.56, 0.10];
pub const RED: [f32; 3] = [0.55, 0.13, 0.09];
pub const GREY: [f32; 3] = [0.46, 0.47, 0.47];
pub const DARK: [f32; 3] = [0.09, 0.09, 0.10];
pub const WHITE: [f32; 3] = [0.82, 0.82, 0.79];
pub const TIMBER: [f32; 3] = [0.42, 0.32, 0.21];

/// A thing at `c` that looks along `d`.
#[derive(Clone, Copy)]
pub struct At {
    pub c: Vec3,
    pub d: Vec2,
}

impl At {
    /// `a` metres ahead, `s` to the side, `y` up
    pub fn p(&self, a: f32, s: f32, y: f32) -> Vec3 {
        self.c + flat(self.d) * a + flat(vec2(-self.d.y, self.d.x)) * s + Vec3::Y * y
    }
    /// Box of painted steel: middle of its foot, half length and half width.
    pub fn steel(&self, b: &mut Build, (a, s, y): (f32, f32, f32), (l, w, h): (f32, f32, f32), c: [f32; 3]) {
        let k = vec2(pack(c), 0.0);
        self.shape(b, (a, s, y), (l, w), (l, w), h, Mat::Steel, k);
    }
    /// The same with another size at the top.
    #[allow(clippy::too_many_arguments)]
    pub fn shape(&self, b: &mut Build, (a, s, y): (f32, f32, f32), lo: (f32, f32), hi: (f32, f32), h: f32, m: Mat, k: Vec2) {
        let (u, w) = (flat(self.d), flat(vec2(-self.d.y, self.d.x)));
        b.taper(self.p(a, s, y), u * lo.0, w * lo.1, u * hi.0, w * hi.1, h, m, Some(k));
    }
    fn wheel(&self, b: &mut Build, (a, s): (f32, f32), r: f32, half: f32) {
        wheel(b, self.p(a, s, r - 0.04), self.d, r, half);
    }
}

/// Upright wheel that rolls along `d`.
pub fn wheel(b: &mut Build, c: Vec3, d: Vec2, r: f32, half: f32) {
    const N: usize = 12;
    let (u, w) = (flat(d), flat(vec2(-d.y, d.x)) * half);
    let rim = |k: usize, r: f32| {
        let (s, c) = (k as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
        u * c * r + Vec3::Y * s * r
    };
    let (tyre, hub) = (vec2(pack([0.075, 0.075, 0.08]), 0.0), vec2(pack([0.42, 0.40, 0.34]), 0.0));
    for k in 0..N {
        let (p, q) = (rim(k, r), rim(k + 1, r));
        b.flat([c + p + w, c + p - w, c + q - w, c + q + w], Mat::Paint, tyre);
        for (s, t) in [(1.0, [p, q]), (-1.0, [q, p])] {
            b.tri([c + w * s, c + t[0] + w * s, c + t[1] + w * s], [tyre; 3], Mat::Paint);
            let o = w * s + w.normalize() * 0.02 * s;
            b.tri([c + o, c + t[0] * 0.5 + o, c + t[1] * 0.5 + o], [hub; 3], Mat::Paint);
        }
    }
}

/// A beam between two points, `r` half as thick as it is.
pub fn beam(b: &mut Build, p: Vec3, q: Vec3, r: f32, c: [f32; 3]) {
    let d = (q - p).normalize_or(Vec3::Y);
    let u = d.cross(if d.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }).normalize() * r;
    let w = d.cross(u);
    let k = [vec2(pack(c), 0.0); 4];
    let o = [u + w, w - u, -u - w, u - w];
    for i in 0..4 {
        let (e, f) = (o[i], o[(i + 1) % 4]);
        b.quad([p + e, p + f, q + f, q + e], k, Mat::Steel);
    }
    b.quad([p + o[3], p + o[2], p + o[1], p + o[0]], k, Mat::Steel);
    b.quad([q + o[0], q + o[1], q + o[2], q + o[3]], k, Mat::Steel);
}

/// A dump truck of the quarry, 9 m long; loaded or not.
pub fn dumper(b: &mut Build, at: At, load: bool) {
    let y = YELLOW;
    at.steel(b, (0.2, 0.0, 1.1), (4.1, 0.9, 0.7), DARK);
    for (a, s) in [(2.7, 1.75), (2.7, -1.75), (-2.1, 1.6), (-2.1, -1.6)] {
        at.wheel(b, (a, s), 1.05, if a > 0.0 { 0.42 } else { 0.62 });
    }
    // bonnet, deck, cab and stairs
    at.steel(b, (3.6, 0.0, 1.2), (0.95, 1.5, 1.35), y);
    at.steel(b, (3.9, 0.0, 1.45), (0.70, 1.1, 0.9), DARK);
    at.steel(b, (3.0, 0.0, 2.5), (1.5, 2.2, 0.12), y);
    at.shape(b, (2.9, 1.15, 2.6), (0.85, 0.85), (0.75, 0.8), 1.45, Mat::Paint, vec2(pack([0.10, 0.12, 0.14]), 0.7));
    at.steel(b, (2.9, 1.15, 4.05), (0.95, 0.95, 0.10), y);
    for s in [0.35, 1.95] {
        at.steel(b, (3.65, s, 2.6), (0.05, 0.05, 1.45), y);
    }
    // the body: high sides, open to the back, a roof over the cab
    let k = vec2(pack(y), 0.0);
    at.shape(b, (-1.5, 0.0, 1.9), (2.6, 1.5), (3.0, 2.15), 0.9, Mat::Steel, k);
    for s in [-1.0, 1.0] {
        at.shape(b, (-1.5, 2.1 * s, 2.7), (3.0, 0.07), (3.0, 0.07), 1.35, Mat::Steel, k);
    }
    at.steel(b, (1.5, 0.0, 2.7), (0.08, 2.15, 1.65), y);
    at.steel(b, (2.4, 0.0, 4.32), (0.95, 2.15, 0.10), y);
    if load {
        at.shape(b, (-1.4, 0.0, 2.8), (2.7, 2.0), (1.2, 0.8), 1.7, Mat::Granite, vec2(0.75, 0.0));
    }
}

/// An excavator that digs `reach` metres ahead.
pub fn excavator(b: &mut Build, at: At, reach: f32) {
    let y = YELLOW;
    for s in [-1.55, 1.55] {
        at.shape(b, (0.0, s, 0.0), (1.9, 0.38), (2.6, 0.38), 0.55, Mat::Paint, vec2(pack(DARK), 0.0));
        at.shape(b, (0.0, s, 0.55), (2.6, 0.38), (2.1, 0.38), 0.55, Mat::Paint, vec2(pack(DARK), 0.0));
    }
    at.steel(b, (0.0, 0.0, 0.7), (1.0, 1.2, 0.6), DARK);
    at.steel(b, (-0.6, 0.0, 1.3), (2.4, 1.6, 1.3), y);
    at.steel(b, (-2.6, 0.0, 1.35), (0.6, 1.6, 1.5), GREY);
    at.shape(b, (1.0, 1.05, 1.35), (0.85, 0.55), (0.65, 0.5), 1.85, Mat::Paint, vec2(pack([0.10, 0.12, 0.14]), 0.7));
    at.steel(b, (0.95, 1.05, 3.2), (0.75, 0.56, 0.08), y);
    let (foot, knee, wrist) = (at.p(1.4, -0.3, 1.9), at.p(reach * 0.55, -0.3, 5.2), at.p(reach, -0.3, 1.6));
    let mid = foot.lerp(knee, 0.5) + Vec3::Y * 0.8;
    beam(b, foot, mid, 0.34, y);
    beam(b, mid, knee, 0.28, y);
    beam(b, knee + Vec3::Y * 0.3, wrist, 0.22, y);
    beam(b, at.p(1.9, -0.3, 1.5), mid - Vec3::Y * 0.3, 0.09, WHITE);
    beam(b, mid + Vec3::Y * 0.3, knee + Vec3::Y * 0.5, 0.08, WHITE);
    let hand = At { c: wrist - Vec3::Y * 1.3, d: at.d };
    hand.shape(b, (-0.3, 0.0, 0.0), (0.5, 0.7), (0.85, 0.8), 1.3, Mat::Steel, vec2(pack(GREY), 0.0));
}

/// A wheel loader with its bucket low.
pub fn loader(b: &mut Build, at: At) {
    for (a, s) in [(1.6, 1.15), (1.6, -1.15), (-1.7, 1.15), (-1.7, -1.15)] {
        at.wheel(b, (a, s), 0.85, 0.33);
    }
    at.steel(b, (0.0, 0.0, 0.8), (2.9, 0.75, 0.6), YELLOW);
    at.steel(b, (-2.1, 0.0, 1.3), (1.2, 0.95, 1.0), YELLOW);
    at.shape(b, (-0.2, 0.0, 1.4), (0.8, 0.75), (0.7, 0.7), 1.75, Mat::Paint, vec2(pack([0.10, 0.12, 0.14]), 0.7));
    at.steel(b, (-0.2, 0.0, 3.15), (0.85, 0.8, 0.1), YELLOW);
    for s in [-0.55, 0.55] {
        beam(b, at.p(0.9, s, 1.9), at.p(3.4, s, 0.8), 0.13, YELLOW);
    }
    at.shape(b, (3.8, 0.0, 0.08), (0.5, 1.45), (0.75, 1.5), 1.15, Mat::Steel, vec2(pack(GREY), 0.0));
}

/// A road lorry with a tipping bed.
pub fn lorry(b: &mut Build, at: At, c: [f32; 3], load: bool) {
    for a in [3.0, -1.2, -2.6] {
        for s in [-1.02, 1.02] {
            at.wheel(b, (a, s), 0.52, 0.2);
        }
    }
    at.steel(b, (0.0, 0.0, 0.7), (4.0, 0.45, 0.35), DARK);
    at.shape(b, (3.25, 0.0, 0.75), (1.0, 1.22), (0.85, 1.18), 2.2, Mat::Steel, vec2(pack(c), 0.0));
    at.shape(b, (3.62, 0.0, 1.75), (0.62, 1.1), (0.52, 1.05), 0.85, Mat::Paint, vec2(pack([0.08, 0.10, 0.12]), 0.8));
    at.steel(b, (-1.0, 0.0, 1.05), (3.1, 1.22, 0.15), GREY);
    for s in [-1.18, 1.18] {
        at.steel(b, (-1.0, s, 1.2), (3.1, 0.05, 1.25), GREY);
    }
    for a in [2.06, -4.06] {
        at.steel(b, (a, 0.0, 1.2), (0.05, 1.22, 1.25), GREY);
    }
    if load {
        at.shape(b, (-1.0, 0.0, 1.2), (3.0, 1.13), (1.8, 0.4), 1.75, Mat::Granite, vec2(0.85, 0.0));
    }
}

/// A rig that drills holes for blasting, its mast 9 m high.
pub fn drill(b: &mut Build, at: At) {
    for s in [-1.1, 1.1] {
        at.shape(b, (0.0, s, 0.0), (1.8, 0.28), (2.0, 0.28), 0.85, Mat::Paint, vec2(pack(DARK), 0.0));
    }
    at.steel(b, (-0.6, 0.0, 0.85), (1.7, 1.2, 1.35), RED);
    at.shape(b, (1.0, 0.75, 0.9), (0.6, 0.5), (0.55, 0.45), 1.6, Mat::Paint, vec2(pack([0.10, 0.12, 0.14]), 0.7));
    beam(b, at.p(2.5, -0.2, 0.1), at.p(2.1, -0.2, 9.0), 0.20, RED);
    beam(b, at.p(2.75, -0.2, 0.0), at.p(2.4, -0.2, 8.6), 0.06, GREY);
    beam(b, at.p(0.8, -0.2, 1.8), at.p(2.3, -0.2, 3.6), 0.10, WHITE);
}

/// A sea container of 12.2 m; `open` at both ends it can be flown through.
pub fn container(b: &mut Build, at: At, colour: usize, open: bool) {
    let c = SHEETS[colour % SHEETS.len()];
    let k = vec2(pack(c), 1.0);
    let (l, w, h) = (6.1, 1.22, 2.6);
    if open {
        at.shape(b, (0.0, 0.0, 0.0), (l, w), (l, w), 0.14, Mat::Steel, vec2(pack(TIMBER), 0.0));
        at.shape(b, (0.0, 0.0, h - 0.08), (l, w), (l, w), 0.08, Mat::Sheet, k);
        for s in [-1.0, 1.0] {
            at.shape(b, (0.0, (w - 0.04) * s, 0.14), (l, 0.04), (l, 0.04), h - 0.22, Mat::Sheet, k);
        }
    } else {
        at.shape(b, (0.0, 0.0, 0.06), (l, w), (l, w), h - 0.06, Mat::Sheet, k);
        for s in [-0.6, 0.6] {
            at.steel(b, (l + 0.03, s, 0.25), (0.03, 0.03, h - 0.5), GREY);
        }
    }
    // frame
    for a in [-1.0, 1.0] {
        for s in [-1.0, 1.0] {
            at.steel(b, ((l - 0.07) * a, (w - 0.05) * s, 0.0), (0.09, 0.07, h + 0.02), c.map(|v| v * 0.8));
        }
    }
}

/// A round of concrete walls beside a road, 3.9 m each.
pub fn barriers(b: &mut Build, line: &[Vec2], ground: &dyn Fn(f32, f32) -> f32) {
    let t = Track::new(line.to_vec());
    for k in 0..(t.len() / 4.1) as usize {
        let (p, q) = (t.raw(k as f32 * 4.1), t.raw(k as f32 * 4.1 + 3.9));
        let m = (p + q) * 0.5;
        let at = At { c: Vec3::new(m.x, ground(p.x, p.y).min(ground(q.x, q.y)) - 0.15, m.y), d: (q - p).normalize_or(Vec2::X) };
        let c = vec2(pack([0.60, 0.58, 0.54]), 0.0);
        at.shape(b, (0.0, 0.0, 0.0), (1.95, 0.32), (1.95, 0.28), 0.40, Mat::Paint, c);
        at.shape(b, (0.0, 0.0, 0.40), (1.95, 0.24), (1.95, 0.11), 0.65, Mat::Paint, c);
    }
}

/// Big worn tyres in a stack.
pub fn tyres(b: &mut Build, c: Vec3, n: usize) {
    for k in 0..n {
        let turn = hash3(k as i32, c.x as i32, c.z as i32) * 0.3;
        let p = c + Vec3::new(turn, k as f32 * 0.82 - 0.05, turn * 0.5);
        b.round(p, &[(0.0, 1.05), (0.2, 1.38), (0.62, 1.38), (0.82, 1.05)], 12, Mat::Paint, vec2(pack([0.085, 0.085, 0.09]), 0.0));
        if k + 1 == n {
            b.round(p + Vec3::Y * 0.8, &[(0.0, 0.62), (0.04, 0.62)], 10, Mat::Paint, vec2(pack([0.02, 0.02, 0.02]), 0.0));
        }
    }
}

/// Lights on a mast.
pub fn mast(b: &mut Build, c: Vec3, h: f32, to: Vec2) {
    b.round(c - Vec3::Y * 0.5, &[(0.0, 0.17), (h + 0.5, 0.09)], 8, Mat::Steel, vec2(pack(GREY), 0.0));
    let at = At { c: c + Vec3::Y * h, d: to };
    at.steel(b, (0.0, 0.0, 0.0), (0.06, 1.3, 0.10), GREY);
    for s in [-1.0, -0.35, 0.35, 1.0] {
        at.steel(b, (0.15, s, 0.1), (0.14, 0.24, 0.38), DARK);
        let p = |s: f32, y: f32| at.p(0.30, s, y);
        b.flat([p(s - 0.2, 0.14), p(s + 0.2, 0.14), p(s + 0.2, 0.44), p(s - 0.2, 0.44)], Mat::Paint, vec2(pack([0.9, 0.88, 0.8]), 2.0));
    }
}

/// Rails on sleepers in their bed, along a line.
pub fn track(b: &mut Build, line: &[Vec2], y: &dyn Fn(f32, f32) -> f32) {
    b.ribbon(line, 3.6, 8.0, |x, z| y(x, z) + 0.07, Mat::Paint, |_, _| vec2(pack([0.37, 0.35, 0.33]), 0.0));
    let t = Track::new(line.to_vec());
    let on = |p: Vec2, h: f32| Vec3::new(p.x, y(p.x, p.y) + h, p.y);
    for k in 0..(t.len() / 0.75) as usize {
        let (p, d) = (t.raw(k as f32 * 0.75), (t.raw(k as f32 * 0.75 + 0.5) - t.raw(k as f32 * 0.75)).normalize_or(Vec2::X));
        let (u, w) = (d * 0.13, vec2(-d.y, d.x) * 1.25);
        b.decal([on(p - u - w, 0.13), on(p - u + w, 0.13), on(p + u + w, 0.13), on(p + u - w, 0.13)], [vec2(pack([0.25, 0.20, 0.16]), 0.0); 4], Mat::Paint);
    }
    let n = (t.len() / 12.0).ceil().max(1.0) as usize;
    for k in 0..n {
        let (p, q) = (t.raw(t.len() * k as f32 / n as f32), t.raw(t.len() * (k + 1) as f32 / n as f32));
        let side = vec2(-(q - p).y, (q - p).x).normalize_or_zero();
        for s in [-0.75, 0.75] {
            let (p, q) = (on(p + side * s, 0.12), on(q + side * s, 0.12));
            b.block((p + q) * 0.5, (q - p) * 0.5, flat(side) * 0.04, 0.15, Mat::Steel, Some(vec2(pack([0.40, 0.30, 0.24]), 0.0)));
        }
    }
}

/// A hopper wagon on rails whose top is at `at`.
pub fn wagon(b: &mut Build, at: At, c: [f32; 3], load: bool) {
    let k = vec2(pack(c), 0.0);
    for a in [-3.6, 3.6] {
        at.steel(b, (a, 0.0, 0.45), (1.3, 0.8, 0.35), DARK);
        for (o, s) in [(-0.9, -0.75), (-0.9, 0.75), (0.9, -0.75), (0.9, 0.75)] {
            wheel(b, at.p(a + o, s, 0.46), at.d, 0.46, 0.07);
        }
    }
    at.steel(b, (0.0, 0.0, 0.85), (5.6, 1.1, 0.22), DARK);
    at.shape(b, (0.0, 0.0, 1.07), (3.6, 1.1), (5.1, 1.42), 1.3, Mat::Steel, k);
    at.shape(b, (0.0, 0.0, 2.37), (5.1, 1.42), (5.1, 1.42), 1.0, Mat::Steel, k);
    for a in [-4.0, -2.0, 0.0, 2.0, 4.0] {
        at.steel(b, (a, 0.0, 2.3), (0.06, 1.48, 1.08), c.map(|v| v * 0.75));
    }
    if load {
        at.shape(b, (0.0, 0.0, 3.37), (4.9, 1.3), (3.6, 0.3), 0.7, Mat::Granite, vec2(0.95, 0.0));
    }
}

/// Four legs under something high, braced crosswise.
pub fn trestle(b: &mut Build, c: Vec3, half: Vec2, h: f32, spread: f32, col: [f32; 3]) {
    let leg = |x: f32, z: f32, y: f32| c + Vec3::new(x * (half.x + spread * (1.0 - y / h)), y, z * (half.y + spread * (1.0 - y / h)));
    let n = (h / 5.5).round().max(1.0) as usize;
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        beam(b, leg(x, z, -0.6), leg(x, z, h), 0.14, col);
    }
    for k in 0..n {
        let (y0, y1) = (h * k as f32 / n as f32, h * (k + 1) as f32 / n as f32);
        // only the two narrow sides: one can fly through under the belt
        for x in [-1.0, 1.0] {
            beam(b, leg(x, -1.0, y0.max(0.2)), leg(x, 1.0, y1), 0.07, col);
            beam(b, leg(x, -1.0, y1), leg(x, 1.0, y1), 0.07, col);
        }
        for z in [-1.0, 1.0] {
            beam(b, leg(-1.0, z, y1), leg(1.0, z, y1), 0.07, col);
        }
    }
}

/// A roofed conveyor from `a` to `e`, middle of its floor, along x: wide
/// enough to fly in beside and over the belt, open at both ends.
pub fn gallery(b: &mut Build, a: Vec3, e: Vec3, wide: f32, h: f32, colour: u8, seed: i32) {
    let len = a.distance(e);
    let up = |s: f32| a.lerp(e, s / len);
    let l = lines(0.0, len, 3.0);
    let side = if e.x > a.x { 1.0 } else { -1.0 };
    let inner = |_: Vec3, first: bool| if first { 1.0 } else { 0.62 };
    let sheet = SHEET + colour;
    // walls with a row of windows, some without panes
    let t = [-0.15, 1.3, 2.6, h];
    for z in [-1.0f32, 1.0] {
        let cell = |i: usize, j: usize| {
            let r = hash3(i as i32, seed, z as i32);
            match j {
                1 if i % 2 == 1 => if r < 0.55 { HOLE } else { PANES },
                _ => sheet,
            }
        };
        // each wall runs so that its first side looks out
        if z * side > 0.0 {
            plate(b, &|s, t, d| up(s) + Vec3::new(0.0, t, z * (wide * 0.5 - d)), &l, &t, 0.12, &cell, &inner);
        } else {
            plate(b, &|s, t, d| up(len - s) + Vec3::new(0.0, t, z * (wide * 0.5 - d)), &l, &t, 0.12, &cell, &inner);
        }
    }
    let w = [-wide * 0.5 - 0.1, 0.0, wide * 0.5 + 0.1];
    let roof = |s: f32, t: f32, d: f32| up(s) + Vec3::new(0.0, h + 0.12 - d - t.abs() * 0.10, -t * side);
    plate(b, &roof, &l, &w, 0.12, &|_, _| sheet, &inner);
    let w = [-wide * 0.5, wide * 0.5];
    plate(b, &|s, t, d| up(s) + Vec3::new(0.0, -d, -t * side), &l, &w, 0.22, &|_, _| SHEET, &|_, first| if first { 0.62 } else { 0.7 });
    belt(b, a + Vec3::Y * 0.02, e + Vec3::Y * 0.02, 0.8);
    // frames outside
    for s in lines(0.0, len, 9.0) {
        for z in [-1.0, 1.0] {
            let p = up(s) + Vec3::Z * z * (wide * 0.5 + 0.07);
            beam(b, p - Vec3::Y * 0.4, p + Vec3::Y * (h + 0.1), 0.08, GREY);
        }
        let p = up(s) - Vec3::Y * 0.42;
        beam(b, p - Vec3::Z * wide * 0.52, p + Vec3::Z * wide * 0.52, 0.12, GREY);
    }
}

/// A belt on its rollers, `r` half as wide.
pub fn belt(b: &mut Build, a: Vec3, e: Vec3, r: f32) {
    let d = e - a;
    let side = flat(vec2(-d.z, d.x)).normalize_or(Vec3::Z);
    let n = (d.length() / 6.0).ceil().max(1.0) as usize;
    for k in 0..n {
        let (p, q) = (a + d * (k as f32 / n as f32), a + d * ((k + 1) as f32 / n as f32));
        b.block((p + q) * 0.5 + Vec3::Y * 0.45, (q - p) * 0.5, side * r, 0.10, Mat::Paint, paint([0.12, 0.12, 0.12]));
        b.block((p + q) * 0.5 + Vec3::Y * 0.50, (q - p) * 0.5, side * r * 0.5, 0.18, Mat::Granite, Some(vec2(0.8, 0.0)));
        for s in [-1.0, 1.0] {
            b.block(p + side * s * r * 0.95, d.normalize() * 0.05, side * 0.05, 0.5, Mat::Steel, Some(vec2(pack(GREY), 0.0)));
        }
    }
}

/// An open belt on a lattice boom that heaps up a pile.
pub fn stacker(b: &mut Build, a: Vec3, e: Vec3) {
    let d = (e - a).normalize();
    let side = flat(vec2(-d.z, d.x)).normalize() * 1.1;
    let n = (a.distance(e) / 3.2).ceil() as usize;
    let at = |k: usize| a.lerp(e, k as f32 / n as f32);
    for s in [-1.0, 1.0] {
        let o = side * s;
        beam(b, a + o, e + o, 0.10, YELLOW);
        beam(b, a + o - Vec3::Y * 1.3, e + o - Vec3::Y * 1.3, 0.09, YELLOW);
        for k in 0..n {
            let (p, q) = (at(k) + o, at(k + 1) + o);
            let low = Vec3::Y * 1.3;
            if k % 2 == 0 { beam(b, p, q - low, 0.05, YELLOW) } else { beam(b, p - low, q, 0.05, YELLOW) }
        }
    }
    belt(b, a - Vec3::Y * 0.2, e - Vec3::Y * 0.2, 0.7);
    beam(b, e - side * 1.1, e + side * 1.1, 0.35, GREY);
}

/// Portal crane over a yard, its beam along z between `z.0` and `z.1`.
pub fn gantry(b: &mut Build, x: f32, z: (f32, f32), y: f32, h: f32) {
    let c = YELLOW;
    for e in [z.0, z.1] {
        for s in [-1.0, 1.0] {
            beam(b, Vec3::new(x + 3.6 * s, y + 0.9, e), Vec3::new(x + 0.9 * s, y + h, e), 0.28, c);
            wheel(b, Vec3::new(x + 3.4 * s, y + 0.45, e), Vec2::X, 0.42, 0.12);
        }
        beam(b, Vec3::new(x - 4.2, y + 0.95, e), Vec3::new(x + 4.2, y + 0.95, e), 0.26, c);
        beam(b, Vec3::new(x - 2.4, y + h * 0.5, e), Vec3::new(x + 2.4, y + h * 0.5, e), 0.14, c);
    }
    for s in [-0.9, 0.9] {
        b.block(Vec3::new(x + s, y + h, (z.0 + z.1) * 0.5), Vec3::X * 0.28, Vec3::Z * ((z.1 - z.0) * 0.5 + 3.0), 1.3, Mat::Steel, Some(vec2(pack(c), 0.0)));
    }
    let trolley = z.0 + (z.1 - z.0) * 0.32;
    b.block(Vec3::new(x, y + h + 1.3, trolley), Vec3::X * 1.6, Vec3::Z * 1.2, 1.1, Mat::Steel, Some(vec2(pack(GREY), 0.0)));
    beam(b, Vec3::new(x, y + h * 0.62, trolley), Vec3::new(x, y + h + 1.2, trolley), 0.05, DARK);
    b.block(Vec3::new(x, y + h * 0.62 - 0.5, trolley), Vec3::X * 0.3, Vec3::Z * 0.3, 0.6, Mat::Steel, Some(vec2(pack(YELLOW), 1.0)));
    // the driver's cabin
    b.block(Vec3::new(x + 2.2, y + h - 2.0, z.1 - 4.0), Vec3::X * 0.9, Vec3::Z * 1.1, 2.0, Mat::Paint, Some(vec2(pack([0.14, 0.17, 0.19]), 0.7)));
}

/// A gate cut into a wall of a shed: side (west, east, north, south), from
/// and to along it, height.
pub type Door = (u8, f32, f32, f32);

/// Hall of steel sheets with a low gable along x.
pub struct Shed {
    pub x: (f32, f32),
    pub z: (f32, f32),
    pub base: f32,
    pub eave: f32,
    pub ridge: f32,
    pub colour: u8,
    pub roof: u8,
    pub doors: &'static [Door],
    pub seed: i32,
}

impl Shed {
    pub fn build(&self, b: &mut Build) {
        let (x, z, y) = (self.x, self.z, self.base);
        let (wall, roof) = (SHEET + self.colour, SHEET + self.roof);
        let light = |p: Vec3, first: bool| {
            if first {
                return 1.0;
            }
            // brighter by the doors
            let d = self.doors.iter().map(|q| {
                let m = (q.1 + q.2) * 0.5;
                let g = match q.0 { 0 => vec2(x.0, m), 1 => vec2(x.1, m), 2 => vec2(m, z.0), _ => vec2(m, z.1) };
                g.distance(vec2(p.x, p.z))
            });
            0.46 + 0.32 * (-d.fold(60.0, f32::min) / 11.0).exp()
        };
        let mid = (z.0 + z.1) * 0.5;
        for side in 0..4u8 {
            let r = if side < 2 { z } else { x };
            // lines at the doors, about 4 m between the rest
            let mut s = vec![r.0];
            let mut cuts: Vec<f32> = self.doors.iter().filter(|d| d.0 == side).flat_map(|d| [d.1, d.2]).collect();
            cuts.push(r.1);
            cuts.sort_by(f32::total_cmp);
            for c in cuts {
                let from = s[s.len() - 1];
                s.extend(lines(from, c, 4.0).into_iter().skip(1));
            }
            let mut t = vec![y - 0.9, y + 1.1];
            t.extend(self.doors.iter().filter(|d| d.0 == side).map(|d| y + d.3));
            t.extend([y + self.eave - 2.6, y + self.eave - 0.8, y + self.eave]);
            t.sort_by(f32::total_cmp);
            t.dedup_by(|a, b| (*a - *b).abs() < 0.2);
            let (ns, first) = (s.len() - 1, matches!(side, 0 | 3));
            // sides whose first face has to look the other way run backwards
            let l: Vec<f32> = if first { s.clone() } else { s.iter().rev().map(|v| -v).collect() };
            let at = |i: usize| if first { i } else { ns - 1 - i };
            let cell = |i: usize, j: usize| {
                let (i, h) = (at(i), (t[j] + t[j + 1]) * 0.5);
                let a = (s[i] + s[i + 1]) * 0.5;
                if h > y && self.doors.iter().any(|d| d.0 == side && a > d.1 && a < d.2 && h < y + d.3) {
                    return HOLE;
                }
                let band = h > y + self.eave - 2.6 && h < y + self.eave - 0.8;
                if band && i % 3 != 0 { PANES } else { wall }
            };
            let map = |v: f32, h: f32, d: f32| {
                let v = if first { v } else { -v };
                match side {
                    0 => Vec3::new(x.0 + d, h, v),
                    1 => Vec3::new(x.1 - d, h, v),
                    2 => Vec3::new(v, h, z.0 + d),
                    _ => Vec3::new(v, h, z.1 - d),
                }
            };
            plate(b, &map, &l, &t, 0.2, &cell, &light);
        }
        let (e, top) = (y + self.eave, y + self.ridge);
        // gables
        for (px, s) in [(x.0, -1.0f32), (x.1, 1.0)] {
            let k = vec2(pack(SHEETS[self.colour as usize]), self.eave);
            for (o, turn) in [(0.0, s), (-0.2 * s, -s)] {
                let v = [Vec3::new(px + o, e, z.0), Vec3::new(px + o, e, z.1), Vec3::new(px + o, top, mid)];
                b.tri(if turn < 0.0 { v } else { [v[1], v[0], v[2]] }, [k; 3], Mat::Sheet);
            }
        }
        let l = lines(x.0 - 0.5, x.1 + 0.5, 4.0);
        let slope = (z.1 - z.0) * 0.5;
        for s in [1.0f32, -1.0] {
            let map = |u: f32, t: f32, d: f32| Vec3::new(if s > 0.0 { u } else { x.0 + x.1 - u }, mix(e, top, t / slope) + 0.12 - d, mid + (slope - t) * s);
            let w = [-0.6, slope * 0.3, slope * 0.62, slope];
            // sheets of clear plastic let light in, one or two are missing
            let cell = |i: usize, j: usize| match (i % 3, j) {
                (1, 1) => if hash3(i as i32, self.seed, s as i32) < 0.2 { HOLE } else { PANES },
                _ => roof,
            };
            plate(b, &map, &l, &w, 0.16, &cell, &light);
        }
        // frames: columns, rafters and a tie
        let from = b.v.len();
        for px in lines(x.0 + 0.4, x.1 - 0.4, 8.0) {
            for pz in [z.0 + 0.45, z.1 - 0.45] {
                b.block(Vec3::new(px, y - 0.2, pz), Vec3::X * 0.14, Vec3::Z * 0.2, self.eave + 0.2, Mat::Steel, Some(vec2(pack(GREY), 0.0)));
                beam(b, Vec3::new(px, e - 0.25, pz), Vec3::new(px, top - 0.3, mid), 0.16, GREY);
            }
            beam(b, Vec3::new(px, e - 0.2, z.0 + 0.4), Vec3::new(px, e - 0.2, z.1 - 0.4), 0.09, GREY);
            beam(b, Vec3::new(px, e - 0.2, mid), Vec3::new(px, top - 0.3, mid), 0.07, GREY);
        }
        ruin::dim(b, from, 0.62);
    }
}

/// Lumps of rock in a heap, the big ones at its foot.
pub fn lumps(b: &mut Build, c: Vec3, r: f32, n: usize, size: f32, seed: i32) {
    for k in 0..n as i32 {
        let h = |i: i32| hash3(k, seed, i);
        let (a, d) = (h(0) * std::f32::consts::TAU, h(1).sqrt());
        let s = size * (0.35 + 0.9 * h(2) * (0.4 + 0.6 * d));
        let turn = Vec2::from_angle(h(3) * 7.0);
        let u = Vec3::new(turn.x, (h(4) - 0.5) * 0.7, turn.y) * s;
        let w = Vec3::new(-turn.y, (h(5) - 0.5) * 0.5, turn.x) * s * (0.55 + 0.45 * h(6));
        let at = c + Vec3::new(a.cos() * d * r, (1.0 - d) * r * 0.30 - s * 0.35, a.sin() * d * r);
        b.taper(at, u, w, u * (0.55 + 0.4 * h(7)), w * (0.6 + 0.4 * h(8)), s * (0.9 + 0.6 * h(9)), Mat::Granite, Some(vec2(0.72 + 0.4 * h(10), 0.0)));
    }
}

/// Sawn blocks in a row along `d`, some of them two high.
pub fn blocks(b: &mut Build, c: Vec3, d: Vec2, n: usize, seed: i32) {
    let mut a = 0.0;
    for k in 0..n as i32 {
        let h = |i: i32| hash3(k, seed, i);
        let (l, w, t) = (1.1 + 0.5 * h(0), 0.75 + 0.25 * h(1), 1.2 + 0.5 * h(2));
        let at = At { c, d: Vec2::from_angle(d.to_angle() + (h(3) - 0.5) * 0.08) };
        let k = vec2(0.85 + 0.35 * h(4), 1.0);
        at.shape(b, (a + l, 0.0, -0.1), (l, w), (l, w), t + 0.1, Mat::Granite, k);
        if h(5) < 0.45 {
            at.shape(b, (a + l * 0.95, 0.05, t + 0.08), (l * 0.85, w * 0.95), (l * 0.85, w * 0.95), 1.1 + 0.3 * h(6), Mat::Granite, vec2(0.8 + 0.4 * h(7), 1.0));
        }
        a += 2.0 * l + 0.5;
    }
}

/// A board on two posts, plain colours, nothing written on it.
pub fn board(b: &mut Build, at: At, w: f32, h: f32, c: [f32; 3]) {
    for s in [-0.4, 0.4] {
        at.steel(b, (0.0, w * s, -0.4), (0.05, 0.05, h + 1.9), GREY);
    }
    at.steel(b, (0.08, 0.0, 1.4), (0.03, w * 0.5, h), WHITE);
    at.steel(b, (0.10, 0.0, 1.4 + h * 0.62), (0.03, w * 0.5 - 0.06, h * 0.32), c);
}

/// Table under a light roof beside the start: where times are taken.
pub fn stand(b: &mut Build, at: At) {
    at.steel(b, (0.0, 0.0, 0.0), (2.2, 1.6, 0.35), TIMBER);
    for (a, s) in [(-2.0, -1.4), (2.0, -1.4), (2.0, 1.4), (-2.0, 1.4)] {
        at.steel(b, (a, s, 0.0), (0.06, 0.06, 2.9), GREY);
    }
    at.shape(b, (0.0, 0.0, 2.9), (2.6, 2.0), (2.3, 0.2), 0.7, Mat::Sheet, vec2(pack(SHEETS[1]), 3.0));
    at.steel(b, (0.6, 0.0, 1.05), (0.4, 1.3, 0.06), TIMBER);
    at.steel(b, (0.6, 0.0, 0.35), (0.3, 0.1, 0.7), GREY);
}

/// Stairs outside: from `a` to `e`, with rails.
pub fn stairs(b: &mut Build, a: Vec3, e: Vec3, w: f32) {
    let n = ((e.y - a.y).abs() / 0.3).ceil().max(1.0) as usize;
    let d = vec2(e.x - a.x, e.z - a.z);
    let at = At { c: a, d: d.normalize_or(Vec2::X) };
    let step = d.length() / n as f32;
    for k in 0..n {
        at.steel(b, ((k as f32 + 0.5) * step, 0.0, (e.y - a.y) * (k + 1) as f32 / n as f32 - 0.08), (step * 0.5, w * 0.5, 0.08), GREY);
    }
    for s in [-0.5, 0.5] {
        let o = at.p(0.0, w * s, 0.0) - a;
        beam(b, a + o + Vec3::Y * 0.1, e + o - Vec3::Y * 0.1, 0.09, GREY);
        beam(b, a + o + Vec3::Y * 1.1, e + o + Vec3::Y * 1.0, 0.04, YELLOW);
    }
}

/// A wire between two points, sagging.
pub fn wire(b: &mut Build, p: Vec3, q: Vec3, sag: f32) {
    let at = |t: f32| p.lerp(q, t) - Vec3::Y * (4.0 * sag * t * (1.0 - t));
    let side = flat(vec2(-(q - p).z, (q - p).x)).normalize_or(Vec3::X) * 0.03;
    for i in 0..6 {
        let (e, f) = (at(i as f32 / 6.0), at((i + 1) as f32 / 6.0));
        b.block((e + f) * 0.5, (f - e) * 0.5, side, 0.06, Mat::Paint, paint(DARK));
    }
}

/// A small office: containers with windows, two high if wanted.
pub fn cabins(b: &mut Build, at: At, high: usize) {
    for k in 0..high {
        let y = k as f32 * 2.75;
        at.shape(b, (0.0, 0.0, y), (3.05, 1.25), (3.05, 1.25), 2.7, Mat::Sheet, vec2(pack(SHEETS[5]), y + 1.0));
        for a in [-1.6, 1.4] {
            at.shape(b, (a, 0.0, y + 1.0), (0.75, 1.28), (0.75, 1.28), 1.05, Mat::Paint, vec2(pack([0.10, 0.13, 0.15]), 0.8));
        }
        boxed(b, at.p(0.0, 1.27, y + 0.1), at.d * 0.45, 0.02, 2.05, [0.30, 0.36, 0.42]);
    }
}

/// How the materials from `Mat::Concrete` on look.
pub const WORKS_FS: &str = r#"
        if (mat < 10.5) {
            // concrete cast between boards, streaked by rain, mossy where flat
            float pour = nz(vec2(floor(uv.x / 1.9) * 0.173, floor(uv.y * 0.5) * 0.311)).x;
            c = mix(vec3(0.45, 0.43, 0.39), vec3(0.66, 0.63, 0.56), big.w * 0.35 + fine.w * 0.3 + pour * 0.35);
            float board = abs(fract(uv.y * 3.6) - 0.5);
            c *= 1.0 - 0.10 * smoothstep(0.42, 0.5, board) * close;
            if (A.y < 0.5) {
                float run = nz(vec2(uv.x * 0.13, uv.y * 0.007)).w * 0.65 + nz(vec2(uv.x * 0.41, uv.y * 0.013)).z * 0.35;
                c = mix(c, vec3(0.20, 0.19, 0.17), smoothstep(0.50, 0.74, run) * 0.62);
                // rust from the steel inside
                c = mix(c, vec3(0.42, 0.24, 0.13), smoothstep(0.74, 0.86, fine.x * 0.5 + mid.y * 0.5) * 0.7);
            } else if (N.y > 0.0) {
                vec3 moss = mix(vec3(0.25, 0.27, 0.13), vec3(0.34, 0.27, 0.19), fine.y);
                float wet = smoothstep(0.45, 0.70, mid.x * 0.6 + fine.z * 0.4);
                c = mix(c * 0.80, moss, wet * mix(0.18, 0.40, smoothstep(0.55, 0.9, color.r)));
            }
            bump *= 0.38;
        } else if (mat < 11.5) {
            // brick, much of it still under grey plaster
            vec2 b = blocks(uv, vec2(0.25, 0.083), d * 2.0);
            vec3 brick = mix(vec3(0.40, 0.23, 0.16), vec3(0.66, 0.44, 0.31), b.x * 0.6 + fine.w * 0.4);
            brick = mix(brick, vec3(0.55, 0.51, 0.45), b.y * 0.8);
            vec3 coat = mix(vec3(0.50, 0.47, 0.41), vec3(0.70, 0.66, 0.57), mid.w * 0.6 + fine.y * 0.4);
            c = mix(brick, coat, smoothstep(0.40, 0.47, nz(uv * 0.037 + 0.2).x * 0.7 + nz(uv * 0.17).y * 0.3));
            c = mix(c, vec3(0.20, 0.18, 0.16), smoothstep(0.54, 0.80, nz(vec2(uv.x * 0.11, uv.y * 0.010)).z) * 0.55);
            bump *= 0.4;
        } else if (mat < 12.5) {
            // small panes in steel bars: dusty, some mended with board
            vec2 g = uv / vec2(0.60, 0.72);
            vec2 e = abs(fract(g) - 0.5);
            float w = 0.05 + d * 0.0012;
            float bar = smoothstep(0.5 - w, 0.5 - w * 0.5, max(e.x, e.y)) * clamp(1.2 - d * 0.004, 0.25, 1.0);
            vec4 one = nz(floor(g) * vec2(0.173, 0.291));
            c = mix(vec3(0.10, 0.13, 0.13), vec3(0.42, 0.46, 0.43), smoothstep(0.35, 0.75, one.x * 0.6 + fine.w * 0.5));
            c = mix(c, vec3(0.44, 0.34, 0.23), step(0.72, one.y));
            c = mix(c, vec3(0.22, 0.15, 0.11), bar);
            gloss = 0.7 * step(one.y, 0.72) * (1.0 - bar);
            bump *= 0.12;
            // light in some of the rooms at night
            glow = Cfg.y * 0.75 * step(0.56, nz(vec2(floor((wpos.x + wpos.z) / 6.0) * 0.173, floor(wpos.y / 3.5) * 0.291)).y) * (1.0 - smoothstep(0.40, 0.46, max(abs(fract(uv.x / 0.60) - 0.5), abs(fract(uv.y / 0.72) - 0.5))));
        } else if (mat < 13.5) {
            // corrugated sheets: waves, seams, rust that runs down from them
            float a = dot(wpos.xz, normalize(vec2(-N.z, N.x) + 1e-4));
            c = unpack(uv.x);
            float near = clamp(1.5 - d / 55.0, 0.0, 1.0);
            float wave = cos(a * 25.13);
            float sheet = floor(a / 1.0);
            vec4 one = nz(vec2(sheet * 0.173, floor(uv.y / 5.0) * 0.291));
            c *= 0.86 + 0.22 * one.x + 0.16 * (fine.z - 0.5);
            c *= 1.0 + 0.16 * wave * near;
            c *= 1.0 - 0.22 * smoothstep(0.47, 0.49, abs(fract(a) - 0.5)) * clamp(1.4 - d / 90.0, 0.0, 1.0);
            float run = nz(vec2(a * 0.19, uv.y * 0.011 + one.y)).z * 0.6 + mid.w * 0.5;
            float rust = smoothstep(0.55, 0.80, run + 0.10 * one.z);
            c = mix(c, mix(vec3(0.30, 0.15, 0.08), vec3(0.46, 0.27, 0.14), fine.x) * (1.0 + 0.10 * wave * near), rust * 0.72);
            c *= 1.0 - 0.30 * exp(-max(uv.y, 0.0) * 1.2) * step(A.y, 0.5);
            bump *= 0.16;
            bump += vec3(-N.z, 0.0, N.x) * (sin(a * 25.13) * 0.30 * near);
            gloss = 0.10;
        } else if (mat < 14.5) {
            // painted steel, chipped and rusty at places
            c = unpack(uv.x) * (0.88 + 0.22 * fine.z);
            if (uv.y > 0.5) c = mix(c, vec3(0.05), step(0.5, fract((wpos.x + wpos.y + wpos.z) * 0.9)));
            c = mix(c, mix(vec3(0.26, 0.14, 0.08), vec3(0.42, 0.25, 0.14), fine.y), smoothstep(0.60, 0.74, fine.x * 0.6 + mid.z * 0.42) * 0.65);
            c *= 1.0 - 0.25 * smoothstep(0.5, 0.8, mid.w);
            bump *= 0.12;
            gloss = 0.14;
        } else {
            // granite: grey and rose, speckled; sawn faces are smooth
            c = mix(vec3(0.44, 0.42, 0.40), vec3(0.62, 0.57, 0.52), fine.x * 0.6 + mid.y * 0.4) * uv.x;
            c *= 0.80 + 0.42 * mix(0.5, grit.x, 0.4 + 0.6 * close);
            c = mix(c, c * vec3(0.86, 0.74, 0.60), smoothstep(0.55, 0.75, mid.x) * 0.5);
            // half pipes of the drill along an edge
            if (uv.y > 0.5) { bump *= 0.35; } else { c *= 0.90 + 0.14 * fine.w; }
        }
"#;
