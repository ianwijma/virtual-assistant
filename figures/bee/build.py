"""The bee: a round chibi bee with clean stripes, curled feelers and two clear
wings a side. Seven kinds and five accessories, from the concept in
docs/design/visual/examples/chibi-kit.js (search "id: 'bee'").

Run from the repository root:

    blender --background --factory-startup --python figures/bee/build.py -- \
        --kind own --accessory none --out figures/out/bee

Steps can be chosen with --steps (default: build,validate,render,export).
See figures/README.md.
"""

import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from mathutils import Euler, Matrix, Vector  # noqa: E402

from common import face as F  # noqa: E402
from common import geom as G  # noqa: E402
from common.rig import Bone, blend_poses, mirror_turns, mirrored  # noqa: E402

ID = "bee"
NAME = "Bee"

# --------------------------------------------------------------------------
# Proportions, in kit units (head radius about 1, floor at y = 0)

# The head is a little smaller than the kit's and sits higher, on a short
# visible neck, so the arms have room to rise and the head to tilt.
HEAD_C = (0.0, 1.98, 0.0)
HEAD_R = (0.96, 0.88, 0.90)
BODY_TOP = 1.20
# bottom width, top width, bottom y, depth (front to back), per body shape key.
# The body tapers above the belly (BODY_TAPER), so arms can hang past it.
BODY = {"base": (0.68, 0.34, 0.26, 0.86), "slim": (0.58, 0.30, 0.21, 0.86), "round": (0.74, 0.36, 0.29, (1.06, 0.92))}
BODY_TAPER = 0.8

ARM_Y = 0.92
SHOULDER_X, ELBOW_X, WRIST_X = 0.50, 0.74, 0.98   # the shoulder sits just outside the narrow chest
HAND_R = (0.14, 0.135, 0.13)
HIP = (0.25, 0.40, 0.0)
KNEE = (0.25, 0.25, 0.0)
ANKLE = (0.25, 0.10, 0.0)
WING_HINGE = (0.12, 0.84, -0.33)
STINGER = ((0.0, 0.47, -0.36), (0.0, 0.37, -0.545))

FEELER_ROOT_LOCAL = (0.28, 0.75, 0.19)
FEELER_PTS_LOCAL = [(0, 0, 0), (0.06, 0.28, 0.05), (0.18, 0.52, 0.08), (0.36, 0.62, 0.06)]

FACE = F.FaceSpec(eye_x=23, eye_y=-4, eye_s=1.04, mouth_y=-25, mouth_s=0.82, gaze=(0.072, 0.053))

# Wing outlines (kit), fore above the hinge and hind below it, per shape set.
WINGS = {
    "clear": dict(scale=1.12,
                  fore=[(0, 0), (.3, .3), (.72, .62), (1.12, .8), (1.36, .74), (1.36, .52), (1.08, .26), (.55, .06)],
                  hind=[(0, 0), (.42, -.02), (.8, -.12), (.94, -.3), (.78, -.44), (.42, -.34), (.12, -.14)]),
    "long": dict(scale=1.05,
                 fore=[(0, 0), (.35, .24), (.8, .46), (1.32, .6), (1.6, .54), (1.52, .38), (1.05, .18), (.5, .04)],
                 hind=[(0, 0), (.5, -.03), (.98, -.12), (1.1, -.24), (.84, -.3), (.4, -.2)]),
    "short": dict(scale=1.05,
                  fore=[(0, 0), (.3, .3), (.62, .56), (.88, .62), (.98, .44), (.78, .18), (.36, .03)],
                  hind=[(0, 0), (.36, -.02), (.62, -.12), (.64, -.3), (.4, -.3), (.12, -.12)]),
}
FORE_VEINS = [[(0, 0), (.62, .42), (1.12, .62)], [(.4, .16), (.95, .38)]]
HIND_VEINS = [[(0, 0), (.5, -.14), (.78, -.28)]]
# how each wing sits at rest: tilt back about its span, sweep back about the vertical
FORE_SET = dict(tilt=0.80, sweep=0.50, dz=0.0)
HIND_SET = dict(tilt=-0.32, sweep=0.56, dz=-0.04)

STRIPES = {
    "stripes-two": [(.17, .33), (.47, .62)],
    "stripes-three": [(.15, .25), (.36, .46), (.57, .67)],
    "stripes-four": [(.10, .18), (.28, .36), (.46, .54), (.64, .72)],
    "stripes-band": [(.28, .50)],
    "stripes-tail": [(0.0, .24)],
}

# --------------------------------------------------------------------------
# Kinds and accessories (the manifest's options are written from these)

DARK, LIGHT, PINK = "#1C2030", "#FFFFFF", "#FF7D92"


def mix(a, b, t):
    a, b = int(a.lstrip("#"), 16), int(b.lstrip("#"), 16)
    ch = [round(((a >> s) & 255) + (((b >> s) & 255) - ((a >> s) & 255)) * t) for s in (16, 8, 0)]
    return "#%02X%02X%02X" % tuple(ch)


def kind(id_, name, a, b, show, limb, shape=None, feeler=None, rim=None, wing="#D4EBFF",
         wing_alpha=0.5, face=None, tail=None, note=""):
    colours = {
        "body": a, "stripe": b, "tail": tail or b, "limb": limb,
        "face-patch": face or a,
        "wing": wing, "wing-vein": rim or mix(b, "#9FB4D0", 0.55),
    }
    return dict(id=id_, name=name, note=note, show=show, colours=colours,
                wing_alpha=wing_alpha, shapes=shape or {})


