"""The axolotl: a broad flat head with wide-set eyes and a wide gentle smile
(the family face), three feathery gills a side, a chunky body with a soft
belly, and a finned tail resting straight back, its fin running onto the
back. Nine colour presets, from the concept in
docs/design/visual/examples/chibi-designs-4.js (search "var AX").

Run from the repository root:

    blender --background --factory-startup --python figures/axolotl/build.py -- \
        --kind pink --out figures/out/axolotl

Steps can be chosen with --steps (default: build,validate,render,export).
See figures/README.md.
"""

import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

from mathutils import Matrix, Vector  # noqa: E402

from common import face as F  # noqa: E402
from common import geom as G  # noqa: E402
from common.rig import Bone, blend_poses, mirror_turns, mirrored  # noqa: E402

ID = "axolotl"
NAME = "Axolotl"

# --------------------------------------------------------------------------
# Proportions, in kit units (floor at y = 0)

# The head is about 52 % of the standing height: broad and flat, sitting
# squat on a chunky pear of a body with no neck showing. The shoulders sit
# high and wide under the head's sides and the arms are long enough that a
# raised hand clears the head and reaches above its equator.
HEAD_C = (0.0, 1.94, 0.0)
HEAD_R = (0.92, 0.68, 0.80)
HEAD_E, HEAD_F = 2.25, 2.0       # superquadric: a squarer outline seen from above, an oval from the front
HEAD_GAUGE = G.superquadric_gauge(HEAD_R, HEAD_E, HEAD_F)

BODY_Y0, BODY_TOP = 0.27, 1.62    # the top of the body is hidden in the head: no neck
BODY_WB, BODY_WT, BODY_D = 0.70, 0.46, 0.86
BODY_TAPER = 0.8                  # a pear: the belly low and round, the shoulders under the head

ARM_Y = 1.12
SHOULDER_X, ELBOW_X, WRIST_X = 0.52, 0.94, 1.30   # the shoulder at the side of the chunky chest
ARM_R = (0.125, 0.11)             # limb radius at the shoulder and the wrist (family: 0.11 to 0.13)
HAND_R = (0.15, 0.145, 0.14)      # soft mittens
HIP = (0.24, 0.40, 0.0)
KNEE = (0.24, 0.25, 0.0)
ANKLE = (0.24, 0.10, 0.0)
LEG_R = 0.125

# the tail: a centre line from low on the rump, straight back and curving
# gently up; the fin starts on the back (TAIL_FIN_BACK) and runs along it
TAIL_PTS = [(0.0, 0.46, -0.28), (0.0, 0.42, -0.62), (0.0, 0.45, -0.96), (0.0, 0.55, -1.27),
            (0.0, 0.71, -1.52)]
TAIL_R = (0.19, 0.05)
TAIL_FIN_BACK = [(0.0, 0.98, -0.40), (0.0, 0.72, -0.43)]   # where the fin starts, on the back

# the gill stalks: (name, height above the head centre, angle up from level
# in degrees, length); they leave the head at GILL_Z, swept back GILL_BACK
GILLS = [("top", 0.31, 40, 0.60), ("mid", 0.09, 10, 0.65), ("low", -0.12, -20, 0.53)]
GILL_Z = -0.20
GILL_BACK = 0.38
GILL_FILAMENTS = 5                # a side of each stalk

# the family face (common/face.py): large dark eyes with two highlights,
# blush, and the family mouth drawn wider (MOUTH_WIDE) for the axolotl's
# wide gentle smile; the eyes set wide apart
FACE = F.FaceSpec(eye_x=30, eye_y=1, eye_s=1.12, mouth_y=-22, mouth_s=0.78, gaze=(0.072, 0.053),
                  blush_at=(13, -14), blush_r=0.14)
MOUTH_WIDE = 1.45                 # the family mouth's shapes, this much wider (not taller)

# --------------------------------------------------------------------------
# Colour presets (the manifest's option is written from these). Only colours
# change between presets; every preset has the same parts and bones.

# the family's near-black for the eyes and the mouth
EYE = "#17141D"


def preset(id_, name, body, belly, gills, fringe, fin, eye=EYE, mouth=None, note=""):
    colours = {"body": body, "belly": belly, "gills": gills, "fringe": fringe, "fin": fin,
               "eye": eye, "mouth": mouth or eye}
    return dict(id=id_, name=name, note=note, show=[], colours=colours, wing_alpha=1.0, shapes={})


# Each preset: a body, a paler belly, gills clearly deeper than the body, a
# lighter fringe on them, and a fin a shade deeper than the body.
KINDS = [
    preset("pink", "Pink", "#EE9DB6", "#FADBE4", "#E4406F", "#EE7096", "#E27A99",
           note="Leucistic: light pastel pink, a paler belly, deeper pink gills and fin."),
    preset("wild", "Wild", "#94724F", "#D2B48D", "#5C5A2C", "#857C42", "#7D5E40", eye="#1A1512",
           note="Warm brown with olive gills and a sandy belly."),
    preset("gold", "Gold", "#F3BA36", "#F8D98A", "#E85C1C", "#F28A38", "#E69626",
           note="Yellow-gold with orange gills."),
    preset("cyan", "Cyan", "#8CCFE4", "#D2EEF6", "#0E9CC0", "#F27AA8", "#62B8D4",
           note="Icy pale cyan with cyan gills fringed in pink."),
    preset("blue", "Blue", "#4A68DA", "#93AAF2", "#FF8420", "#FFB04E", "#3550C2", eye="#121630",
           note="The rare one: deep blue with orange gills."),
    preset("lavender", "Lavender", "#B39AEC", "#E2D7FA", "#7440D8", "#9B72EA", "#9276E0",
           note="Soft lilac with violet gills."),
    preset("mint", "Mint", "#8ED8B7", "#D6F2E5", "#FF6450", "#FF8E78", "#62C29C",
           note="Pale mint with coral gills."),
    preset("albino", "Albino", "#FBF0EC", "#FFFFFF", "#DE2848", "#EC5672", "#F4BDC7", eye="#561424",
           note="White with red gills and deep red eyes."),
    preset("melanoid", "Melanoid", "#5C546A", "#6E6682", "#7B6E92", "#9286A8", "#4A4358", eye="#110F15",
           note="Soft charcoal all over, gills a shade lighter."),
]
ACCESSORIES = [dict(id="none", name="None", show=[])]
VALIDATE_KINDS = ["pink"]         # the presets differ only in colour: one pass checks them all
KINDS_SHEET = "colours"
KINDS_COLUMNS = 5

