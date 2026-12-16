"""Bake actor-specific marks in rest space onto the original CC0 UV islands."""

import json
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import distance_transform_edt, gaussian_filter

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
    # Darkest roots beneath the lip and at the front of the chin.
    # Bone-space dimensions are adapted from the 09-0427 portrait guide.
    front = sat((f - 0.042) / 0.019)
    shadow = g((x + 0.0017) / 0.024) * g((z - 1.537) / 0.015) * front * sat((1.554 - z + d) / 0.006)
    shadow += 0.18 * g(x / 0.008) * g((z - 1.554) / 0.003) * front
    jaw = sat((a - 0.013) / 0.017) * sat((0.069 - a) / 0.02) * sat((f - 0.004) / 0.021)
    shadow += (
        0.29
        * jaw
        * sat((1.55 + 0.022 * sat((a - 0.027) / 0.035) - z + d) / 0.017)
        * sat((z - 1.513 + d) / 0.011)
    )
    lip = g((z - 1.565) / 0.007) * g(a / 0.024) * sat((f - 0.056) / 0.012)
    browline = 1.648 + 0.007 * sat((a - 0.009) / 0.034) - 0.006 * sat((a - 0.042) / 0.016)
    brow = (
        sat((0.0052 - abs(z - browline) + d * 0.8) / 0.003)
        * sat((a - 0.007) / 0.009)
        * sat((0.062 - a) / 0.015)
        * sat((f - 0.021) / 0.01)
    )
    orbit = g((a - 0.033) / 0.022) * g((z - 1.634) / 0.017) * sat((f - 0.024) / 0.01)
    lid = g((z - 1.634 - 0.005 * g((a - 0.033) / 0.012)) / 0.0017) * orbit
    crease = g((z - 1.622 + 0.002 * g((a - 0.033) / 0.012)) / 0.0018) * orbit

    # Keep the shaved temples open. The grow-out transitions into scalp
    # colour below the actual hair, so distance mips retain the haircut.
    def ramp(v):
        t = sat(v)
        return t * t * (3 - 2 * t)

    line = (
        1.689
        + 0.007 * ramp((a - 0.026) / 0.026)
        - 0.052 * ramp((a - 0.051) / 0.024)
        - 0.11 * ramp((0.001 - f) / 0.111)
        + 0.0017 * np.sin(x * 128)
    )
    line = np.maximum(line, 1.649 - 0.080 * ramp((-0.033 - f) / 0.070))
    hair = ramp((z - line + 0.022 + d * 2) / 0.033) * (0.73 + 0.27 * ramp((z - line + 0.009) / 0.021))
    hair *= 1 - ramp((a - 0.072) / 0.004) * ramp((1.65 - z) / 0.014)
    scar = g((x - 0.041 - 0.27 * (z - 1.65)) / 0.0015) * g((z - 1.653) / 0.014) * sat((f - 0.02) / 0.02)
    # Sub-pixel beard and brow hairs live in the mipmapped skin maps.
    # Keep their fine direction at close range and coverage at a distance.
    whiskers = gaussian_filter(grain, (2.7, 0.55))
    whiskers = sat(0.56 + whiskers * 1.67)
    shadow = sat(shadow * 1.32 + 0.14 * g(x / 0.038) * g((z - 1.534) / 0.016) * front)
    root = shadow * (0.57 + 0.41 * whiskers)
    brow *= 0.82 + 0.18 * sat(0.48 + 2.0 * gaussian_filter(grain, (0.52, 2.4)))
    dark = sat((root + brow * 1.08 + hair * 1.23) * (1 + 0.06 * pores + 0.08 * grain)) * (1 - 0.83 * scar)
    base = source("face_bc") * np.array([0.98, 0.87, 0.79], dtype="f")
    cheek = g((a - 0.044) / 0.026) * g((z - 1.609) / 0.019) * sat((f - 0.015) / 0.025)
    flush = cheek + 0.88 * g(a / 0.017) * g((z - 1.596) / 0.012) * front + 0.66 * lip
    base[:, :, 0] -= 0.018 * flush
    base[:, :, 1] += 0.015 * flush
    base[:, :, 2] += 0.014 * flush
    crinkles = (
        front * g((z - 1.671) / 0.014) * g(x / 0.041) * (0.5 + 0.5 * np.cos(1200 * z + 3 * np.sin(x * 67))) ** 5
    )
    nasolabial = g((a - 0.016 - 0.49 * (1.593 - z)) / 0.0027) * g((z - 1.579) / 0.016) * front
    marks = 0.066 * crinkles + 0.082 * nasolabial + 0.11 * crease
    base *= (
        1
        + 0.033 * variation
        + 0.02 * grain
        + 0.015 * pores
        - 0.31 * orbit
        - 0.4 * lid
        + 0.15 * scar
        - 0.16 * lip
        - marks
    )[..., None]
    base = base * (1 - dark[..., None]) + np.array([0.064, 0.040, 0.029], dtype="f") * dark[..., None]
    nm = source("face_n")
    dy, dx = np.gradient(0.026 * pores - 0.7 * marks)
    nm[:, :, 0] -= dx
    nm[:, :, 1] += dy
    nm[:, :, :2] += rng.standard_normal((N, N, 2), dtype="f") * (0.016 + 0.05 * dark)[..., None]
    rough = source("face_rough")[:, :, 0] * 0.37 + 0.324 + 0.17 * dark + 0.026 * pores
    maps("face", base, nm, rough, 1 - 0.42 * orbit - 0.32 * shadow - 0.49 * hair)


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


