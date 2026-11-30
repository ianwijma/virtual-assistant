"""Textures painted by script with numpy: distance fields of outlines and
lines, smooth colour ramps, soft discs and rings, value noise, and saving a
PNG with Blender's image API (no PIL in Blender's Python).

Colours are sRGB triples in 0..1 (or "#RRGGBB" strings) and are blended in
sRGB, as a painter would. A picture is an (h, w, 4) float array with
straight (not premultiplied) alpha, row 0 at the bottom, as Blender keeps
pixels; `uv_grid` gives the 2D coordinates of each pixel's centre in a
region of the picture, so a pattern is written as a function of the part's
own 2D coordinates and the UV map of the mesh uses the same mapping.

A typical use (see figures/butterfly/wings.py):

    img = blank(1024, 1024)
    X, Y, sl = uv_grid(img, (0.0, 0.0, 0.6, 1.0), (x0, y0, x1, y1))
    sd = polygon_sdf(X, Y, outline)            # < 0 inside
    rgb = ramp(radial_fraction(X, Y, outline, origin), [(0, "#FFB874"), (1, "#F07A1A")])
    put(img, sl, rgb, coverage(sd, aa))
    save_png(img, path)
"""

import math

import numpy as np


def rgb(c):
    """'#RRGGBB' or a 0xRRGGBB int or a triple -> numpy sRGB triple 0..1."""
    if isinstance(c, str):
        h = c.lstrip("#")
        return np.array([int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)], dtype=np.float64)
    if isinstance(c, int):
        return np.array([((c >> s) & 255) / 255 for s in (16, 8, 0)], dtype=np.float64)
    return np.asarray(c, dtype=np.float64)


def mix_hex(a, b, t):
    return rgb(a) + (rgb(b) - rgb(a)) * t


def smoothstep(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0.0, 1.0)
    return t * t * (3 - 2 * t)


# --------------------------------------------------------------------------
# The picture and its regions


def blank(w, h):
    return np.zeros((h, w, 4), dtype=np.float64)


def uv_grid(img, uv_box, xy_box):
    """Pixel centres of the region uv_box = (u0, v0, u1, v1) of img, as 2D
    coordinates in xy_box = (x0, y0, x1, y1) (the same rectangle, mapped
    linearly). Returns X, Y and the slice of img they cover."""
    h, w = img.shape[:2]
    u0, v0, u1, v1 = uv_box
    i0, i1 = int(math.floor(u0 * w)), int(math.ceil(u1 * w))
    j0, j1 = int(math.floor(v0 * h)), int(math.ceil(v1 * h))
    x0, y0, x1, y1 = xy_box
    us = (np.arange(i0, i1) + 0.5) / w
    vs = (np.arange(j0, j1) + 0.5) / h
    xs = x0 + (us - u0) / (u1 - u0) * (x1 - x0)
    ys = y0 + (vs - v0) / (v1 - v0) * (y1 - y0)
    X, Y = np.meshgrid(xs, ys)
    return X, Y, (slice(j0, j1), slice(i0, i1))


def uv_of(p, uv_box, xy_box):
    """The UV of a 2D point under the same mapping as uv_grid."""
    u0, v0, u1, v1 = uv_box
    x0, y0, x1, y1 = xy_box
    return (u0 + (p[0] - x0) / (x1 - x0) * (u1 - u0), v0 + (p[1] - y0) / (y1 - y0) * (v1 - v0))


def put(img, sl, colour, alpha):
    """Write a region: colour (h, w, 3) and alpha (h, w)."""
    img[sl[0], sl[1], :3] = np.clip(colour, 0, 1)
    img[sl[0], sl[1], 3] = np.clip(alpha, 0, 1)


def save_png(img, path):
    import bpy
    h, w = img.shape[:2]
    im = bpy.data.images.new("_paint", w, h, alpha=True)
    im.colorspace_settings.name = "sRGB"
    im.pixels.foreach_set(np.ascontiguousarray(img, dtype=np.float32).ravel())
    im.filepath_raw = path
    im.file_format = "PNG"
    im.save()
    bpy.data.images.remove(im)
    return path