FIXED_COLOURS = {"eye-light": "#FFFFFF", "tongue": "#FF7D92", "blush": "#FF6F8E"}
ALPHA = {"blush": 0.42}
# every material keeps the family's roughness (common/materials.py) and no
# specular change, so the export needs no KHR_materials_specular
DOUBLE_SIDED = set()
# the eyes alone are rougher, so they stay near-black under a bright light
# (a broad flat face catches a wide sheen at the family's roughness)
MATERIAL_INPUTS = {"eye": {"Roughness": 0.9}}

RENDER_SHADOW_JITTER = True
RENDER_FULL = dict(target=(0, 0, 0.42), dist=3.9, el=8, lens=60)
RENDER_HEAD = dict(target=(0, -0.05, 0.57), dist=2.2, el=4, lens=70)

# springs for the VRM file: the gills and the tail's last three bones. The
# export adds an end node at each chain's tip (gill-top.L.end, tail.end), so
# every bone listed here swings (VRM never turns a chain's last joint)
SPRINGS = ([dict(name=f"gill-{g}.{s}", bones=[f"gill-{g}.{s}.1", f"gill-{g}.{s}.2"], stiffness=1.2, drag=0.5,
                 radius=0.012)
            for g, *_ in GILLS for s in ("L", "R")]
           + [dict(name="tail", bones=["tail.2", "tail.3", "tail.4"], stiffness=2.0, drag=0.6, radius=0.02)])

# --------------------------------------------------------------------------
# Head surface, gills and tail paths


def head_surface():
    return F.GaugeHead(HEAD_C, HEAD_R, HEAD_GAUGE)


def head_x_at(y, z):
    """x of the head's surface at height y and depth z (head-centred)."""
    lo, hi = 0.0, 2.0
    for _ in range(40):
        m = (lo + hi) / 2
        if HEAD_GAUGE((m, y, z)) < 1.0:
            lo = m
        else:
            hi = m
    return lo


def gill_matrix(s, angle):
    """Kit-space rotation of one stalk: along +x (mirrored for s = -1),
    raised by angle, swept back by GILL_BACK."""
    return Matrix.Rotation(s * GILL_BACK, 3, "Y") @ Matrix.Rotation(s * math.radians(angle), 3, "Z")


def gill_root(s, y):
    x = head_x_at(y, GILL_Z) - 0.05
    return Vector((HEAD_C[0] + s * x, HEAD_C[1] + y, HEAD_C[2] + GILL_Z))


def gill_curve(s, L):
    """The stalk in its own frame: along s * x with a slight upward arc."""
    return [Vector((0, 0, 0)), Vector((s * L * 0.5, 0.035, 0)), Vector((s * L, 0.02, 0))]


def gill_points(s, gill):
    """Root, middle and tip of a stalk in kit space (the bone joints)."""
    _, y, ang, L = gill
    M = gill_matrix(s, ang)
    r = gill_root(s, y)
    return [tuple(r + M @ p) for p in gill_curve(s, L)]


def tail_path():
    return [Vector(p) for p in TAIL_PTS]


# --------------------------------------------------------------------------
# Skeleton


# the centre line: hips, spine, chest, neck and the head's pivot, which sits
# at the head's base a little behind its middle, so the head tips back on
# the body rather than into it
NECK_CHAIN = [(0, 0.40, 0), (0, 0.58, 0), (0, 0.82, 0), (0, 1.20, 0), (0, 1.30, 0)]
HEAD_PIVOT = (0, 1.30, -0.08)     # not joined to the neck: VRM wants the neck and head upright


def bones():
    hx, hy, hz = HIP
    b = [
        Bone("hips", NECK_CHAIN[0], NECK_CHAIN[1]),
        Bone("spine", NECK_CHAIN[1], NECK_CHAIN[2], "hips"),
        Bone("chest", NECK_CHAIN[2], NECK_CHAIN[3], "spine"),
        Bone("neck", NECK_CHAIN[3], NECK_CHAIN[4], "chest"),
        Bone("head", HEAD_PIVOT, (0, HEAD_C[1] + HEAD_R[1], HEAD_PIVOT[2]), "neck"),
        Bone("shoulder.L", (0.10, ARM_Y, 0), (SHOULDER_X, ARM_Y, 0), "chest"),
        Bone("upperArm.L", (SHOULDER_X, ARM_Y, 0), (ELBOW_X, ARM_Y, 0), "shoulder.L"),
        Bone("lowerArm.L", (ELBOW_X, ARM_Y, 0), (WRIST_X, ARM_Y, 0), "upperArm.L"),
        Bone("hand.L", (WRIST_X, ARM_Y, 0), (WRIST_X + 0.15, ARM_Y, 0), "lowerArm.L"),
        Bone("upperLeg.L", HIP, KNEE, "hips"),
        Bone("lowerLeg.L", KNEE, ANKLE, "upperLeg.L"),
        Bone("foot.L", ANKLE, (hx, 0.06, 0.22), "lowerLeg.L", roll=(0, 0, 1)),
    ]
    for g in GILLS:
        p = gill_points(1, g)
        b.append(Bone(f"gill-{g[0]}.L.1", p[0], p[1], "head", roll=(0, 0, 1)))
        b.append(Bone(f"gill-{g[0]}.L.2", p[1], p[2], f"gill-{g[0]}.L.1", roll=(0, 0, 1)))
    b = mirrored(b)
    for i in range(4):
        b.append(Bone(f"tail.{i + 1}", TAIL_PTS[i], TAIL_PTS[i + 1], "hips" if i == 0 else f"tail.{i}",
                      roll=(0, 0, 1)))
    return b


