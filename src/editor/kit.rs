//! The catalogue: everything that can be put on a map. What it looks like is
//! in `places/custom.rs`. Numbers of kinds, styles and colours are written to
//! files, so they are never used again for something else.

pub struct Kind {
    pub id: u8,
    pub name: &'static str,
    pub group: usize,
    /// width, height, depth in decimetres: to begin with, least, most
    pub size: [u16; 3],
    pub min: [u16; 3],
    pub max: [u16; 3],
    pub styles: &'static [&'static str],
    /// to begin with, least, most
    pub count: (u8, u8, u8),
    /// what `count` counts; empty if nothing
    pub counts: &'static str,
    pub color: u8,
}

pub const GROUPS: [&str; 6] = ["BUILDINGS", "WALLS", "OBSTACLES", "INDUSTRY", "NATURE", "VEHICLES AND PROPS"];

pub const HALL: u8 = 1;
pub const HOUSE: u8 = 2;
pub const TOWER: u8 = 3;
pub const RUIN: u8 = 4;
pub const BARN: u8 = 5;
pub const CABIN: u8 = 6;
pub const WALL: u8 = 10;
pub const FENCE: u8 = 11;
pub const GATEWAY: u8 = 12;
pub const CONTAINER: u8 = 20;
pub const BLOCK: u8 = 21;
pub const RAMP: u8 = 22;
pub const TUNNEL: u8 = 23;
pub const BRIDGE: u8 = 24;
pub const HOOP: u8 = 25;
pub const PIPE: u8 = 30;
pub const POLE: u8 = 31;
pub const CRANE: u8 = 32;
pub const LAMP: u8 = 33;
pub const MAST: u8 = 34;
pub const TANK: u8 = 35;
pub const TREE: u8 = 40;
pub const FIR: u8 = 41;
pub const BUSH: u8 = 42;
pub const BOULDER: u8 = 44;
pub const CAR: u8 = 50;
pub const TIPPER: u8 = 51;
pub const DUMPER: u8 = 52;
pub const LOADER: u8 = 53;
pub const DIGGER: u8 = 54;
pub const WAGON: u8 = 55;
pub const BOAT: u8 = 56;
pub const BARREL: u8 = 60;
pub const TYRES: u8 = 61;
pub const BARRIER: u8 = 62;

