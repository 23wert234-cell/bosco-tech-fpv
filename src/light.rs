//! Light and shadow for the desktop game: one model for every surface out of
//! doors. It works in linear light with a sun, a sky and a ground that throws
//! light back, takes the sun's shadows from a cached picture of the scenery,
//! and ends in one exposure and one film curve. The website and the settings
//! OFF and LOW keep the shaders as they are written in their modules; here
//! they get new endings (`patch`). If a driver refuses one of them, the old
//! look stays.

use macroquad::prelude::*;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

/// The card has no room left for the pictures of this step.
pub static FULL: AtomicBool = AtomicBool::new(false);
use std::sync::mpsc::Receiver;
use std::sync::Arc;

use crate::Palette;
use crate::meter::{Frame, Meter};

/// The new light is for the desktop only; `None` and 0 let the rest fall away
/// on the website.
pub const ON: bool = cfg!(not(target_arch = "wasm32"));

/// Steps of the setting LIGHTING: 0 the old look, 1 to 3 the new one.
pub fn level(rt: usize) -> usize {
    if ON { rt.saturating_sub(1) } else { 0 }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Fog,
    Leaf,
    Sky,
    Water,
    Block,
    /// a real place, compiled for it alone
    Place(usize),
    Glare,
    /// what `look` draws, and its plants
    Look,
    LookLeaf,
}

