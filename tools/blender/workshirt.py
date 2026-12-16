"""V6 fitting. All drafting coordinates are metres in armature rest space."""

from math import cos, exp, pi, sin

import bmesh
import bpy
from mathutils import Vector


def ease(t):
    t = min(1, max(0, t))
    return t * t * (3 - 2 * t)


def bell(t):
    return exp(-t * t)


def repair_fingertip(body):
    """Recover the isolated pinky influence surrounded by ring fingertip vertices."""
    pinky = body.vertex_groups["mixamorig:RightHandPinky1"]
    tip = body.vertex_groups["mixamorig:RightHandRing3"]
    verts = body.data.vertices
    candidates = {
        v.index: [] for v in verts if any(g.group == pinky.index and g.weight > 0.99 for g in v.groups)
    }
    for edge in body.data.edges:
        a, b = edge.vertices
        if a in candidates:
            candidates[a].append(verts[b])
        if b in candidates:
            candidates[b].append(verts[a])
    for index, ring in candidates.items():
        if len(ring) < 3 or not all(
            any(g.group == tip.index and g.weight > 0.7 for g in v.groups) for v in ring
        ):
            continue
        weights = {}
        for neighbor in ring:
            for g in neighbor.groups:
                weights[g.group] = weights.get(g.group, 0) + g.weight / len(ring)
        for name in [g.group for g in verts[index].groups]:
            body.vertex_groups[name].remove([index])
        for group, weight in weights.items():
            body.vertex_groups[group].add([index], weight, "REPLACE")
        print("Repaired ring fingertip", index, flush=True)


def anatomy(body, head):
    repair_fingertip(body)
    # The base stops at the collar and cuffs. Shape the exposed sternum
    # under the V, with two tendons descending from behind the mandible.
    for v in head.data.vertices:
        x, y, z = v.co
        if z > 1.52:
            continue
        throat = ease((0.04 - y) / 0.043)
        t = ease((1.49 - z) / 0.095)
        tendon = bell((abs(x) - 0.012 - 0.37 * (z - 1.409)) / 0.008) * bell((z - 1.457) / 0.046)
        hollow = bell(x / 0.014) * bell((z - 1.42) / 0.022)
        v.co.y -= throat * (0.030 * t + 0.0032 * tendon - 0.004 * hollow)
        v.co.z -= 0.048 * throat * t**5
        v.co.y -= 0.024 * ease((y - 0.086) / 0.05) * ease((1.506 - z) / 0.06)
        v.co.x *= 1 - 0.14 * ease((abs(x) - 0.063) / 0.04) * ease((1.50 - z) / 0.045)
    # Radius and ulna do not form a circular tube. Preserve the scanned
    # radial sections, widening the elbow, the heel of the hand and wrist.
    axis = Vector((0.173, -0.041, -0.159)).normalized()
    across = Vector((0.159, 0, 0.173)).normalized()
    depth = axis.cross(across)
    for v in body.data.vertices:
        side = 1 if v.co.x > 0 else -1
        p = Vector((abs(v.co.x), v.co.y, v.co.z))
        origin = Vector((0.356, 0.074, 1.219))
        t = (p - origin).dot(axis)
        q = p - origin - axis * t
        u, w = q.dot(across), q.dot(depth)
        elbow = 0.33 * bell((t + 0.009) / 0.039)
        wrist = 0.16 * bell((t - 0.218) / 0.044)
        grip = ease((t - 0.23) / 0.055)
        extensor = bell((t - 0.091) / 0.059) * bell((w - 0.011) / 0.026)
        p += across * u * (elbow + wrist + 0.07 * grip - 0.05 * extensor)
        p += depth * w * (1.25 * elbow + 0.74 * wrist + 0.042 * grip)
        p += across * (0.003 * bell((t - 0.008) / 0.021) - 0.0026 * bell((t - 0.08) / 0.05))
        p += axis * max(0, t - 0.234) * 0.048
        v.co = side * p.x, p.y, p.z
    for obj in (head, body):
        obj.data.update()


