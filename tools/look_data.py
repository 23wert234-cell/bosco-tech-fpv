#!/usr/bin/env python3
"""Ground, colour, trees and houses of the quarry (data/places/Quarry_look*) from the
open data of swisstopo. Licence and sources: docs/LOOK.md.

Usage: python3 -I tools/look_data.py <downloads> <repository>/data/places
Needs numpy, scipy, tifffile, imagecodecs, laspy, lazrs, pyogrio and pillow.
<downloads> holds, of the tiles 2560..2562 x 1136/1137:
  swissalti3d_2021_<tile>_0.5_2056_5728.tif, swissimage-dop10_2023_<tile>_2_2056.tif
(of x 1138 both with dots of 2 m),
and of 2561-1137 swissimage-dop10_2023_..._0.1_2056.tif and
swisssurface3d_2024_..._2056_5728.copc.laz

and the two tiles N46 E006 and E007 of the Copernicus GLO-30 surface model
for the mountains around it.

x points east, z south, y up; 0, 0 is E 2561618 N 1137472, y 0 is 378 m.
"""
import io
import json
import struct
import sys
from pathlib import Path

import laspy
import numpy as np
import tifffile
from PIL import Image
from scipy.interpolate import LinearNDInterpolator
from scipy.ndimage import gaussian_filter, map_coordinates, maximum_filter, median_filter, minimum_filter

SRC, OUT = Path(sys.argv[1]), Path(sys.argv[2])
E0, N0, Y0 = 2561618.0, 1137472.0, 378.0
# the ground in detail: its low corner, cells of 0.5 m
X1, Z1, N = -128.0, -128.0, 512
rng = np.random.default_rng(7)


