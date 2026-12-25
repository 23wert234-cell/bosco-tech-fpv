//! GOAT HERDING: a flock that runs from aircraft. Only the server moves it.
use super::arena::*;

pub const MOST: usize = 36;
/// an aircraft frightens them from here, m
pub const FEAR_R: f32 = 16.0;
const RUN: f32 = 7.5;
/// they graze up to so far before the mouths of the pens
pub const EDGE: f32 = 1.0;
/// ms in the pen until it comes back to the middle
const HOME_MS: f32 = 5_000.0;

#[derive(Clone, Copy, Debug)]
pub struct Goat {
    pub x: f32,
    pub z: f32,
    pub vx: f32,
    pub vz: f32,
    pub yaw: f32,
    pub scared: f32,
    /// home for so many ms
    pub home: Option<f32>,
    mood: f32,
    dir: f32,
}

pub struct Flock {
    pub goats: Vec<Goat>,
    rng: u32,
}

fn hyp(x: f32, z: f32) -> f32 {
    (x * x + z * z).sqrt()
}

impl Flock {
    pub fn new(seed: u32) -> Flock {
        Flock { goats: Vec::new(), rng: seed | 1 }
    }

    /// 0..1
    fn rnd(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / 16_777_216.0
    }

    fn fresh(&mut self) -> Goat {
        let (a, r) = (self.rnd() * std::f32::consts::TAU, self.rnd().sqrt() * 26.0);
        let yaw = self.rnd() * std::f32::consts::TAU;
        Goat { x: a.sin() * r, z: a.cos() * r, vx: 0.0, vz: 0.0, yaw, scared: 0.0, home: None, mood: self.rnd() * 6.0, dir: yaw }
    }

    /// As many as the pilots can keep busy.
    pub fn fill(&mut self, pilots: usize) {
        let n = (14 + 3 * pilots).min(MOST);
        while self.goats.len() < n {
            let g = self.fresh();
            self.goats.push(g);
        }
        self.goats.truncate(n);
    }

