"""Short crop and facial grooming on a shared set of rest-space guides.

Offline: true tapered curves with a melanin shader.
Game: double-sided, UV-aligned ribbons plus a scalp layer baked in hero_maps.
"""

import random
from math import cos, exp, pi, sin

import bpy
import numpy as np
from mathutils import Matrix, Vector


def ramp(t):
    x = max(0, min(1, t))
    return x * x * (3 - 2 * x)


def g(x):
    return exp(-x * x)


def masks(q):
    x, y, z = q
    a = abs(x)
    line = (
        1.689
        + 0.007 * ramp((a - 0.026) / 0.026)
        - 0.052 * ramp((a - 0.051) / 0.024)
        - 0.11 * ramp((y + 0.001) / 0.111)
        + 0.0017 * sin(x * 128)
    )
    line = max(line, 1.649 - 0.08 * ramp((y - 0.033) / 0.07))
    scalp = ramp((z - line + 0.004) / 0.010) * (1 - ramp((a - 0.071) / 0.004) * ramp((1.649 - z) / 0.013))
    browline = 1.648 + 0.007 * ramp((a - 0.009) / 0.034) - 0.006 * ramp((a - 0.042) / 0.016)
    brow = (
        g((z - browline) / 0.0037)
        * ramp((a - 0.008) / 0.009)
        * ramp((0.061 - a) / 0.014)
        * ramp((-0.022 - y) / 0.01)
    )
    brow *= 1 - 0.96 * g((x - 0.041 - 0.27 * (z - 1.65)) / 0.0013)
    # Concentrate the beard below the lips. The jaw has a much shorter
    # growth cycle than the centre and gets no continuous dark stripe.
    front = ramp((-0.042 - y) / 0.019)
    broken = 0.9 + 0.1 * sin(174 * x + 118 * z) * cos(208 * z + 98 * y)
    chin = 1.30 * g((x + 0.0017) / 0.025) * g((z - 1.537) / 0.015) * ramp((1.555 - z) / 0.007) * front * broken
    chin += 0.23 * g(x / 0.009) * g((z - 1.554) / 0.003) * front
    stubble = 0.35 * ramp((a - 0.014) / 0.02) * ramp((0.068 - a) / 0.018) * ramp((-0.006 - y) / 0.026)
    stubble *= ramp((1.544 + 0.022 * ramp((a - 0.027) / 0.035) - z) / 0.018) * ramp((z - 1.513) / 0.015)
    return scalp, brow, min(1, chin), stubble


