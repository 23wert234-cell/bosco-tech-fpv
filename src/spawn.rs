//! The place where flights start when it isn't the pad: picked on the map seen
//! from above, kept for every map, and only used where no time, record or
//! round depends on it.
use crate::editor::ui::{Ui, AMBER, DIM, GREEN, TEXT};
use crate::wing::Scene;
use crate::*;
use ::std::cell::Cell;
use ::std::collections::BTreeMap;
use ::std::f32::consts::{PI, TAU};

const FILE: &str = "starts.json";
/// this far inside the edge of the map, m
const EDGE: f32 = 15.0;
/// free height above it, m
const ROOM: f32 = 2.5;
/// steeper ground than this lets an aircraft slide
const STEEP: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Start {
    /// on the ground or the roof
    pub at: Vec3,
    pub yaw: f32,
    /// where the pilot stands
    pilot: Vec3,
}

thread_local! {
    static START: Cell<Option<Start>> = const { Cell::new(None) };
    /// the answer of `kept`
    static SEEN: std::cell::RefCell<Option<(String, bool)>> = const { std::cell::RefCell::new(None) };
}

/// The chosen start of this flight, None: the pad.
pub fn chosen() -> Option<Start> {
    START.get()
}

/// Where this flight starts and comes back to.
pub fn home() -> (Vec3, f32) {
    chosen().map_or_else(active_pad, |s| (s.at, s.yaw))
}

/// Where the pilot stands and looks: near the start.
pub fn pilot(terr: &Terrain) -> (Vec3, f32) {
    let (pad, yaw) = home();
    let (at, look) = pilot_station(pad, yaw, terr);
    (chosen().map_or(at, |s| s.pilot), look)
}

/// May a flight start anywhere? Not in a race, whose times would mean nothing,
/// and not where a round has starting places of its own. Freestyle servers
/// don't check where somebody is, see server/src/room/checks.rs.
pub fn allowed(race_mode: u8, server: Option<u8>) -> bool {
    race_mode == 1 && server.is_none_or(|mode| mode == 1)
}

// ---- kept for every map ----

type Kept = BTreeMap<String, [f32; 3]>;

fn load() -> Kept {
    let fine = |k: Kept| k.values().flatten().all(|v| v.is_finite()).then_some(k);
    saves::read(FILE, |b| serde_json::from_slice(b).ok().and_then(fine)).unwrap_or_default()
}

/// None: from the pad again.
pub fn keep(map: &str, s: Option<Start>) {
    SEEN.set(None);
    let mut all = load();
    match s {
        Some(s) => all.insert(map.into(), [s.at.x, s.at.z, s.yaw]),
        None => all.remove(map),
    };
    if let Ok(t) = serde_json::to_vec(&all) {
        saves::write(FILE, t);
    }
}

/// Is there a place for this map? (The menu asks in every frame.)
pub fn kept(map: &str) -> bool {
    SEEN.with_borrow_mut(|s| {
        if s.as_ref().is_none_or(|s| s.0 != map) {
            *s = Some((map.into(), load().contains_key(map)));
        }
        s.as_ref().is_some_and(|s| s.1)
    })
}

/// BACK TO THE PAD in the options; `here`: it is the map that is flown.
pub fn forget(map: &str, here: bool) {
    keep(map, None);
    if here {
        START.set(None);
    }
}

/// For a flight on `map` (None: it has to start from the pad). What was free
/// once may not be any more, or not for this aircraft.
pub fn enter(map: Option<&str>, class: usize, sc: &Scene) {
    let kept = map.and_then(|m| load().get(m).copied());
    START.set(kept.and_then(|[x, z, yaw]| nearest(sc, class, vec2(x, z), yaw)));
    if let Some(s) = chosen() {
        eprintln!("start: at {:.1} instead of the pad", s.at);
    }
}

// ---- where an aircraft can stand ----

/// The highest solid thing at a spot, trees aside.
fn top(sc: &Scene, x: f32, z: f32) -> f32 {
    let ground = sc.terr.height(x, z);
    let mut y = ground;
    if places::active() {
        let from = vec3(x, solid::peak(x, z, 0.5).unwrap_or(ground).max(ground) + 1.0, z);
        let deep = from.y - ground;
        y = y.max(from.y - places::ray(from, Vec3::NEG_Y, deep).unwrap_or(deep));
    }
    boxes(sc).filter(|(c, h)| (x - c.x).abs() < h.x && (z - c.z).abs() < h.z).map(|(c, h)| c.y + h.y).fold(y, f32::max)
}

