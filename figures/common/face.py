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


def lid_line(w, y0, bend, thick, widen=1.0, full=1.0):
    """A closed eye drawn on the open eye's grid: a stroke along the line
    y0 + bend * x^2 (bend > 0: corners up, a calm closed eye; bend < 0: an
    arch, the laughing eye), as thick as `thick` in the middle with round
    ends. The columns keep the open eye's x (times widen), so the blend
    from an open eye moves each column straight down or up: the upper lid
    comes down, the lower lid comes up a little, and every in-between is a
    lens of the same eye (see eye_shapes). full < 1 keeps the stroke
    thicker along its length (its thickness goes as c ** full, c the round
    end's profile), so it reads at a small size without a heavier middle."""
    def fn(u, v):
        su = math.sin(u * math.pi / 2)
        x = w * widen * su
        c = math.sqrt(max(0.0, 1 - su * su))
        mid = y0 + bend * su * su
        return x, mid + thick * c ** full * v
    return fn


def squashed(w, h, lift=0.0, flat=0.0, top_k=1.0):
    """An open eye whose lower edge is pushed up by a cheek: lift raises
    the bottom (a fraction of h), flat makes it straighter (0: round,
    1: flat). The top keeps its arc (times top_k)."""
    def fn(u, v):
        su = math.sin(u * math.pi / 2)
        c = math.sqrt(max(0.0, 1 - su * su))
        x = w * su
        top = h * c * top_k
        bot = -h * c * (1 - flat) - h * flat * min(1.0, 2.2 * c) + h * lift * c
        return x, bot + (top - bot) * (v + 1) / 2
    return fn


def oval(W, H, cy, top_flat=0.45):
    """A round mouth whose top arc is flatter than its bottom."""
    def fn(u, v):
        su = math.sin(u * math.pi / 2)
        c = math.sqrt(max(0.0, 1 - su * su))
        x = W * su
        top = cy + H * (top_flat + (1 - top_flat) * c) * c ** 0.5
        bot = cy - H * c
        return x, bot + (top - bot) * (v + 1) / 2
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
               "lookUp", "lookDown", "lookLeft", "lookRight",
               "smile", "yawn")
# Face shape keys that are not VRM presets: each becomes a custom VRM
# expression of the same name (export.py). `smile` is the open-eyed smile
# (eyes pushed up from below, mouth corners up); `happy` stays the
# closed-eye laugh, meant at full weight. `yawn` (R3-02) is a real yawn:
# the eyes squeezed shut and a tall round open mouth; the wind-down clip
# eases it in and out (anim.SHARED_FACE).
CUSTOM = ("smile", "yawn")
# VRM overrides (blink, lookAt, mouth) of the custom expressions; the yawn's
# eyes are shut in the expression itself, so a blink must not add to them
CUSTOM_OVERRIDES = {"yawn": ("block", "none", "none")}

# The family face (the bee's): where the eyes and the mouth sit on a round
# chibi head, in FaceSpec's terms. Figures of the family start from it:
# FaceSpec(**{**FAMILY, "mouth_y": -24}). eye_x 19.5 keeps the far eye off
# the head's silhouette in a 35 degree view (R1-14).
FAMILY = dict(eye_x=19.5, eye_y=-4, eye_s=0.98, mouth_y=-24, mouth_s=0.86, gaze=(0.072, 0.053),
              blush_at=(15, -14), blush_r=0.15, blush_sy=0.6, lids=True)


