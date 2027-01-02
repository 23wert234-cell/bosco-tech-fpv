//! The shared map of a room and the vote for the next one.
use std::collections::HashMap;

pub const MAPS: [&str; 24] = [
    "QuarryWorks", "AlpineTarn", "WadiTemple", "FrostDam", "CoveTown",
    "OldForge", "ValleyStadium", "DryDock", "DryKiln", "PalosVerdes",
    "RidgeShell", "ParisSeine", "RudersdorfWorks", "KarstTown", "RedLode",
    "OderPowerhouse", "PrairieRanch", "Fjordland", "BlockWorld", "Landwasser",
    "Etretat", "Petra", "CollegeCampus", "SantaMonica",
];

/// Maps made anew: their old name inside the game and the new one. A new map
/// has the old one's place and shown name, but as its ground is another one
/// it is never the same map online, nor in records and ghosts.
pub const REMADE: &[(&str, &str)] = &[
    ("QuarryValley", "QuarryWorks"), ("Rudersdorf", "RudersdorfWorks"), ("Paris", "ParisSeine"), ("OderTwins", "OderPowerhouse"),
    ("Luminy", "PalosVerdes"), ("AlpineRide", "AlpineTarn"), ("SanCarlo", "CoveTown"), ("DesertLostTemple", "WadiTemple"), ("WinterMood", "FrostDam"), ("Forges", "OldForge"), ("CementFactory", "DryKiln"), ("MegaBando", "RidgeShell"), ("IronMine", "RedLode"), ("ChinaRace", "KarstTown"), ("SpecialBeef", "PrairieRanch"), ("Alizol", "DryDock"), ("Stadium", "ValleyStadium"),
];

/// Maps the menus call otherwise than files, servers and records do.
/// The only list of these names: menus, votes, the phone's pages and the
/// server's texts all ask `name_shown`.
const SHOWN: &[(&str, &str)] = &[
    ("CollegeCampus", "Bosco Tech"), ("PalosVerdes", "Palos Verdes Cliffs"), ("QuarryWorks", "Gravel Canyon"), ("AlpineTarn", "Summit Lake"),
    ("CoveTown", "Harbor Town"), ("WadiTemple", "Sunken Sands"), ("FrostDam", "Frozen Dam"), ("OldForge", "Rust Works"),
    ("DryKiln", "Silo Valley"), ("RidgeShell", "Ghost Hotel"), ("ChinaRace", "Lantern Lake"), ("Fjordland", "Stormfjord"), ("SpecialBeef", "Dust Creek"), ("Alizol", "Drydock Bay"),
];

/// What a map is called today, for names in saved files and settings.
pub fn name_now(map: &str) -> &str {
    REMADE.iter().find(|r| r.0 == map).map_or(map, |r| r.1)
}

/// The map somebody has typed: any name it has or had, as files spell it or
/// as the menus show it.
#[allow(dead_code)]
pub fn name_typed(typed: &str) -> &str {
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let want = plain(typed);
    let old = REMADE.iter().find(|r| plain(r.0) == want).map(|r| r.1);
    old.or_else(|| MAPS.into_iter().find(|m| plain(m) == want || plain(name_shown(m)) == want)).unwrap_or(typed)
}

/// The name the menus show.
#[allow(dead_code)]
pub fn name_shown(map: &str) -> &str {
    let now = name_now(map);
    SHOWN.iter().copied().chain(REMADE.iter().map(|r| (r.1, r.0))).find(|r| name_now(r.0) == now).map_or(map, |r| r.1)
}

/// Maps for racing and freestyle only, nobody shoots or bombs there: a
/// campus, and a place where many people suffered and died in the war.
pub const PEACEFUL: &[&str] = &["CollegeCampus", "OderPowerhouse", "SantaMonica", "PalosVerdes"];

/// A FRONT needs 300 m of land that is as good from both ends, and is fought
/// in invented places only.
const NO_FRONT: &[&str] = &["BlockWorld", "ParisSeine", "Petra", "Landwasser", "Etretat", "RudersdorfWorks"];