def ease_sleeve(x, y, z):
    # Smooth cap over the deltoid and release the tight horizontal ring
    # just above the elbow. Folds converge where sleeve meets armpit.
    s = 1 if x > 0 else -1
    a = abs(x)
    t = (a - 0.201) * 0.644 - (z - 1.403) * 0.765
    h = (a - 0.201) * 0.765 + (z - 1.403) * 0.644
    reach = ease((a - 0.18) / 0.062) * ease((0.277 - t) / 0.048)
    upper = bell((t - 0.11) / 0.093) * reach
    cap = bell((a - 0.218) / 0.057) * ease((z - 1.36) / 0.091)
    cut = 0.005 * bell((t - 0.139 + 0.31 * h) / 0.009) - 0.0035 * bell((t - 0.154 + 0.31 * h) / 0.013)
    cut += 0.0034 * bell((t - 0.105 - 0.61 * h) / 0.008) * bell((h + 0.019) / 0.038)
    width = 0.13 * upper - cut * reach / 0.064
    return x + s * (0.78 * h * width + 0.004 * cap), y + (y - 0.074) * width, z + 0.63 * h * width - 0.012 * cap


def free_edges(bm, select):
    # UV islands can contribute a pair of coincident boundaries.
    groups = {}
    for e in bm.edges:
        if e.is_boundary and all(select(v) for v in e.verts):
            key = tuple(sorted(tuple(round(x, 5) for x in v.co) for v in e.verts))
            groups.setdefault(key, []).append(e)
    return [es[0] for es in groups.values() if len(es) == 1]


KNEE_OFFSET = Vector((0, -0.043, 0.012))


def shoulder_rest(bones):
    """Keep the shoulder socket under the ear when mapping the UE clavicle."""
    # ATLAS aligns the upper spine to the neck and each clavicle to the
    # corresponding upper arm. The clavicle starts at the sternum. Its
    # pivot must sit in front of the cervical spine, even in the bind pose.
    spine = bones["mixamorig:Spine2"]
    neck = bones["mixamorig:Neck"]
    head = bones["mixamorig:Head"]
    neck.head.y = 0.043
    head.translate(Vector((0, 0.002 - head.head.y, 0)))
    spine.tail = neck.head
    neck.tail = head.head
    for side, sign in (("Left", 1), ("Right", -1)):
        clavicle = bones["mixamorig:" + side + "Shoulder"]
        arm = bones["mixamorig:" + side + "Arm"]
        clavicle.head = (sign * 0.050, -0.013, 1.440)
        arm.head = (sign * 0.195, 0.063, 1.404)
        clavicle.tail = arm.head
        forearm = bones["mixamorig:" + side + "ForeArm"]
        arm.tail = forearm.head = forearm.head + Vector((-sign * 0.010, 0.010, 0.010))


def leg_rest(bones):
    # KinemIQ measures the pelvis at the hip sockets, below the waist.
    # Preserve the spine and thigh heads while moving the root reference.
    hip = bones["mixamorig:Hips"]
    hip.head.z = 0.909
    for side in ("Left", "Right"):
        thigh = bones["mixamorig:" + side + "UpLeg"]
        shin = bones["mixamorig:" + side + "Leg"]
        knee = shin.head + KNEE_OFFSET
        thigh.tail = shin.head = knee


