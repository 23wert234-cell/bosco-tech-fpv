#!/usr/bin/env python3
"""Ground, colour and trees of the fjord map. Heights and trees are surveyed: the
national height model of Norway (1 m, Kartverket, CC BY 4.0) and Copernicus GLO-30
for the far country (docs/PLACES.md). Island, skerries and the bed of the sea are made
up. No open picture from the air is at hand there: the colours are made from the
shape of the land, where water runs, where it is steep, what grows.

Usage: python3 -I tools/look_fjord.py fetch <folder>
       python3 -I tools/look_fjord.py make <folder> <repository>/data/places <name>
x points east, z south, y up; the sea is at 0.
"""
import io
import json
import struct
import sys
import urllib.request
from pathlib import Path

import numpy as np
import tifffile
from PIL import Image
from scipy.ndimage import distance_transform_edt, gaussian_filter, label, map_coordinates, maximum_filter, median_filter

SRC = Path(sys.argv[2])
# middle of the map, EPSG:25833
E0, N0 = 497528, 7583276
# the finer square
X1, Z1 = -128, -64
WCS = "https://wcs.geonorge.no/skwms1/wcs.hoyde-%s-nhm-25833?service=WCS&version=1.0.0&request=GetCoverage&coverage=nhm_%s_topo_25833&crs=EPSG:25833&format=GeoTIFF&interpolation=bilinear&bbox=%s&width=%d&height=%d"


def fetch():
    SRC.mkdir(parents=True, exist_ok=True)
    for kind, half, cell, name in (("dtm", 600, 1, "land"), ("dom", 600, 1, "top"), ("dtm", 1400, 2, "wide")):
        n = 2 * half // cell
        box = f"{E0 - half},{N0 - half},{E0 + half},{N0 + half}"
        (SRC / f"{name}.tif").write_bytes(urllib.request.urlopen(WCS % (kind, kind, box, n, n), timeout=300).read())
    for lon in (14, 15):
        t = f"Copernicus_DSM_COG_10_N68_00_E0{lon}_00_DEM"
        (SRC / f"glo_68_{lon}.tif").write_bytes(urllib.request.urlopen(f"https://copernicus-dem-30m.s3.amazonaws.com/{t}/{t}.tif", timeout=300).read())


if sys.argv[1] == "fetch":
    fetch()
    sys.exit()
OUT, NAME = Path(sys.argv[3]), sys.argv[4]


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


def at(a, half, cell, x, z, order=1):
    return map_coordinates(a, [(z + half) / cell - 0.5, (x + half) / cell - 0.5], order=order, mode="nearest")


def grid(x0, z0, n, cell, mid=0.0):
    u = (np.arange(n) + mid) * cell
    return np.meshgrid(x0 + u, z0 + u)


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


RNG = np.random.default_rng(7).random((8, 256, 256)).astype(np.float32) * 2 - 1


def noise(x, z, size, seed):
    """Smooth noise -1..1 about `size` m large."""
    return map_coordinates(RNG[seed % 8], [z / size + 13.7 * seed, x / size + 7.3 * seed], order=3, mode="grid-wrap", prefilter=False) * 1.7


def fbm(x, z, size, seed):
    return sum(noise(x, z, size / 2**i, seed + i) / 2**i for i in range(4)) / 1.6


land, top, wide = (np.asarray(tifffile.imread(SRC / f"{n}.tif"), np.float32) for n in ("land", "top", "wide"))
hx, hz = grid(-512, -512, 2049, 0.5)
fine = at(land, 600, 1, hx, hz, 3)
over = np.clip(at(top - land, 600, 1, hx, hz), 0, 30)

