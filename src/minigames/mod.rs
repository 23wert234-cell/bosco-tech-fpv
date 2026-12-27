//! MINI GAMES on this side: the arenas and what lives in them, what the pilot
//! does there, and the HUD. The server owns scores, ball, goats and votes;
//! its rules are in server/src/room/mini, and the same code runs here.
//! Everything of a game is in the coordinates of its arena, see `Site`.
pub mod arena;
pub mod ball;
mod film;
mod geo;
pub mod herd;
mod models;
pub mod ribbon;
mod sound;
pub use crate::local::room::mini as rules;
use super::*;
use crate::net::{proto::*, NetClient};
pub use arena::Site;
use arena::TEAM;
use geo::Geo;
pub use rules::arena::{of_game, Arena, GAMES, NAMES};
use rules::arena::*;

const GREEN: Color = Color::new(0.45, 1.0, 0.6, 1.0);
const AMBER: Color = Color::new(1.0, 0.78, 0.25, 1.0);
const RED: Color = Color::new(1.0, 0.45, 0.35, 1.0);
const GREY: Color = Color::new(0.75, 0.80, 0.86, 1.0);
const MAX_PARTS: usize = 420;
/// s the rules stay on the screen
const HELP_S: f32 = 14.0;

/// What to do, in one line each.
const HELP: [[&str; 2]; GAMES] = [
    ["CUT THE OTHERS' RIBBONS: FLY THROUGH THEM", "EVERY CUT IS A POINT  ·  WATCH YOUR OWN RIBBON, IT GROWS AGAIN"],
    ["PUSH THE BALL INTO THE OTHER TEAM'S GOAL", "FASTER HITS SEND IT FURTHER  ·  GOAL 3 POINTS, PASS 1"],
    ["DRIVE THE GOATS INTO YOUR PEN", "THEY RUN AWAY FROM YOU: FLY LOW AND COME FROM BEHIND"],
    ["KEEP THE DRIFTING CARS IN THE PICTURE", "CLOSE, IN THE MIDDLE AND STEADY  ·  A LONG TAKE COUNTS UP TO x3"],
    ["FILM THE RIDERS, BEST IN THE AIR", "JUMPS x2.5, TRICKS x4  ·  A LONG TAKE COUNTS UP TO x3"],
];

/// Confetti, smoke and dust.
struct Part {
    p: Vec3,
    v: Vec3,
    age: f32,
    life: f32,
    r: (f32, f32),
    col: Color,
    /// falls, or is slowed by the air
    fall: f32,
    paper: bool,
}

/// Another pilot, as it is on the screen, in the arena's coordinates.
#[derive(Clone, Copy)]
pub struct Flyer {
    pub id: u16,
    pub pos: Vec3,
    pub vel: Vec3,
    /// in the air and in the game
    pub up: bool,
    pub jump: u8,
}

/// Everything but the games: particles, notes, sounds.
pub struct Stage {
    parts: Vec<Part>,
    seed: u32,
    snd: sound::Sounds,
    vol: f32,
    /// what happened, for a moment in the middle of the screen
    note: (String, Color, f32),
    /// from the arena to the map
    m: Mat4,
}

impl Stage {
    /// -1..1
    fn rnd(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / 8_388_608.0 - 1.0
    }
    fn rnd3(&mut self) -> Vec3 {
        vec3(self.rnd(), self.rnd(), self.rnd())
    }
    fn part(&mut self, p: Part) {
        if self.parts.len() < MAX_PARTS {
            self.parts.push(p);
        }
    }
    fn confetti(&mut self, at: Vec3, n: usize, speed: f32, cols: &[Color]) {
        for i in 0..n {
            let v = self.rnd3() * speed + Vec3::Y * speed * 0.7;
            let life = 1.6 + self.rnd().abs() * 1.6;
            self.part(Part { p: at, v, age: 0.0, life, r: (0.09, 0.09), col: cols[i % cols.len()], fall: 5.0, paper: true });
        }
    }
    fn puff(&mut self, at: Vec3, v: Vec3, life: f32, r: (f32, f32), col: Color) {
        let v = v + self.rnd3() * 0.6;
        self.part(Part { p: at, v, age: 0.0, life, r, col, fall: 0.0, paper: false });
    }
    fn say(&mut self, t: String, col: Color) {
        self.note = (t, col, 2.4);
    }
    fn step(&mut self, dt: f32) {
        self.note.2 -= dt;
        for p in &mut self.parts {
            p.age += dt;
            p.v.y -= p.fall * dt;
            p.v *= 1.0 - if p.paper { 2.2 } else { 1.3 } * dt;
            p.p += p.v * dt;
            if p.p.y < 0.03 {
                (p.p.y, p.v) = (0.03, Vec3::ZERO);
            }
        }
        self.parts.retain(|p| p.age < p.life);
    }
}

