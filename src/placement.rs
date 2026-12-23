//! Puts map objects where they belong. The map boxes come from full-size
//! game maps while the ground is a 250x250 grid, so on slopes the two
//! disagree: buildings end up inside hills, below the floor or in the air.
use super::*;

/// boxes that stand for natural rock and snow mounds, drawn as crags
pub fn is_crag(l: &Landmark) -> bool {
    let near = |c: [f32; 3]| (l.2.r - c[0]).abs() < 0.006 && (l.2.g - c[1]).abs() < 0.006 && (l.2.b - c[2]).abs() < 0.006;
    l.1.min_element() >= 1.5 && l.1.x.max(l.1.z) >= 4.0 && (near([0.52, 0.50, 0.46]) || near([0.88, 0.92, 0.97]))
}

/// terrain heights under a box, sorted
fn ground_under(terr: &Terrain, c: Vec3, sz: Vec3) -> [f32; 25] {
    let mut g = [0.0; 25];
    for (k, v) in g.iter_mut().enumerate() {
        let (i, j) = ((k % 5) as f32 * 0.25 - 0.5, (k / 5) as f32 * 0.25 - 0.5);
        *v = terr.height(c.x + sz.x * 0.96 * i, c.z + sz.z * 0.96 * j);
    }
    g.sort_by(f32::total_cmp);
    g
}

/// Indices of boxes that overlap or touch (within `gap`), grouped.
fn clusters(boxes: &[Landmark], gap: f32) -> Vec<Vec<usize>> {
    let mut root: Vec<usize> = (0..boxes.len()).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_by(|&a, &b| (boxes[a].0.x - boxes[a].1.x * 0.5).total_cmp(&(boxes[b].0.x - boxes[b].1.x * 0.5)));
    for (n, &a) in order.iter().enumerate() {
        let (ca, ha) = (boxes[a].0, boxes[a].1 * 0.5);
        for &b in &order[n + 1..] {
            let (cb, hb) = (boxes[b].0, boxes[b].1 * 0.5);
            if cb.x - hb.x > ca.x + ha.x + gap {
                break;
            }
            let (d, h) = ((ca - cb).abs(), ha + hb + Vec3::splat(gap));
            if d.y < h.y && d.z < h.z {
                let (ra, rb) = (find(&mut root, a), find(&mut root, b));
                root[ra] = rb;
            }
        }
    }
    let mut out: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for i in 0..boxes.len() {
        out.entry(find(&mut root, i)).or_default().push(i);
    }
    out.into_values().collect()
}

/// Raw map boxes in, boxes on their ground out: groups that lie mostly
/// below the surface are lifted onto it as a whole. Groups on the race course
/// keep their place, the gates were set around them. The order stays, later
/// steps depend on it. False: the box sticks in a steep slope and gets no
/// level site.
pub fn settle(raw: Vec<Landmark>, terr: &Terrain, gates: &[Gate]) -> Vec<(Landmark, bool)> {
    let mut out: Vec<(Landmark, bool)> = raw.iter().map(|l| (*l, true)).collect();
    for group in clusters(&raw, 0.4) {
        let (mut all, mut below) = (0.0, 0.0);
        let mut need: Vec<f32> = Vec::new();
        let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for &i in &group {
            let (c, sz, _) = raw[i];
            let g = ground_under(terr, c, sz);
            let bot = c.y - sz.y * 0.5;
            let area = sz.x * sz.z;
            all += area * sz.y;
            below += area * g.iter().map(|h| (h - bot).clamp(0.0, sz.y)).sum::<f32>() / g.len() as f32;
            lo = lo.min(c - sz * 0.5);
            hi = hi.max(c + sz * 0.5);
            let on_top = group.iter().any(|&j| j != i && box_supported_by(c, sz, raw[j].0, raw[j].1));
            if !on_top {
                need.push(g[12] - bot);
            }
        }
        let at_gate = |lo: Vec3, hi: Vec3| {
            gates.iter().any(|g| {
                g.c.x > lo.x - 12.0 && g.c.x < hi.x + 12.0 && g.c.z > lo.z - 12.0 && g.c.z < hi.z + 12.0 && g.c.y < hi.y + 8.0
            })
        };
        let on_course = at_gate(lo, hi);
        let mut lift = 0.0;
        let crag = group.iter().all(|&i| is_crag(&raw[i]));
        if below > all * 0.45 && !on_course && !crag {
            need.sort_by(f32::total_cmp);
            lift = need.get(need.len() / 2).copied().unwrap_or(0.0).max(0.0);
        }
        for &i in &group {
            let (mut c, sz, _) = raw[i];
            c.y += lift;
            out[i].0 .0 = c;
            if !at_gate(c - sz * 0.5, c + sz * 0.5) {
                let g = ground_under(terr, c, sz);
                let (bot, top) = (c.y - sz.y * 0.5, c.y + sz.y * 0.5);
                let covered = g.iter().filter(|h| **h > top - 0.1).count();
                // rock may poke out of a slope, a house may not
                let rise = g[22] - g[2];
                let steep = (rise > sz.y * 0.8 && g[22] - bot > sz.y * 0.6) || rise > 0.55 * sz.x.hypot(sz.z).max(6.0);
                if covered > if is_crag(&raw[i]) { 16 } else { 9 } || (steep && !is_crag(&raw[i]) && sz.y > 2.0) {
                    out[i].1 = false;
                }
            }
        }
    }
    out
}

