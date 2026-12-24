#!/usr/bin/env python3
"""Turn open survey data of the United States into data/places/SantaMonica*.
Sources and licences: docs/PLACES.md. Everything used is in the public domain.

Usage: python3 -I tools/santa_monica_data.py <downloads> <repository>/data/places [step...]
Needs numpy, scipy, tifffile, imagecodecs, pyproj, laspy[lazrs] and pillow. <downloads> holds

  las/*.laz        USGS 3DEP laser scan of 2023 around the college, UTM 11N
  las16/*.npz      the scan of 2016 around it, made by the step "around"
  dem.npy          3DEP ground, 1 m, 363000,3763700,365600,3766300 (UTM 11N)
  dem_wide.npy     3DEP ground, 5 m, 358200,3759000,370200,3771000
  dem_far.tif      3DEP ground, 20 m, north-west corner 349180,3780000
  naip_near.npz    NAIP 2024, four bands: a = dots, o = west, north, metres a dot
  naip_wide.npz    the same, coarser, for the country around
  tiger/roads.zip  Census TIGER/Line roads of Los Angeles County

The steps, all of them in this order if none is named: grid roofs houses shade
cover trees streets ring write. x runs along Pico Boulevard to the north-east,
z to the south-east, in metres; heights are above the sports field.
"""

import glob
import json
import os
import pickle
import struct
import sys
import time
import zipfile
from pathlib import Path

import laspy
import numpy as np
import tifffile
from PIL import Image, ImageDraw
from pyproj import Transformer
from scipy.cluster.vq import kmeans2
from scipy.ndimage import (
    binary_closing,
    binary_dilation,
    binary_erosion,
    binary_opening,
    binary_propagation,
    correlate1d,
    distance_transform_edt,
    find_objects,
    gaussian_filter,
    gaussian_filter1d,
    grey_dilation,
    label,
    map_coordinates,
    maximum_filter,
    median,
    median_filter,
    minimum_filter,
    sum_labels,
    uniform_filter,
    uniform_filter1d,
)

D = str(Path(sys.argv[1])) + "/"
OUT = Path(sys.argv[2])
C = np.array([364200.0, 3764985.0])
AZ = np.radians(57.0)
HALF = 864.0
ZERO = 45.63
R = np.array([np.sin(AZ), np.cos(AZ)])
F = np.array([-np.cos(AZ), np.sin(AZ)])
G = 0.5
N = int(2 * (HALF + 36) / G)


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


def en(x, z):
    return C[0] + R[0] * x - F[0] * z, C[1] + R[1] * x - F[1] * z


def xz(e, n):
    e, n = np.asarray(e) - C[0], np.asarray(n) - C[1]
    return e * R[0] + n * R[1], -(e * F[0] + n * F[1])


def load():
    o = None
    for f in sorted(glob.glob(D + "las/*_g.npz")):
        a = dict(np.load(f))
        if o is None:
            o = a
            continue
        for k in o:
            o[k] = np.maximum(o[k], a[k])
    return o


def fill(a):
    i = distance_transform_edt(a < -90, return_distances=False, return_indices=True)
    return a[i[0], i[1]]


def shapes(path):
    z = zipfile.ZipFile(path)
    n = [i for i in z.namelist() if i.endswith(".shp")][0][:-4]
    s, d = z.read(n + ".shp"), z.read(n + ".dbf")
    cnt, hl, rl = struct.unpack("<IHH", d[4:12])
    f = []
    p = 32
    while d[p] != 13:
        f.append((d[p : p + 11].split(b"\0")[0].decode(), d[p + 16]))
        p += 32
    o = 100
    k = 0
    while o < len(s):
        l = struct.unpack(">i", s[o + 4 : o + 8])[0] * 2
        b = s[o + 8 : o + 8 + l]
        o += 8 + l
        q = hl + k * rl + 1
        k += 1
        a = {}
        for name, w in f:
            a[name] = d[q : q + w].decode("latin1").strip()
            q += w
        if struct.unpack("<i", b[:4])[0] not in (3, 5):
            continue
        parts, pts = struct.unpack("<ii", b[36:44])
        st = list(struct.unpack(f"<{parts}i", b[44 : 44 + 4 * parts])) + [pts]
        v = struct.unpack(f"<{2 * pts}d", b[44 + 4 * parts : 44 + 4 * parts + 16 * pts])
        yield a, [[(v[2 * i], v[2 * i + 1]) for i in range(st[j], st[j + 1])] for j in range(parts)]


def tile(f):
    o = D + "las/" + f + "_g.npz"
    if os.path.exists(o):
        return
    l = laspy.read(D + "las/" + f + ".laz")
    x, z = xz(l.x, l.y)
    y = np.asarray(l.z)
    c = np.asarray(l.classification)
    r, n = np.asarray(l.return_number), np.asarray(l.number_of_returns)
    i, j = ((x + HALF + 36) / G).astype(int), ((z + HALF + 36) / G).astype(int)
    k = (i >= 0) & (j >= 0) & (i < N) & (j < N) & ~np.isin(c, (7, 18))
    i, j, y, c, r, n = [a[k] for a in (i, j, y, c, r, n)]
    q = j * N + i
    top = np.full(N * N, -99, np.float32)
    np.maximum.at(top, q, y.astype(np.float32))
    last = np.full(N * N, -99, np.float32)
    m = r == n
    np.maximum.at(last, q[m], y[m].astype(np.float32))
    one = np.bincount(q[n == 1], minlength=N * N)
    al = np.bincount(q[r == 1], minlength=N * N)
    g = c == 2
    s = np.bincount(q[g], y[g], N * N)
    w = np.bincount(q[g], minlength=N * N)
    gnd = np.where(w > 0, s / np.maximum(w, 1), -99).astype(np.float32)
    sh = lambda a: a.reshape(N, N)
    np.savez_compressed(o, top=sh(top), last=sh(last), gnd=sh(gnd), one=sh(one).astype(np.uint8), cnt=sh(al).astype(np.uint8))
    print(f, k.sum(), flush=True)


def ground():
    a = np.load(D + "dem.npy")
    g = np.arange(N) * G - HALF - 36 + G / 2
    X, Z = np.meshgrid(g, g)
    e, n = en(X, Z)
    return map_coordinates(a, [3766300 - n - 0.5, e - 363000 - 0.5], order=1, mode="nearest").astype(np.float32), X, Z


def plane(a, r):
    """how far a surface is from the best plane around each dot"""
    n = 2 * r + 1
    k = np.arange(-r, r + 1)
    m = uniform_filter(a, n)
    sx = uniform_filter1d(correlate1d(a, k.astype(float), 1) / (k @ k), n, 0)
    sz = uniform_filter1d(correlate1d(a, k.astype(float), 0) / (k @ k), n, 1)
    v = uniform_filter(a * a, n) - m * m - (sx**2 + sz**2) * (k @ k) / n
    return np.sqrt(np.maximum(v, 0)), sx / G, sz / G


