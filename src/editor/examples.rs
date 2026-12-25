//! The two games that come with this one, written down: `ED_EXAMPLES=<folder>
//! cargo test --release write_examples -- --ignored` makes their files, which
//! lie in assets/maps with a picture taken in the editor.
use super::generate::Spec;
use super::kit::*;
use super::map::{self, *};
use super::ops::{self, Brush};

struct Site {
    m: Map,
}

impl Site {
    /// metres and degrees
    #[allow(clippy::too_many_arguments)]
    fn put(&mut self, kind: u8, x: f32, z: f32, yaw: i32, f: impl FnOnce(&mut Obj)) {
        let mut o = Obj { x: (x * 100.0) as i32, z: (z * 100.0) as i32, yaw: (yaw.rem_euclid(360) * 10) as u16, ..fresh(kind) };
        f(&mut o);
        self.m.objects.push(o);
    }

    fn level(&mut self, x: f32, z: f32, r: f32, soft: f32, to: f32) {
        for _ in 0..12 {
            ops::begin();
            ops::flatten(&mut self.m, &Brush { x, z, r, soft, power: 1.0 }, to);
        }
    }

    fn paint(&mut self, x: f32, z: f32, r: f32, soft: f32, with: u8) {
        ops::paint(&mut self.m, &Brush { x, z, r, soft, power: 1.0 }, with, 5);
    }

    fn gate(&mut self, x: f32, z: f32, y: f32, kind: u8) {
        self.m.gates.push(Spot { x: (x * 100.0) as i32, y: (y * 100.0) as i32, z: (z * 100.0) as i32, yaw: 0, kind });
    }

    /// No trees where something was built.
    fn clear(&mut self, x: f32, z: f32, r: f32) {
        self.m.objects.retain(|o| (o.x as f32 * 0.01 - x).hypot(o.z as f32 * 0.01 - z) > r);
    }
}

