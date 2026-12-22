use crate::{AudioContext, PlaySoundParams};

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc;

enum AudioMessage {
    AddSound(u32, Arc<Samples>),
    Play(u32, u32, bool, f32),
    Stop(u32),
    StopAll(u32),
    SetVolume(u32, f32),
    SetVolumeAll(u32, f32),
    SetPitch(u32, f32),
    SetPitchAll(u32, f32),
    Delete(u32),
}

#[derive(Debug)]
pub struct SoundState {
    sound_id: u32,
    play_id: u32,
    frame: f64,
    data: Arc<Samples>,
    looped: bool,
    volume: f32,
    pitch: f32,
}

impl SoundState {
    fn mix_into(&mut self, buffer: &mut [f32]) -> bool {
        let total_frames = self.data.frames;
        if total_frames == 0 {
            return true;
        }
        let step = (self.pitch as f64).clamp(0.05, 8.0);
        let vol = self.volume;
        if vol == 0.0 {
            // silent: only keep its place
            self.frame += step * (buffer.len() / 2) as f64;
            if self.frame >= total_frames as f64 {
                self.frame %= total_frames as f64;
                return !self.looped;
            }
            return false;
        }
        let mix = match (self.data.channels, self.data.step == 1.0) {
            (1, true) => Self::mix::<1, true>,
            (1, false) => Self::mix::<1, false>,
            (_, true) => Self::mix::<2, true>,
            (_, false) => Self::mix::<2, false>,
        };
        mix(self, buffer, step, vol)
    }

    /// `C` channels, `N` when the file has 44100 Hz itself.
    fn mix<const C: usize, const N: bool>(&mut self, buffer: &mut [f32], step: f64, vol: f32) -> bool {
        let (data, total) = (&*self.data, self.data.frames as u32);
        let mut frame = self.frame;
        for out in buffer.chunks_exact_mut(2) {
            let mut i0 = frame as i64 as u32;
            if i0 >= total {
                if !self.looped {
                    return true;
                }
                frame %= total as f64;
                i0 = frame as i64 as u32;
            }
            let f = (frame - i0 as f64) as f32;
            let mut s = data.frame::<C, N>(i0);
            if f != 0.0 {
                let i1 = if i0 + 1 < total {
                    i0 + 1
                } else if self.looped {
                    0
                } else {
                    i0
                };
                let s1 = data.frame::<C, N>(i1);
                s = [s[0] * (1.0 - f) + s1[0] * f, s[1] * (1.0 - f) + s1[1] * f];
            }
            out[0] += s[0] * vol;
            out[1] += s[1] * vol;
            frame += step;
        }
        self.frame = frame;
        false
    }
}

pub struct Mixer {
    rx: mpsc::Receiver<AudioMessage>,
    sounds: HashMap<u32, Arc<Samples>>,
    mixer_state: Vec<SoundState>,
}

pub struct MixerBuilder {
    rx: mpsc::Receiver<AudioMessage>,
}

pub struct MixerControl {
    tx: mpsc::Sender<AudioMessage>,
    sound_id: Cell<u32>,
    play_id: Cell<u32>,
}

pub struct Playback {
    play_id: u32,
}

impl Playback {
    pub fn stop(self, ctx: &AudioContext) {
        ctx.mixer_ctrl.send(AudioMessage::Stop(self.play_id));
    }

    pub fn set_volume(&self, ctx: &AudioContext, volume: f32) {
        ctx.mixer_ctrl
            .send(AudioMessage::SetVolume(self.play_id, volume));
    }

    pub fn set_pitch(&self, ctx: &AudioContext, pitch: f32) {
        ctx.mixer_ctrl
            .send(AudioMessage::SetPitch(self.play_id, pitch));
    }
}

impl MixerControl {
    pub fn load(&self, data: &[u8]) -> u32 {
        let sound_id = self.sound_id.get();

        let samples = Arc::new(Samples::from_wav(data).expect("a 16-bit PCM WAV file"));

        self.tx
            .send(crate::mixer::AudioMessage::AddSound(sound_id, samples))
            .unwrap_or_else(|_| println!("Audio thread died"));
        self.sound_id.set(sound_id + 1);

        sound_id
    }

    pub fn play(&self, sound_id: u32, params: PlaySoundParams) -> Playback {
        let play_id = self.play_id.get();

        self.send(AudioMessage::Play(
            sound_id,
            play_id,
            params.looped,
            params.volume,
        ));

        self.play_id.set(play_id + 1);

        Playback { play_id }
    }

    pub fn stop(&self, play_id: u32) {
        self.send(AudioMessage::Stop(play_id));
    }

    pub fn stop_all(&self, sound_id: u32) {
        self.send(AudioMessage::StopAll(sound_id));
    }

    pub fn set_volume_all(&self, sound_id: u32, volume: f32) {
        self.send(AudioMessage::SetVolumeAll(sound_id, volume));
    }

    pub fn set_pitch_all(&self, sound_id: u32, pitch: f32) {
        self.send(AudioMessage::SetPitchAll(sound_id, pitch));
    }

    pub fn delete(&self, sound_id: u32) {
        self.send(AudioMessage::Delete(sound_id));
    }

    fn send(&self, message: AudioMessage) {
        self.tx
            .send(message)
            .unwrap_or_else(|_| println!("Audio thread died"))
    }
}

impl MixerBuilder {
    pub fn build(self) -> Mixer {
        Mixer {
            rx: self.rx,
            sounds: HashMap::new(),
            mixer_state: vec![],
        }
    }
}

