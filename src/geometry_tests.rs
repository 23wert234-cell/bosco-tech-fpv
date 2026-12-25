//! Nothing about how a map looks may move what it is made of: records, ghosts,
//! bots and the server's wall check all depend on the solid shapes. The
//! numbers in `geometry.in` were taken before the maps were dressed up.
//! After a wanted change: `GEOMETRY_WRITE=1 cargo test --release geometry_`.
use super::*;

struct Fnv(u64);

impl Fnv {
    fn add(&mut self, v: impl IntoIterator<Item = f32>) {
        for b in v.into_iter().flat_map(|f| f.to_bits().to_le_bytes()) {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
    }
}

fn hash(parts: impl IntoIterator<Item = f32>) -> u64 {
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    h.add(parts);
    h.0
}

/// One line per map and course: sizes and hashes of all that is solid.
fn line(name: &str, course: &str) -> String {
    let (_, gates, t, lm, structs, obs) = wing::tests::world(name, course);
    let box_ = |c: Vec3, h: Vec3, col: Color| [c.x, c.y, c.z, h.x, h.y, h.z, col.r, col.g, col.b];
    let (pad, yaw) = active_pad();
    let boxes = hash(lm.iter().flat_map(|l| box_(l.0, l.1, l.2)));
    let props = hash(structs.iter().flat_map(|s| box_(s.c, s.h, s.col)));
    let things = hash(obs.iter().flat_map(|o| [o.p.x, o.p.y, o.p.z, o.r, o.top(), o.hp, o.sp as u8 as f32]));
    let course_ = hash(gates.iter().flat_map(|g| [g.c.x, g.c.y, g.c.z, g.yaw, g.shape as f32]).chain([pad.x, pad.y, pad.z, yaw]));
    let (ox, oz, sx, sz) = active_map_bounds();
    let ground = hash(t.h.iter().copied().chain([ox, oz, sx, sz]));
    let water = hash(water_rects(&lm).iter().flat_map(|w| [w.x, w.z, w.hx, w.hz, w.top]));
    format!(
        "{name}/{course} {} {boxes:016x} {} {props:016x} {} {things:016x} {} {course_:016x} {ground:016x} {water:016x}",
        lm.len(),
        structs.len(),
        obs.len(),
        gates.len()
    )
}

#[test]
fn geometry_of_every_map_is_unchanged() {
    // those that were made anew can still be flown, to compare
    let mut ws = old_worlds();
    ws.extend(world_list());
    // the map being built is a thread's own
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut now: Vec<(usize, String)> = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..8)
            .map(|_| {
                s.spawn(|| {
                    let mut out = Vec::new();
                    while let Some(w) = ws.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let at = ws.iter().position(|o| o.world == w.world).unwrap();
                        out.extend(course_list(w).iter().map(|c| (at, line(&w.world, c))));
                    }
                    out
                })
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    });
    now.sort_by_key(|l| l.0);
    let now: Vec<String> = now.into_iter().map(|l| l.1).collect();
    if std::env::var_os("GEOMETRY_WRITE").is_some() {
        std::fs::write("src/geometry.in", now.join("\n") + "\n").unwrap();
        return;
    }
    let was: Vec<&str> = include_str!("geometry.in").lines().collect();
    // another agent's map may be new; an old one may not change or go
    for l in &was {
        assert!(now.iter().any(|n| n == l), "changed: {l}\nnow: {:?}", now.iter().find(|n| n.split(' ').next() == l.split(' ').next()));
    }
    assert!(was.len() >= 22);
}