    /// `open`: pens somebody owns. Returns the pens of goats that came home.
    pub fn step(&mut self, pens: &Pens, dt: f32, drones: &[P3], open: [bool; PENS as usize]) -> Vec<(u8, P3)> {
        let fence = pens.near - EDGE;
        let mut home = Vec::new();
        let was = self.goats.clone();
        for i in 0..was.len() {
            let mut g = was[i];
            if let Some(ms) = &mut g.home {
                *ms += dt * 1000.0;
                let over = *ms > HOME_MS;
                (g.vx, g.vz) = (g.vx * 0.9, g.vz * 0.9);
                self.goats[i] = if over { self.fresh() } else { g };
                continue;
            }
            // away from every aircraft that is near, the nearer the faster
            let (mut fx, mut fz, mut fear) = (0.0, 0.0, 0.0f32);
            for d in drones {
                let (dx, dz) = (g.x - d[0], g.z - d[2]);
                let l = len([dx, d[1] - 0.8, dz]);
                if l < FEAR_R {
                    let k = 1.0 - l / FEAR_R;
                    let h = hyp(dx, dz).max(0.3);
                    (fx, fz) = (fx + dx / h * k, fz + dz / h * k);
                    fear = fear.max(k);
                }
            }
            g.scared = if fear > 0.0 { (fear * 1.7).min(1.0).max(g.scared) } else { (g.scared - dt * 0.7).max(0.0) };
            // the others: not too close, but not alone
            let (mut sx, mut sz, mut cx, mut cz, mut n) = (0.0, 0.0, 0.0, 0.0, 0.0f32);
            for (j, o) in was.iter().enumerate() {
                let (dx, dz) = (o.x - g.x, o.z - g.z);
                let l = hyp(dx, dz);
                if j == i || o.home.is_some() || l > 11.0 {
                    continue;
                }
                if l < 1.7 {
                    let k = (1.7 - l) / l.max(0.1);
                    (sx, sz) = (sx - dx * k, sz - dz * k);
                }
                (cx, cz, n) = (cx + dx, cz + dz, n + 1.0);
            }
            let (mut wx, mut wz) = (sx * 2.5, sz * 2.5);
            if fear > 0.0 {
                let f = hyp(fx, fz).max(0.05);
                let v = RUN * (0.35 + 0.65 * g.scared);
                (wx, wz) = (wx + fx / f * v, wz + fz / f * v);
                if n > 0.0 {
                    // they run as a flock
                    (wx, wz) = (wx + cx / n * 0.22, wz + cz / n * 0.22);
                }
            } else if g.scared > 0.0 {
                let v = hyp(g.vx, g.vz).max(0.1);
                (wx, wz) = (wx + g.vx / v * RUN * 0.6 * g.scared, wz + g.vz / v * RUN * 0.6 * g.scared);
            } else {
                // a few steps now and then
                g.mood -= dt;
                if g.mood < 0.0 {
                    let (a, b) = (self.rnd(), self.rnd());
                    (g.mood, g.dir) = (3.0 + a * 6.0, g.yaw + (b - 0.5) * 3.0);
                }
                if g.mood < 1.6 {
                    (wx, wz) = (wx - g.dir.sin() * 0.9, wz - g.dir.cos() * 0.9);
                }
                if n > 0.0 && hyp(cx / n, cz / n) > 5.0 {
                    (wx, wz) = (wx + cx / n * 0.08, wz + cz / n * 0.08);
                }
            }
            let v = hyp(wx, wz);
            if v > RUN {
                (wx, wz) = (wx * RUN / v, wz * RUN / v);
            }
            let k = 1.0 - (-dt * 4.5f32).exp();
            (g.vx, g.vz) = (g.vx + (wx - g.vx) * k, g.vz + (wz - g.vz) * k);
            (g.x, g.z) = (g.x + g.vx * dt, g.z + g.vz * dt);
            // the fence, with the open pens as the only gaps
            let r = hyp(g.x, g.z);
            if r > fence {
                let a = g.x.atan2(g.z);
                let side = ((a - pen_angle(0)) / std::f32::consts::FRAC_PI_4).round().rem_euclid(PENS as f32) as u8;
                let (s, c) = pen_angle(side).sin_cos();
                let (ahead, across) = (g.x * s + g.z * c, g.x * c - g.z * s);
                let in_pen = hyp(was[i].x, was[i].z) > fence;
                let half = pens.half - 0.7;
                // nobody wanders home by itself
                if open[side as usize] && (in_pen || g.scared > 0.1) && across.abs() < half + if in_pen { 9.0 } else { 0.0 } {
                    let across = across.clamp(-half, half);
                    let ahead = ahead.min(pens.far - 1.2);
                    (g.x, g.z) = (ahead * s + across * c, ahead * c - across * s);
                    if ahead > pens.near + 2.0 {
                        g.home = Some(0.0);
                        home.push((side, [g.x, 0.8, g.z]));
                    }
                } else {
                    // along it
                    let (nx, nz) = (g.x / r, g.z / r);
                    let out = (g.vx * nx + g.vz * nz).max(0.0);
                    (g.x, g.z) = (nx * fence, nz * fence);
                    let t = if g.vx * nz - g.vz * nx >= 0.0 { 1.0 } else { -1.0 };
                    (g.vx, g.vz) = (g.vx - nx * out + nz * t * out * 0.8, g.vz - nz * out - nx * t * out * 0.8);
                }
            }
            if hyp(g.vx, g.vz) > 0.25 {
                let to = (-g.vx).atan2(-g.vz);
                let d = (to - g.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                g.yaw = (g.yaw + d * (1.0 - (-dt * 8.0f32).exp())).rem_euclid(std::f32::consts::TAU);
            }
            self.goats[i] = g;
        }
        home
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goats_run_away_and_can_be_driven_home() {
        let pens = of_game(GOATS, 0).pens().unwrap();
        let mut f = Flock::new(7);
        f.fill(1);
        assert_eq!(f.goats.len(), 17);
        // left alone they stay about where they are
        for _ in 0..3000 {
            assert!(f.step(pens, 0.033, &[], [true; 8]).is_empty());
        }
        assert!(f.goats.iter().all(|g| hyp(g.x, g.z) <= pens.near - EDGE + 0.01));
        // a dog behind the farthest one, on the way to pen 2
        let mut open = [false; 8];
        open[2] = true;
        let (s, c) = pen_angle(2).sin_cos();
        let mut home = 0;
        for _ in 0..20_000 {
            let far = f.goats.iter().filter(|g| g.home.is_none()).min_by(|a, b| (a.x * s + a.z * c).total_cmp(&(b.x * s + b.z * c)));
            let Some(g) = far else {
                // all of them are home: they come back in a moment
                f.step(pens, 0.033, &[], open);
                continue;
            };
            let (dx, dz) = (g.x - s * 79.0, g.z - c * 79.0);
            let l = hyp(dx, dz).max(1.0);
            let dog = [g.x + dx / l * 6.0, 2.0, g.z + dz / l * 6.0];
            for (pen, _) in f.step(pens, 0.033, &[dog], open) {
                assert_eq!(pen, 2);
                home += 1;
            }
            assert!(f.goats.iter().all(|g| g.x.is_finite() && hyp(g.x, g.z) < 90.0));
        }
        assert!(home > 20, "{home}");
        f.fill(100);
        assert_eq!(f.goats.len(), MOST);
    }
}
