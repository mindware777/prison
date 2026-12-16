"""Waist shaping and folds after drape. Keep a copy of the original physical solution."""

import json
from pathlib import Path

import igl
import numpy as np

out = Path(__file__).resolve().parents[3] / "assets/custom/block09/v7/pattern"
p = np.load(out / "drape.npy")
x, y, z = p.T
a = abs(x)


def ramp(t):
    t = np.clip(t, 0, 1)
    return t * t * (3 - 2 * t)


def bell(t):
    return np.exp(-t * t)


def fold(t):
    return bell(t) - 0.72 * bell((t - 1.4) * 1.42)


waist = ramp((1.244 - z) / 0.179)
rear = ramp((y - 0.032) / 0.061)
angle = np.arctan2(x, 0.046 - y)
gather = np.sin(angle * 11 + 5 * z + np.sin(18 * z)) + 0.55 * np.sin(angle * 19 - 16 * z)
roll = 0.008 * fold((z - 1.074 - 0.016 * np.sin(3 * angle + 0.6) - 0.022 * np.sin(angle)) / 0.018)
roll += 0.007 * fold((z - 1.123 + 0.038 * np.sin(angle + 2.8) - 0.013 * np.cos(5 * angle)) / 0.015)
roll += 0.007 * fold((z - 1.17 - 0.41 * (a - 0.09)) / 0.015) * bell((a - 0.147) / 0.068)
roll += 0.004 * fold((z - 1.23 - 0.51 * (a - 0.117)) / 0.012) * bell((a - 0.14) / 0.05)
wave = (
    (roll + 0.005 * gather * waist) * (0.52 + 0.48 * ramp((z - 0.99) / 0.07)) * (0.24 + 0.76 * ramp(a / 0.071))
)
q = p.copy()
q[:, 0] = x * (1 - 0.105 * waist) + wave * np.sin(angle)
q[:, 1] = 0.046 + (y - 0.046) * (1 - (0.104 + 0.076 * rear) * waist) - wave * np.cos(angle)
q[:, 2] = z + waist * (-0.011 * rear + 0.005 * np.sin(angle * 4 + 0.7) + 0.002 * gather)
# Span the hollow below the pectoral muscles, retaining the cut of the placket.
front = ramp((0.018 - y) / 0.064) * ramp((1.39 - z) / 0.076) * ramp((z - 1.106) / 0.086)
plane = -0.096 + 0.027 * (a / 0.152) ** 2.8
q[:, 1] -= front * np.maximum(q[:, 1] - plane, 0) * ramp((0.196 - a) / 0.05)
# A slight inward turn at the sleeve hem.
t = (a - 0.346) * 0.65 - (z - 1.229) * 0.76
sleeve = ramp((a - 0.242) / 0.047) * ramp((t + 0.117) / 0.095)
rad = (a - 0.346) * 0.76 + (z - 1.229) * 0.65
q[:, 0] -= 0.068 * rad * np.sign(x) * sleeve
q[:, 2] -= 0.06 * rad * sleeve
q[:, 1] -= 0.093 * (y - 0.075) * sleeve

body = np.load(out / "form.npz")


def distance(q):
    return igl.signed_distance(q, body["v"], body["f"], igl.SIGNED_DISTANCE_TYPE_PSEUDONORMAL)


mesh = np.load(out / "panels.npz")
i, j = mesh["edges"].T
count = np.bincount(np.r_[i, j])[:, None]
target = q.copy()
for _ in range(24):
    delta = q[i] - q[j]
    length = np.linalg.norm(delta, axis=1)
    ratio = length * 100 / mesh["lengths"]
    excess = (ratio - np.clip(ratio, 0.89, 1.11)) / np.maximum(ratio, 0.01)
    shift = np.zeros_like(q)
    np.add.at(shift, i, -delta * excess[:, None])
    np.add.at(shift, j, delta * excess[:, None])
    q += 0.76 * shift / count + 0.015 * (target - q)
for _ in range(3):
    d, _, _, n = distance(q)
    q += np.maximum(0.003 - d, 0)[:, None] * n
d = distance(q)[0]
assert d.min() > 0.002
np.save(out / "tailored.npy", q)
ratio = np.linalg.norm(np.diff(q[mesh["edges"]], axis=1)[:, 0], axis=1) * 100 / mesh["lengths"]
stats = {
    "min_clearance_mm": 1000 * d.min(),
    "stretch_percentiles_5_50_95": np.percentile(ratio, [5, 50, 95]).tolist(),
    "max_edge_ratio": ratio.max(),
}
print(stats)
(out / "tailored.json").write_text(json.dumps(stats, indent=2))
