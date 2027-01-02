//! What is solid on each map, made by `src/solid_maps.rs` of the game.
//! After a change there, or for a new map, in the folder of the game:
//! `cargo test --release make_server_maps -- --ignored`

/// None: a map without data, which isn't checked.
pub fn data(map: &str) -> Option<&'static [u8]> {
    // (name, include_bytes!), written by the same command
    const LIST: &[(&str, &[u8])] = include!("maps/list.in");
    LIST.iter().find(|m| m.0 == map).map(|m| m.1)
}

/// Where the targets of Kamikaze drive, written by the same command.
pub fn rounds(map: &str) -> Option<super::room::flee::Rounds> {
    use super::room::flee::Round;
    const fn t(kind: u8, center: [f32; 2], r: [f32; 2], speed: f32, phase: f32, dir: f32) -> Round {
        Round { kind, center, r, speed, phase, dir }
    }
    const LIST: &[(&str, [f32; 4], &[Round])] = include!("maps/rounds.in");
    LIST.iter().find(|m| m.0 == map).map(|m| (m.1, m.2))
}

#[cfg(test)]
mod tests {
    use super::super::{solid::{Solid, LOOKED}, votes::MAPS};

    #[test]
    fn every_map_can_be_read_and_none_is_large() {
        let mut sum = 0;
        for m in MAPS {
            let Some(d) = super::data(m) else {
                println!("{m} has no data");
                continue;
            };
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
        assert!(sum < 9 << 20, "{sum} bytes");
        assert!(super::data("Nowhere").is_none());
    }

    /// What the server asks about the longest shot of a gun, in the worst case
    /// (`shot_fault`): every place of late behind a wall, no part of the
    /// victim in sight. Counted, not timed.
    #[test]
    fn a_shot_is_quickly_judged() {
        let mut r = 7u64;
        let mut rnd = move || {
            r ^= r << 13;
            r ^= r >> 7;
            r ^= r << 17;
            (r >> 40) as f32 / 16_777_216.0 - 0.5
        };
        for m in MAPS {
            let Some(d) = super::data(m) else { continue };
            let s = Solid::read(d).unwrap();
            let (mut most, mut sum, mut slow) = (0, 0, 0.0f64);
            const N: u64 = 2_000;
            for _ in 0..N {
                let mut at = |r: f32, h: f32| [s.pad[0] + rnd() * r, s.pad[1] + (rnd() + 0.45) * h, s.pad[2] + rnd() * r];
                let (a, o) = (at(420.0, 40.0), at(420.0, 40.0));
                let l = super::super::solid::dist(a, o).max(1.0);
                let b = [0, 1, 2].map(|i| a[i] + (o[i] - a[i]) / l * 250.0);
                let before = [0, 1, 2].map(|i| a[i] + (o[i] - a[i]) / l * 9.0);
                LOOKED.with(|l| l.set(0));
                let t = std::time::Instant::now();
                s.is_inside(a);
                // a quarter of a second of poses, and ten looks at the victim
                (0..8).for_each(|_| _ = s.is_through(before, a, 6.0));
                (0..10).for_each(|_| _ = s.stops_shot(a, b));
                slow = slow.max(t.elapsed().as_secs_f64() * 1e6);
                let n = LOOKED.with(|l| l.get());
                (most, sum) = (most.max(n), sum + n);
            }
            println!("T {m}: {} looked at, at most {most}, {slow:.0} us", sum / N);
            assert!(most < 20_000, "{m}: {most}");
        }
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
        for m in ["ParisSeine", "BlockWorld", "Petra"] {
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
