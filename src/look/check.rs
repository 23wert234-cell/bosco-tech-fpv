//! Finds what must not be in a map: things that cut into each other without
//! saying so, belts and pipes through closed walls, faces that flicker because
//! they lie in one plane, things in the air or sunk into the ground, faces
//! turned inside out. For every map that is built with a `Kit`.
use super::kit::*;
use super::*;
use std::collections::{BTreeMap, HashMap, HashSet};

struct Face {
    p: [Vec3; 3],
    n: Vec3,
    thing: usize,
    mat: Mat,
    col: [u8; 4],
}

/// How long the line is on which two triangles cut each other, and where.
fn cut(a: &Face, b: &Face) -> Option<(f32, Vec3)> {
    let mut hits: Vec<Vec3> = Vec::new();
    for (s, t) in [(a, b), (b, a)] {
        for i in 0..3 {
            let (p, q) = (s.p[i], s.p[(i + 1) % 3]);
            let (u, w) = ((p - t.p[0]).dot(t.n), (q - t.p[0]).dot(t.n));
            // (only touching is no cut)
            if u.min(w) > -0.002 || u.max(w) < 0.002 {
                continue;
            }
            let x = p + (q - p) * (u / (u - w));
            if (0..3).all(|k| (t.p[(k + 1) % 3] - t.p[k]).cross(x - t.p[k]).dot(t.n) >= -1e-6) {
                hits.push(x);
            }
        }
    }
    let mut best: Option<(f32, Vec3)> = None;
    for (i, p) in hits.iter().enumerate() {
        for q in &hits[i + 1..] {
            let l = p.distance(*q);
            if best.is_none_or(|b| l > b.0) {
                best = Some((l, (*p + *q) * 0.5));
            }
        }
    }
    best
}

/// Common area of two triangles that lie in one plane and look the same way.
fn shared(a: &Face, b: &Face) -> f32 {
    if a.n.dot(b.n) < 0.9995 || b.p.iter().any(|p| (*p - a.p[0]).dot(a.n).abs() > 0.0025) {
        return 0.0;
    }
    let u = (a.p[1] - a.p[0]).normalize();
    let w = a.n.cross(u);
    let flat = |p: Vec3| vec2((p - a.p[0]).dot(u), (p - a.p[0]).dot(w));
    let mut poly: Vec<Vec2> = b.p.iter().map(|p| flat(*p)).collect();
    let t = a.p.map(flat);
    for i in 0..3 {
        let (p, q) = (t[i], t[(i + 1) % 3]);
        let side = |x: Vec2| (q - p).perp_dot(x - p);
        let was = std::mem::take(&mut poly);
        for k in 0..was.len() {
            let (c, d) = (was[k], was[(k + 1) % was.len()]);
            let (e, f) = (side(c), side(d));
            if e >= 0.0 {
                poly.push(c);
            }
            if (e >= 0.0) != (f >= 0.0) {
                poly.push(c + (d - c) * (e / (e - f)));
            }
        }
    }
    (1..poly.len().max(2) - 1).map(|i| (poly[i] - poly[0]).perp_dot(poly[i + 1] - poly[0]) * 0.5).sum::<f32>().abs()
}

fn near(p: Vec3, t: &[Vec3; 3]) -> f32 {
    places::closest_on_triangle(p, *t).distance(p)
}

