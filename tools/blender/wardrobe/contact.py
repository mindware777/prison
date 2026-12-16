"""Replay ATLAS joint matrices on the hidden fitting form and exported garment."""

import csv
import sys
from pathlib import Path

import igl
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "motion"))
from inspect_motion import Capture

out = HERE.parents[2] / "assets/custom/block09" / ("v8" if "v8" in sys.argv else "v7")
folder = Path(sys.argv[1])
cap = Capture(folder, out / "hero.glb")
body = np.load(out / "pattern/form.npz")
skin = np.load(out / "pattern/bind.npz")
p = body["v"][:, [0, 2, 1]].copy()
p[:, 2] *= -1
j = skin["j"]
w = skin["w"]
assert np.allclose(w.sum(1), 1, atol=1e-5)
source = cap.data["skins"][0]
names = [cap.data["nodes"][index]["name"] for index in source["joints"]]
ib = cap.attr(source["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
transform = (
    cap.world[:, [cap.names.index(n) for n in skin["names"]]] @ ib[[names.index(n) for n in skin["names"]]]
)
shirt, pose = cap.part("shirt")
_, idx = np.unique(shirt, axis=0, return_index=True)
assert len(idx) == len(np.load(out / "pattern/tailored.npy"))
x, y, z = shirt[idx].T
zones = {
    "neck": (abs(x) < 0.117) & (y > 1.372),
    "underarm": (abs(x) > 0.146) & (abs(x) < 0.25) & (y > 1.18) & (y < 1.358),
    "sleeve": abs(x) >= 0.25,
    "waist": y < 1.09,
}


def metrics(frame):
    m = transform[frame, j]
    v = (w[:, :, None] * (np.einsum("nkij,nj->nki", m[:, :, :3, :3], p) + m[:, :, :3, 3])).sum(1)
    garment = pose(frame, idx).astype(float)
    d = 1000 * igl.signed_distance(garment, v, body["f"], igl.SIGNED_DISTANCE_TYPE_PSEUDONORMAL)[0]
    assert np.isfinite(d).all()
    return dict(
        frame=frame,
        clip=cap.clips[frame],
        inside=int((d < 0).sum()),
        below_minus_3mm=int((d < -3).sum()),
        min_mm=round(d.min(), 3),
        **{name: round(d[mask].min(), 3) for name, mask in zones.items()},
    )


rows = [metrics(frame) for frame in range(len(cap.frames))]
with (out / "pattern/contact.csv").open("w") as stream:
    writer = csv.DictWriter(stream, fieldnames=rows[0].keys())
    writer.writeheader()
    writer.writerows(rows)
for name in dict.fromkeys(cap.clips):
    group = [r for r in rows if r["clip"] == name]
    print(name, len(group), max(r["below_minus_3mm"] for r in group), min(group, key=lambda r: r["min_mm"]))