def roofs():
    o = load()
    s, l = fill(o["top"]).astype(np.float64), fill(o["last"]).astype(np.float64)
    g, X, Z = ground()
    known = gaussian_filter((o["cnt"] > 0).astype(np.float32), 4) > 0.3
    one = gaussian_filter(o["one"].astype(np.float32), 2) / np.maximum(gaussian_filter(o["cnt"].astype(np.float32), 2), 0.01)
    lm = median_filter(l, 3)
    r, _, _ = plane(lm - g, 2)
    h = lm - g
    core = (h > 2.1) & (one > 0.72) & (r < 0.22) & known
    core = binary_opening(core, iterations=2)
    core = binary_opening(core, np.ones((5, 5)))
    m = binary_propagation(core, mask=binary_dilation(core, iterations=3) & (h > 1.9) & (one > 0.55))
    m = binary_closing(m, iterations=2) & (h > 1.7)
    m = binary_opening(m, np.ones((5, 5)))
    lab, n = label(m)
    size = np.bincount(lab.ravel())
    size[0] = 0
    m = size[lab] > 28 / G / G
    m = ~remove(~m, 6 / G / G)
    return m, h, s, g, o, known


def remove(m, least):
    lab, n = label(m)
    size = np.bincount(lab.ravel())
    size[0] = 0
    return size[lab] > least


def photo(X, Z):
    d = np.load(D + "naip_near.npz")
    a, o = d["a"], d["o"]
    e, n = en(X, Z)
    return np.stack([map_coordinates(a[..., k], [(o[1] - n) / o[2] - 0.5, (e - o[0]) / o[2] - 0.5], order=1, mode="nearest") for k in range(4)], -1).astype(
        np.float32
    )


def direction(m):
    """main direction of a body's edges, -45..45 degrees"""
    f = gaussian_filter(np.pad(m, 4).astype(np.float32), 1.6)
    gy, gx = np.gradient(f)
    return 0.25 * np.angle((((gx + 1j * gy) ** 4) / (np.hypot(gx, gy) ** 3 + 1e-9)).sum())


def turned(m, a):
    """a body in its own frame: mask on the half metre, and how to get back (dots)"""
    j, i = np.nonzero(m)
    c = np.array([i.mean(), j.mean()])
    r = int(np.hypot(np.ptp(i), np.ptp(j)) / 2 + 8)
    g = np.arange(-r, r + 1)
    U, V = np.meshgrid(g, g)
    co, si = np.cos(a), np.sin(a)
    x, y = c[0] + U * co - V * si, c[1] + U * si + V * co
    return (x, y), r, c


def loops(m):
    """outlines of a mask along the edges of its dots: the outer one first; land to the right"""
    H, W = m.shape
    q = np.pad(m, 1)
    nx = {}
    for (dj, di), a, b in (((-1, 0), (0, 0), (1, 0)), ((0, 1), (1, 0), (1, 1)), ((1, 0), (1, 1), (0, 1)), ((0, -1), (0, 1), (0, 0))):
        j, i = np.nonzero(q[1:-1, 1:-1] & ~q[1 + dj : H + 1 + dj, 1 + di : W + 1 + di])
        for y, x in zip(j.tolist(), i.tolist()):
            nx.setdefault((x + a[0], y + a[1]), []).append((x + b[0], y + b[1]))
    out = []
    while nx:
        s = min(nx, key=lambda k: (k[1], k[0]))
        p = [s]
        q_ = nx[s].pop()
        if not nx[s]:
            del nx[s]
        while q_ != s and q_ in nx:
            l = nx[q_]
            d = (q_[0] - p[-1][0], q_[1] - p[-1][1])
            k = 0
            if len(l) > 1:
                k = max(range(len(l)), key=lambda t: -(d[0] * (l[t][1] - q_[1]) - d[1] * (l[t][0] - q_[0])))
            n = l.pop(k)
            p.append(q_)
            if not l:
                del nx[q_]
            q_ = n
        out.append(np.array(p, float))
    A = lambda p: abs(0.5 * (p[:, 0] * np.roll(p[:, 1], -1) - p[:, 1] * np.roll(p[:, 0], -1)).sum())
    out.sort(key=A, reverse=True)
    return out, A


def dp(p, t):
    if len(p) < 3:
        return list(range(len(p)))
    a, b = p[0], p[-1]
    d = b - a
    n = np.hypot(*d)
    o = np.abs(d[0] * (p[:, 1] - a[1]) - d[1] * (p[:, 0] - a[0])) / n if n > 1e-6 else np.hypot(*(p - a).T)
    k = int(o.argmax())
    return [0, len(p) - 1] if o[k] < t else [i for i in dp(p[: k + 1], t)[:-1]] + [i + k for i in dp(p[k:], t)]


def straight(p, tol, cut=9):
    """fewer corners; sides close to the main directions are made parallel to them"""
    far = int(np.hypot(*(p - p[0]).T).argmax())
    q = np.vstack([p, p[:1]])
    a = dp(q[: far + 1], tol)
    b = dp(q[far:], tol)
    idx = a[:-1] + [i + far for i in b][:-1]
    n = len(idx)
    if n < 4:
        return None
    L = []
    for k in range(n):
        i, j = idx[k], idx[(k + 1) % n]
        s = q[i : j + 1] if j > i else np.vstack([q[i:-1], q[: j + 1]])
        d = s[-1] - s[0]
        w = np.degrees(np.arctan2(abs(d[1]), abs(d[0])))
        if w < 14:
            L.append((np.array([0, 1.0]), np.median(s[:, 1]), abs(d[0]), 0))
        elif w > 76:
            L.append((np.array([1.0, 0]), np.median(s[:, 0]), abs(d[1]), 1))
        else:
            v = np.array([-d[1], d[0]]) / np.hypot(*d)
            L.append((v, float(v @ s.mean(0)), np.hypot(*d), 2))
    M = []
    for l in L:  # neighbours of one direction: one line, or a step
        if M and M[-1][3] == l[3] < 2 and abs(M[-1][1] - l[1]) < 2.2:
            a = M[-1]
            M[-1] = (a[0], (a[1] * a[2] + l[1] * l[2]) / (a[2] + l[2]), a[2] + l[2], a[3])
        else:
            M.append(l)
    if len(M) > 2 and M[0][3] == M[-1][3] < 2 and abs(M[0][1] - M[-1][1]) < 2.2:
        a, l = M[0], M.pop()
        M[0] = (a[0], (a[1] * a[2] + l[1] * l[2]) / (a[2] + l[2]), a[2] + l[2], a[3])
    # corners the filters cut off are square again
    k = 0
    while len(M) > 4 and k < len(M):
        p0, q0 = M[k - 1], M[(k + 1) % len(M)]
        if M[k][3] == 2 and M[k][2] < cut and p0[3] < 2 and q0[3] < 2 and p0[3] != q0[3]:
            M.pop(k)
            k = 0
        else:
            k += 1
    out = []
    for k in range(len(M)):
        a, b = M[k - 1], M[k]
        det = a[0][0] * b[0][1] - a[0][1] * b[0][0]
        if abs(det) < 0.2:
            i = idx[k % len(idx)]
            c = q[i]
            out += [a[0] * (a[1] - a[0] @ c) + c, b[0] * (b[1] - b[0] @ c) + c]
        else:
            out.append(np.array([(a[1] * b[0][1] - b[1] * a[0][1]) / det, (a[0][0] * b[1] - b[0][0] * a[1]) / det]))
    out = np.array(out)
    return out if len(out) > 2 and np.isfinite(out).all() and np.hypot(*(out - p.mean(0)).T).max() < 1.4 * np.hypot(*(p - p.mean(0)).T).max() + 4 else None


