"""Painting the textures of the three-material scheme (see common.uv and
figures/README.md, "Materials and textures"):

- `Canvas`: a texture over an `uv.Atlas`, filled box by box: flat
  colours, bands, soft patches and tints in a head box (by yaw and pitch
  in degrees, the way face.angular_patch places a patch), lines and
  outlines in a sheet's own 2D coordinates. `finish()` fills the pixels
  round every box from its edge (so filtering never pulls in a
  neighbour's colour) and saves a PNG.
- `face_atlas()`: the face's small atlas of flat colours (dark, light,
  tongue, blush, ...), one cell each.
- `wing()`: a see-through wing painted on its sheet's own 2D outline: a
  tinted pane, a darker rim inside the outline and veins.

Each choice of a figure (a kind of bee, an axolotl's colours) is one body
texture painted by script from the same numbers, like the butterfly's wing
patterns. Colours are '#RRGGBB' (sRGB).
"""

import os

import numpy as np

from . import texture as T
from . import uv as U


class Canvas:
    def __init__(self, atlas, background="#FF00FF", alpha=1.0):
        self.atlas = atlas
        self.img = T.blank(atlas.w, atlas.h)
        self.img[..., :3] = T.rgb(background)
        self.img[..., 3] = alpha
        self.filled = np.zeros((atlas.h, atlas.w), dtype=bool)

    # ---------------------------------------------------------------- regions

    def _slice(self, name):
        x, y, w, h = self.atlas.px[name]
        return slice(y, y + h), slice(x, x + w)

    def grid(self, name, xy_box=None):
        """Pixel centres of a box as (X, Y) in the box's own coordinates:
        by default 0..1 across the box (inset like Atlas.box), or xy_box."""
        x, y, w, h = self.atlas.px[name]
        p = self.atlas.pad_of(name) if hasattr(self.atlas, "pad_of") else self.atlas.pad
        u0, v0, u1, v1 = (x + p) / self.atlas.w, (y + p) / self.atlas.h, \
            (x + w - p) / self.atlas.w, (y + h - p) / self.atlas.h
        xs = (np.arange(x, x + w) + 0.5) / self.atlas.w
        ys = (np.arange(y, y + h) + 0.5) / self.atlas.h
        bx = xy_box or (0.0, 0.0, 1.0, 1.0)
        X = bx[0] + (xs - u0) / (u1 - u0) * (bx[2] - bx[0])
        Y = bx[1] + (ys - v0) / (v1 - v0) * (bx[3] - bx[1])
        return np.meshgrid(X, Y)

    def fill(self, name, colour, alpha=1.0):
        sl = self._slice(name)
        self.img[sl[0], sl[1], :3] = T.rgb(colour)
        self.img[sl[0], sl[1], 3] = alpha
        self.filled[sl] = True

    def over(self, name, colour, coverage, alpha=None):
        """Lay colour over a box with coverage (an array the box's shape)."""
        sl = self._slice(name)
        reg = self.img[sl[0], sl[1]]
        reg[..., :3] = T.over(reg[..., :3], colour, coverage)
        if alpha is not None:
            reg[..., 3] = reg[..., 3] + (alpha - reg[..., 3]) * coverage
        self.filled[sl] = True

    def ramp(self, name, colour, a, b, axis="y"):
        """Lay colour over a box from a soft edge between a and b (box
        coordinates 0..1 along axis, as uv.tube's v runs along a limb) to
        the end: b > a colours the far end, b < a the near one. For a limb
        darkening into its hand part-way down the forearm (R2-09)."""
        X, Y = self.grid(name)
        t = Y if axis == "y" else X
        self.over(name, colour, T.smoothstep(a, b, t))

    def cuff(self, name, colour, v, curve=0.0, waves=2, edge_px=2.0):
        """Lay colour over a tube's box from a clean edge at v (box
        coordinates 0..1 along the limb, as uv.tube's v) to its far end: a
        neat cuff line, not a soft blend (R5-05). The edge spreads over
        edge_px texels and bends by `curve` (in v) round the limb, `waves`
        times, so seen from the front it is a slight curve."""
        X, Y = self.grid(name)
        e = v + curve * np.cos(waves * 2 * np.pi * X)
        _, _, _, h = self.atlas.px[name]
        self.over(name, colour, np.clip((Y - e) * h / edge_px + 0.5, 0.0, 1.0))

    # ---------------------------------------------------------------- head box (degrees)

    def head_grid(self, name, yaw_range=(-180.0, 180.0), pitch_range=(-90.0, 90.0)):
        """(yaw, pitch) in degrees at every pixel of a box unwrapped with
        uv.spherical over the same ranges."""
        return self.grid(name, (yaw_range[0], pitch_range[0], yaw_range[1], pitch_range[1]))

    def patch(self, name, yaw, pitch, ru, rv, colour, soft=1.6, rim=0.0, rim_colour=None, base=None):
        """A patch of colour round (yaw, pitch), ru by rv degrees, the same
        ellipse as face.angular_patch, with a soft edge `soft` degrees wide
        and, if rim > 0, a band of rim_colour that wide just inside it (a
        bevel the light catches, R1-12)."""
        Y, P = self.head_grid(name)
        d = np.hypot((Y - yaw) / ru, (P - pitch) / rv)
        # distance in degrees from the outline, along the larger radius
        sd = (d - 1.0) * min(ru, rv)
        cov = T.smoothstep(soft / 2, -soft / 2, sd)
        self.over(name, colour, cov)
        if rim > 0 and rim_colour:
            band = T.smoothstep(soft / 2, -soft / 2, sd) * T.smoothstep(-rim - soft / 2, -rim + soft / 2, sd)
            self.over(name, rim_colour, band * 0.9)

    def tint(self, name, yaw, pitch, r_deg, colour, strength, sy=1.0):
        """A soft round tint (a blush): strongest in the middle, fading to
        nothing at r_deg; sy squashes it vertically."""
        Y, P = self.head_grid(name)
        d = np.hypot(Y - yaw, (P - pitch) / sy) / r_deg
        cov = strength * T.smoothstep(1.0, 0.35, d)
        self.over(name, colour, cov)

    # ---------------------------------------------------------------- sheet boxes (own 2D coordinates)

    def outline_fill(self, name, xy_box, outline, colour, alpha=1.0, aa=None):
        X, Y = self.grid(name, xy_box)
        sd = T.polygon_sdf(X, Y, outline)
        aa = aa or 1.2 * (xy_box[2] - xy_box[0]) / self.atlas.px[name][2]
        self.over(name, colour, T.coverage(sd, aa), alpha)
        return sd

    # ---------------------------------------------------------------- finish

    def dilate(self, rounds=None):
        """Fill unfilled pixels from filled neighbours (a few rounds), so
        the pad round each box takes its edge colour."""
        img, ok = self.img, self.filled.copy()
        rounds = rounds or max(4, self.atlas.pad * 3)
        for _ in range(rounds):
            if ok.all():
                break
            acc = np.zeros_like(img)
            n = np.zeros(ok.shape)
            for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                src = np.roll(np.roll(img, dy, 0), dx, 1)
                m = np.roll(np.roll(ok, dy, 0), dx, 1) & ~ok
                acc[m] += src[m]
                n[m] += 1
            new = n > 0
            img[new] = acc[new] / n[new][:, None]
            ok |= new
        return self

    def save(self, path):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        return T.save_png(self.img, path)

    def finish(self, path):
        self.dilate()
        return self.save(path)


