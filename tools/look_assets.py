#!/usr/bin/env python3
"""The shared materials, plants and props in assets/look/, from CC0 scans of
Poly Haven (list with authors: docs/LOOK.md).

Usage: python3 -I tools/look_assets.py <downloads> <repository>/assets/look
Needs numpy, scipy, pillow, fast-simplification and gcc. <downloads> holds
cc0_tex/<name>_{c,n,a,h}.jpg (Diffuse, nor_gl, arm, Displacement at 1k) and
cc0_mod/<name>/ (the glTF at 1k, for plants alpha.png too).

<material>_c.jpg is the colour, <material>_n.jpg the normal (red, green) and
the roughness (blue). plants_{c,a}.jpg are sixteen cards of 512 dots. low/
holds the same at half the size.
"""
import ctypes
import json
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

import fast_simplification
import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt, gaussian_filter
from scipy.spatial import cKDTree

SRC, OUT = Path(sys.argv[1]), Path(sys.argv[2])
(OUT / "low").mkdir(parents=True, exist_ok=True)


def save(name, a, q, sub):
    im = Image.fromarray(np.clip(a, 0, 255).astype(np.uint8))
    im.save(OUT / f"{name}.jpg", quality=q, subsampling=sub, optimize=True)
    im.resize((im.width // 2, im.height // 2), Image.LANCZOS).save(OUT / "low" / f"{name}.jpg", quality=q, subsampling=sub, optimize=True)


def pic(p, mode="RGB"):
    return np.asarray(Image.open(p).convert(mode), float)


# ---- materials: name, source, size, how much of the shade in the cracks is kept
for name, src, size, crack in [
    ("gravel", "gravel_stones", 1024, 0.7), ("dirt", "brown_mud_rocks_01", 1024, 0.6), ("grass", "leafy_grass", 1024, 0.6),
    ("rock", "rock_face_03", 1024, 0.8), ("concrete", "concrete_wall_009", 1024, 0.4), ("sheet", "box_profile_metal_sheet", 512, 0.5),
    ("metal", "rusty_metal_04", 1024, 0.4), ("asphalt", "Asphalt015", 512, 0.6),
]:
    d = SRC / "cc0_tex"
    if src.startswith("Asphalt"):
        # (ambientCG has roughness by itself, and no cracks here)
        d = SRC / f"acg_{src}" / f"{src}_1K-JPG"
        c, n, r = pic(f"{d}_Color.jpg"), pic(f"{d}_NormalGL.jpg"), pic(f"{d}_Roughness.jpg")
        arm = np.dstack([np.full(r.shape[:2], 255.0), r[..., 0], r[..., 0]])
    else:
        c, n, arm = pic(d / f"{src}_c.jpg"), pic(d / f"{src}_n.jpg"), pic(d / f"{src}_a.jpg")
    c *= (1 - crack + crack * arm[..., :1] / 255)
    if name == "sheet":
        # grey, to be painted in any colour
        c = np.repeat(c.mean(-1, keepdims=True), 3, -1)
        c *= 170 / c.mean()
    # no large spots: they would show the repetition
    big = np.stack([gaussian_filter(c[..., k], 110, mode="wrap") for k in range(3)], -1)
    c = c * (c.mean((0, 1)) / np.maximum(big, 1)) ** 0.8
    m = np.dstack([n[..., 0], n[..., 1], arm[..., 1]])
    if size != 1024:
        c, m = (np.asarray(Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)).resize((size, size), Image.LANCZOS), float) for a in (c, m))
    save(name + "_c", c, 82, 2)
    save(name + "_n", m, 80, 0)
    print(name, "mean", (c.mean((0, 1)) / 255).round(3).tolist())