KINDS = [
    kind("own", "Own colours", "#FFCB3D", "#2B3040", ["stripes-two", "wings-clear", "stinger"], "#2B3040",
         note="A round bee in the assistant's two colours, two clean stripes."),
    kind("honey", "Honey bee", "#F2B33D", "#3B2A20", ["stripes-three", "wings-long", "stinger"], "#3B2A20",
         shape={"body-slim": 1.0}, wing="#FFF1D6",
         note="Amber and slim, with three thin brown stripes and long narrow wings."),
    kind("bumble", "Bumblebee", "#FFD23F", "#24242C", ["stripes-band", "stripes-tail", "ruff", "wings-short"],
         "#24242C", shape={"body-round": 1.0}, tail="#F4F1EA",
         note="Round and fuzzy, one broad black band, a yellow ruff and a white tail."),
    kind("redtail", "Red-tailed bumblebee", "#2E2D38", "#F0602E", ["stripes-tail", "ruff", "face-patch", "wings-short"],
         "#2E2D38", shape={"body-round": 1.0}, rim="#8A93A8", face="#F3D8C4",
         note="A soft black bumblebee with a pale face and a bright red-orange tail."),
    kind("carpenter", "Carpenter bee", "#2A2A34", "#6E5BE8", ["face-patch", "wings-clear", "stinger"], "#2A2A34",
         shape={"body-slim": 0.43}, rim="#4B3DB8", wing="#6E5BE8", wing_alpha=0.62, face="#D6D0EE",
         note="Glossy black with a pale face, no stripes, and dark blue-violet wings."),
    kind("orchid", "Orchid bee", "#2CC98C", "#147C8C", ["stripes-three", "wings-clear", "stinger"], "#147C8C",
         shape={"body-slim": 0.71}, wing="#E8FFF2",
         note="Shining metallic green with fine teal bands and a long body."),
    kind("blueband", "Blue-banded bee", "#34343F", "#56C8F5", ["stripes-four", "face-patch", "wings-clear", "stinger"],
         "#34343F", shape={"body-slim": 0.57}, rim="#8A93A8", face="#D2E8F2",
         note="A dark bee with a pale face and four bright blue bands."),
]

ACCESSORIES = [
    dict(id="none", name="None", show=[]),
    dict(id="flower", name="Flower on the head", show=["acc-flower"]),
    dict(id="crown", name="Tiny crown", show=["acc-crown"]),
    dict(id="scarf", name="Scarf", show=["acc-scarf"]),
    dict(id="pollen", name="Pollen baskets", show=["acc-pollen"]),
]

FIXED_COLOURS = {
    "face-dark": DARK, "face-light": LIGHT, "tongue": PINK, "blush": PINK,
    "accessory-pink": "#FF7FA2", "accessory-gold": "#FFBE3A",
}
ALPHA = {"blush": 0.42}
DOUBLE_SIDED = {"wing", "wing-vein"}

# --------------------------------------------------------------------------
# Skeleton


def bones():
    hx, hy, hz = HIP
    b = [
        Bone("hips", (0, 0.40, 0), (0, 0.56, 0)),
        Bone("spine", (0, 0.56, 0), (0, 0.76, 0), "hips"),
        Bone("chest", (0, 0.76, 0), (0, 1.00, 0), "spine"),
        Bone("neck", (0, 1.00, 0), (0, 1.10, 0), "chest"),
        Bone("head", (0, 1.10, 0), (0, 2.40, 0), "neck"),
        Bone("shoulder.L", (0.10, ARM_Y, 0), (SHOULDER_X, ARM_Y, 0), "chest"),
        Bone("upperArm.L", (SHOULDER_X, ARM_Y, 0), (ELBOW_X, ARM_Y, 0), "shoulder.L"),
        Bone("lowerArm.L", (ELBOW_X, ARM_Y, 0), (WRIST_X, ARM_Y, 0), "upperArm.L"),
        Bone("hand.L", (WRIST_X, ARM_Y, 0), (WRIST_X + 0.17, ARM_Y, 0), "lowerArm.L"),
        Bone("upperLeg.L", HIP, KNEE, "hips"),
        Bone("lowerLeg.L", KNEE, ANKLE, "upperLeg.L"),
        Bone("foot.L", ANKLE, (hx, 0.06, 0.22), "lowerLeg.L", roll=(0, 0, 1)),
    ]
    fp = feeler_points(1)
    b += [Bone(f"feeler.L.{i + 1}", fp[i], fp[i + 1], "head" if i == 0 else f"feeler.L.{i}") for i in range(3)]
    for which, st in (("fore", FORE_SET), ("hind", HIND_SET)):
        M = wing_matrix(1, st)
        h = Vector(WING_HINGE) + Vector((0, 0, st["dz"]))
        tail = h + M @ Vector((0.55, 0, 0))
        roll = G.K(M @ Vector((0, 1, 0))) - G.K((0, 0, 0))
        b.append(Bone(f"wing-{which}.L.1", tuple(h), tuple(tail), "chest", roll=tuple(roll)))
    b.append(Bone("stinger.1", STINGER[0], STINGER[1], "hips"))
    return mirrored(b)


def feeler_points(s):
    th = -s * 0.12
    c, sn = math.cos(th), math.sin(th)
    out = []
    for x, y, z in FEELER_PTS_LOCAL:
        x *= s
        xr, yr = x * c - y * sn, x * sn + y * c
        out.append((HEAD_C[0] + s * FEELER_ROOT_LOCAL[0] + xr, HEAD_C[1] + FEELER_ROOT_LOCAL[1] + yr,
                    HEAD_C[2] + FEELER_ROOT_LOCAL[2] + z))
    return out


def wing_matrix(s, st):
    """Kit-space rotation of a wing: span along +x (mirrored for s = -1),
    chord along +y, tilted back about the span, then swept back."""
    tilt = Matrix.Rotation(-st["tilt"], 3, "X")
    sweep = Matrix.Rotation(s * st["sweep"], 3, "Y")
    mir = Matrix.Diagonal((s, 1, 1))
    return sweep @ tilt @ mir