#[cfg(target_arch = "wasm32")]
pub fn patch(_: Kind, vs: &str, fs: &str) -> (String, String) {
    (vs.into(), fs.into())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn patch(kind: Kind, vs: &str, fs: &str) -> (String, String) {
    // dev hook: BOSCO_GLSL=<folder> takes the endings from there, to try things
    let own = crate::hook::var("BOSCO_GLSL").ok();
    let read = |name: &str, built: &'static str| own.as_ref().and_then(|d| std::fs::read_to_string(format!("{d}/{name}.glsl")).ok()).unwrap_or_else(|| built.into());
    let chunk = read("chunk", include_str!("light/chunk.glsl")).replace("//WEAR\n", &read("wear", include_str!("light/wear.glsl")));
    let (from, tail) = match kind {
        Kind::Fog => ("    float night_k = (RtCfg.z", read("fog", include_str!("light/fog.glsl"))),
        Kind::Leaf => ("    float night_k = (RtCfg.z", read("leaf", include_str!("light/leaf.glsl"))),
        Kind::Sky => ("    vec3 rd = normalize(v_dir);", read("sky", include_str!("light/sky.glsl"))),
        Kind::Water => ("    // reflected sky:", read("water", include_str!("light/water.glsl"))),
        Kind::Block => ("    float night = (Night", read("block", include_str!("light/block.glsl"))),
        Kind::Place(_) => ("    float night = (Cfg.y", read("place", include_str!("light/place.glsl"))),
        Kind::Look => ("    float face = smoothstep(-0.02", read("look", include_str!("light/look.glsl"))),
        Kind::LookLeaf => ("    vec3 col = t.rgb", read("look_leaf", include_str!("light/look_leaf.glsl"))),
        Kind::Glare => ("void main()", read("glare", include_str!("light/glare.glsl"))),
    };
    let mut fs = fs.to_string();
    if let Kind::Place(_) = kind {
        // bricks come from a scan now, not drawn course by course
        fs = fs.replace("    float wash = 0.0;\n", "    float wash = 0.0;\n    float lt_brick = 0.0;\n");
        // no edge between grass and paving is a ruled line
        fs = fs.replace("texture2D(Map, q))", "texture2D(Map, q + (vec2(mid.y, mid.z) + vec2(fine.x, fine.z) * 0.5 - 0.75) * (Cfg.x > 4.5 ? 0.0004 : 0.0016)))");
        // what the ground of the campus is and where its field lies, for the end
        fs = fs.replace("    float lt_brick = 0.0;\n", "    float lt_brick = 0.0;\n    vec4 lt_m = vec4(-1.0);\n    float lt_round = 1e3;\n");
        for (a, b) in [("                c = mix(vec3(0.55, 0.47, 0.34)", "                lt_m = m;\n"), ("                if (round < 41.0) {", "                lt_round = round;\n")] {
            assert!(fs.contains(a), "the shader has the old ground");
            fs = fs.replace(a, &format!("{b}{a}"));
        }
        for (a, b) in BRICKS.into_iter().chain(NOISES).chain(GROUNDS) {
            assert!(fs.contains(a), "the shader has the old lines");
            fs = fs.replace(a, b);
        }
    }
    if kind == Kind::Sky {
        // the last octave of the clouds hardly shows: its mean instead
        fs = fs.replace("i < 4; i++", "i < 3; i++").replace("    return v;\n}\n\nvoid main", "    return v + 0.031;\n}\n\nvoid main");
        assert!(fs.contains("v + 0.031"), "the sky has its clouds");
    }
    if kind == Kind::Leaf {
        let old = "    vec4 tex = texture2D(Texture, uv);\n";
        assert!(fs.contains(old), "the shader has the old leaves");
        fs = fs.replace(old, "    vec4 tex = lt_leaves(Texture, uv);\n");
    }
    let at = fs.find(from).expect("the shader has the old light");
    let fs = format!("{}{tail}", &fs[..at]);
    let main = fs.rfind("void main()").unwrap();
    // words of the newer language, not macros: strict drivers refuse those
    let modern = |s: &str, io: &str| {
        s.replace("#version 100\n", "#version 140\n")
            .replace("varying lowp ", &format!("{io} highp "))
            .replace("varying ", &format!("{io} "))
            .replace("attribute ", "in ")
            .replace("texture2D(", "texture(")
            .replace("gl_FragColor", "LtOut")
    };
    let fs = format!("{}out highp vec4 LtOut;\nprecision highp float;\n{chunk}\n{}", &fs[..main], &fs[main..]);
    let (vs, mut fs) = (modern(vs, "out"), modern(&fs, "in"));
    if let Kind::Place(k) = kind {
        // the branches of the other places would only slow it down
        fs = fs.replace("Cfg.x", &format!("{k}.0"));
    }
    (vs, fs)
}

/// Lines of the place shader that draw brick, and what stands there instead.
#[cfg(not(target_arch = "wasm32"))]
const BRICKS: [(&str, &str); 4] = [
    ("mix(vec3(0.52, 0.23, 0.16), vec3(0.58, 0.53, 0.48), joint * 0.6) * (0.85 + 0.3 * fine.w), step(y, 1.0));", "vec3(0.52, 0.23, 0.16), step(y, 1.0));\n            lt_brick = step(y, 1.0);"),
    ("mix(vec3(0.50, 0.25, 0.18), vec3(0.58, 0.53, 0.48), joint * 0.6) * (0.85 + 0.3 * fine.w), base);", "vec3(0.50, 0.25, 0.18), base);\n            lt_brick = base;"),
    ("c = unpack(uv.x) * mix(1.0, 0.70 + 0.62 * tone, clamp(1.6 - d / 60.0, 0.25, 1.0)) * (0.92 + 0.14 * fine.z);", "c = unpack(uv.x) * (0.92 + 0.14 * fine.z);\n            lt_brick = 1.0;"),
    ("c = mix(c, vec3(0.60, 0.55, 0.50), joint * 0.65);", ""),
];

/// What the ending wants to know of the ruin and of Paris: where plaster has
/// come off, what lies on the ground, and slabs laid in bond.
#[cfg(not(target_arch = "wasm32"))]
const GROUNDS: [(&str, &str); 10] = [
    ("c * (Cfg.x > 4.5 ? 0.70 : 0.42), b.y)", "c * (Cfg.x > 4.5 ? 0.70 : 0.66), b.y)"),
    ("    float lt_brick = 0.0;\n", "    float lt_brick = 0.0;\n    float lt_coat = 1.0;\n    vec2 lt_slab = vec2(0.0);\n"),
    ("        vec2 b = blocks(uv, vec2(0.25, 0.083), d * 2.0);\n        vec3 brick = mix(vec3(0.40, 0.23, 0.16), vec3(0.66, 0.44, 0.31), b.x * 0.6 + fine.w * 0.4);\n        brick = mix(brick, vec3(0.55, 0.51, 0.45), b.y * 0.8);\n", "        vec3 brick = mix(vec3(0.40, 0.23, 0.16), vec3(0.62, 0.40, 0.28), fine.w);\n"),
    ("        c = mix(brick, coat, smoothstep(0.40, 0.47, nz(uv * 0.037 + 0.2).x * 0.7 + nz(uv * 0.17).y * 0.3));\n", "        lt_coat = nz(uv * 0.037 + 0.2).x * 0.7 + nz(uv * 0.17).y * 0.3 + (nz(uv * 0.61).z - 0.5) * 0.07;\n        c = mix(brick, coat, smoothstep(0.430, 0.438, lt_coat));\n        lt_brick = step(lt_coat, 0.434);\n"),
    ("            vec2 j = abs(fract(wpos.xz / vec2(0.8, 0.5)) - 0.5);\n", "            lt_m = m;\n            lt_slab = wpos.xz / vec2(0.8, 0.5);\n            lt_slab.x += 0.5 * mod(floor(lt_slab.y), 2.0);\n            vec2 j = abs(fract(lt_slab) - 0.5);\n"),
    ("            slab *= 1.0 - 0.18 * smoothstep(0.46, 0.49, max(j.x, j.y)) * close;\n", "            slab *= 1.0 - 0.30 * smoothstep(0.46, 0.49, max(j.x, j.y)) * close;\n"),
    ("            vec3 tar = mix(vec3(0.22, 0.22, 0.23), vec3(0.32, 0.32, 0.32)", "            vec3 tar = mix(vec3(0.20, 0.20, 0.20), vec3(0.31, 0.305, 0.295)"),
    // Palos Verdes: streets, paths, sand and brush, grass
    ("            // (what lies here at Palos Verdes, for the light)\n", "            lt_m = m;\n            lt_slab = vec2(fall, shore);\n"),
    // Santa Monica: ground, slabs, turf and track
    ("            // what lies here, for the light\n", "            lt_m = m;\n            lt_slab = vec2(dot(wpos.xz, vec2(0.993, -0.116)), dot(wpos.xz, vec2(0.116, 0.993))) / 1.5;\n"),
    ("                // (turf and track, for the light)\n", "                lt_round = edge > 0.0 ? 35.0 : 10.0;\n"),
];

/// The finest painted noise, three reads on a wall: a scan has its place now.
/// Straight walls take the next one from their own side only.
#[cfg(not(target_arch = "wasm32"))]
const NOISES: [(&str, &str); 5] = [
    ("bool level = Cfg.x > 3.5 &&", "bool level = Cfg.x > 2.5 &&"),
    ("    if (level) grit = mix(grit, nz(wpos.xz * 1.13), close);\n", ""),
    ("    else grit = mix(grit, TRI(1.13, 0.0), close);\n", ""),
    ("        fine = TRI(0.21, 0.0);\n", "        bool plain = Cfg.x > 2.5 && mat > 0.5;\n        vec2 own = A.y > 0.7 ? wpos.xz : A.x > A.z ? wpos.zy : wpos.xy;\n        fine = plain ? nz(own * 0.21) : TRI(0.21, 0.0);\n"),
    ("        mid = TRI(0.043, 0.3);\n", "        mid = plain ? nz(own * 0.043 + 0.3) : TRI(0.043, 0.3);\n"),
];

/// What a patched material needs on top of its own uniforms.
pub fn uniforms() -> Vec<UniformDesc> {
    use macroquad::miniquad::UniformType::*;
    vec![
        UniformDesc::new("LtV", Float4).array(SLOTS),
        UniformDesc::new("LtShadow", Int1),
        UniformDesc::new("LtEnv", Int1),
        UniformDesc::new("LtMat", Int1),
    ]
}

const SLOTS: usize = 22;
/// texture units past those the drawing library uses
const UNITS: [i32; 3] = [13, 14, 15];

/// Tells the samplers their units; once for every new material.
pub fn wire(m: &Material) {
    for (name, unit) in ["LtShadow", "LtEnv", "LtMat"].into_iter().zip(UNITS) {
        m.set_uniform(name, unit);
    }
}

/// `load_material` for the new look.
pub fn load(kind: Kind, vs: &str, fs: &str, mut params: MaterialParams) -> Option<Material> {
    if !ON {
        return None;
    }
    let (vs, fs) = patch(kind, vs, fs);
    // dev hook: BOSCO_SHADERS=<folder> keeps them for other compilers
    if let Ok(dir) = crate::hook::var("BOSCO_SHADERS") {
        for (n, ending, text) in [(vs.len(), "vert", &vs), (fs.len(), "frag", &fs)] {
            let _ = std::fs::write(format!("{dir}/{kind:?}_{n}.{ending}"), text);
        }
    }
    params.uniforms.extend(uniforms());
    load_material(ShaderSource::Glsl { vertex: &vs, fragment: &fs }, params)
        .inspect(wire)
        .map_err(|e| eprintln!("light: {kind:?} failed, the old look stays ({e:?})"))
        .ok()
}

/// One of the four pictures in the shadow texture.
#[derive(Clone, Copy, Default, PartialEq)]
struct Shot {
    /// middle in the picture's own axes, half its width
    at: Vec2,
    half: f32,
}

/// What to draw for the pictures: `(which, camera, sees)`.
pub struct Job {
    pub cam: ShotCam,
    pub kind: usize,
    axes: [Vec3; 2],
    shot: Shot,
}

impl Job {
    /// Whether a box throws its shadow into this picture.
    pub fn sees(&self, min: Vec3, max: Vec3) -> bool {
        let (c, h) = ((min + max) * 0.5, (max - min) * 0.5);
        let on = |a: Vec3, at: f32| (c.dot(a) - at).abs() <= h.dot(a.abs()) + self.shot.half;
        on(self.axes[0], self.shot.at.x) && on(self.axes[1], self.shot.at.y)
    }
}

/// A camera over one corner of the shadow picture.
#[derive(Clone)]
pub struct ShotCam {
    matrix: Mat4,
    pass: macroquad::texture::RenderPass,
    view: (i32, i32, i32, i32),
}

impl Camera for ShotCam {
    fn matrix(&self) -> Mat4 {
        self.matrix
    }
    fn depth_enabled(&self) -> bool {
        true
    }
    fn render_pass(&self) -> Option<macroquad::texture::RenderPass> {
        Some(self.pass.clone())
    }
    fn viewport(&self) -> Option<(i32, i32, i32, i32)> {
        Some(self.view)
    }
}

/// metres in front of and behind the scenery's middle that cast shadows
const DEEP: f32 = 4000.0;

pub struct Lit {
    level: usize,
    pass: Option<macroquad::texture::RenderPass>,
    tile: i32,
    shots: [Shot; 4],
    fresh: [bool; 4],
    /// world, sun, time of day; another one needs new pictures
    key: Option<(String, Vec3, u64)>,
    pub env: Option<RenderTarget>,
    pub env_ready: bool,
    pub solid: Option<Material>,
    pub leaf: Option<Material>,
    wipe: Option<Material>,
    v: [Vec4; SLOTS],
    failed: bool,
    pub mats: bool,
    /// GL name of the scanned materials, their size, and those still being read
    array: Arc<AtomicU32>,
    size: usize,
    reading: Option<Receiver<(usize, Vec<u8>)>>,
    read: usize,
}

pub struct Scene<'a> {
    pub pal: &'a Palette,
    pub tod: usize,
    pub night: bool,
    pub haze: Vec3,
    pub under_water: bool,
    pub eye: Vec3,
    pub time: f32,
    pub wet: f32,
    /// anything else that changes the scenery
    pub state: u64,
    pub bounds: (f32, f32, f32, f32),
    pub flyers: &'a [(Vec3, f32)],
}

