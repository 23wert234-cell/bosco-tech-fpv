//! Aircraft models made with the CAD scripts in `tools/cad`.
//!
//! A `.baf` file (a PNG holding bytes, see `pack` in `tools/cad/baf.py`) is a
//! list of parts in body space (metres, real size, X right, Y up, -Z nose). A part's name says when it is drawn:
//!   `body`                always
//!   `frame0`..`frame3`    for that `frame_style` (multirotors)
//!   `batt0`..`batt3`      for that `batt_spec`
//!   `cam0`..`cam2`        for that `cam_mount`; tilted about its pivot
//!   `fpv`                 the flight camera; tilted about its pivot
//!   `prop2` `prop3` `prop4`  one propeller around its pivot, by blade
//!                         count; `hub` parts say where propellers go
//!   `hub`                 pivot, axis and radius of one propeller, no
//!                         triangles; `hub0`..`hub3` for one `frame_style`
//!   `ail_l` `ail_r` `elev` `rud`  control surfaces, turned about pivot/axis;
//!                         a positive angle moves the trailing edge down, for
//!                         `rud` to the right
//!   `elev_l` `elev_r`     the two halves of a V-tail, doing both jobs
//!   `motor` `motor0`..`motor3`  drawn at every hub (of that `frame_style`):
//!                         the pivot goes to the hub, +Z points away from the
//!                         body (motors, arms, propeller guards)
//!   `mount0`..`mount2`    like `cam0`..`cam2`, but not tilted
//!   `batt_at0`..`batt_at3`, `cam_at…`, `fpv_at…`  where the battery and the
//!                         cameras sit on each `frame_style`: pivot, up axis
//!                         and scale (radius); without one they stay in place
//! Several digits mean several variants: `frame03` is drawn for 0 and 3.
//! Anything after a `.` is ignored, so `body.canopy` is a body part; one
//! part has one material, so most names appear more than once.
use super::*;

/// Colours a part can have; the order is the number in the file and in
/// `MATERIALS` of `tools/cad/baf.py`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Mat {
    Frame,
    Plate,
    Accent,
    Led,
    Bell,
    Copper,
    Pcb,
    Rubber,
    Lens,
    Steel,
    Prop,
    Battery,
    White,
    Foam,
    Yellow,
    Glass,
}
const MATS: [Mat; 16] = [
    Mat::Frame, Mat::Plate, Mat::Accent, Mat::Led, Mat::Bell, Mat::Copper, Mat::Pcb, Mat::Rubber,
    Mat::Lens, Mat::Steel, Mat::Prop, Mat::Battery, Mat::White, Mat::Foam, Mat::Yellow, Mat::Glass,
];

impl Mat {
    pub fn color(self, b: DroneBuild) -> [f32; 3] {
        let f = FRAME_COLORS[b.frame_col];
        match self {
            Mat::Frame => f,
            Mat::Plate => [f[0] + 0.08, f[1] + 0.09, f[2] + 0.10],
            Mat::Accent => ACCENT_COLORS[b.accent_col],
            Mat::Led => LED_COLORS[b.led_col],
            Mat::Bell => [[0.52, 0.55, 0.60], [0.72, 0.74, 0.78], [0.22, 0.23, 0.26]][b.motor_kv],
            Mat::Copper => [0.78, 0.44, 0.16],
            Mat::Pcb => [0.08, 0.24, 0.16],
            Mat::Rubber => [0.07, 0.07, 0.08],
            Mat::Lens => [0.05, 0.14, 0.24],
            Mat::Steel => [0.66, 0.68, 0.71],
            Mat::Prop => [PROP_COLORS[b.prop_col][0], PROP_COLORS[b.prop_col][1], PROP_COLORS[b.prop_col][2]],
            Mat::Battery => [0.13, 0.14, 0.17],
            Mat::White => [0.92, 0.92, 0.94],
            Mat::Foam => [0.88, 0.89, 0.90],
            Mat::Yellow => [0.95, 0.78, 0.12],
            Mat::Glass => [0.10, 0.12, 0.15],
        }
    }
}