def rects(m, least=32, share=0.05, most=7):
    """largest rectangles in turn"""
    m = m.copy()
    all_ = m.sum()
    out = []
    while m.sum() > all_ * share and len(out) < most:
        H, W = m.shape
        h = np.zeros(W, int)
        best = (0,)
        for j in range(H):
            h = np.where(m[j], h + 1, 0)
            st = []
            for i in range(W + 1):
                c = h[i] if i < W else 0
                while st and h[st[-1]] >= c:
                    t = h[st.pop()]
                    l = st[-1] + 1 if st else 0
                    if t * (i - l) > best[0]:
                        best = (t * (i - l), l, j - t + 1, i, j + 1)
                if i < W:
                    st.append(i)
        if best[0] < least or min(best[3] - best[1], best[4] - best[2]) < 5:
            break
        _, a, b, c, d = best
        out.append((a, b, c, d))
        m[b:d, a:c] = False
    return out


def on_campus(X, Z):
    """where nothing high and not green is left out"""
    return (abs(X + 15) < 232) & (Z > -190) & (Z < 165)


def in_levels(x, z):
    """houses kept with every level and corner, not as rectangles"""
    return abs(x + 15) < 235 and -190 < z < 235 and not (z > 165 and x > 40)


def run():
    r = np.load(D + "roofs.npz")
    m, h, known = r["m"], r["h"], r["known"]
    g, X, Z = ground()
    im = photo(X, Z)
    red, nir = im[..., 0], im[..., 3]
    nd = gaussian_filter((nir - red) / (nir + red + 1), 2)
    s = h + g
    lab, n = label(m)
    ids = np.arange(1, n + 1)
    median(nd, lab, ids)
    sum_labels(m, lab, ids)
    # crowns are green, also where they hang over a roof
    leaf = nd > 0.16
    m = m & ~binary_opening(leaf, iterations=3)
    m = remove(binary_opening(m, np.ones((5, 5))), 28 / G / G)
    # the campus has roofs of louvres and gardens: nothing green and high there is left out
    more = on_campus(X, Z) & (h > 2.6) & (nd < 0.10) & known
    m |= remove(binary_opening(more, np.ones((7, 7))), 60 / G / G)
    m = binary_closing(m, iterations=2) | m
    lab, n = label(m)
    box = find_objects(lab)
    flats, pitched = [], []
    t0 = time.time()
    rgb = im[..., :3]
    for k in range(n):
        b = box[k]
        b = tuple(slice(max(q.start - 6, 0), q.stop + 6) for q in b)
        w = lab[b] == k + 1
        _hb, sb = h[b], s[b]
        o = np.array([b[1].start, b[0].start])
        a = direction(w)
        (x, y), r, c = turned(w, a)
        q = lambda f, o_=1: map_coordinates(f.astype(np.float32), [y, x], order=o_, mode="constant")
        M = q(w) > 0.5
        S = q(np.where(w, sb, grey_dilation(np.where(w, sb, -99), 5)), 1)
        M = binary_opening(np.pad(M, 3), np.ones((4, 4)))[3:-3, 3:-3]
        if M.sum() < 100:
            continue
        gy, gx = np.gradient(gaussian_filter(np.where(M, S, np.median(S[M])), 1))
        sl = np.hypot(gx, gy) / G
        inn = binary_erosion(M, iterations=3)
        flat_ = (sl[inn] < 0.13).mean() if inn.sum() > 20 else 1.0
        back = lambda u, v_: np.stack(
            [
                (c[0] + o[0] + (u - r - 0.5) * np.cos(a) - (v_ - r - 0.5) * np.sin(a) + 0.5) * G - HALF - 36,
                (c[1] + o[1] + (u - r - 0.5) * np.sin(a) + (v_ - r - 0.5) * np.cos(a) + 0.5) * G - HALF - 36,
            ],
            -1,
        )

        def tone(mask):
            j, i = np.nonzero(mask & inn)
            if not len(j):
                j, i = np.nonzero(mask)
            P = rgb[(np.round(y[j, i] + o[1]).astype(int)).clip(0, N - 1), (np.round(x[j, i] + o[0]).astype(int)).clip(0, N - 1)]
            L = P.sum(1)
            P = P[L >= np.percentile(L, 35)]
            return [int(q_) for q_ in np.median(P, 0)]

        mid = back(np.array([r + 0.5]), np.array([r + 0.5]))[0]
        camp = in_levels(*mid) and M.sum() * G * G > 90
        if camp:
            # levels: edges higher than a step cut the roof into parts
            E = (maximum_filter(np.where(M, S, -99), 3) - minimum_filter(np.where(M, S, 999), 3) > 0.9) & M
            pl, pn = label(M & ~E)
            ps = np.bincount(pl.ravel(), minlength=pn + 1)
            ps[0] = 0
            keep = ps > 14 / G / G
            if not keep.any():
                pl, keep = M.astype(int), np.array([False, True])
            i_ = distance_transform_edt(~keep[pl], return_distances=False, return_indices=True)
            pl = np.where(M, pl[i_[0], i_[1]], 0)
            hs = {int(q_): float(np.median(S[pl == q_])) for q_ in np.unique(pl) if q_}
            # nearly the same height is one part
            for q1 in sorted(hs, key=hs.get):
                for q2 in list(hs):
                    if q1 != q2 and q1 in hs and abs(hs[q1] - hs[q2]) < 0.45 and (binary_dilation(pl == q1, iterations=2) & (pl == q2)).any():
                        pl[pl == q1] = q2
                        hs[q2] = float(np.median(S[pl == q2]))
                        del hs[q1]
                        break
            for q_, top in hs.items():
                # a lower part reaches under its higher neighbours' edge
                P = binary_opening(np.pad(pl == q_, 2), np.ones((3, 3)))[2:-2, 2:-2]
                if P.sum() < 40:
                    continue
                ls, A = loops(P)
                rs = [straight(l, 1.5) for l in ls if A(l) > (36 if l is ls[0] else 60)]
                if rs[0] is None:
                    continue
                flats.append(
                    dict(
                        y=round(top, 2),
                        c=tone(P),
                        p=[np.round(back(l[:, 0], l[:, 1]), 1).tolist() for l in rs if l is not None],
                        area=round(float(P.sum() * G * G)),
                        k=k,
                    )
                )
        else:
            for u0, v0, u1, v1 in rects(M, share=0.04, most=9):
                Q = S[v0:v1, u0:u1]
                U, V = Q.mean(0), Q.mean(1)
                along = np.ptp(gaussian_filter1d(U, 2)) < np.ptp(gaussian_filter1d(V, 2))
                e = 2
                ed = np.concatenate([Q[:e].ravel(), Q[-e:].ravel()]) if along else np.concatenate([Q[:, :e].ravel(), Q[:, -e:].ravel()])
                ends = np.concatenate([Q[:, :e].ravel(), Q[:, -e:].ravel()]) if along else np.concatenate([Q[:e].ravel(), Q[-e:].ravel()])
                eave, top = float(np.median(ed)), float(np.percentile(Q, 94))
                rise = max(top - eave, 0) if flat_ < 0.55 else 0
                eave = eave if rise > 0.6 else float(np.median(Q))
                rise = rise if rise > 0.6 else 0
                hip = int(rise > 0.6 and (np.median(ends) - eave) < 0.45 * rise)
                mk = np.zeros_like(M)
                mk[v0:v1, u0:u1] = True
                cc = back(np.array([(u0 + u1) / 2]), np.array([(v0 + v1) / 2]))[0]
                hu, hv = (u1 - u0) * G / 2, (v1 - v0) * G / 2
                an = a if along else a + np.pi / 2
                hu, hv = (hu, hv) if along else (hv, hu)
                pitched.append(
                    [round(float(cc[0]), 1), round(float(cc[1]), 1), round(hu, 2), round(hv, 2), round(float(an), 3), round(eave, 2), round(rise, 2), hip]
                    + tone(mk & M)
                    + [k]
                )
    json.dump(dict(flats=flats, pitched=pitched), open(D + "houses.json", "w"))
    print("flat parts", len(flats), "corners", sum([len(l) for f in flats for l in f["p"]]), "pitched", len(pitched), round(time.time() - t0), "s")
    return m


