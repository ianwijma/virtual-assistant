"""The butterfly's wings: outlines, the shared wing meshes' outline, the UV
layout, and one painted texture per wing pattern.

Every pattern uses the same four wing meshes and bones. A pattern's own
outline (a swallowtail's tails, a morpho's round wings) is cut out of its
texture's alpha; the mesh covers the union of all outlines, a little grown.

Coordinates are the concept's (docs/design/visual/examples/chibi-designs-4.js,
BF.upper / BF.lower and OUT): x out from the body, y up, the hinge at the
origin, before the wing is scaled and set on the body (see build.py).

One texture holds both wings of a pattern: the fore wing on the left, the
hind wing on the right. Left and right wings share it (mirrored geometry);
the sheet is one surface, so both faces show the pattern.
"""

import math
import os

import numpy as np

from common import geom as G
from common import texture as T
from common.texture import rgb, smoothstep

SIZE = 1024

# --------------------------------------------------------------------------
# Outlines (concept units)

FORE = {
    "std": [(0, 0), (.12, .4), (.42, .92), (.88, 1.34), (1.34, 1.56), (1.68, 1.5), (1.84, 1.2), (1.76, .8), (1.52, .42),
            (1.12, .16), (.55, .02)],
    "round": [(0, 0), (.15, .5), (.5, 1.05), (1.0, 1.42), (1.5, 1.52), (1.82, 1.32), (1.88, .92), (1.68, .5), (1.26, .18),
              (.6, .02)],
    "tailed": [(0, 0), (.1, .42), (.4, .95), (.9, 1.42), (1.45, 1.72), (1.92, 1.8), (1.9, 1.46), (1.64, .9), (1.3, .45),
               (.95, .16), (.5, .02)],
}


def _rot(pts, a, k=1.0):
    c, s = math.cos(a), math.sin(a)
    return [(k * (x * c - y * s), k * (x * s + y * c)) for x, y in pts]


# the tailed hind wing is smaller and turned further out in the concept (lowerScale .88, lowerTilt .5
# against .95 and .32); here every hind outline shares one frame, so it carries that difference itself
TAIL_TURN, TAIL_SCALE = 0.18, 0.88 / 0.95
HIND = {
    "std": [(0, 0), (.5, -.04), (1.0, -.2), (1.24, -.5), (1.16, -.86), (.86, -1.06), (.46, -1.02), (.16, -.72), (.02, -.34)],
    "round": [(0, 0), (.55, -.06), (1.0, -.28), (1.15, -.62), (.98, -.95), (.6, -1.05), (.25, -.82), (.04, -.4)],
    "tailed": _rot([(0, 0), (.5, -.05), (.95, -.22), (1.12, -.5), (1.02, -.8), (.9, -.94), (.92, -1.3), (.84, -1.52),
                    (.7, -1.38), (.64, -1.04), (.4, -.98), (.14, -.7), (.02, -.34)], TAIL_TURN, TAIL_SCALE),
}
ORIGIN = {"fore": (.1, .05), "hind": (.08, -.04)}
MARGIN = 0.035          # the mesh reaches this far past every outline
N_OUT = 240             # points on a smoothed outline


def tailed_hind(p):
    """A point given in the concept's tailed hind-wing frame, in the shared one."""
    return _rot([p], TAIL_TURN, TAIL_SCALE)[0]


def outline(which, name):
    pts = (FORE if which == "fore" else HIND)[name]
    return G.smooth_outline(pts, N_OUT)


def mesh_outlines(which):
    """The outlines the wing mesh must cover, grown by MARGIN."""
    names = FORE if which == "fore" else HIND
    return [G.inset(G.smooth_outline(names[n], 72), -MARGIN) for n in names]


def _bbox(which):
    P = [p for o in mesh_outlines(which) for p in o]
    pad = 0.02
    return (min(p[0] for p in P) - pad, min(p[1] for p in P) - pad, max(p[0] for p in P) + pad,
            max(p[1] for p in P) + pad)


