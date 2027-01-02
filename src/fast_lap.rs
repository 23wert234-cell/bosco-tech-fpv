//! How fast a race can be flown with the drone everybody starts with
//! (docs/MEDALS.md). First a line through the gates and the speed the thrust
//! allows on it are worked out, then a pilot flies it with the physics of the
//! game, slower where it touches something, until a lap is clean.
//!
//! `cargo test --release fast_laps -- --ignored --nocapture`, LAPS=<world>.
use super::*;
use crate::phys_tests::{demo, load, Sim, World};

/// The drone of a new player.
const CLASS: usize = 5;
/// Samples from one point of the line to the next: gate, between, gate, ...
const FINE: usize = 12;
const FASTEST: f32 = 45.0;
/// Room to walls and trees, and to the ground, m.
const ROOM: f32 = 0.5;
const LOW: f32 = 0.7;
/// Quickest turn of the thrust along the bends, rad/s: the 1260 degrees a
/// second of full stick with the rates of a new player; the pilot tries less
/// as well.
const SWING: f32 = 22.0;

/// How near the line goes to the frame of a gate, m. Nothing stops a drone
/// there, but the medals were made with this much; EDGE=<m> tries less.
fn edge() -> f32 {
    std::env::var("EDGE").ok().and_then(|e| e.parse().ok()).unwrap_or(0.75)
}

struct Line {
    p: Vec<Vec3>,
    /// direction, and how it turns for every metre
    t: Vec<Vec3>,
    k: Vec<Vec3>,
    ds: Vec<f32>,
}

/// A curve with steady bends (natural cubic spline) through the points.
fn curve(q: &[Vec3]) -> Line {
    let n = q.len();
    let h: Vec<f32> = q.windows(2).map(|w| w[0].distance(w[1]).max(0.5)).collect();
    let (mut m, mut c) = (vec![Vec3::ZERO; n], vec![0.0f32; n]);
    for i in 1..n - 1 {
        let r = ((q[i + 1] - q[i]) / h[i] - (q[i] - q[i - 1]) / h[i - 1]) * 6.0;
        let d = 2.0 * (h[i - 1] + h[i]) - h[i - 1] * c[i - 1];
        c[i] = h[i] / d;
        m[i] = (r - m[i - 1] * h[i - 1]) / d;
    }
    for i in (1..n - 1).rev() {
        m[i] = m[i] - m[i + 1] * c[i];
    }
    let mut l = Line { p: vec![], t: vec![], k: vec![], ds: vec![] };
    for i in 0..n - 1 {
        let h = h[i];
        for j in 0..FINE + (i == n - 2) as usize {
            let b = j as f32 / FINE as f32;
            let a = 1.0 - b;
            l.p.push(q[i] * a + q[i + 1] * b + (m[i] * (a * a * a - a) + m[i + 1] * (b * b * b - b)) * (h * h / 6.0));
            let v = (q[i + 1] - q[i]) / h + (m[i + 1] * (3.0 * b * b - 1.0) - m[i] * (3.0 * a * a - 1.0)) * (h / 6.0);
            let acc = m[i] * a + m[i + 1] * b;
            let len = v.length().max(1e-3);
            let t = v / len;
            l.t.push(t);
            l.k.push((acc - t * acc.dot(t)) / (len * len));
        }
    }
    l.ds = l.p.windows(2).map(|w| w[0].distance(w[1]).max(1e-3)).collect();
    l
}

struct Pace {
    v: Vec<f32>,
    /// seconds from the start of the line
    at: Vec<f32>,
}