def cover():
    r = np.load(D + "roofs.npz")
    h = r["h"]
    g, X, Z = ground()
    s = slice(72, 72 + 3456)
    im = photo(X, Z)[s, s]
    h = h[s, s]
    B = lambda a: a.reshape(1728, 2, 1728, 2, *a.shape[2:]).mean((1, 3))
    im = B(im)
    H = h.reshape(1728, 2, 1728, 2).max((1, 3))
    R, Gn, Bl, I = [im[..., k] for k in range(4)]
    L = (R + Gn + Bl) / 3
    nd = (I - R) / (I + R + 1)
    warm = (R - Bl) / (L + 1)
    return im, H, L, nd, warm


def shade():
    """direction of the sun in the photograph: casts the shadows of the laser heights and compares with what is dark"""
    im, H, L, nd, warm = cover()
    g, X, Z = ground()
    s = slice(72, 72 + 3456)
    gr = g[s, s].reshape(1728, 2, 1728, 2).mean((1, 3))
    T = gr + np.where(H > 1.5, H, 0)

    def cast(az, el, T, gr_, step=1.0):
        dx, dz = np.cos(az), np.sin(az)
        out = np.zeros(T.shape, bool)
        n = T.shape[0]
        yy, xx = np.mgrid[0:n, 0:n]
        for d in np.arange(1.5, 60, step):
            a = np.round(xx + dx * d).astype(int).clip(0, n - 1)
            b = np.round(yy + dz * d).astype(int).clip(0, n - 1)
            out |= T[b, a] > gr_ + d * np.tan(el) + 0.3
        return out

    c = np.s_[500:1200, 500:1200]
    T_ = T[c]
    gr_ = gr[c]
    free = H[c] < 1.5
    lum = im[..., :3].mean(-1)[c]
    best = []
    for az in range(0, 360, 15):
        for el in (30, 45, 60):
            S = cast(np.radians(az), np.radians(el), T_, gr_)
            a = S & free
            b = ~S & free
            best.append((lum[b].mean() - lum[a].mean(), az, el))
    best.sort(reverse=True)
    print(best[:4])
    _, a0, e0 = best[0]
    best = []
    for az in range(a0 - 15, a0 + 16, 3):
        for el in range(e0 - 14, e0 + 15, 4):
            S = cast(np.radians(az), np.radians(el), T_, gr_)
            a = S & free
            b = ~S & free
            best.append((round(float((lum[b].mean() - lum[a].mean()) * np.sqrt(a.mean())), 2), az, el))
    best.sort(reverse=True)
    print(best[:5])
    _, az, el = best[0]
    S = cast(np.radians(az), np.radians(el - 4), T, gr)
    np.save(D + "shade.npy", S)
    print(S.mean())


