//! Puts gates and what is scattered where they belong on the ground.
use super::*;

/// boxes that stand for natural rock and snow mounds, drawn as crags
pub fn is_crag(l: &Landmark) -> bool {
    let near = |c: [f32; 3]| (l.2.r - c[0]).abs() < 0.006 && (l.2.g - c[1]).abs() < 0.006 && (l.2.b - c[2]).abs() < 0.006;
    l.1.min_element() >= 1.5 && l.1.x.max(l.1.z) >= 4.0 && (near([0.52, 0.50, 0.46]) || near([0.88, 0.92, 0.97]))
}

/// Gates must stand on the ground, not in it, and in reach of each other.
pub fn settle_gates(gates: &mut [Gate], terr: &Terrain) {
    let far = |a: Vec3, b: Vec3| (a.x - b.x).hypot(a.z - b.z);
    for i in 1..gates.len().saturating_sub(1) {
        let (a, b) = (gates[i - 1].c, gates[i + 1].c);
        // a stray map coordinate: a kilometre off between two neighbours
        if far(a, b) < 150.0 && far(gates[i].c, a) > 1000.0 && far(gates[i].c, b) > 1000.0 {
            gates[i].c = (a + b) * 0.5;
            let d = b - a;
            if d.length() > 1.0 {
                gates[i].yaw = d.x.atan2(d.z);
            }
        }
    }
    for g in gates {
        let n = g.normal();
        let side = Vec3::new(n.z, 0.0, -n.x) * g.half_width();
        let ground = [-1.0, 0.0, 1.0].map(|k| {
            let p = g.c + side * k;
            terr.height(p.x, p.z)
        });
        g.c.y = g.c.y.max(ground.into_iter().fold(f32::NEG_INFINITY, f32::max) + 0.05);
    }
}

/// Nothing grows on a cliff face, and crates and barriers need level ground:
/// on a slope a boulder takes their place.
pub fn settle_scatter(out: &mut Vec<Obstacle>, terr: &Terrain) {
    out.retain(|o| !o.tree || terr.normal(o.p.x, o.p.z).y > 0.58);
    for o in out {
        if matches!(o.sp, Species::Crate | Species::Barrier) && terr.normal(o.p.x, o.p.z).y < 0.93 {
            *o = Obstacle::new(o.p, o.r, Species::Boulder);
        }
    }
}

/// Rocks and snow mounds as weathered crags that fill their box, so what
/// you see is what you hit.
pub fn build_crags(landmarks: &[Landmark], pal: &Palette) -> Vec<Mesh> {
    const RINGS: usize = 10;
    const SEGS: usize = 16;
    let mut out: Vec<Mesh> = Vec::new();
    for l in landmarks.iter().filter(|l| is_crag(l)) {
        if out.last().is_none_or(|m| m.vertices.len() + 200 > u16::MAX as usize) {
            out.push(Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None });
        }
        let m = out.last_mut().unwrap();
        let (c, h) = (l.0, l.1 * 0.5);
        let s = vn_hash(c.x * 0.31, c.z * 0.17, 3.7) * 50.0;
        let icy = l.2.b > 0.9;
        let at = |i: usize, j: usize| {
            let (sy, cy) = (i as f32 / RINGS as f32 * std::f32::consts::PI).sin_cos();
            let (sa, ca) = ((j % SEGS) as f32 / SEGS as f32 * std::f32::consts::TAU + 0.2).sin_cos();
            let d = Vec3::new(sy * ca, cy, sy * sa);
            // superellipsoid: between a ball and the box
            let k = (d.x.abs().powi(5) + d.y.abs().powi(5) + d.z.abs().powi(5)).powf(-0.2);
            let q = d * k;
            let rough = 1.0 - 0.20 * vnoise2(q.x * 1.9 + s, q.z * 1.9 + q.y * 1.3, s) - 0.12 * vnoise2(q.z * 4.3 - s, q.x * 4.1 + q.y * 3.7, s + 5.0);
            c + q * h * (rough + 0.06).min(1.0)
        };
        let base = m.vertices.len() as u16;
        for i in 0..=RINGS {
            for j in 0..=SEGS {
                let p = at(i, j);
                // slope from the neighbours, poles point straight up or down
                let n = if i == 0 {
                    Vec3::Y
                } else if i == RINGS {
                    Vec3::NEG_Y
                } else {
                    (at(i, j + 1) - at(i, j + SEGS - 1)).cross(at(i - 1, j) - at(i + 1, j)).normalize_or(Vec3::Y)
                };
                let n = if n.dot(p - c) < 0.0 { -n } else { n };
                let snow = icy || (pal.snow && n.y > 0.55);
                let k = 0.80 + 0.20 * n.y.max(0.0);
                let rgb = if snow { [0.93, 0.96, 1.0] } else { pal.cliff.map(|c| (c * k).min(1.0)) };
                // texture scale in metres around and up the rock
                let uv = if n.y.abs() > 0.7 { vec2(p.x, p.z) } else { vec2(p.x + p.z, p.y) } * 0.09;
                let mut v = Vertex::new2(p, uv, Color::new(rgb[0], rgb[1], rgb[2], 1.0));
                v.normal = Vec4::new(n.x, n.y, n.z, 0.88);
                m.vertices.push(v);
            }
        }
        let ring = SEGS as u16 + 1;
        for i in 0..RINGS as u16 {
            for j in 0..SEGS as u16 {
                let q = base + i * ring + j;
                m.indices.extend_from_slice(&[q, q + 1, q + ring + 1, q, q + ring + 1, q + ring]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2 km map, ground rising along x by `slope`
    fn hill(slope: f32) -> Terrain {
        set_active_map_bounds(-1000.0, -1000.0, 2000.0, 2000.0);
        Terrain { h: (0..251 * 251).map(|k| ((k % 251) as f32 * 8.0 - 1000.0) * slope).collect() }
    }

    #[test]
    fn gates_are_dug_out_and_strays_brought_back() {
        let t = hill(0.0);
        let g = |x: f32, y: f32| Gate { c: Vec3::new(x, y, 0.0), yaw: 0.0, flash: 0.0, shape: 0 };
        let mut gates = [g(0.0, 1.0), g(990.0 + 600.0, 1.0), g(40.0, -12.0)];
        settle_gates(&mut gates, &t);
        assert_eq!(gates[1].c.x, 20.0);
        assert!(gates.iter().all(|g| g.c.y >= 0.0));
        assert_eq!(gates[0].c.y, 1.0, "good gates don't move");
    }

    #[test]
    fn crags_stay_inside_their_box() {
        let l: Landmark = (Vec3::new(5.0, 2.0, 9.0), Vec3::new(20.0, 12.0, 30.0), Color::new(0.52, 0.5, 0.46, 1.0));
        assert!(is_crag(&l));
        let m = &build_crags(&[l], &palette_for(crate::minigames::arena::HEATH))[0];
        let mut far = Vec3::ZERO;
        for v in &m.vertices {
            let d = (v.position - l.0).abs();
            assert!(d.cmple(l.1 * 0.5 + 0.01).all(), "{d}");
            far = far.max(d);
        }
        assert!(far.cmpgt(l.1 * 0.5 * 0.75).all(), "fills the box: {far}");
    }
}
