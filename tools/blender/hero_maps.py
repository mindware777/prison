"""Bake actor-specific marks in rest space onto the original CC0 UV islands."""

import json
import struct
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import distance_transform_edt

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "assets/characters/VitruvianGodot/godot_project"
OUT = ROOT / "assets/custom/block09"
OUT.mkdir(parents=True, exist_ok=True)
rng = np.random.default_rng(42873)
N = 2048


def raster(part, index):
    # Read the uncompressed floating point attributes from this source GLB.
    with (SRC / f"vitruvian_{part}.glb").open("rb") as f:
        f.seek(12)
        j = json.loads(f.read(struct.unpack("<II", f.read(8))[0]))
        data = f.read()[8:]
    p = j["meshes"][index]["primitives"][0]

    def attr(i):
        a = j["accessors"][i]
        v = j["bufferViews"][a["bufferView"]]
        c = {"VEC3": 3, "VEC2": 2, "SCALAR": 1}[a["type"]]
        return np.frombuffer(
            data,
            {5126: "<f4", 5123: "<u2", 5125: "<u4"}[a["componentType"]],
            a["count"] * c,
            offset=v.get("byteOffset", 0) + a.get("byteOffset", 0),
        ).reshape(-1, c)

    xyz = attr(p["attributes"]["POSITION"])
    uv = attr(p["attributes"]["TEXCOORD_0"]) * N
    triangles = attr(p["indices"]).reshape(-1, 3)
    atlas = Image.new("I", (N, N), -1)
    draw = ImageDraw.Draw(atlas)
    for idx, tri in enumerate(uv[triangles]):
        draw.polygon(list(map(tuple, tri.tolist())), fill=idx)
    ids = np.asarray(atlas)
    # Fill the gutters so mipmaps do not interpolate black at UV seams.
    h, w = distance_transform_edt(ids < 0, return_indices=True, return_distances=False)
    out = np.empty((N, N, 3), "f")
    for a in range(0, N, 64):
        s = slice(a, a + 64)
        tr = triangles[ids[h[s], w[s]]]
        p0, p1, p2 = uv[tr].transpose(2, 0, 1, 3)
        d, e = p1 - p0, p2 - p0
        q = np.stack((w[s], h[s]), axis=-1) + 0.5 - p0

        def cross(u, v):
            return u[..., 0] * v[..., 1] - u[..., 1] * v[..., 0]

        den = cross(d, e)
        den[abs(den) < 1e-7] = 1
        u = np.clip(cross(q, e) / den, 0, 1)[..., None]
        v = np.clip(cross(d, q) / den, 0, 1 - u[..., 0])[..., None]
        out[s] = xyz[tr[:, :, 0]] * (1 - u - v) + xyz[tr[:, :, 1]] * u + xyz[tr[:, :, 2]] * v
    return out[..., 0], out[..., 1], out[..., 2]


def sat(v):
    return np.clip(v, 0, 1)


def g(v):
    return np.exp(-v * v)


def noise(n, size=N):
    return np.asarray(
        Image.fromarray(rng.standard_normal((n, n), dtype="f")).resize((size, size), Image.Resampling.BICUBIC)
    )


def source(key, size=N):
    return np.asarray(Image.open(SRC / f"vit_{key}.png").convert("RGB").resize((size, size)), dtype="f") / 255


def write(name, kind, v):
    Image.fromarray((sat(v) * 255 + 0.5).astype("uint8")).save(OUT / f"{name}_{kind}.png", compress_level=2)


def maps(name, rgb, normals, rough, ao=1):
    write(name, "color", rgb)
    write(name, "normal", normals)
    write(name, "orm", np.stack((np.broadcast_to(ao, rough.shape), rough, np.zeros_like(rough)), axis=-1))


