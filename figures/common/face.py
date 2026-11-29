"""A painted-on chibi face: eyes, mouth, tongue, highlights and blush as thin
patches lying on an ellipsoid head, with every expression as a shape key.

Each patch is a grid in a small 2D frame on the head's surface. A shape is a
function (u, v) -> (x, y) in that frame, with u and v in [-1, 1]; every shape
of one patch uses the same grid, so any two shapes blend vertex by vertex.
Each 2D point is projected onto the ellipsoid and lifted along its normal,
so all shapes and their blends stay on the surface: nothing sinks into the
head or floats off it when expressions mix.

The end columns of a grid (u = -1 and u = 1) are single vertices, so an
open eye can pinch into a closed arc without degenerate rest geometry.

Units are kit units; see geom.py.
"""

import math

from mathutils import Vector

from .geom import Part


class HeadSurface:
    """An ellipsoid head: centre c and radii r, in kit space."""

    def __init__(self, c, r):
        self.c = Vector(c)
        self.r = Vector(r)

    def surface(self, d):
        d = Vector(d)
        k = math.sqrt((d.x / self.r.x) ** 2 + (d.y / self.r.y) ** 2 + (d.z / self.r.z) ** 2)
        return self.c + d / k

    def normal(self, q):
        p = q - self.c
        return Vector((p.x / self.r.x ** 2, p.y / self.r.y ** 2, p.z / self.r.z ** 2)).normalized()

    def frame(self, yaw, pitch):
        """Surface point and tangent frame seen from the centre at yaw/pitch
        degrees (yaw towards the figure's left, pitch up)."""
        y, p = math.radians(yaw), math.radians(pitch)
        d = Vector((math.sin(y) * math.cos(p), math.sin(p), math.cos(y) * math.cos(p)))
        s = self.surface(d)
        n = self.normal(s)
        t1 = Vector((0, 1, 0)).cross(n).normalized()
        t2 = n.cross(t1).normalized()
        return s, t1, t2

    def place(self, fr, x, y, lift):
        s, t1, t2 = fr
        q = self.surface(s + t1 * x + t2 * y - self.c)
        return tuple(q + self.normal(q) * lift)


class GaugeHead(HeadSurface):
    """A head that is not an ellipsoid: any surface that every ray from the
    centre c meets once, given by a gauge (see geom.superquadric_gauge and
    geom.star_surface, which builds the matching mesh). r is kept for the
    rough size only."""

    def __init__(self, c, r, gauge):
        super().__init__(c, r)
        self.gauge = gauge

    def surface(self, d):
        d = Vector(d)
        return self.c + d / self.gauge(d)

    def normal(self, q):
        p = Vector(q) - self.c
        e = 1e-4
        g = Vector([(self.gauge(p + Vector(ax) * e) - self.gauge(p - Vector(ax) * e)) / (2 * e)
                    for ax in ((1, 0, 0), (0, 1, 0), (0, 0, 1))])
        return g.normalized()


# --------------------------------------------------------------------------
# 2D shapes. Each returns fn(u, v) -> (x, y); v = +1 is the top edge.


def ellipse(w, h, cx=0.0, cy=0.0, cut=None):
    """An ellipse of radii w, h. cut(x) lowers the top edge to a lid line."""
    def fn(u, v):
        su = math.sin(u * math.pi / 2)
        x = cx + w * su
        half = h * math.sqrt(max(0.0, 1 - su * su))
        bot, top = cy - half, cy + half
        if cut is not None:
            top = max(bot + 0.15 * (top - bot), min(top, cut(x)))
        return x, bot + (top - bot) * (v + 1) / 2
    return fn


def arc(R, span, thick, mid, up, cx=0.0):
    """A curved stroke with round ends. up=False: a U (closed eye, smile line),
    up=True: an arch (happy eye, frown line). mid is the y of its middle."""
    def fn(u, v):
        ph = u * span / 2
        t = thick * math.sqrt(max(0.0, 1 - u * u)) * v
        if up:
            c = (cx + R * math.sin(ph), mid - R * (1 - math.cos(ph)))
            n = (math.sin(ph), math.cos(ph))
            return c[0] + n[0] * t, c[1] + n[1] * t
        c = (cx + R * math.sin(ph), mid + R * (1 - math.cos(ph)))
        n = (-math.sin(ph), math.cos(ph))
        return c[0] + n[0] * t, c[1] + n[1] * t
    return fn


