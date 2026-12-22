"""Writes the game's aircraft models (.baf, read by src/airframe.rs).

Setup (headless, no display needed):  pip install build123d
Model in millimetres with X right, Y up, -Z nose; the exporter turns that
into metres. Part names and what they mean: see src/airframe.rs.
"""
import math
import struct

MATERIALS = ["frame", "plate", "accent", "led", "bell", "copper", "pcb", "rubber",
             "lens", "steel", "prop", "battery", "white", "foam", "yellow", "glass"]


class Baf:
    def __init__(self):
        self.parts = []

    def add(self, name, material, shape=None, pivot=(0, 0, 0), axis=(0, 1, 0), radius=0.0, tol=0.08, ang=0.35, crease=35.0):
        """`shape` is a build123d solid or compound (mm), or (verts, tris)."""
        assert len(name) <= 24, name
        v, n, t = [], [], []
        if shape is not None:
            if isinstance(shape, tuple):
                vs, ts = shape
            else:
                vs, ts = shape.tessellate(tol, ang)
                vs = [(p.X, p.Y, p.Z) for p in vs]
            v, n, t = smooth(vs, ts, crease)
        assert len(v) < 65536, f"{name}: too many vertices, split it"
        self.parts.append((name, MATERIALS.index(material), pivot, axis, radius, v, n, t))

    def tris(self):
        return sum(len(p[7]) for p in self.parts)

    def save(self, path):
        with open(path, "wb") as f:
            f.write(b"BAF1" + struct.pack("<I", len(self.parts)))
            for name, mat, pivot, axis, radius, v, n, t in self.parts:
                f.write(name.encode().ljust(24, b"\0") + struct.pack("<I", mat))
                f.write(struct.pack("<7f", *[c / 1000 for c in pivot], *axis, radius / 1000))
                f.write(struct.pack("<2I", len(v), len(t)))
                for p, q in zip(v, n):
                    f.write(struct.pack("<3f4b", *[c / 1000 for c in p], *[round(c * 127) for c in q], 0))
                for tri in t:
                    f.write(struct.pack("<3H", *tri))
        print(f"{path}: {len(self.parts)} parts, {self.tris()} triangles")


def smooth(vs, ts, crease):
    """Weld, then split vertices where faces meet at more than `crease` degrees."""
    ids, pts, remap = {}, [], []
    for p in vs:
        k = tuple(round(c * 1000) for c in p)
        if k not in ids:
            ids[k] = len(pts)
            pts.append(p)
        remap.append(ids[k])
    faces, around = [], {}
    for a, b, c in ts:
        a, b, c = remap[a], remap[b], remap[c]
        if len({a, b, c}) < 3:
            continue
        u = [pts[b][i] - pts[a][i] for i in range(3)]
        w = [pts[c][i] - pts[a][i] for i in range(3)]
        x = (u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0])
        l = math.sqrt(sum(q * q for q in x))
        if l < 1e-9:
            continue
        for i in (a, b, c):
            around.setdefault(i, []).append(len(faces))
        faces.append(((a, b, c), tuple(q / l for q in x), l))
    limit = math.cos(math.radians(crease))
    out, v, n, t = {}, [], [], []
    for tri, fn, _ in faces:
        idx = []
        for i in tri:
            s = [0.0, 0.0, 0.0]
            for j in around[i]:
                _, m, area = faces[j]
                if sum(p * q for p, q in zip(fn, m)) >= limit:
                    for k in range(3):
                        s[k] += m[k] * area
            l = math.sqrt(sum(q * q for q in s)) or 1.0
            nn = tuple(q / l for q in s)
            key = (i, tuple(round(q * 60) for q in nn))
            if key not in out:
                out[key] = len(v)
                v.append(pts[i])
                n.append(nn)
            idx.append(out[key])
        t.append(tuple(idx))
    return v, n, t