# ---- the sea
low = fine < 0.45
bits, n = label(~low)
size = np.bincount(bits.ravel())
low |= (size < 120)[bits] & (bits > 0)
parts, _ = label(low)
sea = gaussian_filter((parts == parts[1024, 1024]).astype(np.float32), 1.5) > 0.5
d = distance_transform_edt(sea) * 0.5
# (the game knows only 4.5 m of water: what sinks deeper would fly on below it)
BED = -4.3
fine = np.where(sea, -(1 - np.exp(-np.maximum(d - 0.5, 0) / 6.0)) * 3.6 - 0.12 * d.clip(0, 5) - 0.1, fine)
near = distance_transform_edt(~sea) * 0.5
fine = np.where(~sea & (near < 1.5), np.maximum(fine, 0.10 * near + 0.02), fine)
over[sea] = 0


def rocks(x, z, a, b, turn, high, seed):
    """An island of rock: its middle, half sizes, turn, height. Beds of stone
    dip one way: there it slopes into the sea, on the other side it breaks off."""
    s, c = np.sin(turn), np.cos(turn)
    u, w = hx - x, hz - z
    p, q = (u * c + w * s) / a, (w * c - u * s) / b
    r = np.hypot(p, q) + 0.34 * fbm(hx, hz, a * 0.9, seed) + 0.34 * noise((hx * c + hz * s) * 0.45, hz * c - hx * s, a * 0.34, seed + 2)
    e = 1 - r
    h = np.where(e > 0, high * (1 - np.exp(-np.maximum(e, 0) * 5.5)) / (1 - np.exp(-5.5)) * (1 - 0.35 * p), -22 * (1 - np.exp(np.minimum(e, 0) * 1.4)))
    ribs = np.abs(noise(hx * c + hz * s, (hz * c - hx * s) * 0.35, 7.0, seed + 3)) * 2.4 - 0.7
    h = h + np.where(e > -0.1, step(-0.1, 0.25, e) * (1.4 * ribs + 0.9 * fbm(hx, hz, 6.0, seed + 1)) * min(high / 8, 1.0), 0)
    return np.where(e > -1.5, h, -99)


# island, skerries, the foot of the arch
for i in ((30, -8, 38, 25, 0.35, 9.5, 1), (73, -24, 11, 6, 0.9, 2.2, 2), (-19, -26, 9, 6, 0.2, 1.7, 3), (-34, -14, 5, 3.4, 1.0, 1.0, 4), (80, 8, 6, 4, 0.4, 1.3, 5), (-112, 36, 13, 7, 0.5, 2.0, 6), (-128, 22, 6, 4, 0.1, 1.1, 7), (80, 53, 8, 7, 0.6, 3.6, 8)):
    fine = np.maximum(fine, rocks(*i))

fine = np.maximum(fine, BED)
nx, nz = grid(X1, Z1, 513, 0.5)
i, j = (X1 + 512) * 2, (Z1 + 512) * 2
write_hgt(f"{NAME}.hgt", fine[j:j + 513, i:i + 513], X1, Z1, 0.5, 0.02, 3)
soft = gaussian_filter(fine, 0.8)[::2, ::2]
write_hgt(f"{NAME}_land.hgt", soft, -512.0, -512.0, 1.0, 0.05, 3)
wx, wz = grid(-1280, -1280, 321, 8.0)
w8 = at(gaussian_filter(wide, 1.2), 1400, 2, wx, wz)
write_hgt(f"{NAME}_wide.hgt", np.where(w8 > 0.5, w8, -9.0), -1280.0, -1280.0, 8.0, 0.1)
from pyproj import Transformer  # noqa: E402

fx, fz = grid(-14400, -14400, 241, 120.0)
lon, lat = Transformer.from_crs(25833, 4326, always_xy=True).transform(fx + E0, N0 - fz)
far = np.zeros(fx.shape)
for lo in (14, 15):
    g = gaussian_filter(tifffile.imread(SRC / f"glo_68_{lo}.tif").astype(np.float32), (1.6, 0.8))
    m = np.floor(lon) == lo
    far[m] = map_coordinates(g, [(69 - lat[m]) * g.shape[0], (lon[m] - lo) * g.shape[1]], order=1, mode="nearest")