def mouth_d(W, H, top, curve=0.0):
    """An open mouth with a flat (or smiling, curve > 0) top and a round bottom."""
    def fn(u, v):
        su = math.sin(u * math.pi / 2)
        x = W * su
        t = top + curve * su * su
        b = t - H * math.sqrt(max(0.0, 1 - su * su))
        return x, b + (t - b) * (v + 1) / 2
    return fn


def mouth_shout(W, H, bottom, droop=0.0):
    """An open mouth with a flat bottom and a round top, corners drooping."""
    def fn(u, v):
        su = math.sin(u * math.pi / 2)
        x = W * su
        b = bottom - droop * su * su
        t = b + H * math.sqrt(max(0.0, 1 - su * su))
        return x, b + (t - b) * (v + 1) / 2
    return fn


def shifted(fn, dx, dy):
    def g(u, v):
        x, y = fn(u, v)
        return x + dx, y + dy
    return g


def dot_shape(cx, cy, r):
    """A filled circle for the ring patch below (highlights)."""
    return (cx, cy, r)


# --------------------------------------------------------------------------
# Patches


def grid_patch(head, fr, shapes, lift, nu=12, nv=6, base="neutral"):
    """A grid patch. shapes maps a key name to (shape fn, lift or None).
    Returns verts, faces and per-key verts (kit space)."""
    cols = []
    layout = []  # (u, v) per vertex
    for i in range(nu + 1):
        u = -1 + 2 * i / nu
        col = []
        if i in (0, nu):
            layout.append((u, 0.0))
            idx = len(layout) - 1
            col = [idx] * (nv + 1)
        else:
            for j in range(nv + 1):
                layout.append((u, -1 + 2 * j / nv))
                col.append(len(layout) - 1)
        cols.append(col)
    faces = []
    for i in range(nu):
        for j in range(nv):
            q = [cols[i][j], cols[i + 1][j], cols[i + 1][j + 1], cols[i][j + 1]]
            f = []
            for x in q:
                if x not in f:
                    f.append(x)
            if len(f) >= 3:
                faces.append(tuple(f))

    def make(spec):
        fn, lf = spec
        return [head.place(fr, *fn(u, v), lift if lf is None else lf) for (u, v) in layout]

    out = {name: make(spec) for name, spec in shapes.items()}
    return out.pop(base), faces, out


def ring_patch(head, fr, shapes, lift, n=16, rings=3, base="neutral", sx=1.0, sy=1.0):
    """A round patch (highlight, blush). shapes maps a key name to
    ((cx, cy, r), lift or None)."""
    layout = [(0.0, 0.0)]
    for k in range(1, rings + 1):
        for i in range(n):
            a = math.tau * i / n
            layout.append((k / rings * math.cos(a), k / rings * math.sin(a)))
    faces = [(0, 1 + i, 1 + (i + 1) % n) for i in range(n)]
    for k in range(rings - 1):
        for i in range(n):
            a = 1 + k * n + i
            b = 1 + k * n + (i + 1) % n
            faces.append((a, a + n, b + n, b))

    def make(spec):
        (cx, cy, r), lf = spec
        return [head.place(fr, cx + u * r * sx, cy + v * r * sy, lift if lf is None else lf) for (u, v) in layout]

    out = {name: make(spec) for name, spec in shapes.items()}
    return out.pop(base), faces, out


# --------------------------------------------------------------------------
# The face of a chibi, as data


EXPRESSIONS = ("happy", "angry", "sad", "relaxed", "surprised",
               "aa", "ih", "ou", "ee", "oh",
               "blinkLeft", "blinkRight",
               "lookUp", "lookDown", "lookLeft", "lookRight")


