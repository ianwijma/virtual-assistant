"""The butterfly's wings: outlines, the two trimmed wing meshes, the UV
layout, and one painted texture per wing pattern.

Every pattern uses the same four wing bones. There are two sets of wing
meshes, shown or hidden by the pattern: `round` covers the plain and the
round outlines (std, round), `tailed` the long-tailed outline. A pattern's
own outline (a morpho's round wings, a swallowtail's tails) is cut out of
its texture's alpha; its set's mesh covers only the outlines of that set, a
little grown, so little of the mesh is cut away.

Coordinates are the concept's (docs/design/visual/examples/chibi-designs-4.js,
BF.upper / BF.lower and OUT): x out from the body, y up, the hinge at the
origin, before the wing is scaled and set on the body (see build.py).

One texture of 1024 by 512 holds both wings of a pattern, each turned so
the two islands pack tightly (`PACK`, found by `pack_search`). Left and
right wings share it (mirrored geometry); the sheet is one surface, so both
faces show the pattern.
"""

import math
import os

import numpy as np

from common import geom as G
from common import texture as T
from common.texture import rgb, smoothstep

SIZE = (1024, 512)      # width, height of a wing texture

# --------------------------------------------------------------------------
# Outlines (concept units)

# The fore wing's inner leading edge leans out from the root rather than
# rising straight up, so the back of the head clears it when the head looks
# up (R3-06); from the front that part lies behind the head anyway.
FORE = {
    "std": [(0, 0), (.2, .36), (.54, .88), (.88, 1.34), (1.34, 1.56), (1.68, 1.5), (1.84, 1.2), (1.76, .8), (1.52, .42),
            (1.12, .16), (.55, .02)],
    "round": [(0, 0), (.24, .46), (.6, 1.0), (1.0, 1.42), (1.5, 1.52), (1.82, 1.32), (1.88, .92), (1.68, .5), (1.26, .18),
              (.6, .02)],
    "tailed": [(0, 0), (.2, .38), (.52, .9), (.9, 1.42), (1.45, 1.72), (1.92, 1.8), (1.9, 1.46), (1.64, .9), (1.3, .45),
               (.95, .16), (.5, .02)],
}


def _rot(pts, a, k=1.0):
    c, s = math.cos(a), math.sin(a)
    return [(k * (x * c - y * s), k * (x * s + y * c)) for x, y in pts]


# the tailed hind wing is smaller and turned further out in the concept (lowerScale .88, lowerTilt .5
# against .95 and .32); here every hind outline shares one frame, so it carries that difference itself,
# turned up a little more so the long tails stay clear of the floor with the wings spread
TAIL_TURN, TAIL_SCALE = 0.30, 0.88 / 0.95
HIND = {
    "std": [(0, 0), (.5, -.04), (1.0, -.2), (1.24, -.5), (1.16, -.86), (.86, -1.06), (.46, -1.02), (.16, -.72), (.02, -.34)],
    "round": [(0, 0), (.55, -.06), (1.0, -.28), (1.15, -.62), (.98, -.95), (.6, -1.05), (.25, -.82), (.04, -.4)],
    "tailed": _rot([(0, 0), (.5, -.05), (.95, -.22), (1.12, -.5), (1.02, -.8), (.9, -.94), (.92, -1.3), (.84, -1.52),
                    (.7, -1.38), (.64, -1.04), (.4, -.98), (.14, -.7), (.02, -.34)], TAIL_TURN, TAIL_SCALE),
}
ORIGIN = {"fore": (.1, .05), "hind": (.08, -.04)}
MARGIN = 0.035          # the mesh reaches this far past every outline of its set
N_OUT = 240             # points on a smoothed outline

# the two mesh sets and the outlines each covers
VARIANTS = {"round": ["std", "round"], "tailed": ["tailed"]}


def variant_of(shape):
    return next(v for v, names in VARIANTS.items() if shape in names)


def tailed_hind(p):
    """A point given in the concept's tailed hind-wing frame, in the shared one."""
    return _rot([p], TAIL_TURN, TAIL_SCALE)[0]