/// Cut level building sites into slopes: inside a building the ground must
/// not rise through the floor. Returns true when the terrain changed.
pub fn level_sites(boxes: &[Landmark], terr: &mut Terrain, pad: Vec3) -> bool {
    let side = (terr.h.len() as f32).sqrt().round() as usize;
    if side < 3 {
        return false;
    }
    let (ox, oz, sx, sz) = active_map_bounds();
    let (cx, cz) = (sx / (side - 1) as f32, sz / (side - 1) as f32);
    let old = terr.h.clone();
    for l in boxes {
        let (c, s, _) = *l;
        if is_crag(l) || is_water(l) || s.y < 2.5 || s.x.min(s.z) < 4.0 {
            continue;
        }
        let g = ground_under(terr, c, s);
        let bot = c.y - s.y * 0.5;
        // the low side of the slope is the doorstep; a cellar below ground
        // stays covered
        let level = bot.max(g[2]);
        if bot > g[2] + 6.0 || g[22] - level < 0.5 || g[22] - level > s.y * 0.8 {
            continue;
        }
        let (hx, hz) = (s.x * 0.5 + cx * 0.75, s.z * 0.5 + cz * 0.75);
        let lo = |v: f32, o: f32, d: f32| (((v - o) / d).ceil().max(0.0) as usize).min(side);
        for j in lo(c.z - hz, oz, cz)..lo(c.z + hz, oz, cz) {
            for i in lo(c.x - hx, ox, cx)..lo(c.x + hx, ox, cx) {
                let (x, z) = (ox + cx * i as f32, oz + cz * j as f32);
                if (x - pad.x).hypot(z - pad.z) < 16.0 {
                    continue;
                }
                let h = &mut terr.h[j * side + i];
                *h = h.min(level - 0.05);
            }
        }
    }
    terr.h != old
}

/// Copy changed heights into the drawn ground and relight it.
pub fn sync_relief(relief: &mut Mesh, terr: &Terrain) {
    let side = (terr.h.len() as f32).sqrt().round() as usize;
    if side < 3 || relief.vertices.len() < terr.h.len() {
        return;
    }
    let (_, _, sx, sz) = active_map_bounds();
    let (cx, cz) = (sx / (side - 1) as f32, sz / (side - 1) as f32);
    let n = side - 1;
    let moved: Vec<bool> = terr.h.iter().zip(&relief.vertices).map(|(h, v)| (h - v.position.y).abs() > 1e-3).collect();
    for j in 0..side {
        for i in 0..side {
            let k = j * side + i;
            let (il, ir, jl, jr) = (i.saturating_sub(1), (i + 1).min(n), j.saturating_sub(1), (j + 1).min(n));
            if !(moved[k] || moved[j * side + il] || moved[j * side + ir] || moved[jl * side + i] || moved[jr * side + i]) {
                continue;
            }
            let gx = (terr.h[j * side + ir] - terr.h[j * side + il]) / ((ir - il) as f32 * cx);
            let gz = (terr.h[jr * side + i] - terr.h[jl * side + i]) / ((jr - jl) as f32 * cz);
            let nm = Vec3::new(-gx, 1.0, -gz).normalize();
            relief.vertices[k].position.y = terr.h[k];
            relief.vertices[k].normal = Vec4::new(nm.x, nm.y, nm.z, 0.86);
        }
    }
}