def slip_ons(mesh, material, assign):
    # Transverse sections keep the tread articulated across the toe break.
    # Each row gives distance forward, half width, outsole and vamp heights.
    stations = [
        (-0.106, 0.010, -0.024, 0.039),
        (-0.103, 0.022, -0.031, 0.056),
        (-0.095, 0.034, -0.036, 0.073),
        (-0.081, 0.043, -0.038, 0.081),
        (-0.058, 0.048, -0.038, 0.086),
        (-0.029, 0.048, -0.038, 0.086),
        (-0.009, 0.047, -0.036, 0.083),
        (0.014, 0.046, -0.033, 0.075),
        (0.038, 0.050, -0.035, 0.062),
        (0.055, 0.055, -0.038, 0.052),
        (0.073, 0.058, -0.039, 0.044),
        (0.084, 0.059, -0.039, 0.039),
        (0.096, 0.059, -0.039, 0.035),
        (0.108, 0.058, -0.039, 0.032),
        (0.122, 0.056, -0.037, 0.029),
        (0.137, 0.051, -0.032, 0.026),
        (0.151, 0.043, -0.029, 0.023),
        (0.161, 0.029, -0.024, 0.017),
        (0.163, 0.014, -0.020, 0.012),
    ]
    vs, fs, weights = [], [], []

    def ring(points, first, foot, toe=0.0, shin=0.0):
        base = len(vs)
        for i, p in enumerate(points):
            vs.append(p)
            weights.append({foot + "Foot": 1 - toe - shin, foot + "ToeBase": toe, foot + "Leg": shin})
            if not first:
                j = (i + 1) % len(points)
                fs.append((base + i - len(points), base + j - len(points), base + j, base + i))
        if first:
            fs.append(tuple(reversed(range(base, len(vs)))))
        return tuple(range(base, len(vs)))

    for sign, limb in ((1, "Left"), (-1, "Right")):
        foot = "mixamorig:" + limb
        for i, (z, width, bottom, top) in enumerate(stations):
            lip = bottom + 0.022
            wall = [
                (0.83, bottom),
                (0.96, bottom + 0.002),
                (1.0, bottom + 0.005),
                (1.0, lip - 0.005),
                (1.022, lip - 0.004),
                (1.022, lip - 0.001),
                (1.0, lip),
                (0.93, lip + 0.001),
                (0.94, lip + 0.004),
                (0.88, lip + 0.55 * (top - lip)),
                (0.67, lip + 0.86 * (top - lip)),
                (0.33, top),
            ]
            section = wall + [(-u, h) for u, h in reversed(wall)]
            center = sign * (0.147 + 0.005 * bell((z - 0.066) / 0.052) - 0.011 * ease((z - 0.105) / 0.060))
            end = ring(
                [(center + u * width, -z, h) for u, h in section],
                i == 0,
                foot,
                toe=0.93 * ease((z - 0.053) / 0.063),
            )
        fs.append(end)
        # Padded opening and dark sock disappear into the trousers. Blend
        # towards the shin above the ankle so the leg stays covered in flexion.
        for i, (h, width, depth, y, shin) in enumerate(
            [
                (0.018, 0.039, 0.041, 0.048, 0.0),
                (0.066, 0.044, 0.053, 0.043, 0.0),
                (0.084, 0.046, 0.054, 0.043, 0.13),
                (0.090, 0.045, 0.052, 0.043, 0.23),
                (0.093, 0.039, 0.047, 0.043, 0.38),
                (0.095, 0.035, 0.043, 0.042, 0.42),
                (0.135, 0.035, 0.040, 0.047, 0.94),
                (0.19, 0.036, 0.041, 0.048, 1.0),
            ]
        ):
            end = ring(
                [(sign * 0.147 + width * cos(a * pi / 16), y + depth * sin(a * pi / 16), h) for a in range(32)],
                i == 0,
                foot,
                shin=shin,
            )
        fs.append(end)
    obj = mesh("shoes", vs, fs, material)
    for i, values in enumerate(weights):
        assign(obj, i, values)


