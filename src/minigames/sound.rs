//! The noises of the mini games, computed when the game starts.
use super::super::*;
use macroquad::audio::{load_sound_from_bytes, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound};

#[derive(Clone, Copy, PartialEq)]
pub enum Snd {
    Snip,
    Ding,
    Thump,
    Horn,
    Bleat,
    Car,
    Bike,
}
const N: usize = 7;

#[derive(Default)]
pub struct Sounds {
    all: Vec<Option<Sound>>,
    /// the engine that runs
    loops: Option<Snd>,
}

const SR: f32 = 22_050.0;

pub fn wav(dur: f32, mut f: impl FnMut(f32) -> f32) -> Vec<u8> {
    let n = (SR * dur) as u32;
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + n * 2).to_le_bytes());
    wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x22\x56\0\0\x44\xac\0\0\x02\0\x10\0data");
    wav.extend((n * 2).to_le_bytes());
    for i in 0..n {
        wav.extend(((f(i as f32 / SR).clamp(-1.0, 1.0) * 28_000.0) as i16).to_le_bytes());
    }
    wav
}

pub fn noise(rng: &mut u32) -> f32 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 17;
    *rng ^= *rng << 5;
    *rng as f32 / u32::MAX as f32 * 2.0 - 1.0
}

const TAU: f32 = std::f32::consts::TAU;

fn make(s: Snd) -> Vec<u8> {
    let mut rng = 0x2545_f491u32;
    let mut lp = 0.0f32;
    match s {
        // two blades
        Snd::Snip => wav(0.16, |t| {
            let hit = |at: f32| if t < at { 0.0 } else { (-(t - at) * 90.0).exp() };
            noise(&mut rng) * (hit(0.0) * 0.5 + hit(0.06) * 0.8) + (t * 4_200.0 * TAU).sin() * hit(0.06) * 0.25
        }),
        Snd::Ding => wav(0.5, |t| ((t * 1_046.5 * TAU).sin() + 0.5 * (t * 1_568.0 * TAU).sin()) * 0.45 * (-t * 8.0).exp()),
        Snd::Thump => wav(0.28, |t| {
            lp += (noise(&mut rng) - lp) * 0.12;
            // the pitch falls as the skin gives way
            let ph = 95.0 * t + 9.0 * (1.0 - (-t * 30.0).exp());
            ((ph * TAU).sin() * 0.9 + lp * 0.7) * (-t * 15.0).exp() * (t * 900.0).min(1.0)
        }),
        Snd::Horn => wav(1.1, |t| {
            let v: f32 = [233.1, 293.7, 349.2].iter().map(|f| (1..6).map(|k| (t * f * k as f32 * TAU).sin() / k as f32).sum::<f32>()).sum();
            v * 0.16 * (t * 25.0).min(1.0) * ((1.1 - t) * 6.0).min(1.0)
        }),
        Snd::Bleat => wav(0.75, |t| {
            // a voice that trembles
            let shake = (t * 13.0 * TAU).sin();
            let ph = 330.0 * t - 25.0 * t * t + 0.35 * (t * 13.0 * TAU).cos();
            let v: f32 = (1..9).map(|k| (ph * k as f32 * TAU).sin() / (1.0 + (k as f32 - 3.0).abs())).sum();
            v * 0.30 * (0.6 + 0.4 * shake) * (t * 18.0).min(1.0) * ((0.75 - t) * 7.0).min(1.0)
        }),
        // whole turns of the crank in a second, so that it loops
        Snd::Car | Snd::Bike => {
            let (f, cyl) = if s == Snd::Car { (62.0, 0.5) } else { (88.0, 0.25) };
            wav(1.0, |t| {
                lp += (noise(&mut rng) - lp) * 0.25;
                let beat = (t * f * cyl * TAU).sin();
                let v: f32 = (1..10).map(|k| (t * f * k as f32 * TAU + k as f32).sin() / (k as f32).powf(0.8)).sum();
                (v * 0.20 * (0.75 + 0.25 * beat) + lp * 0.12) * 0.8
            })
        }
    }
}

impl Sounds {
    pub async fn load() -> Sounds {
        let mut all = Vec::new();
        for s in [Snd::Snip, Snd::Ding, Snd::Thump, Snd::Horn, Snd::Bleat, Snd::Car, Snd::Bike] {
            debug_assert_eq!(s as usize, all.len());
            all.push(load_sound_from_bytes(&make(s)).await.ok());
        }
        debug_assert_eq!(all.len(), N);
        Sounds { all, loops: None }
    }

    fn get(&self, s: Snd) -> Option<&Sound> {
        self.all.get(s as usize)?.as_ref()
    }

    pub fn quiet(&mut self) {
        if let Some(s) = self.loops.take().and_then(|s| self.get(s)) {
            stop_sound(s);
        }
    }
}

impl super::Stage {
    pub fn play(&self, s: Snd, v: f32) {
        let volume = v * self.vol;
        if let Some(s) = self.snd.get(s).filter(|_| volume > 0.01) {
            play_sound(s, PlaySoundParams { looped: false, volume });
        }
    }

    /// The engine that is always there, this loud.
    pub fn hum(&mut self, s: Snd, v: f32) {
        let volume = v * self.vol;
        if self.snd.loops != Some(s) {
            self.snd.quiet();
            if let Some(x) = self.snd.get(s) {
                play_sound(x, PlaySoundParams { looped: true, volume });
                self.snd.loops = Some(s);
            }
        } else if let Some(x) = self.snd.get(s) {
            set_sound_volume(x, volume);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noises_are_loud_enough_and_do_not_click() {
        for s in [Snd::Snip, Snd::Ding, Snd::Thump, Snd::Horn, Snd::Bleat, Snd::Car, Snd::Bike] {
            let w = make(s);
            let v: Vec<f32> = w[44..].chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
            let rms = (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
            let cut = v.iter().filter(|x| x.abs() > 0.85).count();
            assert!((0.02..0.5).contains(&rms) && cut < v.len() / 50, "{} {rms} {cut}", s as usize);
            if matches!(s, Snd::Car | Snd::Bike) {
                // the tone goes on where it began
                assert!((v[0] - v[v.len() - 1]).abs() < 0.25);
            } else {
                assert!(v[v.len() - 1].abs() < 0.05);
            }
        }
    }
}