/// Everything wrong with a map, one line for each pair of things.
pub fn faults(k: &Kit, ground: impl Fn(f32, f32) -> f32) -> Vec<String> {
    let mut out = Vec::new();
    let mut faces = Vec::new();
    for (i, thing) in k.things.iter().enumerate().filter(|t| t.1.kind != Kind::Grows) {
        let (mut turned, mut place) = (0, Vec3::ZERO);
        for t in k.t[thing.from..thing.to].iter().filter(|t| !t.plain) {
            if t.mat == Mat::Plants {
                continue;
            }
            let v = t.i.map(|i| &k.v[i as usize]);
            let p = v.map(|v| v.position);
            let n = (p[1] - p[0]).cross(p[2] - p[0]);
            if n.length() < 1e-7 {
                continue;
            }
            let n = n.normalize();
            // (the scans bring their own)
            if t.mat != Mat::Props && v.iter().map(|v| v.normal.truncate()).sum::<Vec3>().dot(n) < -0.2 {
                turned += 1;
                place = p[0];

            }
            faces.push(Face { p, n, thing: i, mat: t.mat, col: v[0].color });
        }
        if turned > 0 {
            out.push(format!("{}: {turned} faces are inside out at {place:.2}", thing.name));
        }
    }
    let joined = |a: usize, b: usize| {
        let (a, b) = (&k.things[a], &k.things[b]);
        a.joins.iter().any(|j| b.name.starts_with(j.as_str())) || b.joins.iter().any(|j| a.name.starts_with(j.as_str()))
    };
    // faces by the cubes they reach into
    const C: f32 = 1.5;
    let mut cubes: HashMap<(i32, i32, i32), Vec<u32>> = HashMap::new();
    for (i, f) in faces.iter().enumerate() {
        let (lo, hi) = ((f.p[0].min(f.p[1]).min(f.p[2]) - 0.03) / C, (f.p[0].max(f.p[1]).max(f.p[2]) + 0.03) / C);
        for x in lo.x.floor() as i32..=hi.x.floor() as i32 {
            for y in lo.y.floor() as i32..=hi.y.floor() as i32 {
                for z in lo.z.floor() as i32..=hi.z.floor() as i32 {
                    // only where its plane passes through
                    let c = (v3(x as f32, y as f32, z as f32) + 0.5) * C;
                    if (c - f.p[0]).dot(f.n).abs() < C * 0.5 * (f.n.x.abs() + f.n.y.abs() + f.n.z.abs()) + 0.05 {
                        cubes.entry((x, y, z)).or_default().push(i as u32);
                    }
                }
            }
        }
    }
    // every core takes some of the pairs
    let jobs: Vec<u32> = (0..8).collect();
    let found = places::spread(&jobs, |job| {
    let mut cuts: BTreeMap<(usize, usize), (f32, Vec3)> = BTreeMap::new();
    let mut walls: BTreeMap<(usize, usize), (f32, Vec3)> = BTreeMap::new();
    // area, and the largest piece of it
    let mut flat: BTreeMap<(usize, usize), (f32, f32, String)> = BTreeMap::new();
    let mut touch: HashSet<(usize, usize)> = HashSet::new();
    let mut done: HashSet<(u32, u32)> = HashSet::new();
    for list in cubes.values() {
        for (n, &i) in list.iter().enumerate() {
            for &j in &list[n + 1..] {
                if (i ^ j) % 8 != *job {
                    continue;
                }
                let (a, b) = (&faces[i as usize], &faces[j as usize]);
                let apart = (0..3).any(|c| {
                    let r = |f: &Face| (f.p[0][c].min(f.p[1][c]).min(f.p[2][c]), f.p[0][c].max(f.p[1][c]).max(f.p[2][c]));
                    let (a, b) = (r(a), r(b));
                    a.0 > b.1 + 0.03 || b.0 > a.1 + 0.03
                });
                if apart || !done.insert((i.min(j), i.max(j))) {
                    continue;
                }
                let pair = (a.thing.min(b.thing), a.thing.max(b.thing));
                let add = |m: &mut BTreeMap<(usize, usize), (f32, Vec3)>, s: f32, p: Vec3| {
                    let e = m.entry(pair).or_insert((0.0, p));
                    if s > e.0 {
                        *e = (s, p);
                    }
                };
                // (one thing over itself in one colour: nobody sees it)
                let s = if a.thing == b.thing && a.mat == b.mat && a.col == b.col { 0.0 } else { shared(a, b) };
                if s > 0.004 {
                    let e = flat.entry(pair).or_insert((0.0, 0.0, String::new()));
                    e.0 += s;
                    if s > e.1 {
                        e.1 = s;
                        e.2 = format!("{:?} on {:?} at {:.2}, facing {:.1}", a.mat, b.mat, (a.p[0] + a.p[1] + a.p[2]) / 3.0, a.n);
                    }
                }
                if a.thing == b.thing {
                    continue;
                }
                if a.p.iter().any(|p| near(*p, &b.p) < 0.03) || b.p.iter().any(|p| near(*p, &a.p) < 0.03) {
                    touch.insert(pair);
                }
                let Some((l, at)) = cut(a, b).filter(|c| c.0 > 0.015) else { continue };
                touch.insert(pair);
                if !joined(a.thing, b.thing) {
                    add(&mut cuts, l, at);
                } else {
                    let runs = |f: &Face| k.things[f.thing].kind == Kind::Runs;
                    let wall = |f: &Face| matches!(f.mat, Mat::Sheet | Mat::Concrete | Mat::Glass) && f.n.y.abs() < 0.6;
                    if runs(a) && !runs(b) && wall(b) || runs(b) && !runs(a) && wall(a) {
                        add(&mut walls, l, at);
                    }
                }
            }
        }
    }
        (cuts, walls, flat, touch)
    });
    let (mut cuts, mut walls, mut flat, mut touch) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::<(usize, usize), (f32, f32, String)>::new(), HashSet::new());
    for (c, w, f, t) in found {
        for (all, part) in [(&mut cuts, c), (&mut walls, w)] {
            for (k, v) in part {
                let e = all.entry(k).or_insert(v);
                if v.0 > e.0 {
                    *e = v;
                }
            }
        }
        for (k, v) in f {
            let e = flat.entry(k).or_insert((0.0, 0.0, String::new()));
            e.0 += v.0;
            if v.1 > e.1 {
                (e.1, e.2) = (v.1, v.2);
            }
        }
        touch.extend(t);
    }
    let name = |p: &(usize, usize)| if p.0 == p.1 { k.things[p.0].name.clone() } else { format!("{} and {}", k.things[p.0].name, k.things[p.1].name) };
    out.extend(cuts.iter().map(|(p, (l, at))| format!("{} cut into each other, {l:.2} m at {at:.1}", name(p))));
    out.extend(walls.iter().map(|(p, (l, at))| format!("{}: through a wall without an opening, {l:.2} m at {at:.1}", name(p))));
    out.extend(flat.iter().filter(|f| f.1.0 > 0.01).map(|(p, (s, _, at))| format!("{}: faces in one plane, {s:.3} m2: {at}", name(p))));
    // one wholly inside another
    for (i, a) in k.things.iter().enumerate() {
        let Some(t) = k.t[a.from..a.to].iter().find(|t| t.mat != Mat::Plants && a.kind != Kind::Grows) else { continue };
        let p = k.v[t.i[0] as usize].position;
        // how often each thing is left, on three ways out
        let mut round: HashMap<usize, [i32; 3]> = HashMap::new();
        for (w, d) in [v3(0.531, 0.127, 0.838), v3(-0.713, 0.219, 0.411), v3(0.119, 0.941, -0.277)].into_iter().enumerate() {
            let d = d.normalize();
            for f in faces.iter().filter(|f| f.thing != i) {
                let s = f.n.dot(d);
                let l = (f.p[0] - p).dot(f.n) / s;
                let x = p + d * l;
                if s.abs() > 1e-5 && l > 0.0 && (0..3).all(|c| (f.p[(c + 1) % 3] - f.p[c]).cross(x - f.p[c]).dot(f.n) >= 0.0) {
                    round.entry(f.thing).or_default()[w] += s.signum() as i32;
                }
            }
        }
        out.extend(round.iter().filter(|(b, n)| n.iter().all(|n| *n > 0) && !joined(i, **b)).map(|(b, _)| format!("{} is inside {}", a.name, k.things[*b].name)));
    }
    // held by the ground, or by what it says
    for (i, t) in k.things.iter().enumerate() {
        let over = |m: fn(Mat) -> bool| k.t[t.from..t.to].iter().filter(|t| m(t.mat)).flat_map(|t| t.i).map(|i| k.v[i as usize].position).map(|p| (p.y - ground(p.x, p.z), p)).min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((low, at)) = over(|m| m != Mat::Plants) else { continue };
        match t.kind {
            // (a house may be built into a slope)
            Kind::Stands => {
                if low > 0.03 {
                    out.push(format!("{} floats {low:.2} m over the ground at {at:.1}", t.name));
                }
                for (m, most) in [((|m| m == Mat::Rubber) as fn(Mat) -> bool, 0.16), (|m| matches!(m, Mat::Metal | Mat::Glass | Mat::Sheet), 0.35)] {
                    if let Some((d, at)) = over(m).filter(|o| o.0 < -most && !t.name.starts_with("house")) {
                        out.push(format!("{} is sunk {:.2} m into the ground at {at:.1}", t.name, -d));
                    }
                }
            }
            Kind::Grows => {}
            Kind::Floats => {
                let low = k.t[t.from..t.to].iter().flat_map(|t| t.i).map(|i| k.v[i as usize].position.y).fold(f32::MAX, f32::min);
                if low > -0.05 || at.y < -9.6 {
                    out.push(format!("{} hangs over the water at {at:.1}", t.name));
                }
            }
            Kind::Held | Kind::Runs => {
                if !(0..k.things.len()).any(|j| joined(i, j) && touch.contains(&(i.min(j), i.max(j)))) {
                    out.push(format!("{} is held by nothing", t.name));
                }
                if low < -0.3 && t.kind == Kind::Runs {
                    out.push(format!("{} runs into the ground, {:.2} m at {at:.1}", t.name, -low));
                }
            }
        }
    }
    out
}

