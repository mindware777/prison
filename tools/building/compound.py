"""Geometry of the prison compound from the master plan (plan.py).

Pure Python, no Blender: `build()` returns mesh buckets keyed by
(material, detail class, group). tools/blender/prison.py turns each bucket
into an object named `<material>__<class>__<group>` and exports the GLB;
the game (src/compound.rs) maps the material part of the name onto its
building kit and the class onto a draw distance:

    ext   building shells, wall, ground: always drawn
    mid   courts, fences, exterior fixtures: up to ~150 m
    int   interiors (halls, rooms): up to ~70 m
    fine  cells, bars, rails, furniture: up to ~40 m

Coordinates are the game's (+X east, +Y up, +Z north). UVs follow
src/geo.rs: world-anchored, `tile` meters per repeat, V down. Vertex colors
carry the same baked corner darkening as the game's procedural rooms.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import plan as P  # noqa: E402

# Meters per texture repeat for each material the compound uses (the game's
# kit sets, src/arch.rs; `None` = flat color).
TILE = {
    "wall": 2.0, "band": 2.0, "floor": 4.0, "cellfloor": 3.0, "ceiling": 3.0,
    "steel": 1.5, "stainless": 1.0, "rust": 2.0, "grate": 1.0, "tile": 1.2,
    "brick": 1.5, "concrete": 4.0, "asphalt": 5.0, "yellow": 1.5, "green": 1.5,
    "roof": 4.0, "facade": 4.0, "gravel": 4.0, "plaster": 1.6, "bars": 1.0, "railing": 2.0,
    "grass": 6.0, "dirt": 5.0, "sidewalk": 2.0,
}
FLAT = {"rubber", "glass", "linen", "orange", "paint_white", "paint_yellow", "lamp", "lamp_warm", "dark", "wood", "curtain", "window_lit"}

X, Y, Z = 0, 1, 2


def v3(x, y, z):
    return (float(x), float(y), float(z))


def add(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def mul(a, s):
    return (a[0] * s, a[1] * s, a[2] * s)


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def length(a):
    return math.sqrt(dot(a, a))


def norm(a):
    n = length(a)
    return (a[0] / n, a[1] / n, a[2] / n) if n > 1e-9 else (0.0, 0.0, 0.0)


def uv_axes(n):
    a = (abs(n[0]), abs(n[1]), abs(n[2]))
    if a[1] > a[0] and a[1] > a[2]:
        return (1, 0, 0), (0, 0, 1)
    if a[0] > a[2]:
        return (0, 0, 1), (0, 1, 0)
    return (1, 0, 0), (0, 1, 0)


# --- shading (src/arch.rs) --------------------------------------------------


def flat(p):
    return 1.0


def room_shade(floor, ceil, x0, x1, z0, z1):
    def f(p):
        h = max(p[1] - floor, 0.0)
        c = max(ceil - p[1], 0.0)
        ex = min(abs(p[0] - x0), abs(x1 - p[0]))
        ez = min(abs(p[2] - z0), abs(z1 - p[2]))
        corner = min(ex, ez)
        s = 0.6 + 0.4 * min(h / 0.7, 1.0) ** 0.7
        s *= 0.72 + 0.28 * min(c / 0.8, 1.0)
        s *= 0.72 + 0.28 * min(corner / 0.6, 1.0)
        return s

    return f


def ground_shade(gy=P.GROUND):
    return lambda p: 0.62 + 0.38 * min(max((p[1] - gy) / 0.8, 0.0), 1.0) ** 0.6


def hash01(*k):
    h = 2166136261
    for v in k:
        h = ((h ^ (int(v * 1000) & 0xFFFFFFFF)) * 16777619) & 0xFFFFFFFF
    return (h & 0xFFFF) / 65535.0


# --- mesh buckets -------------------------------------------------------------


class Geo:
    __slots__ = ("verts", "uvs", "cols", "faces", "smooth")

    def __init__(self):
        self.verts, self.uvs, self.cols, self.faces, self.smooth = [], [], [], [], []


# Groups the player walks through in the game: their solid boxes become
# colliders (assets/custom/prison/colliders.txt, src/compound.rs).
WALK = {"bathhouse", "infirmary", "chapel", "library", "north_corridor", "industries", "control", "visitation", "segregation"}
NO_COLLIDE = {"floor", "cellfloor", "paint_yellow", "paint_white", "lamp", "lamp_warm", "ceiling", "roof"}


def walkable(group):
    return group in WALK or (group.startswith("spine") and not group.startswith("spinegate"))


class Scene:
    def __init__(self):
        self.buckets = {}
        self.cls = "ext"
        self.group = "site"
        # (x0, z0, x1, z1, low) of solid boxes standing on a walked floor.
        self.cols = set()
        # Doorways the game may lock: (facility key, x0, z0, x1, z1).
        self.doors = []
        self.no_col = False

    def collide(self, mat, x0, y0, z0, x1, y1, z1):
        if self.no_col or mat in NO_COLLIDE or not walkable(self.group):
            return
        if y0 > 0.35 or y1 < 0.45 or x1 - x0 < 0.01 or z1 - z0 < 0.01:
            return
        self.cols.add((round(x0, 3), round(z0, 3), round(x1, 3), round(z1, 3), y1 < 1.3))

    def geo(self, mat):
        key = (mat, self.cls, self.group)
        g = self.buckets.get(key)
        if g is None:
            g = self.buckets[key] = Geo()
        return g

    # Quads ------------------------------------------------------------------

    def quad(self, mat, o, u, v, shade=flat, step=1.2, tile=None, uvmap=None):
        """Quad from `o` spanning `u`, `v` (normal = u × v), subdivided so
        the baked shade varies smoothly."""
        g = self.geo(mat)
        n = norm(cross(u, v))
        t = tile or TILE.get(mat, 1.0)
        ax, ay = uv_axes(n)
        if uvmap is None:
            uvmap = lambda p: (dot(p, ax) / t, -dot(p, ay) / t)
        lu, lv = length(u), length(v)
        if shade is flat:
            su = sv = 1
        else:
            su = max(1, min(24, math.ceil(lu / step)))
            sv = max(1, min(24, math.ceil(lv / step)))
        base = len(g.verts)
        for j in range(sv + 1):
            for i in range(su + 1):
                p = add(o, add(mul(u, i / su), mul(v, j / sv)))
                g.verts.append(p)
                g.uvs.append(uvmap(p))
                g.cols.append(min(max(shade(p), 0.0), 1.0))
        row = su + 1
        for j in range(sv):
            for i in range(su):
                a = base + j * row + i
                g.faces.append((a, a + 1, a + row + 1, a + row))
                g.smooth.append(False)

    def box(self, mat, lo, hi, faces=63, shade=flat, step=1.2, tile=None):
        """Axis-aligned box. Face bits: 1 -x, 2 +x, 4 -y, 8 +y, 16 -z, 32 +z."""
        x0, y0, z0 = (min(lo[i], hi[i]) for i in range(3))
        x1, y1, z1 = (max(lo[i], hi[i]) for i in range(3))
        self.collide(mat, x0, y0, z0, x1, y1, z1)
        dx, dy, dz = (x1 - x0, 0, 0), (0, y1 - y0, 0), (0, 0, z1 - z0)
        mn = (x0, y0, z0)
        q = lambda o, u, v: self.quad(mat, o, u, v, shade, step, tile)
        if faces & 1:
            q(mn, dz, dy)
        if faces & 2:
            q((x1, y0, z0), dy, dz)
        if faces & 4:
            q(mn, dx, dz)
        if faces & 8:
            q((x0, y1, z0), dz, dx)
        if faces & 16:
            q(mn, dy, dx)
        if faces & 32:
            q((x0, y0, z1), dx, dy)

    def cyl(self, mat, a, b, r, sides=6, shade=flat):
        g = self.geo(mat)
        axis = norm(sub(b, a))
        side = norm(cross(axis, (0, 1, 0))) if abs(axis[1]) < 0.9 else norm(cross(axis, (1, 0, 0)))
        up = cross(side, axis)
        ln = length(sub(b, a))
        base = len(g.verts)
        for i in range(sides + 1):
            t = i / sides * math.tau
            radial = add(mul(side, math.cos(t)), mul(up, math.sin(t)))
            for k, p in enumerate((a, b)):
                q = add(p, mul(radial, r))
                g.verts.append(q)
                g.uvs.append((i / sides, k * ln))
                g.cols.append(shade(q))
        for i in range(sides):
            v = base + i * 2
            g.faces.append((v, v + 2, v + 3, v + 1))
            g.smooth.append(True)

    def bar(self, mat, a, b, w, shade=flat):
        """Bar along an axis: four shared-vertex sides, smooth shaded (reads
        as round; half the vertices of a box), no end caps."""
        g = self.geo(mat)
        d = [abs(a[i] - b[i]) for i in range(3)]
        axis = d.index(max(d))
        u_ax, v_ax = [i for i in range(3) if i != axis]
        h = w * 0.5
        ln = d[axis]
        base = len(g.verts)
        corners = [(-h, -h), (h, -h), (h, h), (-h, h)]
        for k, p in enumerate((a, b)):
            for ci, (cu, cv) in enumerate(corners):
                q = list(p)
                q[u_ax] += cu
                q[v_ax] += cv
                q = tuple(q)
                g.verts.append(q)
                g.uvs.append((ci * 0.25, k * ln))
                g.cols.append(shade(q))
        # Winding: outward for a +axis bar; flipped when a > b.
        flip = (b[axis] < a[axis]) != (axis == 1)
        for ci in range(4):
            cj = (ci + 1) % 4
            f = (base + ci, base + cj, base + 4 + cj, base + 4 + ci)
            g.faces.append(f[::-1] if flip else f)
            g.smooth.append(True)

    def tube_path(self, mat, pts, r, sides=3):
        """Thin tube through `pts` with shared rings (wire, coils)."""
        g = self.geo(mat)
        base = len(g.verts)
        n = len(pts)
        for i, p in enumerate(pts):
            d = norm(sub(pts[min(i + 1, n - 1)], pts[max(i - 1, 0)]))
            side = norm(cross(d, (0, 1, 0))) if abs(d[1]) < 0.9 else norm(cross(d, (1, 0, 0)))
            up = cross(side, d)
            for k in range(sides):
                t = k / sides * math.tau
                q = add(p, mul(add(mul(side, math.cos(t)), mul(up, math.sin(t))), r))
                g.verts.append(q)
                g.uvs.append((k / sides, i * 0.1))
                g.cols.append(1.0)
        for i in range(n - 1):
            for k in range(sides):
                kk = (k + 1) % sides
                a0, a1 = base + i * sides + k, base + i * sides + kk
                b0, b1 = a0 + sides, a1 + sides
                g.faces.append((a0, a1, b1, b0))
                g.smooth.append(True)


# --- rooms (port of src/arch.rs Builder::room) ---------------------------------


def room(s, lo, hi, t, floor="floor", ceiling="ceiling", inside="wall", outside="concrete", foot=0.0, walls=None, band=None, trim="steel", roof=True, skip_outer=()):
    """Room shell. `walls[side]` = list of openings (from, to, bottom, top)
    along the wall, side 0 west, 1 east, 2 south, 3 north; `None` leaves
    the wall out (shared with a neighbour). `band` = (material, height)."""
    x0, y0, z0 = lo
    x1, y1, z1 = hi
    sh = room_shade(y0, y1, x0, x1, z0, z1)
    s.box(floor, (x0, y0 - 0.1, z0), (x1, y0, z1), 8, sh)
    if ceiling:
        s.box(ceiling, (x0, y1, z0), (x1, y1 + 0.05, z1), 4, sh)
    if roof:
        cls = s.cls
        s.cls = "ext"
        s.box("roof", (x0 - t, y1 + 0.05, z0 - t), (x1 + t, y1 + 0.3, z1 + t), 8, ground_shade(y1))
        s.box(outside, (x0 - t, y1 + 0.05, z0 - t), (x1 + t, y1 + 0.3, z1 + t), 1 | 2 | 16 | 32)
        # Parapet.
        for (a, b) in (((x0 - t, z0 - t), (x1 + t, z0 - t + 0.25)), ((x0 - t, z1 + t - 0.25), (x1 + t, z1 + t)), ((x0 - t, z0 - t), (x0 - t + 0.25, z1 + t)), ((x1 + t - 0.25, z0 - t), (x1 + t, z1 + t))):
            s.box(outside, (a[0], y1 + 0.3, a[1]), (b[0], y1 + 0.75, b[1]), 63 & ~4)
        s.cls = cls
    walls = walls or [[], [], [], []]
    for side in range(4):
        if walls[side] is None:
            continue
        wall(s, lo, hi, t, side, walls[side], inside, outside, foot, band, trim, sh, side in skip_outer)


def wall(s, lo, hi, t, side, openings, inside, outside, foot, band, trim, sh, skip_outer=False):
    x0, y0, z0 = lo
    x1, y1, z1 = hi
    a0, a1 = (z0 - t, z1 + t) if side < 2 else (x0, x1)
    ops = sorted(openings)
    # Openings stacked in one column (storeys) share their span: the wall
    # between them is the gaps of the column.
    cols = {}
    for (o0, o1, oy0, oy1) in ops:
        cols.setdefault((o0, o1), []).append((oy0, oy1))
    pieces = []
    at = a0
    for (o0, o1), ys in sorted(cols.items()):
        pieces.append((at, o0, foot, y1))
        y = foot
        for (oy0, oy1) in sorted(ys):
            if oy0 > max(y, y0 + 0.01):
                pieces.append((o0, o1, y, oy0))
            y = oy1
        if y < y1 - 0.01:
            pieces.append((o0, o1, y, y1))
        at = o1
    pieces.append((at, a1, foot, y1))
    for (o0, o1, oy0, _) in ops:
        if oy0 <= y0 + 0.01:
            lo2, hi2 = {
                0: ((x0 - t, y0 - 0.1, o0), (x0, y0, o1)),
                1: ((x1, y0 - 0.1, o0), (x1 + t, y0, o1)),
                2: ((o0, y0 - 0.1, z0 - t), (o1, y0, z0)),
                3: ((o0, y0 - 0.1, z1), (o1, y0, z1 + t)),
            }[side]
            s.box("floor", lo2, hi2, 8)

    def bx(p0, p1, ya, yb, d0, d1):
        return {
            0: ((x0 - d1, ya, p0), (x0 - d0, yb, p1)),
            1: ((x1 + d0, ya, p0), (x1 + d1, yb, p1)),
            2: ((p0, ya, z0 - d1), (p1, yb, z0 - d0)),
            3: ((p0, ya, z1 + d0), (p1, yb, z1 + d1)),
        }[side]

    inner, outer, (e0, e1) = {0: (2, 1, (16, 32)), 1: (1, 2, (16, 32)), 2: (32, 16, (1, 2)), 3: (16, 32, (1, 2))}[side]
    cls = s.cls
    for (p0, p1, ya, yb) in pieces:
        if p1 - p0 < 0.005 or yb - ya < 0.005:
            continue
        yi = max(ya, y0)
        split = min(max(y0 + band[1], yi), yb) if band else yi
        if band and split > yi:
            lo2, hi2 = bx(p0, p1, yi, split, 0, t)
            s.box(band[0], lo2, hi2, inner, sh)
        if yb > split:
            lo2, hi2 = bx(p0, p1, split, yb, 0, t)
            s.box(inside, lo2, hi2, inner, sh)
        if band and trim:
            yt = y0 + band[1]
            if yi < yt < yb:
                lo2, hi2 = bx(p0, p1, yt - 0.03, yt + 0.03, -0.025, 0)
                s.box(trim, lo2, hi2, 63)
        lo2, hi2 = bx(p0, p1, ya, yb, 0, t)
        if not skip_outer:
            s.cls = "ext"
            s.box(outside, lo2, hi2, outer, ground_shade() if ya < 0.5 else flat)
            s.cls = cls
        for e, corner in ((e0, p0 <= a0 + 0.01), (e1, p1 >= a1 - 0.01)):
            s.box(outside if corner else inside, lo2, hi2, e, sh)
        s.box(inside, lo2, hi2, 4 | 8, sh)


def window_grid(start, end, every, width):
    """Openings centered every `every` meters between `start` and `end`."""
    n = int((end - start) // every)
    pad = (end - start - n * every) / 2
    return [start + pad + every * (i + 0.5) - width / 2 for i in range(n)]


def window_unit(s, side, plane, a, b, ya, yb, depth=0.3, bars=True):
    """Steel frame, dark glass and bars in an opening of a wall whose inner
    plane is `plane` (side as in `room`): `a..b` along the wall."""
    out = {0: -1, 1: 1, 2: -1, 3: 1}[side]
    gp = plane + out * depth * 0.6

    def at(along, y, d):
        return (d, y, along) if side < 2 else (along, y, d)

    lo, hi = at(a, ya, gp - 0.01), at(b, yb, gp + 0.01)
    s.box("glass", lo, hi, 63)
    for (p, q) in ((at(a, ya, gp - 0.04), at(b, ya + 0.06, gp + 0.04)), (at(a, yb - 0.06, gp - 0.04), at(b, yb, gp + 0.04)), (at(a, ya, gp - 0.04), at(a + 0.06, yb, gp + 0.04)), (at(b - 0.06, ya, gp - 0.04), at(b, yb, gp + 0.04))):
        s.box("steel", p, q, 63)
    if bars:
        bp = plane + out * depth * 0.85
        n = max(2, round((b - a) / 0.14))
        for i in range(1, n):
            al = a + (b - a) * i / n
            s.bar("bars", at(al, ya, bp), at(al, yb, bp), 0.022)
        s.bar("bars", at(a, (ya + yb) / 2, bp), at(b, (ya + yb) / 2, bp), 0.03)


# --- cell houses ----------------------------------------------------------------


def cell_house(s, b):
    s.group = f"b{b['number']:02}"
    cx, z0, tiers, c = b["cx"], b["z0"], b["tiers"], b["c"]
    row_x, hall_x, roof = b["row_x"], b["hall_x"], b["roof"]
    x0, x1, zs, zn = b["x0"], b["x1"], b["zs"], b["zn"]
    zh0, zh1 = z0, z0 + P.HALL_D
    spine_side = 1 if b["side"] == "W" else 0  # the end wall facing the spine
    t_end = 0.3
    gs = ground_shade()

    # Exterior: long walls (cells' back walls) with a slit window per cell
    # and tier, end walls, roof with a monitor over the hall.
    s.cls = "ext"
    win = []
    for k in range(-c, c + 1):
        xc = cx + k * P.PITCH
        for t in range(tiers):
            win.append((xc - 0.35, xc + 0.35, t * P.TIER + 1.95, t * P.TIER + 2.55))
    for zf, face, inner_z in ((zs, 16, zs + P.WALL), (zn, 32, zn - P.WALL)):
        zlo, zhi = (zs, zs + P.WALL) if face == 16 else (zn - P.WALL, zn)
        wall_with_holes(s, "facade", face, (x0 - t_end, P.GROUND - 0.1, zlo), (x1 + t_end, roof, zhi), win, gs)
        # String courses at each tier and a plinth.
        out = -1 if face == 16 else 1
        for t in range(1, tiers):
            y = t * P.TIER - 0.15
            s.box("concrete", (x0 - t_end, y, zf), (x1 + t_end, y + 0.18, zf + out * 0.08), 63 & ~(16 if face == 32 else 32))
        s.box("concrete", (x0 - t_end - 0.05, P.GROUND - 0.1, zf), (x1 + t_end + 0.05, 0.6, zf + out * 0.12), 63 & ~(16 if face == 32 else 32), gs)
        # Window frames, glass and bars (seen from outside).
        s.cls = "mid"
        for (a, bb, ya, yb) in win:
            window_unit(s, 2 if face == 16 else 3, zf - out * 0.0, a, bb, ya, yb, depth=0.2, bars=False)
            s.box("concrete", (a - 0.08, ya - 0.1, zf), (bb + 0.08, ya, zf + out * 0.1), 63)
        s.cls = "ext"
    door_z = (z0 + 5.0 - P.SPINE_DOOR_W / 2, z0 + 5.0 + P.SPINE_DOOR_W / 2)
    court_door_x = (x0 + 0.6, x0 + 2.0) if spine_side == 1 else (x1 - 2.0, x1 - 0.6)
    for side in (0, 1):
        xe = x0 - t_end if side == 0 else x1
        holes = []
        if side == spine_side:
            holes.append((door_z[0], door_z[1], 0.0, 2.8))
        # Tall barred window in the end wall above the entrance level.
        holes.append((z0 + 3.5, z0 + 6.5, 4.0, roof - 1.6))
        face = 1 if side == 0 else 2
        # (The inner face below brings the reveals.)
        wall_with_holes(s, "facade", face, (xe, P.GROUND - 0.1, zs), (xe + t_end, roof, zn), holes, gs, along_z=True, reveals=False)
        # Inside face.
        s.cls = "int"
        inner_face = 2 if side == 0 else 1
        xi = x0 if side == 0 else x1
        wall_with_holes(s, "wall", inner_face, (xi - (t_end if side == 0 else 0), 0.0, zs + P.WALL), (xi + (0 if side == 0 else t_end), roof, zn - P.WALL), holes, room_shade(0, roof, x0, x1, zs, zn), along_z=True, band=("band", 1.4))
        s.cls = "mid"
        window_unit(s, 0 if side == 0 else 1, xi, z0 + 3.5, z0 + 6.5, 4.0, roof - 1.6, depth=t_end)
        s.cls = "ext"
    spine_sleeve(s, spine_side, x1 + t_end if spine_side == 1 else x0 - t_end, door_z[0], door_z[1], 2.8)
    # Barred sally gate in the entrance (closed), on the facade plane.
    s.cls = "fine"
    gx = x1 + 0.15 if spine_side == 1 else x0 - 0.15
    n = 22
    for i in range(1, n):
        zz = door_z[0] + (door_z[1] - door_z[0]) * i / n
        s.bar("bars", (gx, 0.0, zz), (gx, 2.8, zz), 0.026)
    for yy in (0.12, 1.1, 2.0, 2.7):
        s.box("steel", (gx - 0.03, yy, door_z[0]), (gx + 0.03, yy + 0.08, door_z[1]), 63)
    s.cls = "ext"
    # Court door in the north wall of the far end bay.
    s.cls = "mid"
    s.box("steel", (court_door_x[0], 0.0, zn - 0.02), (court_door_x[1], 2.3, zn + 0.05), 63)
    s.box("concrete", (court_door_x[0] - 0.15, 2.3, zn), (court_door_x[1] + 0.15, 2.5, zn + 0.6), 63)
    s.cls = "ext"
    # Roof: slab with a raised monitor (clerestory) over the hall.
    s.box("roof", (x0 - t_end, roof, zs), (x1 + t_end, roof + 0.3, zh0 + 0.6), 8 | 1 | 2 | 16, gs)
    s.box("roof", (x0 - t_end, roof, zh1 - 0.6), (x1 + t_end, roof + 0.3, zn), 8 | 1 | 2 | 32, gs)
    mz0, mz1 = zh0 + 0.6, zh1 - 0.6
    mh = 1.6
    for zz, face in ((mz0, 16), (mz1, 32)):
        cw = window_grid(x0, x1, 2.5, 1.9)
        holes = [(a, a + 1.9, roof + 0.5, roof + mh - 0.2) for a in cw]
        lo = (x0 - t_end, roof, zz - 0.15) if face == 16 else (x0 - t_end, roof, zz)
        hi = (x1 + t_end, roof + mh, zz) if face == 16 else (x1 + t_end, roof + mh, zz + 0.15)
        wall_with_holes(s, "concrete", face, lo, hi, holes, flat)
        for a in cw:
            s.box("glass", (a, roof + 0.5, zz - 0.03), (a + 1.9, roof + mh - 0.2, zz + 0.03), 63)
    s.box("roof", (x0 - t_end, roof + mh, mz0 - 0.3), (x1 + t_end, roof + mh + 0.25, mz1 + 0.3), 63)
    for xe in (x0 - t_end, x1 + t_end - 0.15):
        s.box("concrete", (xe, roof, mz0), (xe + 0.15, roof + mh, mz1), 63)
    # Parapet and rooftop plant.
    for (lo, hi) in (((x0 - t_end, roof, zs), (x1 + t_end, roof + 0.8, zs + 0.25)), ((x0 - t_end, roof, zn - 0.25), (x1 + t_end, roof + 0.8, zn)), ((x0 - t_end, roof, zs), (x0 - t_end + 0.25, roof + 0.8, zn)), ((x1 + t_end - 0.25, roof, zs), (x1 + t_end, roof + 0.8, zn))):
        s.box("concrete", lo, hi, 63 & ~4)
    s.cls = "mid"
    for i, ux in enumerate((cx - hall_x * 0.6, cx + hall_x * 0.55)):
        uz = zs + 1.2 if i == 0 else zn - 3.4
        s.box("steel", (ux, roof + 0.3, uz), (ux + 3.2, roof + 1.7, uz + 2.2), 63 & ~4)
        s.box("dark", (ux + 0.3, roof + 1.7, uz + 0.3), (ux + 2.9, roof + 1.75, uz + 1.9), 8)
        s.cyl("steel", (ux + 1.6, roof + 1.7, uz + 1.1), (ux + 1.6, roof + 2.3, uz + 1.1), 0.5, 12)
    for i in range(3):
        vx = cx - hall_x + 6 + i * hall_x * 0.8
        s.cyl("steel", (vx, roof + 0.3, zs + 0.8), (vx, roof + 1.1, zs + 0.8), 0.15, 8)

    # Interior: hall floor, cell rows, tiers, catwalks, stairs, fixtures.
    s.cls = "int"
    hs = room_shade(0.0, roof, x0, x1, zs + P.WALL, zn - P.WALL)
    s.box("floor", (x0, -0.2, zh0), (x1, 0.0, zh1), 8, hs, step=2.0)
    for ea, eb in ((x0, cx - row_x), (cx + row_x, x1)):
        s.box("floor", (ea, -0.2, zs + P.WALL), (eb, 0.0, zh0), 8, hs)
        s.box("floor", (ea, -0.2, zh1), (eb, 0.0, zn - P.WALL), 8, hs)
        # End bay walls behind the rows (to the outer walls).
        for zz0, zz1 in ((zs + P.WALL, zh0), (zh1, zn - P.WALL)):
            for face, xx in ((2 if ea == x0 else 1, ea if ea == x0 else eb),):
                pass
    # Long inner walls above the top tier, and the ceiling.
    top = tiers * P.TIER
    s.box("wall", (x0, top - 0.3, zs), (x1, roof, zs + P.WALL), 32, hs, step=2.0)
    s.box("wall", (x0, top - 0.3, zn - P.WALL), (x1, roof, zn), 16, hs, step=2.0)
    s.box("ceiling", (x0, roof - 0.05, zs + P.WALL), (x1, roof, mz0), 4, hs, step=2.0)
    s.box("ceiling", (x0, roof - 0.05, mz1), (x1, roof, zn - P.WALL), 4, hs, step=2.0)
    s.box("ceiling", (x0, roof + mh, mz0), (x1, roof + mh + 0.02, mz1), 4)
    for zz, face in ((mz0, 32), (mz1, 16)):
        s.box("wall", (x0, roof - 0.05, zz - 0.01), (x1, roof + 0.5, zz + 0.01), face)
    # Trusses under the monitor.
    xx = x0 + 2.5
    while xx < x1:
        s.box("steel", (xx - 0.12, roof - 0.55, zh0 + 0.4), (xx + 0.12, roof - 0.25, zh1 - 0.4), 63)
        xx += 5.0
    # End-bay floors under the rows' outer ends at upper tiers (galleries
    # across the end bays connect the two rows).
    for t in range(1, tiers):
        y = t * P.TIER
        for ea, eb in ((x0 + 1.3, cx - row_x), (cx + row_x, x1 - 1.3)):
            s.box("grate", (ea, y - 0.12, zh0), (eb, y, zh1), 63)
            rx = ea if ea > x0 + 1 and eb == cx - row_x else eb
    # Officers' station by the entrance: desk, glass picket.
    ex = x1 - 2.2 if spine_side == 1 else x0 + 2.2
    s.cls = "fine"
    s.box("steel", (ex - 0.45, 0.0, z0 + 7.0), (ex + 0.45, 0.78, z0 + 8.6), 63 & ~4)
    s.box("dark", (ex - 0.3, 0.78, z0 + 7.3), (ex + 0.1, 1.1, z0 + 7.8), 63 & ~4)
    # Painted lines.
    s.box("paint_yellow", (cx - row_x, 0.002, zh0 + 1.95), (cx + row_x, 0.006, zh0 + 2.05), 8)
    s.box("paint_yellow", (cx - row_x, 0.002, zh1 - 2.05), (cx + row_x, 0.006, zh1 - 1.95), 8)
    # Hall lights.
    s.cls = "int"
    xx = cx - row_x + 2.5
    while xx < cx + row_x:
        for zz in (zh0 + 3.0, zh1 - 3.0):
            s.box("lamp", (xx - 0.6, roof - 1.5, zz - 0.07), (xx + 0.6, roof - 1.45, zz + 0.07), 63)
            s.box("dark", (xx - 0.65, roof - 1.45, zz - 0.12), (xx + 0.65, roof - 1.37, zz + 0.12), 63)
        xx += 5.0

    for t in range(tiers):
        y0 = t * P.TIER
        for north in (False, True):
            for k in range(-c, c + 1):
                cell(s, cx + k * P.PITCH, y0, z0, north, k, t, b["number"])
            row_ends(s, cx, row_x, y0, z0, north)
        if t > 0:
            for north in (False, True):
                catwalk(s, cx, row_x, y0, z0, north, x0, x1)
    # Stairs: floor -> tier 2 at the entrance end, tier 2 -> 3 at the far end.
    for t in range(tiers - 1):
        at_spine = (t % 2 == 0)
        right = (spine_side == 1) == at_spine
        sx = (cx + row_x + 0.15) if right else (cx - row_x - 1.25)
        up_north = t % 2 == 1
        stair(s, sx, sx + 1.1, t * P.TIER, (t + 1) * P.TIER, zh0 + 1.4, zh1 - 1.4, up_north)


def wall_with_holes(s, mat, face, lo, hi, holes, shade, along_z=None, band=None, reveals=True):
    """One face of a wall slab `lo..hi` with rectangular holes
    (along0, along1, y0, y1); `face` a box face bit. The slab's other faces
    (reveals) are added around each hole."""
    x0, y0, z0 = lo
    x1, y1, z1 = hi
    az = face in (1, 2) if along_z is None else along_z
    a0, a1 = (z0, z1) if az else (x0, x1)
    hs = sorted(h for h in holes if h[1] > a0 and h[0] < a1)
    # Along the wall, split at every hole edge; in each strip, the wall is
    # what's left of [y0, y1] after the holes covering it (holes may stack,
    # a door under a window).
    edges = sorted({a0, a1} | {min(max(v, a0), a1) for h in hs for v in (h[0], h[1])})
    cuts = []
    for p0, p1 in zip(edges, edges[1:]):
        if p1 - p0 < 1e-6:
            continue
        mid = (p0 + p1) / 2
        gaps = sorted((h[2], h[3]) for h in hs if h[0] <= mid <= h[1])
        y = y0
        for gy0, gy1 in gaps:
            if gy0 > y:
                cuts.append((p0, p1, y, gy0))
            y = max(y, gy1)
        if y < y1:
            cuts.append((p0, p1, y, y1))
    for (p0, p1, ya, yb) in cuts:
        if p1 - p0 < 0.003 or yb - ya < 0.003:
            continue
        if az:
            l, h = (x0, ya, p0), (x1, yb, p1)
        else:
            l, h = (p0, ya, z0), (p1, yb, z1)
        if band and ya < y0 + band[1]:
            split = min(y0 + band[1], yb)
            s.box(band[0], l, (h[0], split, h[2]), face, shade)
            if yb > split:
                s.box(mat, (l[0], split, l[2]), h, face, shade)
        else:
            s.box(mat, l, h, face, shade, step=2.0)
    if not reveals:
        return
    # Reveals facing into each opening: sill, head and jambs.
    e = 0.001
    cls = s.cls
    for (h0, h1, hy0, hy1) in hs:
        # Doorways are seen from inside: shade them as interior.
        if hy0 <= max(y0, 0.0) + 0.3:
            s.cls = "int"
        if az:
            if hy0 > y0 + 0.01:
                s.box(mat, (x0, hy0 - e, h0), (x1, hy0, h1), 8, shade)
            s.box(mat, (x0, hy1, h0), (x1, hy1 + e, h1), 4, shade)
            s.box(mat, (x0, hy0, h0 - e), (x1, hy1, h0), 32, shade)
            s.box(mat, (x0, hy0, h1), (x1, hy1, h1 + e), 16, shade)
        else:
            if hy0 > y0 + 0.01:
                s.box(mat, (h0, hy0 - e, z0), (h1, hy0, z1), 8, shade)
            s.box(mat, (h0, hy1, z0), (h1, hy1 + e, z1), 4, shade)
            s.box(mat, (h0 - e, hy0, z0), (h0, hy1, z1), 2, shade)
            s.box(mat, (h1, hy0, z0), (h1 + e, hy1, z1), 1, shade)
        s.cls = cls


def cell(s, xc, y0, z0, north, k, tier, number):
    """One cell: floor, ceiling, walls, window, bunk, toilet; the front
    (pillars, lintel, bars) faces the hall."""
    hw = P.CELL_W / 2
    zf = (lambda z: z0 + P.HALL_D - z) if north else (lambda z: z0 + z)
    zlo, zhi = min(zf(-P.CELL_D), zf(0)), max(zf(-P.CELL_D), zf(0))
    sh = room_shade(y0, y0 + P.CELL_H, xc - hw, xc + hw, zlo, zhi)
    s.cls = "fine"
    s.box("cellfloor", (xc - hw, y0 - 0.2, zlo), (xc + hw, y0, zhi), 8, sh)
    s.box("ceiling", (xc - hw, y0 + P.CELL_H, zlo), (xc + hw, y0 + P.CELL_H + 0.3, zhi), 4, sh)
    s.box("plaster", (xc - hw - P.WALL, y0, zlo), (xc - hw, y0 + P.CELL_H, zhi), 2, sh)
    s.box("plaster", (xc + hw, y0, zlo), (xc + hw + P.WALL, y0 + P.CELL_H, zhi), 1, sh)
    back = zf(-P.CELL_D)
    face = 16 if north else 32
    wz = (back, back + 0.01) if not north else (back - 0.01, back)
    holes = [(xc - 0.35, xc + 0.35, y0 + 1.95, y0 + 2.55)]
    wall_with_holes(s, "plaster", face, (xc - hw, y0, min(wz)), (xc + hw, y0 + P.CELL_H, max(wz)), holes, sh, along_z=False)
    # Cell furniture: bunk against one side wall, toilet-sink at the back.
    h = hash01(k, tier, number, north)
    bx0 = xc - hw if (h < 0.5) else xc + hw - 0.8
    bzc = zf(-2.2)
    for yb in (y0 + 0.42, y0 + 1.55) if h > 0.25 else (y0 + 0.42,):
        s.box("steel", (bx0, yb, bzc - 0.95), (bx0 + 0.8, yb + 0.06, bzc + 0.95), 63)
        s.box("linen" if hash01(k, yb) > 0.3 else "orange", (bx0 + 0.04, yb + 0.06, bzc - 0.92), (bx0 + 0.76, yb + 0.18, bzc + 0.92), 63 & ~4)
    for pz in (bzc - 0.92, bzc + 0.92):
        px = bx0 + 0.76 if bx0 < xc else bx0 + 0.04
        s.box("steel", (px - 0.03, y0, pz - 0.03), (px + 0.03, y0 + 1.6, pz + 0.03), 63 & ~4)
    tx = xc + hw - 0.45 if bx0 < xc else xc - hw + 0.45
    tz = zf(-P.CELL_D + 0.3)
    s.box("stainless", (tx - 0.25, y0, tz - 0.3), (tx + 0.25, y0 + 0.45, tz + 0.3), 63 & ~4)
    s.box("stainless", (tx - 0.28, y0 + 0.75, tz - 0.25 if not north else tz - 0.05), (tx + 0.28, y0 + 1.0, tz + 0.05 if not north else tz + 0.25), 63)
    # Shelf with a few belongings.
    sx = xc + hw - 0.05 if bx0 < xc else xc - hw + 0.05
    s.box("steel", (sx - 0.25 if bx0 < xc else sx, y0 + 1.6, zf(-1.4) - 0.4), (sx if bx0 < xc else sx + 0.25, y0 + 1.63, zf(-1.4) + 0.4), 63)
    # Front: pillars and lintel, bars, door track.
    pz0, pz1 = min(zf(0), zf(0.12)), max(zf(0), zf(0.12))
    s.box("wall", (xc - hw - P.WALL, y0, pz0), (xc - hw, y0 + P.CELL_H + 0.3, pz1), 63 & ~(4 | 8))
    s.box("wall", (xc - hw, y0 + P.CELL_H, pz0), (xc + hw, y0 + P.CELL_H + 0.3, pz1), 4 | 16 | 32)
    fz = zf(0.03)
    n = 20
    for i in range(n + 1):
        bxp = xc - hw + P.CELL_W * i / n
        s.bar("bars", (bxp, y0, fz), (bxp, y0 + P.CELL_H, fz), 0.024)
    for yy in (y0 + 0.1, y0 + 1.15, y0 + 2.2):
        s.box("bars", (xc - hw, yy, fz - 0.03), (xc + hw, yy + 0.05, fz + 0.03), 63)
    s.box("steel", (xc - hw, y0 + 2.42, min(fz, zf(0.14))), (xc + hw, y0 + 2.52, max(fz, zf(0.14))), 63)


def row_ends(s, cx, row_x, y0, z0, north):
    zf = (lambda z: z0 + P.HALL_D - z) if north else (lambda z: z0 + z)
    zlo, zhi = min(zf(-P.CELL_D - P.WALL), zf(0.12)), max(zf(-P.CELL_D - P.WALL), zf(0.12))
    s.cls = "int"
    for sx in (-1, 1):
        ex = cx + sx * row_x
        a, b = (ex - 0.25, ex) if sx < 0 else (ex, ex + 0.25)
        s.box("wall", (a, y0, zlo), (b, y0 + P.TIER, zhi), 63 & ~(4 | 8), room_shade(y0, y0 + P.TIER, a - 1, b + 1, zlo, zhi))


def catwalk(s, cx, row_x, y, z0, north, x0, x1):
    za, zb = (z0 + P.HALL_D - 1.3, z0 + P.HALL_D) if north else (z0, z0 + 1.3)
    rz = za if north else zb
    s.cls = "int"
    s.box("grate", (cx - row_x, y - 0.12, za), (cx + row_x, y, zb), 63)
    s.box("steel", (cx - row_x, y - 0.34, rz - 0.06), (cx + row_x, y - 0.12, rz + 0.06), 63)
    s.cls = "fine"
    s.cyl("railing", (cx - row_x, y + 1.05, rz), (cx + row_x, y + 1.05, rz), 0.03, 6)
    s.cyl("railing", (cx - row_x, y + 0.55, rz), (cx + row_x, y + 0.55, rz), 0.018, 5)
    xx = cx - row_x
    while xx <= cx + row_x + 0.01:
        s.bar("railing", (xx, y, rz), (xx, y + 1.05, rz), 0.04)
        xx += 1.4
    # Walkway lamps.
    s.cls = "int"
    xx = cx - row_x + 1.4
    while xx < cx + row_x:
        s.box("lamp_warm", (xx - 0.15, y + P.TIER - 0.45, za + 0.3), (xx + 0.15, y + P.TIER - 0.4, zb - 0.3), 63)
        xx += 5.6


def stair(s, xa, xb, ya, yb, za, zb, up_north):
    """Straight steel flight between (z, ya) and (z, yb) along z."""
    s.cls = "int"
    n = int((yb - ya) / 0.2)
    rise = (yb - ya) / n
    run = (zb - za) / n
    for i in range(n):
        zz = za + i * run if up_north else zb - (i + 1) * run
        y = ya + (i + 1) * rise
        s.box("grate", (xa, y - 0.04, zz), (xb, y, zz + run), 63)
    s.cls = "fine"
    for xr in (xa, xb):
        lo = (xr, ya, za if up_north else zb)
        hi = (xr, yb, zb if up_north else za)
        s.cyl("steel", lo, hi, 0.07, 4)
        s.cyl("railing", add(lo, (0, 1.0, 0)), add(hi, (0, 1.0, 0)), 0.025, 6)
        s.bar("railing", lo, add(lo, (0, 1.0, 0)), 0.04)
        s.bar("railing", hi, add(hi, (0, 1.0, 0)), 0.04)


# --- main corridor ------------------------------------------------------------------


def spine(s):
    s.group = "spine"
    sp = P.SPINE
    x0, x1, h = sp["x0"], sp["x1"], sp["h"]
    za, zb = P.SPINE_RUST_END, sp["z1"]
    # Doors: cell houses on both sides, facilities.
    west, east = [], []
    for b in P.BLOCKS:
        if b["rust"]:
            continue
        d = (b["z0"] + 5.0 - P.SPINE_DOOR_W / 2, b["z0"] + 5.0 + P.SPINE_DOOR_W / 2, 0.0, 2.8)
        (west if b["side"] == "W" else east).append(d)
    for f in P.FACILITIES:
        if f["rust"]:
            continue
        for side, a, b2 in doors_of(f):
            if a < za:
                continue
            if f["x1"] <= x0 + 0.01 and side == 1:
                west.append((a, b2, 0.0, 2.8))
            if f["x0"] >= x1 - 0.01 and side == 0:
                east.append((a, b2, 0.0, 2.8))
    west.append((197.0, 199.2, 0.0, 2.8))  # north corridor
    # Clerestory windows where the corridor runs between courts.
    covered_w = [(b["zs"], b["zn"]) for b in P.BLOCKS if b["side"] == "W" and not b["rust"]] + [(178.0, 200.0)]
    covered_e = [(b["zs"], b["zn"]) for b in P.BLOCKS if b["side"] == "E" and not b["rust"]] + [(176.0, 200.0)]

    def clerestory(covered):
        out = []
        z = za + 1.0
        while z + 1.6 < zb:
            if not any(c0 - 0.5 < z + 1.6 and z < c1 + 0.5 for c0, c1 in covered):
                out.append((z, z + 1.6, 2.9, 3.7))
            z += 3.0
        return out

    # Interior per section between crash gates: the game culls each mesh by
    # its center, and the whole corridor is 170 m long.
    s.cls = "int"
    for i, (c0, c1) in enumerate(P.SPINE_SECTIONS):
        a, b = max(c0, za), min(c1, zb)
        if b - a < 0.5:
            continue
        s.group = f"spine{i}"
        inside = lambda ops: [o for o in ops if o[0] >= a - 0.01 and o[1] <= b + 0.01]
        room(s, (x0, 0.0, a), (x1, h, b), 0.02, walls=[inside(west + clerestory(covered_w)), inside(east + clerestory(covered_e)), None, None], band=("band", 1.2), trim="steel", roof=False)
    s.group = "spine"
    # Exterior shell (thicker) where nothing adjoins: roof, walls.
    s.cls = "ext"
    s.box("roof", (x0 - 0.2, h + 0.05, za), (x1 + 0.2, h + 0.35, zb), 8 | 1 | 2, ground_shade(h))
    for xx in (x0 - 0.2, x1 + 0.2 - 0.12):
        s.box("concrete", (xx, h + 0.35, za), (xx + 0.12, h + 0.8, zb), 63 & ~4)
    for side, xw, covered, wins in ((0, x0, covered_w, clerestory(covered_w)), (1, x1, covered_e, clerestory(covered_e))):
        z = za
        spans = []
        for c0, c1 in sorted(covered):
            if c0 > z:
                spans.append((z, c0))
            z = max(z, c1)
        if z < zb:
            spans.append((z, zb))
        for z0, z1 in spans:
            xa = xw - 0.2 if side == 0 else xw + 0.02
            holes = [w for w in wins if w[0] >= z0 - 0.01 and w[1] <= z1 + 0.01]
            wall_with_holes(s, "concrete", 1 if side == 0 else 2, (xa, P.GROUND - 0.1, z0), (xa + 0.18, h + 0.35, z1), holes, ground_shade(), along_z=True)
            s.cls = "mid"
            for (a, bb, ya, yb) in holes:
                window_unit(s, side, xw if side == 1 else xw, a, bb, ya, yb, depth=0.2)
            s.cls = "ext"
    # Crash gates between sections, lights, signs.
    s.cls = "fine"
    for (g0, _g1) in P.SPINE_SECTIONS[1:]:
        gz = g0
        s.group = f"spinegate{int(gz)}"
        s.box("steel", (x0, 0.0, gz - 0.08), (x0 + 0.15, 3.0, gz + 0.08), 63)
        s.box("steel", (x1 - 0.15, 0.0, gz - 0.08), (x1, 3.0, gz + 0.08), 63)
        s.box("steel", (x0, 2.85, gz - 0.08), (x1, 3.0, gz + 0.08), 63)
        s.box("steel", (x0, 3.0, gz - 0.05), (x1, h, gz + 0.05), 63)
        # Open by day: the barred leaf swung back against the west wall.
        for i in range(1, 16):
            bz = gz + 0.1 + 2.6 * i / 16
            s.bar("bars", (x0 + 0.2, 0.0, bz), (x0 + 0.2, 2.85, bz), 0.028)
        for yy in (0.15, 1.1, 2.0):
            s.box("bars", (x0 + 0.17, yy, gz + 0.1), (x0 + 0.23, yy + 0.06, gz + 2.7), 63)
        s.box("paint_yellow", (x0, 0.002, gz - 0.9), (x1, 0.006, gz - 0.8), 8)
        s.box("paint_yellow", (x0, 0.002, gz + 0.8), (x1, 0.006, gz + 0.9), 8)
    s.cls = "int"
    cx = (x0 + x1) / 2
    for i, (c0, c1) in enumerate(P.SPINE_SECTIONS):
        a, b = max(c0, za), min(c1, zb)
        if b - a < 0.5:
            continue
        s.group = f"spine{i}"
        z = a + 3.0
        while z < b:
            s.box("steel", (cx - 0.9, h - 0.4, z - 0.14), (cx + 0.9, h - 0.34, z + 0.14), 63)
            s.box("lamp", (cx - 0.85, h - 0.44, z - 0.1), (cx + 0.85, h - 0.4, z + 0.1), 63)
            z += 6.0
        # Painted lane down the middle.
        s.box("paint_yellow", (cx - 0.05, 0.002, a), (cx + 0.05, 0.006, b), 8)
    s.group = "spine"


# --- facilities --------------------------------------------------------------------


def doors_of(f):
    d = f["door"]
    return [] if not d else (d if isinstance(d, list) else [d])


def spine_sleeve(s, side, outer, a, b, top):
    """Line the gap between a building's outer wall plane `outer` (its door
    on `side`, 1 = east toward the spine) and the spine wall, so the sunlit
    facade doesn't show around a doorway seen from the corridor."""
    ga, gb = (outer, P.SPINE["x0"]) if side == 1 else (P.SPINE["x1"], outer)
    if gb <= ga + 0.005 or gb - ga > 1.0:
        return
    cls, s.cls = s.cls, "int"
    s.box("wall", (ga, 0.0, a - 0.001), (gb, top, a), 32)
    s.box("wall", (ga, 0.0, b), (gb, top, b + 0.001), 16)
    s.box("wall", (ga, top, a), (gb, top + 0.001, b), 4)
    s.box("floor", (ga, -0.1, a), (gb, 0.0, b), 8)
    s.cls = cls


