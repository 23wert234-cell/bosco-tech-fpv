#!/usr/bin/env python3
"""Make the cockpit alarms in assets/alarms/. Nothing here is a recording:
bells, rattles, chimes and tones are computed below, the words are spoken by
two open Piper voices.

Usage: python3 -I tools/alarm_sounds.py <voices> <repository>/assets/alarms
Needs numpy, scipy and piper-tts 1.5 or newer. <voices> holds, each with its
.onnx.json, from https://huggingface.co/rhasspy/piper-voices (en/en_US):

  en_US-norman-medium.onnx  trained from scratch on public domain LibriVox
                            readings; public domain
  en_US-joe-medium.onnx     trained on a CC0 dataset, from a CC0 base voice

What the sounds are modelled on, all from public documents:
  whoop         400 to 800 Hz in 0.3 s, 9 dB louder at its end, two of them
                and the words in about 1.4 s (FAA AC 25-6)
  stick shaker  15 strokes/s, tones at 1.6, 2.2 and 3.2 kHz (NTSB DCA26MA024)
  clacker       8 strokes/s
  fire bell     1.3, 2.8 and 3 kHz, 10 to 20 strokes/s (NTSB DCA26MA024 and
                DCA01MA034)
  cricket       impulses of several frequencies for 0.7 s, then "stall" twice,
                0.6 s apart (BEA report on F-GZCP, annex 1)
  chimes        single 0.5 s, repeating for a red warning; cavalry charge
                1.5 s (A320 FCOM, DSC-31-10)
The pitches of the chimes, the cavalry charge, the beeper and the wailer are
not published; those are chosen by ear and description.
"""
import sys
import wave
from pathlib import Path

import numpy as np
from piper import PiperVoice, SynthesisConfig
from scipy.signal import butter, sosfilt, sosfiltfilt

SR = 22050
VOICES, OUT = Path(sys.argv[1]), Path(sys.argv[2])
OUT.mkdir(parents=True, exist_ok=True)
TAU = 2 * np.pi
rng = np.random.default_rng(737320)


def secs(s):
    return np.arange(round(SR * s)) / SR


def ring(parts, length):
    """A struck thing: (Hz, level, decay in s) each."""
    t = secs(length)
    x = sum(a * np.sin(TAU * f * t) * np.exp(-t / d) for f, a, d in parts)
    return x * np.minimum(t / 0.0008, 1)


def click(length, lo, hi, decay):
    t = secs(length)
    n = sosfilt(butter(2, [lo, hi], "band", fs=SR, output="sos"), rng.standard_normal(len(t)))
    return n / np.abs(n).max() * np.exp(-t / decay)


def place(total, hits):
    """Add up (start in s, sound); what rings past the end goes on at the
    start, so the result loops without a seam."""
    n = round(SR * total)
    out = np.zeros(n)
    for at, x in hits:
        np.add.at(out, (round(at * SR) + np.arange(len(x))) % n, x)
    return out


def tone(freq, amp, harmonics=(1, 0.35, 0.18)):
    """`freq` in Hz for every sample."""
    ph = TAU * np.cumsum(freq) / SR
    return amp * sum(a * np.sin(ph * (k + 1)) for k, a in enumerate(harmonics))


def edges(x, s=0.006):
    n = round(SR * s)
    x = x.copy()
    x[:n] *= np.linspace(0, 1, n)
    x[-n:] *= np.linspace(1, 0, n)
    return x


def level(x, rms, peak=0.95):
    """Loudness as wanted where it sounds; tips are rounded off, not cut."""
    loud = np.abs(x) > 0.05 * np.abs(x).max()
    x = x * rms / np.sqrt(np.mean(x[loud] ** 2))
    x = peak * np.tanh(x / peak)
    return x