# --------------------------------------------------------------------------
# Body profile


def body_radius(t):
    return ((BODY_WB + (BODY_WT - BODY_WB) * G.smoothstep(t) ** BODY_TAPER)
            * math.sin(math.pi * min(1.0, max(0.0, t))) ** 0.5)


def body_height(t):
    return BODY_Y0 + (BODY_TOP - BODY_Y0) * t


def body_normal(t):
    e = 1e-3
    t0, t1 = max(0.0, t - e), min(1.0, t + e)
    dr = body_radius(t1) - body_radius(t0)
    dy = body_height(t1) - body_height(t0)
    n = Vector((dy, -dr))
    return n.normalized() if n.length > 0 else Vector((0, -1))


def body_point(t, a, off=0.0):
    r, y = body_radius(t), body_height(t)
    n = body_normal(t)
    R, Y = max(0.0, r + n.x * off), y + n.y * off
    return (R * math.sin(a), Y, R * math.cos(a) * BODY_D)


def belly_patch(tc=0.36, th=0.25, a_half=0.92, bulge=0.026, edge=0.004, rings=6, n=48):
    """A soft oval lying on the front of the body, raised a little in the
    middle. Its edge stays just above the body's facets (the body mesh lies
    inside its own smooth surface), so the border is the patch's own clean
    ellipse, not where it cuts through the facets."""
    verts = [body_point(tc, 0.0, bulge + edge)]
    for k in range(1, rings + 1):
        rho = k / rings
        off = bulge * max(0.0, 1 - rho * rho) ** 0.5 + edge
        for i in range(n):
            ph = G.TAU * i / n
            verts.append(body_point(tc + rho * th * math.sin(ph), rho * a_half * math.cos(ph), off))
    faces = [(0, 1 + i, 1 + (i + 1) % n) for i in range(n)]
    for k in range(rings - 1):
        for i in range(n):
            a = 1 + k * n + i
            b = 1 + k * n + (i + 1) % n
            faces.append((a, a + n, b + n, b))
    return verts, faces


# --------------------------------------------------------------------------
# Parts


def gill_part(s, side, gill):
    """One feathery gill: a stalk with a fringe of filaments above and below
    in its own plane, and a soft tip."""
    name, y, ang, L = gill
    p = G.Part(f"gill-{name}.{side}", group="always")
    M = gill_matrix(s, ang)
    root = gill_root(s, y)
    curve = gill_curve(s, L)
    pts = [tuple(root + M @ q) for q in curve]
    inner = tuple(root + M @ Vector((-s * 0.06, 0, 0)))
    p.add(*G.tube([inner] + pts, lambda q: 0.05 - 0.012 * q, ring=7, seg=9, cap_rings=2), "gills")
    sm = G.catmull([tuple(q) for q in curve], 40)
    n = GILL_FILAMENTS
    for j in range(n):
        t = 0.26 + 0.66 * j / (n - 1)
        q = sm[round(t * 40)]
        sz = 0.82 + 0.38 * math.sin(math.pi * (t - 0.2))
        for u in (1, -1):
            loc = Vector((q.x, q.y + u * 0.065 * sz, q.z))
            R = Matrix.Rotation(-u * s * 0.55, 3, "Z")
            v, f = G.ellipsoid((0, 0, 0), (0.04 * sz, 0.095 * sz, 0.034), nu=6, nv=4)
            v = [tuple(root + M @ (loc + R @ Vector(x))) for x in v]
            p.add(v, f, "fringe")
    v, f = G.ellipsoid((0, 0, 0), (0.07, 0.07, 0.064), nu=7, nv=4)
    tip = root + M @ curve[-1]
    p.add([tuple(tip + M @ Vector(x)) for x in v], f, "fringe")
    return p


def tail_part():
    """The tail: a soft tapered body, flattened side to side, centred behind
    the rump. A fin starts low on the back as a thin crest, runs down onto
    the tail and grows tall along it, with a smaller one below; both run
    past the tip into a rounded paddle."""
    p = G.Part("tail", group="always")
    path = tail_path()
    r0, r1 = TAIL_R

    def tail_sec(s, a):
        close = math.sin(math.pi / 2 * min(1.0, s / 0.05)) ** 0.5
        end = math.sqrt(max(0.0, 1 - (max(0.0, s - 0.93) / 0.07) ** 2))
        r = (r0 + (r1 - r0) * s ** 0.9) * close * end
        return (0.78 * r * math.cos(a), r * math.sin(a))
    p.add(*G.sweep(path, tail_sec, ring=12, seg=18), "body")

    # the fin's centre line: on the back, then along the top of the tail and
    # past its tip. The sweep keeps the fin's "up" as near the world's up as
    # the path allows, so on the back it stands out backwards.
    d = (path[-1] - path[-2]).normalized()
    fin_path = [Vector(q) for q in TAIL_FIN_BACK] + path[1:] + [path[-1] + d * 0.2]
    n_back = len(TAIL_FIN_BACK)
    L = [0.0]
    for i in range(1, len(fin_path)):
        L.append(L[-1] + (fin_path[i] - fin_path[i - 1]).length)
    s_tail = L[n_back] / L[-1]        # where the fin reaches the tail

    def fin_sec(s, a):
        u = max(0.0, (s - s_tail) / (1 - s_tail))   # along the tail part
        crest = 0.07 * math.sin(math.pi / 2 * min(1.0, s / max(1e-6, s_tail)))
        top = crest + 0.30 * math.sin(math.pi * min(1.0, u ** 0.85)) ** 0.7
        bot = 0.16 * math.sin(math.pi * u) ** 0.9
        rt = (r0 + (r1 - r0) * u) * 0.55
        hi, lo = rt + top, (rt * 0.6 + bot) if u > 0 else rt
        tip = math.sqrt(max(0.0, 1 - (max(0.0, s - 0.96) / 0.04) ** 2))
        w = 0.028 * math.sin(math.pi * min(1.0, s / 0.06) / 2) ** 0.5 * tip
        return (w * math.cos(a), ((hi - lo) / 2 + (hi + lo) / 2 * math.sin(a)) * tip)
    p.add(*G.sweep(fin_path, fin_sec, ring=12, seg=26), "fin")
    return p