def simple_building(s, f, inside="wall", floor="floor", band=("band", 1.2), windows=None, door_mat="steel", storeys=1):
    """A facility shell: walls with its door and a row of windows per
    storey, roof, plinth; inside the given finishes."""
    s.group = f["key"]
    x0, x1, z0, z1, h = f["x0"], f["x1"], f["z0"], f["z1"], f["h"]
    walls = [[], [], [], []]
    for side, a, b in doors_of(f):
        walls[side].append((a, b, 0.0, 2.8 if b - a < 3.4 else min(4.2, h - 0.4)))
    win_h = h / storeys
    if windows:
        for side in windows:
            a0, a1 = (z0, z1) if side < 2 else (x0, x1)
            for st in range(storeys):
                ya = st * win_h + 1.2
                for a in window_grid(a0 + 1.0, a1 - 1.0, 3.2, 1.4):
                    if any(o[0] - 0.4 < a + 1.4 and a < o[1] + 0.4 and o[2] < ya + 1.6 and o[3] > ya - 0.4 for o in walls[side]):
                        continue
                    walls[side].append((a, a + 1.4, ya, min(ya + 1.2, (st + 1) * win_h - 0.4)))
    s.cls = "int"
    room(s, (x0, 0.0, z0), (x1, h, z1), 0.3, floor=floor, inside=inside, walls=walls, band=band, foot=P.GROUND - 0.1)
    for side, a, b in doors_of(f):
        if side < 2:
            spine_sleeve(s, side, x1 + 0.3 if side == 1 else x0 - 0.3, a, b, 2.8 if b - a < 3.4 else min(4.2, h - 0.4))
    s.cls = "mid"
    for side in range(4):
        plane = {0: x0, 1: x1, 2: z0, 3: z1}[side]
        for (a, b, ya, yb) in walls[side]:
            if ya > 0.01:
                window_unit(s, side, plane, a, b, ya, yb)
            elif b - a < 3.4 and f["key"] != "gatehouse":
                door_leaf(s, side, plane, a, b, yb, door_mat, open_=f["key"] in WALK)
            if ya <= 0.01 and f["key"] in WALK:
                t = 0.35
                rect = {0: (plane - t, a, plane + t, b), 1: (plane - t, a, plane + t, b), 2: (a, plane - t, b, plane + t), 3: (a, plane - t, b, plane + t)}[side]
                s.doors.append((f["key"],) + rect)
    # Floor slabs between storeys.
    s.cls = "int"
    for st in range(1, storeys):
        y = st * win_h
        s.box("ceiling", (x0, y - 0.3, z0), (x1, y, z1), 4)
        s.box("floor", (x0, y - 0.3, z0), (x1, y, z1), 8)