/// The highest speeds on a line with `push` (m/s²) of thrust at each sample.
/// Thrust carries the weight, bends the way, beats the drag and what is left
/// speeds up or brakes.
fn pace(l: &Line, push: &dyn Fn(usize) -> f32, drag: f32, fastest: f32, swing: f32) -> Pace {
    let n = l.p.len();
    let mut cap: Vec<f32> = (0..n)
        .map(|i| {
            let (f, k) = (push(i) * 0.98, l.k[i]);
            let w = (Vec3::Y - l.t[i] * l.t[i].y) * G;
            // |v² k + w| = f
            let (a, b, c) = (k.length_squared(), k.dot(w), w.length_squared() - f * f);
            let v2 = if a < 1e-8 { 1e6 } else { (-b + (b * b - a * c).max(0.0).sqrt()) / a };
            v2.sqrt().min(fastest)
        })
        .collect();
    let mut v = vec![0.0f32; n];
    let mut at = vec![0.0f32; n];
    for round in 0..if swing.is_finite() { 25 } else { 1 } {
        let left = |i: usize, v2: f32| {
            let side = l.k[i] * v2 + (Vec3::Y - l.t[i] * l.t[i].y) * G;
            (push(i).powi(2) - side.length_squared()).max(0.0).sqrt()
        };
        v[0] = 0.5;
        for i in 0..n - 1 {
            let v2 = v[i] * v[i];
            let a = left(i, v2) - G * l.t[i].y - drag * v2;
            v[i + 1] = (v2 + 2.0 * a * l.ds[i]).max(0.25).sqrt().min(cap[i + 1]);
        }
        for i in (0..n - 1).rev() {
            let v2 = v[i + 1] * v[i + 1];
            let a = left(i + 1, v2) + G * l.t[i + 1].y + drag * v2;
            v[i] = v[i].min((v2 + 2.0 * a.max(0.0) * l.ds[i]).sqrt());
        }
        for i in 0..n - 1 {
            at[i + 1] = at[i] + 2.0 * l.ds[i] / (v[i] + v[i + 1]).max(0.2);
        }
        if !swing.is_finite() || round == 24 {
            break;
        }
        // (what speeds up and brakes jumps from one to the other at any speed)
        let f: Vec<Vec3> = (0..n).map(|i| l.k[i] * (v[i] * v[i]) + Vec3::Y * G + l.t[i] * (drag * v[i] * v[i])).collect();
        for i in 1..n - 1 {
            let turn = f[i - 1].angle_between(f[i + 1]) / (at[i + 1] - at[i - 1]).max(1e-4);
            if turn > swing {
                for j in i.saturating_sub(2)..(i + 3).min(n) {
                    cap[j] = cap[j].min(v[j] * (swing / turn).powf(0.25).max(0.9));
                }
            }
        }
    }
    Pace { v, at }
}

fn accel(l: &Line, v: &[f32], i: usize) -> Vec3 {
    let (a, b) = (i.saturating_sub(1), (i + 1).min(l.p.len() - 1));
    let along = (v[b] * v[b] - v[a] * v[a]) / (2.0 * l.ds[a..b].iter().sum::<f32>());
    l.k[i] * (v[i] * v[i]) + l.t[i] * along
}

struct Course {
    w: World,
    room: bots::Room,
}

impl Course {
    fn blocked(&self, a: Vec3, b: Vec3) -> f32 {
        let sc = wing::Scene { gates: &[], terr: &self.w.terr, landmarks: &self.w.lm, structs: &self.w.structs, obstacles: &self.w.obs };
        self.room.blocked(sc, &self.w.water, a, b, ROOM, LOW) as u8 as f32
    }

    /// The points of the line: the pad, then each gate and a point before it.
    fn points(&self, x: &[Vec3], start: Vec3, mid: &[Vec3]) -> Vec<Vec3> {
        let mut q = vec![start];
        for (i, g) in self.w.gates.iter().enumerate() {
            q.push(mid[i] + x[2 * i]);
            let o = x[2 * i + 1];
            q.push(g.c + g.side() * o.x + Vec3::Y * o.y);
        }
        let g = self.w.gates.last().unwrap();
        q.push(*q.last().unwrap() + g.normal() * 9.0);
        q
    }

    fn within(g: &Gate, o: Vec3) -> Vec3 {
        let e = edge();
        let (w, h) = (g.half_width() - e, g.height());
        // (a triangle is narrow at the top)
        let w = if g.shape == 6 { 0.8 } else { w };
        vec3(o.x.clamp(-w, w), o.y.clamp(e, h - e), 0.0)
    }