fn lin(c: Vec3) -> Vec3 {
    c * (c * (c * 0.305_306_02 + 0.682_171_1) + 0.012_522_878)
}

/// colour of the sun and how strong, colour of the sky's own light, exposure
struct Sky {
    sun: Vec3,
    zen: Vec3,
    haze: Vec3,
    amb: Vec3,
    expo: f32,
    mie: f32,
}

/// 1 with the sun near the horizon, 0 from 25 degrees up.
fn low(up: f32) -> f32 {
    1.0 - ((up - 0.12) / 0.30).clamp(0.0, 1.0)
}

/// The palette's colours as light. The shares of sun and sky are those of a
/// clear day: about 5 to 1 on level ground at noon, 1 to 1 near sunset.
fn sky(s: &Scene) -> Sky {
    let p = s.pal;
    let col = |c: [f32; 3]| lin(Vec3::from(c).min(Vec3::ONE));
    let (zen, haze) = (col(p.sky), lin(s.haze.min(Vec3::ONE)));
    let up = p.sun.y.max(0.02);
    if s.night {
        let moon = Vec3::new(0.55, 0.68, 1.0) * 0.085;
        return Sky { sun: moon, zen: zen * 0.30, haze: haze * 0.28, amb: Vec3::new(0.016, 0.021, 0.036), expo: 5.0, mie: 0.10 };
    }
    // air takes blue out of a low sun
    let path = 1.0 / (up + 0.06);
    let thin = Vec3::new((-0.055 * path).exp(), (-0.095 * path).exp(), (-0.19 * path).exp());
    let own = Vec3::from(p.sun_col);
    let own = own / own.max_element();
    let lum = |c: Vec3| c.dot(Vec3::new(0.21, 0.72, 0.07));
    // overcast worlds have a dull sky: less sun, more of everything else
    let blue = ((p.sky[2] - p.sky[0]) * 3.0).clamp(0.0, 1.0);
    let dull = if s.tod == 2 || s.tod == 1 { 1.0 - blue } else { 0.0 };
    let sun = thin * Vec3::ONE.lerp(own, 0.45) * (3.9 * (1.0 - 0.45 * dull));
    // the eye opens up when there is less light, though not all the way
    let expo = 2.6 / (lum(sun) * (0.3 + 0.7 * up) + 0.55);
    // the sky looks as painted; its light on the ground is that same sky's
    let low = low(up);
    // over a red horizon the sky stays blue, only deeper; never purple
    let dusk = Vec3::new(0.30, 0.50, 1.0);
    let zen = zen.lerp(dusk * (lum(zen) * 1.5 / lum(dusk)), 0.85 * low);
    let haze = haze.lerp(Vec3::new(1.0, 0.38, 0.09) * (lum(haze) / 0.49), 0.85 * low);
    // (walls that face a low sun would burn out)
    let sun = sun * (1.0 - 0.60 * low);
    let (zen, haze) = (zen * (0.95 / expo), haze * ((0.80 + 0.75 * low) / expo));
    // (a red horizon is only one side of it)
    let mut amb = zen * (0.66 + 0.24 * low) + haze * (0.34 - 0.28 * low);
    // seen by a camera set for the sun, shade is only bluish
    amb = amb.lerp(Vec3::splat(lum(amb)), 0.12 + 0.35 * low) * (1.45 + 2.3 * low);
    // the eye closes a little over snow and pale rock; the sky stays as painted
    let shut = match s.pal.world.as_str() {
        "BlockWorld" => 0.58,
        crate::places::PETRA => 0.78,
        crate::places::ETRETAT => 0.82,
        crate::places::FROST => 0.72,
        _ => 1.0,
    };
    if matches!(s.pal.world.as_str(), crate::places::QUARRY | crate::places::ALPINE | crate::places::ARENA | crate::places::COVE | crate::places::WADI | crate::places::FROST | crate::places::FORGE | crate::places::KILN | crate::places::RIDGE | crate::places::LODE | crate::places::KARST | crate::places::RANCH | crate::places::DOCK | crate::places::FJORD) {
        // its shade is deep and warm by day; at sunset it is that of all maps
        // (look.glsl does the rest)
        let day = (1.0 - low) * (1.0 - low);
        amb *= Vec3::ONE.lerp(Vec3::new(0.42, 0.40, 0.385), day);
        // under clouds the light comes from everywhere
        if s.pal.world == crate::places::FJORD {
            amb *= 1.0 + 0.65 * day;
            return Sky { sun: sun * (1.0 - 0.22 * day), zen, haze, amb, expo, mie: 1.0 };
        }
    }
    Sky { sun, zen: zen / shut, haze: haze / shut, amb, expo: expo * shut, mie: 1.0 }
}

impl Lit {
    pub fn new() -> Lit {
        Lit {
            level: 0,
            pass: None,
            tile: 0,
            shots: Default::default(),
            fresh: [false; 4],
            key: None,
            env: None,
            env_ready: false,
            solid: None,
            leaf: None,
            wipe: None,
            v: [Vec4::ZERO; SLOTS],
            failed: false,
            mats: false,
            array: Default::default(),
            size: 0,
            reading: None,
            read: 0,
        }
    }

    fn prepare(&mut self, level: usize) -> bool {
        if self.failed {
            return false;
        }
        if self.solid.is_none() {
            use macroquad::miniquad::{Comparison, PipelineParams};
            let make = |fs: &str, test: Comparison| {
                let vs = crate::FOG_VS.replace("varying lowp", "varying highp");
                let params = MaterialParams {
                    pipeline_params: PipelineParams { depth_write: true, depth_test: test, ..Default::default() },
                    ..Default::default()
                };
                load_material(ShaderSource::Glsl { vertex: &vs, fragment: fs }, params).map_err(|e| eprintln!("light: shadows failed ({e:?})")).ok()
            };
            // wire mesh lets most of the light through
            self.solid = make(CAST_SOLID, Comparison::LessOrEqual);
            self.leaf = make(CAST_LEAF, Comparison::LessOrEqual);
            self.wipe = make(crate::DEPTH_FS, Comparison::Always);
            if self.solid.is_none() || self.leaf.is_none() || self.wipe.is_none() {
                self.failed = true;
                return false;
            }
        }
        let tile = [1024, 1024, 2048, 4096][level.min(3)];
        if self.tile != tile {
            self.pass = None;
            let pass = macroquad::texture::depth_target(tile as u32 * 2, tile as u32 * 2);
            compare(&pass.color_texture);
            self.pass = Some(pass);
            self.tile = tile;
            self.fresh = [false; 4];
        }
        self.level = level;
        self.scans(if level == 1 { 512 } else { 1024 });
        true
    }

