//! What the rotors stir up below them: dust, snow, leaves, spray and ripples,
//! and the grass that bends away. How much follows from the speed at which
//! the wash of an aircraft arrives at the ground (see aero.rs), so big quads,
//! low ones and much throttle do more.
use super::*;

/// How many aircraft are followed: this game's own first, then close ones.
pub const AIRCRAFT: usize = 4;
/// others are followed this far from the camera
const NEAR: f32 = 45.0;
/// Particles by tier of EFFECTS, and the share of them that is born.
const MOST: [usize; 4] = [90, 220, 360, 420];
const SHARE: [f32; 4] = [0.3, 0.65, 1.0, 1.15];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ground {
    /// anything dry, and how loose it is: 1 = sand, 0.1 = asphalt or a roof
    Dust(f32),
    Snow,
    /// blades and leaves, over soil
    Grass,
    Water,
}

/// How much dust the bare ground of a world gives.
pub fn loose(world: &str) -> f32 {
    match world {
        crate::minigames::arena::DUNES | places::WADI => 1.0,
        places::PETRA => 0.8,
        places::QUARRY | places::RANCH | places::DOCK | places::COVE | places::KILN | places::LODE => 0.6,
        places::FORGE | places::RIDGE | places::ODER | places::KARST => 0.4,
        places::LANDWASSER | places::ALPINE => 0.3,
        // pebbles
        places::ETRETAT => 0.1,
        // concrete and asphalt
        crate::minigames::arena::YARD | places::RUDERSDORF | places::PARIS | places::SANTA_MONICA | places::PALOS_VERDES => 0.18,
        _ => 0.5,
    }
}
const ROOF: f32 = 0.10;

/// An aircraft whose wash may reach the ground.
#[derive(Clone, Copy)]
pub struct Source {
    pub pos: Vec3,
    pub up: Vec3,
    pub vel: Vec3,
    pub class: usize,
    /// share of full speed of the motors
    pub rpm: f32,
}

/// The world for one step.
pub struct Scene<'a> {
    pub terr: &'a Terrain,
    pub water: &'a [WaterRect],
    pub boxes: &'a [(Vec3, Vec3)],
    pub pal: &'a Palette,
}

impl Scene<'_> {
    /// What an aircraft would land on, if that is close.
    pub fn soil(&self, p: Vec3) -> Option<feet::Soil> {
        let (y, kind, _) = (p.y - self.terr.floor(p) < 2.0 || self.boxes.iter().any(|(c, h)| (0.0..2.0).contains(&(p.y - c.y - h.y)))).then(|| self.below(p))?;
        (p.y - y < 2.0).then(|| feet::Soil::of(kind))
    }

    /// Height and kind of what is below a point. Roofs and water are level.
    fn below(&self, p: Vec3) -> (f32, Ground, bool) {
        let floor = self.terr.floor(p);
        if let Some(top) = water_surface(self.water, p).filter(|t| *t > floor && *t < p.y) {
            return (top, Ground::Water, true);
        }
        let under = |&&(c, h): &&(Vec3, Vec3)| (p.x - c.x).abs() < h.x && (p.z - c.z).abs() < h.z && c.y + h.y < p.y;
        let roof = self.boxes.iter().filter(under).map(|(c, h)| c.y + h.y).fold(f32::MIN, f32::max);
        if roof > floor {
            return (roof, Ground::Dust(ROOF), true);
        }
        let kind = if let Some(g) = voxel::ground(p) {
            g
        } else if places::in_stream(p.with_y(floor + 0.02)) {
            Ground::Dust(0.0)
        } else if self.pal.snow {
            Ground::Snow
        } else if nature::cover_at(&nature::biome(&self.pal.world), self.pal, self.terr, p.x, p.z) > 0.5 {
            Ground::Grass
        } else if self.pal.world == places::RUDERSDORF && floor < 0.0 {
            // limestone in the quarry
            Ground::Dust(0.7)
        } else {
            Ground::Dust(places::dust(p.x, p.z).unwrap_or_else(|| loose(&self.pal.world)))
        };
        (floor, kind, voxel::active())
    }
}

