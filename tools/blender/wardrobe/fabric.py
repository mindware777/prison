"""Cotton twill, worn stencil ink and seams in the flat pattern chart."""

import json
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import distance_transform_edt

out = Path(__file__).resolve().parents[3] / "assets/custom/block09/v7"
pattern = json.loads((out / "pattern/curves.json").read_text())
N = 2048
rng = np.random.default_rng(42873)


def cloth_noise(size):
    a = rng.normal(0, 1, (size, size)).astype("f")
    return np.array(Image.fromarray(a).resize((N, N), Image.Resampling.BICUBIC))


def text(word, width, height):
    stamp = Image.new("L", (880, 240), 0)
    draw = ImageDraw.Draw(stamp)
    font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 148)
    draw.text((437, 108), word, fill=255, font=font, anchor="mm")
    return stamp.crop(stamp.getbbox()).resize((int(width), int(height)), Image.Resampling.LANCZOS)


mark = Image.new("L", (N, N))
seam = Image.new("L", mark.size)
scale = N * 0.00764
for k, name in enumerate(sorted(pattern)):
    curves = pattern[name]
    v = np.array(curves)
    minimum = v.min((0, 1))

    def point(x, y, minimum=minimum, k=k):
        a, b = (np.array([x, y]) - minimum) * scale
        return round(N * (0.012 + (0.25 * (k % 2 + 2 * (k // 4)))) + a), round(
            N * (0.981 - 0.50 * ((k // 2) % 2)) - b
        )

    lines = ImageDraw.Draw(seam)
    for edge in curves:
        lines.line([point(x, y) for x, y in edge[::3]], fill=255, width=2)

    def label(x, z, word, w, h):
        img = text(word, w * scale, h * scale)
        mark.paste(img, point(x, z))

    if name == "left_ftorso":
        label(5.0, 38, "INMATE", 9.2, 1.46)
        label(5.1, 35.9, "42873", 7.6, 1.66)
        pocket = [(3.45, 39.15), (15.65, 39.15), (15.65, 27), (9.4, 25.6), (3.45, 27), (3.45, 39.15)]
        lines.line([point(*p) for p in pocket], fill=255, width=2)
        lines.line([point(3.45, 40), point(15.65, 40)], fill=255, width=2)
    if name.endswith("btorso"):
        for word, w, h, z in [("INMATE", 31, 5.7, 40.5), ("42873", 19, 4, 33)]:
            # Back panels run from the centre towards the opposite side of the viewer.
            img = text(word, w * scale, h * scale)
            img = img.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
            j = int(name.startswith("left"))
            patch = img.crop((j * img.width // 2, 0, (j + 1) * img.width // 2, img.height))
            mark.paste(patch, point(0 if j else -w / 2, z))
dist = distance_transform_edt(1 - np.array(seam) / 255).astype("f")
y, x = np.indices((N, N), dtype="f")
grain = cloth_noise(N)
thread = np.exp(-(((dist - 5.5) / 1.08) ** 2)) * (0.6 + 0.4 * np.cos((x + y) * 1.7))
trench = np.exp(-((dist / 2.8) ** 2))
ink = np.array(mark).astype("f") / 255 * np.clip(0.93 + 0.22 * grain + 0.13 * cloth_noise(120), 0, 1)
weave = np.cos(2.1 * x - 1.26 * y) * 0.45 + np.sin(2.2 * y) * 0.32 + grain * 0.48
dye = (
    1
    + 0.034 * weave
    + 0.052 * cloth_noise(53)
    + 0.032 * cloth_noise(119)
    + 0.027 * cloth_noise(372)
    + 0.16 * thread
    - 0.21 * trench
)
color = dye[:, :, None] * np.array([181, 63, 23], dtype="f") * (1 - 0.83 * ink[:, :, None])
height = 0.085 * weave + 0.77 * thread - 0.7 * trench + 0.078 * cloth_noise(86)
dy, dx = np.gradient(height)
normal = np.stack([-dx, dy, np.ones_like(dx)], axis=2)
normal /= np.linalg.norm(normal, axis=2, keepdims=True)
orm = np.stack([1 - 0.3 * trench, 0.76 + grain * 0.038 - ink * 0.07, np.zeros_like(x)], axis=2)
for name, arr in [("color", color), ("normal", (normal + 1) * 127.5), ("orm", 255 * orm)]:
    Image.fromarray(np.clip(arr, 0, 255).astype("uint8")).save(out / f"shirt_{name}.png")