    /// Reads the scanned materials beside the game and hands them to the card
    /// one per frame; until all are there surfaces look as they are painted.
    fn scans(&mut self, size: usize) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            use macroquad::miniquad::gl::*;
            const ARRAY: u32 = 0x8C1A;
            if self.size != size {
                (self.size, self.read, self.mats) = (size, 0, false);
                let (tx, rx) = std::sync::mpsc::channel();
                self.reading = Some(rx);
                std::thread::spawn(move || {
                    for (k, name) in SCANS.iter().enumerate() {
                        let img = std::fs::read(format!("assets/scan/{name}.jpg")).ok().and_then(|b| crate::jpeg::decode(&b));
                        let Some((1024, 1024, px)) = img else {
                            eprintln!("light: no scan of {name}, surfaces stay plain");
                            return;
                        };
                        if tx.send((k, if size == 512 { half(&px, 1024) } else { px })).is_err() {
                            return;
                        }
                    }
                });
                let array = self.array.clone();
                unsafe { get_internal_gl() }.quad_context.run_gl(Box::new(move |_| unsafe {
                    let mut name = array.load(Relaxed);
                    if name == 0 {
                        glGenTextures(1, &mut name);
                        array.store(name, Relaxed);
                    }
                    glActiveTexture(GL_TEXTURE0 + UNITS[2] as u32);
                    glBindTexture(ARRAY, name);
                    let mut s = size as i32;
                    let mut level = 0;
                    while s > 0 {
                        glTexImage3D(ARRAY, level, GL_RGBA8 as i32, s, s, SCANS.len() as i32, 0, GL_RGBA, GL_UNSIGNED_BYTE, std::ptr::null());
                        s /= 2;
                        level += 1;
                    }
                    for (k, v) in [(GL_TEXTURE_MIN_FILTER, 0x2703), (GL_TEXTURE_MAG_FILTER, GL_LINEAR as i32), (GL_TEXTURE_WRAP_S, GL_REPEAT as i32), (GL_TEXTURE_WRAP_T, GL_REPEAT as i32)] {
                        glTexParameteri(ARRAY, k, v);
                    }
                    if !software() {
                        glTexParameterf(ARRAY, 0x84FE, 4.0); // anisotropy; unknown to a driver it does nothing
                    }
                    note_errors();
                    glActiveTexture(GL_TEXTURE0);
                }));
            }
            let Some((k, px)) = self.reading.as_ref().and_then(|r| r.try_recv().ok()) else { return };
            self.read += 1;
            let last = self.read == SCANS.len();
            let array = self.array.clone();
            unsafe { get_internal_gl() }.quad_context.run_gl(Box::new(move |_| unsafe {
                glActiveTexture(GL_TEXTURE0 + UNITS[2] as u32);
                glBindTexture(ARRAY, array.load(Relaxed));
                glTexSubImage3D(ARRAY, 0, 0, 0, k as i32, size as i32, size as i32, 1, GL_RGBA, GL_UNSIGNED_BYTE, px.as_ptr() as *const _);
                if last {
                    glGenerateMipmap(ARRAY);
                }
                glActiveTexture(GL_TEXTURE0);
            }));
            if last {
                self.reading = None;
                self.mats = true;
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = size;
    }

    /// Scans, or what is mirrored, are still on their way.
    pub fn loading(&self) -> bool {
        self.active() && (self.reading.is_some() || !self.env_ready)
    }

    pub fn failed(&self) -> bool {
        self.failed
    }

    pub fn active(&self) -> bool {
        self.level > 0
    }

    /// Sets everything up for a frame; the pictures that have to be drawn first.
    pub fn frame(&mut self, level: usize, s: &Scene) -> Vec<Job> {
        if !ON || level == 0 || !self.prepare(level) {
            self.level = 0;
            return Vec::new();
        }
        let key = (s.pal.world.clone(), s.pal.sun, s.state);
        if self.key.as_ref() != Some(&key) {
            if self.key.as_ref().is_none_or(|k| (&k.0, k.1) != (&key.0, key.1)) {
                self.env_ready = false;
            }
            self.key = Some(key);
            self.fresh = [false; 4];
        }
        let d = s.pal.sun.normalize();
        let r = d.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
        let u = r.cross(d);
        let axes = [[r, u], [r, u], [r, u], [Vec3::X, Vec3::Z]];
        let toward = [d, d, d, Vec3::Y];
        let (ox, oz, sx, sz) = s.bounds;
        let mid = Vec3::new(ox + sx * 0.5, 0.0, oz + sz * 0.5);
        let half = [[36.0, 36.0, 56.0, 72.0][self.level], [150.0, 150.0, 260.0, 300.0][self.level], (sx.max(sz) * 0.62).clamp(500.0, 2200.0), [150.0, 150.0, 260.0, 300.0][self.level]];
        let mut jobs = Vec::new();
        for k in 0..4 {
            let near = if k == 2 { mid } else { s.eye };
            let want = vec2(near.dot(axes[k][0]), near.dot(axes[k][1]));
            let shot = self.shots[k];
            let moved = (want - shot.at).abs().max_element() > half[k] * 0.22;
            if self.fresh[k] && !moved && shot.half == half[k] {
                continue;
            }
            // one at a time once flying
            if self.fresh[k] && !jobs.is_empty() {
                continue;
            }
            // whole dots, so nothing swims
            let dot = 2.0 * half[k] / self.tile as f32;
            let shot = Shot { at: (want / dot).round() * dot, half: half[k] };
            self.shots[k] = shot;
            self.fresh[k] = true;
            let (x, y, z) = (axes[k][0], axes[k][1], toward[k]);
            let f = 1.0 / half[k];
            let matrix = Mat4::from_cols(
                Vec4::new(x.x * f, y.x * f, -z.x / DEEP, 0.0),
                Vec4::new(x.y * f, y.y * f, -z.y / DEEP, 0.0),
                Vec4::new(x.z * f, y.z * f, -z.z / DEEP, 0.0),
                Vec4::new(-shot.at.x * f, -shot.at.y * f, 0.0, 1.0),
            );
            let t = self.tile;
            let view = ([0, t, 0, t][k], [0, 0, t, t][k], t, t);
            jobs.push(Job { cam: ShotCam { matrix, pass: self.pass.clone().unwrap(), view }, kind: k, axes: axes[k], shot });
        }
        let l = sky(s);
        let albedo = lin(Vec3::from(s.pal.ground).min(Vec3::ONE));
        let albedo = albedo.lerp(Vec3::splat(albedo.dot(Vec3::splat(1.0 / 3.0))), 0.6) * 0.6;
        let gnd = albedo * (l.sun * (d.y.max(0.0) * 0.75) + l.amb);
        let v = &mut self.v;
        v[0] = Vec4::new(self.level as f32, s.night as u8 as f32, s.time % 1000.0, if s.under_water { l.expo * 1.2 } else { l.expo });
        v[1] = l.sun.extend(0.0);
        v[2] = l.zen.extend(s.wet);
        v[3] = l.haze.extend(if s.under_water { 0.0 } else { l.mie });
        v[4] = gnd.extend(if s.night { 0.0 } else { low(d.y) });
        v[5] = l.amb.extend((s.pal.world == crate::places::CAMPUS) as u8 as f32);
        v[6] = r.extend(0.5 / self.tile as f32);
        // a dot of a picture is this many metres wide, times its scale
        v[7] = u.extend(2.0 / self.tile as f32);
        let zs = 0.5 / DEEP;
        v[8] = d.extend(zs);
        for k in 0..3 {
            let c = self.shots[k];
            v[9 + k] = Vec4::new(1.0 / c.half, c.at.x, c.at.y, 0.5);
        }
        let c = self.shots[3];
        v[12] = Vec4::new(1.0 / c.half, c.at.x, c.at.y, zs);
        v[13] = Vec4::new(0.5, 1.0, self.mats as u8 as f32, self.env_ready as u8 as f32);
        v[20] = s.eye.extend(soil(&s.pal.world));
        // halls to fly in: as much light under the roof as the old look had
        // and, as there, without the colour of a brown sky
        let grey = Vec3::splat(l.amb.dot(Vec3::new(0.21, 0.72, 0.07)));
        let fill = match s.pal.world.as_str() {
            crate::minigames::arena::YARD => grey * 0.55,
            crate::places::RUDERSDORF | crate::places::ODER | crate::places::QUARRY => grey * 0.50,
            _ => l.amb * 0.20,
        };
        // an open sea far from the start mirrors no trees; by the Oder all
        // ground is soil, not only what lies above the quarry
        v[21] = fill.extend(match s.pal.world.as_str() {
            "BlockWorld" | crate::places::PALOS_VERDES | crate::places::COVE | crate::places::DOCK => 1.0,
            crate::places::FJORD => 2.0,
            crate::places::ODER => -1.0,
            _ => 0.0,
        });
        for k in 0..6 {
            v[14 + k] = s.flyers.get(k).map_or(Vec4::ZERO, |f| f.0.extend(f.1));
        }
        jobs
    }