impl Mixer {
    pub fn new() -> (MixerBuilder, MixerControl) {
        let (tx, rx) = mpsc::channel();

        (
            MixerBuilder { rx },
            MixerControl {
                tx,
                sound_id: Cell::new(0),
                play_id: Cell::new(0),
            },
        )
    }

    pub fn fill_audio_buffer(&mut self, buffer: &mut [f32], frames: usize) {
        while let Ok(message) = self.rx.try_recv() {
            match message {
                AudioMessage::AddSound(id, data) => {
                    self.sounds.insert(id, data);
                }
                AudioMessage::Play(sound_id, play_id, looped, volume) => {
                    if let Some(data) = self.sounds.get(&sound_id) {
                        self.mixer_state.push(SoundState {
                            sound_id,
                            play_id,
                            frame: 0.0,
                            data: data.clone(),
                            looped,
                            volume,
                            pitch: 1.0,
                        });
                    }
                }
                AudioMessage::Stop(play_id) => {
                    if let Some(i) = self.mixer_state.iter().position(|s| s.play_id == play_id) {
                        self.mixer_state.swap_remove(i);
                    }
                }
                AudioMessage::StopAll(sound_id) => {
                    for i in (0..self.mixer_state.len()).rev() {
                        if self.mixer_state[i].sound_id == sound_id {
                            self.mixer_state.swap_remove(i);
                        }
                    }
                }
                AudioMessage::SetVolume(play_id, volume) => {
                    if let Some(sound) = self.mixer_state.iter_mut().find(|s| s.play_id == play_id)
                    {
                        sound.volume = volume;
                    }
                }
                AudioMessage::SetVolumeAll(sound_id, volume) => {
                    for sound in self
                        .mixer_state
                        .iter_mut()
                        .filter(|s| s.sound_id == sound_id)
                    {
                        sound.volume = volume;
                    }
                }
                AudioMessage::SetPitch(play_id, pitch) => {
                    if let Some(sound) = self.mixer_state.iter_mut().find(|s| s.play_id == play_id)
                    {
                        sound.pitch = pitch;
                    }
                }
                AudioMessage::SetPitchAll(sound_id, pitch) => {
                    for sound in self
                        .mixer_state
                        .iter_mut()
                        .filter(|s| s.sound_id == sound_id)
                    {
                        sound.pitch = pitch;
                    }
                }
                AudioMessage::Delete(sound_id) => {
                    for i in (0..self.mixer_state.len()).rev() {
                        if self.mixer_state[i].sound_id == sound_id {
                            self.mixer_state.swap_remove(i);
                        }
                    }
                    self.sounds.remove(&sound_id);
                }
            }
        }

        // zeroize the buffer
        buffer.fill(0.0);

        // Note: Doing manual iteration so we can remove sounds that finished playing
        let mut i = 0;

        while let Some(sound) = self.mixer_state.get_mut(i) {
            let finished = sound.mix_into(buffer);
            if finished {
                self.mixer_state.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }
}

/// A sound the way its file has it; 44100 Hz stereo is made while mixing.
#[derive(Debug)]
struct Samples {
    pcm: Box<[i16]>,
    channels: usize,
    /// file frames per 44100 Hz frame
    step: f64,
    /// length in 44100 Hz frames
    frames: usize,
}

impl Samples {
    fn from_wav(bytes: &[u8]) -> Option<Samples> {
        let u16_at = |b: &[u8], i: usize| Some(u16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?]));
        let u32_at = |b: &[u8], i: usize| Some(u32::from_le_bytes([*b.get(i)?, *b.get(i + 1)?, *b.get(i + 2)?, *b.get(i + 3)?]));
        if bytes.get(..4)? != b"RIFF" || bytes.get(8..12)? != b"WAVE" {
            return None;
        }
        let (mut at, mut format) = (12, None);
        loop {
            let len = u32_at(bytes, at + 4)? as usize;
            let body = &bytes[at + 8..];
            match &bytes[at..at + 4] {
                b"fmt " => {
                    let (channels, rate) = (u16_at(body, 2)? as usize, u32_at(body, 4)?);
                    if u16_at(body, 0)? != 1 || u16_at(body, 14)? != 16 || !(1..=2).contains(&channels) {
                        return None;
                    }
                    format = Some((channels, rate));
                }
                b"data" => {
                    let (channels, rate) = format?;
                    let pcm: Box<[i16]> = body[..len.min(body.len())].chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]])).collect();
                    let frames = ((44100f64 / rate as f64) * (pcm.len() / channels) as f64).round() as usize;
                    return Some(Samples { pcm, channels, step: rate as f64 / 44100.0, frames });
                }
                _ => {}
            }
            at += 8 + len + len % 2;
        }
    }

    #[inline(always)]
    fn file_frame<const C: usize>(&self, i: usize) -> [f32; 2] {
        let s = &self.pcm[i * C..i * C + C];
        [s[0], s[C - 1]].map(|s| s as f32 / 32768.0)
    }

    /// Frame `n` at 44100 Hz, linearly interpolated.
    #[inline(always)]
    fn frame<const C: usize, const N: bool>(&self, n: u32) -> [f32; 2] {
        if N {
            return self.file_frame::<C>(n as usize);
        }
        let last = self.pcm.len() / C - 1;
        let pos = n as f64 * self.step;
        let i0 = (pos as i64 as usize).min(last);
        let f = (pos - i0 as i64 as f64) as f32;
        let (a, b) = (self.file_frame::<C>(i0), self.file_frame::<C>((i0 + 1).min(last)));
        [a[0] * (1.0 - f) + b[0] * f, a[1] * (1.0 - f) + b[1] * f]
    }
}
