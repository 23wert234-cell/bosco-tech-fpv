#!/usr/bin/env python3
"""Cones of limestone, higher and steeper than they were surveyed: what rises
over the floor of the valley is drawn out upwards. The floor stays as it is,
and so does the land far away. One hill can be left alone.

Usage: python3 -I tools/look_cones.py <folder with what look_land.py wrote> <name> <to folder> <times> [x z radius]
"""
import io
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, map_coordinates, minimum_filter

SRC, NAME, OUT, TIMES = Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3]), float(sys.argv[4])
KEEP = [float(v) for v in sys.argv[5:8]]


def relief(name):
    b = (SRC / f"{name}.hgt").read_bytes()
    assert b[:4] == b"PLH2"
    w, d, x0, z0, cell, base, step = struct.unpack("<HHfffff", b[4:28])
    a = np.asarray(Image.open(io.BytesIO(b[28:]))).astype(np.int64)
    zz = a[:d] | a[d:] << 8
    q = np.where(zz & 1, -(zz + 1) // 2, zz // 2).cumsum(0).cumsum(1)
    return q * step + base, x0, z0, cell, step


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
    print(name, f"{h.min():.1f}..{h.max():.1f} m, {len(f.getvalue()) // 1024} kB")


wide, wx, wz, wc, ws = relief(f"{NAME}_wide")
r = int(150 / wc) * 2 + 1
floor = gaussian_filter(minimum_filter(gaussian_filter(wide, 1.0), r), 90 / wc)


def smooth(a, b, v):
    t = np.clip((v - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


for name, coarse in ((NAME, 4), (f"{NAME}_land", 4), (f"{NAME}_wide", 1)):
    h, x0, z0, cell, step = relief(name)
    z, x = np.mgrid[0:h.shape[0], 0:h.shape[1]] * cell
    x, z = x + x0, z + z0
    low = map_coordinates(floor, [(z - wz) / wc, (x - wx) / wc], order=1, mode="nearest")
    times = 1 + (TIMES - 1) * smooth(1240, 1000, np.maximum(abs(x), abs(z)))
    if KEEP:
        times = 1 + (times - 1) * smooth(KEEP[2], KEEP[2] * 1.4, np.hypot(x - KEEP[0], z - KEEP[1]))
    # (nothing up to 3.5 m, all of it from 9 m on)
    up = h - low
    over = np.maximum(up - 3.5, 0)
    write(name, h + (times - 1) * over * smooth(0, 5.5, over), x0, z0, cell, step, coarse)