pub struct MiniGames {
    models: models::Models,
    site: Option<Site>,
    stage: Stage,
    spawn: Option<Vec3>,
    help: f32,
    side: Option<u8>,
    ribbons: ribbon::Ribbons,
    ball: ball::View,
    herd: herd::View,
    film: film::View,
    solid: Geo,
    glow: Geo,
    demo: bool,
    demo_run: bool,
}

/// The aeroplanes stay in the hangar: too fast for a cage.
pub fn no_planes(game: u8) -> bool {
    game == BALL
}

/// `menu_sub` of SOLO > MINI GAMES
pub const MENU: usize = shelf::LAST + 1;

/// Its rows; bots and their level are those of the dogfight.
pub fn solo_rows(p: &net::Profile) -> Vec<String> {
    let a = p.place();
    let mut rows = vec![
        "START THE GAME".into(),
        format!("GAME            {}", NAMES[a.game as usize]),
        format!("BOTS            {}", p.bots),
        format!("LEVEL           {}", LEVELS[p.level as usize]),
    ];
    if places(a.game).count() > 1 {
        rows.push(format!("PLACE           {}", pretty_world(a.name)));
    }
    rows
}

fn places(game: u8) -> impl Iterator<Item = &'static Arena> {
    ARENAS.iter().filter(move |a| a.game == game)
}

/// The same page while on a server: the vote, for pads, radios and fingers.
pub fn vote_rows(mp: &NetClient) -> Vec<String> {
    let need = mp.votes_needed();
    let row = |g: usize| {
        let n = mp.mini.votes.get(g).copied().unwrap_or(0);
        let now = if mp.mini.game == Some(g as u8) {
            "ON NOW".to_string()
        } else if n > 0 {
            format!("{n} OF {need} VOTES{}", if mp.mini.my_vote == Some(g as u8) { "  (YOURS)" } else { "" })
        } else {
            String::new()
        };
        format!("{:<16}{now}", NAMES[g]).trim_end().to_string()
    };
    std::iter::once("BACK TO THE GAME".to_string()).chain((0..GAMES).map(row)).collect()
}

/// Another value for one of its rows.
pub fn solo_turn(p: &mut net::Profile, row: usize, dir: i32) {
    let (a, step) = (p.place(), |i: usize, n: usize| (i as i32 + dir).rem_euclid(n as i32) as usize);
    match row {
        1 => p.mini = of_game(step(a.game as usize, GAMES) as u8, 0).name.into(),
        4 => p.mini = places(a.game).nth(step(places(a.game).position(|b| b.name == a.name).unwrap_or(0), places(a.game).count())).unwrap_or(a).name.into(),
        2 | 3 => return p.solo_turn(row - 1, dir),
        _ => return,
    }
    p.save();
}

/// What the game is about, below the rows. Rows 2 and 3 are the dogfight's
/// 1 and 2, see `solo_turn`.
pub fn hint(p: &net::Profile) -> &'static str {
    [
        "CUT THE OTHERS' RIBBONS IN FLIGHT  ·  A/D ADJUSTS  ·  ESC BACK",
        "TWO TEAMS, ONE BALL AS BIG AS A CAR  ·  QUADS ONLY  ·  A/D ADJUSTS  ·  ESC BACK",
        "SCARE THE GOATS INTO YOUR OWN PEN  ·  A/D ADJUSTS  ·  ESC BACK",
        "KEEP DRIFTING CARS IN THE PICTURE  ·  A/D ADJUSTS  ·  ESC BACK",
        "FILM MOTOCROSS RIDERS, BEST IN THE AIR  ·  A/D ADJUSTS  ·  ESC BACK",
    ][p.place().game as usize]
}