def layout():
    """UV box and xy box of each wing in the texture (same aspect)."""
    out = {}
    for which, (u0, u1) in (("fore", (0.004, 0.622)), ("hind", (0.634, 0.996))):
        x0, y0, x1, y1 = _bbox(which)
        s = min((u1 - u0) / (x1 - x0), 0.992 / (y1 - y0))
        h = (y1 - y0) * s
        v0 = 0.5 - h / 2
        out[which] = ((u0, v0, u0 + (x1 - x0) * s, v0 + h), (x0, y0, x1, y1), s)
    return out


LAYOUT = None


def uv(which, p):
    global LAYOUT
    LAYOUT = LAYOUT or layout()
    uvb, xyb, _ = LAYOUT[which]
    return T.uv_of(p, uvb, xyb)


# --------------------------------------------------------------------------
# A wing being painted


class Wing:
    """Fields of one wing of one pattern over its region of the texture."""

    _cache = {}

    def __init__(self, which, shape, X, Y, px):
        self.which, self.shape = which, shape
        self.X, self.Y = X, Y
        self.aa = 1.1 / px                       # a soft edge of about a pixel
        self.px = px
        self.o = ORIGIN[which]
        key = (which, shape)
        if key not in Wing._cache:
            P = outline(which, shape)
            sd, s = T.polygon_sdf(X, Y, P, with_s=True)
            rf = T.radial_fraction(X, Y, P, self.o)
            Wing._cache[key] = dict(P=P, sd=sd, s=s, rf=rf, veins=None)
        c = Wing._cache[key]
        self.P, self.sd, self.s, self.rf = c["P"], c["sd"], c["s"], c["rf"]
        self.d = -self.sd                        # depth inside the outline
        self.r = np.hypot(X - self.o[0], Y - self.o[1])
        self.ang = np.arctan2(Y - self.o[1], X - self.o[0])
        self.cache = c
        # along the wing: 0 at the root, 1 at the point of the outline furthest from it
        far = max(self.P, key=lambda q: math.dist(q, self.o))
        L = math.dist(far, self.o)
        ax, ay = (far[0] - self.o[0]) / L, (far[1] - self.o[1]) / L
        self.along = ((X - self.o[0]) * ax + (Y - self.o[1]) * ay) / L
        self.across = (-(X - self.o[0]) * ay + (Y - self.o[1]) * ax) / L

    # -- the venation: veins run from a central cell out to the margin --------

    def vein_fields(self):
        if self.cache["veins"] is not None:
            return self.cache["veins"]
        P = self.P
        o = self.o
        n = len(P)
        if self.which == "fore":
            f0, f1, nv, cell = 0.16, 0.86, 9, 0.40
        else:
            f0, f1, nv, cell = 0.10, 0.90, 8, 0.36
        # margin points evenly spaced by arc fraction
        L = [0.0]
        for i in range(n):
            L.append(L[-1] + math.dist(P[i], P[(i + 1) % n]))
        tot = L[-1]

        def at(f):
            s = f * tot
            j = max(0, min(n - 1, int(np.searchsorted(L, s) - 1)))
            a, b = P[j], P[(j + 1) % n]
            t = (s - L[j]) / max(1e-9, L[j + 1] - L[j])
            return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
        ends = [at(f0 + (f1 - f0) * k / (nv - 1)) for k in range(nv)]
        base = (o[0] * 0.6, o[1] * 0.6)
        # the veins leave a lens-shaped cell: near the base at its two sides,
        # far out in its middle
        cf = [0.14 + (cell - 0.14) * math.sin(math.pi * k / (nv - 1)) ** 0.7 for k in range(nv)]
        cells = [(o[0] + (e[0] - o[0]) * f, o[1] + (e[1] - o[1]) * f) for e, f in zip(ends, cf)]
        paths = []
        for k, (c, e) in enumerate(zip(cells, ends)):
            # a gentle bow, away from the middle of the fan
            mx, my = (c[0] + e[0]) / 2, (c[1] + e[1]) / 2
            dx, dy = e[0] - c[0], e[1] - c[1]
            Ln = math.hypot(dx, dy) or 1.0
            bow = 0.045 * Ln * (k - (nv - 1) / 2) / ((nv - 1) / 2)
            ctrl = (mx - dy / Ln * bow, my + dx / Ln * bow)
            pts = [((1 - t) ** 2 * c[0] + 2 * (1 - t) * t * ctrl[0] + t * t * e[0],
                    (1 - t) ** 2 * c[1] + 2 * (1 - t) * t * ctrl[1] + t * t * e[1]) for t in np.linspace(0, 1, 9)]
            paths.append(("radial", pts))
        # the cell: its outer edge, and the two trunks from the base along its sides
        paths.append(("cell", cells))
        for c in (cells[0], cells[-1]):
            paths.append(("trunk", [base, c]))
        fields = []
        for kind, pts in paths:
            d, s = T.polyline_dist(self.X, self.Y, pts)
            fields.append((kind, d.astype(np.float32), s.astype(np.float32)))
        self.cache["veins"] = fields
        return fields

    def veins(self, w0, w1, soft=None, kinds=("radial", "cell", "trunk")):
        """Coverage of the veins: w0 wide at the cell, w1 at the margin."""
        soft = soft or self.aa
        cov = np.zeros(self.X.shape)
        for kind, d, s in self.vein_fields():
            if kind not in kinds:
                continue
            w = w0 + (w1 - w0) * s if kind == "radial" else np.full(s.shape, w0 * 0.9)
            cov = np.maximum(cov, smoothstep(w + soft, w - soft, d))
        return cov

    # -- other marks ----------------------------------------------------------

    def border(self, width, soft=None):
        """Coverage of a band along the edge. width is a number or a list of
        (arc fraction, width) along the outline from the root."""
        soft = soft if soft is not None else self.aa
        if isinstance(width, (list, tuple)):
            fs, ws = zip(*width)
            width = np.interp(self.s, fs, ws)
        return smoothstep(width + soft, width - soft, self.d)

    def dots(self, inset, spacing, r, rmin=0.0, fr=(0.0, 1.0), soft=None, sy=1.0):
        """Coverage of a row of round dots along the edge, inset inwards
        (none on a tail: that stays a clean dark ribbon)."""
        soft = soft or self.aa
        tail = tailed_hind((.82, -1.42)) if (self.which, self.shape) == ("hind", "tailed") else None

        def keep(p, f):
            if tail and math.dist(p, tail) < 0.42:
                return False
            return math.dist(p, self.o) > rmin and fr[0] <= f <= fr[1]
        pts = T.outline_points(self.P, spacing, inset, keep=keep)
        return self.stamp([(x, y) for x, y, _ in pts], r, soft, sy)

    def stamp(self, centres, r, soft=None, sy=1.0):
        soft = soft or self.aa
        cov = np.zeros(self.X.shape)
        xs, ys = self.X[0, :], self.Y[:, 0]
        for cx, cy in centres:
            R = r * max(1.0, sy) + 2 * soft
            i0, i1 = np.searchsorted(xs, [cx - R, cx + R])
            j0, j1 = np.searchsorted(ys, [cy - R, cy + R])
            if i0 >= i1 or j0 >= j1:
                continue
            sub = T.disc(self.X[j0:j1, i0:i1], self.Y[j0:j1, i0:i1], (cx, cy), r, soft, sy)
            cov[j0:j1, i0:i1] = np.maximum(cov[j0:j1, i0:i1], sub)
        return cov

    def ellipse(self, c, rx, ry, angle=0.0, soft=None):
        soft = soft or self.aa
        ca, sa = math.cos(angle), math.sin(angle)
        dx, dy = self.X - c[0], self.Y - c[1]
        u = (dx * ca + dy * sa) / rx
        v = (-dx * sa + dy * ca) / ry
        d = (np.hypot(u, v) - 1) * min(rx, ry)
        return smoothstep(soft, -soft, d)

    def band(self, path, width, soft=None):
        """Coverage of a soft stroke along a path (width: half-width; a
        number or (start, end) tapering)."""
        soft = soft or self.aa
        d, s = T.polyline_dist(self.X, self.Y, path)
        if isinstance(width, (tuple, list)):
            width = width[0] + (width[1] - width[0]) * s
        return smoothstep(width + soft, width - soft, d), d, s

    def eye(self, col, c, rings, fleck=None, sy=1.0):
        """Concentric rings [(radius, colour)] from the outside in, each edge
        soft over a pixel or two; fleck = (dx, dy, r, colour) a highlight."""
        d = np.hypot(self.X - c[0], (self.Y - c[1]) / sy)
        for r, colour in rings:
            col = T.over(col, colour, smoothstep(r + 1.5 * self.aa, r - 1.5 * self.aa, d))
        if fleck:
            dx, dy, r, colour = fleck
            col = T.over(col, colour, T.disc(self.X, self.Y, (c[0] + dx, c[1] + dy), r, self.aa))
        return col

    def streaks(self, seed=1, k=60.0):
        """Fine radial streaks like rows of scales, in 0..1."""
        return T.value_noise(self.ang * k / (2 * math.pi) * 0.25, self.rf * 3.0, 0.08, seed=seed, octaves=2)

    def noise(self, scale, seed=0, octaves=3):
        return T.value_noise(self.X, self.Y, scale, seed=seed, octaves=octaves)

    def scallop(self, amp, lobes, rmin):
        """Push the edge in between lobes (a scalloped margin), away from the root."""
        on = smoothstep(rmin - 0.2, rmin, self.r)
        return amp * on * (0.5 - 0.5 * np.cos(2 * math.pi * lobes * self.s))


