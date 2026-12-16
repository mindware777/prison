"""Hero props for the demo's places (mess hall, laundry, Block 09's day
room, the yard) built in Blender: bevelled edges, lathed and swept parts,
ambient occlusion baked into the color attribute, world-scaled box UVs for
the game's tiling PBR sets (tools/building/materials.py).

Run from the repository root:

    BLENDER=~/App/blender-5.3.0-linux-x64/blender
    "$BLENDER" -b --factory-startup --python-exit-code 1 -P tools/blender/props.py -- game [names...]
    "$BLENDER" -b --factory-startup --python-exit-code 1 -P tools/blender/props.py -- review [names...]

- `game` writes assets/custom/props/<name>.glb: one object per material,
  named after it (src/props.rs maps the names onto the building kit), and
  an empty `slot__<prop>` wherever a prop holds another (trays on the
  mess tables), which the game draws as its own instance.
- `review` renders each prop with the game's textures to
  arts/renders/props/<name>.png and a contact sheet props.png.

Food is modelled piece by piece (scooped mash with pooled gravy, peas and
beans dropped into heaps, a seared patty) on the food_* map sets from
tools/building/materials.py; the bread roll and apple are Poly Haven scans
(tools/fetch_assets.py) decimated here, keeping their own UVs and maps.

Props are authored in the game's axes (+Y up, +Z north, meters), origin on
the floor; game (x, y, z) becomes Blender (x, -z, y) and the glTF exporter
turns it back.
"""

import math
import random
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector, noise

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets/custom/props"
TEX = ROOT / "assets/custom/building"
RENDERS = ROOT / "arts/renders/props"

args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
mode = args[0] if args else "game"
only = args[1:]

# name: (texture set or None, meters per repeat, tint or flat color, emissive)
# Mirrors src/props.rs.
MATS = {
    "steel": ("steel_paint", 1.5, None, False),
    "stainless": ("stainless", 1.0, None, False),
    "chrome": ("stainless", 0.6, (1.3, 1.3, 1.3), False),
    "rust": ("rust", 2.0, None, False),
    "grate": ("grate", 1.0, None, False),
    "concrete": ("concrete_ext", 4.0, None, False),
    "yellow": ("steel_paint", 1.5, (2.6, 1.75, 0.22), False),
    "green": ("steel_paint", 1.5, (0.55, 0.75, 0.6), False),
    "enamel": ("steel_paint", 1.5, (2.5, 2.4, 2.2), False),
    "linen": ("fabric", 0.5, (1.12, 1.1, 1.02), False),
    "orange": ("fabric", 0.5, (1.0, 0.3, 0.07), False),
    "canvas": ("fabric", 0.5, (0.62, 0.57, 0.45), False),
    "fabric_dark": ("fabric", 0.5, (0.16, 0.17, 0.19), False),
    "wood": ("wood", 1.0, None, False),
    "tray": ("plastic", 0.5, (0.34, 0.42, 0.5), False),
    "cup": ("plastic", 0.5, (1.1, 1.1, 1.06), False),
    "drum": ("plastic", 0.5, (0.16, 0.3, 0.8), False),
    "bucket": ("plastic", 0.5, (1.15, 0.85, 0.08), False),
    "spork": ("plastic", 0.5, (1.1, 0.55, 0.15), False),
    "rubber": (None, 1.0, (0.035, 0.035, 0.035), False),
    "glass": (None, 1.0, (0.02, 0.025, 0.03), False),
    "dark": (None, 1.0, (0.05, 0.05, 0.05), False),
    "paint_white": (None, 1.0, (0.7, 0.7, 0.66), False),
    "paper": (None, 1.0, (0.78, 0.77, 0.72), False),
    "carton": (None, 1.0, (0.12, 0.3, 0.62), False),
    # Food: tools/building/materials.py food_* sets (neutral ones tinted).
    "food_mash": ("food_mash", 0.15, None, False),
    "food_meat": ("food_meat", 0.12, None, False),
    "food_gravy": ("food_wet", 0.15, (0.3, 0.13, 0.045), False),
    "food_sauce": ("food_wet", 0.15, (0.68, 0.17, 0.04), False),
    "food_jello": ("food_wet", 0.15, (0.58, 0.02, 0.025), False),
    "food_soup": ("food_wet", 0.15, (0.58, 0.28, 0.08), False),
    "food_broth": ("food_wet", 0.15, (0.32, 0.3, 0.12), False),
    "food_bean": ("food_skin", 0.05, (0.95, 0.42, 0.13), False),
    "food_pea": ("food_skin", 0.05, (0.15, 0.33, 0.05), False),
    "food_carrot": ("food_skin", 0.05, (1.0, 0.28, 0.035), False),
    "food_corn": ("food_skin", 0.05, (1.45, 0.95, 0.12), False),
    "food_greens": ("food_skin", 0.05, (0.2, 0.33, 0.07), False),
    # Poly Haven scans (own UVs, maps from materials.py scans()).
    "scan_apple": ("scan_apple", None, None, False),
    "scan_bun": ("scan_bun", None, None, False),
    "lamp": (None, 1.0, (5.0, 5.3, 5.5), True),
    "lamp_warm": (None, 1.0, (6.0, 4.6, 3.0), True),
    "led": (None, 1.0, (0.3, 2.5, 0.6), True),
    "screen": (None, 1.0, (0.25, 0.4, 0.5), True),
}

# Soft shapes: smooth everywhere, no hard edges split by angle.
ORGANIC = {m for m in MATS if m.startswith(("food_", "scan_"))} | {"linen", "orange", "canvas"}

# Poly Haven food scans: (model, node, target vertex count).
SCANS = {
    "apple": ("food_apple_01", "food_apple_01", 700),
    "bun": ("hamburger_buns", "hamburger_buns_02", 600),
}
_scan_cache = {}


def scan_data(key):
    """Decimated scan mesh in game axes: (verts, faces, face uvs)."""
    if key in _scan_cache:
        return _scan_cache[key]
    model, node, target = SCANS[key]
    path = ROOT / "assets/polyhaven/models" / model / f"{model}_2k.gltf"
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(path))
    new = [o for o in bpy.data.objects if o not in before]
    ob = next(o for o in new if o.name.startswith(node) and o.type == "MESH")
    mod = ob.modifiers.new("dec", "DECIMATE")
    mod.ratio = min(1.0, target / len(ob.data.vertices))
    me = ob.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    inv = GAME_TO_BLENDER.inverted()
    verts = [(inv @ v.co.to_4d()).xyz.copy() for v in me.vertices]
    uvl = me.uv_layers.active.data
    faces = [tuple(f.vertices) for f in me.polygons]
    uvs = [tuple(tuple(uvl[li].uv) for li in f.loop_indices) for f in me.polygons]
    for o in new:
        bpy.data.objects.remove(o, do_unlink=True)
    _scan_cache[key] = (verts, faces, uvs)
    return _scan_cache[key]


def nz(x, z, f, seed=0, y=0.0):
    """Perlin noise in about -1..1 at (x, z) meters, `f` features per meter."""
    return noise.noise(Vector((x * f + seed * 7.13, y * f + seed * 3.71, z * f)))


class Pile:
    """Height grid for dropping small pieces (peas, beans) into a heap:
    each piece rolls downhill until it rests (a rough angle of repose)."""

    def __init__(self, base, bounds=None, cell=0.0015):
        self.base, self.cell, self.h, self.bounds = base, cell, {}, bounds

    def _cells(self, x, z, r):
        c, n = self.cell, int(r / self.cell) + 1
        i0, k0 = round(x / c), round(z / c)
        for i in range(i0 - n, i0 + n + 1):
            for k in range(k0 - n, k0 + n + 1):
                if (i * c - x) ** 2 + (k * c - z) ** 2 <= r * r:
                    yield (i, k)

    def _rest(self, x, z, r):
        return max([self.h.get(c, self.base) for c in self._cells(x, z, r * 0.7)] or [self.base])

    def drop(self, x, z, r, sink=0.75):
        """Where a piece of radius `r` dropped at (x, z) comes to rest:
        returns (x, y center, z)."""
        b = self.bounds
        for _ in range(12):
            here = self._rest(x, z, r)
            best = None
            for k in range(8):
                a = k * math.pi / 4
                nx, nz_ = x + math.cos(a) * r * 1.2, z + math.sin(a) * r * 1.2
                if b and not (b[0] + r <= nx <= b[1] - r and b[2] + r <= nz_ <= b[3] - r):
                    continue
                h = self._rest(nx, nz_, r)
                if h < here - r * 1.1 and (best is None or h < best[0]):
                    best = (h, nx, nz_)
            if best is None:
                break
            x, z = best[1], best[2]
        y = self._rest(x, z, r) + r * sink
        for c in self._cells(x, z, r * 0.9):
            self.h[c] = max(self.h.get(c, self.base), y + r * 0.85)
        return x, y, z


GAME_TO_BLENDER = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))

def V(*a):
    return Vector(a[0] if len(a) == 1 else a)


def yaw_matrix(a):
    """Rotation about the game's +Y (as glam's Quat::from_rotation_y)."""
    c, s = math.cos(a), math.sin(a)
    return Matrix(((c, 0, s, 0), (0, 1, 0, 0), (-s, 0, c, 0), (0, 0, 0, 1)))


def look_at_matrix(d):
    """Rotation taking +Z to direction `d`."""
    return Vector((0, 0, 1)).rotation_difference(d.normalized()).to_matrix().to_4x4()