/// Where the wash of an aircraft meets the ground.
#[derive(Clone, Copy)]
struct Foot {
    at: Vec3,
    kind: Ground,
    level: bool,
    /// speed along the ground close to it, and 0..1 of what that can do
    speed: f32,
    force: f32,
    /// radius at which it turns outward
    r: f32,
    size: f32,
    drift: Vec3,
}

fn foot(s: &Source, sc: &Scene) -> Option<Foot> {
    if is_wing(s.class) || s.up.y < 0.3 {
        return None;
    }
    let spec = &DRONE_SPECS[s.class];
    let force = spec.max_thrust * (s.rpm * NOMINAL_V / spec.rated_v).powi(2);
    let far = aero::wash_speed(force, spec.vis_scale, 7.0);
    let (y, ..) = sc.below(s.pos);
    // too high up for this thrust
    if s.pos.y - y > 7.0 && far < 4.0 || s.pos.y - y > 10.0 {
        return None;
    }
    // a tilted quad blows to the side
    let h = (s.pos.y - y).max(0.02);
    let side = Vec3::new(-s.up.x, 0.0, -s.up.z) / s.up.y * h;
    let at = s.pos + side.clamp_length_max(1.5 * h);
    let (y, kind, level) = sc.below(at.with_y(s.pos.y));
    let h = s.pos.y - y;
    let speed = aero::wash_speed(force, spec.vis_scale, h.max(0.05)) * s.up.y;
    // flying along spreads it over more ground
    let k = ((speed - 3.5) / 9.0).clamp(0.0, 1.0);
    let k = k * (2.0 - k) / (1.0 + s.vel.with_y(0.0).length() / 14.0);
    if h < 0.0 || k < 0.02 {
        return None;
    }
    let r = (QUAD_ARM + PROP_R) * spec.vis_scale + 0.18 * h;
    Some(Foot { at: at.with_y(y), kind, level, speed: speed.min(16.0), force: k, r, size: spec.vis_scale.sqrt(), drift: s.vel.with_y(0.0) * 0.15 })
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Look {
    /// soft cloud
    Puff,
    /// drawn out along the ground
    Streak,
    /// something solid: a grain, a blade of grass, a drop
    Bit,
}

#[derive(Clone, Copy)]
struct Particle {
    look: Look,
    p: Vec3,
    v: Vec3,
    age: f32,
    life: f32,
    /// at birth, and growth per second
    size: f32,
    grow: f32,
    /// slowing (1/s) and falling (m/s²)
    drag: f32,
    fall: f32,
    col: Vec3,
    alpha: f32,
    /// level ground below it, or None on a slope
    floor: Option<f32>,
}

/// Everything in the air and on the water.
pub struct Downwash {
    all: Vec<Particle>,
    owed: [f32; AIRCRAFT],
    seed: u32,
    /// for the shaders: x, z, radius, strength; heights of the ground there
    blow: [Vec4; AIRCRAFT],
    blow_y: Vec4,
    /// the same over water
    ripple: [Vec4; AIRCRAFT],
    mesh: Mesh,
    mat: Option<Material>,
}

impl Downwash {
    pub fn new(tex: &Texture2D) -> Downwash {
        Downwash { mat: load(), mesh: Mesh { vertices: Vec::new(), indices: Vec::new(), texture: Some(tex.clone()) }, ..Downwash::still() }
    }

    fn still() -> Downwash {
        Downwash {
            all: Vec::new(),
            owed: [0.0; AIRCRAFT],
            seed: 1,
            blow: [Vec4::ZERO; AIRCRAFT],
            blow_y: Vec4::ZERO,
            ripple: [Vec4::ZERO; AIRCRAFT],
            mesh: Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None },
            mat: None,
        }
    }

    fn rnd(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / 16_777_216.0
    }

    /// One frame. `own` is this game's aircraft unless it is parked or gone.
    /// `soil`: colour of the bare ground.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, dt: f32, own: Option<Source>, others: impl Iterator<Item = Source>, eye: Vec3, sc: &Scene, tier: usize, soil: [f32; 3]) {
        let tier = tier.min(MOST.len() - 1);
        let mut from: [Option<Source>; AIRCRAFT] = [None; AIRCRAFT];
        from[0] = own;
        let slots = if tier == 0 { 2 } else { AIRCRAFT };
        for (s, slot) in others.filter(|s| s.pos.distance_squared(eye) < NEAR * NEAR).zip(&mut from[1..slots]) {
            *slot = Some(s);
        }
        let (was, was_ripple) = (self.blow, self.ripple);
        for (i, s) in from.iter().enumerate() {
            let f = s.and_then(|s| foot(&s, sc));
            // plants and water take a moment to follow
            let ease = 1.0 - (-6.0 * dt).exp();
            let wet = f.is_some_and(|f| f.kind == Ground::Water);
            let to = |on: bool, was: Vec4| match f.filter(|_| on) {
                Some(f) => Vec4::new(f.at.x, f.at.z, f.r, was.w + (f.force - was.w) * ease),
                None => was.truncate().extend(if was.w > 0.01 { was.w * (1.0 - ease) } else { 0.0 }),
            };
            (self.blow[i], self.ripple[i]) = (to(!wet, was[i]), to(wet, was_ripple[i]));
            let Some(f) = f else {
                self.owed[i] = 0.0;
                continue;
            };
            if !wet {
                self.blow_y[i] = f.at.y;
            }
            let share = SHARE[tier] * if i == 0 { 1.0 } else { 0.5 };
            self.owed[i] = (self.owed[i] + rate(f.kind) * f.force * share * dt).min(30.0);
            while self.owed[i] >= 1.0 {
                self.owed[i] -= 1.0;
                let p = self.birth(&f, sc.pal, soil);
                if self.all.len() < MOST[tier] {
                    self.all.push(p);
                }
            }
        }
        self.all.retain_mut(|p| {
            p.age += dt;
            if p.age >= p.life {
                return false;
            }
            p.v *= (-p.drag * dt).exp();
            p.v.y -= p.fall * dt;
            p.p += p.v * dt;
            let y = p.floor.unwrap_or_else(|| sc.terr.floor(p.p)) + if p.look == Look::Bit { 0.01 } else { 0.03 };
            if p.p.y < y || p.look == Look::Streak {
                p.p.y = y;
                if p.look == Look::Bit {
                    // lies there, or went into the water
                    p.v *= 0.2;
                    p.life = p.life.min(p.age + 0.15);
                }
                p.v.y = p.v.y.max(0.0);
            }
            true
        });
    }

    fn birth(&mut self, f: &Foot, pal: &Palette, soil: [f32; 3]) -> Particle {
        let (a, r, kind, x, y) = (self.rnd() * std::f32::consts::TAU, self.rnd(), self.rnd(), self.rnd(), self.rnd());
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let p = f.at + out * (f.r * (0.7 + 0.8 * r)) + Vec3::Y * 0.05;
        let floor = f.level.then_some(f.at.y);
        let v = out * (f.speed * (0.35 + 0.4 * x)) + f.drift;
        let k = f.size;
        let soil = match f.kind {
            // hard surfaces have grey dust whatever the ground around them is
            Ground::Dust(loose) if loose < 0.15 => Vec3::splat(0.45),
            Ground::Dust(loose) if voxel::active() => if loose > 0.8 { Vec3::new(0.80, 0.74, 0.52) } else { Vec3::new(0.50, 0.36, 0.25) },
            _ => Vec3::from(soil),
        };
        let puff = |col: Vec3, alpha: f32| Particle {
            look: Look::Puff,
            p,
            v: v + Vec3::Y * (0.25 + 0.5 * y),
            age: 0.0,
            life: 0.7 + 0.8 * y,
            size: (0.12 + 0.12 * r) * k,
            grow: (0.45 + 0.35 * x) * k,
            drag: 2.4,
            fall: -0.35,
            col,
            alpha,
            floor,
        };
        let streak = |col: Vec3, alpha: f32| Particle { look: Look::Streak, v: v * 1.2, life: 0.35 + 0.3 * y, size: 0.05 * k, grow: 0.10 * k, drag: 1.6, fall: 0.0, ..puff(col, alpha) };
        let bit = |col: Vec3, size: f32, up: f32| Particle {
            look: Look::Bit,
            v: v * (0.5 + 0.4 * y) + Vec3::Y * (up * (0.4 + 0.6 * x)),
            life: 0.5 + 0.6 * y,
            size: size * (0.7 + 0.6 * r) * k.max(0.7),
            grow: 0.0,
            drag: 1.0,
            fall: 6.0,
            ..puff(col, 0.95)
        };
        match f.kind {
            Ground::Snow => {
                let white = Vec3::new(0.95, 0.97, 1.0);
                if kind < 0.45 { puff(white, 0.40) } else if kind < 0.75 { streak(white, 0.38) } else { bit(Vec3::ONE, 0.009, 2.0) }
            }
            Ground::Water => {
                let white = Vec3::new(0.86, 0.93, 0.98);
                if kind < 0.35 { puff(white, 0.26) } else { bit(white, 0.012, 2.6) }
            }
            Ground::Grass => {
                let b = nature::biome(&pal.world);
                let blade = Vec3::from(b.fresh).lerp(Vec3::from(b.dry), 0.3 + 0.7 * r) * (0.8 + 0.5 * x);
                if kind < 0.35 { puff(soil.lerp(Vec3::from(b.dry), 0.5) * 1.2 + 0.08, 0.16) } else { Particle { fall: 3.0, ..bit(blade, 0.022, 2.2) } }
            }
            Ground::Dust(loose) => {
                // dust is paler than the ground it comes from
                let col = soil * 1.2 + 0.16;
                let thick = 0.14 + 0.32 * loose;
                if kind < 0.55 { puff(col, thick) } else if kind < 0.80 { streak(col, thick * 1.1) } else { bit(soil * 0.8, 0.008, 1.6) }
            }
        }
    }

    /// The plants near the ground bend away; none do on LOW.
    pub fn bend(&self, m: &Material, on: bool) {
        m.set_uniform_array("Blow", &if on { self.blow } else { [Vec4::ZERO; AIRCRAFT] });
        m.set_uniform("BlowY", self.blow_y);
    }

    pub fn ripples(&self, m: &Material) {
        m.set_uniform_array("Blow", &self.ripple);
    }

    /// In the 3D pass, after everything solid. `light`: sun and sky on it.
    pub fn draw(&mut self, cam: &Camera3D, light: Vec3, sees: impl Fn(Vec3, f32) -> bool) {
        let Some(mat) = self.mat.as_ref().filter(|_| !self.all.is_empty()) else { return };
        let (eye, fwd) = (cam.position, (cam.target - cam.position).normalize());
        let right = fwd.cross(cam.up).normalize_or(Vec3::X);
        let up = right.cross(fwd);
        let (vs, is) = (&mut self.mesh.vertices, &mut self.mesh.indices);
        (vs.clear(), is.clear());
        for p in &self.all {
            let k = p.age / p.life;
            let size = p.size + p.grow * p.age;
            // right in front of the lens a cloud would hide everything
            let depth = (p.p - eye).dot(fwd);
            let clear = ((depth - size) / 0.8).clamp(0.0, 1.0);
            let a = p.alpha * (k * 8.0).min(1.0) * (1.0 - k) * if p.look == Look::Bit { 1.5 } else { clear };
            if a < 0.01 || depth < 0.1 || !sees(p.p, size) {
                continue;
            }
            let flat = p.v.with_y(0.0);
            let (u, w, uv) = match p.look {
                Look::Puff => {
                    // every one turned another way
                    let (s, c) = (p.life * 40.0 + p.age * 0.6).sin_cos();
                    ((right * c + up * s) * size, (up * c - right * s) * size, (0.0, 1.0))
                }
                Look::Streak => {
                    let dir = flat.normalize_or(Vec3::X);
                    (dir * (size + 0.035 * flat.length()), Vec3::new(-dir.z, 0.0, dir.x) * size, (0.0, 1.0))
                }
                // the middle of the cloud is solid; long ones tumble
                Look::Bit => {
                    let (s, c) = (p.life * 40.0 + p.age * 14.0).sin_cos();
                    ((right * c + up * s) * size, (up * c - right * s) * (size * if size > 0.013 { 0.28 } else { 0.8 }), (0.45, 0.55))
                }
            };
            let c = p.col * light;
            let col = Color::new(c.x.min(1.0), c.y.min(1.0), c.z.min(1.0), a.min(1.0));
            let b = vs.len() as u16;
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let t = |v: f32| if v < 0.0 { uv.0 } else { uv.1 };
                vs.push(Vertex::new2(p.p + u * x + w * y, vec2(t(x), t(y)), col));
            }
            is.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        }
        if !vs.is_empty() {
            gl_use_material(mat);
            draw_mesh(&self.mesh);
            gl_use_default_material();
        }
    }
}