impl MiniGames {
    pub async fn new() -> MiniGames {
        let demo = std::env::var_os("TRYP_DEMO").is_some();
        MiniGames { stage: Stage { snd: sound::Sounds::load().await, ..Self::silent().stage }, demo, ..Self::silent() }
    }

    pub fn silent() -> MiniGames {
        MiniGames {
            models: models::Models::new(),
            site: None,
            stage: Stage { parts: Vec::new(), seed: 9, snd: Default::default(), vol: 0.0, note: (String::new(), WHITE, 0.0), m: Mat4::IDENTITY },
            spawn: None,
            help: 0.0,
            side: None,
            ribbons: Default::default(),
            ball: Default::default(),
            herd: Default::default(),
            film: Default::default(),
            solid: Geo::default(),
            glow: Geo::default(),
            demo: false,
            demo_run: false,
        }
    }

    /// Another world has been set up.
    pub async fn enter(&mut self) {
        let site = Site::load().await;
        self.stage.snd.quiet();
        self.reset(site);
    }

    fn reset(&mut self, site: Option<Site>) {
        self.stage.m = site.as_ref().map_or(Mat4::IDENTITY, |s| arena::matrix(s.at));
        self.site = site;
        self.stage.parts.clear();
        self.stage.note.2 = 0.0;
        (self.spawn, self.side, self.help) = (None, None, HELP_S);
        (self.ribbons, self.ball, self.herd, self.film) = Default::default();
    }

    /// Without a window.
    #[cfg(test)]
    pub fn at(a: &'static Arena) -> MiniGames {
        let mut m = Self::silent();
        m.reset(Some(Site::solid(a)));
        m
    }

    pub fn site(&self) -> Option<&Site> {
        self.site.as_ref()
    }

    /// To a starting place: the one of the seat, or later the one with the
    /// most room.
    pub fn place(&mut self, d: &mut Drone, mp: &NetClient, terr: &Terrain, start: bool) {
        let Some(site) = &self.site else { return };
        let a = site.at;
        let side = mp.mini.scores.iter().find(|t| t.id == mp.id).map_or(0, |t| t.side);
        let others: Vec<Vec3> = mp.positions().into_iter().map(|p| a.local(p.into()).into()).collect();
        self.stage.rnd();
        let first = if start { mp.seat() } else { self.stage.seed >> 9 & 1023 };
        put(d, a, side, first, if start { &[] } else { &others }, terr);
        self.spawn = Some(d.pos);
        self.ribbons.leap(mp.id);
        eprintln!("mp: starting place {:.0} in {}, side {side}", d.pos, a.name);
    }

    /// On the ground where it began.
    pub fn flags(&self, d: &Drone) -> u8 {
        if self.spawn.is_some_and(|p| p.distance(d.pos) < 1.0) && d.crash_t <= 0.0 { F_ON_PAD } else { 0 }
    }