class FaceSpec:
    """Where the face sits and how big it is, in the kit's terms."""

    def __init__(self, eye_x=23, eye_y=-4, eye_s=1.08, mouth_y=-25, mouth_s=0.85,
                 blush=True, eye_lift=0.012, gaze=(0.055, 0.045),
                 rim=0.0, blush_at=(14, -15), blush_r=0.14, blush_sy=0.6):
        self.eye_x, self.eye_y, self.eye_s = eye_x, eye_y, eye_s
        self.mouth_y, self.mouth_s = mouth_y, mouth_s
        self.blush = blush
        self.eye_lift = eye_lift
        self.gaze = gaze
        # rim > 0: a ring of that width round each eye, in its own material
        # (mats["rim"]), following every eye shape; it reads a dark eye on a
        # dark head
        self.rim = rim
        # blush: offset in degrees from the eye, radius, and squash
        self.blush_at, self.blush_r, self.blush_sy = blush_at, blush_r, blush_sy


def eye_shapes(spec, side):
    """2D shapes of one eye (side +1 = the figure's left eye) per key."""
    s = spec.eye_s
    w, h = 0.13 * s, 0.19 * s
    gx, gy = spec.gaze
    closed = arc(0.12 * s, math.pi * 0.8, 0.03 * s, -0.07 * s, up=False)
    happy = arc(0.12 * s, math.pi * 0.8, 0.03 * s, 0.07 * s, up=True)
    open_ = ellipse(w, h)
    angry = ellipse(w, h, cut=lambda x: 0.035 + 0.55 * (x * side))
    sad = ellipse(w, h, cut=lambda x: 0.05 - 0.5 * (x * side))
    relaxed = ellipse(w, h * 0.98, cut=lambda x: -0.005 - 0.6 * x * x)
    surprised = ellipse(w * 1.12, h * 1.1)
    S = {
        "neutral": open_, "happy": happy, "angry": angry, "sad": sad,
        "relaxed": relaxed, "surprised": surprised,
        "lookLeft": shifted(open_, gx, 0), "lookRight": shifted(open_, -gx, 0),
        "lookUp": shifted(open_, 0, gy), "lookDown": shifted(open_, 0, -gy),
    }
    S["blinkLeft" if side > 0 else "blinkRight"] = closed
    return S, dict(w=w, h=h)


def highlight_shapes(spec, side, size):
    """The two white highlights of one eye per key: (main, small)."""
    w, h = size["w"], size["h"]
    gx, gy = spec.gaze
    lift_on = spec.eye_lift + 0.004
    lift_off = spec.eye_lift - 0.003
    main = (-w * 0.3, h * 0.38, w * 0.33)
    small = (w * 0.32, -h * 0.28, w * 0.15)

    def hide(at):
        return ((at[0], at[1], 0.0), lift_off)

    def keep(c, dx=0.0, dy=0.0, k=1.0):
        return ((c[0] + dx, c[1] + dy, c[2] * k), None)

    out = []
    for c, is_main in ((main, True), (small, False)):
        S = {
            "neutral": keep(c),
            "happy": hide((0, 0.07 * spec.eye_s)),
            "angry": keep(c, dy=-0.115 if is_main else 0.0, k=0.7),
            "sad": keep(c, dy=-0.09 if is_main else 0.0, k=0.75),
            "relaxed": keep(c, dy=-0.12 if is_main else 0.0, k=0.7) if is_main else hide((c[0], c[1])),
            "surprised": keep(c, k=1.2),
            "lookLeft": keep(c, dx=gx), "lookRight": keep(c, dx=-gx),
            "lookUp": keep(c, dy=gy), "lookDown": keep(c, dy=-gy),
        }
        S["blinkLeft" if side > 0 else "blinkRight"] = hide((0, -0.07 * spec.eye_s))
        out.append((S, lift_on))
    return out


