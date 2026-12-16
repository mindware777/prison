"""Tiling PBR sets and painted signs for the prison's buildings.

Derived from Poly Haven's CC0 4K scans (see tools/fetch_assets.py) plus
procedural layers. Writes assets/custom/building/<name>_{color,normal,orm}.png:
color is sRGB, normal is OpenGL tangent space, ORM is linear (R occlusion,
G roughness, B metalness). Every tiling set wraps seamlessly; the game maps
them with world-anchored UVs (src/arch.rs gives the meters per repeat).

Signs (`sign_*`) are RGBA paint layers for alpha-cutout decals.

    python3 tools/building/materials.py          # everything
    python3 tools/building/materials.py tile     # one set

Needs numpy and Pillow.
"""

import sys
import zlib
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "assets/polyhaven/textures"
OUT = ROOT / "assets/custom/building"
N = 2048
ORM_N = 1024


# --- helpers ---------------------------------------------------------------


def rng(seed):
    return np.random.default_rng(seed)


def pnoise(scale, seed, stretch=(1.0, 1.0), n=N):
    """Seamless (periodic) noise, features about `scale` pixels wide. Zero
    mean, unit deviation. `stretch` elongates features along (u, v)."""
    w = rng(seed).standard_normal((n, n))
    f = np.fft.fftfreq(n) * n
    fx, fy = f[None, :] * stretch[0], f[:, None] * stretch[1]
    k = np.sqrt(fx * fx + fy * fy) * scale / n
    out = np.real(np.fft.ifft2(np.fft.fft2(w) * np.exp(-(k**2) * 2.0)))
    return ((out - out.mean()) / (out.std() + 1e-9)).astype("f")


def fbm(scale, seed, octaves=4, stretch=(1.0, 1.0), n=N):
    total, amp, norm = 0, 1.0, 0
    for i in range(octaves):
        total = total + pnoise(scale / 2**i, seed + i * 17, stretch, n) * amp
        norm += amp
        amp *= 0.55
    return total / norm


def source(name, kind):
    path = SRC / name / f"{name}_{kind}_4k.jpg"
    im = Image.open(path).convert("RGB").resize((N, N), Image.Resampling.LANCZOS)
    return np.asarray(im, dtype="f") / 255


def sat(a):
    return np.clip(a, 0, 1)


def lum(rgb):
    return rgb @ np.array([0.2126, 0.7152, 0.0722], dtype="f")


def blend(a, b, t):
    return a + (b - a) * sat(t)[..., None]


def tint(detail, color, amount=1.0):
    """Paint `color` (sRGB) modulated by a detail map with mean 1."""
    d = 1 + (detail / detail.mean() - 1) * amount
    return np.asarray(color, dtype="f") * d[..., None]


def height_normal(height, base=None, strength=1.0):
    """Tangent normal from a height map (pixels), optionally on top of a
    source normal map (0..1 encoded). Matches tools/blender/window_maps.py."""
    dy, dx = np.gradient(np.pad(height, 1, mode="wrap"))
    dx, dy = dx[1:-1, 1:-1], dy[1:-1, 1:-1]
    nm = np.stack([-dx * strength, dy * strength, np.ones_like(dx)], axis=2)
    if base is not None:
        nm[:, :, :2] += base[:, :, :2] * 2 - 1
    nm /= np.linalg.norm(nm, axis=2)[..., None]
    return 0.5 + 0.5 * nm


def flatten(normal, k):
    """Scales the bumps of an encoded normal map by `k`."""
    nm = normal * 2 - 1
    nm[:, :, :2] *= k
    nm /= np.linalg.norm(nm, axis=2)[..., None]
    return 0.5 + 0.5 * nm


def save(key, color, normal, ao, rough, metal, size=N, orm_size=ORM_N):
    OUT.mkdir(parents=True, exist_ok=True)

    def write(kind, data, size):
        im = Image.fromarray((sat(data) * 255 + 0.5).astype("uint8"))
        if size != im.width:
            im = im.resize((size, size), Image.Resampling.LANCZOS)
        im.save(OUT / f"{key}_{kind}.png", compress_level=2)

    shape = color.shape[:2]
    orm = np.stack([np.broadcast_to(ao, shape), np.broadcast_to(rough, shape), np.broadcast_to(metal, shape)], axis=2)
    write("color", color, size)
    write("normal", normal, size)
    write("orm", orm, orm_size)
    print("wrote", key)


