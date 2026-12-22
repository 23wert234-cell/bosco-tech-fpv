"""Pictures of .baf models without the game (numpy only, no display).

    python tools/cad/preview.py out.png model.baf [frame=0 batt=1 cam=0 prop=3 tilt=25 yaw=35 pitch=25 zoom=1 size=900]

Several models or a yaw/frame list (yaw=35,145,250) make a contact sheet.
Shading follows src/airframe.rs.
"""
import math
import struct
import sys

import numpy as np
from PIL import Image

COL = np.array([[.11, .11, .13], [.19, .20, .23], [.95, .42, .10], [.20, .95, .65], [.72, .74, .78], [.78, .44, .16], [.08, .24, .16], [.07, .07, .08],
                [.05, .14, .24], [.66, .68, .71], [.12, .12, .14], [.13, .14, .17], [.92, .92, .94], [.88, .89, .90], [.95, .78, .12], [.10, .12, .15]])
GLOSS = np.array([.10, .12, .10, 0, .55, .30, .15, .06, .9, .55, .2, .12, .12, .03, .15, .7])


def load(path):
    b = open(path, "rb").read()
    assert b[:4] == b"BAF1"
    at, parts = 8, []
    for _ in range(struct.unpack_from("<I", b, 4)[0]):
        name = b[at:at + 24].rstrip(b"\0").decode().split(".")[0]
        mat, = struct.unpack_from("<I", b, at + 24)
        h = struct.unpack_from("<7f", b, at + 28)
        nv, nt = struct.unpack_from("<2I", b, at + 56)
        at += 64
        raw = np.frombuffer(b, np.uint8, nv * 16, at).reshape(nv, 16)
        v = raw[:, :12].copy().view("<f4").reshape(nv, 3).astype(float)
        n = raw[:, 12:15].copy().view(np.int8).astype(float) / 127
        t = np.frombuffer(b, "<u2", nt * 3, at + nv * 16).reshape(nt, 3).astype(int)
        at += nv * 16 + nt * 6
        parts.append((name, mat, np.array(h[:3]), np.array(h[3:6]), h[6], v, n, t))
    return parts


def rx(a):
    c, s = math.cos(a), math.sin(a)
    return np.array([[1, 0, 0], [0, c, -s], [0, s, c]])


def ry(a):
    c, s = math.cos(a), math.sin(a)
    return np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]])


def assemble(parts, o):
    fr, seats = o["frame"], {p[0]: p for p in parts if "_at" in p[0]}
    hubs = [p for p in parts if p[0] in ("hub", f"hub{fr}")]
    V, N, T, M, n0 = [], [], [], [], 0

    def put(v, n, t, m):
        nonlocal n0
        V.append(v), N.append(n), T.append(t + n0), M.append(np.full(len(v), m))
        n0 += len(v)

    variant = {"frame": fr, "motor": fr, "batt": o["batt"], "cam": o["cam"], "mount": o["cam"]}

    def drawn(name):
        base = name.rstrip("0123")
        return str(variant[base]) in name if base != name and base in variant else name in ("motor", f"prop{o['prop']}", "body", "fpv", "ail_l", "ail_r", "elev", "rud")

    for name, mat, piv, ax, rad, v, n, t in parts:
        if not len(t) or not drawn(name):
            continue
        if name.startswith(("motor", "prop")):
            for i, h in enumerate(hubs):
                r = ry(math.atan2(h[2][0], h[2][2]))
                k = 1.0
                if name.startswith("prop"):
                    r = ry(0.5 + i)
                    k = h[4] / rad
                    if i % 2 == 0:
                        r = r @ np.diag([-1, 1, 1])
                put((v - piv) * k @ r.T + h[2], n @ r.T, t[:, ::-1] if np.linalg.det(r) < 0 else t, mat)
        else:
            base = name.rstrip("0123")
            r = rx(math.radians(o["tilt"] * (0.85 if base == "cam" else 1))) if base in ("cam", "fpv") else np.eye(3)
            s = seats.get({"mount": "cam"}.get(base, base) + f"_at{fr}")
            if s:
                f = np.diag([-1, -1, 1]) if s[3][1] < 0 else np.eye(3)
                v = ((v - piv) @ r.T + piv) * (s[4] or 1) @ f.T + s[2]
                put(v, n @ r.T @ f.T, t, mat)
            else:
                put((v - piv) @ r.T + piv, n @ r.T, t, mat)
    return np.concatenate(V), np.concatenate(N), np.concatenate(T), np.concatenate(M)


def occlusion(V, N, T):
    """Ambient occlusion from a voxel grid, as in airframe.rs."""
    lo, hi = V.min(0), V.max(0)
    cell = (hi - lo).max() / 88
    dim = np.ceil((hi - lo) / cell).astype(int) + 3
    g = np.zeros(dim, bool)
    a, b, c = V[T[:, 0]], V[T[:, 1]], V[T[:, 2]]
    m = np.maximum(np.linalg.norm(b - a, axis=1), np.linalg.norm(c - a, axis=1))
    k = np.clip(np.ceil(m / cell * 1.4), 1, 60).astype(int)
    for q in np.unique(k):
        s = k == q
        for i in range(q + 1):
            for j in range(q + 1 - i):
                p = a[s] + (b[s] - a[s]) * i / q + (c[s] - a[s]) * j / q
                g[tuple(((p - lo) / cell + 1).astype(int).T)] = True
    occ, tot = np.zeros(len(V)), 0
    for d in fib(24):
        w = N @ d
        hit = np.zeros(len(V))
        for step in (2.0, 3.0, 4.2, 6.0, 8.5, 12.0):
            p = ((V + (d + N * 0.35) * step * cell - lo) / cell + 1).astype(int)
            ok = ((p >= 0) & (p < dim)).all(1)
            h = np.zeros(len(V), bool)
            h[ok] = g[tuple(p[ok].T)]
            hit = np.maximum(hit, h * (1 - step / 15))
        w = np.maximum(w, 0)
        occ += hit * w
        tot = tot + w
    return 1 - occ / np.maximum(tot, 1e-6)


