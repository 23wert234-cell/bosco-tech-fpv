#!/usr/bin/env python3
"""Fetches CC0 scans of Poly Haven for tools/look_assets.py and look_more.py.
Usage: python3 -I tools/look_scans.py <folder> tex:<name> ... mod:<name> ... [big]"""
import json
import sys
import urllib.request
from pathlib import Path

OUT = Path(sys.argv[1])
HEAD = {"User-Agent": "asset-fetch/1.0"}


def get(url, to=None):
    with urllib.request.urlopen(urllib.request.Request(url, headers=HEAD), timeout=120) as r:
        b = r.read()
    if to is None:
        return json.loads(b)
    to.parent.mkdir(parents=True, exist_ok=True)
    to.write_bytes(b)


for a in sys.argv[2:]:
    if a == "big":
        continue
    kind, name = a.split(":")
    try:
        f = get(f"https://api.polyhaven.com/files/{name}")
        if kind == "tex":
            for k, s in (("Diffuse", "c"), ("nor_gl", "n"), ("arm", "a")):
                to = OUT / "cc0_tex" / f"{name}_{s}.jpg"
                if not to.exists():
                    get(f[k]["1k"]["jpg"]["url"], to)
        else:
            g = f["gltf"]["1k"]["gltf"]
            d = OUT / "cc0_mod" / name
            size = sum(i.get("size", 0) for i in g["include"].values()) / 1e6
            if size > 250 and "big" not in sys.argv:
                raise ValueError(f"{size:.0f} MB, add `big` to fetch it all the same")
            if not (d / f"{name}.gltf").exists():
                for rel, i in g["include"].items():
                    assert ".." not in rel and not rel.startswith("/")
                    get(i["url"], d / rel)
                # leaves are cut out by a picture of their own
                for k in f:
                    if "alpha" in k.lower():
                        get(f[k]["1k"]["png" if "png" in f[k]["1k"] else "jpg"]["url"], d / (k + ".png"))
                get(g["url"], d / f"{name}.gltf")
        print(a, "ok", flush=True)
    except Exception as e:
        print(a, "FAILED", repr(e)[:200], flush=True)
