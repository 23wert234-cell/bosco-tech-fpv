#!/usr/bin/env python3
"""The same as tools/look_fetch.py for a place in France, out of the open data
of IGN (LiDAR HD ground and surface, pictures from the air, houses of BD TOPO;
Licence Ouverte 2.0) and Copernicus GLO-30.

Usage: python3 -I tools/look_fetch_fr.py <new folder> <E> <N> <near x> <near z>
E, N are Lambert 93 (EPSG:2154); what it writes tools/look_land.py reads.
"""
import json
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

import numpy as np
import tifffile
from pyproj import Transformer

OUT = Path(sys.argv[1])
E, N, X, Z = (float(a) for a in sys.argv[2:6])
OUT.mkdir(parents=True, exist_ok=True)
WMS = "https://data.geopf.fr/wms-r/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&STYLES=&CRS=EPSG:2154"
GROUND, SURFACE, COARSE = "IGNF_LIDAR-HD_MNT_ELEVATION.ELEVATIONGRIDCOVERAGE.LAMB93", "IGNF_LIDAR-HD_MNS_ELEVATION.ELEVATIONGRIDCOVERAGE.LAMB93", "ELEVATION.ELEVATIONGRIDCOVERAGE.HIGHRES"


def load(url):
    for k in range(5):
        try:
            with urllib.request.urlopen(url, timeout=300) as r:
                return r.read()
        except OSError as e:
            print("again:", e, flush=True)
            time.sleep(5 * (k + 1))
    sys.exit("no answer: " + url[:120])


def keep(name, data):
    (OUT / name).write_bytes(data)
    print(name, len(data) // 1000, "kB", flush=True)


def heights(layer, name, half, cell):
    n = round(1000 / cell)
    for e in range(int((E - half) // 1000), int((E + half) // 1000) + 1):
        for m in range(int((N - half) // 1000), int((N + half) // 1000) + 1):
            to = f"{name}_{e}-{m}.tif"
            if (OUT / to).exists():
                continue
            b = load(f"{WMS}&LAYERS={layer}&BBOX={e * 1000},{m * 1000},{e * 1000 + 1000},{m * 1000 + 1000}&WIDTH={n}&HEIGHT={n}&FORMAT=image/x-bil;bits=32")
            a = np.frombuffer(b, "<f4").reshape(n, n)
            print(to, float(a.min()), float(a.max()), flush=True)
            tifffile.imwrite(OUT / to, a)


heights(GROUND, "alti", 514, 0.5)
heights(COARSE, "wide", 1290, 2.0)
heights(SURFACE, "top", 514, 0.5)


def air(name, x, z, side, dots):
    if not (OUT / name).exists():
        keep(name, load(f"{WMS}&LAYERS=HR.ORTHOIMAGERY.ORTHOPHOTOS&BBOX={E + x},{N - z - side},{E + x + side},{N - z}&WIDTH={dots}&HEIGHT={dots}&FORMAT=image/png"))


air("near.png", X, Z, 256, 2048)
air("land.png", -512, -512, 1024, 2048)
air("around.png", -1280, -1280, 2560, 1536)
lon, lat = Transformer.from_crs(2154, 4326, always_xy=True).transform(E, N)
for a in range(int(np.floor(lat - 0.14)), int(np.floor(lat + 0.14)) + 1):
    for o in range(int(np.floor(lon - 0.2)), int(np.floor(lon + 0.2)) + 1):
        t = f"Copernicus_DSM_COG_10_{'N' if a >= 0 else 'S'}{abs(a):02}_00_{'E' if o >= 0 else 'W'}{abs(o):03}_00_DEM"
        if not (OUT / f"glo_{a}_{o}.tif").exists():
            keep(f"glo_{a}_{o}.tif", load(f"https://copernicus-dem-30m.s3.amazonaws.com/{t}/{t}.tif"))
for kind in ("batiment", "troncon_de_route", "troncon_de_voie_ferree", "construction_surfacique", "construction_lineaire"):
    if (OUT / f"{kind}.json").exists():
        continue
    all_ = []
    while True:
        q = urllib.parse.urlencode({"SERVICE": "WFS", "VERSION": "2.0.0", "REQUEST": "GetFeature", "TYPENAMES": "BDTOPO_V3:" + kind, "OUTPUTFORMAT": "application/json", "SRSNAME": "EPSG:2154", "COUNT": 1000, "STARTINDEX": len(all_), "BBOX": f"{E - 530},{N - 530},{E + 530},{N + 530},EPSG:2154"})
        f = json.loads(load("https://data.geopf.fr/wfs/ows?" + q))["features"]
        all_ += f
        if len(f) < 1000:
            break
    keep(f"{kind}.json", json.dumps(all_).encode())
(OUT / "place.json").write_text(json.dumps({"e": E, "n": N, "x": X, "z": Z, "epsg": 2154}))
