#!/usr/bin/env python3
"""Ground, colour and trees of a map of the modern look out of survey data
(what tools/look_fetch.py or tools/look_fetch_fr.py fetched). Licences and sources: docs/LOOK.md.

Usage: python3 -I tools/look_land.py <folder of look_fetch.py> <repository>/data/places <name> <height that becomes 0> [lake=<x>,<z>,<deep> ...] [sea=<x>,<z>,<deep>] [trees=<n>] [bare=1]
Writes <name>{,_land,_wide,_far}.hgt, <name>{,_land,_wide}.jpg and <name>.json.
x points east, z south, y up. A lake is the level water around x, z; its bed is
made up, as no survey from the air sees it. The sea is the same at height 0 and
reaches to the horizon. `bare`: a desert, where every dark spot in the picture is
the shadow of a rock.
"""
import io
import json
import struct
import sys
from pathlib import Path

import numpy as np
import tifffile
from PIL import Image
from scipy.ndimage import distance_transform_edt, gaussian_filter, label, map_coordinates, maximum_filter, median_filter

SRC, OUT, NAME, Y0 = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3], float(sys.argv[4])
OPT = [a.split("=") for a in sys.argv[5:]]
P = json.loads((SRC / "place.json").read_text())
E0, N0, X1, Z1 = P["e"], P["n"], P["x"], P["z"]
# (the game leaves out whole blocks of 64 m of the coarser square)
assert X1 % 64 == 0 and Z1 % 64 == 0


def write_hgt(name, h, x0, z0, cell, step, coarse=1):
    """See tools/look_data.py."""
    base = float(np.floor(h.min()))
    q = np.round((h - base) / step).astype(np.int64)
    if coarse > 1:
        gy, gx = np.gradient(h, cell)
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


class Tiles:
    """Squares of 1 km as one picture that is asked by x and z."""

    def __init__(self, kind, cell):
        f = {tuple(int(v) for v in p.stem.split("_")[1].split("-")): p for p in SRC.glob(kind + "_*.tif")}
        es, ns = sorted({k[0] for k in f}), sorted({k[1] for k in f}, reverse=True)
        n = round(1000 / cell)
        self.a = np.vstack([np.hstack([tifffile.imread(f[e, m]).astype(np.float32) if (e, m) in f else np.full((n, n), np.nan, np.float32) for e in es]) for m in ns])
        self.a[self.a < -100] = np.nan
        self.x0, self.z0, self.cell = es[0] * 1000 - E0 + cell / 2, N0 - (ns[0] + 1) * 1000 + cell / 2, cell

    def at(self, x, z, order=1):
        return map_coordinates(self.a, [(z - self.z0) / self.cell, (x - self.x0) / self.cell], order=order, mode="nearest")


def grid(x0, z0, n, cell, mid=0.0):
    u = (np.arange(n) + mid) * cell
    return np.meshgrid(x0 + u, z0 + u)


alti, wide2, top = Tiles("alti", 0.5), Tiles("wide", 2.0), Tiles("top", 0.5)
# ---- heights
hx, hz = grid(-512, -512, 2049, 0.5)
fine = alti.at(hx, hz) - Y0
SEA, BARE = (any(k == w for k, _ in OPT) for w in ("sea", "bare"))
if SEA:
    # (no echo comes back from open water)
    fine = np.where(np.isfinite(fine), fine, -0.3)
