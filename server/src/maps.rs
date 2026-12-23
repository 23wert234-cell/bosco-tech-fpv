//! What is solid on each map, made by `src/solid_maps.rs` of the game.
macro_rules! maps {
    ($($m:literal)*) => {
        pub fn data(map: &str) -> Option<&'static [u8]> {
            match map {
                $($m => Some(include_bytes!(concat!("maps/", $m, ".bin"))),)*
                _ => None,
            }
        }
    };
}

maps! {
    "QuarryValley" "AlpineRide" "DesertLostTemple" "WinterMood" "SanCarlo"
    "Forges" "Stadium" "Alizol" "Bardwell" "CementFactory"
    "Luminy" "MegaBando" "Paris" "Disney" "Festival"
    "Rudersdorf" "ChinaRace" "61RA" "IronMine" "OderTwins"
    "SpecialBeef" "Fjordland" "BlockWorld" "Landwasser" "Etretat"
    "Petra"
}

#[cfg(test)]
mod tests {
    use crate::{solid::Solid, votes::MAPS};

    #[test]
    fn every_map_can_be_read_and_none_is_large() {
        let mut sum = 0;
        for m in MAPS {
            let d = super::data(m).unwrap();
            let s = Solid::read(d).unwrap_or_else(|| panic!("{m}"));
            assert!(s.size() < 32 << 20, "{m}: {} bytes in memory", s.size());
            assert!(!s.is_inside([s.pad[0], s.pad[1] + 1.0, s.pad[2]]), "{m}: the pad is free");
            assert!(s.is_inside([s.pad[0], s.pad[1] - 20.0, s.pad[2]]) , "{m}: below it is ground");
            sum += d.len();
            // what is cut off or damaged is refused, or read as another map
            for n in [0, 3, 4, 50, d.len() / 3, d.len() - 9] {
                assert!(Solid::read(&d[..n]).is_none(), "{m} {n}");
            }
        }
        assert!(sum < 6 << 20, "{sum} bytes");
        assert!(super::data("Nowhere").is_none());
    }

    /// Whatever a client or a damaged file says, there is an answer.
    #[test]
    fn nothing_panics() {
        let mut r = 7u64;
        let mut rnd = move || {
            r ^= r << 13;
            r ^= r >> 7;
            r ^= r << 17;
            r
        };
        for m in ["Paris", "BlockWorld", "Petra"] {
            let d = super::data(m).unwrap();
            let s = Solid::read(d).unwrap();
            for i in 0..60_000u32 {
                let mut v = || match rnd() % 9 {
                    0 => f32::from_bits(rnd() as u32),
                    1 => [0.0, -0.0, f32::NAN, f32::INFINITY, f32::MIN, 1e-30, 49_999.0, -49_999.0][rnd() as usize % 8],
                    2 => (rnd() % 100_000) as f32 - 50_000.0,
                    _ => (rnd() % 1_000_000) as f32 / 1000.0 - 500.0,
                };
                let (a, b) = ([v(), v(), v()], [v(), v(), v()]);
                s.is_inside(a);
                s.stops_shot(a, b);
                s.is_through(a, b, if i % 2 == 0 { 0.6 } else { v() });
            }
            for _ in 0..12 {
                let mut d = d.to_vec();
                for _ in 0..3 {
                    let i = rnd() as usize % d.len().min(20_000);
                    d[i] ^= 1 << (rnd() % 8);
                }
                if let Some(s) = Solid::read(&d) {
                    s.stops_shot([0.0, 5.0, 0.0], [90.0, 9.0, 90.0]);
                }
            }
        }
    }
}
