"""The multirotor classes: assets/models/<id>.baf and <id>_lo.baf.

    python tools/cad/multirotors.py [id ...]

Everything is drawn in "5 inch" millimetres, where every class has the hitbox
of the game: motors ARM from the centre, propeller plane HUB_Y up, propeller
radius R. Saving multiplies by the class's vis_scale, which gives real size.
Part names are explained in src/airframe.rs. `_lo` is the coarse version for
other players' aircraft: same parts, no small details.
"""
import math
import os
import re
import sys

import numpy as np
from build123d import (Circle, Polyline, Pos, SlotOverall, Text, chamfer, extrude, fillet, make_face)

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from baf import Baf

ARM, HUB_Y, R = 110.0, 31.0, 63.5
HUB_H = 3.5  # half height of a propeller hub
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../assets/models")
LO = False  # building the coarse version


# ---- meshes: (vertices n x 3, triangles m x 3), closed, facing outwards ----
def fix(v, t):
    v, t = np.asarray(v, float), np.asarray(t, int).reshape(-1, 3)
    a, b, c = v[t[:, 0]], v[t[:, 1]], v[t[:, 2]]
    return (v, t[:, ::-1]) if np.einsum("ij,ij->", a, np.cross(b, c)) < 0 else (v, t)


def cat(*ms):
    vs, ts, n = [], [], 0
    for v, t in ms:
        vs.append(v)
        ts.append(t + n)
        n += len(v)
    return np.concatenate(vs), np.concatenate(ts)


def rot(rx=0, ry=0, rz=0):
    (a, b, c) = (math.radians(q) for q in (rx, ry, rz))
    x = np.array([[1, 0, 0], [0, math.cos(a), -math.sin(a)], [0, math.sin(a), math.cos(a)]])
    y = np.array([[math.cos(b), 0, math.sin(b)], [0, 1, 0], [-math.sin(b), 0, math.cos(b)]])
    z = np.array([[math.cos(c), -math.sin(c), 0], [math.sin(c), math.cos(c), 0], [0, 0, 1]])
    return y @ x @ z


def mv(m, at=(0, 0, 0), rx=0, ry=0, rz=0, k=1.0):
    return m[0] * k @ rot(rx, ry, rz).T + np.asarray(at, float), m[1]


def b3(shape, tol=0.12, ang=0.45):
    vs, ts = shape.tessellate(tol, ang)
    return fix([(p.X, p.Y, p.Z) for p in vs], ts)


def lathe(pts, n, at=(0, 0, 0), rx=0, ry=0, rz=0):
    """(radius, y) outline around Y; closed when it starts and ends on the axis or repeats its first point."""
    n = max(6, round(n * 0.5)) if LO else n
    a = np.arange(n) * 2 * math.pi / n
    v = np.array([(r * math.cos(q), y, r * math.sin(q)) for r, y in pts for q in a])
    t = []
    for i in range(len(pts) - 1):
        for j in range(n):
            p, q = i * n + j, i * n + (j + 1) % n
            if pts[i][0] > 1e-6:
                t.append((p, q, p + n))
            if pts[i + 1][0] > 1e-6:
                t.append((q, q + n, p + n))
    return mv(fix(v, t), at, rx, ry, rz)


def cyl(r, h, n, at=(0, 0, 0), c=0.0, **k):
    """Upright cylinder standing on `at`, edges chamfered by c."""
    if c and not LO:
        return lathe([(0, 0), (r - c, 0), (r, c), (r, h - c), (r - c, h), (0, h)], n, at, **k)
    return lathe([(0, 0), (r, 0), (r, h), (0, h)], n, at, **k)


def box(w, h, d, at=(0, 0, 0), c=0.0, **k):
    """Box centred on `at`, all edges chamfered by c."""
    w, h, d = w / 2, h / 2, d / 2
    c = min(c, 0.7 * min(w, h, d))
    s = [(x, y, z) for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)]
    if not c or LO:
        v = [(x * w, y * h, z * d) for x, y, z in s]
        t = [(0, 1, 3), (0, 3, 2), (4, 6, 7), (4, 7, 5), (0, 4, 5), (0, 5, 1), (2, 3, 7), (2, 7, 6), (0, 2, 6), (0, 6, 4), (1, 5, 7), (1, 7, 3)]
        return mv(fix(v, t), at, **k)
    v, ix = [], {}
    for i, (x, y, z) in enumerate(s):
        for ax, p in enumerate([(x * w, y * (h - c), z * (d - c)), (x * (w - c), y * h, z * (d - c)), (x * (w - c), y * (h - c), z * d)]):
            ix[i, ax] = len(v)
            v.append(p)
    t = []

    def quad(p):  # every face of a convex body looks away from its centre
        q = np.array([v[i] for i in p])
        if np.dot(np.cross(q[1] - q[0], q[2] - q[0]), q.mean(0)) < 0:
            p = p[::-1]
        t.extend([(p[0], p[1], p[2])] + ([(p[0], p[2], p[3])] if len(p) == 4 else []))

    for ax, b in enumerate((4, 2, 1)):
        o = [q for q in (4, 2, 1) if q != b]
        for side in (0, b):
            quad([ix[side + q, ax] for q in (0, o[0], o[0] + o[1], o[1])])
    for i in range(8):
        quad([ix[i, 0], ix[i, 1], ix[i, 2]])
        for b, axes in ((4, (1, 2)), (2, (0, 2)), (1, (0, 1))):
            if not i & b:
                quad([ix[i, axes[0]], ix[i + b, axes[0]], ix[i + b, axes[1]], ix[i, axes[1]]])
    return mv((np.array(v), np.array(t)), at, **k)


