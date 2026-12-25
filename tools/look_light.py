#!/usr/bin/env python3
"""Packs the light that `cargo test --release bake_quarry -- --ignored` worked
out: how much open sky the corners of everything built see, by place, and the
ground.

    LIGHT=/tmp/light cargo test --release bake_quarry -- --ignored
    python3 -I tools/look_light.py /tmp/light data/places/Quarry_look

<name>.sky is a grey picture of bytes: how many cubes there are (u32), how
long the next part is (u32); the steps from each key (see `key` in
src/look/shade.rs) to the next one, 255 followed by four bytes for a long one;
the light of each cube as the difference from the one before. What is missing has
the light of its neighbour.
<name>_light.jpg has the squares of ground below each other, 1024 dots wide.

With `town` as a third argument: for maps with very many corners. The keys are
sorted by blocks of 16 cubes (`unblock` in src/look/shade.rs), which packs far
better; the first number then has its highest bit set, the second says how many
bytes the long steps take; one byte for each step (254: two more bytes, 255:
four), then those, high byte first, then the light. That is smoothed a little.

Run it again whenever something is built, moved or taken away.
"""
import io
import struct
import sys

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter

raw = np.fromfile(sys.argv[1], np.uint8)
n = struct.unpack("<I", raw[:4])[0]
keys = np.frombuffer(raw[4 : 4 + 4 * n].tobytes(), "<u4").astype(np.int64)
light, ground = raw[4 + 4 * n : 4 + 5 * n], raw[4 + 5 * n :].reshape(-1, 1024, 1024)
BESIDE = [w * d for d in (1, 1 << 10, 1 << 20) for w in (1, -1)]
TOWN = sys.argv[3:] == ["town"]
STEP, FAR = (8.0, 18) if TOWN else (5.0, 10)
if TOWN:
    at = dict(zip(keys.tolist(), light.tolist()))
    same = lambda k, v: [at[k + d] for d in BESIDE if k + d in at and abs(at[k + d] - v) <= 26]
    light = np.array([(2 * v + sum(s)) / (2 + len(s)) for k, v in at.items() for s in [same(k, v)]])
# sixty steps are enough to the eye
light = np.minimum(np.round(light / STEP) * STEP, 255).astype(np.uint8)
# a cube goes where the game finds nearly the same light in the one it looks at
# instead (see `Open::of`): the first of these neighbours that is there
at = dict(zip(keys.tolist(), light.tolist()))
near = {k: [q for q in (k + d for d in BESIDE) if q in at and abs(at[q] - v) <= FAR] for k, v in at.items()}
# those that stand for most others stay first
left, stay = dict.fromkeys(at), set()
piles = [[] for _ in range(8)]
for k, l in near.items():
    piles[len(l) + 1].append(k)
for size in range(7, 0, -1):
    for k in piles[size]:
        n = (k in left) + sum(q in left for q in near[k])
        if n < size:
            if n > 0:
                piles[n].append(k)
            continue
        stay.add(k)
        for q in (k, *near[k]):
            left.pop(q, None)
# and whoever would be shown the wrong one comes back
while True:
    wrong = [k for k, v in at.items() if k not in stay and abs(at[next((k + d for d in BESIDE if k + d in stay), k)] - v) > FAR]
    lost = [k for k in at if k not in stay and not any(k + d in stay for d in BESIDE)]
    if not wrong and not lost:
        break
    stay.update(wrong, lost)
keep = np.fromiter((k in stay for k in at), bool, len(at))
keys, light = keys[keep], light[keep]
n = len(keys)
steps = b"".join(bytes([d]) if d < 255 else b"\xff" + struct.pack("<I", d) for d in np.diff(keys, prepend=0).tolist())
out = struct.pack("<II", n, len(steps)) + steps + np.diff(light, prepend=np.uint8(0)).tobytes()
if TOWN:
    x, z, y, way = keys & 1023, keys >> 10 & 1023, keys >> 20 & 511, keys >> 29
    block = (z >> 4) << 26 | (x >> 4) << 20 | way << 17 | y << 8 | (z & 15) << 4 | x & 15
    order = np.argsort(block)
    short, long = bytearray(), bytearray()
    for d in np.diff(block[order], prepend=0).tolist():
        short.append(d if d < 254 else 254 if d < 65536 else 255)
        long += b"" if d < 254 else struct.pack(">H" if d < 65536 else ">I", d)
    out = struct.pack("<II", n | 1 << 31, len(long)) + short + long + np.diff(light[order], prepend=np.uint8(0)).tobytes()
out += bytes(-len(out) % 1024)
f = io.BytesIO()
Image.fromarray(np.frombuffer(out, np.uint8).reshape(-1, 1024)).save(f, "PNG", optimize=True)
open(sys.argv[2] + ".sky", "wb").write(f.getvalue())
ground = np.vstack([gaussian_filter(g.astype(float), 0.8) for g in ground])
Image.fromarray(ground.round().astype(np.uint8)).save(sys.argv[2] + "_light.jpg", quality=60, optimize=True)
print(f"{n} cubes, {len(f.getvalue()) / 1000:.0f} kB")