def outline(which, name):
    pts = (FORE if which == "fore" else HIND)[name]
    return G.smooth_outline(pts, N_OUT)


def mesh_outlines(which, variant):
    """The outlines the wing mesh of a set must cover, grown by MARGIN."""
    names = FORE if which == "fore" else HIND
    return [G.inset(G.smooth_outline(names[n], 72), -MARGIN) for n in VARIANTS[variant]]


# --------------------------------------------------------------------------
# The UV layout: each wing's island turned by an angle and packed with the
# other into the 2:1 texture. The angles come from pack_search (a search over
# both islands' turns, 2 degree steps; about 72 % of the texture is inside an
# island for the round set, 67 % for the tailed); the placement for the
# chosen angles is worked out here the same way.

PACK = {"round": (168, 62), "tailed": (290, 357)}   # degrees: fore, hind
RES = 0.012             # concept units per raster cell while packing
GUTTER = 0.03           # concept units between islands and to the border


def _raster(P, ang):
    c, s = math.cos(ang), math.sin(ang)
    Q = [[(x * c - y * s, x * s + y * c) for x, y in p] for p in P]
    xs = [q[0] for p in Q for q in p]
    ys = [q[1] for p in Q for q in p]
    x0, y0 = min(xs), min(ys)
    X, Y = np.meshgrid(np.arange(x0, max(xs) + RES, RES) + RES / 2, np.arange(y0, max(ys) + RES, RES) + RES / 2)
    m = np.zeros(X.shape, bool)
    for p in Q:
        m |= T.polygon_sdf(X, Y, p) < 0
    return m, (x0, y0)


def _profiles(m):
    any_ = m.any(1)
    w = m.shape[1]
    right = np.where(any_, w - 1 - np.argmax(m[:, ::-1], 1), -10 ** 6)
    left = np.where(any_, np.argmax(m, 1), 10 ** 6)
    return right, left


def _place(variant, af, ah, aspect=SIZE[0] / SIZE[1], rasters=None):
    """Pack the hind island beside the fore island, slid in as far as it
    goes at the best height. Returns (canvas height in cells, placement)."""
    fm, fo = rasters[0] if rasters else _raster(mesh_outlines("fore", variant), math.radians(af))
    hm, ho = rasters[1] if rasters else _raster(mesh_outlines("hind", variant), math.radians(ah))
    fr, _ = _profiles(fm)
    _, hl = _profiles(hm)
    hf, wf = fm.shape
    hh, wh = hm.shape
    g = int(round(GUTTER / RES))
    best = None
    for d in range(-hh + 1, hf):
        r0, r1 = max(0, d), min(hf, d + hh)
        shift = wf + g if r1 <= r0 else int(np.max(fr[r0:r1] - hl[r0 - d:r1 - d])) + g + 1
        width = max(wf, shift + wh) - min(0, shift)
        height = max(hf, d + hh) - min(0, d)
        Hc = max(height + 2 * g, (width + 2 * g) / aspect)
        if best is None or Hc < best[0]:
            best = (Hc, d, shift, width, height)
    Hc, d, shift, width, height = best
    Wc = aspect * Hc
    ox = (Wc - width) / 2 - min(0, shift)
    oy = (Hc - height) / 2 - min(0, d)
    return Hc, {"fore": (math.radians(af), fo, (ox, oy)), "hind": (math.radians(ah), ho, (ox + shift, oy + d)),
                "W": Wc, "H": Hc, "area": int(fm.sum() + hm.sum())}


def pack_search(variant, step=10, fine=2):
    """The best turns of the two islands (degrees): a coarse search over all
    turns, then a fine one near the best. Slow (seconds); its result is PACK."""
    def run(fa, ha):
        F = {a: _raster(mesh_outlines("fore", variant), math.radians(a)) for a in fa}
        H = {a: _raster(mesh_outlines("hind", variant), math.radians(a)) for a in ha}
        return min((_place(variant, a, b, rasters=(F[a], H[b]))[0], a, b) for a in fa for b in ha)
    _, a, b = run(range(0, 360, step), range(0, 360, step))
    _, a, b = run(range(a - step + fine, a + step, fine), range(b - step + fine, b + step, fine))
    return a % 360, b % 360


