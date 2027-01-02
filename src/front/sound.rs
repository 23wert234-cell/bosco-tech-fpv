//! The noises of a FRONT, computed when the game starts.
use crate::minigames::sound::{noise, wav};
use macroquad::audio::{load_sound_from_bytes, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Snd {
    /// a gun aims: two short tones
    Lock,
    /// something of the enemy's is marked
    Mark,
    /// good news for the own side, and bad news
    Gain,
    Loss,
    /// the radio is disturbed; runs on
    Hiss,
}
pub const ALL: [Snd; 5] = [Snd::Lock, Snd::Mark, Snd::Gain, Snd::Loss, Snd::Hiss];

const TAU: f32 = std::f32::consts::TAU;

fn tone(t: f32, f: f32) -> f32 {
    (t * f * TAU).sin() + 0.3 * (t * f * 2.0 * TAU).sin()
}

pub fn make(s: Snd) -> Vec<u8> {
    let mut rng = 0x2545_f491u32;
    let edge = |t: f32, from: f32, to: f32| ((t - from) * 250.0).clamp(0.0, 1.0) * ((to - t) * 250.0).clamp(0.0, 1.0);
    match s {
        Snd::Lock => wav(0.24, |t| tone(t, 1480.0) * 0.5 * (edge(t, 0.0, 0.08) + edge(t, 0.13, 0.21))),
        Snd::Mark => wav(0.3, |t| (tone(t, 880.0) * edge(t, 0.0, 0.1) + tone(t, 1320.0) * edge(t, 0.1, 0.29)) * 0.4 * (1.0 - t * 2.0)),
        Snd::Gain => wav(0.7, |t| {
            let f = [392.0, 523.3, 659.3][((t * 6.0) as usize).min(2)];
            tone(t, f) * 0.4 * (t * 60.0).min(1.0) * ((0.69 - t) * 5.0).clamp(0.0, 1.0)
        }),
        Snd::Loss => wav(0.7, |t| {
            let f = [392.0, 329.6, 261.6][((t * 6.0) as usize).min(2)];
            tone(t, f) * 0.4 * (t * 60.0).min(1.0) * ((0.69 - t) * 5.0).clamp(0.0, 1.0)
        }),
        Snd::Hiss => {
            let mut lp = 0.0f32;
            wav(1.0, |t| {
                let n = noise(&mut rng);
                lp += (n - lp) * 0.35;
                // the hum of the lines lies under it
                (n - lp) * 0.28 + (t * 100.0 * TAU).sin() * 0.05
            })
        }
    }
}

#[derive(Default)]
pub struct Sounds {
    all: Vec<Option<Sound>>,
    hisses: bool,
}

impl Sounds {
    pub async fn load() -> Sounds {
        let mut all = Vec::new();
        for s in ALL {
            all.push(load_sound_from_bytes(&make(s)).await.ok());
        }
        Sounds { all, hisses: false }
    }

    fn get(&self, s: Snd) -> Option<&Sound> {
        self.all.get(s as usize)?.as_ref()
    }

    pub fn play(&self, s: Snd, volume: f32) {
        if let Some(s) = self.get(s).filter(|_| volume > 0.01) {
            play_sound(s, PlaySoundParams { looped: false, volume });
        }
    }

    /// This loud from now on, 0 stops it.
    pub fn hiss(&mut self, volume: f32) {
        let on = volume > 0.01;
        if let Some(s) = self.get(Snd::Hiss) {
            match (on, self.hisses) {
                (true, false) => play_sound(s, PlaySoundParams { looped: true, volume }),
                (true, true) => set_sound_volume(s, volume),
                (false, true) => stop_sound(s),
                _ => {}
            }
        }
        self.hisses = on;
    }
}
