//! The corner shop north-west of the school, its pumps, and what stands next
//! to it. Outlines from OpenStreetMap, heights and places from the laser scan
//! of 2023; fronts, colours and lettering are a guess, see docs/PLACES.md.
use super::*;

// ---- THE SIGN: name and colours of the shop, all in this one place ----
// An invented shop: the real one's name, logo and stripes are trademarks and
// stay out as long as nobody has permission. Capitals, digits, space, dash.
const NAME: &str = "CORNER MART";
const HOURS: &str = "OPEN 24 HOURS";
/// the board behind the letters, the letters, and the stripes from the top down
const BOARD: [f32; 3] = [0.07, 0.27, 0.32];
const LETTERS: [f32; 3] = [0.93, 0.91, 0.82];
const STRIPES: [[f32; 3]; 2] = [[0.86, 0.79, 0.60], [0.45, 0.68, 0.70]];
// ---- end of the sign ----

/// the shop: west, east, north, south
const SHOP: [f32; 4] = [-253.0, -234.9, -442.1, -427.0];
/// height of the walks around it, of its roof and of the wall around that
const FLOOR: f32 = 15.36;
const ROOF: f32 = 19.4;
const TOP: f32 = 21.0;
/// the roof over the pumps, and its underside and top
const CANOPY: [f32; 4] = [-264.6, -248.5, -411.9, -399.5];
const DECK: (f32, f32) = (19.15, 20.07);

const PLASTER: [f32; 3] = [0.83, 0.79, 0.70];
const CONCRETE: [f32; 3] = [0.62, 0.61, 0.57];
const ASPHALT: [f32; 3] = [0.25, 0.25, 0.26];
const ALU: [f32; 3] = [0.58, 0.60, 0.61];
const DARK: [f32; 3] = [0.10, 0.10, 0.11];
const PANE: [f32; 3] = [0.07, 0.10, 0.11];
const GREY: [f32; 3] = [0.70, 0.71, 0.70];

/// The paved lot, level but for a hand's breadth. (`lot_light` in the shader of
/// ../../places.rs lights it at night: it knows the places of canopy, windows and lamps.)
const LOT: [Vec2; 12] =
    [v(-271.8, -444.2), v(-224.0, -444.2), v(-224.2, -437.0), v(-228.6, -431.0), v(-231.8, -424.0), v(-233.4, -415.0), v(-233.8, -391.0), v(-237.6, -385.2), v(-241.0, -383.6), v(-247.9, -387.2), v(-271.2, -399.9), v(-271.8, -402.0)];

/// Height of the lot.
fn lot(x: f32, z: f32) -> f32 {
    // the bays rise to the walk before the shop
    let bays = if x > -257.7 && x < -235.7 { ((-419.8 - z) / 5.9).clamp(0.0, 1.0) } else { 0.0 };
    15.26 + 0.0069 * (z + 420.0) + 0.11 * bays
}

/// Is this spot of the old data now part of the lot? Houses, trees and drives
/// from the survey make way there.
pub fn on_lot(p: Vec2) -> bool {
    let mut odd = false;
    for k in 0..LOT.len() {
        let (a, b) = (LOT[k], LOT[(k + 1) % LOT.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) {
            odd = !odd;
        }
    }
    odd
}

/// What the survey took for trees: the billboard and the shop's east wall.
pub fn no_tree(p: Vec2) -> bool {
    [v(-271.5, -442.5), v(-266.5, -442.5), v(-235.5, -431.0), v(-235.5, -437.0)].iter().any(|q| q.distance(p) < 1.2)
}

/// The chapel next door is built here, not from its outline alone.
pub fn chapel(p: Vec2) -> bool {
    p.distance(v(-250.1, -449.6)) < 0.3
}

#[inline(never)]
fn tone(c: [f32; 3]) -> Vec2 {
    vec2(pack(c), 0.0)
}
/// glass, and what shines at night
#[inline(never)]
fn glass(c: [f32; 3]) -> Vec2 {
    vec2(pack(c), 0.85)
}
#[inline(never)]
fn shine(c: [f32; 3]) -> Vec2 {
    vec2(pack(c), 2.0)
}

/// A box between two corners. (Here and below: one copy of the code each, for
/// the size of the download.)
#[inline(never)]
fn bx(b: &mut Build, x: (f32, f32), y: (f32, f32), z: (f32, f32), uv: Vec2) {
    b.block(Vec3::new((x.0 + x.1) * 0.5, y.0, (z.0 + z.1) * 0.5), Vec3::X * (x.1 - x.0) * 0.5, Vec3::Z * (z.1 - z.0) * 0.5, y.1 - y.0, Mat::Paint, Some(uv));
}

/// A wall as seen by someone before it: `u` to the right, `n` towards them.
struct Face {
    o: Vec3,
    u: Vec3,
    n: Vec3,
}

impl Face {
    /// from, to along the wall; from, to up; from, to out of it
    #[inline(never)]
    fn slab(&self, b: &mut Build, x: (f32, f32), y: (f32, f32), d: (f32, f32), uv: Vec2) {
        let c = self.o + self.u * (x.0 + x.1) * 0.5 + self.n * (d.0 + d.1) * 0.5 + Vec3::Y * y.0;
        b.block(c, self.u * (x.1 - x.0) * 0.5, self.n * (d.1 - d.0) * 0.5, y.1 - y.0, Mat::Paint, Some(uv));
    }

    /// Letters of height `h` around `x`, no wider than `most`, `d` before the wall.
    #[inline(never)]
    fn text(&self, b: &mut Build, s: &str, (x, y): (f32, f32), h: f32, most: f32, d: f32, uv: Vec2) {
        // six units high, four wide, two between
        let wide = |c: char| if c == ' ' || c == 'I' { 3.6 } else { 5.9 };
        let all = s.chars().map(wide).sum::<f32>() - 1.9;
        let k = (h / 6.9).min(most / (all + 0.9));
        let mut at = x - all * k * 0.5;
        let y = y + (h - 6.9 * k) * 0.5 + 0.45 * k;
        for c in s.chars() {
            let from = if c == 'I' { 1.0 } else { 0.0 };
            for line in strokes(c).split(' ').filter(|l| l.len() > 3) {
                let p: Vec<Vec2> = line.as_bytes().chunks_exact(2).map(|q| vec2((q[0] - b'0') as f32 - from, (q[1] - b'0') as f32)).collect();
                for w in p.windows(2) {
                    let e = (w[1] - w[0]).normalize() * 0.45;
                    let q = [w[0] - e - e.perp(), w[1] + e - e.perp(), w[1] + e + e.perp(), w[0] - e + e.perp()];
                    b.flat(q.map(|q| self.o + self.u * (at + q.x * k) + Vec3::Y * (y + q.y * k) + self.n * d), Mat::Paint, uv);
                }
            }
            at += wide(c) * k;
        }
    }
}

/// The strokes of a letter: pairs of digits are corners, 0 to 4 across and 0
/// to 6 up; a blank lifts the pen.
fn strokes(c: char) -> &'static str {
    match c {
        'A' => "0004264440 0242",
        'B' => "00063645443303 3342413000",
        'C' => "4536160501103041",
        'D' => "00062644422000",
        'E' => "40000646 0333",
        'F' => "000646 0333",
        'G' => "45361605011030414323",
        'H' => "0006 4046 0343",
        'I' => "2026",
        'J' => "4641301001",
        'K' => "0006 460340",
        'L' => "060040",
        'M' => "0006234640",
        'N' => "00064046",
        'O' | '0' => "100105163645413010",
        'P' => "00063645443303",
        'Q' => "100105163645413010 2240",
        'R' => "00063645443303 2340",
        'S' => "453616050413334241301001",
        'T' => "0646 2620",
        'U' => "060110304146",
        'V' => "062046",
        'W' => "0610233046",
        'X' => "0046 0640",
        'Y' => "062346 2320",
        'Z' => "06460040",
        '1' => "152620",
        '2' => "05163645440040",
        '3' => "051636454433 23334241301001",
        '4' => "30360242",
        '5' => "4606033342413010",
        '6' => "4536160501103041423303",
        '7' => "064610",
        '8' => "100105163645413010 0343",
        '9' => "4313040516364541301001",
        '-' => "1333",
        _ => "",
    }
}

