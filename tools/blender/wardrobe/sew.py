"""Sew the eight GarmentCode panels and settle their 2D rest lengths on the fitted form."""

import json
from pathlib import Path

import igl
import numpy as np
import scipy.sparse as sp
import triangle
import trimesh
from scipy.sparse.linalg import splu

HERE = Path(__file__).resolve().parent
OUT = HERE.parents[2] / "assets/custom/block09/v7/pattern"
design = json.loads((HERE / "design.json").read_text())
spec = json.loads((OUT / "shirt.json").read_text())
curves = json.loads((OUT / "curves.json").read_text())
pitch = design["edge_cm"]
norm = lambda x: np.linalg.norm(x, axis=-1)


def boundary(name, pts, edge):
    # Initial guesses for the boundary in the A pose. Coordinates in cm.
    x, z = abs(pts[:, 0]), pts[:, 1]
    verts = np.array(spec["panels"][name]["vertices"])
    side = 1 if name.startswith("left") else -1
    front = name.endswith(("_ftorso", "_f"))
    d = -1 if front else 1
    if "sleeve" in name:
        ang = -np.pi * z / abs(verts[:, 1].min())
        length = np.max(abs(verts[:, 0])) - x
        radial = 8.15 * np.cos(ang)
        X = 19.5 + 0.66 * length + 0.75 * radial
        Y = 6 + 0.068 * length + d * 8.5 * np.sin(ang)
        Z = 140.4 - 0.75 * length + 0.66 * radial
    else:
        t = x / abs(verts[:, 0]).max()
        ang = t * np.pi / 2
        X = 19.8 * np.sin(ang)
        Y = 4.6 + d * 14.4 * np.cos(ang)
        Z = z + design["hem_z_cm"]
        # Armhole, shoulder and neckline are separate sewing interfaces.
        if edge.get("label", "").endswith("armhole"):
            a = np.array([pts[0], pts[-1]])[:, 1]
            u = (z - a.min()) / np.ptp(a)
            X = 19.8 - 3.1 * np.sin(u * np.pi) + 1 * u
            Y = 4.6 + d * 10.7 * np.sin(u * np.pi) + 1.5 * u
            Z = 124.8 + 22.8 * u
        elif edge.get("label", "").endswith("collar"):
            u = x / x.max()
            X = 8.4 * u
            Y = 4.8 + d * (12.6 if front else 9.5) * (1 - u ** (1.3 if front else 2.2)) ** 0.70
            Z = 138 + 13.7 * u if front else 149.7 + 2 * u
        elif z.min() > 0.8 * verts[:, 1].max() and x.min() > 1:
            u = (x - x.min()) / np.ptp(x)
            X = 8.4 + 12.4 * u
            Y = 4.8 + 1.3 * u
            Z = 151.7 - 4.1 * u
    return np.c_[X * side, Y, Z]