def fib(n):
    out = []
    for i in range(n):
        y = 1 - (2 * i + 1) / n
        a = i * 2.399963
        r = math.sqrt(1 - y * y)
        out.append(np.array([r * math.cos(a), y, r * math.sin(a)]))
    return out


def shade(V, N, T, M):
    ao = occlusion(V, N, T)
    key = np.array([-0.45, 0.8, -0.4])
    key /= np.linalg.norm(key)
    half = key + (0, 0.35, 0.65)
    half /= np.linalg.norm(half)
    hemi = 0.5 + 0.5 * N[:, 1:2]
    amb = np.array([.34, .32, .30]) * (1 - hemi) + np.array([.62, .66, .72]) * hemi
    d = np.maximum(N @ key, 0)[:, None]
    f = amb * ao[:, None] + d * np.array([.62, .59, .54]) * (0.35 + 0.65 * ao[:, None])
    g = GLOSS[M][:, None]
    s = np.maximum(N @ half, 0)[:, None] ** 24 * g * ao[:, None]
    rim = (1 - np.abs(N[:, 1:2])) * 0.05 * ao[:, None]
    c = COL[M] * f + s + rim * (0.4 + g)
    led = M == 3
    c[led] = COL[3] * 1.0
    return np.clip(c, 0, 1)


def render(V, C, T, yaw, pitch, zoom, size):
    ss = 2
    w = size * ss
    e = np.array([math.sin(yaw) * math.cos(pitch), math.sin(pitch), math.cos(yaw) * math.cos(pitch)])
    ext = np.linalg.norm(V[:, [0, 2]], axis=1).max()
    ctr = np.array([0, ext * 0.12, 0])
    dist = ext * 2.7 / zoom
    f = -e
    r = np.cross(f, (0, 1, 0))
    r /= np.linalg.norm(r)
    u = np.cross(r, f)
    q = V - ctr - e * dist
    z = q @ f
    s = w * 0.5 / math.tan(math.radians(17))
    X, Y = w / 2 + q @ r / z * s, w / 2 - q @ u / z * s
    img = np.empty((w, w, 3))
    img[:] = (np.linspace(.42, .20, w)[:, None, None]) * np.array([.9, 1.0, 1.15])
    zb = np.zeros((w, w))
    iz = 1 / z
    for a, b, c in T:
        x0, x1, x2, y0, y1, y2 = X[a], X[b], X[c], Y[a], Y[b], Y[c]
        d = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0)
        if abs(d) < 1e-9:
            continue
        ax, bx = max(int(min(x0, x1, x2)), 0), min(int(max(x0, x1, x2)) + 2, w)
        ay, by = max(int(min(y0, y1, y2)), 0), min(int(max(y0, y1, y2)) + 2, w)
        if ax >= bx or ay >= by:
            continue
        px, py = np.arange(ax, bx) + 0.5, (np.arange(ay, by) + 0.5)[:, None]
        l1 = ((px - x0) * (y2 - y0) - (x2 - x0) * (py - y0)) / d
        l2 = ((x1 - x0) * (py - y0) - (px - x0) * (y1 - y0)) / d
        l0 = 1 - l1 - l2
        iz_ = l0 * iz[a] + l1 * iz[b] + l2 * iz[c]
        m = (l0 >= 0) & (l1 >= 0) & (l2 >= 0) & (iz_ > zb[ay:by, ax:bx])
        if not m.any():
            continue
        zb[ay:by, ax:bx][m] = iz_[m]
        if d > 0:  # seen from the inside: a hole or a flipped face
            img[ay:by, ax:bx][m] = (1, 0, 1)
        else:
            img[ay:by, ax:bx][m] = (l0[m][:, None] * C[a] + l1[m][:, None] * C[b] + l2[m][:, None] * C[c])
    return img.reshape(size, ss, size, ss, 3).mean((1, 3))


def main():
    o = dict(frame="0", batt="1", cam="0", prop="3", tilt="25", yaw="215", pitch="25", zoom="1", size="700", cols="0")
    files = []
    for a in sys.argv[2:]:
        if "=" in a:
            o.update([a.split("=")])
        else:
            files.append(a)
    tiles = []
    for f in files:
        parts = load(f)
        for fr in o["frame"].split(","):
            q = dict(frame=int(fr), batt=int(o["batt"]), cam=int(o["cam"]), prop=int(o["prop"]), tilt=float(o["tilt"]))
            V, N, T, M = assemble(parts, q)
            C = shade(V, N, T, M)
            print(f, "style", fr, len(T), "triangles", len(V), "vertices")
            for y in o["yaw"].split(","):
                for p in o["pitch"].split(","):
                    tiles.append(render(V, C, T, math.radians(float(y)), math.radians(float(p)), float(o["zoom"]), int(o["size"])))
    cols = int(o["cols"]) or min(len(tiles), 4 if len(tiles) > 6 else 3 if len(tiles) != 4 else 2)
    while len(tiles) % cols:
        tiles.append(np.zeros_like(tiles[0]))
    rows = [np.concatenate(tiles[i:i + cols], 1) for i in range(0, len(tiles), cols)]
    Image.fromarray((np.concatenate(rows) * 255).astype(np.uint8)).save(sys.argv[1])


main()