# --------------------------------------------------------------------------
# Body profile


def body_radius(t, prop="base"):
    wb, wt = BODY[prop][:2]
    return (wb + (wt - wb) * G.smoothstep(t) ** BODY_TAPER) * math.sin(math.pi * min(1.0, max(0.0, t))) ** 0.5


def body_height(t, prop="base"):
    y0 = BODY[prop][2]
    return y0 + (BODY_TOP - y0) * t


def body_normal(t, prop="base"):
    e = 1e-3
    t0, t1 = max(0.0, t - e), min(1.0, t + e)
    dr = body_radius(t1, prop) - body_radius(t0, prop)
    dy = body_height(t1, prop) - body_height(t0, prop)
    n = Vector((dy, -dr))
    return n.normalized() if n.length > 0 else Vector((0, -1))


def shell(t0, t1, prop, bulge=0.016, dip=0.004, nu=32, nv=6, centre_ring=None):
    """A band lying on the body between t0 and t1, raised a little in the
    middle and tucked in at its edges. t0 = 0 makes a cap over the bottom."""
    cap = t0 <= 0.0

    def off(v):
        if cap:
            return bulge * max(0.0, math.cos(math.pi / 2 * v)) ** 0.3 - dip
        return bulge * max(0.0, math.sin(math.pi * v)) ** 0.3 - dip

    def fn(u, v):
        t = t0 + (t1 - t0) * v
        r, y = body_radius(t, prop), body_height(t, prop)
        n = body_normal(t, prop)
        o = off(v)
        R, Y = max(0.0, r + n.x * o), y + n.y * o
        a = G.TAU * u
        ca = math.cos(a)
        return (R * math.sin(a), Y, R * ca * G.depth_at(BODY[prop][3], ca))
    return G.grid_surface(fn, nu, nv, pole0=cap)


# --------------------------------------------------------------------------
# Parts


def with_props(builder):
    """Run builder(prop) for base, slim and round; return base verts, faces
    and shape keys body-slim / body-round."""
    v0, f0 = builder("base")
    vs, _ = builder("slim")
    vr, _ = builder("round")
    return v0, f0, {"body-slim": vs, "body-round": vr}


def build_parts():
    """Every part of every kind and accessory. Returns a list of Part."""
    P = []
    head = F.HeadSurface(HEAD_C, HEAD_R)

    p = G.Part("head", bone="head", group="always")
    p.add(*G.ellipsoid(HEAD_C, HEAD_R, nu=40, nv=24), "body")
    P.append(p)

    p = G.Part("body", group="always")

    def body_fn(prop):
        return G.lathe(lambda t: body_radius(t, prop), lambda t: body_height(t, prop), depth=BODY[prop][3], nu=32, nv=22)
    v, f, k = with_props(body_fn)
    p.add(v, f, "body", k)
    P.append(p)

    for group, bands in STRIPES.items():
        p = G.Part(group, group=group)
        for t0, t1 in bands:
            mat = "tail" if t0 <= 0.0 else "stripe"
            rows = max(3, min(6, round((t1 - t0) / 0.035)))
            v, f, k = with_props(lambda prop, t0=t0, t1=t1, rows=rows: shell(t0, t1, prop, nv=rows))
            p.add(v, f, mat, k)
        P.append(p)

    # ruff: a soft fluffy band at the top of the body (bumblebees). Small tufts
    # that vary round the band and across it, so it reads as fuzz, not ribs.
    p = G.Part("ruff", group="ruff")

    def ruff_fn(prop):
        t = 0.8
        cy, R, d = body_height(t, prop) - 0.02, body_radius(t, prop) * 0.95, BODY[prop][3]

        def fn(u, v):
            a, b = G.TAU * u, G.TAU * v
            fuzz = (1 + 0.11 * math.cos(29 * a + 3 * b) + 0.08 * math.cos(43 * a - 2 * b + 1.0)
                    + 0.06 * math.cos(13 * a + 5 * b + 2.0))
            r = 0.125 * fuzz
            rad = R + r * math.cos(b)
            ca = math.cos(a)
            return (rad * math.sin(a), cy + 0.85 * r * math.sin(b), rad * ca * G.depth_at(d, ca))
        nu, nv = 80, 12
        verts = [fn(i / nu, j / nv) for j in range(nv) for i in range(nu)]
        faces = []
        for j in range(nv):
            for i in range(nu):
                a0, a1 = j * nu + i, j * nu + (i + 1) % nu
                b0, b1 = ((j + 1) % nv) * nu + i, ((j + 1) % nv) * nu + (i + 1) % nu
                faces.append((a0, b0, b1, a1))
        return verts, faces
    v, f, k = with_props(ruff_fn)
    p.add(v, f, "body", k)
    P.append(p)

    p = G.Part("face-patch", bone="head", group="face-patch")
    p.add(*F.angular_patch(head, 0, -10, 46, 36, 0.006), "face-patch")
    P.append(p)

    face = F.build_face(head, FACE, dict(dark="face-dark", light="face-light", tongue="tongue", blush="blush"))
    face.info["group"] = "always"
    P.append(face)

    for s, side in ((1, "L"), (-1, "R")):
        p = G.Part(f"arm.{side}", group="always")
        p.add(*G.tube([(s * 0.26, ARM_Y, 0), (s * ELBOW_X, ARM_Y, 0), (s * (WRIST_X + 0.02), ARM_Y, 0)],
                      lambda q: 0.115 - 0.017 * q, ring=14, seg=14), "body")
        P.append(p)
        p = G.Part(f"hand.{side}", bone=f"hand.{side}", group="always")
        p.add(*G.ellipsoid((s * (WRIST_X + 0.075), ARM_Y, 0), HAND_R, nu=16, nv=10), "limb")
        P.append(p)
        p = G.Part(f"leg.{side}", group="always")
        p.add(*G.tube([(s * HIP[0], 0.46, 0), (s * KNEE[0], KNEE[1], 0), (s * ANKLE[0], ANKLE[1] - 0.01, 0)],
                      0.1, ring=12, seg=10), "limb")
        P.append(p)
        p = G.Part(f"foot.{side}", bone=f"foot.{side}", group="always")
        p.add(*G.ellipsoid((s * HIP[0], 0.078, 0.055), (0.13, 0.078, 0.185), nu=16, nv=10), "limb")
        P.append(p)
        fp = feeler_points(s)
        p = G.Part(f"feeler.{side}", group="always")
        root_in = tuple(Vector(fp[0]) + (Vector(fp[0]) - Vector(fp[1])).normalized() * 0.06)
        p.add(*G.tube([root_in] + fp, lambda q: 0.04 - 0.012 * q, ring=8, seg=18), "limb")
        p.add(*G.ellipsoid(fp[-1], (0.095, 0.095, 0.095), nu=12, nv=8), "limb")
        P.append(p)

    for set_name, W in WINGS.items():
        for s, side in ((1, "L"), (-1, "R")):
            for which, st, veins in (("fore", FORE_SET, FORE_VEINS), ("hind", HIND_SET, HIND_VEINS)):
                p = G.Part(f"wing-{which}.{side}@{set_name}", bone=f"wing-{which}.{side}.1",
                           group=f"wings-{set_name}", kind_part=f"wing-{which}.{side}")
                wing_part(p, W[which], W["scale"], veins, s, st)
                P.append(p)

    p = G.Part("stinger", bone="stinger.1", group="stinger")
    p.add(*G.tube([STINGER[0], STINGER[1]], lambda q: 0.075 * (1 - q) ** 0.9 + 0.006, ring=12, seg=6,
                  cap1=True, cap_rings=2), "stripe")
    P.append(p)

    P += accessories(head)
    return P