/// A drive or a yard as a flat strip.
#[inline(never)]
fn paved(b: &mut Build, line: &[Vec2], width: f32, step: f32, y: &dyn Fn(f32, f32) -> f32, col: [f32; 3]) {
    b.ribbon(line, width, step, y, Mat::Paint, |_, _| tone(col));
}

/// A strip of paving with a kerb on both sides, that follows the ground.
#[inline(never)]
fn kerbed(b: &mut Build, line: &[Vec2], half: f32, up: f32, ground: &dyn Fn(f32, f32) -> f32, col: [f32; 3]) {
    let p = resample(line, 3.0);
    let n = p.len();
    // the two edges, mitred where it bends, level across
    let rows: Vec<[Vec3; 2]> = (0..n)
        .map(|k| {
            let d = |a: usize, c: usize| (p[c] - p[a]).normalize_or(Vec2::X);
            let (i, o) = (d(k.max(1) - 1, k.max(1)), d(k.min(n - 2), k.min(n - 2) + 1));
            let m = (i + o).normalize_or(o).perp();
            let s = m * (half / m.dot(o.perp()).max(0.5));
            let y = [p[k] - s, p[k], p[k] + s].map(|q| ground(q.x, q.y)).into_iter().fold(f32::MIN, f32::max) + up;
            [p[k] - s, p[k] + s].map(|q| Vec3::new(q.x, y, q.y))
        })
        .collect();
    let down = |q: Vec3| q - Vec3::Y * 0.6;
    let uv = tone(col);
    for w in rows.windows(2) {
        let [[l, r], [m, s]] = [w[0], w[1]];
        b.flat([r, s, m, l], Mat::Paint, uv);
        b.flat([down(l), l, m, down(m)], Mat::Paint, uv);
        b.flat([down(s), s, r, down(r)], Mat::Paint, uv);
    }
    let ([l, r], [m, s]) = (rows[0], rows[n - 1]);
    b.flat([down(r), r, l, down(l)], Mat::Paint, uv);
    b.flat([down(m), m, s, down(s)], Mat::Paint, uv);
}

#[inline(never)]
fn hedge(b: &mut Build, line: &[Vec2], half: f32, top: &dyn Fn(Vec2) -> (f32, f32)) {
    for w in line.windows(2) {
        let n = (w[0].distance(w[1]) / 1.9).ceil() as usize;
        for k in 0..n {
            let r = |s: i32| hash3(k as i32, s, w[0].y as i32);
            let p = w[0].lerp(w[1], (k as f32 + 0.5) / n as f32);
            let d = (w[1] - w[0]) * (0.53 / n as f32);
            let side = d.perp().normalize() * (half * (0.92 + 0.16 * r(4)));
            let (lo, hi) = top(p);
            let c = [0.15 + 0.05 * r(5), 0.24 + 0.05 * r(6), 0.09];
            b.taper(Vec3::new(p.x, lo, p.y), flat(d), flat(side), flat(d) * 0.98, flat(side) * 0.86, hi - lo - 0.25 * r(7), Mat::Roof, Some(tone(c)));
        }
    }
}

#[inline(never)]
fn shrub(b: &mut Build, p: Vec2, y: f32, r: f32) {
    let h = |s: i32| hash3((p.x * 7.0) as i32, s, (p.y * 7.0) as i32);
    let c = [0.16 + 0.10 * h(1), 0.25 + 0.07 * h(2), 0.10 + 0.03 * h(3)];
    for k in 0..3 {
        let (a, t) = (k as f32 * 2.1 + 6.0 * h(4), r * (0.62 + 0.25 * h(5 + k)));
        let shade = 0.82 + 0.16 * k as f32;
        b.round(Vec3::new(p.x + a.cos() * r * 0.42, y - 0.1, p.y + a.sin() * r * 0.42), &[(0.0, t * 0.7), (t * 0.7, t), (t * 1.4, t * 0.66), (t * 1.7, t * 0.1)], 6, Mat::Paint, tone(c.map(|v| v * shade)));
    }
}

/// A bed with a kerb around it, bark and shrubs in it.
#[inline(never)]
fn bed(b: &mut Build, p: &[Vec2], y: f32, shrubs: &[Vec2]) {
    let p = ring(p.to_vec());
    prism(b, &p, (y - 0.6, y + 0.16), (Mat::Paint, CONCRETE, 0.0, 0.0), CONCRETE);
    prism(b, &inset(&p, 0.16), (y, y + 0.20), (Mat::Paint, CONCRETE, 0.0, 0.0), [0.34, 0.25, 0.18]);
    for (k, q) in shrubs.iter().enumerate() {
        shrub(b, *q, y + 0.2, 0.38 + 0.22 * hash3(k as i32, 3, 61));
    }
}