_LAYOUT = {}


def layout(variant):
    if variant not in _LAYOUT:
        _LAYOUT[variant] = _place(variant, *PACK[variant])[1]
    return _LAYOUT[variant]


def uv(which, p, variant):
    L = layout(variant)
    a, (x0, y0), (ox, oy) = L[which]
    c, s = math.cos(a), math.sin(a)
    qx, qy = p[0] * c - p[1] * s, p[0] * s + p[1] * c
    return ((qx - x0) / RES + ox) / L["W"], ((qy - y0) / RES + oy) / L["H"]


def island_grid(which, variant, size=SIZE):
    """The texels of one island: concept coordinates X, Y of each texel's
    centre over the island's bounding box in the texture, the slice of the
    picture, pixels per concept unit, and a function from a concept point to
    (column, row) in X."""
    L = layout(variant)
    a, (x0, y0), (ox, oy) = L[which]
    w, h = size
    kx, ky = w / L["W"], h / L["H"]          # texels per cell (equal: same aspect)
    px = kx / RES
    P = [q for o in mesh_outlines(which, variant) for q in o]
    U = [uv(which, q, variant) for q in P]
    pad = 4
    i0, i1 = max(0, int(min(u for u, _ in U) * w) - pad), min(w, int(max(u for u, _ in U) * w) + pad + 1)
    j0, j1 = max(0, int(min(v for _, v in U) * h) - pad), min(h, int(max(v for _, v in U) * h) + pad + 1)
    I, J = np.meshgrid(np.arange(i0, i1) + 0.5, np.arange(j0, j1) + 0.5)
    qx = (I / kx - ox) * RES + x0
    qy = (J / ky - oy) * RES + y0
    c, s = math.cos(a), math.sin(a)
    X, Y = qx * c + qy * s, -qx * s + qy * c

    def to_idx(x, y):
        u, v = uv(which, (x, y), variant)
        return u * w - 0.5 - i0, v * h - 0.5 - j0
    return X, Y, (slice(j0, j1), slice(i0, i1)), px, to_idx


# --------------------------------------------------------------------------
# A wing being painted


class Wing:
    """Fields of one wing of one pattern over its island of the texture."""

    _cache = {}

    def __init__(self, which, shape, variant, X, Y, px, to_idx):
        self.which, self.shape = which, shape
        self.X, self.Y = X, Y
        self.aa = 1.1 / px                       # a soft edge of about a pixel
        self.px = px
        self.to_idx = to_idx
        self.o = ORIGIN[which]
        key = (which, shape, variant)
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
        """Coverage of soft discs, each worked out only in a window round it
        (the island may be turned in the texture, so the window is found
        through the UV map)."""
        soft = soft or self.aa
        cov = np.zeros(self.X.shape)
        h, w = self.X.shape
        for cx, cy in centres:
            R = (r * max(1.0, sy) + 2 * soft) * self.px + 2
            ci, cj = self.to_idx(cx, cy)
            i0, i1 = max(0, int(ci - R)), min(w, int(ci + R) + 2)
            j0, j1 = max(0, int(cj - R)), min(h, int(cj + R) + 2)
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

    def eye(self, col, c, rings, shift=(0.0, 0.0), sy=1.0):
        """A wing spot: rings [(radius, colour)] from the outside in, each
        edge soft over a pixel or two. Inner rings slide towards `shift` (a
        fraction of the outer radius at the centre), so the spot never reads
        as a staring eye; no wing spot has a highlight dot."""
        R0 = rings[0][0]
        for r, colour in rings:
            if colour is None:          # a ring that only sets the spot's size
                continue
            k = 1 - r / R0
            cx, cy = c[0] + shift[0] * R0 * k, c[1] + shift[1] * R0 * k
            d = np.hypot(self.X - cx, (self.Y - cy) / sy)
            col = T.over(col, colour, smoothstep(r + 1.5 * self.aa, r - 1.5 * self.aa, d))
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