def canvas(shirt, tailored=False):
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
        if tailored:
            press = stamp(x, z, 0.075, 1.352, 0.064, 0.013, "INMATE") + stamp(
                x, z, 0.075, 1.333, 0.061, 0.014, "42873"
            )
        back = stamp(-x, z, 0, 1.352, 0.245, 0.058, "INMATE") + stamp(-x, z, 0, 1.282, 0.147, 0.042, "42873")
        ink = np.where(front, press, back) * sat(0.94 + 0.085 * grain + 0.14 * noise(250))
        seam = np.minimum(abs(z - 0.972), np.where(front, abs(a - 0.012), 1))
        seam = np.minimum(seam, abs(a - 0.152 - 0.28 * (z - 1.358)) + (z < 1.266))
        cuff = abs(a * 0.72 - z * 0.69 + 0.658)
        seam = np.minimum(seam, np.where(a > 0.21, cuff, 1))
        shadow = 0.33 * g((z - 1.48) / 0.046) + 0.21 * g((a - 0.179) / 0.025) * g((z - 1.32) / 0.11)
        tint = [0.713, 0.267, 0.114]
    else:
        seam = np.minimum(abs(f + 0.047) * sat((0.19 - a) * 40) + sat((0.17 - a) * 50), abs(z - 0.145))
        shadow = 0.38 * sat((z - 0.86) / 0.095) + 0.21 * g((z - 0.16) / 0.05)
        ink = 0
        tint = [0.66, 0.247, 0.086]
    thread = g((seam - 0.003) / 0.00073)
    groove = g(seam / 0.0014)
    dye += 0.19 * thread - 0.20 * groove + 0.06 * g((seam - 0.006) / 0.005) - shadow
    if tailored:
        # Cotton twill. Keep worn pigment in the valleys. Fine structure
        # is mipmapped along with the normal and roughness maps.
        ii, jj = np.ogrid[:N, :N]
        twill = np.sin(1.7 * (ii + jj) + 0.08 * noise(118)).astype("f")
        warp = np.sin(2.8 * jj + noise(48) * 0.63).astype("f")
        nap = 0.028 * twill + 0.018 * warp
        dye += nap + 0.035 * noise(178) + 0.021 * noise(31)
        dye -= 0.08 * sat(0.56 + 0.35 * noise(49)) * g((z - (0.992 if shirt else 0.16)) / 0.06)
        if shirt:
            dye -= 0.16 * g((z - 1.45) / 0.055) * g(x / 0.088)
            dye -= 0.18 * g((a - 0.198) / 0.034) * g((z - 1.303) / 0.061)
        ink = ink * sat(0.87 + grain * 0.075 + nap * 1.8 + 0.036 * noise(137))
        tint = [0.665, 0.235, 0.093] if shirt else [0.612, 0.212, 0.085]
    rgb = np.asarray(tint, dtype="f") * (1 + dye - ink * 0.89)[..., None]
    nm = source("fabric_n", 512)
    nm = (np.tile(nm, (4, 4, 1)) - 0.5) * [0.046, 0.046, 0.93] + 0.5
    height = 0.29 * thread - 0.55 * groove + dye * 0.6
    if tailored:
        height += nap * 1.15
    dy, dx = np.gradient(height)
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