def mouth_shapes(spec):
    """2D shapes of the mouth and the tongue per key."""
    s = spec.mouth_s
    W, H, top = 0.13 * s, 0.15 * s, 0.04 * s
    M = {
        "neutral": ("d", dict(W=W, H=H, top=top)),
        "aa": ("d", dict(W=W * 1.15, H=H * 1.75, top=top * 1.4)),
        "ih": ("d", dict(W=W * 1.35, H=H * 0.5, top=top * 0.8, curve=0.012)),
        "ou": ("o", dict(W=W * 0.55, H=H * 0.62, cy=-0.02)),
        "ee": ("d", dict(W=W * 1.35, H=H * 0.78, top=top, curve=0.03)),
        "oh": ("o", dict(W=W * 0.85, H=H * 0.95, cy=-0.035)),
        "happy": ("d", dict(W=W * 1.35, H=H * 1.25, top=top * 1.2, curve=0.045)),
        "sad": ("arc", dict(R=0.1, span=math.pi * 0.6, thick=0.022, mid=-0.01, up=True)),
        "angry": ("shout", dict(W=W * 1.05, H=H * 0.55, bottom=-0.07, droop=0.03)),
        "surprised": ("o", dict(W=W * 0.62, H=H * 0.75, cy=-0.03)),
        "relaxed": ("arc", dict(R=0.09, span=math.pi * 0.6, thick=0.02, mid=-0.02, up=False)),
    }
    shapes, tongue = {}, {}
    hide_lift = 0.009
    for key, (kind, p) in M.items():
        if kind == "d":
            shapes[key] = mouth_d(p["W"], p["H"], p["top"], p.get("curve", 0.0))
            tongue[key] = ((0.0, p["top"] - p["H"] * 0.7, 1.0), dict(rx=0.52 * p["W"], ry=0.27 * p["H"]))
        elif kind == "o":
            shapes[key] = ellipse(p["W"], p["H"], cy=p["cy"])
            tongue[key] = ((0.0, p["cy"] - p["H"] * 0.55, 1.0), dict(rx=0.5 * p["W"], ry=0.3 * p["H"]))
        elif kind == "shout":
            shapes[key] = mouth_shout(p["W"], p["H"], p["bottom"], p["droop"])
            tongue[key] = ((0.0, p["bottom"] + 0.01, 0.0), None)
        else:
            shapes[key] = arc(p["R"], p["span"], p["thick"], p["mid"], p["up"])
            tongue[key] = ((0.0, p["mid"], 0.0), None)
    return shapes, tongue, hide_lift


def rim_shape(fn, d):
    """The outline of a grid shape grown by d all round, on the same grid:
    each column is stretched about its middle row, and the end columns are
    pushed out along the stroke. Works for open eyes and closed arcs alike."""
    def g(u, v):
        cx, cy = fn(u, 0.0)
        px, py = fn(u, v)
        tx, ty = fn(u, 1.0)
        half = math.hypot(tx - cx, ty - cy)
        if half > 1e-6:
            k = (half + d) / half
            px, py = cx + (px - cx) * k, cy + (py - cy) * k
        e = 0.02
        ax, ay = fn(max(-1.0, u - e), 0.0)
        bx, by = fn(min(1.0, u + e), 0.0)
        tl = math.hypot(bx - ax, by - ay)
        if tl > 1e-9:
            w = d * math.copysign(abs(u) ** 3, u)
            px, py = px + (bx - ax) / tl * w, py + (by - ay) / tl * w
        return px, py
    return g


