"""Builds the fixed-wing aircraft: assets/models/<id>.baf, plus <id>_far.baf,
the coarse version for other players' aircraft.

  python tools/cad/fixed_wings.py [flying_wing pylon_racer explorer_glider twin_bush trainer]

Every aircraft is drawn in its own frame (mm, X right, Y up, -Z nose, wing
root leading edge at z = 0) and moved so the centre of gravity is the origin.
Only the right half is modelled; `put` mirrors the mesh, so both sides match
exactly. Flying surfaces are lofts of real aerofoil sections; decals are cut
out of the finished skin's own mesh and raised a little, so they always fit.
"""
import math
import os
import sys

import numpy as np
from scipy.interpolate import PchipInterpolator
from build123d import Align, Box, Edge, Face, Location, Plane, Pos, Solid, Text, Vector, Wire

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from baf import MATERIALS, Baf, smooth

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../assets/models")
FONT = next((f for f in ("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf") if os.path.exists(f)), None)
LO = False


# ---- meshes and simple solids ----

def outward(v, t):
    """Vertices and triangles as arrays, wound so the volume is positive."""
    v, t = np.asarray(v, float), np.asarray(t, int).reshape(-1, 3)
    a, b, c = (v[t[:, i]] - v.mean(0) for i in range(3))
    return (v, t[:, ::-1]) if np.einsum("ij,ij->i", a, np.cross(b, c)).sum() < 0 else (v, t)


def solids(s):
    """A shape, mesh, None or nested list of those, as a flat list."""
    if s is None:
        return []
    if isinstance(s, tuple):
        return [s]
    if isinstance(s, (list,)):
        return [q for p in s for q in solids(p)]
    return list(s.solids())


def rings(rows, caps=True):
    """Mesh through rings of equally many points; without caps the last ring
    joins the first."""
    n, m = len(rows), len(rows[0])
    if not caps:
        rows = rows + rows[:1]
        n += 1
    v, t = [p for r in rows for p in r], []
    for i in range(n - 1):
        for j in range(m):
            a, b, c, d = i * m + j, i * m + (j + 1) % m, (i + 1) * m + (j + 1) % m, (i + 1) * m + j
            t += [(a, b, c), (a, c, d)]
    if caps:
        t += [(0, j + 1, j) for j in range(1, m - 1)] + [((n - 1) * m, (n - 1) * m + j, (n - 1) * m + j + 1) for j in range(1, m - 1)]
    return outward(v, t)


