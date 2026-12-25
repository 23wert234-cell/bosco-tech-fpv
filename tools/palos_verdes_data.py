#!/usr/bin/env python3
"""Turn open survey data of the United States into data/places/PalosVerdes*.
Sources and licences: docs/PLACES.md. Everything used is in the public domain.

Usage: python3 -I tools/palos_verdes_data.py <downloads> <repository>/data/places [step...]
Needs what tools/santa_monica_data.py needs, which does the common work. <downloads> holds

  las/*.laz        USGS 3DEP laser scan of 2023, UTM 11N
  las16/*.npz      the scan of 2016 around it: highest and last echo on a grid of 2 m
  dem.npy          3DEP ground, 1 m, 374200,3731300,377450,3734550 (UTM 11N)
  dem_wide.npy     3DEP ground, 5 m, 370000,3727000,382000,3739000
  dem_far.npy      3DEP ground, 52 m, 323380,3680900,427380,3784900
  naip_near.npz    NAIP 2024, four bands: a = dots, o = west, north, metres a dot
  naip_wide.npz    the same, coarser, for the country around
  tiger/roads.zip  Census TIGER/Line roads of Los Angeles County

The steps, in this order if none is named: grid roofs houses trees streets ring write.
x runs east, z south, in metres; heights are above the water of the survey.
"""

import inspect
import json
import os
import pickle
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import (
    binary_closing,
    binary_dilation,
    binary_erosion,
    binary_fill_holes,
    binary_opening,
    distance_transform_edt,
    gaussian_filter,
    label,
    map_coordinates,
)

sys.path.insert(0, str(Path(__file__).resolve().parent))
import santa_monica_data as S

S.C = np.array([375380.0, 3732900.0])
S.AZ = np.radians(90.0)
S.R = np.array([1.0, 0.0])
S.F = np.array([0.0, 1.0])
D, OUT = S.D, S.OUT
HALF = S.HALF
N = S.N
G = S.G


def ground():
    a = np.load(D + "dem.npy")
    g = np.arange(N) * G - HALF - 36 + G / 2
    X, Z = np.meshgrid(g, g)
    e, n = S.en(X, Z)
    return map_coordinates(a, [3734550 - n - 0.5, e - 374200 - 0.5], order=1, mode="nearest").astype(np.float32), X, Z


S.ground = ground
# the clubhouse is made by hand in palos_verdes.rs
S.on_campus = lambda X, Z: (X > -496) & (X < -384) & (Z > -190) & (Z < -58)
S.in_levels = lambda x, z: False


def lines():
    T = S.Transformer.from_crs(4269, 26911, always_xy=True)
    for a, ps in S.shapes(D + "tiger/roads.zip"):
        for p in ps:
            q = np.array(p)
            if q[:, 0].min() > -118.33 or q[:, 0].max() < -118.36 or q[:, 1].min() > 33.745 or q[:, 1].max() < 33.715:
                continue
            e, n = T.transform(q[:, 0], q[:, 1])
            yield a, np.stack(S.xz(e, n), 1)


S.lines = lines
# 0 asphalt 1 path 2 sand 3 rough 4 fairway 5 green 6 scrub 7 dry earth 8 water
# the course: inside this line things may be mown (metres of the plan, x-864)
COURSE = [
    (150, 560),
    (230, 560),
    (300, 680),
    (390, 690),
    (400, 840),
    (470, 850),
    (470, 790),
    (560, 740),
    (610, 680),
    (690, 570),
    (800, 570),
    (950, 590),
    (1190, 645),
    (1420, 740),
    (1485, 800),
    (1470, 900),
    (1400, 880),
    (1290, 850),
    (1340, 960),
    (1420, 1100),
    (1450, 1290),
    (1330, 1290),
    (1180, 1080),
    (1100, 1060),
    (860, 1010),
    (480, 930),
    (420, 880),
    (300, 860),
    (250, 760),
    (140, 660),
]
RANGE = [(160, 390), (230, 335), (560, 440), (480, 560), (380, 580), (280, 560)]


def poly(p, n=1728):
    I = Image.new("L", (n, n))
    ImageDraw.Draw(I).polygon(p, fill=1)
    return np.asarray(I) > 0


def big(m, a):
    l, k = label(m)
    s = np.bincount(l.ravel())
    s[0] = 0
    return (s >= a)[l]


disk = lambda r: np.hypot(*np.mgrid[-r : r + 1, -r : r + 1]) <= r + 0.3