def ground_cover():
    """what lies on the ground (1 m) from colour and infrared; shadows are worked out from the heights, not read as a surface"""
    im, H, L, nd, warm = cover()
    S = np.load(D + "shade.npy")
    n = 1728
    g_ = np.arange(n) - HALF + 0.5
    X, Z = np.meshgrid(g_, g_)
    camp = (X > -236) & (X < 206) & (Z > -186) & (Z < 166)
    ndv = gaussian_filter(nd, 0.7)
    low = H < 1.5

    def big(m, a):
        l, k = label(m)
        s = np.bincount(l.ravel())
        s[0] = 0
        return (s >= a)[l]

    disk = lambda r: np.hypot(*np.mgrid[-r : r + 1, -r : r + 1]) <= r + 0.3
    sun = low & ~S & (L > 62)
    green = ndv > np.where(camp, 0.075, 0.085)
    tar = sun & ~green & (L < 148) & (abs(warm) < 0.095)
    dirt = sun & ~green & (warm > 0.17) & (ndv > np.where(camp, 0.02, 0.0)) & ~camp
    hard = sun & ~green & ~tar & ~dirt
    c = np.full(H.shape, 255, np.uint8)
    c[tar] = 0
    c[hard] = 1
    c[dirt] = 2
    c[low & green] = 3
    # under crowns: green if much of it is around, else what lies next to it
    i = distance_transform_edt(c == 255, return_distances=False, return_indices=True)
    c = c[i[0], i[1]]
    sc = np.stack([gaussian_filter((c == k).astype(np.float32), 1.5) for k in range(4)])
    c = sc.argmax(0).astype(np.uint8)
    a = binary_opening(c == 0, disk(3))
    a = big(a, 220)
    c[(c == 0) & ~a] = 1
    if True:  # patches too small to be meant
        for k, m in ((2, 60), (3, 14), (1, 20)):
            bad = (c == k) & ~big(c == k, m)
            i = distance_transform_edt(bad, return_distances=False, return_indices=True)
            c = c[i[0], i[1]]
    # the campus: lawns where it is wide and open, beds with shrubs elsewhere, light paving between
    lots = [(-188, -143, -100, -116), (150, -30, 196, -14)]
    lot = np.zeros(H.shape, bool)
    for x0, z0, x1, z1 in lots:
        lot |= (X > x0) & (X < x1) & (Z > z0) & (Z < z1)
    tree = (H >= 1.5) & (ndv > 0.10)
    grove = big(binary_opening(tree | ((c == 3) & low), disk(2)), 40)
    g3 = (c == 3) | grove
    wide = big(binary_opening(g3 & (H < 9), disk(4)), 260)
    m = camp & (c != 3) & ~lot
    c[m] = 1
    c[camp & grove & (c != 3)] = 2
    c[camp & (c == 3) & ~wide] = 2

    def poly(p, k):
        I = Image.new("L", (n, n))
        ImageDraw.Draw(I).polygon([(x + HALF, z + HALF) for x, z in p], fill=1)
        return np.asarray(I) > 0

    # lawns west and south of the walk through the quad, as in the photograph
    for p in ([(4, -70), (14, -66), (24, -50), (27, -30), (26, -13), (3, -13)], [(12, -6), (26, -8), (33, 10), (34, 24), (20, 26), (10, 12)]):
        q = poly(p, 3)
        c[q & (c != 2) | q & (H < 1.5)] = 3
    # the building site of 2024 around the curved house: beds and walks (estimated)
    site = poly([(60, 62), (100, 58), (136, 46), (150, 60), (160, 102), (200, 108), (196, 166), (70, 166)], 2)
    json.load(open(D + "houses.json"))
    curved = (H > 6) & (np.hypot(X - 125, Z - 125) < 62)
    d = distance_transform_edt(~curved)
    c[site] = 2
    c[site & (d < 5.5)] = 1
    I = Image.new("L", (n, n))
    dr = ImageDraw.Draw(I)
    for l in (
        [(62, 66), (84, 76), (104, 74), (128, 58), (138, 46)],
        [(128, 58), (138, 84), (150, 104)],
        [(84, 76), (82, 100), (78, 130), (74, 166)],
        [(104, 74), (110, 96)],
        [(150, 166), (156, 150)],
    ):
        dr.line([(x + HALF, z + HALF) for x, z in l], fill=1, width=5)
    c[site & (np.asarray(I) > 0)] = 1
    c[site & (d > 9) & (c == 2) & (X < 100) & (Z > 82) & (Z < 140)] = 3
    np.save(D + "cover2.npy", c)


def trees():
    o = load()
    r = np.load(D + "roofs.npz")
    m, known = r["m"], r["known"]
    g, X, Z = ground()
    top = fill(o["top"])
    h = np.clip(top - g, 0, 60)
    im = photo(X, Z)
    nd = (im[..., 3] - im[..., 0]) / (im[..., 3] + im[..., 0] + 1)
    nd = gaussian_filter(nd, 2)
    one = gaussian_filter(o["one"].astype(np.float32), 2) / np.maximum(gaussian_filter(o["cnt"].astype(np.float32), 2), 0.01)
    m = m & ~binary_dilation(binary_opening(nd > 0.15, iterations=3), iterations=2)
    v = np.where(m, 0, h) * np.clip((nd + 0.02) / 0.08, 0, 1)
    s = gaussian_filter(v, 1.3)
    out = []
    taken = np.zeros(v.shape, bool)
    pk = (s == maximum_filter(s, 7)) & (s > 1.7) & known
    j, i = np.nonzero(pk)
    od = np.argsort(-s[j, i])
    K = 30
    yy, xx = np.mgrid[-K : K + 1, -K : K + 1]
    R = np.hypot(yy, xx)
    for q in od:
        a, b = j[q], i[q]
        if taken[a, b] or not (K < a < N - K - 1 and K < b < N - K - 1):
            continue
        w = s[a - K : a + K + 1, b - K : b + K + 1]
        t = float(np.percentile(v[a - 3 : a + 4, b - 3 : b + 4], 96))
        # crown: how far out until it falls under 55 % or rises again
        rad = []
        for k in range(12):
            c, d = np.cos(k * np.pi / 6), np.sin(k * np.pi / 6)
            last = w[K, K]
            for e in range(1, K):
                x = w[int(round(K + d * e)), int(round(K + c * e))]
                if x < 0.55 * w[K, K] or x > last + 0.25:
                    break
                last = min(last, x)
            rad.append(e * G)
        rad = np.sort(rad)
        cr = float(np.mean(rad[3:10]))
        disk = R <= cr / G
        leaf = float(nd[a - K : a + K + 1, b - K : b + K + 1][disk].mean())
        on = float(one[a - K : a + K + 1, b - K : b + K + 1][disk].mean())
        if cr < 0.8 or t < 2.6 or leaf < 0.055:
            continue
        taken[a - K : a + K + 1, b - K : b + K + 1] |= R <= max(cr * 0.75 / G, 3)
        # what stands between the crown and the ground around it
        ring = (R > cr / G + 1) & (R < cr / G + 5)
        low = float(np.percentile(w[ring], 30))
        out.append([X[a, b], Z[a, b], t, cr, leaf, on, low, float(m[a, b])])
    return np.array(out)


def is_palm(t):
    x, z, h, c, leaf, on, low, roof = t.T
    return (h > 7.5) & (c < 3.2) & (h / c > 4) & (leaf > 0.04) & (low < 0.42 * h)


def lines():
    T = Transformer.from_crs(4269, 26911, always_xy=True)
    for a, ps in shapes(D + "tiger/roads.zip"):
        for p in ps:
            q = np.array(p)
            if q[:, 0].min() > -118.455 or q[:, 0].max() < -118.485 or q[:, 1].min() > 34.03 or q[:, 1].max() < 34.0:
                continue
            e, n = T.transform(q[:, 0], q[:, 1])
            yield a, np.stack(xz(e, n), 1)