fn yard() -> Map {
    let mut s = Site { m: Map::new(0, Spec { land: 0, rough: 45, sea: 0, seed: 11, green: 60 }) };
    let y = s.m.ground(0.0, 0.0);
    s.clear(0.0, 0.0, 98.0);
    s.level(0.0, 0.0, 118.0, 0.3, y);
    s.paint(0.0, 0.0, 92.0, 0.5, GRAVEL);
    s.paint(0.0, 0.0, 80.0, 0.12, map::ASPHALT);
    // up through the hall
    s.put(HALL, -46.0, 0.0, 0, |o| (o.size, o.n, o.color) = ([220, 95, 480], 8, 9));
    // through the pipe on the far side
    s.put(TUNNEL, 0.0, 62.0, 90, |o| (o.size, o.color) = ([75, 75, 260], 0));
    // down between the containers
    for i in 0..7 {
        let z = 39.0 - i as f32 * 12.8;
        for (side, x) in [(0, 40.0), (1, 52.5)] {
            let n = [3, 2, 4, 3, 2, 3, 4][(i + side * 3) % 7];
            s.put(CONTAINER, x, z, 0, |o| (o.n, o.color) = (n, [4, 6, 11, 12, 5, 13, 1][(i * 2 + side * 3) % 7]));
        }
    }
    // some lie across the top: under them
    for z in [20.0, -18.6] {
        s.put(CONTAINER, 46.2, z, 90, |o| (o.y, o.color, o.style) = (1040, 3, 0));
    }
    // back under the bridge and through the hoops
    s.put(BRIDGE, 14.0, -62.0, 0, |o| (o.size, o.n, o.style) = ([50, 75, 360], 3, 2));
    s.put(HOOP, -4.0, -61.6, 90, |o| (o.size, o.y, o.color) = ([80, 95, 4], 0, 5));
    s.put(HOOP, -37.0, -54.0, 125, |o| (o.size, o.y, o.color, o.style) = ([85, 100, 4], 0, 12, 1));
    // the middle of the yard
    s.put(CRANE, 3.0, 4.0, 215, |o| o.size = [420, 430, 16]);
    s.put(TANK, -14.0, -28.0, 0, |o| o.size = [110, 90, 110]);
    s.put(TANK, -1.0, -34.0, 0, |o| (o.size, o.style) = ([70, 140, 70], 1));
    s.put(PIPE, 9.0, -24.0, 60, |o| (o.size, o.n) = ([8, 50, 260], 4));
    s.put(CABIN, -22.0, 22.0, 90, |_| ());
    s.put(CABIN, -22.0, 29.0, 90, |o| (o.style, o.color) = (1, 12));
    for (kind, x, z, yaw) in [(TIPPER, 18.0, 30.0, 130), (LOADER, 22.0, 14.0, 215), (DIGGER, 12.0, -8.0, 300), (DUMPER, -14.0, 42.0, 80), (CAR, -27.0, 18.0, 5), (CAR, -27.0, 24.5, 183), (WAGON, 27.0, -6.0, 2)] {
        s.put(kind, x, z, yaw, |o| o.color = if kind == CAR && yaw > 90 { 4 } else { o.color });
    }
    // corners of the course
    for (x, z) in [(-46.0, 56.0), (-37.0, 50.0), (38.0, 55.0), (30.0, 50.0), (38.0, -54.0), (31.0, -51.0), (-32.0, -48.0)] {
        s.put(TYRES, x, z, (x * 7.0) as i32, |o| o.n = 5);
        s.put(TYRES, x + 1.1, z + 0.3, (z * 5.0) as i32, |o| o.n = 3);
    }
    for i in 0..9 {
        s.put(BARRIER, -62.0, -36.0 + i as f32 * 2.2, 90, |o| o.style = i as u8 % 2);
        s.put(BARRIER, 60.5, 38.0 - i as f32 * 2.2, 90, |o| o.style = i as u8 % 2);
    }
    for (x, z) in [(-24.0, -8.0), (-23.2, -8.6), (-23.8, -7.0), (24.0, 38.0), (24.9, 38.4)] {
        s.put(BARREL, x, z, 0, |o| o.color = if x < 0.0 { 6 } else { 12 });
    }
    for (x, z, yaw) in [(-64.0, 44.0, 135), (62.0, 48.0, 225), (62.0, -52.0, 315), (-64.0, -52.0, 45), (0.0, 44.0, 180), (-24.0, -44.0, 0)] {
        s.put(LAMP, x, z, yaw, |o| o.size[1] = 120);
    }
    s.put(FENCE, 0.0, 84.0, 0, |o| (o.size, o.style) = ([900, 14, 2], 0));
    s.put(FENCE, 0.0, -84.0, 0, |o| (o.size, o.style) = ([900, 14, 2], 0));
    for (x, z, y, k) in [(-46.0, -36.0, 2.2, 0), (-46.0, 32.0, 3.0, 0), (-27.0, 61.0, 1.6, 0), (20.0, 62.0, 1.6, 0), (46.2, 45.0, 3.0, 4), (46.2, 1.0, 2.5, 0), (46.2, -40.0, 2.0, 4), (35.0, -60.0, 1.6, 4), (-20.0, -62.0, 1.6, 4)] {
        s.gate(x, z, y, k);
    }
    super::edit::line_up(&mut s.m.gates);
    // the lap closes: the first gate looks along the hall, the last one to it
    (s.m.gates[0].yaw, s.m.gates[2].yaw, s.m.gates[6].yaw, s.m.gates[7].yaw, s.m.gates[8].yaw) = (0, 850, 1850, 2500, 2750);
    s.m.pad = Some(Spot { x: -4600, z: -5000, yaw: 1800, ..Default::default() });
    s.m.name = "CONTAINER YARD".into();
    s.m.about = "THREE LAPS THROUGH A HALL, A PIPE AND A STREET OF CONTAINERS".into();
    s.m.rules = Rules { laps: 3, tod: 3, wind: 0, ..Default::default() };
    s.m.tidy();
    s.m
}