def save(name, x, rms, loop=False):
    x = level(x - x.mean(), rms)
    if not loop:
        x = edges(x)
    pcm = np.round(x * 32767).astype("<i2")
    with wave.open(str(OUT / f"{name}.wav"), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(pcm.tobytes())
    print(f"{name:<16}{len(pcm) / SR:6.3f} s  peak {np.abs(x).max():.2f}")


# ---- voices ----


class Speaker:
    def __init__(self, file, band, pitch, slow, drive):
        self.voice = PiperVoice.load(str(VOICES / file))
        assert self.voice.config.sample_rate == SR
        self.band, self.pitch, self.slow, self.drive = band, pitch, slow, drive

    def words(self, *words):
        """Said in one breath, which these voices do far better than a single
        word, then taken apart at the pauses."""
        # no noise: the same words come out the same every time, and flat
        cfg = SynthesisConfig(length_scale=self.slow * self.pitch, noise_scale=0.0, noise_w_scale=0.0)
        text = ", ".join(words) + "."
        x = np.concatenate([c.audio_float_array for c in self.voice.synthesize(text, cfg)]).astype(float)
        # another pitch by another speed, which length_scale has made up for
        x = np.interp(np.arange(0, len(x) - 1, self.pitch), np.arange(len(x)), x)
        env = np.sqrt(np.convolve(x**2, np.ones(330) / 330, "same"))
        on = np.flatnonzero(env > 0.04 * env.max())
        pauses = np.sort(np.argsort(np.diff(on))[-(len(words) - 1) :])
        starts, ends = np.r_[on[0], on[pauses + 1]], np.r_[on[pauses], on[-1]]
        return [self.speaker(x[max(i - 330, 0) : j + 440]) for i, j in zip(starts, ends)]

    def speaker(self, x):
        """A small loudspeaker behind a compressor."""
        x = sosfiltfilt(butter(3, self.band, "band", fs=SR, output="sos"), x / np.abs(x).max())
        env = np.sqrt(sosfiltfilt(butter(1, 12, fs=SR, output="sos"), x**2).clip(1e-7))
        x = x / (env + 0.06 * env.max()) ** 0.5
        x = x / np.abs(x).max()
        return edges(np.tanh(self.drive * x) / np.tanh(self.drive))

    def twice(self, text, gap=0.13):
        x, y = self.words(text, text)
        return np.concatenate([x, np.zeros(round(SR * gap)), y])


# ---- in the style of Boeing ----

b = Speaker("en_US-norman-medium.onnx", (330, 4300), 0.96, 1.0, 2.2)
LOUD, VOICE, SOFT = 0.32, 0.34, 0.25

stroke = ring([(92, 1.0, 0.018), (1600, 0.5, 0.010), (2200, 0.35, 0.008), (3200, 0.28, 0.006)], 0.06)
save("b_shaker", place(0.8, [(k / 15, stroke * (1.0 if k % 2 else 0.85) + 0.45 * click(0.06, 700, 5000, 0.007)) for k in range(12)]), LOUD, True)

tick = ring([(1250, 1.0, 0.007), (2650, 0.7, 0.005), (4100, 0.3, 0.003)], 0.05)
tock = ring([(980, 0.8, 0.008), (2100, 0.6, 0.005)], 0.05)
clack = [(k / 8 + at, x + 0.4 * click(0.05, 1000, 6000, 0.003)) for k in range(8) for at, x in ((0.0, tick), (0.042, tock))]
save("b_clacker", place(1.0, clack), LOUD, True)

gong = [(1300, 1.0, 0.16), (2800, 0.8, 0.10), (3000, 0.6, 0.12), (4350, 0.25, 0.04), (640, 0.2, 0.2)]
save("b_bell", place(1.0, [(k / 14, ring(gong, 0.7) + 0.3 * click(0.7, 2500, 8000, 0.002)) for k in range(14)]), 0.28, True)

t = secs(0.3)
whoop = edges(tone(400 + 400 * t / 0.3, 10 ** (9 / 20 * (t / 0.3 - 1))), 0.01)
gap = np.zeros(round(SR * 0.03))
voice = b.words("Pull up", "pull up")[1]
save("b_pull_up", np.concatenate([whoop * 0.8, gap, whoop * 0.8, gap, voice * 0.9]), VOICE)

t = secs(0.11)
beep = np.concatenate([edges(tone(np.full(len(t), 1020.0), 1.0, (1, 0.5, 0.3)), 0.008), np.zeros(round(SR * 0.07))])
save("b_caution", np.tile(beep, 4)[: -round(SR * 0.06)], SOFT)

t = secs(1.5)
save("b_ap_off", tone(620 + 260 * np.sin(TAU * 2.0 * t - np.pi / 2), np.ones(len(t)), (1, 0.6, 0.4, 0.25)), SOFT)

save("b_sink_rate", b.twice("Sink rate"), VOICE)
save("b_terrain", b.twice("Terrain"), VOICE)
save("b_bank_angle", b.twice("Bank angle"), VOICE)
save("b_dont_sink", b.twice("Don't sink"), VOICE)

# ---- in the style of Airbus ----

a = Speaker("en_US-joe-medium.onnx", (240, 5200), 1.0, 1.1, 1.4)

chirp = [(k * 0.0125, ring([(2750, 1.0, 0.004), (3400, 0.8, 0.003), (4600, 0.5, 0.003), (1900, 0.3, 0.004)], 0.03)) for k in range(12)]
cricket = place(0.72, [(j * 0.235 + at, x) for j in range(3) for at, x in chirp])
stall, again = a.words("Stall", "stall")
# 0.6 s from one word to the next, and 1.95 s round
save("a_stall", place(1.95, [(0.0, cricket * 0.75), (0.74, stall), (1.34, again)]), VOICE, True)

ding = [(1050, 1.0, 0.16), (2100, 0.45, 0.10), (3150, 0.2, 0.05), (4200, 0.1, 0.03)]
save("a_crc", place(1.2, [(k * 0.4, ring(ding, 0.8)) for k in range(3)]), 0.28, True)
save("a_chime", ring([(f * 0.75, v, d * 1.1) for f, v, d in ding], 0.7), SOFT)

# a bugle's triplets
notes, cav = [(523.25, 0.09), (659.26, 0.09), (783.99, 0.09), (659.26, 0.09), (783.99, 0.14)], []
for f, d in notes * 3:
    cav.append(edges(tone(np.full(round(SR * d), f), 1.0, (1, 0.8, 0.6, 0.35, 0.2)), 0.008))
save("a_ap_off", np.concatenate(cav), SOFT)

save("a_pull_up", a.twice("Pull up", 0.22), VOICE)
save("a_sink_rate", a.twice("Sink rate"), VOICE)
save("a_terrain", a.twice("Terrain"), VOICE)
save("a_bank_angle", a.twice("Bank angle"), VOICE)
save("a_dont_sink", a.twice("Don't sink"), VOICE)
save("a_retard", a.words("Retard", "retard")[0], VOICE)

for who, s in (("b", b), ("a", a)):
    for n, x in zip((50, 40, 30, 20, 10), s.words("Fifty", "forty", "thirty", "twenty", "ten")):
        save(f"{who}_{n}", x, VOICE)

print(f"{sum(f.stat().st_size for f in OUT.glob('*.wav')) / 1e3:.0f} kB")