def wing_part(p, outline, scale, veins, s, st):
    """A clear wing: a tinted pane, a darker rim and a few veins, curved a
    little, hinged at WING_HINGE."""
    M = wing_matrix(s, st)
    h = Vector((s * WING_HINGE[0], WING_HINGE[1], WING_HINGE[2] + st["dz"]))
    pts = G.smooth_outline([(x * scale, y * scale) for x, y in outline], 36)

    def place(x, y, z=0.0):
        bend = -0.07 * x * x
        return tuple(h + M @ Vector((x, y, z + bend)))

    rim_in = G.inset(pts, 0.035)
    sv, sf = G.sheet(rim_in, rings=3)
    p.add([place(x, y) for x, y in sv], sf, "wing")
    rv, rf = G.strip(pts, rim_in)
    if G.polygon_area(pts) < 0:
        rf = [tuple(reversed(f)) for f in rf]
    p.add([place(x, y) for x, y in rv], rf, "wing-vein")
    for path in veins:
        vv, vf = G.ribbon([(x * scale, y * scale) for x, y in path], 0.011, n=14)
        p.add([place(x, y, 0.004) for x, y in vv], vf, "wing-vein")  # one side: the pane is see-through


def accessories(head):
    P = []
    hc = Vector(HEAD_C)

    def local(pos, rot, scale):
        return Matrix.Translation(hc + Vector(pos)) @ Euler(rot, "XYZ").to_matrix().to_4x4() @ Matrix.Scale(scale, 4)

    def on_head(direction, lift, scale, spin=0.0):
        """A frame standing on the head's surface, seen from its centre along direction."""
        q = head.surface(Vector(direction))
        n = head.normal(q)
        rot = Vector((0, 0, 1)).rotation_difference(n).to_matrix().to_4x4() @ Matrix.Rotation(spin, 4, "Z")
        return Matrix.Translation(q + n * lift) @ rot @ Matrix.Scale(scale, 4)

    # flower on the side of the head, on the figure's right, clear of the feeler:
    # five round petals and a big centre, so it reads at a small size
    p = G.Part("acc-flower", bone="head", group="acc-flower")
    M = on_head((-0.78, 0.42, 0.46), 0.0, 1.25, spin=0.3)
    for i in range(5):
        a = i / 5 * G.TAU
        v, f = G.ellipsoid((math.cos(a) * 0.17, math.sin(a) * 0.17, 0.02), (0.135, 0.135, 0.055), nu=14, nv=8)
        p.add(G.transform(v, M), f, "accessory-pink")
    v, f = G.ellipsoid((0, 0, 0.06), (0.095, 0.095, 0.065), nu=12, nv=8)
    p.add(G.transform(v, M), f, "accessory-gold")
    P.append(p)

    # a crown on the top of the head, tipped back a little: a band, five tall
    # points with round tips, and a gem in front
    p = G.Part("acc-crown", bone="head", group="acc-crown")
    M = on_head((0, 1.0, -0.22), -0.03, 1.1) @ Matrix.Rotation(math.pi / 2, 4, "X")
    prof = [(0.25, 0.0), (0.29, 0.0), (0.29, 0.15), (0.25, 0.15)]

    def band(u, v):
        k = v * 4
        i = int(k) % 4
        t = k - int(k)
        a0, a1 = prof[i], prof[(i + 1) % 4]
        r = a0[0] + (a1[0] - a0[0]) * t
        y = a0[1] + (a1[1] - a0[1]) * t
        a = G.TAU * u
        return (r * math.sin(a), y, r * math.cos(a))
    us = 40
    verts, faces = [], []
    for j in range(16):
        for i in range(us):
            verts.append(band(i / us, j / 16))
    for j in range(16):
        for i in range(us):
            a = j * us + i
            b = j * us + (i + 1) % us
            c = ((j + 1) % 16) * us + (i + 1) % us
            d = ((j + 1) % 16) * us + i
            faces.append((a, b, c, d))
    p.add(G.transform(verts, M), faces, "accessory-gold")
    for j in range(5):
        c = j / 5 * G.TAU
        base = (math.sin(c) * 0.27, 0.13, math.cos(c) * 0.27)
        tip = (math.sin(c) * 0.28, 0.38, math.cos(c) * 0.28)
        v, f = G.tube([base, tip], lambda q: 0.075 * (1 - q) + 0.014, ring=10, seg=4, cap_rings=2)
        p.add(G.transform(v, M), f, "accessory-gold")
        v, f = G.ellipsoid(tip, (0.055, 0.055, 0.055), nu=10, nv=6)
        p.add(G.transform(v, M), f, "accessory-gold")
    v, f = G.ellipsoid((0, 0.075, 0.30), (0.065, 0.065, 0.035), nu=12, nv=8)
    p.add(G.transform(v, M), f, "accessory-pink")
    P.append(p)

    # scarf round the neck, just under the head, one flat end hanging at the front
    p = G.Part("acc-scarf", group="acc-scarf")
    t = 0.80

    def scarf_ring(prop):
        return G.torus_ring((0, body_height(t, prop), 0), body_radius(t, prop) + 0.025, 0.065, nu=40, nv=10,
                            depth=BODY[prop][3])
    v, f, k = with_props(scarf_ring)
    p.add(v, f, "accessory-pink", k)
    y = body_height(t)
    x = -0.17
    zf = math.sqrt(max(0.0, body_radius(0.66) ** 2 - x * x)) * BODY["base"][3] + 0.06
    M = Matrix.Translation(Vector((x, y - 0.15, zf))) @ Matrix.Rotation(-0.32, 4, "X") @ Matrix.Rotation(0.12, 4, "Z")
    v, f = G.ellipsoid((0, 0, 0), (0.075, 0.15, 0.032), nu=14, nv=10)
    p.add(G.transform(v, M), f, "accessory-pink")
    P.append(p)

    # pollen baskets on the outside of the shins
    for s, side in ((1, "L"), (-1, "R")):
        p = G.Part(f"acc-pollen.{side}", bone=f"lowerLeg.{side}", group="acc-pollen")
        p.add(*G.ellipsoid((s * 0.42, 0.235, 0.0), (0.085, 0.095, 0.085), nu=14, nv=10), "accessory-gold")
        P.append(p)
    return P