/// A shop window: frames, and behind the glass shelves and a lit back wall.
/// `x` from, to; `doors` where the way in is.
fn windows(b: &mut Build, f: &Face, x: (f32, f32), doors: Option<(f32, f32)>, seed: i32) {
    let n = ((x.1 - x.0) / 1.45).round();
    let w = (x.1 - x.0) / n;
    let cut = |b: &mut Build, x: (f32, f32), y: (f32, f32), uv: Vec2| f.slab(b, x, y, (0.0, 0.05), uv);
    let mut fine = Build::default();
    for k in 0..n as i32 {
        let (l, r) = (x.0 + w * k as f32, x.0 + w * (k + 1) as f32);
        let h = |s: i32| hash3(seed + k, s, 41);
        let inside = |x: f32| doors.is_some_and(|d| x > d.0 && x < d.1);
        if inside((l + r) * 0.5) {
            // two bays make the entrance
            if !inside((l - w + r - w) * 0.5) {
                entrance(b, f, (l, r + w));
            }
            continue;
        }
        let warm = [0.33 + 0.05 * h(1), 0.36 + 0.03 * h(2), 0.34];
        // from the floor up: foot, lit room, ceiling, its lights, glass
        let sill = 0.34;
        cut(b, (l, r), (0.0, sill), tone([0.42, 0.42, 0.40]));
        cut(b, (l, r), (sill, 2.20), shine(warm));
        cut(b, (l, r), (2.20, 2.38), glass(PANE));
        cut(b, (l, r), (2.38, 2.46), shine([0.52, 0.55, 0.53]));
        cut(b, (l, r), (2.46, 3.24), glass([0.09, 0.13, 0.14]));
        f.slab(b, (l - 0.035, l + 0.035), (0.0, 3.24), (0.0, 0.13), tone(ALU));
        f.slab(b, (l, r), (2.52, 2.60), (0.0, 0.12), tone(ALU));
        // goods on four shelves, dark before the lit room at night
        let mut front = |x: (f32, f32), y: (f32, f32), uv: Vec2| {
            let p = |x: f32, y: f32| f.o + f.u * x + Vec3::Y * y + f.n * 0.07;
            fine.flat([p(x.0, y.0), p(x.1, y.0), p(x.1, y.1), p(x.0, y.1)], Mat::Paint, uv);
        };
        for (row, y) in [0.40, 0.80, 1.20, 1.60].into_iter().enumerate() {
            front((l + 0.05, r - 0.05), (y - 0.04, y), tone([0.40, 0.41, 0.41]));
            let mut a = l + 0.07;
            for i in 0..12 {
                let q = |s: i32| hash3(seed + k * 31 + i, s + 9 * row as i32, 43);
                let c = [[0.46, 0.36, 0.20], [0.22, 0.34, 0.22], [0.48, 0.48, 0.45], [0.18, 0.27, 0.40], [0.46, 0.22, 0.19], [0.38, 0.31, 0.40]][(q(1) * 5.99) as usize];
                // packets, some side by side, now and then a gap
                let wide = 0.08 + 0.16 * q(3);
                if a + wide > r - 0.06 {
                    break;
                }
                if q(4) > 0.10 {
                    front((a, a + wide - 0.012), (y, y + 0.15 + 0.16 * q(2)), tone(c));
                }
                a += wide;
            }
        }
    }
    f.slab(b, (x.1 - 0.035, x.1 + 0.035), (0.0, 3.24), (0.0, 0.13), tone(ALU));
    keep_fine(b, fine);
}

/// The way in: a frame in the colour of the sign, two leaves of glass with
/// handles, panes beside them, a mat before it.
fn entrance(b: &mut Build, f: &Face, (l, r): (f32, f32)) {
    const BRONZE: [f32; 3] = [0.13, 0.12, 0.11];
    let m = (l + r) * 0.5;
    f.slab(b, (l, r), (0.0, 0.05), (0.0, 0.25), tone(ALU));
    // the room behind: floor, lit back wall, a dark band under the lights
    f.slab(b, (l, r), (0.05, 0.62), (0.0, 0.05), glass([0.16, 0.17, 0.16]));
    f.slab(b, (l, r), (0.62, 2.45), (0.0, 0.05), shine([0.36, 0.38, 0.35]));
    f.slab(b, (l, r), (2.45, 3.05), (0.0, 0.05), glass([0.09, 0.13, 0.14]));
    f.text(b, "ENTRANCE", (m, 2.60), 0.32, r - l - 0.5, 0.07, shine(LETTERS));
    for x in [l, r] {
        f.slab(b, (x - 0.13, x + 0.13), (0.0, 3.24), (0.0, 0.40), tone(BOARD));
    }
    f.slab(b, (l, r), (3.05, 3.24), (0.0, 0.40), tone(BOARD));
    f.slab(b, (l, r), (2.33, 2.47), (0.0, 0.16), tone(BRONZE));
    for e in [-1.0f32, 1.0] {
        // from the middle outwards
        let mut part = |x: (f32, f32), y: (f32, f32), d: (f32, f32), uv: Vec2| {
            let (p, q) = (m + e * x.0, m + e * x.1);
            f.slab(b, (p.min(q), p.max(q)), y, d, uv);
        };
        for x in [(0.012, 0.09), (0.93, 1.03)] {
            part(x, (0.05, 2.33), (0.05, 0.13), tone(BRONZE));
        }
        for y in [(0.05, 0.30), (2.22, 2.33)] {
            part((0.09, 0.93), y, (0.05, 0.13), tone(BRONZE));
        }
        // a long upright handle, held above and below
        part((0.15, 0.20), (0.72, 1.62), (0.19, 0.24), tone([0.82, 0.83, 0.84]));
        for y in [0.80, 1.50] {
            part((0.05, 0.20), (y, y + 0.05), (0.13, 0.20), tone([0.82, 0.83, 0.84]));
        }
    }
    f.slab(b, (m - 1.25, m + 1.25), (0.0, 0.015), (0.42, 1.52), tone(ALU));
    f.slab(b, (m - 1.19, m + 1.19), (0.0, 0.03), (0.47, 1.47), tone([0.12, 0.13, 0.14]));
}

/// Small things: solid, but not drawn from far away.
fn keep_fine(b: &mut Build, mut some: Build) {
    let base = b.v.len() as u32;
    b.v.append(&mut some.v);
    b.fine.extend(some.t.iter().map(|t| t.map(|i| i + base)));
    #[cfg(test)]
    b.boxes.append(&mut some.boxes);
}

/// The board with the name on it, stripes under it.
fn board(b: &mut Build, f: &Face, x: (f32, f32), y: (f32, f32), d: f32) {
    f.slab(b, x, y, (d - 0.12, d), tone(BOARD));
    for (k, c) in STRIPES.iter().enumerate() {
        let top = y.0 - 0.20 * k as f32;
        f.slab(b, x, (top - 0.20, top), (d - 0.12, d - 0.02), tone(*c));
    }
}

