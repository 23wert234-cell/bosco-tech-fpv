#!/usr/bin/env python3
"""Ground, colour and trees of the quarry (data/places/Quarry_look*) from the
open data of swisstopo. Licence and sources: docs/LOOK.md.

Usage: python3 -I tools/look_data.py <downloads> <repository>/data/places
Needs numpy, scipy, tifffile, imagecodecs, laspy, lazrs and pillow.
<downloads> holds, of the tiles 2560..2562 x 1136/1137:
  swissalti3d_2021_<tile>_0.5_2056_5728.tif, swissimage-dop10_2023_<tile>_2_2056.tif
and of 2561-1137 swissimage-dop10_2023_..._0.1_2056.tif and
swisssurface3d_2024_..._2056_5728.copc.laz

and the two tiles N46 E006 and E007 of the Copernicus GLO-30 surface model
for the mountains around it.

x points east, z south, y up; 0, 0 is E 2561618 N 1137472, y 0 is 378 m.
"""
import json
import struct
import sys
from pathlib import Path

import laspy
import numpy as np
import tifffile
from PIL import Image
from scipy.interpolate import LinearNDInterpolator
from scipy.ndimage import distance_transform_edt, gaussian_filter, map_coordinates, maximum_filter, median_filter, minimum_filter

SRC, OUT = Path(sys.argv[1]), Path(sys.argv[2])
E0, N0, Y0 = 2561618.0, 1137472.0, 378.0
# the ground in detail: its low corner, cells of 0.5 m
X1, Z1, N = -128.0, -128.0, 512
rng = np.random.default_rng(7)


def write_hgt(name, h, x0, z0, cell, step):
    base = float(np.floor(h.min()))
    q = np.round((h - base) / step).astype(np.int64)
    p = np.zeros((q.shape[0] + 1, q.shape[1] + 1), np.int64)
    p[1:, 1:] = q
    d = (q - (p[1:, :-1] + p[:-1, 1:] - p[:-1, :-1])).ravel()
    zz = np.where(d < 0, -2 * d - 1, 2 * d).tolist()
    out = bytearray(b"PLH1" + struct.pack("<HHfffff", h.shape[1], h.shape[0], x0, z0, cell, base, step))

    def var(v):
        while v > 127:
            out.append(v & 127 | 128)
            v >>= 7
        out.append(v)

    i = 0
    while i < len(zz):
        var(zz[i])
        if zz[i] == 0:
            j = i + 1
            while j < len(zz) and zz[j] == 0:
                j += 1
            var(j - i - 1)
            i = j
        else:
            i += 1
    (OUT / name).write_bytes(out)
    print(name, h.shape, f"{h.min():.1f}..{h.max():.1f} m, {len(out) / 1000:.0f} kB")


# ---- wide ground, 4 m
top = {}
for e in (2560, 2561, 2562):
    for n in (1136, 1137):
        t = tifffile.imread(SRC / f"swissalti3d_2021_{e}-{n}_0.5_2056_5728.tif").astype(float)
        top[e, n] = t.reshape(500, 4, 500, 4).mean((1, 3))
alti = np.vstack([np.hstack([top[e, n] for e in (2560, 2561, 2562)]) for n in (1137, 1136)])
ax0, az0 = 2560000 - E0 + 1.0, -(1138000 - N0) + 1.0
at_alti = lambda x, z: map_coordinates(alti, [(z - az0) / 2, (x - ax0) / 2], order=1, mode="nearest") - Y0