/// (centre, half size) of all that is solid
fn boxes<'a>(sc: &Scene<'a>) -> impl Iterator<Item = (Vec3, Vec3)> + 'a {
    sc.landmarks.iter().filter(|l| !is_water(l)).map(|l| (l.0, l.1 * 0.5)).chain(sc.structs.iter().map(|s| (s.c, s.h)))
}

/// Around the middle of an aircraft, m.
fn radius(class: usize) -> f32 {
    if is_wing(class) { wing::size(class).half + 0.5 } else { ((QUAD_ARM + PROP_R) * DRONE_SPECS[class].vis_scale + 0.3).max(0.7) }
}

/// The surface at a spot if something of radius `r` can stand there and rise.
fn stand(sc: &Scene, x: f32, z: f32, r: f32) -> Option<Vec3> {
    let (ox, oz, sx, sz) = active_map_bounds();
    let inside = |v: f32, o: f32, s: f32| v > o + EDGE && v < o + s - EDGE;
    if !(inside(x, ox, sx) && inside(z, oz, sz)) {
        return None;
    }
    if sc.obstacles.iter().any(|o| !o.broken() && vec2(o.p.x - x, o.p.z - z).length() < o.r + r + 0.3) {
        return None;
    }
    let y = top(sc, x, z);
    let p = vec3(x, y, z);
    let wet = |l: &Landmark| is_water(l) && (x - l.0.x).abs() < l.1.x * 0.5 + r && (z - l.0.z).abs() < l.1.z * 0.5 + r && l.0.y + l.1.y * 0.5 > y - 0.1;
    // (what is quickly known first: the middle of a sea is far from the shore)
    if sc.landmarks.iter().any(|l| wet(l)) || places::in_stream(p + Vec3::Y * 0.05) || voxel::active() && (y <= voxel::WATER_TOP || voxel::is_plant(p - Vec3::Y * 0.5)) {
        return None;
    }
    // a rail or a mast between the points above
    let thin = |(c, h): (Vec3, Vec3)| (x - c.x).abs() < h.x + r && (z - c.z).abs() < h.z + r && c.y + h.y > y + STEEP * r + 0.1 && c.y - h.y < y + ROOM;
    let level = || [r * 0.5, r].iter().all(|&far| {
        (0..8).all(|k| {
            let (s, c) = (k as f32 * TAU / 8.0).sin_cos();
            (top(sc, x + c * far, z + s * far) - y).abs() <= STEEP * far + 0.03
        })
    });
    (!boxes(sc).any(thin) && level() && solid::is_free(vec3(x - r, y + STEEP * r + 0.1, z - r), vec3(x + r, y + ROOM, z + r))).then_some(p)
}

/// The free place nearest to a spot.
pub fn nearest(sc: &Scene, class: usize, at: Vec2, yaw: f32) -> Option<Start> {
    let r = radius(class);
    let (ox, oz, sx, sz) = active_map_bounds();
    let at = at.clamp(vec2(ox, oz) + EDGE + 0.1, vec2(ox + sx, oz + sz) - EDGE - 0.1);
    let good = |q: Vec2| stand(sc, q.x, q.y, r).filter(|&p| !is_wing(class) || wing::can_launch(class, p, yaw, sc));
    // rings further and further out, wider apart where it no longer matters
    let mut far = 0.0f32;
    let found = loop {
        let n = ((far * TAU / (1.5 + far * 0.08)) as usize).max(1);
        if let Some(p) = (0..n).find_map(|k| good(at + Vec2::from_angle(k as f32 * TAU / n as f32) * far)) {
            break p;
        }
        far += 1.0 + far * 0.06;
        if far > sx.max(sz) {
            return None;
        }
    };
    Some(Start { at: found, yaw, pilot: beside(sc, found, yaw) })
}

/// A place for the pilot: as at the pad, or closer by. Never behind the start,
/// from where the chase camera looks.
fn beside(sc: &Scene, at: Vec3, yaw: f32) -> Vec3 {
    let turn = Quat::from_rotation_y(yaw);
    let usual = vec3(6.5, 0.0, -5.5);
    [usual, vec3(-6.5, 0.0, -5.5), vec3(4.0, 0.0, -3.5), vec3(-4.0, 0.0, -3.5), vec3(3.0, 0.0, -2.0), vec3(-3.0, 0.0, -2.0), vec3(2.0, 0.0, -1.0), vec3(-2.0, 0.0, -1.0)]
        .into_iter()
        .find_map(|o| {
            let q = at + turn * o;
            stand(sc, q.x, q.z, 0.4).filter(|p| (p.y - at.y).abs() < 3.0)
        })
        .unwrap_or(at + turn * vec3(2.0, 0.0, -1.0))
}

// ---- the map from above ----

