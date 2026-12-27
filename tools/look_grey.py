#!/usr/bin/env python3
"""Grey roof tiles for the modern look (docs/LOOK.md), out of the red clay
tiles it has already (assets/look/tiles_c.jpg, Poly Haven, CC0).

Usage: python3 -I tools/look_grey.py <repository>
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter

root = Path(sys.argv[1]) / "assets/look"
a = np.asarray(Image.open(root / "tiles_c.jpg").convert("RGB"), float)
light = a @ [0.45, 0.45, 0.10]
# clay is burnt unevenly, grey tiles less so
soft = gaussian_filter(light, 14.0, mode="wrap")
c = light - 0.55 * (soft - soft.mean())
c = c.mean() + 0.95 * (c - c.mean())
c *= 128 / c.mean()
# lichen: a breath of green and brown where the scan is lighter
warm = np.clip((a[..., 0] - a[..., 2] - 90) / 120, -1, 1)
c = np.dstack([c * (1 + 0.035 * warm), c, c * (1 - 0.045 * warm)])
im = Image.fromarray(np.clip(c, 0, 255).astype(np.uint8))
im.save(root / "slate_c.jpg", quality=78, subsampling=2, optimize=True)
im.resize((512, 512), Image.LANCZOS).save(root / "low/slate_c.jpg", quality=78, subsampling=2, optimize=True)
print("mean", np.clip(c, 0, 255).mean() / 255)