def mix(a, b, t):
    return rgb(a) + (rgb(b) - rgb(a)) * t


def finish(W, col, alpha=1.0, edge=0.0, scallop=0.0):
    """Scale texture, then the outline cut into the alpha (with an optional
    scalloped margin)."""
    col = col * (0.95 + 0.07 * W.streaks()[..., None])
    a = T.coverage(W.sd + edge + scallop, W.aa) * alpha
    return col, a


# --------------------------------------------------------------------------
# The patterns. Each returns (rgb, alpha) for one wing.


def p_own(W, A="#B7A2FF", B="#4CC4E6"):
    dark, vein = mix(B, "#15122A", .66), mix(B, "#15122A", .45)
    light, pale, mid = mix(A, "#FFFFFF", .82), mix(A, "#FFFFFF", .5), mix(A, B, .55)
    fore = W.which == "fore"
    col = T.ramp(W.rf, [(0, mix(A, "#6A58C8", .25)), (.16, A), (.42, mix(A, "#FFFFFF", .18)), (.62, mid), (.82, B),
                        (1.0, mix(B, "#1E6E9A", .3))])
    col = T.over(col, mix(B, "#FFFFFF", .45), 0.18 * smoothstep(.55, .8, W.rf) * W.noise(0.25, 4))
    col = T.over(col, vein, 0.55 * W.veins(.016, .007))
    col = T.over(col, dark, W.border([(0, .06), (.2, .11), (.5, .14), (.8, .11), (1, .06)] if fore else .11, soft=.012))
    col = T.over(col, light, W.dots(.062 if fore else .055, .13, .026, rmin=1.15 if fore else .62))
    if fore:
        col = W.eye(col, (1.2, 1.0), [(.215, dark), (.195, pale), (.12, B), (.07, dark)], fleck=(-.03, .035, .03, "#FFFFFF"))
    else:
        col = W.eye(col, (.74, -.6), [(.155, dark), (.138, pale), (.085, B), (.05, dark)], fleck=(-.02, .025, .022, "#FFFFFF"))
    return finish(W, col)