def trousers(pants):
    bm = bmesh.new()
    bm.from_mesh(pants.data)
    weights = bm.verts.layers.deform.active
    hip = pants.vertex_groups["mixamorig:Hips"].index
    # Follow the pelvis above the crease. Keep more thigh motion on the
    # front where the fabric folds into the lap during sit-to-stand.
    for v in bm.verts:
        _, y, z = v.co
        knee = bell((z - 0.51) / 0.201)
        v.co += KNEE_OFFSET * knee
        rear = ease((y - 0.01) / 0.12)
        amount = ease((z - 0.854 + 0.063 * rear) / (0.124 + 0.034 * rear))
        # A small pelvis contribution compresses the lap under a resting
        # palm as the hip flexes. Fade out before reaching the patella.
        lap = ease((z - 0.493) / 0.121) * (1 - ease((z - 0.738) / 0.135))
        pressure = 0.118 + (0.009 if v.co.x > 0 else 0.053) * bell((z - 0.615) / 0.056)
        amount += pressure * lap * (1 - ease((y + 0.031) / 0.069)) * (1 - amount)
        if amount:
            layer = v[weights]
            for i in list(layer.keys()):
                layer[i] *= 1 - amount
            layer[hip] = layer.get(hip, 0.0) + amount

    for waist in (True, False):
        edges = free_edges(bm, lambda v, waist=waist: v.co.z > 0.97 if waist else v.co.z < 0.11)
        if not edges:
            raise ValueError("Missing trouser opening")
        # An overlapping waistband and an inner cuff return for single-sided cloth.
        rows = (
            ((0.012, 0.002), (0.002, -0.001), (0.028, 0.004), (0.003, 0.002), (0, 0.003), (-0.012, 0.002))
            if waist
            else ((-0.002, 0.001), (0, 0.003), (0.005, 0.003), (0.023, 0.018), (0.015, 0.0))
        )
        for dz, inset in rows:
            geom = bmesh.ops.extrude_edge_only(bm, edges=edges)["geom"]
            edges = [e for e in geom if isinstance(e, bmesh.types.BMEdge)]
            for v in geom:
                if isinstance(v, bmesh.types.BMVert):
                    s = 1 if v.co.x > 0 else -1
                    center = Vector((0, 0.04, v.co.z)) if waist else Vector((s * 0.147, 0.05, v.co.z))
                    v.co -= (v.co - center).normalized() * inset
                    v.co.z += dz
                    if not waist and inset == 0:
                        v.co = v.co.lerp(Vector((s * 0.147, 0.046, v.co.z)), 0.80)
                        layer = v[weights]
                        layer.clear()
                        side = "Left" if s > 0 else "Right"
                        layer[pants.vertex_groups["mixamorig:" + side + "Leg"].index] = 1
    bm.to_mesh(pants.data)
    bm.free()
    pants.data.update()


def open_shirt(shirt):
    # Cut the two sides of the V through the front panel only. Preserve
    # UV seams, deform weights and cloth print by interpolating at the cut.
    bm = bmesh.new()
    bm.from_mesh(shirt.data)
    for side in (-1, 1):
        region = [
            f
            for f in bm.faces
            if any(v.co.z > 1.367 and v.co.y < 0.019 and abs(v.co.x) < 0.075 for v in f.verts)
        ]
        edges = {e for f in region for e in f.edges}
        verts = {v for f in region for v in f.verts}
        bmesh.ops.bisect_plane(
            bm,
            geom=list(verts) + list(edges) + region,
            dist=1e-6,
            plane_co=(0, 0, 1.381),
            plane_no=(-1.93 * side, 0, 1),
        )

    def notch(face):
        x, y, z = face.calc_center_median()
        return y < 0.011 and z > 1.381 + 1.93 * abs(x)

    bmesh.ops.delete(bm, geom=[f for f in bm.faces if notch(f)], context="FACES")
    # Turn the cuff and hem inwards along the original open edges. This
    # gives the fabric a dark return even with single-sided game materials.
    for hem in (False, True):

        def rim(v, hem=hem):
            x, _, z = v.co
            if hem:
                return z < 0.985
            return abs(x) > 0.28 and z < 1.278

        edges = free_edges(bm, rim)
        rows = [(0.0014, 0), (0.0012, 0.002), (0.0006, 0.011)]
        if not hem:
            rows.extend([(0.009, 0.013), (0.024, 0.011)])
        for inset, travel in rows:
            geom = bmesh.ops.extrude_edge_only(bm, edges=edges)["geom"]
            edges = [e for e in geom if isinstance(e, bmesh.types.BMEdge)]
            for v in geom:
                if not isinstance(v, bmesh.types.BMVert):
                    continue
                side = 1 if v.co.x > 0 else -1
                axis = Vector((0, 0, 1)) if hem else Vector((-0.644 * side, 0.02, 0.765)).normalized()
                center = Vector((0, 0.05, 0.97)) if hem else Vector((0.341 * side, 0.075, 1.23))
                radial = v.co - center
                radial -= axis * radial.dot(axis)
                v.co += axis * travel - radial.normalized() * inset
    bm.to_mesh(shirt.data)
    bm.free()
    shirt.data.update()


