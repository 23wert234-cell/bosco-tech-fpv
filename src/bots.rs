//! DOGFIGHT: the bots. Each one is an aircraft like the pilot's: it flies
//! through `Drone::update` with sticks, collides, overheats its guns, and what
//! it hits is found out and judged as for everybody else. The levels differ in
//! how they see, decide, aim and fly, never in what a hit does.
//!
//! `Host` flies them for a server (or for the one in this program) and only
//! speaks the protocol, so the same code runs online, solo and in the tests.
use super::*;
use crate::net::{proto::*, state_of, NetClient, Pose};
use crate::pvp::{first_hit, hit_radius, ray, settle, Guns};
use crate::wing::{Phase, Scene};
use ::std::collections::VecDeque;

pub mod mini;

const SEND_DT: f32 = 1.0 / 30.0;
/// decisions are made this often; flying and aiming happen every frame
const THINK_DT: f32 = 0.1;
/// they fight within this distance of the pad
const AREA_R: f32 = 210.0;
const DEG: f32 = std::f32::consts::PI / 180.0;

struct Level {
    /// s from seeing somebody to reacting, and how far behind it follows
    react: f32,
    lag: f32,
    /// share of that lag it makes up for by leading the target
    lead: f32,
    /// error of a settled aim in degrees, and s until it has settled
    aim: f32,
    settle: f32,
    /// pulls the trigger this many target sizes off
    loose: f32,
    /// s of fire and pause, and the heat at which it waits
    burst: f32,
    pause: f32,
    cool: f32,
    /// opens fire at, m
    range: f32,
    /// degrees to each side it watches, how far, and how near all round
    /// (where a pilot gets an arrow at the edge of the screen)
    view: f32,
    sight: f32,
    near: f32,
    hear: f32,
    /// m/s and lean in degrees of a multirotor; share of its reserve for a plane
    speed: f32,
    lean: f32,
    push: f32,
    /// rad/s
    rate: f32,
    /// how likely it dodges under fire, how much it weaves in an attack
    dodge: f32,
    weave: f32,
    /// goes behind something when hurt or out of guns below this health
    cover: u8,
    /// picks its target by more than who is nearest
    wise: bool,
    /// a blunder about every so many s
    blunder: f32,
}

const LEVEL: [Level; 4] = [
    Level {
        react: 1.4, lag: 0.45, lead: 0.2, aim: 5.5, settle: 2.0, loose: 2.0, burst: 1.3, pause: 2.2, cool: 0.95, range: 75.0,
        view: 40.0, sight: 120.0, near: 12.0, hear: 40.0, speed: 8.0, lean: 24.0, push: 0.2, rate: 2.0,
        dodge: 0.15, weave: 0.0, cover: 0, wise: false, blunder: 6.0,
    },
    Level {
        react: 0.65, lag: 0.26, lead: 0.65, aim: 2.5, settle: 1.2, loose: 1.4, burst: 1.0, pause: 0.7, cool: 0.8, range: 130.0,
        view: 50.0, sight: 190.0, near: 35.0, hear: 80.0, speed: 14.0, lean: 34.0, push: 0.45, rate: 3.5,
        dodge: 0.5, weave: 0.25, cover: 0, wise: false, blunder: 9.0,
    },
    Level {
        react: 0.38, lag: 0.16, lead: 0.9, aim: 1.45, settle: 0.8, loose: 1.0, burst: 0.7, pause: 0.45, cool: 0.6, range: 175.0,
        view: 55.0, sight: 250.0, near: 70.0, hear: 120.0, speed: 19.0, lean: 44.0, push: 0.7, rate: 6.0,
        dodge: 0.8, weave: 0.6, cover: 30, wise: true, blunder: 13.0,
    },
    Level {
        react: 0.24, lag: 0.10, lead: 1.0, aim: 0.8, settle: 0.5, loose: 0.8, burst: 0.55, pause: 0.35, cool: 0.45, range: 220.0,
        view: 58.0, sight: 300.0, near: 105.0, hear: 160.0, speed: 25.0, lean: 54.0, push: 0.9, rate: 9.0,
        dodge: 1.0, weave: 1.0, cover: 40, wise: true, blunder: 16.0,
    },
];

/// Somebody a bot could see or hit.
#[derive(Clone, Copy, Debug)]
pub struct Other {
    pub id: u16,
    pub pos: Vec3,
    pub vel: Vec3,
    /// where its guns point
    pub aim: Vec3,
    pub class: usize,
    pub hp: u8,
    pub safe: bool,
    /// server clock of this pose
    pub seen: u32,
    pub wake: Option<aero::Wake>,
}

/// A bot the server wants flown, and where it is if it flies already.
pub struct Job {
    pub id: u16,
    pub level: u8,
    pub class: usize,
    pub build: DroneBuild,
    pub tilt: usize,
    pub pose: Option<Pose>,
}

/// The world for one frame.
pub struct View<'a> {
    pub sc: Scene<'a>,
    pub water: &'a [WaterRect],
    /// pilots who fly themselves and are up in the air
    pub others: &'a [Other],
    pub jobs: &'a [Job],
    pub vitals: &'a [(u16, u8, u8)],
    /// what the server told since the last frame
    pub events: &'a [S2C],
    pub now: u32,
    pub epoch: u8,
    pub round: u8,
    pub phase: u8,
    /// seconds on any clock, for the gusts
    pub time: f32,
    pub wind: f32,
    pub exposure: f32,
    /// a mini game instead of a fight
    pub mini: Option<&'a mini::Play<'a>>,
}

// ---- what is in the way ----

const CELL: f32 = 16.0;
/// longest piece of a path that is tested at once, and room around a cell
const PIECE: f32 = 6.0;
const PAD: f32 = 5.0;

/// Buildings, structures and trees by squares of the map.
struct Field {
    at: Vec2,
    nx: usize,
    nz: usize,
    start: Vec<u32>,
    items: Vec<u32>,
    boxes: Vec<(Vec3, Vec3)>,
}

impl Field {
    fn new(sc: &Scene) -> Field {
        let (ox, oz, sx, sz) = active_map_bounds();
        let (nx, nz) = ((sx / CELL).ceil().max(1.0) as usize, (sz / CELL).ceil().max(1.0) as usize);
        let solid = sc.landmarks.iter().filter(|l| !is_water(l)).map(|l| (l.0, l.1 * 0.5));
        let boxes: Vec<(Vec3, Vec3)> = solid.chain(sc.structs.iter().map(|s| (s.c, s.h))).collect();
        let round = sc.obstacles.iter().map(|o| (o.p, vec3(o.r * 1.2, 0.0, o.r * 1.2)));
        let mut cells: Vec<Vec<u32>> = vec![Vec::new(); nx * nz];
        for (i, (c, h)) in boxes.iter().copied().chain(round).enumerate() {
            let cell = |v: f32, o: f32, n: usize| ((v - o) / CELL).floor().clamp(0.0, n as f32 - 1.0) as usize;
            for x in cell(c.x - h.x - PAD, ox, nx)..=cell(c.x + h.x + PAD, ox, nx) {
                for z in cell(c.z - h.z - PAD, oz, nz)..=cell(c.z + h.z + PAD, oz, nz) {
                    cells[z * nx + x].push(i as u32);
                }
            }
        }
        let mut start = vec![0];
        let mut items = Vec::new();
        for c in cells {
            items.extend(c);
            start.push(items.len() as u32);
        }
        Field { at: vec2(ox, oz), nx, nz, start, items, boxes }
    }

    fn near(&self, p: Vec3) -> &[u32] {
        let cell = |v: f32, o: f32, n: usize| ((v - o) / CELL).floor().clamp(0.0, n as f32 - 1.0) as usize;
        let i = cell(p.z, self.at.y, self.nz) * self.nx + cell(p.x, self.at.x, self.nx);
        &self.items[self.start[i] as usize..self.start[i + 1] as usize]
    }

    /// Is something within `r` of the way from `a` to `b` (at most `PIECE`)?
    /// The ground and water need `low` of room below.
    fn hits(&self, v: &View, a: Vec3, b: Vec3, r: f32, low: f32) -> bool {
        let sc = &v.sc;
        if v.mini.is_some_and(|p| p.site.blocks(b, r)) {
            return true;
        }
        if voxel::active() {
            // over the highest block of a column, except where it is under one
            let under = |p: Vec3| voxel::is_solid(p) || voxel::is_solid(p - Vec3::Y * low);
            let full = |p: Vec3| sc.terr.height(p.x, p.z) > p.y - low && (under(p) || sc.terr.height(a.x, a.z) <= a.y);
            let m = r + 0.3;
            if [vec3(m, 0.0, 0.0), vec3(-m, 0.0, 0.0), vec3(0.0, 0.0, m), vec3(0.0, 0.0, -m)].iter().any(|o| full(b + *o)) || full(a.lerp(b, 0.5)) {
                return true;
            }
            if b.y - low < voxel::WATER_TOP {
                return true;
            }
        } else if let Some(hit) = places::blocks(a, b, r, low) {
            if hit {
                return true;
            }
        } else if b.y - low < sc.terr.height(b.x, b.z) {
            return true;
        }
        if v.water.iter().any(|w| (b.x - w.x).abs() <= w.hx && (b.z - w.z).abs() <= w.hz && b.y - low < w.top && b.y > w.top - 4.5) {
            return true;
        }
        let d = b - a;
        let len = d.length();
        let dir = if len > 1e-3 { d / len } else { Vec3::Y };
        let inv = dir.recip();
        let flat = vec2(d.x, d.z);
        self.near((a + b) * 0.5).iter().any(|&i| {
            let i = i as usize;
            if let Some((c, h)) = self.boxes.get(i) {
                let h = *h + r;
                (b - *c).abs().cmple(h).all() || ray_aabb_hit(a, inv, *c, h, len.max(0.06)).is_some()
            } else {
                let o = &sc.obstacles[i - self.boxes.len()];
                if o.broken() || a.y.min(b.y) > o.top() + r {
                    return false;
                }
                let to = vec2(o.p.x - a.x, o.p.z - a.z);
                let near = flat * (to.dot(flat) / flat.length_squared().max(1e-6)).clamp(0.0, 1.0);
                (to - near).length() < o.r * 1.1 + r
            }
        })
    }

    /// The same for a longer straight way.
    fn blocked(&self, v: &View, a: Vec3, b: Vec3, r: f32, low: f32) -> bool {
        let n = (a.distance(b) / PIECE).ceil().max(1.0);
        (0..n as usize).any(|i| self.hits(v, a.lerp(b, i as f32 / n), a.lerp(b, (i + 1) as f32 / n), r, low))
    }
}

/// The same for the tests that look for a way through a course.
#[cfg(test)]
pub(crate) struct Room(Field);

#[cfg(test)]
impl Room {
    pub(crate) fn new(sc: &Scene) -> Room {
        Room(Field::new(sc))
    }
    pub(crate) fn blocked(&self, sc: Scene, water: &[WaterRect], a: Vec3, b: Vec3, r: f32, low: f32) -> bool {
        let v = View { sc, water, others: &[], jobs: &[], vitals: &[], events: &[], now: 0, epoch: 1, round: 1, phase: P_RUNNING, time: 0.0, wind: 0.0, exposure: 0.0, mini: None };
        self.0.blocked(&v, a, b, r, low)
    }
    /// speed, lean and quickest turn of a level
    pub(crate) fn pace(level: usize) -> (f32, f32, f32) {
        (LEVEL[level].speed, LEVEL[level].lean * DEG, LEVEL[level].rate)
    }
}

// ---- a bot ----

/// What it knows about somebody.
#[derive(Clone, Copy)]
struct Contact {
    id: u16,
    pos: Vec3,
    vel: Vec3,
    /// s ago: last seen, first seen of the present sighting
    ago: f32,
    since: f32,
    /// it takes a moment until it realises
    wait: f32,
    /// in plain view the last time it looked
    vis: bool,
    /// it has realised who is there
    known: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    /// nobody in sight: to a place where somebody may be
    Search,
    Attack,
    /// past the target or out of its line of fire, for so long
    Break(f32),
    Dodge(f32),
    /// behind something
    Cover(Vec3, f32),
}

/// What the sticks are to achieve.
#[derive(Clone, Copy)]
enum Want {
    /// a velocity, looking that way
    Go(Vec3, Vec3),
    /// guns on a direction, leaning sideways, climbing
    Aim(Vec3, f32, f32),
}