class Prop:
    """Geometry per material, in game coordinates."""

    def __init__(self, name, ao=0.5, res=0.06, walls=()):
        self.name = name
        self.parts = {}
        self.ao = ao  # occlusion distance (m)
        self.res = res  # longest edge before the bake subdivides (m)
        self.walls = walls  # extra occluders: ("x"|"z", plane, sign)
        self.xf = Matrix.Identity(4)
        self.slots = []  # (prop name, matrix): drawn by the game as instances

    # -- plumbing -----------------------------------------------------------

    def add(self, mat, bm, matrix=None):
        if mat not in MATS:
            raise KeyError(mat)
        m = self.xf @ matrix if matrix is not None else self.xf
        bmesh.ops.transform(bm, matrix=m, verts=bm.verts)
        if m.determinant() < 0:
            bmesh.ops.reverse_faces(bm, faces=bm.faces)
        me = bpy.data.meshes.new("tmp")
        bm.to_mesh(me)
        bm.free()
        self.parts.setdefault(mat, bmesh.new()).from_mesh(me)
        bpy.data.meshes.remove(me)

    def at(self, matrix):
        """Context: everything added inside is transformed by `matrix`."""
        prop = self

        class Ctx:
            def __enter__(self):
                self.saved = prop.xf
                prop.xf = prop.xf @ matrix

            def __exit__(self, *e):
                prop.xf = self.saved

        return Ctx()

    def slot(self, name, matrix):
        """Another prop at `matrix`, drawn by the game as its own instance
        (an empty `slot__<name>` in the GLB). Review renders inline it."""
        m = self.xf @ matrix
        if mode == "review":
            with self.at(matrix):
                PROPS[name][0](self)
        else:
            self.slots.append((name, m))

    # -- primitives ---------------------------------------------------------

    def scan(self, mat, key, at, yaw=0.0, scale=1.0):
        """A Poly Haven scan (SCANS), origin on its base, keeping its UVs."""
        verts, faces, uvs = scan_data(key)
        bm = bmesh.new()
        uv = bm.loops.layers.uv.new("UVMap")
        bv = [bm.verts.new(v) for v in verts]
        for f, fu in zip(faces, uvs):
            try:
                face = bm.faces.new([bv[i] for i in f])
            except ValueError:
                continue
            face.smooth = True
            for l, t in zip(face.loops, fu):
                l[uv].uv = t
        self.add(mat, bm, Matrix.Translation(V(at)) @ yaw_matrix(yaw) @ Matrix.Scale(scale, 4))

    def surface(self, mat, center, radius, height, rings=12, seg=32, skirt=None):
        """Heightfield over a star-shaped domain around `center` (x, z):
        `radius(a)` is the edge distance at angle a, `height(x, z, t)` the
        surface y (t = 0 center .. 1 edge). `skirt(x, z, y)` gives the y
        the edge drops to (a visible rim), or None."""
        cx, cz = center
        bm = bmesh.new()
        c = bm.verts.new((cx, height(cx, cz, 0.0), cz))
        rings_v = []
        for i in range(1, rings + 1):
            t = (i / rings) ** 0.8
            ring = []
            for j in range(seg):
                a = 2 * math.pi * j / seg
                r = radius(a) * t
                x, z = cx + math.cos(a) * r, cz + math.sin(a) * r
                ring.append(bm.verts.new((x, height(x, z, t), z)))
            rings_v.append(ring)
        faces = []
        for j in range(seg):
            k = (j + 1) % seg
            faces.append(bm.faces.new((c, rings_v[0][k], rings_v[0][j])))
            for a, b in zip(rings_v, rings_v[1:]):
                faces.append(bm.faces.new((a[j], a[k], b[k], b[j])))
        if skirt is not None:
            last = rings_v[-1]
            low = [bm.verts.new((v.co.x, skirt(v.co.x, v.co.z, v.co.y), v.co.z)) for v in last]
            for j in range(seg):
                k = (j + 1) % seg
                faces.append(bm.faces.new((last[j], last[k], low[k], low[j])))
        for f in faces:
            f.smooth = True
        self.add(mat, bm)

    def box(self, mat, lo, hi, bevel=0.004, seg=2):
        lo, hi = V(lo), V(hi)
        size = hi - lo
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1.0)
        for v in bm.verts:
            v.co = Vector((v.co.x * size.x, v.co.y * size.y, v.co.z * size.z)) + (lo + hi) / 2
        b = min(bevel, min(size) * 0.45)
        if b > 1e-4:
            bmesh.ops.bevel(bm, geom=list(bm.edges), offset=b, segments=seg, profile=0.5, affect="EDGES", clamp_overlap=True)
        self.add(mat, bm)

    def obox(self, mat, center, size, matrix, bevel=0.004, seg=2):
        """Box of `size` centered at the origin, moved by `matrix` then to `center`."""
        with self.at(Matrix.Translation(V(center)) @ matrix):
            s = V(size) / 2
            self.box(mat, -s, s, bevel, seg)

    def cyl(self, mat, a, b, r, seg=24, bevel=0.0, caps=True, r2=None):
        a, b = V(a), V(b)
        d = b - a
        bm = bmesh.new()
        bmesh.ops.create_cone(bm, cap_ends=caps, cap_tris=False, segments=seg, radius1=r, radius2=r if r2 is None else r2, depth=d.length)
        if bevel > 0 and caps:
            rim = [e for e in bm.edges if any(len(f.verts) > 4 for f in e.link_faces)]
            bmesh.ops.bevel(bm, geom=rim, offset=bevel, segments=2, profile=0.5, affect="EDGES", clamp_overlap=True)
        self.add(mat, bm, Matrix.Translation((a + b) / 2) @ look_at_matrix(d))

    def lathe(self, mat, prof, at=(0, 0, 0), seg=32, axis=None, smooth=True):
        """Surface of revolution about +Y (or `axis`) through `at`. `prof`
        is [(radius, height)], ordered so that the surface's outside is on
        the left walking along it (bottom outward, up, top inward)."""
        bm = bmesh.new()
        rings = []
        for (r, y) in prof:
            if r < 1e-6:
                rings.append([bm.verts.new((0, y, 0))])
            else:
                rings.append([bm.verts.new((r * math.cos(t), y, r * math.sin(t))) for t in (2 * math.pi * j / seg for j in range(seg))])
        for i in range(len(rings) - 1):
            ra, rb = rings[i], rings[i + 1]
            for j in range(seg):
                k = (j + 1) % seg
                if len(ra) == 1 and len(rb) == 1:
                    continue
                if len(ra) == 1:
                    f = (ra[0], rb[j], rb[k])
                elif len(rb) == 1:
                    f = (ra[j], rb[0], ra[k])
                else:
                    f = (ra[j], rb[j], rb[k], ra[k])
                try:
                    bm.faces.new(f)
                except ValueError:
                    pass
        for f in bm.faces:
            f.smooth = smooth
        m = Matrix.Translation(V(at))
        if axis is not None:
            m = m @ Vector((0, 1, 0)).rotation_difference(V(axis).normalized()).to_matrix().to_4x4()
        self.add(mat, bm, m)

    def ring(self, mat, center, axis, R, r, seg=32, rseg=10):
        """Torus about `axis`."""
        prof = []
        for i in range(rseg + 1):
            t = 2 * math.pi * i / rseg
            prof.append((R + r * math.cos(t), r * math.sin(t)))
        self.lathe(mat, prof, center, seg, axis)

    def tube(self, mat, pts, r, seg=10, bend=0.06, caps=True):
        """Round tube along a polyline with filleted corners."""
        pts = [V(p) for p in pts]
        path = [pts[0]]
        for i in range(1, len(pts) - 1):
            p0, p1, p2 = pts[i - 1], pts[i], pts[i + 1]
            d0, d1 = (p1 - p0).normalized(), (p2 - p1).normalized()
            ang = d0.angle(d1, 0.0)
            if ang < 1e-3:
                path.append(p1)
                continue
            cut = min(bend * math.tan(ang / 2), (p1 - p0).length * 0.45, (p2 - p1).length * 0.45)
            a, b = p1 - d0 * cut, p1 + d1 * cut
            n = max(3, int(ang / 0.2))
            for k in range(n + 1):
                t = k / n
                # Quadratic Bezier through the corner.
                path.append(a * (1 - t) ** 2 + p1 * 2 * t * (1 - t) + b * t * t)
        path.append(pts[-1])
        bm = bmesh.new()
        rings = []
        T = (path[1] - path[0]).normalized()
        N = T.orthogonal().normalized()
        for i, c in enumerate(path):
            if i < len(path) - 1:
                Tn = (path[i + 1] - c).normalized() if i == 0 else ((path[i + 1] - c).normalized() + (c - path[i - 1]).normalized()).normalized()
            else:
                Tn = (c - path[i - 1]).normalized()
            # Parallel transport of the frame.
            N = (N - Tn * N.dot(Tn)).normalized()
            B = Tn.cross(N)
            rings.append([bm.verts.new(c + (N * math.cos(t) + B * math.sin(t)) * r) for t in (2 * math.pi * j / seg for j in range(seg))])
        for i in range(len(rings) - 1):
            for j in range(seg):
                k = (j + 1) % seg
                f = bm.faces.new((rings[i][j], rings[i][k], rings[i + 1][k], rings[i + 1][j]))
                f.smooth = True
        if caps:
            bm.faces.new(rings[0][::-1])
            bm.faces.new(rings[-1])
        self.add(mat, bm)

    def blob(self, mat, center, radii, seed=0, amp=0.25, freq=2.0, floor=None, sub=3):
        """Lumpy ellipsoid (food, cloth heaps), optionally flat below `floor`."""
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=sub, radius=1.0)
        off = Vector((seed * 7.31, seed * 3.17, seed * 5.53))
        c, rad = V(center), V(radii)
        for v in bm.verts:
            n = v.co.normalized()
            k = 1 + amp * noise.noise(n * freq + off)
            p = Vector((n.x * rad.x, n.y * rad.y, n.z * rad.z)) * k + c
            if floor is not None:
                p.y = max(p.y, floor)
            v.co = p
        for f in bm.faces:
            f.smooth = True
        self.add(mat, bm)

    def cloth(self, mat, lo, hi, seed=0, round_=0.012, droop=0.004):
        """Folded textile: soft box with a slight sag and wrinkles."""
        lo, hi = V(lo), V(hi)
        size = hi - lo
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1.0)
        for v in bm.verts:
            v.co = Vector((v.co.x * size.x, v.co.y * size.y, v.co.z * size.z)) + (lo + hi) / 2
        bmesh.ops.bevel(bm, geom=list(bm.edges), offset=min(round_, min(size) * 0.45), segments=3, profile=0.6, affect="EDGES", clamp_overlap=True)
        for _ in range(3):
            long = [e for e in bm.edges if e.calc_length() > 0.1]
            if not long:
                break
            bmesh.ops.subdivide_edges(bm, edges=long, cuts=1, use_grid_fill=True)
        off = Vector((seed * 1.7, seed * 2.3, seed * 0.9))
        c = (lo + hi) / 2
        for v in bm.verts:
            p = v.co
            u = (p - c)
            top = p.y > c.y
            sag = droop * (1 - (2 * u.x / size.x) ** 2) * (1 - (2 * u.z / size.z) ** 2) if top else 0
            w = noise.noise(p * 18 + off) * droop * 0.6
            v.co = Vector((p.x, p.y - sag + w, p.z))
        for f in bm.faces:
            f.smooth = True
        self.add(mat, bm)

    # -- assemblies used by several props -----------------------------------

    def stool_seat(self, mat, x, z, y_top=0.48, r=0.18):
        self.lathe(mat, [(0, y_top - 0.055), (0.05, y_top - 0.055), (0.07, y_top - 0.04), (r - 0.01, y_top - 0.035),
                         (r, y_top - 0.02), (r - 0.002, y_top - 0.006), (r - 0.012, y_top), (0, y_top + 0.002)], (x, 0, z), 32)

    def bolt(self, mat, p, n=(0, 1, 0), r=0.008, h=0.006):
        p, n = V(p), V(n).normalized()
        self.cyl(mat, p, p + n * h, r, 6, bevel=0.0015)


# --- food ---------------------------------------------------------------------
#
# Not blobs: each dish is built the way it sits on a tray. Scooped mash with
# a gravy pool that runs down one side, a seared patty under gravy, peas
# and diced carrot dropped into a heap, beans half sunk in sauce, scanned
# bread and fruit. Detail below a few millimeters is in the food_* maps.


def ellipse(rx, rz, wobble=0.0, seed=0, cut=None):
    """Edge function for Prop.surface: an ellipse, optionally wobbly and cut
    off at local x = `cut` (a half-eaten patty)."""
    def radius(a):
        c, s_ = math.cos(a), math.sin(a)
        r = 1 / math.sqrt((c / rx) ** 2 + (s_ / rz) ** 2)
        r *= 1 + wobble * nz(c, s_, 1.6, seed)
        if cut is not None and c > 0.02:
            r = min(r, max(cut / c, 0.002))
        return r
    return radius


def drips(base, n, seed, reach=0.55, width=0.2):
    """Edge function multiplier: a base radius with `n` runs."""
    rnd = random.Random(seed)
    ang = [rnd.uniform(0, 2 * math.pi) for _ in range(n)]
    lens = [rnd.uniform(0.5, 1.0) * reach for _ in range(n)]

    def f(a):
        k = base * (1 + 0.15 * nz(math.cos(a), math.sin(a), 2.0, seed))
        for d, l in zip(ang, lens):
            da = (a - d + math.pi) % (2 * math.pi) - math.pi
            k += l * math.exp(-(da / width) ** 2)
        return k
    return f


def mash(p, cx, cz, y0, R, H, seed, gravy=True, scraped=False):
    """Ice-cream-scoop mash with a crater of gravy."""
    edge = ellipse(R, R * 0.85, 0.1, seed)

    def h(x, z, t):
        t = min(t, 1.0)
        a = math.atan2(z - cz, x - cx)
        y = H * max(0.0, 1 - t ** 2) ** 0.75
        y += H * 0.07 * math.sin(5 * a + 14 * t + seed) * t * (1 - t) * 4
        if not scraped:
            y -= 0.5 * H * math.exp(-(t / 0.4) ** 2)
        else:
            y *= 0.75 + 0.25 * nz(x, z, 40, seed + 5)
        y += H * (0.16 * nz(x, z, 30, seed + 2) + 0.1 * nz(x, z, 80, seed) + 0.05 * nz(x, z, 230, seed + 1)) * min(1.0, (1 - t) * 5)
        return y0 + max(y, 0.0005)

    p.surface("food_mash", (cx, cz), edge, h, 14, 40, skirt=lambda x, z, y: y0)
    if not gravy:
        return
    run = drips(0.62, 2, seed + 3, 0.7, 0.13)

    def gh(x, z, _t):
        dx, dz = x - cx, z - cz
        r, a = math.hypot(dx, dz), math.atan2(dz, dx)
        tm = r / edge(a)
        y = h(x, z, tm) if tm < 1 else y0
        pool = y0 + H * (0.5 if scraped else 0.66)
        if tm < 0.62:
            # Pooled in the crater: level, and under the mash where the
            # rim stands higher, so its edge is the meniscus line.
            return min(max(y, pool), pool + 0.0012) + 0.0006
        return y + 0.0018

    p.surface("food_gravy", (cx, cz), lambda a: edge(a) * run(a), gh, 30, 48, skirt=lambda x, z, y: y - 0.0011)