def grow(head, rest, game):
    rng = random.Random(940427)
    rand = rng.uniform
    m = head.data
    m.calc_loop_triangles()
    co = [v.co.copy() for v in m.vertices]
    normal = [v.normal.copy() for v in m.vertices]
    fields = [masks(q) for q in rest]
    density = (172000, 0, 226000, 0) if game else (1570000, 2670000, 1780000, 1270000)
    for tri in m.loop_triangles:
        if max(tri.vertices) >= len(rest):
            continue
        a, b, c = tri.vertices
        for kind in range(4):
            if not density[kind]:
                continue
            cap = max(fields[a][kind], fields[b][kind], fields[c][kind])
            if cap < 0.001:
                continue
            count = tri.area * density[kind]
            for _ in range(int(count + rng.random())):
                u, v = rng.random(), rng.random()
                if u + v > 1:
                    u, v = 1 - u, 1 - v
                w = 1 - u - v
                q = rest[a] * w + rest[b] * u + rest[c] * v
                mask = masks(q)[kind]
                if rng.random() > mask:
                    continue
                if game and kind == 2 and (mask < 0.35 or q.z > 1.541):
                    continue
                p = co[a] * w + co[b] * u + co[c] * v
                n = (normal[a] * w + normal[b] * u + normal[c] * v).normalized()
                x, y, z = q
                side = 1 if x > 0 else -1
                if kind == 0:
                    # Short temple fade, a whorl at the crown and loose,
                    # swept-forward tips. Break the outline in small groups.
                    top = ramp((z - 1.665) / 0.062)
                    fringe = ramp((-y - 0.015) / 0.044) * ramp((z - 1.678) / 0.012)
                    top = max(top, 0.91 * fringe)
                    curl = sin(x * 173 + 2 * sin(y * 81) + 0.6 * sin(z * 423))
                    sweep = -0.30 + 0.24 * curl + rand(-0.18, 0.18)
                    axis = Vector((sweep, 0.59 - 1.76 * top, -1 + 0.99 * top + 0.73 * fringe))
                    length = (0.0028 + 0.005 * ramp((z - 1.595) / 0.114) + 0.026 * top + 0.009 * fringe) * rand(
                        0.67, 1.24
                    )
                    loft = (0.0011 + 0.010 * top + 0.004 * fringe) * rand(0.45, 1.32) * (0.86 + 0.14 * curl)
                    if rng.random() < 0.027:
                        loft *= 1.6
                    bend = 0.14 * curl + rand(-0.065, 0.065)
                    width = rand(0.0022, 0.0041) * (0.42 + 0.58 * top) if game else rand(0.000039, 0.000065)
                    tile = rng.randrange(4) if top > 0.31 else rng.randrange(2, 6)
                    if game and fringe > 0.23:
                        width *= 0.49
                        length *= 0.82
                        loft *= 0.87
                    if game and top > 0.21 and rng.random() < 0.54:
                        # Denser, shorter cards under the silhouette layer.
                        loft *= 0.46
                        length *= 0.62
                        width *= 1.43
                        tile = rng.randrange(2)
                elif kind == 1:
                    axis = Vector((side, -0.12, 0.87 - 1.34 * ramp((abs(x) - 0.01) / 0.046)))
                    length = rand(0.0025, 0.0065)
                    loft = rand(0.00045, 0.0012)
                    width = 0.0011 if game else rand(0.000026, 0.000054)
                    bend = rand(-0.075, 0.075)
                    tile = rng.randrange(4, 8)
                else:
                    axis = Vector((x * 8, 0.015, -1))
                    length = (
                        rand(0.0032, 0.0067) * (0.51 + 0.55 * mask)
                        if kind == 2 and z < 1.551
                        else rand(0.00065, 0.0018)
                    )
                    loft = 0.51 * length
                    width = (0.00078 if kind == 2 else 0.00044) if game else rand(0.000033, 0.000074)
                    bend = rand(-0.22, 0.22)
                    tile = rng.randrange(4, 8)
                t = (axis - n * axis.dot(n)).normalized()
                across = n.cross(t).normalized()
                t = (t + across * rand(-0.19, 0.19)).normalized()
                across = n.cross(t).normalized()
                if game:
                    across = (across + n * rand(-0.52, 0.52)).normalized()
                steps = 6 if not game or kind == 0 and length > 0.017 else 3
                path = []
                for j in range(steps):
                    f = j / (steps - 1)
                    height = loft * (0.82 * f + 0.43 * sin(f * pi)) - min(0.00023, 0.13 * loft)
                    if kind == 0:
                        height -= length**2 * 4.6 * f * f
                    if kind >= 2:
                        height = length * (0.70 * f - 0.30 * f * f) - 0.00012
                    path.append(
                        p
                        + n * height
                        + t * (length * (0.54 * f + 0.46 * f * f))
                        + across * (bend * length * f * f)
                    )
                yield kind, path, across, width, tile, n


def strands(head, rest, rig):
    groups = [([], []) for _ in range(4)]
    for kind, path, _, width, _, _ in grow(head, rest, False):
        xyz, radius = groups[kind]
        for j, p in enumerate(path):
            xyz.extend(p)
            radius.append(width * (1 - 0.91 * (j / 5) ** 3))
    bone = rig.data.bones["mixamorig:Head"]
    for i, (name, (xyz, radius)) in enumerate(
        zip(("Scalp | short crop", "Brows", "Chin | short tuft", "Jaw | stubble"), groups)
    ):
        count = len(radius) // 6
        if not count:
            continue
        curves = bpy.data.hair_curves.new(name)
        curves.add_curves([6] * count)
        curves.attributes["position"].data.foreach_set("vector", np.asarray(xyz, dtype="f"))
        attr = curves.attributes.get("radius") or curves.attributes.new("radius", "FLOAT", "POINT")
        attr.data.foreach_set("value", np.asarray(radius, dtype="f"))
        obj = bpy.data.objects.new(name, curves)
        head.users_collection[0].objects.link(obj)
        obj.parent = rig
        obj.parent_type = "BONE"
        obj.parent_bone = bone.name
        obj.matrix_parent_inverse = (bone.matrix_local @ Matrix.Translation((0, bone.length, 0))).inverted()
        mat = bpy.data.materials.new(name)
        mat.use_nodes = True
        tree = mat.node_tree
        tree.nodes.clear()
        bs = tree.nodes.new("ShaderNodeBsdfHairPrincipled")
        bs.parametrization = "MELANIN"
        for key, val in [
            ("Melanin", 0.945 if i == 0 else 0.925),
            ("Melanin Redness", 0.055),
            ("Tint", (0.49, 0.37, 0.29, 1)),
            ("Roughness", 0.46 if i == 0 else 0.53),
            ("Radial Roughness", 0.53),
            ("Random Color", 0.09),
        ]:
            if key in bs.inputs:
                bs.inputs[key].default_value = val
        out = tree.nodes.new("ShaderNodeOutputMaterial")
        tree.links.new(bs.outputs[0], out.inputs[0])
        curves.materials.append(mat)
        print(name, count, flush=True)