    /// Seconds for a line, and seconds more for what is in its way.
    fn cost(&self, q: &[Vec3], push: f32, drag: f32, was: &mut (Vec<Vec3>, Vec<f32>)) -> (f32, f32) {
        let l = curve(q);
        let t = *pace(&l, &|_| push, drag, FASTEST, f32::INFINITY).at.last().unwrap();
        let mut bad = 0.0;
        for i in 0..l.p.len() - 1 {
            if was.0.len() != l.p.len() || was.0[i].distance_squared(l.p[i]) > 4e-4 || was.0[i + 1].distance_squared(l.p[i + 1]) > 4e-4 || was.1.len() <= i {
                let b = self.blocked(l.p[i], l.p[i + 1]);
                if was.1.len() <= i { was.1.push(b) } else { was.1[i] = b }
            }
            bad += was.1[i];
        }
        was.0 = l.p;
        for (i, g) in self.w.gates.iter().enumerate() {
            bad += (0.35 - l.t[(2 * i + 2) * FINE].dot(g.normal())).max(0.0) * 6.0;
        }
        (t, bad)
    }

    /// The quickest free line it finds.
    fn line(&self, start: Vec3, mid: &[Vec3], push: f32, drag: f32) -> (Vec<Vec3>, f32) {
        let gates = &self.w.gates;
        let mut x: Vec<Vec3> = gates.iter().flat_map(|g| [Vec3::ZERO, Self::within(g, vec3(0.0, g.height() * 0.5, 0.0))]).collect();
        let all = |c: (f32, f32)| c.0 + 1.5 * c.1;
        let mut was = Default::default();
        let mut best = self.cost(&self.points(&x, start, mid), push, drag, &mut was);
        for step in [6.0f32, 3.0, 1.5, 3.0, 1.5, 0.8, 0.4, 0.8, 0.4, 0.2] {
            for _ in 0..3 {
                let had = all(best);
                for i in 0..x.len() {
                    let gate = i % 2 == 1;
                    for d in [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z] {
                        if gate && (d.z != 0.0 || step > 2.0) {
                            continue;
                        }
                        let old = x[i];
                        x[i] = if gate { Self::within(&gates[i / 2], old + d * step) } else { (old + d * step).clamp_length_max(14.0) };
                        if x[i] == old {
                            continue;
                        }
                        let mut now = was.clone();
                        let c = self.cost(&self.points(&x, start, mid), push, drag, &mut now);
                        if all(c) < all(best) - 1e-4 {
                            (best, was) = (c, now);
                        } else {
                            x[i] = old;
                        }
                    }
                }
                if had - all(best) < 0.02 {
                    break;
                }
            }
        }
        (self.points(&x, start, mid), best.1)
    }
}

struct Flight {
    /// from the first gate to the last
    time: f32,
    /// from GO to the first gate
    way_in: f32,
    clean: bool,
    /// sample it was at when something went wrong
    at: usize,
    top: f32,
    /// share of the pack it took
    used: f32,
}