pub struct Bot {
    pub id: u16,
    level: usize,
    pub d: Drone,
    build: DroneBuild,
    tilt: usize,
    guns: Guns,
    rng: u32,
    jump: u8,
    round: u8,
    spawn: Vec3,
    placed: bool,
    send: f32,
    think: f32,
    sticks: [f32; 4],
    // --- mind
    contacts: Vec<Contact>,
    target: Option<u16>,
    /// what it saw of the target lately
    track: VecDeque<(f32, Vec3, Vec3)>,
    mode: Mode,
    clock: f32,
    /// waits on the pad until
    go_at: f32,
    aim_err: Vec2,
    settled: f32,
    blunder: f32,
    firing: f32,
    /// under fire since, from where, noticed
    alarm: Option<(f32, Vec3)>,
    side: f32,
    goal: Vec3,
    goal_t: f32,
    /// places it looked for others in vain
    lonely: u32,
    /// the way it chose around obstacles
    way: Vec3,
    way_free: f32,
    /// 1 in the open, less among obstacles
    calm: f32,
    scan: usize,
    fight_t: f32,
    // --- hands
    turn: Vec3,
    last_want: Quat,
    trim: f32,
    trigger: bool,
    still: (Vec3, f32),
    free_t: f32,
    held: f32,
    // --- mini games: and how far up its camera looks, degrees
    mind: mini::Mind,
    aim_up: f32,
    #[cfg(test)]
    pub tally: Tally,
}

/// For the tournaments.
#[cfg(test)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Tally {
    pub shots: u32,
    pub hits: u32,
    pub crashes: u32,
    pub stuck: f32,
}

fn flat(v: Vec3) -> Vec3 {
    vec3(v.x, 0.0, v.z)
}

impl Bot {
    fn new(j: &Job, round: u8, seed: u32) -> Bot {
        let mut d = Drone::new();
        d.class = j.class;
        d.on_pad = false;
        let mut b = Bot {
            id: j.id,
            level: j.level.min(3) as usize,
            d,
            build: j.build,
            tilt: j.tilt,
            guns: Guns::default(),
            rng: seed | 1,
            jump: 0,
            round,
            spawn: Vec3::splat(1e6),
            placed: false,
            send: 0.0,
            think: 0.0,
            sticks: [0.0; 4],
            contacts: Vec::new(),
            target: None,
            track: VecDeque::new(),
            mode: Mode::Search,
            clock: 0.0,
            go_at: 0.0,
            aim_err: Vec2::ZERO,
            settled: 0.0,
            blunder: 5.0,
            firing: 0.0,
            alarm: None,
            side: 1.0,
            goal: Vec3::ZERO,
            goal_t: 0.0,
            lonely: 0,
            way: Vec3::ZERO,
            way_free: 1.0,
            calm: 0.8,
            scan: 0,
            fight_t: 0.0,
            turn: Vec3::ZERO,
            last_want: Quat::IDENTITY,
            trim: 0.0,
            trigger: false,
            still: (Vec3::ZERO, 0.0),
            free_t: 0.0,
            held: 0.0,
            mind: Default::default(),
            aim_up: 0.0,
            #[cfg(test)]
            tally: Tally::default(),
        };
        b.think = b.rnd().abs() * THINK_DT;
        // another game flew it until now: go on from there
        if let Some(p) = j.pose.filter(|p| p.flags & (F_CRASHED | F_ON_PAD) == 0) {
            (b.d.pos, b.d.rot, b.d.vel, b.d.rpm) = (p.pos, p.rot, p.vel, p.rpm * RPM_FULL);
            (b.jump, b.placed) = (p.jump, true);
            b.d.wing.prev = p.pos;
            if is_wing(j.class) {
                b.d.wing.phase = Phase::Air;
                b.d.wing.air = p.vel.length();
            }
        } else if let Some(p) = j.pose {
            b.jump = p.jump;
        }
        b
    }

