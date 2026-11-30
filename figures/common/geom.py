"""Geometry in kit units, turned into Blender objects.

Every figure is described in the units and axes of the concept kit
(docs/design/visual/examples/chibi-kit.js): x to the figure's left, y up,
z out of the face, the floor at y = 0 and a head of radius about 1. `K()`
turns such a point into Blender space (metres, z up, the figure facing -Y,
which is +Z in glTF and VRM 1.0).

A `Part` collects vertices, faces, a material name per face and optional
shape keys. Builders below return (verts, faces) in kit space; add them to
a part with `Part.add`. `Part.to_object` makes the Blender mesh.
"""

import math

import bmesh
import bpy
from mathutils import Vector

UNIT = 0.3  # metres per kit unit: the bee stands about 0.85 m tall
TAU = math.tau


def K(p):
    """Kit point (x left, y up, z front) to a Blender vector in metres."""
    return Vector((p[0] * UNIT, -p[2] * UNIT, p[1] * UNIT))


def kit(v):
    """Blender vector back to a kit tuple."""
    return (v[0] / UNIT, v[2] / UNIT, -v[1] / UNIT)


def smoothstep(t):
    t = min(1.0, max(0.0, t))
    return t * t * (3 - 2 * t)


def lerp(a, b, t):
    return a + (b - a) * t


def vlerp(a, b, t):
    return tuple(x + (y - x) * t for x, y in zip(a, b))


# --------------------------------------------------------------------------
# Part: geometry of one separately moving piece


class Part:
    """Vertices (kit space), faces, a material per face and shape keys.

    `info` is copied onto the object as custom properties; the validator
    and the export read `part` (what it is), `bone` (the one bone a rigid
    part follows) and `group` (a set of parts shown or hidden together).
    """

    def __init__(self, name, **info):
        self.name = name
        self.verts = []
        self.faces = []
        self.mats = []
        self.keys = {}
        self.info = dict(part=name, **info)
        self.smooth = True
        self.uvs = None  # per-vertex (u, v), made when a chunk brings uvs
        self.face_uvs = None  # per-face corner (u, v), made when a chunk brings face_uvs

    def add(self, verts, faces, mat, keys=None, uvs=None, face_uvs=None):
        """Append geometry. keys maps a shape-key name to this chunk's verts;
        uvs, if given, is a (u, v) per vertex (texture space, 0..1);
        face_uvs, if given, is a tuple of (u, v) per corner of each face, for
        UVs with seams (common.uv makes them). Parts with any UVs get a UV
        map "UVMap"; chunks without UVs get (0, 0)."""
        # vertices may carry shape keys of their own (family.hand's pointing mitten)
        keys = {**getattr(verts, "shape_keys", {}), **(keys or {})}
        off = len(self.verts)
        if face_uvs is not None or self.face_uvs is not None:
            if self.face_uvs is None:
                self.face_uvs = [None] * len(self.faces)
            if face_uvs is not None:
                assert len(face_uvs) == len(faces), f"{self.name}: face_uvs have the wrong length"
                self.face_uvs.extend(tuple((float(u), float(v)) for u, v in f) for f in face_uvs)
            else:
                self.face_uvs.extend([None] * len(faces))
        if uvs is not None or self.uvs is not None:
            if self.uvs is None:
                self.uvs = [(0.0, 0.0)] * off
            src = uvs if uvs is not None else [(0.0, 0.0)] * len(verts)
            assert len(src) == len(verts), f"{self.name}: uvs have the wrong length"
            self.uvs.extend((float(u), float(v)) for u, v in src)
        for name in keys:
            if name not in self.keys:
                self.keys[name] = list(self.verts)
        for name, kv in self.keys.items():
            src = keys.get(name, verts)
            assert len(src) == len(verts), f"{self.name}: key {name} has the wrong length"
            kv.extend(tuple(v) for v in src)
        self.verts.extend(tuple(v) for v in verts)
        self.faces.extend(tuple(i + off for i in f) for f in faces)
        self.mats.extend([mat] * len(faces))
        return off

    def tri_count(self):
        return sum(len(f) - 2 for f in self.faces)

    def to_object(self, materials, collection, closed=None):
        """Make the Blender object. materials maps a name to a bpy Material."""
        me = bpy.data.meshes.new(self.name)
        me.from_pydata([K(v) for v in self.verts], [], self.faces)
        names = []
        for m in self.mats:
            if m not in names:
                names.append(m)
        for n in names:
            me.materials.append(materials[n])
        idx = [names.index(m) for m in self.mats]
        me.polygons.foreach_set("material_index", idx)
        me.update()
        bm = bmesh.new()
        bm.from_mesh(me)
        is_closed = all(e.is_manifold for e in bm.edges) if closed is None else closed
        if is_closed:
            bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        bm.to_mesh(me)
        bm.free()
        me.shade_smooth() if self.smooth else me.shade_flat()
        if self.uvs is not None or self.face_uvs is not None:
            uv = me.uv_layers.new(name="UVMap")
            lv = [0] * len(me.loops)
            me.loops.foreach_get("vertex_index", lv)
            per_vertex = self.uvs or [(0.0, 0.0)] * len(self.verts)
            data = [per_vertex[i] for i in lv]
            if self.face_uvs is not None:
                # from_pydata keeps the faces and their corners in order
                k = 0
                for f, fu in zip(self.faces, self.face_uvs):
                    if fu is not None:
                        data[k:k + len(f)] = fu
                    k += len(f)
            uv.data.foreach_set("uv", [c for p in data for c in p])
        ob = bpy.data.objects.new(self.name, me)
        collection.objects.link(ob)
        if self.keys:
            ob.shape_key_add(name="Basis", from_mix=False)
            for name, kv in self.keys.items():
                sk = ob.shape_key_add(name=name, from_mix=False)
                co = [c for v in kv for c in K(v)]
                sk.data.foreach_set("co", co)
                sk.value = 0.0  # new keys start at 1.0 in Blender 5
        for k, v in self.info.items():
            ob[k] = v
        ob["closed"] = bool(is_closed)
        return ob


