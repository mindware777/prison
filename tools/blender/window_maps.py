"""Build CC0-derived texture sets for Cycles and ATLAS. Requires numpy and Pillow."""

from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

assets = Path(__file__).resolve().parents[2] / "assets"
out = assets / "custom/cell_window"
out.mkdir(exist_ok=True, parents=True)
rng = np.random.default_rng(909)
N = 2048
u = np.arange(N, dtype="f")[None, :] / N
v = 1 - u.T


def noise(freq, vertical=None):
    a = rng.standard_normal((vertical or freq, freq), dtype="f")
    return np.asarray(Image.fromarray(a).resize((N, N), Image.Resampling.BICUBIC))


def source(name, kind, crop=None):
    path = assets / "polyhaven/textures" / name / f"{name}_{kind}_4k.jpg"
    im = Image.open(path)
    if crop:
        im = im.crop(crop)
    return np.asarray(im.convert("RGB").resize((N, N)), dtype="f") / 255


def sat(a):
    return np.clip(a, 0, 1)


def blend(a, b, t):
    return a + (b - a) * sat(t)[..., None]


def save(key, rgb, height, rough, metal, normal=None):
    dy, dx = np.gradient(height)
    nm = np.stack([-dx, dy, np.ones_like(dx)], axis=2)
    if normal is not None:
        nm[:, :, :2] += normal[:, :, :2] * 2 - 1
    nm /= np.linalg.norm(nm, axis=2)[..., None]
    orm = np.stack([np.ones_like(dx), rough, np.broadcast_to(metal, dx.shape)], axis=2)
    for kind, data in [("color", rgb), ("normal", 0.5 + 0.5 * nm), ("orm", orm)]:
        Image.fromarray((sat(data) * 255 + 0.5).astype("uint8")).save(out / f"{key}_{kind}.png", compress_level=2)


def enamel():
    # UV charts. Rods, angle sections and fasteners above the three horizontal strips.
    dz = np.minimum(abs(v - 0.36), np.minimum(abs(v - 0.646), abs(v - 0.932)))
    seams = np.exp(-dz * 72)
    band = (v - 0.06 + 0.055) % 0.11 - 0.055
    edges = np.where(v < 0.333, np.exp(-abs(abs(band) - 0.013) * 510), 0)
    ends = np.where(v < 0.333, np.exp(-abs(abs(u - 0.50) - 0.36) * 70), seams)
    grain = noise(N)
    patina = noise(12) * 0.52 + noise(45) * 0.33 + noise(190) * 0.24 + noise(640) * 0.16 + grain * 0.1
    decay = patina + 0.74 * ends + 0.43 * edges + noise(110, 15) * 0.14
    chipped = sat((decay - 0.90) * 14)
    primer = sat((decay - 0.83) * 19)
    oxide = sat(0.25 + patina * 0.6 + ends * 0.4 + noise(70) * 0.33 + grain * 0.12)
    # Pick an uninterrupted region of a single corrugation for iron oxide.
    rust = source("rusty_metal", "diff", (155, 410, 3980, 900))
    base = np.array([0.305, 0.36, 0.367], dtype="f") * (1 + 0.08 * patina + 0.018 * grain)[..., None]
    base = blend(base, np.array([0.49, 0.423, 0.313], dtype="f"), primer)
    substrate = blend(
        np.array([0.57, 0.545, 0.49], dtype="f") * (1 + 0.085 * grain[..., None]), rust * [0.64, 0.56, 0.49], oxide
    )
    rgb = blend(base, substrate, chipped) * (1 - 0.35 * ends[..., None])
    rough = 0.435 + 0.056 * patina + 0.033 * grain + 0.085 * ends + chipped * (oxide * 0.49 - 0.17)
    save(
        "steel",
        rgb,
        0.04 * grain + 0.043 * patina - 0.17 * primer - 0.54 * chipped + 0.14 * oxide * chipped * grain,
        rough,
        chipped * (1 - oxide),
    )


def masonry():
    a = source("dirty_concrete", "diff")
    grain = noise(N)
    stain = noise(15) * 0.44 + noise(74) * 0.3 + noise(350) * 0.14 + grain * 0.11
    # Unfolded sill: lip at v=.42, anchor edge at .547.
    spall = sat((stain + 1.3 * np.exp(-abs(v - 0.42) * 90) - 1.08) * 9)
    grime = np.exp(-abs(v - 0.547) * 27)
    drain = sat(noise(143, 12) * 0.39 + 0.55) * grime
    rgb = blend(a * 1.09, source("gravel_concrete", "diff") * 0.77, spall)
    rgb *= 1 - 0.42 * grime[..., None] - drain[..., None] * [0.12, 0.21, 0.28]
    save(
        "stone",
        rgb,
        0.15 * grain + 0.44 * stain - spall * 0.78,
        source("dirty_concrete", "rough")[:, :, 0] * 0.84 + 0.08,
        0,
        source("dirty_concrete", "nor_gl"),
    )
    paint = source("peeling_painted_wall", "diff")
    flake = sat((paint[:, :, 1] - paint[:, :, 0] + 0.182) * 12)
    coat = np.array([0.77, 0.728, 0.655], dtype="f") * (0.33 + paint[:, :, :1] * 0.94)
    rgb = blend(coat, a * 0.8, flake) * (0.95 + stain[..., None] * 0.12)
    # Shallow scratches on the plaster to the left of the opening.
    marks = Image.new("L", (N, N))
    d = ImageDraw.Draw(marks)
    for row, count in enumerate((5, 5, 3)):
        x, y = 242 + row * 4, 948 + row * 93
        for i in range(count):
            x0, y0 = x + i * 18 + rng.integers(-4, 4), y + rng.integers(-7, 7)
            x1, y1 = x0 + rng.integers(-6, 12), y + 60 + rng.integers(-5, 6)
            if i == 4:
                x0, y0, x1, y1 = x - 9, y + 49, x + 75, y + 8
            for j in range(3):
                d.line(
                    [
                        (int(x0 + rng.integers(-2, 3)), int(y0 + rng.integers(-3, 3))),
                        (int(x1 + rng.integers(-3, 3)), int(y1 + rng.integers(-5, 5))),
                    ],
                    fill=212,
                    width=2,
                )
    cut = np.asarray(marks.filter(ImageFilter.GaussianBlur(0.7)), dtype="f") / 255
    rgb *= (1 - cut * 0.83)[..., None]
    save(
        "plaster",
        rgb,
        -cut * 2.9 + 0.08 * grain - 0.44 * flake + 0.14 * stain,
        source("peeling_painted_wall", "rough")[:, :, 0],
        0,
        source("peeling_painted_wall", "nor_gl"),
    )


if __name__ == "__main__":
    enamel()
    masonry()