    /// One frame: what the server told, what the aircraft runs into, and what
    /// it does in the game. `live`: the pilot is flying.
    pub fn step(&mut self, mut mp: Option<&mut NetClient>, d: &mut Drone, tilt: usize, live: bool, dt: f32, vol: f32) {
        let Some(site) = &self.site else { return };
        let a = site.at;
        self.stage.vol = vol;
        self.stage.step(dt);
        self.help -= dt;
        let news = mp.as_mut().map_or(Vec::new(), |mp| std::mem::take(&mut mp.mini.news));
        let on = mp.as_ref().is_some_and(|mp| mp.mini_game() == Some(a.game));
        if a.course().is_some() {
            // without a server they drive as well
            let ms = mp.as_ref().filter(|_| on).map_or_else(|| (get_time() * 1000.0) as i64 as i32, |mp| mp.map_ms());
            self.film.drive(a, ms);
        }
        site.collide(d, &self.film.rides);
        let Some(mp) = mp.filter(|_| on) else { return };
        let live = live && d.crash_t <= 0.0 && self.flags(d) == 0;
        let me = Flyer {
            id: mp.id,
            pos: a.local(d.pos.into()).into(),
            vel: a.local_dir(d.vel.into()).into(),
            up: live,
            jump: 0,
        };
        let others: Vec<Flyer> = mp
            .peers
            .iter()
            .filter_map(|(&id, p)| {
                let n = p.now?;
                Some(Flyer { id, pos: a.local(n.pos.into()).into(), vel: a.local_dir(n.vel.into()).into(), up: n.flags & (F_CRASHED | F_ON_PAD | F_MENU) == 0, jump: n.jump })
            })
            .collect();
        let side = mp.mini.scores.iter().find(|t| t.id == mp.id).map(|t| t.side);
        if side != self.side {
            if let (Some(s), Some(_), BALL) = (side, self.side, a.game) {
                self.stage.say(format!("YOU PLAY FOR {} NOW", TEAMS[s as usize % 2]), TEAM[s as usize % 2]);
            }
            self.side = side;
        }
        let side = side.unwrap_or(0);
        mp.mini.tints = match a.game {
            RIBBON => mp.mini.scores.iter().map(|t| (t.id, ribbon::color(t.id))).collect(),
            BALL => mp.mini.scores.iter().map(|t| (t.id, TEAM[t.side as usize % 2])).collect(),
            GOATS => mp.mini.scores.iter().map(|t| (t.id, arena::PEN_COL[t.side as usize % 8])).collect(),
            _ => Vec::new(),
        };
        match a.game {
            RIBBON => self.ribbons.step(&mut self.stage, mp, me, &others, &news, dt),
            BALL => site.inside(d, |s, d| self.ball.step(&mut self.stage, s.at.pitch().unwrap(), mp, d, live, side, &news, dt)),
            GOATS => self.herd.step(&mut self.stage, mp, me, &news, dt),
            _ => site.inside(d, |s, d| self.film.step(&mut self.stage, s.at, mp, d, tilt, live, &news, dt)),
        }
    }

    /// Dev hook TRYP_DEMO: plays by itself, like a bot without a flight model.
    pub fn demo(&mut self, d: &mut Drone, mp: &NetClient, tilt: usize, dt: f32) {
        let Some(site) = self.site.as_ref().filter(|_| self.demo && d.crash_t <= 0.0 && mp.mini_game().is_some()) else { return };
        d.on_pad = false;
        let mut run = self.demo_run;
        let play = self.play(mp, d).unwrap();
        site.inside(d, |_, d| {
            let nose = d.rot * Quat::from_rotation_x(tilt_deg(d.class, tilt).to_radians()) * Vec3::NEG_Z;
            let p = play.plan(mp.id, d.pos, d.vel, 19.0, nose.y.asin().to_degrees(), &mut run);
            let want = ((p.at - d.pos) * 1.7).clamp_length_max(p.speed) + p.vel;
            d.vel += (want - d.vel).clamp_length_max(30.0 * dt);
            d.pos += d.vel * dt;
            d.pos.y = d.pos.y.max(0.6);
            let v = p.look - d.pos;
            let deg = tilt_deg(d.class, tilt);
            let q = orient((-v.x).atan2(-v.z), v.y.atan2(v.x.hypot(v.z)) - deg.to_radians(), 0.0);
            d.rot = d.rot.slerp(q, (8.0 * dt).min(1.0)).normalize();
        });
        self.demo_run = run;
    }