/// Fly the line with the sticks, through the game's physics and its wind.
fn fly(c: &mut Course, l: &Line, p: &Pace, drag: f32) -> Flight {
    let w = &mut c.w;
    w.obs.iter_mut().for_each(|o| o.restore());
    let mut s = Sim::new(CLASS, w);
    s.wait(w);
    s.d.acro = true;
    s.d.mot.airmode = true;
    let spec = effective_drone_spec(DRONE_SPECS[CLASS], wing::build_for(CLASS, DroneBuild::default()));
    let rate = RATE_PROFILE_MULT[1];
    let (n, dt) = (l.p.len(), 1.0 / 120.0);
    let (mut i, mut top, mut last) = (0usize, 0.0f32, s.d.rot);
    let end = p.at[n - 1] * 1.3 + 6.0;
    let mut way_in = 0.0;
    while !s.d.finished && s.time < end {
        let d = &s.d;
        while i + 1 < n && (d.pos - l.p[i]).dot(l.t[i]) > 0.5 * l.ds[i.min(n - 2)] {
            i += 1;
        }
        // a little ahead: the drone needs that long to turn and to push
        let mut j = i;
        while j + 1 < n && p.at[j] < p.at[i] + 0.06 {
            j += 1;
        }
        let off = l.p[i] - d.pos;
        let off = (off - l.t[i] * off.dot(l.t[i])).clamp_length_max(1.5);
        let a = accel(l, &p.v, j) + off * 16.0 + (l.t[i] * p.v[i] - d.vel).clamp_length_max(6.0) * 6.0;
        let f = a + Vec3::Y * G + d.vel * (drag * d.vel.length());
        let y = f.normalize_or(Vec3::Y);
        let face = (l.t[j] - y * l.t[j].dot(y)).normalize_or(d.rot * -Vec3::Z);
        let x = face.cross(y).normalize_or(d.rot * Vec3::X);
        let q = Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)));
        let axis = |q: Quat| (if q.w < 0.0 { -q } else { q }).to_scaled_axis();
        let moved = (axis(last.conjugate() * q) / dt).clamp_length_max(8.0);
        last = q;
        let turn = axis(d.rot.conjugate() * q) * 16.0 + moved * 0.6;
        let volts = (d.pack_v / spec.rated_v).max(0.5);
        let rpm = (f.dot(d.up()).max(0.0) * spec.mass / spec.max_thrust).sqrt() / volts;
        let st = [turn.x / (RATE_PITCH * rate[1]), -turn.z / (RATE_ROLL * rate[0]), turn.y / (RATE_YAW * rate[2]), power::stick(power::above_idle(rpm))];
        let st = [st[0].clamp(-1.0, 1.0), st[1].clamp(-1.0, 1.0), st[2].clamp(-1.0, 1.0), st[3].clamp(0.0, 1.0)];
        s.frame(w, dt, st, 1.0, rate);
        if s.d.next == 0 {
            way_in = s.d.race_t;
        }
        top = top.max(s.d.vel.length());
        let missed = w.gates.get(s.d.next).is_some_and(|_| i > (2 * s.d.next + 2) * FINE + FINE / 2);
        if s.d.crash_t > 0.0 || s.d.ev_bump || missed {
            return Flight { time: s.d.race_t - way_in, way_in, clean: false, at: i, top, used: 1.0 - s.d.soc };
        }
    }
    Flight { time: s.d.race_t - way_in, way_in, clean: s.d.finished, at: i, top, used: 1.0 - s.d.soc }
}

/// Where the demo pilot is half way to each gate: that way is free.
fn demo_way(who: usize, w: &mut World) -> (Vec3, Vec<Vec3>, f32, usize) {
    let mut s = Sim::new(who, w);
    s.wait(w);
    let start = s.d.pos;
    let (mut pitch, mut legs, mut leg, mut stuck) = (0.0, Vec::new(), vec![start], 0.0);
    while s.d.next < w.gates.len() && !s.d.finished && s.time - stuck < 30.0 {
        let had = s.d.next;
        let st = demo(&mut s.d, &w.key, &w.gates, &w.terr, pitch);
        pitch = st[0];
        s.frame(w, 1.0 / 60.0, st, 0.0, [1.0; 3]);
        leg.push(s.d.pos);
        if s.d.next != had {
            stuck = s.time;
            legs.push(std::mem::take(&mut leg));
        }
    }
    let done = legs.len();
    let mid = (0..w.gates.len())
        .map(|i| {
            let middle = |g: &Gate| g.c + Vec3::Y * g.height() * 0.5;
            let (a, b) = (if i == 0 { start } else { middle(&w.gates[i - 1]) }, middle(&w.gates[i]));
            match legs.get(i) {
                Some(l) => *l.iter().min_by(|p, q| (p.distance(a) - p.distance(b)).abs().total_cmp(&(q.distance(a) - q.distance(b)).abs())).unwrap(),
                None => {
                    let m = (a + b) * 0.5;
                    m.with_y(m.y.max(w.terr.height(m.x, m.z) + 2.0))
                }
            }
        })
        .collect();
    (start, mid, s.d.race_t, done)
}

/// One course. A line that begins on the way of the smallest may be one that
/// can't be flown, then on that of another size.
fn course(world: &str, name: &str) -> f32 {
    [0, 14, 2].into_iter().map(|who| course_from(who, world, name)).find(|t| *t > 0.0).unwrap_or(0.0)
}