def arm_radius(q):
    """Arm radius along the tube (q from the root inside the body to the
    wrist): slimmer at the root, so the top of the shoulder stays clear of
    the head when it tilts, full at the shoulder joint, tapering to the wrist."""
    root = 0.80 + 0.20 * G.smoothstep(q / 0.22)
    return root * (ARM_R[0] + (ARM_R[1] - ARM_R[0]) * q)


def build_parts():
    P = []
    head = head_surface()

    p = G.Part("head", bone="head", group="always")
    p.add(*G.star_surface(HEAD_C, HEAD_GAUGE, nu=36, nv=20), "body")
    P.append(p)

    p = G.Part("body", group="always")
    p.add(*G.lathe(body_radius, body_height, depth=BODY_D, nu=32, nv=20), "body")
    P.append(p)

    p = G.Part("belly", group="always")
    p.add(*belly_patch(), "belly")
    P.append(p)

    face = F.build_face(head, FACE, dict(dark="eye", light="eye-light", tongue="tongue", blush="blush",
                                         mouth="mouth"), mouth_fn=mouth_shapes)
    face.info["group"] = "always"
    P.append(face)

    for s, side in ((1, "L"), (-1, "R")):
        p = G.Part(f"arm.{side}", group="always")
        p.add(*G.tube([(s * 0.38, ARM_Y, 0), (s * ELBOW_X, ARM_Y, 0), (s * (WRIST_X + 0.02), ARM_Y, 0)],
                      arm_radius, ring=12, seg=12, cap_rings=3), "body")
        P.append(p)
        p = G.Part(f"hand.{side}", bone=f"hand.{side}", group="always")
        p.add(*G.ellipsoid((s * (WRIST_X + 0.075), ARM_Y, 0), HAND_R, nu=14, nv=9), "body")
        P.append(p)
        p = G.Part(f"leg.{side}", group="always")
        p.add(*G.tube([(s * HIP[0], 0.46, 0), (s * KNEE[0], KNEE[1], 0), (s * ANKLE[0], ANKLE[1] + 0.04, 0)],
                      LEG_R, ring=12, seg=8, cap_rings=2), "body")
        P.append(p)
        p = G.Part(f"foot.{side}", bone=f"foot.{side}", group="always")
        p.add(*G.ellipsoid((s * HIP[0], 0.09, 0.05), (0.15, 0.088, 0.19), nu=14, nv=9), "body")
        P.append(p)
        for g in GILLS:
            P.append(gill_part(s, side, g))

    P.append(tail_part())
    return P


# --------------------------------------------------------------------------
# The face is the family face (common/face.py); only the mouth is drawn
# wider, for the axolotl's wide gentle smile.


def _wider(fn, k):
    def g(u, v):
        x, y = fn(u, v)
        return x * k, y
    return g


def mouth_shapes(spec):
    """The family's mouth and tongue shapes, MOUTH_WIDE times wider."""
    shapes, tongue, hide_lift = F.mouth_shapes(spec)
    shapes = {k: _wider(fn, MOUTH_WIDE) for k, fn in shapes.items()}
    out = {}
    for k, t in tongue.items():
        (cx, cy, on), d = t
        out[k] = ((cx * MOUTH_WIDE, cy, on), None if d is None else dict(d, rx=d["rx"] * MOUTH_WIDE))
    return shapes, out, hide_lift


# --------------------------------------------------------------------------
# Skinning


def skin_rules():
    body_chain = dict(points=NECK_CHAIN,
                      bones=["hips", "spine", "chest", "neck"], blend=0.07)
    R = {"body": body_chain, "belly": body_chain}
    for s, side in ((1, "L"), (-1, "R")):
        R[f"arm.{side}"] = dict(points=[(s * 0.10, ARM_Y, 0), (s * SHOULDER_X, ARM_Y, 0), (s * ELBOW_X, ARM_Y, 0),
                                        (s * WRIST_X, ARM_Y, 0)],
                                bones=[f"shoulder.{side}", f"upperArm.{side}", f"lowerArm.{side}"], blend=0.07)
        R[f"leg.{side}"] = dict(points=[(s * HIP[0], HIP[1], 0), (s * KNEE[0], KNEE[1], 0), (s * ANKLE[0], ANKLE[1], 0)],
                                bones=[f"upperLeg.{side}", f"lowerLeg.{side}"], blend=0.05,
                                parent="hips", parent_blend=0.05)
        for g in GILLS:
            R[f"gill-{g[0]}.{side}"] = dict(points=gill_points(s, g),
                                            bones=[f"gill-{g[0]}.{side}.1", f"gill-{g[0]}.{side}.2"],
                                            blend=0.09, parent="head", parent_blend=0.05)
    R["tail"] = dict(points=TAIL_PTS, bones=["tail.1", "tail.2", "tail.3", "tail.4"], blend=0.1,
                     parent="hips", parent_blend=0.08)
    return R