/// A house with a gable at both ends, its ridge along x.
#[inline(never)]
fn gabled(b: &mut Build, x: (f32, f32), z: (f32, f32), (lo, foot, eave, ridge): (f32, f32, f32, f32), wall: [f32; 3], roof: [f32; 3]) {
    let m = (z.0 + z.1) * 0.5;
    let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    let k = pack(wall);
    let uv = |y: f32| vec2(k, y - foot);
    let c = [(x.0, z.0), (x.0, z.1), (x.1, z.1), (x.1, z.0)];
    for i in 0..4 {
        let (q, r) = (c[i], c[(i + 1) % 4]);
        b.quad([p(q.0, lo, q.1), p(r.0, lo, r.1), p(r.0, eave, r.1), p(q.0, eave, q.1)], [uv(lo), uv(lo), uv(eave), uv(eave)], Mat::House);
    }
    b.tri([p(x.0, eave, z.0), p(x.0, eave, z.1), p(x.0, ridge, m)], [vec2(k, -1.0); 3], Mat::House);
    b.tri([p(x.1, eave, z.1), p(x.1, eave, z.0), p(x.1, ridge, m)], [vec2(k, -1.0); 3], Mat::House);
    let over = 0.45;
    let low = eave - (ridge - eave) * over / (z.1 - m);
    for (e, s) in [(z.0 - over, -1.0f32), (z.1 + over, 1.0)] {
        let (a, c) = (p((x.0 + x.1) * 0.5, low, e), p((x.0 + x.1) * 0.5, ridge, m));
        let u = Vec3::X * ((x.1 - x.0) * 0.5 + 0.35);
        let q = if s > 0.0 { [a - u, a + u, c + u, c - u] } else { [a + u, a - u, c - u, c + u] };
        b.flat(q.map(|q| q + Vec3::Y * 0.14), Mat::Roof, tone(roof));
        b.flat([q[1], q[0], q[3], q[2]], Mat::Roof, tone(roof));
    }
}

/// Everything on the lot and right around it.
pub fn build(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let on = |x: f32, z: f32| Vec3::new(x, lot(x, z), z);
    // ---- the lot: asphalt, concrete where cars stop, walks around the shop ----
    let p = ring(LOT.to_vec());
    let k = pack(ASPHALT);
    for t in triangles(&p) {
        b.tri(t.map(|i| Vec3::new(p[i].x, lot(p[i].x, p[i].y), p[i].y)), [vec2(k, 0.0); 3], Mat::Paint);
    }
    for i in 0..p.len() {
        let (q, r) = (p[i], p[(i + 1) % p.len()]);
        let at = |q: Vec2, y: f32| Vec3::new(q.x, y, q.y);
        b.flat([at(q, 12.6), at(r, 12.6), at(r, lot(r.x, r.y)), at(q, lot(q.x, q.y))], Mat::Paint, tone(CONCRETE));
    }
    let pad = |b: &mut Build, x: (f32, f32), z: (f32, f32), c: [f32; 3]| {
        let q = [v(x.0, z.1), v(x.1, z.1), v(x.1, z.0), v(x.0, z.0)].map(|q| on(q.x, q.y) + Vec3::Y * 0.02);
        b.flat(q, Mat::Paint, tone(c));
    };
    pad(b, (-268.4, -236.4), (-415.0, -398.2), CONCRETE);
    pad(b, (-257.6, -235.8), (-425.7, -419.8), [0.57, 0.56, 0.53]);
    bx(b, (-260.6, SHOP[0]), (14.4, FLOOR), (SHOP[2], -425.7), tone([0.66, 0.65, 0.61]));
    bx(b, (SHOP[0], SHOP[1]), (14.4, FLOOR), (SHOP[3] - 0.2, -425.7), tone([0.66, 0.65, 0.61]));
    bx(b, (SHOP[1] - 0.2, -233.6), (14.4, FLOOR + 0.02), (SHOP[2], -425.7), tone(CONCRETE));

    shop(b);
    pumps(b, &on);

    // ---- bays before the shop, with stops of concrete ----
    let y = |x: f32, z: f32| lot(x, z) + 0.035;
    let mut stand = Vec::new();
    for (k, c) in bays(b, v(-236.9, -425.7), v(-1.0, 0.0), 7, 5.6, &y).into_iter().enumerate() {
        // (`bays` lays them to the left of the way along)
        let q = vec2(c.0.x, -422.9);
        let at = on(q.x, -425.1);
        bx(b, (q.x - 0.9, q.x + 0.9), (at.y - 0.05, at.y + 0.13), (-425.2, -425.02), tone([0.68, 0.67, 0.63]));
        if [0, 1, 4].contains(&k) {
            stand.push((q, v(0.0, if k == 1 { 1.0 } else { -1.0 }), 1322 + k as i32));
        }
        stripe(b, vec2(q.x - 1.35, -425.6), vec2(q.x - 1.35, -420.1), 0.11, &y, LINE);
    }
    // the bay for wheelchairs: hatched beside it
    for k in 0..6 {
        let z = -425.2 + k as f32 * 0.9;
        stripe(b, v(-257.2, z), v(-256.0, z + 0.7), 0.10, &y, [0.25, 0.40, 0.62]);
    }
    stand.push((v(-259.9, -404.6), v(0.0, 1.0), 1311));
    stand.push((v(-250.2, -408.2), v(0.0, -1.0), 1314));
    for (q, d, seed) in stand {
        car(b, q, d, seed, &|x, z| lot(x, z) + 0.02);
    }
    for (a, d, bit) in [(v(-262.0, -433.4), v(1.0, 0.0), 2), (v(-266.8, -437.8), v(-1.0, 0.0), 2), (v(-246.4, -391.6), v(-0.6, 0.8), 2)] {
        street::arrow(b, a, d, bit, &y);
    }

    // ---- drives to both streets, beds and kerbs between them ----
    let drive = |b: &mut Build, a: Vec2, e: Vec2, w: f32| {
        let l = a.distance(e);
        paved(b, &[a, e], w, 1.5, &|x, z| mix(lot(a.x, a.y) + 0.02, ground(e.x, e.y) + 0.17, (vec2(x, z).distance(a) / l).min(1.0)).max(ground(x, z) + 0.17), CONCRETE);
    };
    drive(b, v(-271.4, -435.4), v(-278.2, -435.4), 11.0);
    drive(b, v(-244.4, -385.3), v(-246.0, -382.4), 7.8);
    let edge = |x: f32, z: f32| ground(x, z).max(lot(x, z) - 0.02);
    for line in [&[v(-272.4, -429.6), v(-272.4, -403.2)][..], &[v(-272.0, -400.8), v(-250.2, -389.0)]] {
        kerbed(b, line, 0.45, 0.17, &edge, CONCRETE);
    }
    kerbed(b, &[v(-275.6, -429.4), v(-275.9, -404.0), v(-274.5, -401.0), v(-250.9, -388.3)], 1.3, 0.22, ground, [0.64, 0.62, 0.57]);
    kerbed(b, &[v(-275.2, -470.0), v(-275.3, -441.6)], 1.75, 0.22, ground, [0.64, 0.62, 0.57]);
    kerbed(b, &[v(-240.6, -381.6), v(-235.4, -380.4), v(-232.4, -385.0), v(-232.2, -413.0), v(-229.6, -422.0)], 0.9, 0.24, ground, [0.64, 0.62, 0.57]);
    let y0 = |z: f32| lot(0.0, z);
    bed(b, &[v(-271.6, -428.4), v(-268.6, -428.4), v(-268.6, -421.4), v(-271.6, -421.4)], y0(-425.0), &[v(-269.4, -427.6), v(-269.3, -422.4), v(-270.7, -422.2)]);
    bed(b, &[v(-271.6, -418.0), v(-270.0, -418.0), v(-270.0, -404.0), v(-268.6, -401.4), v(-270.6, -400.3), v(-271.6, -402.0)], y0(-410.0), &[v(-270.8, -416.6), v(-270.8, -413.0), v(-270.8, -410.4), v(-270.8, -407.6), v(-270.6, -404.6), v(-269.9, -401.8)]);
    bed(b, &[v(-261.2, -425.4), v(-257.9, -425.4), v(-257.9, -423.0), v(-261.2, -423.0)], y0(-424.0), &[v(-260.4, -424.6), v(-258.6, -423.8)]);
    bed(b, &[v(-235.4, -425.4), v(-232.4, -421.6), v(-233.9, -414.4), v(-235.6, -414.4)], y0(-420.0), &[v(-234.8, -422.4), v(-234.5, -418.0)]);
    bed(b, &[v(-235.7, -412.6), v(-234.0, -412.6), v(-234.2, -391.2), v(-237.8, -385.8), v(-241.0, -387.6), v(-239.4, -392.4), v(-235.7, -395.0)], y0(-400.0) + 0.32, &[v(-234.9, -410.8), v(-234.8, -408.2), v(-234.9, -402.8), v(-234.9, -399.4), v(-236.4, -392.6), v(-238.4, -390.8), v(-237.8, -388.0), v(-239.6, -388.4)]);

    // ---- wall to the lower ground in the north, hedge along the side street ----
    bx(b, (-268.0, -224.4), (12.3, 16.5), (-444.75, -444.5), tone([0.60, 0.54, 0.46]));
    bx(b, (-268.1, -224.3), (16.5, 16.58), (-444.82, -444.43), tone([0.68, 0.63, 0.55]));
    hedge(b, &[v(-223.2, -444.0), v(-223.0, -437.4), v(-227.6, -431.4), v(-230.9, -424.2), v(-232.7, -415.4)], 0.8, &|p| (ground(p.x, p.y) - 0.4, 17.8));
    hedge(b, &[v(-252.4, -443.6), v(-226.0, -443.6)], 0.38, &|_| (15.0, 16.2));
    // bins behind walls, in the yard at the back
    for (x, z) in [((-231.6, -231.4), (-443.0, -439.6)), ((-226.9, -226.7), (-443.0, -439.6)), ((-231.6, -226.7), (-443.2, -443.0))] {
        bx(b, x, (14.9, 17.1), z, tone(PLASTER));
    }
    bx(b, (-231.4, -226.9), (15.2, 17.0), (-439.7, -439.6), tone(BOARD));
    for x in [-230.3, -228.0] {
        bx(b, (x - 0.9, x + 0.9), (15.1, 16.5), (-442.6, -440.6), tone([0.20, 0.30, 0.24]));
    }

    roadside(b, ground);
    neighbours(b, ground);
}