# --------------------------------------------------------------------------
# Parametric surfaces


def grid_surface(fn, nu, nv, wrap_u=True, pole0=False, pole1=False, vs=None):
    """A surface fn(u, v) -> point, u in [0, 1) round (or [0, 1] if not
    wrapped), v in [0, 1] along. pole0/pole1 collapse the first or last row
    into one vertex, which closes a surface of revolution. vs: the rows' v
    values (from 0 to 1) instead of nv even rows, e.g. rows on colour
    borders so they can be UV seams."""
    us = [i / nu for i in range(nu)] if wrap_u else [i / nu for i in range(nu + 1)]
    if vs is not None:
        nv = len(vs) - 1
    verts, rows = [], []
    for j in range(nv + 1):
        v = vs[j] if vs is not None else j / nv
        if (j == 0 and pole0) or (j == nv and pole1):
            rows.append([len(verts)] * len(us))
            verts.append(tuple(fn(0.0, v)))
            continue
        row = []
        for u in us:
            row.append(len(verts))
            verts.append(tuple(fn(u, v)))
        rows.append(row)
    faces = []
    n = len(us)
    for j in range(nv):
        a, b = rows[j], rows[j + 1]
        for i in range(n if wrap_u else n - 1):
            i2 = (i + 1) % n
            f = []
            for x in (a[i], a[i2], b[i2], b[i]):
                if x not in f:
                    f.append(x)
            if len(f) >= 3:
                faces.append(tuple(f))
    return verts, faces


def ellipsoid(c, r, nu=32, nv=20):
    def fn(u, v):
        th = -math.pi / 2 + math.pi * v
        a = TAU * u
        return (c[0] + r[0] * math.cos(th) * math.sin(a), c[1] + r[1] * math.sin(th),
                c[2] + r[2] * math.cos(th) * math.cos(a))
    return grid_surface(fn, nu, nv, pole0=True, pole1=True)


def depth_at(depth, ca):
    """depth is a number, or (front, back) to squash the front and the back
    of a round shape differently."""
    if isinstance(depth, (tuple, list)):
        return depth[0] if ca >= 0 else depth[1]
    return depth


