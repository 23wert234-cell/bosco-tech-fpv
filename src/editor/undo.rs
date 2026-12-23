//! Undo and redo. A step isn't what a tool did but what is different after
//! it, found by comparing: no tool can forget something.
use super::map::*;
use std::rc::Rc;

/// one hundred are promised
const STEPS: usize = 250;
const PROMISED: usize = 100;
/// beyond the promised ones, as long as they are small
const BYTES: usize = 48 << 20;

/// Part of a row that changed: where it begins, before, after.
type Run<T> = (u32, Box<[T]>, Box<[T]>);

/// All of a map that isn't its ground.
#[derive(Clone, PartialEq)]
struct Things {
    names: (String, String, String),
    water: Option<i16>,
    pad: Option<Spot>,
    spots: [Vec<Spot>; 4],
    rules: Rules,
}

struct Step {
    what: &'static str,
    h: Vec<Run<i16>>,
    paint: Vec<Run<u8>>,
    objects: Option<(Rc<Vec<Obj>>, Rc<Vec<Obj>>)>,
    things: Option<Box<(Things, Things)>>,
}

impl Step {
    fn bytes(&self) -> usize {
        self.h.iter().map(|r| r.1.len() * 4 + 40).sum::<usize>()
            + self.paint.iter().map(|r| r.1.len() * 2 + 40).sum::<usize>()
            + self.objects.as_ref().map_or(0, |o| o.1.len() * size_of::<Obj>())
            + 400
    }
}

pub struct History {
    /// the map as it was after the last step
    h: Vec<i16>,
    paint: Vec<u8>,
    objects: Rc<Vec<Obj>>,
    things: Things,
    steps: std::collections::VecDeque<Step>,
    /// how many of them are done; those after it can be done again
    done: usize,
}

/// What has to be drawn anew.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Touched {
    /// ground cells from and to, both within
    pub ground: Option<[usize; 4]>,
    pub objects: bool,
    pub things: bool,
}

impl Touched {
    pub fn add(&mut self, o: Touched) {
        self.ground = join(self.ground, o.ground);
        self.objects |= o.objects;
        self.things |= o.things;
    }
}

pub fn join(a: Option<[usize; 4]>, b: Option<[usize; 4]>) -> Option<[usize; 4]> {
    match (a, b) {
        (Some(a), Some(b)) => Some([a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]),
        (a, b) => a.or(b),
    }
}

fn things(m: &Map) -> Things {
    Things {
        names: (m.name.clone(), m.author.clone(), m.about.clone()),
        water: m.water,
        pad: m.pad,
        spots: [m.gates.clone(), m.spawns.clone(), m.targets.clone(), m.route.clone()],
        rules: m.rules.clone(),
    }
}

fn set_things(m: &mut Map, t: &Things) {
    (m.name, m.author, m.about) = t.names.clone();
    (m.water, m.pad, m.rules) = (t.water, t.pad, t.rules.clone());
    [m.gates, m.spawns, m.targets, m.route] = t.spots.clone();
}

fn runs<T: Copy + PartialEq>(a: &mut [T], b: &[T], w: usize) -> Vec<Run<T>> {
    let mut out = Vec::new();
    for (j, (x, y)) in a.chunks_mut(w).zip(b.chunks(w)).enumerate() {
        if x == y {
            continue;
        }
        let from = (0..w).find(|&i| x[i] != y[i]).unwrap();
        let to = (0..w).rfind(|&i| x[i] != y[i]).unwrap() + 1;
        out.push(((j * w + from) as u32, x[from..to].into(), y[from..to].into()));
        x[from..to].copy_from_slice(&y[from..to]);
    }
    out
}

impl History {
    pub fn new(m: &Map) -> History {
        History { h: m.h.clone(), paint: m.paint.clone(), objects: Rc::new(m.objects.clone()), things: things(m), steps: Default::default(), done: 0 }
    }