fn shop(b: &mut Build) {
    let [w, e, n, s] = SHOP;
    let wall = |b: &mut Build, x: (f32, f32), z: (f32, f32), lo: f32, hi: f32| {
        prism(b, &ring(vec![v(x.0, z.0), v(x.1, z.0), v(x.1, z.1), v(x.0, z.1)]), (lo, hi), (Mat::Front, PLASTER, FLOOR, SMOOTH), PLASTER);
    };
    // the body up to its roof, set back behind the windows
    prism(b, &ring(vec![v(w + 0.25, n), v(e, n), v(e, s - 0.25), v(w + 0.25, s - 0.25)]), (13.0, ROOF), (Mat::Front, PLASTER, FLOOR, SMOOTH), [0.80, 0.77, 0.70]);
    // the wall around the roof, and what frames the windows below it
    wall(b, (w, e), (n - 0.02, n + 0.28), ROOF - 0.1, TOP);
    wall(b, (e - 0.28, e + 0.02), (n, s), ROOF - 0.1, TOP);
    wall(b, (w, e), (s - 0.25, s), FLOOR + 3.24, TOP);
    wall(b, (w, w + 0.25), (n, s), FLOOR + 3.24, TOP);
    let foot = FLOOR - 0.2;
    for x in [(w, w + 1.0), (e - 1.3, e)] {
        wall(b, x, (s - 0.25, s), foot, FLOOR + 3.24);
    }
    for z in [(n, n + 3.4), (s - 1.0, s - 0.25)] {
        wall(b, (w, w + 0.25), z, foot, FLOOR + 3.24);
    }
    for (x, z) in [((w - 0.07, e + 0.07), (n - 0.07, n + 0.33)), ((w - 0.07, e + 0.07), (s - 0.32, s + 0.07)), ((w - 0.07, w + 0.32), (n, s)), ((e - 0.33, e + 0.07), (n, s))] {
        bx(b, x, (TOP, TOP + 0.08), z, tone([0.72, 0.70, 0.64]));
    }
    let south = Face { o: Vec3::new(w, FLOOR, s - 0.25), u: Vec3::X, n: Vec3::Z };
    let west = Face { o: Vec3::new(w + 0.25, FLOOR, n), u: Vec3::Z, n: -Vec3::X };
    let (long, deep) = (e - w, s - n);
    windows(b, &south, (1.0, long - 1.3), Some((6.6, 9.6)), 3);
    windows(b, &west, (3.4, deep - 1.0), None, 57);

    // name on both sides that see a street
    let up = (TOP - 1.42 - FLOOR, TOP - 0.22 - FLOOR);
    board(b, &south, (0.6, long - 0.6), up, 0.37);
    south.text(b, NAME, (long * 0.5, up.0 + 0.16), 0.88, 9.6, 0.41, shine(LETTERS));
    board(b, &west, (0.6, deep - 0.6), up, 0.37);
    west.text(b, NAME, (deep * 0.5, up.0 + 0.16), 0.88, 9.6, 0.41, shine(LETTERS));

    // a flat roof over the door and the windows beside it, lights under it
    south.slab(b, (3.4, 15.4), (3.42, 3.62), (0.25, 1.05), tone(ALU));
    for k in 0..6 {
        let x = 4.4 + 2.0 * k as f32;
        south.slab(b, (x - 0.3, x + 0.3), (3.38, 3.42), (0.55, 0.75), shine([0.86, 0.84, 0.76]));
    }
    // lamps on the walls
    for (f, x) in [(&west, 2.0), (&west, deep - 0.5), (&south, 0.5), (&south, long - 0.6)] {
        f.slab(b, (x - 0.12, x + 0.12), (2.55, 2.85), (0.25, 0.45), shine([0.86, 0.84, 0.76]));
    }

    // ---- on the roof, where the scan has them ----
    for (x, z, h) in [((-245.0, -242.0), (-440.3, -438.2), 1.0), ((-248.6, -246.4), (-432.0, -430.0), 1.5), ((-238.2, -236.0), (-436.0, -434.0), 1.25)] {
        bx(b, (x.0 - 0.1, x.1 + 0.1), (ROOF - 0.05, ROOF + 0.18), (z.0 - 0.1, z.1 + 0.1), tone([0.46, 0.46, 0.45]));
        bx(b, x, (ROOF + 0.18, ROOF + h), z, tone([0.72, 0.73, 0.72]));
        // a grille on its side and the ring of its fan
        bx(b, (x.0 + 0.2, x.1 - 0.2), (ROOF + 0.32, ROOF + h - 0.15), (z.1, z.1 + 0.03), tone([0.30, 0.31, 0.32]));
        b.round(Vec3::new((x.0 + x.1) * 0.5, ROOF + h, (z.0 + z.1) * 0.5), &[(0.0, 0.55), (0.12, 0.55)], 12, Mat::Paint, tone(DARK));
    }
    for (x, z) in [(-250.2, -440.6), (-239.4, -430.0), (-241.6, -429.8)] {
        b.round(Vec3::new(x, ROOF - 0.05, z), &[(0.0, 0.10), (0.6, 0.10), (0.6, 0.18), (0.72, 0.16)], 8, Mat::Paint, tone(GREY));
    }

    // ---- along the walks: ice, bins, posts, a rack for bicycles ----
    south.slab(b, (12.2, 14.2), (0.05, 1.95), (0.32, 1.02), tone([0.86, 0.88, 0.89]));
    south.slab(b, (12.2, 14.2), (1.62, 1.95), (1.02, 1.05), tone([0.20, 0.42, 0.60]));
    south.text(b, "ICE", (13.2, 1.66), 0.25, 1.0, 1.07, tone([0.93, 0.94, 0.95]));
    south.slab(b, (13.18, 13.22), (0.12, 1.56), (1.02, 1.04), tone(DARK));
    for x in [3.0, 16.4] {
        let c = south.o + south.u * x + south.n * 0.75;
        b.round(c, &[(0.0, 0.27), (0.85, 0.30), (0.9, 0.24), (1.05, 0.16)], 10, Mat::Paint, tone([0.24, 0.27, 0.27]));
    }
    let mut some = Build::default();
    for k in 0..12 {
        // (none before the doors)
        if k == 4 || k == 5 {
            continue;
        }
        let c = Vec3::new(w + 1.0 + k as f32 * 1.5, FLOOR, s + 1.08);
        some.round(c, &[(0.0, 0.07), (0.95, 0.07), (1.0, 0.04)], 8, Mat::Paint, tone([0.80, 0.68, 0.24]));
    }
    for k in 0..5 {
        some.round(Vec3::new(-256.6, FLOOR, -440.4 + k as f32 * 2.9), &[(0.0, 0.09), (0.9, 0.09), (0.98, 0.05)], 8, Mat::Paint, tone(GREY));
    }
    for k in 0..4 {
        bx(&mut some, (-255.2, -254.4), (FLOOR, FLOOR + 0.85), (-440.2 + k as f32 * 0.7, -440.14 + k as f32 * 0.7), tone(ALU));
    }
    // door, meters and pipes at the back
    bx(&mut some, (e, e + 0.06), (FLOOR, FLOOR + 2.15), (-438.6, -437.5), tone([0.46, 0.47, 0.46]));
    bx(&mut some, (e, e + 0.35), (FLOOR + 0.5, FLOOR + 1.9), (-434.6, -433.2), tone(GREY));
    for z in [-441.2, -430.6] {
        bx(&mut some, (e + 0.02, e + 0.14), (FLOOR, ROOF), (z - 0.06, z + 0.06), tone([0.74, 0.71, 0.63]));
    }
    keep_fine(b, some);
}