# ---- the laser points
las = laspy.read(SRC / "swisssurface3d_2024_2561-1137_2056_5728.copc.laz")
px, pz, py, pc = np.asarray(las.x) - E0, -(np.asarray(las.y) - N0), np.asarray(las.z) - Y0, np.asarray(las.classification)
near = (px > X1 - 3) & (px < X1 + 259) & (pz > Z1 - 3) & (pz < Z1 + 259)
g = near & (pc == 2)
i = np.floor((px[g] - X1 + 3) / 0.25).astype(int) * 4096 + np.floor((pz[g] - Z1 + 3) / 0.25).astype(int)
_, first = np.unique(i, return_index=True)
f = LinearNDInterpolator(np.c_[px[g], pz[g]][first], py[g][first])
xx, zz = np.meshgrid(X1 + np.arange(N + 1) * 0.5, Z1 + np.arange(N + 1) * 0.5)
h = f(xx, zz)
h = np.where(np.isnan(h), at_alti(xx, zz), h)
# single points off the ground
h = np.where(abs(h - median_filter(h, 5)) > 0.5, median_filter(h, 5), h)
# its rim goes over into the wide one
rim = np.minimum.reduce([xx - X1, X1 + 256 - xx, zz - Z1, Z1 + 256 - zz])
k = np.clip(rim / 10.0, 0, 1)
h = h * k + at_alti(xx, zz) * (1 - k)
write_hgt("Quarry_look.hgt", h, X1, Z1, 0.5, 0.02)
wx, wz = np.meshgrid(-1280.0 + np.arange(321) * 8, -528.0 + np.arange(251) * 8)
write_hgt("Quarry_look_wide.hgt", at_alti(wx, wz), -1280.0, -528.0, 8.0, 0.1)
# the mountains, 120 m; degrees from metres by the formula of swisstopo
fx, fz = np.meshgrid(-14400.0 + np.arange(241) * 120, -14400.0 + np.arange(241) * 120)
a, b = (fx + E0 - 2600000) / 1e6, (N0 - fz - 1200000) / 1e6
lon = (2.6779094 + 4.728982 * a + 0.791484 * a * b + 0.1306 * a * b * b - 0.0436 * a**3) * 100 / 36
lat = (16.9023892 + 3.238272 * b - 0.270978 * a * a - 0.002528 * b * b - 0.0447 * a * a * b - 0.0140 * b**3) * 100 / 36
glo = np.hstack([tifffile.imread(next(SRC.parent.glob(f"glo30/*N46_00_E{e}*.tif"))) for e in ("006", "007")]).astype(float)
glo = gaussian_filter(glo, 1.2)
far = map_coordinates(glo, [(47 - lat) * 3600, (lon - 6) * 3600], order=1, mode="nearest") - Y0
write_hgt("Quarry_look_far.hgt", far, -14400.0, -14400.0, 120.0, 1.0)

# ---- colour
SUN = np.array([0.18, -0.43])  # how far a shadow falls for a metre of height


def smooth_fill(im, bad, sig):
    """Pictures without the marked dots: filled from around them."""
    out, left = np.where(bad[..., None], 0, im).astype(float), (~bad).astype(float)
    for s in sig:
        w = gaussian_filter(left, s)
        c = np.stack([gaussian_filter(out[..., k] * left, s) for k in range(3)], -1) / np.maximum(w, 1e-4)[..., None]
        take = (left < 0.5) & (w > 0.03)
        out[take], left[take] = c[take], 1.0
    return out


img = tifffile.imread(SRC / "swissimage-dop10_2023_2561-1137_0.1_2056.tif")[..., :3]
c0 = round((X1 + E0 - 2561000) * 10)
r0 = round((1138000 - (N0 - Z1)) * 10)
cut = img[r0:r0 + 2560, c0:c0 + 2560].astype(float)
S = 1024
u = (np.arange(S) + 0.5) * 2.5 - 0.5
cut = np.stack([gaussian_filter(cut[..., k], 1.0) for k in range(3)], -1)
near_px = np.stack([map_coordinates(cut[..., k], np.meshgrid(u, u, indexing="ij"), order=1, mode="nearest") for k in range(3)], -1)
# height of what stands there, on the same dots
hi = near & np.isin(pc, (1, 3, 6, 26))
ix, iz = ((px[hi] - X1) * 4).astype(int), ((pz[hi] - Z1) * 4).astype(int)
ok = (ix >= 0) & (iz >= 0) & (ix < S) & (iz < S)
gx, gz = np.meshgrid(X1 + (np.arange(S) + 0.5) / 4, Z1 + (np.arange(S) + 0.5) / 4)
gh = map_coordinates(h, [(gz - Z1) * 2, (gx - X1) * 2], order=1)
over, veg = np.zeros((S, S)), np.zeros((S, S))
hh = py[hi][ok] - gh[iz[ok], ix[ok]]
built = pc[hi][ok] != 3
np.maximum.at(over, (iz[ok][built], ix[ok][built]), hh[built])
np.maximum.at(veg, (iz[ok][~built], ix[ok][~built]), hh[~built])
stands = maximum_filter(over, 3) > 0.35
tall = np.maximum(maximum_filter(over, 3), maximum_filter(veg, 3))
shade = np.zeros((S, S), bool)
for s in np.arange(0.5, 48.0, 0.5):
    dx, dz = SUN * s * 4
    lit = np.roll(np.roll(tall, round(dz), 0), round(dx), 1)
    gl = np.roll(np.roll(gh, round(dz), 0), round(dx), 1)
    shade |= lit + gl - gh > s + 0.3