def patty(p, cx, cz, y0, rx, rz, H, seed, cut=None, gravy=True):
    """Seared salisbury patty with gravy over the top and down the sides."""
    edge = ellipse(rx, rz, 0.06, seed, cut)

    def h(x, z, t):
        if t >= 1:
            return y0
        y = H * max(0.0, 1 - t ** 3) ** 0.45
        y += H * (0.12 * nz(x, z, 60, seed) + 0.05 * nz(x, z, 200, seed + 1)) * (1 - t)
        return y0 + y

    p.surface("food_meat", (cx, cz), edge, h, 10, 36, skirt=lambda x, z, y: y0)
    if not gravy:
        return
    run = drips(0.85, 4, seed + 7, 0.45, 0.25)

    def gh(x, z, _t):
        dx, dz = x - cx, z - cz
        r, a = math.hypot(dx, dz), math.atan2(dz, dx)
        return h(x, z, r / edge(a)) + 0.0016

    p.surface("food_gravy", (cx, cz), lambda a: edge(a) * run(a), gh, 22, 40, skirt=lambda x, z, y: y - 0.001)


def pea(p, at, r, rnd):
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=1, radius=1.0)
    for v in bm.verts:
        v.co = Vector((v.co.x * r, v.co.y * r * 0.9, v.co.z * r)) * (1 + 0.05 * rnd.uniform(-1, 1))
    for f in bm.faces:
        f.smooth = True
    p.add("food_pea", bm, Matrix.Translation(V(at)))


def bean(p, mat, at, size, yaw, tilt, bend=0.25):
    """Kidney bean: a bent ellipsoid along local x."""
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=1, radius=1.0)
    sx, sy, sz = size
    for v in bm.verts:
        x, y, z = v.co
        v.co = Vector((x * sx, y * sy, z * sz - bend * sz * (1 - x * x)))
    for f in bm.faces:
        f.smooth = True
    p.add(mat, bm, Matrix.Translation(V(at)) @ yaw_matrix(yaw) @ Matrix.Rotation(tilt, 4, "X"))


def dice(p, mat, at, s, rnd):
    with p.at(Matrix.Translation(V(at)) @ yaw_matrix(rnd.uniform(0, 6.3)) @ Matrix.Rotation(rnd.uniform(-0.5, 0.5), 4, "X")):
        p.box(mat, (-s / 2, -s / 2, -s / 2), (s / 2, s / 2, s / 2), bevel=s * 0.18, seg=1)


def heap(p, rnd, x0, x1, z0, z1, y0, n, piece, spread=0.13):
    """Drops `n` pieces into a box, bunched toward the middle. `piece(at,
    rnd)` builds one and returns nothing; its radius is piece.r."""
    pile = Pile(y0, (x0, x1, z0, z1))
    cx, cz = (x0 + x1) / 2, (z0 + z1) / 2
    for _ in range(n):
        r = piece.r * rnd.uniform(0.85, 1.15)
        x = min(max(rnd.gauss(cx, (x1 - x0) * spread), x0 + r), x1 - r)
        z = min(max(rnd.gauss(cz, (z1 - z0) * spread), z0 + r), z1 - r)
        piece(pile.drop(x, z, r), r, rnd)


def peas_carrots(p, rnd, box, y0, n=60):
    def piece(at, r, rnd):
        if rnd.random() < 0.28:
            dice(p, "food_carrot", at, r * 1.6, rnd)
        else:
            pea(p, at, r, rnd)
    piece.r = 0.0042
    heap(p, rnd, *box, y0, n, piece)


def corn(p, rnd, box, y0, n=80):
    def piece(at, r, rnd):
        with p.at(Matrix.Translation(V(at)) @ yaw_matrix(rnd.uniform(0, 6.3)) @ Matrix.Rotation(rnd.uniform(-1.2, 1.2), 4, "X")):
            p.box("food_corn", (-r * 0.75, -r * 0.55, -r * 0.6), (r * 0.75, r * 0.55, r * 0.6), bevel=r * 0.35, seg=2)
    piece.r = 0.0042
    heap(p, rnd, *box, y0, n, piece)


def beans_in_sauce(p, rnd, cx, cz, rx, rz, y0, H, n, seed):
    edge = ellipse(rx, rz, 0.08, seed)

    def h(x, z, t):
        return y0 + H * max(0.0, 1 - min(t, 1.0) ** 6) ** 0.3 + 0.0005 * nz(x, z, 120, seed)

    p.surface("food_sauce", (cx, cz), edge, h, 8, 32, skirt=lambda x, z, y: y0)
    pile = Pile(y0 + H - 0.0035, (cx - rx * 0.85, cx + rx * 0.85, cz - rz * 0.85, cz + rz * 0.85))
    for _ in range(n):
        a, t = rnd.uniform(0, 2 * math.pi), math.sqrt(rnd.random()) * 0.82
        r = edge(a) * t
        x, y, z = pile.drop(cx + math.cos(a) * r, cz + math.sin(a) * r, 0.0042, 0.4)
        bean(p, "food_bean", (x, y, z), (0.0058, 0.0038, 0.0036), rnd.uniform(0, 6.3), rnd.uniform(-0.4, 0.4))


def jello(p, rnd, box, y0, n=8):
    def piece(at, r, rnd):
        with p.at(Matrix.Translation(V(at)) @ yaw_matrix(rnd.uniform(0, 6.3)) @ Matrix.Rotation(rnd.uniform(-0.3, 0.3), 4, "Z")):
            p.box("food_jello", (-r, -r * 0.9, -r), (r, r * 0.9, r), bevel=r * 0.3, seg=2)
    piece.r = 0.0095
    heap(p, rnd, *box, y0, n, piece, 0.25)


MAIN = (-0.185, 0.055, -0.135, 0.025)
SIDE = (0.072, 0.185, -0.135, 0.025)
BACK = [(-0.185, -0.075, 0.042, 0.135), (-0.058, 0.065, 0.042, 0.135), (0.082, 0.185, 0.042, 0.135)]