# --------------------------------------------------------------------------
# Distance fields


def _seg_dist(X, Y, a, b):
    ax, ay = a
    dx, dy = b[0] - ax, b[1] - ay
    L2 = dx * dx + dy * dy
    if L2 < 1e-18:
        return np.hypot(X - ax, Y - ay), np.zeros_like(X)
    t = np.clip(((X - ax) * dx + (Y - ay) * dy) / L2, 0.0, 1.0)
    return np.hypot(X - (ax + t * dx), Y - (ay + t * dy)), t


def polygon_sdf(X, Y, P, with_s=False):
    """Signed distance to a closed 2D outline: negative inside. with_s also
    returns the arc-length fraction (0..1 from P[0]) of the nearest point on
    the outline, for patterns that change along the edge."""
    d = np.full(X.shape, np.inf)
    s = np.zeros(X.shape) if with_s else None
    inside = np.zeros(X.shape, dtype=bool)
    n = len(P)
    L = [0.0]
    for i in range(n):
        L.append(L[-1] + math.dist(P[i], P[(i + 1) % n]))
    for i in range(n):
        a, b = P[i], P[(i + 1) % n]
        di, t = _seg_dist(X, Y, a, b)
        if with_s:
            m = di < d
            s = np.where(m, (L[i] + t * (L[i + 1] - L[i])) / L[-1], s)
        np.minimum(d, di, out=d)
        y0, y1 = a[1], b[1]
        if y0 == y1:
            continue
        cond = (y0 > Y) != (y1 > Y)
        xc = a[0] + (Y - y0) * (b[0] - a[0]) / (y1 - y0)
        inside ^= cond & (X < xc)
    sd = np.where(inside, -d, d)
    return (sd, s) if with_s else sd


def polyline_dist(X, Y, path):
    """Distance to an open 2D polyline, and the arc-length fraction (0..1)
    of the nearest point along it."""
    L = [0.0]
    for i in range(1, len(path)):
        L.append(L[-1] + math.dist(path[i - 1], path[i]))
    total = L[-1] or 1.0
    d = np.full(X.shape, np.inf)
    s = np.zeros(X.shape)
    for i in range(len(path) - 1):
        di, t = _seg_dist(X, Y, path[i], path[i + 1])
        m = di < d
        d = np.where(m, di, d)
        s = np.where(m, (L[i] + t * (L[i + 1] - L[i])) / total, s)
    return d, s


def radial_fraction(X, Y, P, origin, n=1440):
    """How far out each point lies on its ray from origin, as a fraction of
    the outline's distance along that ray (the outermost crossing): 0 at the
    origin, 1 on the outline. Concentric bands of a wing follow from it."""
    ox, oy = origin
    ang = np.linspace(-math.pi, math.pi, n, endpoint=False)
    R = np.zeros(n)
    m = len(P)
    for k, a in enumerate(ang):
        dx, dy = math.cos(a), math.sin(a)
        best = 0.0
        for i in range(m):
            (x0, y0), (x1, y1) = P[i], P[(i + 1) % m]
            ex, ey = x1 - x0, y1 - y0
            den = dx * ey - dy * ex
            if abs(den) < 1e-12:
                continue
            wx, wy = x0 - ox, y0 - oy
            t = (wx * ey - wy * ex) / den
            u = (wx * dy - wy * dx) / den
            if t > 0 and 0 <= u <= 1:
                best = max(best, t)
        R[k] = best
    # fill rays that miss (origin on the outline) from their neighbours
    good = R > 1e-6
    if not good.all():
        idx = np.arange(n)
        R = np.interp(idx, idx[good], R[good], period=n)
    A = np.arctan2(Y - oy, X - ox)
    Ri = np.interp(A, ang, R, period=2 * math.pi)
    return np.hypot(X - ox, Y - oy) / np.maximum(Ri, 1e-6)