def p_monarch(W):
    K = "#1C1820"
    fore = W.which == "fore"
    col = T.ramp(W.rf, [(0, "#A8481A"), (.2, "#DE6614"), (.55, "#F2841C"), (.85, "#F89A2E"), (1, "#F6A440")])
    # the panes between veins glow a little lighter toward the margin
    col = T.over(col, "#FFB860", 0.22 * smoothstep(.55, .85, W.rf))
    v = W.veins(.034, .016) if fore else W.veins(.03, .015)
    col = T.over(col, "#5A2A10", 0.35 * W.veins(.06, .03, soft=.02))
    col = T.over(col, K, v)
    if fore:
        apex = smoothstep(.5, .47, np.hypot(W.X - 1.8, W.Y - 1.45) + 0.03 * np.sin(W.ang * 30))
        costa = W.border([(0, .07), (.12, .08), (.3, .1), (.45, .04), (1, .04)], soft=.01)
        col = T.over(col, K, np.maximum(apex, costa))
        col = T.over(col, "#F8B34A", W.stamp([(1.30, 1.42), (1.42, 1.33), (1.54, 1.22), (1.63, 1.1)], .045))
        col = T.over(col, "#FFFFFF", W.stamp([(1.55, 1.47), (1.66, 1.38), (1.74, 1.27), (1.2, 1.5)], .03))
    col = T.over(col, K, W.border(.15 if fore else .13, soft=.01))
    rmin = 1.0 if fore else .5
    col = T.over(col, "#FFFFFF", W.dots(.042, .085, .019, rmin=rmin))
    col = T.over(col, "#FFFFFF", W.dots(.102, .1, .023, rmin=rmin + .05))
    if not fore:
        col = T.over(col, "#3A1E14", 0.6 * smoothstep(.2, .05, W.rf))
    return finish(W, col)