def face():
    x, z, f = raster("head", -1)
    a = abs(x)
    grain = noise(N)
    pores = noise(610)
    variation = noise(53)
    d = grain * 0.00048 + pores * 0.00075 + variation * 0.00075
    # Stubble along the jaw, fading towards the apples of the cheeks.
    edge = 1.557 + 0.052 * sat((a - 0.017) / 0.049) ** 1.65
    beard = sat((edge - z + d * 1.8) / 0.012) * sat((f - 0.007 + d) / 0.013) * sat((z - 1.496 + d) / 0.014)
    whisker = (
        sat((1.584 - a * 0.36 - z + d) / 0.005)
        * sat((z - 1.566 + a * 0.16 + d) / 0.003)
        * sat((0.032 - a + d) / 0.008)
        * sat((f - 0.031) / 0.012)
    )
    whisker *= 0.66 + 0.34 * sat(a / 0.004)
    side = (
        sat((a - 0.054 + d) / 0.008)
        * sat((f + 0.014 + d) / 0.008)
        * sat((0.024 - f + d) / 0.006)
        * sat((z - 1.583 + d) / 0.023)
        * sat((1.657 - z) / 0.014)
    )
    shadow = np.maximum.reduce([beard, whisker, side])
    lip = g((z - 1.565) / 0.007) * g(a / 0.024) * sat((f - 0.056) / 0.012)
    shadow *= 1 - lip
    browline = 1.648 + 0.008 * sat((a - 0.009) / 0.034) - 0.006 * sat((a - 0.042) / 0.015)
    brow = (
        sat((0.0052 - abs(z - browline) + d * 0.8) / 0.003)
        * sat((a - 0.007) / 0.009)
        * sat((0.057 - a) / 0.015)
        * sat((f - 0.021) / 0.01)
    )
    orbit = g((a - 0.033) / 0.022) * g((z - 1.634) / 0.017) * sat((f - 0.024) / 0.01)
    lid = g((z - 1.634 - 0.005 * g((a - 0.033) / 0.012)) / 0.0017) * orbit
    crease = g((z - 1.622 + 0.001 * pores) / 0.0015) * orbit
    hair = sat((z - 1.694 + 0.034 * sat((a - 0.033) * 35) + 0.097 * sat((0.003 - f) * 10) + d * 2) / 0.013) * sat(
        (z - 1.564) / 0.014
    )
    hair *= 1 - sat((a - 0.073) / 0.004) * sat((1.642 - z) / 0.01)
    # A small healed interruption through the outer left brow.
    scar = g((x - 0.041 - 0.27 * (z - 1.65)) / 0.0015) * g((z - 1.653) / 0.014) * sat((f - 0.02) / 0.02)
    dark = sat((shadow * 0.64 + brow * 0.95 + hair * 0.96) * (1 + 0.17 * pores + 0.22 * grain)) * (1 - 0.83 * scar)
    base = source("face_bc") * np.array([1.015, 0.91, 0.84], dtype="f")
    base *= (
        1
        + 0.018 * variation
        + 0.018 * grain
        + 0.01 * pores
        - 0.33 * orbit
        - 0.38 * lid
        - 0.115 * crease
        + 0.14 * scar
        - 0.11 * lip
    )[..., None]
    base = base * (1 - dark[..., None]) + np.array([0.088, 0.052, 0.038], dtype="f") * dark[..., None]
    nm = source("face_n")
    nm[:, :, :2] += rng.standard_normal((N, N, 2), dtype="f") * (0.013 + 0.07 * dark)[..., None]
    rough = source("face_rough")[:, :, 0] * 0.32 + 0.365 + 0.18 * dark + 0.024 * pores
    maps("face", base, nm, rough, 1 - 0.35 * orbit - 0.24 * shadow)


def stamp(x, z, cx, cz, width, height, text):
    im = Image.new("L", (1024, 192))
    d = ImageDraw.Draw(im)
    font = ImageFont.truetype("DejaVuSans-Bold.ttf", 145)
    d.text((512, 95), text, anchor="mm", font=font, fill=255)
    im = im.crop(im.getbbox()).resize((1024, 192))
    u = (x - cx) / width + 0.5
    v = (cz - z) / height + 0.5
    return (
        np.asarray(im, dtype="f")[(v * 192).astype(int) % 192, (u * 1024).astype(int) % 1024]
        / 255
        * ((u >= 0) & (u < 1) & (v >= 0) & (v < 1))
    )


