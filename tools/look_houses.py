#!/usr/bin/env python3
"""Houses of a place in Switzerland for a map of the modern look, out of
swissBUILDINGS3D 3.0 of swisstopo (open data, docs/LOOK.md), as CityGML.

Usage: python3 -I tools/look_houses.py <file.gml> <folder of look_fetch.py> <repository>/data/places <name> <height that becomes 0>
Adds `houses` to <name>.json: for each one its roof as triangles and its walls
as [x, z, x, z, foot, then along the top: how far along, height, ...] (seen
from outside from left to right).
Everything in centimetres around `at` [x, z, y] in metres.
"""
import json
import re
import sys
from pathlib import Path

import numpy as np

GML, SRC, OUT, NAME, Y0 = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3]), sys.argv[4], float(sys.argv[5])
P = json.loads((SRC / "place.json").read_text())
HALF = 500.0
RING = re.compile(r"<gml:posList[^>]*>([^<]+)</gml:posList>")
PART = re.compile(r"<bldg:(RoofSurface|WallSurface|GroundSurface)\b.*?</bldg:\1>", re.S)


def rings(text):
    for m in RING.finditer(text):
        a = np.array(m[1].split(), float).reshape(-1, 3)[:-1]
        yield np.stack([a[:, 0] - P["e"], a[:, 2] - Y0, P["n"] - a[:, 1]], 1)


def section(p, x):
    """Heights where the outline p [(s, y)] is crossed at s = x, in pairs."""
    ys = []
    for (a, b), (c, d) in zip(p, np.roll(p, -1, 0)):
        if (a < x) != (c < x):
            ys.append(b + (d - b) * (x - a) / (c - a))
    ys.sort()
    return list(zip(ys[::2], ys[1::2]))


def joined(spans):
    out = []
    for a, b in sorted(spans):
        if out and a < out[-1][1] + 0.12:
            out[-1][1] = max(out[-1][1], b)
        else:
            out.append([a, b])
    return out


def walls(polys, ground):
    """The survey cuts walls into pieces that lie over each other: what
    they cover together in one plane becomes walls again."""
    planes = []
    for p in polys:
        n = np.zeros(3)
        for a, b in zip(p, np.roll(p, -1, 0)):
            n += np.cross(a, b)
        n[1] = 0
        if np.linalg.norm(n) < 0.02:
            continue
        n /= np.linalg.norm(n)
        for q in planes:
            if q[0] @ n > 0.99 and np.abs(p @ q[0] - q[1]).max() < 0.15:
                q[2].append(p)
                break
        else:
            planes.append([n, n @ p.mean(0), [p]])
    for n, d, ps in planes:
        u = np.array([n[2], 0, -n[0]])
        ps = [np.stack([p @ u, p[:, 1]], 1) for p in ps]
        cuts = []
        for x in sorted(np.concatenate([p[:, 0] for p in ps])):
            if not cuts or x > cuts[-1] + 0.06:
                cuts.append(x)
        open_ = []
        done = []
        for x0, x1 in zip(cuts, cuts[1:]):
            e = min(0.02, (x1 - x0) * 0.2)
            a, b = (joined([s for p in ps for s in section(p, x)]) for x in (x0 + e, x1 - e))
            now = []
            if len(a) == len(b):
                for (f0, t0), (f1, t1) in zip(a, b):
                    if max(t0 - f0, t1 - f1) < 0.15:
                        continue
                    f = min(f0, f1)
                    w = next((w for w in open_ if abs(w["top"][-1][1] - t0) < 0.12 and (abs(w["foot"] - f) < 0.3 or max(w["foot"], f) < ground + 0.5)), None)
                    if w:
                        open_.remove(w)
                        w["foot"] = min(w["foot"], f)
                        w["top"].append((x1, t1))
                    else:
                        w = {"foot": f, "top": [(x0, t0), (x1, t1)]}
                    now.append(w)
            done += open_
            open_ = now
        for w in done + open_:
            top = [w["top"][0]]
            for k in range(1, len(w["top"]) - 1):
                (a, b), (c, e), (g, h) = top[-1], w["top"][k], w["top"][k + 1]
                if abs(b + (h - b) * (c - a) / (g - a) - e) > 0.05:
                    top.append((c, e))
            top.append(w["top"][-1])
            s0, s1 = top[0][0], top[-1][0]
            if s1 - s0 < 0.12:
                continue
            a, b = n * d + u * s0, n * d + u * s1
            yield [a[0], a[2], b[0], b[2], w["foot"]] + [v for s, y in top for v in (s - s0, y)]


out, seen = [], set()
text = open(GML, encoding="utf-8").read()
for m in re.finditer(r"<bldg:Building gml:id.*?</bldg:Building>", text, re.S):
    part = {"RoofSurface": [], "WallSurface": [], "GroundSurface": []}
    first = next(rings(m[0]), None)
    if first is None or np.abs(first[0, [0, 2]]).max() > HALF:
        continue
    for q in PART.finditer(m[0]):
        part[q[1]].extend(rings(q[0]))
    roof = part["RoofSurface"]
    if not roof or any(len(r) != 3 for r in roof):
        print("left out", len(roof), "pieces of roof")
        continue
    every = np.vstack(roof + part["WallSurface"])
    lo, hi = every.min(0), every.max(0)
    if np.abs([lo[0], lo[2], hi[0], hi[2]]).max() > HALF or np.prod((hi - lo)[[0, 2]]) < 12:
        continue
    at = np.round([(lo[0] + hi[0]) / 2, (lo[2] + hi[2]) / 2, (part["GroundSurface"] or [every])[0][:, 1].min()], 1)
    if tuple(at) in seen:
        continue
    seen.add(tuple(at))
    o = np.array([at[0], at[2], at[1]])
    cm = lambda v: [int(round(x * 100)) for x in v]
    ground = max([r[:, 1].max() for r in part["GroundSurface"]], default=at[2])
    ws = []
    for w in walls(part["WallSurface"], ground):
        w = np.array(w) - np.array([o[0], o[2], o[0], o[2], o[1]] + [0, o[1]] * ((len(w) - 5) // 2))
        ws.append(cm(w))
    out.append({"at": at.tolist(), "roof": [cm((r - o).ravel()) for r in roof], "walls": ws})
f = OUT / f"{NAME}.json"
j = json.loads(f.read_text()) if f.exists() else {}
j["houses"] = out
f.write_text(json.dumps(j, separators=(",", ":")))
print(len(out), "houses,", sum(len(h["roof"]) for h in out), "triangles of roof,", sum(len(h["walls"]) for h in out), "walls,", f.stat().st_size // 1000, "kB")
