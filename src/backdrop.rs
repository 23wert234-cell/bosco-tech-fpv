//! What stands behind the maps: ranges of hills or mountains around the world
//! and the clouds over it. Both are painted once, the ranges as meshes with
//! real relief, lit when they are built, so they cost what the flat
//! silhouettes before them did.
use super::*;

const SEG: usize = 256;
const ROWS: usize = 9;

/// How a country looks from afar: heights of the near and the far range (m),
/// how jagged, how far up it is wooded and from where on there is snow
/// (shares of the height; 2 for never).
struct Range {
    high: [f32; 2],
    jag: f32,
    wood: f32,
    snow: f32,
}

fn range_of(pal: &Palette) -> Range {
    let r = |high, jag, wood, snow| Range { high, jag, wood, snow };
    match (pal.kind, pal.world.as_str()) {
        // its own mountains are the skyline
        (_, "AlpineRide") => r([-200.0, -160.0], 1.0, 0.55, 0.62),
        (WorldKind::Alpine, _) if pal.snow => r([330.0, 620.0], 1.0, 0.30, 0.10),
        (WorldKind::Alpine, _) => r([330.0, 640.0], 1.0, 0.55, 0.62),
        (WorldKind::Desert, _) => r([150.0, 260.0], 0.75, -1.0, 2.0),
        (_, "QuarryValley" | "IronMine") => r([210.0, 380.0], 0.75, 0.70, 2.0),
        (WorldKind::City | WorldKind::Stadium, _) => r([120.0, 250.0], 0.25, 2.0, 2.0),
        _ => r([165.0, 330.0], 0.45, 1.1, 2.0),
    }
}

/// Smooth noise on a circle, so a range closes.
fn round(a: f32, k: f32, s: f32) -> f32 {
    let (sn, cs) = a.sin_cos();
    vnoise2(cs * k + s, sn * k - s, s)
}

/// Height of a range at bearing `a`, 0..1.
pub fn crest(a: f32, seed: f32, far: bool, jag: f32) -> f32 {
    let s = seed * 3.7 + if far { 40.0 } else { 7.0 };
    let soft = 0.55 * round(a, 2.2, s) + 0.45 * round(a, 5.0, s + 3.0);
    let ridge = |k: f32, o: f32| 1.0 - (2.0 * round(a, k, s + o) - 1.0).abs();
    let sharp = 0.50 * ridge(6.0, 11.0) + 0.28 * ridge(14.0, 17.0) + 0.22 * ridge(33.0, 23.0);
    (0.25 + 0.75 * (soft + (sharp - soft) * jag * 0.75)).clamp(0.12, 1.0)
}