def resample(p, d):
    s = np.r_[0, np.cumsum(np.hypot(*np.diff(p, axis=0).T))]
    t = np.linspace(0, s[-1], max(int(s[-1] / d), 1) + 1)
    return np.stack([np.interp(t, s, p[:, k]) for k in (0, 1)], 1)


def clip(p, m):
    p = resample(p, 2.0)
    ok = np.abs(p).max(1) < m
    out = []
    r = []
    for q, k in zip(p, ok):
        if k:
            r.append(q)
        elif r:
            out.append(np.array(r))
            r = []
    if r:
        out.append(np.array(r))
    return [r for r in out if len(r) > 8]


def find_streets():
    """TIGER centre lines, moved onto the asphalt of the photograph, with its width"""
    im, H, L, nd, warm = cover()
    hid = binary_dilation(H > 1.6, iterations=1)
    # asphalt: grey, of even darkness
    A = np.where((abs(warm) < 0.12) & (nd < 0.09) & (L < 128), 1.0, -1.0)
    A[hid | (L < 55)] = 0
    out = []
    rep = []
    for a, p in lines():
        kind = a["MTFCC"]
        for r in clip(p, HALF - 1):
            f = gaussian_filter1d(r, 6, axis=0, mode="nearest")
            d = np.gradient(f, axis=0)
            d /= np.hypot(*d.T)[:, None] + 1e-9
            n = np.stack([-d[:, 1], d[:, 0]], 1)
            t = np.arange(-20, 20.01, 0.5)
            P = r[:, None] + n[:, None] * t[None, :, None]
            S = map_coordinates(A, [P[..., 1] + HALF - 0.5, P[..., 0] + HALF - 0.5], order=0, mode="nearest")
            K = max(round(len(r) / 40), 1)
            fit = []
            mid = 6.5 if kind == "S1400" and a["FULLNAME"] and not a["FULLNAME"].endswith((" Ct", " Pl N", " Pl S")) else 3.5
            for k in range(K):
                lo, hi = int(len(r) * k / K), int(len(r) * (k + 1) / K)
                lo, hi = max(lo - 8, 0), hi + 8
                Q = S[lo:hi]
                W = (Q != 0).sum(0)
                prof = np.where(W > 5, Q.sum(0) / np.maximum(W, 1), 0)
                prof = gaussian_filter1d(prof, 1)
                c = np.r_[0, np.cumsum(prof - 0.05)]
                best = (-9, 0, 0)
                for i in range(len(t)):
                    for j in range(i + 7, len(t)):
                        off, w = (t[i] + t[j]) / 2, t[j] - t[i]
                        if abs(off) > 7:
                            continue
                        v = c[j + 1] - c[i] - 0.10 * abs(off) - 0.12 * max(abs(w - 2 * mid) - 3, 0)
                        if v > best[0]:
                            best = (v, off, w)
                fit.append(best + ((lo + hi) / 2,))
            fit = np.array(fit)
            good = fit[:, 0] > 3.5
            w = float(np.median(fit[good, 2])) if good.any() else 1.5 * mid
            rep.append((a["FULLNAME"], kind, len(r) * 2, K, int(good.sum()), round(w, 1), fit[:, 1].round(1).tolist()))
            off = np.interp(np.arange(len(r)), fit[good, 3], median_filter(fit[good, 1], 3, mode="nearest")) if good.any() else np.zeros(len(r))
            off = gaussian_filter1d(off, 8, mode="nearest")
            out.append(dict(name=a["FULLNAME"], kind=kind, p=r + n * off[:, None], w=w, good=int(good.sum()), k=K))
    pickle.dump(out, open(D + "streets.pkl", "wb"))


def ring():
    d = np.load(D + "ring.npz")
    L, T = d["last"], d["top"]
    x = np.arange(2800) * 2 - 3400 + 1.0
    z = np.arange(2200) * 2 - 2200 + 1.0
    X, Z = np.meshgrid(x, z)
    e, n = en(X, Z)
    w = np.load(D + "dem_wide.npy")
    g = map_coordinates(w, [(3771000 - n) / 5 - 0.5, (e - 358200) / 5 - 0.5], order=1, mode="nearest")
    known = T > -90
    i = distance_transform_edt(~known, return_distances=False, return_indices=True)
    L, T = L[i[0], i[1]], T[i[0], i[1]]
    h, t = median_filter(L - g, 3), T - g
    near = distance_transform_edt(~known) < 4
    im = np.load(D + "naip_wide.npz")
    a, o = im["a"], im["o"]
    ph = np.stack([map_coordinates(a[..., k], [(o[1] - n) / o[2] - 0.5, (e - o[0]) / o[2] - 0.5], order=1, mode="nearest") for k in range(4)], -1).astype(
        np.float32
    )
    nd = gaussian_filter((ph[..., 3] - ph[..., 0]) / (ph[..., 3] + ph[..., 0] + 1), 1)
    out = np.maximum(abs(X), abs(Z))
    m = (h > 2.4) & near & (nd < 0.14) & (out > HALF + 3) & (out < 2150)
    m = binary_opening(m, np.ones((3, 3)))
    lab, k = label(m)
    box = find_objects(lab)
    R = []
    for q in range(k):
        b = box[q]
        b = tuple(slice(max(s.start - 2, 0), s.stop + 2) for s in b)
        M = np.kron(lab[b] == q + 1, np.ones((2, 2), bool))
        H = np.kron(h[b], np.ones((2, 2)))
        ar = M.sum()
        far = out[b].mean()
        if ar < 70 or (far > 1330 and (ar < 220 or np.median(h[b][lab[b] == q + 1]) < 8)):
            continue
        an = direction(M)
        (u, v), r, c = turned(M, an)
        f = lambda a_, o_=1: map_coordinates(a_.astype(np.float32), [v, u], order=o_, mode="constant")
        W = f(M) > 0.5
        S = f(H)
        for u0, v0, u1, v1 in rects(W, least=45, share=0.12, most=5 if far < 1330 else 3):
            cu, cv = (u0 + u1) / 2 - r - 0.5, (v0 + v1) / 2 - r - 0.5
            px = c[0] + cu * np.cos(an) - cv * np.sin(an)
            pz = c[1] + cu * np.sin(an) + cv * np.cos(an)
            x_ = x[0] - 1 + b[1].start * 2 + px + 0.5
            z_ = z[0] - 1 + b[0].start * 2 + pz + 0.5
            j_, i_ = int((z_ + 2200) / 2), int((x_ + 3400) / 2)
            if not (0 <= j_ < 2200 and 0 <= i_ < 2800):
                continue
            R.append([x_, z_, (u1 - u0) / 2, (v1 - v0) / 2, an, float(np.median(S[v0:v1, u0:u1])), *ph[j_, i_, :3], float(g[j_, i_])])
    c = np.where(nd > 0.10, t, 0)
    s = gaussian_filter(np.clip(c, 0, 40), 0.8)
    pk = (s == maximum_filter(s, 5)) & (s > 4.5) & near & (out > HALF + 4) & (out < 1500)
    j, i = np.nonzero(pk)
    tr = np.stack([X[j, i], Z[j, i], t[j, i]], 1)
    return np.array(R), tr


