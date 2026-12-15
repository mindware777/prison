#!/usr/bin/env python3
"""Convert FBX files to GLB with a headless Blender.

ATLAS has no FBX importer, so Fab/Unity/Mixamo FBX sources must be converted
first. Blender keeps skin weights, the armature and actions on export, which a
mesh-only converter would drop.

Blender is looked up as: ``$BLENDER``, then ``blender`` on PATH, then a
portable install under ``~/App/blender-*/blender`` or
``~/.local/opt/blender-*/blender``.

Blender only reads binary FBX. For ASCII FBX (``; FBX 7.x project file``)
use the Assimp CLI instead, then fix up the result with the glTF tools:

    assimp export model.fbx step.glb -f glb2
    python3 tools/gltf_bake_meshes.py step.glb -o baked.glb
    python3 tools/gltf_scale.py baked.glb --scale 0.01

Usage:
    python3 tools/fbx_to_glb.py model.fbx
    python3 tools/fbx_to_glb.py model.fbx out.glb
    python3 tools/fbx_to_glb.py some_dir/          # every .fbx, in place
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

SCRIPT = r"""
import sys
import bpy

args = sys.argv[sys.argv.index("--") + 1:]
src, dst = args[0], args[1]

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.fbx(filepath=src)
bpy.ops.export_scene.gltf(
    filepath=dst,
    export_format="GLB",
    export_skins=True,
    export_animations=True,
    export_yup=True,
    export_apply=False,
    export_image_format="AUTO",
)
print("WROTE", dst)
"""


def find_blender() -> str:
    env = os.environ.get("BLENDER")
    if env:
        return env
    found = shutil.which("blender")
    if found:
        return found
    portable = sorted(
        list(Path.home().glob("App/blender-*/blender"))
        + list(Path.home().glob(".local/opt/blender-*/blender"))
    )
    if portable:
        return str(portable[-1])
    raise SystemExit("blender not found; set BLENDER=/path/to/blender")


def is_ascii_fbx(path: Path) -> bool:
    with path.open("rb") as fh:
        head = fh.read(1024)
    return b"FBX" in head and b"project file" in head


def convert(blender: str, src: Path, dst: Path) -> None:
    if is_ascii_fbx(src):
        raise RuntimeError(
            f"{src.name}: ASCII FBX is not supported by Blender; convert with Assimp "
            "(assimp export in.fbx out.glb -f glb2), then run tools/gltf_bake_meshes.py "
            "and tools/gltf_scale.py"
        )
    with tempfile.NamedTemporaryFile("w", suffix=".py", delete=False) as handle:
        handle.write(SCRIPT)
        script = handle.name
    try:
        result = subprocess.run(
            [blender, "-b", "--factory-startup", "--python", script, "--", str(src), str(dst)],
            capture_output=True,
            text=True,
        )
    finally:
        os.unlink(script)
    if result.returncode != 0 or not dst.exists():
        tail = "\n".join((result.stderr or result.stdout or "").splitlines()[-12:])
        raise RuntimeError(f"{src.name}: conversion failed\n{tail}")
    print(f"{src} -> {dst} ({dst.stat().st_size / 1e6:.1f} MB)")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("output", nargs="?", type=Path)
    parser.add_argument("--force", action="store_true", help="overwrite existing GLB")
    args = parser.parse_args()

    if not args.input.exists():
        print(f"not found: {args.input}", file=sys.stderr)
        return 2

    blender = find_blender()
    if args.input.is_file():
        dst = args.output or args.input.with_suffix(".glb")
        if dst.exists() and not args.force:
            print(f"skip {dst}: exists (use --force)")
            return 0
        try:
            convert(blender, args.input, dst)
        except RuntimeError as exc:
            print(f"FAIL {exc}", file=sys.stderr)
            return 1
        return 0

    files = sorted(args.input.rglob("*.fbx"))
    if not files:
        print(f"no .fbx under {args.input}", file=sys.stderr)
        return 2
    for src in files:
        dst = (args.output / src.relative_to(args.input)).with_suffix(".glb") if args.output else src.with_suffix(".glb")
        if dst.exists() and not args.force:
            print(f"skip {dst}: exists (use --force)")
            continue
        dst.parent.mkdir(parents=True, exist_ok=True)
        try:
            convert(blender, src, dst)
        except Exception as exc:  # noqa: BLE001
            print(f"FAIL {exc}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
