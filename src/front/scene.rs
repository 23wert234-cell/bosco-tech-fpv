//! How a FRONT looks: what stands still is baked into meshes once, what moves
//! is stamped into one a frame. Only the torn trees can be run into, they are
//! obstacles like all others; craters, ruts and trenches lie on the ground.
use super::models::*;
use super::*;
use crate::minigames::geo::{fade, mul, rgb, Geo};

const MAX_PARTS: usize = 260;
const MUD: Color = Color::new(0.20, 0.155, 0.105, 1.0);
/// further away than this nobody sees the details
const NEAR: f32 = 220.0;

struct Part {
    p: Vec3,
    v: Vec3,
    age: f32,
    life: f32,
    r: (f32, f32),
    col: Color,
}

struct Baked {
    at: Vec3,
    r: f32,
    /// not there from further away
    to: f32,
    mesh: StaticMesh,
}

#[derive(Default)]
pub struct Scenery {
    models: Option<Box<Models>>,
    /// waits for the first picture: a mesh needs a window
    raw: Vec<(Vec3, f32, f32, Geo)>,
    still: Vec<Baked>,
    /// things that don't move, as they are now
    things: Vec<Option<(u8, Baked)>>,
    smokes: Vec<Vec3>,
    parts: Vec<Part>,
    solid: Geo,
    glow: Geo,
    flashes: Vec<(Vec3, f32)>,
    pub shake: f32,
    seed: u32,
    puff: f32,
}

