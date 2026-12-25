#!/usr/bin/env python3
"""The brick of the modern look (docs/LOOK.md), from the scan the light has
already: assets/scan/red_brick_03.jpg, Poly Haven, CC0, which holds brightness
and normals. Colour comes from how bright brick and mortar are.

Usage: python3 -I tools/look_brick.py <repository>
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter

root = Path(sys.argv[1])
a = np.asarray(Image.open(root / "assets/scan/red_brick_03.jpg").convert("RGB"), float)
light = a[..., 0]
soft = gaussian_filter(light, 2.0, mode="wrap")
mortar = np.clip((soft - 150) / 60, 0, 1)[..., None]
c = light[..., None] ** 0.85
c = c * ((1 - mortar) * np.array([1.20, 0.92, 0.80]) + mortar * np.array([0.92, 1.0, 1.04]))
# no large spots: they would show the repetition
big = np.stack([gaussian_filter(c[..., k], 90, mode="wrap") for k in range(3)], -1)
c *= (c.mean((0, 1)) / big) ** 0.85
c *= 115 / c.mean()
rough = 215 + 25 * mortar[..., 0]
n = np.dstack([a[..., 1], a[..., 2], rough])
for name, p, q in (("brick_c", c, 80), ("brick_n", n, 76)):
    im = Image.fromarray(np.clip(p, 0, 255).astype(np.uint8))
    out = root / "assets/look"
    im.save(out / f"{name}.jpg", quality=q, subsampling=2, optimize=True)
    im.resize((512, 512), Image.LANCZOS).save(out / "low" / f"{name}.jpg", quality=q, subsampling=2, optimize=True)
print("mean", c.mean() / 255)