write_hgt(f"{NAME}_far.hgt", np.where(far > 1.0, far, -12.0), -14400.0, -14400.0, 120.0, 1.0)

# ---- where water runs down, on 2 m over the whole country
s = gaussian_filter(wide, 1.0)
gy, gx = np.gradient(s, 2.0)
k = np.hypot(gx, gy) + 1e-4
gx, gy = gx / k, gy / k
py, px = (v.ravel().astype(np.float32) for v in np.mgrid[0:1400:2, 0:1400:2])
wet = np.zeros(wide.size, np.float32)
for _ in range(500):
    c = np.clip(py, 0, 1399).astype(int) * 1400 + np.clip(px, 0, 1399).astype(int)
    wet += np.bincount(c, minlength=wet.size)
    py -= gy.ravel()[c] * 0.8
    px -= gx.ravel()[c] * 0.8
wet = np.log1p(gaussian_filter(wet.reshape(1400, 1400), 0.8))
wet *= wide > 0.5


# ---- colours: of rock, moss, grass and heath by turns, dark where water runs
def paint(h, cell, x, z, canopy):
    """Heights and places of the dots; what stands there, in metres."""
    n = h.shape[0]
    gy, gx = np.gradient(gaussian_filter(h, 0.9 / cell), cell)
    slope = np.hypot(gx, gy)
    dx, dy = gx / (slope + 1e-3), gy / (slope + 1e-3)
    # noise drawn out along the way down
    grain = [np.random.default_rng(s).random((n, n)).astype(np.float32) - 0.5 for s in (1, 2)]
    grain[1] = gaussian_filter(grain[1], 1.6) * 5
    many = 26
    run = [np.zeros((n, n), np.float32) for _ in grain]
    for sign in (-1, 1):
        py, px = np.mgrid[0:n, 0:n].astype(np.float32)
        for _ in range(many):
            c = [np.clip(py, 0, n - 1).astype(int), np.clip(px, 0, n - 1).astype(int)]
            for r, g in zip(run, grain):
                r += g[c[0], c[1]] / (2 * many)
            py += sign * dy[c[0], c[1]] * 1.15
            px += sign * dx[c[0], c[1]] * 1.15
    lines, bands = (np.clip(r / r.std() / 2.2, -1, 1) for r in run)
    w = step(2.6, 5.2, at(wet, 1400, 2, x, z))
    a, b, c = fbm(x, z, 90, 1), fbm(x, z, 23, 3), fbm(x, z, 5.5, 5)
    # (beds of stone lie level across the wall)
    beds = noise(h + 6 * a + 0.12 * x, x * 0.05, 9.0, 2) * 0.6 + noise(h + 2 * b, z * 0.1, 2.6, 4) * 0.4
    rough = np.abs(h - gaussian_filter(h, 3.0 / cell))
    col = lambda *v: np.array(v, np.float32)
    t = lambda v: np.clip(v, 0, 1)[..., None]
    mix = lambda p, q, v: p * (1 - t(v)) + q * t(v)
    steep = step(0.5, 1.5, slope)
    rock = mix(col(86, 89, 88), col(114, 116, 112), 0.5 + 0.6 * a + 0.5 * beds)
    # lichen, green and grey, and a little rust
    rock = mix(rock, col(92, 98, 82), step(0.1, 0.8, b + 0.6 * bands) * 0.55)
    rock = mix(rock, col(104, 94, 80), step(0.45, 0.95, bands - b) * 0.30)
    rock = mix(rock, col(50, 51, 52), step(0.0, 0.75, bands * 0.9 + 0.35 * lines + 0.35 * a - 0.15) * steep * 0.78)
    rock = mix(rock, col(46, 48, 47), w * steep * 0.8)
    rock = mix(rock, col(136, 138, 133), step(0.35, 0.95, -lines * 0.6 + c * 0.6 - 0.3 * b) * 0.34 * (1 - w))
    # moss on ledges and where it is always damp
    ledge = step(1.55, 0.75, slope + 0.5 * b + 0.35 * c)
    moss = mix(col(62, 74, 46), col(84, 92, 58), 0.5 + b + 0.5 * c)
    grass = mix(col(74, 88, 54), col(100, 104, 72), 0.45 + 0.8 * a + 0.5 * b)
    heath = mix(col(88, 78, 70), col(70, 76, 56), 0.5 + c)
    green = mix(grass, moss, step(0.0, 0.6, b - 0.4 * c) * 0.7 + 0.3 * steep)
    green = mix(green, heath, step(0.05, 0.55, 0.9 * fbm(x, z, 31, 6) + 0.4 * c) * 0.55)
    green = mix(green, green * 0.86, 0.5 + lines * 0.5)
    share = ledge * step(1.0, 0.45, rough + 0.12 * c)
    share = np.maximum(share, step(0.4, 1.6, canopy) * step(2.4, 1.2, slope) * 0.95)
    share = np.maximum(share, w * step(2.6, 1.2, slope) * 0.6)
    # (salt keeps the rocks above the sea bare)
    share *= step(1.0, 2.6, h + 1.2 * b + 0.8 * c)
    out = mix(rock, green, share)
    # ferns, moss and old leaves below bushes
    out = mix(out, col(70, 76, 46), step(1.5, 4.0, canopy) * 0.5)
    # weed, then barnacles, then black lichen along the sea
    q = h + 0.35 * c
    out = mix(out, col(36, 38, 36), step(3.0, 1.7, q + 0.8 * b) * 0.92)
    out = mix(out, col(104, 104, 96), step(0.75, 0.55, q) * 0.4)
    out = mix(out, col(46, 46, 33), step(0.50, 0.25, q))
    out = mix(out, col(40, 44, 38), step(-0.5, -3.0, h))
    out *= 1 + 0.10 * c[..., None] + 0.05 * lines[..., None]
    print("  bare", float((share < 0.35).mean().round(2)))
    return out