def finish(W, col, alpha=1.0, edge=0.0, scallop=0.0, streak=0.07):
    """Scale texture, then the outline cut into the alpha (with an optional
    scalloped margin)."""
    col = col * (1 - streak * 0.7 + streak * W.streaks()[..., None])
    a = T.coverage(W.sd + edge + scallop, W.aa) * alpha
    return col, a


# --------------------------------------------------------------------------
# The patterns. Each returns (rgb, alpha) for one wing.

# the default "own colours": a coral rose near the body running out through
# a pale dawn band to a luminous aqua field and a soft teal rim (R4-02: light
# and fresh in true colour; the rim darker than the field but never near
# black). A and B are the assistant's two colours; the rim is B deepened.
OWN_A, OWN_B, OWN_RIM = "#E96A80", "#3C9EA6", "#1F5A68"


def perimeter(P):
    return sum(math.dist(P[i], P[(i + 1) % len(P)]) for i in range(len(P)))


def lace(W, lobe, rmin, out=.026, depth=(.05, .034)):
    """A pale scalloped band along the rim (R2-11): continuous, so at 64 px
    it melts into an even, lighter line instead of a speckle of dots, with
    round lobes on its inner side every `lobe` that read as a lace edge from
    128 px up. A thin line of the rim stays outside it; it fades in away
    from the root (rmin)."""
    n = max(6, round(perimeter(W.P) / lobe))
    bump = (0.5 + 0.5 * np.cos(2 * math.pi * n * W.s)) ** 1.5
    inner = depth[0] + depth[1] * bump
    return W.border(inner) * (1 - W.border(out)) * smoothstep(rmin - .2, rmin, W.r)


def rim_band(W, inset, half, rmin):
    """A continuous band along the rim, `inset` in from the edge and `half`
    either side of that, fading in away from the root (rmin). Rim dots sit
    on it in a slightly lighter colour, so at 64 px dots and band melt into
    one even pale line instead of a grey speckle (R2-11)."""
    return (W.border(inset + half, soft=.012) * (1 - W.border(max(.0, inset - half), soft=.012))
            * smoothstep(rmin - .2, rmin, W.r))