    /// Makes a step of whatever changed since the last one.
    pub fn commit(&mut self, m: &Map, what: &'static str) -> bool {
        let n = m.n();
        let h = runs(&mut self.h, &m.h, n + 1);
        let paint = runs(&mut self.paint, &m.paint, 2 * n + 1);
        let objects = (*self.objects != m.objects).then(|| {
            let was = std::mem::replace(&mut self.objects, Rc::new(m.objects.clone()));
            (was, self.objects.clone())
        });
        let now = things(m);
        let things = (self.things != now).then(|| Box::new((std::mem::replace(&mut self.things, now.clone()), now)));
        if h.is_empty() && paint.is_empty() && objects.is_none() && things.is_none() {
            return false;
        }
        self.steps.truncate(self.done);
        self.steps.push_back(Step { what, h, paint, objects, things });
        let mut size: usize = self.steps.iter().map(Step::bytes).sum();
        while self.steps.len() > STEPS || (self.steps.len() > PROMISED && size > BYTES) {
            size -= self.steps.pop_front().map_or(0, |s| s.bytes());
        }
        self.done = self.steps.len();
        true
    }

    pub fn undo(&mut self, m: &mut Map) -> Option<(&'static str, Touched)> {
        self.done = self.done.checked_sub(1)?;
        Some(self.go(m, self.done, false))
    }

    pub fn redo(&mut self, m: &mut Map) -> Option<(&'static str, Touched)> {
        (self.done < self.steps.len()).then(|| {
            self.done += 1;
            self.go(m, self.done - 1, true)
        })
    }

    /// (steps back, steps forward)
    pub fn left(&self) -> (usize, usize) {
        (self.done, self.steps.len() - self.done)
    }

    fn go(&mut self, m: &mut Map, at: usize, on: bool) -> (&'static str, Touched) {
        let s = &self.steps[at];
        let mut t = Touched { objects: s.objects.is_some(), things: s.things.is_some(), ..Default::default() };
        let n = m.n();
        let mut cells = |at: usize, len: usize, w: usize, per: usize| {
            let (i, j) = (at % w / per, at / w / per);
            let last = (at % w + len).div_ceil(per);
            t.ground = join(t.ground, Some([i.saturating_sub(1), j.saturating_sub(1), last.min(n), (j + 1).min(n)]));
        };
        for (k, a, b) in &s.h {
            let (k, v) = (*k as usize, if on { b } else { a });
            m.h[k..k + v.len()].copy_from_slice(v);
            self.h[k..k + v.len()].copy_from_slice(v);
            cells(k, v.len(), n + 1, 1);
        }
        for (k, a, b) in &s.paint {
            let (k, v) = (*k as usize, if on { b } else { a });
            m.paint[k..k + v.len()].copy_from_slice(v);
            self.paint[k..k + v.len()].copy_from_slice(v);
            cells(k, v.len(), 2 * n + 1, 2);
        }
        if let Some((a, b)) = &s.objects {
            self.objects = if on { b } else { a }.clone();
            m.objects = (*self.objects).clone();
        }
        if let Some(d) = &s.things {
            self.things = if on { &d.1 } else { &d.0 }.clone();
            set_things(m, &self.things);
        }
        (s.what, t)
    }
}

#[cfg(test)]
mod tests {
    use super::super::ops;
    use super::super::pack::tests::{Dice, any};
    use super::*;