def bezier(pts, n):
    """Smooth curve through the points (Catmull-Rom), n steps between two."""
    p = np.array([pts[0], *pts, pts[-1]], float)
    n = max(1, n // 2) if LO else n
    out = []
    for i in range(1, len(p) - 2):
        for q in np.arange(n) / n:
            a, b, c, d = p[i - 1:i + 3]
            out.append(0.5 * (2 * b + (c - a) * q + (2 * a - 5 * b + 4 * c - d) * q * q + (3 * b - a - 3 * c + d) * q ** 3))
    return out + [p[-1]]


def tube(path, r, n=6):
    """Round wire along a path."""
    n = 3 if LO else n
    p = np.array(path, float)
    d = np.gradient(p, axis=0)
    d /= np.linalg.norm(d, axis=1)[:, None]
    u = np.cross(d[0], (0.3, 0.9, 0.2) if abs(d[0][1]) < 0.9 else (1, 0, 0))
    v = []
    for q, w in zip(p, d):
        u = u - w * (u @ w)
        u /= np.linalg.norm(u)
        v += [q + r * (math.cos(a) * u + math.sin(a) * np.cross(w, u)) for a in np.arange(n) * 2 * math.pi / n]
    m, t = len(p), []
    for i in range(m - 1):
        for j in range(n):
            a, b = i * n + j, i * n + (j + 1) % n
            t += [(a, b, b + n), (a, b + n, a + n)]
    for j in range(1, n - 1):
        t += [(0, j + 1, j), ((m - 1) * n, (m - 1) * n + j, (m - 1) * n + j + 1)]
    return fix(v, t)


def loft(rings):
    """Closed skin over rings of equally many points; the ends are capped with fans."""
    n = len(rings[0])
    v = [tuple(p) for r in rings for p in r]
    t = []
    for i in range(len(rings) - 1):
        for j in range(n):
            a, b = i * n + j, i * n + (j + 1) % n
            t += [(a, b, b + n), (a, b + n, a + n)]
    e = (len(rings) - 1) * n
    for j in range(1, n - 1):
        t += [(0, j + 1, j), (e, e + j, e + j + 1)]
    return fix(v, t)


def shell(stations, th, n=16, ex=2.5):
    """Open-bottomed canopy skin: stations (z, base y, half width, height), nose first."""
    n = 8 if LO else n
    if LO:
        stations = stations[::2] + ([] if len(stations) % 2 else [stations[-1]])

    def arch(z, y0, w, h, o):
        w, h = w - o, h - o
        a = [math.pi * i / n for i in range(n + 1)]
        return [(math.copysign(abs(math.cos(q)) ** (2 / ex), math.cos(q)) * w, y0 + math.sin(q) ** (2 / ex) * h if 0 < i < n else y0, z) for i, q in enumerate(a)]

    rings = [arch(*s, 0) + arch(*s, th)[::-1] for s in stations]
    m, v, t = 2 * (n + 1), [p for r in rings for p in r], []
    for i in range(len(rings) - 1):
        for j in range(m):
            a, b = i * m + j, i * m + (j + 1) % m
            t += [(a, b, b + m), (a, b + m, a + m)]
    e = (len(rings) - 1) * m
    for j in range(n):  # rims between the outer and the inner skin
        a, b, c, d = j, j + 1, m - 2 - j, m - 1 - j
        t += [(a, c, b), (a, d, c), (e + a, e + b, e + c), (e + a, e + c, e + d)]
    return fix(v, t)


def outline(pts, r=0.0):
    f = make_face(Polyline(*pts, close=True))
    if r and not LO:
        try:
            f = fillet(f.vertices(), r)
        except Exception:
            print("  no fillet", pts[:3])
    return f


def plate(face, t, y, ch=0.5, cuts=(), holes=()):
    """Cut plate standing on height y; face and cuts in (x, z)."""
    if not LO:
        for c in cuts:
            face = face - c
        for x, z, r in holes:
            face = face - Pos(x, z) * Circle(r)
    s = extrude(face, t)
    if ch and not LO:
        # only the outer edge is chamfered, holes and windows stay sharp
        rim = [(round(q.center().X, 2), round(q.center().Y, 2)) for q in face.face().outer_wire().edges()]
        e = [q for q in s.edges() if abs(q.bounding_box().size.Z) < 1e-6 and (round(q.center().X, 2), round(q.center().Y, 2)) in rim]
        try:
            s = chamfer(e, ch)
        except Exception:
            print("  no chamfer")
    v, t = b3(s, 0.4, 0.9) if LO else b3(s, 0.25, 0.75)
    return fix(v[:, [0, 2, 1]] + (0, y, 0), t)


def sym(right):
    """Left-right symmetric outline from its right half, nose first."""
    return right + [(-x, z) for x, z in right[::-1]]


def text(s, size, at, flat=False, ry=90, rz=0, turn=1.2):
    """Lettering as faces only: on a side wall turned by ry, or flat, read from behind."""
    v, t = Text(s, font_size=size).tessellate(0.5, turn)
    v = np.array([(p.X, p.Y, p.Z) for p in v])
    t = np.array(t)
    a, b, c = v[t[0]]
    if np.cross(b - a, c - a)[2] < 0:
        t = t[:, ::-1]
    return mv((v, t), at, rx=-90 if flat else 0, ry=0 if flat else ry, rz=rz)


def screw(r, at, down=False, **k):
    """Button head with a hex socket."""
    m = lathe([(0, 0), (r, 0), (r * 0.86, r * 0.75), (r * 0.44, r * 0.9), (0, r * 0.4)], 8, at, rx=180 if down else 0, **k)
    return m[0], m[1][8:]  # the underside is never seen


def motor_angles(style):
    if style == 1:
        f, r = math.radians(62), math.radians(32)
        return [math.pi - f, math.pi + f, r, -r]
    return [math.pi / 4 + k * math.pi / 2 for k in range(4)]


# ---- the classes ----
# motor: bell diameter, height, bell slots, teeth; arm: width, thickness;
# ends: nose and tail (z) for each frame style; batt: width, height, length;
# lead: from the front of the battery to where its lead enters the frame
STD_BATT = [(33, 27, 58), (35, 32, 66), (38, 37, 72), (42, 42, 78)]
CLASSES = {
    "whoop65": dict(s=0.30, mah=300, kind="whoop", motor=(29, 23, 6, 9), arm=(9, 4), chord=1.05,
                    batt=[(34, 20, 88), (36, 23, 100), (38, 27, 108), (40, 31, 114)], lead=118),
    "whoop75": dict(s=0.36, mah=450, kind="whoop", motor=(30, 22, 8, 9), arm=(10, 4), chord=1.1,
                    batt=[(32, 24, 92), (34, 28, 104), (37, 32, 112), (40, 36, 118)], lead=122),
    "toothpick2": dict(s=0.44, mah=450, kind="pod", motor=(30, 19, 7, 9), arm=(9.5, 4.6), chord=0.95,
                       ends=[(-46, 40), (-62, 36), (-46, 40), (-56, 46)],
                       batt=[(30, 22, 62), (32, 25, 70), (34, 29, 76), (37, 33, 82)], lead=84),
    "cinewhoop25": dict(s=0.52, mah=550, kind="open", ducts=True, motor=(32, 18, 9, 12), arm=(12, 4.6), chord=1.15,
                        ends=[(-66, 60), (-84, 38), (-64, 60), (-66, 60)], batt=STD_BATT, lead=80),
    "micro3": dict(s=0.62, mah=650, kind="open", skeleton=True, motor=(28, 17, 6, 9), arm=(10.5, 4.4), chord=0.95,
                   ends=[(-62, 54), (-80, 34), (-62, 54), (-62, 54)],
                   batt=[(29, 24, 52), (31, 28, 58), (34, 32, 64), (37, 37, 70)], lead=74),
    "freestyle5": dict(s=0.92, mah=1300, kind="open", motor=(28.5, 18, 8, 12), arm=(14, 5), chord=1.0,
                       ends=[(-68, 62), (-86, 40), (-66, 60), (-68, 62)], batt=STD_BATT, lead=80),
    "classic5": dict(s=1.00, mah=1500, kind="open", armour=True, motor=(30, 19, 6, 12), arm=(17, 5.4), chord=1.06,
                  ends=[(-70, 64), (-88, 42), (-68, 62), (-70, 64)],
                  batt=[(35, 30, 60), (38, 35, 68), (41, 40, 74), (44, 45, 79)], lead=80),
    "longrange7": dict(s=1.35, mah=3300, kind="open", gps=True, legs=True, motor=(25, 15.5, 10, 12), arm=(11.5, 4.4), chord=0.8,
                       ends=[(-84, 76), (-112, 42), (-84, 76), (-84, 76)],
                       batt=[(36, 27, 92), (38, 32, 98), (40, 36, 104), (43, 41, 109)], lead=112),
    "xclass": dict(s=1.85, mah=4500, kind="open", tubes=True, legs=True, motor=(26, 16, 12, 12), arm=(11, 11), chord=0.85,
                   ends=[(-76, 68), (-94, 42), (-74, 68), (-76, 68)],
                   batt=[(42, 25, 78), (44, 29, 84), (47, 33, 89), (46, 41, 94)], lead=96),
    "whoop85": dict(s=0.40, mah=500, kind="whoop", motor=(29, 20, 9, 12), arm=(10, 4.2), chord=1.05,
                    batt=[(32, 25, 86), (34, 29, 97), (37, 33, 106), (40, 37, 113)], lead=116),
    "cinewhoop35": dict(s=0.70, mah=1100, kind="open", ducts=True, motor=(29, 17, 9, 12), arm=(12.5, 4.8), chord=1.1,
                        ends=[(-70, 62), (-88, 40), (-68, 62), (-70, 62)],
                        batt=[(33, 28, 62), (35, 33, 70), (38, 38, 76), (42, 43, 81)], lead=84),
    "freestyle4": dict(s=0.80, mah=950, kind="open", motor=(27, 17, 7, 9), arm=(12, 4.6), chord=0.92,
                       ends=[(-65, 58), (-83, 37), (-64, 57), (-65, 58)],
                       batt=[(31, 25, 55), (33, 30, 62), (36, 35, 68), (40, 40, 74)], lead=77),
    "longrange6": dict(s=1.16, mah=2000, kind="open", gps=True, motor=(26, 16, 9, 12), arm=(12.5, 4.6), chord=0.9,
                       ends=[(-78, 70), (-104, 42), (-78, 70), (-78, 70)],
                       batt=[(34, 27, 74), (36, 32, 82), (39, 37, 88), (43, 42, 94)], lead=96),
    "longrange8": dict(s=1.58, mah=5000, kind="open", gps=True, legs=True, motor=(25, 15, 11, 12), arm=(12, 4.8), chord=0.78,
                       ends=[(-86, 78), (-114, 42), (-86, 78), (-86, 78)],
                       batt=[(38, 28, 96), (40, 33, 102), (42, 37, 108), (45, 42, 113)], lead=114),
    "cinelifter10": dict(s=2.00, mah=8000, kind="open", tubes=True, legs=True, motor=(27, 17, 14, 12), arm=(13, 13), chord=0.95,
                         ends=[(-82, 74), (-98, 42), (-80, 74), (-82, 74)],
                         batt=[(43, 28, 84), (45, 33, 90), (47, 37, 95), (47, 44, 100)], lead=102, cam=0.95),
    # the light ones: thin arms, small motors and packs
    "ultra3": dict(s=0.60, mah=450, kind="open", skeleton=True, motor=(23, 14, 6, 9), arm=(7.5, 3.0), chord=0.82, cam=0.66,
                   ends=[(-56, 48), (-74, 32), (-56, 48), (-56, 48)],
                   batt=[(25, 20, 47), (27, 23, 53), (29, 27, 59), (32, 31, 65)], lead=69),
    "ultra35": dict(s=0.69, mah=650, kind="open", skeleton=True, motor=(23, 13.5, 7, 9), arm=(7.8, 3.0), chord=0.8, cam=0.64,
                    ends=[(-58, 50), (-76, 33), (-58, 50), (-58, 50)],
                    batt=[(26, 21, 49), (28, 24, 55), (31, 28, 61), (34, 32, 67)], lead=71),
    "ultra4": dict(s=0.78, mah=850, kind="open", skeleton=True, motor=(22, 13.5, 8, 9), arm=(7.6, 3.0), chord=0.78, cam=0.61,
                   ends=[(-57, 49), (-75, 33), (-57, 49), (-57, 49)],
                   batt=[(26, 20, 48), (28, 23, 54), (30, 27, 60), (33, 31, 66)], lead=70),
    "ultra5": dict(s=0.90, mah=850, kind="open", skeleton=True, motor=(21, 13.5, 9, 9), arm=(7.0, 3.0), chord=0.74, cam=0.56,
                   ends=[(-55, 47), (-73, 32), (-55, 47), (-55, 47)],
                   batt=[(23, 18, 44), (25, 21, 50), (27, 24, 55), (30, 28, 61)], lead=65),
}
MAH = [1100 / 1300, 1, 1800 / 1300, 2]


class Craft:
    def __init__(self, id):
        self.id, self.c = id, CLASSES[id]
        self.s = self.c["s"]
        self.meshes, self.marks = {}, []
        d, mh = self.c["motor"][:2]
        self.yb = HUB_Y - HUB_H - mh  # underside of the motors, top of the arms
        self.ya = self.yb - self.c["arm"][1]  # underside of the arms

    def add(self, name, mat, *ms):
        if ms:
            self.meshes.setdefault((name, mat), []).extend(ms)

    def fine(self, name, mat, *ms):
        """Details that the coarse version leaves out."""
        if not LO:
            self.add(name, mat, *ms)

    def mark(self, name, pivot, axis=(0, 1, 0), radius=0.0):
        self.marks.append((name, pivot, axis, radius))

    def save(self):
        b, s = Baf(), self.s
        for name, pivot, axis, radius in self.marks:
            # the radius of a seat is the scale of what sits on it
            b.add(name, "frame", pivot=[q * s for q in pivot], axis=axis, radius=radius * s if name.startswith("hub") else radius * 1000)
        # what several variants have in common is stored once: frame03, batt0123
        used, parts = {}, {}
        for (name, mat), ms in self.meshes.items():
            base, digit = re.fullmatch(r"(.*?)(\d?)", name).groups()
            if base == "prop":
                base, digit = name, ""
            for m in ms:
                used.setdefault((base, mat, m[0].round(3).tobytes(), m[1].tobytes()), [m, ""])[1] += digit
        for (base, mat, *_), (m, digits) in used.items():
            parts.setdefault((base + "".join(sorted(set(digits))), mat), []).append(m)
        for (name, mat), ms in parts.items():
            v, t = cat(*ms)
            b.add(name, mat, ([tuple(p) for p in v * s], [tuple(q) for q in t.tolist()]), radius=R * s if name.startswith("prop") else 0.0,
                  # smooth over chamfers: the big faces outweigh them, which looks like a rounded edge
                  crease=40 if name == "motor" else 65)
        os.makedirs(OUT, exist_ok=True)
        b.save(os.path.normpath(os.path.join(OUT, self.id + ("_lo" if LO else "") + ".baf")))


def slotted_bell(prof, slots, r):
    """Bell top: the outline turned round Y, with raked windows between the spokes."""
    under, over = (2, 3), (7, 8)  # outline edges the windows go through
    steps = 4  # one for the spoke, three for the window
    n, m = slots * steps, len(prof)
    v = []
    for j in range(n):
        for x, y in prof:
            a = (j // steps + [0, 0.3, 0.54, 0.77][j % steps]) * 2 * math.pi / slots + 0.3 * x / r
            v.append((x * math.cos(a), y, x * math.sin(a)))
    t = []
    for j in range(n):
        p, q = j * m, (j + 1) % n * m
        window = j % steps != 0
        for e in range(m - 1):
            if window and e in (under[0], over[0]):
                continue
            t += [(p + e, p + e + 1, q + e + 1), (p + e, q + e + 1, q + e)]
        if window:  # inner and outer wall of the window
            t += [(p + 2, p + 8, q + 8), (p + 2, q + 8, q + 2), (p + 3, q + 7, p + 7), (p + 3, q + 3, q + 7)]
        if j % steps == 1:  # flanks of the spokes
            t += [(p + 2, p + 3, p + 7), (p + 2, p + 7, p + 8)]
        if j % steps == 0:
            t += [(p + 2, p + 7, p + 3), (p + 2, p + 8, p + 7)]
    v, t = np.array(v), np.array(t)
    return fix(v, t)


# ---- parts that go on every hub: origin is the propeller centre, +Z away from the body ----
def motor(k, small):
    d, mh, slots, teeth = k.c["motor"]
    r, y0, top = d / 2, -HUB_H - mh, -HUB_H
    add, fine = k.add, k.fine
    n = 28
    if LO:
        b1 = top - mh * 0.24
        add("motor", "copper", box(r, mh * 0.5, r, (0, y0 + mh * 0.25, 0)))
        add("motor", "steel", lathe([(0, y0 + mh * 0.38), (r, y0 + mh * 0.38), (r, b1), (0, b1)], 18))
        add("motor", "bell", lathe([(r, b1), (r * 0.9, top - mh * 0.06), (0, top)], 18))
        add("motor", "accent", lathe([(3.5, HUB_H), (3.5, HUB_H + 5), (0, HUB_H + 5)], 6))
        return
    add("motor", "bell", lathe([(0, y0), (r * 0.62, y0), (r * 0.8, y0 + 1), (r * 0.8, y0 + 2), (r * 0.4, y0 + 3), (0, y0 + 3)], 18))
    # stator: laminated steel teeth with copper windings
    sy0, sy1 = y0 + mh * 0.2, y0 + mh * 0.66
    for i in range(teeth):
        a = i * 360 / teeth
        w = 2 * math.pi * r * 0.6 / teeth
        x, z = math.sin(math.radians(a)), math.cos(math.radians(a))
        add("motor", "copper", box(w * 0.86, sy1 - sy0, r * 0.4, (x * r * 0.58, (sy0 + sy1) / 2, z * r * 0.58), ry=a))
        add("motor", "steel", box(w * 1.15, (sy1 - sy0) * 0.7, r * 0.1, (x * r * 0.83, (sy0 + sy1) / 2, z * r * 0.83), ry=a))
    # bell: flux ring, magnets behind it, slotted top
    b0, b1 = y0 + mh * 0.4, top - mh * 0.24
    add("motor", "steel", lathe([(r * 0.89, b0), (r * 0.985, b0), (r * 0.985, b1), (r * 0.89, b1), (r * 0.89, b0)], n))
    prof = [(0, top - mh * 0.45), (r * 0.3, top - mh * 0.45), (r * 0.36, top - mh * 0.2), (r * 0.84, top - mh * 0.26), (r * 0.88, b1 - 0.6), (r, b1 - 0.6),
            (r, top - mh * 0.17), (r * 0.9, top - mh * 0.08), (r * 0.42, top - 0.3), (r * 0.36, top), (0, top)]
    add("motor", "bell", slotted_bell(prof, slots, r))
    add("motor", "accent", lathe([(r * 0.95, b1 + 0.2), (r * 1.02, b1 + 0.2), (r * 1.02, b1 + 1.7), (r * 0.95, b1 + 1.7), (r * 0.95, b1 + 0.2)], n))
    # shaft and what holds the propeller
    if small:
        fine("motor", "steel", cyl(1.6, 10, 8, (0, -5, 0), 0.3))
        for x in (-3.6, 3.6):
            fine("motor", "steel", screw(1.7, (x, HUB_H, 0)))
    else:
        fine("motor", "steel", cyl(2.4, 14, 10, (0, -4.5, 0), 0.4))
        add("motor", "accent", lathe([(0, HUB_H), (4.7, HUB_H), (4.7, HUB_H + 0.6), (4.1, HUB_H + 1), (4.1, HUB_H + 3.6), (3.1, HUB_H + 5), (0, HUB_H + 5)], 6))


def arm(k, style):
    """Arm, motor screws, race-wire LED board, phase wires and landing pad."""
    c, name = k.c, f"motor{style}"
    d = c["motor"][0]
    w, t = c["arm"]
    if style == 3:
        w *= 0.82  # race arms are slimmer
    r, y1, y0 = d / 2 + 1.2, k.yb - HUB_Y, k.ya - HUB_Y
    length = ARM * (0.9 if style == 2 else 1)
    inner = -(length - 13)
    h = w / 2
    if c.get("tubes"):
        k.add(name, "frame", cyl(h, length - 14 + r * 0.6, 16, (0, (y0 + y1) / 2, r * 0.6), 0.6, rx=-90))
        k.add(name, "plate", box(d * 0.9, 2.4, d * 0.96, (0, y1 - 1.2, 0), 0.6))
        k.fine(name, "bell", box(w + 5, t * 0.8, 7, (0, (y0 + y1) / 2 - 0.6, -r * 0.62), 0.9), box(w + 5, t * 0.8, 7, (0, (y0 + y1) / 2 - 0.6, r * 0.42), 0.9))
        # finned ESC strapped on the arm
        ez, ey = -(length - 13) * 0.52, y1 + 1.6
        k.add(name, "pcb", box(w + 3, 1.4, 27, (0, ey - 0.6, ez), 0.3))
        k.add(name, "bell", box(w + 1, 1.4, 25, (0, ey + 0.8, ez)))
        k.fine(name, "bell", *[box(0.8, 2.6, 25, (x, ey + 2.6, ez)) for x in np.linspace(-(w - 1) / 2, (w - 1) / 2, 6)])
        k.fine(name, "rubber", *[box(w + 4.4, t + 6, 1.8, (0, (y0 + y1) / 2 + 1.6, ez + q), 0.6) for q in (-9, 9)])
        lz, wire0 = ez + 24, ez + 15
        k.add(name, "led", *[box(4, 1.4, 3, (0, y1 + 0.3, lz - 5 + 5 * i)) for i in range(1 if LO else 3)])
    else:
        pad = [(r * math.sin(a), r * math.cos(a)) for a in np.linspace(math.radians(118), 0, 3 if LO else 9)]
        rt = [(h + 2.2, inner), (h, inner + 12), (h, -r - 7)] + pad
        f = outline(rt + [(-x, z) for x, z in rt[::-1] if x > 1e-6])
        cuts = []
        if w > 11 and not LO:
            cuts.append(Pos(0, -(length * 0.42)) * SlotOverall(17, w * 0.34, rotation=90))
        k.add(name, "frame", plate(f, t, y0, 0.7, cuts))
        lz, wire0 = -length * 0.47 + 16, -length * 0.47 + 3
        k.add(name, "pcb", box(w * 0.72, 1, 22, (0, y1 + 0.5, lz), 0))
        k.add(name, "led", *[box(3.4, 1.5, 3.2, (0, y1 + 1.7, lz - 7.5 + 5 * i), 0.3) for i in range(1 if c.get("skeleton") else 0, 3 if c.get("skeleton") else 4)] if not LO else [box(3, 1.4, 18, (0, y1 + 1.7, lz))])
        wire0 = lz + 10
    if not LO:
        k.add(name, "steel", *[screw(1.7, (d * 0.29 * math.sin(a), y0, d * 0.29 * math.cos(a)), True) for a in np.radians([45, 135, 225, 315])])
        # phase wires to the LED board, and from there into the body
        for x in (-2.3, 0, 2.3):
            k.add(name, "rubber", tube([(x * 1.5, y1 + 2, -d * 0.3), (x * 1.2, y1 + 1.2, -d * 0.48), (x, y1 + 1, wire0 - 1)], 0.95, 5))
            k.add(name, "rubber", tube([(x, y1 + 1, (lz - 10) if not c.get("tubes") else ez - 13), (x, y1 + 1, inner + 8), (x, y1 + 3, inner - 1)], 0.95, 5))
    # soft landing pad under the motor
    if c.get("legs"):
        foot = -34 if c.get("gps") else -40
        k.add(name, "accent", loft([[(x * q, y, z * q + o) for x, z in ((-1, -1), (1, -1), (1, 1), (-1, 1))] for y, q, o in
                                    ((y0, 5.5, 0), (y0 - 4, 4.2, 0), (foot + 5, 2.4, 4), (foot + 2, 3.6, 4.6), (foot, 3.6, 4.6))]))
    elif LO:
        k.add(name, "accent", box(r, 3, r, (0, y0 - 1.5, 0)))
    else:
        k.add(name, "accent", lathe([(0, y0 - 3.2), (r * 0.5, y0 - 3.2), (r * 0.66, y0 - 2.2), (r * 0.72, y0), (0, y0)], 16))


def ducts(k, st, name, y0, y1, r_in, wall, mat="frame", flare=2.4):
    """All four propeller ducts as one body: a swept wall section, left out
    where it would enter the neighbouring propeller. Only the deadcat's rear
    propellers are that close, so other styles store one duct as a hub part."""
    arm_len = ARM * (0.9 if st == 2 else 1)
    cs = [(arm_len * math.sin(a), arm_len * math.cos(a)) for a in motor_angles(st)]
    if st != 1:
        name, cs, y0, y1 = f"motor{st}", [(0, 0)], y0 - HUB_Y, y1 - HUB_Y
    n = 14 if LO else 42 if st != 1 else 34
    prof = [(r_in, y0), (r_in + wall, y0), (r_in + wall, y1 - 3), (r_in + wall + flare * 0.6, y1 - 1), (r_in + 1.2, y1 + 0.2), (r_in, y1 - 1.6)]
    if LO:
        prof = [prof[0], prof[1], prof[3]]
    m = len(prof)
    for i, (cx, cz) in enumerate(cs):
        ok = []
        for j in range(n):
            a0, a1 = j * 2 * math.pi / n, (j + 1) * 2 * math.pi / n
            keep = True
            for a in (a0, a1):
                x, z = cx + math.sin(a) * (r_in + wall), cz + math.cos(a) * (r_in + wall)
                if any(math.hypot(x - ox, z - oz) < r_in for o, (ox, oz) in enumerate(cs) if o != i):
                    keep = False
            ok.append(keep)
        v = [(cx + math.sin(j * 2 * math.pi / n) * r, y, cz + math.cos(j * 2 * math.pi / n) * r) for j in range(n) for r, y in prof]
        t = []
        for j in range(n):
            if not ok[j]:
                continue
            p, q = j * m, (j + 1) % n * m
            for e in range(m):
                f = (e + 1) % m
                t += [(p + e, p + f, q + f), (p + e, q + f, q + e)]
            for side, end in ((p, not ok[j - 1]), (q, not ok[(j + 1) % n])):
                if end:
                    for e in range(1, m - 1):
                        t.append((side, side + e + 1, side + e) if side == p else (side, side + e, side + e + 1))
        k.add(name, mat, fix(v, t))


def spokes(k, name, r_in, y, dirs, w=4.0, mat="frame"):
    """Struts from the motor mount up to the lower edge of its duct (hub part)."""
    r = k.c["motor"][0] / 2 * 0.7
    t = k.yb - k.ya
    for a in dirs:
        o, y0 = r_in + 1.2, k.ya - HUB_Y
        y1 = y - HUB_Y
        ring = lambda z, lo, hi, w: [(-w / 2, lo, z), (w / 2, lo, z), (w / 2, hi, z), (-w / 2, hi, z)]
        if LO:
            y = y1 + 2.2
            k.add(name, mat, mv(box(w, 4, o - r - 3, (0, 0, (o + r - 3) / 2)), (0, (y0 + y) / 2, 0), ry=a))
            continue
        k.add(name, mat, mv(loft([ring(r, y0, y0 + t, w), ring(o * 0.62, y0 + (y1 - y0) * 0.25, y0 + (y1 - y0) * 0.25 + t * 0.9, w * 0.8), ring(o, y1, y1 + 4.5, w * 1.5)]), ry=a))


# ---- things on the body ----
def stack(k, y, z=2.0):
    """4-in-1 ESC with its transistors, flight controller on top of it."""
    if LO:
        k.add("body", "pcb", box(35, 2, 35, (0, y + 5, z)), box(32, 2, 32, (0, y + 12, z)))
        return
    oct_ = lambda q, e: outline([(-q + e, -q), (q - e, -q), (q, -q + e), (q, q - e), (q - e, q), (-q + e, q), (-q, q - e), (-q, -q + e)])
    bolts = [(x, z_, 1.6) for x in (-14, 14) for z_ in (-14, 14)]
    at = lambda m: mv(m, (0, 0, z))
    k.add("body", "pcb", at(plate(oct_(18, 4), 1.5, y + 4.2, 0)), at(plate(oct_(16.8, 3.4), 1.4, y + 11, 0)))
    k.add("body", "steel", *[at(cyl(1.4, 15.5, 8, (x, y, q))) for x, q, _ in bolts])
    k.add("body", "steel", *[at(lathe([(0, 0), (2.6, 0), (2.6, 2), (0, 2)], 6, (x, y + 14.8, q))) for x, q, _ in bolts])
    k.add("body", "accent", *[at(cyl(2.4, 4, 8, (x, y + 6.4, q))) for x, q, _ in bolts])
    # transistors along both sides of the ESC
    k.add("body", "glass", *[at(box(5, 1.2, 4.2, (sx * (9.5 + 0), y + 6.3, -9.6 + 6.4 * i))) for sx in (-1, 1) for i in range(4)])
    k.add("body", "copper", *[at(box(3.4, 0.5, 2.4, (sx * 15.6, y + 5.9, -7.5 + 5 * i))) for sx in (-1, 1) for i in range(4)])
    k.add("body", "glass", at(box(8.5, 1.2, 8.5, (0, y + 13, 1), ry=45)), at(box(4, 1, 4, (-8, y + 12.9, -7))), at(box(5, 1, 3, (8.5, y + 12.9, 8))))
    k.add("body", "steel", at(box(7.5, 2.8, 5.5, (-14.2, y + 13.8, 0), 0.6)))  # USB socket
    k.add("body", "white", at(box(7, 2.6, 3.4, (0, y + 13.7, -14.6), 0.3)), at(box(3.2, 2.6, 7, (14.6, y + 13.7, 1), 0.3)), at(box(9, 2.6, 3.2, (0, y + 13.7, 14.6), 0.3)))
    k.add("body", "led", at(box(1.6, 1, 1.2, (-8, y + 12.9, 9))))


def vtx(k, name, y, z):
    """Video transmitter with a finned heat sink."""
    k.add(name, "pcb", box(24, 1.4, 20, (0, y, z)))
    k.add(name, "bell", box(22, 2, 18, (0, y + 1.7, z), 0.4))
    k.fine(name, "bell", *[box(1, 3, 18, (x, y + 4, z)) for x in np.linspace(-10, 10, 8)])


def cap(k, name, at, n=1):
    """Low-ESR capacitors lying across the tail."""
    for i in range(n):
        p = (at[0] - 9, at[1], at[2] + i * 10.5)
        k.add(name, "rubber", cyl(4.6, 17, 14, p, 0.5, rz=-90))
        k.fine(name, "steel", lathe([(0, 0), (3.6, 0), (3.6, 0.35), (0, 0.35)], 12, (p[0] + 17, p[1], p[2]), rz=-90))
        k.fine(name, "white", box(13, 0.6, 2.4, (at[0], p[1] + 4.4, p[2])))


def fpv_camera(k, q=1.0, name="fpv"):
    """Flight camera around its tilt axis, looking along -Z."""
    f = lambda m: mv(m, k=q)
    if LO:
        k.add(name, "battery", f(box(19, 19, 13, (0, 0, 1))))
        k.add(name, "rubber", f(box(13, 13, 12, (0, 0, -11))))
        k.add(name, "lens", f(box(9, 9, 1, (0, 0, -17))))
        return
    k.add(name, "battery", f(box(19, 19, 13, (0, 0, 1), 1.4)))
    k.fine(name, "accent", f(box(19.6, 19.6, 2.4, (0, 0, -3.6), 1.4)))
    k.fine(name, "pcb", f(box(17.5, 17.5, 1.6, (0, 0, 8.4))))
    k.fine(name, "white", f(box(8, 3.4, 3, (0, -4, 10.4), 0.3)))
    k.add(name, "rubber", f(lathe([(0, 0), (8, 0), (8, 3), (6.6, 4), (6.6, 8.4), (7.6, 9), (7.6, 12.4), (6.8, 13), (5.8, 13), (5, 10.8), (0, 10.8)], 20, (0, 0, -5), rx=-90)))
    k.add(name, "lens", f(lathe([(0, 0), (5.5, 0), (4.6, 1.1), (2.6, 1.9), (0, 2.2)], 14, (0, 0, -15.6), rx=-90)))
    k.fine(name, "steel", *[f(screw(2, (sx * 9.5, 0, 0), rz=-90 * sx)) for sx in (-1, 1)])


def action_cams(k, q=1.0):
    """cam0 full action camera, cam1 stripped one, cam2 a blanking plate; the
    origin is where they stand, mount parts do not tilt."""
    def put(name, y, parts):
        for mat, ms in parts:
            k.add(name, mat, *[mv(m, (0, y * q, 0), k=q) for m in ms])

    n = lambda *m: [] if LO else list(m)
    put("cam0", 25, [
        ("battery", [box(56, 40, 24, (0, 0, 0), 2.4)]),
        ("rubber", n(box(57, 41, 3, (0, 0, 7), 1), box(10, 1.4, 6, (-12, 20.4, 0), 0.4))),
        ("accent", [box(60, 3, 15, (0, -21, 1), 0.8)] + n(box(60, 3, 9, (0, 21, 3), 0.8), box(3, 44, 9, (-29.4, 0, 3), 0.8), box(3, 44, 9, (29.4, 0, 3), 0.8))),
        ("glass", [box(23, 23, 5, (-14, 5, -13.5), 1.6)] + n(box(20, 15, 1, (14, 6, -12.2)), box(44, 28, 1, (0, 0, 12.2)))),
        ("lens", [lathe([(0, 0), (8, 0), (7, 1), (3.6, 1.8), (0, 2)], 18, (-14, 5, -16), rx=-90)]),
        ("steel", n(lathe([(8, 0), (9.6, 0), (9.6, 0.8), (8, 0.8), (8, 0)], 18, (-14, 5, -16), rx=-90), cyl(4, 1.4, 12, (15, 20, 0), 0.4))),
        ("led", n(box(2.4, 1.2, 1, (14, -8, -12.2)))),
    ])
    put("mount0", 0, [
        ("accent", [box(40, 3.4, 26, (0, 1.7, 0), 1)] + [mv(loft([[(x, y, z) for x, z in ((-1.8, -a), (1.8, -a), (1.8, a), (-1.8, a))] for y, a in ((-14.5, 10), (0, 7), (5.6, 4.4))]), (sx * 33, 24, 0)) for sx in (-1, 1)]
         + [box(18, 3.4, 20, (sx * 26, 6.6, 0), 0.8, rz=sx * 32) for sx in (-1, 1)]),
        ("steel", n(*[screw(2.4, (sx * 34.6, 24.5, 0), rz=-90 * sx) for sx in (-1, 1)], *[screw(1.8, (x, 3.4, z)) for x in (-12, 12) for z in (-9, 9)])),
    ])
    put("cam1", 18, [
        ("pcb", [box(32, 24, 2, (0, 0, 3))]),
        ("battery", [box(33, 25, 7, (0, 0, -1), 1.2)]),
        ("glass", n(box(9, 9, 1.4, (8, -3, 4.6)), box(6, 4, 1.2, (-7, 6, 4.6)))),
        ("rubber", [lathe([(0, 0), (10, 0), (10, 5), (8.6, 6), (8.6, 9), (7.4, 9), (6.4, 7.4), (0, 7.4)], 20, (-5, 1, -4), rx=-90)]),
        ("lens", [lathe([(0, 0), (6.6, 0), (5.4, 1.2), (2.8, 2), (0, 2.2)], 16, (-5, 1, -11.2), rx=-90)]),
        ("bell", n(*[box(1, 22, 2.4, (x, 0, 6.6)) for x in (-14, -11, 12, 15)])),
    ])
    put("mount1", 0, [
        ("accent", [box(30, 3, 20, (0, 1.5, 0), 0.8)] + [box(3, 20, 8, (sx * 18.6, 10, 0), 0.8) for sx in (-1, 1)] + [box(8, 3, 14, (sx * 16, 1.5, 0), 0.8) for sx in (-1, 1)]),
        ("steel", n(*[screw(2.2, (sx * 19.9, 16.6, 0), rz=-90 * sx) for sx in (-1, 1)])),
    ])
    put("cam2", 0, [
        ("accent", [box(24, 2.4, 26, (0, 1.2, 0), 1)]),
        ("steel", n(*[screw(1.8, (x, 2.4, z)) for x in (-8, 8) for z in (-9, 9)])),
    ])


def batteries(k, white=False, slung=False):
    """Packs standing on the origin, running back along +Z, with strap, label,
    balance lead and the main lead plugged into the one of the frame."""
    c, D = k.c, k.c["lead"]
    twin = c.get("tubes")
    for i, (w, h, L) in enumerate(c["batt"]):
        name = f"batt{i}"
        add, fine = lambda m, *q: k.add(name, m, *q), lambda m, *q: k.fine(name, m, *q)
        y = 1.6 + h / 2
        add("rubber", box(w * 0.8, 1.7, L * 0.8, (0, 0.8, L / 2)))
        for x, pw in ([(-w / 4 - 0.3, w / 2 - 0.6), (w / 4 + 0.3, w / 2 - 0.6)] if twin else [(0, w)]):
            add("battery", box(pw, h, L, (x, y, L / 2), min(3.2, h * 0.14)))
        # printed sleeve and label
        add("accent", box(w + 0.7, h + 0.7, L * 0.3, (0, y, L * 0.8), min(3.3, h * 0.14)))
        fine("white", box(w + 0.9, h * 0.62, L * 0.32, (0, y, L * 0.2)))
        s = str(round(c["mah"] * MAH[i]))
        if not LO:
            size = min(h * 0.5, L * 0.32 / len(s) * 1.45)
            for sx in (-1, 1):
                add("rubber", text(s, size, (sx * (w / 2 + 0.55), y, L * 0.2), ry=90 * sx, rz=180 * slung))
                add("white", text("BOSCO", min(h * 0.55, L * 0.092), (sx * (w / 2 + 0.5), y, L * 0.8), ry=90 * sx, rz=180 * slung, turn=2.0))
        # straps go round the pack and the deck under it
        for z in ([0.5] if L < 70 or LO else [0.42, 0.62]):
            o, e = w / 2 + 1.5, h + 3
            ring = lambda q: [(-o + q + 3, -3.6 + q), (o - q - 3, -3.6 + q), (o - q, 0 + q), (o - q, e - q - 3), (o - q - 3, e - q), (-o + q + 3, e - q), (-o + q, e - q - 3), (-o + q, 0 + q)]
            zz, sw = L * z, 9 if L < 70 else 7.5
            a, b = ring(0), ring(1)
            v = [(x, yy, zz + sg * sw / 2) for sg in (-1, 1) for r in (a, b) for x, yy in r]
            t = []
            for j in range(8):
                j1 = (j + 1) % 8
                for p, q in ((0, 16), (24, 8), (8, 0), (16, 24)):
                    t += [(p + j, p + j1, q + j1), (p + j, q + j1, q + j)]
            add("rubber", fix(v, t))
            fine("steel", box(w * 0.2, 1.2, sw + 1.6, (w * 0.22, e + 0.2, zz), 0.4))
            fine("white", box(w * 0.34, 0.5, sw * 0.5, (-w * 0.14, e + 0.1, zz)))
        # leads: pack -> plug -> frame
        zp, y0 = D + 7.0, 5.0
        x = -6.0
        body = "white" if white else "yellow"
        add(body, box(16, 9.5, 8, (x, y0 + 4.75, zp), 1), box(16, 9.5, 8, (x, y0 + 15.5, zp), 1))
        fine(body, box(13.5, 2, 6, (x, y0 + 10.2, zp)))
        if not LO:
            for sx, mat in ((-1, "accent"), (1, "rubber")):
                q = x + sx * 3.4
                add(mat, tube(bezier([(q, 1.6 + h * 0.62, L - 1), (q, 1.6 + h * 0.66, (L + zp) / 2 - 1), (q, max(y0 + 23, 1.6 + h * 0.6), zp - 0.8), (q, y0 + 19.5, zp)], 4), 1.7, 7))
                add(mat, tube(bezier([(q, y0 + 1, zp), (q, 2, D + 5.6), (q, -3, D + 0.6), (q, -9, D - 5)], 3), 1.7, 7))
            bx = w * 0.28
            add("white", box(9, 6, 3.4, (bx, h * 0.5, L + 5.4), 0.4))
            for j in range(4):
                add(["rubber", "accent", "white", "yellow"][j], tube(bezier([(bx - 3 + 2 * j, 1.6 + h * 0.8, L - 1), (bx - 3 + 2 * j, h * 0.86, L + 4), (bx - 3 + 2 * j, h * 0.5 + 3, L + 5.4)], 3), 0.55, 4))


def lollipop(k, name, at, h=34, lean=8, mat="accent"):
    """VTX antenna: coax and radome."""
    x, y, z = at
    s = math.tan(math.radians(lean))
    k.add(name, "rubber", tube([(x, y, z), (x, y + h * 0.5, z + s * h * 0.5), (x, y + h, z + s * h)], 1.5, 7))
    k.add(name, mat, lathe([(0, -1), (3.4, 0), (7.4, 3), (7.8, 5.5), (7.8, 10.5), (6.6, 13), (0, 14)], 18, (x, y + h, z + s * h), rx=lean))


def receiver_tubes(k, name, at, length=34):
    """Two receiver whiskers in zip-tie tubes, as a V."""
    x, y, z = at
    for sx in (-1, 1):
        q = np.array([sx * 0.72, 0.42, 0.55])
        p = np.array([sx * x, y, z])
        k.add(name, "white", tube([p, p + q * length * 0.7], 1.1, 6))
        k.fine(name, "rubber", tube([p + q * length * 0.7, p + q * length], 0.6, 4))


def gps(k, name, at, h):
    """GPS puck on a folding mast."""
    x, y, z = at
    k.add(name, "plate", cyl(2.2, h, 10, at))
    k.fine(name, "accent", box(9, 6, 9, (x, y + 3, z), 1), box(8, 5, 8, (x, y + h - 2, z), 1))
    k.add(name, "battery", lathe([(0, 0), (12, 0), (13.5, 1.5), (13.5, 6), (11, 8), (0, 8.6)], 22, (x, y + h, z)))
    k.fine(name, "white", box(9, 0.6, 9, (x, y + h + 8.4, z), 0))
    k.fine(name, "rubber", tube(bezier([(x, y + h + 1, z + 6), (x, y + h * 0.6, z + 6), (x + 1, y + h * 0.2, z + 3), (x + 2, y - 4, z - 6)], 3), 1, 5))


def tail_lights(k, name, y, z, w):
    k.add(name, "pcb", box(w, 6, 1.4, (0, y, z)))
    n = 1 if LO else 4
    k.add(name, "led", *[box(w / n * 0.62, 3.6, 1.6, (-w / 2 + w / n * (i + 0.5), y, z + 1.3), 0.4) for i in range(n)])


def camera_plates(k, name, z, y0, y1, x, mat="plate"):
    """Side plates that hold the flight camera, with a tilt slot."""
    h, ym = y1 - y0, (y0 + y1) / 2
    f = outline([(z - 9, y0), (z + 13, y0), (z + 9, ym), (z + 13, y1), (z - 9, y1), (z - 12, ym + h * 0.2), (z - 12, ym - h * 0.2)], 1.2)
    m = plate(f, 1.8, -0.9, 0.35, [], [(z, ym, 2.2)])
    v = m[0][:, [1, 2, 0]]  # (a, thickness, b) -> thickness across, b up, a along
    for sx in (-1, 1):
        k.add(name, mat, fix(v + (sx * x, 0, 0), m[1]))


# ---- airframes ----
def open_frame(k, st):
    """Two-deck carbon frame: arm sandwich, standoffs, camera cage."""
    c, f = k.c, f"frame{st}"
    zn, zt = c["ends"][st]
    yb, ya = k.yb, k.ya
    armour, tubes, skeleton = c.get("armour"), c.get("tubes"), c.get("skeleton")
    # with ducts the upper deck lies on top of them, and the camera on the deck
    up = st == 2 or c.get("ducts")
    ytop = 41.0 if up else 34.0
    wn, wm, wt = (13.6, 17.5, 13.6) if not tubes else (13.8, 20, 13.8)
    zb = zt - c["lead"]
    if up:
        zn = zb - 25 - 36
    zs = max(-46, zn + 20) if st != 1 else -62
    # inside the hub square the deck may be wider
    wide = [(wn - 3, zn), (wn, zn + 4), (wn, zs), (wm, zs + 12 if st != 1 else -40), (wm, min(26, zt - 18)), (wt, min(40, zt - 8)), (wt, zt - 3), (wt - 3, zt)]
    lo = wide
    if up:  # the lower deck ends where the ducts come together
        z0, z1 = (-44, 40) if st != 1 else (-60, 30)
        lo = [(8, z0), (12, z0 + 4), (13, z0 + 14), (17.5, -20), (17.5, 20), (12, z1 - 6), (9, z1)]
    base = outline(sym(lo), 1.4)
    hexa = lambda z, w, h: outline([(-w, z - h * 0.5), (0, z - h), (w, z - h * 0.5), (w, z + h * 0.5), (0, z + h), (-w, z + h * 0.5)])
    zl, zr = lo[0][1], lo[-1][1]
    post = [(sx * (min(wn, lo[2][0]) - 3.6), zl + (10 if up else 22 if st != 1 else 24)) for sx in (-1, 1)] + [(sx * (wm - 4), z) for z in (-21, 25) for sx in (-1, 1) if z < zr - 8] + [(sx * (min(wt, 12) - 3.6), zr - 5) for sx in (-1, 1)]
    k.add(f, "frame", plate(base, 2.4, ya - 2.4, 0.5, [hexa((zn + zs) / 2 + 2, wn * 0.5, 7), hexa(zt - 13, wt * 0.45, 5)] if not up else [hexa(zl + 17, 5, 6)]))
    # upper half of the arm sandwich
    e = 25
    key = [(8, -e), (e - 5, -e + 3), (e - 3, -e + 5), (13, -9), (13, 9), (e - 3, e - 5), (e - 5, e - 3), (8, e)]
    if tubes:
        key = [(18, -45), (28, -44), (44, -28), (45, -18), (26, -7), (26, 7), (45, 18), (44, 28), (28, 44), (18, 45)]
    k.add(f, "plate", plate(outline(sym(key), 1.2), 2.2, yb, 0.5, [Circle(6.5)]))
    if tubes:
        k.add(f, "frame", plate(outline(sym(key), 1.2), 2.2, ya - 2.2, 0.5))
    k.fine(f, "steel", *[screw(2, (sx * 18.5, yb + 2.2, sz * 18.5)) for sx in (-1, 1) for sz in (-1, 1)], *[screw(2, (x, ya - 2.4, z), True) for x, z in post])
    # upper deck with strap slots
    slot = lambda x, z: outline([(x - 1.2, z - 6), (x + 1.2, z - 6), (x + 1.2, z + 6), (x - 1.2, z + 6)])
    slots = [slot(sx * (wm - 3.2), zb + q) for q in (30, 48) for sx in (-1, 1) if zb + q + 9 < 26]
    cuts = [hexa(zn + 14, wn * 0.5, 7), hexa(3, 8, 9), hexa(zt - 14, wt * 0.42, 5)] + slots
    deck = [(wn - 4, zn + 2), (wn, zn + 7)] + wide[2:]
    k.add(f, "plate", plate(outline(sym(deck), 1.4), 2.4, ytop, 0.6, cuts))
    k.fine(f, "steel", *[screw(2, (x, ytop + 2.4, z)) for x, z in post])
    # knurled standoffs
    h = ytop - ya
    for x, z in post:
        y0 = yb + 2.2 if abs(z) < 24 else ya
        q = (ytop - y0) / 6
        k.add(f, "accent", cyl(2.5, ytop - y0, 10, (x, y0, z)) if LO else
              lathe([(0, y0), (2.7, y0), (2.7, y0 + q), (2.1, y0 + q * 1.4), (2.1, y0 + q * 4.6), (2.7, y0 + q * 5), (2.7, ytop), (0, ytop)], 9, (x, 0, z)))
    if c.get("gps"):
        # struts that keep the long arms from flexing
        cs = [(ARM * 0.56 * math.sin(a), ARM * 0.56 * math.cos(a)) for a in motor_angles(st)]
        q = 0.9 if st == 2 else 1
        for i, j in ((0, 1), (3, 2)) if st != 1 else ((3, 0), (2, 1)):
            (x0, z0), (x1, z1) = cs[i], cs[j]
            n = math.hypot(x1 - x0, z1 - z0)
            k.add(f, "plate", box(5, 2.2, n * q + 8, ((x0 + x1) / 2 * q, ya - 1.1, (z0 + z1) / 2 * q), 0.5, ry=math.degrees(math.atan2(x1 - x0, z1 - z0))))
    if armour:
        # moulded covers over the inner halves of the arms
        for a in motor_angles(st):
            s, z = math.sin(a), math.cos(a)
            g = [[(-w, yb - 4, q), (w, yb - 4, q), (w, yb + h * 0.4, q), (w * 0.55, yb + h, q), (-w * 0.55, yb + h, q), (-w, yb + h * 0.4, q)] for q, w, h in ((26, 9.6, 9), (34, 9.6, 8), (46, 9.4, 3.2))]
            k.add(f, "accent", mv(loft(g), ry=math.degrees(a)))
        # nose bumper round the camera
        if not up:
            for y in (ya + 2, ytop - 3):
                k.add(f, "accent", tube([(-wn + 1, y, zn + 12), (-wn + 1.6, y, zn), (-7, y, zn - 7), (7, y, zn - 7), (wn - 1.6, y, zn), (wn - 1, y, zn + 12)], 2.1, 7))
        # the classic's vented side armour and letters on the nose deck
        for sx in (-1, 1):
            za, zc = -34 if st != 1 else -52, 30
            m = plate(outline([(za, yb + 4), (zc - 4, yb + 4), (zc, yb + 9), (zc - 5, ytop - 0.5), (za + 6, ytop - 0.5), (za - 3, yb + 10)], 1.4), 1.8, -0.9, 0.4,
                      [outline([(q, yb + 7), (q + 4.5, yb + 7), (q + 9, ytop - 4), (q + 4.5, ytop - 4)]) for q in range(za + 5, zc - 12, 8)])
            k.add(f, "accent", fix(m[0][:, [1, 2, 0]] + (sx * (wm + 0.9 if st != 1 else wm + 0.9), 0, 0), m[1]))
        if not LO:
            k.add(f, "accent", text("BT", 9, (0, ytop + 2.65, zt - 14), True))
    # flight camera
    zc = zn + 10
    if up:
        q, yc = 0.86, ytop + 14
        camera_plates(k, f, zc, ytop + 2, ytop + 24, 9.6)
        k.fine(f, "accent", box(21.4, 2, 9, (0, ytop + 24.4, zc + 3), 0.7))
    else:
        q, yc = min(1, (ytop - ya) / 26) * 0.96, (ya + ytop) / 2
        camera_plates(k, f, zc, ya, ytop, min(9.5 * q + 1.2, wn - 1))
    k.mark(f"fpv_at{st}", (0, yc, zc), radius=q)
    # electronics behind the stack
    if zt > 50 and not up:
        vtx(k, f, yb + 13, zt - 22)
    cap(k, f, (0, ya + 5, zr - 15 if zt < 50 or up else zt - 19), 2 if tubes else 1)
    if not LO:
        k.add(f, "copper", tube(bezier([(5, yb + 12, zt - 14), (8, yb + 14, zt - 8), (9, ytop - 6, zt - 2)], 3), 1, 5))
    # printed tail: antenna holder, plug holder and lights
    tw = 2 * min(wt, lo[-1][0] + 3) - 1
    k.add(f, "accent", box(tw, ytop - ya - 3, 4.4, (0, (ytop + ya) / 2 - 0.5, zr - 1.6), 1))
    tail_lights(k, f, ya + 5 if not up else 26, zr + 1.4, tw - 4)
    if up:
        k.add(f, "accent", box(24, 5, 7, (0, ytop - 2.4, zt - 3), 1))
    ax, ay = 8.6, ytop - 4
    lollipop(k, f, (ax, ay, zt - 0.5), 26 if c.get("gps") else 20 if skeleton else 38, 42 if c.get("gps") else 12, "plate" if skeleton else "accent")
    if armour:
        lollipop(k, f, (-ax - 5, ay, zt - 6), 30, -4)
    k.fine(f, "steel", cyl(2.7, 4, 6, (ax, ytop + 1, zt + 0.6), rx=12))
    if c.get("gps"):
        gps(k, f, (0, ytop + 2.4, zn + 5), 0.1 + 10) if st == 3 else gps(k, f, (0, ytop - 2, zt + 8 if st != 1 else zt + 9), 52)
        k.add(f, "accent", box(9, 10, 9, (0, ytop - 6, (zt + 5)), 1)) if st != 3 else None
        # long-range receiver: T antenna across the nose
        k.add(f, "accent", box(12, 6, 6, (0, ytop + 5, zn + 4), 1))
        k.add(f, "rubber", tube([(-34, ytop + 6, zn + 4), (34, ytop + 6, zn + 4)], 1.2, 6))
        k.fine(f, "white", tube([(-36, ytop + 6, zn + 4), (-30, ytop + 6, zn + 4)], 1.7, 6), tube([(36, ytop + 6, zn + 4), (30, ytop + 6, zn + 4)], 1.7, 6))
    else:
        receiver_tubes(k, f, (wt - 1, ya + 2, zt - 1) if not up else (12, ytop + 1, zt - 2), 30)
    if tubes:
        # clamps round the arm tubes, and a sloping nose fairing
        for a in motor_angles(st):
            s, z = math.sin(a), math.cos(a)
            k.add(f, "bell", box(17, yb - ya, 7, (s * 44, (ya + yb) / 2, z * 44), 1, ry=math.degrees(a)))
            k.fine(f, "steel", *[screw(2, (s * 44 + sx * 6 * z, yb + 2.2, z * 44 - sx * 6 * s)) for sx in (-1, 1)])
        k.add(f, "accent", *[box(1.6, 14, 34, (sx * (wm + 0.4), yb + 10, 2), 0.6) for sx in (-1, 1)])
    # where the battery and the action camera sit
    if st == 3:
        k.mark("batt_at3", (0, ya - 2.4, zb), (0, -1, 0))
    else:
        k.mark(f"batt_at{st}", (0, ytop + 2.4, zb))
    k.mark(f"cam_at{st}", (0, ytop + 2.4, zb - (25 if not tubes else 23) if st != 3 else -20))
    if st == 3:
        race_pod(k, f, zn + 26, zt - 3, ytop + 2, 10, 16.5)


def race_pod(k, f, z0, z1, y, h, w, mat="accent"):
    """Low streamlined cowl on the deck."""
    n = 5 if LO else 11
    st = []
    for i in range(n):
        q = i / (n - 1)
        st.append((z0 + (z1 - z0) * q, y - 0.5, w * (0.62 + 0.38 * math.sin(math.pi * min(1, q * 1.25 + 0.12))) if q < 0.6 else w * (1 - 0.3 * ((q - 0.6) / 0.4) ** 2), 1.2 + h * math.sin(math.pi * min(0.97, 0.12 + 0.86 * q)) ** 0.8))
    k.add(f, mat, shell(st, 1.0, 14))


def clear_width(z, st, r, wmax):
    """Half width at z that stays out of the ducts of radius r."""
    a = ARM * (0.9 if st == 2 else 1)
    w = wmax
    for g in motor_angles(st):
        cx, cz = abs(a * math.sin(g)), a * math.cos(g)
        if abs(z - cz) < r:
            w = min(w, cx - math.sqrt(r * r - (z - cz) ** 2))
    return w


def pod_frame(k, st):
    """Toothpick: one bare carbon plate, a tiny canopy over the all-in-one board."""
    c, f = k.c, f"frame{st}"
    zn, zt = c["ends"][st]
    yb, ya = k.yb, k.ya
    wide = [(9, zn), (12, zn + 5), (11, zn + 20), (17, -17), (15, -8), (15, 8), (17, 18), (10, max(24, zt - 10)), (10, zt - 3), (7, zt)]
    hexa = lambda z, w, h: outline([(-w, z - h * 0.5), (0, z - h), (w, z - h * 0.5), (w, z + h * 0.5), (0, z + h), (-w, z + h * 0.5)])
    k.add(f, "frame", plate(outline(sym(wide), 1.2), yb - ya + 0.6, ya - 0.3, 0.7, [hexa(0, 7, 8), hexa(zt - 9, 4, 4)], [(sx * 13, sz * 14, 1.4) for sx in (-1, 1) for sz in (-1, 1)]))
    # canopy: open nose for the camera, falling to the tail
    top = 24
    z0, z1 = zn + 6, zt - 6 if st != 3 else zt - 1
    n = 13
    prof = []
    for i in range(n):
        q = i / (n - 1)
        prof.append((z0 + (z1 - z0) * q, yb - 0.5 + (1.5 if q < 0.99 else 0), 11.5 + 7 * math.sin(math.pi * min(1, q * 1.1 + 0.05)) ** 1.2 - 3 * q, top * (1 - 0.72 * max(0, (q - 0.3) / 0.7) ** 1.5) * (0.86 + 0.14 * min(1, q / 0.2))))
    k.add(f, "accent", shell(prof, 1.0, 18, 2.8))
    k.fine(f, "steel", *[screw(1.8, (sx * 13, yb + 1, sz * 14)) for sx in (-1, 1) for sz in (1,)])
    # scoops let into both flanks
    k.fine(f, "glass", *[box(1.2, 3, 5, (sx * 17.4, yb + 6, -8 + 8 * i), 0.4, rx=20) for sx in (-1, 1) for i in range(3)])
    k.mark(f"fpv_at{st}", (0, yb + 11.5, zn + 11), radius=0.92)
    tail_lights(k, f, ya + 3, zt + 0.6, 15)
    lollipop(k, f, (6, yb, zt - 5), 28, 24, "plate")
    receiver_tubes(k, f, (6, yb + 1, zt - 3), 26)
    cap(k, f, (0, yb + 5, zt - 5))
    k.mark(f"batt_at{st}", (0, ya - 0.3, zt - c["lead"]), (0, -1, 0))
    k.mark(f"cam_at{st}", (0, yb - 0.5 + top - 1, z0 + (z1 - z0) * 0.3))


def whoop_frame(k, st):
    """Injection-moulded frame with four ducts, canopy, battery cradle underneath."""
    c, f = k.c, f"frame{st}"
    big = k.id == "whoop75"
    yb, ya = k.yb, k.ya
    r_in = (R if st != 2 else R * 0.92) + 2.2
    y1 = {0: 40, 1: 40, 2: 46, 3: 35}[st] + (3 if big else 0)
    y0 = {0: 14, 1: 14, 2: 0, 3: 25}[st]
    ducts(k, st, f, y0, y1, r_in, 2.6, flare=4.0 if st != 3 else 1.0)
    # the race version keeps only thin hoops; the cinewhoop has deep ducts on five struts
    m = f"motor{st}"
    if st != 3 and not LO:  # stiffening bead
        ducts(k, st, f, y0 + (4 if not big else 9), y0 + (7.5 if not big else 12.5), r_in + 1.4, 2.2, flare=0)
    dirs = {0: (0, 90, 270) if big else (0, 120, 240), 1: (0, 100, 260), 2: (0, 72, 144, 216, 288), 3: (0, 120, 240)}[st]
    spokes(k, m, r_in, y0, dirs, 4.6)
    r = c["motor"][0] / 2
    k.add(m, "frame", lathe([(0, ya - HUB_Y), (r * 0.86, ya - HUB_Y), (r * 0.98, ya + 1 - HUB_Y), (r * 0.98, yb - HUB_Y), (0, yb - HUB_Y)], 22))
    k.fine(m, "steel", *[screw(1.7, (r * 0.52 * math.sin(a), ya - HUB_Y, r * 0.52 * math.cos(a)), True) for a in np.radians([60, 180, 300])])
    k.add(m, "led", box(4, 1.6, 6, (0, ya - 0.6 - HUB_Y, r * 0.98 + 8), 0.4))
    arm_len = ARM * (0.9 if st == 2 else 1)
    if not LO:
        for x in (-1.6, 0, 1.6):  # motor lead along the inner strut
            k.add(m, "accent" if x == 0 else "rubber", tube([(x, yb + 0.9 - HUB_Y, -r * 0.8), (x, yb + 0.9 - HUB_Y, -(arm_len - 24))], 0.75, 4))
    # moulded centre: beams from the ducts to the electronics tray
    k.add(m, "frame", box(7, yb - ya, arm_len - 22 - r * 0.7, (0, (ya + yb) / 2 - HUB_Y, -(r * 0.7 + arm_len - 22) / 2), 0.9))
    sh = -8 if st == 1 else 0
    tray = [(12, -30 + sh), (22, -20 + sh), (22, 20), (12, 30)]
    k.add(f, "frame", plate(outline(sym(tray), 2), yb - ya, ya, 0.7, [outline(sym([(8, -20 + sh), (15, -12 + sh), (15, 12), (8, 20)]), 1.5)]))
    if st == 1:
        k.add(f, "frame", *[box(9, 7, 15, (sx * 77.6, y0 + 5, 20.8), 0.8, ry=-15 * sx) for sx in (-1, 1)])
    # all-in-one flight controller on rubber grommets, 45 degrees turned
    if st == 0:
        yy = yb + 5
        k.add("body", "pcb", box(27, 1.6, 27, (0, yy, 2), 0, ry=45))
        k.fine("body", "accent", *[cyl(2.4, 5, 8, (x, yb - 0.5, z + 2)) for x, z in ((0, 15), (0, -15), (15, 0), (-15, 0))])
        k.fine("body", "glass", *[box(4, 1.2, 4, (x, yy + 1.3, z + 2), ry=45) for x, z in ((6, 4), (-6, 4), (0, -6), (0, 9))], box(5, 1.2, 5, (0, yy - 1.4, 2), ry=45))
        k.fine("body", "steel", *[lathe([(0, 0), (2.2, 0), (1.8, 1), (0, 1)], 8, (x, yy + 0.8, z + 2)) for x, z in ((0, 15), (0, -15), (15, 0), (-15, 0))], box(5.5, 2.4, 6, (13, yy + 1.8, 13), 0.4, ry=45))
    # canopy
    cw = 25 if not big else 27
    top = 47 if not big else 43
    z0, z1 = (-40, 34) if st != 1 else (-56, 30)
    if st == 3:
        top, z0, z1 = 37, -46, 42
    prof = []
    n = 14
    for i in range(n):
        q = i / (n - 1)
        z = z0 + (z1 - z0) * q
        base = yb + 1
        w = cw * (0.6 + 0.4 * math.sin(math.pi * min(1, q * 1.15 + 0.08))) * (1 - 0.25 * q)
        w = min(w, clear_width(z, st, r_in + 5.6, cw))
        h = top * (1 - 0.6 * max(0, (q - 0.28) / 0.72) ** (1.7 if not big else 2.6)) * (0.84 + 0.16 * min(1, q / 0.25) ** 0.6)
        prof.append((z, base, max(w, 5), h))
    k.add(f, "accent", shell(prof, 1.1, 20, 2.3 if not big else 3.2))
    if big:  # spine fin and side vents of the bigger canopy
        zf = z0 + (z1 - z0) * 0.62
        k.add(f, "plate", loft([[(x, y, zf + z) for x, z in ((-0.9, -a), (0.9, -a), (0.9, b), (-0.9, b))] for y, a, b in ((yb + 24, 15, 15), (yb + 40, 9, 13), (yb + 50, -3, 13))]))
    k.fine(f, "glass", *[box(1.6, 9, 2.6, (sx * (prof[6][2] * 0.985), yb + 14, prof[6][0] - 7 + 6 * i), 0.5, rx=18) for sx in (-1, 1) for i in range(3)])
    q = 0.9 if not big else 1.12
    zc = z0 + 6
    k.mark(f"fpv_at{st}", (0, yb + top * (0.52 if st != 3 else 0.5), zc), radius=q)
    cxw = min(9.5 * q + 1.2, 12)
    k.add(f, "plate", *[box(1.8, top * 0.6, 11, (sx * cxw, yb + top * 0.32, zc + 1), 0.5) for sx in (-1, 1)])
    # lights, antennas, battery cradle
    tail_lights(k, f, ya + 4, 31 if st != 1 else 31, 20)
    if big:
        lollipop(k, f, (0, yb + 10, z1 - 3), 32, 28, "plate")
    else:
        k.add(f, "rubber", tube([(0, yb + 14, z1 - 6), (0, yb + 42, z1 + 8)], 1, 6))
        k.add(f, "copper", tube([(0, yb + 42, z1 + 8), (0, yb + 55, z1 + 14.5)], 0.7, 5))
    receiver_tubes(k, f, (8, yb + 2, 26), 24)
    w = c["batt"][2][0]
    for z in (-22, 22):
        k.add(f, "frame", *[box(3, 15, 9, (sx * (w / 2 + 3.2), ya - 6, z), 0.8) for sx in (-1, 1)])
        k.add(f, "frame", box(w + 9.4, 2.4, 9, (0, ya - 0.6, z), 0.6))
    k.mark(f"batt_at{st}", (0, ya - 1.8, 62 - c["lead"]), (0, -1, 0))
    i = 4 if st != 3 else 5
    k.mark(f"cam_at{st}", (0, prof[i][1] + prof[i][3] - 1.5, prof[i][0] + 1))


def cine_guards(k, st):
    """Ducts for the open frames: full height for the cinewhoop class and style 2."""
    full = k.c.get("ducts")
    f = f"frame{st}"
    r_in = (R if st != 2 else R * 0.92) + 2.2
    y0, y1 = k.ya + (3 if full else 6), 39
    ducts(k, st, f, y0, y1, r_in, 2.6, "accent" if not full else "frame", 2.4)
    if full:  # foam bumper round each duct
        ducts(k, st, f, y0 + 9, y0 + 18, r_in + 2.4, 1.6, "accent", 0)
    spokes(k, f"motor{st}", r_in, y0, (0, 100, 260), 6 if full else 7)


def prop(k, blades):
    """Twisted, cambered blades on a hub; turns with the leading edge first about +Y."""
    name = f"prop{blades}"
    c = k.c["chord"] * {2: 1.12, 3: 1.0, 4: 0.94}[blades]
    n = {2: 9, 3: 7, 4: 5}[blades] if not LO else 3
    hub = 6.6
    for b in range(blades):
        rings = []
        for i in range(n + 1):
            q = i / n
            r = hub * 0.7 + (R - hub * 0.7) * q ** (0.9)
            u = r / R
            ch = c * (7 + 9.5 * math.sin(math.pi * min(1, 0.08 + u * 0.86)) ** 0.9) * (1 if q < 1 else 0.55)
            tw = min(math.radians(36), math.atan2(108, 2 * math.pi * r)) * (1 if u > 0.2 else 0.8)
            th = 0.115 - 0.06 * u
            sweep = -2.4 * c * math.sin(math.pi * u) + (1.6 * u ** 6) * c
            sec = [(0, -th * 0.3), (0.42, 0.0), (0.18, th * 0.75), (-0.2, th * 0.75), (-0.58, 0.0)]
            if LO:
                sec = [(0.42, 0), (-0.1, th * 0.8), (-0.58, 0)]
            ring = []
            for x, y in sec:
                y += 0.09 * (1 - (x + 0.08) ** 2 * 4) if not LO else 0
                # leading edge high: the air is pushed down
                x, y = x * ch, y * ch
                ring.append((r, x * math.sin(tw) + y * math.cos(tw), -(x * math.cos(tw) - y * math.sin(tw)) + sweep))
            rings.append(ring)
        k.add(name, "prop", mv(loft(rings), ry=b * 360 / blades))
    h = HUB_H
    k.add(name, "prop", lathe([(0, -h), (hub - 0.8, -h), (hub, -h + 0.9), (hub, h - 0.9), (hub - 1.1, h), (0, h)] if not LO else [(0, -h), (hub, -h), (hub, h), (0, h)], 12))


def clearance(k):
    """No fixed part may stand in a propeller's way."""
    bad = False
    for st in range(4):
        q = 0.9 if st == 2 else 1
        rr = R * (0.92 if st == 2 else 1) + 0.4
        pts = []
        hubs = [(ARM * q * math.sin(a), HUB_Y, ARM * q * math.cos(a)) for a in motor_angles(st)]
        for (name, mat), ms in k.meshes.items():
            base = name.rstrip("0123456789") if name != "frame%d" % st else "frame"
            v, t = cat(*ms)
            # corners, edge middles and centres of all triangles
            a, b, c = v[t[:, 0]], v[t[:, 1]], v[t[:, 2]]
            p = np.concatenate([a, b, c, (a + b) / 2, (b + c) / 2, (a + c) / 2, (a + b + c) / 3])
            if name == f"frame{st}" or name == "body":
                pts.append((name, mat, p))
            elif name in ("motor", f"motor{st}"):
                for g, h in zip(motor_angles(st), hubs):
                    pts.append((name, mat, p @ rot(ry=math.degrees(g)).T + h))
            elif base in ("batt", "cam", "mount", "fpv"):
                at = next(m for m in k.marks if m[0] == ("cam" if base == "mount" else base) + f"_at{st}")
                scale = at[3] or 1
                p = p * scale * ((-1, -1, 1) if at[2][1] < 0 else (1, 1, 1)) + at[1]
                pts.append((name, mat, p))
        for name, mat, p in pts:
            for h in hubs:
                d = np.hypot(p[:, 0] - h[0], p[:, 2] - h[2])
                hit = (d < rr) & (d > 15.2 if name.startswith("motor") else d > 0) & (abs(p[:, 1] - HUB_Y) < 4.4)
                if hit.any():
                    bad = True
                    w = p[hit]
                    print(f"  CLASH {k.id} style {st}: {name}/{mat} {hit.sum()} near {w[np.argmin(d[hit])].round(1)} depth {rr - d[hit].min():.1f}")
                    break
    return not bad


def build(id):
    k = Craft(id)
    c = k.c
    small = c["s"] < 0.6
    for st in range(4):
        a_len = ARM * (0.9 if st == 2 else 1)
        for a in motor_angles(st):
            k.mark(f"hub{st}", (a_len * math.sin(a), HUB_Y, a_len * math.cos(a)), radius=R * (0.92 if st == 2 else 1))
        if c["kind"] == "whoop":
            whoop_frame(k, st)
        else:
            (open_frame if c["kind"] == "open" else pod_frame)(k, st)
            arm(k, st)
            if st == 2 or c.get("ducts"):
                cine_guards(k, st)
    motor(k, small)
    if c["kind"] == "open":
        stack(k, k.yb + 2.2)
    elif c["kind"] == "pod":
        k.add("body", "pcb", box(27, 1.6, 27, (0, k.yb + 4, 0), 0))
        k.fine("body", "glass", *[box(4, 1.2, 4, (x, k.yb + 5.4, z)) for x in (-8, 0, 8) for z in (-7, 5)])
        k.fine("body", "accent", *[cyl(2, 4, 8, (x, k.yb, z)) for x in (-11, 11) for z in (-11, 11)])
    fpv_camera(k)
    action_cams(k, c.get("cam") or {"whoop": 0.72, "pod": 0.66}.get(c["kind"], 0.72 if c.get("skeleton") else 0.8 if small else 0.92) if not c.get("tubes") else 0.7)
    batteries(k, c["kind"] == "whoop", c["kind"] != "open")
    for n in (2, 3, 4):
        prop(k, n)
    ok = clearance(k)
    k.save()
    return ok


if __name__ == "__main__":
    fine = True
    for id in sys.argv[1:] or CLASSES:
        for LO in (False, True):
            fine &= build(id)
    sys.exit(0 if fine else 1)
