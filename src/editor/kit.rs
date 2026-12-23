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

pub const GROUPS: [&str; 6] = ["BUILDINGS", "WALLS", "OBSTACLES", "INDUSTRY", "NATURE", "VEHICLES"];

pub const HALL: u8 = 1;
pub const HOUSE: u8 = 2;
pub const TOWER: u8 = 3;
pub const RUIN: u8 = 4;
pub const WAREHOUSE: u8 = 5;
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
pub const BROADLEAF: u8 = 40;
pub const PINE: u8 = 41;
pub const PALM: u8 = 42;
pub const DEAD_TREE: u8 = 43;
pub const BOULDER: u8 = 44;
pub const CAR: u8 = 50;
pub const VAN: u8 = 51;
pub const TRUCK: u8 = 52;
pub const BUS: u8 = 53;

#[allow(clippy::too_many_arguments)]
const fn k(id: u8, name: &'static str, group: usize, size: [u16; 3], min: [u16; 3], max: [u16; 3], styles: &'static [&'static str], count: (u8, u8, u8), counts: &'static str, color: u8) -> Kind {
    Kind { id, name, group, size, min, max, styles, count, counts, color }
}

const NONE: (u8, u8, u8) = (0, 0, 0);

pub const KINDS: &[Kind] = &[
    k(HALL, "HALL", 0, [240, 100, 420], [80, 40, 80], [800, 300, 1600], &["OPEN ENDS", "CLOSED", "OPEN SIDES"], (6, 2, 20), "BAYS", 0),
    k(HOUSE, "HOUSE", 0, [100, 80, 130], [50, 40, 50], [300, 200, 500], &["PITCHED ROOF", "FLAT ROOF"], NONE, "", 8),
    k(TOWER, "TOWER", 0, [220, 480, 220], [80, 90, 80], [600, 2200, 600], &["GLASS", "PLASTER", "BRICK"], NONE, "", 9),
    k(RUIN, "RUIN", 0, [240, 160, 180], [80, 60, 80], [700, 700, 700], &["BARE FRAME", "HALF WALLED", "WALLED"], (4, 1, 14), "FLOORS", 0),
    k(WAREHOUSE, "WAREHOUSE", 0, [300, 90, 500], [100, 40, 100], [900, 260, 1600], &["DOORS OPEN", "DOORS SHUT"], (4, 1, 12), "DOORS", 4),
    k(WALL, "WALL", 1, [120, 40, 4], [10, 5, 2], [1000, 300, 60], &["CONCRETE", "BRICK", "STONE"], (0, 0, 12), "OPENINGS", 0),
    k(FENCE, "FENCE", 1, [160, 20, 2], [20, 6, 1], [1000, 60, 6], &["WOOD", "RAILS", "CONCRETE"], NONE, "", 7),
    k(GATEWAY, "GATEWAY", 1, [80, 60, 12], [30, 25, 5], [400, 400, 200], &["CONCRETE", "BRICK", "STEEL"], NONE, "", 0),
    k(CONTAINER, "CONTAINER", 2, [24, 26, 122], [24, 26, 61], [24, 26, 122], &["SHUT", "OPEN BOTH ENDS", "OPEN ONE END"], (1, 1, 5), "STACKED", 4),
    k(BLOCK, "BLOCK", 2, [40, 40, 40], [3, 3, 3], [600, 600, 600], &["CONCRETE", "WOOD", "STEEL", "BRICK"], NONE, "", 0),
    k(RAMP, "RAMP", 2, [60, 30, 120], [10, 3, 10], [400, 300, 800], &["CONCRETE", "WOOD", "STEEL"], NONE, "", 0),
    k(TUNNEL, "TUNNEL", 2, [70, 60, 300], [25, 25, 20], [300, 300, 1600], &["ROUND", "SQUARE", "CORRUGATED"], NONE, "", 0),
    k(BRIDGE, "BRIDGE", 2, [70, 90, 600], [20, 20, 80], [300, 900, 2400], &["BEAMS", "ARCHES", "TRUSS"], (4, 1, 20), "SPANS", 0),
    k(HOOP, "HOOP", 2, [50, 70, 4], [20, 20, 2], [300, 600, 20], &["ROUND", "HEXAGON"], NONE, "", 5),
    k(PIPE, "PIPE", 3, [12, 45, 300], [3, 3, 20], [60, 300, 1600], &["ON POSTS", "HOLLOW"], (5, 2, 24), "POSTS", 1),
    k(POLE, "POLE", 3, [3, 90, 3], [1, 10, 1], [20, 600, 20], &["STEEL", "WOOD", "STRIPED"], (0, 0, 4), "CROSS ARMS", 1),
    k(CRANE, "CRANE", 3, [500, 480, 20], [200, 150, 12], [900, 1200, 40], &["TOWER CRANE"], NONE, "", 5),
    k(LAMP, "LAMP", 3, [25, 80, 3], [8, 30, 1], [60, 200, 6], &["ONE ARM", "TWO ARMS", "FLOODLIGHT"], NONE, "", 2),
    k(MAST, "MAST", 3, [30, 420, 30], [10, 60, 10], [120, 1500, 120], &["LATTICE", "PYLON"], NONE, "", 1),
    k(TANK, "TANK", 3, [120, 110, 120], [20, 20, 20], [500, 500, 500], &["TANK", "SILO", "COOLING TOWER"], NONE, "", 3),
    k(BROADLEAF, "TREE", 4, [22, 22, 22], [10, 10, 10], [45, 45, 45], &[], NONE, "", 0),
    k(PINE, "PINE", 4, [22, 22, 22], [10, 10, 10], [45, 45, 45], &[], NONE, "", 0),
    k(PALM, "PALM", 4, [20, 20, 20], [10, 10, 10], [40, 40, 40], &[], NONE, "", 0),
    k(DEAD_TREE, "DEAD TREE", 4, [18, 18, 18], [10, 10, 10], [40, 40, 40], &[], NONE, "", 0),
    k(BOULDER, "ROCK", 4, [20, 20, 20], [6, 6, 6], [70, 70, 70], &[], NONE, "", 0),
    k(CAR, "CAR", 5, [18, 15, 44], [16, 13, 38], [20, 18, 50], &["SALOON", "ESTATE", "WRECK"], NONE, "", 4),
    k(VAN, "VAN", 5, [20, 24, 56], [18, 20, 48], [23, 28, 70], &["VAN"], NONE, "", 3),
    k(TRUCK, "TRUCK", 5, [25, 38, 120], [23, 32, 80], [26, 42, 165], &["BOX", "FLATBED"], NONE, "", 6),
    k(BUS, "BUS", 5, [25, 31, 120], [24, 29, 90], [26, 44, 185], &["BUS"], NONE, "", 5),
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

/// Trees and boulders are obstacles as in every other world: they sway, and
/// some of them break.
pub fn is_plant(id: u8) -> bool {
    (BROADLEAF..=BOULDER).contains(&id)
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
        assert_eq!(crate::Species::Broadleaf.height_k(), 3.6);
    }
}
