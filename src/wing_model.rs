//! Moving surfaces and sizes of the fixed-wing models (`tools/cad/fixed_wings.py`).
use super::airframe::{model, Mat, Model};
use super::*;

/// Most a control surface turns, in radians.
const THROW: f32 = 25.0 * std::f32::consts::PI / 180.0;

/// The coarse version of an aircraft for other players' machines.
pub fn far_model(class: usize) -> Option<&'static Model> {
    static MODELS: std::sync::OnceLock<Vec<Option<Model>>> = std::sync::OnceLock::new();
    let bytes = |c| -> Option<&'static [u8]> {
        match c {
            9 => Some(include_bytes!("../assets/models/flying_wing_far.baf")),
            10 => Some(include_bytes!("../assets/models/pylon_racer_far.baf")),
            11 => Some(include_bytes!("../assets/models/explorer_glider_far.baf")),
            12 => Some(include_bytes!("../assets/models/twin_bush_far.baf")),
            _ => None,
        }
    };
    MODELS.get_or_init(|| (0..DRONE_SPECS.len()).map(|c| bytes(c).and_then(Model::parse)).collect()).get(class)?.as_ref()
}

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

/// Collects model parts into one mesh, lit from above and slightly ahead.
/// Vertices carry their normal for shaders that light them again.
struct Shaded {
    build: DroneBuild,
    mesh: Mesh,
}

impl Shaded {
    fn new(build: DroneBuild) -> Self {
        Shaded { build: build.clamped(), mesh: Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None } }
    }

    fn add(&mut self, p: &airframe::Part, at: Mat4) {
        let c = p.mat.color(self.build);
        let base = self.mesh.vertices.len();
        if base + p.pos.len() > u16::MAX as usize {
            return;
        }
        let light = vec3(0.35, 0.85, -0.39);
        for (v, n) in p.pos.iter().zip(&p.normal) {
            let n = at.transform_vector3(*n);
            let k = if p.mat == Mat::Led { 1.0 } else { 0.50 + 0.12 * n.y + 0.40 * n.dot(light).max(0.0) };
            let mut vert = Vertex::new2(at.transform_point3(*v), vec2(0.5, 0.5), Color::new((c[0] * k).min(1.0), (c[1] * k).min(1.0), (c[2] * k).min(1.0), 1.0));
            vert.normal = n.extend(0.0);
            self.mesh.vertices.push(vert);
        }
        self.mesh.indices.extend(p.tris.iter().map(|t| t + base as u16));
    }
}

fn surfaces_of(m: &Model, class: usize, build: DroneBuild, ail: f32, elev: f32, rud: f32) -> Mesh {
    let mut s = Shaded::new(build);
    for p in &m.parts {
        if let Some(a) = deflection(class, &p.name, ail, elev, rud) {
            let turn = Mat4::from_translation(p.pivot) * Mat4::from_axis_angle(p.axis.normalize_or(Vec3::X), a) * Mat4::from_translation(-p.pivot);
            s.add(p, turn);
        }
    }
    s.mesh
}

/// The control surfaces alone, turned by the given deflections (-1..1, see
/// `deflection`). None for multirotors.
pub fn surfaces(class: usize, build: DroneBuild, ail: f32, elev: f32, rud: f32) -> Option<Mesh> {
    is_wing(class).then(|| model(class))?.map(|m| surfaces_of(m, class, build, ail, elev, rud))
}

/// Everything that stands still: body, the chosen camera, the flight camera.
pub fn body(class: usize, build: DroneBuild, cam_tilt_deg: f32) -> Option<Mesh> {
    is_wing(class).then(|| model(class))?.map(|m| body_of(m, build, cam_tilt_deg))
}

/// Body, surfaces in neutral and all, of the coarse model.
pub fn far(class: usize, build: DroneBuild) -> Option<Mesh> {
    let m = far_model(class)?;
    let mut mesh = body_of(m, build, 0.0);
    let s = surfaces_of(m, class, build, 0.0, 0.0, 0.0);
    let base = mesh.vertices.len() as u16;
    mesh.vertices.extend(s.vertices);
    mesh.indices.extend(s.indices.iter().map(|i| i + base));
    Some(mesh)
}

fn body_of(m: &Model, build: DroneBuild, cam_tilt_deg: f32) -> Mesh {
    let mut s = Shaded::new(build);
    let cam = ["cam0", "cam1", "cam2"][s.build.cam_mount];
    for p in &m.parts {
        let tilt = match p.name.as_str() {
            "body" => 0.0,
            "fpv" => cam_tilt_deg,
            n if n == cam => cam_tilt_deg * 0.85,
            _ => continue,
        };
        let turn = Mat4::from_translation(p.pivot) * Mat4::from_rotation_x(tilt.to_radians()) * Mat4::from_translation(-p.pivot);
        s.add(p, turn);
    }
    s.mesh
}

/// All propellers standing still at an angle.
pub fn props(class: usize, build: DroneBuild, spin: f32) -> Option<Mesh> {
    let m = is_wing(class).then(|| model(class))??;
    let mut s = Shaded::new(build);
    let name = ["prop3", "prop2", "prop4"][s.build.prop_style];
    for (k, hub) in m.parts.iter().filter(|p| p.name == "hub").enumerate() {
        let turn = Quat::from_rotation_arc(Vec3::Y, hub.axis.normalize_or(Vec3::Y)) * Quat::from_rotation_y(spin + k as f32);
        for p in m.parts.iter().filter(|p| p.name == name) {
            s.add(p, Mat4::from_rotation_translation(turn, hub.pivot));
        }
    }
    Some(s.mesh)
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
        assert!(half_size(5).is_none() && surfaces(5, DroneBuild::default(), 0.0, 0.0, 0.0).is_none());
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
            for m in [body(c, b, 25.0), surfaces(c, b, 0.3, -0.5, 1.0), props(c, b, 0.4), far(c, b)] {
                let m = m.unwrap();
                assert!(m.indices.len() > 300 && m.vertices.len() < u16::MAX as usize);
                assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
                assert!(m.vertices.iter().all(|v| v.position.is_finite()));
            }
        }
    }
}