def door_leaf(s, side, plane, a, b, top, mat="steel", open_=False):
    """A steel door in the opening `a..b`; `open_` slides it aside (along the
    wall, outside) so the doorway is clear."""
    out = {0: -1, 1: 1, 2: -1, 3: 1}[side]
    d = plane + out * 0.18

    def at(al, y, dd):
        return (dd, y, al) if side < 2 else (al, y, dd)

    if open_:
        w = b - a
        s.box(mat, at(b + 0.05, 0.0, d - 0.03), at(b + 0.05 + w, top, d + 0.03), 63)
        s.box("dark", at(b + 0.05 + w * 0.3, 1.5, d - 0.035), at(b + 0.05 + w * 0.45, 1.9, d + 0.035), 63)
        s.box("steel", at(a - 0.1, top, d - 0.06), at(b + w + 0.15, top + 0.12, d + 0.06), 63)
        return
    s.box(mat, at(a, 0.0, d - 0.03), at(b, top, d + 0.03), 63)
    s.box("dark", at(a + (b - a) * 0.3, 1.5, d - 0.035), at(a + (b - a) * 0.45, 1.9, d + 0.035), 63)
    s.box("steel", at(a - 0.1, top, d - 0.06), at(b + 0.1, top + 0.12, d + 0.06), 63)


