#!/usr/bin/env python3
"""Fetch the open survey data that tools/santa_monica_data.py and
tools/palos_verdes_data.py turn into maps. All of it is in the public domain;
sources and credits: docs/PLACES.md.

Usage: python3 -I tools/usa_fetch.py <downloads> <SantaMonica|PalosVerdes> [part...] [--tiles name,name]

One folder of downloads for each map. Needs what the converters need. What is
already there is kept, so a run that broke off can be started again. The parts,
all of them if none is named:

  las      laser scan of 2023, USGS 3DEP (Santa Monica 660 MB, Palos Verdes 300 MB)
  around   laser scan of 2016 for the country around: every tile is brought to a
           grid of 2 m as it comes, the raw one is deleted
  ground   USGS 3DEP elevation service: 1 m, 5 m and coarse
  photo    NAIP 2024, four bands: windows out of the mirror at the Planetary
           Computer (Microsoft), as the USGS has no direct download of parts
  streets  Census TIGER/Line 2025, roads of Los Angeles County

--tiles fetches only these tiles of "las" and "around". The scans and the roads
are checked against the sums of the files the maps were made from. The elevation
service always shows its newest state: a later survey changes the relief.
"""

import hashlib
import io
import json
import sys
import time
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import laspy
import numpy as np
import tifffile
from pyproj import Transformer

sys.path.insert(0, str(Path(__file__).resolve().parent))

LPC = "https://rockyweb.usgs.gov/vdelivery/Datasets/Staged/Elevation/LPC/Projects/"
LAS23 = LPC + "CA_LosAngeles_B23/CA_LosAngeles_1_B23/LAZ/USGS_LPC_CA_LosAngeles_B23_11SLT"
LAS16 = LPC + "USGS_LPC_CA_LosAngeles_2016_LAS_2018/laz/"
DEM = "https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer/exportImage?"
NAIP = "https://naipeuwest.blob.core.windows.net/naip/v002/ca/2024/ca_060cm_2024/"
TOKEN = "https://planetarycomputer.microsoft.com/api/sas/v1/token/naip"
ROADS = "https://www2.census.gov/geo/tiger/TIGER2025/ROADS/tl_2025_06037_roads.zip"
ROADS_SUM = "242425987631ce0edb0a41d447e73e6dca31432a9168f322fb55c1d00cf34871"