def dem_at(x, z):
    e, n = en(x, z)
    a = np.load(D + "dem.npy")
    return map_coordinates(a, [3766300 - n - 0.5, e - 363000 - 0.5], order=1, mode="nearest") - ZERO


def wide_at(e, n):
    a = np.load(D + "dem_wide.npy")
    near = map_coordinates(a, [(3771000 - n) / 5 - 0.5, (e - 358200) / 5 - 0.5], order=1, mode="nearest")
    f = tifffile.imread(D + "dem_far.tif").astype(np.float32)
    f = np.where(f < -100, 0, f)
    far = map_coordinates(f, [(3780000 - n) / 20 - 0.5, (e - 349180) / 20 - 0.5], order=1, mode="nearest")
    out = (e < 358300) | (e > 370100) | (n < 3759100) | (n > 3770900)
    return np.where(out, far, near)


def within(c, p):
    p = np.array(p)
    q = np.roll(p, -1, 0)
    cut = (p[:, 1] > c[1]) != (q[:, 1] > c[1])
    return bool(((c[0] < (q[cut, 0] - p[cut, 0]) * (c[1] - p[cut, 1]) / (q[cut, 1] - p[cut, 1]) + p[cut, 0]).sum()) % 2)


def drawn(x, z):
    """where in the world a drawn far point lies: beyond 4 km pulled in, so all of it fits before the far plane"""
    r = np.hypot(x, z)
    k = np.where(r > 4000, (4000 + (r - 4000) * 6) / np.maximum(r, 1), 1.0)
    return x * k, z * k, 1 / k