def p_morpho(W):
    K = "#0B1426"
    fore = W.which == "fore"
    col = T.ramp(W.rf, [(0, "#0E2C78"), (.18, "#1A58D0"), (.45, "#2A88FF"), (.7, "#45B8FF"), (.9, "#3AA0FF")])
    sheen = smoothstep(.3, .6, W.rf) * smoothstep(.95, .7, W.rf) * (0.4 + 0.6 * W.noise(0.35, 7))
    col = T.over(col, "#9AE6FF", 0.35 * sheen)
    col = T.over(col, "#0E3A8A", 0.45 * W.veins(.01, .005))
    if fore:
        col = T.over(col, K, W.border([(0, .06), (.12, .1), (.3, .2), (.42, .3), (.55, .2), (.75, .1), (1, .05)], soft=.02))
        col = T.over(col, "#FFFFFF", W.stamp([(1.55, 1.36), (1.66, 1.22), (1.72, 1.06), (1.38, 1.42)], .036))
        col = T.over(col, "#FFFFFF", W.dots(.04, .1, .016, rmin=1.25))
    else:
        col = T.over(col, K, W.border(.1, soft=.015))
        col = T.over(col, "#DDEEFF", W.dots(.045, .11, .016, rmin=.65))
    return finish(W, col)


def p_swallowtail(W):
    K, Y, Y2 = "#1C1820", "#FFD84A", "#FFE98C"
    fore = W.which == "fore"
    col = T.ramp(W.rf, [(0, K), (.12, "#3A3020"), (.22, Y), (.55, Y2), (.8, Y)])
    col = T.over(col, K, W.veins(.022, .012))
    if fore:
        # dark bars from the leading edge
        for c, rx, ry, a in (((.55, .95), .2, .07, .75), ((.95, 1.28), .22, .07, .5), ((1.3, 1.48), .18, .06, .2)):
            col = T.over(col, K, W.ellipse(c, rx, ry, a))
        col = T.over(col, K, W.border([(0, .06), (.15, .08), (.3, .19), (.55, .2), (.8, .14), (1, .06)], soft=.012))
        col = T.over(col, Y, W.dots(.085, .13, .034, rmin=1.15, sy=0.8))
        col = T.over(col, Y2, W.dots(.028, .11, .016, rmin=1.25))
    else:
        col = T.over(col, K, W.border(.24, soft=.015))
        blue = W.dots(.15, .1, .042, rmin=.45) * (0.6 + 0.4 * W.noise(.05, 3))
        col = T.over(col, "#5A8CFF", 0.9 * blue)
        col = T.over(col, Y, W.dots(.055, .11, .038, rmin=.5))
        eye = tailed_hind((.42, -.95)) if W.shape == "tailed" else (.4, -.9)
        col = W.eye(col, eye, [(.085, "#1C1820"), (.07, "#4C86FF"), (.05, "#FF5A2E")], fleck=(.0, .02, .014, "#FFE0C0"))
        tip = tailed_hind((.84, -1.48))
        col = T.over(col, Y, 0.9 * T.disc(W.X, W.Y, tip, .035, W.aa))
    return finish(W, col)


