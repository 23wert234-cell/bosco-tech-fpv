#!/usr/bin/env python3
"""Packs scanned materials for src/light.rs into assets/scan/.

usage: scan_pack.py <folder with NAME_d.jpg and NAME_n.jpg> <out folder>

Every picture is 1024 dots square and tiles. Red is the brightness as a share
of its surroundings (128 = as bright), green and blue the slope of the surface
(OpenGL normal x and y). The colour comes from the game, so measured colours
stay. All sources: polyhaven.com, licence CC0 1.0.
"""
import os
import sys

import numpy as np
from PIL import Image

# name, width of the picture in metres (as published), share of its own large
# blotches that stays, contrast
SCANS = [
    ("asphalt_04", 4.04, 0.35, 1.0),
    ("concrete_floor_02", 2.0, 0.15, 0.55),
    ("painted_plaster_wall", 2.0, 0.6, 1.0),
    ("red_brick_03", 1.0, 0.5, 1.0),
    ("leafy_grass", 2.0, 0.3, 0.9),
    ("forrest_ground_01", 2.0, 0.3, 0.9),
    ("gravel_ground_01", 3.0, 0.3, 1.0),
    ("rock_face_03", 2.7, 0.4, 1.0),
    ("coast_sand_01", 15.0, 0.3, 1.0),
    ("weathered_brown_planks", 1.8, 0.5, 1.0),
    ("corrugated_iron_02", 2.7, 0.5, 1.0),
    ("clay_roof_tiles_02", 2.5, 0.6, 0.9),
    ("bark_brown_02", 1.0, 0.3, 1.0),
]


def soft(a, s):
    """blur that wraps around, for the picture tiles"""
    n = a.shape[0]
    f = np.fft.fftfreq(n)
    g = np.exp(-2 * (np.pi * s) ** 2 * (f[:, None] ** 2 + f[None, :] ** 2))
    return np.real(np.fft.ifft2(np.fft.fft2(a) * g))


def main():
    src, out = sys.argv[1:3]
    os.makedirs(out, exist_ok=True)
    total = 0
    for name, _, keep, k in SCANS:
        d = np.asarray(Image.open(f"{src}/{name}_d.jpg").convert("RGB").resize((1024, 1024), Image.LANCZOS), np.float32) / 255
        n = np.asarray(Image.open(f"{src}/{name}_n.jpg").convert("RGB").resize((1024, 1024), Image.LANCZOS), np.float32) / 255
        y = (d ** 2.2) @ np.array([0.21, 0.72, 0.07], np.float32)
        wide = soft(y, 90)
        r = y / (wide * (1 - keep) + y.mean() * keep)
        r = 1 + (r / r.mean() - 1) * k
        # a picture that leans as a whole would be dark wherever it lies
        s = n[..., :2] - n[..., :2].mean((0, 1))
        s *= min(1.0, 0.165 / np.hypot(s[..., 0], s[..., 1]).mean()) if name in ("gravel_ground_01", "forrest_ground_01") else 1.0
        px = np.stack([np.clip(r * 0.5, 0, 1), np.clip(0.5 + s[..., 0], 0, 1), np.clip(0.5 + s[..., 1], 0, 1)], -1)
        p = f"{out}/{name}.jpg"
        Image.fromarray((px * 255 + 0.5).astype(np.uint8)).save(p, quality=72, subsampling=0, optimize=True)
        total += os.path.getsize(p)
        print(name, os.path.getsize(p) // 1024, "KB, contrast %.2f, over %.3f" % (r.std(), (r > 2).mean()))
    print("all", total // 1024, "KB")


main()