def outline_points(P, spacing, offset=0.0, keep=None):
    """Points along a closed outline every `spacing` of arc length, moved
    inwards by `offset` (positive: inside a counter-clockwise outline).
    keep(point, fraction) filters them. Returns [(x, y, fraction)]."""
    n = len(P)
    L = [0.0]
    for i in range(n):
        L.append(L[-1] + math.dist(P[i], P[(i + 1) % n]))
    total = L[-1]
    ccw = sum(P[i][0] * P[(i + 1) % n][1] - P[(i + 1) % n][0] * P[i][1] for i in range(n)) > 0
    out = []
    k = int(total / spacing)
    j = 0
    for q in range(k):
        s = (q + 0.5) * total / k
        while L[j + 1] < s:
            j += 1
        a, b = P[j], P[(j + 1) % n]
        t = (s - L[j]) / max(1e-12, L[j + 1] - L[j])
        x, y = a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t
        tx, ty = b[0] - a[0], b[1] - a[1]
        tl = math.hypot(tx, ty) or 1.0
        nx, ny = (-ty / tl, tx / tl) if ccw else (ty / tl, -tx / tl)
        p = (x + nx * offset, y + ny * offset)
        if keep is None or keep(p, s / total):
            out.append((p[0], p[1], s / total))
    return out


# --------------------------------------------------------------------------
# Colour


def ramp(t, stops):
    """Colour along t through stops [(position, colour)], blended with a
    smoothstep between neighbours, so bands melt into each other."""
    stops = sorted((p, rgb(c)) for p, c in stops)
    out = np.empty(t.shape + (3,))
    out[...] = stops[0][1]
    for (p0, c0), (p1, c1) in zip(stops, stops[1:]):
        k = smoothstep(p0, p1, t)[..., None]
        m = (t >= p0)[..., None]
        out = np.where(m, c0 + (c1 - c0) * k, out)
    return out


def over(base, colour, a):
    """Lay colour over base with coverage a (array or number)."""
    a = np.asarray(a, dtype=np.float64)
    if a.ndim == base.ndim - 1:
        a = a[..., None]
    c = rgb(colour) if not isinstance(colour, np.ndarray) or colour.ndim == 1 else colour
    return base + (c - base) * a


def coverage(sd, aa):
    """Soft inside-ness of a signed distance: 1 inside, 0 outside, a smooth
    edge aa wide (about a pixel and a half) centred on the outline."""
    return smoothstep(aa, -aa, sd)


def disc(X, Y, c, r, aa, sy=1.0):
    """Coverage of a soft disc (an ellipse when sy != 1)."""
    d = np.hypot(X - c[0], (Y - c[1]) / sy) - r
    return smoothstep(aa, -aa, d)


def value_noise(X, Y, scale, seed=0, octaves=3):
    """Smooth value noise in 0..1 with the given feature size."""
    rng = np.random.default_rng(seed)
    out = np.zeros(X.shape)
    amp, tot = 1.0, 0.0
    for o in range(octaves):
        s = scale / (2 ** o)
        gx = X / s
        gy = Y / s
        x0 = np.floor(gx).astype(np.int64)
        y0 = np.floor(gy).astype(np.int64)
        fx, fy = gx - x0, gy - y0
        fx = fx * fx * (3 - 2 * fx)
        fy = fy * fy * (3 - 2 * fy)
        size = 257
        table = rng.random((size, size))
        xi0, yi0 = x0 % size, y0 % size
        xi1, yi1 = (x0 + 1) % size, (y0 + 1) % size
        v = (table[yi0, xi0] * (1 - fx) * (1 - fy) + table[yi0, xi1] * fx * (1 - fy) +
             table[yi1, xi0] * (1 - fx) * fy + table[yi1, xi1] * fx * fy)
        out += v * amp
        tot += amp
        amp *= 0.5
    return out / tot