def well_food(p, kind, box, y0, seed):
    """Food in a 2/3 steam-table pan (`box` the pan's inside, x0 x1 z0 z1,
    `y0` the food level), part served: scoop hollows, a spoon dragged."""
    rnd = random.Random(seed)
    x0, x1, z0, z1 = box
    cx, cz, hx, hz = (x0 + x1) / 2, (z0 + z1) / 2, (x1 - x0) / 2, (z1 - z0) / 2

    def square(a):
        c, s_ = abs(math.cos(a)), abs(math.sin(a))
        return 1 / ((c / hx) ** 8 + (s_ / hz) ** 8) ** 0.125

    scoops = [(rnd.uniform(x0 + 0.08, x1 - 0.08), rnd.uniform(z0 + 0.08, z1 - 0.08), rnd.uniform(0.06, 0.09)) for _ in range(3)]

    def hollow(x, z):
        d = 0.0
        for (sx, sz, r) in scoops:
            q = ((x - sx) ** 2 + (z - sz) ** 2) / (r * r)
            d = max(d, max(0.0, 1 - q) ** 0.35)
        return d

    wall = lambda x, z, y: y0 - 0.06
    if kind == "mash":
        p.surface("food_mash", (cx, cz), square, lambda x, z, t: y0 + 0.012 * nz(x, z, 9, seed) + 0.007 * nz(x, z, 40, seed + 1)
                  + 0.003 * nz(x, z, 120, seed + 2) - 0.022 * hollow(x, z), 28, 72, skirt=wall)
    elif kind in ("beans", "meat", "soup"):
        mat = {"beans": "food_sauce", "meat": "food_gravy", "soup": "food_soup"}[kind]
        level = y0 - (0.01 if kind == "soup" else 0.0)
        p.surface(mat, (cx, cz), square, lambda x, z, t: level + 0.002 * nz(x, z, 25, seed) - (0.0 if kind == "soup" else 0.008 * hollow(x, z)), 10, 40, skirt=wall)
        if kind == "beans":
            pile = Pile(level - 0.002, box)
            for _ in range(480):
                x, y, z = pile.drop(rnd.uniform(x0 + 0.008, x1 - 0.008), rnd.uniform(z0 + 0.008, z1 - 0.008), 0.005, 0.5)
                y -= 0.006 * hollow(x, z)
                bean(p, "food_bean", (x, y, z), (0.0068, 0.0044, 0.0042), rnd.uniform(0, 6.3), rnd.uniform(-0.4, 0.4))
        elif kind == "meat":
            for k in range(6):
                px, pz = cx + (k % 2 - 0.5) * 0.25, cz + (k // 2 - 1) * 0.17
                pz += rnd.uniform(-0.015, 0.015)
                patty(p, px, pz, level - 0.008, 0.06, 0.043, 0.02, seed * 7 + k, gravy=k % 2 == 0)
        else:
            for _ in range(40):
                x, z = rnd.uniform(x0 + 0.01, x1 - 0.01), rnd.uniform(z0 + 0.01, z1 - 0.01)
                if rnd.random() < 0.5:
                    dice(p, "food_carrot", (x, level - 0.001, z), 0.009, rnd)
                else:
                    pea(p, (x, level - 0.0005, z), 0.0042, rnd)
    elif kind == "greens":
        # Liquid in the corners, the beans heaped where they're served from.
        p.surface("food_broth", (cx, cz), square, lambda x, z, t: y0 - 0.03, 4, 24, skirt=wall)

        def piece(at, r, rnd):
            a = rnd.uniform(0, math.pi)
            d = V(math.cos(a), rnd.uniform(-0.12, 0.12), math.sin(a)) * rnd.uniform(0.024, 0.034)
            c = V(at)
            p.tube("food_greens", [c - d, c + d * 0.15 + V(0, 0.002, 0), c + d], 0.0042, 6, bend=0.01)
        piece.r = 0.007
        heap(p, rnd, x0 + 0.03, x1 - 0.03, z0 + 0.03, z1 - 0.03, y0 - 0.03, 420, piece, 0.22)


def tray_food(p, rnd, seed, eaten, veg, dessert):
    y = 0.006
    if not eaten:
        mash(p, -0.118, -0.07, y, 0.056, 0.034, seed + 1)
        patty(p, -0.02, -0.065, y, 0.05, 0.036, 0.013, seed + 2)
    else:
        mash(p, -0.13, -0.08, y, 0.034, 0.022, seed + 1, scraped=True)
        if rnd.random() < 0.6:
            patty(p, -0.03, -0.06, y, 0.05, 0.036, 0.015, seed + 2, cut=0.004)
        # Gravy smear where the rest was.
        p.surface("food_gravy", (-0.07, -0.1), ellipse(0.045, 0.02, 0.25, seed + 9), lambda x, z, t: y + 0.0009, 6, 24, skirt=lambda x, z, yy: y)
    if veg == "peas":
        peas_carrots(p, rnd, SIDE, y, 25 if eaten else 150)
    else:
        corn(p, rnd, SIDE, y, 30 if eaten else 170)
    bx = BACK[0]
    beans_in_sauce(p, rnd, (bx[0] + bx[1]) / 2, (bx[2] + bx[3]) / 2, 0.05 if not eaten else 0.03, 0.04 if not eaten else 0.025,
                   y, 0.01 if not eaten else 0.004, 90 if not eaten else 16, seed + 4)
    if not eaten:
        b = BACK[1]
        p.scan("scan_bun", "bun", ((b[0] + b[1]) / 2, y, (b[2] + b[3]) / 2), rnd.uniform(0, 6.3), 0.78)
    d = BACK[2]
    if dessert == "apple":
        p.scan("scan_apple", "apple", ((d[0] + d[1]) / 2 + rnd.uniform(-0.005, 0.005), y, (d[2] + d[3]) / 2), rnd.uniform(0, 6.3), 0.86)
    else:
        jello(p, rnd, d, y, 3 if eaten else 9)


# --- props --------------------------------------------------------------------


def mess_table(p):
    """Fixed mess table: rolled-edge stainless top on a welded steel frame,
    six round stools on swing arms. Center at the origin, long side along
    x; stools at x -1, 0, 1 and z ±0.66 (src/areas.rs seats)."""
    p.box("stainless", (-1.5, 0.74, -0.4), (1.5, 0.78, 0.4), bevel=0.014, seg=3)
    p.box("steel", (-1.38, 0.70, -0.3), (1.38, 0.74, -0.26), bevel=0.004)
    p.box("steel", (-1.38, 0.70, 0.26), (1.38, 0.74, 0.3), bevel=0.004)
    for x in (-1.38, -0.46, 0.46, 1.38):
        p.box("steel", (x - 0.02, 0.70, -0.3), (x + 0.02, 0.74, 0.3), bevel=0.004)
    # Base rail and two pedestals with bolted foot plates.
    p.box("steel", (-1.4, 0.11, -0.04), (1.4, 0.17, 0.04), bevel=0.006)
    for x in (-1.15, 1.15):
        p.box("steel", (x - 0.04, 0.17, -0.04), (x + 0.04, 0.70, 0.04), bevel=0.006)
        p.box("steel", (x - 0.05, 0.0, -0.3), (x + 0.05, 0.012, 0.3), bevel=0.003)
        p.box("steel", (x - 0.035, 0.012, -0.28), (x + 0.035, 0.11, 0.28), bevel=0.004)
        for z in (-0.25, 0.25):
            p.bolt("steel", (x, 0.012, z))
        # Gussets under the top.
        for s in (-1, 1):
            p.tube("steel", [(x, 0.5, 0), (x, 0.69, s * 0.24)], 0.014, 8)
    for side in (-1, 1):
        for x in (-1.0, 0.0, 1.0):
            z = side * 0.66
            p.tube("steel", [(x, 0.14, 0.0), (x, 0.14, z), (x, 0.43, z)], 0.024, 12, bend=0.09)
            p.cyl("steel", (x, 0.40, z), (x, 0.43, z), 0.034, 16, bevel=0.003)
            p.stool_seat("stainless", x, z)


def tray(p, food=True, eaten=False, seed=0, veg="peas", dessert="apple"):
    """Moulded compartment tray (0.40 x 0.30). Diner on -z. Compartments:
    main (-0.19..0.06, -0.14..0.03), side (0.067..0.19, -0.14..0.03), three
    small ones behind (z 0.037..0.14)."""
    rnd = random.Random(seed)
    p.box("tray", (-0.2, 0.0, -0.15), (0.2, 0.006, 0.15), bevel=0.003)
    t, h = 0.012, 0.024
    for (lo, hi) in [((-0.2, 0, -0.15), (0.2, h, -0.15 + t)), ((-0.2, 0, 0.15 - t), (0.2, h, 0.15)),
                     ((-0.2, 0, -0.15), (-0.2 + t, h, 0.15)), ((0.2 - t, 0, -0.15), (0.2, h, 0.15))]:
        p.box("tray", lo, hi, bevel=0.005, seg=3)
    d = 0.007
    p.box("tray", (-0.19, 0, 0.03), (0.19, 0.019, 0.03 + d), bevel=0.003, seg=2)
    p.box("tray", (0.06, 0, -0.14), (0.06 + d, 0.019, 0.03), bevel=0.003, seg=2)
    for x in (-0.07, 0.07):
        p.box("tray", (x, 0, 0.035), (x + d, 0.019, 0.14), bevel=0.003, seg=2)
    if not food:
        return
    tray_food(p, rnd, seed, eaten, veg, dessert)
    # Spork.
    with p.at(Matrix.Translation(V(0.0, 0.026, -0.165)) @ yaw_matrix(rnd.uniform(-0.15, 0.15))):
        p.box("spork", (-0.075, -0.002, -0.006), (0.06, 0.002, 0.006), bevel=0.0015, seg=1)
        p.lathe("spork", [(0, -0.003), (0.018, -0.002), (0.019, 0.001), (0, 0.002)], (0.075, 0, 0), 12)


def meal_tray_a(p):
    tray(p, seed=3)


def meal_tray_b(p):
    tray(p, seed=5, veg="corn", dessert="jello")


def eaten_tray_a(p):
    tray(p, eaten=True, seed=7)


def eaten_tray_b(p):
    tray(p, eaten=True, seed=9, veg="corn", dessert="jello")


def empty_tray(p):
    tray(p, food=False)


def tray_stack(p):
    for i in range(7):
        p.slot("empty_tray", Matrix.Translation(V(0.002 * (i % 3), i * 0.0205, 0.003 * (i % 2))))


def table_set(p, variant):
    """A mess table with what's on it: trays (full or half eaten), cups
    and milk cartons. Variant 3 leaves the south middle seat bare (the
    player's place, src/areas.rs)."""
    mess_table(p)
    rnd = random.Random(variant * 101 + 7)
    for side in (-1, 1):
        for x in (-1.0, 0.0, 1.0):
            if variant == 3 and side == -1 and x == 0.0:
                continue
            roll = rnd.random()
            if roll > 0.82:
                continue
            yaw = (0.0 if side == -1 else math.pi) + rnd.uniform(-0.12, 0.12)
            at = V(x + rnd.uniform(-0.04, 0.04), 0.78, side * 0.24)
            kind = ("eaten_tray_" if roll > 0.5 else "meal_tray_") + rnd.choice("ab")
            p.slot(kind, Matrix.Translation(at) @ yaw_matrix(yaw))
            extra = rnd.random()
            out = V(-side * 0.27 * (1 if x <= 0 else -1), 0, 0)
            if extra < 0.45:
                with p.at(Matrix.Translation(at + out + V(0, 0, -side * 0.04))):
                    cup(p)
            elif extra < 0.7:
                with p.at(Matrix.Translation(at + out) @ yaw_matrix(rnd.uniform(0, 3))):
                    milk_carton(p)


def table_set_a(p):
    table_set(p, 0)


def table_set_b(p):
    table_set(p, 1)


def table_set_c(p):
    table_set(p, 2)


def table_set_player(p):
    table_set(p, 3)


def cup(p):
    p.lathe("cup", [(0, 0.0), (0.03, 0.0), (0.034, 0.003), (0.04, 0.1), (0.042, 0.102), (0.038, 0.102), (0.032, 0.006), (0, 0.006)], seg=24)


def milk_carton(p):
    w, h = 0.065, 0.1
    p.box("paper", (-w / 2, 0, -w / 2), (w / 2, h, w / 2), bevel=0.002)
    p.box("carton", (-w / 2 - 0.0005, 0.03, -w / 2 - 0.0005), (w / 2 + 0.0005, 0.075, w / 2 + 0.0005), bevel=0.001)
    # Gable top.
    bm = bmesh.new()
    vs = [bm.verts.new(c) for c in [(-w / 2, h, -w / 2), (w / 2, h, -w / 2), (w / 2, h, w / 2), (-w / 2, h, w / 2), (-w / 2, h + 0.025, 0), (w / 2, h + 0.025, 0)]]
    for f in [(0, 4, 5, 1), (2, 5, 4, 3), (0, 1, 2, 3)[::-1], (0, 3, 4), (1, 5, 2)]:
        bm.faces.new([vs[i] for i in f])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    p.add("paper", bm)
    p.box("paper", (-w / 2, h + 0.022, -0.003), (w / 2, h + 0.036, 0.003), bevel=0.001)


def steam_table(p, variant=0):
    """One 2.4 m module of the serving line: stainless cabinet, three food
    wells, tray slide on the customer side (-x), sneeze-guard shelf with a
    heat lamp."""
    L = 1.2
    # Cabinet: closed below the pans, open above them (only the side
    # panels rise to the deck), so the pans aren't buried in it.
    p.box("stainless", (-0.5, 0.1, -L), (0.5, 0.76, L), bevel=0.008, seg=3)
    for (lo, hi) in [((-0.5, 0.7, -L), (-0.48, 0.9, L)), ((0.48, 0.7, -L), (0.5, 0.9, L)),
                     ((-0.5, 0.7, -L), (0.5, 0.9, -L + 0.02)), ((-0.5, 0.7, L - 0.02), (0.5, 0.9, L))]:
        p.box("stainless", lo, hi, bevel=0.004, seg=2)
    p.box("rubber", (-0.47, 0.0, -L + 0.02), (0.47, 0.1, L - 0.02), bevel=0.004)
    for z in (-L + 0.02, 0.0, L - 0.02):
        p.box("stainless", (-0.508, 0.12, z - 0.02), (-0.5, 0.88, z + 0.02), bevel=0.002)
    p.box("stainless", (-0.508, 0.6, -L + 0.04), (-0.5, 0.62, L - 0.04), bevel=0.002)
    # Top with three well openings.
    wells = [(-0.8, -0.2), (-0.3, 0.3), (0.2, 0.8)]
    yt = 0.9
    p.box("stainless", (-0.55, yt, -L - 0.02), (-0.25, yt + 0.04, L + 0.02), bevel=0.01, seg=3)
    p.box("stainless", (0.35, yt, -L - 0.02), (0.55, yt + 0.04, L + 0.02), bevel=0.01, seg=3)
    edges = [-L - 0.02] + [v for w in wells for v in w] + [L + 0.02]
    for a, b in zip(edges[0::2], edges[1::2]):
        p.box("stainless", (-0.25, yt, a), (0.35, yt + 0.04, b), bevel=0.004)
    foods = ["mash", "beans", "greens", "meat", "soup", "mash"]
    for i, (a, b) in enumerate(wells):
        # Pan: rim, walls, food surface.
        p.box("chrome", (-0.25, yt + 0.035, a), (0.35, yt + 0.045, a + 0.015), bevel=0.003)
        p.box("chrome", (-0.25, yt + 0.035, b - 0.015), (0.35, yt + 0.045, b), bevel=0.003)
        p.box("chrome", (-0.25, yt + 0.035, a), (-0.235, yt + 0.045, b), bevel=0.003)
        p.box("chrome", (0.335, yt + 0.035, a), (0.35, yt + 0.045, b), bevel=0.003)
        for (lo, hi) in [((-0.24, yt - 0.12, a + 0.01), (0.34, yt + 0.035, a + 0.016)), ((-0.24, yt - 0.12, b - 0.016), (0.34, yt + 0.035, b - 0.01)),
                         ((-0.24, yt - 0.12, a + 0.01), (-0.234, yt + 0.035, b - 0.01)), ((0.334, yt - 0.12, a + 0.01), (0.34, yt + 0.035, b - 0.01))]:
            p.box("chrome", lo, hi, bevel=0.001, seg=1)
        well_food(p, foods[(i + variant * 3) % len(foods)], (-0.232, 0.332, a + 0.018, b - 0.018), yt + 0.012, variant * 10 + i)
        # Serving spoon.
        sz = (a + b) / 2 + 0.12
        p.tube("chrome", [(0.25, yt + 0.12, sz), (0.15, yt + 0.02, sz), (0.06, yt - 0.01, sz - 0.02)], 0.006, 8, bend=0.04)
        p.lathe("chrome", [(0, -0.012), (0.035, -0.006), (0.038, 0.0), (0, -0.003)], (0.05, yt - 0.012, sz - 0.03), 16)
    # Tray slide.
    for x in (-0.82, -0.72, -0.62):
        p.cyl("stainless", (x, 0.86, -L), (x, 0.86, L), 0.012, 12)
    for z in (-L + 0.15, 0.0, L - 0.15):
        p.box("stainless", (-0.84, 0.82, z - 0.02), (-0.5, 0.85, z + 0.02), bevel=0.003)
        p.box("stainless", (-0.53, 0.75, z - 0.02), (-0.5, 0.85, z + 0.02), bevel=0.003)
    # Sneeze guard: posts, shelf, heat lamp, glass edge.
    for z in (-L + 0.06, L - 0.06):
        p.cyl("chrome", (-0.2, yt + 0.04, z), (-0.2, 1.47, z), 0.016, 12, bevel=0.003)
        p.cyl("chrome", (-0.2, yt + 0.04, z), (-0.2, yt + 0.055, z), 0.03, 16, bevel=0.003)
    p.box("stainless", (-0.42, 1.45, -L), (0.12, 1.48, L), bevel=0.006, seg=2)
    p.box("stainless", (-0.42, 1.48, -L), (-0.4, 1.53, L), bevel=0.004)
    p.box("lamp_warm", (-0.3, 1.444, -L + 0.12), (0.0, 1.45, L - 0.12), bevel=0.0)
    p.box("chrome", (-0.33, 1.43, -L + 0.1), (-0.3, 1.45, L - 0.1), bevel=0.003)
    p.box("chrome", (0.0, 1.43, -L + 0.1), (0.03, 1.45, L - 0.1), bevel=0.003)


def steam_table_a(p):
    steam_table(p, 0)


def steam_table_b(p):
    steam_table(p, 1)


def kettle(p):
    """Steam-jacketed kettle on three legs with a tilt crank and a draw-off
    valve, soup inside."""
    yb = 0.45
    p.lathe("stainless", [(0, yb), (0.2, yb + 0.02), (0.36, yb + 0.12), (0.42, yb + 0.3), (0.43, yb + 0.52), (0.45, yb + 0.53),
                          (0.45, yb + 0.56), (0.41, yb + 0.56), (0.4, yb + 0.5), (0.38, yb + 0.28), (0.3, yb + 0.15), (0, yb + 0.12)], seg=40)
    p.lathe("food_soup", [(0, yb + 0.4), (0.395, yb + 0.4), (0, yb + 0.41)], seg=40)
    for a in range(3):
        t = a / 3 * 2 * math.pi + 0.5
        top = V(0.3 * math.cos(t), yb + 0.15, 0.3 * math.sin(t))
        foot = V(0.36 * math.cos(t), 0.0, 0.36 * math.sin(t))
        p.cyl("stainless", foot, top, 0.028, 12, bevel=0.003)
        p.lathe("stainless", [(0, 0), (0.045, 0), (0.04, 0.03), (0.028, 0.04)], foot, 16)
    p.box("stainless", (0.42, yb + 0.25, -0.08), (0.56, yb + 0.45, 0.08), bevel=0.01, seg=2)
    p.cyl("dark", (0.56, yb + 0.35, 0), (0.62, yb + 0.35, 0), 0.025, 12, bevel=0.004)
    p.tube("dark", [(0.62, yb + 0.35, 0), (0.64, yb + 0.35, 0), (0.64, yb + 0.5, 0.06)], 0.012, 8, bend=0.03)
    p.cyl("chrome", (-0.3, yb + 0.06, 0), (-0.48, yb + 0.02, 0), 0.03, 12, bevel=0.004)
    p.box("dark", (-0.46, yb + 0.04, -0.06), (-0.44, yb + 0.07, 0.06), bevel=0.004)


def stock_pot(p, r=0.16):
    h = r * 1.4
    p.lathe("stainless", [(0, 0), (r - 0.01, 0), (r, 0.01), (r, h - 0.005), (r + 0.006, h), (r - 0.004, h), (r - 0.006, 0.012), (0, 0.012)], seg=32)
    p.lathe("stainless", [(0, h + 0.002), (r + 0.005, h + 0.004), (r + 0.002, h + 0.012), (0.03, h + 0.03), (0.03, h + 0.045), (0, h + 0.048)], seg=32)
    for s in (-1, 1):
        p.tube("stainless", [(s * r, h * 0.8, -0.05), (s * (r + 0.04), h * 0.82, -0.04), (s * (r + 0.04), h * 0.82, 0.04), (s * r, h * 0.8, 0.05)], 0.008, 8, bend=0.02)


def pot_small(p):
    stock_pot(p, 0.13)


def pot_large(p):
    stock_pot(p, 0.19)


def dryer(p):
    """Commercial tumble dryer (1.2 x 1.0 x 1.95), front on -z: stainless
    cabinet, control panel with display and coin box, chrome-ringed door
    with a hinge block and handle, lint drawer, kick plate."""
    hw, hd, h = 0.6, 0.5, 1.95
    p.box("stainless", (-hw, 0.1, -hd), (hw, h, hd), bevel=0.012, seg=3)
    p.box("rubber", (-hw + 0.03, 0.0, -hd + 0.03), (hw - 0.03, 0.1, hd - 0.03), bevel=0.004)
    f = -hd
    # Front panels with shadow gaps.
    p.box("stainless", (-hw + 0.02, 0.48, f - 0.012), (hw - 0.02, 1.48, f), bevel=0.006)
    p.box("stainless", (-hw + 0.02, 0.13, f - 0.012), (hw - 0.02, 0.46, f), bevel=0.006)
    p.box("enamel", (-hw + 0.02, 1.5, f - 0.03), (hw - 0.02, 1.92, f), bevel=0.01, seg=3)
    # Control panel: display, buttons, coin box, labels, number plate.
    p.box("glass", (0.12, 1.66, f - 0.034), (0.46, 1.8, f - 0.028), bevel=0.003)
    p.box("screen", (0.15, 1.69, f - 0.035), (0.43, 1.77, f - 0.034), bevel=0.0)
    for i in range(4):
        x = 0.16 + i * 0.08
        p.cyl("rubber", (x, 1.58, f - 0.03), (x, 1.58, f - 0.042), 0.018, 16, bevel=0.003)
    p.box("led", (0.43, 1.57, f - 0.036), (0.45, 1.59, f - 0.03), bevel=0.0)
    p.box("chrome", (-0.48, 1.56, f - 0.05), (-0.2, 1.86, f - 0.03), bevel=0.008, seg=2)
    p.box("dark", (-0.36, 1.78, f - 0.052), (-0.32, 1.83, f - 0.049), bevel=0.0)
    p.cyl("chrome", (-0.34, 1.64, f - 0.05), (-0.34, 1.64, f - 0.07), 0.025, 16, bevel=0.004)
    p.box("yellow", (-0.15, 1.8, f - 0.033), (0.05, 1.88, f - 0.029), bevel=0.002)
    p.box("paint_white", (-0.15, 1.55, f - 0.032), (0.05, 1.62, f - 0.029), bevel=0.0)
    # Door: chrome ring, gasket, dark glass, hinge block, handle.
    c = V(0.0, 0.98, f - 0.012)
    z = (0, 0, -1)
    p.lathe("chrome", [(0.30, 0.0), (0.42, 0.0), (0.43, 0.02), (0.41, 0.05), (0.33, 0.055), (0.31, 0.04), (0.30, 0.0)], c, 48, axis=z)
    p.lathe("rubber", [(0.0, 0.03), (0.31, 0.03), (0.3, 0.045), (0, 0.045)], c, 48, axis=z)
    p.lathe("glass", [(0.0, 0.08), (0.2, 0.07), (0.29, 0.05), (0.3, 0.04), (0, 0.04)], c, 48, axis=z)
    p.box("chrome", (-0.52, 0.86, f - 0.09), (-0.4, 1.1, f - 0.01), bevel=0.012, seg=2)
    p.tube("chrome", [(0.35, 0.9, f - 0.05), (0.43, 0.9, f - 0.08), (0.43, 1.06, f - 0.08), (0.35, 1.06, f - 0.05)], 0.014, 10, bend=0.03)
    # Lint drawer.
    p.box("dark", (-0.2, 0.36, f - 0.016), (0.2, 0.39, f - 0.011), bevel=0.003)
    for x in (-0.52, 0.52):
        for y in (0.17, 0.42, 0.52, 1.44):
            p.bolt("chrome", (x, y, f - 0.012), (0, 0, -1), 0.006, 0.004)
    # Side vents and exhaust collar.
    for i in range(6):
        y = 0.3 + i * 0.05
        for s in (-1, 1):
            p.box("dark", (s * hw - 0.002, y, 0.1), (s * hw + 0.002, y + 0.018, 0.4), bevel=0.0)
    p.cyl("stainless", (0, h, 0.05), (0, h + 0.1, 0.05), 0.17, 32, bevel=0.006)
    p.cyl("stainless", (0, h + 0.1, 0.05), (0, h + 0.13, 0.05), 0.19, 32, bevel=0.006)


def washer(p):
    """Washer-extractor (1.1 x 1.0 x 1.43) on a concrete plinth, front on -z."""
    hw, hd, y0, h = 0.55, 0.5, 0.12, 1.43
    p.box("concrete", (-0.62, 0.0, -0.6), (0.62, y0, 0.6), bevel=0.02, seg=2)
    p.box("stainless", (-hw, y0, -hd), (hw, h, hd), bevel=0.014, seg=3)
    f = -hd
    p.box("stainless", (-hw + 0.02, y0 + 0.03, f - 0.012), (hw - 0.02, 1.2, f), bevel=0.006)
    # Sloped control fascia.
    with p.at(Matrix.Translation(V(0, 1.31, f - 0.03)) @ Matrix.Rotation(math.radians(-18), 4, "X")):
        p.box("enamel", (-hw + 0.02, -0.1, -0.04), (hw - 0.02, 0.1, 0.03), bevel=0.01, seg=3)
        p.box("glass", (0.1, -0.03, -0.045), (0.42, 0.06, -0.038), bevel=0.003)
        p.box("screen", (0.13, -0.01, -0.046), (0.39, 0.045, -0.045), bevel=0.0)
        for i in range(3):
            p.cyl("rubber", (-0.4 + i * 0.1, 0.0, -0.04), (-0.4 + i * 0.1, 0.0, -0.055), 0.022, 16, bevel=0.004)
        p.cyl("dark", (-0.05, 0.01, -0.04), (-0.05, 0.01, -0.065), 0.035, 20, bevel=0.005)
        p.box("led", (0.45, 0.04, -0.046), (0.47, 0.06, -0.04), bevel=0.0)
    c = V(0.0, 0.72, f - 0.012)
    z = (0, 0, -1)
    p.lathe("chrome", [(0.27, 0.0), (0.38, 0.0), (0.4, 0.03), (0.38, 0.07), (0.3, 0.075), (0.27, 0.05), (0.27, 0.0)], c, 48, axis=z)
    p.lathe("glass", [(0.0, 0.11), (0.18, 0.1), (0.26, 0.07), (0.27, 0.05), (0, 0.05)], c, 48, axis=z)
    p.box("chrome", (0.34, 0.66, f - 0.12), (0.46, 0.78, f - 0.02), bevel=0.015, seg=2)
    p.cyl("dark", (0.4, 0.72, f - 0.12), (0.4, 0.72, f - 0.15), 0.03, 16, bevel=0.005)
    p.box("chrome", (-0.48, 0.64, f - 0.07), (-0.38, 0.8, f - 0.01), bevel=0.01, seg=2)
    # Chemical inlet cups on top, warning plate.
    for i in range(3):
        p.lathe("cup", [(0, h), (0.045, h), (0.05, h + 0.07), (0.046, h + 0.07), (0.04, h + 0.012), (0, h + 0.012)], (-0.3 + i * 0.13, 0, 0.3), 20)
    p.box("yellow", (-0.2, 0.32, f - 0.014), (0.2, 0.4, f - 0.011), bevel=0.002)
    p.box("rubber", (-hw + 0.03, y0, f - 0.006), (hw - 0.03, y0 + 0.04, f + 0.02), bevel=0.004)


def caster(p, x, z, y_top):
    p.box("steel", (x - 0.05, y_top - 0.008, z - 0.05), (x + 0.05, y_top, z + 0.05), bevel=0.002)
    p.cyl("chrome", (x, y_top - 0.008, z), (x, y_top - 0.03, z), 0.022, 12, bevel=0.003)
    for s in (-1, 1):
        p.box("steel", (x + s * 0.025 - 0.003, 0.04, z - 0.03), (x + s * 0.025 + 0.003, y_top - 0.03, z + 0.03), bevel=0.002)
    p.lathe("rubber", [(0.03, -0.02), (0.06, -0.02), (0.07, -0.01), (0.07, 0.01), (0.06, 0.02), (0.03, 0.02), (0.03, -0.02)], (x, 0.07, z + 0.012), 24, axis=(1, 0, 0))
    p.cyl("chrome", (x - 0.03, 0.07, z + 0.012), (x + 0.03, 0.07, z + 0.012), 0.008, 8)


def laundry_cart(p, seed=5):
    """Canvas-bin cart on a tube frame with casters, heaped with laundry."""
    hx, hz, top = 0.6, 0.4, 0.9
    rnd = random.Random(seed)
    frame = [(-hx, top, -hz), (hx, top, -hz), (hx, top, hz), (-hx, top, hz), (-hx, top, -hz)]
    p.tube("steel", frame, 0.016, 10, bend=0.05)
    p.tube("steel", [(-hx, 0.2, -hz), (hx, 0.2, -hz), (hx, 0.2, hz), (-hx, 0.2, hz), (-hx, 0.2, -hz)], 0.014, 10, bend=0.05)
    for (x, z) in [(-hx, -hz), (hx, -hz), (hx, hz), (-hx, hz)]:
        p.cyl("steel", (x, 0.2, z), (x, top, z), 0.016, 10)
        caster(p, x * 0.88, z * 0.8, 0.19)
    p.box("steel", (-hx, 0.17, -hz * 0.85), (hx, 0.2, hz * 0.85), bevel=0.004)
    # Push handle.
    p.tube("steel", [(-hx, top, -0.25), (-hx - 0.12, top + 0.12, -0.25), (-hx - 0.12, top + 0.12, 0.25), (-hx, top, 0.25)], 0.014, 10, bend=0.05)
    # Canvas bin: four sagging sides and a bottom, hem over the rail.
    t = 0.012
    p.cloth("canvas", (-hx + 0.02, 0.24, -hz + 0.02), (hx - 0.02, 0.24 + t, hz - 0.02), seed, 0.006, 0.01)
    for (lo, hi) in [((-hx + 0.01, 0.24, -hz + 0.01), (hx - 0.01, top, -hz + 0.01 + t)), ((-hx + 0.01, 0.24, hz - 0.01 - t), (hx - 0.01, top, hz - 0.01)),
                     ((-hx + 0.01, 0.24, -hz + 0.01), (-hx + 0.01 + t, top, hz - 0.01)), ((hx - 0.01 - t, 0.24, -hz + 0.01), (hx - 0.01, top, hz - 0.01))]:
        p.cloth("canvas", lo, hi, seed + 1, 0.005, 0.006)
    p.tube("canvas", [(-hx, top - 0.01, -hz), (hx, top - 0.01, -hz), (hx, top - 0.01, hz), (-hx, top - 0.01, hz), (-hx, top - 0.01, -hz)], 0.024, 10, bend=0.05)
    # Heap of laundry.
    p.blob("linen", (0, 0.62, 0), (0.56, 0.26, 0.37), seed + 99, 0.1, 1.5, sub=4)
    for i in range(14):
        c = V(rnd.uniform(-0.44, 0.44), rnd.uniform(0.8, 0.9), rnd.uniform(-0.27, 0.27))
        m = "orange" if i % 3 == 1 else "linen"
        p.blob(m, c, (rnd.uniform(0.12, 0.2), rnd.uniform(0.05, 0.08), rnd.uniform(0.1, 0.16)), seed * 10 + i, 0.18, 1.6, sub=3)
    # A few folded pieces tossed on top.
    for i in range(3):
        with p.at(Matrix.Translation(V(rnd.uniform(-0.3, 0.3), 0.93 + i * 0.02, rnd.uniform(-0.15, 0.15))) @ yaw_matrix(rnd.uniform(-1, 1)) @ Matrix.Rotation(rnd.uniform(-0.2, 0.2), 4, "X")):
            p.cloth("orange" if i == 1 else "linen", (-0.2, 0, -0.18), (0.2, 0.04, 0.18), seed + i, 0.012, 0.006)


def folded(p, mat, x, z, n, seed, w=0.44, d=0.4, t=0.048):
    rnd = random.Random(seed)
    y = 0.0
    for j in range(n):
        with p.at(Matrix.Translation(V(x + rnd.uniform(-0.012, 0.012), y, z + rnd.uniform(-0.012, 0.012))) @ yaw_matrix(rnd.uniform(-0.05, 0.05))):
            p.cloth(mat, (-w / 2, 0, -d / 2), (w / 2, t, d / 2), seed * 13 + j, 0.014, 0.005)
            if mat == "orange":
                # Fold line across the top.
                p.cloth(mat, (-w / 2 + 0.01, t - 0.008, -0.01), (w / 2 - 0.01, t + 0.004, 0.012), seed * 7 + j, 0.006, 0.002)
        y += t - 0.004


def folding_table(p, variant=0):
    """Laundry folding table (3.0 x 0.8) with stacks of linen and jumpsuits."""
    p.box("stainless", (-1.5, 0.85, -0.4), (1.5, 0.9, 0.4), bevel=0.012, seg=3)
    p.box("steel", (-1.42, 0.8, -0.36), (1.42, 0.85, -0.33), bevel=0.004)
    p.box("steel", (-1.42, 0.8, 0.33), (1.42, 0.85, 0.36), bevel=0.004)
    for (x, z) in [(-1.4, -0.32), (1.4, -0.32), (-1.4, 0.32), (1.4, 0.32)]:
        p.box("steel", (x - 0.025, 0.02, z - 0.025), (x + 0.025, 0.85, z + 0.025), bevel=0.005)
        p.lathe("rubber", [(0, 0), (0.03, 0), (0.028, 0.02), (0, 0.02)], (x, 0, z), 12)
    p.box("stainless", (-1.42, 0.25, -0.34), (1.42, 0.28, 0.34), bevel=0.006)
    counts = [[3, 2, 4, 2], [2, 4, 3, 3]][variant]
    for i, sx in enumerate([-1.0, -0.45, 0.35, 0.9]):
        with p.at(Matrix.Translation(V(0, 0.9, 0))):
            folded(p, "linen" if i % 2 == 0 else "orange", sx, -0.01, counts[i], variant * 31 + i)
    with p.at(Matrix.Translation(V(0, 0.28, 0))):
        folded(p, "linen", -0.7, 0.0, 3, 77 + variant, w=0.9, d=0.5, t=0.045)
    if variant == 1:
        p.blob("orange", (1.1, 0.95, 0.15), (0.22, 0.05, 0.16), 41, 0.4, 3)


def folding_table_a(p):
    folding_table(p, 0)


def folding_table_b(p):
    folding_table(p, 1)


def chem_drum(p):
    """Blue plastic chemical drum with ribs and bungs."""
    h, r = 0.88, 0.29
    prof = [(0, 0), (r - 0.02, 0), (r, 0.02)]
    for y in (0.28, 0.6):
        prof += [(r, y - 0.03), (r + 0.012, y - 0.015), (r + 0.012, y + 0.015), (r, y + 0.03)]
    prof += [(r, h - 0.03), (r - 0.01, h), (r - 0.04, h), (r - 0.045, h - 0.015), (0, h - 0.015)]
    p.lathe("drum", prof, seg=40)
    for x in (-0.15, 0.15):
        p.cyl("drum", (x, h - 0.02, 0.05), (x, h + 0.012, 0.05), 0.035, 16, bevel=0.004)
    p.box("paint_white", (-0.12, 0.38, -r - 0.004), (0.12, 0.52, -r + 0.02), bevel=0.0)


def mop_bucket(p):
    """Yellow mop bucket on casters with a wringer and a mop."""
    p.box("bucket", (-0.3, 0.08, -0.2), (0.3, 0.42, 0.2), bevel=0.04, seg=3)
    p.box("food_soup", (-0.26, 0.36, -0.16), (0.04, 0.37, 0.16), bevel=0.0)
    p.box("bucket", (0.04, 0.38, -0.19), (0.07, 0.42, 0.19), bevel=0.008)
    for (x, z) in [(-0.24, -0.15), (0.24, -0.15), (-0.24, 0.15), (0.24, 0.15)]:
        p.lathe("rubber", [(0.0, 0.0), (0.03, 0.0), (0.035, 0.035), (0.03, 0.07), (0, 0.07)], (x, 0.0, z), 12)
    p.box("bucket", (0.08, 0.42, -0.14), (0.28, 0.62, 0.14), bevel=0.03, seg=2)
    p.tube("steel", [(0.2, 0.62, 0.0), (0.2, 0.9, 0.0), (0.3, 1.0, 0.0)], 0.012, 8, bend=0.05)
    p.cyl("wood", (-0.12, 0.32, 0.0), (0.05, 1.45, 0.06), 0.014, 10)
    p.blob("linen", (-0.13, 0.3, -0.01), (0.1, 0.09, 0.1), 3, 0.45, 4)


def dayroom_table(p):
    """Round stainless day-room table with four stools on arms."""
    p.lathe("stainless", [(0, 0.735), (0.5, 0.735), (0.545, 0.742), (0.555, 0.755), (0.548, 0.768), (0.53, 0.772), (0, 0.772)], seg=48)
    p.cyl("steel", (0, 0.1, 0), (0, 0.735, 0), 0.065, 24, bevel=0.004)
    p.lathe("steel", [(0, 0.69), (0.2, 0.69), (0.2, 0.72), (0.18, 0.735), (0, 0.735)], seg=32)
    p.lathe("steel", [(0, 0.0), (0.3, 0.0), (0.3, 0.012), (0.12, 0.05), (0.075, 0.12), (0, 0.12)], seg=32)
    for i in range(6):
        t = i / 6 * 2 * math.pi
        p.bolt("steel", (0.25 * math.cos(t), 0.012, 0.25 * math.sin(t)))
    for i in range(4):
        t = math.pi / 4 + i * math.pi / 2
        d = V(math.cos(t), 0, math.sin(t))
        p.tube("steel", [d * 0.05 + V(0, 0.16, 0), d * 0.74 + V(0, 0.16, 0), d * 0.74 + V(0, 0.43, 0)], 0.024, 12, bend=0.1)
        q = d * 0.74
        p.cyl("steel", (q.x, 0.4, q.z), (q.x, 0.43, q.z), 0.034, 16, bevel=0.003)
        p.stool_seat("stainless", q.x, q.z)


def guard_desk(p):
    """Officers' station: steel desk with a laminate top, drawer pedestal,
    monitor, keyboard, phone, log book, radio charger, mug. Seated on +z."""
    p.box("wood", (-0.8, 0.74, -0.38), (0.8, 0.775, 0.38), bevel=0.006, seg=2)
    p.box("steel", (-0.8, 0.0, -0.38), (-0.76, 0.74, 0.36), bevel=0.004)
    p.box("steel", (-0.76, 0.2, -0.38), (0.76, 0.72, -0.35), bevel=0.004)
    p.box("steel", (0.32, 0.0, -0.38), (0.8, 0.74, 0.36), bevel=0.006)
    for i, (y0, y1) in enumerate([(0.03, 0.33), (0.35, 0.53), (0.55, 0.72)]):
        p.box("steel", (0.34, y0, 0.36), (0.78, y1, 0.375), bevel=0.004)
        p.box("chrome", (0.48, (y0 + y1) / 2 + 0.03, 0.375), (0.64, (y0 + y1) / 2 + 0.045, 0.39), bevel=0.004)
    yt = 0.775
    # Monitor.
    p.box("dark", (-0.35, yt, -0.28), (-0.05, yt + 0.01, -0.12), bevel=0.003)
    p.box("dark", (-0.22, yt, -0.22), (-0.18, yt + 0.25, -0.19), bevel=0.006)
    with p.at(Matrix.Translation(V(-0.2, yt + 0.33, -0.2)) @ Matrix.Rotation(math.radians(-8), 4, "X")):
        p.box("dark", (-0.28, -0.17, -0.025), (0.28, 0.17, 0.0), bevel=0.008, seg=2)
        p.box("screen", (-0.26, -0.15, 0.0), (0.26, 0.155, 0.002), bevel=0.0)
    p.box("dark", (-0.4, yt, 0.0), (0.0, yt + 0.02, 0.14), bevel=0.006)
    p.box("rubber", (0.06, yt, 0.04), (0.12, yt + 0.02, 0.14), bevel=0.008)
    # Phone, log book, pen, radio charger, mug.
    p.box("dark", (0.35, yt, -0.3), (0.55, yt + 0.06, -0.12), bevel=0.012, seg=2)
    p.box("dark", (0.37, yt + 0.06, -0.3), (0.53, yt + 0.09, -0.24), bevel=0.012, seg=2)
    with p.at(Matrix.Translation(V(0.25, yt, 0.12)) @ yaw_matrix(0.2)):
        p.box("green", (-0.16, 0.0, -0.11), (0.16, 0.02, 0.11), bevel=0.003)
        p.box("paper", (-0.155, 0.02, -0.105), (0.155, 0.024, 0.105), bevel=0.001)
        p.cyl("dark", (-0.05, 0.026, 0.03), (0.09, 0.026, 0.06), 0.004, 6)
    p.box("dark", (0.6, yt, -0.32), (0.74, yt + 0.05, -0.18), bevel=0.008)
    p.box("dark", (0.64, yt + 0.05, -0.27), (0.7, yt + 0.25, -0.23), bevel=0.01, seg=2)
    p.box("led", (0.69, yt + 0.035, -0.322), (0.71, yt + 0.045, -0.318), bevel=0.0)
    with p.at(Matrix.Translation(V(-0.55, yt, 0.05))):
        cup(p)


def office_chair(p):
    """Five-star office chair, seat facing -z."""
    for i in range(5):
        t = i / 5 * 2 * math.pi
        d = V(math.cos(t), 0, math.sin(t))
        p.tube("dark", [V(0, 0.1, 0), d * 0.3 + V(0, 0.08, 0)], 0.02, 8)
        q = d * 0.3
        p.cyl("dark", (q.x, 0.08, q.z), (q.x, 0.04, q.z), 0.012, 8)
        p.lathe("rubber", [(0.0, -0.025), (0.03, -0.025), (0.035, 0.0), (0.03, 0.025), (0, 0.025)], (q.x, 0.035, q.z), 12, axis=(math.sin(t), 0, -math.cos(t)))
    p.cyl("dark", (0, 0.09, 0), (0, 0.13, 0), 0.06, 16, bevel=0.01)
    p.cyl("chrome", (0, 0.13, 0), (0, 0.4, 0), 0.022, 16)
    p.box("dark", (-0.12, 0.38, -0.12), (0.12, 0.42, 0.12), bevel=0.01)
    p.box("fabric_dark", (-0.24, 0.42, -0.24), (0.24, 0.5, 0.22), bevel=0.035, seg=3)
    p.box("dark", (-0.03, 0.42, 0.18), (0.03, 0.6, 0.24), bevel=0.01)
    with p.at(Matrix.Translation(V(0, 0.78, 0.24)) @ Matrix.Rotation(math.radians(8), 4, "X")):
        p.box("fabric_dark", (-0.22, -0.2, -0.03), (0.22, 0.24, 0.04), bevel=0.035, seg=3)
    for s in (-1, 1):
        p.tube("dark", [(s * 0.24, 0.47, 0.12), (s * 0.27, 0.62, 0.1), (s * 0.27, 0.64, -0.12)], 0.016, 8, bend=0.04)
        p.box("rubber", (s * 0.27 - 0.03, 0.635, -0.16), (s * 0.27 + 0.03, 0.66, 0.06), bevel=0.012)


def yard_bench(p):
    """Concrete pedestals with three enamelled steel slats; along x."""
    for x in (-1.2, 1.2):
        p.box("concrete", (x - 0.12, -0.05, -0.22), (x + 0.12, 0.4, 0.22), bevel=0.025, seg=2)
        p.box("steel", (x - 0.1, 0.4, -0.25), (x + 0.1, 0.41, 0.25), bevel=0.003)
    for z in (-0.18, -0.005, 0.17):
        p.box("green", (-1.5, 0.41, z - 0.065), (1.5, 0.455, z + 0.065), bevel=0.012, seg=3)
        for x in (-1.2, 1.2):
            for dz in (-0.03, 0.03):
                p.bolt("chrome", (x, 0.455, z + dz), r=0.007, h=0.004)


def pullup_bars(p):
    """Three posts set in concrete with two bars (2.28 and 1.95 m)."""
    for x in (-2.0, 0.0, 2.0):
        p.box("concrete", (x - 0.18, -0.05, -0.18), (x + 0.18, 0.06, 0.18), bevel=0.02)
        p.cyl("steel", (x, 0.0, 0), (x, 2.4, 0), 0.045, 20, bevel=0.006)
        p.cyl("steel", (x, 2.4, 0), (x, 2.42, 0), 0.05, 20, bevel=0.006)
    for (a, b, y) in [(-2.0, 0.0, 2.28), (0.0, 2.0, 1.95)]:
        p.cyl("chrome", (a, y, 0), (b, y, 0), 0.016, 12)
        for x in (a, b):
            p.cyl("steel", (x - 0.06, y, 0), (x + 0.06, y, 0), 0.05, 16, bevel=0.005)


def dip_bars(p):
    for z in (-0.25, 0.25):
        p.cyl("chrome", (-0.6, 1.2, z), (0.6, 1.2, z), 0.022, 12, bevel=0.004)
        for x in (-0.5, 0.5):
            p.box("concrete", (x - 0.12, -0.05, z - 0.12), (x + 0.12, 0.05, z + 0.12), bevel=0.015)
            p.cyl("steel", (x, 0.0, z), (x, 1.2, z), 0.03, 16)
            p.cyl("steel", (x, 1.16, z), (x, 1.24, z), 0.04, 16, bevel=0.005)


def hoop(p):
    """Basketball hoop: padded post, arm, backboard with a painted square,
    rim and chain net. Origin at the post; board faces +x."""
    p.box("concrete", (-0.2, -0.05, -0.2), (0.2, 0.1, 0.2), bevel=0.02)
    p.cyl("steel", (0, 0.0, 0), (0, 3.3, 0), 0.08, 24, bevel=0.01)
    p.cyl("green", (0, 0.1, 0), (0, 1.8, 0), 0.12, 24, bevel=0.03)
    p.tube("steel", [(0, 3.1, 0), (0, 3.3, 0), (1.6, 3.3, 0)], 0.05, 16, bend=0.25)
    p.tube("steel", [(0, 2.6, 0), (1.0, 3.28, 0)], 0.03, 10)
    bx = 1.6
    p.box("steel", (bx, 2.8, -0.9), (bx + 0.05, 3.85, 0.9), bevel=0.012, seg=2)
    p.box("paint_white", (bx + 0.05, 3.0, -0.3), (bx + 0.054, 3.03, 0.3), bevel=0.0)
    p.box("paint_white", (bx + 0.05, 3.42, -0.3), (bx + 0.054, 3.45, 0.3), bevel=0.0)
    for z in (-0.3, 0.27):
        p.box("paint_white", (bx + 0.05, 3.0, z), (bx + 0.054, 3.45, z + 0.03), bevel=0.0)
    p.box("paint_white", (bx + 0.05, 2.8, -0.9), (bx + 0.054, 2.84, 0.9), bevel=0.0)
    rim = V(bx + 0.05 + 0.15 + 0.23, 3.05, 0)
    p.ring("orange", rim, (0, 1, 0), 0.23, 0.01, 40, 8)
    p.box("orange", (bx + 0.05, 3.03, -0.08), (bx + 0.22, 3.07, 0.08), bevel=0.006)
    # Chain net: zigzag strands tapering down.
    n = 12
    for i in range(n):
        t0 = 2 * math.pi * i / n
        t1 = 2 * math.pi * (i + 0.5) / n
        pts = []
        for k in range(5):
            r = 0.23 - k * 0.022
            t = t0 if k % 2 == 0 else t1
            pts.append(rim + V(r * math.cos(t), -k * 0.1, r * math.sin(t)))
        p.tube("chrome", pts, 0.0035, 4, bend=0.0, caps=False)


def flood_pole(p):
    """Tapered steel pole (9 m) with a two-lamp head aimed at +x."""
    p.box("concrete", (-0.3, -0.05, -0.3), (0.3, 0.25, 0.3), bevel=0.03, seg=2)
    p.cyl("steel", (0, 0.25, 0), (0, 9.0, 0), 0.13, 20, r2=0.07)
    p.lathe("steel", [(0, 0.25), (0.22, 0.25), (0.22, 0.27), (0.14, 0.32), (0, 0.32)], seg=20)
    for z in (-0.12, 0.12):
        p.bolt("steel", (0.18, 0.27, z), r=0.015, h=0.03)
        p.bolt("steel", (-0.18, 0.27, z), r=0.015, h=0.03)
    p.tube("steel", [(0, 8.9, 0), (0, 9.05, 0), (0.6, 9.1, 0)], 0.04, 10, bend=0.15)
    p.box("steel", (0.55, 9.0, -0.6), (0.65, 9.1, 0.6), bevel=0.01)
    for z in (-0.35, 0.35):
        with p.at(Matrix.Translation(V(0.8, 9.0, z)) @ Matrix.Rotation(math.radians(35), 4, "Z")):
            p.box("steel", (-0.22, -0.08, -0.25), (0.22, 0.12, 0.25), bevel=0.02, seg=2)
            p.box("lamp_warm", (-0.19, -0.081, -0.22), (0.19, -0.075, 0.22), bevel=0.0)
            for i in range(5):
                p.box("steel", (-0.2 + i * 0.1, 0.12, -0.24), (-0.18 + i * 0.1, 0.16, 0.24), bevel=0.003)


def watchtower(p):
    """Guard tower: concrete shaft, catwalk with railing, glazed cab, roof
    with parapet, antenna and a searchlight. Origin at the base center."""
    p.box("concrete", (-1.5, -0.1, -1.5), (1.5, 0.25, 1.5), bevel=0.03, seg=2)
    p.box("concrete", (-1.1, 0.25, -1.1), (1.1, 4.5, 1.1), bevel=0.05, seg=2)
    for y in (1.6, 3.1):
        p.box("concrete", (-1.13, y, -1.13), (1.13, y + 0.12, 1.13), bevel=0.02)
    p.box("steel", (-0.45, 0.25, 1.1), (0.45, 2.35, 1.16), bevel=0.01)
    p.box("concrete", (-0.6, 2.35, 1.1), (0.6, 2.5, 1.5), bevel=0.02)
    p.box("dark", (-0.15, 3.6, -1.12), (0.15, 4.0, -1.1), bevel=0.0)
    # Catwalk slab and railing.
    s = 2.1
    p.box("concrete", (-s, 4.5, -s), (s, 4.75, s), bevel=0.03, seg=2)
    p.box("grate", (-s + 0.02, 4.75, -s + 0.02), (s - 0.02, 4.77, s - 0.02), bevel=0.0)
    rail = s - 0.06
    for y in (5.25, 5.8):
        p.tube("steel", [(-rail, y, -rail), (rail, y, -rail), (rail, y, rail), (-rail, y, rail), (-rail, y, -rail)], 0.022, 10, bend=0.1)
    k = 6
    for i in range(k + 1):
        t = -rail + 2 * rail * i / k
        for (x, z) in [(t, -rail), (t, rail), (-rail, t), (rail, t)]:
            p.cyl("steel", (x, 4.77, z), (x, 5.8, z), 0.02, 8)
    for y in (4.9,):
        p.box("steel", (-rail, y, -rail - 0.01), (rail, y + 0.1, -rail + 0.01), bevel=0.003)
        p.box("steel", (-rail, y, rail - 0.01), (rail, y + 0.1, rail + 0.01), bevel=0.003)
        p.box("steel", (-rail - 0.01, y, -rail), (-rail + 0.01, y + 0.1, rail), bevel=0.003)
        p.box("steel", (rail - 0.01, y, -rail), (rail + 0.01, y + 0.1, rail), bevel=0.003)
    # Cab: lower wall, window band with mullions, head band.
    c = 1.5
    p.box("concrete", (-c, 4.75, -c), (c, 5.6, c), bevel=0.02)
    p.box("steel", (-c - 0.02, 5.6, -c - 0.02), (c + 0.02, 5.68, c + 0.02), bevel=0.01)
    p.box("glass", (-c + 0.06, 5.68, -c + 0.06), (c - 0.06, 6.9, c - 0.06), bevel=0.0)
    for i in range(5):
        t = -c + 2 * c * i / 4
        for (x, z, sx, sz) in [(t, -c, 0.06, 0.08), (t, c, 0.06, 0.08), (-c, t, 0.08, 0.06), (c, t, 0.08, 0.06)]:
            p.box("steel", (x - sx / 2, 5.68, z - sz / 2), (x + sx / 2, 6.9, z + sz / 2), bevel=0.006)
    p.box("steel", (-c - 0.03, 6.9, -c - 0.03), (c + 0.03, 7.15, c + 0.03), bevel=0.012)
    p.box("steel", (-c + 0.5, 4.77, c - 0.05), (-c + 1.4, 6.9, c + 0.02), bevel=0.01)
    # Roof slab with overhang and parapet.
    r = 1.9
    p.box("concrete", (-r, 7.15, -r), (r, 7.35, r), bevel=0.03, seg=2)
    for (lo, hi) in [((-r, 7.35, -r), (r, 7.6, -r + 0.12)), ((-r, 7.35, r - 0.12), (r, 7.6, r)), ((-r, 7.35, -r), (-r + 0.12, 7.6, r)), ((r - 0.12, 7.35, -r), (r, 7.6, r))]:
        p.box("concrete", lo, hi, bevel=0.02)
    p.box("steel", (-0.4, 7.35, -0.4), (0.4, 7.45, 0.4), bevel=0.01)
    p.cyl("steel", (1.4, 7.35, 1.4), (1.4, 10.0, 1.4), 0.025, 8)
    p.cyl("steel", (1.4, 9.4, 1.4), (1.4, 9.4, 1.0), 0.012, 6)
    # Searchlight on a yoke at the front corner.
    q = V(-1.3, 7.35, -1.3)
    p.cyl("steel", q, q + V(0, 0.3, 0), 0.08, 16, bevel=0.01)
    p.tube("steel", [q + V(-0.28, 0.75, 0), q + V(-0.28, 0.3, 0), q + V(0.28, 0.3, 0), q + V(0.28, 0.75, 0)], 0.025, 10, bend=0.06)
    with p.at(Matrix.Translation(q + V(0, 0.75, 0)) @ look_at_matrix(V(-0.5, -0.35, -0.8))):
        p.lathe("steel", [(0, -0.3), (0.18, -0.3), (0.24, -0.15), (0.26, 0.2), (0.28, 0.24), (0.28, 0.26), (0.24, 0.26), (0, 0.26)], (0, 0, 0), 32, axis=(0, 0, 1))
        p.cyl("glass", (0, 0, 0.262), (0, 0, 0.27), 0.24, 32)
        for i in range(-2, 3):
            p.box("steel", (-0.25, i * 0.09 - 0.008, 0.26), (0.25, i * 0.09 + 0.008, 0.275), bevel=0.0)
    p.box("lamp_warm", (-0.1, 6.95, -c - 0.06), (0.1, 7.0, -c - 0.03), bevel=0.0)


PROPS = {
    "mess_table": (mess_table, dict(res=0.2)),
    "table_set_a": (table_set_a, dict(res=0.2, ao=0.3)),
    "table_set_b": (table_set_b, dict(res=0.2, ao=0.3)),
    "table_set_c": (table_set_c, dict(res=0.2, ao=0.3)),
    "table_set_player": (table_set_player, dict(res=0.2, ao=0.3)),
    "meal_tray_a": (meal_tray_a, dict(res=1.0, ao=0.06)),
    "meal_tray_b": (meal_tray_b, dict(res=1.0, ao=0.06)),
    "eaten_tray_a": (eaten_tray_a, dict(res=1.0, ao=0.06)),
    "eaten_tray_b": (eaten_tray_b, dict(res=1.0, ao=0.06)),
    "empty_tray": (empty_tray, dict(res=1.0, ao=0.08)),
    "tray_stack": (tray_stack, dict(res=1.0, ao=0.1)),
    "cup": (cup, dict(res=1.0, ao=0.05)),
    "milk_carton": (milk_carton, dict(res=0.03, ao=0.05)),
    "steam_table_a": (steam_table_a, dict(res=0.25)),
    "steam_table_b": (steam_table_b, dict(res=0.25)),
    "kettle": (kettle, dict(res=0.15)),
    "pot_small": (pot_small, dict(res=1.0, ao=0.15)),
    "pot_large": (pot_large, dict(res=1.0, ao=0.15)),
    "dryer": (dryer, dict(res=0.15, walls=(("z", 0.5, 1),))),
    "washer": (washer, dict(res=0.15)),
    "laundry_cart": (laundry_cart, dict(res=0.15)),
    "folding_table_a": (folding_table_a, dict(res=0.2)),
    "folding_table_b": (folding_table_b, dict(res=0.2)),
    "chem_drum": (chem_drum, dict(res=0.15)),
    "mop_bucket": (mop_bucket, dict(res=0.1)),
    "dayroom_table": (dayroom_table, dict(res=0.2)),
    "guard_desk": (guard_desk, dict(res=0.15)),
    "office_chair": (office_chair, dict(res=0.15)),
    "yard_bench": (yard_bench, dict(res=0.2)),
    "pullup_bars": (pullup_bars, dict(res=0.3)),
    "dip_bars": (dip_bars, dict(res=0.3)),
    "hoop": (hoop, dict(res=0.3)),
    "flood_pole": (flood_pole, dict(res=0.6)),
    "watchtower": (watchtower, dict(res=0.6, ao=1.5)),
}


# --- Blender side -------------------------------------------------------------


def clear():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def box_uvs(bm, tile):
    """World-anchored box projection: the face's dominant axis picks the
    plane (as src/geo.rs uv_axes), meters / tile. V flipped for glTF."""
    uv = bm.loops.layers.uv.verify()
    for f in bm.faces:
        n = f.normal
        ax = max(range(3), key=lambda i: abs(n[i]))
        for l in f.loops:
            p = l.vert.co
            if ax == 0:
                u, v = p.z * (-1 if n.x > 0 else 1), p.y
            elif ax == 1:
                u, v = p.x, p.z * (1 if n.y > 0 else -1)
            else:
                u, v = p.x * (1 if n.z > 0 else -1), p.y
            l[uv].uv = (u / tile, 1.0 - (-v / tile))


def build_objects(prop):
    coll = bpy.data.collections.new(prop.name)
    bpy.context.scene.collection.children.link(coll)
    objs = []
    for mat, bm in sorted(prop.parts.items()):
        bm.normal_update()
        if MATS[mat][1] is not None:
            box_uvs(bm, MATS[mat][1])
        if not MATS[mat][3] and MATS[mat][1] is not None:
            # Enough vertices for the occlusion bake.
            for _ in range(6):
                long = [e for e in bm.edges if e.calc_length() > prop.res]
                if not long or len(bm.verts) > 120000:
                    break
                bmesh.ops.subdivide_edges(bm, edges=long, cuts=1, use_grid_fill=True)
        bmesh.ops.transform(bm, matrix=GAME_TO_BLENDER, verts=bm.verts)
        me = bpy.data.meshes.new(mat)
        bm.to_mesh(me)
        bm.free()
        me.shade_smooth()
        if mat not in ORGANIC:
            me.set_sharp_from_angle(angle=math.radians(32))
        col = me.color_attributes.new(name="Col", type="FLOAT_COLOR", domain="POINT")
        me.color_attributes.active_color = col
        me.color_attributes.render_color_index = me.color_attributes.active_color_index
        ob = bpy.data.objects.new(mat, me)
        coll.objects.link(ob)
        objs.append(ob)
    return objs


def build_slots(prop):
    """Empties `slot__<prop>` at the slot matrices (game -> Blender axes)."""
    out = []
    inv = GAME_TO_BLENDER.inverted()
    for name, m in prop.slots:
        e = bpy.data.objects.new(f"slot__{name}", None)
        e.matrix_world = GAME_TO_BLENDER @ m @ inv
        bpy.context.scene.collection.objects.link(e)
        out.append(e)
    return out


def bake_ao(prop, objs):
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.samples = 64
    world = bpy.data.worlds.new("bake")
    sc.world = world
    world.light_settings.distance = prop.ao
    helpers = []

    def plane(name, size, loc, rot):
        bpy.ops.mesh.primitive_plane_add(size=size, location=loc, rotation=rot)
        ob = bpy.context.active_object
        ob.name = name
        helpers.append(ob)

    plane("floor", 40, (0, 0, -0.001), (0, 0, 0))
    for (axis, at, sign) in prop.walls:
        if axis == "z":  # game z -> blender -y
            plane("wall", 40, (0, -(at + 0.001 * sign), 0), (math.pi / 2, 0, 0))
        else:
            plane("wall", 40, (at + 0.001 * sign, 0, 0), (0, math.pi / 2, 0))
    mat = bpy.data.materials.new("bake")
    for ob in objs:
        ob.data.materials.append(mat)
    bake = [ob for ob in objs if not MATS[ob.name.split(".")[0]][3]]
    bpy.ops.object.select_all(action="DESELECT")
    for ob in bake:
        ob.select_set(True)
    if bake:
        bpy.context.view_layer.objects.active = bake[0]
        bpy.ops.object.bake(type="AO", target="VERTEX_COLORS", use_clear=True)
    for ob in objs:
        col = ob.data.color_attributes["Col"]
        n = len(col.data)
        buf = [0.0] * (n * 4)
        if ob in bake:
            col.data.foreach_get("color", buf)
            # Food lets light through (no subsurface in the game): softer
            # occlusion, plus piece-to-piece color variation.
            food = ob.name.startswith("food_")
            k = 0.55 if food else 0.82
            verts = ob.data.vertices
            for i in range(n):
                ao = buf[i * 4]
                c = 1.0 - k * (1.0 - ao ** 0.9)
                if food:
                    c *= 1 + 0.12 * noise.noise(verts[i].co * 140)
                buf[i * 4:i * 4 + 4] = (c, c, c, 1.0)
        else:
            buf = [1.0] * (n * 4)
        col.data.foreach_set("color", buf)
        ob.data.materials.clear()
    for h in helpers:
        bpy.data.objects.remove(h, do_unlink=True)


def export(prop, objs):
    OUT.mkdir(parents=True, exist_ok=True)
    bpy.ops.object.select_all(action="DESELECT")
    for ob in objs:
        ob.select_set(True)
    bpy.ops.export_scene.gltf(
        filepath=str(OUT / f"{prop.name}.glb"),
        export_format="GLB",
        use_selection=True,
        export_materials="NONE",
        export_vertex_color="ACTIVE",
        export_active_vertex_color_when_no_material=True,
        export_yup=True,
        export_apply=False,
        export_tangents=False,
        export_normals=True,
    )


def look(name):
    tex, _tile, tint, emit = MATS[name]
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    bsdf = nt.nodes["Principled BSDF"]
    vc = nt.nodes.new("ShaderNodeVertexColor")
    vc.layer_name = "Col"
    mix = nt.nodes.new("ShaderNodeMix")
    mix.data_type = "RGBA"
    mix.blend_type = "MULTIPLY"
    mix.inputs["Factor"].default_value = 1.0
    nt.links.new(vc.outputs["Color"], mix.inputs["B"])
    if emit:
        bsdf.inputs["Emission Color"].default_value = (*[c / 6 for c in tint], 1)
        bsdf.inputs["Emission Strength"].default_value = 6.0
        return m
    if tex:
        col = nt.nodes.new("ShaderNodeTexImage")
        col.image = bpy.data.images.load(str(TEX / f"{tex}_color.png"), check_existing=True)
        base = col.outputs["Color"]
        if tint:
            tm = nt.nodes.new("ShaderNodeMix")
            tm.data_type = "RGBA"
            tm.blend_type = "MULTIPLY"
            tm.inputs["Factor"].default_value = 1.0
            tm.inputs["B"].default_value = (*tint, 1)
            nt.links.new(base, tm.inputs["A"])
            base = tm.outputs["Result"]
        nt.links.new(base, mix.inputs["A"])
        orm = nt.nodes.new("ShaderNodeTexImage")
        orm.image = bpy.data.images.load(str(TEX / f"{tex}_orm.png"), check_existing=True)
        orm.image.colorspace_settings.name = "Non-Color"
        sep = nt.nodes.new("ShaderNodeSeparateColor")
        nt.links.new(orm.outputs["Color"], sep.inputs["Color"])
        nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
        nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
        nrm = nt.nodes.new("ShaderNodeTexImage")
        nrm.image = bpy.data.images.load(str(TEX / f"{tex}_normal.png"), check_existing=True)
        nrm.image.colorspace_settings.name = "Non-Color"
        nm = nt.nodes.new("ShaderNodeNormalMap")
        nt.links.new(nrm.outputs["Color"], nm.inputs["Color"])
        nt.links.new(nm.outputs["Normal"], bsdf.inputs["Normal"])
    else:
        mix.inputs["A"].default_value = (*tint, 1)
        bsdf.inputs["Roughness"].default_value = 0.15 if name == "glass" else 0.6
    nt.links.new(mix.outputs["Result"], bsdf.inputs["Base Color"])
    return m


def review(prop, objs):
    RENDERS.mkdir(parents=True, exist_ok=True)
    sc = bpy.context.scene
    for ob in objs:
        ob.data.materials.clear()
        ob.data.materials.append(look(ob.name.split(".")[0]))
    lo = Vector((1e9,) * 3)
    hi = -lo
    for ob in objs:
        for v in ob.data.vertices:
            lo = Vector(map(min, lo, v.co))
            hi = Vector(map(max, hi, v.co))
    ctr, size = (lo + hi) / 2, max((hi - lo).length, 0.2)
    bpy.ops.mesh.primitive_plane_add(size=size * 8, location=(ctr.x, ctr.y, lo.z - 0.001))
    floor = bpy.context.active_object
    fm = bpy.data.materials.new("floor")
    fm.use_nodes = True
    fm.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.32, 0.31, 0.29, 1)
    floor.data.materials.append(fm)
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    sc.collection.objects.link(cam)
    d = Vector((0.9, 1.4, 0.75)).normalized()  # game -z: the props' fronts
    cam.location = ctr + d * size * 1.25
    cam.rotation_euler = (ctr - cam.location).to_track_quat("-Z", "Y").to_euler()
    cam.data.lens = 50
    cam.data.clip_start = 0.01
    sc.camera = cam
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 3.0
    sun.data.angle = math.radians(8)
    sun.rotation_euler = (math.radians(48), 0, math.radians(35))
    sc.collection.objects.link(sun)
    w = bpy.data.worlds.new("w")
    sc.world = w
    w.use_nodes = True
    env = w.node_tree.nodes.new("ShaderNodeTexEnvironment")
    env.image = bpy.data.images.load(str(ROOT / "assets/polyhaven/hdris/factory_yard_4k.hdr"), check_existing=True)
    w.node_tree.links.new(env.outputs["Color"], w.node_tree.nodes["Background"].inputs[0])
    w.node_tree.nodes["Background"].inputs[1].default_value = 0.6
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 48
    sc.cycles.use_denoising = True
    sc.view_settings.view_transform = "AgX"
    sc.render.resolution_x, sc.render.resolution_y = 800, 600
    sc.render.filepath = str(RENDERS / f"{prop.name}.png")
    bpy.ops.render.render(write_still=True)


def run():
    names = [n for n in PROPS if not only or n in only]
    for name in names:
        clear()
        fn, kw = PROPS[name]
        prop = Prop(name, **kw)
        fn(prop)
        objs = build_objects(prop)
        verts = sum(len(o.data.vertices) for o in objs)
        bake_ao(prop, objs)
        if mode == "game":
            export(prop, objs + build_slots(prop))
            tris = sum(sum(len(f.vertices) - 2 for f in o.data.polygons) for o in objs)
            print(f"prop {name}: {len(objs)} materials, {verts} vertices, {tris} triangles")
        else:
            review(prop, objs)
            print(f"rendered {name}")


run()