/// Born per second at full force.
fn rate(kind: Ground) -> f32 {
    match kind {
        Ground::Snow => 260.0,
        Ground::Water => 230.0,
        Ground::Grass => 90.0,
        Ground::Dust(loose) => 40.0 + 200.0 * loose,
    }
}

/// Soft particles over the finished world: they leave no depth behind.
fn load() -> Option<Material> {
    use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Comparison, Equation, PipelineParams};
    let params = MaterialParams {
        pipeline_params: PipelineParams {
            depth_write: false,
            depth_test: Comparison::LessOrEqual,
            color_blend: Some(BlendState::new(
                Equation::Add,
                BlendFactor::Value(BlendValue::SourceAlpha),
                BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
            )),
            ..Default::default()
        },
        ..Default::default()
    };
    let vertex = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying lowp vec4 color;
varying mediump vec2 uv;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    color = color0 / 255.0;
    uv = texcoord;
}"#;
    let fragment = r#"#version 100
varying lowp vec4 color;
varying mediump vec2 uv;
uniform sampler2D Texture;
void main() {
    gl_FragColor = color * texture2D(Texture, uv);
}"#;
    load_material(ShaderSource::Glsl { vertex, fragment }, params)
        .map_err(|e| eprintln!("downwash: material failed ({e:?})"))
        .ok()
}