#[derive(Clone)]
pub struct Part {
    /// name without the `.` suffix
    pub name: String,
    pub mat: Mat,
    pub pivot: Vec3,
    pub axis: Vec3,
    pub radius: f32,
    pub pos: Vec<Vec3>,
    pub normal: Vec<Vec3>,
    pub tris: Vec<u16>,
}

pub struct Model {
    pub parts: Vec<Part>,
}

impl Model {
    fn parse(file: &[u8]) -> Option<Model> {
        let b = Image::from_file_with_format(file, Some(ImageFormat::Png)).ok()?.bytes;
        let u = |at: usize| b.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]));
        let f = |at: usize| u(at).map(f32::from_bits);
        let v3 = |at: usize| Some(vec3(f(at)?, f(at + 4)?, f(at + 8)?));
        let heads: Vec<usize> = (0..u(0)? as usize).map(|i| 4 + i * 64).collect();
        // (vertices, triangle indices) of each part
        let sizes = heads.iter().map(|h| Some((u(h + 56)? as usize, u(h + 60)? as usize * 3))).collect::<Option<Vec<_>>>()?;
        let (nv, nt) = sizes.iter().fold((0, 0), |(v, t), s| (v + s.0, t + s.1));
        // then every byte of a vertex and of an index difference has its own column
        let verts = b.get(4 + heads.len() * 64..)?;
        let (verts, tris) = (verts.get(..nv * 15)?, verts.get(nv * 15..nv * 15 + nt * 2)?);
        let (mut v, mut t, mut last) = (0, 0, 0u16);
        let mut parts = Vec::with_capacity(heads.len());
        for (h, (pv, pt)) in heads.into_iter().zip(sizes) {
            let name = std::str::from_utf8(&b[h..h + 24]).ok()?.trim_end_matches('\0').split('.').next()?.to_string();
            let at = |i: usize, k: usize| verts[k * nv + i];
            let pos = (v..v + pv).map(|i| Vec3::from([0, 4, 8].map(|k| f32::from_le_bytes([at(i, k), at(i, k + 1), at(i, k + 2), at(i, k + 3)])))).collect();
            let normal = (v..v + pv).map(|i| Vec3::from([12, 13, 14].map(|k| at(i, k) as i8 as f32)).normalize_or_zero()).collect();
            let idx: Vec<u16> = (t..t + pt)
                .map(|i| {
                    let z = u16::from_le_bytes([tris[i], tris[nt + i]]);
                    last = last.wrapping_add(z >> 1 ^ (z & 1).wrapping_neg());
                    last
                })
                .collect();
            if idx.iter().any(|&i| i as usize >= pv) {
                return None;
            }
            parts.push(Part { name, mat: *MATS.get(u(h + 24)? as usize)?, pivot: v3(h + 28)?, axis: v3(h + 40)?, radius: f(h + 52)?, pos, normal, tris: idx });
            (v, t) = (v + pv, t + pt);
        }
        Some(Model { parts })
    }
}

#[cfg(not(target_arch = "wasm32"))]
macro_rules! baf {
    ($($full:literal $coarse:literal,)*) => {
        [$([include_bytes!(concat!("../assets/models/", $full, ".baf")) as &[u8], include_bytes!(concat!("../assets/models/", $coarse, ".baf"))],)*]
    };
}
/// The page brings the full models itself (web/pack.py): the one in use before
/// the game starts, the others while it runs. Here it is their address.
#[cfg(target_arch = "wasm32")]
macro_rules! baf {
    ($($full:literal $coarse:literal,)*) => {
        [$([concat!("assets/models/", $full, ".baf").as_bytes(), include_bytes!(concat!("../assets/models/", $coarse, ".baf")) as &[u8]],)*]
    };
}
/// The CAD model of each class of `DRONE_SPECS`, and a coarse one for other
/// players' aircraft.
static FILES: [[&[u8]; 2]; DRONE_SPECS.len()] = baf![
    "whoop65" "whoop65_lo",
    "whoop75" "whoop75_lo",
    "toothpick2" "toothpick2_lo",
    "cinewhoop25" "cinewhoop25_lo",
    "micro3" "micro3_lo",
    "freestyle5" "freestyle5_lo",
    "classic5" "classic5_lo",
    "longrange7" "longrange7_lo",
    "xclass" "xclass_lo",
    "flying_wing" "flying_wing_far",
    "pylon_racer" "pylon_racer_far",
    "explorer_glider" "explorer_glider_far",
    "twin_bush" "twin_bush_far",
    "trainer" "trainer_far",
    "whoop85" "whoop85_lo",
    "cinewhoop35" "cinewhoop35_lo",
    "freestyle4" "freestyle4_lo",
    "longrange6" "longrange6_lo",
    "longrange8" "longrange8_lo",
    "cinelifter10" "cinelifter10_lo",
    "ultra3" "ultra3_lo",
    "ultra35" "ultra35_lo",
    "ultra4" "ultra4_lo",
    "ultra5" "ultra5_lo",
];