def jpg(name, a, q):
    Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)).save(OUT / name, quality=q, subsampling=2, optimize=True)
    print(name, (OUT / name).stat().st_size // 1000, "kB, mean", a.mean((0, 1)).round().tolist())


def of(a, x, z):
    return map_coordinates(a, [(z + 512) * 2, (x + 512) * 2], order=1, mode="nearest")


x, z = grid(X1, Z1, 1024, 0.25, 0.5)
jpg(f"{NAME}.jpg", paint(of(fine, x, z), 0.25, x, z, of(over, x, z)), 80)
x, z = grid(-512, -512, 1024, 1.0, 0.5)
jpg(f"{NAME}_land.jpg", paint(of(fine, x, z), 1.0, x, z, of(over, x, z)), 78)
x, z = grid(-1280, -1280, 768, 2560 / 768, 0.5)
jpg(f"{NAME}_wide.jpg", paint(at(wide, 1400, 2, x, z), 2560 / 768, x, z, np.zeros(x.shape)), 74)

# ---- trees: tops of what stands
can = over[:2048, :2048].reshape(1024, 2, 1024, 2).max((1, 3))
sm = gaussian_filter(can, 0.7)
trees, taken = [], np.zeros(can.shape, bool)
for size, floor in ((5, 4.5), (3, 1.3)):
    peak = (sm == maximum_filter(sm, size)) & (can > floor) & ~taken
    for j, i in zip(*np.nonzero(peak)):
        trees += [round((i + 0.5 - 512 + 600) * 2), round((j + 0.5 - 512 + 600) * 2), round(min(can[j, i], 14) * 6)]
    taken |= maximum_filter(peak, size)
print(len(trees) // 3, "trees, highest", max(trees[2::3]) / 6)
(OUT / f"{NAME}.json").write_text(json.dumps({"trees": trees}, separators=(",", ":")))