class FaceSpec:
    """Where the face sits and how big it is, in the kit's terms."""

    def __init__(self, eye_x=23, eye_y=-4, eye_s=1.08, mouth_y=-25, mouth_s=0.85,
                 blush=True, eye_lift=0.012, gaze=(0.055, 0.045),
                 rim=0.0, blush_at=(14, -15), blush_r=0.14, blush_sy=0.6, lids=False):
        self.eye_x, self.eye_y, self.eye_s = eye_x, eye_y, eye_s
        # lids True: sad and angry lower a lid of the head's colour over an
        # open eye (lid_shapes) instead of cutting the eye, so a blink still
        # closes the eye under them (R1-17); the face then needs mats["lid"]
        self.lids = lids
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
        # blush_mesh False: no blush patch in the face mesh; the body texture
        # paints it as a soft tint instead (paint.blush), so the face needs
        # no see-through material
        self.blush_mesh = True

    @classmethod
    def family(cls, **over):
        """The family face (FAMILY) with a figure's own changes."""
        return cls(**{**FAMILY, **over})


# Closed eyes (R2-01): the closed keys (blinks, the laugh) lie this much
# further off the head than the open eye (kit units, about 0.6 mm), so a
# thin stroke never dips into the head between its vertices and breaks into
# dashes at a slant; the highlights hide just under them (highlight_shapes).
CLOSED_LIFT = 0.002
CLOSED_KEYS = ("blinkLeft", "blinkRight", "happy", "yawn")
# columns of an eye's grid (and its lid and rim): enough that a closed
# stroke stays a clean arc at three-quarter view (R2-01)
EYE_NU = 24
# the mood lid lies this much above the open eye: over the highlights
# (eye_lift + 0.005) and the closed stroke, as flush as that allows (R2-02)
LID_LIFT = 0.006
# rows of an eye's grid: enough that the patch hugs the head
EYE_NV = 3

# R4-01: a blink always closes, whatever else is on. VRM adds expressions
# vertex by vertex, so a mood that moves the open eye (surprised, smile, a
# look) moves a blink's closed stroke as well and leaves a slit. Three more
# patches per eye (blink_layers) make the closed eye independent of them:
# - the blink stroke (dark): at rest a hairline on the stroke's middle line
#   under the open eye; the blink widens it into the closed stroke;
# - the blink lids (the head's colour, one above and one below the
#   stroke): at rest sunk in the head right where they close; the blink
#   lifts them out over the eye, so whatever the moods left of the open eye
#   is covered, and the stroke alone shows.
# Under the blink alone the lids stay under the closing eye until about
# 85 %, so the in-betweens are the same narrowing lens as before (R1-01). The three follow only the eye's translation (the looks,
# surprised's raise, the smile's lift), so a look added onto a blink moves
# the closed eye whole. The VRM blinks also blend look-at out (export.py).
BLINK_STROKE_LIFT = (-0.005, 0.004)  # at rest under the open eye; closed over its own closed stroke (CLOSED_LIFT)
BLINK_STROKE_ROWS = 2  # so its middle does not chord below the eye's own stroke
# the blink lids: over the mood lid (both are the head's colour), so a
# figure's lashes that ride on the closed eye must lie higher still
BLINK_LID_LIFT = 0.0075
# where the blink lids wait: this far inside the head (kit units, about
# 9 mm), so they come out over the eye only late in a blink (about 85 %)
BLINK_LID_SINK = -0.03
BLINK_LID_COVER = (0.40, 0.65)  # how far the closed lids reach beyond the stroke (of h): upper, lower
BLINK_LID_EXT = 0.45            # and past the stroke's ends (of w)
# rows of the lids (upper, lower), so their normals follow the head and they
# shade as the head does, and the step through the eye's columns
BLINK_LID_ROWS = (2, 3)
BLINK_LID_STEP = 2


# the lid lines of the moods: y of the upper lid at x, in the eye's frame
def ANGRY_CUT(x, side, s=1.0):
    return 0.035 + 0.55 * (x * side)


def SAD_CUT(x, side, s=1.0):
    return 0.05 - 0.5 * (x * side)


# relaxed (R3-15): the mood lid lowered to this curve (of h, x of the lid's
# half width): a soft arch over the eye's lower half, high in the middle and
# down at the corners, so it reads as content and drowsy, not a flat,
# bored half-lid; the lower lid pushed up a little by the cheek
RELAXED_LID = (0.26, 0.42)
RELAXED_EYE = (1.02, 0.20, 0.30)  # width, cheek lift (of h), flatness of the lower lid


