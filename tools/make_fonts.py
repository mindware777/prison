#!/usr/bin/env python3
"""Instantiate static weights of Noto Sans KR (variable, default Thin) for the
game's TTF rasterizer, which reads plain glyf outlines.

    python3 tools/make_fonts.py [path/to/NotoSansKR.ttf]

Writes assets/fonts/NotoSansKR-{Regular,Medium,Bold}.ttf (SIL OFL 1.1).
"""
import os
import sys

from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CANDIDATES = [
    os.path.expanduser("~/.fonts/NotoSansKR.ttf"),
    os.path.expanduser("~/.local/share/fonts/NotoSansKR.ttf"),
    "/usr/share/fonts/truetype/noto/NotoSansKR[wght].ttf",
]


def main():
    src = sys.argv[1] if len(sys.argv) > 1 else next((p for p in CANDIDATES if os.path.exists(p)), None)
    if not src:
        sys.exit("NotoSansKR variable font not found; pass its path")
    out_dir = os.path.join(ROOT, "assets", "fonts")
    os.makedirs(out_dir, exist_ok=True)
    for name, weight in (("Regular", 400), ("Medium", 500), ("Bold", 700)):
        font = TTFont(src)
        static = instancer.instantiateVariableFont(font, {"wght": weight}, updateFontNames=False)
        out = os.path.join(out_dir, f"NotoSansKR-{name}.ttf")
        static.save(out)
        print(f"{out} ({os.path.getsize(out) // 1024} KiB)")


if __name__ == "__main__":
    main()