# --------------------------------------------------------------------------
# Joint limits (degrees, rest-space axes as in figures/README.md), found with
# the validator and checked by eye; written into the manifest.

LIMITS = {
    "head": {"x": (-16, 18), "z": (-40, 40), "y": (-9, 9)},
    "neck": {"x": (-5, 8), "z": (-15, 15), "y": (-3, 3)},
    "shoulder.LR": {"y": (-10, 4), "z": (-20, 8)},
    "upperArm.LR": {"y": (-45, 62), "z": (-95, 35)},
    "lowerArm.LR": {"z": (-90, 0), "y": (-75, 0)},
    "upperLeg.LR": {"x": (-45, 30)},
    "lowerLeg.LR": {"x": (0, 80)},
    "gill-*.LR.1": {"z": (-30, 24), "y": (-22, 22)},
    "tail.*": {"z": (-22, 18), "x": (-18, 12)},       # each of the four bones; a full curl is four times this
}

# --------------------------------------------------------------------------
# Poses and clips. A pose is {bone: [(axis, degrees), ...]}; '.LR' mirrors.

STAND = {
    "upperArm.LR": [("y", 60), ("z", -12)],
    "lowerArm.LR": [("z", -14)],
}
GILL_NAMES = [g[0] for g in GILLS]


def right(pose_l):
    """Write a one-sided pose in the left side's terms and put it on the right."""
    return {k.replace(".L", ".R"): mirror_turns(v) for k, v in pose_l.items()}


def with_stand(extra, base=None):
    p = {k: list(v) for k, v in (base or STAND).items()}
    for k, v in extra.items():
        if k == "loc":
            p["loc"] = v
        else:
            p[k] = p.get(k, []) + list(v)
    return p


# the gills-flare driver's ends, degrees (figure.toml keeps the same numbers):
# fanned forward and spread at 1, laid back and closed up at -1
GILL_FLARE = dict(forward=-30, back=24, spread=22, close=0.5, tip=-12)


def gills(amount=0.0, sway=None, t=0.0):
    """Gill pose: amount 1 flares them (fanned forward and spread), -1 lays
    them back and together. sway adds a slow wave along them."""
    p = {}
    F_ = GILL_FLARE
    spread = {"top": -F_["spread"], "mid": 0, "low": F_["spread"]}
    for i, g in enumerate(GILL_NAMES):
        a = amount
        z = F_["forward"] * a if a > 0 else -F_["back"] * a
        y = spread[g] * a if a > 0 else spread[g] * F_["close"] * a
        t1 = [("z", z), ("y", y)]
        t2 = [("z", F_["tip"] * a)] if a > 0 else []
        if sway:
            ph = t * G.TAU + i * 0.9
            t1.append(("z", sway * math.sin(ph)))
            t2 = t2 + [("z", 1.3 * sway * math.sin(ph - 0.7)), ("y", 0.8 * sway * math.sin(ph + 0.4))]
        p[f"gill-{g}.LR.1"] = t1
        if t2:
            p[f"gill-{g}.LR.2"] = t2
    return p


def tail(swish=0.0, curl=0.0, lift=0.0, lag=0.0, t=0.0):
    """Tail pose: swish turns it to the figure's right (+) or left (-) (the
    tail points backwards, so +z about the vertical swings it right), more
    towards the tip; curl bends every bone the same way; lag sends the swish
    down the tail as a wave."""
    p = {}
    for i in range(4):
        w = (0.55 + 0.25 * i)
        z = swish * w
        if lag:
            z = swish * w * math.sin(t * G.TAU - lag * i) if t is not None else z
        p[f"tail.{i + 1}"] = [("z", z + curl), ("x", lift * (0.6 + 0.2 * i))]  # +x raises a bone that points backwards
    return p


def merge(*poses):
    out = {}
    for pz in poses:
        for k, v in pz.items():
            if k == "loc":
                out["loc"] = v
            else:
                out[k] = out.get(k, []) + list(v)
    return out


ARMS_DOWN_L = {"upperArm.L": [("y", 60), ("z", -12)], "lowerArm.L": [("z", -14)]}
WAVE_L = {"upperArm.L": [("y", -34), ("z", -15)], "lowerArm.L": [("y", -19), ("z", -10)], "hand.L": [("y", 18)]}
WAVE_SWING = dict(fore=7, hand=18, depth=8)   # degrees each way round WAVE_L: forearm and hand wag, forearm sway
# the hand under the chin, its top touching it (found by a search over the arm's turns)
THINK_L = {"upperArm.L": [("y", -10), ("z", -95)], "lowerArm.L": [("z", -70), ("y", -15)]}
POINT_FWD_L = {"upperArm.L": [("y", 4), ("z", -84)], "lowerArm.L": [("z", -4)]}
POINT_SIDE_L = {"upperArm.L": [("y", 8), ("z", -15)], "lowerArm.L": [("z", -4)]}
HANDS_TOGETHER = {"upperArm.LR": [("y", 0), ("z", -88)], "lowerArm.LR": [("z", -40)]}
# the assistant's reach: looking up at a card (head, neck and chest share
# it), pointing high, across the body and behind
LOOK_UP = {"head": [("x", -16)], "neck": [("x", -5)], "chest": [("x", -5)]}
# pointing high: the shoulder lifts, the arm rises with the elbow a little
# bent, and the head and chest lean away so the hand clears the broad head
POINT_HIGH_L = {"shoulder.L": [("y", -10)], "upperArm.L": [("y", -40)], "lowerArm.L": [("y", -20)]}
LEAN_FROM_L = {"head": [("y", -9)], "neck": [("y", -3)], "chest": [("y", -6)]}
LEAN_FROM_R = {k: [(a, -d) for a, d in v] for k, v in LEAN_FROM_L.items()}
POINT_ACROSS_L = {"shoulder.L": [("z", -20)], "upperArm.L": [("y", 0), ("z", -95)], "lowerArm.L": [("z", -4)]}
POINT_BEHIND_L = {"upperArm.L": [("y", 20), ("z", 35)], "lowerArm.L": [("z", 0)]}