# surprised (R3-15): the eye this much wider and taller, and raised by this
# part of its half height (the upper lid goes up with it), so it reads as
# wide-eyed, not just a little larger: about a quarter bigger
SURPRISED = (1.25, 1.3, 0.2)
# the open-eyed smile's eye: width, how far the cheek lifts the lower lid
# (of h), how flat it makes it, the top's height (of h)
SMILE_EYE = (1.02, 0.26, 0.45, 1.08)


def lid_shapes(spec, side, size):
    """The lid over one eye, per key: a band of the head's colour from the
    lid line (its lower edge, v = -1) up past the eye's top (v = +1). At
    rest it is a hairline just above the eye; sad and angry bring its edge
    down to their lid lines. It follows the eye where the eye grows or
    moves (surprised, the four looks), so it never crosses an open eye. It
    moves no eye vertex, so a blink adds cleanly. Its colour is the head's
    under it: the figure gives it the head's UVs (uv.OnHead), R2-02."""
    w, h = size["w"], size["h"]
    W = w * 1.18
    margin = 0.012 * spec.eye_s
    gx, gy = spec.gaze

    def make(cut, sx=1.0, sy=1.0, dx=0.0, dy=0.0):
        def top(x):
            q = min(1.0, abs(x) / (W * sx))
            return h * sy * math.sqrt(max(0.0, 1 - q * q)) + margin + 0.25 * h * sy * q * q

        def fn(u, v):
            su = math.sin(u * math.pi / 2)
            x = W * sx * su
            t = top(x)
            edge = t - 0.002 if cut is None else max(-h * 0.85, min(t - 0.002, cut(x)))
            return x + dx, edge + (t - edge) * (v + 1) / 2 + dy
        return fn
    ra, rb = RELAXED_LID
    return {"neutral": make(None),
            "sad": make(lambda x: SAD_CUT(x, side)),
            "angry": make(lambda x: ANGRY_CUT(x, side)),
            "relaxed": make(lambda x: h * (ra - rb * (x / W) ** 2)),
            "surprised": make(None, SURPRISED[0], SURPRISED[1], dy=SURPRISED[2] * h),
            "smile": make(None, SMILE_EYE[0], SMILE_EYE[3]),
            "lookLeft": make(None, dx=gx), "lookRight": make(None, dx=-gx),
            "lookUp": make(None, dy=gy), "lookDown": make(None, dy=-gy)}


