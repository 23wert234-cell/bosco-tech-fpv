//! Changes to the map that is drawn, for the editor: what is built, or some
//! of the ground, is made anew and the rest stays on the graphics card. The
//! shadows of the sun follow a moment later (`shadows`), a part in each frame.
use super::*;

/// Kind, place in x and z: what stands in for each other (`Piece::by`).
type Cells = std::collections::HashMap<(u8, i32, i32), (Vec3, Vec3)>;

impl Look {
    /// Puts pieces on the graphics card.
    fn take(&mut self, packs: Vec<Pack>, live: bool) -> Cells {
        let mut cells = Cells::default();
        let mut parts = Vec::new();
        for Pack { v, t, mat, square, pieces, up } in packs {
            for Packed { runs, near, far, cell } in pieces {
                let (lo, hi) = runs.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |b, r| (b.0.min(r.2), b.1.max(r.3)));
                if let Some(c) = cell {
                    let b = cells.entry(c).or_insert((lo, hi));
                    *b = (b.0.min(lo), b.1.max(hi));
                }
                parts.push(Piece { pack: self.packs.len(), runs, lo, hi, near, far, mat, square, cell, live, by: (lo, hi) });
            }
            self.packs.push(up.unwrap_or_else(|| StaticRanges::small(&v, &t, None)).textured(self.tex_of[mat].clone()));
        }
        for mut p in parts {
            p.by = p.cell.map_or(p.by, |c| cells[&c]);
            self.parts.push(p);
        }
        cells
    }

    /// The sun throws other shadows.
    fn lit_anew(&mut self, light: shade::Lit) {
        self.light = Arc::new(light);
        (self.axes, self.size) = (self.light.axes, self.light.size);
        if let Some(t) = &self.shade {
            t.update(&self.light.img);
        }
        // trees are lit one by one
        for (at, which, sun) in self.woods.iter_mut().flat_map(|w| &mut w.2) {
            let up = |k: f32| at.w_axis.truncate() + Vec3::Y * (at.y_axis.y * TALL[kind_of(*which)] * k);
            *sun = 0.25 + 0.375 * (self.light.lit(up(0.9)) + self.light.lit(up(0.6)));
        }
        self.turf.clear();
        self.grown = false;
    }

    /// Pieces go, and the buffers nothing is drawn from any more.
    fn drop(&mut self, gone: impl Fn(&Piece) -> bool) {
        self.parts.retain(|p| !gone(p));
        let mut new = vec![usize::MAX; self.packs.len()];
        for p in &self.parts {
            new[p.pack] = 0;
        }
        let mut n = 0;
        for k in new.iter_mut().filter(|k| **k == 0) {
            *k = n;
            n += 1;
        }
        let mut i = 0;
        self.packs.retain(|_| {
            i += 1;
            new[i - 1] != usize::MAX
        });
        for p in &mut self.parts {
            p.pack = new[p.pack];
        }
    }
}

fn with<R>(f: impl FnOnce(&mut Scene, &mut Look) -> R) -> Option<R> {
    SCENE.with(|s| s.borrow_mut().as_mut().and_then(|(s, l)| {
        let l = l.as_mut()?;
        l.garden.stop();
        Some(f(Arc::get_mut(s)?, l))
    }))
}

/// What is built and grows on the map that is drawn; none before it was.
pub fn build(f: impl FnOnce(&Ground) -> (Kit, Option<Grow>)) {
    with(|s, look| {
        // (never both of them in memory)
        (s.kit, s.grass) = (Kit::new(), None);
        (s.kit, s.grass) = f(&s.ground);
        let low = look.want == Quality::Low;
        look.drop(|p| p.mat < MATS && !p.live);
        let cells = look.take(built(s, &look.light, &shade::Open::none(s.sharp), low), false);
        // (those the pointer holds are the last ones)
        let held = look.woods.split_off(look.stand.min(look.woods.len()));
        look.woods = woods(s, &look.light).into_iter().filter_map(|((x, z), t)| cells.get(&(4, x, z)).map(|b| (b.0, b.1, t))).collect();
        look.stand = look.woods.len();
        look.woods.extend(held);
        look.turf.clear();
        look.grown = false;
    });
}

/// What the pointer holds: drawn with the rest until the next call.
pub fn hold(f: impl FnOnce(&Ground) -> Kit) {
    with(|s, look| {
        let kit = f(&s.ground);
        look.drop(|p| p.live);
        look.woods.truncate(look.stand);
        if kit.t.is_empty() {
            return;
        }
        let low = look.want == Quality::Low;
        let was = std::mem::replace(&mut s.kit, kit);
        let packs = built(s, &look.light, &shade::Open::none(s.sharp), low);
        let trees = woods(s, &look.light);
        s.kit = was;
        let cells = look.take(packs, true);
        look.woods.extend(trees.into_iter().filter_map(|((x, z), t)| cells.get(&(4, x, z)).map(|b| (b.0, b.1, t))));
    });
}