def spline(points, t):
    s = max(0, min(len(points) - 1.000001, (len(points) - 1) * t))
    j = int(s)
    a, b, c, d = [Vector(points[max(0, min(k, len(points) - 1))]) for k in range(j - 1, j + 3)]
    u = s - j
    return 0.5 * (2 * b + (c - a) * u + (2 * a - 5 * b + 4 * c - d) * u * u + (-a + 3 * b - 3 * c + d) * u**3)


# The seam, the fold and the outer edge run from the open chest, over
# the shoulder, to centre back. The fall follows the clavicle in depth.
SEAM = [
    (0.033, -0.030, 1.446),
    (0.052, -0.005, 1.470),
    (0.072, 0.024, 1.483),
    (0.081, 0.060, 1.495),
    (0.069, 0.091, 1.511),
    (0.039, 0.112, 1.515),
    (0, 0.119, 1.516),
]
ROLL = [
    (0.038, -0.038, 1.454),
    (0.060, -0.014, 1.488),
    (0.078, 0.020, 1.507),
    (0.079, 0.057, 1.516),
    (0.069, 0.093, 1.527),
    (0.043, 0.12, 1.535),
    (0, 0.129, 1.537),
]
FALL = [
    (0.076, -0.073, 1.398),
    (0.098, -0.043, 1.427),
    (0.124, -0.009, 1.451),
    (0.131, 0.056, 1.466),
    (0.117, 0.122, 1.47),
    (0.067, 0.156, 1.47),
    (0, 0.164, 1.47),
]