def REVIEW_POSES():
    """Poses for the assistant's reach, with the face each shows (review sheets)."""
    return {
        "look-up": (merge(STAND, LOOK_UP), {"lookUp": 1.0}),
        "point-high": (merge(ARMS_DOWN_L, right(POINT_HIGH_L), LEAN_FROM_R, LOOK_UP),
                       {"lookUp": 1.0, "lookRight": 0.5}),
        "point-across": (merge(ARMS_DOWN_L, right(POINT_ACROSS_L), {"head": [("z", 25)]}), {"lookLeft": 0.8}),
        "point-behind": (merge(ARMS_DOWN_L, right(POINT_BEHIND_L), {"head": [("z", -40)], "neck": [("z", -15)]}),
                         {"lookRight": 1.0}),
        "wave": (merge(ARMS_DOWN_L, right(WAVE_L), {"head": [("y", 4), ("z", -6)]}, gills(0.35)), {"happy": 0.8}),
        "think": (STRESS["think"], {"lookUp": 0.7}),
        "elbow-max": (merge(ARMS_DOWN_L, right({"upperArm.L": [("y", 20), ("z", -60)],
                                                 "lowerArm.L": [("z", LIMITS["lowerArm.LR"]["z"][0])]})), {}),
        "hands-together": (dict(HANDS_TOGETHER), {}),
    }


def wave(t):
    """The right hand raised beside the cheek, waving three times."""
    up = G.smoothstep(min(1, t / 0.2)) * G.smoothstep(min(1, (1 - t) / 0.2))
    sw = math.sin((t - 0.2) / 0.6 * 3 * G.TAU) if 0.2 < t < 0.8 else 0.0
    rest = right({**ARMS_DOWN_L, "hand.L": [("y", 0)]})
    raised = right(WAVE_L)
    p = blend_poses(rest, raised, up)
    sw2 = math.sin((t - 0.2) / 0.6 * 3 * G.TAU + 1.2) if 0.2 < t < 0.8 else 0.0
    W = WAVE_SWING
    p["lowerArm.R"] = p["lowerArm.R"] + mirror_turns([("y", W["fore"] * sw * up), ("z", W["depth"] * sw2 * up)])
    p["hand.R"] = p.get("hand.R", []) + mirror_turns([("y", W["hand"] * sw * up)])
    p.update({"upperArm.L": [("y", 60), ("z", -12)], "lowerArm.L": [("z", -14)],
              "head": [("y", 4 * up), ("z", -6 * up)], "chest": [("y", 2 * up)]})
    return merge(p, gills(0.35 * up), tail(swish=6 * up))


def idle(t):
    a = math.sin(t * G.TAU)
    b = math.sin(t * G.TAU + 1.0)
    return with_stand(merge({
        "hips": [("y", 1.5 * a)], "spine": [("y", -1.0 * a)],
        "chest": [("x", 1.2 * math.sin(t * G.TAU * 2)), ("y", -0.8 * a)],
        "head": [("x", -1.2 * math.sin(t * G.TAU * 2 + 0.5)), ("y", 2.0 * b)],
        "upperArm.LR": [("y", -1.5 * math.sin(t * G.TAU * 2))],
    }, gills(0.0, sway=4.0, t=t), tail(swish=6.0, lag=0.6, t=t)))


def listen(t):
    return with_stand(merge({"chest": [("x", 7)], "spine": [("x", 4)], "head": [("y", 7), ("x", 5)],
                             "neck": [("x", 2)]}, gills(0.5), tail(lift=6, swish=-4)))


def think(t):
    a = math.sin(t * G.TAU)
    p = merge(ARMS_DOWN_L, right(THINK_L))
    p["hand.R"] = p.get("hand.R", []) + mirror_turns([("y", 5 * max(0.0, math.sin(t * G.TAU * 2)))])
    return merge(p, {"head": [("y", 4), ("x", -3 + 1.0 * a), ("z", -6)],
                     "chest": [("x", 2)]},
                 gills(0.0, sway=2.5, t=t), tail(swish=-5 + 3 * a))


def asleep(t):
    a = math.sin(t * G.TAU)
    return merge({
        "upperLeg.LR": [("x", -46)], "lowerLeg.LR": [("x", 80)], "foot.LR": [("x", -34)],
        "loc": {"hips": (0, -0.064, 0.05)},
        "hips": [("x", 4)],
        "chest": [("x", 9 + 1.5 * a)], "spine": [("x", 3)],
        "neck": [("x", 5)], "head": [("x", 14 + 1.5 * a), ("y", 8)],
        "upperArm.LR": [("y", 50), ("z", -45)], "lowerArm.LR": [("z", -60)],
    }, gills(-0.8), ASLEEP_TAIL, {"tail.4": [("z", 3 * a)]})


# asleep: the tail swings round the figure's right side and its tip curls
# forward along the floor, so it shows from the front three-quarter view
ASLEEP_TAIL = {"tail.1": [("z", 50), ("x", -16)], "tail.2": [("z", 30), ("x", -6)],
               "tail.3": [("z", 30), ("x", -6)], "tail.4": [("z", 30), ("x", -6)]}


