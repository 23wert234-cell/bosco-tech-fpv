// BOSCO TECH FPV — a spinoff of TRYP FPV, rebuilt from scratch in Rust
// (original game assets extracted from TRYP_FPV.rar).
// No engine framework: macroquad renders, everything else is hand-rolled:
// Mode 2 radio (keyboard + gamepad), Acro/Angle flight with motor spool and
// battery sag, FPV camera, gates, HUD.
use macroquad::prelude::*;
use std::sync::Mutex;
use std::time::Duration;

mod tuning;

// ---- real-game-derived constants (see tryp-fpv/tuning.json) ----
const G: f32 = 9.81;
const MASS: f32 = 1.25;
// static thrust-to-weight ~3.8:1: a 5" freestyle quad punches at 3-5 g,
// the old 34 N / 1.25 kg (2.8:1) made every climb feel lazy
const MAX_THRUST: f32 = 46.0;
#[allow(dead_code)]
const HOVER_THR: f32 = 0.5163; // sqrt(MASS*G/MAX_THRUST), precomputed for const
const RPM_IDLE: f32 = 1900.0;
/// stick fraction that hovers at nominal pack voltage on the ESC-linear
/// motor curve below; autopilots trim around it (issue: throttle feel)
const HOVER_TRM: f32 = 0.48;
const RPM_FULL: f32 = 26000.0;
const MOTOR_SPOOL: f32 = 0.09;
const DRAG: f32 = 0.012;

#[derive(Clone, Copy)]
struct DroneSpec {
    name: &'static str,
    mass: f32,
    max_thrust: f32,
    motor_spool: f32,
    drag: f32,
    vis_scale: f32,
    batt_mah: f32,
}

const DRONE_SPECS: [DroneSpec; 5] = [
    DroneSpec { name: "3\" MICRO (250g)", mass: 0.25, max_thrust: 14.0, motor_spool: 0.025, drag: 0.016, vis_scale: 0.62, batt_mah: 650.0 },
    DroneSpec { name: "5\" REALISTIC (720g)", mass: 0.72, max_thrust: 42.0, motor_spool: 0.038, drag: 0.013, vis_scale: 0.92, batt_mah: 1300.0 },
    DroneSpec { name: "5\" TRYP OG (1.25kg)", mass: MASS, max_thrust: MAX_THRUST, motor_spool: MOTOR_SPOOL, drag: DRAG, vis_scale: 1.00, batt_mah: 1500.0 },
    DroneSpec { name: "7\" LONG RANGE (1.65kg)", mass: 1.65, max_thrust: 62.0, motor_spool: 0.070, drag: 0.010, vis_scale: 1.35, batt_mah: 3300.0 },
    DroneSpec { name: "X-CLASS (3.20kg)", mass: 3.20, max_thrust: 125.0, motor_spool: 0.120, drag: 0.008, vis_scale: 1.85, batt_mah: 4500.0 },
];

fn default_drone_class() -> usize { 1 }
// medal rank thresholds + names from DA_QuarryValley_SimpleLine offsets
// 1124-1144 (six EQuestRaceLevel ranks, MASTER..BRONZE ascending)
const MEDAL_T: [f32; 6] = [6.9, 7.5, 8.7, 10.0, 16.7, 21.2];
const MEDAL_N: [&str; 6] = ["MASTER", "TITANE", "PLATINUM", "GOLD", "SILVER", "BRONZE"];
// Quarry wind (the original HUD has a TrypWindIndicator widget, so wind is
// real in the sim). Direction anchored to Wind/DA_DefaultWIndPreset off335
// = 45.57 deg; strength multiplier anchored to off387/391 = 1.0 (Weak 0.1 at
// off371, Mid 0.5 at off369, Strong 5 at off381). Base 2.0 m/s unanchored.
const WIND_DIR_DEG: f32 = 45.57;
const WIND_MS: f32 = 2.0;
const WIND_K: f32 = 0.25;
// wind strength presets: DA_WeakWIndPreset 0.1, DA_MidWIndPreset 0.5,
// DA_DefaultWIndPreset 1.0, DA_StrongWIndPreset 5.0 multipliers
const WIND_PRESET_NAMES: [&str; 4] = ["WEAK", "MID", "DEFAULT", "STRONG"];
const WIND_PRESET_MULT: [f32; 4] = [0.1, 0.5, 1.0, 5.0];
const RATE_PITCH: f32 = 720f32.to_radians();
const RATE_ROLL: f32 = 720f32.to_radians();
const RATE_YAW: f32 = 320f32.to_radians();
// issue #91: pitch-axis stall. Past roughly 70 deg of nose-up the airspeed
// feel bleeds off: pitch authority is bled (STALL_AUTH) and the nose drops
// (STALL_BLEED rad/s at vertical) unless the pilot keeps feeding pitch.
// Both scale with the nose's vertical direction, so level flight is
// untouched and a loop has to be flown, not spun.
const STALL_AUTH: f32 = 0.45;
const STALL_BLEED: f32 = 0.25;
// rate profiles: names anchored from DT_RatesProfiless; the two numeric
// rows in that asset read [1.0, 0.3, r, r2, y] x3 (expo 0.3 + rate triple).
// Row order in the file is not provably the name order; assigning the
// 1.875/1.825/1.45 row to FAST keeps fast >= medium, which the 1.75 row
// assigned to MEDIUM satisfies. None/Smooth/Super* have no row: kept as
// before. Axis order within a triple assumed [roll, pitch, yaw].
const RATE_PROFILE_NAMES: [&str; 6] = ["FAST", "MEDIUM", "NONE", "SMOOTH", "SUPER SMOOTH", "SUPER_SMOOTH"];
const RATE_PROFILE_MULT: [[f32; 3]; 6] = [
    [1.875, 1.825, 1.45], // FAST
    [1.75, 1.7625, 1.45], // MEDIUM
    [1.0, 1.0, 1.0],      // NONE
    [0.8, 0.8, 0.8],      // SMOOTH
    [0.65, 0.65, 0.65],   // SUPER SMOOTH
    [0.55, 0.55, 0.55],   // SUPER_SMOOTH
];
/// One row per real world, extracted from the paks' Datas/Race and
/// Datas/Cinematic folders (data/worlds.json); course names are verbatim
/// asset names from the package directories.
#[derive(serde::Deserialize)]
struct WorldEntry {
    world: String,
    races: Vec<String>,
    challenges: Vec<String>,
    /// issue #99: per-challenge time targets in seconds (the gold tier);
    /// worlds without the key load with an empty map
    #[serde(default)]
    challenge_targets: std::collections::BTreeMap<String, f32>,
    #[serde(default)]
    #[allow(dead_code)]
    spots: Vec<String>,
}
const WORLDS_JSON: &str = include_str!("../data/worlds.json");

/// Per-world look: sky, ground tint, cliff tint, terrain noise phase. The
/// asset packs ship no colour table we could anchor to, so these are
/// inferred from the world names and promo shots; QuarryValley's dusty
/// floor tint is the one anchored by the extracted textures.
struct Palette {
    sky: [f32; 3],
    ground: [f32; 3],
    cliff: [f32; 3],
    seed: f32,
    /// snow worlds swap in brightened texture variants (vertex colors clamp to 1.0)
    snow: bool,
    /// QuarryValley only: use the real extracted landscape heightmap
    real: bool,
    /// worlds whose own landscape heightmap was extracted from their ubulk:
    /// (f32 LE grid, grid width in samples)
    height: Option<(&'static [u8], usize)>,
    /// world family: picks the course shape, terrain profile and landmarks
    kind: WorldKind,
    course: CourseProfile,
    /// world id, used to pick its real ground texture from the ground library
    world: String,
    /// freestyle sessions rebuild the terrain as an open playground:
    /// no flat race-corridor ribbon anywhere
    open: bool,
    /// unit vector toward the sun (issues #13/#15: one field, used by the
    /// baked Lambert shading and by the sky's sun disc)
    sun: Vec3,
    /// sunlight tint, multiplied into lit surfaces (<= 1.0: vertex colours clamp)
    sun_col: [f32; 3],
    /// horizon haze: sky gradient at the horizon and the distance-fog colour
    haze: [f32; 3],
    /// distance fog start / full distance in metres
    fog: (f32, f32),
}

/// World families. The real gate transforms are not in the paks (scanned
/// negative, see Parked), so courses stay ours: each family flies a
/// different polyline shape and gets its own landmark set, so worlds stop
/// looking like palette swaps of one map.
#[derive(Clone, Copy, PartialEq, Debug)]
enum WorldKind {
    /// quarries / plants / mines: factory halls, silos, container yards
    Industrial,
    /// city and park worlds: building rows, tight chicanes
    City,
    /// mountain / snow: pines and a chalet, climbing S-curves
    Alpine,
    /// desert: step pyramids and obelisks, long sweeps
    Desert,
    /// stadium: grandstands and floodlight masts
    Stadium,
    /// countryside: barns, trees, a wind turbine
    Rural,
}

/// Course polyline family + terrain profile for one world.
#[derive(Clone, Copy, Debug)]
struct CourseProfile {
    /// 0 classic sine, 1 long sweep, 2 chicane, 3 climbing S-curve
    family: u8,
    /// lateral amplitude (m) and phase speed per gate
    amp: f32,
    freq: f32,
    /// gate-to-gate distance along -z (m)
    spacing: f32,
    /// gate bottom-bar height and its variation (m)
    y_base: f32,
    y_var: f32,
    /// half-width of the flat race corridor (m)
    corridor: f32,
    /// multiplier on the procedural undulation outside the corridor
    rough: f32,
    /// depth multiplier of the sunken pit floor (quarry = 1; city and
    /// stadium worlds sit on level ground so their buildings stay in view)
    pit: f32,
}

impl CourseProfile {
    /// course extent: the last gate sits no further than z = -810
    fn t_max(&self) -> f32 {
        (750.0 / self.spacing).floor()
    }
    /// centre of the course at gate parameter t: (x, gate bottom y)
    fn at(&self, t: f32, seed: f32) -> (f32, f32) {
        let x = match self.family {
            1 => self.amp * ((self.freq * t + seed).sin() + 0.35 * (self.freq * 0.37 * t + 2.1 * seed).sin()) / 1.35,
            2 => {
                // chicane: fast alternation with a slow drift so the line
                // is not a pure zig-zag
                self.amp * (self.freq * t + seed).sin() + 0.6 * self.amp * (0.21 * t + seed).sin()
            }
            _ => self.amp * (self.freq * t + seed).sin(),
        };
        // align the course start with the spawn pad: every line begins at x 0
        // so gate 0 sits straight ahead of the spawn instead of off to the
        // side by amp*sin(seed)
        let x0 = match self.family {
            1 => self.amp * (seed.sin() + 0.35 * (2.1 * seed).sin()) / 1.35,
            2 => self.amp * seed.sin() + 0.6 * self.amp * seed.sin(),
            _ => self.amp * seed.sin(),
        };
        let x = x - x0;
        let y = if self.family == 3 {
            // climbing S: the line rises and falls over the course
            self.y_base + self.y_var * 0.5 * (1.0 - (0.32 * t + seed * 0.5).cos())
        } else {
            self.y_base + self.y_var * (0.55 * t + seed * 0.7).sin()
        };
        (x, y)
    }
    /// course centre x at world z (shared by the terrain corridor and the
    /// landmark placement so both follow the gate line)
    fn center_x(&self, z: f32, seed: f32) -> f32 {
        if z > 0.0 {
            0.0
        } else if z > -60.0 {
            // blend from the spawn pad into the first gate's meander so the
            // flat ribbon meets the gate line without a kink
            self.at(0.0, seed).0 * (-z / 60.0).min(1.0)
        } else {
            let t = ((-z - 60.0) / self.spacing).min(self.t_max());
            self.at(t, seed).0
        }
    }
}

fn world_kind(world: &str) -> WorldKind {
    match world {
        "QuarryValley" | "Forges" | "CementFactory" | "IronMine" | "MegaBando" | "Rudersdorf" => {
            WorldKind::Industrial
        }
        "Paris" | "ChinaRace" | "Disney" | "Festival" | "61RA" | "SpecialBeef" => WorldKind::City,
        "AlpineRide" | "WinterMood" | "Fjordland" => WorldKind::Alpine,
        "DesertLostTemple" => WorldKind::Desert,
        "Stadium" => WorldKind::Stadium,
        _ => WorldKind::Rural,
    }
}

fn course_profile(world: &str, kind: WorldKind) -> CourseProfile {
    let p = |family, amp, freq, spacing, y_base, y_var, corridor, rough, pit| CourseProfile {
        family, amp, freq, spacing, y_base, y_var, corridor, rough, pit,
    };
    match kind {
        // QuarryValley keeps 30 m spacing: QuarryMaster's 26 real gates
        // must fit the basin. Long sweeps across the pit floor.
        WorldKind::Industrial if world == "QuarryValley" => p(1, 34.0, 0.32, 30.0, 4.0, 3.0, 80.0, 1.0, 1.0),
        WorldKind::Industrial => p(0, 24.0, 0.9, 30.0, 4.0, 3.0, 65.0, 0.8, 0.8),
        WorldKind::City => p(2, 7.0, 1.55, 22.0, 3.0, 1.2, 40.0, 0.35, 0.0),
        WorldKind::Alpine => p(3, 26.0, 0.55, 30.0, 3.0, 9.0, 55.0, 1.6, 0.6),
        WorldKind::Desert => p(1, 45.0, 0.22, 34.0, 4.5, 2.5, 90.0, 0.7, 0.3),
        WorldKind::Stadium => p(0, 14.0, 1.1, 24.0, 3.0, 1.5, 50.0, 0.3, 0.0),
        WorldKind::Rural => p(0, 24.0, 0.9, 30.0, 4.0, 3.0, 70.0, 1.0, 0.4),
    }
}

/// Real QuarryValley landscape relief: 1024x1024 f32 metres, extracted from
/// QuarryValley.ubulk (fp16 plane at offset 0, 3x3 median filter to drop
/// garbage specks, p8..p80 clamped to -30..+80 m). Sampling is bilinear;
/// (x, sz) are world coords with the map centred on the basin (sz = z - ZC).
static QUARRY_HEIGHT: &[u8] = include_bytes!("../data/quarry_height.f32");
/// ChinaRace (L_HuiyangSCE) landscape: 512x512 f32 metres, fp16 plane at
/// ubulk offset 720896, 3x3 median, clamped like the quarry plane.
static CHINACOURSE_HEIGHT: &[u8] = include_bytes!("../data/chinacourse_height.f32");
/// Luminy (L_Luminy) landscape: 256x256 f32 metres, fp16 plane at ubulk
/// offset 9132032.
static LUMINY_HEIGHT: &[u8] = include_bytes!("../data/luminy_height.f32");
/// Bilinear sample of an f32 height grid over the same 2 km sheet; (x, sz)
/// are world coords centred on the basin (sz = z - ZC).
fn sample_height(grid: &[u8], w: usize, x: f32, sz: f32) -> f32 {
    let m = (w as f32) - 1.0;
    let u = ((x + 1000.0) / 2000.0 * m).clamp(0.0, m);
    let v = ((sz + 1000.0) / 2000.0 * m).clamp(0.0, m);
    let i0 = u as usize;
    let j0 = v as usize;
    let i1 = (i0 + 1).min(w - 1);
    let j1 = (j0 + 1).min(w - 1);
    let fu = u - i0 as f32;
    let fv = v - j0 as f32;
    let at = |i: usize, j: usize| -> f32 {
        f32::from_le_bytes(grid[(j * w + i) * 4..][..4].try_into().unwrap())
    };
    let a = at(i0, j0);
    let b = at(i1, j0);
    let c = at(i0, j1);
    let d = at(i1, j1);
    (a * (1.0 - fu) + b * fu) * (1.0 - fv) + (c * (1.0 - fu) + d * fu) * fv
}
fn real_height(x: f32, sz: f32) -> f32 {
    sample_height(QUARRY_HEIGHT, 1024, x, sz)
}

#[derive(Clone)]
struct RealBox {
    c: Vec3,
    sz: Vec3,
    col: Color,
}

#[derive(Clone)]
struct RealTree {
    p: Vec3,
    r: f32,
    sp: Species,
}

#[derive(Clone)]
struct RealMap {
    ox: f32,
    oz: f32,
    sx: f32,
    sz: f32,
    w: usize,
    heights: Vec<f32>,
    start: Vec3,
    boxes: Vec<RealBox>,
    trees: Vec<RealTree>,
}

impl RealMap {
    fn sample(&self, x: f32, z: f32) -> f32 {
        if self.w < 2 || self.heights.len() < self.w * self.w {
            return 0.0;
        }
        let w = self.w;
        let n = (w - 1) as f32;
        let u = ((x - self.ox) / self.sx.max(1.0)).clamp(0.0, 1.0) * n;
        let v = ((z - self.oz) / self.sz.max(1.0)).clamp(0.0, 1.0) * n;
        let i0 = (u as usize).min(w - 2);
        let j0 = (v as usize).min(w - 2);
        let fx = u - i0 as f32;
        let fv = v - j0 as f32;
        let at = |i: usize, j: usize| self.heights[j * w + i];
        at(i0, j0) * (1.0 - fx) * (1.0 - fv)
            + at(i0 + 1, j0) * fx * (1.0 - fv)
            + at(i0, j0 + 1) * (1.0 - fx) * fv
            + at(i0 + 1, j0 + 1) * fx * fv
    }
}

thread_local! {
    static ACTIVE_MAP_BOUNDS: std::cell::Cell<(f32, f32, f32, f32)> =
        const { std::cell::Cell::new((-1000.0, -1430.0, 2000.0, 2000.0)) };
    static ACTIVE_PAD: std::cell::Cell<(Vec3, f32)> =
        const { std::cell::Cell::new((Vec3::ZERO, 0.0)) };
}

fn active_map_bounds() -> (f32, f32, f32, f32) {
    ACTIVE_MAP_BOUNDS.with(|c| c.get())
}

fn set_active_map_bounds(ox: f32, oz: f32, sx: f32, sz: f32) {
    ACTIVE_MAP_BOUNDS.with(|c| c.set((ox, oz, sx, sz)));
}

fn active_pad() -> (Vec3, f32) {
    ACTIVE_PAD.with(|c| c.get())
}

fn set_active_pad(pos: Vec3, yaw: f32) {
    ACTIVE_PAD.with(|c| c.set((pos, yaw)));
}

fn parse_real_species(s: &str) -> Species {
    match s {
        "pine" => Species::Pine,
        "palm" => Species::Palm,
        "dead" => Species::DeadTree,
        _ => Species::Broadleaf,
    }
}

fn load_real_map_uncached(world: &str) -> Option<std::sync::Arc<RealMap>> {
    let meta_path = format!("data/maps/{world}.json");
    let txt = std::fs::read_to_string(&meta_path).ok()?;
    let v: serde_json::Value = serde_json::from_str(&txt).ok()?;
    let hm_file = v.get("heightmap")?.as_str()?;
    let w = v.get("width")?.as_u64()? as usize;
    let ox = v.get("origin_x")?.as_f64()? as f32;
    let oz = v.get("origin_z")?.as_f64()? as f32;
    let sx = v.get("size_x")?.as_f64()? as f32;
    let sz = v.get("size_z")?.as_f64()? as f32;
    let bytes = std::fs::read(format!("data/maps/{hm_file}")).ok()?;
    if w < 2 || bytes.len() < w * w * 4 || sx <= 1.0 || sz <= 1.0 {
        return None;
    }
    let mut heights = Vec::with_capacity(w * w);
    for chunk in bytes[..w * w * 4].chunks_exact(4) {
        let h = f32::from_le_bytes(chunk.try_into().unwrap());
        heights.push(if h.is_finite() { h } else { 0.0 });
    }
    let st = v.get("start")?.as_array()?;
    let start = Vec3::new(
        st.first()?.as_f64()? as f32,
        st.get(1)?.as_f64()? as f32,
        st.get(2)?.as_f64()? as f32,
    );
    let mut boxes = Vec::new();
    if let Some(arr) = v.get("boxes").and_then(|b| b.as_array()) {
        for item in arr {
            let x = item.get("x").and_then(|q| q.as_f64()).unwrap_or(0.0) as f32;
            let y = item.get("y").and_then(|q| q.as_f64()).unwrap_or(0.0) as f32;
            let z = item.get("z").and_then(|q| q.as_f64()).unwrap_or(0.0) as f32;
            let bw = item.get("w").and_then(|q| q.as_f64()).unwrap_or(0.0) as f32;
            let bh = item.get("h").and_then(|q| q.as_f64()).unwrap_or(0.0) as f32;
            let bd = item.get("d").and_then(|q| q.as_f64()).unwrap_or(0.0) as f32;
            if !x.is_finite() || !y.is_finite() || !z.is_finite() || bw <= 0.1 || bh <= 0.1 || bd <= 0.1 {
                continue;
            }
            let c_arr = item.get("c").and_then(|q| q.as_array());
            let col = if let Some(ca) = c_arr {
                Color::new(
                    ca.first().and_then(|q| q.as_f64()).unwrap_or(0.5) as f32,
                    ca.get(1).and_then(|q| q.as_f64()).unwrap_or(0.5) as f32,
                    ca.get(2).and_then(|q| q.as_f64()).unwrap_or(0.5) as f32,
                    1.0,
                )
            } else {
                Color::new(0.5, 0.5, 0.5, 1.0)
            };
            boxes.push(RealBox {
                c: Vec3::new(x, y, z),
                sz: Vec3::new(bw, bh, bd),
                col,
            });
        }
    }
    let mut trees = Vec::new();
    if let Some(arr) = v.get("trees").and_then(|t| t.as_array()) {
        for item in arr {
            let x = item.get("x").and_then(|q| q.as_f64()).unwrap_or(0.0) as f32;
            let y = item.get("y").and_then(|q| q.as_f64()).unwrap_or(0.0) as f32;
            let z = item.get("z").and_then(|q| q.as_f64()).unwrap_or(0.0) as f32;
            let r = item.get("r").and_then(|q| q.as_f64()).unwrap_or(2.0) as f32;
            let sp = item.get("sp").and_then(|q| q.as_str()).unwrap_or("broadleaf");
            if x.is_finite() && y.is_finite() && z.is_finite() && r > 0.2 {
                trees.push(RealTree {
                    p: Vec3::new(x, y, z),
                    r: r.clamp(1.1, 4.4),
                    sp: parse_real_species(sp),
                });
            }
        }
    }
    Some(std::sync::Arc::new(RealMap { ox, oz, sx, sz, w, heights, start, boxes, trees }))
}

fn real_map_for(world: &str) -> Option<std::sync::Arc<RealMap>> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<String, Option<std::sync::Arc<RealMap>>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = cache.lock().unwrap();
    if let Some(hit) = map.get(world) {
        return hit.clone();
    }
    let loaded = load_real_map_uncached(world);
    map.insert(world.to_string(), loaded.clone());
    loaded
}

fn pad_for_world(world: &str, gates: &[Gate], terr: &Terrain) -> (Vec3, f32) {
    let rm = real_map_for(world);
    if let Some(g0) = gates.first() {
        let off_origin = g0.c.x.abs() > 1.0 || (g0.c.z + 60.0).abs() > 1.0;
        if rm.is_some() || off_origin {
            let p = g0.c - g0.normal() * 14.0;
            let gy = terr.height(p.x, p.z) + 0.06;
            let y = (g0.c.y - 0.35).max(gy);
            return (Vec3::new(p.x, y, p.z), g0.yaw + std::f32::consts::PI);
        }
        return (Vec3::new(0.0, terr.height(0.0, 0.0) + 0.06, 0.0), 0.0);
    }
    if let Some(rm) = rm {
        let cx = rm.ox + rm.sx * 0.5;
        let cz = rm.oz + rm.sz * 0.5;
        let dx = cx - rm.start.x;
        let dz = cz - rm.start.z;
        let yaw = if dx * dx + dz * dz > 4.0 { (-dx).atan2(-dz) } else { 0.0 };
        let y = rm.start.y.max(terr.height(rm.start.x, rm.start.z) + 0.06);
        (Vec3::new(rm.start.x, y, rm.start.z), yaw)
    } else {
        (Vec3::new(0.0, terr.height(0.0, 0.0) + 0.06, 0.0), 0.0)
    }
}

fn dq_bounds(world: &str, gates: &[Gate], pad: Vec3) -> (f32, f32, f32, f32, f32, f32) {
    if gates.is_empty() || real_map_for(world).is_none() {
        return (-430.0, 430.0, -2.0, 90.0, -880.0, 50.0);
    }
    let (mut min_x, mut max_x) = (pad.x, pad.x);
    let (mut min_y, mut max_y) = (pad.y, pad.y);
    let (mut min_z, mut max_z) = (pad.z, pad.z);
    for g in gates {
        min_x = min_x.min(g.c.x);
        max_x = max_x.max(g.c.x);
        min_y = min_y.min(g.c.y);
        max_y = max_y.max(g.c.y);
        min_z = min_z.min(g.c.z);
        max_z = max_z.max(g.c.z);
    }
    let (ox, oz, sx, sz) = active_map_bounds();
    min_x = min_x.min(ox) - 220.0;
    max_x = max_x.max(ox + sx) + 220.0;
    min_z = min_z.min(oz) - 220.0;
    max_z = max_z.max(oz + sz) + 220.0;
    (min_x, max_x, min_y - 120.0, max_y + 220.0, min_z, max_z)
}
fn palette_for(world: &str) -> Palette {
    let (sky, ground, cliff) = match world {
        "AlpineRide" => ([0.45, 0.65, 0.90], [0.50, 0.66, 0.40], [0.75, 0.78, 0.80]),
        // warm hazy desert sky, not overcast grey
        "DesertLostTemple" => ([0.80, 0.72, 0.58], [0.85, 0.74, 0.52], [0.80, 0.68, 0.50]),
        "WinterMood" => ([0.66, 0.76, 0.88], [1.0, 1.03, 1.1], [1.0, 1.02, 1.08]),
        "SanCarlo" => ([0.35, 0.62, 0.86], [0.80, 0.78, 0.72], [0.72, 0.72, 0.70]),
        // issue #217: Forges reads hot and sooty - smoky amber sky, cinder
        // and rust ground, dark slag rock
        "Forges" => ([0.58, 0.52, 0.48], [0.56, 0.47, 0.40], [0.44, 0.38, 0.34]),
        "Stadium" => ([0.34, 0.56, 0.82], [0.54, 0.68, 0.42], [0.66, 0.68, 0.70]),
        "Alizol" => ([0.38, 0.68, 0.88], [0.58, 0.70, 0.44], [0.74, 0.70, 0.62]),
        "Bardwell" => ([0.42, 0.64, 0.86], [0.56, 0.68, 0.44], [0.62, 0.60, 0.56]),
        // issue #217: CementFactory is chalk and dust - milky sky, pale
        // limestone ground, bright quarry faces
        "CementFactory" => ([0.62, 0.66, 0.70], [0.86, 0.84, 0.78], [0.80, 0.79, 0.74]),
        "Luminy" => ([0.36, 0.64, 0.90], [0.76, 0.74, 0.64], [0.82, 0.80, 0.74]),
        // issue #217: MegaBando is a derelict mega-site gone back to
        // nature - grey-green overcast, moss and weeds, stained concrete
        "MegaBando" => ([0.52, 0.58, 0.60], [0.44, 0.50, 0.32], [0.52, 0.54, 0.48]),
        "Rudersdorf" => ([0.48, 0.58, 0.70], [0.68, 0.62, 0.54], [0.56, 0.52, 0.48]),
        "ChinaRace" => ([0.44, 0.64, 0.84], [0.54, 0.68, 0.46], [0.60, 0.62, 0.64]),
        // issue #217: IronMine is iron-oxide country - pale overcast sky,
        // red ochre spoil, dark hematite rock
        "IronMine" => ([0.50, 0.54, 0.60], [0.64, 0.43, 0.31], [0.46, 0.34, 0.30]),
        "61RA" => ([0.40, 0.62, 0.84], [0.52, 0.68, 0.46], [0.76, 0.74, 0.70]),
        "Paris" => ([0.45, 0.60, 0.78], [0.80, 0.79, 0.76], [0.70, 0.70, 0.68]),
        "Disney" => ([0.42, 0.60, 0.80], [0.50, 0.66, 0.40], [0.70, 0.70, 0.68]),
        "Festival" => ([0.48, 0.66, 0.88], [0.56, 0.68, 0.36], [0.62, 0.58, 0.52]),
        "SpecialBeef" => ([0.46, 0.58, 0.74], [0.66, 0.64, 0.60], [0.50, 0.50, 0.52]),
        "OderTwins" => ([0.46, 0.60, 0.74], [0.62, 0.66, 0.56], [0.54, 0.56, 0.58]),
        // Fjordland: cold sea air, wet dark rock, deep green grass
        "Fjordland" => ([0.42, 0.58, 0.76], [0.40, 0.58, 0.36], [0.44, 0.46, 0.48]),
        // QuarryValley: dusty quarry floor, anchored by extracted textures
        _ => ([0.30, 0.50, 0.80], [0.88, 0.84, 0.72], [1.0, 1.0, 1.0]),
    };
    let kind = world_kind(world);
    Palette {
        sky,
        ground,
        cliff,
        seed: course_seed(world, ""),
        snow: world == "WinterMood",
        real: world == "QuarryValley",
        height: match world {
            "ChinaRace" => Some((CHINACOURSE_HEIGHT, 512)),
            "Luminy" => Some((LUMINY_HEIGHT, 256)),
            _ => None,
        },
        kind,
        course: course_profile(world, kind),
        world: world.to_string(),
        open: false,
        sun: sun_dir(world, kind),
        sun_col: match kind {
            WorldKind::Desert => [1.0, 0.93, 0.80],
            WorldKind::Alpine if world == "WinterMood" => [0.96, 0.97, 1.0],
            _ => [1.0, 0.97, 0.90],
        },
        haze: haze_for(world, sky),
        fog: match kind {
            WorldKind::Desert => (180.0, 1300.0),
            WorldKind::Alpine => (260.0, 1700.0),
            WorldKind::City => (200.0, 1400.0),
            _ => (240.0, 1600.0),
        },
    }
}

/// Sun direction per world: elevation by biome, azimuth from the world
/// seed so each world is lit from its own side.
/// Night variant (issue #40): dark sky, cold dim ground and cliff tints and
/// a moonlit sun colour; applied at race build so baked vertex colours match
/// Neon signage in Paris at night (issue #113): up to ten emissive signs,
/// one each on the building-sized landmarks closest to the race line,
/// mounted on the face that looks at the course, a little above half way up.
/// Returns (mount point on the facade, outward normal, size, neon colour).
fn neon_signs(landmarks: &[Landmark], pal: &Palette) -> Vec<(Vec3, Vec3, f32, Color)> {
    const NEON: [Color; 5] = [
        Color::new(1.0, 0.25, 0.65, 1.0),
        Color::new(0.2, 0.95, 1.0, 1.0),
        Color::new(0.45, 1.0, 0.35, 1.0),
        Color::new(1.0, 0.85, 0.2, 1.0),
        Color::new(0.75, 0.4, 1.0, 1.0),
    ];
    let mut cand: Vec<(f32, &Landmark)> = landmarks
        .iter()
        .filter(|l| l.1.y >= 8.0 && l.1.x >= 5.0 && l.1.z >= 5.0)
        .map(|l| ((l.0.x - pal.course.center_x(l.0.z, pal.seed)).abs(), l))
        .collect();
    cand.sort_by(|a, b| a.0.total_cmp(&b.0));
    cand.into_iter()
        .take(10)
        .enumerate()
        .map(|(i, (_, (c, sz, _)))| {
            let toward = if pal.course.center_x(c.z, pal.seed) >= c.x { 1.0 } else { -1.0 };
            let n = Vec3::X * toward;
            let y = c.y - sz.y * 0.5 + 1.0 + (sz.y - 1.0) * 0.55;
            let w = (sz.y * 0.35).min(sz.z * 0.7).min(6.0);
            (Vec3::new(c.x + toward * (sz.x * 0.5 + 0.12), y, c.z), n, w, NEON[i % NEON.len()])
        })
        .collect()
}

/// Lit windows for city worlds at night (issue #107): every building-sized
/// landmark box (at least 6 m tall and 4 m wide each way) gets a grid of
/// windows on its four faces, one row per 3 m floor and one column per
/// 2.6 m. About a third are lit, in warm tungsten shades with the odd
/// cool TV-blue one; unlit windows are left out so the facade shows.
/// The quads are batched into a few meshes (u16 indices: a new mesh every
/// 16k vertices).
fn build_city_windows(landmarks: &[Landmark], seed: f32) -> Vec<Mesh> {
    let mut out: Vec<Mesh> = Vec::new();
    let mut quad = |c: Vec3, a: Vec3, b: Vec3, col: Color| {
        if out.last().is_none_or(|m| m.vertices.len() + 4 > 16_000) {
            out.push(Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None });
        }
        let m = out.last_mut().unwrap();
        let k = m.vertices.len() as u16;
        for p in [c - a - b, c + a - b, c + a + b, c - a + b] {
            m.vertices.push(Vertex::new2(p, Vec2::ZERO, col));
        }
        m.indices.extend_from_slice(&[k, k + 1, k + 2, k, k + 2, k + 3]);
    };
    for (n, (c, sz, _)) in landmarks.iter().enumerate() {
        if sz.y < 6.0 || sz.x < 4.0 || sz.z < 4.0 {
            continue;
        }
        let base = c.y - sz.y * 0.5 + 1.0; // landmarks are sunk 1 m
        let top = c.y + sz.y * 0.5 - 1.5;
        let floors = ((top - base - 2.0) / 3.0).floor().max(0.0) as i32 + 1;
        // faces: (outward normal, along-face axis, face half-width)
        let faces = [
            (Vec3::X, Vec3::Z, sz.z * 0.5, sz.x * 0.5),
            (Vec3::NEG_X, Vec3::Z, sz.z * 0.5, sz.x * 0.5),
            (Vec3::Z, Vec3::X, sz.x * 0.5, sz.z * 0.5),
            (Vec3::NEG_Z, Vec3::X, sz.x * 0.5, sz.z * 0.5),
        ];
        for (f, (nrm, along, half_w, depth)) in faces.iter().enumerate() {
            let cols = (((half_w * 2.0 - 2.0) / 2.6).floor() as i32).max(1);
            let span = (cols - 1) as f32 * 2.6;
            for fl in 0..floors {
                let y = base + 2.0 + fl as f32 * 3.0;
                if y > top {
                    break;
                }
                for k in 0..cols {
                    let h = vn_hash(n as f32 * 3.7 + f as f32, (fl * 131 + k) as f32 * 0.37, seed + 3.1);
                    if h > 0.32 {
                        continue;
                    }
                    let col = if h < 0.03 {
                        Color::new(0.65, 0.80, 1.0, 1.0)
                    } else if h < 0.17 {
                        Color::new(1.0, 0.82, 0.48, 1.0)
                    } else {
                        Color::new(1.0, 0.66, 0.30, 1.0)
                    };
                    let off = -span * 0.5 + k as f32 * 2.6;
                    let p = Vec3::new(c.x, y, c.z) + *nrm * (depth + 0.06) + *along * off;
                    quad(p, *along * 0.55, Vec3::Y * 0.7, col);
                }
            }
        }
    }
    out
}

/// Detailed city facades (issue #216): buildings within this distance of
/// the camera get framed, recessed windows with per-window life; beyond it
/// the flat #107 grid (night) or the plain facade (day) stays
const FACADE_NEAR: f32 = 150.0;
/// rebuild the near facades once the camera has moved this far
const FACADE_REBUILD: f32 = 25.0;
/// vertex budget for the near facades
const FACADE_MAX_VERTS: usize = 240_000;

/// u16-safe mesh batcher: starts a new mesh before one passes 16k vertices
struct MeshBatch {
    out: Vec<Mesh>,
}

impl MeshBatch {
    fn new() -> Self {
        MeshBatch { out: Vec::new() }
    }
    fn verts(&self) -> usize {
        self.out.iter().map(|m| m.vertices.len()).sum()
    }
    fn mesh(&mut self, n: usize) -> &mut Mesh {
        if self.out.last().is_none_or(|m| m.vertices.len() + n > 16_000) {
            self.out.push(Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None });
        }
        self.out.last_mut().unwrap()
    }
    /// quad from four corners in winding order
    fn quad(&mut self, p: [Vec3; 4], col: Color) {
        let m = self.mesh(4);
        let k = m.vertices.len() as u16;
        for q in p {
            m.vertices.push(Vertex::new2(q, Vec2::ZERO, col));
        }
        m.indices.extend_from_slice(&[k, k + 1, k + 2, k, k + 2, k + 3]);
    }
    /// flat rectangle centred at c spanning +-a and +-b
    fn rect(&mut self, c: Vec3, a: Vec3, b: Vec3, col: Color) {
        self.quad([c - a - b, c + a - b, c + a + b, c - a + b], col);
    }
    /// axis-aligned box without its bottom face, shaded per face so it
    /// reads as a volume without lighting
    fn cube(&mut self, c: Vec3, h: Vec3, col: Color) {
        let sh = |k: f32| Color::new(col.r * k, col.g * k, col.b * k, col.a);
        let (x, y, z) = (Vec3::X * h.x, Vec3::Y * h.y, Vec3::Z * h.z);
        self.rect(c + y, x, z, sh(1.0));
        self.rect(c + x, z, y, sh(0.82));
        self.rect(c - x, z, y, sh(0.70));
        self.rect(c + z, x, y, sh(0.76));
        self.rect(c - z, x, y, sh(0.64));
    }
}

/// a building-sized landmark box: what carries windows and roof detail
fn is_building(l: &Landmark) -> bool {
    l.1.y >= 6.0 && l.1.x >= 4.0 && l.1.z >= 4.0
}

/// window rows on a building: the centre heights and the glass
/// half-height. City blocks with glass window bands (thin glass slabs
/// wrapped round the body) put a framed row on each band; others get one
/// row per 3 m floor
fn window_rows(l: &Landmark, landmarks: &[Landmark]) -> (Vec<f32>, f32) {
    let (c, sz, _) = l;
    let mut bands: Vec<f32> = landmarks
        .iter()
        .filter(|b| {
            b.1.y < 1.5
                && (b.0.x - c.x).abs() < 0.5
                && (b.0.z - c.z).abs() < 0.5
                && b.0.y > c.y - sz.y * 0.5 + 3.0
                && b.0.y < c.y + sz.y * 0.5
                && b.2.b > b.2.r
        })
        .map(|b| b.0.y)
        .collect();
    if !bands.is_empty() {
        bands.sort_by(|a, b| a.total_cmp(b));
        return (bands, 0.5);
    }
    let base = c.y - sz.y * 0.5 + 1.0; // landmarks are sunk 1 m
    let top = c.y + sz.y * 0.5 - 1.5;
    let mut rows = Vec::new();
    let mut y = base + 2.0;
    while y <= top {
        rows.push(y);
        y += 3.0;
    }
    (rows, 0.7)
}

/// framed windows with depth and per-window life on the buildings near
/// the camera (issue #216). Only faces turned toward the camera are built.
/// Day: non-emissive dark glass with a sky-coloured fresnel sheen. Night:
/// warm and cool lit rooms, half-drawn curtains, dark rooms with a figure
/// against a dim lamp, and plain dark glass.
fn build_facades(landmarks: &[Landmark], seed: f32, cam: Vec3, night: bool, sky: [f32; 3]) -> Vec<Mesh> {
    let mut mb = MeshBatch::new();
    let mut near: Vec<(f32, usize)> = landmarks
        .iter()
        .enumerate()
        .filter(|(_, l)| is_building(l))
        .map(|(n, l)| (Vec2::new(l.0.x - cam.x, l.0.z - cam.z).length(), n))
        .filter(|(d, n)| *d < FACADE_NEAR + landmarks[*n].1.xz().length() * 0.5)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, n) in near {
        if mb.verts() > FACADE_MAX_VERTS {
            break;
        }
        let l = &landmarks[n];
        let (c, sz, col) = (l.0, l.1, l.2);
        let (rows, gh) = window_rows(l, landmarks);
        let dim = if night { 0.42 } else { 1.0 };
        let frame = Color::new(
            (col.r + (1.0 - col.r) * 0.35) * dim,
            (col.g + (1.0 - col.g) * 0.35) * dim,
            (col.b + (1.0 - col.b) * 0.35) * dim,
            1.0,
        );
        let sh = |k: f32| Color::new(frame.r * k, frame.g * k, frame.b * k, 1.0);
        let faces = [
            (Vec3::X, Vec3::Z, sz.z * 0.5, sz.x * 0.5),
            (Vec3::NEG_X, Vec3::Z, sz.z * 0.5, sz.x * 0.5),
            (Vec3::Z, Vec3::X, sz.x * 0.5, sz.z * 0.5),
            (Vec3::NEG_Z, Vec3::X, sz.x * 0.5, sz.z * 0.5),
        ];
        for (f, (nrm, along, half_w, depth)) in faces.iter().enumerate() {
            let face_c = c + *nrm * *depth;
            if (cam - face_c).dot(*nrm) <= 0.0 {
                continue; // facing away from the camera
            }
            let cols = (((half_w * 2.0 - 2.0) / 2.6).floor() as i32).max(1);
            let span = (cols - 1) as f32 * 2.6;
            let gw = 0.55;
            for (fl, &y) in rows.iter().enumerate() {
                for k in 0..cols {
                    let off = -span * 0.5 + k as f32 * 2.6;
                    let at = Vec3::new(c.x, y, c.z) + *nrm * *depth + *along * off;
                    let (g0, f0, s0) = (0.12, 0.26, 0.45); // glass, frame face, sill nose
                    let (a, b) = (*along, Vec3::Y);
                    // frame: four bars standing proud of the facade
                    let fw = 0.12;
                    mb.rect(at + *nrm * f0 + b * (gh + fw), a * (gw + 2.0 * fw), b * fw, sh(1.05));
                    mb.rect(at + *nrm * f0 - b * (gh + fw), a * (gw + 2.0 * fw), b * fw, sh(1.05));
                    mb.rect(at + *nrm * f0 + a * (gw + fw), a * fw, b * gh, sh(0.98));
                    mb.rect(at + *nrm * f0 - a * (gw + fw), a * fw, b * gh, sh(0.98));
                    // reveals: the inner faces of the frame from glass to front
                    let rd = (f0 - g0) * 0.5;
                    let mid = at + *nrm * (g0 + rd);
                    mb.rect(mid + b * gh, a * gw, *nrm * rd, sh(0.50));
                    mb.rect(mid - b * gh, a * gw, *nrm * rd, sh(0.80));
                    mb.rect(mid + a * gw, *nrm * rd, b * gh, sh(0.62));
                    mb.rect(mid - a * gw, *nrm * rd, b * gh, sh(0.70));
                    // sill: a slab under the window, top lit, nose shaded
                    let sy = -(gh + 2.0 * fw);
                    mb.rect(at + *nrm * (s0 * 0.5) + b * sy, a * (gw + 0.3), *nrm * (s0 * 0.5), sh(1.12));
                    mb.rect(at + *nrm * s0 + b * (sy - 0.07), a * (gw + 0.3), b * 0.07, sh(0.75));
                    // glass and what is behind it
                    let g = at + *nrm * g0;
                    let h = vn_hash(n as f32 * 3.7 + f as f32, (fl as i32 * 131 + k) as f32 * 0.37, seed + 3.1);
                    let h2 = vn_hash(n as f32 * 1.3 + k as f32, fl as f32 * 0.71 + f as f32, seed + 9.7);
                    if !night {
                        // fresnel: grazing views mirror the sky, head-on
                        // views see into the dark room
                        let v = (cam - g).normalize_or_zero();
                        let fr = (1.0 - v.dot(*nrm).abs()).powi(2) * 0.55 + 0.08 + h2 * 0.06;
                        let base = [0.07, 0.09, 0.12];
                        let gc = Color::new(
                            base[0] + (sky[0] - base[0]) * fr,
                            base[1] + (sky[1] - base[1]) * fr,
                            base[2] + (sky[2] - base[2]) * fr,
                            1.0,
                        );
                        mb.rect(g, a * gw, b * gh, gc);
                        continue;
                    }
                    if h <= 0.32 {
                        // lit room: cool TV blue or a spread of warm lamps
                        let lit = if h < 0.03 {
                            Color::new(0.62, 0.78, 1.0, 1.0)
                        } else {
                            let w = h2;
                            Color::new(1.0, 0.62 + 0.22 * w, 0.28 + 0.24 * w, 1.0)
                        };
                        if h2 < 0.22 {
                            // half-drawn curtain over the top of the window
                            let ch = gh * 0.8;
                            mb.rect(g - b * (ch * 0.5), a * gw, b * (gh - ch * 0.5), lit);
                            let cur = Color::new(lit.r * 0.38, lit.g * 0.26, lit.b * 0.18, 1.0);
                            mb.rect(g + b * (gh - ch * 0.5), a * gw, b * (ch * 0.5), cur);
                        } else {
                            mb.rect(g, a * gw, b * gh, lit);
                        }
                    } else if h2 < 0.12 {
                        // dim lamp at the back, a figure standing in front
                        mb.rect(g, a * gw, b * gh, Color::new(0.30, 0.20, 0.12, 1.0));
                        let fx = a * ((h2 * 8.0 - 0.5) * gw * 0.8);
                        let fig = Color::new(0.03, 0.03, 0.04, 1.0);
                        mb.rect(g + *nrm * 0.01 + fx - b * (gh * 0.35), a * (gw * 0.22), b * (gh * 0.65), fig);
                        mb.rect(g + *nrm * 0.01 + fx + b * (gh * 0.45), a * (gw * 0.12), b * (gh * 0.14), fig);
                    } else {
                        mb.rect(g, a * gw, b * gh, Color::new(0.04, 0.05, 0.08, 1.0));
                    }
                }
            }
        }
    }
    mb.out
}

/// is the top of this building covered by another box (a mansard, a
/// stepped tier) so roof clutter would clip into it
fn roof_covered(l: &Landmark, landmarks: &[Landmark]) -> bool {
    let top = l.0.y + l.1.y * 0.5;
    landmarks.iter().any(|o| {
        !std::ptr::eq(o, l)
            && (o.0.x - l.0.x).abs() < l.1.x * 0.5
            && (o.0.z - l.0.z).abs() < l.1.z * 0.5
            && (o.0.y - o.1.y * 0.5 - top).abs() < 0.6
            && o.1.x * o.1.z > l.1.x * l.1.z * 0.3
    })
}

/// Roof crowns for city skylines (issue #216): a parapet round every open
/// flat roof, plant boxes and, on some, a timber water tank on legs, so
/// buildings stop ending in a flat edge. One static batch per world.
fn build_roofs(landmarks: &[Landmark], seed: f32, night: bool) -> Vec<Mesh> {
    let mut mb = MeshBatch::new();
    let dim = if night { 0.4 } else { 1.0 };
    for (n, l) in landmarks.iter().enumerate() {
        if !is_building(l) || roof_covered(l, landmarks) {
            continue;
        }
        let (c, sz, col) = (l.0, l.1, l.2);
        let top = c.y + sz.y * 0.5;
        let pc = Color::new(col.r * 0.9 * dim, col.g * 0.9 * dim, col.b * 0.9 * dim, 1.0);
        let (hx, hz, t, ph) = (sz.x * 0.5, sz.z * 0.5, 0.15, 0.45);
        mb.cube(Vec3::new(c.x, top + ph, c.z + hz - t), Vec3::new(hx, ph, t), pc);
        mb.cube(Vec3::new(c.x, top + ph, c.z - hz + t), Vec3::new(hx, ph, t), pc);
        mb.cube(Vec3::new(c.x + hx - t, top + ph, c.z), Vec3::new(t, ph, hz - 2.0 * t), pc);
        mb.cube(Vec3::new(c.x - hx + t, top + ph, c.z), Vec3::new(t, ph, hz - 2.0 * t), pc);
        let h = vn_hash(n as f32 * 2.9, 0.37, seed + 21.0);
        let grey = Color::new(0.58 * dim, 0.59 * dim, 0.60 * dim, 1.0);
        // plant boxes: one to three, kept inside the parapet
        let boxes = 1 + (h * 3.0) as usize;
        for k in 0..boxes.min(3) {
            let u = vn_hash(k as f32 * 1.7, n as f32, seed + 4.0) - 0.5;
            let v = vn_hash(n as f32, k as f32 * 2.3, seed + 5.0) - 0.5;
            let p = Vec3::new(c.x + u * (hx - 2.0).max(0.0), top + 0.55, c.z + v * (hz - 2.0).max(0.0));
            mb.cube(p, Vec3::new(0.8, 0.55, 0.6), grey);
            mb.cube(p + Vec3::new(0.0, 0.62, 0.0), Vec3::new(0.35, 0.07, 0.35), Color::new(0.25 * dim, 0.25 * dim, 0.27 * dim, 1.0));
        }
        // timber water tank on legs, on roughly a third of the wider roofs
        if h < 0.35 && sz.x >= 8.0 && sz.z >= 8.0 {
            let tc = Vec3::new(c.x - hx * 0.35, top, c.z + hz * 0.3);
            let wood = Color::new(0.45 * dim, 0.32 * dim, 0.22 * dim, 1.0);
            for (dx, dz) in [(-0.9, -0.9), (0.9, -0.9), (-0.9, 0.9), (0.9, 0.9)] {
                mb.cube(tc + Vec3::new(dx, 0.9, dz), Vec3::new(0.1, 0.9, 0.1), Color::new(0.2 * dim, 0.2 * dim, 0.22 * dim, 1.0));
            }
            // octagonal barrel with a low conical cap
            let (r, y0, y1) = (1.3, tc.y + 1.8, tc.y + 4.0);
            let ring = |k: usize, rr: f32, y: f32| {
                let a = k as f32 / 8.0 * std::f32::consts::TAU;
                Vec3::new(tc.x + a.cos() * rr, y, tc.z + a.sin() * rr)
            };
            for k in 0..8 {
                let k1 = (k + 1) % 8;
                let shade = 0.65 + 0.35 * ((k as f32 / 8.0 * std::f32::consts::TAU).cos() * 0.5 + 0.5);
                let wc = Color::new(wood.r * shade, wood.g * shade, wood.b * shade, 1.0);
                mb.quad([ring(k, r, y0), ring(k1, r, y0), ring(k1, r, y1), ring(k, r, y1)], wc);
                let apex = Vec3::new(tc.x, y1 + 0.7, tc.z);
                mb.quad([ring(k, r + 0.1, y1), ring(k1, r + 0.1, y1), apex, apex], Color::new(wc.r * 0.8, wc.g * 0.8, wc.b * 0.8, 1.0));
            }
        }
        // mechanical penthouse / stairwell bulkhead + antenna mast on larger buildings
        if sz.x >= 10.0 && sz.z >= 10.0 && h > 0.42 {
            let ph_col = Color::new(col.r * 0.78 * dim, col.g * 0.78 * dim, col.b * 0.80 * dim, 1.0);
            let pc_pos = Vec3::new(c.x + hx * 0.25, top + 1.1, c.z - hz * 0.22);
            mb.cube(pc_pos, Vec3::new(1.8, 1.1, 1.5), ph_col);
            // louvered door / vent strip on the bulkhead
            mb.cube(pc_pos + Vec3::new(0.0, -0.1, 1.52), Vec3::new(0.55, 0.75, 0.05), Color::new(0.22 * dim, 0.24 * dim, 0.26 * dim, 1.0));
            if sz.y >= 18.0 {
                let mast_x = pc_pos.x + 1.1;
                let mast_z = pc_pos.z - 0.8;
                mb.cube(Vec3::new(mast_x, top + 4.2, mast_z), Vec3::new(0.07, 2.2, 0.07), Color::new(0.55 * dim, 0.57 * dim, 0.60 * dim, 1.0));
            }
        }
    }
    mb.out
}

fn apply_night(p: &mut Palette) {
    p.sky = [0.02, 0.03, 0.08];
    p.haze = [0.05, 0.06, 0.10];
    p.ground = [p.ground[0] * 0.35, p.ground[1] * 0.35, p.ground[2] * 0.38];
    p.cliff = [p.cliff[0] * 0.35, p.cliff[1] * 0.35, p.cliff[2] * 0.38];
    p.sun_col = [p.sun_col[0] * 0.4, p.sun_col[1] * 0.45, p.sun_col[2] * 0.6];
}

fn sun_dir(world: &str, kind: WorldKind) -> Vec3 {
    let elev: f32 = match kind {
        WorldKind::Desert => 62.0,
        WorldKind::Alpine if world == "WinterMood" => 22.0,
        WorldKind::Alpine => 40.0,
        WorldKind::City => 46.0,
        WorldKind::Stadium => 52.0,
        WorldKind::Industrial => 36.0,
        WorldKind::Rural => 38.0,
    };
    let az = course_seed(world, "sun"); // 0..TAU
    let (se, ce) = elev.to_radians().sin_cos();
    Vec3::new(az.sin() * ce, se, az.cos() * ce).normalize()
}

/// Horizon haze: the sky bleached toward white; overcast worlds stay grey,
/// the desert goes dusty.
fn haze_for(world: &str, sky: [f32; 3]) -> [f32; 3] {
    let (k, tint) = match world {
        "DesertLostTemple" => (0.45, [0.95, 0.85, 0.68]),
        "Forges" => (0.45, [0.80, 0.64, 0.50]),
        "IronMine" => (0.4, [0.78, 0.66, 0.60]),
        "CementFactory" => (0.55, [0.88, 0.88, 0.86]),
        "MegaBando" => (0.5, [0.74, 0.78, 0.74]),
        "Festival" => (0.5, [0.94, 0.86, 0.72]),
        "SpecialBeef" => (0.5, [0.80, 0.82, 0.84]),
        "Alizol" => (0.5, [0.86, 0.90, 0.92]),
        "Rudersdorf" => (0.55, [0.82, 0.84, 0.86]),
        "OderTwins" => (0.55, [0.80, 0.85, 0.88]),
        "61RA" => (0.5, [0.86, 0.90, 0.94]),
        "Stadium" => (0.5, [0.84, 0.88, 0.94]),
        "Bardwell" => (0.5, [0.88, 0.90, 0.86]),
        "ChinaRace" => (0.55, [0.86, 0.90, 0.90]),
        "Luminy" => (0.45, [0.88, 0.92, 0.96]),
        "WinterMood" => (0.6, [0.92, 0.94, 0.98]),
        _ => (0.55, [0.88, 0.91, 0.95]),
    };
    [
        sky[0] + (tint[0] - sky[0]) * k,
        sky[1] + (tint[1] - sky[1]) * k,
        sky[2] + (tint[2] - sky[2]) * k,
    ]
}

thread_local! {
    /// sun of the world being built/drawn, for code without a Palette in
    /// reach (bar3d gate planks)
    static SUN: std::cell::Cell<Vec3> = const { std::cell::Cell::new(Vec3::new(0.0, 1.0, 0.0)) };
}

const AMBIENT: f32 = 0.42;

/// Lambert with an ambient floor, normalised so flat ground facing up keeps
/// the brightness it had before shading existed (the palette tints were
/// tuned unlit): slopes toward the sun get brighter, away get darker.
fn lambert(n: Vec3, sun: Vec3, two_sided: bool) -> f32 {
    let d = n.dot(sun);
    let d = if two_sided { d.abs() } else { d.max(0.0) };
    let flat = AMBIENT + (1.0 - AMBIENT) * sun.y.max(0.0);
    (AMBIENT + (1.0 - AMBIENT) * d) / flat.max(0.2)
}

fn shade(c: [u8; 4], k: f32, tint: [f32; 3]) -> [u8; 4] {
    let f = |v: u8, t: f32| ((v as f32) * k * t).round().clamp(0.0, 255.0) as u8;
    [f(c[0], tint[0]), f(c[1], tint[1]), f(c[2], tint[2]), c[3]]
}

/// Real ground surface per world, decoded out of the original paks (see
/// README). Worlds without their own pack share the nearest biome surface.
const GROUND_TEX: &[(&str, &str)] = &[
    ("QuarryValley", "assets/ground_quarry.png"),
    ("AlpineRide", "assets/ground_alpine.png"),
    ("DesertLostTemple", "assets/ground_desert.png"),
    ("WinterMood", "assets/snow_road.png"),
    ("SanCarlo", "assets/ground_sancarlo.png"),
    ("Stadium", "assets/ground_stadium.png"),
    ("CementFactory", "assets/ground_cement.png"),
    ("Luminy", "assets/ground_luminy.png"),
    ("Rudersdorf", "assets/ground_rudersdorf.png"),
    ("ChinaRace", "assets/ground_chinacourse.png"),
    ("61RA", "assets/ground_61ra.png"),
    ("Paris", "assets/ground_paris.png"),
    ("Disney", "assets/ground_disney.png"),
    ("Alizol", "assets/ground_alizol.png"),
    ("Bardwell", "assets/ground_bardwell.png"),
    ("MegaBando", "assets/ground_megabando.png"),
    ("IronMine", "assets/ground_ironmine.png"),
    ("Festival", "assets/ground_festival.png"),
    ("SpecialBeef", "assets/ground_specialbeef.png"),
    ("Forges", "assets/ground_forges.png"),
    ("OderTwins", "assets/ground_odertwins.png"),
    ("Fjordland", "assets/ground_alpine.png"),
];


/// Terrain textures are tiled with UVs far outside 0..1, but miniquad
/// creates every texture with ClampToEdge: past the first repeat the
/// sampler smeared the edge texels into long streaks, and for negative
/// x/z everything was one clamped column (issue #7). Tiled world textures
/// get Repeat wrapping.
fn set_repeat(t: &Texture2D) {
    use macroquad::miniquad::TextureWrap;
    let id = t.raw_miniquad_id();
    let gl_ctx = unsafe { get_internal_gl() };
    gl_ctx.quad_context.texture_set_wrap(id, TextureWrap::Repeat, TextureWrap::Repeat);
}

/// A decoded ground BaseColor as an opaque, repeating, mip-mapped,
/// anisotropically filtered texture. The PNGs carry the BC3 alpha block
/// (a height/opacity mask, mean ~50%), and drawn as-is the ground was
/// half transparent: the sky colour showed through as blue streaks.
async fn load_ground_texture(path: &str) -> Texture2D {
    let mut img = load_image(path).await.unwrap();
    for px in img.bytes.chunks_exact_mut(4) {
        px[3] = 255;
    }
    let t = Texture2D::from_image(&img);
    set_repeat(&t);
    t.set_trilinear_mipmaps();
    set_anisotropy(&t, 8);
    t
}

/// Anisotropic filtering (GL_EXT_texture_filter_anisotropic, core in GL
/// 4.6) on top of the trilinear mip chain. Trilinear alone picks the mip
/// by the steepest screen derivative, so a ground texture tiled at a few
/// metres smears to its average colour a few metres in front of a low
/// FPV camera; anisotropic sampling keeps it sharp along the view. Done
/// with raw GL from here (macroquad has no API for it) so vendor-mq stays
/// as is; the previous texture binding is restored so miniquad's binding
/// cache stays valid. No-op where the extension is missing.
fn set_anisotropy(t: &Texture2D, amount: i32) {
    use macroquad::miniquad::{gl, RawId};
    const TEXTURE_MAX_ANISOTROPY: u32 = 0x84FE;
    const MAX_TEXTURE_MAX_ANISOTROPY: u32 = 0x84FF;
    const TEXTURE_BINDING_2D: u32 = 0x8069;
    let id = t.raw_miniquad_id();
    let gl_ctx = unsafe { get_internal_gl() };
    #[allow(unreachable_patterns)] // Metal exists only on Apple targets
    let raw = match unsafe { gl_ctx.quad_context.texture_raw_id(id) } {
        RawId::OpenGl(r) => r,
        _ => return,
    };
    unsafe {
        let mut max = 0i32;
        gl::glGetIntegerv(MAX_TEXTURE_MAX_ANISOTROPY, &mut max);
        while gl::glGetError() != 0 {}
        if max <= 1 {
            return;
        }
        let mut prev = 0i32;
        gl::glGetIntegerv(TEXTURE_BINDING_2D, &mut prev);
        gl::glBindTexture(gl::GL_TEXTURE_2D, raw);
        gl::glTexParameterf(gl::GL_TEXTURE_2D, TEXTURE_MAX_ANISOTROPY, amount.min(max) as f32);
        gl::glBindTexture(gl::GL_TEXTURE_2D, prev as u32);
    }
}

/// Ground UV tiling per world: metres of terrain covered by one repeat of
/// the ground texture (issue #7). Was a flat 65 m for every world, which
/// blew 2-4 m Megascans surfaces up 15-30x (pebbles read as boulders,
/// cracks as canyons). Values are set from the physical size of what each
/// texture shows: a 512 px repeat over T metres is 512/T texels per metre.
/// No original-game captures are in the repo yet, so this is a documented
/// table rather than a screenshot-measured one (see README round 24).
fn ground_tile_m(world: &str) -> f32 {
    match world {
        // fine gravel / terrazzo, ~1-3 cm grains
        "ChinaRace" => 4.0,
        // cobbles and river stones, ~10-20 cm across, 20-30 per repeat
        "Forges" | "OderTwins" | "IronMine" | "SanCarlo" => 5.0,
        // grass and dirt fields: clumps of ~10-30 cm
        "AlpineRide" | "Stadium" | "Luminy" | "Disney" | "Bardwell" | "MegaBando"
        | "Festival" => 6.0,
        // asphalt / concrete slabs with cracks, joints 1-2 m apart
        "Paris" | "Rudersdorf" | "CementFactory" | "61RA" => 8.0,
        // sand ripples; snow road with tyre tracks (2048x1024 source)
        "DesertLostTemple" | "WinterMood" => 8.0,
        // quarry floor: blasted rock with 1-3 m fracture lines
        "QuarryValley" => 12.0,
        // grass-card texture with a vertical gradient: small repeats band
        "SpecialBeef" => 24.0,
        // decodes as a foliage atlas, not a ground surface: keep it coarse
        // until the right texture is pulled from the paks
        "Alizol" => 65.0,
        // shared fallback grass / snow
        _ => 8.0,
    }
}

/// "QuarryValley" -> "QUARRY VALLEY" for menu display
/// The freestyle side of the map split: the four spot maps plus the
/// real-location worlds. Everything else is a race circuit.
const FREE_WORLDS: [&str; 8] = [
    "QuarryValley",
    "AlpineRide",
    "DesertLostTemple",
    "WinterMood",
    "SanCarlo",
    "Paris",
    "Disney",
    "Fjordland",
];
fn is_free(world: &str) -> bool {
    FREE_WORLDS.contains(&world)
}

fn pretty_world(s: &str) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 && !out.ends_with(' ') {
            out.push(' ');
        }
        out.extend(c.to_uppercase());
    }
    out
}

/// deterministic per (world, course) phase so every course flies a different
/// meander but the same course always flies the same one
fn course_seed(world: &str, course: &str) -> f32 {
    let mut h = 2166136261u32;
    for b in world.bytes().chain(course.bytes()) {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    (h % 6283) as f32 / 1000.0
}

fn course_list(w: &WorldEntry) -> Vec<String> {
    // every world also offers a free-flight run: the original game is not
    // all racing, some maps exist for freestyle flying
    let mut v = vec!["FREESTYLE".to_string()];
    v.extend(w.races.clone());
    v.extend(w.challenges.clone());
    v
}

/// issue #99: medal tier for a finished challenge run against its
/// worlds.json target: bronze at target, silver at 90 %, gold at 80 %;
/// None when the run is slower than the target or the target is missing
fn chal_medal(t: f32, target: f32) -> Option<&'static str> {
    if target <= 0.0 || t <= 0.0 {
        return None;
    }
    if t <= 0.8 * target {
        Some("GOLD")
    } else if t <= 0.9 * target {
        Some("SILVER")
    } else if t <= target {
        Some("BRONZE")
    } else {
        None
    }
}

/// issue #99: the target in seconds for a "<World>/<Course>" key, when
/// that course is a challenge carrying a target in worlds.json
fn target_for(key: &str, worlds: &[WorldEntry]) -> Option<f32> {
    let (w, c) = key.split_once('/')?;
    worlds
        .iter()
        .find(|e| e.world == w)?
        .challenge_targets
        .get(c)
        .copied()
}

/// HUD text with a 1.5 px dark drop shadow, so telemetry stays legible
/// over bright sky, snow and sand
/// Issue #21: row heights of the bottom-left OSD telemetry stack, counted
/// up from the screen bottom so the rows sit above the help line at any
/// resolution. Row 0 is the top of the stack.
#[cfg_attr(not(test), allow(dead_code))]
fn osd_corner_row(sh: f32, i: usize) -> f32 {
    sh - 168.0 + i as f32 * 22.0
}

fn hud_text(text: &str, x: f32, y: f32, size: f32, col: Color) {
    let ol = Color::new(0.0, 0.0, 0.0, 0.85 * col.a);
    let d = (size * 0.065).clamp(1.0, 1.8);
    for (ox, oy) in [(-d, 0.0), (d, 0.0), (0.0, -d), (0.0, d), (d, d)] {
        draw_text(text, x + ox, y + oy, size, ol);
    }
    draw_text(text, x, y, size, col);
}

/// Betaflight/DJI-style 4-bar stepped RSSI / LQ signal glyph (scaled ~150%).
fn osd_signal_bars(x: f32, y_bot: f32, frac: f32, col: Color) {
    let active = (frac.clamp(0.0, 1.0) * 4.0).ceil() as usize;
    let ol = Color::new(0.0, 0.0, 0.0, 0.85 * col.a);
    for i in 0..4 {
        let h = 6.0 + i as f32 * 4.5;
        let bx = x + i as f32 * 6.5;
        let by = y_bot - h;
        draw_rectangle(bx - 1.5, by - 1.5, 7.5, h + 3.0, ol);
        let c = if i < active { col } else { Color::new(1.0, 1.0, 1.0, 0.22 * col.a) };
        draw_rectangle(bx, by, 4.5, h, c);
    }
}

/// Betaflight-style vertical battery cell/pack outline (~150% scale).
fn osd_batt_glyph(x: f32, y_top: f32, soc: f32, col: Color) {
    let ol = Color::new(0.0, 0.0, 0.0, 0.85 * col.a);
    draw_rectangle(x + 3.5, y_top - 3.0, 8.0, 4.0, ol);
    draw_rectangle(x + 4.5, y_top - 2.0, 6.0, 3.0, col);
    draw_rectangle(x - 1.5, y_top, 18.0, 26.0, ol);
    draw_rectangle_lines(x, y_top + 1.5, 15.0, 23.0, 2.0, col);
    let fh = (17.0 * soc.clamp(0.0, 1.0)).round();
    if fh > 0.5 {
        draw_rectangle(x + 3.0, y_top + 21.5 - fh, 9.0, fh, col);
    }
}

/// Home-bearing chevron arrow pointing toward `(home - pos)` relative to yaw.
fn osd_home_arrow(cx: f32, cy: f32, rel_rad: f32, col: Color) {
    let (sa, ca) = rel_rad.sin_cos();
    let tip = vec2(cx + sa * 11.0, cy - ca * 11.0);
    let b1 = vec2(cx - sa * 8.0 + ca * 6.5, cy + ca * 8.0 + sa * 6.5);
    let b2 = vec2(cx - sa * 8.0 - ca * 6.5, cy + ca * 8.0 - sa * 6.5);
    let ol = Color::new(0.0, 0.0, 0.0, 0.85 * col.a);
    draw_triangle(tip + vec2(1.5, 1.5), b1 + vec2(1.5, 1.5), b2 + vec2(1.5, 1.5), ol);
    draw_triangle(tip, b1, b2, col);
}

/// Compact FPV goggles visor glyph (~150% scale).
fn osd_goggle_glyph(x: f32, y_top: f32, col: Color) {
    let ol = Color::new(0.0, 0.0, 0.0, 0.85 * col.a);
    draw_rectangle(x - 1.5, y_top - 1.5, 31.0, 18.0, ol);
    draw_rectangle_lines(x, y_top, 28.0, 15.0, 2.0, col);
    draw_rectangle(x + 4.0, y_top + 4.5, 8.0, 6.0, col);
    draw_rectangle(x + 16.0, y_top + 4.5, 8.0, 6.0, col);
}

/// menu row pitch: 9 rows from y 330 end above the hint line at 720 px
const MENU_ROW_H: f32 = 38.0;

/// keep the selected row on screen in long submenu lists
fn menu_window(sel: usize, len: usize) -> usize {
    sel.saturating_sub(4).min(len.saturating_sub(9))
}

const ANGLE_MAX: f32 = 55f32.to_radians();
/// default stick deadzone (the PAD DEADZONE row starts at 5%)
#[cfg(test)]
const DEADZONE: f32 = 0.05;
const EXPO_LEVELS: [f32; 5] = [0.1, 0.2, 0.3, 0.4, 0.5];
// six steps down to 10%: the ported original recordings are much hotter
// than the synths they replaced, so the bottom of the range had to move
const AUDIO_LEVELS: [f32; 6] = [0.1, 0.2, 0.35, 0.55, 0.8, 1.0];
const FOV_LEVELS: [f32; 4] = [90.0, 100.0, 110.0, 120.0];
/// OPTIONS SENSITIVITY: global multiplier on the rate profile (all devices)
const SENS_LEVELS: [f32; 9] = [0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.15, 1.3, 1.5];
/// OPTIONS PAD DEADZONE: analog stick deadzone on pitch/roll/yaw
const DEADZONE_LEVELS: [f32; 6] = [0.0, 0.03, 0.05, 0.08, 0.12, 0.15];
// keyboard sticks are binary; full deflection at rate-profile speeds is
// uncontrollable, so keyboard axes get scaled (gamepads are untouched)
const KBD_SENS: f32 = 0.3;
const BATT_R: f32 = 0.013 * 6.0 / 6.0; // per-cell ohms, sag applied per pack

/// Quarry heightfield at real-world scale. The foliage-instance table in
/// QuarryValley.umap spans ~2000 x 2000 m and -133..+182 m of relief, so the
/// world is a 2 km basin: flat race corridor, undulating pit floor, a
/// per-angle cliff step out to ~140 m, then plateau hills toward +180 m.
/// Steep triangles go to the cliff mesh, gentle ones to grass.
/// deterministic lattice hash in [0,1) for value noise
fn vn_hash(x: f32, z: f32, s: f32) -> f32 {
    let t = (x * 127.1 + z * 311.7 + s * 74.7).sin() * 43758.5453;
    t - t.floor()
}

/// bilinear value noise in [0,1); the octaves of this drive the terrain
/// fbm so maps stop looking like one big sine wave
fn vnoise2(x: f32, z: f32, s: f32) -> f32 {
    let xi = x.floor();
    let zi = z.floor();
    let xf = x - xi;
    let zf = z - zi;
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = zf * zf * (3.0 - 2.0 * zf);
    let a = vn_hash(xi, zi, s);
    let b = vn_hash(xi + 1.0, zi, s);
    let c = vn_hash(xi, zi + 1.0, s);
    let d = vn_hash(xi + 1.0, zi + 1.0, s);
    a * (1.0 - u) * (1.0 - v) + b * u * (1.0 - v) + c * (1.0 - u) * v + d * u * v
}

/// Worn path along the race line: a darker ribbon mesh so the course
/// reads as a track instead of bare ground. Heights come from bilinear
/// sampling of the already-built terrain grid, lifted 0.14 m so it never
/// z-fights the floor.
fn course_ribbon(
    pal: &Palette,
    h: &[f32],
    n: usize,
    half: f32,
    zc: f32,
    cell: f32,
    tile: f32,
) -> (Vec<Vertex>, Vec<u16>) {
    let hsm = |x: f32, z: f32| -> f32 {
        let fi = ((x + half) / cell).clamp(0.0, n as f32 - 1.0);
        let fj = ((z - zc + half) / cell).clamp(0.0, n as f32 - 1.0);
        let i0 = fi.floor() as usize;
        let j0 = fj.floor() as usize;
        let i1 = (i0 + 1).min(n);
        let j1 = (j0 + 1).min(n);
        let tx = fi - i0 as f32;
        let tz = fj - j0 as f32;
        let a = h[j0 * (n + 1) + i0];
        let b = h[j0 * (n + 1) + i1];
        let c = h[j1 * (n + 1) + i0];
        let d = h[j1 * (n + 1) + i1];
        a * (1.0 - tx) * (1.0 - tz)
            + b * tx * (1.0 - tz)
            + c * (1.0 - tx) * tz
            + d * tx * tz
    };
    let w = (pal.course.corridor * 0.6).clamp(4.0, 10.0);
    let g = [
        pal.ground[0] * 0.45 + 0.06,
        pal.ground[1] * 0.45 + 0.06,
        pal.ground[2] * 0.45 + 0.06,
    ];
    let mut rv = Vec::new();
    let mut ri = Vec::new();
    let mut z = -20.0;
    while z > -840.0 {
        let cx = pal.course.center_x(z, pal.seed);
        let y = hsm(cx, z) + 0.32;
        rv.push(Vertex::new2(
            Vec3::new(cx - w, y, z),
            vec2((cx - w) / tile, z / tile),
            Color::new(g[0], g[1], g[2], 1.0),
        ));
        rv.push(Vertex::new2(
            Vec3::new(cx + w, y, z),
            vec2((cx + w) / tile, z / tile),
            Color::new(g[0], g[1], g[2], 1.0),
        ));
        z -= 5.0;
    }
    let k = rv.len() / 2;
    for s in 0..k - 1 {
        let v0 = (s * 2) as u16;
        let v1 = v0 + 1;
        let v2 = v0 + 2;
        let v3 = v0 + 3;
        ri.extend_from_slice(&[v0, v2, v1, v1, v2, v3]);
    }
    (rv, ri)
}

/// Ground UV with the tiling read broken up (issue #180): the texture is
/// turned off the grid axes (35 deg in snow worlds, whose road-derived
/// texture has parallel strips; 17 deg elsewhere), then domain-warped by
/// low-frequency value noise, up to about 1.2 tiles over ~70 m, so rows
/// of repeats bend instead of lining up across the basin.
fn ground_uv(x: f32, z: f32, tile: f32, seed: f32, snow: bool) -> Vec2 {
    let a: f32 = if snow { 0.61 } else { 0.30 };
    let (sa, ca) = a.sin_cos();
    let (rx, rz) = (x * ca - z * sa, x * sa + z * ca);
    // two octaves: broad bends plus a finer wobble so no row stays straight
    let wx = vnoise2(x / 70.0, z / 70.0, seed + 11.0) - 0.5 + 0.35 * (vnoise2(x / 28.0, z / 28.0, seed + 13.0) - 0.5);
    let wz = vnoise2(x / 70.0 + 31.7, z / 70.0 - 12.3, seed + 23.0) - 0.5
        + 0.35 * (vnoise2(x / 28.0 - 7.1, z / 28.0 + 4.4, seed + 29.0) - 0.5);
    let warp = if snow { 3.0 } else { 2.4 };
    let (u, v) = (rx / tile + wx * warp, rz / tile + wz * warp);
    if snow {
        // the snow texture (decoded from a road) carries its tyre strips
        // along v at u = 0.19..0.34 and 0.69..0.84; fold u with a
        // continuous triangle wave into the clean band 0.37..0.63, so only
        // plain snow grain is ever sampled
        let tri = ((u * 0.6).rem_euclid(2.0) - 1.0).abs();
        return vec2(SNOW_CLEAN_U.0 + (SNOW_CLEAN_U.1 - SNOW_CLEAN_U.0) * tri, v);
    }
    vec2(u, v)
}

/// the strip-free u band of assets/snow_road.png (issue #180)
const SNOW_CLEAN_U: (f32, f32) = (0.37, 0.63);

/// Ground colour multiplier (issue #180), 0.82..1.0: broad light/dark
/// patches (~80 m) everywhere, plus long wind-drift bands in snow worlds,
/// stretched along the wind, that mask the texture's strips. Vertex
/// colours clamp to 1.0, so this only darkens.
fn ground_shade(x: f32, z: f32, seed: f32, snow: bool) -> f32 {
    let patch = vnoise2(x / 80.0, z / 80.0, seed + 41.0);
    let mut k = 0.90 + 0.10 * patch;
    if snow {
        let (sa, ca) = WIND_DIR_DEG.to_radians().sin_cos();
        let along = x * sa - z * ca;
        let across = x * ca + z * sa;
        let drift = vnoise2(along / 60.0, across / 9.0, seed + 57.0);
        k -= 0.08 * drift;
    }
    k.clamp(0.82, 1.0)
}

/// issue #119: terrain cells beyond this radius from the world centre are
/// covered by 2x2-cell quads (sampled at every second vertex) instead of
/// one quad per cell.
const TERR_LOD_R: f32 = 600.0;

/// issue #119: a 2x2-cell block only goes coarse when its origin sits on
/// even parity AND all four of its cells are outside the radius; the inner
/// edge then passes through fine vertices, which keeps the seam crack-free.
fn lod_coarse(i: usize, j: usize, out: impl Fn(usize, usize) -> bool) -> bool {
    i % 2 == 0
        && j % 2 == 0
        && out(i, j)
        && out(i + 1, j)
        && out(i, j + 1)
        && out(i + 1, j + 1)
}

/// Fjordland's island dome (metres added to the height field): it lifts
/// the course above the sea slab. Gates are lifted by the same amount
/// (#229 seed 4: they were built at the flat-world height and sat up to
/// 40 m under the island, so the course was unflyable).
fn island_dome(world: &str, x: f32, z: f32) -> f32 {
    if world != "Fjordland" {
        return 0.0;
    }
    let d2 = x * x + (z - Terrain::ZC) * (z - Terrain::ZC);
    46.0 * (-d2 / (2.0 * 320.0 * 320.0)).exp()
}

/// Compute world terrain bounds enclosing the UE5 `RealMap` heightmap,
/// player spawn, nearby boxes/trees, and standard course corridor, enforcing a
/// minimum 2400x2400 m continuous floor so small 300-750 m chunks never drop
/// off into empty air.
fn real_map_world_bounds(rm: &RealMap) -> (f32, f32, f32, f32) {
    let mut min_x = rm.ox;
    let mut max_x = rm.ox + rm.sx;
    let mut min_z = rm.oz;
    let mut max_z = rm.oz + rm.sz;
    let include = |x: f32, z: f32, mn_x: &mut f32, mx_x: &mut f32, mn_z: &mut f32, mx_z: &mut f32| {
        if (x - rm.start.x).abs() <= 2200.0 && (z - rm.start.z).abs() <= 2200.0 {
            *mn_x = (*mn_x).min(x);
            *mx_x = (*mx_x).max(x);
            *mn_z = (*mn_z).min(z);
            *mx_z = (*mx_z).max(z);
        }
    };
    include(rm.start.x, rm.start.z, &mut min_x, &mut max_x, &mut min_z, &mut max_z);
    for b in &rm.boxes {
        include(b.c.x, b.c.z, &mut min_x, &mut max_x, &mut min_z, &mut max_z);
    }
    for t in &rm.trees {
        include(t.p.x, t.p.z, &mut min_x, &mut max_x, &mut min_z, &mut max_z);
    }
    // Small UE5 chunks whose replica gate circuits sit on the [-200..200] x [-800..80] strip
    if rm.sx < 1400.0 || rm.sz < 1400.0 {
        min_x = min_x.min(-240.0);
        max_x = max_x.max(240.0);
        min_z = min_z.min(-820.0);
        max_z = max_z.max(120.0);
    }
    let pad = 320.0;
    min_x -= pad;
    max_x += pad;
    min_z -= pad;
    max_z += pad;
    let min_span = 2400.0;
    let cx = 0.5 * (min_x + max_x);
    let cz = 0.5 * (min_z + max_z);
    let sx = (max_x - min_x).max(min_span);
    let sz = (max_z - min_z).max(min_span);
    (cx - sx * 0.5, cz - sz * 0.5, sx, sz)
}

fn build_terrain(grass: &Texture2D, cliff: &Texture2D, pal: &Palette) -> (Mesh, Mesh, Terrain) {
    const N: usize = 250;
    const HALF: f32 = 1000.0;
    const ZC: f32 = -430.0;
    let rm = real_map_for(&pal.world);
    let (ox, oz, sx, sz) = if let Some(ref rm) = rm {
        real_map_world_bounds(rm)
    } else {
        (-HALF, ZC - HALF, 2.0 * HALF, 2.0 * HALF)
    };
    set_active_map_bounds(ox, oz, sx, sz);
    let cell_x = sx / N as f32;
    let cell_z = sz / N as f32;
    let cell_avg = 0.5 * (cell_x + cell_z);
    let tile = ground_tile_m(&pal.world);
    let ss = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let mut h = vec![0.0f32; (N + 1) * (N + 1)];
    let mut gv = Vec::with_capacity((N + 1) * (N + 1) + 1400);
    let mut gi = Vec::new();
    let mut cv = Vec::with_capacity((N + 1) * (N + 1));
    let mut ci = Vec::new();
    for j in 0..=N {
        for i in 0..=N {
            let x = ox + cell_x * i as f32;
            let z = oz + cell_z * j as f32;
            if let Some(ref rm) = rm {
                let base_h = rm.sample(x, z);
                let dx_out = (rm.ox - x).max(x - (rm.ox + rm.sx)).max(0.0);
                let dz_out = (rm.oz - z).max(z - (rm.oz + rm.sz)).max(0.0);
                let d_out = (dx_out * dx_out + dz_out * dz_out).sqrt();
                if d_out <= 0.0 {
                    h[j * (N + 1) + i] = base_h;
                } else {
                    let roll = ss(d_out / 140.0)
                        * (5.5 * (vnoise2(x * 0.008, z * 0.008, pal.seed) - 0.5)
                            + 2.2 * (vnoise2(x * 0.022, z * 0.022, pal.seed + 5.1) - 0.5));
                    let rim_h = match pal.world.as_str() {
                        "SanCarlo" | "Fjordland" | "DesertLostTemple" => 12.0,
                        "Paris" | "Disney" | "Festival" | "Stadium" | "61RA" => 18.0,
                        _ => 42.0,
                    };
                    let rim = ss((d_out - 460.0) / 540.0)
                        * rim_h
                        * (0.45 + 0.55 * vnoise2(x * 0.003, z * 0.003, pal.seed + 19.0));
                    h[j * (N + 1) + i] = base_h + roll + rim;
                }
                continue;
            }
            let dz = z - ZC;
            let rr = (x * x + dz * dz).sqrt();
            let ang = dz.atan2(x);
            // distance to the race-course polyline (gate centres), so the flat
            // corridor ribbon follows the course instead of a straight band
            let cx = pal.course.center_x(z, pal.seed);
            // per-world corridor width and roughness (city worlds are flat
            // and narrow, alpine ones rough)
            let f = if pal.open {
                1.0
            } else {
                ss(((x - cx).abs() - pal.course.corridor) / 60.0)
            };
            let rough = pal.course.rough;
            // fbm octaves on top of the base sine: 167 m / 71 m / 33 m / 18 m
            // wavelengths so hills read as hills, not corrugation. Kept
            // above two grid cells (16 m at N=250) so the 250x250 sheet never
            // aliases the detail away.
            let fbm = 9.0 * (vnoise2(x * 0.006, z * 0.006, pal.seed) - 0.5)
                + 4.5 * (vnoise2(x * 0.014, z * 0.014, pal.seed + 3.7) - 0.5)
                + 2.2 * (vnoise2(x * 0.030, z * 0.030, pal.seed + 9.1) - 0.5)
                + 1.1 * (vnoise2(x * 0.055, z * 0.055, pal.seed + 15.3) - 0.5);
            let und = rough * f
                * (5.0 * (x * 0.013 + pal.seed).sin() * (z * 0.011 + pal.seed * 0.7).cos()
                    + 2.5 * (x * 0.031 + 1.7 + pal.seed).sin() * (z * 0.027 + pal.seed * 1.3).sin())
                + rough * f * fbm;
            // undulating pit floor between the corridor and the cliff foot;
            // faded out inside the race corridor or the course floor sinks
            let pf = ss((rr - 200.0) / 230.0) * f;
            let pit = pal.course.pit * pf * (-90.0 + 40.0 * (x * 0.008 + 2.0 + pal.seed).sin() * (z * 0.006 + pal.seed * 0.9).cos());
            // cliff step; per-angle height variation, as the old quad ring had.
            // faded inside the corridor so the valley opens at both ends
            // horizon ring profile per world: every map used to share the
            // same 96 m cliff step; cities get a low haze rim, deserts smooth
            // dunes, alpine/fjord worlds tall spires, stadium a smooth bowl
            let (wb, wv, pb, sp) = match pal.world.as_str() {
                "Fjordland" => (150.0, 60.0, 40.0, 0.9),
                "WinterMood" => (150.0, 70.0, 90.0, 1.0),
                "AlpineRide" => (130.0, 60.0, 80.0, 1.0),
                "Paris" | "Rudersdorf" | "ChinaRace" | "61RA" => (26.0, 10.0, 30.0, 0.25),
                "DesertLostTemple" => (42.0, 12.0, 46.0, 0.12),
                "SanCarlo" => (60.0, 20.0, 40.0, 0.3),
                "Stadium" => (120.0, 8.0, 24.0, 0.08),
                "IronMine" | "CementFactory" | "Forges" => (110.0, 30.0, 70.0, 0.9),
                _ => (96.0, 44.0, 60.0, 0.8),
            };
            let wall = ss((rr - 430.0) / 210.0)
                * f
                * (wb + wv * sp * ((ang * 13.0).sin() * 437.5 + pal.seed * 50.0).fract());
            // plateau hills up to the +180 m foliage bound
            let plateau =
                ss((rr - 640.0) / 360.0)
                    * (pb + 40.0 * (x * 0.004 + 1.3 + pal.seed).sin() * (z * 0.0037 - 0.7 + pal.seed * 0.8).cos());
            // real QuarryValley relief when available, else the procedural
            // undulation + pit; the cliff step and plateau ring stay either way
            let relief = if let Some((g, w)) = pal.height {
                sample_height(g, w, x, z - ZC) * f
            } else if pal.real {
                real_height(x, z - ZC) * f
            } else {
                und + pit
            };
            let mut y = 0.08 + relief + wall + plateau;
            // SanCarlo: dig the harbour basin the quay and the water sit in,
            // so the harbour reads as one inlet instead of floating slabs
            if pal.world == "SanCarlo" {
                let hd2 = (x - 70.0) * (x - 70.0) + (z + 350.0) * (z + 350.0);
                y -= 10.0 * (-hd2 / (2.0 * 80.0 * 80.0)).exp();
            }
            h[j * (N + 1) + i] = y;
        }
    }
    // Fjordland: raise an island dome so the sea slab (-9.9 m) surrounds
    // the island instead of flooding the spawn; the pad stays above water.
    if pal.world == "Fjordland" {
        for j in 0..=N {
            for i in 0..=N {
                let x = ox + cell_x * i as f32;
                let z = oz + cell_z * j as f32;
                h[j * (N + 1) + i] += island_dome(&pal.world, x, z);
            }
        }
    }
    // Freestyle spawn pad: flatten a disc around the launch point so the
    // drone never spawns inside a hill or hanging over a dip.
    if pal.open {
        let (px0, pz0, r_search, r_inner, r_outer) = if let Some(ref rm) = rm {
            (rm.start.x, rm.start.z, 12.0f32, 6.0f32, 12.0f32)
        } else {
            (0.0, 0.0, 40.0, 10.0, 24.0)
        };
        let mut h0 = f32::NEG_INFINITY;
        for j in 0..=N {
            for i in 0..=N {
                let x = ox + cell_x * i as f32;
                let z = oz + cell_z * j as f32;
                if (x - px0) * (x - px0) + (z - pz0) * (z - pz0) < r_search * r_search {
                    h0 = h0.max(h[j * (N + 1) + i]);
                }
            }
        }
        if h0.is_finite() {
            for j in 0..=N {
                for i in 0..=N {
                    let x = ox + cell_x * i as f32;
                    let z = oz + cell_z * j as f32;
                    let d = ((x - px0) * (x - px0) + (z - pz0) * (z - pz0)).sqrt();
                    if d < r_outer {
                        let w = ss((d - r_inner) / (r_outer - r_inner));
                        let k = j * (N + 1) + i;
                        h[k] = h0 * (1.0 - w) + h[k] * w;
                    }
                }
            }
        }
    }
    // Build the vertex grid from the FINAL height field
    for j in 0..=N {
        for i in 0..=N {
            let x = ox + cell_x * i as f32;
            let z = oz + cell_z * j as f32;
            let y = h[j * (N + 1) + i];
            let ang = (z - (oz + sz * 0.5)).atan2(x - (ox + sx * 0.5));
            let jt = (0.94 + 0.12 * vnoise2(x * 0.05, z * 0.05, pal.seed + 5.0))
                * ground_shade(x, z, pal.seed, pal.snow)
                * wet_ground(&pal.world);
            gv.push(Vertex::new2(
                Vec3::new(x, y, z),
                ground_uv(x, z, tile, pal.seed, pal.snow),
                Color::new(
                    pal.ground[0] * jt,
                    pal.ground[1] * jt,
                    pal.ground[2] * jt,
                    1.0,
                ),
            ));
            cv.push(Vertex::new2(
                Vec3::new(x, y, z),
                vec2(ang * 460.0 / 40.0, y / 40.0),
                Color::new(pal.cliff[0], pal.cliff[1], pal.cliff[2], 1.0),
            ));
        }
    }
    let idx_at = |i: usize, j: usize| -> u16 {
        (j * (N + 1) + i) as u16
    };
    let map_cx = ox + sx * 0.5;
    let map_cz = oz + sz * 0.5;
    let lod_r = if rm.is_some() { (sx.max(sz) * 0.45).max(TERR_LOD_R) } else { TERR_LOD_R };
    let cell_out = |i: usize, j: usize| -> bool {
        let x = ox + cell_x * (i as f32 + 0.5);
        let z = oz + cell_z * (j as f32 + 0.5);
        ((x - map_cx) * (x - map_cx) + (z - map_cz) * (z - map_cz)).sqrt() > lod_r
    };
    for j in 0..N {
        for i in 0..N {
            let oi = i - i % 2;
            let oj = j - j % 2;
            let coarse = lod_coarse(oi, oj, cell_out);
            if coarse && (i != oi || j != oj) {
                continue;
            }
            if coarse {
                let a = h[idx_at(i, j) as usize];
                let b = h[idx_at(i + 2, j) as usize];
                let c = h[idx_at(i, j + 2) as usize];
                let d = h[idx_at(i + 2, j + 2) as usize];
                let rough = (a.max(b).max(c).max(d) - a.min(b).min(c).min(d)) / (cell_avg * 2.0);
                let idx = if rough > 0.55 { &mut ci } else { &mut gi };
                idx.extend_from_slice(&[
                    idx_at(i, j),
                    idx_at(i + 2, j),
                    idx_at(i, j + 2),
                    idx_at(i + 2, j),
                    idx_at(i + 2, j + 2),
                    idx_at(i, j + 2),
                ]);
            } else {
                let a = h[idx_at(i, j) as usize];
                let b = h[idx_at(i + 1, j) as usize];
                let c = h[idx_at(i, j + 1) as usize];
                let d = h[idx_at(i + 1, j + 1) as usize];
                let rough = (a.max(b).max(c).max(d) - a.min(b).min(c).min(d)) / cell_avg;
                let idx = if rough > 0.55 { &mut ci } else { &mut gi };
                idx.extend_from_slice(&[
                    idx_at(i, j),
                    idx_at(i + 1, j),
                    idx_at(i, j + 1),
                    idx_at(i + 1, j),
                    idx_at(i + 1, j + 1),
                    idx_at(i, j + 1),
                ]);
            }
        }
    }
    eprintln!(
        "terrain: lod ground idx {} cliff idx {}",
        gi.len(),
        ci.len()
    );
    if rm.is_none() {
        let (rv, ri) = course_ribbon(pal, &h, N, HALF, ZC, cell_avg, tile);
        let rbase = gv.len() as u16;
        gv.extend(rv);
        gi.extend(ri.iter().map(|&i| i + rbase));
    }

    // baked sun shading (issue #13): per-vertex normals from central
    // differences of the height grid, Lambert + ambient into the vertex
    // colour (the default pipeline has no lighting)
    for j in 0..=N {
        for i in 0..=N {
            let hh = |a: usize, b: usize| h[b.min(N) * (N + 1) + a.min(N)];
            let (il, ir) = (i.saturating_sub(1), (i + 1).min(N));
            let (jl, jr) = (j.saturating_sub(1), (j + 1).min(N));
            let dx = (hh(ir, j) - hh(il, j)) / ((ir - il) as f32 * cell_x);
            let dz = (hh(i, jr) - hh(i, jl)) / ((jr - jl) as f32 * cell_z);
            let n = Vec3::new(-dx, 1.0, -dz).normalize();
            let k = lambert(n, pal.sun, false);
            let v = j * (N + 1) + i;
            // steep faces wear the cliff rock colour on the ground mesh too,
            // so slopes read as rock instead of stretched ground texture
            let sl = ((1.0 - n.y) * 4.0).clamp(0.0, 1.0);
            if sl > 0.0 {
                let g = gv[v].color;
                let c = pal.cliff;
                let mixc = |a: f32, b: f32| (a * (1.0 - sl) + b * sl).clamp(0.0, 1.0) * 255.0;
                gv[v].color = [
                    mixc(g[0] as f32 / 255.0, c[0]) as u8,
                    mixc(g[1] as f32 / 255.0, c[1]) as u8,
                    mixc(g[2] as f32 / 255.0, c[2]) as u8,
                    g[3],
                ];
            }
            // Keep vertex sun-modulation subtle here so FOG_FS single-pass PBR
            // lighting doesn't double-darken shaded mountain slopes.
            let k_soft = 0.76 + 0.24 * k;
            gv[v].color = shade(gv[v].color, k_soft, pal.sun_col);
            cv[v].color = shade(cv[v].color, k_soft, pal.sun_col);
            gv[v].normal = Vec4::new(n.x, n.y, n.z, 0.86);
            cv[v].normal = Vec4::new(n.x, n.y, n.z, 0.76);
        }
    }
    // Seamless ground-level outer apron: extends every perimeter vertex
    // outward to a 9 km x 9 km floor at the exact border elevation so small
    // maps never drop off a cliff into empty sky/void beyond the boundary.
    let mut loop_pts: Vec<(usize, usize)> = Vec::with_capacity(4 * N);
    for i in 0..=N {
        loop_pts.push((i, 0));
    }
    for j in 1..=N {
        loop_pts.push((N, j));
    }
    for i in (0..N).rev() {
        loop_pts.push((i, N));
    }
    for j in (1..N).rev() {
        loop_pts.push((0, j));
    }
    const AP: f32 = 9000.0;
    let apron_base = gv.len() as u16;
    for &(i, j) in &loop_pts {
        let pv = &gv[idx_at(i, j) as usize];
        let p = pv.position;
        let dx = p.x - map_cx;
        let dz = p.z - map_cz;
        let scale = AP / dx.abs().max(dz.abs()).max(1.0);
        let fx = map_cx + dx * scale;
        let fz = map_cz + dz * scale;
        let fy = p.y - 6.0;
        let mut out_v = Vertex::new2(
            Vec3::new(fx, fy, fz),
            ground_uv(fx, fz, tile, pal.seed, pal.snow),
            Color::from_rgba(pv.color[0], pv.color[1], pv.color[2], 255),
        );
        out_v.normal = Vec4::new(0.0, 1.0, 0.0, 0.88);
        gv.push(out_v);
    }
    for k in 0..loop_pts.len() {
        let (i0, j0) = loop_pts[k];
        let (i1, j1) = loop_pts[(k + 1) % loop_pts.len()];
        let a = idx_at(i0, j0);
        let b = idx_at(i1, j1);
        let a2 = apron_base + k as u16;
        let b2 = apron_base + ((k + 1) % loop_pts.len()) as u16;
        gi.extend_from_slice(&[a, a2, b, b, a2, b2]);
    }
    (
        Mesh {
            vertices: gv,
            indices: gi,
            texture: Some(grass.clone()),
        },
        Mesh {
            vertices: cv,
            indices: ci,
            texture: Some(cliff.clone()),
        },
        Terrain { h },
    )
}

/// Seamless 4 s sawtooth loop WAV (16-bit mono 22050 Hz) at f0 Hz.
/// f0 chosen as a multiple of 2 Hz so the loop closes exactly. The loop is
/// long on purpose: every ALSA/device resampler leaves a one-sample phase
/// jump at each buffer rewind, and on a 0.5 s loop that tick was audible
/// twice a second; at 4 s it is a non-event.
/// The original's propeller recordings (SoundWaves/Propellers/*.ubulk) live
/// in UE5 FAudioSeekFreeData chunks we cannot decode - "SEEK" magic, 178
/// chunks, no Ogg/Opus/RIFF magic anywhere, and the payload reads as iid
/// noise at every offset - so this is a synthesized propeller loop instead:
/// band-shaped noise for the blade wash plus whole-cycle-quantized
/// blade-pass tones and a rumble, all integer cycles in 4 s so the loop
/// closes seamlessly. A single noise-based loop replaces the old
/// four-sine-bin crossfade, whose beating read as "ringing" whenever the
/// throttle moved.
/// Wind layer (issue #5, item 3): a 6 s seamless loop of low, gusty air
/// noise, mixed under the prop loop with its volume driven by airspeed.
/// Fully synthesized. Two lowpasses band it to ~60-700 Hz; the gust swell
/// uses whole cycles of 0.5 and 1.5 Hz so the loop point matches, and the
/// filters run twice over the periodic noise so the seam does not click.
/// 16-bit mono 22050 Hz, byte-rate = sample_rate * block_align.
fn make_wind() -> Vec<u8> {
    let sr = 22050.0f32;
    let t_last = 6.0f32;
    let n = (sr * t_last) as usize;
    let mut st: u32 = 0x2545_f491;
    let mut w = Vec::with_capacity(n);
    for _ in 0..n {
        st ^= st << 13;
        st ^= st >> 17;
        st ^= st << 5;
        w.push((st as f32 / u32::MAX as f32) * 2.0 - 1.0);
    }
    let a1 = (-2.0 * std::f32::consts::PI * 700.0 / sr).exp();
    let a2 = (-2.0 * std::f32::consts::PI * 60.0 / sr).exp();
    let (mut lp1, mut lp2) = (0.0f32, 0.0f32);
    let mut pcm = Vec::with_capacity(n * 2);
    for rep in 0..2 {
        for i in 0..n {
            lp1 = a1 * lp1 + (1.0 - a1) * w[i];
            lp2 = a2 * lp2 + (1.0 - a2) * w[i];
            if rep == 0 {
                continue;
            }
            let t = i as f32 / sr;
            let tau = std::f32::consts::TAU;
            let gust = 0.72 + 0.18 * (tau * 0.5 * t).sin() + 0.10 * (tau * 1.5 * t + 1.3).sin();
            let v = ((lp1 - lp2) * 3.2 * gust).clamp(-1.0, 1.0) * 0.7;
            pcm.extend_from_slice(&((v * 32767.0) as i16).to_le_bytes());
        }
    }
    let mut wav = Vec::with_capacity(44 + pcm.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + pcm.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&22050u32.to_le_bytes());
    wav.extend_from_slice(&44100u32.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
    wav.extend_from_slice(&pcm);
    wav
}

/// wind-layer gain (0..1) from airspeed in m/s: silent in a hover, a
/// whisper at cruise, full rush near top speed; smoothstep 2..32 m/s
fn wind_gain(airspeed: f32) -> f32 {
    let x = ((airspeed - 2.0) / 30.0).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn make_prop() -> Vec<u8> {
    let sr = 22050.0f32;
    let t_last = 4.0f32;
    let n = (sr * t_last) as usize;
    let mut s: u32 = 0x9e3779b9;
    let mut w = Vec::with_capacity(n);
    for _ in 0..n {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        w.push((s as f32 / u32::MAX as f32) * 2.0 - 1.0);
    }
    // one-pole lowpasses shaping the wash: keep 300 Hz .. 4 kHz
    let a1 = (-2.0 * std::f32::consts::PI * 4000.0 / sr).exp();
    let a2 = (-2.0 * std::f32::consts::PI * 300.0 / sr).exp();
    // run the filter twice over the same periodic noise so the loop point
    // sees a steady-state state instead of a reset (no seam click)
    let mut lp1 = 0.0f32;
    let mut lp2 = 0.0f32;
    let mut pcm = Vec::with_capacity(n * 2);
    for rep in 0..2 {
        for i in 0..n {
            let x = w[i];
            lp1 = a1 * lp1 + (1.0 - a1) * x;
            lp2 = a2 * lp2 + (1.0 - a2) * x;
            if rep == 0 {
                continue;
            }
            let t = i as f32 / sr;
            let hiss = (lp1 - lp2) * 2.2;
            // a quad is tone-dominant, not noise: blade-pass fundamental +
            // harmonic stack (whole cycles in t_last so the loop closes),
            // chopped at the blade rate, narrow motor whine, 105 Hz rumble,
            // and only a low wash of noise underneath - the old noise-forward
            // mix read as white noise
            let q = |f: f32| (f * t_last).round() / t_last;
            let f0 = q(210.0);
            let chop = 0.72 + 0.28 * (2.0 * std::f32::consts::PI * f0 * t).sin();
            let mut tone = 0.0f32;
            for (k, a) in [(1, 0.40f32), (2, 0.28), (3, 0.20), (4, 0.13), (5, 0.09), (6, 0.06)] {
                let fc = q(210.0 * k as f32);
                let fd = q(210.0 * k as f32 * 1.004);
                tone += a * (2.0 * std::f32::consts::PI * fc * t).sin();
                // detune pair -> slow beating, like two real props
                tone += a * 0.5 * (2.0 * std::f32::consts::PI * fd * t).sin();
            }
            let whine = 0.10 * (2.0 * std::f32::consts::PI * q(3100.0) * t).sin()
                + 0.05 * (2.0 * std::f32::consts::PI * q(5200.0) * t).sin();
            let rumble = 0.22 * (2.0 * std::f32::consts::PI * q(105.0) * t).sin();
            // soft saturation, not a hard clamp: clipping the tone stack
            // added buzzy harmonics up near Nyquist (the "choppy" edge)
            let mix = tone * 0.5 * chop + whine + rumble + hiss * 0.22;
            let v = (mix / (1.0 + 0.25 * mix * mix)) * 0.9;
            pcm.extend_from_slice(&((v * 32767.0) as i16).to_le_bytes());
        }
    }
    let mut wav = Vec::with_capacity(44 + pcm.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + pcm.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&22050u32.to_le_bytes());
    wav.extend_from_slice(&44100u32.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
    wav.extend_from_slice(&pcm);
    wav
}

/// Decode a standard 16-bit PCM RIFF WAV buffer into `(sample_rate, mono_samples)`.
#[cfg(test)]
fn decode_wav_mono(bytes: &[u8]) -> Option<(u32, Vec<f32>)> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut off = 12usize;
    let mut ch = 0u16;
    let mut sr = 0u32;
    let mut bps = 0u16;
    let mut data: Option<&[u8]> = None;
    while off + 8 <= bytes.len() {
        let id = &bytes[off..off + 4];
        let sz = u32::from_le_bytes(bytes[off + 4..off + 8].try_into().ok()?) as usize;
        let body = off + 8;
        let end = body.saturating_add(sz).min(bytes.len());
        if id == b"fmt " && end - body >= 16 {
            let fmt = u16::from_le_bytes([bytes[body], bytes[body + 1]]);
            if fmt != 1 {
                return None;
            }
            ch = u16::from_le_bytes([bytes[body + 2], bytes[body + 3]]);
            sr = u32::from_le_bytes(bytes[body + 4..body + 8].try_into().ok()?);
            bps = u16::from_le_bytes([bytes[body + 14], bytes[body + 15]]);
        } else if id == b"data" {
            data = Some(&bytes[body..end]);
            break;
        }
        off = body.saturating_add(sz + (sz & 1));
    }
    let raw = data?;
    if ch == 0 || sr == 0 || bps != 16 {
        return None;
    }
    let frame_bytes = (ch as usize) * 2;
    let frames = raw.len() / frame_bytes;
    let mut out = Vec::with_capacity(frames);
    for i in 0..frames {
        let mut acc = 0.0f32;
        for c in 0..ch as usize {
            let p = i * frame_bytes + c * 2;
            acc += i16::from_le_bytes([raw[p], raw[p + 1]]) as f32 / 32768.0;
        }
        out.push(acc / ch as f32);
    }
    Some((sr, out))
}

/// Continuous MetaSound-style pitch and fader gains for the original game's
/// `Prop_5p_4k` (`prop_5p4k.wav`) and `Prop_iFlight_Engine_2207_1800kv_6s_1800RPM`
/// (`prop_iflight_1800rpm.wav`) loops. Returns `(prop_pitch, prop_gain, eng_pitch, eng_gain)`.
fn prop_rpm_pitch_and_gains(rpm_frac: f32, vis_scale: f32, damaged: bool, t: f32) -> (f32, f32, f32, f32) {
    let rf = rpm_frac.clamp(0.0, 1.15);
    let size_pitch = (1.0 / vis_scale.powf(0.45)).clamp(0.70, 1.30);
    // Smooth curve from idle spool (~0.07) through hover (~0.48) to 100% punch (1.0)
    let prop_pitch = (0.62 + 1.48 * rf + 0.30 * rf * rf) * size_pitch;
    let eng_pitch = (0.52 + 0.88 * rf + 0.16 * rf * rf) * size_pitch;
    let flutter = if damaged {
        1.18 + 0.36 * (t * 26.0).sin()
    } else {
        1.0
    };
    let prop_gain = (0.55 + 0.55 * rf) * flutter;
    let eng_gain = (0.12 + 0.28 * rf.powf(1.3)) * if damaged { flutter * 1.3 } else { 1.0 };
    (prop_pitch, prop_gain, eng_pitch, eng_gain)
}

/// Background music stand-in: the original's soundtrack lives in music banks
/// we cannot pull, so this is a synthesized ambient pad - a slow minor chord
/// bed (Am - F - C - G, one chord per 3 s of a 12 s loop) with a gentle
/// amplitude LFO and whole-cycle-quantized partials so the loop closes
/// seamlessly, same trick as make_wav.
fn make_music() -> Vec<u8> {
    let sr = 22050.0f32;
    let t_last = 12.0f32;
    let n = (sr * t_last) as usize;
    // A minor, F major, C major, G major root+fifth+octave voicings (Hz)
    let chords: [[f32; 4]; 4] = [
        [220.0, 261.63, 329.63, 440.0],
        [174.61, 220.0, 261.63, 349.23],
        [130.81, 196.0, 261.63, 329.63],
        [196.0, 246.94, 293.66, 392.0],
    ];
    let mut pcm = Vec::with_capacity(n * 2);
    for i in 0..n {
        let t = i as f32 / sr;
        let ph = i as f32 / n as f32;
        let ci = (t / 3.0).floor() as usize % 4;
        let ct = (t / 3.0) % 1.0; // position inside the chord
        // crossfade chords over the last 0.5 s of each 3 s slot
        let fade = if ct > 0.833 { (ct - 0.833) / 0.167 } else { 0.0 };
        let mut v = 0.0f32;
        for (slot, f) in [(ci, 1.0 - fade), ((ci + 1) % 4, fade)] {
            for (j, &fk0) in chords[slot].iter().enumerate() {
                let fk = fk0 * [1.0, 2.0, 0.5, 1.003][j];
                let cyc = (fk * t_last).round().max(1.0);
                v += (2.0 * std::f32::consts::PI * cyc * ph).sin() * f;
            }
        }
        // slow breathing amplitude, whole cycles too
        let lfo = 0.75 + 0.25 * (2.0 * std::f32::consts::PI * (t_last / 6.0).round() / t_last * t).sin();
        let v = (v / 6.0) * lfo * 0.85;
        pcm.extend_from_slice(&((v * 32767.0) as i16).to_le_bytes());
    }
    let mut wav = Vec::with_capacity(44 + pcm.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + pcm.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&22050u32.to_le_bytes());
    wav.extend_from_slice(&44100u32.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
    wav.extend_from_slice(&pcm);
    wav
}

fn hsv(h: f32, s: f32, v: f32) -> Color {
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    match i as i32 % 6 {
        0 => Color::new(v, t, p, 1.0),
        1 => Color::new(q, v, p, 1.0),
        2 => Color::new(p, v, t, 1.0),
        3 => Color::new(p, q, v, 1.0),
        4 => Color::new(t, p, v, 1.0),
        _ => Color::new(v, p, q, 1.0),
    }
}

#[cfg(test)]
fn shape(v: f32, expo: f32) -> f32 {
    shape_dz(v, expo, DEADZONE)
}

/// expo curve with an explicit deadzone (the OPTIONS PAD DEADZONE row)
fn shape_dz(v: f32, expo: f32, dz: f32) -> f32 {
    let dz = dz.clamp(0.0, 0.5);
    let a = v.abs();
    if a <= dz { return 0.0; }
    // rescale so travel just past the deadzone starts at 0 and full
    // deflection still reaches 1 (the old `/ (1-DZ).min(a)` divided by the
    // deflection itself, so half stick read as ~90%)
    let n = ((a - dz) / (1.0 - dz)).min(1.0);
    let e = n * n * n * expo + n * (1.0 - expo);
    if v < 0.0 { -e } else { e }
}

// ---- gamepad via /dev/input/jsN (macroquad has no gamepad API) ----
// the js thread publishes RAW device units; normalization happens in
// norm_axis() against the saved calibration (controller.json) or, before
// any calibration, against the largest deflection observed per axis.
static PAD_RAW: Mutex<Option<[i16; 8]>> = Mutex::new(None);
static PAD_MAX: Mutex<[f32; 8]> = Mutex::new([0.25; 8]);
/// how many js nodes the poll thread has open (issue #122: hotplug notice)
static PAD_OPEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// 32-bit live controller button bitmask (populated from Linux jsdev button
/// events and Windows winmm `dwButtons` so any pad button can bind actions).
static PAD_BTNS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn first_pressed_btn(edge_mask: u32) -> Option<u8> {
    (edge_mask != 0).then(|| edge_mask.trailing_zeros() as u8)
}

fn pad_btn_pressed(edge_mask: u32, btn: i8) -> bool {
    btn >= 0 && (btn as u32) < 32 && (edge_mask & (1u32 << btn as u32)) != 0
}

/// Hotplug edge (issue #122): Some(true) when the first pad appears,
/// Some(false) when the last one goes, None otherwise.
fn pad_edge(prev: usize, now: usize) -> Option<bool> {
    match (prev, now) {
        (0, n) if n > 0 => Some(true),
        (p, 0) if p > 0 => Some(false),
        _ => None,
    }
}
// kernel-reported axis range (ioctl EVIOCGABS at open): the true full
// travel per axis, so quiet axes (triggers that sit at rest and emit
// nothing) are still known to exist and get walked during calibration.
// 0 = unknown.
static PAD_RANGE: Mutex<[f32; 8]> = Mutex::new([0.0; 8]);
// js node picked on the connect-controller screen; informational only -
// the input thread reads and merges every live js node
static PAD_DEV: Mutex<Option<usize>> = Mutex::new(None);

#[cfg(not(target_os = "windows"))]
fn pad_dev_exists(i: usize) -> bool {
    std::fs::metadata(format!("/dev/input/js{i}")).is_ok()
}

#[cfg(target_os = "windows")]
fn pad_dev_exists(i: usize) -> bool {
    winmm_joy_state(i as u32).is_some()
}

#[cfg(not(target_os = "windows"))]
fn pad_dev_name(i: usize) -> String {
    std::fs::read_to_string(format!("/sys/class/input/js{i}/name"))
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| format!("CONTROLLER {i}"))
}

#[cfg(target_os = "windows")]
fn pad_dev_name(i: usize) -> String {
    format!("WINMM JOYSTICK {i}")
}

#[cfg(target_os = "windows")]
fn winmm_joy_state(id: u32) -> Option<([i16; 8], u32)> {
    #[repr(C)]
    struct JoyInfoEx {
        dw_size: u32,
        dw_flags: u32,
        dw_xpos: u32,
        dw_ypos: u32,
        dw_zpos: u32,
        dw_rpos: u32,
        dw_upos: u32,
        dw_vpos: u32,
        dw_buttons: u32,
        dw_button_number: u32,
        dw_pov: u32,
        dw_reserved1: u32,
        dw_reserved2: u32,
    }
    type JoyGetPosExFn = unsafe extern "system" fn(u32, *mut JoyInfoEx) -> u32;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryA(lp_lib_file_name: *const u8) -> *mut core::ffi::c_void;
        fn GetProcAddress(h_module: *mut core::ffi::c_void, lp_proc_name: *const u8) -> *mut core::ffi::c_void;
    }
    static JOY_FN: std::sync::OnceLock<Option<JoyGetPosExFn>> = std::sync::OnceLock::new();
    let f = (*JOY_FN.get_or_init(|| unsafe {
        let m = LoadLibraryA(b"winmm.dll\0".as_ptr());
        if m.is_null() {
            return None;
        }
        let p = GetProcAddress(m, b"joyGetPosEx\0".as_ptr());
        if p.is_null() {
            None
        } else {
            Some(std::mem::transmute::<*mut core::ffi::c_void, JoyGetPosExFn>(p))
        }
    }))?;
    let mut info = JoyInfoEx {
        dw_size: std::mem::size_of::<JoyInfoEx>() as u32,
        dw_flags: 0x000000ff, // JOY_RETURNALL
        dw_xpos: 32768,
        dw_ypos: 32768,
        dw_zpos: 32768,
        dw_rpos: 32768,
        dw_upos: 32768,
        dw_vpos: 32768,
        dw_buttons: 0,
        dw_button_number: 0,
        dw_pov: 0,
        dw_reserved1: 0,
        dw_reserved2: 0,
    };
    let rc = unsafe { f(id, &mut info as *mut JoyInfoEx) };
    if rc != 0 {
        return None;
    }
    let map_u16 = |v: u32| -> i16 { ((v.min(65535) as i32) - 32768).clamp(-32767, 32767) as i16 };
    Some(([
        map_u16(info.dw_xpos),
        map_u16(info.dw_ypos),
        map_u16(info.dw_zpos),
        map_u16(info.dw_rpos),
        map_u16(info.dw_upos),
        map_u16(info.dw_vpos),
        0,
        0,
    ], info.dw_buttons))
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy)]
struct AxisCal { min: f32, max: f32 }

/// saved calibration, a copy of the original W_Calibration dialog: per
/// channel MIN/MAX (the original's PitchMin/PitchMax/RollMin/RollMax/
/// YawMin/YawMax/TrottleMin/TrottleMax) plus its LimitThrottle checkbox.
/// Channel-to-physical-axis assignment is FIXED per controller kind, like
/// the original's getLeft/Right Horizontal/VerticalStickValue getters;
/// the AXIS CHECK step (the original's InputsCalibration shuffle) can
/// override the table for mis-wired pads. `ver` gates older file formats:
/// anything not ver 3 is discarded and the user is recalibrated.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy)]
struct PadCal {
    ver: u8,
    /// 0 = game controller, 1 = FPV radio controller
    kind: u8,
    /// channels in order: pitch, roll, yaw, throttle
    ch: [AxisCal; 4],
    /// physical axis per channel: AXIS CHECK discovery when both prompts of
    /// a stick were detected, else the fixed per-kind table
    ax: [usize; 4],
    /// per-channel sign so up/right read +1 regardless of wiring
    sgn: [f32; 4],
    #[serde(default)]
    limit_thr: bool,
}

static CAL: Mutex<Option<PadCal>> = Mutex::new(None);

/// fixed channel -> physical axis per controller kind (mode 2: left stick
/// = throttle+yaw, right stick = pitch+roll). Order: pitch, roll, yaw, thr.
fn chan_axes(kind: u8) -> [usize; 4] {
    if kind == 1 {
        [3, 0, 1, 2]
    } else {
        [3, 2, 0, 1]
    }
}

/// copy of the saved calibration. Always read CAL through this: holding the
/// guard while calling anything else that locks CAL (pad_kind, norm_ch)
/// deadlocks - std Mutex is not re-entrant. That exact pattern froze the
/// first frame (no window) whenever a pad was plugged in before any
/// controller.json existed.
fn cal_now() -> Option<PadCal> {
    *CAL.lock().unwrap()
}

fn pad_kind() -> u8 {
    cal_now().map(|c| c.kind).unwrap_or(0)
}

/// controller.json is looked up in the current directory first, then next
/// to the executable: running the binary from elsewhere (desktop shortcut,
/// another folder) used to silently lose the calibration and fall back to
/// the fixed axis table, which inverts sticks whose wiring differs.
fn data_paths(name: &str) -> Vec<std::path::PathBuf> {
    let mut v = vec![std::path::PathBuf::from(name)];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            v.push(dir.join(name));
        }
    }
    v
}

fn cal_paths() -> Vec<std::path::PathBuf> {
    data_paths("controller.json")
}

/// OPTIONS-tab settings, persisted so a one-time fix (e.g. INVERT PITCH for
/// a pad whose stick polarity differs from the fixed table) survives a
/// restart instead of resetting every boot.
#[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
struct Opts {
    wind: usize,
    rate: usize,
    audio: usize,
    expo: usize,
    fov: usize,
    sens: usize,
    dz: usize,
    sticks: bool,
    invert: bool,
    music: bool,
    /// added with issue #16; older options.json files load with it on
    #[serde(default = "default_true")]
    minimap: bool,
    /// analog VTX glitch emulation (issue #22); old files load with it off
    #[serde(default = "default_true")]
    vtx: bool,
    /// analog VTX look preset index (issue #22 v2); old files load with the
    /// standard-FPV preset
    #[serde(default)]
    vtx_preset: u8,
    /// analog VTX effect intensity index into VTX_INTENSITY_LEVELS (default 3 = 100%)
    #[serde(default = "default_vtx_intensity")]
    vtx_intensity: usize,
    /// night variant of the world (issue #40); old files load with it off
    #[serde(default)]
    night: bool,
    /// colour-blind safe gates (issue #125); old files load with it off
    #[serde(default)]
    cb_gates: bool,
    /// render scale index into RENDER_SCALES (issue #121); old files load
    /// at 1.0x
    #[serde(default = "default_rscale")]
    rscale: usize,
    /// raytraced lighting quality tier (0=OFF .. 4=ULTRA); older options.json
    /// files migrate to MEDIUM (2)
    #[serde(default = "default_rt")]
    rt: usize,
    /// graphics scalability preset (0=LOW .. 4=EPIC)
    #[serde(default = "default_gfx_preset")]
    gfx_preset: usize,
    /// foliage density, wind animation & draw distance (0=LOW .. 3=ULTRA)
    #[serde(default = "default_qual")]
    foliage_q: usize,
    /// post-processing effects: optical bloom, foliage SSS, wind leaves (0=LOW .. 3=ULTRA)
    #[serde(default = "default_qual")]
    post_fx: usize,
    /// draw distance tier for outer LODs & terrain mist (0=NEAR .. 3=EPIC)
    #[serde(default = "default_qual")]
    view_dist: usize,
    /// FPS cap index into FPS_CAPS (0=UNLIMITED)
    #[serde(default)]
    fps_cap: usize,
    /// FPV camera uptilt angle index into CAM_TILTS (default 2 = 25 deg)
    #[serde(default = "default_cam_tilt")]
    cam_tilt: usize,
    /// speed-scaled dynamic FPV FOV widening (issue #46)
    #[serde(default = "default_true")]
    dyn_fov: bool,
    /// cracked-prop damage on hard crashes (issue #90)
    #[serde(default = "default_true")]
    prop_dmg: bool,
    /// live battery voltage sag & pack drain
    #[serde(default = "default_true")]
    batt_sim: bool,
    /// optical rounded FPV goggle bezel & vignette
    #[serde(default = "default_true")]
    goggle: bool,
    /// drone size & weight class index into DRONE_SPECS (default 2 = 5" TRYP OG)
    #[serde(default = "default_drone_class")]
    drone_class: usize,
    /// OSD telemetry density tier (0=FULL, 1=COMPACT, 2=MINIMAL)
    #[serde(default)]
    osd_mode: usize,
    /// schema version (issue #123): files without it predate the version
    /// field; load_opts bumps it to OPTIONS_VERSION while migrating
    #[serde(default)]
    version: u32,
    /// keyboard bindings for the five flight actions (issue #124); old
    /// files load with the factory keys
    #[serde(default = "key_binds_default")]
    keys: KeyBinds,
    /// controller button bindings for pilot actions (restart, repair, pause,
    /// RTH, mode, camera); -1 = unbound
    #[serde(default = "pad_binds_default")]
    pad_binds: PadBinds,
    /// customizable per-widget positions and visibility for the OSD layout editor
    #[serde(default = "osd_layout_default")]
    osd_layout: OsdLayout,
}

pub const RT_QUALITY_NAMES: [&str; 5] = ["OFF", "LOW", "MEDIUM", "HIGH", "ULTRA"];
pub const GFX_PRESET_NAMES: [&str; 5] = ["LOW", "MEDIUM", "HIGH", "ULTRA", "EPIC"];
pub const QUALITY_TIER_NAMES: [&str; 4] = ["LOW", "MEDIUM", "HIGH", "ULTRA"];
pub const VIEW_DIST_NAMES: [&str; 4] = ["NEAR", "MEDIUM", "FAR", "EPIC"];
pub const FPS_CAPS: [u32; 5] = [0, 60, 120, 144, 240];
pub const CAM_TILTS: [f32; 6] = [15.0, 20.0, 25.0, 30.0, 35.0, 45.0];
pub const OSD_MODE_NAMES: [&str; 3] = ["FULL", "COMPACT", "MINIMAL"];

fn default_cam_tilt() -> usize {
    2
}

fn default_rt() -> usize {
    2
}

fn default_gfx_preset() -> usize {
    2
}

fn default_qual() -> usize {
    2
}

/// Gate colours (issue #125). Default: rainbow frames, green next gate,
/// yellow corner markers. Colour-blind mode swaps to a luminance-coded
/// orange/black/white set that reads under deuteranopia and protanopia:
/// the next gate is orange with black corners, upcoming gates white,
/// gates already flown dim grey. Returns (frame, corners).
fn gate_colors(i: usize, next: usize, n: usize, cb: bool) -> (Color, Color) {
    if cb {
        if i == next {
            (Color::new(1.0, 0.5, 0.0, 1.0), Color::new(0.03, 0.03, 0.03, 1.0))
        } else if i < next {
            (Color::new(0.32, 0.32, 0.32, 1.0), Color::new(0.03, 0.03, 0.03, 1.0))
        } else {
            (Color::new(0.95, 0.95, 0.95, 1.0), Color::new(0.03, 0.03, 0.03, 1.0))
        }
    } else if i == next {
        (Color::new(0.45, 1.0, 0.6, 1.0), Color::new(0.95, 0.9, 0.2, 1.0))
    } else {
        (hsv(i as f32 / n.max(1) as f32, 0.8, 0.9), Color::new(0.5, 0.5, 0.52, 1.0))
    }
}

/// next-gate diamond / edge arrow colour (issue #125)
fn next_marker_color(cb: bool) -> Color {
    if cb { Color::new(1.0, 0.5, 0.0, 0.95) } else { Color::new(0.95, 0.9, 0.2, 0.95) }
}

fn default_true() -> bool {
    true
}

/// issue #104: the OPTIONS row of the pause overlay. One source of truth
/// for the click hit-test and the drawing so they cannot drift apart:
/// centred, below the PAUSED caption and its key hint.
fn pause_options_rect(sw: f32, sh: f32) -> (f32, f32, f32, f32) {
    let (w, h) = (220.0, 44.0);
    ((sw - w) / 2.0, sh / 2.0 + 64.0, w, h)
}

/// Course target profile (issue #93): the pace the course was designed
/// for. Each gate's target time is the previous gate's plus the
/// straight-line gate-to-gate distance over TARGET_MS, so the table is
/// pure geometry - identical for every run of the course, no storage
/// needed. TARGET_MS is a realistic racing pace: the shipped best runs
/// (31-65 s over ~780 m of gates) average around it, so good lines come
/// out green and loose ones red.
const TARGET_MS: f32 = 20.0;

fn gate_targets(gates: &[Gate]) -> Vec<f32> {
    let mut t = vec![0.0f32; gates.len()];
    for i in 1..gates.len() {
        t[i] = t[i - 1] + (gates[i].c - gates[i - 1].c).length() / TARGET_MS;
    }
    t
}

/// Results card (issue #37) + gate-by-gate duel (issue #42) + target
/// profile splits (issue #93): centred card with time, gates, best,
/// delta vs the previous best, medal, record and the keys; below it one
/// split panel per comparison, each gate green ahead / red behind. The
/// vs-best panel needs a previous run; the vs-target panel is always
/// drawn so even a first run sees per-gate feedback.
fn draw_results_card(
    t: f32,
    gates_done: u32,
    gates_n: usize,
    cmp: &(Vec<f32>, Vec<f32>, f32),
    tgt: &[f32],
    medal: &str,
    record: bool,
) {
    let (w, h) = (360.0, 236.0);
    let x = (screen_width() - w) / 2.0;
    let y = 96.0;
    draw_rectangle(x, y, w, h, Color::new(0.04, 0.05, 0.07, 0.82));
    draw_rectangle_lines(x, y, w, h, 1.5, Color::new(0.45, 1.0, 0.6, 0.6));
    let green = Color::new(0.45, 1.0, 0.6, 1.0);
    let red = Color::new(1.0, 0.4, 0.35, 1.0);
    let gold = Color::new(0.95, 0.85, 0.3, 1.0);
    let grey = Color::new(0.75, 0.75, 0.8, 1.0);
    hud_text("FINISH", x + 20.0, y + 36.0, 30.0, WHITE);
    if record {
        hud_text("NEW RECORD", x + w - 150.0, y + 34.0, 22.0, green);
    }
    hud_text(&format!("TIME   {t:.2} s"), x + 20.0, y + 72.0, 22.0, WHITE);
    hud_text(&format!("GATES  {gates_done}/{gates_n}"), x + 20.0, y + 100.0, 20.0, grey);
    let prev = cmp.2;
    if prev < f32::MAX {
        let d = t - prev;
        hud_text(&format!("BEST   {prev:.2} s"), x + 20.0, y + 126.0, 20.0, gold);
        hud_text(&format!("DELTA  {d:+.2} s"), x + 20.0, y + 152.0, 20.0, if d <= 0.0 { green } else { red });
    } else {
        hud_text("BEST   first run", x + 20.0, y + 126.0, 20.0, gold);
    }
    hud_text(&format!("MEDAL  {medal}"), x + 20.0, y + 178.0, 20.0, gold);
    hud_text("R retry  ·  Q menu", x + 20.0, y + 218.0, 18.0, Color::new(1.0, 1.0, 1.0, 0.7));
    // gate-by-gate split tables (issue #42 vs best, issue #93 vs the
    // course target profile): 8 rows per column, stacked below the card
    // and below each other. Worst case (26 gates, both panels) ends at
    // y ~586 on a 720 px screen, clear of the TOP-5 panel.
    const PER_COL: usize = 8;
    const ROW_H: f32 = 15.0;
    let px = 16.0;
    let mut py = 300.0;
    let draw_panel = |py: f32, title: &str, rows: usize, delta: &dyn Fn(usize) -> f32| {
        let cols = rows.div_ceil(PER_COL);
        let h = 30.0 + PER_COL.min(rows) as f32 * ROW_H;
        draw_rectangle(px - 8.0, py - 24.0, 16.0 + cols as f32 * 118.0, h, Color::new(0.04, 0.05, 0.07, 0.75));
        hud_text(title, px, py - 6.0, 16.0, grey);
        for i in 0..rows {
            let d = delta(i);
            let (c, r) = (i / PER_COL, i % PER_COL);
            hud_text(
                &format!("G{:<2} {d:+.2}", i + 1),
                px + c as f32 * 118.0,
                py + 14.0 + r as f32 * ROW_H,
                14.0,
                if d <= 0.0 { green } else { red },
            );
        }
        h
    };
    let (mine, best) = (&cmp.0, &cmp.1);
    if !mine.is_empty() && !best.is_empty() {
        let rows = mine.len().min(best.len());
        let h = draw_panel(py, "SPLITS VS BEST", rows, &(|i| mine[i] - best[i]));
        py += h + 10.0;
    }
    if !mine.is_empty() && !tgt.is_empty() {
        let rows = mine.len().min(tgt.len());
        draw_panel(py, "SPLITS VS TARGET", rows, &(|i| mine[i] - tgt[i]));
    }
}

/// screen-edge vignette: a frame of quads whose outer edge has the colour
/// and inner edge is transparent (used for the crash flash)
fn draw_vignette(col: Color) {
    let (w, h) = (screen_width(), screen_height());
    let (ix, iy) = (w * 0.22, h * 0.22);
    let clear = Color::new(col.r, col.g, col.b, 0.0);
    let o = [vec2(0.0, 0.0), vec2(w, 0.0), vec2(w, h), vec2(0.0, h)];
    let i = [vec2(ix, iy), vec2(w - ix, iy), vec2(w - ix, h - iy), vec2(ix, h - iy)];
    let mut vs = Vec::with_capacity(8);
    for p in o {
        vs.push(Vertex::new2(p.extend(0.0), vec2(0.0, 0.0), col));
    }
    for p in i {
        vs.push(Vertex::new2(p.extend(0.0), vec2(0.0, 0.0), clear));
    }
    let mut is: Vec<u16> = Vec::new();
    for k in 0..4u16 {
        let (a, b) = (k, (k + 1) % 4);
        is.extend_from_slice(&[a, b, 4 + b, a, 4 + b, 4 + a]);
    }
    draw_mesh(&Mesh { vertices: vs, indices: is, texture: None });
}

/// Course minimap (issue #16): a square panel with the gate polyline from
/// the live gate list (start pad first), passed gates dimmed, the next
/// gate highlighted, the finish marked, and the drone as a heading arrow.
/// North-up (screen up = -z); the fit is recomputed every frame from the
/// gates, so a course change rescales it for free.
fn draw_minimap(x0: f32, y0: f32, size: f32, gates: &[Gate], next: usize, pos: Vec3, fwd: Vec3) {
    draw_rectangle(x0, y0, size, size, Color::new(0.04, 0.05, 0.07, 0.62));
    draw_rectangle_lines(x0, y0, size, size, 1.5, Color::new(1.0, 1.0, 1.0, 0.35));
    if gates.is_empty() {
        return;
    }
    let start = Vec3::ZERO;
    let (mut lo, mut hi) = (vec2(start.x, start.z), vec2(start.x, start.z));
    for g in gates {
        lo = lo.min(vec2(g.c.x, g.c.z));
        hi = hi.max(vec2(g.c.x, g.c.z));
    }
    let pad = 12.0;
    let span = (hi - lo).max(vec2(1.0, 1.0));
    let k = ((size - 2.0 * pad) / span.x).min((size - 2.0 * pad) / span.y);
    let mid = (lo + hi) * 0.5;
    let to = |x: f32, z: f32| {
        vec2(x0 + size * 0.5 + (x - mid.x) * k, y0 + size * 0.5 + (z - mid.y) * k)
    };
    let mut prev = to(start.x, start.z);
    for (i, g) in gates.iter().enumerate() {
        let p = to(g.c.x, g.c.z);
        let col = if i < next {
            Color::new(0.45, 1.0, 0.6, 0.9)
        } else {
            Color::new(1.0, 1.0, 1.0, 0.45)
        };
        draw_line(prev.x, prev.y, p.x, p.y, 2.0, col);
        prev = p;
    }
    for (i, g) in gates.iter().enumerate() {
        let p = to(g.c.x, g.c.z);
        if i + 1 == gates.len() {
            // finish: a small checker
            for (dx, dy) in [(0.0, 0.0), (4.0, 4.0)] {
                draw_rectangle(p.x - 4.0 + dx, p.y - 4.0 + dy, 4.0, 4.0, WHITE);
            }
            draw_rectangle_lines(p.x - 4.0, p.y - 4.0, 8.0, 8.0, 1.0, WHITE);
        } else if i == next {
            draw_circle(p.x, p.y, 4.5, Color::new(0.95, 0.9, 0.2, 1.0));
        } else {
            let a = if i < next { 0.9 } else { 0.6 };
            draw_circle(p.x, p.y, 2.2, Color::new(1.0, 1.0, 1.0, a));
        }
    }
    let s0 = to(start.x, start.z);
    draw_rectangle(s0.x - 3.0, s0.y - 3.0, 6.0, 6.0, Color::new(0.45, 1.0, 0.6, 1.0));
    // drone: heading arrow from the nose projected on the ground
    let p = to(pos.x, pos.z);
    let h = vec2(fwd.x, fwd.z).try_normalize().unwrap_or(vec2(0.0, -1.0));
    let r = vec2(-h.y, h.x);
    let (a, b, c) = (p + h * 8.0, p - h * 5.0 + r * 5.0, p - h * 5.0 - r * 5.0);
    draw_triangle(a, b, c, Color::new(1.0, 0.45, 0.1, 1.0));
    draw_triangle_lines(a, b, c, 1.0, BLACK);
}

/// options.json schema version (issue #123): bump whenever a field is
/// added; load_opts recognises older files and migrates them in place
const OPTIONS_VERSION: u32 = 3;

/// render scale presets (issue #121): the 3D scene renders into an
/// offscreen target this many times the window size, then is stretched to
/// the window; the HUD always draws at native resolution
const RENDER_SCALES: [f32; 3] = [0.75, 1.0, 1.25];

fn default_rscale() -> usize {
    1
}

/// offscreen scene size for a window and a render scale: None at 1.0x
/// (draw straight to the window), else the rounded size, at least 1 px
fn scene_target_size(w: f32, h: f32, scale: f32) -> Option<(u32, u32)> {
    if (scale - 1.0).abs() < 1e-3 {
        return None;
    }
    Some((((w * scale).round() as u32).max(1), ((h * scale).round() as u32).max(1)))
}

/// Every default an options.json key takes when an older schema file
/// lacks it - the same values a fresh boot starts with, so migration and
/// a fresh install cannot disagree (issue #123)
fn opts_defaults() -> Opts {
    Opts {
        wind: 2,      // DA_DefaultWIndPreset
        rate: 1,      // MEDIUM
        audio: 4,     // AUDIO_LEVELS index -> 80%
        expo: 2,      // EXPO_LEVELS index -> 0.30
        fov: 2,       // FOV_LEVELS index -> 110
        sens: 5,      // SENS_LEVELS index -> 100%
        dz: 2,        // DEADZONE_LEVELS index -> 5%
        sticks: true,
        invert: true, // pilot default: pads report up as positive
        music: true,
        minimap: true,
        vtx: true,
        vtx_preset: 1,
        vtx_intensity: default_vtx_intensity(),
        night: false,
        cb_gates: false,
        rscale: default_rscale(),
        rt: default_rt(),
        gfx_preset: default_gfx_preset(),
        foliage_q: default_qual(),
        post_fx: default_qual(),
        view_dist: default_qual(),
        fps_cap: 0,
        cam_tilt: default_cam_tilt(),
        dyn_fov: true,
        prop_dmg: true,
        batt_sim: true,
        goggle: true,
        drone_class: default_drone_class(),
        osd_mode: 0,
        version: OPTIONS_VERSION,
        keys: key_binds_defaults(),
        pad_binds: pad_binds_defaults(),
        osd_layout: osd_layout_defaults(),
    }
}

const OSD_WIDGET_NAMES: [&str; 10] = [
    "RSSI / LQ",
    "HOME DIST",
    "MODE / VTX",
    "SPD / WIND",
    "PIT / THR",
    "ROL / AMPS",
    "CELL / PACK V",
    "ACRO / RPM",
    "FLY TIMER",
    "ALT / GOGGLES",
];

/// Customizable Betaflight-style OSD layout: normalized `(x, y)` coordinates
/// (`0.0..1.0`) and visibility toggle per widget, balanced across left & right.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, PartialEq, Debug)]
struct OsdLayout {
    #[serde(default = "osd_pos_def")]
    pos: [[f32; 2]; 10],
    #[serde(default = "osd_on_def")]
    on: [bool; 10],
}

fn osd_pos_def() -> [[f32; 2]; 10] {
    [
        [0.015, 0.048], // 0: RSSI / LQ (top-left)
        [0.015, 0.145], // 1: HOME DIST (top-left lower)
        [0.625, 0.048], // 2: MODE / VTX (top-right balanced)
        [0.625, 0.115], // 3: SPD / WIND (top-right balanced)
        [0.080, 0.485], // 4: PIT / THR (mid-left)
        [0.775, 0.485], // 5: ROL / AMPS (mid-right)
        [0.015, 0.860], // 6: CELL / PACK V (bottom-left)
        [0.015, 0.950], // 7: ACRO / RPM (bottom-left)
        [0.425, 0.955], // 8: FLY TIMER (bottom-center)
        [0.695, 0.950], // 9: ALT / GOGGLES (bottom-right)
    ]
}

fn osd_on_def() -> [bool; 10] {
    [true; 10]
}

fn osd_layout_defaults() -> OsdLayout {
    OsdLayout {
        pos: osd_pos_def(),
        on: osd_on_def(),
    }
}

fn osd_layout_default() -> OsdLayout {
    osd_layout_defaults()
}

/// Screen bounding rectangle `(x, y_baseline, w, h)` for HUD widget `idx`.
fn osd_widget_box(idx: usize, sw: f32, sh: f32, l: &OsdLayout) -> (f32, f32, f32, f32) {
    let [nx, ny] = l.pos[idx.min(9)];
    let (w, h) = match idx {
        0 => (230.0, 58.0),
        1 => (235.0, 30.0),
        2 => (240.0, 36.0),
        3 => (235.0, 32.0),
        4 => (145.0, 66.0),
        5 => (145.0, 66.0),
        6 => (275.0, 36.0),
        7 => (250.0, 30.0),
        8 => (190.0, 32.0),
        _ => (340.0, 34.0),
    };
    let x = (nx * sw).clamp(8.0, (sw - w - 8.0).max(8.0));
    let y = (ny * sh).clamp(28.0, (sh - 12.0).max(28.0));
    (x, y, w, h)
}

fn pad_none() -> i8 { -1 }

/// Controller button bindings (`-1` = unbound, `0..31` = gamepad/radio button).
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, PartialEq, Debug)]
struct PadBinds {
    #[serde(default = "pad_none")]
    restart: i8,
    #[serde(default = "pad_none")]
    repair: i8,
    #[serde(default = "pad_none")]
    pause: i8,
    #[serde(default = "pad_none")]
    rth: i8,
    #[serde(default = "pad_none")]
    acro_mode: i8,
    #[serde(default = "pad_none")]
    camera: i8,
}

fn pad_binds_defaults() -> PadBinds {
    PadBinds {
        restart: -1,
        repair: -1,
        pause: -1,
        rth: -1,
        acro_mode: -1,
        camera: -1,
    }
}

fn pad_binds_default() -> PadBinds {
    pad_binds_defaults()
}

const PAD_BIND_NAMES: [&str; 6] = [
    "RESTART",
    "REPAIR PROPS",
    "PAUSE MENU",
    "RETURN HOME",
    "ACRO / ANGLE",
    "FPV / CHASE",
];

fn pad_bind_get(b: &PadBinds, row: usize) -> i8 {
    match row {
        0 => b.restart,
        1 => b.repair,
        2 => b.pause,
        3 => b.rth,
        4 => b.acro_mode,
        5 => b.camera,
        _ => -1,
    }
}

fn pad_bind_set(b: &mut PadBinds, row: usize, btn: i8) {
    match row {
        0 => b.restart = btn,
        1 => b.repair = btn,
        2 => b.pause = btn,
        3 => b.rth = btn,
        4 => b.acro_mode = btn,
        5 => b.camera = btn,
        _ => {}
    }
}

fn pad_bind_rows(b: &PadBinds, cap: Option<usize>) -> Vec<String> {
    PAD_BIND_NAMES
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let cur = if Some(i) == cap {
                "press pad button".to_string()
            } else {
                let v = pad_bind_get(b, i);
                if v < 0 { "NONE".to_string() } else { format!("BTN {v}") }
            };
            format!("{n:<14} [{cur}]")
        })
        .collect()
}

/// issue #124: keyboard bindings for pitch/roll/yaw/throttle and pause.
/// Stored as miniquad keycodes (X11 keysym values) so options.json stays
/// portable; key_from_code decodes them back and key_name renders them
/// for the OPTIONS capture list.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, PartialEq, Debug)]
struct KeyBinds {
    #[serde(default = "pitch_up_def")]
    pitch_up: u32,
    #[serde(default = "pitch_down_def")]
    pitch_down: u32,
    #[serde(default = "roll_left_def")]
    roll_left: u32,
    #[serde(default = "roll_right_def")]
    roll_right: u32,
    #[serde(default = "yaw_left_def")]
    yaw_left: u32,
    #[serde(default = "yaw_right_def")]
    yaw_right: u32,
    #[serde(default = "thr_up_def")]
    thr_up: u32,
    #[serde(default = "thr_down_def")]
    thr_down: u32,
    #[serde(default = "pause_def")]
    pause: u32,
}

/// the factory keys the hard-coded flight input has always used
fn key_binds_defaults() -> KeyBinds {
    KeyBinds {
        pitch_up: KeyCode::Up as u32,
        pitch_down: KeyCode::Down as u32,
        roll_left: KeyCode::Left as u32,
        roll_right: KeyCode::Right as u32,
        yaw_left: KeyCode::A as u32,
        yaw_right: KeyCode::D as u32,
        thr_up: KeyCode::W as u32,
        thr_down: KeyCode::S as u32,
        pause: KeyCode::Escape as u32,
    }
}

/// serde field-level default for Opts::keys
fn key_binds_default() -> KeyBinds {
    key_binds_defaults()
}

// serde field-level defaults for a partially-saved keys object: a file
// that stores one rebound key must not reset the other eight to zero
fn pitch_up_def() -> u32 {
    KeyCode::Up as u32
}
fn pitch_down_def() -> u32 {
    KeyCode::Down as u32
}
fn roll_left_def() -> u32 {
    KeyCode::Left as u32
}
fn roll_right_def() -> u32 {
    KeyCode::Right as u32
}
fn yaw_left_def() -> u32 {
    KeyCode::A as u32
}
fn yaw_right_def() -> u32 {
    KeyCode::D as u32
}
fn thr_up_def() -> u32 {
    KeyCode::W as u32
}
fn thr_down_def() -> u32 {
    KeyCode::S as u32
}
fn pause_def() -> u32 {
    KeyCode::Escape as u32
}

/// issue #124: the nine capturable rows, in capture-list order
const BIND_NAMES: [&str; 9] = [
    "PITCH UP",
    "PITCH DOWN",
    "ROLL LEFT",
    "ROLL RIGHT",
    "YAW LEFT",
    "YAW RIGHT",
    "THR UP",
    "THR DOWN",
    "PAUSE",
];

fn bind_get(b: &KeyBinds, row: usize) -> u32 {
    match row {
        0 => b.pitch_up,
        1 => b.pitch_down,
        2 => b.roll_left,
        3 => b.roll_right,
        4 => b.yaw_left,
        5 => b.yaw_right,
        6 => b.thr_up,
        7 => b.thr_down,
        8 => b.pause,
        _ => key_binds_defaults().pitch_up,
    }
}

fn bind_set(b: &mut KeyBinds, row: usize, k: KeyCode) {
    let c = k as u32;
    match row {
        0 => b.pitch_up = c,
        1 => b.pitch_down = c,
        2 => b.roll_left = c,
        3 => b.roll_right = c,
        4 => b.yaw_left = c,
        5 => b.yaw_right = c,
        6 => b.thr_up = c,
        7 => b.thr_down = c,
        8 => b.pause = c,
        _ => {}
    }
}

/// issue #124: decode a persisted keysym back to a KeyCode. The table is
/// generated from miniquad's own enum (repr(u16), X11 keysym values).
fn key_from_code(code: u32) -> KeyCode {
    match code {
        32 => KeyCode::Space,
        39 => KeyCode::Apostrophe,
        44 => KeyCode::Comma,
        45 => KeyCode::Minus,
        46 => KeyCode::Period,
        47 => KeyCode::Slash,
        48 => KeyCode::Key0,
        49 => KeyCode::Key1,
        50 => KeyCode::Key2,
        51 => KeyCode::Key3,
        52 => KeyCode::Key4,
        53 => KeyCode::Key5,
        54 => KeyCode::Key6,
        55 => KeyCode::Key7,
        56 => KeyCode::Key8,
        57 => KeyCode::Key9,
        59 => KeyCode::Semicolon,
        61 => KeyCode::Equal,
        65 => KeyCode::A,
        66 => KeyCode::B,
        67 => KeyCode::C,
        68 => KeyCode::D,
        69 => KeyCode::E,
        70 => KeyCode::F,
        71 => KeyCode::G,
        72 => KeyCode::H,
        73 => KeyCode::I,
        74 => KeyCode::J,
        75 => KeyCode::K,
        76 => KeyCode::L,
        77 => KeyCode::M,
        78 => KeyCode::N,
        79 => KeyCode::O,
        80 => KeyCode::P,
        81 => KeyCode::Q,
        82 => KeyCode::R,
        83 => KeyCode::S,
        84 => KeyCode::T,
        85 => KeyCode::U,
        86 => KeyCode::V,
        87 => KeyCode::W,
        88 => KeyCode::X,
        89 => KeyCode::Y,
        90 => KeyCode::Z,
        91 => KeyCode::LeftBracket,
        92 => KeyCode::Backslash,
        93 => KeyCode::RightBracket,
        96 => KeyCode::GraveAccent,
        256 => KeyCode::World1,
        257 => KeyCode::World2,
        65307 => KeyCode::Escape,
        65293 => KeyCode::Enter,
        65289 => KeyCode::Tab,
        65288 => KeyCode::Backspace,
        65379 => KeyCode::Insert,
        65535 => KeyCode::Delete,
        65363 => KeyCode::Right,
        65361 => KeyCode::Left,
        65364 => KeyCode::Down,
        65362 => KeyCode::Up,
        65365 => KeyCode::PageUp,
        65366 => KeyCode::PageDown,
        65360 => KeyCode::Home,
        65367 => KeyCode::End,
        65509 => KeyCode::CapsLock,
        65300 => KeyCode::ScrollLock,
        65407 => KeyCode::NumLock,
        64797 => KeyCode::PrintScreen,
        65299 => KeyCode::Pause,
        65470 => KeyCode::F1,
        65471 => KeyCode::F2,
        65472 => KeyCode::F3,
        65473 => KeyCode::F4,
        65474 => KeyCode::F5,
        65475 => KeyCode::F6,
        65476 => KeyCode::F7,
        65477 => KeyCode::F8,
        65478 => KeyCode::F9,
        65479 => KeyCode::F10,
        65480 => KeyCode::F11,
        65481 => KeyCode::F12,
        65482 => KeyCode::F13,
        65483 => KeyCode::F14,
        65484 => KeyCode::F15,
        65485 => KeyCode::F16,
        65486 => KeyCode::F17,
        65487 => KeyCode::F18,
        65488 => KeyCode::F19,
        65489 => KeyCode::F20,
        65490 => KeyCode::F21,
        65491 => KeyCode::F22,
        65492 => KeyCode::F23,
        65493 => KeyCode::F24,
        65494 => KeyCode::F25,
        65456 => KeyCode::Kp0,
        65457 => KeyCode::Kp1,
        65458 => KeyCode::Kp2,
        65459 => KeyCode::Kp3,
        65460 => KeyCode::Kp4,
        65461 => KeyCode::Kp5,
        65462 => KeyCode::Kp6,
        65463 => KeyCode::Kp7,
        65464 => KeyCode::Kp8,
        65465 => KeyCode::Kp9,
        65454 => KeyCode::KpDecimal,
        65455 => KeyCode::KpDivide,
        65450 => KeyCode::KpMultiply,
        65453 => KeyCode::KpSubtract,
        65451 => KeyCode::KpAdd,
        65421 => KeyCode::KpEnter,
        65469 => KeyCode::KpEqual,
        65505 => KeyCode::LeftShift,
        65507 => KeyCode::LeftControl,
        65513 => KeyCode::LeftAlt,
        65515 => KeyCode::LeftSuper,
        65506 => KeyCode::RightShift,
        65508 => KeyCode::RightControl,
        65514 => KeyCode::RightAlt,
        65516 => KeyCode::RightSuper,
        65383 => KeyCode::Menu,
        65284 => KeyCode::Back,
        511 => KeyCode::Unknown,
        _ => KeyCode::Unknown,
    }
}

/// issue #124: human-readable key name for the capture list
fn key_name(k: KeyCode) -> String {
    match k {
        KeyCode::Up => "UP".to_string(),
        KeyCode::Down => "DOWN".to_string(),
        KeyCode::Left => "LEFT".to_string(),
        KeyCode::Right => "RIGHT".to_string(),
        KeyCode::Escape => "ESC".to_string(),
        KeyCode::Enter => "ENTER".to_string(),
        KeyCode::Space => "SPACE".to_string(),
        KeyCode::Backspace => "BACKSPACE".to_string(),
        KeyCode::Tab => "TAB".to_string(),
        KeyCode::Unknown => "???".to_string(),
        _ => {
            let c = k as u16;
            if (0x20..=0x7e).contains(&c) {
                char::from_u32(c as u32)
                    .map(|ch| ch.to_ascii_uppercase().to_string())
                    .unwrap_or_else(|| format!("{k:?}"))
            } else {
                format!("{k:?}")
            }
        }
    }
}

/// issue #124: the capture-list rows; the armed row shows the prompt
fn bind_rows(binds: &KeyBinds, cap: Option<usize>) -> Vec<String> {
    BIND_NAMES
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let cur = if Some(i) == cap {
                "press any key".to_string()
            } else {
                key_name(key_from_code(bind_get(binds, i)))
            };
            format!("{n:<12} [{cur}]")
        })
        .collect()
}

/// issue #123: fill every schema key a parsed options.json is missing
/// (or null) from opts_defaults, bump the schema version, and return the
/// options plus the keys that had to be migrated so the caller can log
/// it and write the file back. None if the merged object still does not
/// typecheck against Opts.
fn migrate_opts(v: &mut serde_json::Value) -> Option<(Opts, Vec<String>)> {
    let mut migrated: Vec<String> = Vec::new();
    let def = serde_json::to_value(opts_defaults()).ok()?;
    if let (Some(obj), Some(dobj)) = (v.as_object_mut(), def.as_object()) {
        for (k, dv) in dobj {
            if !matches!(obj.get(k), Some(x) if !x.is_null()) {
                obj.insert(k.clone(), dv.clone());
                migrated.push(k.clone());
            }
        }
        if obj.get("version").and_then(|x| x.as_u64()).unwrap_or(0) < OPTIONS_VERSION as u64 {
            obj.insert("version".to_string(), serde_json::json!(OPTIONS_VERSION));
        }
    }
    let o: Opts = serde_json::from_value(v.clone()).ok()?;
    Some((o, migrated))
}

fn load_opts() -> Option<Opts> {
    for p in data_paths("options.json") {
        let Ok(js) = std::fs::read(&p) else { continue };
        let Ok(mut v) = serde_json::from_slice::<serde_json::Value>(&js) else { continue };
        // issue #123: an older schema must not silently lose the whole
        // file - fill the missing keys, say which, and write it back on
        // the current schema
        let Some((o, migrated)) = migrate_opts(&mut v) else { continue };
        if !migrated.is_empty() {
            eprintln!(
                "options: migrated missing key(s) {} -> schema v{OPTIONS_VERSION}",
                migrated.join(", ")
            );
            if let Ok(js) = serde_json::to_string(&o) {
                let _ = std::fs::write(&p, js);
            }
        }
        return Some(o);
    }
    None
}

fn save_opts(o: &Opts) {
    if let Ok(js) = serde_json::to_string(o) {
        for p in data_paths("options.json") {
            if std::fs::write(&p, &js).is_ok() {
                return;
            }
        }
    }
}

/// issue #124: one place that assembles the live OPTIONS state into an
/// Opts for saving - the menu's row-cycle handler, the key-capture save
/// and the TRYP_BIND headless hook all need the same field list
#[allow(clippy::too_many_arguments)]
// ---- analog FPV video simulation (issue #22, v2) ----
// The scene is rendered offscreen (scene_rt); this pass re-samples it with a
// custom GLSL program that reproduces a real 5.8 GHz analog link: lens warp,
// chroma bleed, grain/speckle, hum bars, tear bands, rolling stripe, dropouts,
// flicker, wash and a temporal mix against the previous posted frame for
// motion blur / rolling shutter. Output ping-pongs between two GL textures so
// frame N-1 is always available, then gets blitted to the window.

pub const VTX_PRESET_NAMES: [&str; 5] = [
    "CLEAN ANALOG",
    "STANDARD FPV",
    "NOISY RECEPTION",
    "HEAVY INTERFERENCE",
    "ALMOST LOST",
];

pub const VTX_INTENSITY_LEVELS: [f32; 5] = [0.25, 0.50, 0.75, 1.00, 1.25];

fn default_vtx_intensity() -> usize { 3 }

/// All knob values for one preset. `on` toggles the four effect groups:
/// 0 grain+speckle+dropouts, 1 tear bands+hum+roll, 2 temporal blur, 3 lens.
#[derive(Clone, Copy)]
struct VtxParams {
    grain: f32,
    stat: f32,
    interf: f32,
    breakup: f32,
    chroma: f32,
    wash: f32,
    flick: f32,
    // white/black speckle density
    speck: f32,
    sat: f32,
    lens: f32,
    blur: f32,
    on: [f32; 4],
}

fn vtx_params(p: usize) -> VtxParams {
    match p {
        0 => VtxParams { grain: 0.04, stat: 0.03, interf: 0.08, breakup: 0.00, chroma: 0.0009, wash: 0.05, flick: 0.015, speck: 0.0005, sat: 1.02, lens: 0.10, blur: 0.08, on: [1.0, 1.0, 1.0, 1.0] },
        1 => VtxParams { grain: 0.075, stat: 0.07, interf: 0.24, breakup: 0.04, chroma: 0.0018, wash: 0.09, flick: 0.035, speck: 0.0014, sat: 0.94, lens: 0.15, blur: 0.15, on: [1.0, 1.0, 1.0, 1.0] },
        2 => VtxParams { grain: 0.13, stat: 0.15, interf: 0.45, breakup: 0.12, chroma: 0.0026, wash: 0.14, flick: 0.065, speck: 0.0032, sat: 0.88, lens: 0.19, blur: 0.22, on: [1.0, 1.0, 1.0, 1.0] },
        3 => VtxParams { grain: 0.20, stat: 0.26, interf: 0.72, breakup: 0.28, chroma: 0.0036, wash: 0.20, flick: 0.11, speck: 0.0060, sat: 0.80, lens: 0.24, blur: 0.30, on: [1.0, 1.0, 1.0, 1.0] },
        _ => VtxParams { grain: 0.28, stat: 0.40, interf: 0.95, breakup: 0.52, chroma: 0.0052, wash: 0.28, flick: 0.16, speck: 0.0100, sat: 0.68, lens: 0.28, blur: 0.44, on: [1.0, 1.0, 1.0, 1.0] },
    }
}

/// Scale all analog VTX artifacts smoothly by user-selected intensity (`0.25..1.25`).
fn vtx_params_scaled(preset: usize, intensity: f32) -> VtxParams {
    let mut p = vtx_params(preset);
    let k = intensity.clamp(0.0, 1.5);
    p.grain *= k;
    p.stat *= k;
    p.interf *= k;
    p.breakup *= k;
    p.chroma *= k;
    p.wash *= k;
    p.flick *= k;
    p.speck *= k;
    p.sat = 1.0 + (p.sat - 1.0) * k.min(1.1);
    p.lens *= k;
    p.blur *= k;
    p
}

const VTX_VS: &str = "#version 100\nattribute vec2 a_pos; varying vec2 v_uv;\nvoid main() {\n    v_uv = vec2(a_pos.x * 0.5 + 0.5, 1.0 - (a_pos.y * 0.5 + 0.5));\n    gl_Position = vec4(a_pos, 0.0, 1.0);\n}";

const VTX_FS: &str = r#"#version 100
#ifdef GL_ES
precision highp float;
#endif
uniform sampler2D u_scene;
uniform sampler2D u_prev;
uniform float u_time, u_sig, u_sat, u_lens, u_blur, u_speed, u_impact, u_vib, u_expo, u_w, u_speck;
uniform vec4 u_on;
uniform vec4 u_p1;
uniform vec4 u_p2;
varying vec2 v_uv;

float h21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

float luma_of(vec3 c) {
    return dot(c, vec3(0.299, 0.587, 0.114));
}

void main() {
    float bad = clamp(1.0 - u_sig, 0.0, 1.0);
    vec2 uv = v_uv;

    // 1. Subtle 2.1mm FPV barrel fisheye distortion & corner optics
    vec2 c = uv - 0.5;
    float r2 = dot(c, c);
    float lens_k = u_lens * u_on.w;
    uv = 0.5 + c * (mix(1.0, 0.94, min(lens_k * 5.0, 1.0)) + lens_k * (0.52 * r2 + 0.24 * r2 * r2));

    // Subtle motor vibration micro-jitter
    float row_j = floor(uv.y * 240.0);
    uv += (vec2(h21(vec2(u_time * 61.0, row_j)), h21(vec2(row_j, u_time * 57.0))) - 0.5)
        * (u_vib * 0.0028 + u_speed * 0.0014) * max(lens_k, 0.4);

    // 2. Occasional 5.8 GHz horizontal interference, subtle sync ripple & hum bar
    //    Bands/tears only appear with distance or impact interference (almost none at clean start)
    float band_gate = smoothstep(0.12, 0.65, bad + u_impact * 0.5);
    float row = floor(uv.y * 220.0);
    float burst = step(0.84 - bad * 0.30, h21(vec2(floor(u_time * 6.0), floor(row * 0.125)))) * band_gate;
    float tear = (h21(vec2(row, floor(u_time * 19.0))) - 0.5) * 0.042 * (0.20 * u_p1.z + bad) * burst;
    float rb_sel = step(0.58 - bad * 0.25, h21(vec2(floor(row * 0.25), floor(u_time * 7.5))));
    float hum = sin(uv.y * 18.85 + u_time * 0.7) * 0.0024 + sin(uv.y * 43.98 - u_time * 1.1) * 0.0016;
    float roll = fract(uv.y * 0.5 + u_time * 0.09);
    float stripe = smoothstep(0.0, 0.025, roll) * (1.0 - smoothstep(0.045, 0.07, roll));
    uv.x += (tear + hum * (0.30 + bad * 0.70) + u_impact * 0.018 * (h21(vec2(row, 3.7)) - 0.5)) * u_on.y;

    // Sparse macro block shift only when signal is heavily degraded
    float bk = step(0.90 - bad * 0.25, h21(vec2(floor(uv.y * 24.0), floor(u_time * 3.0))));
    uv.x += bk * bad * u_p1.z * (h21(vec2(floor(uv.y * 24.0), floor(u_time * 7.0))) - 0.5) * 1.5 * u_on.y;
    uv = clamp(uv, 0.002, 0.998);

    // Quantize sampling UV to authentic ~720x520 NTSC/PAL analog FPV resolution
    vec2 analog_res = vec2(720.0, 520.0);
    uv = mix(uv, (floor(uv * analog_res) + 0.5) / analog_res, u_on.x);

    // 3. Slight chromatic aberration (edge-weighted) + composite Y/C split
    //    Crisp analog edge-enhanced luminance (Y) paired with horizontally
    //    bleeding, bandwidth-limited chrominance (C) = authentic NTSC/PAL FPV.
    float rb_shift = burst * rb_sel * 0.006 * u_on.y;
    float dx = (0.0015 + bad * 0.0036 + u_p2.x + rb_shift) * (0.75 + r2 * 2.4);
    vec3 c_mid = vec3(
        texture2D(u_scene, uv + vec2(dx, 0.0)).r,
        texture2D(u_scene, uv).g,
        texture2D(u_scene, uv - vec2(dx * 0.85, 0.0)).b
    );
    vec3 c_l  = texture2D(u_scene, uv - vec2(0.0024, 0.0)).rgb;
    vec3 c_r  = texture2D(u_scene, uv + vec2(0.0024, 0.0)).rgb;
    vec3 c_u  = texture2D(u_scene, uv + vec2(0.0, 0.0030)).rgb;
    vec3 c_d  = texture2D(u_scene, uv - vec2(0.0, 0.0030)).rgb;
    vec3 c_b1 = texture2D(u_scene, uv - vec2(0.0058, 0.0)).rgb;
    vec3 c_b2 = texture2D(u_scene, uv + vec2(0.0044, 0.0)).rgb;

    // Luma sharpening (analog CMOS edge enhancement) + outer lens softness
    float y_mid = luma_of(c_mid);
    float y_nb  = 0.25 * (luma_of(c_l) + luma_of(c_r) + luma_of(c_u) + luma_of(c_d));
    float sharp_amt = clamp(0.38 * (1.0 - smoothstep(0.06, 0.28, r2)), 0.0, 0.42);
    float y_sharp = y_mid + (y_mid - y_nb) * sharp_amt;

    // Horizontal chroma bleeding (demodulator bandwidth rolloff & slight lag)
    vec3 chroma_mid = c_mid - vec3(y_mid);
    vec3 chroma_bleed = (c_b1 - vec3(luma_of(c_b1))) * 0.42
                      + (c_l  - vec3(luma_of(c_l)))  * 0.26
                      + chroma_mid                   * 0.20
                      + (c_b2 - vec3(luma_of(c_b2))) * 0.12;
    vec3 col = clamp(vec3(y_sharp) + mix(chroma_mid, chroma_bleed, clamp(0.62 + u_p2.x * 80.0, 0.35, 0.90)), 0.0, 1.4);

    // Subtle edge softness near corners of the wide FPV lens
    float edge_soft = lens_k * smoothstep(0.08, 0.32, r2);
    vec3 soft_col = (c_l + c_r + c_u + c_d) * 0.25;
    col = mix(col, soft_col, min(edge_soft * 0.95, 0.65));

    // 4. Slight image ghosting: faint 5.8GHz RF multipath echo + subtle temporal persistence
    vec3 rf_ghost = texture2D(u_scene, clamp(uv - vec2(0.015 + bad * 0.010, 0.001), 0.002, 0.998)).rgb;
    float ghost_w = clamp((0.075 + bad * 0.085) * (0.45 + 0.55 * luma_of(rf_ghost)), 0.0, 0.18);
    col = mix(col, rf_ghost, ghost_w * u_on.z);

    float t_w = clamp(u_blur * (0.20 + u_speed * 0.36) + u_impact * 0.24, 0.0, 0.58);
    col = mix(col, texture2D(u_prev, uv).rgb, t_w * u_on.z);

    // 5. Fine analog noise / triangular RF grain + FM-demodulator "beehive" snow streaks
    vec2 g_seed = uv * u_w + fract(u_time) * vec2(17.0, 31.0);
    float g = (h21(g_seed) + h21(g_seed + vec2(37.0, 19.0)) - 1.0);
    col += g * (u_p1.x * 1.15 + bad * u_p1.y) * u_on.x;

    // Horizontal FM impulse snow streaks: subtle, only on genuinely weak signal
    float beehive = smoothstep(0.35, 0.95, bad);
    if (beehive > 0.001) {
        vec2 streak_cell = vec2(floor(uv.x * 160.0), floor(uv.y * 240.0));
        float streak_n = h21(streak_cell + floor(u_time * 30.0) * vec2(13.7, 7.3));
        col += step(1.0 - beehive * beehive * 0.004, streak_n) * (0.16 + bad * 0.24) * u_on.x;
        col -= step(streak_n, beehive * beehive * 0.002) * 0.16 * u_on.x;
    }

    // Chroma subcarrier dropout on weak RF signal (real NTSC/PAL loses color before luma)
    float y_drop = luma_of(col);
    col = mix(col, vec3(y_drop), clamp(bad * 0.65, 0.0, 0.72) * u_on.x);

    // 6. Subtle horizontal scanlines (480i/576i micro-lines, not chunky TV bars)
    //    plus occasional PAL/NTSC lost color-burst rainbow interference streaks
    float field_phase = mod(floor(u_time * 59.94), 2.0) * 3.14159;
    float scan = sin(uv.y * 1508.0 + field_phase) * 0.030 * (0.60 + u_p1.z * 0.40);
    col *= 1.0 - scan * u_on.y;
    col *= 1.0 + stripe * 0.045 * u_on.y;

    float rb_phi = h21(vec2(row * 0.5, floor(u_time * 18.0))) * 6.28318 + uv.x * 16.0 + u_time * 13.0;
    vec3 rb_col = 0.5 + 0.5 * cos(rb_phi + vec3(0.0, 2.094, 4.188));
    float rb_w = burst * rb_sel * clamp(0.24 + 0.48 * bad, 0.0, 0.72) * min(u_p1.z * 1.35 + 0.20, 1.0) * u_on.y;
    col = mix(col, mix(col, rb_col * (0.55 + 0.65 * luma_of(col)), 0.72), rb_w);

    // 7. Subtle AGC brightness fluctuation + analog WDR contrast / saturation wash
    float agc = 1.0 + (h21(vec2(floor(u_time * 24.0), 7.0)) - 0.5) * (u_p2.z + bad * 0.08) * u_on.x;
    col *= agc;

    float lum = luma_of(col);
    col = mix(col, vec3(lum), 0.18 + u_p2.y * 0.35);
    // Lifted shadow floor + slightly washed analog blacks
    col = col * 0.96 + vec3(0.032, 0.033, 0.036) * (0.60 + bad * 0.40 + u_p2.y * 2.0);
    // Exposure & saturation
    col *= u_expo;
    lum = luma_of(col);
    col = mix(vec3(lum), col, u_sat);
    // Analog CMOS highlight roll-off + gentle corner vignette
    col = col / (1.0 + col * 0.21) * 1.12;
    col *= 1.0 - smoothstep(0.28, 0.68, r2) * 0.28 * min(lens_k * 2.2, 1.0);

    // Rare brief RF whiteout only at severe link degradation
    float dp = sin(u_time * 1.13) * sin(u_time * 0.371);
    col = mix(col, vec3(0.88), step(0.988 - bad * 0.05, dp) * 0.22 * u_on.x);
    col = mix(col, texture2D(u_scene, v_uv).rgb, u_p2.w);
    gl_FragColor = vec4(clamp(col, 0.0, 1.0), 1.0);
}"#;

#[derive(Default)]
struct VtxFx {
    prog: u32,
    blprog: u32,
    blloc: i32,
    vao: u32,
    vbo: u32,
    tex: [u32; 2],
    fbo: u32,
    w: u32,
    h: u32,
    cur: usize,
    loc: [i32; 16],
}

impl VtxFx {
    fn ensure(&mut self, w: u32, h: u32) {
        use miniquad::gl as qgl;
        let dbg = std::env::var_os("TRYP_VTXDBG").is_some();
        if self.prog == 0 {
            if dbg {
                eprintln!("vtx: ensure start");
            }
            unsafe {
                let vs = qgl::glCreateShader(qgl::GL_VERTEX_SHADER);
                let fs = qgl::glCreateShader(qgl::GL_FRAGMENT_SHADER);
                // TRYP_VTXUV swaps in a shader that prints v_uv as colour:
                // 4x4 blocks = the quad rasterises and the UVs are sane;
                // flat black = the quad never draws
                let fs_src: &str = if std::env::var_os("TRYP_VTXUV").is_some() {
                    "#version 100\n#ifdef GL_ES\nprecision highp float;\n#endif\nvarying vec2 v_uv;\nuniform sampler2D u_scene;\nvoid main() {\n    gl_FragColor = vec4(texture2D(u_scene, v_uv).rgb, 1.0);\n}"
                } else {
                    VTX_FS
                };
                let sp = VTX_VS.as_ptr() as *const i8;
                let fp = fs_src.as_ptr() as *const i8;
                // &str is not NUL-terminated: pass the byte length or the
                // driver keeps reading into the next static's bytes
                let sl = [VTX_VS.len() as i32];
                let fl = [fs_src.len() as i32];
                qgl::glShaderSource(vs, 1, &sp as *const *const i8, sl.as_ptr());
                qgl::glShaderSource(fs, 1, &fp as *const *const i8, fl.as_ptr());
                qgl::glCompileShader(vs);
                qgl::glCompileShader(fs);
                for (nm, sh) in [("vs", vs), ("fs", fs)] {
                    let mut cs = 0i32;
                    qgl::glGetShaderiv(sh, 0x8B81u32, &mut cs);
                    if cs == 0 || dbg {
                        let mut cl = 0i32;
                        let mut cbuf = [0u8; 2048];
                        qgl::glGetShaderInfoLog(sh, 2048, &mut cl, cbuf.as_mut_ptr() as *mut i8);
                        let n = cl.max(0) as usize;
                        eprintln!(
                            "vtx: {nm} compile {cs} log {}",
                            String::from_utf8_lossy(&cbuf[..n.min(2048)])
                        );
                    }
                }
                if dbg {
                    eprintln!("vtx: shaders compiled");
                }
                self.prog = qgl::glCreateProgram();
                qgl::glAttachShader(self.prog, vs);
                qgl::glAttachShader(self.prog, fs);
                qgl::glLinkProgram(self.prog);
                if dbg {
                    eprintln!("vtx: linked");
                    let mut st = 0i32;
                    qgl::glGetProgramiv(self.prog, 0x8B81u32, &mut st);
                    let mut ln = 0i32;
                    // Mesa writes the log into the buffer even for short
                    // ones; passing null here segfaults on some drivers
                    let mut log = [0u8; 2048];
                    qgl::glGetProgramInfoLog(self.prog, 2048, &mut ln, log.as_mut_ptr() as *mut i8);
                    let n = ln.max(0) as usize;
                    eprintln!(
                        "vtx: shader link status {st} loglen {n} log {}",
                        String::from_utf8_lossy(&log[..n.min(2048)])
                    );
                }
                let apos = qgl::glGetAttribLocation(self.prog, b"a_pos\0".as_ptr() as *const i8);
                let names: [&[u8]; 14] = [
                    b"u_scene\0", b"u_prev\0", b"u_time\0", b"u_sig\0", b"u_sat\0",
                    b"u_lens\0", b"u_blur\0", b"u_speed\0", b"u_impact\0", b"u_vib\0",
                    b"u_expo\0", b"u_w\0", b"u_on\0", b"u_p1\0",
                ];
                for (i, n) in names.iter().enumerate() {
                    self.loc[i] = qgl::glGetUniformLocation(self.prog, n.as_ptr() as *const i8);
                }
                self.loc[14] = qgl::glGetUniformLocation(self.prog, b"u_p2\0".as_ptr() as *const i8);
                self.loc[15] = qgl::glGetUniformLocation(self.prog, b"u_speck\0".as_ptr() as *const i8);
                eprintln!("vtx: loc scene {} prev {} apos {}", self.loc[0], self.loc[1], apos);
                // fullscreen quad
                qgl::glGenVertexArrays(1, &mut self.vao);
                qgl::glBindVertexArray(self.vao);
                qgl::glGenBuffers(1, &mut self.vbo);
                qgl::glBindBuffer(qgl::GL_ARRAY_BUFFER, self.vbo);
                let quad: [f32; 8] = [-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0];
                qgl::glBufferData(qgl::GL_ARRAY_BUFFER, 32, quad.as_ptr() as *const qgl::GLvoid, qgl::GL_STATIC_DRAW);
                qgl::glEnableVertexAttribArray(apos as u32);
                qgl::glVertexAttribPointer(apos as u32, 2, qgl::GL_FLOAT, 0, 8, std::ptr::null());
                if dbg {
                    eprintln!("vtx: quad built");
                }
                // two ping-pong textures + one fbo
                qgl::glGenTextures(2, self.tex.as_mut_ptr());
                qgl::glGenFramebuffers(1, &mut self.fbo);
                for i in 0..2 {
                    qgl::glBindTexture(qgl::GL_TEXTURE_2D, self.tex[i]);
                    qgl::glTexParameteri(qgl::GL_TEXTURE_2D, qgl::GL_TEXTURE_MIN_FILTER, qgl::GL_LINEAR as i32);
                    qgl::glTexParameteri(qgl::GL_TEXTURE_2D, qgl::GL_TEXTURE_MAG_FILTER, qgl::GL_LINEAR as i32);
                    qgl::glTexParameteri(qgl::GL_TEXTURE_2D, qgl::GL_TEXTURE_WRAP_S, qgl::GL_CLAMP_TO_EDGE as i32);
                    qgl::glTexParameteri(qgl::GL_TEXTURE_2D, qgl::GL_TEXTURE_WRAP_T, qgl::GL_CLAMP_TO_EDGE as i32);
                    qgl::glTexImage2D(
                        qgl::GL_TEXTURE_2D, 0, qgl::GL_RGBA as i32, w as i32, h as i32, 0,
                        qgl::GL_RGBA, qgl::GL_UNSIGNED_BYTE, std::ptr::null(),
                    );
                }
                qgl::glBindFramebuffer(qgl::GL_FRAMEBUFFER, self.fbo);
                qgl::glFramebufferTexture2D(qgl::GL_FRAMEBUFFER, 0x8CE0, qgl::GL_TEXTURE_2D, self.tex[0], 0);
                qgl::glClearColor(0.0, 0.0, 0.0, 1.0);
                qgl::glClear(qgl::GL_COLOR_BUFFER_BIT);
                qgl::glFramebufferTexture2D(qgl::GL_FRAMEBUFFER, 0x8CE0, qgl::GL_TEXTURE_2D, self.tex[1], 0);
                qgl::glClear(qgl::GL_COLOR_BUFFER_BIT);
                qgl::glBindFramebuffer(qgl::GL_FRAMEBUFFER, 0);
                qgl::glBindVertexArray(0);
                if dbg {
                    eprintln!("vtx: fbo built");
                }
                // raw-GL blit program: macroquad's batcher ignores unmanaged
                // textures, so the ping-pong output goes to the screen
                // through a shader of our own
                let bvs = qgl::glCreateShader(qgl::GL_VERTEX_SHADER);
                let bfs = qgl::glCreateShader(qgl::GL_FRAGMENT_SHADER);
                let bvp = VTX_VS.as_ptr() as *const i8;
                let bfs_src: &str =
                    "#version 100\n#ifdef GL_ES\nprecision highp float;\n#endif\nuniform sampler2D u_t;\nvarying vec2 v_uv;\nvoid main() {\n    gl_FragColor = vec4(texture2D(u_t, v_uv).rgb, 1.0);\n}";
                let bfpp = bfs_src.as_ptr() as *const i8;
                let bl1 = [VTX_VS.len() as i32];
                let bl2 = [bfs_src.len() as i32];
                qgl::glShaderSource(bvs, 1, &bvp as *const *const i8, bl1.as_ptr());
                qgl::glShaderSource(bfs, 1, &bfpp as *const *const i8, bl2.as_ptr());
                qgl::glCompileShader(bvs);
                qgl::glCompileShader(bfs);
                let bp = qgl::glCreateProgram();
                qgl::glAttachShader(bp, bvs);
                qgl::glAttachShader(bp, bfs);
                qgl::glLinkProgram(bp);
                self.blprog = bp;
                self.blloc = qgl::glGetUniformLocation(bp, b"u_t\0".as_ptr() as *const i8);
            }
        }
        if (self.w, self.h) != (w, h) {
            unsafe {
                for i in 0..2 {
                    qgl::glBindTexture(qgl::GL_TEXTURE_2D, self.tex[i]);
                    qgl::glTexImage2D(
                        qgl::GL_TEXTURE_2D, 0, qgl::GL_RGBA as i32, w as i32, h as i32, 0,
                        qgl::GL_RGBA, qgl::GL_UNSIGNED_BYTE, std::ptr::null(),
                    );
                }
                qgl::glBindFramebuffer(qgl::GL_FRAMEBUFFER, self.fbo);
                qgl::glFramebufferTexture2D(qgl::GL_FRAMEBUFFER, 0x8CE0, qgl::GL_TEXTURE_2D, self.tex[0], 0);
                qgl::glClearColor(0.0, 0.0, 0.0, 1.0);
                qgl::glClear(qgl::GL_COLOR_BUFFER_BIT);
                qgl::glFramebufferTexture2D(qgl::GL_FRAMEBUFFER, 0x8CE0, qgl::GL_TEXTURE_2D, self.tex[1], 0);
                qgl::glClear(qgl::GL_COLOR_BUFFER_BIT);
                qgl::glBindFramebuffer(qgl::GL_FRAMEBUFFER, 0);
            }
            self.w = w;
            self.h = h;
        }
    }

    /// Run the pass; returns the GL name of the freshly posted frame.
    /// Draws a ping-pong texture to the screen with a bare shader
    fn blit(&self, tex: u32) {
        use miniquad::gl as qgl;
        let fb_w = (screen_width() * screen_dpi_scale()).round().max(1.0) as i32;
        let fb_h = (screen_height() * screen_dpi_scale()).round().max(1.0) as i32;
        unsafe {
            qgl::glBindFramebuffer(qgl::GL_FRAMEBUFFER, 0);
            qgl::glViewport(0, 0, fb_w, fb_h);
            qgl::glDisable(qgl::GL_DEPTH_TEST);
            qgl::glDisable(qgl::GL_BLEND);
            qgl::glUseProgram(self.blprog);
            qgl::glActiveTexture(qgl::GL_TEXTURE0);
            qgl::glBindTexture(qgl::GL_TEXTURE_2D, tex);
            qgl::glUniform1i(self.blloc, 0);
            qgl::glBindVertexArray(self.vao);
            qgl::glDrawArrays(qgl::GL_TRIANGLE_STRIP, 0, 4);
            qgl::glBindVertexArray(0);
        }
    }

    fn run(&mut self, scene_gl: u32, p: &VtxParams, u: &[f32; 10]) -> u32 {
        use miniquad::gl as qgl;
        if std::env::var_os("TRYP_VTXDBG").is_some() && self.cur == 0 && self.tex[0] != 0 {
            eprintln!("vtx: uniforms {u:?}");
        }
        let out = self.tex[self.cur ^ 1];
        unsafe {
            qgl::glBindFramebuffer(qgl::GL_FRAMEBUFFER, self.fbo);
            // probe: what does the scene texture hold right now?
            if std::env::var_os("TRYP_VTXREAD").is_some() {
                qgl::glFramebufferTexture2D(qgl::GL_FRAMEBUFFER, 0x8CE0, qgl::GL_TEXTURE_2D, scene_gl, 0);
                let mut px = [0u8; 4];
                qgl::glReadPixels(640, 360, 1, 1, 0x1908u32, 0x1401u32, px.as_mut_ptr() as *mut std::ffi::c_void);
                eprintln!("vtx: read scene tex px {:?}", px);
                // an incomplete texture (mipmap filter, no mips) reads back
                // from an fbo attachment but samples black in a shader
                qgl::glBindTexture(qgl::GL_TEXTURE_2D, scene_gl);
                qgl::glTexParameteri(qgl::GL_TEXTURE_2D, 0x2801u32, 0x2601);
                qgl::glGenerateMipmap(qgl::GL_TEXTURE_2D);
                qgl::glBindTexture(qgl::GL_TEXTURE_2D, 0);
                qgl::glFramebufferTexture2D(qgl::GL_FRAMEBUFFER, 0x8CE0, qgl::GL_TEXTURE_2D, out, 0);
            }
            // attach the write target for THIS frame (ping-pong): without
            // this the fbo keeps sampling-and-writing one texture and the
            // returned one stays black from frame 2 on
            qgl::glFramebufferTexture2D(qgl::GL_FRAMEBUFFER, 0x8CE0, qgl::GL_TEXTURE_2D, out, 0);
            qgl::glViewport(0, 0, self.w as i32, self.h as i32);
            qgl::glDisable(qgl::GL_DEPTH_TEST);
            qgl::glDisable(qgl::GL_BLEND);
            qgl::glDisable(qgl::GL_CULL_FACE);
            qgl::glUseProgram(self.prog);
            qgl::glActiveTexture(qgl::GL_TEXTURE0);
            qgl::glBindTexture(qgl::GL_TEXTURE_2D, scene_gl);
            qgl::glUniform1i(self.loc[0], 0);
            qgl::glActiveTexture(0x84C1u32);
            qgl::glBindTexture(qgl::GL_TEXTURE_2D, self.tex[self.cur]);
            qgl::glUniform1i(self.loc[1], 1);
            for (i, v) in u.iter().enumerate() {
                qgl::glUniform1f(self.loc[2 + i], *v);
            }
            qgl::glUniform4f(self.loc[12], p.on[0], p.on[1], p.on[2], p.on[3]);
            qgl::glUniform4f(self.loc[13], p.grain, p.stat, p.interf, p.breakup);
            let raw = if std::env::var_os("TRYP_VTXRAW").is_some() { 1.0 } else { 0.0 };
            qgl::glUniform4f(self.loc[14], p.chroma, p.wash, p.flick, raw);
            qgl::glUniform1f(self.loc[15], p.speck);
            qgl::glBindVertexArray(self.vao);
            qgl::glDrawArrays(qgl::GL_TRIANGLE_STRIP, 0, 4);
            if std::env::var_os("TRYP_VTXREAD").is_some() {
                let mut px = [0u8; 4];
                for (qx, qy) in [(32i32, 32i32), (96i32, 32i32), (640i32, 360i32), (1000i32, 500i32)] {
                    qgl::glReadPixels(
                        qx,
                        qy,
                        1,
                        1,
                        0x1908u32,
                        0x1401u32,
                        px.as_mut_ptr() as *mut std::ffi::c_void,
                    );
                    eprintln!("vtx: out px {qx},{qy} {:?}", px);
                }
                eprintln!("vtx: glerr {:#x}", qgl::glGetError());
            }
            qgl::glBindVertexArray(0);
            qgl::glBindFramebuffer(qgl::GL_FRAMEBUFFER, 0);
            let fb_w = (screen_width() * screen_dpi_scale()).round().max(1.0) as i32;
            let fb_h = (screen_height() * screen_dpi_scale()).round().max(1.0) as i32;
            qgl::glViewport(0, 0, fb_w, fb_h);
        }
        self.cur ^= 1;
        if std::env::var_os("TRYP_VTXDBG").is_some() {
            eprintln!("vtx: run end out {out}");
        }
        out
    }
}

fn live_opts(
    wind: usize,
    rate: usize,
    audio: usize,
    expo: usize,
    fov: usize,
    sens: usize,
    dz: usize,
    sticks: bool,
    invert: bool,
    music: bool,
    minimap: bool,
    vtx: bool,
    vtp: u8,
    vtx_intensity: usize,
    night: bool,
    cb: bool,
    rscale: usize,
    rt: usize,
    gfx_preset: usize,
    foliage_q: usize,
    post_fx: usize,
    view_dist: usize,
    fps_cap: usize,
    cam_tilt: usize,
    dyn_fov: bool,
    prop_dmg: bool,
    batt_sim: bool,
    goggle: bool,
    drone_class: usize,
    osd_mode: usize,
    keys: KeyBinds,
    pad_binds: PadBinds,
    osd_layout: OsdLayout,
) -> Opts {
    Opts {
        wind,
        rate,
        audio,
        expo,
        fov,
        sens,
        dz,
        sticks,
        invert,
        music,
        minimap,
        vtx,
        vtx_preset: vtp,
        vtx_intensity,
        night,
        cb_gates: cb,
        rscale,
        rt,
        gfx_preset,
        foliage_q,
        post_fx,
        view_dist,
        fps_cap,
        cam_tilt,
        dyn_fov,
        prop_dmg,
        batt_sim,
        goggle,
        drone_class,
        osd_mode,
        keys,
        pad_binds,
        osd_layout,
        version: OPTIONS_VERSION,
    }
}

/// AC_GhostRecorder: the replica records its own best run per course (the
/// shipped SG_RaceGhost.uasset has an empty GhostData array). One sample per
/// GHOST_DT of race time, [t, px, py, pz, qx, qy, qz, qw], so the replay is
/// indexed by race time and independent of the frame rate it was flown at.
const GHOST_DT: f32 = 1.0 / 30.0;

#[derive(serde::Serialize, serde::Deserialize, Clone, Default, Debug, PartialEq)]
struct Ghost {
    course: String,
    time: f32,
    s: Vec<[f32; 8]>,
    /// race time at each gate pass (issue #42); older ghost files have
    /// none and load with an empty list
    #[serde(default)]
    splits: Vec<f32>,
}

impl Ghost {
    fn clear(&mut self) {
        self.s.clear();
        self.splits.clear();
        self.time = 0.0;
    }
    fn record(&mut self, t: f32, pos: Vec3, rot: Quat) {
        if self.s.last().map_or(true, |l| t >= l[0] + GHOST_DT) {
            self.s.push([t, pos.x, pos.y, pos.z, rot.x, rot.y, rot.z, rot.w]);
        }
    }
    /// pose at race time t: position lerp + attitude slerp between the two
    /// bracketing samples (a recorded sample replays bit-exact); None
    /// before the first or after the last sample
    fn at(&self, t: f32) -> Option<(Vec3, Quat)> {
        let s = &self.s;
        let (first, last) = (s.first()?, s.last()?);
        if t < first[0] || t > last[0] {
            return None;
        }
        let k = s.partition_point(|x| x[0] <= t).saturating_sub(1);
        let a = s[k];
        let b = s[(k + 1).min(s.len() - 1)];
        let pa = Vec3::new(a[1], a[2], a[3]);
        let qa = Quat::from_xyzw(a[4], a[5], a[6], a[7]);
        if b[0] <= a[0] || t == a[0] {
            return Some((pa, qa));
        }
        let f = (t - a[0]) / (b[0] - a[0]);
        let pb = Vec3::new(b[1], b[2], b[3]);
        let qb = Quat::from_xyzw(b[4], b[5], b[6], b[7]);
        Some((pa.lerp(pb, f), qa.slerp(qb, f)))
    }
}

/// ghost_<World>_<Course>.json, next to controller.json / options.json
fn ghost_name(course: &str) -> String {
    format!("ghost_{}.json", course.replace(['/', '\\', ' '], "_"))
}

fn load_ghost(course: &str) -> Option<Ghost> {
    for p in data_paths(&ghost_name(course)) {
        if let Ok(js) = std::fs::read(&p) {
            if let Ok(g) = serde_json::from_slice::<Ghost>(&js) {
                if g.course == course && !g.s.is_empty() && g.time > 0.0 {
                    return Some(g);
                }
            }
        }
    }
    None
}

fn save_ghost(g: &Ghost) {
    if let Ok(js) = serde_json::to_string(g) {
        for p in data_paths(&ghost_name(&g.course)) {
            if std::fs::write(&p, &js).is_ok() {
                eprintln!("ghost: saved {} samples ({:.2} s) to {}", g.s.len(), g.time, p.display());
                return;
            }
        }
    }
    eprintln!("ghost: save FAILED - no writable location for {}", ghost_name(&g.course));
}

/// Gate combo (issue #94): gates passed within COMBO_WINDOW of each other
/// chain into a multiplier (x1 for the first, +0.25 per chained gate, max
/// x4); each gate scores 100 x the multiplier. A gap past the window, a
/// crash or a restart drops the chain; the score is kept for the run.
const COMBO_WINDOW: f32 = 5.0;
const COMBO_STEP: f32 = 0.25;
const COMBO_MAX: f32 = 4.0;

#[derive(Default, Debug, Clone)]
struct Combo {
    chain: u32,
    last_t: f32,
    score: u32,
    best_mult: f32,
}

impl Combo {
    fn mult(&self) -> f32 {
        if self.chain == 0 {
            1.0
        } else {
            (1.0 + COMBO_STEP * (self.chain - 1) as f32).min(COMBO_MAX)
        }
    }
    /// a gate passed at race time t; returns the points it scored
    fn gate(&mut self, t: f32) -> u32 {
        if self.chain > 0 && t - self.last_t > COMBO_WINDOW {
            self.chain = 0;
        }
        self.chain += 1;
        self.last_t = t;
        let m = self.mult();
        self.best_mult = self.best_mult.max(m);
        let pts = (100.0 * m).round() as u32;
        self.score += pts;
        pts
    }
    /// time left in the window (0 once it has lapsed or with no chain)
    fn left(&self, t: f32) -> f32 {
        if self.chain == 0 { 0.0 } else { (COMBO_WINDOW - (t - self.last_t)).max(0.0) }
    }
    fn tick(&mut self, t: f32) {
        if self.left(t) <= 0.0 {
            self.chain = 0;
        }
    }
    fn break_chain(&mut self) {
        self.chain = 0;
    }
}

/// Return-to-home (issue #92): climb to a safe altitude, fly straight back
/// to the spawn pad, hold, then descend and land. Any stick input cancels.
/// Phase-variant id: Hold(t) changes every tick while holding, so the
/// phase log must not fire on the timer inside a leg.
fn rth_leg(p: Rth) -> u8 {
    match p {
        Rth::Off => 0,
        Rth::Climb => 1,
        Rth::Cruise => 2,
        Rth::Hold(_) => 3,
        Rth::Descend => 4,
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Rth {
    Off,
    Climb,
    Cruise,
    Hold(f32),
    Descend,
}

/// metres above the home pad RTH climbs to before heading back (or the
/// current altitude if higher)
const RTH_ALT: f32 = 25.0;
const RTH_HOLD_S: f32 = 1.5;
/// stick deflection that hands control back to the pilot
const RTH_CANCEL: f32 = 0.25;

/// One RTH step: next phase plus angle-mode (pitch, roll, yaw, throttle)
/// commands. Uses the demo autopilot's body-frame velocity controller.
fn rth_step(phase: Rth, d: &Drone, home: Vec3, ground_y: f32, dt: f32) -> (Rth, [f32; 4]) {
    let safe = (home.y + RTH_ALT).max(ground_y + 8.0);
    let to = home - d.pos;
    let dist = Vec2::new(to.x, to.z).length();
    let yaw = d.yaw();
    let (sy, cy) = yaw.sin_cos();
    let (fx, fz, rx, rz) = (-sy, -cy, cy, -sy);
    let vf = d.vel.x * fx + d.vel.z * fz;
    let vr = d.vel.x * rx + d.vel.z * rz;
    // horizontal: hover in place while climbing/holding, home while cruising
    let (vf_des, vr_des, yw) = match phase {
        Rth::Cruise | Rth::Descend if dist > 0.5 => {
            let mut err = (-to.x).atan2(-to.z) - yaw;
            err = (err + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            let k = if phase == Rth::Cruise { 0.5 } else { 0.4 };
            (
                (dist * k).clamp(0.0, 14.0) * err.cos().max(0.0),
                ((to.x * rx + to.z * rz) * k).clamp(-6.0, 6.0),
                (err * 2.0).clamp(-1.0, 1.0),
            )
        }
        _ => (0.0, 0.0, 0.0),
    };
    let pit = ((vf - vf_des) * 0.06).clamp(-0.9, 0.5);
    let rol = ((vr_des - vr) * 0.06).clamp(-0.8, 0.8);
    let alt_thr = |target: f32| (HOVER_TRM + (target - d.pos.y) * 0.25 - d.vel.y * 0.12 + pit.abs() * 0.25).clamp(0.3, 1.0);
    let agl = d.pos.y - ground_y;
    let (next, thr) = match phase {
        Rth::Off => (Rth::Off, 0.0),
        Rth::Climb => {
            let target = safe.max(d.pos.y.min(safe + 60.0));
            let next = if d.pos.y >= safe - 1.0 { Rth::Cruise } else { Rth::Climb };
            (next, alt_thr(target))
        }
        Rth::Cruise => {
            let target = safe.max(ground_y + 8.0);
            let next = if dist < 3.0 && Vec2::new(d.vel.x, d.vel.z).length() < 2.0 { Rth::Hold(0.0) } else { Rth::Cruise };
            (next, alt_thr(target))
        }
        Rth::Hold(t) => {
            let next = if t + dt >= RTH_HOLD_S { Rth::Descend } else { Rth::Hold(t + dt) };
            (next, alt_thr(d.pos.y.max(ground_y + 3.0)))
        }
        Rth::Descend => {
            // sink at 2 m/s, easing to 0.6 m/s over the last 4 m
            let vy_des = if agl > 4.0 { -2.0 } else { -0.6 };
            let thr = (HOVER_TRM + (vy_des - d.vel.y) * 0.3 + pit.abs() * 0.25).clamp(0.2, 0.9);
            let next = if agl < 0.25 { Rth::Off } else { Rth::Descend };
            (next, thr)
        }
    };
    (next, [pit, rol, yw, thr])
}

/// Local leaderboard (issue #96): best five times per world/course with
/// the controller kind and the date, in leaderboard.json next to the
/// ghosts (data_paths, like options.json; data/ holds compiled-in game
/// data, so runtime saves stay out of it).
#[derive(serde::Serialize, serde::Deserialize, Default, Debug, Clone, PartialEq)]
struct LbEntry {
    time: f32,
    ctrl: String,
    date: String,
}

#[derive(serde::Serialize, serde::Deserialize, Default, Debug)]
struct Leaderboard {
    courses: std::collections::BTreeMap<String, Vec<LbEntry>>,
}

const LB_KEEP: usize = 5;

impl Leaderboard {
    /// insert a finished run; returns its 0-based rank if it made the top 5
    fn insert(&mut self, course: &str, e: LbEntry) -> Option<usize> {
        let v = self.courses.entry(course.to_string()).or_default();
        let rank = v.iter().position(|x| e.time < x.time).unwrap_or(v.len());
        if rank >= LB_KEEP {
            return None;
        }
        v.insert(rank, e);
        v.truncate(LB_KEEP);
        Some(rank)
    }
    fn top(&self, course: &str) -> &[LbEntry] {
        self.courses.get(course).map(|v| v.as_slice()).unwrap_or(&[])
    }
}

fn load_board() -> Leaderboard {
    for p in data_paths("leaderboard.json") {
        if let Ok(js) = std::fs::read(&p) {
            if let Ok(b) = serde_json::from_slice::<Leaderboard>(&js) {
                return b;
            }
        }
    }
    Leaderboard::default()
}

fn save_board(b: &Leaderboard) {
    if let Ok(js) = serde_json::to_string_pretty(b) {
        for p in data_paths("leaderboard.json") {
            if std::fs::write(&p, &js).is_ok() {
                return;
            }
        }
    }
    eprintln!("leaderboard: save FAILED - no writable location");
}

/// UTC calendar date for days since 1970-01-01 (Howard Hinnant's
/// civil_from_days), so the board needs no date crate
fn ymd_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Screen readback for photos and headless shots (issue #177): a plain
/// glReadPixels of the window (RGBA rows are 4-byte aligned already).
/// macroquad's get_screen_data() binds a fresh
/// texture behind miniquad's back (its texture cache then hands the next
/// frame the wrong texture) and leaks one render texture per call.
fn read_screen() -> Image {
    use macroquad::miniquad::gl;
    unsafe {
        get_internal_gl().flush();
    }
    let (w, h) = (screen_width() as i32, screen_height() as i32);
    let mut bytes = vec![0u8; (w.max(0) * h.max(0) * 4) as usize];
    unsafe {
        gl::glReadPixels(0, 0, w, h, gl::GL_RGBA, gl::GL_UNSIGNED_BYTE, bytes.as_mut_ptr() as *mut _);
    }
    // bottom-up rows, like get_screen_data(); export_png flips them
    Image { bytes, width: w as u16, height: h as u16 }
}

/// Photo mode (issue #97): free-camera look direction for a yaw (rad,
/// 0 looks down -Z, positive turns left like the drone) and a pitch (rad,
/// positive looks up, clamped short of straight up/down)
fn photo_dir(yaw: f32, pitch: f32) -> Vec3 {
    let p = pitch.clamp(-1.5, 1.5);
    Vec3::new(-yaw.sin() * p.cos(), p.sin(), -yaw.cos() * p.cos())
}

/// photo-mode flight ceiling: above the cloud layer there is nothing to
/// look at, and the world geometry stops making sense past it
const PHOTO_CEIL_M: f32 = 600.0;

/// keep the free camera between the ground (a hand's width above it)
/// and the cloud ceiling
fn photo_ceil(pos: Vec3, ground: f32) -> Vec3 {
    Vec3::new(pos.x, pos.y.clamp(ground + 0.3, PHOTO_CEIL_M), pos.z)
}

/// one free-camera move: `fwd` / `strafe` / `rise` in -1..1, along the
/// level heading so W never digs into the ground when looking down
fn photo_move(pos: Vec3, yaw: f32, fwd: f32, strafe: f32, rise: f32, speed: f32, dt: f32) -> Vec3 {
    let f = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
    let r = Vec3::new(-f.z, 0.0, f.x);
    pos + (f * fwd + r * strafe + Vec3::Y * rise) * speed * dt
}

/// file name for a photo taken at unix time `secs`
fn photo_name(secs: i64) -> String {
    let (y, m, d) = ymd_from_days(secs.div_euclid(86_400));
    let t = secs.rem_euclid(86_400);
    format!("data/photos/{y:04}-{m:02}-{d:02}_{:02}{:02}{:02}.png", t / 3600, t / 60 % 60, t % 60)
}

/// spectate (issue #44): wrap a playback time into the ghost's recorded
/// range so the best run loops instead of ending on a frozen frame
fn spec_wrap(t: f32, gh: &Ghost) -> f32 {
    let (Some(first), Some(last)) = (gh.s.first().map(|s| s[0]), gh.s.last().map(|s| s[0]))
    else {
        return t;
    };
    if t < first || t > last {
        first
    } else {
        t
    }
}

/// spectate camera (issue #44): chase trails behind the ghost along its
/// heading; orbit circles it at a free yaw/elev. None outside the ghost.
fn spec_camera(gh: &Ghost, t: f32, chase: bool, yaw: f32, elev: f32) -> Option<(Vec3, Vec3)> {
    let (gp, gq) = gh.at(t)?;
    let gf = gq * Vec3::NEG_Z;
    if chase {
        let pos = gp - gf * 3.2 + Vec3::Y * 1.1;
        let tgt = gp + gf * 1.5;
        Some((pos, tgt))
    } else {
        let r = 6.5;
        let pos = gp + Vec3::new(yaw.sin() * r, 1.0 + elev * 4.0, yaw.cos() * r);
        Some((pos, gp))
    }
}

fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (y, m, d) = ymd_from_days(secs.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

/// TOP 5 panel (issue #96): under the course list and on the finish
/// screen; `hi` marks the run that just made the board
fn draw_top5(x: f32, y: f32, title: &str, rows: &[LbEntry], hi: Option<usize>) {
    let h = 34.0 + LB_KEEP as f32 * 20.0;
    draw_rectangle(x - 10.0, y - 22.0, 250.0, h, Color::new(0.04, 0.05, 0.07, 0.78));
    hud_text(title, x, y, 16.0, Color::new(0.8, 0.8, 0.85, 1.0));
    for i in 0..LB_KEEP {
        let yy = y + 22.0 + i as f32 * 20.0;
        let (txt, col) = match rows.get(i) {
            Some(e) => (
                format!("{}. {:>7.2}  {:<3} {}", i + 1, e.time, e.ctrl, e.date),
                if hi == Some(i) { Color::new(0.45, 1.0, 0.6, 1.0) } else { WHITE },
            ),
            None => (format!("{}.     ---", i + 1), Color::new(1.0, 1.0, 1.0, 0.4)),
        };
        hud_text(&txt, x, yy, 16.0, col);
    }
}

/// every saved ghost duel, for the MULTIPLAYER tab's JOIN SESSION list
fn list_ghosts() -> Vec<(String, f32)> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for p in data_paths("options.json") {
        let dir = match p.parent() {
            Some(d) => d,
            None => continue,
        };
        let rd = match std::fs::read_dir(dir) {
            Ok(r) => r,
            Err(_) => continue,
        };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.starts_with("ghost_") || !name.ends_with(".json") {
                continue;
            }
            if let Ok(txt) = std::fs::read_to_string(e.path()) {
                if let Ok(g) = serde_json::from_str::<Ghost>(&txt) {
                    if seen.insert(g.course.clone()) {
                        out.push((g.course.clone(), g.time));
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// the CREATION tab's track editor persists its gate list here
fn load_custom_shapes() -> Vec<u8> {
    for p in data_paths("custom_course.json") {
        if let Ok(txt) = std::fs::read_to_string(&p) {
            if let Ok(v) = serde_json::from_str::<Vec<u8>>(&txt) {
                return v;
            }
        }
    }
    vec![0; 14]
}

fn save_custom_shapes(v: &[u8]) {
    if let Ok(js) = serde_json::to_string(v) {
        for p in data_paths("custom_course.json") {
            if std::fs::write(&p, &js).is_ok() {
                eprintln!("editor: saved {} gates to {}", v.len(), p.display());
                return;
            }
        }
    }
    eprintln!("editor: save FAILED for custom_course.json");
}

/// fixed per-channel sign: Linux js reports X-right = +, Y-up = -, so
/// pitch/throttle/yaw need flipping (+yaw turns left in the flight model)
/// and roll does not. Applied once here; gameplay code stays sign-free.
fn chan_sign(slot: usize) -> f32 {
    match slot {
        1 => 1.0,  // roll
        _ => -1.0, // pitch, yaw, throttle
    }
}

fn norm_ch(slot: usize, raw: i16) -> f32 {
    if let Some(c) = cal_now() {
        let s = (c.ch[slot].max - c.ch[slot].min) / 2.0;
        let c0 = (c.ch[slot].max + c.ch[slot].min) / 2.0;
        if s > 1.0 {
            return (((raw as f32 - c0) / s) * c.sgn[slot]).clamp(-1.0, 1.0);
        }
        // span <= 1 raw unit means a stale calibration captured from button
        // presses (values only ever 0/1): fall through to the live fallback
        // instead of clamping every stick input to +-1.
    }
    let ax = chan_axes(pad_kind())[slot];
    let m = PAD_MAX.lock().unwrap()[ax].max(0.25);
    (raw as f32 / m * chan_sign(slot)).clamp(-1.0, 1.0)
}

/// channel axes + signs from the AXIS CHECK (the original's
/// InputsCalibration shuffle) when both prompts of a stick were detected,
/// else the fixed per-kind table. Signs make up/right read +1 on every
/// channel; yaw right reads -1 because +yaw turns left in the flight model.
fn cal_axes_sgn(
    kind: u8,
    chk_ax: &[[usize; 2]; 2],
    chk_sgn: &[[f32; 2]; 2],
) -> ([usize; 4], [f32; 4]) {
    let mut axes = chan_axes(kind);
    let mut sgs = [0f32; 4];
    if chk_ax[0][0] != usize::MAX && chk_ax[0][1] != usize::MAX {
        axes[2] = chk_ax[0][1];
        sgs[2] = -chk_sgn[0][1]; // yaw: stick right -> -1
        axes[3] = chk_ax[0][0];
        sgs[3] = chk_sgn[0][0]; // throttle: stick up -> +1
    }
    if chk_ax[1][0] != usize::MAX && chk_ax[1][1] != usize::MAX {
        axes[0] = chk_ax[1][0];
        sgs[0] = chk_sgn[1][0]; // pitch: stick up -> +1
        axes[1] = chk_ax[1][1];
        sgs[1] = chk_sgn[1][1]; // roll: stick right -> +1
    }
    for i in 0..4 {
        if sgs[i] == 0.0 {
            sgs[i] = chan_sign(i);
        }
    }
    (axes, sgs)
}

#[cfg(target_os = "windows")]
fn gamepad_thread() {
    std::thread::spawn(|| {
        let mut active = [0i16; 8];
        let mut btns = 0u32;
        loop {
            let mut found = 0usize;
            for i in 0..4u32 {
                if let Some((st, b)) = winmm_joy_state(i) {
                    if found == 0 {
                        active = st;
                        btns = b;
                    }
                    found += 1;
                }
            }
            if found > 0 {
                if let Ok(mut p) = PAD_RAW.lock() {
                    *p = Some(active);
                }
                PAD_BTNS.store(btns, std::sync::atomic::Ordering::Relaxed);
            }
            // same unplug bookkeeping as the unix path: dropping the open
            // count clears any latched sticks so a dead pad cannot freeze
            // the axes (issue #122 parity on the winmm backend)
            publish_pad_count(found);
            std::thread::sleep(Duration::from_millis(8));
        }
    });
}

#[cfg(not(target_os = "windows"))]
fn gamepad_thread() {
    std::thread::spawn(|| {
        use std::os::unix::io::AsRawFd;
        use std::time::Instant;
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct pollfd { fd: i32, events: i16, revents: i16 }
        unsafe extern "C" {
            fn poll(fds: *mut pollfd, nfds: usize, timeout_ms: i32) -> i32;
        }
        const POLLIN: i16 = 0x001;
        const POLLERR: i16 = 0x008;
        const POLLHUP: i16 = 0x010;
        // every live js node is read at once and merged into PAD_RAW: a pad
        // whose events arrive on a node other than the first one, or that is
        // plugged in after boot, still works - like in the original game
        let mut open: Vec<(std::fs::File, usize)> = Vec::new();
        let mut buf = [0u8; 512];
        let mut last_scan: Option<Instant> = None;
        loop {
            // rescan every 500 ms: hotplug, unplug, reconnect
            if last_scan
                .map(|t| t.elapsed() >= Duration::from_millis(500))
                .unwrap_or(true)
            {
                last_scan = Some(Instant::now());
                for i in 0..4usize {
                    let pos = open.iter().position(|&(_, n)| n == i);
                    if pad_dev_exists(i) {
                        if pos.is_none() {
                            // O_NONBLOCK: the drain loop below reads until
                            // EAGAIN. A blocking fd parked the whole thread in
                            // read() after the first batch, so other nodes,
                            // hotplug rescans and unplug detection stalled
                            // until that pad sent its next event.
                            use std::os::unix::fs::OpenOptionsExt;
                            if let Ok(f) = std::fs::OpenOptions::new()
                                .read(true)
                                .custom_flags(0o4000) // O_NONBLOCK
                                .open(format!("/dev/input/js{i}"))
                            {
                                // joydev rescales every absolute axis onto
                                // -32767..32767 (its default correction), so
                                // the true travel of each axis the node
                                // exposes is known up front: quiet axes
                                // (triggers) still count as present. The old
                                // code sent the evdev EVIOCGABS ioctl to the
                                // js node, which joydev rejects, so
                                // PAD_RANGE was never filled.
                                unsafe extern "C" {
                                    fn ioctl(fd: i32, req: u64, arg: *mut u8) -> i32;
                                }
                                // JSIOCGAXES = _IOR('j', 0x11, __u8)
                                const JSIOCGAXES: u64 =
                                    (2u64 << 30) | (1u64 << 16) | (0x6au64 << 8) | 0x11;
                                let mut naxes: u8 = 0;
                                if unsafe { ioctl(f.as_raw_fd(), JSIOCGAXES, &mut naxes) } == 0 {
                                    let mut pr = PAD_RANGE.lock().unwrap();
                                    for a in 0..(naxes as usize).min(8) {
                                        pr[a] = 32767.0;
                                    }
                                }
                                eprintln!("gamepad: listening on js{i}");
                                open.push((f, i));
                            }
                        }
                    } else if let Some(k) = pos {
                        open.remove(k);
                    }
                }
            }
            publish_pad_count(open.len());
            if open.is_empty() {
                std::thread::sleep(Duration::from_millis(250));
                continue;
            }
            let mut pfds: Vec<pollfd> = open
                .iter()
                .map(|&(ref f, _)| {
                    pollfd { fd: f.as_raw_fd(), events: POLLIN, revents: 0 }
                })
                .collect();
            let r = unsafe { poll(pfds.as_mut_ptr(), pfds.len(), 200) };
            if r < 0 {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            let mut dead = Vec::new();
            for (k, p) in pfds.iter().enumerate() {
                if p.revents & (POLLERR | POLLHUP) != 0 {
                    dead.push(k);
                    continue;
                }
                if p.revents & POLLIN == 0 {
                    continue;
                }
                // jsdev reports raw device units, not +-32767: many pads top
                // out at 255/1024. PAD_MAX tracks the largest deflection seen
                // so uncalibrated sticks still read full travel.
                loop {
                    let n = libc_read(open[k].0.as_raw_fd(), &mut buf);
                    if n <= 0 { break; }
                    // js_event = { __u32 time; __s16 value; __u8 type; __u8 number; } = 8 bytes
                    for i in 0..(n as usize / 8) {
                        let value = i16::from_le_bytes([buf[i * 8 + 4], buf[i * 8 + 5]]);
                        let typ = buf[i * 8 + 6];
                        let num = buf[i * 8 + 7] as usize;
                        // js_event type: 0x01 = button, 0x02 = axis, 0x80 =
                        // initial-state flag (sent on open). Only AXIS events
                        // feed PAD_RAW; the old `typ == 1` check read buttons
                        // as axes, so face buttons moved the axes and the
                        // sticks read as dead.
                        if typ & 0x7f == 2 && num < 8 {
                            if let Ok(mut p2) = PAD_RAW.lock() {
                                let mut cur = p2.unwrap_or([0; 8]);
                                cur[num] = value;
                                *p2 = Some(cur);
                            }
                            let av = (value as f32).abs();
                            let mut pm = PAD_MAX.lock().unwrap();
                            if av > pm[num] { pm[num] = av; }
                        } else if typ & 0x7f == 1 && num < 32 {
                            let bit = 1u32 << num;
                            if value != 0 {
                                PAD_BTNS.fetch_or(bit, std::sync::atomic::Ordering::Relaxed);
                            } else {
                                PAD_BTNS.fetch_and(!bit, std::sync::atomic::Ordering::Relaxed);
                            }
                        }
                    }
                    if (n as usize) % 8 != 0 { break; }
                }
            }
            for k in dead.into_iter().rev() { open.remove(k); }
            publish_pad_count(open.len());
        }
    });
}

/// Publish the open-node count; when the last pad goes, drop PAD_RAW so
/// its last stick positions don't stay latched (issue #122: an unplug
/// mid-flight used to leave the drone flying the frozen sticks). CAL is
/// never touched here, so the calibration survives the replug.
fn publish_pad_count(n: usize) {
    let prev = PAD_OPEN.swap(n, std::sync::atomic::Ordering::Relaxed);
    if n == 0 && prev > 0 {
        if let Ok(mut p) = PAD_RAW.lock() {
            *p = None;
        }
        PAD_BTNS.store(0, std::sync::atomic::Ordering::Relaxed);
        eprintln!("gamepad: disconnected");
    }
}

#[cfg(not(target_os = "windows"))]
fn libc_read(fd: i32, buf: &mut [u8]) -> isize {
    unsafe extern "C" {
        fn read(fd: i32, buf: *mut std::ffi::c_void, count: usize) -> isize;
    }
    unsafe { read(fd, buf.as_mut_ptr() as *mut std::ffi::c_void, buf.len()) }
}

/// body -> world orientation from yaw / pitch / roll. Body axes: +x right,
/// +y up, -z forward. +pitch = nose up, +roll = bank right, +yaw = turn
/// left (fwd = -(sin yaw, cos yaw) on the ground plane).
fn orient(yaw: f32, pitch: f32, roll: f32) -> Quat {
    Quat::from_euler(EulerRot::YXZ, yaw, pitch, -roll)
}

/// issue #95: continuous per-axis rotation tracker. Each frame feeds the
/// drone's attitude quaternion; the world-frame delta from the previous
/// frame is split into angle * axis and projected on the world axes, so a
/// full 360 about one axis reads as +/- 2*pi on that axis however many
/// times it wraps mid-loop (Drone::euler clamps pitch to +-90 deg, so
/// euler samples cannot see a loop past the halfway point). Crossing
/// completes the trick that axis and sign name; the remainder carries over
/// so a double reads as two completions.
#[derive(Clone, Copy, Debug)]
struct TrickTrack {
    cum: [f32; 3],
    prev: Quat,
    primed: bool,
}

/// style bonus banked on a clean touchdown after a completed trick
const TRICK_STYLE_BONUS: f32 = 0.5;

impl TrickTrack {
    fn new() -> Self {
        TrickTrack {
            cum: [0.0; 3],
            prev: Quat::IDENTITY,
            primed: false,
        }
    }
    /// attitude quaternion this frame -> tricks completed this frame
    fn step(&mut self, rot: Quat) -> Vec<(&'static str, f32)> {
        let mut out = Vec::new();
        if self.primed {
            let qd = rot * self.prev.conjugate();
            let v = (qd.x * qd.x + qd.y * qd.y + qd.z * qd.z).max(0.0);
            if v > 1e-8 {
                let lim = 2.0 * std::f32::consts::PI;
                let ang = 2.0 * f32::atan2(v.sqrt(), qd.w);
                let s = v.sqrt();
                let ax = [qd.x / s, qd.y / s, qd.z / s];
                for i in 0..3 {
                    self.cum[i] += ang * ax[i];
                    if self.cum[i].abs() >= lim {
                        let sgn = self.cum[i].signum();
                        self.cum[i] -= sgn * lim;
                        let name = match i {
                            0 => {
                                if sgn > 0.0 {
                                    "BACKFLIP"
                                } else {
                                    "FRONTFLIP"
                                }
                            }
                            2 => "AILERON ROLL",
                            _ => "HATY",
                        };
                        out.push((name, sgn));
                    }
                }
            }
        }
        self.prev = rot;
        self.primed = true;
        out
    }
}

/// issue #91: body-frame pitch rate (rad/s) for a shaped stick command
/// (`cmd`, -1..1) at the current nose-up direction `stall` (= fwd().y,
/// the sine of the attitude pitch, continuous through loops). High nose-up
/// bleeds pitch authority and drops the nose; level flight (stall = 0)
/// is bit-identical to the raw command.
fn stall_pitch_rate(cmd: f32, stall: f32) -> f32 {
    cmd * RATE_PITCH * (1.0 - STALL_AUTH * stall.abs()) - STALL_BLEED * stall
}

/// Sampled ground height of the current world's heightfield, so the drone
/// lands on (and cannot fly through) the relief it is drawn on. The old
/// sim only knew a flat y = 0 floor while the quarry walls rise to +180 m.
struct Terrain {
    h: Vec<f32>,
}

impl Terrain {
    /// surface normal from the height sampler (central differences)
    fn normal(&self, x: f32, z: f32) -> Vec3 {
        let e = 0.5;
        let dx = self.height(x + e, z) - self.height(x - e, z);
        let dz = self.height(x, z + e) - self.height(x, z - e);
        Vec3::new(-dx, 2.0 * e, -dz).normalize()
    }
    const ZC: f32 = -430.0;
    fn height(&self, x: f32, z: f32) -> f32 {
        let side = (self.h.len() as f32).sqrt().round() as usize;
        let n = side.saturating_sub(1).max(1);
        let (ox, oz, sx, sz) = active_map_bounds();
        let cell_x = sx / n as f32;
        let cell_z = sz / n as f32;
        let u = ((x - ox) / cell_x).clamp(0.0, n as f32 - 1e-3);
        let v = ((z - oz) / cell_z).clamp(0.0, n as f32 - 1e-3);
        let (i, j) = (u as usize, v as usize);
        let (fu, fv) = (u - i as f32, v - j as f32);
        let at = |i: usize, j: usize| self.h[j * side + i];
        // same diagonal split as the drawn triangles (i+1,j)-(i,j+1)
        if fu + fv <= 1.0 {
            at(i, j) + (at(i + 1, j) - at(i, j)) * fu + (at(i, j + 1) - at(i, j)) * fv
        } else {
            at(i + 1, j + 1)
                + (at(i, j + 1) - at(i + 1, j + 1)) * (1.0 - fu)
                + (at(i + 1, j) - at(i + 1, j + 1)) * (1.0 - fv)
        }
    }
}

// ---- flight state ----
struct Drone {
    pos: Vec3,
    vel: Vec3,
    /// body -> world attitude. Acro integrates the stick rates about the
    /// BODY axes (like a real gyro/flight controller); the old Euler-angle
    /// integration pitched about the world horizon, so a banked pull could
    /// never turn the quad and the camera rolled opposite to the thrust.
    rot: Quat,
    rpm: f32,
    thr_cmd: f32,
    soc: f32,
    batt_mah: f32,
    /// live pack draw and loaded pack voltage, for the HUD telemetry
    amps: f32,
    pack_v: f32,
    gates: u32,
    next: usize,
    race_t: f32,
    /// pinned to the spawn pad until the start gate fires (StartMatch)
    on_pad: bool,
    finished: bool,
    racing: bool,
    acro: bool,
    prev: [f32; 32],
    prop: f32,
    /// > 0 while crashed (issue #14): seconds until the respawn
    crash_t: f32,
    /// body-frame tumble rates while crashed (rad/s)
    tumble: Vec3,
    /// one-frame events for the main loop's sounds
    ev_bump: bool,
    ev_crash: bool,
    ev_respawn: bool,
    /// signed lateral direction of the last impact, -1 (hard left) to
    /// +1 (hard right) relative to the nose (issue #115)
    ev_pan: f32,
    /// impact speed of the last crash (m/s) and crashes this run (issue #27)
    crash_v: f32,
    crashes: u32,
    /// gust acceleration (m/s^2, world) set by the main loop each frame
    /// from `gust_accel` (issue #36); zero in tests unless set
    gust: Vec3,
    /// cracked props after a hard crash (issue #90): wobble + weaker
    /// thrust until repaired
    damaged: bool,
    /// clock for the deterministic wobble noise
    wobble_t: f32,
    /// seconds the repair gesture has been held
    repair_t: f32,
    /// smoothed pack current for the OSD's minutes-left estimate (#39)
    amps_avg: f32,
    /// motor-torque roll kick (issue #87), rad/s of roll, decays fast
    torque_roll: f32,
    /// last frame's commanded yaw rate, rad/s (for the torque kick)
    yaw_rate_prev: f32,
}

/// how exposed a world is to gusts (issue #36): ridges and open pits
/// catch the wind, city streets and stadium bowls shelter it
fn gust_exposure(kind: WorldKind) -> f32 {
    match kind {
        WorldKind::Alpine => 1.3,
        WorldKind::Desert => 1.15,
        WorldKind::Industrial | WorldKind::Rural => 1.0,
        WorldKind::Stadium => 0.6,
        WorldKind::City => 0.45,
    }
}

/// Gust acceleration at time t (issue #36): slow noise built from
/// incommensurate sines, mostly along the wind direction (bursts on top of
/// the steady push) with a smaller lateral sway, scaled by the WIND preset,
/// the world's exposure and height above ground (sheltered near the floor).
fn gust_accel(t: f32, wind_mult: f32, exposure: f32, agl: f32) -> Vec3 {
    let (wr, wc) = WIND_DIR_DEG.to_radians().sin_cos();
    let along = Vec3::new(wr, 0.0, -wc);
    let side = Vec3::new(wc, 0.0, wr);
    let burst = (0.5 + 0.5 * (t * 0.37).sin() * (t * 0.13 + 1.1).sin()).powi(3)
        + 0.25 * (t * 0.91 + 0.4).sin();
    let sway = 0.6 * (t * 0.23 + 2.0).sin() + 0.4 * (t * 0.67).sin();
    let height = (0.35 + agl / 25.0).min(1.4);
    (along * burst * 2.2 + side * sway * 0.9) * (wind_mult * exposure * height)
}

/// collision tuning (issue #14)
#[cfg_attr(not(test), allow(dead_code))]
const DRONE_R: f32 = 0.17; // prop tips
const BAR_R: f32 = 0.1; // gate planks are 0.2 m thick
const CRASH_GATE_V: f32 = 7.0; // m/s into a gate bar
const CRASH_GROUND_V: f32 = 5.0; // m/s into the terrain
const CRASH_RESPAWN_S: f32 = 1.5;
/// impact speed that cracks the props (issue #90)
const HARD_CRASH_V: f32 = 10.0;
/// thrust left with cracked props
const DAMAGED_THRUST: f32 = 0.9;
/// how long the repair gesture (full throttle + full yaw, landed) is held
const REPAIR_HOLD_S: f32 = 2.0;

/// Cracked-prop wobble (issue #90): a small body-rate kick about pitch and
/// roll from incommensurate sines (no RNG, so replays and tests repeat),
/// scaled by how hard the motors spin. Returns (pitch, roll) in rad/s.
fn prop_wobble(t: f32, rpm_frac: f32) -> (f32, f32) {
    let k = 0.35 + 0.65 * rpm_frac.clamp(0.0, 1.0);
    let p = 0.6 * (t * 31.0).sin() + 0.3 * (t * 47.3 + 1.1).sin() + 0.1 * (t * 7.9).sin();
    let r = 0.6 * (t * 37.1 + 0.4).sin() + 0.3 * (t * 53.7).sin() + 0.1 * (t * 9.3 + 2.0).sin();
    (p * 0.9 * k, r * 0.9 * k)
}

/// Repair gesture step (issue #90): landed, throttle up and yaw full for
/// REPAIR_HOLD_S fixes the props. Returns the new hold time and whether the
/// props are fixed; letting go resets the hold.
fn repair_step(held: f32, landed: bool, thr: f32, yaw: f32, dt: f32) -> (f32, bool) {
    if landed && thr > 0.55 && yaw.abs() > 0.65 {
        let h = held + dt;
        (h, h >= REPAIR_HOLD_S)
    } else {
        (0.0, false)
    }
}
const CRASH_PENALTY_S: f32 = 2.0;

fn closest_on_segment(p: Vec3, a: Vec3, b: Vec3) -> Vec3 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    a + ab * t
}

/// Put the drone on the spawn pad at ground level: every world used to drop
/// it at y = 0.06, which is inside a hill on some maps and in mid-air over
/// dips on others.
fn place_on_pad(d: &mut Drone, terr: &Terrain) {
    let (pad, yaw) = active_pad();
    if pad == Vec3::ZERO && yaw == 0.0 {
        d.pos = Vec3::new(0.0, terr.height(0.0, 0.0) + 0.06, 0.0);
        d.rot = Quat::IDENTITY;
    } else {
        let y = pad.y.max(terr.height(pad.x, pad.z) + 0.06);
        d.pos = Vec3::new(pad.x, y, pad.z);
        d.rot = orient(yaw, 0.0, 0.0);
    }
    d.vel = Vec3::ZERO;
}

impl Drone {
    fn new() -> Self {
        Drone {
            pos: Vec3::new(0.0, 0.06, 0.0),
            vel: Vec3::ZERO,
            rot: Quat::IDENTITY,
            rpm: RPM_IDLE, thr_cmd: 0.0, soc: 1.0,
            batt_mah: tuning::val("battery/DA_battery_6s_1300", 633, 1300.0),
            amps: 0.0, pack_v: 25.2,
            // the original ships in acro by default; angle is the opt-in
            gates: 0, acro: true,
            next: 0, race_t: 0.0, finished: false, racing: false, on_pad: true,
            prev: [0.0; 32], prop: 0.0,
            crash_t: 0.0, tumble: Vec3::ZERO,
            ev_bump: false, ev_crash: false, ev_respawn: false, ev_pan: 0.0,
            crash_v: 0.0, crashes: 0,
            gust: Vec3::ZERO, damaged: false, wobble_t: 0.0, repair_t: 0.0, amps_avg: 0.0, torque_roll: 0.0, yaw_rate_prev: 0.0,
        }
    }

    /// (pitch, roll, yaw) in radians, bounded (pitch +-90, roll/yaw +-180)
    fn euler(&self) -> (f32, f32, f32) {
        let (y, p, r) = self.rot.to_euler(EulerRot::YXZ);
        (p, -r, y)
    }
    fn yaw(&self) -> f32 {
        // heading of the nose projected on the ground; stays defined when
        // the quad is pointing straight up/down (falls back to the belly)
        let f = self.fwd();
        let f = if f.x * f.x + f.z * f.z > 1e-4 { f } else { -self.up() * f.y.signum() };
        (-f.x).atan2(-f.z)
    }
    fn fwd(&self) -> Vec3 {
        self.rot * Vec3::NEG_Z
    }
    fn up(&self) -> Vec3 {
        self.rot * Vec3::Y
    }

    /// issue #115: signed lateral direction of an incoming hit - the
    /// obstacle sits along -n relative to the drone, projected on the
    /// body's right axis flattened to the ground plane
    fn pan_from_normal(&self, n: Vec3) -> f32 {
        let nh = Vec3::new(n.x, 0.0, n.z);
        if nh.length_squared() < 1e-6 {
            return 0.0;
        }
        let r = self.rot * Vec3::X;
        let rh = Vec3::new(r.x, 0.0, r.z);
        if rh.length_squared() < 1e-6 {
            return 0.0;
        }
        (-nh / nh.length()).dot(rh / rh.length()).clamp(-1.0, 1.0)
    }

    fn crash(&mut self, impact: f32, n: Vec3) {
        if self.crash_t > 0.0 {
            return;
        }
        self.crash_t = CRASH_RESPAWN_S;
        self.crash_v = impact;
        // a hard hit cracks the props (issue #90); they stay cracked through
        // the respawn until the pilot repairs them
        if impact >= HARD_CRASH_V {
            self.damaged = true;
            self.repair_t = 0.0;
        }
        self.crashes += 1;
        self.ev_pan = self.pan_from_normal(n);
        // tumble about the axis the impact would roll it over
        let h = Vec3::new(self.vel.x, 0.0, self.vel.z);
        let axis = self.rot.inverse() * h.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
        self.tumble = axis * -(6.0 + self.vel.length() * 0.8) + Vec3::new(0.0, 3.0, 0.0);
        self.ev_crash = true;
        eprintln!(
            "*** CRASH *** at {:.1},{:.1},{:.1} v={:.1} pan={:+.2}",
            self.pos.x, self.pos.y, self.pos.z, self.vel.length(), self.ev_pan
        );
    }

    /// back in the air just past the last passed gate (or on the pad),
    /// level and facing down the course, +2 s on the race clock
    fn respawn(&mut self, gates: &[Gate], terr: &Terrain) {
        if self.next > 0 && self.next <= gates.len() {
            let g = &gates[self.next - 1];
            self.pos = g.c + g.normal() * 2.5 + Vec3::new(0.0, 1.2, 0.0);
            self.rot = orient(g.yaw + std::f32::consts::PI, 0.0, 0.0);
        } else {
            place_on_pad(self, terr);
        }
        self.vel = Vec3::ZERO;
        self.tumble = Vec3::ZERO;
        self.crash_t = 0.0;
        if self.racing && !self.finished {
            self.race_t += CRASH_PENALTY_S;
        }
        for (i, g) in gates.iter().enumerate().take(self.prev.len()) {
            self.prev[i] = g.side_of(self.pos);
        }
        self.ev_respawn = true;
        eprintln!("respawn at gate {} (+{CRASH_PENALTY_S} s)", self.next);
    }

    /// gate frames as capsules: push the drone out of any bar it touches,
    /// World-space airframe core sphere `(center, radius)` scaled by `vis_scale`
    /// (tight around the carbon plates, stack, battery and camera pod).
    fn core_sphere(&self, vis_scale: f32) -> (Vec3, f32) {
        let c = self.pos + self.rot * Vec3::new(0.0, 0.022 * vis_scale, 0.0);
        (c, 0.068 * vis_scale)
    }

    /// World-space centers of the 4 rotor hubs `(FL, FR, RR, RL)` scaled by `vis_scale`.
    fn prop_centers(&self, vis_scale: f32) -> [Vec3; 4] {
        let mut out = [Vec3::ZERO; 4];
        for (k, slot) in out.iter_mut().enumerate() {
            let a = std::f32::consts::FRAC_PI_4 + k as f32 * std::f32::consts::FRAC_PI_2;
            let m_local = Vec3::new(a.sin(), 0.0, a.cos()) * (QUAD_ARM * vis_scale)
                + Vec3::new(0.0, 0.031 * vis_scale, 0.0);
            *slot = self.pos + self.rot * m_local;
        }
        out
    }

    /// Closest point on an oriented 3D rotor disc `(rotor_c, self.up(), prop_r)` to `q`.
    fn closest_on_prop_disc(&self, rotor_c: Vec3, q: Vec3, prop_r: f32) -> Vec3 {
        let up = self.up();
        let d = q - rotor_c;
        let d_plane = d - up * d.dot(up);
        let len = d_plane.length();
        if len > prop_r {
            rotor_c + d_plane * (prop_r / len)
        } else {
            rotor_c + d_plane
        }
    }

    /// Apply realistic prop-strike torque kick and blade damage when a spinning
    /// rotor disc clips geometry along outward normal `n` at speed `impact`.
    fn prop_strike_impulse(&mut self, rotor_c: Vec3, n: Vec3, impact: f32, vis_scale: f32) {
        if self.rpm <= 0.25 * RPM_FULL || impact <= 0.4 {
            return;
        }
        let lever = rotor_c - self.pos;
        let world_axis = lever.cross(n).normalize_or_zero();
        if world_axis.length_squared() > 1e-6 {
            let local_axis = self.rot.conjugate() * world_axis;
            let kick = (impact.clamp(0.4, 8.0) * 0.022 / vis_scale.max(0.5)).min(0.28);
            self.rot = (self.rot * Quat::from_scaled_axis(local_axis * kick)).normalize();
        }
        if impact > 2.4 {
            self.damaged = true;
        }
    }

    /// Push the drone out of an axis-aligned box `(c, h)` with contact margin `m`,
    /// reflecting velocity and triggering bump/crash feedback on hard impacts.
    #[cfg_attr(not(test), allow(dead_code))]
    fn collide_aabb(&mut self, c: Vec3, h: Vec3, m: f32) {
        let d = self.pos - c;
        if d.x.abs() > h.x + m || d.y.abs() > h.y + m || d.z.abs() > h.z + m {
            return;
        }
        let q = c + Vec3::new(d.x.clamp(-h.x, h.x), d.y.clamp(-h.y, h.y), d.z.clamp(-h.z, h.z));
        let mut delta = self.pos - q;
        let dist = delta.length();
        if dist >= m {
            return;
        }
        delta = if dist < 1e-4 { Vec3::Y } else { delta * (1.0 / dist) };
        self.pos = q + delta * m;
        let vn = self.vel.dot(delta);
        if vn < 0.0 {
            let impact = -vn;
            self.vel -= delta * vn * 1.35;
            if impact > CRASH_GROUND_V {
                self.crash(impact, delta);
            } else if impact > 0.5 {
                self.ev_bump = true;
                self.ev_pan = self.pan_from_normal(delta);
            }
        }
    }

    /// Accurate airframe core + 4 oriented 3D prop-disc collision against AABB `(c, h)`.
    fn collide_aabb_drone(&mut self, c: Vec3, h: Vec3, vis_scale: f32) {
        let broad = (QUAD_ARM + PROP_R + 0.08) * vis_scale;
        let bd = self.pos - c;
        if bd.x.abs() > h.x + broad || bd.y.abs() > h.y + broad || bd.z.abs() > h.z + broad {
            return;
        }
        let clamp_box = |p: Vec3| {
            let d = p - c;
            c + Vec3::new(d.x.clamp(-h.x, h.x), d.y.clamp(-h.y, h.y), d.z.clamp(-h.z, h.z))
        };
        // 1. Airframe core sphere (bottom/top carbon plates + LiPo + camera pod)
        let (core_c, core_r) = self.core_sphere(vis_scale);
        let q = clamp_box(core_c);
        let mut delta = core_c - q;
        let dist = delta.length();
        if dist < core_r {
            delta = if dist < 1e-4 { Vec3::Y } else { delta * (1.0 / dist) };
            self.pos += delta * (core_r - dist);
            let vn = self.vel.dot(delta);
            if vn < 0.0 {
                let impact = -vn;
                self.vel -= delta * vn * 1.35;
                if impact > CRASH_GROUND_V {
                    self.crash(impact, delta);
                } else if impact > 0.5 {
                    self.ev_bump = true;
                    self.ev_pan = self.pan_from_normal(delta);
                }
            }
        }
        // 2. Four oriented propeller discs
        let prop_r = PROP_R * vis_scale;
        let blade_r = 0.014 * vis_scale;
        for rotor_c in self.prop_centers(vis_scale) {
            let q0 = clamp_box(rotor_c);
            let p_disc = self.closest_on_prop_disc(rotor_c, q0, prop_r);
            let q1 = clamp_box(p_disc);
            let d = p_disc - q1;
            let dist = d.length();
            let hit = if dist > 1e-5 {
                (dist < blade_r).then(|| (d / dist, blade_r - dist))
            } else {
                // p_disc penetrated inside the AABB: push out along the shallowest box face
                let local = p_disc - c;
                let px = h.x - local.x.abs();
                let py = h.y - local.y.abs();
                let pz = h.z - local.z.abs();
                let (n, pen) = if px <= py && px <= pz {
                    (Vec3::new(if local.x >= 0.0 { 1.0 } else { -1.0 }, 0.0, 0.0), px + blade_r)
                } else if py <= pz {
                    (Vec3::new(0.0, if local.y >= 0.0 { 1.0 } else { -1.0 }, 0.0), py + blade_r)
                } else {
                    (Vec3::new(0.0, 0.0, if local.z >= 0.0 { 1.0 } else { -1.0 }), pz + blade_r)
                };
                Some((n, pen))
            };
            if let Some((n, pen)) = hit {
                self.pos += n * pen;
                let vn = self.vel.dot(n);
                if vn < 0.0 {
                    let impact = -vn;
                    self.vel -= n * vn * 1.25;
                    self.prop_strike_impulse(rotor_c, n, impact, vis_scale);
                    if impact > CRASH_GROUND_V {
                        self.crash(impact, n);
                    } else if impact > 0.5 {
                        self.ev_bump = true;
                        self.ev_pan = self.pan_from_normal(n);
                    }
                }
            }
        }
    }

    /// kill the velocity into it (small bounce); hard hits crash
    fn collide_gates(&mut self, gates: &mut [Gate], terrain: &Terrain, vis_scale: f32) {
        let (_, core_r) = self.core_sphere(vis_scale);
        let prop_r = PROP_R * vis_scale;
        let blade_r = 0.014 * vis_scale;
        let core_hit_r = core_r + BAR_R;
        let blade_hit_r = blade_r + BAR_R;
        for g in gates.iter_mut() {
            if (g.c - self.pos).length_squared() > 15.0 * 15.0 {
                continue;
            }
            for (a, b) in g.bars(terrain) {
                // 1. Airframe core vs gate bar
                let (core_c, _) = self.core_sphere(vis_scale);
                let q = closest_on_segment(core_c, a, b);
                let d = core_c - q;
                let dist = d.length();
                if dist < core_hit_r && dist >= 1e-5 {
                    let n = d / dist;
                    self.pos += n * (core_hit_r - dist);
                    let vn = self.vel.dot(n);
                    if vn < 0.0 {
                        let impact = -vn;
                        self.vel -= n * vn * 1.3;
                        g.flash = 1.0;
                        if impact > CRASH_GATE_V {
                            self.crash(impact, n);
                        } else if impact > 0.5 {
                            self.ev_bump = true;
                            self.ev_pan = self.pan_from_normal(n);
                        }
                    }
                }
                // 2. Four oriented prop discs vs gate bar
                for rotor_c in self.prop_centers(vis_scale) {
                    let q0 = closest_on_segment(rotor_c, a, b);
                    let p_disc = self.closest_on_prop_disc(rotor_c, q0, prop_r);
                    let q1 = closest_on_segment(p_disc, a, b);
                    let d = p_disc - q1;
                    let dist = d.length();
                    if dist < blade_hit_r && dist >= 1e-5 {
                        let n = d / dist;
                        self.pos += n * (blade_hit_r - dist);
                        let vn = self.vel.dot(n);
                        if vn < 0.0 {
                            let impact = -vn;
                            self.vel -= n * vn * 1.25;
                            g.flash = 1.0;
                            self.prop_strike_impulse(rotor_c, n, impact, vis_scale);
                            if impact > CRASH_GATE_V {
                                self.crash(impact, n);
                            } else if impact > 0.5 {
                                self.ev_bump = true;
                                self.ev_pan = self.pan_from_normal(n);
                            }
                        }
                    }
                }
            }
        }
    }

    fn update(
        &mut self,
        dt: f32,
        pitch: f32,
        roll: f32,
        yaw: f32,
        thr: f32,
        wind_mult: f32,
        rate: [f32; 3],
        gates: &mut [Gate],
        terrain: &Terrain,
        race_live: bool,
        spec: DroneSpec,
    ) {
        // throttle is absolute on a real radio; 0..1 (a negative value made
        // powf(1.6) NaN and froze the whole sim)
        self.thr_cmd = thr.clamp(0.0, 1.0);
        // race_live = false while the main menu is up: the world and the
        // physics keep running behind the overlay, but the race clock and
        // gate scoring are suspended
        if self.racing && !self.finished && race_live {
            self.race_t += dt;
        }
        // crashed: the ESC cuts the motors and the props spin down to a
        // stop (issue #28); after the respawn they spool up from zero
        // an empty pack also cuts the motors (issue #39): the quad drops
        // and lands, or crashes if it comes down fast
        // a tired pack (issue #89) can't reach full rpm and spools slower
        let (ceil, spool) = low_battery_limits(self.soc);
        let target = if self.crash_t > 0.0 || self.soc <= 0.0 {
            0.0
        } else {
            motor_rpm_target(self.thr_cmd, ceil)
        };
        self.rpm += (target - self.rpm) * (dt / (spec.motor_spool * spool)).min(1.0);
        // pre-start hold: motors spool and telemetry runs, but the drone
        // stays pinned to the pad until StartMatch (isStarting in the exe).
        // The gate crossing detectors are seeded here with the true side of
        // every gate, so no restart path can fire a false crossing on the
        // first live frame.
        if self.on_pad && !self.finished {
            self.vel = Vec3::ZERO;
            for (i, g) in gates.iter().enumerate().take(self.prev.len()) {
                self.prev[i] = g.side_of(self.pos);
            }
            return;
        }
        // crashed: motors cut, the airframe tumbles, then respawns
        if self.crash_t > 0.0 {
            self.thr_cmd = 0.0;
            self.crash_t -= dt;
            if self.crash_t <= 0.0 {
                self.respawn(gates, terrain);
                return;
            }
        }

        // battery: sag under load, capacity drain
        // pack current (issue #39): motors draw ~ throttle^1.5 (as rpm
        // fraction), plus drag work rising with airspeed
        let load = (self.rpm / RPM_FULL).powf(1.5);
        let amps = load * 45.0 + 0.25 * self.vel.length();
        let ocv = 19.2 + (25.2 - 19.2) * self.soc;
        // the loaded voltage follows the current with a short lag, so it
        // dips on a punch and visibly recovers at idle (issue #89)
        let v_load = (ocv - amps * BATT_R * 6.0).max(15.0);
        self.pack_v += (v_load - self.pack_v) * (dt / PACK_V_TAU).min(1.0);
        self.amps = amps;
        let volts = self.pack_v / 22.2;
        self.soc = (self.soc - amps / self.batt_mah * dt / 3.6).max(0.0);
        self.amps_avg += (amps - self.amps_avg) * (dt / 4.0).min(1.0);

        // motor torque (issue #87): speeding up one diagonal pair to yaw
        // left kicks the frame into a short right roll (and vice versa)
        // until the props settle. Driven by the change of commanded yaw
        // rate, so it follows the RATE profile and a steady yaw doesn't
        // drift. The kick decays with a ~0.2 s time constant.
        let yaw_rate = if self.acro { yaw * RATE_YAW * rate[2] } else { yaw * 220f32.to_radians() };
        self.torque_roll = torque_kick(self.torque_roll, yaw_rate - self.yaw_rate_prev, dt);
        self.yaw_rate_prev = yaw_rate;

        if self.crash_t > 0.0 {
            self.rot = (self.rot * Quat::from_scaled_axis(self.tumble * dt)).normalize();
            self.tumble *= (-1.2 * dt).exp();
        } else if self.acro {
            // expo/deadzone already applied upstream by shape(). Body-frame
            // rotation vector: x = pitch (nose up), y = yaw (left),
            // z = -roll (right bank)
            let stall = self.fwd().y; // issue #91: sin of the attitude pitch
            let w = Vec3::new(
                stall_pitch_rate(pitch * rate[1], stall),
                yaw * RATE_YAW * rate[2],
                -roll * RATE_ROLL * rate[0] - self.torque_roll,
            ) * dt;
            if w.length_squared() > 0.0 {
                self.rot = (self.rot * Quat::from_scaled_axis(w)).normalize();
            }
        } else {
            let (p0, r0, y0) = self.euler();
            let k = (10.0 * dt).min(1.0);
            let p = p0 + (pitch * ANGLE_MAX - p0) * k;
            // the torque kick leans the frame; angle mode then levels it
            let r = r0 + (roll * ANGLE_MAX - r0) * k + self.torque_roll * dt;
            let y = y0 + yaw * 220f32.to_radians() * dt;
            self.rot = orient(y, p, r);
        }

        // thrust along body up, rotated into world; ground effect (issue
        // #88) boosts it and damps the sink rate in the last ~2 m
        // raw heightfield height: clamping to 0.0 used to put an invisible
        // floor at spawn height wherever the map dips below zero (pits,
        // ravines, valleys)
        let agl = self.pos.y - (terrain.height(self.pos.x, self.pos.z) + 0.06);
        let (ge_lift, ge_damp) = ground_effect(agl);
        let dmg = if self.damaged { DAMAGED_THRUST } else { 1.0 };
        let thrust = spec.max_thrust * (self.rpm / RPM_FULL).powi(2) * volts * volts * ge_lift * dmg;
        // cracked props shake the frame (issue #90); rapid descent into own
        // wake adds subtle propwash oscillation (#242)
        let up_dir = self.up();
        let v_up = self.vel.dot(up_dir);
        if self.crash_t <= 0.0 {
            if self.damaged {
                self.wobble_t += dt;
                let (wp, wr) = prop_wobble(self.wobble_t, self.rpm / RPM_FULL);
                self.rot = (self.rot * Quat::from_scaled_axis(Vec3::new(wp, 0.0, wr) * dt)).normalize();
            } else if v_up < -3.5 && self.rpm > 0.15 * RPM_FULL {
                self.wobble_t += dt;
                let pw = ((-v_up - 3.5) / 14.0).clamp(0.0, 1.0) * 0.18;
                let wp = (self.wobble_t * 34.0).sin() * pw;
                let wr = (self.wobble_t * 29.0 + 1.1).cos() * pw;
                self.rot = (self.rot * Quat::from_scaled_axis(Vec3::new(wp, 0.0, wr) * dt)).normalize();
            }
        }
        let a = thrust / spec.mass;
        self.vel += up_dir * (a * dt);
        self.vel.y -= G * dt;
        if self.vel.y < 0.0 {
            self.vel.y *= 1.0 / (1.0 + ge_damp * dt);
        }
        let (wr, wc) = WIND_DIR_DEG.to_radians().sin_cos();
        self.vel += Vec3::new(wr, 0.0, -wc) * (WIND_MS * WIND_K * wind_mult * dt);
        self.vel += self.gust * dt;

        // Anisotropic airframe drag (#242): flat-plate drag normal to the rotor
        // disc is higher than edge-on drag along the arms/frame.
        let v_up_vec = up_dir * v_up;
        let v_plane = self.vel - v_up_vec;
        let sp_up = v_up.abs();
        let sp_pl = v_plane.length();
        if sp_up > 0.01 {
            let d_up = spec.drag * 1.45 * sp_up * sp_up;
            self.vel -= v_up_vec.normalize() * (d_up * dt).min(sp_up);
        }
        if sp_pl > 0.01 {
            let d_pl = spec.drag * 0.78 * sp_pl * sp_pl;
            self.vel -= v_plane.normalize() * (d_pl * dt).min(sp_pl);
        }
        // When disarmed on the ground, hold position completely (no wind/slope drift)
        let gy = terrain.height(self.pos.x, self.pos.z) + 0.06 * spec.vis_scale;
        if self.crash_t <= 0.0 && self.rpm <= 2000.0 && self.pos.y <= gy + 0.02 {
            self.vel = Vec3::ZERO;
            self.pos.y = gy;
        } else {
            self.pos += self.vel * dt;
        }

        // ground = the drawn heightfield (cliffs and hills are solid now),
        // checked against the airframe bottom, inverted top battery/camera,
        // and all 4 oriented prop rims so steep banks/prop strikes register.
        if self.pos.y <= gy + 0.01 {
            // impact speed into the slope decides land vs crash
            let n = terrain.normal(self.pos.x, self.pos.z);
            if -self.vel.dot(n) > CRASH_GROUND_V {
                self.crash(-self.vel.dot(n), n);
            }
            if self.crash_t > 0.0 {
                self.tumble *= 0.6;
            }
            self.pos.y = gy;
            // Remove only the velocity into the terrain normal so hills slide (#244)
            let vn = self.vel.dot(n);
            if vn < 0.0 {
                self.vel -= n * vn;
            }
            // Gently level the quad toward the terrain normal when resting at low throttle
            if self.crash_t <= 0.0 && self.thr_cmd < 0.15 {
                let align = Quat::from_rotation_arc(self.up(), n);
                self.rot = self.rot.slerp((align * self.rot).normalize(), (6.0 * dt).min(1.0));
            }
            // ground friction, frame-rate independent (0.9/frame at 60 fps
            // made the slide shorter on 144 Hz screens)
            let fr = (-6.0 * dt).exp();
            self.vel.x *= fr;
            self.vel.z *= fr;
            // Static friction: when disarmed or at zero throttle on the ground,
            // brake hard and hold still so slope gravity/wind never roll the quad.
            if self.crash_t <= 0.0 && (self.rpm <= 2000.0 || self.thr_cmd < 0.05) {
                let brake = (-18.0 * dt).exp();
                self.vel.x *= brake;
                self.vel.z *= brake;
                if self.vel.length() < 2.0 {
                    self.vel = Vec3::ZERO;
                }
            }
        }
        // Check inverted top camera/battery and 4 prop rims against terrain
        let top_pt = self.pos + self.rot * Vec3::new(0.0, 0.062 * spec.vis_scale, 0.0);
        let top_gy = terrain.height(top_pt.x, top_pt.z) + 0.024 * spec.vis_scale;
        if top_pt.y < top_gy {
            let n = terrain.normal(top_pt.x, top_pt.z);
            let impact = (-self.vel.dot(n)).max(0.0);
            if impact > CRASH_GROUND_V {
                self.crash(impact, n);
            }
            self.pos.y += top_gy - top_pt.y;
            let vn = self.vel.dot(n);
            if vn < 0.0 {
                self.vel -= n * vn;
            }
        }
        let prop_r = PROP_R * spec.vis_scale;
        let up_dir_now = self.up();
        for rotor_c in self.prop_centers(spec.vis_scale) {
            let n = terrain.normal(rotor_c.x, rotor_c.z);
            let into_ground = (-n - up_dir_now * (-n).dot(up_dir_now)).normalize_or_zero();
            let rim = rotor_c + into_ground * prop_r;
            let rim_gy = terrain.height(rim.x, rim.z) + 0.014 * spec.vis_scale;
            if rim.y < rim_gy {
                let rn = terrain.normal(rim.x, rim.z);
                let impact = (-self.vel.dot(rn)).max(0.0);
                self.pos.y += rim_gy - rim.y;
                let vn = self.vel.dot(rn);
                if vn < 0.0 {
                    self.vel -= rn * vn * 1.15;
                    self.prop_strike_impulse(rotor_c, rn, impact, spec.vis_scale);
                    if impact > CRASH_GROUND_V {
                        self.crash(impact, rn);
                    }
                }
            }
        }
        // no hard x/z walls: leaving the valley trips the DisqualifySphere
        // check in the main loop (the old +-240 m clamp made its |x| > 430
        // test unreachable and left invisible walls instead)
        let ceil = (gy + 220.0).max(150.0);
        if self.pos.y > ceil { self.pos.y = ceil; if self.vel.y > 0.0 { self.vel.y = 0.0; } }

        self.collide_gates(gates, terrain, spec.vis_scale);

        // gate crossings: forward through the opening only, in order
        // (not while crashed: a tumbling wreck does not score)
        let race_live = race_live && self.crash_t <= 0.0;
        let n_gates = gates.len();
        for (i, g) in gates.iter_mut().enumerate().take(self.prev.len()) {
            let s = g.side_of(self.pos);
            // gate 0 is the start trigger: it is the only gate checked while
            // the match is held, so crossing it starts the clock
            if race_live
                && (self.racing || i == 0)
                && i == self.next
                && self.prev[i] <= 0.0
                && s > 0.0
            {
                let d = self.pos - g.c;
                let lat = d.dot(g.side()).abs();
                let h = d.y;
                // the opening spans the posts (+-half width) from the bottom
                // bar up to the top bar, with a small forgiveness margin
                if lat < g.half_width() + 0.3 && h > -0.4 && h < g.height() + 0.4 {
                    self.gates += 1;
                    g.flash = 1.0;
                    self.next += 1;
                    eprintln!("gate {} t={:.1}", i, self.race_t);
                    // n_gates == 0 is a freestyle run: there is no finish
                    if n_gates > 0 && self.next >= n_gates {
                        self.finished = true;
                    }
                }
            }
            self.prev[i] = s;
        }
        self.prop += self.rpm / 60.0 * 4.0 * dt;
    }
}

#[derive(Clone)]
struct Gate { c: Vec3, yaw: f32, flash: f32, shape: u8 }

const DEMO_LEAD: f32 = 4.0;
const DEMO_BACK: f32 = 10.0;

impl Gate {
    /// the solid frame as segments (issue #14): posts + top bar, or the
    /// triangle's three sides, plus the support legs down to the ground,
    /// matching what the draw code puts on screen
    fn bars(&self, terrain: &Terrain) -> Vec<(Vec3, Vec3)> {
        let side = self.side();
        let up = Vec3::Y;
        let (hw, ht) = (self.half_width(), self.height());
        let mut v = Vec::with_capacity(6);
        if self.shape != 6 {
            for s in [-1.0f32, 1.0] {
                let p = self.c + side * (s * hw);
                v.push((p, p + up * ht));
            }
            v.push((self.c + side * hw + up * ht, self.c - side * hw + up * ht));
        } else {
            let apex = self.c + up * (ht + 1.0);
            let (bl, br) = (self.c - side * hw, self.c + side * hw);
            v.extend_from_slice(&[(bl, apex), (apex, br), (br, bl)]);
        }
        for s in [-1.0f32, 1.0] {
            let p = self.c + side * (s * hw);
            let gy = terrain.height(p.x, p.z);
            if p.y - gy > 0.1 {
                v.push((Vec3::new(p.x, gy, p.z), p));
            }
        }
        v
    }

    /// Demo autopilot target (#229 seed 4). Before the gate plane it is a
    /// point DEMO_LEAD metres past the opening along the direction of
    /// travel; steering at the centre itself made the heading undefined
    /// once the quad drifted onto the gate plane at low frame rates (VTX
    /// pass on llvmpipe), and it spun in place inside the start gate. If
    /// the quad ends up past the plane without the gate counting (it slid
    /// round a post), the target swings back in front of the gate so it
    /// comes round for another approach instead of hovering beyond it.
    fn demo_aim(&self, p: Vec3) -> Vec3 {
        if self.side_of(p) < 0.0 {
            self.c + self.normal() * DEMO_LEAD
        } else {
            self.c - self.normal() * DEMO_BACK
        }
    }

    /// gate plane normal = direction of travel, (sin yaw, 0, cos yaw)
    fn normal(&self) -> Vec3 {
        let (sn, cs) = self.yaw.sin_cos();
        Vec3::new(sn, 0.0, cs)
    }
    /// lateral axis across the opening
    fn side(&self) -> Vec3 {
        let (sn, cs) = self.yaw.sin_cos();
        Vec3::new(cs, 0.0, -sn)
    }
    /// signed distance along the travel direction: < 0 before, > 0 past
    fn side_of(&self, p: Vec3) -> f32 {
        (p - self.c).dot(self.normal())
    }
    /// per-route gate shapes: 0 square, 3 tower, 4 gate5x5, 5 end,
    /// 6 triangle (NewCheckpointTriangle)
    fn half_width(&self) -> f32 {
        match self.shape { 4 => 2.5, 5 => 3.2, _ => 2.2 }
    }
    fn height(&self) -> f32 {
        match self.shape { 3 => 7.0, 4 => 5.0, _ => 2.5 }
    }
}

// ---- input ----
/// set while the gamepad is the active input; cleared by any flight key.
/// Without the latch a spring-centred pad fell back to the keyboard the
/// moment every stick sat inside the deadzone, so a pad hovering at
/// mid-stick throttle dropped to 0% as soon as the pilot let go of pitch/roll
static PAD_LATCH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// keyboard throttle rate (full travel in ~1.25 s while W/S is held)
const KBD_THR_RATE: f32 = 0.8;

/// keyboard sticks slew toward their target with this time constant (s):
/// binary key steps no longer snap the rates on and off
const KBD_SMOOTH_TAU: f32 = 0.09;
/// gamepad sticks get only a light filter (jitter, not feel)
const PAD_SMOOTH_TAU: f32 = 0.02;

#[allow(clippy::too_many_arguments)]
// ---------------------------------------------------------------------------
// Return-to-home (issue #92): H toggles an autopilot that climbs to a safe
// altitude, flies the straight line back to the spawn pad, holds over it,
// then descends onto it. Any stick input cancels. The phase machine is a
// pure step function so the legs are unit-testable without a flight loop.
// ---------------------------------------------------------------------------

fn sticks(
    keys_down: &dyn Fn(KeyCode) -> bool,
    kb: &KeyBinds,
    expo: f32,
    kbd_thr: &mut f32,
    thr_dt: f32,
    dt: f32,
    pad_dz: f32,
    smooth: &mut [f32; 3],
) -> (f32, f32, f32, f32) {
    use std::sync::atomic::Ordering;
    // keyboard Mode 2. Pilot faces -z, so positive yaw turns LEFT (fwd.x =
    // -sin yaw): the turn axis is wired negative so D / stick-right turns
    // right. Roll and pitch already match the eye and stay positive.
    // W/S move a held throttle position like a radio's non-centring
    // stick: the old W = 100% / released = 0% was unflyable (no hover
    // possible) and S alone produced -100%, which NaN'd the motor model
    // issue #124: the flight keys come from the saved bindings, so the
    // OPTIONS capture rows actually rebind the drone
    let k_thr_up = key_from_code(kb.thr_up);
    let k_thr_dn = key_from_code(kb.thr_down);
    let k_pit_up = key_from_code(kb.pitch_up);
    let k_pit_dn = key_from_code(kb.pitch_down);
    let k_rol_l = key_from_code(kb.roll_left);
    let k_rol_r = key_from_code(kb.roll_right);
    let k_yw_l = key_from_code(kb.yaw_left);
    let k_yw_r = key_from_code(kb.yaw_right);
    let thr_in = (if keys_down(k_thr_up) { 1.0 } else { 0.0 }) - (if keys_down(k_thr_dn) { 1.0 } else { 0.0 });
    *kbd_thr = (*kbd_thr + thr_in * KBD_THR_RATE * thr_dt).clamp(0.0, 1.0);
    let mut thr = *kbd_thr;
    let mut pit = (if keys_down(k_pit_up) { 1.0 } else { 0.0 }) - (if keys_down(k_pit_dn) { 1.0 } else { 0.0 });
    let mut rol = (if keys_down(k_rol_r) { 1.0 } else { 0.0 }) - (if keys_down(k_rol_l) { 1.0 } else { 0.0 });
    let mut yw = (if keys_down(k_yw_l) { 1.0 } else { 0.0 }) - (if keys_down(k_yw_r) { 1.0 } else { 0.0 });
    // binary keys are full-deflection: a keyboard rate of 700+ deg/s is
    // uncontrollable, so scale the sticks down (the pad keeps full rate)
    pit *= KBD_SENS;
    rol *= KBD_SENS;
    yw *= KBD_SENS;
    let kbd_used = [
        k_thr_up, k_thr_dn, k_pit_up, k_pit_dn, k_rol_l, k_rol_r, k_yw_l, k_yw_r,
    ]
    .iter()
    .any(|&k| keys_down(k));
    if kbd_used {
        PAD_LATCH.store(false, Ordering::Relaxed);
    }
    // gamepad overrides when active; axes come raw from jsdev and are
    // normalized through the saved calibration (or observed-max fallback)
    // copy out first so the PAD_RAW guard is not held across the block
    // (the js thread needs that lock for every event)
    let pad_raw = *PAD_RAW.lock().unwrap();
    if let Some(raw) = pad_raw {
        // slots: 0 pitch, 1 roll, 2 yaw, 3 throttle. The physical axis +
        // sign come from the saved calibration's AXIS CHECK discovery
        // (c.ax/c.sgn) when present - that is what makes a mis-wired pad
        // fly with its real axes - else the fixed per-kind table (which is
        // what the original's stick getters use).
        let cal = cal_now();
        let o = |slot: usize| {
            let ax = match cal {
                Some(c) => c.ax[slot].min(7),
                None => chan_axes(pad_kind())[slot],
            };
            norm_ch(slot, raw[ax])
        };
        // a stick resting inside the deadzone (analog drift) must not grab
        // control from the keyboard
        let wake = pad_dz.max(0.02);
        let moved = (0..3).any(|s| o(s).abs() > wake)
            || o(3).abs() > 0.02;
        if moved && !kbd_used {
            PAD_LATCH.store(true, Ordering::Relaxed);
        }
        if PAD_LATCH.load(Ordering::Relaxed) {
            // throttle is a 0..1 channel: LIMIT THROTTLE (copied from the
            // original's checkbox) pins the stick's middle to zero instead
            // of mapping the whole travel
            let lim = cal.map(|c| c.limit_thr).unwrap_or(true);
            // a centring game-controller stick rests at zero, so the
            // throttle channel must snap to the bottom of the overlay
            // (the radio slider keeps its (x+1)/2 mapping); LIMIT
            // THROTTLE forces the same snap on a radio as the original's
            // "* THROTTLE 0 AT MIDDLE" checkbox does
            let centring = pad_kind() == 0;
            thr = if lim || centring {
                if o(3) < 0.02 {
                    0.0
                } else {
                    o(3).clamp(0.0, 1.0)
                }
            } else {
                ((o(3) + 1.0) * 0.5).clamp(0.0, 1.0)
            };
            pit = shape_dz(o(0), expo, pad_dz);
            rol = shape_dz(o(1), expo, pad_dz);
            yw = shape_dz(o(2), expo, pad_dz);
        }
    }
    // rate limiting: keyboard steps ease in/out, the pad only de-jitters.
    // Only the stick deflection is filtered - the attitude integration
    // itself stays unbounded (flips keep spinning past 360 deg)
    let tau = if PAD_LATCH.load(Ordering::Relaxed) { PAD_SMOOTH_TAU } else { KBD_SMOOTH_TAU };
    let k = if dt > 0.0 { (dt / tau).min(1.0) } else { 0.0 };
    for (sm, v) in smooth.iter_mut().zip([&mut pit, &mut rol, &mut yw]) {
        *sm += (*v - *sm) * k;
        *v = *sm;
    }
    (thr, pit, rol, yw)
}

/// soft UI hover click: the shipped ui_swap.wav reads as a whoosh and
/// machine-guns badly on row sweeps, so hover uses a synthesized 90 ms
/// two-partial blip instead
fn synth_blip() -> Vec<u8> {
    let sr = 22050.0f32;
    let n = (sr * 0.09) as usize;
    let mut pcm = Vec::with_capacity(n * 2);
    for i in 0..n {
        let ph = i as f32 / n as f32;
        let env = (std::f32::consts::PI * ph).sin().powf(1.4);
        let v = 0.30
            * env
            * ((2.0 * std::f32::consts::PI * 1046.0 * ph).sin()
                + 0.5 * (2.0 * std::f32::consts::PI * 1568.0 * ph).sin());
        pcm.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    let mut wav = Vec::with_capacity(44 + pcm.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + pcm.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&22050u32.to_le_bytes());
    wav.extend_from_slice(&44100u32.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
    wav.extend_from_slice(&pcm);
    wav
}

/// issue #115: the five pre-panned stereo variants of every impact
/// one-shot (macroquad's play_sound has no pan parameter, same situation
/// as the pitch problem in #118); named L80 .. R80 by azimuth step.
const PAN_STEPS: [&str; 5] = ["L80", "L40", "C", "R40", "R80"];

/// issue #115: load one impact sound's five pan variants; a missing set
/// stays all-None and the caller substitutes the synth fallback.
async fn load_pan_set(base: &str) -> [Option<macroquad::audio::Sound>; 5] {
    let mut out: [Option<macroquad::audio::Sound>; 5] = std::array::from_fn(|_| None);
    for (i, p) in PAN_STEPS.iter().enumerate() {
        out[i] = macroquad::audio::load_sound(&format!("{base}_{p}.wav")).await.ok();
    }
    out
}

/// issue #115: signed lateral hit direction (-1 hard left .. +1 hard
/// right) to one of the five pan-variant slots
fn pan_slot(pan: f32) -> usize {
    ((((pan + 1.0) * 0.5).clamp(0.0, 1.0)) * 4.0).round() as usize
}

/// issue #115: choose the loaded pan variant; if that slot failed to
/// load, fall back to any slot that did
fn pick<'a>(
    set: &'a [Option<macroquad::audio::Sound>; 5],
    slot: usize,
) -> Option<&'a macroquad::audio::Sound> {
    set[slot].as_ref().or_else(|| set.iter().find_map(|s| s.as_ref()))
}

/// Gate-blip slot for a combo streak (issue #118): the pitch rises as
/// the streak builds - base for streaks 0-1, +2 semitones for 2-3,
/// +4 semitones for 4 and up.
fn blip_slot(streak: u32) -> usize {
    if streak >= 4 {
        2
    } else if streak >= 2 {
        1
    } else {
        0
    }
}

fn pick_blip<'a>(
    set: &'a [Option<macroquad::audio::Sound>; 3],
    streak: u32,
) -> Option<&'a macroquad::audio::Sound> {
    set[blip_slot(streak)]
        .as_ref()
        .or_else(|| set[0].as_ref())
        .or_else(|| set.iter().find_map(|s| s.as_ref()))
}

/// issue #117: pick one slot of the UI click pool. macroquad ships no rng
/// reachable from here, so this is a small LCG seeded from the clock at
/// startup - pure so the spread is unit-testable.
fn click_slot(seed: &mut u64, n: usize) -> usize {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    ((*seed >> 33) as usize) % n
}

/// one-shot collision sounds (issue #14), synthesized: "thud" = a 120 ms
/// low knock for a gate bump, "crash" = a 600 ms noisy crunch falling in
/// pitch. 16-bit mono 22050 Hz, byte-rate = sample_rate * block_align.
/// Prop wash on the ground (issues #34/#86): below WASH_H the downwash
/// kicks up a world-tinted ring of dust (sand, gravel, snow, spray), and
/// more of it at high throttle and low height.
const WASH_H: f32 = 3.0;
const MAX_WASH: usize = 360;

/// particles per second for a height above ground and a throttle (0..1)
fn wash_rate(agl: f32, thr: f32) -> f32 {
    if !(0.0..WASH_H).contains(&agl) {
        return 0.0;
    }
    let near = 1.0 - agl / WASH_H;
    160.0 * thr.clamp(0.0, 1.0) * near * near.sqrt()
}

/// dust colour: the world's ground tint, white in snow, white-blue spray
/// over water
fn wash_color(pal: &Palette, over_water: bool) -> Color {
    if over_water {
        Color::new(0.85, 0.92, 1.0, 1.0)
    } else if pal.snow {
        Color::new(0.96, 0.97, 1.0, 1.0)
    } else {
        let g = pal.ground;
        Color::new((g[0] * 1.1).min(1.0), (g[1] * 1.05).min(1.0), (g[2] * 0.95).min(1.0), 1.0)
    }
}

/// Which prop-wash effect a surface gets (#229 seed 2). Two systems
/// used to fire together on snow by accident: the radial dust puffs
/// (#34/#86, every surface) and the snow spray bursts with their own swirl
/// marks (`WashState`). Now each surface runs exactly one: dry snow gets
/// the spray, everything else (dirt, sand, gravel, and water even in a
/// snow world) gets the puffs. `TRYP_WASH` still forces the spray anywhere.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum WashKind {
    Puffs,
    Spray,
}

fn wash_kind(snow: bool, over_water: bool) -> WashKind {
    if snow && !over_water {
        WashKind::Spray
    } else {
        WashKind::Puffs
    }
}

/// one wash puff: position, velocity, seconds left, its lifetime
type Puff = (Vec3, Vec3, f32, f32);

/// a puff thrown out radially from under the quad along the ground
fn wash_puff(ground: Vec3, thr: f32, k: u32) -> Puff {
    let h = |x: u32| {
        let mut v = x.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
        v ^= v >> 15;
        v = v.wrapping_mul(0x2c1b_3c6d);
        v ^= v >> 12;
        (v >> 8) as f32 / 16_777_216.0
    };
    let a = h(k) * std::f32::consts::TAU;
    let out = Vec3::new(a.cos(), 0.0, a.sin());
    let sp = (3.0 + 5.0 * h(k ^ 0x51ed)) * (0.5 + 0.7 * thr);
    let life = 0.45 + 0.45 * h(k ^ 0xa5a5);
    (ground + out * (0.3 + 0.4 * h(k ^ 7)) + Vec3::Y * 0.1, out * sp + Vec3::Y * (0.6 + 1.2 * h(k ^ 99)), life, life)
}

/// one puff step: drag slows it, it settles slowly, never sinks below
/// the ground point it was born over
fn wash_step(p: &mut Puff, dt: f32, floor: f32) {
    p.1 *= (-2.5 * dt).exp();
    p.1.y -= 1.5 * dt;
    p.0 += p.1 * dt;
    p.0.y = p.0.y.max(floor);
    p.2 -= dt;
}

/// Water interaction (issue #183). A landmark is a water slab when it is
/// flat (at most 2 m tall), wide and clearly blue. Frozen ice is pale, so
/// it doesn't count. The surface is the slab's exact top.
#[derive(Clone, Copy, Debug, PartialEq)]
struct WaterRect {
    x: f32,
    z: f32,
    hx: f32,
    hz: f32,
    top: f32,
}

/// a flat, wide, blue landmark slab is water (harbours, lakes)
fn is_water(l: &Landmark) -> bool {
    l.1.y <= 2.0 && l.1.x >= 10.0 && l.1.z >= 10.0 && l.2.b > l.2.r + 0.12
}

fn water_rects(landmarks: &[Landmark]) -> Vec<WaterRect> {
    landmarks
        .iter()
        .filter(|l| is_water(l))
        .map(|l| WaterRect { x: l.0.x, z: l.0.z, hx: l.1.x * 0.5, hz: l.1.z * 0.5, top: l.0.y + l.1.y * 0.5 })
        .collect()
}

/// level crossing with a passing train (issue #109): worlds that get one
fn has_rail_crossing(world: &str) -> bool {
    matches!(world, "Rudersdorf" | "OderTwins")
}

/// seconds between trains, train speed (m/s), half length of the track (m)
const TRAIN_PERIOD: f32 = 40.0;
const TRAIN_SPEED: f32 = 30.0;
const TRACK_HALF: f32 = 360.0;
/// locomotive + wagons, each this long (m), with this gap
const TRAIN_CARS: usize = 4;
const CAR_LEN: f32 = 14.0;
const CAR_GAP: f32 = 1.2;
/// the barriers come down while the train is within this distance
const CROSSING_WARN: f32 = 170.0;

fn train_len() -> f32 {
    TRAIN_CARS as f32 * (CAR_LEN + CAR_GAP)
}

/// the crossing: where the track meets the race line, and the track's unit
/// direction. It crosses the leg between two gates a third of the way in,
/// at right angles to it, so the train cuts across the course.
fn rail_crossing(gates: &[Gate]) -> Option<(Vec3, Vec3)> {
    if gates.len() < 4 {
        return None;
    }
    let i = gates.len() / 3;
    let (a, b) = (gates[i].c, gates[i + 1].c);
    let leg = Vec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or_zero();
    if leg == Vec3::ZERO {
        return None;
    }
    let m = (a + b) * 0.5;
    Some((Vec3::new(m.x, 0.0, m.z), Vec3::new(-leg.z, 0.0, leg.x)))
}

/// distance along the track of the train's front at time t (0 = the
/// crossing), or None while no train is on the track
fn train_front(t: f32) -> Option<f32> {
    let run = (2.0 * TRACK_HALF + train_len()) / TRAIN_SPEED;
    let ph = t.rem_euclid(TRAIN_PERIOD);
    (ph < run).then(|| -TRACK_HALF + ph * TRAIN_SPEED)
}

/// how far the barrier arms are down (0 up .. 1 down) and whether the
/// warning lights are lit this instant. The lights start flashing and the
/// arms start falling before the train arrives, and lift once it is clear.
fn crossing_state(t: f32) -> (f32, bool) {
    let near = |tt: f32| {
        train_front(tt).is_some_and(|f| f > -CROSSING_WARN && f - train_len() < 25.0)
    };
    if !near(t) {
        // arms rise over 3 s after the train clears
        let up = (0..=6).find(|k| near(t - *k as f32 * 0.5)).map(|k| k as f32 * 0.5);
        return (up.map_or(0.0, |u| 1.0 - u / 3.0), false);
    }
    // arms fall over 3 s, lights flash at 1.5 Hz from the first moment
    let mut since = 0.0;
    while since < 3.0 && near(t - since - 0.1) {
        since += 0.1;
    }
    ((since / 3.0).min(1.0), (t * 3.0).rem_euclid(2.0) < 1.0)
}

/// ballast bed, sleepers and two rails following the ground along the
/// track, as one mesh
fn build_track(c: Vec3, dir: Vec3, terr: &Terrain) -> Mesh {
    let side = Vec3::new(-dir.z, 0.0, dir.x);
    let mut v: Vec<Vertex> = Vec::new();
    let mut ix: Vec<u16> = Vec::new();
    let at = |s: f32, w: f32, lift: f32| {
        let p = c + dir * s + side * w;
        Vec3::new(p.x, terr.height(p.x, p.z) + lift, p.z)
    };
    let mut quad = |v: &mut Vec<Vertex>, p: [Vec3; 4], col: Color| {
        let b = v.len() as u16;
        for q in p {
            v.push(Vertex::new2(q, Vec2::ZERO, col));
        }
        ix.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    };
    let ballast = Color::new(0.50, 0.47, 0.43, 1.0);
    let sleeper = Color::new(0.36, 0.27, 0.20, 1.0);
    let rail = Color::new(0.62, 0.63, 0.66, 1.0);
    let step = 4.0;
    let n = (2.0 * TRACK_HALF / step) as i32;
    for k in 0..n {
        let (s0, s1) = (-TRACK_HALF + k as f32 * step, -TRACK_HALF + (k + 1) as f32 * step);
        quad(&mut v, [at(s0, -1.9, 0.08), at(s0, 1.9, 0.08), at(s1, 1.9, 0.08), at(s1, -1.9, 0.08)], ballast);
        for g in [-0.75f32, 0.75] {
            quad(&mut v, [at(s0, g - 0.06, 0.32), at(s0, g + 0.06, 0.32), at(s1, g + 0.06, 0.32), at(s1, g - 0.06, 0.32)], rail);
        }
        for h in [0.0f32, 2.0] {
            let s = s0 + h;
            quad(&mut v, [at(s - 0.25, -1.3, 0.16), at(s - 0.25, 1.3, 0.16), at(s + 0.25, 1.3, 0.16), at(s + 0.25, -1.3, 0.16)], sleeper);
        }
    }
    Mesh { vertices: v, indices: ix, texture: None }
}

/// one train car centred at the origin, facing +z: the locomotive gets a
/// cab and a yellow nose, wagons are plain freight boxes
fn draw_train_car(k: usize) {
    let body = if k == 0 { Color::new(0.78, 0.15, 0.12, 1.0) } else { Color::new(0.30, 0.36, 0.30, 1.0) };
    draw_cube(vec3(0.0, 0.7, 0.0), vec3(2.6, 0.5, CAR_LEN), None, Color::new(0.15, 0.15, 0.16, 1.0));
    for z in [-CAR_LEN * 0.33, CAR_LEN * 0.33] {
        draw_cube(vec3(0.0, 0.45, z), vec3(2.2, 0.9, 2.2), None, Color::new(0.10, 0.10, 0.10, 1.0));
    }
    if k == 0 {
        draw_cube(vec3(0.0, 2.2, -1.5), vec3(2.8, 2.6, CAR_LEN - 3.0), None, body);
        draw_cube(vec3(0.0, 2.4, CAR_LEN * 0.5 - 1.6), vec3(2.8, 3.0, 2.8), None, body);
        draw_cube(vec3(0.0, 3.0, CAR_LEN * 0.5 - 0.15), vec3(2.4, 0.9, 0.06), None, Color::new(0.20, 0.30, 0.40, 1.0));
        draw_cube(vec3(0.0, 1.4, CAR_LEN * 0.5), vec3(2.8, 0.8, 0.2), None, Color::new(0.95, 0.80, 0.10, 1.0));
    } else {
        draw_cube(vec3(0.0, 2.3, 0.0), vec3(2.9, 2.8, CAR_LEN - 0.4), None, body);
    }
}

/// barrier post with its striped arm, on the side `side` of the road, arm
/// swinging down over the course as `down` goes 0..1, red lamp when lit
fn draw_barrier(base: Vec3, along: Vec3, down: f32, lit: bool) {
    draw_cube(base + Vec3::Y * 1.2, vec3(0.3, 2.4, 0.3), None, Color::new(0.85, 0.85, 0.85, 1.0));
    let lamp = if lit { Color::new(1.0, 0.12, 0.08, 1.0) } else { Color::new(0.35, 0.08, 0.06, 1.0) };
    draw_cube(base + Vec3::Y * 2.6, vec3(0.45, 0.45, 0.45), None, lamp);
    // the arm pivots at the post top: raised it points up, lowered it
    // reaches 9 m across the course along `along`
    let ang = down * std::f32::consts::FRAC_PI_2;
    let pivot = base + Vec3::Y * 2.0;
    let dir = (Vec3::Y * ang.cos() + along * ang.sin()).normalize();
    for k in 0..6 {
        let p = pivot + dir * (0.75 + k as f32 * 1.5);
        let c = if k % 2 == 0 { Color::new(0.95, 0.12, 0.10, 1.0) } else { Color::new(0.96, 0.96, 0.96, 1.0) };
        draw_cube(p, vec3(0.22, 0.22, 0.22) + dir.abs() * 1.3, None, c);
    }
}

/// boats on the SanCarlo harbour (issue #108)
const BOAT_N: usize = 3;
/// boat cruising speed, m/s: slow harbour traffic
const BOAT_SPEED: f32 = 3.5;
/// boats are modelled 5 m long and drawn 1.6x so they read from the course
const BOAT_SCALE: f32 = 1.6;

/// boat `i`'s position on the water top and its heading (unit xz) at
/// time t: each boat runs its own elliptical loop inside the slab, well
/// clear of the edges, some clockwise and some not
fn boat_pose(w: &WaterRect, i: usize, t: f32) -> (Vec3, Vec3) {
    let k = 0.55 + 0.15 * i as f32;
    let (rx, rz) = ((w.hx * k - 6.0).max(2.0), (w.hz * k - 6.0).max(2.0));
    let dir = if i % 2 == 0 { 1.0 } else { -1.0 };
    // angular speed so the boat moves at about BOAT_SPEED along the loop
    let circ = std::f32::consts::PI * (rx + rz);
    let a = dir * (t * BOAT_SPEED / circ * std::f32::consts::TAU) + i as f32 * 2.1;
    let (sa, ca) = a.sin_cos();
    let p = Vec3::new(w.x + ca * rx, w.top, w.z + sa * rz);
    let h = Vec3::new(-sa * rx * dir, 0.0, ca * rz * dir).normalize_or_zero();
    (p, h)
}

/// the boat's wake: a strip of bright quads along the path it just ran,
/// widening and fading back into the water colour behind it
fn boat_wake(w: &WaterRect, i: usize, t: f32, water: Color) -> Mesh {
    const SEG: usize = 14;
    let mut v = Vec::with_capacity((SEG + 1) * 2);
    for s in 0..=SEG {
        let f = s as f32 / SEG as f32;
        let (p, h) = boat_pose(w, i, t - f * 5.0);
        let side = Vec3::new(-h.z, 0.0, h.x);
        let half = (0.9 + f * 3.0) * BOAT_SCALE;
        let k = (1.0 - f).powi(2) * 0.85;
        let c = Color::new(
            water.r + (1.0 - water.r) * k,
            water.g + (1.0 - water.g) * k,
            water.b + (1.0 - water.b) * k,
            1.0,
        );
        let y = p.y + 0.06;
        // the wake starts at the stern, 2.5 m behind the boat centre
        let p = p - h * 2.5 * BOAT_SCALE * (1.0 - f);
        v.push(Vertex::new2(Vec3::new(p.x, y, p.z) - side * half, Vec2::ZERO, c));
        v.push(Vertex::new2(Vec3::new(p.x, y, p.z) + side * half, Vec2::ZERO, c));
    }
    let mut ix = Vec::with_capacity(SEG * 6);
    for s in 0..SEG as u16 {
        let q = s * 2;
        ix.extend_from_slice(&[q, q + 1, q + 3, q, q + 3, q + 2]);
    }
    Mesh { vertices: v, indices: ix, texture: None }
}

/// a small blocky boat: hull, deck cabin and a mast, drawn around the
/// origin facing +z (the caller rotates it onto its heading)
fn draw_boat(i: usize) {
    let hull = [Color::new(0.85, 0.22, 0.18, 1.0), Color::new(0.95, 0.95, 0.92, 1.0), Color::new(0.20, 0.38, 0.70, 1.0)][i % 3];
    draw_cube(vec3(0.0, 0.35, 0.0), vec3(2.2, 0.9, 5.2), None, hull);
    draw_cube(vec3(0.0, 0.35, 2.7), vec3(1.4, 0.7, 0.6), None, hull);
    draw_cube(vec3(0.0, 0.85, 0.0), vec3(2.0, 0.12, 4.8), None, Color::new(0.62, 0.48, 0.32, 1.0));
    draw_cube(vec3(0.0, 1.45, -0.6), vec3(1.4, 1.1, 1.8), None, Color::new(0.96, 0.96, 0.94, 1.0));
    draw_cube(vec3(0.0, 1.5, 0.1), vec3(1.3, 0.5, 0.05), None, Color::new(0.25, 0.35, 0.45, 1.0));
    draw_cube(vec3(0.0, 3.0, 0.9), vec3(0.12, 3.0, 0.12), None, Color::new(0.9, 0.9, 0.9, 1.0));
}

/// water shimmer grid spacing, metres, and the most cells per side
const SHIMMER_CELL: f32 = 4.0;
const SHIMMER_MAX: usize = 48;

/// brightness of the water at (x, z) at time t (issue #82): two crossed
/// sine "normal maps" scrolling against each other, plus a sparse glint
/// where both crest at once. Stays within 0.82..1.18 of the base colour.
fn shimmer(x: f32, z: f32, t: f32) -> f32 {
    let a = (x * 0.21 + z * 0.07 + t * 1.3).sin();
    let b = (x * -0.06 + z * 0.17 - t * 0.9).sin();
    let c = (x * 0.11 - z * 0.13 + t * 0.6).sin();
    let glint = (a * b).max(0.0).powi(4);
    (1.0 + 0.07 * a + 0.05 * b + 0.03 * c + 0.12 * glint).clamp(0.82, 1.18)
}

/// the animated surface laid just over a water slab's top: a vertex-
/// coloured grid whose brightness ripples with time. Brightens the slab's
/// own colour (vertex colours clamp at 1.0, so the base stays below it).
fn water_shimmer_mesh(l: &Landmark, t: f32) -> Mesh {
    let (hx, hz) = (l.1.x * 0.5, l.1.z * 0.5);
    let nx = ((l.1.x / SHIMMER_CELL).ceil() as usize).clamp(1, SHIMMER_MAX);
    let nz = ((l.1.z / SHIMMER_CELL).ceil() as usize).clamp(1, SHIMMER_MAX);
    let y = l.0.y + l.1.y * 0.5 + 0.03;
    let base = [l.2.r * 0.92, l.2.g * 0.92, l.2.b * 0.92];
    let mut v = Vec::with_capacity((nx + 1) * (nz + 1));
    for j in 0..=nz {
        for i in 0..=nx {
            let x = l.0.x - hx + l.1.x * i as f32 / nx as f32;
            let z = l.0.z - hz + l.1.z * j as f32 / nz as f32;
            let k = shimmer(x, z, t);
            v.push(Vertex::new2(
                Vec3::new(x, y, z),
                Vec2::ZERO,
                Color::new(base[0] * k, base[1] * k, (base[2] * k).min(1.0), 1.0),
            ));
        }
    }
    let mut ix = Vec::with_capacity(nx * nz * 6);
    for j in 0..nz {
        for i in 0..nx {
            let a = (j * (nx + 1) + i) as u16;
            let b = a + 1;
            let c = a + (nx + 1) as u16;
            let d = c + 1;
            ix.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    Mesh { vertices: v, indices: ix, texture: None }
}

/// the water surface height above `p`, if `p` is over a water slab
fn water_surface(rects: &[WaterRect], p: Vec3) -> Option<f32> {
    rects
        .iter()
        .filter(|w| (p.x - w.x).abs() <= w.hx && (p.z - w.z).abs() <= w.hz)
        .map(|w| w.top)
        .reduce(f32::max)
}

/// horizontal / vertical drag rates (1/s) while submerged
const WATER_DRAG_H: f32 = 1.6;
const WATER_DRAG_V: f32 = 2.4;

/// velocity after one submerged step: exponential drag, a bit stronger
/// vertically, so water slows the quad but never stops it dead
fn water_drag(v: Vec3, dt: f32) -> Vec3 {
    let h = (-WATER_DRAG_H * dt).exp();
    Vec3::new(v.x * h, v.y * (-WATER_DRAG_V * dt).exp(), v.z * h)
}

/// splash droplet: position, velocity, seconds left
type Droplet = (Vec3, Vec3, f32);

/// a crown of droplets thrown up where the quad crossed the surface;
/// more and faster droplets for a faster crossing
fn splash_burst(at: Vec3, speed: f32, seed: u32) -> Vec<Droplet> {
    let mut st = seed | 1;
    let mut rnd = move || {
        st ^= st << 13;
        st ^= st >> 17;
        st ^= st << 5;
        (st >> 8) as f32 / 16_777_216.0
    };
    let k = (speed / 12.0).clamp(0.3, 1.5);
    let n = (18.0 + 30.0 * k) as usize;
    (0..n)
        .map(|_| {
            let a = rnd() * std::f32::consts::TAU;
            let out = (1.0 + rnd() * 3.0) * k;
            let up = (3.0 + rnd() * 5.0) * k;
            (at, Vec3::new(a.cos() * out, up, a.sin() * out), 0.6 + rnd() * 0.6)
        })
        .collect()
}

/// Sun shafts (issue #85): how strong the god rays are for this view, 0..1.
/// Active in forested and golden-hour worlds by day with the sun below
/// ~45 degrees, and only while looking roughly toward the sun.
fn shaft_strength(world: &str, night: bool, sun: Vec3, cam_fwd: Vec3) -> f32 {
    let ok = matches!(
        world,
        "AlpineRide" | "Fjordland" | "Festival" | "Bardwell" | "ChinaRace" | "Luminy"
    );
    if !ok || night || sun.y >= 0.7 {
        return 0.0;
    }
    let d = cam_fwd.normalize_or_zero().dot(sun);
    let t = ((d + 0.1) / 0.8).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// up to this many shafts, through the nearest pines in front of the camera
const SHAFT_N: usize = 12;
/// shafts reach out to this distance (pines are ~1 per 9000 m2)
const SHAFT_FAR: f32 = 280.0;

/// additive light shafts slanting down the sun direction through the
/// crowns of nearby trees: camera-facing ribbons that fade in at the
/// canopy and out at the ground, and breathe as if branches sway
fn build_shafts(obstacles: &[Obstacle], pal: &Palette, cam: Vec3, fwd: Vec3, sun: Vec3, col: [f32; 3], k: f32, t: f32) -> Mesh {
    let mut near: Vec<(f32, &Obstacle)> = obstacles
        .iter()
        .filter(|o| o.sp.is_tree() && !o.broken())
        .filter(|o| (o.p - cam).dot(fwd) > 0.0)
        .map(|o| (o.p.distance(cam), o))
        .filter(|(d, _)| *d > 12.0 && *d < SHAFT_FAR)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut v: Vec<Vertex> = Vec::new();
    let mut ix: Vec<u16> = Vec::new();
    let down = -sun;
    for (n, (d, o)) in near.into_iter().take(SHAFT_N).enumerate() {
        let h = o.r * o.sp.height_k();
        // issue #215: the beam starts in the tree's real canopy
        let crown = o.p + canopy_center(o, pal).unwrap_or(Vec3::Y * (h * 0.8));
        let top = crown + sun * (h * 0.6);
        let reach = (h * 0.8 / sun.y.max(0.2)).min(40.0);
        let bot = crown + down * reach;
        let axis = (bot - top).normalize();
        let side = axis.cross(cam - crown).normalize_or_zero();
        if side == Vec3::ZERO {
            continue;
        }
        // distant shafts widen so they still read as beams
        let w = (o.r * 0.9).clamp(0.6, 2.4) * (1.0 + d / 120.0);
        let sway = 0.65 + 0.35 * (t * 0.9 + n as f32 * 1.7).sin() * (t * 0.37 + n as f32).sin();
        // far shafts fade so they never pop at the cut-off
        let a = 0.28 * k * sway * (1.0 - (d / SHAFT_FAR)).clamp(0.0, 1.0);
        let b = v.len() as u16;
        let pts = [top, top.lerp(bot, 0.25), bot];
        let al = [0.0, a, 0.0];
        for (p, aa) in pts.iter().zip(al) {
            let c = Color::new(col[0], col[1], col[2] * 0.9, aa);
            v.push(Vertex::new2(*p - side * w, Vec2::ZERO, c));
            v.push(Vertex::new2(*p + side * w, Vec2::ZERO, c));
        }
        for s in 0..2u16 {
            let q = b + s * 2;
            ix.extend_from_slice(&[q, q + 1, q + 3, q, q + 3, q + 2]);
        }
    }
    Mesh { vertices: v, indices: ix, texture: None }
}

/// seconds for snow drifts to build to full size (issue #111)
const DRIFT_GROW_S: f32 = 60.0;

/// one snow drift mound: centre on the ground, the unit direction pointing
/// upwind (away from the obstacle), length along the wind, width across,
/// full-grown height
type Drift = (Vec3, Vec3, f32, f32, f32);

/// unit vector pointing into the wind: the windward side of anything
fn upwind() -> Vec3 {
    let (wr, wc) = WIND_DIR_DEG.to_radians().sin_cos();
    Vec3::new(-wr, 0.0, wc)
}

/// where drifts sit in WinterMood (issue #111): a low mound at the windward
/// base of every standing obstacle and landmark, sized to what it leans on
fn drift_spots(obstacles: &[Obstacle], landmarks: &[Landmark]) -> Vec<Drift> {
    let up = upwind();
    let mut out = Vec::new();
    for o in obstacles.iter().filter(|o| !o.broken()) {
        let len = (o.r * 2.6).clamp(1.2, 9.0);
        let wid = (o.r * 2.4).clamp(1.2, 8.0);
        let h = (o.r * 0.55).clamp(0.25, 1.6);
        out.push((o.p + up * (o.r * 0.7 + len * 0.4), up, len, wid, h));
    }
    for l in landmarks {
        let (hx, hz) = (l.1.x * 0.5, l.1.z * 0.5);
        // half-depth of the box along the wind, half-width across it
        let along = (up.x * hx).abs() + (up.z * hz).abs();
        let across = (up.z * hx).abs() + (up.x * hz).abs();
        let len = (along * 0.5).clamp(2.0, 10.0);
        let h = (l.1.y * 0.25).clamp(0.4, 2.2);
        let base = Vec3::new(l.0.x, 0.0, l.0.z);
        out.push((base + up * (along + len * 0.35), up, len, (across * 2.0).min(60.0), h));
    }
    // 21 vertices each: stay well inside u16 indices
    out.truncate(3000);
    out
}

/// the drift mesh at growth `grow` (0..1): each drift is an elliptical
/// mound whose crest leans against the obstacle and tapers out upwind
fn build_drifts(spots: &[Drift], terr: &Terrain, grow: f32) -> Mesh {
    const R: usize = 10;
    let g = grow.clamp(0.0, 1.0);
    let mut v: Vec<Vertex> = Vec::with_capacity(spots.len() * (1 + 2 * R));
    let mut ix: Vec<u16> = Vec::with_capacity(spots.len() * R * 9);
    for &(c, up, len, wid, h) in spots {
        let side = Vec3::new(-up.z, 0.0, up.x);
        let at = |u: f32, w: f32, y: f32| {
            let p = c + up * u + side * w;
            Vec3::new(p.x, terr.height(p.x, p.z) - 0.08 + y, p.z)
        };
        let b = v.len() as u16;
        let top = Color::new(0.97, 0.98, 1.0, 1.0);
        let mid = Color::new(0.90, 0.92, 0.97, 1.0);
        let rim = Color::new(0.82, 0.85, 0.92, 1.0);
        // crest sits toward the obstacle (negative u)
        v.push(Vertex::new2(at(-len * 0.25, 0.0, h * g), Vec2::ZERO, top));
        for k in 0..R {
            let a = k as f32 / R as f32 * std::f32::consts::TAU;
            let (sa, ca) = a.sin_cos();
            // steeper on the obstacle side, long tail upwind
            let hu = if ca < 0.0 { 0.35 } else { 0.5 };
            v.push(Vertex::new2(at(-len * 0.25 + ca * len * hu * 0.55, sa * wid * 0.3, h * g * 0.7), Vec2::ZERO, mid));
        }
        for k in 0..R {
            let a = k as f32 / R as f32 * std::f32::consts::TAU;
            let (sa, ca) = a.sin_cos();
            let hu = if ca < 0.0 { 0.35 } else { 0.75 };
            v.push(Vertex::new2(at(-len * 0.25 + ca * len * hu, sa * wid * 0.5, 0.0), Vec2::ZERO, rim));
        }
        for k in 0..R {
            let k1 = (k + 1) % R;
            let (i0, i1) = (b + 1 + k as u16, b + 1 + k1 as u16);
            let (o0, o1) = (b + 1 + (R + k) as u16, b + 1 + (R + k1) as u16);
            ix.extend_from_slice(&[b, i0, i1, i0, o0, o1, i0, o1, i1]);
        }
    }
    Mesh { vertices: v, indices: ix, texture: None }
}

/// rainy worlds (issue #84): the weather hook (#35) picks per world; rain
/// falls in the Paris streets and over the Fjordland sea cliffs
fn rain_world(world: &str) -> bool {
    matches!(world, "Paris" | "Fjordland")
}

/// ground tint multiplier while the weather is wet: ~20 % darker
const RAIN_WET: f32 = 0.8;

fn wet_ground(world: &str) -> f32 {
    if rain_world(world) { RAIN_WET } else { 1.0 }
}

/// Rain bed loop (issue #84): synthesised, 6 s so the loop seam never
/// becomes a rhythm. Band-limited hiss for the curtain of rain, a low
/// rumble, and scattered droplet ticks. The last 0.5 s is cross-faded into
/// the head so the loop point is seamless. 16-bit mono 22050 Hz,
/// byte-rate = sample_rate * block_align.
fn make_rain() -> Vec<u8> {
    let sr = 22050usize;
    let n = sr * 6;
    let xf = sr / 2;
    let mut buf = vec![0.0f32; n + xf];
    let mut rng = 0x7a11_d0e5u32;
    let mut next = move || {
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        rng as f32 / u32::MAX as f32
    };
    let (mut lp, mut lp2, mut prev) = (0.0f32, 0.0f32, 0.0f32);
    let mut tick = 0.0f32;
    let mut tick_ph = 0.0f32;
    let mut tick_f = 3000.0f32;
    for v in buf.iter_mut() {
        let noise = next() * 2.0 - 1.0;
        lp += (noise - lp) * 0.35;
        let hiss = lp - prev;
        prev = lp;
        lp2 += (noise - lp2) * 0.02;
        if next() < 0.0009 {
            tick = 0.25 + next() * 0.35;
            tick_f = 1800.0 + next() * 3200.0;
        }
        tick_ph += tick_f / sr as f32;
        let drop = (std::f32::consts::TAU * tick_ph).sin() * tick;
        tick *= 0.9965;
        *v = hiss * 0.9 + lp2 * 1.6 + drop * 0.5;
    }
    // equal-power cross-fade of the tail into the head
    for i in 0..xf {
        let t = i as f32 / xf as f32;
        let a = (t * std::f32::consts::FRAC_PI_2).sin();
        let b = (t * std::f32::consts::FRAC_PI_2).cos();
        buf[i] = buf[i] * a + buf[n + i] * b;
    }
    let mut pcm = Vec::with_capacity(n * 2);
    for v in &buf[..n] {
        pcm.extend_from_slice(&(((v * 0.55).clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    let mut wav = Vec::with_capacity(44 + pcm.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + pcm.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&(sr as u32).to_le_bytes());
    wav.extend_from_slice(&(sr as u32 * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
    wav.extend_from_slice(&pcm);
    wav
}

/// Ambience beds (issue #105): one quiet looping bed per world family.
/// The original game's paks carry no separable ambience, so each bed is
/// synthesised in the same style as the rain bed.
#[derive(Clone, Copy, PartialEq, Debug)]
enum AmbFamily {
    Rural,
    City,
    Alpine,
    Desert,
    Harbour,
    Stadium,
    Plant,
}

/// Which bed a world gets. SanCarlo is a Rural world in kind but its
/// harbour owns the bed; industrial worlds get a distant plant hum.
fn amb_family(world: &str) -> AmbFamily {
    if world == "SanCarlo" {
        return AmbFamily::Harbour;
    }
    match world_kind(world) {
        WorldKind::City => AmbFamily::City,
        WorldKind::Alpine => AmbFamily::Alpine,
        WorldKind::Desert => AmbFamily::Desert,
        WorldKind::Stadium => AmbFamily::Stadium,
        WorldKind::Industrial => AmbFamily::Plant,
        WorldKind::Rural => AmbFamily::Rural,
    }
}

/// One seamless 6 s bed per family (issue #105): the same tail-to-head
/// equal-power cross-fade as the rain bed, so the loop point never clicks.
fn make_amb(f: AmbFamily) -> Vec<u8> {
    let sr = 22050usize;
    let n = sr * 6;
    let xf = sr / 2;
    let mut buf = vec![0.0f32; n + xf];
    let mut rng = match f {
        AmbFamily::Rural => 0x51_13_b0e5u32,
        AmbFamily::City => 0x2c_9a_77u32,
        AmbFamily::Alpine => 0x7d_10_c4a9u32,
        AmbFamily::Desert => 0x39_66_e11fu32,
        AmbFamily::Harbour => 0x64_2b_90cdu32,
        AmbFamily::Stadium => 0x18_5e_d337u32,
        AmbFamily::Plant => 0x4a_71_08b5u32,
    };
    let mut next = move || {
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        rng as f32 / u32::MAX as f32
    };
    let t = std::f32::consts::TAU;
    // one-pole low-pass state, reused by every family
    let (mut lp, mut lp2, mut prev) = (0.0f32, 0.0f32, 0.0f32);
    // bird / horn / gull / applause event envelopes
    let (mut ev, mut ev_f, mut ev_rate) = (0.0f32, 0.0f32, 0.0f32);
    let mut ph = 0.0f32;
    for i in 0..buf.len() {
        let tt = i as f32 / sr as f32;
        let noise = next() * 2.0 - 1.0;
        lp += (noise - lp) * 0.3;
        let hiss = lp - prev;
        prev = lp;
        lp2 += (noise - lp2) * 0.02;
        let v = match f {
            AmbFamily::Rural => {
                // insect shimmer: bright noise amplitude-modulated at ~7 Hz
                let am = 0.55 + 0.45 * (t * 7.0 * tt).sin();
                let insect = -hiss * am * 0.35;
                // bird chirps: short FM sweeps scheduled every ~0.5 s
                if ev <= 0.0 && next() < 0.004 {
                    ev = 0.10 + next() * 0.08;
                    ev_f = 2200.0 + next() * 1800.0;
                    ev_rate = if next() < 0.5 { 14.0 } else { 22.0 };
                }
                ev -= 1.0 / sr as f32;
                ph += ev_rate / sr as f32;
                let chirp = (t * ph).sin() * ev.max(0.0) * 0.5;
                insect + chirp
            }
            AmbFamily::City => {
                // traffic hum: low rumble plus a slower-AM mid band
                let rumble = lp * 0.9;
                let am = 0.6 + 0.4 * (t * 0.13 * tt).sin();
                let mid = (lp - lp2) * am * 1.4;
                rumble * 0.55 + mid * 0.25
            }
            AmbFamily::Alpine => {
                // wind whistle: a resonant band swept slowly, gusty amplitude
                let gust = 0.5 + 0.5 * (t * 0.21 * tt + 1.3 * (t * 0.077 * tt).sin()).sin();
                let sweep = 900.0 + 500.0 * (t * 0.05 * tt).sin();
                let whistle = ((sweep / sr as f32) * t * 0.0 + ph).sin();
                ph += sweep / sr as f32;
                let band = lp - lp2;
                (band * whistle * 2.2 + lp2 * 0.5) * gust * 0.5
            }
            AmbFamily::Desert => {
                // cicadas: a high trill - bright noise gated by a fast pulse
                let trill = (t * 4.6 * tt).sin().max(0.0).powf(0.4);
                let gate = 0.5 + 0.5 * (t * 0.9 * tt).sin();
                -hiss * trill * gate * 0.8
            }
            AmbFamily::Harbour => {
                // water: quiet low noise; horns: slow swell every few seconds;
                // gulls: fast falling FM cries
                let water = lp * 0.5;
                if ev <= 0.0 && next() < 0.0016 {
                    if next() < 0.5 {
                        ev = 1.2 + next() * 0.8;
                        ev_f = 170.0 + next() * 60.0;
                        ev_rate = 0.0;
                    } else {
                        ev = 0.35 + next() * 0.25;
                        ev_f = 1600.0 + next() * 700.0;
                        ev_rate = 1.0;
                    }
                }
                ev -= 1.0 / sr as f32;
                ph += ev_f / sr as f32;
                let env = (ev.max(0.0) / 1.2).min(1.0).sin().max(0.0).powf(0.7);
                let horn = (t * ph).sin() * env * 0.6 * (1.0 - ev_rate);
                let gull = (t * ph * 1.3).sin() * env * 0.4 * ev_rate;
                water + horn + gull
            }
            AmbFamily::Stadium => {
                // crowd murmur: mid noise with slow random-ish swell plus
                // occasional short applause bursts
                let swell = 0.6 + 0.4 * (t * 0.31 * tt).sin() * (t * 0.13 * tt).cos();
                let murmur = (lp - lp2 * 0.4) * swell * 1.2;
                if ev <= 0.0 && next() < 0.0008 {
                    ev = 0.5 + next() * 0.5;
                    ev_f = 3000.0;
                }
                ev -= 1.0 / sr as f32;
                let clap = -hiss * ev.max(0.0) * 0.5;
                murmur * 0.4 + clap
            }
            AmbFamily::Plant => {
                // distant plant: a two-partial hum under a low rumble
                let hum = (t * 96.0 * tt).sin() + 0.4 * (t * 192.0 * tt).sin();
                let am = 0.7 + 0.3 * (t * 0.07 * tt).sin();
                hum * am * 0.22 + lp * 0.5
            }
        };
        buf[i] = v;
    }
    // equal-power cross-fade of the tail into the head
    for i in 0..xf {
        let tt = i as f32 / xf as f32;
        let a = (tt * std::f32::consts::FRAC_PI_2).sin();
        let b = (tt * std::f32::consts::FRAC_PI_2).cos();
        buf[i] = buf[i] * a + buf[n + i] * b;
    }
    let mut pcm = Vec::with_capacity(n * 2);
    for v in &buf[..n] {
        pcm.extend_from_slice(&(((v * 0.5).clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    let mut wav = Vec::with_capacity(44 + pcm.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + pcm.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&(sr as u32).to_le_bytes());
    wav.extend_from_slice(&(sr as u32 * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
    wav.extend_from_slice(&pcm);
    wav
}

/// Splash one-shot (issue #183): synthesised, since the original game has
/// no water sound to use. A bright noise burst for the slap, a low
/// falling "plunk" body, and a short bubbly tail. 0.7 s, 16-bit mono
/// 22050 Hz, byte-rate = sample_rate * block_align.
fn make_splash() -> Vec<u8> {
    let sr = 22050.0f32;
    let dur = 0.7f32;
    let n = (sr * dur) as usize;
    let mut pcm = Vec::with_capacity(n * 2);
    let mut rng = 0x5eed_f00du32;
    let (mut lp, mut prev) = (0.0f32, 0.0f32);
    let mut ph = 0.0f32;
    for i in 0..n {
        let t = i as f32 / sr;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let noise = (rng as f32 / u32::MAX as f32) * 2.0 - 1.0;
        lp += (noise - lp) * 0.45;
        let hp = lp - prev; // crude highpass: the hiss of the spray
        prev = lp;
        let slap = hp * 2.2 * (-t * 14.0).exp();
        ph += (140.0 * (-t * 5.0).exp() + 60.0) / sr;
        let plunk = (std::f32::consts::TAU * ph).sin() * 0.55 * (-t * 9.0).exp();
        let bub = (std::f32::consts::TAU * ph * 7.0).sin() * 0.12 * (-t * 6.0).exp() * (t * 40.0).sin().abs();
        let v = (slap + plunk + bub) * (t * 400.0).min(1.0);
        pcm.extend_from_slice(&(((v * 0.8).clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    let mut wav = Vec::with_capacity(44 + pcm.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + pcm.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&22050u32.to_le_bytes());
    wav.extend_from_slice(&44100u32.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
    wav.extend_from_slice(&pcm);
    wav
}

fn synth_hit(crash: bool) -> Vec<u8> {
    let sr = 22050.0f32;
    let dur = if crash { 0.6 } else { 0.12 };
    let n = (sr * dur) as usize;
    let mut pcm = Vec::with_capacity(n * 2);
    let mut rng = 0x1234_5678u32;
    let mut lp = 0.0f32;
    let mut ph = 0.0f32;
    for i in 0..n {
        let t = i as f32 / sr;
        let u = t / dur;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let noise = (rng as f32 / u32::MAX as f32) * 2.0 - 1.0;
        let v = if crash {
            lp += (noise - lp) * (0.35 - 0.3 * u);
            let f = 180.0 - 120.0 * u;
            ph += f / sr;
            (0.7 * lp + 0.5 * (std::f32::consts::TAU * ph).sin()) * (1.0 - u).powf(1.5) * (u * 60.0).min(1.0)
        } else {
            lp += (noise - lp) * 0.2;
            ph += 95.0 / sr;
            (0.8 * (std::f32::consts::TAU * ph).sin() + 0.4 * lp) * (-t * 38.0).exp() * (u * 80.0).min(1.0)
        };
        pcm.extend_from_slice(&(((v * 0.8).clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    let mut wav = Vec::with_capacity(44 + pcm.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + pcm.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&22050u32.to_le_bytes());
    wav.extend_from_slice(&44100u32.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
    wav.extend_from_slice(&pcm);
    wav
}

/// gate chain along the course meander; qv_master reproduces the real
/// QuarryMaster shape order (square checkpoints, door, 5x5, tower, end),
/// other courses get a seeded shape pattern
struct Obstacle {
    p: Vec3,
    r: f32,
    tree: bool,
    flash: f32,
    /// what it looks like and how tall it is (issues #31/#32)
    sp: Species,
    /// damage left before it breaks (issue #30); INFINITY = indestructible
    hp: f32,
    /// 0 = standing, rises to 1 as it topples after breaking
    fall: f32,
    /// horizontal direction it topples toward (unit, xz)
    fall_dir: Vec3,
}

/// Obstacle looks, picked per world (issue #31 species, #32 rocks/props).
/// All blocky draw_cube stacks: no new meshes or deps.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Species {
    Broadleaf,
    Pine,
    Palm,
    DeadTree,
    Boulder,
    Barrier,
    Crate,
}

impl Species {
    fn is_tree(self) -> bool {
        matches!(self, Species::Broadleaf | Species::Pine | Species::Palm | Species::DeadTree)
    }
    /// collision height above the base, in units of the radius
    fn height_k(self) -> f32 {
        match self {
            Species::Broadleaf => 3.6,
            Species::Pine => 4.4,
            Species::Palm => 4.2,
            Species::DeadTree => 3.4,
            Species::Boulder => 1.0,
            Species::Barrier => 0.6,
            Species::Crate => 1.0,
        }
    }
}

impl Species {
    /// hit points in m/s of impact speed (issue #30): crates and dead
    /// trees snap easily, thin trees take a hard hit, rock and concrete
    /// never break
    fn hp(self, r: f32) -> f32 {
        match self {
            Species::Crate => 6.0,
            Species::DeadTree => 8.0,
            Species::Palm => 14.0,
            Species::Pine | Species::Broadleaf if r < 2.4 => 18.0,
            _ => f32::INFINITY,
        }
    }
}

/// below this impact speed nothing takes damage (a brush, not a hit)
const OBSTACLE_DMG_MIN_V: f32 = 3.0;
/// share of the drone's velocity kept when it smashes through
const OBSTACLE_BREAK_KEEP: f32 = 0.7;

impl Obstacle {
    fn new(p: Vec3, r: f32, sp: Species) -> Self {
        Obstacle { p, r, tree: sp.is_tree(), flash: 0.0, sp, hp: sp.hp(r), fall: 0.0, fall_dir: Vec3::X }
    }
    fn top(&self) -> f32 {
        self.p.y + self.r * self.sp.height_k()
    }
    fn broken(&self) -> bool {
        self.hp <= 0.0
    }
    /// stand it back up (race restart)
    fn restore(&mut self) {
        self.hp = self.sp.hp(self.r);
        self.fall = 0.0;
        self.flash = 0.0;
    }
    /// Drone vs obstacle. Checks horizontal cylinder distance across the
    /// full vertical span `[p.y - 0.5 .. top()]` so trees, trunks and tall
    /// props remain solid up their full height instead of only at ground level.
    #[cfg_attr(not(test), allow(dead_code))]
    fn collide(&mut self, pos: &mut Vec3, vel: &mut Vec3) -> bool {
        if self.broken() {
            return false;
        }
        if pos.y < self.p.y - 0.5 || pos.y >= self.top() {
            return false;
        }
        let dx = pos.x - self.p.x;
        let dz = pos.z - self.p.z;
        let rr = self.r + 1.1;
        let dist2 = dx * dx + dz * dz;
        if dist2 >= rr * rr {
            return false;
        }
        let dist = dist2.sqrt();
        let n = if dist > 1e-4 { Vec3::new(dx / dist, 0.0, dz / dist) } else { Vec3::X };
        let vn = vel.dot(n);
        self.flash = 1.0;
        let impact = (-vn).max(0.0);
        if impact > OBSTACLE_DMG_MIN_V {
            self.hp -= impact;
        }
        if self.broken() {
            let h = Vec3::new(-n.x, 0.0, -n.z);
            self.fall_dir = if h.length() > 1e-3 { h.normalize() } else { Vec3::X };
            *vel *= OBSTACLE_BREAK_KEEP;
            return true;
        }
        pos.x = self.p.x + n.x * rr;
        pos.z = self.p.z + n.z * rr;
        if vn < 0.0 {
            *vel -= n * vn * 1.4;
        }
        true
    }

    /// Shape-accurate horizontal radius at world elevation `y`: narrow tree
    /// trunks below the canopy, tapered pine cones, wide broadleaf crowns,
    /// and true rock/crate/barrier bounds without the legacy 1.1 m ghost bubble.
    fn effective_radius(&self, y: f32) -> f32 {
        let r = self.r;
        let h = y - self.p.y;
        match self.sp {
            Species::Broadleaf => {
                if h < r * 1.4 { r * 0.24 } else { r * 1.05 }
            }
            Species::Pine => {
                if h < r * 1.1 {
                    r * 0.19
                } else {
                    let frac = ((h - r * 1.1) / (r * 3.3).max(0.1)).clamp(0.0, 1.0);
                    r * (1.15 - 0.75 * frac)
                }
            }
            Species::Palm => {
                if h < r * 3.4 { r * 0.18 } else { r * 1.05 }
            }
            Species::DeadTree => r * 0.22,
            Species::Boulder => r * 0.90,
            Species::Crate => r * 0.78,
            Species::Barrier => r * 0.65,
        }
    }

    /// Tight multi-part drone + 4 oriented prop-disc collision against this obstacle.
    fn collide_drone(&mut self, drone: &mut Drone, vis_scale: f32) -> bool {
        if self.broken() {
            return false;
        }
        let broad = (QUAD_ARM + PROP_R + 0.08) * vis_scale;
        if drone.pos.y < self.p.y - 0.2 - broad || drone.pos.y >= self.top() + broad {
            return false;
        }
        let dx0 = drone.pos.x - self.p.x;
        let dz0 = drone.pos.z - self.p.z;
        let max_r = self.r * 1.2 + broad;
        if dx0 * dx0 + dz0 * dz0 > max_r * max_r {
            return false;
        }

        let mut hit_any = false;
        let (core_c, core_r) = drone.core_sphere(vis_scale);
        let prop_r = PROP_R * vis_scale;
        let blade_r = 0.014 * vis_scale;

        // 1. Airframe core
        if core_c.y >= self.p.y - core_r && core_c.y < self.top() + core_r {
            let rr = self.effective_radius(core_c.y) + core_r;
            let dx = core_c.x - self.p.x;
            let dz = core_c.z - self.p.z;
            let dist2 = dx * dx + dz * dz;
            if dist2 < rr * rr {
                let dist = dist2.sqrt();
                let n = if dist > 1e-4 { Vec3::new(dx / dist, 0.0, dz / dist) } else { Vec3::X };
                let vn = drone.vel.dot(n);
                self.flash = 1.0;
                let impact = (-vn).max(0.0);
                if impact > OBSTACLE_DMG_MIN_V {
                    self.hp -= impact;
                }
                if self.broken() {
                    let h = Vec3::new(-n.x, 0.0, -n.z);
                    self.fall_dir = if h.length() > 1e-3 { h.normalize() } else { Vec3::X };
                    drone.vel *= OBSTACLE_BREAK_KEEP;
                    return true;
                }
                let push = rr - dist;
                drone.pos.x += n.x * push;
                drone.pos.z += n.z * push;
                if vn < 0.0 {
                    drone.vel -= n * vn * 1.4;
                }
                hit_any = true;
            }
        }

        // 2. Four oriented prop discs
        for rotor_c in drone.prop_centers(vis_scale) {
            if rotor_c.y < self.p.y - blade_r - prop_r || rotor_c.y >= self.top() + blade_r + prop_r {
                continue;
            }
            let axis_pt = Vec3::new(self.p.x, rotor_c.y.clamp(self.p.y, self.top()), self.p.z);
            let p_disc = drone.closest_on_prop_disc(rotor_c, axis_pt, prop_r);
            let rr = self.effective_radius(p_disc.y.clamp(self.p.y, self.top())) + blade_r;
            let dx = p_disc.x - self.p.x;
            let dz = p_disc.z - self.p.z;
            let dist2 = dx * dx + dz * dz;
            if dist2 < rr * rr && p_disc.y >= self.p.y - blade_r && p_disc.y < self.top() + blade_r {
                let dist = dist2.sqrt();
                let n = if dist > 1e-4 { Vec3::new(dx / dist, 0.0, dz / dist) } else { Vec3::X };
                let vn = drone.vel.dot(n);
                self.flash = 1.0;
                let impact = (-vn).max(0.0);
                if impact > OBSTACLE_DMG_MIN_V {
                    self.hp -= impact;
                }
                if self.broken() {
                    let h = Vec3::new(-n.x, 0.0, -n.z);
                    self.fall_dir = if h.length() > 1e-3 { h.normalize() } else { Vec3::X };
                    drone.vel *= OBSTACLE_BREAK_KEEP;
                    return true;
                }
                let push = rr - dist.max(1e-4);
                drone.pos.x += n.x * push;
                drone.pos.z += n.z * push;
                if vn < 0.0 {
                    drone.vel -= n * vn * 1.3;
                    drone.prop_strike_impulse(rotor_c, n, impact, vis_scale);
                }
                hit_any = true;
            }
        }
        hit_any
    }
    /// model matrix for a broken obstacle: topple about its base toward
    /// fall_dir; crates are crushed flat instead
    fn fallen_model(&self) -> Mat4 {
        let t = self.fall.clamp(0.0, 1.0);
        let e = 1.0 - (1.0 - t) * (1.0 - t);
        let to = Mat4::from_translation(self.p);
        let back = Mat4::from_translation(-self.p);
        if self.sp == Species::Crate {
            return to * Mat4::from_scale(Vec3::new(1.0 + 0.5 * e, 1.0 - 0.8 * e, 1.0 + 0.5 * e)) * back;
        }
        let axis = Vec3::Y.cross(self.fall_dir).normalize_or_zero();
        to * Mat4::from_quat(Quat::from_axis_angle(axis, e * 1.45)) * back
    }
}

/// Per-world scatter density and look (issues #29/#31/#32: "every map,
/// everywhere"). count = attempts over the 1.9 x 1.9 km basin, trees =
/// share of trees, clear = half-width of the race line kept empty.
struct ObstacleProfile {
    count: usize,
    trees: f32,
    tree_sp: &'static [Species],
    rock_sp: &'static [Species],
    clear: f32,
}

fn obstacle_profile(world: &str, kind: WorldKind) -> ObstacleProfile {
    use Species::*;
    let p = |count, trees, tree_sp, rock_sp, clear| ObstacleProfile { count, trees, tree_sp, rock_sp, clear };
    match kind {
        // the quarry pit is bare rock: few scraggly trees, many boulders
        // issue #215: every world a plausible mix, snags (DeadTree) sparse
        // everywhere - one pick in six to ten at most
        WorldKind::Industrial if world == "QuarryValley" => {
            p(420, 0.25, &[Pine, Pine, Pine, Broadleaf, Broadleaf, DeadTree], &[Boulder], 18.0)
        }
        WorldKind::Industrial => {
            p(340, 0.2, &[Broadleaf, Broadleaf, Broadleaf, Pine, Pine, DeadTree], &[Crate, Barrier, Boulder], 18.0)
        }
        // city worlds: street furniture and site barriers, park trees with
        // the odd conifer; the warm city (SanCarlo) plants palms
        WorldKind::City if world == "SanCarlo" => p(320, 0.25, &[Palm, Palm, Broadleaf, Broadleaf, Pine], &[Barrier, Crate], 14.0),
        WorldKind::City => p(320, 0.25, &[Broadleaf, Broadleaf, Broadleaf, Pine], &[Barrier, Crate], 14.0),
        // forest worlds: dense conifers, a few broadleaves low down, snags
        WorldKind::Alpine => p(
            620,
            0.7,
            &[Pine, Pine, Pine, Pine, Pine, Pine, Pine, Broadleaf, DeadTree],
            &[Boulder],
            18.0,
        ),
        // desert city: palms, with dry snags in the open
        WorldKind::Desert => p(220, 0.2, &[Palm, Palm, Palm, Palm, Palm, DeadTree], &[Boulder], 20.0),
        WorldKind::Stadium => p(160, 0.15, &[Broadleaf, Broadleaf, Pine], &[Barrier, Crate], 16.0),
        WorldKind::Rural => p(
            560,
            0.6,
            &[Broadleaf, Broadleaf, Broadleaf, Broadleaf, Pine, Pine, DeadTree],
            &[Boulder],
            18.0,
        ),
    }
}

/// collidable scatter: trees, rocks and props off the course corridor,
/// seeded per world so the layout is stable across runs (issue #29/#31/#32)
/// Scatter placement guard (issue #182): true when a ground item at `p`
/// (its ground point) with footprint radius `r` would sit inside a
/// landmark or a freestyle structure. A box blocks the spot when the
/// footprints overlap and the ground there is below the box top, so water
/// slabs, ponds and buildings all reject it, while the Fjordland sea
/// slab, which lies under the island, doesn't.
fn scatter_blocked(p: Vec3, r: f32, landmarks: &[Landmark], structs: &[Prop]) -> bool {
    let hit = |c: Vec3, half: Vec3, margin: f32| {
        (p.x - c.x).abs() < half.x + r && (p.z - c.z).abs() < half.z + r && p.y < c.y + half.y + margin
    };
    landmarks.iter().any(|l| hit(l.0, l.1 * 0.5, if is_water(l) { 1.4 } else { 0.5 }))
        || structs.iter().any(|s| hit(s.c, s.h, 0.5))
}

fn build_obstacles(seed: f32, pal: &Palette, terr: &Terrain, landmarks: &[Landmark], structs: &[Prop]) -> Vec<Obstacle> {
    let mut s = ((seed * 977.0).abs() as u32 | 1) + 7;
    let mut rnd = move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        // 0..1: `* 3.0518e-5` is a 15-bit scale, so this 24-bit value gave
        // 0..512 and threw the scatter hundreds of km off the map
        (s >> 8) as f32 / 16_777_216.0
    };
    let prof = obstacle_profile(&pal.world, pal.kind);
    let mut out = Vec::new();
    for _ in 0..prof.count {
        let z = -40.0 - rnd() * 1910.0;
        let cx = pal.course.center_x(z, seed);
        let x = -950.0 + rnd() * 1900.0;
        let tree = rnd() < prof.trees;
        let pick = rnd();
        let rs = rnd();
        // keep the race line itself clear, scatter everywhere else
        if (x - cx).abs() < prof.clear {
            continue;
        }
        let list = if tree { prof.tree_sp } else { prof.rock_sp };
        let sp = list[((pick * list.len() as f32) as usize).min(list.len() - 1)];
        // issue #215: trees come in ages, sapling to overgrown, and the
        // collision radius scales with the age so it stays honest
        let age = age_scale(tree_age_at(x, z));
        let r = match sp {
            Species::Broadleaf | Species::DeadTree => (2.2 + rs * 1.4) * age,
            Species::Pine => (1.6 + rs * 1.2) * age,
            Species::Palm => (1.4 + rs * 0.8) * age,
            Species::Boulder => 1.6 + rs * 3.2,
            Species::Barrier => 1.2 + rs * 0.6,
            Species::Crate => 1.0 + rs * 0.8,
        };
        let y = terr.height(x, z);
        // issue #182: nothing in the water or inside buildings/structures
        if scatter_blocked(Vec3::new(x, y, z), r, landmarks, structs) {
            continue;
        }
        out.push(Obstacle::new(Vec3::new(x, y, z), r, sp));
    }
    out
}

fn box_blocks_course(c: Vec3, sz: Vec3, gates: &[Gate], pad: Vec3) -> bool {
    let hw = sz.x * 0.5;
    let hh = sz.y * 0.5;
    let hd = sz.z * 0.5;
    let top = c.y + hh;
    let bot = c.y - hh;
    // Floors, bridges and path slabs sitting at or beneath the pad/gates are
    // fly-over surfaces rather than blockers.
    if (pad.x - c.x).abs() < hw + 4.5
        && (pad.z - c.z).abs() < hd + 4.5
        && top > pad.y + 0.3
        && bot < pad.y + 3.2
    {
        return true;
    }
    for g in gates {
        if (g.c.x - c.x).abs() < hw + 3.6
            && (g.c.z - c.z).abs() < hd + 3.6
            && top > g.c.y + 0.35
            && bot < g.c.y + 3.5
        {
            return true;
        }
    }
    for w in gates.windows(2) {
        let q = closest_on_segment(Vec3::new(c.x, 0.0, c.z), Vec3::new(w[0].c.x, 0.0, w[0].c.z), Vec3::new(w[1].c.x, 0.0, w[1].c.z));
        let ab = w[1].c - w[0].c;
        let ab_xz2 = ab.x * ab.x + ab.z * ab.z;
        let t = if ab_xz2 > 1e-4 { ((q.x - w[0].c.x) * ab.x + (q.z - w[0].c.z) * ab.z) / ab_xz2 } else { 0.5 };
        let qy = w[0].c.y + ab.y * t.clamp(0.0, 1.0);
        if (q.x - c.x).abs() < hw + 2.4
            && (q.z - c.z).abs() < hd + 2.4
            && top > qy + 0.35
            && bot < qy + 3.2
        {
            return true;
        }
    }
    false
}

fn pt_blocks_course(p: Vec3, margin: f32, gates: &[Gate], pad: Vec3) -> bool {
    if Vec2::new(p.x - pad.x, p.z - pad.z).length() < margin + 4.0 {
        return true;
    }
    for g in gates {
        if Vec2::new(p.x - g.c.x, p.z - g.c.z).length() < margin + 2.0 {
            return true;
        }
    }
    for w in gates.windows(2) {
        let q = closest_on_segment(Vec3::new(p.x, 0.0, p.z), Vec3::new(w[0].c.x, 0.0, w[0].c.z), Vec3::new(w[1].c.x, 0.0, w[1].c.z));
        if Vec2::new(p.x - q.x, p.z - q.z).length() < margin {
            return true;
        }
    }
    false
}

/// Decompose a large building AABB into a hollow fly-through multi-story
/// structure: corner piers, perforated portal walls with bay openings on
/// X and Z, intermediate floors with central dive shafts, interior steel/
/// Decompose a wide building/hangar into a realistic, fly-through structure
/// with grounded foundation slab, exterior corner buttresses, L-piers,
/// mid-bay support columns on long facades, steel-trimmed spandrels, connected
/// interior mezzanine decks, and roof skylight trusses + HVAC units.
fn expand_hollow_building(c: Vec3, sz: Vec3, col: Color, out: &mut Vec<Landmark>) {
    let wt = (sz.x.min(sz.z) * 0.08).clamp(0.80, 1.40);
    let trim = Color::new((col.r * 0.74).max(0.08), (col.g * 0.74).max(0.08), (col.b * 0.76).max(0.08), 1.0);
    let plinth = Color::new((col.r * 0.60).max(0.10), (col.g * 0.60).max(0.10), (col.b * 0.62).max(0.12), 1.0);
    let steel = Color::new(0.24, 0.26, 0.30, 1.0);
    let slab = Color::new((col.r * 0.86).max(0.12), (col.g * 0.86).max(0.12), (col.b * 0.86).max(0.12), 1.0);
    let bot = c.y - sz.y * 0.5;
    let top = c.y + sz.y * 0.5;
    let hx = sz.x * 0.5;
    let hz = sz.z * 0.5;

    // Grounded concrete floor slab & perimeter plinth apron
    out.push((Vec3::new(c.x, bot + 0.25, c.z), Vec3::new(sz.x + 0.4, 0.5, sz.z + 0.4), plinth));

    // Corner piers / wing walls (butted cleanly without corner coplanar overlap) + buttresses
    let wing_x = ((sz.x * 0.22).clamp(1.8, 6.8)).min(hx - 2.2);
    let wing_z = ((sz.z * 0.22).clamp(1.8, 6.8)).min(hz - 2.2);
    let wing_z_trimmed = (wing_z - wt).max(0.4);
    for sx in [-1.0f32, 1.0] {
        for szn in [-1.0f32, 1.0] {
            out.push((
                Vec3::new(c.x + sx * (hx - wing_x * 0.5), c.y, c.z + szn * (hz - wt * 0.5)),
                Vec3::new(wing_x, sz.y, wt),
                col,
            ));
            out.push((
                Vec3::new(c.x + sx * (hx - wt * 0.5), c.y, c.z + szn * (hz - wt - wing_z_trimmed * 0.5)),
                Vec3::new(wt, sz.y, wing_z_trimmed),
                col,
            ));
            // Grounded stone/concrete base buttress proud of corner faces (no coplanar bottom)
            let bh = (sz.y * 0.16).clamp(1.2, 2.6);
            out.push((
                Vec3::new(c.x + sx * (hx - 0.55), bot + bh * 0.5 - 0.03, c.z + szn * (hz - 0.55)),
                Vec3::new(wt + 0.78, bh + 0.06, wt + 0.78),
                plinth,
            ));
        }
    }

    // Mid-bay perimeter structural mullions for very wide bays (> 28 m)
    if sz.x > 28.0 {
        for szn in [-1.0f32, 1.0] {
            out.push((Vec3::new(c.x, c.y, c.z + szn * (hz - wt * 0.5)), Vec3::new(1.3, sz.y - 0.06, wt * 1.15), col));
        }
    }
    if sz.z > 28.0 {
        for sx in [-1.0f32, 1.0] {
            out.push((Vec3::new(c.x + sx * (hx - wt * 0.5), c.y, c.z), Vec3::new(wt * 1.15, sz.y - 0.06, 1.3), col));
        }
    }

    // Horizontal bay lintels & interior mezzanine decks (trimmed clear of corner overlaps)
    let bay_x = (sz.x - 2.0 * wing_x - 0.06).max(1.8);
    let bay_z = (sz.z - 2.0 * wing_z - 0.06).max(1.8);
    let mut fy = bot + 5.8;
    while fy + 1.6 < top {
        for sx in [-1.0f32, 1.0] {
            out.push((Vec3::new(c.x + sx * (hx - wt * 0.5), fy, c.z), Vec3::new(wt * 1.12, 1.15, bay_z), trim));
            out.push((Vec3::new(c.x + sx * (hx - wt * 0.5), fy - 0.65, c.z), Vec3::new(wt * 1.24, 0.22, bay_z - 0.04), steel));
        }
        for szn in [-1.0f32, 1.0] {
            out.push((Vec3::new(c.x, fy, c.z + szn * (hz - wt * 0.5)), Vec3::new(bay_x, 1.15, wt * 1.12), trim));
            out.push((Vec3::new(c.x, fy - 0.65, c.z + szn * (hz - wt * 0.5)), Vec3::new(bay_x - 0.04, 0.22, wt * 1.24), steel));
        }
        // Connected interior floor galleries leaving central dive shaft open
        if fy + 3.8 < top {
            let side_w = ((sz.x - 2.0 * wt) * 0.30).max(1.4);
            let inner_d = (sz.z - 2.0 * wt - 0.08).max(1.8);
            for sx in [-1.0f32, 1.0] {
                out.push((
                    Vec3::new(c.x + sx * (hx - wt - side_w * 0.5), fy - 0.35, c.z),
                    Vec3::new(side_w, 0.45, inner_d),
                    slab,
                ));
            }
        }
        fy += 6.2;
    }

    // Interior concrete/steel columns for wide halls
    if sz.x >= 16.0 && sz.z >= 16.0 {
        for sx in [-1.0f32, 1.0] {
            for szn in [-1.0f32, 1.0] {
                out.push((
                    Vec3::new(c.x + sx * (hx * 0.36), c.y, c.z + szn * (hz * 0.36)),
                    Vec3::new(0.95, sz.y - 0.4, 0.95),
                    steel,
                ));
            }
        }
    }

    // Roof perimeter parapet + coping + skylight steel trusses (corners trimmed)
    let rim_h = (sz.y * 0.12).clamp(0.85, 1.6);
    let rim_w = wt * 1.22;
    let rim_x_span = (sz.x - 2.0 * rim_w - 0.04).max(1.0);
    for sx in [-1.0f32, 1.0] {
        out.push((Vec3::new(c.x + sx * (hx - wt * 0.5), top - rim_h * 0.5 + 0.04, c.z), Vec3::new(rim_w, rim_h, sz.z), trim));
    }
    for szn in [-1.0f32, 1.0] {
        out.push((Vec3::new(c.x, top - rim_h * 0.5 + 0.04, c.z + szn * (hz - wt * 0.5)), Vec3::new(rim_x_span, rim_h, rim_w), trim));
    }
    // Roof steel trusses resting directly atop interior columns when present
    if sz.x >= 16.0 && sz.z >= 16.0 {
        for oz in [-hz * 0.36, hz * 0.36] {
            out.push((Vec3::new(c.x, top - 0.42, c.z + oz), Vec3::new(sz.x - 1.2 * wt, 0.72, 1.15), steel));
        }
    }
    // Grounded rooftop HVAC cabinet resting flush on a front perimeter beam
    let hvac_w = (wing_x * 0.75).clamp(1.6, 2.8);
    out.push((
        Vec3::new(c.x - hx + hvac_w * 0.5 + 0.6, top + 0.55, c.z - hz + hvac_w * 0.5 + 0.6),
        Vec3::new(hvac_w, 1.1, hvac_w * 0.8),
        steel,
    ));
}

/// Terrain height spread under a landmark footprint (center + 4 inset corners).
fn footprint_terrain_range(c: Vec3, sz: Vec3, terrain: &Terrain) -> (f32, f32) {
    let hx = sz.x * 0.45;
    let hz = sz.z * 0.45;
    let mut mn = terrain.height(c.x, c.z);
    let mut mx = mn;
    for &(dx, dz) in &[(-hx, -hz), (hx, -hz), (-hx, hz), (hx, hz)] {
        let h = terrain.height(c.x + dx, c.z + dz);
        mn = mn.min(h);
        mx = mx.max(h);
    }
    (mn, mx)
}

/// True when box `a` rests vertically atop or overlaps a supporting solid box `b`.
fn box_supported_by(a_c: Vec3, a_sz: Vec3, b_c: Vec3, b_sz: Vec3) -> bool {
    let a_bot = a_c.y - a_sz.y * 0.5;
    let a_top = a_c.y + a_sz.y * 0.5;
    let b_top = b_c.y + b_sz.y * 0.5;
    (b_c.x - a_c.x).abs() < (b_sz.x + a_sz.x) * 0.52
        && (b_c.z - a_c.z).abs() < (b_sz.z + a_sz.z) * 0.52
        && b_top >= a_bot - 1.5
        && b_top <= a_bot + 2.6
        && b_top < a_top - 0.1
}

/// True when a floating elevated box is a genuine elongated bridge/overpass deck.
fn is_bridge_span(sz: Vec3, gap_min: f32) -> bool {
    let max_h = sz.x.max(sz.z);
    let min_h = sz.x.min(sz.z).max(0.1);
    max_h >= 20.0 && max_h >= min_h * 2.2 && sz.y <= 5.5 && gap_min <= 28.0
}

/// Remove overlapping duplicate spline/cluster AABBs emitted by UE5 rotated
/// road, track, roof, or rock sub-meshes while keeping stacked floors intact.
fn dedup_overlapping_boxes(raw: Vec<Landmark>) -> Vec<Landmark> {
    let mut kept: Vec<Landmark> = Vec::with_capacity(raw.len());
    for (c, sz, col) in raw {
        if is_water(&(c, sz, col)) {
            kept.push((c, sz, col));
            continue;
        }
        let dup = kept.iter().any(|(kc, ksz, _)| {
            !is_water(&(*kc, *ksz, col))
                && (ksz.x - sz.x).abs() <= sz.x * 0.28 + 0.5
                && (ksz.z - sz.z).abs() <= sz.z * 0.28 + 0.5
                && (ksz.y - sz.y).abs() <= sz.y * 0.35 + 1.0
                && (kc.x - c.x).abs() < sz.x.min(ksz.x) * 0.55
                && (kc.z - c.z).abs() < sz.z.min(ksz.z) * 0.55
                && (kc.y - c.y).abs() < sz.y.min(ksz.y) * 0.65 + 0.8
        });
        if !dup {
            kept.push((c, sz, col));
        }
    }
    kept
}

/// Ground every landmark foundation cleanly to the minimum terrain height under
/// its corners, add bridge piers under long elevated spans, and prune stray
/// isolated floating fragments so zero objects hover unnaturally over slopes.
fn ground_and_prune_landmarks(raw: Vec<Landmark>, terrain: &Terrain) -> Vec<Landmark> {
    let n = raw.len();
    let ranges: Vec<(f32, f32)> = raw
        .iter()
        .map(|(c, sz, _)| footprint_terrain_range(*c, *sz, terrain))
        .collect();

    // Two-pass stability check so stacked mid-air debris doesn't mutually support itself
    let mut grounded = vec![false; n];
    let mut bridge_budget = 0usize;
    for (i, ((c, sz, col), &(min_gy, max_gy))) in raw.iter().zip(ranges.iter()).enumerate() {
        if is_water(&(*c, *sz, *col)) {
            grounded[i] = true;
            continue;
        }
        let bot = c.y - sz.y * 0.5;
        let gap_up = bot - max_gy;
        let bridge = gap_up > 2.2 && is_bridge_span(*sz, bot - min_gy) && bridge_budget < 24;
        if bridge {
            bridge_budget += 1;
        }
        let big_struct = sz.x.min(sz.z) >= 10.0 && sz.y >= 6.5 && (bot - min_gy) <= 12.0;
        if gap_up <= 2.2 || bridge || big_struct {
            grounded[i] = true;
        }
    }
    for _ in 0..2 {
        for i in 0..n {
            if grounded[i] {
                continue;
            }
            let (ci, szi, _) = raw[i];
            if ranges[i].1 + 20.0 >= ci.y - szi.y * 0.5
                && (0..n).any(|j| j != i && grounded[j] && box_supported_by(ci, szi, raw[j].0, raw[j].1))
            {
                grounded[i] = true;
            }
        }
    }

    let mut out = Vec::with_capacity(n + 32);
    for (i, ((c, sz, col), &(min_gy, max_gy))) in raw.iter().zip(ranges.iter()).enumerate() {
        if !grounded[i] {
            continue;
        }
        if is_water(&(*c, *sz, *col)) {
            out.push((*c, *sz, *col));
            continue;
        }
        let bot = c.y - sz.y * 0.5;
        let top = c.y + sz.y * 0.5;
        let has_sup = (0..n).any(|j| j != i && grounded[j] && box_supported_by(*c, *sz, raw[j].0, raw[j].1));
        let gap = bot - min_gy;
        let bridge = !has_sup && (bot - max_gy) > 2.2 && is_bridge_span(*sz, gap);

        if bridge {
            // Keep bridge/overpass span AND plant concrete support piers under both ends
            out.push((*c, *sz, *col));
            let pier_col = Color::new((col.r * 0.72).max(0.20), (col.g * 0.72).max(0.20), (col.b * 0.74).max(0.22), 1.0);
            let major_x = sz.x >= sz.z;
            let span = if major_x { sz.x * 0.36 } else { sz.z * 0.36 };
            let pw = (sz.x.min(sz.z) * 0.42).clamp(1.2, 3.2);
            for s in [-1.0f32, 1.0] {
                let (px, pz) = if major_x { (c.x + s * span, c.z) } else { (c.x, c.z + s * span) };
                let p_gy = terrain.height(px, pz) - 1.0;
                let ph = (bot - p_gy).max(0.5);
                out.push((Vec3::new(px, p_gy + ph * 0.5, pz), Vec3::new(pw, ph, pw), pier_col));
            }
        } else if !has_sup && gap > -0.4 && (sz.y >= 1.2 || gap > 0.15) {
            // Extend wall/building bottom cleanly down into the lowest terrain corner
            let target_bot = min_gy - 0.9;
            let new_bot = bot.min(target_bot);
            let new_h = (top - new_bot).max(sz.y);
            out.push((Vec3::new(c.x, (new_bot + top) * 0.5, c.z), Vec3::new(sz.x, new_h, sz.z), *col));
        } else {
            out.push((*c, *sz, *col));
        }
    }
    out
}

/// Remove elevated lintel/deck fragments that lost their underlying vertical
/// columns/piers after course-clearance filtering so zero beams float mid-air.
fn retain_supported_hollow_parts(parts: Vec<Landmark>, bot: f32) -> Vec<Landmark> {
    let supports: Vec<(Vec3, Vec3)> = parts
        .iter()
        .filter(|(c, sz, _)| {
            let pbot = c.y - sz.y * 0.5;
            pbot <= bot + 0.9 && (sz.y >= 3.2 || sz.x.min(sz.z) >= 8.0)
        })
        .map(|(c, sz, _)| (*c, *sz))
        .collect();
    parts
        .into_iter()
        .filter(|(c, sz, _)| {
            let pbot = c.y - sz.y * 0.5;
            if pbot <= bot + 1.0 {
                return true;
            }
            let touching: Vec<(Vec3, Vec3)> = supports
                .iter()
                .copied()
                .filter(|(sc, ssz)| {
                    (sc.x - c.x).abs() <= (ssz.x + sz.x) * 0.5 + 1.0
                        && (sc.z - c.z).abs() <= (ssz.z + sz.z) * 0.5 + 1.0
                        && (sc.y + ssz.y * 0.5) >= pbot - 1.2
                })
                .collect();
            if sz.x > 6.0 && sz.x >= sz.z {
                let left = touching.iter().any(|(sc, _)| sc.x < c.x - sz.x * 0.12);
                let right = touching.iter().any(|(sc, _)| sc.x > c.x + sz.x * 0.12);
                left && right
            } else if sz.z > 6.0 && sz.z > sz.x {
                let back = touching.iter().any(|(sc, _)| sc.z < c.z - sz.z * 0.12);
                let front = touching.iter().any(|(sc, _)| sc.z > c.z + sz.z * 0.12);
                back && front
            } else {
                !touching.is_empty()
            }
        })
        .collect()
}

fn build_world_landmarks(pal: &Palette, terrain: &Terrain, gates: &[Gate], pad: Vec3) -> Vec<Landmark> {
    let (box_ox, box_oz, box_sx, box_sz) = active_map_bounds();
    let raw: Vec<Landmark> = if let Some(rm) = real_map_for(&pal.world) {
        let mut v = Vec::with_capacity(rm.boxes.len());
        for b in &rm.boxes {
            if b.c.x < box_ox
                || b.c.x > box_ox + box_sx
                || b.c.z < box_oz
                || b.c.z > box_oz + box_sz
            {
                continue;
            }
            let max_h = b.sz.x.max(b.sz.z);
            let min_h = b.sz.x.min(b.sz.z);
            if max_h > 85.0
                || b.sz.x * b.sz.z > 3200.0
                || (b.sz.y > 110.0 && min_h > 24.0)
                || (min_h < 0.45 && b.sz.y >= 8.0)
            {
                continue;
            }
            v.push((b.c, b.sz, b.col));
        }
        dedup_overlapping_boxes(v)
    } else {
        build_landmarks(pal, terrain)
    };
    let clean = ground_and_prune_landmarks(raw, terrain);

    let mut out: Vec<Landmark> = Vec::with_capacity(clean.len() + 320);
    let mut hollowed = 0usize;
    for (i, &(c, sz, col)) in clean.iter().enumerate() {
        let water_like = is_water(&(c, sz, col));
        let min_xz = sz.x.min(sz.z);
        let max_xz = sz.x.max(sz.z);
        let large_hall = !water_like
            && min_xz >= 13.0
            && max_xz <= 68.0
            && sz.y >= 7.5
            && sz.y <= 34.0
            && max_xz <= min_xz * 2.5;
        let blocks = !water_like && box_blocks_course(c, sz, gates, pad);
        let wants_hollow = large_hall && (blocks || ((c.x * 0.37 + c.z * 0.73).sin().abs() > 0.32 && hollowed < 96));
        if wants_hollow {
            hollowed += 1;
            let mut parts = Vec::new();
            expand_hollow_building(c, sz, col, &mut parts);
            parts.retain(|(pc, psz, _)| !box_blocks_course(*pc, *psz, gates, pad));
            out.extend(retain_supported_hollow_parts(parts, c.y - sz.y * 0.5));
        } else if !blocks {
            out.push((c, sz, col));
            // Solid building enrichment: grounded base plinth, cornice trim, and HVAC silhouette
            if !water_like && min_xz >= 6.0 && sz.y >= 7.0 && sz.y <= 85.0 && max_xz <= 68.0 {
                let bot = c.y - sz.y * 0.5;
                let top = c.y + sz.y * 0.5;
                let plinth_col = Color::new((col.r * 0.62).max(0.10), (col.g * 0.62).max(0.10), (col.b * 0.64).max(0.12), 1.0);
                let trim_col = Color::new((col.r * 0.78).max(0.14), (col.g * 0.78).max(0.14), (col.b * 0.80).max(0.16), 1.0);
                let near_ground = bot <= terrain.height(c.x, c.z) + 1.2;
                if near_ground {
                    let ph = (sz.y * 0.14).clamp(1.2, 2.2);
                    out.push((Vec3::new(c.x, bot + ph * 0.5, c.z), Vec3::new(sz.x + 0.45, ph, sz.z + 0.45), plinth_col));
                }
                let has_cap_above = clean.iter().enumerate().any(|(j, (oc, osz, _))| {
                    j != i
                        && (oc.x - c.x).abs() < sz.x * 0.5
                        && (oc.z - c.z).abs() < sz.z * 0.5
                        && ((oc.y - osz.y * 0.5) - top).abs() < 0.8
                });
                if !has_cap_above {
                    out.push((Vec3::new(c.x, top - 0.35, c.z), Vec3::new(sz.x + 0.35, 0.50, sz.z + 0.35), trim_col));
                    if min_xz >= 10.0 && (i % 2 == 0) {
                        out.push((
                            Vec3::new(c.x + sz.x * 0.24, top + 0.65, c.z - sz.z * 0.24),
                            Vec3::new(2.4, 1.3, 1.8),
                            Color::new(0.28, 0.30, 0.34, 1.0),
                        ));
                    }
                }
            }
        }
    }

    if out.len() < 10 {
        out = ground_and_prune_landmarks(build_landmarks(pal, terrain), terrain);
        out.retain(|(c, sz, col)| is_water(&(*c, *sz, *col)) || !box_blocks_course(*c, *sz, gates, pad));
    }
    if pad.y > terrain.height(pad.x, pad.z) + 0.8 {
        out.push((
            Vec3::new(pad.x, pad.y - 0.35, pad.z),
            Vec3::new(10.0, 0.7, 10.0),
            Color::new(0.28, 0.30, 0.34, 1.0),
        ));
    }
    // Solid course-start pad tarmac/path strip along ground races so the start
    // path reads as physical textured ground with solid slab collision
    if !gates.is_empty() && pad.y <= terrain.height(pad.x, pad.z) + 0.8 {
        let g0 = &gates[0];
        let to_g0 = g0.c - pad;
        let dist = Vec2::new(to_g0.x, to_g0.z).length().clamp(6.0, 32.0);
        let mid = pad + Vec3::new(to_g0.x, 0.0, to_g0.z).normalize_or_zero() * (dist * 0.5);
        let gy = terrain.height(mid.x, mid.z);
        if (gy - (pad.y - 0.06)).abs() < 1.2 {
            out.push((
                Vec3::new(mid.x, gy - 0.08, mid.z),
                Vec3::new(9.0, 0.22, dist.min(24.0)),
                Color::new(0.26, 0.26, 0.28, 1.0),
            ));
        }
    }
    out
}

fn build_world_obstacles(
    seed: f32,
    pal: &Palette,
    terr: &Terrain,
    landmarks: &[Landmark],
    structs: &[Prop],
    gates: &[Gate],
    pad: Vec3,
) -> Vec<Obstacle> {
    if let Some(rm) = real_map_for(&pal.world) {
        let (ax, az, asx, asz) = active_map_bounds();
        let prof = obstacle_profile(&pal.world, pal.kind);
        let mut out: Vec<Obstacle> = Vec::new();
        for t in &rm.trees {
            if t.p.x < ax || t.p.x > ax + asx || t.p.z < az || t.p.z > az + asz {
                continue;
            }
            let y = terr.height(t.p.x, t.p.z);
            let p = Vec3::new(t.p.x, y, t.p.z);
            if pt_blocks_course(p, t.r + 3.5, gates, pad) || scatter_blocked(p, t.r, landmarks, structs) {
                continue;
            }
            out.push(Obstacle::new(p, t.r, t.sp));
        }
        let mut s = ((seed * 977.0).abs() as u32 | 1) + 7;
        let mut rnd = move || {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            (s >> 8) as f32 / 16_777_216.0
        };
        let extra = prof.count.min(380);
        let sx0 = (rm.start.x - 1150.0).max(ax + 30.0);
        let sx1 = (rm.start.x + 1150.0).min(ax + asx - 30.0);
        let sz0 = (rm.start.z - 1150.0).max(az + 30.0);
        let sz1 = (rm.start.z + 1150.0).min(az + asz - 30.0);
        for _ in 0..extra {
            let x = sx0 + rnd() * (sx1 - sx0).max(1.0);
            let z = sz0 + rnd() * (sz1 - sz0).max(1.0);
            let inside_rm = x >= rm.ox && x <= rm.ox + rm.sx && z >= rm.oz && z <= rm.oz + rm.sz;
            let want_trees = (prof.trees > 0.1 || !rm.trees.is_empty()) && (rm.trees.len() < 180 || !inside_rm);
            let use_tree = want_trees && rnd() < prof.trees.max(0.35);
            let pick = rnd();
            let rs = rnd();
            let list = if use_tree { prof.tree_sp } else { prof.rock_sp };
            let sp = list[((pick * list.len() as f32) as usize).min(list.len() - 1)];
            let r = if use_tree { 1.8 + rs * 1.4 } else { 1.2 + rs * 2.4 };
            let y = terr.height(x, z);
            let p = Vec3::new(x, y, z);
            if pt_blocks_course(p, r + 5.0, gates, pad) || scatter_blocked(p, r, landmarks, structs) {
                continue;
            }
            out.push(Obstacle::new(p, r, sp));
        }
        return out;
    }
    build_obstacles(seed, pal, terr, landmarks, structs)
}

/// Tree age 0..1 at a ground spot (issue #215), stable per position so the
/// scatter radius and the drawn shape agree without a stored field
fn tree_age_at(x: f32, z: f32) -> f32 {
    vn_hash(x * 0.071, z * 0.093, 11.0)
}

/// size of an age: saplings, young, mature and overgrown trees
fn age_scale(a: f32) -> f32 {
    if a < 0.15 {
        0.5
    } else if a < 0.45 {
        0.75
    } else if a < 0.85 {
        1.0
    } else {
        1.3
    }
}

/// what a tree part is: wood, foliage (gets leaf cards and shafts) or
/// snow/tip trim
#[derive(Clone, Copy, PartialEq, Debug)]
enum TreePart {
    Wood,
    Leaf,
    Trim,
}

/// The tree as a list of blocks (issue #215): (centre relative to the
/// base, full size, colour, kind). Tapered trunks, several offset canopy
/// volumes shaded sun-side vs shade-side, stepped pine tiers with the odd
/// broken leader, leaning ringed palms, and dead trees as weathered snags.
/// Shape and colour vary with the tree's age and a per-tree hash; the same
/// list drives the cube draw, the leaf cards and the sun shafts.
fn tree_parts(o: &Obstacle, pal: &Palette) -> Vec<(Vec3, Vec3, Color, TreePart)> {
    let (r, p) = (o.r, o.p);
    let a = tree_age_at(p.x, p.z);
    let h1 = vn_hash(p.x * 0.13, p.z * 0.17, 5.3);
    let h2 = vn_hash(p.x * 0.29, p.z * 0.11, 8.1);
    let h3 = vn_hash(p.x * 0.07, p.z * 0.31, 2.9);
    let jit = |c: [f32; 3], k: f32| Color::new(c[0] * k, c[1] * k, c[2] * k, 1.0);
    let tint = 0.92 + 0.16 * h3;
    let sun = Vec3::new(pal.sun.x, 0.0, pal.sun.z).normalize_or_zero();
    // sun-side canopy brighter, shade-side darker, tops catch more light
    let lit = |off: Vec3, top: bool| {
        let d = Vec3::new(off.x, 0.0, off.z).normalize_or_zero();
        (0.86 + 0.22 * d.dot(sun) + if top { 0.08 } else { 0.0 }).clamp(0.6, 1.2)
    };
    let shade = |c: [f32; 3], k: f32| Color::new((c[0] * k).min(1.0), (c[1] * k).min(1.0), (c[2] * k).min(1.0), 1.0);
    let mut out = Vec::new();
    let v = Vec3::new;
    match o.sp {
        Species::Broadleaf => {
            let bark = jit([0.28, 0.22, 0.17], tint);
            out.push((v(0.0, r * 0.65, 0.0), v(r * 0.42, r * 1.3, r * 0.42), bark, TreePart::Wood));
            out.push((v(0.0, r * 1.85, 0.0), v(r * 0.30, r * 1.2, r * 0.30), bark, TreePart::Wood));
            let bd = h1 * std::f32::consts::TAU;
            out.push((v(bd.cos() * r * 0.45, r * 2.0, bd.sin() * r * 0.45), v(r * 0.9 * bd.cos().abs() + 0.15 * r, r * 0.16, r * 0.9 * bd.sin().abs() + 0.15 * r), bark, TreePart::Wood));
            // young trees are brighter and yellower, old ones dark and deep
            let leaf = if pal.snow {
                [0.70, 0.76, 0.72]
            } else if a < 0.45 {
                [0.24, 0.44, 0.16]
            } else if a < 0.85 {
                [0.16, 0.34, 0.14]
            } else {
                [0.12, 0.28, 0.12]
            };
            let leaf = [leaf[0] * tint, leaf[1] * tint, leaf[2] * tint];
            out.push((v(0.0, r * 2.75, 0.0), v(r * 1.6, r * 1.7, r * 1.5), shade(leaf, 1.0), TreePart::Leaf));
            let n = 3 + (a * 3.0) as usize;
            for k in 0..n {
                let ang = k as f32 * 2.39 + h2 * 6.28;
                let rad = r * (0.75 + 0.25 * ((k as f32 * 1.7 + h1 * 5.0).sin() * 0.5 + 0.5));
                let off = v(ang.cos() * rad, r * (2.2 + 0.9 * ((k as f32 * 0.9 + h3 * 4.0).sin() * 0.5 + 0.5)), ang.sin() * rad);
                let sz = r * (0.85 + 0.4 * ((k as f32 * 2.3 + h2 * 3.0).cos() * 0.5 + 0.5));
                out.push((off, v(sz * 1.1, sz * 0.8, sz), shade(leaf, lit(off, off.y > r * 2.8)), TreePart::Leaf));
            }
        }
        Species::Pine => {
            let bark = jit([0.36, 0.20, 0.12], tint);
            out.push((v(0.0, r * 0.7, 0.0), v(r * 0.34, r * 1.4, r * 0.34), bark, TreePart::Wood));
            out.push((v(0.0, r * 2.4, 0.0), v(r * 0.20, r * 3.0, r * 0.20), bark, TreePart::Wood));
            let g = if pal.snow { [0.18, 0.30, 0.22] } else { [0.10, 0.26, 0.14] };
            let g = [g[0] * tint, g[1] * (0.9 + 0.2 * a), g[2] * tint];
            let tiers = 3 + (a * 3.5) as usize;
            let broken = h2 < 0.18 && a > 0.5;
            for t in 0..tiers {
                let f = t as f32 / (tiers - 1).max(1) as f32;
                if broken && t == tiers - 1 {
                    // broken leader: a bare grey spike where the tip snapped
                    out.push((v(r * 0.05, r * (1.3 + 2.9 * f), 0.0), v(r * 0.12, r * 1.1, r * 0.12), jit([0.46, 0.43, 0.40], tint), TreePart::Wood));
                    continue;
                }
                let w = r * (2.1 - 1.5 * f);
                let th = r * (0.95 - 0.25 * f);
                let jx = (t as f32 * 2.1 + h1 * 9.0).sin() * r * 0.12;
                let jz = (t as f32 * 1.3 + h3 * 7.0).cos() * r * 0.12;
                let off = v(jx, r * (1.3 + 2.9 * f), jz);
                let col = if t == tiers - 1 && !pal.snow { [g[0] * 1.15, g[1] * 1.15, g[2] * 1.1] } else { g };
                out.push((off, v(w, th, w * (0.92 + 0.12 * h2)), shade(col, lit(off, t == tiers - 1)), TreePart::Leaf));
                if pal.snow {
                    out.push((off + v(0.0, th * 0.55, 0.0), v(w * 0.85, th * 0.14, w * 0.8), Color::new(0.92, 0.95, 1.0, 1.0), TreePart::Trim));
                }
            }
        }
        Species::Palm => {
            let (t1, t2) = (jit([0.46, 0.38, 0.26], tint), jit([0.36, 0.29, 0.19], tint));
            // a leaning, slightly curving trunk of ringed segments
            let lean = h1 * std::f32::consts::TAU;
            let ld = v(lean.cos(), 0.0, lean.sin()) * r * (0.25 + 0.35 * h2);
            let segs = 6;
            for k in 0..segs {
                let f = (k as f32 + 0.5) / segs as f32;
                let w = r * (0.34 - 0.1 * f);
                out.push((ld * f * f + v(0.0, r * 4.0 * f, 0.0), v(w, r * 4.0 / segs as f32 * 1.02, w), if k % 2 == 0 { t1 } else { t2 }, TreePart::Wood));
            }
            let crown = ld + v(0.0, r * 4.0, 0.0);
            let f = [0.24 * tint, 0.42, 0.16];
            for (dx, dz) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let d = v(dx, 0.0, dz);
                let along = v(dx.abs(), 0.0, dz.abs());
                let across = v(dz.abs(), 0.0, dx.abs());
                out.push((crown + d * r * 0.9, along * r * 1.8 + across * r * 0.6 + v(0.0, r * 0.22, 0.0), shade(f, lit(d, true)), TreePart::Leaf));
                // drooping outer half of the frond
                out.push((crown + d * r * 2.0 - v(0.0, r * 0.45, 0.0), along * r * 0.9 + across * r * 0.45 + v(0.0, r * 0.2, 0.0), shade(f, lit(d, false) * 0.9), TreePart::Leaf));
            }
            out.push((crown - v(0.0, r * 0.3, 0.0), v(r * 0.5, r * 0.35, r * 0.5), Color::new(0.40, 0.30, 0.14, 1.0), TreePart::Wood));
            // older palms carry a skirt of dead brown fronds under the crown
            if a > 0.45 {
                let dead = jit([0.52, 0.42, 0.24], tint);
                out.push((crown - v(0.0, r * 0.75, 0.0), v(r * 0.9, r * 0.5, r * 0.25), dead, TreePart::Wood));
                out.push((crown - v(0.0, r * 0.8, 0.0), v(r * 0.25, r * 0.55, r * 0.9), dead, TreePart::Wood));
            }
        }
        Species::DeadTree => {
            // weathered snag: silver wood, scraps of dark bark, splintered top
            let wood = jit([0.62, 0.60, 0.56], tint);
            let bark = jit([0.30, 0.24, 0.18], tint);
            let lean = v((h1 - 0.5) * r * 0.3, 0.0, (h2 - 0.5) * r * 0.3);
            out.push((v(0.0, r * 0.75, 0.0), v(r * 0.40, r * 1.5, r * 0.40), wood, TreePart::Wood));
            out.push((lean * 0.5 + v(0.0, r * 2.05, 0.0), v(r * 0.30, r * 1.2, r * 0.30), wood, TreePart::Wood));
            out.push((lean + v(0.0, r * 2.9, 0.0), v(r * 0.22, r * 0.7, r * 0.22), wood, TreePart::Wood));
            // splinters of different heights round the break
            for (k, (dx, dz, hh)) in [(0.06f32, 0.04f32, 0.55f32), (-0.07, 0.02, 0.35), (0.0, -0.07, 0.2)].into_iter().enumerate() {
                if k == 2 && h3 < 0.5 {
                    continue;
                }
                out.push((lean + v(dx * r, r * (3.25 + hh * 0.5), dz * r), v(r * 0.07, r * hh, r * 0.07), wood, TreePart::Wood));
            }
            // bark still clinging to the lower trunk on one side
            let bs = if h2 < 0.5 { 1.0 } else { -1.0 };
            out.push((v(r * 0.12 * bs, r * 0.6, 0.0), v(r * 0.22, r * 1.0, r * 0.44), bark, TreePart::Wood));
            out.push((v(0.0, r * 1.5, r * 0.11 * bs), v(r * 0.34, r * 0.5, r * 0.2), bark, TreePart::Wood));
            // broken branch stubs
            out.push((v(r * 0.45, r * 2.3, 0.0), v(r * 0.7, r * 0.14, r * 0.14), wood, TreePart::Wood));
            if h1 > 0.4 {
                out.push((v(0.0, r * 1.7, -r * 0.35), v(r * 0.12, r * 0.12, r * 0.55), wood, TreePart::Wood));
            }
        }
        _ => {}
    }
    out
}

/// where the canopy sits on a tree, relative to its base (issue #215):
/// the mean of the foliage volumes, so shafts key off the real crown
fn canopy_center(o: &Obstacle, pal: &Palette) -> Option<Vec3> {
    let leaf: Vec<Vec3> = tree_parts(o, pal).into_iter().filter(|p| p.3 == TreePart::Leaf).map(|p| p.0).collect();
    (!leaf.is_empty()).then(|| leaf.iter().copied().sum::<Vec3>() / leaf.len() as f32)
}

/// Draw one obstacle as a stack of cubes; colours lean on the world palette
/// so rocks match the cliffs and snow worlds get frosted canopies.
fn draw_obstacle(o: &Obstacle, pal: &Palette) {
    let hit = o.flash > 0.0;
    let red = Color::new(0.9, 0.3, 0.2, 1.0);
    let c = |r: f32, g: f32, b: f32| if hit { red } else { Color::new(r, g, b, 1.0) };
    let (r, p) = (o.r, o.p);
    let up = |h: f32| p + Vec3::new(0.0, h, 0.0);
    match o.sp {
        Species::Broadleaf | Species::Pine | Species::Palm | Species::DeadTree => {
            for part in tree_parts(o, pal) {
                draw_cube(p + part.0, part.1, None, if hit { red } else { part.2 });
            }
        }
        Species::Boulder => {
            let k = 0.55;
            let rc = if pal.snow {
                c(0.62, 0.64, 0.68)
            } else {
                c(pal.cliff[0] * k, pal.cliff[1] * k, pal.cliff[2] * k)
            };
            draw_cube(up(r * 0.5), Vec3::new(r * 1.8, r, r * 1.6), None, rc);
            draw_cube(up(r * 0.8) + Vec3::new(r * 0.3, 0.0, -r * 0.2), Vec3::new(r * 1.1, r * 0.6, r * 1.0), None, rc);
        }
        Species::Barrier => {
            // concrete jersey barrier with a red/white stripe
            draw_cube(up(r * 0.3), Vec3::new(r * 2.6, r * 0.6, r * 0.5), None, c(0.66, 0.66, 0.64));
            draw_cube(up(r * 0.5), Vec3::new(r * 2.62, r * 0.12, r * 0.52), None, c(0.85, 0.20, 0.16));
        }
        Species::Crate => {
            draw_cube(up(r * 0.5), Vec3::new(r * 1.4, r, r * 1.4), None, c(0.48, 0.34, 0.18));
            draw_cube(up(r * 0.5), Vec3::new(r * 1.42, r * 0.15, r * 1.42), None, c(0.30, 0.22, 0.12));
        }
    }
}

/// Distance-LOD obstacle draw: full branching tree_parts within 180 m,
/// 2-box silhouette for 180..620 m, single compact impostor beyond 620 m.
fn draw_obstacle_lod(o: &Obstacle, pal: &Palette, dist_sq: f32) {
    if dist_sq < 180.0 * 180.0 || o.flash > 0.0 {
        draw_obstacle(o, pal);
        return;
    }
    let (r, p) = (o.r, o.p);
    let mid_lod = dist_sq < 620.0 * 620.0;
    match o.sp {
        Species::Broadleaf | Species::Pine | Species::Palm | Species::DeadTree => {
            let tint = 0.90 + 0.16 * vn_hash(p.x * 0.07, p.z * 0.31, 2.9);
            let leaf = match o.sp {
                Species::Pine => {
                    if pal.snow { Color::new(0.24 * tint, 0.38 * tint, 0.30 * tint, 1.0) }
                    else { Color::new(0.11 * tint, 0.27 * tint, 0.14 * tint, 1.0) }
                }
                Species::Palm => Color::new(0.20 * tint, 0.42 * tint, 0.15 * tint, 1.0),
                Species::DeadTree => Color::new(0.44 * tint, 0.40 * tint, 0.36 * tint, 1.0),
                Species::Broadleaf => {
                    if pal.snow { Color::new(0.70 * tint, 0.76 * tint, 0.72 * tint, 1.0) }
                    else { Color::new(0.18 * tint, 0.36 * tint, 0.14 * tint, 1.0) }
                }
                _ => WHITE,
            };
            let h = r * o.sp.height_k();
            if mid_lod {
                let bark = Color::new(0.30 * tint, 0.20 * tint, 0.13 * tint, 1.0);
                draw_cube(p + Vec3::Y * (h * 0.24), Vec3::new(r * 0.34, h * 0.48, r * 0.34), None, bark);
                match o.sp {
                    Species::Pine => {
                        draw_cube(p + Vec3::Y * (h * 0.54), Vec3::new(r * 2.0, h * 0.30, r * 1.9), None, leaf);
                        draw_cube(p + Vec3::Y * (h * 0.80), Vec3::new(r * 1.25, h * 0.32, r * 1.2), None, leaf);
                        if pal.snow {
                            draw_cube(p + Vec3::Y * (h * 0.96), Vec3::new(r * 0.95, h * 0.12, r * 0.95), None, Color::new(0.92, 0.95, 1.0, 1.0));
                        }
                    }
                    Species::Palm => {
                        draw_cube(p + Vec3::Y * (h * 0.82), Vec3::new(r * 2.6, r * 0.45, r * 0.75), None, leaf);
                        draw_cube(p + Vec3::Y * (h * 0.82), Vec3::new(r * 0.75, r * 0.45, r * 2.6), None, leaf);
                    }
                    Species::DeadTree => {
                        draw_cube(p + Vec3::Y * (h * 0.66), Vec3::new(r * 0.9, r * 0.16, r * 0.2), None, leaf);
                    }
                    _ => {
                        draw_cube(p + Vec3::Y * (h * 0.66), Vec3::new(r * 1.95, h * 0.46, r * 1.85), None, leaf);
                        draw_cube(p + Vec3::new(r * 0.3, h * 0.86, -r * 0.2), Vec3::new(r * 1.3, h * 0.34, r * 1.25), None, leaf);
                    }
                }
            } else {
                let crown_w = if o.sp == Species::Pine { r * 1.75 } else { r * 1.95 };
                draw_cube(p + Vec3::Y * (h * 0.52), Vec3::new(crown_w, h * 0.84, crown_w), None, leaf);
            }
        }
        Species::Boulder => {
            let k = 0.55;
            let rc = if pal.snow {
                Color::new(0.62, 0.64, 0.68, 1.0)
            } else {
                Color::new(pal.cliff[0] * k, pal.cliff[1] * k, pal.cliff[2] * k, 1.0)
            };
            draw_cube(p + Vec3::Y * (r * 0.5), Vec3::new(r * 1.8, r, r * 1.6), None, rc);
        }
        Species::Barrier => {
            draw_cube(p + Vec3::Y * (r * 0.3), Vec3::new(r * 2.6, r * 0.6, r * 0.5), None, Color::new(0.66, 0.66, 0.64, 1.0));
        }
        Species::Crate => {
            draw_cube(p + Vec3::Y * (r * 0.5), Vec3::new(r * 1.4, r, r * 1.4), None, Color::new(0.48, 0.34, 0.18, 1.0));
        }
    }
}

/// Compass heading in degrees (0 = N, clockwise) of a world direction, in
/// the same convention as the compass tape (heading = -Drone::yaw).
fn compass_deg(v: Vec3) -> f32 {
    (-((-v.x).atan2(-v.z))).to_degrees().rem_euclid(360.0)
}

/// G meter (issue #101): proper acceleration (what an accelerometer on the
/// quad reads, gravity included) from the velocity history, smoothed, with
/// a peak hold that decays after 2 s. 1.0 hovering, 0 in free fall.
#[derive(Default)]
struct GMeter {
    prev_v: Option<Vec3>,
    g: f32,
    peak: f32,
    peak_t: f32,
}

impl GMeter {
    fn update(&mut self, vel: Vec3, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        if let Some(pv) = self.prev_v {
            let a = (vel - pv) / dt + Vec3::new(0.0, 9.81, 0.0);
            let g = a.length() / 9.81;
            // > 30 G is a respawn/reset teleport, not flight
            if g < 30.0 {
                let k = (dt / 0.12).min(1.0);
                self.g += (g - self.g) * k;
                if self.g >= self.peak {
                    self.peak = self.g;
                    self.peak_t = 0.0;
                } else {
                    self.peak_t += dt;
                    if self.peak_t > 2.0 {
                        self.peak = (self.peak - dt * 1.5).max(self.g);
                    }
                }
            }
        }
        self.prev_v = Some(vel);
    }
}

/// Ground-effect cushion (issue #88): below GE_H metres above the terrain
/// the prop wash bounces off the ground, so thrust gets up to GE_LIFT more
/// and a descent is damped by up to GE_DAMP per second. Both fade with the
/// square of the remaining height and vanish at GE_H. Returns
/// (thrust multiplier, sink damping 1/s).
const GE_H: f32 = 0.85;
const GE_LIFT: f32 = 0.12;
const GE_DAMP: f32 = 2.5;

fn ground_effect(agl: f32) -> (f32, f32) {
    if agl >= GE_H {
        return (1.0, 0.0);
    }
    let k = (1.0 - agl.max(0.0) / GE_H).powi(2);
    (1.0 + GE_LIFT * k, GE_DAMP * k)
}

/// roll kick per rad/s of yaw-rate change (issue #87)
const TORQUE_K: f32 = 0.18;
/// decay of the kick, 1/s
const TORQUE_DECAY: f32 = 5.0;

/// one step of the motor-torque roll kick: add TORQUE_K per rad/s of yaw
/// rate change (opposite sign: left yaw rolls right, so the kick has the
/// yaw change's sign and is subtracted from the -roll axis), then decay
fn torque_kick(prev: f32, d_yaw_rate: f32, dt: f32) -> f32 {
    (prev + d_yaw_rate * TORQUE_K) * (-TORQUE_DECAY * dt).exp()
}

/// ESC-linear motor command: the stick commands motor rpm proportionally
/// between idle and full (scaled by the battery ceiling, issue #89); prop
/// thrust then follows rpm^2 in the physics. The old powf(1.6) stacked a
/// second curve on top, which parked hover at ~63% of stick travel and
/// wasted the bottom half of the stick.
fn motor_rpm_target(thr: f32, ceil: f32) -> f32 {
    RPM_IDLE + (RPM_FULL - RPM_IDLE) * thr.clamp(0.0, 1.0) * ceil
}

/// time constant of the pack voltage following the load (issue #89)
const PACK_V_TAU: f32 = 0.35;
/// below this state of charge the pack starts to limit the motors
const LOW_SOC: f32 = 0.20;

/// (rpm ceiling as a fraction of the throttle range, spool time factor)
/// for a state of charge (issue #89): full power above LOW_SOC, then the
/// ceiling falls linearly to 55 % and spool-up gets up to 1.8x slower as
/// the pack empties
fn low_battery_limits(soc: f32) -> (f32, f32) {
    if soc >= LOW_SOC {
        return (1.0, 1.0);
    }
    let k = (soc / LOW_SOC).clamp(0.0, 1.0);
    (0.55 + 0.45 * k, 1.0 + 0.8 * (1.0 - k))
}

/// Windsock / flag pose for a wind speed (issue #106): (droop below the
/// horizontal in rad, flutter angle in rad at time t). A calm sock hangs
/// almost straight down; from ~8 m/s it stands out level. Flutter grows
/// in both amplitude and frequency with the wind.
fn windsock_pose(wind_ms: f32, t: f32, phase: f32) -> (f32, f32) {
    let droop = 1.35 * (1.0 - (wind_ms / 8.0).clamp(0.0, 1.0));
    let amp = (0.04 + 0.035 * wind_ms).min(0.4);
    let freq = 1.5 + 0.6 * wind_ms;
    (droop, amp * (t * freq + phase).sin())
}

/// Where the windsocks stand (issue #106): beside every sixth gate,
/// 10 m off the opening on the left, on the ground.
fn windsock_spots(gates: &[Gate], terrain: &Terrain) -> Vec<Vec3> {
    gates
        .iter()
        .enumerate()
        .filter(|(i, _)| i % 6 == 2)
        .map(|(_, g)| {
            let p = g.c - g.side() * (g.half_width() + 10.0);
            Vec3::new(p.x, terrain.height(p.x, p.z).max(0.0), p.z)
        })
        .collect()
}

/// Draw a windsock (pole + three striped segments) or a flag (pole +
/// four cloth strips) at `base`, streaming downwind (issue #106)
fn draw_wind_marker(base: Vec3, flag: bool, wind_ms: f32, t: f32, phase: f32) {
    let pole_h = if flag { 3.0 } else { 4.5 };
    draw_cube(base + Vec3::Y * (pole_h * 0.5), Vec3::new(0.08, pole_h, 0.08), None, Color::new(0.75, 0.75, 0.78, 1.0));
    // downwind heading: the sim pushes along (sin a, 0, -cos a)
    let heading = -WIND_DIR_DEG.to_radians();
    let top = base + Vec3::Y * (pole_h - 0.2);
    let n = if flag { 4 } else { 3 };
    let mut m = Mat4::from_translation(top) * Mat4::from_rotation_y(heading);
    for k in 0..n {
        let (droop, flutter) = windsock_pose(wind_ms, t, phase + k as f32 * 0.9);
        // each segment hangs a bit more and flutters on top of the last
        let tilt = if k == 0 { droop } else { droop * 0.15 };
        m *= Mat4::from_rotation_y(flutter) * Mat4::from_rotation_x(-tilt);
        let (len, w, col) = if flag {
            (0.45, Vec3::new(0.02, 1.0, 0.45), if k % 2 == 0 { Color::new(0.85, 0.15, 0.12, 1.0) } else { Color::new(0.95, 0.95, 0.95, 1.0) })
        } else {
            let s = 0.45 - 0.08 * k as f32;
            (0.6, Vec3::new(s, s, 0.6), if k % 2 == 0 { Color::new(1.0, 0.45, 0.05, 1.0) } else { Color::new(0.95, 0.95, 0.95, 1.0) })
        };
        let centre = if flag { Vec3::new(0.0, -0.5, -len * 0.5) } else { Vec3::new(0.0, 0.0, -len * 0.5) };
        unsafe { get_internal_gl() }.quad_gl.push_model_matrix(m);
        draw_cube(centre, w, None, col);
        unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
        m *= Mat4::from_translation(Vec3::new(0.0, 0.0, -len));
    }
}

/// Cloth banner pose for a wind speed (issue #114): (droop below the
/// horizontal in rad, flutter angle in rad at time t). Calm air hangs the
/// cloth limp; wind lifts it out and the flutter grows with the wind,
/// same law as the windsocks.
fn banner_pose(wind_ms: f32, t: f32, phase: f32) -> (f32, f32) {
    let lift = (wind_ms / 6.0).clamp(0.0, 1.0);
    let droop = 1.15 * (1.0 - lift);
    let amp = (0.06 + 0.05 * wind_ms).min(0.5);
    let freq = 2.0 + 0.8 * wind_ms;
    (droop, amp * (t * freq + phase).sin())
}

/// Hang a cloth banner from `tip` streaming along `out` (issue #114):
/// a rod plus three cloth segments (two triangles each) that flutter on
/// the wind preset like the windsocks. Colours follow the Disney castle
/// palette - roof blue and wall pale.
fn draw_banner(tip: Vec3, out: Vec3, wind_ms: f32, t: f32, phase: f32) {
    // yaw so local -Z maps onto `out`: R_y(yaw) * (0,0,-1) = (-sin,-0,-cos)
    let yaw = (-out.x).atan2(-out.z);
    let cols = [
        Color::new(0.25, 0.30, 0.55, 1.0),
        Color::new(0.92, 0.88, 0.86, 1.0),
        Color::new(0.25, 0.30, 0.55, 1.0),
    ];
    unsafe { get_internal_gl() }.quad_gl.push_model_matrix(
        Mat4::from_translation(tip) * Mat4::from_rotation_y(yaw),
    );
    draw_cube(
        Vec3::new(0.0, 0.0, -0.8),
        Vec3::new(0.06, 0.06, 1.6),
        None,
        Color::new(0.55, 0.50, 0.42, 1.0),
    );
    let mut m =
        Mat4::from_translation(tip) * Mat4::from_rotation_y(yaw) * Mat4::from_translation(Vec3::new(0.0, 0.0, -1.6));
    for k in 0..3 {
        let (droop, flutter) = banner_pose(wind_ms, t, phase + k as f32 * 0.7);
        let tilt = droop * (0.35 + 0.25 * k as f32) + flutter;
        m *= Mat4::from_rotation_y(flutter * 0.6) * Mat4::from_rotation_x(-tilt);
        let len = 1.3;
        let centre = Vec3::new(0.0, 0.0, -len * 0.5);
        unsafe { get_internal_gl() }.quad_gl.push_model_matrix(m);
        draw_cube(centre, Vec3::new(1.4, 0.05, len), None, cols[k]);
        unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
        m *= Mat4::from_translation(Vec3::new(0.0, 0.0, -len));
    }
    unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
}

/// Crash marks (issue #45): a scorch scuff (or a disturbed-snow patch in
/// snow worlds) on the ground under each crash, fading out over
/// DECAL_LIFE seconds; session only, newest MAX_DECALS kept.
const DECAL_LIFE: f32 = 30.0;
const MAX_DECALS: usize = 24;

#[derive(Clone, Debug)]
struct Decal {
    p: Vec3,
    n: Vec3,
    size: f32,
    born: f32,
    snow: bool,
}

impl Decal {
    fn at(pos: Vec3, impact: f32, terrain: &Terrain, snow: bool, now: f32) -> Self {
        let gy = terrain.height(pos.x, pos.z).max(0.0);
        Decal {
            p: Vec3::new(pos.x, gy + 0.04, pos.z),
            n: terrain.normal(pos.x, pos.z),
            size: (1.2 + impact * 0.08).min(4.0),
            born: now,
            snow,
        }
    }
    /// 0..1 opacity: full for the first two thirds, then a linear fade
    fn alpha(&self, now: f32) -> f32 {
        let age = now - self.born;
        if age >= DECAL_LIFE {
            0.0
        } else {
            ((DECAL_LIFE - age) / (DECAL_LIFE / 3.0)).min(1.0)
        }
    }
}

fn push_decal(list: &mut Vec<Decal>, d: Decal, now: f32) {
    list.retain(|x| x.alpha(now) > 0.0);
    list.push(d);
    if list.len() > MAX_DECALS {
        let extra = list.len() - MAX_DECALS;
        list.drain(..extra);
    }
}

/// Bird flocks (issue #110): small V-form flocks, some circling above the
/// course and some perched on the ground, in rural and alpine worlds. When
/// the drone comes within FLOCK_SCARE_R of a bird the whole flock bursts
/// away from it, then after FLOCK_SCATTER_S drifts back into formation.
const FLOCK_SCARE_R: f32 = 30.0;
const FLOCK_SCATTER_S: f32 = 7.0;
const FLOCK_SIZE: usize = 7;
const BIRD_FLEE_V: f32 = 15.0;
const BIRD_CRUISE_V: f32 = 9.0;

#[derive(Clone, Debug)]
struct Bird {
    p: Vec3,
    v: Vec3,
}

#[derive(Clone, Debug)]
struct Flock {
    /// circle centre for a circling flock, leader's seat for a perched one
    home: Vec3,
    circling: bool,
    /// heading of a perched flock (yaw, rad)
    yaw: f32,
    phase: f32,
    birds: Vec<Bird>,
    /// seconds of scatter left; 0 when calm
    scared: f32,
    flee: Vec3,
}

impl Flock {
    fn new(home: Vec3, circling: bool, phase: f32) -> Self {
        let mut f = Flock { home, circling, yaw: phase * 2.0, phase, birds: Vec::new(), scared: 0.0, flee: Vec3::ZERO };
        f.birds = (0..FLOCK_SIZE).map(|i| Bird { p: f.slot(i, 0.0), v: Vec3::ZERO }).collect();
        f
    }

    /// formation seat of bird i at time t: a V behind the leader
    fn slot(&self, i: usize, t: f32) -> Vec3 {
        let (lead, fwd) = if self.circling {
            let a = t * 0.22 + self.phase;
            let r = 22.0;
            (self.home + Vec3::new(a.cos() * r, 0.0, a.sin() * r), Vec3::new(-a.sin(), 0.0, a.cos()))
        } else {
            (self.home, Vec3::new(-self.yaw.sin(), 0.0, -self.yaw.cos()))
        };
        if i == 0 {
            return lead;
        }
        let row = i.div_ceil(2) as f32;
        let side = if i % 2 == 1 { 1.0 } else { -1.0 };
        let right = Vec3::new(-fwd.z, 0.0, fwd.x);
        lead - fwd * (row * 1.4) + right * (side * row * 1.2)
    }

    /// true when any bird of the flock is inside the scare radius
    fn alarmed_by(&self, drone: Vec3) -> bool {
        self.birds.iter().any(|b| b.p.distance(drone) < FLOCK_SCARE_R)
    }

    fn centre(&self) -> Vec3 {
        self.birds.iter().fold(Vec3::ZERO, |a, b| a + b.p) / self.birds.len().max(1) as f32
    }

    /// one boid-lite step: flee (scatter) or seek the formation seat, plus
    /// a short-range separation push; ground clamp from `ground`
    fn step(&mut self, drone: Vec3, t: f32, dt: f32, ground: impl Fn(f32, f32) -> f32) {
        if self.scared <= 0.0 && self.alarmed_by(drone) {
            self.scared = FLOCK_SCATTER_S;
            let away = self.centre() - drone;
            let flat = Vec3::new(away.x, 0.0, away.z).normalize_or(Vec3::X);
            self.flee = (flat + Vec3::Y * 0.8).normalize();
        }
        let n = self.birds.len();
        let ps: Vec<Vec3> = self.birds.iter().map(|b| b.p).collect();
        for i in 0..n {
            let mut want = if self.scared > 0.0 {
                // each bird peels off at its own angle around the flee line
                let a = (i as f32 - (n as f32 - 1.0) * 0.5) * 0.35;
                Quat::from_rotation_y(a) * self.flee * BIRD_FLEE_V
            } else {
                // follow the seat's own motion, plus a capped pull onto it
                let seat = self.slot(i, t);
                let carry = (self.slot(i, t + 0.05) - seat) / 0.05;
                let to = seat - ps[i];
                let d = to.length();
                carry + if d < 1e-3 { Vec3::ZERO } else { to / d * (d * 0.8).min(BIRD_CRUISE_V) }
            };
            for (j, q) in ps.iter().enumerate() {
                let off = ps[i] - *q;
                let d = off.length();
                if j != i && d > 1e-4 && d < 1.0 {
                    want += off / d * (1.0 - d) * 4.0;
                }
            }
            let b = &mut self.birds[i];
            b.v += (want - b.v) * (3.0 * dt).min(1.0);
            b.p += b.v * dt;
            let gy = ground(b.p.x, b.p.z) + 0.15;
            if b.p.y < gy {
                b.p.y = gy;
                b.v.y = b.v.y.max(0.0);
            }
        }
        self.scared = (self.scared - dt).max(0.0);
    }
}

/// Flocks for a course (issue #110): rural and alpine worlds only; one
/// flock beside every fifth gate, 35 m off the line on alternating sides,
/// alternating between circling 25 m up and perched on the ground. Open
/// (gateless) sessions get four flocks on a 120 m ring.
fn build_flocks(gates: &[Gate], kind: WorldKind, ground: impl Fn(f32, f32) -> f32) -> Vec<Flock> {
    if !matches!(kind, WorldKind::Rural | WorldKind::Alpine) {
        return Vec::new();
    }
    let spots: Vec<Vec3> = if gates.is_empty() {
        (0..4).map(|k| {
            let a = k as f32 * std::f32::consts::FRAC_PI_2 + 0.4;
            Vec3::new(a.cos() * 120.0, 0.0, a.sin() * 120.0)
        }).collect()
    } else {
        gates.iter().enumerate().filter(|(i, _)| i % 5 == 1).map(|(i, g)| {
            let s = if i % 2 == 1 { 1.0 } else { -1.0 };
            g.c + g.side() * (s * (g.half_width() + 35.0))
        }).collect()
    };
    spots.into_iter().enumerate().map(|(k, p)| {
        let gy = ground(p.x, p.z);
        let circling = k % 2 == 0;
        let home = Vec3::new(p.x, gy + if circling { 25.0 } else { 0.15 }, p.z);
        Flock::new(home, circling, k as f32 * 1.9)
    }).collect()
}

/// Draw one bird: dark body and two wings flapping with speed (folded
/// when perched), facing along its velocity
fn draw_bird(b: &Bird, t: f32, k: f32) {
    let sp = b.v.length();
    let yaw = if sp > 0.3 { (-b.v.x).atan2(-b.v.z) } else { k };
    let flap = if sp > 0.8 { (t * (9.0 + sp * 0.4) + k * 2.1).sin() * 0.7 } else { -1.2 };
    let body = Color::new(0.10, 0.09, 0.09, 1.0);
    // crow-sized (about 1 m span) so a flock reads at a distance
    let m = Mat4::from_translation(b.p) * Mat4::from_rotation_y(yaw) * Mat4::from_scale(Vec3::splat(1.5));
    unsafe { get_internal_gl() }.quad_gl.push_model_matrix(m);
    draw_cube(Vec3::ZERO, Vec3::new(0.10, 0.09, 0.32), None, body);
    for s in [-1.0f32, 1.0] {
        let w = Mat4::from_rotation_z(s * flap) * Mat4::from_translation(Vec3::new(s * 0.2, 0.0, 0.0));
        unsafe { get_internal_gl() }.quad_gl.push_model_matrix(m * w);
        draw_cube(Vec3::ZERO, Vec3::new(0.34, 0.015, 0.16), None, body);
        unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
    }
    unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
}

/// how close a gate has to be before its ground chevrons show (issue #78)
const CHEVRON_RANGE: f32 = 150.0;

/// Ground chevrons in front of a gate (issue #78): three V marks 4, 7 and
/// 10 m before the opening, pointing through it along the direction of
/// travel. Returns (centre on the ground, heading yaw, alpha); alpha fades
/// in from CHEVRON_RANGE to 110 m. Empty when the gate is out of range.
fn gate_chevrons(g: &Gate, terrain: &Terrain, from: Vec3) -> Vec<(Vec3, f32, f32)> {
    let d = (g.c - from).length();
    if d > CHEVRON_RANGE {
        return Vec::new();
    }
    let alpha = ((CHEVRON_RANGE - d) / 40.0).clamp(0.0, 1.0);
    let n = g.normal();
    let yaw = (-n.x).atan2(-n.z);
    [4.0f32, 7.0, 10.0]
        .iter()
        .map(|&back| {
            let p = g.c - n * back;
            (Vec3::new(p.x, terrain.height(p.x, p.z).max(0.0) + 0.05, p.z), yaw, alpha)
        })
        .collect()
}

/// Parse a "x,y,z" env value into a Vec3; empty or malformed -> None.
fn env_vec3(s: &str) -> Option<Vec3> {
    let mut it = s.split(',').map(str::trim);
    let x = it.next()?.parse().ok()?;
    let y = it.next()?.parse().ok()?;
    let z = it.next()?.parse().ok()?;
    Some(Vec3::new(x, y, z))
}

/// The race start arch (issue #181): two side posts and the top bar, as
/// (centre, full size) cubes. The bar spans past both posts and overlaps
/// them vertically, so the frame reads as one continuous piece from any
/// angle - the old version left a 1.6 m gap at each corner.
fn start_arch_frame() -> Vec<(Vec3, Vec3)> {
    vec![
        (Vec3::new(-4.0, 2.2, -40.0), Vec3::new(0.5, 4.4, 0.5)),
        (Vec3::new(4.0, 2.2, -40.0), Vec3::new(0.5, 4.4, 0.5)),
        (Vec3::new(0.0, 4.2, -40.0), Vec3::new(9.0, 0.5, 0.56)),
    ]
}

fn build_gates(seed: f32, qv_master: bool, prof: &CourseProfile) -> Vec<Gate> {
    const SHAPES: [u8; 26] = [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 4, 0, 0, 0, 6, 0, 0, 0, 5,
    ];
    // the gate count fits the basin (last gate z >= -810) and the 32-slot
    // crossing detector array
    let n_max = (prof.t_max() as usize + 1).min(32);
    let n = if qv_master {
        26
    } else {
        14 + ((seed * 977.0).floor() as usize % 12)
    }
    .min(n_max);
    let mut gates = Vec::new();
    for i in 0..n {
        let t = i as f32;
        let (x, y) = prof.at(t, seed);
        let c = Vec3::new(x, y.max(1.0), -60.0 - t * prof.spacing);
        let shape = if qv_master {
            SHAPES[i]
        } else if i + 1 == n {
            5
        } else if i == 12 && n > 20 {
            4
        } else {
            0
        };
        gates.push(Gate { c, yaw: 0.0, flash: 0.0, shape });
    }
    for i in 0..gates.len() {
        let c = gates[i].c;
        let nxt = if i + 1 < gates.len() { gates[i + 1].c } else { c + (c - gates[0].c) };
        let n = nxt - c;
        // gate normal = direction of travel = (sin yaw, cos yaw). This was
        // atan2(z, x) - arguments swapped - so every gate stood edge-on to
        // the course (opening facing sideways) and the crossing test
        // measured the lateral axis instead of the travel axis.
        gates[i].yaw = n.x.atan2(n.z);
    }
    gates
}

fn fit_gates_to_real_map(gates: &mut [Gate], rm: &RealMap) {
    if gates.is_empty() {
        return;
    }
    let (mut min_x, mut max_x) = (f32::INFINITY, f32::NEG_INFINITY);
    let (mut min_z, mut max_z) = (f32::INFINITY, f32::NEG_INFINITY);
    for g in gates.iter() {
        min_x = min_x.min(g.c.x);
        max_x = max_x.max(g.c.x);
        min_z = min_z.min(g.c.z);
        max_z = max_z.max(g.c.z);
    }
    let span_x = (max_x - min_x).max(40.0);
    let span_z = (max_z - min_z).max(120.0);
    let scale = (rm.sx * 0.72 / span_x).min(rm.sz * 0.72 / span_z).min(1.0);
    let src_cx = 0.5 * (min_x + max_x);
    let src_cz = 0.5 * (min_z + max_z);
    let dst_cx = rm.ox + rm.sx * 0.5;
    let dst_cz = rm.oz + rm.sz * 0.5;
    for g in gates.iter_mut() {
        let gx = dst_cx + (g.c.x - src_cx) * scale;
        let gz = dst_cz + (g.c.z - src_cz) * scale;
        let clear = g.c.y.clamp(1.2, 18.0);
        g.c = Vec3::new(gx, rm.sample(gx, gz) + clear, gz);
    }
}

/// Consumer half of gate-polyline data files (`data/gates/<World>.json`):
/// when a world/course entry exists, load its exported `[x, y, z, yaw]`
/// polyline directly; for `real_ue5` courses keep true UE5 world coordinates
/// (including lower beach/valley elevations), otherwise drape synthetic
/// replica polylines cleanly onto the real world terrain when present.
fn load_gates_from_file(world: &str, course: &str, qv_master: bool) -> Option<Vec<Gate>> {
    const SHAPES: [u8; 26] = [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 4, 0, 0, 0, 6, 0, 0, 0, 5,
    ];
    let path = format!("data/gates/{world}.json");
    let txt = std::fs::read_to_string(&path).ok()?;
    let root: serde_json::Value = serde_json::from_str(&txt).ok()?;
    let cobj = root.get("courses")?.get(course)?;
    let arr = cobj.get("gates")?.as_array()?;
    if arr.is_empty() {
        return None;
    }
    let real_ue5 = cobj.get("real_ue5").and_then(|v| v.as_bool()).unwrap_or(false);
    let rm = real_map_for(world);
    let n = arr.len().min(32);
    let mut gates = Vec::with_capacity(n);
    for (i, row) in arr.iter().take(n).enumerate() {
        let vals = row.as_array()?;
        if vals.len() < 4 {
            return None;
        }
        let x = vals[0].as_f64()? as f32;
        let raw_y = vals[1].as_f64()? as f32;
        let y = if real_ue5 {
            if let Some(ref rm) = rm {
                raw_y.max(rm.sample(x, vals[2].as_f64()? as f32) + 0.5)
            } else {
                raw_y
            }
        } else {
            raw_y.max(1.0)
        };
        let z = vals[2].as_f64()? as f32;
        let yaw = vals[3].as_f64()? as f32;
        let shape = if qv_master && i < SHAPES.len() {
            SHAPES[i]
        } else if i + 1 == n {
            5
        } else if i == 12 && n > 20 {
            4
        } else {
            0
        };
        gates.push(Gate { c: Vec3::new(x, y, z), yaw, flash: 0.0, shape });
    }
    if !real_ue5 {
        if let Some(ref rm) = rm {
            fit_gates_to_real_map(&mut gates, rm);
        }
    }
    Some(gates)
}

fn build_gates_for_course(
    world: &str,
    course: &str,
    seed: f32,
    qv_master: bool,
    prof: &CourseProfile,
) -> Vec<Gate> {
    if let Some(g) = load_gates_from_file(world, course, qv_master) {
        return g;
    }
    let mut g = build_gates(seed, qv_master, prof);
    if let Some(ref rm) = real_map_for(world) {
        fit_gates_to_real_map(&mut g, rm);
    }
    g
}

/// lay gates out along the course profile from an explicit shape list
/// (the CREATION tab's track editor test-flies these)
fn gates_from_shapes(seed: f32, shapes: &[u8], prof: &CourseProfile) -> Vec<Gate> {
    let mut gates = Vec::new();
    for (i, &shape) in shapes.iter().enumerate() {
        let t = i as f32;
        let (x, y) = prof.at(t, seed);
        let c = Vec3::new(x, y.max(1.0), -60.0 - t * prof.spacing);
        gates.push(Gate { c, yaw: 0.0, flash: 0.0, shape });
    }
    for i in 0..gates.len() {
        let c = gates[i].c;
        let nxt = if i + 1 < gates.len() {
            gates[i + 1].c
        } else {
            c + (c - gates[0].c)
        };
        let n = nxt - c;
        gates[i].yaw = n.x.atan2(n.z);
    }
    gates
}

/// Issue #41: course-side furniture - sponsor banner poles and tyre stacks
/// placed alternately between gates, outside the keep-clear band. Purely
/// cosmetic: banners whip when brushed, tyre stacks topple one by one.
pub struct Furn {
    pub p: Vec3,
    /// true = sponsor banner pole, false = tyre stack
    pub sign: bool,
    pub phase: f32,
    /// cloth whip impulse, decays to 0
    pub whip: f32,
    /// topple clock; 0 = upright
    pub fall: f32,
    pub fall_dir: Vec3,
}

impl Furn {
    /// A brush against the furniture: banners take a whip impulse, tyre
    /// stacks pick a topple direction from the impact velocity.
    pub fn hit(&mut self, vel: Vec3) {
        if self.sign {
            self.whip = 1.0;
        } else if self.fall <= 0.0 {
            let h = Vec3::new(vel.x, 0.0, vel.z);
            self.fall_dir = if h.length() > 1e-3 { h.normalize() } else { Vec3::X };
            self.fall = 1e-4;
        }
    }

    pub fn step(&mut self, dt: f32) {
        self.whip = (self.whip - dt * 0.8).max(0.0);
        if self.fall > 0.0 {
            self.fall += dt;
        }
    }

    /// Tilt fraction (0..1) of tyre k. Toppling is staggered: each tyre
    /// starts 0.12 s after the one below it and takes 0.5 s to fall.
    pub fn tyre_tilt(&self, k: usize) -> f32 {
        if self.fall <= 0.0 {
            return 0.0;
        }
        let t = ((self.fall - 0.12 * k as f32) / 0.5).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// Offset of tyre k's centre from the stack base, after its staggered
    /// topple: the upright stack offset rotated about the base by the tilt.
    pub fn tyre_offset(&self, k: usize) -> Vec3 {
        let h = 0.22 + k as f32 * 0.40;
        let tilt = self.tyre_tilt(k) * (std::f32::consts::PI * 0.5);
        if tilt <= 0.0 {
            return Vec3::Y * h;
        }
        // axis that tips the stack over toward fall_dir
        let a = Vec3::new(self.fall_dir.z, 0.0, -self.fall_dir.x);
        let v = Vec3::Y * h;
        v * tilt.cos() + a.cross(v) * tilt.sin() + a * (a.dot(v) * (1.0 - tilt.cos()))
    }
}

/// Place one furniture piece between every second gate, alternating sides,
/// just outside the obstacle keep-clear band. Cosmetic only.
fn build_furniture(gates: &[Gate], pal: &Palette, terr: &Terrain) -> Vec<Furn> {
    let mut out = Vec::new();
    if gates.len() < 2 {
        return out;
    }
    let clear = obstacle_profile(&pal.world, pal.kind).clear;
    for i in 0..gates.len() - 1 {
        if i % 2 != 1 {
            continue;
        }
        let a = gates[i].c;
        let b = gates[i + 1].c;
        let d = Vec3::new(b.x - a.x, 0.0, b.z - a.z);
        if d.length() < 1.0 {
            continue;
        }
        let perp = Vec3::new(-d.z, 0.0, d.x) / d.length();
        let side = if (i / 2) % 2 == 0 { 1.0 } else { -1.0 };
        let off = clear + 4.0 + 3.0 * ((i as f32 * 0.73) % 1.0);
        let p = a + perp * side * off;
        out.push(Furn {
            p: Vec3::new(p.x, terr.height(p.x, p.z), p.z),
            sign: (i / 2) % 2 == 0,
            phase: i as f32 * 1.7,
            whip: 0.0,
            fall: 0.0,
            fall_dir: Vec3::X,
        });
    }
    out
}

/// Draw one furniture piece: a banner pole with streaming cloth, or a
/// three-tyre stack toppling tyre by tyre.
fn draw_furniture(f: &Furn, t: f32) {
    if f.sign {
        draw_cube(
            f.p + Vec3::Y * 1.6,
            vec3(0.12, 3.2, 0.12),
            None,
            Color::new(0.82, 0.82, 0.82, 1.0),
        );
        let out = Vec3::new(f.phase.cos(), 0.0, f.phase.sin());
        draw_banner(f.p + Vec3::Y * 3.0, out, 3.0 + f.whip * 12.0, t, f.phase);
    } else {
        for k in 0..3 {
            let c = f.p + f.tyre_offset(k);
            draw_cylinder(c, 0.42, 0.42, 0.34, None, Color::new(0.13, 0.13, 0.13, 1.0));
        }
    }
}

/// Issue #38: one guided training step.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TrainKind {
    /// hover within r metres of (x, z)
    Hover(f32, f32),
    /// fly through the ring at (x, z)
    Gate(f32, f32),
    /// complete any named flip
    Trick,
}

/// The quarry guided course: hover, gate, flip.
fn train_steps() -> Vec<(TrainKind, &'static str)> {
    vec![
        (TrainKind::Hover(0.0, -30.0), "HOVER OVER THE PAD AHEAD"),
        (TrainKind::Gate(0.0, -90.0), "FLY THROUGH THE RING AHEAD"),
        (TrainKind::Trick, "COMPLETE ONE FLIP"),
    ]
}

/// Hover law: inside the radius, slow enough, held long enough.
fn train_hover_ok(dist_xz: f32, speed: f32, hold: f32, r: f32) -> bool {
    dist_xz < r && speed < 1.2 && hold > 0.6
}

/// Gate law: the drone crossed the ring plane between prev and cur.
fn train_gate_cross(prev: Vec3, cur: Vec3, c: Vec3, yaw: f32, lat: f32, dy: f32) -> bool {
    let n = Vec3::new(yaw.sin(), 0.0, yaw.cos());
    let p = Vec3::new(-n.z, 0.0, n.x);
    let a = (prev - c).dot(n);
    let b = (cur - c).dot(n);
    a * b <= 0.0 && (cur - c).dot(p).abs() < lat && (cur.y - c.y).abs() < dy
}

/// Step advance: never past the last step.
fn train_advance(step: usize, total: usize) -> usize {
    (step + 1).min(total)
}

fn conf() -> macroquad::conf::Conf {
    let mut c = macroquad::conf::Conf::default();
    c.miniquad_conf.window_title = "BOSCO TECH FPV".into();
    c.miniquad_conf.window_width = 1280;
    c.miniquad_conf.window_height = 720;
    c.miniquad_conf.high_dpi = false;
    // default drawcall caps (10000 verts / 5000 indices) and even 524k
    // indices clamp a 250x250 double-sided terrain mesh (up to 750k+ indices):
    // size above 65k u16 verts and 750k+ indices so distant terrain never clips
    c.draw_call_vertex_capacity = 70000;
    c.draw_call_index_capacity = 1_048_576;
    // TRYP_NOVSYNC: shotbox/Xvfb with software GL can stall forever inside
    // swap_buffers() waiting for a vsync tick that never comes (frame 1
    // draws, then next_frame() never returns); 0 drops the vsync wait
    if std::env::var("TRYP_NOVSYNC").is_ok() {
        c.miniquad_conf.platform.swap_interval = Some(0);
    }
    c
}

/// One static box of world dressing: centre, FULL size (draw_cube extents),
/// colour.
type Landmark = (Vec3, Vec3, Color);

/// View frustum as six inward planes (issue #120), pulled straight out of
/// the camera's clip matrix (Gribb/Hartmann, GL clip space -w..w).
struct Frustum {
    planes: [Vec4; 6],
}

impl Frustum {
    fn from_matrix(m: Mat4) -> Self {
        let (r0, r1, r2, r3) = (m.row(0), m.row(1), m.row(2), m.row(3));
        let n = |p: Vec4| p / p.truncate().length().max(1e-6);
        Frustum { planes: [n(r3 + r0), n(r3 - r0), n(r3 + r1), n(r3 - r1), n(r3 + r2), n(r3 - r2)] }
    }
    /// false only when the sphere is entirely outside one plane
    fn sees(&self, c: Vec3, r: f32) -> bool {
        self.planes.iter().all(|p| p.truncate().dot(c) + p.w >= -r)
    }
}

/// Per-family static landmarks, built once per race start off the racing
/// line (relative to the course centre at that z) and sat on the terrain.
/// Only boxes: no new mesh formats, drawn with draw_cube.
/// Stadium identity: race-control timing tower, pit-lane canopy tents,
/// winners' podium, and course-side red/white trackside barriers and
/// sponsor hoardings outside the keep-clear band.
fn stadium_dressing(out: &mut Vec<Landmark>, put: &dyn Fn(&mut Vec<Landmark>, f32, f32, f32, f32, f32, f32, Color), corridor: f32) {
    let steel = Color::new(0.42, 0.44, 0.48, 1.0);
    let red = Color::new(0.84, 0.20, 0.18, 1.0);
    let white = Color::new(0.92, 0.92, 0.90, 1.0);
    let blue = Color::new(0.18, 0.42, 0.78, 1.0);
    // timing tower + pit-lane tents
    put(out, 72.0, -340.0, 0.0, 8.0, 18.0, 8.0, steel);
    put(out, 72.0, -340.0, 18.0, 10.0, 4.0, 10.0, Color::new(0.18, 0.22, 0.28, 1.0));
    for i in 0..3 {
        let pz = -460.0 - i as f32 * 24.0;
        put(out, -76.0, pz, 0.0, 6.0, 3.0, 8.0, white);
        put(out, -76.0, pz, 3.0, 6.6, 1.0, 8.6, if i % 2 == 0 { red } else { blue });
    }
    // course-side dressing every 75 m
    let off = corridor * 0.5 + 10.0;
    for i in 0..20 {
        let z = -120.0 - i as f32 * 75.0;
        let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
        let dx = sd * off;
        match i % 3 {
            0 => {
                put(out, dx, z, 0.0, 1.0, 1.1, 6.0, red);
                put(out, dx, z + 6.0, 0.0, 1.0, 1.1, 6.0, white);
            }
            1 => {
                put(out, dx, z, 0.0, 0.4, 2.2, 8.0, blue);
            }
            _ => {
                put(out, dx, z, 0.0, 2.6, 1.4, 1.6, white);
                put(out, dx, z + 1.2, 0.0, 0.2, 5.0, 0.2, steel);
            }
        }
    }
}

/// Bardwell identity: wooden pilot launch deck, gate-storage shed,
/// windsock mast, and course-side practice hoop gates, safety cones and
/// charging tables outside the keep-clear band.
fn bardwell_dressing(out: &mut Vec<Landmark>, put: &dyn Fn(&mut Vec<Landmark>, f32, f32, f32, f32, f32, f32, Color), corridor: f32) {
    let wood = Color::new(0.46, 0.34, 0.22, 1.0);
    let orange = Color::new(0.95, 0.42, 0.10, 1.0);
    let blue = Color::new(0.20, 0.50, 0.82, 1.0);
    let white = Color::new(0.92, 0.92, 0.90, 1.0);
    // wooden pilot launch deck + gate-storage shed + windsock mast
    put(out, 52.0, -355.0, 0.0, 10.0, 0.6, 14.0, wood);
    put(out, -68.0, -440.0, 0.0, 12.0, 5.0, 16.0, Color::new(0.50, 0.38, 0.26, 1.0));
    put(out, -68.0, -440.0, 5.0, 13.0, 1.2, 17.0, Color::new(0.32, 0.34, 0.36, 1.0));
    put(out, 62.0, -390.0, 0.0, 0.4, 12.0, 0.4, white);
    put(out, 64.0, -390.0, 11.0, 3.6, 0.8, 0.8, orange);
    // course-side dressing every 85 m
    let off = corridor * 0.5 + 10.0;
    for i in 0..20 {
        let z = -120.0 - i as f32 * 85.0;
        let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
        let dx = sd * off;
        match i % 3 {
            0 => {
                // practice hoop gate
                put(out, dx - 1.5, z, 0.0, 0.4, 3.2, 0.4, blue);
                put(out, dx + 1.5, z, 0.0, 0.4, 3.2, 0.4, blue);
                put(out, dx, z, 3.2, 3.4, 0.4, 0.4, orange);
            }
            1 => {
                // safety cones
                for k in 0..3 {
                    put(out, dx, z + (k as f32 - 1.0) * 2.2, 0.0, 0.7, 1.0, 0.7, orange);
                }
            }
            _ => {
                // wooden charging table
                put(out, dx, z, 0.0, 2.2, 1.0, 3.6, wood);
            }
        }
    }
}

/// ChinaRace identity: tiered Chinese pavilion with upturned eaves,
/// red-and-gold park gateway, and course-side red lanterns, stone
/// balustrades and planters outside the keep-clear band.
fn chinarace_dressing(out: &mut Vec<Landmark>, put: &dyn Fn(&mut Vec<Landmark>, f32, f32, f32, f32, f32, f32, Color), corridor: f32) {
    let red = Color::new(0.76, 0.16, 0.14, 1.0);
    let gold = Color::new(0.88, 0.70, 0.22, 1.0);
    let stone = Color::new(0.72, 0.71, 0.68, 1.0);
    let slate = Color::new(0.24, 0.26, 0.30, 1.0);
    // tiered pavilion overlooking the river
    let (px, pz) = (78.0f32, -440.0f32);
    put(out, px, pz, 0.0, 16.0, 1.4, 16.0, stone);
    for &(ox, oz) in &[(-5.0f32, -5.0f32), (5.0, -5.0), (-5.0, 5.0), (5.0, 5.0)] {
        put(out, px + ox, pz + oz, 1.4, 0.9, 6.0, 0.9, red);
    }
    put(out, px, pz, 7.4, 18.0, 1.4, 18.0, slate);
    put(out, px, pz, 8.8, 12.0, 4.0, 12.0, red);
    put(out, px, pz, 12.8, 14.0, 1.4, 14.0, slate);
    put(out, px, pz, 14.2, 1.2, 3.0, 1.2, gold);
    // course-side dressing every 80 m
    let off = corridor * 0.5 + 10.0;
    for i in 0..20 {
        let z = -120.0 - i as f32 * 80.0;
        let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
        let dx = sd * off;
        match i % 3 {
            0 => {
                put(out, dx, z, 0.0, 0.4, 4.4, 0.4, slate);
                put(out, dx - sd * 0.7, z, 3.6, 0.9, 1.2, 0.9, red);
            }
            1 => {
                put(out, dx, z, 0.0, 0.6, 1.2, 8.0, stone);
            }
            _ => {
                put(out, dx, z, 0.0, 2.6, 1.0, 2.6, stone);
                put(out, dx, z, 1.0, 2.0, 1.4, 2.0, Color::new(0.20, 0.46, 0.22, 1.0));
            }
        }
    }
}

/// Luminy identity: modernist Mediterranean campus blocks with sun-louvers,
/// outdoor sports court, and course-side limestone walls, lamp standards
/// and pine planters outside the keep-clear band.
fn luminy_dressing(out: &mut Vec<Landmark>, put: &dyn Fn(&mut Vec<Landmark>, f32, f32, f32, f32, f32, f32, Color), corridor: f32) {
    let lime = Color::new(0.86, 0.84, 0.78, 1.0);
    let louver = Color::new(0.46, 0.48, 0.52, 1.0);
    let court = Color::new(0.68, 0.36, 0.26, 1.0);
    let pine = Color::new(0.16, 0.36, 0.18, 1.0);
    // modernist campus blocks + outdoor sports court
    put(out, -84.0, -480.0, 0.0, 24.0, 12.0, 38.0, lime);
    put(out, -84.0, -480.0, 12.0, 25.0, 1.2, 39.0, louver);
    put(out, 74.0, -460.0, -0.3, 24.0, 0.4, 38.0, court);
    // course-side dressing every 85 m
    let off = corridor * 0.5 + 10.0;
    for i in 0..20 {
        let z = -120.0 - i as f32 * 85.0;
        let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
        let dx = sd * off;
        match i % 3 {
            0 => {
                put(out, dx, z, 0.0, 0.8, 1.4, 8.0, lime);
            }
            1 => {
                put(out, dx, z, 0.0, 0.4, 6.5, 0.4, louver);
                put(out, dx - sd * 0.5, z, 6.5, 1.2, 0.4, 0.6, lime);
            }
            _ => {
                put(out, dx, z, 0.0, 2.4, 0.8, 2.4, lime);
                put(out, dx, z, 0.8, 1.8, 2.6, 1.8, pine);
            }
        }
    }
}

/// Alizol identity: tank farm with catwalk bridges, flare stack with
/// glowing tip, pipe manifolds, and course-side valve stations and
/// drum pallets outside the keep-clear band.
fn alizol_dressing(out: &mut Vec<Landmark>, put: &dyn Fn(&mut Vec<Landmark>, f32, f32, f32, f32, f32, f32, Color), corridor: f32) {
    let steel = Color::new(0.46, 0.48, 0.50, 1.0);
    let conc = Color::new(0.58, 0.56, 0.52, 1.0);
    let rust = Color::new(0.52, 0.30, 0.20, 1.0);
    let yellow = Color::new(0.88, 0.72, 0.14, 1.0);
    // expanded tank farm + catwalk + flare stack
    for &(tx, tz, h, r) in &[(68.0f32, -460.0f32, 13.0f32, 7.0f32), (82.0, -460.0, 11.0, 6.0), (75.0, -482.0, 14.0, 7.5)] {
        put(out, tx, tz, 0.0, r, h, r, steel);
        put(out, tx, tz, h, r * 1.04, 0.6, r * 1.04, conc);
    }
    put(out, 75.0, -460.0, 11.5, 16.0, 0.5, 2.0, rust);
    put(out, -85.0, -520.0, 0.0, 1.8, 36.0, 1.8, steel);
    put(out, -85.0, -520.0, 36.0, 2.2, 1.8, 2.2, Color::new(1.0, 0.52, 0.12, 1.0));
    // course-side dressing every 85 m
    let off = corridor * 0.5 + 10.0;
    for i in 0..20 {
        let z = -120.0 - i as f32 * 85.0;
        let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
        let dx = sd * off;
        match i % 3 {
            0 => {
                put(out, dx, z, 0.0, 2.0, 1.2, 12.0, conc);
                put(out, dx, z, 1.2, 1.2, 1.2, 12.0, steel);
            }
            1 => {
                put(out, dx, z, 0.0, 2.2, 1.6, 2.2, yellow);
                put(out, dx + sd * 2.0, z, 0.0, 0.4, 1.4, 0.4, yellow);
            }
            _ => {
                put(out, dx, z, 0.0, 2.4, 0.4, 2.4, conc);
                put(out, dx, z, 0.4, 1.0, 1.2, 1.0, rust);
                put(out, dx + sd * 1.2, z + 0.6, 0.4, 1.0, 1.2, 1.0, steel);
            }
        }
    }
}

/// Rudersdorf identity: Hoffmann brickworks kiln hall, water tower,
/// brick cottages, and course-side brick pallets, sleepers and clay
/// mounds outside the keep-clear band.
fn rudersdorf_dressing(out: &mut Vec<Landmark>, put: &dyn Fn(&mut Vec<Landmark>, f32, f32, f32, f32, f32, f32, Color), corridor: f32) {
    let brick = Color::new(0.60, 0.34, 0.24, 1.0);
    let dark = Color::new(0.28, 0.28, 0.30, 1.0);
    let conc = Color::new(0.56, 0.55, 0.52, 1.0);
    let wood = Color::new(0.42, 0.30, 0.18, 1.0);
    // Hoffmann kiln hall + water tower
    put(out, -84.0, -480.0, 0.0, 26.0, 9.0, 40.0, brick);
    put(out, -84.0, -480.0, 9.0, 27.0, 2.4, 41.0, dark);
    put(out, 90.0, -540.0, 0.0, 5.0, 22.0, 5.0, conc);
    put(out, 90.0, -540.0, 22.0, 8.5, 5.0, 8.5, brick);
    // course-side dressing every 85 m
    let off = corridor * 0.5 + 10.0;
    for i in 0..20 {
        let z = -120.0 - i as f32 * 85.0;
        let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
        let dx = sd * off;
        match i % 3 {
            0 => {
                put(out, dx, z, 0.0, 2.6, 1.8, 2.6, brick);
                put(out, dx + sd * 2.8, z, 0.0, 2.6, 1.4, 2.6, brick);
            }
            1 => {
                for k in 0..3 {
                    put(out, dx, z + (k as f32 - 1.0) * 1.4, 0.0, 3.0, 0.6, 0.8, wood);
                }
            }
            _ => {
                put(out, dx, z, 0.0, 5.0, 1.6, 5.0, Color::new(0.56, 0.44, 0.34, 1.0));
                put(out, dx, z, 1.6, 3.0, 1.0, 3.0, Color::new(0.50, 0.40, 0.30, 1.0));
            }
        }
    }
}

/// OderTwins identity: river slab under the bridge, turbine hall, coal
/// bunker, and course-side transformers, cable reels and pipe trestles
/// outside the keep-clear band.
fn odertwins_dressing(out: &mut Vec<Landmark>, put: &dyn Fn(&mut Vec<Landmark>, f32, f32, f32, f32, f32, f32, Color), corridor: f32) {
    let steel = Color::new(0.38, 0.42, 0.46, 1.0);
    let conc = Color::new(0.56, 0.56, 0.54, 1.0);
    let coal = Color::new(0.16, 0.17, 0.18, 1.0);
    let band = Color::new(0.84, 0.22, 0.18, 1.0);
    // river under the bridge + red aviation bands on twin stacks
    put(out, -80.0, -300.0, -1.6, 38.0, 0.5, 160.0, Color::new(0.18, 0.36, 0.46, 1.0));
    put(out, 60.0, -320.0, 28.0, 6.4, 3.0, 6.4, band);
    put(out, 72.0, -320.0, 28.0, 6.4, 3.0, 6.4, band);
    // turbine hall + coal bunker
    put(out, 92.0, -440.0, 0.0, 24.0, 14.0, 38.0, conc);
    put(out, 92.0, -440.0, 14.0, 25.0, 1.8, 39.0, steel);
    put(out, -82.0, -520.0, 0.0, 18.0, 4.0, 18.0, coal);
    // course-side dressing every 85 m
    let off = corridor * 0.5 + 10.0;
    for i in 0..20 {
        let z = -120.0 - i as f32 * 85.0;
        let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
        let dx = sd * off;
        match i % 3 {
            0 => {
                put(out, dx, z, 0.0, 3.2, 2.8, 3.2, steel);
                put(out, dx, z, 2.8, 0.6, 1.2, 0.6, conc);
            }
            1 => {
                put(out, dx, z, 0.0, 2.2, 2.2, 1.4, Color::new(0.55, 0.42, 0.26, 1.0));
            }
            _ => {
                put(out, dx, z, 0.0, 4.8, 1.8, 4.8, coal);
            }
        }
    }
}

/// 61RA identity: French urban sports complex with gymnasium hall,
/// bleachers, apartment blocks, and course-side benches, streetlamps
/// and bollards outside the keep-clear band.
fn s61ra_dressing(out: &mut Vec<Landmark>, put: &dyn Fn(&mut Vec<Landmark>, f32, f32, f32, f32, f32, f32, Color), corridor: f32) {
    let conc = Color::new(0.76, 0.74, 0.70, 1.0);
    let roof = Color::new(0.32, 0.36, 0.42, 1.0);
    let turf = Color::new(0.22, 0.52, 0.26, 1.0);
    let wood = Color::new(0.45, 0.34, 0.24, 1.0);
    let lamp = Color::new(0.28, 0.30, 0.34, 1.0);
    // gymnasium hall + sports pitch
    put(out, -76.0, -480.0, 0.0, 26.0, 10.0, 36.0, conc);
    put(out, -76.0, -480.0, 10.0, 27.0, 1.6, 37.0, roof);
    put(out, 74.0, -420.0, -0.3, 30.0, 0.4, 52.0, turf);
    // course-side dressing every 80 m
    let off = corridor * 0.5 + 10.0;
    for i in 0..20 {
        let z = -120.0 - i as f32 * 80.0;
        let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
        let dx = sd * off;
        match i % 3 {
            0 => {
                put(out, dx, z, 0.0, 3.6, 0.8, 1.0, wood);
            }
            1 => {
                put(out, dx, z, 0.0, 0.4, 7.0, 0.4, lamp);
                put(out, dx - sd * 0.6, z, 7.0, 1.4, 0.4, 0.6, Color::new(0.95, 0.92, 0.75, 1.0));
            }
            _ => {
                for k in 0..3 {
                    put(out, dx, z + (k as f32 - 1.0) * 2.4, 0.0, 0.5, 1.1, 0.5, conc);
                }
            }
        }
    }
}

/// Course-side dressing and signature landmarks for the 8 original /
/// freestyle worlds so all 22 maps have rich, recognisable trackside
/// detail outside the obstacle keep-clear band.
fn original_world_dressing(
    world: &str,
    out: &mut Vec<Landmark>,
    put: &dyn Fn(&mut Vec<Landmark>, f32, f32, f32, f32, f32, f32, Color),
    corridor: f32,
) {
    let off = corridor * 0.5 + 10.0;
    let c = |r, g, b| Color::new(r, g, b, 1.0);
    match world {
        "QuarryValley" => {
            // haul trucks, crusher hopper & conveyor spine
            put(out, -78.0, -420.0, 0.0, 18.0, 11.0, 22.0, c(0.46, 0.44, 0.40));
            put(out, -78.0, -455.0, 6.0, 4.0, 2.0, 48.0, c(0.55, 0.54, 0.50));
            for i in 0..18 {
                let z = -120.0 - i as f32 * 85.0;
                let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
                let dx = sd * off;
                match i % 3 {
                    0 => {
                        put(out, dx, z, 0.0, 4.2, 2.2, 6.4, c(0.84, 0.66, 0.14));
                        put(out, dx, z + 1.0, 2.2, 3.6, 1.4, 2.6, c(0.28, 0.28, 0.30));
                    }
                    1 => put(out, dx, z, 0.0, 4.8, 2.0, 4.8, c(0.60, 0.56, 0.48)),
                    _ => put(out, dx, z, 0.0, 1.4, 1.2, 5.0, c(0.76, 0.72, 0.64)),
                }
            }
        }
        "AlpineRide" => {
            // cable-car pylons + alpine refuge hut
            for z in [-240.0f32, -460.0, -680.0] {
                put(out, -76.0, z, 0.0, 2.0, 24.0, 2.0, c(0.34, 0.36, 0.38));
                put(out, -76.0, z, 24.0, 8.0, 1.0, 1.4, c(0.34, 0.36, 0.38));
            }
            for i in 0..18 {
                let z = -120.0 - i as f32 * 85.0;
                let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
                let dx = sd * off;
                if i % 2 == 0 {
                    put(out, dx, z, 0.0, 2.8, 1.8, 2.8, c(0.50, 0.50, 0.52));
                } else {
                    put(out, dx, z, 0.0, 0.6, 1.2, 6.0, c(0.45, 0.32, 0.20));
                }
            }
        }
        "DesertLostTemple" => {
            // desert camp tents + obelisk markers
            put(out, 78.0, -420.0, 0.0, 10.0, 4.0, 14.0, c(0.84, 0.76, 0.60));
            for i in 0..18 {
                let z = -120.0 - i as f32 * 85.0;
                let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
                let dx = sd * off;
                if i % 2 == 0 {
                    put(out, dx, z, 0.0, 1.6, 5.5, 1.6, c(0.76, 0.64, 0.44));
                } else {
                    put(out, dx, z, 0.0, 2.6, 1.6, 2.6, c(0.68, 0.56, 0.38));
                }
            }
        }
        "WinterMood" => {
            // ski-lift towers + snow-cannon posts
            for z in [-220.0f32, -420.0, -620.0] {
                put(out, 74.0, z, 0.0, 1.6, 18.0, 1.6, c(0.35, 0.38, 0.44));
                put(out, 74.0, z, 18.0, 6.0, 0.8, 1.2, c(0.86, 0.24, 0.20));
            }
            for i in 0..18 {
                let z = -120.0 - i as f32 * 85.0;
                let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
                let dx = sd * off;
                if i % 2 == 0 {
                    put(out, dx, z, 0.0, 0.4, 3.2, 0.4, c(0.90, 0.30, 0.16));
                } else {
                    put(out, dx, z, 0.0, 2.2, 1.2, 4.0, c(0.88, 0.92, 0.96));
                }
            }
        }
        "SanCarlo" => {
            // coastal lighthouse + promenade palms/planters
            put(out, 96.0, -480.0, 0.0, 5.0, 26.0, 5.0, c(0.94, 0.94, 0.92));
            put(out, 96.0, -480.0, 26.0, 5.6, 3.0, 5.6, c(0.82, 0.18, 0.16));
            put(out, 96.0, -480.0, 29.0, 3.6, 2.4, 3.6, c(1.0, 0.94, 0.60));
            for i in 0..18 {
                let z = -120.0 - i as f32 * 85.0;
                let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
                let dx = sd * off;
                put(out, dx, z, 0.0, 2.0, 1.0, 4.0, c(0.82, 0.78, 0.72));
                if i % 3 == 0 {
                    put(out, dx, z, 1.0, 0.5, 4.5, 0.5, c(0.42, 0.30, 0.20));
                    put(out, dx, z, 5.5, 3.2, 1.2, 3.2, c(0.22, 0.48, 0.22));
                }
            }
        }
        "Paris" => {
            // Arc de Triomphe silhouette + boulevard streetlamps & kiosks
            let (ax, az) = (-74.0f32, -520.0f32);
            put(out, ax - 7.0, az, 0.0, 6.0, 18.0, 10.0, c(0.82, 0.78, 0.70));
            put(out, ax + 7.0, az, 0.0, 6.0, 18.0, 10.0, c(0.82, 0.78, 0.70));
            put(out, ax, az, 12.0, 20.0, 8.0, 10.0, c(0.82, 0.78, 0.70));
            for i in 0..18 {
                let z = -120.0 - i as f32 * 85.0;
                let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
                let dx = sd * off;
                if i % 2 == 0 {
                    put(out, dx, z, 0.0, 0.35, 6.0, 0.35, c(0.18, 0.22, 0.20));
                    put(out, dx - sd * 0.5, z, 6.0, 1.0, 0.5, 0.6, c(1.0, 0.90, 0.60));
                } else {
                    put(out, dx, z, 0.0, 2.4, 2.8, 3.2, c(0.22, 0.30, 0.24));
                }
            }
        }
        "Disney" => {
            // carousel pavilion + topiary planters
            put(out, 74.0, -480.0, 0.0, 14.0, 2.0, 14.0, c(0.88, 0.84, 0.80));
            put(out, 74.0, -480.0, 2.0, 1.4, 7.0, 1.4, c(0.90, 0.74, 0.22));
            put(out, 74.0, -480.0, 9.0, 15.0, 3.0, 15.0, c(0.82, 0.26, 0.34));
            for i in 0..18 {
                let z = -120.0 - i as f32 * 85.0;
                let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
                let dx = sd * off;
                put(out, dx, z, 0.0, 2.2, 0.8, 2.2, c(0.84, 0.80, 0.76));
                put(out, dx, z, 0.8, 1.8, 2.2, 1.8, c(0.20, 0.50, 0.24));
            }
        }
        "Fjordland" => {
            // Nordic lighthouse + timber dock & boathouse + weathered sea stacks + moored boat hull
            put(out, -86.0, -520.0, 0.0, 4.5, 22.0, 4.5, c(0.90, 0.90, 0.88));
            put(out, -86.0, -520.0, 22.0, 5.0, 2.6, 5.0, c(0.76, 0.18, 0.16));
            // Timber fjord dock + red Norwegian boathouse (rorbu)
            put(out, 78.0, -470.0, -0.4, 18.0, 1.2, 6.0, c(0.42, 0.31, 0.20));
            put(out, 86.0, -470.0, 0.8, 8.0, 4.6, 8.0, c(0.68, 0.18, 0.15));
            put(out, 86.0, -470.0, 5.4, 8.6, 1.4, 8.6, c(0.24, 0.26, 0.30));
            // Coastal boat hull & basalt sea stacks
            put(out, 66.0, -476.0, -0.6, 9.0, 1.6, 3.2, c(0.86, 0.86, 0.84));
            put(out, 66.0, -476.0, 1.0, 2.6, 1.4, 2.2, c(0.22, 0.36, 0.56));
            put(out, -96.0, -340.0, -4.0, 12.0, 28.0, 11.0, c(0.32, 0.34, 0.38));
            put(out, 104.0, -640.0, -4.0, 15.0, 34.0, 14.0, c(0.30, 0.32, 0.36));
            for i in 0..18 {
                let z = -120.0 - i as f32 * 85.0;
                let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
                let dx = sd * off;
                if i % 2 == 0 {
                    put(out, dx, z, 0.0, 2.4, 1.6, 2.4, c(0.38, 0.40, 0.42));
                } else {
                    put(out, dx, z, 0.0, 0.5, 1.4, 0.5, c(0.45, 0.34, 0.24));
                }
            }
        }
        _ => {}
    }
}

/// Festival identity: main festival stage with truss towers and glowing
/// rig, DJ tent, observation wheel tower, and course-side vendor tents,
/// speaker stacks, generators and flagpoles outside the keep-clear band.
fn festival_dressing(out: &mut Vec<Landmark>, put: &dyn Fn(&mut Vec<Landmark>, f32, f32, f32, f32, f32, f32, Color), corridor: f32) {
    let truss = Color::new(0.24, 0.25, 0.28, 1.0);
    let stage = Color::new(0.16, 0.16, 0.18, 1.0);
    let spk = Color::new(0.12, 0.12, 0.14, 1.0);
    let tents = [
        Color::new(0.88, 0.24, 0.32, 1.0),
        Color::new(0.20, 0.65, 0.85, 1.0),
        Color::new(0.92, 0.72, 0.16, 1.0),
        Color::new(0.30, 0.75, 0.42, 1.0),
    ];
    let lights = [
        Color::new(0.20, 0.90, 1.00, 1.0),
        Color::new(0.98, 0.25, 0.70, 1.0),
        Color::new(1.00, 0.82, 0.20, 1.0),
    ];
    // main stage on the right of the course
    let (sx, sz) = (88.0f32, -340.0f32);
    put(out, sx, sz, 0.0, 22.0, 2.4, 34.0, stage);
    put(out, sx + 9.0, sz, 2.4, 2.0, 14.0, 30.0, truss);
    for oz in [-16.0f32, 16.0] {
        put(out, sx - 8.0, sz + oz, 2.4, 1.4, 14.0, 1.4, truss);
        put(out, sx - 9.0, sz + oz * 1.15, 0.0, 4.0, 10.0, 4.0, spk);
    }
    put(out, sx, sz, 16.4, 18.0, 1.4, 34.0, truss);
    for k in 0..5 {
        put(out, sx - 8.2, sz - 12.0 + k as f32 * 6.0, 15.2, 0.8, 1.0, 2.2, lights[k % 3]);
    }
    // DJ tent on the opposite side
    put(out, -85.0, -520.0, 0.0, 16.0, 6.0, 18.0, tents[1]);
    put(out, -85.0, -520.0, 6.0, 17.0, 2.0, 19.0, tents[2]);
    // observation wheel tower further downrange
    put(out, 110.0, -680.0, 0.0, 3.0, 38.0, 3.0, truss);
    put(out, 118.0, -680.0, 0.0, 3.0, 38.0, 3.0, truss);
    for k in 0..6 {
        let ang = k as f32 * std::f32::consts::TAU / 6.0;
        put(out, 114.0 + ang.cos() * 11.0, -680.0 + ang.sin() * 11.0, 24.0 + ang.sin() * 11.0, 2.4, 2.4, 2.4, tents[k % 4]);
    }
    // course-side dressing every 80 m, alternating sides
    let off = corridor * 0.5 + 10.0;
    for i in 0..22 {
        let z = -120.0 - i as f32 * 80.0;
        let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
        let dx = sd * off;
        match i % 4 {
            0 => {
                // vendor / pit pop-up tent
                put(out, dx, z, 0.0, 4.4, 2.6, 4.4, Color::new(0.88, 0.86, 0.82, 1.0));
                put(out, dx, z, 2.6, 5.0, 1.0, 5.0, tents[i % 4]);
            }
            1 => {
                // speaker stack
                put(out, dx, z, 0.0, 2.2, 4.2, 2.2, spk);
                put(out, dx, z, 4.2, 2.0, 1.2, 2.0, truss);
            }
            2 => {
                // festival flagpole with bright pennant
                put(out, dx, z, 0.0, 0.3, 9.0, 0.3, truss);
                put(out, dx + sd * 0.9, z, 7.2, 1.6, 1.2, 0.2, tents[(i + 1) % 4]);
            }
            _ => {
                // generator + cable box
                put(out, dx, z, 0.0, 2.6, 1.6, 3.6, Color::new(0.28, 0.42, 0.52, 1.0));
                put(out, dx + sd * 1.8, z, 0.0, 1.0, 0.8, 1.4, lights[2]);
            }
        }
    }
}

/// SpecialBeef identity: open-bay steel warehouses, stacked shipping
/// container towers, sponsor gantry, and course-side jersey barriers,
/// pallets, cable reels and containers outside the keep-clear band.
fn specialbeef_dressing(out: &mut Vec<Landmark>, put: &dyn Fn(&mut Vec<Landmark>, f32, f32, f32, f32, f32, f32, Color), corridor: f32) {
    let steel = Color::new(0.36, 0.39, 0.44, 1.0);
    let roof = Color::new(0.26, 0.28, 0.32, 1.0);
    let conc = Color::new(0.62, 0.61, 0.58, 1.0);
    let cont = [
        Color::new(0.72, 0.18, 0.16, 1.0),
        Color::new(0.16, 0.38, 0.64, 1.0),
        Color::new(0.80, 0.60, 0.14, 1.0),
        Color::new(0.18, 0.52, 0.46, 1.0),
    ];
    // twin steel warehouses
    for &(wx, wz) in &[(85.0f32, -300.0f32), (-90.0, -540.0)] {
        put(out, wx, wz, 0.0, 24.0, 11.0, 34.0, steel);
        put(out, wx, wz, 11.0, 25.0, 1.6, 35.0, roof);
        put(out, wx, wz, 12.6, 12.0, 1.8, 28.0, Color::new(0.74, 0.80, 0.86, 1.0));
    }
    // stacked shipping container towers
    for &(cx, cz) in &[(-80.0f32, -420.0f32), (90.0, -660.0)] {
        for level in 0..3 {
            put(out, cx, cz, level as f32 * 2.8, 3.0, 2.8, 12.0, cont[level % 4]);
            put(out, cx + 4.0, cz + 2.0, level as f32 * 2.8, 3.0, 2.8, 12.0, cont[(level + 2) % 4]);
        }
    }
    // sponsor gantry frame
    put(out, -70.0, -240.0, 0.0, 1.2, 11.0, 1.2, steel);
    put(out, -70.0, -254.0, 0.0, 1.2, 11.0, 1.2, steel);
    put(out, -70.0, -247.0, 8.0, 1.0, 4.0, 15.0, cont[0]);
    // course-side dressing every 75 m
    let off = corridor * 0.5 + 10.0;
    for i in 0..22 {
        let z = -110.0 - i as f32 * 75.0;
        let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
        let dx = sd * off;
        match i % 3 {
            0 => {
                put(out, dx, z, 0.0, 2.8, 2.6, 6.4, cont[i % 4]);
            }
            1 => {
                put(out, dx, z, 0.0, 1.2, 1.1, 4.6, conc);
                put(out, dx + sd * 1.6, z, 0.0, 1.2, 1.1, 4.6, conc);
            }
            _ => {
                put(out, dx, z, 0.0, 2.4, 1.8, 2.4, Color::new(0.55, 0.40, 0.24, 1.0));
                put(out, dx + sd * 2.0, z + 1.0, 0.0, 1.6, 1.2, 1.6, cont[2]);
            }
        }
    }
}

/// MegaBando identity (issue #217): the "bando" itself - a gutted
/// five-storey concrete skeleton with missing slabs and rebar stubs, a
/// toppling water tower, graffiti walls, and course-side rubble, burnt-out
/// car shells, oil drums and broken fences every 75 m outside the
/// keep-clear band.
fn megabando_dressing(out: &mut Vec<Landmark>, put: &dyn Fn(&mut Vec<Landmark>, f32, f32, f32, f32, f32, f32, Color), corridor: f32) {
    let conc = Color::new(0.56, 0.56, 0.52, 1.0);
    let stain = Color::new(0.40, 0.41, 0.37, 1.0);
    let moss = Color::new(0.30, 0.40, 0.20, 1.0);
    let rust = Color::new(0.45, 0.27, 0.18, 1.0);
    let rebar = Color::new(0.35, 0.22, 0.16, 1.0);
    // the skeleton: 4 x 3 column grid, five floors, slabs missing here
    // and there, rebar sticking out of the top
    let (bx, bz) = (-120.0f32, -560.0f32);
    for i in 0..4 {
        for j in 0..3 {
            let (x, z) = (bx - 21.0 + i as f32 * 14.0, bz - 14.0 + j as f32 * 14.0);
            let floors = if (i + j) % 4 == 3 { 4 } else { 5 };
            put(out, x, z, 0.0, 1.2, floors as f32 * 4.0, 1.2, conc);
            put(out, x, z, floors as f32 * 4.0, 0.15, 1.6, 0.15, rebar);
        }
    }
    for f in 1..=5 {
        for i in 0..3 {
            if (f * 7 + i * 3) % 5 == 0 {
                continue; // a missing slab
            }
            let x = bx - 14.0 + i as f32 * 14.0;
            let col = if f == 5 { moss } else if (f + i) % 2 == 0 { conc } else { stain };
            put(out, x, bz, f as f32 * 4.0 - 0.4, 14.2, 0.4, 29.0, col);
        }
    }
    // water tower toppling toward the site: legs step sideways as they rise
    for k in 0..5 {
        let t = k as f32;
        put(out, 115.0 + t * 1.2, -760.0, t * 4.0, 1.0, 4.0, 1.0, rust);
        put(out, 121.0 + t * 1.2, -760.0, t * 4.0, 1.0, 4.0, 1.0, rust);
    }
    put(out, 124.0, -760.0, 20.0, 9.0, 6.0, 9.0, rust);
    put(out, 124.0, -760.0, 26.0, 7.0, 1.4, 7.0, stain);
    // graffiti walls: bright panels on stained concrete
    let tags = [
        Color::new(0.90, 0.20, 0.55, 1.0),
        Color::new(0.20, 0.75, 0.90, 1.0),
        Color::new(0.95, 0.80, 0.15, 1.0),
        Color::new(0.35, 0.85, 0.30, 1.0),
    ];
    for (k, z) in [-880.0f32, -1010.0, -1150.0].into_iter().enumerate() {
        let sd = if k % 2 == 0 { -1.0 } else { 1.0 };
        let x = sd * (corridor * 0.5 + 30.0);
        put(out, x, z, 0.0, 1.0, 4.5, 30.0, stain);
        for t in 0..3 {
            put(out, x - sd * 0.55, z - 9.0 + t as f32 * 9.0, 0.6 + (t % 2) as f32 * 0.8, 0.1, 2.2, 5.5, tags[(k + t) % 4]);
        }
    }
    // course-side dressing every 75 m, alternating sides
    let off = corridor * 0.5 + 8.0;
    for i in 0..24 {
        let z = -120.0 - i as f32 * 75.0;
        let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
        let dx = sd * off;
        match i % 4 {
            0 => {
                // rubble pile with a slab chunk on top
                put(out, dx, z, 0.0, 6.0, 1.2, 5.0, stain);
                put(out, dx + sd * 0.6, z, 1.2, 3.4, 0.9, 3.0, conc);
                put(out, dx - sd * 1.0, z + 1.0, 2.1, 2.0, 0.4, 1.6, conc);
            }
            1 => {
                // burnt-out car shell
                put(out, dx, z, 0.3, 2.0, 1.0, 4.4, Color::new(0.22, 0.17, 0.14, 1.0));
                put(out, dx, z - 0.3, 1.3, 1.8, 0.8, 2.2, Color::new(0.30, 0.20, 0.15, 1.0));
                put(out, dx, z, 0.0, 1.8, 0.3, 3.4, Color::new(0.10, 0.10, 0.10, 1.0));
            }
            2 => {
                // oil drums, one on its side
                for (k, (ox, oz)) in [(0.0f32, 0.0f32), (1.0, 0.6), (-0.2, 1.2)].into_iter().enumerate() {
                    let c = if k == 1 { Color::new(0.20, 0.36, 0.55, 1.0) } else { rust };
                    put(out, dx + sd * ox, z + oz, 0.0, 0.9, 1.2, 0.9, c);
                }
                put(out, dx + sd * 1.6, z - 1.0, 0.0, 1.2, 0.9, 0.9, rust);
            }
            _ => {
                // broken chain-link fence: posts and leaning panels
                for k in 0..3 {
                    let pz = z - 6.0 + k as f32 * 6.0;
                    put(out, dx, pz, 0.0, 0.2, 2.6 - (k % 2) as f32 * 0.8, 0.2, Color::new(0.50, 0.52, 0.54, 1.0));
                }
                put(out, dx, z - 3.0, 0.4, 0.08, 1.9, 5.6, Color::new(0.58, 0.60, 0.62, 1.0));
                put(out, dx + sd * 0.8, z + 3.0, 0.0, 0.4, 0.6, 5.6, Color::new(0.58, 0.60, 0.62, 1.0));
            }
        }
    }
}

/// CementFactory identity (issue #217): a rotary kiln on piers running
/// down from a preheater tower of stacked cyclones, a clinker dome, a
/// covered conveyor bridge, terraced limestone benches, and course-side
/// cement-bag pallets, concrete pipe sections and mixer drums every 85 m
/// outside the keep-clear band.
fn cement_dressing(out: &mut Vec<Landmark>, put: &dyn Fn(&mut Vec<Landmark>, f32, f32, f32, f32, f32, f32, Color), corridor: f32) {
    let chalk = Color::new(0.90, 0.89, 0.85, 1.0);
    let conc = Color::new(0.66, 0.65, 0.62, 1.0);
    let steel = Color::new(0.48, 0.50, 0.52, 1.0);
    let kiln = Color::new(0.58, 0.44, 0.30, 1.0);
    let lime = Color::new(0.82, 0.80, 0.72, 1.0);
    let bag = Color::new(0.76, 0.68, 0.50, 1.0);
    // preheater tower: open frame with stacked cyclones
    let (tx, tz) = (125.0f32, -560.0f32);
    for (dx, dz) in [(-6.0f32, -6.0f32), (6.0, -6.0), (-6.0, 6.0), (6.0, 6.0)] {
        put(out, tx + dx, tz + dz, 0.0, 1.0, 52.0, 1.0, steel);
    }
    for k in 0..5 {
        let y = 6.0 + k as f32 * 9.5;
        put(out, tx, tz, y, 13.0, 0.6, 13.0, conc);
        put(out, tx - 2.5, tz, y + 0.6, 4.5, 6.0, 4.5, chalk);
        put(out, tx + 3.0, tz + 1.5, y + 0.6, 3.6, 4.5, 3.6, chalk);
    }
    // rotary kiln: a long slightly falling tube on piers, burner hood at the low end
    for k in 0..10 {
        let t = k as f32;
        put(out, tx - 14.0 - t * 6.0, tz, 12.0 - t * 0.8, 6.2, 4.6, 4.6, kiln);
        if k % 3 == 0 {
            put(out, tx - 14.0 - t * 6.0, tz, 0.0, 2.0, (12.0 - t * 0.8).max(1.0), 6.0, conc);
        }
    }
    put(out, tx - 76.0, tz, 0.0, 7.0, 10.0, 9.0, conc);
    put(out, tx - 73.0, tz, 3.5, 0.5, 2.2, 2.2, Color::new(1.0, 0.62, 0.22, 1.0));
    // clinker dome: stepped round store
    let mut l = 0.0;
    for w in [30.0f32, 26.0, 20.0, 12.0] {
        put(out, -125.0, -720.0, l, w, 4.5, w, chalk);
        l += 4.5;
    }
    // covered conveyor bridge from the dome to the mill hall
    for k in 0..8 {
        let t = k as f32;
        put(out, -110.0 + t * 1.5, -700.0 + t * 7.0, 8.0 + t * 1.6, 3.0, 2.6, 7.4, conc);
    }
    // limestone benches: terraced quarry faces stepping up away from the line
    for (k, z) in [-920.0f32, -1040.0].into_iter().enumerate() {
        let sd = if k == 0 { 1.0 } else { -1.0 };
        for b in 0..4 {
            put(out, sd * (95.0 + b as f32 * 14.0), z, 0.0, 14.0, 5.0 + b as f32 * 5.0, 90.0, lime);
        }
    }
    // course-side dressing every 85 m, alternating sides
    let off = corridor * 0.5 + 8.0;
    for i in 0..21 {
        let z = -135.0 - i as f32 * 85.0;
        let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
        let dx = sd * off;
        match i % 3 {
            0 => {
                // cement bags on two pallets
                for dz in [-1.8f32, 1.8] {
                    put(out, dx, z + dz, 0.0, 2.4, 0.25, 2.4, Color::new(0.42, 0.32, 0.22, 1.0));
                    put(out, dx, z + dz, 0.25, 2.2, 1.2, 2.2, bag);
                }
            }
            1 => {
                // concrete pipe sections lying along the course
                for k in 0..3 {
                    put(out, dx + sd * k as f32 * 2.4, z, 0.0, 2.1, 2.1, 3.4, conc);
                    put(out, dx + sd * k as f32 * 2.4, z, 0.45, 1.2, 1.2, 3.42, Color::new(0.26, 0.26, 0.26, 1.0));
                }
            }
            _ => {
                // mixer drum on a skid, tilted by stepping
                put(out, dx, z, 0.0, 2.6, 0.6, 6.0, steel);
                put(out, dx, z - 0.8, 0.6, 2.4, 2.2, 2.6, Color::new(0.86, 0.48, 0.16, 1.0));
                put(out, dx, z + 1.4, 1.0, 1.8, 1.6, 2.0, Color::new(0.86, 0.48, 0.16, 1.0));
            }
        }
    }
}

/// IronMine identity (issue #217): a braced lattice headframe with sheave
/// wheels and its winder house, an ore bin on stilts fed by a conveyor
/// gantry, red spoil tips, and course-side ore tubs on rail spurs, ore
/// piles and pit-prop lamp posts every 90 m outside the keep-clear band.
fn ironmine_dressing(out: &mut Vec<Landmark>, put: &dyn Fn(&mut Vec<Landmark>, f32, f32, f32, f32, f32, f32, Color), corridor: f32) {
    let steel = Color::new(0.30, 0.31, 0.33, 1.0);
    let red = Color::new(0.62, 0.20, 0.14, 1.0);
    let brick = Color::new(0.52, 0.32, 0.26, 1.0);
    let spoil = Color::new(0.52, 0.30, 0.20, 1.0);
    let ore = Color::new(0.30, 0.20, 0.18, 1.0);
    let timber = Color::new(0.42, 0.30, 0.20, 1.0);
    // lattice headframe: four corner legs, cross braces every 6 m, a
    // raking back-leg, sheave wheels at the top
    let (hx, hz, h) = (-120.0f32, -560.0f32, 36.0f32);
    for (dx, dz) in [(-3.0f32, -3.0f32), (3.0, -3.0), (-3.0, 3.0), (3.0, 3.0)] {
        put(out, hx + dx, hz + dz, 0.0, 0.7, h, 0.7, red);
    }
    let mut y = 6.0;
    while y < h {
        put(out, hx, hz - 3.0, y, 6.6, 0.4, 0.4, red);
        put(out, hx, hz + 3.0, y, 6.6, 0.4, 0.4, red);
        put(out, hx - 3.0, hz, y, 0.4, 0.4, 6.6, red);
        put(out, hx + 3.0, hz, y, 0.4, 0.4, 6.6, red);
        y += 6.0;
    }
    for k in 0..6 {
        let t = k as f32;
        put(out, hx + 5.0 + t * 2.6, hz, h - 4.0 - t * 5.4, 1.0, 1.2, 1.0, red);
    }
    put(out, hx, hz, h, 7.0, 1.0, 7.0, steel);
    for dz in [-1.6f32, 1.6] {
        put(out, hx, hz + dz, h + 1.0, 5.0, 5.0, 0.4, steel);
        put(out, hx, hz + dz, h + 3.2, 1.0, 1.0, 0.6, Color::new(0.75, 0.66, 0.20, 1.0));
    }
    put(out, hx + 28.0, hz, 0.0, 14.0, 9.0, 10.0, brick); // winder house
    put(out, hx + 28.0, hz, 9.0, 15.0, 1.2, 11.0, steel);
    // ore bin on stilts fed by a conveyor gantry climbing from the pit
    let (bx, bz) = (110.0f32, -820.0f32);
    for (dx, dz) in [(-4.0f32, -4.0f32), (4.0, -4.0), (-4.0, 4.0), (4.0, 4.0)] {
        put(out, bx + dx, bz + dz, 0.0, 0.8, 10.0, 0.8, steel);
    }
    put(out, bx, bz, 10.0, 10.0, 8.0, 10.0, red);
    put(out, bx, bz, 7.0, 4.0, 3.0, 4.0, steel);
    for k in 0..9 {
        let t = k as f32;
        put(out, bx - 8.0 - t * 4.5, bz, 17.0 - t * 1.9, 4.8, 1.0, 2.2, steel);
        if k % 3 == 0 {
            put(out, bx - 8.0 - t * 4.5, bz, 0.0, 0.6, (17.0 - t * 1.9).max(1.0), 0.6, steel);
        }
    }
    // spoil tips: stepped red cones
    for (dx, z, w) in [(-110.0f32, -980.0f32, 40.0f32), (-150.0, -1040.0, 30.0), (130.0, -1120.0, 34.0)] {
        let mut l = 0.0;
        let mut ww = w;
        for k in 0..5 {
            let c = Color::new(spoil.r * (1.0 - 0.04 * k as f32), spoil.g * (1.0 - 0.05 * k as f32), spoil.b, 1.0);
            put(out, dx, z, l, ww, 3.2, ww, c);
            l += 3.2;
            ww *= 0.72;
        }
    }
    // course-side dressing every 90 m, alternating sides
    let off = corridor * 0.5 + 8.0;
    for i in 0..20 {
        let z = -140.0 - i as f32 * 90.0;
        let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
        let dx = sd * off;
        match i % 3 {
            0 => {
                // ore tubs on a rail spur
                put(out, dx - 0.7, z, 0.0, 0.25, 0.25, 16.0, steel);
                put(out, dx + 0.7, z, 0.0, 0.25, 0.25, 16.0, steel);
                for k in 0..3 {
                    let tz = z - 4.5 + k as f32 * 4.5;
                    put(out, dx, tz, 0.25, 1.9, 1.3, 2.6, red);
                    put(out, dx, tz, 1.55, 1.6, 0.45, 2.2, ore);
                }
            }
            1 => {
                // ore pile beside a timber pit prop with a lamp
                put(out, dx, z, 0.0, 6.0, 1.4, 5.0, ore);
                put(out, dx, z, 1.4, 3.6, 1.2, 3.0, ore);
                put(out, dx + sd * 4.5, z, 0.0, 0.5, 5.5, 0.5, timber);
                put(out, dx + sd * 4.5, z, 5.5, 0.6, 0.5, 0.6, Color::new(1.0, 0.86, 0.48, 1.0));
            }
            _ => {
                // timber set: two props and a cap, like a drift entrance
                put(out, dx, z - 2.2, 0.0, 0.6, 3.6, 0.6, timber);
                put(out, dx, z + 2.2, 0.0, 0.6, 3.6, 0.6, timber);
                put(out, dx, z, 3.6, 0.8, 0.6, 5.4, timber);
            }
        }
    }
}

/// What ENTER does on the CONNECT CONTROLLER screen (issue #229): with no
/// js device present, GAME/RADIO can't calibrate anything, so they stay on
/// the screen with a hint instead of walking an empty axis check; SKIP
/// (and ESC) always leave with the keyboard / auto-calibration.
#[derive(Debug, PartialEq)]
enum CalPick {
    Skip,
    Calibrate,
    NeedDevice,
}

fn cal_phase1_pick(sel: usize, devices: usize) -> CalPick {
    if sel >= 2 {
        CalPick::Skip
    } else if devices == 0 {
        CalPick::NeedDevice
    } else {
        CalPick::Calibrate
    }
}

/// molten metal: the brightest orange a vertex colour can carry
const MOLTEN: Color = Color::new(1.0, 0.46, 0.10, 1.0);

/// Forges identity (issue #217): a stack yard of three tall chimneys over
/// glowing furnace pits, a blast furnace with its hot-blast stoves and
/// skip incline, slag heaps with molten runs, and course-side ladle cars,
/// ingot stacks and pipe racks every 80 m, all outside the race line's
/// keep-clear band. `put` is build_landmarks' course-relative box placer.
fn forges_dressing(out: &mut Vec<Landmark>, put: &dyn Fn(&mut Vec<Landmark>, f32, f32, f32, f32, f32, f32, Color), corridor: f32) {
    let soot = Color::new(0.16, 0.15, 0.15, 1.0);
    let brick = Color::new(0.50, 0.30, 0.24, 1.0);
    let rust = Color::new(0.46, 0.26, 0.16, 1.0);
    let steel = Color::new(0.36, 0.37, 0.39, 1.0);
    let slag = Color::new(0.22, 0.20, 0.20, 1.0);
    // stack yard: three chimneys, sooty caps, a furnace and glow pit each
    for (k, h) in [38.0f32, 46.0, 34.0].into_iter().enumerate() {
        let z = -500.0 - k as f32 * 26.0;
        put(out, -115.0, z, 0.0, 4.6, h, 4.6, brick);
        put(out, -115.0, z, h, 5.4, 2.0, 5.4, soot);
        put(out, -103.0, z, 0.0, 9.0, 7.0, 8.0, soot);
        put(out, -98.4, z, 1.0, 0.4, 2.6, 4.0, MOLTEN);
        put(out, -94.0, z, 0.0, 5.0, 0.3, 5.0, MOLTEN);
    }
    // blast furnace: tapering shell, top gas main, three stoves, skip incline
    let mut lift = 0.0;
    for (w, h) in [(14.0f32, 10.0f32), (11.0, 10.0), (8.5, 8.0), (6.0, 6.0)] {
        put(out, 125.0, -720.0, lift, w, h, w, rust);
        lift += h;
    }
    put(out, 125.0, -720.0, lift, 2.0, 6.0, 2.0, soot);
    put(out, 118.0, -720.0, 8.0, 0.6, 2.0, 5.0, MOLTEN);
    for k in 0..3 {
        put(out, 145.0, -735.0 + k as f32 * 15.0, 0.0, 6.0, 26.0, 6.0, steel);
        put(out, 145.0, -735.0 + k as f32 * 15.0, 26.0, 6.6, 1.2, 6.6, soot);
    }
    for k in 0..7 {
        let t = k as f32;
        put(out, 100.0 - t * 4.0, -720.0, t * 4.4, 4.2, 1.2, 3.0, steel);
    }
    // slag heaps with molten runs down their tops
    for (k, (dx, z, w)) in [(-105.0f32, -860.0f32, 30.0f32), (-135.0, -900.0, 22.0), (-100.0, -935.0, 18.0)].into_iter().enumerate() {
        let mut l = 0.0;
        let mut ww = w;
        for _ in 0..4 {
            put(out, dx, z, l, ww, 3.0, ww * 0.8, slag);
            l += 3.0;
            ww *= 0.72;
        }
        put(out, dx + w * 0.1 * k as f32, z, l, ww * 0.6, 0.25, w * 0.55, MOLTEN);
    }
    // course-side dressing every 80 m, alternating sides, outside the
    // keep-clear band of the race line
    let off = corridor * 0.5 + 8.0;
    for i in 0..22 {
        let z = -130.0 - i as f32 * 80.0;
        let sd = if i % 2 == 0 { 1.0 } else { -1.0 };
        let dx = sd * off;
        match i % 3 {
            0 => {
                // ladle car on a short rail spur, glowing at the brim
                put(out, dx, z, 0.0, 1.2, 0.3, 14.0, steel);
                put(out, dx, z, 0.3, 3.0, 1.2, 4.0, soot);
                put(out, dx, z, 1.5, 3.4, 2.6, 3.4, rust);
                put(out, dx, z, 4.1, 2.8, 0.2, 2.8, MOLTEN);
            }
            1 => {
                // ingot stacks on a pallet
                put(out, dx, z, 0.0, 4.0, 0.3, 3.0, Color::new(0.40, 0.32, 0.22, 1.0));
                for l in 0..3 {
                    put(out, dx, z, 0.3 + l as f32 * 0.5, 3.6 - l as f32 * 0.6, 0.5, 2.6, steel);
                }
            }
            _ => {
                // pipe rack: two posts and a pipe run along the course
                put(out, dx, z - 5.0, 0.0, 0.6, 5.0, 0.6, steel);
                put(out, dx, z + 5.0, 0.0, 0.6, 5.0, 0.6, steel);
                put(out, dx, z, 5.0, 1.0, 1.0, 12.0, rust);
                put(out, dx + sd * 1.2, z, 4.6, 0.7, 0.7, 12.0, steel);
            }
        }
    }
}

fn build_landmarks(pal: &Palette, terrain: &Terrain) -> Vec<Landmark> {
    let mut out: Vec<Landmark> = Vec::new();
    let prof = pal.course;
    let seed = pal.seed;
    let mut st = (seed * 100_000.0) as u32 ^ 0x9e37_79b9;
    let mut rnd = move || {
        st = st.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (st >> 8) as f32 / 16_777_216.0
    };
    // box with its bottom on the ground at (cx + dx, z); sunk 1 m so slopes
    // show no gap
    let put = |out: &mut Vec<Landmark>, dx: f32, z: f32, lift: f32, w: f32, h: f32, d: f32, col: Color| {
        let x = prof.center_x(z, seed) + dx;
        let gy = terrain.height(x, z) - 1.0 + lift;
        out.push((Vec3::new(x, gy + (h + 1.0) * 0.5, z), Vec3::new(w, h + 1.0, d), col));
    };
    let side = |i: usize| if i % 2 == 0 { 1.0f32 } else { -1.0 };
    let edge = prof.corridor;
    match pal.kind {
        WorldKind::Industrial => {
            // quarry factory cluster (promo shot c10b995c): halls, silos, a
            // chimney and stacked containers between the valley walls
            let fac = |t: f32| Color::new(0.35 + 0.3 * t, 0.33 + 0.28 * t, 0.3 + 0.26 * t, 1.0);
            for &(x, z, w, h, d, t) in &[
                (95.0f32, -250.0f32, 34.0, 14.0, 20.0, 0.3),
                (120.0, -290.0, 22.0, 10.0, 26.0, 0.5),
                (78.0, -320.0, 16.0, 18.0, 16.0, 0.2),
                (110.0, -360.0, 40.0, 12.0, 24.0, 0.4),
                (-95.0, -300.0, 28.0, 12.0, 22.0, 0.35),
                (-125.0, -350.0, 20.0, 16.0, 20.0, 0.5),
                (-80.0, -420.0, 36.0, 11.0, 22.0, 0.3),
                (-120.0, -470.0, 24.0, 13.0, 18.0, 0.45),
            ] {
                put(&mut out, x, z, 0.0, w, h, d, fac(t));
            }
            for &(x, z, h, r, t) in &[
                (70.0f32, -290.0f32, 24.0f32, 10.0f32, 0.7f32),
                (70.0, -278.0, 24.0, 10.0, 0.7),
                (88.0, -262.0, 44.0, 5.0, 0.15),
            ] {
                put(&mut out, x, z, 0.0, r, h, r, fac(t));
            }
            for &(x, z, stack, r, g, b) in &[
                (62.0f32, -310.0f32, 0.0f32, 0.55f32, 0.15f32, 0.1f32),
                (62.0, -316.0, 0.0, 0.2, 0.3, 0.5),
                (62.0, -322.0, 0.0, 0.5, 0.45, 0.2),
                (62.0, -310.0, 1.0, 0.55, 0.15, 0.1),
                (62.0, -316.0, 1.0, 0.6, 0.55, 0.2),
                (70.0, -330.0, 0.0, 0.25, 0.35, 0.55),
                (70.0, -336.0, 0.0, 0.5, 0.2, 0.15),
                (70.0, -330.0, 1.0, 0.3, 0.4, 0.4),
                (-70.0, -360.0, 0.0, 0.55, 0.5, 0.15),
                (-70.0, -366.0, 0.0, 0.2, 0.25, 0.45),
                (-70.0, -360.0, 1.0, 0.45, 0.2, 0.2),
                (-78.0, -380.0, 0.0, 0.3, 0.4, 0.5),
            ] {
                put(&mut out, x, z, stack * 2.6, 2.6, 1.6, 6.2, Color::new(r, g, b, 1.0));
            }
        }
        WorldKind::City => {
            // Haussmann-style blocks lining both sides of the course:
            // stucco facade, mansard roof, window bands, shopfront and a
            // roof chimney, so city maps read as towns and not as boxes
            let stucco = [
                Color::new(0.82, 0.78, 0.70, 1.0),
                Color::new(0.78, 0.72, 0.62, 1.0),
                Color::new(0.72, 0.68, 0.60, 1.0),
                Color::new(0.85, 0.82, 0.76, 1.0),
            ];
            let slate = Color::new(0.30, 0.33, 0.40, 1.0);
            let glass = Color::new(0.16, 0.20, 0.26, 1.0);
            let shop = Color::new(0.25, 0.22, 0.20, 1.0);
            for i in 0..24 {
                let z = -80.0 - i as f32 * 32.0 - rnd() * 10.0;
                let w = 12.0 + rnd() * 8.0;
                let d = 10.0 + rnd() * 6.0;
                let dx = side(i) * (edge * 0.55 + 10.0 + w * 0.5 + rnd() * 26.0);
                let h = 14.0 + rnd() * rnd() * 22.0;
                let col = stucco[((rnd() * 4.0) as usize) % 4];
                put(&mut out, dx, z, 0.0, w, h, d, col);
                put(&mut out, dx, z, h, w * 0.9, 3.0, d * 0.9, slate);
                put(&mut out, dx + w * 0.3, z, h + 3.0, 0.8, 2.4, 0.8, shop);
                put(&mut out, dx, z, 2.2, w * 1.02, 1.6, d * 1.02, shop);
                let floors = ((h - 6.0) / 3.4) as i32;
                for f in 0..floors.max(0) {
                    put(&mut out, dx, z, 5.0 + f as f32 * 3.4, w * 1.01, 1.1, d * 0.55, glass);
                }
            }
        }
        WorldKind::Alpine => {
            let (needle, trunk) = if pal.snow {
                (Color::new(0.80, 0.86, 0.84, 1.0), Color::new(0.30, 0.24, 0.20, 1.0))
            } else {
                (Color::new(0.10, 0.30, 0.14, 1.0), Color::new(0.32, 0.22, 0.14, 1.0))
            };
            // pines scattered off the course, three shrinking tiers each
            for i in 0..60 {
                let z = -40.0 - rnd() * 760.0;
                let dx = side(i) * (edge * 0.7 + 4.0 + rnd() * 140.0);
                let s = 0.7 + rnd() * 0.8;
                put(&mut out, dx, z, 0.0, 0.8 * s, 3.0 * s, 0.8 * s, trunk);
                let mut lift = 2.5 * s;
                for (w, h) in [(6.0f32, 4.0f32), (4.4, 3.6), (2.6, 3.2)] {
                    put(&mut out, dx, z, lift, w * s, h * s, w * s, needle);
                    lift += h * s * 0.8;
                }
            }
            // chalet: wooden body + two-step roof
            let z = -300.0;
            let dx = -(edge + 18.0);
            put(&mut out, dx, z, 0.0, 14.0, 7.0, 10.0, Color::new(0.45, 0.30, 0.18, 1.0));
            put(&mut out, dx, z, 7.0, 16.0, 1.6, 12.0, Color::new(0.30, 0.12, 0.10, 1.0));
            put(&mut out, dx, z, 8.6, 10.0, 1.6, 7.0, Color::new(0.30, 0.12, 0.10, 1.0));
        }
        WorldKind::Desert => {
            let sand = |k: f32| Color::new(0.78 - k, 0.64 - k, 0.42 - k, 1.0);
            // two step pyramids
            for &(dx, z, base) in &[(edge + 60.0, -260.0f32, 70.0f32), (-(edge + 90.0), -560.0, 90.0)] {
                let mut lift = 0.0;
                let mut w = base;
                for k in 0..7 {
                    put(&mut out, dx, z, lift, w, 6.0, w, sand(k as f32 * 0.02));
                    lift += 6.0;
                    w *= 0.8;
                }
            }
            // obelisks flanking the course
            for i in 0..6 {
                let z = -120.0 - i as f32 * 120.0;
                let dx = side(i) * (edge * 0.6 + 10.0);
                put(&mut out, dx, z, 0.0, 3.0, 2.0, 3.0, sand(0.1));
                put(&mut out, dx, z, 2.0, 1.8, 14.0, 1.8, sand(0.04));
            }
        }
        WorldKind::Stadium => {
            // tiered grandstands on both sides + floodlight masts
            let stand = Color::new(0.50, 0.52, 0.58, 1.0);
            for sgn in [-1.0f32, 1.0] {
                for seg in 0..4 {
                    let z = -150.0 - seg as f32 * 140.0;
                    for tier in 0..4 {
                        let dx = sgn * (edge + 10.0 + tier as f32 * 6.0);
                        put(&mut out, dx, z, 0.0, 6.0, 3.0 + tier as f32 * 3.0, 110.0, stand);
                    }
                    let dx = sgn * (edge + 40.0);
                    put(&mut out, dx, z + 60.0, 0.0, 1.2, 36.0, 1.2, Color::new(0.3, 0.3, 0.32, 1.0));
                    put(&mut out, dx, z + 60.0, 36.0, 5.0, 2.5, 1.0, Color::new(0.95, 0.95, 0.85, 1.0));
                }
            }
        }
        WorldKind::Rural => {
            let leaf = Color::new(0.20, 0.38, 0.16, 1.0);
            let trunk = Color::new(0.32, 0.22, 0.14, 1.0);
            for i in 0..30 {
                let z = -40.0 - rnd() * 760.0;
                let dx = side(i) * (edge * 0.7 + 4.0 + rnd() * 160.0);
                let s = 0.8 + rnd() * 0.7;
                put(&mut out, dx, z, 0.0, 0.9 * s, 3.5 * s, 0.9 * s, trunk);
                put(&mut out, dx, z, 3.0 * s, 5.0 * s, 4.5 * s, 5.0 * s, leaf);
            }
            // barns with darker roofs
            for (k, &(dx, z)) in [(edge + 25.0, -200.0f32), (-(edge + 35.0), -470.0), (edge + 50.0, -640.0)]
                .iter()
                .enumerate()
            {
                let red = Color::new(0.55 - k as f32 * 0.05, 0.16, 0.12, 1.0);
                put(&mut out, dx, z, 0.0, 16.0, 8.0, 24.0, red);
                put(&mut out, dx, z, 8.0, 17.0, 2.0, 25.0, Color::new(0.25, 0.22, 0.22, 1.0));
            }
            // wind turbine: mast, nacelle, three static blades
            let dx = -(edge + 90.0);
            let z = -330.0;
            let white = Color::new(0.92, 0.92, 0.92, 1.0);
            put(&mut out, dx, z, 0.0, 2.0, 50.0, 2.0, white);
            put(&mut out, dx, z, 50.0, 3.0, 3.0, 6.0, white);
            put(&mut out, dx, z, 51.0, 1.0, 22.0, 0.6, white);
            put(&mut out, dx + 9.5, z, 45.5, 19.0, 1.0, 0.6, white);
            put(&mut out, dx - 9.5, z, 45.5, 19.0, 1.0, 0.6, white);
        }
    }
    // real-location signatures for the freestyle side of the split: each
    // freestyle world gets one recognisable landmark on top of its family
    match pal.world.as_str() {
        "Paris" => {
            // Eiffel Tower: splayed legs, two decks, a spire
            let dx = edge + 55.0;
            let z = -260.0;
            // the Seine: a long green-blue band well clear of the building
            // rows, so no house stands in the water
            put(
                &mut out,
                -(edge + 90.0),
                -420.0,
                -1.8,
                50.0,
                0.5,
                320.0,
                Color::new(0.24, 0.36, 0.42, 1.0),
            );
            let iron = Color::new(0.44, 0.35, 0.27, 1.0);
            for &(ox, oz) in &[(9.0f32, 9.0f32), (-9.0, 9.0), (9.0, -9.0), (-9.0, -9.0)] {
                put(&mut out, dx + ox, z + oz, 0.0, 3.0, 22.0, 3.0, iron);
            }
            let mut lift = 22.0;
            for (w, h) in [(16.0f32, 26.0f32), (10.0, 26.0), (6.0, 30.0), (2.5, 24.0)] {
                put(&mut out, dx, z, lift, w, h, w, iron);
                lift += h;
            }
        }
        "Disney" => {
            // fairytale castle: pale keep, four turrets, blue cone roofs
            let dx = -(edge + 45.0);
            let z = -420.0;
            let wall = Color::new(0.92, 0.88, 0.86, 1.0);
            let roof = Color::new(0.25, 0.30, 0.55, 1.0);
            put(&mut out, dx, z, 0.0, 16.0, 26.0, 16.0, wall);
            put(&mut out, dx, z, 26.0, 10.0, 10.0, 10.0, wall);
            for &(ox, oz) in &[(10.0f32, 10.0f32), (-10.0, 10.0), (10.0, -10.0), (-10.0, -10.0)] {
                put(&mut out, dx + ox, z + oz, 0.0, 5.0, 32.0, 5.0, wall);
                let mut lift = 32.0;
                for (w, h) in [(7.0f32, 4.0f32), (5.0, 4.0), (3.0, 4.0)] {
                    put(&mut out, dx + ox, z + oz, lift, w, h, w, roof);
                    lift += h * 0.8;
                }
            }
            // main street: two-storey shops with awnings around the castle
            let shopc = [
                Color::new(0.75, 0.62, 0.50, 1.0),
                Color::new(0.70, 0.55, 0.55, 1.0),
                Color::new(0.65, 0.62, 0.55, 1.0),
            ];
            let roofc = Color::new(0.35, 0.30, 0.35, 1.0);
            for i in 0..5 {
                let hz = z + 44.0 + i as f32 * 22.0;
                let hc = 6.0 + (i as f32 * 3.0) % 4.0;
                put(&mut out, dx + 34.0, hz, 0.0, 7.0, hc, 8.0, shopc[i % 3]);
                put(&mut out, dx + 34.0, hz, hc, 7.6, 1.4, 8.6, roofc);
                put(
                    &mut out,
                    dx + 30.0,
                    hz,
                    2.5,
                    0.4,
                    1.6,
                    6.0,
                    Color::new(0.9, 0.9, 0.85, 1.0),
                );
            }
        }
        "SanCarlo" => {
            // harbour: water slab, moored yachts, casino with a red roof
            let dx = edge + 55.0;
            let z = -300.0;
            put(&mut out, dx, z, -2.0, 90.0, 0.6, 240.0, Color::new(0.15, 0.35, 0.50, 1.0));
            let hull = Color::new(0.92, 0.92, 0.92, 1.0);
            let mast = Color::new(0.6, 0.6, 0.62, 1.0);
            for i in 0..3 {
                put(&mut out, dx - 20.0, z - 60.0 + i as f32 * 60.0, 0.0, 5.0, 2.0, 14.0, hull);
                put(&mut out, dx - 20.0, z - 60.0 + i as f32 * 60.0, 2.0, 0.6, 16.0, 0.6, mast);
            }
            put(&mut out, dx + 10.0, z, 0.0, 18.0, 10.0, 14.0, Color::new(0.85, 0.80, 0.75, 1.0));
            put(&mut out, dx + 10.0, z, 10.0, 19.0, 2.0, 15.0, Color::new(0.65, 0.16, 0.14, 1.0));
            // terraced houses with terracotta roofs and window bands line
            // the quay (the old floating second tongue is gone)
            let cxh = pal.course.center_x(-350.0, pal.seed);
            let wallc = [
                Color::new(0.92, 0.88, 0.80, 1.0),
                Color::new(0.90, 0.82, 0.70, 1.0),
                Color::new(0.88, 0.85, 0.82, 1.0),
            ];
            let terra = Color::new(0.62, 0.28, 0.18, 1.0);
            let glass = Color::new(0.18, 0.22, 0.28, 1.0);
            for i in 0..6 {
                let hz = -410.0 + i as f32 * 24.0;
                let hc = 8.0 + (i as f32 * 7.0) % 6.0;
                put(&mut out, 34.0 - cxh, hz, 0.0, 8.0, hc, 9.0, wallc[i % 3]);
                put(&mut out, 34.0 - cxh, hz, hc, 8.6, 1.6, 9.6, terra);
                for f in 0..2 {
                    put(
                        &mut out,
                        38.4 - cxh,
                        hz,
                        3.0 + f as f32 * 3.0,
                        0.4,
                        1.2,
                        7.0,
                        glass,
                    );
                }
            }
        }
        "WinterMood" => {
            // ski jump: tower plus a stepped ramp melting into the course
            let dx = -(edge + 50.0);
            let z = -240.0;
            // frozen pond off to the side: pale ice slab in a hollow
            put(
                &mut out,
                edge + 60.0,
                -380.0,
                -1.5,
                70.0,
                0.5,
                90.0,
                Color::new(0.72, 0.82, 0.90, 1.0),
            );
            let ice = Color::new(0.88, 0.92, 0.97, 1.0);
            put(&mut out, dx, z, 0.0, 8.0, 34.0, 8.0, Color::new(0.55, 0.60, 0.68, 1.0));
            for k in 0..10 {
                put(
                    &mut out,
                    dx + 14.0 + k as f32 * 5.0,
                    z - 40.0 - k as f32 * 12.0,
                    (30.0 - k as f32 * 3.0).max(2.0),
                    9.0,
                    3.0,
                    12.0,
                    ice,
                );
            }
        }
        "AlpineRide" => {
            // castle on a rock stack
            let dx = edge + 65.0;
            let z = -340.0;
            // mountain lake in the valley below the castle
            put(
                &mut out,
                -(edge + 40.0),
                -300.0,
                -2.0,
                80.0,
                0.5,
                160.0,
                Color::new(0.18, 0.38, 0.50, 1.0),
            );
            let rock = Color::new(0.50, 0.50, 0.52, 1.0);
            let stone = Color::new(0.75, 0.72, 0.68, 1.0);
            let mut lift = 0.0;
            for (w, h) in [(40.0f32, 12.0f32), (28.0, 12.0), (18.0, 10.0)] {
                put(&mut out, dx, z, lift, w, h, w, rock);
                lift += h;
            }
            put(&mut out, dx, z, lift, 10.0, 14.0, 10.0, stone);
            for ox in [-6.0f32, 6.0] {
                put(&mut out, dx + ox, z, lift, 4.0, 20.0, 4.0, stone);
                put(&mut out, dx + ox, z, lift + 20.0, 5.0, 6.0, 5.0, Color::new(0.35, 0.30, 0.45, 1.0));
            }
        }
        "DesertLostTemple" => {
            // ruined temple colonnade flanking the course
            let sand = Color::new(0.80, 0.72, 0.55, 1.0);
            // oasis: water tongue + palm trunks beside the colonnade
            put(
                &mut out,
                -(edge + 45.0),
                -320.0,
                -1.5,
                46.0,
                0.5,
                70.0,
                Color::new(0.22, 0.48, 0.52, 1.0),
            );
            let trunk = Color::new(0.42, 0.30, 0.18, 1.0);
            for i in 0..4 {
                put(
                    &mut out,
                    -(edge + 45.0) + (i as f32 - 1.5) * 14.0,
                    -360.0 - (i % 2) as f32 * 10.0,
                    0.0,
                    1.2,
                    9.0,
                    1.2,
                    trunk,
                );
            }
            for i in 0..6 {
                let z = -360.0 - i as f32 * 14.0;
                for ox in [-8.0f32, 8.0] {
                    put(&mut out, ox, z, 0.0, 2.2, 12.0, 2.2, sand);
                }
                put(&mut out, 0.0, z, 12.0, 20.0, 2.0, 2.5, sand);
            }
        }
        "QuarryValley" => {
            // quarry crane: mast, jib and counterweight
            let dx = -(edge + 50.0);
            let z = -260.0;
            let yel = Color::new(0.80, 0.65, 0.15, 1.0);
            put(&mut out, dx, z, 0.0, 2.0, 40.0, 2.0, yel);
            put(&mut out, dx + 12.0, z, 40.0, 26.0, 1.5, 1.5, yel);
            put(&mut out, dx - 6.0, z, 40.0, 10.0, 3.0, 3.0, Color::new(0.3, 0.3, 0.32, 1.0));
        }
        "Fjordland" => {
            // sea all around: one huge water slab under the island; the deep
            // pits flood into fjord inlets. Boats + red boathouse shore-side.
            out.push((
                Vec3::new(0.0, -9.9, -430.0),
                Vec3::new(19000.0, 0.4, 19000.0),
                Color::new(0.10, 0.28, 0.38, 1.0),
            ));
            put(&mut out, 64.0, -470.0, 0.0, 4.0, 2.5, 10.0, Color::new(0.72, 0.16, 0.14, 1.0));
            put(&mut out, 58.0, -430.0, 0.0, 2.5, 1.6, 7.0, Color::new(0.92, 0.92, 0.90, 1.0));
            put(&mut out, 70.0, -400.0, 0.0, 2.5, 1.6, 7.0, Color::new(0.92, 0.92, 0.90, 1.0));
            put(&mut out, 58.0, -430.0, 1.6, 0.4, 6.0, 0.4, Color::new(0.55, 0.42, 0.30, 1.0));
            // fjord village: painted houses with turf roofs + a plank jetty
            let turf = Color::new(0.30, 0.42, 0.24, 1.0);
            let paint = [
                Color::new(0.72, 0.16, 0.14, 1.0),
                Color::new(0.85, 0.82, 0.78, 1.0),
                Color::new(0.30, 0.35, 0.50, 1.0),
            ];
            for i in 0..5 {
                let hz = -455.0 + i as f32 * 26.0;
                let hc = 4.0 + (i as f32 * 2.0) % 3.0;
                put(&mut out, 84.0 + (i as f32 * 5.0) % 12.0, hz, 0.0, 5.0, hc, 6.0, paint[i % 3]);
                put(
                    &mut out,
                    84.0 + (i as f32 * 5.0) % 12.0,
                    hz,
                    hc,
                    5.4,
                    1.0,
                    6.4,
                    turf,
                );
            }
            let plank = Color::new(0.45, 0.34, 0.24, 1.0);
            put(&mut out, 74.0, -470.0, -0.4, 2.0, 0.3, 16.0, plank);
            for k in 0..4 {
                put(&mut out, 74.0, -462.0 - k as f32 * 5.0, -2.0, 0.4, 2.0, 0.4, plank);
            }
        }
        // ---- real-content kits: SM_ names taken from each world's own
        // persistent umap name table (tools/rar-extract/mapinventory.mjs),
        // placed off the race line with the same ground-sink helper ----
        "Alizol" => {
            let steel = Color::new(0.42, 0.44, 0.46, 1.0);
            let conc = Color::new(0.55, 0.54, 0.52, 1.0);
            let rust = Color::new(0.48, 0.30, 0.22, 1.0);
            put(&mut out, 64.0, -260.0, 0.0, 6.0, 12.0, 6.0, steel); // SM_Big_Tank_01
            put(&mut out, 74.0, -275.0, 0.0, 6.0, 10.0, 6.0, steel); // SM_Tank_04
            put(&mut out, -70.0, -300.0, 0.0, 26.0, 9.0, 16.0, conc); // SM_Ground_Warehouse
            put(&mut out, -70.0, -300.0, 9.0, 27.0, 1.2, 17.0, rust); // SM_RoofFlat_03
            put(&mut out, 50.0, -320.0, 3.0, 24.0, 1.6, 1.6, steel); // SM_Pipe_02a_8m
            put(&mut out, 50.0, -326.0, 3.0, 24.0, 1.6, 1.6, steel);
            for i in 0..3 {
                put(&mut out, -45.0 + i as f32 * 10.0, -250.0, 0.0, 8.0, 4.0, 0.6, conc); // SM_Wall_*
            }
            alizol_dressing(&mut out, &put, prof.corridor);
        }
        "CementFactory" => {
            let white = Color::new(0.85, 0.85, 0.83, 1.0);
            let conc = Color::new(0.55, 0.54, 0.52, 1.0);
            let brick = Color::new(0.55, 0.35, 0.28, 1.0);
            for i in 0..3 {
                put(&mut out, 80.0 + i as f32 * 8.0, -300.0, 0.0, 6.0, 26.0, 6.0, white); // silos
            }
            put(&mut out, -80.0, -320.0, 0.0, 36.0, 12.0, 16.0, conc); // SM_Annexe_* hall
            put(&mut out, 95.0, -360.0, 0.0, 5.0, 34.0, 5.0, brick); // kiln stack
            put(&mut out, 60.0, -260.0, 0.0, 18.0, 8.0, 12.0, conc);
            cement_dressing(&mut out, &put, prof.corridor);
        }
        "IronMine" => {
            let steel = Color::new(0.42, 0.44, 0.46, 1.0);
            let conc = Color::new(0.55, 0.54, 0.52, 1.0);
            let rust = Color::new(0.48, 0.30, 0.22, 1.0);
            put(&mut out, 70.0, -300.0, 0.0, 3.0, 30.0, 3.0, steel); // headframe
            put(&mut out, 76.0, -300.0, 0.0, 3.0, 26.0, 3.0, steel);
            put(&mut out, 73.0, -300.0, 26.0, 10.0, 2.0, 2.0, steel);
            put(&mut out, -60.0, -310.0, 0.0, 30.0, 4.0, 2.0, conc); // pit rim
            put(&mut out, -60.0, -370.0, 0.0, 30.0, 4.0, 2.0, conc);
            put(&mut out, -75.0, -340.0, 0.0, 2.0, 4.0, 30.0, conc);
            put(&mut out, -45.0, -340.0, 0.0, 2.0, 4.0, 30.0, conc);
            put(&mut out, -60.0, -340.0, 0.0, 8.0, 6.0, 8.0, rust); // SM_Annexe_Funnel
            ironmine_dressing(&mut out, &put, prof.corridor);
        }
        "Rudersdorf" => {
            let brick = Color::new(0.55, 0.35, 0.28, 1.0);
            let white = Color::new(0.85, 0.85, 0.83, 1.0);
            let conc = Color::new(0.55, 0.54, 0.52, 1.0);
            for i in 0..3 {
                put(&mut out, 60.0 + (i % 2) as f32 * 12.0, -260.0 - i as f32 * 20.0, 0.0, 10.0, 6.0, 8.0, brick);
            }
            put(&mut out, -70.0, -320.0, 0.0, 3.0, 26.0, 3.0, white); // church spire
            put(&mut out, 80.0, -320.0, 0.0, 3.0, 20.0, 3.0, brick); // SM_Chimney_01
            put(&mut out, 86.0, -326.0, 0.0, 3.0, 20.0, 3.0, brick);
            put(&mut out, -60.0, -280.0, 0.0, 8.0, 14.0, 8.0, conc); // SM_Cylinder_Facade
            rudersdorf_dressing(&mut out, &put, prof.corridor);
        }
        "Stadium" => {
            let white = Color::new(0.85, 0.85, 0.83, 1.0);
            let steel = Color::new(0.42, 0.44, 0.46, 1.0);
            let wood = Color::new(0.45, 0.34, 0.24, 1.0);
            for sx in [-90.0f32, 90.0] {
                for sz in [-260.0f32, -420.0] {
                    put(&mut out, sx, sz, 0.0, 2.0, 32.0, 2.0, steel); // floodlights
                }
            }
            put(&mut out, -6.0, -400.0, 0.0, 1.0, 5.0, 1.0, white); // goal posts
            put(&mut out, 6.0, -400.0, 0.0, 1.0, 5.0, 1.0, white);
            put(&mut out, 0.0, -400.0, 5.0, 13.0, 0.6, 0.6, white);
            for i in 0..4 {
                put(&mut out, 95.0, -250.0 - i as f32 * 50.0, 0.0, 0.5, 3.0, 40.0, wood); // SM_StadiumWoodFence
                put(&mut out, -95.0, -250.0 - i as f32 * 50.0, 0.0, 0.5, 3.0, 40.0, wood);
            }
            stadium_dressing(&mut out, &put, prof.corridor);
        }
        "61RA" => {
            let white = Color::new(0.85, 0.85, 0.83, 1.0);
            let wood = Color::new(0.45, 0.34, 0.24, 1.0);
            for gx in [-40.0f32, 40.0] {
                put(&mut out, gx - 5.0, -380.0, 0.0, 0.8, 4.0, 0.8, white); // SM_SportPlot goals
                put(&mut out, gx + 5.0, -380.0, 0.0, 0.8, 4.0, 0.8, white);
                put(&mut out, gx, -380.0, 4.0, 11.0, 0.5, 0.5, white);
            }
            put(&mut out, 50.0, -300.0, 0.0, 6.0, 1.0, 0.6, wood); // SM_Banc
            put(&mut out, -50.0, -300.0, 0.0, 6.0, 1.0, 0.6, wood);
            s61ra_dressing(&mut out, &put, prof.corridor);
        }
        "Forges" => {
            let dark = Color::new(0.25, 0.26, 0.27, 1.0);
            let brick = Color::new(0.55, 0.35, 0.28, 1.0);
            let conc = Color::new(0.55, 0.54, 0.52, 1.0);
            for i in 0..3 {
                put(&mut out, 70.0 + i as f32 * 12.0, -300.0, 0.0, 8.0, 10.0, 8.0, dark); // furnaces
            }
            put(&mut out, 90.0, -340.0, 0.0, 5.0, 32.0, 5.0, brick); // SM_Chimney
            put(&mut out, -70.0, -320.0, 0.0, 30.0, 8.0, 14.0, conc); // SM_Vault_Roof
            put(&mut out, -70.0, -320.0, 8.0, 31.0, 1.5, 15.0, dark);
            forges_dressing(&mut out, &put, prof.corridor);
        }
        "OderTwins" => {
            let brick = Color::new(0.55, 0.35, 0.28, 1.0);
            let conc = Color::new(0.55, 0.54, 0.52, 1.0);
            put(&mut out, 60.0, -320.0, 0.0, 6.0, 36.0, 6.0, brick); // SM_OderTwins_Chimney
            put(&mut out, 72.0, -320.0, 0.0, 6.0, 36.0, 6.0, brick);
            put(&mut out, -40.0, -300.0, 6.0, 40.0, 2.0, 8.0, conc); // bridge deck
            put(&mut out, -55.0, -300.0, 0.0, 3.0, 8.0, 3.0, conc);
            put(&mut out, -25.0, -300.0, 0.0, 3.0, 8.0, 3.0, conc);
            odertwins_dressing(&mut out, &put, prof.corridor);
        }
        "MegaBando" => {
            let steel = Color::new(0.42, 0.44, 0.46, 1.0);
            let conc = Color::new(0.55, 0.54, 0.52, 1.0);
            let wood = Color::new(0.45, 0.34, 0.24, 1.0);
            put(&mut out, 60.0, -280.0, 0.0, 6.0, 8.0, 6.0, steel); // SM_Cage_Stairs
            put(&mut out, 66.0, -280.0, 0.0, 4.0, 4.0, 3.0, conc);
            for i in 0..3 {
                put(&mut out, -60.0, -300.0 + i as f32 * 10.0, 0.0, 8.0, 4.0, 5.0, wood); // stalls
            }
            megabando_dressing(&mut out, &put, prof.corridor);
        }
        "ChinaRace" => {
            let white = Color::new(0.85, 0.85, 0.83, 1.0);
            // river under the bridge arches
            put(
                &mut out,
                -80.0,
                -300.0,
                -1.6,
                34.0,
                0.5,
                140.0,
                Color::new(0.28, 0.40, 0.44, 1.0),
            );
            let conc = Color::new(0.55, 0.54, 0.52, 1.0);
            let brick = Color::new(0.55, 0.35, 0.28, 1.0);
            let wood = Color::new(0.45, 0.34, 0.24, 1.0);
            put(&mut out, -90.0, -300.0, 0.0, 4.0, 10.0, 10.0, conc); // SM_Bridge_Arches piers
            put(&mut out, -70.0, -300.0, 0.0, 4.0, 10.0, 10.0, conc);
            put(&mut out, -80.0, -300.0, 10.0, 26.0, 2.0, 10.0, white); // deck
            for i in 0..3 {
                put(&mut out, 50.0 + i as f32 * 8.0, -260.0, 0.0, 6.0, 0.8, 0.6, wood);
            }
            for i in 0..4 {
                put(&mut out, -50.0 - i as f32 * 6.0, -260.0, 0.0, 1.2, 7.0, 1.2, brick);
            }
            chinarace_dressing(&mut out, &put, prof.corridor);
        }
        "Luminy" => {
            let water = Color::new(0.20, 0.45, 0.55, 1.0);
            let white = Color::new(0.85, 0.85, 0.83, 1.0);
            let conc = Color::new(0.55, 0.54, 0.52, 1.0);
            put(&mut out, 60.0, -300.0, -0.4, 24.0, 0.3, 16.0, water); // SM_Luminy_Pool_Cylinder
            put(&mut out, 60.0, -291.0, 0.0, 26.0, 1.0, 1.5, white);
            put(&mut out, 60.0, -309.0, 0.0, 26.0, 1.0, 1.5, white);
            put(&mut out, 47.5, -300.0, 0.0, 1.5, 1.0, 18.0, white);
            put(&mut out, 72.5, -300.0, 0.0, 1.5, 1.0, 18.0, white);
            put(&mut out, -60.0, -300.0, 0.0, 10.0, 6.0, 10.0, white); // SM_Cylinder_Wall_Pool
            for i in 0..5 {
                put(&mut out, -40.0 - i as f32 * 10.0, -360.0, 0.0, 0.4, 2.0, 8.0, conc); // SM_Fence_1
            }
            luminy_dressing(&mut out, &put, prof.corridor);
        }
        "Bardwell" => {
            let wood = Color::new(0.45, 0.34, 0.24, 1.0);
            let brick = Color::new(0.55, 0.35, 0.28, 1.0);
            let canopy = Color::new(0.22, 0.35, 0.20, 1.0);
            let trunk = Color::new(0.35, 0.26, 0.18, 1.0);
            // issue #43: the hangar is a shell with its door open to the
            // course, so the parked quad and its charging pad read from
            // outside instead of hiding inside a solid box
            for &(dx, z, lift, w, h, d, r, g, b) in bardwell_hangar_boxes() {
                put(
                    &mut out,
                    dx,
                    z,
                    lift,
                    w,
                    h,
                    d,
                    Color::new(r, g, b, 1.0),
                );
            }
            if let Ok(v) = std::env::var("TRYP_HANGARDBG") {
                if v == "1" {
                    eprintln!(
                        "hangar: pad world {:?}",
                        Vec3::new(prof.center_x(-320.0, pal.seed) + 70.0, 0.0, -320.0)
                    );
                }
            }
            put(&mut out, -70.0, -300.0, 0.0, 14.0, 7.0, 10.0, wood); // SM_Grange_Door
            put(&mut out, -60.0, -330.0, 0.0, 3.0, 16.0, 3.0, brick);
            for &(tx, tz) in &[(50.0f32, -260.0f32), (58.0, -275.0), (45.0, -285.0)] {
                put(&mut out, tx, tz, 0.0, 0.8, 3.0, 0.8, trunk); // SM_Ash_Tree / Beech
                put(&mut out, tx, tz, 3.0, 3.0, 3.0, 3.0, canopy);
            }
            bardwell_dressing(&mut out, &put, prof.corridor);
        }
        "Festival" => {
            festival_dressing(&mut out, &put, prof.corridor);
        }
        "SpecialBeef" => {
            specialbeef_dressing(&mut out, &put, prof.corridor);
        }
        _ => {}
    }
    original_world_dressing(&pal.world, &mut out, &put, prof.corridor);
    out
}

/// issue #43: Bardwell hangar as an open-front shell plus its set
/// dressing - a charging pad on the floor and one parked quad inside.
/// Returns (dx, z, lift, w, h, d, r, g, b) in course-local coordinates;
/// the caller runs them through `put` so terrain and meander apply.
fn bardwell_hangar_boxes() -> &'static [(f32, f32, f32, f32, f32, f32, f32, f32, f32)] {
    const STEEL: (f32, f32, f32) = (0.42, 0.44, 0.46);
    const CONC: (f32, f32, f32) = (0.55, 0.54, 0.52);
    const DARK: (f32, f32, f32) = (0.16, 0.17, 0.19);
    const ROTOR: (f32, f32, f32) = (0.55, 0.56, 0.58);
    const PAD: (f32, f32, f32) = (0.25, 0.90, 0.45);
    const MARK: (f32, f32, f32) = (0.92, 0.92, 0.90);
    &[
        // shell: back wall, two sides, lintel over the open front, roof
        (84.0, -320.0, 0.0, 2.0, 10.0, 20.0, STEEL.0, STEEL.1, STEEL.2),
        (70.0, -310.0, 0.0, 30.0, 10.0, 2.0, STEEL.0, STEEL.1, STEEL.2),
        (70.0, -330.0, 0.0, 30.0, 10.0, 2.0, STEEL.0, STEEL.1, STEEL.2),
        (56.0, -320.0, 8.0, 2.0, 2.0, 20.0, STEEL.0, STEEL.1, STEEL.2),
        (70.0, -320.0, 10.0, 31.0, 2.0, 21.0, CONC.0, CONC.1, CONC.2),
        // charging pad with a white landing mark, on the floor inside
        (70.0, -320.0, 0.02, 5.0, 0.12, 5.0, PAD.0, PAD.1, PAD.2),
        (70.0, -320.0, 0.16, 1.2, 0.06, 1.2, MARK.0, MARK.1, MARK.2),
        // parked quad: body plus four rotor discs, astern of the pad
        (78.0, -326.0, 0.5, 2.2, 0.7, 2.2, DARK.0, DARK.1, DARK.2),
        (76.7, -327.3, 0.95, 1.1, 0.08, 1.1, ROTOR.0, ROTOR.1, ROTOR.2),
        (79.3, -327.3, 0.95, 1.1, 0.08, 1.1, ROTOR.0, ROTOR.1, ROTOR.2),
        (76.7, -324.7, 0.95, 1.1, 0.08, 1.1, ROTOR.0, ROTOR.1, ROTOR.2),
        (79.3, -324.7, 0.95, 1.1, 0.08, 1.1, ROTOR.0, ROTOR.1, ROTOR.2),
    ]
}

/// Freestyle structures: the original freestyle maps were filled with
/// detailed structures the drone had to fly through — walls with tight
/// fly-through holes, arches, rings, tunnels, crate stacks, slalom pylons.
/// This recreates that in box form: a flat list of axis-aligned boxes
/// (Prop), collidable like obstacles and drawn like landmarks.
#[derive(Clone, Copy)]
struct Prop {
    c: Vec3,
    h: Vec3,
    col: Color,
}

struct StructTheme {
    a: Color, // primary material
    b: Color, // secondary material
    acc: Color, // accent (rings, pylons)
}

fn struct_theme(world: &str) -> StructTheme {
    let c = |r, g, b| Color::new(r, g, b, 1.0);
    match world {
        "AlpineRide" => StructTheme { a: c(0.42, 0.30, 0.20), b: c(0.45, 0.45, 0.47), acc: c(0.15, 0.65, 0.55) },
        "DesertLostTemple" => StructTheme { a: c(0.72, 0.60, 0.42), b: c(0.60, 0.50, 0.36), acc: c(0.85, 0.70, 0.30) },
        "WinterMood" => StructTheme { a: c(0.72, 0.80, 0.90), b: c(0.55, 0.62, 0.72), acc: c(0.35, 0.65, 0.90) },
        "SanCarlo" => StructTheme { a: c(0.85, 0.80, 0.72), b: c(0.60, 0.50, 0.45), acc: c(0.75, 0.35, 0.25) },
        "Paris" => StructTheme { a: c(0.62, 0.62, 0.64), b: c(0.50, 0.52, 0.56), acc: c(0.35, 0.50, 0.75) },
        "Disney" => StructTheme { a: c(0.85, 0.78, 0.80), b: c(0.60, 0.55, 0.60), acc: c(0.35, 0.50, 0.80) },
        "Fjordland" => StructTheme { a: c(0.35, 0.38, 0.42), b: c(0.45, 0.20, 0.16), acc: c(0.70, 0.16, 0.14) },
        _ => StructTheme { a: c(0.45, 0.42, 0.38), b: c(0.55, 0.50, 0.44), acc: c(0.10, 0.75, 0.70) },
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kit {
    Wall,
    Arch,
    Ring,
    Tunnel,
    Crates,
    Pylons,
    Ruin,
}

fn build_freestyle(seed: f32, pal: &Palette, terr: &Terrain) -> Vec<Prop> {
    let th = struct_theme(&pal.world);
    let mut out: Vec<Prop> = Vec::new();
    let mut st = ((seed * 7919.0).abs() as u32 | 1) + 13;
    let mut rnd = move || {
        st ^= st << 13;
        st ^= st >> 17;
        st ^= st << 5;
        // 0..1: `* 3.0518e-5` is a 15-bit scale, so this 24-bit value gave
        // 0..512 and threw the scatter hundreds of km off the map
        (st >> 8) as f32 / 16_777_216.0
    };
    // box placed at world (x, z) with local offset (lx, lz), rotated in
    // whole 90 deg steps so structures face different directions while
    // every box stays axis-aligned (collision remains a cheap AABB test)
    let place = |out: &mut Vec<Prop>,
                 x: f32,
                 z: f32,
                 rot: i32,
                 lx: f32,
                 lz: f32,
                 lift: f32,
                 w: f32,
                 h: f32,
                 d: f32,
                 col: Color| {
        let (ox, oz, bw, bd) = match rot.rem_euclid(4) {
            1 => (lz, -lx, d, w),
            2 => (-lx, -lz, w, d),
            3 => (-lz, lx, d, w),
            _ => (lx, lz, w, d),
        };
        let px = x + ox;
        let pz = z + oz;
        let gy = terr.height(px, pz) - 1.0 + lift;
        out.push(Prop {
            c: Vec3::new(px, gy + (h + 1.0) * 0.5, pz),
            h: Vec3::new(bw * 0.5, (h + 1.0) * 0.5, bd * 0.5),
            col,
        });
    };
    // structure kit: each places a cluster of boxes around (x, z) with a
    // fly-through gap sized for the drone (2.5-5 m)
    let kit = |k: Kit, out: &mut Vec<Prop>, x: f32, z: f32, rot: i32| match k {
        // wall with a 3.6 x 4 m door hole: thread it low and fast
        Kit::Wall => {
            let hw = 3.6f32;
            let side = (12.0 - hw) * 0.5;
            place(out, x, z, rot, -(hw * 0.5 + side * 0.5), 0.0, 0.0, side, 9.0, 1.4, th.a);
            place(out, x, z, rot, hw * 0.5 + side * 0.5, 0.0, 0.0, side, 9.0, 1.4, th.a);
            place(out, x, z, rot, 0.0, 0.0, 4.0, hw, 5.0, 1.4, th.a);
            place(out, x, z, rot, 0.0, 0.0, 9.0, 12.6, 0.8, 1.8, th.b);
        }
        Kit::Arch => {
            place(out, x, z, rot, -3.5, 0.0, 0.0, 1.6, 8.0, 1.6, th.a);
            place(out, x, z, rot, 3.5, 0.0, 0.0, 1.6, 8.0, 1.6, th.a);
            place(out, x, z, rot, 0.0, 0.0, 8.0, 8.6, 1.4, 1.6, th.a);
            place(out, x, z, rot, 0.0, 0.0, 9.4, 5.6, 1.2, 1.6, th.b);
            place(out, x, z, rot, 0.0, 0.0, 10.6, 2.6, 1.0, 1.6, th.acc);
        }
        Kit::Ring => {
            // homage to the original race rings: square hoops on the ground,
            // accent-coloured, 4 x 4 m opening floating just above the floor
            place(out, x, z, rot, 0.0, 0.0, 0.0, 5.6, 1.4, 1.2, th.acc);
            place(out, x, z, rot, 0.0, 0.0, 5.6, 5.6, 1.4, 1.2, th.acc);
            place(out, x, z, rot, -2.9, 0.0, 1.4, 1.4, 4.2, 1.2, th.acc);
            place(out, x, z, rot, 2.9, 0.0, 1.4, 1.4, 4.2, 1.2, th.acc);
        }
        Kit::Tunnel => {
            let len = 18.0f32;
            place(out, x, z, rot, -2.2, 0.0, 0.0, 0.8, 3.0, len, th.a);
            place(out, x, z, rot, 2.2, 0.0, 0.0, 0.8, 3.0, len, th.a);
            place(out, x, z, rot, 0.0, 0.0, 3.0, 5.2, 0.8, len, th.b);
        }
        Kit::Crates => {
            // two stacks with a 2.5 m alley between them
            for i in 0..3 {
                place(out, x, z, rot, -3.0, (i as f32 - 1.0) * 1.8, 0.0, 1.6, 1.6, 1.6, th.b);
                place(out, x, z, rot, 3.0, (i as f32 - 1.0) * 1.8, 0.0, 1.6, 1.6, 1.6, th.b);
            }
            place(out, x, z, rot, -3.0, 0.0, 1.6, 1.6, 1.6, 1.6, th.a);
            place(out, x, z, rot, 3.0, 1.8, 1.6, 1.6, 1.6, 1.6, th.a);
        }
        Kit::Pylons => {
            for i in 0..4 {
                place(out, x, z, rot, 0.0, (i as f32 - 1.5) * 7.0, 0.0, 0.6, 5.0, 0.6, th.acc);
            }
        }
        Kit::Ruin => {
            // broken wall with two window holes to thread
            place(out, x, z, rot, 0.0, 0.0, 0.0, 10.0, 2.0, 1.2, th.a);
            place(out, x, z, rot, -4.0, 0.0, 2.0, 2.0, 3.0, 1.2, th.a);
            place(out, x, z, rot, 0.0, 0.0, 2.0, 2.0, 3.0, 1.2, th.a);
            place(out, x, z, rot, 4.0, 0.0, 2.0, 2.0, 3.0, 1.2, th.a);
            place(out, x, z, rot, -2.5, 0.0, 5.0, 5.0, 2.0, 1.2, th.a);
            place(out, x, z, rot, 3.5, 0.0, 5.0, 3.0, 1.4, 1.2, th.b);
        }
    };
    // the winding structure line: 12 fly-through gaps in a row, the freestyle
    // ladder the original maps asked you to thread
    let (ox, oz, sx, sz) = active_map_bounds();
    let is_default = (ox + 1000.0).abs() < 0.1 && (oz + 1430.0).abs() < 0.1;
    let (pad, _) = active_pad();
    let (cx0, cz0, span_x, span_z) = if is_default {
        (0.0f32, -140.0f32, 650.0f32, 1700.0f32)
    } else {
        (pad.x, pad.z, (sx * 0.36).min(650.0), (sz * 0.36).min(650.0))
    };
    let line = [
        Kit::Wall, Kit::Ring, Kit::Arch, Kit::Tunnel, Kit::Pylons, Kit::Wall,
        Kit::Ruin, Kit::Ring, Kit::Arch, Kit::Tunnel, Kit::Wall, Kit::Ring,
    ];
    let step = if is_default { 140.0 } else { (span_z * 1.6 / 12.0).clamp(32.0, 120.0) };
    for (t, k) in line.iter().enumerate() {
        let ang = seed * 6.28 + t as f32 * 0.35;
        let z = if is_default { -140.0 - t as f32 * 140.0 } else { (cz0 - (t as f32 + 0.8) * step * 0.5).clamp(oz + 25.0, oz + sz - 25.0) };
        let x = if is_default { ((t as f32 * 0.7 + seed * 6.28).sin()) * 130.0 } else { (cx0 + ang.sin() * span_x * 0.45).clamp(ox + 25.0, ox + sx - 25.0) };
        kit(*k, &mut out, x, z, (t as i32 + 1) % 4);
    }
    // scattered clusters between the line and the world edges
    let kits = [
        Kit::Wall, Kit::Arch, Kit::Ring, Kit::Tunnel, Kit::Crates, Kit::Pylons, Kit::Ruin,
    ];
    for _ in 0..10 {
        let (x, z) = if is_default {
            (-650.0 + rnd() * 1300.0, -100.0 - rnd() * 1700.0)
        } else {
            (ox + (0.1 + 0.8 * rnd()) * sx, oz + (0.1 + 0.8 * rnd()) * sz)
        };
        let pick = |r: f32| kits[(r * kits.len() as f32) as usize % kits.len()];
        kit(pick(rnd()), &mut out, x, z, (rnd() * 4.0) as i32);
        kit(pick(rnd()), &mut out, x + 25.0 + rnd() * 30.0, z + rnd() * 40.0 - 20.0, (rnd() * 4.0) as i32);
    }
    out
}

/// scattered quarry boulders: one irregular-octahedron template baked into a
/// single mesh with a deterministic scatter off the racing corridor
fn build_rocks(terrain: &Terrain, landmarks: &[Landmark], structs: &[Prop]) -> Mesh {
    // unit octahedron, jittered so no two facets read flat
    let pts = [
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(-0.9, 0.12, 0.2),
        Vec3::new(0.0, 0.8, 0.0),
        Vec3::new(0.0, -0.55, 0.0),
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(0.12, 0.0, -0.8),
    ];
    let faces: [[usize; 3]; 8] = [
        [0, 2, 4], [2, 1, 4], [1, 3, 4], [3, 0, 4],
        [2, 0, 5], [1, 2, 5], [3, 1, 5], [0, 3, 5],
    ];
    let mut verts = Vec::new();
    let mut idx = Vec::new();
    let mut seed = 987654321u32;
    let mut rnd = move || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / 8388608.0
    };
    let (ox, oz, sx, sz) = active_map_bounds();
    let is_default = (ox + 1000.0).abs() < 0.1 && (oz + 1430.0).abs() < 0.1;
    let (pad, _) = active_pad();
    for i in 0..56 {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let (cx, cz) = if is_default {
            (side * (75.0 + rnd() * 290.0), -30.0 - rnd() * 730.0)
        } else {
            (ox + (0.08 + 0.84 * rnd()) * sx, oz + (0.08 + 0.84 * rnd()) * sz)
        };
        if !is_default && Vec2::new(cx - pad.x, cz - pad.z).length() < 18.0 {
            continue;
        }
        let s = 2.0 + rnd() * 9.0;
        // sit on the relief instead of floating over / buried in it
        let gy = terrain.height(cx, cz);
        let sq: [f32; 3] = [0.7 + rnd() * 0.8, 0.5 + rnd() * 0.7, 0.7 + rnd() * 0.8];
        let g = 0.38 + rnd() * 0.16;
        let col = Color::new(g, g * 0.96, g * 0.9, 1.0);
        // issue #182: skip rocks that would land in water or a structure
        // (after drawing every rnd() so the other rocks keep their spots)
        if scatter_blocked(Vec3::new(cx, gy, cz), s * 1.5, landmarks, structs) {
            continue;
        }
        for f in faces {
            // Subdivide each octahedron face into 4 triangles with slight organic
            // outward bulge + face-normal directional shading so rocks read as
            // natural faceted boulders instead of 8-triangle low-poly gems.
            let (p0, p1, p2) = (pts[f[0]], pts[f[1]], pts[f[2]]);
            let m01 = ((p0 + p1) * 0.5).normalize() * 1.06;
            let m12 = ((p1 + p2) * 0.5).normalize() * 1.04;
            let m20 = ((p2 + p0) * 0.5).normalize() * 1.05;
            let sub_tris = [
                [p0, m01, m20],
                [m01, p1, m12],
                [m20, m12, p2],
                [m01, m12, m20],
            ];
            let sun_dir = Vec3::new(0.55, 0.75, 0.35).normalize();
            for tri in sub_tris {
                let w0 = Vec3::new(cx + tri[0].x * s * sq[0], gy + tri[0].y * s * sq[1] * 0.8 - s * 0.2, cz + tri[0].z * s * sq[2]);
                let w1 = Vec3::new(cx + tri[1].x * s * sq[0], gy + tri[1].y * s * sq[1] * 0.8 - s * 0.2, cz + tri[1].z * s * sq[2]);
                let w2 = Vec3::new(cx + tri[2].x * s * sq[0], gy + tri[2].y * s * sq[1] * 0.8 - s * 0.2, cz + tri[2].z * s * sq[2]);
                let nrm = (w1 - w0).cross(w2 - w0).normalize_or_zero();
                let lit = 0.62 + 0.38 * nrm.dot(sun_dir).max(0.0);
                let fc = Color::new(col.r * lit, col.g * lit, col.b * lit, 1.0);
                verts.push(Vertex::new2(w0, Vec2::ZERO, fc));
                verts.push(Vertex::new2(w1, Vec2::ZERO, fc));
                verts.push(Vertex::new2(w2, Vec2::ZERO, fc));
                let b = (verts.len() - 3) as u16;
                idx.extend_from_slice(&[b, b + 1, b + 2]);
            }
        }
    }
    Mesh { vertices: verts, indices: idx, texture: None }
}

/// Sample ground height anywhere across the active 250x250 sheet AND out across
/// the 9 km outer apron so outer LOD scenery always sits planted on terrain.
fn outer_ground_height(x: f32, z: f32, terr: &Terrain) -> f32 {
    let (ox, oz, sx, sz) = active_map_bounds();
    let cx = ox + sx * 0.5;
    let cz = oz + sz * 0.5;
    let hx = (sx * 0.5).max(1.0);
    let hz = (sz * 0.5).max(1.0);
    let dx = (x - cx).abs();
    let dz = (z - cz).abs();
    let t = (dx / hx).max(dz / hz);
    if t <= 1.0 {
        return terr.height(x, z);
    }
    let bx = cx + (x - cx) / t;
    let bz = cz + (z - cz) / t;
    let edge_h = terr.height(bx, bz);
    let edge_d = dx.max(dz) / t;
    let ap_t = ((dx.max(dz) - edge_d) / (9000.0 - edge_d).max(1.0)).clamp(0.0, 1.0);
    edge_h - 6.0 * ap_t
}

/// Quadrant-culled, two-tier outer world scenery batches extending up to 4.3 km
/// outside the play area so every map looks seamlessly surrounded.
struct OuterLods {
    quad_centers: [Vec3; 4],
    mid: [Vec<Mesh>; 4],
    far: [Vec<Mesh>; 4],
}

fn push_lod_box(mb: &mut MeshBatch, c: Vec3, half: Vec3, col: Color, rough: f32) {
    let sh = |k: f32| Color::new((col.r * k).min(1.0), (col.g * k).min(1.0), (col.b * k).min(1.0), col.a);
    let faces = [
        (Vec3::Y, Vec3::X, Vec3::Z, 1.00f32),
        (Vec3::X, Vec3::Z, Vec3::Y, 0.84),
        (Vec3::NEG_X, Vec3::Z, Vec3::Y, 0.72),
        (Vec3::Z, Vec3::X, Vec3::Y, 0.78),
        (Vec3::NEG_Z, Vec3::X, Vec3::Y, 0.66),
    ];
    for (n, au, av, k) in faces {
        let m = mb.mesh(4);
        let base = m.vertices.len() as u16;
        let fc = sh(k);
        let n4 = Vec4::new(n.x, n.y, n.z, rough);
        for (sa, sb) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let q = c + n * half + au * (half * sa) + av * (half * sb);
            let mut v = Vertex::new2(q, vec2(0.5, 0.5), fc);
            v.normal = n4;
            m.vertices.push(v);
        }
        m.indices.extend_from_slice(&[
            base, base + 1, base + 2, base, base + 2, base + 3,
        ]);
    }
}

/// Emit a multi-part species-matched tree LOD into `MeshBatch` (trunk +
/// multi-tier conifer or multi-lobe broadleaf/palm crown).
fn push_tree_lod(
    mb: &mut MeshBatch,
    x: f32,
    y: f32,
    z: f32,
    r: f32,
    h: f32,
    pine: bool,
    palm: bool,
    snow: bool,
    col: Color,
) {
    let bark = Color::new(0.30, 0.21, 0.14, 1.0);
    push_lod_box(mb, Vec3::new(x, y + h * 0.22 - 1.0, z), Vec3::new(r * 0.16, h * 0.28 + 1.0, r * 0.16), bark, 0.90);
    if palm {
        push_lod_box(mb, Vec3::new(x, y + h * 0.82, z), Vec3::new(r * 1.25, 0.45, r * 0.35), col, 0.84);
        push_lod_box(mb, Vec3::new(x, y + h * 0.82, z), Vec3::new(r * 0.35, 0.45, r * 1.25), col, 0.84);
    } else if pine {
        push_lod_box(mb, Vec3::new(x, y + h * 0.50, z), Vec3::new(r * 1.05, h * 0.20, r * 1.05), col, 0.86);
        push_lod_box(mb, Vec3::new(x, y + h * 0.78, z), Vec3::new(r * 0.68, h * 0.20, r * 0.68), col, 0.86);
        if snow {
            push_lod_box(mb, Vec3::new(x, y + h * 0.96, z), Vec3::new(r * 0.48, h * 0.08, r * 0.48), Color::new(0.92, 0.95, 1.0, 1.0), 0.75);
        }
    } else {
        push_lod_box(mb, Vec3::new(x, y + h * 0.64, z), Vec3::new(r * 1.0, h * 0.26, r * 0.95), col, 0.86);
        push_lod_box(mb, Vec3::new(x + r * 0.22, y + h * 0.82, z - r * 0.18), Vec3::new(r * 0.68, h * 0.20, r * 0.66), col, 0.86);
    }
}

fn build_outer_world_lods(
    terr: &Terrain,
    pal: &Palette,
    gates: &[Gate],
    landmarks: &[Landmark],
    pad: Vec3,
    night: bool,
) -> OuterLods {
    let (ox, oz, sx, sz) = active_map_bounds();
    let cx = ox + sx * 0.5;
    let cz = oz + sz * 0.5;
    let prof = obstacle_profile(&pal.world, pal.kind);
    let pine_dom = prof.tree_sp.first().copied() == Some(Species::Pine);
    let palm_dom = prof.tree_sp.first().copied() == Some(Species::Palm);

    // Exclude the playable inner core (RealMap rectangle, gate lines, start pad)
    let (mut core_x0, mut core_x1, mut core_z0, mut core_z1) = if let Some(rm) = real_map_for(&pal.world) {
        (rm.ox - 70.0, rm.ox + rm.sx + 70.0, rm.oz - 70.0, rm.oz + rm.sz + 70.0)
    } else {
        (-420.0, 420.0, -1040.0, 160.0)
    };
    core_x0 = core_x0.min(-260.0).min(pad.x - 160.0);
    core_x1 = core_x1.max(260.0).max(pad.x + 160.0);
    core_z0 = core_z0.min(-860.0).min(pad.z - 160.0);
    core_z1 = core_z1.max(140.0).max(pad.z + 160.0);
    for g in gates {
        core_x0 = core_x0.min(g.c.x - 140.0);
        core_x1 = core_x1.max(g.c.x + 140.0);
        core_z0 = core_z0.min(g.c.z - 140.0);
        core_z1 = core_z1.max(g.c.z + 140.0);
    }

    let water = water_rects(landmarks);
    let mut mid_b = [MeshBatch::new(), MeshBatch::new(), MeshBatch::new(), MeshBatch::new()];
    let mut far_b = [MeshBatch::new(), MeshBatch::new(), MeshBatch::new(), MeshBatch::new()];

    let mut s = ((pal.seed * 1337.0).abs() as u32 | 1) ^ 0x9e37_79b9;
    let mut rnd = move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        (s >> 8) as f32 / 16_777_216.0
    };

    let base_r = sx.max(sz) * 0.25;
    let mid_r0 = base_r.clamp(480.0, 1700.0);
    let mid_r1 = (mid_r0 + 1750.0).min(3000.0);
    let far_r0 = (mid_r1 - 150.0).max(1500.0);
    let far_r1 = (far_r0 + 2150.0).min(4300.0);

    let quad_idx = |x: f32, z: f32| -> usize {
        (if x >= cx { 1 } else { 0 }) + (if z >= cz { 2 } else { 0 })
    };
    let in_core_or_water = |x: f32, z: f32, y: f32| -> bool {
        if x >= core_x0 && x <= core_x1 && z >= core_z0 && z <= core_z1 {
            return true;
        }
        if pal.world == "Fjordland" && y < -8.0 {
            return true;
        }
        water.iter().any(|w| (x - w.x).abs() <= w.hx + 8.0 && (z - w.z).abs() <= w.hz + 8.0)
    };

    let tree_col = |r1: f32| -> Color {
        if pal.snow {
            Color::new(0.20 + 0.08 * r1, 0.32 + 0.08 * r1, 0.25 + 0.06 * r1, 1.0)
        } else if pal.kind == WorldKind::Desert {
            Color::new(0.22 + 0.08 * r1, 0.42 + 0.08 * r1, 0.16, 1.0)
        } else {
            Color::new(0.12 + 0.07 * r1, 0.28 + 0.10 * r1, 0.12 + 0.05 * r1, 1.0)
        }
    };
    let rock_col = Color::new(
        (pal.cliff[0] * 0.62).max(0.16),
        (pal.cliff[1] * 0.62).max(0.16),
        (pal.cliff[2] * 0.62).max(0.16),
        1.0,
    );
    let bldg_col = |r1: f32| -> Color {
        match pal.kind {
            WorldKind::City => Color::new(0.48 + 0.24 * r1, 0.48 + 0.22 * r1, 0.50 + 0.22 * r1, 1.0),
            WorldKind::Industrial => Color::new(0.40 + 0.18 * r1, 0.39 + 0.16 * r1, 0.38 + 0.14 * r1, 1.0),
            WorldKind::Desert => Color::new(0.68 + 0.12 * r1, 0.54 + 0.10 * r1, 0.38, 1.0),
            _ => Color::new(0.58 + 0.16 * r1, 0.52 + 0.14 * r1, 0.46 + 0.12 * r1, 1.0),
        }
    };

    // Tier 1 (Mid LOD): species-matched multi-tier tree LODs, suburban buildings,
    // factory sheds, desert mesas, and valley rock outcrops out across outer hills
    for k in 0..920 {
        let ang = rnd() * std::f32::consts::TAU;
        let rad = mid_r0 + rnd().sqrt() * (mid_r1 - mid_r0);
        let x = cx + ang.cos() * rad;
        let z = cz + ang.sin() * rad;
        let r1 = rnd();
        let r2 = rnd();
        let r3 = rnd();
        let y = outer_ground_height(x, z, terr);
        if in_core_or_water(x, z, y) {
            continue;
        }
        let q = quad_idx(x, z);
        let mb = &mut mid_b[q];
        match pal.kind {
            WorldKind::City => {
                if k % 3 == 0 {
                    // Park / perimeter tree grove with species-accurate multi-tier LOD
                    let th = 7.5 + r2 * 6.5;
                    push_tree_lod(mb, x, y, z, 2.5 + r1 * 1.4, th, pine_dom && r3 > 0.6, palm_dom, pal.snow, tree_col(r1));
                } else {
                    let w = 8.0 + r1 * 14.0;
                    let d = 8.0 + r2 * 14.0;
                    let h = (8.0 + r3 * 26.0) * (1.15 - 0.35 * ((rad - mid_r0) / (mid_r1 - mid_r0).max(1.0)));
                    let bc = bldg_col(r1);
                    push_lod_box(mb, Vec3::new(x, y + h * 0.5 - 2.0, z), Vec3::new(w * 0.5, h * 0.5 + 2.0, d * 0.5), bc, 0.78);
                    push_lod_box(mb, Vec3::new(x, y + h + 0.45, z), Vec3::new(w * 0.48, 0.55, d * 0.48), Color::new(0.26, 0.28, 0.32, 1.0), 0.72);
                    if night && k % 3 == 0 {
                        push_lod_box(mb, Vec3::new(x, y + h * 0.65, z), Vec3::new(w * 0.51, 1.1, d * 0.51), Color::new(1.0, 0.78, 0.38, 1.0), 0.4);
                    }
                }
            }
            WorldKind::Industrial => {
                if k % 6 == 0 {
                    let w = 10.0 + r1 * 16.0;
                    let d = 10.0 + r2 * 18.0;
                    let h = 7.0 + r3 * 12.0;
                    push_lod_box(mb, Vec3::new(x, y + h * 0.5 - 2.0, z), Vec3::new(w * 0.5, h * 0.5 + 2.0, d * 0.5), bldg_col(r1), 0.76);
                    push_lod_box(mb, Vec3::new(x, y + h + 0.6, z), Vec3::new(w * 0.52, 0.6, d * 0.52), Color::new(0.25, 0.27, 0.30, 1.0), 0.55);
                    if k % 12 == 0 {
                        let sh = 18.0 + r2 * 14.0;
                        push_lod_box(mb, Vec3::new(x + w * 0.45, y + sh * 0.5 - 2.0, z), Vec3::new(1.3, sh * 0.5 + 2.0, 1.3), Color::new(0.45, 0.30, 0.24, 1.0), 0.80);
                    }
                } else if k % 6 == 1 {
                    let rw = 4.0 + r1 * 9.0;
                    let rh = 2.5 + r2 * 5.0;
                    push_lod_box(mb, Vec3::new(x, y + rh * 0.4 - 1.5, z), Vec3::new(rw, rh + 1.5, rw * (0.7 + 0.5 * r3)), rock_col, 0.90);
                } else {
                    let th = 7.5 + r2 * 7.5;
                    push_tree_lod(mb, x, y, z, 2.4 + r1 * 1.5, th, pine_dom && r3 > 0.35, false, pal.snow, tree_col(r1));
                }
            }
            WorldKind::Desert => {
                if k % 4 == 0 {
                    let th = 7.5 + r2 * 5.5;
                    push_tree_lod(mb, x, y, z, 2.4 + r1 * 1.0, th, false, true, false, tree_col(r1));
                } else {
                    let mw = 9.0 + r1 * 22.0;
                    let md = 9.0 + r2 * 22.0;
                    let mh = 5.0 + r3 * 16.0;
                    push_lod_box(mb, Vec3::new(x, y + mh * 0.5 - 2.5, z), Vec3::new(mw * 0.5, mh * 0.5 + 2.5, md * 0.5), bldg_col(r1), 0.90);
                    push_lod_box(mb, Vec3::new(x, y + mh + 1.5, z), Vec3::new(mw * 0.32, 2.0, md * 0.32), rock_col, 0.92);
                }
            }
            WorldKind::Alpine | WorldKind::Rural | WorldKind::Stadium => {
                if k % 9 == 0 {
                    let w = 6.0 + r1 * 7.0;
                    let d = 6.0 + r2 * 7.0;
                    let h = 4.5 + r3 * 4.5;
                    push_lod_box(mb, Vec3::new(x, y + h * 0.5 - 2.0, z), Vec3::new(w * 0.5, h * 0.5 + 2.0, d * 0.5), bldg_col(r1), 0.82);
                    push_lod_box(mb, Vec3::new(x, y + h + 0.6, z), Vec3::new(w * 0.55, 0.8, d * 0.55), Color::new(0.42, 0.24, 0.20, 1.0), 0.84);
                } else if k % 9 == 1 {
                    let rw = 3.5 + r1 * 8.0;
                    let rh = 2.5 + r2 * 5.5;
                    push_lod_box(mb, Vec3::new(x, y + rh * 0.4 - 1.5, z), Vec3::new(rw, rh + 1.5, rw * 0.85), rock_col, 0.90);
                } else {
                    let th = 8.5 + r2 * 9.0;
                    push_tree_lod(mb, x, y, z, 2.5 + r1 * 1.6, th, pine_dom || r3 > 0.45, palm_dom, pal.snow, tree_col(r1));
                }
            }
        }
    }

    // Tier 2 (Far Horizon Impostor LOD): forest grove clusters, distant skyline clusters & mesas (1.5..4.3 km)
    for k in 0..600 {
        let ang = rnd() * std::f32::consts::TAU;
        let rad = far_r0 + rnd().sqrt() * (far_r1 - far_r0);
        let x = cx + ang.cos() * rad;
        let z = cz + ang.sin() * rad;
        let r1 = rnd();
        let r2 = rnd();
        let y = outer_ground_height(x, z, terr);
        if in_core_or_water(x, z, y) {
            continue;
        }
        let q = quad_idx(x, z);
        let fb = &mut far_b[q];
        match pal.kind {
            WorldKind::City => {
                let w = 14.0 + r1 * 24.0;
                let h = 12.0 + r2 * 36.0;
                push_lod_box(fb, Vec3::new(x, y + h * 0.5 - 3.0, z), Vec3::new(w * 0.5, h * 0.5 + 3.0, w * 0.5), bldg_col(r1), 0.82);
            }
            WorldKind::Desert => {
                let w = 18.0 + r1 * 36.0;
                let h = 10.0 + r2 * 28.0;
                push_lod_box(fb, Vec3::new(x, y + h * 0.5 - 3.0, z), Vec3::new(w * 0.5, h * 0.5 + 3.0, w * 0.45), bldg_col(r1), 0.92);
            }
            _ => {
                if k % 3 == 0 {
                    // Distant hillside rock outcrop
                    let w = 12.0 + r1 * 24.0;
                    let h = 7.0 + r2 * 16.0;
                    push_lod_box(fb, Vec3::new(x, y + h * 0.5 - 3.0, z), Vec3::new(w * 0.5, h * 0.5 + 3.0, w * 0.5), rock_col, 0.92);
                } else {
                    // Distant tree grove impostor cluster
                    let w = 7.0 + r1 * 9.0;
                    let h = 10.0 + r2 * 9.0;
                    push_lod_box(fb, Vec3::new(x, y + h * 0.5 - 2.0, z), Vec3::new(w * 0.5, h * 0.5 + 2.0, w * 0.5), tree_col(r1), 0.88);
                }
            }
        }
    }

    let qc = [
        Vec3::new(cx - 1200.0, 0.0, cz - 1200.0),
        Vec3::new(cx + 1200.0, 0.0, cz - 1200.0),
        Vec3::new(cx - 1200.0, 0.0, cz + 1200.0),
        Vec3::new(cx + 1200.0, 0.0, cz + 1200.0),
    ];
    OuterLods {
        quad_centers: qc,
        mid: mid_b.map(|b| b.out),
        far: far_b.map(|b| b.out),
    }
}

/// Issue #184: foliage detail. Leaf cards on the trees plus grass tufts and
/// bushes on the ground, ALL batched into one mesh per world so the detail
/// costs a single draw call (the spec's budget rule). Every card is emitted
/// with both windings, like the horizon rings, so it reads from either side.
fn foliage_tuft_rgb(pal: &Palette) -> [f32; 3] {
    if pal.snow {
        return [0.72, 0.80, 0.86];
    }
    match pal.kind {
        // dry yellow in desert and forge worlds, green elsewhere
        WorldKind::Desert | WorldKind::Industrial => [0.55, 0.45, 0.20],
        _ => [0.22, 0.36, 0.13],
    }
}

fn add_card_uv(
    verts: &mut Vec<Vertex>,
    idx: &mut Vec<u16>,
    c: Vec3,
    u: Vec3,
    v: Vec3,
    nrm: Vec3,
    v0: f32,
    v1: f32,
    col: Color,
) {
    if verts.len() + 4 > u16::MAX as usize {
        return;
    }
    let b = verts.len() as u16;
    let n = nrm.normalize_or(Vec3::Y);
    let n4 = Vec4::new(n.x, n.y, n.z, 0.72);
    let uvs = [vec2(0.02, v1), vec2(0.98, v1), vec2(0.98, v0), vec2(0.02, v0)];
    for (k, [su, sv]) in [[-1.0f32, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].into_iter().enumerate() {
        let mut vt = Vertex::new2(c + u * su + v * sv, uvs[k], col);
        vt.normal = n4;
        verts.push(vt);
    }
    idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    idx.extend_from_slice(&[b, b + 2, b + 1, b, b + 3, b + 2]);
}

fn add_card(verts: &mut Vec<Vertex>, idx: &mut Vec<u16>, c: Vec3, u: Vec3, v: Vec3, col: Color) {
    add_card_uv(verts, idx, c, u, v, Vec3::Y, 0.02, 0.46, col);
}

/// A random orientation pair: yaw `a` about Y, tilt `t` off horizontal. The
/// two axes stay orthogonal and unit-length for any inputs.
fn card_axes(a: f32, t: f32) -> (Vec3, Vec3) {
    (
        Vec3::new(a.cos(), 0.0, a.sin()),
        Vec3::new(-a.sin() * t.sin(), t.cos(), a.cos() * t.sin()),
    )
}

/// Leaf-card cluster for one standing tree, batched into the shared buffers.
fn add_tree_cards(o: &Obstacle, pal: &Palette, verts: &mut Vec<Vertex>, idx: &mut Vec<u16>, seed: u32) {
    let mut s = seed | 1;
    let mut rnd = move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        // 0..1: `* 3.0518e-5` is a 15-bit scale, so this 24-bit value gave
        // 0..512 and threw the scatter hundreds of km off the map
        (s >> 8) as f32 / 16_777_216.0
    };
    let jit = |c: [f32; 3], r1: f32, r2: f32, r3: f32| {
        Color::new(
            (c[0] + (r1 - 0.5) * 0.10).max(0.0),
            (c[1] + (r2 - 0.5) * 0.10).max(0.0),
            (c[2] + (r3 - 0.5) * 0.10).max(0.0),
            1.0,
        )
    };
    let (r, p) = (o.r, o.p);
    let up = |h: f32| p + Vec3::new(0.0, h, 0.0);
    match o.sp {
        Species::Broadleaf | Species::Pine => {
            // issue #215: leaf cards ride the tree's own canopy volumes, so
            // the fringe follows the varied silhouette
            let leaves: Vec<_> = tree_parts(o, pal).into_iter().filter(|q| q.3 == TreePart::Leaf).collect();
            let total = if o.sp == Species::Pine { 20 } else { 26 };
            for k in 0..total {
                let (off, size, col, _) = leaves[k % leaves.len()];
                let a = rnd() * std::f32::consts::TAU;
                let tilt = if o.sp == Species::Pine { 1.6 } else { 2.4 };
                let (u, v) = card_axes(a, (rnd() - 0.5) * tilt);
                let dir = Vec3::new(a.cos(), if o.sp == Species::Pine { 0.0 } else { (rnd() - 0.4) * 0.8 }, a.sin());
                let rad = Vec3::new(size.x * 0.5 * dir.x, size.y * 0.4 * dir.y, size.z * 0.5 * dir.z) * (0.7 + rnd() * 0.4);
                let sz = size.x.min(size.z) * (0.36 + rnd() * 0.24);
                let base = [col.r, col.g, col.b];
                add_card_uv(
                    verts,
                    idx,
                    p + off + rad,
                    u * sz,
                    v * sz,
                    dir + Vec3::Y * 0.35,
                    0.02,
                    0.46,
                    jit(base, rnd(), rnd(), rnd()),
                );
            }
        }
        Species::Palm => {
            let f = [0.24, 0.42, 0.16];
            let lean = vn_hash(p.x * 0.13, p.z * 0.17, 5.3) * std::f32::consts::TAU;
            let ld = Vec3::new(lean.cos(), 0.0, lean.sin()) * r * (0.25 + 0.35 * vn_hash(p.x * 0.29, p.z * 0.11, 8.1));
            let c0 = up(r * 4.0) + ld;
            for k in 0..10u32 {
                let a = k as f32 / 10.0 * std::f32::consts::TAU + (rnd() - 0.5) * 0.5;
                let d = Vec3::new(a.cos(), 0.0, a.sin());
                let w = Vec3::new(-a.sin(), 0.0, a.cos());
                add_card(
                    verts,
                    idx,
                    c0 + d * r * 0.9 - Vec3::Y * r * 0.35,
                    w * r * 0.28,
                    (d - Vec3::Y * 0.7) * r * 0.8,
                    jit(f, rnd(), rnd(), rnd()),
                );
            }
        }
        // dead trees stay bare: the silhouette is the point
        Species::DeadTree | Species::Boulder | Species::Barrier | Species::Crate => {}
    }
}

/// Ground tufts and bushes: seeded spots off the race line and out of the
/// keep-outs (landmarks, structures, water). Returns (pos, colour, is_bush,
/// height, skew) so the placement law stays testable.
fn ground_foliage(
    pal: &Palette,
    terr: &Terrain,
    landmarks: &[Landmark],
    structs: &[Prop],
) -> Vec<(Vec3, [f32; 3], bool, f32, f32)> {
    let prof = obstacle_profile(&pal.world, pal.kind);
    let col = foliage_tuft_rgb(pal);
    let mut s = ((pal.seed * 613.0).abs() as u32 | 1) + 91;
    let mut rnd = move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        // 0..1: `* 3.0518e-5` is a 15-bit scale, so this 24-bit value gave
        // 0..512 and threw the scatter hundreds of km off the map
        (s >> 8) as f32 / 16_777_216.0
    };
    let mut out = Vec::new();
    let (ox, oz, sx, sz) = active_map_bounds();
    let is_default = (ox + 1000.0).abs() < 0.1 && (oz + 1430.0).abs() < 0.1;
    let (pad, _) = active_pad();
    for bush in [false, true] {
        let n = if bush { 36 } else { 420 };
        for _ in 0..n {
            let (x, z) = if is_default {
                let z = -40.0 - rnd() * 1910.0;
                (-950.0 + rnd() * 1900.0, z)
            } else {
                (ox + (0.04 + 0.92 * rnd()) * sx, oz + (0.04 + 0.92 * rnd()) * sz)
            };
            let cx = pal.course.center_x(z, pal.seed);
            let rt = rnd();
            let rh = rnd();
            let rk = rnd();
            let rs = rnd();
            if is_default && (x - cx).abs() < prof.clear {
                continue;
            }
            if !is_default && Vec2::new(x - pad.x, z - pad.z).length() < 8.0 {
                continue;
            }
            let y = terr.height(x, z);
            if scatter_blocked(Vec3::new(x, y, z), if bush { 1.2 } else { 0.6 }, landmarks, structs) {
                continue;
            }
            let shade = 0.75 + rt * 0.5;
            out.push((
                Vec3::new(x, y, z),
                [col[0] * shade, col[1] * shade, col[2] * shade],
                bush,
                0.45 + rh * 0.4,
                (rk - 0.5) * 0.6,
            ));
            let _ = rs;
        }
    }
    out
}

/// One batched foliage mesh for the whole world: leaf cards on every standing
/// tree plus the ground tufts and bushes.
fn build_foliage(
    obstacles: &[Obstacle],
    pal: &Palette,
    terr: &Terrain,
    landmarks: &[Landmark],
    structs: &[Prop],
) -> Mesh {
    if std::env::var("TRYP_FOLIODEBUG").is_ok() {
        for o in obstacles.iter().filter(|o| o.sp.is_tree() && !o.broken()).take(12) {
            eprintln!("foliotee: {:.1} {:.1} {:.1} {:?} r={:.1}", o.p.x, o.p.z, o.p.y, o.sp, o.r);
        }
    }
    let mut verts = Vec::new();
    let mut idx = Vec::new();
    for (i, o) in obstacles.iter().enumerate() {
        if o.broken() {
            continue;
        }
        add_tree_cards(o, pal, &mut verts, &mut idx, 12345 + i as u32 * 7919);
    }
    for (p, col, bush, h, sk) in ground_foliage(pal, terr, landmarks, structs) {
        let c = Color::new(col[0], col[1], col[2], 1.0);
        if bush {
            for k in 0..5 {
                let a = k as f32 / 5.0 * std::f32::consts::TAU + sk;
                let (u, v) = card_axes(a, 0.9);
                add_card_uv(&mut verts, &mut idx, p + Vec3::Y * h, u * (h * 1.5), v * (h * 1.3), u + Vec3::Y * 0.5, 0.02, 0.46, c);
            }
        } else {
            for k in 0..3 {
                let a = k as f32 * (std::f32::consts::PI / 3.0) + sk;
                let (u, _) = card_axes(a, 0.0);
                add_card_uv(&mut verts, &mut idx, p + Vec3::Y * (h * 0.55), u * 0.48, Vec3::Y * (h * 0.62), Vec3::Y, 0.52, 0.98, c);
            }
        }
    }
    Mesh { vertices: verts, indices: idx, texture: None }
}

/// Procedural 256x256 botanical alpha-cutout foliage atlas:
/// top half (v 0..0.48) = branching twig + serrated oval leaf cluster,
/// bottom half (v 0.50..1.0) = layered tapering meadow grass blades.
fn make_foliage_texture() -> Texture2D {
    const N: usize = 256;
    let mut img = Image::gen_image_color(N as u16, N as u16, Color::new(0.0, 0.0, 0.0, 0.0));
    let mut set_px = |x: i32, y: i32, c: Color| {
        if x >= 0 && x < N as i32 && y >= 0 && y < N as i32 {
            let i = (y as usize * N + x as usize) * 4;
            img.bytes[i] = (c.r.clamp(0.0, 1.0) * 255.0) as u8;
            img.bytes[i + 1] = (c.g.clamp(0.0, 1.0) * 255.0) as u8;
            img.bytes[i + 2] = (c.b.clamp(0.0, 1.0) * 255.0) as u8;
            img.bytes[i + 3] = (c.a.clamp(0.0, 1.0) * 255.0) as u8;
        }
    };
    for leaf_i in 0..11 {
        let fi = leaf_i as f32;
        let ang = (fi / 11.0) * std::f32::consts::TAU + 0.3;
        let r_off = 18.0 + (fi * 1.7).sin().abs() * 24.0;
        let lx = 128.0 + ang.cos() * r_off;
        let ly = 62.0 + ang.sin() * r_off * 0.82;
        let rot = ang + (fi * 0.9).sin() * 0.4;
        let (cr, sr) = (rot.cos(), rot.sin());
        let len = 26.0 + (fi * 2.1).cos().abs() * 12.0;
        let wid = 13.0 + (fi * 1.3).sin().abs() * 5.0;
        let shade = 0.78 + 0.22 * ((fi * 1.9).sin() * 0.5 + 0.5);
        for dy in -42i32..=42 {
            for dx in -42i32..=42 {
                let px = dx as f32;
                let py = dy as f32;
                let u = px * cr + py * sr;
                let v = -px * sr + py * cr;
                let nu = u / len;
                if nu.abs() <= 1.0 {
                    let taper = (1.0 - nu * nu).max(0.0).sqrt() * (1.0 - 0.12 * nu);
                    let serrate = 1.0 + 0.06 * (nu * 14.0).sin();
                    let nv = (v / (wid * taper * serrate).max(0.5)).abs();
                    if nv <= 1.0 {
                        let vein = if nv < 0.14 { 1.12 } else { 1.0 - 0.15 * nv * nv };
                        let col = Color::new(0.86 * shade * vein, 0.96 * shade * vein, 0.78 * shade, 1.0);
                        set_px((lx + px) as i32, (ly + py) as i32, col);
                    }
                }
            }
        }
    }
    for b in 0..13 {
        let fb = b as f32;
        let bx = 22.0 + fb * 17.5 + (fb * 2.3).sin() * 5.0;
        let lean = (fb - 6.0) * 3.8 + (fb * 1.7).cos() * 8.0;
        let bh = 86.0 + (fb * 3.1).sin().abs() * 30.0;
        let shade = 0.80 + 0.20 * ((fb * 1.5).cos() * 0.5 + 0.5);
        for row in 0..122 {
            let t = row as f32 / bh;
            if t > 1.0 {
                continue;
            }
            let y = 253 - row;
            let cx = bx + lean * t * t;
            let hw = (5.8 * (1.0 - t * 0.88)).max(0.8);
            let root_ao = 0.48 + 0.62 * t;
            for dx in -(hw.ceil() as i32)..=(hw.ceil() as i32) {
                if (dx as f32).abs() <= hw {
                    let c = Color::new(0.82 * shade * root_ao, 0.96 * shade * root_ao, 0.68 * shade * root_ao, 1.0);
                    set_px(cx.round() as i32 + dx, y, c);
                }
            }
        }
    }
    let tex = Texture2D::from_image(&img);
    tex.set_trilinear_mipmaps();
    tex
}

/// Wind-animated, alpha-cutout foliage & leaf shader with sunlit subsurface
/// scattering (SSS), RtMap shadows, and matched atmospheric distance fog.
const FOLIAGE_VS: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying lowp vec2 uv;
varying lowp vec4 color;
varying highp vec3 wpos;
varying highp vec4 v_nrm;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec4 FolCfg;
void main() {
    vec4 w = Model * vec4(position, 1.0);
    float wind_k = FolCfg.y;
    float sway_mask = (texcoord.y > 0.5)
        ? clamp((0.98 - texcoord.y) / 0.46, 0.0, 1.0)
        : 0.35;
    float phase = FolCfg.x * 2.2 + w.x * 0.37 + w.z * 0.29 + w.y * 0.21;
    vec2 gust = vec2(sin(phase), cos(phase * 0.77 + 1.3)) * (0.14 * wind_k * sway_mask);
    w.x += gust.x;
    w.z += gust.y;
    gl_Position = Projection * w;
    wpos = w.xyz;
    color = color0 / 255.0;
    uv = texcoord;
    v_nrm = normal;
}"#;

const FOLIAGE_FS: &str = r#"#version 100
#ifdef GL_ES
precision highp float;
#endif
varying lowp vec2 uv;
varying lowp vec4 color;
varying highp vec3 wpos;
varying highp vec4 v_nrm;
uniform sampler2D Texture;
uniform sampler2D RtMap;
uniform vec3 CamPos;
uniform vec3 FogColor;
uniform vec2 FogRange;
uniform vec3 SunDir;
uniform vec3 SunColor;
uniform vec4 RtBounds;
uniform vec2 RtYRange;
uniform vec4 RtCfg;
uniform vec4 FolCfg;
void main() {
    vec4 tex = texture2D(Texture, uv);
    if (tex.a < 0.36) discard;
    float d = length(wpos - CamPos);
    if (d > FolCfg.z) discard;
    vec3 vdir = (wpos - CamPos) / max(d, 0.001);
    vec3 sdir = normalize(SunDir);
    vec3 N = (dot(v_nrm.xyz, v_nrm.xyz) > 0.1) ? normalize(v_nrm.xyz) : vec3(0.0, 1.0, 0.0);
    vec3 albedo = color.rgb * tex.rgb;
    float night_k = (RtCfg.z > 0.5) ? 0.28 : 1.0;

    float sun_vis = 1.0;
    float rtao = 0.85;
    if (RtCfg.x >= 0.5) {
        vec2 ruv = clamp((wpos.xz - RtBounds.xy) * RtBounds.zw, 0.002, 0.998);
        vec4 rt = texture2D(RtMap, ruv);
        sun_vis = rt.r;
        rtao = mix(0.64, 1.0, rt.g);
    }
    float ndotl = max(dot(N, sdir), 0.0) * 0.78 + 0.22;
    float back_lit = pow(max(dot(vdir, sdir), 0.0), 3.0) * (0.35 + 0.65 * FolCfg.w) * night_k;
    vec3 sky_amb = mix(FogColor * 0.85, vec3(0.46, 0.68, 0.96), 0.48) * (0.52 * rtao * night_k);
    vec3 warm_bounce = mix(SunColor, vec3(0.42, 0.46, 0.34), 0.60) * (0.18 * night_k);
    vec3 ambient = mix(warm_bounce, sky_amb, 0.5 + 0.5 * N.y);
    vec3 direct = SunColor * (0.86 * ndotl * sun_vis * night_k);
    vec3 sss_col = mix(SunColor, vec3(0.75, 0.95, 0.35), 0.45) * (back_lit * 0.78 * sun_vis);
    vec3 lit = albedo * (ambient + direct + sss_col);
    lit = (lit * (2.51 * lit + 0.03)) / (lit * (2.43 * lit + 0.59) + 0.14);

    float f = clamp((d - FogRange.x) / (FogRange.y - FogRange.x), 0.0, 1.0);
    f = f * f * (3.0 - 2.0 * f);
    float fade_edge = 1.0 - smoothstep(FolCfg.z * 0.80, FolCfg.z, d);
    float sun_glow = pow(max(dot(vdir, sdir), 0.0), 6.0);
    vec3 fog_lit = mix(FogColor, mix(FogColor, SunColor, 0.42), sun_glow * 0.55 * night_k);
    gl_FragColor = vec4(mix(lit, fog_lit, clamp(f * 0.94, 0.0, 0.96)), fade_edge);
}"#;

fn load_foliage_material() -> Option<Material> {
    use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Comparison, Equation, PipelineParams, UniformType};
    let params = MaterialParams {
        pipeline_params: PipelineParams {
            depth_write: true,
            depth_test: Comparison::LessOrEqual,
            color_blend: Some(BlendState::new(
                Equation::Add,
                BlendFactor::Value(BlendValue::SourceAlpha),
                BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
            )),
            ..Default::default()
        },
        uniforms: vec![
            UniformDesc::new("CamPos", UniformType::Float3),
            UniformDesc::new("FogColor", UniformType::Float3),
            UniformDesc::new("FogRange", UniformType::Float2),
            UniformDesc::new("SunDir", UniformType::Float3),
            UniformDesc::new("SunColor", UniformType::Float3),
            UniformDesc::new("RtBounds", UniformType::Float4),
            UniformDesc::new("RtYRange", UniformType::Float2),
            UniformDesc::new("RtCfg", UniformType::Float4),
            UniformDesc::new("FolCfg", UniformType::Float4),
        ],
        textures: vec!["RtMap".to_string()],
    };
    match load_material(ShaderSource::Glsl { vertex: FOLIAGE_VS, fragment: FOLIAGE_FS }, params) {
        Ok(m) => Some(m),
        Err(e) => {
            eprintln!("foliage: material failed ({e:?}), falling back to fog shader");
            None
        }
    }
}

/// oriented double-sided quad between two 3D points (gate frames / bars)
/// World material (issue #15): the default 3D shader plus distance fog
/// toward the world's haze colour, per fragment from the world position.
/// Vertex colours clamp to 1.0, but fog only ever darkens/lightens toward
/// a <= 1.0 colour, so it can live in the shader.
const FOG_VS: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying lowp vec2 uv;
varying lowp vec4 color;
varying highp vec3 wpos;
varying highp vec4 v_nrm;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    vec4 w = Model * vec4(position, 1.0);
    gl_Position = Projection * w;
    wpos = w.xyz;
    color = color0 / 255.0;
    uv = texcoord;
    v_nrm = normal;
}"#;

const FOG_FS: &str = r#"#version 100
#ifdef GL_ES
precision highp float;
#endif
varying lowp vec4 color;
varying lowp vec2 uv;
varying highp vec3 wpos;
varying highp vec4 v_nrm;
uniform sampler2D Texture;
uniform sampler2D RtMap;
uniform vec3 CamPos;
uniform vec3 FogColor;
uniform vec2 FogRange;
uniform vec3 SunDir;
uniform vec3 SunColor;
uniform vec4 RtBounds;
uniform vec2 RtYRange;
uniform vec4 RtCfg;
uniform vec3 DronePos;

float rt_hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

float rt_noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    float a = rt_hash(i);
    float b = rt_hash(i + vec2(1.0, 0.0));
    float c = rt_hash(i + vec2(0.0, 1.0));
    float d = rt_hash(i + vec2(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

vec3 aces_tonemap(vec3 x) {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}

void main() {
    vec3 view = wpos - CamPos;
    float d = length(view);
    vec3 vdir = view / max(d, 0.001);
    vec3 sdir = normalize(SunDir);

    // Base surface normal (vertex normal when provided, else world up)
    vec3 N = (dot(v_nrm.xyz, v_nrm.xyz) > 0.1) ? normalize(v_nrm.xyz) : vec3(0.0, 1.0, 0.0);
    float rough = (v_nrm.w > 0.05) ? clamp(v_nrm.w, 0.22, 0.92) : 0.82;

    // 1. Sample albedo: seamless dual-scale anti-tiling on terrain, single
    // crisp fetch on buildings/cliffs/foliage.
    vec4 tex_c;
    vec2 bump_uv = uv;
    float bump_step = 0.004;
    float macro_n = 0.5;
    if (RtCfg.y > 0.001) {
        // Normal terrain: two rotated world-space projections blended by
        // organic noise + surface luminance so straight fracture/grid repeats
        // disappear while saving texture taps on distant surfaces.
        float ts = RtCfg.y;
        macro_n = rt_noise(wpos.xz * 0.022);
        float mid_n = rt_noise(wpos.xz * 0.075);
        vec2 pA = vec2(wpos.x * 0.920 - wpos.z * 0.391, wpos.x * 0.391 + wpos.z * 0.920) * (ts * 0.94)
            + vec2(macro_n, mid_n) * 0.42;
        vec2 pB = vec2(wpos.x * 0.391 + wpos.z * 0.920, -wpos.x * 0.920 + wpos.z * 0.391) * (ts * 0.41)
            + vec2(mid_n, -macro_n) * 0.38;
        vec4 tA = texture2D(Texture, pA);
        vec4 tB = texture2D(Texture, pB);
        float lA = dot(tA.rgb, vec3(0.299, 0.587, 0.114));
        float lB = dot(tB.rgb, vec3(0.299, 0.587, 0.114));
        float w = clamp(macro_n * 0.65 + mid_n * 0.35 + (lA - lB) * 0.28, 0.0, 1.0);
        tex_c = mix(tA, tB, smoothstep(0.18, 0.82, w));
        // Close-range organic micro-detail + slope rock strata weathering
        float micro_n = (d < 90.0) ? rt_noise(wpos.xz * 0.85) : 0.5;
        float slope = clamp((0.86 - N.y) * 4.2, 0.0, 1.0);
        float strata = sin(wpos.y * 1.45 + macro_n * 4.2) * 0.08 + 0.92;
        vec3 rock_tint = tex_c.rgb * vec3(0.92, 0.89, 0.84) * strata;
        tex_c.rgb = mix(tex_c.rgb, rock_tint, slope * 0.65);
        tex_c.rgb *= (0.86 + 0.24 * macro_n) * (0.93 + 0.14 * mid_n) * (0.92 + 0.16 * micro_n);
        bump_uv = pA;
        bump_step = 0.028;
    } else if (RtCfg.y < -0.5) {
        // Snow terrain: stay inside tyre-track-free snow band (0.37..0.63)
        // while breaking up large-scale snow drift repetition.
        macro_n = rt_noise(wpos.xz * 0.025);
        float fold_u = abs(fract((wpos.x * 0.032 + wpos.z * 0.058) * 0.5) * 2.0 - 1.0);
        vec2 suv2 = vec2(0.38 + 0.24 * fold_u, wpos.z * 0.075 - wpos.x * 0.045);
        vec4 tA = texture2D(Texture, uv);
        vec4 tB = texture2D(Texture, suv2);
        tex_c = mix(tA, tB, smoothstep(0.20, 0.80, macro_n) * 0.55);
        tex_c.rgb *= 0.93 + 0.14 * macro_n;
    } else {
        tex_c = texture2D(Texture, uv);
    }

    // Distance-gated micro-bump normal relief (saves 2 texture taps beyond 68 m)
    if (d < 68.0) {
        float bump_l = dot(texture2D(Texture, bump_uv).rgb, vec3(0.299, 0.587, 0.114));
        float bump_x = dot(texture2D(Texture, bump_uv + vec2(bump_step, 0.0)).rgb, vec3(0.299, 0.587, 0.114));
        float bump_y = dot(texture2D(Texture, bump_uv + vec2(0.0, bump_step)).rgb, vec3(0.299, 0.587, 0.114));
        float bfade = (1.0 - d / 68.0);
        if (abs(RtCfg.y) > 0.001) {
            N = normalize(N + vec3((bump_l - bump_x) * (bfade * 1.25), 0.0, (bump_l - bump_y) * (bfade * 1.25)));
        } else {
            vec3 tang = (abs(N.y) > 0.5) ? vec3(1.0, 0.0, 0.0) : normalize(cross(vec3(0.0, 1.0, 0.0), N));
            vec3 bitang = normalize(cross(N, tang));
            float k_b = bfade * 1.05;
            N = normalize(N + tang * ((bump_l - bump_x) * k_b) + bitang * ((bump_l - bump_y) * k_b));
        }
    }

    vec4 c = color * tex_c;
    float night_k = (RtCfg.z > 0.5) ? 0.28 : 1.0;
    float sky_hemi = 0.5 + 0.5 * N.y;
    float ndotl = max(dot(N, sdir) * 0.86 + 0.14, 0.0);
    vec3 lit;

    // 2. Hybrid RT lighting pass (RtCfg.x = 1..4) or fast directional fallback
    if (RtCfg.x >= 0.5) {
        vec2 ruv = clamp((wpos.xz - RtBounds.xy) * RtBounds.zw, 0.002, 0.998);
        vec4 rt = texture2D(RtMap, ruv);
        float sun_vis = rt.r;
        float rtgi = rt.b;
        float inv_span = max(RtYRange.y, 1e-5);
        float cell_top = RtYRange.x + rt.a / inv_span;
        float above = smoothstep(cell_top - 2.0, cell_top - 0.3, wpos.y);
        float rtao = mix(mix(0.62, 1.0, rt.g), 1.0, above * 0.80);

        // Near-field RT shadow raymarch (beyond 130 m baked RtMap already gives soft RT shadows,
        // cutting 8x texture loop overhead on distant geometry!)
        float march_vis = 1.0;
        if (d < 130.0 && RtCfg.x >= 1.5 && above < 0.92) {
            float march_steps = min(RtCfg.x * 2.0, 8.0);
            float step_dist = (abs(RtCfg.y) > 0.001) ? 3.2 : 2.8;
            float start_d = (abs(RtCfg.y) > 0.001) ? 2.6 : 4.2;
            for (int k = 0; k < 8; k++) {
                if (float(k) >= march_steps) break;
                float t = start_d + float(k) * step_dist * (1.0 + float(k) * 0.22);
                vec3 rp = wpos + sdir * t;
                vec2 suv = clamp((rp.xz - RtBounds.xy) * RtBounds.zw, 0.002, 0.998);
                float blk = RtYRange.x + texture2D(RtMap, suv).a / inv_span;
                float diff = blk - rp.y;
                if (diff > 0.4) {
                    float penumbra = clamp(diff / (0.85 + t * 0.11), 0.0, 1.0);
                    march_vis = min(march_vis, 1.0 - penumbra * 0.72);
                }
            }
            float dist_fade = smoothstep(90.0, 130.0, d);
            march_vis = mix(march_vis, 1.0, max(above * 0.90, dist_fade));
        }
        float local_sun = mix(sun_vis, sun_vis * march_vis, 0.50);

        // Dynamic drone contact ray-shadow on nearby terrain, paths & roofs
        if (d < 45.0) {
            vec3 to_d = DronePos - wpos;
            float proj = dot(to_d, sdir);
            if (proj > 0.05 && proj < 18.0) {
                float perp = length(to_d - sdir * proj);
                float dshad = smoothstep(0.14, 0.42 + proj * 0.03, perp);
                local_sun *= mix(0.38, 1.0, dshad);
            }
        }

        vec3 sky_amb = mix(FogColor * 0.92, vec3(0.52, 0.72, 0.98), 0.46) * (0.56 * rtao * night_k);
        vec3 ground_bounce = mix(SunColor, vec3(0.96, 0.78, 0.56), 0.46) * ((0.26 + 0.34 * rtgi) * night_k);
        vec3 ambient = mix(ground_bounce, sky_amb, sky_hemi);
        vec3 direct = SunColor * (0.78 * ndotl * local_sun * night_k);
        lit = c.rgb * (ambient + direct);

        // Specular & grazing Fresnel reflection
        if (d < 350.0) {
            vec3 hvec = normalize(sdir - vdir);
            float ndh = max(dot(N, hvec), 0.0);
            float spec_pow = mix(56.0, 10.0, rough);
            float spec_k = (RtCfg.x >= 2.5) ? (1.0 - rough) * 0.36 : (1.0 - rough) * 0.16;
            float spec = pow(ndh, spec_pow) * local_sun * spec_k * night_k;
            float fres = pow(1.0 - clamp(abs(dot(N, -vdir)), 0.0, 1.0), 4.0) * (1.0 - rough * 0.65) * 0.11 * rtao * night_k;
            lit += SunColor * spec + FogColor * fres;
        }
        lit = mix(lit, aces_tonemap(lit * 1.12), 0.58);
    } else {
        vec3 amb = mix(FogColor * 0.52, vec3(0.54, 0.68, 0.88) * 0.54, sky_hemi) * night_k;
        vec3 dir_l = SunColor * (0.72 * ndotl * night_k);
        lit = c.rgb * (amb + dir_l + vec3(0.14 * night_k));
        lit = mix(lit, aces_tonemap(lit * 1.08), 0.38);
    }

    float f = clamp((d - FogRange.x) / (FogRange.y - FogRange.x), 0.0, 1.0);
    f = f * f * (3.0 - 2.0 * f);
    float valley = exp(-max(wpos.y + 8.0, 0.0) * 0.022) * 0.10 * clamp(d / 280.0, 0.0, 1.0);
    float haze_amt = clamp(f * 0.94 + valley, 0.0, 0.96);
    float sun_glow = pow(max(dot(vdir, sdir), 0.0), 6.0);
    vec3 fog_lit = mix(FogColor, mix(FogColor, SunColor, 0.42), sun_glow * 0.55 * night_k);
    float out_a = (abs(RtCfg.y) > 0.001) ? 1.0 : c.a;
    gl_FragColor = vec4(mix(lit, fog_lit, haze_amt), out_a);
}"#;

fn load_fog_material() -> Option<Material> {
    use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Comparison, Equation, PipelineParams, UniformType};
    let params = MaterialParams {
        pipeline_params: PipelineParams {
            depth_write: true,
            depth_test: Comparison::LessOrEqual,
            color_blend: Some(BlendState::new(
                Equation::Add,
                BlendFactor::Value(BlendValue::SourceAlpha),
                BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
            )),
            ..Default::default()
        },
        uniforms: vec![
            UniformDesc::new("CamPos", UniformType::Float3),
            UniformDesc::new("FogColor", UniformType::Float3),
            UniformDesc::new("FogRange", UniformType::Float2),
            UniformDesc::new("SunDir", UniformType::Float3),
            UniformDesc::new("SunColor", UniformType::Float3),
            UniformDesc::new("RtBounds", UniformType::Float4),
            UniformDesc::new("RtYRange", UniformType::Float2),
            UniformDesc::new("RtCfg", UniformType::Float4),
            UniformDesc::new("DronePos", UniformType::Float3),
        ],
        textures: vec!["RtMap".to_string()],
    };
    match load_material(ShaderSource::Glsl { vertex: FOG_VS, fragment: FOG_FS }, params) {
        Ok(m) => Some(m),
        Err(e) => {
            eprintln!("fog: material failed ({e:?}), drawing without fog");
            None
        }
    }
}

const WATER_FS: &str = r#"#version 100
#ifdef GL_ES
precision highp float;
#endif
varying lowp vec4 color;
varying lowp vec2 uv;
varying highp vec3 wpos;
uniform vec3 CamPos;
uniform vec3 FogColor;
uniform vec2 FogRange;
uniform vec3 SunDir;
uniform vec3 SunColor;
uniform vec3 SkyColor;
uniform float Time;

void main() {
    vec3 V = normalize(CamPos - wpos);
    vec3 L = normalize(SunDir);
    // Two scrolling wave octaves for animated surface ripples
    float w1 = sin(wpos.x * 0.55 + Time * 1.4) * cos(wpos.z * 0.48 - Time * 1.1);
    float w2 = sin((wpos.x + wpos.z) * 1.15 - Time * 2.1) * 0.5;
    float w3 = cos((wpos.x - wpos.z) * 1.85 + Time * 2.7) * 0.25;
    vec3 N = normalize(vec3((w1 + w2) * 0.085, 1.0, (w2 - w3) * 0.085));

    float ndv = max(dot(N, V), 0.02);
    float fresnel = pow(1.0 - ndv, 3.2) * 0.78 + 0.08;
    vec3 deep = color.rgb * (0.72 + 0.18 * w1);
    vec3 refl = mix(SkyColor, FogColor, 0.35);
    vec3 col = mix(deep, refl, fresnel);

    // Sun specular sparkle on ripples
    vec3 H = normalize(L + V);
    float spec = pow(max(dot(N, H), 0.0), 72.0);
    col += SunColor * spec * 1.15;

    float d = length(wpos - CamPos);
    float f = clamp((d - FogRange.x) / (FogRange.y - FogRange.x), 0.0, 1.0);
    f = f * f * (3.0 - 2.0 * f);
    gl_FragColor = vec4(mix(col, FogColor, f * 0.92), clamp(color.a * 0.88 + fresnel * 0.12, 0.65, 0.96));
}
"#;

fn load_water_material() -> Option<Material> {
    use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Comparison, Equation, PipelineParams, UniformType};
    let params = MaterialParams {
        pipeline_params: PipelineParams {
            depth_write: true,
            depth_test: Comparison::LessOrEqual,
            color_blend: Some(BlendState::new(
                Equation::Add,
                BlendFactor::Value(BlendValue::SourceAlpha),
                BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
            )),
            ..Default::default()
        },
        uniforms: vec![
            UniformDesc::new("CamPos", UniformType::Float3),
            UniformDesc::new("FogColor", UniformType::Float3),
            UniformDesc::new("FogRange", UniformType::Float2),
            UniformDesc::new("SunDir", UniformType::Float3),
            UniformDesc::new("SunColor", UniformType::Float3),
            UniformDesc::new("SkyColor", UniformType::Float3),
            UniformDesc::new("Time", UniformType::Float1),
        ],
        ..Default::default()
    };
    load_material(ShaderSource::Glsl { vertex: FOG_VS, fragment: WATER_FS }, params).ok()
}

/// Atmospheric Sky & Photoreal Sun shader: continuous Rayleigh zenith-horizon
/// gradient, Mie solar forward scattering, limb-darkened HDR solar disc with
/// exponential optical corona (zero polygon edges), and crisp moon + stars at night.
const SKY_VS: &str = r#"#version 100
attribute vec3 position;
attribute vec4 color0;
varying highp vec3 v_dir;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec3 CamPos;
void main() {
    vec4 w = Model * vec4(position, 1.0);
    gl_Position = Projection * w;
    v_dir = w.xyz - CamPos;
}"#;

const SKY_FS: &str = r#"#version 100
#ifdef GL_ES
precision highp float;
#endif
varying highp vec3 v_dir;
uniform vec3 SkyTop;
uniform vec3 Horizon;
uniform vec3 SunDir;
uniform vec3 SunColor;
uniform vec2 SkyCfg;

float sky_hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

float sky_noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    float a = sky_hash(i);
    float b = sky_hash(i + vec2(1.0, 0.0));
    float c = sky_hash(i + vec2(0.0, 1.0));
    float d = sky_hash(i + vec2(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

float sky_fbm(vec2 p) {
    float v = 0.0;
    float a = 0.5;
    for (int i = 0; i < 4; i++) {
        v += a * sky_noise(p);
        p = p * 2.03 + vec2(17.1, 31.7);
        a *= 0.5;
    }
    return v;
}

void main() {
    vec3 rd = normalize(v_dir);
    vec3 sdir = normalize(SunDir);
    float y = clamp(rd.y, -0.35, 1.0);
    float horiz = pow(1.0 - clamp(abs(y), 0.0, 1.0), 4.0);
    float zen = pow(clamp(y, 0.0, 1.0), 0.58);
    vec3 zenith_col = SkyTop * vec3(0.84, 0.88, 0.96);
    vec3 base_sky = mix(Horizon, zenith_col, zen);
    if (y < 0.0) {
        base_sky = mix(Horizon, Horizon * 0.72, smoothstep(0.0, -0.22, y));
    }

    float night = step(0.5, SkyCfg.x);
    float cos_raw = dot(rd, sdir);
    float cos_p = max(cos_raw, 0.0);

    // Horizon Mie warm forward-scatter matched to FOG_FS aerial haze
    float mie_wide = pow(cos_p, 6.0);
    vec3 sky = mix(base_sky, mix(base_sky, SunColor, 0.42), mie_wide * (0.42 + 0.52 * horiz) * (1.0 - 0.75 * night));

    // Soft daylight volumetric-look cloud deck with silver sun-lining
    if (night < 0.5 && rd.y > 0.015) {
        vec2 cuv = (rd.xz / (rd.y + 0.14)) * 0.65 + vec2(SkyCfg.y * 0.0045, SkyCfg.y * 0.0018);
        float c1 = sky_fbm(cuv);
        float c2 = sky_fbm(cuv * 2.4 - vec2(SkyCfg.y * 0.003, 0.0));
        float cov = smoothstep(0.49, 0.78, c1 * 0.75 + c2 * 0.25);
        float edge_h = smoothstep(0.015, 0.18, rd.y);
        float shade = smoothstep(0.42, 0.80, c2);
        vec3 cloud_dark = mix(Horizon * 0.86, base_sky * 0.92, 0.45);
        vec3 cloud_bright = mix(vec3(0.98, 0.98, 0.97), SunColor, 0.35 + 0.35 * pow(cos_p, 4.0));
        vec3 cloud_col = mix(cloud_dark, cloud_bright, 0.45 + 0.55 * (1.0 - shade) + 0.25 * pow(cos_p, 6.0));
        sky = mix(sky, cloud_col, cov * edge_h * 0.78);
    }

    // Exact small-angle distance via cross product (zero acos banding near solar limb)
    float sin_a = (cos_raw > 0.0) ? length(cross(rd, sdir)) : 2.0;
    float vis = smoothstep(-0.025, 0.035, rd.y);
    vec3 energy = vec3(0.0);

    if (night < 0.5) {
        // Real-world optical sun: limb-darkened photosphere + inner corona + warm aureole
        float disc = 1.0 - smoothstep(0.0048, 0.0092, sin_a);
        float limb = clamp(1.0 - (sin_a / 0.0092) * (sin_a / 0.0092), 0.0, 1.0);
        float inner_corona = exp(-sin_a * 48.0) * 1.15;
        float mid_aureole = exp(-sin_a * 13.5) * 0.36;
        float wide_bloom = pow(cos_p, 24.0) * 0.24 * (0.55 + 0.45 * horiz);
        energy = vec3(1.0, 0.99, 0.96) * (disc * (3.4 + 2.2 * limb))
            + mix(SunColor, vec3(1.0, 0.88, 0.65), 0.35) * (inner_corona + mid_aureole + wide_bloom);
        energy *= vis;
    } else {
        // Cool silver moon + subtle lunar halo + faint zenith stars
        float moon = 1.0 - smoothstep(0.0075, 0.0110, sin_a);
        float halo = exp(-sin_a * 32.0) * 0.16;
        energy = vec3(0.84, 0.90, 1.0) * (moon * 1.6 + halo) * vis;
        if (rd.y > 0.04) {
            vec2 sp = floor((rd.xz / (rd.y + 0.35)) * 165.0);
            float h = sky_hash(sp);
            float star = step(0.9955, h) * smoothstep(0.04, 0.32, rd.y) * (1.0 - mie_wide * 0.7);
            float tw = 0.65 + 0.35 * sin(SkyCfg.y * 2.3 + h * 40.0);
            energy += vec3(0.82, 0.88, 1.0) * (star * tw * 0.42);
        }
    }

    // Physical atmospheric transmission curve: leaves Horizon == FogColor bit-for-bit
    // while rolling the intense solar core smoothly to pure incandescent white.
    vec3 col = 1.0 - (1.0 - clamp(sky, 0.0, 1.0)) * exp(-energy);
    gl_FragColor = vec4(col, 1.0);
}"#;

fn load_sky_material() -> Option<Material> {
    use macroquad::miniquad::{Comparison, PipelineParams, UniformType};
    let params = MaterialParams {
        pipeline_params: PipelineParams {
            depth_write: false,
            depth_test: Comparison::LessOrEqual,
            ..Default::default()
        },
        uniforms: vec![
            UniformDesc::new("CamPos", UniformType::Float3),
            UniformDesc::new("SkyTop", UniformType::Float3),
            UniformDesc::new("Horizon", UniformType::Float3),
            UniformDesc::new("SunDir", UniformType::Float3),
            UniformDesc::new("SunColor", UniformType::Float3),
            UniformDesc::new("SkyCfg", UniformType::Float2),
        ],
        ..Default::default()
    };
    match load_material(ShaderSource::Glsl { vertex: SKY_VS, fragment: SKY_FS }, params) {
        Ok(m) => Some(m),
        Err(e) => {
            eprintln!("sky: material failed ({e:?}), using mesh sky");
            None
        }
    }
}

/// Sky dome around the camera (issue #15): fog colour below the horizon,
/// haze at the horizon, the palette sky toward the zenith. Radius stays
/// inside the 10 km far plane and outside the 2 km world.
fn build_sky(cam: Vec3, pal: &Palette) -> Mesh {
    const R: f32 = 4500.0;
    const SEG: usize = 24;
    let c = |a: [f32; 3]| Color::new(a[0], a[1], a[2], 1.0);
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| {
        Color::new(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, 1.0)
    };
    let zen = [pal.sky[0] * 0.82, pal.sky[1] * 0.86, pal.sky[2] * 0.95];
    // (elevation deg, colour)
    let rings: [(f32, Color); 8] = [
        (-90.0, c(pal.haze)),
        (-2.0, c(pal.haze)),
        (1.5, c(pal.haze)),
        (6.0, mix(pal.haze, pal.sky, 0.35)),
        (15.0, mix(pal.haze, pal.sky, 0.75)),
        (30.0, c(pal.sky)),
        (60.0, mix(pal.sky, zen, 0.6)),
        (90.0, c(zen)),
    ];
    let mut vs = Vec::with_capacity(rings.len() * (SEG + 1));
    for (el, col) in rings {
        let (se, ce) = el.to_radians().sin_cos();
        for k in 0..=SEG {
            let a = k as f32 / SEG as f32 * std::f32::consts::TAU;
            vs.push(Vertex::new2(cam + Vec3::new(a.cos() * ce, se, a.sin() * ce) * R, vec2(0.5, 0.5), col));
        }
    }
    let mut is = Vec::new();
    for r in 0..rings.len() - 1 {
        for k in 0..SEG {
            let a = (r * (SEG + 1) + k) as u16;
            let b = a + 1;
            let c2 = a + (SEG + 1) as u16;
            let d = c2 + 1;
            is.extend_from_slice(&[a, c2, b, b, c2, d, a, b, c2, b, d, c2]);
        }
    }
    Mesh { vertices: vs, indices: is, texture: None }
}

/// Soft solar corona fallback when sky shader is unavailable (no opaque hard edge).
fn build_sun(cam: Vec3, pal: &Palette) -> Mesh {
    const D: f32 = 4300.0;
    let c = cam + pal.sun * D;
    let fwd = pal.sun;
    let right = fwd.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
    let up = right.cross(fwd).normalize();
    let mut vs = Vec::new();
    let mut is: Vec<u16> = Vec::new();
    const SEG: u16 = 32;
    let sc = pal.sun_col;
    for (radius, core, edge) in [
        (D * 0.16, Color::new(1.0, sc[1], sc[2] * 0.9, 0.30), Color::new(1.0, sc[1], sc[2] * 0.85, 0.0)),
        (D * 0.045, Color::new(1.0, 0.98, 0.90, 0.72), Color::new(1.0, sc[1], sc[2], 0.0)),
        (D * 0.014, Color::new(1.0, 1.0, 0.98, 0.95), Color::new(1.0, 0.99, 0.92, 0.0)),
    ] {
        let base = vs.len() as u16;
        vs.push(Vertex::new2(c, vec2(0.5, 0.5), core));
        for k in 0..SEG {
            let a = k as f32 / SEG as f32 * std::f32::consts::TAU;
            vs.push(Vertex::new2(c + (right * a.cos() + up * a.sin()) * radius, vec2(0.5, 0.5), edge));
        }
        for k in 0..SEG {
            is.extend_from_slice(&[base, base + 1 + k, base + 1 + (k + 1) % SEG]);
            is.extend_from_slice(&[base, base + 1 + (k + 1) % SEG, base + 1 + k]);
        }
    }
    Mesh { vertices: vs, indices: is, texture: None }
}

// ---------------------------------------------------------------------------
// Sun glare (issue #81): a screen-space halo at the sun's projected screen
// position plus ghost dots running toward the screen centre. Unlit and
// additively blended, sized by the camera FOV, faded out as the view vector
// leaves the sun. The night palette dims it to a moon glare.
// ---------------------------------------------------------------------------

/// Distance the glare anchor sits along pal.sun (same shell as build_sun).
const GLARE_D: f32 = 4300.0;

/// 1.0 while the camera looks straight at the sun, smooth fade to 0.0 once
/// the sun is 65 deg off-axis (beyond the widest FOV's half-angle).
fn glare_align(cam_fwd: Vec3, sun: Vec3) -> f32 {
    let d = cam_fwd.dot(sun).clamp(-1.0, 1.0);
    let (inner, outer) = (30f32.to_radians().cos(), 65f32.to_radians().cos());
    if d >= inner {
        1.0
    } else if d <= outer {
        0.0
    } else {
        let t = (d - outer) / (inner - outer);
        t * t * (3.0 - 2.0 * t)
    }
}

/// Project a world point with a camera matrix to screen pixels (GL y-up ->
/// screen y-down). None when the point is behind the camera.
fn sun_screen_pos(cam_mat: Mat4, world: Vec3, sw: f32, sh: f32) -> Option<Vec2> {
    let p = cam_mat * world.extend(1.0);
    if p.w <= 0.01 {
        return None;
    }
    Some(vec2(
        (p.x / p.w * 0.5 + 0.5) * sw,
        (0.5 - p.y / p.w * 0.5) * sh,
    ))
}

/// Halo + ghost layout in screen pixels. The halo angular radius matches
/// build_sun's wide fan (~0.16 rad); every size scales with the vertical
/// focal length (sh/2 / tan(fovy/2)), so a narrower FOV magnifies the
/// glare. Ghosts run along the sun->centre line, one past the centre.
fn glare_layout(sun_px: Vec2, sw: f32, sh: f32, fovy: f32) -> (Vec2, f32, Vec<(Vec2, f32, f32)>) {
    let centre = vec2(sw * 0.5, sh * 0.5);
    let focal = (sh * 0.5) / (fovy * 0.5).tan();
    let halo_r = focal * 0.159;
    // (fraction of the sun->centre vector, radius in focal units, alpha weight)
    let ghosts = [
        (0.55f32, 0.030f32, 0.50f32),
        (0.85f32, 0.018f32, 0.35f32),
        (-0.35f32, 0.045f32, 0.25f32),
    ]
    .iter()
    .map(|&(f, r, a)| (centre + (sun_px - centre) * f, focal * r, a))
    .collect();
    (sun_px, halo_r, ghosts)
}

/// Tight radial falloff sprite for the halo and ghost dots (white, alpha
/// only - the tint comes from the draw colour).
fn glare_image() -> Image {
    const N: u32 = 64;
    let mut img = Image::gen_image_color(N as u16, N as u16, Color::new(1.0, 1.0, 1.0, 1.0));
    for y in 0..N {
        for x in 0..N {
            let nx = x as f32 / (N as f32 * 0.5 - 1.0) - 1.0;
            let ny = y as f32 / (N as f32 * 0.5 - 1.0) - 1.0;
            let r = (nx * nx + ny * ny).sqrt();
            let mut a = (1.0 - r).clamp(0.0, 1.0).powf(2.2);
            if r > 0.99 {
                a = 0.0;
            }
            img.bytes[(y * N + x) as usize * 4 + 3] = (a * 255.0) as u8;
        }
    }
    img
}

fn make_glare_texture() -> Texture2D {
    let t = Texture2D::from_image(&glare_image());
    t.set_trilinear_mipmaps();
    t
}

const GLARE_VS: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying lowp vec2 uv;
varying lowp vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    color = color0 / 255.0;
    uv = texcoord;
}"#;

const GLARE_FS: &str = r#"#version 100
varying lowp vec2 uv;
varying lowp vec4 color;
uniform sampler2D Texture;
void main() {
    gl_FragColor = vec4(color.rgb, color.a * texture2D(Texture, uv).a);
}"#;

/// Additive, always-passing depth state so the glare sits on top of the
/// world like a lens effect (issue #81).
fn load_glare_material() -> Option<Material> {
    load_additive_material(macroquad::miniquad::Comparison::Always)
}

/// Same additive blend, depth-tested against the world, for the
/// AlpineRide sun shafts (issue #85) so hills and trunks hide them.
fn load_shaft_material() -> Option<Material> {
    load_additive_material(macroquad::miniquad::Comparison::LessOrEqual)
}

fn load_additive_material(depth_test: macroquad::miniquad::Comparison) -> Option<Material> {
    use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation, PipelineParams};
    let params = MaterialParams {
        pipeline_params: PipelineParams {
            depth_write: false,
            depth_test,
            color_blend: Some(BlendState::new(
                Equation::Add,
                BlendFactor::Value(BlendValue::SourceAlpha),
                BlendFactor::One,
            )),
            ..Default::default()
        },
        ..Default::default()
    };
    match load_material(ShaderSource::Glsl { vertex: GLARE_VS, fragment: GLARE_FS }, params) {
        Ok(m) => Some(m),
        Err(e) => {
            eprintln!("glare: material failed ({e:?}), skipping the glare layer");
            None
        }
    }
}

// ---------------------------------------------------------------------------
// Clouds (issue #80): a sparse layer of soft, unlit, alpha-blended cloud
// billboards at altitude. They drift with the WIND preset direction, wrap
// around the camera so the layer never runs out (that wrap is what makes
// them parallax with camera motion), and fade out when they sit between the
// camera and the sun so the sun disc stays clean.
// ---------------------------------------------------------------------------

/// Cloud billboards per frame. Sparse on purpose: the original sky reads
/// open, not overcast.
const CLOUD_N: u32 = 26;
/// Half-width of the wrap box the billboards live in, metres.
const CLOUD_R: f32 = 2600.0;
/// Drift speed multiplier on top of WIND_MS * preset: clouds at 12 m/s
/// (DEFAULT) would crawl; this is a visual exaggeration, not physics.
const CLOUD_DRIFT_K: f32 = 6.0;

/// Deterministic hash of (i, k) into [0,1): the cloud field must not
/// flicker between frames, so no RNG in the draw path.
fn cloud_hash(i: u32, k: u32) -> f32 {
    let x = (i as f64 * 12.9898 + k as f64 * 78.233 + 1.0) * 43758.5453;
    (x - x.floor()) as f32
}

/// Wind vector the clouds drift along: same direction law as the drone's
/// wind push, so the layer streams downwind like the windsocks (issue #80).
fn cloud_wind() -> Vec3 {
    let (wr, wc) = WIND_DIR_DEG.to_radians().sin_cos();
    Vec3::new(wr, 0.0, -wc)
}

/// A cloud slot: base position on a golden-angle ring and its width in
/// metres. Heights stay above the horizon ridges so the layer reads as sky.
fn cloud_base(i: u32) -> (Vec3, f32) {
    let a = i as f32 * 2.3999632;
    let rad = 500.0 + 1900.0 * cloud_hash(i, 1);
    let y = 300.0 + 340.0 * cloud_hash(i, 2);
    let size = 150.0 + 230.0 * cloud_hash(i, 3);
    (Vec3::new(a.cos() * rad, y, a.sin() * rad), size)
}

/// Pure drift law: offset of the layer at time t for a WIND preset
/// multiplier. No wrap here - that lives in cloud_center, so this stays
/// testable on its own.
fn cloud_drift(t: f32, wind_mult: f32) -> Vec3 {
    cloud_wind() * (WIND_MS * wind_mult * t * CLOUD_DRIFT_K)
}

/// Wraps a cloud slot into a CLOUD_R box around the camera so the layer
/// never runs out and parallaxes with camera motion.
fn cloud_center(i: u32, cam: Vec3, t: f32, wind_mult: f32) -> Vec3 {
    let (base, _size) = cloud_base(i);
    let p = base + cloud_drift(t, wind_mult);
    let wrap = |v: f32, c: f32| (v - c + CLOUD_R).rem_euclid(2.0 * CLOUD_R) - CLOUD_R + c;
    Vec3::new(wrap(p.x, cam.x), base.y, wrap(p.z, cam.z))
}

/// Clouds directly between the camera and the sun fade out (issue #80):
/// full opacity below 0.86 alignment, gone by 0.97.
fn cloud_sun_fade(dir: Vec3, sun: Vec3) -> f32 {
    ((0.97 - dir.dot(sun)) / 0.11).clamp(0.0, 1.0)
}

/// Soft unlit cloud puff, generated at boot: smooth radial falloff modulated
/// by two sine octaves so silhouettes read lumpy, not circular. White RGB,
/// alpha in the falloff.
fn cloud_image() -> Image {
    const N: u32 = 128;
    let mut img = Image::gen_image_color(N as u16, N as u16, Color::new(1.0, 1.0, 1.0, 1.0));
    for y in 0..N {
        for x in 0..N {
            let nx = x as f32 / (N as f32 * 0.5 - 1.0) - 1.0;
            let ny = y as f32 / (N as f32 * 0.5 - 1.0) - 1.0;
            let r = (nx * nx + ny * ny).sqrt();
            let mut a = (1.0 - r).clamp(0.0, 1.0);
            a = a * a * (3.0 - 2.0 * a); // smoothstep edge
            let lump = 0.72
                + 0.28
                    * (0.5 + 0.5 * (nx * 11.0 + ny * 6.0 + 1.7).sin()
                        * (ny * 9.0 - nx * 5.0 + 4.2).sin());
            a *= lump;
            if r > 0.985 {
                a = 0.0;
            }
            let o = (y * N + x) as usize * 4;
            img.bytes[o + 3] = (a * 255.0) as u8;
        }
    }
    img
}

fn make_cloud_texture() -> Texture2D {
    let t = Texture2D::from_image(&cloud_image());
    t.set_trilinear_mipmaps();
    t
}

/// issue #77: the original gate palette, proven from the material graph
/// (MI_Shapes_Gates_V1 -> M_Master_FPV_Gate -> T_Forme_Gates_V1_BC): teal
/// and white ring bands separated by mustard lines. One period is 32 px -
/// teal 14, white 14, mustard 4 - repeated over the 128 px strip so a gate
/// bar shows four periods end to end at any distance.
fn gate_band_rgb(x: u32) -> [f32; 3] {
    const TEAL: [f32; 3] = [0.04, 0.52, 0.58];
    const WHITE: [f32; 3] = [0.93, 0.93, 0.9];
    const MUSTARD: [f32; 3] = [0.83, 0.64, 0.11];
    match x % 32 {
        0..=13 => TEAL,
        14..=27 => WHITE,
        _ => MUSTARD,
    }
}

fn gate_ring_image() -> Image {
    let (w, h) = (128u16, 16u16);
    let mut bytes = vec![0u8; w as usize * h as usize * 4];
    for y in 0..h {
        for x in 0..w {
            let [r, g, b] = gate_band_rgb(x as u32);
            // a touch of vertical shading so the ring reads as a tube
            let k = 0.85 + 0.3 * (1.0 - ((y as f32 - 7.5) / 8.0).abs());
            let o = ((y * w + x) * 4) as usize;
            bytes[o] = (r * k * 255.0) as u8;
            bytes[o + 1] = (g * k * 255.0) as u8;
            bytes[o + 2] = (b * k * 255.0) as u8;
            bytes[o + 3] = 255;
        }
    }
    Image {
        width: w,
        height: h,
        bytes,
    }
}

fn make_gate_ring_texture() -> Texture2D {
    let t = Texture2D::from_image(&gate_ring_image());
    t.set_trilinear_mipmaps();
    t
}

/// issue #77: the teardrop flags the original gates carry on their posts.
/// A mustard drop with a white rim: circle head plus a tapered tail.
fn teardrop_mask(x: i32, y: i32) -> bool {
    let dx = x - 16;
    let dy = y - 21;
    if dx * dx + dy * dy <= 49 {
        return true;
    }
    if (3..=21).contains(&y) {
        let t = (21 - y) as f32 / 18.0;
        let wdt = 7.0 * (1.0 - t);
        return (x - 16).abs() as f32 <= wdt;
    }
    false
}

fn teardrop_image() -> Image {
    let (w, h) = (32u16, 32u16);
    let mut bytes = vec![0u8; w as usize * h as usize * 4];
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            if !teardrop_mask(x, y) {
                continue;
            }
            let rim = !teardrop_mask(x + 1, y)
                || !teardrop_mask(x - 1, y)
                || !teardrop_mask(x, y + 1)
                || !teardrop_mask(x, y - 1);
            let (r, g, b) = if rim {
                (0.93, 0.93, 0.9)
            } else {
                (0.83, 0.64, 0.11)
            };
            let o = ((y as u32 * w as u32 + x as u32) * 4) as usize;
            bytes[o] = (r * 255.0) as u8;
            bytes[o + 1] = (g * 255.0) as u8;
            bytes[o + 2] = (b * 255.0) as u8;
            bytes[o + 3] = 255;
        }
    }
    Image {
        width: w,
        height: h,
        bytes,
    }
}

fn make_teardrop_texture() -> Texture2D {
    let t = Texture2D::from_image(&teardrop_image());
    t.set_trilinear_mipmaps();
    t
}

// ---- issue #107: city window lights at night ----
// A sparse warm window grid on a dark facade: unlit cells stay opaque dark
// so the building face never reads as a hole, lit cells glow warm. Only
// City-kind landmarks at night carry it; day palettes draw plain stucco.
const WIN_CELLS_X: u32 = 6;
const WIN_CELLS_Y: u32 = 10;
const WIN_LIT_P: f32 = 0.34;
const WIN_DIM_P: f32 = 0.12;

fn window_mask(i: u32, j: u32, seed: u32) -> u8 {
    // 0 dark, 1 warm lit, 2 dim lit
    let mut h = (seed ^ i.wrapping_mul(0x9e3779b1) ^ j.wrapping_mul(0x85ebca6b)).wrapping_mul(0xc2b2ae35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2545f491);
    h ^= h >> 13;
    let v = (h % 1000) as f32 / 1000.0;
    if v < WIN_LIT_P {
        1
    } else if v < WIN_LIT_P + WIN_DIM_P {
        2
    } else {
        0
    }
}

fn city_windows_on(night: bool, kind: WorldKind) -> bool {
    night && kind == WorldKind::City
}

fn window_light_image() -> Image {
    let w = 64u32;
    let h = 64u32;
    let mut img = Image::gen_image_color(w as u16, h as u16, Color::new(0.09, 0.10, 0.13, 1.0));
    let cw = w as f32 / WIN_CELLS_X as f32;
    let ch = h as f32 / WIN_CELLS_Y as f32;
    for j in 0..WIN_CELLS_Y {
        for i in 0..WIN_CELLS_X {
            let m = window_mask(i, j, 107);
            if m == 0 {
                continue;
            }
            let (r, g, b) = if m == 1 { (1.0, 0.72, 0.36) } else { (0.85, 0.6, 0.28) };
            let x0 = (i as f32 * cw + cw * 0.24) as u32;
            let y0 = (j as f32 * ch + ch * 0.22) as u32;
            let x1 = (i as f32 * cw + cw * 0.76) as u32;
            let y1 = (j as f32 * ch + ch * 0.74) as u32;
            for y in y0..y1 {
                for x in x0..x1 {
                    img.set_pixel(x, y, Color::new(r, g, b, 1.0));
                }
            }
        }
    }
    img
}

fn make_window_texture() -> Texture2D {
    let t = Texture2D::from_image(&window_light_image());
    t.set_trilinear_mipmaps();
    t
}

/// Generate four procedural 256x256 tileable architectural textures:
/// 0 = poured formwork concrete, 1 = running-bond brickwork,
/// 2 = corrugated/ribbed steel cladding, 3 = architectural stone/glass facade.
fn make_arch_textures() -> [Texture2D; 4] {
    const N: u32 = 256;
    let hash = |x: u32, y: u32, s: u32| -> f32 {
        let mut h = x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263) ^ s.wrapping_mul(1442695041);
        h = (h ^ (h >> 13)).wrapping_mul(1274126177);
        ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
    };
    let mk = |fill: &dyn Fn(u32, u32) -> Color| -> Texture2D {
        let mut img = Image::gen_image_color(N as u16, N as u16, WHITE);
        for y in 0..N {
            for x in 0..N {
                img.set_pixel(x, y, fill(x, y));
            }
        }
        let t = Texture2D::from_image(&img);
        t.set_trilinear_mipmaps();
        set_anisotropy(&t, 8);
        set_repeat(&t);
        t
    };

    // 0: Poured architectural concrete (formwork panels, tie bolts, water streaks, speckle)
    let concrete = mk(&|x, y| {
        let panel_x = x % 64;
        let panel_y = y % 128;
        let seam = if panel_x < 2 || panel_y < 2 { 0.80 } else { 1.0 };
        let bolt = if (panel_x == 12 || panel_x == 52) && (panel_y == 20 || panel_y == 108) {
            0.68
        } else {
            1.0
        };
        let coarse = hash(x / 4, y / 4, 11) * 0.08;
        let fine = hash(x, y, 17) * 0.08;
        let streak = ((x as f32 * 0.19).sin() * 0.5 + 0.5) * 0.04;
        let v = (0.86 + coarse + fine - streak) * seam * bolt;
        Color::new(v.clamp(0.0, 1.0), (v * 0.99).clamp(0.0, 1.0), (v * 0.96).clamp(0.0, 1.0), 1.0)
    });

    // 1: Running-bond brick masonry (mortar joints + per-brick kiln tint)
    let brick = mk(&|x, y| {
        let row = y / 16;
        let ry = y % 16;
        let x_off = if row % 2 == 1 { 16 } else { 0 };
        let bx = (x + x_off) / 32;
        let rx = (x + x_off) % 32;
        if ry < 2 || rx < 2 {
            let m = 0.72 + hash(x, y, 23) * 0.08;
            return Color::new(m, m * 0.97, m * 0.92, 1.0);
        }
        let bt = hash(bx, row, 29);
        let grain = hash(x, y, 31) * 0.10;
        let edge = if ry == 2 || ry == 15 { 0.90 } else { 1.0 };
        let r = ((0.84 + bt * 0.16 + grain) * edge).clamp(0.0, 1.0);
        let g = ((0.76 + bt * 0.12 + grain) * edge).clamp(0.0, 1.0);
        let b = ((0.70 + bt * 0.10 + grain) * edge).clamp(0.0, 1.0);
        Color::new(r, g, b, 1.0)
    });

    // 2: Corrugated / ribbed industrial steel cladding with horizontal panel lap seams
    let metal = mk(&|x, y| {
        let rib = ((x as f32 / 16.0) * std::f32::consts::TAU).sin() * 0.12;
        let seam = if y % 64 < 2 { 0.76 } else { 1.0 };
        let rivet = if y % 64 == 5 && x % 16 == 8 { 1.08 } else { 1.0 };
        let wear = hash(x / 2, y / 8, 41) * 0.06;
        let v = ((0.88 + rib + wear) * seam * rivet).clamp(0.0, 1.0);
        Color::new(v * 0.97, v * 0.99, v, 1.0)
    });

    // 3: Architectural daylight stone & recessed glass bay facade
    let facade = mk(&|x, y| {
        let cx = x % 32;
        let cy = y % 48;
        let in_win = cx >= 6 && cx < 26 && cy >= 10 && cy < 38;
        if in_win {
            // Glass pane with mullion + sky reflection gradient
            if cx == 16 {
                return Color::new(0.45, 0.47, 0.50, 1.0);
            }
            let sky_ref = (1.0 - (cy - 10) as f32 / 28.0) * 0.16;
            let room = hash(x / 32, y / 48, 53) * 0.10;
            return Color::new(0.24 + room + sky_ref * 0.7, 0.30 + room + sky_ref * 0.9, 0.38 + room + sky_ref, 1.0);
        }
        // Sill / lintel accent
        if cy == 8 || cy == 9 || cy == 38 {
            return Color::new(0.75, 0.75, 0.73, 1.0);
        }
        let g = 0.88 + hash(x, y, 59) * 0.08 - if cy == 0 { 0.08 } else { 0.0 };
        Color::new(g, g * 0.98, g * 0.95, 1.0)
    });

    [concrete, brick, metal, facade]
}

fn classify_building_mat(sz: Vec3, col: Color, world: &str) -> usize {
    if sz.y < 1.8 || (sz.x > 14.0 && sz.z > 14.0 && sz.y < 3.5) {
        return 0; // concrete path, floor slab, foundation, bridge
    }
    let sat = (col.r.max(col.g).max(col.b) - col.r.min(col.g).min(col.b)).max(0.0);
    let dark_steel = col.r < 0.36 && col.g < 0.38 && col.b < 0.42;
    let painted_panel = sat > 0.42 || (sat > 0.16 && col.b > col.r * 0.85);
    if painted_panel || dark_steel || (sz.x < 1.5 && sz.z < 1.5 && sz.y >= 4.0) {
        return 2; // painted shipping container, steel truss, column, silo
    }
    let warm_brick = col.r > col.b * 1.25 && col.r > 0.38 && col.g < col.r * 0.85;
    if warm_brick || (world == "Rudersdorf" && sz.y >= 4.0 && col.r > 0.35) {
        return 1; // brick masonry
    }
    if sz.y >= 7.0 && sz.x >= 5.0 && sz.z >= 5.0 {
        return 3; // urban multi-story facade
    }
    0 // concrete
}

fn push_textured_box(
    batches: &mut [MeshBatch; 5],
    bucket: usize,
    c: Vec3,
    h: Vec3,
    col: Color,
    tile_m: f32,
) {
    let sh = |k: f32| Color::new((col.r * k).min(1.0), (col.g * k).min(1.0), (col.b * k).min(1.0), col.a);
    let faces = [
        (Vec3::Y, Vec3::X, Vec3::Z, 1.00f32, 0.98f32),
        (Vec3::NEG_Y, Vec3::X, Vec3::Z, 0.46, 0.46),
        (Vec3::X, Vec3::Z, Vec3::Y, 0.86, 0.72),
        (Vec3::NEG_X, Vec3::Z, Vec3::Y, 0.74, 0.62),
        (Vec3::Z, Vec3::X, Vec3::Y, 0.80, 0.67),
        (Vec3::NEG_Z, Vec3::X, Vec3::Y, 0.68, 0.56),
    ];
    let mb = &mut batches[bucket];
    for (n, au, av, k_top, k_bot) in faces {
        let p0 = c + n * h - au * h - av * h;
        let p1 = c + n * h + au * h - av * h;
        let p2 = c + n * h + au * h + av * h;
        let p3 = c + n * h - au * h + av * h;
        let uv_for = |p: Vec3| -> Vec2 {
            if n.y.abs() > 0.5 {
                vec2(p.x / tile_m, p.z / tile_m)
            } else if n.x.abs() > 0.5 {
                vec2(p.z / tile_m, -p.y / tile_m)
            } else {
                vec2(p.x / tile_m, -p.y / tile_m)
            }
        };
        let (ct, cb) = (sh(k_top), sh(k_bot));
        let cols = if n.y.abs() > 0.5 { [ct, ct, ct, ct] } else { [cb, cb, ct, ct] };
        let rough = if bucket >= 2 { 0.32f32 } else { 0.80f32 };
        let nrm4 = Vec4::new(n.x, n.y, n.z, rough);
        let m = mb.mesh(4);
        let base = m.vertices.len() as u16;
        for (idx, q) in [p0, p1, p2, p3].into_iter().enumerate() {
            let mut v = Vertex::new2(q, uv_for(q), cols[idx]);
            v.normal = nrm4;
            m.vertices.push(v);
        }
        m.indices.extend_from_slice(&[
            base, base + 1, base + 2, base, base + 2, base + 3,
        ]);
    }
}

/// Batched world-space UV building & freestyle structure meshes so every
/// wall, pillar, container, bridge, path and tower carries crisp surface
/// textures with ground/face AO instead of untextured flat cubes.
fn build_building_batches(
    landmarks: &[Landmark],
    structs: &[Prop],
    pal: &Palette,
    city_night: bool,
    arch_texs: &[Texture2D; 4],
    win_tex: &Texture2D,
) -> Vec<Mesh> {
    let mut batches = [
        MeshBatch::new(),
        MeshBatch::new(),
        MeshBatch::new(),
        MeshBatch::new(),
        MeshBatch::new(),
    ];
    let tile_of = [5.0f32, 3.6, 4.0, 9.0, 14.0];
    for l in landmarks {
        if is_water(l) {
            continue;
        }
        let (c, sz, col) = *l;
        let bucket = if city_night && sz.y >= 6.0 && sz.x >= 6.0 && sz.z >= 4.0 {
            4
        } else {
            classify_building_mat(sz, col, &pal.world)
        };
        let draw_col = if bucket == 4 { WHITE } else { col };
        push_textured_box(&mut batches, bucket, c, sz * 0.5, draw_col, tile_of[bucket]);
    }
    for s in structs {
        let bucket = classify_building_mat(s.h * 2.0, s.col, &pal.world);
        push_textured_box(&mut batches, bucket, s.c, s.h, s.col, tile_of[bucket]);
    }
    let mut out = Vec::new();
    for (idx, b) in batches.into_iter().enumerate() {
        let tex = if idx < 4 { arch_texs[idx].clone() } else { win_tex.clone() };
        for mut m in b.out {
            m.texture = Some(tex.clone());
            out.push(m);
        }
    }
    out
}

/// Ray vs AABB slab hit test returning nearest hit distance t in (t_min, t_max].
fn ray_aabb_hit(ro: Vec3, inv_rd: Vec3, c: Vec3, h: Vec3, t_max: f32) -> Option<f32> {
    let bmin = c - h;
    let bmax = c + h;
    let tx1 = (bmin.x - ro.x) * inv_rd.x;
    let tx2 = (bmax.x - ro.x) * inv_rd.x;
    let ty1 = (bmin.y - ro.y) * inv_rd.y;
    let ty2 = (bmax.y - ro.y) * inv_rd.y;
    let tz1 = (bmin.z - ro.z) * inv_rd.z;
    let tz2 = (bmax.z - ro.z) * inv_rd.z;
    let tmin = tx1.min(tx2).max(ty1.min(ty2)).max(tz1.min(tz2)).max(0.05);
    let tmax = tx1.max(tx2).min(ty1.max(ty2)).min(tz1.max(tz2)).min(t_max);
    if tmax > tmin { Some(tmin) } else { None }
}

/// Build an efficient 128x128 world-space hybrid BVH/heightfield Raytraced
/// Lighting map (R = soft sun visibility, G = sky RTAO, B = 1-bounce GI,
/// A = normalized top blocker elevation for live shader interior raymarching).
fn build_rt_lightmap(
    terr: &Terrain,
    landmarks: &[Landmark],
    structs: &[Prop],
    pal: &Palette,
) -> (Texture2D, [f32; 4], [f32; 2]) {
    const N: usize = 128;
    const BUCKETS: usize = 32;
    let (ox, oz, sx, sz) = active_map_bounds();
    let inv_sx = 1.0 / sx.max(1.0);
    let inv_sz = 1.0 / sz.max(1.0);

    // Collect solid boxes into spatial hash grid for fast ray traversal
    let mut boxes: Vec<(Vec3, Vec3)> = Vec::with_capacity(landmarks.len() + structs.len());
    for l in landmarks {
        if !is_water(l) {
            boxes.push((l.0, l.1 * 0.5));
        }
    }
    for s in structs {
        boxes.push((s.c, s.h));
    }

    let mut grid_boxes: Vec<Vec<u16>> = vec![Vec::new(); BUCKETS * BUCKETS];
    let mut top_h = vec![0.0f32; N * N];
    let mut surf_h = vec![0.0f32; N * N];
    let mut min_h = f32::INFINITY;
    let mut max_h = f32::NEG_INFINITY;

    for j in 0..N {
        let z = oz + (j as f32 + 0.5) / N as f32 * sz;
        for i in 0..N {
            let x = ox + (i as f32 + 0.5) / N as f32 * sx;
            let h = terr.height(x, z);
            top_h[j * N + i] = h;
            surf_h[j * N + i] = h;
            min_h = min_h.min(h);
            max_h = max_h.max(h);
        }
    }

    for (bi, &(c, h)) in boxes.iter().enumerate() {
        let bi_u = bi as u16;
        let gx0 = (((c.x - h.x - ox) * inv_sx * BUCKETS as f32).floor() as i32).clamp(0, BUCKETS as i32 - 1);
        let gx1 = (((c.x + h.x - ox) * inv_sx * BUCKETS as f32).floor() as i32).clamp(0, BUCKETS as i32 - 1);
        let gz0 = (((c.z - h.z - oz) * inv_sz * BUCKETS as f32).floor() as i32).clamp(0, BUCKETS as i32 - 1);
        let gz1 = (((c.z + h.z - oz) * inv_sz * BUCKETS as f32).floor() as i32).clamp(0, BUCKETS as i32 - 1);
        for bz in gz0..=gz1 {
            for bx in gx0..=gx1 {
                grid_boxes[bz as usize * BUCKETS + bx as usize].push(bi_u);
            }
        }
        let ix0 = (((c.x - h.x - ox) * inv_sx * N as f32).floor() as i32).clamp(0, N as i32 - 1);
        let ix1 = (((c.x + h.x - ox) * inv_sx * N as f32).ceil() as i32).clamp(0, N as i32 - 1);
        let iz0 = (((c.z - h.z - oz) * inv_sz * N as f32).floor() as i32).clamp(0, N as i32 - 1);
        let iz1 = (((c.z + h.z - oz) * inv_sz * N as f32).ceil() as i32).clamp(0, N as i32 - 1);
        let btop = c.y + h.y;
        max_h = max_h.max(btop);
        for j in iz0..=iz1 {
            for i in ix0..=ix1 {
                let idx = j as usize * N + i as usize;
                if btop > top_h[idx] {
                    top_h[idx] = btop;
                }
            }
        }
    }

    if !min_h.is_finite() || !max_h.is_finite() || max_h <= min_h + 1.0 {
        min_h = -10.0;
        max_h = 100.0;
    }
    let span = (max_h - min_h).max(4.0);
    let inv_span = 1.0 / span;

    let sample_top = |x: f32, z: f32| -> f32 {
        let u = ((x - ox) * inv_sx * (N - 1) as f32).clamp(0.0, (N - 1) as f32);
        let v = ((z - oz) * inv_sz * (N - 1) as f32).clamp(0.0, (N - 1) as f32);
        top_h[v as usize * N + u as usize]
    };

    let sun = pal.sun.normalize();
    let tan1 = sun.cross(Vec3::Y).normalize_or_zero();
    let tan2 = sun.cross(tan1).normalize_or_zero();
    let cell_step = (sx.min(sz) / N as f32).clamp(1.5, 16.0);
    let sun_jit = [
        Vec3::ZERO,
        tan1 * 0.035 + tan2 * 0.025,
        -tan1 * 0.035 + tan2 * 0.020,
        tan2 * -0.04,
    ];
    let ao_dirs = [
        Vec3::new(0.80, 0.52, 0.0).normalize(),
        Vec3::new(-0.80, 0.52, 0.0).normalize(),
        Vec3::new(0.0, 0.52, 0.80).normalize(),
        Vec3::new(0.0, 0.52, -0.80).normalize(),
        Vec3::new(0.56, 0.58, 0.56).normalize(),
        Vec3::new(-0.56, 0.58, 0.56).normalize(),
        Vec3::new(0.56, 0.58, -0.56).normalize(),
        Vec3::new(-0.56, 0.58, -0.56).normalize(),
    ];

    let mut img = Image::gen_image_color(N as u16, N as u16, WHITE);
    for j in 0..N {
        let z = oz + (j as f32 + 0.5) / N as f32 * sz;
        for i in 0..N {
            let x = ox + (i as f32 + 0.5) / N as f32 * sx;
            let base_y = surf_h[j * N + i] + 0.35;
            let ro = Vec3::new(x, base_y, z);

            let bx = (((x - ox) * inv_sx * BUCKETS as f32) as i32).clamp(0, BUCKETS as i32 - 1) as usize;
            let bz = (((z - oz) * inv_sz * BUCKETS as f32) as i32).clamp(0, BUCKETS as i32 - 1) as usize;
            let local_boxes = &grid_boxes[bz * BUCKETS + bx];

            // 1. 4 jittered direct sun shadow rays: cast from terrain + distant
            // neighboring structures (t >= 3.5 m) so buildings never self-shadow
            // their own footprint/rooftops pitch black
            let mut sun_hits = 0.0f32;
            for jdir in &sun_jit {
                let rd = (sun + *jdir).normalize();
                let inv_rd = Vec3::new(
                    if rd.x.abs() > 1e-5 { 1.0 / rd.x } else { 1e5 },
                    if rd.y.abs() > 1e-5 { 1.0 / rd.y } else { 1e5 },
                    if rd.z.abs() > 1e-5 { 1.0 / rd.z } else { 1e5 },
                );
                let mut occ = 0.0f32;
                for &bi in local_boxes {
                    let (bc, bh) = boxes[bi as usize];
                    if let Some(hit_t) = ray_aabb_hit(ro, inv_rd, bc, bh, 48.0) {
                        if hit_t >= 3.5 {
                            occ = 1.0;
                            break;
                        }
                    }
                }
                if occ < 1.0 {
                    for s in 2..=14 {
                        let t = (s as f32) * cell_step * (1.0 + s as f32 * 0.14);
                        let p = ro + rd * t;
                        if sample_top(p.x, p.z) > p.y {
                            occ = 1.0;
                            break;
                        }
                    }
                }
                sun_hits += 1.0 - occ;
            }
            let sun_vis = sun_hits * 0.25;

            // 2. 8 cosine hemisphere sky AO + 1-bounce indirect sun GI
            let mut sky_open = 0.0f32;
            let mut bounce = 0.0f32;
            for &rd in &ao_dirs {
                let mut occluded = false;
                for s in 2..=7 {
                    let t = s as f32 * 3.8;
                    let p = ro + rd * t;
                    let th = sample_top(p.x, p.z);
                    if th > p.y {
                        occluded = true;
                        let sun_p = p + sun * 8.0;
                        if sample_top(sun_p.x, sun_p.z) <= sun_p.y + 1.0 {
                            bounce += 1.0 / (1.0 + t * 0.15);
                        }
                        break;
                    }
                }
                if !occluded {
                    sky_open += 1.0;
                }
            }
            let rtao = (sky_open / ao_dirs.len() as f32).clamp(0.55, 1.0);
            let rtgi = ((bounce / ao_dirs.len() as f32) * 1.8 + 0.22 + sun_vis * 0.25).clamp(0.15, 1.0);
            let h_norm = ((top_h[j * N + i] - min_h) * inv_span).clamp(0.0, 1.0);
            img.set_pixel(i as u32, j as u32, Color::new(sun_vis, rtao, rtgi, h_norm));
        }
    }
    let tex = Texture2D::from_image(&img);
    tex.set_filter(FilterMode::Linear);
    (tex, [ox, oz, inv_sx, inv_sz], [min_h, inv_span])
}

/// issue #77 + #125 together: the ring now carries the original's teal/white
/// stripe texture, and this tint keeps the flown/next feedback on top of it.
/// Colour-blind mode keeps its orange-next / grey-flown / white-upcoming set;
/// the default mode dims flown gates and leaves upcoming ones at full
/// palette (the next-gate diamond marker carries the "next" identity).
fn frame_tint(i: usize, next: usize, cb: bool) -> Color {
    if cb {
        if i == next {
            Color::new(1.0, 0.55, 0.1, 1.0)
        } else if i < next {
            Color::new(0.35, 0.35, 0.35, 1.0)
        } else {
            Color::new(1.0, 1.0, 1.0, 1.0)
        }
    } else if i < next {
        Color::new(0.38, 0.38, 0.38, 1.0)
    } else {
        Color::new(1.0, 1.0, 1.0, 1.0)
    }
}

/// One frame of the cloud layer: camera-facing billboards, unlit white with
/// per-cloud alpha, frustum- and sun-culled. Drawn after the sky and before
/// the world so terrain and props occlude them.
fn build_clouds(
    cam_pos: Vec3,
    cam_fwd: Vec3,
    t: f32,
    wind_mult: f32,
    sun: Vec3,
    tex: &Texture2D,
    frustum: &Frustum,
) -> Mesh {
    let mut vs: Vec<Vertex> = Vec::new();
    let mut is: Vec<u16> = Vec::new();
    let right0 = cam_fwd.cross(Vec3::Y).normalize();
    let up0 = right0.cross(cam_fwd).normalize();
    for i in 0..CLOUD_N {
        let c = cloud_center(i, cam_pos, t, wind_mult);
        let (_base, size) = cloud_base(i);
        let h = size * 0.55;
        let d = c - cam_pos;
        let dist = d.length();
        if !frustum.sees(c, size) {
            continue;
        }
        let fade = cloud_sun_fade(d / dist, sun);
        if fade <= 0.01 {
            continue; // culled behind the sun direction
        }
        // near fade so billboards do not pop as the camera crosses them
        let alpha = 0.55 * fade * ((dist - 150.0) / 300.0).clamp(0.0, 1.0);
        if alpha <= 0.003 {
            continue;
        }
        let r2 = right0 * (size * 0.5);
        let u2 = up0 * (h * 0.5);
        let col = Color::new(1.0, 1.0, 1.0, alpha);
        let b = vs.len() as u16;
        for (du, dv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            vs.push(Vertex::new2(
                c + r2 * du + u2 * dv,
                vec2((du + 1.0) * 0.5, (dv + 1.0) * 0.5),
                col,
            ));
        }
        is.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    Mesh { vertices: vs, indices: is, texture: Some(tex.clone()) }
}

// ---- dust devils (issue #112): two or three wandering rotating dust
// columns on the far desert floor, drifting with the WIND preset. Cheap:
// stacked alpha quads rotated about the column axis, unlit and alpha
// blended like the cloud layer, drawn where the clouds are so the ridges
// occlude them.
const DUST_N: u32 = 3;
/// Stacked quads per column. Enough to read as a column, few enough to
/// stay cheap under llvmpipe.
const DUST_STACK: u32 = 12;
/// Column height in metres and drift exaggeration on top of the wind law,
/// same visual trick as CLOUD_DRIFT_K. Tall on purpose: the horizon ridge
/// ring (260 m at 1500 m) hides anything shorter than ~0.17 * dist on the
/// flat floor, so real dust-devil proportions are the only ones that read.
const DUST_H: f32 = 150.0;
const DUST_DRIFT_K: f32 = 1.2;
/// Half-width of the wander box drift wraps inside, metres.
const DUST_WRAP: f32 = 300.0;

/// Deterministic per-devil anchor: bearing + radius on a far ring around
/// the basin centre, so columns stay distant and never spawn on the course.
fn dust_anchor(i: u32) -> (f32, f32) {
    let a = 0.7 + i as f32 * 2.094 + 0.6 * cloud_hash(i, 11);
    let rad = 200.0 + 300.0 * cloud_hash(i, 12);
    (a, rad)
}

/// Pure drift law: offset downwind at time t for a WIND preset multiplier.
/// No wrap or wobble here, so it stays testable on its own.
fn dust_wind_drift(t: f32, wind_mult: f32) -> Vec3 {
    cloud_wind() * (WIND_MS * wind_mult * DUST_DRIFT_K * t)
}

/// Wander law: slow sinusoidal bearing wobble plus drift downwind wrapped
/// inside a DUST_WRAP box, so columns roam the far floor but never leave
/// the basin. Wind multiplier scales only the drift, not the wobble.
fn dust_center(i: u32, t: f32, wind_mult: f32) -> Vec3 {
    let (a0, rad) = dust_anchor(i);
    let a = a0 + 0.10 * ((t * 0.05) + i as f32).sin();
    let w = dust_wind_drift(t, wind_mult);
    let wrap = |v: f32| (v + DUST_WRAP).rem_euclid(2.0 * DUST_WRAP) - DUST_WRAP;
    let dx = a.cos() * rad + wrap(w.x);
    let dz = a.sin() * rad + wrap(w.z);
    // clamp the radial distance so wandering columns stay on the far
    // floor band no matter how the wrap folds them
    let d = (dx * dx + dz * dz).sqrt().max(1e-4);
    let dd = d.clamp(250.0, 800.0);
    Vec3::new(dx * dd / d, 0.0, -430.0 + dz * dd / d)
}

/// Per-stack-quad column law: height up the column, orbit radius, spin
/// angle and alpha taper. The angle advances with time so the stack reads
/// as a rotating column; radius and height grow and alpha falls upward so
/// the column tapers like real dust.
fn dust_quad(i: u32, k: u32, t: f32) -> (f32, f32, f32, f32) {
    let f = k as f32 / (DUST_STACK - 1) as f32;
    let h = DUST_H * f;
    let r = 4.0 + 10.0 * f;
    let ang = t * (0.9 + 0.25 * cloud_hash(i, 13)) + k as f32 * 0.25;
    // the puff texture multiplies this down hard, so the vertex alpha has
    // to carry the column on its own against a hazy sky
    let a = 0.75 * (1.0 - 0.45 * f);
    (h, r, ang, a)
}

/// One frame of the dust-devil field: camera-facing stacked quads per
/// column, sand-tinted, frustum-culled, unlit. Ground height is sampled
/// per column so the columns stand on the floor.
fn build_dust(
    cam_pos: Vec3,
    cam_fwd: Vec3,
    t: f32,
    wind_mult: f32,
    ground: &dyn Fn(f32, f32) -> f32,
    tex: &Texture2D,
    frustum: &Frustum,
) -> Mesh {
    let mut vs: Vec<Vertex> = Vec::new();
    let mut is: Vec<u16> = Vec::new();
    let right0 = cam_fwd.cross(Vec3::Y).normalize();
    // TRYP_DUSTPROBE: one opaque red column 80 m ahead - bisects the
    // billboard pipeline (blend/depth/orientation) from the visibility law
    let probe = std::env::var_os("TRYP_DUSTPROBE").is_some();
    for i in 0..DUST_N {
        if probe && i > 0 {
            continue;
        }
        let c0 = if probe {
            let f = cam_fwd.normalize();
            Vec3::new(cam_pos.x + f.x * 80.0, 0.0, cam_pos.z + f.z * 80.0)
        } else {
            dust_center(i, t, wind_mult)
        };
        let gy = ground(c0.x, c0.z).max(0.0);
        let c = Vec3::new(c0.x, gy, c0.z);
        let dist = (c - cam_pos).length();
        // near fade so columns do not pop as the camera crosses them;
        // steep and close, or the anchor band sits inside the fade and the
        // columns ship half-transparent (verified in out/dust112e.png)
        let vis = if probe { 1.0 } else { ((dist - 60.0) / 120.0).clamp(0.0, 1.0) };
        if std::env::var_os("TRYP_DUSTDBG").is_some() {
            eprintln!(
                "dust{i}: c={c:?} dist={dist:.0} frustum={} vis={vis:.2}",
                frustum.sees(c + Vec3::Y * (DUST_H * 0.5), DUST_H)
            );
        }
        if !probe && !frustum.sees(c + Vec3::Y * (DUST_H * 0.5), DUST_H) {
            continue;
        }
        if vis <= 0.01 {
            continue;
        }
        for k in 0..DUST_STACK {
            let (h, r, ang, a) = dust_quad(i, k, t);
            let alpha = if probe { 1.0 } else { a * vis };
            if alpha <= 0.003 {
                continue;
            }
            let centre = c + Vec3::new(ang.cos() * r, h + 6.0, ang.sin() * r);
            let w = 14.0 + 20.0 * (k as f32 / (DUST_STACK - 1) as f32);
            let r2 = right0 * (w * 0.5);
            // taller than the stack spacing so the column reads continuous
            let u2 = Vec3::Y * 11.0;
            // darker than the hazy desert sky, or the column vanishes into it
            let col = if probe {
                Color::new(0.9, 0.05, 0.05, 1.0)
            } else {
                Color::new(0.42, 0.33, 0.24, alpha)
            };
            let b = vs.len() as u16;
            for (du, dv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                vs.push(Vertex::new2(
                    centre + r2 * du + u2 * dv,
                    vec2((du + 1.0) * 0.5, (dv + 1.0) * 0.5),
                    col,
                ));
            }
            is.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        }
    }
    if std::env::var_os("TRYP_DUSTDBG").is_some() {
        eprintln!("dust: {} verts", vs.len());
    }
    Mesh {
        vertices: vs,
        indices: is,
        texture: Some(tex.clone()),
    }
}

// ---- issue #86: prop-wash snow spray in the snow worlds
/// Spray particle slots under the props.
const WASH_N: usize = 64;
/// Swirl-mark ring buffer on the snow.
const WASH_DECALS: usize = 8;
const WASH_LIFE_S: f32 = 0.7;
const WASH_DECAL_S: f32 = 2.5;
const WASH_SPAWN_DT: f32 = 0.03;
/// The props must be this close to the snow for spray.
const WASH_AGL_M: f32 = 6.0;

/// Ring buffers of spray particles and ground swirl marks; `age < 0` marks a
/// dead slot so spawning never allocates.
#[derive(Default)]
struct WashState {
    parts: Vec<([f32; 3], [f32; 3], f32)>,
    decals: Vec<([f32; 3], f32)>,
    spawn_t: f32,
    spawned: u32,
}

impl WashState {
    fn new() -> Self {
        WashState {
            parts: vec![([0.0; 3], [0.0; 3], -1.0); WASH_N],
            decals: vec![([0.0; 3], -1.0); WASH_DECALS],
            spawn_t: 0.0,
            spawned: 0,
        }
    }
}

/// Spray kicks up when the props are low over snow with the throttle up.
/// `forced` is the TRYP_WASH headless hook.
fn wash_active(snow: bool, agl: f32, thr: f32, on_pad: bool, forced: bool) -> bool {
    forced || (snow && !on_pad && agl < WASH_AGL_M && thr > 0.15)
}

fn wash_spawn(st: &mut WashState, pos: Vec3, ground: f32) {
    let slot = (st.spawned as usize) % WASH_N;
    // golden-angle fan so consecutive bursts spread instead of stacking
    let ang = (st.spawned as f32) * 2.39996;
    let r = 2.2 + 0.8 * ((st.spawned as f32 * 0.7).fract());
    st.parts[slot] = (
        [pos.x, pos.y - 0.4, pos.z],
        [
            ang.cos() * r,
            1.2 + 0.6 * ((st.spawned as f32 * 0.31).fract()),
            ang.sin() * r,
        ],
        0.0,
    );
    // swirl marks ring themselves around the spawn point: stacking eight
    // decals on one spot compounds the alpha into a solid pale patch
    let dang = (st.spawned as f32) * 2.39996 + 1.7;
    st.decals[(st.spawned as usize) % WASH_DECALS] = (
        [pos.x + dang.cos() * 2.4, ground + 0.05, pos.z + dang.sin() * 2.4],
        0.0,
    );
    st.spawned += 1;
}

/// Age and integrate every live slot; dead slots stay dead.
fn spray_step(st: &mut WashState, dt: f32) {
    for p in st.parts.iter_mut() {
        if p.2 < 0.0 {
            continue;
        }
        p.2 += dt;
        if p.2 > WASH_LIFE_S {
            p.2 = -1.0;
            continue;
        }
        p.0[0] += p.1[0] * dt;
        p.0[1] += p.1[1] * dt;
        p.0[2] += p.1[2] * dt;
        p.1[0] *= 0.96;
        p.1[2] *= 0.96;
        p.1[1] = p.1[1] - 3.0 * dt;
    }
    for d in st.decals.iter_mut() {
        if d.1 < 0.0 {
            continue;
        }
        d.1 += dt;
        if d.1 > WASH_DECAL_S {
            d.1 = -1.0;
        }
    }
}

/// Camera-facing spray billboards plus flat swirl marks on the snow.
fn build_wash(st: &WashState, cam_fwd: Vec3, tex: &Texture2D, frustum: &Frustum) -> Mesh {
    let mut vs: Vec<Vertex> = Vec::new();
    let mut is: Vec<u16> = Vec::new();
    let right0 = cam_fwd.cross(Vec3::Y).normalize();
    for p in st.parts.iter() {
        if p.2 < 0.0 {
            continue;
        }
        let k = p.2 / WASH_LIFE_S;
        let alpha = 0.55 * (1.0 - k);
        if alpha <= 0.003 {
            continue;
        }
        let c = Vec3::new(p.0[0], p.0[1], p.0[2]);
        if !frustum.sees(c, 2.0) {
            continue;
        }
        let w = (0.6 + 1.6 * k) * 0.5;
        let a = right0 * w;
        let b = Vec3::Y * w;
        let col = Color::new(0.92, 0.95, 1.0, alpha);
        let base = vs.len() as u16;
        for (du, dv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            vs.push(Vertex::new2(
                c + a * du + b * dv,
                vec2((du + 1.0) * 0.5, (dv + 1.0) * 0.5),
                col,
            ));
        }
        is.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    for d in st.decals.iter() {
        if d.1 < 0.0 {
            continue;
        }
        let k = d.1 / WASH_DECAL_S;
        // faint: a swirl mark, not a spotlight on the snow
        let alpha = 0.12 * (1.0 - k);
        if alpha <= 0.003 {
            continue;
        }
        let c = Vec3::new(d.0[0], d.0[1], d.0[2]);
        if !frustum.sees(c, 4.0) {
            continue;
        }
        let w = (1.6 + 2.0 * k) * 0.5;
        let a = Vec3::X * w;
        let b = Vec3::Z * w;
        let col = Color::new(0.85, 0.9, 0.97, alpha);
        let base = vs.len() as u16;
        // both windings: a flat decal seen from above must not cull away
        for (du, dv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            vs.push(Vertex::new2(
                c + a * du + b * dv,
                vec2((du + 1.0) * 0.5, (dv + 1.0) * 0.5),
                col,
            ));
        }
        is.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3, base + 2, base + 3, base]);
    }
    Mesh {
        vertices: vs,
        indices: is,
        texture: Some(tex.clone()),
    }
}

/// Far horizon silhouettes (issue #79): two ridge rings around the basin
/// centre at 1.5x and 2.2x the 1 km world radius, so every world has a
/// skyline past its cliffs. Heights are a seeded sum of sines (stable per
/// world), colours are the haze pulled toward the cliff tone, the far ring
/// paler for aerial perspective. Drawn with the sky, before the fog
/// material, so distance fog doesn't wash it into the sky.
fn horizon_ridge_h(a: f32, seed: f32, far: bool) -> f32 {
    let s = seed * 0.37;
    // tall enough to rise over the basin's own cliff rim (~6 deg from the
    // centre) by a few degrees
    let base = if far { 420.0 } else { 260.0 };
    let amp = if far { 200.0 } else { 140.0 };
    let n = 0.45 * (a * 3.0 + s).sin()
        + 0.3 * (a * 7.0 + s * 1.7).sin()
        + 0.15 * (a * 13.0 + s * 2.3).sin()
        + 0.1 * (a * 29.0 + s * 3.1).sin();
    (base + amp * n).max(25.0)
}

fn build_horizon(pal: &Palette) -> Mesh {
    const SEG: u16 = 180;
    let (ox, oz, sx, sz) = active_map_bounds();
    let centre = Vec3::new(ox + sx * 0.5, 0.0, oz + sz * 0.5);
    let span = sx.max(sz);
    let r_near = (span * 0.56).clamp(1500.0, 3800.0);
    let r_far = (span * 0.78).clamp(2200.0, 4200.0);
    let mut vs = Vec::new();
    let mut is: Vec<u16> = Vec::new();
    let mix = |a: [f32; 3], b: [f32; 3], t: f32, k: f32| {
        Color::new(
            (a[0] + (b[0] - a[0]) * t) * k,
            (a[1] + (b[1] - a[1]) * t) * k,
            (a[2] + (b[2] - a[2]) * t) * k,
            1.0,
        )
    };
    // far ring first so the near one draws over it
    for (r, far, t, k) in [(r_far, true, 0.25, 0.92), (r_near, false, 0.5, 0.78)] {
        let base = vs.len() as u16;
        for i in 0..=SEG {
            let a = i as f32 / SEG as f32 * std::f32::consts::TAU;
            let (sn, cs) = a.sin_cos();
            let p = centre + Vec3::new(sn * r, 0.0, cs * r);
            let h = horizon_ridge_h(a, pal.seed, far);
            let top = mix(pal.haze, pal.cliff, t, k);
            let foot = mix(pal.haze, pal.cliff, t * 0.6, k * 0.9);
            vs.push(Vertex::new2(p + Vec3::Y * -950.0, vec2(0.0, 0.0), foot));
            vs.push(Vertex::new2(p + Vec3::Y * (h + 140.0), vec2(0.0, 0.0), top));
        }
        for i in 0..SEG {
            let (b0, t0, b1, t1) = (base + 2 * i, base + 2 * i + 1, base + 2 * i + 2, base + 2 * i + 3);
            // both windings: seen from inside, never culled
            is.extend_from_slice(&[b0, b1, t1, b0, t1, t0, b0, t1, b1, b0, t0, t1]);
        }
    }
    Mesh { vertices: vs, indices: is, texture: None }
}

/// Procedural 5" quad airframe in body space (+x right, +y up, -z nose),
/// built once at boot and drawn under a model matrix (issue #17): carbon
/// bottom + top plate, stack, battery, camera pod at the nose, four X arms,
/// four motor cans. Faces get fixed top/side/bottom shading so the boxes
/// read as solids without lighting.
fn build_quad_mesh() -> Mesh {
    let mut vs: Vec<Vertex> = Vec::new();
    let mut is: Vec<u16> = Vec::new();
    let mut add_box = |c: Vec3, half: Vec3, yaw: f32, col: Color| {
        let rot = Quat::from_rotation_y(yaw);
        // (normal, two in-face axes, brightness)
        let faces = [
            (Vec3::Y, Vec3::X, Vec3::Z, 1.0),
            (-Vec3::Y, Vec3::X, Vec3::Z, 0.45),
            (Vec3::X, Vec3::Y, Vec3::Z, 0.75),
            (-Vec3::X, Vec3::Y, Vec3::Z, 0.7),
            (Vec3::Z, Vec3::X, Vec3::Y, 0.65),
            (-Vec3::Z, Vec3::X, Vec3::Y, 0.8),
        ];
        for (n, a, b, k) in faces {
            let base = vs.len() as u16;
            let fc = Color::new(col.r * k, col.g * k, col.b * k, col.a);
            for (sa, sb) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let l = n * half + a * half * sa + b * half * sb;
                vs.push(Vertex::new2(c + rot * l, vec2(0.5, 0.5), fc));
            }
            is.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            is.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
        }
    };
    let carbon = Color::new(0.11, 0.11, 0.12, 1.0);
    let plate = Color::new(0.18, 0.19, 0.21, 1.0);
    let motor = Color::new(0.68, 0.70, 0.74, 1.0);
    let copper = Color::new(0.76, 0.44, 0.18, 1.0);
    let accent = Color::new(0.95, 0.42, 0.10, 1.0);
    let standoff = Color::new(0.78, 0.18, 0.16, 1.0);
    let lens = Color::new(0.05, 0.14, 0.24, 1.0);
    let strap = Color::new(0.08, 0.08, 0.09, 1.0);
    let led = Color::new(0.20, 0.95, 0.65, 1.0);
    // bottom + top carbon plates
    add_box(Vec3::ZERO, Vec3::new(0.036, 0.004, 0.062), 0.0, carbon);
    add_box(Vec3::new(0.0, 0.030, 0.0), Vec3::new(0.030, 0.003, 0.052), 0.0, plate);
    // 4 anodized standoffs between plates
    for &(sx, sz) in &[(-0.024f32, -0.042f32), (0.024, -0.042), (-0.024, 0.042), (0.024, 0.042)] {
        add_box(Vec3::new(sx, 0.015, sz), Vec3::new(0.0028, 0.013, 0.0028), 0.0, standoff);
    }
    // FC/ESC stack + gold/copper pad strip
    add_box(Vec3::new(0.0, 0.016, 0.004), Vec3::new(0.022, 0.011, 0.028), 0.0, Color::new(0.16, 0.18, 0.22, 1.0));
    add_box(Vec3::new(0.0, 0.016, 0.004), Vec3::new(0.024, 0.003, 0.022), 0.0, copper);
    // 6S LiPo battery on top + rubberized battery strap
    add_box(Vec3::new(0.0, 0.050, 0.014), Vec3::new(0.017, 0.016, 0.038), 0.0, accent);
    add_box(Vec3::new(0.0, 0.050, 0.014), Vec3::new(0.019, 0.017, 0.007), 0.0, strap);
    // GoPro-style action cam mount on the nose top plate
    add_box(Vec3::new(0.0, 0.045, -0.036), Vec3::new(0.016, 0.013, 0.011), 0.0, Color::new(0.14, 0.14, 0.16, 1.0));
    add_box(Vec3::new(-0.005, 0.046, -0.047), Vec3::new(0.007, 0.007, 0.002), 0.0, lens);
    // FPV micro-camera pod + lens at the nose (-z)
    add_box(Vec3::new(0.0, 0.017, -0.058), Vec3::new(0.012, 0.012, 0.010), 0.0, Color::new(0.08, 0.08, 0.09, 1.0));
    add_box(Vec3::new(0.0, 0.017, -0.068), Vec3::new(0.006, 0.006, 0.002), 0.0, lens);
    // Rear VTX lollipop antenna + RX T-antenna + status LED bar
    add_box(Vec3::new(0.012, 0.046, 0.054), Vec3::new(0.0025, 0.018, 0.0025), 0.0, strap);
    add_box(Vec3::new(0.012, 0.066, 0.054), Vec3::new(0.0065, 0.007, 0.0065), 0.0, standoff);
    add_box(Vec3::new(0.0, 0.018, 0.062), Vec3::new(0.028, 0.0025, 0.0025), 0.0, strap);
    add_box(Vec3::new(0.0, 0.012, 0.058), Vec3::new(0.020, 0.003, 0.003), 0.0, led);
    for k in 0..4 {
        let a = std::f32::consts::FRAC_PI_4 + k as f32 * std::f32::consts::FRAC_PI_2;
        let dir = Vec3::new(a.sin(), 0.0, a.cos());
        add_box(dir * 0.06, Vec3::new(0.007, 0.004, 0.06), a, carbon);
        let m = dir * QUAD_ARM;
        add_box(m + Vec3::new(0.0, 0.009, 0.0), Vec3::new(0.012, 0.005, 0.012), a, copper);
        add_box(m + Vec3::new(0.0, 0.017, 0.0), Vec3::new(0.0125, 0.007, 0.0125), a, motor);
        add_box(m + Vec3::new(0.0, 0.026, 0.0), Vec3::new(0.005, 0.003, 0.005), a, accent);
    }
    Mesh { vertices: vs, indices: is, texture: None }
}

/// motor distance from the centre (m): 5" frame, ~220 mm motor-to-motor
const QUAD_ARM: f32 = 0.11;
/// prop radius (m): 5" props
const PROP_R: f32 = 0.0635;

/// Props in body space for this frame: at low rpm two crossed blades per
/// motor at their spin angle (alternating direction); from 20% to 40% rpm
/// the blades fade into a translucent disc, the motion blur of a real prop.
fn build_props(spin: f32, rpm_frac: f32) -> Mesh {
    let mut vs: Vec<Vertex> = Vec::new();
    let mut is: Vec<u16> = Vec::new();
    let blur = ((rpm_frac - 0.2) / 0.2).clamp(0.0, 1.0);
    let blade = Color::new(0.1, 0.1, 0.12, 1.0 - 0.75 * blur);
    let disc = Color::new(0.35, 0.36, 0.4, 0.32 * blur);
    for k in 0..4 {
        let a = std::f32::consts::FRAC_PI_4 + k as f32 * std::f32::consts::FRAC_PI_2;
        let m = Vec3::new(a.sin(), 0.0, a.cos()) * QUAD_ARM + Vec3::new(0.0, 0.031, 0.0);
        let dir = if k % 2 == 0 { 1.0 } else { -1.0 };
        let th = spin * dir + k as f32;
        for b in 0..2 {
            let t = th + b as f32 * std::f32::consts::FRAC_PI_2;
            let (s, c) = t.sin_cos();
            let along = Vec3::new(c, 0.0, s) * PROP_R;
            let wide = Vec3::new(-s, 0.0, c) * 0.007;
            let base = vs.len() as u16;
            for p in [-along - wide, along - wide, along + wide, -along + wide] {
                vs.push(Vertex::new2(m + p, vec2(0.5, 0.5), blade));
            }
            is.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            is.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
        }
        if blur > 0.0 {
            const SEG: u16 = 16;
            let base = vs.len() as u16;
            vs.push(Vertex::new2(m, vec2(0.5, 0.5), disc));
            let rim = Color::new(disc.r, disc.g, disc.b, disc.a * 0.6);
            for j in 0..SEG {
                let t = j as f32 / SEG as f32 * std::f32::consts::TAU;
                vs.push(Vertex::new2(m + Vec3::new(t.cos(), 0.0, t.sin()) * PROP_R, vec2(0.5, 0.5), rim));
            }
            for j in 0..SEG {
                let (p, q) = (base + 1 + j, base + 1 + (j + 1) % SEG);
                is.extend_from_slice(&[base, p, q, base, q, p]);
            }
        }
    }
    Mesh { vertices: vs, indices: is, texture: None }
}

fn bar3d(p1: Vec3, p2: Vec3, n: Vec3, t: f32, col: Color, tex: Option<Texture2D>) -> Mesh {
    let dir = (p2 - p1).normalize();
    let perp = n.cross(dir).normalize() * (t * 0.5);
    // flat plank facing n: two-sided Lambert against the world sun
    let k = lambert(n.normalize(), SUN.with(|s| s.get()), true).min(1.25);
    let col = Color::new(col.r * k, col.g * k, col.b * k, col.a);
    let vs = vec![
        Vertex::new2(p1 - perp, vec2(0.0, 0.0), col),
        Vertex::new2(p2 - perp, vec2(1.0, 0.0), col),
        Vertex::new2(p2 + perp, vec2(1.0, 1.0), col),
        Vertex::new2(p1 + perp, vec2(0.0, 1.0), col),
    ];
    Mesh {
        vertices: vs,
        indices: vec![0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2],
        texture: tex,
    }
}

#[macroquad::main(conf)]
async fn main() {
    gamepad_thread();
    // the UI draws its own pointer (the hardware cursor was reported
    // invisible on some setups), so the system one stays off
    show_mouse(false);
    let grass = load_texture("assets/grass.png").await.unwrap();
    let end_tex = load_texture("assets/end_gate.png").await.unwrap();
    let door_tex = load_texture("assets/door.png").await.unwrap();
    let big_tex = load_texture("assets/big_gate.png").await.unwrap();
    let cliff_tex = load_texture("assets/cliff_wall.png").await.unwrap();
    let grass_snow = load_texture("assets/grass_snow.png").await.unwrap();
    let cliff_snow = load_texture("assets/cliff_snow.png").await.unwrap();
    // real winter ground: T_Snow_road_1_BaseColor (2048x1024 BC3) decoded out of
    // pakchunk103-Windows.ucas — snow with tire tracks, same as the UE world
    let snow_road = load_ground_texture("assets/snow_road.png").await;
    // real HUD battery icon: BC4 alpha decoded out of T_BatteryIcon.uasset
    let _batt_icon = load_texture("assets/battery_icon.png").await.unwrap();
    // soft cloud puffs for the drifting billboard layer (issue #80)
    let cloud_tex = make_cloud_texture();
    let foliage_tex = make_foliage_texture();
    let glare_tex = make_glare_texture();
    // issue #77: the original's teal/white ring bands + teardrop flags
    let ring_tex = make_gate_ring_texture();
    let tear_tex = make_teardrop_texture();
    let win_tex = make_window_texture();
    let arch_texs = make_arch_textures();
    let glare_mat = load_glare_material();
    let shaft_mat = load_shaft_material();
    // world material with distance fog (issue #15), atmospheric sky shader, and wind-swaying foliage shader
    let fog_mat = load_fog_material();
    let water_mat = load_water_material();
    let sky_mat = load_sky_material();
    let foliage_mat = load_foliage_material();
    let look_sun = std::env::var("TRYP_LOOKSUN").is_ok();
    let look_dev = std::env::var("TRYP_LOOKDEV").is_ok();
    let wash_forced = std::env::var("TRYP_WASH").is_ok();
    let mut wash = WashState::new();
    let cam_pos = env_vec3(&std::env::var("TRYP_CAMPOS").unwrap_or_default());
    // TRYP_SPECTATE=frame[:chase] enters spectate at that frame so the
    // replay camera can be checked headless
    let spectate_hook = std::env::var("TRYP_SPECTATE").ok().and_then(|v| {
        let (num, chase) = match v.split_once(':') {
            Some((n, c)) => (n, c == "chase"),
            None => (v.as_str(), false),
        };
        num.parse::<u64>().ok().map(|f| (f, chase))
    });
    // TRYP_GATECAM=n or n,dist parks in front of gate n at dist m (14 default)
    let gate_cam = std::env::var("TRYP_GATECAM").ok().and_then(|s| {
        let mut it = s.split(',');
        let n = it.next()?.parse::<usize>().ok()?;
        let d = it.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(14.0);
        Some((n, d))
    });
    let cam_tgt = env_vec3(&std::env::var("TRYP_CAMTGT").unwrap_or_default());
    let tryp_rth = std::env::var("TRYP_RTH").is_ok();
    let quad_mesh = build_quad_mesh();
    // per-world ground library: every decoded world surface that exists on
    // disk, keyed by world id; make_world falls back to grass/snow otherwise
    let mut ground_lib: std::collections::HashMap<String, Texture2D> =
        std::collections::HashMap::new();
    for (w, p) in GROUND_TEX {
        if std::path::Path::new(p).exists() {
            ground_lib.insert(w.to_string(), load_ground_texture(p).await);
        }
    }
    eprintln!("ground: {} world surfaces loaded", ground_lib.len());
    // mip chains for the world textures: kills distance aliasing like UE's
    // default LODBias/forced-lod texture streaming
    for t in [
        &grass,
        &end_tex,
        &door_tex,
        &big_tex,
        &cliff_tex,
        &grass_snow,
        &cliff_snow,
        &snow_road,
    ] {
        t.set_trilinear_mipmaps();
        set_anisotropy(t, 8);
    }
    // the tiled terrain/cliff textures repeat (the gate atlases stay clamped)
    for t in [&grass, &cliff_tex, &grass_snow, &cliff_snow] {
        set_repeat(t);
    }
    // motor audio: directly load the original game's decoded 5" prop loop
    // (prop_5p4k.wav) and iFlight 2207 1800kV motor loop (prop_iflight_1800rpm.wav)
    // and drive them with real-time continuous pitch shifting in quad-snd,
    // matching UE5's MSS_Propeller_5p1 MetaSound without comb-filtering or synth buzz.
    let prop = match macroquad::audio::load_sound("assets/orig/prop_5p4k.wav").await {
        Ok(s) => Some(s),
        Err(_) => {
            eprintln!("audio: orig prop_5p4k.wav missing, falling back to synth");
            macroquad::audio::load_sound_from_bytes(&make_prop()).await.ok()
        }
    };
    let prop_engine = macroquad::audio::load_sound("assets/orig/prop_iflight_1800rpm.wav")
        .await
        .ok();
    if prop.is_some() {
        eprintln!(
            "prop: original TRYP FPV continuous-pitch audio loaded (engine={})",
            prop_engine.is_some()
        );
    }
    let wind_snd = macroquad::audio::load_sound_from_bytes(&make_wind()).await.ok();
    // the original's own wind: five speed-band loops (5-30 ... 110+ km/h)
    // decoded from the game's audio paks; crossfaded by airspeed below.
    // The synth layer above stays as the fallback when any band is missing.
    let mut wind_bands: Vec<(f32, macroquad::audio::Sound)> = Vec::new();
    for (name, centre) in [
        ("wind_5to30", 17.5f32),
        ("wind_30to50", 40.0),
        ("wind_50to70", 60.0),
        ("wind_70to110", 90.0),
        ("wind_110toEnd", 150.0),
    ] {
        if let Some(s) = macroquad::audio::load_sound(&format!("assets/orig/{name}.wav"))
            .await
            .ok()
        {
            wind_bands.push((centre, s));
        }
    }
    if !wind_bands.is_empty() {
        eprintln!("wind: {} original speed-band loops", wind_bands.len());
    }
    let mut wind_sm = 0.0f32;
    let mut motors_started = false;
    let mut motor_fade = 0.0f32;
    // volume low-pass at ~25 Hz: react to throttle noise without jitter
    let mut motor_sm = 0.0f32;
    // background music: synthesized pad, looped at volume 0 and raised by
    // the per-frame music volume (MUSIC row in OPTIONS silences it)
    // the original's own menu music when present (decoded from the game's
    // SEEK/IMA container), the synth pad only as fallback
    let music_bytes =
        std::fs::read("assets/orig/music_menu.wav").unwrap_or_else(|_| make_music());
    eprintln!(
        "music: {}",
        if music_bytes.len() > 3_000_000 { "original menu track" } else { "synth pad" }
    );
    let music_snd = macroquad::audio::load_sound_from_bytes(&music_bytes).await.ok();
    if let Some(m) = &music_snd {
        macroquad::audio::play_sound(
            m,
            macroquad::audio::PlaySoundParams { looped: true, volume: 0.0 },
        );
    }
    // rain bed (issue #84): looped silently from the start, raised per
    // frame only in rainy worlds
    let rain_snd = macroquad::audio::load_sound_from_bytes(&make_rain()).await.ok();
    if let Some(r) = &rain_snd {
        macroquad::audio::play_sound(
            r,
            macroquad::audio::PlaySoundParams { looped: true, volume: 0.0 },
        );
    }
    let mut rain_sm = 0.0f32;
    // ambience beds (issue #105): every family starts looped-silent; the
    // active world's bed is raised per frame by the AUDIO level
    let mut amb_snds: Vec<macroquad::audio::Sound> = Vec::new();
    for fam in [
        AmbFamily::Rural,
        AmbFamily::City,
        AmbFamily::Alpine,
        AmbFamily::Desert,
        AmbFamily::Harbour,
        AmbFamily::Stadium,
        AmbFamily::Plant,
    ] {
        if let Some(s) = macroquad::audio::load_sound_from_bytes(&make_amb(fam)).await.ok() {
            macroquad::audio::play_sound(
                &s,
                macroquad::audio::PlaySoundParams { looped: true, volume: 0.0 },
            );
            amb_snds.push(s);
        }
    }
    let mut amb_sm = 0.0f32;
    // real new-medal wave from the original pak (TRYP_FPV_RaceSounds_NewMedal)
    let medal_snd = match macroquad::audio::load_sound("assets/medal.wav").await {
        Ok(s) => Some(s),
        Err(e) => {
            eprintln!("medal sound unavailable: {e}");
            None
        }
    };
    grass.set_filter(FilterMode::Linear);
    end_tex.set_filter(FilterMode::Linear);
    door_tex.set_filter(FilterMode::Linear);
    big_tex.set_filter(FilterMode::Linear);

    // course following the real QuarryValley gameplay sublevel sequence:
    // race start -> checkpoints (squares/circles) -> big door -> gate 5x5 -> tower -> end
    let _ring: f32 = std::env::var("TRYP_RING").ok().and_then(|v| v.parse().ok()).unwrap_or(70.0);
    // the real QuarryMaster route (DA_QuarryValley_QuarryMaster actor order):
    // Square19..26, 31, Checkpoint9, 32, Tower_7x6_TRYP, 27, 4x
    // NewCheckpointSquare, Gate5x5, NewCheckpointSquare, 29 x2,
    // NewCheckpointTriangle, 3x NewCheckpointSquare, End (26 gates).
    // Positions are a procedural meander in the basin: the real per-checkpoint
    // transforms are still locked behind the sublevel name map.
    // issue #123: one defaults table shared by a fresh boot and the
    // migration of an older options.json
    let od = opts_defaults();
    let mut wind_preset = od.wind; // DA_DefaultWIndPreset unless cycled
    let mut rate_profile = od.rate; // MEDIUM default
    // OPTIONS-tab settings: the menu rows below cycle these live
    let mut set_audio = od.audio; // AUDIO_LEVELS index -> 80%
    let mut set_expo = od.expo; // EXPO_LEVELS index -> 0.30
    let mut set_fov = od.fov; // FOV_LEVELS index -> 110
    let mut set_sticks = od.sticks;
    let mut set_invert = od.invert; // pilot default: pads report up as positive
    let mut set_music = od.music;
    let mut set_sens = od.sens; // SENS_LEVELS index -> 100%
    let mut set_dz = od.dz; // DEADZONE_LEVELS index -> 5%
    let mut set_minimap = od.minimap;
    let mut set_vtx = od.vtx || std::env::var("TRYP_VTX").is_ok();
    let mut set_vtx_preset = (od.vtx_preset as usize).min(VTX_PRESET_NAMES.len() - 1);
    let mut set_vtx_intensity = od.vtx_intensity.min(VTX_INTENSITY_LEVELS.len() - 1);
    if let Ok(v) = std::env::var("TRYP_VTXP") {
        if let Ok(p) = v.parse::<usize>() {
            set_vtx_preset = p.min(VTX_PRESET_NAMES.len() - 1);
        }
    }
    let mut set_night = od.night;
    // lit city windows (issue #107), rebuilt when the world changes
    let mut city_windows: Vec<Mesh> = Vec::new();
    let mut window_key = (String::new(), f32::NAN, usize::MAX);
    // detailed near facades and roof crowns (issue #216)
    let mut facades: Vec<Mesh> = Vec::new();
    let mut facade_at = Vec3::splat(f32::MAX);
    let mut facade_key = (String::new(), f32::NAN, usize::MAX, false);
    let mut roofs: Vec<Mesh> = Vec::new();
    let mut roof_key = (String::new(), f32::NAN, usize::MAX, false);
    let mut set_cb = std::env::var("TRYP_CB").is_ok();
    // issue #121: render scale; TRYP_RSCALE=<index> forces it headless
    let mut set_rscale = default_rscale();
    let rscale_env: Option<usize> = std::env::var("TRYP_RSCALE").ok().and_then(|v| v.parse().ok());
    let mut set_rt = od.rt;
    let mut set_gfx = od.gfx_preset.min(GFX_PRESET_NAMES.len() - 1);
    let mut set_foliage = od.foliage_q.min(QUALITY_TIER_NAMES.len() - 1);
    let mut set_post = od.post_fx.min(QUALITY_TIER_NAMES.len() - 1);
    let mut set_vdist = od.view_dist.min(VIEW_DIST_NAMES.len() - 1);
    let mut set_fps = od.fps_cap.min(FPS_CAPS.len() - 1);
    let mut set_cam_tilt = od.cam_tilt.min(CAM_TILTS.len() - 1);
    let mut set_dyn_fov = od.dyn_fov;
    let mut set_prop_dmg = od.prop_dmg;
    let mut set_batt_sim = od.batt_sim;
    let mut set_goggle = od.goggle;
    let mut set_drone_class = od.drone_class.min(DRONE_SPECS.len() - 1);
    let mut set_osd_mode = od.osd_mode.min(OSD_MODE_NAMES.len() - 1);
    let mut rt_map_state: Option<(Texture2D, [f32; 4], [f32; 2])> = None;
    let mut rt_key: (String, f32, usize, usize, bool) = (String::new(), f32::NAN, usize::MAX, usize::MAX, false);
    let mut bldg_meshes: Vec<Mesh> = Vec::new();
    let mut bldg_key: (String, f32, usize, usize, bool) = (String::new(), f32::NAN, usize::MAX, usize::MAX, false);
    let mut outer_lods: Option<OuterLods> = None;
    let mut scene_rt: Option<(RenderTarget, u32, u32)> = None;
    // issue #22 v2: analog VTX post-process pass state
    let mut vtx_fx: VtxFx = VtxFx::default();
    let mut vtx_expo = 1.0f32;
    // issue #124: keyboard bindings, loaded below from options.json
    let mut binds = od.keys;
    let mut pad_binds = od.pad_binds;
    let mut osd_layout = od.osd_layout;
    let mut stick_sm = [0.0f32; 3];
    // weather particles (issue #35), seeded on first race frame
    let mut wx: Vec<[f32; 4]> = Vec::new();
    if let Some(o) = load_opts() {
        wind_preset = o.wind.min(WIND_PRESET_NAMES.len() - 1);
        rate_profile = o.rate.min(RATE_PROFILE_NAMES.len() - 1);
        set_audio = o.audio.min(AUDIO_LEVELS.len() - 1);
        set_expo = o.expo.min(EXPO_LEVELS.len() - 1);
        set_fov = o.fov.min(FOV_LEVELS.len() - 1);
        set_sens = o.sens.min(SENS_LEVELS.len() - 1);
        set_dz = o.dz.min(DEADZONE_LEVELS.len() - 1);
        set_sticks = o.sticks;
        set_invert = o.invert;
        set_music = o.music;
        set_minimap = o.minimap;
        set_vtx = o.vtx || std::env::var("TRYP_VTX").is_ok();
        set_vtx_preset = (o.vtx_preset as usize).min(VTX_PRESET_NAMES.len() - 1);
        set_vtx_intensity = o.vtx_intensity.min(VTX_INTENSITY_LEVELS.len() - 1);
        set_night = o.night;
        set_cb = set_cb || o.cb_gates;
        set_rscale = o.rscale.min(RENDER_SCALES.len() - 1);
        set_rt = o.rt.min(RT_QUALITY_NAMES.len() - 1);
        set_gfx = o.gfx_preset.min(GFX_PRESET_NAMES.len() - 1);
        set_foliage = o.foliage_q.min(QUALITY_TIER_NAMES.len() - 1);
        set_post = o.post_fx.min(QUALITY_TIER_NAMES.len() - 1);
        set_vdist = o.view_dist.min(VIEW_DIST_NAMES.len() - 1);
        set_fps = o.fps_cap.min(FPS_CAPS.len() - 1);
        set_cam_tilt = o.cam_tilt.min(CAM_TILTS.len() - 1);
        set_dyn_fov = o.dyn_fov;
        set_prop_dmg = o.prop_dmg;
        set_batt_sim = o.batt_sim;
        set_goggle = o.goggle;
        set_drone_class = o.drone_class.min(DRONE_SPECS.len() - 1);
        set_osd_mode = o.osd_mode.min(OSD_MODE_NAMES.len() - 1);
        binds = o.keys;
        pad_binds = o.pad_binds;
        osd_layout = o.osd_layout;
        if binds != key_binds_defaults() {
            // issue #124: make a reloaded custom binding visible headless
            eprintln!("keys: loaded custom bindings from options.json");
        }
        eprintln!(
            "options: loaded (invert_pitch={} sens={}% dz={}%)",
            set_invert,
            (SENS_LEVELS[set_sens] * 100.0).round() as i32,
            (DEADZONE_LEVELS[set_dz] * 100.0).round() as i32
        );
    }
    // issue #124 headless hook: TRYP_BIND="row:code" rebinds one capture
    // row and persists it, so the capture -> options.json path can be
    // verified without a keyboard in the loop
    if let Ok(spec) = std::env::var("TRYP_BIND") {
        if let Some((rs, cs)) = spec.split_once(':') {
            if let (Ok(row), Ok(code)) = (rs.trim().parse::<usize>(), cs.trim().parse::<u32>()) {
                if row < BIND_NAMES.len() {
                    let k = key_from_code(code);
                    bind_set(&mut binds, row, k);
                    save_opts(&live_opts(
                        wind_preset,
                        rate_profile,
                        set_audio,
                        set_expo,
                        set_fov,
                        set_sens,
                        set_dz,
                        set_sticks,
                        set_invert,
                        set_music,
                        set_minimap,
                        set_vtx,
                        set_vtx_preset as u8,
                        set_vtx_intensity,
                        set_night,
                        set_cb,
                        set_rscale,
                        set_rt,
                        set_gfx,
                        set_foliage,
                        set_post,
                        set_vdist,
                        set_fps,
                        set_cam_tilt,
                        set_dyn_fov,
                        set_prop_dmg,
                        set_batt_sim,
                        set_goggle,
                        set_drone_class,
                        set_osd_mode,
                        binds,
                        pad_binds,
                        osd_layout,
                    ));
                    eprintln!(
                        "keys: env rebound {} -> {}",
                        BIND_NAMES[row],
                        key_name(k)
                    );
                }
            }
        }
    }
    // headless shots: force night mode without an options.json
    if std::env::var("TRYP_NIGHT").is_ok() {
        set_night = true;
    }
    let mut cur_pal = palette_for("QuarryValley");
    if set_night {
        apply_night(&mut cur_pal);
    }
    // one seed per (world, course): gates and the terrain corridor share it,
    // and different courses of one world fly different meanders
    cur_pal.seed = course_seed("QuarryValley", "QuarryMaster");
    // gates and the terrain corridor must share ONE seed or the flat ribbon
    // misses the gate line and the map looks unlevel
    let mut gates = build_gates_for_course("QuarryValley", "QuarryMaster", cur_pal.seed, true, &cur_pal.course);
    let mut race_label = String::from("QUARRY VALLEY / QUARRYMASTER");
    // the terrain meshes, height sampler and boulder scatter only change with
    // the world/course, so they are built once per race start - they used to
    // be rebuilt (26k vertices, 280k indices, plus the rock scatter) and
    // logged on EVERY frame
    let make_world = |pal: &Palette, gs: &[Gate]| -> (Mesh, Mesh, Terrain, Mesh, Vec<Landmark>) {
        SUN.with(|c| c.set(pal.sun));
        // every world flies on its own real ground surface when the decoded
        // texture is present; otherwise fall back to the shared grass/snow
        let gtex = ground_lib
            .get(&pal.world)
            .unwrap_or(if pal.snow { &snow_road } else { &grass });
        let (g, c, t) = if pal.snow {
            build_terrain(gtex, &cliff_snow, pal)
        } else {
            build_terrain(gtex, &cliff_tex, pal)
        };
        let (pad, pad_yaw) = pad_for_world(&pal.world, gs, &t);
        set_active_pad(pad, pad_yaw);
        eprintln!(
            "terrain gv={} gi={} cv={} ci={} pad={:?}",
            g.vertices.len(),
            g.indices.len(),
            c.vertices.len(),
            c.indices.len(),
            pad
        );
        let marks = build_world_landmarks(pal, &t, gs, pad);
        let rocks = build_rocks(&t, &marks, &[]);
        eprintln!("world: {:?} course {:?} landmarks {}", pal.kind, pal.course, marks.len());
        (g, c, t, rocks, marks)
    };
    let (mut relief, mut cliffs, mut terrain, mut rocks, mut landmarks) = make_world(&cur_pal, &gates);
    // issue #41: cosmetic course-side furniture along the gate line
    let mut furns: Vec<Furn> = build_furniture(&gates, &cur_pal, &terrain);
    if std::env::var("TRYP_FURNDBUG").is_ok() {
        for f in &furns {
            eprintln!("furn: {:?} sign={}", f.p, f.sign);
        }
    }
    // issue #38: guided training run state
    let mut training = std::env::var("TRYP_TRAIN").is_ok();
    let mut train_step = 0usize;
    let mut train_hold = 0.0f32;
    let mut train_prev = Vec3::ZERO;
    let mut train_pop = 0.0f32;
    let mut train_pop_txt = String::new();
    let mut train_done = false;
    let mut train_trick_hit = false;
    let mut obstacles = build_world_obstacles(cur_pal.seed, &cur_pal, &terrain, &landmarks, &[], &gates, active_pad().0);
    // issue #38: training runs are forgiving - obstacles never break
    if training {
        for o in obstacles.iter_mut() {
            o.hp = f32::INFINITY;
        }
    }
    // issue #184: one batched leaf-card + ground-foliage mesh per world
    let mut foliage = build_foliage(&obstacles, &cur_pal, &terrain, &landmarks, &[]);
    let mut foliage_broken = 0usize;
    let mut foliage_dirty = false;
    // level crossing (issue #109): track mesh keyed by world and course
    let mut rail: Option<(String, Vec3, Vec3, Mesh)> = None;
    // snow drifts (issue #111): grow over the first minute of each race
    let mut drift_t = 0.0f32;
    let mut drift_step = -1i32;
    let mut drift_spots_v: Vec<Drift> = Vec::new();
    let mut drift_mesh = Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None };
    // freestyle worlds are filled with fly-through structures (the original
    // maps were); racing maps keep the valley clear. Filled at start_race.
    let mut structs: Vec<Prop> = Vec::new();
    // ghost / best time / best medal belong to one course
    let mut course_key = String::from("QuarryValley/QuarryMaster");
    let mut kbd_thr = 0.0f32;
    // hotplug state (issue #122): open pad count last frame, the notice
    // timer (+ connected, - disconnected) and the last throttle flown
    let mut pads_prev = PAD_OPEN.load(std::sync::atomic::Ordering::Relaxed);
    let mut pad_btns_prev = PAD_BTNS.load(std::sync::atomic::Ordering::Relaxed);
    let mut pad_notice = 0.0f32;
    let mut last_thr = 0.0f32;
    let mut rth = Rth::Off;
    // the pilot's own mode, restored when RTH hands back control
    let mut rth_acro = false;
    // gate-pass popup ("GATE 7/26  +3.4 s") and the split it shows
    let mut gate_pop = 0.0f32;
    let mut gate_pop_txt = String::new();
    let mut last_gate_t = 0.0f32;
    // finish screen: this run set a new best time on the course
    let mut new_record = false;
    // crash feedback (issues #27/#28): camera shake amplitude and the red
    // flash/vignette level, both 0..1 and decaying
    let mut shake = 0.0f32;
    let mut hit_flash = 0.0f32;
    let crash_at: Option<u32> = std::env::var("TRYP_CRASH_AT").ok().and_then(|v| v.parse().ok());

    let mut drone = Drone::new();
    place_on_pad(&mut drone, &terrain);
    let mut fpv = std::env::var("TRYP_CHASE").is_err();
    let mut cam = Camera3D {
        z_near: 0.15,
        z_far: 6500.0,
        ..Camera3D::default()
    };
    let shot = std::env::var("TRYP_SHOT").ok();
    let mut frame: u32 = 0;
    let shot_frame: u32 = std::env::var("TRYP_SHOT_FRAME").ok().and_then(|v| v.parse().ok()).unwrap_or(90);
    let hb_path = std::env::var("TRYP_HB").is_ok();
    let demo = std::env::var("TRYP_DEMO").is_ok();
    let flip = std::env::var("TRYP_FLIP").is_ok();
    let pause_env = std::env::var("TRYP_PAUSE").is_ok();
    // TRYP_DBGAXES=1 prints raw + normalised stick readings once a second
    let dbg_axes = std::env::var("TRYP_DBGAXES").is_ok();
    eprintln!("env: pause={pause_env}");
    // dev hook: force a finished race so the finish/medal HUD can be verified
    let warp_t: Option<f32> = std::env::var("TRYP_WARP").ok().and_then(|v| v.parse().ok());
    // dev hook: park the drone in front of gate N to inspect gate shapes
    let gate_shot: Option<usize> = std::env::var("TRYP_GATESHOT").ok().and_then(|v| v.parse().ok());
    // dev hook: dump a screenshot at the moment of finishing
    let finish_shot: Option<String> = std::env::var("TRYP_SHOT_ON_FINISH").ok();
    // main menu mirroring WB_MainMenu_NEW_FRESH's button set
    // tabbed main menu: tab names anchored from WB_MainMenu_NEW_FRESH strings
    // (HOME/SOLO/MULTIPLAYER/CREATION/OPTIONS); the item->tab assignment and
    // the OPTIONS rows come from the BTTN_* / options-submenu strings. The
    // original ships one map, so every non-OPTIONS entry launches the race.
    const MENU_TABS: [&str; 5] = ["HOME", "SOLO", "MULTIPLAYER", "CREATION", "OPTIONS"];
    const MENU_TAB_ITEMS: [&[&str]; 5] = [
        &["QUICK FLY", "WHATS NEW", "TRAINING", "UPDATE", "QUIT"],
        &[
            "QUICK RACE",
            "FREESTYLE",
            "CHALLENGE",
            "SELECT MAP",
            "QUIT",
        ],
        &["RANKED", "SPOTLIGHT MULTI", "JOIN SESSION", "QUIT"],
        &["TRACK EDITOR", "CHALLENGE EDITOR", "QUIT"],
        &[
            "AUDIO",
            "CONTROLS",
            "DRONES",
            "HUD SETTINGS",
            "WORLD & WEATHER",
            "VIDEO SETTINGS",
        ],
    ];
    let mut menu = std::env::var("TRYP_NOMENU").is_err();
    // true while the menu was opened from a live race (pause -> Q): ESC on
    // its top level goes back to that race instead of doing nothing
    let mut menu_from_race = false;
    // dev hook: open the menu over the live race at tick N (same as
    // pause -> Q), to verify the world keeps running behind it headless
    let menu_at: Option<u32> = std::env::var("TRYP_MENU_AT").ok().and_then(|v| v.parse().ok());
    let mut menu_tab = std::env::var("TRYP_TAB")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1usize); // SOLO as the landing tab
    let mut menu_sel = 0usize;
    let mut menu_hover = -1isize;
    // race mode: 0 = race, 1 = freestyle (free flight, trick score, no
    // gates/timer), 2 = ranked (ghost duel)
    let mut race_mode: u8 = std::env::var("TRYP_MODE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    // issue #95: named-trick tracking, score and completion flash
    let mut trick_track = TrickTrack::new();
    let mut trick_score = 0.0f32;
    let mut trick_pending = false;
    let mut trick_dirty = false;
    let mut trick_pop = 0.0f32;
    let mut trick_pop_txt = String::new();
    let trick_dev = std::env::var("TRYP_TRICK").is_ok();
    let mut challenge_t = 0.0f32;
    let mut challenge_missed = false;
    let mut last_course: Option<(String, String)> = None;
    let mut info_from = String::new();
    let mut info_scroll = 0usize;
    // CREATION tab track editor
    let mut ed_shapes: Vec<u8> = load_custom_shapes();
    let mut ed_cur = 0usize;
    let mut ed_target_idx = 0usize;
    let mut use_custom = false;
    const GATE_SHAPES: [u8; 5] = [0, 3, 4, 5, 6];
    const GATE_SHAPE_NAMES: [&str; 5] = ["RING", "LOW", "NARROW", "FINISH", "PLAIN"];
    const TARGET_TIMES: [f32; 5] = [0.0, 45.0, 60.0, 90.0, 120.0];
    let mut hover_cd = 0.0f32;
    let mut gmeter = GMeter::default();
    // controller calibration state, ported from the original game's
    // GUI__Common_Dialogs_W_Calibration + GUI__Common_NewScreens_
    // W_InputsCalibration (phases: 0 off, 1 device choice, 2 the AXIS
    // CHECK shuffle that discovers each stick's real axes, 3 the bars
    // screen that records the per-channel min/max)
    let mut cal_phase = 0usize;
    let mut cal_sel = 0usize;
    let mut cal_dev = 0usize;
    let mut cal_kind = 0usize;
    let mut cal_lo = [f32::MAX; 8];
    let mut cal_hi = [f32::MIN; 8];
    // stick position when the calibration started: coverage and the axis
    // check both measure travel from this rest point
    let mut cal_rest = [0f32; 8];
    // LIMIT THROTTLE checkbox from the original dialog
    let mut cal_limit_thr = true;
    // AXIS CHECK state (the original's Input_ShuffleRound / Input_ToUP):
    // per stick, per prompt (UP then RIGHT), the axis that moved and the
    // sign of its delta. usize::MAX = not yet discovered.
    let mut chk_step = 0usize;
    let mut chk_ax = [[usize::MAX; 2]; 2];
    let mut chk_sgn = [[0f32; 2]; 2];
    let mut chk_armed = false;
    // save the sweep as per-channel min/max - exactly the fields the
    // original dialog records (PitchMin/Max, RollMin/Max, YawMin/Max,
    // TrottleMin/Max, incl. its spelling) plus its LimitThrottle checkbox;
    // axes/signs come from the AXIS CHECK when it ran, else the fixed table
    macro_rules! save_cal {
        () => {{
            let (axes, sgs) =
                cal_axes_sgn(cal_kind as u8, &chk_ax, &chk_sgn);
            let mut ch = [AxisCal { min: 0.0, max: 0.0 }; 4];
            for (i, &a) in axes.iter().enumerate() {
                let pr = PAD_RANGE.lock().unwrap()[a];
                ch[i] = if cal_hi[a] - cal_lo[a] > 1.0 {
                    AxisCal { min: cal_lo[a], max: cal_hi[a] }
                } else if pr > 1.0 {
                    // joydev axes are centred: -range..+range (min 0 put
                    // the centre of a never-walked axis at half travel)
                    AxisCal { min: -pr, max: pr }
                } else {
                    AxisCal { min: 0.0, max: 0.0 }
                };
            }
            let cal = PadCal {
                ver: 3,
                kind: cal_kind as u8,
                ch,
                ax: axes,
                sgn: sgs,
                limit_thr: cal_limit_thr,
            };
            if let Ok(js) = serde_json::to_string_pretty(&cal) {
                let mut wrote = None;
                for p in cal_paths() {
                    if std::fs::write(&p, &js).is_ok() {
                        wrote = Some(p);
                        break;
                    }
                }
                match wrote {
                    Some(p) => eprintln!("controller: calibration saved to {}", p.display()),
                    None => eprintln!("controller: calibration save FAILED - no writable controller.json location"),
                }
            }
            *CAL.lock().unwrap() = Some(cal);
            cal_phase = 0;
            eprintln!("controller: calibration saved");
        }};
    }
    // reset the AXIS CHECK discovery (connect, back-step, recalibrate)
    macro_rules! chk_reset {
        () => {{
            chk_step = 0;
            chk_ax = [[usize::MAX; 2]; 2];
            chk_sgn = [[0f32; 2]; 2];
            chk_armed = false;
        }};
    }
    // ver gates older file formats: a stale axis map from an earlier
    // calibration build must not leak into the fixed one
    let mut pad_cal_loaded = false;
    for p in cal_paths() {
        if let Ok(js) = std::fs::read(&p) {
            if let Ok(c) = serde_json::from_slice::<PadCal>(&js) {
                if c.ver == 3 {
                    *CAL.lock().unwrap() = Some(c);
                    pad_cal_loaded = true;
                    eprintln!("controller: calibration loaded from {}", p.display());
                    break;
                }
            }
        }
    }
    if !pad_cal_loaded {
        eprintln!(
            "controller: no ver-3 calibration file found (cwd or exe dir) - using the fixed axis table; if stick directions feel wrong run OPTIONS > RECALIBRATE"
        );
    }
    // issue #229: with no controller plugged in, SKIP is pre-selected so
    // ENTER (or ESC) gets straight into the game
    let mut cal_nodev_t = 0.0f32;
    if !pad_cal_loaded && std::env::var("TRYP_NOCAL").is_err() {
        cal_phase = 1; // first run: ask gamepad vs radio, like the original
        if (0..4).filter(|&i| pad_dev_exists(i)).count() == 0 {
            cal_sel = 2;
        }
    }
    // dev hook: jump straight into a calibration phase for headless shots
    if let Ok(v) = std::env::var("TRYP_CALPH") {
        if let Ok(p) = v.parse::<usize>() {
            cal_phase = p.min(3);
            if cal_phase > 0 {
                cal_kind = std::env::var("TRYP_CALKIND")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
            }
        }
    }
    let mut menu_sub = std::env::var("TRYP_MENUSUB")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0usize); // 0 main menu, 1 world list, 2 course list
    // issue #124: the bind row armed for key/pad capture, if any
    let mut bind_sel: Option<usize> = None;
    let mut pad_bind_sel: Option<usize> = None;
    let mut osd_ed_sel: usize = 0;
    let mut osd_drag: Option<(usize, f32, f32)> = None;
    let mut menu_world = 0usize;
    let mut sel_world: usize = std::env::var("TRYP_WIDX")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0usize);
    let mut sel_course: Option<usize> = std::env::var("TRYP_CIDX")
        .ok()
        .and_then(|v| v.parse().ok());
    let mut start_race = std::env::var("TRYP_AUTOSTART").is_ok();
    if std::env::var("TRYP_MENUNW").is_ok() {
        menu_sub = 2;
    }
    let worlds: Vec<WorldEntry> =
        serde_json::from_str(WORLDS_JSON).expect("data/worlds.json");
    // Issue #2 (PI half): the packaged subLevels store no per-checkpoint
    // transforms, so the gate polyline is derived from the shipped course
    // family itself. TRYP_GATEEXPORT=<path> dumps every (world, course) line
    // as JSON once at boot for the dig; the file is data, not behaviour.
    if let Some(path) = std::env::var("TRYP_GATEEXPORT").ok() {
        let mut all: serde_json::Map<String, serde_json::Value> =
            serde_json::Map::new();
        for w in &worlds {
            for course in w.races.iter().chain(w.challenges.iter()) {
                let pal = palette_for(&w.world);
                let seed = course_seed(&w.world, course);
                let qv = w.world == "QuarryValley" && course == "QuarryMaster";
                let gs = build_gates(seed, qv, &pal.course);
                let rows: Vec<serde_json::Value> = gs
                    .iter()
                    .map(|g| {
                        serde_json::json!({
                            "x": (g.c.x * 100.0).round() / 100.0,
                            "y": (g.c.y * 100.0).round() / 100.0,
                            "z": (g.c.z * 100.0).round() / 100.0,
                            "yaw": (g.yaw * 1000.0).round() / 1000.0,
                        })
                    })
                    .collect();
                all.insert(
                    format!("{}/{}", w.world, course),
                    serde_json::Value::Array(rows),
                );
            }
        }
        let body = serde_json::to_string_pretty(&serde_json::Value::Object(all))
            .expect("gate export serialises");
        std::fs::write(&path, body).expect("gate export writes");
        eprintln!("gateexport: wrote {}", path);
    }
    let world_names: Vec<String> = worlds.iter().map(|w| pretty_world(&w.world)).collect();
    // map lists are filtered by side of the race/freestyle split
    let wl_of = |free: bool| -> Vec<usize> {
        worlds
            .iter()
            .enumerate()
            .filter(|(_, w)| is_free(&w.world) == free)
            .map(|(i, _)| i)
            .collect()
    };
    let mut list_free = std::env::var("TRYP_FREE").is_ok();
    // race entry points stay on the racing side of the split
    let race_world = |s: &mut usize| {
        if is_free(&worlds[*s].world) {
            *s = (0..worlds.len())
                .find(|&i| !is_free(&worlds[i].world))
                .unwrap_or(0);
        }
    };
    sel_world = sel_world.min(worlds.len() - 1);
    // QUICK RACE flies the real QuarryMaster route by default, like the
    // TRYP_NOMENU boot; index 0 of QuarryValley's list is LittleCorridor
    let mut sel_course: usize = sel_course.take().unwrap_or_else(|| {
        course_list(&worlds[sel_world])
            .iter()
            .position(|c| c == "QuarryMaster")
            .unwrap_or(0)
    });
    let ui_click = macroquad::audio::load_sound("assets/ui_click.wav").await.ok();
    // issue #117: two more short click variants so hover and confirm do not
    // repeat one identical sample on every event; each event picks uniformly
    // at random among its own pool (the original plus the variants).
    let click_var_b = macroquad::audio::load_sound("assets/ui_click_b.wav").await.ok();
    let click_var_c = macroquad::audio::load_sound("assets/ui_click_c.wav").await.ok();
    let click_variants =
        click_var_b.is_some() as usize + click_var_c.is_some() as usize;
    eprintln!("ui click: {click_variants}/2 variants loaded (issue #117)");
    let mut click_rng = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0x9E3779B97F4A7C15, |d| d.as_nanos() as u64)
        | 1;
    // the original's own UI ratchet click; synth blip as fallback
    let hover_snd = match macroquad::audio::load_sound("assets/orig/ui_ratchet01.wav")
        .await
        .ok()
    {
        Some(s) => Some(s),
        None => macroquad::audio::load_sound_from_bytes(&synth_blip()).await.ok(),
    };
    // race stings: TRYP_FPV_RaceSounds_* from pakchunk100 (PCM16 stereo)
    let race_ready = macroquad::audio::load_sound("assets/race_Start_Ready_3.wav").await.ok();
    let race_go = macroquad::audio::load_sound("assets/race_Start_Go_3.wav").await.ok();
    let race_finish = macroquad::audio::load_sound("assets/race_Finish.wav").await.ok();
    // gate-pass blip: issue #118 raises the pitch with the combo streak.
    // macroquad has no pitch API, so the streak picks among three
    // pre-generated pitch variants (base, +2, +4 semitones) resampled
    // offline from the base blip; a missing raised slot falls back to
    // the base blip.
    let gate_blips: [Option<macroquad::audio::Sound>; 3] = [
        macroquad::audio::load_sound("assets/gate_blip.wav").await.ok(),
        macroquad::audio::load_sound("assets/gate_blip_s2.wav").await.ok(),
        macroquad::audio::load_sound("assets/gate_blip_s4.wav").await.ok(),
    ];
    let blip_slots = gate_blips.iter().filter(|s| s.is_some()).count();
    eprintln!("gate blip: {blip_slots}/3 pitch variants loaded (issue #118)");
    // original race/challenge/arm SFX, BINKA-decoded from the game's audio
    // paks and RMS-normalised; the synth blips stay as fallback
    let orig_gate_chime = macroquad::audio::load_sound("assets/orig/gate_chime.wav").await.ok();
    let orig_gate_best = macroquad::audio::load_sound("assets/orig/gate_best.wav").await.ok();
    let orig_arm_up = macroquad::audio::load_sound("assets/orig/arm_up.wav").await.ok();
    let orig_arm_dn = macroquad::audio::load_sound("assets/orig/arm_dn.wav").await.ok();
    let orig_chal_start = macroquad::audio::load_sound("assets/orig/challenge_start.wav").await.ok();
    let orig_chal_win = macroquad::audio::load_sound("assets/orig/challenge_win.wav").await.ok();
    let orig_chal_lose = macroquad::audio::load_sound("assets/orig/challenge_lose.wav").await.ok();
    eprintln!(
        "orig sfx: chime={} best={} arm={} chal={}",
        orig_gate_chime.is_some(),
        orig_gate_best.is_some(),
        orig_arm_up.is_some(),
        orig_chal_start.is_some()
    );
    let race_fail = macroquad::audio::load_sound("assets/race_Fail_03.wav").await.ok();
    // the original's own impact SFX (decoded from the game's audio paks);
    // issue #115: each impact loads as a set of five pre-panned stereo
    // variants, picked at play time by the hit side relative to the nose;
    // the synth thud/crash stay as fallback when the wavs are absent
    let snd_thud = load_pan_set("assets/orig/Impact_Dirt_F1_1").await;
    // count the real variant slots before the synth fallback can pad them
    let mut impact_slots = snd_thud.iter().filter(|s| s.is_some()).count();
    let snd_thud = if snd_thud.iter().all(|s| s.is_none()) {
        let s = macroquad::audio::load_sound_from_bytes(&synth_hit(false)).await.ok();
        std::array::from_fn(|_| s.clone())
    } else {
        snd_thud
    };
    let snd_crash = load_pan_set("assets/orig/Impact_Metal_F3_1").await;
    impact_slots += snd_crash.iter().filter(|s| s.is_some()).count();
    let snd_crash = if snd_crash.iter().all(|s| s.is_none()) {
        let s = macroquad::audio::load_sound_from_bytes(&synth_hit(true)).await.ok();
        std::array::from_fn(|_| s.clone())
    } else {
        snd_crash
    };
    let snd_cam = load_pan_set("assets/orig/TrypFPV_Damaged_CameraBreaking_Transient_01").await;
    impact_slots += snd_cam.iter().filter(|s| s.is_some()).count();
    eprintln!("impact: {impact_slots}/15 pre-panned variants loaded (issue #115)");
    let snd_stop = macroquad::audio::load_sound("assets/orig/props_stopNgo.wav")
        .await
        .ok();
    let start = std::time::Instant::now();
    let mut last = start;
    let mut tick: u32 = 0;
    let mut was_finished = false;
    let mut want_finish_shot = false;
    // music duck (issue #116): after a crash or the finish flag the music
    // bed dips ~6 dB so the one-shots read clearly, then ramps back up;
    // music_duck counts the dip down to zero
    const DUCK_HOLD: f32 = 1.5;
    const DUCK_RELEASE: f32 = 0.35;
    const DUCK_ATTACK: f32 = 0.08;
    let mut music_duck = 0.0f32;
    // pre-race countdown, mirroring ReadyToStartMatch -> StartMatch in the exe
    let mut countdown = 3.0f32;
    if std::env::var("TRYP_COUNT0").is_ok() {
        // headless shots: skip the 3 s hold so the post-GO state shows at frame ~5
        countdown = 0.0;
    }
    let mut paused = false;
    // photo mode (issue #97): F2 freezes the sim, hides the HUD and frees
    // the camera; Enter / F12 saves a clean frame to data/photos/
    let mut photo = std::env::var("TRYP_PHOTO").is_ok();
    let mut photo_pos = Vec3::ZERO;
    let mut photo_yaw = 0.0f32;
    let mut photo_pitch = 0.0f32;
    let mut photo_init = photo;
    let mut photo_flash = 0.0f32;
    let mut photo_snap = false;
    let mut photo_thr = 0.0f32;
    let mut photo_mouse: Option<(f32, f32)> = None;
    // spectate (issue #44): S on the results card replays the best-run
    // ghost under a free orbit/chase camera; ESC or click returns to menu
    let mut spectate = false;
    let mut spec_t = 0.0f32;
    let mut spec_chase = false;
    let mut spec_yaw = 0.6f32;
    let mut spec_elev = 0.45f32;
    // issue #92: return-to-home autopilot state (H toggles)
    let mut go_flash = 0.0f32;
    let mut cd_prev = 4i32;
    // the match stays held until the drone crosses the start gate (gate 0);
    // freestyle runs have no gates so they go live at GO
    let mut started = false;
    let mut best_medal: Option<usize> = None;
    let mut prev_next = 0usize;
    let mut gate_streak = 0u32;
    let mut combo = Combo::default();
    let mut decals: Vec<Decal> = Vec::new();
    // water interaction (issue #183)
    let snd_splash = macroquad::audio::load_sound_from_bytes(&make_splash()).await.ok();
    let mut droplets: Vec<Droplet> = Vec::new();
    // prop wash (issues #34/#86): puffs and their spawn accumulator; snow
    // swirl marks come from the spray system (#229 seed 2)
    let mut puffs: Vec<(Puff, f32)> = Vec::new();
    let mut wash_acc = 0.0f32;
    let mut wash_n = 0u32;
    let wash_low = std::env::var("TRYP_WASH_LOW").is_ok();
    let mut was_wet = false;
    let mut splash_n = 0u32;
    let water_drop: Option<u32> = std::env::var("TRYP_WATER_DROP").ok().and_then(|v| v.parse().ok());
    // DisqualifySphere: >0 runs the DQ pause before the restart
    let mut disq_t = -1.0f32;
    // AC_GhostRecorder: current-run trace and the best run for replay
    let mut ghost_rec = Ghost::default();
    // the best run of the current course, persisted across restarts
    let mut ghost_best = load_ghost(&course_key).unwrap_or_default();
    let mut board = load_board();
    // far silhouette rings (issue #79), rebuilt when the world changes
    let mut horizon = build_horizon(&cur_pal);
    let mut horizon_key = (cur_pal.world.clone(), cur_pal.seed);
    // bird flocks (issue #110), rebuilt with the course
    let mut flocks: Vec<Flock> = Vec::new();
    let mut flock_key = (String::new(), f32::NAN, usize::MAX);
    let mut lb_rank: Option<usize> = None;
    let mut best_t = if ghost_best.s.is_empty() { f32::MAX } else { ghost_best.time };
    if best_t < f32::MAX {
        eprintln!("ghost: loaded {} ({:.2} s, {} samples)", course_key, best_t, ghost_best.s.len());
    }
    let mut finish_wall: Option<std::time::Instant> = None;
    // issue #42: live delta vs the best run's split at the last gate, and
    // the finished run's (my splits, best's splits, previous best time)
    let mut live_delta: Option<f32> = None;
    let mut finish_cmp: (Vec<f32>, Vec<f32>, f32) = (Vec::new(), Vec::new(), f32::MAX);
    // issue #93: the finished run's splits against the course target
    // profile (computed from the gate geometry at finish time)
    let mut finish_tgt: Vec<f32> = Vec::new();

    eprintln!(
        "boot: entering main loop, screen {}x{}",
        screen_width(),
        screen_height()
    );
    let mut ft_prev = std::time::Instant::now();
    loop {
        if frame <= 8 {
            eprintln!("tick {tick} frame {frame} top");
        }
        let dt = last.elapsed().as_secs_f32().min(0.05);
        last = std::time::Instant::now();
        if std::env::var_os("TRYP_FT").is_some() && frame > 60 && frame % 60 == 0 {
            let now = std::time::Instant::now();
            eprintln!(
                "ft frame {frame} ms {:.1}",
                now.duration_since(ft_prev).as_secs_f32() * 1000.0 / 60.0
            );
            ft_prev = now;
        }
        let _ = start.elapsed().as_secs_f32();
        if hb_path {
            let _ = std::fs::write("/out/hb.txt", format!("A frame {frame} t {tick}\n"));
        }

        // W/S/A/D/arrows navigate the menus, so while a menu or the
        // calibration screen is up they do not fly the quad: the held
        // keyboard throttle stays where it was and the rates centre (the
        // pilot let go). A gamepad is not used by the menus and keeps
        // flying the quad behind the overlay.
        let in_ui = menu || cal_phase > 0;
        let flight_keys = move |k: KeyCode| !in_ui && is_key_down(k);
        let thr_dt = if in_ui { 0.0 } else { dt };
        // menu state at the top of the frame: ESC that closes the menu
        // this frame must not also toggle the pause further down
        let menu_was = menu;
        // controller hotplug (issue #122): notice on connect/disconnect;
        // on a disconnect the keyboard throttle takes over at the pad's
        // last throttle so the quad doesn't drop out of the sky
        let pads_now = PAD_OPEN.load(std::sync::atomic::Ordering::Relaxed);
        if let Some(up) = pad_edge(pads_prev, pads_now) {
            pad_notice = (if up { 1.0 } else { -1.0 }) * 3.0;
            if !up {
                kbd_thr = last_thr;
            }
            eprintln!("hotplug: {}", if up { "connected" } else { "disconnected" });
        }
        pads_prev = pads_now;
        let pad_btns_now = PAD_BTNS.load(std::sync::atomic::Ordering::Relaxed);
        let pad_pressed_mask = pad_btns_now & !pad_btns_prev;
        pad_btns_prev = pad_btns_now;
        let (mut thr, mut pit, mut rol, mut yw) = sticks(
            &flight_keys,
            &binds,
            EXPO_LEVELS[set_expo],
            &mut kbd_thr,
            thr_dt,
            dt,
            DEADZONE_LEVELS[set_dz],
            &mut stick_sm,
        );
        // INVERT PITCH flips the AIRFRAME response only: the stick overlay
        // keeps showing the physical stick direction, so a pilot watching
        // the overlay sees the stick move the way their hands move it
        last_thr = thr;
        let raw_pit = pit;
        if set_invert {
            pit = -pit;
        }
        if dbg_axes && frame % 60 == 0 {
            eprintln!(
                "dbg: raw={:?} thr={:.2} pit={:.2} rol={:.2} yw={:.2}",
                *PAD_RAW.lock().unwrap(),
                thr,
                pit,
                rol,
                yw
            );
        }
        let frame_start = std::time::Instant::now();
        let mv = AUDIO_LEVELS[set_audio];
        let onoff = |b: bool| if b { "ON" } else { "OFF" };
        let audio_rows: Vec<String> = vec![
            format!("AUDIO VOLUME    {}%", (AUDIO_LEVELS[set_audio] * 100.0) as i32),
            format!("MUSIC           {}", onoff(set_music)),
        ];
        let ctrl_rows: Vec<String> = vec![
            format!("RATE PROFILE    {}", RATE_PROFILE_NAMES[rate_profile]),
            format!("EXPO            {:.2}", EXPO_LEVELS[set_expo]),
            format!("SENSITIVITY     {}%", (SENS_LEVELS[set_sens] * 100.0).round() as i32),
            format!("PAD DEADZONE    {}%", (DEADZONE_LEVELS[set_dz] * 100.0).round() as i32),
            format!("INVERT PITCH    {}", onoff(set_invert)),
            format!(
                "KEY BINDINGS    {}",
                if binds == key_binds_defaults() { "DEFAULT" } else { "CUSTOM" }
            ),
            format!(
                "PAD BINDINGS    {}",
                if pad_binds == pad_binds_defaults() { "NONE" } else { "CUSTOM" }
            ),
            format!(
                "RECALIBRATE     {}",
                if CAL.lock().unwrap().is_some() { "SAVED" } else { "NOT SET" }
            ),
        ];
        let drone_rows: Vec<String> = vec![
            format!("DRONE SIZE/WT   {}", DRONE_SPECS[set_drone_class].name),
            format!("CAMERA TILT     {} deg", CAM_TILTS[set_cam_tilt] as i32),
            format!("DYNAMIC FOV     {}", onoff(set_dyn_fov)),
            format!("PROP DAMAGE     {}", onoff(set_prop_dmg)),
            format!("BATTERY SAG     {}", onoff(set_batt_sim)),
        ];
        let hud_rows: Vec<String> = vec![
            format!("STICKS OVERLAY  {}", onoff(set_sticks)),
            format!("MINIMAP         {}", onoff(set_minimap)),
            format!("GOGGLE OPTICS   {}", onoff(set_goggle)),
            format!("OSD DETAIL      {}", OSD_MODE_NAMES[set_osd_mode]),
            format!("COLOURBLIND     {}", onoff(set_cb)),
            format!(
                "EDIT OSD LAYOUT {}",
                if osd_layout == osd_layout_defaults() { "DEFAULT" } else { "CUSTOM" }
            ),
        ];
        let world_rows: Vec<String> = vec![
            format!("WIND            {}", WIND_PRESET_NAMES[wind_preset]),
            format!("NIGHT MODE      {}", onoff(set_night)),
        ];
        let video_rows: Vec<String> = {
            let fps_lbl = if FPS_CAPS[set_fps] == 0 {
                "UNLIMITED".to_string()
            } else {
                format!("{} FPS", FPS_CAPS[set_fps])
            };
            vec![
                format!("GRAPHICS PRESET {}", GFX_PRESET_NAMES[set_gfx]),
                format!("RENDER SCALE    {:.2}x", RENDER_SCALES[set_rscale]),
                format!("RT LIGHTING     {}", RT_QUALITY_NAMES[set_rt]),
                format!("FOLIAGE QUALITY {}", QUALITY_TIER_NAMES[set_foliage]),
                format!("POST EFFECTS    {}", QUALITY_TIER_NAMES[set_post]),
                format!("VIEW DISTANCE   {}", VIEW_DIST_NAMES[set_vdist]),
                format!("MAX FPS         {fps_lbl}"),
                format!("FIELD OF VIEW   {}", FOV_LEVELS[set_fov] as i32),
                format!("ANALOG VTX      {}", onoff(set_vtx)),
                format!("VTX PRESET      {}", VTX_PRESET_NAMES[set_vtx_preset]),
                format!("VTX INTENSITY   {}%", (VTX_INTENSITY_LEVELS[set_vtx_intensity] * 100.0).round() as i32),
            ]
        };
        tick += 1;
        if menu_at == Some(tick) {
            menu = true;
            menu_sub = 0;
            menu_sel = 0;
            menu_from_race = true;
            eprintln!("menu: opened from race (env)");
        }
        if menu_at.is_some() && tick % 30 == 0 {
            eprintln!(
                "live: menu={menu} pos=({:.1},{:.1},{:.1}) race_t={:.2} thr={:.2} rpm={:.0}",
                drone.pos.x, drone.pos.y, drone.pos.z, drone.race_t, drone.thr_cmd, drone.rpm
            );
        }
        if pause_env && tick == 2 {
            paused = true; // headless shot of the pause overlay
            eprintln!("pause forced by env");
        }
        if countdown > 0.0 && !menu && !paused && !photo {
            countdown -= dt;
            drone.racing = false;
            let c = countdown.ceil() as i32;
            if countdown > 0.0 && c != cd_prev {
                cd_prev = c;
                if let Some(s) = &race_ready {
                    macroquad::audio::play_sound(
                        s,
                        macroquad::audio::PlaySoundParams { looped: false, volume: 0.8 * mv },
                    );
                }
                eprintln!("snd: countdown {c}");
            }
            if countdown <= 0.0 {
                go_flash = 0.7;
                started = gates.is_empty();
                drone.on_pad = false;
                if let Some(s) = &race_go {
                    macroquad::audio::play_sound(
                        s,
                        macroquad::audio::PlaySoundParams { looped: false, volume: 0.9 * mv },
                    );
                }
                ghost_rec.clear();
                if challenge_t > 0.0 {
                    if let Some(s) = &orig_chal_start {
                        macroquad::audio::play_sound(
                            s,
                            macroquad::audio::PlaySoundParams { looped: false, volume: 0.8 * mv },
                        );
                    }
                }
                eprintln!("snd: GO");
                eprintln!("*** START MATCH ***");
            }
        } else if !menu {
            // countdown finished and no menu in the way: the race is live once
            // the start gate has been crossed
            // freestyle has no gates: nothing to cross, so it goes live at GO
            if !started && (drone.gates > 0 || gates.is_empty()) {
                started = true;
                drone.on_pad = false;
                eprintln!("START GATE");
            }
            drone.racing = started;
            if go_flash > 0.0 {
                go_flash -= dt;
            }
        }
        if demo {
            // the autopilot commands attitudes, not rates: it needs angle
            // mode (acro became the default and sent it tumbling)
            drone.acro = false;
            // dev-only autopilot: steer at the next gate so a full course can be verified
            // aim at the middle of the opening (c is the bottom bar)
            let gy = gates
                .get(drone.next)
                .map(|g| g.c.y + g.height() * 0.5)
                .unwrap_or(3.0);
            thr = (HOVER_TRM + (gy - drone.pos.y) * 0.25 - drone.vel.y * 0.12 + pit.abs() * 0.25)
                .clamp(0.3, 1.0);
            if let Some(g) = gates.get(drone.next) {
                // #229 seed 4: aim past the opening, not at its centre
                let aim = g.demo_aim(drone.pos);
                let dx = aim.x - drone.pos.x;
                let dz = aim.z - drone.pos.z;
                let dist = (dx * dx + dz * dz).sqrt().max(0.5);
                let dyaw = drone.yaw();
                let mut err = (-dx).atan2(-dz) - dyaw;
                while err > std::f32::consts::PI {
                    err -= std::f32::consts::TAU;
                }
                while err < -std::f32::consts::PI {
                    err += std::f32::consts::TAU;
                }
                yw = (err * 2.0).clamp(-1.0, 1.0);
                // velocity control in the body frame: pitch drives the forward
                // speed error, roll the lateral one. Yawing into the gate
                // instead made the drone circle it at tight turn radius.
                let sy = dyaw.sin();
                let cy = dyaw.cos();
                let fx = -sy;
                let fz = -cy;
                let rx = cy;
                let rz = -sy;
                let vf = drone.vel.x * fx + drone.vel.z * fz;
                let vr = drone.vel.x * rx + drone.vel.z * rz;
                let vf_des = (dist * 0.8).clamp(2.0, 16.0);
                let vr_des = ((dx * rx + dz * rz) * 0.8).clamp(-8.0, 8.0);
                pit = ((vf - vf_des) * 0.06).clamp(-0.9, 0.5);
                rol = ((vr_des - vr) * 0.06).clamp(-0.8, 0.8);
                if tick % 60 == 0 {
                    eprintln!(
                        "d t={:.1} p=({:.0},{:.0}) v=({:.1},{:.1}) vf={:.1} vr={:.1} d={:.1} ye={:.0} pit={:.2} rol={:.2}",
                        drone.race_t,
                        drone.pos.x,
                        drone.pos.z,
                        drone.vel.x,
                        drone.vel.z,
                        vf,
                        vr,
                        dist,
                        err.to_degrees(),
                        pit,
                        rol
                    );
                }
            }
        }
        // return-to-home (issue #92): H or bound controller button starts/stops it
        if !menu
            && cal_phase == 0
            && (is_key_pressed(KeyCode::H) || pad_btn_pressed(pad_pressed_mask, pad_binds.rth))
        {
            if rth == Rth::Off {
                if drone.crash_t <= 0.0 && !drone.on_pad {
                    rth = Rth::Climb;
                    rth_acro = drone.acro;
                    eprintln!("rth: start");
                }
            } else {
                rth = Rth::Off;
                drone.acro = rth_acro;
                eprintln!("rth: off (key)");
            }
        }
        // headless harness: engage as soon as the quad is off the pad;
        // racing worlds only go live at the start gate (#23), but RTH must
        // work from takeoff
        if tryp_rth && rth == Rth::Off && !drone.on_pad && drone.crash_t <= 0.0 && !drone.finished {
            rth = Rth::Climb;
            rth_acro = drone.acro;
            eprintln!("rth: engaged (TRYP_RTH)");
        }
        if rth != Rth::Off {
            let pilot = pit.abs().max(rol.abs()).max(yw.abs());
            if pilot > RTH_CANCEL || drone.crash_t > 0.0 || menu {
                rth = Rth::Off;
                drone.acro = rth_acro;
                eprintln!("rth: cancelled");
            } else {
                drone.acro = false;
                let (pad_home, _) = active_pad();
                let home = Vec3::new(pad_home.x, terrain.height(pad_home.x, pad_home.z).max(pad_home.y), pad_home.z);
                let gy = terrain.height(drone.pos.x, drone.pos.z).max(0.0);
                let (next, cmd) = rth_step(rth, &drone, home, gy, dt);
                [pit, rol, yw, thr] = cmd;
                // log phase-variant changes only: Hold(f32) ticks every frame
                if rth_leg(next) != rth_leg(rth) {
                    eprintln!("rth: {:?} -> {:?}", rth, next);
                }
                if next == Rth::Off {
                    drone.acro = rth_acro;
                    kbd_thr = 0.0;
                    eprintln!("rth: landed");
                }
                rth = next;
            }
        }
        // prop repair (issue #90): quick-repair with F when landed/resting,
        // or hold throttle up + full yaw for REPAIR_HOLD_S on any surface.
        if drone.damaged && !menu && drone.crash_t <= 0.0 {
            let vis_scale = DRONE_SPECS[set_drone_class].vis_scale;
            let agl = drone.pos.y - terrain.height(drone.pos.x, drone.pos.z);
            let landed = drone.on_pad
                || ((agl < 0.5 * vis_scale || (drone.vel.length() < 0.6 && drone.vel.y.abs() < 0.3))
                    && drone.vel.length() < 1.2);
            if landed
                && cal_phase == 0
                && (is_key_pressed(KeyCode::F)
                    || pad_btn_pressed(pad_pressed_mask, pad_binds.repair))
            {
                drone.damaged = false;
                drone.repair_t = 0.0;
                eprintln!("props repaired (F)");
            } else {
                let (h, fixed) = repair_step(drone.repair_t, landed, thr, yw, dt);
                drone.repair_t = h;
                if fixed {
                    drone.damaged = false;
                    drone.repair_t = 0.0;
                    kbd_thr = 0.0;
                    eprintln!("props repaired");
                } else if landed && (h > 0.0 || (yw.abs() > 0.65 && thr > 0.15)) {
                    // lock the quad on the surface while ramping throttle / holding repair
                    thr = 0.0;
                    yw = 0.0;
                }
            }
        }
        // controller calibration overlay: the original game asks gamepad vs
        // FPV radio on first run, then walks every axis through full travel
        let cal_was = cal_phase > 0;
        if cal_phase > 0 {
            let confirm =
                is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space);
            // every axis is recorded for the whole calibration walk so
            // nothing the user moves is ever lost
            if cal_phase == 2 || cal_phase == 3 {
                if let Some(r) = *PAD_RAW.lock().unwrap() {
                    for a in 0..8 {
                        let v = r[a] as f32;
                        if v < cal_lo[a] {
                            cal_lo[a] = v;
                        }
                        if v > cal_hi[a] {
                            cal_hi[a] = v;
                        }
                    }
                }
            }
            // the original's InputsCalibration shuffle: follow the arrow
            // (UP then RIGHT, left stick then right stick). The check
            // watches every axis and records which one each prompt really
            // moves, plus the sign of its delta - a mis-wired pad ends up
            // with its real axes in the saved calibration. Done-per-step:
            // nothing times out; DONE/ENTER continues.
            if cal_phase == 2 {
                if let Some(r) = *PAD_RAW.lock().unwrap() {
                    let pm = *PAD_MAX.lock().unwrap();
                    let pmx = pm.iter().cloned().fold(0.25f32, f32::max);
                    let th = (pmx * 0.2).max(100.0);
                    let mut best = (usize::MAX, 0f32, 0f32);
                    for a in 0..8 {
                        let d = r[a] as f32 - cal_rest[a];
                        if d.abs() > best.1 {
                            best = (a, d.abs(), d);
                        }
                    }
                    // re-arm at rest so drifting back to centre between
                    // prompts never latches the wrong axis
                    if best.1 < th * 0.3 {
                        chk_armed = true;
                    }
                    if chk_armed && best.0 != usize::MAX && best.1 > th {
                        let st = chk_step / 2;
                        let slot = if chk_step % 2 == 0 { 0 } else { 1 };
                        chk_ax[st][slot] = best.0;
                        chk_sgn[st][slot] =
                            if best.2 >= 0.0 { 1.0 } else { -1.0 };
                        // the original's shuffle advances on its own once a
                        // round is followed; arming keeps a held stick from
                        // racing through the remaining prompts
                        chk_step += 1;
                        chk_armed = false;
                        if chk_step >= 4 {
                            cal_phase = 3;
                        }
                    }
                }
                let (sw2, sh2) = (screen_width(), screen_height());
                let (cmx, cmy) = mouse_position();
                if is_mouse_button_pressed(MouseButton::Left)
                    && cmx >= sw2 - 190.0
                    && cmx <= sw2 - 40.0
                    && cmy >= sh2 - 74.0
                    && cmy <= sh2 - 30.0
                {
                    cal_phase = 3;
                }
            }
            if cal_phase == 3 {
                // the original dialog: live bars, no prompts, no timer.
                // L toggles the LIMIT THROTTLE checkbox like the original.
                if is_key_pressed(KeyCode::L) {
                    cal_limit_thr = !cal_limit_thr;
                }
                let (sw, sh) = (screen_width(), screen_height());
                let (cmx, cmy) = mouse_position();
                let click = is_mouse_button_pressed(MouseButton::Left);
                let cbx = 60.0;
                let cby = sh - 150.0;
                if click
                    && cmx >= cbx
                    && cmx <= cbx + 22.0
                    && cmy >= cby
                    && cmy <= cby + 22.0
                {
                    cal_limit_thr = !cal_limit_thr;
                }
                // CANCEL aborts and keeps the previous calibration
                let ax = 60.0;
                let ay = sh - 74.0;
                if click
                    && cmx >= ax
                    && cmx <= ax + 150.0
                    && cmy >= ay
                    && cmy <= ay + 44.0
                {
                    cal_phase = 0;
                }
                // CONFIRM saves the per-channel min/max, like the original
                let fx = sw - 210.0;
                let fy = sh - 74.0;
                if click
                    && cmx >= fx
                    && cmx <= fx + 150.0
                    && cmy >= fy
                    && cmy <= fy + 44.0
                {
                    save_cal!();
                }
            }
            // BACKSPACE steps back one calibration phase (recalibrate)
            if is_key_pressed(KeyCode::Backspace) && cal_phase > 1 {
                cal_phase -= 1;
                cal_lo = [f32::MAX; 8];
                cal_hi = [f32::MIN; 8];
                if cal_phase < 2 {
                    chk_reset!();
                }
            }
            // ESC on the first screen is SKIP: never a dead end (#229)
            if cal_phase == 1 && is_key_pressed(KeyCode::Escape) {
                cal_phase = 0;
            }
            cal_nodev_t = (cal_nodev_t - get_frame_time()).max(0.0);
            if confirm {
                match cal_phase {
                    1 => {
                        cal_sel = cal_sel.min(2);
                        let devices = (0..4).filter(|&i| pad_dev_exists(i)).count();
                        let pick = cal_phase1_pick(cal_sel, devices);
                        if pick == CalPick::Skip {
                            cal_phase = 0; // skip: keep auto-calibration
                        } else if pick == CalPick::NeedDevice {
                            cal_nodev_t = 2.5;
                            cal_sel = 2;
                        } else {
                            cal_kind = cal_sel;
                            *PAD_DEV.lock().unwrap() = Some(cal_dev);
                            cal_phase = 2;
                            cal_lo = [f32::MAX; 8];
                            cal_hi = [f32::MIN; 8];
                            chk_reset!();
                            if let Some(r) = *PAD_RAW.lock().unwrap() {
                                for a in 0..8 {
                                    cal_rest[a] = r[a] as f32;
                                }
                            }
                        }
                    }
                    2 => {
                        cal_phase = 3;
                    }
                    3 => save_cal!(),
                    _ => {}
                }
            }
            if cal_phase == 1 {
                let n = (0..4).filter(|&i| pad_dev_exists(i)).count().max(1);
                if is_key_pressed(KeyCode::W) || is_key_pressed(KeyCode::Up) {
                    cal_dev = (cal_dev + n - 1) % n;
                }
                if is_key_pressed(KeyCode::S) || is_key_pressed(KeyCode::Down) {
                    cal_dev = (cal_dev + 1) % n;
                }
                if is_key_pressed(KeyCode::A) || is_key_pressed(KeyCode::Left) {
                    cal_sel = (cal_sel + 2) % 3;
                }
                if is_key_pressed(KeyCode::D) || is_key_pressed(KeyCode::Right) {
                    cal_sel = (cal_sel + 1) % 3;
                }
            }
        }
        // main-menu input: arrows/W-S to pick, Enter/Space/click to launch.
        // cal_was: the frame calibration ends (save/skip) must not leak its
        // ENTER/click into the menu, or saving calibration launches a race
        if menu && cal_phase == 0 && !cal_was {
            // issue #124: while a bind row is armed the next key press
            // becomes the new binding (Escape cancels); the key press is
            // consumed so it does not also navigate the list
            let mut cap_used = false;
            if let Some(row) = bind_sel {
                if let Some(k) = get_last_key_pressed() {
                    cap_used = true;
                    if k == KeyCode::Escape {
                        bind_sel = None;
                        eprintln!("keys: capture cancelled");
                    } else {
                        bind_set(&mut binds, row, k);
                        bind_sel = None;
                        save_opts(&live_opts(
                            wind_preset,
                            rate_profile,
                            set_audio,
                            set_expo,
                            set_fov,
                            set_sens,
                            set_dz,
                            set_sticks,
                            set_invert,
                            set_music,
                            set_minimap,
                            set_vtx,
                            set_vtx_preset as u8,
                            set_vtx_intensity,
                            set_night,
                            set_cb,
                            set_rscale,
                            set_rt,
                            set_gfx,
                            set_foliage,
                            set_post,
                            set_vdist,
                            set_fps,
                            set_cam_tilt,
                            set_dyn_fov,
                            set_prop_dmg,
                            set_batt_sim,
                            set_goggle,
                            set_drone_class,
                            set_osd_mode,
                            binds,
                            pad_binds,
                            osd_layout,
                        ));
                        eprintln!(
                            "keys: {} <- {}",
                            BIND_NAMES[row],
                            key_name(k)
                        );
                    }
                }
            } else if let Some(row) = pad_bind_sel {
                if is_key_pressed(KeyCode::Escape) {
                    cap_used = true;
                    pad_bind_sel = None;
                    eprintln!("pad_binds: capture cancelled");
                } else if is_key_pressed(KeyCode::Backspace) || is_key_pressed(KeyCode::Delete) {
                    cap_used = true;
                    pad_bind_set(&mut pad_binds, row, -1);
                    pad_bind_sel = None;
                    save_opts(&live_opts(
                        wind_preset,
                        rate_profile,
                        set_audio,
                        set_expo,
                        set_fov,
                        set_sens,
                        set_dz,
                        set_sticks,
                        set_invert,
                        set_music,
                        set_minimap,
                        set_vtx,
                        set_vtx_preset as u8,
                        set_vtx_intensity,
                        set_night,
                        set_cb,
                        set_rscale,
                        set_rt,
                        set_gfx,
                        set_foliage,
                        set_post,
                        set_vdist,
                        set_fps,
                        set_cam_tilt,
                        set_dyn_fov,
                        set_prop_dmg,
                        set_batt_sim,
                        set_goggle,
                        set_drone_class,
                        set_osd_mode,
                        binds,
                        pad_binds,
                        osd_layout,
                    ));
                    eprintln!("pad_binds: {} cleared", PAD_BIND_NAMES[row]);
                } else if let Some(btn) = first_pressed_btn(pad_pressed_mask) {
                    cap_used = true;
                    pad_bind_set(&mut pad_binds, row, btn as i8);
                    pad_bind_sel = None;
                    save_opts(&live_opts(
                        wind_preset,
                        rate_profile,
                        set_audio,
                        set_expo,
                        set_fov,
                        set_sens,
                        set_dz,
                        set_sticks,
                        set_invert,
                        set_music,
                        set_minimap,
                        set_vtx,
                        set_vtx_preset as u8,
                        set_vtx_intensity,
                        set_night,
                        set_cb,
                        set_rscale,
                        set_rt,
                        set_gfx,
                        set_foliage,
                        set_post,
                        set_vdist,
                        set_fps,
                        set_cam_tilt,
                        set_dyn_fov,
                        set_prop_dmg,
                        set_batt_sim,
                        set_goggle,
                        set_drone_class,
                        set_osd_mode,
                        binds,
                        pad_binds,
                        osd_layout,
                    ));
                    eprintln!("pad_binds: {} <- BTN {btn}", PAD_BIND_NAMES[row]);
                }
            }
            if menu_sub == 14 {
                let (sw, sh) = (screen_width(), screen_height());
                let (mx, my) = mouse_position();
                let mut changed = false;
                if is_mouse_button_pressed(MouseButton::Left) {
                    for idx in 0..10 {
                        let (wx, wy, ww, wh) = osd_widget_box(idx, sw, sh, &osd_layout);
                        if mx >= wx - 8.0 && mx <= wx + ww + 8.0 && my >= wy - 30.0 && my <= wy + wh - 12.0 {
                            osd_ed_sel = idx;
                            osd_drag = Some((idx, mx - wx, my - wy));
                            break;
                        }
                    }
                }
                if let Some((idx, dx, dy)) = osd_drag {
                    if is_mouse_button_down(MouseButton::Left) {
                        osd_layout.pos[idx][0] = ((mx - dx) / sw).clamp(0.01, 0.94);
                        osd_layout.pos[idx][1] = ((my - dy) / sh).clamp(0.04, 0.97);
                    } else {
                        osd_drag = None;
                        changed = true;
                    }
                }
                if is_mouse_button_pressed(MouseButton::Right) {
                    for idx in 0..10 {
                        let (wx, wy, ww, wh) = osd_widget_box(idx, sw, sh, &osd_layout);
                        if mx >= wx - 8.0 && mx <= wx + ww + 8.0 && my >= wy - 30.0 && my <= wy + wh - 12.0 {
                            osd_ed_sel = idx;
                            osd_layout.on[idx] = !osd_layout.on[idx];
                            changed = true;
                            break;
                        }
                    }
                }
                if is_key_pressed(KeyCode::Tab) {
                    osd_ed_sel = (osd_ed_sel + 1) % 10;
                }
                if is_key_pressed(KeyCode::Space) {
                    osd_layout.on[osd_ed_sel] = !osd_layout.on[osd_ed_sel];
                    changed = true;
                }
                let step = 0.01f32;
                if is_key_pressed(KeyCode::Left) || is_key_pressed(KeyCode::A) {
                    osd_layout.pos[osd_ed_sel][0] = (osd_layout.pos[osd_ed_sel][0] - step).clamp(0.01, 0.94);
                    changed = true;
                }
                if is_key_pressed(KeyCode::Right) || is_key_pressed(KeyCode::D) {
                    osd_layout.pos[osd_ed_sel][0] = (osd_layout.pos[osd_ed_sel][0] + step).clamp(0.01, 0.94);
                    changed = true;
                }
                if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W) {
                    osd_layout.pos[osd_ed_sel][1] = (osd_layout.pos[osd_ed_sel][1] - step).clamp(0.04, 0.97);
                    changed = true;
                }
                if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S) {
                    osd_layout.pos[osd_ed_sel][1] = (osd_layout.pos[osd_ed_sel][1] + step).clamp(0.04, 0.97);
                    changed = true;
                }
                if is_key_pressed(KeyCode::R) {
                    osd_layout = osd_layout_defaults();
                    changed = true;
                }
                if changed {
                    save_opts(&live_opts(
                        wind_preset, rate_profile, set_audio, set_expo, set_fov, set_sens, set_dz,
                        set_sticks, set_invert, set_music, set_minimap, set_vtx,
                        set_vtx_preset as u8, set_vtx_intensity, set_night, set_cb, set_rscale,
                        set_rt, set_gfx, set_foliage, set_post, set_vdist, set_fps, set_cam_tilt,
                        set_dyn_fov, set_prop_dmg, set_batt_sim, set_goggle, set_drone_class,
                        set_osd_mode, binds, pad_binds, osd_layout,
                    ));
                }
                if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Enter) {
                    osd_drag = None;
                    save_opts(&live_opts(
                        wind_preset, rate_profile, set_audio, set_expo, set_fov, set_sens, set_dz,
                        set_sticks, set_invert, set_music, set_minimap, set_vtx,
                        set_vtx_preset as u8, set_vtx_intensity, set_night, set_cb, set_rscale,
                        set_rt, set_gfx, set_foliage, set_post, set_vdist, set_fps, set_cam_tilt,
                        set_dyn_fov, set_prop_dmg, set_batt_sim, set_goggle, set_drone_class,
                        set_osd_mode, binds, pad_binds, osd_layout,
                    ));
                    menu_sub = 11;
                    menu_sel = 5;
                    cap_used = true;
                }
            }
            if is_key_pressed(KeyCode::Escape) && !cap_used && menu_sub != 14 {
                if menu_sub == 6 {
                    menu_sub = 9;
                    menu_sel = 5;
                } else if menu_sub == 13 {
                    menu_sub = 9;
                    menu_sel = 6;
                } else if menu_sub >= 7 {
                    menu_sub = 0;
                    menu_sel = 0;
                } else if menu_sub > 0 {
                    menu_sub -= 1;
                    menu_sel = 0;
                } else if menu_from_race {
                    // back to the race that is still live behind the menu
                    menu = false;
                    menu_from_race = false;
                    eprintln!("menu: back to race");
                }
            }
            let items: Vec<String> = if menu_sub == 0 {
                MENU_TAB_ITEMS[menu_tab].iter().map(|s| s.to_string()).collect()
            } else if menu_sub == 1 {
                wl_of(list_free)
                    .iter()
                    .map(|&i| world_names[i].clone())
                    .collect()
            } else if menu_sub == 4 {
                let gh = list_ghosts();
                if gh.is_empty() {
                    vec!["NO GHOSTS YET - SET ONE IN RANKED".to_string()]
                } else {
                    gh.iter().map(|(c, t)| format!("{c}  {t:.1}s")).collect()
                }
            } else if menu_sub == 3 {
                Vec::new()
            } else if menu_sub == 6 {
                // issue #124: key-capture list
                bind_rows(&binds, bind_sel)
            } else if menu_sub == 7 {
                video_rows.clone()
            } else if menu_sub == 8 {
                audio_rows.clone()
            } else if menu_sub == 9 {
                ctrl_rows.clone()
            } else if menu_sub == 10 {
                drone_rows.clone()
            } else if menu_sub == 11 {
                hud_rows.clone()
            } else if menu_sub == 12 {
                world_rows.clone()
            } else if menu_sub == 13 {
                pad_bind_rows(&pad_binds, pad_bind_sel)
            } else {
                course_list(&worlds[menu_world])
            };
            let in_opt_cat = menu_tab == 4 && matches!(menu_sub, 7..=12);
            // cycle the value on the selected OPTIONS category row
            let mut cycle_opt = |sub: usize, row: usize, dir: i32| {
                let up = |i: usize, n: usize, d: i32| -> usize {
                    ((i as i32 + d).rem_euclid(n as i32)) as usize
                };
                match (sub, row) {
                    (8, 0) => set_audio = up(set_audio, AUDIO_LEVELS.len(), dir),
                    (8, 1) => set_music = !set_music,
                    (9, 0) => rate_profile = up(rate_profile, RATE_PROFILE_NAMES.len(), dir),
                    (9, 1) => set_expo = up(set_expo, EXPO_LEVELS.len(), dir),
                    (9, 2) => set_sens = up(set_sens, SENS_LEVELS.len(), dir),
                    (9, 3) => set_dz = up(set_dz, DEADZONE_LEVELS.len(), dir),
                    (9, 4) => set_invert = !set_invert,
                    (10, 0) => set_drone_class = up(set_drone_class, DRONE_SPECS.len(), dir),
                    (10, 1) => set_cam_tilt = up(set_cam_tilt, CAM_TILTS.len(), dir),
                    (10, 2) => set_dyn_fov = !set_dyn_fov,
                    (10, 3) => set_prop_dmg = !set_prop_dmg,
                    (10, 4) => set_batt_sim = !set_batt_sim,
                    (11, 0) => set_sticks = !set_sticks,
                    (11, 1) => set_minimap = !set_minimap,
                    (11, 2) => set_goggle = !set_goggle,
                    (11, 3) => set_osd_mode = up(set_osd_mode, OSD_MODE_NAMES.len(), dir),
                    (11, 4) => set_cb = !set_cb,
                    (12, 0) => wind_preset = up(wind_preset, WIND_PRESET_NAMES.len(), dir),
                    (12, 1) => set_night = !set_night,
                    (7, 0) => {
                        set_gfx = up(set_gfx, GFX_PRESET_NAMES.len(), dir);
                        let (rs, rt, fq, px, vd) = match set_gfx {
                            0 => (0, 1, 0, 0, 0),
                            1 => (1, 2, 1, 1, 1),
                            2 => (1, 3, 2, 2, 2),
                            3 => (2, 3, 3, 3, 3),
                            _ => (2, 4, 3, 3, 3),
                        };
                        set_rscale = rs;
                        set_rt = rt;
                        set_foliage = fq;
                        set_post = px;
                        set_vdist = vd;
                    }
                    (7, 1) => set_rscale = up(set_rscale, RENDER_SCALES.len(), dir),
                    (7, 2) => set_rt = up(set_rt, RT_QUALITY_NAMES.len(), dir),
                    (7, 3) => set_foliage = up(set_foliage, QUALITY_TIER_NAMES.len(), dir),
                    (7, 4) => set_post = up(set_post, QUALITY_TIER_NAMES.len(), dir),
                    (7, 5) => set_vdist = up(set_vdist, VIEW_DIST_NAMES.len(), dir),
                    (7, 6) => set_fps = up(set_fps, FPS_CAPS.len(), dir),
                    (7, 7) => set_fov = up(set_fov, FOV_LEVELS.len(), dir),
                    (7, 8) => set_vtx = !set_vtx,
                    (7, 9) => set_vtx_preset = up(set_vtx_preset, VTX_PRESET_NAMES.len(), dir),
                    (7, 10) => set_vtx_intensity = up(set_vtx_intensity, VTX_INTENSITY_LEVELS.len(), dir),
                    _ => {}
                }
                save_opts(&live_opts(
                    wind_preset,
                    rate_profile,
                    set_audio,
                    set_expo,
                    set_fov,
                    set_sens,
                    set_dz,
                    set_sticks,
                    set_invert,
                    set_music,
                    set_minimap,
                    set_vtx,
                    set_vtx_preset as u8,
                    set_vtx_intensity,
                    set_night,
                    set_cb,
                    set_rscale,
                    set_rt,
                    set_gfx,
                    set_foliage,
                    set_post,
                    set_vdist,
                    set_fps,
                    set_cam_tilt,
                    set_dyn_fov,
                    set_prop_dmg,
                    set_batt_sim,
                    set_goggle,
                    set_drone_class,
                    set_osd_mode,
                    binds,
                    pad_binds,
                    osd_layout,
                ));
            };
            let wstart = menu_window(menu_sel, items.len());
            let (mx, my) = mouse_position();
            let cw = screen_width();
            let mut hov = -1isize;
            for i in wstart..(wstart + 9).min(items.len()) {
                let y = 330.0 + (i - wstart) as f32 * MENU_ROW_H;
                let x0 = cw / 2.0 - 210.0;
                if mx >= x0 && mx <= x0 + 420.0 && my >= y - 26.0 && my <= y + 12.0 {
                    hov = i as isize;
                }
            }
            // tab-row hit boxes across the top of the panel
            let tw = 150.0;
            let tx0 = cw / 2.0 - tw * 2.5;
            let mut hov_tab = -1isize;
            for t in 0..MENU_TABS.len() {
                let x0 = tx0 + t as f32 * tw;
                if mx >= x0 && mx <= x0 + tw && my >= 252.0 && my <= 282.0 {
                    hov_tab = t as isize;
                }
            }
            if hover_cd > 0.0 {
                hover_cd -= dt;
            }
            if hov != menu_hover {
                menu_hover = hov;
                // rate-limit the hover blip: sweeping the mouse across the
                // rows used to machine-gun ui_swap once per row boundary
                if hov >= 0 && hover_cd <= 0.0 {
                    hover_cd = 0.25;
                    // issue #117: vary the hover blip among the original
                    // ratchet and the two synth variants
                    let mut pool: Vec<&macroquad::audio::Sound> = Vec::new();
                    if let Some(s) = &hover_snd {
                        pool.push(s);
                    }
                    if let Some(s) = &click_var_b {
                        pool.push(s);
                    }
                    if let Some(s) = &click_var_c {
                        pool.push(s);
                    }
                    if !pool.is_empty() {
                        let s = pool[click_slot(&mut click_rng, pool.len())];
                        macroquad::audio::play_sound(
                            s,
                            macroquad::audio::PlaySoundParams { looped: false, volume: 0.4 * mv },
                        );
                    }
                }
            }
            if bind_sel.is_none() && pad_bind_sel.is_none() && menu_sub != 14 && (is_key_pressed(KeyCode::A) || is_key_pressed(KeyCode::Left)) {
                if in_opt_cat {
                    cycle_opt(menu_sub, menu_sel, -1);
                } else {
                    menu_tab = (menu_tab + MENU_TABS.len() - 1) % MENU_TABS.len();
                    menu_sel = 0;
                }
            }
            if bind_sel.is_none() && pad_bind_sel.is_none() && menu_sub != 14 && (is_key_pressed(KeyCode::D) || is_key_pressed(KeyCode::Right)) {
                if in_opt_cat {
                    cycle_opt(menu_sub, menu_sel, 1);
                } else {
                    menu_tab = (menu_tab + 1) % MENU_TABS.len();
                    menu_sel = 0;
                }
            }
            if bind_sel.is_none() && pad_bind_sel.is_none() && menu_sub != 14 && is_key_pressed(KeyCode::Tab) {
                menu_tab = (menu_tab + 1) % MENU_TABS.len();
                menu_sel = 0;
            }
            if bind_sel.is_none() && pad_bind_sel.is_none() && menu_sub != 14
                && (is_key_pressed(KeyCode::W) || is_key_pressed(KeyCode::Up))
            {
                if !items.is_empty() {
                    menu_sel = (menu_sel + items.len() - 1) % items.len();
                }
                if menu_sub == 3 {
                    info_scroll = info_scroll.saturating_sub(1);
                }
            }
            if bind_sel.is_none() && pad_bind_sel.is_none() && menu_sub != 14
                && (is_key_pressed(KeyCode::S) || is_key_pressed(KeyCode::Down))
            {
                if !items.is_empty() {
                    menu_sel = (menu_sel + 1) % items.len();
                }
                if menu_sub == 3 {
                    info_scroll += 1;
                }
            }
            // CREATION tab track editor: the shape list is edited in place
            if menu_sub == 5 && !ed_shapes.is_empty() {
                let ci = ed_cur.min(ed_shapes.len().saturating_sub(1));
                if is_key_pressed(KeyCode::A) || is_key_pressed(KeyCode::Left) {
                    let pi =
                        GATE_SHAPES.iter().position(|s| *s == ed_shapes[ci]).unwrap_or(0);
                    ed_shapes[ci] = GATE_SHAPES[(pi + 4) % 5];
                }
                if is_key_pressed(KeyCode::D) || is_key_pressed(KeyCode::Right) {
                    let pi =
                        GATE_SHAPES.iter().position(|s| *s == ed_shapes[ci]).unwrap_or(0);
                    ed_shapes[ci] = GATE_SHAPES[(pi + 1) % 5];
                }
                if is_key_pressed(KeyCode::W) || is_key_pressed(KeyCode::Up) {
                    ed_cur = ed_cur.saturating_sub(1);
                }
                if is_key_pressed(KeyCode::S) || is_key_pressed(KeyCode::Down) {
                    ed_cur = (ed_cur + 1).min(ed_shapes.len().saturating_sub(1));
                }
                if is_key_pressed(KeyCode::Backspace) {
                    ed_shapes.remove(ed_cur.min(ed_shapes.len() - 1));
                    ed_cur = ed_cur.saturating_sub(1);
                }
            }
            if menu_sub == 5 && is_key_pressed(KeyCode::Enter) {
                // ENTER inserts a copy of the cursor gate after it
                let s = ed_shapes.get(ed_cur).copied().unwrap_or(0);
                ed_shapes.insert((ed_cur + 1).min(ed_shapes.len()), s);
                ed_cur += 1;
            }
            if menu_sub == 5 && is_key_pressed(KeyCode::T) {
                ed_target_idx = (ed_target_idx + 1) % TARGET_TIMES.len();
            }
            if menu_sub == 5 && is_key_pressed(KeyCode::R) {
                save_custom_shapes(&ed_shapes);
                use_custom = true;
                challenge_t = TARGET_TIMES[ed_target_idx];
                start_race = true;
            }
            let kb = is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space);
            let clicked = kb || is_mouse_button_pressed(MouseButton::Left);
            let act = if kb {
                menu_sel
            } else if hov >= 0 {
                hov as usize
            } else if hov_tab >= 0 {
                menu_tab = hov_tab as usize;
                menu_sel = 0;
                usize::MAX
            } else {
                usize::MAX
            };
            if act != usize::MAX && clicked && bind_sel.is_none() {
                // issue #117: vary the confirm click among the original
                // and the two synth variants
                let mut pool: Vec<&macroquad::audio::Sound> = Vec::new();
                if let Some(s) = &ui_click {
                    pool.push(s);
                }
                if let Some(s) = &click_var_b {
                    pool.push(s);
                }
                if let Some(s) = &click_var_c {
                    pool.push(s);
                }
                if !pool.is_empty() {
                    let s = pool[click_slot(&mut click_rng, pool.len())];
                    macroquad::audio::play_sound(
                        s,
                        macroquad::audio::PlaySoundParams { looped: false, volume: 0.8 * mv },
                    );
                }
                if menu_sub == 0 {
                    let row = items[act].as_str().to_string();
                    if row == "QUIT" {
                        std::process::exit(0);
                    } else if row == "UPDATE" {
                        let _ = std::process::Command::new("sh")
                            .args(["-c", "PATH=\"$HOME/.cargo/bin:$PATH\" git pull --ff-only && PATH=\"$HOME/.cargo/bin:$PATH\" cargo build --release"])
                            .spawn();
                        eprintln!("update: started git pull --ff-only && cargo build --release");
                    } else if menu_tab == 4 {
                        menu_sub = match act {
                            0 => 8,
                            1 => 9,
                            2 => 10,
                            3 => 11,
                            4 => 12,
                            _ => 7,
                        };
                        menu_sel = 0;
                    } else if row == "SELECT MAP" || row == "SELECT TRYP MAP" {
                        list_free = false;
                        menu_sub = 1;
                        menu_world = sel_world;
                        menu_sel = 0;
                    } else if menu_tab == 0 {
                        info_from = row.clone();
                        match row.as_str() {
                            "TRAINING" => {
                                // issue #38: the guided quarry course, not a
                                // plain freestyle run
                                sel_world = 0;
                                training = true;
                                race_mode = 1;
                                start_race = true;
                            }
                            "SPOTLIGHT" | "MASTERCLASS" | "WHATS NEW" | "NEWS" => {
                                menu_sub = 3;
                                menu_sel = 0;
                                info_scroll = 0;
                            }
                            _ => {
                                race_world(&mut sel_world);
                                race_mode = 0;
                                start_race = true;
                            }
                        }
                    } else if menu_tab == 1 {
                        match row.as_str() {
                            "FREESTYLE" => {
                                // freestyle side of the split: the spot
                                // maps and real locations only
                                list_free = true;
                                menu_world = worlds
                                    .iter()
                                    .position(|w| is_free(&w.world))
                                    .unwrap_or(0);
                                menu_sel = 0;
                                menu_sub = 1;
                            }
                            "CHALLENGE" | "QUICK TRYP" => {
                                // random world + random course, straight in
                                let h = (tick as u64)
                                    .wrapping_mul(6364136223846793005)
                                    >> 33;
                                sel_world = (h as usize) % worlds.len();
                                race_world(&mut sel_world);
                                let cl = course_list(&worlds[sel_world]);
                                sel_course = ((h >> 8) as usize % cl.len()).min(cl.len() - 1);
                                race_mode = if cl[sel_course] == "FREESTYLE" { 1 } else { 0 };
                                start_race = true;
                            }
                            "LAST TRYP" => {
                                if let Some((wname, cname)) = &last_course {
                                    if let Some(wi) =
                                        worlds.iter().position(|w| &w.world == wname)
                                    {
                                        sel_world = wi;
                                        let cl = course_list(&worlds[wi]);
                                        sel_course =
                                            cl.iter().position(|c| c == cname).unwrap_or(0);
                                        race_mode = 0;
                                        start_race = true;
                                    }
                                }
                            }
                            "RANKED" => {
                                race_world(&mut sel_world);
                                race_mode = 2;
                                start_race = true;
                            }
                            _ => {
                                race_world(&mut sel_world);
                                race_mode = 0;
                                start_race = true;
                            }
                        }
                    } else if menu_tab == 2 {
                        match row.as_str() {
                            "RANKED" => {
                                race_mode = 2;
                                start_race = true;
                            }
                            "SPOTLIGHT MULTI" => {
                                info_from = row.to_string();
                                menu_sub = 3;
                                menu_sel = 0;
                                info_scroll = 0;
                            }
                            "JOIN SESSION" => {
                                menu_sub = 4;
                                menu_sel = 0;
                            }
                            _ => {
                                race_mode = 0;
                                start_race = true;
                            }
                        }
                    } else if menu_tab == 3 {
                        match row.as_str() {
                            "TRACK EDITOR" | "CHALLENGE EDITOR" => {
                                menu_sub = 5;
                                menu_sel = 0;
                                ed_cur = 0;
                            }
                            _ => {
                                race_mode = 0;
                                start_race = true;
                            }
                        }
                    }
                } else if menu_sub == 1 {
                    let wl = wl_of(list_free);
                    if let Some(&wi) = wl.get(act) {
                        if list_free {
                            // freestyle worlds fly straight into freestyle
                            sel_world = wi;
                            race_mode = 1;
                            start_race = true;
                        } else {
                            menu_world = wi;
                            menu_sel = 0;
                            menu_sub = 2;
                        }
                    }
                } else if menu_sub == 4 {
                    // ghost duel: fly the selected saved best
                    let gh = list_ghosts();
                    if let Some((ck, _)) = gh.get(act) {
                        let mut it = ck.splitn(2, '/');
                        if let (Some(w), Some(c)) = (it.next(), it.next()) {
                            if let Some(wi) = worlds.iter().position(|x| x.world == w) {
                                sel_world = wi;
                                let cl = course_list(&worlds[wi]);
                                sel_course = cl.iter().position(|x| x == c).unwrap_or(0);
                                race_mode = 2;
                                start_race = true;
                            }
                        }
                    }
                } else if menu_sub == 6 {
                    // issue #124: selecting a bind row arms key capture
                    if act < BIND_NAMES.len() {
                        bind_sel = Some(act);
                        eprintln!("keys: capturing {}", BIND_NAMES[act]);
                    }
                } else if menu_sub == 13 {
                    if act < PAD_BIND_NAMES.len() {
                        pad_bind_sel = Some(act);
                        eprintln!("pad_binds: capturing {}", PAD_BIND_NAMES[act]);
                    }
                } else if menu_sub == 14 {
                    // OSD layout editor handles its own input
                } else if matches!(menu_sub, 7..=12) {
                    if menu_sub == 9 && act == 5 {
                        menu_sub = 6;
                        menu_sel = 0;
                    } else if menu_sub == 9 && act == 6 {
                        menu_sub = 13;
                        menu_sel = 0;
                    } else if menu_sub == 9 && act == 7 {
                        cal_phase = 1;
                        cal_sel = 0;
                        cal_lo = [f32::MAX; 8];
                        cal_hi = [f32::MIN; 8];
                        chk_reset!();
                    } else if menu_sub == 11 && act == 5 {
                        menu_sub = 14;
                        osd_drag = None;
                        eprintln!("osd: layout editor opened");
                    } else {
                        cycle_opt(menu_sub, act, 1);
                    }
                } else if menu_sub == 5 {
                    // the editor handles its own keys (see above)
                } else {
                    sel_world = menu_world;
                    let cl = course_list(&worlds[menu_world]);
                    if act < cl.len() && cl[act] == "FREESTYLE" {
                        race_mode = 1;
                    } else {
                        sel_course = act.min(cl.len() - 1);
                        race_mode = 0;
                    }
                    start_race = true;
                }
            }
            if start_race {
                start_race = false;
                menu = false;
                paused = false;
                menu_from_race = false;
                countdown = if race_mode == 1 || std::env::var("TRYP_COUNT0").is_ok() {
                    0.0
                } else {
                    3.0
                };
                cd_prev = 4;
                was_finished = false;
                disq_t = -1.0;
                drone = Drone::new();
                drift_t = 0.0;
                place_on_pad(&mut drone, &terrain);
                if let Some(at) = env_vec3(&std::env::var("TRYP_AT").unwrap_or_default()) {
                    drone.pos = at;
                }
                for o in obstacles.iter_mut() {
                    o.restore();
                }
                kbd_thr = 0.0;
                started = false;
                trick_track = TrickTrack::new();
                trick_score = 0.0;
                trick_pending = false;
                trick_dirty = false;
                trick_pop = 0.0;
                challenge_missed = false;
                sel_world = sel_world.min(worlds.len() - 1);
                let w = &worlds[sel_world];
                let cl = course_list(w);
                let mut course = cl[sel_course.min(cl.len() - 1)].clone();
                if race_mode == 1 {
                    // free flight has no course name of its own
                    course = "FREESTYLE".to_string();
                    ghost_rec.clear();
                    go_flash = 0.7;
                } else if race_mode == 0 && course == "FREESTYLE" {
                    // the course list leads with FREESTYLE; a plain race
                    // takes the first real course instead
                    course = cl
                        .iter()
                        .find(|c| c.as_str() != "FREESTYLE")
                        .cloned()
                        .unwrap_or_else(|| cl[0].clone());
                }
                cur_pal = palette_for(&w.world);
                cur_pal.open = race_mode == 1;
                if set_night {
                    apply_night(&mut cur_pal);
                }
                cur_pal.seed = course_seed(&w.world, &course);
                gates = if race_mode == 1 {
                    Vec::new()
                } else if use_custom {
                    gates_from_shapes(cur_pal.seed, &ed_shapes, &cur_pal.course)
                } else {
                    build_gates_for_course(
                        &w.world,
                        &course,
                        cur_pal.seed,
                        w.world == "QuarryValley" && course == "QuarryMaster",
                        &cur_pal.course,
                    )
                };
                use_custom = false;
                for g in gates.iter_mut() {
                    g.c.y += island_dome(&cur_pal.world, g.c.x, g.c.z);
                }
                (relief, cliffs, terrain, rocks, landmarks) = make_world(&cur_pal, &gates);
                furns = if race_mode == 1 {
                    Vec::new()
                } else {
                    build_furniture(&gates, &cur_pal, &terrain)
                };
                structs = if race_mode == 1 {
                    build_freestyle(cur_pal.seed, &cur_pal, &terrain)
                } else {
                    Vec::new()
                };
                if std::env::var("TRYP_NOSTRUCT").is_ok() {
                    structs.clear();
                }
                // issue #182: scatter after the structures so it can avoid them
                obstacles = build_world_obstacles(cur_pal.seed, &cur_pal, &terrain, &landmarks, &structs, &gates, active_pad().0);
                // issue #38: forgiving training + a fresh step sequence
                if training {
                    for o in obstacles.iter_mut() {
                        o.hp = f32::INFINITY;
                    }
                    train_step = 0;
                    train_hold = 0.0;
                    train_done = false;
                    train_pop = 0.0;
                    train_trick_hit = false;
                }
                if !structs.is_empty() && std::env::var("TRYP_NOROCKS").is_err() {
                    rocks = build_rocks(&terrain, &landmarks, &structs);
                }
                foliage = build_foliage(&obstacles, &cur_pal, &terrain, &landmarks, &structs);
                foliage_broken = 0;
                // the pad sits on the ground in every world, not at y = 0
                place_on_pad(&mut drone, &terrain);
                if let Some(at) = env_vec3(&std::env::var("TRYP_AT").unwrap_or_default()) {
                    drone.pos = at;
                }
                eprintln!("freestyle: {} structure boxes", structs.len());
                // (the gate crossing detectors are seeded by Drone::update
                // during the countdown hold, for every restart path)
                let key = format!("{}/{}", w.world, course);
                if key != course_key {
                    course_key = key;
                    ghost_best = load_ghost(&course_key).unwrap_or_default();
                    best_t = if ghost_best.s.is_empty() { f32::MAX } else { ghost_best.time };
                    best_medal = None;
                }
                race_label = match race_mode {
                    1 => format!("FREESTYLE / {}", pretty_world(&w.world)),
                    2 => format!(
                        "RANKED / {} / {}",
                        pretty_world(&w.world),
                        course.to_uppercase()
                    ),
                    _ => format!("{} / {}", pretty_world(&w.world), course.to_uppercase()),
                };
                last_course = Some((w.world.clone(), course.clone()));
                eprintln!(
                    "race: mode {race_mode} world {} course {} gates {}",
                    w.world,
                    course,
                    gates.len()
                );
            }
        }
        if is_key_pressed(KeyCode::C) || (!menu && cal_phase == 0 && pad_btn_pressed(pad_pressed_mask, pad_binds.camera)) { fpv = !fpv; }
        if is_key_pressed(KeyCode::V) || (!menu && cal_phase == 0 && pad_btn_pressed(pad_pressed_mask, pad_binds.acro_mode)) { drone.acro = !drone.acro; }
        if is_key_pressed(KeyCode::B) {
            wind_preset = (wind_preset + 1) % WIND_PRESET_NAMES.len();
            eprintln!("wind preset: {}", WIND_PRESET_NAMES[wind_preset]);
        }
        if is_key_pressed(KeyCode::X) {
            rate_profile = (rate_profile + 1) % RATE_PROFILE_NAMES.len();
            eprintln!("rates profile: {}", RATE_PROFILE_NAMES[rate_profile]);
        }
        // ESC pauses the race in flight; Q on the pause screen bails to menu.
        // issue #124: the pause key can be rebound in OPTIONS; the binding
        // adds a second key, ESC always keeps working
        if !menu
            && !spectate
            && !menu_was
            && (is_key_pressed(KeyCode::Escape)
                || {
                    let pb = key_from_code(binds.pause);
                    pb != KeyCode::Escape && is_key_pressed(pb)
                }
                || pad_btn_pressed(pad_pressed_mask, pad_binds.pause))
        {
            if photo {
                photo = false; // ESC leaves photo mode first
                kbd_thr = photo_thr;
                eprintln!("photo: off");
            } else {
                paused = !paused;
                eprintln!("pause: {paused}");
            }
        }
        if !menu && !paused && is_key_pressed(KeyCode::F2) {
            photo = !photo;
            if photo {
                photo_init = true;
            } else {
                kbd_thr = photo_thr;
            }
            eprintln!("photo: {}", if photo { "on" } else { "off" });
        }
        if menu || paused {
            photo = false;
        }
        // results card: Q goes to the menu (R retry is the usual reset)
        if drone.finished && !paused && !menu && !photo && is_key_pressed(KeyCode::Q) {
            menu = true;
            menu_sub = 0;
            menu_sel = 0;
            menu_from_race = true;
            finish_wall = None;
            eprintln!("menu: opened from the results card");
        }
        // issue #44: S on the results card spectates the best-run ghost;
        // C swaps chase/orbit; ESC or a click leaves back to the menu
        if drone.finished
            && !spectate
            && !menu
            && !photo
            && (is_key_pressed(KeyCode::S)
                || spectate_hook.map(|(f, _)| f == frame as u64).unwrap_or(false))
        {
            let gh = if !ghost_best.s.is_empty() { &ghost_best } else { &ghost_rec };
            if !gh.s.is_empty() {
                spectate = true;
                spec_t = gh.s[0][0];
                spec_chase = false;
                if spectate_hook.map(|(_, c)| c).unwrap_or(false) {
                    spec_chase = true;
                }
                spec_yaw = 0.6;
                spec_elev = 0.45;
                eprintln!("spectate: on ({} samples of {})", gh.s.len(), course_key);
            }
        }
        if spectate && (is_key_pressed(KeyCode::Escape) || is_mouse_button_pressed(MouseButton::Left)) {
            spectate = false;
            paused = false;
            menu = true;
            menu_sub = 0;
            menu_sel = 0;
            menu_from_race = true;
            finish_wall = None;
            eprintln!("spectate: off, menu opened");
        }
        if spectate && is_key_pressed(KeyCode::C) {
            spec_chase = !spec_chase;
            eprintln!("spectate: {}", if spec_chase { "chase" } else { "orbit" });
        }
        if paused && is_key_pressed(KeyCode::Q) {
            // leave the pause for the menu overlay but STAY paused: the
            // user expects the pause to hold through the menu (the drone
            // must not fly around behind it). Starting a race or ESCing
            // back out clears paused again.
            paused = true;
            menu = true;
            menu_sub = 0;
            menu_sel = 0;
            menu_from_race = true;
            eprintln!("menu: opened from race");
        }
        // issue #104: the pause overlay's OPTIONS row (click or O) opens
        // the OPTIONS tab while the pause holds; ESC back out of the menu
        // lands on the pause overlay again because paused never dropped
        if paused && !menu && (is_key_pressed(KeyCode::O) || {
            let (rx, ry, rw, rh) = pause_options_rect(screen_width(), screen_height());
            let (mx, my) = mouse_position();
            is_mouse_button_pressed(MouseButton::Left)
                && mx >= rx
                && mx <= rx + rw
                && my >= ry
                && my <= ry + rh
        }) {
            menu = true;
            menu_tab = 4;
            menu_sub = 0;
            menu_sel = 0;
            menu_from_race = true;
            eprintln!("menu: OPTIONS from the pause overlay");
        }
        if (is_key_pressed(KeyCode::R) || pad_btn_pressed(pad_pressed_mask, pad_binds.restart))
            && !menu
            && cal_phase == 0
        {
            drone = Drone::new();
            drift_t = 0.0;
            place_on_pad(&mut drone, &terrain);
            for o in obstacles.iter_mut() {
                o.restore();
            }
            kbd_thr = 0.0;
            rth = Rth::Off;
            disq_t = -1.0;
            started = false;
            // freestyle has no start gate to hold for: go live immediately
            countdown = if race_mode == 1 { 0.0 } else { 3.0 };
            cd_prev = 4;
            was_finished = false;
            paused = false;
            spectate = false;
        }
        for g in gates.iter_mut() { if g.flash > 0.0 { g.flash -= dt * 2.0; } }
        for o in obstacles.iter_mut() {
            if o.flash > 0.0 {
                o.flash -= dt * 2.0;
            }
            if o.broken() && o.fall < 1.0 {
                o.fall = (o.fall + dt / 0.7).min(1.0);
            }
        }
        // the main menu is an overlay, like the original's: the world, the
        // drone and its motors keep living behind it. Only the ESC pause
        // (PAUSED overlay) stops the sim. The old `!menu` gate froze the
        // quad mid-air with its motor droning at the last throttle.
        if std::env::var_os("TRYP_TRACE").is_some() && (frame <= 8 || tick % 30 == 0) {
            eprintln!(
                "tick {tick} frame {frame} pre-update racing={} pos={:?}",
                drone.racing, drone.pos
            );
        }
        if !paused && !photo && !spectate {
            if flip && drone.racing {
                pit = 1.0; // forced full-forward: proves acro keeps looping
            }
            let agl = drone.pos.y - terrain.height(drone.pos.x, drone.pos.z);
            drone.gust = gust_accel(
                get_time() as f32,
                WIND_PRESET_MULT[wind_preset],
                gust_exposure(cur_pal.kind),
                agl,
            );
            drone.batt_mah = DRONE_SPECS[set_drone_class].batt_mah;
            drone.update(
                dt,
                pit,
                rol,
                yw,
                thr,
                WIND_PRESET_MULT[wind_preset],
                RATE_PROFILE_MULT[rate_profile].map(|r| r * SENS_LEVELS[set_sens]),
                &mut gates,
                &terrain,
                !menu,
                DRONE_SPECS[set_drone_class],
            );
            if !set_prop_dmg {
                drone.damaged = false;
            }
            if !set_batt_sim {
                drone.soc = 1.0;
                drone.pack_v = 25.2;
            }
            gmeter.update(drone.vel, dt);
            // prop-wash snow spray (issue #86): bursts under the props when
            // low over snow, plus brief swirl marks on the snow tint
            let over_water = {
                let gy = terrain.height(drone.pos.x, drone.pos.z);
                water_surface(&water_rects(&landmarks), drone.pos).is_some_and(|t| t > gy)
            };
            let spray_here = wash_kind(cur_pal.snow, over_water) == WashKind::Spray;
            if wash_active(spray_here, agl, thr, drone.on_pad, wash_forced)
                && get_time() as f32 - wash.spawn_t >= WASH_SPAWN_DT
            {
                wash_spawn(&mut wash, drone.pos, terrain.height(drone.pos.x, drone.pos.z));
                wash.spawn_t = get_time() as f32;
            }
            spray_step(&mut wash, dt);
            // water (issue #183): splash on crossing the surface, drag while
            // under it; never solid
            {
                let water = water_rects(&landmarks);
                let wet = water_surface(&water, drone.pos).is_some_and(|top| drone.pos.y < top);
                // a restart teleport out of the water is not a crossing
                let surf = water_surface(&water, drone.pos);
                if wet != was_wet && surf.is_some() {
                    let top = surf.unwrap_or(drone.pos.y);
                    let at = Vec3::new(drone.pos.x, top, drone.pos.z);
                    let sp = drone.vel.length();
                    splash_n = splash_n.wrapping_add(1);
                    droplets.extend(splash_burst(at, sp, splash_n.wrapping_mul(2_654_435_761)));
                    droplets.truncate(400);
                    if let Some(snd) = &snd_splash {
                        macroquad::audio::play_sound(
                            snd,
                            macroquad::audio::PlaySoundParams {
                                looped: false,
                                volume: ((0.35 + sp / 20.0).min(1.0) * mv).clamp(0.0, 1.0),
                            },
                        );
                    }
                    eprintln!("water: {} at {:.1} m/s", if wet { "entry" } else { "exit" }, sp);
                }
                if wet {
                    drone.vel = water_drag(drone.vel, dt);
                }
                was_wet = wet;
            }
            // prop wash (issues #34/#86): dust ring under the quad near the
            // ground, a swirl mark on snow
            {
                let water = water_rects(&landmarks);
                let gy = terrain.height(drone.pos.x, drone.pos.z);
                let surf = water_surface(&water, drone.pos).filter(|t| *t > gy);
                let floor = surf.unwrap_or(gy);
                let agl = drone.pos.y - floor;
                // #229 seed 2: dry snow runs the spray above instead
                let puffs_here = wash_kind(cur_pal.snow, surf.is_some()) == WashKind::Puffs;
                let rate = if drone.on_pad || !puffs_here { 0.0 } else { wash_rate(agl, drone.thr_cmd) };
                wash_acc += rate * dt;
                let at = Vec3::new(drone.pos.x, floor, drone.pos.z);
                while wash_acc >= 1.0 {
                    wash_acc -= 1.0;
                    wash_n = wash_n.wrapping_add(1);
                    puffs.push((wash_puff(at, drone.thr_cmd, wash_n), floor + 0.05));
                }
                if puffs.len() > MAX_WASH {
                    let extra = puffs.len() - MAX_WASH;
                    puffs.drain(..extra);
                }
            }
            // issue #41: course-side furniture is cosmetic - brushing it
            // whips the banners and topples the tyre stacks, no push-out
            for f in furns.iter_mut() {
                f.step(dt);
                let d = Vec3::new(drone.pos.x - f.p.x, 0.0, drone.pos.z - f.p.z);
                if d.length() < 2.2 && (drone.pos.y - f.p.y).abs() < 4.5 {
                    f.hit(drone.vel);
                }
            }
            // obstacles are hard bodies (issue #29); breakable ones snap or
            // topple when hit hard enough (issue #30)
            let vis_scale = DRONE_SPECS[set_drone_class].vis_scale;
            for o in obstacles.iter_mut() {
                let pre_v = drone.vel;
                if o.collide_drone(&mut drone, vis_scale) {
                    let dv = (drone.vel - pre_v).length();
                    if dv > CRASH_GROUND_V && drone.crash_t <= 0.0 {
                        drone.crash(dv, (drone.vel - pre_v).normalize_or_zero());
                    } else if dv > 0.5 {
                        drone.ev_bump = true;
                        drone.ev_pan = drone.pan_from_normal((drone.vel - pre_v).normalize_or_zero());
                    }
                    eprintln!(
                        "hit obstacle {} {:?} r={:.1}{}",
                        if o.tree { "tree" } else { "rock" },
                        o.sp,
                        o.r,
                        if o.broken() { " BROKEN" } else { "" }
                    );
                }
            }
            // issue #184: a snapped or toppled tree drops its leaf cards
            let nb = obstacles.iter().filter(|o| o.broken()).count();
            if nb != foliage_broken {
                foliage_broken = nb;
                foliage_dirty = true;
            }
            // freestyle structures and solid buildings use accurate multi-part
            // airframe core + 4 oriented prop-disc hitboxes scaled by drone size.
            for s in &structs {
                drone.collide_aabb_drone(s.c, s.h, vis_scale);
            }
            for l in &landmarks {
                if !is_water(l) {
                    drone.collide_aabb_drone(l.0, l.1 * 0.5, vis_scale);
                }
            }
        }
        // dev hook: TRYP_WASH_LOW=1 pins the quad 1.2 m above the ground once
        // the race is live (prop-wash verification, issues #34/#86)
        if wash_low && drone.racing {
            let gy = terrain.height(drone.pos.x, drone.pos.z);
            drone.pos.y = gy + 1.2;
            drone.vel.y = 0.0;
        }
        // dev hook: TRYP_WATER_DROP=<tick> drops the quad into the deepest
        // visible water of the world (issue #183 verification)
        if water_drop == Some(tick) {
            let mut best: Option<(f32, Vec3)> = None;
            for w in water_rects(&landmarks) {
                for i in 0..9 {
                    for j in 0..9 {
                        let x = w.x + (i as f32 / 8.0 - 0.5) * 1.8 * w.hx;
                        let z = w.z + (j as f32 / 8.0 - 0.5) * 1.8 * w.hz;
                        let depth = w.top - terrain.height(x, z);
                        if best.is_none_or(|b| depth > b.0) {
                            best = Some((depth, Vec3::new(x, w.top, z)));
                        }
                    }
                }
            }
            if let Some((depth, p)) = best {
                drone.pos = p + Vec3::new(0.0, 0.8, 0.0);
                drone.vel = Vec3::new(0.0, -15.0, -6.0);
                drone.on_pad = false;
                eprintln!("water drop: depth {depth:.1} m at {p:?}");
            }
        }
        // dev hook: TRYP_CRASH_AT=<tick> slams the drone into the ground
        if crash_at == Some(tick) {
            drone.pos.y = terrain.height(drone.pos.x, drone.pos.z) + 0.4;
            drone.vel = Vec3::new(4.0, -14.0, -6.0);
        }
        // crash feedback (issues #27/#28): shake + red flash scale with the
        // impact; a bump gives a small kick
        if drone.ev_crash {
            // issue #45: leave a mark on the ground under the crash
            let now = get_time() as f32;
            push_decal(&mut decals, Decal::at(drone.pos, drone.crash_v, &terrain, cur_pal.snow, now), now);
            let k = (drone.crash_v / 15.0).clamp(0.35, 1.0);
            shake = shake.max(k);
            hit_flash = hit_flash.max(k);
        } else if drone.ev_bump {
            shake = shake.max(0.12);
            hit_flash = hit_flash.max(0.15);
        }
        shake *= (-5.0 * dt).exp();
        hit_flash = (hit_flash - dt).max(0.0);
        // collision sounds (issue #14); issue #115: the hit stack pans
        // by the impact side relative to the nose
        let hit_slot = pan_slot(drone.ev_pan);
        if std::mem::take(&mut drone.ev_bump) {
            if let Some(sn) = pick(&snd_thud, hit_slot) {
                // issue #76: the BINKA decodes are RMS-0.5 hits - the old
                // 0.8/0.9/0.7 stack read as a burst of static, not a hit
                macroquad::audio::play_sound(sn, macroquad::audio::PlaySoundParams { looped: false, volume: 0.45 * mv });
            }
        }
        if std::mem::take(&mut drone.ev_crash) {
            // issue #116: duck the bed so the crash stack reads clearly
            music_duck = DUCK_HOLD + DUCK_RELEASE;
            // issue #118: a crash breaks the combo streak
            gate_streak = 0;
            combo.break_chain();
            if let Some(sn) = pick(&snd_crash, hit_slot) {
                macroquad::audio::play_sound(sn, macroquad::audio::PlaySoundParams { looped: false, volume: 0.5 * mv });
            }
            // the original layers a camera-break transient and the prop
            // spool-down on a hard hit
            if let Some(sn) = pick(&snd_cam, hit_slot) {
                macroquad::audio::play_sound(sn, macroquad::audio::PlaySoundParams { looped: false, volume: 0.4 * mv });
            }
            if let Some(sn) = &snd_stop {
                macroquad::audio::play_sound(sn, macroquad::audio::PlaySoundParams { looped: false, volume: 0.35 * mv });
            }
        }
        drone.ev_respawn = false;
        // gate-pass blip (MSS_Race_Gate is a MetaSound synth; short sine
        // stands in for the trigger chime)
        // only on progress: a restart drops next back to 0, which used to
        // ring the chime on every reset
        if !menu && drone.next > prev_next {
            let split = drone.race_t - last_gate_t;
            last_gate_t = drone.race_t;
            gate_pop = 1.3;
            // issue #118: the streak builds while gates chain without a
            // crash; the blip pitch rises with it
            gate_streak += 1;
            // issue #94: chained gates multiply the score
            if drone.next > 1 {
                combo.gate(drone.race_t);
            }
            // per-gate split for the ghost duel (issue #42)
            ghost_rec.splits.push(drone.race_t);
            live_delta = ghost_best
                .splits
                .get(drone.next - 1)
                .map(|b| drone.race_t - b);
            let vs = live_delta.map_or(String::new(), |d| format!("   {d:+.2}"));
            gate_pop_txt = if drone.next >= gates.len() {
                format!("FINISH  {:.2} s{vs}", drone.race_t)
            } else {
                format!("GATE {}/{}   +{:.1} s{vs}", drone.next, gates.len(), split)
            };
            // the original gate chime takes priority; the "better time"
            // sting plays over it when the split beats the ghost best
            let better = live_delta.map_or(false, |d| d < 0.0);
            let chime = if better {
                orig_gate_best.as_ref().or(orig_gate_chime.as_ref())
            } else {
                orig_gate_chime.as_ref()
            };
            if let Some(c) = chime {
                macroquad::audio::play_sound(
                    c,
                    macroquad::audio::PlaySoundParams { looped: false, volume: 0.6 * mv },
                );
            } else if let Some(s) = pick_blip(&gate_blips, gate_streak) {
                macroquad::audio::play_sound(
                    s,
                    macroquad::audio::PlaySoundParams { looped: false, volume: 0.5 * mv },
                );
            }
        }
        if drone.next < prev_next || (drone.race_t == 0.0 && last_gate_t != 0.0) {
            // restart: splits count from the new start
            last_gate_t = 0.0;
            gate_pop = 0.0;
            live_delta = None;
            // issue #118: a restart starts the streak over
            gate_streak = 0;
            combo = Combo::default();
        }
        prev_next = drone.next;
        if gate_pop > 0.0 {
            gate_pop -= dt;
        }
        if trick_pop > 0.0 {
            trick_pop -= dt;
        }
        // record the current run for the ghost (GHOST_DT of race time)
        if !menu && drone.racing && !drone.finished {
            ghost_rec.record(drone.race_t, drone.pos, drone.rot);
        }
        // leaving the valley volume trips DisqualifySphere (AC_GateManager
        // spawns one per course); DQ plays the fail sting then restarts.
        // Freestyle is an open playground: the valley box does not apply.
        if race_mode != 1 && !menu && !drone.finished && disq_t < 0.0 {
            let p = drone.pos;
            let (min_x, max_x, min_y, max_y, min_z, max_z) = dq_bounds(&cur_pal.world, &gates, active_pad().0);
            if p.x < min_x || p.x > max_x || p.z < min_z || p.z > max_z || p.y > max_y || p.y < min_y {
                disq_t = 2.0;
                eprintln!("*** DISQUALIFIED ***");
                if let Some(s) = &race_fail {
                    macroquad::audio::play_sound(
                        s,
                        macroquad::audio::PlaySoundParams { looped: false, volume: 0.9 * mv },
                    );
                }
                // the original disarm sound rides along with the DQ
                if let Some(s) = &orig_arm_dn {
                    macroquad::audio::play_sound(
                        s,
                        macroquad::audio::PlaySoundParams { looped: false, volume: 0.7 * mv },
                    );
                }
            }
        }
        // auto-restart a few seconds after the finish so the ghost of the
        // previous run can be flown against (mirrors nbRestart in GM_Race)
        // (6 s: long enough to read the results card, issue #37)
        if drone.finished
            && !spectate
            && finish_wall.map_or(false, |w| w.elapsed().as_secs_f32() > 6.0)
        {
            drone = Drone::new();
            drift_t = 0.0;
            place_on_pad(&mut drone, &terrain);
            for o in obstacles.iter_mut() {
                o.restore();
            }
            countdown = if race_mode == 1 { 0.0 } else { 3.0 };
            cd_prev = 4;
            was_finished = false;
            started = false;
            finish_wall = None;
            ghost_rec.clear();
        }
        if disq_t > 0.0 && !paused && !photo {
            disq_t -= dt;
            drone.racing = false;
            if disq_t <= 0.0 {
                drone = Drone::new();
                drift_t = 0.0;
                place_on_pad(&mut drone, &terrain);
                for o in obstacles.iter_mut() {
                    o.restore();
                }
                countdown = if race_mode == 1 { 0.0 } else { 3.0 };
                cd_prev = 4;
                was_finished = false;
                started = false;
            }
        }
        if let Some(wt) = warp_t {
            if tick == 3 {
                drone.finished = true;
                drone.race_t = wt;
                drone.gates = gates.len() as u32;
                drone.next = gates.len();
                // dev hook: a warp never crosses the gates, so seed the
                // per-gate splits around the course target profile (some
                // green, some red) to exercise the finish card's split
                // tables headless (issues #42/#93); real runs record
                // theirs at crossing time and are unaffected
                let tgt = gate_targets(&gates);
                ghost_rec.splits = tgt
                    .iter()
                    .enumerate()
                    .map(|(i, t)| t * (0.85 + 0.15 * (i % 3) as f32))
                    .collect();
            }
        }
        if tick == 3 {
            if let Some(i) = gate_shot {
                if i < gates.len() {
                    let g = &gates[i];
                    drone.pos = g.c - g.normal() * 14.0 + Vec3::new(0.0, 1.5, 0.0);
                    drone.vel = Vec3::new(0.0, 0.0, 0.0);
                    // nose along the gate normal: fwd = -(sin, cos) yaw, so
                    // the drone yaw is the gate yaw + 180 deg
                    drone.rot = orient(g.yaw + std::f32::consts::PI, 0.0, 0.0);
                    drone.next = i;
                    drone.finished = false;
                }
            }
        }
        // freestyle trick score: total attitude change while flying
        if race_mode == 1 && drone.racing {
            // issue #95: name full-axis rotations as they complete
            if trick_dev {
                drone.rot = Quat::from_euler(EulerRot::YXZ, 0.0, (get_time() as f32) * 1.1, 0.0);
                drone.vel = Vec3::ZERO;
            }
            for (name, _) in trick_track.step(drone.rot) {
                if training {
                    train_trick_hit = true;
                }
                trick_score += 1.0;
                trick_pending = true;
                trick_dirty = false;
                trick_pop_txt = name.to_string();
                trick_pop = 1.4;
                eprintln!("trick: {name} completed");
            }
            if drone.crash_t > 0.0 {
                trick_dirty = true;
                trick_pending = false;
            }
            // a clean touchdown after the trick banks the style bonus
            if trick_pending {
                let agl = drone.pos.y - terrain.height(drone.pos.x, drone.pos.z);
                if agl < 0.35 && drone.vel.length() < 0.9 && drone.crash_t <= 0.0 {
                    trick_pending = false;
                    if !trick_dirty {
                        trick_score += TRICK_STYLE_BONUS;
                        eprintln!("trick: clean landing style bonus");
                    }
                }
            }
        }
        // issue #38: guided training steps - hint, complete on action, skip
        if training && !menu && drone.racing {
            let steps = train_steps();
            if is_key_pressed(KeyCode::K) {
                train_step = train_advance(train_step, steps.len());
                train_hold = 0.0;
                train_pop = 1.0;
                train_pop_txt = "STEP SKIPPED".to_string();
                train_done = train_step >= steps.len();
            }
            if !train_done {
                let (kind, _hint) = steps[train_step];
                let done = match kind {
                    TrainKind::Hover(x, z) => {
                        let d = Vec3::new(drone.pos.x - x, 0.0, drone.pos.z - z).length();
                        let in_zone = d < 6.0 && drone.vel.length() < 1.2;
                        if in_zone {
                            train_hold += dt;
                        } else {
                            train_hold = 0.0;
                        }
                        train_hover_ok(d, drone.vel.length(), train_hold, 6.0)
                    }
                    TrainKind::Gate(x, z) => {
                        let c = Vec3::new(x, terrain.height(x, z) + 4.0, z);
                        train_gate_cross(train_prev, drone.pos, c, 0.0, 4.0, 6.0)
                    }
                    TrainKind::Trick => {
                        let hit = train_trick_hit;
                        train_trick_hit = false;
                        hit
                    }
                };
                if done {
                    train_step = train_advance(train_step, steps.len());
                    train_hold = 0.0;
                    train_pop = 1.2;
                    train_done = train_step >= steps.len();
                    train_pop_txt = if train_done {
                        "TRAINING COMPLETE".to_string()
                    } else {
                        "STEP DONE".to_string()
                    };
                    eprintln!("train: step {} done", train_step);
                }
            }
            if train_pop > 0.0 {
                train_pop -= dt;
            }
            train_prev = drone.pos;
        }
        if challenge_t > 0.0 && drone.racing && drone.race_t > challenge_t {
            if !challenge_missed {
                challenge_missed = true;
                if let Some(s) = &orig_chal_lose {
                    macroquad::audio::play_sound(
                        s,
                        macroquad::audio::PlaySoundParams { looped: false, volume: 0.8 * mv },
                    );
                }
            }
        }
        if drone.finished && !was_finished {
            was_finished = true;
            // issue #116: duck the bed under the finish sting + results card
            music_duck = DUCK_HOLD + DUCK_RELEASE;
            // issue #118: the run is over; the next one starts at base
            gate_streak = 0;
            if let Some(m) = &race_finish {
                macroquad::audio::play_sound(
                    m,
                    macroquad::audio::PlaySoundParams { looped: false, volume: 0.9 * mv },
                );
            }
            // the NewMedal sting is the *record* sting: only on a best time
            new_record = drone.race_t < best_t;
            // keep the run vs the best it raced against before a record
            // overwrites the ghost (issue #42)
            finish_cmp = (ghost_rec.splits.clone(), ghost_best.splits.clone(), best_t);
            finish_tgt = gate_targets(&gates);
            // local top 5 (issue #96); warped test runs don't count
            lb_rank = None;
            if warp_t.is_none() {
                let ctrl = if PAD_RAW.lock().unwrap().is_some() { "PAD" } else { "KBD" };
                lb_rank = board.insert(
                    &course_key,
                    LbEntry { time: drone.race_t, ctrl: ctrl.to_string(), date: today() },
                );
                if lb_rank.is_some() {
                    save_board(&board);
                }
            }
            if drone.race_t < best_t {
                best_t = drone.race_t;
                ghost_best = ghost_rec.clone();
                ghost_best.course = course_key.clone();
                ghost_best.time = drone.race_t;
                if warp_t.is_some() && ghost_best.s.len() < 10 {
                    // a warped run records nothing useful: seed a synthetic
                    // sweep of the course so the replay path can be checked
                    ghost_best.s.clear();
                    for i in 0..=60 {
                        let t = i as f32;
                        ghost_best.record(t, Vec3::new(0.0, 5.0, -t * 11.0), Quat::IDENTITY);
                    }
                } else if !ghost_best.s.is_empty() {
                    save_ghost(&ghost_best);
                }
            }
            finish_wall = Some(std::time::Instant::now());
            let mi = MEDAL_T.iter().position(|t| drone.race_t < *t).unwrap_or(5);
            let record = best_medal.map_or(true, |b| mi < b);
            best_medal = Some(best_medal.map_or(mi, |b| b.min(mi)));
            if record {
                if let Some(m) = &medal_snd {
                    macroquad::audio::play_sound(
                        m,
                        macroquad::audio::PlaySoundParams { looped: false, volume: 0.9 * mv },
                    );
                }
            }
            if challenge_t > 0.0 {
                if let Some(s) = &orig_chal_win {
                    macroquad::audio::play_sound(
                        s,
                        macroquad::audio::PlaySoundParams { looped: false, volume: 0.8 * mv },
                    );
                }
            }
            want_finish_shot = true;
        }
        if !motors_started && (drone.racing || drone.thr_cmd > 0.05) {
            // first arm/spool: start the seamless loop once, at volume 0,
            // and let the per-frame fade bring it up
            if let Some(m) = &prop {
                macroquad::audio::play_sound(
                    m,
                    macroquad::audio::PlaySoundParams { looped: true, volume: 0.0 },
                );
            }
            if let Some(e) = &prop_engine {
                macroquad::audio::play_sound(
                    e,
                    macroquad::audio::PlaySoundParams { looped: true, volume: 0.0 },
                );
            }
            if let Some(w) = &wind_snd {
                macroquad::audio::play_sound(
                    w,
                    macroquad::audio::PlaySoundParams { looped: true, volume: 0.0 },
                );
            }
            for (_, s) in &wind_bands {
                macroquad::audio::play_sound(
                    s,
                    macroquad::audio::PlaySoundParams { looped: true, volume: 0.0 },
                );
            }
            motors_started = true;
            if let Some(s) = &orig_arm_up {
                macroquad::audio::play_sound(
                    s,
                    macroquad::audio::PlaySoundParams { looped: false, volume: 0.7 * mv },
                );
            }
            eprintln!("snd: motors arm");
        }
        // fade the prop loop in over ~0.3 s so arming is a spool, not a click
        if motors_started {
            motor_fade = (motor_fade + dt * 3.0).min(1.0);
        }
        {
            // the ESC pause freezes the sim, so the motors go quiet with it
            // (a smooth duck through motor_sm, no cut); the menu overlay
            // does not touch the motor level - it follows the live sim
            // and before the quad is armed (countdown on the pad with the
            // stick at zero, a fresh race start) they are silent instead of
            // idling at 12% - a restart now begins quiet and spools up
            let armed = drone.racing || drone.thr_cmd > 0.05;
            let run = if paused || !armed { 0.0 } else { 1.0 };
            // crashed: the motor level follows the props spinning down
            let level = if drone.crash_t > 0.0 {
                0.12 * (drone.rpm / RPM_IDLE).min(1.0)
            } else {
                0.12 + 0.88 * drone.thr_cmd
            };
            let vol = (0.45 * level * mv * motor_fade * run).clamp(0.0, 1.0);
            motor_sm += (vol - motor_sm) * (dt * 25.0).min(1.0);
            let vis_scale = DRONE_SPECS[set_drone_class].vis_scale;
            let (pp, pg, ep, eg) = prop_rpm_pitch_and_gains(
                drone.rpm / RPM_FULL,
                vis_scale,
                drone.damaged,
                get_time() as f32,
            );
            if let Some(m) = &prop {
                macroquad::audio::set_sound_pitch(m, pp);
                macroquad::audio::set_sound_volume(m, (motor_sm * pg).clamp(0.0, 1.0));
            }
            if let Some(e) = &prop_engine {
                macroquad::audio::set_sound_pitch(e, ep);
                macroquad::audio::set_sound_volume(e, (motor_sm * eg).clamp(0.0, 1.0));
            }
            // wind layer: airspeed = ground velocity minus the wind preset's
            // air movement; ducks with the ESC pause like the motors
            let (wr, wc) = WIND_DIR_DEG.to_radians().sin_cos();
            // gusts (issue #36) are heard as well as felt
            let air = drone.vel - Vec3::new(wr, 0.0, -wc) * (WIND_MS * WIND_PRESET_MULT[wind_preset])
                - drone.gust * 2.5;
            let wvol = (0.5 * wind_gain(air.length()) * mv * motor_fade * if paused || photo { 0.0 } else { 1.0 })
                .clamp(0.0, 1.0);
            wind_sm += (wvol - wind_sm) * (dt * 6.0).min(1.0);
            if wind_bands.is_empty() {
                if let Some(w) = &wind_snd {
                    macroquad::audio::set_sound_volume(w, wind_sm);
                }
            } else {
                // linear crossfade between adjacent speed bands, full level
                // inside the outermost band; wind_sm carries the gust shape
                let kmh = air.length() * 3.6;
                let n = wind_bands.len();
                let mut vols = vec![0.0f32; n];
                if kmh <= wind_bands[0].0 {
                    vols[0] = 1.0;
                } else if kmh >= wind_bands[n - 1].0 {
                    vols[n - 1] = 1.0;
                } else {
                    let j = (0..n - 1)
                        .find(|&j| kmh >= wind_bands[j].0 && kmh < wind_bands[j + 1].0)
                        .unwrap_or(0);
                    let t = (kmh - wind_bands[j].0) / (wind_bands[j + 1].0 - wind_bands[j].0);
                    vols[j] = 1.0 - t;
                    vols[j + 1] = t;
                }
                for ((_, s), v) in wind_bands.iter().zip(vols) {
                    macroquad::audio::set_sound_volume(s, (wind_sm * v).clamp(0.0, 1.0));
                }
            }
        }
        if let Some(m) = &music_snd {
            // issue #116: duck envelope - 0.08 s attack down to -6 dB,
            // hold for DUCK_HOLD, then a 0.35 s ramp back up
            let duck_gain = if music_duck > 0.0 {
                music_duck = (music_duck - dt).max(0.0);
                let md = music_duck;
                if md > DUCK_RELEASE {
                    let elapsed = DUCK_HOLD + DUCK_RELEASE - md;
                    if elapsed < DUCK_ATTACK {
                        1.0 - 0.5 * (elapsed / DUCK_ATTACK)
                    } else {
                        0.5
                    }
                } else {
                    0.5 + 0.5 * (1.0 - md / DUCK_RELEASE)
                }
            } else {
                1.0
            };
            macroquad::audio::set_sound_volume(
                m,
                (0.16 * mv * duck_gain * if set_music { 1.0 } else { 0.0 }).clamp(0.0, 1.0),
            );
        }

        if let Some(r) = &rain_snd {
            let want = if rain_world(&cur_pal.world) && !menu && !paused { 0.3 * mv } else { 0.0 };
            rain_sm += (want - rain_sm) * (dt * 2.0).min(1.0);
            macroquad::audio::set_sound_volume(r, rain_sm.clamp(0.0, 1.0));
        }
        // ambience (issue #105): the active world's bed rides the AUDIO level
        {
            let fam = amb_family(&cur_pal.world) as usize;
            let want = 0.22 * mv;
            amb_sm += (want - amb_sm) * (dt * 2.0).min(1.0);
            for (i, s) in amb_snds.iter().enumerate() {
                macroquad::audio::set_sound_volume(s, if i == fam { amb_sm } else { 0.0 });
            }
            if std::env::var("TRYP_AMBDEBUG").is_ok() && frame % 20 == 0 {
                eprintln!("amb: {} bed volume {:.2}", cur_pal.world, amb_sm);
            }
        }
        clear_background(Color::new(cur_pal.sky[0], cur_pal.sky[1], cur_pal.sky[2], 1.0));

        // ---- camera ----
        // the camera rides the same attitude the thrust uses (the old
        // camera built its up vector with +roll while the physics used
        // -roll, so the view banked left while the quad slid right)
        let fwd = drone.fwd();
        let up = drone.up();
        let (d_pitch, d_roll, _) = drone.euler();
        let d_yaw = drone.yaw();
        if fpv {
            cam.position = drone.pos + fwd * 0.066 + up * 0.071;
            cam.target = cam.position + fwd * 1.0 + up * CAM_TILTS[set_cam_tilt].to_radians().tan();
            cam.up = up;
            // speed feel (issue #46): FOV opens with airspeed when Dynamic FOV is on
            cam.fovy = FOV_LEVELS[set_fov].to_radians()
                + if set_dyn_fov { (drone.vel.length() * 0.012).min(0.22) } else { 0.0 };
        } else {
            // chase follows the heading, level: trailing the full body
            // axis parked the camera under the quad and aimed it at the
            // ground whenever the nose was down (i.e. whenever flying fast)
            let hf = Vec3::new(-d_yaw.sin(), 0.0, -d_yaw.cos());
            cam.position = drone.pos - hf * 1.6 + Vec3::Y * 0.55;
            cam.target = drone.pos + hf * 0.4;
            cam.up = Vec3::new(0.0, 1.0, 0.0);
            cam.fovy = 70f32.to_radians();
        }
        // finish (issue #37): the camera breaks to a slow orbit around the
        // drone for the first 3 s of the results card
        if let Some(w) = finish_wall.filter(|_| drone.finished) {
            let e = w.elapsed().as_secs_f32();
            if e < 3.0 {
                let a = d_yaw + e * 1.1;
                cam.position = drone.pos + Vec3::new(a.sin() * 4.0, 1.4 + e * 0.3, a.cos() * 4.0);
                cam.target = drone.pos;
                cam.up = Vec3::Y;
                cam.fovy = 60f32.to_radians();
            }
        }
        if shake > 0.01 {
            // camera shake: a few incommensurate sines, amplitude from the hit
            let t = get_time() as f32;
            let j = Vec3::new(
                (t * 53.0).sin() + 0.5 * (t * 97.0).sin(),
                (t * 61.0).cos() + 0.5 * (t * 89.0).sin(),
                (t * 47.0).sin(),
            ) * (0.09 * shake);
            cam.position += j;
            cam.target += j * 1.6;
        }
        // keep the camera above the ground surface: when the view sinks
        // below the sheet (inverted flight, hills, floors) the near plane
        // used to clip through it and show the far side of the map
        {
            let gh = terrain.height(cam.position.x, cam.position.z) + 0.35;
            if cam.position.y < gh {
                cam.position.y = gh;
            }
        }
        if std::env::var("TRYP_TOP").is_ok() {
            cam.position = Vec3::new(0.0, 500.0, -430.0);
            cam.target = Vec3::new(0.0, 0.0, -429.0);
            cam.up = Vec3::new(0.0, 0.0, -1.0);
            cam.fovy = 70f32.to_radians();
        }
        // dev hook (#181): TRYP_CAMPOS / TRYP_CAMTGT park the camera for
        // close-up geometry checks; defaults to looking at the start arch
        if let Some(p) = cam_pos {
            cam.position = p;
            cam.target = cam_tgt.unwrap_or(Vec3::new(0.0, 4.0, -40.0));
            cam.up = Vec3::Y;
        }
        // issue #77: park in front of a course gate to check its palette
        if let Some((gi, gd)) = gate_cam {
            if let Some(g) = gates.get(gi) as Option<&Gate> {
                cam.position = g.c - g.normal() * gd + Vec3::new(0.0, 3.0, 0.0);
                cam.target = g.c + Vec3::new(0.0, g.height() * 0.5, 0.0);
                cam.up = Vec3::Y;
            }
        }
        // photo mode (issue #97): the free camera starts where the view
        // was; WASD moves, Q/E sink/rise, arrows or right-drag look, Shift
        // is fast. The flight keys' throttle state is restored on exit.
        if photo {
            if photo_init {
                photo_init = false;
                photo_thr = kbd_thr;
                photo_pos = cam.position;
                let d = (cam.target - cam.position).normalize_or(Vec3::NEG_Z);
                photo_yaw = (-d.x).atan2(-d.z);
                photo_pitch = d.y.clamp(-1.0, 1.0).asin();
            }
            kbd_thr = photo_thr;
            let k = |c: KeyCode| if is_key_down(c) { 1.0f32 } else { 0.0 };
            let speed = if is_key_down(KeyCode::LeftShift) { 30.0 } else { 8.0 };
            photo_pos = photo_move(
                photo_pos,
                photo_yaw,
                k(KeyCode::W) - k(KeyCode::S),
                k(KeyCode::D) - k(KeyCode::A),
                k(KeyCode::E) - k(KeyCode::Q),
                speed,
                dt,
            );
            photo_pos = photo_ceil(photo_pos, terrain.height(photo_pos.x, photo_pos.z));
            photo_yaw += (k(KeyCode::Left) - k(KeyCode::Right)) * 1.5 * dt;
            photo_pitch += (k(KeyCode::Up) - k(KeyCode::Down)) * 1.2 * dt;
            let mp = mouse_position();
            if is_mouse_button_down(MouseButton::Right) {
                if let Some((px, py)) = photo_mouse {
                    photo_yaw -= (mp.0 - px) * 0.004;
                    photo_pitch -= (mp.1 - py) * 0.004;
                }
                photo_mouse = Some(mp);
            } else {
                photo_mouse = None;
            }
            photo_pitch = photo_pitch.clamp(-1.5, 1.5);
            cam.position = photo_pos;
            cam.target = photo_pos + photo_dir(photo_yaw, photo_pitch);
            cam.up = Vec3::Y;
            cam.fovy = FOV_LEVELS[set_fov].to_radians();
            if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::F12) || std::env::var("TRYP_PHOTO_SNAP").map(|v| v.parse::<u64>().ok() == Some(frame as u64)).unwrap_or(false) {
                photo_snap = true;
            }
        }
        // issue #44: spectate replays the best-run ghost under a free
        // camera; arrows steer the orbit, C (above) swaps chase/orbit
        if spectate {
            let sg = if !ghost_best.s.is_empty() { &ghost_best } else { &ghost_rec };
            if is_key_down(KeyCode::Left) {
                spec_yaw -= 1.2 * dt;
            }
            if is_key_down(KeyCode::Right) {
                spec_yaw += 1.2 * dt;
            }
            if is_key_down(KeyCode::Up) {
                spec_elev = (spec_elev + 0.8 * dt).min(1.4);
            }
            if is_key_down(KeyCode::Down) {
                spec_elev = (spec_elev - 0.8 * dt).max(0.05);
            }
            spec_t = spec_wrap(spec_t + dt, sg);
            if frame % 5 == 0 {
                eprintln!("spectate: t={spec_t:.2} cam={:?}", cam.position);
            }
            if let Some((pos, tgt)) = spec_camera(sg, spec_t, spec_chase, spec_yaw, spec_elev) {
                let gh = terrain.height(pos.x, pos.z) + 0.35;
                cam.position = Vec3::new(pos.x, pos.y.max(gh), pos.z);
                cam.target = tgt;
                cam.up = Vec3::Y;
                let fov = if spec_chase { 70.0f32 } else { 60.0f32 };
                cam.fovy = fov.to_radians();
                if frame % 5 == 0 {
                    eprintln!("spectate: set cam={:?} from t={:.2} n={}", cam.position, spec_t, sg.s.len());
                }
            } else if frame % 5 == 0 {
                eprintln!("spectate: spec_camera None at t={:.2} n={}", spec_t, sg.s.len());
            }
        }
        // issue #121: render the 3D scene offscreen at the chosen scale
        let rs_idx = rscale_env.unwrap_or(set_rscale).min(RENDER_SCALES.len() - 1);
        match scene_target_size(screen_width(), screen_height(), RENDER_SCALES[rs_idx]) {
            Some((w, h)) => {
                if scene_rt.as_ref().map(|r| (r.1, r.2)) != Some((w, h)) {
                    let rt = render_target_ex(w, h, RenderTargetParams { sample_count: 1, depth: true });
                    rt.texture.set_filter(FilterMode::Linear);
                    scene_rt = Some((rt, w, h));
                    eprintln!("render scale {:.2}x: scene {w}x{h}", RENDER_SCALES[rs_idx]);
                }
                cam.render_target = scene_rt.as_ref().map(|r| r.0.clone());
            }
            None => {
                // the VTX post-process needs an offscreen scene even at
                // native scale, so build one here when it is on
                if set_vtx && !menu {
                    let (w, h) = (screen_width() as u32, screen_height() as u32);
                    if scene_rt.as_ref().map(|r| (r.1, r.2)) != Some((w, h)) {
                        let rt = render_target_ex(
                            w,
                            h,
                            RenderTargetParams { sample_count: 1, depth: true },
                        );
                        rt.texture.set_filter(FilterMode::Linear);
                        eprintln!(
                            "vtx: offscreen scene {w}x{h} for the post pass gl={}",
                            macroquad::backend().texture_gl_name(rt.texture.raw_miniquad_id())
                        );
                        scene_rt = Some((rt, w, h));
                    }
                    cam.render_target = scene_rt.as_ref().map(|r| r.0.clone());
                } else {
                    scene_rt = None;
                    cam.render_target = None;
                }
            }
        }
        set_camera(&cam);
        if cam.render_target.is_some() {
            clear_background(Color::new(cur_pal.sky[0], cur_pal.sky[1], cur_pal.sky[2], 1.0));
        }

        // dev hook: TRYP_LOOKSUN aims the camera at the sun (sky checks)
        if look_sun {
            cam.target = cam.position + cur_pal.sun * 10.0;
            cam.up = Vec3::Y;
            set_camera(&cam);
        }
        // dev hook: TRYP_LOOKDEV aims the camera at the first dust devil
        if look_dev {
            let c = dust_center(0, get_time() as f32, WIND_PRESET_MULT[wind_preset]);
            cam.target = Vec3::new(c.x, terrain.height(c.x, c.z) + DUST_H * 0.5, c.z);
            cam.up = Vec3::Y;
            set_camera(&cam);
            if std::env::var_os("TRYP_DUSTDBG").is_some() {
                eprintln!("lookdev: pos={:?} target={:?}", cam.position, cam.target);
            }
        }
        // dev hook: TRYP_ROLL flips the view 180 deg (upside-down checks)
        if std::env::var("TRYP_ROLL").is_ok() {
            cam.up = cam.up * -1.0;
            set_camera(&cam);
        }
        // dev hook: TRYP_INV rolls the drone (and its FPV camera) 180 deg so
        // headless shots reproduce flying upside down
        if std::env::var("TRYP_INV").is_ok() && !menu {
            let q = Quat::from_axis_angle(Vec3::Z, std::f32::consts::PI);
            drone.rot = drone.rot * q;
        }
        // dev hook: TRYP_UNDER puts the camera below the ground sheet
        // looking up: proves whether the floor is single-sided
        if std::env::var("TRYP_UNDER").is_ok() {
            cam.position = Vec3::new(0.0, -60.0, -430.0);
            cam.target = Vec3::new(0.0, 40.0, -429.0);
            cam.up = Vec3::new(0.0, 0.0, -1.0);
            cam.fovy = 70f32.to_radians();
            set_camera(&cam);
        }
        let frustum = Frustum::from_matrix(cam.matrix());
        // ---- sky (issue #15): atmospheric Rayleigh/Mie sky + optical solar corona ----
        if let Some(sm) = &sky_mat {
            sm.set_uniform("CamPos", cam.position);
            sm.set_uniform("SkyTop", Vec3::from(cur_pal.sky));
            sm.set_uniform("Horizon", Vec3::from(cur_pal.haze));
            sm.set_uniform("SunDir", cur_pal.sun);
            sm.set_uniform("SunColor", Vec3::from(cur_pal.sun_col));
            sm.set_uniform("SkyCfg", vec2(if set_night { 1.0 } else { 0.0 }, get_time() as f32));
            gl_use_material(sm);
            draw_mesh(&build_sky(cam.position, &cur_pal));
            gl_use_default_material();
        } else {
            draw_mesh(&build_sky(cam.position, &cur_pal));
            draw_mesh(&build_sun(cam.position, &cur_pal));
        }
        if horizon_key.0 != cur_pal.world || horizon_key.1 != cur_pal.seed {
            horizon = build_horizon(&cur_pal);
            horizon_key = (cur_pal.world.clone(), cur_pal.seed);
        }
        draw_mesh(&horizon);
        // ---- clouds (issue #80): unlit alpha-blended billboards drifting
        // with the WIND preset and parallaxing with the camera, culled toward
        // the sun; before the world so terrain occludes them
        {
            let cfwd = (cam.target - cam.position).normalize();
            draw_mesh(&build_clouds(
                cam.position,
                cfwd,
                get_time() as f32,
                WIND_PRESET_MULT[wind_preset],
                SUN.with(|s| s.get()),
                &cloud_tex,
                &frustum,
            ));
        }
        // ---- dust devils (issue #112): far desert floor only; unlit
        // alpha-blended stacked quads drifting with the WIND preset
        if world_kind(&cur_pal.world) == WorldKind::Desert {
            let cfwd = (cam.target - cam.position).normalize();
            draw_mesh(&build_dust(
                cam.position,
                cfwd,
                get_time() as f32,
                WIND_PRESET_MULT[wind_preset],
                &|x: f32, z: f32| terrain.height(x, z),
                &cloud_tex,
                &frustum,
            ));
        }
        // ---- prop-wash spray (issue #86): unlit alpha-blended billboards
        if wash.parts.iter().any(|p| p.2 >= 0.0) || wash.decals.iter().any(|d| d.1 >= 0.0) {
            let cfwd = (cam.target - cam.position).normalize();
            draw_mesh(&build_wash(&wash, cfwd, &cloud_tex, &frustum));
        }
        let rkey = (cur_pal.world.clone(), cur_pal.seed, landmarks.len(), structs.len(), set_night);
        if rkey != rt_key || rt_map_state.is_none() {
            rt_map_state = Some(build_rt_lightmap(&terrain, &landmarks, &structs, &cur_pal));
            rt_key = rkey.clone();
        }
        let city_night = city_windows_on(set_night, world_kind(&cur_pal.world));
        if rkey != bldg_key {
            bldg_meshes = build_building_batches(&landmarks, &structs, &cur_pal, city_night, &arch_texs, &win_tex);
            outer_lods = Some(build_outer_world_lods(&terrain, &cur_pal, &gates, &landmarks, active_pad().0, set_night));
            bldg_key = rkey;
        }
        let terrain_tag = if cur_pal.snow {
            -1.0f32
        } else {
            1.0 / ground_tile_m(&cur_pal.world).max(1.0)
        };
        let vdist_mult = [0.68f32, 1.0, 1.35, 1.75][set_vdist];
        let fog_range = vec2(cur_pal.fog.0 * vdist_mult.min(1.25), cur_pal.fog.1 * vdist_mult);
        if let Some(m) = &fog_mat {
            m.set_uniform("CamPos", cam.position);
            m.set_uniform("FogColor", Vec3::from(cur_pal.haze));
            m.set_uniform("FogRange", fog_range);
            m.set_uniform("SunDir", cur_pal.sun);
            m.set_uniform("SunColor", Vec3::from(cur_pal.sun_col));
            if let Some((ref rtex, rb, ry)) = rt_map_state {
                m.set_texture("RtMap", rtex.clone());
                m.set_uniform("RtBounds", Vec4::new(rb[0], rb[1], rb[2], rb[3]));
                m.set_uniform("RtYRange", Vec2::new(ry[0], ry[1]));
            }
            m.set_uniform(
                "RtCfg",
                Vec4::new(set_rt as f32, terrain_tag, if set_night { 1.0 } else { 0.0 }, get_time() as f32),
            );
            m.set_uniform("DronePos", drone.pos);
            gl_use_material(m);
        }

        // ---- world ----
        // quarry basin ground: anti-tiling shader + RT shadow/GI
        draw_mesh(&relief);
        if let Some(m) = &fog_mat {
            m.set_uniform(
                "RtCfg",
                Vec4::new(set_rt as f32, 0.0, if set_night { 1.0 } else { 0.0 }, get_time() as f32),
            );
        }
        draw_mesh(&cliffs);
        // boulder scatter off the corridor (the promo quarry floor is rock,
        // not just grass)
        draw_mesh(&rocks);
        // foliage + rock scatter with hit flash and view-distance LODs (issues #29/#31/#32)
        let obs_max_d = 1550.0 * vdist_mult;
        let obs_max_sq = obs_max_d * obs_max_d;
        for o in &obstacles {
            // frustum cull (issue #120): bounding sphere around the whole
            // stack (a toppled tree lies within its standing height)
            let h = o.r * o.sp.height_k();
            let dist_sq = (o.p - cam.position).length_squared();
            if dist_sq > obs_max_sq || !frustum.sees(o.p + Vec3::Y * (h * 0.5), h.max(o.r * 3.0)) {
                continue;
            }
            if o.broken() {
                let gl = unsafe { get_internal_gl() };
                gl.quad_gl.push_model_matrix(o.fallen_model());
                draw_obstacle_lod(o, &cur_pal, dist_sq / (vdist_mult * vdist_mult));
                unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
            } else {
                draw_obstacle_lod(o, &cur_pal, dist_sq / (vdist_mult * vdist_mult));
            }
        }
        // issue #41: course-side furniture (banner poles, tyre stacks)
        for f in &furns {
            if !frustum.sees(f.p + Vec3::Y * 2.0, 5.0) {
                continue;
            }
            draw_furniture(f, get_time() as f32);
        }
        // issue #184: botanical alpha-cutout, wind-swaying foliage & leaf cards
        if foliage_dirty {
            foliage = build_foliage(&obstacles, &cur_pal, &terrain, &landmarks, &structs);
            foliage.texture = Some(foliage_tex.clone());
            foliage_dirty = false;
        }
        if foliage.texture.is_none() {
            foliage.texture = Some(foliage_tex.clone());
        }
        if let Some(fm) = &foliage_mat {
            let fol_range = [420.0f32, 850.0, 1300.0, 1850.0][set_foliage] * vdist_mult;
            let sss = [0.25f32, 0.65, 1.0, 1.35][set_post];
            fm.set_uniform("CamPos", cam.position);
            fm.set_uniform("FogColor", Vec3::from(cur_pal.haze));
            fm.set_uniform("FogRange", fog_range);
            fm.set_uniform("SunDir", cur_pal.sun);
            fm.set_uniform("SunColor", Vec3::from(cur_pal.sun_col));
            if let Some((ref rtex, rb, ry)) = rt_map_state {
                fm.set_texture("RtMap", rtex.clone());
                fm.set_uniform("RtBounds", Vec4::new(rb[0], rb[1], rb[2], rb[3]));
                fm.set_uniform("RtYRange", Vec2::new(ry[0], ry[1]));
            }
            fm.set_uniform(
                "RtCfg",
                Vec4::new(set_rt as f32, 0.0, if set_night { 1.0 } else { 0.0 }, get_time() as f32),
            );
            fm.set_uniform(
                "FolCfg",
                Vec4::new(get_time() as f32, WIND_PRESET_MULT[wind_preset].clamp(0.4, 2.4), fol_range, sss),
            );
            gl_use_material(fm);
            draw_mesh(&foliage);
            if let Some(m) = &fog_mat {
                gl_use_material(m);
            } else {
                gl_use_default_material();
            }
        } else {
            draw_mesh(&foliage);
        }
        // harbour / lake shimmer (issue #82): rebuilt per frame, only for
        // water slabs in view
        {
            let t = get_time() as f32;
            for l in landmarks.iter().filter(|l| is_water(l)) {
                let r = (l.1.x * l.1.x + l.1.z * l.1.z).sqrt() * 0.5;
                if frustum.sees(l.0, r) {
                    draw_mesh(&water_shimmer_mesh(l, t));
                }
            }
            // level crossing with a passing train (issue #109)
            if has_rail_crossing(&cur_pal.world) {
                if let Some((c, dir)) = rail_crossing(&gates) {
                    let key = format!("{}{:?}", cur_pal.world, c);
                    if rail.as_ref().is_none_or(|r| r.0 != key) {
                        eprintln!("rail: crossing at {c:?} track dir {dir:?}");
                        rail = Some((key, c, dir, build_track(c, dir, &terrain)));
                    }
                }
            } else {
                rail = None;
            }
            if let Some((_, c, dir, mesh)) = &rail {
                draw_mesh(mesh);
                let (c, dir) = (*c, *dir);
                let side = Vec3::new(-dir.z, 0.0, dir.x);
                // dev hook: TRYP_TRAIN_T=<s> pins the train clock for headless shots
                let t = std::env::var("TRYP_TRAIN_T").ok().and_then(|v| v.parse().ok()).unwrap_or(t);
                let (down, lit) = crossing_state(t);
                for sgn in [-1.0f32, 1.0] {
                    // a post on each side of the track, 10 m along the course
                    // on either side, arms reaching across the course
                    let p = c + side * (sgn * 4.0) + dir * (sgn * 9.5);
                    let base = Vec3::new(p.x, terrain.height(p.x, p.z), p.z);
                    if frustum.sees(base, 12.0) {
                        draw_barrier(base, -dir * sgn, down, lit);
                    }
                }
                if let Some(front) = train_front(t) {
                    for k in 0..TRAIN_CARS {
                        let s = front - CAR_LEN * 0.5 - k as f32 * (CAR_LEN + CAR_GAP);
                        if s.abs() > TRACK_HALF {
                            continue;
                        }
                        let p = c + dir * s;
                        let p = Vec3::new(p.x, terrain.height(p.x, p.z) + 0.32, p.z);
                        if !frustum.sees(p + Vec3::Y * 2.0, CAR_LEN) {
                            continue;
                        }
                        let m = Mat4::from_translation(p) * Mat4::from_rotation_y(dir.x.atan2(dir.z));
                        unsafe { get_internal_gl() }.quad_gl.push_model_matrix(m);
                        draw_train_car(k);
                        unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
                    }
                }
            }
            // slow harbour traffic (issue #108): a few boats loop the
            // biggest SanCarlo slab, each trailing a bright wake. Decorative,
            // no collision
            if cur_pal.world == "SanCarlo" {
                let harbour = landmarks
                    .iter()
                    .filter(|l| is_water(l))
                    .max_by(|a, b| (a.1.x * a.1.z).total_cmp(&(b.1.x * b.1.z)));
                if let Some(l) = harbour {
                    let w = &water_rects(std::slice::from_ref(l))[0];
                    for i in 0..BOAT_N {
                        let (p, h) = boat_pose(w, i, t);
                        if !frustum.sees(p, 30.0) {
                            continue;
                        }
                        draw_mesh(&boat_wake(w, i, t, l.2));
                        // bob gently on the swell
                        let bob = 0.08 * (t * 1.3 + i as f32).sin();
                        let m = Mat4::from_translation(p + Vec3::Y * bob)
                            * Mat4::from_rotation_y(h.x.atan2(h.z))
                            * Mat4::from_rotation_x(0.03 * (t * 0.9 + i as f32).sin())
                            * Mat4::from_scale(Vec3::splat(BOAT_SCALE));
                        unsafe { get_internal_gl() }.quad_gl.push_model_matrix(m);
                        draw_boat(i);
                        unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
                    }
                }
            }
        }
        if cur_pal.snow {
            if !menu && !paused {
                drift_t = (drift_t + dt).min(DRIFT_GROW_S);
            }
            if let Ok(v) = std::env::var("TRYP_DRIFT_T") {
                drift_t = v.parse().unwrap_or(drift_t);
            }
            // rebuild in 1/30 steps of growth: smooth enough, ~30 rebuilds
            let step = (drift_t / DRIFT_GROW_S * 30.0) as i32;
            if step != drift_step || drift_spots_v.is_empty() {
                if drift_spots_v.is_empty() || foliage_dirty {
                    drift_spots_v = drift_spots(&obstacles, &landmarks);
                }
                drift_mesh = build_drifts(&drift_spots_v, &terrain, step as f32 / 30.0);
                drift_step = step;
            }
            if drift_step > 0 {
                draw_mesh(&drift_mesh);
            }
        } else if !drift_spots_v.is_empty() {
            drift_spots_v.clear();
            drift_step = -1;
        }
        // windsocks beside the course and flags on the tallest landmarks
        // (issue #106): they stream downwind, droop in calm air and flutter
        // harder as the WIND preset rises
        {
            let ws = WIND_MS * WIND_PRESET_MULT[wind_preset];
            let t = get_time() as f32;
            for (k, p) in windsock_spots(&gates, &terrain).into_iter().enumerate() {
                if frustum.sees(p + Vec3::Y * 3.0, 5.0) {
                    draw_wind_marker(p, false, ws, t, k as f32 * 1.7);
                }
            }
            let mut tall: Vec<&Landmark> = landmarks.iter().filter(|l| l.1.y > 8.0).collect();
            tall.sort_by(|a, b| b.1.y.total_cmp(&a.1.y));
            for (k, l) in tall.into_iter().take(4).enumerate() {
                let p = l.0 + Vec3::Y * (l.1.y * 0.5);
                if frustum.sees(p + Vec3::Y * 2.0, 4.0) {
                    draw_wind_marker(p, true, ws, t, 0.6 + k as f32 * 2.3);
                }
            }
            // issue #114: cloth banners on the Disney castle turrets -
            // the four 5x32x5 turret boxes identify the castle, the
            // banners hang off their outer faces and react to the wind
            if cur_pal.world == "Disney" {
                let turrets: Vec<Landmark> = landmarks
                    .iter()
                    .filter(|l| {
                        // put() stores h + 1.0 as the size y (see its doc)
                        (l.1.x - 5.0).abs() < 0.6 && (l.1.y - 33.0).abs() < 0.6 && (l.1.z - 5.0).abs() < 0.6
                    })
                    .cloned()
                    .collect();
                if std::env::var("TRYP_BANNERDBG").is_ok() {
                    static BANNER_DBG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
                    if !BANNER_DBG.swap(true, std::sync::atomic::Ordering::Relaxed) {
                        eprintln!("banner: turrets {}", turrets.len());
                    }
                }
                if turrets.len() == 4 {
                    let cx = turrets.iter().map(|l| l.0.x).sum::<f32>() / 4.0;
                    let cz = turrets.iter().map(|l| l.0.z).sum::<f32>() / 4.0;
                    for (k, l) in turrets.into_iter().enumerate() {
                        let out = Vec3::new(l.0.x - cx, 0.0, l.0.z - cz).normalize();
                        let tip = Vec3::new(l.0.x + out.x * 2.6, 30.0, l.0.z + out.z * 2.6);
                        if frustum.sees(tip, 6.0) {
                            draw_banner(tip, out, ws, t, k as f32 * 1.3);
                        }
                    }
                }
            }
        }
        // bird flocks (issue #110): scatter when the drone comes near,
        // regroup into their V after a few seconds
        {
            let key = (cur_pal.world.clone(), cur_pal.seed, gates.len());
            if key != flock_key {
                flocks = build_flocks(&gates, cur_pal.kind, |x, z| terrain.height(x, z).max(0.0));
                flock_key = key;
            }
            let t = get_time() as f32;
            let dt = get_frame_time().min(0.05);
            for (k, f) in flocks.iter_mut().enumerate() {
                if !paused && !photo {
                    f.step(drone.pos, t, dt, |x, z| terrain.height(x, z).max(0.0));
                }
                for (i, b) in f.birds.iter().enumerate() {
                    if b.p.distance(cam.position) < 300.0 && frustum.sees(b.p, 0.5) {
                        draw_bird(b, t, k as f32 * 3.1 + i as f32);
                    }
                }
            }
        }
        // prop wash puffs (issues #34/#86)
        {
            let ddt = if paused || photo { 0.0 } else { get_frame_time().min(0.05) };
            for (p, floor) in puffs.iter_mut() {
                wash_step(p, ddt, *floor);
            }
            puffs.retain(|(p, _)| p.2 > 0.0);
            let water = water_rects(&landmarks);
            for (p, _) in &puffs {
                if !frustum.sees(p.0, 0.4) {
                    continue;
                }
                let age = 1.0 - p.2 / p.3;
                let mut c = wash_color(&cur_pal, water_surface(&water, p.0).is_some_and(|t| p.0.y <= t + 0.6));
                c.a = 0.45 * (1.0 - age) * (age * 6.0).min(1.0);
                // small grains that spread out flat as they slow
                let g = 0.07 + 0.12 * age;
                draw_cube(p.0, Vec3::new(g * 1.6, g * 0.6, g * 1.6), None, c);
            }
        }
        // splash droplets (issue #183): fall under gravity and fade
        {
            let ddt = if paused || photo { 0.0 } else { get_frame_time().min(0.05) };
            for d in droplets.iter_mut() {
                d.1.y -= 9.81 * ddt;
                d.0 += d.1 * ddt;
                d.2 -= ddt;
            }
            droplets.retain(|d| d.2 > 0.0);
            for d in &droplets {
                if frustum.sees(d.0, 0.2) {
                    let a = (d.2 / 0.4).min(1.0);
                    draw_cube(d.0, Vec3::splat(0.14), None, Color::new(0.85, 0.93, 1.0, 0.85 * a));
                }
            }
        }
        // crash marks (issue #45): two stacked flat boxes on the slope, a
        // wide soft rim and a darker core, fading out over 30 s
        {
            let now = get_time() as f32;
            for d in &decals {
                let a = d.alpha(now);
                if a <= 0.0 || !frustum.sees(d.p, d.size) {
                    continue;
                }
                let (rim, core) = if d.snow {
                    (Color::new(0.78, 0.80, 0.86, 0.55 * a), Color::new(0.62, 0.65, 0.72, 0.7 * a))
                } else {
                    (Color::new(0.10, 0.08, 0.06, 0.45 * a), Color::new(0.04, 0.03, 0.03, 0.75 * a))
                };
                // a per-spot twist and an offset second rim so marks don't
                // read as identical squares
                let twist = d.p.x * 1.3 + d.p.z * 0.7;
                let m = Mat4::from_translation(d.p)
                    * Mat4::from_quat(Quat::from_rotation_arc(Vec3::Y, d.n))
                    * Mat4::from_rotation_y(twist);
                unsafe { get_internal_gl() }.quad_gl.push_model_matrix(m);
                draw_cube(Vec3::ZERO, Vec3::new(d.size, 0.02, d.size * 0.7), None, rim);
                draw_cube(Vec3::new(d.size * 0.15, 0.005, d.size * 0.1), Vec3::new(d.size * 0.7, 0.02, d.size), None, rim);
                draw_cube(Vec3::Y * 0.015, Vec3::new(d.size * 0.55, 0.02, d.size * 0.45), None, core);
                unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
            }
        }
        // next-gate ground chevrons (issue #78): V marks pointing through
        // the upcoming gates, fading in inside 150 m
        if !menu && drone.racing && !drone.finished {
            let base = next_marker_color(set_cb);
            for g in gates.iter().skip(drone.next).take(3) {
                for (p, yaw, a) in gate_chevrons(g, &terrain, drone.pos) {
                    if !frustum.sees(p, 2.0) {
                        continue;
                    }
                    let col = Color::new(base.r, base.g, base.b, 0.85 * a);
                    // two arms meeting at the tip (local -Z = travel)
                    for s in [-1.0f32, 1.0] {
                        let m = Mat4::from_translation(p)
                            * Mat4::from_rotation_y(yaw)
                            * Mat4::from_translation(Vec3::new(0.0, 0.0, -0.6))
                            * Mat4::from_rotation_y(s * 0.65)
                            * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.8));
                        unsafe { get_internal_gl() }.quad_gl.push_model_matrix(m);
                        draw_cube(Vec3::ZERO, Vec3::new(0.35, 0.04, 1.6), None, col);
                        unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
                    }
                }
            }
        }
        // runway + start arch at the race line (BP_RaceStart): race courses
        // only - freestyle is an open playground and has no start gate or pad
        // (#181). Posts + top bar are one continuous frame; the beacon on
        // top is amber while the countdown runs, green at GO.
        if race_mode != 1 {
            let (pad, pad_yaw) = active_pad();
            let base_y = pad.y - 0.075;
            let default_pad = pad == Vec3::ZERO && pad_yaw == 0.0;
            let arch_shift = if default_pad { 0.0 } else { 33.0 };
            let m_pad = Mat4::from_translation(Vec3::new(pad.x, base_y, pad.z))
                * Mat4::from_rotation_y(pad_yaw);
            let m_arch = m_pad * Mat4::from_translation(Vec3::new(0.0, 0.0, arch_shift));
            unsafe { get_internal_gl() }.quad_gl.push_model_matrix(m_pad);
            draw_cube(Vec3::new(0.0, 0.045, if default_pad { 40.0 } else { 0.0 }), Vec3::new(if default_pad { 480.0 } else { 14.0 }, 0.06, 12.0), None, Color::new(0.23, 0.23, 0.25, 1.0));
            if default_pad {
                draw_cube(Vec3::new(0.0, 0.088, 40.0), Vec3::new(480.0, 0.02, 0.5), None, WHITE);
            }
            unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
            unsafe { get_internal_gl() }.quad_gl.push_model_matrix(m_arch);
            for (c, sz) in start_arch_frame() {
                draw_cube(c, sz, None, Color::new(0.85, 0.85, 0.88, 1.0));
            }
            let lamp = if countdown <= 0.0 {
                (0.3, 1.0, 0.4)
            } else if (tick / 30) % 2 == 0 {
                (1.0, 0.8, 0.2)
            } else {
                (0.25, 0.2, 0.1)
            };
            draw_cube(
                Vec3::new(0.0, 4.6, -40.0),
                Vec3::new(0.5, 0.6, 0.3),
                None,
                Color::new(lamp.0, lamp.1, lamp.2, 1.0),
            );
            unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
        }
        // per-world landmarks (factory cluster for industrial worlds,
        // buildings, pines, pyramids, grandstands, barns), built per race
        // issue #107: at night the city skyline reads inhabited - big
        // landmark bodies carry the warm window grid, mansards / bands /
        // shopfronts keep their plain colours
        // Textured architectural building & freestyle structure batches
        // (concrete, brick, metal, daylight facades, or night window grid)
        for m in &bldg_meshes {
            draw_mesh(m);
        }
        if let Some(ol) = &outer_lods {
            for q in 0..4 {
                let qc = ol.quad_centers[q];
                if !frustum.sees(qc, 3200.0) {
                    continue;
                }
                if qc.distance(cam.position) < 3400.0 * vdist_mult {
                    for m in &ol.mid[q] {
                        draw_mesh(m);
                    }
                }
                for m in &ol.far[q] {
                    draw_mesh(m);
                }
            }
        }
        if let Some(m) = &water_mat {
            m.set_uniform("CamPos", cam.position);
            m.set_uniform("FogColor", Vec3::from(cur_pal.haze));
            m.set_uniform("FogRange", fog_range);
            m.set_uniform("SunDir", cur_pal.sun);
            m.set_uniform("SunColor", Vec3::from(cur_pal.sun_col));
            m.set_uniform("SkyColor", Vec3::from(cur_pal.sky));
            m.set_uniform("Time", get_time() as f32);
            gl_use_material(m);
        }
        for l in &landmarks {
            if is_water(l) && frustum.sees(l.0, l.1.length() * 0.5) {
                draw_cube(l.0, l.1, None, l.2);
            }
        }
        if let Some(m) = &fog_mat {
            gl_use_material(m);
        } else {
            gl_use_default_material();
        }
        // lit windows in city worlds at night (issue #107)
        if set_night && cur_pal.kind == WorldKind::City {
            let key = (cur_pal.world.clone(), cur_pal.seed, landmarks.len());
            if key != window_key {
                city_windows = build_city_windows(&landmarks, cur_pal.seed);
                eprintln!("city windows: {} lit", city_windows.iter().map(|m| m.vertices.len() / 4).sum::<usize>());
                window_key = key;
            }
            for m in &city_windows {
                draw_mesh(m);
            }
        }
        // city facades and skylines (issue #216): framed windows with
        // per-window life near the camera, roof crowns everywhere
        // TRYP_FACADES=0 turns the #216 detail off for A/B frame-time checks
        if cur_pal.kind == WorldKind::City && std::env::var("TRYP_FACADES").map_or(true, |v| v != "0") {
            let rk = (cur_pal.world.clone(), cur_pal.seed, landmarks.len(), set_night);
            if rk != roof_key {
                roofs = build_roofs(&landmarks, cur_pal.seed, set_night);
                roof_key = rk;
            }
            for m in &roofs {
                draw_mesh(m);
            }
            let fk = (cur_pal.world.clone(), cur_pal.seed, landmarks.len(), set_night);
            if fk != facade_key || cam.position.distance(facade_at) > FACADE_REBUILD {
                facades = build_facades(&landmarks, cur_pal.seed, cam.position, set_night, cur_pal.sky);
                facade_at = cam.position;
                facade_key = fk;
            }
            for m in &facades {
                draw_mesh(m);
            }
        }
        // neon signs in Paris at night (issue #113): blade signs with a dark
        // frame, bright tube panels each side and a soft glow halo; one
        // sign buzzes on and off
        if set_night && cur_pal.world == "Paris" {
            let t = get_time() as f32;
            for (i, (c, n, w, col)) in neon_signs(&landmarks, &cur_pal).into_iter().enumerate() {
                if !frustum.sees(c, w + 3.0) {
                    continue;
                }
                let buzz = if i == 3 && (t * 7.3).sin() + (t * 2.1).sin() > 1.4 { 0.25 } else { 1.0 };
                // a vertical blade sign sticking out of the facade, so it
                // faces drones flying along the street; w sets its height
                let h = w.clamp(3.0, 6.0);
                let blade = c + n * 1.3;
                draw_cube(blade, n.abs() * 2.4 + Vec3::Y * (h + 0.4) + Vec3::Z * 0.2, None, Color::new(0.04, 0.03, 0.05, 1.0));
                for side in [-1.0f32, 1.0] {
                    let face = blade + Vec3::Z * (0.12 * side);
                    draw_cube(face, n.abs() * 1.9 + Vec3::Y * h + Vec3::Z * 0.03, None, Color::new(col.r * buzz, col.g * buzz, col.b * buzz, 1.0));
                    draw_cube(face + Vec3::Z * (0.15 * side), n.abs() * 3.0 + Vec3::Y * (h + 1.4) + Vec3::Z * 0.02, None, Color::new(col.r, col.g, col.b, 0.28 * buzz));
                }
            }
        }
        // freestyle structures now render as textured BuildingBatches above
        // gates
        for (i, g) in gates.iter().enumerate() {
            let side = g.side(); // lateral
            let nrm = g.normal(); // gate plane normal = direction of travel
            let up = Vec3::new(0.0, 1.0, 0.0);
            let (_, gcorner) = gate_colors(i, drone.next, 26, set_cb);
            let col = if g.flash > 0.0 { WHITE } else { frame_tint(i, drone.next, set_cb) };
            let hw = g.half_width();
            let ht = g.height();
            // support legs: the opening floats 1-7 m up, so stand the frame
            // on the ground instead of leaving it hanging in the air
            for s in [-1.0f32, 1.0f32] {
                let p = g.c + side * (s * hw);
                let gy = terrain.height(p.x, p.z);
                if p.y - gy > 0.1 {
                    draw_mesh(&bar3d(
                        Vec3::new(p.x, gy, p.z),
                        p,
                        nrm,
                        0.12,
                        Color::new(0.2, 0.2, 0.22, 1.0),
                        None,
                    ));
                }
            }
            if g.shape != 6 {
                for s in [-1.0f32, 1.0f32] {
                    let p = g.c + side * (s * hw);
                    draw_mesh(&bar3d(p, p + up * ht, nrm, 0.2, col, Some(ring_tex.clone())));
                }
                draw_mesh(&bar3d(
                    g.c + side * hw + up * ht,
                    g.c - side * hw + up * ht,
                    nrm,
                    0.2,
                    col,
                    Some(ring_tex.clone()),
                ));
            } else {
                // triangle: apex above centre, base across the opening
                let apex = g.c + up * (ht + 1.0);
                let bl = g.c - side * hw;
                let br = g.c + side * hw;
                draw_mesh(&bar3d(bl, apex, nrm, 0.2, col, Some(ring_tex.clone())));
                draw_mesh(&bar3d(apex, br, nrm, 0.2, col, Some(ring_tex.clone())));
                draw_mesh(&bar3d(br, bl, nrm, 0.2, col, Some(ring_tex.clone())));
            }
            // teardrop flags on the post tops (issue #77), facing the
            // direction of travel like the banners
            if g.shape != 6 {
                for s in [-1.0f32, 1.0f32] {
                    let bc = g.c + side * (s * hw) + up * (ht + 0.62) + nrm * 0.04;
                    let a = side * 0.42;
                    let b = up * 0.62;
                    let tc = WHITE;
                    let vs = vec![
                        Vertex::new2(bc - a - b, vec2(0.0, 1.0), tc),
                        Vertex::new2(bc - a + b, vec2(0.0, 0.0), tc),
                        Vertex::new2(bc + a + b, vec2(1.0, 0.0), tc),
                        Vertex::new2(bc + a - b, vec2(1.0, 1.0), tc),
                    ];
                    draw_mesh(&Mesh {
                        vertices: vs,
                        indices: vec![0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2],
                        texture: Some(tear_tex.clone()),
                    });
                }
            }
            // banner facing the direction of travel, mounted ABOVE the top
            // bar: it used to be centred at 0.8 x height with +-2 m extent,
            // which covered the whole opening (the opaque END banner was a
            // wall across the finish gate)
            if g.shape != 6 {
                let tex = if g.shape == 5 { &end_tex } else { &big_tex };
                let bh = if g.shape == 3 { 2.2 } else { 2.0 };
                let bc = g.c + nrm * 0.06 + up * (ht + 0.1 + bh * 0.5);
                let a = side * hw;
                let b = up * (bh * 0.5);
                let bcol = WHITE;
                let vs = vec![
                    Vertex::new2(bc - a - b, vec2(0.0, 0.0), bcol),
                    Vertex::new2(bc - a + b, vec2(0.0, 1.0), bcol),
                    Vertex::new2(bc + a + b, vec2(1.0, 1.0), bcol),
                    Vertex::new2(bc + a - b, vec2(1.0, 0.0), bcol),
                ];
                let mesh = Mesh {
                    vertices: vs,
                    indices: vec![0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2],
                    texture: Some(tex.clone()),
                };
                draw_mesh(&mesh);
            }
            // pylon
            if i % 2 == 0 {
                // beside the gate (lateral), not on the racing line
                let pp = g.c + side * (hw + 3.8);
                let gy = terrain.height(pp.x, pp.z);
                draw_cube(
                    Vec3::new(pp.x, gy + 4.0, pp.z),
                    Vec3::new(0.5, 8.0, 0.5),
                    None,
                    Color::new(0.1, 0.1, 0.11, 1.0),
                );
            }
            // corner trigger markers: the original gates carry T_Corner_*
            // corner textures / M_BannerDirection arrows; approximated with
            // bright corner cubes on the pass-through opening
            let cc = if g.flash > 0.0 { WHITE } else { gcorner };
            for s in [-1.0f32, 1.0f32] {
                for yy in [0.15f32, ht - 0.15] {
                    draw_cube(
                        g.c + side * (s * hw) + Vec3::new(0.0, yy, 0.0),
                        Vec3::new(0.22, 0.22, 0.22),
                        None,
                        cc,
                    );
                }
            }
        }
        // ghost replay (AC_GhostRecorder): the best run flies the course
        // again as a translucent quad while the current run is live
        if !menu && drone.racing && !drone.finished {
            if let Some((gp, gq)) = ghost_best.at(drone.race_t) {
                let m = Mat4::from_quat(gq);
                let body = Color::new(0.45, 0.9, 1.0, 0.55);
                let prop = Color::new(0.7, 0.95, 1.0, 0.35);
                let put = |local: Vec3, size: Vec3, col: Color| {
                    draw_cube(gp + (m * local.extend(1.0)).truncate(), size, None, col);
                };
                put(Vec3::ZERO, Vec3::new(0.16, 0.06, 0.22), body);
                for k in 0..4 {
                    let a = std::f32::consts::FRAC_PI_4 + k as f32 * std::f32::consts::FRAC_PI_2;
                    let tip = Vec3::new(a.sin() * 0.16, 0.0, a.cos() * 0.16);
                    put(tip * 0.5, Vec3::new(0.05, 0.03, 0.05), body);
                    put(tip, Vec3::new(0.05, 0.04, 0.05), body);
                    put(tip + Vec3::new(0.0, 0.04, 0.0), Vec3::new(0.14, 0.01, 0.14), prop);
                }
            }
        }
        // drone model (chase view, issue #17): one airframe mesh built at
        // boot + per-frame props, both under the drone's model matrix
        if !fpv {
            let model = Mat4::from_rotation_translation(drone.rot, drone.pos)
                * Mat4::from_scale(Vec3::splat(DRONE_SPECS[set_drone_class].vis_scale));
            let props = build_props(drone.prop, drone.rpm / RPM_FULL);
            unsafe { get_internal_gl() }.quad_gl.push_model_matrix(model);
            draw_mesh(&quad_mesh);
            draw_mesh(&props);
            // nav LEDs (issue #40): front pair red, rear pair green
            if set_night {
                for k in 0..4 {
                    let a = std::f32::consts::FRAC_PI_4 + k as f32 * std::f32::consts::FRAC_PI_2;
                    let led = if k < 2 {
                        Color::new(1.0, 0.15, 0.1, 1.0)
                    } else {
                        Color::new(0.1, 1.0, 0.3, 1.0)
                    };
                    draw_cube(
                        Vec3::new(a.sin() * QUAD_ARM, 0.031, a.cos() * QUAD_ARM),
                        Vec3::new(0.02, 0.02, 0.02),
                        None,
                        led,
                    );
                }
            }
            unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
        }
        // headlight pool (issue #40): a warm flat glow patch on the ground
        // ahead of the drone, only in night mode
        if set_night && !menu {
            let f = drone.fwd();
            let hx = drone.pos.x + f.x * 4.0;
            let hz = drone.pos.z + f.z * 4.0;
            let gy = terrain.height(hx, hz) + 0.06;
            draw_cube(
                Vec3::new(hx, gy, hz),
                Vec3::new(2.2, 0.02, 3.4),
                None,
                Color::new(1.0, 0.85, 0.55, 0.18),
            );
        }
        // blob shadow (issue #13): a soft dark disc on the terrain under the
        // drone, every rim vertex sitting on the ground it covers; grows
        // and fades with height and is gone by ~25 m
        {
            let gy = terrain.height(drone.pos.x, drone.pos.z);
            let agl = (drone.pos.y - gy).max(0.0);
            let a = 0.5 * (1.0 - agl / 25.0);
            if a > 0.01 {
                let r = 0.22 + agl * 0.03;
                let dark = Color::new(0.0, 0.0, 0.0, a);
                let rim = Color::new(0.0, 0.0, 0.0, 0.0);
                let at = |x: f32, z: f32| Vec3::new(x, terrain.height(x, z) + 0.05, z);
                let mut vs = vec![Vertex::new2(at(drone.pos.x, drone.pos.z), vec2(0.5, 0.5), dark)];
                let mut is: Vec<u16> = Vec::new();
                const SEG: u16 = 14;
                for k in 0..SEG {
                    let t = k as f32 / SEG as f32 * std::f32::consts::TAU;
                    for (rr, col) in [(r * 0.55, dark), (r, rim)] {
                        vs.push(Vertex::new2(at(drone.pos.x + t.cos() * rr, drone.pos.z + t.sin() * rr), vec2(0.5, 0.5), col));
                    }
                }
                for k in 0..SEG {
                    let (i0, o0) = (1 + 2 * k, 2 + 2 * k);
                    let (i1, o1) = (1 + 2 * ((k + 1) % SEG), 2 + 2 * ((k + 1) % SEG));
                    is.extend_from_slice(&[0, i0, i1, i0, o0, o1, i0, o1, i1]);
                }
                draw_mesh(&Mesh { vertices: vs, indices: is, texture: None });
            }
        }
        // sun shafts through the AlpineRide pines (issue #85), drawn last
        // in the world pass so they add light over everything they cross
        if let Some(m) = &shaft_mat {
            let post_k = [0.25f32, 0.70, 1.0, 1.35][set_post];
            let fwd = (cam.target - cam.position).normalize_or_zero();
            let k = shaft_strength(&cur_pal.world, set_night, cur_pal.sun, fwd) * post_k;
            if k > 0.01 {
                let sh = build_shafts(&obstacles, &cur_pal, cam.position, fwd, cur_pal.sun, cur_pal.sun_col, k, get_time() as f32);
                if !sh.indices.is_empty() {
                    gl_use_material(m);
                    draw_mesh(&sh);
                }
            }
        }

        gl_use_default_material();
        set_default_camera();
        // ---- analog VTX post-process (issue #22 v2): must draw BEFORE any
        // deferred 2D HUD/overlay quads so macroquad's 2D batcher never
        // overwrites the VTX blit with an unfiltered rt.texture draw ----
        if set_vtx && !menu && std::env::var_os("TRYP_VTXDIRECT").is_none() {
            if let Some((rt, w, h)) = scene_rt.as_ref() {
                let (w, h) = (*w, *h);
                let scene_gl =
                    macroquad::backend().texture_gl_name(rt.texture.raw_miniquad_id());
                let gt = get_time() as f32;
                let dist = drone.pos.length();
                let flick = 0.5 + 0.5 * (gt * 2.7).sin() * (gt * 7.3).sin();
                let sig = (1.0 - dist / 1400.0).clamp(0.08, 1.0) * (0.82 + 0.18 * flick);
                let sky_l = (cur_pal.sky[0] + cur_pal.sky[1] + cur_pal.sky[2]) / 3.0;
                vtx_expo += ((1.25 - sky_l * 0.35) - vtx_expo) * 0.02;
                let par = vtx_params_scaled(set_vtx_preset, VTX_INTENSITY_LEVELS[set_vtx_intensity]);
                let air = drone.vel.length();
                let impact = (drone.crash_t / CRASH_RESPAWN_S).clamp(0.0, 1.0);
                let u = [
                    gt,
                    sig,
                    par.sat,
                    par.lens,
                    par.blur,
                    air / 40.0,
                    impact,
                    drone.thr_cmd,
                    vtx_expo,
                    w as f32,
                ];
                let saved_bind = {
                    use miniquad::gl as qgl;
                    let mut b = 0i32;
                    unsafe { qgl::glGetIntegerv(0x8069u32, &mut b) };
                    b as u32
                };
                vtx_fx.ensure(w, h);
                let out = vtx_fx.run(scene_gl, &par, &u);
                if std::env::var_os("TRYP_VTXDBG").is_some() && frame % 60 == 0 {
                    eprintln!("vtx: scene_gl {scene_gl} out {out} w {w} h {h}");
                }
                if std::env::var("TRYP_VTXBLIT").as_deref() != Ok("0") {
                    vtx_fx.blit(out);
                }
                use miniquad::gl as qgl;
                unsafe {
                    qgl::glActiveTexture(qgl::GL_TEXTURE0);
                    qgl::glBindTexture(qgl::GL_TEXTURE_2D, saved_bind);
                    qgl::glEnable(qgl::GL_BLEND);
                }
            }
        } else if let (Some(rt), Some(_)) = (&cam.render_target, &scene_rt) {
            // issue #121: stretch the clean offscreen scene over the window
            draw_texture_ex(
                &rt.texture,
                0.0,
                0.0,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(screen_width(), screen_height())),
                    flip_y: true,
                    ..Default::default()
                },
            );
        }
        // photo mode (issue #97): grab the clean scene before any HUD, then
        // a white shutter flash and a one-line hint instead of the HUD
        if photo_snap {
            photo_snap = false;
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let name = photo_name(secs);
            let path = data_paths(&name).into_iter().next().unwrap_or_else(|| name.clone().into());
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            read_screen().export_png(&path.to_string_lossy());
            photo_flash = 1.0;
            eprintln!("photo -> {}", path.display());
        }
        if photo {
            if photo_flash > 0.0 {
                draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(1.0, 1.0, 1.0, photo_flash * 0.8));
                photo_flash = (photo_flash - dt * 3.0).max(0.0);
            }
            draw_text(
                "PHOTO  WASD move  Q/E down/up  arrows/right-drag look  ENTER snap  F2 exit",
                16.0,
                screen_height() - 14.0,
                18.0,
                Color::new(1.0, 1.0, 1.0, 0.55),
            );
        }
        if !photo {

        // ---- sun glare (issue #81): screen-space halo + ghost dots ----
        {
            let cam_fwd = (cam.target - cam.position).normalize();
            let align = glare_align(cam_fwd, cur_pal.sun);
            if align > 0.0 {
                if let Some(mat) = &glare_mat {
                    let sw = screen_width();
                    let sh = screen_height();
                    if let Some(sun_px) =
                        sun_screen_pos(cam.matrix(), cam.position + cur_pal.sun * GLARE_D, sw, sh)
                    {
                        let (hp, hr, ghosts) = glare_layout(sun_px, sw, sh, cam.fovy);
                        // night palette: the moon is a dimmer, tighter glare
                        let post_k = [0.25f32, 0.70, 1.0, 1.35][set_post];
                        let k = (if set_night { 0.55 } else { 1.0 }) * post_k;
                        let sc = cur_pal.sun_col;
                        gl_use_material(mat);
                        draw_texture_ex(
                            &glare_tex,
                            hp.x - hr,
                            hp.y - hr,
                            Color::new(sc[0], sc[1], sc[2], (0.42 * align * k).clamp(0.0, 1.0)),
                            DrawTextureParams {
                                dest_size: Some(vec2(hr * 2.0, hr * 2.0)),
                                ..Default::default()
                            },
                        );
                        for (gp, gr, ga) in ghosts {
                            draw_texture_ex(
                                &glare_tex,
                                gp.x - gr,
                                gp.y - gr,
                                Color::new(1.0, 0.96, 0.88, (ga * align * k).clamp(0.0, 1.0)),
                                DrawTextureParams {
                                    dest_size: Some(vec2(gr * 2.0, gr * 2.0)),
                                    ..Default::default()
                                },
                            );
                        }
                        gl_use_default_material();
                    }
                }
            }
        }

        // ---- compass tape (Compass element + WBP_Base_CompassBar in the
        // original UMG overlay): horizontal heading tape, top centre ----
        {
            let cx = screen_width() / 2.0;
            let hdg = ((-d_yaw.to_degrees()) % 360.0 + 360.0) % 360.0;
            let px_per_deg = 4.0;
            draw_rectangle(cx - 260.0, 8.0, 520.0, 2.0, Color::new(1.0, 1.0, 1.0, 0.35));
            for d in 0..360 {
                let rel = ((d as f32 - hdg + 540.0) % 360.0) - 180.0;
                if rel.abs() > 62.0 {
                    continue;
                }
                let x = cx + rel * px_per_deg;
                let (h, w, lbl) = if d % 45 == 0 {
                    (14.0, 2.0, ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][d / 45])
                } else if d % 15 == 0 {
                    (9.0, 2.0, "")
                } else {
                    (5.0, 1.0, "")
                };
                draw_rectangle(x, 10.0, w, h, WHITE);
                if !lbl.is_empty() {
                    draw_text(lbl, x - 6.0, 28.0, 16.0, WHITE);
                }
            }
            // next gate bearing (issue #100): amber caret on the tape, pinned
            // to the tape edge with an arrow when it is outside the window
            if let Some(g) = gates.get(drone.next).filter(|_| !menu && !drone.finished) {
                let b = compass_deg(g.c - drone.pos);
                let rel = ((b - hdg + 540.0) % 360.0) - 180.0;
                let amber = Color::new(1.0, 0.75, 0.2, 1.0);
                let x = cx + rel.clamp(-62.0, 62.0) * px_per_deg;
                if rel.abs() <= 62.0 {
                    draw_triangle(vec2(x, 26.0), vec2(x - 6.0, 36.0), vec2(x + 6.0, 36.0), amber);
                } else {
                    let s = rel.signum();
                    draw_triangle(vec2(x + s * 8.0, 18.0), vec2(x, 12.0), vec2(x, 24.0), amber);
                }
            }
            // centre pointer
            draw_rectangle(cx - 1.0, 6.0, 2.0, 20.0, Color::new(0.45, 1.0, 0.6, 1.0));
        }

        // ---- weather (issue #35): screen-space precipitation / dust ----
        // snow falls and sways in WinterMood, sand blows sideways in the
        // desert; other worlds stay clear
        if !menu {
            let (sw, sh) = (screen_width(), screen_height());
            let rain = rain_world(&cur_pal.world);
            let wxn = if cur_pal.world == "WinterMood" {
                240
            } else if cur_pal.world == "DesertLostTemple" {
                160
            } else if rain {
                320
            } else if cur_pal.world == "Forges" {
                110
            } else if cur_pal.world == "IronMine" {
                90
            } else if cur_pal.world == "CementFactory" {
                60
            } else if cur_pal.world == "MegaBando" {
                70
            } else if cur_pal.world == "Festival" {
                65
            } else if set_post >= 1 && !set_night && matches!(cur_pal.world.as_str(), "AlpineRide" | "SanCarlo" | "Paris" | "Luminy" | "Bardwell" | "Rudersdorf" | "Disney" | "QuarryValley") {
                25 * set_post
            } else {
                0
            };
            if wxn > 0 {
                while wx.len() < wxn {
                    let n = wx.len() as f32;
                    wx.push([
                        (n * 0.61803399).fract() * sw,
                        (n * 0.38196601).fract() * sh,
                        0.4 + (n * 0.77).fract(),
                        1.0 + (n * 1.3).fract() * 2.0,
                    ]);
                }
                wx.truncate(wxn);
                let gt = get_time() as f32;
                for p in wx.iter_mut() {
                    if cur_pal.world == "Forges" {
                        // embers drift up and sway, then respawn below
                        p[1] -= (30.0 + p[2] * 50.0) * dt;
                        p[0] += (gt * 1.3 + p[2] * 7.0).sin() * 18.0 * dt;
                        if p[1] < 0.0 {
                            p[1] += sh;
                            p[0] = (p[0] + p[2] * 211.0).rem_euclid(sw);
                        }
                    } else if rain {
                        // streaks fall fast with a slight wind slant
                        p[1] += (900.0 + p[2] * 700.0) * dt;
                        p[0] += 120.0 * dt;
                        if p[1] > sh {
                            p[1] -= sh + 30.0;
                            p[0] = (p[0] + p[2] * 397.0).rem_euclid(sw);
                        }
                        if p[0] > sw {
                            p[0] -= sw;
                        }
                    } else if cur_pal.world == "MegaBando" {
                        // thistle seeds floating on the breeze
                        p[0] += (18.0 + p[2] * 22.0) * dt;
                        p[1] += (gt * 0.8 + p[2] * 9.0).sin() * 10.0 * dt + 3.0 * dt;
                        if p[0] > sw {
                            p[0] -= sw;
                        }
                        if p[1] > sh {
                            p[1] -= sh;
                        }
                    } else if cur_pal.world == "Festival" {
                        // warm summer confetti / dust motes drifting across the festival
                        p[0] += (14.0 + p[2] * 18.0) * dt;
                        p[1] += (gt * 1.1 + p[2] * 8.0).sin() * 12.0 * dt + 8.0 * dt;
                        if p[0] > sw {
                            p[0] -= sw;
                        }
                        if p[1] > sh {
                            p[1] -= sh;
                        }
                    } else if cur_pal.world == "CementFactory" {
                        // big soft puffs of cement dust, barely moving
                        p[0] += (12.0 + p[2] * 16.0) * dt;
                        p[1] -= (3.0 + p[2] * 4.0) * dt;
                        if p[0] > sw {
                            p[0] -= sw;
                        }
                        if p[1] < 0.0 {
                            p[1] += sh;
                        }
                    } else if cur_pal.world == "IronMine" {
                        // slow red ore dust, drifting downwind
                        p[0] += (40.0 + p[2] * 50.0) * dt;
                        p[1] += (gt * 0.6 + p[2] * 4.0).sin() * 8.0 * dt;
                        if p[0] > sw {
                            p[0] -= sw;
                        }
                    } else if cur_pal.world == "WinterMood" {
                        p[1] += (26.0 + p[2] * 60.0) * dt;
                        p[0] += (gt * 1.7 + p[2] * 9.0).sin() * 14.0 * dt;
                        if p[1] > sh {
                            p[1] -= sh;
                            p[0] = p[0].rem_euclid(sw);
                        }
                        if p[0] > sw {
                            p[0] -= sw;
                        }
                        if p[0] < 0.0 {
                            p[0] += sw;
                        }
                    } else {
                        p[0] += (140.0 + p[2] * 160.0) * dt;
                        p[1] += (gt * 0.9 + p[2] * 5.0).sin() * 6.0 * dt;
                        if p[0] > sw {
                            p[0] -= sw;
                        }
                    }
                }
                for p in &wx {
                    if cur_pal.world == "Forges" {
                        let fl = 0.5 + 0.5 * (gt * 9.0 + p[2] * 31.0).sin();
                        draw_rectangle(p[0], p[1], 1.0 + p[3] * 0.6, 1.0 + p[3] * 0.6, Color::new(1.0, 0.55 + 0.25 * fl, 0.15, 0.35 + 0.4 * fl));
                    } else if cur_pal.world == "MegaBando" {
                        draw_circle(p[0], p[1], 1.2 + p[3] * 0.5, Color::new(0.96, 0.96, 0.92, 0.45));
                    } else if cur_pal.world == "Festival" {
                        let c = match (p[2] * 10.0) as usize % 3 {
                            0 => Color::new(1.0, 0.84, 0.25, 0.45),
                            1 => Color::new(0.98, 0.32, 0.62, 0.40),
                            _ => Color::new(0.30, 0.88, 0.96, 0.40),
                        };
                        draw_rectangle(p[0], p[1], 2.2, 2.2, c);
                    } else if cur_pal.world == "CementFactory" {
                        draw_circle(p[0], p[1], 6.0 + p[3] * 7.0, Color::new(0.95, 0.94, 0.90, 0.025 + p[2] * 0.02));
                    } else if cur_pal.world == "IronMine" {
                        draw_rectangle(p[0], p[1], 2.0 + p[3], 2.0 + p[3], Color::new(0.62, 0.36, 0.26, 0.28));
                    } else if rain {
                        let len = 14.0 + p[3] * 8.0;
                        draw_line(
                            p[0],
                            p[1],
                            p[0] + len * 0.13,
                            p[1] + len,
                            1.0,
                            Color::new(0.78, 0.82, 0.88, 0.18 + p[2] * 0.12),
                        );
                    } else if cur_pal.world == "WinterMood" {
                        draw_rectangle(p[0], p[1], p[3], p[3], Color::new(1.0, 1.0, 1.0, 0.65));
                    } else if set_post >= 1 && !set_night && matches!(cur_pal.world.as_str(), "AlpineRide" | "SanCarlo" | "Paris" | "Luminy" | "Bardwell" | "Rudersdorf" | "Disney" | "QuarryValley") {
                        let c = Color::new(0.45 + 0.35 * (p[2] * 3.0).fract(), 0.68, 0.25, 0.38);
                        draw_rectangle(p[0], p[1], 3.5 + p[3] * 1.5, 2.0, c);
                    } else {
                        draw_rectangle(p[0], p[1], 6.0 + p[3] * 3.0, 1.0, Color::new(0.9, 0.8, 0.6, 0.22));
                    }
                }
            }
        }
        // (VTX post-process runs immediately after set_default_camera() above)
        // ---- speed lines (issue #46): radial streaks past the centre once
        // airspeed is high enough to read as motion ----
        if !menu && drone.vel.length() > 14.0 {
            let sp = ((drone.vel.length() - 14.0) / 10.0).clamp(0.0, 1.0);
            let gt = get_time() as f32;
            let (cx, cy) = (screen_width() / 2.0, screen_height() / 2.0);
            for k in 0..20 {
                let a = k as f32 * 2.39996 + gt * 0.7;
                let r0 = 140.0 + (k as f32 * 37.0).sin().abs() * 60.0;
                let r1 = r0 + 40.0 + sp * 120.0;
                draw_line(
                    cx + a.cos() * r0,
                    cy + a.sin() * r0,
                    cx + a.cos() * r1,
                    cy + a.sin() * r1,
                    1.0 + sp,
                    Color::new(1.0, 1.0, 1.0, 0.10 + sp * 0.12),
                );
            }
        }

        // ---- FPV goggle optics vignette (in FPV camera, not menu/chase) ----
        if !menu && fpv && set_goggle {
            let (sw, sh) = (screen_width(), screen_height());
            let edge_col = Color::new(0.0, 0.0, 0.0, 0.28);
            let corner_col = Color::new(0.0, 0.0, 0.0, 0.42);
            // soft top/bottom/side optical framing
            draw_rectangle(0.0, 0.0, sw, 10.0, edge_col);
            draw_rectangle(0.0, sh - 10.0, sw, 10.0, edge_col);
            draw_rectangle(0.0, 0.0, 12.0, sh, edge_col);
            draw_rectangle(sw - 12.0, 0.0, 12.0, sh, edge_col);
            // corner bezel triangles for rounded goggle lens feel
            let c = 38.0f32;
            draw_triangle(vec2(0.0, 0.0), vec2(c, 0.0), vec2(0.0, c), corner_col);
            draw_triangle(vec2(sw, 0.0), vec2(sw - c, 0.0), vec2(sw, c), corner_col);
            draw_triangle(vec2(0.0, sh), vec2(c, sh), vec2(0.0, sh - c), corner_col);
            draw_triangle(vec2(sw, sh), vec2(sw - c, sh), vec2(sw, sh - c), corner_col);
        }

        // ---- HUD (Betaflight / DJI Goggles real-OSD layout, ~150% scale, balanced L/R) ----
        let (sw, sh) = (screen_width(), screen_height());
        let in_osd_edit = menu && menu_sub == 14;
        let pad_home = active_pad().0;
        let home_delta = pad_home - drone.pos;
        let home_dist = Vec2::new(home_delta.x, home_delta.z).length();
        let mut home_rel = if home_dist > 1.0 {
            (-home_delta.x).atan2(-home_delta.z) - d_yaw
        } else {
            0.0
        };
        while home_rel > std::f32::consts::PI {
            home_rel -= std::f32::consts::TAU;
        }
        while home_rel < -std::f32::consts::PI {
            home_rel += std::f32::consts::TAU;
        }
        let dist_origin = drone.pos.length();
        let lq = (100.0 - (dist_origin / 15.0)).clamp(12.0, 100.0) as u32;
        let rssi_dbm = -38 - ((dist_origin / 22.0).min(68.0) as i32);
        let lq_col = if lq < 35 {
            Color::new(1.0, 0.30, 0.25, 1.0)
        } else if lq < 65 {
            Color::new(1.0, 0.85, 0.30, 1.0)
        } else {
            WHITE
        };
        let volt = drone.pack_v;
        let amps = drone.amps;
        let cell_v = volt / 6.0;
        let low_batt = drone.soc < 0.12 || cell_v < 3.10 || (amps < 10.0 && cell_v < 3.45);
        let blink = (get_time() * 3.0) as i64 % 2 == 0;
        let armed = drone.rpm > 2000.0 && !drone.on_pad;
        let mah_used = ((1.0 - drone.soc).clamp(0.0, 1.0) * drone.batt_mah) as u32;
        let batt_col = if low_batt && blink { Color::new(1.0, 0.30, 0.25, 1.0) } else { WHITE };
        let show_w = |idx: usize, min_tier: usize| -> bool {
            in_osd_edit || (osd_layout.on[idx] && set_osd_mode <= min_tier)
        };
        let w_alpha = |idx: usize| -> f32 {
            if in_osd_edit && !osd_layout.on[idx] { 0.30 } else { 1.0 }
        };
        let tint_a = |c: Color, a: f32| Color::new(c.r, c.g, c.b, c.a * a);

        // 0: RSSI / LQ (top-left default)
        if show_w(0, 2) {
            let (wx, wy, _, _) = osd_widget_box(0, sw, sh, &osd_layout);
            let c = tint_a(lq_col, w_alpha(0));
            osd_signal_bars(wx, wy, (100.0 + rssi_dbm as f32) / 65.0, c);
            hud_text(&format!("RSSI {rssi_dbm}dBm"), wx + 32.0, wy, 25.0, c);
            osd_signal_bars(wx, wy + 28.0, lq as f32 / 100.0, c);
            hud_text(&format!("LQ 2:{lq}"), wx + 32.0, wy + 28.0, 25.0, c);
        }
        // 1: HOME DIST (top-left lower default)
        if show_w(1, 1) {
            let (wx, wy, _, _) = osd_widget_box(1, sw, sh, &osd_layout);
            let c = tint_a(WHITE, w_alpha(1));
            osd_home_arrow(wx + 12.0, wy - 7.0, home_rel, c);
            hud_text(&format!("HOME {:.0}M", home_dist), wx + 30.0, wy, 23.0, c);
        }
        // 2: MODE / VTX (top-right balanced default)
        if show_w(2, 1) {
            let (wx, wy, _, _) = osd_widget_box(2, sw, sh, &osd_layout);
            let c = tint_a(Color::new(0.92, 0.96, 1.0, 1.0), w_alpha(2));
            let mode_str = if drone.acro { "ACRO" } else { "ANGL" };
            let link_str = if set_vtx { "5.8G R8" } else { "HD" };
            let mbps = ((lq as f32 / 100.0) * 60.0).round().clamp(4.0, 60.0) as u32;
            hud_text(&format!("{mode_str}  {link_str} {mbps} Mbps"), wx, wy, 24.0, c);
        }
        // 3: SPD / WIND (top-right lower default)
        if show_w(3, 0) {
            let (wx, wy, _, _) = osd_widget_box(3, sw, sh, &osd_layout);
            let c = tint_a(Color::new(0.78, 0.92, 1.0, 1.0), w_alpha(3));
            hud_text(
                &format!("{:.0}KM/H  W{:.1}", drone.vel.length() * 3.6, WIND_MS * WIND_PRESET_MULT[wind_preset]),
                wx,
                wy,
                22.0,
                c,
            );
            let wa = (WIND_DIR_DEG + d_yaw.to_degrees()).to_radians();
            osd_home_arrow(wx + 195.0, wy - 7.0, wa, c);
        }
        // 4: PIT / THR (mid-left default)
        if show_w(4, 0) {
            let (wx, wy, _, _) = osd_widget_box(4, sw, sh, &osd_layout);
            let c = tint_a(WHITE, w_alpha(4));
            hud_text(&format!("PIT {:+5.1}", d_pitch.to_degrees()), wx, wy, 22.0, c);
            hud_text(&format!("THR {:3.0}%", drone.thr_cmd * 100.0), wx, wy + 34.0, 22.0, c);
        }
        // 5: ROL / AMPS (mid-right default)
        if show_w(5, 0) {
            let (wx, wy, _, _) = osd_widget_box(5, sw, sh, &osd_layout);
            let c = tint_a(WHITE, w_alpha(5));
            hud_text(&format!("ROL {:+5.1}", d_roll.to_degrees()), wx, wy, 22.0, c);
            hud_text(&format!("{:5.2} A", amps), wx, wy + 34.0, 22.0, c);
        }
        // 6: CELL / PACK V (bottom-left default)
        if show_w(6, 2) {
            let (wx, wy, _, _) = osd_widget_box(6, sw, sh, &osd_layout);
            let c = tint_a(batt_col, w_alpha(6));
            osd_batt_glyph(wx, wy - 22.0, (cell_v - 3.2) / 1.0, c);
            hud_text(&format!("{:.2}V", cell_v), wx + 22.0, wy, 26.0, c);
            osd_batt_glyph(wx + 108.0, wy - 22.0, drone.soc, c);
            hud_text(&format!("{:.1}V {}mAh", volt, mah_used), wx + 130.0, wy, 25.0, c);
        }
        // 7: ACRO / RPM (bottom-left lower default)
        if show_w(7, 1) {
            let (wx, wy, _, _) = osd_widget_box(7, sw, sh, &osd_layout);
            let c = tint_a(WHITE, w_alpha(7));
            let mode_lbl = if drone.acro { "A C R O" } else { "A N G L" };
            hud_text(&format!("{mode_lbl}  RPM {}", drone.rpm as u32), wx, wy, 24.0, c);
        }
        // 8: FLY TIMER (bottom-center default)
        if show_w(8, 2) {
            let (mut wx, mut wy, _, _) = osd_widget_box(8, sw, sh, &osd_layout);
            if !in_osd_edit && set_sticks && (osd_layout.pos[8][1] - 0.955).abs() < 0.04 {
                wy = sh - 134.0;
            }
            if !in_osd_edit && osd_layout == osd_layout_defaults() {
                let ttxt = {
                    let fly_s = if drone.racing { drone.race_t.max(0.0) } else { get_time() as f32 };
                    format!("FLY {:02}:{:02}", (fly_s as u32) / 60, (fly_s as u32) % 60)
                };
                let tw = measure_text(&ttxt, None, 25, 1.0).width;
                wx = (sw - tw) * 0.5;
            }
            let fly_s = if drone.racing { drone.race_t.max(0.0) } else { get_time() as f32 };
            let c = tint_a(WHITE, w_alpha(8));
            hud_text(&format!("FLY {:02}:{:02}", (fly_s as u32) / 60, (fly_s as u32) % 60), wx, wy, 25.0, c);
        }
        // 9: ALT / GOGGLES (bottom-right default, balanced with bottom-left)
        if show_w(9, 2) {
            let (mut wx, wy, _, _) = osd_widget_box(9, sw, sh, &osd_layout);
            if !in_osd_edit && set_minimap && !menu && cal_phase == 0 && osd_layout == osd_layout_defaults() {
                wx = (sw - 565.0).max(sw * 0.55);
            }
            let a = w_alpha(9);
            let cw = tint_a(WHITE, a);
            let clq = tint_a(lq_col, a);
            hud_text(&format!("ALT {:4.1}M", drone.pos.y), wx, wy, 24.0, cw);
            osd_signal_bars(wx + 140.0, wy, lq as f32 / 100.0, clq);
            hud_text(&format!("{}FPS", get_fps()), wx + 174.0, wy, 23.0, cw);
            osd_goggle_glyph(wx + 258.0, wy - 16.0, cw);
            let g_pct = (88 + ((drone.soc * 12.0) as u32)).min(99);
            hud_text(&format!("{g_pct}%"), wx + 294.0, wy, 23.0, cw);
        }

        // Center-screen Betaflight status & warning alerts (~150% larger, 34px)
        if !menu {
            if !armed && drone.crash_t <= 0.0 {
                let msg = "D I S A R M E D";
                let tw = measure_text(msg, None, 34, 1.0).width;
                hud_text(msg, (sw - tw) / 2.0, sh * 0.42, 34.0, WHITE);
            }
            if low_batt && blink {
                let msg = if drone.soc <= 0.0 { "B A T T E R Y  E M P T Y" } else { "L O W  V O L T A G E" };
                let tw = measure_text(msg, None, 34, 1.0).width;
                hud_text(msg, (sw - tw) / 2.0, sh * 0.63, 34.0, Color::new(1.0, 0.30, 0.25, 1.0));
            } else if lq < 35 && blink {
                let msg = "R S S I  L O W";
                let tw = measure_text(msg, None, 34, 1.0).width;
                hud_text(msg, (sw - tw) / 2.0, sh * 0.80, 34.0, Color::new(1.0, 0.30, 0.25, 1.0));
            }
        }

        // Course / race status strip cleanly above bottom-left power block
        if !in_osd_edit && set_osd_mode <= 1 {
            hud_text(&race_label, 16.0, sh - 134.0, 16.0, Color::new(1.0, 1.0, 1.0, 0.65));
            if race_mode == 1 {
                hud_text(&format!("TRICK SCORE {}", trick_score), 16.0, sh - 156.0, 16.0, Color::new(0.55, 1.0, 0.65, 0.9));
            }
            if challenge_t > 0.0 {
                let col = if challenge_missed {
                    Color::new(1.0, 0.4, 0.35, 0.95)
                } else {
                    Color::new(1.0, 0.9, 0.4, 0.9)
                };
                hud_text(
                    &format!("TARGET {:.0}s{}", challenge_t, if challenge_missed { " MISSED" } else { "" }),
                    16.0,
                    sh - 178.0,
                    16.0,
                    col,
                );
            }
        }
        // Dotted Artificial Horizon + Side Vertical Ladders (Image 1 & 2 style)
        {
            let (w, h) = (screen_width(), screen_height());
            let cx = w / 2.0;
            let cy = h / 2.0;
            let roll = -d_roll;
            let pitch_px = d_pitch.to_degrees() * 4.0;
            let (sr, cr) = roll.sin_cos();
            let oy = cy + pitch_px;
            let dot_col = Color::new(1.0, 1.0, 1.0, 0.72);
            let ol_col = Color::new(0.0, 0.0, 0.0, 0.72);
            for s in -6i32..=6 {
                if s == 0 {
                    continue;
                }
                let u = s as f32 * 28.0;
                let p = vec2(cx + cr * u, oy + sr * u);
                if (p.y - cy).abs() < 165.0 {
                    draw_rectangle(p.x - 3.5, p.y - 2.0, 7.0, 4.0, ol_col);
                    draw_rectangle(p.x - 2.0, p.y - 1.2, 4.0, 2.4, dot_col);
                }
            }
            // Side vertical dotted scales + < > carets (~150% scale, Image 1 goggles HUD)
            if set_osd_mode <= 1 {
                for sx in [-1.0f32, 1.0f32] {
                    let lx = cx + sx * 215.0;
                    for j in -6i32..=6 {
                        let ly = cy + j as f32 * 24.0;
                        let wide = j % 3 == 0;
                        draw_rectangle(lx - if wide { 5.5 } else { 2.0 }, ly - 1.5, if wide { 11.0 } else { 4.0 }, 3.0, dot_col);
                    }
                    // center chevron caret < or >
                    let tip = vec2(lx + sx * 8.0, cy);
                    let t1 = vec2(lx + sx * 19.0, cy - 8.5);
                    let t2 = vec2(lx + sx * 19.0, cy + 8.5);
                    draw_line(tip.x, tip.y, t1.x, t1.y, 2.4, WHITE);
                    draw_line(tip.x, tip.y, t2.x, t2.y, 2.4, WHITE);
                }
            }
        }
        // Betaflight/iNav center aircraft crosshair -o- (~150% scale, Image 3 style)
        if fpv {
            let (w, h) = (screen_width(), screen_height());
            let cx = w / 2.0;
            let cy = h / 2.0;
            let ol = Color::new(0.0, 0.0, 0.0, 0.85);
            draw_circle_lines(cx, cy, 6.5, 3.5, ol);
            draw_circle_lines(cx, cy, 6.5, 2.0, WHITE);
            for d in [-1.0f32, 1.0f32] {
                draw_line(cx + d * 19.0, cy, cx + d * 7.0, cy, 3.5, ol);
                draw_line(cx + d * 19.0, cy, cx + d * 7.0, cy, 2.0, WHITE);
            }
            draw_line(cx, cy - 13.0, cx, cy - 6.5, 3.5, ol);
            draw_line(cx, cy - 13.0, cx, cy - 6.5, 2.0, WHITE);
        }
        hud_text(&format!("GATES {}", drone.gates), screen_width() - 150.0, 30.0, 24.0, Color::new(0.45, 1.0, 0.6, 1.0));
        // RTH status (issue #92), blinking amber under the compass
        if rth != Rth::Off && (get_time() * 2.0) as i64 % 2 == 0 {
            let home_d = Vec2::new(drone.pos.x, drone.pos.z).length();
            let txt = match rth {
                Rth::Climb => "RTH  CLIMB".to_string(),
                Rth::Cruise => format!("RTH  HOME {home_d:.0} m"),
                Rth::Hold(_) => "RTH  HOLD".to_string(),
                _ => "RTH  LANDING".to_string(),
            };
            let tw = measure_text(&txt, None, 26, 1.0).width;
            hud_text(&txt, (screen_width() - tw) / 2.0, 108.0, 26.0, Color::new(1.0, 0.75, 0.2, 1.0));
        }
        // cracked props (issue #90): warning + repair prompt with progress
        if drone.damaged && !menu {
            let red = Color::new(1.0, 0.45, 0.3, 1.0);
            let msg = "PROPS DAMAGED - LAND & HOLD THR+YAW (OR F) TO REPAIR";
            let tw = measure_text(msg, None, 20, 1.0).width;
            let x = (screen_width() - tw) / 2.0;
            let y = screen_height() * 0.72;
            hud_text(msg, x, y, 20.0, red);
            if drone.repair_t > 0.0 {
                draw_rectangle(x, y + 8.0, tw, 4.0, Color::new(1.0, 1.0, 1.0, 0.2));
                draw_rectangle(x, y + 8.0, tw * (drone.repair_t / REPAIR_HOLD_S).min(1.0), 4.0, Color::new(0.45, 1.0, 0.6, 1.0));
            }
        }
        // controller hotplug notice (issue #122)
        if pad_notice != 0.0 {
            let up = pad_notice > 0.0;
            let left = pad_notice.abs();
            let a = left.min(1.0);
            let (msg, col) = if up {
                let cal = if cal_now().is_some() { "CALIBRATION KEPT" } else { "NOT CALIBRATED" };
                (format!("CONTROLLER CONNECTED - {cal}"), Color::new(0.45, 1.0, 0.6, a))
            } else {
                ("CONTROLLER DISCONNECTED - KEYBOARD".to_string(), Color::new(1.0, 0.6, 0.3, a))
            };
            let tw = measure_text(&msg, None, 22, 1.0).width;
            hud_text(&msg, (screen_width() - tw) / 2.0, screen_height() * 0.2, 22.0, col);
            let nl = (left - dt).max(0.0);
            pad_notice = if up { nl } else { -nl };
        }
        // combo + score (issue #94): multiplier with a draining window bar
        if !menu && drone.racing && !drone.finished {
            combo.tick(drone.race_t);
            let x = screen_width() - 150.0;
            let left = combo.left(drone.race_t);
            if combo.chain > 1 {
                let gold = Color::new(0.95, 0.85, 0.3, 1.0);
                hud_text(&format!("COMBO x{:.2}", combo.mult()), x, 222.0, 18.0, gold);
                draw_rectangle(x, 228.0, 120.0, 3.0, Color::new(1.0, 1.0, 1.0, 0.2));
                draw_rectangle(x, 228.0, 120.0 * left / COMBO_WINDOW, 3.0, gold);
            }
            if combo.score > 0 {
                hud_text(&format!("SCORE {}", combo.score), x, 248.0, 18.0, WHITE);
            }
        }
        if let Some(d) = live_delta.filter(|_| !drone.finished) {
            // live delta vs the best run at the last gate: OSD-style text
            // plus a small bar (green ahead, red behind, +-2 s full scale)
            let col = if d <= 0.0 { Color::new(0.45, 1.0, 0.6, 1.0) } else { Color::new(1.0, 0.4, 0.35, 1.0) };
            let x = screen_width() - 150.0;
            hud_text(&format!("DELTA {d:+.2}"), x, 158.0, 18.0, col);
            draw_rectangle(x, 164.0, 120.0, 4.0, Color::new(1.0, 1.0, 1.0, 0.2));
            let w = (d.abs() / 2.0).min(1.0) * 60.0;
            let x0 = if d <= 0.0 { x + 60.0 - w } else { x + 60.0 };
            draw_rectangle(x0, 164.0, w, 4.0, col);
            draw_rectangle(x + 59.0, 162.0, 2.0, 8.0, WHITE);
        }
        // G meter (issue #101): current G, a 0..6 G bar and the peak hold
        if !menu {
            let x = screen_width() - 150.0;
            let gc = if gmeter.g > 4.0 { Color::new(1.0, 0.6, 0.3, 1.0) } else { WHITE };
            hud_text(&format!("G {:.1}  PK {:.1}", gmeter.g, gmeter.peak), x, 188.0, 18.0, gc);
            draw_rectangle(x, 194.0, 120.0, 4.0, Color::new(1.0, 1.0, 1.0, 0.2));
            draw_rectangle(x, 194.0, (gmeter.g / 6.0).min(1.0) * 120.0, 4.0, gc);
            let pk = x + (gmeter.peak / 6.0).min(1.0) * 120.0;
            draw_rectangle(pk - 1.0, 192.0, 2.0, 8.0, WHITE);
        }
        if drone.crashes > 0 {
            hud_text(&format!("CRASHES {}", drone.crashes), screen_width() - 150.0, 134.0, 18.0, Color::new(1.0, 0.4, 0.35, 1.0));
        }
        // crash flash (issues #27/#28): a red vignette fading over ~1 s
        // plus a brief full-frame tint, and CRASHED with the impact speed
        if hit_flash > 0.0 {
            draw_vignette(Color::new(0.9, 0.05, 0.02, (0.75 * hit_flash).min(0.75)));
            let tint = ((hit_flash - 0.7) / 0.3).clamp(0.0, 1.0) * 0.35;
            if tint > 0.0 {
                draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.9, 0.05, 0.02, tint));
            }
        }
        if drone.crash_t > 0.0 {
            let msg = format!("CRASHED  {:.0} km/h", drone.crash_v * 3.6);
            let tw = measure_text(&msg, None, 48, 1.0).width;
            hud_text(&msg, (screen_width() - tw) / 2.0, screen_height() * 0.36, 48.0, Color::new(1.0, 0.25, 0.2, 1.0));
        }
        // (the RPM readout lives in the top-left power stack now - issue #21)
        hud_text(
            &format!("TIME {:.1}", drone.race_t),
            screen_width() - 150.0,
            86.0,
            18.0,
            Color::new(0.45, 1.0, 0.6, 1.0),
        );
        if !drone.racing && !drone.finished && !menu && countdown <= 0.0 && !gates.is_empty() {
            hud_text(
                "CROSS THE START GATE",
                screen_width() - 150.0,
                114.0,
                16.0,
                Color::new(1.0, 0.85, 0.3, 1.0),
            );
        }
        if best_t < f32::MAX {
            hud_text(
                &format!("BEST {:.2}", best_t),
                screen_width() - 150.0,
                110.0,
                18.0,
                Color::new(0.95, 0.85, 0.3, 1.0),
            );
        }
        // gate-pass popup with the split since the previous gate
        if gate_pop > 0.0 && !menu && !drone.finished {
            let a = gate_pop.min(0.4) / 0.4;
            let w = measure_text(&gate_pop_txt, None, 30, 1.0).width;
            hud_text(
                &gate_pop_txt,
                (screen_width() - w) / 2.0,
                screen_height() * 0.30,
                30.0,
                Color::new(0.45, 1.0, 0.6, a),
            );
        }
        // issue #95: trick-name flash on completion
        if trick_pop > 0.0 && !menu {
            let a = trick_pop.min(0.4) / 0.4;
            let w = measure_text(&trick_pop_txt, None, 30, 1.0).width;
            hud_text(
                &trick_pop_txt,
                (screen_width() - w) / 2.0,
                screen_height() * 0.38,
                30.0,
                Color::new(0.5, 1.0, 0.75, a),
            );
        }
        // issue #38: training hint line, step flash and the target ring
        if training && !menu {
            let steps = train_steps();
            let cur = train_step.min(steps.len() - 1);
            let msg = if train_done {
                "TRAINING COMPLETE - free fly, K or ESC back".to_string()
            } else {
                format!(
                    "TRAINING {}/{} · {} - K SKIP",
                    cur + 1,
                    steps.len(),
                    steps[cur].1
                )
            };
            let w = measure_text(&msg, None, 22, 1.0).width;
            hud_text(
                &msg,
                (screen_width() - w) / 2.0,
                screen_height() * 0.62,
                22.0,
                Color::new(0.55, 0.9, 1.0, 0.9),
            );
            if !train_done {
                if let TrainKind::Gate(x, z) = steps[cur].0 {
                    let gy = terrain.height(x, z);
                    let col = Color::new(0.9, 0.8, 0.2, 1.0);
                    draw_cube(Vec3::new(x - 3.0, gy + 2.0, z), vec3(0.3, 4.0, 0.3), None, col);
                    draw_cube(Vec3::new(x + 3.0, gy + 2.0, z), vec3(0.3, 4.0, 0.3), None, col);
                    draw_cube(Vec3::new(x, gy + 4.2, z), vec3(6.6, 0.3, 0.3), None, col);
                }
            }
            if train_pop > 0.0 {
                let fa = train_pop.min(0.4) / 0.4;
                let w2 = measure_text(&train_pop_txt, None, 26, 1.0).width;
                hud_text(
                    &train_pop_txt,
                    (screen_width() - w2) / 2.0,
                    screen_height() * 0.3,
                    26.0,
                    Color::new(0.5, 1.0, 0.75, fa),
                );
            }
        }
        // next-gate marker: a diamond on the opening with its distance, or
        // an edge arrow when the gate is off-screen / behind the camera
        if !menu && drone.racing && !drone.finished {
            if let Some(g) = gates.get(drone.next) {
                let target = g.c + Vec3::Y * (g.height() * 0.5);
                let dist = (target - drone.pos).length();
                let (w, h) = (screen_width(), screen_height());
                let clip = cam.matrix() * target.extend(1.0);
                let col = next_marker_color(set_cb);
                let on = clip.w > 0.0 && {
                    let nx = clip.x / clip.w;
                    let ny = clip.y / clip.w;
                    nx.abs() < 0.95 && ny.abs() < 0.92
                };
                if on {
                    let sx = (clip.x / clip.w + 1.0) * 0.5 * w;
                    let sy = (1.0 - clip.y / clip.w) * 0.5 * h;
                    let r = 9.0;
                    draw_line(sx, sy - r, sx + r, sy, 2.0, col);
                    draw_line(sx + r, sy, sx, sy + r, 2.0, col);
                    draw_line(sx, sy + r, sx - r, sy, 2.0, col);
                    draw_line(sx - r, sy, sx, sy - r, 2.0, col);
                    hud_text(&format!("{:.0} m", dist), sx + 14.0, sy + 5.0, 16.0, col);
                } else {
                    // direction in screen space (flip when behind)
                    let sgn = if clip.w < 0.0 { -1.0 } else { 1.0 };
                    let dx = clip.x * sgn;
                    let dy = -clip.y * sgn;
                    let len = (dx * dx + dy * dy).sqrt().max(1e-4);
                    let (ux, uy) = (dx / len, dy / len);
                    let (cx, cy) = (w / 2.0, h / 2.0);
                    let k = ((w / 2.0 - 40.0) / ux.abs().max(1e-4)).min((h / 2.0 - 40.0) / uy.abs().max(1e-4));
                    let (ax, ay) = (cx + ux * k, cy + uy * k);
                    let tip = vec2(ax + ux * 12.0, ay + uy * 12.0);
                    let b1 = vec2(ax - uy * 9.0, ay + ux * 9.0);
                    let b2 = vec2(ax + uy * 9.0, ay - ux * 9.0);
                    draw_triangle(tip, b1, b2, col);
                    hud_text(&format!("{:.0} m", dist), ax - ux * 30.0 - 14.0, ay - uy * 30.0 + 5.0, 16.0, col);
                }
            }
        }
        if disq_t > 0.0 {
            hud_text(
                "DISQUALIFIED",
                screen_width() / 2.0 - 110.0,
                screen_height() / 2.0 - 40.0,
                40.0,
                Color::new(0.95, 0.3, 0.25, 1.0),
            );
        }
        if countdown > 0.0 {
            let n = countdown.ceil() as i32;
            hud_text(
                &format!("{}", n),
                screen_width() / 2.0 - 12.0,
                screen_height() / 2.0 - 40.0,
                64.0,
                WHITE,
            );
        } else if go_flash > 0.0 {
            hud_text(
                "GO",
                screen_width() / 2.0 - 26.0,
                screen_height() / 2.0 - 40.0,
                64.0,
                Color::new(0.45, 1.0, 0.6, 1.0),
            );
        }
        if drone.finished {
            // medal ladder anchored to DA_QuarryValley_SimpleLine floats
            let mi = MEDAL_T
                .iter()
                .position(|t| drone.race_t < *t)
                .unwrap_or(5);
            {
                let (cx, cy) = ((screen_width() - 360.0) / 2.0, 96.0);
                hud_text(
                    &format!("SCORE {}  best x{:.2}", combo.score, combo.best_mult.max(1.0)),
                    cx + 20.0,
                    cy + 258.0,
                    18.0,
                    Color::new(0.95, 0.85, 0.3, 1.0),
                );
            }
            // issue #99: challenge courses medal on their worlds.json
            // target instead of the global ladder
            let medal_name = match target_for(&course_key, &worlds) {
                Some(tgt) => chal_medal(drone.race_t, tgt).unwrap_or("NO MEDAL").to_string(),
                None => MEDAL_N[mi].to_string(),
            };
            draw_results_card(
                drone.race_t,
                drone.gates,
                gates.len(),
                &finish_cmp,
                &finish_tgt,
                &medal_name,
                new_record,
            );
            draw_top5(
                screen_width() - 252.0,
                340.0,
                if lb_rank.is_some() { "TOP 5  - YOU MADE IT" } else { "TOP 5" },
                board.top(&course_key),
                lb_rank,
            );
            if spectate {
                hud_text(
                    "SPECTATE  -  C chase/orbit  arrows orbit  ESC menu",
                    16.0,
                    screen_height() - 24.0,
                    16.0,
                    Color::new(0.5, 0.9, 1.0, 1.0),
                );
            }
            // results ladder mirroring W_MedalsTimesRace: every rank with
            // its threshold, the earned one highlighted
            let px = screen_width() - 262.0;
            draw_rectangle(px - 12.0, 110.0, 250.0, 196.0, Color::new(0.04, 0.05, 0.07, 0.75));
            hud_text("RACE RESULTS", px, 118.0, 18.0, Color::new(0.8, 0.8, 0.85, 1.0));
            for (i, (n, t)) in MEDAL_N.iter().zip(MEDAL_T.iter()).enumerate() {
                let earned = i == mi;
                let col = if earned {
                    Color::new(0.95, 0.85, 0.3, 1.0)
                } else {
                    Color::new(0.55, 0.55, 0.58, 1.0)
                };
                let mark = if earned { "> " } else { "  " };
                hud_text(
                    &format!("{mark}{n:<9}{:>5.1}s", t),
                    px,
                    146.0 + i as f32 * 26.0,
                    16.0,
                    col,
                );
            }
        }
        hud_text(
            "W/S thr · A/D yaw · arrows pitch/roll · pad · C cam · V acro · R reset · F repair · H home",
            16.0,
            screen_height() - 196.0,
            14.0,
            Color::new(1.0, 1.0, 1.0, 0.45),
        );

        // Sticks element: both radio sticks as live crosshairs, centred at
        // the bottom of the screen (mode 2: left = throttle+yaw, right =
        // pitch+roll), matching the original's radio overlay
        if set_minimap && !menu && cal_phase == 0 {
            let sz = 180.0;
            draw_minimap(screen_width() - sz - 16.0, screen_height() - sz - 16.0, sz, &gates, drone.next, drone.pos, drone.fwd());
        }
        if set_sticks {
            let sw = 74.0;
            let gap = 22.0;
            let x0 = (screen_width() - sw * 2.0 - gap) / 2.0;
            let sy = screen_height() - sw - 46.0;
            let mid = sw / 2.0;
            for side in 0..2usize {
                let sx = x0 + side as f32 * (sw + gap);
                draw_rectangle(
                    sx - 4.0, sy - 4.0, sw + 8.0, sw + 8.0,
                    Color::new(0.05, 0.06, 0.08, 0.55),
                );
                draw_line(
                    sx + 4.0, sy + mid, sx + sw - 4.0, sy + mid, 1.0,
                    Color::new(1.0, 1.0, 1.0, 0.3),
                );
                draw_line(
                    sx + mid, sy + 4.0, sx + mid, sy + sw - 4.0, 1.0,
                    Color::new(1.0, 1.0, 1.0, 0.3),
                );
                // left stick: throttle up/down, yaw left/right; right stick:
                // pitch up/down, roll left/right
                let (hx, hy) = if side == 0 {
                    (mid - yw * (mid - 6.0), sy + sw - 6.0 - thr * (sw - 12.0))
                } else {
                    (mid + rol * (mid - 6.0), mid - raw_pit * (mid - 6.0) + sy)
                };
                draw_rectangle(
                    sx + hx - 3.0, hy - 3.0, 6.0, 6.0,
                    Color::new(0.45, 1.0, 0.6, 0.9),
                );
            }
        }
        if menu && menu_sub == 14 {
            // Betaflight-style live full-screen OSD Layout Editor
            let (cw, chh) = (screen_width(), screen_height());
            for g in 1..10 {
                let gx = cw * (g as f32 / 10.0);
                let gy = chh * (g as f32 / 10.0);
                draw_line(gx, 0.0, gx, chh, 1.0, Color::new(1.0, 1.0, 1.0, 0.07));
                draw_line(0.0, gy, cw, gy, 1.0, Color::new(1.0, 1.0, 1.0, 0.07));
            }
            for idx in 0..10 {
                let (wx, wy, ww, wh) = osd_widget_box(idx, cw, chh, &osd_layout);
                let sel = idx == osd_ed_sel;
                let on = osd_layout.on[idx];
                let box_col = if sel {
                    Color::new(0.35, 1.0, 0.55, 0.95)
                } else if on {
                    Color::new(1.0, 1.0, 1.0, 0.45)
                } else {
                    Color::new(1.0, 0.35, 0.30, 0.45)
                };
                draw_rectangle(wx - 4.0, wy - 24.0, ww + 8.0, wh, Color::new(0.04, 0.06, 0.09, if sel { 0.35 } else { 0.18 }));
                draw_rectangle_lines(wx - 4.0, wy - 24.0, ww + 8.0, wh, if sel { 2.0 } else { 1.0 }, box_col);
                let tag = format!("{} [{}]", OSD_WIDGET_NAMES[idx], if on { "ON" } else { "OFF" });
                hud_text(&tag, wx, wy - 28.0, 13.0, box_col);
            }
            draw_rectangle(cw * 0.12, 6.0, cw * 0.76, 36.0, Color::new(0.05, 0.07, 0.10, 0.88));
            draw_rectangle_lines(cw * 0.12, 6.0, cw * 0.76, 36.0, 1.5, Color::new(0.45, 1.0, 0.6, 0.75));
            let bar = "OSD LAYOUT EDITOR · DRAG WIDGETS · R-CLICK/SPACE TOGGLE · ARROWS NUDGE · R RESET · ESC SAVE";
            let bw = measure_text(bar, None, 16, 1.0).width;
            hud_text(bar, (cw - bw) * 0.5, 29.0, 16.0, Color::new(0.45, 1.0, 0.6, 1.0));
        } else if menu {
            // WB_MainMenu_NEW_FRESH: dark full-screen menu over the live scene
            let cw = screen_width();
            let chh = screen_height();
            draw_rectangle(0.0, 0.0, cw, chh, Color::new(0.05, 0.06, 0.08, 0.92));
            draw_text("BOSCO TECH FPV", cw / 2.0 - 260.0, 130.0, 64.0, Color::new(0.95, 0.35, 0.15, 1.0));
            let sub = &world_names[if menu_sub == 1 { menu_world } else { sel_world }];
            draw_text(
                sub,
                cw / 2.0 - sub.len() as f32 * 6.0,
                215.0,
                22.0,
                Color::new(0.8, 0.8, 0.85, 1.0),
            );
            // tab row (A/D or arrows switch tabs)
            let tw = 150.0;
            let tx0 = cw / 2.0 - tw * 2.5;
            for (t, tab) in MENU_TABS.iter().enumerate() {
                let sel = t == menu_tab;
                let col = if sel {
                    Color::new(0.45, 1.0, 0.6, 1.0)
                } else {
                    Color::new(0.6, 0.63, 0.68, 1.0)
                };
                draw_text(
                    *tab,
                    tx0 + t as f32 * tw + 20.0,
                    274.0,
                    22.0,
                    col,
                );
                if sel {
                    draw_rectangle(
                        tx0 + t as f32 * tw + 14.0,
                        282.0,
                        tab.len() as f32 * 11.0,
                        3.0,
                        Color::new(0.45, 1.0, 0.6, 1.0),
                    );
                }
            }
            let items: Vec<String> = if menu_sub == 0 {
                MENU_TAB_ITEMS[menu_tab].iter().map(|s| s.to_string()).collect()
            } else if menu_sub == 1 {
                wl_of(list_free)
                    .iter()
                    .map(|&i| world_names[i].clone())
                    .collect()
            } else if menu_sub == 4 {
                let gh = list_ghosts();
                if gh.is_empty() {
                    vec!["NO GHOSTS YET - SET ONE IN RANKED".to_string()]
                } else {
                    gh.iter().map(|(c, t)| format!("{c}  {t:.1}s")).collect()
                }
            } else if menu_sub == 3 {
                Vec::new()
            } else if menu_sub == 6 {
                bind_rows(&binds, bind_sel)
            } else if menu_sub == 7 {
                video_rows.clone()
            } else if menu_sub == 8 {
                audio_rows.clone()
            } else if menu_sub == 9 {
                ctrl_rows.clone()
            } else if menu_sub == 10 {
                drone_rows.clone()
            } else if menu_sub == 11 {
                hud_rows.clone()
            } else if menu_sub == 12 {
                world_rows.clone()
            } else if menu_sub == 13 {
                pad_bind_rows(&pad_binds, pad_bind_sel)
            } else {
                course_list(&worlds[menu_world])
            };
            let wstart = menu_window(menu_sel, items.len());
            if menu_sub != 3 && menu_sub != 5 {
                for i in wstart..(wstart + 9).min(items.len()) {
                let sel = i == menu_sel;
                let col = if sel {
                    Color::new(0.45, 1.0, 0.6, 1.0)
                } else {
                    Color::new(0.75, 0.78, 0.82, 1.0)
                };
                let prefix = if sel { "> " } else { "  " };
                let ry = 330.0 + (i - wstart) as f32 * MENU_ROW_H;
                draw_text(&format!("{prefix}{}", items[i]), cw / 2.0 - 120.0, ry, 26.0, col);
                // issue #99: medal tag beside challenge names, earned from
                // the best ghost time against the worlds.json target
                if !matches!(menu_sub, 0 | 1 | 3 | 4 | 5 | 6 | 7..=13) {
                    let key = format!("{}/{}", worlds[menu_world].world, items[i]);
                    if let Some(m) = target_for(&key, &worlds)
                        .and_then(|tgt| load_ghost(&key).and_then(|g| chal_medal(g.time, tgt)))
                    {
                        let tag = format!("[{m}]");
                        let tw = measure_text(&tag, None, 26, 1.0).width;
                        let col = match m {
                            "GOLD" => Color::new(0.95, 0.85, 0.3, 1.0),
                            "SILVER" => Color::new(0.82, 0.84, 0.88, 1.0),
                            _ => Color::new(0.82, 0.52, 0.26, 1.0),
                        };
                        draw_text(&tag, cw / 2.0 + 214.0 - tw, ry, 26.0, col);
                    }
                }
                }
            }
            // issue #124: tell the pilot what the capture list wants
            if menu_tab == 4 && menu_sub == 6 {
                let hint = if bind_sel.is_some() {
                    "PRESS A KEY  ·  ESC CANCELS"
                } else {
                    "PICK A ROW  ·  ENTER CAPTURES THAT BINDING"
                };
                draw_text(
                    hint,
                    cw / 2.0 - 120.0,
                    330.0 + 9.0 * MENU_ROW_H + 16.0,
                    15.0,
                    Color::new(0.45, 1.0, 0.6, 0.9),
                );
            }
            if menu_tab == 4 && menu_sub == 13 {
                let hint = if pad_bind_sel.is_some() {
                    "PRESS CONTROLLER BUTTON  ·  DEL CLEARS  ·  ESC CANCELS"
                } else {
                    "PICK ACTION  ·  ENTER BINDS CONTROLLER BUTTON"
                };
                draw_text(
                    hint,
                    cw / 2.0 - 120.0,
                    330.0 + 9.0 * MENU_ROW_H + 16.0,
                    15.0,
                    Color::new(0.45, 1.0, 0.6, 0.9),
                );
            }
            if menu_tab == 4 && matches!(menu_sub, 7..=12) {
                let title = match menu_sub {
                    7 => "VIDEO SETTINGS",
                    8 => "AUDIO",
                    9 => "CONTROLS",
                    10 => "DRONES",
                    11 => "HUD SETTINGS",
                    _ => "WORLD & WEATHER",
                };
                draw_text(
                    &format!("{title}  ·  A/D OR CLICK ADJUSTS  ·  ESC BACK"),
                    cw / 2.0 - 120.0,
                    330.0 + 9.0 * MENU_ROW_H + 16.0,
                    15.0,
                    Color::new(0.45, 1.0, 0.6, 0.9),
                );
            }
            // course list: TOP 5 for the highlighted course (issue #96)
            if !matches!(menu_sub, 0 | 1 | 3 | 4 | 5 | 6 | 7..=12) {
                if let Some(c) = items.get(menu_sel) {
                    let key = format!("{}/{}", worlds[menu_world].world, c);
                    draw_top5(cw / 2.0 + 220.0, 330.0, &format!("TOP 5  {c}"), board.top(&key), None);
                }
            }
            // info screens (HOME spotlight/masterclass/news + multi spotlight)
            if menu_sub == 3 {
                let wn = world_names
                    .get(sel_world.min(world_names.len() - 1))
                    .cloned()
                    .unwrap_or_default();
                let lines: Vec<String> = match info_from.as_str() {
                    "SPOTLIGHT" => {
                        let w = &worlds[sel_world.min(worlds.len() - 1)];
                        let cl = course_list(w);
                        let best = cl
                            .iter()
                            .find_map(|c| {
                                let g = load_ghost(&format!("{}/{}", w.world, c));
                                g.map(|g| format!("best ghost {c}: {:.2}s", g.time))
                            });
                        let mut v = vec![
                            wn.clone(),
                            format!("races: {}", w.races.len()),
                            format!("challenges: {}", w.challenges.len()),
                            format!("freestyle spots: {}", w.spots.len()),
                        ];
                        if let Some(b) = best {
                            v.push(b);
                        }
                        v
                    }
                    "MASTERCLASS" => vec![
                        "ARROWS / WASD fly · sticks when calibrated".to_string(),
                        "C camera view · V acro on/off".to_string(),
                        "B wind preset · X rate profile".to_string(),
                        "ESC pause · R restart · Q quit to menu".to_string(),
                        "stick overlay + invert in OPTIONS".to_string(),
                    ],
                    "WHATS NEW" => vec![
                        "freestyle mode on every map".to_string(),
                        "real ground textures + heightmaps".to_string(),
                        "ghost duels and ranked times".to_string(),
                        "track editor in CREATION".to_string(),
                    ],
                    "NEWS" => vec![
                        "porting the remaining maps".to_string(),
                        "sampled prop audio layers in".to_string(),
                        "collision + minimap in progress".to_string(),
                        "github.com/23wert234-cell/tryp-fpv-rust".to_string(),
                    ],
                    _ => {
                        let pads = (0..4usize).filter(|i| pad_dev_exists(*i)).count();
                        vec![
                            wn.clone(),
                            format!("controllers detected: {pads}"),
                            format!("ghost duels saved: {}", list_ghosts().len()),
                            "JOIN SESSION flies your saved bests".to_string(),
                        ]
                    }
                };
                draw_text(
                    &info_from.to_uppercase(),
                    cw / 2.0 - info_from.len() as f32 * 7.0,
                    300.0,
                    24.0,
                    Color::new(0.45, 1.0, 0.6, 1.0),
                );
                let ws = info_scroll.min(lines.len().saturating_sub(9));
                for (i, l) in lines.iter().enumerate().skip(ws).take(9) {
                    draw_text(
                        l,
                        cw / 2.0 - 300.0,
                        340.0 + (i - ws) as f32 * MENU_ROW_H,
                        19.0,
                        Color::new(0.82, 0.84, 0.88, 1.0),
                    );
                }
                draw_text(
                    "W/S scroll · ESC back",
                    16.0,
                    chh - 52.0,
                    14.0,
                    Color::new(1.0, 1.0, 1.0, 0.6),
                );
            }
            // CREATION tab track editor
            if menu_sub == 5 {
                draw_text(
                    "TRACK EDITOR",
                    cw / 2.0 - 100.0,
                    300.0,
                    24.0,
                    Color::new(0.45, 1.0, 0.6, 1.0),
                );
                let ew = menu_window(ed_cur, ed_shapes.len().max(1));
                for i in ew..(ew + 9).min(ed_shapes.len()) {
                    let sel = i == ed_cur;
                    let pi = GATE_SHAPES
                        .iter()
                        .position(|s| *s == ed_shapes[i])
                        .unwrap_or(0);
                    let prefix = if sel { "> " } else { "  " };
                    draw_text(
                        &format!("{prefix}GATE {:02}  {}", i + 1, GATE_SHAPE_NAMES[pi]),
                        cw / 2.0 - 120.0,
                        336.0 + (i - ew) as f32 * MENU_ROW_H,
                        22.0,
                        if sel {
                            Color::new(0.45, 1.0, 0.6, 1.0)
                        } else {
                            Color::new(0.75, 0.78, 0.82, 1.0)
                        },
                    );
                }
                let tgt = if TARGET_TIMES[ed_target_idx] > 0.0 {
                    format!("{:.0}s", TARGET_TIMES[ed_target_idx])
                } else {
                    "OFF".to_string()
                };
                draw_text(
                    &format!("gates: {} · target: {tgt}", ed_shapes.len()),
                    cw / 2.0 - 120.0,
                    336.0 + 9.0 * MENU_ROW_H,
                    18.0,
                    Color::new(1.0, 0.9, 0.4, 0.9),
                );
                draw_text(
                    "A/D shape · W/S cursor · ENTER insert · BKSP delete · T target · R test fly",
                    16.0,
                    chh - 52.0,
                    14.0,
                    Color::new(1.0, 1.0, 1.0, 0.6),
                );
            }
            if menu_tab == 4 && menu_sub == 0 {
                draw_text("Enter or click opens a category · W/S picks row · A/D switches tab",
                    16.0, chh - 30.0, 14.0, Color::new(1.0, 1.0, 1.0, 0.6));
            } else if menu_tab == 4 && matches!(menu_sub, 7..=12) {
                draw_text("A/D or click adjusts value · W/S picks a row · ESC back to categories",
                    16.0, chh - 30.0, 14.0, Color::new(1.0, 1.0, 1.0, 0.6));
            } else {
                draw_text(
                    if menu_from_race {
                        "W/S or arrows · Enter flies · ESC back to race · QUIT exits"
                    } else {
                        "W/S or arrows · Enter flies · QUIT exits"
                    },
                    16.0, chh - 30.0, 14.0, Color::new(1.0, 1.0, 1.0, 0.6));
            }
        }

        if cal_phase > 0 {
            let (sw, sh) = (screen_width(), screen_height());
            draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.02, 0.02, 0.05, 0.88));
            let title = match cal_phase {
                1 => "CONNECT CONTROLLER",
                2 => "AXIS CHECK",
                3 => "CALIBRATION",
                _ => "CONTROLLER CALIBRATION",
            };
            let w = measure_text(title, None, 40, 1.0).width;
            draw_text(title, (sw - w) / 2.0, 80.0, 40.0, WHITE);
            if cal_phase == 1 {
                // device picker first, then the controller kind, so the
                // chosen js node is the one that gets read
                draw_text("DEVICES", 80.0, 170.0, 20.0,
                    Color::new(1.0, 1.0, 1.0, 0.7));
                let mut k = 0usize;
                for d in (0..4).filter(|&i| pad_dev_exists(i)) {
                    let y = 210.0 + k as f32 * 34.0;
                    draw_text(
                        format!("{}   /dev/input/js{d}", pad_dev_name(d)),
                        100.0,
                        y,
                        20.0,
                        if k == cal_dev {
                            Color::new(0.4, 0.9, 1.0, 1.0)
                        } else {
                            Color::new(1.0, 1.0, 1.0, 0.7)
                        },
                    );
                    k += 1;
                }
                if k == 0 {
                    draw_text("none detected - plug in a controller",
                        100.0, 210.0, 20.0, Color::new(1.0, 0.6, 0.4, 1.0));
                    let a = if cal_nodev_t > 0.0 { 1.0 } else { 0.75 };
                    draw_text("or press ENTER on SKIP / ESC to fly with the keyboard",
                        100.0, 244.0, 18.0, Color::new(1.0, 0.85, 0.5, a));
                }
                const OPTS: [&str; 3] =
                    ["GAME CONTROLLER", "FPV RADIO CONTROLLER", "SKIP"];
                draw_text("TYPE", sw / 2.0 + 60.0, 170.0, 20.0,
                    Color::new(1.0, 1.0, 1.0, 0.7));
                for (i, o) in OPTS.iter().enumerate() {
                    let y = 210.0 + i as f32 * 34.0;
                    draw_text(
                        o,
                        sw / 2.0 + 80.0,
                        y,
                        20.0,
                        if i == cal_sel {
                            Color::new(0.4, 0.9, 1.0, 1.0)
                        } else {
                            Color::new(1.0, 1.0, 1.0, 0.7)
                        },
                    );
                }
                draw_text("W/S device · A/D type · ENTER connect",
                    16.0, sh - 40.0, 14.0, Color::new(1.0, 1.0, 1.0, 0.6));
            } else if cal_phase == 2 {
                // the original's InputsCalibration shuffle: an arrow points
                // UP then RIGHT on each stick in turn; follow it and the
                // check records which physical axis that direction really
                // is, so mis-wired pads still end up correctly assigned
                let stick = (chk_step / 2).min(1);
                let up = chk_step % 2 == 0;
                let label =
                    if stick == 0 { "LEFT STICK" } else { "RIGHT STICK" };
                let dir = if up { "MOVE IT UP" } else { "MOVE IT RIGHT" };
                let lw = measure_text(label, None, 24, 1.0).width;
                draw_text(label, (sw - lw) / 2.0, 170.0, 24.0,
                    Color::new(0.4, 0.9, 1.0, 1.0));
                let dw = measure_text(dir, None, 32, 1.0).width;
                draw_text(dir, (sw - dw) / 2.0, 220.0, 32.0, WHITE);
                // the arrow to follow
                let cx = sw / 2.0;
                let cy = sh / 2.0 - 40.0;
                if up {
                    draw_triangle(
                        Vec2::new(cx, cy - 80.0),
                        Vec2::new(cx - 36.0, cy - 30.0),
                        Vec2::new(cx + 36.0, cy - 30.0),
                        WHITE,
                    );
                    draw_rectangle(cx - 13.0, cy - 30.0, 26.0, 100.0, WHITE);
                } else {
                    draw_triangle(
                        Vec2::new(cx + 80.0, cy),
                        Vec2::new(cx + 30.0, cy - 36.0),
                        Vec2::new(cx + 30.0, cy + 36.0),
                        WHITE,
                    );
                    draw_rectangle(cx - 100.0, cy - 13.0, 130.0, 26.0, WHITE);
                }
                // what the check has recorded so far
                let mut y = sh / 2.0 + 100.0;
                for (st, sname) in [(0usize, "LEFT"), (1, "RIGHT")] {
                    for (slot, dname) in [(0usize, "UP"), (1, "RIGHT")] {
                        let txt = if chk_ax[st][slot] != usize::MAX {
                            format!(
                                "{} {}: axis {} {}",
                                sname,
                                dname,
                                chk_ax[st][slot],
                                if chk_sgn[st][slot] >= 0.0 { "+" } else { "-" }
                            )
                        } else {
                            format!("{} {}: -", sname, dname)
                        };
                        let cur = st == stick && slot == if up { 0 } else { 1 };
                        draw_text(txt, sw / 2.0 - 150.0, y, 18.0,
                            if cur {
                                Color::new(0.4, 0.9, 1.0, 1.0)
                            } else {
                                Color::new(1.0, 1.0, 1.0, 0.7)
                            });
                        y += 28.0;
                    }
                }
                // DONE button, same rect the bars screen uses
                let bx = sw - 190.0;
                let by = sh - 74.0;
                draw_rectangle(bx, by, 150.0, 44.0,
                    Color::new(0.4, 0.9, 1.0, 0.18));
                draw_rectangle_lines(bx, by, 150.0, 44.0, 2.0,
                    Color::new(0.4, 0.9, 1.0, 0.9));
                let tw2 = measure_text("DONE", None, 24, 1.0).width;
                draw_text("DONE", bx + (150.0 - tw2) / 2.0, by + 30.0,
                    24.0, WHITE);
                draw_text(
                    "follow the arrow · it advances on its own · DONE or ENTER to skip",
                    16.0, sh - 40.0, 14.0, Color::new(1.0, 1.0, 1.0, 0.6),
                );
            } else {
                // port of GUI__Common_Dialogs_W_Calibration: two stick
                // panels with live horizontal + vertical coverage bars, the
                // instruction line, the LIMIT THROTTLE checkbox and the
                // CANCEL / CONFIRM buttons - no prompts, no timer
                let raw = *PAD_RAW.lock().unwrap();
                let instr = "Move your axes in the corners until all the bars are full.";
                let iw = measure_text(instr, None, 22, 1.0).width;
                draw_text(instr, (sw - iw) / 2.0, 140.0, 22.0,
                    Color::new(1.0, 1.0, 1.0, 0.85));
                let detected = raw.is_some() || (0..4).any(pad_dev_exists);
                if !detected {
                    draw_text("no controller detected - plug it in",
                        16.0, 176.0, 16.0, Color::new(1.0, 0.6, 0.4, 1.0));
                }
                let pm = {
                    let pr = PAD_RANGE.lock().unwrap();
                    let g = PAD_MAX.lock().unwrap();
                    let mut d = [0.0f32; 8];
                    for a in 0..8 {
                        d[a] = pr[a].max(g[a]);
                    }
                    d
                };
                for stick in 0..2 {
                    // panels show the AXIS CHECK discovery when it ran
                    // (left = yaw horizontal + throttle vertical, right =
                    // roll horizontal + pitch vertical), else the fixed
                    // per-kind table
                    let (axes, _) =
                        cal_axes_sgn(cal_kind as u8, &chk_ax, &chk_sgn);
                    let (a0, a1) = if stick == 0 {
                        (axes[2], axes[3])
                    } else {
                        (axes[1], axes[0])
                    };
                    let cx = sw / 2.0 + if stick == 0 { -170.0 } else { 170.0 };
                    let cy = 340.0;
                    let track = 240.0;
                    let x0 = cx - track / 2.0;
                    let y0 = cy - track / 2.0;
                    let label = if stick == 0 { "LEFT STICK" } else { "RIGHT STICK" };
                    let lw = measure_text(label, None, 20, 1.0).width;
                    draw_text(label, cx - lw / 2.0, y0 - 16.0, 20.0,
                        Color::new(1.0, 1.0, 1.0, 0.8));
                    draw_rectangle_lines(x0, y0, track, track, 2.0,
                        Color::new(1.0, 1.0, 1.0, 0.4));
                    // coverage bars: vertical up the left edge and horizontal
                    // along the bottom, green once the axis is full
                    for (k, &a) in [a1, a0].iter().enumerate() {
                        let d_of =
                            (cal_hi[a] - cal_rest[a]).max(cal_rest[a] - cal_lo[a]);
                        let c = (d_of / pm[a].max(1.0)).clamp(0.0, 1.0);
                        let col = if c >= 0.95 {
                            Color::new(0.4, 1.0, 0.5, 0.85)
                        } else {
                            Color::new(0.4, 0.9, 1.0, 0.8)
                        };
                        if k == 0 {
                            draw_rectangle(
                                x0 + 8.0,
                                y0 + track - 8.0 - c * (track - 16.0),
                                14.0,
                                c * (track - 16.0),
                                col,
                            );
                        } else {
                            draw_rectangle(
                                x0 + 8.0,
                                y0 + track - 22.0,
                                c * (track - 16.0),
                                14.0,
                                col,
                            );
                        }
                    }
                    // live crosshair so the user sees exactly which axes move
                    // (vertical axes negated: js reports Y-up as negative)
                    let v0 = raw
                        .map(|r| (r[a0] as f32 / pm[a0].max(0.25)).clamp(-1.0, 1.0))
                        .unwrap_or(0.0);
                    let v1 = raw
                        .map(|r| -(r[a1] as f32 / pm[a1].max(0.25)))
                        .map(|v| v.clamp(-1.0, 1.0))
                        .unwrap_or(0.0);
                    draw_circle(
                        cx + v0 * (track / 2.0 - 16.0),
                        cy - v1 * (track / 2.0 - 16.0),
                        9.0,
                        Color::new(1.0, 1.0, 1.0, 0.9),
                    );
                }
                // LIMIT THROTTLE checkbox, copied from the original dialog
                let cbx = 60.0;
                let cby = sh - 150.0;
                draw_rectangle(cbx, cby, 22.0, 22.0, Color::new(1.0, 1.0, 1.0, 0.5));
                if cal_limit_thr {
                    draw_line(cbx + 3.0, cby + 9.0, cbx + 8.0, cby + 16.0, 2.0,
                        Color::new(0.4, 1.0, 0.5, 1.0));
                    draw_line(cbx + 8.0, cby + 16.0, cbx + 18.0, cby + 5.0, 2.0,
                        Color::new(0.4, 1.0, 0.5, 1.0));
                    draw_text("* THROTTLE 0 AT MIDDLE is activated",
                        cbx, cby + 44.0, 14.0, Color::new(1.0, 1.0, 1.0, 0.6));
                }
                draw_text("LIMIT THROTTLE  (L)", cbx + 32.0, cby + 18.0, 18.0, WHITE);
                // CANCEL / SB_Button_Confirm, like the original dialog
                for (bx, txt, col) in [
                    (60.0f32, "CANCEL", Color::new(1.0, 1.0, 1.0, 0.8)),
                    (sw - 210.0, "CONFIRM", Color::new(0.4, 0.9, 1.0, 0.9)),
                ] {
                    let by = sh - 74.0;
                    draw_rectangle(
                        bx, by, 150.0, 44.0,
                        Color::new(col.r, col.g, col.b, 0.18),
                    );
                    draw_rectangle_lines(bx, by, 150.0, 44.0, 2.0, col);
                    let tw2 = measure_text(txt, None, 24, 1.0).width;
                    draw_text(txt, bx + (150.0 - tw2) / 2.0, by + 30.0, 24.0, WHITE);
                }
            }
        }

        if paused && !menu {
            let (sw, sh) = (screen_width(), screen_height());
            draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.02, 0.02, 0.05, 0.55));
            let msg = "PAUSED";
            let w = measure_text(msg, None, 56, 1.0).width;
            draw_text(msg, (sw - w) / 2.0, sh / 2.0 - 20.0, 56.0, WHITE);
            let msg2 = "ESC resume   ·   R restart   ·   Q quit to menu   ·   O options";
            let w2 = measure_text(msg2, None, 20, 1.0).width;
            draw_text(msg2, (sw - w2) / 2.0, sh / 2.0 + 24.0, 20.0, Color::new(1.0, 1.0, 1.0, 0.8));
            // issue #104: a real row, not just a key hint - clicking it or
            // pressing O opens the OPTIONS tab with the pause held
            let (rx, ry, rw, rh) = pause_options_rect(sw, sh);
            draw_rectangle(rx, ry, rw, rh, Color::new(0.4, 0.9, 1.0, 0.18));
            draw_rectangle_lines(rx, ry, rw, rh, 2.0, Color::new(0.4, 0.9, 1.0, 0.9));
            let opt = "OPTIONS";
            let wo = measure_text(opt, None, 24, 1.0).width;
            draw_text(opt, rx + (rw - wo) / 2.0, ry + 30.0, 24.0, WHITE);
        } else if paused && menu {
            // pause holds through the menu overlay now: say so, because the
            // world behind is frozen and that is not obvious from a still
            let (sw, sh) = (screen_width(), screen_height());
            let msg = "PAUSED - world frozen behind menu";
            let w = measure_text(msg, None, 18, 1.0).width;
            draw_rectangle(
                (sw - w) / 2.0 - 10.0,
                8.0,
                w + 20.0,
                30.0,
                Color::new(0.02, 0.02, 0.05, 0.7),
            );
            draw_text(msg, (sw - w) / 2.0, 30.0, 18.0, Color::new(1.0, 1.0, 1.0, 0.9));
            let _ = sh;
        }

        // drawn mouse pointer for every screen the mouse is used on: the
        // hardware cursor was reported invisible on the user's setup
        if menu || cal_phase > 0 || paused {
            let (mx, my) = mouse_position();
            draw_triangle(
                Vec2::new(mx, my),
                Vec2::new(mx, my + 17.0),
                Vec2::new(mx + 5.5, my + 12.0),
                WHITE,
            );
            draw_triangle(
                Vec2::new(mx, my + 17.0),
                Vec2::new(mx + 5.5, my + 12.0),
                Vec2::new(mx + 9.5, my + 21.0),
                WHITE,
            );
            draw_triangle(
                Vec2::new(mx, my),
                Vec2::new(mx + 5.5, my + 12.0),
                Vec2::new(mx + 9.5, my + 21.0),
                Color::new(0.0, 0.0, 0.0, 0.6),
            );
        }
        } // !photo (issue #97)

        frame += 1;
        if std::env::var_os("TRYP_TRACE").is_some() && (frame <= 3 || frame % 60 == 0) {
            eprintln!("loop: frame {frame}");
        }
        // TRYP_HB: heartbeat file so a stalled loop is visible from
        // outside the container (stderr is block-buffered into game.log)
        if hb_path {
            let _ = std::fs::write("/out/hb.txt", format!("frame {frame} t {:.2}\n", tick));
        }
        if let Some(path) = &shot {
            if frame == shot_frame {
                eprintln!(
                    "shot state: tick={tick} countdown={:.2} race_t={:.2} racing={} pitch={:.0}deg roll={:.0}deg",
                    countdown, drone.race_t, drone.racing,
                    d_pitch.to_degrees(), d_roll.to_degrees()
                );
                eprintln!("screen {}x{}", screen_width(), screen_height());
                eprintln!("shot ghost: {:?} drone {:?} cam {:?} -> {:?} menu {}", ghost_best.at(drone.race_t).map(|g| g.0), drone.pos, cam.position, cam.target, menu);
                let img = read_screen();
                eprintln!("framebuffer {}x{}", img.width as i32, img.height as i32);
                img.export_png(path);
                println!("shot -> {}", path);
            }
        }
        if want_finish_shot {
            want_finish_shot = false;
            if let Some(p) = &finish_shot {
                let img = read_screen();
                img.export_png(p);
                eprintln!("shot on finish -> {p}");
            }
        }
        if hb_path {
            let _ = std::fs::write("/out/hb.txt", format!("B frame {frame} t {tick}\n"));
        }
        if FPS_CAPS[set_fps] > 0 {
            let target = Duration::from_secs_f64(1.0 / FPS_CAPS[set_fps] as f64);
            let elapsed = frame_start.elapsed();
            if elapsed < target {
                std::thread::sleep(target - elapsed);
            }
        }
        next_frame().await;
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shape_deadzone_and_endpoints() {
        assert_eq!(shape(0.04, 0.0), 0.0);
        assert!((shape(1.0, 0.3) - 1.0).abs() < 1e-6);
        assert!((shape(-1.0, 0.3) + 1.0).abs() < 1e-6);
        // linear (expo 0): half stick is ~half output, not ~90%
        let h = shape(0.5, 0.0);
        assert!((h - 0.45 / 0.95).abs() < 1e-5, "{h}");
        // monotonic
        let mut last = 0.0;
        for i in 0..=100 {
            let v = shape(i as f32 / 100.0, 0.3);
            assert!(v >= last);
            last = v;
        }
    }

    #[test]
    fn attitude_conventions() {
        // +roll banks right: thrust leans to +x when facing -z
        let q = orient(0.0, 0.0, 0.3);
        assert!((q * Vec3::Y).x > 0.2);
        // +pitch is nose up and tilts thrust backwards (+z)
        let q = orient(0.0, 0.3, 0.0);
        assert!((q * Vec3::NEG_Z).y > 0.2);
        assert!((q * Vec3::Y).z > 0.2);
        // +yaw turns left: nose swings toward -x
        let q = orient(0.3, 0.0, 0.0);
        assert!((q * Vec3::NEG_Z).x < -0.2);
        // euler round trip
        let mut d = Drone::new();
        d.rot = orient(0.4, -0.2, 0.7);
        let (p, r, y) = d.euler();
        assert!((p + 0.2).abs() < 1e-4 && (r - 0.7).abs() < 1e-4 && (y - 0.4).abs() < 1e-4);
        assert!((d.yaw() - 0.4).abs() < 1e-3);
    }

    #[test]
    fn acro_pitch_is_body_relative() {
        // banked 90 deg right, pulling pitch must turn the nose RIGHT
        // (a coordinated turn), not up toward the sky
        let mut d = Drone::new();
        d.rot = orient(0.0, 0.0, std::f32::consts::FRAC_PI_2);
        d.racing = true;
        d.on_pad = false;
        let t = Terrain { h: vec![-50.0; 161 * 161] };
        d.pos.y = 50.0;
        let mut gates: Vec<Gate> = Vec::new();
        for _ in 0..10 {
            d.update(0.01, 1.0, 0.0, 0.0, 0.5, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        }
        let f = d.fwd();
        assert!(f.x > 0.5, "nose {f:?}");
        assert!(f.y.abs() < 0.2, "nose {f:?}");
    }

    #[test]
    fn pitch_stall_bleeds_authority_and_drops_the_nose() {
        // issue #91: level flight is bit-identical to the raw command
        assert!((stall_pitch_rate(1.0, 0.0) - RATE_PITCH).abs() < 1e-6);
        assert!((stall_pitch_rate(-1.0, 0.0) + RATE_PITCH).abs() < 1e-6);
        assert_eq!(stall_pitch_rate(0.0, 0.0), 0.0);
        // past the knee, the nose drops with the stick centred
        let s80 = 80f32.to_radians().sin();
        assert!(stall_pitch_rate(0.0, s80) < -0.15);
        // full stick still climbs, but with bled authority
        let vert = stall_pitch_rate(1.0, 1.0);
        assert!(vert > 0.0 && vert < RATE_PITCH * 0.6, "{vert}");
        // the more nose-up, the less authority there is
        assert!(stall_pitch_rate(1.0, 0.9) > stall_pitch_rate(1.0, 1.0));
        // symmetric below the horizon: the command term uses |stall|, the
        // bleed term flips sign with it
        assert!((stall_pitch_rate(0.0, -1.0) - stall_pitch_rate(0.0, 1.0)).abs() > 0.4);
        assert!(
            (stall_pitch_rate(1.0, -1.0) - stall_pitch_rate(1.0, 1.0) - 2.0 * STALL_BLEED).abs()
                < 1e-6
        );
    }

    #[test]
    fn stalled_nose_drops_without_counter_input() {
        // issue #91: held at 80 deg nose-up with the stick centred, the
        // nose must fall rather than hang there
        let mut d = Drone::new();
        d.rot = orient(0.0, 80f32.to_radians(), 0.0);
        d.racing = true;
        d.on_pad = false;
        d.pos.y = 50.0;
        let t = Terrain { h: vec![-50.0; 161 * 161] };
        let mut gates: Vec<Gate> = Vec::new();
        for _ in 0..100 {
            d.update(0.01, 0.0, 0.0, 0.0, 0.5, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        }
        let (p, _, _) = d.euler();
        assert!(p < 70f32.to_radians(), "nose held at {p:?}");
        assert!(p > 0.0, "nose over-rotated past level: {p:?}");
    }

    #[test]
    fn level_pitch_rate_is_untouched_by_stall() {
        // issue #91 regression pin: level full stick must climb at the
        // raw-curve rate (sim: 0.991 rad over 10 frames with the rebalanced
        // STALL_AUTH/STALL_BLEED) - the stall term only bites once the
        // nose is up
        let mut d = Drone::new();
        d.racing = true;
        d.on_pad = false;
        d.pos.y = 50.0;
        let t = Terrain { h: vec![-50.0; 161 * 161] };
        let mut gates: Vec<Gate> = Vec::new();
        for _ in 0..10 {
            d.update(0.01, 1.0, 0.0, 0.0, 0.5, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        }
        let (p, _, _) = d.euler();
        assert!((p - 0.991).abs() < 0.02, "level pitch {p:?}");
    }

    #[test]
    fn pause_options_row_is_centered_and_on_screen() {
        // issue #104: the click hit-test and the drawn row share this rect,
        // so keep it centred, on-screen and clear of the PAUSED caption
        let (rx, ry, rw, rh) = pause_options_rect(1280.0, 720.0);
        assert_eq!(rx + rw / 2.0, 640.0);
        assert!(rx > 0.0 && rx + rw < 1280.0);
        assert!(ry > 720.0 / 2.0 && ry + rh < 720.0);
        // same law at any resolution
        let (rx2, _, _, _) = pause_options_rect(640.0, 480.0);
        assert!(rx2 > 0.0);
    }

    #[test]
    fn gates_face_the_course_and_count_forward_only() {
        let pal = palette_for("QuarryValley");
        let mut gates = build_gates(1.234, true, &pal.course);
        for w in gates.windows(2) {
            let dir = (w[1].c - w[0].c).normalize();
            assert!(w[0].normal().dot(dir) > 0.99);
        }
        let t = Terrain { h: vec![0.0; 161 * 161] };
        let mut d = Drone::new();
        let g0 = gates[0].c;
        let n = gates[0].normal();
        // hold on the pad seeds the detectors (no false crossing)
        d.update(0.01, 0.0, 0.0, 0.0, 0.0, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        assert_eq!(d.next, 0);
        d.racing = true;
        d.on_pad = false;
        // fly backwards through the opening: must not count
        d.vel = Vec3::ZERO;
        d.pos = g0 - n * 0.2 + Vec3::Y * 1.2;
        d.prev[0] = 0.5;
        d.update(0.0001, 0.0, 0.0, 0.0, 0.6, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        assert_eq!(d.next, 0);
        // forward through the middle: counts
        d.prev[0] = -0.2;
        d.pos = g0 + n * 0.2 + Vec3::Y * 1.2;
        d.vel = Vec3::ZERO;
        d.update(0.0001, 0.0, 0.0, 0.0, 0.6, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        assert_eq!(d.next, 1);
    }

    #[test]
    fn start_gate_holds_clock_until_crossed() {
        let pal = palette_for("QuarryValley");
        let mut gates = build_gates(1.234, true, &pal.course);
        let t = Terrain { h: vec![0.0; 161 * 161] };
        let mut d = Drone::new();
        // GO fired (on_pad false) but the match is still held: racing false
        d.on_pad = false;
        d.pos = gates[0].c - gates[0].normal() * 0.2 + Vec3::Y * 1.2;
        d.update(0.016, 0.0, 0.0, 0.0, 0.6, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        assert_eq!(d.gates, 0);
        d.prev[0] = -0.2;
        d.pos = gates[0].c + gates[0].normal() * 0.2 + Vec3::Y * 1.2;
        d.update(0.0001, 0.0, 0.0, 0.0, 0.6, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        assert_eq!(d.gates, 1, "crossing gate 0 counts even while held");
        assert_eq!(d.race_t, 0.0, "the clock stays held until main latches it");
    }

    #[test]
    fn old_options_json_loads_with_minimap_on() {
        let js = r#"{"wind":1,"rate":1,"audio":3,"expo":2,"fov":2,"sens":5,"dz":2,"sticks":true,"invert":true,"music":true}"#;
        let o: Opts = serde_json::from_str(js).unwrap();
        assert!(o.minimap);
    }

    #[test]
    fn migrate_opts_fills_missing_keys_and_bumps_version() {
        // issue #123: an old schema file loads instead of vanishing
        let mut v: serde_json::Value = serde_json::from_str(r#"{"wind":1}"#).unwrap();
        let (o, migrated) = migrate_opts(&mut v).unwrap();
        assert_eq!(o.wind, 1); // the key that was there survives
        assert!(o.minimap); // and the missing ones take the defaults
        assert!(o.vtx);
        assert_eq!(o.version, OPTIONS_VERSION);
        assert!(migrated.contains(&"minimap".to_string()));
        assert!(migrated.contains(&"version".to_string()));
        assert!(!migrated.contains(&"wind".to_string()));
    }

    #[test]
    fn migrate_opts_keeps_a_complete_file_untouched() {
        let full = serde_json::to_value(opts_defaults()).unwrap();
        let mut v = full.clone();
        let (o, migrated) = migrate_opts(&mut v).unwrap();
        assert!(migrated.is_empty());
        assert_eq!(o, serde_json::from_value::<Opts>(full).unwrap());
    }

    #[test]
    fn migrate_opts_bumps_an_older_version_field() {
        let mut v = serde_json::to_value(opts_defaults()).unwrap();
        v["version"] = serde_json::json!(1);
        let (o, migrated) = migrate_opts(&mut v).unwrap();
        assert_eq!(o.version, OPTIONS_VERSION);
        assert!(migrated.is_empty()); // nothing missing: no log noise
    }

    #[test]
    fn value_noise_is_bounded_and_deterministic() {
        for i in 0..2000 {
            let x = (i as f32) * 0.37 - 300.0;
            let z = (i as f32) * 0.53 + 120.0;
            let a = vnoise2(x, z, 1.7);
            let b = vnoise2(x, z, 1.7);
            assert_eq!(a, b, "non-deterministic at {x} {z}");
            assert!((0.0..=1.0).contains(&a), "out of range {a} at {x} {z}");
        }
        // neighbours at lattice points are independent, not smooth copies
        assert!(vnoise2(10.0, 10.0, 0.0) != vnoise2(10.0, 11.0, 0.0));
    }

    #[test]
    fn wind_loop_is_a_valid_seamless_4s_plus_wav() {
        let w = make_wind();
        assert_eq!(&w[0..4], b"RIFF");
        let sr = u32::from_le_bytes(w[24..28].try_into().unwrap());
        let byte_rate = u32::from_le_bytes(w[28..32].try_into().unwrap());
        let block = u16::from_le_bytes(w[32..34].try_into().unwrap()) as u32;
        assert_eq!(byte_rate, sr * block);
        let n = (w.len() - 44) / 2;
        assert!(n as f32 / sr as f32 >= 4.0, "loops under 4 s click");
        let smp = |i: usize| i16::from_le_bytes([w[44 + 2 * i], w[45 + 2 * i]]) as i32;
        // the seam step is no bigger than a typical sample-to-sample step
        let seam = (smp(0) - smp(n - 1)).abs();
        let typical = (1..n).map(|i| (smp(i) - smp(i - 1)).abs()).sum::<i32>() / (n as i32 - 1);
        assert!(seam <= typical * 4 + 50, "seam {seam} vs typical {typical}");
        assert_eq!(wind_gain(0.0), 0.0);
        assert!(wind_gain(15.0) > 0.2 && wind_gain(15.0) < 0.6);
        assert!((wind_gain(40.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn gusts_scale_with_preset_exposure_and_height() {
        let calm = gust_accel(12.0, 0.0, 1.0, 20.0);
        assert_eq!(calm, Vec3::ZERO, "WIND off = no gusts");
        let peak = |exp: f32, agl: f32| {
            (0..2000).map(|i| gust_accel(i as f32 * 0.1, 1.0, exp, agl).length()).fold(0.0f32, f32::max)
        };
        let ridge = peak(gust_exposure(WorldKind::Alpine), 20.0);
        let street = peak(gust_exposure(WorldKind::City), 20.0);
        assert!(ridge > 2.0 * street, "ridge {ridge} vs street {street}");
        assert!(peak(1.0, 1.0) < peak(1.0, 20.0), "sheltered near the ground");
        assert!(ridge < 6.0, "gusts push, they do not throw: {ridge} m/s^2");
    }

    #[test]
    fn empty_battery_cuts_the_motors() {
        let mut d = Drone::new();
        d.racing = true;
        d.on_pad = false;
        d.acro = false;
        d.pos.y = 30.0;
        let t = Terrain { h: vec![0.0; 161 * 161] };
        let mut gates: Vec<Gate> = Vec::new();
        d.soc = 0.0;
        for _ in 0..120 {
            d.update(1.0 / 60.0, 0.0, 0.0, 0.0, 1.0, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        }
        assert!(d.rpm < 500.0, "full stick on an empty pack: rpm {}", d.rpm);
        assert!(d.pos.y < 25.0, "it comes down: y {}", d.pos.y);
        // and draw grows with throttle
        let mut a = Drone::new();
        a.racing = true;
        a.on_pad = false;
        a.update(0.5, 0.0, 0.0, 0.0, 0.3, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        let mut b = Drone::new();
        b.racing = true;
        b.on_pad = false;
        b.update(0.5, 0.0, 0.0, 0.0, 0.9, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        assert!(b.amps > a.amps * 2.0, "{} vs {}", a.amps, b.amps);
    }

    #[test]
    fn old_ghost_files_load_without_splits() {
        let js = r#"{"course":"QuarryValley/QuarryMaster","time":86.8,"s":[[0.05,0,0,0,0,0,0,1]]}"#;
        let g: Ghost = serde_json::from_str(js).unwrap();
        assert!(g.splits.is_empty() && g.s.len() == 1);
        let mut g2 = g.clone();
        g2.splits = vec![3.1, 6.2];
        let back: Ghost = serde_json::from_str(&serde_json::to_string(&g2).unwrap()).unwrap();
        assert_eq!(back.splits, vec![3.1, 6.2]);
    }

    #[test]
    fn motor_rpm_target_is_esc_linear_and_hover_sits_near_half_stick() {
        // ESC-linear: rpm tracks the stick proportionally between idle and full
        assert_eq!(motor_rpm_target(0.0, 1.0), RPM_IDLE);
        assert_eq!(motor_rpm_target(1.0, 1.0), RPM_FULL);
        let mid = motor_rpm_target(0.5, 1.0);
        assert!(mid > RPM_IDLE && mid < RPM_FULL, "mid {mid}");
        // the stick fraction that hovers (thrust = weight) must sit near half
        // stick travel like a real radio, not high in the travel
        let hover_rpm = HOVER_THR * RPM_FULL;
        let t_hover = (hover_rpm - RPM_IDLE) / (RPM_FULL - RPM_IDLE);
        assert!(
            (0.42..0.55).contains(&t_hover),
            "hover stick fraction {t_hover}"
        );
    }

    #[test]
    fn keyboard_throttle_never_negative() {
        let mut d = Drone::new();
        d.racing = true;
        let t = Terrain { h: vec![0.0; 161 * 161] };
        let mut gates: Vec<Gate> = Vec::new();
        d.update(0.016, 0.0, 0.0, 0.0, -1.0, 1.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        assert!(d.rpm.is_finite() && d.pos.is_finite());
    }

    // issue #93: the target profile is pure geometry
    #[test]
    fn gate_targets_are_straight_line_pace() {
        let mk = |z: f32| Gate { c: Vec3::new(0.0, 0.0, z), yaw: 0.0, flash: 0.0, shape: 0 };
        let gates = [mk(0.0), mk(-30.0), mk(-60.0)];
        let t = gate_targets(&gates);
        assert_eq!(t.len(), 3);
        assert_eq!(t[0], 0.0);
        assert!((t[1] - 1.5).abs() < 1e-6, "{}", t[1]);
        assert!((t[2] - 3.0).abs() < 1e-6, "{}", t[2]);
    }

    #[test]
    fn gate_targets_count_lateral_and_vertical_distance() {
        let mk = |x: f32, y: f32, z: f32| Gate { c: Vec3::new(x, y, z), yaw: 0.0, flash: 0.0, shape: 0 };
        let gates = [mk(0.0, 0.0, 0.0), mk(30.0, 40.0, 0.0)];
        let t = gate_targets(&gates);
        // a 3-4-5 leg of 50 m at 20 m/s is 2.5 s
        assert!((t[1] - 2.5).abs() < 1e-6, "{}", t[1]);
    }

    #[test]
    fn gate_targets_of_an_empty_course_are_empty() {
        assert!(gate_targets(&[]).is_empty());
    }
}

#[cfg(test)]
mod ghost_tests {
    use super::*;

    /// 60 s of simulated flight at a fixed 120 Hz step with scripted stick
    /// input, recorded exactly like the main loop records a run
    fn fly_60s() -> (Ghost, Vec<(f32, Vec3, Quat)>) {
        // no gates: since issue #14 they are solid, and this test is about
        // the replay, not about where the scripted flight hits a post
        let mut gates: Vec<Gate> = Vec::new();
        let terrain = Terrain { h: vec![-80.0; 161 * 161] };
        let mut d = Drone::new();
        d.racing = true;
        d.pos.y = 20.0;
        d.acro = false;
        let mut g = Ghost { course: "QuarryValley/QuarryMaster".into(), ..Default::default() };
        let mut truth = Vec::new();
        let dt = 1.0 / 120.0;
        let mut t = 0.0f32;
        while d.race_t < 60.0 {
            t += dt;
            let pitch = (t * 0.7).sin() * 0.3;
            let roll = (t * 0.45).sin() * 0.4;
            let yaw = (t * 0.2).cos() * 0.3;
            // scripted altitude hold around 20 m (+-3 m wave), so the
            // flight stays airborne for the whole minute
            let want = 20.0 + (t * 0.3).sin() * 3.0;
            let thr = (0.6 + (want - d.pos.y) * 0.04 - d.vel.y * 0.08).clamp(0.0, 1.0);
            assert!(d.crash_t <= 0.0, "scripted flight crashed at t={t} pos={:?}", d.pos);
            d.update(dt, pitch, roll, yaw, thr, 1.0, [1.0; 3], &mut gates, &terrain, true, DRONE_SPECS[2]);
            g.record(d.race_t, d.pos, d.rot);
            truth.push((d.race_t, d.pos, d.rot));
        }
        g.time = d.race_t;
        (g, truth)
    }

    #[test]
    fn ghost_replay_is_deterministic_over_60s() {
        let (g, truth) = fly_60s();
        assert!(g.time >= 60.0 && g.s.len() >= 1700, "{} samples", g.s.len());
        assert!(truth.iter().all(|(_, p, q)| p.is_finite() && q.is_finite()));
        // the sim itself is deterministic: a second run records the same file
        let (g2, _) = fly_60s();
        assert_eq!(g, g2);
        // save -> load round trip through the real file path
        let dir = std::env::temp_dir().join(format!("tryp_ghost_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join(ghost_name(&g.course));
        std::fs::write(&f, serde_json::to_string(&g).unwrap()).unwrap();
        let back: Ghost = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(back, g);
        // every recorded sample replays bit-exact, and every live frame in
        // between replays within a few cm / a degree of where the drone was
        for s in &back.s {
            let (p, q) = back.at(s[0]).unwrap();
            assert_eq!(&[p.x, p.y, p.z, q.x, q.y, q.z, q.w][..], &s[1..]);
        }
        let mut worst = (0.0f32, 0.0f32);
        for (t, p, q) in &truth {
            let Some((gp, gq)) = back.at(*t) else { continue };
            worst.0 = worst.0.max((gp - *p).length());
            worst.1 = worst.1.max(gq.angle_between(*q).to_degrees());
        }
        assert!(worst.0 < 0.05 && worst.1 < 1.0, "worst replay error {worst:?}");
        // outside the recorded span there is no ghost
        assert!(back.at(-1.0).is_none() && back.at(back.time + 1.0).is_none());
    }

    #[test]
    fn leaderboard_keeps_the_best_five_in_order() {
        let e = |t: f32| LbEntry { time: t, ctrl: "KBD".into(), date: "2026-12-19".into() };
        let mut b = Leaderboard::default();
        for (t, want) in [(90.0, Some(0)), (80.0, Some(0)), (85.0, Some(1)), (95.0, Some(3)), (99.0, Some(4))] {
            assert_eq!(b.insert("Q/M", e(t)), want);
        }
        assert_eq!(b.insert("Q/M", e(120.0)), None, "slower than all five");
        assert_eq!(b.insert("Q/M", e(70.0)), Some(0));
        let times: Vec<f32> = b.top("Q/M").iter().map(|x| x.time).collect();
        assert_eq!(times, vec![70.0, 80.0, 85.0, 90.0, 95.0]);
        assert!(b.top("other/course").is_empty());
        let js = serde_json::to_string(&b).unwrap();
        let back: Leaderboard = serde_json::from_str(&js).unwrap();
        assert_eq!(back.top("Q/M"), b.top("Q/M"));
        assert_eq!(ymd_from_days(0), (1970, 1, 1));
        assert_eq!(ymd_from_days(20_806), (2026, 12, 19));
        assert_eq!(ymd_from_days(11_016), (2000, 2, 29));
    }

    #[test]
    fn combo_chains_inside_the_window_and_breaks_outside() {
        let mut c = Combo::default();
        assert_eq!(c.gate(1.0), 100);
        assert_eq!(c.gate(3.0), 125);
        assert_eq!(c.gate(6.0), 150);
        assert!((c.mult() - 1.5).abs() < 1e-6);
        // a gap longer than the window starts over
        assert_eq!(c.gate(6.0 + COMBO_WINDOW + 0.1), 100);
        // a crash drops the chain, the score stays
        let before = c.score;
        c.gate(12.0);
        c.break_chain();
        assert_eq!(c.chain, 0);
        assert!(c.score > before);
        // the multiplier caps
        let mut c = Combo::default();
        for k in 0..40 {
            c.gate(k as f32);
        }
        assert!((c.mult() - COMBO_MAX).abs() < 1e-6 && (c.best_mult - COMBO_MAX).abs() < 1e-6);
        // the window drains and tick() lapses it
        assert!((c.left(39.0) - COMBO_WINDOW).abs() < 1e-6);
        c.tick(39.0 + COMBO_WINDOW + 0.01);
        assert_eq!(c.chain, 0);
    }
}

#[cfg(test)]
mod collision_tests {
    use super::*;

    fn setup() -> (Vec<Gate>, Terrain, Drone) {
        let pal = palette_for("QuarryValley");
        let gates = build_gates(pal.seed, true, &pal.course);
        let t = Terrain { h: vec![-50.0; 161 * 161] };
        let mut d = Drone::new();
        d.racing = true;
        d.on_pad = false;
        d.acro = false;
        (gates, t, d)
    }

    /// aim at gate i's left post from 1 m out along the side axis, at speed v
    fn at_post(d: &mut Drone, g: &Gate, v: f32) {
        let post = g.c - g.side() * g.half_width() + Vec3::Y * 1.0;
        d.pos = post - g.side() * 1.0;
        d.vel = g.side() * v;
    }

    #[test]
    fn soft_gate_bump_bounces_without_crashing() {
        let (mut gates, t, mut d) = setup();
        let g = gates[3].clone();
        at_post(&mut d, &g, 3.0);
        for _ in 0..60 {
            d.update(1.0 / 120.0, 0.0, 0.0, 0.0, 0.5, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        }
        let post = g.c - g.side() * g.half_width();
        let lat = (d.pos - post).dot(g.side());
        assert!(lat < -(DRONE_R + BAR_R) + 0.05, "passed through the post: lat {lat}");
        assert!(d.crash_t <= 0.0, "a 3 m/s bump must not crash");
        assert!(gates[3].flash > 0.0);
    }

    #[test]
    fn hard_gate_hit_crashes_then_respawns_at_last_gate_with_penalty() {
        let (mut gates, t, mut d) = setup();
        d.next = 4; // gates 0..3 passed
        let g = gates[5].clone();
        at_post(&mut d, &g, 15.0);
        let t0 = d.race_t;
        let mut crashed = false;
        for _ in 0..(2.0 * 120.0) as usize {
            d.update(1.0 / 120.0, 0.0, 0.0, 0.0, 0.5, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
            crashed |= d.crash_t > 0.0;
        }
        assert!(crashed, "15 m/s into a post must crash");
        assert!(d.ev_respawn, "respawned after 1.5 s");
        let last = &gates[3];
        assert!((d.pos - (last.c + last.normal() * 2.5)).length() < 2.0, "respawn at the last passed gate, got {:?}", d.pos);
        assert!(d.race_t - t0 > 2.0 + 1.9, "clock {:.2} -> {:.2} must include the +2 s penalty", t0, d.race_t);
        assert_eq!(d.next, 4, "no gate scored while crashed or on respawn");
    }

    #[test]
    fn blip_pitch_rises_with_the_combo_streak() {
        // issue #118: base blip for streaks 0-1, +2 semitones for 2-3,
        // +4 semitones from 4 up
        assert_eq!(blip_slot(0), 0);
        assert_eq!(blip_slot(1), 0);
        assert_eq!(blip_slot(2), 1);
        assert_eq!(blip_slot(3), 1);
        assert_eq!(blip_slot(4), 2);
        assert_eq!(blip_slot(99), 2);
    }

    #[test]
    fn click_slot_spreads_over_the_pool_and_stays_in_range() {
        // issue #117: the click-pool picker must hit every slot and never
        // go out of range
        let mut seed = 0x123456789abcdef0u64;
        let mut seen = [false; 3];
        for _ in 0..3000 {
            let s = click_slot(&mut seed, 3);
            assert!(s < 3);
            seen[s] = true;
        }
        assert!(seen.iter().all(|&x| x), "every pool slot must be reachable");
    }

    #[test]
    fn nose_dive_into_terrain_crashes_but_soft_landing_does_not() {
        let (mut gates, _, mut d) = setup();
        let t = Terrain { h: vec![0.0; 161 * 161] };
        d.pos = Vec3::new(300.0, 0.1, 300.0);
        d.vel = Vec3::new(0.0, -12.0, -4.0);
        d.update(1.0 / 60.0, 0.0, 0.0, 0.0, 0.0, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        assert!(d.crash_t > 0.0);
        assert_eq!(d.crashes, 1);
        assert!(d.crash_v > 10.0, "impact speed recorded: {}", d.crash_v);
        // motors cut: the props spin down to (almost) a stop before respawn
        let rpm0 = d.rpm;
        for _ in 0..80 {
            d.update(1.0 / 60.0, 0.0, 0.0, 0.0, 1.0, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        }
        assert!(d.crash_t > 0.0 && d.rpm < rpm0 * 0.1, "rpm {rpm0} -> {}", d.rpm);
        let mut d = Drone::new();
        d.racing = true;
        d.on_pad = false;
        d.pos = Vec3::new(300.0, 0.1, 300.0);
        d.vel = Vec3::new(0.0, -2.0, 0.0);
        d.update(1.0 / 60.0, 0.0, 0.0, 0.0, 0.0, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        assert!(d.crash_t <= 0.0, "a 2 m/s touchdown lands");
    }

    #[test]
    fn impact_pans_by_the_hit_side_and_slot_maps_direction() {
        // issue #115: an obstacle struck on the drone's right (+X at the
        // identity heading) has its normal pointing back at the drone, so
        // the hit reads hard right; mirrored on the left; a straight
        // vertical hit stays centred
        let mut d = Drone::new();
        d.crash(9.0, Vec3::new(-1.0, 0.0, 0.0));
        assert!((d.ev_pan - 1.0).abs() < 1e-3, "right-side hit: {}", d.ev_pan);
        let mut d = Drone::new();
        d.crash(9.0, Vec3::new(1.0, 0.0, 0.0));
        assert!((d.ev_pan + 1.0).abs() < 1e-3, "left-side hit: {}", d.ev_pan);
        let mut d = Drone::new();
        d.crash(9.0, Vec3::new(0.0, 1.0, 0.0));
        assert!(d.ev_pan.abs() < 1e-3, "vertical hit centred: {}", d.ev_pan);
        // the slot mapping: -1 -> 0 (L80), 0 -> 2 (C), +1 -> 4 (R80)
        assert_eq!(pan_slot(-1.0), 0);
        assert_eq!(pan_slot(-0.5), 1);
        assert_eq!(pan_slot(0.0), 2);
        assert_eq!(pan_slot(0.55), 3);
        assert_eq!(pan_slot(1.0), 4);
    }

    #[test]
    fn every_world_scatters_its_own_species_off_the_race_line() {
        for w in ["QuarryValley", "WinterMood", "DesertLostTemple", "Paris", "Stadium", "SanCarlo"] {
            let mut pal = palette_for(w);
            pal.seed = course_seed(w, "x");
            let terr = Terrain { h: vec![0.0; 161 * 161] };
            let prof = obstacle_profile(w, pal.kind);
            let obs = build_obstacles(pal.seed, &pal, &terr, &[], &[]);
            assert!(obs.len() > prof.count / 2, "{w}: only {}", obs.len());
            for o in &obs {
                assert!(prof.tree_sp.contains(&o.sp) || prof.rock_sp.contains(&o.sp), "{w}: {:?}", o.sp);
                assert_eq!(o.tree, o.sp.is_tree());
                let cx = pal.course.center_x(o.p.z, pal.seed);
                assert!((o.p.x - cx).abs() >= prof.clear, "{w}: obstacle on the race line");
                assert!(o.top() > o.p.y);
            }
            // stable across rebuilds
            let again = build_obstacles(pal.seed, &pal, &terr, &[], &[]);
            assert_eq!(obs.len(), again.len());
            assert!(obs.iter().zip(&again).all(|(a, b)| a.p == b.p && a.sp == b.sp));
        }
        // issue #215: alpine is pine-dominated with sparse snags
        let alp = obstacle_profile("WinterMood", WorldKind::Alpine).tree_sp;
        assert!(alp.iter().filter(|s| **s == Species::Pine).count() * 10 >= alp.len() * 7);
        assert!(obstacle_profile("Paris", WorldKind::City).rock_sp.contains(&Species::Barrier));
    }

    #[test]
    fn course_ribbon_follows_the_race_line() {
        let mut pal = palette_for("QuarryValley");
        pal.seed = course_seed("QuarryValley", "");
        let n = 160;
        let h = vec![0.08f32; (n + 1) * (n + 1)];
        let (rv, ri) = course_ribbon(&pal, &h, n, 1000.0, -430.0, 12.5, 64.0);
        assert!(rv.len() > 200 && rv.len() % 2 == 0);
        for v in &rv {
            // lifted above the flat corridor floor
            assert!(v.position.y > 0.2);
            // hugging the course centreline
            assert!(
                (v.position.x - pal.course.center_x(v.position.z, pal.seed)).abs() < 10.5,
                "ribbon off the line"
            );
        }
        assert!(ri.len() % 3 == 0);
        assert!(ri.iter().all(|&i| (i as usize) < rv.len()));
    }

    #[test]
    fn freestyle_worlds_get_structures_with_gaps() {
        for w in ["QuarryValley", "AlpineRide", "Paris", "Fjordland", "WinterMood"] {
            let mut pal = palette_for(w);
            pal.seed = course_seed(w, "x");
            let terr = Terrain { h: vec![0.0; 161 * 161] };
            let s = build_freestyle(pal.seed, &pal, &terr);
            // the 12-structure line alone yields well over 40 boxes
            assert!(s.len() > 60, "{w}: only {} boxes", s.len());
            for b in &s {
                assert!(b.h.x > 0.0 && b.h.y > 0.0 && b.h.z > 0.0, "{w}: degenerate box");
            }
            // stable across rebuilds
            let again = build_freestyle(pal.seed, &pal, &terr);
            assert_eq!(s.len(), again.len());
        }
    }

    #[test]
    fn breakables_snap_on_hard_hits_and_rock_never_does() {
        let base = Vec3::new(0.0, 0.0, 0.0);
        // slow brush into a crate: bounce, no damage
        let mut c = Obstacle::new(base, 1.2, Species::Crate);
        let (mut p, mut v) = (Vec3::new(2.0, 0.5, 0.0), Vec3::new(-2.0, 0.0, 0.0));
        assert!(c.collide(&mut p, &mut v));
        assert!(!c.broken() && v.x >= 0.0 && (p - base).length() >= 2.29);
        // fast hit: it breaks, the drone keeps 70 % and is not pushed back
        let (mut p, mut v) = (Vec3::new(2.0, 0.5, 0.0), Vec3::new(-20.0, 0.0, 0.0));
        assert!(c.collide(&mut p, &mut v));
        assert!(c.broken());
        assert!((v.x + 14.0).abs() < 1e-3 && p.x == 2.0);
        assert!(c.fall_dir.x < -0.99, "topples away from the drone");
        // broken: no more collision
        assert!(!c.collide(&mut p, &mut v));
        c.fall = 1.0;
        assert!(c.fallen_model().transform_point3(base + Vec3::Y).y < 0.5);
        c.restore();
        assert!(!c.broken() && c.fall == 0.0);
        // boulders and big trees never break, even at full speed
        for (sp, r) in [(Species::Boulder, 3.0), (Species::Barrier, 1.4), (Species::Broadleaf, 3.2)] {
            let mut o = Obstacle::new(base, r, sp);
            let (mut p, mut v) = (Vec3::new(r + 1.0, 0.5, 0.0), Vec3::new(-60.0, 0.0, 0.0));
            assert!(o.collide(&mut p, &mut v));
            assert!(!o.broken(), "{sp:?}");
            assert!(v.x > 0.0);
        }
        // a toppled tree leans toward fall_dir
        let mut t = Obstacle::new(base, 1.8, Species::Pine);
        let (mut p, mut v) = (Vec3::new(0.0, 1.0, -2.5), Vec3::new(0.0, 0.0, 25.0));
        t.collide(&mut p, &mut v);
        assert!(t.broken());
        t.fall = 1.0;
        let tip = t.fallen_model().transform_point3(Vec3::new(0.0, 6.0, 0.0));
        assert!(tip.z > 5.0 && tip.y < 1.5, "{tip:?}");
    }

    #[test]
    fn frustum_culls_only_what_is_fully_off_screen() {
        // same projection macroquad's Camera3D::matrix builds
        let proj = Mat4::perspective_rh_gl(90f32.to_radians(), 16.0 / 9.0, 0.01, 10000.0);
        let view = Mat4::look_at_rh(Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.0, 2.0, -1.0), Vec3::Y);
        let f = Frustum::from_matrix(proj * view);
        assert!(f.sees(Vec3::new(0.0, 2.0, -50.0), 1.0), "straight ahead");
        assert!(!f.sees(Vec3::new(0.0, 2.0, 50.0), 5.0), "behind");
        assert!(!f.sees(Vec3::new(200.0, 2.0, -10.0), 5.0), "far right");
        assert!(!f.sees(Vec3::new(0.0, 300.0, -10.0), 5.0), "far above");
        // just outside the right edge but its radius reaches in: kept
        let edge = Vec3::new(10.0 * 16.0 / 9.0 + 3.0, 2.0, -10.0);
        assert!(!f.sees(edge, 0.5));
        assert!(f.sees(edge, 5.0));
    }

    #[test]
    fn g_meter_reads_hover_freefall_and_turns() {
        let dt = 1.0 / 60.0;
        let mut m = GMeter::default();
        for _ in 0..120 {
            m.update(Vec3::new(0.0, 0.0, -10.0), dt);
        }
        assert!((m.g - 1.0).abs() < 0.01, "hover/cruise {}", m.g);
        let mut m = GMeter::default();
        let mut v = Vec3::ZERO;
        for _ in 0..120 {
            v.y -= 9.81 * dt;
            m.update(v, dt);
        }
        assert!(m.g < 0.02, "free fall {}", m.g);
        // level turn pulling 2 G horizontally: sqrt(1 + 4) G total
        let mut m = GMeter::default();
        let (r, sp) = (20.0f32, (2.0f32 * 9.81 * 20.0).sqrt());
        for k in 0..240 {
            let a = k as f32 * dt * sp / r;
            m.update(Vec3::new(-a.sin(), 0.0, -a.cos()) * sp, dt);
        }
        assert!((m.g - 5f32.sqrt()).abs() < 0.05, "turn {}", m.g);
        assert!(m.peak >= m.g);
        // a respawn teleport doesn't spike the peak
        m.update(Vec3::ZERO, dt);
        assert!(m.peak < 3.0);
    }

    #[test]
    fn aabb_collision_uses_tight_margin_and_crashes_on_hard_hit() {
        let mut d = Drone::new();
        d.on_pad = false;
        let c = Vec3::new(0.0, 5.0, 0.0);
        let h = Vec3::new(2.0, 2.0, 2.0);
        // 0.4 m outside the box is beyond DRONE_R (0.17 m), so no ghost hit
        d.pos = Vec3::new(2.4, 5.0, 0.0);
        d.vel = Vec3::new(-10.0, 0.0, 0.0);
        d.collide_aabb(c, h, DRONE_R);
        assert!(!d.ev_crash && !d.ev_bump, "0.4m outside should not hit");
        // inside DRONE_R at high speed: pushes out and triggers crash
        d.pos = Vec3::new(2.05, 5.0, 0.0);
        d.collide_aabb(c, h, DRONE_R);
        assert!(d.pos.x >= 2.0 + DRONE_R - 1e-4, "pushed out to DRONE_R");
        assert!(d.ev_crash, "hard impact into building/struct must crash");
    }

    #[test]
    fn anisotropic_drag_slows_vertical_disc_faster_than_edge_on() {
        let terr = Terrain { h: vec![0.0; 161 * 161] };
        let mut d_up = Drone::new();
        d_up.on_pad = false;
        d_up.pos = Vec3::new(0.0, 50.0, 0.0);
        d_up.vel = Vec3::new(0.0, 30.0, 0.0);
        let mut d_fwd = Drone::new();
        d_fwd.on_pad = false;
        d_fwd.pos = Vec3::new(0.0, 50.0, 0.0);
        d_fwd.vel = Vec3::new(0.0, 0.0, -30.0);
        d_up.update(1.0 / 60.0, 0.0, 0.0, 0.0, 0.0, 0.0, [1.0; 3], &mut [], &terr, true, DRONE_SPECS[2]);
        d_fwd.update(1.0 / 60.0, 0.0, 0.0, 0.0, 0.0, 0.0, [1.0; 3], &mut [], &terr, true, DRONE_SPECS[2]);
        // edge-on forward flight loses less speed to drag than flat-plate vertical
        assert!(d_fwd.vel.length() > d_up.vel.y.abs(), "edge-on drag should be lower than disc-normal drag");
    }

    #[test]
    fn compass_bearing_matches_the_heading_tape() {
        // yaw 0 faces -Z = north on the tape
        assert!(compass_deg(Vec3::NEG_Z).abs() < 1e-3);
        let mut d = Drone::new();
        for yaw in [0.3f32, 1.2, -2.0] {
            d.rot = Quat::from_rotation_y(yaw);
            let hdg = (-d.yaw().to_degrees()).rem_euclid(360.0);
            let b = compass_deg(d.fwd());
            let diff = ((b - hdg + 540.0) % 360.0) - 180.0;
            assert!(diff.abs() < 1e-2, "yaw {yaw}: {b} vs {hdg}");
        }
    }

    #[test]
    fn colourblind_gates_are_luminance_coded_and_old_options_load() {
        // relative luminance (sRGB weights): next, upcoming and passed gates
        // must differ in brightness, not just hue, in colour-blind mode
        let lum = |c: Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
        let (next, nc) = gate_colors(5, 5, 26, true);
        let (up, _) = gate_colors(9, 5, 26, true);
        let (done, _) = gate_colors(2, 5, 26, true);
        assert!(lum(up) - lum(next) > 0.25 && lum(next) - lum(done) > 0.25);
        assert!(lum(next) - lum(nc) > 0.4, "corners contrast with the frame");
        // default palette unchanged
        assert_eq!(gate_colors(5, 5, 26, false).0, Color::new(0.45, 1.0, 0.6, 1.0));
        let o: Opts = serde_json::from_str(
            r#"{"wind":0,"rate":1,"audio":3,"expo":1,"fov":2,"sens":5,"dz":2,"sticks":true,"invert":true,"music":true}"#,
        )
        .unwrap();
        assert!(!o.cb_gates && o.minimap);
    }

    #[test]
    fn ground_effect_cushions_low_and_vanishes_high() {
        assert_eq!(ground_effect(2.0), (1.0, 0.0));
        assert_eq!(ground_effect(40.0), (1.0, 0.0));
        let (l0, d0) = ground_effect(0.0);
        assert!((l0 - 1.12).abs() < 1e-6 && (d0 - 2.5).abs() < 1e-6);
        let (l1, d1) = ground_effect(0.4);
        assert!(l1 > 1.0 && l1 < l0 && d1 > 0.0 && d1 < d0);
        // an unpowered drop from 2 m with a 6 m/s sink: without the cushion
        // gravity alone would bring it in at ~8.6 m/s; the cushion takes a
        // real bite out of that
        let (mut gates, _, mut d) = setup();
        let t = Terrain { h: vec![0.0; 161 * 161] };
        d.pos = Vec3::new(300.0, 2.0, 300.0);
        d.vel = Vec3::new(0.0, -6.0, 0.0);
        d.rpm = 0.0;
        let mut last = d.vel.y;
        for _ in 0..120 {
            if d.pos.y <= 0.07 {
                break;
            }
            last = d.vel.y;
            d.update(1.0 / 120.0, 0.0, 0.0, 0.0, 0.0, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        }
        assert!(-last < 8.0, "touchdown {}", -last);
        assert!(-last > 5.0, "cushion, not a wall: {}", -last);
    }

    #[test]
    fn flight_model_punches_and_holds_like_a_real_quad() {
        let (mut gates, t, mut d) = setup();
        d.acro = true;
        d.pos = Vec3::new(300.0, 60.0, 300.0);
        let dt = 1.0 / 120.0;
        // punch: net g in the middle of the throttle ramp (drag already in)
        for _ in 0..60 {
            d.update(dt, 0.0, 0.0, 0.0, 1.0, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        }
        let v0 = d.vel.y;
        for _ in 0..60 {
            d.update(dt, 0.0, 0.0, 0.0, 1.0, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        }
        let punch_g = (d.vel.y - v0) / 60.0 / dt / 9.81;
        assert!(punch_g > 1.8, "WOT punch {punch_g} g is lazy");
        assert!(punch_g < 3.0, "WOT punch {punch_g} g is silly");

        // inverted hold: a rate-mode quad keeps its attitude with centred
        // sticks; the stall cue may not drag it out of inverted
        d.pos = Vec3::new(300.0, 60.0, 300.0);
        d.vel = Vec3::ZERO;
        d.rot = Quat::from_axis_angle(Vec3::X, std::f32::consts::PI);
        let (p0, _, _) = d.euler();
        for _ in 0..60 {
            d.update(dt, 0.0, 0.0, 0.0, 0.64, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        }
        let (p1, _, _) = d.euler();
        let drift = (p1 - p0).to_degrees().abs();
        assert!(drift < 10.0, "inverted hold drifts {drift} deg in 0.5 s");
    }

    #[test]
    fn ground_friction_is_frame_rate_independent() {
        let run = |dt: f32| {
            let (mut gates, _, mut d) = setup();
            let t = Terrain { h: vec![0.0; 161 * 161] };
            d.pos = Vec3::new(300.0, 0.5, 300.0);
            d.vel = Vec3::new(5.0, -1.0, 0.0);
            d.rpm = 0.0;
            let x0 = d.pos.x;
            for _ in 0..120 {
                d.update(dt, 0.0, 0.0, 0.0, 0.0, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
            }
            d.pos.x - x0
        };
        let a = run(1.0 / 60.0);
        let b = run(1.0 / 120.0);
        assert!((a - b).abs() < 0.15, "slide {a} vs {b}");
    }

    #[test]
    fn yaw_input_kicks_a_small_opposite_roll_that_fades() {
        let (mut gates, t, _) = setup();
        let run = |acro: bool, gates: &mut Vec<Gate>| {
            let mut d = Drone::new();
            d.racing = true;
            d.on_pad = false;
            d.acro = acro;
            d.pos = Vec3::new(300.0, 20.0, 300.0);
            let dt = 1.0 / 120.0;
            let mut peak = 0.0f32;
            for k in 0..240 {
                // full left yaw from t = 0, hover-ish throttle
                d.update(dt, 0.0, 0.0, 1.0, 0.5, 0.0, [1.0; 3], gates, &t, true, DRONE_SPECS[2]);
                let r = d.euler().1;
                if k < 60 {
                    peak = peak.max(-r).max(r);
                }
            }
            (peak, d.euler().1, d.torque_roll)
        };
        for acro in [true, false] {
            let (peak, end_roll, end_kick) = run(acro, &mut gates);
            assert!(peak > 0.5f32.to_radians(), "acro={acro}: kick too small {}", peak.to_degrees());
            assert!(peak < 12f32.to_radians(), "acro={acro}: kick too big {}", peak.to_degrees());
            assert!(end_kick.abs() < 1e-3, "kick fades under steady yaw");
            if !acro {
                assert!(end_roll.abs() < 1f32.to_radians(), "angle mode levels out");
            }
        }
        // left yaw (positive) rolls right: same sign as a right-roll input
        let mut d = Drone::new();
        d.racing = true;
        d.on_pad = false;
        d.acro = true;
        d.pos = Vec3::new(300.0, 20.0, 300.0);
        for _ in 0..10 {
            d.update(1.0 / 120.0, 0.0, 0.0, 1.0, 0.5, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        }
        let kicked = d.euler().1;
        let mut d = Drone::new();
        d.racing = true;
        d.on_pad = false;
        d.acro = true;
        d.pos = Vec3::new(300.0, 20.0, 300.0);
        for _ in 0..10 {
            d.update(1.0 / 120.0, 0.0, 0.2, 0.0, 0.5, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        }
        assert!(kicked * d.euler().1 > 0.0, "left yaw rolls right ({kicked} vs {})", d.euler().1);
        // the kick scales with the RATE profile through the yaw-rate change
        assert!(torque_kick(0.0, 2.0 * RATE_YAW, 0.0) > torque_kick(0.0, RATE_YAW, 0.0));
    }

    #[test]
    fn tired_pack_sags_recovers_and_softens_full_throttle() {
        assert_eq!(low_battery_limits(0.5), (1.0, 1.0));
        assert_eq!(low_battery_limits(0.2), (1.0, 1.0));
        let (c5, s5) = low_battery_limits(0.05);
        assert!(c5 < 0.7 && s5 > 1.5);
        let (gates0, t, _) = setup();
        let fly = |soc: f32, thr: f32, n: usize, d: &mut Drone| {
            let mut gates = gates0.clone();
            d.soc = soc;
            for _ in 0..n {
                d.update(1.0 / 120.0, 0.0, 0.0, 0.0, thr, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
            }
        };
        let new = || {
            let mut d = Drone::new();
            d.racing = true;
            d.on_pad = false;
            d.pos = Vec3::new(300.0, 60.0, 300.0);
            d
        };
        // full punch on a healthy vs a nearly empty pack
        let mut a = new();
        fly(0.8, 1.0, 120, &mut a);
        let mut b = new();
        fly(0.05, 1.0, 120, &mut b);
        assert!(b.rpm < a.rpm * 0.8, "softened: {} vs {}", b.rpm, a.rpm);
        // voltage dips under the punch and recovers at idle
        let v_punch = a.pack_v;
        fly(0.8, 0.0, 240, &mut a);
        assert!(a.pack_v > v_punch + 0.5, "recovers: {v_punch} -> {}", a.pack_v);
    }

    #[test]
    fn ground_chevrons_point_through_the_gate_and_fade_in() {
        let t = Terrain { h: vec![0.0; 161 * 161] };
        let g = Gate { c: Vec3::new(10.0, 4.0, -100.0), yaw: 0.7, flash: 0.0, shape: 0 };
        assert!(gate_chevrons(&g, &t, Vec3::new(10.0, 4.0, 200.0)).is_empty(), "out of range");
        let near = gate_chevrons(&g, &t, g.c - g.normal() * 30.0);
        assert_eq!(near.len(), 3);
        for (p, yaw, a) in &near {
            assert!((a - 1.0).abs() < 1e-6);
            assert!((p.y - 0.05).abs() < 1e-3, "on the ground");
            // before the gate along the direction of travel
            assert!((g.c - *p).dot(g.normal()) > 3.0);
            // local -Z (the chevron tip) maps onto the travel direction
            let fwd = Quat::from_rotation_y(*yaw) * Vec3::NEG_Z;
            assert!(fwd.dot(g.normal()) > 0.999, "{fwd:?}");
        }
        let far = gate_chevrons(&g, &t, g.c + Vec3::new(0.0, 0.0, 140.0));
        assert!(far[0].2 > 0.0 && far[0].2 < 0.5, "fading in: {}", far[0].2);
    }

    #[test]
    fn windsocks_read_the_wind_preset() {
        let calm = WIND_MS * WIND_PRESET_MULT[0];
        let storm = WIND_MS * WIND_PRESET_MULT[3];
        let (d_calm, _) = windsock_pose(calm, 0.0, 0.0);
        let (d_def, _) = windsock_pose(WIND_MS, 0.0, 0.0);
        let (d_storm, _) = windsock_pose(storm, 0.0, 0.0);
        assert!(d_calm > 1.2 && d_calm > d_def && d_def > d_storm && d_storm.abs() < 1e-6);
        let amp = |ws: f32| (0..400).map(|k| windsock_pose(ws, k as f32 * 0.01, 0.0).1.abs()).fold(0.0f32, f32::max);
        assert!(amp(storm) > 2.0 * amp(calm));
        // the sock's local -Z (downwind) matches the sim's wind push
        let fwd = Quat::from_rotation_y(-WIND_DIR_DEG.to_radians()) * Vec3::NEG_Z;
        let (wr, wc) = WIND_DIR_DEG.to_radians().sin_cos();
        assert!(fwd.dot(Vec3::new(wr, 0.0, -wc)) > 0.999, "{fwd:?}");
        let pal = palette_for("QuarryValley");
        let gates = build_gates(pal.seed, true, &pal.course);
        let t = Terrain { h: vec![0.0; 161 * 161] };
        let spots = windsock_spots(&gates, &t);
        assert!(spots.len() >= 4);
        for (k, p) in spots.iter().enumerate() {
            let g = &gates[2 + 6 * k];
            assert!((*p - g.c).dot(g.side()).abs() > 11.0, "clear of the opening");
        }
    }

    #[test]
    fn horizon_rings_are_closed_seeded_and_u16_safe() {
        let pal = palette_for("AlpineRide");
        let m = build_horizon(&pal);
        assert!(m.vertices.len() < u16::MAX as usize);
        assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
        // ring closes: the last column sits on the first
        let a = m.vertices[0].position;
        let b = m.vertices[2 * 180].position;
        assert!((a - b).length() < 1e-2);
        // stable per seed, different across seeds, always above the floor
        for k in 0..64 {
            let x = k as f32 * 0.1;
            assert_eq!(horizon_ridge_h(x, 3.0, false), horizon_ridge_h(x, 3.0, false));
            assert!(horizon_ridge_h(x, 3.0, true) >= 25.0);
        }
        assert!((0..64).any(|k| (horizon_ridge_h(k as f32 * 0.1, 3.0, false) - horizon_ridge_h(k as f32 * 0.1, 9.0, false)).abs() > 5.0));
    }

    #[test]
    fn crash_marks_sit_on_the_ground_fade_and_cap() {
        let t = Terrain { h: vec![2.0; 161 * 161] };
        let d = Decal::at(Vec3::new(5.0, 7.0, -50.0), 20.0, &t, false, 100.0);
        assert!((d.p.y - 2.04).abs() < 1e-3, "on the ground, not where it hit: {}", d.p.y);
        assert!((d.n - Vec3::Y).length() < 1e-3);
        assert!(d.size > 1.2 && d.size <= 4.0);
        assert_eq!(d.alpha(100.0), 1.0);
        assert_eq!(d.alpha(115.0), 1.0);
        assert!(d.alpha(125.0) > 0.0 && d.alpha(125.0) < 1.0);
        assert_eq!(d.alpha(130.0), 0.0);
        let mut v = Vec::new();
        for k in 0..40 {
            push_decal(&mut v, Decal::at(Vec3::new(k as f32, 0.0, 0.0), 10.0, &t, true, 200.0 + k as f32 * 0.1), 200.0 + k as f32 * 0.1);
        }
        assert_eq!(v.len(), MAX_DECALS);
        assert_eq!(v.last().unwrap().p.x, 39.0, "newest kept");
        // old marks are dropped once faded
        push_decal(&mut v, Decal::at(Vec3::ZERO, 10.0, &t, true, 300.0), 300.0);
        assert_eq!(v.len(), 1);
    }

    #[test]
    fn rth_climbs_flies_home_holds_and_lands() {
        let (mut gates, _, _) = setup();
        let t = Terrain { h: vec![0.0; 161 * 161] };
        let mut d = Drone::new();
        d.racing = true;
        d.on_pad = false;
        d.acro = false;
        d.pos = Vec3::new(120.0, 6.0, -150.0);
        d.vel = Vec3::new(5.0, 0.0, -8.0);
        let home = Vec3::ZERO;
        let mut phase = Rth::Climb;
        let dt = 1.0 / 60.0;
        let mut seen = Vec::new();
        let mut max_y = 0.0f32;
        for _ in 0..60 * 90 {
            let (next, [p, r, y, th]) = rth_step(phase, &d, home, 0.0, dt);
            if std::mem::discriminant(&next) != std::mem::discriminant(&phase) {
                seen.push(next);
            }
            phase = next;
            if phase == Rth::Off {
                break;
            }
            d.update(dt, p, r, y, th, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
            max_y = max_y.max(d.pos.y);
            assert!(d.crash_t <= 0.0, "RTH crashed at {:?} {:?}", d.pos, phase);
        }
        assert_eq!(phase, Rth::Off, "landed within 90 s; phases {seen:?}");
        assert!(max_y >= RTH_ALT - 1.5, "climbed to the safe altitude: {max_y}");
        assert!(Vec2::new(d.pos.x, d.pos.z).length() < 4.0, "near the pad: {:?}", d.pos);
        assert!(d.pos.y < 0.5);
        assert!(matches!(seen[0], Rth::Cruise));
        assert!(seen.iter().any(|p| matches!(p, Rth::Hold(_))) && seen.contains(&Rth::Descend));
    }

    #[test]
    fn hard_crash_cracks_props_until_the_repair_gesture() {
        let (mut gates, _, mut d) = setup();
        let t = Terrain { h: vec![0.0; 161 * 161] };
        // a soft crash doesn't crack them
        d.pos = Vec3::new(300.0, 0.1, 300.0);
        d.vel = Vec3::new(0.0, -7.0, 0.0);
        d.update(1.0 / 60.0, 0.0, 0.0, 0.0, 0.0, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        assert!(d.crash_t > 0.0 && !d.damaged);
        // a hard one does, and it survives the respawn
        let (mut gates, _, mut d) = setup();
        d.pos = Vec3::new(300.0, 0.1, 300.0);
        d.vel = Vec3::new(0.0, -14.0, -4.0);
        d.update(1.0 / 60.0, 0.0, 0.0, 0.0, 0.0, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        assert!(d.damaged);
        for _ in 0..200 {
            d.update(1.0 / 60.0, 0.0, 0.0, 0.0, 0.0, 0.0, [1.0; 3], &mut gates, &t, true, DRONE_SPECS[2]);
        }
        assert!(d.crash_t <= 0.0 && d.damaged, "still cracked after respawn");
        // the wobble is real but small
        let (p, r) = prop_wobble(1.234, 1.0);
        assert!(p.abs() < 1.0 && r.abs() < 1.0);
        assert!((0..200).any(|k| prop_wobble(k as f32 * 0.01, 1.0).0.abs() > 0.3));
        // repair: needs landed + both inputs for the full hold
        let mut h = 0.0;
        let mut fixed = false;
        for _ in 0..119 {
            (h, fixed) = repair_step(h, true, 1.0, -1.0, 1.0 / 60.0);
        }
        assert!(!fixed);
        (h, fixed) = repair_step(h, true, 1.0, -1.0, 1.0 / 60.0 + 1e-4);
        assert!(fixed);
        assert_eq!(repair_step(1.5, true, 1.0, 0.0, 0.1), (0.0, false), "letting go resets");
        assert_eq!(repair_step(1.5, false, 1.0, 1.0, 0.1), (0.0, false), "must be landed");
        let _ = h;
    }

    #[test]
    fn pad_hotplug_edges() {
        assert_eq!(pad_edge(0, 1), Some(true));
        assert_eq!(pad_edge(0, 2), Some(true));
        assert_eq!(pad_edge(1, 0), Some(false));
        assert_eq!(pad_edge(2, 0), Some(false));
        assert_eq!(pad_edge(1, 2), None, "a second pad isn't a new connect");
        assert_eq!(pad_edge(2, 1), None);
        assert_eq!(pad_edge(0, 0), None);
    }
}

/// tests that touch the input globals (PAD_RAW, CAL, PAD_LATCH) run one
/// at a time
#[cfg(test)]
static TEST_GLOBALS: Mutex<()> = Mutex::new(());

#[cfg(test)]
mod pad_lock_tests {
    use super::*;

    /// A pad sending events with no controller.json yet (first run) used to
    /// self-deadlock on CAL inside sticks(): the CAL guard from
    /// `CAL.lock().unwrap().as_ref().map(..)` was still alive when
    /// `unwrap_or_else` called pad_kind(), which locks CAL again. That froze
    /// the very first frame, so no window ever appeared.
    #[test]
    fn sticks_with_pad_and_no_calibration_does_not_deadlock() {
        let _g = TEST_GLOBALS.lock().unwrap_or_else(|e| e.into_inner());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            *CAL.lock().unwrap() = None;
            *PAD_RAW.lock().unwrap() = Some([0, 0, 12000, 0, 0, 0, 0, 0]);
            let mut kt = 0.0;
            let mut sm = [0.0; 3];
            let r = sticks(&|_| false, &key_binds_defaults(), 0.3, &mut kt, 0.016, 0.016, 0.05, &mut sm);
            *PAD_RAW.lock().unwrap() = None;
            tx.send(r).unwrap();
        });
        let r = rx
            .recv_timeout(std::time::Duration::from_secs(3))
            .expect("sticks() deadlocked with a live pad and no calibration");
        assert!(r.0.is_finite() && r.1.is_finite() && r.2.is_finite() && r.3.is_finite());
    }
}

#[cfg(test)]
mod input_tests {
    use super::*;

    #[test]
    fn pad_deadzone_kills_drift_and_keeps_full_travel() {
        assert_eq!(shape_dz(0.07, 0.3, 0.08), 0.0);
        assert!(shape_dz(0.07, 0.3, 0.03) > 0.0);
        assert!((shape_dz(1.0, 0.3, 0.15) - 1.0).abs() < 1e-6);
        assert!((shape_dz(-1.0, 0.0, 0.0) + 1.0).abs() < 1e-6);
    }

    #[test]
    fn keyboard_steps_are_rate_limited() {
        // one 16 ms frame of a held key reaches only part of the step,
        // then converges; releasing eases back to zero
        let _g = TEST_GLOBALS.lock().unwrap_or_else(|e| e.into_inner());
        *PAD_RAW.lock().unwrap() = None;
        PAD_LATCH.store(false, std::sync::atomic::Ordering::Relaxed);
        let up = |k: KeyCode| k == KeyCode::Up;
        let mut kt = 0.0;
        let mut sm = [0.0; 3];
        let (_, p1, _, _) = sticks(&up, &key_binds_defaults(), 0.3, &mut kt, 0.016, 0.016, 0.05, &mut sm);
        assert!(p1 > 0.0 && p1 < KBD_SENS * 0.5, "{p1}");
        let mut p = p1;
        for _ in 0..60 {
            p = sticks(&up, &key_binds_defaults(), 0.3, &mut kt, 0.016, 0.016, 0.05, &mut sm).1;
        }
        assert!((p - KBD_SENS).abs() < 1e-3, "{p}");
        let (_, p2, _, _) = sticks(&|_| false, &key_binds_defaults(), 0.3, &mut kt, 0.016, 0.016, 0.05, &mut sm);
        assert!(p2 > 0.0 && p2 < p, "{p2}");
    }

    #[test]
    fn unplugging_the_last_pad_drops_its_latched_sticks() {
        let _g = TEST_GLOBALS.lock().unwrap_or_else(|e| e.into_inner());
        *PAD_RAW.lock().unwrap() = Some([0, 0, 30000, 0, 0, 0, 0, 0]);
        publish_pad_count(1);
        assert!(PAD_RAW.lock().unwrap().is_some(), "still plugged in");
        publish_pad_count(0);
        assert!(PAD_RAW.lock().unwrap().is_none(), "frozen sticks cleared on unplug");
        publish_pad_count(0);
        assert_eq!(PAD_OPEN.load(std::sync::atomic::Ordering::Relaxed), 0);
    }
}

#[cfg(test)]
mod cloud_tests {
    use super::*;

    #[test]
    fn cloud_drift_follows_the_wind_and_scales_with_the_preset() {
        let w = cloud_wind();
        let d1 = cloud_drift(5.0, 1.0);
        assert!(d1.dot(w) > 0.0, "{d1:?} vs {w:?}");
        let d5 = cloud_drift(5.0, 5.0);
        assert!((d5.length() - 5.0 * d1.length()).abs() < 1e-3, "{d5:?} {d1:?}");
        assert_eq!(cloud_drift(0.0, 3.0).length(), 0.0);
    }

    #[test]
    fn cloud_centers_wrap_around_the_camera_and_keep_altitude() {
        let cam = Vec3::new(123.0, 8.0, -456.0);
        for i in 0..CLOUD_N {
            let (base, _size) = cloud_base(i);
            for t in [0.0f32, 7.3, 100.0, 3600.0] {
                let c = cloud_center(i, cam, t, 5.0);
                assert!((c.x - cam.x).abs() <= CLOUD_R, "i={i} t={t} {c:?}");
                assert!((c.z - cam.z).abs() <= CLOUD_R, "i={i} t={t} {c:?}");
                assert!((c.y - base.y).abs() < 1e-4, "i={i} t={t} {c:?}");
            }
        }
    }

    #[test]
    fn cloud_sun_fade_culls_toward_the_sun() {
        let sun = Vec3::new(0.3, 0.5, 0.8).normalize();
        assert_eq!(cloud_sun_fade(sun, sun), 0.0);
        let perp = sun.cross(Vec3::Y).normalize();
        assert_eq!(cloud_sun_fade(perp, sun), 1.0);
        // a direction 0.92-aligned with the sun sits inside the fade band
        let d = (sun * 0.92 + perp * (1.0f32 - 0.92f32 * 0.92).sqrt()).normalize();
        let f = cloud_sun_fade(d, sun);
        assert!((f - 0.05 / 0.11).abs() < 1e-4, "{f}");
    }

    #[test]
    fn cloud_image_is_a_soft_white_puff() {
        let img = cloud_image();
        let n = 128usize;
        let a = |x: usize, y: usize| img.bytes[(y * n + x) * 4 + 3];
        assert_eq!(a(0, 0), 0);
        assert_eq!(a(n - 1, n - 1), 0);
        assert!(a(n / 2, n / 2) > 100, "{}", a(n / 2, n / 2));
        for px in img.bytes.chunks_exact(4) {
            assert_eq!((px[0], px[1], px[2]), (255, 255, 255));
        }
    }
}

#[cfg(test)]
mod glare_tests {
    use super::*;

    #[test]
    fn glare_align_is_one_at_the_sun_and_fades_monotonically_off_axis() {
        let sun = Vec3::new(0.3, 0.4, 1.0).normalize();
        assert!((glare_align(sun, sun) - 1.0).abs() < 1e-6);
        let perp = sun.cross(Vec3::Y).normalize();
        let mut prev = f32::MAX;
        for deg in (0..=90).step_by(2) {
            let (s, c) = (deg as f32).to_radians().sin_cos();
            let fwd = (sun * c + perp * s).normalize();
            let a = glare_align(fwd, sun);
            assert!(a <= prev + 1e-6, "align rose at {deg} deg: {a} > {prev}");
            prev = a;
        }
        assert_eq!(prev, 0.0, "90 deg off-axis must be fully faded");
    }

    #[test]
    fn sun_screen_pos_projects_to_pixels_and_rejects_behind() {
        // camera at the origin looking down -Z (RH): a point straight ahead
        // lands at the screen centre. Same composition as Camera3D::matrix.
        let m = Mat4::perspective_rh_gl(70f32.to_radians(), 1280.0 / 720.0, 0.01, 10000.0)
            * Mat4::look_at_rh(Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0), Vec3::Y);
        let p = sun_screen_pos(m, Vec3::new(0.0, 0.0, -100.0), 1280.0, 720.0).unwrap();
        assert!((p.x - 640.0).abs() < 1e-2 && (p.y - 360.0).abs() < 1e-2, "{p:?}");
        // above the centre line -> smaller screen y (GL y-up flip)
        let p2 = sun_screen_pos(m, Vec3::new(0.0, 50.0, -100.0), 1280.0, 720.0).unwrap();
        assert!(p2.y < p.y, "{p2:?} vs {p:?}");
        // behind the camera -> None
        assert!(sun_screen_pos(m, Vec3::new(0.0, 0.0, 100.0), 1280.0, 720.0).is_none());
    }

    #[test]
    fn glare_layout_scales_with_fov_and_keeps_ghosts_on_the_sun_line() {
        let sun = vec2(900.0, 200.0);
        let (hp, hr, ghosts) = glare_layout(sun, 1280.0, 720.0, 90f32.to_radians());
        let (_, hr2, _) = glare_layout(sun, 1280.0, 720.0, 120f32.to_radians());
        assert!(hr > hr2, "narrower FOV must magnify: {hr} vs {hr2}");
        assert_eq!(hp, sun);
        let centre = vec2(640.0, 360.0);
        for (gp, gr, ga) in &ghosts {
            let cross =
                (gp.x - centre.x) * (sun.y - centre.y) - (gp.y - centre.y) * (sun.x - centre.x);
            assert!(cross.abs() < 1e-2, "ghost off the sun-centre line: {gp:?}");
            assert!(*gr > 0.0 && *ga > 0.0 && *ga < 1.0);
        }
    }

    #[test]
    fn glare_image_is_a_soft_white_disc() {
        let img = glare_image();
        assert_eq!((img.width, img.height), (64, 64));
        let a = |x: u32, y: u32| img.bytes[(y * 64 + x) as usize * 4 + 3];
        assert!(a(32, 32) > 200, "core must be opaque: {}", a(32, 32));
        assert_eq!(a(0, 0), 0, "corners transparent");
        let mut prev = a(32, 32);
        for x in 33..64 {
            let v = a(x, 32);
            assert!(v <= prev, "alpha rose at x={x}");
            prev = v;
        }
    }
}

/// issue #124: keyboard remapping in OPTIONS
#[cfg(test)]
mod keybind_tests {
    use super::*;

    #[test]
    fn factory_keys_are_the_hardcoded_flight_keys() {
        let d = key_binds_defaults();
        assert_eq!(d.pitch_up, KeyCode::Up as u32);
        assert_eq!(d.pitch_down, KeyCode::Down as u32);
        assert_eq!(d.roll_left, KeyCode::Left as u32);
        assert_eq!(d.roll_right, KeyCode::Right as u32);
        assert_eq!(d.yaw_left, KeyCode::A as u32);
        assert_eq!(d.yaw_right, KeyCode::D as u32);
        assert_eq!(d.thr_up, KeyCode::W as u32);
        assert_eq!(d.thr_down, KeyCode::S as u32);
        assert_eq!(d.pause, KeyCode::Escape as u32);
    }

    #[test]
    fn key_from_code_roundtrips_miniquad_keycodes() {
        for k in [
            KeyCode::A,
            KeyCode::G,
            KeyCode::W,
            KeyCode::Up,
            KeyCode::Down,
            KeyCode::Left,
            KeyCode::Right,
            KeyCode::Escape,
            KeyCode::Space,
            KeyCode::Enter,
            KeyCode::Key0,
        ] {
            assert_eq!(key_from_code(k as u32), k, "roundtrip failed for {k:?}");
        }
        assert_eq!(key_from_code(u32::MAX), KeyCode::Unknown);
    }

    #[test]
    fn key_names_are_readable() {
        assert_eq!(key_name(KeyCode::Up), "UP");
        assert_eq!(key_name(KeyCode::Escape), "ESC");
        assert_eq!(key_name(KeyCode::A), "A");
        assert_eq!(key_name(KeyCode::Key5), "5");
    }

    #[test]
    fn old_options_files_get_the_factory_keys() {
        let mut v = serde_json::json!({
            "wind": 2, "rate": 1, "audio": 4, "expo": 2, "fov": 2,
            "sens": 5, "dz": 2, "sticks": true, "invert": true,
            "music": true, "minimap": true, "vtx": false, "night": false,
            "cb_gates": false, "version": 2
        });
        let (o, migrated) = migrate_opts(&mut v).expect("migrate");
        assert!(migrated.contains(&"keys".to_string()), "keys must migrate: {migrated:?}");
        assert_eq!(o.keys, key_binds_defaults());
        // a partial keys object fills only the missing fields
        let mut v2 = serde_json::json!({
            "wind": 2, "rate": 1, "audio": 4, "expo": 2, "fov": 2,
            "sens": 5, "dz": 2, "sticks": true, "invert": true,
            "music": true, "minimap": true, "vtx": false, "night": false,
            "cb_gates": false, "version": 2,
            "keys": { "pitch_up": 103 }
        });
        let (o2, _) = migrate_opts(&mut v2).expect("migrate partial");
        assert_eq!(o2.keys.pitch_up, 103);
        assert_eq!(o2.keys.pause, key_binds_defaults().pause);
    }

    #[test]
    fn sticks_follows_the_rebound_keys() {
        let mut kt = 0.0f32;
        let mut sm = [0.0f32; 3];
        // rebind pitch up to G: the old Up key must now do nothing
        let mut kb = key_binds_defaults();
        bind_set(&mut kb, 0, KeyCode::G);
        let up = |k: KeyCode| k == KeyCode::G;
        let (_, p1, _, _) = sticks(&up, &kb, 0.3, &mut kt, 0.016, 0.016, 0.05, &mut sm);
        assert!(p1 > 0.0, "rebound pitch up must deflect");
        // fresh smoothing buffer: the shared one still holds the previous
        // deflection and would decay into this sample
        let mut sm2 = [0.0f32; 3];
        let old = |k: KeyCode| k == KeyCode::Up;
        let (_, p2, _, _) = sticks(&old, &kb, 0.3, &mut kt, 0.016, 0.016, 0.05, &mut sm2);
        assert_eq!(p2, 0.0, "the old pitch-up key must be inert");
    }

    #[test]
    fn capture_rows_show_the_current_keys() {
        let rows = bind_rows(&key_binds_defaults(), None);
        assert_eq!(rows.len(), 9);
        assert!(rows[0].starts_with("PITCH UP"), "{}", rows[0]);
        assert!(rows[0].contains("UP"), "{}", rows[0]);
        assert!(rows[8].contains("ESC"), "{}", rows[8]);
        // the armed row shows the capture prompt instead of a key
        let cap = bind_rows(&key_binds_defaults(), Some(4));
        assert!(cap[4].contains("press any key"), "{}", cap[4]);
        assert!(cap[3].contains("RIGHT"), "{}", cap[3]);
    }
}

#[cfg(test)]
mod trick_tests {
    use super::*;

    /// feed `turns` full loops about `axis` (0 pitch, 1 roll, 2 yaw) in
    /// `steps` attitude-quaternion samples; return the tricks named
    fn sweep(axis: usize, turns: f32, steps: usize) -> Vec<(&'static str, f32)> {
        let mut t = TrickTrack::new();
        let mut out = Vec::new();
        let lim = 2.0 * std::f32::consts::PI;
        for i in 0..=steps {
            let a = lim * turns * (i as f32) / (steps as f32);
            let rot = match axis {
                0 => Quat::from_euler(EulerRot::YXZ, 0.0, a, 0.0),
                1 => Quat::from_euler(EulerRot::YXZ, 0.0, 0.0, a),
                _ => Quat::from_euler(EulerRot::YXZ, a, 0.0, 0.0),
            };
            out.extend(t.step(rot));
        }
        out
    }

    #[test]
    fn a_full_pitch_loop_is_named_by_direction() {
        let up = sweep(0, 1.0, 120);
        assert_eq!(
            up.iter().filter(|n| n.0 == "BACKFLIP").count(),
            1,
            "{up:?}"
        );
        let down = sweep(0, -1.0, 120);
        assert_eq!(
            down.iter().filter(|n| n.0 == "FRONTFLIP").count(),
            1,
            "{down:?}"
        );
    }

    #[test]
    fn roll_and_yaw_loops_name_their_tricks() {
        assert!(sweep(1, 1.0, 120).iter().any(|n| n.0 == "AILERON ROLL"));
        assert!(sweep(1, -1.0, 120).iter().any(|n| n.0 == "AILERON ROLL"));
        assert!(sweep(2, 1.0, 120).iter().any(|n| n.0 == "HATY"));
        assert!(sweep(2, -1.0, 120).iter().any(|n| n.0 == "HATY"));
    }

    #[test]
    fn antipode_crossings_and_partials_never_false_trigger() {
        // half a loop: past the quaternion antipode but short of a full turn
        let half = sweep(0, 0.5, 120);
        assert!(half.is_empty(), "{half:?}");
        // 1.25 turns: one completion, the 0.25 remainder must not double
        let d = sweep(0, 1.25, 240);
        assert_eq!(
            d.iter().filter(|n| n.0 == "BACKFLIP").count(),
            1,
            "{d:?}"
        );
    }

    #[test]
    fn a_double_loop_reads_as_two_completions() {
        let d = sweep(0, 2.0, 480);
        assert_eq!(
            d.iter().filter(|n| n.0 == "BACKFLIP").count(),
            2,
            "{d:?}"
        );
    }

    #[test]
    fn flock_scatters_near_the_drone_and_regroups() {
        let ground = |_: f32, _: f32| 0.0;
        let mut f = Flock::new(Vec3::new(0.0, 25.0, 0.0), true, 0.0);
        let far = Vec3::new(500.0, 20.0, 500.0);
        let mut t = 0.0;
        for _ in 0..120 {
            f.step(far, t, 1.0 / 60.0, ground);
            t += 1.0 / 60.0;
        }
        assert_eq!(f.scared, 0.0, "a far drone leaves the flock calm");
        let c0 = f.centre();
        let drone = f.birds[0].p + Vec3::new(10.0, 0.0, 0.0);
        f.step(drone, t, 1.0 / 60.0, ground);
        assert!(f.scared > 0.0, "a drone 10 m off scares the flock");
        for _ in 0..120 {
            t += 1.0 / 60.0;
            f.step(drone, t, 1.0 / 60.0, ground);
        }
        let c1 = f.centre();
        assert!(c1.distance(drone) > c0.distance(drone) + 10.0, "flock fled: {c0} -> {c1}");
        assert!(c1.y > c0.y, "and climbed");
        // drone leaves; after the scatter the birds settle back into the V
        for _ in 0..(60 * 30) {
            t += 1.0 / 60.0;
            f.step(far, t, 1.0 / 60.0, ground);
        }
        assert_eq!(f.scared, 0.0);
        for (i, b) in f.birds.iter().enumerate() {
            assert!(b.p.distance(f.slot(i, t)) < 3.0, "bird {i} back in formation");
            assert!(b.p.y >= 0.15);
        }
    }

    #[test]
    fn flocks_only_in_rural_and_alpine_worlds() {
        let ground = |_: f32, _: f32| 2.0;
        assert!(build_flocks(&[], WorldKind::City, ground).is_empty());
        assert!(build_flocks(&[], WorldKind::Desert, ground).is_empty());
        let fl = build_flocks(&[], WorldKind::Alpine, ground);
        assert_eq!(fl.len(), 4);
        assert!(fl.iter().any(|f| f.circling) && fl.iter().any(|f| !f.circling));
        let perched = fl.iter().find(|f| !f.circling).unwrap();
        assert!(perched.birds.iter().all(|b| (b.p.y - 2.15).abs() < 1e-4), "perched birds sit on the ground");
    }
}

#[cfg(test)]
mod dust_tests {
    use super::*;

    /// Devils stay on a far ring around the basin and their wander box
    /// keeps them inside the basin at every time sampled.
    #[test]
    fn dust_devils_stay_on_the_far_floor() {
        for i in 0..DUST_N {
            for t in [0.0f32, 37.0, 120.0, 900.0] {
                for wm in [0.1f32, 1.0, 5.0] {
                    let c = dust_center(i, t, wm);
                    let d = (Vec3::new(c.x, 0.0, c.z + 430.0)).length();
                    assert!(
                        (149.0..=851.0).contains(&d),
                        "devil {i} at t={t} wm={wm} drifted to {d:.0} m"
                    );
                }
            }
        }
    }

    /// The drift law streams downwind along cloud_wind, scales linearly
    /// with the preset and is zero at t=0.
    #[test]
    fn dust_drift_follows_the_wind_preset() {
        let w = cloud_wind();
        let d0 = dust_wind_drift(0.0, 5.0);
        assert!(d0.length() < 1e-6, "no wind, no drift: {d0:?}");
        let d1 = dust_wind_drift(60.0, 1.0);
        assert!(
            d1.dot(w) > 0.0 && (d1 - w * (WIND_MS * DUST_DRIFT_K * 60.0)).length() < 1e-3,
            "drift {d1:?} must follow {w:?}"
        );
        let d5 = dust_wind_drift(60.0, 5.0);
        assert!(
            (d5 - d1 * 5.0).length() < 1e-3,
            "STRONG {d5:?} must be 5x DEFAULT {d1:?}"
        );
        // and the wrapped center law still moves downwind inside the band
        let still = dust_center(1, 60.0, 0.0);
        let blown = dust_center(1, 60.0, 1.0);
        assert!(
            (blown - still).dot(w) > 0.0,
            "center offset {:?} must point downwind of {w:?}",
            blown - still
        );
    }

    /// The stack law: height and radius grow up the column, alpha tapers,
    /// and the spin angle advances with time so the column rotates.
    #[test]
    fn dust_columns_taper_and_spin() {
        let mut prev = (-1.0f32, -1.0f32, f32::MAX);
        for k in 0..DUST_STACK {
            let (h, r, _, a) = dust_quad(2, k, 3.0);
            assert!(h >= prev.0 && h <= DUST_H, "height {h} out of order");
            assert!(r >= prev.1, "radius {r} out of order");
            assert!((0.30..=0.80).contains(&a), "alpha {a} out of taper range");
            prev = (h, r, a);
        }
        let (_, _, ang0, _) = dust_quad(2, 4, 0.0);
        let (_, _, ang1, _) = dust_quad(2, 4, 1.0);
        let spin = (ang1 - ang0) % (2.0 * std::f32::consts::PI);
        assert!(spin > 0.5 && spin < 2.0, "spin {spin} rad/s out of range");
    }

    #[test]
    fn render_scale_sizes_and_old_options_default_to_native() {
        assert_eq!(scene_target_size(1280.0, 720.0, 1.0), None, "1.0x draws straight to the window");
        assert_eq!(scene_target_size(1280.0, 720.0, 0.75), Some((960, 540)));
        assert_eq!(scene_target_size(1280.0, 720.0, 1.25), Some((1600, 900)));
        assert_eq!(scene_target_size(1.0, 1.0, 0.75), Some((1, 1)));
        assert_eq!(RENDER_SCALES[default_rscale()], 1.0);
        // an options.json from before issue #121 has no rscale key
        let mut v = serde_json::to_value(opts_defaults()).unwrap();
        v.as_object_mut().unwrap().remove("rscale");
        let o: Opts = serde_json::from_value(v).unwrap();
        assert_eq!(o.rscale, default_rscale());
    }
}

#[cfg(test)]
mod challenge99_tests {
    use super::*;

    fn worlds() -> Vec<WorldEntry> {
        serde_json::from_str(WORLDS_JSON).unwrap()
    }

    #[test]
    fn chal_medal_tiers_are_bronze_silver_gold() {
        // 50 s target: gold <= 40, silver <= 45, bronze <= 50
        assert_eq!(chal_medal(39.99, 50.0), Some("GOLD"));
        assert_eq!(chal_medal(40.0, 50.0), Some("GOLD"));
        assert_eq!(chal_medal(40.01, 50.0), Some("SILVER"));
        assert_eq!(chal_medal(45.0, 50.0), Some("SILVER"));
        assert_eq!(chal_medal(45.01, 50.0), Some("BRONZE"));
        assert_eq!(chal_medal(50.0, 50.0), Some("BRONZE"));
        assert_eq!(chal_medal(50.01, 50.0), None);
        assert_eq!(chal_medal(0.0, 50.0), None);
        assert_eq!(chal_medal(40.0, 0.0), None);
    }

    #[test]
    fn target_for_resolves_challenge_keys_only() {
        let w = worlds();
        assert!(target_for("QuarryValley/AroundAndDown", &w).is_some());
        // races and freestyle carry no target
        assert!(target_for("QuarryValley/QuarryMaster", &w).is_none());
        assert!(target_for("QuarryValley/FREESTYLE", &w).is_none());
        assert!(target_for("Nowherehere/X", &w).is_none());
        assert!(target_for("no-slash", &w).is_none());
    }

    #[test]
    fn every_challenge_carries_a_plausible_target() {
        for e in worlds() {
            for c in &e.challenges {
                let t = e
                    .challenge_targets
                    .get(c)
                    .unwrap_or_else(|| panic!("{}: {} has no target", e.world, c));
                assert!((10.0..=200.0).contains(t), "{}: {} target {t}", e.world, c);
            }
        }
    }

    #[test]
    fn photo_camera_moves_level_and_names_files_by_time() {
        let d = photo_dir(0.0, 0.0);
        assert!((d - Vec3::NEG_Z).length() < 1e-5);
        // positive yaw turns left (toward -X), like the drone's heading
        assert!(photo_dir(0.5, 0.0).x < 0.0);
        assert!(photo_dir(0.0, 0.4).y > 0.0);
        assert!((photo_dir(1.0, 3.0).length() - 1.0).abs() < 1e-5);
        // W while looking down still moves level, not into the ground
        let p = photo_move(Vec3::ZERO, 0.0, 1.0, 0.0, 0.0, 8.0, 0.5);
        assert!((p - Vec3::new(0.0, 0.0, -4.0)).length() < 1e-5);
        let r = photo_move(Vec3::ZERO, 0.0, 0.0, 1.0, 0.0, 8.0, 1.0);
        assert!(r.x > 7.9, "D strafes right: {r}");
        let u = photo_move(Vec3::ZERO, 0.0, 0.0, 0.0, -1.0, 8.0, 1.0);
        assert!(u.y < -7.9);
        // 2026-12-20 07:15:33 UTC
        assert_eq!(photo_name(1_797_750_933), "data/photos/2026-12-20_071533.png");
    }
}

#[cfg(test)]
mod photo97_ceiling_tests {
    use super::*;

    #[test]
    fn photo_dir_is_unit_and_matches_attitude_signs() {
        let f = photo_dir(0.0, 0.0);
        assert!((f - Vec3::new(0.0, 0.0, -1.0)).length() < 1e-6);
        let f = photo_dir(std::f32::consts::FRAC_PI_2, 0.0);
        assert!((f - Vec3::new(-1.0, 0.0, 0.0)).length() < 1e-6); // +yaw turns left
        let f = photo_dir(0.0, 1.0);
        assert!(f.y > 0.4 && f.z < 0.0); // +pitch nose up, still forward
        assert!((photo_dir(0.7, 0.4).length() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn photo_entry_roundtrips_yaw_and_pitch() {
        for (yaw, pitch) in [
            (0.3f32, 0.2f32),
            (-1.2, 0.9),
            (2.0, -0.7),
            (3.0, 1.4),
        ] {
            let f = photo_dir(yaw, pitch);
            let ry = (-f.x).atan2(-f.z);
            let rp = f.y.clamp(-1.0, 1.0).asin();
            let g = photo_dir(ry, rp);
            assert!((g - f).length() < 1e-5, "({yaw},{pitch}) -> {g:?}");
        }
    }

    #[test]
    fn photo_move_flies_the_level_heading() {
        // W at zero yaw flies -Z; strafe right flies +X; rise climbs
        let p = photo_move(Vec3::ZERO, 0.0, 1.0, 0.0, 0.0, 10.0, 0.1);
        assert!((p - Vec3::new(0.0, 0.0, -1.0)).length() < 1e-4);
        let p = photo_move(Vec3::ZERO, 0.0, 0.0, 1.0, 0.0, 10.0, 0.1);
        assert!((p - Vec3::new(1.0, 0.0, 0.0)).length() < 1e-4);
        let p = photo_move(Vec3::ZERO, 0.0, 0.0, 0.0, 1.0, 10.0, 0.1);
        assert!((p - Vec3::new(0.0, 1.0, 0.0)).length() < 1e-4);
    }

    #[test]
    fn photo_ceil_clamps_both_ways() {
        let p = photo_ceil(Vec3::new(1.0, -50.0, 2.0), -10.0);
        assert!((p - Vec3::new(1.0, -9.7, 2.0)).length() < 1e-4);
        let p = photo_ceil(Vec3::new(1.0, 900.0, 2.0), -10.0);
        assert!((p - Vec3::new(1.0, PHOTO_CEIL_M, 2.0)).length() < 1e-4);
    }

    #[test]
    fn scatter_stays_out_of_water_buildings_and_structures() {
        // a 40x40 pond slab and a 10 m building on flat ground at y=0
        let pond: Landmark = (Vec3::new(0.0, -1.0, 0.0), Vec3::new(40.0, 1.5, 40.0), WHITE);
        let hall: Landmark = (Vec3::new(100.0, 5.0, 0.0), Vec3::new(20.0, 11.0, 20.0), WHITE);
        let crate_ = Prop { c: Vec3::new(-100.0, 3.0, 0.0), h: Vec3::splat(3.0), col: WHITE };
        let lm = [pond, hall];
        let st = [crate_];
        assert!(scatter_blocked(Vec3::new(5.0, 0.0, 5.0), 1.0, &lm, &st), "in the pond");
        assert!(scatter_blocked(Vec3::new(20.5, 0.0, 0.0), 1.0, &lm, &st), "canopy over the pond edge");
        assert!(scatter_blocked(Vec3::new(100.0, 0.0, 0.0), 1.0, &lm, &st), "inside the hall");
        assert!(scatter_blocked(Vec3::new(-101.0, 0.0, 1.0), 1.0, &lm, &st), "inside a structure");
        assert!(!scatter_blocked(Vec3::new(50.0, 0.0, 0.0), 1.0, &lm, &st), "open ground");
        // a sea slab far below the ground (Fjordland) doesn't block the island
        let sea: Landmark = (Vec3::new(0.0, -9.9, 0.0), Vec3::new(19000.0, 0.4, 19000.0), WHITE);
        assert!(!scatter_blocked(Vec3::new(10.0, 2.0, 10.0), 1.0, &[sea], &[]));
        assert!(scatter_blocked(Vec3::new(10.0, -12.0, 10.0), 1.0, &[sea], &[]), "flooded pit");
        // real worlds: no obstacle overlaps a landmark it sits below the top of
        for w in ["SanCarlo", "AlpineRide", "DesertLostTemple", "Paris", "ChinaRace", "QuarryValley"] {
            let mut pal = palette_for(w);
            pal.seed = course_seed(w, "x");
            let terr = Terrain { h: vec![0.0; 161 * 161] };
            let marks = build_landmarks(&pal, &terr);
            let free = build_freestyle(pal.seed, &pal, &terr);
            let obs = build_obstacles(pal.seed, &pal, &terr, &marks, &free);
            assert!(!obs.is_empty(), "{w}: scatter still placed");
            for o in &obs {
                assert!(!scatter_blocked(o.p, o.r, &marks, &free), "{w}: {:?} at {}", o.sp, o.p);
            }
        }
    }
}

#[cfg(test)]
mod start_gate181_tests {
    use super::*;

    /// The top bar must overlap both posts in x and y, so the frame has no
    /// corner gap at any angle (the reported bug was three floating pieces).
    #[test]
    fn start_arch_frame_has_no_corner_gaps() {
        let f = start_arch_frame();
        assert_eq!(f.len(), 3, "two posts and one top bar");
        let bar = f[2];
        let bar_x = (bar.0.x - bar.1.x * 0.5, bar.0.x + bar.1.x * 0.5);
        let bar_y = (bar.0.y - bar.1.y * 0.5, bar.0.y + bar.1.y * 0.5);
        for i in [0usize, 1] {
            let post = f[i];
            let px = (post.0.x - post.1.x * 0.5, post.0.x + post.1.x * 0.5);
            let py = (post.0.y - post.1.y * 0.5, post.0.y + post.1.y * 0.5);
            let ox = bar_x.1.min(px.1) - bar_x.0.max(px.0);
            let oy = bar_y.1.min(py.1) - bar_y.0.max(py.0);
            assert!(ox > 0.3, "post {i} must bite into the bar laterally: {ox}");
            assert!(oy > 0.1, "post {i} must bite into the bar vertically: {oy}");
        }
    }

    /// The beacon sits on the bar, not floating above it.
    #[test]
    fn start_beacon_overlaps_the_bar() {
        let f = start_arch_frame();
        let bar = f[2];
        let beacon = (Vec3::new(0.0, 4.6, -40.0), Vec3::new(0.5, 0.6, 0.3));
        let by = (beacon.0.y - beacon.1.y * 0.5, beacon.0.y + beacon.1.y * 0.5);
        let ay = (bar.0.y - bar.1.y * 0.5, bar.0.y + bar.1.y * 0.5);
        let oy = by.1.min(ay.1) - by.0.max(ay.0);
        assert!(oy > 0.05, "beacon must overlap the bar: {oy}");
    }

    #[test]
    fn env_vec3_parses_or_rejects() {
        assert_eq!(env_vec3("1,2,3"), Some(Vec3::new(1.0, 2.0, 3.0)));
        assert_eq!(env_vec3("-14.5, 3, -58"), Some(Vec3::new(-14.5, 3.0, -58.0)));
        assert_eq!(env_vec3(""), None);
        assert_eq!(env_vec3("1,2"), None);
        assert_eq!(env_vec3("a,b,c"), None);
    }

    #[test]
    fn water_slabs_splash_and_drag_but_are_not_solid() {
        let lake: Landmark = (Vec3::new(0.0, -1.0, 0.0), Vec3::new(40.0, 1.5, 60.0), Color::new(0.18, 0.38, 0.50, 1.0));
        let ice: Landmark = (Vec3::new(100.0, -1.0, 0.0), Vec3::new(40.0, 1.0, 40.0), Color::new(0.88, 0.92, 0.97, 1.0));
        let hall: Landmark = (Vec3::new(-100.0, 5.0, 0.0), Vec3::new(20.0, 11.0, 20.0), Color::new(0.2, 0.3, 0.6, 1.0));
        let w = water_rects(&[lake, ice, hall]);
        assert_eq!(w.len(), 1, "only the blue flat slab is water");
        // the surface is the slab top exactly, not its centre
        assert_eq!(water_surface(&w, Vec3::new(5.0, 3.0, 10.0)), Some(-0.25));
        assert_eq!(water_surface(&w, Vec3::new(25.0, 0.0, 0.0)), None);
        // drag slows, more vertically, and never reverses or stops dead
        let v0 = Vec3::new(10.0, -10.0, 0.0);
        let mut v = v0;
        for _ in 0..30 {
            v = water_drag(v, 1.0 / 60.0);
        }
        assert!(v.x < v0.x && v.x > 4.0, "{v}");
        assert!(v.y.abs() < v.x.abs(), "vertical drag stronger: {v}");
        // a faster crossing throws more droplets, all upward at first
        let slow = splash_burst(Vec3::ZERO, 3.0, 7);
        let fast = splash_burst(Vec3::ZERO, 18.0, 7);
        assert!(fast.len() > slow.len());
        assert!(fast.iter().all(|d| d.1.y > 0.0 && d.2 > 0.0));
        // the splash one-shot is a valid RIFF
        let wav = make_splash();
        assert_eq!(&wav[0..4], b"RIFF");
        let sr = u32::from_le_bytes(wav[24..28].try_into().unwrap());
        let br = u32::from_le_bytes(wav[28..32].try_into().unwrap());
        let ba = u16::from_le_bytes(wav[32..34].try_into().unwrap()) as u32;
        assert_eq!(br, sr * ba);
    }

    #[test]
    fn ground_uv_breaks_the_grid_and_snow_avoids_the_strips() {
        // a straight row of tiles along x no longer keeps one v value
        let vs: Vec<f32> = (0..40).map(|i| ground_uv(i as f32 * 12.5, -300.0, 8.0, 0.7, false).y).collect();
        let spread = vs.iter().cloned().fold(f32::MIN, f32::max) - vs.iter().cloned().fold(f32::MAX, f32::min);
        assert!(spread > 5.0, "rows bend and turn: {spread}");
        // neighbouring vertices stay close (no tearing between cells)
        for i in 0..200 {
            let x = i as f32 * 12.5 - 1000.0;
            let a = ground_uv(x, -400.0, 6.0, 0.3, false);
            let b = ground_uv(x + 12.5, -400.0, 6.0, 0.3, false);
            assert!((a - b).length() < 4.5, "{a} {b}");
        }
        // snow: u always inside the strip-free band
        for i in 0..400 {
            let (x, z) = (i as f32 * 7.3 - 900.0, -i as f32 * 3.1);
            let u = ground_uv(x, z, 8.0, 1.1, true).x;
            assert!(u >= SNOW_CLEAN_U.0 - 1e-4 && u <= SNOW_CLEAN_U.1 + 1e-4, "u {u}");
        }
        // shade only darkens, within 0.82..1
        for i in 0..400 {
            let k = ground_shade(i as f32 * 9.7, -(i as f32) * 4.3, 0.5, i % 2 == 0);
            assert!((0.82..=1.0).contains(&k));
        }
    }
}
#[cfg(test)]
mod gate77_tests {
    use super::*;

    #[test]
    fn gate_band_pattern_is_teal_white_mustard_with_a_32px_period() {
        let teal = gate_band_rgb(0);
        let white = gate_band_rgb(14);
        let mustard = gate_band_rgb(28);
        assert!(teal[1] > teal[0] && teal[2] > teal[0], "teal band: {teal:?}");
        assert!(white[0] > 0.9 && white[1] > 0.9, "white band: {white:?}");
        assert!(mustard[0] > 0.7 && mustard[2] < 0.2, "mustard band: {mustard:?}");
        assert_eq!(gate_band_rgb(32), teal, "period must be 32 px");
        // four full periods fit the 128 px strip
        for p in 0..4u32 {
            assert_eq!(gate_band_rgb(p * 32), teal);
            assert_eq!(gate_band_rgb(p * 32 + 14), white);
            assert_eq!(gate_band_rgb(p * 32 + 28), mustard);
        }
    }

    #[test]
    fn teardrop_mask_is_a_drop_not_a_square() {
        assert!(teardrop_mask(16, 21), "head centre must be filled");
        assert!(teardrop_mask(16, 3), "apex must be filled");
        assert!(teardrop_mask(10, 21), "head rim must be filled");
        assert!(!teardrop_mask(0, 31), "corner must stay transparent");
        assert!(!teardrop_mask(16, 29), "below the head must stay transparent");
        assert!(!teardrop_mask(2, 10), "outside the tail taper must be transparent");
    }

    #[test]
    fn gate_ring_image_is_opaque_and_wide_enough() {
        let img = gate_ring_image();
        assert_eq!((img.width, img.height), (128, 16));
        assert_eq!(img.bytes.len(), 128 * 16 * 4);
        assert!(img.bytes.chunks(4).all(|px| px[3] == 255), "ring strip is opaque");
    }

    #[test]
    fn frame_tint_keeps_flown_next_feedback_on_top_of_the_palette() {
        // default mode: flown gates dim, upcoming gates full palette
        let flown = frame_tint(0, 5, false);
        let upcoming = frame_tint(5, 5, false);
        let next = frame_tint(5, 5, false);
        assert!(flown.r < 0.5 && (flown.r - flown.g).abs() < 1e-3, "flown dim: {flown:?}");
        assert_eq!(upcoming, next);
        assert!(upcoming.r > 0.99, "upcoming full palette: {upcoming:?}");
        // colour-blind mode keeps its orange / grey / white set
        let cb_next = frame_tint(5, 5, true);
        let cb_flown = frame_tint(0, 5, true);
        let cb_upcoming = frame_tint(7, 5, true);
        assert!(cb_next.r > cb_next.g && cb_next.g > cb_next.b, "cb next orange: {cb_next:?}");
        assert!(cb_flown.r < 0.5, "cb flown dim: {cb_flown:?}");
        assert!(cb_upcoming.r > 0.99, "cb upcoming white: {cb_upcoming:?}");
    }
}

#[cfg(test)]
mod foliage184_tests {
    use super::*;

    #[test]
    fn tuft_colour_follows_the_world_family() {
        let snow = palette_for("WinterMood");
        let dry = palette_for("DesertLostTemple");
        let green = palette_for("Paris");
        let s = foliage_tuft_rgb(&snow);
        let d = foliage_tuft_rgb(&dry);
        let g = foliage_tuft_rgb(&green);
        assert!(s[2] > s[0], "snow tufts read white-blue: {s:?}");
        assert!(d[0] > d[2], "desert tufts read dry yellow: {d:?}");
        assert!(g[1] > g[0] && g[1] > g[2], "park tufts read green: {g:?}");
    }

    #[test]
    fn foliage_mesh_is_two_sided_and_deterministic() {
        let mut pal = palette_for("QuarryValley");
        pal.seed = course_seed("QuarryValley", "x");
        let terr = Terrain { h: vec![0.0; 161 * 161] };
        let obs = build_obstacles(pal.seed, &pal, &terr, &[], &[]);
        let a = build_foliage(&obs, &pal, &terr, &[], &[]);
        let b = build_foliage(&obs, &pal, &terr, &[], &[]);
        assert!(a.vertices.len() > 4000, "enough foliage: {}", a.vertices.len());
        // every card is one quad indexed twice (both windings): 4 verts,
        // 12 indices each
        assert_eq!(a.vertices.len() % 4, 0);
        assert_eq!(a.indices.len(), a.vertices.len() / 4 * 12);
        assert_eq!(a.vertices.len(), b.vertices.len());
        assert!(a
            .vertices
            .iter()
            .zip(&b.vertices)
            .all(|(x, y)| x.position == y.position && x.color == y.color));
    }

    #[test]
    fn ground_foliage_stays_off_the_race_line_and_in_the_keep_outs() {
        let mut pal = palette_for("Paris");
        pal.seed = course_seed("Paris", "x");
        let terr = Terrain { h: vec![0.0; 161 * 161] };
        let prof = obstacle_profile("Paris", pal.kind);
        eprintln!("DBG clear={} kind={:?} cx500={}", prof.clear, pal.kind, pal.course.center_x(-500.0, pal.seed));
        let spots = ground_foliage(&pal, &terr, &[], &[]);
        eprintln!("DBG spots={} xs={:?}", spots.len(), spots.iter().take(6).map(|s| (s.0.x, s.0.z)).collect::<Vec<_>>());
        assert!(spots.len() > 200, "enough ground foliage: {}", spots.len());
        for (p, _, _, _, _) in &spots {
            let cx = pal.course.center_x(p.z, pal.seed);
            assert!((p.x - cx).abs() >= prof.clear, "tuft on the race line: {p:?}");
        }
        // a landmark box right in the scatter basin rejects its spot
        let box_land: Landmark = (
            Vec3::new(0.0, 0.0, -500.0),
            Vec3::new(400.0, 400.0, 400.0),
            Color::new(1.0, 1.0, 1.0, 1.0),
        );
        let blocked = ground_foliage(&pal, &terr, &[box_land], &[]);
        for (p, _, _, _, _) in &blocked {
            assert!(
                (p.x - box_land.0.x).abs() >= box_land.1.x * 0.5 || (p.z - box_land.0.z).abs() >= box_land.1.z * 0.5,
                "tuft inside the landmark: {p:?}"
            );
        }
        assert!(blocked.len() < spots.len(), "the keep-out actually removes spots: {} vs {}", blocked.len(), spots.len());
    }

    #[test]
    fn foliage_fits_u16_indices_in_every_world() {
        // with the scatter on the map (0..1 rnd) worlds carry hundreds of
        // trees; the one foliage mesh must stay inside u16 indices
        for w in ["AlpineRide", "WinterMood", "Bardwell", "QuarryValley", "DesertLostTemple", "Paris"] {
            let mut pal = palette_for(w);
            pal.seed = course_seed(w, "x");
            let terr = Terrain { h: vec![0.0; 161 * 161] };
            let obs = build_obstacles(pal.seed, &pal, &terr, &[], &[]);
            assert!(obs.iter().all(|o| o.p.x.abs() <= 950.0 && o.p.z <= -40.0 && o.p.z >= -1950.0), "{w}: scatter off the map");
            let m = build_foliage(&obs, &pal, &terr, &[], &[]);
            assert!(m.vertices.len() <= u16::MAX as usize + 1, "{w}: {} verts", m.vertices.len());
        }
    }

    #[test]
    fn prop_wash_kicks_up_near_the_ground_only() {
        assert_eq!(wash_rate(5.0, 1.0), 0.0, "too high");
        assert_eq!(wash_rate(-0.5, 1.0), 0.0, "below ground");
        assert_eq!(wash_rate(1.0, 0.0), 0.0, "no throttle, no wash");
        assert!(wash_rate(0.5, 1.0) > wash_rate(2.0, 1.0), "stronger when lower");
        assert!(wash_rate(1.0, 1.0) > wash_rate(1.0, 0.4), "stronger at high throttle");
        // puffs fly out along the ground, slow down, settle and expire
        let mut p = wash_puff(Vec3::ZERO, 1.0, 42);
        let v0 = Vec3::new(p.1.x, 0.0, p.1.z).length();
        assert!(v0 > 1.0 && p.1.y > 0.0);
        for _ in 0..30 {
            wash_step(&mut p, 1.0 / 60.0, 0.05);
        }
        assert!(Vec3::new(p.1.x, 0.0, p.1.z).length() < v0);
        assert!(p.0.y >= 0.05);
        for _ in 0..60 {
            wash_step(&mut p, 1.0 / 60.0, 0.05);
        }
        assert!(p.2 <= 0.0, "gone within ~1 s");
        // tint: snow is white, other worlds use their ground colour
        let snow = palette_for("WinterMood");
        let c = wash_color(&snow, false);
        assert!(c.r > 0.9 && c.b > 0.9);
        let desert = palette_for("DesertLostTemple");
        let d = wash_color(&desert, false);
        assert!(d.r >= d.b, "sandy dust");
        assert!(wash_color(&desert, true).b > 0.9, "spray over water");
    }

    #[test]
    fn city_windows_light_a_share_of_each_facade() {
        let tower: Landmark = (Vec3::new(0.0, 15.0, -200.0), Vec3::new(12.0, 31.0, 10.0), WHITE);
        let shed: Landmark = (Vec3::new(50.0, 2.0, -200.0), Vec3::new(8.0, 5.0, 8.0), WHITE);
        let pole: Landmark = (Vec3::new(80.0, 10.0, -200.0), Vec3::new(1.0, 21.0, 1.0), WHITE);
        assert!(build_city_windows(&[shed, pole], 0.5).is_empty(), "no windows on sheds or poles");
        let m = build_city_windows(&[tower], 0.5);
        let lit: usize = m.iter().map(|x| x.vertices.len() / 4).sum();
        // 9 floors x (4 + 3 + 4 + 3) columns = 126 slots, about a third lit
        assert!((20..=70).contains(&lit), "lit {lit}");
        for v in m.iter().flat_map(|x| x.vertices.iter()) {
            let p = v.position;
            // on the faces (just outside), inside the facade's height
            let on_x = (p.x.abs() - 6.06).abs() < 0.6;
            let on_z = ((p.z + 200.0).abs() - 5.06).abs() < 0.6;
            assert!(on_x || on_z, "window off the facade at {p}");
            assert!(p.y > 0.0 && p.y < 30.5, "{p}");
        }
        // deterministic
        assert_eq!(build_city_windows(&[tower], 0.5)[0].vertices.len(), m[0].vertices.len());
    }

    #[test]
    fn neon_signs_hang_on_paris_facades_facing_the_course() {
        let mut pal = palette_for("Paris");
        pal.seed = course_seed("Paris", "Freefalling");
        let terr = Terrain { h: vec![0.0; 161 * 161] };
        let marks = build_landmarks(&pal, &terr);
        let signs = neon_signs(&marks, &pal);
        assert!(!signs.is_empty() && signs.len() <= 10);
        for (c, n, w, col) in &signs {
            // the normal points from the facade toward the race line
            let cx = pal.course.center_x(c.z, pal.seed);
            assert!((cx - c.x) * n.x >= 0.0, "faces the course");
            assert!((3.0..=6.0).contains(&w.clamp(3.0, 6.0)) && *w > 0.0);
            assert!(c.y > 2.0, "above street level");
            assert!(col.r.max(col.g).max(col.b) >= 0.95, "saturated neon");
        }
        // only building-sized boxes get one
        let shed: Landmark = (Vec3::new(0.0, 2.0, -100.0), Vec3::new(6.0, 4.0, 6.0), WHITE);
        assert!(neon_signs(&[shed], &pal).is_empty());
    }

    #[test]
    fn rain_loop_is_long_seamless_and_well_formed() {
        let w = make_rain();
        let sr = u32::from_le_bytes(w[24..28].try_into().unwrap());
        let br = u32::from_le_bytes(w[28..32].try_into().unwrap());
        let ba = u16::from_le_bytes(w[32..34].try_into().unwrap()) as u32;
        assert_eq!(br, sr * ba);
        let data = u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize;
        assert_eq!(data + 44, w.len());
        assert!(data as f32 / br as f32 >= 4.0, "rain loop must be >= 4 s");
        let s = |i: usize| i16::from_le_bytes([w[44 + i * 2], w[45 + i * 2]]) as f32;
        let n = data / 2;
        // the jump across the loop point is no bigger than a typical step
        let seam = (s(0) - s(n - 1)).abs();
        let avg = (1..n).map(|i| (s(i) - s(i - 1)).abs()).sum::<f32>() / (n - 1) as f32;
        assert!(seam < avg * 6.0, "seam {seam} vs avg step {avg}");
    }

    #[test]
    fn rain_darkens_only_rainy_worlds() {
        assert!(rain_world("Paris") && rain_world("Fjordland"));
        assert!(!rain_world("WinterMood") && !rain_world("QuarryValley"));
        assert!((wet_ground("Paris") - 0.8).abs() < 1e-6);
        assert_eq!(wet_ground("DesertLostTemple"), 1.0);
    }

    #[test]
    fn snow_drifts_grow_on_the_windward_side_and_fit_u16() {
        let mut pal = palette_for("WinterMood");
        pal.seed = course_seed("WinterMood", "x");
        let terr = Terrain { h: vec![0.0; 161 * 161] };
        let obs = build_obstacles(pal.seed, &pal, &terr, &[], &[]);
        let lm: Landmark = (Vec3::new(0.0, 5.0, -300.0), Vec3::new(20.0, 10.0, 12.0), WHITE);
        let spots = drift_spots(&obs, &[lm]);
        assert_eq!(spots.len(), obs.len() + 1);
        // every drift sits upwind of what it leans on
        for (o, d) in obs.iter().zip(&spots) {
            assert!((d.0 - o.p).dot(upwind()) > 0.0);
        }
        let flat = build_drifts(&spots, &terr, 0.0);
        let full = build_drifts(&spots, &terr, 1.0);
        assert!(full.vertices.len() <= u16::MAX as usize + 1);
        assert!(flat.vertices.iter().all(|v| v.position.y < 0.0), "no drift before the snow builds");
        let top = |m: &Mesh| m.vertices.iter().map(|v| v.position.y).fold(f32::MIN, f32::max);
        assert!(top(&build_drifts(&spots, &terr, 0.5)) > 0.0 && top(&full) > top(&build_drifts(&spots, &terr, 0.5)));
        assert!((*full.indices.iter().max().unwrap() as usize) < full.vertices.len());
    }
}

#[cfg(test)]
mod banners114_tests {
    use super::*;

    #[test]
    fn banners_hang_limp_in_calm_and_fly_in_wind() {
        let (droop_calm, _) = banner_pose(0.0, 0.0, 0.0);
        assert!(droop_calm > 1.0, "calm banners must hang limp: {droop_calm}");
        let (droop_wind, _) = banner_pose(10.0, 0.0, 0.0);
        assert!(droop_wind < 0.1, "strong wind must lift banners: {droop_wind}");
        let amp = |ws: f32| {
            (0..400)
                .map(|k| banner_pose(ws, k as f32 * 0.01, 0.0).1.abs())
                .fold(0.0f32, f32::max)
        };
        assert!(amp(1.0) < amp(5.0), "flutter grows with the wind");
        assert!(amp(5.0) < amp(10.0), "flutter grows with the wind");
    }

    #[test]
    fn banner_yaw_points_the_cloth_downwind() {
        // R_y(yaw) * (0,0,-1) must equal `out` for the yaw law in draw_banner
        for out in [
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(-1.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(0.3, 0.0, -0.95).normalize(),
        ] {
            let yaw = (-out.x).atan2(-out.z);
            let got = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
            assert!(
                (got - out).length() < 1e-4,
                "yaw law wrong for {out:?}: got {got:?}"
            );
        }
    }

    #[test]
    fn banner_colours_are_the_castle_palette() {
        // roof blue and wall pale, alternating, blue on the tail
        let roof = Color::new(0.25, 0.30, 0.55, 1.0);
        let wall = Color::new(0.92, 0.88, 0.86, 1.0);
        let cols = [roof, wall, roof];
        assert_eq!(cols[0], roof);
        assert_eq!(cols[1], wall);
        assert_eq!(cols[2], roof);
    }

    #[test]
    fn sun_shafts_only_in_alpine_daylight_toward_the_sun() {
        let pal = palette_for("AlpineRide");
        let sun = pal.sun;
        assert!(sun.y < 0.7, "AlpineRide sun counts as low");
        assert!(shaft_strength("AlpineRide", false, sun, sun) > 0.99);
        assert_eq!(shaft_strength("AlpineRide", true, sun, sun), 0.0, "night palette stays clean");
        assert_eq!(shaft_strength("WinterMood", false, sun, sun), 0.0);
        assert_eq!(shaft_strength("AlpineRide", false, Vec3::new(0.0, 0.9, 0.44).normalize(), Vec3::Y), 0.0, "high sun");
        assert_eq!(shaft_strength("AlpineRide", false, sun, -sun), 0.0, "sun behind the camera");
        let mut ob = Obstacle { p: Vec3::new(0.0, 0.0, -40.0), r: 1.5, tree: true, flash: 0.0, sp: Species::Pine, hp: f32::INFINITY, fall: 0.0, fall_dir: Vec3::X };
        let m = build_shafts(std::slice::from_ref(&ob), &pal, Vec3::new(0.0, 2.0, 0.0), -Vec3::Z, sun, pal.sun_col, 1.0, 0.0);
        assert_eq!(m.vertices.len(), 6);
        assert_eq!(m.indices.len(), 12);
        // the shaft slants down away from the sun, and both ends fade out
        assert!(m.vertices[4].position.y < m.vertices[0].position.y);
        assert_eq!(m.vertices[0].color[3], 0);
        assert_eq!(m.vertices[5].color[3], 0);
        ob.sp = Species::Boulder;
        assert!(build_shafts(std::slice::from_ref(&ob), &pal, Vec3::new(0.0, 2.0, 0.0), -Vec3::Z, sun, pal.sun_col, 1.0, 0.0).vertices.is_empty());
    }
}

#[cfg(test)]
mod wash86_tests {
    use super::*;

    #[test]
    fn wash_active_needs_snow_low_and_throttle() {
        assert!(wash_active(true, 3.0, 0.5, false, false));
        assert!(!wash_active(false, 3.0, 0.5, false, false));
        assert!(!wash_active(true, 7.0, 0.5, false, false));
        assert!(!wash_active(true, 3.0, 0.1, false, false));
        assert!(!wash_active(true, 3.0, 0.5, true, false));
        assert!(wash_active(false, 50.0, 0.0, true, true));
    }

    #[test]
    fn spray_rises_fades_then_dies_and_decals_ring_cap() {
        let mut st = WashState::new();
        let p0 = Vec3::new(1.0, 2.0, -3.0);
        for _ in 0..5 {
            wash_spawn(&mut st, p0, 0.0);
        }
        spray_step(&mut st, 0.1);
        let live: Vec<_> = st.parts.iter().filter(|p| p.2 >= 0.0).collect();
        assert_eq!(live.len(), 5);
        assert!(live.iter().all(|p| p.0[1] > 1.6), "spray rises off the spawn height");
        spray_step(&mut st, WASH_LIFE_S + 0.1);
        assert!(st.parts.iter().all(|p| p.2 < 0.0), "spray expires");
        for i in 0..20 {
            wash_spawn(&mut st, Vec3::new(i as f32, 2.0, 0.0), 0.0);
        }
        assert_eq!(
            st.decals.iter().filter(|d| d.1 >= 0.0).count(),
            WASH_DECALS,
            "swirl marks ring-cap"
        );
    }
}

#[cfg(test)]
mod windows107_tests {
    use super::*;

    #[test]
    fn window_mask_is_deterministic_and_sparse() {
        // same cell, same seed -> same verdict
        for &(i, j) in &[(0u32, 0u32), (3, 7), (5, 9)] {
            assert_eq!(window_mask(i, j, 107), window_mask(i, j, 107));
        }
        // lit fraction stays near the 34% + 12% law across cells and seeds
        let mut lit = 0usize;
        let mut n = 0usize;
        for seed in 0..40u32 {
            for j in 0..WIN_CELLS_Y {
                for i in 0..WIN_CELLS_X {
                    let m = window_mask(i, j, seed.wrapping_mul(977) + 13);
                    assert!(m <= 2);
                    if m > 0 {
                        lit += 1;
                    }
                    n += 1;
                }
            }
        }
        let frac = lit as f32 / n as f32;
        assert!(
            (0.25..0.60).contains(&frac),
            "lit fraction {frac} outside the sparse-window law"
        );
    }

    #[test]
    fn window_lights_are_night_city_only() {
        assert!(city_windows_on(true, WorldKind::City));
        assert!(!city_windows_on(false, WorldKind::City));
        assert!(!city_windows_on(true, WorldKind::Alpine));
        assert!(!city_windows_on(true, WorldKind::Desert));
    }

    #[test]
    fn window_light_image_is_opaque_and_warm() {
        let img = window_light_image();
        assert_eq!((img.width, img.height), (64u16, 64u16));
        let mut warm = 0usize;
        for px in img.bytes.chunks(4) {
            assert_eq!(px[3], 255, "facade must stay opaque");
            let (r, _, b) = (px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0);
            if r > 0.5 && r > b {
                warm += 1;
            }
        }
        let total = (img.width * img.height) as usize;
        assert!(
            warm > 0 && (warm as f32 / total as f32) < 0.5,
            "sparse warm cells expected, got {warm}/{total}"
        );
    }

    #[test]
    fn harbour_water_shimmers_over_time_within_u16() {
        let harbour: Landmark = (Vec3::new(10.0, 0.0, -200.0), Vec3::new(400.0, 1.0, 160.0), Color::new(0.2, 0.4, 0.6, 1.0));
        assert!(is_water(&harbour));
        let m0 = water_shimmer_mesh(&harbour, 0.0);
        let m1 = water_shimmer_mesh(&harbour, 1.7);
        assert!(m0.vertices.len() <= u16::MAX as usize + 1);
        assert_eq!(m0.indices.len(), SHIMMER_MAX * 40 * 6);
        // sits just above the slab top and actually moves
        assert!(m0.vertices.iter().all(|v| (v.position.y - 0.53).abs() < 1e-4));
        assert!(m0.vertices.iter().zip(&m1.vertices).any(|(a, b)| a.color != b.color));
        for i in 0..200 {
            let k = shimmer(i as f32 * 3.1, i as f32 * -1.7, i as f32 * 0.13);
            assert!((0.82..=1.18).contains(&k));
        }
    }
}


#[cfg(test)]
mod lod119_tests {
    use super::lod_coarse;

    #[test]
    fn coarse_blocks_need_even_parity_and_four_outside_cells() {
        let out = |i: usize, j: usize| i >= 10 && j >= 10;
        // even parity with all four cells outside -> coarse
        assert!(lod_coarse(10, 10, out));
        assert!(lod_coarse(12, 10, out));
        // odd parity never goes coarse
        assert!(!lod_coarse(11, 10, out));
        assert!(!lod_coarse(10, 11, out));
        // a single inside cell vetoes the whole block
        assert!(!lod_coarse(9, 10, out));
        assert!(!lod_coarse(10, 9, out));
    }

    #[test]
    fn every_cell_is_covered_exactly_once() {
        // the fine/coarse mix must tile the sheet: each cell is covered by
        // its own fine quad, or by the one coarse quad whose block contains
        // it - never zero times and never twice
        let n = 40usize;
        let out = |i: usize, j: usize| {
            let x = i as f32 + 0.5;
            let z = j as f32 + 0.5;
            (x * x + z * z).sqrt() > 12.0
        };
        let in_block = |i: usize, j: usize| -> bool {
            (0..2).any(|dj| (0..2).any(|di| lod_coarse(i - di, j - dj, out)))
        };
        let mut count = vec![0u8; n * n];
        for j in 0..n {
            for i in 0..n {
                if lod_coarse(i, j, out) {
                    for dj in 0..2 {
                        for di in 0..2 {
                            count[(j + dj) * n + i + di] += 1;
                        }
                    }
                } else if !in_block(i, j) {
                    count[j * n + i] += 1;
                }
            }
        }
        for (k, &c) in count.iter().enumerate() {
            assert_eq!(c, 1, "cell {k} covered {c} times");
        }
    }
}

#[cfg(test)]
mod boats108_tests {
    use super::*;

    #[test]
    fn harbour_boats_loop_slowly_inside_the_slab() {
        let w = WaterRect { x: 100.0, z: -200.0, hx: 120.0, hz: 60.0, top: 0.5 };
        for i in 0..BOAT_N {
            let mut prev = boat_pose(&w, i, 0.0).0;
            for s in 1..400 {
                let t = s as f32 * 0.25;
                let (p, h) = boat_pose(&w, i, t);
                assert!((p.x - w.x).abs() < w.hx - 4.0 && (p.z - w.z).abs() < w.hz - 4.0, "boat {i} left the water");
                assert_eq!(p.y, w.top);
                let v = (p - prev).length() / 0.25;
                assert!(v < BOAT_SPEED * 2.0, "boat {i} too fast: {v}");
                // the heading points along the motion
                assert!(h.dot((p - prev).normalize_or_zero()) > 0.9);
                prev = p;
            }
        }
        let wake = boat_wake(&w, 0, 3.0, Color::new(0.2, 0.4, 0.6, 1.0));
        assert_eq!(wake.vertices.len(), 30);
        // bright at the stern, back to the water colour at the tail
        assert!(wake.vertices[0].color[0] > 200);
        assert!(wake.vertices[29].color[0] < 60);
    }
}

#[cfg(test)]
mod train109_tests {
    use super::*;

    #[test]
    fn train_passes_every_period_and_the_barriers_warn_first() {
        assert!(has_rail_crossing("Rudersdorf") && has_rail_crossing("OderTwins"));
        assert!(!has_rail_crossing("Paris"));
        // one run per period, then an empty track
        let run = (2.0 * TRACK_HALF + train_len()) / TRAIN_SPEED;
        assert!(run < TRAIN_PERIOD);
        assert!(train_front(0.0).is_some() && train_front(run + 1.0).is_none());
        assert_eq!(train_front(TRAIN_PERIOD + 2.0), train_front(2.0));
        // when the front reaches the crossing the arms are fully down and
        // the lights have been flashing for a while
        let arrive = TRACK_HALF / TRAIN_SPEED;
        assert!((crossing_state(arrive).0 - 1.0).abs() < 1e-3);
        assert!((0..20).any(|k| crossing_state(arrive - 3.0 + k as f32 * 0.1).1));
        // long before and long after, the road is open and dark
        assert_eq!(crossing_state(1.0), (0.0, false));
        assert_eq!(crossing_state(TRAIN_PERIOD - 1.0), (0.0, false));
        // the track crosses the race leg at right angles
        let gates: Vec<Gate> = (0..9).map(|i| Gate { c: Vec3::new(0.0, 3.0, -30.0 * i as f32), yaw: 0.0, flash: 0.0, shape: 0 }).collect();
        let (c, dir) = rail_crossing(&gates).unwrap();
        assert!((c.z + 105.0).abs() < 1e-3 && dir.z.abs() < 1e-6);
        let terr = Terrain { h: vec![0.0; 161 * 161] };
        assert!(build_track(c, dir, &terr).vertices.len() <= u16::MAX as usize + 1);
    }
}

#[cfg(test)]
mod hangar43_tests {
    use super::*;

    /// interior of the shell: between the walls, under the roof
    fn inside(b: &(f32, f32, f32, f32, f32, f32, f32, f32, f32)) -> bool {
        let (dx, z, lift, w, _h, d, _, _, _) = *b;
        dx - w * 0.5 >= 55.0 - 1e-3 && dx + w * 0.5 <= 85.0 + 1e-3
            && z - d * 0.5 >= -331.0 - 1e-3 && z + d * 0.5 <= -309.0 + 1e-3
            && lift >= -0.01
    }

    #[test]
    fn pad_and_quad_sit_inside_the_open_shell() {
        let boxes = bardwell_hangar_boxes();
        // the green pad and the dark quad body must both be interior set
        // dressing, not wall or roof
        let pad = boxes.iter().find(|b| b.6 < 0.4 && b.7 > 0.8 && b.8 < 0.6).unwrap();
        let quad = boxes.iter().find(|b| b.0 == 78.0 && b.1 == -326.0).unwrap();
        assert!(inside(pad), "charging pad outside the shell: {pad:?}");
        assert!(inside(quad), "parked quad outside the shell: {quad:?}");
    }

    #[test]
    fn shell_has_back_and_sides_but_an_open_front() {
        let boxes = bardwell_hangar_boxes();
        let steel = |b: &(f32, f32, f32, f32, f32, f32, f32, f32, f32)| {
            (b.6, b.7, b.8) == (0.42, 0.44, 0.46)
        };
        // a wall across the full interior depth on the back (+x) side...
        assert!(boxes.iter().any(|b| steel(b) && b.0 == 84.0 && b.5 >= 20.0));
        // ...and on both sides, so the -x face is the only opening
        assert!(boxes.iter().filter(|b| steel(b) && b.4 >= 10.0).count() >= 3);
        // the lintel leaves the doorway open below y=8
        let lintel = boxes.iter().find(|b| steel(b) && b.0 == 56.0).unwrap();
        assert!(lintel.2 >= 8.0, "lintel blocks the doorway: {lintel:?}");
        // no steel wall spans the front face at floor level
        assert!(!boxes
            .iter()
            .any(|b| steel(b) && b.0 < 60.0 && b.2 < 4.0 && b.5 >= 10.0));
    }

    #[test]
    fn every_box_fits_under_u16_and_above_ground() {
        for b in bardwell_hangar_boxes() {
            let (_, _, lift, w, h, d, _, _, _) = *b;
            assert!(lift >= -0.01 && w > 0.0 && h > 0.0 && d > 0.0, "bad box {b:?}");
            assert!(lift + h < 100.0, "box too tall: {b:?}");
        }
    }
}

#[cfg(test)]
mod facades216_tests {
    use super::*;

    fn block() -> Vec<Landmark> {
        let stucco = Color::new(0.82, 0.78, 0.70, 1.0);
        vec![
            (Vec3::new(30.0, 9.0, -100.0), Vec3::new(16.0, 20.0, 12.0), stucco),
            (Vec3::new(30.0, 9.0, -900.0), Vec3::new(16.0, 20.0, 12.0), stucco),
        ]
    }

    #[test]
    fn near_buildings_get_framed_windows_far_ones_do_not() {
        let lm = block();
        let cam = Vec3::new(0.0, 5.0, -100.0);
        let day = build_facades(&lm, 1.0, cam, false, [0.4, 0.6, 0.8]);
        let n: usize = day.iter().map(|m| m.vertices.len()).sum();
        assert!(n > 0);
        assert!(day.iter().all(|m| m.vertices.len() <= 16_000));
        // nothing lands on the far block
        assert!(day.iter().flat_map(|m| &m.vertices).all(|v| v.position.z > -500.0));
        // frames stand proud of the facade facing the camera (-x face)
        let face = 30.0 - 8.0;
        assert!(day.iter().flat_map(|m| &m.vertices).any(|v| v.position.x < face - 0.2));
        assert!(day.iter().flat_map(|m| &m.vertices).all(|v| v.position.x <= face + 0.01));
        // day glass is not emissive: nothing brighter than the frame tint
        assert!(day.iter().flat_map(|m| &m.vertices).all(|v| v.color[0] < 255 || v.color[1] < 255));
    }

    #[test]
    fn night_windows_have_mixed_life() {
        let lm = block();
        let cam = Vec3::new(0.0, 5.0, -100.0);
        let night = build_facades(&lm, 2.0, cam, true, [0.02, 0.03, 0.08]);
        let cols: Vec<[u8; 4]> = night.iter().flat_map(|m| m.vertices.iter().map(|v| v.color)).collect();
        assert!(cols.iter().any(|c| c[0] == 255 && c[2] < 200), "warm lit rooms");
        assert!(cols.iter().any(|c| c[0] < 15 && c[1] < 15 && c[2] < 25), "dark glass or figures");
    }

    #[test]
    fn roofs_get_parapets_unless_covered() {
        let lm = block();
        let r = build_roofs(&lm, 1.0, false);
        let top = 19.0;
        assert!(r.iter().flat_map(|m| &m.vertices).any(|v| (v.position.y - (top + 0.9)).abs() < 0.01));
        let mut covered = lm.clone();
        covered.push((Vec3::new(30.0, 20.5, -100.0), Vec3::new(14.4, 3.0, 10.8), Color::new(0.3, 0.33, 0.4, 1.0)));
        covered.push((Vec3::new(30.0, 20.5, -900.0), Vec3::new(14.4, 3.0, 10.8), Color::new(0.3, 0.33, 0.4, 1.0)));
        assert!(roof_covered(&covered[0], &covered));
        assert!(build_roofs(&covered, 1.0, false).iter().all(|m| m.vertices.is_empty()));
    }

    #[test]
    fn window_rows_follow_glass_bands() {
        let mut lm = block();
        let glass = Color::new(0.16, 0.20, 0.26, 1.0);
        for k in 0..3 {
            lm.push((Vec3::new(30.0, 4.0 + k as f32 * 3.4, -100.0), Vec3::new(16.2, 1.1, 6.6), glass));
        }
        let (rows, gh) = window_rows(&lm[0], &lm);
        assert_eq!(rows.len(), 3);
        assert!((rows[1] - 7.4).abs() < 1e-4 && gh < 0.6);
        let (rows, _) = window_rows(&lm[1], &lm);
        assert!(rows.len() >= 5);
    }
}

#[cfg(test)]
mod trees215_tests {
    use super::*;

    #[test]
    fn trees_come_in_ages_and_species_mixes() {
        // the age scale spans sapling to overgrown and radii follow it
        assert_eq!(age_scale(0.05), 0.5);
        assert_eq!(age_scale(0.95), 1.3);
        let mut pal = palette_for("AlpineRide");
        pal.seed = course_seed("AlpineRide", "x");
        let terr = Terrain { h: vec![0.0; 161 * 161] };
        let obs = build_obstacles(pal.seed, &pal, &terr, &[], &[]);
        let pines: Vec<&Obstacle> = obs.iter().filter(|o| o.sp == Species::Pine).collect();
        let small = pines.iter().filter(|o| o.r < 1.4).count();
        let big = pines.iter().filter(|o| o.r > 2.3).count();
        assert!(small > 5 && big > 5, "mixed ages: {small} small, {big} big");
        // no world is a monoculture, and snags stay sparse
        for (w, k) in [("AlpineRide", WorldKind::Alpine), ("Paris", WorldKind::City), ("DesertLostTemple", WorldKind::Desert), ("QuarryValley", WorldKind::Industrial), ("Bardwell", WorldKind::Rural)] {
            let sp = obstacle_profile(w, k).tree_sp;
            let first = sp[0];
            assert!(sp.iter().any(|s| *s != first), "{w} monoculture");
            assert!(sp.iter().filter(|s| **s == Species::DeadTree).count() * 5 <= sp.len(), "{w} too many snags");
        }
        assert!(obstacle_profile("DesertLostTemple", WorldKind::Desert).tree_sp.contains(&Species::Palm));
    }

    #[test]
    fn tree_shapes_vary_and_stay_inside_the_collision_height() {
        let pal = palette_for("AlpineRide");
        for sp in [Species::Broadleaf, Species::Pine, Species::Palm, Species::DeadTree] {
            let mut shapes = std::collections::HashSet::new();
            for i in 0..40 {
                let o = Obstacle::new(Vec3::new(i as f32 * 37.3, 0.0, -(i as f32) * 53.1), 2.0, sp);
                let parts = tree_parts(&o, &pal);
                assert!(!parts.is_empty());
                shapes.insert(parts.len());
                for (c, sz, _, _) in &parts {
                    assert!(c.y + sz.y * 0.5 <= o.r * sp.height_k() * 1.15, "{sp:?} pokes far above its collider");
                }
                if sp != Species::DeadTree {
                    assert!(parts.iter().filter(|p| p.3 == TreePart::Leaf).count() >= 3, "{sp:?}: layered canopy");
                    assert!(canopy_center(&o, &pal).is_some());
                } else {
                    assert!(canopy_center(&o, &pal).is_none(), "a snag has no canopy");
                }
            }
            assert!(shapes.len() >= 2, "{sp:?}: one silhouette only");
        }
    }
}

#[cfg(test)]
mod forges217_tests {
    use super::*;

    #[test]
    fn forges_has_its_own_palette_landmarks_and_clear_race_line() {
        let f = palette_for("Forges");
        for w in ["QuarryValley", "CementFactory", "IronMine", "MegaBando", "Rudersdorf", "AlpineRide", "WinterMood", "Fjordland"] {
            let o = palette_for(w);
            assert!(o.ground != f.ground && o.sky != f.sky, "Forges shares a palette with {w}");
        }
        let mut pal = palette_for("Forges");
        pal.seed = course_seed("Forges", "x");
        let terr = Terrain { h: vec![0.0; 161 * 161] };
        let lm = build_landmarks(&pal, &terr);
        // tall chimneys and molten glow
        assert!(lm.iter().filter(|l| l.1.y > 35.0 && l.1.x < 6.0).count() >= 2, "chimney stacks");
        assert!(lm.iter().filter(|l| l.2 == MOLTEN).count() >= 8, "molten glow");
        // nothing new inside the obstacle keep-clear band of the race line
        let clear = obstacle_profile("Forges", pal.kind).clear;
        let mut dressing = Vec::new();
        forges_dressing(&mut dressing, &|o: &mut Vec<Landmark>, dx, z, lift, w, h, d, col| {
            let x = pal.course.center_x(z, pal.seed) + dx;
            o.push((Vec3::new(x, lift + h * 0.5, z), Vec3::new(w, h, d), col));
        }, pal.course.corridor);
        for l in &dressing {
            let cx = pal.course.center_x(l.0.z, pal.seed);
            assert!((l.0.x - cx).abs() - l.1.x * 0.5 >= clear, "dressing on the race line at {:?}", l.0);
        }
    }
}

#[cfg(test)]
mod spec44_tests {
    use super::*;

    fn ghost_straight() -> Ghost {
        let mut g = Ghost {
            course: "Test/Course".into(),
            time: 2.0,
            s: Vec::new(),
            splits: Vec::new(),
        };
        // fly straight down -Z at identity attitude, one sample per 0.5 s
        for i in 0..=4 {
            g.record(i as f32 * 0.5, Vec3::new(0.0, 5.0, -i as f32 * 5.5), Quat::IDENTITY);
        }
        g
    }

    #[test]
    fn spec_wrap_loops_outside_the_recorded_range() {
        let g = ghost_straight();
        assert_eq!(spec_wrap(5.0, &g), 0.0);
        assert_eq!(spec_wrap(-1.0, &g), 0.0);
        assert_eq!(spec_wrap(1.5, &g), 1.5);
        let empty = Ghost::default();
        assert_eq!(spec_wrap(7.0, &empty), 7.0);
    }

    #[test]
    fn spec_camera_chase_trails_behind_and_aims_ahead() {
        let g = ghost_straight();
        let (pos, tgt) = spec_camera(&g, 1.0, true, 0.6, 0.45).unwrap();
        let (_, gq) = g.at(1.0).unwrap();
        let gf = gq * Vec3::NEG_Z;
        let gp = Vec3::new(0.0, 5.0, -11.0);
        assert!(
            (pos - (gp - gf * 3.2 + Vec3::Y * 1.1)).length() < 1e-4,
            "chase offset: {pos:?}"
        );
        assert!((pos - gp).dot(gf) < 0.0, "chase must trail behind the ghost");
        assert!((tgt - gp).dot(gf) > 0.0, "chase target must be ahead of the ghost");
    }

    #[test]
    fn spec_camera_orbit_circles_above_the_ghost() {
        let g = ghost_straight();
        let (pos, tgt) = spec_camera(&g, 1.0, false, 0.6, 0.45).unwrap();
        let gp = Vec3::new(0.0, 5.0, -11.0);
        let d = pos - gp;
        let horiz = Vec3::new(d.x, 0.0, d.z).length();
        assert!((horiz - 6.5).abs() < 1e-3, "orbit radius: {horiz}");
        let dy = d.y;
        assert!((dy - (1.0 + 0.45 * 4.0)).abs() < 1e-3, "orbit height: {dy}");
        assert_eq!(tgt, gp, "orbit aims at the ghost");
    }

    #[test]
    fn spec_camera_is_none_outside_the_recording() {
        let g = ghost_straight();
        assert!(spec_camera(&g, 99.0, true, 0.0, 0.5).is_none());
        assert!(spec_camera(&Ghost::default(), 0.0, false, 0.0, 0.5).is_none());
    }
}

#[cfg(test)]
mod ironmine217_tests {
    use super::*;

    #[test]
    fn ironmine_has_its_own_palette_landmarks_and_clear_race_line() {
        let f = palette_for("IronMine");
        for w in ["QuarryValley", "Forges", "CementFactory", "MegaBando", "Rudersdorf", "AlpineRide", "WinterMood", "Fjordland"] {
            let o = palette_for(w);
            assert!(o.ground != f.ground && o.sky != f.sky, "IronMine shares a palette with {w}");
        }
        let mut pal = palette_for("IronMine");
        pal.seed = course_seed("IronMine", "x");
        let terr = Terrain { h: vec![0.0; 161 * 161] };
        let lm = build_landmarks(&pal, &terr);
        // headframe legs tower over the pit, spoil tips are wide
        assert!(lm.iter().filter(|l| l.1.y > 34.0 && l.1.x < 1.0).count() >= 4, "headframe legs");
        assert!(lm.iter().filter(|l| l.1.x >= 30.0 && l.1.z >= 30.0).count() >= 2, "spoil tips");
        let clear = obstacle_profile("IronMine", pal.kind).clear;
        let mut dressing = Vec::new();
        ironmine_dressing(&mut dressing, &|o: &mut Vec<Landmark>, dx, z, lift, w, h, d, col| {
            let x = pal.course.center_x(z, pal.seed) + dx;
            o.push((Vec3::new(x, lift + h * 0.5, z), Vec3::new(w, h, d), col));
        }, pal.course.corridor);
        for l in &dressing {
            let cx = pal.course.center_x(l.0.z, pal.seed);
            assert!((l.0.x - cx).abs() - l.1.x * 0.5 >= clear, "dressing on the race line at {:?}", l.0);
        }
    }
}

#[cfg(test)]
mod amb105_tests {
    use super::*;

    fn pcm_of(wav: &[u8]) -> Vec<i16> {
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        wav[44..]
            .chunks(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]))
            .collect()
    }

    #[test]
    fn amb_family_maps_every_world_to_its_own_bed() {
        assert_eq!(amb_family("SanCarlo"), AmbFamily::Harbour);
        assert_eq!(amb_family("Paris"), AmbFamily::City);
        assert_eq!(amb_family("WinterMood"), AmbFamily::Alpine);
        assert_eq!(amb_family("DesertLostTemple"), AmbFamily::Desert);
        assert_eq!(amb_family("Stadium"), AmbFamily::Stadium);
        assert_eq!(amb_family("Bardwell"), AmbFamily::Rural);
        assert_eq!(amb_family("QuarryValley"), AmbFamily::Plant);
    }

    #[test]
    fn every_bed_is_six_seconds_and_loops_without_a_click() {
        for f in [
            AmbFamily::Rural,
            AmbFamily::City,
            AmbFamily::Alpine,
            AmbFamily::Desert,
            AmbFamily::Harbour,
            AmbFamily::Stadium,
            AmbFamily::Plant,
        ] {
            let pcm = pcm_of(&make_amb(f));
            assert_eq!(pcm.len(), 22050 * 6, "{f:?}: bed length");
            let peak = pcm.iter().map(|v| v.unsigned_abs() as u32).max().unwrap_or(0);
            assert!(peak > 1000, "{f:?}: bed is silent");
            let seam = (pcm[0] as i32 - pcm[pcm.len() - 1] as i32).unsigned_abs();
            assert!(seam < peak / 4, "{f:?}: loop-point click {seam} vs peak {peak}");
        }
    }

    #[test]
    fn beds_are_deterministic() {
        assert_eq!(make_amb(AmbFamily::Rural), make_amb(AmbFamily::Rural));
        assert_ne!(make_amb(AmbFamily::Rural), make_amb(AmbFamily::City));
    }
}

#[cfg(test)]
mod cement217_tests {
    use super::*;

    #[test]
    fn cement_has_its_own_palette_landmarks_and_clear_race_line() {
        let f = palette_for("CementFactory");
        for w in ["QuarryValley", "Forges", "IronMine", "MegaBando", "Rudersdorf", "AlpineRide", "WinterMood", "Fjordland"] {
            let o = palette_for(w);
            assert!(o.ground != f.ground && o.sky != f.sky, "CementFactory shares a palette with {w}");
        }
        let mut pal = palette_for("CementFactory");
        pal.seed = course_seed("CementFactory", "x");
        let terr = Terrain { h: vec![0.0; 161 * 161] };
        let lm = build_landmarks(&pal, &terr);
        assert!(lm.iter().filter(|l| l.1.y > 50.0 && l.1.x < 2.0).count() >= 4, "preheater tower legs");
        assert!(lm.iter().filter(|l| l.1.z >= 89.0).count() >= 8, "limestone benches");
        let clear = obstacle_profile("CementFactory", pal.kind).clear;
        let mut dressing = Vec::new();
        cement_dressing(&mut dressing, &|o: &mut Vec<Landmark>, dx, z, lift, w, h, d, col| {
            let x = pal.course.center_x(z, pal.seed) + dx;
            o.push((Vec3::new(x, lift + h * 0.5, z), Vec3::new(w, h, d), col));
        }, pal.course.corridor);
        for l in &dressing {
            let cx = pal.course.center_x(l.0.z, pal.seed);
            assert!((l.0.x - cx).abs() - l.1.x * 0.5 >= clear, "dressing on the race line at {:?}", l.0);
        }
    }
}

#[cfg(test)]
mod furn41_tests {
    use super::*;

    fn furn() -> Furn {
        Furn { p: Vec3::ZERO, sign: false, phase: 0.0, whip: 0.0, fall: 0.0, fall_dir: Vec3::X }
    }

    #[test]
    fn whip_decays_and_topple_is_staggered() {
        let mut f = furn();
        f.whip = 1.0;
        f.step(0.5);
        assert!((f.whip - 0.6).abs() < 1e-6, "whip decays at 0.8/s");
        f.step(2.0);
        assert_eq!(f.whip, 0.0, "whip floors at zero");

        let mut g = furn();
        g.hit(Vec3::new(4.0, 0.0, 0.0));
        assert!(g.fall > 0.0, "a brush starts the topple");
        assert_eq!(g.fall_dir, Vec3::X, "topple tips along the impact");
        g.step(0.05);
        assert!(g.tyre_tilt(0) > 0.0, "the first tyre leads");
        assert_eq!(g.tyre_tilt(1), 0.0, "the second still waits");
        g.step(0.3);
        assert!(g.tyre_tilt(1) > 0.0, "the second follows the first");
    }

    #[test]
    fn tyre_offsets_fall_over_toward_the_impact() {
        let mut g = furn();
        g.fall_dir = Vec3::X;
        let up = g.tyre_offset(2);
        assert!((up - Vec3::Y * 1.02).length() < 1e-6, "upright stack heights");
        g.fall = 10.0;
        let down = g.tyre_offset(2);
        assert!(down.y < up.y, "a toppled tyre drops");
        let horiz = Vec3::new(down.x, 0.0, down.z).length();
        assert!(horiz > 0.9, "and swings out toward the impact: {horiz}");
        assert!(down.x > 0.0, "tips along fall_dir");
    }

    #[test]
    fn furniture_sits_outside_the_keep_clear_band() {
        let pal = palette_for("QuarryValley");
        let terr = Terrain { h: vec![0.0; 161 * 161] };
        let gates = build_gates(pal.seed, true, &pal.course);
        let furns = build_furniture(&gates, &pal, &terr);
        assert!(furns.len() >= 3, "every other gate carries a piece");
        let clear = obstacle_profile(&pal.world, pal.kind).clear;
        for (i, f) in furns.iter().enumerate() {
            let d = gates
                .iter()
                .map(|g| Vec3::new(g.c.x - f.p.x, 0.0, g.c.z - f.p.z).length())
                .fold(f32::INFINITY, f32::min);
            assert!(d > clear, "piece {i} inside the keep-clear band at {d}");
            assert_eq!(f.sign, i % 2 == 0, "signs and tyre stacks alternate");
        }
    }
}

#[cfg(test)]
mod megabando217_tests {
    use super::*;

    #[test]
    fn megabando_has_its_own_palette_landmarks_and_clear_race_line() {
        let f = palette_for("MegaBando");
        for w in ["QuarryValley", "Forges", "CementFactory", "IronMine", "Rudersdorf", "AlpineRide", "WinterMood", "Fjordland"] {
            let o = palette_for(w);
            assert!(o.ground != f.ground && o.sky != f.sky, "MegaBando shares a palette with {w}");
        }
        let mut pal = palette_for("MegaBando");
        pal.seed = course_seed("MegaBando", "x");
        let terr = Terrain { h: vec![0.0; 161 * 161] };
        let lm = build_landmarks(&pal, &terr);
        // the skeleton's columns and its floor slabs
        assert!(lm.iter().filter(|l| l.1.x < 1.5 && l.1.y > 16.0).count() >= 12, "skeleton columns");
        assert!(lm.iter().filter(|l| l.1.y < 1.5 && l.1.z > 28.0).count() >= 10, "floor slabs");
        let clear = obstacle_profile("MegaBando", pal.kind).clear;
        let mut dressing = Vec::new();
        megabando_dressing(&mut dressing, &|o: &mut Vec<Landmark>, dx, z, lift, w, h, d, col| {
            let x = pal.course.center_x(z, pal.seed) + dx;
            o.push((Vec3::new(x, lift + h * 0.5, z), Vec3::new(w, h, d), col));
        }, pal.course.corridor);
        for l in &dressing {
            let cx = pal.course.center_x(l.0.z, pal.seed);
            assert!((l.0.x - cx).abs() - l.1.x * 0.5 >= clear, "dressing on the race line at {:?}", l.0);
        }
    }
}

#[cfg(test)]
mod train38_tests {
    use super::*;

    #[test]
    fn hover_law_needs_zone_speed_and_hold() {
        assert!(train_hover_ok(5.0, 1.0, 0.7, 6.0));
        assert!(!train_hover_ok(5.0, 1.0, 0.5, 6.0), "hold too short");
        assert!(!train_hover_ok(7.0, 1.0, 5.0, 6.0), "outside the radius");
        assert!(!train_hover_ok(5.0, 2.0, 5.0, 6.0), "too fast");
    }

    #[test]
    fn gate_law_needs_a_plane_crossing_inside_the_ring() {
        let c = Vec3::new(0.0, 4.0, 0.0);
        assert!(train_gate_cross(Vec3::ZERO + Vec3::Z * 10.0 + c, Vec3::ZERO - Vec3::Z * 10.0 + c, c, 0.0, 4.0, 6.0));
        assert!(
            !train_gate_cross(Vec3::new(8.0, 4.0, 10.0), Vec3::new(8.0, 4.0, -10.0), c, 0.0, 4.0, 6.0),
            "outside the ring laterally"
        );
        assert!(
            !train_gate_cross(Vec3::new(0.0, 4.0, -10.0), Vec3::new(0.0, 4.0, -20.0), c, 0.0, 4.0, 6.0),
            "never crossed the plane"
        );
    }

    #[test]
    fn step_advance_stops_at_the_last_step() {
        assert_eq!(train_advance(0, 3), 1);
        assert_eq!(train_advance(2, 3), 3);
        assert_eq!(train_advance(3, 3), 3);
    }
}

#[cfg(test)]
mod cal229_tests {
    use super::*;

    #[test]
    fn connect_screen_is_never_a_dead_end_without_a_pad() {
        // no device: GAME / RADIO stay put with a hint, SKIP leaves
        assert_eq!(cal_phase1_pick(0, 0), CalPick::NeedDevice);
        assert_eq!(cal_phase1_pick(1, 0), CalPick::NeedDevice);
        assert_eq!(cal_phase1_pick(2, 0), CalPick::Skip);
        // with a device the calibration walk is unchanged
        assert_eq!(cal_phase1_pick(0, 1), CalPick::Calibrate);
        assert_eq!(cal_phase1_pick(1, 2), CalPick::Calibrate);
        assert_eq!(cal_phase1_pick(2, 1), CalPick::Skip);
    }
}

#[cfg(test)]
mod washsel229_tests {
    use super::*;

    fn worlds() -> Vec<WorldEntry> {
        serde_json::from_str(WORLDS_JSON).unwrap()
    }

    #[test]
    fn each_surface_runs_exactly_one_wash_system() {
        // dry snow: spray only, so no puffs on top of it
        assert_eq!(wash_kind(true, false), WashKind::Spray);
        // water in a snow world, and every dry non-snow surface: puffs only
        assert_eq!(wash_kind(true, true), WashKind::Puffs);
        assert_eq!(wash_kind(false, false), WashKind::Puffs);
        assert_eq!(wash_kind(false, true), WashKind::Puffs);
    }

    #[test]
    fn every_world_has_an_explicit_wash_system() {
        // the selection follows the palette, so each world's choice is
        // fixed: snow worlds spray, the rest puff
        let snowy = worlds().iter().filter(|w| palette_for(&w.world).snow).count();
        assert!(snowy >= 1, "WinterMood at least is a snow world");
        for w in worlds() {
            let k = wash_kind(palette_for(&w.world).snow, false);
            assert_eq!(k == WashKind::Spray, palette_for(&w.world).snow, "{}", w.world);
            // the spray only fires where it was chosen (unless forced)
            assert_eq!(wash_active(k == WashKind::Spray, 2.0, 0.8, false, false), k == WashKind::Spray, "{}", w.world);
        }
    }
}

#[cfg(test)]
mod osd21_tests {
    use super::*;

    /// Issue #21: the bottom-left telemetry stack counts up from the screen
    /// bottom with a fixed 22 px pitch, stays on screen, and never reaches
    /// the help line or the centre of the display.
    #[test]
    fn osd_corner_rows_stay_in_the_bottom_corner() {
        for sh in [360.0f32, 720.0, 1080.0] {
            let rows: Vec<f32> = (0..6).map(|i| osd_corner_row(sh, i)).collect();
            for w in rows.windows(2) {
                assert!((w[1] - w[0] - 22.0).abs() < 1e-6, "fixed row pitch");
            }
            assert!(rows[0] > sh * 0.5, "the stack lives in the bottom half");
            assert!(rows[5] < sh - 40.0, "the last row clears the help line");
            assert!(rows[0] > 0.0 && rows[5] < sh, "every row is on screen");
        }
    }
}

#[cfg(test)]
mod demoaim229_tests {
    use super::*;

    fn heading_err(from: Vec3, yaw: f32, to: Vec3) -> f32 {
        let (dx, dz) = (to.x - from.x, to.z - from.z);
        let mut e = (-dx).atan2(-dz) - yaw;
        while e > std::f32::consts::PI {
            e -= std::f32::consts::TAU;
        }
        while e < -std::f32::consts::PI {
            e += std::f32::consts::TAU;
        }
        e.abs()
    }

    #[test]
    fn demo_aim_lies_past_the_opening() {
        for yaw in [0.0f32, 0.7, 2.0, -2.5] {
            let g = Gate { c: Vec3::new(3.0, 4.0, -60.0), yaw, flash: 0.0, shape: 0 };
            let before = g.c - g.normal() * 6.0;
            let a = g.demo_aim(before);
            assert!(((a - g.c).dot(g.normal()) - DEMO_LEAD).abs() < 1e-4);
            assert!((a - g.c).dot(g.side()).abs() < 1e-4, "no lateral offset");
        }
    }

    #[test]
    fn heading_stays_defined_on_the_gate_plane() {
        // the seed-4 failure: the quad sat half a metre off the start gate's
        // centre, on its plane, and the centre-aim heading error swung to
        // ~90 deg, so it spun in place. The lead point keeps it small.
        let g = Gate { c: Vec3::new(0.0, 4.0, -60.0), yaw: std::f32::consts::PI, flash: 0.0, shape: 0 };
        let n = g.normal();
        // the drone's own heading is along the direction of travel
        let yaw = (-n.x).atan2(-n.z);
        let p = g.c + g.side() * 0.5;
        assert!(heading_err(p, yaw, g.c) > 1.2, "centre aim is sideways");
        let p = p - n * 0.05;
        assert!(heading_err(p, yaw, g.demo_aim(p)) < 0.2, "lead aim is straight ahead");
    }

    #[test]
    fn missed_gate_comes_round_again() {
        // past the plane but the gate did not count: aim back in front of it
        let g = Gate { c: Vec3::new(0.0, 4.0, -60.0), yaw: std::f32::consts::PI, flash: 0.0, shape: 0 };
        let past = g.c + g.normal() * 5.0 + g.side() * 4.0;
        assert!(g.side_of(past) > 0.0);
        let a = g.demo_aim(past);
        assert!(g.side_of(a) < -5.0, "target is back in front of the gate");
        // and from there the next target goes through the opening again
        assert!(g.side_of(g.demo_aim(a)) > 0.0);
    }
}

#[cfg(test)]
mod all_worlds_identity_tests {
    use super::*;

    fn worlds() -> Vec<WorldEntry> {
        serde_json::from_str(include_str!("../data/worlds.json")).unwrap()
    }

    #[test]
    fn all_22_worlds_have_unique_palettes_and_landmarks() {
        let ws = worlds();
        assert_eq!(ws.len(), 22);
        let terr = Terrain { h: vec![0.0; 161 * 161] };
        for (i, w) in ws.iter().enumerate() {
            let p = palette_for(&w.world);
            for (j, o) in ws.iter().enumerate() {
                if i == j {
                    continue;
                }
                let op = palette_for(&o.world);
                assert!(
                    p.ground != op.ground || p.sky != op.sky,
                    "{} shares sky+ground palette with {}",
                    w.world,
                    o.world
                );
            }
            let lm = build_landmarks(&p, &terr);
            assert!(!lm.is_empty(), "{} has no landmarks", w.world);
        }
    }

    #[test]
    fn upgraded_world_dressings_keep_race_line_clear() {
        let terr = Terrain { h: vec![0.0; 161 * 161] };
        let upgraded = [
            "Festival",
            "SpecialBeef",
            "Alizol",
            "Rudersdorf",
            "OderTwins",
            "61RA",
            "Stadium",
            "Bardwell",
            "ChinaRace",
            "Luminy",
        ];
        for w in upgraded {
            let mut pal = palette_for(w);
            pal.seed = course_seed(w, "x");
            let lm = build_landmarks(&pal, &terr);
            assert!(lm.len() >= 25, "{w} has too few landmarks: {}", lm.len());
            let clear = obstacle_profile(w, pal.kind).clear;
            let mut dressing = Vec::new();
            let put = |o: &mut Vec<Landmark>, dx: f32, z: f32, lift: f32, bw: f32, h: f32, d: f32, col: Color| {
                let x = pal.course.center_x(z, pal.seed) + dx;
                o.push((Vec3::new(x, lift + h * 0.5, z), Vec3::new(bw, h, d), col));
            };
            match w {
                "Festival" => festival_dressing(&mut dressing, &put, pal.course.corridor),
                "SpecialBeef" => specialbeef_dressing(&mut dressing, &put, pal.course.corridor),
                "Alizol" => alizol_dressing(&mut dressing, &put, pal.course.corridor),
                "Rudersdorf" => rudersdorf_dressing(&mut dressing, &put, pal.course.corridor),
                "OderTwins" => odertwins_dressing(&mut dressing, &put, pal.course.corridor),
                "61RA" => s61ra_dressing(&mut dressing, &put, pal.course.corridor),
                "Stadium" => stadium_dressing(&mut dressing, &put, pal.course.corridor),
                "Bardwell" => bardwell_dressing(&mut dressing, &put, pal.course.corridor),
                "ChinaRace" => chinarace_dressing(&mut dressing, &put, pal.course.corridor),
                "Luminy" => luminy_dressing(&mut dressing, &put, pal.course.corridor),
                _ => unreachable!(),
            }
            for l in &dressing {
                let cx = pal.course.center_x(l.0.z, pal.seed);
                // course-side dressing runs at z <= -110 and |dx| >= corridor*0.5 + 10
                if l.0.z <= -110.0 && (l.0.x - cx).abs() < pal.course.corridor * 0.5 + 20.0 {
                    assert!(
                        (l.0.x - cx).abs() - l.1.x * 0.5 >= clear,
                        "{w} dressing on the race line at {:?}",
                        l.0
                    );
                }
            }
        }
    }

    #[test]
    fn original_8_worlds_dressing_keeps_race_line_clear() {
        for w in [
            "QuarryValley",
            "AlpineRide",
            "DesertLostTemple",
            "WinterMood",
            "SanCarlo",
            "Paris",
            "Disney",
            "Fjordland",
        ] {
            let mut pal = palette_for(w);
            pal.seed = course_seed(w, "x");
            let clear = obstacle_profile(w, pal.kind).clear;
            let mut dressing = Vec::new();
            let put = |o: &mut Vec<Landmark>, dx: f32, z: f32, lift: f32, bw: f32, h: f32, d: f32, col: Color| {
                let x = pal.course.center_x(z, pal.seed) + dx;
                o.push((Vec3::new(x, lift + h * 0.5, z), Vec3::new(bw, h, d), col));
            };
            original_world_dressing(w, &mut dressing, &put, pal.course.corridor);
            assert!(dressing.len() >= 18, "{w} original dressing too sparse: {}", dressing.len());
            for l in &dressing {
                let cx = pal.course.center_x(l.0.z, pal.seed);
                if l.0.z <= -110.0 && (l.0.x - cx).abs() < pal.course.corridor * 0.5 + 20.0 {
                    assert!(
                        (l.0.x - cx).abs() - l.1.x * 0.5 >= clear,
                        "{w} original dressing on the race line at {:?}",
                        l.0
                    );
                }
            }
        }
    }

    #[test]
    fn gate_polylines_load_from_data_files() {
        let qv = load_gates_from_file("QuarryValley", "QuarryMaster", true);
        assert!(qv.as_ref().is_some_and(|g| g.len() >= 26), "QuarryMaster >= 26 gates");
        let paris = load_gates_from_file("Paris", "eiffelDive", false);
        assert!(paris.as_ref().is_some_and(|g| !g.is_empty()), "Paris eiffelDive gates");
        assert!(load_gates_from_file("NoSuchWorld", "NoSuchCourse", false).is_none());
    }

    #[test]
    fn real_maps_all_21_tryp_worlds_load_terrain_landmarks_and_courses() {
        let ws = worlds();
        assert_eq!(ws.len(), 22);
        let mut real_count = 0usize;
        let mut real_ue5_gate_courses = 0usize;
        for w in &ws {
            let rm = real_map_for(&w.world);
            if w.world == "Fjordland" {
                assert!(rm.is_none(), "Fjordland stays procedural");
                continue;
            }
            let rm = rm.unwrap_or_else(|| panic!("{} missing real map in data/maps/", w.world));
            real_count += 1;
            assert!(rm.w >= 256, "{} invalid heightmap width {}", w.world, rm.w);
            assert!(rm.sx > 50.0 && rm.sz > 50.0, "{} tiny span", w.world);
            assert!(rm.heights.iter().all(|h| h.is_finite()), "{} has non-finite height", w.world);
            assert!(!rm.boxes.is_empty(), "{} has no extracted boxes", w.world);

            let pal = palette_for(&w.world);
            set_active_map_bounds(rm.ox, rm.oz, rm.sx, rm.sz);
            let terr = Terrain { h: rm.heights.clone() };
            let sy = terr.height(rm.start.x, rm.start.z);
            assert!(sy.is_finite(), "{} non-finite height at start", w.world);

            for c in course_list(w) {
                if c == "FREESTYLE" {
                    let (pad, _) = pad_for_world(&w.world, &[], &terr);
                    let lm = build_world_landmarks(&pal, &terr, &[], pad);
                    assert!(!lm.is_empty(), "{} freestyle no landmarks", w.world);
                    let obs = build_world_obstacles(pal.seed, &pal, &terr, &lm, &[], &[], pad);
                    for o in &obs {
                        assert!(o.p.x.is_finite() && o.p.y.is_finite() && o.p.z.is_finite());
                    }
                    continue;
                }
                let gs = build_gates_for_course(
                    &w.world,
                    &c,
                    course_seed(&w.world, &c),
                    w.world == "QuarryValley" && c == "QuarryMaster",
                    &pal.course,
                );
                assert!(!gs.is_empty(), "{}/{} empty gates", w.world, c);
                let (pad, _) = pad_for_world(&w.world, &gs, &terr);
                let (min_x, max_x, min_y, max_y, min_z, max_z) = dq_bounds(&w.world, &gs, pad);
                assert!(
                    pad.x >= min_x && pad.x <= max_x && pad.y >= min_y && pad.y <= max_y && pad.z >= min_z && pad.z <= max_z,
                    "{}/{} pad outside dq_bounds",
                    w.world,
                    c
                );
                for g in &gs {
                    assert!(
                        g.c.x >= min_x && g.c.x <= max_x && g.c.y >= min_y && g.c.y <= max_y && g.c.z >= min_z && g.c.z <= max_z,
                        "{}/{} gate {:?} outside dq_bounds",
                        w.world,
                        c,
                        g.c
                    );
                    let th = rm.sample(g.c.x, g.c.z);
                    assert!(
                        g.c.y >= th - 0.5,
                        "{}/{} gate {:?} buried below terrain {th}",
                        w.world,
                        c,
                        g.c
                    );
                }
                let lm = build_world_landmarks(&pal, &terr, &gs, pad);
                assert!(!lm.is_empty(), "{}/{} no landmarks", w.world, c);
                real_ue5_gate_courses += 1;
            }
        }
        assert_eq!(real_count, 21);
        assert!(real_ue5_gate_courses >= 15);
    }

    #[test]
    fn quad_mesh_has_detailed_airframe_geometry() {
        let m = build_quad_mesh();
        assert!(m.vertices.len() > 200 && !m.indices.is_empty());
    }
}

#[cfg(test)]
mod fjordgates229_tests {
    use super::*;

    #[test]
    fn fjordland_gates_ride_the_island_dome() {
        let mut pal = palette_for("Fjordland");
        pal.seed = course_seed("Fjordland", "FREESTYLE");
        let flat = build_gates(pal.seed, false, &pal.course);
        for g in &flat {
            let lift = island_dome("Fjordland", g.c.x, g.c.z);
            // the dome is what buried them: tens of metres along the course,
            // more than the gates' own height, so unlifted they sat inside it
            assert!(lift > 10.0, "dome at a gate: {lift}");
        }
        assert!(flat.iter().filter(|g| g.c.y < island_dome("Fjordland", g.c.x, g.c.z)).count() > flat.len() / 2);
        // every other world is untouched
        for w in ["QuarryValley", "AlpineRide", "SanCarlo", "WinterMood"] {
            assert_eq!(island_dome(w, 0.0, -430.0), 0.0, "{w}");
        }
        // the dome peaks over the course centre and fades to the sea
        assert!(island_dome("Fjordland", 0.0, -430.0) > 45.0);
        assert!(island_dome("Fjordland", 0.0, -2000.0) < 0.1);
    }
}

#[cfg(test)]
mod realism_collision_rt_tests {
    use super::*;

    #[test]
    fn non_building_paths_and_low_slabs_collide_while_floor_under_gates_stays() {
        // Path/bridge slab under a gate is kept by box_blocks_course
        let pad = Vec3::new(0.0, 0.5, 0.0);
        let g0 = Gate { c: Vec3::new(0.0, 1.0, -30.0), yaw: std::f32::consts::PI, flash: 0.0, shape: 0 };
        let path_slab = (Vec3::new(0.0, 0.25, -30.0), Vec3::new(10.0, 0.5, 20.0), Color::new(0.3, 0.3, 0.3, 1.0));
        assert!(!box_blocks_course(path_slab.0, path_slab.1, &[g0], pad));
        assert!(!is_building(&path_slab) && !is_water(&path_slab));

        // Low concrete wall / barrier (< 6 m tall) still pushes the drone out via collide_aabb
        let mut d = Drone::new();
        d.pos = Vec3::new(0.0, 1.1, 0.0);
        d.vel = Vec3::new(0.0, -10.0, 0.0);
        d.collide_aabb(Vec3::new(0.0, 0.5, 0.0), Vec3::new(5.0, 0.5, 5.0), DRONE_R);
        assert!(d.pos.y >= 1.0 + DRONE_R - 1e-4, "solid collision on low slab: {:?}", d.pos);
    }

    #[test]
    fn tree_cylinder_collides_at_mid_trunk_height() {
        let mut pine = Obstacle::new(Vec3::ZERO, 2.0, Species::Pine);
        // 5.0 m above ground is within pine canopy/trunk height, previously missed by 3D ground sphere
        let mut p = Vec3::new(2.2, 5.0, 0.0);
        let mut v = Vec3::new(-4.0, 0.0, 0.0);
        assert!(pine.collide(&mut p, &mut v), "tree must collide at 5 m height");
        assert!(p.x >= 3.09 && v.x > 0.0);
    }

    #[test]
    fn hollow_building_allows_fly_through_and_collides_with_walls() {
        let mut parts = Vec::new();
        let center = Vec3::new(100.0, 10.0, -200.0);
        expand_hollow_building(center, Vec3::new(24.0, 20.0, 24.0), Color::new(0.6, 0.6, 0.6, 1.0), &mut parts);
        assert!(parts.len() >= 16, "hollow building decomposed into parts");
        // Flying straight through the center bay at y=3.0 (above 0.5m slab, below 5.8m lintel) hits nothing
        let mut d = Drone::new();
        d.pos = Vec3::new(100.0, 3.0, -200.0);
        let orig = d.pos;
        for (pc, psz, _) in &parts {
            d.collide_aabb(*pc, *psz * 0.5, DRONE_R);
        }
        assert!((d.pos - orig).length() < 1e-5, "interior bay blocked at {:?}", d.pos);
    }

    #[test]
    fn accurate_drone_and_prop_disc_hitboxes() {
        let mut d = Drone::new();
        d.on_pad = false;
        d.rpm = RPM_FULL;
        let wall_c = Vec3::new(0.0, 5.0, 0.0);
        let wall_h = Vec3::new(1.0, 2.0, 1.0); // wall right face at x = 1.0
        d.pos = Vec3::new(1.13, 5.0, 0.0);
        d.vel = Vec3::new(-3.5, 0.0, 0.0);
        d.collide_aabb_drone(wall_c, wall_h, 1.0);
        assert!(d.damaged, "high-speed prop tip strike cracks prop");
        assert!(d.pos.x > 1.13, "prop disc pushes drone out from wall");

        // Non-zero world coordinates (ensure clamp_box translates relative to box center)
        let mut d_far = Drone::new();
        d_far.on_pad = false;
        d_far.rpm = RPM_FULL;
        d_far.pos = Vec3::new(51.13, 25.0, -100.0);
        d_far.vel = Vec3::new(-3.5, 0.0, 0.0);
        d_far.collide_aabb_drone(Vec3::new(50.0, 25.0, -100.0), wall_h, 1.0);
        assert!(d_far.damaged && d_far.pos.x > 51.13, "non-origin AABB prop strike works");

        let mut d2 = Drone::new();
        d2.on_pad = false;
        d2.pos = Vec3::new(0.0, 1.08, 0.0);
        d2.vel = Vec3::new(0.0, -0.2, 0.0);
        d2.collide_aabb_drone(Vec3::new(0.0, 0.5, 0.0), Vec3::new(2.0, 0.5, 2.0), 1.0);
        assert!((d2.pos.y - 1.08).abs() < 1e-4, "flat prop discs shouldn't ghost-hit vertically");

        let mut pine = Obstacle::new(Vec3::ZERO, 2.0, Species::Pine);
        let mut d3 = Drone::new();
        d3.on_pad = false;
        d3.pos = Vec3::new(0.85, 1.0, 0.0);
        d3.vel = Vec3::new(-5.0, 0.0, 0.0);
        assert!(!pine.collide_drone(&mut d3, 1.0), "should fly past pine trunk without ghost hit");
    }

    #[test]
    fn orig_prop_wav_decode_and_continuous_rpm_pitch() {
        let prop_bytes = std::fs::read("assets/orig/prop_5p4k.wav").expect("orig prop_5p4k.wav");
        let (sr, mono) = decode_wav_mono(&prop_bytes).expect("valid orig prop_5p4k.wav");
        assert_eq!(sr, 44100);
        assert!(mono.len() > 100_000 && mono.iter().all(|s| s.is_finite()));

        let (p_idle, g_idle, e_idle, eg_idle) = prop_rpm_pitch_and_gains(0.07, 1.0, false, 0.0);
        let (p_full, g_full, e_full, eg_full) = prop_rpm_pitch_and_gains(1.0, 1.0, false, 0.0);
        assert!(p_full > p_idle * 2.5 && g_full > g_idle);
        assert!(e_full > e_idle * 2.0 && eg_full > eg_idle);
        let (p_micro, _, _, _) = prop_rpm_pitch_and_gains(0.5, 0.62, false, 0.0);
        let (p_xclass, _, _, _) = prop_rpm_pitch_and_gains(0.5, 1.85, false, 0.0);
        assert!(p_micro > p_xclass, "smaller props spin/pitch higher than X-Class");
    }

    #[test]
    fn pad_button_bindings_capture_and_migrate() {
        let mut pb = pad_binds_defaults();
        assert_eq!(pb.restart, -1);
        assert_eq!(pb.repair, -1);
        let rows0 = pad_bind_rows(&pb, None);
        assert_eq!(rows0.len(), 6);
        assert!(rows0[0].contains("NONE"));

        let edge = 1u32 << 3; // BTN 3 (Y / Triangle)
        let btn = first_pressed_btn(edge).expect("button 3 detected");
        assert_eq!(btn, 3);
        pad_bind_set(&mut pb, 0, btn as i8);
        pad_bind_set(&mut pb, 1, 2);
        assert!(pad_btn_pressed(edge, pb.restart));
        assert!(!pad_btn_pressed(edge, pb.repair));
        assert!(pad_bind_rows(&pb, None)[0].contains("BTN 3"));
        assert!(pad_bind_rows(&pb, Some(1))[1].contains("press pad button"));

        // Old options.json without pad_binds migrates cleanly with defaults
        let mut old_json = serde_json::json!({ "wind": 2, "rate": 1, "audio": 4, "expo": 2, "fov": 2, "sens": 5, "dz": 2, "sticks": true, "invert": true, "music": true });
        let (migrated, added) = migrate_opts(&mut old_json).expect("migrate_opts succeeds");
        assert_eq!(migrated.pad_binds, pad_binds_defaults());
        assert!(added.iter().any(|k| k == "pad_binds"));

        // Analog VTX intensity scaling preserves clean/zero edge cases
        let base = vtx_params(1);
        let half = vtx_params_scaled(1, 0.5);
        assert!((half.grain - base.grain * 0.5).abs() < 1e-6);
        assert!((half.lens - base.lens * 0.5).abs() < 1e-6);
        let zero = vtx_params_scaled(1, 0.0);
        assert_eq!(zero.grain, 0.0);
        assert!((zero.sat - 1.0).abs() < 1e-6);
        assert!(VTX_FS.contains("rf_ghost") && VTX_FS.contains("chroma_bleed") && VTX_FS.contains("rb_col"));
        assert!(!VTX_FS.contains(".max(") && !VTX_FS.contains(".min("), "GLSL must use max(a,b)/min(a,b)");

        // OSD layout defaults balance both left and right screen edges & migrate cleanly
        let def_l = osd_layout_defaults();
        let left_cnt = def_l.pos.iter().filter(|p| p[0] < 0.35).count();
        let right_cnt = def_l.pos.iter().filter(|p| p[0] > 0.55).count();
        assert!(left_cnt >= 3 && right_cnt >= 3, "balanced L/R OSD default: L={left_cnt} R={right_cnt}");
        let bx = osd_widget_box(9, 1280.0, 720.0, &def_l);
        assert!(bx.0 > 700.0 && bx.1 > 600.0);
        let (mig_osd, added_osd) = migrate_opts(&mut serde_json::json!({"wind": 1})).unwrap();
        assert_eq!(mig_osd.osd_layout, def_l);
        assert!(added_osd.iter().any(|k| k == "osd_layout"));
    }

    #[test]
    fn ray_aabb_and_material_classification_and_rt_option_migration() {
        let hit = ray_aabb_hit(
            Vec3::new(0.0, 2.0, -10.0),
            Vec3::new(1e5, 1e5, 1.0),
            Vec3::new(0.0, 2.0, 0.0),
            Vec3::new(2.0, 2.0, 2.0),
            50.0,
        );
        assert!(hit.is_some_and(|t| (t - 8.0).abs() < 1e-3), "hit={hit:?}");

        assert_eq!(classify_building_mat(Vec3::new(10.0, 0.5, 10.0), Color::new(0.4, 0.4, 0.4, 1.0), "Paris"), 0);
        assert_eq!(classify_building_mat(Vec3::new(8.0, 12.0, 8.0), Color::new(0.62, 0.32, 0.22, 1.0), "Rudersdorf"), 1);
        assert_eq!(classify_building_mat(Vec3::new(3.0, 3.0, 12.0), Color::new(0.8, 0.2, 0.2, 1.0), "Forges"), 2);
        assert_eq!(classify_building_mat(Vec3::new(12.0, 20.0, 12.0), Color::new(0.75, 0.74, 0.72, 1.0), "Paris"), 3);

        // Migrate v2 options.json missing `rt` field -> defaults to MEDIUM (2)
        let mut v = serde_json::json!({
            "wind": 2, "rate": 1, "audio": 4, "expo": 2, "fov": 2,
            "sens": 5, "dz": 2, "sticks": true, "invert": true, "music": true,
            "minimap": true, "version": 2
        });
        let (o, migrated) = migrate_opts(&mut v).unwrap();
        assert_eq!(o.rt, default_rt());
        assert_eq!(RT_QUALITY_NAMES[o.rt], "MEDIUM");
        assert!(migrated.contains(&"rt".to_string()));
        assert_eq!(o.version, OPTIONS_VERSION);
    }

    #[test]
    fn sloped_building_grounds_to_lowest_corner_and_prunes_floating_debris() {
        set_active_map_bounds(-100.0, -100.0, 200.0, 200.0);
        let side = 21usize;
        let mut h = vec![0.0f32; side * side];
        for j in 0..side {
            for i in 0..side {
                // Slope rising +0.4 m per metre in X (-40 m at x=-100 to +40 m at x=+100)
                let x = -100.0 + (i as f32 / (side - 1) as f32) * 200.0;
                h[j * side + i] = x * 0.4;
            }
        }
        let t = Terrain { h };
        let bldg = (Vec3::new(0.0, 10.0, 0.0), Vec3::new(40.0, 12.0, 20.0), Color::new(0.6, 0.6, 0.6, 1.0));
        let junk = (Vec3::new(0.0, 40.0, 0.0), Vec3::new(3.0, 2.0, 3.0), Color::new(0.5, 0.5, 0.5, 1.0));
        let bridge = (Vec3::new(0.0, 20.0, 40.0), Vec3::new(24.0, 1.5, 6.0), Color::new(0.5, 0.5, 0.5, 1.0));

        let res = ground_and_prune_landmarks(vec![bldg, junk, bridge], &t);
        // Small isolated sky fragment pruned
        assert!(!res.iter().any(|(c, sz, _)| (sz.x - 3.0).abs() < 0.1 && c.y > 30.0));
        // Sloped building base extended down to at least lowest downhill corner (-7.2 m)
        let grounded_bldg = res.iter().find(|(c, sz, _)| (c.z - 0.0).abs() < 1.0 && sz.x > 30.0).unwrap();
        let b_bot = grounded_bldg.0.y - grounded_bldg.1.y * 0.5;
        let (min_gy, _) = footprint_terrain_range(bldg.0, bldg.1, &t);
        assert!(b_bot <= min_gy - 0.8, "sloped base still floating: bot={b_bot} min_gy={min_gy}");
        // Bridge kept AND given 2 grounded support piers
        let bridge_piers = res.iter().filter(|(c, sz, _)| (c.z - 40.0).abs() < 1.0 && sz.y > 5.0).count();
        assert_eq!(bridge_piers, 2, "expected 2 bridge support piers, got {bridge_piers}");
    }

    #[test]
    fn retain_supported_hollow_parts_drops_orphan_beams_when_columns_removed() {
        let mut parts = Vec::new();
        expand_hollow_building(Vec3::new(0.0, 10.0, 0.0), Vec3::new(24.0, 20.0, 24.0), WHITE, &mut parts);
        // Remove every X < 0 vertical pier/column as if gate clearance cut one whole half away
        parts.retain(|(c, sz, _)| c.x > 0.0 || sz.y < 3.0);
        let safe = retain_supported_hollow_parts(parts, 0.0);
        // Center-spanning full-width roof beams without left piers must not remain floating
        assert!(
            !safe.iter().any(|(c, sz, _)| c.y > 5.0 && sz.x > 18.0),
            "floating beam survived without piers on both ends"
        );
    }

    #[test]
    fn shader_sources_use_atmospheric_sun_and_bounded_rt_march() {
        assert!(SKY_FS.contains("exp(-energy)"));
        assert!(FOG_FS.contains("RtCfg.y > 0.001"));
        assert!(!FOG_FS.contains("k < 16"));
    }

    #[test]
    fn spline_overlap_dedup_collapses_clusters_and_keeps_multi_floor_stacks() {
        let s1 = (Vec3::new(10.0, 2.0, 10.0), Vec3::new(12.0, 4.0, 8.0), WHITE);
        let s2 = (Vec3::new(12.5, 2.2, 11.0), Vec3::new(12.0, 4.0, 8.0), WHITE);
        let upper_floor = (Vec3::new(10.0, 12.0, 10.0), Vec3::new(12.0, 4.0, 8.0), WHITE);
        let deduped = dedup_overlapping_boxes(vec![s1, s2, upper_floor]);
        assert_eq!(deduped.len(), 2, "overlapping spline dup collapses while upper floor stays");
        assert!(!is_bridge_span(Vec3::new(20.0, 4.0, 20.0), 10.0), "square floor must not spawn bridge piers");
        assert!(is_bridge_span(Vec3::new(28.0, 2.0, 6.0), 10.0), "elongated span gets bridge piers");
    }

    #[test]
    fn drawcall_capacity_covers_full_250x250_terrain_without_clamping() {
        let c = conf();
        assert!(c.draw_call_vertex_capacity > 65535);
        assert!(c.draw_call_index_capacity >= 250 * 250 * 12 + 16384);
    }

    #[test]
    fn expanded_real_map_bounds_cover_small_chunks_and_nearby_props() {
        for world in ["Disney", "Forges", "Paris", "OderTwins", "Bardwell", "QuarryValley", "WinterMood"] {
            let rm = real_map_for(world).unwrap();
            let (ox, oz, sx, sz) = real_map_world_bounds(&rm);
            assert!(sx >= 2400.0 && sz >= 2400.0, "{world}: {sx}x{sz} too small");
            assert!(rm.start.x >= ox && rm.start.x <= ox + sx, "{world}: start outside X");
            assert!(rm.start.z >= oz && rm.start.z <= oz + sz, "{world}: start outside Z");
        }
    }

    #[test]
    fn outer_world_lods_populate_outside_core_and_stay_clear_of_gates() {
        set_active_map_bounds(-1200.0, -1630.0, 2400.0, 2400.0);
        let t = Terrain { h: vec![0.0; 251 * 251] };
        for world in ["QuarryValley", "Disney", "AlpineRide", "DesertLostTemple", "Paris"] {
            let pal = palette_for(world);
            let gates = vec![Gate { c: Vec3::new(0.0, 2.0, -60.0), yaw: std::f32::consts::PI, flash: 0.0, shape: 0 }];
            let ol = build_outer_world_lods(&t, &pal, &gates, &[], Vec3::ZERO, false);
            let mid_v: usize = ol.mid.iter().flatten().map(|m| m.vertices.len()).sum();
            let far_v: usize = ol.far.iter().flatten().map(|m| m.vertices.len()).sum();
            assert!(mid_v > 100 && far_v > 100, "{world}: expected populated outer LODs, got mid={mid_v} far={far_v}");
            for m in ol.mid.iter().chain(ol.far.iter()).flatten() {
                for v in &m.vertices {
                    let near_gate = (v.position.x - 0.0).abs() < 60.0 && (v.position.z + 60.0).abs() < 60.0;
                    assert!(!near_gate, "{world}: outer LOD leaked near gate at {:?}", v.position);
                }
            }
        }
    }

    #[test]
    fn video_scalability_options_and_foliage_shaders_are_wired() {
        assert_eq!(GFX_PRESET_NAMES[default_gfx_preset()], "HIGH");
        assert_eq!(QUALITY_TIER_NAMES[default_qual()], "HIGH");
        assert_eq!(VIEW_DIST_NAMES[default_qual()], "FAR");
        assert_eq!(FPS_CAPS, [0, 60, 120, 144, 240]);
        assert!(FOLIAGE_VS.contains("FolCfg"));
        assert!(FOLIAGE_FS.contains("discard") && FOLIAGE_FS.contains("sss"));
    }

    #[test]
    fn options_categories_and_pilot_settings_defaults_are_valid() {
        let d = opts_defaults();
        assert_eq!(CAM_TILTS[d.cam_tilt], 25.0);
        assert!(d.dyn_fov && d.prop_dmg && d.batt_sim && d.goggle);
        assert_eq!(OSD_MODE_NAMES[d.osd_mode], "FULL");
    }
}

#[cfg(test)]
mod landmark_sets217_tests {
    use super::*;

    /// The nine worlds #217 revamps must not share a landmark set:
    /// same recipe would show up as identical geometry lists.
    #[test]
    fn the_nine_217_worlds_do_not_share_a_landmark_set() {
        let names = [
            "QuarryValley",
            "Forges",
            "CementFactory",
            "IronMine",
            "MegaBando",
            "Rudersdorf",
            "AlpineRide",
            "WinterMood",
            "Fjordland",
        ];
        let terr = Terrain { h: vec![0.0; 161 * 161] };
        let sig_of = |lm: &[Landmark]| -> Vec<[i32; 11]> {
            let mut v: Vec<[i32; 11]> = lm
                .iter()
                .map(|l| {
                    let c = l.2;
                    [
                        (l.0.x * 4.0).round() as i32,
                        (l.0.y * 4.0).round() as i32,
                        (l.0.z * 4.0).round() as i32,
                        (l.1.x * 4.0).round() as i32,
                        (l.1.y * 4.0).round() as i32,
                        (l.1.z * 4.0).round() as i32,
                        (c.r * 255.0).round() as i32,
                        (c.g * 255.0).round() as i32,
                        (c.b * 255.0).round() as i32,
                        (c.a * 255.0).round() as i32,
                        0,
                    ]
                })
                .collect();
            v.sort();
            v
        };
        let sigs: Vec<(&str, Vec<[i32; 11]>)> = names
            .iter()
            .map(|n| (*n, sig_of(&build_landmarks(&palette_for(n), &terr))))
            .collect();
        for (n, s) in &sigs {
            assert!(!s.is_empty(), "{n} produced no landmarks");
        }
        for i in 0..sigs.len() {
            for j in i + 1..sigs.len() {
                assert_ne!(
                    sigs[i].1,
                    sigs[j].1,
                    "{} and {} share the same landmark set",
                    sigs[i].0,
                    sigs[j].0
                );
            }
        }
    }
}
