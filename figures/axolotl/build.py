"""The axolotl: a broad flat head with wide-set eyes and a wide gentle smile,
three feathery gills a side, a small body with a soft belly, and a finned
tail that curls to its right. Nine colour presets, from the concept in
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

HEAD_C = (0.0, 1.96, 0.0)
HEAD_R = (1.16, 0.80, 0.92)
HEAD_E, HEAD_F = 2.25, 2.0       # superquadric: a squarer outline seen from above, an oval from the front
HEAD_GAUGE = G.superquadric_gauge(HEAD_R, HEAD_E, HEAD_F)

BODY_Y0, BODY_TOP = 0.27, 1.30
BODY_WB, BODY_WT, BODY_D = 0.55, 0.42, 0.84

ARM_Y = 0.86
SHOULDER_X, ELBOW_X, WRIST_X = 0.42, 0.76, 1.03
HAND_R = (0.13, 0.125, 0.12)
HIP = (0.22, 0.40, 0.0)
KNEE = (0.22, 0.25, 0.0)
ANKLE = (0.22, 0.10, 0.0)

# the tail: a centre line from inside the body, curling to the figure's right
# (-x) and rising, so it shows from the front three-quarter view
TAIL_PTS = [(0.0, 0.47, -0.20), (-0.03, 0.42, -0.50), (-0.15, 0.42, -0.82), (-0.38, 0.52, -1.06),
            (-0.62, 0.70, -1.15)]
TAIL_R = (0.155, 0.045)

# the gill stalks: (name, height above the head centre, angle up from level
# in degrees, length); they leave the head at GILL_Z, swept back GILL_BACK
GILLS = [("top", 0.38, 40, 0.58), ("mid", 0.12, 10, 0.64), ("low", -0.14, -20, 0.52)]
GILL_Z = -0.22
GILL_BACK = 0.38
GILL_FILAMENTS = 5                # a side of each stalk

FACE = F.FaceSpec(eye_x=34, eye_y=2, eye_s=1.14, mouth_y=-19, mouth_s=0.95, gaze=(0.06, 0.045),
                  rim=0.03, blush_at=(9, -13), blush_r=0.13, blush_sy=0.62)

# --------------------------------------------------------------------------
# Colour presets (the manifest's option is written from these). Only colours
# change between presets; every preset has the same parts and bones.

EYE, MOUTH = "#2A2230", "#3A2232"


def preset(id_, name, body, belly, gills, fringe, fin, eye=EYE, rim=None, mouth=MOUTH, note=""):
    colours = {"body": body, "belly": belly, "gills": gills, "fringe": fringe, "fin": fin,
               "eye": eye, "eye-rim": rim or body, "mouth": mouth}
    return dict(id=id_, name=name, note=note, show=[], colours=colours, wing_alpha=1.0, shapes={})


KINDS = [
    preset("pink", "Pink", "#F598B4", "#FBC0D0", "#E8457A", "#F27399", "#F49CB8",
           note="Leucistic: soft pink with deeper pink gills."),
    preset("wild", "Wild", "#8C6B4F", "#C9A883", "#625C30", "#857C45", "#9E7C5C", eye="#1E1915", rim="#F4EDE2",
           mouth="#2A1F18", note="Warm brown with olive-brown gills and a sandy belly."),
    preset("gold", "Gold", "#F5BC2C", "#FFE39A", "#F0742A", "#F59846", "#F5B23A",
           note="Yellow-gold with orange gills."),
    preset("cyan", "Cyan", "#C2E6F0", "#EEF9FC", "#22BED8", "#F58CB4", "#BFE3EE",
           note="Icy pale cyan with cyan gills fringed in pink."),
    preset("blue", "Blue", "#3D5BD4", "#7E98EE", "#FF962F", "#FFB458", "#5672E2", eye="#161A36", rim="#EEF1FF",
           note="The rare one: deep blue with orange gills."),
    preset("lavender", "Lavender", "#B89CEE", "#E0D3F9", "#8C56E2", "#A97BEB", "#B396EC",
           note="Soft lilac with violet gills."),
    preset("mint", "Mint", "#94E0BE", "#D4F5E6", "#FF7B6B", "#FF9C8A", "#91DCBB",
           note="Pale mint with coral gills."),
    preset("albino", "Albino", "#FFF2EB", "#FFFFFF", "#E33350", "#EE5F74", "#FAD6DB", eye="#C42E4C",
           mouth="#9C3346", note="White with red gills and rosy eyes."),
    preset("melanoid", "Melanoid", "#3B3646", "#4B4558", "#5F546F", "#716584", "#474052", eye="#141118",
           rim="#ECE7F6", mouth="#ECE7F6", note="Soft charcoal all over, gills a shade lighter, pale-rimmed eyes."),
]
ACCESSORIES = [dict(id="none", name="None", show=[])]
VALIDATE_KINDS = ["pink"]         # the presets differ only in colour: one pass checks them all
KINDS_SHEET = "colours"
KINDS_COLUMNS = 5

FIXED_COLOURS = {"eye-light": "#FFFFFF", "tongue": "#FF7D92", "blush": "#FF6F8E"}
ALPHA = {"blush": 0.42}
DOUBLE_SIDED = set()

RENDER_SHADOW_JITTER = True
RENDER_FULL = dict(target=(0, 0, 0.44), dist=3.9, el=8, lens=60)
RENDER_HEAD = dict(target=(0, -0.05, 0.57), dist=2.3, el=4, lens=70)

# springs for the VRM file: the gill tips and the tail's last three bones
# (VRM rotates every joint but the last, which is the tip: a gill's chain is
# its two bones, so the stalk swings and the tip follows)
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


def bones():
    hx, hy, hz = HIP
    b = [
        Bone("hips", (0, 0.40, 0), (0, 0.56, 0)),
        Bone("spine", (0, 0.56, 0), (0, 0.76, 0), "hips"),
        Bone("chest", (0, 0.76, 0), (0, 1.04, 0), "spine"),
        Bone("neck", (0, 1.04, 0), (0, 1.18, 0), "chest"),
        Bone("head", (0, 1.18, 0), (0, 2.68, 0), "neck"),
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
    return (BODY_WB + (BODY_WT - BODY_WB) * G.smoothstep(t)) * math.sin(math.pi * min(1.0, max(0.0, t))) ** 0.5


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


def belly_patch(tc=0.38, th=0.24, a_half=0.95, bulge=0.03, dip=0.008, rings=5, n=24):
    """A soft oval on the front of the body, raised a little in the middle
    and tucked under the body's surface at its edge (no visible seam)."""
    verts = [body_point(tc, 0.0, bulge - dip)]
    for k in range(1, rings + 1):
        rho = k / rings
        off = bulge * max(0.0, 1 - rho * rho) ** 0.35 - dip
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
    """The tail: a soft tapered body, a little flattened side to side, with
    a fin above and a smaller one below that runs past its tip."""
    p = G.Part("tail", group="always")
    path = tail_path()
    r0, r1 = TAIL_R

    def tail_sec(s, a):
        close = math.sin(math.pi / 2 * min(1.0, s / 0.05)) ** 0.5
        end = math.sqrt(max(0.0, 1 - (max(0.0, s - 0.93) / 0.07) ** 2))
        r = (r0 + (r1 - r0) * s ** 0.9) * close * end
        return (0.82 * r * math.cos(a), r * math.sin(a))
    p.add(*G.sweep(path, tail_sec, ring=12, seg=18), "body")

    d = (path[-1] - path[-2]).normalized()
    fin_path = path[1:] + [path[-1] + d * 0.16]

    def fin_sec(s, a):
        top = 0.32 * math.sin(math.pi * min(1.0, s ** 0.8)) ** 0.75
        bot = 0.15 * math.sin(math.pi * s) ** 0.9
        rt = (r0 + (r1 - r0) * s) * 0.6
        hi, lo = rt + top, rt * 0.6 + bot
        w = 0.026 * math.sin(math.pi * s) ** 0.35
        return (w * math.cos(a), (hi - lo) / 2 + (hi + lo) / 2 * math.sin(a))
    p.add(*G.sweep(fin_path, fin_sec, ring=12, seg=16), "fin")
    return p


