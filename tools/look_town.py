#!/usr/bin/env python3
"""A whole town for a map of the modern look, out of the open data of IGN that
tools/look_fetch_fr.py fetched (docs/LOOK.md): outlines of houses from BD TOPO
with roofs fitted to the laser survey, walls that hold back the ground, streets,
stairs, rails, and what the ground is made of.

Usage: python3 -I tools/look_town.py <folder of look_fetch_fr.py> <folder with what look_land.py wrote> <name> [pave=<x>,<z>,<x>,<z>,... ...] [plot]
Changes <name>.json, <name>.jpg and <name>_land.jpg, writes <name>_use.hgt.
`pave`: outlines of what is paved, where the picture does not tell.
Adds to the json, everything in centimetres:
  houses  at [x, z, y] in metres, roof (triangles), walls [x, z, x, z, foot,
          then along the top: how far along, height, ...] as tools/look_houses.py,
          of (number of the building), use (0 home, 1 shop, 2 church, 3 works)
  holds   walls against the ground: [x, z, top, foot, how thick, ...]
  roads   [half width, kind, x, z, ...], kind 0 street, 1 path, 2 stairs
  decks   bridges: [half width, kind, x, z, y, ...]
  rails   [tracks, x, z, y, ...]
Needs shapely, mapbox_earcut, scikit-image.
"""
import io
import json
import struct
import sys
from multiprocessing import Pool
from pathlib import Path

import mapbox_earcut
import numpy as np
import shapely
import tifffile
from PIL import Image, ImageDraw
from scipy.ndimage import distance_transform_edt, gaussian_filter, map_coordinates, maximum_filter, median_filter, minimum_filter
from shapely.geometry import LineString, MultiPolygon, Point, Polygon, box, shape
from shapely.strtree import STRtree
from skimage.morphology import remove_small_objects, skeletonize

SRC, OUT, NAME = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
P = json.loads((SRC / "place.json").read_text())
E0, N0 = P["e"], P["n"]
EDGE = 505.0


def survey(kind):
    """Heights every half metre from -514 to 514."""
    out = np.zeros((2060, 2060), np.float32)
    for p in SRC.glob(f"{kind}_*.tif"):
        e, n = (int(v) for v in p.stem.split("_")[1].split("-"))
        a = tifffile.imread(p)
        x, z = round((e * 1000 - E0 + 515) * 2), round((N0 - n * 1000 - 1000 + 515) * 2)
        i0, j0, i1, j1 = max(x, 0), max(z, 0), min(x + 2000, 2060), min(z + 2000, 2060)
        if i1 > i0 and j1 > j0:
            out[j0:j1, i0:i1] = a[j0 - z:j1 - z, i0 - x:i1 - x]
    return np.where(np.isfinite(out) & (out > -50), out, 0)


