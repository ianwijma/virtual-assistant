"""The butterfly: a round chibi with a big head, a soft pear body, slender
curled feelers, a soft collar and four big patterned wings. Ten wing patterns after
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
from common.rig import Bone, blend_poses, chain, mirror_turns, mirrored  # noqa: E402

import wings as WG  # noqa: E402

ID = "butterfly"
NAME = "Butterfly"

# --------------------------------------------------------------------------
# Proportions, in kit units (head radius about 1, floor at y = 0)

# The head is about 53 % of the standing height (floor to the top of the
# head): still a big chibi head, but small enough that a straight arm passes
# beside it and a hand reaches above its middle (see LIMITS and GESTURES).
HEAD_C = (0.0, 2.24, 0.0)
HEAD_R = (0.86, 0.80, 0.82)
# a soft pear: bottom and top width, bottom and top height, depth (front to back)
BODY = dict(wb=0.47, wt=0.35, y0=0.42, y1=1.54, depth=0.86)

# Shoulders set high and just outside the chest, arms long enough for a hand
# to reach above the head's middle; the family's limbs (family.arm_radius,
# 0.13 to 0.11 kit) and mitten hands (family.hand, a tenth larger for the
# larger head).
ARM_Y = 1.24
SHOULDER_X, ELBOW_X, WRIST_X = 0.52, 0.95, 1.37
HAND_SIZE = 1.1
HAND_X = 0.15                          # the mitten's centre beyond the wrist
HIP = (0.17, 0.60, 0.0)
KNEE = (0.17, 0.35, 0.0)
ANKLE = (0.17, 0.12, 0.0)
LEG_R = 0.115
FOOT_C, FOOT_R = (0.17, 0.085, 0.06), (0.135, 0.085, 0.19)

FEELER_ROOT_LOCAL = (0.23, 0.70, 0.16)
FEELER_PTS_LOCAL = [(0, 0, 0), (.035, .30, .045), (.125, .59, .07), (.27, .77, .07), (.41, .77, .06), (.45, .66, .05)]
FEELER_JOINTS = (0, 2, 4, 5)          # which points the three bones run between

# the family face (face.FAMILY), its eyes and mouth a little larger for the
# larger head; the blush is painted into the body texture
FACE = F.FaceSpec.family(eye_s=1.06, mouth_s=0.92, gaze=(0.078, 0.057))
FACE.blush_mesh = False
# lashes at the outer top of each eye: (place along the lid 0..1 outwards, length, turn outwards)
LASHES = [(0.62, 0.06, 0.25), (0.86, 0.076, 0.55)]

# The wings. Each lies in its own plane through its hinge on the back of the
# chest: tilted about the figure's x (fore: top back, 25 degrees, so it clears
# the head without reading as a fin from the side; hind: bottom back, so it
# clears the body and the arms), and swept back
# about the plane's own up axis. That axis is the wing's fold hinge and the
# local z of both its bones, so a turn about lz opens (-) or folds (+) it, and
# both sides fold flat and parallel at +FOLD. The fore wing hangs nearer the
# middle and further back than the hind wing, so when folded it lies inside,
# as a resting butterfly's does. Outline points are the concept's (wings.py),
# turned by `turn` in the plane and scaled.
# The span is kept at 2.6 to 2.8 widths of the first, larger head (5.1 kit
# tailed, 5.4 round), so against the smaller head the wings are bigger than
# before: about three head widths.
SWEEP = 18.0          # degrees: how far back the wings sweep at rest
SPREAD = -23.0        # turn from rest for fully spread (5 degrees in front of flat)
FOLD = 70.0           # turn from rest for fully folded (88 degrees back: upright, together)
RAISE = 3.0           # and the turn up in the wing's own plane when fully folded
WING = {
    "fore": dict(hinge=(0.07, 1.20, -0.62), tilt=-25.0, turn=0.24, scale=1.64, joint=1.45, blend=0.45, cup=0.03),
    "hind": dict(hinge=(0.15, 1.12, -0.53), tilt=15.0, turn=0.47, scale=1.30, joint=0.88, blend=0.32, cup=0.03),
}
# the slim knob the wings hinge on: body-coloured, its front half sunk in the back
WING_ROOT = ((0.0, 1.16, -0.41), (0.10, 0.10, 0.19))

# --------------------------------------------------------------------------
# Wing patterns (the manifest's option is written from these)

DARK, LIGHT, PINK = "#1C2030", "#FFFFFF", "#FF7D92"


def mix(a, b, t):
    a, b = int(a.lstrip("#"), 16), int(b.lstrip("#"), 16)
    ch = [round(((a >> s) & 255) + (((b >> s) & 255) - ((a >> s) & 255)) * t) for s in (16, 8, 0)]
    return "#%02X%02X%02X" % tuple(ch)


def pattern(id_, name, body, foot, feeler, note):
    """A wing pattern: its wing texture (wings.py), the wing set it shows,
    and the colours painted into its body texture: body (with a darker
    underside), collar, feet and feelers."""
    paint_ = {"body": body, "foot": foot, "feeler": feeler, "collar": mix(body, "#FFFFFF", 0.5)}
    # the outline is a hard cut-out (glTF alphaMode MASK, rendering.md); only the
    # glasswing's panes need real see-through (BLEND, sorted)
    cutout = {} if id_ == "glasswing" else {"wing": 0.5}
    return dict(id=id_, name=name, note=note, show=["wings-" + WG.pattern_variant(id_)], colours={}, paint=paint_,
                wing_alpha=1.0, shapes={}, cutout=cutout)


# Bodies are clear warm or saturated colours, never near white, so they hold
# their own beside strong wings; each is painted a shade darker underneath.
KINDS = [
    pattern("own", "Own colours", "#FF9A66", WG.OWN_A, "#1E3A44",
            "The pattern in the assistant's two colours: a coral rose near the body, running out through a pale "
            "dawn band to a deep teal edge with cream dots and one soft spot a wing."),
    pattern("monarch", "Monarch", "#FF9C45", "#E8690F", "#1C1820",
            "Orange with heavy black veins, a black rim with two rows of white dots, and a black tip."),
    pattern("morpho", "Blue Morpho", "#78A8F8", "#2F7BEF", "#0E1626",
            "Large round wings of bright electric blue with a black edge and a few white spots."),
    pattern("swallowtail", "Swallowtail", "#FFCB3E", "#F2A91C", "#1C1820",
            "Yellow and black with long tails, a blue band and a red spot by each tail."),
    pattern("peacock", "Peacock", "#F27C66", "#C8382E", "#3B2420",
            "Rust red with four big eye spots of yellow, blue and black."),
    pattern("glasswing", "Glasswing", "#D6A486", "#3A2420", "#1E1414",
            "Clear glass panes in a dark brown frame with fine veins and a ring of white dots."),
    pattern("emerald", "Emerald swallowtail", "#5ACC9F", "#1FB07E", "#10181A",
            "Velvet black dusted green, with a glowing green band, blue on the lower wings and tails."),
    pattern("emperor", "Purple Emperor", "#E296A6", "#6B3FB8", "#231A2A",
            "Dark purple with a white band across both wings and an orange-ringed eye."),
    pattern("sunset", "Sunset", "#FF9A66", "#FF5E2E", "#15121C",
            "Black with shimmering green bands and rainbow lower wings with white-tipped tails "
            "(after the sunset moth)."),
    pattern("orangetip", "Orange-tip", "#FFC27E", "#FF8A2A", "#5A5F6A",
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
RENDER_HEAD = dict(target=(0, -0.05, 0.69), dist=1.85, el=4, lens=70)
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


def underside(c):
    """The body's colour underneath: a shade darker and a little warmer."""
    return P.mix(P.darker(c, 0.8), "#B4452E", 0.14)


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
        base, under = c["body"], underside(c["body"])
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
        cv.over("body", under, 0.9 * T.smoothstep(0.75, 0.05, v))
        cv.fill("collar", c["collar"])
        cv.fill("arm", base)
        cv.fill("hand", base)
        cv.fill("leg", base)
        _, v = cv.grid("leg")
        cv.over("leg", under, 0.6 * v)          # v runs from the hip to the ankle
        cv.fill("foot", c["foot"])
        cv.fill("feeler", c["feeler"])
        cv.fill("root", under)
        body_png = cv.finish(os.path.join(texdir, f"body-{k['id']}.png"))
        k["textures"] = {"body": body_png, "face": face_png, "wing": wings_png[k["id"]]}


