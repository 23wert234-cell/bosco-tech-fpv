#!/usr/bin/env python3
"""More materials and plants for maps of the modern look, from CC0 scans of
Poly Haven (docs/LOOK.md), in the form tools/look_assets.py makes them.

Usage: python3 -I tools/look_more.py <scans of look_scans.py> <repository>/assets/look <what> ...
what: the name of a material in MATS, or alp: the sheet of plants with firs.
Prints the mean brightness of materials (`MEAN` in src/look.rs) and which part
of each card of a sheet is not empty (`LEAF_...` in src/look/parts.rs).
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt, gaussian_filter, maximum_filter

SRC, OUT, WANT = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3:]
# name: scan, dots, how much of the shade in the cracks is kept, grey (to be painted)
MATS = {
    "stone": ("old_stone_wall", 1024, 0.6, False),
    "shingle": ("roof_slates_02", 1024, 0.6, False),
    "tiles": ("clay_roof_tiles_02", 1024, 0.6, False),
    "wood": ("wood_planks_grey", 1024, 0.6, True),
    "plaster": ("white_plaster_rough_01", 512, 0.4, True),
    # deserts: courses of large stones, wind-blown sand, stony ground, walls of mud
    "blocks": ("large_sandstone_blocks_01", 1024, 0.7, True),
    "sand": ("sand_03", 512, 0.4, False),
    "grit": ("gravelly_sand", 1024, 0.6, False),
    "mud": ("sandstone_cracks", 1024, 0.7, True),
}
if SRC.joinpath("mats.json").exists():
    import json
    MATS.update({k: tuple(v) for k, v in json.loads(SRC.joinpath("mats.json").read_text()).items()})


def save(name, a, q, sub):
    im = Image.fromarray(np.clip(a, 0, 255).astype(np.uint8))
    im.save(OUT / f"{name}.jpg", quality=q, subsampling=sub, optimize=True)
    im.resize((im.width // 2, im.height // 2), Image.LANCZOS).save(OUT / "low" / f"{name}.jpg", quality=q, subsampling=sub, optimize=True)


def pic(p, mode="RGB"):
    return np.asarray(Image.open(p).convert(mode), float)


for name in WANT:
    if name not in MATS:
        continue
    src, size, crack, grey = MATS[name]
    d = SRC / "cc0_tex"
    c, n, arm = pic(d / f"{src}_c.jpg"), pic(d / f"{src}_n.jpg"), pic(d / f"{src}_a.jpg")
    c *= 1 - crack + crack * arm[..., :1] / 255
    if grey:
        c = np.repeat(c.mean(-1, keepdims=True), 3, -1)
        c *= 150 / c.mean()
    # no large spots: they would show the repetition
    big = np.stack([gaussian_filter(c[..., k], 90, mode="wrap") for k in range(3)], -1)
    c = c * (c.mean((0, 1)) / np.maximum(big, 1)) ** 0.85
    m = np.dstack([n[..., 0], n[..., 1], arm[..., 1]])
    if name == "plaster":
        # trowel marks one can see from a drone
        m[..., :2] = 127.5 + (m[..., :2] - m[..., :2].mean((0, 1))) * 3.2
    if size != 1024:
        c, m = (np.asarray(Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)).resize((size, size), Image.LANCZOS), float) for a in (c, m))
    if name == "mud":
        # (what `STUCCO` in fs.glsl asks for: spots of all sizes)
        rng = np.random.default_rng(8)
        spots = sum(w * (lambda q: q / q.std())(gaussian_filter(rng.standard_normal((size, size)), s, mode="wrap")) for s, w in ((84, 1.0), (38, 0.7), (16, 0.4), (6, 0.22)))
        m[..., 2] = 153 + 26 * spots / spots.std() + (m[..., 2] - m[..., 2].mean()) * 0.3
    # (roofs are never seen from a hand's breadth)
    q, r = {"tiles": (56, 54), "blocks": (62, 56), "grit": (52, 47), "mud": (50, 46), "sand": (70, 70)}.get(name, (80, 76))
    save(name + "_c", c, q, 2)
    save(name + "_n", m, r, 2)
    if name == "plaster":
        # for the high fronts of a town: only the grain, no spots one could count
        a = c[..., 0]
        far, mid = gaussian_filter(a, 14, mode="wrap"), gaussian_filter(a, 5, mode="wrap")
        grain = a - far
        # trowel marks all run level and look like courses of bricks from afar:
        # every direction gets the same share
        f = np.fft.fft2(grain)
        u, v = np.meshgrid(np.fft.fftfreq(size) * size, np.fft.fftfreq(size) * size)
        ring = np.hypot(u, v).round().astype(int)
        mean = np.sqrt(np.bincount(ring.ravel(), (abs(f) ** 2).ravel()) / np.bincount(ring.ravel()))
        grain = np.fft.ifft2(f / np.maximum(abs(f), 1e-6) * mean[ring]).real
        grain *= 9.0 / grain.std()
        save("stucco_c", np.repeat((a.mean() + grain)[..., None], 3, -1), 72, 2)
        # its relief, and spots of all sizes in the third channel
        high = gaussian_filter(grain, 0.8, mode="wrap")
        dx, dy = (np.roll(high, -1, k) - np.roll(high, 1, k) for k in (1, 0))
        rng = np.random.default_rng(7)
        spots = sum(w * (lambda q: q / q.std())(gaussian_filter(rng.standard_normal((size, size)), s, mode="wrap")) for s, w in ((42, 1.0), (19, 0.7), (8, 0.4), (3, 0.22)))
        save("stucco_n", np.dstack([127.5 - dx * 3.0, 127.5 - dy * 3.0, 153 + 30 * spots / spots.std()]), 68, 2)
    # (for the ground: mean of the squared brightness)
    l = (((c / 255) ** 2) * [0.30, 0.55, 0.15]).sum(-1)
    print(name, "mean", (c.mean((0, 1)) / 255).round(3).tolist(), "squared", round(float(l.mean()), 4), [(OUT / f"{name}_{s}.jpg").stat().st_size // 1000 for s in "cn"], "kB")

if "alp" in WANT or "spruce" in WANT:
    # the renderer and the reader of look_assets.py
    code = Path(__file__).with_name("look_assets.py").read_text()
    head = code[code.index("import ctypes"):code.index("SRC, OUT = ")]
    exec(head + code[code.index("# ---- a small renderer"):code.index("\ncards = []")].replace('a["TEXCOORD_0"]', 'a.get("TEXCOORD_0", a["POSITION"])'))
    first = OUT / ("plants_c.jpg" if "alp" in WANT else "plants_alp_c.jpg")
    old = np.dstack([pic(first), pic(str(first).replace("_c.jpg", "_a.jpg"), "L")])
    cells = [old[i // 4 * 512:i // 4 * 512 + 512, i % 4 * 512:i % 4 * 512 + 512] for i in range(16)]

if "alp" in WANT:
    # one bough of a scanned fir from above, its root at the left
    d = SRC / "cc0_mod" / "fir_tree_01"
    out = []
    for name, p, _, uv, f, img in model("fir_tree_01"):
        if name[12] != "b" or "trunk" in str(img):
            continue
        key = str(img)
        a = pic(d / "twig_alpha.png", "L") if "twig" in key else np.full((1024, 1024), 255.0)
        PICS[key] = np.dstack([pic(img), a]).astype(np.uint8).copy()
        q = p[f] - [6, 0, 0]
        c, s = np.cos(-0.6), np.sin(-0.6)
        q = q @ np.array([[c, 0, -s], [0, 1, 0], [s, 0, c]]).T
        m = q.mean(1)
        i = (m[:, 1] > 5.2) & (m[:, 1] < 6.1) & (m[:, 0] > 0.1) & (abs(m[:, 2]) < 0.75 * (0.35 + 0.65 * np.sin(np.clip(m[:, 0] / 3.0, 0, 1) * 3.1)))
        q = (q[i] - [0, 5.65, 0])[..., [0, 2, 1]] * [1, -1, 1]
        out.append([q, uv[f][i], key])
    far = np.percentile(np.concatenate([p[..., 0].ravel() for p, _, _ in out]), 99.6)
    cells[2] = card([[p - [far / 2, 0, 0], uv, k] for p, uv, k in out], (0, 0), far / 2 * 1.02)

if "alp" in WANT or "spruce" in WANT:
    # spruces as mountains have them: slim, with boughs down to the ground.
    # Put together from that bough, for one tree close by and for whole ones.
    b = cells[2].copy()
    part, n = __import__("scipy.ndimage", fromlist=["label"]).label(b[..., 3] > 90)
    size = np.bincount(part.ravel())
    size[0] = 0
    b[..., 3] = np.where(maximum_filter(part == size.argmax(), 3), b[..., 3], 0)
    cells[2] = b
    PICS["bough"] = np.asarray(Image.fromarray(np.clip(b, 0, 255).astype(np.uint8)).resize((1024, 1024), Image.BICUBIC)).copy()
    r = np.random.default_rng(12)

    def bough(root, a, drop, long, wide, roll, sag):
        """The card as a strip of six that bends down, corners in x y z."""
        d, s = np.array([np.cos(a), 0, np.sin(a)]), np.array([-np.sin(a), 0, np.cos(a)])
        out, uvs = [], []
        for i in range(6):
            q = []
            for t, e in ((i / 6, -1), ((i + 1) / 6, -1), ((i + 1) / 6, 1), (i / 6, 1)):
                y = drop * t * long - sag * long * t * t + 0.12 * long * max(t - 0.75, 0)
                q.append((root + d * t * long + np.array([0, y, 0]) + (s * np.cos(roll) + np.array([0, np.sin(roll), 0])) * e * wide * long, ((t), 0.5 + 0.36 * e)))
            for k in ((0, 1, 2), (0, 2, 3)):
                out.append([q[j][0] for j in k])
                uvs.append([q[j][1] for j in k])
        return out, uvs

    def spruce(slim, gaps):
        p, uv = [], []
        n = 60
        for i in range(n):
            for j in range(6):
                t = np.clip((i + r.uniform(-1.2, 1.2)) / (n - 1), 0, 1)
                y = 0.03 + 0.95 * (1 - (1 - t) ** 1.12)
                reach = slim * ((1 - t) ** 0.80 * min(1.0, 0.62 + t * 4) + 0.03)
                a = r.uniform(0, 6.283)
                l = reach * r.uniform(0.55, 1.22)
                if r.uniform() < gaps:
                    continue
                q, w = bough(np.array([0, y, 0.0]), a, -0.15 + 0.95 * t * t + r.uniform(-0.2, 0.2), l, 0.42, r.uniform(-0.7, 0.7), 0.42 * (1 - t))
                p += q
                uv += w
        return [[np.array(p), np.array(uv), "bough"]]

    # (drawn as if one saw the tree from a little above)
    cells[3] = card([[np.array(p), np.array(u), "bough"] for p, u in [sum_ for sum_ in [bough(np.array([-0.98, 0.22, k * 0.02]), 0, dr, l, 0.40, ro, 0.42) for k, (dr, l, ro) in enumerate([(0.1, 1.9, 1.15), (-0.05, 1.7, 0.8), (0.2, 1.75, 1.3), (0.0, 1.5, -1.0)])]]], (0, 0), 1.0)
    cells[4] = card(spruce(0.215, 0.12), (0, 0), 0.5, True, 0.30)
    cells[5] = card(spruce(0.180, 0.26), (0, 0), 0.5, True, 0.30)
    sheet = np.vstack([np.hstack(cells[r * 4:r * 4 + 4]) for r in range(4)])
    save("plants_alp_c", sheet[..., :3], 80, 2)
    save("plants_alp_a", sheet[..., 3], 72, 0)
    for i, c in enumerate(cells[2:6]):
        y, x = np.nonzero(c[..., 3] > 60)
        print(f"    [{x.min() / 512:.3f}, {(x.max() + 1) / 512:.3f}, {y.min() / 512:.3f}, {(y.max() + 1) / 512:.3f}],")