# --- sets -------------------------------------------------------------------


def wall_paint():
    """Concrete block under several coats of institutional cream paint."""
    diff = source("concrete_block_wall", "diff")
    d = lum(diff)
    grime = fbm(300, 1)
    chips = sat((pnoise(6, 2) + 0.6 * pnoise(40, 3) - 2.35) * 3)
    color = tint(d, (0.80, 0.765, 0.69), 0.45) * (1 - 0.05 * grime)[..., None]
    color = blend(color, diff * 0.85, chips)
    normal = flatten(source("concrete_block_wall", "nor_gl"), 0.55)
    normal = height_normal(-chips * 1.2, normal)
    rough = 0.62 + 0.06 * grime + 0.2 * chips
    save("wall_paint", color, normal, source("concrete_block_wall", "ao")[:, :, 0], rough, 0)


def wall_band():
    """Glossy dark enamel wainscot over block, scuffed by carts and shoes."""
    diff = source("concrete_block_wall", "diff")
    d = lum(diff)
    scuff = sat((pnoise(3, 5, (6, 1)) + 0.7 * pnoise(60, 6) - 2.1) * 2.5)
    color = tint(d, (0.20, 0.27, 0.26), 0.35)
    color = blend(color, np.array([0.55, 0.55, 0.5], dtype="f") * d[..., None], scuff * 0.8)
    normal = flatten(source("concrete_block_wall", "nor_gl"), 0.45)
    rough = 0.3 + 0.08 * fbm(200, 7) + 0.35 * scuff
    save("wall_band", color, normal, source("concrete_block_wall", "ao")[:, :, 0], rough, 0)


def floor_polished():
    """Sealed, polished concrete: dark, mottled, with a wet-looking sheen."""
    diff = source("concrete_floor", "diff")
    d = lum(diff)
    mottle = fbm(500, 11)
    color = tint(d, (0.42, 0.42, 0.40), 0.7) * (1 + 0.08 * mottle)[..., None]
    wear = sat(fbm(700, 12) * 0.8 + 0.2)
    rough = 0.16 + 0.12 * wear + 0.06 * pnoise(12, 13)
    normal = flatten(source("concrete_floor", "nor_gl"), 0.35)
    save("floor_polished", color, normal, source("concrete_floor", "ao")[:, :, 0], rough, 0)


def floor_cell():
    color = source("dirty_concrete", "diff") * 0.95
    rough = source("dirty_concrete", "rough")[:, :, 0] * 0.9 + 0.05
    save("floor_cell", color, source("dirty_concrete", "nor_gl"), source("dirty_concrete", "ao")[:, :, 0], rough, 0)


def ceiling():
    diff = source("concrete", "diff")
    color = tint(lum(diff), (0.72, 0.71, 0.68), 0.6)
    save("ceiling", color, flatten(source("concrete", "nor_gl"), 0.6), source("concrete", "ao")[:, :, 0], 0.86, 0)


def steel_paint():
    """Gray-blue enamel on steel with chipped edges showing rust."""
    rust = source("rusty_metal", "diff")
    patina = fbm(260, 21)
    chips = sat((pnoise(5, 22) * 0.7 + pnoise(30, 23) * 0.5 + 0.3 * patina - 1.75) * 4)
    base = np.array([0.30, 0.35, 0.37], dtype="f") * (1 + 0.06 * patina)[..., None]
    color = blend(base, rust * 0.8, chips)
    normal = height_normal(-chips * 2.0 + 0.15 * pnoise(2, 24))
    rough = 0.38 + 0.05 * patina + 0.35 * chips
    save("steel_paint", color, normal, 1.0, rough, chips * 0.6)


def stainless():
    """Brushed stainless: streaks along U, fingerprints and water marks."""
    brush = pnoise(1.5, 31, (0.02, 1.0)) * 0.6 + pnoise(8, 32, (0.05, 1.0)) * 0.4
    smudge = sat(fbm(220, 33) * 0.7 + 0.1)
    color = np.full((N, N, 3), 0.66, dtype="f") * (1 + 0.035 * brush)[..., None]
    color *= (1 - 0.06 * smudge)[..., None]
    rough = 0.24 + 0.05 * brush + 0.14 * smudge
    normal = height_normal(brush * 0.35)
    save("stainless", color, normal, 1.0, rough, 1.0)