def read_hgt(p):
    b = p.read_bytes()
    w, h, x0, z0, c, base, step = struct.unpack("<HHfffff", b[4:28])
    im = np.asarray(Image.open(io.BytesIO(b[28:]))).astype(np.int64)
    zz = im[:h] + (im[h:] << 8)
    q = np.cumsum(np.cumsum(np.where(zz & 1, -(zz + 1) // 2, zz // 2), 0), 1)
    return q * step + base, x0, z0, c


def write_hgt(p, h, x0, z0, cell, step):
    base = float(np.floor(h.min()))
    q = np.round((h - base) / step).astype(np.int64)
    r = np.zeros((q.shape[0] + 1, q.shape[1] + 1), np.int64)
    r[1:, 1:] = q
    d = q - (r[1:, :-1] + r[:-1, 1:] - r[:-1, :-1])
    zz = np.where(d < 0, -2 * d - 1, 2 * d)
    f = io.BytesIO()
    Image.fromarray(np.vstack([zz & 255, zz >> 8]).astype(np.uint8)).save(f, "PNG", optimize=True)
    p.write_bytes(b"PLH2" + struct.pack("<HHfffff", h.shape[1], h.shape[0], x0, z0, cell, base, step) + f.getvalue())
    print(p.name, h.shape, p.stat().st_size // 1000, "kB")


BARE, TOP = survey("alti"), survey("top")


def ask(a, x, z, order=1):
    return map_coordinates(a, [(np.asarray(z, float) + 515) * 2 - 0.5, (np.asarray(x, float) + 515) * 2 - 0.5], order=order, mode="nearest")


NEAR, LAND = read_hgt(OUT / f"{NAME}.hgt"), read_hgt(OUT / f"{NAME}_land.hgt")


def game(x, z):
    """The ground as the game has it."""
    x, z = np.asarray(x, float), np.asarray(z, float)
    h, x0, z0, c = LAND
    a = map_coordinates(h, [(z - z0) / c, (x - x0) / c], order=1, mode="nearest")
    h, x0, z0, c = NEAR
    s = (h.shape[0] - 1) * c
    b = map_coordinates(h, [(z - z0) / c, (x - x0) / c], order=1, mode="nearest")
    edge = np.minimum(np.minimum(x - x0, z - z0), np.minimum(x0 + s - x, z0 + s - z))
    t = np.clip(edge / 12, 0, 1)
    return np.where(edge > 0, b * t + a * (1 - t), a)


def load(kind):
    p = SRC / f"{kind}.json"
    return json.loads(p.read_text()) if p.exists() else []


def flat(g):
    return shapely.transform(shapely.force_2d(shape(g)), lambda p: np.stack([p[:, 0] - E0, N0 - p[:, 1]], 1))


def polys(g):
    return [q for q in getattr(g, "geoms", [g]) if q.geom_type == "Polygon" and q.area > 0.5]


# ---- outlines that share their walls and never lie over each other
def outlines():
    rows = []
    for f in load("batiment"):
        p = f["properties"]
        for g in polys(flat(f["geometry"]).buffer(0)):
            b = g.bounds
            if max(abs(v) for v in b) > EDGE or g.area < 9:
                continue
            use = 2 if p["nature"] == "Eglise" else 3 if p["usage_1"] == "Industriel" or "Industriel" in p["nature"] else 1 if p["usage_1"] == "Commercial et services" else 0
            rows.append((g, use))
    rows.sort(key=lambda r: -r[0].area)
    done, uses = [], []
    for g, use in rows:
        g = g.simplify(0.2)
        near = [q for q in done if q.distance(g) < 0.6]
        if near:
            u = shapely.union_all(near)
            g = shapely.snap(g, u, 0.55).buffer(0).difference(u)
            g = g.buffer(-0.2, join_style="mitre").buffer(0.2, join_style="mitre")
            g = shapely.snap(g, u, 0.12).buffer(0).difference(u)
        for q in polys(g):
            if q.area < 9:
                continue
            q = Polygon(q.exterior, [r for r in q.interiors if Polygon(r).area > 6])
            x, z = inside(q)
            if len(x) and np.median(ask(TOP, x, z) - ask(BARE, x, z)) > 1.9:
                done.append(q)
                uses.append(use)
    return done, uses


def inside(q, rim=0.45, step=0.5):
    for r in (rim, 0.1):
        b = q.buffer(-r)
        if b.is_empty:
            continue
        x0, z0, x1, z1 = b.bounds
        x, z = np.meshgrid(np.arange(x0 + step / 2, x1, step), np.arange(z0 + step / 2, z1, step))
        m = shapely.contains_xy(b, x.ravel(), z.ravel())
        if m.sum() >= 4:
            return x.ravel()[m], z.ravel()[m]
    return np.zeros(0), np.zeros(0)


# ---- roofs
def solve(M, y):
    k = np.linalg.lstsq(M, y, rcond=None)[0]
    for _ in range(2):
        r = abs(M @ k - y)
        ok = r < max(0.35, 2.0 * np.median(r))
        if ok.sum() < 6:
            break
        k = np.linalg.lstsq(M[ok], y[ok], rcond=None)[0]
    return k, float(np.minimum(abs(M @ k - y), 1.0).mean())


def sides(q):
    c = np.array(q.exterior.coords)
    d = np.diff(c, axis=0)
    l = np.hypot(d[:, 0], d[:, 1])
    a = np.arctan2(d[:, 1], d[:, 0]) % (np.pi / 2)
    out = []
    for i in np.argsort(-l):
        if all(min(abs(a[i] - b), np.pi / 2 - abs(a[i] - b)) > 0.12 for b in out):
            out.append(a[i])
        if len(out) == 2:
            break
    return out


def fit(q):
    """The planes whose lowest is the roof, as (by x, by z, height), and how
    far it is off."""
    x, z = inside(q)
    if len(x) < 5:
        c = q.representative_point()
        x, z = np.array([c.x]), np.array([c.y])
    y = ask(TOP, x, z)
    med = float(np.median(y))
    level = float(np.minimum(abs(y - med), 1.0).mean())
    if len(x) < 24:
        return [(0.0, 0.0, med)], level
    mx, mz = x.mean(), z.mean()
    k, one = solve(np.stack([x - mx, z - mz, np.ones_like(x)], 1), y)
    best = ([(0.0, 0.0, med)], level + 0.02)
    if one < best[1] - 0.06 and np.hypot(k[0], k[1]) < 0.75:
        best = ([(k[0], k[1], k[2] - k[0] * mx - k[1] * mz)], one)
    for a in sides(q):
        for t in (a, a + np.pi / 2):
            n = np.array([np.cos(t), np.sin(t)])
            s = x * n[0] + z * n[1]
            lo, hi = s.min(), s.max()
            if hi - lo < 3.0:
                continue
            for c in lo + (hi - lo) * np.array([0.5, 0.42, 0.58, 0.34, 0.66, 0.26, 0.74]):
                k, e = solve(np.stack([np.ones_like(s), -np.maximum(c - s, 0), -np.maximum(s - c, 0)], 1), y)
                if min(k[1], k[2]) < 0.08 or max(k[1], k[2]) > 0.95:
                    continue
                if e < best[1] - (0.05 if len(best[0]) == 1 else 0.004):
                    best = ([(k[1] * n[0], k[1] * n[1], k[0] - k[1] * c), (-k[2] * n[0], -k[2] * n[1], k[0] + k[2] * c)], e)
    return best


def half(n, c, sign):
    """All on one side of a line."""
    t = np.array([-n[1], n[0]])
    o = np.array(n) * c
    far = 3000 * sign
    return Polygon([o - t * 3000, o + t * 3000, o + t * 3000 + np.array(n) * far, o - t * 3000 + np.array(n) * far])


def cut(q, deep=0):
    planes, e = fit(q)
    if e < 0.28 or deep > 3 or q.area < 34:
        return [(q, planes, e)]
    best = None
    for a in sides(q)[:1]:
        for t in (a, a + np.pi / 2):
            n = (np.cos(t), np.sin(t))
            c = np.array(q.exterior.coords) @ np.array(n)
            lo, hi = c.min(), c.max()
            if hi - lo < 5.4:
                continue
            # rather at a corner of the outline
            at = sorted(set(np.round(np.concatenate([np.arange(lo + 2.6, hi - 2.5, max(0.75, (hi - lo) / 40)), c[(c > lo + 2.4) & (c < hi - 2.4)]]), 2)))
            for s in at:
                two = [polys(q.intersection(half(n, s, d))) for d in (-1, 1)]
                all_ = [p for l in two for p in l]
                if len(all_) < 2 or min(p.area for p in all_) < 9:
                    continue
                err = sum(fit(p)[1] * p.area for p in all_) / sum(p.area for p in all_)
                if best is None or err < best[0]:
                    best = (err, all_)
    if best and best[0] < e - max(0.07, 0.22 * e):
        return [r for p in best[1] for r in cut(p, deep + 1)]
    return [(q, planes, e)]


def roof_at(planes, x, z):
    return min(a * x + b * z + c for a, b, c in planes)


def work(q):
    return cut(q)


def halves(q, planes):
    """The outline cut along its ridge."""
    if len(planes) == 1:
        return [(q, planes[0])]
    (a, b, c), (d, e, f) = planes
    n = np.array([a - d, b - e])
    l = np.hypot(*n)
    s = (f - c) / l
    return [(p, planes[i]) for i in (0, 1) for p in polys(q.intersection(half(n / l, s, (-1, 1)[i])))]


def build(parts):
    tree = STRtree([p[0] for p in parts])
    cm = lambda v: [int(round(x * 100)) for x in v]
    houses, off = [], []
    for me, (q, planes, e, of, use) in enumerate(parts):
        q = shapely.orient_polygons(q, exterior_cw=True)
        x0, z0, x1, z1 = q.bounds
        ring = np.array(q.exterior.coords)
        ground = float(ask(BARE, ring[:, 0], ring[:, 1]).min())
        at = [round((x0 + x1) / 2, 1), round((z0 + z1) / 2, 1), round(ground, 1)]
        low = min(roof_at(planes, *p) for p in ring[:-1])
        # (never lower than a door)
        lift = max(0.0, ground + 2.3 - low)
        tris = []
        for p, k in halves(q, planes):
            v = [np.array(p.exterior.coords)[:-1]] + [np.array(r.coords)[:-1] for r in p.interiors]
            ends = np.cumsum([len(r) for r in v]).astype(np.uint32)
            v = np.vstack(v)
            for t in mapbox_earcut.triangulate_float64(v, ends).reshape(-1, 3):
                r = [(v[i][0], k[0] * v[i][0] + k[1] * v[i][1] + k[2] + lift, v[i][1]) for i in t]
                if abs(np.cross(np.subtract(r[1], r[0]), np.subtract(r[2], r[0]))[1]) > 0.02:
                    tris.append(cm([c - o for p3 in r for c, o in zip(p3, (at[0], at[2], at[1]))]))
        walls = []
        for ring in [q.exterior, *q.interiors]:
            c = np.array(ring.coords)
            for a, b in zip(c, c[1:]):
                l = float(np.hypot(*(b - a)))
                if l < 0.05:
                    continue
                d = (b - a) / l
                out = np.array([-d[1], d[0]])
                line = LineString([a, b])
                near = [i for i in tree.query(line, "dwithin", 0.4) if i != me]
                stops = {0.0, l}
                for i, pl in [(me, planes)] + [(i, parts[i][1]) for i in near]:
                    if i != me:
                        for w in np.vstack([np.array(r.coords) for r in [parts[i][0].exterior, *parts[i][0].interiors]]):
                            s = float((w - a) @ d)
                            if abs((w - a) @ out) < 0.4 and 0 < s < l:
                                stops.add(s)
                    if len(pl) == 2:
                        f = lambda p: (pl[0][0] - pl[1][0]) * p[0] + (pl[0][1] - pl[1][1]) * p[1] + pl[0][2] - pl[1][2]
                        u, w = f(a), f(b)
                        if u * w < 0:
                            stops.add(l * u / (u - w))
                stops = sorted(stops)
                stops = [s for i, s in enumerate(stops) if i == 0 or s - stops[i - 1] > 0.04 or i == len(stops) - 1]
                run = None
                for s0, s1 in zip(stops, stops[1:]):
                    y = [roof_at(planes, *(a + d * s)) + lift - at[2] for s in (s0, s1)]
                    m = Point(a + d * (s0 + s1) / 2 + out * 0.22)
                    nb = next((i for i in near if parts[i][0].contains(m)), None)
                    foot = ground - at[2]
                    if nb is not None:
                        o = [roof_at(parts[nb][1], *(a + d * s)) - at[2] for s in (s0, s1)]
                        if y[0] - o[0] < 0.12 and y[1] - o[1] < 0.12:
                            run = None
                            continue
                        foot = min(o) - 0.25
                    if run and nb is None and run[0]:
                        run[1].extend([s1, y[1]])
                    else:
                        run = (nb is None, [s0, foot, s0, y[0], s1, y[1]])
                        walls.append((a, d, run[1]))
        w = []
        for a, d, r in walls:
            s0, foot, rest = r[0], r[1], r[2:]
            s1 = rest[-2]
            if s1 - s0 < 0.12:
                continue
            p0, p1 = a + d * s0, a + d * s1
            w.append(cm([p0[0] - at[0], p0[1] - at[1], p1[0] - at[0], p1[1] - at[1], foot] + [v - s0 if i % 2 == 0 else v for i, v in enumerate(rest)]))
        houses.append({"at": at, "roof": tris, "walls": w, "of": of, "use": use})
        off.append(e)
    print(len(houses), "parts of houses, roofs off by", np.round(np.percentile(off, [50, 80, 95]), 2).tolist(), "m,", sum(len(h["roof"]) for h in houses), "triangles,", sum(len(h["walls"]) for h in houses), "walls")
    return houses


# ---- walls that hold back the ground
def trace(sk):
    """Lines out of a picture of lines one dot wide."""
    at = {tuple(p) for p in np.argwhere(sk)}
    nb = lambda p: [(p[0] + i, p[1] + j) for i in (-1, 0, 1) for j in (-1, 0, 1) if (i or j) and (p[0] + i, p[1] + j) in at]
    ends = [p for p in at if len(nb(p)) != 2]
    used, lines = set(), []

    def walk(p, q):
        l = [p, q]
        used.add((p, q)), used.add((q, p))
        while len(nb(l[-1])) == 2:
            n = [r for r in nb(l[-1]) if r != l[-2] and (l[-1], r) not in used]
            if not n:
                break
            used.add((l[-1], n[0])), used.add((n[0], l[-1]))
            l.append(n[0])
        return l

    for p in ends + sorted(at):
        for q in nb(p):
            if (p, q) not in used and (p in ends or len(nb(p)) == 2):
                lines.append(walk(p, q))
    return lines


def holds(houses, town, rail):
    g = np.arange(-450, 450, 0.5)
    x, z = np.meshgrid(g, g)
    h = game(x, z)
    drop = maximum_filter(h, 5) - minimum_filter(h, 5)
    gy, gx = np.gradient(h, 0.5)
    steep = np.hypot(gx, gy)
    m = (drop > 1.7) & (steep > 1.25) & town(x, z)
    m = gaussian_filter(m.astype(float), 0.7) > 0.4
    m = remove_small_objects(m, max_size=14)
    wide = distance_transform_edt(m) * 0.5
    drop6 = maximum_filter(h, 13) - minimum_filter(h, 13)
    im = Image.new("L", (1800, 1800))
    dr = ImageDraw.Draw(im)
    for q in houses:
        s = q.buffer(-0.6)
        for r in polys(s):
            dr.polygon([((a + 450) * 2, (b + 450) * 2) for a, b in r.exterior.coords], fill=1)
    m &= np.asarray(im) == 0
    out = []
    tree = STRtree(houses)
    lines = []
    for l in trace(skeletonize(m)):
        # (what is steep over more than a wall is a slope: only the rest of the line stays)
        w, d = (median_filter(np.array([v[i, j] for i, j in l]), 9, mode="nearest") for v in (wide, drop6))
        wall = median_filter((w <= np.maximum(1.9, 0.17 * d)).astype(np.uint8), 9, mode="nearest")
        cut = np.flatnonzero(np.diff(np.concatenate([[0], wall, [0]])))
        lines += [l[i:j] for i, j in zip(cut[::2], cut[1::2])]
    for l in lines:
        if len(l) < 7:
            continue
        p = np.array([(-450 + j * 0.5, -450 + i * 0.5) for i, j in l])
        p = np.array(LineString(p).simplify(0.45).coords)
        # no longer than 5 m from one to the next
        q = [p[0]]
        for a, b in zip(p, p[1:]):
            n = max(1, int(np.ceil(np.hypot(*(b - a)) / 5)))
            q += [a + (b - a) * (i + 1) / n for i in range(n)]
        p = np.array(q)
        t = np.gradient(p, axis=0)
        t /= np.maximum(np.hypot(t[:, 0], t[:, 1]), 1e-6)[:, None]
        n = np.stack([-t[:, 1], t[:, 0]], 1)
        o = np.arange(-4.5, 4.51, 0.25)
        pr = game(p[:, None, 0] + n[:, None, 0] * o, p[:, None, 1] + n[:, None, 1] * o)
        if (pr[:, 0] - pr[:, -1]).mean() < 0:
            # the low side lies on the left, seen along it
            p, n, pr = p[::-1], -n[::-1], pr[::-1, ::-1]
        mid = len(o) // 2
        row = []
        for a, d, r in zip(p, n, pr):
            # from the steepest place within a metre
            k = mid - 4 + int(np.argmax(r[mid - 4:mid + 4] - r[mid - 3:mid + 5]))
            i = k
            while i < len(o) - 1 and r[i] - r[i + 1] > 0.26:
                i += 1
            j = k
            while j > 0 and r[j - 1] - r[j] > 0.26:
                j -= 1
            row.append((o[i] + 0.05, o[j], r[j], r[i]))
        r = np.array(row)
        if len(r) > 2:
            r = np.stack([median_filter(r[:, k], 3, mode="nearest") for k in range(4)], 1)
        thick = r[:, 0] - r[:, 1]
        if (r[:, 2] - r[:, 3]).max() < 1.4 or np.median(thick) > (5.0 if rail(p).min() < 9 else 2.7):
            continue
        # no spikes where it meets another
        r[:, 0] = np.clip(r[:, 0], np.median(r[:, 0]) - 0.8, np.median(r[:, 0]) + 0.8)
        while len(r) > 3 and r[0, 2] - r[0, 3] < 0.5:
            p, n, r = p[1:], n[1:], r[1:]
        while len(r) > 3 and r[-1, 2] - r[-1, 3] < 0.5:
            p, n, r = p[:-1], n[:-1], r[:-1]
        f = p + n * r[:, :1]
        line = LineString(f)
        # one behind a house is the wall of the house
        if sum(line.intersection(houses[i]).length for i in tree.query(line)) > 0.5 * line.length:
            continue
        out.append([int(round(v * 100)) for (a, b), (o1, o0, top, foot) in zip(f, r) for v in (a, b, top, foot, max(o1 - o0, 0.4))])
    print(len(out), "walls against the ground,", sum(len(o) // 5 for o in out), "corners")
    return out


def picture(rows, x0, z0, side, n):
    """Which part of every dot lies in which of them: (shapes, much) by turns."""
    k = 2
    im = Image.new("L", (n * k, n * k))
    d = ImageDraw.Draw(im)
    s = n * k / side
    for g in rows:
        for q in polys(g):
            d.polygon([((a - x0) * s, (b - z0) * s) for a, b in q.exterior.coords], fill=255)
            for r in q.interiors:
                d.polygon([((a - x0) * s, (b - z0) * s) for a, b in r.coords], fill=0)
    return np.asarray(im, np.float32).reshape(n, k, n, k).mean((1, 3)) / 255


def main():
    outs, uses = outlines()
    print(len(outs), "outlines")
    with Pool(8) as pool:
        made = pool.map(work, outs, chunksize=8)
    parts = [(q, pl, e, i, uses[i]) for i, l in enumerate(made) for q, pl, e in l]
    j = json.loads((OUT / f"{NAME}.json").read_text())
    j["houses"] = build(parts)
    roads, areas, stairs, decks = [], [], [], []
    for f in load("troncon_de_route"):
        p = f["properties"]
        g = flat(f["geometry"])
        g = g.intersection(box(-EDGE, -EDGE, EDGE, EDGE)).simplify(0.25)
        for l in getattr(g, "geoms", [g]):
            if l.geom_type != "LineString" or l.length < 2 or p["position_par_rapport_au_sol"] == "-1":
                continue
            street = p["nature"].startswith("Route")
            kind = 2 if p["nature"] == "Escalier" else 0 if street and p["nature"] != "Route empierrée" else 1
            w = (p["largeur_de_chaussee"] or 4) / 2 + 0.3 if street else 0.9 if kind == 2 else 0.7 if p["nature"] == "Sentier" else 1.5
            if p["position_par_rapport_au_sol"] == "1":
                # as high as the survey saw it, and a little onto the ground at both ends
                n = max(2, int(np.ceil(l.length / 4)) + 1)
                c = np.array([l.interpolate(t, True).coords[0] for t in np.linspace(0, 1, n)])
                a, b = c[0] - c[1], c[-1] - c[-2]
                c = np.vstack([c[0] + a / np.hypot(*a) * 2.5, c, c[-1] + b / np.hypot(*b) * 2.5])
                y = [float(np.median(ask(TOP, x + np.array([-0.7, 0, 0.7, 0, 0]), z + np.array([0, -0.7, 0, 0.7, 0])))) for x, z in c]
                y = median_filter(np.array(y), 5, mode="nearest")
                y = np.convolve(np.pad(y, 2, "edge"), [0.1, 0.2, 0.4, 0.2, 0.1], "valid")
                decks.append([int(round(v * 100)) for v in [w + 0.9 if kind == 0 else 1.1, kind / 100, *np.column_stack([c, y]).ravel()]])
                continue
            roads.append([int(round(v * 100)) for v in (w, kind / 100, *np.array(l.coords).ravel())])
            (areas if kind == 0 else stairs if kind == 2 else []).append(l.buffer(w, cap_style="round"))
    rails, bed = [], []
    for f in load("troncon_de_voie_ferree"):
        p = f["properties"]
        if p["position_par_rapport_au_sol"] == "-1":
            continue
        g = flat(f["geometry"]).intersection(box(-EDGE, -EDGE, EDGE, EDGE))
        for l in getattr(g, "geoms", [g]):
            if l.geom_type != "LineString" or l.length < 4:
                continue
            c = np.array(l.simplify(0.1).coords)
            y = ask(BARE, c[:, 0], c[:, 1])
            rails.append([p["nombre_de_voies"] or 1] + [int(round(v * 100)) for r in zip(c[:, 0], c[:, 1], y) for v in r])
            bed.append(l.buffer(4.0))
    j["roads"], j["rails"], j["decks"] = roads, rails, decks
    whole, streets = shapely.union_all(outs), shapely.union_all(areas + stairs)
    # ---- what the ground is made of, every half metre
    g = np.arange(-512, 512.1, 0.5)
    x, z = np.meshgrid(g, g)
    h = game(x, z)
    gy, gx = np.gradient(gaussian_filter(h, 1.0), 0.5)
    slope = np.hypot(gx, gy)
    masks = {k: picture(v, -512.25, -512.25, 1024.5, 2049) > 0.5 for k, v in {"house": [whole], "street": [streets], "rail": bed}.items()}
    away = {k: distance_transform_edt(~m) * 0.5 for k, m in masks.items()}
    air = np.asarray(Image.open(SRC / "land.png").convert("RGB"), np.float32)
    air = np.stack([map_coordinates(gaussian_filter(air[..., k], 1.2), [(z + 512) * 2 - 0.5, (x + 512) * 2 - 0.5], order=1, mode="nearest") for k in range(3)], -1)
    green = air[..., 1] - air[..., [0, 2]].mean(-1)
    lum = air.mean(-1)
    over = ask(TOP, x, z) - ask(BARE, x, z)
    sea = h < 0.12
    shore = distance_transform_edt(~sea) * 0.5
    use = np.zeros(h.shape, np.uint8)
    yard = (h > 17.3) & (h < 23.8) & (slope < 0.35) & ((away["rail"] < 14) | (x < -190) & (away["rail"] < 34)) & (away["house"] > 0.3) & (x < 95)
    paved = (slope < 0.42) & (np.minimum(away["house"], away["street"]) < 9) & (green < 3.5) & (lum > 62) & (h > 0.8)
    paved = gaussian_filter(paved.astype(float), 1.6) > 0.5
    # the low town is paved from wall to wall
    paved |= (h > 1.2) & (h < 9) & (slope < 0.42) & (np.minimum(away["house"], away["street"]) < 24) & (shore > 7) & (abs(x + 90) < 170) & (z > -70) & (z < 190)
    beach = (h < 2.3) & (slope < 0.4) & (shore < 26) & ~sea & (lum > 70)
    use[paved | masks["house"]] = 2
    use[beach & (away["street"] > 2)] = 3
    laid = [Polygon(np.array(a[5:].split(","), float).reshape(-1, 2)) for a in sys.argv[4:] if a.startswith("pave=")]
    if laid:
        use[(picture(laid, -512.25, -512.25, 1024.5, 2049) > 0.5) & (h > 0.3)] = 2
    use[yard | (away["rail"] < 1) & (slope < 0.5)] = 4
    use[masks["street"] & (slope < 0.8)] = 1
    use[sea] = 0
    use = np.where(np.isin(median_filter(use, 5), (1, 2, 3, 4)) | (use == 1), np.where(use == 0, median_filter(use, 5), use), use).astype(np.uint8)
    use[sea] = 0
    print("made of", {k: int((use == k).sum() / 4) for k in range(5)}, "m2")
    much = np.stack([gaussian_filter((use == k).astype(np.float32), 1.4)[::2, ::2] for k in range(5)])
    write_hgt(OUT / f"{NAME}_use.hgt", much.argmax(0).astype(float), -512.0, -512.0, 1.0, 1.0)
    town = lambda a, b: map_coordinates(((np.minimum(np.minimum(away["house"], away["street"]), away["rail"] - 4) < 16) & (shore > 3)).astype(np.float32), [(b + 512) * 2, (a + 512) * 2], order=0) > 0.5
    j["holds"] = holds(outs, town, lambda p: map_coordinates(away["rail"], [(p[:, 1] + 512) * 2, (p[:, 0] + 512) * 2], order=1))
    # ---- no trees in the street or on the rails
    t = np.array(j["trees"]).reshape(-1, 3)
    X, Z = t[:, 0] / 2 - 600, t[:, 1] / 2 - 600
    u = use[np.clip(((Z + 512) * 2).round().astype(int), 0, 2048), np.clip(((X + 512) * 2).round().astype(int), 0, 2048)]
    v = map_coordinates(np.minimum(away["house"], 9), [(Z + 512) * 2, (X + 512) * 2], order=1)
    keep = ~np.isin(u, (1, 4)) & (v > 0.6) & ((u != 2) | (t[:, 2] > 18))
    j["trees"] = t[keep].ravel().tolist()
    print(int(keep.sum()), "of", len(t), "trees stay")
    # ---- streets without cars and shadows
    TONE = {1: (112, 110, 106), 2: (143, 136, 125), 3: (136, 130, 118), 4: (118, 107, 95)}
    slope_at = lambda a, b: map_coordinates(slope, [(b + 512) * 2, (a + 512) * 2], order=1, mode="nearest")
    for name, x0, z0, side in ((f"{NAME}.jpg", NEAR[1], NEAR[2], 256.0), (f"{NAME}_land.jpg", -512.0, -512.0, 1024.0)):
        a = np.asarray(Image.open(OUT / name).convert("RGB"), np.float32)
        n = a.shape[0]
        c = (np.arange(n) + 0.5) * side / n
        gx2, gz2 = np.meshgrid(x0 + c, z0 + c)
        at = [(gz2 + 512) * 2, (gx2 + 512) * 2]
        blur = np.stack([gaussian_filter(a[..., k], 3 * n / side) for k in range(3)], -1)
        # shallow water and spray at the shore are rock here, and no dry hill is blue
        r, g, b = (a[..., k].copy() for k in range(3))
        near = map_coordinates(np.exp(-(shore / 14) ** 2), at, order=1, mode="nearest")
        odd = np.clip(np.maximum((np.maximum(g, b) - r * 1.04) / 10, (72 - a.mean(-1)) / 14), 0, 1) * near
        odd = gaussian_filter(odd, 0.8 * n / side)[..., None].clip(0, 1)
        a = a * (1 - odd) + np.array([111, 104, 92]) * (0.9 + 0.2 * (blur.mean(-1, keepdims=True) / 110).clip(0.5, 1.5) - 0.1) * odd
        m = a.mean(-1, keepdims=True)
        cold = np.clip((np.maximum(a[..., 2], a[..., 1]) - a[..., 0]) / 12 + 1, 0, 1)[..., None]
        a = a * (1 - cold) + m * np.array([1.045, 1.0, 0.89]) * cold
        a *= 0.86
        # dry scrub: olive where the picture is dark or green, straw and bare slate where it is light
        rnd = np.random.default_rng(7)
        spots = sum(w * gaussian_filter(rnd.standard_normal((n, n)), s * n / side, mode="wrap") * s * n / side * 3.5 for s, w in ((1.3, 0.35), (4.0, 0.35), (14.0, 0.3)))
        m = a.mean(-1)
        t = np.clip(0.5 + (m - gaussian_filter(m, 25 * n / side)) / 45 + 0.30 * spots, 0, 1)[..., None]
        scrub = np.array([74, 76, 47]) * (1 - t) + np.array([134, 118, 84]) * t
        bare = np.clip((slope_at(gx2, gz2) - 0.9) / 0.5, 0, 1)[..., None]
        scrub = scrub * (1 - bare) + np.array([112, 105, 94]) * (0.75 + 0.5 * t) * bare
        wild = map_coordinates(gaussian_filter((use == 0).astype(np.float32), 1.0), at, order=1)[..., None] * (1 - near[..., None] * 0.7)
        a = a * (1 - 0.72 * wild) + scrub * (0.6 + 0.4 * m[..., None] / max(float(m.mean()), 1)) * 0.72 * wild
        for k, tone in TONE.items():
            m = map_coordinates(gaussian_filter((use == k).astype(np.float32), 0.7), at, order=1)[..., None]
            m = np.clip(m * 1.6 - 0.3, 0, 1)
            own = np.array(tone) * (1 + 0.35 * (blur.mean(-1, keepdims=True) / max(float((blur.mean(-1) * m[..., 0]).sum() / max(m.sum(), 1)), 1) - 1)).clip(0.8, 1.2)
            a = a * (1 - 0.85 * m) + own * 0.85 * m
        Image.fromarray(a.clip(0, 255).astype(np.uint8)).save(OUT / name, quality=76, subsampling=2, optimize=True)
    # the hills around, no brighter than those inside
    a = np.asarray(Image.open(OUT / f"{NAME}_wide.jpg").convert("RGB"), np.float32)
    m = a.mean(-1, keepdims=True)
    # the same dry colours there, where it is not the sea; olive where woods are
    h, hx0, hz0, hc = read_hgt(OUT / f"{NAME}_wide.hgt")
    c = (np.arange(a.shape[0]) + 0.5) * 2560 / a.shape[0] - 1280
    wx, wz = np.meshgrid(c, c)
    dry = map_coordinates((h > 0.3).astype(np.float32), [(wz - hz0) / hc, (wx - hx0) / hc], order=1, mode="nearest")
    dry = (dry * np.clip((m[..., 0] - 26) / 14, 0, 1))[..., None]
    t = np.clip((m - 45) / 110, 0, 1)
    a = a * (1 - 0.75 * dry) + (np.array([60, 66, 40]) * (1 - t) + np.array([140, 124, 90]) * t) * 0.75 * dry
    a *= np.where(m > 60, (60 + (m - 60) * 0.6) / np.maximum(m, 1), 1)
    # (no picture there: sea)
    a = np.where(minimum_filter(m, (15, 15, 1)) > 245, np.array([12, 30, 52]), a)
    Image.fromarray(a.clip(0, 255).astype(np.uint8)).save(OUT / f"{NAME}_wide.jpg", quality=76, subsampling=2, optimize=True)
    (OUT / f"{NAME}.json").write_text(json.dumps(j, separators=(",", ":")))
    print("json", (OUT / f"{NAME}.json").stat().st_size // 1000, "kB")
    if "plot" in sys.argv:
        im = Image.open(SRC / "land.png").convert("RGB")
        im = Image.blend(im, Image.fromarray(np.array([(0, 0, 0), (90, 90, 255), (255, 220, 120), (0, 255, 255), (200, 60, 200)], np.uint8)[use[:2048, :2048]]), 0.35)
        d = ImageDraw.Draw(im)
        q = lambda a, b: ((a + 512) * 2, (b + 512) * 2)
        for p in parts:
            d.line([q(*c) for c in p[0].exterior.coords], fill=(255, 40, 40))
            for f, _ in halves(p[0], p[1]):
                d.line([q(*c) for c in f.exterior.coords], fill=(255, 160, 0) if len(p[1]) == 2 else (255, 40, 40))
        for o in j["holds"]:
            d.line([q(o[i] / 100, o[i + 1] / 100) for i in range(0, len(o), 5)], fill=(0, 255, 0), width=2)
        im.save(OUT / "plot.png")


if __name__ == "__main__":
    main()