    /// Empties the corner of the shadow picture the camera is set to.
    pub fn wipe(&self, job: &Job) {
        if let Some(m) = &self.wipe {
            gl_use_material(m);
            unsafe { get_internal_gl() }.quad_gl.push_model_matrix(job.cam.matrix.inverse());
            let p = |x: f32, y: f32| Vertex::new(x, y, 0.999_99, 0.0, 0.0, WHITE);
            draw_mesh(&Mesh { vertices: vec![p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0)], indices: vec![0, 1, 2, 0, 2, 3], texture: None });
            unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
        }
    }

    /// Puts the pictures where the materials look for them. The drawing
    /// library never touches these units.
    pub fn bind(&self) {
        use macroquad::miniquad::{gl::*, RenderingBackend};
        if !ON {
            return;
        }
        let ids = [self.pass.as_ref().map(|p| p.color_texture.raw_miniquad_id()), self.env.as_ref().map(|e| e.texture.raw_miniquad_id())];
        let array = self.array.load(Relaxed);
        unsafe { get_internal_gl() }.quad_context.run_gl(Box::new(move |ctx| unsafe {
            for (id, unit) in ids.into_iter().zip(UNITS) {
                if let Some(id) = id {
                    let name = ctx.texture_gl_name(id);
                    glActiveTexture(GL_TEXTURE0 + unit as u32);
                    glBindTexture(GL_TEXTURE_2D, name);
                }
            }
            if array != 0 {
                glActiveTexture(GL_TEXTURE0 + UNITS[2] as u32);
                glBindTexture(0x8C1A, array); // GL_TEXTURE_2D_ARRAY
            }
            glActiveTexture(GL_TEXTURE0);
        }));
    }

    pub fn wants_mirror(&self) -> bool {
        self.active() && !self.env_ready && self.fresh.iter().all(|f| *f)
    }

    /// Side of one of the four pictures around, in dots.
    const SIDE: i32 = 256;

    pub fn start_mirror(&mut self) {
        let env = self.env.get_or_insert_with(|| render_target_ex(4 * Self::SIDE as u32, Self::SIDE as u32, RenderTargetParams { sample_count: 1, depth: true }));
        set_camera(&ShotCam { matrix: Mat4::IDENTITY, pass: env.render_pass.clone(), view: (0, 0, 4 * Self::SIDE, Self::SIDE) });
        clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
        self.v[1].w = 1.0;
        self.v[13].w = 0.0;
    }

    /// East, south, west and north, a quarter of the way around each.
    pub fn mirror_cam(&self, k: usize, eye: Vec3) -> Option<ShotCam> {
        let env = self.env.as_ref()?;
        let to = [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z][k];
        let matrix = Mat4::perspective_rh_gl(std::f32::consts::FRAC_PI_2, 1.0, 0.3, 9000.0) * Mat4::look_at_rh(eye, eye + to, Vec3::Y);
        Some(ShotCam { matrix, pass: env.render_pass.clone(), view: (k as i32 * Self::SIDE, 0, Self::SIDE, Self::SIDE) })
    }

    pub fn end_mirror(&mut self) {
        use macroquad::miniquad::{gl::*, RenderingBackend};
        self.v[1].w = 0.0;
        self.v[13].w = 1.0;
        self.env_ready = true;
        let Some(id) = self.env.as_ref().map(|e| e.texture.raw_miniquad_id()) else { return };
        unsafe { get_internal_gl() }.quad_context.run_gl(Box::new(move |ctx| unsafe {
            let name = ctx.texture_gl_name(id);
            glActiveTexture(GL_TEXTURE0 + UNITS[1] as u32);
            glBindTexture(GL_TEXTURE_2D, name);
            glGenerateMipmap(GL_TEXTURE_2D);
            for (k, v) in [(GL_TEXTURE_MIN_FILTER, 0x2703), (GL_TEXTURE_MAG_FILTER, GL_LINEAR as i32), (GL_TEXTURE_WRAP_S, GL_REPEAT as i32), (GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE as i32)] {
                glTexParameteri(GL_TEXTURE_2D, k, v);
            }
            glActiveTexture(GL_TEXTURE0);
        }));
    }

    /// Gives a material this frame's light.
    pub fn apply(&self, m: &Material) {
        m.set_uniform_array("LtV", &self.v);
    }
}

/// A depth picture answers with "nearer than" and smooths between four dots.
fn compare(t: &Texture2D) {
    use macroquad::miniquad::{gl::*, RenderingBackend};
    let id = t.raw_miniquad_id();
    unsafe { get_internal_gl() }.quad_context.run_gl(Box::new(move |ctx| {
        let name = ctx.texture_gl_name(id);
        unsafe {
            glActiveTexture(GL_TEXTURE0 + UNITS[0] as u32);
            glBindTexture(GL_TEXTURE_2D, name);
            for (k, v) in [(0x884C, 0x884E), (0x884D, 0x0203), (GL_TEXTURE_MIN_FILTER, GL_LINEAR), (GL_TEXTURE_MAG_FILTER, GL_LINEAR), (GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE), (GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE)] {
                glTexParameteri(GL_TEXTURE_2D, k, v as i32);
            }
            note_errors();
            glActiveTexture(GL_TEXTURE0);
        }
    }));
}

/// Forgets what the card complained about, unless it is out of memory.
unsafe fn note_errors() {
    loop {
        match unsafe { macroquad::miniquad::gl::glGetError() } {
            0 => return,
            0x0505 => FULL.store(true, Relaxed),
            #[cfg(not(target_arch = "wasm32"))]
            e if crate::tour::LOUD.load(Relaxed) => eprintln!("tour: GL error {e:#06x} put aside by light.rs"),
            _ => {}
        }
    }
}

const CAST_SOLID: &str = r#"#version 100
#ifdef GL_ES
precision highp float;
#endif
varying highp vec4 v_nrm;
varying highp vec4 color;
void main() {
    // (only the meshes of places keep a number up here)
    if (v_nrm.w > 7.5 && v_nrm.w < 8.5 && fract((gl_FragCoord.x + gl_FragCoord.y * 3.0) * 0.2) > 0.25) discard;
    gl_FragColor = vec4(1.0);
}"#;

const CAST_LEAF: &str = r#"#version 100
#ifdef GL_ES
precision highp float;
#endif
varying highp vec2 uv;
uniform sampler2D Texture;
void main() {
    if (texture2D(Texture, uv).a < 0.40) discard;
    gl_FragColor = vec4(1.0);
}"#;

/// Files in assets/scan, in the order of the numbers in chunk.glsl.
#[cfg(not(target_arch = "wasm32"))]
const SCANS: [&str; 15] = [
    "asphalt_04",
    "concrete_floor_02",
    "painted_plaster_wall",
    "red_brick_03",
    "leafy_grass",
    "forrest_ground_01",
    "gravel_ground_01",
    "rock_face_03",
    "coast_sand_01",
    "weathered_brown_planks",
    "corrugated_iron_02",
    "clay_roof_tiles_02",
    // twigs instead of painted leaves, see tools/leaf_pack.py
    "leaves",
    "bark_brown_02",
    // no scan, see tools/age_pack.py
    "age",
];

/// The picture at half its size.
#[cfg(not(target_arch = "wasm32"))]
fn half(px: &[u8], n: usize) -> Vec<u8> {
    let at = |x: usize, y: usize, c: usize| px[(y * n + x) * 4 + c] as u32;
    let mut out = Vec::with_capacity(n * n);
    for y in (0..n).step_by(2) {
        for x in (0..n).step_by(2) {
            out.extend((0..4).map(|c| ((at(x, y, c) + at(x + 1, y, c) + at(x, y + 1, c) + at(x + 1, y + 1, c) + 2) / 4) as u8));
        }
    }
    out
}

