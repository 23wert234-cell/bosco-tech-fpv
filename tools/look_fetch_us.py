#!/usr/bin/env python3
"""The same as tools/look_fetch.py for a place in the USA, out of open data of
the USGS (3DEP ground, NAIP pictures from the air; both public domain) and
Copernicus GLO-30. There is no surface with trees and houses in it.

Usage: python3 -I tools/look_fetch_us.py <new folder> <EPSG of the UTM zone> <E> <N> <near x> <near z>
What it writes tools/look_land.py reads.
"""
import io
import json
import sys
import time
import urllib.request
from pathlib import Path

import numpy as np
import tifffile
from PIL import Image
from pyproj import Transformer

OUT, EPSG = Path(sys.argv[1]), int(sys.argv[2])
E, N, X, Z = (float(a) for a in sys.argv[3:7])
OUT.mkdir(parents=True, exist_ok=True)
DEM = "https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer/exportImage?"
AIR = "https://imagery.nationalmap.gov/arcgis/rest/services/USGSNAIPPlus/ImageServer/exportImage?"


def load(url, good):
    for k in range(6):
        try:
            with urllib.request.urlopen(url, timeout=300) as r:
                b = r.read()
            if good(b):
                return b
            print("again:", b[:120], flush=True)
        except OSError as e:
            print("again:", e, flush=True)
        time.sleep(4 * (k + 1))
    sys.exit("no answer: " + url[:120])


def box(w, s, side, dots):
    return f"bbox={w},{s},{w + side},{s + side}&bboxSR={EPSG}&imageSR={EPSG}&size={dots},{dots}&interpolation=RSP_BilinearInterpolation&f=image"


def heights(name, half, cell):
    n = round(1000 / cell)
    for e in range(int((E - half) // 1000), int((E + half) // 1000) + 1):
        for m in range(int((N - half) // 1000), int((N + half) // 1000) + 1):
            to = f"{name}_{e}-{m}.tif"
            if (OUT / to).exists():
                continue
            a = tifffile.imread(io.BytesIO(load(DEM + box(e * 1000, m * 1000, 1000, n) + "&format=tiff&pixelType=F32", lambda b: b[:2] in (b"II", b"MM"))))
            print(to, float(a.min()), float(a.max()), flush=True)
            tifffile.imwrite(OUT / to, a.astype(np.float32))


heights("alti", 514, 0.5)
heights("wide", 1290, 2.0)
for p in OUT.glob("alti_*.tif"):
    # nothing stands there
    tifffile.imwrite(OUT / p.name.replace("alti", "top"), tifffile.imread(p))


def air(name, x, z, side, dots):
    if not (OUT / name).exists():
        b = load(AIR + box(E + x, N - z - side, side, dots) + "&format=png24&bandIds=0,1,2", lambda b: b[1:4] == b"PNG")
        Image.open(io.BytesIO(b)).convert("RGB").save(OUT / name)
        print(name, len(b) // 1000, "kB", flush=True)


air("near.png", X, Z, 256, 2048)
air("land.png", -512, -512, 1024, 2048)
air("around.png", -1280, -1280, 2560, 1536)
lon, lat = Transformer.from_crs(EPSG, 4326, always_xy=True).transform(E, N)
for a in range(int(np.floor(lat - 0.14)), int(np.floor(lat + 0.14)) + 1):
    for o in range(int(np.floor(lon - 0.2)), int(np.floor(lon + 0.2)) + 1):
        t = f"Copernicus_DSM_COG_10_{'N' if a >= 0 else 'S'}{abs(a):02}_00_{'E' if o >= 0 else 'W'}{abs(o):03}_00_DEM"
        if not (OUT / f"glo_{a}_{o}.tif").exists():
            (OUT / f"glo_{a}_{o}.tif").write_bytes(load(f"https://copernicus-dem-30m.s3.amazonaws.com/{t}/{t}.tif", lambda b: b[:2] in (b"II", b"MM")))
(OUT / "place.json").write_text(json.dumps({"e": E, "n": N, "x": X, "z": Z, "epsg": EPSG}))
