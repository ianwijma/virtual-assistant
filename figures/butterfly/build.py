"""The butterfly: a round chibi with a big head on a small plush body, short
plush limbs, slender curled feelers, a painted collar and four big patterned
wings. Ten wing patterns after
real butterflies, from the concept in
docs/design/visual/examples/chibi-designs-4.js (search "BF.variants").

Run from the repository root:

    blender --background --factory-startup --python figures/butterfly/build.py -- \
        --kind own --out figures/out/butterfly

Steps can be chosen with --steps (default: build,validate,render,export).
--repaint paints the wing textures again (they are painted when missing or
older than wings.py). See figures/README.md.
"""

import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, HERE)

from mathutils import Matrix, Vector  # noqa: E402

from common import anim as A  # noqa: E402
from common import face as F  # noqa: E402
from common import family  # noqa: E402
from common import geom as G  # noqa: E402
from common import paint as P  # noqa: E402
from common import texture as T  # noqa: E402
from common import uv as U  # noqa: E402
from common import gesture  # noqa: E402
from common.rig import Bone, blend_poses, chain, flat_chain, mirror_turns, mirrored  # noqa: E402

import wings as WG  # noqa: E402

ID = "butterfly"
NAME = "Butterfly"

# --------------------------------------------------------------------------
# Proportions, in kit units (head radius about 1, floor at y = 0)

# A big chibi head on a small plush body (R2-04, R1-08): the head is 54 %
# of the standing height (floor to the top of the head, feelers and wings
# left out). Appeal comes before reach: a raised hand stays below the head's
# middle, and pointing high leans the chest and the head away (GESTURES).
HEAD_C = (0.0, 2.46, 0.08)
HEAD_R = (1.00, 0.92, 0.95)
# a soft, plump pear: bottom and top width, bottom and top height, depth
BODY = dict(wb=0.55, wt=0.36, y0=0.40, y1=1.72, depth=0.88)
# above this the body's top (inside the head) is weighted to the head
BODY_HEAD_Y = 1.50
# the painted collar's band on the body texture (fractions of the body's height)
COLLAR_V = ((1.38 - BODY["y0"]) / (BODY["y1"] - BODY["y0"]), (1.56 - BODY["y0"]) / (BODY["y1"] - BODY["y0"]))

# Short plush arms out of the upper body's side under the head, in the
# family's tapered plush profile (family.plush_arm_radius, R2-09): full round
# the upper arm, easing to the wrist with a slight forearm swell, flowing
# into a mitten a little wider than the wrist; about half again as thick as
# the family's, for the bigger head, so the limbs sit in the family's range
# against the head's width (R5-04). At rest they hang through the shoulder
# bone too (DROP), held a little out from the belly, the hands by the hips.
ARM_Y = 1.30
ARM_ROOT = 0.18                        # where the arm's tube starts, inside the body
SHOULDER_X, ELBOW_X, WRIST_X = 0.44, 0.70, 0.92
ARM_TAPER = dict(upper=0.195, wrist=0.135, swell=0.006)
HAND_SIZE = 1.20                       # the family mitten (about a quarter wider than the wrist)
HAND_X = 0.162                         # the mitten's centre beyond the wrist
HIP = (0.20, 0.58, 0.0)
KNEE = (0.20, 0.35, 0.0)
ANKLE = (0.20, 0.13, 0.0)
LEG_R = (0.178, 0.132)                 # thigh and ankle: a plump thigh (R5-04) tapering to a slim ankle over the foot
FOOT_C, FOOT_R = (0.20, 0.09, 0.07), (0.168, 0.09, 0.22)


def arm_path(s):
    return [(s * ARM_ROOT, ARM_Y - 0.06, 0), (s * SHOULDER_X, ARM_Y, 0), (s * ELBOW_X, ARM_Y, 0),
            (s * (WRIST_X + 0.02), ARM_Y, 0)]


def _arm_q():
    p = [Vector(x) for x in arm_path(1)]
    L = [(p[i + 1] - p[i]).length for i in range(3)]
    return L[0] / sum(L)


ARM_Q = _arm_q()                       # where the shoulder joint lies along the arm's tube


ARM_ROOT_R = 0.17                      # the arm's root inside the body, kept slim so a shrug clears the head


def arm_radius(q):
    """The family's plush profile, except that inside the body the tube
    eases from a slimmer root (ARM_ROOT_R) up to the full upper arm at the
    shoulder joint: the thicker arm (R5-04) then clears the head in a shrug."""
    if q < ARM_Q:
        k = (q / ARM_Q) ** 2
        return ARM_ROOT_R + (family.plush_arm_radius(ARM_Q, ARM_Q, **ARM_TAPER) - ARM_ROOT_R) * k
    return family.plush_arm_radius(q, ARM_Q, **ARM_TAPER)


def leg_radius(q):
    """A plump thigh easing quickly to a slim shin and ankle (R5-04)."""
    return LEG_R[1] + (LEG_R[0] - LEG_R[1]) * (1 - q) ** 1.6


FEELER_ROOT_LOCAL = (0.27, 0.80, 0.16)
FEELER_PTS_LOCAL = [(0, 0, 0), (.035, .30, .045), (.125, .59, .07), (.27, .77, .07), (.41, .77, .06), (.45, .66, .05)]
# which points the three bones run between: the curl is shared by the second
# and third joints, so no bone of the chain turns more than about 50 degrees
# from the one before (R1-23); the curled tip rides on the last bone
FEELER_JOINTS = (0, 2, 3, 4)

# the family face (face.FAMILY), sized for 64 px with the wings in frame
# (R2-04): the eyes about a quarter of the head's height, the mouth drawn
# wider than the family's (MOUTH_WIDE, not taller); the blush is painted
FACE = F.FaceSpec.family(eye_x=22, eye_y=-5, eye_s=1.34, mouth_y=-27, mouth_s=1.04, gaze=(0.096, 0.07),
                         blush_at=(14, -15))
FACE.blush_mesh = False
# the big eyes' mood lid chords lower between its grid points than the
# family's: the highlights sit a little lower so the lid covers them in sad
# and angry (face.highlight_shapes)
FACE.highlight_lift = 0.003
MOUTH_WIDE = 1.45
# lashes at the outer top of each eye: (place along the lid 0..1 outwards, length, turn outwards)
LASHES = [(0.62, 0.075, 0.25), (0.86, 0.095, 0.55)]
LASH_W = 0.026

# The wings. Each lies in its own plane through its hinge behind the chest:
# tilted about the figure's x (fore: top back, hind: bottom back, so from the
# side the two fan apart into a V instead of reading as one blade, R1-08),
# and swept back about the plane's own up axis. That axis is the wing's fold
# hinge and the local z of both its bones, so a turn about lz opens (-) or
# folds (+) it, and both sides fold flat and parallel at +FOLD. The fore wing
# hangs nearer the middle and further back than the hind wing, so when folded
# it lies inside, as a resting butterfly's does; the hind wing sits lower,
# its top edge kept under the fore wing's lower edge so neither crosses the
# other at any fold. Outline points are the concept's (wings.py), turned by
# `turn` in the plane and scaled. The fore wings' visible span from the
# front is 2.4 widths of the head (R3-07; the std outline through the front
# camera, where the wings behind the head come out about 7 % smaller than
# in kit units): they hinge high and a little wide, rise above the head with
# their tips level with the feelers' and sweep back only 22 degrees, so most
# of each shows round the head from the front. The span sets the 64 px
# framing, so it is as large as keeps the eye at 7 px and the mouth at 6.
SWEEP = 22.0          # degrees: how far back the wings sweep at rest
SPREAD = -SWEEP       # turn from rest for fully spread (flat)
FOLD = 88.0 - SWEEP   # turn from rest for fully folded (88 degrees back: upright, together)
WING = {
    "fore": dict(hinge=(0.11, 1.38, -0.74), tilt=-15.0, turn=0.19, scale=1.63, joint=1.30, blend=0.40, cup=0.03),
    "hind": dict(hinge=(0.17, 1.12, -0.63), tilt=24.0, turn=0.18, scale=1.12, joint=0.74, blend=0.27, cup=0.03),
}
# the round pad on the back the wings hinge on, its front half sunk in the
# back; painted the colour of the wings' base (each pattern's root), so from the
# side it reads as where the wings join, not as a hump
WING_ROOT = ((0.0, 1.23, -0.47), (0.10, 0.17, 0.28))

# --------------------------------------------------------------------------
# Wing patterns (the manifest's option is written from these)

DARK, LIGHT, PINK = "#1C2030", "#FFFFFF", "#FF7D92"


def mix(a, b, t):
    a, b = int(a.lstrip("#"), 16), int(b.lstrip("#"), 16)
    ch = [round(((a >> s) & 255) + (((b >> s) & 255) - ((a >> s) & 255)) * t) for s in (16, 8, 0)]
    return "#%02X%02X%02X" % tuple(ch)