const FOV: f32 = PI / 3.0;
/// all but straight down, so that the top of the picture has a direction
const DOWN: f32 = -1.55;
const LOW: f32 = 25.0;
/// a click may slip by so much, of the height of the window
const SLIP: f32 = 0.012;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    None,
    /// fly from the place that is shown now
    Fly,
    Close,
}

pub struct Pick {
    pub map: String,
    /// no flight has begun yet
    pub before: bool,
    ui: Ui,
    /// what was pointed at, and the free place next to it; None: the pad
    aim: Vec2,
    spot: Option<Start>,
    yaw: f32,
    /// `aim` was moved by keys or a stick and is looked at when they rest
    moving: bool,
    /// the pad was chosen
    pad: bool,
    /// the drone's own place
    drone: Option<(Vec2, f32)>,
    view: Vec2,
    high: f32,
    eye: Vec3,
    drag: Option<(Vec2, Vec2, bool)>,
    pinch: Option<f32>,
    turning: f32,
    act: Act,
    fresh: bool,
}

/// A controller: the place to the right and down the picture, the turn to the
/// left, buttons that are held and that were just pressed (none of a radio,
/// whose switches may be on all the time).
#[derive(Clone, Copy, Default)]
pub struct Pad {
    pub go: Vec2,
    pub turn: f32,
    pub held: u32,
    pub pressed: u32,
}

fn down() -> (Vec3, Vec3, Vec3) {
    let f = vec3(0.0, DOWN.sin(), -DOWN.cos());
    (f, Vec3::X, Vec3::X.cross(f))
}

/// Which way from `a` to `b`, as the heading of an aircraft.
fn towards(a: Vec2, b: Vec2) -> f32 {
    (a.x - b.x).atan2(a.y - b.y)
}

impl Pick {
    pub fn new(map: String, drone: Option<(Vec3, f32)>) -> Pick {
        let (at, yaw) = home();
        Pick {
            map,
            before: drone.is_none(),
            ui: Ui::default(),
            aim: vec2(at.x, at.z),
            spot: chosen(),
            yaw,
            moving: false,
            pad: chosen().is_none(),
            drone: drone.map(|(p, yaw)| (vec2(p.x, p.z), yaw)),
            view: vec2(at.x, at.z),
            high: 170.0f32.min(Self::most()),
            eye: at,
            drag: None,
            pinch: None,
            turning: 0.0,
            act: Act::None,
            fresh: true,
        }
    }

    /// From here the whole map is in the picture.
    fn most() -> f32 {
        let (_, _, sx, sz) = active_map_bounds();
        (sx.max(sz) * 0.5 / (FOV * 0.5).tan() * 1.05).clamp(LOW * 2.0, 1500.0)
    }

    /// Of the distances at which things are left out or fade.
    pub fn sight(&self) -> f32 {
        1.0f32.max(self.high / 350.0)
    }

    fn metres_per_unit(&self) -> f32 {
        2.0 * self.high * (FOV * 0.5).tan() / screen_height()
    }

    fn ray(&self, m: Vec2) -> Vec3 {
        let (f, r, u) = down();
        let t = (FOV * 0.5).tan();
        let (x, y) = (m.x / screen_width() * 2.0 - 1.0, 1.0 - m.y / screen_height() * 2.0);
        (f + r * (x * t * screen_width() / screen_height()) + u * (y * t)).normalize()
    }

    fn on_screen(&self, p: Vec3) -> Vec2 {
        let (f, r, u) = down();
        let d = p - self.eye;
        let t = (FOV * 0.5).tan() * d.dot(f).max(1.0);
        let half = vec2(screen_width(), screen_height()) * 0.5;
        half + vec2(d.dot(r), -d.dot(u)) / t * half.y
    }

    fn zoom(&mut self, by: f32, m: Vec2) {
        let was = self.metres_per_unit();
        self.high = (self.high * by).clamp(LOW, Self::most());
        // what is under the pointer stays there
        self.view += (m - vec2(screen_width(), screen_height()) * 0.5) * (was - self.metres_per_unit());
    }

    fn look(&mut self, sc: &Scene, class: usize) {
        self.moving = false;
        self.pad = false;
        self.spot = nearest(sc, class, self.aim, self.yaw);
    }

    /// What is chosen now, for `keep`.
    pub fn result(&self) -> Option<Start> {
        self.spot.filter(|_| !self.pad)
    }