def build_parts():
    P = []
    head = head_surface()

    p = G.Part("head", bone="head", group="always")
    p.add(*G.star_surface(HEAD_C, HEAD_GAUGE, nu=36, nv=20), "body")
    P.append(p)

    p = G.Part("body", group="always")
    p.add(*G.lathe(body_radius, body_height, depth=BODY_D, nu=28, nv=18), "body")
    P.append(p)

    p = G.Part("belly", group="always")
    p.add(*belly_patch(), "belly")
    P.append(p)

    face = F.build_face(head, FACE, dict(dark="eye", light="eye-light", tongue="tongue", blush="blush",
                                         mouth="mouth", rim="eye-rim"),
                        eye_fn=eye_shapes, mouth_fn=mouth_shapes, highlight_fn=highlight_shapes)
    face.info["group"] = "always"
    P.append(face)

    for s, side in ((1, "L"), (-1, "R")):
        p = G.Part(f"arm.{side}", group="always")
        p.add(*G.tube([(s * 0.28, ARM_Y, 0), (s * ELBOW_X, ARM_Y, 0), (s * (WRIST_X + 0.02), ARM_Y, 0)],
                      lambda q: 0.112 - 0.016 * q, ring=12, seg=10, cap_rings=3), "body")
        P.append(p)
        p = G.Part(f"hand.{side}", bone=f"hand.{side}", group="always")
        p.add(*G.ellipsoid((s * (WRIST_X + 0.075), ARM_Y, 0), HAND_R, nu=14, nv=9), "body")
        P.append(p)
        p = G.Part(f"leg.{side}", group="always")
        p.add(*G.tube([(s * HIP[0], 0.46, 0), (s * KNEE[0], KNEE[1], 0), (s * ANKLE[0], ANKLE[1] - 0.01, 0)],
                      0.115, ring=12, seg=8, cap_rings=2), "body")
        P.append(p)
        p = G.Part(f"foot.{side}", bone=f"foot.{side}", group="always")
        p.add(*G.ellipsoid((s * HIP[0], 0.078, 0.05), (0.135, 0.08, 0.18), nu=14, nv=9), "body")
        P.append(p)
        for g in GILLS:
            P.append(gill_part(s, side, g))

    P.append(tail_part())
    return P