# --------------------------------------------------------------------------
# Skinning: which bones move which part


def skin_rules():
    """part name -> how to weight it. Rigid parts carry `bone` in their info."""
    body_chain = dict(points=[(0, 0.40, 0), (0, 0.56, 0), (0, 0.76, 0), (0, 1.00, 0), (0, 1.12, 0)],
                      bones=["hips", "spine", "chest", "neck"], blend=0.07)
    R = {"body": body_chain, "ruff": body_chain, "acc-scarf": body_chain}
    for g in STRIPES:
        R[g] = body_chain
    for s, side in ((1, "L"), (-1, "R")):
        R[f"arm.{side}"] = dict(points=[(s * 0.10, ARM_Y, 0), (s * SHOULDER_X, ARM_Y, 0), (s * ELBOW_X, ARM_Y, 0),
                                        (s * WRIST_X, ARM_Y, 0)],
                                bones=[f"shoulder.{side}", f"upperArm.{side}", f"lowerArm.{side}"], blend=0.07)
        R[f"leg.{side}"] = dict(points=[HIP if s > 0 else (-HIP[0], HIP[1], 0), (s * KNEE[0], KNEE[1], 0),
                                        (s * ANKLE[0], ANKLE[1], 0)],
                                bones=[f"upperLeg.{side}", f"lowerLeg.{side}"], blend=0.05,
                                parent="hips", parent_blend=0.05)
        fp = feeler_points(s)
        R[f"feeler.{side}"] = dict(points=fp, bones=[f"feeler.{side}.{i}" for i in (1, 2, 3)], blend=0.06,
                                   parent="head", parent_blend=0.05)
    return R


# --------------------------------------------------------------------------
# Joint limits (degrees, in the rotation terms of common.rig.rotation).
# Found with the validator and checked by eye; written into the manifest.

LIMITS = {
    "head": {"x": (-10, 20), "z": (-35, 35), "y": (-15, 15)},
    "neck": {"x": (-4, 10), "z": (-15, 15), "y": (-5, 5)},
    "upperArm.LR": {"y": (-50, 56), "z": (-90, 25)},
    "shoulder.LR": {"y": (0, 10), "z": (-30, 15)},
    "lowerArm.LR": {"z": (-120, 0), "y": (-40, 0)},
    "upperLeg.LR": {"x": (-40, 30)},
    "lowerLeg.LR": {"x": (0, 75)},
    "wing-fore.LR.1": {"z": (-30, 30)},
    "wing-hind.LR.1": {"z": (-30, 30)},
}

# --------------------------------------------------------------------------
# Poses and clips. A pose is {bone: [(axis, degrees), ...]}; '.LR' mirrors.
# One-sided poses are written in the left side's terms and moved with right().

ARM_REST = {"upperArm.L": [("y", 56), ("z", -6)], "lowerArm.L": [("z", -12)]}
STAND = {
    "upperArm.LR": [("y", 56), ("z", -6)],
    "lowerArm.LR": [("z", -12)],
}
# a hand held up beside the head, palm out
ARM_WAVE = {"upperArm.L": [("y", -40), ("z", -10)], "lowerArm.L": [("y", -14)], "hand.L": [("y", 0)]}
# a hand under the chin, the elbow forward
ARM_THINK = {"shoulder.L": [("z", -20)], "upperArm.L": [("y", -30), ("z", -40)],
             "lowerArm.L": [("z", -80), ("y", -40)]}