# ---- a small renderer for the plants
C = r"""
#include <math.h>
#include <stdlib.h>
/* tris seen along -z into S x S dots, x and y 0..1 */
void draw(int n,const float*v,const float*uv,const int*tex,const unsigned char**t,const int*tw,int S,float*z,float*out){
 for(int i=0;i<n;i++){const float*p=v+9*i,*q=uv+6*i;const unsigned char*im=t[tex[i]];int W=tw[tex[i]];
  float x0=p[0]*S,y0=p[1]*S,x1=p[3]*S,y1=p[4]*S,x2=p[6]*S,y2=p[7]*S;float a=(x1-x0)*(y2-y0)-(x2-x0)*(y1-y0);if(fabsf(a)<1e-9)continue;
  int l=(int)fmaxf(0,floorf(fminf(x0,fminf(x1,x2)))),r=(int)fminf(S-1,ceilf(fmaxf(x0,fmaxf(x1,x2)))),b=(int)fmaxf(0,floorf(fminf(y0,fminf(y1,y2)))),o=(int)fminf(S-1,ceilf(fmaxf(y0,fmaxf(y1,y2))));
  float nx=(p[4]-p[1])*(p[8]-p[2])-(p[5]-p[2])*(p[7]-p[1]),ny=(p[5]-p[2])*(p[6]-p[0])-(p[3]-p[0])*(p[8]-p[2]),nz=(p[3]-p[0])*(p[7]-p[1])-(p[4]-p[1])*(p[6]-p[0]);
  float L=sqrtf(nx*nx+ny*ny+nz*nz)+1e-12f;if(nz<0){nx=-nx;ny=-ny;nz=-nz;}float up=0.66f+0.34f*ny/L;
  for(int j=b;j<=o;j++)for(int k=l;k<=r;k++){float X=k+.5f,Y=j+.5f;
   float w0=((x1-X)*(y2-Y)-(x2-X)*(y1-Y))/a,w1=((x2-X)*(y0-Y)-(x0-X)*(y2-Y))/a,w2=1-w0-w1;if(w0<0||w1<0||w2<0)continue;
   float d=w0*p[2]+w1*p[5]+w2*p[8];if(d<=z[j*S+k])continue;
   float u=w0*q[0]+w1*q[2]+w2*q[4],w=w0*q[1]+w1*q[3]+w2*q[5];u-=floorf(u);w-=floorf(w);
   const unsigned char*c=im+4*((int)(w*(W-1))*W+(int)(u*(W-1)));if(c[3]<110)continue;
   z[j*S+k]=d;float*e=out+4*(j*S+k);e[0]=c[0]*up;e[1]=c[1]*up;e[2]=c[2]*up;e[3]=255;}}}
"""
tmp = Path(tempfile.mkdtemp())
(tmp / "draw.c").write_text(C)
subprocess.run(["gcc", "-O3", "-march=native", "-shared", "-fPIC", "-o", tmp / "draw.so", tmp / "draw.c", "-lm"], check=True)
lib = ctypes.CDLL(str(tmp / "draw.so"))

CT = {5121: np.uint8, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
NC = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}


def model(k):
    """Corners, normals, uv, faces and picture of every part of a glTF."""
    d = SRC / "cc0_mod" / k
    g = json.loads((d / f"{k}.gltf").read_text())
    bufs = [np.fromfile(d / b["uri"], np.uint8) for b in g["buffers"]]

    def acc(i):
        a = g["accessors"][i]
        v, t, n = g["bufferViews"][a["bufferView"]], CT[a["componentType"]], NC[a["type"]]
        o, w = v.get("byteOffset", 0) + a.get("byteOffset", 0), n * np.dtype(t).itemsize
        s = v.get("byteStride", w)
        raw = np.lib.stride_tricks.as_strided(bufs[v["buffer"]][o:], (a["count"], w), (s, 1)).copy()
        return raw.view(t).reshape(-1, n)

    out = []

    def walk(i, m, t):
        n = g["nodes"][i]
        x, y, z, w = n.get("rotation", [0, 0, 0, 1])
        r = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
        t2, m2 = m @ np.array(n.get("translation", [0, 0, 0.0])) + t, m @ (r * np.array(n.get("scale", [1, 1, 1])))
        if "mesh" in n:
            for p in g["meshes"][n["mesh"]]["primitives"]:
                a = p["attributes"]
                tx = g["materials"][p["material"]]["pbrMetallicRoughness"]["baseColorTexture"]["index"]
                out.append((n["name"], acc(a["POSITION"]) @ m2.T + t2, acc(a["NORMAL"]) @ m2.T, acc(a["TEXCOORD_0"])[:, :2], acc(p["indices"]).reshape(-1, 3).astype(int), d / g["images"][g["textures"][tx]["source"]]["uri"]))
        for c in n.get("children", []):
            walk(c, m2, t2)

    for i in g["scenes"][g.get("scene", 0)]["nodes"]:
        walk(i, np.eye(3), np.zeros(3))
    return out


