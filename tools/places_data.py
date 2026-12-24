#!/usr/bin/env python3
"""Turn open elevation data and OpenStreetMap extracts into the small files in
data/places/. Sources and licences: docs/PLACES.md.

Usage: python3 -I tools/places_data.py <downloads> <repository>/data/places
Needs numpy, scipy, tifffile, imagecodecs and pyproj. <downloads> holds

  ch/<E>-<N>/dem.tif   swissALTI3D 2 m tiles 2770/2771 x 1171/1172/1173
  ch_osm, ch_wood, fr_osm, jo_osm /osm.json   Overpass answers ("out geom")
  ch_dem, fr_dem /d.tif, jo_dem/*.tif         Copernicus GLO-30 tiles
  fr_wide/mnt.bil, fr_wide_s/mns.bil          IGN LiDAR HD ground and surface
                       models, 1900 x 1900 at 2 m, EPSG:2154,
                       BBOX 495900,6958400,499700,6962200
  bb/{dgm,bdom}_33<E>-<N>.tif, dop_*.jpg, lod2_*_geb.gml   LGB Brandenburg,
                       tiles 416/417/418 x 5814/5815/5816, unpacked
  bb_osm/osm.json, bb_dem/*.tif               as above

Every map uses metres with x to the right, z towards the viewer and y up.
.hgt: "PLH1", u16 columns, u16 rows, f32 x0, z0, cell, base, step, then the
heights as steps above base, each stored as the zigzag varint of the
difference from (left + above - above left); a 0 is followed by the number of
further zeros.
"""
import json
import struct
import sys
from pathlib import Path

import numpy as np
import tifffile
from pyproj import Transformer
from scipy.ndimage import distance_transform_edt, gaussian_filter, map_coordinates, maximum_filter

SRC, OUT = Path(sys.argv[1]), Path(sys.argv[2])
OUT.mkdir(parents=True, exist_ok=True)


def write_hgt(name, h, x0, z0, cell, step):
    base = float(np.floor(h.min()))
    q = np.round((h - base) / step).astype(np.int64)
    p = np.zeros((q.shape[0] + 1, q.shape[1] + 1), np.int64)
    p[1:, 1:] = q
    d = (q - (p[1:, :-1] + p[:-1, 1:] - p[:-1, :-1])).ravel()
    zz = np.where(d < 0, -2 * d - 1, 2 * d)
    out = bytearray(b"PLH1" + struct.pack("<HHfffff", h.shape[1], h.shape[0], x0, z0, cell, base, step))

    def var(v):
        while v > 127:
            out.append(v & 127 | 128)
            v >>= 7
        out.append(v)

    i, n = 0, len(zz)
    vals = zz.tolist()
    while i < n:
        var(vals[i])
        if vals[i] == 0:
            j = i + 1
            while j < n and vals[j] == 0:
                j += 1
            var(j - i - 1)
            i = j
        else:
            i += 1
    (OUT / name).write_bytes(out)
    print(name, h.shape, f"{h.min():.1f}..{h.max():.1f} m, {len(out) / 1000:.0f} kB")


def osm(d):
    return json.loads((SRC / d / "osm.json").read_text())["elements"]


class Frame:
    """Map metres <-> a projected coordinate system."""

    def __init__(self, epsg, e, n, forward=(0.0, 1.0)):
        f = np.array(forward) / np.hypot(*forward)
        self.f, self.r, self.c = f, np.array([f[1], -f[0]]), np.array([e, n], float)
        self.to = Transformer.from_crs(4326, epsg, always_xy=True)
        self.back = Transformer.from_crs(epsg, 4326, always_xy=True)

    def en(self, x, z):
        return self.c[0] + self.r[0] * x - self.f[0] * z, self.c[1] + self.r[1] * x - self.f[1] * z

    def line(self, geom):
        p = np.array([self.to.transform(a["lon"], a["lat"]) for a in geom]) - self.c
        return np.stack([p @ self.r, -(p @ self.f)], 1)


def copernicus(path, frame, x, z, lat, lon):
    a = tifffile.imread(path).astype(np.float32)
    lo, la = frame.back.transform(*frame.en(x, z))
    return map_coordinates(a, [(lat + 1 - np.asarray(la)) * 3600, (np.asarray(lo) - lon) * a.shape[1]], order=1, mode="nearest")


def grid(half, cell):
    g = np.arange(-half, half + cell * 0.5, cell)
    return np.meshgrid(g, g)