def p_own(W, A=OWN_A, B=OWN_B, rim=OWN_RIM):
    cream = "#FFF7EC"
    fore = W.which == "fore"
    band = mix(B, "#F4FBF6", .86)          # the pale dawn band, about #E2F0F0
    col = T.ramp(W.rf, [(0, mix(A, "#A8324C", .35)), (.11, A), (.25, mix(A, cream, .55)), (.42, band),
                        (.58, mix(B, "#FFFFFF", .42)), (.78, B), (1.0, mix(B, rim, .3))])
    col = T.over(col, mix(A, cream, .5), 0.22 * smoothstep(.2, .45, W.rf) * smoothstep(.6, .4, W.rf) * W.noise(0.3, 4))
    col = T.over(col, mix(B, rim, .6), 0.4 * W.veins(.016, .007))
    col = T.over(col, rim, W.border([(0, .06), (.2, .11), (.5, .14), (.8, .11), (1, .06)] if fore else .11, soft=.012))
    col = T.over(col, "#F7F3EA", lace(W, .2, 1.0 if fore else .55))
    # one soft spot a wing: a cream halo round a rose heart set off-centre,
    # no dark ring and no pupil, so it reads as a mark, not an eye
    if fore:
        halo = T.disc(W.X, W.Y, (1.22, 1.0), .15, .03)
        col = T.over(col, cream, 0.9 * halo)
        col = W.eye(col, (1.22, 1.0), [(.15, None), (.085, A)], shift=(.4, .3))
    else:
        halo = T.disc(W.X, W.Y, (.74, -.6), .11, .025)
        col = T.over(col, cream, 0.9 * halo)
        col = W.eye(col, (.74, -.6), [(.11, None), (.06, A)], shift=(.35, -.35))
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
    # one row of big white dots, fewer than a real monarch's two rows, on a
    # continuous muted pale band of their own width: at 128 px they read as
    # dots, at 64 px as one even lighter line, not a speckle (R2-11)
    rmin = 1.0 if fore else .5
    col = T.over(col, "#D2C6B8", 0.9 * rim_band(W, .075, .04, rmin))
    col = T.over(col, "#EEE7DC", W.dots(.075, .34, .056, rmin=rmin))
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
        # the rim's dots, big and few, on a continuous muted band (R2-11)
        col = T.over(col, "#A6BEE2", 0.9 * rim_band(W, .062, .036, 1.25))
        col = T.over(col, "#E4ECFA", W.dots(.062, .44, .05, rmin=1.25))
    else:
        col = T.over(col, K, W.border(.1, soft=.015))
        col = T.over(col, "#A6BEE2", 0.9 * rim_band(W, .055, .034, .65))
        col = T.over(col, "#D6E6FA", W.dots(.055, .42, .046, rmin=.65))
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
        # the red spot by the tail: a red crescent low in a blue-rimmed black spot
        eye = tailed_hind((.42, -.95)) if W.shape == "tailed" else (.4, -.9)
        col = W.eye(col, eye, [(.085, "#1C1820"), (.072, "#4C86FF"), (.056, "#1C1820"), (.04, "#FF5A2E")], shift=(0, -.55))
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
        # the fore marking, flattened so it never reads as an eye: a long
        # soft blotch of blue-violet across the wing's tip, a warm cream
        # crescent along its inner side only, a few pale flecks; no dark
        # middle and no ring round it
        c, ang = (1.3, 1.12), -0.62
        col = T.over(col, "#F3D27A", W.ellipse((c[0] - .1, c[1] - .07), .34, .16, ang, soft=.012)
                     * (1 - W.ellipse((c[0] + .02, c[1] + .02), .32, .16, ang, soft=.012)))
        blot = W.ellipse(c, .33, .15, ang, soft=.012)
        col = T.over(col, T.ramp(W.along, [(.55, "#4A62B8"), (.85, "#7E94E0")]), blot)
        col = T.over(col, "#D8E0FF", W.stamp([(1.22, 1.2), (1.38, 1.08), (1.48, 1.2)], .028) * blot)
        col = T.over(col, "#3B2420", W.border(.07, soft=.01))
    else:
        col = T.ramp(W.rf, [(0, "#3A1E1A"), (.3, "#4E2622"), (.7, "#6A2C26"), (1, "#4A2420")])
        col = T.over(col, "#2A1A18", 0.4 * W.veins(.01, .005))
        c = (.74, -.6)
        # the hind marking, flattened like the fore one: a soft dark oval with
        # a blue crescent along its outer side, no pale ring round it, so it
        # does not read as an eye
        col = T.over(col, "#221618", W.ellipse(c, .27, .19, -.5, soft=.025))
        moon = (W.ellipse((c[0] + .03, c[1] - .03), .2, .13, -.5, soft=.01)
                * (1 - W.ellipse((c[0] - .06, c[1] + .05), .2, .14, -.5, soft=.01)))
        col = T.over(col, "#6F92E4", 0.9 * moon)
        col = T.over(col, "#2A1A18", W.border(.06, soft=.01))
    return finish(W, col, scallop=W.scallop(.022, 11 if fore else 8, 1.3 if fore else .7))


def p_glasswing(W):
    F = "#2A1A16"
    fore = W.which == "fore"
    col = np.empty(W.X.shape + (3,))
    # the panes: a faint cool glass that warms near the body, smooth (no
    # grain), seen through as a soft tint
    col[...] = rgb("#EEF4F6")
    col = T.over(col, "#F4E4D8", smoothstep(.45, .15, W.rf))
    # the panes are cut out clear (alphaMode MASK, like every pattern), so
    # they render clean at any size; a couple of thin glints say "glass"
    alpha = np.zeros(W.X.shape)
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
    glint_paths = ([[(.62, .6), (.92, .9), (1.22, 1.08)], [(.95, .55), (1.25, .78)]] if fore
                   else [[(.3, -.32), (.52, -.55), (.7, -.66)]])
    for path in glint_paths:
        g, _, _ = W.band(path, (.016, .006), soft=.008)
        g = g * (1 - solid)
        col = T.over(col, "#F4FAFF", g)
        alpha = np.maximum(alpha, g)
    if fore:
        white = W.ellipse((1.58, 1.3), .2, .055, -.75)
        col = T.over(col, "#FFFFFF", white * frame)
        col = T.over(col, "#FFFFFF", W.dots(.045, .19, .028, rmin=1.4))
    else:
        col = T.over(col, "#FFFFFF", W.dots(.05, .19, .03, rmin=.6))
    return finish(W, col, alpha=alpha, streak=0.02)