def write_hgt(name, h, x0, z0, cell, step, coarse=1):
    """A height map as a grey picture: differences to the plane through three
    neighbours, below them their upper bytes (nearly all nothing)."""
    base = float(np.floor(h.min()))
    q = np.round((h - base) / step).astype(np.int64)
    # steep ground needs no hundredths
    if coarse > 1:
        gy, gx = np.gradient(h)
        q = np.where(np.hypot(gx, gy) > 0.35, (q + coarse // 2) // coarse * coarse, q)
    p = np.zeros((q.shape[0] + 1, q.shape[1] + 1), np.int64)
    p[1:, 1:] = q
    d = q - (p[1:, :-1] + p[:-1, 1:] - p[:-1, :-1])
    zz = np.where(d < 0, -2 * d - 1, 2 * d)
    assert zz.max() < 65536
    f = io.BytesIO()
    Image.fromarray(np.vstack([zz & 255, zz >> 8]).astype(np.uint8)).save(f, "PNG", optimize=True)
    out = b"PLH2" + struct.pack("<HHfffff", h.shape[1], h.shape[0], x0, z0, cell, base, step) + f.getvalue()
    (OUT / name).write_bytes(out)
    print(name, h.shape, f"{h.min():.1f}..{h.max():.1f} m, {len(out) / 1000:.0f} kB")


# ---- wide ground, 4 m
top = {}
for e in (2560, 2561, 2562):
    for n in (1136, 1137):
        t = tifffile.imread(SRC / f"swissalti3d_2021_{e}-{n}_0.5_2056_5728.tif").astype(float)
        top[e, n] = t.reshape(500, 4, 500, 4).mean((1, 3))
    top[e, 1138] = tifffile.imread(SRC / f"swissalti3d_2021_{e}-1138_2_2056_5728.tif").astype(float)
alti = np.vstack([np.hstack([top[e, n] for e in (2560, 2561, 2562)]) for n in (1138, 1137, 1136)])
ax0, az0 = 2560000 - E0 + 1.0, -(1139000 - N0) + 1.0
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
wx, wz = np.meshgrid(-1280.0 + np.arange(321) * 8, -1280.0 + np.arange(321) * 8)
write_hgt("Quarry_look_wide.hgt", at_alti(wx, wz), -1280.0, -1280.0, 8.0, 0.1)
# the whole map, 1 m
one = {}
for e in (2560, 2561, 2562):
    for n in (1136, 1137):
        t = tifffile.imread(SRC / f"swissalti3d_2021_{e}-{n}_0.5_2056_5728.tif").astype(float)
        one[e, n] = t.reshape(1000, 2, 1000, 2).mean((1, 3))
alti1 = np.vstack([np.hstack([one[e, n] for e in (2560, 2561, 2562)]) for n in (1137, 1136)])
lx, lz = np.meshgrid(-512.0 + np.arange(1025), -512.0 + np.arange(1025))
land = map_coordinates(alti1, [lz - az0 - 999.5, lx - ax0 + 0.5], order=1, mode="nearest") - Y0
# single points off the ground
m = median_filter(land, 5)
land = np.where(abs(land - m) > 2.5, m, land)
# what is level is even: the survey's grain would show in the light
gy, gx = np.gradient(gaussian_filter(land, 2.0))
k = np.clip((np.hypot(gx, gy) - 0.05) / 0.12, 0, 1)
land = land * k + gaussian_filter(land, 1.6) * (1 - k)
# (the survey's grain on steep ground costs much and shows little)
land = land * (1 - k) + gaussian_filter(land, 0.8) * k
write_hgt("Quarry_look_land.hgt", land, -512.0, -512.0, 1.0, 0.03, 6)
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


def even(im, dots, where):
    """Dark spots of the bare yard, left by shadows and damp, are lifted."""
    lum = im.mean(-1)
    bare = (1 - np.clip((im[..., 1] - im[..., [0, 2]].mean(-1) - 3) / 8, 0, 1)) * where
    soft = gaussian_filter(lum, 1.5 * dots)
    around = gaussian_filter(lum * (bare + 1e-3), 22 * dots) / gaussian_filter(bare + 1e-3, 22 * dots)
    up = np.clip(np.minimum(around, 122) / np.maximum(soft, 20), 1, 2.2) ** 0.8
    return im * gaussian_filter(1 + (up - 1) * bare, dots)[..., None]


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
# (no greener than the grass that grows there)
over_green = np.maximum(fill[..., 1] - fill[..., [0, 2]].mean(-1) - 20, 0)
fill = fill - over_green[..., None] * np.array([0.0, 0.7, 0.0])
fill = even(fill, 4, np.clip((60 - gx) / 20, 0, 1))
Image.fromarray(np.clip(fill, 0, 255).astype(np.uint8)).save(OUT / "Quarry_look.jpg", quality=80, subsampling=2, optimize=True)
# the whole map: a dot for every metre
L = 2048
lp = np.stack([gaussian_filter(img[..., k].astype(np.float32), 2.0)[2::5, 2::5] for k in range(3)], -1)
two = np.vstack([np.hstack([tifffile.imread(SRC / f"swissimage-dop10_2023_{e}-{n}_2_2056.tif")[..., :3] for e in (2560, 2561, 2562)]) for n in (1138, 1137, 1136)])
gx, gz = np.meshgrid((np.arange(L) + 0.5) / 2 - 512, (np.arange(L) + 0.5) / 2 - 512)
col = np.stack([map_coordinates(two[..., k].astype(np.float32), [(gz - az0) / 2, (gx - ax0) / 2], order=1, mode="nearest") for k in range(3)], -1)
ox, oz = round((2561000 - E0 + 512) * 2), round((N0 - 1138000 + 512) * 2)
r1, c1 = min(L, oz + 2000), min(L, ox + 2000)
col[max(oz, 0):r1, max(ox, 0):c1] = lp[max(-oz, 0):r1 - oz, max(-ox, 0):c1 - ox]
seen = np.zeros((L, L), bool)
seen[max(oz, 0):r1, max(ox, 0):c1] = True
gh = map_coordinates(land, [gz + 512, gx + 512], order=1, mode="nearest")
# what stands there, and the shadow of it and of the mountain
hi = np.isin(pc, (1, 3, 6, 17, 26, 27))
ix, iz = np.floor((px[hi] + 512) * 2).astype(int), np.floor((pz[hi] + 512) * 2).astype(int)
ok = (ix >= 0) & (iz >= 0) & (ix < L) & (iz < L)
hh, wood = py[hi][ok] - gh[iz[ok], ix[ok]], pc[hi][ok] == 3
over, veg = np.zeros((L, L)), np.zeros((L, L))
hh = np.minimum(hh, 40)
np.maximum.at(over, (iz[ok][~wood], ix[ok][~wood]), hh[~wood])
np.maximum.at(veg, (iz[ok][wood], ix[ok][wood]), hh[wood])
over, veg = maximum_filter(over, 3), maximum_filter(veg, 3)
stands = over > 0.35
tall = np.maximum(over, veg)
cast, hill = np.zeros((L, L), bool), np.zeros((L, L), bool)

def moved(a, d):
    """Pushed by so many dots; what comes in from outside is far below."""
    dx, dz = round(d[0]), round(d[1])
    b = np.full_like(a, -1e4)
    b[max(dz, 0):L + min(dz, 0), max(dx, 0):L + min(dx, 0)] = a[max(-dz, 0):L + min(-dz, 0), max(-dx, 0):L + min(-dx, 0)]
    return b


# (the hill was flown over at another hour)
HILL = np.array([-0.28, -0.62])
for s in np.concatenate([np.arange(0.5, 40, 1.0), np.arange(40, 260, 3.0)]):
    if s < 40:
        cast |= moved(tall + gh, SUN * s * 2) - gh > s + 0.4
    hill |= moved(gh, HILL * s * 2) - gh > s + 0.6
# the mountain's own shadow is taken off: less light, and bluer
S3 = np.array([-HILL[0], 1.0, -HILL[1]]) / np.linalg.norm([HILL[0], 1.0, HILL[1]])
sh = gaussian_filter(gh, 2.0)
gy, gx2 = np.gradient(sh, 0.5)
nrm = np.sqrt(gx2 ** 2 + gy ** 2 + 1)
dim = gaussian_filter(hill.astype(float), 1.5)
ndl = np.clip((-gx2 * S3[0] + S3[1] - gy * S3[2]) / nrm, 0, 1) * (1 - dim)
sky = np.array([0.13, 0.17, 0.23])
light = sky + 0.95 * ndl[..., None]
col = 255 * np.sqrt(np.clip((col / 255) ** 2 * np.minimum((sky + 0.95 * S3[1]) / light, 1.5 + 1.7 * dim[..., None]), 0, 1))
grey = col.mean(-1, keepdims=True)
col = grey + (col - grey) * (1 - 0.35 * np.clip(1 - ndl[..., None] * 3, 0, 1))
# what is left of it on the hill
lum = col.mean(-1)
tree = gaussian_filter((col[..., 1] - col[..., [0, 2]].mean(-1) > 9).astype(float), 6)
goal = 114 * (1 - tree) + 78 * tree
up = np.clip(goal / np.maximum(gaussian_filter(lum, 9), 8), 1, 2.6) ** 0.8
up = 1 + (up - 1) * np.clip((gx + 40) / 40, 0, 1)
col = np.clip(col * gaussian_filter(up, 4)[..., None], 0, 235)
# rock is grey, and no meadow greener than the grass that grows on it
lum = col.mean(-1, keepdims=True)
rock = (np.clip((gx + 20) / 40, 0, 1) * (1 - np.clip((col[..., 1] - col[..., [0, 2]].mean(-1) - 3) / 8, 0, 1)))[..., None]
col = col * (1 - 0.6 * rock) + lum * np.array([0.80, 0.79, 0.77]) * 0.6 * rock
over_green = np.maximum(col[..., 1] - col[..., [0, 2]].mean(-1) - 16, 0)
col = col - over_green[..., None] * np.array([0.3, 0.9, 0.3])
# no glare on the pale rock, no blue left in the shade
lum = col.mean(-1, keepdims=True)
hillside = np.clip((gx - 20) / 60, 0, 1)[..., None]
soft = gaussian_filter(lum[..., 0], 5)[..., None]
col = col * (1 + (np.where(soft > 128, (128 + (soft - 128) * 0.25) / np.maximum(soft, 1), 1) - 1) * hillside)
blue = np.maximum(col[..., 2] - col[..., 0], 0)[..., None] * np.clip((gx + 220) / 40, 0, 1)[..., None]
col = col + blue * np.array([0.6, 0.1, -0.4])
# car parks and streets: asphalt, not concrete
flat = np.clip((-205 - gx) / 10, 0, 1) * (1 - np.clip((abs(col[..., 0] - col[..., 2]) - 10) / 14, 0, 1)) * (1 - np.clip((col[..., 1] - col[..., [0, 2]].mean(-1) - 3) / 6, 0, 1))
col = col * (1 - 0.36 * gaussian_filter(flat, 2))[..., None]
dark = col.mean(-1) < 0.72 * gaussian_filter(col.mean(-1), 24)
forest = gaussian_filter((veg > 3).astype(float), 6) > 0.6
bad = maximum_filter((stands | ((veg > 1.0) & (gx < 60)) | (cast & dark)) & ~forest & seen, 5)
col = smooth_fill(col, bad, (3, 8, 20, 50))
col = np.stack([gaussian_filter(col[..., k], 1.2).reshape(L // 2, 2, L // 2, 2).mean((1, 3)) for k in range(3)], -1)
gx, gz = np.meshgrid(np.arange(L // 2) + 0.5 - 512, np.arange(L // 2) + 0.5 - 512)
col = even(col, 1, np.clip((60 - gx) / 20, 0, 1) * np.clip((gx + 225) / 20, 0, 1))
Image.fromarray(np.clip(col, 0, 255).astype(np.uint8)).save(OUT / "Quarry_look_land.jpg", quality=78, subsampling=2, optimize=True)
# 2560 m around the middle
cx, cz = np.meshgrid((np.arange(768) + 0.5) / 0.3 - 1280, (np.arange(768) + 0.5) / 0.3 - 1280)
wide = np.stack([map_coordinates(gaussian_filter(two[..., k].astype(float), 0.6), [(cz - az0) / 2, (cx - ax0) / 2], order=1, mode="nearest") for k in range(3)], -1)
Image.fromarray(np.clip(wide, 0, 255).astype(np.uint8)).save(OUT / "Quarry_look_wide.jpg", quality=72, subsampling=2, optimize=True)

# ---- trees: tops of the leaves above the ground
v = pc == 3
C = 1100
lo = (-550.0, -550.0)
ix, iz = np.floor(px[v] - lo[0]).astype(int), np.floor(pz[v] - lo[1]).astype(int)
ok = (ix >= 0) & (iz >= 0) & (ix < C) & (iz < C)
can = np.zeros((C, C))
at_1 = map_coordinates(alti1, [pz[v][ok] - az0 - 999.5, px[v][ok] - ax0 + 0.5], order=1, mode="nearest") - Y0
np.maximum.at(can, (iz[ok], ix[ok]), py[v][ok] - at_1)
# beyond the measured square: crowns as the picture shows them
gx, gz = np.meshgrid(np.arange(C) + lo[0] + 0.5, np.arange(C) + lo[1] + 0.5)
far = np.stack([map_coordinates(two[..., k].astype(float), [(gz - az0) / 2, (gx - ax0) / 2], order=1, mode="nearest") for k in range(3)], -1)
green = far[..., 1] - far[..., [0, 2]].mean(-1)
lum = far.mean(-1)
wood = (gaussian_filter(green, 3) > 4) & (gaussian_filter(lum, 3) < 95)
grain = gaussian_filter(rng.normal(size=(C, C)), 1.3) * 3.7
guess = np.where(wood, np.clip(13 + 0.10 * (lum - gaussian_filter(lum, 6)) + 3.0 * grain, 6, 26), 0)
outside = (gx > 381) | (gz > 471)
can = np.clip(np.where(outside, guess, can), 0, 32)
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
            trees.append((int(X * 2) + 1200, int(Z * 2) + 1200, min(255, round(H * 6))))
# in rows of the map, so neighbours are alike
trees.sort(key=lambda t: (t[1] // 32, t[0]))
print(len(trees), "trees")

# ---- houses: their real roofs, in triangles
import pyogrio.raw


def rings(w):
    def rd(o):
        le = "<" if w[o] == 1 else ">"
        t = struct.unpack_from(le + "I", w, o + 1)[0]
        d, t, o = 3 if t >= 1000 else 2, (t & 0x7FFFFFFF) % 1000, o + 5
        n = struct.unpack_from(le + "I", w, o)[0]
        o += 4
        out = []
        for _ in range(n):
            if t in (3, 17):
                k = struct.unpack_from(le + "I", w, o)[0]
                out.append(np.frombuffer(w, le + "f8", k * d, o + 4).reshape(k, d))
                o += 4 + 8 * k * d
            else:
                q, o = rd(o)
                out += q
        return out, o
    return rd(0)[0]


_, _, shapes, (use,) = pyogrio.raw.read(SRC / "gdb/swissBUILDINGS3D_3-0_1264-41.gdb", layer=3, columns=["OBJEKTART"])
houses, away = [], []
for w, art in zip(shapes, use):
    tri = [np.c_[r[:3, 0] - E0, r[:3, 2] - Y0, N0 - r[:3, 1]] for r in rings(w) if len(r) == 4]
    if not tri:
        continue
    p = np.vstack(tri)
    mid = p.mean(0)
    area = sum(abs(np.cross(t[1] - t[0], t[2] - t[0])[1]) / 2 for t in tri)
    if area < 14:
        continue
    box = [p[:, 0].min(), p[:, 0].max(), p[:, 2].min(), p[:, 2].max()]
    s = [int(v) for v in (np.array([box[0] - ax0, box[1] - ax0, box[2] - az0, box[3] - az0]) / 2)]
    if box[1] < 510 and box[3] < 510 and box[0] > -512 and box[2] > -512:
        q = np.round(p * [5, 10, 5]).astype(int)
        pts, idx = np.unique(q, axis=0, return_inverse=True)
        idx = [t for t in idx.reshape(-1, 3).tolist() if len(set(t)) == 3]
        # its colour from above
        M = np.zeros((s[3] - s[2] + 2, s[1] - s[0] + 2), np.uint8)
        im = Image.fromarray(M)
        from PIL import ImageDraw
        for t in tri:
            ImageDraw.Draw(im).polygon([((x - ax0) / 2 - s[0], (z - az0) / 2 - s[2]) for x, _, z in t], fill=1)
        c = two[s[2]:s[2] + M.shape[0], s[0]:s[0] + M.shape[1]][np.asarray(im) > 0].astype(float)
        if len(c) == 0:
            c = np.array([[150.0, 150, 150]])
        blue = float(((c[:, 2] > c[:, 0] + 8) & (c.mean(-1) < 125)).mean())
        houses.append({"p": pts.ravel().tolist(), "t": sum(idx, []), "c": np.median(c, 0).astype(int).tolist(), "sun": round(blue, 2), "open": int(art in ("Offenes Gebaeude", "Flugdach")), "tank": int(art == "Lagertank")})
    elif max(abs(mid[0]), abs(mid[2])) < 1100 and area > 40:
        # further off: a box along its longest side
        q = p[:, [0, 2]]
        best = None
        for a in np.arange(0, 90, 3):
            r = np.radians(a)
            u = q @ np.array([[np.cos(r), -np.sin(r)], [np.sin(r), np.cos(r)]])
            e = np.ptp(u, 0)
            if best is None or e[0] * e[1] < best[0]:
                m = (u.min(0) + u.max(0)) / 2 @ np.array([[np.cos(r), np.sin(r)], [-np.sin(r), np.cos(r)]])
                best = (e[0] * e[1], a, m, e)
        c = two[int((mid[2] - az0) / 2), int((mid[0] - ax0) / 2)]
        away.append([round(v) for v in (*best[2], *best[3], best[1])] + [round(float(p[:, 1].max()))] + c.tolist())
print(len(houses), "houses,", len(away), "further off")
(OUT / "Quarry_look.json").write_text(json.dumps({"trees": [w for t in trees for w in t], "houses": houses, "away": sum(away, [])}, separators=(",", ":")))