# the deeper underside of the cream and butter bodies leans golden, never
# pink, so a pale warm body reads as butter rather than skin (R5-01)
BUTTER = "#D9A441"


def pattern(id_, name, body, accent, note, under=None):
    """A wing pattern: its wing texture (wings.py), the wing set it shows,
    and the colours painted into its body texture. The body is a pale, soft
    colour chosen against the wings, so the two never fuse and the face and
    blush read (R4-02, R4-03); the accent colours of the wings go on the
    small parts: accent = (feet, feelers, collar, root). The root is the pad
    the wings hinge on, between the body's colour and the wings' base, so
    from the side and back it reads as where the wings join rather than a
    hump or a dark blob (R4-09)."""
    foot, feeler, collar, root = accent
    paint_ = {"body": body, "foot": foot, "feeler": feeler, "collar": collar, "root": root, "under": under}
    # the outline is a hard cut-out (glTF alphaMode MASK, rendering.md) on every
    # pattern; the glasswing's panes are cut out clear too, so nothing blends,
    # sorts or dithers
    return dict(id=id_, name=name, note=note, show=["wings-" + WG.pattern_variant(id_)], colours={}, paint=paint_,
                wing_alpha=1.0, shapes={}, cutout={"wing": 0.5})


# Bodies are pale and soft (the wing's own hue or a harmonious one at low
# saturation, light), so every pattern's body stands apart from its wings and
# the blush shows; each is painted only a little deeper underneath. None is
# a beige-pink skin tone, which made the figure read as a winged baby
# (R5-01): cream, butter, pale mint, pale sky or (the Purple Emperor only,
# against its purple wings) lavender. Feet, feelers and the collar carry the
# wings' accent colours.
KINDS = [
    pattern("own", "Own colours", "#FFF1C8", (WG.OWN_A, WG.OWN_RIM, "#D8F0EC", mix("#FFF1C8", WG.OWN_A, 0.45)),
            "The pattern in the assistant's two colours: a coral rose near the body, running out through a pale "
            "dawn band to a luminous aqua field and a soft teal rim with a pale scalloped lace and one soft spot "
            "a wing.", under=BUTTER),
    pattern("monarch", "Monarch", "#FFF6DA", ("#E8690F", "#1C1820", "#FFC27A", "#E9A26A"),
            "Orange with heavy black veins, a black rim with two rows of white dots, and a black tip.", under=BUTTER),
    pattern("morpho", "Blue Morpho", "#D2E2FF", ("#2F7BEF", "#0E1626", "#A9CCFF", "#93B4EE"),
            "Large round wings of bright electric blue with a black edge and a few white spots."),
    pattern("swallowtail", "Swallowtail", "#FFF4C8", ("#4C7BE8", "#1C1820", "#FFDF73", "#D9C894"),
            "Yellow and black with long tails, a blue band and a red spot by each tail.", under=BUTTER),
    pattern("peacock", "Peacock", "#FFF0C2", ("#C8382E", "#3B2420", "#F3D7A6", "#D99A8C"),
            "Rust red with four big eye spots of yellow, blue and black.", under=BUTTER),
    pattern("glasswing", "Glasswing", "#E2F0FA", ("#7A4A34", "#2A1A16", "#F1C7A2", "#B8C8D2"),
            "Clear glass panes in a dark brown frame with fine veins and a ring of white dots."),
    pattern("emerald", "Emerald swallowtail", "#D2F5E4", ("#1FB07E", "#10181A", "#8FE9C5", "#8CCDB2"),
            "Velvet black dusted green, with a glowing green band, blue on the lower wings and tails."),
    pattern("emperor", "Purple Emperor", "#E8DDFF", ("#6B3FB8", "#231A2A", "#C9B3F7", "#B5A0DE"),
            "Dark purple with a white band across both wings and an orange-ringed eye."),
    pattern("sunset", "Sunset", "#DCEEFF", ("#FF5E2E", "#15121C", "#93EBD0", "#A4B4C8"),
            "Black with shimmering green bands and rainbow lower wings with white-tipped tails "
            "(after the sunset moth)."),
    pattern("orangetip", "Orange-tip", "#DDF2D2", ("#FF8A2A", "#5A5F6A", "#FFFFFF", "#C8D8C4"),
            "Clean white wings with bright orange tips, a small black dot and soft green-mottled lower wings."),
]
ACCESSORIES = [dict(id="none", name="None", show=[])]
# the wing patterns differ only in textures and which of the two wing sets
# they show: one kind of each set is enough for the clipping check
VALIDATE_KINDS = ["own", "swallowtail"]

# three materials (R1-16): body and face are textured and opaque, the wings
# a texture with alpha. Their colours here only show before the textures load.
FIXED_COLOURS = {"body": "#FFFFFF", "face": "#FFFFFF", "wing": "#FFFFFF"}
ALPHA = {}
DOUBLE_SIDED = {"wing"}
OPAQUE = {"body", "face"}

# review sheets
RENDER_FULL = dict(target=(0, 0, 0.62), dist=7.4, el=8, lens=60)
RENDER_SAMPLES = 24     # the dithered wing alpha (glass panes) wants a few more samples
RENDER_HEAD = dict(target=(0, -0.05, 0.73), dist=2.2, el=4, lens=70)
KINDS_SHEET = "patterns"
KINDS_VIEWS = [(-22, "three-quarter front"), (160, "back")]


# --repaint is this figure's own flag; the shared argument parser does not know it
REPAINT = "--repaint" in sys.argv
if REPAINT:
    sys.argv.remove("--repaint")

# --------------------------------------------------------------------------
# Textures: the body texture's layout, and the painters

BODY_TEX = (512, 512)
ATLAS = U.Atlas(BODY_TEX, {
    "head": (0, 256, 512, 256), "body": (0, 0, 256, 256),
    "collar": (256, 192, 128, 64), "arm": (256, 128, 128, 64), "hand": (384, 192, 64, 64),
    "foot": (448, 192, 64, 64), "leg": (384, 128, 64, 64), "feeler": (448, 128, 64, 64),
    "root": (256, 64, 64, 64),
}, pad=2)
FACE_COLOURS = {"dark": DARK, "light": LIGHT, "tongue": PINK, "blush": PINK, "mouth": DARK, "lash": DARK}


def underside(c, tint=None):
    """The body's colour underneath: only a little deeper (towards `tint`
    when given: golden for the cream and butter bodies), so the pale bodies
    keep their softness (the lights shade the rest)."""
    return P.mix(P.darker(c, 0.93), tint or c, 0.14 if tint else 0.0)


def paint(texdir):
    """Per pattern: its wing texture (wings.py, painted when wings.py is
    newer), its body texture (head, body, collar, arms, hands, legs, feet,
    feelers, the blush) and the shared face atlas; each pattern's
    `textures` names them."""
    wings_png = WG.paint_all(texdir, force=REPAINT)
    face_png, _ = P.face_atlas(FACE_COLOURS, os.path.join(texdir, "face.png"))
    head = F.HeadSurface(HEAD_C, HEAD_R)
    for k in KINDS:
        c = k["paint"]
        base, under = c["body"], underside(c["body"], c["under"])
        cv = P.Canvas(ATLAS, background=base)
        # the head: the body colour, a shade darker under the chin
        cv.fill("head", base)
        _, pitch = cv.head_grid("head")
        cv.over("head", under, 0.55 * T.smoothstep(-30.0, -85.0, pitch))
        for sd in (1, -1):
            yaw = sd * (FACE.eye_x + FACE.blush_at[0])
            pt = FACE.eye_y + FACE.blush_at[1]
            q = head.surface(Vector((math.sin(math.radians(yaw)) * math.cos(math.radians(pt)),
                                     math.sin(math.radians(pt)),
                                     math.cos(math.radians(yaw)) * math.cos(math.radians(pt)))))
            r = math.degrees(FACE.blush_r * FACE.eye_s / (q - head.c).length)
            cv.tint("head", yaw, pt, r, PINK, 0.5, sy=FACE.blush_sy)
        # the body: lightest at the chest, darker towards the underside
        cv.fill("body", base)
        _, v = cv.grid("body")
        cv.over("body", under, 0.75 * T.smoothstep(0.75, 0.05, v))
        # a soft pale collar painted round the top of the body, under the head
        # (a separate collar ring met the head whenever it turned, R1-24)
        cv.over("body", c["collar"], T.smoothstep(COLLAR_V[0] - 0.04, COLLAR_V[0], v)
                * T.smoothstep(COLLAR_V[1] + 0.03, COLLAR_V[1], v))
        cv.fill("collar", c["collar"])
        cv.fill("arm", base)
        cv.fill("hand", base)
        cv.fill("leg", base)
        _, v = cv.grid("leg")
        cv.over("leg", under, 0.6 * v)          # v runs from the hip to the ankle
        cv.fill("foot", c["foot"])
        cv.fill("feeler", c["feeler"])
        cv.fill("root", c["root"])
        body_png = cv.finish(os.path.join(texdir, f"body-{k['id']}.png"))
        k["textures"] = {"body": body_png, "face": face_png, "wing": wings_png[k["id"]]}


