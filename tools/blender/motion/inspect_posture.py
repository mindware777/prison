"""Compare matching ATLAS poses, plus the seated Blender stills if available."""

import csv
import sys
from pathlib import Path

import numpy as np
from inspect_motion import Capture
from PIL import Image, ImageDraw, ImageFont
from publish import FONT, OUT, viewport

ASSETS = Path(__file__).resolve().parents[3] / "assets/custom/block09"


def offsets(cap):
    # Paired pinna vertices on either side of this character's head.
    rest, face = cap.part("face")
    mask = (abs(rest[:, 0]) > 0.084) & (rest[:, 1] > 1.55) & (rest[:, 1] < 1.638)
    assert mask.sum() == 478
    ear = np.array([face(i, mask).mean(axis=0) for i in range(len(cap.frames))])

    def joint(name):
        return cap.world[:, cap.names.index("mixamorig:" + name), :3, 3]

    left, right = joint("LeftArm"), joint("RightArm")
    offset = 100 * (ear - (left + right) / 2)
    forward = np.cross(left - right, joint("Spine2") - joint("Spine"))
    forward /= np.linalg.norm(forward, axis=1)[:, None]
    return np.column_stack([offset[:, 2], (offset * forward).sum(1)])


def panel(a, b):
    # No pose-dependent pan or scaling. Each pair uses exactly the same crop.
    images = [OUT / f"Block09_Uniform_{v}.png" for v in ("v7", "v8")]
    if not all(f.is_file() for f in images):
        return
    page = Image.new("RGB", (1336, 1056), "#151c23")
    draw = ImageDraw.Draw(page)
    font = ImageFont.truetype(str(FONT / "NotoSansCJK-Bold.ttc"), 25, index=1)
    caption = ImageFont.truetype(str(FONT / "NotoSansCJK-Regular.ttc"), 20, index=1)
    for index, folder in enumerate([a, b]):
        x = 20 + index * 656
        draw.text(
            (x, 14),
            ["V7   /   수정 전", "V8   /   수정 후"][index],
            font=font,
            fill=["#dbe4eb", "#ffa567"][index],
        )
        with Image.open(images[index]) as photo:
            assert photo.size == (1200, 1160)
            page.paste(photo.crop((135, 65, 775, 655)), (x, 69))
        for j, frame in enumerate([40, 130]):
            pixels = viewport(folder / "frames" / f"{frame:04d}.xwd")
            shot = Image.frombytes("RGB", (1280, 720), pixels)
            area = (557, 74, 727, 232) if j == 0 else (609, 74, 779, 232)
            page.paste(shot.crop(area).resize((316, 294), Image.Resampling.LANCZOS), (x + 324 * j, 678))
            draw.text((x + 324 * j, 987), ["걷기  ·  040", "달리기  ·  130"][j], font=caption, fill="#dbe4eb")
    page.save(OUT / "Block09_Posture_v7_v8.png")


def compare(before, after):
    a, b = [
        Capture(folder, ASSETS / version / "hero.glb") for version, folder in [("v7", before), ("v8", after)]
    ]
    assert a.frames == b.frames
    data = np.column_stack((offsets(a), offsets(b)))
    target = OUT / "motion/v8"
    target.mkdir(exist_ok=True, parents=True)
    with (target / "posture.csv").open("w", newline="") as stream:
        writer = csv.writer(stream)
        writer.writerow(["frame", "clip", "v7_world_cm", "v7_torso_cm", "v8_world_cm", "v8_torso_cm"])
        for i, row in enumerate(data):
            writer.writerow([i, a.clips[i], *row.round(4)])
    for clip in dict.fromkeys(a.clips):
        print(clip, np.median(data[a.clips == clip], axis=0).round(3))
    for num, label in [(10, "Rise"), (40, "Walk"), (130, "Jog"), (190, "Reach"), (250, "Sit")]:
        image = Image.frombytes("RGB", (1280, 720), viewport(after / "frames" / f"{num:04d}.xwd"))
        image.save(target / f"After_{label}.png")
    panel(before, after)


if __name__ == "__main__":
    compare(Path(sys.argv[1]), Path(sys.argv[2]))