    /// Where everything is, for those who play by themselves.
    pub fn play<'a>(&'a self, mp: &NetClient, me: &Drone) -> Option<bots::mini::Play<'a>> {
        let site = self.site.as_ref().filter(|s| mp.mini_game() == Some(s.at.game))?;
        let sides = mp.mini.scores.iter().map(|t| (t.id, t.side)).collect();
        let up = mp.peers.iter().filter_map(|(&id, p)| Some((id, p.now.filter(|n| n.flags & F_CRASHED == 0)?.pos)));
        let who = up.chain((me.crash_t <= 0.0).then_some((mp.id, me.pos))).map(|(id, p)| (id, site.at.local(p.into()).into())).collect();
        Some(bots::mini::Play { site, sides, who, ribbons: &self.ribbons, ball: self.ball.now, pause: self.ball.pause, goats: &self.herd.goats, rides: &self.film.rides, time: mp.map_ms() as f32 / 1000.0 })
    }

    /// What the bots flown here did: it counts at once, as for the pilot.
    pub fn heard(&mut self, out: &[(u16, C2S)]) {
        for (id, m) in out {
            match m {
                C2S::Touch(t) => self.ball.also(*id, *t),
                C2S::Cut { victim, .. } => self.ribbons.wait(*victim),
                _ => {}
            }
        }
    }

    /// Paused, or in the menu of a solo game.
    pub fn hush(&mut self) {
        self.stage.snd.quiet();
    }

    /// What moves, in few draw calls; inside the 3D pass. `eye` and `sees` in
    /// the coordinates of the map.
    pub fn draw(&mut self, terr: &Terrain, eye: Vec3, sees: impl Fn(Vec3, f32) -> bool) {
        let Some(site) = &self.site else { return };
        let (a, m) = (site.at, self.stage.m);
        let eye: Vec3 = a.local(eye.into()).into();
        let sees = |p: Vec3, r: f32| sees(m.transform_point3(p), r);
        self.solid.clear();
        self.glow.clear();
        // on a map the ground is only about level
        let ground = |p: Vec3| {
            if !a.on_map {
                return 0.0;
            }
            let w = m.transform_point3(p);
            (terr.floor(w + Vec3::Y) - a.at[1]).clamp(-1.0, 1.0)
        };
        let (s, g) = (&mut self.solid, &mut self.glow);
        match a.game {
            RIBBON => self.ribbons.draw(s, g, eye, &sees),
            BALL => self.ball.draw(&self.models, s, g, eye, &sees),
            GOATS => self.herd.draw(&self.models, s, g, eye, &ground, &sees),
            _ => self.film.draw(&self.models, a, s, g, eye, &ground, &sees),
        }
        for p in &self.stage.parts {
            let r = p.r.0 + (p.r.1 - p.r.0) * (p.age / p.life);
            if !sees(p.p, r) {
                continue;
            }
            let u = p.age / p.life;
            if p.paper {
                // it tumbles down
                let q = Quat::from_scaled_axis(vec3(3.0, 5.0, 2.0) * p.age * (1.0 + p.life));
                let (x, y) = (q * Vec3::X * r, q * Vec3::Y * r * 0.7);
                s.quad([p.p - x - y, p.p + x - y, p.p + x + y, p.p - x + y], p.col, 0.7);
            } else {
                g.disc(p.p, (eye - p.p).normalize_or(Vec3::Z), r, geo::fade(p.col, (1.0 - u) * (u * 8.0).min(1.0)), geo::fade(p.col, 0.0));
            }
        }
        for g in [&mut self.solid, &mut self.glow] {
            if !g.i.is_empty() {
                g.turn(m);
                draw_triangles(&g.v, &g.i, None);
            }
        }
        if let Some(net) = &site.net {
            net.draw();
        }
    }

    // ---- HUD ----

    /// Names of the pilots, scores and rules. `osd`: what the flight display
    /// takes, which stays free.
    pub fn draw_hud(&self, mp: &NetClient, cam: &Camera3D, d: &Drone, fpv: bool, osd: Vec<Rect>) {
        let Some(a) = self.site.as_ref().map(|s| s.at).filter(|a| mp.mini_game() == Some(a.game)) else {
            return mp.draw_tags(cam.matrix(), cam.position, d.pos, None);
        };
        let (w, h) = (screen_width(), screen_height());
        let side = self.side.unwrap_or(0) as usize;
        let me: Vec3 = a.local(d.pos.into()).into();
        let mut room = Room::new(w, h, osd, self.scoreboard(mp, a.game), !d.armed);
        let mut taken = room.taken.clone();
        mp.draw_tags(cam.matrix(), cam.position, d.pos, Some(&mut taken));
        let hud = Hud { view: cam.matrix() * self.stage.m, w, h, me, taken };
        match a.game {
            RIBBON => self.ribbons.hud(&hud, mp.id),
            BALL => room.taken.push(self.ball.hud(&hud, a.pitch().unwrap(), side % 2)),
            GOATS => self.herd.hud(&hud, a.pens().unwrap(), side as u8 % PENS),
            _ => self.film.hud(&hud, a, d, cam, fpv),
        }
        if a.game != BALL && me.with_y(0.0).length() > a.r + 8.0 {
            hud.pointer(vec3(0.0, 4.0, 0.0), "BACK TO THE GAME", AMBER);
        }
        let wide = |t: &str, size: f32| measure_text(t, None, size as u16, 1.0).width;
        if self.help > 0.0 {
            for l in room.rules(a.game as usize, touch::device(), wide) {
                hud_text(&l.text, l.at.x, l.at.y, l.size, geo::fade([GREEN, WHITE, GREY][l.kind], self.help.min(1.0)));
            }
        }
        let (t, col, left) = &self.stage.note;
        if *left > 0.0 {
            for l in room.place(&[(t.clone(), 30.0, 0)], h * 0.24, wide).unwrap_or_default() {
                hud_text(&l.text, l.at.x, l.at.y, l.size, geo::fade(*col, left.min(1.0)));
            }
        }
    }

    /// Returns the place it takes.
    fn scoreboard(&self, mp: &NetClient, game: u8) -> Rect {
        let top = crate::scale::list_top();
        let mut y = top;
        // over the buttons of a phone there is less room
        let shown = if touch::sticks() { 3 } else { 6 };
        hud_text(NAMES[game as usize], 16.0, y, 20.0, GREEN);
        let best = ["BEST SERIES", "GOALS", "BEST DRIVE", "BEST TAKE", "BEST TAKE"][game as usize];
        y += 17.0;
        hud_text(&format!("POINTS  ·  {best}"), 16.0, y, 13.0, GREY);
        for (i, t) in mp.mini.scores.iter().enumerate() {
            // the first ones and always oneself
            if i >= shown && t.id != mp.id {
                continue;
            }
            y += 19.0;
            let col = if t.id == mp.id { GREEN } else if mp.level_of(t.id).is_some() { Color::new(1.0, 0.84, 0.55, 0.88) } else { Color::new(1.0, 1.0, 1.0, 0.88) };
            if let Some(c) = mp.tint(t.id) {
                draw_rectangle(16.0, y - 11.0, 5.0, 13.0, c);
            }
            hud_text(&format!("{:>2} {:<16} {}  ·  {}", i + 1, mp.name_of(t.id), t.score, t.best), 26.0, y, 16.0, col);
        }
        // votes that are not enough yet
        let need = mp.votes_needed();
        for (g, n) in mp.mini.votes.iter().enumerate().filter(|v| *v.1 > 0 && v.0 < GAMES) {
            y += 21.0;
            hud_text(&format!("VOTE: {}  {n}/{need}{}", NAMES[g], if touch::on() { "  ·  LIST".into() } else { format!("  ·  [TAB] + [{}]", g + 1) }), 16.0, y, 15.0, AMBER);
        }
        // with the line of the server above it
        Rect::new(10.0, top - 44.0, 345.0, y - top + 52.0)
    }
}