    /// Before the picture is drawn: moves and places the camera.
    pub fn step(&mut self, sc: &Scene, class: usize, cam: &mut Camera3D, dt: f32, pad: Option<Pad>) {
        // the key or click that opened it chooses nothing yet
        if !std::mem::take(&mut self.fresh) {
            self.input(sc, class, dt, pad);
        }
        let (ox, oz, w, l) = active_map_bounds();
        self.view = self.view.clamp(vec2(ox, oz), vec2(ox + w, oz + l));
        self.eye = vec3(self.view.x, sc.terr.height(self.view.x, self.view.y) + self.high, self.view.y);
        cam.position = self.eye;
        cam.target = self.eye + down().0;
        cam.up = Vec3::Y;
        cam.fovy = FOV;
    }

    fn input(&mut self, sc: &Scene, class: usize, dt: f32, pad: Option<Pad>) {
        let m = Vec2::from(mouse_position());
        let mid = vec2(screen_width(), screen_height()) * 0.5;
        let down = |k: &[KeyCode]| k.iter().any(|&k| is_key_down(k)) as u8 as f32;
        let hit = |k: &[KeyCode]| k.iter().any(|&k| is_key_pressed(k));
        use KeyCode::*;

        // ---- the view ----
        let ctrl = is_key_down(LeftControl) || is_key_down(RightControl);
        let wheel = mouse_wheel().1;
        if wheel != 0.0 {
            self.zoom(if wheel > 0.0 { 0.85 } else { 1.0 / 0.85 }, m);
        }
        let mut near = down(&[PageUp]) - down(&[PageDown]);
        if !ctrl {
            near += down(&[Equal, KpAdd]) - down(&[Minus, KpSubtract]);
        }
        let pad = pad.unwrap_or_default();
        near += (pad.held >> 5 & 1) as f32 - (pad.held >> 4 & 1) as f32;
        if near != 0.0 {
            self.zoom((-near * 1.6 * dt).exp(), mid);
        }
        let fingers = touches();
        if let [a, b] = &fingers[..] {
            let wide = a.position.distance(b.position).max(1.0);
            if let Some(was) = self.pinch.replace(wide) {
                self.zoom(was / wide, m);
            }
            // two fingers choose nothing
            self.drag = None;
        } else {
            self.pinch = None;
        }
        if self.pinch.is_none() && !self.ui.over() && is_mouse_button_pressed(MouseButton::Left) {
            self.drag = Some((m, m, false));
        }
        let mut picked = None;
        if let Some((from, last, far)) = self.drag {
            let far = far || m.distance(from) > SLIP * screen_height();
            if far {
                self.view -= (m - last) * self.metres_per_unit();
            }
            self.drag = Some((from, m, far));
            if !is_mouse_button_down(MouseButton::Left) {
                self.drag = None;
                picked = (!far).then_some(from);
            }
        }

        // ---- the place ----
        if let Some(p) = picked {
            let d = self.ray(p);
            let hit = self.eye + d * pvp::ray(sc, self.eye, d, 4000.0);
            self.aim = vec2(hit.x, hit.z);
            self.look(sc, class);
        }
        let go = vec2(down(&[D, Right]) - down(&[A, Left]), down(&[S, Down]) - down(&[W, Up])) + pad.go;
        if go.length() > 0.05 {
            let (ox, oz, w, l) = active_map_bounds();
            self.aim = (self.aim + go.clamp_length_max(1.0) * self.high * 0.7 * dt).clamp(vec2(ox, oz), vec2(ox + w, oz + l));
            self.moving = true;
            // and it stays in sight
            let room = mid * self.metres_per_unit() * 0.5;
            self.view = self.view.clamp(self.aim - room, self.aim + room);
        } else if self.moving {
            self.look(sc, class);
        }

        // ---- the direction ----
        let turn = down(&[Q]) - down(&[E]) + pad.turn + self.turning;
        if turn.abs() > 0.05 {
            self.yaw = (self.yaw + turn * 1.8 * dt + PI).rem_euclid(TAU) - PI;
        }
        let was = self.yaw;
        if is_mouse_button_down(MouseButton::Right) && !self.ui.over() {
            let to = self.view + (m - mid) * self.metres_per_unit();
            let from = self.result().map_or(self.aim, |s| vec2(s.at.x, s.at.z));
            if to.distance(from) > 1.0 {
                self.yaw = towards(from, to);
            }
        }
        if (was != self.yaw || turn.abs() > 0.05) && self.pad {
            // the pad has a direction of its own: this is a place beside it
            self.look(sc, class);
        }
        if let Some(s) = self.spot.as_mut().filter(|_| !self.pad) {
            s.yaw = self.yaw;
        }

        if hit(&[H]) {
            self.to_drone(sc, class);
        }
        if hit(&[P, Backspace]) {
            self.to_pad();
        }
        if hit(&[Enter, KpEnter]) || pad.pressed & 1 != 0 {
            if self.moving {
                self.look(sc, class);
            }
            self.act = Act::Fly;
        }
        if hit(&[Escape]) || pad.pressed & 1 << 1 != 0 {
            self.act = Act::Close;
        }
    }