def eye_shapes(spec, side):
    """2D shapes of one eye (side +1 = the figure's left eye) per key."""
    s = spec.eye_s
    w, h = 0.13 * s, 0.19 * s
    gx, gy = spec.gaze
    # Closed eyes are lids on the open eye's columns (lid_line): the blend
    # from open is a lens that narrows, mostly from above, never a half disc.
    # Blink: a calm line low in the eye, corners a little up; 0.44 w thick
    # in the middle and full along its length (R2-01: at 0.18 w it broke up
    # at three-quarter and vanished at 64 px; this is a solid dark 2 px or
    # more with the head 64 px tall).
    closed_y, closed_bend = -0.42 * h, 0.30 * h
    closed = lid_line(w, closed_y, closed_bend, 0.44 * w, widen=1.06, full=0.6)
    # Laugh: an arch high in the eye; its in-betweens are the eye pushed up
    # from below by the cheek. 0.50 w thick, so it too reads at 64 px.
    happy_y, happy_bend = 0.30 * h, -0.78 * h
    happy = lid_line(w, happy_y, happy_bend, 0.50 * w, widen=1.08, full=0.6)
    # The yawn (R3-02): squeezed shut, a flatter arch across the middle of
    # the eye, as bold as the blink.
    yawn_y, yawn_bend = -0.10 * h, -0.26 * h
    yawn = lid_line(w, yawn_y, yawn_bend, 0.46 * w, widen=1.04, full=0.6)
    open_ = ellipse(w, h)
    if getattr(spec, "lids", False):
        angry = sad = open_  # the lid comes down instead (lid_shapes)
        # relaxed (R3-15): the mood lid comes down in a soft arch
        # (RELAXED_LID) and the cheek lifts the lower lid a little
        relaxed = squashed(w * RELAXED_EYE[0], h, lift=RELAXED_EYE[1], flat=RELAXED_EYE[2])
    else:
        angry = ellipse(w, h, cut=lambda x: ANGRY_CUT(x, side, s))
        sad = ellipse(w, h, cut=lambda x: SAD_CUT(x, side, s))
        # without lids: the upper lid lowered over the eye's top half,
        # curved (high in the middle, low at the corners)
        relaxed = ellipse(w, h * 0.92, cy=0.03 * h, cut=lambda x: 0.10 * h - 0.50 * h * (x / w) ** 2)
    sx, sy, sdy = SURPRISED
    surprised = ellipse(w * sx, h * sy, cy=sdy * h)
    # the open-eyed smile: the lower lid pushed up and straighter by the
    # cheek, the top lifted with it (SMILE_EYE), so a blink added onto the
    # smile still closes into a stroke 0.42 h thick, not a dash (R3-01)
    smile = squashed(w * SMILE_EYE[0], h, lift=SMILE_EYE[1], flat=SMILE_EYE[2], top_k=SMILE_EYE[3])
    S = {
        "neutral": open_, "happy": happy, "angry": angry, "sad": sad,
        "relaxed": relaxed, "surprised": surprised, "smile": smile, "yawn": yawn,
        "lookLeft": shifted(open_, gx, 0), "lookRight": shifted(open_, -gx, 0),
        "lookUp": shifted(open_, 0, gy), "lookDown": shifted(open_, 0, -gy),
    }
    S["blinkLeft" if side > 0 else "blinkRight"] = closed

    def stroke(y0, bend, widen):
        # the closed stroke's middle line: y at x in the eye's frame
        return lambda x: y0 + bend * min(1.0, (x / (w * widen)) ** 2)
    return S, dict(w=w, h=h, closed_y=closed_y, happy_y=happy_y,
                   lines={"blink": stroke(closed_y, closed_bend, 1.06), "happy": stroke(happy_y, happy_bend, 1.08),
                          "yawn": stroke(yawn_y, yawn_bend, 1.04)})


# R3-01: the highlights of a closing eye keep this much of their size and
# slide onto the closed stroke's middle line, so every in-between of a
# blink, the laugh or the yawn is an eye with its highlights; they pass
# under the dark (it lies CLOSED_LIFT higher) only at about 83 % closed,
# and the stroke then covers them. The blink's shrink to nothing (R4-01):
# a mood's highlights move by their own offsets (sad and angry drop them
# under the lid), and on the curved head that sum lifts them off it, over
# the blink lids; at no size they cannot show, and a mood's smaller ones
# (relaxed, smile) turn inside out and face away.
HIDE_K = {"happy": (1.0, 1.0), "yawn": (0.8, 0.9), "blink": (0.0, 0.0)}


