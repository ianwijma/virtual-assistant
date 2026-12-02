"""UV maps for every kind of part, so a figure needs only three materials:
`body` (one painted texture per choice), `face` (a small atlas of flat
colours) and `wing` (a texture with alpha). See figures/README.md,
"Materials and textures".

Each unwrap takes a part chunk's verts and faces (kit space) and a box
(u0, v0, u1, v1) in the texture, and returns face_uvs: a tuple of (u, v)
per corner of each face, for `Part.add(..., face_uvs=)`. Corners are
given per face, so a seam (the back of a body, the border of a stripe)
costs no extra vertices in the .blend; the glTF export splits there.

- `Atlas`: named boxes in a texture, laid out once per figure; the painter
  (common.paint) fills the same boxes.
- `cylindrical`: round a vertical axis (bodies), v by height or by any
  function of the point; the seam at the back.
- `banded`: cylindrical, with each band between `borders` (stripe edges)
  in a box of its own, so a colour border is a UV seam and stays sharp at
  any resolution, with a texture of a few pixels per band.
- `spherical`: by direction from a centre (heads): yaw and pitch in
  degrees, as face.HeadSurface.frame and face.angular_patch use them, so a
  patch painted at (yaw, pitch) lands where a face part would.
- `tube`: along a path (limbs, feelers, tails): v by arc length, u round it.
- `planar`: flat parts (wings, fins) by two axes.
- `point`: every corner on one texel (a flat colour from an atlas cell).
"""

import math

from mathutils import Vector


class Atlas:
    """Boxes in a texture of size (w, h) pixels, by name. A box is given in
    pixels (x, y, w, h), y from the bottom like Blender's pixels; `pad`
    pixels inside each box edge are kept free so filtering does not bleed
    into a neighbour (the painter fills them from the edge)."""

    def __init__(self, size, boxes, pad=2, pads=None):
        self.w, self.h = size
        self.px = dict(boxes)
        self.pad = pad
        # a wider gutter for some boxes ({name: pixels}): small islands of a
        # colour unlike their neighbours, so the texture's smaller copies
        # do not bleed into them (R2-07)
        self.pads = dict(pads or {})

    def pad_of(self, name):
        return self.pads.get(name, self.pad)

    def box(self, name, pad=None):
        """The box in UV space (0..1), inset by pad pixels."""
        x, y, w, h = self.px[name]
        p = self.pad_of(name) if pad is None else pad
        return ((x + p) / self.w, (y + p) / self.h, (x + w - p) / self.w, (y + h - p) / self.h)

    def cell(self, name):
        """The UV of a box's centre (for point())."""
        x, y, w, h = self.px[name]
        return ((x + w / 2) / self.w, (y + h / 2) / self.h)

    def names(self):
        return list(self.px)

    def square_xy(self, name, bounds, margin=0.0):
        """The 2D rectangle (x0, y0, x1, y1) a box shows when a part with
        these 2D bounds is fitted in, centred, with square texels: pass it
        as xy_box to planar() and to the painter."""
        x0, y0, x1, y1 = bounds
        x0, y0, x1, y1 = x0 - margin, y0 - margin, x1 + margin, y1 + margin
        _, _, w, h = self.px[name]
        w, h = w - 2 * self.pad_of(name), h - 2 * self.pad_of(name)
        s = min(w / (x1 - x0), h / (y1 - y0))
        cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
        return (cx - w / s / 2, cy - h / s / 2, cx + w / s / 2, cy + h / s / 2)


def _to_box(u, v, box):
    # a face across a seam with no vertex on it reaches a little past the
    # box: keep it inside (it smears a sliver, rather than taking a
    # neighbouring box's colour)
    u = min(1.0, max(0.0, u))
    v = min(1.0, max(0.0, v))
    u0, v0, u1, v1 = box
    return (u0 + u * (u1 - u0), v0 + v * (v1 - v0))


def _wrap_faces(faces, ang, rad, other):
    """Per-face corner u in turns (0..1, seam at u = 0 / 1) without a jump
    across the seam: each corner takes the copy (u, u+1 or u-1) nearest to
    its face's mean; corners on the axis (rad ~ 0) take the face's mean."""
    out = []
    for f in faces:
        us = [ang[i] for i in f if rad[i] > 1e-7]
        if not us:
            us = [0.5]
        # a mean on the circle
        a = math.atan2(sum(math.sin(math.tau * x) for x in us), sum(math.cos(math.tau * x) for x in us))
        m = (a / math.tau) % 1.0
        row = []
        for i in f:
            if rad[i] <= 1e-7:
                u = m
            else:
                u = min((ang[i] + k for k in (-1, 0, 1)), key=lambda x: abs(x - m))
            row.append((u, other(f, i)))
        # keep the face inside 0..1 where it can be
        lo = min(r[0] for r in row)
        hi = max(r[0] for r in row)
        if lo < 0 and hi <= 0.5:
            row = [(r[0] + 1, r[1]) for r in row]
        elif hi > 1 and lo >= 0.5:
            row = [(r[0] - 1, r[1]) for r in row]
        out.append(row)
    return out