#[allow(clippy::too_many_arguments)]
const fn k(id: u8, name: &'static str, group: usize, size: [u16; 3], min: [u16; 3], max: [u16; 3], styles: &'static [&'static str], count: (u8, u8, u8), counts: &'static str, color: u8) -> Kind {
    Kind { id, name, group, size, min, max, styles, count, counts, color }
}

/// Something there is in one size only.
const fn one(id: u8, name: &'static str, group: usize, size: [u16; 3], styles: &'static [&'static str], color: u8) -> Kind {
    k(id, name, group, size, size, size, styles, NONE, "", color)
}

const NONE: (u8, u8, u8) = (0, 0, 0);

pub const KINDS: &[Kind] = &[
    k(HALL, "HALL", 0, [200, 90, 360], [80, 45, 80], [500, 250, 1200], &["OPEN ENDS", "CLOSED", "OPEN SIDES"], (6, 2, 20), "BAYS", 1),
    k(HOUSE, "HOUSE", 0, [90, 75, 110], [60, 45, 60], [180, 160, 300], &["TIMBER", "PLASTER", "BRICK"], NONE, "", 8),
    k(TOWER, "STONE TOWER", 0, [100, 180, 100], [60, 60, 60], [240, 500, 240], &["ROUND", "SQUARE", "RUINED"], NONE, "", 0),
    k(RUIN, "BARE BUILDING", 0, [180, 140, 240], [80, 35, 80], [600, 600, 800], &["FRAME", "HALF WALLED", "WALLED"], (4, 1, 12), "FLOORS", 0),
    k(BARN, "BARN", 0, [70, 65, 90], [55, 50, 50], [160, 120, 300], &["TIMBER", "STONE"], NONE, "", 7),
    one(CABIN, "SITE CABIN", 0, [61, 28, 25], &["OFFICE", "STORE"], 6),
    k(WALL, "WALL", 1, [120, 40, 5], [10, 5, 2], [600, 250, 30], &["CONCRETE", "BRICK", "STONE"], (0, 0, 12), "OPENINGS", 0),
    k(FENCE, "FENCE", 1, [160, 11, 2], [20, 8, 1], [1000, 25, 6], &["WOOD", "DRY STONE"], NONE, "", 7),
    k(GATEWAY, "ARCHWAY", 1, [80, 70, 12], [30, 28, 5], [300, 300, 150], &["CONCRETE", "BRICK", "STONE"], NONE, "", 0),
    k(CONTAINER, "CONTAINER", 2, [24, 26, 122], [24, 26, 61], [24, 26, 122], &["SHUT", "OPEN BOTH ENDS", "OPEN ONE END"], (1, 1, 5), "STACKED", 4),
    k(BLOCK, "BLOCK", 2, [40, 40, 40], [3, 3, 3], [600, 600, 600], &["CONCRETE", "WOOD", "STEEL", "BRICK"], NONE, "", 0),
    k(RAMP, "RAMP", 2, [60, 30, 120], [10, 3, 10], [400, 300, 800], &["CONCRETE", "WOOD", "STEEL"], NONE, "", 0),
    k(TUNNEL, "TUNNEL", 2, [60, 60, 240], [25, 25, 20], [200, 200, 1200], &["ROUND", "SQUARE", "CORRUGATED"], NONE, "", 0),
    k(BRIDGE, "BRIDGE", 2, [60, 80, 500], [20, 25, 80], [200, 500, 2000], &["BEAMS", "ARCHES", "TRUSS"], (4, 1, 16), "SPANS", 0),
    k(HOOP, "HOOP", 2, [50, 65, 4], [20, 24, 2], [300, 400, 10], &["ROUND", "HEXAGON"], NONE, "", 5),
    k(PIPE, "PIPE", 3, [12, 45, 300], [3, 6, 20], [50, 250, 1200], &["ON POSTS", "HOLLOW"], (5, 2, 24), "POSTS", 1),
    k(POLE, "POLE", 3, [3, 90, 3], [1, 10, 1], [15, 400, 15], &["STEEL", "WOOD", "STRIPED"], (0, 0, 4), "CROSS ARMS", 1),
    k(CRANE, "CRANE", 3, [400, 420, 16], [200, 150, 12], [700, 900, 30], &["TOWER CRANE"], NONE, "", 5),
    k(LAMP, "LAMP", 3, [16, 100, 4], [16, 40, 4], [16, 250, 4], &[], NONE, "", 1),
    k(MAST, "MAST", 3, [30, 350, 30], [10, 60, 10], [100, 1000, 100], &["LATTICE", "PYLON"], NONE, "", 1),
    k(TANK, "TANK", 3, [100, 100, 100], [20, 20, 20], [500, 500, 500], &["TANK", "SILO", "COOLING TOWER"], NONE, "", 3),
    k(TREE, "TREE", 4, [60, 110, 60], [20, 46, 20], [140, 260, 140], &[], NONE, "", 0),
    k(FIR, "FIR", 4, [50, 140, 50], [10, 25, 10], [110, 300, 110], &[], NONE, "", 0),
    k(BUSH, "BUSH", 4, [18, 20, 18], [8, 8, 8], [40, 44, 40], &[], NONE, "", 0),
    k(BOULDER, "ROCK", 4, [24, 15, 24], [6, 4, 6], [140, 90, 140], &[], NONE, "", 0),
    one(CAR, "CAR", 5, [18, 15, 41], &["SHORT", "LONG", "VAN"], 6),
    one(TIPPER, "TIPPER", 5, [25, 34, 90], &["LOADED", "EMPTY"], 12),
    one(DUMPER, "DUMPER", 5, [40, 42, 95], &["LOADED", "EMPTY"], 5),
    one(LOADER, "WHEEL LOADER", 5, [29, 34, 84], &[], 5),
    one(DIGGER, "DIGGER", 5, [29, 50, 95], &[], 5),
    one(WAGON, "HOPPER WAGON", 5, [28, 34, 122], &["FULL", "EMPTY"], 13),
    one(BOAT, "ROWING BOAT", 5, [16, 6, 44], &[], 6),
    one(BARREL, "BARREL", 5, [7, 9, 7], &[], 6),
    k(TYRES, "TYRES", 5, [9, 3, 9], [9, 3, 9], [9, 3, 9], &[], (4, 1, 12), "STACKED", 2),
    one(BARRIER, "BARRIER", 5, [16, 11, 5], &["CONCRETE", "STRIPED"], 3),
];

pub const COLORS: [(&str, [f32; 3]); 16] = [
    ("CONCRETE", [0.60, 0.59, 0.56]),
    ("STEEL", [0.48, 0.50, 0.52]),
    ("DARK", [0.16, 0.17, 0.19]),
    ("WHITE", [0.88, 0.87, 0.84]),
    ("RED", [0.62, 0.15, 0.11]),
    ("YELLOW", [0.88, 0.62, 0.10]),
    ("BLUE", [0.13, 0.29, 0.52]),
    ("WOOD", [0.46, 0.33, 0.21]),
    ("CREAM", [0.84, 0.76, 0.60]),
    ("GLASS", [0.33, 0.42, 0.48]),
    ("BRICK", [0.52, 0.27, 0.19]),
    ("GREEN", [0.20, 0.38, 0.22]),
    ("ORANGE", [0.80, 0.36, 0.08]),
    ("RUST", [0.42, 0.24, 0.15]),
    ("SAND", [0.76, 0.64, 0.46]),
    ("TURQUOISE", [0.16, 0.48, 0.48]),
];

pub fn kind(id: u8) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.id == id)
}

/// Trees and boulders: many of them, placed by the brush and by the landscape.
pub fn is_plant(id: u8) -> bool {
    (TREE..=BOULDER).contains(&id)
}

/// Keeps its proportions: only as a whole smaller or larger.
pub fn whole(id: u8) -> bool {
    is_plant(id) || kind(id).is_some_and(|k| k.group == 5) || id == CABIN
}

/// A new thing of a kind as the catalogue has it.
pub fn fresh(id: u8) -> super::map::Obj {
    let k = kind(id).unwrap_or(&KINDS[0]);
    super::map::Obj { kind: k.id, ground: true, size: k.size, color: k.color, n: k.count.0, ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalogue_is_sound() {
        for (i, a) in KINDS.iter().enumerate() {
            assert!(KINDS[i + 1..].iter().all(|b| b.id != a.id), "{} twice", a.id);
            assert!((0..3).all(|k| a.min[k] <= a.size[k] && a.size[k] <= a.max[k] && a.min[k] > 0), "{}", a.name);
            assert!(a.count.1 <= a.count.0 && a.count.0 <= a.count.2, "{}", a.name);
            assert!(a.group < GROUPS.len() && (a.color as usize) < COLORS.len());
        }
    }
}