def r1(v):
    return [round(float(a), 1) for a in np.ravel(v)]


def thin(p, tol=0.6):
    """Douglas-Peucker."""
    if len(p) < 3:
        return p
    a, b = p[0], p[-1]
    d = b - a
    n = np.hypot(*d)
    off = np.abs(d[0] * (p[:, 1] - a[1]) - d[1] * (p[:, 0] - a[0])) / n if n > 1e-6 else np.hypot(*(p - a).T)
    k = int(off.argmax())
    if off[k] < tol:
        return np.array([a, b])
    return np.vstack([thin(p[: k + 1], tol)[:-1], thin(p[k:], tol)])


def box_of(p):
    """Smallest rectangle around a footprint: centre, half sizes, direction."""
    best = None
    for a, b in zip(p[:-1], p[1:]):
        d = b - a
        if np.hypot(*d) < 0.8:
            continue
        u = d / np.hypot(*d)
        v = np.array([-u[1], u[0]])
        s, t = p @ u, p @ v
        area = np.ptp(s) * np.ptp(t)
        if best is None or area < best[0] - 0.01:
            c = u * (s.max() + s.min()) / 2 + v * (t.max() + t.min()) / 2
            best = area, c, np.ptp(s) / 2, np.ptp(t) / 2, np.arctan2(u[1], u[0])
    return best


ROAD = {"primary": 7, "secondary": 6.5, "tertiary": 6, "residential": 5, "unclassified": 5, "living_street": 5, "service": 3.6, "pedestrian": 5,
        "track": 3, "path": 1.6, "footway": 1.8, "steps": 1.8, "cycleway": 2.2}


def roads(els, frame, half, keep=ROAD):
    out = []
    for e in els:
        t = e.get("tags", {})
        if t.get("highway") not in keep or "geometry" not in e or t.get("tunnel") or t.get("bridge"):
            continue
        p = frame.line(e["geometry"])
        ok = np.abs(p).max(1) < half - 4
        run = []
        for q, k in zip(p, list(ok)):
            if k:
                run.append(q)
            if (not k or q is p[-1]) and run:
                if len(run) > 1:
                    out.append([keep[t["highway"]]] + r1(thin(np.array(run))))
                run = []
        if len(run) > 1:
            out.append([keep[t["highway"]]] + r1(thin(np.array(run))))
    return out


def trees_from(ground, surface, x0, z0, cell, skip, least, spread):
    """Tree tops: local maxima of the canopy height model."""
    c = gaussian_filter(np.clip(surface - ground, 0, 40), 0.7)
    top = (c == maximum_filter(c, spread)) & (c > least) & (c < 30) & ~skip
    out = []
    for j, i in zip(*np.nonzero(top)):
        out += [round(x0 + i * cell), round(z0 + j * cell), round(float(c[j, i]))]
    return out