# both hands held together in front of the chest
HANDS_TOGETHER = {"shoulder.LR": [("z", -30)], "upperArm.LR": [("z", -76), ("y", 40)], "lowerArm.LR": [("z", -40)]}
ARM_POINT_FORWARD = {"upperArm.L": [("z", -88), ("y", 0)], "lowerArm.L": [("z", -4)]}
ARM_POINT_SIDE = {"upperArm.L": [("y", -6), ("z", -10)], "lowerArm.L": [("z", -4)]}


def right(pose_l):
    """Write a one-sided pose in the left side's terms and put it on the right."""
    return {k.replace(".L", ".R"): mirror_turns(v) for k, v in pose_l.items()}


def ease_in_out(t, a, b):
    """0 before a, 1 after b, smooth between."""
    return G.smoothstep((t - a) / (b - a)) if b > a else float(t >= b)


def wave(t):
    """The right hand raised beside the head, waving three times."""
    up = ease_in_out(t, 0.0, 0.18) * (1 - ease_in_out(t, 0.82, 1.0))
    sw = math.sin((t - 0.18) / 0.64 * 3 * G.TAU) if 0.18 < t < 0.82 else 0.0
    rest = right({**ARM_REST, "hand.L": [("y", 0)]})
    raised = right(ARM_WAVE)
    p = blend_poses(rest, raised, up)
    p["lowerArm.R"] = p["lowerArm.R"] + mirror_turns([("y", 8 * sw * up)])
    p["hand.R"] = mirror_turns([("y", (6 - 16 * sw) * up)])
    p["upperArm.R"] = p["upperArm.R"] + mirror_turns([("z", 4 * sw * up)])
    p.update({k: list(v) for k, v in ARM_REST.items()})
    p.update({"head": [("y", 8 * up), ("z", -8 * up)], "chest": [("y", 3 * up)],
              "feeler.LR.2": [("x", 4 * sw * up)], "feeler.LR.3": [("x", 6 * sw * up)]})
    return p


def think(t):
    """A hand at the chin, the head tilted towards it, a slow sway."""
    a = math.sin(t * G.TAU)
    p = {k: list(v) for k, v in ARM_REST.items()}
    p.update(right(ARM_THINK))
    p["hand.R"] = mirror_turns([("y", 3 * a)])
    p.update({"head": [("y", -6 + 1.5 * a), ("x", 4)], "chest": [("x", 2)],
              "feeler.LR.1": [("x", -6)], "feeler.LR.2": [("x", -6 + 3 * a)], "feeler.LR.3": [("x", -8 + 4 * a)]})
    return p


def wind_down(t):
    """A yawn and a stretch: arms up, head back, then settling, a little sleepy."""
    up = ease_in_out(t, 0.05, 0.3) * (1 - ease_in_out(t, 0.62, 0.85))
    shiver = math.sin(t * G.TAU * 6) * ease_in_out(t, 0.3, 0.4) * (1 - ease_in_out(t, 0.5, 0.62))
    droop = ease_in_out(t, 0.75, 1.0)
    stretched = {"upperArm.LR": [("y", -48), ("z", 10)], "lowerArm.LR": [("z", -8)], "shoulder.LR": [("y", 0)]}
    p = blend_poses(STAND, stretched, up)
    p.update({"chest": [("x", -5 * up + 4 * droop)], "spine": [("x", -3 * up)],
              "head": [("x", -9 * up + 10 * droop + 1.5 * shiver), ("y", 4 * droop)],
              "neck": [("x", -3 * up)],
              "wing-fore.LR.1": [("z", -20 * up + 10 * droop)], "wing-hind.LR.1": [("z", -20 * up + 10 * droop)],
              "feeler.LR.1": [("x", -8 * up + 10 * droop)], "feeler.LR.2": [("x", -6 * up + 12 * droop)],
              "feeler.LR.3": [("x", -6 * up + 14 * droop)]})
    return p


def with_stand(extra):
    p = {k: list(v) for k, v in STAND.items()}
    for k, v in extra.items():
        if k == "loc":
            p["loc"] = v
        else:
            p[k] = p.get(k, []) + list(v)
    return p


def idle(t):
    a = math.sin(t * G.TAU)
    b = math.sin(t * G.TAU * 2 + 0.6)
    return with_stand({
        "chest": [("x", 1.2 * a)], "spine": [("x", 0.6 * a)],
        "head": [("x", -1.2 * a), ("y", 1.5 * math.sin(t * G.TAU + 1.0))],
        "upperArm.LR": [("y", -1.5 * a)],
        "wing-fore.LR.1": [("z", 3 * b)], "wing-hind.LR.1": [("z", 3 * b)],
        "feeler.LR.1": [("x", 4 * math.sin(t * G.TAU + 0.4))], "feeler.LR.2": [("x", 5 * math.sin(t * G.TAU + 1.2))],
        "feeler.LR.3": [("x", 6 * math.sin(t * G.TAU + 2.0))],
    })


def nod(t):
    e = math.sin(t * G.TAU * 2) * math.sin(math.pi * t)
    return with_stand({"head": [("x", 14 * max(0, e) - 4 * max(0, -e))], "neck": [("x", 4 * e)],
                       "feeler.LR.2": [("x", -8 * e)], "feeler.LR.3": [("x", -10 * e)]})


def shake(t):
    e = math.sin(t * G.TAU * 2) * math.sin(math.pi * t)
    return with_stand({"head": [("z", 24 * e)], "neck": [("z", 8 * e)],
                       "feeler.LR.2": [("z", -8 * e)], "feeler.LR.3": [("z", -10 * e)]})