    fn to_drone(&mut self, sc: &Scene, class: usize) {
        if let Some((at, yaw)) = self.drone {
            (self.aim, self.view, self.yaw) = (at, at, yaw);
            self.look(sc, class);
        }
    }

    fn to_pad(&mut self) {
        let (at, yaw) = active_pad();
        (self.aim, self.yaw, self.pad, self.moving) = (vec2(at.x, at.z), yaw, true, false);
        self.view = self.aim;
    }

    /// Over the picture; also says what was chosen, once.
    pub fn draw(&mut self, sc: &Scene, class: usize) -> Act {
        self.ui.begin();
        let (sw, sh, k) = (screen_width(), screen_height(), self.ui.k);
        // dark where no flight can start
        let (ox, oz, w, l) = active_map_bounds();
        let flat = self.eye.y - self.high;
        let a = self.on_screen(vec3(ox + EDGE, flat, oz + EDGE)).clamp(Vec2::ZERO, vec2(sw, sh));
        let b = self.on_screen(vec3(ox + w - EDGE, flat, oz + l - EDGE)).clamp(Vec2::ZERO, vec2(sw, sh));
        let dark = Color::new(0.02, 0.03, 0.04, 0.6);
        for (x, y, w, h) in [(0.0, 0.0, sw, a.y), (0.0, b.y, sw, sh - b.y), (0.0, a.y, a.x, b.y - a.y), (b.x, a.y, sw - b.x, b.y - a.y)] {
            draw_rectangle(x, y, w, h, dark);
        }
        let mark = |at: Vec2, y: f32| self.on_screen(vec3(at.x, y, at.y));
        let (pad, pad_yaw) = active_pad();
        let label = |p: Vec2, t: &str, c: Color| {
            draw_circle(p.x, p.y, 5.0 * k, Color { a: 0.9, ..c });
            draw_circle_lines(p.x, p.y, 5.0 * k, 1.5, BLACK);
            let w = self.ui.width(t, 15.0);
            draw_rectangle(p.x + 9.0 * k, p.y - 9.0 * k, w + 8.0 * k, 18.0 * k, Color::new(0.03, 0.04, 0.06, 0.75));
            self.ui.text(t, p.x + 13.0 * k, p.y + 5.0 * k, 15.0, c);
        };
        if !self.pad {
            label(mark(vec2(pad.x, pad.z), sc.terr.height(pad.x, pad.z)), "PAD", TEXT);
        }
        if let Some((at, _)) = self.drone {
            label(mark(at, sc.terr.height(at.x, at.y)), "DRONE", Color::new(0.4, 0.9, 1.0, 1.0));
        }
        let pointed = mark(self.aim, sc.terr.height(self.aim.x, self.aim.y));
        let (at, yaw) = match self.result() {
            _ if self.moving => (pointed, self.yaw),
            Some(s) => (self.on_screen(s.at), self.yaw),
            None => (self.on_screen(pad), pad_yaw),
        };
        let moved = !self.moving && self.result().is_some_and(|s| vec2(s.at.x, s.at.z).distance(self.aim) > 1.5);
        if moved {
            draw_line(pointed.x, pointed.y, at.x, at.y, 2.0, AMBER);
            draw_circle_lines(pointed.x, pointed.y, 6.0 * k, 2.0, AMBER);
        }
        arrow(at, yaw, k, if self.moving { AMBER } else { GREEN });

        // ---- words and buttons ----
        let finger = touch::on();
        let head = Rect::new(0.0, 0.0, sw, 58.0 * k);
        self.ui.panel(head);
        self.ui.text("PLACE TO START", 18.0 * k, 25.0 * k, 24.0, GREEN);
        let w = self.ui.width("PLACE TO START", 24.0);
        self.ui.text(&self.map, 18.0 * k + w + 20.0 * k, 25.0 * k, 18.0, TEXT);
        let help = if finger {
            "TAP: THE PLACE   DRAG: MOVE THE MAP   TWO FINGERS: ZOOM"
        } else if PAD_LATCH.load(std::sync::atomic::Ordering::Relaxed) {
            "RIGHT STICK: THE PLACE   LEFT STICK: DIRECTION   L1 / R1: ZOOM   A: FLY   B: BACK"
        } else {
            "CLICK OR W A S D: THE PLACE   RIGHT BUTTON OR Q E: DIRECTION   DRAG: MOVE THE MAP   WHEEL: ZOOM"
        };
        self.ui.text(help, 18.0 * k, 47.0 * k, 15.0, DIM);
        let (note, c) = if self.moving {
            ("", DIM)
        } else if moved {
            ("NO ROOM THERE: THE NEAREST FREE PLACE", AMBER)
        } else if self.pad {
            ("THE PAD", GREEN)
        } else if self.spot.is_none() {
            ("NO FREE PLACE FOUND: THE PAD", AMBER)
        } else {
            ("", DIM)
        };
        if !note.is_empty() {
            let w = self.ui.width(note, 18.0);
            draw_rectangle((sw - w) * 0.5 - 12.0 * k, 68.0 * k, w + 24.0 * k, 26.0 * k, Color::new(0.03, 0.04, 0.06, 0.8));
            self.ui.text(note, (sw - w) * 0.5, 86.0 * k, 18.0, c);
        }
        let tall = if finger { 46.0 } else { 36.0 } * k;
        let bar = Rect::new(0.0, sh - tall - 20.0 * k, sw, tall + 20.0 * k);
        self.ui.panel(bar);
        let gap = 8.0 * k;
        let unit = ((sw - 20.0 * k - 7.0 * gap) / 14.4).min(80.0 * k);
        let mut x = (sw - unit * 14.4 - gap * 7.0) * 0.5;
        let mut next = |wide: f32| {
            let r = Rect::new(x, bar.y + 10.0 * k, unit * wide, tall);
            x += r.w + gap;
            r
        };
        let keys = |t: &'static str, k: &'static str| if finger { t.to_string() } else { format!("{t} [{k}]") };
        if self.ui.button(next(3.0), &keys("FLY FROM HERE", "ENTER"), true, "") {
            self.act = Act::Fly;
        }
        let r = next(3.2);
        if self.ui.button_if(r, &keys("START HERE (DRONE)", "H"), false, "", self.drone.is_some()) {
            self.to_drone(sc, class);
        }
        let r = next(2.8);
        if self.ui.button_if(r, &keys("BACK TO THE PAD", "P"), false, "", !self.pad) {
            self.to_pad();
        }
        self.turning = 0.0;
        for (t, way) in [("< TURN", 1.0), ("TURN >", -1.0)] {
            let r = next(1.1);
            self.ui.button(r, t, false, "");
            if self.ui.hit(r) && is_mouse_button_down(MouseButton::Left) && self.drag.is_none() {
                self.turning = way;
            }
        }
        for (t, by) in [("-", 1.4), ("+", 1.0 / 1.4)] {
            if self.ui.button(next(0.6), t, false, "") {
                self.zoom(by, vec2(sw, sh) * 0.5);
            }
        }
        if self.ui.button(next(2.0), &keys(if self.before { "SKIP" } else { "CANCEL" }, "ESC"), false, "") {
            self.act = Act::Close;
        }
        std::mem::replace(&mut self.act, Act::None)
    }