    fn lv(&self) -> &'static Level {
        &LEVEL[self.level]
    }

    fn wing(&self) -> bool {
        is_wing(self.d.class)
    }

    /// -1..1
    fn rnd(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.rng >> 8) as f32 / 8_388_608.0 - 1.0
    }

    fn chance(&mut self, p: f32) -> bool {
        self.rnd() * 0.5 + 0.5 < p
    }

    fn spec(&self) -> DroneSpec {
        effective_drone_spec(DRONE_SPECS[self.d.class], wing::build_for(self.d.class, self.build))
    }

    pub fn gun_dir(&self) -> Vec3 {
        pvp::gun_dir(&self.d, self.tilt)
    }

    /// To a starting place, for a round or the next life.
    fn place(&mut self, v: &View, f: &Field, start: bool, others: &[Vec3]) {
        let class = self.d.class;
        self.d = Drone::new();
        self.d.class = class;
        self.d.on_pad = false;
        place_on_pad(&mut self.d, v.sc.terr);
        let first = if start { self.id as u32 } else { self.rng >> 8 & 1023 };
        self.rnd();
        settle(&mut self.d, &v.sc, first, (!start).then_some(others));
        if self.wing() {
            self.point_away(v, f);
        }
        self.spawn = self.d.pos;
        self.placed = true;
        self.jump = self.jump.wrapping_add(1);
        self.guns = Guns::default();
        self.contacts.clear();
        self.track.clear();
        (self.target, self.mode, self.alarm, self.trigger) = (None, Mode::Search, None, false);
        (self.trim, self.goal_t, self.firing, self.free_t, self.held) = (0.0, 0.0, 0.0, 0.0, 0.0);
        self.still = (self.d.pos, 0.0);
        self.turn = Vec3::ZERO;
        self.go_at = self.clock + self.lv().react * (0.8 + 0.7 * self.rnd().abs());
        self.send = 0.0;
    }

    /// A launcher that would throw it into a hill or a wall is turned.
    fn point_away(&mut self, v: &View, f: &Field) {
        let (rot, at) = (self.d.rot, self.d.pos + Vec3::Y);
        let far = |turn: f32| {
            let q = Quat::from_rotation_y(turn);
            let dir = (q * flat(rot * Vec3::NEG_Z).normalize_or(Vec3::NEG_Z) + Vec3::Y * 0.3).normalize();
            let free = (1..=9).take_while(|&i| !f.blocked(v, at + dir * (i as f32 - 1.0) * 6.0, at + dir * i as f32 * 6.0, 1.5, 0.3)).count();
            (free, q)
        };
        let mut best = far(0.0);
        for i in 1..12 {
            let o = far(if i % 2 == 0 { -1.0 } else { 1.0 } * ((i + 1) / 2) as f32 * 30.0 * DEG);
            if o.0 > best.0 {
                best = o;
            }
        }
        (self.d.rot, self.d.vel) = (best.1 * rot, best.1 * self.d.vel);
    }

    // ---- seeing ----

    fn contact(&mut self, id: u16) -> &mut Contact {
        let i = self.contacts.iter().position(|c| c.id == id).unwrap_or_else(|| {
            self.contacts.push(Contact { id, pos: Vec3::ZERO, vel: Vec3::ZERO, ago: 1e3, since: 0.0, wait: 0.0, vis: false, known: false });
            self.contacts.len() - 1
        });
        &mut self.contacts[i]
    }

    /// Could a pilot at this place notice it, if nothing is in the way?
    fn in_view(&self, o: &Other) -> bool {
        let lv = self.lv();
        let to = o.pos - self.d.pos;
        let dist = to.length();
        dist < lv.near || dist < lv.sight && self.gun_dir().dot(to / dist.max(0.1)) > (lv.view * DEG).cos()
    }

    fn look(&mut self, v: &View, o: &Other) {
        let to = o.pos - self.d.pos;
        let dist = to.length().max(0.1);
        let vis = self.in_view(o) && ray(&v.sc, self.d.pos, to / dist, dist) > dist - 1.5;
        let wait = self.lv().react * (0.7 + 0.6 * self.rnd().abs() + dist / 250.0);
        let c = self.contact(o.id);
        if vis && c.ago > 0.8 {
            // a new sighting; faster if it knew that somebody is there
            // a glimpse a moment ago counts
            c.known &= c.ago < 6.0;
            if c.known || c.ago >= 6.0 {
                c.since = 0.0;
                c.wait = if c.known { wait * 0.5 } else { wait };
            }
        }
        c.vis = vis;
        if vis {
            c.ago = 0.0;
        }
    }

    /// Heard or felt, not seen: only about where.
    fn suspect(&mut self, id: u16, at: Vec3) {
        let off = vec3(self.rnd(), self.rnd() * 0.3, self.rnd()) * at.distance(self.d.pos) * 0.12;
        let c = self.contact(id);
        if c.ago > 0.5 {
            (c.pos, c.vel) = (at + off, Vec3::ZERO);
            c.ago = c.ago.min(1.0);
            c.known = true;
        }
    }

    fn sense(&mut self, v: &View, all: &[Other], dt: f32) {
        for c in &mut self.contacts {
            c.ago += dt;
            if c.vis || c.known {
                c.since += dt;
            }
            if let Some(o) = all.iter().find(|o| o.id == c.id).filter(|_| c.vis) {
                (c.pos, c.vel, c.ago) = (o.pos, o.vel, 0.0);
                c.known |= c.since > c.wait;
            }
        }
        self.contacts.retain(|c| c.ago < 9.0 && (c.ago > 1.0 || all.iter().any(|o| o.id == c.id)));
        if let Some(c) = self.target.and_then(|t| self.contacts.iter().find(|c| c.id == t)).filter(|c| c.vis) {
            self.track.push_back((self.clock, c.pos, c.vel));
        }
        while self.track.front().is_some_and(|t| t.0 < self.clock - 0.6) {
            self.track.pop_front();
        }
        for e in v.events {
            match e {
                S2C::Shots(l) => {
                    let me = self.id;
                    for (id, a, b) in l.iter().filter(|s| s.0 != me) {
                        let (a, b) = (Vec3::from(*a), Vec3::from(*b));
                        if a.distance(self.d.pos) < self.lv().hear {
                            self.suspect(*id, a);
                        }
                        // tracers passing close by
                        let near = closest_on_segment(self.d.pos, a, b).distance(self.d.pos) < 5.0;
                        if near && self.lv().wise && self.alarm.is_none() {
                            self.alarm = Some((self.clock, a));
                        }
                    }
                }
                S2C::Hurt { victim, by, from, .. } if *victim == self.id => {
                    self.suspect(*by, Vec3::from(*from));
                    if self.alarm.is_none_or(|a| self.clock - a.0 > 3.0) {
                        self.alarm = Some((self.clock, Vec3::from(*from)));
                    }
                }
                _ => {}
            }
        }
    }

    /// What it believes about the target now: seen a moment ago, flown on in
    /// its head.
    fn believed(&self) -> Option<(Vec3, Vec3)> {
        let lv = self.lv();
        let t = self.clock - lv.lag;
        let s = self.track.iter().rev().find(|s| s.0 <= t).or(self.track.front())?;
        // longer unseen it only guesses
        let late = (self.clock - s.0).min(1.2);
        Some((s.1 + s.2 * late * lv.lead, s.2))
    }

    // ---- deciding ----

    fn choose(&mut self, all: &[Other]) {
        let lv = self.lv();
        let (me, aim) = (self.d.pos, self.gun_dir());
        let mut best: Option<(f32, u16)> = None;
        for c in self.contacts.iter().filter(|c| c.known) {
            let Some(o) = all.iter().find(|o| o.id == c.id) else { continue };
            let to = c.pos - me;
            let dist = to.length().max(1.0);
            let mut cost = dist + if c.vis { 0.0 } else { 60.0 + 20.0 * c.ago };
            if lv.wise {
                let facing = o.aim.dot(-to / dist);
                cost += 45.0 * (1.0 - aim.dot(to / dist)) + 0.35 * o.hp as f32;
                // somebody busy with others rather than one who waits for it
                cost += if facing > 0.95 { 15.0 } else { 0.0 };
            }
            // nobody waits for long in front of a pilot who can't be hurt
            cost += if o.safe { 70.0 } else { 0.0 };
            if self.target == Some(c.id) {
                cost -= if lv.wise { 25.0 } else { 50.0 };
            }
            if best.is_none_or(|b| cost < b.0) {
                best = Some((cost, c.id));
            }
        }
        let next = best.map(|b| b.1);
        if next != self.target {
            self.target = next;
            self.track.clear();
            (self.settled, self.fight_t) = (0.0, 0.0);
        }
    }

    /// Is it in somebody's line of fire, as far as it can tell?
    fn aimed_at(&self, all: &[Other]) -> Option<Vec3> {
        self.contacts.iter().filter(|c| c.vis).find_map(|c| {
            let o = all.iter().find(|o| o.id == c.id)?;
            let to = self.d.pos - o.pos;
            (to.length() < 150.0 && o.aim.dot(to.normalize_or_zero()) > 0.985).then_some(o.pos)
        })
    }

    fn decide(&mut self, v: &View, f: &Field, all: &[Other], hp: u8) {
        let lv = self.lv();
        let me = self.d.pos;
        // the target first, then one of the others in turn: two looks at most
        if let Some(o) = self.target.and_then(|t| all.iter().find(|o| o.id == t)) {
            self.look(v, o);
        }
        for _ in 0..all.len() {
            self.scan = (self.scan + 1) % all.len();
            let o = &all[self.scan];
            if o.id != self.id && Some(o.id) != self.target {
                if self.in_view(o) {
                    self.look(v, o);
                    break;
                }
                self.contact(o.id).vis = false;
            }
        }
        self.choose(all);
        self.blunder -= THINK_DT;
        if self.blunder < -0.9 {
            self.blunder = lv.blunder * (1.0 + 0.5 * self.rnd());
        }
        let blind = self.blunder < 0.0;
        let threat = if blind { None } else { self.aimed_at(all) };
        // under fire
        if let Some((t, from)) = self.alarm.filter(|a| self.clock - a.0 > lv.react * 0.8) {
            self.alarm = None;
            let near_cover = hp <= lv.cover && !self.wing();
            if self.clock - t < 3.0 && !matches!(self.mode, Mode::Dodge(_) | Mode::Cover(..)) && self.chance(lv.dodge) && !blind {
                self.side = if self.rnd() > 0.0 { 1.0 } else { -1.0 };
                self.mode = Mode::Dodge(0.6 + 0.5 * self.rnd().abs());
                if near_cover {
                    self.find_cover(v, f, from);
                }
            }
        }
        let hot = self.guns.jammed || self.guns.heat > 0.85;
        if let Some(from) = threat.filter(|_| lv.cover > 0 && !self.wing() && (hot || hp <= lv.cover)) {
            if !matches!(self.mode, Mode::Cover(..)) {
                self.find_cover(v, f, from);
            }
        }
        let seen = self.target.and_then(|t| self.contacts.iter().find(|c| c.id == t)).copied();
        self.mode = match self.mode {
            Mode::Break(t) if t > THINK_DT => Mode::Break(t - THINK_DT),
            Mode::Dodge(t) if t > THINK_DT => {
                if self.chance(0.12 * lv.dodge) {
                    self.side = -self.side;
                }
                Mode::Dodge(t - THINK_DT)
            }
            Mode::Cover(p, t) if t > THINK_DT && (self.guns.heat > 0.3 || t > 2.0) => Mode::Cover(p, t - THINK_DT),
            _ if seen.is_some_and(|c| c.ago < 1.5) => Mode::Attack,
            _ => Mode::Search,
        };
        if self.mode == Mode::Attack {
            self.fight_t += THINK_DT;
            if let Some((at, vel)) = self.believed() {
                let to = at - me;
                let dist = to.length().max(0.1);
                let closing = (self.d.vel - vel).dot(to / dist);
                let near = if self.wing() { 16.0 + closing.max(0.0) * 0.8 } else { 7.0 + closing.max(0.0) * 0.55 };
                // a plane that chases its tail flies away for a new run
                let circling = self.wing() && self.fight_t > 6.0 && self.gun_dir().dot(to / dist) < 0.7;
                if dist < near || circling {
                    self.side = if to.cross(self.d.vel).y > 0.0 { -1.0 } else { 1.0 };
                    let k = 1.0 + 0.4 * self.rnd();
                    self.mode = Mode::Break(if circling { 2.6 } else if self.wing() { 1.7 } else { 0.9 + lv.react } * k);
                    self.fight_t = 0.0;
                }
            }
        } else {
            self.fight_t = 0.0;
        }
        self.goal_t -= THINK_DT;
        if self.goal_t <= 0.0 || flat(self.goal - me).length() < if self.wing() { 35.0 } else { 9.0 } {
            self.wander(v);
            self.lonely += 1;
        }
        if self.mode != Mode::Search || seen.is_some() {
            self.lonely = 0;
        }
        // Found nobody for a while: a pilot now looks at the map in the corner,
        // which shows everybody, and flies about there. Whom it wants to
        // shoot at it still has to see.
        if self.lonely > 1 {
            self.lonely = 0;
            let near = all.iter().filter(|o| o.id != self.id && !o.safe).min_by(|a, b| a.pos.distance(me).total_cmp(&b.pos.distance(me)));
            if let Some(o) = near {
                let off = vec3(self.rnd(), 0.0, self.rnd()) * (45.0 - 10.0 * self.level as f32);
                let (pad, _) = active_pad();
                let p = pad + flat(o.pos + off - pad).clamp_length_max(AREA_R - 40.0);
                self.goal = vec3(p.x, v.sc.terr.height(p.x, p.z) + if self.wing() { 28.0 } else { 11.0 }, p.z);
                self.goal_t = 14.0;
            }
        }
        // the last place it saw or heard somebody at beats a random one
        if let Some(c) = seen.filter(|c| self.mode == Mode::Search && flat(c.pos - me).length() > 12.0) {
            self.goal = c.pos + Vec3::Y * 4.0;
        }
        let want = self.intend();
        self.find_way(v, f, want);
    }

    fn wander(&mut self, v: &View) {
        let (pad, _) = active_pad();
        let (ox, oz, sx, sz) = active_map_bounds();
        let r = if self.wing() { 130.0 } else { 95.0 } * (0.5 + 0.5 * self.rnd().abs());
        let a = self.rnd() * std::f32::consts::PI;
        let x = (pad.x + a.cos() * r).clamp(ox + 40.0, ox + sx - 40.0);
        let z = (pad.z + a.sin() * r).clamp(oz + 40.0, oz + sz - 40.0);
        let up = if self.wing() { 28.0 } else { 9.0 } + 12.0 * self.rnd().abs();
        self.goal = vec3(x, v.sc.terr.height(x, z).max(pad.y - 10.0) + up, z);
        self.goal_t = 14.0;
    }

    /// Somewhere near where the other one can't see it.
    fn find_cover(&mut self, v: &View, f: &Field, from: Vec3) {
        let me = self.d.pos;
        for _ in 0..3 {
            let a = self.rnd() * std::f32::consts::PI;
            let r = 14.0 + 22.0 * self.rnd().abs();
            let p = vec3(me.x + a.cos() * r, 0.0, me.z + a.sin() * r);
            let p = p + Vec3::Y * (v.sc.terr.height(p.x, p.z) + 3.0 + 4.0 * self.rnd().abs());
            let to = p - from;
            let dist = to.length().max(0.1);
            if !f.blocked(v, me, p, 0.7, 1.0) && ray(&v.sc, from, to / dist, dist) < dist - 2.0 {
                self.mode = Mode::Cover(p, 4.0);
                return;
            }
        }
    }

    /// The velocity it would like, regardless of what is in the way.
    fn intend(&self) -> Vec3 {
        let lv = self.lv();
        let me = self.d.pos;
        let top = if self.wing() { self.cruise() } else { lv.speed * (DRONE_SPECS[self.d.class].vis_scale + 0.3).clamp(0.7, 1.0) * self.calm };
        let to = self.believed().map_or(self.goal - me, |b| b.0 - me);
        let ahead = to.normalize_or(Vec3::NEG_Z);
        let across = flat(ahead).cross(Vec3::Y).normalize_or(Vec3::X) * self.side;
        match self.mode {
            Mode::Search => (self.goal - me).clamp_length_max(top * 0.85),
            Mode::Attack if self.wing() => ahead * top,
            Mode::Attack => {
                // the run may already be faster
                let top = top.max(self.d.vel.dot(ahead));
                let h = Vec3::Y * ((to.y + self.stack(to)).clamp(-6.0, 6.0) - ahead.y * top);
                ahead * top + h
            }
            Mode::Break(_) if self.wing() => (flat(-ahead) * 0.35 + across + Vec3::Y * 0.25).normalize_or(across) * top,
            Mode::Break(_) => (across * 0.9 - flat(ahead) * 0.25 + Vec3::Y * 0.12 * self.side) * top,
            Mode::Dodge(_) => {
                let up = if (self.clock * 0.9 + self.id as f32).sin() > 0.0 { 0.45 } else { -0.3 };
                (across + Vec3::Y * up + flat(ahead) * 0.3).normalize_or(across) * top * 1.1
            }
            Mode::Cover(p, _) => ((p - me) * 1.6).clamp_length_max(top),
        }
    }

    /// How much lower than its target it wants to be: aiming up with a
    /// tilted camera it needn't lean forward so much.
    fn stack(&self, to: Vec3) -> f32 {
        let lv = self.lv();
        let tilt = (CAM_TILTS[self.tilt] * DEG).tan();
        if lv.wise { -(flat(to).length() * tilt * 0.45).min(16.0) } else { 1.0 }
    }

    fn cruise(&self) -> f32 {
        let f = wing::figures(self.d.class, &self.spec());
        f.stall * 1.55 + (f.top * 0.85 - f.stall * 1.55).max(0.0) * self.lv().push
    }

    /// Room it keeps to things and to the ground.
    fn room(&self) -> (f32, f32) {
        if self.wing() { (1.6 + wing::size(self.d.class).half, 5.0) } else { (0.75, 1.3) }
    }

    /// Seconds it could fly towards `want` before it hits something.
    fn free(&self, v: &View, f: &Field, want: Vec3, long: f32) -> f32 {
        let (r, low) = self.room();
        let (p0, v0) = (self.d.pos, self.d.vel);
        let mut a = p0;
        let mut vel = v0;
        let mut t = 0.0;
        let dt = 0.2f32;
        let speed = v0.length().max(8.0);
        // g it turns with
        let turn = G * 1.7 / speed;
        // a multirotor brakes no harder than it leans
        let push = (self.lv().lean * DEG).tan() * G * 0.8 * dt;
        while t < long {
            let b;
            if self.wing() {
                let (h, w) = (vel.normalize_or(want), want.normalize_or_zero());
                let off = h.angle_between(w);
                // first it has to roll
                let turn = if t < 0.3 { 0.0 } else { turn };
                let h = if off > 1e-3 { turned(h, w, (turn * dt / off).min(1.0)) } else { h };
                vel = h * speed;
                b = a + vel * dt;
            } else {
                let k = 1.0 - (-dt / 0.5f32).exp();
                let dv = (want - vel) * k;
                let next = vel + flat(dv).clamp_length_max(push) + Vec3::Y * dv.y.clamp(-5.0 * dt, 11.0 * dt);
                b = a + (vel + next) * (0.5 * dt);
                vel = next;
            }
            t += dt;
            // starting from the ground it needs time to gain the room
            if f.hits(v, a, b, r * (0.3 + t).min(1.0), low * t.min(1.0)) {
                return t - dt;
            }
            a = b;
        }
        long
    }

    /// `want`, or the best way around what blocks it.
    fn find_way(&mut self, v: &View, f: &Field, want: Vec3) {
        let me = self.d.pos;
        let (pad, area) = v.mini.map_or((active_pad().0, AREA_R), |p| (p.site.at.at.into(), p.site.at.r + 20.0));
        let (ox, oz, sx, sz) = active_map_bounds();
        let mut want = want;
        // back into the area, and neither into space nor into the ground
        let edge = 30.0;
        let out = flat(me - pad).length() > area || me.x < ox + edge || me.x > ox + sx - edge || me.z < oz + edge || me.z > oz + sz - edge;
        if out {
            want = flat(pad - me).normalize_or(Vec3::X) * want.length().max(6.0) + Vec3::Y * want.y.clamp(-2.0, 2.0);
        }
        let agl = me.y - v.sc.terr.height(me.x, me.z).max(pad.y - 30.0);
        if agl > 75.0 {
            want.y = want.y.min(-2.0);
        }
        if self.wing() {
            // no dive it couldn't pull out of, and up first from the launcher
            let low = me.y - v.sc.terr.under(me);
            let down = (low - 9.0).max(-4.0) / 2.2;
            want.y = want.y.max(-down);
            if self.clock - self.go_at < 3.0 && low < 15.0 {
                want.y = want.y.max(0.3 * want.length());
            }
        }
        // in a mini game no further than it wants to go: nets are close
        let long = if self.wing() { 3.4 } else if v.mini.is_some() { self.goal_t.clamp(0.4, 2.0) } else { 2.0 };
        let speed = want.length().max(3.0);
        let mut best = (f32::MIN, want, 0.0f32);
        let mut try_it = |b: &Bot, w: Vec3, cost: f32| {
            if best.0 >= long - cost {
                return false; // couldn't be better
            }
            let t = b.free(v, f, w, long);
            let score = t - cost;
            if score > best.0 {
                best = (score, w, t);
            }
            t >= long
        };
        let open = try_it(self, want, 0.0);
        if !open {
            let yaw = (-want.x).atan2(-want.z);
            let pitch = (want.y / speed).clamp(-1.0, 1.0).asin();
            let first = self.side;
            for (turn, cost) in [(0.0f32, 0.0f32), (0.35, 0.1), (0.8, 0.25), (1.4, 0.45), (2.2, 0.75), (3.1, 1.0)] {
                for (up, more) in [(0.0f32, 0.0f32), (0.35, 0.12), (0.8, 0.3)] {
                    for s in [first, -first] {
                        if turn == 0.0 && (up == 0.0 || s != first) {
                            continue;
                        }
                        let (y, p) = (yaw + turn * s, (pitch.max(0.0) + up).min(if self.wing() { 0.65 } else { 1.45 }));
                        try_it(self, vec3(-y.sin() * p.cos(), p.sin(), -y.cos() * p.cos()) * speed, cost + more);
                    }
                }
            }
            if !self.wing() {
                try_it(self, Vec3::Y * 5.0, 0.7);
                try_it(self, -flat(self.d.vel) * 0.5 + Vec3::Y, 0.6);
            }
        }
        // where things are in the way all the time it flies slower
        self.calm = if open { (self.calm + 0.35 * THINK_DT).min(1.0) } else { (self.calm - 1.5 * THINK_DT).max(0.45) };
        // closer than it likes to something on every side: up and away
        if best.2 < 0.3 && !self.wing() {
            best = (0.0, self.escape(v, f), long);
        }
        // slow down for what comes
        let slow = if self.wing() { 1.0 } else { (best.2 / 1.2).clamp(0.3, 1.0) };
        (self.way, self.way_free) = (best.1 * slow, best.2);
    }

    /// Towards the most room, and up unless there is a roof.
    fn escape(&self, v: &View, f: &Field) -> Vec3 {
        let me = self.d.pos;
        let roof = [0.5, 1.2, 2.4].iter().any(|&h| f.hits(v, me + Vec3::Y * 0.1, me + Vec3::Y * h, 0.1, 0.0));
        let from = me - Vec3::Y * if roof { 0.5 } else { 0.0 };
        let room = |d: Vec3| (1..=4).take_while(|&i| !f.hits(v, from + d * (i as f32 - 1.0) * 2.0, from + d * i as f32 * 2.0, 0.3, 0.0)).count() as f32;
        let dirs = (0..8).map(|i| Quat::from_rotation_y(i as f32 * std::f32::consts::FRAC_PI_4) * Vec3::X);
        let best = dirs.map(|d| (room(d), d)).max_by(|a, b| a.0.total_cmp(&b.0)).map_or(Vec3::ZERO, |b| b.1 * b.0.min(2.0) * 2.0);
        best + Vec3::Y * if roof { -1.5 } else { 4.0 }
    }

    // ---- flying ----

    /// Guns' line it wants, with all its errors.
    fn aim_line(&mut self, dt: f32) -> Option<(Vec3, f32)> {
        let lv = self.lv();
        let (at, vel) = self.believed()?;
        let to = at - self.d.pos;
        let dist = to.length().max(1.0);
        let dir = to / dist;
        self.settled += dt;
        // crossing targets are harder to follow
        let cross = (vel - self.d.vel).reject_from(dir).length() / dist;
        let k = 1.0 + 2.5 * (-self.settled / lv.settle).exp() + (cross / 0.7).min(2.0) + if self.blunder < 0.0 { 2.0 } else { 0.0 };
        let (x, y) = (self.rnd() + self.rnd(), self.rnd() + self.rnd());
        let tau = 0.45;
        // sum of two even ones: variance 2/3
        self.aim_err += (vec2(x, y) * 1.22) * (2.0 * dt / tau).sqrt() * lv.aim * DEG * k * 0.7 - self.aim_err * (dt / tau);
        let side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = side.cross(dir);
        Some(((dir + side * self.aim_err.x + up * self.aim_err.y).normalize(), dist))
    }

    #[allow(clippy::too_many_arguments)]
    fn act(&mut self, v: &View, f: &Field, all: &[Other], hp: u8, dt: f32, turns: &mut u32) {
        self.clock += dt;
        self.sense(v, all, dt);
        self.think -= dt;
        // not all of them in the same frame
        if self.think <= 0.0 && *turns > 0 {
            *turns -= 1;
            self.think = (self.think + THINK_DT).max(0.0);
            self.decide(v, f, all, hp);
        }
        let lv = self.lv();
        let line = if self.target.is_some() { self.aim_line(dt) } else { None };
        self.pull_trigger(v, line, all, dt);
        let face = match (self.mode, line) {
            (Mode::Search, _) | (_, None) => {
                // looks around on its way
                let sweep = (self.clock * 0.9 + self.id as f32).sin() * 0.8;
                Quat::from_rotation_y(sweep) * flat(self.goal - self.d.pos).normalize_or(Vec3::NEG_Z)
            }
            (_, Some((dir, _))) => dir,
        };
        if self.wing() {
            let (gun, dir) = match (self.mode, line) {
                (Mode::Attack, Some((d, _))) if self.way_free > 1.5 && (d.y > 0.1 || self.d.pos.y - v.sc.terr.under(self.d.pos) > 7.0) => (true, d),
                _ => (false, self.way.normalize_or(Vec3::NEG_Z)),
            };
            let up = self.pull_up(v);
            self.sticks = match up {
                Some(up) => self.hands_wing(up, false, true, dt),
                None => self.hands_wing(dir, gun, false, dt),
            };
            return;
        }
        let mut want = Want::Go(self.way, face);
        if let (Mode::Attack, Some((dir, dist))) = (self.mode, line) {
            let speed = self.d.vel.dot(dir);
            // the run: guns on the target; before it gets too fast or when
            // the way isn't free it only flies for a moment
            if self.way_free > 0.9 && dist < lv.range * 1.25 && speed < lv.speed * 1.25 * self.calm {
                let busy = self.alarm.is_some() || self.aimed_at(all).is_some();
                let weave = lv.weave * if busy { 24.0 } else { 9.0 } * DEG;
                let roll = weave * (self.clock * (2.1 + 0.4 * (self.id % 5) as f32) + self.id as f32).sin().signum();
                want = Want::Aim(dir, roll * 0.8, self.way.y);
            }
        }
        self.sticks = self.hands_quad(v, want, dt);
    }

    fn pull_trigger(&mut self, v: &View, line: Option<(Vec3, f32)>, all: &[Other], dt: f32) {
        let lv = self.lv();
        self.firing -= dt;
        self.trigger = false;
        let Some((dir, dist)) = line.filter(|_| v.phase == P_RUNNING) else { return };
        let t = self.target.unwrap();
        let Some(c) = self.contacts.iter().find(|c| c.id == t) else { return };
        // it doesn't shoot at what it no longer sees, the slower ones a bit longer
        if c.ago > lv.react * 0.5 || c.vis && c.since < c.wait || dist > lv.range {
            return;
        }
        let Some(o) = all.iter().find(|o| o.id == t) else { return };
        if o.safe && lv.wise {
            return;
        }
        let off = self.gun_dir().angle_between(dir);
        let on = off < lv.loose * (hit_radius(o.class, dist) / dist).atan().max(0.6 * DEG);
        if self.firing > 0.0 {
            self.trigger = off < 3.0 * lv.loose * (hit_radius(o.class, dist) / dist).atan();
        } else if on && self.firing < -lv.pause * if self.guns.heat > 0.5 * lv.cool { 1.0 } else { 0.4 } && self.guns.heat < lv.cool && !self.guns.jammed {
            self.firing = lv.burst * (1.0 + 0.4 * self.rnd());
            self.trigger = true;
        }
    }

    /// Rates that turn the aircraft to an attitude, as far as the level's
    /// hands go. Closed loops throughout: small changes of the flight model
    /// only make them a little softer or harder.
    fn turn_to(&mut self, q: Quat, dt: f32) -> Vec3 {
        let q = if q.dot(self.d.rot) < 0.0 { -q } else { q };
        let axis = |q: Quat| (if q.w < 0.0 { -q } else { q }).to_scaled_axis();
        let err = axis(self.d.rot.conjugate() * q);
        let moved = axis(self.last_want.conjugate() * q) / dt.max(1e-3);
        self.last_want = q;
        let lv = self.lv();
        let w = (err * 9.0 + moved.clamp_length_max(2.0) * 0.6).clamp_length_max(lv.rate);
        self.turn += (w - self.turn) * (dt / 0.05).min(1.0);
        self.turn
    }

    fn hands_quad(&mut self, v: &View, want: Want, dt: f32) -> [f32; 4] {
        let lv = self.lv();
        let spec = self.spec();
        let vel = self.d.vel;
        let up = self.d.up();
        let agl = self.d.pos.y - v.sc.terr.floor(self.d.pos);
        // on its side on the ground: it flips itself over
        if agl < 0.6 && up.y < 0.5 {
            return [0.0, 1.0, 0.0, 0.0];
        }
        let low = agl < 1.6 && vel.length() < 4.0;
        let (q, thrust, vy) = match want {
            _ if low => {
                let yaw = self.d.yaw();
                (orient(yaw, 0.0, 0.0), G + (4.0 - vel.y) * 3.0, 4.0)
            }
            Want::Go(to, face) => {
                let lean = (lv.lean * DEG).tan() * G;
                let mut a = (to - vel) * 2.4 + vel * (vel.length() * spec.drag * 0.8);
                let side = flat(a).clamp_length_max(lean);
                a = vec3(side.x, a.y.clamp(-0.65 * G, 1.6 * G), side.z);
                let t = a + Vec3::Y * G;
                let y = t.normalize_or(Vec3::Y);
                let x = face.cross(y).normalize_or(self.d.rot * Vec3::X);
                (Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))), t.dot(up).max(0.0), to.y)
            }
            Want::Aim(dir, roll, climb) => {
                let t = CAM_TILTS[self.tilt] * DEG;
                let gun = vec3(0.0, t.sin(), -t.cos());
                // roll first, then pitch up to the height of the target
                let g = orient(0.0, 0.0, roll) * gun;
                let pitch = (dir.y / g.y.hypot(g.z)).clamp(-1.0, 1.0).asin() - g.y.atan2(-g.z);
                let pitch = pitch.clamp(-80.0 * DEG, 60.0 * DEG);
                let g = orient(0.0, pitch, roll) * gun;
                let yaw = (-dir.x).atan2(-dir.z) - (-g.x).atan2(-g.z);
                let lift = G + (climb.clamp(-6.0, 6.0) - vel.y) * 2.4;
                (orient(yaw, pitch, roll), lift / up.y.max(0.35), climb)
            }
        };
        self.trim = (self.trim + (vy - vel.y).clamp(-2.0, 2.0) * 0.04 * dt).clamp(-0.12, 0.12);
        let w = self.turn_to(q, dt);
        let volts = (self.d.pack_v / spec.rated_v).max(0.5);
        let rpm = (thrust.max(0.0) * spec.mass / spec.max_thrust).sqrt() / volts;
        let thr = power::stick(power::above_idle(rpm) + self.trim);
        [w.x / RATE_PITCH, -w.z / RATE_ROLL, w.y / RATE_YAW, thr].map(|s| s.clamp(-1.0, 1.0))
    }

    /// In a dive it could hardly end above the ground: which way out.
    fn pull_up(&self, v: &View) -> Option<Vec3> {
        let (p, vel) = (self.d.pos, self.d.vel);
        if self.d.wing.phase == Phase::Held || vel.y > 1.0 {
            return None;
        }
        let speed = vel.length().max(5.0);
        let ground = [0.0, 0.6, 1.2].map(|t| v.sc.terr.under(p + flat(vel) * t)).into_iter().fold(f32::MIN, f32::max);
        let steep = 1.0 - flat(vel).length() / speed;
        let need = speed * speed * steep / (2.2 * G) - vel.y * 0.5 + 3.5;
        (p.y - ground < need).then(|| (flat(vel).normalize_or(self.d.rot * Vec3::NEG_Z) + Vec3::Y * 0.45).normalize())
    }

    /// Bank until the lift points where it has to go, and pull.
    fn hands_wing(&mut self, dir: Vec3, gun: bool, hard: bool, dt: f32) -> [f32; 4] {
        let lv = self.lv();
        if self.d.wing.phase == Phase::Held {
            // the launcher wants to see a closed throttle now and then
            self.held += dt;
            return [0.0, 0.0, 0.0, if self.held % 3.0 < 0.3 { 0.0 } else { 0.9 }];
        }
        self.held = 0.0;
        let vel = self.d.vel;
        let v = vel.length().max(5.0);
        let vs = self.d.wing.vs.max(5.0);
        let mut dir = dir;
        if v < 1.3 * vs {
            dir = vec3(dir.x, dir.y.min(0.05), dir.z).normalize_or(dir);
        }
        dir.y = dir.y.clamp(-0.75, 0.6);
        let inv = self.d.rot.conjugate();
        let from = if gun { self.gun_dir() } else { vel / v };
        let off = from.angle_between(dir);
        let e = (dir - from * dir.dot(from)).normalize_or(self.d.up()) * off.min(1.2);
        // m/s² across the path, as much as the wing carries
        let slow = v / vs;
        let most = (0.75 * slow * slow).clamp(0.6, if hard { 5.0 } else { 2.0 + 2.5 * lv.push }) * G;
        let k = if hard { 5.0 } else if gun { 3.0 } else { 2.0 };
        let a = (e * v * k).clamp_length_max(most);
        let lift = inv * (a + Vec3::Y * G);
        let roll = lift.x.atan2(lift.y);
        let ab = inv * a;
        let pull = ab.y / v * roll.cos().max(0.0).powi(2) + if gun { (inv * e).y * 1.5 * roll.cos().max(0.0) } else { 0.0 };
        let hands = if hard { 1.0 } else { (lv.rate / 4.0).clamp(0.5, 1.0) };
        let r = (roll * 5.0 * hands).clamp(-6.0 * hands, 6.0 * hands) / (540.0 * DEG);
        let p = pull / (300.0 * DEG);
        // the last degrees sideways with the rudder
        let y = if gun && off < 0.25 { (-(inv * e).x * 7.0).clamp(-0.7, 0.7) } else { 0.0 };
        let speed = self.cruise();
        let thr = 0.6 + (speed - self.d.wing.air) * 0.09 + dir.y * 0.9 + (lift.length() / G - 1.0) * 0.15;
        let to = [p.clamp(-0.6, 1.0), r.clamp(-1.0, 1.0), y, thr.clamp(0.1, 1.0)];
        let k = (dt / 0.06).min(1.0);
        std::array::from_fn(|i| self.sticks[i] + (to[i] - self.sticks[i]) * k)
    }

    /// One frame of physics, as the main loop does it for the pilot.
    fn fly(&mut self, v: &View, f: &Field, all: &[Other], dt: f32) {
        let me = self.id;
        let spec = self.spec();
        let d = &mut self.d;
        let agl = d.pos.y - v.sc.terr.floor(d.pos);
        d.gust = gust_accel(v.time, v.wind, v.exposure, agl);
        d.batt_mah = spec.batt_mah;
        d.mot.airmode = true;
        if is_wing(d.class) {
            wing::prepare(d, &v.sc);
        }
        let from = d.pos;
        let [p, r, y, t] = self.sticks;
        d.feel(dt, f.near(from).iter().filter_map(|&i| f.boxes.get(i as usize).copied()), v.water, all.iter().filter(|o| o.id != me).filter_map(|o| o.wake));
        d.update(dt, p, r, y, t, v.wind, [1.0; 3], &mut [], v.sc.terr, true, spec);
        if d.ev_respawn {
            return;
        }
        if nature::in_water(v.water, d.pos) {
            d.drown();
            d.vel = water_drag(d.vel, dt);
        }
        let scale = DRONE_SPECS[d.class].vis_scale;
        for &i in f.near(d.pos) {
            let i = i as usize;
            if let Some((c, h)) = f.boxes.get(i) {
                d.collide_aabb_drone(*c, *h, scale);
                continue;
            }
            // trees fall for the pilot of this game only, and not for bots
            let o = &v.sc.obstacles[i - f.boxes.len()];
            if o.broken() || flat(o.p - d.pos).length() > o.r * 1.2 + 6.0 {
                continue;
            }
            let was = d.vel;
            let mut o = Obstacle { hp: f32::INFINITY, ..Obstacle::new(o.p, o.r, o.sp) };
            if o.collide_drone(d, scale) {
                let hit = d.vel - was;
                if hit.length() > CRASH_GROUND_V && d.crash_t <= 0.0 {
                    d.crash(hit.length(), hit.normalize_or_zero());
                }
            }
        }
        if solid::active() {
            d.collide_blocks(if from.distance(d.pos) < 6.0 { from } else { d.pos }, scale);
        }
    }

    /// Nobody hangs in a corner for long: first another way, then a new start.
    fn unstick(&mut self, dt: f32) -> bool {
        self.still.1 += dt;
        if self.d.pos.distance(self.still.0) > 2.5 {
            self.still = (self.d.pos, 0.0);
        }
        #[cfg(test)]
        {
            self.tally.stuck = self.tally.stuck.max(self.still.1);
            if self.still.1 > 4.0 && self.still.1 % 1.0 < dt && std::env::var("BT_LOG").is_ok() {
                println!("T   still {:.0} s: {} {:?} at {:.1} v {:.1} up {:.2} way {:.1} free {:.1} want {:.1} sticks {:.2?} guns {:.1} dmg {}", self.still.1, self.level, self.mode, self.d.pos, self.d.vel, self.d.up(), self.way, self.way_free, self.intend(), self.sticks, self.guns.heat, self.d.damaged);
            }
        }
        if self.still.1 > 3.0 && (self.still.1 % 1.5) < dt {
            self.side = -self.side;
            self.mode = Mode::Break(1.2);
            self.goal_t = 0.0;
        }
        self.still.1 > 9.0
    }
}