def highlight_shapes(spec, side, size):
    """The two white highlights of one eye per key: (main, small)."""
    w, h = size["w"], size["h"]
    gx, gy = spec.gaze
    # 0.005 over the open eye (under the mood lid at LID_LIFT 0.006); a
    # figure whose big eyes' lid patch chords lower between its grid points
    # may set spec.highlight_lift lower, so the lid still covers them
    lift_on = spec.eye_lift + getattr(spec, "highlight_lift", 0.005)
    # just under the closed stroke (which lies CLOSED_LIFT higher than the
    # open eye): a closing highlight slides onto the stroke's middle and
    # drops under the dark at about 83 % closed
    lift_off = spec.eye_lift + CLOSED_LIFT - 0.001
    main = (-w * 0.3, h * 0.38, w * 0.33)
    small = (w * 0.32, -h * 0.28, w * 0.15)
    closed_y = size.get("closed_y", -0.07 * spec.eye_s)
    happy_y = size.get("happy_y", 0.07 * spec.eye_s)
    lines = size.get("lines") or {}

    def hide(c, key, is_main, fallback_y):
        # onto the stroke's middle line, a little towards the eye's middle
        # (where the stroke is thickest), keeping HIDE_K of the size; a
        # figure's own eye_fn without `lines` gets the old shrink to nothing
        x = c[0] * 0.85
        if key in lines:
            k = HIDE_K.get(key, (0.0, 0.0))[0 if is_main else 1]
            return ((x, lines[key](x), c[2] * k), lift_off)
        return ((c[0] * 0.8, fallback_y, 0.0), lift_off)

    def keep(c, dx=0.0, dy=0.0, k=1.0):
        return ((c[0] + dx, c[1] + dy, c[2] * k), None)

    sx, sy, sdy = SURPRISED
    out = []
    for c, is_main in ((main, True), (small, False)):
        S = {
            "neutral": keep(c),
            "happy": hide(c, "happy", is_main, happy_y - (0.25 * h if not is_main else 0.0)),
            "yawn": hide(c, "yawn", is_main, 0.0),
            # moods that do not block blinking keep the highlights' size: with
            # a smaller mood size a blink on top would shrink them past nothing
            "angry": keep(c, dy=-0.115 if is_main else 0.0),
            "sad": keep(c, dy=-0.09 if is_main else 0.0),
            # under the relaxed lid's arch (RELAXED_LID), in the eye's lower half
            # (their size kept: a blink on top shrinks them to nothing, HIDE_K)
            "relaxed": keep(c, dy=-0.45 * h if is_main else 0.10 * h),
            # bigger highlights in the bigger, higher eye (R3-15)
            "surprised": keep(c, dx=c[0] * (sx - 1), dy=c[1] * (sy - 1) + sdy * h, k=1.35),
            "smile": keep(c, dy=-0.02 * h if is_main else 0.10 * h),
            "lookLeft": keep(c, dx=gx), "lookRight": keep(c, dx=-gx),
            "lookUp": keep(c, dy=gy), "lookDown": keep(c, dy=-gy),
        }
        S["blinkLeft" if side > 0 else "blinkRight"] = hide(c, "blink", is_main, closed_y)
        out.append((S, lift_on))
    return out


# The tongue of a mouth that shows none (sad, angry, relaxed) lies this far
# under the mouth (kit units, relative to it), as a small ellipse inside
# that mouth: a blend towards it keeps a visible, shrinking tongue until
# about 80 % of the way, so an open mouth in between is never a plain dark
# bar (R3-01). (It was 0.004 under, with no size: gone by halfway.)
TONGUE_OFF_LIFT = -0.0008