/// No graphics card behind this driver? Only on the thread that draws.
#[cfg(not(target_arch = "wasm32"))]
unsafe fn software() -> bool {
    let name = unsafe { macroquad::miniquad::gl::glGetString(0x1F01) };
    !name.is_null() && {
        let name = unsafe { std::ffi::CStr::from_ptr(name as *const _) }.to_string_lossy();
        ["llvmpipe", "softpipe", "SwiftShader"].iter().any(|s| name.contains(s))
    }
}

/// Which scan lies on the ground of the drawn worlds; -1 for none (snow).
pub fn soil(world: &str) -> f32 {
    match world {
        crate::minigames::arena::LEA | crate::minigames::arena::HEATH => 5.0,
        crate::minigames::arena::BOWL => 4.0,
        crate::minigames::arena::DUNES => 8.0,
        crate::places::FROST => -1.0,
        _ => 6.0,
    }
}

/// What one frame of flying tells the watch.
pub struct Flown<'a> {
    pub dt: f32,
    /// milliseconds of work in it, of whoever worked longest; none: not known
    pub work: Option<f32>,
    /// steps that are left to go down
    pub level: usize,
    /// most frames that can come, 0: no limit
    pub cap: u32,
    pub map: &'a str,
    /// a race or a recording runs: no step that may hold up the picture
    pub busy: bool,
}

/// AUTO: watches how fast the game flies. On every map the first seconds
/// count; later it takes three slow spells in a row. Then the light goes down a
/// step, and the watch starts over. What it took it gives back, a step at the
/// start of a map and once for each map, if there was plenty of room before:
/// new light may have to be compiled, and that belongs into the loading.
#[derive(Default)]
pub struct Watch {
    time: f32,
    frames: u32,
    work: Vec<f32>,
    /// the first seconds of this map, or of a step, are over and were fast
    settled: bool,
    slow: u32,
    roomy: u32,
    /// a step down that waits for the end of a race
    due: bool,
    /// the map that had plenty of room with what is set now
    room: Option<String>,
    /// maps that were too slow once, and those that got a step back
    heavy: Vec<String>,
    raised: Vec<String>,
}

impl Watch {
    const WARM: f32 = 2.0;
    const LONG: f32 = 5.0;
    /// so many slow spells in a row later in a flight
    const SLOW: u32 = 3;
    /// so many in a row have to have room, and no more than this share of the
    /// time of a frame may be work: a step up takes up to twice the time
    const ROOMY: u32 = 4;
    const SHARE: f32 = 0.4;

    /// After one frame of flying: true if the light should go down now.
    pub fn frame(&mut self, f: &Flown) -> bool {
        // (a hitch while something loads says nothing)
        if !ON || f.dt >= 0.5 {
            return false;
        }
        self.time += f.dt;
        if self.time > Self::WARM {
            self.frames += 1;
            self.work.push(f.work.unwrap_or(f.dt * 1000.0));
        }
        if self.time >= Self::WARM + Self::LONG {
            self.judge(f);
        }
        if !self.due || f.level == 0 || self.settled && f.busy {
            return false;
        }
        if !self.heavy.iter().any(|m| m == f.map) {
            self.heavy.push(f.map.to_string());
        }
        self.over();
        self.room = None;
        true
    }

    fn judge(&mut self, f: &Flown) {
        let most = if f.cap > 0 { f.cap.min(60) } else { 60 } as f32;
        let fps = self.frames as f32 / (self.time - Self::WARM);
        let slow = fps < most * 0.88;
        self.slow = if slow { self.slow + 1 } else { 0 };
        self.due = self.slow >= if self.settled { Self::SLOW } else { 1 };
        if self.due && f.level > 0 {
            eprintln!("light: {fps:.0} FPS, one step down");
        }
        self.settled |= !slow;
        // nearly all frames, not the mean: the long ones are what one sees
        self.work.sort_by(f32::total_cmp);
        let long = self.work.get(self.work.len() * 9 / 10).copied().unwrap_or(f32::MAX);
        self.roomy = if !slow && long < 1000.0 / most * Self::SHARE { self.roomy + 1 } else { 0 };
        if self.roomy >= Self::ROOMY {
            self.room = Some(f.map.to_string());
        } else if self.roomy == 0 {
            self.room = None;
        }
        (self.time, self.frames) = (Self::WARM, 0);
        self.work.clear();
    }

    /// Asks anew from here on; what it knows of the maps stays.
    fn over(&mut self) {
        *self = Watch { room: self.room.take(), heavy: std::mem::take(&mut self.heavy), raised: std::mem::take(&mut self.raised), ..Default::default() };
    }

    /// Nobody flies: what was begun does not count.
    pub fn rest(&mut self) {
        self.time = self.time.min(Self::WARM);
        self.frames = 0;
        self.work.clear();
    }

    /// A map begins. True if a step may be given back; `free`: it is flown
    /// alone and for fun, so that a map not measured yet may be tried.
    pub fn begin(&mut self, map: &str, free: bool) -> bool {
        self.over();
        let known = |l: &[String]| l.iter().any(|m| m == map);
        let same = self.room.as_deref() == Some(map);
        !known(&self.raised) && (same || free && self.room.is_some() && !known(&self.heavy))
    }

    /// The step was given back.
    pub fn raised(&mut self, map: &str) {
        self.raised.push(map.to_string());
        self.room = None;
    }
}

/// The step down from (light, render scale): fewer dots only when there is no
/// light left to save on. `own` keeps what the player had.
pub fn step_down(now: (usize, usize), own: &mut [usize; 2]) -> (usize, usize) {
    if own[0] < now.0 || own[1] < now.1 {
        *own = [now.0, now.1];
    }
    if level(now.0) > 0 { (now.0 - 1, now.1) } else { (now.0, 0) }
}

/// And back the same way, never above what the player had.
pub fn step_up(now: (usize, usize), own: [usize; 2]) -> Option<(usize, usize)> {
    if now.1 < own[1] {
        Some((now.0, own[1]))
    } else {
        (now.0 < own[0]).then_some((now.0 + 1, now.1))
    }
}

/// `--benchmark [map]`: the same flight once for every step of the light, as
/// fast as the card can; what it finds goes into benchmark.txt.
pub struct Bench {
    pub rt: usize,
    only: bool,
    /// seconds since this step began, and since its measuring began
    t: f32,
    on: Option<f32>,
    /// seconds since something was loaded
    quiet: f32,
    frames: Vec<Frame>,
    meter: Meter,
    lines: Vec<String>,
    card: Arc<std::sync::Mutex<String>>,
}

impl Bench {
    /// At least so long, and until nothing is loaded any more, the way is
    /// flown fast and not measured. The driver finishes its shaders in there.
    const WARM: f32 = 4.0;
    const GIVE_UP: f32 = 40.0;
    /// and then so long at the start of the way
    const SETTLE: f32 = 1.0;
    const LONG: f32 = 12.0;

    /// Called before the window opens: puts the game on the map without menu.
    pub fn arrange() -> bool {
        let mut args = std::env::args().skip(1);
        if !ON || args.next().as_deref() != Some("--benchmark") {
            return false;
        }
        let (mut world, mut size) = ("CollegeCampus".to_string(), None);
        for a in args {
            match window(&a) {
                Some(s) => size = Some(s),
                None => world = a,
            }
        }
        let _ = SIZE.set(size.unwrap_or((1920, 1080)));
        for (k, v) in [("BOSCO_NOVSYNC", "1"), ("BOSCO_NOMENU", "1"), ("BOSCO_AUTOSTART", "1"), ("BOSCO_NOCAL", "1"), ("BOSCO_MP_HOST", "127.0.0.1:1"), ("BOSCO_WIDX", &world)] {
            // Safety: nothing else runs yet
            unsafe { std::env::set_var(k, v) };
        }
        true
    }

    pub fn new() -> Bench {
        // dev hook: BOSCO_BRT=<step> measures only that one
        let only = crate::hook::var("BOSCO_BRT").ok().and_then(|v| v.parse().ok());
        Bench { rt: only.unwrap_or(1), only: only.is_some(), t: 0.0, on: None, quiet: 0.0, frames: Vec::new(), meter: Meter::default(), lines: Vec::new(), card: card() }
    }

