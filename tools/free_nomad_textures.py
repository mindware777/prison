#!/usr/bin/env python3
"""Build the derived Free Nomad textures from the Unity package maps.

The Unity package ships:
- Scavenger_AO.png (grayscale ambient occlusion)
- Scavenger_MetallicSmoothness.png (R = metallic, A = smoothness)
- Scavenger_hair.tga (sRGBA, not readable by ATLAS)

glTF wants occlusion in R and roughness/metallic in G/B of one ORM image, and
ATLAS only reads PNG. This writes ``Scavenger_ORM.png`` and
``Scavenger_hair.png`` next to the originals. Requires Pillow.

Usage:
    python3 tools/free_nomad_textures.py
"""

from __future__ import annotations

import sys
from pathlib import Path

from PIL import Image, ImageChops

TEXDIR = (
    Path(__file__).resolve().parent.parent
    / "assets/fab/free_nomad/Homeless_people/Free_Scavenger/Textures"
)


def main() -> int:
    if not TEXDIR.is_dir():
        print(f"missing texture directory: {TEXDIR}", file=sys.stderr)
        return 2

    ao = Image.open(TEXDIR / "Scavenger_AO.png").convert("L")
    metal_smooth = Image.open(TEXDIR / "Scavenger_MetallicSmoothness.png").convert("RGBA")
    metallic = metal_smooth.getchannel("R")
    smoothness = metal_smooth.getchannel("A")
    roughness = ImageChops.invert(smoothness)
    orm = Image.merge("RGB", (ao, roughness, metallic))
    orm.save(TEXDIR / "Scavenger_ORM.png", optimize=True)
    print(f"wrote {TEXDIR / 'Scavenger_ORM.png'} ({orm.width}x{orm.height})")

    hair = Image.open(TEXDIR / "Scavenger_hair.tga").convert("RGBA")
    hair.save(TEXDIR / "Scavenger_hair.png", optimize=True)
    print(f"wrote {TEXDIR / 'Scavenger_hair.png'} ({hair.width}x{hair.height})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
