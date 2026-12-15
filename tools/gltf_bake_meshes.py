#!/usr/bin/env python3
"""Bake mesh-node world transforms into vertex data and detach meshes to root.

FBX assets often carry axis-conversion helper nodes (for example a -90 degree
X pre-rotation above every mesh node). Assimp exports those as ordinary glTF
nodes, but glTF skinning ignores the mesh node's transform and expects
vertices in the skin's bind space. That mismatch makes skinned meshes import
rotated or lying down.

This tool bakes each mesh node's rest world transform into its POSITION and
NORMAL data, then unparents the mesh node to the scene root with an identity
transform. Skeleton nodes and inverse bind matrices are untouched, so the
mesh ends up in the same coordinate frame as the bind pose.

Run it on the converter output (Assimp, FBX2glTF, ...) before importing into
Blender or another editor.

Usage:
    python3 tools/gltf_bake_meshes.py in.glb -o out.glb
    python3 tools/gltf_bake_meshes.py model.glb          # overwrite in place
"""

from __future__ import annotations

import argparse
import json
import math
import struct
import sys
from pathlib import Path

JSON_CHUNK = 0x4E4F534A
BIN_CHUNK = 0x004E4942
FLOAT = 5126


def read_glb(path: Path) -> tuple[dict, bytearray]:
    data = path.read_bytes()
    if data[:4] != b"glTF":
        raise SystemExit(f"{path}: not a GLB file")
    version, total = struct.unpack_from("<II", data, 4)
    if version != 2:
        raise SystemExit(f"{path}: glTF version {version}, expected 2")
    offset = 12
    doc = None
    binary = b""
    while offset < total:
        length, kind = struct.unpack_from("<II", data, offset)
        offset += 8
        chunk = data[offset : offset + length]
        offset += length
        if kind == JSON_CHUNK:
            doc = json.loads(chunk)
        elif kind == BIN_CHUNK:
            binary = chunk
    if doc is None:
        raise SystemExit(f"{path}: missing JSON chunk")
    return doc, bytearray(binary)


def write_glb(path: Path, doc: dict, binary: bytes) -> None:
    payload = json.dumps(doc, separators=(",", ":")).encode("utf-8")
    payload += b" " * ((4 - len(payload) % 4) % 4)
    binary = binary + b"\x00" * ((4 - len(binary) % 4) % 4)
    total = 12 + 8 + len(payload) + 8 + len(binary)
    with path.open("wb") as fh:
        fh.write(struct.pack("<4sII", b"glTF", 2, total))
        fh.write(struct.pack("<II", len(payload), JSON_CHUNK))
        fh.write(payload)
        fh.write(struct.pack("<II", len(binary), BIN_CHUNK))
        fh.write(binary)


def node_matrix(node: dict) -> list[list[float]]:
    if "matrix" in node:
        m = node["matrix"]
        return [[m[c * 4 + r] for c in range(4)] for r in range(4)]
    t = node.get("translation", [0.0, 0.0, 0.0])
    q = node.get("rotation", [0.0, 0.0, 0.0, 1.0])
    s = node.get("scale", [1.0, 1.0, 1.0])
    x, y, z, w = q
    r = [
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ]
    return [
        [r[row][col] * s[col] for col in range(3)] + [t[row]]
        for row in range(3)
    ] + [[0.0, 0.0, 0.0, 1.0]]


def mat_mul(a: list[list[float]], b: list[list[float]]) -> list[list[float]]:
    return [
        [sum(a[r][k] * b[k][c] for k in range(4)) for c in range(4)]
        for r in range(4)
    ]


def bake(doc: dict, binary: bytearray) -> int:
    nodes = doc.get("nodes", [])
    parents: dict[int, int] = {}
    for i, node in enumerate(nodes):
        for child in node.get("children", []):
            parents[child] = i

    def world(index: int) -> list[list[float]]:
        m = node_matrix(nodes[index])
        while index in parents:
            index = parents[index]
            m = mat_mul(node_matrix(nodes[index]), m)
        return m

    baked_accessors: dict[int, tuple[int, int]] = {}
    moved: list[int] = []

    for i, node in enumerate(nodes):
        if "mesh" not in node:
            continue
        w = world(i)
        key = (i, node["mesh"])
        if key in baked_accessors:
            continue
        rot = [[w[r][c] for c in range(3)] for r in range(3)]
        trans = [w[r][3] for r in range(3)]
        for prim in doc["meshes"][node["mesh"]].get("primitives", []):
            for attr, is_normal in (("POSITION", False), ("NORMAL", True)):
                ai = prim.get("attributes", {}).get(attr)
                if ai is None:
                    continue
                if ai in baked_accessors:
                    raise SystemExit(f"accessor {ai} is shared by several meshes; cannot bake per-node transforms")
                baked_accessors[ai] = key
                acc = doc["accessors"][ai]
                if acc.get("componentType") != FLOAT or acc.get("type") != "VEC3":
                    raise SystemExit(f"accessor {ai}: only float VEC3 is supported")
                view = doc["bufferViews"][acc["bufferView"]]
                base = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
                stride = view.get("byteStride") or 12
                mn = [float("inf")] * 3
                mx = [float("-inf")] * 3
                for k in range(acc["count"]):
                    at = base + k * stride
                    v = struct.unpack_from("<3f", binary, at)
                    out = [sum(rot[r][c] * v[c] for c in range(3)) for r in range(3)]
                    if is_normal:
                        length = math.sqrt(sum(x * x for x in out)) or 1.0
                        out = [x / length for x in out]
                    else:
                        out = [out[r] + trans[r] for r in range(3)]
                        for r in range(3):
                            mn[r] = min(mn[r], out[r])
                            mx[r] = max(mx[r], out[r])
                    struct.pack_into("<3f", binary, at, *out)
                if attr == "POSITION":
                    acc["min"] = mn
                    acc["max"] = mx
        for k in ("translation", "rotation", "scale", "matrix"):
            node.pop(k, None)
        moved.append(i)

    if not moved:
        return 0

    moved_set = set(moved)
    for parent in nodes:
        children = parent.get("children")
        if children:
            parent["children"] = [c for c in children if c not in moved_set]
            if not parent["children"]:
                parent.pop("children")
    for scene in doc.get("scenes", []):
        roots = scene.setdefault("nodes", [])
        for i in moved:
            if i not in roots:
                roots.append(i)
    return len(moved)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("-o", "--output", type=Path, help="output GLB (default: overwrite input)")
    args = parser.parse_args()

    if args.input.suffix.lower() != ".glb":
        print("only .glb is supported", file=sys.stderr)
        return 2
    doc, binary = read_glb(args.input)
    count = bake(doc, binary)
    out = args.output or args.input
    write_glb(out, doc, bytes(binary))
    print(f"baked and detached {count} mesh node(s) in {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