def open_collar(pin, vs, ws, fs, seams):
    def point(u, t):
        s = 1 if u > 0 else -1
        k = 1 - abs(u)
        root = spline(SEAM, k)
        roll = spline(ROLL, k)
        outer = spline(FALL, k)
        # Ease the left point out, and let the right one sit closer.
        front = bell(k / 0.22)
        outer.z += s * 0.003 * front
        outer.x += s * 0.004 * front
        outer.y -= s * 0.003 * front
        n = Vector((sin(pi * (0.15 + 0.85 * k)), -cos(pi * (0.15 + 0.85 * k)), 0))
        if t < 0:
            p = roll.lerp(root, -t) - n * (0.003 * sin(-t * pi))
        else:
            p = roll.lerp(outer, t)
            p += n * ((0.005 + 0.003 * front) * sin(pi * t) ** 0.85)
            p.z += 0.005 * sin(t * pi) * (0.65 + 0.35 * cos(5 * k))
            p.z += 0.0013 * front * sin(15 * k + 3 * t) * t
        p.x *= s
        if p.y < 0.025 and p.z < 1.471:
            hit = pin(p.x, p.z, 0, optional=True)
            if hit and hit[0].y < 0.02:
                clearance = min(0, hit[0].y - 0.005 - 0.003 * front - p.y)
                p.y += clearance * ease((1.471 - p.z) / 0.019) * ease((0.025 - p.y) / 0.019)
        if p.y > 0.08:
            p.y += 0.006 * sin(t * pi) * ease((p.y - 0.08) / 0.05)
        return p

    def weights(p):
        n = 0.3 * ease((p.z - 1.463) / 0.084)
        side = "Left" if p.x > 0 else "Right"
        shoulder = 0.29 * ease((abs(p.x) - 0.065) / 0.071)
        return {
            "mixamorig:Neck": n,
            "mixamorig:Spine2": 1 - n - shoulder,
            "mixamorig:" + side + "Shoulder": shoulder,
        }

    def grid(a, b, fn, tex):
        for j in range(b + 1):
            for i in range(a + 1):
                u = i / a
                v = j / b
                p, w = fn(u, v)
                k = len(vs)
                vs.append(p)
                ws.append(w)
                seams.append(tex(u, v))
                if i and j:
                    fs.append((k - a - 2, k - 1, k, k - a - 1))

    # Main front overlap ends below the open neck.
    def placket(u, v):
        z = 1.005 + 0.376 * v
        x = 0.027 * (u - 0.5) + 0.0013 * sin(v * 17)
        return pin(x, z, 0.00035 + 0.0034 * ease(min(u, 1 - u) * 12))

    grid(8, 72, placket, lambda u, v: (0.01 + 0.98 * u, 0.01 + 0.98 * v))
    # The bound sides of the V run continuously into the roll.
    for side in (-1, 1):

        def binding(u, v, side=side):
            z = 1.376 + 0.084 * v
            x = side * (max(0, (z - 1.381) / 1.93) + 0.0002 + 0.014 * u)
            p, w = pin(x, z, 0.002 + sin(pi * u) * 0.0016, optional=True) or (None, None)
            if p is None or p.y > 0.02:
                p = Vector((x, -0.089 + v * 0.069, z))
                w = weights(p)
            return p, w

        grid(5, 28, binding, lambda u, v: (0.01 + 0.98 * u, 0.01 + 0.98 * v))
    # One continuous turned collar. Non-uniform rows round the roll tightly.
    rows = [
        -1,
        -0.74,
        -0.45,
        -0.18,
        -0.06,
        0,
        0.018,
        0.045,
        0.10,
        0.19,
        0.30,
        0.42,
        0.55,
        0.67,
        0.79,
        0.89,
        0.95,
        0.976,
        1,
    ]

    def fall(u, v):
        p = point(2 * u - 1, rows[round(v * (len(rows) - 1))])
        return p, weights(p)

    grid(88, len(rows) - 1, fall, lambda u, v: (0.006 + 0.988 * (1 - v), 0.007 + 0.986 * u))


def thickness(trim):
    # Preserve all weights when applying a narrow double-turned edge.
    bpy.context.view_layer.objects.active = trim
    for mod in list(trim.modifiers):
        if mod.type == "ARMATURE":
            trim.modifiers.remove(mod)
    solid = trim.modifiers.new("Cotton • two plies", "SOLIDIFY")
    solid.thickness = 0.00165
    solid.offset = 0
    solid.use_even_offset = False
    bpy.ops.object.modifier_apply(modifier=solid.name)
    bevel = trim.modifiers.new("Pressed edges", "BEVEL")
    bevel.width = 0.00042
    bevel.segments = 2
    bevel.limit_method = "ANGLE"
    bevel.angle_limit = 1.04
    bpy.ops.object.modifier_apply(modifier=bevel.name)
    trim.modifiers.new("Skin", "ARMATURE").object = trim.parent
    for f in trim.data.polygons:
        f.use_smooth = True


def compression(x, y, z):
    """Uneven folds gathered at the waist and tension below each armpit."""
    a = abs(x)
    left = x > 0

    def roll(dist, width):
        return bell(dist / width) - 0.75 * bell((dist - 0.014) / (0.007 + 0.22 * width))

    # Seams compress the two sides differently. The button band stays stiff.
    seam = ease((a - 0.012) / 0.055)
    low = roll(z - 1.026 + x * 0.17 - 0.013 * sin(20 * x), 0.018) * 0.004
    low += roll(z - 1.088 - 0.020 * sin(23 * x + 0.6), 0.021) * 0.006 * bell((x + 0.073) / 0.11)
    low += roll(z - 1.131 + 0.41 * x, 0.013) * 0.006 * bell((x - 0.116) / 0.071)
    low += roll(z - 1.145 - 0.44 * x, 0.011) * 0.004 * bell((x + 0.11) / 0.064)
    side = bell((a - 0.147) / 0.058)
    diagonal = roll(z - 1.179 - (a - 0.083) * 0.59, 0.018) * side * 0.009
    diagonal += roll(z - 1.233 - 0.34 * (a - 0.12), 0.013) * side * 0.004
    diagonal += roll(z - 1.35 + (0.43 if left else 0.28) * (a - 0.11), 0.011) * side * 0.0034
    return (0.24 + 0.76 * seam) * low + diagonal