def lathe(radius, height, c=(0, 0, 0), depth=1.0, nu=32, nv=18, t0=0.0, t1=1.0, pole0=True, pole1=True, vs=None):
    """Surface of revolution round the y axis: radius(t) and height(t) for t
    from t0 to t1; depth squashes it front to back (see depth_at). vs: the
    rows (fractions from t0 to t1) instead of nv even ones."""
    def fn(u, v):
        t = t0 + (t1 - t0) * v
        a = TAU * u
        r = radius(t)
        ca = math.cos(a)
        return (c[0] + r * math.sin(a), c[1] + height(t), c[2] + r * ca * depth_at(depth, ca))
    return grid_surface(fn, nu, nv, pole0=pole0, pole1=pole1, vs=vs)


def catmull(points, n):
    """n+1 points along a uniform Catmull-Rom spline through points."""
    P = [Vector(p) for p in points]
    P = [P[0] * 2 - P[1]] + P + [P[-1] * 2 - P[-2]]
    segs = len(points) - 1
    out = []
    for k in range(n + 1):
        s = k / n * segs
        i = min(int(s), segs - 1)
        t = s - i
        p0, p1, p2, p3 = P[i], P[i + 1], P[i + 2], P[i + 3]
        t2, t3 = t * t, t * t * t
        out.append(0.5 * ((2 * p1) + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t2 + (-p0 + 3 * p1 - 3 * p2 + p3) * t3))
    return out


def frames(pts):
    """Tangents and parallel-transported normals along a polyline."""
    T = []
    for i in range(len(pts)):
        a = pts[max(0, i - 1)]
        b = pts[min(len(pts) - 1, i + 1)]
        T.append((b - a).normalized())
    ref = Vector((0, 0, 1)) if abs(T[0].z) < 0.9 else Vector((1, 0, 0))
    N = [(ref - T[0] * ref.dot(T[0])).normalized()]
    for i in range(1, len(pts)):
        n = N[-1] - T[i] * N[-1].dot(T[i])
        N.append(n.normalized() if n.length > 1e-9 else N[-1])
    B = [t.cross(n) for t, n in zip(T, N)]
    return T, N, B


def tube(points, radius, ring=12, seg=16, cap0=True, cap1=True, cap_rings=4, smooth_path=True):
    """A round tube along points (kit space). radius(s) for s in [0, 1] by
    arc length, or a number. Round caps close the ends."""
    rfn = radius if callable(radius) else (lambda s, r=radius: r)
    pts = catmull(points, seg) if smooth_path else [Vector(p) for p in points]
    L = [0.0]
    for i in range(1, len(pts)):
        L.append(L[-1] + (pts[i] - pts[i - 1]).length)
    S = [l / L[-1] for l in L]
    T, N, B = frames(pts)
    rings = []  # (centre, radius, frame index)
    if cap0:
        r0 = rfn(0.0)
        for k in range(cap_rings, 0, -1):
            ph = k / cap_rings * math.pi / 2
            rings.append((pts[0] - T[0] * r0 * math.sin(ph), r0 * math.cos(ph), 0))
    for i, p in enumerate(pts):
        rings.append((p, rfn(S[i]), i))
    if cap1:
        r1 = rfn(1.0)
        for k in range(1, cap_rings + 1):
            ph = k / cap_rings * math.pi / 2
            rings.append((pts[-1] + T[-1] * r1 * math.sin(ph), r1 * math.cos(ph), len(pts) - 1))

    def fn(u, v):
        j = round(v * (len(rings) - 1))
        c, r, fi = rings[j]
        a = TAU * u
        return tuple(c + (N[fi] * math.cos(a) + B[fi] * math.sin(a)) * r)
    return grid_surface(fn, ring, len(rings) - 1, pole0=cap0, pole1=cap1)


