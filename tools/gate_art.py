"""The prints, pads and bags of the gates in one picture: assets/gates.jpg.
Python, Pillow and NumPy; letters and cloth are made here, nothing is loaded.

    python3 tools/gate_art.py assets

The places of the parts stand in src/gates.rs (ATLAS) too.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

W, H, SS = 2048, 1024, 3
NAVY, BLUE, WHITE, ORANGE = (11, 18, 32), (74, 168, 255), (244, 245, 240), (255, 154, 26)
# x, y, width, height
PARTS = {
    "start": (0, 0, 2048, 320), "finish": (0, 328, 1344, 420), "gate": (1352, 328, 696, 316),
    "sleeve": (0, 756, 1344, 190), "pad": (1352, 652, 696, 72), "metal": (1352, 732, 340, 140),
    "bag": (1700, 732, 348, 140), "dark": (1352, 880, 160, 66), "plain": (1520, 880, 160, 66),
}
rng = np.random.default_rng(5)

# Our own letters: strokes on a field of 4 x 6
GLYPHS = {
    "A": [[(0, 6), (0, 1), (1, 0), (3, 0), (4, 1), (4, 6)], [(0, 3.6), (4, 3.6)]],
    "B": [[(0, 3), (0, 0), (3.1, 0), (4, .8), (4, 2.2), (3.1, 3), (0, 3), (0, 6), (3.1, 6), (4, 5.2), (4, 3.8), (3.1, 3)]],
    "C": [[(4, 1.3), (4, 1), (3, 0), (1, 0), (0, 1), (0, 5), (1, 6), (3, 6), (4, 5), (4, 4.7)]],
    "E": [[(4, 0), (0, 0), (0, 6), (4, 6)], [(0, 3), (3.4, 3)]],
    "F": [[(4, 0), (0, 0), (0, 6.6)], [(0, 3), (3.4, 3)]],
    "H": [[(0, -.6), (0, 6.6)], [(4, -.6), (4, 6.6)], [(0, 3), (4, 3)]],
    "I": [[(0, -.6), (0, 6.6)]],
    "N": [[(0, 6.6), (0, 0), (4, 6), (4, -.6)]],
    "O": [[(2, 0), (1, 0), (0, 1), (0, 5), (1, 6), (3, 6), (4, 5), (4, 1), (3, 0), (2, 0)]],
    "P": [[(0, 6.6), (0, 0), (3, 0), (4, .9), (4, 2.5), (3, 3.4), (0, 3.4)]],
    "R": [[(0, 6.6), (0, 0), (3, 0), (4, .9), (4, 2.3), (3, 3.2), (0, 3.2)], [(2.1, 3.2), (4, 5.6), (4, 6.6)]],
    "S": [[(4, 1.2), (4, .9), (3.1, 0), (.9, 0), (0, .9), (0, 2.1), (.9, 3), (3.1, 3), (4, 3.9), (4, 5.1), (3.1, 6), (.9, 6), (0, 5.1), (0, 4.8)]],
    "T": [[(-.5, 0), (4.5, 0)], [(2, 0), (2, 6.6)]],
    "V": [[(0, -.6), (0, 3.6), (2, 6.2), (4, 3.6), (4, -.6)]],
}


def width(word, u):
    return sum((3.2 if c == " " else 1.9 if c == "I" else 6.1) * u for c in word) - 1.9 * u


def write(img, word, cx, cy, high, col, lean=.16):
    """`word` in the middle of cx, cy, `high` dots from top to foot"""
    u = high * SS / 7.3
    x, y = cx * SS - width(word, u) / 2, cy * SS - 3 * u
    d, w = ImageDraw.Draw(img), 1.3 * u
    for c in word:
        for line in GLYPHS.get(c, []):
            p = [(x + a * u + lean * (3 - b) * u, y + b * u) for a, b in line]
            d.line(p, fill=col, width=round(w), joint="curve")
        x += (3.2 if c == " " else 1.9 if c == "I" else 6.1) * u


def chevron(d, x, y, w, h, col, left=False):
    t = .5 * w
    p = [(0, 0), (t, 0), (w, h / 2), (t, h), (0, h), (w - t, h / 2)]
    d.polygon([((x + (w - a if left else a)) * SS, (y + b) * SS) for a, b in p], fill=col)


def sheet(part, col):
    _, _, w, h = PARTS[part]
    i = Image.new("RGB", (w * SS, h * SS), col)
    return i, ImageDraw.Draw(i), w, h


def smooth(w, h, step, seed=None):
    a = np.random.default_rng(seed) if seed is not None else rng
    g = a.random((h // step + 3, w // step + 3)).astype(np.float32)
    return np.asarray(Image.fromarray(g, "F").resize((w, h), Image.BICUBIC))


def cloth(img, w, h, panel, hem=10, eyelets=128, dirt=.35):
    """stretched and sewn: creases from every eyelet, seams, hems, dust"""
    a = np.asarray(img.resize((w, h), Image.LANCZOS)).astype(np.float32)
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    k = np.ones((h, w), np.float32)
    k += .07 * (smooth(w, h, 90) - .5) + .05 * (smooth(w, h, 24) - .5)
    # creases fan out of the eyelets and die in the middle
    points = [(px, py) for px in np.arange(eyelets / 2, w, eyelets) for py in (hem * 1.3, h - hem * 1.3)]
    for px, py in points:
        dx, dy = x - px, np.abs(y - py)
        r = np.hypot(dx, dy)
        k += .075 * np.sin(np.arctan2(dx, dy + 3) * 7 + px) * np.exp(-r / (h * .22)) * np.clip(r / 16, 0, 1)
    # long soft folds where it hangs between them
    k += .04 * np.sin(x / 37 + 2.5 * smooth(w, h, 160)) * np.clip(np.abs(y / h - .5) * 2, .2, 1)
    for s in range(panel, w - 20, panel):
        d = np.abs(x - s)
        k -= .20 * np.exp(-(d / 1.3) ** 2)
        k += .07 * np.exp(-((x - s - 4) / 2.5) ** 2)
        for o in (-6, 6):
            k -= .16 * ((np.abs(x - s - o) < .9) & (y.astype(int) % 9 < 6))
    for d in (y, h - 1 - y, x, w - 1 - x):
        k -= .16 * np.exp(-((d - hem * 2) / 1.2) ** 2)
        k -= .12 * ((np.abs(d - hem * 2 + 5) < .9) & ((x + y).astype(int) % 9 < 6))
        k -= .22 * np.exp(-d / 2.2)
    a *= k[..., None]
    # dust rises from below, rain has drawn it down in streaks
    m = np.clip((y / h - .55) * 1.6, 0, 1) * smooth(w, h, 40) + .5 * np.clip(smooth(w, h, 70) - .72, 0, 1)
    m += .5 * np.clip(smooth(w, 8, 9)[3][None, :] - .62, 0, 1) * np.clip(y / h, .2, 1)
    m = np.clip(m * dirt, 0, .4)[..., None]
    a = a * (1 - m) + np.array((112, 101, 84), np.float32) * m
    for px, py in points:
        r = np.hypot(x - px, y - py)
        ring = (r < 8.5) & (r > 3.8)
        a[ring] = (150 + 70 * np.clip((px - x + py - y) / 9, -1, 1))[ring][:, None]
        a[r <= 3.8] = (16, 17, 20)
        a *= (1 - .3 * np.exp(-((r - 10) / 1.6) ** 2) * (r > 8.5))[..., None]
    return a


out = np.full((H, W, 3), 60, np.float32)


def put(part, a):
    """with its rim once more around it, for the smaller pictures"""
    x, y, w, h = PARTS[part]
    a = np.pad(a, ((4, 4), (4, 4), (0, 0)), "edge")
    ys, xs = slice(max(y - 4, 0), min(y + h + 4, H)), slice(max(x - 4, 0), min(x + w + 4, W))
    out[ys, xs] = a[ys.start - y + 4:ys.stop - y + 4, xs.start - x + 4:xs.stop - x + 4]


def edges(d, w, h, t=20):
    for y in (0, h - t):
        d.rectangle((0, y * SS, w * SS, (y + t) * SS), fill=BLUE)


i, d, w, h = sheet("start", NAVY)
edges(d, w, h, 24)
for n in range(3):
    for left in (False, True):
        x = 34 + n * 96
        chevron(d, w - x - 104 if left else x, 52, 104, h - 104, WHITE if n % 2 else ORANGE, left)
write(i, "START", w / 2, h / 2, 178, WHITE)
for side in (-1, 1):
    write(i, "BOSCO", w / 2 + side * 536, h / 2 - 40, 54, ORANGE)
    write(i, "TECH FPV", w / 2 + side * 536, h / 2 + 42, 40, WHITE)
put("start", cloth(i, w, h, 512))

i, d, w, h = sheet("finish", NAVY)
edges(d, w, h, 18)
n, c = 24, w / 24
for row in (0, 1):
    for col in range(n):
        for y in (22 + row * c, h - 22 - c - row * c):
            odd = (col + row + (y > h / 2)) % 2
            d.rectangle((col * c * SS, y * SS, (col + 1) * c * SS, (y + c) * SS), fill=WHITE if odd else (16, 17, 20))
write(i, "FINISH", w / 2, h / 2, 118, WHITE)
for left in (False, True):
    for n in (0, 1):
        x = 40 + n * 74
        chevron(d, w - x - 82 if left else x, h / 2 - 62, 82, 124, WHITE if n else ORANGE, left)
put("finish", cloth(i, w, h, 448, eyelets=112))

i, d, w, h = sheet("gate", NAVY)
edges(d, w, h, 18)
for n in range(3):
    for left in (False, True):
        x = 26 + n * 98
        chevron(d, w - x - 118 if left else x, 44, 118, h - 88, WHITE if n % 2 else ORANGE, left)
put("gate", cloth(i, w, h, 348, eyelets=87))

i, d, w, h = sheet("sleeve", BLUE)
d.rectangle((0, 0, 190 * SS, h * SS), fill=ORANGE)
d.polygon([(a * SS, b * SS) for a, b in ((190, 0), (270, h / 2), (190, h))], fill=ORANGE)
d.rectangle(((w - 60) * SS, 0, w * SS, h * SS), fill=NAVY)
write(i, "BOSCO TECH FPV", w / 2 + 84, h / 2, 86, WHITE)
put("sleeve", cloth(i, w, h, 672, hem=7, eyelets=168))

# the pads round the bars: slanting bands, twice along the part
i, d, w, h = sheet("pad", WHITE)
for n in range(-1, 3):
    x = n * w / 2
    for a, b, col in ((0, .40, (26, 128, 255)), (.56, .86, (255, 140, 0))):
        d.polygon([((x + a * w / 2 + s) * SS, y * SS) for s, y in ((0, 0), (h, h))] + [((x + b * w / 2 + s) * SS, y * SS) for s, y in ((h, h), (0, 0))], fill=col)
a = np.asarray(i.resize((w, h), Image.LANCZOS)).astype(np.float32)
y, x = np.mgrid[0:h, 0:w].astype(np.float32)
k = 1 + .10 * (smooth(w, h, 30) - .5) - .25 * np.exp(-((y - h + 6) / 1.5) ** 2) - .2 * np.exp(-(np.minimum(x, w - x) / 2) ** 2)
m = np.clip(smooth(w, h, 20) - .6, 0, 1)[..., None] * .5
put("pad", a * k[..., None] * (1 - m) + np.array((112, 101, 84)) * m)

w, h = PARTS["metal"][2:]
a = 176 + 26 * (smooth(w, h, 46) - .5) + 20 * (np.repeat(rng.random((h, 1)), w, 1) - .5) + 8 * (rng.random((h, w)) - .5)
a -= 46 * np.clip(smooth(w, h, 14) - .78, 0, 1) * 3
put("metal", np.stack([a * .985, a, a * 1.02], -1))

w, h = PARTS["bag"][2:]
y, x = np.mgrid[0:h, 0:w].astype(np.float32)
k = 1 + .07 * (((x.astype(int) % 4) < 2).astype(np.float32) - .5) + .07 * (((y.astype(int) % 4) < 2).astype(np.float32) - .5)
k += .12 * (smooth(w, h, 26) - .5) - .25 * np.exp(-((y - h / 2) / 2) ** 2) - .3 * np.clip(smooth(w, h, 50) - .5, 0, 1)
put("bag", np.array((196, 120, 44), np.float32) * k[..., None])

for part, c in (("dark", 34), ("plain", 250)):
    w, h = PARTS[part][2:]
    put(part, np.repeat((c + c * .12 * (smooth(w, h, 12) - .5))[..., None], 3, -1) if part == "dark" else np.full((h, w, 3), c, np.float32))

to = Path(sys.argv[1]) / "gates.jpg"
Image.fromarray(np.clip(out, 0, 255).astype(np.uint8)).save(to, quality=88, optimize=True, subsampling=0)
print(to, to.stat().st_size)