    pub fn clicked(&mut self) -> bool {
        std::mem::take(&mut self.ui.clicked)
    }
}

/// An aircraft seen from above, and which way it will fly.
fn arrow(at: Vec2, yaw: f32, k: f32, c: Color) {
    let f = vec2(-yaw.sin(), -yaw.cos());
    let r = vec2(-f.y, f.x);
    draw_circle(at.x, at.y, 11.0 * k, Color { a: 0.35, ..c });
    draw_circle_lines(at.x, at.y, 11.0 * k, 2.5 * k, c);
    let (a, tip) = (at + f * 12.0 * k, at + f * 46.0 * k);
    for (w, c) in [(6.0, BLACK), (3.0, c)] {
        draw_line(a.x, a.y, tip.x, tip.y, w * k, c);
    }
    let (b, d) = (at + f * 40.0 * k + r * 9.0 * k, at + f * 40.0 * k - r * 9.0 * k);
    let end = at + f * 58.0 * k;
    draw_triangle(end, b, d, c);
    draw_triangle_lines(end, b, d, 1.5, BLACK);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wing::tests::world;

    /// The world and what is solid in it.
    struct Land(Terrain, Vec<Landmark>, Vec<Prop>, Vec<Obstacle>);

    impl Land {
        fn new(name: &str) -> Land {
            START.set(None);
            let (_, _, t, marks, structs, obs) = world(name, "FREESTYLE");
            Land(t, marks, structs, obs)
        }
        fn scene(&self) -> Scene<'_> {
            Scene { gates: &[], terr: &self.0, landmarks: &self.1, structs: &self.2, obstacles: &self.3 }
        }
    }

    /// Spots all over the map, also outside of it.
    fn spots(n: i32) -> impl Iterator<Item = Vec2> {
        let (ox, oz, sx, sz) = active_map_bounds();
        (-1..=n + 1).flat_map(move |i| (-1..=n + 1).map(move |j| vec2(ox + sx * i as f32 / n as f32, oz + sz * j as f32 / n as f32)))
    }

    /// Lets it stand and then fly up for a moment.
    fn try_out(land: &mut Land, class: usize, s: Start) -> Drone {
        START.set(Some(s));
        let mut d = Drone::new();
        (d.class, d.acro) = (class, false);
        place_on_pad(&mut d, &land.0);
        let wet = water_rects(&land.1);
        for i in 0..110 {
            if is_wing(class) {
                wing::prepare(&mut d, &land.scene());
            }
            d.on_pad = i < 20;
            let climb = if is_wing(class) { wing::tests::climb(&d) } else { 0.0 };
            let cmd = if i < if is_wing(class) { 20 } else { 50 } { [0.0; 4] } else { [climb, 0.0, 0.0, 0.8] };
            let from = d.pos;
            wing::tests::step(&mut d, 1.0 / 60.0, cmd, &mut [], &land.0, 1.0);
            assert!(!nature::in_water(&wet, d.pos), "in the water at {}", d.pos);
            if solid::active() {
                d.collide_blocks(from, 1.0);
            }
            wing::tests::bump_world(&mut d, &land.1, &land.2, &mut land.3);
            if i == 49 && !is_wing(class) {
                assert!((d.pos - s.at).length() < 0.6, "stood at {} and is at {}", s.at, d.pos);
            }
        }
        d
    }

    #[test]
    fn whatever_is_pointed_at_the_start_is_free() {
        for name in FREE_WORLDS {
            let mut land = Land::new(name);
            let (ox, oz, sx, sz) = active_map_bounds();
            let (mut own, mut all) = (0, 0);
            for q in spots(5) {
                let s = nearest(&land.scene(), 5, q, 0.7).unwrap_or_else(|| panic!("{name}: nothing for {q}"));
                assert!(s.at.x > ox && s.at.x < ox + sx && s.at.z > oz && s.at.z < oz + sz, "{name}: {} is outside", s.at);
                let d = try_out(&mut land, 5, s);
                assert!(d.crashes == 0 && d.pos.y > s.at.y + 0.5, "{name}: from {} to {} with {} crashes", s.at, d.pos, d.crashes);
                own += (vec2(s.at.x, s.at.z).distance(q) < 0.1) as u32;
                all += 1;
            }
            println!("{name}: {own} of {all} as pointed at");
            assert!(own > 0, "{name}: nothing is ever free");
        }
    }

    #[test]
    fn planes_get_a_place_they_can_launch_from() {
        for name in FREE_WORLDS {
            let mut land = Land::new(name);
            for class in [FIRST_WING, FIRST_WING + 4] {
                for q in spots(2) {
                    let s = nearest(&land.scene(), class, q, 2.0).unwrap_or_else(|| panic!("{name}: nothing for {q}"));
                    let d = try_out(&mut land, class, s);
                    assert!(d.crashes == 0, "{name}, class {class}: crashed after a start at {}", s.at);
                    assert!((d.pos - s.at).length() > 5.0, "{name}, class {class}: still at {}", d.pos);
                }
            }
        }
    }

    #[test]
    fn stands_on_roofs_but_not_in_houses_water_or_trees() {
        let flat = || Terrain { h: vec![0.0; 9] };
        voxel::leave();
        places::leave();
        set_active_map_bounds(-200.0, -200.0, 400.0, 400.0);
        let house = (vec3(50.0, 5.0, 0.0), vec3(20.0, 10.0, 20.0), WHITE);
        let pond = (vec3(-60.0, 0.0, 0.0), vec3(40.0, 1.0, 40.0), Color::new(0.1, 0.3, 0.6, 1.0));
        assert!(is_water(&pond));
        let tree = Obstacle::new(vec3(0.0, 0.0, 60.0), 2.0, Species::Pine);
        let mut land = Land(flat(), vec![house, pond], Vec::new(), vec![tree]);
        let at = |land: &Land, x: f32, z: f32| nearest(&land.scene(), 5, vec2(x, z), 0.0).unwrap().at;
        assert_eq!(at(&land, 0.0, 0.0), Vec3::ZERO, "open ground, exactly there");
        assert_eq!(at(&land, 50.0, 0.0), vec3(50.0, 10.0, 0.0), "on the roof");
        assert!((at(&land, 59.8, 0.0).x - 59.8).abs() > 0.3, "not on its edge");
        let shore = at(&land, -60.0, 0.0);
        assert!((shore.x + 60.0).abs() > 20.0 || shore.z.abs() > 20.0, "in the pond: {shore}");
        assert!(vec2(at(&land, 0.0, 60.0).x, at(&land, 0.0, 60.0).z - 60.0).length() > 2.0, "in the tree");
        assert!(at(&land, 900.0, 0.0).x < 200.0, "outside");
        // a tree that is gone is in nobody's way
        land.3[0].hp = 0.0;
        assert_eq!(at(&land, 0.0, 60.0), vec3(0.0, 0.0, 60.0));
        // the pilot stands beside it, not in the picture of the chase camera
        let roof = nearest(&land.scene(), 5, vec2(50.0, 0.0), 0.0).unwrap();
        assert!(roof.pilot.z < roof.at.z && (roof.pilot.y - roof.at.y).abs() < 0.1, "{roof:?}");
        // a slope is no place to stand
        land.0.h = (0..9).map(|i| (i % 3) as f32 * 200.0).collect();
        land.1.clear();
        assert_eq!(nearest(&land.scene(), 5, Vec2::ZERO, 0.0), None);
    }

    #[test]
    fn every_way_back_leads_to_the_chosen_place() {
        let land = Land::new(crate::minigames::arena::LEA);
        set_active_pad(vec3(0.0, land.0.height(0.0, 0.0), 0.0), 0.0);
        let s = nearest(&land.scene(), 5, vec2(120.0, -90.0), 1.0).unwrap();
        START.set(Some(s));
        for real in [false, true] {
            let mut d = Drone::new();
            d.real = real;
            if real { d.back_to_start(&[], &land.0) } else { d.respawn(&[], &land.0) }
            assert!((d.pos - s.at).length() < 0.1, "{}", d.pos);
            assert!((d.yaw() - 1.0).abs() < 1e-3);
        }
        assert_eq!(home(), (s.at, 1.0));
        START.set(None);
        let mut d = Drone::new();
        d.respawn(&[], &land.0);
        assert!(d.pos.length() < 1.0 + d.pos.y.abs());
        assert_eq!(home(), active_pad());
    }

    #[test]
    fn races_and_rounds_keep_their_pad() {
        // race, freestyle, ranked; the servers 0 race, 1 freestyle, 2 Kamikaze, 3 dogfight, 4 mini games
        assert!(allowed(1, None) && allowed(1, Some(1)));
        for mode in [0, 2] {
            assert!(!allowed(mode, None) && !allowed(mode, Some(0)));
        }
        for server in [0, 2, 3, 4] {
            assert!(!allowed(1, Some(server)));
        }
    }

    #[test]
    fn every_map_keeps_its_own_place() {
        let dir = saves::test_dir("starts");
        let land = Land::new(crate::minigames::arena::LEA);
        let sc = land.scene();
        let s = |x: f32| nearest(&sc, 5, vec2(x, 50.0), 0.5);
        keep(crate::places::DOCK, s(100.0));
        keep("custom/MY MAP", s(-100.0));
        enter(Some(crate::places::DOCK), 5, &sc);
        assert_eq!(chosen().map(|c| (c.at, c.yaw)), s(100.0).map(|c| (c.at, c.yaw)));
        enter(Some("custom/MY MAP"), 5, &sc);
        assert_eq!(chosen().map(|c| c.at), s(-100.0).map(|c| c.at));
        // a race, another map, and back to the pad
        enter(None, 5, &sc);
        assert_eq!(chosen(), None);
        enter(Some("Fjordland"), 5, &sc);
        assert_eq!(chosen(), None);
        keep(crate::places::DOCK, None);
        enter(Some(crate::places::DOCK), 5, &sc);
        assert_eq!(chosen(), None);
        enter(Some("custom/MY MAP"), 5, &sc);
        assert!(chosen().is_some());
        // a broken file is the pad, not the end of the game
        std::fs::write(dir.join(FILE), b"{\"DryDock\":[1,").unwrap();
        enter(Some(crate::places::DOCK), 5, &sc);
        assert_eq!(chosen(), None);
        saves::HERE.set(None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_arrow_points_where_the_aircraft_flies() {
        for (to, dir) in [(vec2(0.0, -5.0), Vec3::NEG_Z), (vec2(5.0, 0.0), Vec3::X), (vec2(-3.0, 3.0), vec3(-1.0, 0.0, 1.0).normalize())] {
            let f = orient(towards(Vec2::ZERO, to), 0.0, 0.0) * Vec3::NEG_Z;
            assert!(f.distance(dir) < 1e-4, "{to}: {f}");
        }
    }
}