def torus_ring(c, R, r, nu=40, nv=10, depth=1.0, bump=None):
    """A ring lying flat round the y axis; bump(a) scales the tube radius."""
    def fn(u, v):
        a, b = TAU * u, TAU * v
        rr = r * (bump(a) if bump else 1.0)
        rad = R + rr * math.cos(b)
        ca = math.cos(a)
        return (c[0] + rad * math.sin(a), c[1] + rr * math.sin(b), c[2] + rad * ca * depth_at(depth, ca))
    us = [i / nu for i in range(nu)]
    verts, faces = [], []
    for j in range(nv):
        for u in us:
            verts.append(fn(u, j / nv))
    for j in range(nv):
        for i in range(nu):
            a = j * nu + i
            b = j * nu + (i + 1) % nu
            c2 = ((j + 1) % nv) * nu + (i + 1) % nu
            d = ((j + 1) % nv) * nu + i
            faces.append((a, d, c2, b))
    return verts, faces


def transform(verts, mat):
    """Apply a mathutils Matrix (in kit space) to verts."""
    return [tuple(mat @ Vector(v)) for v in verts]


# --------------------------------------------------------------------------
# Flat sheets: wings, fins, frills


def smooth_outline(pts, n):
    """n points on a closed Catmull-Rom curve through 2D pts."""
    P = [Vector((p[0], p[1], 0)) for p in pts]
    m = len(P)
    out = []
    for k in range(n):
        s = k / n * m
        i = int(s)
        t = s - i
        p0, p1, p2, p3 = P[(i - 1) % m], P[i % m], P[(i + 1) % m], P[(i + 2) % m]
        t2, t3 = t * t, t * t * t
        q = 0.5 * ((2 * p1) + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t2 + (-p0 + 3 * p1 - 3 * p2 + p3) * t3)
        out.append((q.x, q.y))
    return out


def polygon_area(P):
    return 0.5 * sum(P[i][0] * P[(i + 1) % len(P)][1] - P[(i + 1) % len(P)][0] * P[i][1] for i in range(len(P)))


def inset(P, d):
    """Move each point of a closed 2D outline inwards by d."""
    ccw = polygon_area(P) > 0
    out = []
    n = len(P)
    for i in range(n):
        a, b = Vector(P[i - 1]), Vector(P[(i + 1) % n])
        t = (b - a).normalized()
        nrm = Vector((-t.y, t.x)) if ccw else Vector((t.y, -t.x))
        out.append(tuple(Vector(P[i]) + nrm * d))
    return out


def sheet(outline, rings=4, centre=None):
    """Fill a closed 2D outline with concentric rings (so a bend follows).
    Returns 2D verts and faces; ring 0 is the outline itself."""
    n = len(outline)
    if centre is None:
        centre = (sum(p[0] for p in outline) / n, sum(p[1] for p in outline) / n)
    cx, cy = centre
    verts = []
    for k in range(rings):
        f = 1 - k / rings
        for p in outline:
            verts.append((cx + (p[0] - cx) * f, cy + (p[1] - cy) * f))
    c = len(verts)
    verts.append((cx, cy))
    faces = []
    for k in range(rings - 1):
        for i in range(n):
            a, b = k * n + i, k * n + (i + 1) % n
            faces.append((a, b, b + n, a + n))
    last = (rings - 1) * n
    for i in range(n):
        faces.append((last + i, last + (i + 1) % n, c))
    if polygon_area(outline) < 0:
        faces = [tuple(reversed(f)) for f in faces]
    return verts, faces


def strip(a_pts, b_pts, closed=True):
    """Quads between two 2D (or 3D) point rows of equal length."""
    n = len(a_pts)
    verts = list(a_pts) + list(b_pts)
    faces = []
    for i in range(n if closed else n - 1):
        j = (i + 1) % n
        faces.append((i, j, n + j, n + i))
    return verts, faces


def ribbon(path, width, n=16):
    """A flat 2D ribbon along a 2D path, tapering at both ends."""
    P = catmull([(p[0], p[1], 0) for p in path], n)
    left, right = [], []
    for i, p in enumerate(P):
        a, b = P[max(0, i - 1)], P[min(len(P) - 1, i + 1)]
        t = (b - a).normalized()
        nrm = Vector((-t.y, t.x, 0))
        s = i / (len(P) - 1)
        w = width * (0.35 + 0.65 * math.sin(math.pi * min(1.0, 0.15 + 0.85 * s)))
        left.append(tuple((p + nrm * w)[:2]))
        right.append(tuple((p - nrm * w)[:2]))
    return strip(left, right, closed=False)