def walk(t):
    ph = t * G.TAU
    s = math.sin(ph)
    c = math.cos(ph)
    lift_l = max(0.0, math.sin(ph + math.pi / 2))
    lift_r = max(0.0, math.sin(ph - math.pi / 2))
    return {
        "upperLeg.L": [("x", -24 * s)], "upperLeg.R": [("x", 24 * s)],
        "lowerLeg.L": [("x", 30 * lift_l)], "lowerLeg.R": [("x", 30 * lift_r)],
        "foot.L": [("x", -10 * lift_l + 6 * s)], "foot.R": [("x", -10 * lift_r - 6 * s)],
        "hips": [("y", 3 * s), ("z", 4 * s)],
        "spine": [("z", -3 * s)],
        "chest": [("x", 2)],
        "head": [("y", -2 * s)],
        "upperArm.L": [("y", 52), ("z", -8 + 10 * s)], "upperArm.R": [("y", -52), ("z", 8 + 10 * s)],
        "lowerArm.LR": [("z", -16)],
        "wing-fore.LR.1": [("z", 2 * math.sin(2 * ph))], "wing-hind.LR.1": [("z", 2 * math.sin(2 * ph))],
        "feeler.LR.2": [("x", 5 * math.sin(2 * ph))], "feeler.LR.3": [("x", 6 * math.sin(2 * ph + 0.5))],
        "loc": {"hips": (0, 0.025 * abs(c) - 0.02, 0)},
    }


def buzz(t, amp=22, beats=4):
    b = math.sin(t * G.TAU * beats)
    return with_stand({"wing-fore.LR.1": [("z", -amp * b)], "wing-hind.LR.1": [("z", -amp * 0.9 * b)],
                       "feeler.LR.3": [("x", 3 * b)]})


def hover(t):
    ph = t * G.TAU
    b = math.sin(ph * 15)  # 15 beats in 2 s: 7.5 a second at 30 frames a second
    return {
        "loc": {"hips": (0, 0.30 + 0.05 * math.sin(ph), 0)},
        "hips": [("x", 4 + 2 * math.sin(ph))],
        "upperLeg.LR": [("x", -12 - 4 * math.sin(ph + 0.6))],
        "lowerLeg.LR": [("x", 26 + 6 * math.sin(ph + 1.0))],
        "foot.LR": [("x", 28)],
        "upperArm.LR": [("y", 40 + 4 * math.sin(ph)), ("z", -14)],
        "lowerArm.LR": [("z", -28)],
        "head": [("x", -3 - 2 * math.sin(ph + 0.4))],
        "wing-fore.LR.1": [("z", -22 * b)], "wing-hind.LR.1": [("z", -20 * b)],
        "feeler.LR.2": [("x", -6 - 4 * math.sin(ph))], "feeler.LR.3": [("x", -8 - 5 * math.sin(ph + 0.3))],
    }


def listen(t):
    return with_stand({"chest": [("x", 6)], "spine": [("x", 3)], "head": [("y", 12), ("x", 4)],
                       "feeler.LR.1": [("x", 10)], "feeler.LR.2": [("x", 8)]})


def asleep(t):
    a = math.sin(t * G.TAU)
    return with_stand({"chest": [("x", 7 + 1.5 * a)], "head": [("x", 16 + 1.5 * a), ("y", 10)],
                       "neck": [("x", 5)],
                       "wing-fore.LR.1": [("z", 24)], "wing-hind.LR.1": [("z", 24)],
                       "feeler.LR.1": [("x", 14)], "feeler.LR.2": [("x", 18)], "feeler.LR.3": [("x", 18)]})


# name: (function of t in [0, 1), frames at 30 a second, loops). The eight
# clips of animation.md are stand, idle, listen, think, asleep, hover (fly),
# wave and wind-down; walk, nod, shake and buzz are extra.
CLIPS = {
    "stand": (lambda t: with_stand({}), 1, False),
    "idle": (idle, 90, True),
    "listen": (listen, 1, False),
    "think": (think, 90, True),
    "asleep": (asleep, 90, True),
    "hover": (hover, 60, True),
    "walk": (walk, 32, True),
    "wave": (wave, 72, False),
    "wind-down": (wind_down, 96, False),
    "nod": (nod, 36, False),
    "shake": (shake, 42, False),
    "buzz": (buzz, 16, True),
}


def _yawn(t):
    """The wind-down's face: a yawn while the arms stretch, then sleepy."""
    up = ease_in_out(t, 0.05, 0.3) * (1 - ease_in_out(t, 0.62, 0.85))
    return {"aa": up, "blink": 0.85 * up, "relaxed": ease_in_out(t, 0.7, 1.0)}


# The face that belongs to a clip: written into its .vrma as expression
# tracks and a look-at target (lookUp etc.), and drawn on its contact sheet.
CLIP_FACE = {
    "think": lambda t: {"lookUp": 0.6},
    "asleep": lambda t: {"blink": 1.0},
    "wind-down": _yawn,
}