# --------------------------------------------------------------------------
# Skeleton


# hips, spine, chest, neck and head joints. The head turns about a point
# 0.34 kit above its base, inside the head: looking up then swings the back
# of the head back half as far as a turn about its base, so it stays clear
# of the wings, while a nod still reads as a nod.
SPINE = [(0, 0.60, 0), (0, 0.80, 0), (0, 1.04, 0), (0, 1.34, 0), (0, 1.78, 0)]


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
        Bone("head", SPINE[4], (0, 2.90, 0), "neck"),
        Bone("shoulder.L", (0.10, ARM_Y, 0), (SHOULDER_X, ARM_Y, 0), "chest"),
        Bone("upperArm.L", (SHOULDER_X, ARM_Y, 0), (ELBOW_X, ARM_Y, 0), "shoulder.L"),
        Bone("lowerArm.L", (ELBOW_X, ARM_Y, 0), (WRIST_X, ARM_Y, 0), "upperArm.L"),
        Bone("hand.L", (WRIST_X, ARM_Y, 0), (WRIST_X + 0.18, ARM_Y, 0), "lowerArm.L"),
        Bone("upperLeg.L", HIP, KNEE, "hips"),
        Bone("lowerLeg.L", KNEE, ANKLE, "upperLeg.L"),
        Bone("foot.L", ANKLE, (hx, 0.06, 0.24), "lowerLeg.L", roll=(0, 0, 1)),
    ]
    # the feelers: one roll along the chain, local x the curl axis (R1-23)
    fp = feeler_points(1)
    b += chain("feeler", [fp[i] for i in FEELER_JOINTS], "head", (0, 0, 1), side="L")
    for which in ("fore", "hind"):
        roll = tuple(G.K(wing_frame(which) @ Vector((0, 1, 0))) - G.K((0, 0, 0)))
        c = wing_chain(which)
        b.append(Bone(f"wing-{which}.L.1", c[0], c[1], "chest", roll=roll))
        b.append(Bone(f"wing-{which}.L.2", c[1], c[2], f"wing-{which}.L.1", roll=roll))
    return mirrored(b)