/// The two ranges, the far one first so that the near one covers it.
pub fn ranges(pal: &Palette, terr: &Terrain) -> Mesh {
    let (ox, oz, sx, sz) = active_map_bounds();
    let centre = Vec3::new(ox + sx * 0.5, 0.0, oz + sz * 0.5);
    let span = sx.max(sz);
    let near = (span * 0.56).clamp(1500.0, 3800.0);
    let k = range_of(pal);
    // they rise from the lowest land at the rim of the map
    let rim = |i: usize| {
        let (s, c) = (i as f32 / 64.0 * std::f32::consts::TAU).sin_cos();
        let m = s.abs().max(c.abs());
        terr.height(centre.x + s / m * sx * 0.49, centre.z + c / m * sz * 0.49)
    };
    let low = (0..64).map(rim).fold(0.0, f32::min) - 25.0;
    let (mut v, mut idx) = (Vec::new(), Vec::new());
    let light = Vec3::from(pal.haze).dot(Vec3::new(0.3, 0.59, 0.11)).clamp(0.05, 0.8) / 0.62;
    let haze = Vec3::from(pal.haze);
    let warm = Vec3::from(pal.sun_col);
    let rock = (Vec3::from(pal.cliff) * 0.92).min(Vec3::splat(0.62 * light));
    let wood = match pal.kind {
        WorldKind::Desert => rock,
        _ => Vec3::new(0.17, 0.235, 0.13) * light,
    };
    let field = wood * Vec3::new(1.55, 1.40, 1.30);
    for (far, r) in [(true, (span * 0.78).clamp(2200.0, 4200.0).max(near + 500.0)), (false, near)] {
        let base = v.len();
        let top = k.high[far as usize];
        let depth = if far { 900.0 } else { 620.0 };
        // from the foot towards the crest, which lies further out
        let at = |i: usize, j: usize| {
            let a = (i % SEG) as f32 / SEG as f32 * std::f32::consts::TAU;
            let t = j as f32 / (ROWS - 1) as f32;
            // spurs run down from the crest and wander
            let spur = round(a + 0.05 * (t * 5.0 + pal.seed).sin(), 26.0, pal.seed + 31.0) - 0.5;
            let fine = round(a, 70.0, pal.seed + 50.0 + (t * 6.0).floor() * 3.0) - 0.5;
            let mid = (t * std::f32::consts::PI).sin();
            let h = (top - low) * crest(a, pal.seed, far, k.jag) * (t.powf(1.25) + mid * (spur * 0.62 + fine * 0.20) * (0.35 + 0.65 * k.jag));
            let out = r + depth * (t - 0.35) + mid * spur * 260.0;
            centre + Vec3::new(a.sin() * out, if j == 0 { low - 900.0 } else { low + h }, a.cos() * out)
        };
        for i in 0..=SEG {
            for j in 0..ROWS {
                let p = at(i, j);
                let (jl, jh) = (j.max(1), (j + 1).min(ROWS - 1).max(2));
                let up = at(i, jh) - at(i, jl.min(jh - 1));
                let n = (at(i + 1, jl) - at(i + SEG - 1, jl)).cross(up).normalize_or(Vec3::Y);
                let n = if n.y < 0.0 { -n } else { n };
                let sun = n.dot(pal.sun).max(0.0);
                let up_share = ((p.y - low) / (top - low)).clamp(0.0, 1.0);
                let a = i as f32 / SEG as f32 * std::f32::consts::TAU;
                let patch = round(a, 45.0, pal.seed + 70.0 + j as f32 * 0.7);
                let mut c = if patch > 0.62 && up_share < 0.5 { field } else { wood };
                let bare = ((up_share - k.wood + (patch - 0.5) * 0.35) / 0.16).clamp(0.0, 1.0).max(((0.52 - n.y) * 5.0).clamp(0.0, 1.0) * k.jag);
                c = c.lerp(rock, bare);
                let snow = ((up_share - k.snow + (patch - 0.5) * 0.3) / 0.10).clamp(0.0, 1.0) * ((n.y - 0.25) * 4.0).clamp(0.0, 1.0);
                c = c.lerp(Vec3::new(0.86, 0.90, 0.97) * light, snow);
                // the photo laid over it is mid grey
                let sky = if pal.kind == WorldKind::Desert { Vec3::new(0.72, 0.64, 0.56) } else { Vec3::new(0.56, 0.64, 0.78) };
                let c = c * (sky + warm * (0.95 * sun)) * 1.55;
                // behind a map's own mountains, themselves deep in the haze
                let mist = if pal.kind == WorldKind::Alpine { if far { 0.93 } else { 0.86 } } else if far { 0.74 } else { 0.50 } + 0.22 * (1.0 - up_share).powi(3);
                let mist = mist.min(1.0);
                let c = c.lerp(haze * 1.42, mist).clamp(Vec3::ZERO, Vec3::ONE);
                let run = a * r / 420.0;
                v.push(Vertex::new2(p, vec2((run * 1.0).max(0.0), (p.y - low) / 260.0), Color::new(c.x, c.y, c.z, 1.0)));
            }
        }
        for i in 0..SEG {
            for j in 0..ROWS - 1 {
                let q = (base + i * ROWS + j) as u16;
                let w = ROWS as u16;
                // seen from inside only
                idx.extend_from_slice(&[q, q + w, q + w + 1, q, q + w + 1, q + 1]);
            }
        }
    }
    Mesh { vertices: v, indices: idx, texture: None }
}

/// Grey detail for the ranges, bright on average; tiles.
pub fn detail_image() -> Image {
    const N: usize = 256;
    let mut img = Image::gen_image_color(N as u16, N as u16, WHITE);
    let tile = |x: f32, y: f32, k: f32, s: f32| {
        // blends the noise with itself a period on
        let (u, v) = (x / N as f32, y / N as f32);
        let f = |a: f32, b: f32| vnoise2(a * k, b * k, s);
        (f(u, v) * (1.0 - u) + f(u - 1.0, v) * u) * (1.0 - v) + (f(u, v - 1.0) * (1.0 - u) + f(u - 1.0, v - 1.0) * u) * v
    };
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32, y as f32);
            let n = 0.30 * tile(fx, fy, 9.0, 1.0) + 0.34 * tile(fx, fy, 31.0, 2.0) + 0.36 * tile(fx, fy, 85.0, 3.0);
            let k = ((0.665 + (n - 0.5) * 0.50).clamp(0.0, 1.0) * 255.0) as u8;
            img.bytes[(y * N + x) * 4..][..3].fill(k);
        }
    }
    img
}

/// cells of the cloud picture in a row
pub const KINDS: usize = 2;
/// Foot and top of the clouds in their cells; the rest is clear sky, not
/// worth drawing.
pub const FOOT: f32 = -0.52;
pub const HEAD: f32 = 0.66;
const PUFF: usize = 256;