/// Parsed the first time an aircraft is seen.
fn parsed(class: usize, coarse: bool) -> Option<&'static Model> {
    static MODELS: [[std::sync::OnceLock<Option<Model>>; 2]; DRONE_SPECS.len()] = [const { [const { std::sync::OnceLock::new() }; 2] }; DRONE_SPECS.len()];
    MODELS.get(class)?[coarse as usize].get_or_init(|| read(FILES[class][coarse as usize], coarse)).as_ref()
}

#[cfg(not(target_arch = "wasm32"))]
fn read(file: &[u8], _coarse: bool) -> Option<Model> {
    Model::parse(file)
}
#[cfg(target_arch = "wasm32")]
fn read(file: &[u8], coarse: bool) -> Option<Model> {
    if coarse { Model::parse(file) } else { Model::parse(&crate::platform::std::fs::read(std::str::from_utf8(file).ok()?).ok()?) }
}

/// None draws the built-in procedural airframe.
pub fn model(class: usize) -> Option<&'static Model> {
    let full = parsed(class, false);
    // (the line broke before it came)
    if cfg!(target_arch = "wasm32") && full.is_none() { parsed(class, true) } else { full }
}

pub fn coarse_model(class: usize) -> Option<&'static Model> {
    parsed(class, true)
}

impl Mat {
    /// Strength of the highlight.
    fn gloss(self) -> f32 {
        match self {
            Mat::Lens => 0.9,
            Mat::Glass => 0.7,
            Mat::Bell | Mat::Steel => 0.55,
            Mat::Copper => 0.3,
            Mat::Prop => 0.2,
            Mat::Pcb | Mat::Yellow => 0.15,
            Mat::Plate | Mat::Battery | Mat::White => 0.12,
            Mat::Frame | Mat::Accent => 0.10,
            Mat::Rubber => 0.06,
            Mat::Foam => 0.03,
            Mat::Led => 0.0,
        }
    }
}

/// `frame03` with base `frame` is a part of variants 0 and 3.
fn is_variant(name: &str, base: &str, v: usize) -> bool {
    name.strip_prefix(base).is_some_and(|d| !d.is_empty() && d.bytes().all(|c| c.is_ascii_digit()) && d.bytes().any(|c| c == b'0' + v as u8))
}

impl Model {
    /// Where the propellers of this build go.
    pub fn hubs(&self, build: DroneBuild) -> impl Iterator<Item = &Part> {
        let style = build.clamped().frame_style;
        self.parts.iter().filter(move |p| p.name == "hub" || is_variant(&p.name, "hub", style))
    }

