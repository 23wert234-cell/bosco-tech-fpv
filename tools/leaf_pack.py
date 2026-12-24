#!/usr/bin/env python3
"""Packs scanned twigs for src/light.rs into assets/scan/leaves.jpg.

usage: leaf_pack.py <plants_c.jpg> <plants_a.jpg> <out folder>

The two pictures are colour and outline of 4 x 4 plants (see the credits in
docs/LIGHT.md). The result has four cells of 512 dots: two twigs for crowns, a
bush, and a whole tree from the side. Red is brightness, green the outline,
blue how brown it is.
"""
import sys

import numpy as np
from PIL import Image

N = 512
rng = np.random.default_rng(7)


def twig(c, a, cell, box=None):
    """brightness, outline, brownness of one plant, cut to its leaves"""
    x, y = cell % 4 * N, cell // 4 * N
    d = np.asarray(c.crop((x, y, x + N, y + N)), np.float32) / 255
    m = np.asarray(a.crop((x, y, x + N, y + N)), np.float32) / 255
    if box:
        x0, y0, x1, y1 = [int(v * N) for v in box]
        d, m = d[y0:y1, x0:x1], m[y0:y1, x0:x1]
    lum = d @ np.array([0.25, 0.68, 0.07], np.float32)
    red, blue = (d[..., 1] / np.maximum(d[..., k], 0.02) for k in (0, 2))
    brown = np.clip((1.20 - red) / 0.12, 0, 1) * np.clip((1.75 - blue) / 0.3, 0, 1)
    on = m > 0.5
    lum = np.where(brown > 0.5, lum * 0.55, lum)
    lum = np.clip(0.74 * (lum / lum[on & (brown < 0.4)].mean()) ** 0.8, 0.12, 1.0)
    ys, xs = np.nonzero(on)
    s = np.s_[ys.min():ys.max() + 1, xs.min():xs.max() + 1]
    return Image.fromarray((np.stack([lum, m, brown], -1)[s] * 255).astype(np.uint8))


class Cell:
    def __init__(self):
        self.p = np.zeros((N, N, 3), np.float32)

    def stamp(self, t, x, y, size, turn, light=1.0):
        """twig with its middle at x, y, `size` dots across"""
        k = size / max(t.size)
        t = t.resize((max(int(t.width * k), 2), max(int(t.height * k), 2)), Image.LANCZOS)
        if rng.random() < 0.5:
            t = t.transpose(Image.FLIP_LEFT_RIGHT)
        # (outside there is nothing, but no black that could bleed in)
        q = np.asarray(t, np.float32) / 255
        q[..., 0] *= q[..., 1]
        q[..., 2] *= q[..., 1]
        q = np.asarray(Image.fromarray((q * 255).astype(np.uint8)).rotate(turn, Image.BICUBIC, expand=True), np.float32) / 255
        h, w = q.shape[:2]
        x0, y0 = int(x - w / 2), int(y - h / 2)
        a0, b0, a1, b1 = max(x0, 10), max(y0, 10), min(x0 + w, N - 10), min(y0 + h, N - 10)
        if a1 <= a0 or b1 <= b0:
            return
        q = q[b0 - y0:b1 - y0, a0 - x0:a1 - x0]
        m = q[..., 1:2]
        p = self.p[b0:b1, a0:a1]
        new = np.concatenate([q[..., :1] * light, m, q[..., 2:]], -1)
        p[:] = new + p * (1 - m)

    def line(self, a, b, wa, wb, light=0.5):
        yy, xx = np.mgrid[0:N, 0:N]
        a, b = np.array(a, float), np.array(b, float)
        d = b - a
        t = np.clip(((xx - a[0]) * d[0] + (yy - a[1]) * d[1]) / (d @ d), 0, 1)
        r = np.hypot(xx - a[0] - d[0] * t, yy - a[1] - d[1] * t)
        m = np.clip((wa + (wb - wa) * t) / 2 - r + 0.5, 0, 1)[..., None].astype(np.float32)
        self.p = np.array([light, 1, 1], np.float32) * m + self.p * (1 - m)

    def done(self):
        m = self.p[..., 1]
        out = self.p.copy()
        for k in (0, 2):
            v = self.p[..., k] / np.maximum(m, 1e-3)
            out[..., k] = np.where(m > 0.02, np.clip(v, 0, 1), self.p[..., k].sum() / m.sum())
        return out


def main():
    c, a, out = Image.open(sys.argv[1]).convert("RGB"), Image.open(sys.argv[2]).convert("L"), sys.argv[3]
    oval = twig(c, a, 4, (0.06, 0.18, 0.84, 0.78))
    fine = [twig(c, a, 0, (0.2, 0.15, 0.80, 0.78)), twig(c, a, 1, (0.25, 0.28, 0.85, 0.85)), twig(c, a, 2, (0.12, 0.2, 0.70, 0.75))]
    mid = N / 2

    # a spray of twigs around a point, the inner ones dark
    def spray(kinds, n, size, reach):
        k = Cell()
        for i in range(n):
            t = (i + 0.5) / n
            r, w = reach * t ** 0.5, i * 2.39996
            k.stamp(kinds[i % len(kinds)], mid + r * np.cos(w), mid + r * np.sin(w), size * rng.uniform(0.8, 1.15), rng.uniform(0, 360), 0.55 + 0.45 * t)
        return k.done()

    one = spray([oval], 10, 235, 160)
    two = spray(fine, 11, 190, 175)

    # a bush: full, round on top, lit from above
    k = Cell()
    spots = sorted((rng.uniform(0, 1), rng.uniform(0, 2 * np.pi)) for _ in range(46))
    for r, w in spots:
        x, y = mid + np.cos(w) * r ** 0.5 * 175, 290 + np.sin(w) * r ** 0.5 * 160
        k.stamp([oval, fine[0]][int(rng.random() < 0.35)], x, y, rng.uniform(110, 160), rng.uniform(-60, 60), 0.50 + 0.25 * r + 0.30 * (1 - y / N))
    bush = k.done()

    # a tree from the side, with the lobes of paint_impostor in src/nature.rs
    k = Cell()
    k.line((mid, 504), (mid, 240), 30, 14)
    for s in (-1, 1):
        k.line((mid, 352), (mid + s * 104, 208), 14, 5)
    lobes = [(150, 150, 34), (92, 148, 32), (52, 124, 32), (204, 120, 34), (126, 118, 44), (84, 88, 40), (176, 80, 40), (120, 46, 34), (150, 54, 28)]
    for lx, ly, lr in lobes:
        for r, w in sorted((rng.uniform(0, 1), rng.uniform(0, 2 * np.pi)) for _ in range(16)):
            up = np.sin(w) * r ** 0.5
            k.stamp(fine[int(rng.integers(3))], 2 * (lx + np.cos(w) * r ** 0.5 * lr), 2 * (ly + up * lr * 0.86), rng.uniform(52, 84), rng.uniform(0, 360), 0.72 - 0.25 * up + 0.12 * (1 - ly / 180))
    tree = k.done()

    sheet = np.concatenate([np.concatenate([one, two], 1), np.concatenate([bush, tree], 1)], 0)
    img = Image.fromarray((np.clip(sheet, 0, 1) * 255 + 0.5).astype(np.uint8))
    img.save(f"{out}/leaves.jpg", quality=80, subsampling=0, optimize=True)
    for name, q in (("oval", one), ("fine", two), ("bush", bush), ("tree", tree)):
        on = q[..., 1] > 0.4
        print(name, "covers %.2f, bright %.2f" % (on.mean(), q[..., 0][on].mean()))


main()