/// For `shaders::check`.
#[cfg(not(target_arch = "wasm32"))]
pub fn check() {
    load();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat() -> Terrain {
        voxel::leave();
        set_active_map_bounds(-1000.0, -1430.0, 2000.0, 2000.0);
        Terrain { h: vec![0.0; 161 * 161] }
    }
    fn hovering(class: usize, y: f32) -> Source {
        let spec = &DRONE_SPECS[class];
        Source { pos: Vec3::new(300.0, y, 300.0), up: Vec3::Y, vel: Vec3::ZERO, class, rpm: (spec.mass * G / spec.max_thrust).sqrt() * spec.rated_v / NOMINAL_V }
    }
    fn force(s: Source, sc: &Scene) -> f32 {
        foot(&s, sc).map_or(0.0, |f| f.force)
    }

    #[test]
    fn more_thrust_and_less_height_stir_up_more() {
        let (t, pal) = (flat(), palette_for(crate::minigames::arena::DUNES));
        let sc = Scene { terr: &t, water: &[], boxes: &[], pal: &pal };
        let at = |y: f32| force(hovering(5, y), &sc);
        assert!(at(0.3) > at(2.0) && at(2.0) > at(4.0) && at(12.0) == 0.0, "{} {} {}", at(0.3), at(2.0), at(4.0));
        let big = force(hovering(8, 2.0), &sc);
        let small = force(hovering(0, 2.0), &sc);
        assert!(big > at(2.0) && small == 0.0, "{big} {small}");
        let idle = Source { rpm: RPM_IDLE / RPM_FULL, ..hovering(5, 0.3) };
        assert_eq!(force(idle, &sc), 0.0, "idling stirs nothing");
        assert_eq!(force(Source { class: FIRST_WING, ..hovering(5, 0.3) }, &sc), 0.0, "planes neither");
    }

    #[test]
    fn every_surface_is_known() {
        let t = flat();
        let water = [WaterRect { x: 300.0, z: 300.0, hx: 5.0, hz: 5.0, top: 1.0 }];
        let roof = [(Vec3::new(300.0, 5.0, 300.0), Vec3::splat(3.0))];
        let ws: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
        for w in &ws {
            let pal = palette_for(&w.world);
            let sc = |water, boxes| Scene { terr: &t, water, boxes, pal: &pal };
            assert_eq!(sc(&water, &[]).below(Vec3::new(300.0, 2.0, 300.0)).1, Ground::Water);
            assert_eq!(sc(&[], &roof).below(Vec3::new(300.0, 9.0, 300.0)), (8.0, Ground::Dust(ROOF), true));
            let open = sc(&[], &[]).below(Vec3::new(300.0, 2.0, 300.0));
            assert_eq!(open.1 == Ground::Snow, pal.snow, "{}", w.world);
            assert_eq!(open.0, 0.0);
        }
    }

    #[test]
    fn it_spreads_outward_and_stays_within_its_budget() {
        let t = flat();
        for (world, tier) in [(crate::minigames::arena::DUNES, 0), (crate::places::FROST, 2), (crate::places::FROST, 3), (crate::minigames::arena::LEA, 3)] {
            let pal = palette_for(world);
            let sc = Scene { terr: &t, water: &[], boxes: &[], pal: &pal };
            let mut w = Downwash::still();
            let full = Source { rpm: 1.0, ..hovering(8, 0.4) };
            let mut most = 0;
            for _ in 0..300 {
                w.step(1.0 / 60.0, Some(full), [full; 6].into_iter(), full.pos, &sc, tier, [0.4; 3]);
                most = most.max(w.all.len());
                assert!(w.all.iter().all(|p| p.p.y >= 0.0 && p.p.is_finite()));
            }
            assert!(most <= MOST[tier] && most > MOST[tier] / 3, "{world}: {most}");
            // away from below the quad
            let out = w.all.iter().filter(|p| (p.p - full.pos).with_y(0.0).dot(p.v) >= 0.0).count();
            assert!(out == w.all.len(), "{world}: {out} of {}", w.all.len());
            assert!(w.blow[0].w > 0.9);
            for _ in 0..120 {
                w.step(1.0 / 60.0, None, std::iter::empty(), full.pos, &sc, tier, [0.4; 3]);
            }
            assert!(w.all.is_empty() && w.blow == w.blow.map(|b| b.with_w(0.0)), "gone soon after");
        }
    }

    #[test]
    fn as_much_at_every_frame_rate() {
        let (t, pal) = (flat(), palette_for(crate::minigames::arena::DUNES));
        let sc = Scene { terr: &t, water: &[], boxes: &[], pal: &pal };
        let count = |hz: f32| {
            let mut w = Downwash::still();
            for _ in 0..(3.0 * hz) as usize {
                w.step(1.0 / hz, Some(hovering(5, 1.0)), std::iter::empty(), Vec3::ZERO, &sc, 2, [0.4; 3]);
            }
            w.all.len() as f32
        };
        let fine = count(240.0);
        assert!(fine > 30.0);
        for hz in [30.0, 60.0] {
            assert!((count(hz) / fine - 1.0).abs() < 0.2, "{} at {hz} fps, {fine} at 240", count(hz));
        }
    }
}