    /// Triangles of everything but the propellers: position, normal, material.
    fn assemble(&self, build: DroneBuild, cam_tilt_deg: f32) -> (Vec<(Vec3, Vec3, Mat)>, Vec<u16>) {
        let b = build.clamped();
        let (mut vs, mut is) = (Vec::new(), Vec::new());
        let mut put = |p: &Part, at: &dyn Fn(Vec3) -> Vec3, turn: Quat| {
            // a Mesh has 16-bit indices
            if vs.len() + p.pos.len() > u16::MAX as usize {
                return;
            }
            let base = vs.len() as u16;
            vs.extend(p.pos.iter().zip(&p.normal).map(|(&v, &n)| (at(v), turn * n, p.mat)));
            is.extend(p.tris.iter().map(|t| t + base));
        };
        for p in self.parts.iter().filter(|p| !p.tris.is_empty()) {
            let n = p.name.as_str();
            if n == "motor" || is_variant(n, "motor", b.frame_style) {
                for h in self.hubs(b) {
                    let turn = if h.axis.y > 0.99 { Quat::from_rotation_y(h.pivot.x.atan2(h.pivot.z)) } else { Quat::from_rotation_arc(Vec3::Y, h.axis) };
                    put(p, &|v| h.pivot + turn * (v - p.pivot), turn);
                }
                continue;
            }
            let (seat, tilt) = match n {
                "fpv" => ("fpv_at", cam_tilt_deg),
                _ if is_variant(n, "cam", b.cam_mount) => ("cam_at", cam_tilt_deg * 0.85),
                _ if is_variant(n, "mount", b.cam_mount) => ("cam_at", 0.0),
                _ if is_variant(n, "batt", b.batt_spec) => ("batt_at", 0.0),
                "body" | "ail_l" | "ail_r" | "elev" | "elev_l" | "elev_r" | "rud" => ("", 0.0),
                _ if is_variant(n, "frame", b.frame_style) => ("", 0.0),
                _ => continue,
            };
            let tilt = Quat::from_rotation_x(tilt.to_radians());
            match self.parts.iter().find(|s| is_variant(&s.name, seat, b.frame_style)) {
                Some(s) => {
                    // a battery slung under the frame hangs from its seat
                    let turn = if s.axis.y < 0.0 { Quat::from_rotation_z(std::f32::consts::PI) } else { Quat::IDENTITY };
                    let k = if s.radius > 0.0 { s.radius } else { 1.0 };
                    put(p, &|v| s.pivot + turn * (p.pivot + tilt * (v - p.pivot)) * k, turn * tilt);
                }
                None => put(p, &|v| p.pivot + tilt * (v - p.pivot), tilt),
            }
        }
        (vs, is)
    }
}

/// How open to the sky every vertex is (1 = nothing near it): short rays
/// through a grid of the cells that the triangles touch.
fn ambient_occlusion(vs: &[(Vec3, Vec3, Mat)], is: &[u16]) -> Vec<f32> {
    let (lo, hi) = vs.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| (lo.min(v.0), hi.max(v.0)));
    let cell = (hi - lo).max_element().max(1e-6) / 88.0;
    let dim = ((hi - lo) / cell).ceil().as_ivec3() + IVec3::splat(3);
    let to_grid = |p: Vec3| (p - lo) / cell + 1.0;
    let index = |p: Vec3| {
        let c = p.as_ivec3();
        (p.cmpge(Vec3::ZERO).all() && c.cmplt(dim).all()).then(|| ((c.z * dim.y + c.y) * dim.x + c.x) as usize)
    };
    let mut grid = vec![false; (dim.x * dim.y * dim.z) as usize];
    for t in is.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| to_grid(vs[i as usize].0));
        let n = ((b - a).length().max((c - a).length()) * 1.4).ceil().clamp(1.0, 125.0);
        for i in 0..=n as u32 {
            for j in 0..=(n as u32 - i) {
                if let Some(g) = index(a + (b - a) * (i as f32 / n) + (c - a) * (j as f32 / n)) {
                    grid[g] = true;
                }
            }
        }
    }
    const DIRS: usize = 24;
    let dirs: [Vec3; DIRS] = std::array::from_fn(|i| {
        let y = 1.0 - (2 * i + 1) as f32 / DIRS as f32;
        let (s, c) = (i as f32 * 2.399963).sin_cos();
        Vec3::new(c * (1.0 - y * y).sqrt(), y, s * (1.0 - y * y).sqrt())
    });
    vs.iter()
        .map(|&(p, n, _)| {
            let (p, mut hidden, mut all) = (to_grid(p), 0.0, 1e-6);
            for d in dirs {
                let w = n.dot(d);
                if w <= 0.0 {
                    continue;
                }
                all += w;
                // the ray starts off the surface so a wall does not hide itself
                let near = [2.0, 3.0, 4.2, 6.0, 8.5, 12.0].into_iter().find(|s| index(p + (d + n * 0.35) * *s).is_some_and(|g| grid[g]));
                hidden += near.map_or(0.0, |s| w * (1.0 - s / 15.0));
            }
            1.0 - hidden / all
        })
        .collect()
}