    /// Any one of the things that can be done to a map.
    fn act(m: &mut Map, d: &mut Dice) {
        let r = m.half() * 0.9;
        let mut at = |r: f32| (d.next() as f32 / u32::MAX as f32 * 8192.0 % 2.0 - 1.0) * r;
        let (x, z, x1, z1) = (at(r), at(r), at(r), at(r));
        let b = ops::Brush { x, z, r: 4.0 + d.to(50) as f32, soft: d.to(100) as f32 * 0.01, power: 0.1 + d.to(100) as f32 * 0.01 };
        match d.to(14) {
            0 => drop(ops::raise(m, &b, 3.0)),
            1 => drop(ops::raise(m, &b, -3.0)),
            2 => drop(ops::smooth(m, &b)),
            3 => drop(ops::flatten(m, &b, 12.0)),
            4 => drop(ops::noise(m, &b, d.next())),
            5 => drop(ops::ramp(m, (x, z), (x1, z1), 14.0)),
            6 => drop(ops::paint(m, &b, d.to(7) as u8, d.next())),
            7 => m.water = (d.to(3) > 0).then(|| d.span(-100, 100) as i16),
            8 if !m.objects.is_empty() => {
                let k = d.to(m.objects.len());
                m.objects.remove(k);
            }
            9 => m.objects.push(super::super::kit::fresh(super::super::kit::KINDS[d.to(20)].id)),
            10 if !m.objects.is_empty() => {
                let k = d.to(m.objects.len());
                m.objects[k].x += 100;
                m.objects[k].yaw = d.to(3600) as u16;
            }
            11 => m.gates.push(Spot { x: 100, ..Default::default() }),
            12 => m.rules.laps = d.to(9) as u8,
            _ => m.name = format!("N{}", d.to(99)),
        }
    }

    #[test]
    fn back_and_forth_leads_to_the_same_maps() {
        for seed in 1..14 {
            let mut d = Dice(seed * 7919);
            let mut m = any(&mut d, (seed % 7 == 0) as u8);
            let mut h = History::new(&m);
            // all states after a step, and which of them the map is in
            let (mut states, mut at) = (vec![m.clone()], 0usize);
            for _ in 0..160 {
                match d.to(10) {
                    0..=5 => {
                        (0..1 + d.to(3)).for_each(|_| act(&mut m, &mut d));
                        if h.commit(&m, "TEST") {
                            states.truncate(at + 1);
                            states.push(m.clone());
                            at += 1;
                        }
                    }
                    6..=8 => {
                        let went = h.undo(&mut m).is_some();
                        assert_eq!(went, at > 0);
                        at -= went as usize;
                    }
                    _ => {
                        let went = h.redo(&mut m).is_some();
                        assert_eq!(went, at + 1 < states.len());
                        at += went as usize;
                    }
                }
                assert!(m == states[at], "seed {seed}: state {at} differs");
            }
            while h.undo(&mut m).is_some() {}
            assert!(m == states[0]);
            while h.redo(&mut m).is_some() {}
            assert!(m == *states.last().unwrap());
        }
    }

    #[test]
    fn at_least_a_hundred_steps_go_back() {
        let mut m = any(&mut Dice(4), 0);
        let mut h = History::new(&m);
        let mut last = Vec::new();
        for k in 0..400 {
            // steps as large as can be: the whole ground every time
            m.h.iter_mut().for_each(|v| *v = if k % 2 == 0 { 100 } else { 200 } + k);
            last.push(m.h.clone());
            assert!(h.commit(&m, "TEST"));
        }
        for k in (0..399).rev().take(100) {
            h.undo(&mut m).unwrap();
            assert!(m.h == last[k]);
        }
    }

    #[test]
    fn what_a_step_touched_is_reported() {
        let mut m = any(&mut Dice(8), 0);
        let mut h = History::new(&m);
        let b = ops::Brush { x: 40.0, z: -80.0, r: 12.0, soft: 0.5, power: 1.0 };
        let area = ops::raise(&mut m, &b, 4.0).unwrap();
        h.commit(&m, "RAISE");
        let (what, t) = h.undo(&mut m).unwrap();
        let g = t.ground.unwrap();
        assert_eq!(what, "RAISE");
        assert!(!t.objects && !t.things);
        assert!(g[0] >= area[0].saturating_sub(1) && g[2] <= area[2] + 1 && g[1] < g[3], "{g:?} {area:?}");
    }
}