    /// Not measuring yet.
    pub fn warms(&self) -> bool {
        self.on.is_none()
    }

    /// Where the camera is and looks: along the gates, a little above them.
    pub fn camera(&self, gates: &[Vec3], pad: Vec3, ground: impl Fn(f32, f32) -> f32) -> (Vec3, Vec3) {
        let along = |s: f32| {
            if gates.len() < 2 {
                let a = s * 0.02;
                return pad + Vec3::new(a.cos() * 60.0, 12.0, a.sin() * 60.0);
            }
            let mut left = s.max(0.0);
            loop {
                for (k, g) in gates.iter().enumerate() {
                    let next = gates[(k + 1) % gates.len()];
                    let d = g.distance(next).max(0.1);
                    if left < d {
                        let p = g.lerp(next, left / d);
                        return Vec3::new(p.x, p.y.max(ground(p.x, p.z)) + 4.0, p.z);
                    }
                    left -= d;
                }
            }
        };
        // the same stretch every time, however long loading took
        let s = 54.0 + self.on.map_or(self.t / Self::WARM % 1.0 * Self::LONG, |on| on.max(0.0)) * 18.0;
        (along(s), along(s + 14.0))
    }

    /// Once a frame, `calls` draw calls and `shadows` new shadow pictures after
    /// the last time; true when all is written. `loading`: this frame has work
    /// that is done once. `set` are the other settings that count.
    pub fn frame(&mut self, calls: u64, shadows: usize, loading: bool, world: &str, set: &str) -> bool {
        let f = self.meter.next();
        let dt = (f.ms / 1000.0).min(0.25);
        self.t += dt;
        self.quiet = if loading { 0.0 } else { self.quiet + dt };
        let Some(on) = &mut self.on else {
            if self.t > Self::WARM && self.quiet > 1.0 || self.t > Self::GIVE_UP {
                self.on = Some(-Self::SETTLE);
            }
            return false;
        };
        let before = *on;
        *on += dt;
        let on = *on;
        if before < 0.0 {
            if on >= 0.0 {
                self.meter.start();
                self.on = Some(0.0);
            }
            return false;
        }
        self.frames.push(Frame { at: before, calls, shadows, ..f });
        if on < Self::LONG {
            return false;
        }
        self.meter.fill(&mut self.frames);
        self.lines.push(crate::meter::report(crate::RT_QUALITY_NAMES[self.rt], &self.frames));
        eprintln!("{}", self.lines.last().unwrap());
        (self.t, self.on) = (0.0, None);
        self.frames.clear();
        self.rt += 1;
        if self.rt < crate::RT_QUALITY_NAMES.len() && !self.only {
            return false;
        }
        let name = self.card.lock().unwrap().clone();
        let Vec2 { x: w, y: h } = crate::scale::window_size();
        let text = format!("BOSCO TECH FPV {}, map {world}, {w:.0}x{h:.0}\n{name}\n{set}\n\n{}\n", env!("CARGO_PKG_VERSION"), self.lines.join("\n"));
        match std::fs::write("benchmark.txt", &text) {
            Ok(()) => println!("{text}\nwritten to {}", std::env::current_dir().map(|d| d.join("benchmark.txt").display().to_string()).unwrap_or_default()),
            Err(e) => println!("{text}\nbenchmark.txt could not be written: {e}"),
        }
        true
    }
}

static SIZE: std::sync::OnceLock<(i32, i32)> = std::sync::OnceLock::new();

/// How big `--benchmark` wants the window.
pub fn bench_size() -> Option<(i32, i32)> {
    SIZE.get().copied()
}

/// `--benchmark` runs: settings, records and the like stay as they are.
pub fn benching() -> bool {
    SIZE.get().is_some()
}

/// "1920x1080"
fn window(s: &str) -> Option<(i32, i32)> {
    let (w, h) = s.split_once('x')?;
    let ok = |v: &str| v.parse().ok().filter(|v| (320..=7680).contains(v));
    Some((ok(w)?, ok(h)?))
}

/// The graphics card and its memory, some frames after asking.
fn card() -> Arc<std::sync::Mutex<String>> {
    let name = Arc::new(std::sync::Mutex::new(String::new()));
    #[cfg(not(target_arch = "wasm32"))]
    {
        use macroquad::miniquad::gl::*;
        let out = name.clone();
        unsafe { get_internal_gl() }.quad_context.run_gl(Box::new(move |_| unsafe {
            while glGetError() != 0 {}
            // NVIDIA tells how much memory there is, in KB; others do not
            let mut kb = 0;
            glGetIntegerv(0x9048, &mut kb);
            let known = glGetError() == 0 && kb > 0;
            let mem = if known { format!("{} MB", kb / 1024) } else { "memory not known".into() };
            *out.lock().unwrap() = format!("{} | {mem}", crate::gpu::card_in_full());
        }));
    }
    name
}

