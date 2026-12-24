#!/usr/bin/env python3
"""Second half of build.sh: turn the wasm, the scripts and the game's files
into dist/. Usage: pack.py <repository> <game.wasm> <dist>"""
import concurrent.futures as cf
import gzip, hashlib, html, json, re, shutil, struct, subprocess, sys
from pathlib import Path

repo, wasm, dist = (Path(a).resolve() for a in sys.argv[1:4])
web = repo / "web"
FFMPEG = shutil.which("ffmpeg")

KEYS = [
    ("Throttle, yaw", "W S, A D"), ("Pitch, roll", "↑ ↓, ← →"), ("Restart", "R"), ("Pause, menu", "Esc"),
    ("Cockpit or chase view", "C"), ("Acro or angle mode", "V"), ("Return home", "H"), ("Arm or disarm", "X"),
    ("Fire (Dogfight)", "Space"), ("Photo mode", "F2"), ("Record video", "F9"), ("Screenshot", "F12"),
]


def world_files():
    """What is downloaded later: by fetch_world() in src/platform.rs together
    with a world, or by the menu."""
    main = (repo / "src/main.rs").read_text()
    ground = dict(re.findall(r'\("(\w+)", "(assets/[\w/]+\.png)"\)', main.split("GROUND_TEX", 1)[1].split("];", 1)[0]))
    late = set(ground.values()) - {ground["QuarryValley"], "assets/snow_road.png"}
    late |= {str(p.relative_to(repo)) for p in (repo / "data").rglob("*_height.f32")}
    # these come one by one when the menu shows them (src/maps.rs)
    late |= {str(p.relative_to(repo)) for p in (repo / "assets/previews").glob("*.jpg")}
    late |= {str(p.relative_to(repo)) for p in (repo / "data/places").iterdir()}
    # the first world is behind the menu
    return late - {"data/quarry_height.f32", "data/maps/QuarryValley_height.f32"}


def sound(path):
    """The browser decodes FLAC on its own (same samples, so loops still fit);
    only the long menu track is lossy."""
    if not FFMPEG:
        return path.read_bytes(), "wav"
    long = path.stat().st_size > 8_000_000
    codec = ["-c:a", "libmp3lame", "-b:a", "192k", "-f", "mp3"] if long else ["-c:a", "flac", "-compression_level", "12", "-f", "flac"]
    out = subprocess.run([FFMPEG, "-v", "error", "-i", str(path), "-map_metadata", "-1", *codec, "-"], check=True, stdout=subprocess.PIPE).stdout
    return (out, "mp3" if long else "flac") if len(out) < path.stat().st_size else (path.read_bytes(), "wav")


def put(name, data, squeeze):
    """Write a file under an address that changes with its content."""
    stem, ext = name.rsplit(".", 1)
    at = f"a/{stem}.{hashlib.sha256(data).hexdigest()[:12]}.{ext}"
    f = dist / at
    f.parent.mkdir(parents=True, exist_ok=True)
    f.write_bytes(data)
    if squeeze:
        (dist / (at + ".gz")).write_bytes(gzip.compress(data, 9, mtime=0))
    return at


shutil.rmtree(dist, ignore_errors=True)
dist.mkdir(parents=True)
for credit in ("ASSETS.md", "PLACES.md"):
    shutil.copyfile(repo / "docs" / credit, dist / credit)

src = "\n".join(p.read_text() for p in (repo / "src").glob("*.rs"))
late, boot, files, sounds = world_files(), [], {}, []
for p in sorted([*(repo / "assets").rglob("*"), *(repo / "data").rglob("*")]):
    name = str(p.relative_to(repo))
    # (the aircraft models are inside the wasm)
    if not p.is_file() or p.suffix in {".ubulk", ".uasset", ".bin", ".svg"} or re.match(r"data/(photos|screenshots|videos|replays)/|assets/models/", name):
        continue
    if p.suffix == ".wav":
        if p.parent.name in {"alarms", "audio"}:
            sounds.append(p)
    elif name in late:
        data = p.read_bytes()
        files[name] = [put(p.name, data, p.suffix not in {".png", ".jpg"}), len(data)]
    # of the pictures only the ones the game opens; everything else goes in
    elif p.suffix != ".png" or name in src:
        # compiled into the game or read at the start
        boot.append((name, p.read_bytes()))
with cf.ThreadPoolExecutor() as pool:
    for p, (data, ext) in zip(sounds, pool.map(sound, sounds)):
        files[str(p.relative_to(repo))] = [put(f"{p.stem}.{ext}", data, ext == "wav"), len(data)]

toc = json.dumps([[n, len(d)] for n, d in boot]).encode()
pack = gzip.compress(struct.pack("<I", len(toc)) + toc + b"".join(d for _, d in boot), 9, mtime=0)
code = wasm.read_bytes()
code_at = put("game.wasm", code, True)
code_gz = (dist / (code_at + ".gz")).stat().st_size
manifest = {
    "wasm": [code_at, code_gz, len(code)],  # address, download, unpacked
    "boot": [put("boot.pack", pack, False), len(pack)],
    "files": files,
}
(dist / "assets.json").write_text(json.dumps(manifest, separators=(",", ":")))

js = "\n".join((repo / f).read_text() for f in ("vendor-miniquad/js/gl.js", "vendor-qnds/js/audio.js", "web/platform.js", "web/touch.js"))
keys = "\n".join(f"    <tr><th>{html.escape(what)}</th><td>" + re.sub(r"[^\s,]+", lambda k: f"<kbd>{k[0]}</kbd>", key) + "</td></tr>" for what, key in KEYS)
page = (web / "index.html").read_text()
# for the home screen of phones; addresses in it are relative to it, in /a/
icons = {size: put(f"icon-{size}.png", (web / f"icon-{size}.png").read_bytes(), False) for size in ("180", "192", "512")}
app = {
    "name": "BOSCO TECH FPV", "short_name": "BOSCO FPV", "description": "FPV drone racing and freestyle.",
    "id": "../", "start_url": "../", "scope": "../", "display": "fullscreen", "display_override": ["fullscreen", "standalone"], "orientation": "any",
    "background_color": "#08090d", "theme_color": "#08090d",
    "icons": [{"src": icons[s].split("/", 1)[1], "sizes": f"{s}x{s}", "type": "image/png", "purpose": p} for s in ("192", "512") for p in ("any", "maskable")],
}
for mark, value in {
    "@js@": put("game.js", js.encode(), True),
    "@css@": put("style.css", (web / "style.css").read_bytes(), True),
    "@icon@": put("logo.svg", (repo / "assets/logo.svg").read_bytes(), True),
    "@touchicon@": icons["180"],
    "@app@": put("app.webmanifest", json.dumps(app, separators=(",", ":")).encode(), True),
    "@keys@": keys,
}.items():
    page = page.replace(mark, value)
(dist / "index.html").write_text(page)
for name in ("index.html", "assets.json"):
    (dist / (name + ".gz")).write_bytes(gzip.compress((dist / name).read_bytes(), 9, mtime=0))

mb = lambda n: f"{n / 1e6:.1f} MB"
size = lambda want: sum(s for n, (a, s) in files.items() if want(n))
print(f"to the menu: {mb(code_gz + len(pack))} (game {mb(code_gz)}, assets {mb(len(pack))})")
print(f"then in the background: sounds {mb(size(lambda n: n.endswith('.wav')))}; with each world: up to {mb(max(s for n, (a, s) in files.items() if not n.endswith('.wav')))} per file")
if not FFMPEG:
    print("note: without ffmpeg the sounds stay uncompressed")
