"""Writes the game's aircraft models (.baf, read by src/airframe.rs).

Setup (headless, no display needed):  pip install build123d
Model in millimetres with X right, Y up, -Z nose; the exporter turns that
into metres. Part names and what they mean: see src/airframe.rs.
"""
import math
import struct
import zlib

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
        head = struct.pack("<I", len(self.parts))
        verts, tris = [], []
        for name, mat, pivot, axis, radius, v, n, t in self.parts:
            head += name.encode().ljust(24, b"\0") + struct.pack("<I", mat)
            head += struct.pack("<7f", *[c / 1000 for c in pivot], *axis, radius / 1000)
            head += struct.pack("<2I", len(v), len(t))
            verts += [struct.pack("<3f3b", *[c / 1000 for c in p], *[round(c * 127) for c in q]) for p, q in zip(v, n)]
            tris += [struct.pack("<3H", *tri) for tri in t]
        with open(path, "wb") as f:
            f.write(pack(head, b"".join(verts), b"".join(tris)))
        print(f"{path}: {len(self.parts)} parts, {self.tris()} triangles")


def pack(head, verts, tris):
    """A lossless PNG of the model's bytes (the game has a PNG decoder): the
    part headers, then the vertices (15 bytes each) and the triangle indices
    (differences) byte column by byte column, which deflates four times better."""
    idx = struct.unpack(f"<{len(tris) // 2}H", tris)
    step = [(b - a + 0x8000 & 0xFFFF) - 0x8000 for a, b in zip((0, *idx), idx)]
    tris = struct.pack(f"<{len(idx)}H", *[(d << 1 ^ d >> 15) & 0xFFFF for d in step])
    raw = head + b"".join(verts[k::15] for k in range(15)) + b"".join(tris[k::2] for k in range(2))
    w = 1024 * 4
    rows = -(-len(raw) // w)
    raw = raw.ljust(rows * w, b"\0")
    chunk = lambda kind, d: struct.pack(">I", len(d)) + kind + d + struct.pack(">I", zlib.crc32(kind + d))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">2I5B", w // 4, rows, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(b"".join(b"\0" + raw[i:i + w] for i in range(0, len(raw), w)), 9)) + chunk(b"IEND", b""))


def load(path):
    """(name, material, pivot xyz + axis xyz + radius, vertices nv*15, indices nt*3) of every part."""
    import numpy as np
    from PIL import Image
    b = np.asarray(Image.open(path, formats=["PNG"])).tobytes()
    at, heads = 4, []
    for _ in range(struct.unpack_from("<I", b)[0]):
        heads.append(struct.unpack_from("<24sI7f2I", b, at))
        at += 64
    nv, nt = sum(h[-2] for h in heads), sum(h[-1] for h in heads)
    verts = np.frombuffer(b, np.uint8, nv * 15, at).reshape(15, nv).T
    z = np.frombuffer(b, np.uint8, nt * 6, at + nv * 15).reshape(2, nt * 3).T.copy().view("<u2").ravel().astype(int)
    tris = (np.cumsum(z >> 1 ^ -(z & 1)) & 0xFFFF).reshape(nt, 3)
    v = t = 0
    for name, mat, *h, nv, nt in heads:
        yield name.rstrip(b"\0").decode(), mat, h, verts[v:v + nv], tris[t:t + nt]
        v, t = v + nv, t + nt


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