# Stress poses for the clipping check: the gestures and the joint limits at their ends.
STRESS = {
    "arms-rest": dict(STAND),
    "arms-up": {"upperArm.LR": [("y", -50), ("z", 0)], "lowerArm.LR": [("z", -10)], "head": [("x", -6)]},
    "arms-forward": {"upperArm.LR": [("z", -90), ("y", 0)], "lowerArm.LR": [("z", -4)]},
    "arms-back": {"upperArm.LR": [("y", 56), ("z", 25)]},
    "wave-high": {**ARM_REST, **right({**ARM_WAVE, "lowerArm.L": [("y", -22)], "hand.L": [("y", -10)]}),
                  "head": [("y", 8), ("z", -8)]},
    "wave-low": {**ARM_REST, **right({**ARM_WAVE, "lowerArm.L": [("y", -6)], "hand.L": [("y", 22)]}),
                 "head": [("y", 8), ("z", -8)]},
    "think": {**ARM_REST, **right(ARM_THINK), "head": [("y", -7.5), ("x", 4)]},
    "hands-together": dict(HANDS_TOGETHER),
    "point-forward": {**ARM_REST, **right(ARM_POINT_FORWARD)},
    "point-side": {**ARM_REST, **right(ARM_POINT_SIDE)},
    "point-both-sides": {**ARM_POINT_SIDE, **right(ARM_POINT_SIDE)},
    "crouch": {**STAND, "upperLeg.LR": [("x", -40)], "lowerLeg.LR": [("x", 75)], "foot.LR": [("x", -35)],
               "chest": [("x", 10)], "loc": {"hips": (0, -0.075, 0.05)}},
    "head-left": {**STAND, "head": [("z", 35)], "neck": [("z", 15)]},
    "head-right": {**STAND, "head": [("z", -35)], "neck": [("z", -15)]},
    "head-tilt-left": {**STAND, "head": [("y", 15)], "neck": [("y", 5)]},
    "head-tilt-right": {**STAND, "head": [("y", -15)], "neck": [("y", -5)]},
    "head-down": {**STAND, "head": [("x", 20)], "neck": [("x", 10)]},
    "head-up": {**STAND, "head": [("x", -10)], "neck": [("x", -4)]},
    "head-turn-tilt": {**STAND, "head": [("z", 35), ("y", 15), ("x", 4)], "neck": [("z", 15), ("y", 2)]},
    "wings-open": {**STAND, "wing-fore.LR.1": [("z", -30)], "wing-hind.LR.1": [("z", -30)]},
    "wings-folded": {**STAND, "wing-fore.LR.1": [("z", 30)], "wing-hind.LR.1": [("z", 30)]},
}

GESTURES = ["arms-rest", "wave-high", "think", "hands-together", "point-forward", "point-side", "arms-up",
            "head-tilt-left", "head-tilt-right"]


def gestures_sheet(ctx):
    """The gestures the arm range is for, front and three-quarter, larger than the stress sheet."""
    from common import rig as R
    paths = []
    for n in GESTURES:
        R.apply_pose(ctx["arm"], STRESS[n])
        for az, v in ((0, "front"), (-35, "3/4")):
            paths.append(ctx["tile"](f"gesture-{n}-{v}", f"{n}, {v}", az=az, w=300, h=360))
    return [ctx["montage"](paths, 6, os.path.join(ctx["rd"], "gestures.png"))]


REVIEW_SHEETS = {"gestures": gestures_sheet}

# Parts that are meant to touch: (part A, part B, zone). zone None: anywhere;
# (bone, radius in kit units): only near that bone's head as posed.
ALLOW = [
    ("head", "body", ("neck", 0.62)), ("head", "stripes-*", ("neck", 0.62)),
    ("head", "face*", None), ("head", "face-patch", None), ("face*", "face-patch", None),
    ("body", "stripes-*", None), ("stripes-*", "stripes-*", None),
    ("body", "ruff", None), ("ruff", "stripes-*", None), ("ruff", "head", None),
    ("arm.?", "body", ("upperArm.?", 0.30)), ("arm.?", "stripes-*", ("upperArm.?", 0.30)),
    ("arm.?", "ruff", ("upperArm.?", 0.32)), ("arm.?", "acc-scarf", ("upperArm.?", 0.32)),
    ("hand.?", "arm.?", ("hand.?", 0.2)),
    # a hand may rest on the belly, and an arm lie against it, but not sink in
    ("hand.?", "body", ("hand.?", 0.0)), ("hand.?", "stripes-*", ("hand.?", 0.0)),
    ("hand.?", "ruff", ("hand.?", 0.0)),
    # a hand may rest under the chin (think), touching but not sinking in
    ("hand.?", "head", ("hand.?", 0.0)), ("hand.?", "face", ("hand.?", 0.0)),
    ("hand.?", "face-patch", ("hand.?", 0.0)),
    ("hand.L", "hand.R", ("hand.L", 0.0)),  # hands held together touch
    ("leg.?", "body", ("upperLeg.?", 0.22)), ("leg.?", "stripes-*", ("upperLeg.?", 0.22)),
    ("foot.?", "leg.?", ("foot.?", 0.2)),
    ("feeler.?", "head", ("feeler.?.1", 0.14)),
    ("wing-*", "body", ("wing-*", 0.18)), ("wing-*", "stripes-*", ("wing-*", 0.18)),
    ("wing-fore.?@*", "wing-hind.?@*", ("wing-*", 0.3)),
    ("wing-*", "ruff", ("wing-*", 0.3)), ("wing-*", "acc-scarf", ("wing-*", 0.25)),
    ("stinger", "body", ("stinger.1", 0.12)), ("stinger", "stripes-*", ("stinger.1", 0.12)),
    ("acc-flower", "head", None), ("acc-crown", "head", None),
    ("acc-scarf", "body", None), ("acc-scarf", "head", None), ("acc-scarf", "stripes-*", None),
    ("acc-scarf", "ruff", None),
    ("acc-pollen.?", "leg.?", ("lowerLeg.?", 0.3)),
]


def apply_option_shapes(obj, shapes):
    if obj.data.shape_keys:
        for kb in obj.data.shape_keys.key_blocks:
            if kb.name.startswith("body-"):
                kb.value = shapes.get(kb.name, 0.0)


if __name__ == "__main__":
    from common import pipeline
    pipeline.main(sys.modules[__name__])