# --------------------------------------------------------------------------
# The face, in this figure's own character: round dot eyes, a wide gentle
# smile, sleepy and soft rather than sharp. Same keys as every figure.


def eye_shapes(spec, side):
    s = spec.eye_s
    w, h = 0.098 * s, 0.108 * s
    gx, gy = spec.gaze
    open_ = F.ellipse(w, h)
    S = {
        "neutral": open_,
        "happy": F.arc(0.105 * s, math.pi * 0.72, 0.024 * s, 0.035 * s, up=True),
        # a soft pout: the inner lid comes down a little, never fierce
        "angry": F.ellipse(w, h, cut=lambda x: 0.04 * s + 0.42 * (x * side)),
        "sad": F.ellipse(w, h, cut=lambda x: 0.045 * s - 0.42 * (x * side)),
        # sleepy: heavy lids, half closed
        "relaxed": F.ellipse(w * 1.02, h, cut=lambda x: -0.012 - 0.9 * x * x),
        "surprised": F.ellipse(w * 1.16, h * 1.16),
        "lookLeft": F.shifted(open_, gx, 0), "lookRight": F.shifted(open_, -gx, 0),
        "lookUp": F.shifted(open_, 0, gy), "lookDown": F.shifted(open_, 0, -gy),
    }
    S["blinkLeft" if side > 0 else "blinkRight"] = F.arc(0.105 * s, math.pi * 0.72, 0.024 * s, -0.035 * s, up=False)
    return S, dict(w=w, h=h)