def mouth_shapes(spec):
    """2D shapes of the mouth and the tongue per key."""
    s = spec.mouth_s
    W, H, top = 0.13 * s, 0.15 * s, 0.04 * s
    # The visemes add onto any mood's mouth (VRM mouth override "none"), so
    # each only opens the neutral mouth (taller, wider or rounder) and never
    # closes it: a viseme lower than neutral would turn a thin sad or relaxed
    # line inside out.
    M = {
        "neutral": ("d", dict(W=W, H=H, top=top)),
        "aa": ("d", dict(W=W * 1.15, H=H * 1.75, top=top * 1.4)),
        "ih": ("d", dict(W=W * 1.32, H=H * 1.06, top=top * 1.05, curve=0.012)),
        "ou": ("o", dict(W=W * 0.55, H=H * 0.66, cy=-0.02)),
        "ee": ("d", dict(W=W * 1.38, H=H * 1.22, top=top * 1.1, curve=0.03)),
        "oh": ("o", dict(W=W * 0.85, H=H * 0.95, cy=-0.035)),
        "happy": ("d", dict(W=W * 1.35, H=H * 1.25, top=top * 1.2, curve=0.045)),
        "smile": ("d", dict(W=W * 1.22, H=H * 1.0, top=top * 1.1, curve=0.04)),
        # a small pout, flat below and round above: speech opens it downwards
        "sad": ("shout", dict(W=W * 1.0, H=H * 0.34, bottom=-0.035, droop=0.03)),
        "angry": ("shout", dict(W=W * 1.05, H=H * 0.55, bottom=-0.07, droop=0.03)),
        # a tall O under the wide eyes (R3-15)
        "surprised": ("o", dict(W=W * 0.78, H=H * 0.95, cy=-0.07)),
        # a soft closed smile (R3-15), about the neutral mouth's width
        "relaxed": ("arc", dict(R=0.17, span=math.pi * 0.46, thick=0.018,
                                mid=-0.03, up=False)),
        # the yawn (R3-02): a tall round mouth, about 0.75 times as wide as
        # aa and 1.5 times as tall (the head tips back during it)
        "yawn": ("o", dict(W=W * 0.86, H=H * 1.32, cy=-0.125)),
    }
    shapes, tongue = {}, {}
    hide_lift = 0.009
    for key, (kind, p) in M.items():
        if kind == "d":
            shapes[key] = mouth_d(p["W"], p["H"], p["top"], p.get("curve", 0.0))
            tongue[key] = ((0.0, p["top"] - p["H"] * 0.7, 1.0), dict(rx=0.52 * p["W"], ry=0.27 * p["H"]))
        elif kind == "o":
            # an O with a flatter top, so on a mood's arched mouth it opens
            # round instead of rising to a point
            shapes[key] = oval(p["W"], p["H"], p["cy"])
            tongue[key] = ((0.0, p["cy"] - p["H"] * 0.55, 1.0), dict(rx=0.5 * p["W"], ry=0.3 * p["H"]))
        elif kind == "shout":
            shapes[key] = mouth_shout(p["W"], p["H"], p["bottom"], p["droop"])
            # hidden under the mouth, low in it (TONGUE_OFF_LIFT)
            tongue[key] = ((0.0, p["bottom"] + 0.30 * p["H"], 0.0), dict(rx=0.30 * p["W"], ry=0.16 * p["H"]))
        else:
            shapes[key] = arc(p["R"], p["span"], p["thick"], p["mid"], p["up"])
            tongue[key] = ((0.0, p["mid"], 0.0), dict(rx=0.025, ry=0.35 * p["thick"]))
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


def strip_patch(head, fr, shapes, lift, base="neutral", nv=1):
    """A strip of quads between two rows of points, nv rows of quads high.
    shapes maps a key name to (columns, lift or None), columns a list of
    ((x, y) of the lower row, (x, y) of the upper row), the same length for
    every key. Returns verts, faces and per-key verts, as grid_patch."""
    n = len(shapes[base][0])
    r = nv + 1
    faces = [(i * r + j, (i + 1) * r + j, (i + 1) * r + j + 1, i * r + j + 1) for i in range(n - 1) for j in range(nv)]

    def make(spec):
        cols, lf = spec
        lf = lift if lf is None else lf
        return [head.place(fr, lo[0] + (hi[0] - lo[0]) * j / nv, lo[1] + (hi[1] - lo[1]) * j / nv, lf)
                for lo, hi in cols for j in range(r)]

    out = {name: make(spec) for name, spec in shapes.items()}
    return out.pop(base), faces, out