def _turns(x, z):
    """Angle round the vertical axis in turns, 0.5 at the front (+z), the
    seam (0 / 1) at the back."""
    return (math.atan2(x, z) / math.tau + 0.5) % 1.0


def cylindrical(verts, faces, box, centre=(0, 0, 0), v_of=None, v_range=(0.0, 1.0), depth=1.0):
    """Round the vertical axis through centre (kit). v_of(point) gives v
    (default: height y), mapped from v_range to the box. depth undoes a
    front-to-back squash (geom.lathe's depth) so u is the lathe's angle."""
    c = Vector(centre)
    ang, rad, vv = [], [], []
    v0, v1 = v_range
    for p in verts:
        d = Vector(p) - c
        ang.append(_turns(d.x, d.z / depth))
        rad.append(math.hypot(d.x, d.z))
        t = v_of(p) if v_of else p[1]
        vv.append((t - v0) / (v1 - v0))
    rows = _wrap_faces(faces, ang, rad, lambda f, i: vv[i])
    return [tuple(_to_box(u, v, box) for u, v in r) for r in rows]


def banded(verts, faces, atlas, band_boxes, borders, t_of, centre=(0, 0, 0), depth=1.0):
    """Cylindrical, with the bands between borders (t values, sorted, from
    0 to 1) each in its own box: band_boxes[i] is the atlas box name of
    band i (len(borders) + 1 bands). t_of(point) gives the point's t. A
    face belongs to the band its centre lies in; its corners on a border
    get that band's edge. The mesh should have a row of vertices on every
    border (geom.lathe(vs=...)), or a band's colour bleeds over a face."""
    c = Vector(centre)
    edges = [0.0] + list(borders) + [1.0]
    ts = [t_of(p) for p in verts]
    ang = []
    rad = []
    for p in verts:
        d = Vector(p) - c
        ang.append(_turns(d.x, d.z / depth))
        rad.append(math.hypot(d.x, d.z))
    out = []
    band_of = []
    for f in faces:
        tc = sum(ts[i] for i in f) / len(f)
        b = max(0, min(len(edges) - 2, next((k for k in range(len(edges) - 1) if tc < edges[k + 1]), len(edges) - 2)))
        band_of.append(b)
    rows = _wrap_faces(faces, ang, rad, lambda f, i: ts[i])
    for b, r in zip(band_of, rows):
        t0, t1 = edges[b], edges[b + 1]
        box = atlas.box(band_boxes[b])
        out.append(tuple(_to_box(u, min(1.0, max(0.0, (t - t0) / (t1 - t0))), box) for u, t in r))
    return out


def spherical(verts, faces, box, centre, yaw_range=(-180.0, 180.0), pitch_range=(-90.0, 90.0)):
    """By direction from centre: u = yaw (degrees towards the figure's
    left, 0 straight ahead), v = pitch (up), each mapped from its range
    to the box. The seam is straight behind (yaw +-180)."""
    c = Vector(centre)
    ang, rad, pitch = [], [], []
    for p in verts:
        d = Vector(p) - c
        ang.append(_turns(d.x, d.z))
        rad.append(math.hypot(d.x, d.z))
        pitch.append(math.degrees(math.atan2(d.y, math.hypot(d.x, d.z))))
    y0, y1 = yaw_range
    p0, p1 = pitch_range
    rows = _wrap_faces(faces, ang, rad, lambda f, i: (pitch[i] - p0) / (p1 - p0))
    out = []
    for r in rows:
        out.append(tuple(_to_box(((u - 0.5) * 360.0 - y0) / (y1 - y0), v, box) for u, v in r))
    return out


def head_uv(yaw, pitch, box, yaw_range=(-180.0, 180.0), pitch_range=(-90.0, 90.0)):
    """The UV spherical() gives a direction (degrees): for painting."""
    y0, y1 = yaw_range
    p0, p1 = pitch_range
    return _to_box((yaw - y0) / (y1 - y0), (pitch - p0) / (p1 - p0), box)


