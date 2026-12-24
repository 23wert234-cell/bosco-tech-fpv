#!/usr/bin/env python3
"""Makes assets/scan/age.jpg for lt_wear in src/light/chunk.glsl.

usage: age_pack.py <out folder>

Own work, made of numbers only. 1024 dots square, tiles both ways. Red: soft
blotches. Green: runs of rain, upright. Blue: 0.5 is plain, cracks are below,
small stones above.
"""
import sys

import numpy as np
from PIL import Image

N = 1024
rng = np.random.default_rng(23)
fy, fx = np.meshgrid(np.fft.fftfreq(N) * N, np.fft.rfftfreq(N) * N, indexing="ij")


def field(weight):
    f = np.fft.rfft2(rng.normal(size=(N, N))) * weight
    f[0, 0] = 0
    a = np.fft.irfft2(f, (N, N))
    # evenly spread over 0..1
    return np.clip(0.5 + a / a.std() * 0.21, 0, 1)


def main():
    r = np.hypot(fx, fy)
    blotch = field((r > 0) / np.maximum(r, 2.0) ** 1.55)
    # much longer than wide, and nothing wider than a sixth of the picture
    runs = field(np.exp(-(fy / 3.0) ** 2) * (fx > 5) / np.maximum(fx, 5) ** 0.7 * np.exp(-(fx / 170) ** 2))

    yy, xx = np.mgrid[0:N, 0:N].astype(np.float32)
    wx, wy = ((field((r > 0) / np.maximum(r, 5.0) ** 1.9) - 0.5) * 150 for _ in range(2))
    # cracks run between cells
    pts = rng.uniform(0, N, (16, 2))
    d = np.full((2, N, N), 1e9)
    for px, py in pts:
        a = np.abs(xx + wx - px) % N
        b = np.abs(yy + wy - py) % N
        q = np.hypot(np.minimum(a, N - a), np.minimum(b, N - b))
        d[1] = np.where(q < d[0], d[0], np.minimum(d[1], q))
        d[0] = np.minimum(d[0], q)
    crack = np.clip(1 - (d[1] - d[0]) / 5.0, 0, 1) * np.clip((field((r > 0) / np.maximum(r, 3.0) ** 1.6) - 0.42) * 6, 0, 1)

    stone = np.zeros((N, N), np.float32)
    for _ in range(1500):
        x, y, s = rng.uniform(0, N), rng.uniform(0, N), 1.6 + 5.5 * rng.random() ** 5
        t, e = rng.uniform(0, np.pi), rng.uniform(0.6, 1.0)
        m = int(s * 1.5) + 2
        ix, iy = np.meshgrid(np.arange(int(x) - m, int(x) + m + 1), np.arange(int(y) - m, int(y) + m + 1))
        u, v = (ix - x) * np.cos(t) + (iy - y) * np.sin(t), (iy - y) * np.cos(t) - (ix - x) * np.sin(t)
        h = np.sqrt(np.clip(1 - (u / s) ** 2 - (v / s / e) ** 2, 0, 1)) * rng.uniform(0.6, 1.0)
        stone[iy % N, ix % N] = np.maximum(stone[iy % N, ix % N], h)
    blue = np.where(stone > 0, 0.5 + 0.5 * stone, 0.5 - 0.5 * crack)
    px = np.stack([blotch, runs, blue], -1)
    Image.fromarray((px * 255 + 0.5).astype(np.uint8)).save(f"{sys.argv[1]}/age.jpg", quality=78, subsampling=0, optimize=True)


main()