def seated(aim, turn, rig):
    # Rotate the pelvis before aiming the legs. Bending the entire upper
    # body at one spine joint collapses the shirt just below the ribs.
    turn("Hips", (1, 0, 0), 0.28)
    turn("Spine", (1, 0, 0), 0.181)
    turn("Spine1", (1, 0, 0), 0.117)
    turn("Spine2", (0, 0, 1), 0.137)
    turn("Neck", (1, 0, 0), -0.254)
    turn("Neck", (0, 0, 1), 0.162)
    turn("Head", (0, 0, 1), 0.43)
    turn("Head", (1, 0, 0), -0.102)
    for sign, side in [(-1, "Right"), (1, "Left")]:
        aim(side + "UpLeg", (0.35 * sign, -1, 0.135 if sign < 0 else 0.17))
        aim(side + "Leg", (0.028 * sign, -0.13, -1))
        turn(side + "Shoulder", (0, 0, 1), -0.148 * sign)
        aim(side + "Arm", (0.227 * sign, -0.56, -1))
        aim(side + "ForeArm", (-0.59 * sign, -1, -0.38 if sign < 0 else -0.33))
        aim(side + "Hand", (-0.20 * sign, -0.46, -1))

        def joint(name, side=side):
            return rig.pose.bones["mixamorig:" + side + "Hand" + name]

        # Relax towards the palm. Compute the flexion axis from the
        # knuckles rather than assuming identical local axes left and right.
        axis = (joint("Index1").head - joint("Pinky1").head).normalized()
        direction = (joint("Middle1").head - joint("").head).normalized()
        if axis.cross(direction).x * sign > 0:
            axis.negate()
        for digit, base in zip(("Index", "Middle", "Ring", "Pinky"), (0.19, 0.26, 0.32, 0.39)):
            for j, angle in enumerate((base, 0.47, 0.21)):
                turn(side + "Hand" + digit + str(j + 1), axis, angle)
        turn(side + "HandThumb1", axis, 0.24)


def yoke(shirt):
    # Correct the source skin at the clavicle before transferring weights.
    # A shrug should lift the sleeve and outer shoulder, not the sternum.
    spine = shirt.vertex_groups["mixamorig:Spine2"]
    pelvis = shirt.vertex_groups["mixamorig:Hips"]
    waist = shirt.vertex_groups["mixamorig:Spine"]
    for v in shirt.data.vertices:
        x, _, z = v.co
        # Taper the trapezius into the sleeve cap. Keep the placket and the
        # collar stand in place while softening the raised outer shoulder.
        cap = ease((abs(x) - 0.078) / 0.127) * (1 - ease((abs(x) - 0.21) / 0.102))
        v.co.z -= 0.023 * cap * ease((z - 1.278) / 0.160)
        # The inherited skin wraps onto the thighs. With two hem slots
        # reserved, pruning to four weights then causes abrupt switches
        # between the thigh and hem. Keep the cloth attached to the hips.
        for index, weight in [(g.group, g.weight) for g in v.groups]:
            group = shirt.vertex_groups[index]
            if group.name.endswith("UpLeg"):
                group.remove([v.index])
                pelvis.add([v.index], weight, "ADD")
            elif group.name.endswith("Arm") and abs(x) < 0.23:
                bottom = (1 - ease((z - 1.19) / 0.08)) * (1 - ease((abs(x) - 0.19) / 0.04))
                chest = (1 - ease((abs(x) - 0.134) / 0.055)) * ease((z - 1.21) / 0.075)
                fraction = min(1, bottom + chest)
                group.add([v.index], weight * fraction, "SUBTRACT")
                if bottom:
                    waist.add([v.index], weight * bottom, "ADD")
                if fraction > bottom:
                    spine.add([v.index], weight * (fraction - bottom), "ADD")
        shield = (1 - ease((abs(x) - 0.049) / 0.16)) * ease((z - 1.27) / 0.124)
        if shield < 0.0001:
            continue
        total = 0
        for influence in list(v.groups):
            group = shirt.vertex_groups[influence.group]
            if not group.name.endswith(("Shoulder", "Arm")):
                continue
            remove = 0.93 * shield * influence.weight
            total += remove
            group.add([v.index], remove, "SUBTRACT")
        if total:
            spine.add([v.index], total, "ADD")