rng = np.random.default_rng(5)
PICS = {}


def soup(k, want=""):
    """[(corners n x 3 x 3, uv, picture)] with the foot in the middle."""
    out = []
    for name, p, _, uv, f, img in model(k):
        if want not in name:
            continue
        leaf = "leaves" in img.name or "leaves" not in "".join(x.name for x in (SRC / "cc0_mod" / k / "textures").iterdir())
        key = str(img)
        if key not in PICS:
            a = pic(SRC / "cc0_mod" / k / "alpha.png", "L") if leaf else np.full((1024, 1024), 255.0)
            PICS[key] = np.dstack([pic(img), a]).astype(np.uint8).copy()
        out.append([p[f], uv[f], key])
    return out


def turned(part, yaw, s=1.0, at=(0, 0, 0), lean=0.0):
    c, d = np.cos(yaw), np.sin(yaw)
    r = np.array([[c, 0, d], [0, 1, 0], [-d, 0, c]]) * s
    e, g = np.cos(lean), np.sin(lean)
    r = np.array([[e, -g, 0], [g, e, 0], [0, 0, 1]]) @ r
    return [[p @ r.T + np.array(at), uv, k] for p, uv, k in part]


def card(parts, mid, half, foot=False, deep=0.32):
    """512 dots of what lies in a square around mid (or stands on its edge)."""
    S = 2048
    lo = np.array([mid[0] - half, mid[1] - (0 if foot else half), 0])
    v = np.concatenate([(p - lo) / np.array([2 * half, 2 * half, 1]) for p, _, _ in parts]).astype(np.float32)
    u = np.concatenate([q for _, q, _ in parts]).astype(np.float32)
    keys = sorted({k for _, _, k in parts})
    t = np.concatenate([np.full(len(p), keys.index(k)) for p, _, k in parts]).astype(np.int32)
    z, out = np.full(S * S, -1e9, np.float32), np.zeros(S * S * 4, np.float32)
    ims = (ctypes.c_void_p * len(keys))(*[PICS[k].ctypes.data for k in keys])
    tw = (ctypes.c_int * len(keys))(*[PICS[k].shape[0] for k in keys])
    f = lambda a: a.ctypes.data_as(ctypes.c_void_p)
    v = np.ascontiguousarray(v.reshape(-1, 9))
    u = np.ascontiguousarray(u.reshape(-1, 6))
    lib.draw(len(v), f(v), f(u), f(t), ims, tw, S, f(z), f(out))
    o, z = out.reshape(S, S, 4)[::-1], z.reshape(S, S)[::-1]
    got = o[..., 3] > 0
    if got.any():
        # the depth of the leaves darkens them
        a, b = np.percentile(z[got], [3, 97])
        k = np.clip((z - a) / max(b - a, 1e-3), 0, 1)
        o = o.copy()
        o[..., :3] *= (deep + (1 - deep) * k)[..., None]
    al = o[..., 3].reshape(512, 4, 512, 4).mean((1, 3))
    c = (o[..., :3] * got[..., None]).reshape(512, 4, 512, 4, 3).sum((1, 3)) / np.maximum(got.reshape(512, 4, 512, 4).sum((1, 3)), 1)[..., None]
    # all cards as bright as each other; the maps tint them
    m = al > 128
    if m.any():
        c = 255 * np.clip((c / 255) * (0.045 / ((c[m] / 255) ** 2).mean(0)[1]) ** 0.5, 0, 1)
    # colour goes on past the edges, no dark seams
    i = distance_transform_edt(al < 30, return_distances=False, return_indices=True)
    return np.dstack([c[i[0], i[1]], al])


