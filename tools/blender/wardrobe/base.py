"""Fit the complete Studio male to the prison rig. Blender coordinates in metres."""

from pathlib import Path

import bpy
import numpy as np

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "assets/custom/block09/v7"
SOURCE = ROOT / "assets/characters/BlenderStudio/human_base_meshes_bundle.blend"


def smooth(v):
    v = np.clip(v, 0, 1)
    return v * v * (3 - 2 * v)


def base():
    with bpy.data.libraries.load(str(SOURCE)) as (_, lib):
        lib.objects = ["GEO-body_male_realistic"]
    ob = lib.objects[0]
    ob.modifiers.clear()
    ob.name = "Atlas • full body"
    bpy.context.scene.collection.objects.link(ob)
    v = np.array([v.co[:] for v in ob.data.vertices])
    x, y, z = v.T
    a = np.abs(x)
    s = np.sign(x)
    # Fit the long axis first. Keep the soles, pelvis and shoulder landmarks independent.
    stations = [-0.006, 0.10, 0.49, 0.88, 1.03, 1.20, 1.335, 1.408, 1.6844]
    height = np.interp(z, stations, [0.003, 0.103, 0.522, 0.945, 1.093, 1.270, 1.401, 1.487, 1.744])
    width = np.interp(z, stations, [0.85, 0.89, 0.91, 0.913, 0.986, 1.042, 1.06, 1, 1])
    depth = np.interp(z, stations, [0.87, 0.97, 0.98, 0.9, 0.975, 1, 1.02, 1, 1])
    back = np.interp(z, stations, [-0.025, -0.008, -0.014, 0.052, 0.063, 0.059, 0.059, 0.062, 0.053])
    torso = np.c_[x * width, y * depth + back, height]
    # Rotate upper arms and forearms to the rig A pose. Blend along the length
    # rather than splitting the continuous axilla or re-topologizing the hand.
    p = np.c_[a, y, z]
    elbow = np.array([0.276, 0.012, 1.135])

    def limb(start, end, dst_start, dst_end):
        src_axis = end - start
        dst_axis = dst_end - dst_start

        def basis(u):
            u = u / np.linalg.norm(u)
            b = np.cross(u, [0, 1, 0])
            b /= np.linalg.norm(b)
            return np.stack([u, b, np.cross(u, b)])

        local = (p - start) @ basis(src_axis).T
        local[:, 0] *= np.linalg.norm(dst_axis) / np.linalg.norm(src_axis)
        return dst_start + local @ basis(dst_axis)

    e = np.array([0.346, 0.083, 1.229])
    upper = limb(np.array([0.181, 0.003, 1.333]), elbow, np.array([0.195, 0.063, 1.404]), e)
    lower = limb(elbow, np.array([0.368, -0.064, 0.887]), e, np.array([0.529, 0.033, 1.060]))
    blend = smooth((1.19 - z) / 0.12)[:, None]
    arm = lower * blend + upper * (1 - blend)
    arm[:, 0] *= s
    influence = smooth(
        (a - np.interp(z, [0.65, 1, 1.155, 1.23, 1.34, 1.42], [0.24, 0.2, 0.169, 0.135, 0.103, 0.096]))
        / np.interp(z, [1.14, 1.25], [0.036, 0.110])
    ) * smooth((z - 0.62) / 0.06)
    result = torso + (arm - torso) * influence[:, None]
    ob.data.vertices.foreach_set("co", result.astype("f").ravel())
    ob.data.update()
    return ob


if __name__ == "__main__":
    (OUT / "pattern").mkdir(parents=True, exist_ok=True)
    ob = base()
    mesh = ob.data
    mesh.calc_loop_triangles()
    np.savez_compressed(
        OUT / "pattern/form.npz",
        v=np.array([v.co[:] for v in mesh.vertices]),
        f=np.array([t.vertices[:] for t in mesh.loop_triangles]),
    )
    print("Body", len(mesh.vertices), len(mesh.polygons), flush=True)
