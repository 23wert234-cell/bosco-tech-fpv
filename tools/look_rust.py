"""Iron in the ground: turns bare soil in the pictures of a map red, more on
steep slopes, where beds of ore, clay and rock show. What is green stays.

Usage: python3 -I tools/look_rust.py <folder with what look_land.py wrote> <name> <to folder> [to name]
"""
import io
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, map_coordinates

SRC, NAME, OUT = Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3])
TO = sys.argv[4] if len(sys.argv) > 4 else NAME


def relief(name):
    b = (SRC / f"{name}.hgt").read_bytes()
    assert b[:4] == b"PLH2"
    w, d, x0, z0, cell, base, step = struct.unpack("<HHfffff", b[4:28])
    a = np.asarray(Image.open(io.BytesIO(b[28:]))).astype(np.int64)
    zz = a[:d] | a[d:] << 8
    q = np.where(zz & 1, -(zz + 1) // 2, zz // 2).cumsum(0).cumsum(1)
    return q * step + base, x0, z0, cell


def cloud(n, m, size, seed):
    """Soft noise, -1..1 about, blobs of `size` metres in a picture of n dots of m metres."""
    a = gaussian_filter(np.random.default_rng(seed).normal(size=(n, n)), size / m * 0.4, mode="wrap")
    return np.clip(a / a.std() * 0.6, -1.2, 1.2)


def ramp(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


BEDS = np.array([[142, 84, 64], [112, 66, 52], [158, 112, 84], [124, 78, 62], [134, 112, 98], [104, 58, 46], [150, 96, 72]], float)

for part, side, q in (("", 256.0, 80), ("_land", 1024.0, 78), ("_wide", 2560.0, 74)):
    a = np.asarray(Image.open(SRC / f"{NAME}{part}.jpg").convert("RGB")).astype(float)
    n = a.shape[0]
    m = side / n
    h, x0, z0, cell = relief(NAME if part == "" else NAME + part)
    u = -side / 2 + (np.arange(n) + 0.5) * m
    z, x = np.meshgrid(u, u, indexing="ij")
    y = map_coordinates(gaussian_filter(h, 1.2 / cell), [(z - z0) / cell, (x - x0) / cell], order=1, mode="nearest")
    gz, gx = np.gradient(y, m)
    steep = ramp(0.35, 1.0, np.hypot(gx, gz))
    light = a.mean(-1, keepdims=True)
    # bare is what is no greener than it is red
    bare = ramp(8, -8, gaussian_filter(a[..., 1] - a[..., 0], 1.0))[..., None]
    # (the water has one colour and stays)
    water = (np.abs(a - [90, 90, 80]).max(-1) < 9)[..., None]
    red = light * np.array([1.24, 0.90, 0.74])
    much = np.clip(0.62 + 0.30 * cloud(n, m, 40, 1) + 0.16 * cloud(n, m, 9, 2), 0.1, 0.95)[..., None]
    out = a + (red * (0.94 + 0.08 * cloud(n, m, 22, 3)[..., None]) - a) * much * bare
    # beds, a little tilted and bent
    t = (y + 0.05 * x - 0.03 * z + 1.6 * cloud(n, m, 30, 4) + 0.5 * cloud(n, m, 7, 5)) / 2.3
    i = np.floor(t).astype(int)
    f = ramp(0.75, 1.0, t - i)[..., None]
    bed = BEDS[i % 7] * (1 - f) + BEDS[(i + 1) % 7] * f
    bed = bed * (0.75 + 0.25 * light / 130)
    out += (bed - out) * (steep[..., None] * (0.35 + 0.5 * bare))
    out = np.where(water, a, out)
    Image.fromarray(np.clip(out, 0, 255).astype(np.uint8)).save(OUT / f"{TO}{part}.jpg", quality=q, subsampling=2, optimize=True)
    print(part or "near", (OUT / f"{TO}{part}.jpg").stat().st_size // 1000, "kB", round(float(steep.mean()), 3), round(float(bare.mean()), 2))