def feeler_points(s):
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

    # a soft collar where the head meets the body: a ring of round puffs
    p = G.Part("collar", group="always")
    t = 0.84
    v, f = G.torus_ring((0, body_height(t) - 0.01, 0), body_radius(t) * 1.0, 0.085, nu=36, nv=8, depth=BODY["depth"],
                        bump=lambda a: 1 + 0.16 * math.cos(10 * a))
    p.add(v, f, "body", face_uvs=U.point(f, ATLAS.cell("collar")))
    Ps.append(p)

    # the knob on the back the wings hinge on
    p = G.Part("wing-root", bone="chest", group="always")
    v, f = G.ellipsoid(*WING_ROOT, nu=16, nv=10)
    p.add(v, f, "body", face_uvs=U.point(f, ATLAS.cell("root")))
    Ps.append(p)

    face = F.build_face(head, FACE, dict(dark="face-dark", light="face-light", tongue="tongue", mouth="face-dark",
                                         lid="lid"))
    add_lashes(face, head, FACE)
    at = P.face_atlas_layout()
    # the face's parts on their atlas cells; the mood lids (face.lid_shapes)
    # in the body texture, at the head's colour round each eye
    U.by_material(face, {"face-dark": at.cell("dark"), "face-light": at.cell("light"), "tongue": at.cell("tongue"),
                         "lid.L": (U.head_uv(FACE.eye_x, FACE.eye_y, ATLAS.box("head")), "body"),
                         "lid.R": (U.head_uv(-FACE.eye_x, FACE.eye_y, ATLAS.box("head")), "body")}, "face")
    face.info["group"] = "always"
    Ps.append(face)

    for s, side in ((1, "L"), (-1, "R")):
        p = G.Part(f"arm.{side}", group="always")
        path = [(s * 0.20, ARM_Y, 0), (s * ELBOW_X, ARM_Y, 0), (s * (WRIST_X + 0.02), ARM_Y, 0)]
        v, f = G.tube(path, family.arm_radius, ring=12, seg=16)
        p.add(v, f, "body", face_uvs=U.tube(v, f, ATLAS.box("arm"), path, ref=(0, 1, 0)))
        Ps.append(p)
        p = G.Part(f"hand.{side}", bone=f"hand.{side}", group="always")
        v, f = family.hand((s * WRIST_X, ARM_Y, 0), (s, 0, 0), (0, 0, 1), size=HAND_SIZE, nu=16, nv=10)
        p.add(v, f, "body", face_uvs=U.spherical(v, f, ATLAS.box("hand"), (s * (WRIST_X + HAND_X), ARM_Y, 0)))
        Ps.append(p)
        p = G.Part(f"leg.{side}", group="always")
        path = [(s * HIP[0], HIP[1] + 0.02, 0), (s * KNEE[0], KNEE[1], 0), (s * ANKLE[0], LEG_R + 0.005, 0)]
        v, f = G.tube(path, LEG_R, ring=12, seg=10)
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
        v, f = G.tube(path, lambda q: 0.03 - 0.009 * q, ring=8, seg=18)
        p.add(v, f, "body", face_uvs=U.tube(v, f, ATLAS.box("feeler"), path))
        v, f = G.ellipsoid(fp[-1], (0.062, 0.062, 0.062), nu=10, nv=6)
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
                            spacing=0.13 if which == "fore" else 0.12)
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
    every expression (open, closed, smiling), as strokes on the head. In sad
    and angry, where face.lid_shapes lowers a lid of the head's colour over
    the eye, they fold away to nothing in place (their width goes to zero)
    and lie under the lid, so a blink on top of a mood still closes cleanly:
    the two moves never add up on the lashes."""
    keys = list(F.EXPRESSIONS)
    folded = ("sad", "angry") if getattr(spec, "lids", False) else ()
    for side in (1, -1):
        fr = head.frame(side * spec.eye_x, spec.eye_y)
        S, _ = F.eye_shapes(spec, side)
        S = {k: S.get(k, S["neutral"]) for k in ["neutral"] + keys}
        for at, length, turn in LASHES:
            shapes = {k: (lash_shape(S["neutral"] if k in folded else fn, side, at, length, turn,
                                     width=0.0 if k in folded else 1.0), None) for k, fn in S.items()}
            base, faces, kv = F.grid_patch(head, fr, shapes, spec.eye_lift + 0.0015, nu=8, nv=2)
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
    th = 0.02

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


# --------------------------------------------------------------------------
# Skinning: which bones move which part


def skin_rules():
    body_chain = dict(points=list(SPINE), bones=["hips", "spine", "chest", "neck"], blend=0.07)
    R = {"body": body_chain, "collar": body_chain}
    for s, side in ((1, "L"), (-1, "R")):
        R[f"arm.{side}"] = dict(points=[(s * 0.10, ARM_Y, 0), (s * SHOULDER_X, ARM_Y, 0), (s * ELBOW_X, ARM_Y, 0),
                                        (s * WRIST_X, ARM_Y, 0)],
                                bones=[f"shoulder.{side}", f"upperArm.{side}", f"lowerArm.{side}"], blend=0.07)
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
# bones about their own lz). Found with the validator and checked by eye.

# Looking up 26 degrees is shared: head 12, neck 4, chest 6, spine 4 (LOOK_UP).
# An arm raised to its limit (upperArm y -64, plus the shoulder's -6: 70
# degrees above level) passes beside the head only with the head tilted 14
# away from it (POINT_HIGH_HEAD); straight up without the tilt it reaches 60.
LIMITS = {
    "head": {"x": (-12, 20), "z": (-40, 40), "y": (-15, 15)},
    "neck": {"x": (-4, 10), "z": (-15, 15), "y": (-5, 5)},
    "chest": {"x": (-6, 10), "z": (-12, 12), "y": (-4, 4)},
    "spine": {"x": (-4, 6), "z": (-8, 8)},
    "upperArm.LR": {"y": (-64, 70), "z": (-110, 40)},
    "shoulder.LR": {"y": (-6, 0), "z": (-20, 0)},
    "lowerArm.LR": {"z": (-110, 0), "y": (-52, 4)},
    "upperLeg.LR": {"x": (-40, 30)},
    "lowerLeg.LR": {"x": (0, 75)},
    # the raise first, then the fold, as wings() turns them
    "wing-fore.LR.1": {"lx": (0, RAISE), "lz": (SPREAD, FOLD)},
    "wing-hind.LR.1": {"lx": (0, RAISE), "lz": (SPREAD, FOLD)},
    "wing-fore.LR.2": {"lz": (-15, 15)},
    "wing-hind.LR.2": {"lz": (-15, 15)},
}
# Safe in any combination (validate.py's combined pass, over the groups
# below): the head, neck, chest and spine together; an arm with the head;
# the head with the wings folded or spread; an arm with the wings.
LIMITS_COMBINED = {
    "head": {"x": (-12, 20), "z": (-40, 40), "y": (-15, 15)},
    "neck": {"x": (-4, 10), "z": (-15, 15), "y": (-5, 5)},
    "chest": {"x": (-6, 10), "z": (-12, 12), "y": (-4, 4)},
    "spine": {"x": (-4, 6), "z": (-8, 8)},
    "upperArm.LR": {"y": (-20, 66), "z": (-45, 6)},
    "shoulder.LR": {"y": (-6, 0), "z": (-15, 0)},
    "lowerArm.LR": {"z": (-62, 0), "y": (-30, 0)},
    "upperLeg.LR": {"x": (-40, 30)},
    "lowerLeg.LR": {"x": (0, 75)},
    "wing-fore.LR.1": {"lx": (0, RAISE), "lz": (SPREAD, FOLD)},
    "wing-hind.LR.1": {"lx": (0, RAISE), "lz": (SPREAD, FOLD)},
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

ARMS_REST = {"upperArm.LR": [("y", 62), ("z", -12)], "lowerArm.LR": [("z", -14)]}
STAND = dict(ARMS_REST)


def right(pose_l):
    """Write a one-sided pose in the left side's terms and put it on the right."""
    return {k.replace(".L", ".R"): mirror_turns(v) for k, v in pose_l.items()}


