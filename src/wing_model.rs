//! Moving surfaces and sizes of the fixed-wing models (`tools/cad/fixed_wings.py`).
use super::airframe::model;
use super::*;

/// Most a control surface turns, in radians.
const THROW: f32 = 25.0 * std::f32::consts::PI / 180.0;

/// Angle of a control surface (positive: trailing edge down, rudder to the
/// right) for deflections -1..1. ail > 0 rolls right, elev > 0 puts the
/// elevator down, rud > 0 yaws right. None: not a control surface.
pub fn deflection(class: usize, part: &str, ail: f32, elev: f32, rud: f32) -> Option<f32> {
    let elevon = if class == 9 { elev } else { 0.0 };
    let d = match part {
        "ail_l" => elevon + ail,
        "ail_r" => elevon - ail,
        "elev" => elev,
        "rud" => rud,
        // V-tail: the right panel's trailing edge goes right as it goes down
        "elev_l" => elev - rud,
        "elev_r" => elev + rud,
        _ => return None,
    };
    Some(d.clamp(-1.0, 1.0) * THROW)
}

/// Every control surface in neutral, once per name.
fn neutral(class: usize, build: DroneBuild) -> Vec<(&'static airframe::Part, Mesh)> {
    let Some(m) = is_wing(class).then(|| model(class)).flatten() else { return Vec::new() };
    let (b, k) = (build.clamped(), 1.0 / DRONE_SPECS[class].vis_scale);
    let mut out: Vec<(&airframe::Part, Mesh)> = Vec::new();
    for p in m.parts.iter().filter(|p| deflection(class, &p.name, 0.0, 0.0, 0.0).is_some()) {
        let i = out.iter().position(|(q, _)| q.name == p.name).unwrap_or_else(|| {
            out.push((p, Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None }));
            out.len() - 1
        });
        let mesh = &mut out[i].1;
        let base = mesh.vertices.len() as u16;
        mesh.vertices.extend(p.pos.iter().zip(&p.normal).map(|(&v, &n)| Vertex::new2(v * k, vec2(0.5, 0.5), airframe::shade(p.mat.color(b), p.mat, n, 1.0, 1.0))));
        mesh.indices.extend(p.tris.iter().map(|t| t + base));
    }
    out
}

/// The control surfaces on the graphics card: turning them costs a matrix
/// each. Goes with `airframe::fixed_mesh`; nothing for multirotors.
pub struct Surfaces {
    class: usize,
    parts: Vec<(&'static airframe::Part, StaticMesh)>,
}

impl Surfaces {
    pub fn new(class: usize, build: DroneBuild) -> Surfaces {
        Surfaces { class, parts: neutral(class, build).into_iter().map(|(p, m)| (p, StaticMesh::new(&m))).collect() }
    }

    /// Draw them deflected (-1..1, see `deflection`) under the model matrix
    /// of the airframe.
    pub fn draw(&self, ail: f32, elev: f32, rud: f32) {
        let k = 1.0 / DRONE_SPECS[self.class].vis_scale;
        for (p, mesh) in &self.parts {
            let a = deflection(self.class, &p.name, ail, elev, rud).unwrap_or(0.0);
            let turn = Quat::from_axis_angle(p.axis.normalize_or(Vec3::X), a);
            let m = Mat4::from_rotation_translation(turn, p.pivot * k - turn * p.pivot * k);
            unsafe { get_internal_gl() }.quad_gl.push_model_matrix(m);
            mesh.draw();
            unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
        }
    }
}

/// Lowest and highest corner of the airframe, propeller discs left out.
pub fn bounds(class: usize) -> Option<(Vec3, Vec3)> {
    static SIZES: std::sync::OnceLock<Vec<Option<(Vec3, Vec3)>>> = std::sync::OnceLock::new();
    *SIZES
        .get_or_init(|| {
            (0..DRONE_SPECS.len())
                .map(|c| {
                    let m = is_wing(c).then(|| model(c))??;
                    let solid = m.parts.iter().filter(|p| !p.name.starts_with("prop") && !p.name.starts_with("cam"));
                    Some(solid.flat_map(|p| &p.pos).fold((Vec3::MAX, Vec3::MIN), |(a, b), v| (a.min(*v), b.max(*v))))
                })
                .collect()
        })
        .get(class)?
}

/// Half extents about the centre of gravity, for hitboxes: half the span,
/// the drop from the centre to the wheels or belly, and half the length.
pub fn half_size(class: usize) -> Option<Vec3> {
    let (lo, hi) = bounds(class)?;
    Some(vec3(hi.x.max(-lo.x), -lo.y, (hi.z - lo.z) * 0.5))
}

#[cfg(test)]
mod tests {
    use super::airframe::{body_mesh, coarse_model as far_model, far_body_mesh, fixed_mesh, props_mesh, Model};
    use super::*;

    const WINGS: [(usize, f32); 4] = [(9, 0.9), (10, 0.7), (11, 1.6), (12, 1.2)];

    fn tris(m: &Model, want: impl Fn(&str) -> bool) -> usize {
        m.parts.iter().filter(|p| want(&p.name)).map(|p| p.tris.len() / 3).sum()
    }