def p_peacock(W):
    fore = W.which == "fore"
    if fore:
        col = T.ramp(W.rf, [(0, "#4A2420"), (.16, "#8A2A22"), (.38, "#BE352A"), (.8, "#D2452F")])
        col = T.over(col, "#7A2A22", 0.5 * W.veins(.012, .006))
        # cream and black bars on the leading edge
        cb = W.border([(0, 0), (.08, .0), (.12, .09), (.34, .1), (.4, 0), (1, 0)], soft=.01)
        bars = (np.sin(W.s * 2 * math.pi * 26) > 0.1)
        col = T.over(col, "#1E1416", cb)
        col = T.over(col, "#F0D8B0", cb * bars * smoothstep(.12, .22, W.s) * smoothstep(.36, .28, W.s))
        col = T.over(col, "#E8B890", 0.85 * T.disc(W.X, W.Y, (1.3, 1.12), .36, .05))
        col = W.eye(col, (1.3, 1.12), [(.31, "#FFDC7A"), (.235, "#2A1E28"), (.18, "#6A86D8"), (.11, "#2E4FA8"),
                                       (.07, "#1A1420")], fleck=(-.04, .05, .03, "#F4F8FF"))
        col = T.over(col, "#3B2420", W.border(.07, soft=.01))
    else:
        col = T.ramp(W.rf, [(0, "#3A1E1A"), (.3, "#4E2622"), (.7, "#6A2C26"), (1, "#4A2420")])
        col = T.over(col, "#2A1A18", 0.4 * W.veins(.01, .005))
        col = T.over(col, "#C8CCD8", T.disc(W.X, W.Y, (.74, -.6), .28, W.aa * 1.5))
        col = W.eye(col, (.74, -.6), [(.25, "#141218")])
        ring = [(.74 + .16 * math.cos(a), -.6 + .16 * math.sin(a)) for a in np.linspace(.4, 3.6, 7)]
        col = T.over(col, "#7FA0E8", W.stamp(ring, .035))
        col = T.over(col, "#F4F8FF", T.disc(W.X, W.Y, (.68, -.54), .03, W.aa))
        col = T.over(col, "#2A1A18", W.border(.06, soft=.01))
    return finish(W, col, scallop=W.scallop(.022, 11 if fore else 8, 1.3 if fore else .7))


def p_glasswing(W):
    F = "#2A1A16"
    fore = W.which == "fore"
    col = np.empty(W.X.shape + (3,))
    col[...] = rgb("#E4EEF2")
    alpha = 0.2 + 0.25 * smoothstep(.25, .05, W.rf)
    frame = W.border([(0, .05), (.15, .07), (.3, .16), (.45, .22), (.6, .12), (.8, .07), (1, .05)] if fore else .1,
                     soft=.012)
    if not fore:
        col = T.over(col, "#B0663A", W.border(.13, soft=.02) * (1 - frame))
        alpha = np.maximum(alpha, W.border(.13, soft=.02))
    v = W.veins(.014, .009)
    base = smoothstep(.16, .08, W.rf)
    solid = np.maximum.reduce([frame, v, base])
    col = T.over(col, F, solid)
    alpha = np.maximum(alpha, solid)
    if fore:
        white = W.ellipse((1.58, 1.3), .2, .055, -.75)
        col = T.over(col, "#FFFFFF", white * frame)
        col = T.over(col, "#FFFFFF", W.dots(.035, .1, .015, rmin=1.4))
    else:
        col = T.over(col, "#FFFFFF", W.dots(.045, .1, .018, rmin=.6))
    return finish(W, col, alpha=alpha)