def highlight_shapes(spec, side, size):
    w, h = size["w"], size["h"]
    gx, gy = spec.gaze
    s = spec.eye_s
    lift_on = spec.eye_lift + 0.004
    lift_off = spec.eye_lift - 0.006
    main = (-w * 0.28, h * 0.30, w * 0.40)
    small = (w * 0.34, -h * 0.30, w * 0.17)

    def hide(at):
        return ((at[0], at[1], 0.0), lift_off)

    def keep(c, dx=0.0, dy=0.0, k=1.0):
        return ((c[0] + dx, c[1] + dy, c[2] * k), None)

    out = []
    for c, is_main in ((main, True), (small, False)):
        S = {
            "neutral": keep(c),
            "happy": hide((0, 0.035 * s)),
            "angry": keep(c, dy=-h * 0.42 if is_main else 0.0, k=0.7),
            "sad": keep(c, dy=-h * 0.42 if is_main else 0.0, k=0.7),
            "relaxed": keep(c, dx=w * 0.05, dy=-h * 0.62, k=0.62) if is_main else hide((c[0], c[1])),
            "surprised": keep(c, k=1.15),
            "lookLeft": keep(c, dx=gx), "lookRight": keep(c, dx=-gx),
            "lookUp": keep(c, dy=gy), "lookDown": keep(c, dy=-gy),
        }
        S["blinkLeft" if side > 0 else "blinkRight"] = hide((0, -0.035 * s))
        out.append((S, lift_on))
    return out


def mouth_shapes(spec):
    """The wide gentle smile is a line; speaking opens it from there."""
    s = spec.mouth_s
    M = {
        "neutral": ("arc", dict(R=0.40 * s, span=0.92, thick=0.021, mid=0.0, up=False)),
        "relaxed": ("arc", dict(R=0.36 * s, span=0.86, thick=0.02, mid=-0.004, up=False)),
        "aa": ("d", dict(W=0.13 * s, H=0.19 * s, top=0.045 * s, curve=0.03)),
        "ih": ("d", dict(W=0.165 * s, H=0.065 * s, top=0.03 * s, curve=0.03)),
        "ou": ("o", dict(W=0.06 * s, H=0.075 * s, cy=-0.005)),
        "ee": ("d", dict(W=0.165 * s, H=0.10 * s, top=0.035 * s, curve=0.04)),
        "oh": ("o", dict(W=0.09 * s, H=0.105 * s, cy=-0.02)),
        "happy": ("d", dict(W=0.17 * s, H=0.15 * s, top=0.045 * s, curve=0.05)),
        "sad": ("arc", dict(R=0.22 * s, span=0.9, thick=0.02, mid=-0.02, up=True)),
        "angry": ("arc", dict(R=0.16 * s, span=0.95, thick=0.022, mid=-0.025, up=True)),
        "surprised": ("o", dict(W=0.055 * s, H=0.07 * s, cy=-0.02)),
    }
    shapes, tongue = {}, {}
    for key, (kind, p) in M.items():
        if kind == "d":
            shapes[key] = F.mouth_d(p["W"], p["H"], p["top"], p.get("curve", 0.0))
            tongue[key] = ((0.0, p["top"] - p["H"] * 0.72, 1.0), dict(rx=0.5 * p["W"], ry=0.26 * p["H"]))
        elif kind == "o":
            shapes[key] = F.ellipse(p["W"], p["H"], cy=p["cy"])
            tongue[key] = ((0.0, p["cy"] - p["H"] * 0.55, 1.0), dict(rx=0.5 * p["W"], ry=0.3 * p["H"]))
        else:
            shapes[key] = F.arc(p["R"], p["span"], p["thick"], p["mid"], p["up"])
            tongue[key] = ((0.0, p["mid"], 0.0), None)
    return shapes, tongue, 0.009


# --------------------------------------------------------------------------
# Skinning


