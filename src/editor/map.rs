//! What a custom map is made of. Everything is a whole number, so that a map
//! is the same, to the last bit, in every version of the game: its hash names
//! the records flown on it.
use super::generate::{self, Spec};
use super::kit;
use crate::net::proto::clean_text;

/// ground cells of 4 m along a side, by `Map::size`
pub const SIDES: [usize; 3] = [128, 256, 512];
pub const SIZE_NAMES: [&str; 3] = ["SMALL  512 m", "MEDIUM  1 km", "LARGE  2 km"];
/// heights are kept in sixteenths of a metre
pub const UNIT: f32 = 1.0 / 16.0;
/// lowest and highest ground, metres
pub const LOW: f32 = -120.0;
pub const HIGH: f32 = 700.0;

pub const MAX_OBJECTS: usize = 2500;
pub const MAX_PLANTS: usize = 1200;
/// triangles of all objects together
pub const MAX_TRIS: usize = 220_000;
pub const MAX_GATES: usize = 64;
/// gates of all laps together (`Drone::prev`)
pub const MAX_CROSSINGS: usize = 128;
pub const MAX_SPAWNS: usize = 16;
/// as many as a Kamikaze room has
pub const MAX_TARGETS: usize = 30;
pub const MAX_ROUTE: usize = 32;
pub const MAX_NAME: usize = 24;
pub const MAX_ABOUT: usize = 160;
pub const MAX_EXTRA: usize = 16;

/// Ground materials, as painted.
pub const GRASS: u8 = 0;
pub const GRAVEL: u8 = 1;
pub const ASPHALT: u8 = 2;
pub const SAND: u8 = 3;
pub const DIRT: u8 = 4;
pub const ROCK: u8 = 5;
pub const SNOW: u8 = 6;
pub const PAINTS: [&str; 7] = ["GRASS", "GRAVEL", "ASPHALT", "SAND", "DIRT", "ROCK", "SNOW"];

/// shapes a gate can have (`Gate::shape`) and their names
pub const GATES: [(u8, &str); 5] = [(0, "SQUARE"), (3, "TOWER"), (4, "LARGE"), (5, "FINISH"), (6, "TRIANGLE")];

/// Something that stands on the map.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Obj {
    /// a row of `kit::KINDS`, by its number there
    pub kind: u8,
    /// centimetres from the middle of the map; `y` from the ground, or from
    /// sea level if it does not stand on it
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub ground: bool,
    /// tenths of a degree
    pub yaw: u16,
    /// width, height, depth in decimetres
    pub size: [u16; 3],
    pub style: u8,
    pub color: u8,
    /// floors, spans, posts: whatever this kind counts
    pub n: u8,
}

/// Where something is and which way it looks: gates, the pad, spawn points.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Spot {
    pub x: i32,
    /// centimetres above the ground
    pub y: i32,
    pub z: i32,
    pub yaw: u16,
    /// of a gate its shape, of a Kamikaze target the radius of its round (m)
    pub kind: u8,
}

pub const NO: u8 = 255;

/// The rules of a custom game.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rules {
    /// number of a row of `custom::MODES`
    pub mode: u8,
    pub laps: u8,
    /// seconds, 0 for none
    pub limit: u16,
    pub kills: u8,
    pub bots: u8,
    pub level: u8,
    /// one bit per aircraft and per gun; 0 for all of them
    pub aircraft: u32,
    pub guns: u8,
    /// presets, or `NO` for what the player has set
    pub wind: u8,
    pub tod: u8,
    pub boom: u8,
    /// gold, silver and bronze in tenths of a second, 0 for none
    pub times: [u16; 3],
    /// settings of modes that need more: (which, value)
    pub extra: Vec<(u8, i32)>,
}