def count_tris(objs):
    total = 0
    for ob in objs:
        if ob.type == "MESH":
            total += sum(len(p.vertices) - 2 for p in ob.data.polygons)
    return total


# --------------------------------------------------------------------------
# Heads that are not ellipsoids, and swept sections (tails, fins)


def superquadric_gauge(r, e=2.0, f=2.0):
    """The gauge of a superquadric with radii r: a function of a direction d
    that is 1 on the surface and grows linearly along a ray. e shapes the
    level cross-section (x, z), f the vertical profile; 2 and 2 is an
    ellipsoid, larger numbers make it boxier, a broad flat head about 2.3."""
    rx, ry, rz = r

    def gauge(d):
        h = (abs(d[0] / rx) ** e + abs(d[2] / rz) ** e) ** (1.0 / e)
        return (h ** f + abs(d[1] / ry) ** f) ** (1.0 / f)
    return gauge


def star_surface(c, gauge, nu=32, nv=20):
    """A closed surface seen from c: each vertex lies where a ray from c at
    regular angles meets gauge = 1 (see superquadric_gauge). The face in
    face.GaugeHead projects onto the same surface, so nothing floats."""
    def fn(u, v):
        th = -math.pi / 2 + math.pi * v
        a = TAU * u
        d = (math.cos(th) * math.sin(a), math.sin(th), math.cos(th) * math.cos(a))
        k = gauge(d)
        return (c[0] + d[0] / k, c[1] + d[1] / k, c[2] + d[2] / k)
    return grid_surface(fn, nu, nv, pole0=True, pole1=True)


def sweep(points, section, up=(0, 1, 0), ring=12, seg=16, smooth_path=True):
    """A closed shape swept along points (kit space). section(s, a) gives the
    (side, up) offset of the outline at arc length s in [0, 1] and angle a;
    it should shrink to (0, 0) at s = 0 and s = 1, which close the ends.
    The frame keeps `up` as near the section's up as the path allows, so a
    fin stays upright while a tail bends sideways."""
    pts = catmull(points, seg) if smooth_path else [Vector(p) for p in points]
    L = [0.0]
    for i in range(1, len(pts)):
        L.append(L[-1] + (pts[i] - pts[i - 1]).length)
    S = [x / L[-1] for x in L]
    U0 = Vector(up)
    T, Nn, Bn = [], [], []
    for i in range(len(pts)):
        a, b = pts[max(0, i - 1)], pts[min(len(pts) - 1, i + 1)]
        t = (b - a).normalized()
        u = (U0 - t * U0.dot(t)).normalized()
        T.append(t)
        Bn.append(u)
        Nn.append(t.cross(u).normalized())

    def fn(u, v):
        i = round(v * (len(pts) - 1))
        x, y = section(S[i], TAU * u)
        return tuple(pts[i] + Nn[i] * x + Bn[i] * y)
    return grid_surface(fn, ring, len(pts) - 1, pole0=True, pole1=True)


# --------------------------------------------------------------------------
# Sheets filled evenly: wings whose outline is cut out of a texture


def point_in_polygon(p, P):
    """Even-odd test of a 2D point against a closed 2D outline."""
    x, y = p
    inside = False
    n = len(P)
    for i in range(n):
        x0, y0 = P[i]
        x1, y1 = P[(i + 1) % n]
        if (y0 > y) != (y1 > y) and x < x0 + (y - y0) * (x1 - x0) / (y1 - y0):
            inside = not inside
    return inside