def cards(head, rest, mesh, material):
    verts, faces, uvs, roots = [], [], [], []
    for kind, path, across, width, tile, normal in grow(head, rest, True):
        for j, p in enumerate(path):
            f = j / (len(path) - 1)
            r = across * (width * 0.5 * (1 - 0.87 * f * f))
            start = len(verts)
            verts.extend([p - r, p + r])
            roots.extend([normal, normal])
            uvs.extend([((tile + 0.022) / 8, 0.989 - 0.978 * f), ((tile + 0.978) / 8, 0.989 - 0.978 * f)])
            if j:
                face = (start - 2, start, start + 1, start - 1)
                faces.append(face)
    # ATLAS culls back faces. Both windings use the scalp normal so the
    # diffuse term stays continuous as the viewer moves across a ribbon.
    side = len(verts)
    faces += [tuple(i + side for i in reversed(f)) for f in faces]
    verts += verts
    uvs += uvs
    ob = mesh("hair", verts, faces, material)
    uv = ob.data.uv_layers.new()
    for l in ob.data.loops:
        uv.data[l.index].uv = uvs[l.vertex_index]
    if ob.data.validate():
        raise ValueError("Invalid groom topology")
    ob.data.normals_split_custom_set_from_vertices(roots + roots)
    ob.vertex_groups.new(name="mixamorig:Head").add(list(range(len(verts))), 1, "REPLACE")


def forearms(body, rig):
    """Short arm hair on the rigid forearm region, clear of the flexing joints."""
    m = body.data
    m.calc_loop_triangles()
    rng = random.Random(42873)
    for side in ("Left", "Right"):
        bone = rig.data.bones["mixamorig:" + side + "ForeArm"]
        axis = bone.tail_local - bone.head_local
        group = body.vertex_groups[bone.name]
        allowed = {
            v.index for v in m.vertices if any(g.group == group.index and g.weight > 0.998 for g in v.groups)
        }
        points, radii = [], []
        for tri in m.loop_triangles:
            if not all(i in allowed for i in tri.vertices):
                continue
            a, b, c = [m.vertices[i] for i in tri.vertices]
            count = tri.area * 172000
            for _ in range(int(count + rng.random())):
                u, v = rng.random(), rng.random()
                if u + v > 1:
                    u, v = 1 - u, 1 - v
                p = a.co * (1 - u - v) + u * b.co + v * c.co
                n = (a.normal * (1 - u - v) + b.normal * u + c.normal * v).normalized()
                t = (p - bone.head_local).dot(axis) / axis.length_squared
                if not 0.14 < t < 0.9 or n.z < -0.46:
                    continue
                tangent = (axis - n * axis.dot(n)).normalized()
                tangent = (tangent + tangent.cross(n) * rng.uniform(-0.34, 0.34)).normalized()
                length = rng.uniform(0.0023, 0.008) * (0.7 + 0.3 * abs(n.z))
                gauge = rng.uniform(0.000021, 0.000035)
                for f in (0, 0.34, 0.67, 1):
                    q = p + tangent * length * f + n * (length * (0.56 * f - 0.4 * f * f) - 0.00008)
                    points.extend(q)
                    radii.append(gauge * (1 - 0.85 * f * f))
        name = side + " | forearm down"
        count = len(radii) // 4
        if not count:
            continue
        curves = bpy.data.hair_curves.new(name)
        curves.add_curves([4] * count)
        curves.attributes["position"].data.foreach_set("vector", np.asarray(points, dtype="f"))
        rad = curves.attributes.get("radius") or curves.attributes.new("radius", "FLOAT", "POINT")
        rad.data.foreach_set("value", np.asarray(radii, dtype="f"))
        obj = bpy.data.objects.new(name, curves)
        body.users_collection[0].objects.link(obj)
        obj.parent = rig
        obj.parent_type = "BONE"
        obj.parent_bone = bone.name
        obj.matrix_parent_inverse = (bone.matrix_local @ Matrix.Translation((0, bone.length, 0))).inverted()
        mat = bpy.data.materials["Chin | short tuft"].copy()
        mat.name = name
        bs = next(n for n in mat.node_tree.nodes if n.type == "BSDF_HAIR_PRINCIPLED")
        bs.inputs["Melanin"].default_value = 0.65
        bs.inputs["Roughness"].default_value = 0.58
        curves.materials.append(mat)
        print(name, count, flush=True)