def p_emerald(W):
    K = "#0E1718"
    fore = W.which == "fore"
    dust = W.noise(.012, 11, octaves=2)
    col = np.empty(W.X.shape + (3,))
    col[...] = rgb(K)
    col = T.over(col, "#1D6A50", (0.35 + 0.55 * smoothstep(.75, .1, W.rf)) * smoothstep(.4, .75, dust))
    if fore:
        b, d, s = W.band([(.62, 1.42), (.85, 1.0), (1.02, .62), (1.12, .22)], (.15, .12), soft=.03)
    else:
        b, d, s = W.band([(.12, -.1), (.45, -.26), (.82, -.38)], (.16, .1), soft=.03)
    glow = T.ramp(d / .16, [(0, "#7FF5C8"), (.45, "#34DCA4"), (1, "#1CA27A")])
    col = col + (glow - col) * (b * (0.75 + 0.25 * smoothstep(.3, .7, dust)))[..., None]
    col = T.over(col, K, 0.8 * W.veins(.016, .01))
    if not fore:
        blue = W.dots(.15, .11, .05, rmin=.5) * (0.5 + 0.5 * dust)
        col = T.over(col, "#2A9BE8", 0.75 * blue)
        eye = tailed_hind((.45, -.95)) if W.shape == "tailed" else (.45, -.9)
        col = W.eye(col, eye, [(.06, "#2A9BE8"), (.045, "#FF6A8A")])
    col = T.over(col, "#9AF0D0", 0.8 * W.dots(.02, .07, .012, rmin=1.0 if fore else .5))
    return finish(W, col)


def p_emperor(W):
    fore = W.which == "fore"
    col = T.ramp(W.rf, [(0, "#1E1622"), (.3, "#2E2238"), (.8, "#2A2030"), (1, "#231A2A")])
    sheen = smoothstep(.15, .45, W.rf) * smoothstep(.9, .55, W.rf) * (0.45 + 0.55 * W.noise(.4, 5))
    col = T.over(col, "#7A4CD0", 0.7 * sheen)
    col = T.over(col, "#B08CF0", 0.25 * sheen * smoothstep(.5, .9, W.noise(.12, 8)))
    if fore:
        spots = [(1.0, 1.36, .07, .045), (1.08, 1.2, .07, .045), (1.12, 1.02, .065, .042), (1.06, .84, .06, .04),
                 (.96, .62, .07, .05), (.86, .42, .075, .05), (1.48, 1.38, .035, .03), (1.6, 1.28, .03, .025)]
        cov = np.zeros(W.X.shape)
        for x, y, rx, ry in spots:
            cov = np.maximum(cov, W.ellipse((x, y), rx, ry, -.5))
        col = T.over(col, "#F6F2F8", cov)
        col = W.eye(col, (1.42, .56), [(.075, "#F09030"), (.045, "#1A1420")], fleck=(-.01, .012, .01, "#FFFFFF"))
    else:
        b, _, _ = W.band([(.12, -.2), (.5, -.32), (.95, -.42)], (.12, .08), soft=.012)
        col = T.over(col, "#F6F2F8", b)
        col = W.eye(col, (.86, -.66), [(.13, "#1A1420"), (.115, "#F09030"), (.07, "#1A1420")],
                    fleck=(-.015, .02, .016, "#FFFFFF"))
    col = T.over(col, "#2A2030", 0.85 * W.veins(.014, .008))
    col = T.over(col, "#1A1420", W.border(.06, soft=.012))
    col = T.over(col, "#9A88B8", 0.8 * W.dots(.1, .1, .014, rmin=1.1 if fore else .55))
    return finish(W, col)


def p_sunset(W):
    K = "#15121C"
    fore = W.which == "fore"
    col = np.empty(W.X.shape + (3,))
    col[...] = rgb(K)
    shimmer = 0.6 + 0.4 * W.noise(.08, 21)
    if fore:
        k = W.along + 0.3 * W.across
        for i, r0 in enumerate(np.arange(0.14, 0.95, 0.065)):
            c = ("#2BD6A0", "#7FF0C8", "#3BC0FF")[i % 3]
            w = 0.011 + 0.006 * (i % 2)
            wave = r0 + 0.006 * np.sin(W.across * 30 + i)
            cov = smoothstep(w, w * 0.4, np.abs(k - wave))
            col = T.over(col, c, cov * shimmer)
    else:
        col = T.ramp(W.rf, [(0, "#1A7A60"), (.2, "#2BD6A0"), (.36, "#3BC0FF"), (.5, "#FF3D6A"), (.64, "#FF7A2A"),
                            (.8, "#FFB03D"), (.9, "#FF8A3D")])
        col = col * (0.9 + 0.1 * shimmer[..., None])
        for r0 in (.44, .6, .74):
            col = T.over(col, K, 0.85 * smoothstep(.016, .008, np.abs(W.rf - r0 - 0.015 * np.sin(W.ang * 12))))
        col = T.over(col, K, W.dots(.16, .14, .035, rmin=.5))
        col = T.over(col, K, W.border(.1, soft=.012))
        if W.shape == "tailed":
            col = T.over(col, "#FFFFFF", T.disc(W.X, W.Y, tailed_hind((.82, -1.46)), .07, W.aa * 2))
    col = T.over(col, K, 0.7 * W.veins(.012, .007))
    edge = W.border(.024, soft=.006) * (np.sin(W.s * 2 * math.pi * (60 if fore else 46)) > 0)
    col = T.over(col, "#FFFFFF", edge * smoothstep(.9, 1.1, W.r / (1.2 if fore else .6)))
    return finish(W, col)