/// For `shaders::check`.
#[cfg(not(target_arch = "wasm32"))]
pub fn check() {
    Lit::new().prepare(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_benchmark_knows_a_size_from_a_map() {
        assert_eq!(window("1920x1080"), Some((1920, 1080)));
        for s in ["CollegeCampus", "1920", "0x5", "axb"] {
            assert_eq!(window(s), None, "{s}");
        }
    }

    #[test]
    fn low_and_off_are_the_old_look() {
        assert_eq!([0, 1, 2, 3, 4].map(level), [0, 0, 1, 2, 3]);
    }

    #[test]
    fn every_shader_takes_the_new_ending() {
        // (the wall shader and the others are patched when the game loads
        // them; here only that the cuts still fit)
        let (vs, fs) = patch(Kind::Leaf, crate::FOLIAGE_VS, crate::FOLIAGE_FS);
        assert!(vs.starts_with("#version 140") && fs.starts_with("#version 140"));
        for (kind, src) in [(Kind::Leaf, crate::FOLIAGE_FS), (Kind::Fog, crate::FOG_FS), (Kind::Sky, crate::SKY_FS), (Kind::Water, crate::nature::WATER_FS), (Kind::Glare, crate::GLARE_FS)] {
            let fs = patch(kind, "", src).1;
            assert!(fs.contains("uniform vec4 LtV[22]") && fs.matches("void main()").count() == 1, "{kind:?}");
            // (`#ifdef` branches of the ground open one more, before and after)
            let open = |s: &str| s.matches('{').count() as i32 - s.matches('}').count() as i32;
            assert_eq!(open(&fs), open(src), "{kind:?}");
            assert!(!fs.contains("varying") && !fs.contains("texture2D(") && !fs.contains("gl_FragColor"), "{kind:?}");
        }
        assert!(include_str!("light/chunk.glsl").contains(&format!("LtV[{SLOTS}]")));
    }

    #[test]
    fn every_scan_is_there() {
        for name in SCANS {
            let b = std::fs::read(format!("assets/scan/{name}.jpg")).unwrap();
            let (w, h, px) = crate::jpeg::decode(&b).expect(name);
            assert_eq!((w, h), (1024, 1024), "{name}");
            if name == "age" {
                continue;
            }
            if name == "leaves" {
                // outline in green: neither empty nor a full square
                let full = px.chunks(4).filter(|p| p[1] > 100).count() as f32 / (1024.0 * 1024.0);
                assert!((0.3..0.7).contains(&full), "{full}");
                continue;
            }
            let mean = px.chunks(4).map(|p| p[0] as f32).sum::<f32>() / (1024.0 * 1024.0);
            assert!((mean - 127.0).abs() < 9.0, "{name} would change the colours: {mean}");
        }
    }

    /// A computer for the watch: milliseconds of its card for each step of the
    /// light on an easy map at full render scale, and its screen.
    struct Pc {
        ms: [f32; 4],
        hz: f32,
        /// whether it tells how long the card works
        tells: bool,
        now: (usize, usize),
        own: [usize; 2],
        watch: Watch,
    }

    impl Pc {
        fn new(ms: [f32; 4], tells: bool) -> Pc {
            Pc { ms, hz: 60.0, tells, now: (2, 1), own: [0, 0], watch: Watch::default() }
        }

        fn begin(&mut self, map: &str, free: bool) -> bool {
            let up = self.watch.begin(map, free);
            let up = step_up(self.now, self.own).filter(|_| up);
            if let Some(n) = up {
                self.now = n;
                self.watch.raised(map);
            }
            up.is_some()
        }

        /// Flies `secs`; the map takes `heavy` times as long. Steps down.
        fn fly(&mut self, map: &str, heavy: f32, secs: f32, busy: bool) -> usize {
            let (mut t, mut n) = (0.0, 0);
            while t < secs {
                let work = self.ms[level(self.now.0)] * heavy * [0.62, 1.0][self.now.1];
                let dt = (work / 1000.0).max(1.0 / self.hz);
                t += dt;
                let left = level(self.now.0) + (self.now.1 == 1) as usize;
                if self.watch.frame(&Flown { dt, work: self.tells.then_some(work), level: left, cap: self.hz as u32, map, busy }) {
                    self.now = step_down(self.now, &mut self.own);
                    n += 1;
                }
            }
            n
        }
    }

    #[test]
    fn a_strong_computer_is_left_alone() {
        let mut pc = Pc::new([1.0, 3.0, 4.0, 5.0], true);
        for map in ["a", "b", "a", "c"] {
            assert!(!pc.begin(map, true));
            assert_eq!(pc.fly(map, 1.5, 120.0, false), 0);
        }
        assert_eq!((pc.now, pc.own), ((2, 1), [0, 0]));
    }

    #[test]
    fn a_weak_computer_goes_down_one_step_at_a_time() {
        let mut pc = Pc::new([22.0, 35.0, 45.0, 60.0], true);
        pc.begin("a", true);
        assert_eq!(pc.fly("a", 1.0, 7.5, false), 1);
        assert_eq!(pc.now, (1, 1));
        assert_eq!(pc.fly("a", 1.0, 7.5, false), 1);
        assert_eq!(pc.now, (1, 0));
        // it just manages now, so nothing comes back, wherever it flies
        for map in ["a", "b", "a", "b", "c"] {
            assert!(!pc.begin(map, true));
            assert_eq!(pc.fly(map, 1.0, 60.0, false), 0);
        }
        assert_eq!(pc.own, [2, 1]);
    }

    #[test]
    fn a_heavy_map_later_is_noticed_and_an_easy_one_gives_the_light_back() {
        for tells in [true, false] {
            let mut pc = Pc::new([2.0, 9.0, 12.0, 15.0], tells);
            pc.begin("easy", true);
            assert_eq!(pc.fly("easy", 1.0, 60.0, false), 0);
            pc.begin("heavy", true);
            assert_eq!(pc.fly("heavy", 3.0, 60.0, false), 1);
            // (a computer that tells nothing is never sure of its room at 60 Hz)
            assert_eq!(pc.begin("easy", true), tells);
            assert_eq!(pc.now.0, if tells { 2 } else { 1 });
            assert_eq!(pc.fly("easy", 1.0, 120.0, false), 0);
            // and the heavy one is known by now: it goes down there, and stays
            pc.begin("heavy", true);
            assert_eq!(pc.fly("heavy", 3.0, 60.0, false), tells as usize);
        }
    }

    #[test]
    fn it_does_not_swing() {
        // a card that has plenty of room without the light and far too little with it
        let mut pc = Pc::new([4.0, 25.0, 30.0, 35.0], true);
        let (mut up, mut down) = (0, 0);
        for k in 0..30 {
            let map = ["a", "b", "c"][k % 3];
            up += pc.begin(map, true) as usize;
            down += pc.fly(map, 1.0, 60.0, false);
        }
        assert!(up <= 3 && down <= 4, "{up} up, {down} down");
        assert_eq!(pc.now, (1, 1));
    }

    #[test]
    fn a_long_slow_spell_counts_and_a_short_one_does_not() {
        let mut pc = Pc::new([4.0, 10.0, 12.0, 14.0], true);
        pc.begin("a", true);
        assert_eq!(pc.fly("a", 1.0, 60.0, false), 0);
        for _ in 0..5 {
            assert_eq!(pc.fly("a", 3.0, 8.0, false), 0);
            assert_eq!(pc.fly("a", 1.0, 12.0, false), 0);
        }
        // not in the middle of a race or a recording, but right after it
        assert_eq!(pc.fly("a", 3.0, 60.0, true), 0);
        assert_eq!(pc.fly("a", 3.0, 0.2, false), 1);
        // a spell that is over by then is forgotten
        let mut pc = Pc::new([4.0, 10.0, 12.0, 14.0], true);
        assert_eq!(pc.fly("a", 1.0, 20.0, true) + pc.fly("a", 3.0, 40.0, true) + pc.fly("a", 1.0, 12.0, true) + pc.fly("a", 1.0, 30.0, false), 0);
    }

    #[test]
    fn a_race_only_gets_light_back_on_a_map_that_was_measured() {
        let mut pc = Pc::new([3.0, 9.0, 12.0, 15.0], true);
        (pc.now, pc.own) = ((1, 1), [2, 1]);
        assert!(!pc.begin("a", false), "nothing is known yet");
        pc.fly("a", 1.0, 15.0, true);
        assert!(!pc.begin("a", false), "15 seconds are too few");
        pc.fly("a", 1.0, 40.0, true);
        assert!(!pc.begin("b", false));
        pc.fly("a", 1.0, 40.0, true);
        assert!(pc.begin("a", false));
        assert_eq!(pc.now, (2, 1));
        assert!(!pc.begin("a", true), "all is as the player had it");
    }

    #[test]
    fn a_step_back_never_goes_above_what_the_player_had() {
        let (mut now, mut own) = ((3, 1), [0, 0]);
        let mut seen = vec![now];
        for _ in 0..3 {
            now = step_down(now, &mut own);
            seen.push(now);
        }
        assert_eq!(seen, [(3, 1), (2, 1), (1, 1), (1, 0)]);
        assert_eq!(own, [3, 1]);
        while let Some(n) = step_up(now, own) {
            now = n;
            assert_eq!(seen.iter().rev().find(|s| **s == n), Some(&n));
        }
        assert_eq!(now, (3, 1));
        // LOW or 0.75x of one's own choice is no step of the watch
        assert_eq!(step_up((1, 0), [0, 0]), None);
        // a cap of 30 is no slowness
        let mut w = Watch::default();
        assert!((0..600).all(|_| !w.frame(&Flown { dt: 1.0 / 30.0, work: None, level: 1, cap: 30, map: "a", busy: false })));
        // and with no step left there is nothing to do
        assert!((0..600).all(|_| !w.frame(&Flown { dt: 1.0 / 9.0, work: None, level: 0, cap: 0, map: "a", busy: false })));
    }

    #[test]
    fn shade_is_blue_and_much_darker_than_the_sun() {
        let mut p = crate::palette_for(crate::places::CAMPUS);
        for tod in 0..5 {
            crate::apply_time_of_day(&mut p, tod);
            let s = sky(&Scene { pal: &p, tod, night: false, haze: Vec3::from(p.haze), under_water: false, eye: Vec3::ZERO, time: 0.0, wet: 0.0, state: 0, bounds: (0.0, 0.0, 1.0, 1.0), flyers: &[] });
            assert!(s.amb.z >= s.amb.x * 0.95 && s.sun.x > s.sun.z, "{tod}: {:?} {:?}", s.amb, s.sun);
            let share = (s.sun * p.sun.y + s.amb).y / s.amb.y;
            assert!((1.05..9.0).contains(&share), "{tod}: {share}");
            p = crate::palette_for(crate::places::CAMPUS);
        }
    }
}