over = np.clip(np.nan_to_num(top.at(hx, hz) - Y0 - fine), 0, 45)
lakes = np.zeros(fine.shape, bool)
LAKES = []
for k, v in OPT:
    if k not in ("lake", "sea"):
        continue
    x, z, deep = (float(a) for a in v.split(","))
    i, j = int((x + 512) * 2), int((z + 512) * 2)
    y = float(np.median(fine[j - 4:j + 5, i - 4:i + 5]))
    if k == "sea":
        y = 0.0
    low = fine < 0.3 if k == "sea" else abs(fine - y) < 0.12
    if k == "sea":
        # where no echo came back the survey is stretched from shore to shore:
        # what lies low and looks like water in the picture is water
        pic = np.asarray(Image.open(SRC / "land.png").convert("RGB"), np.float32)
        pic = np.stack([gaussian_filter(pic[..., c], 1.5) for c in range(3)], -1)
        pic = pic[np.minimum(np.arange(2049), pic.shape[0] - 1)][:, np.minimum(np.arange(2049), pic.shape[1] - 1)]
        blue = (pic[..., 2] > pic[..., 0] * 1.45) & (pic.mean(-1) < 85)
        low |= (fine < 1.6) & (gaussian_filter(blue.astype(np.float32), 1.5) > 0.5)
        # no crumbs of land in it
        bits, n = label(~low)
        size, high = np.bincount(bits.ravel()), np.zeros(n + 1)
        np.maximum.at(high, bits.ravel(), np.where(low, 0, fine).ravel())
        low |= ((size < 400) & (high < 1.2))[bits] & (bits > 0)
    parts, _ = label(low)
    m = parts == parts[j, i]
    m = gaussian_filter(m.astype(float), 1.5) > 0.5
    lakes |= m
    d = distance_transform_edt(m) * 0.5
    # shallow at the shore, then steeper
    bed = deep * (1 - np.exp(-np.maximum(d - 1.0, 0) / (deep * 1.6))) + 0.10 * d.clip(0, 4)
    fine = np.where(m, y - bed, fine)
    # nothing at the shore lies in the water
    near = distance_transform_edt(~m) * 0.5
    fine = np.where(~m & (near < 1.5), np.maximum(fine, y + 0.10 * near + 0.02), fine)
    c = np.nonzero(m)
    LAKES.append([y, -14400.0, -14400.0, 14400.0, 14400.0] if k == "sea" else [y, hx[0, c[1].min()], hz[c[0].min(), 0], hx[0, c[1].max()], hz[c[0].max(), 0]])
    print("lake", [round(float(a), 2) for a in LAKES[-1]], "m:", int(m.sum() / 4), "m2")
over[lakes] = 0
nx, nz = grid(X1, Z1, 513, 0.5)
i, j = round((X1 + 512) * 2), round((Z1 + 512) * 2)
h = fine[j:j + 513, i:i + 513]
h = np.where(abs(h - median_filter(h, 5)) > 0.8, median_filter(h, 5), h)
write_hgt(f"{NAME}.hgt", h, X1, Z1, 0.5, 0.02, 3)
land = gaussian_filter(fine, 0.8)[::2, ::2]
gy, gx = np.gradient(gaussian_filter(land, 2.0))
k = np.clip((np.hypot(gx, gy) - 0.05) / 0.12, 0, 1)
land = land * k + gaussian_filter(land, 1.6) * (1 - k)
write_hgt(f"{NAME}_land.hgt", land, -512.0, -512.0, 1.0, *((0.05, 3) if SEA else (0.03, 8)))
wx, wz = grid(-1280, -1280, 321, 8.0)
wide = wide2.at(wx, wz) - Y0
if SEA:
    wide = np.where(wide > 0.3, wide, -9.0)
write_hgt(f"{NAME}_wide.hgt", wide, -1280.0, -1280.0, 8.0, 0.1)
fx, fz = grid(-14400, -14400, 241, 120.0)
a, b = (fx + E0 - 2600000) / 1e6, (N0 - fz - 1200000) / 1e6
lon = (2.6779094 + 4.728982 * a + 0.791484 * a * b + 0.1306 * a * b * b - 0.0436 * a**3) * 100 / 36
lat = (16.9023892 + 3.238272 * b - 0.270978 * a * a - 0.002528 * b * b - 0.0447 * a * a * b - 0.0140 * b**3) * 100 / 36
if "epsg" in P:
    from pyproj import Transformer
    lon, lat = Transformer.from_crs(P["epsg"], 4326, always_xy=True).transform(fx + E0, N0 - fz)
far = np.zeros(fx.shape)
for p in SRC.glob("glo_*.tif"):
    la, lo = (int(v) for v in p.stem.split("_")[1:])
    m = (np.floor(lat) == la) & (np.floor(lon) == lo)
    g = gaussian_filter(tifffile.imread(p).astype(np.float32), 1.2)
    far[m] = map_coordinates(g, [(la + 1 - lat[m]) * 3600, (lon[m] - lo) * 3600], order=1, mode="nearest")
if SEA:
    far = np.where(far > 1.0, far, Y0 - 12.0)