# --------------------------------------------------------------------------
# Skeleton


# hips, spine, chest, neck and head joints. The head turns about a point
# 0.66 kit above its base, a little below its middle (R3-06): looking up
# then swings the back of the head back only a little, so it clears the
# wings close behind it, and a turn keeps the head in place over the body.
SPINE = [(0, 0.58, 0), (0, 0.80, 0), (0, 1.04, 0), (0, 1.32, -0.01), (0, 2.20, 0.02)]


def wing_frame(which):
    """Kit-space rotation of the left wing's plane: x along the span, y up
    the hinge (the fold axis), z the plane's front."""
    w = WING[which]
    return Matrix.Rotation(math.radians(w["tilt"]), 3, "X") @ Matrix.Rotation(math.radians(SWEEP), 3, "Y")


def wing_point(which, p, s=1):
    """A concept-space outline point of the wing, on the figure (kit)."""
    w = WING[which]
    c, sn = math.cos(w["turn"]), math.sin(w["turn"])
    x = w["scale"] * (p[0] * c - p[1] * sn)
    y = w["scale"] * (p[0] * sn + p[1] * c)
    q = Vector(w["hinge"]) + wing_frame(which) @ Vector((x, y, w["cup"] * x * x))
    return (s * q.x, q.y, q.z)


def wing_chain(which, s=1):
    w = WING[which]
    M = wing_frame(which)
    h = Vector(w["hinge"])
    pts = [h, h + M @ Vector((w["joint"], 0, 0)), h + M @ Vector((w["joint"] + 0.8, 0, 0))]
    return [(s * p.x, p.y, p.z) for p in pts]


def bones():
    hx, hy, hz = HIP
    b = [
        Bone("hips", SPINE[0], SPINE[1]),
        Bone("spine", SPINE[1], SPINE[2], "hips"),
        Bone("chest", SPINE[2], SPINE[3], "spine"),
        Bone("neck", SPINE[3], SPINE[4], "chest"),
        Bone("head", SPINE[4], (0, 3.20, 0.02), "neck"),
        Bone("shoulder.L", (0.10, ARM_Y, 0), (SHOULDER_X, ARM_Y, 0), "chest"),
        Bone("upperArm.L", (SHOULDER_X, ARM_Y, 0), (ELBOW_X, ARM_Y, 0), "shoulder.L"),
        Bone("lowerArm.L", (ELBOW_X, ARM_Y, 0), (WRIST_X, ARM_Y, 0), "upperArm.L"),
        Bone("hand.L", (WRIST_X, ARM_Y, 0), (WRIST_X + 0.2, ARM_Y, 0), "lowerArm.L"),
        Bone("upperLeg.L", HIP, KNEE, "hips"),
        Bone("lowerLeg.L", KNEE, ANKLE, "upperLeg.L"),
        Bone("foot.L", ANKLE, (hx, 0.06, 0.26), "lowerLeg.L", roll=(0, 0, 1)),
    ]
    # the feelers: one roll along the chain, local x the curl axis (R1-23)
    fp = feeler_points(1)
    b += chain("feeler", [fp[i] for i in FEELER_JOINTS], "head", feeler_axis(), side="L")
    for which in ("fore", "hind"):
        roll = tuple(G.K(wing_frame(which) @ Vector((0, 1, 0))) - G.K((0, 0, 0)))
        c = wing_chain(which)
        b.append(Bone(f"wing-{which}.L.1", c[0], c[1], "chest", roll=roll))
        b.append(Bone(f"wing-{which}.L.2", c[1], c[2], f"wing-{which}.L.1", roll=roll))
    return mirrored(b)


def feeler_points(s):
    """The feeler's points laid into one plane (rig.flat_chain), so every
    bone of the chain has the same local X and the frames differ only by
    the curl about it (R1-23)."""
    return flat_chain(_feeler_points(s))[0]


def feeler_axis():
    """The left feeler's bend axis: the normal of its plane."""
    return flat_chain(_feeler_points(1))[1]


def _feeler_points(s):
    th = -s * 0.10
    c, sn = math.cos(th), math.sin(th)
    out = []
    for x, y, z in FEELER_PTS_LOCAL:
        x *= s
        xr, yr = x * c - y * sn, x * sn + y * c
        out.append((HEAD_C[0] + s * FEELER_ROOT_LOCAL[0] + xr, HEAD_C[1] + FEELER_ROOT_LOCAL[1] + yr,
                    HEAD_C[2] + FEELER_ROOT_LOCAL[2] + z))
    return out


# --------------------------------------------------------------------------
# Body profile


def body_radius(t):
    wb, wt = BODY["wb"], BODY["wt"]
    return (wb + (wt - wb) * G.smoothstep(t)) * math.sin(math.pi * min(1.0, max(0.0, t))) ** 0.5


def body_height(t):
    return BODY["y0"] + (BODY["y1"] - BODY["y0"]) * t


def body_t(y):
    return (y - BODY["y0"]) / (BODY["y1"] - BODY["y0"])


# --------------------------------------------------------------------------
# Parts


def build_parts():
    """Every part of every pattern: one material for the body (its texture
    per pattern), one for the face (the atlas), one for the wings. Every
    part has UVs (common.uv)."""
    Ps = []
    head = F.HeadSurface(HEAD_C, HEAD_R)

    # a quad sphere: no poles, so no shading crease where the feelers rise
    p = G.Part("head", bone="head", group="always")
    v, f = quad_sphere(HEAD_C, HEAD_R, n=12)
    p.add(v, f, "body", face_uvs=U.spherical(v, f, ATLAS.box("head"), HEAD_C))
    Ps.append(p)

    p = G.Part("body", group="always")
    v, f = G.lathe(body_radius, body_height, depth=BODY["depth"], nu=28, nv=18)
    p.add(v, f, "body", face_uvs=U.cylindrical(v, f, ATLAS.box("body"), v_range=(BODY["y0"], BODY["y1"]),
                                                depth=BODY["depth"]))
    Ps.append(p)

    # the knob on the back the wings hinge on
    p = G.Part("wing-root", bone="chest", group="always")
    v, f = G.ellipsoid(*WING_ROOT, nu=16, nv=10)
    p.add(v, f, "body", face_uvs=U.point(f, ATLAS.cell("root")))
    Ps.append(p)

    face = F.build_face(head, FACE, dict(dark="face-dark", light="face-light", tongue="tongue", mouth="face-dark",
                                         lid="lid"), mouth_fn=mouth_shapes)
    add_lashes(face, head, FACE)
    at = P.face_atlas_layout()
    # the face's parts on their atlas cells; the mood lids (face.lid_shapes) in
    # the body texture, each corner on the head's own colour under it,
    # gradient and all (R2-02)
    on_head = U.OnHead(ATLAS.box("head"), HEAD_C)
    U.by_material(face, {"face-dark": at.cell("dark"), "face-light": at.cell("light"), "tongue": at.cell("tongue"),
                         "lid.L": on_head, "lid.R": on_head}, "face")
    face.info["group"] = "always"
    Ps.append(face)

    for s, side in ((1, "L"), (-1, "R")):
        p = G.Part(f"arm.{side}", group="always")
        # the root sits a little low inside the body, so the shoulder stays
        # under the head when it turns and tips
        path = arm_path(s)
        v, f = G.tube(path, arm_radius, ring=12, seg=12, cap_rings=3)
        p.add(v, f, "body", face_uvs=U.tube(v, f, ATLAS.box("arm"), path, ref=(0, 1, 0)))
        Ps.append(p)
        p = G.Part(f"hand.{side}", bone=f"hand.{side}", group="always")
        v, f = family.hand((s * WRIST_X, ARM_Y, 0), (s, 0, 0), (0, 0, 1), size=HAND_SIZE, nu=16, nv=10)
        p.add(v, f, "body", face_uvs=U.spherical(v, f, ATLAS.box("hand"), (s * (WRIST_X + HAND_X), ARM_Y, 0)))
        Ps.append(p)
        p = G.Part(f"leg.{side}", group="always")
        path = [(s * HIP[0], HIP[1] - 0.04, 0), (s * KNEE[0], KNEE[1], 0), (s * ANKLE[0], ANKLE[1] + 0.01, 0)]
        v, f = G.tube(path, leg_radius, ring=12, seg=8, cap_rings=3)
        p.add(v, f, "body", face_uvs=U.tube(v, f, ATLAS.box("leg"), path))
        Ps.append(p)
        p = G.Part(f"foot.{side}", bone=f"foot.{side}", group="always")
        c = (s * FOOT_C[0], FOOT_C[1], FOOT_C[2])
        v, f = G.ellipsoid(c, FOOT_R, nu=14, nv=8)
        p.add(v, f, "body", face_uvs=U.spherical(v, f, ATLAS.box("foot"), c))
        Ps.append(p)
        fp = feeler_points(s)
        p = G.Part(f"feeler.{side}", group="always")
        root_in = tuple(Vector(fp[0]) + (Vector(fp[0]) - Vector(fp[1])).normalized() * 0.06)
        path = [root_in] + fp
        v, f = G.tube(path, lambda q: 0.036 - 0.01 * q, ring=8, seg=14)
        p.add(v, f, "body", face_uvs=U.tube(v, f, ATLAS.box("feeler"), path))
        v, f = G.ellipsoid(fp[-1], (0.072, 0.072, 0.072), nu=10, nv=6)
        p.add(v, f, "body", face_uvs=U.point(f, ATLAS.cell("feeler")))
        Ps.append(p)
        # two sets of wing sheets, one trimmed to the round outlines and one to
        # the tailed; a pattern shows one set (both on the same bones). The
        # fore wings come after the hind ones in the joined mesh (drawn last).
        for variant in WG.VARIANTS:
            for which in ("fore", "hind"):
                p = G.Part(f"wing-{which}.{side}@{variant}", group=f"wings-{variant}",
                           kind_part=f"wing-{which}.{side}", order=1 if which == "fore" else 0)
                wing_part(p, which, s, variant)
                Ps.append(p)
    return Ps