/// Lifted neighbours and dug out sites leave some buildings with nothing under
/// them. They stay all the same, with their walls drawn down to the new ground.
pub fn bring_back(boxes: &mut Vec<Landmark>, standing: Vec<Landmark>, terr: &Terrain) {
    // the same place and base, at any height
    let key = |l: &Landmark| [l.0.x, l.0.z, l.1.x, l.1.z].map(f32::to_bits);
    let have: std::collections::HashSet<_> = boxes.iter().map(key).collect();
    let first = boxes.len();
    boxes.extend(standing.into_iter().filter(|l| !have.contains(&key(l))));
    for i in first..boxes.len() {
        let (c, sz, _) = boxes[i];
        let (bot, top) = (c.y - sz.y * 0.5, c.y + sz.y * 0.5);
        let low = ground_under(terr, c, sz)[0] - 0.9;
        let held = boxes.iter().enumerate().any(|(j, b)| j != i && box_supported_by(c, sz, b.0, b.1));
        if !held && !is_water(&boxes[i]) && bot > low && bot - low < 30.0 {
            boxes[i].0.y = (low + top) * 0.5;
            boxes[i].1.y = top - low;
        }
    }
}

/// Last pass over the finished boxes: drop only what the ground hides completely.
pub fn clean_up(boxes: Vec<Landmark>, terr: &Terrain) -> Vec<Landmark> {
    boxes
        .into_iter()
        .filter(|l| is_water(l) || ground_under(terr, l.0, l.1)[0] < l.0.y + l.1.y * 0.5 - 0.03)
        .collect()
}

/// Groups of boxes that touch nothing below them come down to the ground as a
/// whole. The few that would then stand in the way of the course go.
pub fn set_down(boxes: &mut Vec<Landmark>, terr: &Terrain, blocks: impl Fn(Vec3, Vec3) -> bool) {
    let mut gone = vec![false; boxes.len()];
    for group in clusters(boxes, 0.6) {
        if group.iter().any(|&i| is_water(&boxes[i])) {
            continue;
        }
        let gap = |&i: &usize| boxes[i].0.y - boxes[i].1.y * 0.5 - ground_under(terr, boxes[i].0, boxes[i].1)[0];
        let gap = group.iter().map(gap).fold(f32::INFINITY, f32::min);
        let down = Vec3::Y * (gap + 0.3);
        if gap > 0.0 {
            let bad = group.iter().any(|&i| blocks(boxes[i].0 - down, boxes[i].1));
            for &i in &group {
                boxes[i].0 -= down;
                gone[i] = bad;
            }
        }
    }
    let mut gone = gone.into_iter();
    boxes.retain(|_| !gone.next().unwrap());
    // buildings that only lean on a neighbour get walls down to the ground
    for i in 0..boxes.len() {
        let (c, sz, _) = boxes[i];
        if is_water(&boxes[i]) || sz.x.min(sz.z) < 4.0 || sz.y < 3.0 {
            continue;
        }
        let bot = c.y - sz.y * 0.5;
        let gap = bot - ground_under(terr, c, sz)[0];
        if gap < 0.3 || gap > sz.y {
            continue;
        }
        let under = |o: &Landmark| {
            let (d, h) = ((c - o.0).abs(), (sz + o.1) * 0.5);
            d.x < h.x && d.z < h.z && d.y < h.y + 0.6 && o.0.y - o.1.y * 0.5 < bot - 0.2
        };
        let low = Vec3::Y * (gap + 0.3) * 0.5;
        if !boxes.iter().enumerate().any(|(j, o)| j != i && under(o)) && !blocks(c - low, sz + low * 2.0) {
            boxes[i].0 -= low;
            boxes[i].1 += low * 2.0;
        }
    }
}