/// Light on a surface in body space: sky and ground, a key light from the
/// upper left, and its highlight.
pub fn shade(col: [f32; 3], mat: Mat, n: Vec3, ao: f32, alpha: f32) -> Color {
    if mat == Mat::Led {
        return Color::new(col[0], col[1], col[2], alpha);
    }
    const KEY: Vec3 = Vec3::new(-0.4495, 0.7991, -0.3996);
    const HALF: Vec3 = Vec3::new(-0.3580, 0.9111, 0.2045); // between the key light and an eye behind and above
    let sky = Vec3::new(0.34, 0.32, 0.30).lerp(Vec3::new(0.62, 0.66, 0.72), 0.5 + 0.5 * n.y);
    let light = sky * ao + Vec3::new(0.62, 0.59, 0.54) * n.dot(KEY).max(0.0) * (0.35 + 0.65 * ao);
    let gloss = mat.gloss();
    let shine = (n.dot(HALF).max(0.0).powi(24) * gloss + (1.0 - n.y.abs()) * 0.05 * (0.4 + gloss)) * ao;
    let c = Vec3::from(col) * light + shine;
    Color::new(c.x.min(1.0), c.y.min(1.0), c.z.min(1.0), alpha)
}

fn build_body(m: &Model, class: usize, build: DroneBuild, cam_tilt_deg: f32) -> Mesh {
    let (vs, indices) = m.assemble(build, cam_tilt_deg);
    let ao = ambient_occlusion(&vs, &indices);
    // drawing multiplies by vis_scale; the models are in real size
    let k = 1.0 / DRONE_SPECS[class].vis_scale;
    let vertices = vs.iter().zip(ao).map(|(&(p, n, mat), ao)| Vertex::new2(p * k, vec2(0.5, 0.5), shade(mat.color(build.clamped()), mat, n, ao, 1.0))).collect();
    Mesh { vertices, indices, texture: None }
}

/// The aircraft without propellers, for drawing scaled by `vis_scale`.
pub fn body_mesh(class: usize, build: DroneBuild, cam_tilt_deg: f32) -> Option<Mesh> {
    Some(build_body(model(class)?, class, build, cam_tilt_deg))
}

/// `body_mesh` without a wing's control surfaces, which `wing_model::Surfaces`
/// draws.
pub fn fixed_mesh(class: usize, build: DroneBuild, cam_tilt_deg: f32) -> Option<Mesh> {
    let m = model(class)?;
    if !is_wing(class) {
        return body_mesh(class, build, cam_tilt_deg);
    }
    let still = |p: &&Part| super::wing_model::deflection(class, &p.name, 0.0, 0.0, 0.0).is_none();
    Some(build_body(&Model { parts: m.parts.iter().filter(still).cloned().collect() }, class, build, cam_tilt_deg))
}

/// `body_mesh` with few triangles, for other players' aircraft.
pub fn far_body_mesh(class: usize, build: DroneBuild, cam_tilt_deg: f32) -> Option<Mesh> {
    Some(build_body(coarse_model(class)?, class, build, cam_tilt_deg))
}

/// The propellers at their spin angle; from 20% to 40% rpm the blades fade
/// into a translucent disc, the motion blur of a real propeller.
pub fn props_mesh(class: usize, spin: f32, rpm_frac: f32, build: DroneBuild) -> Option<Mesh> {
    build_model_props(model(class)?, class, spin, rpm_frac, build)
}

pub fn far_props_mesh(class: usize, spin: f32, rpm_frac: f32, build: DroneBuild) -> Option<Mesh> {
    build_model_props(coarse_model(class)?, class, spin, rpm_frac, build)
}