impl Default for Rules {
    fn default() -> Rules {
        Rules { mode: 0, laps: 1, limit: 0, kills: 15, bots: 3, level: 1, aircraft: 0, guns: 0, wind: NO, tod: NO, boom: NO, times: [0; 3], extra: Vec::new() }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Map {
    pub name: String,
    pub author: String,
    pub about: String,
    pub size: u8,
    pub spec: Spec,
    /// (n + 1)² heights every 4 m
    pub h: Vec<i16>,
    /// (2n + 1)² materials every 2 m
    pub paint: Vec<u8>,
    /// water level in the unit of the heights
    pub water: Option<i16>,
    pub objects: Vec<Obj>,
    pub pad: Option<Spot>,
    pub gates: Vec<Spot>,
    pub spawns: Vec<Spot>,
    pub targets: Vec<Spot>,
    pub route: Vec<Spot>,
    pub rules: Rules,
    /// small preview, `picture::W` x `picture::H` RGB; empty without one
    pub picture: Vec<u8>,
}

impl Map {
    pub fn new(size: u8, spec: Spec) -> Map {
        let base = generate::base(size, spec);
        let mut m = Map {
            name: "NEW MAP".into(),
            author: String::new(),
            about: String::new(),
            size,
            spec,
            h: base.h.clone(),
            paint: base.paint.clone(),
            water: spec.water(),
            objects: Vec::new(),
            pad: None,
            gates: Vec::new(),
            spawns: Vec::new(),
            targets: Vec::new(),
            route: Vec::new(),
            rules: Rules::default(),
            picture: Vec::new(),
        };
        m.objects = generate::plants(&m);
        m.rules.tod = 2;
        m.rules.wind = 1;
        m
    }

    /// ground cells along a side
    pub fn n(&self) -> usize {
        SIDES[self.size as usize]
    }

    /// Half the side in metres.
    pub fn half(&self) -> f32 {
        self.n() as f32 * 2.0
    }

    /// Ground height in metres, by the very triangles that are drawn.
    pub fn ground(&self, x: f32, z: f32) -> f32 {
        let n = self.n();
        let half = self.half();
        let u = ((x + half) * 0.25).clamp(0.0, n as f32 - 1e-3);
        let v = ((z + half) * 0.25).clamp(0.0, n as f32 - 1e-3);
        let (i, j) = (u as usize, v as usize);
        let (fu, fv) = (u - i as f32, v - j as f32);
        let at = |i: usize, j: usize| self.h[j * (n + 1) + i] as f32;
        let (b, c) = (at(i + 1, j), at(i, j + 1));
        UNIT * if fu + fv <= 1.0 {
            let a = at(i, j);
            a + (b - a) * fu + (c - a) * fv
        } else {
            let d = at(i + 1, j + 1);
            d + (c - d) * (1.0 - fu) + (b - d) * (1.0 - fv)
        }
    }

    pub fn paint_at(&self, x: f32, z: f32) -> u8 {
        let w = 2 * self.n() + 1;
        let g = |v: f32| ((v + self.half()) * 0.5 + 0.5).clamp(0.0, w as f32 - 1.0) as usize;
        self.paint[g(z) * w + g(x)]
    }

    pub fn water_level(&self) -> Option<f32> {
        self.water.map(|w| w as f32 * UNIT)
    }

    pub fn plants(&self) -> usize {
        self.objects.iter().filter(|o| kit::is_plant(o.kind)).count()
    }

    /// Every number into its range, everything unknown out. Returns how many
    /// objects this game does not know. Changes nothing in a map of its own.
    pub fn tidy(&mut self) -> usize {
        self.name = clean_text(&self.name, MAX_NAME);
        self.author = clean_text(&self.author, crate::net::proto::MAX_NAME);
        self.about = clean_text(&self.about, MAX_ABOUT);
        if self.name.is_empty() {
            self.name = "UNNAMED".into();
        }
        let (lo, hi) = ((LOW / UNIT) as i16, (HIGH / UNIT) as i16);
        self.h.iter_mut().for_each(|h| *h = (*h).clamp(lo, hi));
        self.paint.iter_mut().for_each(|p| *p = (*p).min(PAINTS.len() as u8 - 1));
        self.water = self.water.map(|w| w.clamp(lo, hi));
        let before = self.objects.len();
        self.objects.retain(|o| kit::kind(o.kind).is_some());
        let unknown = before - self.objects.len();
        let edge = (self.half() * 100.0) as i32;
        let mut plants = 0;
        self.objects.retain_mut(|o| {
            let k = kit::kind(o.kind).unwrap();
            plants += kit::is_plant(o.kind) as usize;
            o.x = o.x.clamp(-edge, edge);
            o.z = o.z.clamp(-edge, edge);
            o.y = o.y.clamp(-20_000, 80_000);
            o.yaw %= 3600;
            for i in 0..3 {
                o.size[i] = o.size[i].clamp(k.min[i], k.max[i]);
            }
            o.style = o.style.min(k.styles.len().max(1) as u8 - 1);
            o.color = o.color.min(kit::COLORS.len() as u8 - 1);
            o.n = o.n.clamp(k.count.1, k.count.2);
            !kit::is_plant(o.kind) || plants <= MAX_PLANTS
        });
        self.objects.truncate(MAX_OBJECTS);
        let spot = |s: &mut Spot| {
            s.x = s.x.clamp(-edge + 500, edge - 500);
            s.z = s.z.clamp(-edge + 500, edge - 500);
            s.y = s.y.clamp(0, 20_000);
            s.yaw %= 3600;
        };
        for (list, max) in [(&mut self.gates, MAX_GATES), (&mut self.spawns, MAX_SPAWNS), (&mut self.targets, MAX_TARGETS), (&mut self.route, MAX_ROUTE)] {
            list.truncate(max);
            list.iter_mut().for_each(spot);
        }
        self.pad.iter_mut().for_each(spot);
        for g in &mut self.gates {
            if !GATES.iter().any(|s| s.0 == g.kind) {
                g.kind = 0;
            }
        }
        self.targets.iter_mut().for_each(|t| t.kind = t.kind.clamp(6, 60));
        let r = &mut self.rules;
        r.laps = r.laps.clamp(1, max_laps(self.gates.len()));
        r.limit = r.limit.min(3600);
        r.kills = r.kills.clamp(1, 50);
        r.bots = r.bots.clamp(1, 7);
        r.level = r.level.min(crate::net::proto::MIXED);
        r.aircraft &= (1 << crate::DRONE_SPECS.len()) - 1;
        r.guns &= (1 << crate::net::proto::GUNS.len()) - 1;
        r.wind = if (r.wind as usize) < crate::WIND_PRESET_NAMES.len() { r.wind } else { NO };
        r.tod = if (r.tod as usize) < crate::TIME_OF_DAY_NAMES.len() { r.tod } else { NO };
        r.boom = if (r.boom as usize) < crate::boom::KINDS { r.boom } else { NO };
        r.extra.truncate(MAX_EXTRA);
        if self.picture.len() != super::picture::BYTES {
            self.picture.clear();
        }
        unknown
    }

    /// The place aircraft start from: the pad, or a spot before the first
    /// gate, or the most level ground near the middle. With its direction, in
    /// radians as `Drone::yaw` has them.
    pub fn start(&self) -> (f32, f32, f32) {
        if let Some(p) = self.pad {
            return (p.x as f32 * 0.01, p.z as f32 * 0.01, radians(p.yaw));
        }
        if let Some(g) = self.gates.first() {
            let yaw = radians(g.yaw);
            let edge = self.half() - 6.0;
            // gates look along (sin, cos), aircraft against it
            let at = |v: i32, d: f32| (v as f32 * 0.01 - d * 14.0).clamp(-edge, edge);
            return (at(g.x, yaw.sin()), at(g.z, yaw.cos()), yaw + std::f32::consts::PI);
        }
        let dry = self.water_level().map_or(f32::MIN, |w| w + 0.8);
        let mut best = (f32::MAX, 0.0, 0.0);
        let r = (self.half() * 0.6) as i32 / 12;
        for j in -r..=r {
            for i in -r..=r {
                let (x, z) = (i as f32 * 12.0, j as f32 * 12.0);
                let g = self.ground(x, z);
                let rough = [(4.0, 0.0), (-4.0, 0.0), (0.0, 4.0), (0.0, -4.0)].iter().map(|d| (self.ground(x + d.0, z + d.1) - g).abs()).fold(0.0, f32::max);
                let near = self.objects.iter().any(|o| {
                    let d = (o.x as f32 * 0.01 - x).hypot(o.z as f32 * 0.01 - z);
                    d < 6.0 + 0.05 * (o.size[0] as f32).hypot(o.size[2] as f32)
                });
                let cost = rough * 6.0 + x.hypot(z) * 0.03 + if g < dry { 1e6 } else { 0.0 } + if near { 60.0 } else { 0.0 };
                if cost < best.0 {
                    best = (cost, x, z);
                }
            }
        }
        (best.1, best.2, 0.0)
    }
}

pub fn max_laps(gates: usize) -> u8 {
    (MAX_CROSSINGS / gates.max(1)).clamp(1, 20) as u8
}

pub fn radians(yaw: u16) -> f32 {
    (yaw as f32 * 0.1).to_radians()
}

pub fn tenths(yaw: f32) -> u16 {
    ((yaw.to_degrees() * 10.0).round() as i32).rem_euclid(3600) as u16
}
