"""Encode the unscaled Vulkan viewport with separate slate and caption strips."""

import csv
import hashlib
import struct
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

OUT = Path(__file__).resolve().parents[3] / "arts/renders"
FONT = Path("/usr/share/fonts/opentype/noto")
CLIPS = {"StandUp": "Stand up", "Walk": "Walk", "Jog": "Jog", "Interact": "Interact", "SitDown": "Sit down"}
STILLS = {10: "Rise", 40: "Walk", 130: "Jog", 158: "Toe", 190: "Reach", 250: "Sit"}
FPS = 24
WIDTH, HEIGHT = 1280, 720
INK, FADED, ORANGE = "#f2f3f4", "#98abbc", "#ff985a"


def viewport(file):
    raw = file.read_bytes()
    header = struct.unpack(">25I", raw[:100])
    if (
        header[4:6] != (WIDTH, HEIGHT)
        or header[11:13] != (32, WIDTH * 4)
        or header[14:17] != (0xFF0000, 0xFF00, 0xFF)
    ):
        raise ValueError(f"Expected 1280x720 BGRX XWD from Xvfb in {file}")
    offset = header[0] + header[19] * 12
    return Image.frombytes("RGB", (WIDTH, HEIGHT), raw[offset:], "raw", "BGRX").tobytes()


def strips(version):
    bold = ImageFont.truetype(str(FONT / "NotoSansCJK-Bold.ttc"), 19, index=1)
    text = ImageFont.truetype(str(FONT / "NotoSansCJK-Regular.ttc"), 16, index=1)
    foot = Image.new("RGB", (WIDTH, 48), "#161e27")
    d = ImageDraw.Draw(foot)
    for x, name in zip([212, 640, 1068], ["Front", "Side", "Back"], strict=True):
        d.text((x, 22), name, fill=INK, font=text, anchor="mm")

    def head(i, row, slow):
        banner = Image.new("RGB", (WIDTH, 64), "#111923")
        d = ImageDraw.Draw(banner)
        d.rectangle((25, 19, 29, 43), fill=ORANGE)
        d.text((44, 29), "BLOCK 09", fill=INK, font=bold, anchor="lm")
        d.text((160, 30), f"{version.upper()}   /   ATLAS   +   Vulkan", fill=FADED, font=text, anchor="lm")
        clip = row["clip"]
        for x, (key, name) in zip([425, 536, 635, 747, 866], CLIPS.items(), strict=True):
            active = key == clip
            d.text((x, 29), name, font=bold if active else text, fill=ORANGE if active else FADED, anchor="mm")
            if active:
                d.rectangle((x - 31, 60, x + 31, 63), fill=ORANGE)
        d.text(
            (993, 30),
            "0.5×  replay" if slow else "1.0×",
            fill=ORANGE if slow else INK,
            font=text,
            anchor="mm",
        )
        d.text((1250, 30), f"FRAME   {i:03}   /   24 fps", fill=FADED, font=text, anchor="rm")
        return banner.tobytes()

    return head, foot.tobytes()


def publish(folder, version="v6"):
    if version not in ("v6", "v7", "v8"):
        raise ValueError(version)
    with (folder / "trace.csv").open() as stream:
        rows = list(csv.DictReader(stream))
    stills = OUT / "motion" / (version if version != "v6" else "")
    stills.mkdir(parents=True, exist_ok=True)
    header, footer = strips(version)
    target = OUT / f"Block09_Motion_{version}.mp4"
    pending = target.with_suffix(".part.mp4")
    args = [
        "ffmpeg",
        "-y",
        "-loglevel",
        "error",
        "-f",
        "rawvideo",
        "-pixel_format",
        "rgb24",
        "-video_size",
        "1280x832",
        "-framerate",
        str(FPS),
        "-i",
        "pipe:0",
        "-an",
        "-vcodec",
        "libx264",
        "-threads",
        "3",
        "-preset",
        "fast",
        "-crf",
        "15",
        "-pix_fmt",
        "yuv420p",
        "-movflags",
        "+faststart",
        str(pending),
    ]
    with subprocess.Popen(args, stdin=subprocess.PIPE) as video:
        previous = None
        for slow in (False, True):
            for i, row in enumerate(rows):
                # Replay a single cycle of each gait. Keep source frame numbers.
                if slow and not (55 <= i < 85 or 155 <= i < 176):
                    continue
                frame = folder / "frames" / f"{i:04}.xwd"
                if frame.stat().st_mtime_ns < (folder / "trace.csv").stat().st_mtime_ns:
                    raise ValueError(f"Stale capture {frame}, repeat with STEP=1")
                pixels = viewport(frame)
                fingerprint = hashlib.sha256(pixels).digest()
                if fingerprint == previous:
                    raise ValueError(f"Repeated image at frame {i}")
                previous = fingerprint
                if i in STILLS and not slow:
                    Image.frombytes("RGB", (WIDTH, HEIGHT), pixels).save(stills / f"After_{STILLS[i]}.png")
                banner = header(i, row, slow)
                for _ in range(2 if slow else 1):
                    video.stdin.write(banner)
                    video.stdin.write(pixels)
                    video.stdin.write(footer)
        video.stdin.close()
        if video.wait() != 0:
            raise RuntimeError("Video export failed")
    pending.replace(target)
    print(target)


if __name__ == "__main__":
    publish(Path(sys.argv[1]), *sys.argv[2:])