def filled_sheet(outlines, spacing=0.12):
    """Triangles filling the union of closed 2D outlines, with inner points
    on a regular grid so a bend between bones stays smooth. Every outline is
    kept as edges of the mesh. Used for a sheet whose visible outline is cut
    out of its texture: pass every outline the textures use (grown a little
    with inset(P, -d)), so one mesh serves them all. Returns 2D verts and
    faces, wound counter-clockwise (normal +z)."""
    from mathutils.geometry import delaunay_2d_cdt
    pts, faces_in = [], []
    for P in outlines:
        faces_in.append(list(range(len(pts), len(pts) + len(P))))
        pts.extend(Vector((p[0], p[1])) for p in P)
    xs = [p.x for p in pts]
    ys = [p.y for p in pts]
    gx = math.floor(min(xs) / spacing)
    gy = math.floor(min(ys) / spacing)
    keep = 0.45 * spacing
    for i in range(gx, math.ceil(max(xs) / spacing) + 1):
        for j in range(gy, math.ceil(max(ys) / spacing) + 1):
            q = (i * spacing + (0.5 * spacing if j % 2 else 0.0), j * spacing)
            if not any(point_in_polygon(q, P) for P in outlines):
                continue
            if min((q[0] - p.x) ** 2 + (q[1] - p.y) ** 2 for p in pts) < keep * keep:
                continue
            pts.append(Vector(q))
    res = delaunay_2d_cdt(pts, [], faces_in, 1, 1e-6)
    verts = [tuple(v) for v in res[0]]
    faces = []
    for f in res[2]:
        c = (sum(verts[i][0] for i in f) / len(f), sum(verts[i][1] for i in f) / len(f))
        if not any(point_in_polygon(c, P) for P in outlines):
            continue
        if abs(polygon_area([verts[i] for i in f])) < 1e-3 * spacing * spacing:
            continue  # a sliver where outlines run together
        if polygon_area([verts[i] for i in f]) < 0:
            f = list(reversed(f))
        faces.append(tuple(f))
    used = sorted({i for f in faces for i in f})
    remap = {o: n for n, o in enumerate(used)}
    return [verts[i] for i in used], [tuple(remap[i] for i in f) for f in faces]


# --------------------------------------------------------------------------
# The family hand: a soft mitten


def oriented_ellipsoid(c, axes, r, nu=16, nv=10):
    """An ellipsoid at c with radii r along the three unit vectors axes
    (kit space)."""
    a, b, d = (Vector(x).normalized() for x in axes)
    v, f = ellipsoid((0, 0, 0), r, nu, nv)
    C = Vector(c)
    return [tuple(C + a * p[0] + b * p[1] + d * p[2]) for p in v], f


def _paddle_unit(nu, nv):
    """The mitten's paddle as a unit sphere in its own frame (along the arm,
    front, thickness) with its poles on the arm's line, so the pointing
    finger (mitten_point) is made of rings round its own axis: a round
    shaft and cap (R5-02). Ring j of nv lies j / nv of the way from the
    wrist's pole to the far end's."""
    def fn(u, v):
        th = -math.pi / 2 + math.pi * v
        a = TAU * u
        return (math.sin(th), math.cos(th) * math.cos(a), math.cos(th) * math.sin(a))
    return grid_surface(fn, nu, nv, pole0=True, pole1=True)


def mitten(wrist, along, front, length=0.15, width=0.12, thick=0.095, thumb=1.0, nu=16, nv=10):
    """The family's hand (R1-15): a soft mitten at the end of an arm. wrist
    and along (the arm's direction) in kit space; front is the side the
    thumb sits on. A rounded paddle (length along the arm, width across it
    towards front, thickness the third way) and a short round thumb on its
    front edge, angled out. Two closed shells; weight them rigidly to the
    hand bone. Returns verts, faces."""
    A = Vector(along).normalized()
    Fr = (Vector(front) - A * Vector(front).dot(A)).normalized()
    T = A.cross(Fr).normalized()
    c = Vector(wrist) + A * (length * 0.9)
    pu, f = _paddle_unit(nu, nv)
    v = [tuple(c + A * (p[0] * length) + Fr * (p[1] * width) + T * (p[2] * thick)) for p in pu]
    if thumb:
        tc = Vector(wrist) + A * (length * 0.62) + Fr * (width * 0.82)
        ta = (A * 0.55 + Fr * 0.83).normalized()
        tv, tf = oriented_ellipsoid(tc, (ta, ta.cross(T), T),
                                    (0.072 * thumb, 0.05 * thumb, 0.055 * thumb), 10, 6)
        o = len(v)
        v += tv
        f += [tuple(i + o for i in fc) for fc in tf]
    return v, f


