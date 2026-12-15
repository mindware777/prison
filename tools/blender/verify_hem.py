"""NumPy reference for the asymmetric Vulkan warm-up in character/hem.rs.
Reads the upstream v2 manifest, independently of the GLSL offset constants.
"""

import json
from pathlib import Path

import numpy as np
from scipy.special import erf, expit

root = Path(__file__).resolve().parents[2] / "third_party/tiny_nedo"
spec = json.loads((root / "tiny_nedo_v2_w32.manifest.json").read_text())
data = np.fromfile(root / "tiny_nedo_v2_w32.f32.bin", dtype="<f4")
w = {}
for k, m in spec["tensors"].items():
    w[k] = data[m["offset"] : m["offset"] + m["length"]].reshape(m["shape"])


def norm(x):
    return (x - x.mean(-1, keepdims=True)) / np.sqrt(x.var(-1, keepdims=True) + spec["norm_eps"])


def mean_neighbor(x):
    return (np.roll(x, 1, axis=0) + np.roll(x, -1, axis=0)) / 2


def silu(x):
    return x * expit(x)


def infer(g, prev, step, scale):
    rms = max(np.sqrt(np.mean(g * g)), 1.0e-12)
    features = np.concatenate((g / rms, prev / rms, step / np.exp(scale)), axis=1)
    h = silu(10 * np.tanh(features * 0.1) @ w["w1"][:9] + w["b1"]) @ w["w2"] + w["b2"]
    v = norm(h) * w["gamma1"] + w["beta1"]
    coarse = v.reshape(4, 3, 32).mean(1)
    coarse = silu(mean_neighbor(coarse) @ w["wc1_w"] + w["wc1_b"])
    coarse = mean_neighbor(coarse) @ w["wc2_w"] + w["wc2_b"]
    residual = h + np.repeat(coarse, 3, axis=0) + mean_neighbor(v) @ w["proj_w"] + w["proj_b"]
    ff = norm(residual) @ w["w3"] + w["b3"]
    output = norm(residual + (0.5 * ff * (1 + erf(ff / np.sqrt(2.0)))) @ w["w4"] + w["b4"])
    direction = silu(output @ w["d1_w"] + w["d1_b"]) @ w["d2_w"] + w["d2_b"]
    z = silu(output.mean(0) @ w["s1_w"] + w["s1_b"]) @ w["s2_w"] + w["s2_b"]
    scale = np.clip(scale + 2 * np.tanh(z[:3] * 0.5) - 1, -11.5, 0.5)
    return np.tanh(direction[:, :3]) * np.exp(scale), scale


def solve():
    i = np.arange(12)
    anchors = np.stack((i, i % 3, 4 - 8 * (i % 2)), axis=-1) * 0.001
    dt = 1 / 30
    pred = -anchors
    pred[:, 1] -= 2.4 * dt**2
    offset = pred.copy()
    last = np.zeros_like(pred)
    update = np.zeros_like(pred)
    scale = np.full(3, np.log(spec["initial_scale"]))
    for _ in range(5):
        edge = 220 * dt**2
        tether = 540 * dt**2
        g = offset - pred + tether * offset + 2 * edge * (offset - mean_neighbor(offset))
        correction, scale = infer(g, last, update, scale)
        bound = (1 + tether + 4 * edge) * (correction**2).sum(-1)
        t = np.clip(-(g * correction).sum(-1) / np.maximum(1e-20, bound), 0, 1)
        update = correction * t[:, None]
        offset += update
        last = g
    return anchors + offset


if __name__ == "__main__":
    print(solve()[[0, 5, 11]])