def quad_sphere(c, r, n=12):
    """An ellipsoid made from a subdivided cube (equal-angle spacing): quads
    everywhere, no poles. Returns verts and faces wound outwards."""
    verts, faces, index = [], [], {}
    axes = [((1, 0, 0), (0, 0, -1), (0, 1, 0)), ((-1, 0, 0), (0, 0, 1), (0, 1, 0)),
            ((0, 1, 0), (1, 0, 0), (0, 0, -1)), ((0, -1, 0), (1, 0, 0), (0, 0, 1)),
            ((0, 0, 1), (1, 0, 0), (0, 1, 0)), ((0, 0, -1), (-1, 0, 0), (0, 1, 0))]
    for f, u, v in axes:
        F, U, V = Vector(f), Vector(u), Vector(v)
        ids = []
        for j in range(n + 1):
            row = []
            for i in range(n + 1):
                a = math.tan(math.pi / 4 * (2 * i / n - 1))
                b = math.tan(math.pi / 4 * (2 * j / n - 1))
                d = (F + U * a + V * b).normalized()
                key = (round(d.x, 6), round(d.y, 6), round(d.z, 6))
                if key not in index:
                    index[key] = len(verts)
                    verts.append((c[0] + r[0] * d.x, c[1] + r[1] * d.y, c[2] + r[2] * d.z))
                row.append(index[key])
            ids.append(row)
        for j in range(n):
            for i in range(n):
                faces.append((ids[j][i], ids[j][i + 1], ids[j + 1][i + 1], ids[j + 1][i]))
    return verts, faces


def wing_part(p, which, s, variant):
    """One wing: a thin curved sheet covering the outlines of one wing set,
    with the texture's UVs; the pattern's own outline is cut out of its alpha."""
    v2, f2 = G.filled_sheet([clamp_root(which, o) for o in WG.mesh_outlines(which, variant)],
                            spacing=0.17 if which == "fore" else 0.16)
    verts = [wing_point(which, q, s) for q in v2]
    uvs = [WG.uv(which, q, variant) for q in v2]
    # filled_sheet winds counter-clockwise in the outline's plane; keep the
    # front of the left wing to the figure's front, mirror for the right
    faces = f2 if s > 0 else [tuple(reversed(f)) for f in f2]
    p.add(verts, faces, "wing", uvs=uvs)


def clamp_root(which, outline, xmin=0.03):
    """Keep the mesh outside x = xmin in the wing's plane (kit units), so the
    left and right sheets never meet behind the back: the smoothed outline
    and its margin bulge past the hinge there. The point moves in the
    outline's own space, so its UV moves with it (that corner is hidden
    behind the wing root and cut away by every texture)."""
    w = WING[which]
    c, sn = math.cos(w["turn"]), math.sin(w["turn"])
    out, moved = [], []
    for x, y in outline:
        xe = w["scale"] * (x * c - y * sn)
        m = xe < xmin
        if m:
            d = (xmin - xe) / w["scale"]
            x, y = x + d * c, y - d * sn
        out.append((x, y))
        moved.append(m)
    # of a run of moved points keep only its two ends: the edge between them
    # is straight, and points in between would make slivers
    n = len(out)
    return [p for i, p in enumerate(out) if not (moved[i] and moved[i - 1] and moved[(i + 1) % n])]


def add_lashes(part, head, spec):
    """Two lashes at the outer top of each eye. They ride on the eye's top in
    every expression (open, closed, smiling), as strokes on the head. In sad,
    angry and relaxed, where face.lid_shapes lowers a lid of the head's colour over
    the eye, they fold away to nothing in place (their width goes to zero)
    and lie under the lid, so a blink on top of a mood still closes cleanly:
    the two moves never add up on the lashes."""
    keys = list(F.EXPRESSIONS)
    # relaxed lowers the mood lid too (R3-15), so its lashes fold away as well
    folded = ("sad", "angry", "relaxed") if getattr(spec, "lids", False) else ()
    for side in (1, -1):
        fr = head.frame(side * spec.eye_x, spec.eye_y)
        S, _ = F.eye_shapes(spec, side)
        S = {k: S.get(k, S["neutral"]) for k in ["neutral"] + keys}
        for at, length, turn in LASHES:
            shapes = {k: (lash_shape(S["neutral"] if k in folded else fn, side, at, length, turn,
                                     width=0.0 if k in folded else 1.0), None) for k, fn in S.items()}
            base, faces, kv = F.grid_patch(head, fr, shapes, spec.eye_lift + F.BLINK_LID_LIFT + 0.0005, nu=8, nv=2)
            part.add(base, faces, "face-dark", kv)


def lash_shape(eye, side, at, length, turn, width=1.0):
    u0 = side * at
    e = 0.03
    px, py = eye(u0, 1.0)
    cx, cy = eye(u0, 0.0)
    ax, ay = eye(u0 - e, 1.0)
    bx, by = eye(u0 + e, 1.0)
    tx, ty = bx - ax, by - ay
    tl = math.hypot(tx, ty) or 1.0
    nx, ny = -ty / tl, tx / tl
    if nx * (px - cx) + ny * (py - cy) < 0:
        nx, ny = -nx, -ny
    a = -side * turn
    dx, dy = nx * math.cos(a) - ny * math.sin(a), nx * math.sin(a) + ny * math.cos(a)
    th = LASH_W

    def fn(u, v):
        t = (u + 1) / 2
        # start a little inside the eye, curl outwards towards the tip
        b = -side * 0.5 * t
        ddx, ddy = dx * math.cos(b) - dy * math.sin(b), dx * math.sin(b) + dy * math.cos(b)
        x = px - dx * th + ddx * (length + th) * t
        y = py - dy * th + ddy * (length + th) * t
        w = th * 0.5 * (1 - t) ** 0.8 * v * width
        return x - ddy * w, y + ddx * w
    return fn


def _wider(fn, k):
    def g(u, v):
        x, y = fn(u, v)
        return x * k, y
    return g


def mouth_shapes(spec):
    """The family's mouth and tongue shapes, MOUTH_WIDE times wider (not
    taller): a wide chibi grin that reads at 64 px (R2-04)."""
    shapes, tongue, hide_lift = F.mouth_shapes(spec)
    shapes = {k: _wider(fn, MOUTH_WIDE) for k, fn in shapes.items()}
    out = {}
    for k, t in tongue.items():
        (cx, cy, on), d = t
        out[k] = ((cx * MOUTH_WIDE, cy, on), None if d is None else dict(d, rx=d["rx"] * MOUTH_WIDE))
    return shapes, out, hide_lift


# --------------------------------------------------------------------------
# Skinning: which bones move which part