# las: file name, name at the USGS, SHA-256; kilometre squares in UTM 11N
# around: mile and quarter, in California zone 5 (feet)
# ground: file, west, south, tiles across, tiles up, metres and dots a tile
# photo: file, level of the pyramid, west, south, east, north
MAPS = {
    "SantaMonica": {
        "las": [
            ("3630-3764", "036300376400", "0b3a5d3dde164c11ab75e2583c7f79ef1d115eed117980248c8ad6330272aea0"),
            ("3630-3765", "036300376500", "0ea60da330ad8ff9c4b6c24f88cf3f0af12ad3799c3ccde7f0b375d4066d0f84"),
            ("3640-3763", "036400376300", "f374eabfed2c6c7c3cfc83b71a24f83ae079f38f558366f22679666fec9e9566"),
            ("3640-3764", "036400376400", "6cf66e76d0504a77d45e853ca7826c15dabb8c1171681629ed61fee5aa071afc"),
            ("3640-3765", "036400376500", "da23d508aca374bdf66862ba816e0159e02ea2d3ff670f11ab31f785b5534241"),
            ("3640-3766", "036400376600", "60737d1abaca0aa0e18f754fa5018f115985cc0cc72a64fca72aecf878095c0b"),
            ("3650-3764", "036500376400", "1f05636385ff62e3a6c085f83cbe01e906e451d6fa3f0d8cb0762e91096c89de"),
            ("3650-3765", "036500376500", "ca03004913b8fb6c171726f630b3a5045811e4ec98680d8c8e9a83d1b9fbafc6"),
        ],
        "around": """6403_1826c 6403_1826d 6408_1820b 6408_1820c 6408_1820d 6408_1826a 6408_1826b
            6408_1826c 6408_1826d 6408_1831a 6408_1831d 6413_1815b 6413_1815c 6413_1820a 6413_1820b
            6413_1820c 6413_1820d 6413_1826a 6413_1826b 6413_1826c 6413_1826d 6413_1831a 6413_1831b
            6413_1831c 6413_1831d 6413_1836d 6418_1815b 6418_1820a 6418_1820b 6418_1820c 6418_1820d
            6418_1826a 6418_1826b 6418_1826c 6418_1826d 6418_1831a 6418_1831b 6418_1831c 6418_1831d
            6418_1836a 6418_1836d 6424_1820b 6424_1820c 6424_1826a 6424_1826b 6424_1826c 6424_1826d
            6424_1831a""".split(),
        "frame": (-3400, 2200, -2200, 2200),
        "ground": [
            ("dem.npy", 363000, 3763700, 4, 4, 650, 650),
            ("dem_wide.npy", 358200, 3759000, 3, 3, 4000, 800),
            ("dem_far.tif", 349180, 3750000, 1, 1, 30000, 1500),
        ],
        "sheet": "34118/m_3411861_sw_11_060_20240506.tif",
        "photo": [
            ("naip_near.npz", 0, 363000, 3763700, 365600, 3766300),
            ("naip_wide.npz", 2, 357000, 3758000, 370500, 3772000),
        ],
    },
    "PalosVerdes": {
        "las": [
            (n, n, s)
            for n, s in (
                ("037400373200", "5c29f3db4921e3da097b165261caacc30df1586c2661acf34481936f7a16a82d"),
                ("037400373300", "7a1d36d6cadf79bbe4762ff016a5fdcd90c7c17ee608390ac9acc72205b93e9e"),
                ("037500373200", "bb3a746cc55d7acd40805d6f05d516bde1d2ece00590bcea5b72a3bd68261e0b"),
                ("037500373300", "dd6d9e5c199422a75be7075dc1c2e1fa6083a8ee5e83a0a562b25452bced0307"),
                ("037600373200", "1c2dd82d213951ad66cec7b81fd93630e650c012cde62ac51d6a8d21862be1b5"),
                ("037600373300", "3c71fd69e2826ac7d2b6b0542ceb9cd27869446304c1983bde10333a7c98ae98"),
            )
        ],
        "around": """6445_1725a 6445_1725b 6445_1725c 6445_1725d 6445_1731a 6445_1731d 6450_1720b
            6450_1720c 6450_1720d 6450_1725a 6450_1725b 6450_1725c 6450_1725d 6450_1731a 6450_1731d
            6455_1715c 6455_1720a 6455_1720c 6455_1720d 6455_1725a 6455_1725b 6455_1725c 6455_1725d
            6455_1731a 6455_1731d 6461_1715b 6461_1715c 6461_1720a 6461_1720b 6461_1720c 6461_1720d
            6461_1725a 6461_1725b 6461_1725c 6461_1725d 6461_1731a 6461_1731d""".split(),
        "frame": (-2800, 2800, -2600, 1800),
        "ground": [
            ("dem.npy", 374200, 3731300, 5, 5, 650, 650),
            ("dem_wide.npy", 370000, 3727000, 3, 3, 4000, 800),
            ("dem_far.npy", 323380, 3680900, 2, 2, 52000, 1000),
        ],
        "sheet": "33118/m_3311822_nw_11_060_20240506.tif",
        "photo": [
            ("naip_near.npz", 0, 374200, 3731300, 377600, 3734300),
            ("naip_wide.npz", 2, 371600, 3728500, 380500, 3737000),
        ],
    },
}


def load(url, first=None, last=None):
    """the answer to a request, tried again while the servers are busy"""
    head = {} if first is None else {"Range": f"bytes={first}-{last}"}
    for t in range(8):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=head), timeout=90) as r:
                return r.read(), r.headers
        except OSError as e:
            why = e
            time.sleep(3 + 3 * t)
    raise SystemExit(f"gave up: {url.split('?')[0]}: {why}")