pub const TEAMS: [&str; 2] = ["BLUE", "ORANGE"];

/// Degrees from the nose up to where the camera looks.
fn tilt_deg(class: usize, tilt: usize) -> f32 {
    rules::arena::tilt(class as u8, tilt as u8)
}

/// Sets an aircraft down on one of the starting places of its side.
pub fn put(d: &mut Drone, a: &Arena, side: u8, first: u32, others: &[Vec3], terr: &Terrain) {
    let room = |k: u32| {
        let (x, z, _) = a.start(side, k);
        others.iter().map(|o| vec2(o.x - x, o.z - z).length()).fold(40.0, f32::min)
    };
    let k = if others.is_empty() { first } else { (first..first + 12).max_by(|a, b| room(*a).total_cmp(&room(*b))).unwrap_or(first) };
    let (x, z, yaw) = a.start(side, k);
    let p: Vec3 = a.world([x, 0.0, z]).into();
    // an aeroplane stands on its launcher
    let up = (d.pos.y - terr.height(d.pos.x, d.pos.z)).clamp(0.06, 5.0);
    d.pos = vec3(p.x, terr.floor(p + Vec3::Y) + up, p.z);
    let turn = Quat::from_rotation_y(yaw + a.heading - d.yaw());
    (d.rot, d.vel) = (turn * d.rot, turn * d.vel);
    d.wing.prev = d.pos;
    d.from = None;
    d.repair();
}