def skin_rules():
    # the body's top, hidden inside the head, follows the head, so the head
    # turns, nods and tilts over it without new contacts (R1-24)
    body_chain = dict(points=list(SPINE[:4]) + [(0, BODY_HEAD_Y, 0), (0, BODY["y1"] + 0.1, 0)],
                      bones=["hips", "spine", "chest", "neck", "head"], blend=0.07)
    R = {"body": body_chain}
    for s, side in ((1, "L"), (-1, "R")):
        R[f"arm.{side}"] = dict(points=[(s * 0.10, ARM_Y, 0), (s * SHOULDER_X, ARM_Y, 0), (s * ELBOW_X, ARM_Y, 0),
                                        (s * WRIST_X, ARM_Y, 0)],
                                bones=[f"shoulder.{side}", f"upperArm.{side}", f"lowerArm.{side}"], blend=0.11)
        R[f"leg.{side}"] = dict(points=[(s * HIP[0], HIP[1], 0), (s * KNEE[0], KNEE[1], 0), (s * ANKLE[0], ANKLE[1], 0)],
                                bones=[f"upperLeg.{side}", f"lowerLeg.{side}"], blend=0.05,
                                parent="hips", parent_blend=0.05)
        fp = feeler_points(s)
        R[f"feeler.{side}"] = dict(points=[fp[i] for i in FEELER_JOINTS], bones=[f"feeler.{side}.{i}" for i in (1, 2, 3)],
                                   blend=0.06, parent="head", parent_blend=0.05)
        for which in ("fore", "hind"):
            for variant in WG.VARIANTS:
                R[f"wing-{which}.{side}@{variant}"] = dict(points=wing_chain(which, s),
                                                           bones=[f"wing-{which}.{side}.1", f"wing-{which}.{side}.2"],
                                                           blend=WING[which]["blend"])
    return R


# --------------------------------------------------------------------------
# Joint limits (degrees, in the rotation terms of common.rig.rotation; wing
# bones about their own lz). Each end of each axis is clear on its own, by
# the validator and by the review tool's contact test (R2-12); the ranges
# are as wide as the short plush limbs and the big head allow (R2-13).

# Looking up 38 degrees is shared: head 20, neck 2, chest 9, spine 7
# (LOOK_UP, R3-06). The upper arm rises 60 degrees above level on its own
# (at 70 it meets the head's side) and the shoulder shrugs 25 (R3-03); the
# gestures lean the spine and chest away from a raised arm (side bend 10
# each), so the hand rises beside the head's side, at about the mouth's
# height and clear of its outline. It stays below the head's middle, which
# appeal wins over (R1-04, R1-08). The upper arm swings 82 forward, so
# pointing across passes the body's middle.
LIMITS = {
    "head": {"x": (-20, 20), "z": (-40, 40), "y": (-15, 15)},
    "neck": {"x": (-4, 10), "z": (-15, 15), "y": (-5, 5)},
    "chest": {"x": (-10, 10), "z": (-12, 12), "y": (-10, 10)},
    "spine": {"x": (-8, 6), "z": (-8, 8), "y": (-10, 10)},
    "shoulder.LR": {"y": (-20, 14), "z": (-25, 12)},
    "upperArm.LR": {"y": (-60, 50), "z": (-76, 35)},
    "lowerArm.LR": {"z": (-100, 0), "y": (-25, 4)},
    "upperLeg.LR": {"x": (-40, 30)},
    "lowerLeg.LR": {"x": (0, 70)},
    "wing-fore.LR.1": {"lz": (SPREAD, FOLD)},
    "wing-hind.LR.1": {"lz": (SPREAD, FOLD)},
    "wing-fore.LR.2": {"lz": (-15, 15)},
    # folded, the hind wing's tip curls towards the fore wing inside it
    "wing-hind.LR.2": {"lz": (-15, 5)},
}
# Safe in any combination (validate.py's combined pass, over the groups
# below): the head, neck, chest and spine together; an arm with the head;
# the head with the wings folded or spread; an arm with the wings.
LIMITS_COMBINED = {
    "head": {"x": (-20, 14), "z": (-40, 40), "y": (-8, 8)},
    "neck": {"x": (-2, 10), "z": (-15, 15), "y": (-5, 5)},
    "chest": {"x": (-10, 10), "z": (-12, 12), "y": (-10, 10)},
    "spine": {"x": (-8, 6), "z": (-8, 8), "y": (-10, 10)},
    "shoulder.LR": {"y": (-6, 10), "z": (-10, 8)},
    "upperArm.LR": {"y": (-20, 36), "z": (-40, 25)},
    "lowerArm.LR": {"z": (-45, 0), "y": (-20, 0)},
    "upperLeg.LR": {"x": (-40, 6)},
    "lowerLeg.LR": {"x": (0, 64)},
    "wing-fore.LR.1": {"lz": (SPREAD, FOLD)},
    "wing-hind.LR.1": {"lz": (SPREAD, FOLD)},
}
COMBINED_GROUPS = [
    ["shoulder.LR", "upperArm.LR", "lowerArm.LR"],
    ["spine", "chest", "neck", "head"],
    ["upperLeg.LR", "lowerLeg.LR"],
    ["upperArm.LR", "head"],
    ["head", "neck", "wing-fore.LR.1", "wing-hind.LR.1"],
    ["upperArm.LR", "lowerArm.LR", "wing-fore.LR.1", "wing-hind.LR.1"],
]

# --------------------------------------------------------------------------
# Poses and clips. A pose is {bone: [(axis, degrees), ...]}; '.LR' mirrors.

# at rest the arms hang from the shoulder bone too (no shoulder shelf), held
# a little out from the plump belly like a plush toy's, the hands by the hips
DROP = 10
ARMS_REST = {"shoulder.LR": [("y", DROP)], "upperArm.LR": [("y", 35), ("z", -10)], "lowerArm.LR": [("z", -22)]}
STAND = dict(ARMS_REST)
REST_ARM_L = {"shoulder.L": [("y", DROP), ("z", 0)], "upperArm.L": [("y", 35), ("z", -10)],
              "lowerArm.L": [("y", 0), ("z", -22)], "hand.L": [("y", 0)]}


def right(pose_l):
    """Write a one-sided pose in the left side's terms and put it on the right."""
    return {k.replace(".L", ".R"): mirror_turns(v) for k, v in pose_l.items()}


def wings(open_=0.0, bend=0.0, hind_lag=0.0, hind_bend=None):
    """Wing turns: open_ in degrees from rest (- spreads, + folds), bend of
    the outer bones (+ curls the tips back)."""
    hb = bend if hind_bend is None else hind_bend
    oh = open_ + hind_lag
    return {"wing-fore.LR.1": [("lz", open_)], "wing-hind.LR.1": [("lz", oh)],
            "wing-fore.LR.2": [("lz", bend)], "wing-hind.LR.2": [("lz", hb)]}


def compose(*poses):
    out = {}
    for p in poses:
        for k, v in p.items():
            if k == "loc":
                out["loc"] = dict(out.get("loc", {}), **v)
            else:
                out[k] = out.get(k, []) + list(v)
    return out


def with_stand(*extra):
    return compose(STAND, *extra)


def expand(p):
    from common.rig import expand_pose
    return expand_pose(p)


# The arm poses (left side; the clips and stress poses mirror where needed),
# found by a search over the arm's and the body's turns that keeps clear of
# the posed head, body and wings (R3-03). The arms are short and the head
# big, so a raised hand reads only if it leaves the head's outline: the
# spine and chest lean away from the arm, the neck and head tilt further, so
# the hand rises beside the head's side, clear of it from the front and at
# three-quarter, instead of ending at the chin.
# a raised hand waving beside the head: the elbow bent, so the forearm swings
# up beside the cheek and the mitten waves just outside the head's outline
# (R3-03: unlike pointing high, which is one straight diagonal out of the
# silhouette); the forearm's own raise leaves room for the wag in its limit
WAVE_FORE = (-45, -15)     # the forearm: bent forward (z) and raised (y), turned in the order y, z (as REST_ARM_L)
ARM_WAVE = {"shoulder.L": [("y", -12)], "upperArm.L": [("y", -22), ("z", 16)],
            "lowerArm.L": [("y", WAVE_FORE[1]), ("z", WAVE_FORE[0])], "hand.L": [("y", -15)]}
WAVE_LEAN = {"spine": [("y", 8)], "chest": [("y", 9)], "neck": [("y", 4)], "head": [("y", 13), ("z", -6)]}   # right hand
WAVE_WAG = (8, 12)        # degrees each way of the forearm and the hand as it waves
# leaning away from a raised right hand tips the wings with the chest; the
# low side's wings fold up a little so their tips stay above the floor
WING_LIFT = {"wing-fore.L.1": [("lz", 20)], "wing-hind.L.1": [("lz", 30)]}
# pointing high bends towards the raised right arm: the right wings are low
WING_LIFT_R = {"wing-fore.R.1": [("lz", -20)], "wing-hind.R.1": [("lz", -30)]}
# thinking: the mitten at the cheek beside the mouth, the head tipped into it
ARM_CHEEK = {"shoulder.L": [("z", -5), ("y", -10)], "upperArm.L": [("y", -15), ("z", -8)],
             "lowerArm.L": [("z", -34), ("y", -16)], "hand.L": [("y", -16)]}