/// Turns a unit vector towards another one by this share of the angle.
fn turned(from: Vec3, to: Vec3, k: f32) -> Vec3 {
    let axis = from.cross(to).normalize_or(from.any_orthonormal_vector());
    Quat::from_axis_angle(axis, from.angle_between(to) * k) * from
}

// ---- all of them ----

/// Flies the bots of a room.
#[derive(Default)]
pub struct Host {
    pub bots: Vec<Bot>,
    field: Option<Field>,
    /// for the server: states and shots of the bots
    pub out: Vec<(u16, C2S)>,
    cost: (f64, u32),
}

impl Host {
    /// One frame in the game: flies the bots if that is this game's job.
    #[allow(clippy::too_many_arguments)]
    pub fn run(&mut self, mp: &NetClient, me: &Drone, tilt: usize, in_menu: bool, sc: Scene, water: &[WaterRect], air: (f32, f32), play: Option<&mini::Play>, dt: f32) {
        if !mp.hosting() {
            self.bots.clear();
            self.out.clear();
            return;
        }
        let begin = crate::net::clock();
        let (now, epoch, round, phase) = mp.moment();
        let safe = |id: u16| mp.vital(id).1 & V_SAFE != 0;
        let mut others = Vec::new();
        if me.crash_t <= 0.0 {
            let aim = pvp::gun_dir(me, tilt);
            others.push(Other { id: mp.id, pos: me.pos, vel: me.vel, aim, class: me.class, hp: mp.vital(mp.id).0, safe: in_menu || safe(mp.id), seen: now, wake: aero::Wake::of_drone(me) });
        }
        let mut jobs = Vec::new();
        for (&id, p) in &mp.peers {
            if let Some(&(_, level)) = mp.bots.iter().find(|b| b.0 == id) {
                jobs.push(Job { id, level, class: p.class, build: p.build, tilt: p.tilt, pose: p.now });
            } else if let Some(n) = p.now.filter(|n| n.flags & F_CRASHED == 0) {
                let deg = if is_wing(p.class) { wing::CAM_TILTS[p.tilt] } else { CAM_TILTS[p.tilt] };
                let aim = n.rot * Quat::from_rotation_x(deg * DEG) * Vec3::NEG_Z;
                others.push(Other { id, pos: n.pos, vel: n.vel, aim, class: p.class, hp: mp.vital(id).0, safe: n.flags & F_MENU != 0 || safe(id), seen: mp.seen(id), wake: aero::Wake::of(p.class, n.pos, n.rot, n.vel, n.rpm) });
            }
        }
        let (wind, exposure) = air;
        let time = now as f32 / 1000.0;
        self.step(&View { sc, water, others: &others, jobs: &jobs, vitals: mp.all_vitals(), events: &mp.fight, now, epoch, round, phase, time, wind, exposure, mini: play }, dt);
        for (id, m) in &mut self.out {
            if let C2S::Cut { victim, seen, .. } = m {
                *seen = if *victim == mp.id { now } else { mp.seen(*victim) };
            }
            mp.send_bot(*id, m.clone());
        }
        // dev hook: what they cost
        self.cost = (self.cost.0 + crate::net::clock() - begin, self.cost.1 + 1);
        if self.cost.1 == 600 {
            if crate::hook::var("BOSCO_BOTLOG").is_ok() {
                eprintln!("bots: {} flown, {:.0} us a frame", self.bots.len(), self.cost.0 / 600.0 * 1e6);
            }
            self.cost = (0.0, 0);
        }
    }