/// The roof over the pumps.
fn pumps(b: &mut Build, on: &dyn Fn(f32, f32) -> Vec3) {
    let [w, e, n, s] = CANOPY;
    bx(b, (w, e), DECK, (n, s), tone([0.84, 0.85, 0.84]));
    let faces = [(v(w, s), Vec3::X, Vec3::Z, e - w), (v(e, s), -Vec3::Z, Vec3::X, s - n), (v(e, n), -Vec3::X, -Vec3::Z, e - w), (v(w, n), Vec3::Z, -Vec3::X, s - n)];
    for (k, (o, u, out, l)) in faces.into_iter().enumerate() {
        let f = Face { o: Vec3::new(o.x, DECK.0, o.y), u, n: out };
        let end = if k % 2 == 0 { 0.08 } else { 0.0 };
        f.slab(b, (-end, l + end), (0.22, 0.95), (0.0, 0.08), tone(BOARD));
        f.slab(b, (-end, l + end), (0.10, 0.22), (0.0, 0.07), shine(STRIPES[0]));
        f.slab(b, (-end, l + end), (-0.02, 0.10), (0.0, 0.06), tone(STRIPES[1]));
        if k != 1 {
            f.text(b, NAME, (l * 0.5, 0.33), 0.5, 6.0, 0.11, shine(LETTERS));
        }
    }
    for i in 0..4 {
        for j in 0..3 {
            let (x, z) = (mix(w, e, (i as f32 + 0.5) / 4.0), mix(n, s, (j as f32 + 0.5) / 3.0));
            bx(b, (x - 0.35, x + 0.35), (DECK.0 - 0.04, DECK.0), (z - 0.35, z + 0.35), shine([0.90, 0.90, 0.84]));
        }
    }
    let mut some = Build::default();
    for x in [-262.0, -252.2] {
        let y = on(x, -405.7).y;
        bx(b, (x - 0.6, x + 0.6), (y - 0.3, y + 0.17), (-410.9, -400.5), tone([0.70, 0.69, 0.65]));
        for z in [-409.6, -401.8] {
            bx(b, (x - 0.2, x + 0.2), (y + 0.1, DECK.0), (z - 0.2, z + 0.2), tone([0.84, 0.85, 0.84]));
            bx(b, (x - 0.24, x + 0.24), (y + 0.1, y + 1.3), (z - 0.24, z + 0.24), tone(BOARD));
        }
        for z in [-407.6, -403.8] {
            bx(b, (x - 0.32, x + 0.32), (y + 0.1, y + 1.75), (z - 0.55, z + 0.55), tone([0.80, 0.81, 0.80]));
            bx(b, (x - 0.36, x + 0.36), (y + 1.75, y + 2.1), (z - 0.6, z + 0.6), tone(BOARD));
            for e in [-1.0f32, 1.0] {
                // screen, nozzles and hoses on both sides
                let at = |a: f32, c: f32| if e > 0.0 { (x + a, x + c) } else { (x - c, x - a) };
                bx(&mut some, at(0.32, 0.35), (y + 1.25, y + 1.6), (z - 0.3, z + 0.3), shine([0.30, 0.40, 0.42]));
                for (k, c) in [[0.18, 0.40, 0.26], [0.30, 0.32, 0.34], [0.14, 0.24, 0.40]].into_iter().enumerate() {
                    let q = z - 0.32 + 0.32 * k as f32;
                    bx(&mut some, at(0.32, 0.45), (y + 0.75, y + 1.02), (q - 0.06, q + 0.06), tone(c));
                }
                street::strut(&mut some, Vec3::new(x + 0.40 * e, y + 0.80, z + 0.32), Vec3::new(x + 0.46 * e, y + 0.30, z + 0.44), 0.02, DARK);
                street::strut(&mut some, Vec3::new(x + 0.46 * e, y + 0.30, z + 0.44), Vec3::new(x + 0.37 * e, y + 1.70, z + 0.58), 0.02, DARK);
            }
        }
        for z in [-411.2, -400.2] {
            for e in [-0.5, 0.5] {
                some.round(Vec3::new(x + e, y - 0.1, z), &[(0.0, 0.08), (1.1, 0.08), (1.16, 0.04)], 8, Mat::Paint, tone([0.80, 0.68, 0.24]));
            }
        }
        b.round(Vec3::new(x, y + 0.1, -405.7), &[(0.0, 0.24), (0.8, 0.26), (0.95, 0.14)], 9, Mat::Paint, tone([0.24, 0.27, 0.27]));
    }
    // lids over the tanks, and the box with air for tyres
    for z in [-409.0, -406.6, -404.2] {
        let c = on(-241.6, z) + Vec3::Y * 0.02;
        some.round(c, &[(0.0, 0.5), (0.02, 0.48)], 14, Mat::Paint, tone([0.40, 0.42, 0.44]));
    }
    let y = on(-249.0, -413.4).y;
    bx(b, (-249.7, -248.4), (y, y + 1.4), (-413.6, -413.05), tone([0.74, 0.75, 0.74]));
    bx(&mut some, (-249.55, -248.55), (y + 0.75, y + 1.25), (-413.65, -413.6), tone(BOARD));
    keep_fine(b, some);
}