# --------------------------------------------------------------------------
# The face atlas


# the cells of the face atlas: a 4 by 4 grid of 16 px cells in a 64 px texture
FACE_CELLS = ["dark", "light", "tongue", "blush", "mouth", "rim", "lash", "spare"]


def face_atlas_layout(size=64, cells=FACE_CELLS):
    n = 4
    c = size // n
    boxes = {name: ((i % n) * c, (i // n) * c, c, c) for i, name in enumerate(cells)}
    return U.Atlas((size, size), boxes, pad=0)


def face_atlas(colours, path, size=64):
    """The face texture: one flat cell per role. colours {role: '#RRGGBB'}
    with roles from FACE_CELLS; a role left out takes `dark`. Returns
    (path, {role: uv of the cell's centre})."""
    at = face_atlas_layout(size)
    cv = Canvas(at, background=colours.get("dark", "#1C2030"))
    for name in at.names():
        cv.fill(name, colours.get(name, colours.get("dark", "#1C2030")))
    cv.save(path)
    return path, {name: at.cell(name) for name in at.names()}


# --------------------------------------------------------------------------
# A see-through wing


def wing(cv, name, xy_box, outline, pane, pane_alpha, rim, rim_width, veins=(), vein_width=0.02, vein=None):
    """Paint one wing island: the pane (pane colour at pane_alpha) inside
    outline (the mesh's own outline, 2D), a rim of rim colour rim_width wide
    inside the outline, opaque, and veins (2D polylines) vein_width wide.
    Pixels outside the outline take the rim colour (the mesh edge samples
    them), so the edge stays crisp: the mesh, not the alpha, makes it."""
    vein = vein or rim
    X, Y = cv.grid(name, xy_box)
    px = (xy_box[2] - xy_box[0]) / cv.atlas.px[name][2]
    sd = T.polygon_sdf(X, Y, outline)
    sl = cv._slice(name)
    reg = cv.img[sl[0], sl[1]]
    reg[..., :3] = T.rgb(rim)
    reg[..., 3] = 1.0
    inner = T.smoothstep(-rim_width + px, -rim_width - px, sd)  # 1 inside the rim
    reg[..., :3] = T.over(reg[..., :3], pane, inner)
    reg[..., 3] = 1.0 + (pane_alpha - 1.0) * inner
    for path in veins:
        d, s = T.polyline_dist(X, Y, path)
        w = vein_width * (0.55 + 0.45 * np.sin(np.pi * np.clip(0.1 + 0.9 * s, 0, 1)))
        cov = T.smoothstep(px, -px, d - w / 2) * (sd < 0)
        reg[..., :3] = T.over(reg[..., :3], vein, cov)
        reg[..., 3] = reg[..., 3] + (1.0 - reg[..., 3]) * cov
    cv.filled[sl] = True
    return cv


def darker(c, k=0.82):
    """A colour k times as bright (sRGB), as '#RRGGBB'."""
    r = T.rgb(c) * k
    return "#%02X%02X%02X" % tuple(int(round(x * 255)) for x in np.clip(r, 0, 1))


def mix(a, b, t):
    r = T.mix_hex(a, b, t)
    return "#%02X%02X%02X" % tuple(int(round(x * 255)) for x in np.clip(r, 0, 1))