# The pointing mitten (R3-05, R4-04, R5-02): a cartoon pointing mitten, a
# soft fist with one blunt finger. The paddle's rings, counted from its far
# end, make:
# - the finger's round cap (the first `cap` rings), ending at `tip` (of the
#   length, from the paddle's centre);
# - its straight shaft of even thickness (the next `shaft` rings), ending
#   where it meets the fist (finger: its half width and half thickness, of the
#   paddle's width and thickness: the width about a third of the palm's;
#   `at`: its offset towards the thumb's side, of the width);
# - the fist with the rest (fist: its length, width and thickness, of the
#   paddle's; back: how far its centre moves towards the wrist, of the
#   length), the first of them at `root` degrees from the fist's end, so
#   the finger leaves the fist's front in a short soft fillet and the fist
#   bulges round it.
# The thumb is tucked in.
POINT = dict(fist=(0.86, 1.0, 1.12), back=0.08, finger=(0.40, 0.52), tip=1.66, at=0.22, root=34.0,
             cap=2, shaft=1)


def mitten_point(wrist, along, front, length=0.15, width=0.12, thick=0.095, thumb=1.0, nu=16, nv=10, **over):
    """The mitten of mitten() with the same vertices, pointing: use it as
    the hand's pointing shape key. Arguments as mitten(); over: POINT's."""
    P = {**POINT, **over}
    A = Vector(along).normalized()
    Fr = (Vector(front) - A * Vector(front).dot(A)).normalized()
    T = A.cross(Fr).normalized()
    c = Vector(wrist) + A * (length * 0.9)
    v, f = mitten(wrist, along, front, length, width, thick, thumb, nu, nv)
    n_paddle = len(_paddle_unit(nu, nv)[0])
    sx, sy, sz = P["fist"]
    fw, ft = P["finger"]
    thr = math.radians(P["root"])
    # the cap's depth along the arm, of the length: its round radius
    rc = (fw * width + ft * thick) / 2 / length
    xcap = P["tip"] - rc

    def on_fist(th, cy, cz):
        # a point of the fist at angle th from its end, direction (cy, cz) round the arm
        return (-P["back"] + sx * math.cos(th), sy * math.sin(th) * cy, sz * math.sin(th) * cz)

    # where the shaft meets the fist's surface (its x at the finger's radius)
    x_root = -P["back"] + sx * math.sqrt(max(0.0, 1 - (max(fw, ft) / min(sy, sz)) ** 2))
    n_cap, n_shaft = P["cap"], P["shaft"]
    r_fist = n_cap + n_shaft + 1  # the first ring of the fist
    out = []
    for i, p in enumerate(v):
        d = Vector(p) - c
        x, y, z = d.dot(A) / length, d.dot(Fr) / width, d.dot(T) / thick
        if i < n_paddle:
            r = round(math.acos(max(-1.0, min(1.0, x))) / math.pi * nv)  # the ring, 0 at the far end
            rho = math.hypot(y, z)
            cy, cz = (y / rho, z / rho) if rho > 1e-9 else (1.0, 0.0)
            if r <= n_cap:
                # the round cap at the finger's end, its rings eased towards the tip
                a = (r / n_cap) ** 0.7 * math.pi / 2
                x, rr = xcap + rc * math.cos(a), math.sin(a)
                y, z = P["at"] + fw * rr * cy, ft * rr * cz
            elif r < r_fist:
                # the shaft, straight to the fist's surface
                s = (r - n_cap) / n_shaft
                x, y, z = xcap + (x_root - xcap) * s, P["at"] + fw * cy, ft * cz
            else:
                # the fist, from the finger's root round to the wrist
                k = (r - r_fist) / max(1, nv - r_fist)
                x, y, z = on_fist(thr + max(0.0, k) * (math.pi - thr), cy, cz)
        else:
            # the thumb folds in against the fist
            x = x * 0.85 - 0.18
            y = y * 0.82
        out.append(tuple(c + A * (x * length) + Fr * (y * width) + T * (z * thick)))
    return out