def cover():
    g, X, Z = ground()
    s = slice(72, 72 + 3456)
    im = S.photo(X, Z)[s, s]
    B = lambda a: a.reshape(1728, 2, 1728, 2, *a.shape[2:]).mean((1, 3))
    im = B(im)
    G_ = B(g[s, s])
    h = (np.load(D + "roofs.npz")["h"] if os.path.exists(D + "roofs.npz") else np.zeros((N, N)))[s, s].reshape(1728, 2, 1728, 2).max((1, 3))
    R, Gn, Bl, I = [im[..., k] for k in range(4)]
    L = (R + Gn + Bl) / 3
    nd = (I - R) / (I + R + 1)
    warm = (R - Bl) / (L + 1)
    f = lambda a, q=1.0: gaussian_filter(a, q)
    c = np.full(L.shape, 6, np.uint8)
    inn = poly(COURSE)
    rng = poly(RANGE)
    sea = big(G_ < 0.46, 5000)
    _Lf, nf, wf = f(L), f(nd), f(warm)
    rough_ = np.sqrt(np.maximum(f(L * L, 2) - f(L, 2) ** 2, 0))
    low = h < 1.6
    dry = nf < 0.13
    c[dry & (wf > 0.24)] = 7
    c[dry & (wf <= 0.24) & (L > 150)] = 1
    c[dry & (wf < 0.17) & (L < 150) & (L > 50)] = 0
    # mown grass: even, strongly red-reflecting, short
    m = (inn | rng) & (nf > 0.27) & (rough_ < 11) & low & (I > 195)
    m = binary_opening(m, disk(3))
    m = binary_closing(m, disk(3)) & low
    m = big(m, 250)
    e = f(L, 2.0)
    w2 = f(warm, 2.0)
    c[m] = 3
    fw = m & (e > 68) & (w2 > -0.03)
    fw = big(binary_opening(fw, disk(4)), 500)
    c[fw] = 4
    gr = m & (e > 81) & (w2 > 0.17)
    gr = big(binary_opening(gr, disk(4)), 130)
    c[gr] = 5
    c[rng & m] = np.where(e[rng & m] > 112, 4, 3)
    # bunkers: white, inside the mown land
    b = inn & (L > 160) & (nd < 0.13) & (wf < 0.235) & low
    b = binary_opening(b, disk(1))
    core = binary_opening(b, disk(2))
    l, k = label(b)
    near = binary_dilation(m, disk(10))
    ar = np.bincount(l.ravel(), minlength=k + 1)
    co = np.bincount(l.ravel(), core.ravel(), k + 1)
    to = np.bincount(l.ravel(), near.ravel(), k + 1)
    ok = (ar >= 18) & (co > 0.3 * ar) & (to > 0.3 * ar) & (ar < 4500)
    ok[0] = False
    b = ok[l]
    c[binary_dilation(b, disk(1)) & low] = 2
    gap = binary_closing(m | (c == 2), disk(5)) & (c == 6) & low & (nf > 0.18) & inn
    c[gap] = 3
    # ponds
    p = inn & (I < np.where(L > 70, 95, 45)) & (L < 115) & low
    p = big(binary_closing(binary_opening(p, disk(2)), disk(4)), 350)
    c[p] = 8
    # the beach: from the water up to the foot of the cliff
    y = G_ - 0.4
    beach = (y < 4.5) & (distance_transform_edt(~sea) < 75) & ~sea & (nf < 0.12)
    c[big(beach, 300)] = 2
    return dict(c=c, im=im, g=G_, h=h, sea=sea, m=m, e=e, w=w2)


SEA = 0.4
FAR = 12000.0