    #[test]
    fn wings_have_every_part_and_fit_the_budget() {
        for (c, _) in WINGS {
            let (m, f) = (model(c).expect("model"), far_model(c).expect("coarse model"));
            let tail: &[&str] = match c {
                9 => &[],
                10 => &["elev_l", "elev_r"],
                _ => &["elev", "rud"],
            };
            for m in [m, f] {
                for n in ["body", "fpv", "cam0", "cam1", "hub", "prop2", "prop3", "prop4", "ail_l", "ail_r"].iter().chain(tail) {
                    assert!(m.parts.iter().any(|p| p.name == *n), "class {c}: no {n}");
                }
                assert_eq!(m.parts.iter().filter(|p| p.name == "hub").count(), if c == 12 { 2 } else { 1 });
                for h in m.parts.iter().filter(|p| p.name == "hub") {
                    // pushers and tractors both pull towards the nose
                    assert!(h.axis.z < -0.99 && h.radius > 0.05, "class {c}");
                }
            }
            let drawn = |n: &str| !n.starts_with("prop") && n != "cam1";
            let (near, coarse) = (tris(m, drawn), tris(f, drawn));
            assert!((12_000..=25_000).contains(&near), "class {c}: {near} triangles");
            assert!(coarse <= 2_600, "class {c}: {coarse} coarse triangles");
            for n in ["prop2", "prop3", "prop4"] {
                assert!(tris(m, |p| p == n) < 1500);
            }
        }
    }

    #[test]
    fn wings_are_as_wide_as_their_names_say() {
        for (c, span) in WINGS {
            for m in [model(c).unwrap(), far_model(c).unwrap()] {
                let half = m.parts.iter().filter(|p| !p.name.starts_with("prop")).flat_map(|p| &p.pos).map(|v| v.x.abs()).fold(0.0, f32::max);
                assert!((half * 2.0 / span - 1.0).abs() < 0.03, "class {c}: {}", half * 2.0);
            }
            let h = half_size(c).unwrap();
            assert!(h.y > 0.02 && h.z > 0.1 && h.x > h.y, "class {c}: {h}");
        }
        assert!(half_size(5).is_none() && neutral(5, DroneBuild::default()).is_empty());
    }

    #[test]
    fn left_and_right_mirror_each_other() {
        for (c, _) in WINGS {
            let m = model(c).unwrap();
            for (l, r) in [("ail_l", "ail_r"), ("elev_l", "elev_r")] {
                let of = |n: &'static str| m.parts.iter().filter(move |p| p.name == n);
                assert_eq!(of(l).count(), of(r).count());
                for q in of(r) {
                    let p = of(l).find(|p| p.mat == q.mat).expect("same materials");
                    assert_eq!(p.tris.len(), q.tris.len());
                    assert!(p.pos.iter().zip(&q.pos).all(|(a, b)| (*a * vec3(-1.0, 1.0, 1.0) - *b).length() < 1e-4));
                    assert!((p.pivot * vec3(-1.0, 1.0, 1.0) - q.pivot).length() < 1e-4);
                }
            }
        }
    }

    /// Mean movement of a part's rear edge when its surfaces turn.
    fn edge_moves(c: usize, part: &str, ail: f32, elev: f32, rud: f32) -> Vec3 {
        let p = model(c).unwrap().parts.iter().filter(|p| p.name == part).max_by_key(|p| p.pos.len()).unwrap();
        let a = deflection(c, part, ail, elev, rud).unwrap();
        let q = Quat::from_axis_angle(p.axis.normalize(), a);
        let back = p.pos.iter().map(|v| v.z).fold(f32::MIN, f32::max);
        let edge: Vec<Vec3> = p.pos.iter().filter(|v| v.z > back - 0.01).copied().collect();
        edge.iter().map(|v| p.pivot + q * (*v - p.pivot) - *v).sum::<Vec3>() / edge.len() as f32
    }

    #[test]
    fn positive_deflection_moves_the_trailing_edge_down() {
        for (c, _) in WINGS {
            for p in &model(c).unwrap().parts {
                if deflection(c, &p.name, 0.0, 0.0, 0.0).is_some() {
                    assert!((p.axis.length() - 1.0).abs() < 1e-3 && p.pivot.length() > 0.05, "class {c} {}", p.name);
                }
            }
            // rolling right: right aileron up, left one down
            assert!(edge_moves(c, "ail_r", 1.0, 0.0, 0.0).y > 0.005);
            assert!(edge_moves(c, "ail_l", 1.0, 0.0, 0.0).y < -0.005);
        }
        for side in ["ail_l", "ail_r"] {
            assert!(edge_moves(9, side, 0.0, 1.0, 0.0).y < -0.005);
            assert!(edge_moves(11, side, 0.0, 1.0, 0.0).length() < 1e-6);
        }
        for c in [11, 12] {
            assert!(edge_moves(c, "elev", 0.0, 1.0, 0.0).y < -0.005);
            assert!(edge_moves(c, "rud", 0.0, 0.0, 1.0).x > 0.005);
        }
        for side in ["elev_l", "elev_r"] {
            assert!(edge_moves(10, side, 0.0, 1.0, 0.0).y < -0.004);
            assert!(edge_moves(10, side, 0.0, 0.0, 1.0).x > 0.004);
        }
    }

    #[test]
    fn meshes_are_complete() {
        let b = DroneBuild::default();
        for (c, _) in WINGS {
            let moving = neutral(c, b);
            assert_eq!(moving.len(), if c == 9 { 2 } else { 4 });
            // every surface is drawn exactly once: with the body or on its own
            let (whole, fixed) = (body_mesh(c, b, 25.0).unwrap(), fixed_mesh(c, b, 25.0).unwrap());
            assert_eq!(whole.indices.len(), fixed.indices.len() + moving.iter().map(|m| m.1.indices.len()).sum::<usize>());
            let rest = [whole, fixed, props_mesh(c, 0.4, 0.0, b).unwrap(), far_body_mesh(c, b, 0.0).unwrap()];
            for m in rest.into_iter().chain(moving.into_iter().map(|m| m.1)) {
                assert!(m.indices.len() > 300 && m.vertices.len() < u16::MAX as usize);
                assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
                assert!(m.vertices.iter().all(|v| v.position.is_finite()));
            }
        }
    }
}