/// `F world/course: ...` with all the numbers of docs/MEDALS.md.
fn course_from(who: usize, world: &str, name: &str) -> f32 {
    let mut w = load(world, Some(name));
    let way: f32 = w.gates.windows(2).map(|g| g[0].c.distance(g[1].c)).sum();
    let (start, mid, demo, done) = demo_way(who, &mut w);
    w.obs.iter_mut().for_each(|o| o.restore());
    let room = bots::Room::new(&wing::Scene { gates: &[], terr: &w.terr, landmarks: &w.lm, structs: &w.structs, obstacles: &w.obs });
    let mut c = Course { w, room };
    let spec = effective_drone_spec(DRONE_SPECS[CLASS], wing::build_for(CLASS, DroneBuild::default()));
    let most = spec.max_thrust / spec.mass;
    let (q, bad) = c.line(start, &mid, most * 0.7, spec.drag);
    let l = curve(&q);
    // from the first gate to the last one; the way in is another number
    let (from, to) = (2 * FINE, 2 * c.w.gates.len() * FINE);
    let secs = |p: &Pace| p.at[to] - p.at[from];
    let best = secs(&pace(&l, &|_| most, spec.drag, FASTEST, SWING));
    let as_bot: Vec<String> = (0..4)
        .map(|b| {
            let (v, lean, turn) = bots::Room::pace(b);
            format!("{:.1}", secs(&pace(&l, &|_| G / lean.cos(), spec.drag, v, turn)))
        })
        .collect();
    let mut flown: Option<Flight> = None;
    let mut tries = 0;
    for (swing, first) in [(9.0, 0.92), (14.0, 0.92), (SWING, 0.92), (14.0, 0.8), (SWING, 0.8), (14.0, 0.65), (SWING, 0.65)] {
        let mut share = vec![first; l.p.len()];
        for _ in 0..80 {
            tries += 1;
            let p = pace(&l, &|i| most * share[i], spec.drag, FASTEST, swing);
            // (not worth a flight)
            if flown.as_ref().is_some_and(|f| secs(&p) > f.time) {
                break;
            }
            let f = fly(&mut c, &l, &p, spec.drag);
            if f.clean {
                if flown.as_ref().is_none_or(|b| f.time < b.time) {
                    flown = Some(f);
                }
                break;
            }
            // slower on the way to where it went wrong
            for i in f.at.saturating_sub(3 * FINE)..(f.at + FINE).min(share.len()) {
                share[i] = (share[i] * 0.93).max(1.08 * G / most);
            }
        }
    }
    let (t, way_in, top, used) = flown.map_or((0.0, 0.0, 0.0, 0.0), |f| (f.time, f.way_in, f.top, f.used));
    println!("F {world}/{name}: way {way:.0} gates {} demo {demo:.1} ({done}) best {best:.1} flown {t:.1} way in {way_in:.2} top {top:.1} pack {:.0}% tries {tries} bots {} bad {bad:.1}", c.w.gates.len(), used * 100.0, as_bot.join(" "));
    t
}

#[test]
#[ignore = "a table, minutes for every map"]
fn fast_laps() {
    let only = std::env::var("LAPS").ok();
    let one = std::env::var("LAP").ok();
    let all: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
    for e in all.iter().filter(|e| only.as_ref().is_none_or(|o| o.split(',').any(|o| o == e.world))) {
        for c in e.races.iter().filter(|c| one.as_ref().is_none_or(|o| *o == **c)) {
            course(&e.world, c);
        }
    }
    voxel::leave();
    places::leave();
}

/// The fastest laps in data/worlds.json can really be flown: two short ones
/// here, all of them with `fast_laps`.
#[test]
fn the_best_medal_can_be_flown() {
    let all: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
    for (w, c) in [("ValleyStadium", "TrackLap"), ("DryDock", "OutToTheLight")] {
        let known = all.iter().find(|e| e.world == w).unwrap().race_fast[c];
        let t = course(w, c);
        assert!(t > 0.0 && (t / known - 1.0).abs() < 0.05, "{c}: {t} instead of {known}");
    }
    places::leave();
}
