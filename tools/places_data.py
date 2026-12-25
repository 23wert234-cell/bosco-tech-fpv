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
  oder/<kind>_33<E>-<N>/*  LGB Brandenburg again, kinds dgm, bdom, dop, lod2,
                       tiles 478/479 x 5778/5779/5780, dop 480 too
  oder/osm/osm.json, oder/dem/*.tif           as above
  paris_{mnt,mns}/{mnt,mns}.bil               IGN LiDAR HD, 2500 x 2500 at 1 m,
                       EPSG:2154, BBOX 647096,6860903,649596,6863403
  paris_bd/b{0,5000}.json                     BD TOPO buildings there (GeoJSON)
  paris_osm/osm.json                          as above
  paris_wide/mnt.bil   IGN ground, 1400 x 1400 at 10 m, BBOX 641346,6855153,
                       655346,6869153; there too water.json (BD TOPO waters),
                       tall.json (buildings over 48 m), r*.json (buildings of
                       645646,6859453,651046,6864853) and green.json (parks
                       and woods, Overpass)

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


def osm(d, name="osm.json"):
    return json.loads((SRC / d / name).read_text())["elements"]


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


def oder():
    import xml.etree.ElementTree as ET
    from PIL import Image, ImageDraw
    from scipy.ndimage import binary_opening, label, uniform_filter

    Image.MAX_IMAGE_PIXELS = None
    turn = np.radians(7.2)
    f = Frame(25833, 479540.0, 5779745.0, (np.sin(turn), np.cos(turn)))
    half, cell, zero, level = 864.0, 2.0, 30.0, -1.75
    x, z = grid(half, cell)
    e, n = f.en(x, z)

    def tiles(kind, es, m, read):
        a = np.vstack([np.hstack([read(next(p for p in sorted((SRC / f"oder/{kind}_33{i}-{j}").iterdir()) if p.suffix in (".tif", ".jpg"))) for i in es]) for j in (5780, 5779, 5778)])
        at = [(5781000 - n) / m - 0.5, (e - es[0] * 1000) / m - 0.5]
        return map_coordinates(a, at, order=1, mode="nearest") if a.ndim == 2 else np.stack([map_coordinates(a[..., k], at, order=1, mode="nearest") for k in range(3)], -1)

    def picture(p):
        return np.asarray(Image.open(p).convert("RGB").resize((500, 500), Image.BOX)).astype(np.float32)

    t = tiles("dgm", (478, 479), 1.0, lambda p: tifffile.imread(p).astype(np.float32)) - zero
    s = tiles("bdom", (478, 479), 1.0, lambda p: tifffile.imread(p).astype(np.float32).reshape(1000, 5, 1000, 5).max((1, 3))) - zero
    c = tiles("dop", (478, 479, 480), 2.0, picture)
    # the survey ends at the tile's edge, a little beyond the river
    far_side = e > 479996
    els = osm("oder/osm")

    def raster(tags, width=0):
        im = Image.new("L", (865, 865))
        d = ImageDraw.Draw(im)
        for el in els:
            if not any(el.get("tags", {}).get(k) in v for k, v in tags.items()):
                continue
            for g in [el["geometry"]] if "geometry" in el else [m["geometry"] for m in el.get("members", []) if m.get("role") == "outer" and "geometry" in m]:
                q = [tuple(v) for v in (f.line(g) + half) / cell]
                if len(q) > 2 and not width:
                    d.polygon(q, fill=1)
                elif width:
                    d.line(q, fill=1, width=width)
        return np.asarray(im) > 0

    # Poland: heights of the satellite radar model, too coarse for its dike
    dem = next((SRC / "oder/dem").glob("*.tif"))
    wide = gaussian_filter(copernicus(dem, f, x, z, 52, 14), 12) - zero
    edge = np.where(far_side, np.nan, t)
    flood = float(np.nanmedian(edge[(e > 479900) & ~far_side]))
    # the radar sees reeds and trees: keep its shape, not its level
    bias = float(np.median(wide[(e > 479900) & ~far_side])) - flood
    p2 = np.clip(wide - bias, level + 0.5, 3.0)
    print("Polish bank: survey", round(flood, 2), "radar higher by", round(bias, 2))
    d = distance_transform_edt(far_side) * cell
    near = distance_transform_edt(far_side, return_indices=True)[1]
    at_edge = t[near[0], near[1]]
    k = np.clip(d / 90.0, 0, 1)
    h = np.where(far_side, at_edge * (1 - k) + p2 * k, t)
    # its dike, drawn after the photograph; as high as where the survey meets it
    dike = np.array([(405, -864), (518, -609), (591, -418), (673, -173), (696, 9), (691, 227), (673, 390), (631, 554), (573, 745), (556, 864)], float)
    im = Image.new("L", (865, 865))
    ImageDraw.Draw(im).line([tuple(v) for v in (dike + half) / cell], fill=1)
    off = distance_transform_edt(np.asarray(im) == 0) * cell
    end = (z > 700) & ~far_side & (off < 30)
    crown = float(t[end].max()) if end.any() else 2.6
    print("dike in the east", round(crown, 2))
    h = np.where(far_side, np.maximum(h, crown - np.maximum(off - 2.5, 0) / 3.0), h)
    # ---- water: level in the survey and next to the river, or mapped ----
    lum, green = c.mean(-1), (2 * c[..., 1] - c[..., 0] - c[..., 2]) / (c.sum(-1) + 1.0)

    def rough(a):
        return np.sqrt(np.maximum(uniform_filter(a * a, 5) - uniform_filter(a, 5) ** 2, 0))

    def large(m, least):
        parts, _ = label(m)
        size = np.bincount(parts.ravel())
        return (parts > 0) & (size[parts] > least)

    flat = (rough(t.astype(float)) < 0.03) & (t < -1.3) & ~far_side
    parts, _ = label(flat)
    river = parts == parts[432, 567]
    beside = distance_transform_edt(~river) * cell < 30
    mapped = raster({"natural": ("water",)})
    # the old arm in the north is only in the photograph
    arm = far_side & (rough(lum.astype(float)) < 1.6) & (lum < 92) & (green < 0.085) & (x < 660) & (z < 60)
    water = river | (flat & beside & (x > 100 - np.maximum(z - 150, 0) * 0.75)) | (mapped & (h < 0.5)) | (binary_opening(arm, iterations=2) & (x > 400))
    water = large(water, 60)
    d = distance_transform_edt(water) * cell
    h = np.where(water, level - 0.45 - np.minimum(d * 0.12, 3.0), np.maximum(h, level + 0.4))
    write_hgt("OderPowerhouse.hgt", h, -half, -half, cell, 0.15)
    # slabs of water in bands along the bend
    rects = []
    for a in np.arange(-half, half, 216.0):
        r = water & (z >= a) & (z <= a + 216)
        rects.append([float(max(x[r].min() - 6, -half)), float(min(x[r].max() + 6, half)), float(a), float(a + 216)])
    print("water", int(water.sum() * cell * cell), "m2", rects)
    tall = (s - t > 3.0) & ~far_side
    bare = np.clip((0.035 - green) / 0.05, 0, 1) * np.clip((lum - 85) / 35, 0, 1)
    bare = gaussian_filter(np.where(tall | water, 0.0, bare), 0.9)[::2, ::2]
    write_hgt("OderPowerhouse_bare.hgt", np.round(bare * 5) / 5, -half, -half, 2 * cell, 0.2)
    X, Z = grid(4950.0, 150.0)
    write_hgt("OderPowerhouse_far.hgt", copernicus(dem, f, X, Z, 52, 14) - zero - 1.0, -4950.0, -4950.0, 150.0, 0.5)

    houses, mask = [], np.zeros(h.shape, bool)

    def put(q, tall_, flat_, least):
        box = box_of(q)
        if box is None or np.abs(q).max() > half - 12:
            return
        area, m, a, w, yaw = box
        # the works are made by hand
        if -115 < m[0] < 60 and -45 < m[1] < 145:
            return
        i, j, r = int((m[0] + half) / cell), int((m[1] + half) / cell), int(max(a, w) / cell) + 1
        mask[max(j - r, 0) : j + r + 1, max(i - r, 0) : i + r + 1] = True
        if area > least:
            houses.append(r1(m) + r1([a, w]) + [round(float(yaw), 2), round(tall_, 1), flat_])

    for path in sorted((SRC / "oder").glob("lod2_*/*_geb.gml")):
        for b in ET.parse(path).getroot().iter():
            if not b.tag.endswith("}Building"):
                continue
            pos = [np.array(v.text.split(), float).reshape(-1, 3) for g in b.iter() if g.tag.endswith("}GroundSurface") for v in g.iter() if v.tag.endswith("}posList")]
            tall_ = [float(v.text) for v in b.iter() if v.tag.endswith("}measuredHeight")]
            roof = [v.text for v in b.iter() if v.tag.endswith("}roofType")]
            if pos and tall_:
                q = max(pos, key=len)[:, :2] - f.c
                put(np.stack([q @ f.r, -(q @ f.f)], 1), max(tall_), int(roof[:1] == ["1000"]), 18)
    known = len(houses)
    # beyond the river only the outlines are known: barns 6 m, houses 5 m
    for el in els:
        if "building" in el.get("tags", {}) and "geometry" in el:
            q = f.line(el["geometry"])
            if q[:, 0].min() > 400:
                put(q, 6.0 if np.ptp(q, 0).max() > 30 else 5.0, 0, 18)
    dry = distance_transform_edt(~water) * cell
    skip = mask | (dry < 4) | far_side
    tr = trees_from(t, s, -half, -half, cell, skip, 4.0, 3)
    canopy = np.where(skip, 0.0, np.clip(s - t, 0, 40))
    # there the photograph shows where trees stand, not how tall they are
    dark = far_side & (lum < 84) & (rough(lum.astype(float)) > 4.0) & (green > 0.1) & ~mask & (dry > 6)
    canopy = np.where(dark, 9.0, canopy)
    free = np.ones(h.shape, bool)
    for i, j in zip(tr[0::3], tr[1::3]):
        free[int((j + half) / cell), int((i + half) / cell)] = False
    gap = distance_transform_edt(free) * cell
    rng = np.random.default_rng(12)
    for j, i in rng.permutation(np.argwhere(canopy > 5.0)):
        if gap[j, i] > 7.0:
            tr += [int(i * cell - half), int(j * cell - half), int(min(canopy[j, i], 28) * (rng.uniform(0.6, 1.2) if far_side[j, i] else 1))]
            a, b, k, l = max(j - 4, 0), j + 5, max(i - 4, 0), i + 5
            y, x_ = np.mgrid[a : min(b, 865), k : min(l, 865)]
            gap[a:b, k:l] = np.minimum(gap[a:b, k:l], np.hypot(y - j, x_ - i) * cell)
    keep = dict(ROAD, track=3.0)
    for k in ("footway", "steps", "cycleway"):
        keep.pop(k)
    out = {"houses": houses, "roads": roads(els, f, half, keep), "water": rects, "trees": tr}
    (OUT / "OderPowerhouse.json").write_text(json.dumps(out, separators=(",", ":")))
    print("Oder: houses", known, "+", len(houses) - known, "trees", len(tr) // 3, "of them beyond", int(sum(far_side[int((b + half) / cell), int((a + half) / cell)] for a, b in zip(tr[0::3], tr[1::3]))), "roads", len(out["roads"]))


def paris():
    from PIL import Image, ImageDraw
    from scipy.ndimage import label, median_filter

    # the axis of the Champ de Mars runs along z, the tower stands at (0, -150)
    turn = np.radians(314.75)
    ahead = np.array([np.sin(turn), np.cos(turn)])
    mid = np.array([648237.22, 6862256.15]) - ahead * 150
    f = Frame(2154, *mid, ahead)
    half, cell, zero, level = 864.0, 4.0, 33.9, -7.05
    raw = {k: np.fromfile(SRC / f"paris_{k}/{k}.bil", "<f4").reshape(2500, 2500) - zero for k in ("mnt", "mns")}

    def survey(k, x, z):
        e, n = f.en(np.asarray(x, float), np.asarray(z, float))
        return map_coordinates(raw[k], [6863403 - n - 0.5, e - 647096 - 0.5], order=1, mode="nearest")

    wide = np.fromfile(SRC / "paris_wide/mnt.bil", "<f4").reshape(1400, 1400) - zero

    def country(x, z):
        e, n = f.en(np.asarray(x, float), np.asarray(z, float))
        return map_coordinates(wide, [(6869153 - n) / 10 - 0.5, (e - 641346) / 10 - 0.5], order=1, mode="nearest")

    def flat(ring):
        p = np.array(ring, float)[:, :2] - f.c
        return np.stack([p @ f.r, -(p @ f.f)], 1)

    def rings(g):
        return [[flat(r) for r in p] for p in (g["coordinates"] if g["type"] == "MultiPolygon" else [g["coordinates"]])]

    def features(name):
        return json.loads((SRC / name).read_text())["features"]

    def area(p):
        return 0.5 * float((p[:-1, 0] * p[1:, 1] - p[:-1, 1] * p[1:, 0]).sum())

    def raster(polys, reach, size, mode="L"):
        """Polygons (with holes) as numbers on a square picture."""
        im = Image.new(mode, (size, size))
        d = ImageDraw.Draw(im)
        for value, rs in polys:
            for k, r in enumerate(rs):
                d.polygon([tuple((q + reach) * size / (2 * reach)) for q in r], fill=0 if k else value)
        return np.asarray(im)

    # ---- the river, its quays and the ground ----
    river = [p for w in features("paris_wide/water.json") if w["properties"].get("nature") == "Ecoulement naturel" for p in rings(w["geometry"])]
    x, z = grid(half, cell)
    h = gaussian_filter(survey("mnt", *grid(half, 2.0)), 0.6)[::2, ::2]
    wet = raster([(1, p) for p in river], half + 2, 1732)[2:1731:4, 2:1731:4][: h.shape[0], : h.shape[1]] > 0
    h = np.where(wet, level - 3.0, np.maximum(h, level + 0.8))
    edges, walls = [], []

    def chain(points, out):
        """[x, z, foot, top, height at the back, depth] for every point; land lies to the left"""
        if len(points) > 1:
            out.append([round(float(v), 1) for p in points for v in p])

    for p in river:
        for r in p:
            r = r if area(r) > 0 else r[::-1]
            r = r[::-1] if r is not p[0] and len(r) != len(p[0]) else r
            s = np.r_[0, np.cumsum(np.hypot(*np.diff(r, axis=0).T))]
            at = np.arange(0, s[-1], 8.0)
            q = np.stack([np.interp(at, s, r[:, k]) for k in (0, 1)], 1)
            d = np.roll(q, -1, 0) - np.roll(q, 1, 0)
            d /= np.maximum(np.hypot(*d.T), 1e-6)[:, None]
            n = np.stack([d[:, 1], -d[:, 0]], 1)
            # away from the water
            probe = q + n * 3.0
            in_ = raster([(1, p_) for p_ in river], 1000.0, 2000)
            wetside = [in_[min(max(int(b + 1000), 0), 1999), min(max(int(a + 1000), 0), 1999)] > 0 for a, b in probe]
            if np.mean(np.array(wetside)[np.abs(q).max(1) < 990] if (np.abs(q).max(1) < 990).any() else [0]) > 0.5:
                n = -n
            keep = np.abs(q).max(1) < half + 6
            if not keep.any():
                continue
            t = np.arange(0.0, 80.0, 0.5)
            prof = survey("mnt", q[:, 0, None] + n[:, 0, None] * t, q[:, 1, None] + n[:, 1, None] * t)
            top = np.maximum(np.median(prof[:, 4:9], 1), level + 0.9)
            top = median_filter(top, 5, mode="wrap")
            rise = prof[:, 7:] - prof[:, :-7]
            rise[:, :3] = 0
            rise = np.where(np.arange(rise.shape[1]) > 110, 0, rise)
            big = rise.max(1)
            place = (rise > np.maximum(big[:, None] * 0.75, 2.0)).argmax(1) * 0.5 + 1.75
            ok = big > 2.2
            place = np.where(ok, place, np.nan)
            smooth_ = np.array([np.nanmedian(np.take(place, range(k - 3, k + 4), mode="wrap")) if np.isfinite(np.take(place, range(k - 3, k + 4), mode="wrap")).sum() > 3 else np.nan for k in range(len(place))])
            depth = np.where(np.isfinite(smooth_), np.clip(smooth_ + 1.0, 2.0, 12.0), 12.0)
            at_ = lambda dist: np.array([np.interp(v, t, row) for v, row in zip(np.nan_to_num(dist, nan=0.0), prof)])
            run = []
            back = np.maximum(at_(depth - np.where(depth < 12, 2.8, 0)), level + 0.9)
            idx = [k for k in range(len(q))]
            first = next((k for k in idx if not keep[k]), 0)
            idx = idx[first:] + idx[:first]
            closed = keep.all()
            for k in idx + ([idx[0]] if closed else []):
                if keep[k]:
                    run.append([*q[k], level - 2.6, top[k], back[k], depth[k], *n[k]])
                elif run:
                    edges.append(run)
                    run = []
            if run:
                edges.append(run)
            run, w = [], []
            foot, crown, rear = at_(smooth_ - 2.6), at_(smooth_ + 2.6), at_(smooth_ + 12.0)
            for k in idx:
                good = keep[k] and np.isfinite(smooth_[k]) and crown[k] - foot[k] > 1.6
                c = q[k] + n[k] * np.nan_to_num(smooth_[k])
                if good and run and np.hypot(*(c - run[-1][:2])) > 16:
                    walls.append(run)
                    run = []
                if good:
                    run.append([*c, foot[k], crown[k], rear[k], 12.0, *n[k]])
                elif run:
                    walls.append(run)
                    run = []
            if run:
                walls.append(run)
    walls = [w for w in walls if len(w) > 3]
    # by the bridge steps and ramps hide the wall from the search
    walls.append([[a, -317.6 - 0.013 * (a + 70), -4.9, 2.7, 2.6, 12.0, 0.0, 1.0] for a in np.arange(-70.0, 64.0, 8.0)])

    def sink(run, reach):
        """Under a quay the coarse ground keeps to the level of its foot."""
        r = np.array(run)
        for a, b in zip(r[:-1], r[1:]):
            d = b[:2] - a[:2]
            u = ((x - a[0]) * d[0] + (z - a[1]) * d[1]) / max(d @ d, 1e-6)
            k = np.clip(u, 0, 1)
            n = a[6:8] + (b[6:8] - a[6:8])
            off = (x - a[0] - d[0] * k) * n[0] + (z - a[1] - d[1] * k) * n[1]
            dist = np.hypot(x - a[0] - d[0] * k, z - a[1] - d[1] * k)
            m = (dist < np.minimum(reach, 60)) & (off > -2.2)
            h[m] = np.minimum(h[m], (a[2] + (b[2] - a[2]) * k)[m] - 0.05)

    for w in walls:
        sink(w, 5.8)
    for e in edges:
        sink(e, 5.8)
    write_hgt("ParisSeine.hgt", h, -half, -half, cell, 0.1)

    def quay(run):
        # the way of the land says which side is front
        r = np.array(run)
        d = r[-1, :2] - r[0, :2] if len(r) < 3 else r[1, :2] - r[0, :2]
        if d[0] * r[0, 7] - d[1] * r[0, 6] < 0:
            r = r[::-1]
        return [round(float(v), 1) for v in r[:, :6].ravel()]

    # ---- far country, and a picture of what covers it ----
    X, Z = grid(6000.0, 150.0)
    far = country(X, Z)
    write_hgt("ParisSeine_far.hgt", far, -6000.0, -6000.0, 150.0, 0.5)
    green = []
    for e in osm("paris_wide", "green.json"):
        for g in [e["geometry"]] if "geometry" in e else [m["geometry"] for m in e.get("members", []) if m.get("role") == "outer" and "geometry" in m]:
            if len(g) > 3:
                green.append((255, [f.line(g)]))
    pic = [raster([(255, [np.array([[-6e3, -6e3], [6e3, -6e3], [6e3, 6e3], [-6e3, 6e3]])])], 6000.0, 2048), raster(green, 6000.0, 2048), raster([(255, p) for p in river], 6000.0, 2048)]
    Image.fromarray(np.stack(pic, -1)).resize((512, 512), Image.BOX).quantize(64).save(OUT / "ParisSeine_far.png", optimize=True)

    def clip(r, m):
        """The part of a ring inside of the map."""
        for ax, sg in ((0, 1), (0, -1), (1, 1), (1, -1)):
            out = []
            for a, b in zip(r, np.roll(r, -1, 0)):
                u, v = m - sg * a[ax], m - sg * b[ax]
                if u >= 0:
                    out.append(a)
                if (u >= 0) != (v >= 0):
                    out.append(a + (b - a) * u / (u - v))
            r = np.array(out)
            if len(r) < 3:
                return np.zeros((0, 2))
        return r

    # ---- buildings: eaves from BD TOPO, roofs from the laser survey ----
    made = []
    seen = set()
    for b in features("paris_bd/b0.json") + features("paris_bd/b5000.json"):
        t = b["properties"]
        if b["id"] in seen or t["nature"] in ("Tour, donjon",):
            continue
        seen.add(b["id"])
        for p in rings(b["geometry"]):
            r = thin(p[0], 0.45)[:-1] if len(p[0]) > 5 else p[0][:-1]
            if np.abs(r).max() > half - 2:
                r = clip(r, half - 2)
            if len(r) < 3 or np.ptp(r, 0).min() < 1:
                continue
            c = (r.min(0) + r.max(0)) / 2
            size = abs(area(np.vstack([r, r[:1]])))
            if size < 14 or t["nature"] == "Monument" and size < 40:
                continue
            lo, hi = r.min(0), r.max(0)
            gx, gz = np.meshgrid(np.arange(lo[0] + 0.5, hi[0], 1.0), np.arange(lo[1] + 0.5, hi[1], 1.0))
            im = Image.new("L", (gx.shape[1], gx.shape[0]))
            ImageDraw.Draw(im).polygon([tuple(q - lo - 0.5) for q in r], fill=1)
            m = np.asarray(im) > 0
            if m.sum() < 8:
                continue
            up = survey("mns", gx[m], gz[m])
            g = float(np.median(survey("mnt", r[:, 0], r[:, 1])))
            top = float(np.percentile(up, 82))
            # gone, or never higher than a hedge
            if np.percentile(up, 60) - g < 2.0:
                continue
            eave = g + t["hauteur"] if t["hauteur"] else top - 2.5
            if eave > top + 1.5 or top - eave > 14:
                eave = top - 0.5
            if np.abs(c - [0, -150]).max() < 80:
                # below the tower the laser saw its iron
                eave = g + min(t["hauteur"] or 4.0, 6.0)
                top = eave + 0.2
            year = int((t.get("date_d_apparition") or "0")[:4])
            tall = eave - g
            style = 0
            if t["nature"] in ("Eglise", "Chapelle") or size > 3000 and c[1] < -650 and abs(c[0]) < 460 or c[1] > 730 and abs(c[0]) < 270:
                style = 3
            elif np.hypot(c[0] - 360, c[1] + 180) < 130 and size > 1500:
                style = 4
            elif year >= 1948 or tall > 27.5 or size > 2600:
                style = 1
            elif tall < 8.5:
                style = 2
            holes = [thin(q, 0.8) for q in p[1:] if abs(area(q)) > 60]
            made.append({"p": r, "g": g, "eave": eave, "top": max(top, eave + 0.2), "style": style, "holes": holes, "size": size})
    # who stands where, half a metre to the dot: walls between two houses
    size = int(half * 4)
    im = Image.new("I", (size, size))
    d = ImageDraw.Draw(im)
    for k, b in enumerate(made):
        d.polygon([tuple((q + half) * 2 - 0.5) for q in b["p"]], fill=k + 1)
        for q in b["holes"]:
            d.polygon([tuple((v + half) * 2 - 0.5) for v in q], fill=0)
    who = np.asarray(im)

    def outer(p):
        return p if area(np.vstack([p, p[:1]])) > 0 else p[::-1]

    houses = []
    corners = 0
    for k, b in enumerate(made):
        p = outer(b["p"])
        for q in b["holes"]:
            # a cut from the nearest corner makes the ring one line
            q = outer(q[:-1])[::-1]
            dist = np.hypot(p[:, None, 0] - q[None, :, 0], p[:, None, 1] - q[None, :, 1])
            i, j = np.unravel_index(dist.argmin(), dist.shape)
            p = np.vstack([p[: i + 1], q[j:], q[: j + 1], p[i:]])
        low = []
        for a, c in zip(p, np.roll(p, -1, 0)):
            e = c - a
            n = np.hypot(*e)
            if n < 0.3:
                low.append(0)
                continue
            out = np.array([e[1], -e[0]]) / n * 0.8
            s = np.linspace(0.12, 0.88, max(int(n), 3))[:, None]
            at = ((a + e * s + out + half) * 2).astype(int).clip(0, size - 1)
            w = who[at[:, 1], at[:, 0]]
            if (w == 0).any() or (w == k + 1).mean() > 0.3:
                low.append(99 if (w == k + 1).mean() > 0.6 else 0)
            else:
                w = w[w != k + 1]
                low.append(max(int(min(min(made[i - 1]["eave"], made[i - 1]["top"]) for i in w) - b["g"]), 0))
        corners += len(p)
        # the way round the game wants it
        p, low = p[::-1], [low[(len(low) - 2 - i) % len(low)] for i in range(len(low))]
        houses.append([b["style"], round(b["g"], 1), round(b["eave"] - b["g"], 1), round(b["top"] - b["eave"], 1)] + r1(p) + low)

    # ---- the next streets, as blocks ----
    reach, dot = 1950.0, 4.0
    n = int(2 * reach / dot)
    tall = np.zeros((n, n), np.float32)
    seen, plain = set(), []
    for path in sorted((SRC / "paris_wide").glob("r*.json")):
        for b in json.loads(path.read_text())["features"]:
            if b["id"] in seen:
                continue
            seen.add(b["id"])
            for p in rings(b["geometry"]):
                if np.abs(p[0]).max(1).min() < reach and np.abs(p[0]).max() > half - 6:
                    plain.append((float(b["properties"].get("hauteur") or 9.0) + 2.0, [p[0]]))
    tall = raster(plain, reach, n, "F")
    X, Z = np.meshgrid(np.arange(n) * dot - reach + dot / 2, np.arange(n) * dot - reach + dot / 2)
    mask = (tall > 5) & (np.maximum(abs(X), abs(Z)) > half - 2)
    parts, count = label(mask)
    blocks = []
    for k in range(1, count + 1):
        jj, ii = np.nonzero(parts == k)
        if len(jj) * dot * dot < 300:
            continue
        cells = set(zip(ii.tolist(), jj.tolist()))
        nexts = {}
        for i, j in cells:
            for (di, dj), a, c in (((0, -1), (i, j), (i + 1, j)), ((1, 0), (i + 1, j), (i + 1, j + 1)), ((0, 1), (i + 1, j + 1), (i, j + 1)), ((-1, 0), (i, j + 1), (i, j))):
                if (i + di, j + dj) not in cells:
                    nexts.setdefault(a, []).append(c)
        a = min(nexts, key=lambda q: (q[1], q[0]))
        loop, q = [a], nexts[a].pop()
        while q != a and nexts.get(q):
            loop.append(q)
            q = nexts[q].pop()
        p = np.array(loop + [a], float) * dot - reach
        half_ = len(p) // 2
        p = np.vstack([thin(p[: half_ + 1], 4.0)[:-1], thin(p[half_:], 4.0)])[:-1]
        if len(p) > 2:
            blocks.append([round(float(np.median(tall[jj, ii][tall[jj, ii] > 0])))] + [round(float(v)) for v in outer(p)[::-1].ravel()])
    towers = []
    for b in features("paris_wide/tall.json"):
        for p in rings(b["geometry"]):
            box = box_of(p[0])
            if box and np.abs(box[1]).max() > reach and np.abs(box[1]).max() < 6000 and box[0] > 90:
                towers.append(r1(box[1]) + r1(box[2:4]) + [round(float(box[4]), 2), round(float(b["properties"]["hauteur"]))])

    # ---- what covers the ground ----
    els = osm("paris_osm")
    shapes, streets, basins = [], [], []
    # 0 asphalt, 1 paving, 2 gravel, 3 lawn
    order = {"park": 2, "garden": 3, "grass": 3, "flowerbed": 3, "scrub": 3, "wood": 3, "pitch": 1, "playground": 2, "village_green": 3, "recreation_ground": 2}
    for e in els:
        t = e.get("tags", {})
        kind = order.get(t.get("leisure"), order.get(t.get("landuse"), order.get(t.get("natural"))))
        gs = [e["geometry"]] if "geometry" in e else [m["geometry"] for m in e.get("members", []) if m.get("role") == "outer" and "geometry" in m]
        for g in gs:
            if len(g) < 4 or e["type"] == "node":
                continue
            p = f.line(g)
            if np.abs(p).max(1).min() > half or np.hypot(*(p[0] - p[-1])) > 0.5:
                continue
            a = abs(area(p))
            if t.get("natural") == "water" and np.abs(p).max() < half and 12 < a < 9000 and not (np.abs(p[:, 0]) > 120).any() | (p[:, 1] < -500).any() * 0:
                basins.append(r1(thin(p, 0.3)[:-1]))
            elif kind is not None and a > 12:
                shapes.append((-a, [kind] + r1(thin(p, 0.4)[:-1])))
            elif "highway" in t and t.get("area") == "yes" and a > 30:
                shapes.append((-a, [2 if t.get("surface") in ("compacted", "gravel", "fine_gravel") else 1] + r1(thin(p, 0.4)[:-1])))
    base = {"primary": (4, 2), "secondary": (3, 2), "tertiary": (2, 1), "residential": (2, 1), "unclassified": (2, 1), "living_street": (1, 1), "service": (1, 1)}
    for e in els:
        t = e.get("tags", {})
        way = t.get("highway")
        if "geometry" not in e or way is None or t.get("tunnel") or t.get("bridge") or t.get("indoor") or t.get("area") == "yes" or str(t.get("layer", "0")).startswith("-"):
            continue
        p = f.line(e["geometry"])
        if not (np.abs(p).max(1) < half).any():
            continue
        p = thin(p, 0.4)
        one = t.get("oneway") == "yes"
        if way in base:
            lanes = float(t.get("lanes", base[way][1 if one else 0]))
            streets.append([0, round(lanes * 3.0 + (0.6 if way == "service" else 3.4), 1)] + r1(p))
        elif way in ("pedestrian", "footway", "path", "steps") and t.get("footway") not in ("sidewalk", "crossing"):
            kind = 2 if t.get("surface") in ("compacted", "gravel", "fine_gravel", "ground", "dirt", "unpaved") else 0 if t.get("surface") == "asphalt" else 1
            streets.append([kind if kind else 4, 6.0 if way == "pedestrian" else 2.6] + r1(p))
    shapes = [s for _, s in sorted(shapes, key=lambda s: s[0])]

    # ---- trees: where OpenStreetMap has them, as tall as measured ----
    X, Z = grid(half, 2.0)
    t2, s2 = survey("mnt", X, Z), survey("mns", X, Z)
    canopy = np.clip(s2 - t2, 0, 40)
    high = maximum_filter(canopy, 3)
    # buildings with their edges, the river and the tower grow no trees
    shut = maximum_filter((who > 0)[1::4, 1::4], 3)
    skip = np.ones(canopy.shape, bool)
    skip[: shut.shape[0], : shut.shape[1]] = shut
    skip |= np.maximum(abs(X), abs(Z + 150)) < 66
    skip |= raster([(1, p) for p in river], half + 1, X.shape[0]) > 0
    skip |= (np.abs(X) < 80) & (Z > 560) & (Z < 712)
    # the water jets of the Trocadéro
    skip |= (np.abs(X) < 34) & (Z > -690) & (Z < -535)
    tr = []
    taken = np.ones(canopy.shape, bool)

    def plant(a, b, tall):
        tr.extend([round(a), round(b), int(round(min(tall, 28)))])
        taken[int(round((b + half) / 2)), int(round((a + half) / 2))] = False

    for e in els:
        if e["type"] == "node" and e.get("tags", {}).get("natural") == "tree":
            a, b = f.line([e])[0]
            if max(abs(a), abs(b)) > half - 6 or max(abs(a), abs(b + 150)) < 62:
                continue
            tall = high[int(round((b + half) / 2)), int(round((a + half) / 2))]
            plant(a, b, tall if 4 < tall < 28 else 6)
    known = len(tr) // 3
    gap = distance_transform_edt(taken) * 2.0
    more = trees_from(t2, s2, -half, -half, 2.0, skip | (gap < 7.0), 5.0, 5)
    for a, b, c in zip(more[0::3], more[1::3], more[2::3]):
        if max(abs(a), abs(b)) < half - 6:
            tr += [a, b, c]
    out = {"houses": houses, "quays": [quay(w) for w in walls], "banks": [quay(e) for e in edges if len(e) > 1], "blocks": blocks, "towers": towers,
           "shapes": shapes, "streets": streets, "basins": basins, "trees": tr}
    text = json.dumps(out, separators=(",", ":")).replace(".0,", ",").replace(".0]", "]")
    (OUT / "ParisSeine.json").write_text(text)
    print("Paris: houses", len(houses), "corners", corners, "quays", len(walls), len(edges), "blocks", len(blocks), "towers", len(towers), "shapes", len(shapes), "streets", len(streets), "basins", len(basins), "trees", known, len(tr) // 3,
          {k: len(json.dumps(v)) // 1000 for k, v in out.items()}, len(text) // 1000)


for make in (etretat, landwasser, petra, rudersdorf, oder, paris):
    if len(sys.argv) < 4 or make.__name__ in sys.argv[3:]:
        make()