/// Sign, lamps, shelter and billboard along the boulevard.
fn roadside(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    // the sign at the street, as high and wide as in the scan
    let (x, z) = ((-272.0, -269.1), -425.2);
    for p in [x.0 + 0.5, x.1 - 0.5] {
        bx(b, (p - 0.13, p + 0.13), (14.4, 23.6), (z - 0.13, z + 0.13), tone([0.44, 0.46, 0.47]));
    }
    bx(b, x, (21.0, 24.3), (z - 0.28, z + 0.28), tone(BOARD));
    bx(b, x, (18.6, 20.6), (z - 0.24, z + 0.24), tone(LETTERS));
    for (k, c) in STRIPES.iter().enumerate() {
        bx(b, x, (20.8 - 0.2 * k as f32, 21.0 - 0.2 * k as f32), (z - 0.26, z + 0.26), tone(*c));
    }
    let two = |s: &'static str| s.split_once(' ').unwrap_or((s, ""));
    for (o, u, n) in [(x.0, Vec3::X, Vec3::Z), (x.1, -Vec3::X, -Vec3::Z)] {
        let f = Face { o: Vec3::new(o, 0.0, z), u, n };
        let l = x.1 - x.0;
        let ((a, c), (d, e)) = (two(NAME), two(HOURS));
        f.text(b, a, (l * 0.5, 22.85), 0.85, 2.5, 0.31, shine(LETTERS));
        f.text(b, c, (l * 0.5, 21.45), 0.95, 2.5, 0.31, shine(LETTERS));
        f.text(b, d, (l * 0.5, 19.65), 0.62, 2.4, 0.27, tone(BOARD));
        f.text(b, e, (l * 0.5, 18.85), 0.55, 2.4, 0.27, tone(BOARD));
    }
    for (p, d) in [(v(-270.8, -414.5), v(1.0, 0.0)), (v(-234.8, -406.3), v(-1.0, 0.0)), (v(-234.8, -396.8), v(-1.0, 0.0)), (v(-259.4, -426.6), v(-0.5, 1.0))] {
        lamp(b, Vec3::new(p.x, lot(p.x, p.y), p.y), d, 6.3, 0.9);
    }
    // a shelter at the walk
    let y = ground(-274.0, -424.0) + 0.2;
    bx(b, (-274.4, -272.7), (y + 2.5, y + 2.62), (-426.6, -421.6), tone([0.50, 0.36, 0.26]));
    bx(b, (-272.95, -272.88), (y - 0.3, y + 2.5), (-426.4, -421.8), glass([0.16, 0.20, 0.21]));
    for z in [-426.4, -421.86] {
        bx(b, (-274.2, -274.12), (y - 0.3, y + 2.5), (z, z + 0.08), tone(DARK));
    }
    bx(b, (-273.6, -273.15), (y + 0.40, y + 0.48), (-425.6, -422.6), tone([0.46, 0.38, 0.28]));
    for z in [-425.2, -423.1] {
        bx(b, (-273.45, -273.3), (y - 0.3, y + 0.40), (z, z + 0.12), tone(DARK));
    }
    // the billboard: both boards carry nothing
    let c = Vec3::new(-269.6, 14.0, -443.0);
    b.round(c, &[(0.0, 0.42), (7.8, 0.38)], 12, Mat::Paint, tone([0.42, 0.43, 0.43]));
    bx(b, (-274.0, -265.3), (21.4, 21.62), (-445.3, -440.7), tone([0.40, 0.41, 0.41]));
    for (z, n) in [(-441.6, 1.0f32), (-444.4, -1.0)] {
        bx(b, (-274.0, -265.3), (21.9, 25.3), (z - 0.16, z + 0.16), tone([0.50, 0.51, 0.51]));
        let face = z + n * 0.19;
        bx(b, (-273.8, -265.5), (22.1, 25.1), (face.min(z), face.max(z)), tone([0.70, 0.74, 0.76]));
        for x in [-272.4, -269.6, -266.9] {
            bx(b, (x - 0.08, x + 0.08), (21.5, 25.2), (z - n * 0.5 - 0.08, z - n * 0.5 + 0.08), tone([0.38, 0.39, 0.39]));
        }
    }
}