# the head tilts well into the hand and lifts a little, turned only a little
# so the face shows from the front; the clip's face looks up (R3-03)
THINK_HEAD = {"head": [("x", 2), ("y", -10), ("z", -7)], "chest": [("x", 7)]}   # for the right hand
# pointing forward, at the viewer (common.gesture.point_forward, R4-04): the
# arm straight out at shoulder height towards the camera and a little
# outward, so the pointing finger sits at the body's edge from the front
# rather than raised beside the head (which reads as the wave); the chest
# turns the shoulder forward and leans in, the head turns back by as much
# so the face stays square to the viewer, level with a small nod
ARM_POINT_FWD = {"shoulder.L": [("z", -12)], "upperArm.L": [("y", -8), ("z", -58)], "lowerArm.L": [("z", -4)]}
POINT_FORWARD_G = gesture.point_forward(ARM_POINT_FWD, turn=8, lean=6, nod=3, tilt=0)
POINT_FORWARD = gesture.pose_only(POINT_FORWARD_G)
ARM_POINT_SIDE = {"upperArm.L": [("y", 6), ("z", -6)], "lowerArm.L": [("z", -4)]}
# pointing high (common.gesture.point_high, R3-03), unlike the wave (a bent
# arm, the forearm swinging beside the cheek, a happy face, the body leaning
# away from it): the arm straight, one diagonal out and up well clear of the
# head (30 degrees above level in the chest's frame: any higher and the short
# arm ends behind the big head from the front), the pointing mitten tipped
# up; the body stretches up on its toes, arching back, leaning 8 towards the
# arm and turned 8 towards the target, and the head tips back as far as it
# goes, turned to the hand and looking up along the arm with a small "oh"
# (GESTURE_FACE; the head's own tilt and look-up stay inside what is clear
# with the wings spread or folded)
ARM_POINT_HIGH = {"shoulder.L": [("y", -10)], "upperArm.L": [("y", -20)], "lowerArm.L": [("y", 0)],
                  "hand.L": [("y", -25)]}
POINT_HIGH_TURN = 8     # degrees the spine and chest turn towards the target
TIPTOE_PITCH = 30      # degrees the feet pitch toe-down
TIPTOE_LIFT = 0.07     # kit: the hips rise so the toes stay on the floor at that pitch
TIPTOE = {"foot.LR": [("x", TIPTOE_PITCH)], "loc": {"hips": (0, TIPTOE_LIFT, 0)}}
POINT_HIGH_G = gesture.point_high(ARM_POINT_HIGH, lean=-8, spine_share=0.45, look_up=(8, 3, 18), turn_to_hand=16,
                                  head_tilt=8)
POINT_HIGH = compose(gesture.pose_only(POINT_HIGH_G), {"neck": [("y", 3)], "spine": [("x", -6)]},
                     {"spine": [("z", -0.4 * POINT_HIGH_TURN)], "chest": [("z", -0.6 * POINT_HIGH_TURN)]})  # with TIPTOE
# pointing across the body (common.gesture.point_across, R3-05): the arm
# swung forward to its limit, nearly straight at chest height, and the whole
# figure turning towards the target, a step from the hips (26; the feet stay
# put), the spine and chest 20 further and the head further still, so the
# arm points along the figure's own front and the pointing mitten leaves the
# far side of the body as the viewer sees it, instead of resting on the chest
ARM_POINT_ACROSS = {"shoulder.L": [("z", -25), ("y", -4)], "upperArm.L": [("y", -8), ("z", -76)],
                    "lowerArm.L": [("z", -4)], "hand.L": [("z", 6)]}
POINT_ACROSS_G = gesture.point_across(ARM_POINT_ACROSS, turn=20, lean=6, look=48, spine_share=0.4, hips=26)
POINT_ACROSS = gesture.pose_only(POINT_ACROSS_G)
# pointing behind: the arm back and down under the wings, the body and head turned
ARM_POINT_BEHIND = {"upperArm.L": [("y", 34), ("z", 30)], "lowerArm.L": [("z", -4)]}
BEHIND_TURN = {"chest": [("z", -12)], "spine": [("z", -8)], "head": [("z", -32)], "neck": [("z", -12)]}   # right hand
ARMS_TOGETHER = {"shoulder.LR": [("z", -10)], "upperArm.LR": [("y", 28), ("z", -78)], "lowerArm.LR": [("z", -44)]}
ARMS_STRETCH = {"shoulder.LR": [("y", -11)], "upperArm.LR": [("y", -21), ("z", 11)], "lowerArm.LR": [("z", -8), ("y", -9)],
                "hand.LR": [("y", -10)]}
LOOK_UP = {"head": [("x", -20)], "neck": [("x", -2)], "chest": [("x", -9)], "spine": [("x", -7)]}


def wave(t):
    """The right hand rises beside the head as the body leans away from it,
    waves three times (forearm and hand), and comes down."""
    up = G.smoothstep(min(1, t / 0.2)) * G.smoothstep(min(1, (1 - t) / 0.2))
    sw = math.sin((t - 0.2) / 0.6 * 3 * G.TAU) if 0.2 < t < 0.8 else 0.0
    p = blend_poses(right(REST_ARM_L), right(ARM_WAVE), up)
    p["lowerArm.R"] = p["lowerArm.R"] + mirror_turns([("y", -WAVE_WAG[0] * sw * up)])
    p["hand.R"] = p["hand.R"] + mirror_turns([("y", -WAVE_WAG[1] * sw * up)])
    p.update({k: list(v) for k, v in REST_ARM_L.items()})
    p.update({k: [(ax, d * up) for ax, d in v] for k, v in WAVE_LEAN.items()})
    p.update(expand(wings(-6 * up + 3 * math.sin(t * G.TAU * 2))))
    for k, v in WING_LIFT.items():
        p[k] = p[k] + [(ax, d * up) for ax, d in v]
    return p


def _idle_parts(t):
    """The idle's own layer: a slow breath of the wings, opening and closing
    once a loop with the outer bones trailing; the feelers sway."""
    breath = 0.5 - 0.5 * math.cos(t * G.TAU)
    return compose(wings(6 - 14 * breath, bend=3 * math.sin(t * G.TAU - 0.8)),
                   {"feeler.LR.1": [("x", 6 * math.sin(t * G.TAU * 2 + 0.4))]})


def _idle_flutter(u):
    """The idle's accent (R2-14): once a loop, a little flutter of three
    quick small beats (5 a second), the tips trailing, the feelers lifting."""
    b = A.shiver(u, 3, 6)
    return compose(wings(-abs(b), bend=0.6 * b), {"feeler.LR.1": [("x", -5 * A.pulse(u))]})


# the shared idle (R1-19): the chest breathes, the weight shifts from foot to
# foot; the wings breathe slowly and flutter once a loop
idle = A.Idle(STAND, HIP, ANKLE, cycle=120, chest=3.5, spine=2.2, shift=0.035, head=4.5, tilt=4.0,
              extra=_idle_parts, accents=[(0.62, 0.15, _idle_flutter)])


def think(t):
    """The mitten at the cheek, the head tipped into it, patting the cheek
    twice a loop (the hand tips 3 degrees and the elbow bends 3 more), the
    head swaying a little as it thinks."""
    a = math.sin(t * G.TAU)
    pat = max(0.0, math.sin(t * G.TAU * 2)) ** 2
    arm = dict(ARM_CHEEK, **{"lowerArm.L": ARM_CHEEK["lowerArm.L"] + [("z", -3 * pat)],
                             "hand.L": ARM_CHEEK["hand.L"] + [("y", -3 * pat)]})
    p = expand(STAND)
    p.update(right(arm))
    p.update({"chest": [("x", 7), ("y", -2)], "spine": [("x", 2)],
              "head": [("x", 2 + 1.2 * a), ("y", -10), ("z", -7)],
              "feeler.L.1": [("x", 6 * a)], "feeler.R.1": [("x", -4 * a)]})
    p.update(wings(4 + 6 * math.sin(t * G.TAU + 0.5), bend=3 * a))
    return p


def listen(t):
    return with_stand({"chest": [("x", 7)], "spine": [("x", 3)], "head": [("y", 7), ("x", 5)],
                       "feeler.LR.1": [("x", 18)]}, wings(-8, bend=-4))


def asleep(t):
    a = math.sin(t * G.TAU)
    return with_stand({"chest": [("x", 5 + 1.2 * a)], "head": [("x", 9 + 1.2 * a), ("y", 7)], "neck": [("x", 3)],
                       "upperArm.LR": [("y", 4)],
                       "feeler.LR.1": [("x", 22)]},
                      wings(FOLD - 2 + 1.5 * a, bend=2))