/// Four heaped clouds: bright tops, a flat grey foot, frayed edges.
/// `soft`: frayed and thin at the edges, for the light of light.rs.
pub fn cloud_image(soft: bool) -> Image {
    let (tear, body, foot_w, dim) = if soft { (2.1, 1.35, 0.34, 0.08) } else { (1.0, 3.4, 0.10, 0.0) };
    let n = PUFF * KINDS;
    let mut img = Image::gen_image_color(n as u16, n as u16, Color::new(1.0, 1.0, 1.0, 0.0));
    for kind in 0..KINDS * KINDS {
        let s = kind as f32 * 13.7 + 2.0;
        let mut r = 0u32;
        let mut rnd = || {
            r += 1;
            vn_hash(r as f32, kind as f32 * 3.1, 8.8)
        };
        // lumps along a flat foot, higher in the middle
        let lumps: Vec<(f32, f32, f32)> = (0..16)
            .map(|i| {
                let x = -0.70 + 1.40 * (i as f32 + rnd()) / 16.0;
                let env = (1.0 - (x / 0.86).powi(2)).max(0.0).sqrt();
                let rad = (0.10 + 0.17 * rnd()) * (0.45 + 0.65 * env);
                (x, -0.34 + rad * 0.55 + (0.62 * env - rad).max(0.0) * rnd(), rad)
            })
            .collect();
        for y in 0..PUFF {
            for x in 0..PUFF {
                let (u, v) = (x as f32 / PUFF as f32 * 2.0 - 1.0, 1.0 - y as f32 / PUFF as f32 * 2.0);
                let fray = |k: f32, o: f32| vnoise2(u * k + s, v * k - s, s + o) - 0.5;
                let (w1, w2) = (fray(5.0, 1.0), fray(12.0, 2.0) + 0.55 * fray(26.0, 3.0));
                let (px, py) = (u + tear * (0.09 * w1 + 0.06 * w2), v + tear * (0.08 * fray(6.0, 4.0) + 0.06 * w2));
                let (mut thick, mut lit) = (0.0f32, 0.0f32);
                for &(cx, cy, cr) in &lumps {
                    let d = Vec2::new(px - cx, (py - cy) * 1.12).length() / cr;
                    let t = (1.25 - d).max(0.0);
                    if t > 0.0 {
                        thick += t * t;
                        lit += t * t * (0.5 + 0.5 * ((py - cy) / cr).clamp(-1.0, 1.0));
                    }
                }
                let foot = ((v + 0.44 + 0.05 * tear * w1) / foot_w).clamp(0.0, 1.0);
                let border = ((1.0 - u.abs().max(v.abs())) / 0.10).clamp(0.0, 1.0);
                let a = (1.0 - (-body * thick).exp()) * foot * border;
                let up = lit / thick.max(1e-4) * 0.55 + ((v + 0.40) / 0.75).clamp(0.0, 1.0) * 0.45;
                let k = (0.72 + dim + (0.32 - dim) * up + 0.10 * w2).clamp(0.0, 1.0);
                let o = ((kind / KINDS * PUFF + y) * n + kind % KINDS * PUFF + x) * 4;
                let px = [k, k + 0.012 * (1.0 - up), k + 0.035 * (1.0 - up), a].map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8);
                img.bytes[o..o + 4].copy_from_slice(&px);
            }
        }
    }
    img
}

/// Colour of the clouds in this light.
pub fn cloud_tint(pal: &Palette) -> Vec3 {
    let haze = Vec3::from(pal.haze);
    let k = (haze.max_element() * 1.25).clamp(0.12, 1.0);
    Vec3::ONE.lerp(haze / haze.max_element().max(0.01), 0.35) * k
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_close_and_differ_by_country() {
        let t = Terrain { h: vec![0.0; 251 * 251] };
        let high = |w: &str| {
            let m = ranges(&palette_for(w), &t);
            assert!(m.vertices.len() < u16::MAX as usize && m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
            assert!(m.vertices[0].position.distance(m.vertices[SEG * ROWS].position) < 1e-2);
            assert!(m.vertices.iter().all(|v| v.position.is_finite()));
            m.vertices.iter().map(|v| v.position.y).fold(f32::MIN, f32::max)
        };
        assert!(high("WinterMood") > 350.0 && high("AlpineRide") < 70.0 && high("Stadium") < 270.0);
        assert!((0..64).all(|k| crest(k as f32 * 0.1, 3.0, true, 1.0) > 0.1));
        assert!((0..64).any(|k| (crest(k as f32 * 0.1, 3.0, false, 1.0) - crest(k as f32 * 0.1, 9.0, false, 1.0)).abs() > 0.05));
    }

    #[test]
    fn clouds_have_soft_edges_and_a_body() {
        let img = cloud_image(false);
        let n = PUFF * KINDS;
        let a = |x: usize, y: usize| img.bytes[(y * n + x) * 4 + 3];
        for k in 0..KINDS * KINDS {
            let (x0, y0) = (k % KINDS * PUFF, k / KINDS * PUFF);
            assert!((0..PUFF).all(|i| a(x0 + i, y0) == 0 && a(x0, y0 + i) == 0 && a(x0 + i, y0 + PUFF - 1) == 0));
            let seen = |v: f32| ((1.0 - v) * 0.5 * PUFF as f32) as usize;
            assert!((0..PUFF).all(|i| a(x0 + i, y0 + seen(HEAD)) < 12 && a(x0 + i, y0 + seen(FOOT)) < 12), "{k} is cut off");
            let solid = (0..PUFF * PUFF).filter(|i| a(x0 + i % PUFF, y0 + i / PUFF) > 200).count();
            assert!((PUFF * PUFF / 10..PUFF * PUFF * 6 / 10).contains(&solid), "{k}: {solid}");
        }
    }
}