fn build_model_props(m: &Model, class: usize, spin: f32, rpm_frac: f32, build: DroneBuild) -> Option<Mesh> {
    let b = build.clamped();
    let blades = [3, 2, 4][b.prop_style];
    let name = ["prop3", "prop2", "prop4"][b.prop_style];
    // models may come with fewer kinds of propeller
    let prop = m.parts.iter().find(|p| p.name == name).or_else(|| m.parts.iter().find(|p| p.name.starts_with("prop")))?;
    let k = 1.0 / DRONE_SPECS[class].vis_scale;
    let blur = ((rpm_frac - 0.2) / 0.2).clamp(0.0, 1.0);
    let c = PROP_COLORS[b.prop_col];
    let alpha = (c[3] * (1.0 - 0.72 * blur)).max(0.18);
    let (mut vs, mut is) = (Vec::new(), Vec::new());
    for (i, h) in m.hubs(b).enumerate() {
        // Neighbours turn against each other and are each other's mirror
        // image, half a blade apart: so they mesh where their discs overlap.
        let hand = if i % 2 == 0 { -1.0 } else { 1.0 };
        let angle = hand * (spin + (i / 2) as f32 * 0.7) + if i % 2 == 0 { std::f32::consts::PI / blades as f32 } else { 0.0 };
        let axis = Quat::from_rotation_arc(Vec3::Y, h.axis.try_normalize().unwrap_or(Vec3::Y));
        let turn = Mat3::from_quat(axis * Quat::from_rotation_y(angle)) * Mat3::from_diagonal(Vec3::new(hand, 1.0, 1.0));
        let size = if prop.radius > 0.0 { h.radius / prop.radius } else { 1.0 };
        let base = vs.len() as u16;
        vs.extend(prop.pos.iter().zip(&prop.normal).map(|(&v, &n)| {
            Vertex::new2((h.pivot + turn * ((v - prop.pivot) * size)) * k, vec2(0.5, 0.5), shade([c[0], c[1], c[2]], prop.mat, turn * n, 1.0, alpha))
        }));
        is.extend(prop.tris.iter().map(|t| t + base));
        if blur > 0.0 {
            const SEG: u16 = 16;
            let base = vs.len() as u16;
            let disc = |a: f32| Color::new(c[0] * 0.65 + 0.25, c[1] * 0.65 + 0.25, c[2] * 0.65 + 0.25, a * blur);
            vs.push(Vertex::new2(h.pivot * k, vec2(0.5, 0.5), disc(0.34)));
            for j in 0..SEG {
                let (s, c) = (j as f32 / SEG as f32 * std::f32::consts::TAU).sin_cos();
                let d = axis * Vec3::new(c, 0.0, s) * h.radius;
                vs.push(Vertex::new2((h.pivot + d * 0.8) * k, vec2(0.5, 0.5), disc(0.30)));
                vs.push(Vertex::new2((h.pivot + d) * k, vec2(0.5, 0.5), disc(0.16)));
            }
            for j in 0..SEG {
                let (p, q) = (base + 1 + 2 * j, base + 1 + 2 * ((j + 1) % SEG));
                is.extend_from_slice(&[base, p, q, p, p + 1, q + 1, p, q + 1, q]);
            }
        }
    }
    Some(Mesh { vertices: vs, indices: is, texture: None })
}