/// Changes the ground from and to these cells (x, z, x, z). `rough`: there is
/// more to come at once.
pub fn dig(part: [usize; 4], rough: bool, f: impl FnOnce(&mut Ground)) {
    with(|s, look| {
        f(&mut s.ground);
        let g = &s.ground;
        let side = 64;
        // (the blocks around it blend into it)
        let more = !rough as usize;
        let lo = [part[0], part[1]].map(|c| (c.saturating_sub(1) / side).saturating_sub(more));
        let hi = [part[2], part[3]].map(|c| ((c + 1) / side + more).min(g.n / side - 1));
        let some = |i: usize, j: usize| i >= lo[0] && j >= lo[1] && i <= hi[0] && j <= hi[1];
        let packs = ground(s, look.want == Quality::Low, Some(&some));
        look.drop(|p| p.cell.is_some_and(|c| c.0 == 2 && some(c.1 as usize, c.2 as usize)));
        look.take(packs, false);
        // the rows of the picture from the air that changed
        let per = g.air_n as f32 / g.n as f32;
        let (from, to) = ((part[1] as f32 * per) as usize, (((part[3] + 1) as f32 * per) as usize).min(g.air_n));
        if to > from {
            let mut bytes = g.air[from * g.air_n * 4..to * g.air_n * 4].to_vec();
            bytes.iter_mut().skip(3).step_by(4).for_each(|a| *a = 200);
            look.air.update_part(&Image { bytes, width: g.air_n as u16, height: (to - from) as u16 }, 0, from as i32, g.air_n as i32, (to - from) as i32);
            look.air.set_trilinear_mipmaps();
        }
        let m = g.cell;
        let (a, b) = (g.lo + vec2(part[0] as f32, part[1] as f32) * m, g.lo + vec2(part[2] as f32, part[3] as f32) * m);
        look.turf.retain(|q, _| {
            let lo = vec2(q.0 as f32, q.1 as f32) * 20.0;
            lo.x > b.x || lo.y > b.y || lo.x + 20.0 < a.x || lo.y + 20.0 < a.y
        });
    });
}

thread_local! {
    /// The picture of what the sun sees that is being made.
    static DARK: std::cell::RefCell<Option<Dark>> = const { std::cell::RefCell::new(None) };
}

#[cfg(not(target_arch = "wasm32"))]
type Dark = (shade::Sky, (Vec3, Vec3), Vec<shade::Strip>);
#[cfg(target_arch = "wasm32")]
type Dark = shade::Slow;

/// Begins with new shadows; `sharp` is where they are the finest.
pub fn shadows(sharp: impl FnOnce(&Ground) -> (Vec3, Vec3)) {
    with(|s, _look| {
        s.sharp = sharp(&s.ground);
        #[cfg(target_arch = "wasm32")]
        DARK.set(Some(shade::Slow::new(s, _look.sun, s.sharp, _look.want == Quality::Low)));
        #[cfg(not(target_arch = "wasm32"))]
        DARK.set(Some((shade::Sky::new(s), s.sharp, Vec::new())));
    });
}

/// Goes on with them, once in each frame.
#[cfg(not(target_arch = "wasm32"))]
pub fn shadows_step() {
    let Some((sky, sharp, mut done)) = DARK.take() else { return };
    let new = with(|_, look| {
        let (side, cut) = (if look.want == Quality::Low { 1024 } else { 2048 }, 8);
        let some: Vec<usize> = (done.len()..2 * cut).take(cut).collect();
        done.extend(places::spread(&some, |k| sky.strip(look.sun, sharp, side, (*k, cut))));
        if done.len() < 2 * cut {
            return Some((sky, sharp, done));
        }
        look.lit_anew(shade::Lit::new(done, side));
        None
    });
    DARK.set(new.flatten());
}

/// The same on one core.
#[cfg(target_arch = "wasm32")]
pub fn shadows_step() {
    let Some(mut dark) = DARK.take() else { return };
    let new = with(|s, look| {
        if !dark.step(s, 6) {
            return Some(dark);
        }
        look.lit_anew(dark.lit());
        None
    });
    DARK.set(new.flatten());
}

/// The map is another one: what was begun is of no use.
pub fn shadows_stop() {
    DARK.take();
}

/// The ground as it is drawn.
pub fn ground_at(x: f32, z: f32) -> Option<f32> {
    SCENE.with(|s| s.borrow().as_ref().map(|s| s.0.ground.at(x, z)))
}
