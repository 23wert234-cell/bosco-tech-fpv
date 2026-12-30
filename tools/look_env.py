"""assets/look/env.jpg: what glass, metal and puddles mirror. Four sides of a
box beside each other (+x, +z, -x, -z; from 0.25 below to 0.95 above the
horizon), sharp and below that soft, out of pictures the game took itself:

    BOSCO_WIDX=0 BOSCO_PHOTO=1 BOSCO_CAM="=x,y,z,tx,ty,tz"

look_env.py <out.jpg> <vertical angle in degrees> <tx,ty,tz from the camera> <picture> ...
"""
import sys

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, map_coordinates

W, H = 256, 256
out, wide = sys.argv[1], np.tan(np.radians(float(sys.argv[2])) / 2)
u, v = np.meshgrid((np.arange(W) + 0.5) / W * 2 - 1, 0.95 - (np.arange(H) + 0.5) / H * 1.2)
one = np.ones_like(u)
rays = np.concatenate([np.stack(s, -1) for s in ((one, v, u), (-u, v, one), (-one, v, -u), (u, v, -one))], 1)
sum_, weight = np.zeros((H, 4 * W, 3)), np.full((H, 4 * W, 1), 1e-6)
for look, name in zip(sys.argv[3::2], sys.argv[4::2]):
    im = np.asarray(Image.open(name).convert("RGB")).astype(float)
    im = np.stack([gaussian_filter(im[..., k], 0.8) for k in range(3)], -1)
    h, w = im.shape[:2]
    f = np.array([float(x) for x in look.split(",")])
    f /= np.linalg.norm(f)
    r = np.cross(f, [0, 1, 0])
    r /= np.linalg.norm(r)
    up = np.cross(r, f)
    z = rays @ f
    x, y = rays @ r / np.maximum(z, 1e-3) / wide / (w / h), rays @ up / np.maximum(z, 1e-3) / wide
    # (the lowest rows have the game's help line)
    k = np.clip(np.minimum(1 - abs(x), np.minimum(1 - y, y + 0.92)) * 6, 0, 1) * (z > 0.05)
    at = [(1 - y) / 2 * h - 0.5, (x + 1) / 2 * w - 0.5]
    sum_ += np.stack([map_coordinates(im[..., c], at, order=1, mode="nearest") for c in range(3)], -1) * k[..., None]
    weight += k[..., None]
env = sum_ / weight
soft = np.stack([gaussian_filter(env[..., k], (7, 9), mode=("nearest", "wrap")) for k in range(3)], -1)
Image.fromarray(np.vstack([env, soft]).clip(0, 255).astype(np.uint8)).save(out, quality=84, subsampling=0, optimize=True)