/// Trees are cut so far from things, and from ways.
fn is_free(f: &Field, x: f32, z: f32, things: f32, ways: f32) -> bool {
    let p = [x, 0.0, z];
    f.spots.iter().filter(|s| !field::drives(s.kind)).all(|s| field::flat(s.at, p) > things)
        && f.starts.iter().flatten().all(|s| field::flat(*s, p) > things)
        && f.ways.iter().all(|w| w.pts.windows(2).all(|q| {
            let (a, b) = (vec2(q[0][0], q[0][2]), vec2(q[1][0], q[1][2]));
            let d = b - a;
            let k = ((vec2(x, z) - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
            (a + d * k).distance(vec2(x, z)) > ways
        }))
}

/// Neither a slope nor a wall, and dry.
fn is_level(terr: &Terrain, x: f32, z: f32, r: f32) -> bool {
    let h = terr.height(x, z);
    [(r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)].iter().all(|d| (terr.height(x + d.0, z + d.1) - h).abs() < 0.3 + 0.35 * r)
}

/// A hole with a rim of thrown up earth, as it is seen from above.
fn crater(g: &mut Geo, at: Vec3, r: f32, terr: &Terrain, rnd: &mut Rnd) {
    let n = 14;
    let wild: Vec<f32> = (0..n).map(|_| 0.85 + 0.3 * rnd.f()).collect();
    // radius, height over the ground, how bright
    let rings = [(0.45, 0.15, 0.42), (0.78, 0.18, 0.62), (1.0, 0.36, 1.35), (1.28, 0.17, 1.1), (1.75, -0.08, 0.95)];
    let first = g.v.len() as u16;
    // (the drawn ground lies a little over `height` between its corners)
    g.vert(at + Vec3::Y * 0.15, Vec2::ZERO, mul(MUD, 0.35), Vec3::Y, 1.0);
    for (i, (k, up, c)) in rings.iter().enumerate() {
        for (j, w) in wild.iter().enumerate() {
            let (s, co) = (j as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
            let (x, z) = (at.x + s * r * k * w, at.z + co * r * k * w);
            let tilt = [-0.2, -0.75, 0.0, 0.7, 0.3][i];
            let y = terr.height(x, z) + up * (0.6 + 0.25 * r) * if i == 2 { w * w } else { 1.0 };
            g.vert(vec3(x, y, z), Vec2::ZERO, mul(MUD, c * (0.85 + 0.3 * rnd.f())), vec3(s * tilt, 1.0, co * tilt).normalize(), 1.0);
        }
    }
    let n = n as u16;
    for j in 0..n {
        let (a, b) = (first + 1 + j, first + 1 + (j + 1) % n);
        g.i.extend([first, a, b]);
        for i in 0..rings.len() as u16 - 1 {
            let (o, p) = (i * n, (i + 1) * n);
            g.i.extend([a + o, a + p, b + p, a + o, b + p, b + o]);
        }
    }
}

/// Two ruts where the vehicles drive, with mud between them here and there.
fn ruts(g: &mut Geo, w: &Way, terr: &Terrain, rnd: &mut Rnd) {
    let on = |p: Vec3| p.with_y(terr.height(p.x, p.z) + 0.09);
    let mut s = 0.0;
    let mut was: Option<[Vec3; 6]> = None;
    while s < w.long {
        let (at, yaw) = w.at(s);
        let side = Quat::from_rotation_y(yaw) * Vec3::X;
        let c = Vec3::from(at) + side * 0.25 * rnd.s();
        let wide = 0.24 + 0.14 * rnd.f();
        let now = [-1.15 - wide, -1.15 + wide, 1.15 - wide, 1.15 + wide, -0.75, 0.75].map(|x| on(c + side * x));
        if let Some(l) = was {
            for (a, b, k) in [(0, 1, 0.95), (2, 3, 0.95), (4, 5, 1.45)] {
                if k > 1.0 && rnd.f() < 0.8 || now[a].distance(l[a]) > 4.0 {
                    continue;
                }
                g.quad([l[a], l[b], now[b], now[a]], mul(MUD, k * (0.85 + 0.3 * rnd.f())), if k < 1.0 { 0.45 } else { 0.9 });
            }
        }
        was = Some(now);
        s += 2.2;
    }
}

fn baked(raw: (Vec3, f32, f32, Geo)) -> Baked {
    Baked { at: raw.0, r: raw.1, to: raw.2, mesh: StaticMesh::new(&raw.3.mesh(None, 1.0)) }
}

impl Scenery {
    /// The models stay, they are the same everywhere.
    pub fn empty(self) -> Scenery {
        Scenery { models: self.models, seed: 77, ..Default::default() }
    }

    pub fn build(&mut self, f: &Field, terr: &Terrain) {
        let mut r = Rnd(f.spots.len() as u32 + (f.mid[0] * 7.0 + f.mid[1] * 13.0).abs() as u32);
        self.models.get_or_insert_with(|| Box::new(Models::new()));
        let h = |x: f32, z: f32| terr.height(x, z);
        for side in [0u8, 1] {
            let sign = if side == 0 { -1.0 } else { 1.0 };
            // trenches: one along the line, one at the back, with a way between
            // them; in zigzag, so that no blast runs along it
            for (row, u) in [26.0f32, 70.0].into_iter().enumerate() {
                let mut g = Geo::default();
                let mut piece: Vec<Vec3> = Vec::new();
                let mut all = Vec::new();
                for i in 0..=22 {
                    let v = -55.0 + i as f32 * 5.0;
                    let p = f.to_map(sign * (u + if i % 2 == 0 { 1.7 } else { -1.7 } + 3.0 * (v * 0.06 + row as f32).sin()), v);
                    if is_level(terr, p[0], p[1], 2.5) && is_free(f, p[0], p[1], 5.5, 4.0) {
                        piece.push(vec3(p[0], h(p[0], p[1]), p[1]));
                    } else {
                        all.push(std::mem::take(&mut piece));
                    }
                }
                all.push(piece);
                for p in all.iter().filter(|p| p.len() > 1) {
                    trench(&mut g, p, &h, &mut r);
                }
                let m = f.to_map(sign * u, 0.0);
                self.raw.push((vec3(m[0], h(m[0], m[1]), m[1]), 60.0, 600.0, g));
            }
            // the dugouts, behind the starting places
            let n = f.starts[side as usize].len().max(1) as f32;
            let c = f.starts[side as usize].iter().fold(Vec3::ZERO, |a, p| a + Vec3::from(*p) / n);
            let back = Quat::from_rotation_y(f.ahead(side)) * Vec3::Z;
            let spot = (0..14).map(|k| c + back * (9.0 + k as f32 * 1.5)).find(|p| is_level(terr, p.x, p.z, 4.5) && is_free(f, p.x, p.z, 6.5, 6.0));
            let mut g = Geo::default();
            let team = Some(TEAM[side as usize]);
            if let Some(p) = spot {
                let p = p.with_y(h(p.x, p.z) - 0.05);
                g.stamp(&dugout(), Mat4::from_rotation_translation(Quat::from_rotation_y(f.ahead(side) + std::f32::consts::PI), p), team);
            }
            let m = Vec3::from(f.mast(side)).with_y(0.0) + back * 4.5;
            g.stamp(&mast(), Mat4::from_translation(m.with_y(h(m.x, m.z))), team);
            self.raw.push((c + Vec3::Y * 5.0, 24.0, 900.0, g));
        }
        let mut g = Geo::default();
        for w in &f.ways {
            ruts(&mut g, w, terr, &mut r);
        }
        let mid = vec3(f.mid[0], h(f.mid[0], f.mid[1]), f.mid[1]);
        self.raw.push((mid, 200.0, 420.0, g));
        let mut g = Geo::default();
        let mut made = 0;
        for _ in 0..400 {
            // most of them where the line is
            let p = f.to_map(r.s() * r.f() * 100.0, r.s() * 62.0);
            let rad = 1.1 + 2.0 * r.f() * r.f();
            if is_level(terr, p[0], p[1], rad * 1.8) && is_free(f, p[0], p[1], rad + 4.0, rad * 1.8 + 1.6) {
                crater(&mut g, vec3(p[0], h(p[0], p[1]), p[1]), rad, terr, &mut r);
                made += 1;
            }
            if made == 46 {
                break;
            }
        }
        self.raw.push((mid, 120.0, 600.0, g));
        let roof = tunnel();
        for w in &f.ways {
            for s in &w.cover {
                let (p, yaw) = w.at(*s);
                let p = vec3(p[0], h(p[0], p[2]), p[2]);
                // two ways under one net
                if self.raw.iter().any(|o| o.0.distance(p) < 3.0) {
                    continue;
                }
                let mut g = Geo::default();
                g.stamp(&roof, Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), p), None);
                self.raw.push((p, 8.0, 420.0, g));
            }
        }
        // where it still burns, far away
        for (u, v) in [(-60.0f32, 330.0f32), (240.0, 190.0), (-230.0, -260.0), (90.0, -350.0)] {
            let p = f.to_map(u, v);
            self.smokes.push(vec3(p[0], h(p[0], p[1]), p[1]));
        }
        eprintln!("front: {} corners in {} pieces, {made} craters", self.raw.iter().map(|r| r.3.v.len()).sum::<usize>(), self.raw.len());
    }

    /// Cuts what stands in the way, and plants rows of torn trees.
    pub fn dress(&mut self, f: &Field, terr: &Terrain, obstacles: &mut Vec<Obstacle>) {
        obstacles.retain(|o| is_free(f, o.p.x, o.p.z, o.r + if o.tree { 5.5 } else { 3.0 }, o.r + 2.6));
        let mut r = Rnd(31 + f.spots.len() as u32);
        let mut row = |u0: f32, v0: f32, u1: f32, v1: f32| {
            let n = ((u1 - u0).hypot(v1 - v0) / 6.0) as usize;
            for i in 0..n {
                let k = (i as f32 + 0.5 + 0.35 * r.s()) / n as f32;
                let p = f.to_map(u0 + (u1 - u0) * k + 1.5 * r.s(), v0 + (v1 - v0) * k + 1.5 * r.s());
                let rad = 1.0 + 0.9 * r.f();
                // some are missing altogether
                if r.f() < 0.8 && is_level(terr, p[0], p[1], 2.0) && is_free(f, p[0], p[1], 8.0, 5.5) && obstacles.iter().all(|o| (o.p.x - p[0]).hypot(o.p.z - p[1]) > o.r + rad + 1.0) {
                    obstacles.push(Obstacle::new(vec3(p[0], terr.height(p[0], p[1]), p[1]), rad, Species::DeadTree));
                }
            }
        };
        for s in [-1.0f32, 1.0] {
            row(s * 48.0, -62.0, s * 48.0, 62.0);
            row(s * 12.0, s * 58.0, s * 95.0, s * 60.0);
        }
    }

    pub fn flash(&mut self, p: Vec3) {
        if self.flashes.len() < 12 {
            self.flashes.push((p, 0.06));
        }
    }

    fn rnd(&mut self) -> f32 {
        let mut r = Rnd(self.seed);
        let v = r.s();
        self.seed = r.0;
        v
    }

    fn part(&mut self, p: Vec3, v: Vec3, life: f32, r: (f32, f32), col: Color) {
        if self.parts.len() < MAX_PARTS {
            let v = v + vec3(self.rnd(), self.rnd() * 0.5, self.rnd()) * 0.5;
            self.parts.push(Part { p, v, age: 0.0, life, r, col });
        }
    }

    pub fn step(&mut self, things: &[Seen], time: f32, dt: f32) {
        self.shake = (self.shake - dt).max(0.0);
        self.flashes.retain_mut(|f| {
            f.1 -= dt;
            f.1 > 0.0
        });
        for p in &mut self.parts {
            p.age += dt;
            p.v *= 1.0 - 0.6 * dt;
            p.v.x += 0.5 * dt;
            p.p += p.v * dt;
        }
        self.parts.retain(|p| p.age < p.life);
        self.puff -= dt;
        if self.puff > 0.0 {
            return;
        }
        self.puff = 0.12;
        for t in things {
            if t.is(rules::T_SMOKE) && t.is(rules::T_ALIVE) {
                for _ in 0..3 {
                    let at = t.at + vec3(self.rnd() * 2.4, 1.2, self.rnd() * 3.0);
                    self.part(at, Vec3::Y * 1.0, 3.4, (1.1, 4.6), rgb(0.78, 0.78, 0.76));
                }
            } else if let Some((at, _, since)) = t.wreck {
                // burns for half a minute
                let age = time - since;
                if age < 30.0 && self.rnd() < 0.5 - age / 40.0 {
                    let at = at + vec3(self.rnd() * 0.8, 1.0, self.rnd() * 0.8);
                    self.part(at, Vec3::Y * 2.6, 3.0, (0.5, 2.6), rgb(0.07, 0.065, 0.06));
                }
            } else if field::drives(t.kind) && t.is(rules::T_ALIVE) && t.v > 2.0 && self.rnd() > 0.2 {
                let back = Quat::from_rotation_y(t.yaw) * vec3(self.rnd(), 0.25, 3.0);
                self.part(t.at + back, Vec3::Y * 0.5, 1.5, (0.4, 1.9), rgb(0.42, 0.36, 0.28));
            }
        }
    }

    /// Of what stands still: whole, open or burnt.
    fn bake(models: &Models, t: &Seen, key: u8) -> Option<Baked> {
        let (at, yaw) = match t.wreck {
            Some(w) if key == 3 => (w.0, w.1),
            _ => (t.at, t.yaw),
        };
        let m = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), at);
        let (k, team) = (t.kind as usize, Some(TEAM[t.side as usize & 1]));
        let mut g = Geo::default();
        g.stamp(if key == 3 { &models.burnt[k] } else { &models.whole[k] }, m, team);
        if key == 1 {
            match t.kind {
                field::POST => g.stamp(&models.net, m, None),
                field::DECOY_CARRIER => g.stamp(&models.cage, m, None),
                _ => {}
            }
        }
        Some(baked((at + Vec3::Y * 1.5, 8.0, 700.0, g)))
    }

    pub fn draw(&mut self, things: &[Seen], time: f32, eye: Vec3, sees: &impl Fn(Vec3, f32) -> bool) {
        self.still.extend(self.raw.drain(..).filter(|r| !r.3.i.is_empty()).map(baked));
        for b in self.still.iter().filter(|b| eye.distance(b.at) < b.to + b.r && sees(b.at, b.r)) {
            b.mesh.draw();
        }
        let Some(models) = self.models.take() else { return };
        self.things.resize_with(things.len(), || None);
        let (s, g) = (&mut self.solid, &mut self.glow);
        s.clear();
        g.clear();
        for (t, slot) in things.iter().zip(&mut self.things) {
            let alive = t.is(rules::T_ALIVE);
            let drives = field::drives(t.kind);
            let key = if alive { if drives { 0 } else if t.is(rules::T_OPEN) { 2 } else { 1 } } else if t.wreck.is_some() { 3 } else { 0 };
            if slot.as_ref().map_or(0, |b| b.0) != key {
                *slot = if key == 0 { None } else { Self::bake(&models, t, key).map(|b| (key, b)) };
            }
            if let Some((_, b)) = slot {
                if sees(b.at, b.r) && eye.distance(b.at) < b.to {
                    b.mesh.draw();
                }
            }
            let dist = eye.distance(t.at);
            if !alive || !sees(t.at + Vec3::Y * 1.5, 6.0) {
                continue;
            }
            let team = Some(TEAM[t.side as usize & 1]);
            if drives && dist < 600.0 {
                let bob = if t.v.abs() > 0.5 { (time * 9.0 + t.at.x).sin() * 0.02 } else { 0.0 };
                let m = Mat4::from_rotation_translation(Quat::from_rotation_y(t.yaw) * Quat::from_rotation_x(t.pitch), t.at + Vec3::Y * bob);
                s.stamp(&models.whole[t.kind as usize], m, team);
                if t.kind == field::CARRIER && !t.is(rules::T_OPEN) && dist < NEAR {
                    s.stamp(&models.cage, m, None);
                }
            }
            if matches!(t.kind, field::GUN | field::DECOY_GUN) && dist < NEAR {
                let (yaw, pitch) = if t.kind == field::GUN { t.aim } else { (0.4, 0.5) };
                let q = Quat::from_rotation_y(t.yaw + yaw) * Quat::from_rotation_x(pitch);
                s.stamp(&models.barrels, Mat4::from_rotation_translation(q, t.at + Vec3::Y * 2.0), team);
                if t.is(rules::T_LOCK) {
                    // its lamp: it is going to shoot
                    let lit = if crate::boom::prefs().soft || (time * 6.0).fract() < 0.6 { 1.0 } else { 0.25 };
                    let p = t.at + Vec3::Y * 2.9;
                    let n = (eye - p).normalize_or(Vec3::Z);
                    g.disc(p, n, 0.16, Color::new(1.0, 0.75, 0.6, lit), Color::new(1.0, 0.1, 0.05, lit));
                    g.disc(p, n, 1.1, Color::new(1.0, 0.15, 0.08, 0.45 * lit), Color::new(1.0, 0.1, 0.05, 0.0));
                }
            }
            if t.kind == field::JAMMER && dist < NEAR {
                let m = Mat4::from_rotation_translation(Quat::from_rotation_y(time * 0.9), t.at + Vec3::Y * 4.3);
                s.stamp(&models.dish, m, team);
            }
        }
        // smoke on the horizon, from the foot up
        for (i, p) in self.smokes.iter().enumerate() {
            if !sees(*p + Vec3::Y * 45.0, 70.0) {
                continue;
            }
            for k in 0..11 {
                let u = (k as f32 + (time * 0.10 + i as f32 * 0.37).fract()) / 11.0;
                let at = *p + vec3(u * u * 55.0 + (u * 9.0 + i as f32).sin() * 3.0, u * 95.0, u * u * 20.0);
                let c = Color::new(0.10 + 0.14 * u, 0.10 + 0.135 * u, 0.10 + 0.13 * u, 0.42 * (1.0 - u) * (u * 12.0).min(1.0));
                g.disc(at, (eye - at).normalize_or(Vec3::Z), 4.0 + u * 20.0, c, fade(c, 0.0));
            }
        }
        for p in &self.parts {
            let u = p.age / p.life;
            let r = p.r.0 + (p.r.1 - p.r.0) * u;
            if sees(p.p, r) {
                let a = (1.0 - u) * (u * 8.0).min(1.0) * 0.6;
                g.disc(p.p, (eye - p.p).normalize_or(Vec3::Z), r, fade(p.col, a), fade(p.col, 0.0));
            }
        }
        for (p, _) in &self.flashes {
            g.disc(*p, (eye - *p).normalize_or(Vec3::Z), 0.9, Color::new(1.0, 0.9, 0.6, 0.9), Color::new(1.0, 0.6, 0.2, 0.0));
        }
        for g in [&mut self.solid, &mut self.glow] {
            if !g.i.is_empty() {
                draw_triangles(&g.v, &g.i, None);
            }
        }
        self.models = Some(models);
    }

    /// Thin bright lines. `heads`: where the drone is now that pulls it.
    pub fn fibres<'a>(&mut self, all: impl Iterator<Item = (&'a [(Vec3, f32)], Option<Vec3>)>, eye: Vec3, sees: &impl Fn(Vec3, f32) -> bool) {
        let g = &mut self.glow;
        g.clear();
        for (pts, head) in all {
            let pts = pts.iter().map(|p| p.0).chain(head);
            let mut last: Option<(Vec3, u16, u16)> = None;
            let mut from = None;
            for p in pts {
                let before = from.replace(p);
                let d = eye.distance(p);
                if d > 160.0 || !sees(p, 3.0) || g.v.len() > 60_000 {
                    last = None;
                    continue;
                }
                let Some(b) = before else { continue };
                let w = (p - b).cross(eye - p).normalize_or(Vec3::Y) * (0.006 + d * 0.0006);
                let c = Color::new(0.90, 0.96, 1.0, 0.75 * (1.0 - d / 160.0));
                let (i, j) = (g.vert(p - w, Vec2::ZERO, c, Vec3::Y, 0.3), g.vert(p + w, Vec2::ZERO, c, Vec3::Y, 0.3));
                if let Some((_, a, b)) = last {
                    g.i.extend([a, b, j, a, j, i]);
                }
                last = Some((p, i, j));
            }
        }
        if !g.i.is_empty() {
            draw_triangles(&g.v, &g.i, None);
        }
    }
}