def save(url, to, want=None):
    """a whole file by way of a .part, which a later try goes on with"""
    part = to.with_name(to.name + ".part")
    why, idle = "broke off", 0
    while idle < 6:
        have = part.stat().st_size if part.exists() else 0
        try:
            ask = urllib.request.Request(url, headers={"Range": f"bytes={have}-"} if have else {})
            with urllib.request.urlopen(ask, timeout=90) as r:
                more = r.status == 206
                size = int(r.headers["Content-Length"]) + (have if more else 0)
                with open(part, "ab" if more else "wb") as f:
                    while b := r.read(1 << 16):
                        f.write(b)
        except OSError as e:
            # 416: nothing is missing any more
            if getattr(e, "code", 0) == 416:
                break
            why = e
        else:
            if part.stat().st_size == size:
                break
        idle = 0 if part.exists() and part.stat().st_size > have else idle + 1
        time.sleep(3 + 3 * idle)
    else:
        raise SystemExit(f"gave up: {url}: {why}")
    if want:
        with open(part, "rb") as f:
            got = hashlib.file_digest(f, "sha256").hexdigest()
        if got != want:
            print(f"NOTE: {to.name} is not the file the map was made from (SHA-256 {got})", flush=True)
    part.rename(to)


def scan(job):
    to, url, want = job
    if not to.exists():
        save(url, to, want)
    print(to.name, flush=True)


def around(job):
    """a tile of 2016: highest and last echo and houses, on 2 m"""
    to, url, (x0, x1, z0, z1), xz = job
    if to.exists():
        return
    raw = to.with_suffix(".laz")
    save(url, raw)
    l = laspy.read(raw)
    crs = l.header.parse_crs()
    tr = Transformer.from_crs(crs.sub_crs_list[0] if crs.is_compound else crs, 26911, always_xy=True)
    x, z = xz(*tr.transform(np.asarray(l.x), np.asarray(l.y)))
    y = np.asarray(l.z) * 0.3048006096
    c = np.asarray(l.classification)
    w, h = (x1 - x0) // 2, (z1 - z0) // 2
    i, j = ((x - x0) / 2).astype(int), ((z - z0) / 2).astype(int)
    k = (i >= 0) & (j >= 0) & (i < w) & (j < h) & ~np.isin(c, (7, 18))
    i, j, y, c = i[k], j[k], y[k].astype(np.float32), c[k]
    m = (np.asarray(l.return_number) == np.asarray(l.number_of_returns))[k]
    q = j * w + i
    last = np.full(w * h, -99, np.float32)
    np.maximum.at(last, q[m], y[m])
    top = np.full(w * h, -99, np.float32)
    np.maximum.at(top, q, y)
    bld = np.bincount(q[c == 6], minlength=w * h).astype(np.uint8)
    part = to.with_name(to.stem + ".part.npz")
    np.savez_compressed(part, last=last.reshape(h, w), top=top.reshape(h, w), bld=bld.reshape(h, w))
    part.rename(to)
    raw.unlink()
    print(to.name, len(q), flush=True)


def ground(to, west, south, across, up, step, dots):
    def one(i, j):
        w, s = west + i * step, south + j * step
        q = dict(
            bbox=f"{w},{s},{w + step},{s + step}",
            bboxSR=26911,
            imageSR=26911,
            size=f"{dots},{dots}",
            format="tiff",
            f="image",
            interpolation="RSP_BilinearInterpolation",
            pixelType="F32",
        )
        for t in range(12):
            b = load(DEM + urllib.parse.urlencode(q))[0]
            # a busy server answers with a page that says so
            if b[:2] in (b"II", b"MM"):
                return b, tifffile.imread(io.BytesIO(b))
            time.sleep(4)
        raise SystemExit(f"gave up: {to.name}, tile {i} {j}")

    if to.suffix == ".tif":
        b, a = one(0, 0)
        to.write_bytes(b)
    else:
        a = np.vstack([np.hstack([one(i, j)[1] for i in range(across)]) for j in reversed(range(up))])
        if to.name == "dem_far.npy":
            a = np.where((a < -20) | (a > 5000), 0, a)
        np.save(to, a.astype(np.float32))
    print(to.name, a.shape, f"{a.min():.1f}..{a.max():.1f} m", flush=True)


class Web(io.RawIOBase):
    """a file on a server, read in pieces of 1 MiB as they are needed"""

    B = 1 << 20

    def __init__(self, url):
        self.url, self.p, self.got = url, 0, {}
        self.n = int(load(url, 0, 0)[1]["Content-Range"].split("/")[1])

    def readable(self):
        return True

    def seekable(self):
        return True

    def tell(self):
        return self.p

    def seek(self, o, whence=0):
        self.p = o + (0, self.p, self.n)[whence]
        return self.p

    def readinto(self, b):
        n = min(len(b), max(self.n - self.p, 0))
        at = 0
        while at < n:
            k, o = divmod(self.p, self.B)
            if k not in self.got:
                self.got[k] = load(self.url, k * self.B, min((k + 1) * self.B, self.n) - 1)[0]
            d = self.got[k][o : o + n - at]
            b[at : at + len(d)] = d
            at += len(d)
            self.p += len(d)
        return n