def p_orangetip(W):
    fore = W.which == "fore"
    col = np.empty(W.X.shape + (3,))
    col[...] = rgb("#FBFBF6")
    col = T.over(col, "#A8AEB8", 0.75 * smoothstep(.22, .04, W.rf))
    col = T.over(col, "#C8CCD2", 0.5 * W.veins(.008, .004))
    if fore:
        o = smoothstep(.52, .58, W.along + 0.02 * np.sin(W.across * 18))
        col = T.over(col, T.ramp(W.along, [(.55, "#FF7A1A"), (.9, "#FF9A3A")]), o)
        apex = smoothstep(.36, .24, np.hypot(W.X - 1.84, W.Y - 1.38)) * (0.75 + 0.25 * W.noise(.05, 31))
        col = T.over(col, "#4A4F5A", apex)
        col = T.over(col, "#2A2A30", T.disc(W.X, W.Y, (1.1, 1.0), .055, W.aa))
        col = T.over(col, "#FFFFFF", W.dots(.03, .09, .014, rmin=1.6))
    else:
        m = W.noise(.07, 41, octaves=3)
        col = T.over(col, "#C2D4AA", 0.7 * smoothstep(.38, .48, m))
        col = T.over(col, "#94B07A", 0.85 * smoothstep(.5, .6, m) * smoothstep(.1, .3, W.rf))
    col = T.over(col, "#9AA0A8", W.border(.014, soft=.006))
    return finish(W, col)


# id, painter, fore outline, hind outline
PATTERNS = {
    "own": (p_own, "std", "std"),
    "monarch": (p_monarch, "std", "std"),
    "morpho": (p_morpho, "round", "round"),
    "swallowtail": (p_swallowtail, "tailed", "tailed"),
    "peacock": (p_peacock, "std", "std"),
    "glasswing": (p_glasswing, "round", "round"),
    "emerald": (p_emerald, "tailed", "tailed"),
    "emperor": (p_emperor, "std", "std"),
    "sunset": (p_sunset, "tailed", "tailed"),
    "orangetip": (p_orangetip, "std", "std"),
}


def paint(pid, path, size=SIZE):
    fn, fshape, hshape = PATTERNS[pid]
    lay = layout()
    img = T.blank(size, size)
    for which, shape in (("fore", fshape), ("hind", hshape)):
        uvb, xyb, s = lay[which]
        X, Y, sl = T.uv_grid(img, uvb, xyb)
        px = s * size
        W = Wing(which, shape, X, Y, px)
        col, a = fn(W)
        # keep the colour of the edge past the outline, so filtering never pulls in black
        T.put(img, sl, col, a)
    T.save_png(img, path)
    return path


def paint_all(folder, sources=(), force=False, only=None):
    """Paint every pattern to folder/wing-<id>.png when missing or older than
    any of the source files. Returns {id: path}."""
    os.makedirs(folder, exist_ok=True)
    newest = max([os.path.getmtime(p) for p in sources] + [os.path.getmtime(__file__)])
    out = {}
    for pid in PATTERNS:
        path = os.path.join(folder, f"wing-{pid}.png")
        out[pid] = path
        if only and pid not in only:
            continue
        if force or not os.path.exists(path) or os.path.getmtime(path) < newest:
            paint(pid, path)
            print("[figure] painted", path, flush=True)
    return out