# ---- read off the aerial photo by hand, metres on the map ----
# cart paths: roughly, route() finds the middle of them in the photo
CARTS = [
    [
        (-389.0, -49.0),
        (-364.0, -4.0),
        (-314.0, -9.0),
        (-264.0, -1.0),
        (-214.0, 5.0),
        (-164.0, 27.5),
        (-114.0, 47.5),
        (-64.0, 62.5),
        (-24.0, 85.0),
        (-11.5, 110.0),
        (-0.5, 129.0),
        (16.0, 105.0),
        (46.0, 84.0),
        (100.0, 100.0),
    ],
    [(-294.0, -37.5), (-264.0, -35.0), (-214.0, -25.0), (-164.0, -35.0), (-100.0, -27.5)],
    [(-309.0, -107.5), (-264.0, -100.0), (-209.0, -120.0), (-194.0, -147.5), (-154.0, -175.0), (-124.0, -195.0), (-99.0, -245.0), (-72.5, -291.0)],
    [(-289.0, -72.5), (-264.0, -90.0), (-219.0, -105.0), (-174.0, -111.0), (-100.0, -107.5)],
    [(-389.0, -49.0), (-371.5, -25.0), (-344.0, -37.5), (-324.0, -62.5), (-309.0, -85.0), (-315.0, -105.0)],
    [(-466.5, -75.0), (-449.0, -72.5), (-401.5, -47.5), (-389.0, -49.0)],
    [
        (-466.5, -75.0),
        (-494.0, -50.0),
        (-519.0, -20.0),
        (-544.0, -7.5),
        (-559.0, -30.0),
        (-560.0, -75.0),
        (-584.0, -90.0),
        (-601.5, -117.5),
        (-579.0, -152.5),
        (-594.0, -175.0),
        (-614.0, -220.0),
        (-634.0, -255.0),
        (-651.5, -275.0),
    ],
    [(-636.5, -265.0), (-594.0, -245.0), (-566.5, -225.0), (-569.0, -195.0), (-551.5, -177.5), (-529.0, -187.5)],
    [(-466.5, -75.0), (-474.0, -110.0), (-486.5, -130.0), (-506.5, -150.0)],
    [
        (-454.0, -70.0),
        (-431.5, -35.0),
        (-419.0, -20.0),
        (-416.5, 5.0),
        (-439.0, 30.0),
        (-491.5, 5.0),
        (-491.5, -20.0),
        (-469.0, -32.5),
        (-431.5, -35.0),
        (-401.5, -47.5),
    ],
    [(-491.5, 5.0), (-504.0, 32.5), (-544.0, 30.0), (-569.0, 30.0)],
    [(-439.0, 30.0), (-494.0, 47.5), (-534.0, 72.5), (-564.0, 70.0), (-571.5, 50.0), (-554.0, 32.5)],
    [(100.0, 102.5), (120.0, 114.0), (137.5, 105.0), (139.0, 60.0), (122.5, 42.5), (100.0, 27.5), (50.0, 10.0), (0.0, -2.5), (-50.0, -15.0), (-100.0, -27.5)],
    [
        (137.5, 105.0),
        (162.5, 122.5),
        (165.0, 60.0),
        (200.0, 30.0),
        (235.0, 22.5),
        (270.0, 40.0),
        (300.0, 60.0),
        (325.0, 100.0),
        (345.0, 130.0),
        (367.5, 150.0),
        (385.0, 135.0),
        (370.0, 100.0),
        (340.0, 65.0),
        (322.5, 40.0),
        (320.0, 10.0),
        (350.0, -10.0),
        (392.5, 7.5),
        (400.0, 15.0),
        (425.0, 50.0),
        (470.0, 110.0),
        (477.5, 145.0),
        (470.0, 175.0),
        (500.0, 205.0),
        (520.0, 245.0),
        (555.0, 265.0),
        (570.0, 295.0),
        (575.0, 355.0),
        (577.5, 400.0),
        (540.0, 392.5),
        (540.0, 360.0),
        (500.0, 325.0),
        (455.0, 285.0),
        (430.0, 240.0),
        (375.0, 215.0),
        (340.0, 190.0),
        (290.0, 162.5),
        (250.0, 155.0),
        (200.0, 130.0),
        (172.5, 127.5),
        (162.5, 122.5),
    ],
    [
        (-72.5, -290.0),
        (-45.0, -235.0),
        (0.0, -222.5),
        (30.0, -205.0),
        (100.0, -200.0),
        (150.0, -180.0),
        (200.0, -155.0),
        (250.0, -135.0),
        (290.0, -130.0),
        (330.0, -145.0),
        (380.0, -130.0),
        (420.0, -95.0),
        (475.0, -70.0),
        (500.0, -35.0),
        (545.0, -10.0),
        (575.0, 22.5),
        (600.0, 20.0),
        (612.5, -10.0),
        (600.0, -45.0),
        (587.5, -80.0),
        (575.0, -107.5),
        (540.0, -97.5),
        (500.0, -135.0),
        (450.0, -160.0),
        (415.0, -185.0),
        (370.0, -200.0),
        (340.0, -202.5),
        (300.0, -227.5),
        (280.0, -215.0),
        (240.0, -235.0),
        (200.0, -247.5),
        (120.0, -257.5),
        (70.0, -270.0),
        (0.0, -282.5),
        (-50.0, -287.5),
        (-72.5, -290.0),
    ],
    [(280.0, -215.0), (310.0, -180.0), (330.0, -145.0)],
    [
        (-45.0, -235.0),
        (-90.0, -207.5),
        (-96.0, -165.0),
        (-95.0, -157.5),
        (-35.0, -145.0),
        (25.0, -142.5),
        (100.0, -130.0),
        (180.0, -110.0),
        (215.0, -120.0),
        (250.0, -107.5),
        (300.0, -85.0),
        (340.0, -70.0),
        (355.0, -45.0),
        (350.0, -20.0),
        (300.0, 10.0),
        (270.0, 5.0),
        (250.0, -25.0),
        (200.0, -40.0),
        (165.0, -52.5),
        (100.0, -62.5),
        (65.0, -47.5),
        (67.5, -5.0),
        (85.0, 15.0),
        (125.0, 37.5),
        (165.0, 50.0),
    ],
    [(65.0, -47.5), (20.0, -75.0), (-50.0, -100.0), (-100.0, -107.5)],
]
# trodden trails along the cliff
TRAILS = [
    [
        (-494.0, 47.5),
        (-409.0, 47.5),
        (-364.0, 72.5),
        (-314.0, 95.0),
        (-239.0, 112.5),
        (-164.0, 120.0),
        (-114.0, 122.5),
        (-84.0, 150.0),
        (-54.0, 165.0),
        (-19.0, 207.5),
        (26.0, 205.0),
        (51.0, 215.0),
        (100.0, 225.0),
    ],
    [(-341.5, 85.0), (-344.0, 110.0), (-364.0, 117.5), (-399.0, 110.0), (-429.0, 140.0), (-464.0, 140.0), (-494.0, 125.0), (-514.0, 135.0)],
    [(100.0, 225.0), (105.0, 230.0), (150.0, 225.0), (170.0, 232.5), (212.5, 232.5), (250.0, 239.0), (300.0, 235.0)],
    [(175.0, 130.0), (200.0, 160.0), (220.0, 180.0), (214.0, 230.0)],
]
# the drive with its car parks
LOTS = [
    [
        (-515.0, -194.0),
        (-512.0, -208.0),
        (-500.0, -216.0),
        (-480.0, -221.0),
        (-468.0, -220.0),
        (-464.0, -210.0),
        (-460.0, -196.0),
        (-455.0, -184.0),
        (-442.0, -173.0),
        (-426.0, -164.0),
        (-402.0, -154.0),
        (-378.0, -145.0),
        (-367.0, -137.6),
        (-342.0, -139.0),
        (-330.0, -148.0),
        (-314.0, -150.0),
        (-296.0, -154.0),
        (-296.0, -139.0),
        (-314.0, -133.0),
        (-330.0, -131.0),
        (-342.0, -132.0),
        (-361.0, -128.0),
        (-370.0, -126.0),
        (-376.0, -118.0),
        (-386.0, -112.0),
        (-394.0, -113.0),
        (-395.0, -118.0),
        (-398.0, -122.0),
        (-410.0, -128.0),
        (-413.0, -142.0),
        (-426.0, -147.0),
        (-440.0, -154.0),
        (-450.0, -163.0),
        (-460.0, -156.0),
        (-470.0, -150.0),
        (-486.0, -142.0),
        (-500.0, -156.0),
        (-512.0, -178.0),
    ],
    [(-362.0, -124.0), (-354.0, -127.0), (-338.0, -118.0), (-322.0, -118.0), (-330.0, -100.0), (-344.0, -82.0), (-354.0, -76.0), (-381.0, -97.0)],
]
# paved court and terrace (what is under the clubhouse as well)
SLABS = [
    [
        (-453.0, -99.0),
        (-450.0, -84.0),
        (-442.0, -75.6),
        (-406.0, -58.4),
        (-399.0, -63.0),
        (-394.0, -72.0),
        (-383.0, -81.0),
        (-377.0, -92.0),
        (-376.0, -112.0),
        (-385.6, -111.6),
        (-394.0, -112.6),
        (-399.0, -121.0),
        (-410.0, -127.6),
        (-416.0, -132.0),
        (-430.0, -134.0),
        (-450.0, -155.6),
        (-464.0, -151.0),
        (-485.6, -141.6),
        (-477.0, -130.0),
        (-470.0, -121.0),
        (-466.0, -113.0),
        (-453.0, -107.6),
    ],
]
# lawns between them
LAWNS = [
    [(-470.0, -114.0), (-462.0, -115.0), (-453.0, -107.6), (-453.0, -98.0), (-463.0, -92.0), (-468.0, -98.0)],
    [
        (-409.0, -136.0),
        (-405.0, -137.0),
        (-390.0, -135.0),
        (-383.0, -130.0),
        (-383.0, -124.0),
        (-387.0, -120.0),
        (-392.0, -119.0),
        (-397.0, -126.0),
        (-407.0, -129.0),
    ],
    [
        (-499.0, -198.0),
        (-496.0, -196.0),
        (-492.0, -180.0),
        (-482.0, -166.0),
        (-472.0, -159.6),
        (-471.0, -156.8),
        (-483.6, -153.0),
        (-484.4, -155.6),
        (-482.0, -157.6),
        (-489.0, -168.0),
        (-497.0, -182.0),
    ],
    [
        (-484.0, -207.6),
        (-471.0, -209.0),
        (-470.6, -206.0),
        (-475.0, -205.0),
        (-474.0, -193.0),
        (-469.0, -182.0),
        (-457.6, -171.6),
        (-466.0, -164.0),
        (-466.8, -166.4),
        (-464.0, -170.0),
        (-473.0, -181.0),
        (-477.2, -193.0),
        (-477.6, -205.6),
        (-483.6, -205.6),
    ],
    [(-452.0, -67.0), (-450.0, -70.0), (-406.0, -52.0), (-404.0, -46.0), (-410.0, -42.0), (-430.0, -41.0), (-436.0, -46.0), (-444.0, -58.0)],
]
# greens to practise on
PUTTS = [
    [(-390.0, -70.0), (-382.0, -73.0), (-365.0, -66.0), (-364.0, -60.0), (-370.0, -54.0), (-372.0, -41.0), (-378.0, -40.4), (-390.0, -52.0), (-394.6, -60.0)],
]
# grass of the park below the clubhouse
PARK = [
    (-466.5, -72.5),
    (-391.5, -45.0),
    (-384.0, -5.0),
    (-411.5, 25.0),
    (-439.0, 32.5),
    (-494.0, 50.0),
    (-534.0, 72.5),
    (-569.0, 67.5),
    (-571.5, 45.0),
    (-524.0, 25.0),
    (-529.0, -5.0),
    (-494.0, -35.0),
]
# here no bare earth lies about
AROUND = [
    [
        (-519.0, -230.0),
        (-434.0, -235.0),
        (-269.0, -200.0),
        (-199.0, -180.0),
        (-199.0, -110.0),
        (-309.0, -70.0),
        (-369.0, -5.0),
        (-384.0, 30.0),
        (-439.0, 47.5),
        (-534.0, 77.5),
        (-579.0, 75.0),
        (-584.0, 25.0),
        (-544.0, 0.0),
        (-519.0, -50.0),
        (-519.0, -140.0),
    ],
    [(-480.0, -150.0), (-330.0, -150.0), (-172.0, -255.0), (-180.0, -335.0), (-300.0, -335.0), (-480.0, -235.0)],
]