luma = near_px.mean(-1)
dark = luma < 0.72 * gaussian_filter(luma, 14)
bad = maximum_filter(stands | (shade & dark), 5)
fill = smooth_fill(near_px, bad, (3, 8, 20, 50))
# only large differences count: stones come from the materials
fill = np.stack([gaussian_filter(fill[..., k], 1.6) for k in range(3)], -1)
Image.fromarray(np.clip(fill, 0, 255).astype(np.uint8)).save(OUT / "Quarry_look.jpg", quality=80, subsampling=2, optimize=True)
two = np.vstack([np.hstack([tifffile.imread(SRC / f"swissimage-dop10_2023_{e}-{n}_2_2056.tif")[..., :3] for e in (2560, 2561, 2562)]) for n in (1137, 1136)])
# 2048 m around the middle, 2 m to the dot
cx, cz = np.meshgrid((np.arange(1024) + 0.5) * 2 - 1024, (np.arange(1024) + 0.5) * 2 - 528)
wide = np.stack([map_coordinates(two[..., k].astype(float), [(cz - az0) / 2, (cx - ax0) / 2], order=1, mode="nearest") for k in range(3)], -1)
Image.fromarray(np.clip(wide, 0, 255).astype(np.uint8)).save(OUT / "Quarry_look_wide.jpg", quality=80, subsampling=2, optimize=True)

# ---- trees: tops of the leaves above the ground, in the whole tile
v = pc == 3
lo = (2561000 - E0, N0 - 1138000)
C = 1000
ix, iz = np.clip((px[v] - lo[0]).astype(int), 0, C - 1), np.clip((pz[v] - lo[1]).astype(int), 0, C - 1)
can = np.zeros((C, C))
np.maximum.at(can, (iz, ix), py[v] - at_alti(px[v], pz[v]))
can = np.clip(can, 0, 32)
sm = gaussian_filter(can, 1.0)
trees, taken = [], {}
for size, floor in ((7, 9.0), (5, 4.5), (3, 1.6)):
    peak = (sm == maximum_filter(sm, size)) & (can > floor)
    for z, x in zip(*np.nonzero(peak)):
        H = float(can[max(z - 1, 0):z + 2, max(x - 1, 0):x + 2].max())
        X, Z = lo[0] + x + 0.5, lo[1] + z + 0.5
        r = 0.2 * H + 0.7
        a, b = int(X // 4), int(Z // 4)
        if all((X - u) ** 2 + (Z - v) ** 2 > r * r for i in range(a - 2, a + 3) for j in range(b - 2, b + 3) for u, v in taken.get((i, j), ())):
            taken.setdefault((a, b), []).append((X, Z))
            trees.append((round(X, 1), round(Z, 1), round(H, 1)))
print(len(trees), "trees")
(OUT / "Quarry_look.json").write_text(json.dumps({"trees": [w for t in trees for w in t]}, separators=(",", ":")))
Image.fromarray((np.dstack([bad * 255, shade * 255, np.clip(veg * 10, 0, 255)])).astype(np.uint8)).save("/tmp/opencode/qv/mask.png")
hs = np.gradient(h)
Image.fromarray(np.clip(128 + 60 * (hs[1] + hs[0]) * 2, 0, 255).astype(np.uint8)).save("/tmp/opencode/qv/shade.png")
