"""The axolotl: a broad flat head with wide-set eyes and a wide gentle smile
(the family face), three feathery gills a side, a chunky body with a soft
belly, and a finned tail resting straight back, its fin running onto the
back. Nine colour presets, each one painted body texture, from the concept
in docs/design/visual/examples/chibi-designs-4.js (search "var AX").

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

import numpy as np  # noqa: E402
from mathutils import Matrix, Vector  # noqa: E402

from common import anim as A  # noqa: E402
from common import face as F  # noqa: E402
from common import family  # noqa: E402
from common import geom as G  # noqa: E402
from common import paint as P  # noqa: E402
from common import texture as T  # noqa: E402
from common import uv as U  # noqa: E402
from common.rig import Bone, blend_poses, chain, mirror_turns, mirrored  # noqa: E402

ID = "axolotl"
NAME = "Axolotl"

# --------------------------------------------------------------------------
# Proportions, in kit units (floor at y = 0)

# The head is about 52 % of the standing height: broad and flat, sitting
# squat on a chunky pear of a body with no neck showing. The shoulders sit
# high under the head's sides; the arms are short enough to hang close to
# the body, and a raised hand reaches the head's middle with a lean.
HEAD_C = (0.0, 1.94, 0.0)
HEAD_R = (0.92, 0.68, 0.80)
HEAD_E, HEAD_F = 2.25, 2.0       # superquadric: a squarer outline seen from above, an oval from the front
HEAD_GAUGE = G.superquadric_gauge(HEAD_R, HEAD_E, HEAD_F)

BODY_Y0, BODY_TOP = 0.27, 1.62    # the top of the body is hidden in the head: no neck
BODY_WB, BODY_WT, BODY_D = 0.70, 0.46, 0.86
BODY_TAPER = 0.8                  # a pear: the belly low and round, the shoulders under the head

ARM_Y = 1.14
SHOULDER_X, ELBOW_X, WRIST_X = 0.50, 0.83, 1.13   # the shoulder at the side of the chunky chest
HIP = (0.24, 0.40, 0.0)
KNEE = (0.24, 0.25, 0.0)
ANKLE = (0.24, 0.10, 0.0)
LEG_R = 0.12                      # family.LIMB_R
FOOT_C, FOOT_R = (0.24, 0.088, 0.04), (0.14, 0.088, 0.165)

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

# the family face (face.FAMILY), set wide on the broad head (the eyes 30
# degrees out, a little larger), the gaze scaled to that spacing, and the
# family mouth drawn wider (MOUTH_WIDE) for the axolotl's wide gentle
# smile. The blush is painted into the body texture.
FACE = F.FaceSpec.family(eye_x=30, eye_y=1, eye_s=1.12, mouth_y=-22, mouth_s=0.78, gaze=(0.08, 0.058),
                         blush_at=(13, -14), blush_r=0.14)
FACE.blush_mesh = False
MOUTH_WIDE = 1.45                 # the family mouth's shapes, this much wider (not taller)

# --------------------------------------------------------------------------
# Colour presets (the manifest's option is written from these). Each is one
# painted body texture; every preset has the same parts and bones.

EYE = "#17141D"                   # the family's near-black for the eyes and the mouth
PINK = "#FF7D92"                  # tongue and blush


def preset(id_, name, body, belly, gills, fringe, fin, eye=EYE, top=None, under=0.84, note=""):
    """A colour preset: body, a paler belly, gills clearly deeper than the
    body, a lighter fringe on them and a fin a shade deeper; top: a colour
    the top of the head fades to (pale presets: so the light does not wash
    it out); under: how much darker the underside of the head and body is."""
    colours = {"body": body, "belly": belly, "gills": gills, "fringe": fringe, "fin": fin, "eye": eye,
               "top": top, "under": P.darker(body, under)}
    return dict(id=id_, name=name, note=note, show=[], colours=colours, wing_alpha=1.0, shapes={})


KINDS = [
    preset("pink", "Pink", "#EE9AB4", "#FADBE4", "#E4406F", "#EE7096", "#E27A99", top="#DE7898",
           note="Leucistic: light pastel pink, a paler belly, deeper pink gills and fin, a rosier top."),
    preset("wild", "Wild", "#94724F", "#D2B48D", "#5C5A2C", "#857C42", "#7D5E40", eye="#1A1512", under=0.86,
           note="Warm brown with olive gills and a sandy belly."),
    preset("gold", "Gold", "#F3BA36", "#F8D98A", "#E85C1C", "#F28A38", "#E69626", under=0.86,
           note="Yellow-gold with orange gills."),
    preset("cyan", "Cyan", "#8CCFE4", "#D2EEF6", "#0E9CC0", "#F27AA8", "#62B8D4", top="#62B4D2",
           note="Icy pale cyan with cyan gills fringed in pink."),
    preset("blue", "Blue", "#4A68DA", "#93AAF2", "#FF8420", "#FFB04E", "#3550C2", eye="#121630", under=0.86,
           note="The rare one: deep blue with orange gills."),
    preset("lavender", "Lavender", "#B39AEC", "#E2D7FA", "#7440D8", "#9B72EA", "#9276E0", top="#987BE0",
           note="Soft lilac with violet gills."),
    preset("mint", "Mint", "#8ED8B7", "#D6F2E5", "#FF6450", "#FF8E78", "#62C29C", top="#66C29C",
           note="Pale mint with coral gills."),
    preset("albino", "Albino", "#F9E8E4", "#FFFFFF", "#DE2848", "#EC5672", "#F4BDC7", eye="#561424",
           top="#F0CCC6", under=0.86, note="White with a warm blush, red gills and deep red eyes."),
    preset("melanoid", "Melanoid", "#5C546A", "#6E6682", "#7B6E92", "#9286A8", "#4A4358", eye="#110F15",
           under=0.88, note="Soft charcoal all over, gills a shade lighter."),
]
ACCESSORIES = [dict(id="none", name="None", show=[])]
VALIDATE_KINDS = ["pink"]         # the presets differ only in their textures: one pass checks them all
KINDS_SHEET = "colours"
KINDS_COLUMNS = 5

# two materials (R1-16): body and face, both textured and opaque. Their
# colours here only show before the textures load.
FIXED_COLOURS = {"body": "#FFFFFF", "face": "#FFFFFF"}
ALPHA = {}
DOUBLE_SIDED = set()
OPAQUE = {"body", "face"}
# the face alone is rougher than the family's 0.6: on the broad flat face the
# eyes otherwise catch a wide sheen and read grey, not near-black
MATERIAL_INPUTS = {"face": {"Roughness": 0.9}}

RENDER_SHADOW_JITTER = True
RENDER_FULL = dict(target=(0, 0, 0.42), dist=3.9, el=8, lens=60)
RENDER_HEAD = dict(target=(0, -0.05, 0.57), dist=2.2, el=4, lens=70)

# springs for the VRM file: the gills and the tail's last three bones. The
# export adds an end node at each chain's tip (gill-top.L.end, tail.end), so
# every bone listed here swings (VRM never turns a chain's last joint). Clips
# key only each chain's root (gill-*.1, tail.2) and tail.1; the springs
# carry the rest.
SPRINGS = ([dict(name=f"gill-{g}.{s}", bones=[f"gill-{g}.{s}.1", f"gill-{g}.{s}.2"], stiffness=1.2, drag=0.5,
                 radius=0.012)
            for g, *_ in GILLS for s in ("L", "R")]
           + [dict(name="tail", bones=["tail.2", "tail.3", "tail.4"], stiffness=2.0, drag=0.6, radius=0.02)])

# --------------------------------------------------------------------------
# The body texture: its layout, and the painter


def body_atlas():
    return U.Atlas((512, 512), {
        "head": (0, 256, 512, 256), "body": (0, 0, 256, 256),
        "arm": (256, 128, 128, 128), "leg": (384, 128, 64, 128), "foot": (448, 128, 64, 64),
        "hand": (448, 192, 64, 64), "tail": (256, 64, 128, 64), "gill": (384, 64, 64, 64),
        "fringe": (448, 64, 64, 64), "fin": (256, 0, 128, 64),
    }, pad=2)


ATLAS = body_atlas()

# the belly, in the body box's own terms: centred at the front (u 0.5), at
# BELLY_T of the body's height, BELLY_U turns round and BELLY_H high (half
# sizes), with a soft edge BELLY_SOFT wide (R1-09)
BELLY_T, BELLY_U, BELLY_H, BELLY_SOFT = 0.36, 0.146, 0.25, 0.12
LID_SHADE = 0.94


def fin_path_2d():
    """The tail's centre line seen from the side, (-z, y): the fin's 2D frame."""
    return [(-p[2], p[1]) for p in TAIL_FIN_BACK + TAIL_PTS[1:]]


FIN_XY = None   # the fin's 2D rectangle in its box, set in build_parts


def fin_xy_box(verts2d):
    xs, ys = [p[0] for p in verts2d], [p[1] for p in verts2d]
    return ATLAS.square_xy("fin", (min(xs), min(ys), max(xs), max(ys)), margin=0.02)


def paint(texdir):
    """One body texture per colour preset, and the face atlas (per preset:
    the albino's eyes are red); each preset's `textures` names them."""
    head = head_surface()
    fin_box = fin_xy_box(fin_points_2d())
    for k in KINDS:
        c = k["colours"]
        face_png, _ = P.face_atlas({"dark": c["eye"], "light": "#FFFFFF", "tongue": PINK, "blush": PINK,
                                    "mouth": c["eye"]}, os.path.join(texdir, f"face-{k['id']}.png"))
        cv = P.Canvas(ATLAS, background=c["body"])
        for b in ("head", "body", "arm", "leg", "foot", "hand", "tail"):
            cv.fill(b, c["body"])
        cv.fill("gill", c["gills"])
        cv.fill("fringe", c["fringe"])
        cv.fill("fin", c["fin"])
        # the head: darker towards the underside, and on pale presets the top
        # fades to a deeper tone, so the key light does not wash it white.
        # Both stay clear of the eyes' band (the lids take the colour there).
        Y, Pt = cv.head_grid("head")
        cv.over("head", c["under"], 0.9 * T.smoothstep(-18.0, -78.0, Pt))
        if c["top"]:
            cv.over("head", c["top"], T.smoothstep(14.0, 70.0, Pt))
        # under each eye, where the eye hides the head, the colour the mood
        # lids take: a shade darker than the head, as the lid lies a little
        # above the head and catches more light
        for s in (1, -1):
            cv.patch("head", s * FACE.eye_x, FACE.eye_y, 3.0, 3.0, P.darker(c["body"], LID_SHADE), soft=0.5)
        # the blush, a soft tint on each cheek (no see-through face material)
        for s in (1, -1):
            yaw = s * (FACE.eye_x + FACE.blush_at[0])
            pitch = FACE.eye_y + FACE.blush_at[1]
            q = head.surface(Vector((math.sin(math.radians(yaw)) * math.cos(math.radians(pitch)),
                                     math.sin(math.radians(pitch)),
                                     math.cos(math.radians(yaw)) * math.cos(math.radians(pitch)))))
            r = math.degrees(FACE.blush_r * FACE.eye_s / (q - head.c).length)
            cv.tint("head", yaw, pitch, r, PINK, 0.5, sy=FACE.blush_sy)
        # the body: the belly a soft oval at the front (u 0.5 is the front),
        # the bottom a little darker
        X, Yb = cv.grid("body")
        d = np.hypot((X - 0.5) / BELLY_U, (Yb - BELLY_T) / BELLY_H)
        cv.over("body", c["belly"], T.smoothstep(1.0 + BELLY_SOFT / 2, 1.0 - BELLY_SOFT / 2, d))
        cv.over("body", c["under"], 0.7 * T.smoothstep(0.3, 0.02, Yb))
        # the fin: its own colour by the tail, deepening towards the edge
        Xf, Yf = cv.grid("fin", fin_box)
        dist, _ = T.polyline_dist(Xf, Yf, fin_path_2d())
        cv.over("fin", P.darker(c["fin"], 0.84), T.smoothstep(0.12, 0.34, dist))
        body_png = cv.finish(os.path.join(texdir, f"body-{k['id']}.png"))
        k["textures"] = {"body": body_png, "face": face_png}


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
UP = (0, 1, 0)                    # the bend axis of the gills (swing) and the tail (swish), kit


def bones():
    hx = HIP[0]
    b = [
        Bone("hips", NECK_CHAIN[0], NECK_CHAIN[1]),
        Bone("spine", NECK_CHAIN[1], NECK_CHAIN[2], "hips"),
        Bone("chest", NECK_CHAIN[2], NECK_CHAIN[3], "spine"),
        Bone("neck", NECK_CHAIN[3], NECK_CHAIN[4], "chest"),
        Bone("head", HEAD_PIVOT, (0, HEAD_C[1] + HEAD_R[1], HEAD_PIVOT[2]), "neck"),
        Bone("shoulder.L", (0.10, ARM_Y, 0), (SHOULDER_X, ARM_Y, 0), "chest"),
        Bone("upperArm.L", (SHOULDER_X, ARM_Y, 0), (ELBOW_X, ARM_Y, 0), "shoulder.L"),
        Bone("lowerArm.L", (ELBOW_X, ARM_Y, 0), (WRIST_X, ARM_Y, 0), "upperArm.L"),
        Bone("hand.L", (WRIST_X, ARM_Y, 0), (WRIST_X + 0.2, ARM_Y, 0), "lowerArm.L"),
        Bone("upperLeg.L", HIP, KNEE, "hips"),
        Bone("lowerLeg.L", KNEE, ANKLE, "upperLeg.L"),
        Bone("foot.L", ANKLE, (hx, 0.06, 0.22), "lowerLeg.L", roll=(0, 0, 1)),
    ]
    # chains keep one roll along their bones, local x on the bend axis (R1-23)
    for g in GILLS:
        b += chain(f"gill-{g[0]}", gill_points(1, g), "head", UP, side="L")
    b = mirrored(b)
    b += chain("tail", TAIL_PTS, "hips", UP)
    return b


# --------------------------------------------------------------------------
# Body profile


def body_radius(t):
    return ((BODY_WB + (BODY_WT - BODY_WB) * G.smoothstep(t) ** BODY_TAPER)
            * math.sin(math.pi * min(1.0, max(0.0, t))) ** 0.5)


def body_height(t):
    return BODY_Y0 + (BODY_TOP - BODY_Y0) * t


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
    v, f = G.tube([inner] + pts, lambda q: 0.05 - 0.012 * q, ring=7, seg=9, cap_rings=2)
    p.add(v, f, "body", face_uvs=U.tube(v, f, ATLAS.box("gill"), [inner] + pts))
    fringe = ATLAS.cell("fringe")
    sm = G.catmull([tuple(q) for q in curve], 40)
    n = GILL_FILAMENTS
    for j in range(n):
        t = 0.26 + 0.66 * j / (n - 1)
        q = sm[round(t * 40)]
        sz = 0.82 + 0.38 * math.sin(math.pi * (t - 0.2))
        for u in (1, -1):
            loc = Vector((q.x, q.y + u * 0.065 * sz, q.z))
            R = Matrix.Rotation(-u * s * 0.55, 3, "Z")
            v, f = G.ellipsoid((0, 0, 0), (0.04 * sz, 0.095 * sz, 0.034), nu=5, nv=3)
            v = [tuple(root + M @ (loc + R @ Vector(x))) for x in v]
            p.add(v, f, "body", face_uvs=U.point(f, fringe))
    v, f = G.ellipsoid((0, 0, 0), (0.07, 0.07, 0.064), nu=7, nv=4)
    tip = root + M @ curve[-1]
    p.add([tuple(tip + M @ Vector(x)) for x in v], f, "body", face_uvs=U.point(f, fringe))
    return p


def fin_sweep():
    """The fin's verts and faces: a thin sweep that starts low on the back
    as a crest, runs down onto the tail and grows tall along it, with a
    smaller fin below; both run past the tip into a rounded paddle."""
    path = tail_path()
    r0, r1 = TAIL_R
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
    return G.sweep(fin_path, fin_sec, ring=12, seg=26)


def fin_points_2d():
    v, _ = fin_sweep()
    return [(-q[2], q[1]) for q in v]


def tail_part():
    """The tail: a soft tapered body, flattened side to side, centred behind
    the rump, with its fin (fin_sweep)."""
    p = G.Part("tail", group="always")
    path = tail_path()
    r0, r1 = TAIL_R

    def tail_sec(s, a):
        close = math.sin(math.pi / 2 * min(1.0, s / 0.05)) ** 0.5
        end = math.sqrt(max(0.0, 1 - (max(0.0, s - 0.93) / 0.07) ** 2))
        r = (r0 + (r1 - r0) * s ** 0.9) * close * end
        return (0.78 * r * math.cos(a), r * math.sin(a))
    v, f = G.sweep(path, tail_sec, ring=12, seg=18)
    p.add(v, f, "body", face_uvs=U.tube(v, f, ATLAS.box("tail"), TAIL_PTS, ref=(0, 1, 0)))
    v, f = fin_sweep()
    v2 = [(-q[2], q[1]) for q in v]
    p.add(v, f, "body", face_uvs=U.planar(v2, f, ATLAS.box("fin"), fin_xy_box(v2)))
    return p


def arm_radius(q):
    """The family's arm radius (0.13 at the shoulder to 0.11 at the wrist),
    slimmer only at the root hidden in the body, so the top of the shoulder
    stays clear of the head when it tilts."""
    return (0.80 + 0.20 * G.smoothstep(q / 0.22)) * family.arm_radius(q)


def build_parts():
    Ps = []
    head = head_surface()

    p = G.Part("head", bone="head", group="always")
    v, f = G.star_surface(HEAD_C, HEAD_GAUGE, nu=36, nv=20)
    p.add(v, f, "body", face_uvs=U.spherical(v, f, ATLAS.box("head"), HEAD_C))
    Ps.append(p)

    p = G.Part("body", group="always")
    v, f = G.lathe(body_radius, body_height, depth=BODY_D, nu=32, nv=20)
    p.add(v, f, "body", face_uvs=U.cylindrical(v, f, ATLAS.box("body"), v_range=(BODY_Y0, BODY_TOP), depth=BODY_D))
    Ps.append(p)

    face = F.build_face(head, FACE, dict(dark="face-dark", light="face-light", tongue="tongue", mouth="face-mouth",
                                         lid="lid"), mouth_fn=mouth_shapes)
    at = P.face_atlas_layout()
    # the face's parts on their atlas cells; the mood lids in the body
    # texture, at the head's colour round each eye
    U.by_material(face, {"face-dark": at.cell("dark"), "face-light": at.cell("light"),
                         "tongue": at.cell("tongue"), "face-mouth": at.cell("mouth"),
                         "lid.L": (U.head_uv(FACE.eye_x, FACE.eye_y, ATLAS.box("head")), "body"),
                         "lid.R": (U.head_uv(-FACE.eye_x, FACE.eye_y, ATLAS.box("head")), "body")}, "face")
    face.info["group"] = "always"
    Ps.append(face)

    for s, side in ((1, "L"), (-1, "R")):
        p = G.Part(f"arm.{side}", group="always")
        path = [(s * 0.38, ARM_Y, 0), (s * ELBOW_X, ARM_Y, 0), (s * (WRIST_X + 0.02), ARM_Y, 0)]
        v, f = G.tube(path, arm_radius, ring=12, seg=12, cap_rings=3)
        p.add(v, f, "body", face_uvs=U.tube(v, f, ATLAS.box("arm"), path, ref=(0, 1, 0)))
        Ps.append(p)
        p = G.Part(f"hand.{side}", bone=f"hand.{side}", group="always")
        v, f = family.hand((s * WRIST_X, ARM_Y, 0), (s, 0, 0), (0, 0, 1), nu=14, nv=8)
        p.add(v, f, "body", face_uvs=U.spherical(v, f, ATLAS.box("hand"), (s * (WRIST_X + 0.13), ARM_Y, 0)))
        Ps.append(p)
        p = G.Part(f"leg.{side}", group="always")
        path = [(s * HIP[0], 0.46, 0), (s * KNEE[0], KNEE[1], 0), (s * ANKLE[0], ANKLE[1] + 0.04, 0)]
        v, f = G.tube(path, LEG_R, ring=12, seg=8, cap_rings=2)
        p.add(v, f, "body", face_uvs=U.tube(v, f, ATLAS.box("leg"), path))
        Ps.append(p)
        p = G.Part(f"foot.{side}", bone=f"foot.{side}", group="always")
        c = (s * FOOT_C[0], FOOT_C[1], FOOT_C[2])
        v, f = G.ellipsoid(c, FOOT_R, nu=14, nv=9)
        p.add(v, f, "body", face_uvs=U.spherical(v, f, ATLAS.box("foot"), c))
        Ps.append(p)
        for g in GILLS:
            Ps.append(gill_part(s, side, g))

    Ps.append(tail_part())
    return Ps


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
    body_chain = dict(points=NECK_CHAIN, bones=["hips", "spine", "chest", "neck"], blend=0.07)
    R = {"body": body_chain}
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
# Joint limits (degrees, rest-space axes as in figures/README.md), each axis
# alone, found with the validator; LIMITS_COMBINED are safe in any mix
# (validate.py's combined pass). Both go into the manifest.

LIMITS = {
    "spine": {"x": (-5, 8), "y": (-6, 6)},
    "chest": {"x": (-6, 10), "y": (-6, 6)},
    "neck": {"x": (-5, 8), "z": (-15, 15), "y": (-3, 3)},
    "head": {"x": (-16, 18), "z": (-40, 40), "y": (-9, 9)},
    "shoulder.LR": {"y": (-10, 4), "z": (-20, 8)},
    "upperArm.LR": {"y": (-45, 66), "z": (-95, 35)},
    "lowerArm.LR": {"z": (-90, 0), "y": (-75, 0)},
    "upperLeg.LR": {"x": (-45, 30)},
    "lowerLeg.LR": {"x": (0, 80)},
    "gill-top.LR.1": {"z": (-30, 24), "y": (-22, 22)},
    "gill-mid.LR.1": {"z": (-30, 24), "y": (-22, 22)},
    "gill-low.LR.1": {"z": (-30, 24), "y": (-22, 22)},
    "tail.1": {"z": (-30, 30), "x": (-14, 14)},
    "tail.2": {"z": (-30, 30), "x": (-14, 14)},
}
LIMITS_COMBINED = {
    "spine": {"x": (-5, 8), "y": (-6, 6)},
    "chest": {"x": (-6, 10), "y": (-6, 6)},
    "neck": {"x": (-5, 8), "z": (-15, 15), "y": (-2, 2)},
    "head": {"x": (-16, 6), "z": (-40, 40), "y": (-5, 5)},
    "shoulder.LR": {"y": (-8, 0), "z": (-15, 5)},
    "upperArm.LR": {"y": (0, 50), "z": (-40, 8)},
    "lowerArm.LR": {"z": (-45, 0), "y": (-20, 0)},
    "upperLeg.LR": {"x": (-45, 12)},
    "lowerLeg.LR": {"x": (0, 60)},
}

# --------------------------------------------------------------------------
# Poses and clips. A pose is {bone: [(axis, degrees), ...]}; '.LR' mirrors.

ARMS_DOWN_L = {"upperArm.L": [("y", 64), ("z", -8)], "lowerArm.L": [("z", -14)]}
STAND = {"upperArm.LR": [("y", 64), ("z", -8)], "lowerArm.LR": [("z", -14)]}
GILL_NAMES = [g[0] for g in GILLS]


def right(pose_l):
    """Write a one-sided pose in the left side's terms and put it on the right."""
    return {k.replace(".L", ".R"): mirror_turns(v) for k, v in pose_l.items()}


def merge(*poses):
    out = {}
    for pz in poses:
        for k, v in pz.items():
            if k == "loc":
                out["loc"] = v
            else:
                out[k] = out.get(k, []) + list(v)
    return out


def with_stand(extra):
    return merge(STAND, extra)


# the gills-flare driver's ends, degrees (figure.toml keeps the same numbers):
# fanned forward and spread at 1, laid back and closed up at -1
GILL_FLARE = dict(forward=-30, back=24, spread=22, close=0.5)


def gills(amount=0.0, sway=None, t=0.0):
    """Gill pose on each chain's root (the springs carry the tips): amount 1
    flares them (fanned forward and spread), -1 lays them back and together.
    sway adds a slow wave, the three gills a little apart."""
    p = {}
    F_ = GILL_FLARE
    spread = {"top": -F_["spread"], "mid": 0, "low": F_["spread"]}
    for i, g in enumerate(GILL_NAMES):
        a = amount
        z = F_["forward"] * a if a > 0 else -F_["back"] * a
        y = spread[g] * a if a > 0 else spread[g] * F_["close"] * a
        turns = [("z", z), ("y", y)]
        if sway:
            ph = t * G.TAU + i * 0.9
            turns += [("z", sway * math.sin(ph)), ("y", 0.5 * sway * math.sin(ph + 0.4))]
        p[f"gill-{g}.LR.1"] = turns
    return p


def tail(swish=0.0, curl=0.0, lift=0.0, lag=0.0, t=0.0, full=False):
    """Tail pose: swish turns it to the figure's right (+) or left (-), more
    on its second bone; lag sends the swish down the tail as a wave (an S).
    Clips key tail.1 and tail.2, the spring chain's root; full (stress
    poses only) bends all four bones, to test the chain's whole range."""
    p = {}
    n = 4 if full else 2
    for i in range(n):
        w = (0.8, 1.1, 1.0, 1.0)[i]
        z = swish * w
        if lag:
            z = swish * w * math.sin(t * G.TAU - lag * i)
        p[f"tail.{i + 1}"] = [("z", z + curl), ("x", lift * (0.6 + 0.2 * i))]  # +x raises a bone that points backwards
    return p


WAVE_L = {"shoulder.L": [("y", -8)], "upperArm.L": [("y", -30), ("z", -18)], "lowerArm.L": [("y", -8), ("z", -8)],
          "hand.L": [("y", 10)]}
WAVE_SWING = dict(fore=8, hand=16, depth=6)   # degrees each way round WAVE_L: forearm and hand wag, forearm sway
# the hand under the chin, its top touching it (found by a search over the arm's turns)
THINK_L = {"shoulder.L": [("z", -20)], "upperArm.L": [("y", -10), ("z", -75)], "lowerArm.L": [("z", -70), ("y", -15)]}
POINT_FWD_L = {"upperArm.L": [("y", 4), ("z", -84)], "lowerArm.L": [("z", -4)]}
POINT_SIDE_L = {"upperArm.L": [("y", 8), ("z", -15)], "lowerArm.L": [("z", -4)]}
HANDS_TOGETHER = {"upperArm.LR": [("y", 20), ("z", -70)], "lowerArm.LR": [("z", -50)]}
# the assistant's reach: looking up at a card (head, neck and chest share
# it), pointing high, across the body and behind
LOOK_UP = {"head": [("x", -16)], "neck": [("x", -5)], "chest": [("x", -5)]}
# pointing high: the shoulder lifts, the arm rises with the elbow a little
# bent, and the head and chest lean away so the hand clears the broad head
POINT_HIGH_L = {"shoulder.L": [("y", -10)], "upperArm.L": [("y", -25)], "lowerArm.L": [("y", -40)]}
LEAN_FROM_L = {"head": [("y", -7)], "neck": [("y", -2)], "chest": [("y", -6)]}
LEAN_FROM_R = {k: [(a, -d) for a, d in v] for k, v in LEAN_FROM_L.items()}
POINT_ACROSS_L = {"shoulder.L": [("z", -20)], "upperArm.L": [("y", 0), ("z", -95)], "lowerArm.L": [("z", -4)]}
POINT_BEHIND_L = {"upperArm.L": [("y", 20), ("z", 35)], "lowerArm.L": [("z", 0)]}


def REVIEW_POSES():
    """Poses for the assistant's reach, with the face each shows (iteration renders)."""
    return {
        "look-up": (merge(STAND, LOOK_UP), {"lookUp": 1.0}),
        "point-high": (STRESS["point-high-look"], {"lookUp": 1.0, "lookRight": 0.5}),
        "point-across": (STRESS["point-across"], {"lookLeft": 0.8}),
        "point-behind": (STRESS["point-behind"], {"lookRight": 1.0}),
        "wave": (merge(STRESS["wave"], gills(0.35)), {"smile": 0.85}),
        "think": (STRESS["think"], {"lookUp": 0.6, "lookRight": 0.25}),
        "elbow-max": (STRESS["elbow-max"], {}),
        "hands-together": (STRESS["hands-together"], {}),
    }


ease = A.ease


def wave(t):
    """The right hand raised beside the cheek, waving three times."""
    up = ease(t, 0.0, 0.2) * (1 - ease(t, 0.8, 1.0))
    sw = math.sin((t - 0.2) / 0.6 * 3 * G.TAU) if 0.2 < t < 0.8 else 0.0
    sw2 = math.sin((t - 0.2) / 0.6 * 3 * G.TAU + 1.2) if 0.2 < t < 0.8 else 0.0
    rest = right({**ARMS_DOWN_L, "shoulder.L": [("y", 0)], "hand.L": [("y", 0)]})
    p = blend_poses(rest, right(WAVE_L), up)
    W = WAVE_SWING
    p["lowerArm.R"] = p["lowerArm.R"] + mirror_turns([("y", W["fore"] * sw * up), ("z", W["depth"] * sw2 * up)])
    p["hand.R"] = p.get("hand.R", []) + mirror_turns([("y", W["hand"] * sw * up)])
    p.update({k: list(v) for k, v in ARMS_DOWN_L.items()})
    p.update({"head": [("y", 4 * up), ("z", -6 * up)], "chest": [("y", 2 * up)]})
    return merge(p, gills(0.35 * up), tail(swish=6 * up))


def _idle_parts(t):
    return merge(gills(0.0, sway=4.0, t=t), tail(swish=7.0, lag=0.8, t=t))


# breathing, a weight shift from foot to foot, the head lagging; the gills
# sway and the tail swishes slowly
idle = A.Idle(STAND, HIP, ANKLE, cycle=120, chest=3.5, spine=2.0, shift=0.03, head=4.5, tilt=4.0, extra=_idle_parts)


def listen(t):
    return with_stand(merge({"chest": [("x", 7)], "spine": [("x", 4)], "head": [("y", 7), ("x", 5)],
                             "neck": [("x", 2)]}, gills(0.5), tail(lift=6, swish=-4)))


def think(t):
    a = math.sin(t * G.TAU)
    pat = max(0.0, math.sin(t * G.TAU * 3)) ** 2
    p = merge(ARMS_DOWN_L, right(THINK_L))
    p["hand.R"] = p.get("hand.R", []) + mirror_turns([("y", -3 * pat)])
    p["lowerArm.R"] = p["lowerArm.R"] + mirror_turns([("z", -2 * pat)])
    return merge(p, {"head": [("y", 4), ("x", -3 + 1.0 * a), ("z", -6)], "chest": [("x", 2)]},
                 gills(0.0, sway=2.5, t=t), tail(swish=-5 + 3 * a))


# asleep: crouched, the tail swung round the figure's right side (its root
# bones; the spring lays the rest down), so it shows from the front three-quarter view
ASLEEP_TAIL = {"tail.1": [("z", 30), ("x", -10)], "tail.2": [("z", 30), ("x", -4)]}


def asleep(t):
    a = math.sin(t * G.TAU)
    return merge({
        "upperLeg.LR": [("x", -46)], "lowerLeg.LR": [("x", 80)], "foot.LR": [("x", -34)],
        "loc": {"hips": (0, -0.064, 0.05)},
        "hips": [("x", 4)],
        "chest": [("x", 9 + 1.5 * a)], "spine": [("x", 3)],
        "neck": [("x", 5)], "head": [("x", 14 + 1.5 * a), ("y", 7)],
        "upperArm.LR": [("y", 50), ("z", -45)], "lowerArm.LR": [("z", -60)],
    }, gills(-0.8), ASLEEP_TAIL, {"tail.2": [("z", 3 * a)]})


# the foot's underside, (forward, up) from the ankle at rest, for the walk
SOLE = [(FOOT_C[2] - ANKLE[2] + FOOT_R[2] * math.sin(a), FOOT_C[1] - ANKLE[1] - FOOT_R[1] * math.cos(a))
        for a in [math.radians(x) for x in range(-90, 91, 10)]]


def _walk_parts(t, state):
    """The waddle's tail: an S-swish against the steps, its second bone a
    little behind the first; the gills bob."""
    return merge(tail(swish=13.0, lag=1.1, t=t), gills(0.0, sway=3.0, t=2 * t))


# a waddle: short, slow steps with a big side sway, the feet low, the tail swishing
WALK = A.Walk(HIP, KNEE, ANKLE, SOLE, stride=0.36, cycle=24, duty=0.6, lift=0.045, bob=0.03, sway=9,
              twist=3, arm=14, arms={"upperArm.L": [("y", 64), ("z", -8)], "lowerArm.L": [("z", -16)]},
              extra=_walk_parts)
walk = WALK


def wind_down(t):
    """A yawn and a stretch: arms up and out, the head back, then settle and
    droop a little."""
    up = ease(t, 0.05, 0.35) * (1 - ease(t, 0.65, 0.95))
    stretch = {"upperArm.LR": [("y", -30), ("z", 5)], "lowerArm.LR": [("z", -6), ("y", -20)],
               "shoulder.LR": [("y", 0)],
               "chest": [("x", -5)], "spine": [("x", -3)], "head": [("x", -11)], "neck": [("x", -3)]}
    rest = {"upperArm.LR": [("y", 64), ("z", -8)], "lowerArm.LR": [("z", -14), ("y", 0)], "shoulder.LR": [("y", 0)],
            "chest": [("x", 0)], "spine": [("x", 0)], "head": [("x", 0)], "neck": [("x", 0)]}
    p = blend_poses(rest, stretch, up)
    settle = ease(t, 0.7, 1.0)
    p["head"] = p["head"] + [("x", 6 * settle)]
    return merge(p, gills(0.6 * up - 0.4 * settle), tail(lift=6 * up, swish=8 * up))


def nod(t):
    e = math.sin(t * G.TAU * 2) * math.sin(math.pi * t)
    return with_stand(merge({"head": [("x", 14 * max(0, e) - 4 * max(0, -e))], "neck": [("x", 4 * e)],
                             "chest": [("x", 1.5 * e)]},
                            {f"gill-{g}.LR.1": [("y", 4 * e)] for g in GILL_NAMES}))


def shake(t):
    e = math.sin(t * G.TAU * 2) * math.sin(math.pi * t)
    return with_stand(merge({"head": [("z", 26 * e)], "neck": [("z", 9 * e)]},
                            {f"gill-{g}.LR.1": [("z", -5 * e)] for g in GILL_NAMES}))


def gill_flare(t):
    """The gills fan out and forward, hold, and settle back (driver gills-flare)."""
    a = ease(t, 0.0, 0.25) * (1 - ease(t, 0.65, 1.0))
    return with_stand(gills(a))


def tail_swish(t):
    """One swish to the left and the right, sent down the tail (driver tail-swish)."""
    return with_stand(tail(swish=-20, lag=0.7, t=t))


# name: (function of t in [0, 1), frames at 30 a second, loops)
CLIPS = {
    "stand": (lambda t: with_stand({}), 1, False),
    "idle": (idle, idle.cycle, True),
    "listen": (listen, 1, False),
    "think": (think, 90, True),
    "asleep": (asleep, 90, True),
    "walk": (walk, WALK.cycle, True),
    "wave": (wave, 66, False),
    "wind-down": (wind_down, 90, False),
    "nod": (nod, 36, False),
    "shake": (shake, 42, False),
    "gill-flare": (gill_flare, 40, False),
    "tail-swish": (tail_swish, 30, True),
}

# The faces of the shared clips come from common.anim.SHARED_FACE (wave
# smiles, nod smiles a little, think looks up and aside, asleep closes the
# eyes, wind-down yawns); the axolotl's own clips add theirs.
CLIP_FACE = {
    "gill-flare": lambda t: {"surprised": 0.4 * ease(t, 0.0, 0.25) * (1 - ease(t, 0.65, 1.0))},
}
FLOOR_FREE = []

# Stress poses for the clipping check: the gestures and the joint limits at their ends.
STRESS = {
    "arms-rest": dict(STAND),
    "arms-down": {"upperArm.LR": [("y", 66), ("z", -8)], "lowerArm.LR": [("z", -6)]},
    "wave": merge(ARMS_DOWN_L, right(WAVE_L), {"head": [("y", 4), ("z", -6)]}),
    "wave-in": merge(ARMS_DOWN_L, right({**WAVE_L, "lowerArm.L": [("y", -16), ("z", -14)], "hand.L": [("y", -6)]}),
                     {"head": [("y", 4), ("z", -6)]}),
    "wave-out": merge(ARMS_DOWN_L, right({**WAVE_L, "lowerArm.L": [("y", 0), ("z", -2)], "hand.L": [("y", 26)]}),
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
    # the elbow's full bend with the arm forward and down (R1-24): the hand meets the belly beyond 75
    "elbow-max": merge(ARMS_DOWN_L, right({"upperArm.L": [("y", 20), ("z", -60)], "lowerArm.L": [("z", -75)]})),
    "arms-forward": {"upperArm.LR": [("z", -90), ("y", 10)], "lowerArm.LR": [("z", -6)]},
    "arms-back": {"upperArm.LR": [("y", 55), ("z", 35)]},
    "elbows": {"upperArm.LR": [("y", 20), ("z", -10)], "lowerArm.LR": [("z", -90)]},
    "shrug": {**STAND, "shoulder.LR": [("y", -10), ("z", -20)]},
    "shoulders-back": {**STAND, "shoulder.LR": [("y", 4), ("z", 8)]},
    "legs-apart": {**STAND, "upperLeg.L": [("x", -45)], "upperLeg.R": [("x", 30)], "lowerLeg.L": [("x", 40)]},
    "crouch": {**STAND, "upperLeg.LR": [("x", -45)], "lowerLeg.LR": [("x", 80)], "foot.LR": [("x", -35)],
               "chest": [("x", 10)], "loc": {"hips": (0, -0.064, 0.05)}},
    "head-left": {**STAND, "head": [("z", 40)], "neck": [("z", 15)]},
    "head-right": {**STAND, "head": [("z", -40)], "neck": [("z", -15)]},
    "head-tilt-left": {**STAND, "head": [("y", 9)]},
    "head-tilt-right": {**STAND, "head": [("y", -9)]},
    "head-down": {**STAND, "head": [("x", 18)], "neck": [("x", 8)]},
    "head-up": {**STAND, "head": [("x", -16)], "neck": [("x", -5)], "chest": [("x", -5)]},
    "head-turn-tilt": {**STAND, "head": [("z", 40), ("y", 6), ("x", 6)], "neck": [("z", 15)]},
    "gills-flared": with_stand(gills(1.0)),
    "gills-relaxed": with_stand(gills(-1.0)),
    "tail-right": with_stand(tail(curl=18, full=True)),
    "tail-left": with_stand(tail(curl=-22, full=True)),
    "tail-curl": with_stand(tail(curl=-20, lift=-10, full=True)),
    "tail-up": with_stand(tail(lift=15, full=True)),
}

GESTURES = ["arms-rest", "wave", "think", "hands-together", "point-forward", "point-high-look", "point-across",
            "point-behind", "look-up", "arms-up", "gills-flared", "head-tilt-left"]


def gestures_sheet(ctx):
    """The gestures the arm range is for, front and three-quarter, larger than the stress sheet."""
    from common import rig as R
    paths = []
    for n in GESTURES:
        R.apply_pose(ctx["arm"], STRESS[n])
        for az, v in ((0, "front"), (-35, "3/4")):
            paths.append(ctx["tile"](f"gesture-{n}-{v}", f"{n}, {v}", az=az, w=300, h=360))
    return [ctx["montage"](paths, 6, os.path.join(ctx["rd"], "gestures.png"))]


def walk_sheet(ctx):
    """The walk from the side over a floor line, eight frames (R1-18)."""
    import bpy
    from common import anim as AN
    from common import materials as MAT
    from common import rig as R
    me = bpy.data.meshes.new("floor-line")
    me.from_pydata([(-0.0015, -1.2, 0), (0.0015, -1.2, 0), (0.0015, 1.2, 0), (-0.0015, 1.2, 0),
                    (-0.0015, -1.2, -0.004), (0.0015, -1.2, -0.004), (0.0015, 1.2, -0.004), (-0.0015, 1.2, -0.004)],
                   [], [(0, 1, 2, 3), (4, 5, 1, 0), (7, 6, 5, 4), (3, 2, 6, 7), (1, 5, 6, 2), (4, 0, 3, 7)])
    me.materials.append(MAT.make("_floor", "#C0392B"))
    line = bpy.data.objects.new("floor-line", me)
    bpy.data.collections["review"].objects.link(line)
    line.scale = (60, 1, 1)
    act = bpy.data.actions["walk"]
    paths = []
    for i in range(8):
        f = 1 + round(i * WALK.cycle / 8)
        R.apply_pose(ctx["arm"], {})
        AN.play(ctx["arm"], act, f)
        fr = dict(ctx["full"], el=0)
        paths.append(ctx["tile"](f"walkside-{i}", f"walk f{f}", frame=fr, az=-90, el=0, w=240, h=300))
    bpy.data.objects.remove(line, do_unlink=True)
    return [ctx["montage"](paths, 8, os.path.join(ctx["rd"], "walk-side.png"))]


REVIEW_SHEETS = {"gestures": gestures_sheet, "walk-side": walk_sheet}

# Parts that are meant to touch: (part A, part B, zone). zone None: anywhere;
# (bone, radius in kit units): only near that bone's head as posed.
ALLOW = [
    ("head", "body", ("neck", 0.62)), ("head", "face", None),
    ("arm.?", "body", ("upperArm.?", 0.42)),
    ("hand.?", "arm.?", ("hand.?", 0.22)),
    # a hand may rest on the belly or touch the chin, an arm lie against the body, but not sink in
    ("hand.?", "body", ("hand.?", 0.0)), ("hand.?", "head", ("hand.?", 0.0)), ("hand.?", "face", ("hand.?", 0.0)),
    ("hand.L", "hand.R", ("hand.L", 0.0)),
    ("leg.?", "body", ("upperLeg.?", 0.22)),
    ("foot.?", "leg.?", ("foot.?", 0.2)),
    ("gill-*", "head", ("gill-*", 0.16)),
    ("tail", "body", ("spine", 0.72)),    # the tail's root, and its fin running onto the back
]


def apply_option_shapes(obj, shapes):
    pass


if __name__ == "__main__":
    from common import pipeline
    pipeline.main(sys.modules[__name__])