def wing_raise(open_):
    """How far a folding wing also turns up in its own plane (about lx), so
    that folded wings stand upright over the back, as a resting butterfly's."""
    return RAISE * G.smoothstep(open_ / FOLD)


def wings(open_=0.0, bend=0.0, hind_lag=0.0, hind_bend=None):
    """Wing turns: open_ in degrees from rest (- spreads, + folds), bend of
    the outer bones (+ curls the tips back). Folding also raises the wing in
    its plane (wing_raise); the raise is applied first, then the fold."""
    hb = bend if hind_bend is None else hind_bend
    oh = open_ + hind_lag
    return {"wing-fore.LR.1": [("lx", wing_raise(open_)), ("lz", open_)],
            "wing-hind.LR.1": [("lx", wing_raise(oh)), ("lz", oh)],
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


# The arm poses (left side; the clips and stress poses mirror where needed),
# found by a search over the arm's turns that keeps clear of the posed head,
# body and wings (kit units; the hand's centre given for the right hand).
# a raised hand waving beside the head, the forearm up: hand at eye height
ARM_WAVE = {"shoulder.L": [("y", -6)], "upperArm.L": [("y", -30), ("z", -12)],
            "lowerArm.L": [("y", -40)], "hand.L": [("y", 0)]}
WAVE_HEAD = {"head": [("y", 8), ("z", -8)], "neck": [("y", 3)], "chest": [("y", -2)]}   # for the right hand
# the hand under the chin, touching it, the head tipped a little towards it
ARM_CHIN = {"shoulder.L": [("z", -15)], "upperArm.L": [("y", -40), ("z", -45)],
            "lowerArm.L": [("z", -95), ("y", -12)], "hand.L": [("y", -15)]}
THINK_HEAD = {"head": [("x", 6), ("y", -6), ("z", -10)], "chest": [("x", 4)]}   # for the right hand
ARM_POINT_FWD = {"shoulder.L": [("z", -10)], "upperArm.L": [("y", -4), ("z", -85)], "lowerArm.L": [("z", -3)]}
ARM_POINT_SIDE = {"upperArm.L": [("y", 4), ("z", -6)], "lowerArm.L": [("z", -4)]}
# pointing high: 70 degrees above level, the head tilted away and looking up;
# the hand's centre level with the head's middle, its top above it
ARM_POINT_HIGH = {"shoulder.L": [("y", -6)], "upperArm.L": [("y", -64), ("z", -5)], "lowerArm.L": [("z", -4)]}
POINT_HIGH_HEAD = {"head": [("y", 14), ("x", -6)], "neck": [("y", 5)], "chest": [("y", 3.5)]}   # for the right hand
# pointing across the body: the hand passes the middle by about half a head
ARM_POINT_ACROSS = {"shoulder.L": [("z", -20)], "upperArm.L": [("y", -10), ("z", -110)], "lowerArm.L": [("z", -20)]}
ACROSS_HEAD = {"head": [("z", 20)], "chest": [("z", 8)]}   # for the right hand: turned to where it points
# pointing behind: the arm back and down under the wings, the body and head turned
ARM_POINT_BEHIND = {"upperArm.L": [("y", 30), ("z", 26)], "lowerArm.L": [("z", -4)]}
BEHIND_TURN = {"chest": [("z", -12)], "spine": [("z", -8)], "head": [("z", -32)], "neck": [("z", -12)]}   # right hand
ARMS_TOGETHER = {"shoulder.LR": [("z", -12)], "upperArm.LR": [("y", 20), ("z", -57)], "lowerArm.LR": [("z", -80)]}
ARMS_STRETCH = {"upperArm.LR": [("y", -45), ("z", 4)], "lowerArm.LR": [("z", -4)], "hand.LR": [("y", -10)]}
LOOK_UP = {"head": [("x", -12)], "neck": [("x", -4)], "chest": [("x", -6)], "spine": [("x", -4)]}
REST_ARM_L = {"shoulder.L": [("y", 0), ("z", 0)], "upperArm.L": [("y", 62), ("z", -12)],
              "lowerArm.L": [("y", 0), ("z", -14)], "hand.L": [("y", 0)]}


def wave(t):
    up = G.smoothstep(min(1, t / 0.2)) * G.smoothstep(min(1, (1 - t) / 0.2))
    sw = math.sin((t - 0.2) / 0.6 * 3 * G.TAU) if 0.2 < t < 0.8 else 0.0
    p = blend_poses(right(REST_ARM_L), right(ARM_WAVE), up)
    p["lowerArm.R"] = p["lowerArm.R"] + mirror_turns([("y", 12 * sw * up)])
    p["hand.R"] = p["hand.R"] + mirror_turns([("y", 14 * sw * up)])
    p.update({"upperArm.L": [("y", 62), ("z", -12)], "lowerArm.L": [("z", -14)],
              "head": [("y", 8 * up), ("z", -8 * up)], "neck": [("y", 3 * up)], "chest": [("y", -2 * up)]})
    p.update(wings(-6 * up + 3 * math.sin(t * G.TAU * 2)))
    return p


def _idle_parts(t):
    """The idle's own layer: the wings open slowly and close again twice a
    loop, the outer bones trailing; the feelers sway from their roots."""
    return compose(wings(8 - 22 * (0.5 - 0.5 * math.cos(t * G.TAU * 2)), bend=4 * math.sin(t * G.TAU * 2 - 0.8)),
                   {"feeler.LR.1": [("x", 6 * math.sin(t * G.TAU * 2 + 0.4))]})


# the shared idle (R1-19): the chest breathes, the weight shifts from foot to foot
idle = A.Idle(STAND, HIP, ANKLE, cycle=120, chest=3.5, spine=2.2, shift=0.035, head=4.5, tilt=4.0,
              extra=_idle_parts)


def think(t):
    """The hand under the chin, patting it twice a loop (the hand tips 3
    degrees and the elbow bends 3 more, lifting the hand onto the chin),
    the head swaying a little as it thinks."""
    a = math.sin(t * G.TAU)
    pat = max(0.0, math.sin(t * G.TAU * 2)) ** 2
    arm = dict(ARM_CHIN, **{"lowerArm.L": ARM_CHIN["lowerArm.L"] + [("z", -3 * pat)],
                            "hand.L": ARM_CHIN["hand.L"] + [("y", -3 * pat)]})
    p = with_stand(right(arm), {
        "chest": [("x", 4), ("y", -2)], "spine": [("x", 2)],
        "head": [("x", 6 + 1.2 * a), ("y", -6), ("z", -10)],
        "feeler.L.1": [("x", 6 * a)], "feeler.R.1": [("x", -4 * a)],
    }, wings(4 + 6 * math.sin(t * G.TAU + 0.5), bend=3 * a))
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
    """The walk's own layer: the wings flutter up with every step, the
    outer bones trailing; the feelers bob from their roots."""
    s2 = math.sin(4 * math.pi * t)
    return compose(wings(-2 - 7 * s2, bend=5 * math.sin(4 * math.pi * t - 0.7)),
                   {"feeler.LR.1": [("x", 8 * math.sin(4 * math.pi * t + 0.5))]})


# light, bouncy steps (R1-18): a quick cycle, a high lift and a big bob, a
# little sway, the wings fluttering with each step
WALK = A.Walk(HIP, KNEE, ANKLE, SOLE, stride=0.56, cycle=16, duty=0.5, lift=0.1, bob=0.07, sway=4, twist=4,
              arm=22, arms={"upperArm.L": [("y", 62), ("z", -12)], "lowerArm.L": [("z", -16)]}, toe=16,
              extra=_walk_parts)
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
        "upperArm.LR": [("y", 48 + 5 * math.sin(ph * 2)), ("z", -20)],
        "lowerArm.LR": [("z", -30)],
        "head": [("x", -3 - 2 * math.sin(ph * 2 + 0.4))],
        "feeler.LR.1": [("x", -10 - 7 * math.sin(ph * 2))],
    }, wings(o, bend=bend, hind_lag=4 * math.sin(ph * 2 - 0.5)))