def nod(t):
    e = math.sin(t * G.TAU * 2) * math.sin(math.pi * t)
    return with_stand({"head": [("x", 14 * max(0, e) - 4 * max(0, -e))], "neck": [("x", 4 * e)],
                       "feeler.LR.1": [("x", -10 * e)]})


def shake(t):
    e = math.sin(t * G.TAU * 2) * math.sin(math.pi * t)
    return with_stand({"head": [("z", 26 * e)], "neck": [("z", 8 * e)],
                       "feeler.LR.1": [("z", -10 * e)]})


# the foot's underside, (forward, up) from the ankle at rest, for the walk
SOLE = [(FOOT_C[2] - ANKLE[2] + FOOT_R[2] * math.sin(a), FOOT_C[1] - ANKLE[1] - FOOT_R[1] * math.cos(a))
        for a in [math.radians(x) for x in range(-90, 91, 10)]]


def _walk_parts(t, state):
    """The walk's own layer (R2-08): light, floaty steps. Each push-off
    opens the wings 8 degrees from 10 behind rest, the outer bones
    trailing, so they seem to carry the step; swept back, they show their
    faces from the side and never turn edge-on. The feelers bob."""
    lift = WALK.push_off(t - 0.03, width=0.09)
    return compose(wings(10 - 8 * lift, bend=-4 * lift + 2 * math.sin(4 * math.pi * t - 1.6)),
                   {"feeler.LR.1": [("x", 8 * math.sin(4 * math.pi * t + 0.5))]})


# light, floaty tiptoe steps (R1-18, R2-08): a quick cycle, a high lift and a
# soft bob, upright (a lean of 2), the toe pointing down through the swing,
# the head nodding a little after each step, the arms lifting out like
# little wings, and the wings opening on each push-off
WALK = A.Walk(HIP, KNEE, ANKLE, SOLE, stride=0.50, cycle=16, duty=0.5, lift=0.13, bob=0.07, sway=4, twist=3,
              arm=12, arms={"shoulder.L": [("y", DROP)], "upperArm.L": [("y", 35), ("z", -10)],
                            "lowerArm.L": [("z", -24)]}, toe=24, lean=2, bounce=0.015, head_bob=2.5,
              arm_style="flap", arm_out=8, extra=_walk_parts)
walk = WALK


def fly(t):
    """Hovering: two slow, full beats in two seconds, the body rising on
    each downstroke (the wings opening) and sinking as they clap together."""
    ph = t * G.TAU
    b = math.cos(ph * 2)                       # 1: folded up, -1: spread
    o = SPREAD + (FOLD - 8 - SPREAD) * (0.5 + 0.5 * b)
    bend = 12 * math.sin(ph * 2)               # the tips trail the beat
    return compose({
        "loc": {"hips": (0, 0.32 + 0.06 * math.sin(ph * 2 - 0.9), 0)},
        "hips": [("x", 4 + 2 * math.sin(ph * 2))],
        "upperLeg.LR": [("x", -14 - 4 * math.sin(ph * 2 + 0.6))],
        "lowerLeg.LR": [("x", 30 + 6 * math.sin(ph * 2 + 1.0))],
        "foot.LR": [("x", 26)],
        "shoulder.LR": [("y", DROP)],
        "upperArm.LR": [("y", 26 + 5 * math.sin(ph * 2)), ("z", -20)],
        "lowerArm.LR": [("z", -30)],
        "head": [("x", -3 - 2 * math.sin(ph * 2 + 0.4))],
        "feeler.LR.1": [("x", -10 - 7 * math.sin(ph * 2))],
    }, wings(o, bend=bend, hind_lag=4 * math.sin(ph * 2 - 0.5)))


def wind_down(t):
    """A yawn and a stretch: the arms rise up and out, the chest opens, the
    wings spread wide; then everything settles and the wings droop."""
    up = G.smoothstep(min(1, t / 0.35)) * G.smoothstep(min(1, (1 - t) / 0.4))
    settle = G.smoothstep((t - 0.6) / 0.4)
    # the head tips back furthest while the yawn holds (anim.SHARED_FACE:
    # about 0.15 to 0.55 of the clip)
    peak = G.smoothstep(min(1, max(0, (t - 0.12) / 0.16))) * (1 - G.smoothstep(min(1, max(0, (t - 0.46) / 0.14))))
    rest = {k.replace(".L", ".LR"): v for k, v in REST_ARM_L.items()}
    p = blend_poses(rest, ARMS_STRETCH, up)
    return compose(p, {"chest": [("x", -3 * up + 4 * settle)], "spine": [("x", -2 * up)],
                       "neck": [("x", -2 * peak)],
                       "head": [("x", -9 * up - 7 * peak + 6 * settle), ("y", 3 * up)],
                       "feeler.LR.1": [("x", -14 * up + 16 * settle)]},
                   wings(0.6 * SPREAD * up + 10 * settle, bend=-8 * up + 6 * settle))


def spread_wings(t):
    e = G.smoothstep(min(1, t / 0.6))
    return with_stand(wings(SPREAD * e, bend=-6 * e))


def fold_wings(t):
    e = G.smoothstep(min(1, t / 0.6))
    return with_stand(wings(FOLD * e, bend=2 * e))


def flutter(t):
    b = math.sin(t * G.TAU * 4)
    return with_stand(wings(-14 * b - 4, bend=6 * math.sin(t * G.TAU * 4 - 0.9)))


# name: (function of t in [0, 1), frames at 30 a second, loops)
CLIPS = {
    "stand": (lambda t: with_stand(), 1, False),
    "idle": (idle, idle.cycle, True),
    "listen": (listen, 1, False),
    "think": (think, 90, True),
    "asleep": (asleep, 120, True),
    "fly": (fly, 60, True),
    "walk": (walk, WALK.cycle, True),
    "wave": (wave, 66, False),
    "wind-down": (wind_down, 90, False),
    "nod": (nod, 36, False),
    "shake": (shake, 42, False),
    "spread-wings": (spread_wings, 30, False),
    "fold-wings": (fold_wings, 30, False),
    "flutter": (flutter, 24, True),
}


# The faces of the shared clips come from common.anim.SHARED_FACE (wave
# smiles, nod, listen, think looks up and aside, asleep closes the eyes,
# wind-down yawns); the butterfly adds its own.
CLIP_FACE = {
    "fly": lambda t: {"smile": 0.6},
    "spread-wings": lambda t: {"smile": 0.5 * G.smoothstep(min(1, t / 0.6))},
}
# the fly clip leaves the floor on purpose
FLOOR_FREE = ["fly"]


def _one(arm_l, *extra, side="R"):
    """The standing pose with one arm (the right by default) in arm_l,
    written in the left side's terms, and the other at rest."""
    p = expand(STAND)
    p.update(right(arm_l) if side == "R" else {k: list(v) for k, v in arm_l.items()})
    return compose(p, *extra)


def _layer(layer, *extra):
    """The standing pose with a one-sided gesture layer (common.gesture) over it."""
    p = expand(STAND)
    p.update({k: list(v) for k, v in layer.items()})
    return compose(p, *extra)