def walk(t):
    ph = t * G.TAU
    s = math.sin(ph)
    c = math.cos(ph)
    lift_l = max(0.0, math.sin(ph + math.pi / 2))
    lift_r = max(0.0, math.sin(ph - math.pi / 2))
    p = {
        "upperLeg.L": [("x", -24 * s)], "upperLeg.R": [("x", 24 * s)],
        "lowerLeg.L": [("x", 30 * lift_l)], "lowerLeg.R": [("x", 30 * lift_r)],
        "foot.L": [("x", -10 * lift_l + 6 * s)], "foot.R": [("x", -10 * lift_r - 6 * s)],
        "hips": [("y", 3 * s), ("z", 5 * s)],
        "spine": [("z", -3 * s)],
        "chest": [("x", 2), ("z", -2 * s)],
        "head": [("y", -2.5 * s), ("z", -1.5 * s)],
        "upperArm.L": [("y", 58), ("z", -12 + 16 * s)], "upperArm.R": [("y", -58), ("z", 12 + 16 * s)],
        "lowerArm.LR": [("z", -16)],
        "loc": {"hips": (0, 0.025 * abs(c) - 0.02, 0)},
    }
    return merge(p, gills(0.0, sway=3.5, t=2 * t), tail(swish=-12, lag=0.9, t=t))


def wind_down(t):
    """A yawn and a stretch: arms up and out, the head back, then settle and
    droop a little."""
    up = G.smoothstep(min(1, t / 0.35)) * G.smoothstep(min(1, (1 - t) / 0.35))
    stretch = {"upperArm.LR": [("y", -30), ("z", 5)], "lowerArm.LR": [("z", -6), ("y", -20)],
               "shoulder.LR": [("y", 0)],
               "chest": [("x", -7)], "spine": [("x", -3)], "head": [("x", -11)], "neck": [("x", -3)]}
    rest = {"upperArm.LR": [("y", 60), ("z", -12)], "lowerArm.LR": [("z", -14), ("y", 0)], "shoulder.LR": [("y", 0)],
            "chest": [("x", 0)], "spine": [("x", 0)], "head": [("x", 0)], "neck": [("x", 0)]}
    p = blend_poses(rest, stretch, up)
    settle = G.smoothstep((t - 0.7) / 0.3)
    p["head"] = p["head"] + [("x", 6 * settle)]
    return merge(p, gills(0.6 * up - 0.4 * settle), tail(lift=6 * up, swish=8 * up))


def nod(t):
    e = math.sin(t * G.TAU * 2) * math.sin(math.pi * t)
    return with_stand(merge({"head": [("x", 14 * max(0, e) - 4 * max(0, -e))], "neck": [("x", 4 * e)]},
                            {f"gill-{g}.LR.2": [("y", 6 * e)] for g in GILL_NAMES}))


def shake(t):
    e = math.sin(t * G.TAU * 2) * math.sin(math.pi * t)
    return with_stand(merge({"head": [("z", 26 * e)], "neck": [("z", 9 * e)]},
                            {f"gill-{g}.LR.2": [("z", -8 * e)] for g in GILL_NAMES}))


def gill_flare(t):
    """The gills fan out and forward, hold, and settle back (driver gills-flare)."""
    a = G.smoothstep(min(1, t / 0.25)) * G.smoothstep(min(1, (1 - t) / 0.35))
    return with_stand(gills(a))


def tail_swish(t):
    """One swish to the left and the right, sent down the tail (driver tail-swish)."""
    return with_stand(tail(swish=-20, lag=0.7, t=t))


# name: (function of t in [0, 1), frames at 30 a second, loops)
CLIPS = {
    "stand": (lambda t: with_stand({}), 1, False),
    "idle": (idle, 90, True),
    "listen": (listen, 1, False),
    "think": (think, 90, True),
    "asleep": (asleep, 90, True),
    "walk": (walk, 32, True),
    "wave": (wave, 66, False),
    "wind-down": (wind_down, 90, False),
    "nod": (nod, 36, False),
    "shake": (shake, 42, False),
    "gill-flare": (gill_flare, 40, False),
    "tail-swish": (tail_swish, 30, True),
}


# the face that belongs to a clip: written into its .vrma (expression and gaze
# tracks) and drawn on its contact sheet
def _yawn(t):
    up = G.smoothstep(min(1, t / 0.35)) * G.smoothstep(min(1, (1 - t) / 0.35))
    return {"aa": up, "blink": 0.85 * up, "relaxed": G.smoothstep((t - 0.65) / 0.3)}


CLIP_FACE = {
    "asleep": lambda t: {"blink": 1.0},
    "think": lambda t: {"lookUp": 0.7},
    "wind-down": _yawn,
    "wave": lambda t: {"happy": 0.8},
}