def write(parts):
    if "relief" in parts:
        g = np.arange(-HALF, HALF + 2, 4.0)
        X, Z = np.meshgrid(g, g)
        fine = np.arange(-HALF - 4, HALF + 4.1, 1.0)
        FX, FZ = np.meshgrid(fine, fine)
        h = gaussian_filter(dem_at(FX, FZ), 1.0)[4:-4:4, 4:-4:4]
        write_hgt("SantaMonica.hgt", h, -HALF, -HALF, 4.0, 0.1)
        g = np.arange(-6500, 6501, 130.0)
        X, Z = np.meshgrid(g, g)
        x, z, k = drawn(X, Z)
        f = wide_at(*en(x, z))
        sea = f < 0.4
        h = (np.where(sea, 0, f) - ZERO) * k
        h = np.where(np.hypot(X, Z) > 6030, -90, h)
        write_hgt("SantaMonica_far.hgt", h, -6500.0, -6500.0, 130.0, 0.5)
        g = (np.arange(1024) + 0.5) / 1024 * 13000 - 6500
        X, Z = np.meshgrid(g, g)
        x, z, k = drawn(X, Z)
        e, n = en(x, z)
        d = np.load(D + "naip_wide.npz")
        a, o = d["a"], d["o"]
        i, j = (e - o[0]) / o[2] - 0.5, (o[1] - n) / o[2] - 0.5
        low = [gaussian_filter(a[..., q].astype(np.float32), 4) for q in range(4)]
        c = np.stack([map_coordinates(q, [j, i], order=1, mode="nearest") for q in low], -1)
        has = map_coordinates((low[0] > 8).astype(np.float32), [j, i], order=1, mode="constant") > 0.6
        f = wide_at(e, n)
        wet = binary_opening(f < 0.35, iterations=2) & (x < -1200)
        s = c[..., :3]
        has = binary_erosion(has & (np.hypot(X, Z) < 5200), iterations=4)
        town = np.median(s[has], 0)
        L_ = s.mean(-1, keepdims=True)
        s = L_ + (s - L_) * 1.7
        town = town.mean() + (town - town.mean()) * 1.7 + np.array([-6, 2, -10])
        sl = np.hypot(*np.gradient(gaussian_filter(f, 1))) / np.maximum(np.hypot(np.gradient(x, axis=1), np.gradient(z, axis=0)), 1)
        hill = gaussian_filter(((f > 150) | (sl > 0.16)).astype(np.float32), 5)[..., None]
        w_ = np.clip(gaussian_filter(has.astype(np.float32), 6) * 2 - 1, 0, 1)[..., None]
        s = np.where(has[..., None], s, 0)
        fill_ = town * (1 - hill) + np.array([96, 94, 62]) * hill
        s = s * w_ + fill_ * (1 - w_)
        s[wet] = (12, 60, 170)
        im = Image.fromarray(s.clip(0, 255).astype(np.uint8))
        im.resize((512, 512), Image.BOX).quantize(64, dither=0).save(OUT / "SantaMonica_far.png", optimize=True)
    if "cover" in parts:
        c = np.load(D + "cover2.npy").copy()
        p = Image.fromarray(c, "L").convert("P")
        p.putpalette([255, 0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0])
        p.save(OUT / "SantaMonica_ground.png", bits=2, optimize=True)
    if "json" in parts:
        J = json.load(open(D + "houses.json"))
        P = np.array(J["pitched"], float)
        t = np.load(D + "trees.npy")
        S = pickle.load(open(D + "streets.pkl", "rb"))
        out = {}
        # bridges: streets that cross the freeway
        o = np.load(D + "roofs.npz")["h"]
        way = [s for s in S if s["kind"] == "S1100"][0]["p"]
        br = []
        for s in S:
            if s["kind"] != "S1400":
                continue
            p = s["p"]
            q = np.array([np.hypot(*(way - v).T).min() for v in p])
            k = int(q.argmin())
            if q[k] > 9 or not 12 < k < len(p) - 12:
                continue
            up = map_coordinates(o, [(p[:, 1] + HALF + 36) * 2, (p[:, 0] + HALF + 36) * 2], order=0) > 2.2
            i = j = k
            while i > 0 and up[max(i - 2, 0) : i].any():
                i -= 1
            while j < len(p) - 1 and up[j + 1 : j + 3].any():
                j += 1
            if j - i < 12:
                print("no deck", s["name"], q[k], i, j)
                continue
            i, j = max(i - 2, 0), min(j + 2, len(p) - 1)
            y = dem_at(p[[max(i - 3, 0), min(j + 3, len(p) - 1)], 0], p[[max(i - 3, 0), min(j + 3, len(p) - 1)], 1])
            if any(np.hypot(b[0] - p[i, 0], b[2] - p[i, 1]) < 15 or np.hypot(b[0] - p[j, 0], b[2] - p[j, 1]) < 15 for b in br):
                continue
            br.append([p[i, 0], y[0], p[i, 1], p[j, 0], y[1], p[j, 1], max(s["w"], 11) / 2 + 2.4])
            print("bridge", s["name"], np.round(br[-1], 1))
        out["bridges"] = [np.round(b, 1).tolist() for b in br]

        def onb(x, z):
            r = np.zeros(np.shape(x), bool)
            for b in br:
                a, c = np.array([b[0], b[2]]), np.array([b[3], b[5]])
                d = c - a
                u = ((x - a[0]) * d[0] + (z - a[1]) * d[1]) / (d @ d)
                w = np.hypot(x - a[0] - d[0] * u, z - a[1] - d[1] * u)
                r |= (u > -0.12) & (u < 1.12) & (w < b[6] + 3)
            return r

        P = P[~onb(P[:, 0], P[:, 1])]
        ins = (np.abs(P[:, :2]) + np.hypot(P[:, 2], P[:, 3])[:, None]).max(1) < HALF - 2
        P = P[ins]
        np.random.seed(5)
        cen, _ = kmeans2(P[:, 8:11], 24, minit="++", seed=5)
        cen = cen[np.argsort(cen.sum(1))]
        tone = ((P[:, None, 8:11] - cen[None]) ** 2).sum(-1).argmin(1)
        out["tones"] = [int(v) for v in cen.round().ravel()]
        gy = dem_at(P[:, 0], P[:, 1])
        H = []
        for r, k, g in zip(P, tone, gy):
            H += [
                round(r[0], 1),
                round(r[1], 1),
                round(r[2], 1),
                round(r[3], 1),
                round(float(r[4]), 2),
                round(r[5] - ZERO, 1),
                round(r[6], 1),
                int(r[7]),
                int(k),
            ]
        out["houses"] = H
        out["flats"] = []
        for f in J["flats"]:
            # loops outside the first one are parts of their own, not holes
            ls = [[round(float(v), 1) for q in l for v in q] for l in f["p"]]
            own = [not within(np.mean(l, 0), f["p"][0]) for l in f["p"][1:]]
            head = [round(f["y"] - ZERO, 1)] + f["c"]
            out["flats"].append(head + ls[:1] + [l for l, o in zip(ls[1:], own) if not o])
            out["flats"] += [head + [l] for l, o in zip(ls[1:], own) if o]
        # trees: x, z, height, crown, palm?
        pal = is_palm(t)
        x, z, h, cr = t[:, 0], t[:, 1], t[:, 2], t[:, 3]
        camp = (abs(x + 15) < 250) & (abs(z) < 230)
        keep = (np.abs(t[:, :2]).max(1) < HALF - 6) & ~onb(x, z) & (camp | (h > 4.2) & (cr > 1.5) | pal)
        T = []
        for q in np.nonzero(keep)[0]:
            T += [round(x[q], 1), round(z[q], 1), round(h[q], 1), round(-cr[q] if pal[q] else cr[q], 1)]
        out["trees"] = T
        q = np.load(D + "beyond.npz")
        B = q["R"]
        B = B[(B[:, 5] < 45) & (B[:, 6:9].sum(1) > 90) & (B[:, 0] > -2350)]
        tb = ((B[:, None, 6:9] - cen[None]) ** 2).sum(-1).argmin(1)
        out["beyond"] = [
            v
            for r, k in zip(B, tb)
            for v in (int(round(r[0])), int(round(r[1])), round(r[2], 1), round(r[3], 1), round(float(r[4]), 2), round(r[5], 1), int(k))
        ]
        t2 = q["t"]
        m2 = np.abs(t2[:, :2]).max(1)
        t2 = t2[(t2[:, 2] < 30) & (t2[:, 2] > np.interp(m2, [864, 1100, 1500], [5.5, 8, 12]))]
        out["woods"] = [v for r in t2 for v in (int(r[0]), int(r[1]), int(round(r[2])))]
        print(len(B), "beyond", len(t2), "woods")
        R = []
        for s in S:
            if s["kind"] in ("S1100",):
                continue
            kd = 0 if s["w"] >= 8 else 1
            w = float(np.clip(s["w"], 3.5, 22 if "Pico" in (s["name"] or "") or "Cloverfield" in (s["name"] or "") else 14))
            i = dp(s["p"], 0.5)
            R.append([kd, round(w, 1)] + [round(float(v), 1) for v in s["p"][i].ravel()])
        out["streets"] = R
        f = OUT / "SantaMonica.json"
        f.write_text(json.dumps(out, separators=(",", ":")))
        print({k: len(json.dumps(v, separators=(",", ":"))) for k, v in out.items()}, len(H) // 9, "houses", len(T) // 4, "trees", sum(pal & keep), "palms")
    for f in sorted(OUT.glob("SantaMonica*")):
        print(f.name, f.stat().st_size)


def grid_around():
    """the scan of 2016: all tiles in one"""
    last = np.full((2200, 2800), -99, np.float32)
    top = last.copy()
    for q in glob.glob(D + "las16/*.npz"):
        d = np.load(q)
        last = np.maximum(last, d["last"])
        top = np.maximum(top, d["top"])
    np.savez_compressed(D + "ring.npz", last=last, top=top)


def step(name):
    if name == "grid":
        for f in sorted(glob.glob(D + "las/*.laz")):
            tile(Path(f).stem)
    elif name == "roofs":
        m, h, s, g, o, known = roofs()
        np.savez_compressed(D + "roofs.npz", m=m, h=h.astype(np.float32), known=known)
    elif name == "houses":
        run()
    elif name == "shade":
        shade()
    elif name == "cover":
        ground_cover()
    elif name == "trees":
        np.save(D + "trees.npy", trees())
    elif name == "streets":
        find_streets()
    elif name == "ring":
        grid_around()
        b, t = ring()
        np.savez(D + "beyond.npz", R=b, t=t)
    elif name == "write":
        write(["relief", "cover", "json"])
    else:
        raise SystemExit("no such step: " + name)


if __name__ == "__main__":
    for s in sys.argv[3:] or ["grid", "roofs", "houses", "shade", "cover", "trees", "streets", "ring", "write"]:
        print(s, flush=True)
        step(s)