    pub fn step(&mut self, v: &View, dt: f32) {
        self.out.clear();
        let field = self.field.get_or_insert_with(|| Field::new(&v.sc));
        self.bots.retain(|b| v.jobs.iter().any(|j| j.id == b.id));
        for j in v.jobs {
            if !self.bots.iter().any(|b| b.id == j.id) {
                let seed = (j.id as u32).wrapping_mul(0x9e37_79b9) ^ v.now.wrapping_mul(0x85eb_ca6b);
                self.bots.push(Bot::new(j, v.round, seed));
            }
        }
        let vital = |id: u16| v.vitals.iter().find(|x| x.0 == id).map_or((100, 0), |x| (x.1, x.2));
        let mut all: Vec<Other> = v.others.to_vec();
        all.extend(self.bots.iter().filter(|b| b.placed && b.d.crash_t <= 0.0).map(|b| Other {
            id: b.id,
            pos: b.d.pos,
            vel: b.d.vel,
            aim: b.gun_dir(),
            class: b.d.class,
            hp: vital(b.id).0,
            safe: vital(b.id).1 & V_SAFE != 0,
            seen: v.now,
            wake: aero::Wake::of_drone(&b.d),
        }));
        let spots: Vec<Vec3> = all.iter().map(|o| o.pos).collect();
        // enough for all of them to think as often as they want
        let mut turns = (self.bots.len() as f32 * dt / THINK_DT).ceil() as u32;
        for b in &mut self.bots {
            if b.round != v.round || !b.placed {
                // taken over with a wreck, or a new round
                let start = b.round != v.round || v.phase != P_RUNNING;
                b.round = v.round;
                match v.mini {
                    Some(p) => b.place_mini(v, p, start),
                    None => b.place(v, field, start, &spots),
                }
            }
            let shot = v.events.iter().any(|e| matches!(e, S2C::Kill { victim, shot: true, .. } if *victim == b.id));
            if shot && b.d.crash_t <= 0.0 {
                b.d.crash(28.0, Vec3::Y);
                b.d.damaged = false;
            }
            b.trigger = false;
            let up = b.d.crash_t <= 0.0;
            let on_pad = b.d.pos.distance(b.spawn) < 1.0;
            // before the start they wait like everybody
            let wait = matches!(v.phase, P_WAIT | P_COUNTDOWN) && on_pad;
            if wait {
                b.go_at = b.go_at.max(b.clock + 0.3 * b.lv().react);
                b.still.1 = 0.0;
            }
            if up && (wait || b.clock < b.go_at && on_pad) {
                b.clock += dt;
                b.sticks = [0.0; 4];
            } else if up {
                let (hp, _) = vital(b.id);
                match v.mini {
                    Some(p) => b.act_mini(v, field, p, dt, &mut turns),
                    None => b.act(v, field, &all, hp, dt, &mut turns),
                }
                if b.unstick(dt) {
                    // as if it had pressed reset: it costs a life
                    b.d.crash(1.0, Vec3::Y);
                    b.d.damaged = false;
                }
            } else {
                b.clock += dt;
            }
            #[cfg(test)]
            let (crashes, was) = (b.d.crashes, b.d.vel);
            b.fly(v, field, &all, dt);
            if let Some(p) = v.mini {
                b.meet_mini(v, p, dt, &mut self.out);
            }
            #[cfg(test)]
            if b.d.crashes > crashes {
                b.tally.crashes += 1;
                if std::env::var("BT_LOG").is_ok() {
                    let h = v.sc.terr.height(b.d.pos.x, b.d.pos.z);
                    println!("T   own {} class {} {:?} at {:.0} ground {h:.0} v {:.0} air {:.0}/{:.0} way {:.0} free {:.1} sticks {:.1?} roll {:.0} alive {:.0}", b.level, b.d.class, b.mode, b.d.pos, was, b.d.wing.air, b.d.wing.vs, b.way, b.way_free, b.sticks, (b.d.rot * Vec3::X).y.asin() / DEG, b.clock - b.go_at);
                }
            }
            if std::mem::take(&mut b.d.ev_respawn) {
                match v.mini {
                    Some(p) => b.place_mini(v, p, false),
                    None => b.place(v, field, false, &spots),
                }
            }
            (b.d.ev_bump, b.d.ev_crash) = (false, false);
            if b.guns.step(b.trigger && b.d.crash_t <= 0.0, dt) {
                let (x, y) = (b.rnd(), b.rnd());
                let dir = b.guns.scatter(b.gun_dir(), b.d.up(), x, y);
                let from = b.d.pos;
                let free = ray(&v.sc, from, dir, GUN_RANGE);
                let hit = first_hit(from, dir, free, all.iter().filter(|o| o.id != b.id).map(|o| (o.id, o.pos, o.class)));
                let to = hit.map_or(from + dir * free, |h| h.1);
                let seen = hit.and_then(|h| all.iter().find(|o| o.id == h.0)).map_or(0, |o| o.seen);
                let shot = Shot { t: v.now, from: from.into(), to: to.into(), victim: hit.map_or(0, |h| h.0), seen, pellets: 1 };
                self.out.push((b.id, C2S::Fire(shot)));
                #[cfg(test)]
                {
                    b.tally.shots += 1;
                    b.tally.hits += hit.is_some() as u32;
                }
            }
            b.send -= dt;
            if b.send <= 0.0 {
                b.send = (b.send + SEND_DT).max(0.0);
                let flags = if b.d.crash_t <= 0.0 && b.d.pos.distance(b.spawn) < 1.0 { F_ON_PAD } else { 0 };
                let ctl = [b.sticks[1], b.sticks[0], b.sticks[2]];
                self.out.push((b.id, C2S::State(state_of(&b.d, v.now, v.epoch, flags, b.jump, ctl))));
            }
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::local::room::{Out, World};
    use std::sync::Arc;

    /// A person in the arena: where it is, as its game would tell.
    pub struct Person {
        pub id: u16,
        out: Arc<Out>,
        d: Drone,
        guns: Guns,
        jump: u8,
        spawn: Vec3,
        ai: Beginner,
    }

    /// Somebody at the keyboard for the first time: wanders about at some
    /// height, sees what is in front, turns to it late and shoots roughly.
    #[derive(Default)]
    struct Beginner {
        t: f32,
        next: f32,
        yaw: f32,
        pit: f32,
        rol: f32,
        alt: f32,
        seed: u32,
        shoots: bool,
        aimed: f32,
        err: Vec4,
        shots: u32,
        hits: u32,
        fire: bool,
        /// keys pressed a moment ago arrive now
        late: VecDeque<(f32, f32, f32, f32)>,
    }

    impl Beginner {
        fn rnd(&mut self) -> f32 {
            self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (self.seed >> 8) as f32 / 8_388_608.0 - 1.0
        }

        /// pitch, roll, yaw, throttle in angle mode; keys only know 0 and 0.3
        fn sticks(&mut self, d: &Drone, terr: &Terrain, all: &[Other], dt: f32) -> [f32; 4] {
            self.t += dt;
            if self.t > self.next {
                self.next = self.t + 1.0 + self.rnd().abs() * 2.0;
                let key = |x: f32| if x > 0.45 { 0.3 } else if x < -0.45 { -0.3 } else { 0.0 };
                (self.yaw, self.rol) = (key(self.rnd()), key(self.rnd() * 0.8));
                self.pit = if self.rnd() > -0.6 { -0.3 } else { 0.0 };
                self.alt = 9.0 + 6.0 * self.rnd();
            }
            let gun = pvp::gun_dir(d, 1);
            // back from the edge
            let home = flat(active_pad().0 - d.pos);
            if home.length() > 90.0 {
                let side = gun.cross(home.normalize()).y;
                (self.yaw, self.rol) = (if gun.dot(home) < 0.0 { 0.3 } else { side.clamp(-0.3, 0.3) }, 0.0);
            }
            let near = all.iter().filter(|o| o.pos.distance(d.pos) < 110.0 && gun.dot((o.pos - d.pos).normalize_or_zero()) > 0.75).min_by(|a, b| a.pos.distance(d.pos).total_cmp(&b.pos.distance(d.pos)));
            let mut yaw = self.yaw;
            self.fire = false;
            if let Some(o) = near.filter(|_| self.shoots) {
                let to = o.pos - d.pos;
                let off = ((-to.x).atan2(-to.z) - (-gun.x).atan2(-gun.z) + 9.4248) % std::f32::consts::TAU - std::f32::consts::PI;
                let high = gun.y.asin() - (to.y / to.length()).asin();
                // how fast it moves across the picture
                let across = flat(to).cross(o.vel - d.vel).y / flat(to).length_squared().max(25.0);
                self.late.push_back((self.t, off, high, across));
                while self.late.len() > 1 && self.late[1].0 < self.t - 0.35 {
                    self.late.pop_front();
                }
                let (_, off, high, across) = self.late[0];
                self.rol = 0.0;
                self.pit = (self.pit - high * 1.2 * dt).clamp(-0.3, 0.15);
                // taps, longer ones the further it is off
                yaw = ((off * 1.5 + across * 0.7) / 220f32.to_radians()).clamp(-0.4, 0.4);
                self.alt = (o.pos.y - terr.height(d.pos.x, d.pos.z)).clamp(4.0, 30.0);
                self.fire = off.abs() < 0.08 && high.abs() < 0.12;
                self.aimed += dt;
                self.err += vec4(off.abs(), high.abs(), high, to.length()) * dt;
            }
            let agl = d.pos.y - terr.height(d.pos.x, d.pos.z);
            let thr = 0.37 + ((self.alt - agl) * 0.35 - d.vel.y).clamp(-2.0, 2.0) * 0.06;
            [self.pit, self.rol, yaw, thr]
        }
    }

    pub struct Arena {
        pub w: World,
        pub now: u32,
        ticks: u32,
        t: f32,
        pub host: Host,
        pub jobs: Vec<Job>,
        pub vitals: Vec<(u16, u8, u8)>,
        pub race: (u8, u8),
        pub kills: Vec<(u32, u16, u16, bool)>,
        pub hurts: Vec<(u32, u16, u16)>,
        shots: Vec<(u16, u8, Shot)>,
        spy: (u16, Arc<Out>),
        pub people: Vec<Person>,
        pub land: Land,
        pub host_s: f64,
        frames: u32,
        pub worst: f64,
        /// everything told to the server about bots and people: when, who, what
        pub tape: Vec<(u32, u16, C2S)>,
    }

    pub struct Land {
        pal: Palette,
        terr: Terrain,
        lm: Vec<Landmark>,
        structs: Vec<Prop>,
        obs: Vec<Obstacle>,
        water: Vec<WaterRect>,
    }

    impl Land {
        pub fn new(name: &str) -> Land {
            let (pal, _, terr, lm, structs, obs) = wing::tests::world(name, "FREESTYLE");
            let water = water_rects(&lm);
            Land { pal, terr, lm, structs, obs, water }
        }
        pub fn scene(&self) -> Scene<'_> {
            Scene { gates: &[], terr: &self.terr, landmarks: &self.lm, structs: &self.structs, obstacles: &self.obs }
        }
    }

    impl Arena {
        /// Bots of these (level, class), and nobody else: the client that
        /// flies them stands far away in its menu.
        pub fn new(land: Land, bots: &[(u8, usize)], seed: u64) -> Arena {
            let out = Arc::new(Out::default());
            let mut w = World::new(seed).with_bots(bots.len() + 1, 0);
            let id = w.join(3, 1, "SPY", [5; 11], CAN_HOST, [0; 2], out.clone(), 1000).unwrap();
            let mut a = Arena {
                w,
                now: 1000,
                ticks: 0,
                t: seed as f32 * 7.0,
                host: Host::default(),
                jobs: Vec::new(),
                vitals: Vec::new(),
                race: (0, 0),
                kills: Vec::new(),
                hurts: Vec::new(),
                shots: Vec::new(),
                spy: (id, out),
                people: Vec::new(),
                land,
                host_s: 0.0,
                frames: 0,
                worst: 0.0,
                tape: Vec::new(),
            };
            a.run(0.6);
            assert_eq!(a.jobs.len(), bots.len());
            for (j, (level, class)) in a.jobs.iter_mut().zip(bots) {
                (j.level, j.class, j.tilt) = (*level, *class, if is_wing(*class) { 0 } else { 1 });
            }
            a.host.bots.clear();
            a
        }

        pub fn beginner(&mut self, shoots: bool) -> u16 {
            let out = Arc::new(Out::default());
            let k = self.people.len() as u64 + 2;
            let id = self.w.join(3, k, "BEGINNER", [5; 11], 0, [0; 2], out.clone(), self.now).unwrap();
            let mut d = Drone::new();
            (d.class, d.on_pad, d.acro) = (5, false, false);
            place_on_pad(&mut d, &self.land.terr);
            settle(&mut d, &self.land.scene(), id as u32, None);
            let ai = Beginner { seed: k as u32 * 77 + self.now, shoots, ..Default::default() };
            self.people.push(Person { id, out, spawn: d.pos, d, guns: Guns::default(), jump: 0, ai });
            id
        }

        pub fn step(&mut self, dt: f32) -> Vec<S2C> {
            self.frames += 1;
            self.t += dt;
            self.now += (dt * 1000.0) as u32;
            while self.now > 1000 + self.ticks * 33 {
                self.ticks += 1;
                self.w.tick(self.now, self.ticks);
            }
            let events: Vec<S2C> = self.spy.1.now().iter().filter_map(|m| S2C::decode(m)).collect();
            for e in &events {
                match e {
                    S2C::Bots { list, .. } => {
                        self.jobs.retain(|j| list.iter().any(|l| l.0 == j.id));
                        for &(id, level) in list {
                            if !self.jobs.iter().any(|j| j.id == id) {
                                self.jobs.push(Job { id, level, class: 5, build: DroneBuild::default(), tilt: 1, pose: None });
                            }
                        }
                    }
                    S2C::Vitals(l) => self.vitals = l.clone(),
                    S2C::Race { round, phase, .. } => self.race = (*round, *phase),
                    S2C::Kill { victim, by, shot } => self.kills.push((self.now, *victim, *by, *shot)),
                    S2C::Hurt { victim, by, .. } => self.hurts.push((self.now, *victim, *by)),
                    _ => {}
                }
            }
            let (spy, now) = (self.spy.0, self.now);
            let far = State { t: now, epoch: 1, flags: F_MENU | F_ON_PAD, pos: [9000.0, 900.0, 9000.0], rot: [0.0, 0.0, 0.0, 1.0], ..Default::default() };
            if self.frames % 6 == 0 {
                self.w.message(3, spy, C2S::State(far), now);
            }
            let sc = self.land.scene();
            let vital = |id: u16| self.vitals.iter().find(|v| v.0 == id).map_or((100, 0), |v| (v.1, v.2));
            let mut others: Vec<Other> = Vec::new();
            for p in &mut self.people {
                for m in p.out.now() {
                    if let Some(S2C::Kill { victim, shot: true, .. }) = S2C::decode(&m) {
                        if victim == p.id && p.d.crash_t <= 0.0 {
                            p.d.crash(28.0, Vec3::Y);
                        }
                    }
                }
                if p.d.crash_t <= 0.0 {
                    others.push(Other {
                        id: p.id,
                        pos: p.d.pos,
                        vel: p.d.vel,
                        aim: pvp::gun_dir(&p.d, 1),
                        class: p.d.class,
                        hp: vital(p.id).0,
                        safe: vital(p.id).1 & V_SAFE != 0,
                        seen: now,
                        wake: aero::Wake::of_drone(&p.d),
                    });
                }
            }
            let kind = gust_exposure(self.land.pal.kind);
            let v = View {
                sc,
                water: &self.land.water,
                others: &others,
                jobs: &self.jobs,
                vitals: &self.vitals,
                events: &events,
                now,
                epoch: 1,
                round: self.race.0,
                phase: self.race.1,
                time: self.t,
                wind: 1.0,
                exposure: kind,
                mini: None,
            };
            let t0 = std::time::Instant::now();
            self.host.step(&v, dt);
            let s = t0.elapsed().as_secs_f64();
            self.host_s += s;
            self.worst = if self.frames > 5 { self.worst.max(s) } else { 0.0 };
            for (id, m) in self.host.out.drain(..) {
                if let C2S::Fire(s) = &m {
                    self.shots.push((id, self.race.1, *s));
                }
                self.tape.push((now, id, m.clone()));
                self.w.message(3, spy, C2S::Bot(id, Box::new(m)), now);
            }
            // the people, after the bots have moved
            let targets: Vec<Other> = self.host.bots.iter().filter(|b| b.d.crash_t <= 0.0).map(|b| Other { id: b.id, pos: b.d.pos, vel: b.d.vel, aim: b.gun_dir(), class: b.d.class, hp: 100, safe: false, seen: now, wake: None }).collect();
            let sc = self.land.scene();
            for p in &mut self.people {
                let st = if self.race.1 == P_RUNNING { p.ai.sticks(&p.d, sc.terr, &targets, dt) } else { [0.0; 4] };
                let spec = effective_drone_spec(DRONE_SPECS[p.d.class], DroneBuild::default());
                p.d.gust = gust_accel(self.t, 1.0, kind, 8.0);
                p.d.soc = 1.0;
                p.d.update(dt, st[0], st[1], st[2], st[3], 1.0, [1.0; 3], &mut [], sc.terr, true, spec);
                if p.d.crash_t <= 0.0 && !p.d.ev_respawn {
                    for (c, h) in sc.landmarks.iter().filter(|l| !is_water(l)).map(|l| (l.0, l.1 * 0.5)).chain(sc.structs.iter().map(|s| (s.c, s.h))) {
                        p.d.collide_aabb_drone(c, h, 1.0);
                    }
                }
                if std::mem::take(&mut p.d.ev_respawn) {
                    let spots: Vec<Vec3> = targets.iter().map(|o| o.pos).collect();
                    settle(&mut p.d, &sc, self.frames, Some(&spots));
                    (p.spawn, p.jump) = (p.d.pos, p.jump.wrapping_add(1));
                }
                p.ai.shots += p.ai.fire as u32;
                if p.guns.step(p.ai.fire && p.d.crash_t <= 0.0 && self.race.1 == P_RUNNING, dt) {
                    let dir = p.guns.scatter(pvp::gun_dir(&p.d, 1), p.d.up(), p.ai.rnd(), p.ai.rnd());
                    let free = ray(&sc, p.d.pos, dir, GUN_RANGE);
                    let hit = first_hit(p.d.pos, dir, free, targets.iter().map(|o| (o.id, o.pos, o.class)));
                    p.ai.hits += hit.is_some() as u32;
                    let to = hit.map_or(p.d.pos + dir * free, |h| h.1);
                    let shot = Shot { t: now, from: p.d.pos.into(), to: to.into(), victim: hit.map_or(0, |h| h.0), seen: now, pellets: 1 };
                    self.tape.push((now, p.id, C2S::Fire(shot)));
                    self.w.message(3, p.id, C2S::Fire(shot), now);
                }
                if self.frames % 2 == 0 {
                    let flags = if p.d.pos.distance(p.spawn) < 1.0 { F_ON_PAD } else { 0 };
                    let m = C2S::State(state_of(&p.d, now, 1, flags, p.jump, [0.0; 3]));
                    self.tape.push((now, p.id, m.clone()));
                    self.w.message(3, p.id, m, now);
                }
            }
            events
        }

        pub fn run(&mut self, secs: f32) {
            for _ in 0..(secs * 62.5) as usize {
                self.step(0.016);
            }
        }

        /// Who flies: id, aircraft, where its guns point, and whether it shoots.
        pub fn aims(&self) -> Vec<(u16, &Drone, Vec3, bool)> {
            self.host.bots.iter().filter(|b| b.d.crash_t <= 0.0 && b.placed).map(|b| (b.id, &b.d, b.gun_dir(), b.trigger)).collect()
        }

        fn bot(&self, id: u16) -> &Bot {
            self.host.bots.iter().find(|b| b.id == id).unwrap()
        }
    }

    pub const OPEN: &str = "Fjordland";
    pub const TOWN: &str = places::PARIS;

    fn lock() -> std::sync::MutexGuard<'static, ()> {
        TEST_GLOBALS.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Fights at once, one pair of levels: kills, crashes and s stuck.
    fn duel(world: &str, class: usize, lo: u8, hi: u8, runs: u64) -> ([u32; 2], u32, f32) {
        let (mut kills, mut own, mut stuck) = ([0; 2], 0, 0.0f32);
        for run in 0..runs {
            let mut a = Arena::new(Land::new(world), &[(lo, class), (hi, class), (lo, class), (hi, class)], run + 1);
            a.run(120.0);
            let level = |id: u16| a.jobs.iter().find(|j| j.id == id).map(|j| (j.level == hi) as usize);
            for k in &a.kills {
                match (level(k.1), level(k.2)) {
                    (Some(v), Some(by)) if v != by => kills[by] += 1,
                    (Some(_), None) => own += 1,
                    _ => {}
                }
            }
            stuck = a.host.bots.iter().map(|b| b.tally.stuck).fold(stuck, f32::max);
        }
        (kills, own, stuck)
    }

    #[test]
    fn a_higher_level_wins_and_nobody_crashes_all_the_time() {
        let _g = lock();
        let (mut own, mut n) = (0, 0.0);
        for (world, class, runs) in [(TOWN, 5, 5), (OPEN, 5, 1), (voxel::WORLD, 5, 3), (TOWN, 9, 2)] {
            let mut all = [0; 2];
            for lo in 0..3 {
                let (k, o, stuck) = duel(world, class, lo, lo + 1, runs);
                assert!(stuck < 10.0, "{world}: {stuck:.0} s in one place");
                if class == 5 {
                    assert!(k[1] > k[0], "{world}: {} {} : {} {}", LEVELS[lo as usize], k[0], k[1], LEVELS[lo as usize + 1]);
                }
                all = [all[0] + k[0], all[1] + k[1]];
                (own, n) = (own + o, n + runs as f32 * 4.0 * 1.9);
            }
            assert!(all[1] > all[0], "{world}, class {class}: {all:?}");
        }
        voxel::leave();
        places::leave();
        assert!((own as f32) < 1.0 * n, "{own} crashes in {n:.0} minutes");
    }

    /// Shots come from the bot's place and along its guns, no faster than the
    /// guns allow, only in a round, and end at the first wall.
    #[test]
    fn shots_are_as_fair_as_a_pilots() {
        let _g = lock();
        for world in [TOWN, voxel::WORLD] {
            let mut a = Arena::new(Land::new(world), &[(3, 5), (2, 9), (3, 6), (1, 5)], 3);
            let (mut done, mut hits, mut per) = (0, 0, std::collections::HashMap::<u16, Vec<u32>>::new());
            for _ in 0..(90.0 * 62.5) as usize {
                a.step(0.016);
                for (id, phase, s) in &a.shots[done..] {
                    let (from, to) = (Vec3::from(s.from), Vec3::from(s.to));
                    let b = a.bot(*id);
                    let (dir, len) = ((to - from).normalize(), from.distance(to));
                    assert!(*phase == P_RUNNING && b.d.crash_t <= 0.0);
                    assert!(from.distance(b.d.pos) < 0.01 && len < GUN_RANGE + 0.1);
                    assert!(dir.angle_between(b.gun_dir()) < 0.03, "{}", dir.angle_between(b.gun_dir()));
                    // rounding decides at the very edge of a block: a hair beside it is as good
                    let side = dir.any_orthonormal_vector() * 0.02;
                    let up = side.cross(dir);
                    let free = [Vec3::ZERO, side, -side, up, -up].map(|o| ray(&a.land.scene(), from + o, dir, len + 0.1)).into_iter().fold(0.0, f32::max);
                    assert!(free > len - 0.3, "{world}: {free} m free, shot {len} m");
                    hits += (s.victim != 0) as u32;
                    per.entry(*id).or_default().push(s.t);
                }
                done = a.shots.len();
            }
            assert!(done > 200 && hits > 20, "{world}: {done} shots, {hits} hits");
            for t in per.values() {
                // a second of fire at most, and then they are hot
                let n = t.iter().map(|&a| t.iter().filter(|&&b| b >= a && b - a < 1000).count()).max().unwrap();
                assert!(n <= 11, "{n} shots in a second");
            }
        }
        voxel::leave();
        places::leave();
    }

    /// A bot of this level hovers high above the pad and looks at `yaw`; s
    /// until it knows of somebody at `at` (relative), and until it shoots.
    fn meets(land: &Land, level: u8, at: Vec3, wall: bool, secs: f32, seed: u32) -> (Option<f32>, Option<f32>) {
        let home = active_pad().0 + Vec3::Y * 60.0;
        let mut sc = land.scene();
        let boxes = [Prop { c: home + at * 0.5, h: vec3(30.0, 30.0, 0.5), ..land.structs[0] }];
        sc.structs = if wall { &boxes } else { &[] };
        let pose = Pose { pos: home, rot: Quat::IDENTITY, vel: Vec3::ZERO, rpm: 0.35, ctl: Vec3::ZERO, flags: F_ARMED, jump: 7 };
        let jobs = [Job { id: 0xf001, level, class: 5, build: DroneBuild::default(), tilt: 1, pose: Some(pose) }];
        let o = Other { id: 9, pos: home + at, vel: Vec3::ZERO, aim: Vec3::Y, class: 5, hp: 100, safe: false, seen: 1, wake: None };
        let mut host = Host::default();
        let (mut knows, mut fires) = (None, None);
        let view = |now: u32| View { sc: Scene { gates: &[], ..sc }, water: &[], others: std::slice::from_ref(&o), jobs: &jobs, vitals: &[], events: &[], now, epoch: 1, round: 1, phase: P_RUNNING, time: 0.0, wind: 0.0, exposure: 0.0, mini: None };
        for i in 0..(secs / 0.016) as u32 {
            let t = i as f32 * 0.016;
            host.step(&view(1000 + i * 16 + seed), 0.016);
            let b = &mut host.bots[0];
            assert_eq!((b.jump, b.d.crash_t > 0.0), (7, false), "it goes on where it was");
            if knows.is_none() && b.target.is_some() {
                knows = Some(t);
            }
            if fires.is_none() && b.trigger {
                fires = Some(t);
            }
        }
        (knows, fires)
    }

    #[test]
    fn a_bot_needs_time_and_a_free_view() {
        let _g = lock();
        let land = Land::new(crate::minigames::arena::LEA);
        let mut last = 100.0;
        for level in 0..4 {
            let lv = &LEVEL[level as usize];
            let (mut sum, n) = (0.0, 12);
            for i in 0..n {
                let (knows, fires) = meets(&land, level, vec3(0.0, 6.0, -45.0), false, 14.0, i * 977);
                let (knows, fires) = (knows.unwrap_or(14.0), fires.unwrap_or(14.0));
                assert!(knows >= lv.react * 0.65 && fires >= knows, "{level}: {knows:.2} {fires:.2}");
                sum += fires / n as f32;
            }
            assert!(sum < last, "level {level} is slower: {sum:.2} s, {last:.2} s");
            println!("T {}: {sum:.2} s from the sight to the first shot", LEVELS[level as usize]);
            last = sum;
            // behind a wall, and far away behind its back
            assert_eq!(meets(&land, level, vec3(0.0, 0.0, -45.0), true, 1.0, 5).0, None);
            assert_eq!(meets(&land, level, vec3(0.0, 0.0, 130.0), false, 0.35, 5).0, None);
        }
    }

    /// BT_WORLDS, BT_SECS, BT_CLASS, BT_RUNS: who beats whom.
    #[test]
    #[ignore]
    fn tournament() {
        let _g = lock();
        let env = |k: &str, d: &str| std::env::var(k).unwrap_or(d.into());
        let secs: f32 = env("BT_SECS", "120").parse().unwrap();
        let runs: u64 = env("BT_RUNS", "4").parse().unwrap();
        for world in env("BT_WORLDS", "Fjordland,ParisSeine,BlockWorld").split(',') {
            for (kind, class) in [("quads", [5usize, 5]), ("planes", [9, 9])] {
                if !env("BT_KIND", "quadsplanes").contains(kind) {
                    continue;
                }
                for (lo, hi) in [(0u8, 1u8), (1, 2), (2, 3)] {
                    let mut kills = [0u32; 2];
                    let mut wins = [0u32; 2];
                    let mut tally = [Tally::default(); 2];
                    let mut own = [0u32; 2];
                    let (mut cost, mut worst, mut fly) = (0.0, 0.0f64, 0.0);
                    for run in 0..runs {
                        let mut a = Arena::new(Land::new(world), &[(lo, class[0]), (hi, class[1]), (lo, class[0]), (hi, class[1])], run * 13 + 1);
                        while a.race.1 != P_RUNNING {
                            a.run(0.1);
                        }
                        let mut t = 0.0;
                        while t < secs && a.race.1 == P_RUNNING {
                            a.run(1.0);
                            t += 1.0;
                        }
                        fly += t;
                        let of = |id: u16| a.jobs.iter().find(|j| j.id == id).map(|j| (j.level == hi) as usize);
                        let mut k = [0u32; 2];
                        for (_, v, by, _) in &a.kills {
                            match (of(*v), of(*by)) {
                                (Some(v), Some(by)) if v != by => k[by] += 1,
                                (Some(v), None) => own[v] += 1,
                                _ => {}
                            }
                        }
                        wins[(k[1] > k[0]) as usize] += (k[1] != k[0]) as u32;
                        (kills[0], kills[1]) = (kills[0] + k[0], kills[1] + k[1]);
                        for b in &a.host.bots {
                            let s = &mut tally[of(b.id).unwrap()];
                            s.shots += b.tally.shots;
                            s.hits += b.tally.hits;
                            s.stuck = s.stuck.max(b.tally.stuck);
                        }
                        cost += a.host_s / a.frames as f64 * 1e6;
                        worst = worst.max(a.worst);
                    }
                    let rate = |t: Tally| 100.0 * t.hits as f32 / t.shots.max(1) as f32;
                    let min = fly / 60.0 * 2.0;
                    println!(
                        "T {world:<13} {kind:<6} {:>6} {:<6} kills {:>3}:{:<3} rounds {}:{} hit% {:>4.1} {:>4.1} shots {} {} crash/min {:.2} {:.2} stuck {:.1} {:.1}s  {:.0} us/frame worst {:.0}",
                        LEVELS[lo as usize], LEVELS[hi as usize], kills[0], kills[1], wins[0], wins[1],
                        rate(tally[0]), rate(tally[1]), tally[0].shots, tally[1].shots, own[0] as f32 / min, own[1] as f32 / min, tally[0].stuck, tally[1].stuck,
                        cost / runs as f64, worst * 1e6
                    );
                }
            }
        }
        voxel::leave();
    }

    /// Each level alone against somebody who flies like a beginner.
    #[test]
    #[ignore]
    fn against_a_beginner() {
        let _g = lock();
        let env = |k: &str, d: &str| std::env::var(k).unwrap_or(d.into());
        let runs: u64 = env("BT_RUNS", "4").parse().unwrap();
        for world in env("BT_WORLDS", "Fjordland,ParisSeine,BlockWorld").split(',') {
            for class in [5usize, 9] {
                for level in 0..4u8 {
                    let (mut won, mut lost, mut own, mut bot_own, mut t, mut first, mut n) = (0, 0, 0, 0, 0.0f32, 0.0f32, 0);
                    let mut tally = Tally::default();
                    let mut aim = (0.0, 0, 0);
                    for run in 0..runs {
                        let mut a = Arena::new(Land::new(world), &[(level, class)], run * 17 + 3);
                        let me = a.beginner(true);
                        a.w = a.w.with_bots(3, 0);
                        while a.race.1 != P_RUNNING {
                            a.run(0.1);
                        }
                        let mut up = a.now;
                        let mut hit: Option<u32> = None;
                        let (mut nk, mut nh) = (0, 0);
                        while a.race.1 == P_RUNNING {
                            a.run(0.1);
                            t += 0.1;
                            for h in &a.hurts[nh..] {
                                if h.1 == me {
                                    hit.get_or_insert(h.0);
                                }
                            }
                            nh = a.hurts.len();
                            for &(at, victim, by, _) in &a.kills[nk..] {
                                if victim == me && by != 0 && by != me {
                                    lost += 1;
                                    first += (at - hit.unwrap_or(up)) as f32 / 1000.0;
                                    n += 1;
                                } else if victim == me {
                                    own += 1;
                                } else if by == me {
                                    won += 1;
                                } else {
                                    bot_own += 1;
                                }
                                if victim == me {
                                    (up, hit) = (at, None);
                                }
                            }
                            nk = a.kills.len();
                            if std::env::var("BT_LOG").is_ok() && (t * 10.0) as u32 % 150 == 0 {
                                let b = &a.host.bots[0];
                                println!("T   {:.0} s: {:?} at {:.0} goal {:.0} lonely {} level {}, person {:.0} v {:.1}", t, b.mode, b.d.pos, b.goal, b.lonely, b.level, a.people[0].d.pos, a.people[0].d.vel);
                            }
                        }
                        let p = &a.people[0].ai;
                        println!("T   err {:.3?}", p.err / p.aimed.max(0.1));
                        aim = (aim.0 + p.aimed, aim.1 + p.shots / 6, aim.2 + p.hits);
                        let b = &a.host.bots[0].tally;
                        (tally.shots, tally.hits) = (tally.shots + b.shots, tally.hits + b.hits);
                    }
                    println!(
                        "T {world:<12} class {class} {:<6} beginner:bot {won:>3}:{lost:<3} own crashes {own}:{bot_own}  one kill every {:.0} s, {:.1} s from the first hit, hit% {:.1}  (it had a target for {:.0} s, shots {} hits {})",
                        LEVELS[level as usize], t / lost.max(1) as f32, first / n.max(1) as f32, 100.0 * tally.hits as f32 / tally.shots.max(1) as f32, aim.0, aim.1, aim.2
                    );
                }
            }
        }
        voxel::leave();
    }

    /// Seven of all levels and kinds: what a frame costs, and how they crash.
    #[test]
    #[ignore]
    fn seven() {
        let _g = lock();
        let env = |k: &str, d: &str| std::env::var(k).unwrap_or(d.into());
        for world in env("BT_WORLDS", "Fjordland,ParisSeine,BlockWorld,Island,Tokyo").split(',') {
            let all = [(0, 5), (1, 9), (2, 6), (3, 5), (0, 10), (2, 12), (3, 9)];
            let mut a = Arena::new(Land::new(world), &all, 5);
            while a.race.1 != P_RUNNING {
                a.run(0.1);
            }
            (a.host_s, a.frames) = (0.0, 10);
            let mut each = Vec::new();
            while a.race.1 == P_RUNNING {
                let s = a.host_s;
                a.step(0.016);
                each.push(a.host_s - s);
            }
            each.sort_by(f64::total_cmp);
            let q = |p: f64| each[((each.len() - 1) as f64 * p) as usize] * 1e6;
            let ids: Vec<String> = a.jobs.iter().map(|j| format!("{}/{}", LEVELS[j.level as usize], j.class)).collect();
            println!("T {world}: mean {:.0} us, median {:.0}, 99% {:.0}, max {:.0}  {}", each.iter().sum::<f64>() / each.len() as f64 * 1e6, q(0.5), q(0.99), q(1.0), ids.join(" "));
            for j in &a.jobs {
                let own = a.kills.iter().filter(|k| k.1 == j.id && (k.2 == 0 || !k.3)).count();
                let k = a.kills.iter().filter(|k| k.2 == j.id).count();
                let d = a.kills.iter().filter(|k| k.1 == j.id).count();
                let b = a.bot(j.id);
                println!("T    {:<6} class {:>2}: kills {k} deaths {d} own {own} stuck {:.1}", LEVELS[j.level as usize], j.class, b.tally.stuck);
            }
        }
        voxel::leave();
    }

    /// What bots ask of a map stays within bounds in every frame, also beside
    /// scanned things with thousands of small triangles. Work is counted, not
    /// timed. By hand: BT_WORLDS, BT_SEEDS=from-to, BT_LONG and BT_DT in s,
    /// BT_ALL=1 looks at every triangle as it was before;
    /// `flown` is the same as long as all of them fly the same way.
    #[test]
    fn no_frame_asks_too_much_of_a_map() {
        let _g = lock();
        let env = |k: &str| std::env::var(k).ok();
        let num = |k: &str, d: f32| env(k).map_or(d, |v| v.parse().unwrap());
        let (long, dt) = (num("BT_LONG", 60.0), num("BT_DT", 0.016));
        let seeds = env("BT_SEEDS").map_or((3, 3), |v| v.split_once('-').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())).unwrap());
        let worlds = env("BT_WORLDS").unwrap_or(places::WORLDS.join(","));
        places::work::ALL.set(env("BT_ALL").is_some());
        let mut wrong = Vec::new();
        for world in worlds.split(',') {
            let (mut ms, mut work, mut flown) = (Vec::new(), Vec::new(), 0xcbf2_9ce4_8422_2325u64);
            for seed in seeds.0..=seeds.1 {
                let classes = [5, 6, 9, 4, 5, 10, 7, 5, 12, 6];
                let all: Vec<(u8, usize)> = (0..5 + seed % 3).map(|i| (((i + seed) % 4) as u8, classes[(seed * 3 + i) as usize % 10])).collect();
                let mut a = Arena::new(Land::new(world), &all, seed);
                for f in 0..(long / dt) as usize {
                    let was = a.host_s;
                    places::work::take();
                    a.step(dt);
                    // (the first ones sort the things of the map)
                    if f > 5 {
                        work.push(places::work::take());
                        ms.push((a.host_s - was) * 1e3);
                    }
                    for v in a.host.bots.iter().flat_map(|b| b.d.pos.to_array()) {
                        flown = (flown ^ v.to_bits() as u64).wrapping_mul(0x100_0000_01b3);
                    }
                }
            }
            ms.sort_by(f64::total_cmp);
            work.sort();
            let at = |p: f64| ((ms.len() - 1) as f64 * p) as usize;
            let mean = ms.iter().sum::<f64>() / ms.len() as f64;
            println!("T {world} {} frames, ms: mean {mean:.3} 99% {:.3} 99.9% {:.3} max {:.1}, work: 99% {} 99.9% {} max {}, over 5 ms {}, flown {flown:016x}", ms.len(), ms[at(0.99)], ms[at(0.999)], ms[at(1.0)], work[at(0.99)], work[at(0.999)], work[at(1.0)], ms.iter().filter(|m| **m > 5.0).count());
            // a plane that looks for a way off its launcher asks the most, once
            if work[at(0.99)] > 150_000 || work[at(0.999)] > 350_000 || work[at(1.0)] > 900_000 {
                wrong.push(world.to_string());
            }
        }
        voxel::leave();
        places::leave();
        places::work::ALL.set(false);
        assert!(wrong.is_empty(), "too much work on {wrong:?}");
    }

    /// Real places: bots start on free ground, keep out of the rock and don't
    /// get stuck in it.
    #[test]
    fn real_places_are_fair_ground() {
        let _g = lock();
        for world in places::WORLDS {
            if std::env::var("PL_ONLY").is_ok_and(|o| o != world) {
                continue;
            }
            let all = [(3, 5), (2, 6), (1, 5), (3, 9), (0, 5), (2, 12)];
            let mut a = Arena::new(Land::new(world), &all, 5);
            let mut was: Vec<Option<Vec3>> = vec![None; all.len()];
            let (mut inside, mut through, mut low, mut under) = (0, 0, 0u32, 0u32);
            for _ in 0..(100.0 / 0.016) as usize {
                a.step(0.016);
                for (b, was) in a.host.bots.iter().zip(&mut was) {
                    let p = b.d.pos;
                    let up = b.d.crash_t <= 0.0 && b.placed;
                    if up {
                        inside += solid::is_solid(p + Vec3::Y * 0.05) as u32;
                        if let Some(q) = was.filter(|q| q.distance(p) < 3.0) {
                            // the line the flight model checks, or a ceiling just above counts
                            let lift = Vec3::Y * 0.05;
                            through += solid::stop_at(q + lift, p + lift).is_some() as u32;
                        }
                        low += (p.y - a.land.terr.under(p) < 15.0) as u32;
                        under += (a.land.terr.height(p.x, p.z) > p.y + 1.0) as u32;
                    }
                    *was = up.then_some(p);
                }
            }
            let min = 1.7 * all.len() as f32;
            let stuck = a.host.bots.iter().map(|b| b.tally.stuck).fold(0.0, f32::max);
            let own = a.kills.iter().filter(|k| k.2 == 0).count();
            println!("T {world}: {} kills, {own} own crashes, {} shots, stuck {stuck:.1} s, frames inside {inside}, through {through}, low {low}, under a roof {under}, {:.0} us/frame worst {:.0}", a.kills.len(), a.shots.len(), a.host_s / a.frames as f64 * 1e6, a.worst * 1e6);
            assert!(inside == 0 && through == 0, "{world}: {inside} frames in the rock, {through} times through it");
            assert!(stuck < 10.0 && (own as f32) < 1.5 * min && a.shots.len() > 100, "{world}: stuck {stuck:.0} s, {own} crashes, {} shots", a.shots.len());
        }
        places::leave();
    }
}
