//! Aircraft models made with the CAD scripts in `tools/cad`.
//!
//! A `.baf` file is a list of parts in body space (metres, real size,
//! X right, Y up, -Z nose). A part's name says when it is drawn:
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
    pub fn parse(b: &[u8]) -> Option<Model> {
        let mut at = 0usize;
        let mut take = |n: usize| {
            let s = b.get(at..at + n)?;
            at += n;
            Some(s)
        };
        let u = |s: &[u8]| u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
        let f = |s: &[u8], i: usize| f32::from_le_bytes([s[i * 4], s[i * 4 + 1], s[i * 4 + 2], s[i * 4 + 3]]);
        if take(4)? != b"BAF1" {
            return None;
        }
        let n = u(take(4)?);
        let mut parts = Vec::new();
        for _ in 0..n {
            let name = std::str::from_utf8(take(24)?).ok()?.trim_end_matches('\0');
            let name = name.split('.').next()?.to_string();
            let mat = *MATS.get(u(take(4)?) as usize)?;
            let h = take(28)?;
            let (pivot, axis, radius) = (vec3(f(h, 0), f(h, 1), f(h, 2)), vec3(f(h, 3), f(h, 4), f(h, 5)), f(h, 6));
            let (nv, nt) = (u(take(4)?) as usize, u(take(4)?) as usize);
            let (mut pos, mut normal) = (Vec::with_capacity(nv), Vec::with_capacity(nv));
            for v in take(nv.checked_mul(16)?)?.chunks_exact(16) {
                pos.push(vec3(f(v, 0), f(v, 1), f(v, 2)));
                normal.push(vec3(v[12] as i8 as f32, v[13] as i8 as f32, v[14] as i8 as f32).normalize_or_zero());
            }
            let tris: Vec<u16> = take(nt.checked_mul(6)?)?.chunks_exact(2).map(|t| u16::from_le_bytes([t[0], t[1]])).collect();
            if tris.iter().any(|&t| t as usize >= nv) {
                return None;
            }
            parts.push(Part { name, mat, pivot, axis, radius, pos, normal, tris });
        }
        Some(Model { parts })
    }
}

/// The CAD model of an aircraft class (index into `DRONE_SPECS`); None draws
/// the built-in procedural airframe.
pub fn model_bytes(class: usize) -> Option<&'static [u8]> {
    match class {
        // multirotors
        // fixed wings
        9 => Some(include_bytes!("../assets/models/flying_wing.baf")),
        10 => Some(include_bytes!("../assets/models/pylon_racer.baf")),
        11 => Some(include_bytes!("../assets/models/explorer_glider.baf")),
        12 => Some(include_bytes!("../assets/models/twin_bush.baf")),
        _ => None,
    }
}

/// Models are parsed once.
pub fn model(class: usize) -> Option<&'static Model> {
    static MODELS: std::sync::OnceLock<Vec<Option<Model>>> = std::sync::OnceLock::new();
    MODELS.get_or_init(|| (0..DRONE_SPECS.len()).map(|c| model_bytes(c).and_then(Model::parse)).collect()).get(class)?.as_ref()
}