def facilities(s):
    by = {f["key"]: f for f in P.FACILITIES}
    simple_building(s, by["food_store"], windows=[3], band=("band", 1.2))
    f = by["food_store"]
    s.cls = "mid"
    # Loading dock with roller shutters on the east side.
    s.box("concrete", (f["x1"], P.GROUND, f["z0"] + 2), (f["x1"] + 3.0, 1.1, f["z1"] - 2), 63 & ~4, ground_shade())
    for zz in (f["z0"] + 4, f["z0"] + 10):
        s.box("steel", (f["x1"] + 0.02, 1.1, zz), (f["x1"] + 0.1, 4.0, zz + 3.5), 63)
    # Bathhouse: tiled, shower heads along the walls, benches.
    b = by["bathhouse"]
    simple_building(s, b, inside="tile", floor="tile", band=("tile", 2.1), windows=[3])
    s.cls = "fine"
    for i in range(7):
        zz = b["z0"] + 1.2 + i * 1.4
        for xx, dx in ((b["x0"] + 0.05, 0.25), (b["x1"] - 0.05, -0.25)):
            if xx > b["x1"] - 1 and abs(zz - 25.5) < 2:
                continue
            s.cyl("stainless", (xx, 2.1, zz), (xx + dx, 2.1, zz), 0.02, 6)
            s.cyl("stainless", (xx + dx, 2.1, zz), (xx + dx, 2.0, zz), 0.05, 8)
            s.box("stainless", (xx, 1.1, zz - 0.06), (xx + dx * 0.3, 1.25, zz + 0.06), 63)
    s.box("concrete", ((b["x0"] + b["x1"]) / 2 - 0.4, 0.0, b["z0"] + 2), ((b["x0"] + b["x1"]) / 2 + 0.4, 0.45, b["z1"] - 2), 63 & ~4)
    # Infirmary: beds with curtains, nurse counter.
    inf = by["infirmary"]
    simple_building(s, inf, windows=[2, 3], band=("green", 1.2))
    s.cls = "fine"
    for i in range(8):
        xx = inf["x0"] + 2.0 + i * 2.6
        for zz, d in ((inf["z0"] + 0.4, 1), (inf["z1"] - 0.4, -1)):
            z2 = zz + d * 2.0
            s.box("steel", (xx - 0.45, 0.5, min(zz, z2)), (xx + 0.45, 0.58, max(zz, z2)), 63)
            s.box("linen", (xx - 0.42, 0.58, min(zz, z2)), (xx + 0.42, 0.7, max(zz, z2)), 63 & ~4)
            for px in (xx - 0.42, xx + 0.42):
                s.box("steel", (px - 0.02, 0.0, min(zz, z2)), (px + 0.02, 0.5, min(zz, z2) + 0.04), 63)
            s.box("curtain", (xx + 1.2, 0.3, min(zz, z2)), (xx + 1.22, 2.2, max(zz, z2)), 63)
    s.box("steel", (inf["x1"] - 5, 0.0, 186.0), (inf["x1"] - 4.4, 1.05, 190.5), 63 & ~4)
    # Segregation (security housing): a corridor between two rows of solid
    # steel doors, and the officers' control booth.
    seg = by["segregation"]
    simple_building(s, seg, inside="wall", band=("band", 1.2), windows=[2])
    s.cls = "fine"
    cz = (seg["z0"] + seg["z1"]) / 2
    cells = int((seg["x1"] - seg["x0"] - 2.0) // 2.9)
    for i in range(cells):
        xx = seg["x0"] + 1.0 + i * 2.9
        for zz in (cz - 1.6, cz + 1.6):
            s.box("plaster", (xx, 0.0, min(zz, zz + (-1 if zz < cz else 1) * 0.2)), (xx + 0.2, 3.2, max(zz, zz + (-1 if zz < cz else 1) * 0.2)), 63)
            s.box("steel", (xx + 0.8, 0.0, zz - 0.04), (xx + 1.8, 2.1, zz + 0.04), 63)
            s.box("dark", (xx + 1.15, 1.05, zz - 0.05), (xx + 1.45, 1.15, zz + 0.05), 63)
            s.box("glass", (xx + 1.22, 1.5, zz - 0.05), (xx + 1.38, 1.85, zz + 0.05), 63)
        if i < cells - 1:
            for zz0, zz1 in ((seg["z0"], cz - 1.6), (cz + 1.6, seg["z1"])):
                s.box("plaster", (xx + 0.2, 0.0, zz0), (xx + 2.9, 3.2, zz1), 4 | 8 | 1 | 2) if False else None
    for zz0, zz1 in ((seg["z0"], cz - 1.6), (cz + 1.6, seg["z1"])):
        s.box("plaster", (seg["x0"], 3.2, zz0), (seg["x1"], 3.3, zz1), 63)
        s.box("plaster", (seg["x0"], 0.0, zz0 if zz0 > cz else zz1 - 0.2), (seg["x1"], 3.2, zz0 + 0.2 if zz0 > cz else zz1), 63)
    s.box("glass", (seg["x1"] - 6, 0.9, cz - 1.4), (seg["x1"] - 3, 2.6, cz - 1.38), 63)
    # North corridor (segregation and infirmary to the spine).
    nc = by["north_corridor"]
    s.group = "north_corridor"
    s.cls = "int"
    south = [(a, b2, 0.0, 2.8) for f in P.FACILITIES for side, a, b2 in doors_of(f) if side == 3 and abs(f["z1"] - 196.0) < 0.01]
    room(s, (nc["x0"], 0.0, nc["z0"]), (nc["x1"], nc["h"], nc["z1"]), 0.2, walls=[[], [(197.0, 199.2, 0.0, 2.8)], south, []], band=("band", 1.2), foot=P.GROUND - 0.1)
    s.cls = "int"
    for xx in range(-46, 14, 6):
        s.box("lamp", (xx - 0.8, nc["h"] - 0.05, 197.95), (xx + 0.8, nc["h"], 198.25), 63)
    s.box("paint_yellow", (nc["x0"], 0.002, 198.05), (nc["x1"], 0.006, 198.15), 8)
    programs(s, by)
    # Industries: tall shed, sawtooth roof lights, machine rows.
    ind = by["industries"]
    simple_building(s, ind, inside="concrete", floor="floor", band=("yellow", 1.0), windows=[2, 3, 1])
    s.cls = "ext"
    xx = ind["x0"]
    while xx < ind["x1"] - 0.1:
        s.box("roof", (xx, ind["h"] + 0.3, ind["z0"] - 0.3), (xx + 6.0, ind["h"] + 0.4, ind["z1"] + 0.3), 63)
        s.box("glass", (xx + 5.8, ind["h"] + 0.4, ind["z0"]), (xx + 6.0, ind["h"] + 2.2, ind["z1"]), 63)
        s.quad("roof", (xx, ind["h"] + 0.4, ind["z1"]), (0, 0, ind["z0"] - ind["z1"]), (5.8, 1.8, 0))
        s.quad("roof", (xx, ind["h"] + 0.4, ind["z0"]), (0, 1.8, 0) if False else (5.8, 1.8, 0), (0, 0, ind["z1"] - ind["z0"])) if False else None
        xx += 6.0
    s.cls = "fine"
    for r in range(3):
        zz = ind["z0"] + 4 + r * 7
        for i in range(10):
            mx = ind["x0"] + 4 + i * 6.6
            s.box("green", (mx, 0.0, zz), (mx + 2.4, 1.1, zz + 1.4), 63 & ~4)
            s.box("steel", (mx + 0.3, 1.1, zz + 0.2), (mx + 1.2, 1.7, zz + 1.2), 63)
            s.box("wood", (mx + 3.0, 0.85, zz), (mx + 5.2, 0.92, zz + 1.4), 63)
            for (lx, lz) in ((mx + 3.05, zz + 0.05), (mx + 5.1, zz + 0.05), (mx + 3.05, zz + 1.3), (mx + 5.1, zz + 1.3)):
                s.box("steel", (lx, 0.0, lz), (lx + 0.05, 0.85, lz + 0.05), 63 & ~4)
        s.box("paint_yellow", (ind["x0"] + 1, 0.002, zz - 1.1), (ind["x1"] - 1, 0.006, zz - 1.0), 8)
    s.cls = "int"
    for zz in (ind["z0"] + 1.0, ind["z1"] - 1.0):
        s.box("yellow", (ind["x0"], ind["h"] - 1.2, zz - 0.2), (ind["x1"], ind["h"] - 0.9, zz + 0.2), 63)
    xx = ind["x0"] + 3
    while xx < ind["x1"]:
        for zz in (ind["z0"] + 6, ind["z0"] + 12, ind["z0"] + 18):
            s.box("lamp", (xx - 0.8, ind["h"] - 1.6, zz - 0.1), (xx + 0.8, ind["h"] - 1.55, zz + 0.1), 63)
        xx += 6.0
    # Control center and gatehouse at the front.
    ctl = by["control"]
    simple_building(s, ctl, windows=[2], band=("band", 1.2))
    s.cls = "fine"
    cx = (ctl["x0"] + ctl["x1"]) / 2
    s.box("concrete", (cx - 4, 0.0, 207), (cx + 4, 1.0, 212), 63 & ~4)
    s.box("glass", (cx - 4, 1.0, 206.98), (cx + 4, 3.2, 207.02), 63)
    s.box("glass", (cx - 4.02, 1.0, 207), (cx - 3.98, 3.2, 212), 63)
    s.box("glass", (cx + 3.98, 1.0, 207), (cx + 4.02, 3.2, 212), 63)
    s.box("dark", (cx - 3.6, 1.0, 208.5), (cx + 3.6, 1.8, 209.0), 63)
    gh = by["gatehouse"]
    simple_building(s, gh, windows=[0, 1, 3], band=("band", 1.2), storeys=2)
    s.cls = "ext"
    # Sally port passage through the gatehouse: two barred gates.
    cxp = (gh["x0"] + gh["x1"]) / 2
    for gz in (217.0, 230.0):
        s.cls = "fine"
        for i in range(25):
            bx = cxp - 1.8 + 3.6 * i / 24
            s.bar("bars", (bx, 0.0, gz), (bx, 2.9, gz), 0.03)
        s.box("steel", (cxp - 1.9, 2.9, gz - 0.06), (cxp + 1.9, 3.05, gz + 0.06), 63)
    s.cls = "ext"
    for xt in (gh["x0"] + 1.0, gh["x1"] - 5.0):
        s.box("concrete", (xt, gh["h"], 223.0), (xt + 4.0, gh["h"] + 3.2, 227.0), 63 & ~4)
        s.box("glass", (xt - 0.02, gh["h"] + 1.2, 223.0), (xt + 4.02, gh["h"] + 2.6, 227.0), 63)
        s.box("roof", (xt - 0.5, gh["h"] + 3.2, 222.5), (xt + 4.5, gh["h"] + 3.5, 227.5), 63)
    # Administration (outside the wall): three storeys, entrance canopy,
    # flagpoles.
    ad = by["admin"]
    simple_building(s, ad, inside="wall", band=("band", 1.0), windows=[0, 1, 2, 3], storeys=3, door_mat="glass")
    s.cls = "ext"
    s.box("concrete", (ad["x0"] - 0.35, 0.0, ad["z0"] - 0.35), (ad["x1"] + 0.35, 0.5, ad["z1"] + 0.35), 1 | 2 | 16 | 32, ground_shade())
    for st in (1, 2):
        y = st * ad["h"] / 3
        s.box("brick", (ad["x0"] - 0.35, y - 0.4, ad["z0"] - 0.38), (ad["x1"] + 0.35, y, ad["z1"] + 0.38), 1 | 2 | 16 | 32 | 4)
    s.cls = "mid"
    s.box("concrete", (12.0, 3.6, ad["z1"]), (26.0, 3.9, ad["z1"] + 4.0), 63)
    for px in (12.3, 25.7):
        s.box("concrete", (px - 0.2, 0.0, ad["z1"] + 3.5), (px + 0.2, 3.6, ad["z1"] + 3.9), 63 & ~4)
    for i, fx in enumerate((14.0, 19.0, 24.0)):
        s.cyl("stainless", (fx, 0.0, ad["z1"] + 9.0), (fx, 11.0 - abs(i - 1) * 1.5, ad["z1"] + 9.0), 0.06, 8)


def chair(s, x, z, face):
    """A plain chair whose seat faces `face` (+1 north, -1 south)."""
    s.box("wood", (x - 0.22, 0.44, z - 0.22), (x + 0.22, 0.48, z + 0.22), 63)
    for lx, lz in ((x - 0.19, z - 0.19), (x + 0.16, z - 0.19), (x - 0.19, z + 0.16), (x + 0.16, z + 0.16)):
        s.box("steel", (lx, 0.0, lz), (lx + 0.03, 0.44, lz + 0.03), 63 & ~4)
    bz = z - face * 0.22
    s.box("wood", (x - 0.22, 0.48, min(bz, bz - face * 0.04)), (x + 0.22, 0.95, max(bz, bz - face * 0.04)), 63)


def table(s, x0, z0, x1, z1, top="wood", h=0.76):
    s.box(top, (x0, h - 0.05, z0), (x1, h, z1), 63)
    for lx, lz in ((x0 + 0.05, z0 + 0.05), (x1 - 0.1, z0 + 0.05), (x0 + 0.05, z1 - 0.1), (x1 - 0.1, z1 - 0.1)):
        s.box("steel", (lx, 0.0, lz), (lx + 0.05, h - 0.05, lz + 0.05), 63 & ~4)


def shelf(s, x0, z0, x1, z1, h=2.1, seed=0):
    """A bookcase: a wooden carcass with rows of books (spines in a few
    colors) on four shelves."""
    s.box("wood", (x0, 0.0, z0), (x1, h, z1), 63 & ~4)
    along_x = x1 - x0 > z1 - z0
    n = 4
    for k in range(n):
        y = 0.12 + k * (h - 0.2) / n
        a0, a1 = (x0, x1) if along_x else (z0, z1)
        a = a0 + 0.05
        i = 0
        while a < a1 - 0.08:
            w = 0.03 + 0.04 * hash01(seed, k, i)
            hb = 0.2 + 0.12 * hash01(seed, i, k, 3)
            mat = ("orange", "green", "curtain", "dark", "linen", "paint_white")[int(hash01(seed, k, i, 7) * 6) % 6]
            if along_x:
                zf = z1 + 0.002 if z1 - z0 < 0.5 else z0
                s.box(mat, (a, y, z0 - 0.003), (a + w, y + hb, z1 + 0.003), 1 | 2 | 8 | 16 | 32)
            else:
                s.box(mat, (x0 - 0.003, y, a), (x1 + 0.003, y + hb, a + w), 1 | 2 | 8 | 16 | 32)
            a += w + 0.004
            i += 1


def programs(s, by):
    """The chapel, the library and the visiting room: shells from the plan,
    their furniture here."""
    # Chapel: pews in two banks facing south, an altar on a step, a cross.
    c = by["chapel"]
    simple_building(s, c, inside="plaster", floor="floor", band=("wood", 1.0), windows=[0, 1])
    s.cls = "fine"
    cx = (c["x0"] + c["x1"]) / 2
    s.box("wood", (c["x0"] + 1.0, 0.0, c["z0"] + 0.3), (c["x1"] - 1.0, 0.25, c["z0"] + 3.0), 63 & ~4)
    s.box("linen", (cx - 1.0, 0.25, c["z0"] + 1.0), (cx + 1.0, 1.15, c["z0"] + 1.8), 63 & ~4)
    s.box("wood", (cx - 0.06, 1.6, c["z0"] + 0.32), (cx + 0.06, 3.6, c["z0"] + 0.42), 63)
    s.box("wood", (cx - 0.6, 3.0, c["z0"] + 0.32), (cx + 0.6, 3.12, c["z0"] + 0.42), 63)
    s.box("wood", (cx + 1.8, 0.25, c["z0"] + 2.2), (cx + 2.3, 1.35, c["z0"] + 2.6), 63 & ~4)
    z = c["z0"] + 4.5
    while z < c["z1"] - 2.5:
        for a, b in ((c["x0"] + 0.6, cx - 0.7), (cx + 0.7, c["x1"] - 0.6)):
            s.box("wood", (a, 0.42, z), (b, 0.47, z + 0.45), 63)
            s.box("wood", (a, 0.47, z + 0.4), (b, 0.95, z + 0.47), 63)
            for xx in (a, b - 0.06):
                s.box("wood", (xx, 0.0, z), (xx + 0.06, 0.95, z + 0.47), 63 & ~4)
        z += 1.15
    s.box("curtain", (c["x0"] + 0.5, 0.002, c["z0"] + 3.2), (c["x1"] - 0.5, 0.006, c["z1"] - 1.5), 8) if False else None
    s.box("orange", (cx - 0.6, 0.003, c["z0"] + 3.2), (cx + 0.6, 0.007, c["z1"] - 1.2), 8)
    for zz in (c["z0"] + 5.0, c["z0"] + 10.0, c["z0"] + 15.0):
        s.box("lamp_warm", (cx - 0.3, c["h"] - 0.9, zz - 0.3), (cx + 0.3, c["h"] - 0.7, zz + 0.3), 63)
        s.cyl("steel", (cx, c["h"] - 0.7, zz), (cx, c["h"], zz), 0.01, 4)

    # Library: bookcases along the walls and in rows, reading tables, the
    # clerk's desk by the door, the law shelf.
    lb = by["library"]
    simple_building(s, lb, inside="wall", floor="floor", band=("green", 1.0), windows=[0])
    s.cls = "fine"
    shelf(s, lb["x0"] + 0.02, lb["z0"] + 0.5, lb["x0"] + 0.4, lb["z1"] - 1.0, seed=1)
    shelf(s, lb["x1"] - 0.4, lb["z0"] + 0.5, lb["x1"] - 0.02, lb["z1"] - 4.0, seed=2)
    for i, zz in enumerate((lb["z0"] + 2.0, lb["z0"] + 4.6, lb["z0"] + 7.2)):
        shelf(s, lb["x0"] + 1.6, zz, lb["x1"] - 1.6, zz + 0.4, h=1.8, seed=10 + i)
    for zz in (lb["z0"] + 10.5, lb["z0"] + 13.5):
        table(s, lb["x0"] + 1.8, zz, lb["x1"] - 1.8, zz + 1.0)
        for xx in (lb["x0"] + 2.5, (lb["x0"] + lb["x1"]) / 2, lb["x1"] - 2.5):
            chair(s, xx, zz - 0.45, 1)
            chair(s, xx, zz + 1.45, -1)
    s.box("wood", (lb["x1"] - 3.2, 0.0, lb["z1"] - 2.6), (lb["x1"] - 1.0, 1.05, lb["z1"] - 1.9), 63 & ~4)
    s.box("dark", (lb["x1"] - 2.6, 1.05, lb["z1"] - 2.5), (lb["x1"] - 2.1, 1.4, lb["z1"] - 2.2), 63)
    for zz in (lb["z0"] + 5.0, lb["z0"] + 12.0):
        s.box("lamp", ((lb["x0"] + lb["x1"]) / 2 - 1.2, lb["h"] - 0.06, zz - 0.15), ((lb["x0"] + lb["x1"]) / 2 + 1.2, lb["h"], zz + 0.15), 63)

    # Visiting room: a counter down the middle with glass between the
    # booths; inmates sit on the west side, visitors on the east.
    v = by["visitation"]
    simple_building(s, v, inside="wall", floor="floor", band=("band", 1.2), windows=[2, 3])
    s.cls = "fine"
    mx = (v["x0"] + v["x1"]) / 2 + 1.0
    s.box("concrete", (mx - 0.35, 0.0, v["z0"] + 0.8), (mx + 0.35, 0.9, v["z1"] - 0.8), 63 & ~4)
    s.box("stainless", (mx - 0.45, 0.9, v["z0"] + 0.8), (mx + 0.45, 0.94, v["z1"] - 0.8), 63)
    s.box("glass", (mx - 0.02, 0.94, v["z0"] + 0.8), (mx + 0.02, 2.6, v["z1"] - 0.8), 63)
    n = 6
    span = (v["z1"] - v["z0"] - 1.6) / n
    for i in range(n + 1):
        zz = v["z0"] + 0.8 + i * span
        s.box("plaster", (mx - 0.9, 0.0, zz - 0.04), (mx + 0.9, 2.0, zz + 0.04), 63)
    for i in range(n):
        zz = v["z0"] + 0.8 + (i + 0.5) * span
        for xx, d in ((mx - 0.8, -1), (mx + 0.8, 1)):
            s.cyl("steel", (xx, 0.0, zz), (xx, 0.45, zz), 0.04, 6)
            s.box("orange" if d < 0 else "curtain", (xx - 0.2, 0.45, zz - 0.2), (xx + 0.2, 0.5, zz + 0.2), 63)
            s.box("dark", (mx + d * 0.42, 1.2, zz + 0.3), (mx + d * 0.47, 1.45, zz + 0.38), 63)
    # Visitors' side is shut off: a wall with a locked door.
    s.box("plaster", (mx + 0.9, 0.0, v["z0"]), (mx + 0.95, v["h"], v["z1"]), 63) if False else None
    for zz in (v["z0"] + 2.5, v["z0"] + 5.4, v["z0"] + 8.3):
        s.box("lamp", (mx - 3.0, v["h"] - 0.06, zz - 0.15), (mx - 1.0, v["h"], zz + 0.15), 63)
        s.box("lamp", (mx + 1.0, v["h"] - 0.06, zz - 0.15), (mx + 3.0, v["h"], zz + 0.15), 63)


# --- courts, perimeter, ground -----------------------------------------------------


def fence(s, pts, h=3.6, gy=P.GROUND, mesh=0.25, wire=False):
    """Chain-link style fence: posts every 3 m, rails, a vertical wire
    mesh and razor coil on top."""
    for a, b in zip(pts, pts[1:]):
        L = length(sub(b, a))
        d = norm(sub(b, a))
        n = max(1, int(L / 3.0))
        for i in range(n + 1):
            p = add(a, mul(d, L * i / n))
            s.cyl("steel", (p[0], gy, p[2]), (p[0], gy + h + 0.4, p[2]), 0.045, 6)
        for y in (gy + 0.05, gy + h / 2, gy + h):
            s.cyl("steel", (a[0], y, a[2]), (b[0], y, b[2]), 0.025, 5)
        # Vertical wires: a strip facing both ways across the fence.
        m = int(L / mesh)
        side = norm(cross(d, (0, 1, 0)))
        for i in range(m):
            p = add(a, mul(d, L * (i + 0.5) / m))
            lo = add((p[0], gy + 0.05, p[2]), mul(d, -0.004))
            hi = add((p[0], gy + h, p[2]), mul(d, 0.004))
            ex = sub(hi, lo)
            up = (0.0, ex[1], 0.0)
            along = (ex[0], 0.0, ex[2])
            s.quad("stainless", lo, along, up)
            s.quad("stainless", add(lo, along), mul(along, -1), up)
        if wire:
            loops = int(L / 0.7)
            pts = []
            for i in range(loops * 4 + 1):
                tt = i / 4
                ang = tt * math.tau
                p = add(a, mul(d, L * tt / loops))
                q = (p[0], gy + h + 0.35 + 0.28 * math.cos(ang), p[2])
                pts.append(add(q, mul(side, 0.28 * math.sin(ang))))
            s.tube_path("stainless", pts, 0.008, 3)


def courts(s):
    for i, c in enumerate(P.COURTS):
        s.group = f"court{i}"
        s.cls = "mid"
        x0, x1, z0, z1 = c["x0"], c["x1"], c["z0"], c["z1"]
        s.box("asphalt", (x0, P.GROUND - 0.05, z0), (x1, P.GROUND + 0.01, z1), 8)
        fence(s, [(x0, 0, z0), (x1, 0, z0), (x1, 0, z1), (x0, 0, z1), (x0, 0, z0)], wire=True)
        gy = P.GROUND + 0.012
        # Handball wall, a half court, pull-up bars and benches.
        mx = (x0 + x1) / 2
        s.box("concrete", (mx - 6, P.GROUND, z1 - 1.4), (mx + 6, P.GROUND + 4.8, z1 - 1.0), 63 & ~4, ground_shade())
        s.box("paint_white", (mx - 6, gy, z1 - 9.0), (mx + 6, gy + 0.003, z1 - 8.9), 8)
        for xx in (mx - 6, mx + 6):
            s.box("paint_white", (xx - 0.05, gy, z1 - 9.0), (xx + 0.05, gy + 0.003, z1 - 1.4), 8)
        hx = x0 + 6.0 if x1 - x0 > 30 else x0 + 3.0
        s.cyl("steel", (hx, P.GROUND, z0 + 3.0), (hx, P.GROUND + 3.3, z0 + 3.0), 0.08, 10)
        s.box("paint_white", (hx - 0.9, P.GROUND + 2.8, z0 + 3.2), (hx + 0.9, P.GROUND + 3.85, z0 + 3.25), 63)
        for bx in (x1 - 8.0, x1 - 6.0, x1 - 4.0):
            s.cyl("steel", (bx, P.GROUND, z0 + 2.0), (bx, P.GROUND + 2.35, z0 + 2.0), 0.045, 8)
        s.cyl("steel", (x1 - 8.0, P.GROUND + 2.3, z0 + 2.0), (x1 - 4.0, P.GROUND + 2.3, z0 + 2.0), 0.02, 6)
        for k in range(3):
            bz = z0 + 6 + k * 3.0
            if bz > z1 - 10:
                break
            s.box("concrete", (x1 - 3.0, P.GROUND, bz), (x1 - 2.6, P.GROUND + 0.4, bz + 1.8), 63 & ~4)
            s.box("green", (x1 - 3.1, P.GROUND + 0.4, bz - 0.1), (x1 - 2.5, P.GROUND + 0.46, bz + 1.9), 63)


def fields(s):
    s.group = "fields"
    s.cls = "mid"
    for f in P.FIELDS:
        x0, x1, z0, z1 = f["x0"], f["x1"], f["z0"], f["z1"]
        if f["kind"] == "track":
            s.box("dirt", (x0, P.GROUND - 0.04, z0), (x1, P.GROUND + 0.004, z1), 8)
            s.box("grass", (x0 + 6, P.GROUND - 0.04, z0 + 6), (x1 - 6, P.GROUND + 0.008, z1 - 6), 8)
            for xx in (x0 + 12, x1 - 12):
                for d in (-3.6, 3.6):
                    zc = (z0 + z1) / 2
                    s.cyl("paint_white", (xx, P.GROUND, zc + d), (xx, P.GROUND + 2.4, zc + d), 0.06, 8)
                s.cyl("paint_white", (xx, P.GROUND + 2.4, (z0 + z1) / 2 - 3.6), (xx, P.GROUND + 2.4, (z0 + z1) / 2 + 3.6), 0.06, 8)
        else:
            s.box("asphalt", (x0, P.GROUND - 0.04, z0), (x1, P.GROUND + 0.006, z1), 8)
            for k in range(3):
                bx = x0 + 3 + k * 10
                s.box("concrete", (bx, P.GROUND, z1 - 3), (bx + 6, P.GROUND + 4.8, z1 - 2.6), 63 & ~4, ground_shade())
                s.box("paint_white", (bx, P.GROUND + 0.007, z1 - 11), (bx + 6, P.GROUND + 0.01, z1 - 10.9), 8)
        fence(s, [(x0, 0, z0), (x1, 0, z0), (x1, 0, z1), (x0, 0, z1), (x0, 0, z0)], h=3.0, wire=False)


def perimeter(s):
    s.group = "perimeter"
    p = P.PERIMETER
    x0, x1, z0, z1, h, t = p["x0"], p["x1"], p["z0"], p["z1"], p["h"], p["t"]
    gs = ground_shade()
    gate = P.VEHICLE_GATE
    gh = next(f for f in P.FACILITIES if f["key"] == "gatehouse")
    segs = [
        ((x0, z0), (x1, z0)),
        ((x1, z0), (x1, gate[0])), ((x1, gate[1]), (x1, z1)),
        ((x0, z1), (gh["x0"], z1)), ((gh["x1"], z1), (x1, z1)),
        ((x0, z0), (x0, z1)),
    ]
    s.cls = "ext"
    for (a, b) in segs:
        lo = (min(a[0], b[0]) - t / 2, P.GROUND - 0.2, min(a[1], b[1]) - t / 2)
        hi = (max(a[0], b[0]) + t / 2, h, max(a[1], b[1]) + t / 2)
        s.box("concrete", lo, hi, 63 & ~4, gs, step=2.5)
        s.box("concrete", (lo[0] - 0.1, h, lo[2] - 0.1), (hi[0] + 0.1, h + 0.2, hi[2] + 0.1), 63)
        # Bars and rails on top (as the game's yard wall).
        s.cls = "mid"
        horiz = abs(a[1] - b[1]) < 1e-6
        L = abs(b[0] - a[0]) if horiz else abs(b[1] - a[1])
        n = int(L / 1.0)
        for i in range(n + 1):
            u = min(a[0], b[0]) + i * L / n if horiz else min(a[1], b[1]) + i * L / n
            q = (u, h + 0.2, a[1]) if horiz else (a[0], h + 0.2, u)
            s.cyl("bars", q, (q[0], h + 1.0, q[2]), 0.03, 4)
        for y in (h + 0.7, h + 0.95):
            s.cyl("bars", (a[0], y, a[1]), (b[0], y, b[1]), 0.08, 6)
        s.cls = "ext"
    # Vehicle sally port: two gates and a cage outside.
    s.cls = "mid"
    for gx in (x1, x1 + 14.0):
        for i in range(41):
            zz = gate[0] + (gate[1] - gate[0]) * i / 40
            s.bar("bars", (gx, P.GROUND, zz), (gx, P.GROUND + 4.5, zz), 0.04)
        s.box("steel", (gx - 0.1, P.GROUND + 4.5, gate[0]), (gx + 0.1, P.GROUND + 4.8, gate[1]), 63)
    fence(s, [(x1, 0, gate[0] - 0.4), (x1 + 14, 0, gate[0] - 0.4)], h=4.5, wire=True)
    fence(s, [(x1, 0, gate[1] + 0.4), (x1 + 14, 0, gate[1] + 0.4)], h=4.5, wire=True)
    s.box("concrete", (x1 + 2, P.GROUND + 0.01, gate[0] - 3), (x1 + 4, P.GROUND + 5.5, gate[0] - 0.8), 63 & ~4, gs)
    s.box("glass", (x1 + 2.0, P.GROUND + 3.0, gate[0] - 0.79), (x1 + 4.0, P.GROUND + 4.6, gate[0] - 0.78), 63)
    # Towers.
    for (tx, tz) in P.TOWERS:
        tower(s, tx, tz)


def tower(s, tx, tz):
    s.cls = "ext"
    gs = ground_shade()
    shaft, cab_h, top = 1.6, 2.5, 9.5
    s.box("concrete", (tx - shaft, P.GROUND - 0.2, tz - shaft), (tx + shaft, top, tz + shaft), 63 & ~4, gs)
    c = 2.4
    s.box("concrete", (tx - c - 0.6, top, tz - c - 0.6), (tx + c + 0.6, top + 0.25, tz + c + 0.6), 63)
    s.box("concrete", (tx - c, top + 0.25, tz - c), (tx + c, top + 1.1, tz + c), 63 & ~4)
    s.box("glass", (tx - c + 0.05, top + 1.1, tz - c + 0.05), (tx + c - 0.05, top + 1.1 + cab_h - 0.3, tz + c - 0.05), 63)
    for (px, pz) in ((-1, -1), (1, -1), (-1, 1), (1, 1)):
        s.box("steel", (tx + px * c - 0.08, top + 1.1, tz + pz * c - 0.08), (tx + px * c + 0.08, top + 1.1 + cab_h, tz + pz * c + 0.08), 63)
    s.box("roof", (tx - c - 0.9, top + 1.1 + cab_h, tz - c - 0.9), (tx + c + 0.9, top + 1.45 + cab_h, tz + c + 0.9), 63)
    s.cls = "mid"
    # Catwalk rail around the cab, a searchlight on the roof.
    r = c + 0.5
    for (a, b) in (((-r, -r), (r, -r)), ((r, -r), (r, r)), ((r, r), (-r, r)), ((-r, r), (-r, -r))):
        s.cyl("steel", (tx + a[0], top + 1.25, tz + a[1]), (tx + b[0], top + 1.25, tz + b[1]), 0.03, 5)
    for (px, pz) in ((-r, -r), (r, -r), (-r, r), (r, r)):
        s.cyl("steel", (tx + px, top + 0.25, tz + pz), (tx + px, top + 1.25, tz + pz), 0.03, 5)
    sy = top + 1.45 + cab_h
    s.cyl("steel", (tx, sy, tz), (tx, sy + 0.6, tz), 0.06, 6)
    s.box("steel", (tx - 0.35, sy + 0.6, tz - 0.35), (tx + 0.35, sy + 1.1, tz + 0.35), 63)
    s.box("lamp_warm", (tx - 0.3, sy + 0.65, tz + 0.35), (tx + 0.3, sy + 1.05, tz + 0.36), 63)
    # Door at the foot.
    s.box("steel", (tx - 0.5, P.GROUND, tz - shaft - 0.04), (tx + 0.5, P.GROUND + 2.2, tz - shaft), 63)


def rects_minus(outer, holes):
    """Split rectangle `outer` (x0, z0, x1, z1) minus `holes` into
    non-overlapping rectangles (grid sweep, merged along x)."""
    ox0, oz0, ox1, oz1 = outer
    xs = sorted({ox0, ox1} | {min(max(v, ox0), ox1) for h in holes for v in (h[0], h[2])})
    zs = sorted({oz0, oz1} | {min(max(v, oz0), oz1) for h in holes for v in (h[1], h[3])})
    out = []
    for j in range(len(zs) - 1):
        za, zb = zs[j], zs[j + 1]
        if zb - za < 1e-6:
            continue
        run = None
        for i in range(len(xs) - 1):
            xa, xb = xs[i], xs[i + 1]
            if xb - xa < 1e-6:
                continue
            mx, mz = (xa + xb) / 2, (za + zb) / 2
            hole = any(h[0] <= mx <= h[2] and h[1] <= mz <= h[3] for h in holes)
            if not hole:
                run = (run[0], xb) if run else (xa, xb)
            elif run:
                out.append((run[0], za, run[1], zb))
                run = None
        if run:
            out.append((run[0], za, run[1], zb))
    return out


def ground(s):
    s.group = "ground"
    s.cls = "ext"
    p = P.PERIMETER
    gy = P.GROUND
    # Footprints the ground leaves alone: buildings (they have floors) and
    # whatever the game builds itself (Block 09's slab, its yard, aprons).
    holes = []
    for b in P.BLOCKS:
        holes.append((b["x0"] - 0.3, b["zs"], b["x1"] + 0.3, b["zn"]))
    for f in P.FACILITIES:
        holes.append((f["x0"] - 0.3, f["z0"] - 0.3, f["x1"] + 0.3, f["z1"] + 0.3))
    holes.append((P.SPINE["x0"] - 0.2, P.SPINE["z0"] - 0.3, P.SPINE["x1"] + 0.2, P.SPINE["z1"]))
    for c in P.COURTS + P.FIELDS:
        holes.append((c["x0"], c["z0"], c["x1"], c["z1"]))
    # The main yard and the apron north of it stay gravel under the game's
    # asphalt (scene 1 sees them through the cell window without it).
    # Inside the wall: patrol road ring, the rest gravel and grass.
    t = p["t"] / 2
    inner = (p["x0"] + t, p["z0"] + t, p["x1"] - t, p["z1"] - t)
    ri = P.ROAD_INSET
    road_outer = (inner[0] + ri, inner[1] + ri, inner[2] - ri, inner[3] - ri)
    road_inner = (road_outer[0] + P.ROAD_W, road_outer[1] + P.ROAD_W, road_outer[2] - P.ROAD_W, road_outer[3] - P.ROAD_W)
    pieces = [
        ((inner[0], inner[1], inner[2], road_outer[1]), "gravel"),
        ((inner[0], road_outer[3], inner[2], inner[3]), "gravel"),
        ((inner[0], road_outer[1], road_outer[0], road_outer[3]), "gravel"),
        ((road_outer[2], road_outer[1], inner[2], road_outer[3]), "gravel"),
        ((road_outer[0], road_outer[1], road_outer[2], road_inner[1]), "asphalt"),
        ((road_outer[0], road_inner[3], road_outer[2], road_outer[3]), "asphalt"),
        ((road_outer[0], road_inner[1], road_inner[0], road_inner[3]), "asphalt"),
        ((road_inner[2], road_inner[1], road_outer[2], road_inner[3]), "asphalt"),
    ]
    # Grass north of the yard; the yard itself (under the game's asphalt,
    # seen alone from the cell window in scene 1) and the strip south of it
    # are paved and gravel, as the game's old yard ground was.
    yz = -4.6
    pieces.append(((road_inner[0], yz, road_inner[2], road_inner[3]), "grass"))
    pieces.append(((road_inner[0], road_inner[1], road_inner[2], yz), "gravel"))
    yard = (P.YARD["x0"], P.YARD["z0"] + 0.1, P.YARD["x1"], -4.2)
    for rect, mat in pieces:
        for (a, b, c, d) in rects_minus(rect, holes + [yard]):
            s.quad(mat, (a, gy, b), (0, 0, d - b), (c - a, 0, 0))
    s.quad("asphalt", (yard[0], gy, yard[1]), (0, 0, yard[3] - yard[1]), (yard[2] - yard[0], 0, 0))
    # Service road from the vehicle gate to the industries and food store.
    s.cls = "mid"
    g0, g1 = P.VEHICLE_GATE
    s.box("asphalt", (98.5, gy, g0 - 1), (p["x1"] - t, gy + 0.012, g1 + 1), 8)
    s.box("asphalt", (98.5, gy, 17.0), (104.5, gy + 0.012, g0 - 1), 8)
    s.box("asphalt", (70.3, gy, 17.0), (104.5, gy + 0.012, 23.0), 8)
    # Concrete walks around the cell houses' court doors and the spine.
    for b in P.BLOCKS:
        if b["rust"]:
            continue
        s.box("sidewalk", (b["x0"] - 0.3, gy, b["zn"]), (b["x1"] + 0.3, gy + 0.02, b["zn"] + 0.6), 8)
    # Outside the wall: grass, the front approach road, staff parking.
    s.cls = "ext"
    W = 420.0
    outer_box = (p["x0"] - W, p["z0"] - W, p["x1"] + W, p["z1"] + W)
    wall_box = (p["x0"] - t, p["z0"] - t, p["x1"] + t, p["z1"] + t)
    ad = next(f for f in P.FACILITIES if f["key"] == "admin")
    gh = next(f for f in P.FACILITIES if f["key"] == "gatehouse")
    road = (14.0, p["z1"] + t, 24.0, ad["z0"] - 0.3)
    approach = (-120.0, ad["z1"] + 14.0, 160.0, ad["z1"] + 22.0)
    drive = (14.0, ad["z1"] + 0.3, 24.0, ad["z1"] + 14.0)
    lot = (-70.0, 236.0, -16.0, 266.0)
    vroad = (p["x1"] + t, P.VEHICLE_GATE[0] - 1.0, p["x1"] + 40.0, P.VEHICLE_GATE[1] + 1.0)
    vroad2 = (p["x1"] + 32.0, P.VEHICLE_GATE[1] + 1.0, p["x1"] + 40.0, ad["z1"] + 14.0)
    paved = [road, approach, drive, lot, vroad, vroad2, (gh["x0"] - 0.3, gh["z0"] - 0.3, gh["x1"] + 0.3, gh["z1"] + 0.3), (ad["x0"] - 0.3, ad["z0"] - 0.3, ad["x1"] + 0.3, ad["z1"] + 0.3)]
    for (a, b, c, d) in rects_minus(outer_box, [wall_box] + paved):
        s.quad("grass", (a, gy, b), (0, 0, d - b), (c - a, 0, 0), tile=12.0)
    for r in (road, approach, drive, lot, vroad, vroad2):
        s.quad("asphalt", (r[0], gy, r[1]), (0, 0, r[3] - r[1]), (r[2] - r[0], 0, 0))
    s.cls = "mid"
    for i in range(10):
        lx = lot[0] + 2.5 + i * 5.2
        for zz in (lot[1] + 1, lot[3] - 6):
            s.box("paint_white", (lx, gy + 0.004, zz), (lx + 0.12, gy + 0.008, zz + 5), 8)
    # Outer fence around the property beyond the wall's clear zone, with
    # light poles along the wall.
    s.cls = "mid"
    for (lx, lz) in [(x, p["z0"] - 18) for x in range(-70, 115, 30)] + [(p["x0"] - 18, z) for z in range(-30, 225, 30)] + [(p["x1"] + 18, z) for z in range(-30, 175, 30)]:
        s.cyl("steel", (lx, gy, lz), (lx, gy + 12.0, lz), 0.12, 8)
        s.box("steel", (lx - 0.6, gy + 12.0, lz - 0.25), (lx + 0.6, gy + 12.3, lz + 0.25), 63)
        s.box("lamp_warm", (lx - 0.5, gy + 11.99, lz - 0.2), (lx + 0.5, gy + 12.0, lz + 0.2), 4)
    fz = p["z0"] - 24.0
    fence(s, [(p["x0"] - 24, 0, fz), (p["x1"] + 24, 0, fz), (p["x1"] + 24, 0, P.VEHICLE_GATE[0] - 6)], h=3.6, mesh=0.4, wire=True)
    fence(s, [(p["x0"] - 24, 0, fz), (p["x0"] - 24, 0, p["z1"] + 6)], h=3.6, mesh=0.4, wire=True)
    # Town massing far beyond (as the game's backdrop south of the wall).
    s.cls = "ext"
    town = [(-62.0, -135.0, -20.0, -108.0, 14.0), (8.0, -150.0, 48.0, -122.0, 22.0), (-150, -125, -100, -98, 9), (70, -145, 118, -112, 12), (175, -60, 215, -20, 8), (-205, 40, -165, 100, 10), (170, 285, 220, 325, 16), (-160, 300, -110, 340, 11)]
    for (a, b, c, d, hh) in town:
        s.box("concrete", (a, gy, b), (c, gy + hh, d), 63 & ~4, ground_shade(), step=4.0)
        s.box("roof", (a, gy + hh, b), (c, gy + hh + 0.3, d), 8)
    # Water tower west of the compound, a landmark from the yard.
    wx, wz = -120.0, -10.0
    for (px, pz) in ((-3, -3), (3, -3), (-3, 3), (3, 3)):
        s.cyl("steel", (wx + px, gy, wz + pz), (wx + px * 0.6, gy + 22, wz + pz * 0.6), 0.25, 8)
    s.cyl("paint_white", (wx, gy + 22, wz), (wx, gy + 28, wz), 5.0, 24)
    s.box("paint_white", (wx - 3, gy + 28, wz - 3), (wx + 3, gy + 29.5, wz + 3), 63)


SCENE = None


def build():
    global SCENE
    s = SCENE = Scene()
    for b in P.BLOCKS:
        if not b["rust"]:
            cell_house(s, b)
    spine(s)
    facilities(s)
    courts(s)
    fields(s)
    perimeter(s)
    ground(s)
    locks(s)
    return s.buckets


def locks(s):
    """Doors the player never walks through: the other cell houses (seen
    from the corridor), the sally port to the gatehouse."""
    x0, x1 = P.SPINE["x0"], P.SPINE["x1"]
    for b in P.BLOCKS:
        if b["rust"]:
            continue
        z = b["z0"] + 5.0
        a, c = z - P.SPINE_DOOR_W / 2, z + P.SPINE_DOOR_W / 2
        s.cols.add((x0 - 0.3, a, x0, c, False) if b["side"] == "W" else (x1, a, x1 + 0.3, c, False))
    s.cols.add((16.8, 214.9, 20.4, 215.4, False))


def write_colliders(path):
    """Collider boxes and lockable doorways for the game, one per line:
    `box x0 z0 x1 z1 low` / `door key x0 z0 x1 z1`."""
    s = SCENE
    full = {c[:4] for c in s.cols if not c[4]}
    cols = sorted(c for c in s.cols if not (c[4] and c[:4] in full))
    lines = [f"box {x0:.3f} {z0:.3f} {x1:.3f} {z1:.3f} {int(low)}" for (x0, z0, x1, z1, low) in cols]
    lines += [f"door {k} {a:.3f} {b:.3f} {c:.3f} {d:.3f}" for (k, a, b, c, d) in s.doors]
    Path(path).write_text("\n".join(lines) + "\n")
    return len(s.cols), len(s.doors)


if __name__ == "__main__":
    import time

    t = time.time()
    buckets = build()
    nv = sum(len(g.verts) for g in buckets.values())
    nf = sum(len(g.faces) for g in buckets.values())
    print(f"{len(buckets)} meshes, {nv} vertices, {nf} quads in {time.time() - t:.1f} s")
    per = {}
    for (m, c, grp), g in buckets.items():
        per[c] = per.get(c, 0) + len(g.faces)
    print(per)