# Stress poses for the clipping check: the gestures and the joint limits at their ends.
STRESS = {
    "arms-down": compose(STAND, {"upperArm.LR": [("y", 8)]}),
    "wave": _one(ARM_WAVE, WAVE_LEAN, WING_LIFT),
    "wave-in": _one({**ARM_WAVE, "lowerArm.L": [("y", WAVE_FORE[1] - WAVE_WAG[0]), ("z", WAVE_FORE[0])],
                     "hand.L": [("y", -15 - WAVE_WAG[1])]}, WAVE_LEAN, WING_LIFT),
    "wave-out": _one({**ARM_WAVE, "lowerArm.L": [("y", WAVE_FORE[1] + WAVE_WAG[0]), ("z", WAVE_FORE[0])],
                      "hand.L": [("y", -15 + WAVE_WAG[1])]}, WAVE_LEAN, WING_LIFT),
    "think": _one(ARM_CHEEK, THINK_HEAD),
    "think-pat": think(0.125),
    "think-pat-up": think(0.375),
    "think-left": _one(ARM_CHEEK, {"head": [("x", 2), ("y", 10), ("z", 7)], "chest": [("x", 7)]}, side="L"),
    "point-forward": _layer(POINT_FORWARD),
    "point-side": compose({k.replace(".L", ".LR"): v for k, v in ARM_POINT_SIDE.items()}),
    "point-high": _layer(POINT_HIGH, TIPTOE, WING_LIFT_R),
    "point-high-spread": _layer(POINT_HIGH, TIPTOE, wings(SPREAD)),
    "point-high-folded": _layer(POINT_HIGH, TIPTOE, wings(FOLD)),
    "point-across": _layer(POINT_ACROSS),
    "point-behind": _one(ARM_POINT_BEHIND, BEHIND_TURN),
    "point-behind-spread": _one(ARM_POINT_BEHIND, BEHIND_TURN, wings(SPREAD)),
    "arm-back-limit": {"upperArm.LR": [("y", 25), ("z", 35)], "lowerArm.LR": [("z", -4)]},
    "arm-back-folded": compose({"upperArm.LR": [("y", 25), ("z", 35)], "lowerArm.LR": [("z", -4)]}, wings(FOLD)),
    "elbow-limit": {"upperArm.LR": [("y", 16), ("z", -42)], "lowerArm.LR": [("z", -100)]},
    "hands-together": compose(ARMS_TOGETHER),
    "stretch": compose(ARMS_STRETCH, {"chest": [("x", -3)], "head": [("x", -9)]}),
    "crouch": compose(STAND, {"upperLeg.LR": [("x", -40)], "lowerLeg.LR": [("x", 70)], "foot.LR": [("x", -32)],
                              "chest": [("x", 10)], "loc": {"hips": (0, -0.075, 0.05)}}),
    "head-left": compose(STAND, {"head": [("z", 40)], "neck": [("z", 15)], "chest": [("z", 12)]}),
    "head-right": compose(STAND, {"head": [("z", -40)], "neck": [("z", -15)]}),
    "head-tilt": compose(STAND, {"head": [("y", 15)], "neck": [("y", 5)]}),
    "head-down": compose(STAND, {"head": [("x", 20)], "neck": [("x", 10)], "chest": [("x", 10)]}),
    "look-up": compose(STAND, LOOK_UP),
    "look-up-turn": compose(STAND, LOOK_UP, {"head": [("z", -40)], "neck": [("z", -15)]}),
    "look-up-turn-tilt": compose(STAND, LOOK_UP, {"head": [("z", 40), ("y", 12)], "neck": [("z", 15), ("y", 4)]}),
    "look-up-folded": compose(STAND, LOOK_UP, {"head": [("z", 30)], "neck": [("z", 10)]}, wings(FOLD)),
    "look-up-spread": compose(STAND, LOOK_UP, {"head": [("z", -30)]}, wings(SPREAD)),
    "head-turn-tilt": compose(STAND, {"head": [("z", 40), ("y", 15), ("x", 6)], "neck": [("z", 15), ("y", 5)]}),
    "wings-spread": compose(STAND, wings(SPREAD)),
    "wings-half": compose(STAND, wings(FOLD * 0.5)),
    "wings-folded": compose(STAND, wings(FOLD)),
    "wings-spread-bent": compose(STAND, wings(SPREAD, bend=-15)),
    "wings-spread-curl": compose(STAND, wings(SPREAD, bend=15)),
    "wings-folded-bent": compose(STAND, wings(FOLD, bend=15)),
    "wings-folded-curl": compose(STAND, wings(FOLD, bend=-15)),
}

# Parts that are meant to touch: (part A, part B, zone). zone None: anywhere;
# (bone, radius in kit units): only near that bone's head as posed.
ALLOW = [
    ("head", "body", ("neck", 0.62)), ("head", "face*", None),
    # the plush arm's root lies inside the upper body and comes out of its side
    ("arm.?", "body", [("shoulder.?", 0.5), ("upperArm.?", 0.4)]),
    ("hand.?", "arm.?", ("hand.?", 0.22)),
    # a hand may rest on the belly or the chin, and the hands on each other, but not sink in
    ("hand.?", "body", ("hand.?", 0.0)), ("hand.?", "head", ("hand.?", 0.0)), ("hand.?", "face", ("hand.?", 0.0)),
    ("hand.L", "hand.R", ("hand.L", 0.0)),
    ("leg.?", "body", ("upperLeg.?", 0.26)), ("foot.?", "leg.?", ("foot.?", 0.28)),
    ("feeler.?", "head", ("feeler.?.1", 0.14)),
    ("wing-root", "body", None), ("wing-root", "head", ("neck", 0.6)),
    ("wing-*", "wing-root", ("wing-*", 0.35)), ("wing-*", "body", ("wing-*", 0.3)),
    ("wing-fore.?@*", "wing-hind.?@*", ("wing-fore.?.1", 0.3)),
]


def apply_option_shapes(obj, shapes):
    pass


# --------------------------------------------------------------------------
# The figure's own review sheet: the wings from behind, large

WINGS_BACK = ["monarch", "morpho", "peacock"]


def wings_back_sheet(ctx):
    from common import pipeline, rig
    import bpy
    fig = sys.modules[__name__]
    arm = ctx["arm"]
    frame = dict(target=(0, 0, 0.64), dist=5.4, el=10, lens=60)
    paths = []
    for pid in WINGS_BACK:
        pipeline.apply_option(fig, pid)
        rig.apply_pose(arm, compose(STAND, wings(-10)))
        name = next(k["name"] for k in KINDS if k["id"] == pid)
        paths.append(ctx["tile"]("wb-" + pid, f"{name}, from behind", frame=frame, az=180, w=620, h=560))
    bpy.context.view_layer.update()
    import os as _os
    return [ctx["montage"](paths, 3, _os.path.join(ctx["rd"], "wings-back.png"))]


# the gestures the arm and head range is for: front and three-quarter with the
# wings at rest, and three-quarter with them spread and folded
GESTURES = ["arms-down", "wave-out", "think", "point-high", "point-across", "point-behind", "point-forward",
            "hands-together", "look-up", "look-up-turn-tilt"]


def _no_wings(pose):
    return {k: v for k, v in pose.items() if not k.startswith("wing-")}


# the face each gesture shows on the sheet: the gaze and the pointing mitten
# (family.HAND_POINT) that common.gesture suggests
GESTURE_FACE = {"point-forward": gesture.face_of(POINT_FORWARD_G), "point-across": gesture.face_of(POINT_ACROSS_G),
                "point-high": dict(gesture.face_of(POINT_HIGH_G), lookRight=0.4, oh=0.8),
                "wave-out": {"happy": 1.0},
                "point-behind": {family.HAND_POINT["R"]: 1.0, "lookRight": 0.8},
                "think": {"lookUp": 0.6, "lookRight": 0.25}}


def gestures_sheet(ctx):
    from common import pipeline, rig
    from common import render as RN
    pipeline.apply_option(sys.modules[__name__], KINDS[0]["id"])
    paths = []
    for n in GESTURES:
        base = _no_wings(STRESS[n])
        for label, pose, az in (("front", base, 0), ("3/4", base, -35), ("3/4, wings spread", compose(base, wings(SPREAD)), -35),
                                ("3/4, wings folded", compose(base, wings(FOLD)), -35)):
            rig.apply_pose(ctx["arm"], pose)
            RN.set_face(GESTURE_FACE.get(n, {}))
            paths.append(ctx["tile"](f"gesture-{n}-{label}", f"{n}, {label}", az=az, w=300, h=340))
    RN.set_face({})
    return [ctx["montage"](paths, 8, os.path.join(ctx["rd"], "gestures.png"))]


def walk_sheet(ctx):
    """The walk from the side over a floor line, eight frames (R1-18)."""
    import bpy
    from common import anim as AN
    from common import materials as MAT
    from common import pipeline, rig
    pipeline.apply_option(sys.modules[__name__], KINDS[0]["id"])
    me = bpy.data.meshes.new("floor-line")
    me.from_pydata([(-0.0015, -1.6, 0), (0.0015, -1.6, 0), (0.0015, 1.6, 0), (-0.0015, 1.6, 0),
                    (-0.0015, -1.6, -0.004), (0.0015, -1.6, -0.004), (0.0015, 1.6, -0.004), (-0.0015, 1.6, -0.004)],
                   [], [(0, 1, 2, 3), (4, 5, 1, 0), (7, 6, 5, 4), (3, 2, 6, 7), (1, 5, 6, 2), (4, 0, 3, 7)])
    me.materials.append(MAT.make("_floor", "#C0392B"))
    line = bpy.data.objects.new("floor-line", me)
    bpy.data.collections["review"].objects.link(line)
    line.scale = (80, 1, 1)
    act = bpy.data.actions["walk"]
    paths = []
    for i in range(8):
        f = 1 + round(i * WALK.cycle / 8)
        rig.apply_pose(ctx["arm"], {})
        AN.play(ctx["arm"], act, f)
        fr = dict(ctx["full"], el=0)
        paths.append(ctx["tile"](f"walkside-{i}", f"walk f{f}", frame=fr, az=-90, el=0, w=260, h=320))
    bpy.data.objects.remove(line, do_unlink=True)
    return [ctx["montage"](paths, 8, os.path.join(ctx["rd"], "walk-side.png"))]


REVIEW_SHEETS = {"wings-back": wings_back_sheet, "gestures": gestures_sheet, "walk-side": walk_sheet}


if __name__ == "__main__":
    from common import pipeline
    pipeline.main(sys.modules[__name__])
