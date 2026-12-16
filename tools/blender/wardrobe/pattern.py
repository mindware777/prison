"""Draft measured short sleeves via GarmentCode's standard Shirt program."""

import json
import sys
from pathlib import Path

import numpy as np
import yaml
from scipy.spatial import ConvexHull

HERE = Path(__file__).resolve().parent
OUT = HERE.parents[2] / "assets/custom/block09/v7/pattern"
GC = Path(sys.argv[1]).resolve()
sys.path.insert(0, str(GC))
from assets.bodies.body_params import BodyParameters
from assets.garment_programs.bodice import Shirt

design = json.loads((HERE / "design.json").read_text())
data = np.load(OUT / "form.npz")
v, f = data["v"], data["f"]
a, b = v[f].reshape(-1, 3), v[f[:, [1, 2, 0]]].reshape(-1, 3)


def section(point, normal, which):
    n = np.array(normal, dtype=float)
    n /= np.linalg.norm(n)
    u = np.cross([0, 1, 0], n)
    d = (a - point) @ n
    e = (b - point) @ n
    use = (d < 0) & (e >= 0)
    q = a[use] + (b[use] - a[use]) * (d[use] / (d[use] - e[use]))[:, None]
    q = q[which(q)]
    pts = np.c_[q @ u, q[:, 1]]
    return 100 * ConvexHull(pts).area, 100 * np.ptp(pts[:, 0])


def level(z, x):
    return section([0, 0, z], [0, 0, 1], lambda q: abs(q[:, 0]) < x)


bust = level(1.24, 0.185)[0]
waist = level(1.10, 0.19)[0]
neck = level(1.512, 0.10)[1]
axis = np.array([0.151, 0.020, -0.175])
arm = section([0.292, 0.076, 1.291], axis, lambda q: (q[:, 0] > 0.215) & (q[:, 2] > 1.20))[0]
# Shoulder endpoints are the calibrated humeral pivots on the A-pose.
shoulder = 39.0
height = 100 * v[:, 2].max()
fit = {"bust": bust, "waist": waist, "upper_arm": arm, "shoulder_w": shoulder, "neck_w": neck, "height": height}
print("cm", fit)
(OUT / "measurements.json").write_text(json.dumps(fit, indent=2))
body = BodyParameters(str(GC / "assets/bodies/m_smpl_average_A40.yaml"))
body.params.update(
    height=height,
    head_l=height - 150.2,
    waist_line=40.2,
    shoulder_w=shoulder,
    bust=bust,
    back_width=0.5 * bust,
    waist=waist,
    waist_back_width=0.5 * waist,
    arm_length=68.0,
    armscye_depth=16.4,
    arm_pose_angle=49,
    neck_w=neck,
    shoulder_incl=design["shoulder_inclination_deg"],
)
body.eval_dependencies()
d = yaml.safe_load((GC / "assets/design_params/t-shirt.yaml").read_text())["design"]
for group, updates in {
    "shirt": {
        "width": 1 + design["chest_ease_cm"] / bust,
        "flare": design["flare_ratio"],
        "length": (150.2 - design["hem_z_cm"] - 3.9) / 40.2,
    },
    "sleeve": {"length": 0.3, "connecting_width": 0.025, "sleeve_angle": 21, "end_width": 0.93},
    "collar": {
        "f_collar": "VNeckHalf",
        "fc_depth": design["v_depth_cm"] / body["_bust_line"],
        "width": (design["neck_opening_cm"] - neck) / (shoulder - 4 - neck),
        "bc_depth": 0.012,
    },
}.items():
    for name, x in updates.items():
        d[group][name]["v"] = float(x) if isinstance(x, np.floating) else x


def generate():
    return Shirt(body, d).assembly()


def sleeve_dimensions(spec):
    cuff = 0.0
    shoulder_to_hem = 0.0
    cap = 0.0
    for name in ("left_sleeve_f", "left_sleeve_b"):
        pts = np.array(spec["panels"][name]["vertices"])
        # The free edge is on x = 0. The deepest point belongs to the
        # armhole in a tapered sleeve, so the panel bounds overstate the cuff.
        hem = pts[np.isclose(pts[:, 0], 0)]
        assert len(hem) == 2
        cuff += np.linalg.norm(hem[1] - hem[0])
        shoulder_to_hem = max(shoulder_to_hem, np.ptp(pts[:, 0]))
        cap = max(cap, np.ptp(pts[~np.isclose(pts[:, 0], 0), 0]))
    return cuff, shoulder_to_hem, cap


cuff, length, cap = sleeve_dimensions(generate().pattern)
d["sleeve"]["length"]["v"] *= float((design["sleeve_length_cm"] - cap) / (length - cap))
d["sleeve"]["end_width"]["v"] *= float(design["cuff_circumference_cm"] / cuff)
shirt = generate()
spec = shirt.pattern
cuff, length, _ = sleeve_dimensions(spec)
if not (abs(cuff - design["cuff_circumference_cm"]) < 0.01 and abs(length - design["sleeve_length_cm"]) < 0.01):
    raise ValueError("Sleeve outside the feasible range for this armhole")
assert len(spec["panels"]) == 8 and len(spec["stitches"]) == 14
(OUT / "shirt.json").write_text(json.dumps(spec, indent=2))
(OUT / "parameters.json").write_text(json.dumps({"body": body.params, "design": d}, indent=2))
curves = {}
for k, p in spec["panels"].items():
    curves[k] = []
    for edge in p["edges"]:
        seg = shirt._edge_as_curve([[a, -b] for a, b in p["vertices"]], edge)
        crv = np.array([seg.point(t) for t in np.linspace(0, 1, 181)])
        curves[k].append(np.c_[crv.real, -crv.imag].tolist())
(OUT / "curves.json").write_text(json.dumps(curves))