write_hgt(f"{NAME}_far.hgt", far - Y0, -14400.0, -14400.0, 120.0, 1.0)


# ---- colour: only what the ground itself is like, no light, nothing that stands on it
def read(name):
    return np.asarray(Image.open(SRC / name).convert("RGB"), np.float32)


def fill(im, bad, sig):
    out, left = np.where(bad[..., None], 0, im).astype(np.float32), (~bad).astype(np.float32)
    for s in sig:
        w = gaussian_filter(left, s)
        c = np.stack([gaussian_filter(out[..., k] * left, s) for k in range(3)], -1) / np.maximum(w, 1e-4)[..., None]
        take = (left < 0.5) & (w > 0.03)
        out[take], left[take] = c[take], 1.0
    return out


def ground(im, x0, z0, side):
    n = im.shape[0]
    dots = n / side
    gx, gz = grid(x0, z0, n, 1 / dots, 0.5)
    at = [(gz + 512) * 2, (gx + 512) * 2]
    ov = map_coordinates(maximum_filter(over, 3), at, order=1, mode="nearest")
    wet = map_coordinates(lakes.astype(np.float32), at, order=1, mode="nearest") > 0.4
    lin = (im / 255) ** 2
    lum = lin.mean(-1)
    green = im[..., 1] - im[..., [0, 2]].mean(-1)
    # what stands there and its shadow
    tall = maximum_filter(ov, int(25 * dots) | 1) > 2.0
    free = (ov < 0.5) & ~wet
    around = gaussian_filter(lum * free, 14 * dots) / np.maximum(gaussian_filter(free.astype(np.float32), 14 * dots), 1e-3)
    dark = lum < 0.42 * around
    if BARE:
        # (whole valleys lie in the shade)
        dark |= gaussian_filter(lum, 0.5 * dots) < 0.36 * np.median(lum)
    bad = maximum_filter((ov > 0.5) | (dark & (tall | BARE)) | wet, int((3 if BARE else 1.2) * dots) | 1)
    # light falls on slopes in its own way: how bright grass is by how it lies
    s = gaussian_filter(fine, 5.0)
    gy, gx2 = np.gradient(s, 0.5)
    q = np.sqrt(gx2 ** 2 + gy ** 2 + 1)
    nr = [map_coordinates(v, at, order=1, mode="nearest") for v in (-gx2 / q, 1 / q, -gy / q)]
    use = ~bad & ((green > 6) | BARE)
    if use.sum() > 5000:
        pick = np.random.default_rng(3).choice(np.flatnonzero(use), 60000)
        M = np.stack([v.ravel()[pick] for v in nr], -1)
        k = np.linalg.lstsq(M, lum.ravel()[pick], rcond=None)[0]
        light = nr[0] * k[0] + nr[1] * k[1] + nr[2] * k[2]
        print("light from", (k / np.linalg.norm(k)).round(2).tolist())
        lin = lin / np.clip(light / np.median(light[use]), 0.35, 2.2)[..., None]
    lin = fill(lin, bad, [2 * dots, 5 * dots, 14 * dots, 40 * dots, 120 * dots])
    # spots as large as a hill are light, too
    lum = lin.mean(-1)
    big = gaussian_filter(lum, 45 * dots)
    lin *= (np.median(lum) / np.maximum(big, 1e-3))[..., None] ** 0.6
    # needles and earth lie below the trees
    wood = np.clip(gaussian_filter((ov > 3).astype(np.float32), 2.0 * dots) * 1.5 - 0.35, 0, 1)[..., None]
    lin = lin * (1 - 0.65 * wood) + np.array([0.115, 0.085, 0.055]) * 0.65 * wood
    # the bed of a lake: stones, then dark
    wetness = gaussian_filter(wet.astype(np.float32), 0.6 * dots)[..., None]
    lin = lin * (1 - wetness) + np.array([0.13, 0.125, 0.10]) * wetness
    out = 255 * np.sqrt(np.clip(lin, 0, 1))
    # grass is no greener than the blades that stand on it
    extra = np.maximum(out[..., 1] - out[..., [0, 2]].mean(-1) - 17, 0)[..., None]
    out = out - extra * np.array([0.0, 0.75, 0.0])
    # no parasols, cars and tarpaulins
    red = np.maximum(out[..., 0] - out[..., 1] - (30 if BARE else 12), 0)
    out[..., 0] -= red
    out[..., 2] += np.maximum(out[..., 1] - out[..., 2] - 45, 0)
    out[..., 2] -= np.maximum(out[..., 2] - out[..., 1] - 2, 0)
    # scree is grey, not pink
    out[..., 1] = np.maximum(out[..., 1], (out[..., 0] + out[..., 2]) / 2 - 1)
    # walls of rock are bare: what grows on their ledges is smeared over them
    steep = np.clip((1 / np.maximum(nr[1], 0.2) - 1.32) / 0.35, 0, 1)[..., None] * 0.75
    m = out.mean(-1, keepdims=True)
    out = out * (1 - steep) + (m * 0.45 + 72) * np.array([1.015, 1.0, 0.95]) * steep
    # bright stone keeps some room
    m = out.mean(-1, keepdims=True)
    out *= np.where(m > 150, (150 + (m - 150) * 0.4) / np.maximum(m, 1), 1)
    k = n // 1024
    return np.stack([gaussian_filter(out[..., c], 0.5 * k).reshape(1024, k, 1024, k).mean((1, 3)) for c in range(3)], -1)