/// For drawing over the picture; points are in the arena's coordinates.
/// What is free in the upper middle of the picture.
struct Room {
    w: f32,
    h: f32,
    taken: Vec<Rect>,
}

/// A line of text with its place.
#[derive(Clone, Debug)]
struct Line {
    text: String,
    size: f32,
    kind: usize,
    at: Vec2,
}

impl Room {
    fn new(w: f32, h: f32, mut taken: Vec<Rect>, scores: Rect, disarmed: bool) -> Room {
        taken.push(scores);
        // the compass
        let k = crate::scale::osd_to_ui(1.0);
        taken.push(Rect::new(w * 0.5 - 210.0 * k, 0.0, 420.0 * k, 34.0 * k));
        // how to arm
        if disarmed {
            taken.push(Rect::new(w * 0.5 - 220.0 * k, h * 0.29 - 24.0 * k, 440.0 * k, 32.0 * k));
        }
        Room { w, h, taken }
    }

    /// Lines under each other in the middle, as high up as there is room
    /// from `top` on, a little smaller if need be. The place is taken then.
    fn place(&mut self, lines: &[(String, f32, usize)], top: f32, wide: impl Fn(&str, f32) -> f32) -> Option<Vec<Line>> {
        for k in [1.0f32, 0.92, 0.85, 0.78] {
            let sizes: Vec<f32> = lines.iter().map(|l| (l.1 * k).round()).collect();
            let w = lines.iter().zip(&sizes).map(|(l, s)| wide(&l.0, *s)).fold(0.0, f32::max) + 14.0;
            let high = sizes.iter().sum::<f32>() * 1.12 + 6.0;
            let mut y = top;
            // DISARMED stands at 0.42
            while y + high < self.h * 0.42 - crate::scale::osd_to_ui(30.0) {
                let r = Rect::new((self.w - w) * 0.5, y, w, high);
                if !self.taken.iter().any(|t| t.overlaps(&r)) {
                    self.taken.push(r);
                    let mut base = y;
                    return Some(lines.iter().zip(sizes).map(|(l, size)| {
                        base += size * 1.12;
                        Line { text: l.0.clone(), size, kind: l.2, at: vec2((self.w - wide(&l.0, size)) * 0.5, base) }
                    }).collect());
                }
                y += 3.0;
            }
        }
        None
    }

    /// The name of the game and what to do in it. `large` for a phone, whose
    /// screen is small and shows all of it smaller.
    fn rules(&mut self, game: usize, large: bool, wide: impl Fn(&str, f32) -> f32 + Copy) -> Vec<Line> {
        let [a, b] = HELP[game];
        let (sa, sb) = if large { (23.0, 20.0) } else { (21.0, 16.0) };
        let name = vec![(NAMES[game].to_string(), 26.0, 0)];
        let whole = |t: &str, size: f32, kind: usize| vec![(t.to_string(), size, kind)];
        let first = whole(a, sa, 1);
        let second = whole(b, sb, 2);
        let halves: Vec<_> = b.split("  ·  ").map(|t| (t.to_string(), sb, 2)).collect();
        // in two lines, about as long as each other
        let mid = a.match_indices(' ').map(|m| m.0).min_by_key(|m| m.abs_diff(a.len() / 2)).unwrap_or(0);
        let broken = [whole(&a[..mid], sa, 1), whole(a[mid..].trim(), sa, 1)].concat();
        for lines in [
            [&name[..], &first, &second].concat(),
            [&name[..], &first, &halves].concat(),
            [&name[..], &broken, &halves].concat(),
            [&first[..], &second].concat(),
            [&first[..], &halves].concat(),
            [&broken[..], &halves].concat(),
        ] {
            if let Some(l) = self.place(&lines, 36.0, wide) {
                return l;
            }
        }
        // each where there is a gap for it
        let mut all = Vec::new();
        for ways in [[first, broken], [second, halves]] {
            all.extend(ways.iter().find_map(|w| self.place(w, 36.0, wide)).unwrap_or_default());
        }
        all
    }
}