/// For the preview turntable: the scale at which this aircraft fills the
/// picture (bigger classes a little more), and how far it reaches down.
pub fn preview_fit(class: usize, body: &Mesh) -> (f32, f32) {
    let (r, low) = body.vertices.iter().fold((QUAD_ARM + PROP_R, -0.02f32), |(r, low), v| (r.max(v.position.x.hypot(v.position.z)), low.min(v.position.y)));
    let scale = 0.175 / r * (0.92 + 0.11 * DRONE_SPECS[class].vis_scale.min(1.85));
    (scale, low * scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn multirotors() -> impl Iterator<Item = (usize, &'static Model, &'static Model)> {
        QUADS.into_iter().map(|c| (c, model(c).expect("model parses"), coarse_model(c).expect("coarse model parses")))
    }

    #[test]
    fn multirotor_models_have_every_variant() {
        for (c, fine, coarse) in multirotors() {
            for m in [fine, coarse] {
                let has = |base: &str, v: usize| m.parts.iter().any(|p| !p.tris.is_empty() && (is_variant(&p.name, base, v)));
                for (base, n) in [("frame", 4), ("batt", 4), ("cam", 3), ("motor", 4)] {
                    for v in 0..n {
                        assert!(has(base, v), "class {c}: no {base}{v}");
                    }
                }
                for name in ["body", "fpv", "motor", "prop2", "prop3", "prop4"] {
                    assert!(m.parts.iter().any(|p| p.name == name && !p.tris.is_empty()), "class {c}: no {name}");
                }
                for p in &m.parts {
                    assert!(p.pos.iter().chain(&p.normal).all(|v| v.is_finite()), "class {c}: bad vertex in {}", p.name);
                }
            }
        }
    }

    #[test]
    fn multirotor_hubs_match_the_hitboxes() {
        for (c, fine, coarse) in multirotors() {
            let s = DRONE_SPECS[c].vis_scale;
            for (m, style) in [fine, coarse].into_iter().flat_map(|m| (0..4).map(move |f| (m, f))) {
                let hubs: Vec<&Part> = m.hubs(DroneBuild { frame_style: style, ..Default::default() }).collect();
                assert_eq!(hubs.len(), 4);
                let (arm, r) = if style == 2 { (QUAD_ARM * 0.90, PROP_R * 0.92) } else { (QUAD_ARM, PROP_R) };
                for (h, a) in hubs.iter().zip(motor_angles(style)) {
                    let want = Vec3::new(a.sin() * arm, 0.031, a.cos() * arm) * s;
                    assert!((h.pivot - want).length() < 1e-5, "class {c} style {style}: {:?} is not {want:?}", h.pivot);
                    assert!((h.radius - r * s).abs() < 1e-5 && h.axis == Vec3::Y);
                }
            }
        }
    }

    #[test]
    fn multirotor_triangle_budgets() {
        for (c, ..) in multirotors() {
            for i in 0..4 {
                let b = DroneBuild { frame_style: i, batt_spec: i, prop_style: i.min(2), ..Default::default() };
                let body = body_mesh(c, b, 25.0).unwrap();
                let far = far_body_mesh(c, b, 25.0).unwrap();
                let (n, f) = (body.indices.len() / 3, far.indices.len() / 3);
                assert!((12_000..=25_000).contains(&n), "class {c} style {i}: {n} triangles");
                assert!((800..=2_700).contains(&f), "class {c} style {i}: {f} coarse triangles");
                assert!(body.vertices.iter().all(|v| v.color[3] == 255));
                // still and blurred
                for rpm in [0.0, 1.0] {
                    assert!(props_mesh(c, 1.0, rpm, b).unwrap().indices.len() / 3 < 1_500);
                    assert!(far_props_mesh(c, 1.0, rpm, b).unwrap().indices.len() / 3 < 700);
                }
            }
        }
    }

    #[test]
    fn every_option_changes_the_model() {
        let look = |c, b, tilt| {
            let m = body_mesh(c, b, tilt).unwrap();
            m.vertices.iter().map(|v| (v.position.to_array().map(f32::to_bits), v.color)).collect::<Vec<_>>()
        };
        let d = DroneBuild::default();
        for (c, ..) in multirotors() {
            let base = look(c, d, 25.0);
            for (what, b) in [
                ("deadcat", DroneBuild { frame_style: 1, ..d }),
                ("cinewhoop", DroneBuild { frame_style: 2, ..d }),
                ("race pod", DroneBuild { frame_style: 3, ..d }),
                ("frame colour", DroneBuild { frame_col: 2, ..d }),
                ("accent colour", DroneBuild { accent_col: 1, ..d }),
                ("lights", DroneBuild { led_col: 1, ..d }),
                ("naked camera", DroneBuild { cam_mount: 1, ..d }),
                ("no camera", DroneBuild { cam_mount: 2, ..d }),
                ("motor", DroneBuild { motor_kv: 0, ..d }),
                ("battery 0", DroneBuild { batt_spec: 0, ..d }),
                ("battery 2", DroneBuild { batt_spec: 2, ..d }),
                ("battery 3", DroneBuild { batt_spec: 3, ..d }),
            ] {
                assert!(look(c, b, 25.0) != base, "class {c}: {what} looks the same");
            }
            assert!(look(c, d, 45.0) != base, "class {c}: camera tilt looks the same");
            let props = |style, col| props_mesh(c, 0.0, 0.0, DroneBuild { prop_style: style, prop_col: col, ..d }).unwrap();
            assert!(props(1, 0).vertices.len() < props(0, 0).vertices.len() && props(0, 0).vertices.len() < props(2, 0).vertices.len());
            assert!(props(0, 0).vertices[0].color != props(0, 1).vertices[0].color);
        }
    }

    #[test]
    fn props_stay_in_their_discs_and_mesh_on_the_deadcat() {
        for (c, ..) in multirotors() {
            for style in 0..4 {
                for prop_style in 0..3 {
                    let b = DroneBuild { frame_style: style, prop_style, ..Default::default() };
                    let r = if style == 2 { PROP_R * 0.92 } else { PROP_R };
                    let arm = if style == 2 { QUAD_ARM * 0.90 } else { QUAD_ARM };
                    let hubs = motor_angles(style).map(|a| Vec3::new(a.sin() * arm, 0.031, a.cos() * arm));
                    for step in 0..12 {
                        let m = props_mesh(c, step as f32 * 0.13, 0.0, b).unwrap();
                        let n = m.vertices.len() / 4;
                        for (i, v) in m.vertices.iter().enumerate() {
                            let d = v.position - hubs[i / n];
                            assert!(d.x.hypot(d.z) < r * 1.04 && d.y.abs() < 0.009, "class {c} style {style}: blade at {d:?}");
                        }
                        // nearest corners of the two rear propellers
                        if style == 1 {
                            let near = m.vertices[2 * n..3 * n].iter().flat_map(|a| m.vertices[3 * n..].iter().map(|b| (a.position - b.position).length()));
                            assert!(near.fold(f32::MAX, f32::min) > 0.004, "class {c}: rear propellers touch");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn propellers_follow_any_hub_axis() {
        let part = |name: &str, pivot, axis, pos: Vec<Vec3>, tris| Part { name: name.into(), mat: Mat::Prop, pivot, axis, radius: 0.1, normal: vec![Vec3::Y; pos.len()], pos, tris };
        let blade = vec![Vec3::ZERO, Vec3::new(0.1, 0.0, 0.0), Vec3::new(0.05, 0.0, 0.01)];
        for axis in [Vec3::Z, Vec3::NEG_Z, Vec3::Y, Vec3::NEG_Y, Vec3::X] {
            // one and three hubs, on a class drawn at scale 1
            for n in [1, 3] {
                let hub = |i| Vec3::new(i as f32 * 0.4, 0.05, 0.3);
                let mut parts = vec![part("prop2", Vec3::ZERO, Vec3::Y, blade.clone(), vec![0, 1, 2])];
                parts.extend((0..n).map(|i| part("hub", hub(i), axis, vec![], vec![])));
                let b = DroneBuild { prop_style: 1, ..Default::default() };
                let m = build_model_props(&Model { parts }, FIRST_WING, 0.7, 1.0, b).unwrap();
                let each = m.vertices.len() / n;
                for (i, v) in m.vertices.iter().enumerate() {
                    let d = v.position - hub(i / each);
                    assert!(d.dot(axis).abs() < 1e-5 && d.length() < 0.1001, "axis {axis}: {d:?} is out of the disc");
                }
            }
        }
    }

    #[test]
    fn preview_shows_the_whole_aircraft() {
        for (c, ..) in multirotors() {
            let (scale, low) = preview_fit(c, &body_mesh(c, DroneBuild::default(), 25.0).unwrap());
            assert!((0.12..0.21).contains(&(scale * (QUAD_ARM + PROP_R))) && (-0.12..0.0).contains(&low), "class {c}: {scale} {low}");
        }
    }
}