/// Is this map offered in this mode (0 racing, 1 freestyle, 2 Kamikaze,
/// 3 Dogfight, 5 Front)?
pub fn allowed(map: &str, mode: u8) -> bool {
    MAPS.contains(&map) && !(PEACEFUL.contains(&map) && matches!(mode, 2 | 3 | 5)) && !(mode == 5 && NO_FRONT.contains(&map))
}

pub fn needed_votes(online: usize) -> usize {
    if online <= 1 {
        1
    } else {
        // Exact ceil(online * 0.51): e.g. 2->2, 3->2, 4->3, 5->3, 6->4, 10->6
        (online * 51 + 99) / 100
    }
}

pub struct VoteState {
    pub current: String,
    pub candidates: [String; 3],
    pub votes: HashMap<u16, usize>,
    rng: u64,
    mode: u8,
}

impl VoteState {
    pub fn new(seed: u64, mode: u8) -> Self {
        let mut s = Self {
            current: "QuarryWorks".to_string(),
            candidates: ["AlpineTarn".to_string(), "CoveTown".to_string(), "ParisSeine".to_string()],
            votes: HashMap::new(),
            rng: seed | 1,
            mode,
        };
        s.pick_three();
        s
    }

    /// Another first map; one that is unknown or not for this mode is ignored.
    pub fn start_on(&mut self, map: &str) {
        let map = name_typed(map);
        if allowed(map, self.mode) {
            self.current = map.to_string();
            self.pick_three();
        }
    }