/// The test itself finds what it should.
#[test]
fn faults_are_found() {
    let flat = |_: f32, _: f32| 0.0;
    let cube = |k: &mut Kit, n: &str, kind: Kind, joins: &[&str], c: Vec3, s: Vec3| {
        k.thing(n, kind, joins);
        k.paint(Mat::Concrete, [0.5; 3]);
        k.cube(c, s, 0.02);
    };
    let mut k = Kit::new();
    cube(&mut k, "a", Kind::Stands, &[], v3(0.0, 0.5, 0.0), Vec3::ONE);
    cube(&mut k, "b", Kind::Stands, &[], v3(3.0, 0.5, 0.0), Vec3::ONE);
    k.end();
    assert_eq!(faults(&k, flat), Vec::<String>::new());
    let one = |c: Vec3, s: Vec3, kind: Kind, joins: &[&str]| {
        let mut k = Kit::new();
        cube(&mut k, "a", Kind::Stands, &[], v3(0.0, 0.5, 0.0), Vec3::ONE);
        cube(&mut k, "b", kind, joins, c, s);
        k.end();
        faults(&k, flat).join("; ")
    };
    assert!(one(v3(0.8, 0.5, 0.3), Vec3::ONE, Kind::Stands, &[]).contains("cut into each other"));
    assert!(one(v3(0.0, 0.5, 0.0), Vec3::splat(0.4), Kind::Stands, &[]).contains("inside"));
    assert!(one(v3(3.0, 0.7, 0.0), Vec3::ONE, Kind::Stands, &[]).contains("floats"));
    assert!(one(v3(0.3, 0.5, 0.25), v3(1.0, 1.0, 1.0), Kind::Stands, &["a"]).contains("one plane"));
    assert!(one(v3(0.0, 0.5, 0.0), v3(4.0, 0.2, 0.2), Kind::Runs, &["a"]).contains("without an opening"));
    assert!(one(v3(0.0, 2.5, 0.0), Vec3::ONE, Kind::Held, &["a"]).contains("held by nothing"));
    assert_eq!(one(v3(0.0, 1.5, 0.0), v3(0.5, 1.0, 0.5), Kind::Held, &["a"]), "");
}