# Stress poses for the clipping check: the joint limits at their ends, and the
# gestures the figure is meant to make.
STRESS = {
    "arms-rest": dict(STAND),
    "arms-down": {"upperArm.LR": [("y", 62), ("z", -8)], "lowerArm.LR": [("z", -6)]},
    "wave": merge(ARMS_DOWN_L, right(WAVE_L), {"head": [("y", 4), ("z", -6)]}),
    "wave-in": merge(ARMS_DOWN_L, right({**WAVE_L, "lowerArm.L": [("y", -26), ("z", -18)], "hand.L": [("y", 0)]}),
                     {"head": [("y", 4), ("z", -6)]}),
    "wave-out": merge(ARMS_DOWN_L, right({**WAVE_L, "lowerArm.L": [("y", -12), ("z", -2)], "hand.L": [("y", 36)]}),
                      {"head": [("y", 4), ("z", -6)]}),
    "think": merge(ARMS_DOWN_L, right(THINK_L), {"head": [("y", 4), ("x", -3), ("z", -6)]}),
    "point-forward": merge(ARMS_DOWN_L, right(POINT_FWD_L)),
    "point-left": merge(right(ARMS_DOWN_L), POINT_SIDE_L, {"head": [("z", 25)]}),
    "point-right": merge(ARMS_DOWN_L, right(POINT_SIDE_L), {"head": [("z", -25)]}),
    "hands-together": dict(HANDS_TOGETHER),
    "arms-up": {"upperArm.LR": [("y", -30), ("z", 5)], "lowerArm.LR": [("z", -6), ("y", -20)], "head": [("x", -6)]},
    "look-up": merge(STAND, LOOK_UP),
    "point-high": merge(ARMS_DOWN_L, right(POINT_HIGH_L), LEAN_FROM_R),
    "point-high-look": merge(ARMS_DOWN_L, right(POINT_HIGH_L), LEAN_FROM_R, LOOK_UP),
    "point-across": merge(ARMS_DOWN_L, right(POINT_ACROSS_L), {"head": [("z", 25)]}),
    "point-behind": merge(ARMS_DOWN_L, right(POINT_BEHIND_L), {"head": [("z", -40)], "neck": [("z", -15)]}),
    "elbow-max": merge(ARMS_DOWN_L, right({"upperArm.L": [("y", 20), ("z", -60)], "lowerArm.L": [("z", -90)]})),
    "arms-forward": {"upperArm.LR": [("z", -90), ("y", 10)], "lowerArm.LR": [("z", -6)]},
    "arms-back": {"upperArm.LR": [("y", 55), ("z", 35)]},
    "elbows": {"upperArm.LR": [("y", 20), ("z", -10)], "lowerArm.LR": [("z", -90)]},
    "shrug": {**STAND, "shoulder.LR": [("y", -10), ("z", -20)]},
    "shoulders-back": {**STAND, "shoulder.LR": [("y", 4), ("z", 8)]},
    "legs-apart": {**STAND, "upperLeg.L": [("x", -45)], "upperLeg.R": [("x", 30)], "lowerLeg.L": [("x", 40)]},
    "crouch": {**STAND, "upperLeg.LR": [("x", -45)], "lowerLeg.LR": [("x", 80)], "foot.LR": [("x", -35)],
               "chest": [("x", 10)], "loc": {"hips": (0, -0.085, 0.05)}},
    "head-left": {**STAND, "head": [("z", 40)], "neck": [("z", 15)]},
    "head-right": {**STAND, "head": [("z", -40)], "neck": [("z", -15)]},
    "head-tilt-left": {**STAND, "head": [("y", 9)], "neck": [("y", 3)]},
    "head-tilt-right": {**STAND, "head": [("y", -9)], "neck": [("y", -3)]},
    "head-down": {**STAND, "head": [("x", 18)], "neck": [("x", 8)]},
    "head-up": {**STAND, "head": [("x", -16)], "neck": [("x", -5)]},
    "head-turn-tilt": {**STAND, "head": [("z", 40), ("y", 9), ("x", 6)], "neck": [("z", 15), ("y", 3)]},
    "gills-flared": with_stand(gills(1.0)),
    "gills-relaxed": with_stand(gills(-1.0)),
    "tail-right": with_stand(tail(curl=18)),
    "tail-left": with_stand(tail(curl=-22)),
    "tail-curl": with_stand(tail(curl=-20, lift=-10)),
    "tail-up": with_stand(tail(lift=15)),
}

GESTURES = ["arms-rest", "wave-out", "think", "hands-together", "point-forward", "point-high-look", "point-across",
            "point-behind", "look-up", "arms-up", "gills-flared"]


def gestures_sheet(ctx):
    """The gestures the arm range is for, front and three-quarter, larger than the stress sheet."""
    from common import pipeline as P, rig as R
    P.apply_option(sys.modules[__name__], KINDS[0]["id"], "none")
    paths = []
    for n in GESTURES:
        R.apply_pose(ctx["arm"], STRESS[n])
        for az, v in ((0, "front"), (-35, "3-4")):
            paths.append(ctx["tile"](f"gesture-{n}-{v}", f"{n}, {v.replace('-', '/')}", az=az, w=300, h=360))
    return [ctx["montage"](paths, 6, os.path.join(ctx["rd"], "gestures.png"))]


REVIEW_SHEETS = {"gestures": gestures_sheet}

# Parts that are meant to touch: (part A, part B, zone). zone None: anywhere;
# (bone, radius in kit units): only near that bone's head as posed.
ALLOW = [
    ("head", "body", ("neck", 0.62)), ("head", "face", None), ("head", "belly", ("neck", 0.62)),
    ("body", "belly", None),
    ("arm.?", "body", ("upperArm.?", 0.30)), ("arm.?", "belly", ("upperArm.?", 0.30)),
    ("hand.?", "arm.?", ("hand.?", 0.2)),
    # a hand may rest on the belly or touch the chin, an arm lie against the body, but not sink in
    ("hand.?", "body", ("hand.?", 0.0)), ("hand.?", "belly", ("hand.?", 0.0)),
    ("hand.?", "head", ("hand.?", 0.0)), ("hand.L", "hand.R", ("hand.L", 0.0)),
    ("leg.?", "body", ("upperLeg.?", 0.22)), ("leg.?", "belly", ("upperLeg.?", 0.22)),
    ("foot.?", "leg.?", ("foot.?", 0.2)),
    ("gill-*", "head", ("gill-*", 0.16)),
    ("tail", "body", ("spine", 0.72)),    # the tail's root, and its fin running onto the back
]


def apply_option_shapes(obj, shapes):
    pass


if __name__ == "__main__":
    from common import pipeline
    pipeline.main(sys.modules[__name__])