fn castle() -> Map {
    let mut s = Site { m: Map::new(0, Spec { land: 1, rough: 55, sea: 0, seed: 33, green: 70 }) };
    let y = s.m.ground(0.0, 0.0);
    s.clear(0.0, 0.0, 74.0);
    s.level(0.0, 0.0, 120.0, 0.72, y + 17.0);
    s.level(0.0, 0.0, 44.0, 0.2, y + 17.0);
    s.paint(0.0, 0.0, 33.0, 0.7, GRAVEL);
    // four walls between four towers
    let w = 30.0;
    for (i, (x, z)) in [(-w, -w), (w, -w), (w, w), (-w, w)].into_iter().enumerate() {
        s.put(TOWER, x, z, i as i32 * 40, |o| (o.size, o.style, o.color) = ([105, [190, 230, 170, 150][i], 105], [0, 0, 0, 2][i], 0));
    }
    s.put(WALL, 0.0, -w, 0, |o| (o.size, o.style, o.n) = ([500, 95, 16], 2, 5));
    s.put(WALL, w, 0.0, 90, |o| (o.size, o.style, o.n) = ([500, 95, 16], 2, 4));
    s.put(WALL, -w, -8.0, 90, |o| (o.size, o.style, o.n) = ([340, 80, 16], 2, 2));
    s.put(GATEWAY, 0.0, w, 0, |o| (o.size, o.style) = ([150, 125, 45], 2));
    s.put(WALL, -16.5, w, 0, |o| (o.size, o.style, o.n) = ([180, 95, 16], 2, 1));
    s.put(WALL, 16.5, w, 0, |o| (o.size, o.style, o.n) = ([180, 95, 16], 2, 1));
    // the keep, and what is left of the house beside it
    s.put(TOWER, -8.0, -9.0, 0, |o| (o.size, o.style) = ([140, 330, 140], 1));
    s.put(BARN, 14.0, -12.0, 90, |o| (o.size, o.style) = ([90, 75, 140], 1));
    for i in 0..4 {
        s.put(GATEWAY, 14.0, 4.0 + i as f32 * 5.0, 0, |o| (o.size, o.style) = ([85, 75 + 6 * i as u16, 14], 2));
    }
    s.put(WALL, -14.0, 14.0, 20, |o| (o.size, o.style, o.n) = ([110, 45, 9], 2, 2));
    // the way up
    s.put(BRIDGE, 0.0, 66.0, 0, |o| (o.size, o.n, o.style) = ([60, 90, 560], 4, 1));
    s.put(CRANE, 47.0, -26.0, 100, |o| o.size = [360, 500, 15]);
    // to play with
    for (x, z, yaw, y, d, c) in [(0.0, -50.0, 0, 200, 80, 5), (-50.0, 0.0, 90, 350, 70, 12), (52.0, 30.0, 60, 260, 90, 5), (-46.0, 46.0, 135, 500, 60, 15)] {
        s.put(HOOP, x, z, yaw, |o| (o.size, o.y, o.color) = ([d, d + 15, 5], y, c));
    }
    for (x, z, r) in [(24.0, 52.0, 34), (-19.0, 56.0, 28), (38.0, -48.0, 46), (-44.0, -40.0, 38), (-52.0, 26.0, 30), (9.0, 21.0, 16), (-23.0, 20.0, 20)] {
        s.put(BOULDER, x, z, (x * 11.0) as i32, |o| o.size = [r, r * 5 / 8, r]);
    }
    for i in 0..26 {
        let a = i as f32 * 0.2417 * std::f32::consts::TAU;
        let r = 52.0 + (i * 7 % 11) as f32 * 1.9;
        let (x, z) = (a.cos() * r, a.sin() * r);
        if x.abs() < 9.0 && z > 0.0 {
            continue;
        }
        let big = 7 + (i * 5 % 6) as u16;
        s.put(if i % 3 == 0 { FIR } else { TREE }, x, z, i * 47, |o| o.size = o.size.map(|v| v * big / 10));
    }
    s.m.pad = Some(Spot { x: 300, z: 1900, yaw: 0, ..Default::default() });
    s.m.name = "CASTLE RUIN".into();
    s.m.about = "FREESTYLE BETWEEN OLD WALLS AND TOWERS".into();
    s.m.rules = Rules { mode: crate::custom::FREESTYLE, tod: 1, wind: 0, ..Default::default() };
    s.m.tidy();
    s.m
}

#[test]
#[ignore]
fn write_examples() {
    let dir = std::env::var("ED_EXAMPLES").unwrap_or("assets/maps".into());
    for (file, mut m) in [("container_yard", yard()), ("castle_ruin", castle())] {
        // (the picture stays the one that was taken last)
        if let Ok((old, _)) = std::fs::read(format!("{dir}/{file}.bosco")).map_err(|_| ()).and_then(|b| super::pack::read(&b).map_err(|_| ())) {
            m.picture = old.picture;
        }
        let b = super::pack::write(&m, false);
        println!("{file}: {} objects, {} triangles of {MAX_TRIS}, {} bytes", m.objects.len(), crate::places::custom::triangles(&m), b.len());
        std::fs::write(format!("{dir}/{file}.bosco"), b).unwrap();
    }
}

/// What is shipped is what is written above, but for the picture.
#[test]
fn the_examples_are_in_order() {
    let there = super::store::examples();
    assert_eq!(there.len(), 2);
    for (e, m) in there.iter().zip([yard(), castle()]) {
        assert_eq!(e.map.name, m.name);
        assert_eq!(e.hash, super::pack::hash(&m), "{}: made with older numbers", m.name);
        assert!(!e.map.picture.is_empty() && e.map.author.is_empty());
        let g = crate::places::custom::ground(&e.map);
        let faults = super::edit::check(&e.map, &|x, z| g.at(x, z));
        assert!(faults.is_empty(), "{}: {faults:?}", m.name);
    }
}