def photo(f, to, level, west, south, east, north):
    f.seek(0)
    pages = tifffile.TiffFile(f).pages
    left, top = pages[0].tags["ModelTiepointTag"].value[3:5]
    pg = [p for p in pages if p.is_tiled][level]
    m = pages[0].tags["ModelPixelScaleTag"].value[0] * (pages[0].imagewidth / pg.imagewidth)
    i0, i1 = int((west - left) / m), int((east - left) / m)
    j0, j1 = int((top - north) / m), int((top - south) / m)
    tw, th = pg.tilewidth, pg.tilelength
    out = np.zeros((j1 - j0, i1 - i0, 4), np.uint8)
    for b in range(max(j0, 0) // th, (min(j1, pg.imagelength) - 1) // th + 1):
        for a in range(max(i0, 0) // tw, (min(i1, pg.imagewidth) - 1) // tw + 1):
            q = b * -(-pg.imagewidth // tw) + a
            f.seek(pg.dataoffsets[q])
            d = np.asarray(pg.decode(f.read(pg.databytecounts[q]), q, jpegtables=pg.jpegtables)[0])
            d = d[0] if d.ndim == 4 else d
            y, x = b * th - j0, a * tw - i0
            y0, y1, x0, x1 = max(y, 0), min(y + d.shape[0], j1 - j0), max(x, 0), min(x + d.shape[1], i1 - i0)
            out[y0:y1, x0:x1] = d[y0 - y : y1 - y, x0 - x : x1 - x]
    np.savez(to, a=out, o=(left + i0 * m, top - j0 * m, m))
    print(to.name, out.shape, f"{m:.2f} m a dot", flush=True)


def main():
    a = sys.argv[1:]
    only = None
    if "--tiles" in a:
        i = a.index("--tiles")
        only = set(a[i + 1].split(","))
        del a[i : i + 2]
    parts = a[2:] or ["las", "around", "ground", "photo", "streets"]
    if len(a) < 2 or a[1] not in MAPS or set(parts) - {"las", "around", "ground", "photo", "streets"}:
        raise SystemExit(__doc__)
    m, d = MAPS[a[1]], Path(a[0])
    if only and (no := only - {t[0] for t in m["las"]} - set(m["around"])):
        raise SystemExit("no such tile: " + ", ".join(sorted(no)))
    want = lambda t: not only or t in only
    for s in ("las", "las16", "tiger"):
        (d / s).mkdir(parents=True, exist_ok=True)
    if "las" in parts:
        with ThreadPoolExecutor(3) as p:
            list(p.map(scan, [(d / "las" / (n + ".laz"), LAS23 + u + ".laz", s) for n, u, s in m["las"] if want(n)]))
    if "around" in parts:
        # the converter knows where the map lies; it reads its folders from the command line
        sys.argv[1:] = [str(d), a[1]]
        import santa_monica_data as S

        if a[1] == "PalosVerdes":
            import palos_verdes_data  # noqa: F401  (moves the frame there)
        name = "USGS_LPC_CA_LosAngeles_2016_L4_{}_LAS_2018"
        jobs = [(d / "las16" / (name.format(t) + ".npz"), LAS16 + name.format(t) + ".laz", m["frame"], S.xz) for t in m["around"] if want(t)]
        with ThreadPoolExecutor(3) as p:
            list(p.map(around, jobs))
    if "ground" in parts:
        for f, *how in m["ground"]:
            if not (d / f).exists():
                ground(d / f, *how)
    if "photo" in parts and not all((d / f[0]).exists() for f in m["photo"]):
        web = Web(NAIP + m["sheet"] + "?" + json.loads(load(TOKEN)[0])["token"])
        for f, *how in m["photo"]:
            if not (d / f).exists():
                photo(web, d / f, *how)
    if "streets" in parts and not (d / "tiger" / "roads.zip").exists():
        save(ROADS, d / "tiger" / "roads.zip", ROADS_SUM)
        print("roads.zip", flush=True)


if __name__ == "__main__":
    main()