/// Gates must stand on the ground, not in it, and in reach of each other.
pub fn settle_gates(gates: &mut [Gate], terr: &Terrain) {
    let far = |a: Vec3, b: Vec3| (a.x - b.x).hypot(a.z - b.z);
    for i in 1..gates.len().saturating_sub(1) {
        let (a, b) = (gates[i - 1].c, gates[i + 1].c);
        // a stray map coordinate: a kilometre off between two neighbours
        if far(a, b) < 150.0 && far(gates[i].c, a) > 1000.0 && far(gates[i].c, b) > 1000.0 {
            gates[i].c = (a + b) * 0.5;
            let d = b - a;
            if d.length() > 1.0 {
                gates[i].yaw = d.x.atan2(d.z);
            }
        }
    }
    for g in gates {
        let n = g.normal();
        let side = Vec3::new(n.z, 0.0, -n.x) * g.half_width();
        let ground = [-1.0, 0.0, 1.0].map(|k| {
            let p = g.c + side * k;
            terr.height(p.x, p.z)
        });
        g.c.y = g.c.y.max(ground.into_iter().fold(f32::NEG_INFINITY, f32::max) + 0.05);
    }
}

/// Nothing grows on a cliff face, and crates and barriers need level ground:
/// on a slope a boulder takes their place.
pub fn settle_scatter(out: &mut Vec<Obstacle>, terr: &Terrain) {
    out.retain(|o| !o.tree || terr.normal(o.p.x, o.p.z).y > 0.58);
    for o in out {
        if matches!(o.sp, Species::Crate | Species::Barrier) && terr.normal(o.p.x, o.p.z).y < 0.93 {
            *o = Obstacle::new(o.p, o.r, Species::Boulder);
        }
    }
}