def twig(parts, at, r, yaw):
    """What is near a point of a crown, cut round."""
    out = []
    for p, uv, k in parts:
        d = np.linalg.norm(p.mean(1) - at, axis=1)
        # ragged, not a ball
        m = p.mean(1)
        wob = 0.72 + 0.28 * np.sin(m[:, 0] * 5 + 1) * np.sin(m[:, 1] * 6) + 0.12 * np.sin(m[:, 2] * 9)
        i = d < r * wob
        out.append([p[i] - at, uv[i], k])
    return turned(out, yaw)


cards = []
tree = soup("tree_small_02")
leaf = tree[1][0].mean(1)
for k in range(4):
    # around a dense place of the crown
    q = leaf[rng.integers(len(leaf), size=60)]
    n = [(np.linalg.norm(leaf[::37] - x, axis=1) < 0.5).sum() for x in q]
    cards.append(card(twig(tree, q[int(np.argsort(n)[-1 - 6 * k])], 1.35, k * 1.6), (0, 0), 1.18))
isle = soup("island_tree_01")
leaf = isle[1][0].mean(1)
for k in range(2):
    q = leaf[rng.integers(len(leaf), size=40)]
    n = [(np.linalg.norm(leaf[::37] - x, axis=1) < 0.6).sum() for x in q]
    cards.append(card(twig(isle, q[int(np.argsort(n)[-1 - 8 * k])], 1.5, 1 + k * 2.0), (0, 0), 1.3))
del tree, isle


def bunch(kinds, count, wide, s):
    out = []
    for _ in range(count):
        k, w = kinds[rng.integers(len(kinds))]
        q = soup(k, w)
        m = np.concatenate([p.reshape(-1, 3) for p, _, _ in q])
        mid = (m.min(0) + m.max(0)) / 2 * [1, 0, 1]
        q = [[p - mid, uv, key] for p, uv, key in q]
        out += turned(q, rng.uniform(0, 6.28), s * rng.uniform(0.75, 1.25), (rng.normal(0, wide), 0, rng.normal(0, wide * 0.6)), rng.normal(0, 0.12))
    return out


cards.append(card(bunch([("shrub_04", "")], 7, 0.12, 1.0), (0, -0.02), 0.32, True))
cards.append(card(bunch([("shrub_03", x) for x in ("_a", "_b", "_c", "_d")], 16, 0.12, 1.0), (0, 0), 0.26, True))
gm = [("grass_medium_01", x) for x in ("large_a", "large_b", "large_c", "mid_a", "mid_b", "small_a")]
gt = [("grass_medium_01", x) for x in ("tall_a", "tall_b", "tall_c", "mid_b", "mid_a")]
for k in range(3):
    cards.append(card(bunch(gm, 7, 0.10, 1.0), (0, 0), 0.22, True, 0.45))
cards.append(card(bunch(gt, 16, 0.09, 1.0), (0, 0), 0.20, True, 0.45))
cards.append(card(bunch([("grass_medium_02", x) for x in ("_c", "_d", "_e")], 4, 0.06, 1.0), (0, 0), 0.24, True, 0.45))
cards.append(card(bunch([("nettle_plant", x) for x in ("tall_a", "tall_b", "medium_a")], 14, 0.07, 1.0), (0, 0), 0.15, True, 0.5))
cards.append(card(bunch([("dandelion_01", x) for x in ("_a", "_b", "_c")] + [("weed_plant_02", x) for x in ("_a", "_b")], 6, 0.10, 1.0), (0, 0), 0.20, True, 0.5))
cards.append(card(bunch([("grass_medium_02", x) for x in ("_a", "_b", "_c")] + gm[3:], 9, 0.08, 1.0), (0, 0), 0.18, True, 0.45))
sheet = np.vstack([np.hstack(cards[r * 4:r * 4 + 4]) for r in range(4)])
save("plants_c", sheet[..., :3], 80, 2)
save("plants_a", sheet[..., 3], 72, 0)

# ---- props: eight pictures of 512 dots in one, and their meshes
PROPS = [("barrel", "barrel_03", 0), ("tyre", "old_tyre", 1800), ("barrier", "concrete_road_barrier_02", 700), ("cabinet", "utility_box_02", 3000),
         ("tank", "small_lpg_tank", 2200), ("striped", "concrete_road_barrier", 800), ("boulder_a", "boulder_01", 900), ("boulder_b", "namaqualand_boulder_03", 900)]