def blink_layers(head, fr, spec, side, S, size):
    """The blink stroke and the two blink lids of one eye (R4-01; see
    BLINK_STROKE_LIFT): [(verts, faces, keys, what)], what being "stroke"
    or "lid". S: the eye's shapes per key (filled), size: eye_shapes' size.
    Empty if the eye has no blink of its own side."""
    kb = "blinkLeft" if side > 0 else "blinkRight"
    if kb not in S:
        return []
    closed, neutral = S[kb], S["neutral"]
    us = [-1 + 2 * i / EYE_NU for i in range(EYE_NU + 1)]
    w = size.get("w") or max(abs(neutral(u, 0.0)[0]) for u in us)
    h = size.get("h") or max(neutral(u, 1.0)[1] for u in us)
    c0 = neutral(0.0, 0.0)
    shift = {}
    for k, fn in S.items():
        c = fn(0.0, 0.0)
        shift[k] = (0.0, 0.0) if k in CLOSED_KEYS or k == "neutral" else (c[0] - c0[0], c[1] - c0[1])
    moods = [k for k in S if k not in CLOSED_KEYS]
    # how far beyond the stroke the lids reach when closed: past whatever a
    # mood added onto the open eye's edge (surprised's growth, the cheek's lift)
    rise = max(S[k](u, 1.0)[1] - neutral(u, 1.0)[1] - shift[k][1] for k in moods for u in us)
    drop = max(neutral(u, -1.0)[1] - S[k](u, -1.0)[1] + shift[k][1] for k in moods for u in us)
    up = max(BLINK_LID_COVER[0] * h, rise + 0.15 * h)
    down = max(BLINK_LID_COVER[1] * h, drop + 0.2 * h)
    ends = (closed(-1.0, 0.0), closed(1.0, 0.0))
    # every other column of the eye: the lids' edges are chords of two of
    # the stroke's, too small to see
    ul = us[::BLINK_LID_STEP]
    xs = [ends[0][0] - BLINK_LID_EXT * w] + [closed(u, 1.0)[0] for u in ul] + [ends[1][0] + BLINK_LID_EXT * w]
    upper_edge = [ends[0]] + [closed(u, 1.0) for u in ul] + [ends[1]]
    lower_edge = [ends[0]] + [closed(u, -1.0) for u in ul] + [ends[1]]
    lower_edge = [(xs[i], p[1]) for i, p in enumerate(lower_edge)]
    upper_edge = [(xs[i], p[1]) for i, p in enumerate(upper_edge)]

    def moved(cols, k):
        dx, dy = shift[k]
        return [((a[0] + dx, a[1] + dy), (b[0] + dx, b[1] + dy)) for a, b in cols]

    # the lids wait where they close, sunk in the head (BLINK_LID_SINK), and
    # the blink only lifts them out: they never slide across the head, so
    # an in-between does not cut a chord through it, and a mood added onto
    # the blink cannot lift them off their place
    lid_up = [((x, y), (x, y + up)) for x, y in upper_edge]
    lid_lo = [((x, y - down), (x, y)) for x, y in lower_edge]
    lift_lid = spec.eye_lift + BLINK_LID_LIFT
    out = []
    for shut, nv in ((lid_up, BLINK_LID_ROWS[0]), (lid_lo, BLINK_LID_ROWS[1])):
        shapes = {k: ((shut, lift_lid) if k == kb else (moved(shut, k), BLINK_LID_SINK)) for k in S}
        out.append(strip_patch(head, fr, shapes, lift_lid, nv=nv) + ("lid",))

    # the stroke: at rest a hairline on its middle line, a little shorter
    # than the open eye so its ends stay under it
    def stroke_rest(k):
        dx, dy = shift[k]

        def fn(u, v):
            x, y = closed(u, 0.0)
            return 0.85 * x + dx, y + 0.001 * v + dy
        return fn
    lo, hi = BLINK_STROKE_LIFT
    shapes = {k: ((closed, spec.eye_lift + hi) if k == kb else (stroke_rest(k), None)) for k in S}
    out.append(grid_patch(head, fr, shapes, spec.eye_lift + lo, nu=EYE_NU, nv=BLINK_STROKE_ROWS) + ("stroke",))
    return out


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

    # the face's patches float a few mm off the head; a renderer with cast
    # shadows (EEVEE) would draw a dark line round each, which the target
    # renderer (no cast shadows, rendering.md) never shows
    part.info["no_shadow"] = True

    for side in (1, -1):
        fr = head.frame(side * spec.eye_x, spec.eye_y)
        S, size = eye_fn(spec, side)
        own = set(S)  # the keys this eye has a shape for (a blink closes only its own side)

        def closed_lift(k, lift):
            return lift + CLOSED_LIFT if k in CLOSED_KEYS and k in own else None
        S = fill(S)
        base, faces, kv = grid_patch(head, fr, {k: (v, closed_lift(k, spec.eye_lift)) for k, v in S.items()},
                                     spec.eye_lift, nu=EYE_NU, nv=EYE_NV)
        part.add(base, faces, mats["dark"], kv)
        if spec.rim > 0 and "rim" in mats:
            R = {k: (rim_shape(v, spec.rim), closed_lift(k, spec.eye_lift - 0.004)) for k, v in S.items()}
            base, faces, kv = grid_patch(head, fr, R, spec.eye_lift - 0.004, nu=EYE_NU, nv=EYE_NV)
            part.add(base, faces, mats["rim"], kv)
        for HS, lift in highlight_fn(spec, side, size):
            HS = fill(HS)
            base, faces, kv = ring_patch(head, fr, HS, lift, n=14, rings=2)
            part.add(base, faces, mats["light"], kv)
        # R4-01: the blink closes whatever else is on (blink_layers); the
        # lids need the head's colour, so only a face with mood lids has them
        kb = "blinkLeft" if side > 0 else "blinkRight"
        for verts, faces, kv, what in (blink_layers(head, fr, spec, side, S, size) if kb in own else []):
            if what == "stroke":
                part.add(verts, faces, mats["dark"], kv)
            elif getattr(spec, "lids", False):
                mat = f"{mats.get('lid', 'lid')}.{'L' if side > 0 else 'R'}"
                off = part.add(verts, faces, mat, kv)
                # their colour: the head's under them where they lie closed (uv.OnHead)
                part.uv_keys = getattr(part, "uv_keys", []) + [(off, off + len(verts), (kb,))]
        if getattr(spec, "lids", False):
            # over the eye and its highlights, in the head's colour: material
            # mats["lid"] + ".L" / ".R" (the figure points each at the head's
            # colour round that eye, e.g. uv.by_material)
            LS = fill(lid_shapes(spec, side, size))
            base, faces, kv = grid_patch(head, fr, {k: (v, None) for k, v in LS.items()}, spec.eye_lift + LID_LIFT,
                                         nu=EYE_NU, nv=2)
            part.add(base, faces, f"{mats.get('lid', 'lid')}.{'L' if side > 0 else 'R'}", kv)

    fr = head.frame(0, spec.mouth_y)
    mshapes, tongue, hide_lift = mouth_fn(spec)
    mouth_lift = spec.eye_lift + 0.002
    base, faces, kv = grid_patch(head, fr, {k: (v, None) for k, v in fill(mshapes).items()}, mouth_lift, nu=14, nv=6)
    part.add(base, faces, mats.get("mouth", mats["dark"]), kv)

    T = fill(tongue)

    def tongue_shape(spec_):
        (cx, cy, on), d = spec_
        if d is None:
            return ((cx, cy, 0.0), mouth_lift + TONGUE_OFF_LIFT)
        if not on:  # a small tongue hidden under the mouth (TONGUE_OFF_LIFT)
            return ((cx, cy, 0.0), mouth_lift + TONGUE_OFF_LIFT, d)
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

    if spec.blush and getattr(spec, "blush_mesh", True) and "blush" in mats:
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