/// Rocks and snow mounds as weathered crags that fill their box, so what
/// you see is what you hit.
pub fn build_crags(landmarks: &[Landmark], pal: &Palette) -> Vec<Mesh> {
    const RINGS: usize = 10;
    const SEGS: usize = 16;
    let mut out: Vec<Mesh> = Vec::new();
    for l in landmarks.iter().filter(|l| is_crag(l)) {
        if out.last().is_none_or(|m| m.vertices.len() + 200 > u16::MAX as usize) {
            out.push(Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None });
        }
        let m = out.last_mut().unwrap();
        let (c, h) = (l.0, l.1 * 0.5);
        let s = vn_hash(c.x * 0.31, c.z * 0.17, 3.7) * 50.0;
        let icy = l.2.b > 0.9;
        let at = |i: usize, j: usize| {
            let (sy, cy) = (i as f32 / RINGS as f32 * std::f32::consts::PI).sin_cos();
            let (sa, ca) = ((j % SEGS) as f32 / SEGS as f32 * std::f32::consts::TAU + 0.2).sin_cos();
            let d = Vec3::new(sy * ca, cy, sy * sa);
            // superellipsoid: between a ball and the box
            let k = (d.x.abs().powi(5) + d.y.abs().powi(5) + d.z.abs().powi(5)).powf(-0.2);
            let q = d * k;
            let rough = 1.0 - 0.20 * vnoise2(q.x * 1.9 + s, q.z * 1.9 + q.y * 1.3, s) - 0.12 * vnoise2(q.z * 4.3 - s, q.x * 4.1 + q.y * 3.7, s + 5.0);
            c + q * h * (rough + 0.06).min(1.0)
        };
        let base = m.vertices.len() as u16;
        for i in 0..=RINGS {
            for j in 0..=SEGS {
                let p = at(i, j);
                // slope from the neighbours, poles point straight up or down
                let n = if i == 0 {
                    Vec3::Y
                } else if i == RINGS {
                    Vec3::NEG_Y
                } else {
                    (at(i, j + 1) - at(i, j + SEGS - 1)).cross(at(i - 1, j) - at(i + 1, j)).normalize_or(Vec3::Y)
                };
                let n = if n.dot(p - c) < 0.0 { -n } else { n };
                let snow = icy || (pal.snow && n.y > 0.55);
                let k = 0.80 + 0.20 * n.y.max(0.0);
                let rgb = if snow { [0.93, 0.96, 1.0] } else { pal.cliff.map(|c| (c * k).min(1.0)) };
                // texture scale in metres around and up the rock
                let uv = if n.y.abs() > 0.7 { vec2(p.x, p.z) } else { vec2(p.x + p.z, p.y) } * 0.09;
                let mut v = Vertex::new2(p, uv, Color::new(rgb[0], rgb[1], rgb[2], 1.0));
                v.normal = Vec4::new(n.x, n.y, n.z, 0.88);
                m.vertices.push(v);
            }
        }
        let ring = SEGS as u16 + 1;
        for i in 0..RINGS as u16 {
            for j in 0..SEGS as u16 {
                let q = base + i * ring + j;
                m.indices.extend_from_slice(&[q, q + 1, q + ring + 1, q, q + ring + 1, q + ring]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2 km map, ground rising along x by `slope`
    fn hill(slope: f32) -> Terrain {
        set_active_map_bounds(-1000.0, -1000.0, 2000.0, 2000.0);
        Terrain { h: (0..251 * 251).map(|k| ((k % 251) as f32 * 8.0 - 1000.0) * slope).collect() }
    }
    const STONE: Color = Color::new(0.56, 0.54, 0.5, 1.0);

    #[test]
    fn buried_groups_come_up_whole_and_course_groups_stay() {
        let t = hill(0.0);
        let hall: Landmark = (Vec3::new(50.0, -9.0, 50.0), Vec3::new(20.0, 10.0, 20.0), STONE);
        let hut: Landmark = (Vec3::new(50.0, -2.0, 50.0), Vec3::new(8.0, 4.0, 8.0), STONE);
        let out: Vec<Landmark> = settle(vec![hall, hut], &t, &[]).into_iter().map(|b| b.0).collect();
        assert_eq!(out.len(), 2);
        assert!((out[0].0.y - 5.0).abs() < 0.1, "stands on the ground: {:?}", out[0].0);
        assert!((out[1].0.y - out[0].0.y - 7.0).abs() < 1e-3, "the group stays together");
        let gate = Gate { c: Vec3::new(50.0, -5.0, 50.0), yaw: 0.0, flash: 0.0, shape: 0 };
        assert_eq!(settle(vec![hall], &t, &[gate])[0].0 .0, hall.0);
    }

    #[test]
    fn houses_in_a_mountainside_stay_without_a_level_site() {
        let t = hill(1.2);
        let inside: Landmark = (Vec3::new(100.0, 122.0, 0.0), Vec3::new(30.0, 8.0, 30.0), STONE);
        let out = settle(vec![inside], &t, &[]);
        assert!(out.len() == 1 && !out[0].1);
        let t = hill(0.1);
        let fine: Landmark = (Vec3::new(100.0, 14.0, 0.0), Vec3::new(20.0, 9.0, 20.0), STONE);
        assert!(settle(vec![fine], &t, &[])[0].1);
    }

    #[test]
    fn sites_are_cut_level_but_never_at_the_pad() {
        let mut t = hill(0.2);
        let shed: Landmark = (Vec3::new(100.0, 23.0, 0.0), Vec3::new(30.0, 10.0, 30.0), STONE);
        let before = t.height(112.0, 0.0);
        assert!(level_sites(&[shed], &mut t, Vec3::new(400.0, 0.0, 0.0)));
        assert!(before > 21.0 && t.height(112.0, 0.0) < 18.5, "{before} -> {}", t.height(112.0, 0.0));
        let mut t = hill(0.2);
        assert!(!level_sites(&[shed], &mut t, Vec3::new(100.0, 0.0, 0.0)) || (t.height(100.0, 0.0) - 20.0).abs() < 0.1);
    }

    #[test]
    fn buildings_that_lost_their_ground_come_back_on_it() {
        let t = hill(0.0);
        let have: Landmark = (Vec3::new(0.0, 3.0, 0.0), Vec3::new(8.0, 6.0, 8.0), STONE);
        let lost: Landmark = (Vec3::new(60.0, 13.0, 0.0), Vec3::new(8.0, 6.0, 8.0), STONE);
        let mut l = vec![have];
        bring_back(&mut l, vec![have, lost], &t);
        assert_eq!(l.len(), 2);
        assert!((l[1].0.y + l[1].1.y * 0.5 - 16.0).abs() < 1e-3 && l[1].0.y - l[1].1.y * 0.5 < 0.0, "{:?}", l[1]);
    }

    #[test]
    fn floating_groups_come_down_but_not_onto_the_course() {
        let t = hill(0.0);
        let b = |x: f32, y: f32| -> Landmark { (Vec3::new(x, y, 0.0), Vec3::new(4.0, 2.0, 4.0), STONE) };
        let mut l = vec![b(0.0, 1.0), b(0.0, 3.0), b(40.0, 9.0), b(40.0, 11.0), b(80.0, 9.0)];
        set_down(&mut l, &t, |c, _| c.x > 60.0);
        let y: Vec<f32> = l.iter().map(|b| (b.0.y * 10.0).round() / 10.0).collect();
        assert_eq!(y, [1.0, 3.0, 0.7, 2.7]);
        // leans on the first and hangs 3 m over the ground
        let mut l = vec![(Vec3::new(0.0, 10.0, 0.0), Vec3::new(8.0, 20.0, 8.0), STONE), (Vec3::new(8.0, 8.0, 0.0), Vec3::new(8.0, 10.0, 8.0), STONE)];
        set_down(&mut l, &t, |_, _| false);
        assert!((l[1].0.y + l[1].1.y * 0.5 - 13.0).abs() < 1e-3 && l[1].0.y - l[1].1.y * 0.5 < 0.0, "{:?}", l[1]);
    }

    #[test]
    fn only_hidden_boxes_are_dropped() {
        let t = hill(0.0);
        let b = |y: f32, x: f32| -> Landmark { (Vec3::new(x, y, 0.0), Vec3::new(4.0, 2.0, 4.0), STONE) };
        // on the ground, stacked on it, underground, in the air
        let out = clean_up(vec![b(1.0, 0.0), b(3.0, 0.0), b(-3.0, 40.0), b(20.0, 80.0)], &t);
        assert_eq!(out.len(), 3);
        assert!(out.iter().all(|l| l.0.x != 40.0));
    }

    #[test]
    fn gates_are_dug_out_and_strays_brought_back() {
        let t = hill(0.0);
        let g = |x: f32, y: f32| Gate { c: Vec3::new(x, y, 0.0), yaw: 0.0, flash: 0.0, shape: 0 };
        let mut gates = [g(0.0, 1.0), g(990.0 + 600.0, 1.0), g(40.0, -12.0)];
        settle_gates(&mut gates, &t);
        assert_eq!(gates[1].c.x, 20.0);
        assert!(gates.iter().all(|g| g.c.y >= 0.0));
        assert_eq!(gates[0].c.y, 1.0, "good gates don't move");
    }

    #[test]
    fn crags_stay_inside_their_box() {
        let l: Landmark = (Vec3::new(5.0, 2.0, 9.0), Vec3::new(20.0, 12.0, 30.0), Color::new(0.52, 0.5, 0.46, 1.0));
        assert!(is_crag(&l));
        let m = &build_crags(&[l], &palette_for("AlpineRide"))[0];
        let mut far = Vec3::ZERO;
        for v in &m.vertices {
            let d = (v.position - l.0).abs();
            assert!(d.cmple(l.1 * 0.5 + 0.01).all(), "{d}");
            far = far.max(d);
        }
        assert!(far.cmpgt(l.1 * 0.5 * 0.75).all(), "fills the box: {far}");
    }
}
