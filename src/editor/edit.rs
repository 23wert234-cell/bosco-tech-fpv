//! The map editor's screen: camera, tools, panels. The game's own loop draws
//! the world and stands still meanwhile.
use super::kit::{self, COLORS, GROUPS, KINDS};
use super::map::*;
use super::ops::{self, Brush};
use super::shelf::{crafts_text, turn_rule, wrap, Rule};
use super::ui::{Ui, AMBER, DIM, GREEN, RED, TEXT};
use super::undo::{History, Touched};
use super::{generate, picture, store};
use crate::custom::MODES;
use crate::look::live;
use crate::pointer::Pointer;
use crate::places::custom as world;
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    None,
    Test,
    Close,
    /// the whole world anew: another landscape
    Remake,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    Select,
    Build,
    Ground,
    Paint,
    Course,
    Game,
}

const TOOLS: [(Tool, &str, &str); 6] = [
    (Tool::Select, "SELECT", "PICK, MOVE AND CHANGE WHAT STANDS ON THE MAP  [1]"),
    (Tool::Build, "BUILD", "PUT BUILDINGS, OBSTACLES AND TREES ON THE MAP  [2]"),
    (Tool::Ground, "GROUND", "HILLS, HOLLOWS, SLOPES AND WATER  [3]"),
    (Tool::Paint, "PAINT", "GRASS, ROADS, SAND, ROCK, SNOW  [4]"),
    (Tool::Course, "COURSE", "START AND GATES, IN THEIR ORDER  [5]"),
    (Tool::Game, "GAME", "NAME, RULES, WEATHER  [6]"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dig {
    Raise,
    Lower,
    Smooth,
    Level,
    Rough,
    Slope,
}

const DIGS: [(Dig, &str, &str); 6] = [
    (Dig::Raise, "RAISE", "HOLD THE BUTTON TO RAISE THE GROUND"),
    (Dig::Lower, "LOWER", "HOLD THE BUTTON TO DIG"),
    (Dig::Smooth, "SMOOTH", "TAKES EDGES OFF"),
    (Dig::Level, "FLATTEN", "MAKES IT AS HIGH AS WHERE YOU BEGIN"),
    (Dig::Rough, "ROUGHEN", "SMALL BUMPS"),
    (Dig::Slope, "SLOPE", "DRAG FROM ONE END OF AN EVEN SLOPE TO THE OTHER"),
];

enum Drag {
    None,
    /// looking around; the place where it began, to tell it from a click
    Look(Vec2),
    /// the point of the ground that stays under the pointer
    Pan(Vec3),
    Things { from: Vec2, was: Vec<Obj>, moved: bool },
    Frame(Vec2),
    Brush { height: f32, last: Vec2 },
    Slope(Vec2),
    Gate(usize),
    Pad,
}

/// What is wrong with a course; `true` if it cannot be flown like that.
pub type Fault = (String, bool);

const STEPS: [(f32, &str); 4] = [(0.0, "OFF"), (0.5, "0.5 M"), (1.0, "1 M"), (5.0, "5 M")];
/// seconds after a change until it is saved
const KEEP_AFTER: f64 = 12.0;

pub struct Edit {
    pub map: Map,
    pub file: String,
    hist: History,
    tool: Tool,
    pos: Vec3,
    yaw: f32,
    pitch: f32,
    /// where the camera was before it looked from the top
    before: Option<(Vec3, f32, f32)>,
    eye: Mat4,
    sel: Vec<usize>,
    gate: Option<usize>,
    /// what the pointer puts down
    held: Option<Obj>,
    group: usize,
    scatter: bool,
    adding: bool,
    placing_pad: bool,
    radius: f32,
    power: f32,
    soft: f32,
    dig: Dig,
    paint: u8,
    /// how ragged the edge of a paint is, 0..1
    ragged: f32,
    step: usize,
    drag: Drag,
    clip: Vec<Obj>,
    /// what is shown at the pointer now
    shown: Vec<Obj>,
    /// numbers of the objects left out of the world meanwhile
    hidden: bool,
    changed: Option<f64>,
    /// the player was told that it cannot be saved
    lost: bool,
    unsaved: bool,
    /// a new map whose landscape is still being chosen
    making: bool,
    remake: Option<f64>,
    ui: Ui,
    note: (String, f64, Color),
    scroll: f32,
    help: bool,
    leaving: Option<Act>,
    /// told to the main loop
    pub gates_new: bool,
    pub water_new: bool,
    pub pad_new: bool,
    faults: Vec<Fault>,
    faults_old: bool,
    tris: usize,
    cards: Option<Texture2D>,
    /// a stroke of the brush began
    stroke: Option<[usize; 4]>,
    /// the shadows are older than the last change, made then
    dark: Option<f64>,
    /// the pictures of the catalogue are being made: where to, and so far
    #[cfg(not(target_arch = "wasm32"))]
    shots: Option<(String, usize, Vec<u8>)>,
}

fn spot2(s: &Spot) -> Vec2 {
    vec2(s.x as f32, s.z as f32) * 0.01
}

fn cm(v: f32) -> i32 {
    (v * 100.0).round() as i32
}

fn ground_at(x: f32, z: f32) -> f32 {
    live::ground_at(x, z).unwrap_or(0.0)
}

/// How high a thing stands up, stacks included.
fn height(o: &Obj) -> f32 {
    let h = o.size[1] as f32 * 0.1;
    if matches!(o.kind, kit::CONTAINER | kit::TYRES) { h * o.n.max(1) as f32 } else { h }
}

/// The middle of its foot.
fn foot(o: &Obj, ground: &dyn Fn(f32, f32) -> f32) -> Vec3 {
    let (x, z) = (o.x as f32 * 0.01, o.z as f32 * 0.01);
    vec3(x, o.y as f32 * 0.01 + if o.ground { ground(x, z) } else { 0.0 }, z)
}

/// Into the frame of an object standing at `p`.
fn local(d: Vec3, yaw: u16) -> Vec3 {
    let (s, c) = radians(yaw).sin_cos();
    vec3(d.x * c - d.z * s, d.y, d.x * s + d.z * c)
}

fn outward(d: Vec3, yaw: u16) -> Vec3 {
    let (s, c) = radians(yaw).sin_cos();
    vec3(d.x * c + d.z * s, d.y, d.z * c - d.x * s)
}

/// Where a ray meets the box of an object.
fn ray_box(from: Vec3, dir: Vec3, o: &Obj, p: Vec3) -> Option<f32> {
    let (a, d) = (local(from - p, o.yaw), local(dir, o.yaw));
    let least = |v: f32| v.max(0.4);
    let half = vec2(least(o.size[0] as f32 * 0.05), least(o.size[2] as f32 * 0.05));
    let (lo, hi) = (vec3(-half.x, 0.0, -half.y), vec3(half.x, height(o).max(0.4), half.y));
    let (mut t0, mut t1) = (0.0f32, f32::MAX);
    for k in 0..3 {
        if d[k].abs() < 1e-7 {
            if a[k] < lo[k] || a[k] > hi[k] {
                return None;
            }
            continue;
        }
        let (u, v) = ((lo[k] - a[k]) / d[k], (hi[k] - a[k]) / d[k]);
        t0 = t0.max(u.min(v));
        t1 = t1.min(u.max(v));
    }
    (t0 <= t1).then_some(t0)
}

/// Is the course good to fly? `ground` gives the height of the ground.
pub fn check(m: &Map, ground: &dyn Fn(f32, f32) -> f32) -> Vec<Fault> {
    let mut v: Vec<Fault> = Vec::new();
    if !MODES[m.rules.mode as usize % MODES.len()].gates {
        return v;
    }
    match m.gates.len() {
        0 => v.push(("NO GATES YET: PRESS ADD GATES AND CLICK ON THE GROUND".into(), true)),
        1 => v.push(("ONE MORE GATE IS NEEDED FOR A RACE".into(), true)),
        _ => {}
    }
    let at: Vec<Vec3> = m.gates.iter().map(|g| vec3(g.x as f32 * 0.01, ground(g.x as f32 * 0.01, g.z as f32 * 0.01) + g.y as f32 * 0.01, g.z as f32 * 0.01)).collect();
    let hollow = |k: u8| matches!(k, kit::HALL | kit::RUIN | kit::GATEWAY | kit::TUNNEL | kit::BRIDGE | kit::HOOP | kit::CRANE | kit::CONTAINER | kit::FENCE | kit::PIPE | kit::WALL | kit::BARN);
    let edge = m.half() - 8.0;
    for (i, (g, p)) in m.gates.iter().zip(&at).enumerate() {
        let n = i + 1;
        if m.water_level().is_some_and(|w| p.y < w + 0.2) {
            v.push((format!("GATE {n} IS UNDER WATER"), true));
        }
        if p.x.abs() > edge || p.z.abs() > edge {
            v.push((format!("GATE {n} IS AT THE EDGE OF THE MAP"), false));
        }
        let mid = *p + Vec3::Y * 1.5;
        if let Some(o) = m.objects.iter().find(|o| {
            let d = local(mid - foot(o, ground), o.yaw);
            !hollow(o.kind) && d.x.abs() < o.size[0] as f32 * 0.05 && d.z.abs() < o.size[2] as f32 * 0.05 && d.y > 0.0 && d.y < height(o)
        }) {
            v.push((format!("GATE {n} STANDS IN A {}", kit::kind(o.kind).map_or("THING", |k| k.name)), true));
        }
        // the way on should be ahead of it
        if let Some(q) = at.get(i + 1) {
            let d = *q - *p;
            let (s, c) = radians(g.yaw).sin_cos();
            if d.length() < 5.0 {
                v.push((format!("GATES {n} AND {} ARE VERY CLOSE", n + 1), false));
            } else if (d.x * s + d.z * c) / d.length() < -0.6 {
                v.push((format!("GATE {n} LOOKS AWAY FROM GATE {}", n + 1), false));
            }
        }
    }
    if let (Some(pad), Some(g)) = (m.pad, m.gates.first()) {
        let d = spot2(g) - spot2(&pad);
        let (s, c) = radians(g.yaw).sin_cos();
        if d.x * s + d.y * c < 2.0 {
            v.push(("THE START IS NOT IN FRONT OF GATE 1".into(), true));
        }
    }
    let s = m.start();
    if m.water_level().is_some_and(|w| ground(s.0, s.1) < w + 0.1) {
        v.push(("THE START IS IN THE WATER: MOVE IT".into(), true));
    }
    v
}

/// Turns the gates so that each one stands across the way from the one
/// before to the next.
pub fn line_up(gates: &mut [Spot]) {
    for i in 0..gates.len() {
        if let Some(y) = across(gates, i) {
            gates[i].yaw = y;
        }
    }
}

fn across(g: &[Spot], i: usize) -> Option<u16> {
    let from = if i > 0 { (spot2(&g[i]) - spot2(&g[i - 1])).normalize_or_zero() } else { Vec2::ZERO };
    let to = if i + 1 < g.len() { (spot2(&g[i + 1]) - spot2(&g[i])).normalize_or_zero() } else { Vec2::ZERO };
    let d = if i == 0 { to } else { from + to };
    (d.length() > 0.05).then(|| tenths(d.x.atan2(d.y)))
}

impl Edit {
    pub fn open(file: String, map: Map) -> Edit {
        let (x, z, yaw) = map.start();
        let (s, c) = yaw.sin_cos();
        // behind the start and over it
        let y = map.ground(x, z).max(map.water_level().unwrap_or(LOW));
        let pos = vec3(x + s * 42.0, y + 26.0, z + c * 42.0);
        Edit {
            hist: History::new(&map),
            tris: world::triangles(&map),
            map, file, pos, yaw,
            tool: Tool::Select,
            pitch: -0.45,
            before: None,
            eye: Mat4::IDENTITY,
            sel: Vec::new(),
            gate: None,
            held: None,
            group: 2,
            scatter: false,
            adding: false,
            placing_pad: false,
            radius: 14.0,
            power: 0.5,
            soft: 0.8,
            dig: Dig::Raise,
            paint: ASPHALT,
            ragged: 0.25,
            step: 1,
            drag: Drag::None,
            clip: Vec::new(),
            shown: Vec::new(),
            hidden: false,
            changed: None,
            lost: false,
            unsaved: false,
            making: false,
            remake: None,
            ui: Ui::default(),
            note: (String::new(), 0.0, AMBER),
            scroll: 0.0,
            help: true,
            leaving: None,
            gates_new: true,
            water_new: false,
            pad_new: false,
            faults: Vec::new(),
            faults_old: true,
            cards: None,
            stroke: None,
            dark: None,
            #[cfg(not(target_arch = "wasm32"))]
            shots: None,
        }
    }

    /// A new map: the landscape is chosen first.
    pub fn create(name: String) -> Edit {
        let mut m = Map::new(0, generate::Spec { land: generate::HILLS, rough: 35, sea: 0, seed: 7, green: 45 });
        m.name = name;
        let mut e = Edit::open(String::new(), m);
        e.making = true;
        e.unsaved = true;
        e
    }

    fn say(&mut self, s: impl Into<String>, c: Color) {
        self.note = (s.into(), get_time() + 5.0, c);
    }

    /// Saves it if anything changed. False if that did not work.
    pub fn keep(&mut self) -> bool {
        self.changed = None;
        if !self.unsaved || self.making {
            return true;
        }
        if self.file.is_empty() {
            self.file = store::free(&self.map.name, &store::list().0);
        }
        match store::save(&self.file, &self.map) {
            Ok(()) => (self.unsaved, self.lost) = (false, false),
            // (it stays until something else is said)
            Err(t) => self.note = (t, f64::INFINITY, RED),
        }
        !self.unsaved
    }

    /// Before the editor is left: may it go? Not at once if the map could not
    /// be saved, but if the player asks a second time.
    pub fn may_go(&mut self) -> bool {
        let go = self.keep() || self.lost;
        if !go {
            self.lost = true;
            self.note.0 += "  -  EXIT AGAIN TO LEAVE WITHOUT SAVING";
        }
        go
    }

    /// Back on the screen after a test flight.
    pub fn resume(&mut self) {
        (self.gates_new, self.water_new, self.pad_new) = (true, false, true);
        self.drag = Drag::None;
        self.shown.clear();
        self.leaving = None;
    }

    /// Makes a step to undo of what changed and shows it.
    fn done(&mut self, what: &'static str) {
        if self.hist.commit(&self.map, what) {
            self.touched();
        }
    }

    fn touched(&mut self) {
        (self.unsaved, self.faults_old, self.lost) = (true, true, false);
        let now = get_time();
        // (the first change not yet saved, or somebody who builds without a
        // break would have nothing on the disk)
        self.changed.get_or_insert(now);
        self.dark = Some(now);
    }

    fn redraw(&mut self, t: Touched) {
        if let Some(a) = t.ground {
            world::show_ground(&self.map, a, false);
        }
        if t.objects || t.ground.is_some() {
            self.show(&[]);
        }
        if t.things {
            self.water_new = true;
            self.pad_new = true;
        }
        self.gates_new = true;
        self.touched();
    }

    /// Everything that stands there, but these.
    fn show(&mut self, leave: &[usize]) {
        world::show_objects(&self.map, leave);
        self.hidden = !leave.is_empty();
        self.tris = world::triangles(&self.map);
    }

    fn hold(&mut self, what: Vec<Obj>) {
        if self.shown != what {
            world::show_held(&what);
            self.shown = what;
        }
    }

    fn history(&mut self, back: bool) {
        if !matches!(self.drag, Drag::None) {
            return;
        }
        let r = if back { self.hist.undo(&mut self.map) } else { self.hist.redo(&mut self.map) };
        match r {
            Some((what, t)) => {
                self.sel.clear();
                self.gate = None;
                self.redraw(t);
                self.say(format!("{}: {what}", if back { "UNDONE" } else { "DONE AGAIN" }), GREEN);
            }
            None => self.say(if back { "NOTHING TO UNDO" } else { "NOTHING TO DO AGAIN" }, AMBER),
        }
    }

    // ---- where the pointer is ----

    fn forward(&self) -> Vec3 {
        crate::photo_dir(self.yaw, self.pitch)
    }

    fn ray(&self) -> Vec3 {
        let (mx, my) = mouse_position();
        let (f, a) = (self.forward(), screen_width() / screen_height());
        let r = f.cross(Vec3::Y).normalize_or(Vec3::X);
        let u = r.cross(f);
        let t = (FOV * 0.5).tan();
        (f + r * ((mx / screen_width() * 2.0 - 1.0) * t * a) + u * ((1.0 - my / screen_height() * 2.0) * t)).normalize()
    }

    fn on_ground(&self, d: Vec3) -> Option<Vec3> {
        let half = self.map.half();
        let over = |t: f32| {
            let p = self.pos + d * t;
            p.y - ground_at(p.x, p.z)
        };
        let (mut t, mut last) = (0.0, 0.0);
        while t < 4000.0 {
            let o = over(t);
            if o < 0.0 {
                let (mut a, mut b) = (last, t);
                for _ in 0..18 {
                    let m = (a + b) * 0.5;
                    if over(m) < 0.0 { b = m } else { a = m }
                }
                let p = self.pos + d * b;
                return (p.x.abs() <= half && p.z.abs() <= half).then_some(p);
            }
            last = t;
            t += (o * 0.35).clamp(0.4, 40.0);
        }
        None
    }

    fn thing_at(&self, d: Vec3) -> Option<(usize, f32)> {
        let far = self.on_ground(d).map_or(f32::MAX, |p| (p - self.pos).length() + 0.6);
        self.map.objects.iter().enumerate().filter_map(|(i, o)| ray_box(self.pos, d, o, foot(o, &ground_at)).map(|t| (i, t))).filter(|h| h.1 < far).min_by(|a, b| a.1.total_cmp(&b.1))
    }

    fn gate_at(&self) -> Option<usize> {
        let m = Vec2::from(mouse_position());
        let near = |p: Vec3| self.project(p).map(|q| (q - m).length());
        self.map.gates.iter().enumerate().filter_map(|(i, g)| {
            let p = vec3(g.x as f32 * 0.01, ground_at(g.x as f32 * 0.01, g.z as f32 * 0.01) + g.y as f32 * 0.01, g.z as f32 * 0.01);
            let (a, b) = (near(p + Vec3::Y * 1.5)?, near(p + Vec3::Y * 4.6)?);
            let size = (self.project(p + Vec3::Y * 3.0)? - self.project(p)?).length().max(16.0);
            let d = a.min(b);
            (d < size).then_some((i, d))
        }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|h| h.0)
    }

    /// On the screen; `None` behind the camera.
    fn project(&self, p: Vec3) -> Option<Vec2> {
        let q = self.eye * p.extend(1.0);
        (q.w > 0.1).then(|| vec2((q.x / q.w * 0.5 + 0.5) * screen_width(), (0.5 - q.y / q.w * 0.5) * screen_height()))
    }

    fn line(&self, a: Vec3, b: Vec3, w: f32, c: Color) {
        let (mut p, mut q) = (self.eye * a.extend(1.0), self.eye * b.extend(1.0));
        if p.w < 0.1 && q.w < 0.1 {
            return;
        }
        // cut what is behind the camera
        if p.w < 0.1 {
            p = p.lerp(q, (0.1 - p.w) / (q.w - p.w));
        } else if q.w < 0.1 {
            q = q.lerp(p, (0.1 - q.w) / (p.w - q.w));
        }
        let to = |v: Vec4| vec2((v.x / v.w * 0.5 + 0.5) * screen_width(), (0.5 - v.y / v.w * 0.5) * screen_height());
        let (p, q) = (to(p), to(q));
        draw_line(p.x, p.y, q.x, q.y, w, c);
    }

    fn snap(&self, p: Vec2) -> Vec2 {
        let s = STEPS[self.step].0;
        let p = if s > 0.0 { (p / s).round() * s } else { p };
        let e = self.map.half() - 1.0;
        p.clamp(vec2(-e, -e), vec2(e, e))
    }

    // ---- every frame, before the world is drawn ----

    /// Keys, camera and tools. `cam` becomes the editor's.
    pub fn step(&mut self, cam: &mut Camera3D, dt: f32) {
        let typing = self.ui.typing();
        self.look_around(dt, typing);
        #[cfg(not(target_arch = "wasm32"))]
        self.card_view();
        let f = self.forward();
        (cam.position, cam.target, cam.up, cam.fovy) = (self.pos, self.pos + f, Vec3::Y, FOV);
        self.eye = Mat4::perspective_rh_gl(FOV, screen_width() / screen_height(), 0.1, 6500.0) * Mat4::look_at_rh(self.pos, self.pos + f, Vec3::Y);
        if self.leaving.is_some() || self.making {
            live::shadows_stop();
            return;
        }
        live::shadows_step();
        if self.dark.is_some_and(|t| get_time() > t + 0.35) && matches!(self.drag, Drag::None) {
            self.dark = None;
            world::show_shadows(&self.map);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.shots.is_some() {
            return;
        }
        if !typing {
            self.keys();
        }
        self.tools(dt);
        if self.changed.is_some_and(|t| get_time() > t + KEEP_AFTER) && matches!(self.drag, Drag::None) && !typing {
            self.keep();
        }
        if self.faults_old && matches!(self.drag, Drag::None) {
            self.faults_old = false;
            self.faults = check(&self.map, &ground_at);
        }
    }

    /// For `TRYP_MAP=cards:<file.png>`: takes the pictures of the catalogue,
    /// everything on a meadow, and ends the game.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn cards_to(file: String) -> Edit {
        let mut m = Map::new(0, generate::Spec { seed: 3, ..Default::default() });
        (m.rules.tod, m.objects) = (1, Vec::new());
        m.h.fill(0);
        let mut e = Edit::open("cards".into(), m);
        e.shots = Some((file, 0, vec![0; CARDS * CARDS * (CARD.0 * CARD.1) as usize * 3]));
        e
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn card_view(&mut self) {
        let Some((_, n, _)) = &self.shots else { return };
        let o = kit::fresh(KINDS[(n / 4).min(KINDS.len() - 1)].id);
        let o = Obj { yaw: if kit::whole(o.kind) && !kit::is_plant(o.kind) { 2150 } else { 350 }, style: (o.kind == kit::HOUSE) as u8, ..o };
        let (w, h, d) = (o.size[0] as f32 * 0.1, height(&o), o.size[2] as f32 * 0.1);
        let r = vec3(w, h, d).length() * 0.5;
        (self.yaw, self.pitch) = (0.0, if h > 25.0 { 0.02 } else { -0.28 });
        // (the frame is 4:3 in the middle of the screen)
        let far = r / (FOV * 0.5).tan() * if h > w.max(d) { 1.12 } else { 0.98 };
        self.pos = vec3(0.0, h * 0.48, 0.0) - self.forward() * far;
        self.pos.y = self.pos.y.max(0.6);
        self.hold(vec![o]);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn next_card(&mut self) {
        let Some((file, n, all)) = &mut self.shots else { return };
        *n += 1;
        if *n % 4 != 3 {
            return;
        }
        let i = *n / 4;
        let img = get_screen_data();
        let (w, h) = (img.width as usize, img.height as usize);
        let (cw, ch) = (CARD.0 as usize, CARD.1 as usize);
        let side = h * 4 / 3;
        for y in 0..ch {
            for x in 0..cw {
                let (xs, ys) = ((w - side) / 2 + x * side / cw..(w - side) / 2 + (x + 1) * side / cw, y * h / ch..(y + 1) * h / ch);
                let k = xs.len() * ys.len();
                for c in 0..3 {
                    let sum: usize = ys.clone().flat_map(|y| xs.clone().map(move |x| (y, x))).map(|(y, x)| img.bytes[((h - 1 - y) * w + x) * 4 + c] as usize).sum();
                    all[((i / CARDS * ch + y) * cw * CARDS + i % CARDS * cw + x) * 3 + c] = (sum / k) as u8;
                }
            }
        }
        if i + 1 == KINDS.len() {
            let rows = KINDS.len().div_ceil(CARDS) * ch;
            let bytes = all[..rows * cw * CARDS * 3].chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect::<Vec<u8>>().chunks_exact(cw * CARDS * 4).rev().flatten().copied().collect();
            Image { bytes, width: (cw * CARDS) as u16, height: rows as u16 }.export_png(file);
            std::process::exit(0);
        }
    }

    fn look_around(&mut self, dt: f32, typing: bool) {
        let mouse = Vec2::from(mouse_position());
        let half = self.map.half() + 250.0;
        let k = |c: KeyCode| if !typing && is_key_down(c) { 1.0f32 } else { 0.0 };
        let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
        let up = (self.pos.y - ground_at(self.pos.x, self.pos.z)).max(4.0);
        let speed = (up * 0.9).clamp(9.0, 160.0) * if is_key_down(KeyCode::LeftShift) { 3.0 } else { 1.0 };
        if !ctrl {
            let d = [k(KeyCode::W) - k(KeyCode::S), k(KeyCode::D) - k(KeyCode::A), k(KeyCode::E) - k(KeyCode::Q)];
            self.pos = crate::photo_move(self.pos, self.yaw, d[0], d[1], d[2], speed, dt);
        }
        if self.sel.is_empty() {
            self.yaw += (k(KeyCode::Left) - k(KeyCode::Right)) * 1.5 * dt;
            self.pitch += (k(KeyCode::Up) - k(KeyCode::Down)) * 1.2 * dt;
        }
        let over = self.ui.over();
        if matches!(self.drag, Drag::None) && !over {
            if is_mouse_button_pressed(MouseButton::Right) {
                self.drag = Drag::Look(mouse);
            } else if is_mouse_button_pressed(MouseButton::Middle) {
                if let Some(p) = self.on_ground(self.ray()) {
                    self.drag = Drag::Pan(p);
                }
            }
        }
        match self.drag {
            Drag::Look(from) => {
                if is_mouse_button_down(MouseButton::Right) {
                    let d = mouse_delta_position() * vec2(screen_width(), screen_height()) * 0.5;
                    self.yaw += d.x * 0.0045;
                    self.pitch += d.y * 0.0045;
                } else {
                    self.drag = Drag::None;
                    // a click without a move lets go of what is held
                    if (mouse - from).length() < 5.0 {
                        self.let_go();
                    }
                }
            }
            Drag::Pan(p) => {
                if is_mouse_button_down(MouseButton::Middle) {
                    // the same height under the pointer
                    let d = self.ray();
                    if d.y < -0.02 {
                        let q = self.pos + d * ((p.y - self.pos.y) / d.y).clamp(0.0, 3000.0);
                        self.pos += vec3(p.x - q.x, 0.0, p.z - q.z);
                    }
                } else {
                    self.drag = Drag::None;
                }
            }
            _ => {}
        }
        let wheel = mouse_wheel().1;
        if wheel.abs() > 0.01 && !over {
            let d = self.ray();
            let far = self.on_ground(d).map_or(60.0, |p| (p - self.pos).length());
            self.pos += d * (far * 0.16).clamp(1.0, 90.0) * wheel.signum();
        }
        self.pitch = self.pitch.clamp(-1.55, 1.2);
        self.pos = self.pos.clamp(vec3(-half, LOW, -half), vec3(half, 900.0, half));
        self.pos.y = self.pos.y.max(ground_at(self.pos.x, self.pos.z) + 1.0);
    }

    /// Step by step: what is held, what is picked.
    fn let_go(&mut self) {
        if self.held.is_some() || self.adding || self.placing_pad {
            (self.held, self.adding, self.placing_pad) = (None, false, false);
        } else {
            self.sel.clear();
            self.gate = None;
        }
    }

    fn keys(&mut self) {
        let hit = is_key_pressed;
        let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
        let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        if ctrl {
            if hit(KeyCode::Z) {
                self.history(!shift);
            } else if hit(KeyCode::Y) {
                self.history(false);
            } else if hit(KeyCode::D) {
                self.copy_down();
            } else if hit(KeyCode::C) {
                self.clip = self.picked();
            } else if hit(KeyCode::V) {
                let c = self.clip.clone();
                self.put_copies(c);
            } else if hit(KeyCode::S) {
                self.unsaved = true;
                self.keep();
                if !self.unsaved {
                    self.say("SAVED", GREEN);
                }
            }
            return;
        }
        for (i, k) in [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4, KeyCode::Key5, KeyCode::Key6].into_iter().enumerate() {
            if hit(k) {
                self.choose(TOOLS[i].0);
            }
        }
        if hit(KeyCode::F5) {
            self.leaving = Some(Act::Test);
        }
        if hit(KeyCode::Escape) {
            self.let_go();
        }
        if hit(KeyCode::Delete) || hit(KeyCode::Backspace) {
            self.delete();
        }
        if hit(KeyCode::R) {
            self.turn(if shift { -150 } else { 150 });
        }
        if hit(KeyCode::G) {
            self.step = (self.step + 1) % STEPS.len();
            self.say(format!("SNAP: {}", STEPS[self.step].1), GREEN);
        }
        if hit(KeyCode::T) {
            self.top();
        }
        if hit(KeyCode::F) {
            self.focus();
        }
        if hit(KeyCode::H) {
            self.help = !self.help;
        }
        let up = hit(KeyCode::PageUp) as i32 - hit(KeyCode::PageDown) as i32;
        if up != 0 {
            self.lift(up * 50);
        }
        let by = vec2((hit(KeyCode::Right) as i32 - hit(KeyCode::Left) as i32) as f32, (hit(KeyCode::Down) as i32 - hit(KeyCode::Up) as i32) as f32);
        if by != Vec2::ZERO && !self.sel.is_empty() {
            // along the axis nearest to how one looks at it
            let q = (self.yaw / (PI * 0.5)).round() * PI * 0.5;
            let (s, c) = q.sin_cos();
            let d = vec2(by.x * c + by.y * s, by.y * c - by.x * s) * STEPS[self.step].0.max(0.1);
            for &i in &self.sel {
                let o = &mut self.map.objects[i];
                (o.x, o.z) = (o.x + cm(d.x), o.z + cm(d.y));
            }
            self.map.tidy();
            self.show(&[]);
            self.done("MOVE");
        }
        let grow = hit(KeyCode::RightBracket) as i32 - hit(KeyCode::LeftBracket) as i32;
        if grow != 0 {
            self.radius = (self.radius * 1.25f32.powi(grow)).clamp(3.0, 80.0);
        }
    }

    fn choose(&mut self, t: Tool) {
        self.tool = t;
        (self.held, self.adding, self.placing_pad) = (None, false, false);
        self.scroll = 0.0;
        if t != Tool::Select {
            self.sel.clear();
        }
        if t != Tool::Course {
            self.gate = None;
        }
        if t == Tool::Course && self.map.gates.is_empty() {
            self.adding = true;
        }
    }

    /// Down from above, and back.
    fn top(&mut self) {
        if let Some(b) = self.before.take() {
            (self.pos, self.yaw, self.pitch) = b;
            return;
        }
        self.before = Some((self.pos, self.yaw, self.pitch));
        let at = self.on_ground(self.forward()).unwrap_or(self.pos);
        self.pos = vec3(at.x, at.y + 150.0, at.z);
        (self.yaw, self.pitch) = ((self.yaw / (PI * 0.5)).round() * PI * 0.5, -1.55);
    }

    fn focus(&mut self) {
        let at = if let Some(o) = self.sel.first().map(|&i| self.map.objects[i]) {
            (foot(&o, &ground_at) + Vec3::Y * height(&o) * 0.5, height(&o).max(o.size[0].max(o.size[2]) as f32 * 0.1))
        } else if let Some(g) = self.gate.map(|i| self.map.gates[i]) {
            let p = spot2(&g);
            (vec3(p.x, ground_at(p.x, p.y) + g.y as f32 * 0.01 + 2.0, p.y), 5.0)
        } else {
            let (x, z, _) = self.map.start();
            (vec3(x, ground_at(x, z), z), 8.0)
        };
        self.pos = at.0 - self.forward() * (at.1 * 1.6 + 8.0);
    }

    fn picked(&self) -> Vec<Obj> {
        self.sel.iter().map(|&i| self.map.objects[i]).collect()
    }

    fn drop_gate(&mut self, i: usize) {
        self.map.gates.remove(i);
        // (still held, the next one would jump to the pointer)
        self.drag = Drag::None;
    }

    fn delete(&mut self) {
        if let Some(i) = self.gate.take() {
            self.drop_gate(i);
            self.gates_new = true;
            self.done("DELETE A GATE");
        } else if !self.sel.is_empty() {
            let gone = std::mem::take(&mut self.sel);
            let mut i = 0;
            self.map.objects.retain(|_| {
                i += 1;
                !gone.contains(&(i - 1))
            });
            self.show(&[]);
            self.done("DELETE");
        }
    }

    fn turn(&mut self, by: i32) {
        let to = |y: u16| (y as i32 + by).rem_euclid(3600) as u16;
        if let Some(o) = &mut self.held {
            o.yaw = to(o.yaw);
        } else if let Some(i) = self.gate {
            self.map.gates[i].yaw = to(self.map.gates[i].yaw);
            self.gates_new = true;
            self.done("TURN A GATE");
        } else if !self.sel.is_empty() {
            self.turn_picked(by);
            self.show(&[]);
            self.done("TURN");
        }
    }

    /// Together around their middle.
    fn turn_picked(&mut self, by: i32) {
        let n = self.sel.len() as f32;
        let mid = self.sel.iter().map(|&i| vec2(self.map.objects[i].x as f32, self.map.objects[i].z as f32)).sum::<Vec2>() / n;
        let (s, c) = (by as f32 * 0.1).to_radians().sin_cos();
        for &i in &self.sel {
            let o = &mut self.map.objects[i];
            o.yaw = (o.yaw as i32 + by).rem_euclid(3600) as u16;
            if n > 1.0 {
                let d = vec2(o.x as f32, o.z as f32) - mid;
                (o.x, o.z) = ((mid.x + d.x * c + d.y * s).round() as i32, (mid.y + d.y * c - d.x * s).round() as i32);
            }
        }
    }

    fn lift(&mut self, by: i32) {
        if let Some(o) = &mut self.held {
            o.y = (o.y + by).clamp(-2000, 50_000);
        } else if let Some(i) = self.gate {
            let g = &mut self.map.gates[i];
            g.y = (g.y + by).clamp(0, 20_000);
            self.gates_new = true;
            self.done("LIFT A GATE");
        } else if !self.sel.is_empty() {
            for &i in &self.sel {
                self.map.objects[i].y += by;
            }
            self.map.tidy();
            self.show(&[]);
            self.done("LIFT");
        }
    }

    /// Is there room for these too?
    fn room(&mut self, more: &[Obj]) -> bool {
        let tris: usize = more.iter().map(world::cost).sum();
        let plants = more.iter().filter(|o| kit::is_plant(o.kind)).count();
        let full = if self.map.objects.len() + more.len() > MAX_OBJECTS {
            "THE MAP HOLDS NO MORE OBJECTS"
        } else if plants > 0 && self.map.plants() + plants > MAX_PLANTS {
            "THE MAP HOLDS NO MORE TREES AND ROCKS"
        } else if self.tris + tris > MAX_TRIS {
            "THE BUDGET IS USED UP: DELETE SOMETHING TO KEEP THE MAP FAST"
        } else {
            return true;
        };
        self.say(full, RED);
        false
    }

    fn copy_down(&mut self) {
        let c = self.picked();
        self.put_copies(c);
    }

    fn put_copies(&mut self, mut c: Vec<Obj>) {
        if c.is_empty() || !self.room(&c) {
            return;
        }
        // beside the first ones
        let wide = c.iter().map(|o| o.size[0].min(300)).max().unwrap_or(20) as i32 * 10 + 100;
        for o in &mut c {
            o.x += wide;
        }
        let n = self.map.objects.len();
        self.map.objects.extend(c);
        self.map.tidy();
        self.sel = (n..self.map.objects.len()).collect();
        self.gate = None;
        self.tool = Tool::Select;
        self.show(&[]);
        self.done("COPY");
    }

    // ---- tools ----

    fn tools(&mut self, dt: f32) {
        let over = self.ui.over();
        let mouse = Vec2::from(mouse_position());
        let press = is_mouse_button_pressed(MouseButton::Left) && !over && matches!(self.drag, Drag::None);
        let down = is_mouse_button_down(MouseButton::Left);
        let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        let idle = matches!(self.drag, Drag::None);
        let ray = self.ray();
        let at = if over && idle { None } else { self.on_ground(ray) };
        // a drag goes on wherever the pointer is
        match std::mem::replace(&mut self.drag, Drag::None) {
            Drag::Things { from, was, moved } => {
                if !down {
                    if moved {
                        self.hold(Vec::new());
                        self.show(&[]);
                        self.done("MOVE");
                    }
                    return;
                }
                let mut now = was.clone();
                let mut far = moved;
                if let Some(p) = at {
                    let first = vec2(was[0].x as f32, was[0].z as f32) * 0.01;
                    let to = self.snap(first + vec2(p.x, p.z) - from);
                    let d = to - first;
                    far |= (vec2(p.x, p.z) - from).length() > 0.3;
                    for o in &mut now {
                        (o.x, o.z) = (o.x + cm(d.x), o.z + cm(d.y));
                    }
                }
                if far {
                    if !moved {
                        let sel = self.sel.clone();
                        self.show(&sel);
                    }
                    if at.is_some() {
                        for (&i, o) in self.sel.iter().zip(&now) {
                            self.map.objects[i] = *o;
                        }
                        self.map.tidy();
                    }
                    let held = self.picked();
                    self.hold(held);
                }
                self.drag = Drag::Things { from, was, moved: far };
                return;
            }
            Drag::Frame(a) => {
                if down {
                    self.drag = Drag::Frame(a);
                    return;
                }
                if (mouse - a).length() > 6.0 {
                    let (lo, hi) = (a.min(mouse), a.max(mouse));
                    let new: Vec<usize> = (0..self.map.objects.len()).filter(|&i| {
                        let o = &self.map.objects[i];
                        self.project(foot(o, &ground_at) + Vec3::Y * height(o) * 0.5).is_some_and(|p| p.cmpge(lo).all() && p.cmple(hi).all())
                    }).collect();
                    if shift {
                        self.sel.extend(new.iter().filter(|i| !self.sel.contains(i)).copied().collect::<Vec<_>>());
                    } else {
                        self.sel = new;
                    }
                }
                return;
            }
            Drag::Brush { height, last } => {
                if !down {
                    if let Some(a) = self.stroke.take() {
                        world::show_ground(&self.map, a, false);
                        if self.tool == Tool::Ground {
                            self.show(&[]);
                            self.gates_new = true;
                        }
                    }
                    if self.tool == Tool::Build {
                        self.show(&[]);
                    }
                    self.done(match self.tool {
                        Tool::Ground => "GROUND",
                        Tool::Paint => "PAINT",
                        _ => "PLANT",
                    });
                    return;
                }
                let mut last = last;
                if let Some(p) = at {
                    last = self.brush(p, height, last, dt);
                }
                self.drag = Drag::Brush { height, last };
                return;
            }
            Drag::Slope(a) => {
                if down {
                    self.drag = Drag::Slope(a);
                } else if let Some(p) = at {
                    if let Some(area) = ops::ramp(&mut self.map, (a.x, a.y), (p.x, p.z), self.radius) {
                        world::show_ground(&self.map, area, false);
                        self.show(&[]);
                        self.gates_new = true;
                        self.done("SLOPE");
                    }
                }
                return;
            }
            Drag::Gate(i) => {
                if !down {
                    self.done("MOVE A GATE");
                    return;
                }
                if let (Some(p), Some(_)) = (at, self.map.gates.get(i)) {
                    let q = self.snap(vec2(p.x, p.z));
                    (self.map.gates[i].x, self.map.gates[i].z) = (cm(q.x), cm(q.y));
                    self.map.tidy();
                    self.gates_new = true;
                }
                self.drag = Drag::Gate(i);
                return;
            }
            Drag::Pad => {
                if !down {
                    self.done("MOVE THE START");
                    return;
                }
                if let Some(p) = at {
                    self.pad_to(p);
                }
                self.drag = Drag::Pad;
                return;
            }
            other => self.drag = other,
        }
        match self.tool {
            Tool::Select => {
                if press {
                    let ground = at.map(|p| vec2(p.x, p.z));
                    match self.thing_at(ray) {
                        Some((i, _)) => {
                            if shift {
                                match self.sel.iter().position(|&s| s == i) {
                                    Some(k) => _ = self.sel.remove(k),
                                    None => self.sel.push(i),
                                }
                            } else if !self.sel.contains(&i) {
                                self.sel = vec![i];
                            }
                            if let (Some(from), false) = (ground, self.sel.is_empty()) {
                                self.drag = Drag::Things { from, was: self.picked(), moved: false };
                            }
                        }
                        None => match self.gate_at() {
                            // a gate belongs to another tool: go there
                            Some(i) => {
                                self.choose(Tool::Course);
                                self.adding = false;
                                self.gate = Some(i);
                                self.drag = Drag::Gate(i);
                            }
                            None => {
                                if !shift {
                                    self.sel.clear();
                                }
                                self.drag = Drag::Frame(mouse);
                            }
                        },
                    }
                }
                self.hold(Vec::new());
            }
            Tool::Build => {
                let Some(mut o) = self.held else {
                    // nothing in the hand: pick what is there
                    self.hold(Vec::new());
                    if press {
                        if let Some((i, _)) = self.thing_at(ray) {
                            self.tool = Tool::Select;
                            self.sel = vec![i];
                        }
                    }
                    return;
                };
                if self.scatter && kit::is_plant(o.kind) {
                    self.hold(Vec::new());
                    if press && at.is_some() {
                        self.drag = Drag::Brush { height: 0.0, last: Vec2::splat(f32::MAX) };
                    }
                    return;
                }
                let Some(p) = at else {
                    self.hold(Vec::new());
                    return;
                };
                // onto the roof of what is under the pointer
                let mut q = vec2(p.x, p.z);
                let mut on = 0;
                if !kit::is_plant(o.kind) {
                    if let Some((i, t)) = self.thing_at(ray) {
                        let below = self.map.objects[i];
                        let hit = self.pos + ray * t;
                        let top = foot(&below, &ground_at).y + height(&below);
                        if !kit::is_plant(below.kind) && (hit.y - top).abs() < 0.05 {
                            q = vec2(hit.x, hit.z);
                            let s = self.snap(q);
                            on = cm(top - ground_at(s.x, s.y));
                        }
                    }
                }
                let q = self.snap(q);
                (o.x, o.z, o.y) = (cm(q.x), cm(q.y), o.y + on);
                self.hold(vec![o]);
                if press && self.room(&[o]) {
                    self.map.objects.push(o);
                    self.map.tidy();
                    self.show(&[]);
                    self.done("BUILD");
                    if kit::is_plant(o.kind) {
                        // no two trees are the same
                        let h = self.held.as_mut().unwrap();
                        h.yaw = (h.yaw + 1370) % 3600;
                    }
                }
            }
            Tool::Ground | Tool::Paint => {
                self.hold(Vec::new());
                if let (true, Some(p)) = (press, at) {
                    ops::begin();
                    self.drag = if self.tool == Tool::Ground && self.dig == Dig::Slope { Drag::Slope(vec2(p.x, p.z)) } else { Drag::Brush { height: p.y, last: vec2(p.x, p.z) } };
                }
            }
            Tool::Course => {
                self.hold(Vec::new());
                if !press {
                    return;
                }
                if self.placing_pad {
                    if let Some(p) = at {
                        self.pad_to(p);
                        self.placing_pad = false;
                        self.done("MOVE THE START");
                    }
                } else if let (true, None) = (self.adding, self.gate_at()) {
                    if let Some(p) = at {
                        self.add_gate(p);
                    }
                } else if let Some(i) = self.gate_at() {
                    self.gate = Some(i);
                    self.drag = Drag::Gate(i);
                } else {
                    self.gate = None;
                    let (x, z, _) = self.map.start();
                    if at.is_some_and(|p| vec2(p.x - x, p.z - z).length() < 3.0) {
                        self.drag = Drag::Pad;
                    }
                }
            }
            Tool::Game => self.hold(Vec::new()),
        }
    }

    fn pad_to(&mut self, p: Vec3) {
        let q = self.snap(vec2(p.x, p.z));
        // it looks at the first gate, or as before
        let yaw = match self.map.gates.first() {
            Some(g) => {
                let d = spot2(g) - q;
                (-d.x).atan2(-d.y)
            }
            None => self.map.start().2,
        };
        self.map.pad = Some(Spot { x: cm(q.x), z: cm(q.y), yaw: tenths(yaw), ..Default::default() });
        self.map.tidy();
        self.pad_new = true;
    }

    fn add_gate(&mut self, p: Vec3) {
        if self.map.gates.len() >= MAX_GATES {
            self.say("NO MORE GATES FIT IN A COURSE", RED);
            return;
        }
        let q = self.snap(vec2(p.x, p.z));
        let g = &mut self.map.gates;
        // the one before turns with the way, if nobody turned it by hand
        let last = g.len();
        let by_itself = last > 0 && (last == 1 || across(g, last - 1) == Some(g[last - 1].yaw));
        let (y, kind) = g.last().map_or((100, 0), |l| (l.y, l.kind));
        // the first one looks the way one looks
        let yaw = tenths(self.yaw + PI);
        g.push(Spot { x: cm(q.x), y, z: cm(q.y), yaw, kind });
        if let Some(y) = across(g, last) {
            g[last].yaw = y;
        }
        if by_itself {
            if let Some(y) = across(g, last - 1) {
                g[last - 1].yaw = y;
            }
        }
        self.gate = Some(last);
        self.map.tidy();
        (self.gates_new, self.pad_new) = (true, true);
        self.done("ADD A GATE");
    }

    /// One moment of a brush; where it was last.
    fn brush(&mut self, p: Vec3, height: f32, last: Vec2, dt: f32) -> Vec2 {
        let b = Brush { x: p.x, z: p.z, r: self.radius, soft: self.soft, power: (dt * 5.0 * self.power).min(0.5) };
        let q = vec2(p.x, p.z);
        let seed = (self.hist.left().0 as u32).wrapping_mul(97);
        let m = &mut self.map;
        let area = match self.tool {
            Tool::Paint => ops::paint(m, &Brush { soft: self.ragged, ..b }, self.paint, 11),
            Tool::Build => {
                if last.x < f32::MAX && (q - last).length() < self.radius * 0.35 {
                    return last;
                }
                self.sow(q);
                return q;
            }
            _ => match self.dig {
                Dig::Raise => ops::raise(m, &b, 2.4),
                Dig::Lower => ops::raise(m, &b, -2.4),
                Dig::Smooth => ops::smooth(m, &Brush { power: (dt * 14.0 * self.power).min(1.0), ..b }),
                Dig::Level => ops::flatten(m, &b, height),
                Dig::Rough => ops::noise(m, &b, seed),
                Dig::Slope => None,
            },
        };
        if let Some(a) = area {
            self.stroke = super::undo::join(self.stroke, Some(a));
            world::show_ground(&self.map, a, true);
            self.gates_new |= self.tool == Tool::Ground;
        }
        q
    }

    /// Plants under the brush, not too close to each other.
    fn sow(&mut self, q: Vec2) {
        let Some(o) = self.held else { return };
        let usual = o.size;
        let gap = (usual[0] as f32 * 0.1 * 0.75).max(1.2);
        let n = ((self.radius / gap).powi(2) * 0.25 * (0.3 + self.power)).ceil().min(40.0) as usize;
        let mut r = (get_time() * 1000.0) as u32 | 1;
        let mut dice = || {
            r ^= r << 13;
            r ^= r >> 17;
            r ^= r << 5;
            (r & 0xffff) as f32 / 65535.0
        };
        let mut new: Vec<Obj> = Vec::new();
        for _ in 0..n {
            let (a, d) = (dice() * TAU, dice().sqrt() * self.radius);
            let p = q + vec2(a.sin(), a.cos()) * d;
            let e = self.map.half() - 2.0;
            let wet = self.map.water_level().is_some_and(|w| ground_at(p.x, p.y) < w + 0.3);
            let near = |x: &Obj| (vec2(x.x as f32, x.z as f32) * 0.01 - p).length() < gap;
            if p.x.abs() > e || p.y.abs() > e || wet || new.iter().any(near) || self.map.objects.iter().any(|x| near(x) || !kit::is_plant(x.kind) && {
                let d = local(vec3(p.x, 0.0, p.y) - vec3(x.x as f32 * 0.01, 0.0, x.z as f32 * 0.01), x.yaw);
                d.x.abs() < x.size[0] as f32 * 0.05 + 1.5 && d.z.abs() < x.size[2] as f32 * 0.05 + 1.5
            }) {
                continue;
            }
            let big = 0.7 + 0.6 * dice();
            new.push(Obj { x: cm(p.x), z: cm(p.y), yaw: (dice() * 3599.0) as u16, size: usual.map(|s| (s as f32 * big) as u16), ..o });
        }
        if !new.is_empty() && self.room(&new) {
            self.map.objects.extend(new);
            self.map.tidy();
            self.show(&[]);
        }
    }

    // ---- over the world ----

    fn frame(&self, o: &Obj, c: Color) {
        let p = foot(o, &ground_at);
        let (a, h, b) = (o.size[0] as f32 * 0.05, height(o), o.size[2] as f32 * 0.05);
        let at = |x: f32, y: f32, z: f32| p + outward(vec3(x * a, y * h, z * b), o.yaw);
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let (x2, z2) = (-z, x);
            for y in [0.0, 1.0] {
                self.line(at(x, y, z), at(x2, y, z2), 2.0, c);
            }
            self.line(at(x, 0.0, z), at(x, 1.0, z), 2.0, c);
        }
    }

    /// None only while the right button looks around.
    pub fn pointer(&self) -> Pointer {
        match self.drag {
            Drag::Look(_) => Pointer::None,
            _ if self.ui.hot => Pointer::Press,
            _ => Pointer::Arrow,
        }
    }

    /// The place on the ground that is meant, with every tool: a ring, a cross
    /// and a pin, light on dark, as large from far away as from close by.
    fn aim(&self) {
        if self.tool == Tool::Game || matches!(self.drag, Drag::Look(_) | Drag::Frame(_)) || self.ui.over() && matches!(self.drag, Drag::None) {
            return;
        }
        let Some(p) = self.on_ground(self.ray()) else { return };
        let puts = match self.tool {
            Tool::Build => self.held.is_some() && !self.scatter,
            Tool::Course => self.adding || self.placing_pad,
            _ => false,
        };
        let q = if puts { self.snap(vec2(p.x, p.z)) } else { vec2(p.x, p.z) };
        let up = |x: f32, z: f32, y: f32| vec3(x, ground_at(x, z) + 0.05 + y, z);
        let r = (up(q.x, q.y, 0.0) - self.pos).length() * 0.022;
        let c = if puts { AMBER } else { WHITE };
        for (w, c) in [(5.0, Color::new(0.02, 0.03, 0.05, 0.75)), (2.0, c)] {
            let w = w * self.ui.k.max(1.0);
            let at = |i: usize| {
                let (s, k) = (i as f32 / 20.0 * TAU).sin_cos();
                up(q.x + s * r, q.y + k * r, 0.0)
            };
            (0..20).for_each(|i| self.line(at(i), at(i + 1), w, c));
            for d in [vec2(r * 0.6, 0.0), vec2(0.0, r * 0.6)] {
                self.line(up(q.x - d.x, q.y - d.y, 0.0), up(q.x + d.x, q.y + d.y, 0.0), w, c);
            }
            self.line(up(q.x, q.y, 0.0), up(q.x, q.y, r * 1.6), w, c);
        }
    }

    fn ring(&self, at: Vec2, r: f32, c: Color) {
        let p = |i: usize| {
            let (s, k) = (i as f32 / 48.0 * TAU).sin_cos();
            let q = at + vec2(s, k) * r;
            vec3(q.x, ground_at(q.x, q.y) + 0.15, q.y)
        };
        // (dark below, to be seen on snow and sand)
        (0..48).for_each(|i| self.line(p(i), p(i + 1), 4.5, Color::new(0.02, 0.03, 0.05, 0.6 * c.a)));
        (0..48).for_each(|i| self.line(p(i), p(i + 1), 2.0, c));
    }

    fn marks(&mut self) {
        let k = self.ui.k;
        // the edge of the map
        let e = self.map.half();
        let rim = Color::new(1.0, 1.0, 1.0, 0.28);
        for i in 0..64 {
            let (a, b) = (-e + i as f32 / 32.0 * e, -e + (i + 1) as f32 / 32.0 * e);
            for (p, q) in [(vec2(a, -e), vec2(b, -e)), (vec2(a, e), vec2(b, e)), (vec2(-e, a), vec2(-e, b)), (vec2(e, a), vec2(e, b))] {
                self.line(vec3(p.x, ground_at(p.x, p.y) + 0.3, p.y), vec3(q.x, ground_at(q.x, q.y) + 0.3, q.y), 1.5, rim);
            }
        }
        if self.making {
            return;
        }
        for &i in &self.sel {
            self.frame(&self.map.objects[i], GREEN);
        }
        if let (Tool::Build, Some(o)) = (self.tool, self.shown.first()) {
            self.frame(o, Color { a: 0.6, ..AMBER });
        }
        let mouse = Vec2::from(mouse_position());
        if let Drag::Frame(a) = self.drag {
            let (lo, d) = (a.min(mouse), (a - mouse).abs());
            draw_rectangle(lo.x, lo.y, d.x, d.y, Color { a: 0.12, ..GREEN });
            draw_rectangle_lines(lo.x, lo.y, d.x, d.y, 1.5, GREEN);
        }
        let brush = matches!(self.tool, Tool::Ground | Tool::Paint) || self.tool == Tool::Build && self.scatter && self.held.is_some_and(|o| kit::is_plant(o.kind));
        if brush && (!self.ui.over() || matches!(self.drag, Drag::Brush { .. })) {
            if let Some(p) = self.on_ground(self.ray()) {
                let slope = self.tool == Tool::Ground && self.dig == Dig::Slope;
                self.ring(vec2(p.x, p.z), if slope { self.radius * 0.5 } else { self.radius }, WHITE);
                if self.tool == Tool::Ground && !slope {
                    self.ring(vec2(p.x, p.z), self.radius * (1.0 - self.soft.max(0.02)), Color::new(1.0, 1.0, 1.0, 0.35));
                }
                if let Drag::Slope(a) = self.drag {
                    self.line(vec3(a.x, ground_at(a.x, a.y) + 0.3, a.y), p + Vec3::Y * 0.3, 4.0, AMBER);
                }
            }
        }
        self.aim();
        // the course: always there, brighter with its tool
        let on = self.tool == Tool::Course;
        let c = Color { a: if on { 0.9 } else { 0.35 }, ..GREEN };
        let (x, z, yaw) = self.map.start();
        let pad = vec3(x, ground_at(x, z) + 0.2, z);
        let dir = crate::photo_dir(yaw, 0.0);
        let side = dir.cross(Vec3::Y);
        let col = if self.placing_pad { AMBER } else { c };
        for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            self.line(pad + (side * a + dir * b) * 1.2, pad + (side * -b + dir * a) * 1.2, 2.0, col);
        }
        self.line(pad, pad + dir * 4.0, 3.0, col);
        self.line(pad + dir * 4.0, pad + dir * 3.0 + side * 0.7, 3.0, col);
        self.line(pad + dir * 4.0, pad + dir * 3.0 - side * 0.7, 3.0, col);
        let tag = |at: Vec3, t: &str, c: Color| {
            if let Some(p) = self.project(at) {
                let w = self.ui.width(t, 17.0) + 10.0 * k;
                draw_rectangle(p.x - w * 0.5, p.y - 11.0 * k, w, 20.0 * k, Color::new(0.03, 0.04, 0.06, if on { 0.85 } else { 0.55 }));
                self.ui.text(t, p.x - w * 0.5 + 5.0 * k, p.y + 5.0 * k, 17.0, c);
            }
        };
        tag(pad + Vec3::Y * 2.0, "START", if on { WHITE } else { DIM });
        let mut from = pad + Vec3::Y * 1.0;
        for (i, g) in self.map.gates.iter().enumerate() {
            let p = spot2(g);
            let at = vec3(p.x, ground_at(p.x, p.y) + g.y as f32 * 0.01, p.y);
            let mid = at + Vec3::Y * 1.5;
            self.line(from, mid, if on { 2.5 } else { 1.5 }, c);
            let (s, cs) = radians(g.yaw).sin_cos();
            let d = vec3(s, 0.0, cs);
            let r = d.cross(Vec3::Y);
            if on {
                self.line(mid, mid + d * 3.0, 3.0, AMBER);
                self.line(mid + d * 3.0, mid + d * 2.2 + r * 0.6, 3.0, AMBER);
                self.line(mid + d * 3.0, mid + d * 2.2 - r * 0.6, 3.0, AMBER);
            }
            from = mid;
            let picked = self.gate == Some(i);
            tag(at + Vec3::Y * 5.2, &format!("{}", i + 1), if picked { AMBER } else if on { WHITE } else { DIM });
        }
    }

    // ---- the panels, after the world ----

    /// The picture of the map for the lists, from the frame just drawn.
    fn shoot(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        let img = get_screen_data();
        // (a browser gives nothing for a copy of the screen)
        #[cfg(target_arch = "wasm32")]
        let img = {
            let got = std::rc::Rc::new(std::cell::RefCell::new(None));
            let to = got.clone();
            crate::capture::read_window(move |i| *to.borrow_mut() = Some(i));
            got.take().unwrap_or(Image::empty())
        };
        let (w, h) = (img.width as usize, img.height as usize);
        let mut px = Vec::with_capacity(img.bytes.len());
        for row in img.bytes.chunks_exact(w * 4).rev() {
            px.extend_from_slice(row);
        }
        self.map.picture = picture::shrink(&px, w, h);
        self.unsaved = true;
    }

    pub fn draw(&mut self) -> Act {
        #[cfg(not(target_arch = "wasm32"))]
        if self.shots.is_some() {
            self.next_card();
            return Act::None;
        }
        if let Some(a) = self.leaving.take() {
            if matches!(self.drag, Drag::None) && self.shown.is_empty() {
                self.shoot();
                return a;
            }
            // (first without what the pointer holds)
            self.hold(Vec::new());
            self.drag = Drag::None;
            self.held = None;
            self.leaving = Some(a);
            return Act::None;
        }
        self.ui.begin();
        self.marks();
        let k = self.ui.k;
        let (sw, sh) = (screen_width(), screen_height());
        if self.making {
            return self.landscape(k, sw, sh);
        }
        self.bar(k, sw);
        // tools
        let r = Rect::new(8.0 * k, 52.0 * k, 78.0 * k, (6.0 * 44.0 + 8.0) * k);
        self.ui.panel(r);
        for (i, (t, name, tip)) in TOOLS.into_iter().enumerate() {
            if self.ui.button(Rect::new(r.x + 5.0 * k, r.y + (6.0 + i as f32 * 44.0) * k, r.w - 10.0 * k, 38.0 * k), name, self.tool == t, tip) {
                self.choose(t);
            }
        }
        let w = 252.0 * k;
        let side = Rect::new(sw - w - 8.0 * k, 52.0 * k, w, sh - (52.0 + 44.0) * k);
        match self.tool {
            Tool::Select => self.select_panel(side),
            Tool::Build => self.build_panel(side),
            Tool::Ground => self.ground_panel(side),
            Tool::Paint => self.paint_panel(side),
            Tool::Course => self.course_panel(side),
            Tool::Game => self.game_panel(side),
        }
        self.foot_line(k, sw, sh);
        Act::None
    }

    fn bar(&mut self, k: f32, sw: f32) {
        let r = Rect::new(0.0, 0.0, sw, 44.0 * k);
        self.ui.panel(r);
        let (y, h) = (7.0 * k, 30.0 * k);
        let name = self.map.name.clone();
        self.ui.text(&name, 14.0 * k, 21.0 * k, 18.0, WHITE);
        let state = if self.unsaved { "CHANGED, SAVES BY ITSELF" } else { "SAVED" };
        self.ui.text(state, 14.0 * k, 37.0 * k, 12.0, if self.unsaved { DIM } else { GREEN });
        let (back, on) = self.hist.left();
        let mut x = 270.0 * k;
        for (i, (t, tip, can)) in [("UNDO", "TAKES BACK THE LAST STEP  [CTRL+Z]", back > 0), ("REDO", "[CTRL+Y]", on > 0)].into_iter().enumerate() {
            if self.ui.button_if(Rect::new(x, y, 62.0 * k, h), t, false, tip, can) {
                self.history(i == 0);
            }
            x += 67.0 * k;
        }
        let snap = format!("SNAP {}", STEPS[self.step].1);
        if self.ui.button(Rect::new(x + 8.0 * k, y, 96.0 * k, h), &snap, self.step > 0, "THINGS LINE UP ON A GRID  [G]") {
            self.step = (self.step + 1) % STEPS.len();
        }
        if self.ui.button(Rect::new(x + 109.0 * k, y, 84.0 * k, h), "FROM TOP", self.before.is_some(), "LOOK DOWN FROM ABOVE, AND BACK  [T]") {
            self.top();
        }
        // the budget
        let x = x + 206.0 * k;
        let w = (sw - 236.0 * k - x).min(210.0 * k);
        let used = self.tris as f32 / MAX_TRIS as f32;
        let much = used.max(self.map.objects.len() as f32 / MAX_OBJECTS as f32).max(self.map.plants() as f32 / MAX_PLANTS as f32);
        let c = if much > 0.95 { RED } else if much > 0.75 { AMBER } else { GREEN };
        if w > 90.0 * k {
            self.ui.text(&format!("BUDGET {:.0}%", much * 100.0), x, 20.0 * k, 14.0, c);
            let n = format!("{} OBJECTS", self.map.objects.len());
            let nw = self.ui.width(&n, 14.0);
            self.ui.text(&n, x + w - nw, 20.0 * k, 14.0, DIM);
            draw_rectangle(x, 27.0 * k, w, 7.0 * k, Color::new(1.0, 1.0, 1.0, 0.14));
            draw_rectangle(x, 27.0 * k, w * much.min(1.0), 7.0 * k, c);
            if self.ui.hit(Rect::new(x, 6.0 * k, w, 32.0 * k)) {
                self.ui.tip = "WHAT THE MAP HOLDS SO THAT IT STAYS FAST ON EVERY COMPUTER";
            }
        }
        if self.ui.button(Rect::new(sw - 220.0 * k, y, 128.0 * k, h), "TEST FLIGHT", true, "FLY IT NOW, ESC BRINGS YOU BACK  [F5]") {
            self.leaving = Some(Act::Test);
        }
        if self.ui.button(Rect::new(sw - 84.0 * k, y, 74.0 * k, h), "EXIT", false, "SAVES THE MAP AND GOES TO THE MENU") {
            self.leaving = Some(Act::Close);
        }
    }

    fn foot_line(&mut self, k: f32, sw: f32, sh: f32) {
        let r = Rect::new(0.0, sh - 36.0 * k, sw, 36.0 * k);
        self.ui.panel(r);
        let look = "RIGHT BUTTON: LOOK  ·  WHEEL: CLOSER  ·  WHEEL BUTTON OR WASD: MOVE  ·  Q/E: DOWN/UP";
        let what = match self.tool {
            _ if self.making => "CHOOSE A LANDSCAPE, THEN START BUILDING",
            Tool::Select if self.sel.is_empty() => "CLICK A THING TO PICK IT, DRAG A FRAME FOR MANY",
            Tool::Select => "DRAG TO MOVE  ·  R: TURN  ·  PAGE UP/DOWN: LIFT  ·  CTRL+D: COPY  ·  DEL: DELETE",
            Tool::Build if self.held.is_none() => "PICK SOMETHING ON THE RIGHT",
            Tool::Build => "CLICK TO PUT IT DOWN  ·  R: TURN  ·  RIGHT CLICK: DONE",
            Tool::Ground if self.dig == Dig::Slope => "DRAG FROM ONE END OF THE SLOPE TO THE OTHER",
            Tool::Ground | Tool::Paint => "HOLD THE LEFT BUTTON AND DRAW  ·  [ AND ]: SIZE OF THE BRUSH",
            Tool::Course if self.placing_pad => "CLICK WHERE THE START SHALL BE",
            Tool::Course if self.adding => "CLICK ON THE GROUND FOR EVERY GATE, IN THEIR ORDER  ·  RIGHT CLICK: DONE",
            Tool::Course => "DRAG GATES AND THE START  ·  R: TURN  ·  PAGE UP/DOWN: LIFT  ·  DEL: DELETE",
            Tool::Game => "THE RULES ARE SAVED WITH THE MAP",
        };
        let note = (get_time() < self.note.1).then(|| (self.note.0.clone(), self.note.2));
        let (t, c) = note.unwrap_or_else(|| if self.ui.tip.is_empty() { (what.into(), TEXT) } else { (self.ui.tip.into(), GREEN) });
        self.ui.text(&t, 14.0 * k, sh - 13.0 * k, 16.0, c);
        let w = self.ui.width(look, 13.0);
        if self.ui.width(&t, 16.0) + w + 50.0 * k < sw {
            self.ui.text(look, sw - w - 14.0 * k, sh - 13.0 * k, 13.0, DIM);
        }
    }

    /// Rows for what an object can be. `true` when something changed.
    fn traits(&mut self, o: &mut Obj, x: f32, y: &mut f32, w: f32) -> bool {
        let k = self.ui.k;
        let Some(kind) = kit::kind(o.kind) else { return false };
        let was = *o;
        let row = 34.0 * k;
        if kind.styles.len() > 1 {
            let d = self.ui.turn(Rect::new(x, *y, w, 0.0), "KIND", kind.styles[o.style as usize % kind.styles.len()], "");
            o.style = (o.style as i32 + d).rem_euclid(kind.styles.len() as i32) as u8;
            *y += 45.0 * k;
        }
        if kit::whole(o.kind) {
            if kind.min != kind.max {
                let now = o.size[1] as f32 / kind.size[1] as f32;
                let (lo, hi) = ((0..3).map(|i| kind.min[i] as f32 / kind.size[i] as f32).fold(0.0, f32::max), (0..3).map(|i| kind.max[i] as f32 / kind.size[i] as f32).fold(9.0, f32::min));
                if let Some(v) = self.ui.slider(1, Rect::new(x, *y, w, 0.0), "SIZE", &format!("{:.1} M HIGH", o.size[1] as f32 * 0.1), now, lo, hi, 0.05) {
                    o.size = kind.size.map(|s| (s as f32 * v).round() as u16);
                }
                *y += row;
            }
        } else {
            for (i, name) in ["WIDTH", "HEIGHT", if o.kind == kit::WALL || o.kind == kit::GATEWAY || o.kind == kit::FENCE { "THICK" } else { "LENGTH" }].into_iter().enumerate() {
                let (lo, hi) = (kind.min[i] as f32, kind.max[i] as f32);
                if hi - lo < 1.5 {
                    continue;
                }
                // finer where it is small
                let t = (o.size[i] as f32 - lo).max(0.0).sqrt();
                if let Some(v) = self.ui.slider(2 + i as u32, Rect::new(x, *y, w, 0.0), name, &format!("{:.1} M", o.size[i] as f32 * 0.1), t, 0.0, (hi - lo).sqrt(), 0.02) {
                    let step = if hi > 150.0 { 5.0 } else { 1.0 };
                    let mut to = ((lo + v * v) / step).round() * step;
                    if (to - o.size[i] as f32).abs() < 0.5 && mouse_wheel().1.abs() > 0.01 {
                        to += step * mouse_wheel().1.signum();
                    }
                    o.size[i] = to.clamp(lo, hi) as u16;
                }
                *y += row;
            }
        }
        if !kind.counts.is_empty() {
            if let Some(v) = self.ui.slider(6, Rect::new(x, *y, w, 0.0), kind.counts, &format!("{}", o.n), o.n as f32, kind.count.1 as f32, kind.count.2 as f32, 1.0) {
                o.n = v as u8;
            }
            *y += row;
        }
        if let Some(v) = self.ui.slider(7, Rect::new(x, *y, w, 0.0), "TURNED", &format!("{:.0}°", o.yaw as f32 * 0.1), o.yaw as f32 * 0.1, 0.0, 355.0, 5.0) {
            o.yaw = (v * 10.0) as u16;
        }
        *y += row;
        if let Some(v) = self.ui.slider(8, Rect::new(x, *y, w, 0.0), "ABOVE THE GROUND", &format!("{:.1} M", o.y as f32 * 0.01), o.y as f32 * 0.01, -5.0, 60.0, 0.25) {
            o.y = cm(v);
        }
        *y += row;
        if !kit::is_plant(o.kind) {
            self.ui.text("COLOUR", x, *y + 13.0 * k, 14.0, DIM);
            let s = (w - 7.0 * 3.0 * k) / 8.0;
            for (i, (_, c)) in COLORS.iter().enumerate() {
                let r = Rect::new(x + (i % 8) as f32 * (s + 3.0 * k), *y + 18.0 * k + (i / 8) as f32 * 20.0 * k, s, 17.0 * k);
                draw_rectangle(r.x, r.y, r.w, r.h, Color::new(c[0], c[1], c[2], 1.0));
                let on = o.color as usize == i;
                draw_rectangle_lines(r.x - 1.0, r.y - 1.0, r.w + 2.0, r.h + 2.0, if on { 4.0 } else { 1.0 }, if on { WHITE } else { Color::new(1.0, 1.0, 1.0, 0.2) });
                self.ui.hot |= self.ui.hit(r);
                if self.ui.hit(r) && is_mouse_button_pressed(MouseButton::Left) {
                    o.color = i as u8;
                    self.ui.clicked = true;
                }
            }
            *y += 62.0 * k;
        }
        *o != was
    }

    fn select_panel(&mut self, side: Rect) {
        let k = self.ui.k;
        self.sel.retain(|&i| i < self.map.objects.len());
        if self.sel.is_empty() {
            if !self.help {
                return;
            }
            self.hints(side, "YOUR FIRST TRACK", &["1. LOOK AROUND: HOLD THE RIGHT BUTTON, THE WHEEL GOES CLOSER", "2. COURSE: CLICK ONTO THE GROUND FOR FIVE GATES, IN A CIRCLE", "3. BUILD: PICK A PICTURE, CLICK WHERE IT GOES, RIGHT CLICK ENDS IT", "4. TEST FLIGHT: TRY IT, ESC BRINGS YOU BACK", "5. SELECT: DRAG WHAT IS IN THE WAY, R TURNS IT", "6. GAME: NAME, LAPS, TIME OF DAY, WIND. THEN EXIT", "EVERYTHING CAN BE UNDONE, AND THE MAP SAVES ITSELF.", "[H] HIDES THIS"]);
            return;
        }
        self.ui.panel(side);
        let (x, w) = (side.x + 12.0 * k, side.w - 24.0 * k);
        let mut y = side.y + 24.0 * k;
        let one = self.sel.len() == 1;
        let title = if one { kit::kind(self.map.objects[self.sel[0]].kind).map_or("", |k| k.name).to_string() } else { format!("{} THINGS", self.sel.len()) };
        self.ui.text(&title, x, y, 18.0, WHITE);
        y += 10.0 * k;
        if one {
            let i = self.sel[0];
            let mut o = self.map.objects[i];
            let turned = self.traits(&mut o, x, &mut y, w);
            let full = turned && too_much(&self.map, i, &o);
            if full {
                self.say("THE BUDGET IS USED UP: DELETE SOMETHING TO KEEP THE MAP FAST", RED);
            }
            if turned && !full {
                self.map.objects[i] = o;
                self.map.tidy();
                let sel = self.sel.clone();
                if !self.hidden {
                    self.show(&sel);
                }
                let held = self.picked();
                self.hold(held);
            } else if self.hidden && !is_mouse_button_down(MouseButton::Left) && matches!(self.drag, Drag::None) {
                self.hold(Vec::new());
                self.show(&[]);
                self.done("CHANGE");
            }
        } else {
            y += 8.0 * k;
        }
        let (bw, bh) = ((w - 6.0 * k) * 0.5, 28.0 * k);
        let at = |i: usize| Rect::new(x + (i % 2) as f32 * (bw + 6.0 * k), y + (i / 2) as f32 * 33.0 * k, bw, bh);
        if self.ui.button(at(0), "TURN 15°", false, "[R], THE OTHER WAY WITH SHIFT") {
            self.turn(150);
        }
        if self.ui.button(at(1), "COPY", false, "ANOTHER ONE BESIDE IT  [CTRL+D]") {
            self.copy_down();
            return;
        }
        if self.ui.button(at(2), "DELETE", false, "[DEL]") {
            self.delete();
            return;
        }
        if one && !kit::is_plant(self.map.objects[self.sel[0]].kind) && self.ui.button(at(3), "LEVEL GROUND", false, "MAKES THE GROUND UNDER IT FLAT") {
            let o = self.map.objects[self.sel[0]];
            if let Some(a) = ops::level(&mut self.map, &o) {
                world::show_ground(&self.map, a, false);
                self.show(&[]);
                self.gates_new = true;
                self.done("LEVEL GROUND");
            }
        }
    }

    fn hints(&mut self, side: Rect, title: &str, lines: &[&str]) {
        let k = self.ui.k;
        let w = side.w - 24.0 * k;
        let rows: Vec<Vec<String>> = lines.iter().map(|l| wrap(l, w, 15.0 * k)).collect();
        let h = rows.iter().map(|r| r.len() as f32 * 18.0 + 7.0).sum::<f32>() * k + 42.0 * k;
        self.ui.panel(Rect { h, ..side });
        self.ui.text(title, side.x + 12.0 * k, side.y + 24.0 * k, 18.0, WHITE);
        let mut y = side.y + 46.0 * k;
        for r in rows {
            for l in r {
                self.ui.text(&l, side.x + 12.0 * k, y, 15.0, TEXT);
                y += 18.0 * k;
            }
            y += 7.0 * k;
        }
    }

    fn build_panel(&mut self, side: Rect) {
        let k = self.ui.k;
        self.ui.panel(side);
        let (x, w) = (side.x + 10.0 * k, side.w - 20.0 * k);
        let mut y = side.y + 8.0 * k;
        let bw = (w - 8.0 * k) / 3.0;
        for (i, g) in GROUPS.iter().enumerate() {
            let r = Rect::new(x + (i % 3) as f32 * (bw + 4.0 * k), y + (i / 3) as f32 * 27.0 * k, bw, 23.0 * k);
            if self.ui.button(r, if i == 5 { "VEHICLES" } else { g }, self.group == i, "") {
                self.group = i;
            }
        }
        y += 60.0 * k;
        // cards
        let list: Vec<(usize, &kit::Kind)> = KINDS.iter().enumerate().filter(|(_, q)| q.group == self.group).collect();
        let ch = bw * 0.75 + 15.0 * k;
        let cards = self.cards.get_or_insert_with(cards).clone();
        for (n, (i, q)) in list.iter().enumerate() {
            let r = Rect::new(x + (n % 3) as f32 * (bw + 4.0 * k), y + (n / 3) as f32 * (ch + 4.0 * k), bw, ch);
            let on = self.held.is_some_and(|o| o.kind == q.id);
            let over = self.ui.hit(r);
            draw_rectangle(r.x, r.y, r.w, r.h, Color::new(1.0, 1.0, 1.0, if on { 0.20 } else if over { 0.14 } else { 0.06 }));
            if cards.width() > 8.0 {
                let src = Rect::new((i % CARDS) as f32 * CARD.0, (i / CARDS) as f32 * CARD.1, CARD.0, CARD.1);
                draw_texture_ex(&cards, r.x + 1.0, r.y + 1.0, WHITE, DrawTextureParams { dest_size: Some(vec2(bw - 2.0, bw * 0.75 - 1.0)), source: Some(src), ..Default::default() });
            }
            draw_rectangle_lines(r.x, r.y, r.w, r.h, if on { 3.0 } else { 1.0 }, if on { GREEN } else { Color::new(1.0, 1.0, 1.0, 0.2) });
            let mut size = 12.0;
            while size > 7.0 && self.ui.width(q.name, size) > bw - 4.0 {
                size -= 0.5;
            }
            let tw = self.ui.width(q.name, size);
            self.ui.text(q.name, r.x + (bw - tw) * 0.5, r.y + r.h - 4.0 * k, size, if on { WHITE } else { TEXT });
            self.ui.hot |= over;
            if over && is_mouse_button_pressed(MouseButton::Left) {
                self.ui.clicked = true;
                self.held = if on { None } else { Some(Obj { yaw: tenths(self.yaw), ..kit::fresh(q.id) }) };
            }
        }
        y += list.len().div_ceil(3) as f32 * (ch + 4.0 * k) + 4.0 * k;
        let Some(mut o) = self.held else { return };
        if kit::is_plant(o.kind) {
            let b = (w - 4.0 * k) * 0.5;
            if self.ui.button(Rect::new(x, y, b, 24.0 * k), "ONE BY ONE", !self.scatter, "EVERY CLICK PUTS ONE DOWN") {
                self.scatter = false;
            }
            if self.ui.button(Rect::new(x + b + 4.0 * k, y, b, 24.0 * k), "WITH A BRUSH", self.scatter, "HOLD THE BUTTON AND DRAW A WOOD") {
                self.scatter = true;
            }
            y += 30.0 * k;
            if self.scatter {
                self.size_row(x, &mut y, w);
                if let Some(v) = self.ui.slider(31, Rect::new(x, y, w, 0.0), "HOW DENSE", &format!("{:.0}%", self.power * 100.0), self.power, 0.05, 1.0, 0.05) {
                    self.power = v;
                }
                y += 34.0 * k;
            }
        }
        if self.traits(&mut o, x, &mut y, w) {
            self.held = Some(o);
        }
    }

    fn size_row(&mut self, x: f32, y: &mut f32, w: f32) {
        let k = self.ui.k;
        if let Some(v) = self.ui.slider(30, Rect::new(x, *y, w, 0.0), "SIZE OF THE BRUSH", &format!("{:.0} M", self.radius), self.radius, 3.0, 80.0, 1.0) {
            self.radius = v;
        }
        *y += 34.0 * k;
    }

    fn ground_panel(&mut self, side: Rect) {
        let k = self.ui.k;
        self.ui.panel(Rect { h: 330.0 * k, ..side });
        let (x, w) = (side.x + 12.0 * k, side.w - 24.0 * k);
        let mut y = side.y + 10.0 * k;
        let b = (w - 6.0 * k) * 0.5;
        for (i, (d, name, tip)) in DIGS.into_iter().enumerate() {
            if self.ui.button(Rect::new(x + (i % 2) as f32 * (b + 6.0 * k), y + (i / 2) as f32 * 33.0 * k, b, 28.0 * k), name, self.dig == d, tip) {
                self.dig = d;
            }
        }
        y += 106.0 * k;
        self.size_row(x, &mut y, w);
        if let Some(v) = self.ui.slider(31, Rect::new(x, y, w, 0.0), "STRENGTH", &format!("{:.0}%", self.power * 100.0), self.power, 0.05, 1.0, 0.05) {
            self.power = v;
        }
        y += 34.0 * k;
        if let Some(v) = self.ui.slider(32, Rect::new(x, y, w, 0.0), "SOFT EDGE", &format!("{:.0}%", self.soft * 100.0), self.soft, 0.0, 1.0, 0.05) {
            self.soft = v;
        }
        y += 44.0 * k;
        let wet = self.map.water.is_some();
        if self.ui.button(Rect::new(x, y, w, 28.0 * k), if wet { "TAKE THE WATER AWAY" } else { "ADD WATER" }, false, "A LAKE OR THE SEA, EVERYWHERE THE GROUND IS LOWER") {
            self.map.water = (!wet).then(|| ((self.lowest() + 1.0) / UNIT) as i16);
            self.map.tidy();
            self.water_done();
        }
        y += 34.0 * k;
        if let Some(l) = self.map.water_level() {
            if let Some(v) = self.ui.slider(33, Rect::new(x, y, w, 0.0), "WATER LEVEL", &format!("{l:.1} M"), l, -40.0, 60.0, 0.25) {
                self.map.water = Some((v / UNIT) as i16);
                self.water_new = true;
                self.stroke = None;
                self.hidden = true;
            }
        }
        if self.hidden && !is_mouse_button_down(MouseButton::Left) && matches!(self.drag, Drag::None) {
            self.water_done();
        }
    }

    fn lowest(&self) -> f32 {
        self.map.h.iter().copied().min().unwrap_or(0) as f32 * UNIT
    }

    /// The shore has another place now.
    fn water_done(&mut self) {
        self.water_new = true;
        let n = self.map.n();
        world::show_ground(&self.map, [0, 0, n, n], false);
        self.show(&[]);
        self.done("WATER");
    }

    fn paint_panel(&mut self, side: Rect) {
        let k = self.ui.k;
        self.ui.panel(Rect { h: 230.0 * k, ..side });
        let (x, w) = (side.x + 12.0 * k, side.w - 24.0 * k);
        let mut y = side.y + 10.0 * k;
        let b = (w - 6.0 * k) * 0.5;
        for (i, name) in PAINTS.iter().enumerate() {
            if self.ui.button(Rect::new(x + (i % 2) as f32 * (b + 6.0 * k), y + (i / 2) as f32 * 33.0 * k, b, 28.0 * k), name, self.paint == i as u8, if i as u8 == ASPHALT { "ROADS AND RUNWAYS" } else { "" }) {
                self.paint = i as u8;
            }
        }
        y += 138.0 * k;
        self.size_row(x, &mut y, w);
        if let Some(v) = self.ui.slider(32, Rect::new(x, y, w, 0.0), "RAGGED EDGE", &format!("{:.0}%", self.ragged * 100.0), self.ragged, 0.0, 1.0, 0.05) {
            self.ragged = v;
        }
    }

    fn course_panel(&mut self, side: Rect) {
        let k = self.ui.k;
        self.ui.panel(side);
        let (x, w) = (side.x + 12.0 * k, side.w - 24.0 * k);
        let mut y = side.y + 10.0 * k;
        let b = (w - 6.0 * k) * 0.5;
        let two = |i: f32, y: f32| Rect::new(x + i * (b + 6.0 * k), y, b, 28.0 * k);
        if self.ui.button(two(0.0, y), "ADD GATES", self.adding, "CLICK ON THE GROUND FOR EVERY GATE") {
            self.adding = !self.adding;
            self.placing_pad = false;
        }
        if self.ui.button(two(1.0, y), "MOVE START", self.placing_pad, "CLICK WHERE THE DRONE SHALL START") {
            self.placing_pad = !self.placing_pad;
            self.adding = false;
        }
        y += 33.0 * k;
        let n = self.map.gates.len();
        if self.ui.button_if(two(0.0, y), "LINE UP ALL", false, "TURNS EVERY GATE INTO THE WAY OF THE COURSE", n > 1) {
            line_up(&mut self.map.gates);
            self.gates_new = true;
            self.done("LINE UP");
        }
        if self.ui.button_if(two(1.0, y), "START BY ITSELF", false, "THE START GOES IN FRONT OF GATE 1", self.map.pad.is_some()) {
            self.map.pad = None;
            self.pad_new = true;
            self.done("START");
        }
        y += 40.0 * k;
        self.gate = self.gate.filter(|&i| i < n);
        if let Some(i) = self.gate {
            self.ui.text(&format!("GATE {} OF {n}", i + 1), x, y + 10.0 * k, 17.0, WHITE);
            y += 16.0 * k;
            let was = self.map.gates[i];
            let mut g = was;
            let at = GATES.iter().position(|s| s.0 == g.kind).unwrap_or(0);
            let d = self.ui.turn(Rect::new(x, y, w, 0.0), "SHAPE", GATES[at].1, "");
            g.kind = GATES[(at as i32 + d).rem_euclid(GATES.len() as i32) as usize].0;
            y += 45.0 * k;
            if let Some(v) = self.ui.slider(40, Rect::new(x, y, w, 0.0), "ABOVE THE GROUND", &format!("{:.1} M", g.y as f32 * 0.01), g.y as f32 * 0.01, 0.0, 60.0, 0.25) {
                g.y = cm(v);
            }
            y += 34.0 * k;
            if let Some(v) = self.ui.slider(41, Rect::new(x, y, w, 0.0), "TURNED", &format!("{:.0}°", g.yaw as f32 * 0.1), g.yaw as f32 * 0.1, 0.0, 355.0, 5.0) {
                g.yaw = (v * 10.0) as u16;
            }
            y += 36.0 * k;
            if g != was {
                self.map.gates[i] = g;
                self.gates_new = true;
                self.hidden = true;
            }
            if self.ui.button_if(two(0.0, y), "EARLIER", false, "FLOWN BEFORE THE ONE THAT IS BEFORE IT NOW", i > 0) {
                self.map.gates.swap(i, i - 1);
                self.gate = Some(i - 1);
                self.gates_new = true;
                self.done("ORDER");
            }
            if self.ui.button_if(two(1.0, y), "LATER", false, "FLOWN AFTER THE NEXT ONE", i + 1 < n) {
                self.map.gates.swap(i, i + 1);
                self.gate = Some(i + 1);
                self.gates_new = true;
                self.done("ORDER");
            }
            y += 33.0 * k;
            if self.ui.button(two(0.0, y), "TURN AROUND", false, "FLOWN FROM THE OTHER SIDE") {
                self.map.gates[i].yaw = (self.map.gates[i].yaw + 1800) % 3600;
                self.gates_new = true;
                self.done("TURN A GATE");
            }
            if self.ui.button(two(1.0, y), "DELETE", false, "[DEL]") {
                self.delete();
            }
            y += 42.0 * k;
        }
        if self.hidden && !is_mouse_button_down(MouseButton::Left) {
            self.hidden = false;
            self.done("CHANGE A GATE");
        }
        // is it good to fly?
        let ok = self.faults.is_empty();
        self.ui.text(if ok { "THE COURSE IS GOOD TO FLY" } else { "WHAT IS MISSING" }, x, y + 10.0 * k, 16.0, if ok { GREEN } else { AMBER });
        y += 30.0 * k;
        for (t, bad) in self.faults.clone().iter().take(6) {
            for l in wrap(t, w, 14.0 * k) {
                if y < side.y + side.h - 6.0 * k {
                    self.ui.text(&l, x, y, 14.0, if *bad { RED } else { AMBER });
                }
                y += 17.0 * k;
            }
            y += 5.0 * k;
        }
    }

    fn game_panel(&mut self, side: Rect) {
        let k = self.ui.k;
        self.ui.panel(Rect { h: 432.0 * k, ..side });
        let (x, w) = (side.x + 12.0 * k, side.w - 24.0 * k);
        let mut y = side.y + 8.0 * k;
        let row = 48.0 * k;
        let r = |y: f32| Rect::new(x, y, w, 0.0);
        if let Some(t) = self.ui.field(1, r(y), "NAME OF THE MAP", &self.map.name.clone(), MAX_NAME) {
            self.map.name = t.to_uppercase();
        }
        y += row;
        if let Some(t) = self.ui.field(2, r(y), "WHAT IT IS ABOUT", &self.map.about.clone(), MAX_ABOUT) {
            self.map.about = t.to_uppercase();
        }
        y += row;
        if let Some(t) = self.ui.field(3, r(y), "YOUR NAME, ONLY IF YOU LIKE", &self.map.author.clone(), crate::net::proto::MAX_NAME) {
            self.map.author = t;
        }
        y += row;
        let rules = self.map.rules.clone();
        let mode = &MODES[rules.mode as usize % MODES.len()];
        let mut rows = vec![(Rule::Mode, "GAME", mode.name.to_string(), mode.about)];
        if mode.gates {
            rows.push((Rule::Laps, "LAPS", rules.laps.to_string(), "HOW OFTEN AROUND THE COURSE"));
        }
        rows.push((Rule::Tod, "TIME OF DAY", crate::TIME_OF_DAY_NAMES.get(rules.tod as usize).unwrap_or(&"AS THE PILOT HAS IT").to_string(), ""));
        rows.push((Rule::Wind, "WIND", crate::WIND_PRESET_NAMES.get(rules.wind as usize).unwrap_or(&"AS THE PILOT HAS IT").to_string(), ""));
        rows.push((Rule::Craft, "DRONE", crafts_text(rules.aircraft), "WHICH AIRCRAFT MAY FLY HERE"));
        for (rule, name, value, tip) in rows {
            let d = self.ui.turn(r(y), name, &value, tip);
            if d != 0 {
                turn_rule(&mut self.map, rule, d);
            }
            y += row;
        }
        if !self.ui.typing() {
            self.map.tidy();
            self.done("RULES");
        }
    }

    /// The first page of a new map.
    fn landscape(&mut self, k: f32, sw: f32, sh: f32) -> Act {
        let w = 300.0 * k;
        let side = Rect::new(sw - w - 14.0 * k, 40.0 * k, w, 560.0 * k);
        self.ui.panel(side);
        let (x, w) = (side.x + 14.0 * k, side.w - 28.0 * k);
        let mut y = side.y + 28.0 * k;
        self.ui.text("A NEW MAP", x, y, 22.0, WHITE);
        y += 12.0 * k;
        let (mut size, mut s) = (self.map.size, self.map.spec);
        self.ui.text("LANDSCAPE", x, y + 13.0 * k, 14.0, DIM);
        y += 19.0 * k;
        let b = (w - 6.0 * k) * 0.5;
        for (i, name) in generate::LANDS.iter().enumerate() {
            if self.ui.button(Rect::new(x + (i % 2) as f32 * (b + 6.0 * k), y + (i / 2) as f32 * 32.0 * k, b, 27.0 * k), name, s.land == i as u8, "") {
                // an island needs a sea around it, which goes with it again
                let was = s.land;
                s.land = i as u8;
                if s.land != was && (s.land == generate::ISLAND || was == generate::ISLAND && s.sea == 8) {
                    s.sea = if s.land == generate::ISLAND { 8 } else { 0 };
                }
            }
        }
        y += 102.0 * k;
        self.ui.text("SIZE", x, y + 13.0 * k, 14.0, DIM);
        y += 19.0 * k;
        for (i, name) in SIZE_NAMES.iter().enumerate() {
            if self.ui.button(Rect::new(x + i as f32 * (b + 6.0 * k), y, b, 27.0 * k), name, size == i as u8, "SMALL IS ENOUGH FOR MOST COURSES") {
                size = i as u8;
            }
        }
        y += 38.0 * k;
        let row = 38.0 * k;
        if let Some(v) = self.ui.slider(1, Rect::new(x, y, w, 0.0), "HOW HILLY", &format!("{}%", s.rough), s.rough as f32, 0.0, 100.0, 5.0) {
            s.rough = v as u8;
        }
        y += row;
        if let Some(v) = self.ui.slider(2, Rect::new(x, y, w, 0.0), "TREES AND ROCKS", &format!("{}%", s.green), s.green as f32, 0.0, 100.0, 5.0) {
            s.green = v as u8;
        }
        y += row;
        let shown = if s.sea == 0 { "NONE".to_string() } else { format!("{} M", (s.sea as i32 - 8) * 2) };
        if let Some(v) = self.ui.slider(3, Rect::new(x, y, w, 0.0), "WATER LEVEL", &shown, s.sea as f32, 0.0, 16.0, 1.0) {
            s.sea = v as u8;
        }
        y += row + 6.0 * k;
        if self.ui.button(Rect::new(x, y, w, 28.0 * k), "ANOTHER ONE LIKE THIS", false, "THE SAME CHOICES, OTHER HILLS") {
            s.seed = s.seed.wrapping_mul(48_271).wrapping_add(11) % 1_000_000;
        }
        y += 40.0 * k;
        if let Some(t) = self.ui.field(4, Rect::new(x, y, w, 0.0), "NAME", &self.map.name.clone(), MAX_NAME) {
            self.map.name = t.to_uppercase();
            self.map.tidy();
        }
        y += 58.0 * k;
        if (size, s) != (self.map.size, self.map.spec) {
            let m = Map::new(size, s);
            self.map = Map { name: self.map.name.clone(), ..m };
            self.remake = Some(get_time() + if is_mouse_button_down(MouseButton::Left) { 0.35 } else { 0.0 });
        }
        if self.remake.is_some_and(|t| get_time() > t) && !is_mouse_button_down(MouseButton::Left) {
            self.remake = None;
            return Act::Remake;
        }
        let bw = w * 0.36;
        if self.ui.button(Rect::new(x + bw + 8.0 * k, y, w - bw - 8.0 * k, 34.0 * k), "START BUILDING", true, "THE GROUND CAN STILL BE CHANGED WITH THE GROUND TOOL") && self.remake.is_none() {
            self.making = false;
            self.hist = History::new(&self.map);
            self.tris = world::triangles(&self.map);
            self.choose(Tool::Course);
            self.touched();
            self.keep();
        }
        if self.ui.button(Rect::new(x, y, bw, 34.0 * k), "CANCEL", false, "BACK TO THE MENU, NOTHING IS KEPT") {
            self.unsaved = false;
            return Act::Close;
        }
        self.foot_line(k, sw, sh);
        Act::None
    }

    /// The world is a new one after `Act::Remake`: from where to look at it.
    pub fn remade(&mut self) {
        if !self.making {
            return;
        }
        let e = Edit::open(String::new(), self.map.clone());
        (self.pos, self.yaw, self.pitch, self.tris) = (e.pos + vec3(0.0, 24.0, 0.0), e.yaw, -0.5, e.tris);
        self.gates_new = true;
    }

    /// A click sounds.
    pub fn clicked(&mut self) -> bool {
        std::mem::take(&mut self.ui.clicked)
    }
}

/// Would the map cost more than it may if object `i` became `o`? A smaller one
/// is always welcome.
fn too_much(m: &Map, i: usize, o: &Obj) -> bool {
    let (was, new) = (world::cost(&m.objects[i]), world::cost(o));
    new > was && world::triangles(m) - was + new > MAX_TRIS
}

const FOV: f32 = 62.0 * PI / 180.0;

/// Pictures of the catalogue: so many in a row, and the size of one.
pub const CARDS: usize = 8;
pub const CARD: (f32, f32) = (96.0, 72.0);

fn cards() -> Texture2D {
    #[cfg(target_arch = "wasm32")]
    use crate::platform::std;
    let img = std::fs::read("assets/look/catalogue.jpg").ok().and_then(|b| crate::jpeg::decode(&b));
    match img {
        Some((w, h, bytes)) => Texture2D::from_image(&Image { bytes, width: w as u16, height: h as u16 }),
        None => Texture2D::from_rgba8(1, 1, &[60, 60, 60, 255]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(_: f32, _: f32) -> f32 {
        0.0
    }

    /// A map above the limit cannot be opened again, so none may grow there.
    #[test]
    fn nothing_grows_beyond_the_budget() {
        let mut m = Map::new(0, Default::default());
        let one = kit::KINDS.iter().find(|k| k.name == "BARE BUILDING").unwrap();
        let (small, big) = (kit::fresh(one.id), Obj { size: one.max, n: one.count.2, ..kit::fresh(one.id) });
        m.objects = vec![small; 6];
        for i in 0..6 {
            if !too_much(&m, i, &big) {
                m.objects[i] = big;
            }
        }
        assert!(world::triangles(&m) <= MAX_TRIS && m.objects[0] == big && m.objects[5] == small);
        assert!(super::super::pack::read(&super::super::pack::write(&m, false)).is_ok());
        // over it already (an older map): it may still shrink
        m.objects = vec![big; 6];
        assert!(!too_much(&m, 0, &small));
        // without the check
        assert!(super::super::pack::read(&super::super::pack::write(&m, false)).is_err());
    }

    #[test]
    fn a_map_that_cannot_be_saved_is_not_thrown_away_at_once() {
        let dir = crate::saves::test_dir("editor");
        let mut e = Edit::open(String::new(), Map::new(0, Default::default()));
        e.unsaved = true;
        // a file where the folder of the maps should be
        std::fs::write(dir.join("custom_maps"), b"").unwrap();
        assert!(!e.may_go());
        assert!(e.may_go(), "nobody is kept in the editor");
        std::fs::remove_file(dir.join("custom_maps")).unwrap();
        assert!(e.may_go() && !e.unsaved);
    }

    #[test]
    fn a_gate_deleted_in_the_hand_leaves_the_next_one_alone() {
        let mut e = Edit::open(String::new(), Map::new(0, Default::default()));
        e.map.gates = vec![gate(0, 0), gate(0, 40)];
        e.drag = Drag::Gate(0);
        e.drop_gate(0);
        assert!(e.map.gates.len() == 1 && !matches!(e.drag, Drag::Gate(_)));
    }

    fn gate(x: i32, z: i32) -> Spot {
        Spot { x: x * 100, y: 100, z: z * 100, ..Default::default() }
    }

    #[test]
    fn the_check_finds_what_is_missing() {
        let mut m = Map::new(0, Default::default());
        m.objects.clear();
        assert!(check(&m, &flat)[0].1);
        m.gates = vec![gate(0, 0), gate(0, 40), gate(40, 80)];
        line_up(&mut m.gates);
        assert_eq!(check(&m, &flat), []);
        // through the wrong side
        m.gates[1].yaw = (m.gates[1].yaw + 1800) % 3600;
        assert_eq!(check(&m, &flat), [("GATE 2 LOOKS AWAY FROM GATE 3".to_string(), false)]);
        line_up(&mut m.gates);
        m.objects.push(Obj { z: 4000, ..kit::fresh(kit::BLOCK) });
        assert!(check(&m, &flat)[0].0.contains("GATE 2 STANDS IN A BLOCK"));
        m.objects.clear();
        m.water = Some((5.0 / UNIT) as i16);
        assert_eq!(check(&m, &flat).len(), 4);
        m.water = None;
        // the start behind the first gate
        m.pad = Some(gate(0, 20));
        assert!(check(&m, &flat)[0].1);
        m.pad = Some(gate(0, -20));
        assert_eq!(check(&m, &flat), []);
        m.gates.clear();
        m.rules.mode = crate::custom::FREESTYLE;
        assert_eq!(check(&m, &flat), []);
    }

    #[test]
    fn rays_find_turned_things() {
        let o = Obj { x: 1000, z: 0, yaw: 450, size: [100, 30, 2], ..kit::fresh(kit::WALL) };
        let p = foot(&o, &flat);
        // its long side goes along the diagonal
        let far = outward(vec3(4.5, 1.0, 0.0), o.yaw) + p;
        let d = Vec3::NEG_Y;
        assert!(ray_box(far + Vec3::Y * 20.0, d, &o, p).is_some());
        assert!(ray_box(p + outward(vec3(0.0, 20.0, 4.5), o.yaw), d, &o, p).is_none());
        let v = vec3(1.0, 2.0, 3.0);
        assert!((local(outward(v, 700), 700) - v).length() < 1e-5);
        assert!((ray_box(p + Vec3::Y * 20.0, d, &o, p).unwrap() - 17.0).abs() < 1e-3);
    }
}