def bunk():
    """Mattress and bed frame for the pose scene. Excluded from the GLB."""

    def material(name, rgb, metal, freq):
        mat = bpy.data.materials.new(name)
        tree = mat.node_tree
        bs = tree.nodes.get("Principled BSDF")
        bs.inputs["Roughness"].default_value = 0.73 if not metal else 0.37
        bs.inputs["Metallic"].default_value = metal
        tex = tree.nodes.new("ShaderNodeTexCoord")
        noise = tree.nodes.new("ShaderNodeTexNoise")
        noise.inputs["Scale"].default_value = freq
        noise.inputs["Detail"].default_value = 4
        noise.inputs["Roughness"].default_value = 0.73
        tree.links.new(tex.outputs["Object"], noise.inputs["Vector"])
        ramp = tree.nodes.new("ShaderNodeValToRGB")
        for e, val in zip(ramp.color_ramp.elements, (0.36, 1.65)):
            e.color = (*(c * val for c in rgb), 1)
        tree.links.new(noise.outputs[0], ramp.inputs["Fac"])
        tree.links.new(ramp.outputs[0], bs.inputs["Base Color"])
        bump = tree.nodes.new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = 0.23
        bump.inputs["Distance"].default_value = 0.0021
        tree.links.new(noise.outputs[0], bump.inputs["Height"])
        tree.links.new(bump.outputs[0], bs.inputs["Normal"])
        return mat

    def pad(name, center, size, bevel, mat, wrinkle=0):
        bpy.ops.mesh.primitive_cube_add(size=1, location=center)
        ob = bpy.context.object
        ob.name = name
        ob.dimensions = size
        bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
        ob.data.materials.append(mat)
        bm = bmesh.new()
        bm.from_mesh(ob.data)
        bmesh.ops.bevel(bm, geom=list(bm.edges), offset=bevel, segments=5, affect="EDGES")
        if wrinkle:
            bmesh.ops.subdivide_edges(
                bm, edges=[e for e in bm.edges if e.calc_length() > 0.05], cuts=60, use_grid_fill=True
            )
            for v in bm.verts:
                x, y, z = v.co
                d = sin(36 * x + 13 * z + 4 * sin(5 * x)) + 0.35 * sin(109 * x + 28 * y + 10 * z)
                v.co.z += wrinkle * (0.003 * d + 0.005 * sin(x * 14 + y * 6) - 0.027 * bell(x / 0.29))
                v.co.y += 0.004 * wrinkle * d
        bm.to_mesh(ob.data)
        bm.free()
        for f in ob.data.polygons:
            f.use_smooth = True
        return ob

    canvas = material("Washed denim • mattress", (0.054, 0.086, 0.106), 0, 135)
    frame = material("Drawn steel • bunk", (0.091, 0.083, 0.072), 0.73, 72)
    pad("Cot • steel edge", (0, 0.131, 0.696), (1.99, 0.625, 0.061), 0.012, frame)
    pad("Cot • canvas", (0, 0.125, 0.784), (1.95, 0.61, 0.138), 0.044, canvas, 1)
    pad("Cot • folded blanket", (0.641, 0.145, 0.884), (0.45, 0.519, 0.087), 0.038, canvas, 0.73)
    for x in (-0.72, 0.72):
        pad("Cot • leg", (x, -0.123, 0.468), (0.043, 0.045, 0.444), 0.011, frame)