def p_emerald(W):
    # a lifted deep green ground, so the wings never read as near black
    # (R4-03), with a brighter dusting and the glowing band
    K = "#1F5E4A"
    fore = W.which == "fore"
    dust = W.noise(.012, 11, octaves=2)
    col = T.ramp(W.rf, [(0, "#184C3C"), (.5, K)])
    col = T.over(col, "#4CB38E", (0.4 + 0.5 * smoothstep(.75, .1, W.rf)) * smoothstep(.35, .7, dust))
    if fore:
        b, d, s = W.band([(.62, 1.42), (.85, 1.0), (1.02, .62), (1.12, .22)], (.15, .12), soft=.03)
    else:
        b, d, s = W.band([(.12, -.1), (.45, -.26), (.82, -.38)], (.16, .1), soft=.03)
    glow = T.ramp(d / .16, [(0, "#A8FFE0"), (.45, "#5FE0A8"), (1, "#34BE90")])
    col = col + (glow - col) * (b * (0.75 + 0.25 * smoothstep(.3, .7, dust)))[..., None]
    col = T.over(col, "#153F33", 0.7 * W.veins(.016, .01))
    if not fore:
        blue = W.dots(.15, .11, .05, rmin=.5) * (0.5 + 0.5 * dust)
        col = T.over(col, "#2A9BE8", 0.75 * blue)
        eye = tailed_hind((.45, -.95)) if W.shape == "tailed" else (.45, -.9)
        col = W.eye(col, eye, [(.06, "#2A9BE8"), (.04, "#FF6A8A")], shift=(0, -.4))
    col = T.over(col, "#9AF0D0", 0.8 * W.dots(.03, .14, .022, rmin=1.0 if fore else .5))
    return finish(W, col)


def p_emperor(W):
    fore = W.which == "fore"
    # a lifted violet ground, so the wings never read as near black (R4-03)
    col = T.ramp(W.rf, [(0, "#4A3888"), (.3, "#5A47A6"), (.8, "#6A55B8"), (1, "#5E4AA8")])
    sheen = smoothstep(.15, .45, W.rf) * smoothstep(.9, .55, W.rf) * (0.45 + 0.55 * W.noise(.4, 5))
    col = T.over(col, "#9C7CEC", 0.6 * sheen)
    col = T.over(col, "#B08CF0", 0.25 * sheen * smoothstep(.5, .9, W.noise(.12, 8)))
    if fore:
        spots = [(1.0, 1.36, .07, .045), (1.08, 1.2, .07, .045), (1.12, 1.02, .065, .042), (1.06, .84, .06, .04),
                 (.96, .62, .07, .05), (.86, .42, .075, .05), (1.48, 1.38, .035, .03), (1.6, 1.28, .03, .025)]
        cov = np.zeros(W.X.shape)
        for x, y, rx, ry in spots:
            cov = np.maximum(cov, W.ellipse((x, y), rx, ry, -.5))
        col = T.over(col, "#F6F2F8", cov)
        col = W.eye(col, (1.42, .56), [(.075, "#F09030"), (.045, "#1A1420")], shift=(.3, -.2))
    else:
        b, _, _ = W.band([(.12, -.2), (.5, -.32), (.95, -.42)], (.12, .08), soft=.012)
        col = T.over(col, "#F6F2F8", b)
        col = W.eye(col, (.86, -.66), [(.13, "#1A1420"), (.115, "#F09030"), (.065, "#1A1420")], shift=(.3, -.25))
    col = T.over(col, "#433480", 0.85 * W.veins(.014, .008))
    col = T.over(col, "#2E2458", W.border(.06, soft=.012))
    col = T.over(col, "#9A88B8", 0.8 * W.dots(.1, .19, .026, rmin=1.1 if fore else .55))
    return finish(W, col)


