#!/usr/bin/env python3
"""Pack the PNGs of assets/ and data/ tighter, also those inside .hgt, .sky and
.baf files (one at the end of the file). Every pixel stays as it is.

    tools/repack_png.py [FILE ...]      needs zopflipng and python3-pil

A file is only written when it gets at least 5 % smaller: each new version
stays in the repository for good.
"""
import io, os, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image

MAGIC = b"\x89PNG\r\n\x1a\n"


def end_of(png):
    at = 8
    while True:
        size, kind = int.from_bytes(png[at:at + 4], "big"), png[at + 4:at + 8]
        at += 12 + size
        if kind == b"IEND":
            return at


def pixels(png):
    im = Image.open(io.BytesIO(png))
    # PIL would cut 16 bits down to 8
    return im.size, (im.tobytes(), im.mode) if im.mode.startswith("I") else im.convert("RGBA").tobytes()


def repack(path):
    old = path.read_bytes()
    at = old.find(MAGIC)
    if at < 0 or at + end_of(old[at:]) != len(old):
        return path, len(old), None
    with tempfile.TemporaryDirectory() as d:
        a, b = Path(d, "a.png"), Path(d, "b.png")
        a.write_bytes(old[at:])
        subprocess.run(["zopflipng", "-y", "--iterations=5", "--filters=01234mepb", a, b], check=True, stdout=subprocess.DEVNULL)
        new = b.read_bytes()
    if at + len(new) > 0.95 * len(old):
        return path, len(old), None
    assert pixels(new) == pixels(old[at:]), path
    path.write_bytes(old[:at] + new)
    return path, len(old), at + len(new)


root = Path(__file__).resolve().parent.parent
files = [Path(f) for f in sys.argv[1:]] or sorted(p for d in ("assets", "data") for p in (root / d).rglob("*") if p.suffix in {".png", ".hgt", ".sky", ".baf"})
with ThreadPoolExecutor(os.cpu_count()) as pool:
    done = [r for r in pool.map(repack, files) if r[2]]
for path, a, b in done:
    print(f"{path}: {a} -> {b}")
print(f"{len(done)} of {len(files)} files, {sum(a - b for _, a, b in done)} bytes less")