def tube(verts, faces, box, path, ref=(0, 0, 1)):
    """Along a path (kit points, the tube's own): v by arc length from the
    first point (0..1), u round the path from the side ref points to."""
    P = [Vector(p) for p in path]
    if len(P) < 2:
        raise ValueError("tube(): the path needs two points")
    segs = list(zip(P[:-1], P[1:]))
    L = [0.0]
    for a, b in segs:
        L.append(L[-1] + (b - a).length)
    total = L[-1]
    R = Vector(ref)
    ang, rad, vv = [], [], []
    for p in verts:
        q = Vector(p)
        best = None
        for k, (a, b) in enumerate(segs):
            ab = b - a
            t = max(0.0, min(1.0, (q - a).dot(ab) / ab.length_squared))
            d = (q - (a + ab * t)).length
            if best is None or d < best[0]:
                best = (d, k, t)
        _, k, t = best
        a, b = segs[k]
        T = (b - a).normalized()
        N = (R - T * R.dot(T))
        N = N.normalized() if N.length > 1e-6 else T.orthogonal().normalized()
        B = T.cross(N)
        off = q - (a + (b - a) * t)
        off -= T * off.dot(T)
        rad.append(off.length)
        ang.append((math.atan2(off.dot(B), off.dot(N)) / math.tau) % 1.0)
        vv.append((L[k] + t * (b - a).length) / total)
    rows = _wrap_faces(faces, ang, rad, lambda f, i: vv[i])
    return [tuple(_to_box(u, v, box) for u, v in r) for r in rows]


def planar(verts2d, faces, box, xy_box=None):
    """Flat 2D verts (a sheet's own coordinates, before it is placed):
    u, v linear in x, y over xy_box (x0, y0, x1, y1; default the verts'
    bounds, kept square so the texels are square)."""
    xs = [p[0] for p in verts2d]
    ys = [p[1] for p in verts2d]
    if xy_box is None:
        x0, x1, y0, y1 = min(xs), max(xs), min(ys), max(ys)
        xy_box = (x0, y0, x1, y1)
    x0, y0, x1, y1 = xy_box
    return [tuple(_to_box((verts2d[i][0] - x0) / (x1 - x0), (verts2d[i][1] - y0) / (y1 - y0), box) for i in f)
            for f in faces]


def point(faces, uv):
    """Every corner on one UV (an atlas cell's centre): a flat colour.
    Corners on one texel have no UV slope, so a GPU samples the full-size
    level and neighbouring cells never bleed in."""
    return [tuple(uv for _ in f) for f in faces]


class OnHead:
    """A by_material cell that gives each corner the head's own UV under it
    (spherical(), the same box and centre as the head), so a mood lid takes
    exactly the colour of the head it lies on, gradients included (R2-02).
    The point used is the vertex's mean position over `keys` (where the lid
    lies when it is down: sad and angry), or its rest position."""

    def __init__(self, box, centre, material="body", keys=("sad", "angry"),
                 yaw_range=(-180.0, 180.0), pitch_range=(-90.0, 90.0)):
        self.box, self.centre, self.material, self.keys = box, Vector(centre), material, keys
        self.yaw_range, self.pitch_range = yaw_range, pitch_range

    def uv(self, part, i):
        keys = self.keys
        # a patch may name its own keys (part.uv_keys: [(first, end, keys)]),
        # such as the blink lids, which lie where the blink puts them (R4-01)
        for a, b, ks in getattr(part, "uv_keys", ()):
            if a <= i < b:
                keys = ks
                break
        ps = [part.keys[k][i] for k in keys if k in part.keys] or [part.verts[i]]
        d = sum((Vector(p) for p in ps), Vector()) / len(ps) - self.centre
        yaw = math.degrees(math.atan2(d.x, d.z))
        pitch = math.degrees(math.atan2(d.y, math.hypot(d.x, d.z)))
        return head_uv(yaw, pitch, self.box, self.yaw_range, self.pitch_range)


def by_material(part, cells, material):
    """Give every face of part (a geom.Part) the UV of the atlas cell named
    by its current material (cells: {material: (u, v)}), and move it to
    `material`. For the face: dark, light, tongue, blush... into `face`. A
    cell may be (uv, other material) to send those faces elsewhere, or an
    OnHead: the lids into `body`, each corner at the head's UV under it."""
    fu, mats = [], []
    for f, m in zip(part.faces, part.mats):
        c = cells.get(m)
        if c is None:
            raise KeyError(f"{part.name}: no atlas cell for material {m}")
        if isinstance(c, OnHead):
            fu.append(tuple(c.uv(part, i) for i in f))
            mats.append(c.material)
            continue
        uv, mat = (c if isinstance(c[0], (tuple, list)) else (c, material))
        fu.append(tuple(uv for _ in f))
        mats.append(mat)
    part.face_uvs = fu
    part.mats = mats
    return part


