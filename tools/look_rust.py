"""Iron in the ground: turns bare soil in the pictures of a map red, more on
steep slopes, where beds of ore, clay and rock show. What is green stays.
Rain has cut gullies: where water gathers on the relief the ground is a little
lower than surveyed, and washed out.

Usage: python3 -I tools/look_rust.py <folder with what look_land.py wrote> <name> <to folder> [to name]
"""
import heapq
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


def write(name, h, x0, z0, cell, step, coarse):
    """As in tools/look_land.py."""
    base = float(np.floor(h.min()))
    q = np.round((h - base) / step).astype(np.int64)
    gy, gx = np.gradient(h, cell)
    q = np.where(np.hypot(gx, gy) > 0.35, (q + coarse // 2) // coarse * coarse, q)
    p = np.zeros((q.shape[0] + 1, q.shape[1] + 1), np.int64)
    p[1:, 1:] = q
    d = q - (p[1:, :-1] + p[:-1, 1:] - p[:-1, :-1])
    zz = np.where(d < 0, -2 * d - 1, 2 * d)
    f = io.BytesIO()
    Image.fromarray(np.vstack([zz & 255, zz >> 8]).astype(np.uint8)).save(f, "PNG", optimize=True)
    (OUT / f"{name}.hgt").write_bytes(b"PLH2" + struct.pack("<HHfffff", h.shape[1], h.shape[0], x0, z0, cell, base, step) + f.getvalue())


def runoff(h):
    """How many cells drain through each one, flooded from the rim and the lakes up,
    and how deep water would stand there."""
    n, w = h.shape
    pond = np.zeros(h.shape, np.float32)
    seen = np.zeros(h.shape, bool)
    seen[0] = seen[-1] = seen[:, 0] = seen[:, -1] = True
    seen |= h < 0.2
    q = [(max(float(h[i, j]), 0.0), int(i), int(j)) for i, j in zip(*np.nonzero(seen))]
    heapq.heapify(q)
    into = np.full(h.shape, -1, np.int64)
    order = []
    ht = h.tolist()
    done = seen.tolist()
    to = {}
    while q:
        y, i, j = heapq.heappop(q)
        order.append(i * w + j)
        pond[i, j] = y - ht[i][j]
        for a, b in ((-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (-1, 1), (1, -1), (1, 1)):
            k, m = i + a, j + b
            if 0 <= k < n and 0 <= m < w and not done[k][m]:
                done[k][m] = True
                to[k * w + m] = i * w + j
                heapq.heappush(q, (max(ht[k][m], y + 1e-4), k, m))
    much = [1.0] * (n * w)
    for c in reversed(order):
        if c in to:
            much[to[c]] += much[c]
    return np.array(much).reshape(h.shape), pond


def cloud(n, m, size, seed):
    """Soft noise, -1..1 about, blobs of `size` metres in a picture of n dots of m metres."""
    a = gaussian_filter(np.random.default_rng(seed).normal(size=(n, n)), size / m * 0.4, mode="wrap")
    return np.clip(a / a.std() * 0.6, -1.2, 1.2)


def ramp(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


BEDS = np.array([[142, 84, 64], [112, 66, 52], [158, 112, 84], [124, 78, 62], [134, 112, 98], [104, 58, 46], [150, 96, 72]], float)

land, LX, LZ, LC = relief(NAME + "_land")
assert LC == 1.0
# (small bumps make the water wind)
k = land.shape[0]
flow, pond = runoff(gaussian_filter(land, 1.0) + 0.45 * cloud(k, 1.0, 9, 6) + 0.16 * cloud(k, 1.0, 3.5, 7))
flow = np.log10(flow)
run = ramp(1.95, 3.3, flow)
wind = 0.75 + 0.35 * cloud(k, 1.0, 14, 12)
near_run = np.maximum(gaussian_filter(run, 1.0) * 2.5, gaussian_filter(ramp(2.7, 4.0, flow), 1.8) * 4.2).clip(0, 1) * wind.clip(0.3, 1)
flank = (gaussian_filter(run, 2.5) * 5.5 * wind).clip(0, 1)
# (where it would stand the way across is straight, and no water cuts)
dry = ramp(0.8, 2.0, land) * ramp(0.35, 0.05, gaussian_filter(((pond > 0.40) & (land > 0.5)).astype(float), 2.5))
flank *= dry
near_run *= dry
CUT = 1.15 * near_run
write(TO + "_land", land - CUT, LX, LZ, LC, 0.03, 8)
h, x0, z0, cell = relief(NAME)
j, i = np.meshgrid(x0 + np.arange(h.shape[1]) * cell, z0 + np.arange(h.shape[0]) * cell)
write(TO, h - map_coordinates(CUT, [i - LZ, j - LX], order=1, mode="nearest"), x0, z0, cell, 0.02, 3)
print("gullies on", round(float((CUT > 0.2).mean()), 3))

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
    # what the water washed: dark red where it cuts, pale sand on the bed
    if part != "_wide":
        at = [z - LZ, x - LX]
        bed = map_coordinates(near_run, at, order=1, mode="nearest")[..., None]
        cut = map_coordinates(flank, at, order=1, mode="nearest")[..., None]
        tone = (light / 135).clip(0.7, 1.2) * (1 + 0.10 * cloud(n, m, 2.0, 8)[..., None])
        out += (np.array([98, 60, 48]) * tone - out) * cut * 0.80 * (0.4 + 0.6 * bare)
        out += (np.array([166, 118, 94]) * tone - out) * ramp(0.30, 0.85, bed) * 0.85 * (0.3 + 0.7 * bare)
        # spots and crumbs, so that no two metres are of one brown
        spots = 0.10 * cloud(n, m, 5.5, 9) + 0.08 * cloud(n, m, 1.6, 10) + 0.06 * np.random.default_rng(11).normal(size=(n, n)).clip(-1.5, 1.5)
        out *= 1 + spots[..., None] * bare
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