def rust():
    s = "rusty_metal"
    save("rust", source(s, "diff"), source(s, "nor_gl"), source(s, "ao")[:, :, 0], source(s, "rough")[:, :, 0], 0.55)


def grate():
    s = "metal_grate_rusty"
    color = source(s, "diff")
    save("grate", color, source(s, "nor_gl"), source(s, "ao")[:, :, 0], source(s, "rough")[:, :, 0], 0.7)


def tile():
    """15 cm white glazed tiles (eight per repeat), stained grout."""
    per = 8
    px = N // per
    y, x = np.mgrid[0:N, 0:N]
    gu, gv = x % px, y % px
    edge = np.minimum(np.minimum(gu, px - 1 - gu), np.minimum(gv, px - 1 - gv)).astype("f")
    grout = sat(1 - (edge - 3) / 2)
    bevel = sat(edge / 10)
    cell = (x // px) + (y // px) * per
    shade = rng(41).uniform(-0.035, 0.035, per * per)[cell]
    dirt = sat(fbm(300, 42) * 0.5 + 0.35)
    glaze = np.array([0.88, 0.89, 0.86], dtype="f") * (1 + shade)[..., None]
    grout_c = np.array([0.55, 0.53, 0.48], dtype="f") * (1 - 0.35 * dirt)[..., None]
    color = blend(glaze * (1 - 0.05 * dirt)[..., None], grout_c, grout)
    height = bevel * 2.5 - grout * 2.0 + 0.04 * pnoise(30, 43)
    rough = 0.12 + 0.08 * dirt + 0.75 * grout
    save("tile", color, height_normal(height), 1 - 0.4 * grout, rough, 0)


def brick():
    s = "brick_4"
    color = source(s, "diff") * 0.92
    save("brick", color, source(s, "nor_gl"), source(s, "ao")[:, :, 0], source(s, "rough")[:, :, 0], 0)


def concrete_ext():
    """Cast concrete outside: rain streaks running down (along V)."""
    diff = source("concrete", "diff")
    streak = sat(pnoise(6, 51, (1.0, 0.04)) * 0.6 + fbm(400, 52) * 0.5 + 0.2)
    color = tint(lum(diff), (0.62, 0.60, 0.56), 0.8) * (1 - 0.22 * streak)[..., None]
    rough = 0.8 + 0.1 * streak
    save("concrete_ext", color, source("concrete", "nor_gl"), source("concrete", "ao")[:, :, 0], rough, 0)


def asphalt():
    s = "asphalt_01"
    save("asphalt", source(s, "diff"), source(s, "nor_gl"), source(s, "ao")[:, :, 0], source(s, "rough")[:, :, 0], 0)


def grass():
    """Dry, mown institutional lawn: blades as streaky noise over patchy
    soil, sun-bleached clumps (procedural, no scan). One repeat = 6 m."""
    blades = pnoise(1.2, 41, (1.0, 4.0)) * 0.6 + pnoise(2.5, 42, (4.0, 1.0)) * 0.4
    clumps = fbm(160, 43)
    bare = sat((fbm(90, 44) - 0.9) * 1.6)
    green = np.array([0.24, 0.31, 0.12], dtype="f")
    straw = np.array([0.46, 0.42, 0.24], dtype="f")
    soil = np.array([0.34, 0.27, 0.19], dtype="f")
    t = sat(0.5 + 0.35 * clumps + 0.15 * blades)
    color = green[None, None, :] * (1 - t[..., None]) + straw[None, None, :] * t[..., None]
    color = color * (1 + 0.18 * blades)[..., None]
    color = blend(color, soil[None, None, :] * (1 + 0.1 * pnoise(3, 45))[..., None], bare)
    normal = height_normal(blades * 1.5 * (1 - bare) + pnoise(4, 46) * 0.5 * bare, strength=0.6)
    ao = 0.8 + 0.2 * sat(0.5 + 0.5 * blades)
    save("grass", color, normal, ao, 0.92, 0)


def fabric():
    """Cotton twill, neutral light gray (tinted in the game: linen,
    jumpsuits, canvas). One repeat = 0.5 m: 256 threads each way."""
    per = 256
    px = N / per
    y, x = np.mgrid[0:N, 0:N].astype("f")
    # Twill: warp over two, under two, stepping one thread per row.
    tu, tv = (x / px) % 1.0, (y / px) % 1.0
    iu, iv = (x // px).astype(int), (y // px).astype(int)
    warp_up = ((iu + iv) % 4) < 2
    ridge_u = np.sin(np.pi * tu) ** 0.6
    ridge_v = np.sin(np.pi * tv) ** 0.6
    height = np.where(warp_up, ridge_u, ridge_v)
    slub = pnoise(3, 61, (0.08, 1.0)) * 0.5 + pnoise(3, 62, (1.0, 0.08)) * 0.5
    wear = sat(fbm(200, 63) * 0.5 + 0.3)
    color = np.full((N, N, 3), 0.8, dtype="f") * (0.86 + 0.14 * height + 0.04 * slub)[..., None]
    color *= (1 - 0.1 * wear)[..., None]
    normal = height_normal(height * 2.0 + 0.3 * slub, strength=0.9)
    save("fabric", color, normal, 0.85 + 0.15 * height, 0.9 - 0.05 * wear, 0)


def wood():
    """Worn hardwood slats with old varnish, grain along U, neutral tan.
    One repeat = 1 m."""
    # (Features along U: a small V stretch keeps them thin across.)
    grain = pnoise(500, 71, (1.0, 0.03)) * 0.6 + pnoise(1400, 72, (1.0, 0.02)) * 0.4
    fibre = pnoise(60, 73, (1.0, 0.03))
    rings = np.sin(grain * 7.0) * 0.5 + 0.5
    knots = sat((pnoise(40, 74) - 3.0) * 2)
    wear = sat(fbm(150, 75) * 0.6 + 0.25)
    base = np.array([0.52, 0.36, 0.22], dtype="f")
    color = base * (0.72 + 0.28 * rings + 0.04 * fibre)[..., None] * (1 - 0.45 * knots)[..., None]
    color = blend(color, color * 1.18, wear * 0.6)
    normal = height_normal(rings * 0.8 - knots * 2 + fibre * 0.3, strength=0.7)
    save("wood", color, normal, 1.0, 0.55 + 0.25 * wear, 0)


def plastic():
    """Injection-moulded plastic with scuffs, neutral light gray (tinted:
    trays, cups, drums, buckets). One repeat = 0.5 m."""
    peel = pnoise(1.2, 81) * 0.5
    scratch = sat((pnoise(0.8, 82, (0.01, 1.0)) - 2.4) * 3) + sat((pnoise(0.8, 83, (1.0, 0.01)) - 2.4) * 3)
    smudge = sat(fbm(180, 84) * 0.6 + 0.2)
    color = np.full((N, N, 3), 0.8, dtype="f") * (1 - 0.06 * smudge - 0.05 * scratch)[..., None]
    normal = height_normal(peel * 0.4 - scratch * 0.8, strength=0.6)
    save("plastic", color, normal, 1.0, 0.32 + 0.2 * smudge + 0.3 * scratch, 0)


# --- food (tools/blender/props.py: mess trays, steam tables) ----------------
#
# Small repeats (5-15 cm), 1024 px. Real food reads as food through its
# micro-surface and its gloss: lumps and pits in the mash, granules in the
# meat, a wet sheen with fat droplets on sauces. `food_wet` and
# `food_skin` are neutral and tinted per food in the game.

FN = 1024


def food_mash():
    """Mashed potato: soft lumps, fork-dragged ridges, air pits, a few
    flecks of skin. One repeat = 0.15 m."""
    lumps = fbm(70, 201, 4, n=FN)
    ridges = pnoise(9, 202, (1.0, 0.25), FN)
    grain = pnoise(1.6, 203, n=FN)
    pits = sat((pnoise(5, 204, n=FN) - 1.9) * 2.5)
    flecks = sat((pnoise(1.4, 205, n=FN) - 3.4) * 3)
    butter = sat(fbm(160, 206, 3, n=FN) * 0.7)
    height = lumps * 2.0 + ridges * 0.12 + grain * 0.1 - pits * 1.2
    color = np.array([0.92, 0.87, 0.7], dtype="f") * (0.96 + 0.03 * lumps + 0.01 * grain - 0.06 * pits)[..., None]
    color = blend(color, np.array([0.95, 0.85, 0.52], dtype="f"), butter * 0.5)
    color = blend(color, np.array([0.45, 0.36, 0.22], dtype="f"), flecks)
    normal = height_normal(height, strength=1.6)
    save("food_mash", color, normal, 1 - 0.35 * pits - 0.08 * sat(-lumps), 0.62 - 0.12 * butter + 0.1 * sat(lumps), 0, FN, FN)


def food_meat():
    """Salisbury patty, seared: fine ground-meat grain, browned crust with
    darker grill-side patches, wet fat sheen. One repeat = 0.12 m."""
    gran = pnoise(5, 211, n=FN) + 0.4 * pnoise(2, 212, n=FN)
    crev = sat(-gran * 0.6 - 0.6)
    sear = sat(fbm(140, 213, 3, n=FN) * 0.8 + 0.3)
    char = sat((fbm(70, 214, 3, n=FN) - 1.1) * 2)
    fat = sat((pnoise(8, 215, n=FN) - 1.5) * 2)
    color = np.array([0.5, 0.36, 0.27], dtype="f") * (0.94 + 0.06 * gran)[..., None]
    color = blend(color, np.array([0.34, 0.21, 0.13], dtype="f"), sear * 0.85)
    color = blend(color, np.array([0.14, 0.08, 0.05], dtype="f"), char * 0.7)
    color = blend(color, np.array([0.55, 0.42, 0.3], dtype="f"), fat * 0.35)
    color *= (1 - 0.3 * crev)[..., None]
    normal = height_normal(gran * 0.8 + fbm(40, 216, 3, n=FN) * 1.5 - char * 0.4, strength=1.0)
    save("food_meat", color, normal, 1 - 0.35 * crev, 0.45 - 0.2 * fat - 0.1 * crev + 0.15 * char, 0, FN, FN)


def food_wet():
    """Sauce, gravy, jello: neutral, glossy, with slow thickness bands,
    fat droplets and tiny bubbles. One repeat = 0.15 m."""
    thick = fbm(140, 221, 3, n=FN)
    ripple = pnoise(30, 222, (1.0, 0.4), FN)
    drops = sat((pnoise(4, 223, n=FN) - 2.3) * 3)
    bubbles = sat((pnoise(1.5, 224, n=FN) - 3.0) * 4)
    color = np.full((FN, FN, 3), 0.8, dtype="f") * (0.9 + 0.1 * thick + 0.25 * drops + 0.1 * bubbles)[..., None]
    normal = height_normal(thick * 0.6 + ripple * 0.25 + drops * 1.5 + bubbles * 1.2, strength=0.8)
    save("food_wet", color, normal, 1.0, 0.2 - 0.1 * drops + 0.05 * sat(-thick), 0, FN, FN)


def food_skin():
    """Vegetable skin (peas, corn, carrot, beans): neutral, satin, faint
    wrinkles and mottling. One repeat = 0.05 m."""
    mottle = fbm(90, 231, 3, n=FN)
    wrinkle = pnoise(26, 232, (1.0, 0.3), FN) * 0.6 + pnoise(12, 233, (0.3, 1.0), FN) * 0.4
    speck = sat((pnoise(1.2, 234, n=FN) - 2.6) * 3)
    color = np.full((FN, FN, 3), 0.8, dtype="f") * (0.92 + 0.08 * mottle - 0.15 * speck)[..., None]
    normal = height_normal(wrinkle * 0.7 + mottle * 0.3, strength=0.9)
    save("food_skin", color, normal, 1.0, 0.36 + 0.08 * mottle, 0, FN, FN)


def scans():
    """Poly Haven food scans (tools/fetch_assets.py) as game map sets:
    scan_apple, scan_bun (meshes come in through tools/blender/props.py)."""
    base = ROOT / "assets/polyhaven/models"

    def img(model, kind, ch=None):
        im = Image.open(base / model / "textures" / f"{model}_{kind}_2k.jpg").convert("RGB").resize((FN, FN), Image.Resampling.LANCZOS)
        a = np.asarray(im, dtype="f") / 255
        return a if ch is None else a[:, :, ch]

    save("scan_apple", img("food_apple_01", "diff"), img("food_apple_01", "nor_gl"), 1.0, img("food_apple_01", "rough", 0), 0, FN, FN)
    arm = img("hamburger_buns", "arm")
    save("scan_bun", img("hamburger_buns", "diff"), img("hamburger_buns", "nor_gl"), arm[:, :, 0], arm[:, :, 1], 0, FN, FN)


FOOD = [food_mash, food_meat, food_wet, food_skin, scans]

SETS = [wall_paint, wall_band, floor_polished, floor_cell, ceiling, steel_paint, stainless, rust, grate, tile, brick, concrete_ext, asphalt, grass, fabric, wood, plastic] + FOOD


# --- signs ------------------------------------------------------------------
#
# The renderer has no alpha blending, so painted signs are full PBR sets:
# the wall_paint set tiled over a tile-aligned wall rectangle with the paint
# composited on top. src/arch.rs maps the sign quad with the wall's own world
# UVs (shifted to the rectangle), so its edges vanish into the wall.

FONT = "/usr/share/fonts/truetype/liberation/LiberationSansNarrow-Bold.ttf"
WALL_TILE = 2.0  # meters per wall_paint repeat (src/arch.rs WALL_TILE)
PX = 1024  # sign pixels per wall tile
INK = (0.11, 0.11, 0.105)

# key, rectangle (width, height) in meters, mirrored (the wall's U axis runs
# right-to-left for the viewer), lines, paint, letter height in meters,
# letter spacing (fraction of height), text center offset from the
# rectangle center in meters (right, down as seen).
SIGNS = [
    ("sign_block09", (8, 2), True, ["BLOCK 09"], INK, 1.0, 0.08, (0, 0)),
    ("sign_discipline", (8, 2), True, ['"DISCIPLINE', 'BUILDS FREEDOM"'], INK, 0.5, 0.06, (0, 0.1)),
    ("sign_mess", (8, 2), True, ["MESS HALL"], INK, 0.62, 0.08, (0, -0.15)),
    ("sign_laundry", (8, 2), True, ["LAUNDRY"], INK, 0.62, 0.08, (0, -0.2)),
    ("sign_kitchen", (2, 2), True, ["KITCHEN", "STAFF ONLY"], (0.5, 0.07, 0.05), 0.16, 0.05, (0.05, 0.1)),
]


def text_mask(w, h, lines, size, spacing, center):
    """Letter coverage (0..1) with the text block centered at `center`."""
    font = ImageFont.truetype(FONT, size)
    gap = spacing * size
    widths = [sum(font.getlength(c) + gap for c in line) - gap for line in lines]
    asc, desc = font.getmetrics()
    line_h = size * 1.15
    mask = Image.new("L", (w, h))
    d = ImageDraw.Draw(mask)
    y = center[1] - line_h * len(lines) / 2 + (line_h - asc) / 2
    for line, lw in zip(lines, widths):
        x = center[0] - lw / 2
        for c in line:
            d.text((x, y), c, font=font, fill=255)
            x += font.getlength(c) + gap
        y += line_h
    return np.asarray(mask.filter(ImageFilter.GaussianBlur(1.0)), dtype="f") / 255


def worn(a, seed, w, h):
    """Paint thinned by the wall's texture and a few flaked specks."""
    r = rng(seed)
    wear = r.standard_normal((h // 16 + 1, w // 16 + 1)).astype("f")
    wear = np.asarray(Image.fromarray(wear).resize((w, h), Image.Resampling.BICUBIC))
    speck = r.standard_normal((h, w)).astype("f")
    return a * sat(1.4 + 0.45 * wear - sat(speck - 2.2) * 1.5), wear


def wall_tiles(kind, w, h):
    im = Image.open(OUT / f"wall_paint_{kind}.png").convert("RGB").resize((PX, PX), Image.Resampling.LANCZOS)
    t = np.asarray(im, dtype="f") / 255
    return np.tile(t, (h // PX + 1, w // PX + 1, 1))[:h, :w]


def sign(key, size_m, mirror, lines, paint, letter_m, spacing, offset):
    px_m = PX / WALL_TILE
    w, h = int(size_m[0] * px_m), int(size_m[1] * px_m)
    center = (w / 2 + offset[0] * px_m, h / 2 + offset[1] * px_m)
    a = text_mask(w, h, lines, int(letter_m * px_m / 0.72), spacing, center)
    if mirror:
        a = a[:, ::-1]
    a, wear = worn(a, zlib.crc32(key.encode()), w, h)
    color = wall_tiles("color", w, h)
    normal = wall_tiles("normal", w, h)
    orm = wall_tiles("orm", w, h)
    # Paint sits on the wall: it keeps the wall's shading, darkened by the
    # pores it filled (lower color variance).
    ink = np.asarray(paint, dtype="f") * (0.9 + 0.2 * lum(color) / lum(color).mean())[..., None]
    ink *= (1 + 0.05 * wear)[..., None]
    color = blend(color, ink, a)
    normal = blend(normal, flatten(normal, 0.6), a)
    orm[:, :, 1] = orm[:, :, 1] + (0.42 - orm[:, :, 1]) * a
    OUT.mkdir(parents=True, exist_ok=True)
    for kind, data in [("color", color), ("normal", normal), ("orm", orm)]:
        Image.fromarray((sat(data) * 255 + 0.5).astype("uint8")).save(OUT / f"{key}_{kind}.png", compress_level=2)
    print("wrote", key, f"{w}x{h}")


def plate():
    """Enamel warning plate for the yard fence: yellow, black letters,
    bolt heads, rust bleeding from the bolts. 1.2 x 0.6 m."""
    w, h = 1536, 768
    key = "sign_yard"
    y, x = np.mgrid[0:h, 0:w].astype("f")
    border = np.minimum(np.minimum(x, w - 1 - x), np.minimum(y, h - 1 - y))
    frame = sat((118 - border) / 3) * sat((border - 104) / 3)
    a = text_mask(w, h, ["NO INMATES", "BEYOND THIS LINE"], 150, 0.03, (w / 2, h / 2))
    a = sat(a + frame)
    rust_m = np.zeros((h, w), dtype="f")
    bolts = np.zeros((h, w), dtype="f")
    for bx, by in [(70, 70), (w - 71, 70), (70, h - 71), (w - 71, h - 71)]:
        d = np.hypot(x - bx, y - by)
        bolts = np.maximum(bolts, sat((16 - d) / 2))
        run = sat(1 - np.abs(x - bx) / (10 + (y - by).clip(0) * 0.05)) * sat(1 - (y - by) / 260) * (y > by)
        rust_m = np.maximum(rust_m, run * 0.7)
    noise = (pnoise(4, 61, n=max(w, h))[:h, :w] * 0.5 + 0.5)
    rust_m = sat(rust_m * (0.5 + noise) + sat(fbm(120, 62)[:h, :w] - 1.6))
    yellow = np.array([0.78, 0.6, 0.05], dtype="f") * (1 + 0.05 * fbm(200, 63)[:h, :w])[..., None]
    color = blend(yellow, np.array([0.06, 0.055, 0.05], dtype="f"), a)
    color = blend(color, np.array([0.36, 0.17, 0.07], dtype="f"), rust_m * 0.85)
    color = blend(color, np.array([0.45, 0.45, 0.43], dtype="f"), bolts)
    height = bolts * 3 + sat((border - 6) / 4) * 1.5 - rust_m * 0.3
    normal = height_normal(height, strength=1.5)
    rough = 0.35 + 0.4 * rust_m + 0.05 * a
    orm = np.stack([np.ones_like(rough), rough, bolts * 0.8], axis=2)
    for kind, data in [("color", color), ("normal", normal), ("orm", orm)]:
        Image.fromarray((sat(data) * 255 + 0.5).astype("uint8")).save(OUT / f"{key}_{kind}.png", compress_level=2)
    print("wrote", key)


def signs():
    for s in SIGNS:
        sign(*s)
    plate()


if __name__ == "__main__":
    want = set(sys.argv[1:])
    for f in SETS + [signs]:
        if not want or f.__name__ in want:
            f()