ac, an = np.zeros((1024, 2048, 3)), np.zeros((1024, 2048, 3))
blob = bytearray(b"LKP1" + struct.pack("<I", len(PROPS)))
for i, (name, src, want) in enumerate(PROPS):
    parts = model(src)
    p = np.concatenate([a[1] for a in parts])
    nn = np.concatenate([a[2] for a in parts])
    uv = np.concatenate([a[3] for a in parts])
    off = np.cumsum([0] + [len(a[1]) for a in parts])
    f = np.concatenate([a[4] + o for a, o in zip(parts, off)])
    img = parts[0][5]
    x, y = i % 4 * 512, i // 4 * 512
    get = lambda s: np.asarray(Image.open(str(img).replace("_diff_", s)).convert("RGB").resize((512, 512), Image.LANCZOS), float)
    arm = get("_arm_")
    ac[y:y + 512, x:x + 512] = get("_diff_") * (0.4 + 0.6 * arm[..., :1] / 255)
    q = get("_nor_gl_")
    an[y:y + 512, x:x + 512] = np.dstack([q[..., 0], q[..., 1], arm[..., 1]])
    if want and want < len(f):
        # fewer triangles; each takes its place in the picture from the one it came from
        key = np.round(p, 5)
        _, first, back = np.unique(key, axis=0, return_index=True, return_inverse=True)
        v2, f2 = fast_simplification.simplify(p[first].astype(np.float32), back.reshape(-1)[f].astype(np.int32), target_count=want)
        mid = p[f].mean(1)
        _, near = cKDTree(mid).query(v2[f2].mean(1))
        s, t = p[f[near]], uv[f[near]]
        e1, e2 = s[:, 1] - s[:, 0], s[:, 2] - s[:, 0]
        d11, d12, d22 = (e1 * e1).sum(1), (e1 * e2).sum(1), (e2 * e2).sum(1)
        den = np.maximum(d11 * d22 - d12 * d12, 1e-18)
        c = v2[f2] - s[:, :1]
        a1, a2 = (c * e1[:, None]).sum(2), (c * e2[:, None]).sum(2)
        w1, w2 = (a1 * d22[:, None] - a2 * d12[:, None]) / den[:, None], (a2 * d11[:, None] - a1 * d12[:, None]) / den[:, None]
        w1, w2 = np.clip(w1, -30, 30), np.clip(w2, -30, 30)
        tt = t[:, :1] + w1[..., None] * (t[:, 1:2] - t[:, :1]) + w2[..., None] * (t[:, 2:] - t[:, :1])
        _, vn = cKDTree(p).query(v2)
        p, nn, uv, f = v2[f2].reshape(-1, 3), nn[vn][f2].reshape(-1, 3), tt.reshape(-1, 2), np.arange(len(f2) * 3).reshape(-1, 3)
    lo, hi = p.min(0), p.max(0)
    p = p - np.array([(lo[0] + hi[0]) / 2, lo[1], (lo[2] + hi[2]) / 2])
    uv = np.clip(uv, 0.003, 0.997)
    uv = (uv * 512 + [x, y]) / [2048, 1024]
    s = np.abs(p).max() / 32000
    nn = nn / np.maximum(np.linalg.norm(nn, axis=1, keepdims=True), 1e-9)
    row = np.concatenate([np.round(p / s).astype("<i2"), np.round(uv * 65535).astype("<u2").view("<i2"), np.round(nn * 32000).astype("<i2")], 1)
    row, back = np.unique(row, axis=0, return_inverse=True)
    f = back.reshape(-1)[f.reshape(-1)]
    blob += name.encode().ljust(12, b"\0") + struct.pack("<fII", s, len(row), len(f)) + row.tobytes() + f.astype("<u2").tobytes()
    print(name, len(row), "corners", len(f) // 3, "triangles", (hi - lo).round(2).tolist())
save("props_c", ac, 80, 2)
save("props_n", an, 78, 0)
(OUT / "props.dat").write_bytes(blob)
print("full", sum(x.stat().st_size for x in OUT.glob("*.*")) // 1024, "kB, low", sum(x.stat().st_size for x in (OUT / "low").glob("*")) // 1024, "kB")