def panels():
    counts = {}
    path = {}
    for name, edges in curves.items():
        for i, c in enumerate(edges):
            pts = np.array(c)
            dist = np.r_[0, np.cumsum(norm(np.diff(pts, axis=0)))]
            counts[name, i] = round(dist[-1] / pitch)
            path[name, i] = (pts, dist)
    refs = lambda seam: [(e["panel"], e["edge"]) for e in seam]
    for seam in spec["stitches"]:
        a, b = refs(seam)
        counts[a] = counts[b] = max(counts[a], counts[b])
    allpts = []
    allfaces = []
    pattern = []
    seams = {}
    pieces = []
    uv = []
    names = sorted(curves)
    for idx, name in enumerate(names):
        flat = []
        xyz = []
        offset = len(allpts)
        for i, edge in enumerate(spec["panels"][name]["edges"]):
            pts, dist = path[name, i]
            s = np.linspace(0, dist[-1], counts[name, i] + 1)
            samples = np.stack([np.interp(s, dist, ax) for ax in pts.T], axis=1)
            start = offset + len(flat)
            seams[name, i] = np.arange(start, start + len(s))
            flat.extend(samples[:-1])
            xyz.extend(boundary(name, samples, edge)[:-1])
        seams[name, i][-1] = offset
        n = len(flat)
        border = np.arange(n)
        result = triangle.triangulate(
            {"vertices": flat, "segments": np.c_[border, np.roll(border, -1)]},
            "pYq26a%.5fQ" % (pitch * pitch * 0.52),
        )
        uv2 = result["vertices"]
        tri = result["triangles"].astype(int)
        # Harmonic placement of panel interior with a strictly positive graph Laplacian.
        e = tri[:, [1, 2, 0]].ravel()
        f = tri.ravel()
        g = sp.coo_matrix((np.ones(len(e)), (e, f)), shape=(len(uv2),) * 2).tocsr()
        L = sp.csgraph.laplacian(g + g.T).tocsc()
        world = np.vstack([xyz, splu(L[n:, n:]).solve(-L[n:, :n] @ np.array(xyz))])
        allpts.extend(world)
        allfaces.extend(tri + offset)
        pattern.extend(uv2)
        pieces.extend([idx] * len(tri))
        # Each panel gets a fixed plot on the texture. No overlaps at stitches.
        xy = (uv2 - uv2.min(0)) / 100
        box = idx % 2 + 2 * (idx // 4)
        uv.extend(xy * 0.764 + np.array([0.012 + box * 0.25, 0.019 + ((idx // 2) % 2) * 0.50]))
    P = np.array(pattern)
    V = np.array(allpts)
    F = np.array(allfaces)
    pairs = []
    for seam in spec["stitches"]:
        a, b = refs(seam)
        pairs.extend(zip(seams[a], seams[b][::-1]))
    i, j = np.array(pairs).T
    adj = sp.coo_matrix((np.ones(len(i)), (i, j)), shape=(len(V),) * 2)
    count, ids = sp.csgraph.connected_components(adj, directed=False)
    Q = np.zeros((count, 3))
    np.add.at(Q, ids, V)
    Q /= np.bincount(ids)[:, None]
    # Distances come from flat patterns. Weld seam endpoints but retain split UVs.
    edges = np.sort(np.concatenate([F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]]), axis=1)
    edges = np.unique(edges, axis=0)
    lengths = norm(P[edges[:, 0]] - P[edges[:, 1]])
    triangles = ids[F]
    fixed = trimesh.Trimesh(Q, triangles, process=False)
    fixed.fix_normals()
    reverse = (fixed.faces != triangles).any(axis=1)
    F[reverse] = F[reverse, ::-1]
    triangles = ids[F]
    np.savez(
        OUT / "panels.npz",
        v=Q,
        f=triangles,
        uv=np.array(uv)[F],
        flat=P[F],
        names=names,
        panel=pieces,
        seams=ids[i],
        edges=ids[edges],
        lengths=lengths,
    )
    return Q, triangles, ids[edges], lengths


def solve():
    V, F, edges, length = panels()
    form = np.load(OUT / "form.npz")
    body = np.ascontiguousarray(form["v"] * 100)
    tri = np.ascontiguousarray(form["f"], dtype=np.int64)
    assert trimesh.Trimesh(body, tri, process=False).is_watertight
    normals = igl.per_face_normals(body, tri, np.zeros(3))
    tree = igl.AABB()
    tree.init(body, tri)

    def collide(q, clearance):
        d, idx, hit = tree.squared_distance(body, tri, np.ascontiguousarray(q))
        offset = q - hit
        dist = np.sqrt(d)
        sign = np.where(np.sum(offset * normals[idx], axis=1) >= 0, 1, -1)
        n = offset / np.maximum(dist[:, None], 1e-10) * sign[:, None]
        return q + n * np.maximum(clearance - dist * sign, 0)[:, None]

    # Local-global projective dynamics, in cm. Edge strain, umbrella bending,
    # a small amount of yoke support and gravity. No CUDA or learned weights.
    rows = np.arange(len(edges))
    B = sp.coo_matrix(
        (np.tile([1.0, -1.0], len(rows)), (rows.repeat(2), edges.ravel())), shape=(len(edges), len(V))
    ).tocsr()
    L = (B.T @ B).tocsr()
    ring = sp.diags(1 / L.diagonal()) @ L
    yoke = (V[:, 2] > 146) & (abs(V[:, 0]) < 19)
    pin = 0.001 + 0.018 * yoke
    mass = 0.020
    lhs = splu((L + 1.1 * (ring.T @ ring) + sp.diags(pin + mass)).tocsc())
    start = V.copy()
    Q = collide(V, 0.85)
    velocity = np.zeros_like(Q)
    print("Sewn", len(V), len(F), flush=True)
    for frame in range(58):
        old = Q.copy()
        target = mass * (old + 0.85 * velocity - [0, 0, 0.043]) + pin[:, None] * start
        for step in range(5):
            delta = B @ Q
            rhs = B.T @ (delta * (length / np.maximum(norm(delta), 1e-8))[:, None]) + target
            Q = lhs.solve(rhs)
            if step % 2 == 0:
                Q = collide(Q, 0.65)
        velocity = (Q - old) * 0.84
    # Limit the strain of short edges and resolve any remaining contact with
    # the closest feature pseudonormal, including concave underarms.
    degree = np.asarray(L.diagonal())[:, None]
    for i in range(240):
        delta = B @ Q
        ratio = norm(delta) / length
        delta *= ((ratio - np.clip(ratio, 0.93, 1.06)) / np.maximum(ratio, 0.01))[:, None]
        Q -= 0.82 * (B.T @ delta) / degree
        if i % 4 == 3:
            Q = collide(Q, 0.52)
    for _ in range(5):
        clearance, _, _, N = igl.signed_distance(Q, body, tri, igl.SIGNED_DISTANCE_TYPE_PSEUDONORMAL)
        if clearance.min() > 0.25:
            break
        Q += N * np.clip(0.5 - clearance, 0, 2)[:, None]
    clearance = igl.signed_distance(Q, body, tri, igl.SIGNED_DISTANCE_TYPE_PSEUDONORMAL)[0]
    stretch = norm(B @ Q) / length
    print(
        "Edge ratios",
        np.percentile(stretch, [0, 5, 50, 95, 100]),
        "clearance",
        np.percentile(clearance, [0, 5, 50]),
    )
    assert np.all(np.isfinite(Q)) and np.min(clearance) > 0
    np.save(OUT / "drape.npy", Q / 100)
    (OUT / "fit.json").write_text(
        json.dumps(
            {
                "vertices": len(Q),
                "faces": len(F),
                "min_clearance_mm": 10 * min(clearance),
                "stretch_percentiles_5_50_95": np.percentile(stretch, [5, 50, 95]).tolist(),
            },
            indent=2,
        )
    )


if __name__ == "__main__":
    solve()