def route(im, line):
    """The way along pale, warm, narrow ground nearest to a rough line."""
    from scipy.sparse import coo_matrix
    from scipy.sparse.csgraph import dijkstra

    L = im[..., :3].mean(-1)
    nd = (im[..., 3] - im[..., 0]) / (im[..., 3] + im[..., 0] + 1)
    cost = 0.12 + np.clip(1 - (L - gaussian_filter(L, 6)) / 28, 0, 1) + np.clip((nd - 0.04) / 0.15, 0, 1)
    out = []
    for a, b in zip(line, line[1:]):
        a, b = np.array(a) + HALF, np.array(b) + HALF
        lo = np.floor(np.minimum(a, b) - 9).astype(int).clip(0, 1727)
        hi = np.ceil(np.maximum(a, b) + 9).astype(int).clip(0, 1727)
        c = cost[lo[1] : hi[1] + 1, lo[0] : hi[0] + 1]
        # not far from the line drawn by hand
        J, I = np.mgrid[lo[1] : hi[1] + 1, lo[0] : hi[0] + 1]
        t = (((I - a[0]) * (b - a)[0] + (J - a[1]) * (b - a)[1]) / ((b - a) ** 2).sum()).clip(0, 1)
        c = c + 0.02 * np.maximum(np.hypot(I - a[0] - t * (b - a)[0], J - a[1] - t * (b - a)[1]) - 3, 0) ** 2
        h, w = c.shape
        n = np.arange(h * w).reshape(h, w)
        A, B, V = [], [], []
        for dj, di in ((0, 1), (1, 0), (1, 1), (1, -1)):
            p = n[: h - dj, max(-di, 0) : w - max(di, 0)].ravel()
            q = p + dj * w + di
            A.append(p)
            B.append(q)
            V.append((c.ravel()[p] + c.ravel()[q]) * np.hypot(dj, di))

        # each end goes to the best spot close to it, so ways meet
        def snap(v):
            r = np.hypot(I - v[0], J - v[1])
            return int(np.where(r < 4, c + 0.06 * r, 1e9).argmin())

        s, e = snap(a), snap(b)
        g = coo_matrix((np.concatenate(V), (np.concatenate(A), np.concatenate(B))), (h * w, h * w)).tocsr()
        _, back = dijkstra(g, directed=False, indices=s, return_predecessors=True)
        way = [e]
        while way[-1] != s:
            way.append(back[way[-1]])
        out += [(lo[0] + k % w + 0.5 - HALF, lo[1] + k // w + 0.5 - HALF) for k in way[::-1]][(1 if out else 0) :]
    q = np.array(out, float)
    ends = q[0].copy(), q[-1].copy()
    q = np.stack([gaussian_filter(q[:, k], 4, mode="nearest") for k in (0, 1)], 1)
    q[0], q[-1] = ends
    return q


def coverage(shapes, width=0.0):
    """How much of each dot lines or outlines cover."""
    I = Image.new("L", (1728 * 4, 1728 * 4))
    d = ImageDraw.Draw(I)
    for q in shapes:
        q = [((x + HALF) * 4, (z + HALF) * 4) for x, z in q]
        if width:
            d.line(q, fill=255, width=round(width * 4), joint="curve")
            r = width * 2
            for x, z in (q[0], q[-1]):
                d.ellipse((x - r, z - r, x + r, z + r), fill=255)
        else:
            d.polygon(q, fill=255)
    return np.asarray(I.resize((1728, 1728), Image.BOX)).astype(np.float32) / 255


def picture(o, streets):
    """The ground: asphalt, paths (both: slabs), sand (half: bare earth), and
    how short the grass is: 102 rough, 140 semi-rough, 175 fairway, 214 the
    collar of a green, 255 green."""
    k = o["c"].copy()
    inside = lambda q: coverage(q) > 0.5
    k[o["sea"]] = 2
    # what is under roofs and crowns: what lies next to it
    hid = (k < 2) & (o["h"] > 1.6)
    i = distance_transform_edt(hid, return_distances=False, return_indices=True)
    k = k[i[0], i[1]]
    sl = np.hypot(*np.gradient(gaussian_filter(o["g"], 2)))
    k[(k == 0) & (sl > 0.35)] = 7
    k[(k == 0) & ~big(k == 0, 500)] = 7
    k[(k == 1) & ~big(k == 1, 25)] = 6
    k[(k == 7) & ~big(k == 7, 40)] = 6
    course = poly(COURSE) | inside(AROUND)
    k[course & np.isin(k, (0, 1, 7))] = 6
    k[inside(AROUND) & (k == 5)] = 3
    k[inside([PARK]) & np.isin(k, (6, 7))] = 3
    k[(coverage(TRAILS, 24) > 0.5) & (k == 1)] = 6
    soft = lambda m, s: gaussian_filter(m.astype(np.float32), s)
    even = lambda m, s: soft(soft(m, s) > 0.5, 0.7)
    beach = (k == 2) & (o["g"] - SEA < 6)
    grass = np.isin(k, (3, 4, 5))
    grass = binary_closing(grass | ((k == 2) & ~beach), disk(6)) & ~beach & ~np.isin(k, (0, 8)) & (sl < 0.6)
    bunker = even((k == 2) & ~beach, 1.0)
    lawn = coverage(LAWNS)
    putt = np.maximum(even(k == 5, 2.0), coverage(PUTTS))
    fair = np.maximum(even(np.isin(k, (4, 5)), 3.0), putt)
    away = lambda m, r: soft(distance_transform_edt(m < 0.5) < r, 0.8)
    a = np.maximum(even(grass, 2.5), np.maximum(lawn, away(putt, 4.0))) * 102
    a = np.maximum(a, np.maximum(away(fair, 3.5), lawn) * 140)
    a = np.maximum(a, fair * 175)
    a = np.maximum(a, away(putt, 1.8) * 214)
    a = np.maximum(a, putt * 255)
    photo = o["im"]
    carts = [route(photo, q) for q in CARTS]
    trails = [route(photo, q) for q in TRAILS]
    path = np.maximum(coverage(carts, 2.7), soft((k == 1) & ~course, 0.7))
    dirt = np.maximum(soft(np.isin(k, (7, 8)), 0.8), coverage(trails, 1.7))
    tar = soft(k == 0, 0.7)
    for s in streets:
        if s["kind"] == "S1400" and s["good"] * 2 > s["k"]:
            tar = np.maximum(tar, coverage([s["p"]], max(s["w"], 6.5)))
    tar = np.maximum(tar, coverage(LOTS)) * (1 - lawn)
    slabs = coverage(SLABS) * (1 - lawn) * (1 - coverage(LOTS))
    path = path * (1 - tar) * (1 - bunker)
    hard = np.maximum(np.maximum(path, tar), slabs)
    sand = np.maximum(np.maximum(bunker, soft(beach | o["sea"], 0.7)) * 255, dirt * 128) * (1 - hard)
    a = a * (1 - hard) * (1 - bunker) * (1 - np.maximum(coverage(trails, 1.7), soft(k == 8, 0.7)))
    px = np.stack([np.maximum(tar, slabs) * 255, np.maximum(path, slabs) * 255, sand, a], -1)
    # in steps, which packs well; the levels of the grass stay as they are
    px = np.minimum((px / 17).round() * 17, 255)
    px[px[..., 3] == 0, 3] = 0
    return px.astype(np.uint8)


def dem_at(x, z):
    e, n = S.en(x, z)
    return map_coordinates(np.load(D + "dem.npy"), [3734550 - n - 0.5, e - 374200 - 0.5], order=1, mode="nearest") - SEA


def wide_at(e, n):
    w = np.load(D + "dem_wide.npy")
    a = map_coordinates(w, [(3739000 - n) / 5 - 0.5, (e - 370000) / 5 - 0.5], order=1, mode="nearest")
    f = np.load(D + "dem_far.npy")
    b = map_coordinates(f, [(3784900 - n) / 52 - 0.5, (e - 323380) / 52 - 0.5], order=1, mode="nearest")
    r = (e < 370100) | (e > 381900) | (n < 3727100) | (n > 3738900)
    return np.where(r, b, a)


def drawn(x, z):
    r = np.hypot(x, z)
    k = np.where(r > 4000, (4000 + (r - 4000) * 6) / np.maximum(r, 1), 1.0)
    return x * k, z * k, 1 / k


def write(parts):
    o = cover()
    c = o["c"]
    streets = pickle.load(open(D + "streets.pkl", "rb"))
    lab, n = label(binary_dilation(c == 8, disk(1)))

    def up(m):
        return binary_dilation(m, disk(1))

    if "relief" in parts:
        fine = np.arange(-HALF - 3, HALF + 3.1, 1.0)
        FX, FZ = np.meshgrid(fine, fine)
        h = dem_at(FX, FZ)
        wet = h < 0.05
        d = distance_transform_edt(wet)
        h = np.where(wet, -np.minimum(d * 0.06, 9.0) - 0.05, h)
        p = np.pad(binary_erosion(c == 8, disk(1)), 3, mode="edge")
        p = p[: h.shape[0], : h.shape[1]] if p.shape[0] >= h.shape[0] else np.pad(p, ((0, h.shape[0] - p.shape[0]),) * 2, mode="edge")
        h = h - 1.3 * gaussian_filter(p.astype(float), 1.0)
        h = gaussian_filter(h, 0.8)[3:-3:3, 3:-3:3]
        S.write_hgt("PalosVerdes.hgt", h, -HALF, -HALF, 3.0, 0.1)
        g = np.arange(-FAR, FAR + 1, 160.0)
        X, Z = np.meshgrid(g, g)
        x, z, k = drawn(X, Z)
        f = wide_at(*S.en(x, z))
        h = np.where(f < 0.6, -25, f - SEA) * np.where(f < 0.6, 1, k)
        S.write_hgt("PalosVerdes_far.hgt", h, -FAR, -FAR, 160.0, 0.5)
        g = (np.arange(1024) + 0.5) / 1024 * 2 * FAR - FAR
        X, Z = np.meshgrid(g, g)
        x, z, k = drawn(X, Z)
        e, n_ = S.en(x, z)
        d = np.load(D + "naip_wide.npz")
        a, q = d["a"], d["o"]
        i, j = (e - q[0]) / q[2] - 0.5, (q[1] - n_) / q[2] - 0.5
        low = [gaussian_filter(a[..., b].astype(np.float32), 5) for b in range(3)]
        s = np.stack([map_coordinates(b, [j, i], order=1, mode="nearest") for b in low], -1)
        has = (i > 6) & (j > 6) & (i < a.shape[1] - 6) & (j < a.shape[0] - 6)
        f = wide_at(e, n_)
        wet = f < 0.6
        L = s.mean(-1, keepdims=True)
        s = L + (s - L) * 1.6
        land = has & ~wet
        town = np.median(s[land], 0)
        hill = np.clip(gaussian_filter((f > 140).astype(np.float32), 3), 0, 1)[..., None]
        fill = town * (1 - hill) + np.array([98, 96, 64]) * hill
        w = np.clip(gaussian_filter(has.astype(np.float32), 5) * 2 - 1, 0, 1)[..., None]
        s = np.where(has[..., None], s, fill) * w + fill * (1 - w)
        s[wet] = (12, 50, 80)
        s[wet] = (14, 52, 82)
        S.Image.fromarray(s.clip(0, 255).astype(np.uint8)).resize((512, 512), Image.BOX).quantize(64, dither=0).save(OUT / "PalosVerdes_far.png", optimize=True)
    if "cover" in parts:
        Image.fromarray(picture(o, streets), "RGBA").save(OUT / "PalosVerdes_ground.png", optimize=True)
    if "json" in parts:
        out = {}
        J = json.load(open(D + "houses.json"))
        P = np.array(J["pitched"], float)
        club = (P[:, 0] > -478) & (P[:, 0] < -388) & (P[:, 1] > -150) & (P[:, 1] < -74)
        P = P[~club]
        P = P[(np.abs(P[:, :2]) + np.hypot(P[:, 2], P[:, 3])[:, None]).max(1) < HALF - 2]
        np.random.seed(5)
        cen, _ = S.kmeans2(P[:, 8:11], 24, minit="++", seed=5)
        cen = cen[np.argsort(cen.sum(1))]
        out["tones"] = [int(v) for v in cen.round().ravel()]
        tone = ((P[:, None, 8:11] - cen[None]) ** 2).sum(-1).argmin(1)
        out["houses"] = [
            v
            for r, t in zip(P, tone)
            for v in (
                round(r[0], 1),
                round(r[1], 1),
                round(r[2], 1),
                round(r[3], 1),
                round(float(r[4]), 2),
                round(r[5] - SEA, 1),
                round(r[6], 1),
                int(r[7]),
                int(t),
            )
        ]
        t = np.load(D + "trees.npy")
        pal = S.is_palm(t)
        g = dem_at(t[:, 0], t[:, 1])
        SL = np.hypot(*np.gradient(gaussian_filter(o["g"], 2)))
        sl = SL[(t[:, 1] + HALF).astype(int).clip(0, 1727), (t[:, 0] + HALF).astype(int).clip(0, 1727)]
        c[(t[:, 1] + HALF).astype(int).clip(0, 1727), (t[:, 0] + HALF).astype(int).clip(0, 1727)]
        links = poly(COURSE)[(t[:, 1] + HALF).astype(int).clip(0, 1727), (t[:, 0] + HALF).astype(int).clip(0, 1727)]
        onclub = (t[:, 0] > -476) & (t[:, 0] < -392) & (t[:, 1] > -140) & (t[:, 1] < -80) & (t[:, 2] > 4)
        keep = (np.abs(t[:, :2]).max(1) < HALF - 6) & (g > 3) & ~onclub & (sl < 0.45) & ((links & (t[:, 2] > 2.6)) | ((t[:, 2] > 4.2) & (t[:, 3] > 1.5)) | pal)
        out["trees"] = [
            v for q in np.nonzero(keep)[0] for v in (round(t[q, 0], 1), round(t[q, 1], 1), round(t[q, 2], 1), round(-t[q, 3] if pal[q] else t[q, 3], 1))
        ]
        # ponds: the outline of what is wet, at the height of its shore
        out["ponds"] = []
        for q in range(1, n + 1):
            m = lab == q
            if m.sum() < 300:
                continue
            m = binary_fill_holes(m)
            l, A = S.loops(m)
            p = l[0][S.dp(l[0], 0.8)][:-1]
            r = binary_dilation(m, disk(2)) & ~m
            y = float(np.percentile(o["g"][r], 12)) - SEA + 0.0
            out["ponds"].append([round(y, 1)] + [round(float(v) - HALF, 1) for a in p for v in a])
            print("pond", m.sum(), y, len(p), (p.mean(0) - HALF).round())
        # a flag where a green is widest
        l, k = label(c == 5)
        d = distance_transform_edt(c == 5)
        pins = []
        for q in range(1, k + 1):
            m = l == q
            if m.sum() < 200:
                continue
            w = np.where(m, d, 0)
            j_, i_ = np.unravel_index(w.argmax(), w.shape)
            pins += [round(i_ - HALF + 0.5, 1), round(j_ - HALF + 0.5, 1)]
        out["pins"] = pins
        R = []
        for s in streets:
            R.append([0 if s["w"] >= 6 else 1, round(float(np.clip(s["w"], 3.5, 12)), 1)] + [round(float(v), 1) for v in s["p"][S.dp(s["p"], 0.5)].ravel()])
        out["streets"] = R
        if Path(D + "beyond.npz").exists():
            q = np.load(D + "beyond.npz")
            B = q["R"]
            B = B[(B[:, 5] < 30) & (B[:, 6:9].sum(1) > 90)]
            tb = ((B[:, None, 6:9] - cen[None]) ** 2).sum(-1).argmin(1)
            out["beyond"] = [
                v
                for r, k in zip(B, tb)
                for v in (int(round(r[0])), int(round(r[1])), round(r[2], 1), round(r[3], 1), round(float(r[4]), 2), round(r[5], 1), int(k))
            ]
            t2 = q["t"]
            m2 = np.abs(t2[:, :2]).max(1)
            t2 = t2[(t2[:, 2] < 30) & (t2[:, 2] > np.interp(m2, [864, 1100, 1500], [5, 8, 12]))]
            out["woods"] = [v for r in t2 for v in (int(r[0]), int(r[1]), int(round(r[2])))]
        else:
            out["beyond"] = []
            out["woods"] = []
        (OUT / "PalosVerdes.json").write_text(json.dumps(out, separators=(",", ":")))
        print(
            {k: len(json.dumps(v, separators=(",", ":"))) for k, v in out.items()},
            len(out["houses"]) // 9,
            "houses",
            len(out["trees"]) // 4,
            "trees",
            len(pins) // 2,
            "pins",
            len(out["beyond"]) // 7,
            "beyond",
        )
    for f in sorted(OUT.glob("PalosVerdes*")):
        print(f.name, f.stat().st_size)


def around():
    s = inspect.getsource(S.ring)
    for a, b in (
        ("* 2 - 3400", "* 2 - 2800"),
        ("* 2 - 2200", "* 2 - 2600"),
        ("(3771000 - n) / 5", "(3739000 - n) / 5"),
        ("(e - 358200) / 5", "(e - 370000) / 5"),
        ("(z_ + 2200) / 2", "(z_ + 2600) / 2"),
        ("(x_ + 3400) / 2", "(x_ + 2800) / 2"),
        ("(out < 2150)", "(out < 2500)"),
    ):
        assert a in s, a
        s = s.replace(a, b)
    exec(s, S.__dict__)
    S.grid_around()
    b, t = S.ring()
    np.savez(D + "beyond.npz", R=b, t=t)


def step(name):
    if name == "grid":
        for f in sorted(Path(D + "las").glob("*.laz")):
            S.tile(f.stem)
    elif name == "roofs":
        m, h, _, _, _, k = S.roofs()
        np.savez_compressed(D + "roofs.npz", m=m, h=h.astype(np.float32), known=k)
    elif name == "houses":
        S.run()
    elif name == "trees":
        np.save(D + "trees.npy", S.trees())
    elif name == "streets":
        S.find_streets()
    elif name == "ring":
        around()
    elif name == "write":
        write(["relief", "cover", "json"])
    else:
        raise SystemExit("no such step: " + name)


if __name__ == "__main__":
    for s in sys.argv[3:] or ["grid", "roofs", "houses", "trees", "streets", "ring", "write"]:
        print(s, flush=True)
        step(s)
