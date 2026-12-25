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
# sixty steps are enough to the eye
light = np.minimum(np.round(light / 5.0) * 5, 255).astype(np.uint8)
# every other cube goes where the game finds nearly the same light beside it
at = dict(zip(keys.tolist(), light.tolist()))
odd = ((keys ^ (keys >> 10) ^ (keys >> 20)) & 1).astype(bool)
keep = np.ones(n, bool)
for i in np.nonzero(odd)[0].tolist():
    k = int(keys[i])
    beside = next((at[q] for d in (1, 1 << 10, 1 << 20) for q in (k + d, k - d) if q in at), None)
    keep[i] = beside is None or abs(beside - at[k]) > 10
keys, light = keys[keep], light[keep]
n = len(keys)
steps = b"".join(bytes([d]) if d < 255 else b"\xff" + struct.pack("<I", d) for d in np.diff(keys, prepend=0).tolist())
out = struct.pack("<II", n, len(steps)) + steps + np.diff(light, prepend=np.uint8(0)).tobytes()
out += bytes(-len(out) % 1024)
f = io.BytesIO()
Image.fromarray(np.frombuffer(out, np.uint8).reshape(-1, 1024)).save(f, "PNG", optimize=True)
open(sys.argv[2] + ".sky", "wb").write(f.getvalue())
ground = np.vstack([gaussian_filter(g.astype(float), 0.8) for g in ground])
Image.fromarray(ground.round().astype(np.uint8)).save(sys.argv[2] + "_light.jpg", quality=60, optimize=True)
print(f"{n} cubes, {len(f.getvalue()) / 1000:.0f} kB")