def wind_down(t):
    """A yawn and a stretch: the arms rise up and out, the chest opens, the
    wings spread wide; then everything settles and the wings droop."""
    up = G.smoothstep(min(1, t / 0.35)) * G.smoothstep(min(1, (1 - t) / 0.4))
    settle = G.smoothstep((t - 0.6) / 0.4)
    stretch = ARMS_STRETCH
    rest = {k.replace(".L", ".LR"): v for k, v in REST_ARM_L.items()}
    p = blend_poses(rest, stretch, up)
    return compose(p, {"chest": [("x", -6 * up + 4 * settle)], "spine": [("x", -3 * up)],
                       "head": [("x", -9 * up + 6 * settle), ("y", 3 * up)],
                       "feeler.LR.1": [("x", -14 * up + 16 * settle)]},
                   wings(SPREAD * up + 10 * settle, bend=-8 * up + 6 * settle))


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

# Stress poses for the clipping check: the joint limits at their ends.
STRESS = {
    "arms-down": compose(STAND, {"upperArm.LR": [("y", 8)]}),
    "wave-in": compose(STAND, right({**ARM_WAVE, "lowerArm.L": [("y", -52)], "hand.L": [("y", 14)]}), WAVE_HEAD),
    "wave-out": compose(STAND, right({**ARM_WAVE, "lowerArm.L": [("y", -28)], "hand.L": [("y", -14)]}), WAVE_HEAD),
    "think": compose(STAND, right(ARM_CHIN), THINK_HEAD),
    "think-pat": think(0.25),
    "think-left": compose(STAND, ARM_CHIN, {"head": [("x", 6), ("y", 6), ("z", 10)], "chest": [("x", 4)]}),
    "point-forward": compose(STAND, right(ARM_POINT_FWD)),
    "point-side": compose({k.replace(".L", ".LR"): v for k, v in ARM_POINT_SIDE.items()}),
    "point-high": compose(STAND, right(ARM_POINT_HIGH), POINT_HIGH_HEAD),
    "point-high-spread": compose(STAND, right(ARM_POINT_HIGH), POINT_HIGH_HEAD, wings(SPREAD)),
    "point-high-folded": compose(STAND, right(ARM_POINT_HIGH), POINT_HIGH_HEAD, wings(FOLD)),
    "point-across": compose(STAND, right(ARM_POINT_ACROSS), ACROSS_HEAD),
    "point-behind": compose(STAND, right(ARM_POINT_BEHIND), BEHIND_TURN),
    "point-behind-spread": compose(STAND, right(ARM_POINT_BEHIND), BEHIND_TURN, wings(SPREAD)),
    "arm-back-limit": {"upperArm.LR": [("y", 25), ("z", 40)], "lowerArm.LR": [("z", -4)]},
    "arm-back-folded": compose({"upperArm.LR": [("y", 25), ("z", 40)], "lowerArm.LR": [("z", -4)]}, wings(FOLD)),
    "elbow-limit": {"upperArm.LR": [("y", 20), ("z", -60)], "lowerArm.LR": [("z", -110)]},
    "hands-together": compose(ARMS_TOGETHER),
    "stretch": compose(ARMS_STRETCH, {"chest": [("x", -6)], "head": [("x", -9)]}),
    "crouch": compose(STAND, {"upperLeg.LR": [("x", -40)], "lowerLeg.LR": [("x", 75)], "foot.LR": [("x", -35)],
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
    ("head", "body", ("neck", 0.62)), ("head", "face*", None), ("head", "collar", None), ("body", "collar", None),
    ("arm.?", "body", ("upperArm.?", 0.42)), ("arm.?", "collar", ("upperArm.?", 0.32)),
    ("hand.?", "arm.?", ("hand.?", 0.2)),
    # a hand may rest on the belly or the chin, and the hands on each other, but not sink in
    ("hand.?", "body", ("hand.?", 0.0)), ("hand.?", "head", ("hand.?", 0.0)), ("hand.?", "collar", ("hand.?", 0.0)),
    ("hand.L", "hand.R", ("hand.L", 0.0)),
    ("leg.?", "body", ("upperLeg.?", 0.22)), ("foot.?", "leg.?", ("foot.?", 0.2)),
    ("feeler.?", "head", ("feeler.?.1", 0.14)),
    ("wing-root", "body", None), ("wing-root", "collar", None), ("wing-root", "head", ("neck", 0.6)),
    ("wing-*", "wing-root", ("wing-*", 0.35)), ("wing-*", "body", ("wing-*", 0.3)), ("wing-*", "collar", ("wing-*", 0.3)),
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


def gestures_sheet(ctx):
    from common import pipeline, rig
    pipeline.apply_option(sys.modules[__name__], KINDS[0]["id"])
    paths = []
    for n in GESTURES:
        base = _no_wings(STRESS[n])
        for label, pose, az in (("front", base, 0), ("3/4", base, -35), ("3/4, wings spread", compose(base, wings(SPREAD)), -35),
                                ("3/4, wings folded", compose(base, wings(FOLD)), -35)):
            rig.apply_pose(ctx["arm"], pose)
            paths.append(ctx["tile"](f"gesture-{n}-{label}", f"{n}, {label}", az=az, w=300, h=340))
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
