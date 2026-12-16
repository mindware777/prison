"""Measure the exported skin under the rig matrices used by the review stage (metres)."""

import csv
import json
import struct
import sys
from pathlib import Path

import numpy as np


class Capture:
    def __init__(self, folder, glb):
        with glb.open("rb") as stream:
            stream.seek(12)
            self.data = json.loads(stream.read(struct.unpack("<II", stream.read(8))[0]))
            self.buf = stream.read()[8:]
        self.names = (folder / "joints.txt").read_text().splitlines()
        with (folder / "trace.csv").open() as stream:
            self.frames = list(csv.DictReader(stream))
        self.world = (
            np.fromfile(folder / "bones.f32", "<f4")
            .reshape(len(self.frames), len(self.names), 4, 4)
            .transpose(0, 1, 3, 2)
        )
        self.clips = np.array([f["clip"] for f in self.frames])
        self.travel = np.array([float(f["travel"]) for f in self.frames])

    def attr(self, i):
        a = self.data["accessors"][i]
        v = self.data["bufferViews"][a["bufferView"]]
        n = {"VEC3": 3, "VEC4": 4, "MAT4": 16, "SCALAR": 1, "VEC2": 2}[a["type"]]
        dtype = np.dtype({5126: "<f4", 5123: "<u2", 5125: "<u4", 5121: "u1"}[a["componentType"]])
        return np.ndarray(
            (a["count"], n),
            dtype,
            buffer=self.buf,
            offset=v.get("byteOffset", 0) + a.get("byteOffset", 0),
            strides=(v.get("byteStride", dtype.itemsize * n), dtype.itemsize),
        )

    def part(self, part):
        node = next(n for n in self.data["nodes"] if n["name"] == part)
        skin = self.data["skins"][node["skin"]]
        names = [self.data["nodes"][j]["name"] for j in skin["joints"]]
        ib = self.attr(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
        matrices = self.world[:, [self.names.index(n) for n in names]] @ ib
        prim = self.data["meshes"][node["mesh"]]["primitives"][0]
        attrs = prim["attributes"]
        p, j, w = [self.attr(attrs[a]) for a in ("POSITION", "JOINTS_0", "WEIGHTS_0")]

        def pose(frame, mask=slice(None)):
            q = np.zeros_like(p[mask])
            for k in range(4):
                m = matrices[frame, j[mask, k]]
                q += (np.einsum("nij,nj->ni", m[:, :3, :3], p[mask]) + m[:, :3, 3]) * w[mask, k, None]
            return q

        return p, pose


def inspect(cap):
    p, pose = cap.part("shoes")
    q = np.array([pose(i) for i in range(len(cap.frames))])
    height = np.stack([q[:, p[:, 0] * side > 0, 1].min(axis=1) for side in [1, -1]], axis=1)
    lowest = height.min(axis=1)
    for clip in dict.fromkeys(cap.clips):
        mask = cap.clips == clip
        y = lowest[mask] * 100
        print(
            f"{clip:10} low sole (cm) min {y.min():.2f}, median {np.median(y):.2f}, max {y.max():.2f}, both > 2 cm: {sum(y > 2)}/{len(y)}"
        )
    # A fixed forefoot sample is more useful for drift than the lowest
    # vertex, which rolls from the heel to the toes on every stride.
    for side, name in ((1, "Left"), (-1, "Right")):
        foot = p[:, 0] * side > 0
        heel = q[:, foot & (p[:, 2] < -0.06), 1].min(axis=1)
        toe = q[:, foot & (p[:, 2] > 0.066), 1].min(axis=1)
        pad = foot & (p[:, 2] > 0.068) & (p[:, 2] < 0.10) & (p[:, 1] < -0.030)
        if not pad.any():
            continue  # Pre-articulation V6 had no sole section here.
        along = cap.travel + q[:, pad, 2].mean(axis=1)
        flat = np.flatnonzero((cap.clips == "Walk") & (heel < 0.024) & (toe < 0.024))
        for group in np.split(flat, np.flatnonzero(np.diff(flat) != 1) + 1):
            if len(group) >= 3:
                delta = along[group[-1]] - along[group[0]]
                print(f"{name} walk {group[0]}..{group[-1]}, forefoot travel {100 * delta:+.2f} cm")
    jog = np.flatnonzero((cap.clips == "Jog") & (lowest < -0.01))
    for frame in jog:
        print(f"Jog {frame}, L/R sole (cm) {height[frame, 0] * 100:.2f} / {height[frame, 1] * 100:.2f}")
    return height


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    inspect(
        Capture(
            folder, Path(sys.argv[2]) if len(sys.argv) > 2 else folder / "assets/custom/block09/v6/hero.glb"
        )
    )
