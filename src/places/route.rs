//! Makes the race courses of a map: from the places a course is to pass it
//! finds a free way between them and sets the gates along it.
//! `COURSES=AlpineTarn cargo test --release make_courses -- --ignored`
use super::*;
use std::collections::{BinaryHeap, HashMap};

/// Name, and the places it passes: each gets a gate there, its middle at this height.
pub type Route = (&'static str, Vec<Vec3>);

fn free(p: Vec3, r: f32) -> bool {
    !solid::is_solid(p) && solid::push_out(p, r).is_none()
}

fn clear(a: Vec3, b: Vec3, r: f32, wet: G) -> bool {
    let n = (a.distance(b) / 0.5).ceil() as usize;
    (0..=n).all(|k| { let p = a.lerp(b, k as f32 / n.max(1) as f32); p.y > height(p, wet) + 0.7 && free(p, r) })
}

const E: f32 = 2.0;

/// Height of the ground or the water.
type G<'a> = &'a dyn Fn(f32, f32) -> f32;

/// The way from a to b on a grid; it keeps away from walls and near the
/// height it began and ends at.
fn way(a: Vec3, b: Vec3, wet: G, high: f32) -> Option<Vec<Vec3>> {
    if clear(a, b, 1.3, wet) && (0..=20).all(|k| { let q = a.lerp(b, k as f32 / 20.0); q.y > height(q, wet) + 1.6 && q.y < height(q, wet) + high }) {
        return Some(vec![a, b]);
    }
    let key = |p: Vec3| ((p.x / E).round() as i32, (p.y / E).round() as i32, (p.z / E).round() as i32);
    let at = |k: (i32, i32, i32)| Vec3::new(k.0 as f32, k.1 as f32, k.2 as f32) * E;
    let (s, t) = (key(a), key(b));
    let mut cost: HashMap<(i32, i32, i32), Option<f32>> = HashMap::new();
    let mut best = HashMap::from([(s, (0.0f32, s))]);
    let mut open = BinaryHeap::from([(std::cmp::Reverse((a.distance(b) * 16.0) as u32), s)]);
    let mut count = 0;
    while let Some((_, k)) = open.pop() {
        if k == t {
            let mut l = vec![b];
            let mut q = best[&k].1;
            while q != s {
                l.push(at(q));
                q = best[&q].1;
            }
            l.push(a);
            l.reverse();
            return Some(l);
        }
        count += 1;
        if count > 400_000 {
            return None;
        }
        let g = best[&k].0;
        for d in 0..27 {
            let n = (k.0 + d % 3 - 1, k.1 + d / 3 % 3 - 1, k.2 + d / 9 - 1);
            if d == 13 {
                continue;
            }
            let c = if n == t || n == s { Some(1.0) } else {
                *cost.entry(n).or_insert_with(|| {
                    let p = at(n);
                    if p.x.abs().max(p.z.abs()) > 495.0 {
                        return None;
                    }
                    let up = p.y - height(p, wet);
                    let near = p.distance(a).min(p.distance(b)) < 9.0;
                    if up < if near { 1.0 } else { 2.0 } || !free(p, 1.15) {
                        return None;
                    }
                    Some(1.0 + if !near && !free(p, 3.0) { 1.6 } else { 0.0 } + ((up - high) * 0.12).max(0.0))
                })
            };
            let Some(c) = c else { continue };
            let l = g + at(n).distance(at(k)) * c * if n.1 != k.1 { 1.12 } else { 1.0 };
            if best.get(&n).is_none_or(|o| l < o.0 - 1e-3) {
                best.insert(n, (l, k));
                open.push((std::cmp::Reverse(((l + at(n).distance(b)) * 16.0) as u32), n));
            }
        }
    }
    None
}

fn height(p: Vec3, wet: G) -> f32 {
    wet(p.x, p.z)
}

/// A gate can stand here, looking along d.
fn stands(c: Vec3, d: Vec3, wet: G) -> bool {
    let side = Vec3::new(d.z, 0.0, -d.x).normalize_or_zero();
    let foot = c - Vec3::Y * 1.25;
    foot.y > height(c, wet) + 0.85
        && [-1.0f32, -0.5, 0.0, 0.5, 1.0].iter().all(|s| [0.15f32, 0.5, 1.0].iter().all(|y| [-0.35f32, 0.0, 0.35].iter().all(|t| {
            let v = Vec3::new(side.x * t.cos() + side.z * t.sin(), 0.0, side.z * t.cos() - side.x * t.sin());
            free(foot + v * *s * 2.35 + Vec3::Y * 2.5 * *y, 0.3)
        })))
}

/// Gates for a route, or what is wrong.
pub fn gates(places: &[Vec3], space: f32, wet: G, high: f32) -> Result<Vec<(f32, f32, f32, u8)>, String> {
    let mut out: Vec<Vec3> = vec![places[0]];
    for (i, w) in places.windows(2).enumerate() {
        let l = way(w[0], w[1], wet, high).ok_or(format!("no way from place {i} {:.0} to {:.0}", w[0], w[1]))?;
        // points every metre, rounded off
        let mut p: Vec<Vec3> = Vec::new();
        for s in l.windows(2) {
            let n = s[0].distance(s[1]).ceil().max(1.0) as usize;
            p.extend((0..n).map(|k| s[0].lerp(s[1], k as f32 / n as f32)));
        }
        p.push(w[1]);
        for _ in 0..12 {
            for k in 1..p.len() - 1 {
                let q = (p[k - 1] + p[k] * 2.0 + p[k + 1]) * 0.25;
                if free(q, 1.1) && q.y > height(q, wet) + 1.4 {
                    p[k] = q;
                }
            }
        }
        let total = p.len() as f32;
        let mut at = 0usize;
        // as even as it goes
        let step = total / (total / space).round().max(1.0);
        while at + 1 < p.len() {
            let from = p[at];
            let far = ((at as f32 + step * 1.25) as usize).min(p.len() - 1);
            let good = |k: usize, gap: usize| {
                let c = p[k];
                let end = k == p.len() - 1;
                let d = p[(k + 3).min(p.len() - 1)] - p[k.saturating_sub(3)];
                let flat = Vec3::new(d.x, 0.0, d.z).normalize_or_zero();
                clear(from, c, 0.75, wet) && (end || p.len() - 1 - k > gap && k > at + gap && stands(c, flat, wet))
            };
            let wish = (at as f32 + step).round() as usize;
            let next = (at + 1..=far).filter(|k| good(*k, 7)).min_by_key(|k| k.abs_diff(wish.min(p.len() - 1)));
            // a bend too narrow for a gate: straight on as far as one sees
            let next = next.or_else(|| (at + 1..p.len().min(at + 46)).filter(|k| good(*k, 7)).min_by_key(|k| k.abs_diff(wish)))
                .or_else(|| (at + 1..p.len().min(at + 46)).filter(|k| good(*k, 3)).max_by_key(|k| (*k).min(p.len() - 1 - *k)));
            let Some(k) = next else { return Err(format!("no gate after {from:.0} on the way to {:.0}", w[1])) };
            out.push(p[k]);
            at = k;
        }
    }
    let r = |v: f32| (v * 10.0).round() / 10.0;
    let n = out.len();
    let list: Vec<_> = out.iter().enumerate().map(|(i, c)| (r(c.x), r(c.y - 1.25), r(c.z), if i == n - 1 { 5 } else { 0 })).collect();
    // what the map asks for has to be possible as well (same rule as the test in places.rs)
    let all = super::gates_of(&list);
    for (i, g) in all.iter().enumerate() {
        if i > 0 && (g.c - all[i - 1].c).normalize_or_zero().dot(Vec3::new(g.yaw.sin(), 0.0, g.yaw.cos())) < 0.36 {
            return Err(format!("FAILED gate {i} at {:.0} touches: flat angle", g.c));
        }
        if solid::stop_at(g.c + Vec3::Y * 0.4, g.c - Vec3::Y * 0.85).is_some() || g.c.y < height(g.c, wet) + 0.85 {
            return Err(format!("FAILED gate {i} at {:.0} touches: too low", g.c));
        }
        let side = Vec3::new(g.yaw.cos(), 0.0, -g.yaw.sin()) * (g.half_width() + 0.1);
        for (s, y) in [-1.0f32, -0.5, 0.0, 0.5, 1.0].iter().flat_map(|s| [0.15, 0.5, 1.0].map(|y| (*s, y))) {
            if !free(g.c + side * s + Vec3::Y * g.height() * y, 0.25) {
                return Err(format!("FAILED gate {i} at {:.0} touches: side {s} height {y}", g.c));
            }
        }
    }
    Ok(list)
}