    fn next_rand(&mut self) -> usize {
        self.rng = self.rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.rng >> 33) as usize
    }

    fn pick_three(&mut self) {
        let mut picked: Vec<&str> = Vec::with_capacity(3);
        let mut guard = 0;
        while picked.len() < 3 && guard < 200 {
            guard += 1;
            let m = MAPS[self.next_rand() % MAPS.len()];
            if m != self.current && allowed(m, self.mode) && !picked.contains(&m) {
                picked.push(m);
            }
        }
        if picked.len() == 3 {
            self.candidates = [picked[0].to_string(), picked[1].to_string(), picked[2].to_string()];
        }
        self.votes.clear();
    }

    pub fn counts(&self) -> [u8; 3] {
        let mut c = [0u8; 3];
        for &v in self.votes.values() {
            if v < 3 {
                c[v] = c[v].saturating_add(1);
            }
        }
        c
    }

    /// Cast a vote for one of the 3 random candidates. Returns `true` if this
    /// vote triggered an immediate map change (solo control or >= 51% majority).
    pub fn cast(&mut self, voter: u16, choice: usize, online: usize) -> bool {
        if choice >= 3 {
            return false;
        }
        self.votes.insert(voter, choice);
        if self.counts()[choice] as usize >= needed_votes(online) {
            self.change(choice);
            return true;
        }
        false
    }

    /// Somebody left: the same votes may be a majority now. True if the map changed.
    pub fn recount(&mut self, online: usize) -> bool {
        let need = needed_votes(online);
        let most = self.counts().iter().position(|&v| v as usize >= need);
        if let Some(i) = most {
            self.change(i);
        }
        most.is_some()
    }

    fn change(&mut self, choice: usize) {
        self.current = self.candidates[choice].clone();
        self.pick_three();
    }

    /// End of the vote without a majority: most votes win. False if there are none.
    pub fn close(&mut self) -> bool {
        let c = self.counts();
        let best = (0..3).rev().max_by_key(|&i| c[i]).filter(|&i| c[i] > 0);
        if let Some(i) = best {
            self.change(i);
        }
        best.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needed_votes_enforces_51_percent_and_solo_control() {
        for (online, needed) in [(0, 1), (1, 1), (2, 2), (3, 2), (4, 3), (5, 3), (10, 6)] {
            assert_eq!(needed_votes(online), needed);
        }
    }

    #[test]
    fn a_remade_map_takes_the_place_of_the_old_one() {
        for (old, new) in REMADE {
            assert!(MAPS.contains(new) && !MAPS.contains(old), "{old}");
            assert_eq!((name_now(old), name_now(new), name_shown(new)), (*new, *new, name_shown(old)));
            assert_eq!(name_typed(old), *new);
            let mut v = VoteState::new(7, 0);
            v.start_on(old);
            assert_eq!(v.current, *new);
        }
        assert_eq!((name_now("Nowhere"), name_shown("Nowhere")), ("Nowhere", "Nowhere"));
    }

    #[test]
    fn maps_have_names_of_their_own_and_the_old_ones_still_lead_there() {
        for (key, old, shown) in [
            ("QuarryWorks", "Quarry Valley", "Gravel Canyon"), ("AlpineTarn", "Alpine Ride", "Summit Lake"), ("CoveTown", "San Carlo", "Harbor Town"),
            ("WadiTemple", "Desert Lost Temple", "Sunken Sands"), ("FrostDam", "WinterMood", "Frozen Dam"), ("OldForge", "Forges", "Rust Works"),
            ("DryKiln", "CementFactory", "Silo Valley"), ("RidgeShell", "MegaBando", "Ghost Hotel"), ("ChinaRace", "ChinaRace", "Lantern Lake"), ("Fjordland", "Fjordland", "Stormfjord"), ("SpecialBeef", "SpecialBeef", "Dust Creek"), ("Alizol", "Alizol", "Drydock Bay"),
        ] {
            // (a map made anew has a new key)
            let key = name_now(key);
            assert!(MAPS.contains(&key), "the key is on the line and in files");
            assert_eq!(name_shown(key), shown);
            for typed in [key, old, shown, &shown.to_uppercase()] {
                assert_eq!(name_typed(typed), key, "{typed}");
            }
        }
        let shown: std::collections::HashSet<_> = MAPS.iter().map(|m| name_shown(m)).collect();
        assert_eq!(shown.len(), MAPS.len(), "no name twice");
    }

    #[test]
    fn the_school_is_shown_by_its_name_only() {
        assert_eq!((name_shown("CollegeCampus"), name_now("CollegeCampus")), ("Bosco Tech", "CollegeCampus"));
        assert!(MAPS.iter().all(|m| !name_shown(m).contains("College") && !name_shown(m).is_empty()));
        let mut v = VoteState::new(7, 0);
        v.start_on("CollegeCampus");
        assert_eq!(v.current, "CollegeCampus");
    }

    #[test]
    fn majority_changes_the_map_to_a_candidate() {
        let mut v = VoteState::new(7, 0);
        let target = v.candidates[1].clone();
        assert!(!v.cast(10, 1, 3), "1/3 = 33% must not change");
        assert!(!v.cast(10, 1, 3), "voting twice counts once");
        assert!(!v.cast(11, 3, 3), "no such candidate");
        assert!(v.cast(11, 1, 3), "2/3 = 66% >= 51% changes map");
        assert_eq!(v.current, target);
        assert!(v.votes.is_empty() && !v.candidates.contains(&target));
        assert!(!v.close(), "nobody voted");
        let target = v.candidates[2].clone();
        v.cast(10, 2, 9);
        v.cast(11, 2, 9);
        v.cast(12, 0, 9);
        assert!(v.close() && v.current == target);
    }

    #[test]
    fn some_maps_are_only_for_racing_and_freestyle() {
        assert!(!allowed("Nowhere", 0));
        for m in PEACEFUL {
            assert!(allowed(m, 0) && allowed(m, 1) && !allowed(m, 2) && !allowed(m, 3), "{m}");
        }
        for mode in 0..4 {
            assert!(MAPS.iter().all(|m| PEACEFUL.contains(m) || allowed(m, mode)));
            let mut seen = [false; PEACEFUL.len()];
            for seed in 0..60 {
                let mut v = VoteState::new(seed * 977, mode);
                for k in 0..20 {
                    for (s, m) in seen.iter_mut().zip(PEACEFUL) {
                        *s |= v.candidates.iter().any(|c| c == m) || v.current == *m;
                    }
                    assert!(v.candidates.iter().all(|c| allowed(c, mode)) && allowed(&v.current, mode));
                    v.cast(1, k % 3, 1);
                }
                // its former name is no way around it either
                for m in PEACEFUL.iter().copied().chain(["OderTwins"]) {
                    v.start_on(m);
                    assert_eq!(v.current == name_now(m), mode < 2, "{m}, mode {mode}");
                }
            }
            assert_eq!(seen, [mode < 2; PEACEFUL.len()]);
        }
    }
}