def skin_rules():
    body_chain = dict(points=[(0, 0.40, 0), (0, 0.56, 0), (0, 0.76, 0), (0, 1.04, 0), (0, 1.18, 0)],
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
    "head": {"x": (-12, 18), "z": (-40, 40), "y": (-12, 12)},
    "neck": {"x": (-4, 8), "z": (-15, 15), "y": (-4, 4)},
    "shoulder.LR": {"y": (-10, 8), "z": (-20, 12)},
    "upperArm.LR": {"y": (-34, 68), "z": (-90, 35)},
    "lowerArm.LR": {"z": (-130, 0), "y": (-80, 0)},
    "upperLeg.LR": {"x": (-45, 30)},
    "lowerLeg.LR": {"x": (0, 80)},
    "gill-*.LR.1": {"z": (-18, 20), "y": (-14, 14)},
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


def gills(amount=0.0, sway=None, t=0.0):
    """Gill pose: amount 1 flares them (fanned forward and spread), -1 lays
    them back and together. sway adds a slow wave along them."""
    p = {}
    spread = {"top": -14, "mid": 0, "low": 14}
    for i, g in enumerate(GILL_NAMES):
        a = amount
        z = -18 * a if a > 0 else -20 * a
        y = spread[g] * a if a > 0 else spread[g] * 0.55 * a
        t1 = [("z", z), ("y", y)]
        t2 = []
        if sway:
            ph = t * G.TAU + i * 0.9
            t1.append(("z", sway * math.sin(ph)))
            t2 = [("z", 1.3 * sway * math.sin(ph - 0.7)), ("y", 0.8 * sway * math.sin(ph + 0.4))]
        p[f"gill-{g}.LR.1"] = t1
        if t2:
            p[f"gill-{g}.LR.2"] = t2
    return p


def tail(swish=0.0, curl=0.0, lift=0.0, lag=0.0, t=0.0):
    """Tail pose: swish turns it to the figure's left (+) or right (-), more
    towards the tip; curl bends every bone the same way; lag sends the swish
    down the tail as a wave."""
    p = {}
    for i in range(4):
        w = (0.55 + 0.25 * i)
        z = swish * w
        if lag:
            z = swish * w * math.sin(t * G.TAU - lag * i) if t is not None else z
        p[f"tail.{i + 1}"] = [("z", z + curl), ("x", -lift * (0.6 + 0.2 * i))]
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
WAVE_L = {"upperArm.L": [("y", -28), ("z", -25)], "lowerArm.L": [("y", -26), ("z", -10)], "hand.L": [("y", 0)]}
THINK_L = {"upperArm.L": [("y", 5), ("z", -100)], "lowerArm.L": [("y", -80)], "hand.L": [("y", -10)]}
POINT_FWD_L = {"upperArm.L": [("y", 4), ("z", -84)], "lowerArm.L": [("z", -4)]}
POINT_SIDE_L = {"upperArm.L": [("y", 8), ("z", -15)], "lowerArm.L": [("z", -4)]}
HANDS_TOGETHER = {"upperArm.LR": [("y", -15), ("z", -90)], "lowerArm.LR": [("z", -60)]}


def wave(t):
    """The right hand raised beside the cheek, waving three times."""
    up = G.smoothstep(min(1, t / 0.2)) * G.smoothstep(min(1, (1 - t) / 0.2))
    sw = math.sin((t - 0.2) / 0.6 * 3 * G.TAU) if 0.2 < t < 0.8 else 0.0
    rest = right({**ARMS_DOWN_L, "hand.L": [("y", 0)]})
    raised = right(WAVE_L)
    p = blend_poses(rest, raised, up)
    p["lowerArm.R"] = p["lowerArm.R"] + mirror_turns([("y", (3 + 9 * sw) * up)])
    p["hand.R"] = p.get("hand.R", []) + mirror_turns([("y", (3 + 10 * sw) * up)])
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
    p["hand.R"] = p["hand.R"] + mirror_turns([("y", 5 * max(0.0, math.sin(t * G.TAU * 2)))])
    return merge(p, {"head": [("y", 4), ("x", -3 + 1.0 * a), ("z", -6)],
                     "chest": [("x", 2)]},
                 gills(0.0, sway=2.5, t=t), tail(swish=-5 + 3 * a))


def asleep(t):
    a = math.sin(t * G.TAU)
    return merge({
        "upperLeg.LR": [("x", -46)], "lowerLeg.LR": [("x", 80)], "foot.LR": [("x", -34)],
        "loc": {"hips": (0, -0.085, 0.05)},
        "hips": [("x", 4)],
        "chest": [("x", 9 + 1.5 * a)], "spine": [("x", 3)],
        "neck": [("x", 5)], "head": [("x", 14 + 1.5 * a), ("y", 8)],
        "upperArm.LR": [("y", 50), ("z", -45)], "lowerArm.LR": [("z", -60)],
    }, gills(-0.8), tail(curl=-17, lift=0))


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


# the face each clip shows on the contact sheets (the state's face; clips carry bones only)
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
    "arms-down": {"upperArm.LR": [("y", 68), ("z", -8)], "lowerArm.LR": [("z", -6)]},
    "wave": merge(ARMS_DOWN_L, right(WAVE_L), {"head": [("y", 4), ("z", -6)]}),
    "think": merge(ARMS_DOWN_L, right(THINK_L), {"head": [("y", 4), ("x", -3), ("z", -6)]}),
    "point-forward": merge(ARMS_DOWN_L, right(POINT_FWD_L)),
    "point-left": merge(right(ARMS_DOWN_L), POINT_SIDE_L, {"head": [("z", 25)]}),
    "point-right": merge(ARMS_DOWN_L, right(POINT_SIDE_L), {"head": [("z", -25)]}),
    "hands-together": dict(HANDS_TOGETHER),
    "arms-up": {"upperArm.LR": [("y", -34), ("z", -14)], "lowerArm.LR": [("z", -10)], "head": [("x", -6)]},
    "arms-forward": {"upperArm.LR": [("z", -90), ("y", 10)], "lowerArm.LR": [("z", -6)]},
    "arms-back": {"upperArm.LR": [("y", 55), ("z", 35)]},
    "elbows": {"upperArm.LR": [("y", 20), ("z", -10)], "lowerArm.LR": [("z", -130)]},
    "shrug": {**STAND, "shoulder.LR": [("y", -10), ("z", -20)]},
    "shoulders-back": {**STAND, "shoulder.LR": [("y", 8), ("z", 12)]},
    "legs-apart": {**STAND, "upperLeg.L": [("x", -45)], "upperLeg.R": [("x", 30)], "lowerLeg.L": [("x", 40)]},
    "crouch": {**STAND, "upperLeg.LR": [("x", -45)], "lowerLeg.LR": [("x", 80)], "foot.LR": [("x", -35)],
               "chest": [("x", 10)], "loc": {"hips": (0, -0.085, 0.05)}},
    "head-left": {**STAND, "head": [("z", 40)], "neck": [("z", 15)]},
    "head-right": {**STAND, "head": [("z", -40)], "neck": [("z", -15)]},
    "head-tilt-left": {**STAND, "head": [("y", 12)], "neck": [("y", 4)]},
    "head-tilt-right": {**STAND, "head": [("y", -12)], "neck": [("y", -4)]},
    "head-down": {**STAND, "head": [("x", 18)], "neck": [("x", 8)]},
    "head-up": {**STAND, "head": [("x", -12)], "neck": [("x", -4)]},
    "head-turn-tilt": {**STAND, "head": [("z", 40), ("y", 12), ("x", 6)], "neck": [("z", 15), ("y", 4)]},
    "gills-flared": with_stand(gills(1.0)),
    "gills-relaxed": with_stand(gills(-1.0)),
    "tail-left": with_stand(tail(curl=18)),
    "tail-right": with_stand(tail(curl=-22)),
    "tail-curl": with_stand(tail(curl=-20, lift=-10)),
    "tail-up": with_stand(tail(lift=15)),
}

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
    ("tail", "body", ("tail.1", 0.42)),
]


def apply_option_shapes(obj, shapes):
    pass


if __name__ == "__main__":
    from common import pipeline
    pipeline.main(sys.modules[__name__])