pub struct Hud {
    view: Mat4,
    w: f32,
    h: f32,
    me: Vec3,
    /// the flight display and the scores
    taken: Vec<Rect>,
}

impl Hud {
    fn free(&self, r: Rect) -> bool {
        !self.taken.iter().any(|t| t.overlaps(&r))
    }

    fn center(&self, t: &str, y: f32, size: f32, col: Color) {
        let tw = measure_text(t, None, size as u16, 1.0).width;
        hud_text(t, (self.w - tw) * 0.5, y, size, col);
    }

    /// Where it is in the picture, if it is in it.
    fn spot(&self, p: Vec3) -> Option<Vec2> {
        let c = self.view * p.extend(1.0);
        let q = vec2(c.x / c.w, c.y / c.w);
        (c.w > 0.05 && q.x.abs() < 0.96 && q.y.abs() < 0.92).then(|| vec2((q.x + 1.0) * 0.5 * self.w, (1.0 - q.y) * 0.5 * self.h))
    }

    /// A mark over a place, or an arrow at the edge that leads there.
    fn pointer(&self, p: Vec3, label: &str, col: Color) {
        let text = format!("{label}  {:.0} m", p.distance(self.me));
        let tw = measure_text(&text, None, 15, 1.0).width;
        if let Some(s) = self.spot(p) {
            draw_triangle(s + vec2(-7.0, -16.0), s + vec2(7.0, -16.0), s + vec2(0.0, -5.0), col);
            let x = (s.x - tw * 0.5).clamp(6.0, self.w - tw - 6.0);
            if self.free(Rect::new(x, s.y - 35.0, tw, 15.0)) {
                hud_text(&text, x, s.y - 22.0, 15.0, col);
            }
            return;
        }
        let c = self.view * p.extend(1.0);
        let k = c.w.abs().max(1e-3);
        let v = vec2(c.x / k * self.w, -c.y / k * self.h).normalize_or(Vec2::Y);
        // inside the texts at the edges
        let half = vec2(self.w * 0.5 - 70.0, self.h * 0.5 - 96.0);
        let mut at = vec2(self.w, self.h) * 0.5 + v * (half.x / v.x.abs().max(1e-4)).min(half.y / v.y.abs().max(1e-4));
        // further in where the flight display is
        for _ in 0..24 {
            let t = at - v * 18.0;
            if self.free(Rect::new(t.x - tw * 0.5, t.y - 8.0, tw, 15.0)) && self.free(Rect::new(at.x - 14.0, at.y - 14.0, 28.0, 28.0)) {
                break;
            }
            at -= v * 10.0;
        }
        draw_triangle(at + v * 18.0, at + v.perp() * 11.0, at - v.perp() * 11.0, col);
        let t = at - v * 18.0;
        hud_text(&text, (t.x - tw * 0.5).clamp(6.0, self.w - tw - 6.0), t.y + 5.0, 15.0, col);
    }
}

/// Closest points of two short ways, as the distance and the place on `a..b`.
fn between(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> (f32, Vec3) {
    let (u, v, w) = (b - a, d - c, a - c);
    let (uu, uv, vv, uw, vw) = (u.length_squared(), u.dot(v), v.length_squared(), u.dot(w), v.dot(w));
    let den = uu * vv - uv * uv;
    let mut s = if den > 1e-6 { ((uv * vw - vv * uw) / den).clamp(0.0, 1.0) } else { 0.0 };
    let t = if vv > 1e-9 { ((uv * s + vw) / vv).clamp(0.0, 1.0) } else { 0.0 };
    if uu > 1e-9 {
        s = ((t * uv - uw) / uu).clamp(0.0, 1.0);
    }
    let p = a + u * s;
    (p.distance(c + v * t), p)
}

#[cfg(test)]
mod tests;
