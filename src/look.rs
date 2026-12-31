//! The modern look: scanned materials with normals and roughness, a picture
//! of the sun's shadows, the open sky worked out for every corner, plants cut
//! out of scans. Shared by all maps that are made this way; the materials are
//! in assets/look/ (sources: docs/LOOK.md).
use crate::phase::phase;
use super::*;
use ::core::future::Future;
use std::sync::Arc;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;

#[cfg(test)]
pub mod check;
pub mod desert;
pub mod house;
pub mod harbor;
pub mod kit;
pub mod live;
pub mod parts;
pub mod shade;
pub mod sport;
pub mod town;
pub mod village;
pub mod winter;
pub mod cement;
pub mod shell;
pub mod iron;
pub mod lotus;
pub mod ranch;
pub mod dock;
pub mod fjord;
pub mod mine;

use kit::{Kit, Mat, MATS};
#[cfg(not(target_arch = "wasm32"))]
use shade::Sky;

/// What a map hands over to be drawn.
pub struct Scene {
    pub kit: Kit,
    pub ground: Ground,
    /// where shadows of the sun are sharp: low and high corner
    pub sharp: (Vec3, Vec3),
    /// name of its files in data/places
    pub light: &'static str,
    pub style: &'static Style,
    /// what grows on a square of ground (low corner, side); made when one comes close
    pub grass: Option<Grow>,
}

pub type Grow = Box<dyn Fn(&mut Kit, &Ground, Vec2, f32) + Send + Sync>;