def etretat():
    f = Frame(2154, 497760.0, 6960270.0, (-1300.0, -1065.0))
    half, cell = 1150.0, 2.0
    x, z = grid(half, cell)
    e, n = f.en(x, z)
    at = [(6962200 - n) / 2 - 0.5, (e - 495900) / 2 - 0.5]
    raw = {k: np.fromfile(SRC / d / f"{k}.bil", "<f4").reshape(1900, 1900) for k, d in (("mnt", "fr_wide"), ("mns", "fr_wide_s"))}
    t, s = (map_coordinates(raw[k], at, order=1, cval=-9999) for k in ("mnt", "mns"))
    sea = (t < -50) | (t < -1.6)
    # the ground model has no bridge of rock over the Manneporte
    door = (x > -62) & (x < 24) & (z > -822) & (z < -758)
    h = np.where(door, np.maximum(t, s), t)
    h = np.where(sea & ~(door & (s > 0)), -3.0, h)
    # the lidar saw the water, not the bed: let it fall away from the shore
    d = distance_transform_edt(h < -1.4) * cell
    h = np.where(h < -1.4, np.maximum(-1.4 - d * 0.045, -4.3) + 0.35 * np.sin(x * 0.09) * np.sin(z * 0.07) * np.clip(d / 20, 0, 1), h)
    write_hgt("Etretat.hgt", h, -half, -half, cell, 0.1)
    X, Z = grid(4950.0, 150.0)
    w = copernicus(SRC / "fr_dem/d.tif", f, X, Z, 49, 0)
    write_hgt("Etretat_far.hgt", np.where(w < 1.0, -8.0, w), -4950.0, -4950.0, 150.0, 0.5)

    els = osm("fr_osm")
    houses = []
    mask = np.zeros(h.shape, bool)
    up = np.clip(s - t, 0, 40)
    for b in els:
        if "building" not in b.get("tags", {}) or len(b.get("geometry", [])) < 4:
            continue
        p = f.line(b["geometry"])
        if np.abs(p).max() > half - 12:
            continue
        area, c, a, w_, yaw = box_of(p)
        i, j = int((c[0] + half) / cell), int((c[1] + half) / cell)
        near = up[j - 1 : j + 2, i - 1 : i + 2].max()
        r = int(max(a, w_) / cell) + 1
        mask[max(j - r, 0) : j + r + 1, max(i - r, 0) : i + r + 1] = True
        if area < 14:
            continue
        houses.append(r1(c) + r1([a, w_]) + [round(float(yaw), 2), round(float(np.clip(near, 2.8, 18)), 1)])
    skip = mask | (h < 3) | door
    tr = trees_from(t, s, -half, -half, cell, skip, 4.5, 5)
    (OUT / "Etretat.json").write_text(json.dumps({"houses": houses, "roads": roads(els, f, half), "trees": tr}, separators=(",", ":")))
    print("Etretat: houses", len(houses), "trees", len(tr) // 3)


def landwasser():
    f = Frame(2056, 2771150.0, 1172400.0)
    half, cell = 850.0, 2.0
    x, z = grid(half, cell)
    e, n = f.en(x, z)
    a = np.vstack([np.hstack([tifffile.imread(SRC / f"ch/{i}-{j}/dem.tif") for i in (2770, 2771)]) for j in (1173, 1172, 1171)])
    h = map_coordinates(a, [(1174000 - n) / 2 - 0.5, (e - 2770000) / 2 - 0.5], order=1, mode="nearest") - 950.0
    write_hgt("Landwasser.hgt", h, -half, -half, cell, 0.2)
    X, Z = grid(4900.0, 100.0)
    write_hgt("Landwasser_far.hgt", copernicus(SRC / "ch_dem/d.tif", f, X, Z, 46, 9) - 950.0, -4900.0, -4900.0, 100.0, 2.0)

    def ground(p):
        return map_coordinates(h, [(p[:, 1] + half) / cell, (p[:, 0] + half) / cell], order=1, mode="nearest")

    els = osm("ch_osm")
    rails, tunnels, houses = [], [], []
    river = None
    for b in els:
        t = b.get("tags", {})
        if "geometry" not in b:
            continue
        p = f.line(b["geometry"])
        if t.get("railway") == "narrow_gauge":
            inside = np.abs(p).max(1) < half - 6
            if inside.sum() > 1:
                (tunnels if t.get("tunnel") else rails).append({"id": b["id"], "bridge": bool(t.get("bridge")), "p": r1(p[inside]), "y": r1(ground(p[inside]))})
        elif t.get("waterway") == "river":
            p = p[np.abs(p).max(1) < half + 200]
            river = r1(p)
        elif "building" in t and np.abs(p).max() < half - 12 and len(p) > 3:
            area, c, u, v, yaw = box_of(p)
            if area > 14:
                houses.append(r1(c) + r1([u, v]) + [round(float(yaw), 2), round(float(min(3.5 + area**0.5 * 0.35, 9)), 1)])
    woods = [r1(thin(f.line(b["geometry"]), 2.0)) for b in osm("ch_wood") if b["tags"].get("natural") == "wood" or b["tags"].get("landuse") == "forest"]
    out = {"rails": rails, "tunnels": tunnels, "river": river, "houses": houses, "roads": roads(els, f, half), "woods": woods}
    (OUT / "Landwasser.json").write_text(json.dumps(out, separators=(",", ":")))
    print("Landwasser: rails", len(rails), "tunnels", len(tunnels), "houses", len(houses), "woods", len(woods))


def petra():
    f = Frame(32636, 736000.0, 3357150.0)
    tif = next((SRC / "jo_dem").glob("*.tif"))
    x, z = grid(1000.0, 20.0)
    write_hgt("Petra.hgt", copernicus(tif, f, x, z, 30, 35) - 870.0, -1000.0, -1000.0, 20.0, 0.25)
    X, Z = grid(4950.0, 150.0)
    write_hgt("Petra_far.hgt", copernicus(tif, f, X, Z, 30, 35) - 870.0, -4950.0, -4950.0, 150.0, 1.0)
    els = {e["id"]: e for e in osm("jo_osm")}
    siq = [f.line(els[i]["geometry"]) for i in (35202567, 659361292, 1066887985, 35049641)]
    out = {
        "siq": r1(np.vstack([siq[0]] + [s[1:] for s in siq[1:]])),
        "walls": [r1(f.line(e["geometry"])) for e in els.values() if e.get("tags", {}).get("natural") == "cliff"],
        "roads": roads(els.values(), f, 1000.0, {"track": 3.5, "path": 1.8, "footway": 2.0, "steps": 2.0}),
        "wadis": [r1(thin(f.line(e["geometry"]))) for e in els.values() if e.get("tags", {}).get("waterway") == "stream"],
        "tombs": [[e["tags"].get("name:en", e["tags"].get("name", ""))] + r1(f.line(e.get("geometry") or [e]).mean(0)) for e in els.values() if e.get("tags", {}).get("historic") == "tomb"],
        "theatre": r1(f.line(els[41022807]["geometry"])),
    }
    (OUT / "Petra.json").write_text(json.dumps(out, separators=(",", ":")))
    print("Petra: walls", len(out["walls"]), "tombs", len(out["tombs"]))


def lgb(f, half, cell):
    """Ground, surface and aerial colours of Brandenburg on the map's grid."""
    es, ns = (416, 417, 418), (5816, 5815, 5814)

    def picture(e, n):
        import io
        from PIL import Image

        Image.MAX_IMAGE_PIXELS = None
        return np.asarray(Image.open(io.BytesIO((SRC / f"bb/dop_33{e}-{n}.jpg").read_bytes())).convert("RGB").resize((500, 500), Image.BOX)).astype(np.float32)

    def surface(e, n):
        a = tifffile.imread(SRC / f"bb/bdom_33{e}-{n}.tif").astype(np.float32)
        return a.reshape(1000, 5, 1000, 5).max((1, 3))

    x, z = grid(half, cell)
    e, n = f.en(x, z)
    out = []
    for read, m in ((lambda e, n: tifffile.imread(SRC / f"bb/dgm_33{e}-{n}.tif").astype(np.float32), 1.0), (surface, 1.0), (picture, 2.0)):
        a = np.vstack([np.hstack([read(i, j) for i in es]) for j in ns])
        at = [(5817000 - n) / m - 0.5, (e - 416000) / m - 0.5]
        out.append(map_coordinates(a, at, order=1, mode="nearest") if a.ndim == 2 else np.stack([map_coordinates(a[..., k], at, order=1, mode="nearest") for k in range(3)], -1))
    return out


def rudersdorf():
    import xml.etree.ElementTree as ET
    from scipy.ndimage import label

    turn = np.radians(10.5)
    f = Frame(25833, 417800.0, 5815560.0, (np.sin(turn), np.cos(turn)))
    half, cell, zero, level = 864.0, 2.0, 36.0, -1.54
    t, s, c = lgb(f, half, cell)
    t, s = t - zero, s - zero
    x, z = grid(half, cell)
    # the canal is flat in the survey: give it a bed
    water = np.abs(t - level) < 0.05
    parts, _ = label(water)
    size = np.bincount(parts.ravel())
    water = (parts > 0) & (size[parts] > 1500)
    d = distance_transform_edt(water) * cell
    # the quarry lies far below the water, other hollows get dry ground
    parts, _ = label((t < level + 0.4) & ~water)
    deep = np.zeros(parts.max() + 1, bool)
    deep[np.unique(parts[t < -12.0])] = True
    deep[0] = False
    quarry = deep[parts]
    h = np.where(water, level - 0.5 - np.minimum(d * 0.16, 3.0), np.where(quarry, t, np.maximum(t, level + 0.4)))
    write_hgt("RudersdorfWorks.hgt", h, -half, -half, cell, 0.15)
    rects = [(-half, half, -half, -215.0), (-half, 300.0, -215.0, 0.0), (-half, -440.0, 0.0, half)]
    left = water.copy()
    for a, b, p, q in rects:
        r = (x >= a) & (x <= b) & (z >= p) & (z <= q)
        assert not (r & quarry).any(), (a, b, p, q, x[r & quarry].min(), z[r & quarry].min())
        left &= ~r
    print("water outside the rectangles:", left.sum(), np.c_[x[left], z[left]].min(0), np.c_[x[left], z[left]].max(0))
    # what is bare ground: from the aerial photo, coarse
    lum, green = c.mean(-1), (2 * c[..., 1] - c[..., 0] - c[..., 2]) / (c.sum(-1) + 1.0)
    bare = np.clip((0.045 - green) / 0.05, 0, 1) * np.clip((lum - 75) / 35, 0, 1)
    tall = (s - t) > 3.0
    bare = gaussian_filter(np.where(tall & ~quarry, 0.0, bare), 0.9)[::2, ::2]
    write_hgt("RudersdorfWorks_bare.hgt", np.round(bare * 5) / 5, -half, -half, 2 * cell, 0.2)
    X, Z = grid(4950.0, 150.0)
    far = copernicus(next((SRC / "bb_dem").glob("*.tif")), f, X, Z, 52, 13) - zero
    write_hgt("RudersdorfWorks_far.hgt", far, -4950.0, -4950.0, 150.0, 0.5)

    houses, mask = [], np.zeros(h.shape, bool)
    for path in sorted((SRC / "bb").glob("lod2_*_geb.gml")):
        for b in ET.parse(path).getroot().iter():
            if not b.tag.endswith("}Building"):
                continue
            pos = [np.array(e.text.split(), float).reshape(-1, 3) for g in b.iter() if g.tag.endswith("}GroundSurface") for e in g.iter() if e.tag.endswith("}posList")]
            tall_ = [float(e.text) for e in b.iter() if e.tag.endswith("}measuredHeight")]
            roof = [e.text for e in b.iter() if e.tag.endswith("}roofType")]
            if not pos or not tall_:
                continue
            q = max(pos, key=len)[:, :2] - f.c
            q = np.stack([q @ f.r, -(q @ f.f)], 1)
            if np.abs(q).max() > half - 12:
                continue
            box = box_of(q)
            if box is None:
                continue
            area, m, a, w, yaw = box
            # the works themselves and the museum's kilns are made by hand
            if -165 < m[0] < 142 and -130 < m[1] < 118 or -130 < m[0] < 20 and 150 < m[1] < 215:
                continue
            i, j, r = int((m[0] + half) / cell), int((m[1] + half) / cell), int(max(a, w) / cell) + 1
            mask[max(j - r, 0) : j + r + 1, max(i - r, 0) : i + r + 1] = True
            if area > 30:
                houses.append(r1(m) + r1([a, w]) + [round(float(yaw), 2), round(max(tall_), 1), int(roof[:1] == ["1000"])])
    skip = mask | water | (h < level + 0.6)
    tr = trees_from(t, s, -half, -half, cell, skip, 4.0, 3)
    # closed woods have few separate tops: fill the canopy between them
    canopy = np.where(skip, 0.0, np.clip(s - t, 0, 40))
    free = np.ones(h.shape, bool)
    for i, j in zip(tr[0::3], tr[1::3]):
        free[int((j + half) / cell), int((i + half) / cell)] = False
    gap = distance_transform_edt(free) * cell
    rng = np.random.default_rng(12)
    for j, i in rng.permutation(np.argwhere(canopy > 5.0)):
        if gap[j, i] > 7.0:
            tr += [int(i * cell - half), int(j * cell - half), int(min(canopy[j, i], 28))]
            a, b, c, d = max(j - 4, 0), j + 5, max(i - 4, 0), i + 5
            y, x_ = np.mgrid[a : min(b, 865), c : min(d, 865)]
            gap[a:b, c:d] = np.minimum(gap[a:b, c:d], np.hypot(y - j, x_ - i) * cell)
    els = osm("bb_osm")
    keep = dict(ROAD, track=3.2)
    for k in ("path", "footway", "steps", "cycleway"):
        keep.pop(k)
    rails = []
    for e in els:
        if e.get("tags", {}).get("railway") in ("rail", "disused", "abandoned", "light_rail", "tram") and "geometry" in e:
            p = f.line(e["geometry"])
            p = p[np.abs(p).max(1) < half - 4]
            if len(p) > 1:
                rails.append([int("bridge" in e["tags"])] + r1(thin(p, 0.3)))
    out = {"houses": houses, "roads": roads(els, f, half, keep), "rails": rails, "water": [list(r) for r in rects], "trees": tr}
    (OUT / "RudersdorfWorks.json").write_text(json.dumps(out, separators=(",", ":")))
    print("Rudersdorf: houses", len(houses), "trees", len(tr) // 3, "rails", len(rails), "roads", len(out["roads"]))


for make in (etretat, landwasser, petra, rudersdorf):
    if len(sys.argv) < 4 or make.__name__ in sys.argv[3:]:
        make()