def fibers():
    """Root-to-tip mask. Eight variations; last four for cropped hair and brows."""
    random = np.random.default_rng(940427)
    y, x = np.mgrid[0:1:1024j, -1:1:128j].astype("f")
    tiles = []
    for idx in range(8):
        alpha = np.zeros_like(x)
        albedo = np.zeros_like(x)
        for _ in range([60, 56, 50, 42, 28, 22, 18, 12][idx]):
            spread = random.normal(0, 0.34)
            wave = random.uniform(-0.12, 0.12) * np.sin(y * random.uniform(3, 8))
            center = spread * (0.80 + 0.15 * np.sin(3.14 * y)) + wave + random.uniform(-0.19, 0.19) * y
            radius = random.uniform(0.017, 0.047) if idx < 4 else random.uniform(0.035, 0.072)
            t = y / random.uniform(0.55, 0.993)
            strand = sat(1.4 - np.abs(center - x) / (radius * (1 - 0.74 * sat(t) ** 4)))
            strand *= sat((1 - t) * 18) * sat(y * 26) * sat((0.97 - abs(x)) * 8)
            albedo = np.where(strand > alpha, random.uniform(0.61, 1.20), albedo)
            alpha = np.maximum(strand, alpha)
        color = np.where(alpha > 0.03, albedo, 0.79) * (0.56 + 0.59 * y)
        tiles.append(np.stack((color * 0.148, color * 0.111, color * 0.085, sat(alpha * 1.75)), -1))
    write("hair", "color", np.concatenate(tiles, axis=1))


def trim(tailored=False):
    # UVs on the placket and both folded collar points are alike. Two rows
    # of lock stitches follow the long sides with a little dyed puckering.
    h, w = 1024, 512
    yy, xx = np.mgrid[0:1:1024j, 0:1:512j]
    edge = np.minimum(xx, 1 - xx)
    distance = np.minimum(edge, (1 - yy) * 1.8)
    stitches = g((edge - 0.045) / 0.008) * sat(0.67 + np.sin(yy * 2 * np.pi * 52))
    shade = 0.33 * np.exp(-distance * 42) + 0.21 * g((yy - 0.008) / 0.1)
    grain = rng.standard_normal((h, w), dtype="f")
    dye = (
        1
        - shade
        + 0.21 * stitches
        + 0.046 * grain
        + 0.053 * noise(35, 1024)[:, :512]
        - 0.095 * g((edge - 0.052) / 0.026)
    )
    if tailored:
        # Two needles. Seam direction follows the folded outer edge.
        x = xx * w
        y = yy * h
        stitches = (g((edge - 0.045) / 0.006) + 0.67 * g((edge - 0.064) / 0.005)) * sat(
            0.59 + 1.3 * np.cos(2 * np.pi * y / 8)
        )
        nap = 0.034 * np.sin((x + y) * 1.57 + 0.15 * grain) + 0.014 * np.sin(2.42 * x)
        dye += 0.32 * stitches + 0.028 * noise(127, 1024)[:, :512] + nap - 0.12 * g((edge - 0.056) / 0.024)
        grain = grain + 1.5 * nap
        shade = shade + 0.14 * g((edge - 0.045) / 0.011)
    rgb = dye[..., None] * ([0.667, 0.231, 0.091] if tailored else [0.704, 0.242, 0.102])
    dy, dx = np.gradient(stitches * 0.44 + grain * 0.028 - 0.42 * shade)
    normal = np.stack((0.5 - dx, 0.5 + dy, np.ones_like(dye)), axis=-1)
    maps("trim", rgb, normal, 0.788 + 0.035 * grain, 1 - shade * 0.95)


def forearms():
    # Sun-exposed skin, warm uneven pigmentation and fine pores on the
    # original skin UVs. This affects the hands as well as the arms.
    grain = noise(N)
    tan = noise(46) * 0.035 + noise(230) * 0.021
    pore = gaussian_filter(grain, 0.65)
    marks = sat((noise(526) - 1.83) * 1.8) * 0.16
    pigment = (1 + tan + grain * 0.021 + 0.036 * pore - marks)[..., None]
    rgb = source("body_bc") * [1, 0.886, 0.809] * pigment
    nm = source("body_n")
    dy, dx = np.gradient(pore * 0.093 + marks * 0.52)
    nm[:, :, 0] -= dx
    nm[:, :, 1] += dy
    maps("body", rgb, nm, source("body_rough")[:, :, 0] * 0.36 + 0.33 + 0.05 * pore)


if __name__ == "__main__" and sys.argv[1:] == ["uniform"]:
    OUT = OUT / "v6"
    OUT.mkdir(exist_ok=True)
    forearms()
    canvas(True, True)
    canvas(False, True)
    trim(True)
elif __name__ == "__main__":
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
    fibers()
    trim()