def p_sunset(W):
    # a slate ground under the bands, not black (R4-03)
    K = "#2E3442"
    fore = W.which == "fore"
    col = np.empty(W.X.shape + (3,))
    col[...] = rgb(K)
    shimmer = 0.6 + 0.4 * W.noise(.08, 21)
    if fore:
        # half as many bands as the moth has, twice as wide, so they hold at small sizes
        k = W.along + 0.3 * W.across
        for i, r0 in enumerate(np.arange(0.17, 0.95, 0.13)):
            c = ("#2BD6A0", "#7FF0C8", "#3BC0FF")[i % 3]
            w = 0.024 + 0.008 * (i % 2)
            wave = r0 + 0.01 * np.sin(W.across * 18 + i)
            cov = smoothstep(w, w * 0.55, np.abs(k - wave))
            col = T.over(col, c, cov * shimmer)
    else:
        col = T.ramp(W.rf, [(0, "#1A7A60"), (.2, "#2BD6A0"), (.36, "#3BC0FF"), (.5, "#FF3D6A"), (.64, "#FF7A2A"),
                            (.8, "#FFB03D"), (.9, "#FF8A3D")])
        col = col * (0.9 + 0.1 * shimmer[..., None])
        for r0 in (.47, .7):
            col = T.over(col, K, 0.85 * smoothstep(.03, .018, np.abs(W.rf - r0 - 0.015 * np.sin(W.ang * 8))))
        col = T.over(col, K, W.dots(.16, .2, .045, rmin=.5))
        col = T.over(col, K, W.border(.1, soft=.012))
        if W.shape == "tailed":
            col = T.over(col, "#FFFFFF", T.disc(W.X, W.Y, tailed_hind((.82, -1.46)), .07, W.aa * 2))
    col = T.over(col, K, 0.7 * W.veins(.012, .007))
    dash = smoothstep(-.3, .3, np.sin(W.s * 2 * math.pi * (10 if fore else 8)))
    edge = W.border(.016 + .026 * dash, soft=.008)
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
        col = T.over(col, "#FFFFFF", W.dots(.036, .16, .024, rmin=1.6))
    else:
        # the underside's moss: a few big soft blobs of two greens, set along the veins
        m = W.noise(.2, 41, octaves=2)
        m2 = W.noise(.13, 43, octaves=2)
        on = smoothstep(.12, .3, W.rf) * smoothstep(.04, .1, W.d)
        col = T.over(col, "#C9DCAF", 0.9 * smoothstep(.44, .5, m) * on)
        col = T.over(col, "#8DAE70", 0.9 * smoothstep(.55, .61, m2) * smoothstep(.4, .46, m) * on)
        col = T.over(col, "#FBFBF6", 0.5 * W.veins(.012, .008))
    col = T.over(col, "#9AA0A8", W.border(.014, soft=.006))
    return finish(W, col)


# id, painter, fore outline, hind outline (both of one mesh set)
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


def pattern_variant(pid):
    return variant_of(PATTERNS[pid][1])


def paint(pid, path, size=SIZE):
    fn, fshape, hshape = PATTERNS[pid]
    variant = variant_of(fshape)
    w, h = size
    img = T.blank(w, h)
    for which, shape in (("fore", fshape), ("hind", hshape)):
        X, Y, sl, px, to_idx = island_grid(which, variant, size)
        W = Wing(which, shape, variant, X, Y, px, to_idx)
        col, a = fn(W)
        # only this island's own texels (the islands' boxes overlap); past the
        # outline the edge's colour is kept, so filtering never pulls in black
        own = np.min([T.polygon_sdf(X, Y, P) for P in mesh_outlines(which, variant)], axis=0) < GUTTER * 0.45
        reg = img[sl[0], sl[1]]
        reg[own, :3] = np.clip(col[own], 0, 1)
        reg[own, 3] = np.clip(a[own], 0, 1)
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