def jpg(name, a, q):
    Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)).save(OUT / name, quality=q, subsampling=2, optimize=True)
    print(name, (OUT / name).stat().st_size // 1000, "kB, mean", a.mean((0, 1)).round().tolist())


jpg(f"{NAME}.jpg", ground(read("near.png"), X1, Z1, 256.0), 80)
near = ground(read("land.png"), -512.0, -512.0, 1024.0)
jpg(f"{NAME}_land.jpg", near, 78)
a = read("around.png")
a = np.stack([gaussian_filter(a[..., k], 0.8)[::2, ::2] for k in range(3)], -1)
if BARE:
    m = a.mean(-1)
    a = fill(a, maximum_filter(m < 0.55 * np.median(m), 5), [4, 12, 40, 120])
# as bright as the land inside
u = (np.arange(768) + 0.5) / 0.3 - 1280
m = (abs(u)[:, None] < 512) & (abs(u)[None] < 512)
a *= (near.mean((0, 1)) / a[m].mean(0)) ** 0.7
jpg(f"{NAME}_wide.jpg", a, 74)

# ---- trees: tops of what stands, unless it is too flat to be one
C = 1024
can = over[:2048, :2048].reshape(C, 2, C, 2).max((1, 3))
pic2 = read("land.png").reshape(C, 2, C, 2, 3).mean((1, 3))
gr = gaussian_filter(pic2[..., 1] - pic2[..., [0, 2]].mean(-1), 1.5)
# (roofs are not green)
can = np.where(gr > -3, can, 0)
sm = gaussian_filter(can, 0.9)
trees, taken = [], {}
for size, floor in ((7, 9.0), (5, 4.5), (3, 1.4)):
    peak = (sm == maximum_filter(sm, size)) & (can > floor)
    for z, x in zip(*np.nonzero(peak)):
        H = float(can[max(z - 1, 0):z + 2, max(x - 1, 0):x + 2].max())
        X, Z = x + 0.5 - 512, z + 0.5 - 512
        r = 0.13 * H + 0.9
        a, b = int(X // 4), int(Z // 4)
        if all((X - u) ** 2 + (Z - v) ** 2 > r * r for i in range(a - 2, a + 3) for j in range(b - 2, b + 3) for u, v in taken.get((i, j), ())):
            taken.setdefault((a, b), []).append((X, Z))
            trees.append((int(X * 2) + 1200, int(Z * 2) + 1200, min(255, round(H * 6))))
most = next((int(v) for k, v in OPT if k == "trees"), 9000)
if len(trees) > most:
    # the lowest go first
    trees = sorted(trees, key=lambda t: -t[2])[:most]
trees.sort(key=lambda t: (t[1] // 32, t[0]))
H = np.array([t[2] for t in trees]) / 6
print(len(trees), "trees,", (H > 8).sum(), "over 8 m, highest", H.max(initial=0))
(OUT / f"{NAME}.json").write_text(json.dumps({"trees": [w for t in trees for w in t], "lakes": [round(float(v), 2) for l in LAKES for v in l]}, separators=(",", ":")))