def build_face(head, spec, mats, bone="head", eye_fn=None, mouth_fn=None, highlight_fn=None):
    """The face as one Part with a shape key per expression and gaze
    direction. mats names the materials: dark (eyes, mouth), light
    (highlights), tongue and blush; optionally mouth (else dark) and rim
    (used when spec.rim > 0). eye_fn, mouth_fn and highlight_fn replace
    eye_shapes, mouth_shapes and highlight_shapes for a figure's own face;
    they take the same arguments and return the same forms."""
    eye_fn = eye_fn or eye_shapes
    mouth_fn = mouth_fn or mouth_shapes
    highlight_fn = highlight_fn or highlight_shapes
    part = Part("face", bone=bone)
    keys = list(EXPRESSIONS)

    def fill(shapes, base_name="neutral"):
        return {k: shapes.get(k, shapes[base_name]) for k in ["neutral"] + keys}

    for side in (1, -1):
        fr = head.frame(side * spec.eye_x, spec.eye_y)
        S, size = eye_fn(spec, side)
        S = fill(S)
        base, faces, kv = grid_patch(head, fr, {k: (v, None) for k, v in S.items()}, spec.eye_lift, nu=14, nv=6)
        part.add(base, faces, mats["dark"], kv)
        if spec.rim > 0 and "rim" in mats:
            R = {k: (rim_shape(v, spec.rim), None) for k, v in S.items()}
            base, faces, kv = grid_patch(head, fr, R, spec.eye_lift - 0.004, nu=14, nv=6)
            part.add(base, faces, mats["rim"], kv)
        for HS, lift in highlight_fn(spec, side, size):
            HS = fill(HS)
            base, faces, kv = ring_patch(head, fr, HS, lift, n=14, rings=2)
            part.add(base, faces, mats["light"], kv)

    fr = head.frame(0, spec.mouth_y)
    mshapes, tongue, hide_lift = mouth_fn(spec)
    mouth_lift = spec.eye_lift + 0.002
    base, faces, kv = grid_patch(head, fr, {k: (v, None) for k, v in fill(mshapes).items()}, mouth_lift, nu=14, nv=6)
    part.add(base, faces, mats.get("mouth", mats["dark"]), kv)

    T = fill(tongue)

    def tongue_shape(spec_):
        (cx, cy, on), d = spec_
        if not on or d is None:
            return ((cx, cy, 0.0), mouth_lift - 0.004)
        return ((cx, cy, 1.0), mouth_lift + 0.003, d)

    layout_shapes = {}
    for k, v in T.items():
        t = tongue_shape(v)
        if len(t) == 3:
            (cx, cy, _), lf, d = t
            layout_shapes[k] = (cx, cy, d["rx"], d["ry"], lf)
        else:
            (cx, cy, _), lf = t
            layout_shapes[k] = (cx, cy, 0.0, 0.0, lf)
    # tongue: an ellipse ring patch with its own radii per key
    n, rings = 12, 2
    layout = [(0.0, 0.0)]
    for kk in range(1, rings + 1):
        for i in range(n):
            a = math.tau * i / n
            layout.append((kk / rings * math.cos(a), kk / rings * math.sin(a)))
    tfaces = [(0, 1 + i, 1 + (i + 1) % n) for i in range(n)]
    for kk in range(rings - 1):
        for i in range(n):
            a = 1 + kk * n + i
            b = 1 + kk * n + (i + 1) % n
            tfaces.append((a, a + n, b + n, b))
    tv = {k: [head.place(fr, cx + u * rx, cy + v * ry, lf) for (u, v) in layout]
          for k, (cx, cy, rx, ry, lf) in layout_shapes.items()}
    part.add(tv.pop("neutral"), tfaces, mats["tongue"], tv)

    if spec.blush:
        for side in (1, -1):
            frb = head.frame(side * (spec.eye_x + spec.blush_at[0]), spec.eye_y + spec.blush_at[1])
            r = spec.blush_r * spec.eye_s
            base, faces, _ = ring_patch(head, frb, {"neutral": ((0, 0, r), None)}, spec.eye_lift - 0.002, n=16, rings=2,
                                        sy=spec.blush_sy)
            part.add(base, faces, mats["blush"])
    return part


def angular_patch(head, yaw, pitch, ru, rv, lift, n=40, rings=6):
    """A patch laid on the head seen from its centre: an ellipse ru by rv
    degrees round (yaw, pitch). Used for a face mask of another colour."""
    verts = []
    centre = (yaw, pitch)

    def at(du, dv):
        y, p = math.radians(centre[0] + du), math.radians(centre[1] + dv)
        d = Vector((math.sin(y) * math.cos(p), math.sin(p), math.cos(y) * math.cos(p)))
        q = head.surface(d)
        return tuple(q + head.normal(q) * lift)
    verts.append(at(0, 0))
    for k in range(1, rings + 1):
        f = k / rings
        for i in range(n):
            a = math.tau * i / n
            verts.append(at(math.cos(a) * ru * f, math.sin(a) * rv * f))
    faces = [(0, 1 + i, 1 + (i + 1) % n) for i in range(n)]
    for k in range(rings - 1):
        for i in range(n):
            a = 1 + k * n + i
            b = 1 + k * n + (i + 1) % n
            faces.append((a, a + n, b + n, b))
    return verts, faces
