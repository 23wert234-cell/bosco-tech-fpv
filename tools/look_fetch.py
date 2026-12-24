#!/usr/bin/env python3
"""Fetches what tools/look_land.py needs for a place in Switzerland from the
open data of swisstopo (relief and surface at 0.5 m, relief at 2 m around it,
pictures from the air) and Copernicus GLO-30 for the mountains.

Usage: python3 -I tools/look_fetch.py <new folder> <E> <N> <near x> <near z>
E, N (LV95) become 0, 0 of the map; near x, near z is the low corner of the
256 m that get the finest ground, both in steps of 64 m. Licences: docs/LOOK.md.
"""
import json
import sys
import urllib.request
from pathlib import Path

OUT = Path(sys.argv[1])
E, N, X, Z = (float(a) for a in sys.argv[2:6])
OUT.mkdir(parents=True, exist_ok=True)
STAC = "https://data.geo.admin.ch/api/stac/v0.9/collections/"


def get(url, to):
    if (OUT / to).exists():
        return
    with urllib.request.urlopen(url, timeout=300) as r, open(OUT / (to + ".part"), "wb") as f:
        while b := r.read(1 << 20):
            f.write(b)
    (OUT / (to + ".part")).rename(OUT / to)
    print(to, (OUT / to).stat().st_size // 1000, "kB", flush=True)


def degrees(e, n):
    a, b = (e - 2600000) / 1e6, (n - 1200000) / 1e6
    lon = 2.6779094 + 4.728982 * a + 0.791484 * a * b + 0.1306 * a * b * b - 0.0436 * a**3
    lat = 16.9023892 + 3.238272 * b - 0.270978 * a * a - 0.002528 * b * b - 0.0447 * a * a * b - 0.0140 * b**3
    return lon * 100 / 36, lat * 100 / 36


def tiles(coll, half, gsd):
    (w, s), (e, n) = degrees(E - half, N - half), degrees(E + half, N + half)
    url, last = f"{STAC}{coll}/items?bbox={w},{s},{e},{n}&limit=100", {}
    while url:
        with urllib.request.urlopen(url, timeout=60) as r:
            j = json.load(r)
        for f in j["features"]:
            _, year, at = f["id"].rsplit("_", 2)
            for k, a in f["assets"].items():
                if k.endswith(f"_{gsd}_2056_5728.tif"):
                    last[at] = max(last.get(at, ("",)), (year, a["href"]))
        url = next((l["href"] for l in j["links"] if l["rel"] == "next"), None)
    for at, (_, href) in last.items():
        e0, n0 = (float(v) * 1000 for v in at.split("-"))
        if e0 < E + half and e0 + 1000 > E - half and n0 < N + half and n0 + 1000 > N - half:
            yield at, href


for coll, half, gsd, name in (("ch.swisstopo.swissalti3d", 514, "0.5", "alti"), ("ch.swisstopo.swissalti3d", 1290, "2", "wide"), ("ch.swisstopo.swisssurface3d-raster", 514, "0.5", "top")):
    for at, href in tiles(coll, half, gsd):
        get(href, f"{name}_{at}.tif")


def air(name, x, z, side, dots):
    box = f"{E + x},{N - z - side},{E + x + side},{N - z}"
    get(f"https://wms.geo.admin.ch/?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=ch.swisstopo.swissimage&CRS=EPSG:2056&BBOX={box}&WIDTH={dots}&HEIGHT={dots}&FORMAT=image/png", name)


air("near.png", X, Z, 256, 2048)
air("land.png", -512, -512, 1024, 2048)
air("around.png", -1280, -1280, 2560, 1536)
lon, lat = degrees(E, N)
for a in range(int(lat - 0.14), int(lat + 0.14) + 1):
    for o in range(int(lon - 0.2), int(lon + 0.2) + 1):
        t = f"Copernicus_DSM_COG_10_N{a:02}_00_E{o:03}_00_DEM"
        get(f"https://copernicus-dem-30m.s3.amazonaws.com/{t}/{t}.tif", f"glo_{a}_{o}.tif")
(OUT / "place.json").write_text(json.dumps({"e": E, "n": N, "x": X, "z": Z}))