/// What a map is made of.
#[derive(PartialEq)]
pub struct Style {
    /// the material under all others, and the second ones by `GRASS`, `GRAVEL`,
    /// `ASPHALT` and `CLIFF`: name of the picture, how many times a metre it
    /// repeats, mean brightness
    pub dirt: (&'static str, f32, f32),
    pub pairs: [(&'static str, f32, f32); 4],
    /// the sheet of plants
    pub plants: &'static str,
    /// other pictures for some materials
    pub swap: &'static [(Mat, Drawn)],
    /// what is built with; of the others nothing is loaded
    pub mats: &'static [Mat],
    /// clearer air and fuller colours by day with the light of light.rs
    pub noon: bool,
    /// anybody paints its ground: much of one material may lie side by side
    pub painted: bool,
    /// slopes of straw, thorny scrub and bare earth, not meadows
    pub dry: bool,
    /// close by meadows are drawn blade by blade
    pub blades: bool,
    /// everything open to the sky lies under snow
    pub snow: bool,
    /// nobody mows its meadows: straw, clumps and bare spots by turns
    pub wild: bool,
    /// (dry) hills of grass gone to straw, bushes only here and there
    pub gold: bool,
    /// lanterns that are lit from dusk to dawn, see `Lamps`
    pub lamps: bool,
    /// puddles are shallow and muddy, straw stands short and close, no big
    /// stones lie about
    pub mud: bool,
    /// bare rock down to the sea, no washed stones along it
    pub rocky: bool,
    /// low clouds on the walls (light/mist.glsl)
    pub misty: bool,
}

/// Stone, dirt and meadows, leaf trees.
pub const YARD: Style = Style {
    dirt: ("dirt", 0.40, 0.0853),
    pairs: [("grass", 0.45, 0.193), ("gravel", 0.62, 0.0584), ("asphalt", 0.40, 0.206), ("rock", 0.0, 0.150)],
    plants: "plants",
    swap: &[],
    mats: &[Mat::Concrete, Mat::Sheet, Mat::Metal, Mat::Rubber, Mat::Glass, Mat::Gravel, Mat::Rock, Mat::Props, Mat::Plants],
    noon: true,
    painted: false,
    dry: false,
    blades: false,
    snow: false,
    wild: false,
    lamps: false,
    mud: false,
    gold: false,
    rocky: false,
    misty: false,
};
/// The same with firs.
pub const ALPS: Style = Style {
    plants: "plants_alp",
    mats: &[Mat::Concrete, Mat::Metal, Mat::Rubber, Mat::Glass, Mat::Rock, Mat::Props, Mat::Plants, Mat::Stone, Mat::Wood, Mat::Plank, Mat::Shingle, Mat::Plaster],
    noon: true,
    ..YARD
};

/// Everything there is, for maps made with the editor.
pub const ALL: Style = Style {
    mats: &[Mat::Concrete, Mat::Sheet, Mat::Metal, Mat::Rubber, Mat::Glass, Mat::Gravel, Mat::Rock, Mat::Props, Mat::Plants, Mat::Stone, Mat::Wood, Mat::Plank, Mat::Shingle, Mat::Plaster, Mat::Brick],
    swap: &[STUCCO],
    painted: true,
    blades: true,
    ..ALPS
};

/// The same in a desert.
pub const ALL_DRY: Style = Style { dry: true, ..ALL };

/// Plaster that aged: spots, stains, mended places, crumbled at the foot.
const STUCCO: (Mat, Drawn) = (Mat::Plaster, ("SOLID;RAIN 3.0;STUCCO;WEAR 2.0", "stucco_c", "stucco_n", [0.38, 0.586, 0.45, 0.72, 0.85, 0.55, 0.4, 1.5]));

/// Farms and sports grounds: tiles, plaster and boards, ribbed sheets.
pub const VALLEY: Style = Style {
    plants: "plants_alp",
    mats: &[Mat::Concrete, Mat::Sheet, Mat::Metal, Mat::Rubber, Mat::Glass, Mat::Props, Mat::Plants, Mat::Rock, Mat::Wood, Mat::Plank, Mat::Shingle, Mat::Plaster],
    swap: &[STUCCO],
    blades: true,
    ..YARD
};

/// Towns by a warm sea: plaster, clay tiles, walls of field stone.
pub const HARBOR: Style = Style {
    plants: "plants_alp",
    swap: &[
        (Mat::Shingle, ("SOLID;MOSS;WEAR 11.0", "tiles_c", "tiles_n", [0.40, 0.31, 0.0, 1.0, 0.0, 1.8, 0.4, 0.8])),
        STUCCO,
    ],
    dry: true,
    mats: &[Mat::Concrete, Mat::Sheet, Mat::Metal, Mat::Rubber, Mat::Glass, Mat::Gravel, Mat::Props, Mat::Plants, Mat::Rock, Mat::Stone, Mat::Wood, Mat::Plank, Mat::Shingle, Mat::Plaster],
    ..YARD
};

/// Deserts: sand and stony ground, sandstone, walls of mud.
pub const SANDS: Style = Style {
    dirt: ("grit", 0.40, 0.1907),
    pairs: [("sand", 0.46, 0.126), ("sand", 0.46, 0.126), ("sand", 0.46, 0.126), ("rock", 0.0, 0.150)],
    plants: "plants_alp",
    swap: &[
        (Mat::Concrete, ("SOLID;RAIN 5.0;WEAR 1.0", "mud_c", "mud_n", [0.50, 0.588, 0.40, 0.80, 0.9, 0.55, 0.5, 1.0])),
        // cloth
        (Mat::Rubber, ("SOLID", "sand_c", "sand_n", [1.3, 0.35, 0.0, 1.0, 0.0, 0.10, 0.3, 0.0])),
        (Mat::Stone, ("SOLID;VARY;WEAR 1.0", "blocks_c", "blocks_n", [0.30, 0.587, 0.6, 0.72, 0.9, 1.6, 0.4, 1.0])),
        (Mat::Plaster, ("SOLID;RAIN 3.0;STUCCO;WEAR 2.0", "mud_c", "mud_n", [0.63, 0.588, 0.45, 0.72, 0.9, 0.7, 0.4, 1.5])),
    ],
    mats: &[Mat::Concrete, Mat::Metal, Mat::Rubber, Mat::Rock, Mat::Props, Mat::Plants, Mat::Stone, Mat::Wood, Mat::Plank, Mat::Plaster],
    ..YARD
};

/// Works gone to ruin: brick, stone, rusty steel, cinders and weeds.
pub const WORKS: Style = Style {
    mats: &[Mat::Concrete, Mat::Sheet, Mat::Metal, Mat::Rubber, Mat::Glass, Mat::Gravel, Mat::Rock, Mat::Props, Mat::Plants, Mat::Stone, Mat::Wood, Mat::Plank, Mat::Plaster, Mat::Brick],
    plants: "plants_alp",
    swap: &[
        STUCCO,
        // roofs rust in runs, moss sits where water stays
        (Mat::Sheet, ("SOLID;RUSTY;WEAR 2.0", "sheet_c", "sheet_n", [0.42, 0.667, 0.7, 0.355, 0.12, 1.0, 0.4, 0.45])),
        // (large vessels, seen from far)
        (Mat::Metal, ("SOLID;METAL;VARY", "metal_c", "metal_n", [0.7, 0.37, 0.0, 1.0, 0.0, 0.8, 1.2, 0.0])),
    ],
    blades: true,
    wild: true,
    ..YARD
};

/// Works in a dry country, in use: pale with dust, sheets sun-bleached.
pub const KILNS: Style = Style {
    mats: &[Mat::Concrete, Mat::Sheet, Mat::Metal, Mat::Rubber, Mat::Glass, Mat::Gravel, Mat::Rock, Mat::Props, Mat::Plants, Mat::Plank],
    pairs: [("straw", 0.46, 0.2777), ("gravel", 0.62, 0.0584), ("asphalt", 0.40, 0.206), ("rock", 0.0, 0.150)],
    plants: "plants_alp",
    swap: &[(Mat::Metal, ("SOLID;METAL;VARY", "metal_c", "metal_n", [0.7, 0.37, 0.0, 1.0, 0.35, 0.8, 1.2, 0.0]))],
    dry: true,
    gold: true,
    blades: true,
    ..YARD
};

/// Concrete left to the weather: stained, mossy, with blocks and rusty bars.
pub const SHELLS: Style = Style {
    mats: &[Mat::Concrete, Mat::Sheet, Mat::Metal, Mat::Rubber, Mat::Glass, Mat::Gravel, Mat::Rock, Mat::Props, Mat::Plants, Mat::Wood, Mat::Plank, Mat::Plaster, Mat::Brick],
    swap: &[
        STUCCO,
        // (no dust on what lies open: it rains there)
        (Mat::Concrete, ("SOLID;WEAR 1.6", "concrete_c", "concrete_n", [0.33, 0.60, 0.8, 0.86, 0.2, 0.9, 0.6, 1.3])),
        (Mat::Metal, ("SOLID;METAL;VARY", "metal_c", "metal_n", [0.7, 0.37, 0.0, 1.0, 0.0, 0.8, 1.2, 0.0])),
    ],
    ..WORKS
};

/// A mine given up: red with dust, sheets gone to rust.
pub const LODES: Style = Style {
    swap: &[
        STUCCO,
        (Mat::Sheet, ("SOLID;RUSTY;WEAR 2.0", "sheet_c", "sheet_n", [0.42, 0.667, 0.7, 0.355, 0.12, 1.0, 0.4, 0.45])),
        (Mat::Concrete, ("SOLID;WEAR 1.6", "concrete_c", "concrete_n", [0.33, 0.60, 0.8, 0.86, 0.35, 0.9, 0.6, 1.3])),
        (Mat::Metal, ("SOLID;METAL;VARY", "metal_c", "metal_n", [0.7, 0.37, 0.0, 1.0, 0.1, 0.8, 1.2, 0.0])),
    ],
    ..SHELLS
};

/// A town in a green country: plaster under grey tiles, cut stone, slabs in
/// the streets.
pub const KARSTS: Style = Style {
    pairs: [("grass", 0.45, 0.193), ("gravel", 0.62, 0.0584), ("blocks", 0.42, 0.318), ("rock", 0.0, 0.150)],
    plants: "plants_alp",
    swap: &[
        STUCCO,
        (Mat::Shingle, ("SOLID;MOSS;WEAR 11.0", "slate_c", "tiles_n", [0.40, 0.50, 0.0, 1.0, 0.0, 1.8, 0.4, 0.8])),
        (Mat::Stone, ("SOLID;VARY;WEAR 1.0", "blocks_c", "blocks_n", [0.42, 0.587, 0.6, 0.72, 0.35, 1.6, 0.4, 1.0])),
        // cloth
        (Mat::Rubber, ("SOLID;LANTERN", "sand_c", "sand_n", [1.3, 0.35, 0.0, 1.0, 0.0, 0.10, 0.3, 0.0])),
    ],
    lamps: true,
    mats: &[Mat::Metal, Mat::Rubber, Mat::Rock, Mat::Props, Mat::Plants, Mat::Stone, Mat::Wood, Mat::Plank, Mat::Shingle, Mat::Plaster],
    blades: true,
    wild: true,
    ..YARD
};

/// A ranch in dry grass: grey boards, tin, hay (it stands in for shingles).
pub const RANCHES: Style = Style {
    // (dried earth, no pebbles)
    dirt: ("mud", 0.40, 0.350),
    mud: true,
    pairs: [("straw", 0.46, 0.2777), ("gravel", 0.62, 0.0584), ("asphalt", 0.40, 0.206), ("rock", 0.0, 0.150)],
    plants: "plants_alp",
    swap: &[
        STUCCO,
        (Mat::Shingle, ("SOLID;VARY", "straw_c", "straw_n", [0.46, 0.2777, 0.0, 1.0, 0.0, 1.6, 0.3, 0.0])),
        (Mat::Metal, ("SOLID;METAL;VARY", "metal_c", "metal_n", [0.7, 0.37, 0.0, 1.0, 0.25, 0.8, 1.2, 0.0])),
        (Mat::Rubber, ("SOLID;LANTERN", "sand_c", "sand_n", [1.3, 0.35, 0.0, 1.0, 0.0, 0.10, 0.3, 0.0])),
    ],
    lamps: true,
    mats: &[Mat::Concrete, Mat::Sheet, Mat::Metal, Mat::Rubber, Mat::Glass, Mat::Rock, Mat::Props, Mat::Plants, Mat::Stone, Mat::Wood, Mat::Plank, Mat::Shingle, Mat::Plaster],
    dry: true,
    gold: true,
    blades: true,
    ..YARD
};

/// A shipyard: rusty sheets, wet concrete, painted steel, work lights.
pub const DOCKS: Style = Style {
    painted: true,
    pairs: [YARD.pairs[0], YARD.pairs[1], ("concrete", 0.3333, 0.358), YARD.pairs[3]],
    swap: &[
        STUCCO,
        (Mat::Sheet, ("SOLID;RUSTY;WEAR 2.0", "sheet_c", "sheet_n", [0.42, 0.667, 0.7, 0.355, 0.12, 1.0, 0.4, 0.45])),
        (Mat::Concrete, ("SOLID;DOCK_WALL;WEAR 1.6", "concrete_c", "concrete_n", [0.33, 0.60, 0.8, 0.86, 0.16, 0.9, 0.6, 1.3])),
        (Mat::Metal, ("SOLID;METAL;VARY;DOCK_STEEL", "metal_c", "metal_n", [0.50, 0.37, 0.0, 1.0, 0.1, 0.8, 1.2, 0.0])),
        (Mat::Rubber, ("SOLID;LANTERN", "sand_c", "sand_n", [1.3, 0.35, 0.0, 1.0, 0.0, 0.10, 0.3, 0.0])),
    ],
    lamps: true,
    ..WORKS
};

/// A fjord: rock, moss and turf, painted boards, slate; water that falls.
pub const FJORDS: Style = Style {
    dirt: ("rock", 0.21, 0.150),
    rocky: true,
    misty: true,
    plants: "plants_alp",
    swap: &[
        // boards rain keeps clean of dust
        (Mat::Wood, ("SOLID;MOSS;WEAR 0.0", "wood_c", "wood_n", [0.52, 0.588, 0.6, 0.66, 0.12, 1.6, 0.4, 0.0])),
        (Mat::Plank, ("SOLID;TURN;MOSS;WEAR 0.0", "wood_c", "wood_n", [0.52, 0.588, 0.4, 0.70, 0.12, 1.6, 0.4, 0.0])),
        (Mat::Stone, ("SOLID;VARY;MOSS;WEAR 1.0", "blocks_c", "blocks_n", [0.30, 0.587, 0.6, 0.72, 0.10, 0.9, 0.4, 0.8])),
        // wet concrete, moss in its corners (the same shader as Stone: a driver makes it once)
        (Mat::Concrete, ("SOLID;VARY;MOSS;WEAR 1.0", "concrete_c", "concrete_n", [0.33, 0.60, 0.8, 0.86, 0.10, 1.0, 0.6, 1.5])),
        (Mat::Shingle, ("SOLID;MOSS;WEAR 11.0", "slate_c", "tiles_n", [0.40, 0.50, 0.0, 1.0, 0.0, 1.8, 0.4, 0.8])),
        (Mat::Sheet, ("SOLID;RUSTY;WEAR 2.0", "sheet_c", "sheet_n", [0.42, 0.667, 0.7, 0.355, 0.12, 1.0, 0.4, 0.45])),
        (Mat::Metal, ("SOLID;METAL;VARY", "metal_c", "metal_n", [0.7, 0.37, 0.0, 1.0, 0.25, 0.8, 1.2, 0.0])),
        (Mat::Rubber, ("SOLID;LANTERN", "sand_c", "sand_n", [1.3, 0.35, 0.0, 1.0, 0.0, 0.10, 0.3, 0.0])),
        // turf on roofs
        (Mat::Gravel, ("SOLID;VARY", "grass_c", "grass_n", [0.45, 0.44, 0.0, 1.0, 0.0, 1.6, 0.4, 0.0])),
        (Mat::Rock, ("SOLID;CRAGGY", "rock_c", "rock_n", [0.23, 0.384, 0.0, 1.0, 0.0, 1.5, 0.5, 0.0])),
        (Mat::Brick, ("SOLID;FALLS", "snow_c", "snow_n", [0.45, 0.8, 0.0, 1.0, 0.0, 0.5, 0.6, 0.0])),
    ],
    lamps: true,
    mats: &[Mat::Concrete, Mat::Sheet, Mat::Metal, Mat::Rubber, Mat::Glass, Mat::Gravel, Mat::Rock, Mat::Props, Mat::Plants, Mat::Stone, Mat::Wood, Mat::Plank, Mat::Shingle, Mat::Plaster, Mat::Brick],
    blades: true,
    ..YARD
};

/// Deep winter: snow over all that lies open, ice, cleared roads.
pub const SNOWS: Style = Style {
    dirt: ("snow", 0.45, 0.6476),
    pairs: [("groom", 0.20, 0.6166), ("crust", 0.42, 0.6047), ("asphalt", 0.40, 0.206), ("rock", 0.0, 0.150)],
    plants: "plants_alp",
    swap: &[
        STUCCO,
        // snow and ice on what is built
        (Mat::Shingle, ("SOLID;THAWED", "shingle_c", "shingle_n", [0.42, 0.44, 0.0, 1.0, 0.0, 1.8, 0.4, 0.0])),
        (Mat::Gravel, ("SOLID;PURE", "snow_c", "snow_n", [0.38, 0.80, 0.0, 1.0, 0.0, 2.4, 0.3, 0.0])),
    ],
    mats: &[Mat::Concrete, Mat::Sheet, Mat::Metal, Mat::Rubber, Mat::Glass, Mat::Gravel, Mat::Rock, Mat::Props, Mat::Plants, Mat::Stone, Mat::Wood, Mat::Plank, Mat::Shingle, Mat::Plaster, Mat::Brick],
    snow: true,
    ..YARD
};

/// First column and row, how many cells, and the heights of all corners.
pub struct Lid {
    pub from: (usize, usize),
    pub size: (usize, usize),
    pub h: Vec<f32>,
}

impl Lid {
    pub fn corner(&self, g: &Ground, i: usize, j: usize) -> Vec3 {
        Vec3::new(g.lo.x + (self.from.0 + i) as f32 * g.cell, self.h[j * (self.size.0 + 1) + i], g.lo.y + (self.from.1 + j) as f32 * g.cell)
    }

    pub fn tris(&self, g: &Ground) -> Vec<[Vec3; 3]> {
        (0..self.size.0 * self.size.1).flat_map(|k| {
            let (i, j) = (k % self.size.0, k / self.size.0);
            let c = |a: usize, b: usize| self.corner(g, i + a, j + b);
            [[c(0, 0), c(0, 1), c(1, 0)], [c(1, 0), c(0, 1), c(1, 1)]]
        }).collect()
    }

    pub fn at(&self, g: &Ground, x: f32, z: f32) -> Option<f32> {
        let (u, w) = ((x - g.lo.x) / g.cell - self.from.0 as f32, (z - g.lo.y) / g.cell - self.from.1 as f32);
        (u >= 0.0 && w >= 0.0 && u <= self.size.0 as f32 && w <= self.size.1 as f32).then(|| {
            let (i, j) = ((u as usize).min(self.size.0 - 1), (w as usize).min(self.size.1 - 1));
            let c = |a: usize, b: usize| self.corner(g, i + a, j + b).y;
            let (u, w) = (u - i as f32, w - j as f32);
            (c(0, 0) * (1.0 - u) + c(1, 0) * u) * (1.0 - w) + (c(0, 1) * (1.0 - u) + c(1, 1) * u) * w
        })
    }
}

/// A square of ground, and the coarser one around it.
pub struct Ground {
    /// low corner, how many cells along a side and their size
    pub lo: Vec2,
    pub n: usize,
    pub cell: f32,
    pub h: Vec<f32>,
    /// for every corner of it: the second material (see `PAIRS`) and its share, and how wet it is
    pub kind: Vec<(u8, u8, u8)>,
    /// picture of the colours, as many dots along a side
    pub air: Vec<u8>,
    pub air_n: usize,
    pub under: Option<Box<Ground>>,
    /// ground above something dug under it
    pub lids: Vec<Lid>,
    /// the land outside the map
    pub wide: Vec<(Vec<Vertex>, Vec<[u32; 3]>)>,
    pub wide_air: (usize, Vec<u8>),
}

/// The second materials over dirt.
pub const GRASS: u8 = 0;
pub const GRAVEL: u8 = 1;
pub const ASPHALT: u8 = 2;
pub const CLIFF: u8 = 3;
impl Ground {
    /// The finest square with this place in it.
    pub fn of(&self, x: f32, z: f32) -> &Ground {
        let l = self.n as f32 * self.cell;
        match &self.under {
            Some(u) if x < self.lo.x || z < self.lo.y || x > self.lo.x + l || z > self.lo.y + l => u.of(x, z),
            _ => self,
        }
    }

    /// All squares, the finest first.
    pub fn all(&self) -> Vec<&Ground> {
        std::iter::once(self).chain(self.under.iter().flat_map(|u| u.all())).collect()
    }

    /// The corner before this place, as a number and as column and row.
    pub fn index(&self, x: f32, z: f32) -> (usize, usize, usize) {
        let f = |v: f32| ((v / self.cell).max(0.0) as usize).min(self.n - 1);
        let (i, j) = (f(x - self.lo.x), f(z - self.lo.y));
        (j * (self.n + 1) + i, i, j)
    }

    /// The colour from the air, 0..255.
    pub fn colour(&self, x: f32, z: f32) -> [f32; 3] {
        let g = self.of(x, z);
        let k = g.air_n as f32 / (g.n as f32 * g.cell);
        let f = |v: f32| ((v * k).max(0.0) as usize).min(g.air_n - 1);
        let a = (f(z - g.lo.y) * g.air_n + f(x - g.lo.x)) * 4;
        [0, 1, 2].map(|c| g.air[a + c] as f32)
    }

    pub fn at(&self, x: f32, z: f32) -> f32 {
        let g = self.of(x, z);
        if !std::ptr::eq(g, self) {
            return g.at(x, z);
        }
        let (u, w) = (((x - self.lo.x) / self.cell).clamp(0.0, self.n as f32 - 0.001), ((z - self.lo.y) / self.cell).clamp(0.0, self.n as f32 - 0.001));
        let (i, j) = (u as usize, w as usize);
        let (u, w) = (u - i as f32, w - j as f32);
        let q = |i: usize, j: usize| self.h[j * (self.n + 1) + i];
        if u + w <= 1.0 { q(i, j) + (q(i + 1, j) - q(i, j)) * u + (q(i, j + 1) - q(i, j)) * w } else { q(i + 1, j + 1) + (q(i, j + 1) - q(i + 1, j + 1)) * (1.0 - u) + (q(i + 1, j) - q(i + 1, j + 1)) * (1.0 - w) }
    }

    pub fn slope(&self, x: f32, z: f32) -> Vec3 {
        let g = self.of(x, z);
        let (_, i, j) = g.index(x, z);
        g.normal(i, j, 1)
    }

    fn corner(&self, i: usize, j: usize) -> Vec3 {
        Vec3::new(self.lo.x + i as f32 * self.cell, self.h[j * (self.n + 1) + i], self.lo.y + j as f32 * self.cell)
    }

    pub fn normal(&self, i: usize, j: usize, e: usize) -> Vec3 {
        let g = |a: usize, b: usize| self.h[b.min(self.n) * (self.n + 1) + a.min(self.n)];
        let (a, b) = ((i.saturating_sub(e), (i + e).min(self.n)), (j.saturating_sub(e), (j + e).min(self.n)));
        Vec3::new((g(a.0, j) - g(a.1, j)) / ((a.1 - a.0) as f32 * self.cell), 1.0, (g(i, b.0) - g(i, b.1)) / ((b.1 - b.0) as f32 * self.cell)).normalize()
    }
}

/// How many large trees, and bushes, there are to choose from.
const TREES: usize = 7;
const BUSHES: usize = 3;
/// and firs, small and large ones
const FIRS: usize = 5;
/// their height
const TALL: [f32; 3] = [14.0, 3.0, 18.0];

/// Which kind of `TALL` the tree with this number is.
fn kind_of(which: usize) -> usize {
    if which >= TREES + BUSHES { 2 } else { (which >= TREES) as usize }
}

struct Piece {
    /// which of `Look::packs`, and the triangles in it with their boxes
    pack: usize,
    runs: Vec<Run>,
    lo: Vec3,
    hi: Vec3,
    near: f32,
    far: f32,
    /// which of `Look::mats`
    mat: usize,
    /// which square of ground
    square: usize,
    /// what stands in for it (see `Cut`)
    cell: Option<(u8, i32, i32)>,
    /// held by the pointer of the editor
    live: bool,
    /// the box `near` and `far` go by
    by: (Vec3, Vec3),
}

/// First index, how many, and the box around them.
type Run = (i32, i32, Vec3, Vec3);

struct Look {
    /// with the light written in fs.glsl, and with that of light.rs; made when
    /// they are asked for
    sets: [Option<Vec<Option<Material>>>; 2],
    used: Used,
    packs: Vec<StaticRanges>,
    parts: Vec<Piece>,
    /// the pictures by name, the one from the air, and the shadows' until the
    /// old light needs it; the materials don't keep them alive
    named: Named,
    air: Texture2D,
    /// light of the lanterns and where it lies
    lamps: Option<(Texture2D, Vec4)>,
    /// the picture of each material, for what the editor adds
    tex_of: Vec<Texture2D>,
    shade: Option<Texture2D>,
    style: &'static Style,
    /// draw what throws shadows for light.rs: solid things and leaves
    cast: [Option<Material>; 2],
    sun: Vec3,
    want: Quality,
    axes: [Vec4; 4],
    size: f32,
    /// trees to draw one by one: leaves and bark, `TREES` large ones, then bushes
    stock: Vec<[StaticRanges; 2]>,
    /// squares of woods, and every tree: where it goes, which it is, its sun
    woods: Vec<(Vec3, Vec3, Vec<(Mat4, usize, f32)>)>,
    /// so many of them stand; the pointer of the editor holds the rest
    stand: usize,
    leaves: Texture2D,
    stones: Texture2D,
    /// the sun worked out beforehand, for grass and the old light
    light: Arc<shade::Lit>,
    garden: Garden,
    /// there was a picture of it
    grown: bool,
    /// squares near the camera that are not there yet
    bare: usize,
    /// grass by squares, made as one comes by: leaves seen from further off,
    /// those close by, stones
    turf: std::collections::HashMap<(i32, i32), Option<Turf>>,
    /// place of each square of ground, and which part of their picture it has
    squares: Vec<Vec4>,
}

/// Leaves and stones, how many of the first indices are seen from further off, the box.
type Turf = (StaticRanges, Option<StaticRanges>, i32, i32, Vec3, Vec3);

thread_local! {
    static SCENE: std::cell::RefCell<Option<(Arc<Scene>, Option<Look>)>> = const { std::cell::RefCell::new(None) };
    /// what was worked out for it already
    #[cfg(not(target_arch = "wasm32"))]
    static COMING: std::cell::RefCell<Coming> = const { std::cell::RefCell::new(Coming::Nothing) };
    static COOKED: std::cell::RefCell<Option<Cooked>> = const { std::cell::RefCell::new(None) };
}

thread_local! {
    static LOW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// what the settings ask for
    static WANT: std::cell::Cell<usize> = const { std::cell::Cell::new(2) };
    static LIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Light and materials for a graphics preset: 0 with small pictures, plain
/// shadows and shorter reach, from 1 on glass, metal and water mirror what
/// stands around, from 3 on shadows get softer the further they fall. A
/// browser keeps to the simple light.
pub fn set_quality(preset: usize) {
    WANT.with(|w| w.set(preset));
}

/// Whether the light comes from light.rs, for the materials made ahead.
pub fn set_light(on: bool) {
    LIT.with(|l| l.set(on));
}

/// The three kinds there are.
fn wanted() -> Quality {
    match WANT.with(|w| w.get()) {
        0 => Quality::Low,
        1.. if cfg!(target_arch = "wasm32") => Quality::Plain,
        1 | 2 => Quality::Rich,
        _ => Quality::Best,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Quality {
    Low,
    Plain,
    Rich,
    Best,
}

/// What a browser has to fetch before `enter`.
#[cfg(target_arch = "wasm32")]
pub fn files(name: &str, style: &Style) -> Vec<String> {
    let dir = if wanted() == Quality::Low { "assets/look/low" } else { "assets/look" };
    let names = names(style);
    let mut f: Vec<String> = names.iter().map(|n| format!("{dir}/{n}.jpg")).collect();
    f.push("assets/look/props.dat".into());
    if name == places::COVE {
        f.push(format!("data/places/{name}_use.hgt"));
    }
    f.extend([".hgt", "_wide.hgt", "_far.hgt", ".json", ".jpg", "_wide.jpg", "_land.hgt", "_land.jpg", ".sky", "_light.jpg"].map(|e| format!("data/places/{name}{e}")));
    f
}

fn picture(dir: &str, name: &str) -> Image {
    // (a browser may only have those of the other quality)
    let read = [dir, "assets/look", "assets/look/low"].iter().find_map(|d| std::fs::read(format!("{d}/{name}.jpg")).ok()).and_then(|b| jpeg::decode(&b));
    let Some((w, h, bytes)) = read else {
        eprintln!("look: no picture {name}");
        return Image::gen_image_color(4, 4, GRAY);
    };
    Image { bytes, width: w as u16, height: h as u16 }
}

/// `sharp`: how many looks a slanted surface may cost.
fn upload(img: &Image, repeat: bool, sharp: i32) -> Texture2D {
    let t = Texture2D::from_image(img);
    if repeat {
        set_repeat(&t);
    }
    t.set_trilinear_mipmaps();
    set_anisotropy(&t, sharp);
    t
}

fn shader(set: &str) -> String {
    let set: String = set.split(';').map(|d| format!("#define {}\n", d.trim())).collect();
    include_str!("look/fs.glsl").replacen("#version 100\n", &format!("#version 100\n{set}"), 1)
}

/// How each material is drawn: switches of the shader, colour, normals, and
/// its numbers (so few programs do for all): scale, mean, streaks, where they
/// run; dust, bumps, reflections, how much `lt_wear` adds.
// (WEAR: what light/wear.glsl takes it for; RAIN: how soft the stripes of rain are)
pub type Drawn = (&'static str, &'static str, &'static str, [f32; 8]);
const DRAWN: [Drawn; MATS] = [
    ("SOLID;WEAR 1.0", "concrete_c", "concrete_n", [0.33, 0.60, 0.8, 0.86, 1.0, 0.9, 0.6, 1.3]),
    ("SOLID;WEAR 2.0", "sheet_c", "sheet_n", [0.42, 0.667, 0.7, 0.355, 0.8, 1.0, 1.2, 0.45]),
    ("SOLID;METAL", "metal_c", "metal_n", [0.7, 1.0, 0.0, 1.0, 0.0, 0.8, 1.2, 0.0]),
    ("SOLID", "dirt_c", "dirt_n", [0.9, 0.28, 0.0, 1.0, 0.7, 0.5, 0.7, 0.0]),
    ("GLASS", "metal_c", "metal_n", [1.0, 1.0, 0.0, 1.0, 0.0, 0.0, 9.0, 0.0]),
    ("SOLID", "gravel_c", "gravel_n", [0.62, 0.237, 0.0, 1.0, 0.0, 1.3, 0.6, 0.0]),
    ("SOLID", "rock_c", "rock_n", [0.55, 0.384, 0.0, 1.0, 0.5, 1.2, 0.5, 0.0]),
    ("PROPS", "props_c", "props_n", [1.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0]),
    ("PLANTS", "plants", "", [0.0; 8]),
    ("SOLID", "stone_c", "stone_n", [0.36, 0.45, 0.75, 0.60, 0.75, 1.8, 0.4, 0.0]),
    ("SOLID", "wood_c", "wood_n", [0.52, 0.588, 0.5, 0.70, 0.45, 1.5, 0.4, 0.0]),
    ("SOLID;TURN", "wood_c", "wood_n", [0.52, 0.588, 0.35, 0.70, 0.45, 1.5, 0.4, 0.0]),
    ("SOLID", "shingle_c", "shingle_n", [0.42, 0.44, 0.0, 1.0, 0.0, 1.8, 0.4, 0.0]),
    ("SOLID;RAIN 4.5", "plaster_c", "plaster_n", [0.45, 0.586, 0.22, 0.90, 0.85, 0.9, 0.4, 0.0]),
    ("SOLID", "brick_c", "brick_n", [0.45, 0.45, 0.5, 0.70, 0.35, 1.4, 0.4, 0.0]),
];

/// The materials of a map; None for those it has not.
fn drawn(style: &Style) -> [Option<Drawn>; MATS] {
    let mut d: [Option<Drawn>; MATS] = std::array::from_fn(|k| style.mats.iter().any(|m| *m as usize == k).then_some(DRAWN[k]));
    for (m, q) in style.swap {
        d[*m as usize] = Some(*q);
    }
    d
}

/// Names of all pictures it needs.
#[cfg(target_arch = "wasm32")]
pub fn names(style: &Style) -> std::collections::BTreeSet<String> {
    let mut names: std::collections::BTreeSet<String> = drawn(style).iter().flatten().flat_map(|d| [d.1.to_string(), d.2.to_string()]).filter(|n| !n.is_empty() && n != "plants").collect();
    names.extend(style.pairs.iter().chain([&style.dirt]).flat_map(|p| [format!("{}_c", p.0), format!("{}_n", p.0)]));
    names.extend([format!("{}_c", style.plants), format!("{}_a", style.plants)]);
    names
}

/// Another map is flown: nothing of this one is kept.
pub fn leave() {
    SCENE.with(|s| s.borrow_mut().take());
}

/// Whether there is a map to draw.
pub fn here() -> bool {
    SCENE.with(|s| s.borrow().is_some())
}

/// Take in what a map made.
pub fn enter(scene: Scene) {
    eprintln!("look: {} corners, {} triangles, {} things", scene.kit.v.len(), scene.kit.t.len(), scene.kit.things.len());
    SCENE.with(|s| *s.borrow_mut() = Some((Arc::new(scene), None)));
}

/// A frame with nothing but a progress bar, `done` 0..1.
pub fn loading(title: &str, done: f32) {
    set_default_camera();
    clear_background(Color::new(0.03, 0.035, 0.05, 1.0));
    let (w, h) = (screen_width(), screen_height());
    let tw = measure_text(title, None, 32, 1.0).width;
    draw_text(title, (w - tw) * 0.5, h * 0.5 - 24.0, 32.0, WHITE);
    let bw = (w * 0.5).min(420.0);
    draw_rectangle((w - bw) * 0.5, h * 0.5, bw, 6.0, Color::new(1.0, 1.0, 1.0, 0.15));
    draw_rectangle((w - bw) * 0.5, h * 0.5, bw * done.min(1.0), 6.0, Color::new(0.95, 0.42, 0.10, 1.0));
}

/// When the bar was drawn last.
type Bar = std::time::Instant;

/// Moves the bar if it stood still for a while; a map that is there at once shows none.
async fn step(show: &mut Option<Bar>, done: f32) {
    if let Some(last) = show.as_mut().filter(|t| t.elapsed().as_millis() > 150) {
        loading("LOADING WORLD", done);
        next_frame().await;
        *last = std::time::Instant::now();
    }
}

fn cores() -> usize {
    crate::cores::count().min(12)
}

/// Get the map that was entered ready to be drawn, behind a progress bar.
pub async fn prepare(sun: Vec3) {
    let want = wanted();
    let Some((scene, was)) = SCENE.with(|s| s.borrow_mut().take()) else { return };
    let ready = COOKED.with(|c| c.borrow_mut().take()).filter(|c| c.sun == sun && c.want == want);
    let look = match was {
        Some(k) if k.sun == sun && k.want == want => k,
        _ => {
            let mut show = Some(std::time::Instant::now());
            let cooked = match ready {
                Some(c) => c,
                #[cfg(not(target_arch = "wasm32"))]
                None => cook(&scene, sun, want, || Some(Arc::new(pictures(scene.style, want)))),
                #[cfg(target_arch = "wasm32")]
                None => cook(&scene, sun, want, &mut show).await,
            };
            step(&mut show, 0.86).await;
            #[cfg(not(target_arch = "wasm32"))]
            let mats = COMING.with(|c| c.take()).done();
            #[cfg(target_arch = "wasm32")]
            let mats = None;
            Look::new(&scene, cooked, mats, show).await
        }
    };
    SCENE.with(|s| *s.borrow_mut() = Some((scene, Some(look))));
}

/// One piece to draw, before the graphics card has it: from where to where it
/// is seen, and what stands in for it further off (kind and place).
struct Cut {
    v: Vec<Vertex>,
    t: Vec<u16>,
    near: f32,
    far: f32,
    mat: usize,
    square: usize,
    cell: Option<(u8, i32, i32)>,
}

/// Many cuts of one material in the same buffers: to change those is what
/// costs a driver most.
struct Pack {
    v: Vec<SmallVertex>,
    t: Vec<u16>,
    mat: usize,
    square: usize,
    pieces: Vec<Packed>,
    /// a browser gives them to the graphics card at once, and `v` and `t` are empty
    up: Option<StaticRanges>,
}

/// What is left of a `Cut`.
struct Packed {
    runs: Vec<Run>,
    near: f32,
    far: f32,
    cell: Option<(u8, i32, i32)>,
}

/// A corner as the graphics card gets it: the normal folded onto a square, 12
/// bits each way, then its fourth number w as w / (1 + w).
fn small(v: &Vertex) -> SmallVertex {
    let n = v.normal.truncate();
    let n = n / (n.x.abs() + n.y.abs() + n.z.abs()).max(1e-6);
    let mut q = vec2(n.x, n.z);
    if n.y < 0.0 {
        q = (Vec2::ONE - vec2(q.y.abs(), q.x.abs())) * vec2(1f32.copysign(q.x), 1f32.copysign(q.y));
    }
    let [a, b] = [q.x, q.y].map(|v| ((v * 0.5 + 0.5) * 4094.0).round() as u32);
    let w = v.normal.w.max(0.0);
    SmallVertex { position: v.position, uv: v.uv, color: v.color, normal: [a as u8, b as u8, (a >> 8 | b >> 8 << 4) as u8, (w / (1.0 + w) * 254.0).round() as u8] }
}

/// Undoes `small`.
const UNPACK: &str = "
vec4 unpack(vec4 b) {
    float hi = floor(b.z / 16.0);
    vec2 q = (b.xy + 256.0 * vec2(b.z - 16.0 * hi, hi)) / 2047.0 - 1.0;
    vec3 n = vec3(q.x, 1.0 - abs(q.x) - abs(q.y), q.y);
    if (n.y < 0.0) n.xz = (1.0 - abs(n.zx)) * vec2(n.x < 0.0 ? -1.0 : 1.0, n.z < 0.0 ? -1.0 : 1.0);
    float w = b.w / 254.0;
    return vec4(normalize(n), w / max(1.0 - w, 0.004));
}
";

/// Of one kind and distance together, neighbours next to each other; `p` is
/// the first corner.
fn rank(mat: usize, square: usize, near: f32, p: Vec3) -> (usize, usize, u32, u32) {
    let at = |v: f32| (v / 24.0 + 512.0).clamp(0.0, 1023.0) as u32;
    let z = (0..10).fold(0, |z, b| z | (at(p.x) >> b & 1) << (2 * b) | (at(p.z) >> b & 1) << (2 * b + 1));
    (mat, square, near as u32, z)
}

/// Whether a cut of this kind still goes to the others.
fn fits(g: &[Cut], c: &Cut) -> bool {
    (g[0].mat, g[0].square) == (c.mat, c.square) && g.iter().map(|c| c.v.len()).sum::<usize>() + c.v.len() <= 65536
}

fn pack(cuts: Vec<Cut>) -> Vec<Pack> {
    let mut order: Vec<Cut> = cuts.into_iter().filter(|c| !c.t.is_empty()).collect();
    order.sort_by_cached_key(|c| rank(c.mat, c.square, c.near, c.v[0].position));
    let mut groups: Vec<Vec<Cut>> = Vec::new();
    for c in order {
        match groups.last_mut().filter(|g| fits(g, &c)) {
            Some(g) => g.push(c),
            None => groups.push(vec![c]),
        }
    }
    #[cfg(target_arch = "wasm32")]
    return groups.into_iter().map(|g| stow(&g).load()).collect();
    #[cfg(not(target_arch = "wasm32"))]
    places::spread(&groups, |g| stow(g))
}

fn stow(g: &[Cut]) -> Pack {
    let mut p = Pack { v: Vec::with_capacity(g.iter().map(|c| c.v.len()).sum()), t: Vec::with_capacity(g.iter().map(|c| c.t.len()).sum()), mat: g[0].mat, square: g[0].square, pieces: Vec::new(), up: None };
    for c in g {
        let (corner, mut from) = (p.v.len() as u32, p.t.len() as i32);
        let runs = c.t.chunks(RUN).map(|t| {
            let (lo, hi) = t.iter().map(|i| c.v[*i as usize].position).fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |b, v| (b.0.min(v), b.1.max(v)));
            from += t.len() as i32;
            (from - t.len() as i32, t.len() as i32, lo, hi)
        }).collect();
        p.t.extend(c.t.iter().map(|i| (*i as u32 + corner) as u16));
        p.v.extend(c.v.iter().map(small));
        p.pieces.push(Packed { runs, near: c.near, far: c.far, cell: c.cell });
    }
    p
}

#[cfg(target_arch = "wasm32")]
impl Pack {
    fn load(self) -> Pack {
        Pack { up: Some(StaticRanges::small(&self.v, &self.t, None)), v: Vec::new(), t: Vec::new(), ..self }
    }
}

/// Indices that are drawn or left out together.
const RUN: usize = 3 * 256;

/// Kind of tree, place, size and turn, light.
type Woods = std::collections::BTreeMap<(i32, i32), Vec<(Mat4, usize, f32)>>;
type Pictures = std::collections::HashMap<String, Image>;

/// All of a map that can be worked out without the graphics card.
struct Cooked {
    light: shade::Lit,
    /// none if they went another way
    pictures: Option<Arc<Pictures>>,
    air: Image,
    packs: Vec<Pack>,
    /// leaves and bark
    stock: Vec<[(Vec<Vertex>, Vec<u16>); 2]>,
    woods: Woods,
    sun: Vec3,
    want: Quality,
}

/// The scans; some are put together from two.
fn pictures(style: &Style, want: Quality) -> Pictures {
    let dir = if want == Quality::Low { "assets/look/low" } else { "assets/look" };
    // (those that take longest first)
    let mut two = vec!["plants", style.dirt.0];
    two.extend(style.pairs.iter().map(|p| p.0));
    let drawn: Vec<&'static str> = drawn(style).iter().flatten().flat_map(|d| [d.1, d.2]).filter(|n| !n.is_empty() && *n != "plants").collect();
    let mut jobs: Vec<&'static str> = two.clone();
    jobs.sort_unstable();
    jobs.dedup();
    let mut one: Vec<&'static str> = drawn.iter().copied().filter(|n| !two.contains(&n.rsplit_once('_').unwrap().0)).chain((want as u8 > 1).then_some("env")).collect();
    one.sort_unstable();
    one.dedup();
    jobs.extend(one);
    let _p = phase("  pictures");
    places::spread(&jobs, |n| {
        if !two.contains(n) {
            return vec![(n.to_string(), picture(dir, n))];
        }
        let leaves = *n == "plants";
        let file = if leaves { style.plants } else { n };
        let (c, m) = (picture(dir, &format!("{file}_c")), picture(dir, &format!("{file}_{}", if leaves { "a" } else { "n" })));
        let keep = drawn.iter().any(|d| d.strip_suffix("_c") == Some(n));
        let mut all = c;
        let mut out = Vec::new();
        if keep {
            out.push((format!("{n}_c"), all.clone()));
        }
        for (c, m) in all.bytes.chunks_exact_mut(4).zip(m.bytes.chunks_exact(4)) {
            if leaves {
                c[3] = m[0];
            } else {
                // brightness, normal and roughness in one: a look at each dot instead of two
                let l = [0, 1, 2].map(|k| c[k] as f32).iter().zip([0.30, 0.55, 0.15]).map(|(c, w)| c * c * w).sum::<f32>().sqrt();
                c.copy_from_slice(&[l as u8, m[0], m[1], m[2]]);
            }
        }
        if keep {
            out.push((format!("{n}_n"), m));
        }
        out.push((if leaves { n.to_string() } else { format!("{n}_all") }, all));
        out
    }).into_iter().flatten().collect()
}

/// The squares' pictures beside each other in one, as a material keeps one
/// texture for the whole frame; how much sky each dot sees is in it too.
fn air(s: &Scene) -> Image {
    let all = s.ground.all();
    let (count, side) = (all.len(), all[0].air_n);
    // (how much sky each dot sees is stored below each other)
    let soft = std::fs::read(format!("data/places/{}_light.jpg", s.light)).ok().and_then(|b| jpeg::decode(&b)).map_or_else(Vec::new, |p| p.2);
    let mut bytes = Vec::with_capacity(side * side * count * 4);
    for k in 0..side * count {
        let row = k / count * side * 4;
        let sky = soft.get(k % count * side * side * 4 + row..).unwrap_or_default();
        bytes.extend(all[k % count].air[row..][..side * 4].chunks_exact(4).enumerate().flat_map(|(x, c)| [c[0], c[1], c[2], sky.get(x * 4).copied().unwrap_or(200)]));
    }
    Image { bytes, width: (side * count) as u16, height: side as u16 }
}

/// The light of all lanterns seen from above, as a picture: how bright, which
/// way and how high up they hang. Only looked at when they are lit.
fn lamps(l: &[(Vec3, f32)]) -> (Image, Vec4) {
    const N: usize = 512;
    const FAR: f32 = 9.0;
    let (lo, hi) = l.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |b, l| (b.0.min(l.0), b.1.max(l.0)));
    let side = (hi - lo).x.max((hi - lo).z) + 2.0 * FAR + 2.0;
    let from = vec2(lo.x + hi.x - side, lo.z + hi.z - side) * 0.5;
    let cell = side / N as f32;
    // brightness, way, height and what they are weighed with
    let mut sum = vec![([0.0f32; 4], 0.0f32); N * N];
    for (p, much) in l {
        let c = (vec2(p.x, p.z) - from) / cell;
        let r = FAR / cell;
        for j in (c.y - r).max(0.0) as usize..=((c.y + r) as usize).min(N - 1) {
            for i in (c.x - r).max(0.0) as usize..=((c.x + r) as usize).min(N - 1) {
                let to = (c - vec2(i as f32 + 0.5, j as f32 + 0.5)) * cell;
                let d = to.length() / FAR;
                if d < 1.0 {
                    let w = much * (1.0 - d * d).powi(2) / (1.0 + 22.0 * d * d);
                    let s = &mut sum[j * N + i];
                    for (a, b) in s.0.iter_mut().zip([w, w * to.x, w * to.y, w * p.y]) {
                        *a += b;
                    }
                    s.1 += w;
                }
            }
        }
    }
    let bytes = sum.iter().flat_map(|(s, w)| {
        let w = w.max(1e-6);
        let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        [b((s[0] * 0.5).sqrt()), b(0.5 + s[1] / w / FAR * 0.5), b(0.5 + s[2] / w / FAR * 0.5), b((s[3] / w + 4.0) / 51.0)]
    }).collect();
    (Image { bytes, width: N as u16, height: N as u16 }, Vec4::new(from.x, from.y, 1.0 / side, 0.0))
}

/// How bright they are: not at all by day.
fn lit_lamps(sun: Vec3, night: bool) -> f32 {
    if night { 1.0 } else { ((0.34 - sun.normalize().y) / 0.18).clamp(0.0, 1.0) * 0.8 }
}

/// What is built and grows, by material, distance and place.
fn built(s: &Scene, light: &shade::Lit, open: &shade::Open, low: bool) -> Vec<Pack> {
    let kit = &s.kit;
    let some: Vec<usize> = (0..kit.t.len().div_ceil(40000)).collect();
    let mut order: Vec<u64> = places::spread(&some, |k| {
        (k * 40000..kit.t.len().min((k + 1) * 40000)).filter(|k| {
            let t = &kit.t[*k];
            !low || t.mat != Mat::Plants || kit.reach[t.reach as usize].0 > 50.0 || kept(&t.i)
        }).map(|k| {
            let t = &kit.t[k];
            let p = kit.v[t.i[0] as usize].position;
            let c = kit.reach[t.reach as usize].2;
            let at = |v: f32| ((v / c).floor() as i32 + 2048).clamp(0, 4095) as u64;
            (t.mat as u64) << 60 | (t.reach as u64) << 56 | at(p.x) << 44 | at(p.z) << 32 | k as u64
        }).collect::<Vec<u64>>()
    }).concat();
    order.sort_unstable();
    // pieces of one kind, small enough for 65536 corners
    let mut pieces: Vec<(usize, usize)> = Vec::new();
    for (k, o) in order.iter().enumerate() {
        match pieces.last_mut() {
            Some((from, to)) if k - *from < 21000 && order[*from] >> 32 == o >> 32 => *to = k + 1,
            _ => pieces.push((k, k + 1)),
        }
    }
    let kind = |from: usize| {
        let o = order[from];
        ((o >> 60) as usize, (o >> 56) as u8 & 15)
    };
    pieces.sort_by_cached_key(|p| {
        let (mat, reach) = kind(p.0);
        rank(mat, 0, kit.reach[reach as usize].0, kit.v[kit.t[order[p.0] as u32 as usize].i[0] as usize].position)
    });
    let cut = |&(from, to): &(usize, usize)| {
        // (where each corner went, plus one; a piece has its corners close together)
        let (lo, hi) = order[from..to].iter().flat_map(|o| kit.t[*o as u32 as usize].i).fold((u32::MAX, 0), |r, i| (r.0.min(i), r.1.max(i)));
        let mut of = vec![0u16; (hi - lo) as usize + 1];
        let (mut v, mut t) = (Vec::new(), Vec::with_capacity((to - from) * 3));
        let plant = order[from] >> 60 == Mat::Plants as u64;
        for o in &order[from..to] {
            for i in kit.t[*o as u32 as usize].i {
                let at = &mut of[(i - lo) as usize];
                if *at == 0 {
                    let mut c = kit.v[i as usize];
                    let sky = if plant { 200 } else { open.of(c.position, c.normal.truncate()) };
                    c.color[3] = (c.color[3] as u16 * sky as u16 / 255) as u8;
                    if plant {
                        c.normal.w = light.lit(c.position);
                    }
                    v.push(c);
                    *at = v.len() as u16;
                }
                t.push(*at - 1);
            }
        }
        let o = order[from];
        let (mat, reach) = kind(from);
        let (x, z) = (((o >> 44) as i32 & 4095) - 2048, ((o >> 32) as i32 & 4095) - 2048);
        let r = kit.reach[reach as usize];
        Cut { v, t, near: r.0, far: r.1, mat, square: 0, cell: match reach { 3..=5 => Some((0, x, z)), 7..=9 => Some((1, x, z)), 10..=12 => Some((3, x, z)), kit::WOOD => Some((4, x, z)), _ => None } }
    };
    #[cfg(not(target_arch = "wasm32"))]
    return pack(places::spread(&pieces, cut));
    // (a browser never has more of them than go into one buffer)
    #[cfg(target_arch = "wasm32")]
    {
        let (mut packs, mut group) = (Vec::new(), Vec::<Cut>::new());
        for c in pieces.iter().map(cut) {
            if !group.is_empty() && !fits(&group, &c) {
                packs.push(stow(&group).load());
                group.clear();
            }
            group.push(c);
        }
        if !group.is_empty() {
            packs.push(stow(&group).load());
        }
        packs
    }
}

/// Whether a leaf stays in the thinner crowns of LOW, by its first corner.
fn kept(t: &[u32; 3]) -> bool {
    t.iter().min().unwrap().wrapping_mul(0x9E37_79B1) >> 16 & 15 < 8
}

/// Trees for the woods, seen from close by.
fn stock(s: &Scene, low: bool) -> Vec<[(Vec<Vertex>, Vec<u16>); 2]> {
    // (the editor may plant some later)
    let firs = if s.style.painted || s.kit.woods.iter().any(|w| w.2 < 0) { FIRS } else { 0 };
    (0..TREES + BUSHES + firs).map(|i| {
        let mut k = Kit::new();
        k.sheet = s.kit.sheet;
        k.leafy = s.style.rocky;
        match kind_of(i) {
            2 => parts::fir(&mut k, Vec3::ZERO, TALL[2], -7000 - i as i32 * 13, true),
            n => parts::tree(&mut k, Vec3::ZERO, TALL[n], 7000 + i as i32 * 13, true),
        }
        [Mat::Plants, Mat::Rubber].map(|m| (k.v.clone(), k.t.iter().filter(|t| t.reach == 3 && t.mat == m && (!low || m != Mat::Plants || kept(&t.i))).flat_map(|t| t.i).map(|i| i as u16).collect()))
    }).collect()
}

fn woods(s: &Scene, light: &shade::Lit) -> Woods {
    let mut squares_of = Woods::default();
    for (foot, h, seed) in &s.kit.woods {
        let bush = *h < 4.5;
        let r = |i: i32| parts::dice(*seed, i);
        let which = if *seed < 0 { TREES + BUSHES + (r(31) * FIRS as f32) as usize } else if bush { TREES + (r(31) * BUSHES as f32) as usize } else { (r(31) * TREES as f32) as usize };
        let size = Vec3::splat(h / TALL[kind_of(which)]) * vec3(0.9 + 0.2 * r(32), 1.0, 0.9 + 0.2 * r(33));
        let sun = (light.lit(*foot + Vec3::Y * (h * 0.9)) + light.lit(*foot + Vec3::Y * (h * 0.6))) * 0.5;
        let c = kit::REACH[kit::WOOD as usize].2;
        squares_of.entry(((foot.x / c).floor() as i32, (foot.z / c).floor() as i32)).or_default().push((Mat4::from_scale_rotation_translation(size, Quat::from_rotation_y(r(34) * 6.28), *foot), which, 0.25 + 0.75 * sun));
    }
    squares_of
}

/// The ground, block by block in three sizes, and the lids on it.
/// `only`: nothing but the blocks in these columns and rows.
fn ground(s: &Scene, low: bool, only: Option<&(dyn Fn(usize, usize) -> bool + Sync)>) -> Vec<Pack> {
    let mut out: Vec<Cut> = Vec::new();
    #[cfg(target_arch = "wasm32")]
    let mut packs = Vec::new();
    for (square, g) in s.ground.all().into_iter().enumerate() {
        // side of a block
        let side = if g.cell < 1.0 { 32 } else { 64 };
        // (the material that covers most of a block)
        let blocks = g.n / side;
        let all: Vec<usize> = (0..blocks * blocks).collect();
        let kinds: Vec<u8> = places::spread(&all, |&b| {
            let (bi, bj) = (b % blocks, b / blocks);
            let mut share = [0u32; 4];
            for j in 0..=side {
                for i in 0..=side {
                    let k = g.kind[(bj * side + j) * (g.n + 1) + bi * side + i];
                    // (soil under a meadow is hardly seen, in the middle of a road it is)
                    share[k.0 as usize] += k.1 as u32 * if k.0 == CLIFF { 3 } else if k.0 == ASPHALT && s.style.painted { 25 } else if k.0 == ASPHALT && s.style.pairs[2].0 == "blocks" { 3 } else { 1 };
                }
            }
            // (a few steep spots don't make it rock, and where there is nothing
            // but earth the last one must not win)
            if share[CLIFF as usize] < 16_000 {
                share[CLIFF as usize] = 0;
            }
            (0..4).rev().max_by_key(|k| share[*k]).unwrap() as u8
        });
        // where blocks of different ones meet, both fade into the first one
        let fade = |i: usize, j: usize, most: u8| {
            let mut d = f32::MAX;
            let (bi, bj) = ((i / side) as i32, (j / side) as i32);
            for y in bj - 1..=bj + 1 {
                for x in bi - 1..=bi + 1 {
                    if x >= 0 && y >= 0 && x < blocks as i32 && y < blocks as i32 && kinds[y as usize * blocks + x as usize] != most {
                        let far = |v: usize, b: i32| ((b * side as i32 - v as i32).max(v as i32 - (b + 1) * side as i32)).max(0) as f32;
                        d = d.min(far(i, x).hypot(far(j, y)));
                    }
                }
            }
            // (up to 7 m, not in a straight line)
            let r = |s: f32, k: f32| places::noise2(i as f32 * g.cell / s, j as f32 * g.cell / s, k);
            (d * g.cell / (6.5 + 7.0 * r(7.0, 29.0) + 2.0 * r(2.1, 30.0)).clamp(0.6, 11.0)).min(1.0)
        };
        let block = |&b: &usize| {
            let (bi, bj) = (b % blocks, b / blocks);
            let mut out = Vec::new();
            if only.is_none_or(|f| f(bi, bj)) {
                let most = kinds[bj * blocks + bi];
                // covered by the finer one
                let mid = g.lo + (vec2(bi as f32, bj as f32) + 0.5) * side as f32 * g.cell;
                if square > 0 && !std::ptr::eq(s.ground.of(mid.x, mid.y), g) {
                    return out;
                }
                // even ground needs no corners every metre
                let even = square > 0 && (0..side * side).all(|k| {
                    let (i, j) = (bi * side + k % side, bj * side + k / side);
                    let h = |i: usize, j: usize| g.h[j * (g.n + 1) + i];
                    let (a, b) = (i & !1, j & !1);
                    (h(i, j) - (h(a, b) + h(a + (i & 1) * 2, b + (j & 1) * 2)) * 0.5).abs() < 0.1
                });
                let mixed = (bi.saturating_sub(1)..=bi + 1).any(|x| (bj.saturating_sub(1)..=bj + 1).any(|y| x < blocks && y < blocks && kinds[y * blocks + x] != most));
                let mut cols = vec![None; (side + 1) * (side + 1)];
                let sizes = if square == 0 { [(0usize, 1usize, 0.0f32, 45.0f32), (1, 2, 45.0, 150.0), (2, 4, 150.0, f32::MAX)] } else if even { [(0, 1, 0.0, 0.0), (1, 2, 0.0, 200.0), (2, 4, 200.0, f32::MAX)] } else { [(0, 1, 0.0, 80.0), (1, 2, 80.0, 260.0), (2, 4, 260.0, f32::MAX)] };
                for (l, step, near, far) in sizes {
                    if far <= near {
                        continue;
                    }
                    let m = side / step;
                    let mut v = Vec::with_capacity((m + 1) * (m + 1) + 4 * m + 4);
                    for j in 0..=m {
                        for i in 0..=m {
                            let (a, b) = (bi * side + i * step, bj * side + j * step);
                            // (coarse ones have the colours of the finest)
                            let col = &mut cols[j * step * (side + 1) + i * step];
                            let c = Vertex { color: *col.get_or_insert_with(|| {
                                let c = shade::colours(g, a, b, most);
                                [c[0], c[1], c[2], if mixed { (c[3] as f32 * fade(a, b, most)) as u8 } else { c[3] }]
                            }), ..shade::bare(g, a, b, step) };
                            v.push(c);
                        }
                    }
                    let mut t: Vec<u16> = Vec::new();
                    let at = |i: usize, j: usize| (j * (m + 1) + i) as u16;
                    for j in 0..m {
                        for i in 0..m {
                            t.extend([at(i, j), at(i, j + 1), at(i + 1, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1)]);
                        }
                    }
                    // a skirt over the seams
                    let rim: Vec<u16> = (0..m).map(|i| at(i, 0)).chain((0..m).map(|j| at(m, j))).chain((0..m).map(|i| at(m - i, m))).chain((0..m).map(|j| at(0, m - j))).collect();
                    for k in 0..rim.len() {
                        let (a, b) = (rim[k], rim[(k + 1) % rim.len()]);
                        let q = v.len() as u16;
                        for r in [a, b] {
                            let mut c = v[r as usize];
                            c.position.y -= (0.4 + l as f32) * (1.0 + square as f32);
                            v.push(c);
                        }
                        t.extend([a, b, q, b, q + 1, q]);
                    }
                    // what one needs to look at in this block
                    let part = |f: &dyn Fn(u8) -> bool| v.iter().all(|c| f(c.color[3]));
                    let wet = v.iter().any(|c| c.color[2] > 0);
                    let mat = match (l > 0 || low, most == CLIFF) {
                        _ if wet && l == 0 => MATS + most as usize * 4 + 3,
                        (flat, true) => MATS + 12 + 2 * flat as usize,
                        (flat, false) if part(&|a| a < 8) => MATS + 16 + flat as usize,
                        (true, _) => MATS + most as usize * 4 + 2,
                        (false, _) => MATS + most as usize * 4 + part(&|a| a > 247) as usize,
                    };
                    out.push((v, t, near, far, mat, Some((2 + square as u8 * 8, bi as i32, bj as i32))));
                }
            }
            out
        };
        // (all of them at once is a lot of memory for a browser)
        for some in all.chunks(if cfg!(target_arch = "wasm32") { all.len().div_ceil(4) } else { all.len() }) {
            for (v, t, near, far, mat, cell) in places::spread(some, block).into_iter().flatten() {
                out.push(Cut { v, t, near, far, mat, square, cell });
            }
            #[cfg(target_arch = "wasm32")]
            packs.extend(pack(::core::mem::take(&mut out)));
        }
    }
    for (square, g) in s.ground.all().into_iter().enumerate() {
        for l in g.lids.iter().filter(|_| only.is_none()) {
            let (w, d) = l.size;
            let v = (0..(w + 1) * (d + 1)).map(|k| {
                let (i, j) = (k % (w + 1), k / (w + 1));
                let mut v = shade::corner(g, l.from.0 + i, l.from.1 + j, 1, GRASS);
                let q = |a: usize, b: usize| l.corner(g, a.min(w), b.min(d));
                v.position = q(i, j);
                v.normal = (q(i, j + 1) - q(i, j.saturating_sub(1))).cross(q(i + 1, j) - q(i.saturating_sub(1), j)).normalize().extend(1.0);
                v
            }).collect();
            let t = (0..w * d).flat_map(|k| {
                let (i, j) = (k % w, k / w);
                let c = |a: usize, b: usize| ((j + b) * (w + 1) + i + a) as u16;
                [c(0, 0), c(0, 1), c(1, 0), c(1, 0), c(0, 1), c(1, 1)]
            }).collect();
            out.push(Cut { v, t, near: 0.0, far: f32::MAX, mat: MATS + GRASS as usize * 4 + 2 * low as usize, square, cell: None });
        }
    }
    if only.is_none() {
        out.extend(wide(s));
    }
    #[cfg(target_arch = "wasm32")]
    {
        packs.extend(pack(out));
        packs
    }
    #[cfg(not(target_arch = "wasm32"))]
    pack(out)
}

/// The land around.
fn wide(s: &Scene) -> impl Iterator<Item = Cut> + '_ {
    s.ground.wide.iter().map(|(v, t)| Cut { v: v.clone(), t: t.iter().flatten().map(|i| *i as u16).collect(), near: 0.0, far: f32::MAX, mat: MATS + 18, square: 0, cell: None })
}

/// `pictures` may come from elsewhere.
#[cfg(not(target_arch = "wasm32"))]
fn cook(s: &Scene, sun: Vec3, want: Quality, pictures: impl FnOnce() -> Option<Arc<Pictures>> + Send) -> Cooked {
    std::thread::scope(|t| {
        let pictures = t.spawn(pictures);
        let open = t.spawn(|| { let _p = phase("  cook: open sky"); shade::Open::load(s.light, s.sharp) });
        let air = t.spawn(|| { let _p = phase("  cook: air"); air(s) });
        let ground = t.spawn(|| { let _p = phase("  cook: ground"); ground(s, want == Quality::Low, None) });
        let stock = t.spawn(|| { let _p = phase("  cook: stock"); stock(s, want == Quality::Low) });
        let light = { let _p = phase("  cook: sun"); Sky::new(s).lit(sun, s.sharp, want == Quality::Low) };
        let open = open.join().unwrap();
        let p = phase("  cook: built");
        let mut packs = built(s, &light, &open, want == Quality::Low);
        drop(p);
        let p = phase("  cook: woods");
        let woods = woods(s, &light);
        drop(p);
        packs.extend(ground.join().unwrap());
        Cooked { light, pictures: pictures.join().unwrap(), air: air.join().unwrap(), packs, stock: stock.join().unwrap(), woods, sun, want }
    })
}

/// One thing after the other, as a browser has only one thread for it.
#[cfg(target_arch = "wasm32")]
async fn cook(s: &Scene, sun: Vec3, want: Quality, show: &mut Option<Bar>) -> Cooked {
    let low = want == Quality::Low;
    step(show, 0.35).await;
    let pictures = Some(Arc::new(pictures(s.style, want)));
    step(show, 0.5).await;
    let light = shade::lit(s, sun, s.sharp, low);
    step(show, 0.6).await;
    let mut packs = built(s, &light, &shade::Open::load(s.light, s.sharp), low);
    step(show, 0.75).await;
    packs.extend(ground(s, low, None));
    let (air, woods) = (air(s), woods(s, &light));
    Cooked { light, pictures, air, packs, stock: stock(s, low), woods, sun, want }
}

/// Lets the one who asked go on with something else once.
struct Stop(bool);

impl Future for Stop {
    type Output = ();
    fn poll(mut self: ::core::pin::Pin<&mut Self>, _: &mut ::core::task::Context) -> ::core::task::Poll<()> {
        if ::core::mem::replace(&mut self.0, true) { ::core::task::Poll::Ready(()) } else { ::core::task::Poll::Pending }
    }
}

type Making<T> = ::core::pin::Pin<Box<dyn Future<Output = T>>>;

/// One step of it.
fn go_on<T>(f: &mut Making<T>) -> Option<T> {
    match f.as_mut().poll(&mut ::core::task::Context::from_waker(::core::task::Waker::noop())) {
        ::core::task::Poll::Ready(t) => Some(t),
        ::core::task::Poll::Pending => None,
    }
}

/// Materials and scans. They need nothing of a map: what the sun sees and the
/// picture from the air are put in later.
type Named = std::collections::HashMap<String, Texture2D>;

/// One bit for each material something of the map is drawn with; empty until
/// the map is worked out.
type Used = Arc<std::sync::OnceLock<u64>>;

fn used(packs: &[Pack]) -> u64 {
    packs.iter().fold(0, |u, p| u | 1 << p.mat)
}

/// Whether nobody needs the ground `k`: a program takes up to half a second
/// when it is compiled for the first time, and a map has a third fewer than there
/// are. (The others are also for grass and trees, so they are always made.)
fn idle(used: &Used, k: usize) -> bool {
    k >= MATS && used.get().is_some_and(|u| u >> k & 1 == 0)
}

struct Mats {
    want: Quality,
    lit: bool,
    style: &'static Style,
    mats: Vec<Option<Material>>,
    tex_of: Vec<Texture2D>,
    /// which of the two each one reads
    reads: Vec<(bool, bool)>,
    named: Named,
}

impl Mats {
    /// Stops after every one of them, for a frame to be drawn or not.
    /// `named` are pictures the graphics card has already.
    async fn new(pictures: Option<Arc<Pictures>>, style: &'static Style, mut named: Named, want: Quality, lit: bool, used: Used) -> Mats {
        use macroquad::miniquad::{Comparison, CullFace, PipelineParams, UniformType};
        let low = want == Quality::Low;
        LOW.with(|l| l.set(low));
        let mut get = |n: &str| {
            named
                .entry(n.to_string())
                .or_insert_with(|| {
                    #[cfg(not(target_arch = "wasm32"))]
                    if crate::shaders::checking() {
                        return Texture2D::from_image(&Image::gen_image_color(4, 4, GRAY));
                    }
                    let img = &pictures.as_ref().expect("all pictures are there")[n];
                    if n == "env" {
                        return Texture2D::from_image(img);
                    }
                    let leaves = n.starts_with("plants");
                    let t = upload(img, !leaves && !n.starts_with("props"), if leaves { 1 } else { [2, 4, 4, 8][want as usize] });
                    if leaves || low {
                        // nobody sees the steps between its sizes, and leaves cover each other many times
                        use macroquad::miniquad::MipmapFilterMode;
                        unsafe { get_internal_gl() }.quad_context.texture_set_filter(t.raw_miniquad_id(), FilterMode::Linear, MipmapFilterMode::Nearest);
                    }
                    t
                })
                .clone()
        };
        // (stand-ins, kept until the real ones come)
        let blank = Image::gen_image_color(4, 4, GRAY);
        let (shade, air) = (Texture2D::from_image(&blank), upload(&blank, false, 1));
        shade.set_filter(FilterMode::Nearest);
        let blank_tex = shade.clone();
        let unpacked = |s: &str| s.replacen("void main()", &format!("{UNPACK}void main()"), 1);
        let vs = unpacked(&FOG_VS.replace("varying lowp", "varying highp").replace("v_nrm = normal;", "v_nrm = unpack(normal);"));
        let plants = unpacked(include_str!("look/plants_vs.glsl"));
        let on = format!("#version 100\n{}{}{}", if lit { "#define LIT\n" } else { "" }, if style.snow { "#define SNOWS\n" } else { "" }, if style.noon { "#define NOON\n" } else { "" });
        let on = if style.misty { on + "#define MISTY\n" } else { on };
        let clouds = |s: String| if style.misty { s.replacen("void main()", concat!(include_str!("light/mist.glsl"), "\nvoid main()"), 1) } else { s };
        let [plants, leaf] = [&*plants, include_str!("look/plants_fs.glsl")].map(|s| clouds(s.replacen("#version 100\n", &on, 1)));
        // what glass and water mirror
        let rich = matches!(want, Quality::Rich | Quality::Best);
        let env = rich.then(|| get("env"));
        let make = |set: &str, tex: &[(&str, Texture2D)], extra: &[(&str, Vec4)]| {
            let mut tex = tex.to_vec();
            tex.retain(|t| !lit || t.0 != "Shade");
            if style.lamps && !set.contains("PLANTS") {
                tex.push(("Lamps", air.clone()));
            }
            tex.extend(env.iter().filter(|_| !lit && !set.contains("PLANTS")).map(|t| ("Env", t.clone())));
            let names = ["CamPos", "SunDir", "SunColor", "FogColor", "SunLight", "SkyLight", "YardLight", "Haze"];
            let mut uniforms: Vec<UniformDesc> = names.iter().map(|n| UniformDesc::new(n, UniformType::Float3)).collect();
            uniforms.push(UniformDesc::new("FogRange", UniformType::Float2));
            uniforms.extend(["SunS", "SunT", "SunD", "SunF", "Cfg"].iter().map(|n| UniformDesc::new(n, UniformType::Float4)));
            uniforms.extend(extra.iter().map(|e| UniformDesc::new(e.0, UniformType::Float4)));
            if style.lamps {
                uniforms.push(UniformDesc::new("LampsAt", UniformType::Float4));
            }
            if lit {
                uniforms.extend(crate::light::uniforms());
            }
            let params = MaterialParams {
                pipeline_params: PipelineParams { depth_write: true, depth_test: Comparison::LessOrEqual, cull_face: if set.starts_with("PLANTS") { CullFace::Nothing } else { CullFace::Back }, ..Default::default() },
                uniforms,
                textures: tex.iter().map(|t| t.0.to_string()).collect(),
                ..Default::default()
            };
            // (what the shared light knows of dirt on the ground is not for snow)
            let set = if style.snow && set.contains("GROUND") && !set.contains("WEAR 0.0") { set.split(';').filter(|s| !s.starts_with("WEAR")).collect::<Vec<_>>().join(";") } else { set.to_string() };
            // (what is built stands below the clouds and away from the spray)
            let high = style.misty && ["GROUND", "CRAGGY", "PROPS", "FALLS", "PLANTS"].iter().any(|k| set.contains(k));
            let clouds = |s: String| if high { clouds(s) } else { s };
            let set = clouds(shader(&format!("{}{}{}{}{}{set}", if high { "MISTY;" } else { "" }, if lit { "LIT;" } else { "" }, if style.snow { "SNOWS;" } else if style.lamps { "LAMPS;" } else { "" }, if style.noon { if style.dry { "NOON;SCRUB;" } else { "NOON;" } } else { "" }, match want { Quality::Low => "LOW;", Quality::Plain => "", Quality::Rich => "RICH;", Quality::Best => "RICH;SOFT;" })));
            let (kind, vertex, fragment) = if set.contains("PLANTS") { (crate::light::Kind::LookLeaf, &plants, &*leaf) } else { (crate::light::Kind::Look, &vs, &*set) };
            let new = lit.then(|| crate::light::patch(kind, vertex, fragment));
            let source = new.as_ref().map_or(ShaderSource::Glsl { vertex, fragment }, |n| ShaderSource::Glsl { vertex: &n.0, fragment: &n.1 });
            #[cfg(not(target_arch = "wasm32"))]
            if let ShaderSource::Glsl { vertex, fragment } = &source && crate::shaders::seen(vertex, fragment) {
                return None;
            }
            let m = load_material_small(source, params).map_err(|e| eprintln!("look: material failed ({e:?})")).ok()?;
            for (n, t) in &tex {
                m.set_texture(n, t.clone());
            }
            for (n, v) in extra {
                m.set_uniform(n, *v);
            }
            if lit {
                crate::light::wire(&m);
            }
            Some(m)
        };
        let mut mats = Vec::new();
        let mut tex_of = Vec::new();
        let nums = |p: [f32; 8]| [("P1", Vec4::new(p[0], p[1], p[2], p[3])), ("P2", Vec4::new(p[4], p[5], p[6], p[7]))];
        for d in drawn(style) {
            let Some((set, c, n, p)) = d else {
                mats.push(None);
                tex_of.push(blank_tex.clone());
                continue;
            };
            let tex = if n.is_empty() { Vec::new() } else { vec![("Shade", shade.clone()), ("Nrm", get(n))] };
            let p = nums(p);
            Stop(false).await;
            mats.push(make(set, &tex, if n.is_empty() { &[("Wood", Vec4::ZERO)] } else { &p }));
            tex_of.push(get(c));
        }
        let dirt = format!("{}_all", style.dirt.0);
        // (set for each square while it is drawn)
        let area = Vec4::ONE;
        let even = if style.painted && !low { "EVEN;" } else { "" };
        for (k, (b, scale, mean)) in style.pairs.iter().enumerate() {
            let tex = [("Shade", shade.clone()), ("Map", air.clone())];
            // (hue of the scan, turf; -, bumps, reflections)
            let (set, p) = match k as u8 {
                CLIFF => ("GROUND;CLIFF", [1.144, 0.967, 0.835, 0.0, 0.0, 1.1, 0.5, 0.0]),
                GRASS if style.gold => ("GROUND;WEAR 5.0", [1.03, 1.0, 0.90, 1.0, 0.0, 1.0, 0.3, 0.0]),
                GRASS => ("GROUND;WEAR 5.0", [1.106, 0.994, 0.809, 1.0, 0.0, 1.0, 0.3, 0.0]),
                GRAVEL => ("GROUND;WEAR 6.0", [1.010, 1.002, 0.971, 0.0, 0.0, 1.0, 0.6, 0.0]),
                _ if *b == "concrete" => ("GROUND;WEAR 1.0;SLABS", [1.010, 1.002, 0.971, 0.0, 0.0, 0.65, 0.6, 0.0]),
                _ => ("GROUND;WEAR 0.0", [1.010, 1.002, 0.971, 0.0, 0.0, 1.0, 0.6, 0.0]),
            };
            let [p1, p2] = nums(p);
            let mean = [("Area", area), ("Mean", Vec4::new(style.dirt.2, *mean, style.dirt.1, *scale)), p1, p2];
            // both materials; only the second; far off; with puddles
            for more in ["DRY;", "DRY;ONE;", "FLAT;", if low { "FLAT;WET;" } else { "" }] {
                Stop(false).await;
                mats.push(if idle(&used, mats.len()) { None } else { make(&format!("{even}{more}{set}"), &[tex.as_slice(), &[("TexB", get(&format!("{b}_all")))]].concat(), &mean) });
                tex_of.push(get(&dirt));
            }
        }
        // the first one alone
        let tex = [("Shade", shade.clone()), ("Map", air.clone()), ("TexB", get(&dirt))];
        for more in ["DRY;ONE;ONLYDIRT;", "FLAT;ONLYDIRT;"] {
            let [p1, p2] = nums([1.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.6, 0.0]);
            mats.push(if idle(&used, mats.len()) { None } else { make(&format!("{even}{more}GROUND;WEAR 6.0"), &tex, &[("Area", area), ("Mean", Vec4::new(style.dirt.2, style.dirt.2, style.dirt.1, style.dirt.1)), p1, p2]) });
            tex_of.push(get(&dirt));
        }
        let tex = [("Shade", shade.clone()), ("TexB", get(&format!("{}_all", style.pairs[CLIFF as usize].0)))];
        mats.push(make("FLAT;FARGROUND", &tex, &nums([1.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0])));
        tex_of.push(air.clone());
        let reads = (0..mats.len()).map(|k| (k != Mat::Plants as usize, (MATS..MATS + 18).contains(&k))).collect();
        Mats { want, lit, style, mats, tex_of, reads, named }
    }

    /// Has the driver finish one program: many wait with that until something
    /// is drawn. Nothing of it is seen.
    #[cfg(not(target_arch = "wasm32"))]
    fn warm(&self, k: usize) {
        let Some(m) = self.mats[k].as_ref() else { return };
        set_camera(&Camera3D::default());
        gl_use_material(m);
        let v = small(&Vertex::new2(Vec3::ZERO, Vec2::ZERO, WHITE));
        StaticRanges::small(&[v; 3], &[0, 1, 2], Some(self.tex_of[k].clone())).draw_all();
        gl_use_default_material();
        set_default_camera();
    }
}

/// For `shaders::check`: all materials of every map in both lights and for all
/// presets, the grounds a map does not have too. How many sets there were.
#[cfg(not(target_arch = "wasm32"))]
pub async fn check(told: &mut impl FnMut(String)) -> usize {
    let mut n = 0;
    for leaf in [false, true] {
        caster(leaf);
    }
    for (world, style) in places::styles() {
        // (`Plain` is for browsers, which only have the old light)
        for (want, name, lights) in [(Quality::Low, "LOW", 2), (Quality::Plain, "in a browser", 1), (Quality::Rich, "MEDIUM", 2), (Quality::Best, "ULTRA", 2)] {
            for lit in &[false, true][..lights] {
                let mut f: Making<Mats> = Box::pin(Mats::new(None, style, Named::new(), want, *lit, Used::default()));
                while go_on(&mut f).is_none() {}
                told(format!("{world}, preset {name}, {}", if *lit { "LIGHTING from MEDIUM on" } else { "LIGHTING LOW" }));
                n += 1;
            }
        }
        next_frame().await;
    }
    n
}

impl Look {
    /// `ready` are materials made before.
    async fn new(s: &Scene, mut c: Cooked, ready: Option<Mats>, mut show: Option<Bar>) -> Look {
        let t0 = std::time::Instant::now();
        let (want, sun) = (c.want, c.sun);
        let used: Used = Arc::new(used(&c.packs).into());
        let Mats { lit, mats, mut tex_of, reads, named, .. } = match ready.filter(|m| m.want == want && m.style == s.style) {
            Some(m) => m,
            None => {
                let p = c.pictures.take().unwrap_or_else(|| Arc::new(pictures(s.style, want)));
                let mut f: Making<Mats> = Box::pin(Mats::new(Some(p), s.style, Named::new(), want, LIT.with(|l| l.get()), used.clone()));
                loop {
                    if let Some(m) = go_on(&mut f) {
                        break m;
                    }
                    step(&mut show, 0.88).await;
                }
            }
        };
        c.pictures = None;
        LOW.with(|l| l.set(want == Quality::Low));
        let (axes, size) = (c.light.axes, c.light.size);
        let air = upload(&c.air, false, 1);
        let squares: Vec<Vec4> = s.ground.all().iter().enumerate().map(|(i, g)| Vec4::new(g.lo.x, g.lo.y, g.n as f32 * g.cell, if s.ground.under.is_none() { -1.0 } else { i as f32 })).collect();
        let (n, bytes) = &s.ground.wide_air;
        let wide = upload(&Image { bytes: bytes.clone(), width: *n as u16, height: *n as u16 }, false, 4);
        *tex_of.last_mut().unwrap() = wide;
        // what stands in for each other goes by the same box: kind, x, z
        let mut cells: std::collections::HashMap<(u8, i32, i32), (Vec3, Vec3)> = Default::default();
        step(&mut show, 0.9).await;
        let (mut packs, mut parts) = (Vec::new(), Vec::new());
        for Pack { v, t, mat, square, pieces, up } in c.packs {
            for Packed { runs, near, far, cell } in pieces {
                let (lo, hi) = runs.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |b, r| (b.0.min(r.2), b.1.max(r.3)));
                if let Some(c) = cell {
                    let b = cells.entry(c).or_insert((lo, hi));
                    *b = (b.0.min(lo), b.1.max(hi));
                }
                parts.push((Piece { pack: packs.len(), runs, lo, hi, near, far, mat, square, cell, live: false, by: (lo, hi) }, cell));
            }
            packs.push(up.unwrap_or_else(|| StaticRanges::small(&v, &t, None)).textured(tex_of[mat].clone()));
        }
        let stock = c.stock.into_iter().map(|k| {
            let mut tex = [Mat::Plants, Mat::Rubber].into_iter();
            k.map(|(vertices, indices)| StaticRanges::small(&vertices.iter().map(small).collect::<Vec<_>>(), &indices, Some(tex_of[tex.next().unwrap() as usize].clone())))
        }).collect();
        let woods: Vec<_> = c.woods.into_iter().filter_map(|((x, z), t)| cells.get(&(4, x, z)).map(|b| (b.0, b.1, t))).collect();
        let parts: Vec<Piece> = parts.into_iter().map(|(p, c)| Piece { by: c.map_or(p.by, |c| cells[&c]), ..p }).collect();
        eprintln!("look: {} parts in {}, {:.2} s", parts.len(), packs.len(), t0.elapsed().as_secs_f32());
        let of = |m: Mat| tex_of[m as usize].clone();
        let (leaves, stones) = (of(Mat::Plants), of(Mat::Rock));
        let lamps = (s.style.lamps && !s.kit.lamps.is_empty()).then(|| {
            let (img, at) = lamps(&s.kit.lamps);
            let t = Texture2D::from_image(&img);
            t.set_filter(FilterMode::Linear);
            (t, at)
        });
        let mut look = Look { sets: [None, None], used, style: s.style, packs, parts, named, air, lamps, tex_of, shade: None, cast: [None, None], sun, want, axes, size, squares, stock, stand: woods.len(), woods, leaves, stones, light: Arc::new(c.light), garden: Default::default(), grown: false, bare: 0, turf: Default::default() };
        look.put(lit, mats, reads);
        look
    }

    /// Takes in one of the two sets of materials.
    fn put(&mut self, lit: bool, mats: Vec<Option<Material>>, reads: Vec<(bool, bool)>) {
        for (m, (a, b)) in mats.iter().zip(reads).filter_map(|(m, r)| Some((m.as_ref()?, r))) {
            if a && !lit {
                let shade = self.shade.get_or_insert_with(|| {
                    let t = Texture2D::from_image(&self.light.img);
                    t.set_filter(FilterMode::Nearest);
                    t
                });
                m.set_texture("Shade", shade.clone());
            }
            if b {
                m.set_texture("Map", self.air.clone());
            }
            if let (true, Some(l)) = (a, &self.lamps) {
                m.set_texture("Lamps", l.0.clone());
            }
        }
        let wants = drawn(self.style);
        if lit && mats.iter().enumerate().any(|(k, m)| m.is_none() && !idle(&self.used, k) && wants.get(k).is_none_or(|w| w.is_some())) {
            eprintln!("look: the old light stays");
            self.sets[1] = Some(Vec::new());
            return;
        }
        self.sets[lit as usize] = Some(mats);
    }

    /// The set to draw with. The other one is made if the setting changed.
    fn choose(&mut self, lit: bool) -> usize {
        for lit in [lit, false] {
            if self.sets[lit as usize].is_none() {
                let mut f: Making<Mats> = Box::pin(Mats::new(None, self.style, self.named.clone(), self.want, lit, self.used.clone()));
                let m = loop {
                    if let Some(m) = go_on(&mut f) {
                        break m;
                    }
                };
                self.put(lit, m.mats, m.reads);
            }
            if self.sets[lit as usize].as_ref().is_some_and(|s| !s.is_empty()) {
                return lit as usize;
            }
        }
        0
    }
}

/// A map another thread is working on.
#[cfg(not(target_arch = "wasm32"))]
struct Job {
    world: String,
    style: &'static Style,
    want: Quality,
    /// there before the rest
    scans: std::sync::mpsc::Receiver<Arc<Pictures>>,
    used: Used,
    made: std::thread::JoinHandle<(Arc<places::Place>, Arc<Scene>, Cooked)>,
}
#[cfg(not(target_arch = "wasm32"))]
static JOB: std::sync::Mutex<Option<Job>> = std::sync::Mutex::new(None);

/// This thread and those it starts only get what the others leave.
#[cfg(not(target_arch = "wasm32"))]
fn stand_back() {
    #[cfg(target_os = "linux")]
    {
        unsafe extern "C" {
            fn nice(by: i32) -> i32;
        }
        // (on Linux it counts for the thread, not for the program)
        unsafe { nice(10) };
    }
}

/// Begin to make a map that is drawn this way while other things go on;
/// `places::enter` takes it.
#[cfg(not(target_arch = "wasm32"))]
pub fn early(world: &str, sun: Vec3) {
    let mut job = JOB.lock().unwrap();
    if job.is_some() || !places::to_make(world) {
        return;
    }
    let (name, want, style) = (world.to_string(), wanted(), places::style(world));
    let (send, got) = std::sync::mpsc::channel();
    let known = Used::default();
    let tell = known.clone();
    let made = std::thread::spawn(move || {
        crate::cores::all();
        stand_back();
        let scans = std::thread::spawn(move || {
            let _ = send.send(Arc::new(pictures(style, want)));
        });
        let p = phase("  plan");
        let plan = places::plan(&name);
        drop(p);
        let scene = SCENE.with(|s| s.borrow_mut().take()).expect("a map with a scene").0;
        let (place, cooked) = std::thread::scope(|t| {
            let place = t.spawn(|| { let _p = phase("  collision"); places::build(&name, plan) });
            let _p = phase("  cook");
            let cooked = cook(&scene, sun, want, || None);
            let _ = tell.set(used(&cooked.packs));
            (place.join().unwrap(), cooked)
        });
        scans.join().unwrap();
        (place, scene, cooked)
    });
    *job = Some(Job { world: world.to_string(), style, want, scans: got, used: known, made });
}

/// The materials while the map is on its way.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
enum Coming {
    #[default]
    Nothing,
    Some(Making<Mats>),
    /// and how many of them are warm
    All(Mats, usize),
}

#[cfg(not(target_arch = "wasm32"))]
impl Coming {
    /// Makes one step; true if there was nothing to do.
    fn step(&mut self) -> bool {
        match self {
            Coming::Nothing => {
                let scans = JOB.lock().unwrap().as_ref().and_then(|j| Some((j.scans.try_recv().ok()?, j.style, j.want, j.used.clone())));
                let Some((p, style, want, used)) = scans else { return true };
                *self = Coming::Some(Box::pin(Mats::new(Some(p), style, Named::new(), want, LIT.with(|l| l.get()), used)));
            }
            Coming::Some(f) => {
                if let Some(m) = go_on(f) {
                    *self = Coming::All(m, 0);
                }
            }
            Coming::All(m, k) if *k < m.mats.len() => {
                m.warm(*k);
                *k += 1;
            }
            _ => return true,
        }
        false
    }

    fn done(self) -> Option<Mats> {
        match self {
            Coming::Nothing => None,
            Coming::Some(mut f) => loop {
                if let Some(m) = go_on(&mut f) {
                    break Some(m);
                }
            },
            Coming::All(m, _) => Some(m),
        }
    }
}

/// Whether the map begun with `early` is there, or there is none.
#[cfg(not(target_arch = "wasm32"))]
pub fn finished() -> bool {
    JOB.lock().unwrap().as_ref().is_none_or(|j| j.made.is_finished())
}

/// The same for the menu, which goes on; once in every frame.
#[cfg(not(target_arch = "wasm32"))]
pub fn ready() -> bool {
    let begin = std::time::Instant::now();
    let mut c = COMING.with(|c| c.take());
    let mut idle = false;
    while !idle && begin.elapsed().as_millis() < 12 {
        idle = c.step();
    }
    COMING.with(|k| k.replace(c));
    idle && finished()
}

/// Whether this one is being made.
#[cfg(not(target_arch = "wasm32"))]
pub fn coming(world: &str) -> bool {
    JOB.lock().unwrap().as_ref().is_some_and(|j| j.world == world)
}

/// Shows a progress bar until the map begun with `early` is there; makes its
/// materials in the meantime. Another map than `world` is dropped.
#[cfg(not(target_arch = "wasm32"))]
pub async fn arrive(world: &str) {
    if JOB.lock().unwrap().take_if(|j| j.world != world).is_some() {
        COMING.with(|c| c.take());
    }
    let begin = std::time::Instant::now();
    let mut c = COMING.with(|c| c.take());
    while !finished() {
        let idle = c.step();
        // (nobody knows how long it takes; the last part is for the graphics card)
        loading("LOADING WORLD", 0.85 * (1.0 - (-begin.elapsed().as_secs_f32() * 1.2).exp()));
        next_frame().await;
        if idle {
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
    }
    COMING.with(|k| k.replace(c));
}

/// The map begun with `early`, if it is this one.
pub fn arrived(_world: &str) -> Option<Arc<places::Place>> {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(job) = JOB.lock().unwrap().take_if(|j| j.world == _world) {
        let (place, scene, mut cooked) = job.made.join().ok()?;
        // (nobody has begun the materials yet)
        cooked.pictures = job.scans.try_recv().ok();
        SCENE.with(|s| *s.borrow_mut() = Some((scene, None)));
        COOKED.with(|c| *c.borrow_mut() = Some(cooked));
        return Some(place);
    }
    None
}

/// Grass that would be seen by now is still being made.
#[cfg(not(target_arch = "wasm32"))]
pub fn growing() -> bool {
    SCENE.with(|s| s.borrow().as_ref().and_then(|s| s.1.as_ref()).is_some_and(|l| l.bare > 0))
}

/// Side of a square of grass.
const S: f32 = 20.0;

/// A square of grass before the graphics card has it.
struct Bed {
    v: Vec<SmallVertex>,
    /// leaves, the ones only seen close by last, and how many are seen from afar
    t: Vec<u16>,
    n: i32,
    rocks: Vec<u16>,
    lo: Vec3,
    hi: Vec3,
}

impl Bed {
    fn new(s: &Scene, light: &shade::Lit, q: (i32, i32)) -> Option<Bed> {
        Bed::lit(Bed::grown(s, q), light)
    }

    fn grown(s: &Scene, q: (i32, i32)) -> Kit {
        let mut k = Kit::new();
        k.sheet = s.kit.sheet;
        if let Some(grow) = &s.grass {
            grow(&mut k, &s.ground, vec2(q.0 as f32, q.1 as f32) * S, S);
        }
        k
    }

    fn lit(k: Kit, light: &shade::Lit) -> Option<Bed> {
        if k.t.is_empty() || k.v.len() >= 65_536 {
            return None;
        }
        let (lo, hi) = k.v.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |b, v| (b.0.min(v.position), b.1.max(v.position)));
        let mut v = k.v;
        for c in &mut v {
            if c.normal.w == 0.0 {
                c.normal.w = light.lit(c.position);
            }
        }
        let v: Vec<SmallVertex> = v.iter().map(small).collect();
        // (what is only seen close by comes last)
        let of = |r: usize| k.t.iter().filter(move |t| r == if t.mat != Mat::Plants { 2 } else { (t.reach == 2) as usize }).flat_map(|t| t.i).map(|i| i as u16).collect::<Vec<u16>>();
        let (mut t, more, rocks) = (of(0), of(1), of(2));
        let n = t.len() as i32;
        t.extend(&more);
        Some(Bed { v, t, n, rocks, lo, hi })
    }

    fn upload(self, leaves: &Texture2D, stones: &Texture2D) -> Turf {
        let rocks = (!self.rocks.is_empty()).then(|| StaticRanges::small(&self.v, &self.rocks, Some(stones.clone())));
        (StaticRanges::small(&self.v, &self.t, Some(leaves.clone())), rocks, self.n, self.t.len() as i32, self.lo, self.hi)
    }
}

/// Makes squares of grass on another thread while the game goes on: one takes
/// longer than a frame may.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Garden {
    work: Option<Gardener>,
    asked: Vec<(i32, i32)>,
}

#[cfg(not(target_arch = "wasm32"))]
struct Gardener {
    ask: std::sync::mpsc::Sender<(i32, i32)>,
    made: std::sync::mpsc::Receiver<((i32, i32), Option<Bed>)>,
    thread: std::thread::JoinHandle<()>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Garden {
    /// Once a frame: a square that is ready. `soon` are those still to make,
    /// the most urgent first.
    fn next(&mut self, scene: &Arc<Scene>, light: &Arc<shade::Lit>, soon: &[(i32, i32)]) -> Option<((i32, i32), Option<Bed>)> {
        let done = self.work.as_ref().and_then(|w| w.made.try_recv().ok());
        if let Some((q, _)) = &done {
            self.asked.retain(|a| a != q);
        }
        for q in soon {
            if self.asked.len() >= 2 {
                break;
            }
            if self.asked.contains(q) || done.as_ref().is_some_and(|d| d.0 == *q) {
                continue;
            }
            let work = self.work.get_or_insert_with(|| {
                let (scene, light) = (scene.clone(), light.clone());
                let ((ask, asked), (give, made)) = (std::sync::mpsc::channel(), std::sync::mpsc::channel());
                let thread = std::thread::spawn(move || {
                    crate::cores::all();
                    for q in asked {
                        if give.send((q, Bed::new(&scene, &light, q))).is_err() {
                            break;
                        }
                    }
                });
                Gardener { ask, made, thread }
            });
            if work.ask.send(*q).is_ok() {
                self.asked.push(*q);
            }
        }
        done
    }

    /// Nothing of the scene is in use any more, and what was begun is gone.
    fn stop(&mut self) {
        self.asked.clear();
        if let Some(Gardener { ask, made, thread }) = self.work.take() {
            drop((ask, made));
            let _ = thread.join();
        }
    }
}

/// (else an edit right after a new look would find the scene still in use)
#[cfg(not(target_arch = "wasm32"))]
impl Drop for Garden {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The same without threads: in two frames.
#[cfg(target_arch = "wasm32")]
#[derive(Default)]
struct Garden(Option<((i32, i32), Kit)>);

#[cfg(target_arch = "wasm32")]
impl Garden {
    fn next(&mut self, scene: &Scene, light: &shade::Lit, soon: &[(i32, i32)]) -> Option<((i32, i32), Option<Bed>)> {
        if let Some((q, k)) = self.0.take() {
            return Some((q, Bed::lit(k, light)));
        }
        self.0 = soon.first().map(|q| (*q, Bed::grown(scene, *q)));
        None
    }

    fn stop(&mut self) {
        self.0 = None;
    }
}

/// What to draw first, in one number: (what has holes, how far, buffer, place in it).
fn order(holes: bool, far: usize, p: &Piece) -> u64 {
    (holes as u64) << 63 | (far as u64).min(0x7ff) << 52 | (p.pack as u64) << 31 | p.runs[0].0 as u64
}

/// What to draw of the pieces of one buffer, in few calls.
fn join(of: &[(bool, f32, &Piece)], sees: impl Fn(Vec3, Vec3) -> bool, runs: &mut Vec<(i32, i32)>) {
    runs.clear();
    for (_, _, p) in of {
        for r in p.runs.iter().filter(|r| p.runs.len() == 1 || sees(r.2, r.3)) {
            match runs.last_mut() {
                // (a few hidden ones cost less than one more call)
                Some(l) if (0..=if p.runs[0].0 < l.0 + l.1 { RUN as i32 } else { 0 }).contains(&(r.0 - l.0 - l.1)) => l.1 = r.0 + r.1 - l.0,
                _ => runs.push((r.0, r.1)),
            }
        }
    }
}

const CAST_VS: &str = "#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying highp vec2 uv;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    // mountains further off than the picture is deep throw shadows too
    gl_Position.z = clamp(gl_Position.z, -0.999, 0.999);
    uv = texcoord + (color0.xy + normal.xy) * 0.0;
}";
const CAST_FS: &str = "#version 100
precision highp float;
varying highp vec2 uv;
uniform sampler2D Texture;
void main() {
#ifdef LEAF
    if (texture2D(Texture, uv).a < 0.4) discard;
#endif
    gl_FragColor = vec4(1.0);
}";

fn caster(leaf: bool) -> Material {
    use macroquad::miniquad::{Comparison, PipelineParams};
    let params = MaterialParams { pipeline_params: PipelineParams { depth_write: true, depth_test: Comparison::LessOrEqual, ..Default::default() }, ..Default::default() };
    let fs = if leaf { CAST_FS.replacen("\n", "\n#define LEAF\n", 1) } else { CAST_FS.into() };
    load_material_small(ShaderSource::Glsl { vertex: CAST_VS, fragment: &fs }, params).expect("a plain shader")
}

/// What throws shadows, for the picture `job` of light.rs.
pub fn cast(cam: Vec3, reach: f32, job: usize, lit: &crate::light::Lit, sees: impl Fn(Vec3, Vec3) -> bool) {
    SCENE.with(|s| {
        let mut s = s.borrow_mut();
        let Some((_, Some(look))) = s.as_mut() else { return };
        for (k, m) in look.cast.iter_mut().enumerate() {
            m.get_or_insert_with(|| caster(k == 1));
        }
        let low = look.want == Quality::Low;
        // the picture of the whole map stays: all of it as from the same distance
        let far = |lo: Vec3, hi: Vec3| if job == 2 { 110.0 } else { cam.distance(cam.clamp(lo, hi)).max([0.0, 30.0, 0.0, 30.0][job]) };
        let leaves = Mat::Plants as usize;
        let mut seen: Vec<(bool, f32, &Piece)> = look
            .parts
            .iter()
            .filter(|p| sees(p.lo, p.hi))
            .map(|p| (p.mat == leaves, far(p.by.0, p.by.1) / if low { reach.min(1.0) * if p.mat == leaves { 0.3 } else { 0.6 } } else { reach.min(1.35) }, p))
            .filter(|(_, d, p)| *d >= p.near && *d < p.far)
            .collect();
        seen.sort_by_cached_key(|(holes, _, p)| order(*holes, 0, p));
        let (mut on, mut runs) = (None, Vec::new());
        for of in seen.chunk_by(|a, b| a.2.pack == b.2.pack) {
            join(of, &sees, &mut runs);
            if on != Some(of[0].0) && !runs.is_empty() {
                on = Some(of[0].0);
                gl_use_material(look.cast[of[0].0 as usize].as_ref().unwrap());
            }
            if !runs.is_empty() {
                look.packs[of[0].2.pack].draw(&runs);
            }
        }
        let k = if low { reach.min(1.0) * 0.3 } else { reach.min(1.35) };
        for part in [1, 0] {
            gl_use_material(look.cast[1 - part].as_ref().unwrap());
            for (at, which, _) in look.woods.iter().filter(|w| far(w.0, w.1) < kit::WOOD_NEAR * k && sees(w.0, w.1)).flat_map(|w| &w.2) {
                let (p, h) = (at.w_axis.truncate(), at.y_axis.y * TALL[kind_of(*which)]);
                if sees(p - vec3(h, 0.5, h) * 0.45, p + vec3(h * 0.45, h * 1.1, h * 0.45)) {
                    unsafe { get_internal_gl() }.quad_gl.push_model_matrix(*at);
                    look.stock[*which][part].draw_all();
                    unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
                }
            }
        }
        if let Some(m) = &lit.solid {
            gl_use_material(m);
        }
    })
}

/// Draw the map; false if there is none.
pub fn draw(cam: Vec3, reach: f32, l: &places::Light, lit: &crate::light::Lit, sees: impl Fn(Vec3, Vec3) -> bool) -> bool {
    let want = wanted();
    let low = want == Quality::Low;
    SCENE.with(|s| {
        let mut s = s.borrow_mut();
        let Some((scene, look)) = s.as_mut() else { return false };
        if look.as_ref().is_none_or(|k| k.sun != l.sun || k.want != want) {
            *look = None;
            // (without a bar it never waits)
            let made = ::core::pin::pin!(async {
                #[cfg(not(target_arch = "wasm32"))]
                let cooked = cook(scene, l.sun, want, || Some(Arc::new(pictures(scene.style, want))));
                #[cfg(target_arch = "wasm32")]
                let cooked = cook(scene, l.sun, want, &mut None).await;
                Look::new(scene, cooked, None, None).await
            }).poll(&mut ::core::task::Context::from_waker(::core::task::Waker::noop()));
            let ::core::task::Poll::Ready(made) = made else { return false };
            *look = Some(made);
        }
        set_light(lit.active());
        let look = look.as_mut().unwrap();
        let set = look.choose(lit.active());
        let mats = look.sets[set].as_ref().unwrap();
        let day = if l.night { 0.07 } else { 1.0 };
        let haze = l.haze * l.haze;
        let lights = [
            ("SunLight", l.sun_col * l.sun_col * vec3(1.0, 0.955, 0.87) * 2.15 * day),
            ("SkyLight", vec3(0.30, 0.42, 0.62) * Vec3::ONE.lerp(haze * 1.6, 0.4) * (0.13 + 0.87 * day)),
            ("YardLight", vec3(0.20, 0.175, 0.145) * (0.1 + 0.9 * day)),
            ("Haze", haze),
        ];
        for (k, m) in mats.iter().enumerate().filter_map(|(k, m)| Some((k, m.as_ref()?))) {
            if k != Mat::Plants as usize {
                for (n, v) in lights {
                    m.set_uniform(n, v);
                }
            } else {
                // (what was drawn last leaves its uniforms behind: the sun of one tree)
                m.set_uniform("Wood", Vec4::ZERO);
            }
            if let (true, Some(at)) = (k != Mat::Plants as usize, look.lamps.as_ref().map(|t| t.1)) {
                m.set_uniform("LampsAt", at.truncate().extend(lit_lamps(l.sun, l.night)));
            }
            if set == 1 {
                lit.apply(m);
            }
            m.set_uniform("CamPos", cam);
            m.set_uniform("SunDir", l.sun.normalize());
            m.set_uniform("SunColor", l.sun_col);
            m.set_uniform("FogColor", l.haze);
            m.set_uniform("FogRange", l.fog);
            m.set_uniform("SunS", look.axes[0]);
            m.set_uniform("SunT", look.axes[1]);
            m.set_uniform("SunD", look.axes[2]);
            m.set_uniform("SunF", look.axes[3]);
            m.set_uniform("Cfg", Vec4::new(l.night as u8 as f32, l.time % 1000.0, look.size, 0.0));
        }
        let mut seen: Vec<(bool, f32, &Piece)> = look
            .parts
            .iter()
            .map(|p| (p.mat == Mat::Plants as usize, cam.distance(cam.clamp(p.by.0, p.by.1)) / if low { reach.min(1.0) * if p.mat == Mat::Plants as usize { 0.3 } else { 0.6 } } else { reach.min(1.35) }, p))
            .filter(|(_, d, p)| *d >= p.near && *d < p.far && sees(p.lo, p.hi))
            // (loose things are smaller than a dot there)
            .filter(|(_, d, p)| !low || p.mat != Mat::Props as usize || *d < 150.0)
            .collect();
        // near ones first, they hide the rest, but whole buffers at a time; what has holes last
        let band = |d: f32| [12.0, 40.0, 130.0].iter().filter(|b| d > **b).count();
        seen.sort_by_cached_key(|(holes, d, p)| order(*holes, if *holes { ((d + 4.0).ln() * 8.0) as usize } else { band(*d) }, p));
        let mut on = (usize::MAX, 0);
        let mut runs: Vec<(i32, i32)> = Vec::new();
        for of in seen.chunk_by(|a, b| a.2.pack == b.2.pack) {
            let p = of[0].2;
            let Some(m) = &mats[p.mat] else { continue };
            join(of, &sees, &mut runs);
            if runs.is_empty() {
                continue;
            }
            if on != (p.mat, p.square) {
                on = (p.mat, p.square);
                if (MATS..MATS + 18).contains(&p.mat) {
                    m.set_uniform("Area", look.squares[p.square]);
                }
                gl_use_material(m);
            }
            look.packs[p.pack].draw(&runs);
        }
        // grass around the camera
        if scene.grass.is_some() {
            let far = if low { 26.0 * reach.min(1.0) } else { 52.0 * reach.min(1.35) };
            let wide = far + S;
            let high = cam.y - scene.ground.at(cam.x, cam.z);
            let c = |v: f32| (v / S).floor() as i32;
            let mut near: Vec<(f32, (i32, i32))> = (c(cam.x - wide)..=c(cam.x + wide)).flat_map(|x| (c(cam.z - wide)..=c(cam.z + wide)).map(move |z| (x, z))).filter_map(|(x, z)| {
                let lo = vec2(x as f32, z as f32) * S;
                let q = vec2(cam.x, cam.z);
                let d = q.distance(q.clamp(lo, lo + S));
                (d < wide && high < wide * 1.5).then_some((d, (x, z)))
            }).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            // made before they come close enough to be seen
            let soon = near.iter().map(|n| n.1).filter(|q| !look.turf.contains_key(q));
            // (the first picture has some at once)
            if !std::mem::replace(&mut look.grown, true) {
                for q in soon.take(12).collect::<Vec<_>>() {
                    let bed = Bed::new(scene, &look.light, q);
                    look.turf.insert(q, bed.map(|b| b.upload(&look.leaves, &look.stones)));
                }
            } else {
                let soon: Vec<(i32, i32)> = soon.collect();
                if let Some((q, bed)) = look.garden.next(scene, &look.light, &soon) {
                    look.turf.insert(q, bed.map(|b| b.upload(&look.leaves, &look.stones)));
                }
            }
            if look.turf.len() > 220 {
                look.turf.retain(|q, _| near.iter().any(|n| n.1 == *q));
            }
            near.retain(|n| n.0 < far && high < far * 1.5);
            look.bare = near.iter().filter(|n| !look.turf.contains_key(&n.1)).count();
            for mat in [Mat::Rock, Mat::Plants] {
                let Some(m) = mats[mat as usize].as_ref() else { continue };
                gl_use_material(m);
                for (d, q) in &near {
                    let Some(Some((leaves, stones, some, all, lo, hi))) = look.turf.get(q) else { continue };
                    if !sees(*lo, *hi) {
                        continue;
                    }
                    if mat == Mat::Plants {
                        let n = if *d < far * 0.45 { *all } else { *some };
                        if n > 0 {
                            leaves.draw(&[(0, n)]);
                        }
                    } else if let Some(s) = stones.as_ref().filter(|_| *d < far * 0.6) {
                        s.draw_all();
                    }
                }
            }
        }
        // trees close by
        let k = if low { reach.min(1.0) * 0.3 } else { reach.min(1.35) };
        let near: Vec<&(Mat4, usize, f32)> = look.woods.iter().filter(|w| cam.distance(cam.clamp(w.0, w.1)) < kit::WOOD_NEAR * k && sees(w.0, w.1)).flat_map(|w| &w.2).filter(|t| {
            let (p, h) = (t.0.w_axis.truncate(), t.0.y_axis.y * TALL[kind_of(t.1)]);
            sees(p - vec3(h, 0.5, h) * 0.45, p + vec3(h * 0.45, h * 1.1, h * 0.45))
        }).collect();
        for (part, mat) in [(1, Mat::Rubber), (0, Mat::Plants)] {
            let Some(m) = mats[mat as usize].as_ref().filter(|_| !near.is_empty()) else { continue };
            for (at, which, sun) in &near {
                if part == 0 {
                    m.set_uniform("Wood", Vec4::new(*sun, 1.0, 0.0, 0.0));
                }
                gl_use_material(m);
                unsafe { get_internal_gl() }.quad_gl.push_model_matrix(*at);
                look.stock[*which][part].draw_all();
                unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
            }
            if part == 0 {
                m.set_uniform("Wood", Vec4::ZERO);
            }
        }
        gl_use_default_material();
        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light::{Kind, patch};

    /// The shared light finds the place where it takes over, and nothing asks
    /// for the shadows worked out beforehand any more.
    #[test]
    fn the_shared_light_takes_over() {
        for (set, ..) in DRAWN.iter().filter(|d| d.0 != "PLANTS") {
            let old = shader(&format!("LIT;RICH;{set}"));
            let (_, fs) = patch(Kind::Look, &FOG_VS, &old);
            assert!(fs.contains("lt_shade(c") && fs.contains("#define LIT\n") && !fs.contains("sunlit(wpos"), "{set}");
        }
        let (_, fs) = patch(Kind::LookLeaf, include_str!("look/plants_vs.glsl"), include_str!("look/plants_fs.glsl"));
        assert!(fs.contains("lt_view(mix(col"));
    }
}