def tube(p, q, r, r2=None, n=12, flat=1.0):
    """Round bar from p to q; `flat` squashes it into a streamlined strut."""
    if LO:
        n = max(4, n // 3)
    p, q = np.array(p, float), np.array(q, float)
    d = (q - p) / np.linalg.norm(q - p)
    a = np.cross(d, (0, 0, 1) if abs(d[2]) < 0.9 else (0, 1, 0))
    a /= np.linalg.norm(a)
    b = np.cross(d, a)
    ang = [2 * math.pi * k / n for k in range(n)]
    return rings([[tuple(c + rr * (a * math.cos(w) * flat + b * math.sin(w))) for w in ang] for c, rr in ((p, r), (q, r if r2 is None else r2))])


def lathe(profile, at=(0, 0, 0), to=(0, 0, 1), n=24, ring=False):
    """Turned part: (distance along the axis, radius) pairs from `at`; a
    ring has a closed profile and a hole."""
    if LO:
        n = 6 if n < 28 else 8
    d = np.array(to, float)
    a = np.cross(d, (1, 0, 0) if abs(d[0]) < 0.9 else (0, 1, 0))
    a /= np.linalg.norm(a)
    b = np.cross(d, a)
    at = np.array(at, float)
    return rings([[tuple(at + d * h + r * (a * math.cos(2 * math.pi * k / n) + b * math.sin(2 * math.pi * k / n))) for k in range(n)] for h, r in profile], not ring)


def box(c, size, rot=(0, 0, 0), r=0):
    """Block; with `r` a mesh with bevelled edges."""
    loc = Location(c, rot)
    if not r or LO:
        return loc * Box(*size)
    h = np.array(size) / 2
    r = min(r, h.min() * 0.9)
    v, idx = [], {}
    for s in np.ndindex(2, 2, 2):
        g = np.array(s) * 2 - 1
        for a in range(3):
            idx[(*s, a)] = len(v)
            v.append(g * (h - r * (np.arange(3) != a)))
    quads = []
    for a in range(3):
        b, d = (a + 1) % 3, (a + 2) % 3
        at = lambda sa, sb, sd, f: idx[(*[{a: sa, b: sb, d: sd}[k] for k in range(3)], f)]
        for sa in (0, 1):
            quads.append([at(sa, x, y, a) for x, y in ((0, 0), (1, 0), (1, 1), (0, 1))])
            for sb in (0, 1):
                quads.append([at(sa, sb, 0, a), at(sa, sb, 1, a), at(sa, sb, 1, b), at(sa, sb, 0, b)])
    tris = [t for q in quads for t in ((q[0], q[1], q[2]), (q[0], q[2], q[3]))] + [tuple(idx[(*s, a)] for a in range(3)) for s in np.ndindex(2, 2, 2)]
    v = np.array(v)
    # convex: every face can be turned outward on its own
    tris = [t if np.dot(np.cross(v[t[1]] - v[t[0]], v[t[2]] - v[t[0]]), v[list(t)].sum(0)) > 0 else t[::-1] for t in tris]
    m = np.array([[loc.wrapped.Transformation().Value(i, j) for j in range(1, 5)] for i in range(1, 4)])
    return v @ m[:, :3].T + m[:, 3], tris


def poly_prism(pts, axis="y", lo=-200, hi=200):
    """Polygon extruded along an axis; the points are the other two
    coordinates: (x, z) for y, (y, z) for x, (x, y) for z."""
    p3 = {"y": lambda a, b: (a, lo, b), "x": lambda a, b: (lo, a, b), "z": lambda a, b: (a, b, lo)}[axis]
    f = Face(Wire.make_polygon([Vector(*p3(*p)) for p in pts], close=True))
    d = {"y": Vector(0, 1, 0), "x": Vector(1, 0, 0), "z": Vector(0, 0, 1)}[axis] * (hi - lo)
    return Solid.extrude(f, d)


def rrect(x0, z0, x1, z1, r, n=4):
    """Corner points of a rounded rectangle."""
    if LO:
        return [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]
    out = []
    for cx, cz, a0 in ((x1 - r, z0 + r, -90), (x1 - r, z1 - r, 0), (x0 + r, z1 - r, 90), (x0 + r, z0 + r, 180)):
        out += [(cx + r * math.cos(math.radians(a0 + 90 * k / n)), cz + r * math.sin(math.radians(a0 + 90 * k / n))) for k in range(n + 1)]
    return out


def clip(shapes, tool):
    """What of `shapes` lies inside `tool`."""
    out = []
    for s in solids(shapes):
        for c in solids(tool):
            r = s & c
            out += solids(r) if r is not None else []
    return out


def cut(shapes, *tools):
    out = solids(shapes)
    for c in solids(list(tools)):
        out = [q for s in out for q in solids(s - c)]
    return out


# ---- aerofoils and flying surfaces ----

class Foil:
    """Four-digit thickness form on a mean line; `reflex` bends its tail up."""

    def __init__(self, t, m=0.0, p=0.4, reflex=False, te=0.008):
        self.t, self.m, self.p, self.reflex, self.te = t, m, p, reflex, te

    def half(self, x):
        return 5 * self.t * (0.2969 * math.sqrt(x) - 0.1260 * x - 0.3516 * x ** 2 + 0.2843 * x ** 3 - 0.1036 * x ** 4) + self.te / 2 * x

    def mean(self, x):
        if self.reflex:
            return self.m * 8.2 * x * (1 - x) * (0.86 - x)
        m, p = self.m, self.p
        return m / p ** 2 * (2 * p * x - x * x) if x < p else m / (1 - p) ** 2 * (1 - 2 * p + 2 * p * x - x * x)


class FlatFoil(Foil):
    """Clark Y, the classic flat-bottomed section: ordinates in % of chord."""
    XS = np.array([0, 1.25, 2.5, 5, 7.5, 10, 15, 20, 30, 40, 50, 60, 70, 80, 90, 95, 100]) / 100
    UP = np.array([3.5, 5.45, 6.5, 7.9, 8.85, 9.6, 10.69, 11.36, 11.7, 11.4, 10.52, 9.15, 7.35, 5.22, 2.8, 1.49, 0.12]) / 100
    DN = np.array([3.5, 1.93, 1.47, 0.93, 0.63, 0.42, 0.15, 0.03, 0, 0, 0, 0, 0, 0, 0, 0, 0]) / 100

    def __init__(self, te=0.008):
        super().__init__(0.117, te=te)
        # over the root of x the round nose is a smooth curve
        self.q = np.linspace(0, 1, 801)
        up, dn = (PchipInterpolator(np.sqrt(self.XS), y)(self.q) for y in (self.UP, self.DN))
        self.h, self.c = (up - dn) / 2, (up + dn) / 2

    def half(self, x):
        return float(np.interp(math.sqrt(x), self.q, self.h)) + self.te / 2 * x

    def mean(self, x):
        return float(np.interp(math.sqrt(x), self.q, self.c)) + self.te / 2 * x


def section(foil, st):
    """Outline at one station: x, y, z of the leading edge, chord, twist,
    thickness factor."""
    x, y, z, c, tw, th = st
    n = (5 if foil.t > 0.09 else 4) if LO else 18
    us = [(0.5 - 0.5 * math.cos(math.pi * k / n)) ** 1.15 for k in range(n + 1)]
    co, si = math.cos(math.radians(tw)), math.sin(math.radians(tw))

    def put(u, s):
        a, b = (u - 0.25) * c, (foil.mean(u) + s * foil.half(u) * th) * c
        return Vector(x, y + b * co - a * si, z + c / 4 + a * co + b * si)
    up, dn = [put(u, 1) for u in us], [put(u, -1) for u in us]
    if LO:
        return Wire.make_polygon(up + dn[:0:-1], close=True)
    return Wire([Edge.make_spline(up), Edge.make_line(up[-1], dn[-1]), Edge.make_spline(dn[::-1])])


class Surface:
    """A wing or tail panel along +X, with one control surface cut out."""

    def __init__(self, foil, stations, hinge=None):
        """hinge: (x0, x1, chord fraction at x0, at x1)"""
        self.foil, self.st = foil, [(*s, *(0.0, 1.0)[len(s) - 4:]) for s in stations]
        self.xs, self.cols = [q[0] for q in self.st], np.array(self.st, float).T
        secs = [section(foil, q) for q in self.st]
        self.solid = Solid.loft(secs, ruled=True)
        self.hinge = hinge
        if not hinge:
            return
        x0, x1, f0, f1 = hinge
        self.a, ra = self.hinge_at(x0, f0)
        self.b, rb = self.hinge_at(x1, f1)
        d = (self.b - self.a) / np.linalg.norm(self.b - self.a)
        self.axis, self.pivot, self.r = tuple(d), tuple((self.a + self.b) / 2), (ra + rb) / 2
        a, b = self.a - d * 25, self.b + d * 25
        k = (rb - ra) / np.linalg.norm(self.b - self.a) * 25
        ra, rb = max(ra - k, 0.6), max(rb + k, 0.6)
        g = 0.8
        slope = (self.b[2] - self.a[2]) / (x1 - x0)

        def aft(e):
            z = [self.a[2] + slope * (x - x0) for x in (x0 - e, x1 + e)]
            return poly_prism([(x0 - e, z[0]), (x1 + e, z[1]), (x1 + e, z[1] + 400), (x0 - e, z[0] + 400)])

        def slab(e):
            return poly_prism([(x0 - e, -500), (x1 + e, -500), (x1 + e, 1500), (x0 - e, 1500)])

        def nose(e):
            length = float(np.linalg.norm(b - a))
            pl = Plane(origin=Vector(*a), z_dir=Vector(*d))
            return Solid.make_cone(ra + e, rb + e, length, plane=pl) if abs(ra - rb) > 1e-3 else Solid.make_cylinder(ra + e, length, plane=pl)
        self.cut_fixed = [aft(g / 2), nose(g) & slab(g / 2)] if not LO else [aft(0.0)]
        self.cut_move = [aft(-g / 2), nose(0) & slab(-g / 2)] if not LO else [aft(-g / 2)]

    def station(self, x):
        xs = [s[0] for s in self.st]
        return [float(np.interp(x, xs, [s[k] for s in self.st])) for k in range(6)]

    def at(self, x, u, side=1, up=0.0):
        """Point on the skin at chord fraction u."""
        _, y, z, c, tw, th = self.station(x)
        a, b = (u - 0.25) * c, (self.foil.mean(u) + side * self.foil.half(u) * th) * c + side * up
        co, si = math.cos(math.radians(tw)), math.sin(math.radians(tw))
        return np.array((x, y + b * co - a * si, z + c / 4 + a * co + b * si))

    def hinge_at(self, x, u):
        p, q = self.at(x, u, 1), self.at(x, u, -1)
        return (p + q) / 2, np.linalg.norm(p - q) / 2 * 0.97

    def normals(self, p):
        """Exact skin normals at points, and which points are on the skin."""
        def height(x, z, s):
            _, y, z0, c, tw, th = (np.interp(x, self.xs, q) for q in self.cols)
            u = np.clip((z - z0) / c, 1e-5, 1)
            mean = np.vectorize(self.foil.mean)(u)
            return y + (mean + s * np.vectorize(self.foil.half)(u) * th) * c - np.tan(np.radians(tw)) * (u - 0.25) * c, u
        x, y, z = p.T
        hu, u = height(x, z, 1)
        hd, _ = height(x, z, -1)
        s = np.where(np.abs(y - hu) < np.abs(y - hd), 1, -1)
        lo, hi = np.maximum(x - 3, self.xs[0]), np.minimum(x + 3, self.xs[-1])
        dx = np.where(s > 0, height(hi, z, 1)[0] - height(lo, z, 1)[0], height(hi, z, -1)[0] - height(lo, z, -1)[0]) / (hi - lo)
        e = 0.15
        dz = np.where(s > 0, height(x, z + e, 1)[0] - height(x, z - e, 1)[0], height(x, z + e, -1)[0] - height(x, z - e, -1)[0]) / (2 * e)
        n = np.stack([-dx * s, s * 1.0, -dz * s], 1)
        n[u < 0.004] = (0, 0, -1)
        n[u > 0.995] = 0
        n /= np.maximum(np.linalg.norm(n, axis=1), 1e-9)[:, None]
        return n, (np.minimum(np.abs(y - hu), np.abs(y - hd)) < 0.35) | (u < 0.004)

    def fixed(self):
        return cut(self.solid, *self.cut_fixed) if self.hinge else solids(self.solid)

    def moving(self):
        return clip(self.solid, self.cut_move)

    def in_gap(self, tri):
        """Whether triangles are on the round faces inside the hinge."""
        if not self.hinge or LO:
            return np.zeros(len(tri), bool)
        d = np.cross(tri - self.a, self.axis)
        x = tri.mean(1)[:, 0]
        return (np.linalg.norm(d, axis=2) < self.r + 1.5).all(1) & (x > self.a[0] - 1) & (x < self.b[0] + 1)

    def along(self, x0, x1, u0, u1, n=5):
        """Band between two chord fractions, as (x, z) pieces."""
        xs = np.linspace(x0, x1, 2 if LO else n)
        z = lambda x, u: self.station(x)[2] + self.station(x)[3] * u
        return [[(a, z(a, u0)), (b, z(b, u0)), (b, z(b, u1)), (a, z(a, u1))] for a, b in zip(xs, xs[1:])]

    def slant(self, x0, w, lean, u0=-0.1, u1=1.1):
        """Stripe across the chord, `w` wide, leaning outwards going aft."""
        _, _, z, c, _, _ = self.station(x0)
        return [[(x0, z + u0 * c), (x0 + w, z + u0 * c), (x0 + w + lean, z + u1 * c), (x0 + lean, z + u1 * c)]]


class Body:
    """Fuselage loft through (z, top, bottom, width, squareness) stations,
    rounded off over the first cap0 and last cap1 mm."""

    def __init__(self, keys, cap0=0.0, cap1=0.0, seg=24, step=13):
        k = np.array([(*q, 2.4)[:5] for q in keys], float)
        self.f, self.za, self.zb, self.cap0, self.cap1 = PchipInterpolator(k[:, 0], k[:, 1:]), k[0, 0], k[-1, 0], cap0, cap1
        zs = list(np.linspace(self.za + cap0, self.zb - cap1, 4 if LO else step))
        w = (60, 25) if LO else (80, 65, 48, 30, 14)
        if cap0:
            zs = [self.za + cap0 * (1 - math.sin(math.radians(a))) for a in w] + zs
        if cap1:
            zs += [self.zb - cap1 * (1 - math.sin(math.radians(a))) for a in w[::-1]]
        n, wires = 8 if LO else seg, []
        for z in zs:
            cy, hh, hw, e = (float(q) for q in self.size(z))
            pts = []
            for j in range(n):
                a = 2 * math.pi * j / n + (math.pi / n if LO else 0)
                c, d = math.cos(a), math.sin(a)
                pts.append(Vector(math.copysign(abs(c) ** (2 / e), c) * hw, cy + math.copysign(abs(d) ** (2 / e), d) * hh, z))
            wires.append(Wire.make_polygon(pts, close=True) if LO else Wire([Edge.make_spline(pts, periodic=True)]))
        self.solid = Solid.loft(wires, ruled=True)

    def size(self, z):
        """Centre height, half height, half width, squareness."""
        t, b, w, e = np.moveaxis(self.f(np.clip(z, self.za, self.zb)), -1, 0)
        s = np.ones_like(t)
        if self.cap0:
            s = s * np.sqrt(np.clip(1 - np.clip((self.za + self.cap0 - z) / self.cap0, 0, 1) ** 2, 1e-4, 1))
        if self.cap1:
            s = s * np.sqrt(np.clip(1 - np.clip((z - self.zb + self.cap1) / self.cap1, 0, 1) ** 2, 1e-4, 1))
        return (t + b) / 2, (t - b) / 2 * s, w / 2 * s, e

    def level(self, x, y, z):
        """1 on the skin, less inside."""
        cy, hh, hw, e = self.size(z)
        return (np.abs(x / hw) ** e + np.abs((y - cy) / hh) ** e) ** (1 / e)

    def clamp(self, p):
        """Pull stray mesh points back to the skin."""
        k = np.maximum(self.level(*p.T), 1)[:, None]
        c = np.stack([p[:, 0] * 0, self.size(p[:, 2])[0], p[:, 2]], 1)
        return c + (p - c) / k

    def normals(self, p):
        f = self.level
        x, y, z = p.T
        d = 0.2
        n = np.stack([f(x + d, y, z) - f(x - d, y, z), f(x, y + d, z) - f(x, y - d, z), f(x, y, z + d) - f(x, y, z - d)], 1)
        return n / np.maximum(np.linalg.norm(n, axis=1), 1e-9)[:, None], np.abs(f(x, y, z) - 1) < 0.02

    def top(self, z):
        return float(self.f(z)[0])

    def bottom(self, z):
        return float(self.f(z)[1])


# ---- decals ----

def lettering(text, size, at, axis="y", sign=1):
    """Letters as triangles, to be read from outside: on top (axis y) with
    the tops forward, on the sides (axis x) running along the fuselage."""
    if LO:
        return []
    v, t = Text(text, font_size=size, font_path=FONT, align=(Align.CENTER, Align.CENTER)).tessellate(0.02 * size, 0.8)
    q = [(at[0] + p.X, at[1] - p.Y) if axis == "y" else (at[0] + p.Y, at[1] - sign * p.X) for p in v]
    return [[q[i] for i in f] for f in t]


def band(a, b):
    return [[(-90, a), (90, a), (90, b), (-90, b)]]


def outline(pts):
    """A polygon as convex pieces."""
    v, t = Face(Wire.make_polygon([Vector(a, b) for a, b in pts], close=True)).tessellate(0.1, 0.5)
    return [[(v[i].X, v[i].Y) for i in f] for f in t]


def cut_skin(v, n, t, axis, pieces, side):
    """Triangles of a mesh inside convex outlines seen along an axis."""
    k = "xyz".index(axis)
    a, b = [(1, 2), (0, 2), (0, 1)][k]
    fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    fn /= np.maximum(np.linalg.norm(fn, axis=1), 1e-12)[:, None]
    if side:
        t = t[fn[:, k] * side > 0.05]
    flat = v[:, (a, b)]
    lo, hi = flat[t].min(1), flat[t].max(1)
    ov, on, ot = [], [], []
    for poly in pieces:
        q = np.array(poly, float)
        area = sum(q[i][0] * q[(i + 1) % len(q)][1] - q[(i + 1) % len(q)][0] * q[i][1] for i in range(len(q)))
        if abs(area) < 1e-6:
            continue
        q = q if area > 0 else q[::-1]
        for tri in t[((hi >= q.min(0)) & (lo <= q.max(0))).all(1)]:
            pts = [np.concatenate([v[i], n[i]]) for i in tri]
            for i in range(len(q)):
                o, e = q[i], q[(i + 1) % len(q)] - q[i]
                d = [e[0] * (p[b] - o[1]) - e[1] * (p[a] - o[0]) for p in pts]
                new = []
                for j in range(len(pts)):
                    p1, p2, d1, d2 = pts[j], pts[(j + 1) % len(pts)], d[j], d[(j + 1) % len(pts)]
                    if d1 >= 0:
                        new.append(p1)
                    if (d1 > 0 > d2) or (d1 < 0 < d2):
                        new.append(p1 + (p2 - p1) * (d1 / (d1 - d2)))
                pts = new
                if len(pts) < 3:
                    break
            if len(pts) >= 3:
                m = len(ov)
                ov += [p[:3] for p in pts]
                on += [p[3:] / max(np.linalg.norm(p[3:]), 1e-9) for p in pts]
                ot += [(m, m + i, m + i + 1) for i in range(1, len(pts) - 1)]
    return weld(np.array(ov), np.array(on), ot) if ov else None


def weld(v, n, t):
    ids, keep, to = {}, [], []
    for i, (p, q) in enumerate(zip(v, n)):
        k = (*np.round(p * 200).astype(int), *np.round(q * 12).astype(int))
        if k not in ids:
            ids[k] = len(keep)
            keep.append(i)
        to.append(ids[k])
    t = [tuple(to[i] for i in f) for f in t]
    v, n = v[keep], n[keep]
    return v, n, np.array([f for f in t if len(set(f)) == 3 and np.linalg.norm(np.cross(v[f[1]] - v[f[0]], v[f[2]] - v[f[0]])) > 1e-4]).reshape(-1, 3)


# ---- fittings ----

class Craft(Baf):
    """Collects shapes per part and material, mirrored where asked."""

    def __init__(self, origin):
        super().__init__()
        self.o, self.mesh = np.array(origin, float), {}

    def put(self, name, mat, shape, mirror=False, loc=None, tol=0.12, ang=0.32, crease=35.0, pivot=None, axis=(0, 1, 0), like=None):
        """mirror=True adds the other half to the same part; a name with `_r`
        gets a mirrored `_l` twin part. `loc` is a placement in the aircraft.
        `like` is the Surface or Body that knows the exact normals. Returns
        the skin for `paint`."""
        if LO:
            tol, ang, crease = 1.2, 0.9, max(crease, 50)
        kw = dict(name=name, mirror=mirror, loc=loc, pivot=pivot, axis=axis)
        skin = []
        for s in solids(shape):
            if isinstance(s, tuple):
                v, t = s
            else:
                vs, t = s.tessellate(tol, ang)
                v = [(p.X, p.Y, p.Z) for p in vs]
            v, t = outward(v, t)
            if isinstance(like, Body) and not LO:
                v = like.clamp(v)
            v, n, t = (np.array(q) for q in smooth([tuple(p) for p in v], [tuple(int(i) for i in q) for q in t], crease))
            if not len(t):
                continue
            if like is not None:
                m, on = like.normals(v)
                ok = (on | LO) & ((m * n).sum(1) > (0.5 if LO else 0.8))
                n[ok] = m[ok]
            skin.append((v, n, t))
            self.mesh_in(v, n, t, mat, **kw)
        return skin, kw, like

    def mesh_in(self, v, n, t, mat, name, mirror=False, loc=None, pivot=None, axis=(0, 1, 0)):
        m = np.eye(4)[:3] if loc is None else np.array([[loc.wrapped.Transformation().Value(r, c) for c in range(1, 5)] for r in range(1, 4)])
        v, n = v @ m[:, :3].T + m[:, 3] - self.o, n @ m[:, :3].T
        twin = mirror and "_r" in name
        for side in ((1, -1) if mirror else (1,)):
            f = (side, 1, 1)
            e = self.mesh.setdefault((name.replace("_r", "_l") if twin and side < 0 else name, mat), [(0, 0, 0), (0, 1, 0), [], [], []])
            if pivot is not None:
                pv, ax = m[:, :3] @ np.array(pivot, float) + m[:, 3] - self.o, m[:, :3] @ np.array(axis, float)
                if twin and side < 0:
                    pv, ax = pv * f, ax * (1, -1, -1)
                e[0], e[1] = tuple(float(q) for q in pv), tuple(float(q) for q in ax)
            k = len(e[2])
            e[2] += [tuple(p) for p in v * f]
            e[3] += [tuple(p) for p in n * f]
            e[4] += [tuple(int(i) + k for i in q) for q in (t if side > 0 else t[:, ::-1])]

    def paint(self, skins, mat, pieces, axis="y", side=0, fat=0.4, rim=True, half=0):
        """Raised decal on skins from `put`: convex outlines seen along an
        axis, on the faces turned to `side`. half=-1: only the mirrored
        left wing, with the outlines in its own coordinates."""
        if LO:
            fat, rim = fat + 0.9, False
        for skin, kw, like in skins if isinstance(skins, list) else [skins]:
            for v, n, t in skin:
                if isinstance(like, Surface):
                    t = t[~like.in_gap(v[t])]
                k = dict(kw)
                if half:
                    k["mirror"] = False
                if half < 0:
                    if "_r" in k["name"]:
                        continue
                    v, n, t = v * (-1, 1, 1), n * (-1, 1, 1), t[:, ::-1]
                got = cut_skin(v, n, t, axis, pieces, side)
                if got is None or not len(got[2]):
                    continue
                w, m, f = got
                top = w + m * fat
                if rim:
                    # walls down to the skin along the outline
                    key = [tuple(np.round(p * 100).astype(int)) for p in w]
                    seen = {}
                    for q in f:
                        for i in range(3):
                            a, b = q[i], q[(i + 1) % 3]
                            seen.setdefault(frozenset((key[a], key[b])), []).append((a, b))
                    wv, wn, wt = [], [], []
                    for es in seen.values():
                        if len(es) == 1:
                            a, b = es[0]
                            d = np.cross(w[b] - w[a], m[a])
                            d /= max(np.linalg.norm(d), 1e-9)
                            i = len(wv)
                            wv += [top[a], w[a], w[b], top[b]]
                            wn += [d] * 4
                            wt += [(i, i + 1, i + 2), (i, i + 2, i + 3)]
                    if wv:
                        self.mesh_in(np.array(wv), np.array(wn), np.array(wt), mat, **k)
                self.mesh_in(top, m, f, mat, **k)

    def hub(self, at, axis, radius):
        self.add("hub", "prop", pivot=tuple(np.array(at) - self.o), axis=axis, radius=radius)

    def finish(self, name):
        # a moving part's pivot has to be the same in every material
        piv = {n: (p, a) for (n, _), (p, a, *_) in self.mesh.items() if any(p)}
        for (n, mat), (_, _, v, nn, t) in self.mesh.items():
            p, a = piv.get(n, ((0, 0, 0), (0, 1, 0)))
            assert len(v) < 65536
            self.parts.append((n, MATERIALS.index(mat), p, a, 0.0, v, nn, t))
        os.makedirs(OUT, exist_ok=True)
        by = {}
        for (l, n), q in sorted(getattr(self, 'stat', {}).items(), key=lambda q: -q[1])[:22]:
            print('   ', l, n, q, open(__file__).read().split(chr(10))[l - 1].strip()[:90])
        for q in self.parts:
            by[q[0]] = by.get(q[0], 0) + len(q[7])
        print("  ", by)
        self.save(os.path.join(OUT, f"{name}{'_far' if LO else ''}.baf"))


def props(c, r, pitch, chord, hub_r=6.5, hub_h=7.0):
    """prop2/3/4 around the origin: thrust and right-hand spin along +Y."""
    rows, m = (3, 2) if LO else (13, 5)
    for n in (2, 3, 4):
        k = {2: 1.0, 3: 0.92, 4: 0.84}[n]
        mesh = []
        for b in range(n):
            ring = []
            for i in range(rows + 1):
                f = i / rows
                x = hub_r * 0.5 + (r - hub_r * 0.5) * (f if LO else math.sin(f * math.pi / 2) ** 0.9)
                q = x / r
                ch = chord * k * (0.42 + 1.9 * q * (1 - q) ** 0.75 + 0.16 * q) * (math.sqrt(max(0.0, 1 - ((q - 0.86) / 0.14) ** 2)) * 0.8 + 0.2 if q > 0.86 else 1)
                beta = min(math.atan2(pitch, 2 * math.pi * max(x, hub_r)), 0.95)
                th = 0.16 - 0.08 * q
                up, dn = [], []
                for j in range(m + 1):
                    u = 0.5 - 0.5 * math.cos(math.pi * j / m)
                    cam, h = 0.045 * 4 * u * (1 - u), th * 1.9 * math.sqrt(u) * (1 - u) + 0.012
                    up.append((u - 0.4, cam + h * 0.6))
                    dn.append((u - 0.4, cam - h * 0.4))
                pts = []
                for u, h in up + dn[::-1]:
                    # leading edge at -Z and higher: it moves that way
                    z, y = u * ch, h * ch
                    zz, yy = z * math.cos(beta) + y * math.sin(beta), y * math.cos(beta) - z * math.sin(beta)
                    a = 2 * math.pi * b / n
                    pts.append((x * math.cos(a) + zz * math.sin(a), yy, zz * math.cos(a) - x * math.sin(a)))
                ring.append(pts)
            mesh.append(rings(ring))
        mesh.append(lathe([(-hub_h / 2, hub_r - 0.8), (-hub_h / 2 + 0.8, hub_r), (hub_h / 2 - 0.8, hub_r), (hub_h / 2, hub_r - 0.8)], to=(0, 1, 0), n=20))
        o, c.o = c.o, np.zeros(3)
        c.put(f"prop{n}", "prop", mesh, crease=40)
        c.o = o


def motor(c, at, to, d=28.0, h=26.0, mirror=False, shaft=12.0, nut=True):
    """Outrunner on its cross mount: `at` the mount, `to` the shaft's way."""
    at, to = np.array(at, float), np.array(to, float)
    p = lambda k: tuple(at + to * k)
    r = d / 2
    if LO:
        c.put("body", "bell", lathe([(0, r), (h, r), (h + 3, r * 0.5)], at, to), mirror)
        return
    side = np.cross(to, (1, 0, 0) if abs(to[0]) < 0.9 else (0, 1, 0))
    c.put("body", "steel", [tube(tuple(at + side * s * r * 1.12 - to * 0.5), tuple(at + side * s * r * 1.12 + to * 2.6), 3.6, n=8) for s in (1, -1)], mirror)
    other = np.cross(to, side)
    c.put("body", "steel", [tube(tuple(at + other * s * r * 1.12 - to * 0.5), tuple(at + other * s * r * 1.12 + to * 2.6), 3.6, n=8) for s in (1, -1)], mirror)
    c.put("body", "steel", [tube(tuple(at - q * r * 1.12 + to * 1), tuple(at + q * r * 1.12 + to * 1), 2.4, n=8) for q in (side, other)], mirror)
    c.put("body", "plate", lathe([(0, r * 0.7), (3, r * 0.92), (4.5, r * 0.92), (5.5, r * 0.6)], at, to), mirror)
    # windings: one lump per stator tooth
    teeth = [math.radians(30 * k) for k in range(12)]
    c.put("body", "copper", [tube(tuple(at + (side * math.cos(a) + other * math.sin(a)) * r * 0.70 + to * 4.5), tuple(at + (side * math.cos(a) + other * math.sin(a)) * r * 0.70 + to * 9), r * 0.17, n=6) for a in teeth], mirror)
    bell = lathe([(7, r * 0.9), (7, r), (h - 3.5, r), (h - 1.2, r * 0.92), (h, r * 0.72)], at, to, 26)
    c.put("body", "bell", bell, mirror)
    # magnets' ring and the bell's cooling windows
    c.put("body", "accent", lathe([(8.2, r + 0.35), (10.2, r + 0.35)], at, to, 26), mirror)
    c.put("body", "rubber", [tube(tuple(at + (side * math.cos(a) + other * math.sin(a)) * r * 0.55 + to * (h - 0.6)), tuple(at + (side * math.cos(a) + other * math.sin(a)) * r * 0.55 + to * (h + 0.25)), r * 0.15, n=6) for a in [math.radians(45 * k) for k in range(8)]], mirror)
    c.put("body", "steel", tube(p(h - 1), p(h + shaft), 2.5, n=10), mirror)
    if nut:
        c.put("body", "accent", lathe([(h + shaft - 1, 5.2), (h + shaft + 4, 5.2), (h + shaft + 8, 3.6), (h + shaft + 10, 1.2)], at, to, 6), mirror, crease=20)


def spinner(c, at, to, r, length, mirror=False, mat="accent"):
    prof = [(0, r * 0.96), (0.8, r)] + [(0.8 + (length - 0.8) * f, r * math.sqrt(max(0.0, 1 - f ** 1.9)) * (1 - 0.12 * f) + 0.3) for f in ((0.6, 1) if LO else (0.2, 0.4, 0.6, 0.77, 0.89, 0.97, 1))]
    c.put("body", mat, lathe(prof, at, to, 24), mirror)
    if not LO:
        c.put("body", "steel", lathe([(-1.6, r * 1.01), (0, r * 1.01)], at, to, 24), mirror)


def lollipop(c, foot, up, h=48.0, mat="accent"):
    """Circular-polarised video antenna."""
    p, d = np.array(foot, float), np.array(up, float) / np.linalg.norm(up)
    c.put("body", "steel", tube(p - d * 3, p + d * 6, 3.4, n=6), crease=20)
    c.put("body", "rubber", tube(p + d * 4, p + d * (h - 9), 1.5, n=8))
    c.put("body", mat, lathe([(h - 12, 3), (h - 11, 8), (h - 9, 9.4), (h - 3, 9.4), (h - 0.8, 8), (h, 4)], p, d, 20))


def servo(c, surf, name, x, u_servo, side, loc=None, arm=13.0, mirror=True):
    """Servo let into the skin, arm, pushrod and horn. The rod runs on
    through the horn, so the horn slides along it when it turns."""
    if LO:
        return
    x0, x1, f0, f1 = surf.hinge
    t = (x - x0) / (x1 - x0)
    hp = surf.a + (surf.b - surf.a) * t
    s = surf.at(x, u_servo, side)
    g = surf.at(x, u_servo - 0.02, side) - surf.at(x, u_servo + 0.02, side)
    tilt = math.degrees(math.atan2(-g[1], -g[2]))
    c.put("body", "battery", box(tuple(s - (0, side * 3.2, 0)), (13, 10, 24), (-tilt, 0, 0), 0.8), mirror, loc)
    c.put("body", "rubber", box(tuple(s - (0, side * 2.6, 0)), (15.5, 7, 31), (-tilt, 0, 0), 1.0), mirror, loc)
    piv = s + np.array((5, side * 2, -5))
    tip = piv + (0, side * arm * 0.8, 0)
    c.put("body", "white", [tube(tuple(piv - (0, side * 2, 0)), tuple(piv + (0, side * 1.6, 0)), 3.4, n=12), tube(tuple(piv), tuple(tip + (0, side * 1.6, 0)), 2.5, 1.5, n=8, flat=0.5)], mirror, loc)
    x += 5
    hp = surf.a + (surf.b - surf.a) * ((x - x0) / (x1 - x0))
    top = hp + (0, side * arm, 0)
    c.put("body", "steel", [tube(tuple(tip), tuple(top + (0, 0, 7.5)), 0.9, n=6), tube(tuple(tip - (3, 0, 0)), tuple(tip + (2.4, 0, 0)), 1.3, n=6)], mirror, loc)
    c.put("body", "rubber", tube(tuple(top - (0, 0, 1.0) - (top - tip) * 0.13), tuple(top - (0, 0, 3)), 1.9, n=8), mirror, loc)
    horn = poly_prism([(hp[1] - side * 0.5, hp[2] + 1), (hp[1] + side * (arm + 2.2), hp[2] - 2.0), (hp[1] + side * (arm + 2.2), hp[2] + 2.2), (hp[1] + side * 1.5, hp[2] + 13), (hp[1] - side * 0.3, hp[2] + 13)], "x", x + 0.9 - 2.6, x + 0.9 - 1.2)
    c.put(name, "white", horn, mirror, loc, pivot=surf.pivot, axis=surf.axis)


def fpv(c, at, s=19.0):
    """Flight camera, turning about its middle."""
    at = np.array(at, float)
    k = s / 19
    pv = dict(pivot=at, axis=(1, 0, 0))
    if LO:
        c.put("fpv", "rubber", box(tuple(at), (s, s, s)), **pv)
        c.put("fpv", "lens", lathe([(s / 2, 6 * k), (s / 2 + 8 * k, 6 * k)], at, (0, 0, -1)), **pv)
        return
    c.put("fpv", "rubber", box(tuple(at + (0, 0, 2 * k)), (19 * k, 19 * k, 15 * k), r=1.6 * k), **pv)
    c.put("fpv", "accent", box(tuple(at + (0, 0, -6.4 * k)), (17 * k, 17 * k, 2.4 * k), r=1.0 * k), **pv)
    c.put("fpv", "rubber", lathe([(6 * k, 7.6 * k), (11 * k, 7.6 * k), (11.6 * k, 7 * k), (15 * k, 7 * k), (15.6 * k, 6.4 * k), (15.6 * k, 5.6 * k), (14.2 * k, 5.4 * k)], at, (0, 0, -1), 24), **pv)
    c.put("fpv", "lens", lathe([(13 * k, 5.6 * k), (14.6 * k, 5.4 * k), (15.4 * k, 3.6 * k), (15.9 * k, 1.2 * k)], at, (0, 0, -1), 20), **pv)
    c.put("fpv", "steel", [tube(at + (s2 * 9 * k, 0, 0), at + (s2 * 11 * k, 0, 0), 2.2 * k, n=6) for s2 in (1, -1)], **pv, crease=20)


def cams(c, foot):
    """cam0 action camera and cam1 naked camera, on a mount at `foot`."""
    f = np.array(foot, float)
    pv = dict(pivot=f, axis=(1, 0, 0))
    m = f + (0, 24, 0)
    if LO:
        c.put("cam0", "rubber", box(tuple(m), (44, 32, 24)), **pv)
        c.put("cam1", "rubber", box(tuple(f + (0, 15, 0)), (28, 20, 12)), **pv)
        return
    c.put("cam0", "accent", [box(tuple(f + (0, 3, 1)), (34, 10, 27), r=2.5), box(tuple(m + (0, -13.5, 1)), (49, 5, 26), r=1.5), box(tuple(m + (0, -4, 12)), (49, 22, 3), r=1.2)], **pv)
    c.put("cam0", "battery", box(tuple(m), (45, 33, 23), r=3), **pv)
    c.put("cam0", "rubber", [box(tuple(m + (-11, 4, -13)), (20, 20, 7), r=2.2), box(tuple(m + (0, 0, 0)), (49.5, 4, 26.5), r=1.2)], **pv)
    c.put("cam0", "lens", lathe([(15, 7.8), (17, 7.6), (17.6, 5), (18, 1.5)], m + (-11, 4, 0), (0, 0, -1), 22), **pv)
    c.put("cam0", "glass", box(tuple(m + (11, 3, -11.6)), (15, 13, 1), r=0.4), **pv)
    c.put("cam0", "led", tube(m + (18.5, -11, -11), m + (18.5, -11, -12), 1.2, n=8), **pv)
    c.put("cam0", "steel", tube(m + (12, 16, 2), m + (12, 17.6, 2), 4, n=14), **pv)
    n = f + (0, 15, 0)
    c.put("cam1", "accent", [box(tuple(f + (0, 2, 1)), (24, 8, 18), r=2), box(tuple(n + (0, 0, 4)), (32, 22, 3), r=1.2)], **pv)
    c.put("cam1", "pcb", box(tuple(n), (28, 19, 7), r=0.6), **pv)
    c.put("cam1", "steel", [tube(n + (sx * 12, sy * 7.5, -3), n + (sx * 12, sy * 7.5, -4.6), 1.6, n=6) for sx in (1, -1) for sy in (1, -1)], **pv)
    c.put("cam1", "rubber", lathe([(3, 8), (10, 8), (11, 7.2), (14, 7.2), (14, 6)], n, (0, 0, -1), 22), **pv)
    c.put("cam1", "lens", lathe([(12, 6.2), (14.4, 5.8), (15.2, 2)], n, (0, 0, -1), 18), **pv)


def gps(c, at):
    at = np.array(at, float)
    c.put("body", "battery", box(tuple(at + (0, 2, 0)), (24, 8, 24), r=2.2))
    c.put("body", "white", box(tuple(at + (0, 6.1, 0)), (18, 1, 18), r=0.4))


def surface(c, surf, name, mat, loc=None, mirror=True):
    """Fixed part into `body`, moving part under its own name."""
    out = [c.put("body", mat, surf.fixed(), mirror, loc, like=surf, ang=0.6, tol=0.2)]
    if surf.hinge:
        out.append(c.put(name, mat, surf.moving(), mirror, loc, pivot=surf.pivot, axis=surf.axis, like=surf, ang=0.7, tol=0.2))
    return out


# ---- the aircraft ----

def flying_wing():
    c = Craft((0, 6, 150))
    foil = Foil(0.112, 0.016, reflex=True, te=0.010)
    # 8 mm winglets stand on the tips
    w = Surface(foil, [(0, 0, 0, 272), (75, 0, 36, 254), (441.5, 0, 216, 166, -2.0, 0.9)], (96, 424, 0.765, 0.72))
    pod = Body([(-92, 28, -22, 62, 2.6), (-40, 42, -27, 78, 2.6), (40, 50, -29, 82, 2.6), (120, 47, -27, 78, 2.5), (190, 37, -21, 62, 2.4), (264, 24, -12, 36, 2.0)], 40)
    hull = cut(pod.solid, box((0, 14, -92), (23, 36, 76)))
    if not LO:
        hull = cut(hull, [box((s * 40, 14, z), (30, 13, 6), (-28, 0, 0)) for s in (1, -1) for z in (168, 180, 192)])
        c.put("body", "rubber", [box((25, 14, z), (6, 13, 6), (-28, 0, 0)) for z in (168, 180, 192)], True)
        c.put("body", "rubber", box((0, 14, -53), (23, 36, 2)))
    hull = c.put("body", "frame", hull, like=pod)
    skin = surface(c, w, "ail_r", "frame")
    # tape: leading edge, two slanted stripes and a tip block
    c.paint(skin, "accent", w.along(41, 378, -0.05, 0.085))
    c.paint(skin, "accent", w.slant(372, 90, 34))
    c.paint(skin, "accent", w.slant(205, 26, 34), side=1, fat=0.6)
    c.paint(skin, "white", w.slant(240, 9, 34), side=1, fat=0.6)
    if not LO:
        c.paint(skin, "accent", w.slant(330, 26, 34), side=-1, fat=0.6)
        c.paint(skin, "white", w.slant(318, 6, 34), side=-1, fat=0.6)
        # carbon spars, and the seam between centre section and panels
        c.paint(skin, "battery", w.along(41, 372, 0.30, 0.322), fat=0.3, rim=False)
        c.paint(skin, "battery", w.along(41, 330, 0.60, 0.612), fat=0.3, rim=False)
        c.paint(skin, "plate", w.slant(74, 1.6, 0), fat=0.3, rim=False)
        c.paint(skin, "white", lettering("BOSCO", 25, (142, 118)), side=1, rim=False, half=1)
        c.paint(skin, "white", lettering("FPV 900", 22, (-142, 118)), side=1, rim=False, half=-1)
        servo(c, w, "ail_r", 178, 0.42, -1)
    # battery hatch with its seal, latch, arrows and screws
    c.paint(hull, "plate", [rrect(-27, 14, 27, 146, 8)], side=1, fat=1.2)
    if not LO:
        c.paint(hull, "rubber", [rrect(-29.5, 11.5, 29.5, 148.5, 9)], side=1, fat=0.3, rim=False)
        c.paint(hull, "accent", [rrect(-6, 134, 6, 142, 3)], side=1, fat=2.4)
        c.paint(hull, "accent", [[(0, z - 10), (20, z), (20, z + 6), (0, z - 4)] for z in (40, 52)] + [[(0, z - 10), (-20, z), (-20, z + 6), (0, z - 4)] for z in (40, 52)], side=1, fat=1.6)
        c.put("body", "steel", [tube((x, pod.top(z) - 5, z), (x, pod.top(z) + 0.6, z), 2.4, n=8) for x in (-20, 20) for z in (22, 138)])
        # skid rails
        c.paint(hull, "rubber", [rrect(14, -30, 21, 200, 3), rrect(-21, -30, -14, 200, 3)], side=-1, fat=2.0)
    fin = Surface(Foil(0.05, te=0.03), [(-28, 0, 40, 126, 0, 1.2), (0, 0, 14, 154), (90, 0, 80, 90), (100, 0, 91, 76, 0, 0.9), (105, 0, 102, 62, 0, 0.75)])
    k = Location((445.5, 0, 208), (0, 0, 88))
    fins = c.put("body", "frame", fin.fixed(), True, k, like=fin)
    c.paint(fins, "accent", [[(58, -50), (120, -50), (120, 260), (58, 260)]], fat=0.5)
    c.paint(fins, "white", [[(50, -50), (54, -50), (54, 260), (50, 260)]], fat=0.5)
    c.put("body", "led", box((447.5, -4, 262), (5, 3.5, 34), r=1), True)
    c.paint(hull, "led", [rrect(1, 212, 6, 250, 1.5)], "x", fat=1.0)
    # motor on a firewall behind the pod
    c.put("body", "plate", box((0, 6, 265.5), (42, 42, 4), r=1.2))
    if not LO:
        c.put("body", "steel", [tube((x, y, 262), (x, y, 269), 2.2, n=6) for x in (-17, 17) for y in (-11, 23)])
    motor(c, (0, 6, 267.5), (0, 0, 1), 28, 25, shaft=13)
    c.hub((0, 6, 301), (0, 0, -1), 76)
    props(c, 76, 115, 17)
    fpv(c, (0, 14, -74))
    cams(c, (0, pod.top(-18) - 3, -18))
    if not LO:
        gps(c, (0, pod.top(168) - 3, 168))
        lollipop(c, (0, pod.top(205) - 2, 205), (0, 1, 0.12), 46)
        c.put("body", "rubber", tube((22, pod.top(150) - 10, 152), (62, pod.top(150) + 34, 178), 1.0, n=6), True)
    c.finish("flying_wing")


def pylon_racer():
    c = Craft((0, 0, 40))

    def st(x):
        ch = 134 * (0.34 + 0.66 * math.sqrt(max(0.0, 1 - (x / 350.5) ** 2.3)))
        return (x, x * 0.035, 0.30 * (134 - ch), ch, -1.2 * x / 350, 1.0 if x < 340 else 0.85)
    xs = (0, 180, 290, 350) if LO else (0, 60, 120, 170, 210, 245, 275, 300, 318, 331, 340, 346, 350)
    w = Surface(Foil(0.088, 0.014, te=0.008), [st(x) for x in xs], (140, 302, 0.765, 0.735))
    k = Location((0, -7, 0))
    f = Body([(-150, 19.5, -19.5, 39, 2.0), (-110, 24, -24.5, 47, 2.15), (-30, 27, -28, 53, 2.3), (60, 27, -27, 52, 2.3), (160, 19, -20, 38, 2.2), (280, 12, -10, 23, 2.0), (404, 8, -5, 14, 2.0)])
    can = Body([(-64, 30, 12, 28, 2.1), (-20, 46, 8, 38, 2.1), (40, 43, 6, 38, 2.1), (150, 17, 4, 20, 2.0)], 18)
    hull = f.solid
    if not LO:
        # cowl intakes with their bars, chin scoop, air outlets
        hull = cut(hull, [box((s * 26, 2, -122), (18, 17, 13)) for s in (1, -1)], [box((s * 27, 2, 96), (12, 9, 30), (0, s * 12, 0)) for s in (1, -1)], box((0, -29, -118), (18, 12, 22)))
        c.put("body", "rubber", [box((15, 2, -122), (5, 17, 13)), box((17, 2, 98), (5, 9, 30))], True)
        c.put("body", "rubber", box((0, -21, -118), (18, 3, 22)))
        c.put("body", "steel", [tube((21.5, y, -130), (21.8, y, -114), 0.9, n=6) for y in (-3, 2, 7)], True)
    hull = c.put("body", "white", hull, like=f)
    c.paint(hull, "frame", band(-151, -72))
    c.paint(hull, "accent", band(-72, -64))
    c.paint(hull, "accent", [[(-4, 164), (-4, 285), (4, 285), (6, 164)]], "x")
    c.paint(hull, "frame", [[(-9, 164), (-6, 164), (-5.5, 285), (-7, 285)]], "x")
    # wing: white centre, dark band, accent tips
    skin = surface(c, w, "ail_r", "white", k)
    c.paint(skin, "accent", w.slant(246, 200, -14))
    c.paint(skin, "frame", w.slant(212, 22, -14))
    if not LO:
        c.paint(skin, "white", w.slant(262, 5, -14), side=1, fat=0.7)
        # checks under the wing for the pylon judges
        c.paint(skin, "frame", [[(84 + i * 22, 14 + j * 22), (106 + i * 22, 14 + j * 22), (106 + i * 22, 36 + j * 22), (84 + i * 22, 36 + j * 22)] for i in range(5) for j in range(4) if (i + j) % 2 == 0], side=-1, rim=False)
        c.paint(skin, "battery", w.along(33, 205, 0.31, 0.318), side=-1, fat=0.3, rim=False)
        c.paint(skin, "frame", lettering("BOSCO", 27, (112, 56)), side=1, rim=False, half=1)
        c.paint(skin, "accent", lettering("07", 52, (-104, 56)), side=1, rim=False, half=-1)
        servo(c, w, "ail_r", 200, 0.42, -1, k, 9.0)
        # fairing between wing and fuselage
        fair = Surface(Foil(0.20, te=0.012), [(18, 0, -15, 156), (25, 0, -9, 146, 0, 0.72), (30, 1, -3, 138, 0, 0.5), (34, 1.2, 2, 131, 0, 0.36)])
        c.put("body", "white", fair.fixed(), True, k, like=fair)
    # canopy, cut open in front for the camera
    glass = c.put("body", "glass", can.solid if LO else cut(can.solid, box((0, 40, -62), (60, 44, 40))), like=can)
    if not LO:
        c.paint(glass, "accent", band(-42.2, -38) + band(20, 23.5) + band(62, 65), fat=0.6)
        c.put("body", "accent", box((0, 26, -50), (24, 6, 22), r=1.5))
        # hatch seams and belly skid
        c.paint(hull, "frame", band(150, 151) + band(300, 301), fat=0.25, rim=False)
        c.paint(hull, "rubber", [rrect(-5, -60, 5, 130, 4)], side=-1, fat=1.6)
    # V-tail: elev_r / elev_l are its ruddervators
    tail = Surface(Foil(0.08, te=0.02), [(0, 0, 0, 92), (120, 0, 48, 60), (137, 0, 59, 47, 0, 0.95), (145, 0, 68, 34, 0, 0.8)], (14, 128, 0.69, 0.67))
    v = Location((2, 2, 303), (0, 0, 42))
    vee = surface(c, tail, "elev_r", "white", v)
    c.paint(vee, "accent", [[(84, -50), (200, -50), (200, 200), (96, 200)]])
    c.paint(vee, "frame", [[(72, -50), (79, -50), (91, 200), (84, 200)]])
    if not LO:
        h = tail.a + (tail.b - tail.a) * 0.10
        horn = poly_prism([(h[1] + 0.5, h[2] + 1), (h[1] - 11, h[2] - 2), (h[1] - 11, h[2] + 2), (h[1] - 1, h[2] + 10)], "x", h[0] - 0.7, h[0] + 0.7)
        c.put("elev_r", "steel", horn, True, v, pivot=tail.pivot, axis=tail.axis)
        q = (v * Pos(h[0] + 1.3, h[1] - 9.5, h[2] + 6)).position
        c.put("body", "steel", tube((6, -3, 255), (q.X, q.Y, q.Z), 0.9, n=6), True)
        c.put("body", "frame", tube((6, -3, 250), (6.4, -3, 262), 2.2, n=8), True)
        lollipop(c, (0, f.top(215) - 2, 215), (0, 1, 0.25), 38, "frame")
        c.put("body", "rubber", tube((0, -8, 240), (0, -34, 262), 0.9, n=6))
    c.put("body", "led", box((0, 1.5, 403), (5, 7, 7), r=1.5))
    tip = w.station(338)
    c.put("body", "led", box((345.6, tip[1], tip[2] + 14), (8, 4.6, 10), r=1.2), True, k)
    # nose: the motor hides in the cowl
    c.put("body", "bell", lathe([(0, 17), (3, 17)], (0, 0, -149.5), (0, 0, -1), 28))
    spinner(c, (0, 0, -154.5), (0, 0, -1), 19.5, 40)
    c.hub((0, 0, -163), (0, 0, -1), 71)
    props(c, 71, 130, 15.5)
    fpv(c, (0, 36, -48), 14)
    cams(c, (0, f.top(150) - 3, 160))
    c.finish("pylon_racer")


def explorer_glider():
    c = Craft((0, 14, 58))
    st = [(0, 0, 0, 214), (420, 16, 0, 214), (690, 60, 26, 164, -1.5)]
    st += [(790, 84, 62, 100, -2), (800, 87, 80, 60, -2, 0.7)] if LO else [(745, 71, 36, 143, -1.8), (772, 78, 47, 122, -2), (787, 82.5, 58, 102, -2, 0.95), (796, 85, 70, 80, -2, 0.9), (800, 86.5, 82, 58, -2, 0.75)]
    w = Surface(Foil(0.105, 0.032, te=0.008), st, (440, 735, 0.755, 0.74))
    k = Location((0, 50, 0))
    pod = Body([(-196, 4, -46, 58, 2.4), (-130, 24, -64, 88, 2.5), (-50, 46, -72, 104, 2.5), (60, 54, -70, 104, 2.5), (150, 40, -62, 82, 2.4), (238, -26, -54, 28, 2.0)], 48)
    hull = cut(pod.solid, box((0, -18, -200), (25, 40, 84)))
    if not LO:
        slots = [(41, -8, z) for z in (118, 130, 142)]
        hull = cut(hull, [box((s * (x + 4), y, z), (22, 20, 5.5), (-25, 0, 0)) for x, y, z in slots for s in (1, -1)])
        c.put("body", "rubber", [box((x - 12, y, z), (6, 20, 5.5), (-25, 0, 0)) for x, y, z in slots], True)
        c.put("body", "rubber", box((0, -18, -158), (25, 40, 2)))
    hull = c.put("body", "foam", hull, like=pod)
    # nose bumper, side flash, belly skid, hatch
    c.paint(hull, "accent", band(-197, -152))
    c.paint(hull, "frame", band(-152, -147))
    c.paint(hull, "frame", [[(-14, -147), (-22, -147), (-44, 60), (-28, 60)], [(-28, 60), (-44, 60), (-48, 225), (-41, 225)]], "x")
    c.paint(hull, "plate", [rrect(-13, -120, 13, 170, 8)], side=-1, fat=1.8)
    c.paint(hull, "glass", [rrect(-31, -132, 31, -12, 12)], side=1, fat=1.0)
    if not LO:
        c.paint(hull, "frame", [rrect(-33.5, -134.5, 33.5, -9.5, 13)], side=1, fat=0.3, rim=False)
        c.paint(hull, "accent", [rrect(-7, -24, 7, -16, 3)], side=1, fat=2.0)
        for s in (1, -1):
            c.paint(hull, "frame", lettering("BOSCO", 21, (4, 40), "x", s), "x", s, rim=False)
    # wing
    skin = surface(c, w, "ail_r", "foam", k)
    c.paint(skin, "accent", w.slant(700, 120, 10))
    c.paint(skin, "frame", w.slant(684, 8, 10))
    c.paint(skin, "accent", w.slant(250, 46, 26), side=1, fat=0.8)
    c.paint(skin, "frame", w.slant(302, 12, 26), side=1, fat=0.8)
    if not LO:
        c.paint(skin, "plate", w.slant(419, 2.4, 0) + w.slant(56, 1.4, 0), fat=0.3, rim=False)
        c.paint(skin, "battery", w.along(57, 640, 0.30, 0.325), fat=0.3, rim=False)
        c.paint(skin, "plate", w.along(57, 418, -0.03, 0.035, 2), fat=0.3, rim=False)
        c.paint(skin, "plate", w.along(120, 410, 0.75, 0.756), fat=0.3, rim=False)
        c.paint(skin, "frame", lettering("BOSCO", 54, (156, 112)), side=1, half=1, rim=False)
        c.paint(skin, "frame", lettering("TECH", 54, (-156, 112)), side=1, half=-1, rim=False)
        servo(c, w, "ail_r", 560, 0.40, -1, k, 13)
        # wing bolts, pitot
        c.put("body", "steel", [tube((x, 60, 30), (x, 74, 30), 4, n=6) for x in (-14, 14)])
        p = w.at(470, 0.0, 1) + (0, 50, 0)
        c.put("body", "steel", tube(p + (0, 0, 14), p + (0, 0, -46), 1.6, n=8))
        c.put("body", "accent", tube(p + (0, 0, -8), p + (0, 0, -14), 2.6, n=10))
    # motor pylon growing out of the wing
    ax = 83
    nac = Body([(28, 66, 50, 14, 2.2), (90, 90, 50, 32, 2.3), (170, 101, 58, 40, 2.3), (226, 100, 66, 34, 2.1)], 22)
    ns = c.put("body", "foam", nac.solid, like=nac, ang=0.5, tol=0.2)
    c.paint(ns, "accent", band(196, 206))
    if not LO:
        c.put("body", "foam", Body([(150, 70, 20, 18, 2.2), (222, 80, 44, 14, 2.2)]).solid)
        c.paint(ns, "rubber", [rrect(80, 112 + 11 * i, 90, 117 + 11 * i, 2) for i in range(4)], "x", fat=0.3, rim=False)
        c.put("body", "steel", [tube((x, ax + y, 224), (x, ax + y, 231), 2.2, n=6) for x in (-11, 11) for y in (-11, 11)])
    c.put("body", "plate", lathe([(0, 18.5), (4, 18.5)], (0, ax, 225.5), (0, 0, 1), 28))
    motor(c, (0, ax, 229.5), (0, 0, 1), 28, 25, shaft=13)
    c.hub((0, ax, 263), (0, 0, -1), 101)
    props(c, 101, 125, 21)
    # carbon boom with its clamp
    by = -40
    c.put("body", "frame", tube((0, by, 200), (0, by, 806), 8, n=20))
    c.put("body", "accent", [lathe([(0, 9), (9, 9)], (0, by, z), (0, 0, 1), 20) for z in (300, 668)])
    if not LO:
        c.put("body", "plate", lathe([(0, 12), (2, 13), (22, 11), (24, 9)], (0, by, 230), (0, 0, 1), 20))
        c.put("body", "steel", tube((5.5, by + 7.5, 200), (5.5, by + 7.5, 720), 0.9, n=6), True)
        c.put("body", "rubber", [box((0, by + 5.5, z), (15, 6, 3), r=0.8) for z in (380, 470, 560)])
    # T-tail: the fin is drawn flat and stood upright on the boom
    fin = Surface(Foil(0.085, te=0.015), [(-6, 0, 0, 152), (178, 0, 36, 116)], (12, 158, 0.64, 0.555))
    fs = surface(c, fin, "rud", "foam", Location((0, by, 666), (0, 0, 90)), False)
    c.paint(fs, "accent", [[(96, -50), (126, -50), (126, 300), (96, 300)]])
    c.paint(fs, "frame", [[(86, -50), (91, -50), (91, 300), (86, 300)]])
    st = [(0, 0, 0, 122), (170, 0, 20, 92), (196, 0, 28, 78), (208, 0, 38, 60, 0, 0.85), (212, 0, 48, 44, 0, 0.7)]
    stab = Surface(Foil(0.08, te=0.014), [st[i] for i in (0, 2, 4)] if LO else st, (3, 188, 0.66, 0.634))
    ss = surface(c, stab, "elev", "foam", Location((0, by + 178, 700)))
    c.paint(ss, "accent", stab.slant(152, 90, 8))
    c.paint(ss, "frame", stab.slant(140, 6, 8))
    c.put("body", "accent", Body([(686, by + 184, by + 172, 12), (720, by + 188, by + 167, 22), (775, by + 187, by + 168, 18)], 14, 10, 16, 5).solid, ang=0.6, tol=0.3)
    if not LO:
        rh = fin.a + (fin.b - fin.a) * 0.12
        ry, rz = by + rh[0], 666 + rh[2]
        c.put("rud", "white", slice_y([(0, rz + 1), (12, rz - 2), (12, rz + 2), (1, rz + 13)], ry, 1.4))
        c.put("body", "steel", [tube((9.5, ry + 0.7, 700), (10.5, ry + 0.7, rz + 7), 0.9, n=6), tube((-8.5, by + 14, 704), (-8.5, by + 170, 742), 0.9, n=6)])
        c.put("body", "battery", [box((9, ry - 0.5, 700), (12, 13, 23), r=0.8), box((-8, by + 14, 700), (11, 13, 23), r=0.8)])
        c.put("body", "rubber", poly_prism([(by - 5, 770), (by - 22, 800), (by - 22, 808), (by - 5, 806)], "x", -2, 2))
        gps(c, (0, 95, 112))
        lollipop(c, (-24, 60, 176), (-0.15, 1, 0.1), 50)
        c.put("body", "rubber", tube((0, -70, 40), (0, -96, 62), 1.2, n=6))
    c.put("body", "led", box((797, 135, 118), (8, 4.6, 26), r=1.2), True)
    c.put("body", "led", box((0, pod.bottom(100) - 1.5, 96), (12, 5, 18), r=1.5))
    c.put("body", "led", box((0, by, 807), (8, 8, 5), r=1.5))
    fpv(c, (0, -17, -182))
    cams(c, (0, pod.top(-98) - 3, -98))
    c.finish("explorer_glider")


def slice_y(pts, y, h):
    """Flat plate of (x, z) points, h thick from y up."""
    return Solid.extrude(Face(Wire.make_polygon([Vector(a, y, b) for a, b in pts], close=True)), Vector(0, h, 0))


def wheel(c, at, r, w, mirror=False, tread=True):
    """Fat low-pressure tyre with a tread (or a smooth one), on a spoked rim."""
    at = np.array(at, float)
    hub = r * 0.42
    prof = [(-w * 0.40, hub), (-w * 0.5, hub * 1.35), (-w * 0.5, r * 0.80), (-w * 0.40, r * 0.94), (-w * 0.2, r * 0.995), (w * 0.2, r * 0.995), (w * 0.40, r * 0.94), (w * 0.5, r * 0.80), (w * 0.5, hub * 1.35), (w * 0.40, hub)]
    c.put("body", "rubber", lathe(prof[1:-1:2] if LO or r < 25 else prof, at, (1, 0, 0), 24 if r > 25 else 16), mirror, crease=50)
    if LO:
        return
    c.put("body", "accent", lathe([(-w * 0.52, hub * 0.3), (w * 0.52, hub * 0.3)], at, (1, 0, 0), 12), mirror)
    c.put("body", "steel", [lathe([(s * w * 0.42, hub * 1.10), (s * w * 0.475, hub * 1.14), (s * w * 0.485, hub * 1.04), (s * w * 0.43, hub * 0.88), (s * w * 0.40, hub * 0.88)], at, (1, 0, 0), 20 if r > 25 else 10, True) for s in ((1,) if mirror else (1, -1))], mirror)
    if r > 25:
        # rim spokes
        spokes = []
        for i in range(6):
            a = math.pi * i / 3
            d, e = np.array((0, math.sin(a), math.cos(a))), np.array((0, math.cos(a), -math.sin(a)))
            q = [[tuple(at + d * h + e * t * k + (w * x, 0, 0)) for t, x in ((-1, 0.38), (1, 0.38), (1, 0.44), (-1, 0.44))] for h, k in ((hub * 0.2, 3.4), (hub * 1.0, 2.2))]
            spokes.append(rings(q))
        c.put("body", "steel", spokes, mirror, crease=10)
        blocks = []
        for i in range(15 if tread else 0):
            a = 2 * math.pi * (i + 0.5) / 15
            d, f = np.array((0, math.sin(a), math.cos(a))), np.array((0, math.cos(a), -math.sin(a)))
            for s in (1, -1):
                q = at + (s * w * 0.21, 0, 0) + f * (2.0 if s > 0 else -2.0)
                ring = [[tuple(q + (sx * w * 0.17, 0, 0) + f * sf * r * 0.075 + d * h) for sx, sf in ((-1, -1), (1, -1), (1, 1), (-1, 1))] for h in (r * 0.93, r * 1.03)]
                v, t = rings(ring)
                blocks.append((v, [q for q in t if not all(i < 4 for i in q)]))
        for v, t in blocks:
            c.put("body", "rubber", (v, t), mirror, crease=10)


def twin_bush():
    c = Craft((0, 18, 52))
    tips = [(570, 15, 0, 200), (600, 15.6, 22, 144, 0, 0.6)] if LO else [(560, 14.6, 0, 200), (576, 15, 2, 195), (587, 15.3, 7, 184, 0, 0.96), (595, 15.5, 16, 166, 0, 0.86), (600, 15.6, 30, 138, 0, 0.62)]
    w = Surface(Foil(0.135, 0.030, te=0.008), [(0, 0, 0, 200)] + tips, (345, 552, 0.745, 0.745))
    wy = 62
    k = Location((0, wy, 0))
    f = Body([(-206, 0, -46, 58, 2.6), (-150, 18, -58, 84, 3.0), (-96, 26, -63, 96, 3.4), (-34, 64, -64, 100, 3.8), (30, 72, -64, 100, 4.0), (170, 64, -58, 96, 3.6), (300, 40, -36, 62, 3.0), (420, 26, -14, 34, 2.6), (520, 20, -2, 17, 2.4)], 38, seg=24, step=12)
    hull = c.put("body", "accent", cut(f.solid, box((0, -16, -208), (25, 36, 74))), like=f, tol=0.2)
    if not LO:
        c.put("body", "rubber", box((0, -16, -172), (25, 36, 2)))
    # dark nose and belly, white cheat line
    c.paint(hull, "frame", band(-207, -160), rim=False)
    low = [(-160, -36, -31, -22), (120, -36, -31, -22), (250, -22, -17, -8), (500, -1, 4, 10)]
    c.paint(hull, "frame", [[(-90, z), (y, z), (y2, z2), (-90, z2)] for (z, y, _, _), (z2, y2, _, _) in zip(low, low[1:])], "x", rim=False)
    c.paint(hull, "white", [[(a, z), (b, z), (b2, z2), (a2, z2)] for (z, _, a, b), (z2, _, a2, b2) in zip(low, low[1:])], "x")
    # glazing: wraparound windscreen with a centre post, three side windows
    c.paint(hull, "glass", [[(27, -91), (90, -91), (90, -33), (33, -33)]], "x", fat=0.8)
    wins = [(-25, 0), (10, 50), (62, 98)]
    c.paint(hull, "glass", [rrect(20, a, 54, b, 5) for a, b in wins], "x", fat=0.8)
    if not LO:
        c.paint(hull, "white", [[(-1.6, -93), (1.6, -93), (1.6, -31), (-1.6, -31)]], side=1, fat=1.3)
        c.paint(hull, "white", [[(24.6, -93.5), (27, -93.5), (33, -33), (30.6, -30.5)]], "x", fat=1.0)
        c.paint(hull, "white", [[(30.6, -33), (90, -33), (90, -30.5), (30.6, -30.5)]], "x", fat=1.0)
        c.paint(hull, "white", [rrect(17.6, a - 2.4, 56.4, b + 2.4, 7) for a, b in wins], "x", fat=0.45, rim=False)
        # door with hinges and handle, louvres
        c.paint(hull, "frame", [[(-46, 4), (58, 4), (58, 5), (-46, 5)], [(-46, 55), (58, 55), (58, 56), (-46, 56)], [(-46, 4), (-45, 4), (-45, 56), (-46, 56)]], "x", fat=0.55, rim=False)
        c.put("body", "steel", [box((49.6, 8, 47), (4, 3, 11), r=0.8), box((49.6, 2, 5), (3, 9, 4), r=0.6), box((49.4, 38, 5), (3, 9, 4), r=0.6)], True)
        c.paint(hull, "rubber", [rrect(-4, 150 + 11 * i, 14, 155 + 11 * i, 2) for i in range(4)], "x", fat=0.3, rim=False)
        for s in (1, -1):
            c.paint(hull, "white", lettering("BOSCO", 25, (16, 262), "x", s), "x", s, rim=False)
    # wing with stripes; the flaps are only marked
    skin = surface(c, w, "ail_r", "accent", k)
    c.paint(skin, "white", w.slant(500, 26, 0))
    c.paint(skin, "frame", w.slant(530, 90, 0))
    p = w.at(300, 0.0, 1) + (0, wy, 0)
    if not LO:
        c.paint(skin, "white", w.slant(488, 6, 0), rim=False)
        c.paint(skin, "frame", w.along(52, 340, 0.742, 0.747) + w.slant(51, 1.2, 0) + w.slant(341, 1.2, 0, 0.745), fat=0.3, rim=False)
        vg = []
        for i in range(17):
            # vortex generators in pairs
            q = w.at(262 + i * 13, 0.10, 1) + (0, wy, 0)
            a = 0.32 if i % 2 else -0.32
            d = np.array((math.sin(a), -0.05, math.cos(a))) * 5
            n = np.array((math.cos(a), 0, -math.sin(a))) * 0.5
            vg.append(rings([[tuple(q + d * s * e + n * t + (0, h, 0)) for s, t in ((-1, -1), (1, -1), (1, 1), (-1, 1))] for h, e in ((-1.5, 1), (4.0, 0.55))]))
        c.put("body", "white", vg, True, crease=10)
        c.paint(skin, "white", lettering("BOSCO", 52, (375, 90)), side=1, half=1, rim=False)
        c.paint(skin, "white", lettering("TWIN", 52, (-375, 90)), side=1, half=-1, rim=False)
        servo(c, w, "ail_r", 470, 0.42, -1, k, 13)
        # landing light behind a bezel
        c.put("body", "frame", box((300, p[1], 4), (40, 12, 9), r=2.5), True)
    c.put("body", "led", box((300, p[1], 2.4), (34, 8, 9), r=2.5), True)
    c.put("body", "led", box((597.5, wy + 17, 105), (6, 5, 22), r=1.5), True)
    # V struts, braced to the wing
    ends = [w.at(318, u, -1) + (0, wy + 1.5, 0) for u in (0.18, 0.62)]
    for e, z in zip(ends, (34, 58)):
        a = np.array((46, -50, z))
        c.put("body", "frame", tube(a, e, 5.4, n=12, flat=0.5), True)
        if not LO:
            m = a * 0.42 + e * 0.58
            c.put("body", "steel", tube(m, w.at(m[0], m[2] / 200, -1) + (0, wy + 1, 0), 1.6, n=6), True)
            c.put("body", "steel", box(tuple(e + (0, 0.5, 0)), (18, 4, 12), r=1), True)
    if not LO:
        c.put("body", "steel", box((49, -50, 46), (6, 13, 42), r=1.5), True)
    # engines
    ex, ey = 200, 60
    nac = Body([(-66, ey + 20, ey - 20, 40, 2.0), (-30, ey + 23, ey - 24, 48, 2.2), (20, ey + 17, ey - 25, 46, 2.2), (70, ey + 10, ey - 23, 40, 2.2), (150, ey - 2, ey - 14, 18, 2.0)], 0, 20, 16, 5)
    at = Location((ex, 0, 0))
    ns = c.put("body", "frame", nac.solid if LO else cut(nac.solid, box((0, ey - 24, -48), (20, 14, 22))), True, at, like=nac, ang=0.5, tol=0.2)
    c.paint(ns, "white", band(-26, -18), rim=False)
    if not LO:
        c.put("body", "rubber", box((0, ey - 15, -48), (20, 3, 22)), True, at)
        c.paint(ns, "rubber", [rrect(ey - 6, -8 + 9 * i, ey + 6, -4 + 9 * i, 1.8) for i in range(4)], "x", fat=0.3, rim=False)
        c.put("body", "steel", [tube((s * 13, ey - 19, 6), (s * 15, ey - 31, 24), 3.4, n=10) for s in (1, -1)], True, at)
    c.put("body", "plate", lathe([(0, 19), (3, 19)], (ex, ey, -65.5), (0, 0, -1), 24), True)
    motor(c, (ex, ey, -68.5), (0, 0, -1), 28, 25, True, 4, nut=False)
    spinner(c, (ex, ey, -96), (0, 0, -1), 18, 32, True, "white")
    c.hub((ex, ey, -102), (0, 0, -1), 101)
    c.hub((-ex, ey, -102), (0, 0, -1), 101)
    props(c, 101, 125, 21)
    # tail
    st = [(-10, 0, 0, 158), (140, 0, 42, 112), (160, 0, 52, 98), (170, 0, 62, 80, 0, 0.9), (175, 0, 74, 58, 0, 0.7)]
    fin = Surface(Foil(0.085, te=0.014), [st[i] for i in (0, 2, 4)] if LO else st, (14, 156, 0.62, 0.50))
    fs = surface(c, fin, "rud", "accent", Location((0, 18, 402), (0, 0, 90)), False)
    c.paint(fs, "white", [[(92, -50), (112, -50), (112, 300), (92, 300)]])
    c.paint(fs, "frame", [[(118, -50), (200, -50), (200, 300), (118, 300)]])
    c.put("body", "accent", poly_prism([(14, 300), (20, 440), (92, 440), (60, 416), (38, 380)], "x", -2.6, 2.6))
    st = [(0, 0, 0, 132), (185, 0, 16, 108), (202, 0, 21, 98), (211, 0, 30, 82, 0, 0.9), (216, 0, 42, 60, 0, 0.7)]
    stab = Surface(Foil(0.085, te=0.014), [st[i] for i in (0, 2, 4)] if LO else st, (11, 192, 0.60, 0.565))
    ss = surface(c, stab, "elev", "accent", Location((0, 10, 420)))
    c.paint(ss, "white", stab.slant(140, 16, 0))
    c.paint(ss, "frame", stab.slant(162, 90, 0))
    if not LO:
        c.put("body", "steel", [tube((10, 0, 470), (105, 7, 468), 1.6, n=6), tube((2, 90, 470), (105, 13, 468), 1.0, n=6)], True)
        rh = fin.a + (fin.b - fin.a) * 0.10
        ry, rz, ez = 18 + rh[0], 402 + rh[2], 420 + stab.a[2]
        c.put("rud", "white", slice_y([(0, rz + 1), (-13, rz - 2), (-13, rz + 2), (-1, rz + 13)], ry, 1.4))
        c.put("elev", "white", poly_prism([(10, ez + 1), (-4, ez - 2), (-4, ez + 2), (8, ez + 13)], "x", 24, 25.4))
        c.put("body", "steel", [tube((-11, 18, 380), (-11, ry + 0.7, rz + 7), 0.9, n=6), tube((10, 2, 385), (24, -2, ez + 7), 0.9, n=6)])
    # undercarriage: spring legs, fat tyres, steerable tail wheel
    gz, gx, gy = 4, 132, -122
    leg = Face(Wire.make_polygon([Vector(*p, gz - 13) for p in ((0, -60), (36, -60), (100, gy + 8), (gx - 14, gy + 4), (gx - 14, gy - 2), (96, gy + 2), (32, -67), (0, -67))], close=True))
    c.put("body", "steel", Solid.extrude(leg, Vector(0, 0, 26)), True)
    c.put("body", "steel", tube((gx - 18, gy, gz), (gx + 23, gy, gz), 3.6, n=10), True)
    wheel(c, (gx + 2, gy, gz), 47, 40, True)
    if not LO:
        c.put("body", "frame", [tube((44, -56, gz + 30), (104, gy + 6, gz + 6), 3.0, n=8), tube((44, -56, gz - 24), (104, gy + 6, gz - 6), 3.0, n=8)], True)
        c.put("body", "plate", box((0, -64, gz), (76, 5, 34), r=1.5))
    c.put("body", "steel", [tube((0, 2, 470), (0, -14, 504), 3, n=8, flat=0.6), tube((-6, -30, 510), (6, -30, 510), 1.6, n=8)])
    c.put("body", "plate", [poly_prism([(-12, 499), (-12, 511), (-32, 514), (-32, 506)], "x", 4.6, 6.2), box((3, -13, 505), (6.4, 2, 12))], True)
    wheel(c, (0, -30, 510), 14, 8)
    c.put("body", "led", box((0, 12, 520), (6, 8, 6), r=1.5))
    fpv(c, (0, -15, -192))
    cams(c, (0, f.top(-124) - 3, -124))
    if not LO:
        gps(c, (0, wy + 17, 70))
        lollipop(c, (0, f.top(215) - 2, 215), (0, 1, 0.12), 50, "white")
        c.put("body", "steel", tube((-16, 80, 120), (-18, 128, 142), 0.9, n=6))
    c.finish("twin_bush")


def trainer():
    c = Craft((0, 12, 72))
    lift = 0.0787  # dihedral, 4.5 degrees a side
    tips = [(640, 0, 240), (688, 16, 214, 0, 0.9), (700, 40, 164, 0, 0.6)] if LO else [(640, 0, 240), (664, 3, 235), (681, 10, 222, 0, 0.96), (692, 20, 204, 0, 0.87), (698, 32, 182, 0, 0.74), (700, 44, 158, 0, 0.58)]
    w = Surface(FlatFoil(), [(0, 0, 0, 240)] + [(x, x * lift, *q) for x, *q in tips], (330, 632, 0.765, 0.765))
    wy = 82
    k = Location((0, wy, 0))
    f = Body([(-212, 31, -32, 64, 2.2), (-165, 38, -45, 82, 2.7), (-100, 44, -54, 92, 3.2), (-64, 47, -57, 94, 3.4), (-10, 84, -59, 96, 3.8), (120, 86, -59, 96, 4.0), (232, 82, -55, 92, 3.8), (290, 52, -47, 78, 3.4), (480, 36, -26, 48, 3.0), (690, 24, -6, 22, 2.6), (758, 20, 0, 12, 2.4)], 22, seg=24, step=16)
    hull = f.solid
    if not LO:
        # window for the camera, cowl intakes, chin scoop, air outlets
        hull = cut(hull, box((0, 66, -46), (24, 25, 44)), [box((s * 18, 2, -206), (10, 18, 24)) for s in (1, -1)], box((0, -48, -168), (30, 16, 34)), [box((s * 45, -14, -112), (12, 20, 26), (0, s * 10, 0)) for s in (1, -1)])
        c.put("body", "rubber", [box((18, 2, -194.5), (10, 18, 1)), box((40, -14, -112), (2, 20, 26))], True)
        c.put("body", "rubber", [box((0, -40.5, -168), (30, 1, 34)), box((0, 66, -25), (24, 25, 2))])
        c.put("body", "steel", [tube((x, -7, -203), (x, 11, -203), 0.8, n=6) for x in (15.5, 18, 20.5)], True)
    hull = c.put("body", "white", hull, like=f, tol=0.2)
    # orange cowl, dark belly under an orange flash that climbs to the tail
    c.paint(hull, "accent", band(-213, -128), rim=False)
    c.paint(hull, "frame", band(-128, -119))
    low = [(-119, -42, -34, -8), (100, -42, -34, -10), (290, -30, -24, -4), (560, -8, -4, 8), (760, 3, 5, 10)]
    c.paint(hull, "frame", [[(-90, z), (y, z), (y2, z2), (-90, z2)] for (z, y, _, _), (z2, y2, _, _) in zip(low, low[1:])], "x", rim=False)
    c.paint(hull, "accent", [[(a, z), (b, z), (b2, z2), (a2, z2)] for (z, _, a, b), (z2, _, a2, b2) in zip(low, low[1:])], "x")
    # windscreen and three side windows
    c.paint(hull, "glass", [[(50, -62), (100, -62), (100, -9), (57, -9)]], "x", fat=0.8)
    wins = [(4, 50), (60, 110), (120, 164)]
    c.paint(hull, "glass", [rrect(42, a, 72, b, 6) for a, b in wins], "x", fat=0.8)
    if not LO:
        c.paint(hull, "frame", [[(47.4, -64.5), (50, -64.5), (57, -9), (54.4, -6.5)], [(54.4, -9), (100, -9), (100, -6.5), (54.4, -6.5)]], "x", fat=1.0)
        c.paint(hull, "frame", [rrect(39.8, a - 2.2, 74.2, b + 2.2, 8) for a, b in wins], "x", fat=0.45, rim=False)
        # battery hatch in the nose with its latch, cowl screws, louvres
        c.paint(hull, "frame", [rrect(-29.4, -160.4, 29.4, -75.6, 8)], side=1, fat=0.6, rim=False)
        c.paint(hull, "accent", [rrect(-28, -159, 28, -128, 7), rrect(-28, -119, 28, -77, 7)], side=1, fat=1.0)
        c.paint(hull, "plate", [rrect(-7, -90, 7, -81, 3)], side=1, fat=2.4)
        c.put("body", "steel", [tube((f.size(-136)[2] - 2, y, -136), (f.size(-136)[2] + 0.4, y, -136), 2.3, n=8) for y in (-20, 14)], True)
        c.paint(hull, "rubber", [rrect(-2, 196 + 11 * i, 16, 201 + 11 * i, 2) for i in range(4)], "x", fat=0.3, rim=False)
        for s in (1, -1):
            c.paint(hull, "frame", lettering("BOSCO", 27, (15, 92), "x", s), "x", s, rim=False)
    # wing: white centre, orange outer panels, dark tips
    skin = surface(c, w, "ail_r", "white", k)
    c.paint(skin, "accent", w.slant(470, 166, 0))
    c.paint(skin, "frame", w.slant(448, 14, 0))
    c.paint(skin, "frame", w.slant(645, 90, 0))
    c.paint(skin, "accent", w.along(52, 448, -0.05, 0.10, 6), side=1)
    if LO:
        c.paint(skin, "frame", w.slant(200, 70, 0), side=-1)
    else:
        # broad bars below tell the pilot which side is up
        c.paint(skin, "frame", w.slant(170, 70, 0) + w.slant(290, 70, 0), side=-1, fat=0.6)
        c.paint(skin, "plate", w.slant(51, 1.4, 0) + w.along(52, 326, 0.762, 0.767) + w.slant(327, 1.4, 0, 0.765), fat=0.3, rim=False)
        c.paint(skin, "battery", w.along(52, 446, 0.30, 0.314), side=1, fat=0.3, rim=False)
        c.paint(skin, "frame", lettering("BOSCO", 62, (252, 128)), side=1, half=1, rim=False)
        c.paint(skin, "frame", lettering("TRAINER", 54, (-252, 128)), side=1, half=-1, rim=False)
        servo(c, w, "ail_r", 480, 0.42, -1, k, 13)
        # the wing is held by rubber bands over two dowels
        over = lambda x0, x1: [np.array((x0, 76, -17))] + [w.at(abs(x0 + (x1 - x0) * u), u, 1, 1.3) + (x0 + (x1 - x0) * u - abs(x0 + (x1 - x0) * u), wy, 0) for u in (0.0, 0.03, 0.10, 0.2, 0.32, 0.45, 0.6, 0.8, 1.0)] + [np.array((x1, 66, 254))]
        for a, b in ((40, 40), (45, 45), (35, -35), (-35, 35)):
            pts = over(a, b)
            c.put("body", "rubber", [tube(p, q, 1.5, n=6) for p, q in zip(pts, pts[1:])], a == b)
        c.put("body", "steel", [tube((-54, 76, -17), (54, 76, -17), 3, n=10), tube((-54, 66, 254), (54, 66, 254), 3, n=10)])
        c.put("body", "accent", [tube((52, 76, -17), (56, 76, -17), 4.4, n=12), tube((52, 66, 254), (56, 66, 254), 4.4, n=12)], True)
    if not LO:
        c.put("body", "frame", box((410, 410 * lift + wy + 9, 3), (40, 12, 9), (0, 0, 4.5), r=2.5), True)
    c.put("body", "led", box((410, 410 * lift + wy + 9, 1.4), (34, 8, 9), (0, 0, 4.5), r=2.5), True)
    c.put("body", "led", box((698, 700 * lift + wy + 9, 112), (6, 5, 24), r=1.5), True)
    # motor in the cowl, seen through the intakes
    c.put("body", "bell", lathe([(0, 21), (4, 21)], (0, 0, -211), (0, 0, -1), 28))
    spinner(c, (0, 0, -217), (0, 0, -1), 24, 42, mat="frame")
    c.hub((0, 0, -226), (0, 0, -1), 127)
    props(c, 127, 150, 25, 8, 8)
    # tail
    st = [(-8, 0, 0, 172), (150, 0, 48, 118), (176, 0, 60, 98), (187, 0, 72, 78, 0, 0.9), (192, 0, 86, 54, 0, 0.7)]
    fin = Surface(Foil(0.075, te=0.014), [st[i] for i in (0, 2, 4)] if LO else st, (16, 172, 0.62, 0.50))
    fs = surface(c, fin, "rud", "white", Location((0, 20, 588), (0, 0, 90)), False)
    c.paint(fs, "accent", [[(104, -50), (220, -50), (220, 300), (104, 300)]])
    c.paint(fs, "frame", [[(92, -50), (99, -50), (99, 300), (92, 300)]])
    c.put("body", "white", poly_prism([(14, 480), (22, 620), (84, 632), (54, 594), (40, 550)], "x", -2.6, 2.6))
    st = [(0, 0, 0, 152), (222, 0, 18, 122), (240, 0, 25, 108), (249, 0, 35, 88, 0, 0.9), (254, 0, 48, 62, 0, 0.7)]
    stab = Surface(Foil(0.075, te=0.014), [st[i] for i in (0, 2, 4)] if LO else st, (13, 230, 0.64, 0.60))
    ss = surface(c, stab, "elev", "white", Location((0, 11, 598)))
    c.paint(ss, "accent", stab.slant(166, 200, 0))
    c.paint(ss, "frame", stab.slant(152, 8, 0))
    if not LO:
        c.put("body", "steel", [tube((9, -2, 655), (120, 9, 655), 1.4, n=6), tube((2, 92, 662), (120, 14, 655), 1.0, n=6)], True)
        rh = fin.a + (fin.b - fin.a) * 0.10
        ry, rz, ez = 20 + rh[0], 588 + rh[2], 598 + stab.a[2]
        c.put("rud", "white", slice_y([(0, rz + 1), (-13, rz - 2), (-13, rz + 2), (-1, rz + 13)], ry, 1.4))
        c.put("elev", "white", poly_prism([(11, ez + 1), (-3, ez - 2), (-3, ez + 2), (9, ez + 13)], "x", 24, 25.4))
        c.put("body", "steel", [tube((-13, 18, 540), (-11, ry + 0.7, rz + 7), 0.9, n=6), tube((13, 4, 540), (24, -1, ez + 7), 0.9, n=6)])
        c.put("body", "steel", tube((0, 2, 716), (0, -34, 752), 1.6, n=8))
        c.put("body", "rubber", tube((0, -34, 750), (0, -36, 764), 2.6, n=8))
    # tricycle undercarriage: spring legs behind the centre of gravity and a
    # steered nose wheel on a sprung strut
    ground, gz, gx, r = -190, 122, 128, 37
    gy = ground + r
    leg = Face(Wire.make_polygon([Vector(*p, gz - 12) for p in ((0, -56), (38, -56), (98, gy + 9), (gx - 13, gy + 4), (gx - 13, gy - 2), (94, gy + 3), (34, -62), (0, -62))], close=True))
    c.put("body", "steel", Solid.extrude(leg, Vector(0, 0, 24)), True)
    c.put("body", "steel", tube((gx - 17, gy, gz), (gx + 17, gy, gz), 3, n=10), True)
    wheel(c, (gx + 2, gy, gz), r, 25, True, False)
    nz, nr = -138, 32
    ny = ground + nr
    c.put("body", "steel", [tube((0, -46, nz + 6), (0, ny + 44, nz + 2), 3.4, n=10)])
    c.put("body", "frame", box((0, ny + 42, nz + 2), (34, 6, 14), r=1.5))
    c.put("body", "steel", tube((15, ny + 42, nz + 2), (15, ny - 3, nz), 2.6, n=8, flat=0.7), True)
    c.put("body", "steel", tube((-19, ny, nz), (19, ny, nz), 2.4, n=8))
    wheel(c, (0, ny, nz), nr, 20, tread=False)
    if not LO:
        c.put("body", "plate", [box((0, -60, gz), (72, 5, 32), r=1.5), box((0, -55, nz + 6), (30, 8, 30), r=1.5)])
        # coil spring, steering arm and its rod
        coil = [np.array((7 * math.cos(a), -61 - 26 * a / (8 * math.pi), nz + 5 + 7 * math.sin(a))) for a in np.linspace(0, 8 * math.pi, 41)]
        c.put("body", "accent", [tube(p, q, 1.3, n=5) for p, q in zip(coil, coil[1:])])
        c.put("body", "white", box((9, -90, nz + 3), (24, 3, 8), r=0.8))
        c.put("body", "steel", tube((18, -90, nz + 3), (24, -52, nz + 52), 0.9, n=6))
    c.put("body", "led", box((0, 10, 757), (6, 8, 6), r=1.5))
    fpv(c, (0, 66, -44), 17)
    cams(c, (0, wy + w.at(0, 0.42)[1] - 2, 101))
    if not LO:
        gps(c, (0, f.top(330) - 3, 330))
        lollipop(c, (0, f.top(420) - 2, 420), (0, 1, 0.12), 50)
        c.put("body", "rubber", tube((-10, f.top(380) - 2, 380), (-14, f.top(380) + 52, 404), 0.9, n=6))
    c.finish("trainer")


ALL = [flying_wing, pylon_racer, explorer_glider, twin_bush, trainer]

if __name__ == "__main__":
    want = [a for a in sys.argv[1:] if not a.startswith("-")]
    for LO in ((True,) if "--far" in sys.argv else (False, True)):
        for make in ALL:
            if not want or make.__name__ in want:
                print(make.__name__, "far" if LO else "")
                make()