def canvas(shirt):
    x, z, f = raster("body", 2 if shirt else 1)
    a = abs(x)
    grain = noise(N)
    dye = noise(33) * 0.061 + noise(93) * 0.037 + noise(450) * 0.022 + grain * 0.035
    if shirt:
        # Stencilled chest number and arched-back issue mark.
        front = f > 0.005
        press = stamp(x, z, 0.074, 1.361, 0.079, 0.017, "INMATE") + stamp(
            x, z, 0.074, 1.337, 0.072, 0.018, "42873"
        )
        back = stamp(-x, z, 0, 1.352, 0.245, 0.058, "INMATE") + stamp(-x, z, 0, 1.282, 0.147, 0.042, "42873")
        ink = np.where(front, press, back) * sat(0.94 + 0.085 * grain + 0.14 * noise(250))
        seam = np.minimum(abs(z - 0.972), np.where(front, abs(a - 0.012), 1))
        seam = np.minimum(seam, abs(a - 0.152 - 0.28 * (z - 1.358)) + (z < 1.266))
        cuff = abs(a * 0.72 - z * 0.69 + 0.658)
        seam = np.minimum(seam, np.where(a > 0.21, cuff, 1))
        shadow = 0.24 * g((z - 1.48) / 0.046) + 0.21 * g((a - 0.179) / 0.025) * g((z - 1.32) / 0.11)
        tint = [0.713, 0.267, 0.114]
    else:
        seam = np.minimum(abs(f + 0.047) * sat((0.19 - a) * 40) + sat((0.17 - a) * 50), abs(z - 0.145))
        shadow = 0.38 * sat((z - 0.86) / 0.095) + 0.21 * g((z - 0.16) / 0.05)
        ink = 0
        tint = [0.66, 0.247, 0.086]
    thread = g((seam - 0.003) / 0.00073)
    groove = g(seam / 0.0014)
    dye += 0.19 * thread - 0.20 * groove + 0.06 * g((seam - 0.006) / 0.005) - shadow
    rgb = np.asarray(tint, dtype="f") * (1 + dye - ink * 0.89)[..., None]
    nm = source("fabric_n", 512)
    nm = (np.tile(nm, (4, 4, 1)) - 0.5) * [0.046, 0.046, 0.93] + 0.5
    dy, dx = np.gradient(0.29 * thread - 0.55 * groove + dye * 0.6)
    nm[:, :, 0] -= dx
    nm[:, :, 1] += dy
    maps("shirt" if shirt else "pants", rgb, nm, 0.765 + grain * 0.046 + dye * 0.15, 1 - 0.36 * shadow)


def eyes():
    y, x = np.mgrid[-1:1:512j, -1:1:512j]
    r = np.sqrt(x * x + y * y)
    theta = np.arctan2(y, x)
    fiber = np.sin(95 * theta + 7 * r) + np.sin(143 * theta + 4 * r)
    iris = (0.8 + 0.13 * fiber + 0.14 * noise(96, 512) - 0.43 * g((r - 0.413) / 0.027))[..., None] * [
        0.39,
        0.24,
        0.121,
    ]
    rgb = np.where((r < 0.444)[..., None], iris, (0.76 - 0.39 * r[..., None]) * [0.85, 0.811, 0.765])
    rgb[r < 0.187] = [0.042, 0.022, 0.014]
    rgb += g((x + 0.134) / 0.044)[..., None] * g((y + 0.15) / 0.049)[..., None] * 0.56
    write("eye", "color", rgb)


if __name__ == "__main__":
    face()
    size = 1024
    maps(
        "body",
        source("body_bc", size) * [1, 0.90, 0.82],
        source("body_n", size),
        source("body_rough", size)[:, :, 0] * 0.4 + 0.34,
    )
    eyes()
    canvas(True)
    canvas(False)