/// The chapel in the north and the row of shops in the east.
fn neighbours(b: &mut Build, ground: &dyn Fn(f32, f32) -> f32) {
    let (wall, roof) = ([0.80, 0.76, 0.68], [0.31, 0.33, 0.33]);
    for (x, z, eave, ridge) in [((-268.0, -260.9), (-459.6, -447.0), 18.6, 20.95), ((-260.9, -249.8), (-459.4, -447.5), 16.7, 18.85), ((-249.8, -233.7), (-457.9, -449.0), 16.5, 18.1)] {
        let g = [(x.0, z.0), (x.1, z.0), (x.0, z.1), (x.1, z.1)].map(|p| ground(p.0, p.1));
        gabled(b, x, z, (g.into_iter().fold(f32::MAX, f32::min) - 0.8, 13.4, eave, ridge), wall, roof);
    }
    // a tall window and the door in the gable towards the street
    let f = Face { o: Vec3::new(-268.0, 13.8, -459.6), u: Vec3::Z, n: -Vec3::X };
    f.slab(b, (5.5, 7.1), (0.0, 2.3), (0.0, 0.08), tone([0.30, 0.20, 0.14]));
    for k in 0..3 {
        let x = 5.3 + 0.72 * k as f32;
        f.slab(b, (x, x + 0.6), (2.9, 4.5), (0.0, 0.05), shine([0.24, 0.30, 0.36]));
    }
    f.slab(b, (5.1, 7.6), (2.5, 2.7), (0.0, 0.9), tone([0.62, 0.60, 0.55]));

    // the shops: a rim around the roof, machines, a roof over the walk
    let (x, z) = ((-206.8, -193.3), (-392.2, -366.0));
    let top = blocks_top(ground);
    for (a, c) in [((x.0, x.0 + 0.25), z), ((x.1 - 0.25, x.1), z), (x, (z.0, z.0 + 0.25))] {
        bx(b, a, (top - 0.1, top + 0.45), c, tone([0.74, 0.70, 0.62]));
    }
    for q in [-388.0, -382.2, -376.0] {
        bx(b, (-199.4, -197.4), (top - 0.05, top + 1.0), (q - 0.8, q + 0.8), tone(GREY));
        bx(b, (-203.2, -202.2), (top - 0.05, top + 0.5), (q - 0.5, q + 0.5), tone([0.60, 0.61, 0.60]));
    }
    let y = |z: f32| ground(-207.4, z);
    let west = Face { o: Vec3::new(x.0, y(-379.0), z.0), u: Vec3::Z, n: -Vec3::X };
    let l = z.1 - z.0;
    west.slab(b, (0.0, l), (3.05, 3.25), (0.0, 1.5), tone([0.33, 0.40, 0.46]));
    west.slab(b, (0.3, l - 0.3), (3.45, 4.35), (0.0, 0.10), tone([0.64, 0.60, 0.52]));
    for k in 0..6 {
        let q = 0.15 + (l - 0.3) * k as f32 / 5.0;
        west.slab(b, (q - 0.06, q + 0.06), (-0.9, 3.05), (1.32, 1.44), tone([0.40, 0.42, 0.43]));
        if k < 5 {
            west.slab(b, (q + 0.9, q + 4.3), (3.62, 4.18), (0.10, 0.16), tone([[0.24, 0.34, 0.42], [0.42, 0.30, 0.24], [0.28, 0.38, 0.28], [0.36, 0.32, 0.42], [0.44, 0.40, 0.28]][k]));
        }
    }
    paved(b, &[v(-214.2, -393.0), v(-214.2, -364.0)], 11.6, 3.0, &|x, z| ground(x, z) + 0.17, [0.27, 0.27, 0.28]);
    kerbed(b, &[v(-207.55, -392.2), v(-207.55, -366.0)], 0.85, 0.24, ground, [0.64, 0.62, 0.57]);
    let y = |x: f32, z: f32| ground(x, z) + 0.21;
    for (k, (p, d)) in bays(b, v(-219.8, -366.5), v(0.0, -1.0), 9, 4.9, &y).into_iter().enumerate() {
        if [1, 4, 5, 8].contains(&k) {
            car(b, p, d, 1330 + k as i32, &|x, z| ground(x, z) + 0.18);
        }
    }
}

/// Height of the roof of the shops, from their outline as `plan` does it.
fn blocks_top(ground: &dyn Fn(f32, f32) -> f32) -> f32 {
    let p = [v(-206.7, -392.2), v(-193.2, -392.1), v(-193.4, -360.7), v(-194.1, -359.5), v(-206.9, -366.0)];
    p.iter().map(|q| ground(q.x, q.y)).sum::<f32>() / p.len() as f32 + 5.2
}

#[test]
fn the_sign_can_be_written() {
    for c in NAME.chars().chain(HOURS.chars()).filter(|c| *c != ' ') {
        assert!(strokes(c).len() > 3, "no letter {c}");
    }
    for c in ('A'..='Z').chain('0'..='9') {
        assert!(strokes(c).split(' ').all(|l| l.len() % 2 == 0 && l.len() > 3 && l.bytes().enumerate().all(|(i, d)| d <= if i % 2 == 0 { b'4' } else { b'6' })), "{c}");
    }
}

#[test]
fn the_shader_lights_this_lot() {
    let at = |v: f32| format!("{v:.1}");
    let (c, d) = (CANOPY, (SHOP[0], SHOP[3]));
    for line in [
        format!("abs(p.xz - vec2({:.2}, {:.1}))", (c[0] + c[1]) * 0.5, (c[2] + c[3]) * 0.5),
        format!("p.xz - vec2({}, {})", at(c[0]), at(c[2])),
        format!("p.z + {}", at(-d.1)),
        format!("p.x + {}", at(-d.0)),
    ] {
        assert!(super::super::FS.contains(&line), "{line}");
    }
}
