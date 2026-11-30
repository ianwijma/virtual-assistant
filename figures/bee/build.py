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

from mathutils import Matrix, Vector  # noqa: E402

from common import anim as A  # noqa: E402
from common import face as F  # noqa: E402
from common import family  # noqa: E402
from common import geom as G  # noqa: E402
from common import gesture as GS  # noqa: E402
from common import paint as P  # noqa: E402
from common import uv as U  # noqa: E402
from common.rig import Bone, blend_poses, chain, expand_pose, flat_chain, mirror_turns, mirrored  # noqa: E402

ID = "bee"
NAME = "Bee"

# --------------------------------------------------------------------------
# Proportions, in kit units (floor at y = 0)

# The head is 53 % of the standing height (R1-04): round, a little smaller
# than the concept's, so a raised hand can pass beside it and reach its
# middle, and the head can look up 25 degrees with the neck and chest.
HEAD_C = (0.0, 2.06, 0.0)
HEAD_R = (0.76, 0.74, 0.77)
BODY_TOP = 1.34
# bottom width, top width, bottom y, depth (front to back), per body shape key.
# A round belly (R1-05: 10 % wider than before), tapering up to the chest.
BODY = {"base": (0.75, 0.44, 0.42, 0.86), "slim": (0.64, 0.38, 0.37, 0.86),
        "round": (0.82, 0.46, 0.45, (1.06, 0.92))}
BODY_TAPER = 0.8

# plush arms (family.plush_arm_radius) out of the upper body's side just
# under the head; the shoulder bone reaches out to the joint, so a raised
# arm clears the head, and at rest it hangs down too (SHOULDER_DROP): no
# shoulder shelf
ARM_Y = 1.15
# about 6 % shorter than round 2's (0.30 + 0.27), so the hands hang by the
# hip line, not below it (round 2 review, section 4); pointing high leans
# the chest instead of a longer arm
SHOULDER_X, ELBOW_X, WRIST_X = 0.64, 0.92, 1.17
ARM_ROOT = 0.20
# where the shoulder joint lies along the arm's tube (0 at the root inside
# the body, 1 at its end), for family.plush_arm_radius
_L1 = math.hypot(SHOULDER_X - ARM_ROOT, 0.07)
ARM_Q = _L1 / (_L1 + WRIST_X + 0.02 - SHOULDER_X)


def arm_v(x):
    """The arm texture's v (uv.tube, 0 at the root) at a point x along the arm."""
    return (_L1 + x - SHOULDER_X) / (_L1 + WRIST_X + 0.02 - SHOULDER_X)
HIP = (0.24, 0.56, 0.0)
KNEE = (0.24, 0.33, 0.0)
ANKLE = (0.24, 0.11, 0.0)
# the leg tapers about a quarter from the thigh to just above the ankle,
# then flares a little into the boot's cuff, over a rounded boot of a foot
# 1.4 times as long as it is wide, toe forward (R4-06: no stick legs on
# disc feet); the standing pose bends the knees a few degrees (STAND)
LEG_R = 0.115


def leg_radius(q):
    """The leg's radius, q = 0 at the hip (inside the body), 1 at the ankle."""
    t = G.smoothstep(min(1.0, max(0.0, (q - 0.15) / 0.7)))
    return 0.12 - 0.032 * t + 0.012 * G.smoothstep(min(1.0, max(0.0, (q - 0.82) / 0.18)))


FOOT_C, FOOT_R = (0.24, 0.0685, 0.06), (0.115, 0.09, 0.165)
FOOT_SOLE_FLAT, FOOT_TOE = 0.75, 0.12   # the sole's squash, the toe's widening (the heel narrows as much)


def boot(c, r, nu=14, nv=8):
    """The foot: an ellipsoid with a flatter sole, a rounder, wider toe and
    a narrower heel."""
    v, f = G.ellipsoid(c, r, nu=nu, nv=nv)
    out = []
    for x, y, z in v:
        dx, dy, dz = x - c[0], y - c[1], z - c[2]
        if dy < 0:
            dy *= FOOT_SOLE_FLAT
        k = 1.0 + FOOT_TOE * max(-1.0, min(1.0, dz / r[2]))
        out.append((c[0] + dx * k, c[1] + dy, c[2] + dz))
    return out, f
# the wing hinge high on the back, just under the neck (R1-05), so the wings
# frame the head
WING_HINGE = (0.10, 1.06, -0.36)
STINGER = ((0.0, 0.62, -0.42), (0.0, 0.50, -0.62))
# where the tucked-away ruff and stinger lie inside the body (body shapes
# body-ruff and body-no-stinger): the ruff a thin ring (height, radius,
# tube) below the arms' roots, clear of them however the shoulders turn, the stinger a small copy behind the middle
RUFF_HIDDEN = (0.95, 0.05, 0.015)
STINGER_HIDDEN = (0.0, 0.66, -0.22)

FEELER_DIR = (0.30, 0.82, 0.22)          # where the feeler leaves the head, from its centre
FEELER_PTS_LOCAL = [(0, 0, 0), (0.05, 0.25, 0.05), (0.16, 0.47, 0.07), (0.32, 0.56, 0.05)]

# the family face (face.FAMILY); the blush is painted into the body texture
FACE = F.FaceSpec.family()
FACE.blush_mesh = False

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
# how each wing sits at rest: tilted back about its span, swept back about
# the vertical, raised about the front axis (the fore wing up, framing the
# head); hind wings 0.012 kit behind the fore ones, so the two never cross
# (R1-27)
FORE_SET = dict(tilt=0.80, sweep=0.50, raise_=0.17, dz=0.0, back=0.0)
HIND_SET = dict(tilt=-0.32, sweep=0.56, raise_=0.04, dz=-0.05, back=0.012)
WING_RIM, WING_VEIN = 0.035, 0.024

# Stripe sets, as bands of the body's height (0 bottom, 1 top). Painted into
# the body texture; every border is a row of the body mesh and a UV seam,
# so a stripe's edge is sharp at any size (R1-16).
STRIPES = {
    "two": [(.17, .33), (.47, .62)],
    "three": [(.15, .25), (.36, .46), (.57, .67)],
    "four": [(.10, .18), (.28, .36), (.46, .54), (.64, .72)],
    "band": [(.28, .50)],
    "tail": [(0.0, .24)],
}

# --------------------------------------------------------------------------
# Kinds and accessories (the manifest's options are written from these)

DARK, LIGHT, PINK = "#1C2030", "#FFFFFF", "#FF7D92"
ACC_PINK, ACC_GOLD = "#FF7FA2", "#FFBE3A"


def kind(id_, name, body, stripe, limb, show, stripes=(), shape=None, rim=None, wing="#D4EBFF",
         wing_alpha=0.5, face=None, tail=None, note=""):
    """A kind of bee: its colours (painted into its body and wing textures),
    the stripe sets painted on it, the optional parts it shows and its body
    shape."""
    colours = {"body": body, "stripe": stripe, "tail": tail or stripe, "limb": limb, "face-patch": face,
               "wing": wing, "wing-vein": rim or P.mix(stripe, "#9FB4D0", 0.55)}
    # the ruff and the stinger are in the body mesh (R2-06), each shown or
    # tucked away by a body shape: body-ruff brings the ruff out of the
    # body, body-no-stinger tucks the stinger in
    shapes = dict(shape or {})
    if "ruff" in show:
        shapes["body-ruff"] = 1.0
    if "stinger" not in show:
        shapes["body-no-stinger"] = 1.0
    show = [s for s in show if s not in ("ruff", "stinger")]
    return dict(id=id_, name=name, note=note, show=show, stripes=list(stripes), colours=colours,
                wing_alpha=wing_alpha, shapes=shapes)


KINDS = [
    kind("own", "Own colours", "#FFCB3D", "#2B3040", "#2B3040", ["wings-clear", "stinger"], ["two"],
         note="A round bee in the assistant's two colours, two clean stripes."),
    # amber, brown-banded and darker-legged, so it does not read as the own colours (R1-12)
    kind("honey", "Honey bee", "#E59A2F", "#3A2618", "#2A1C14", ["wings-long", "stinger"], ["three"],
         shape={"body-slim": 1.0}, wing="#FFF1D6", rim="#8A6A4A",
         note="Amber and slim, with three brown stripes, dark legs and long narrow wings."),
    kind("bumble", "Bumblebee", "#FFD23F", "#24242C", "#24242C", ["ruff", "wings-short"], ["band", "tail"],
         shape={"body-round": 1.0}, tail="#F4F1EA",
         note="Round and fuzzy, one broad black band, a yellow ruff and a white tail."),
    kind("redtail", "Red-tailed bumblebee", "#2E2D38", "#F0602E", "#2E2D38", ["ruff", "wings-short"], ["tail"],
         shape={"body-round": 1.0}, rim="#8A93A8", face="#F3D8C4",
         note="A soft black bumblebee with a pale face and a bright red-orange tail."),
    kind("carpenter", "Carpenter bee", "#2A2A34", "#6E5BE8", "#2A2A34", ["wings-clear", "stinger"], [],
         shape={"body-slim": 0.43}, rim="#4B3DB8", wing="#6E5BE8", wing_alpha=0.62, face="#D6D0EE",
         note="Glossy black with a pale face, no stripes, and dark blue-violet wings."),
    kind("orchid", "Orchid bee", "#2CC98C", "#147C8C", "#147C8C", ["wings-clear", "stinger"], ["three"],
         shape={"body-slim": 0.71}, wing="#E8FFF2",
         note="Shining metallic green with fine teal bands and a long body."),
    kind("blueband", "Blue-banded bee", "#34343F", "#56C8F5", "#34343F", ["wings-clear", "stinger"], ["four"],
         shape={"body-slim": 0.57}, rim="#8A93A8", face="#D2E8F2",
         note="A dark bee with a pale face and four bright blue bands."),
]

ACCESSORIES = [
    dict(id="none", name="None", show=[]),
    dict(id="flower", name="Flower on the head", show=["acc-flower"]),
    dict(id="crown", name="Tiny crown", show=["acc-crown"]),
    dict(id="scarf", name="Scarf", show=["acc-scarf"]),
    dict(id="pollen", name="Pollen baskets", show=["acc-pollen"]),
]

# three materials (R1-16): body and face are textured and opaque, the wings
# a texture with alpha. Their colours here only show before the textures load.
FIXED_COLOURS = {"body": "#FFFFFF", "face": "#FFFFFF", "wing": "#FFFFFF"}
ALPHA = {}
DOUBLE_SIDED = {"wing"}
OPAQUE = {"body", "face"}

# --------------------------------------------------------------------------
# Textures: the layout of the body texture, and the painters


BODY_TEX = (512, 512)
FACE_COLOURS = {"dark": DARK, "light": LIGHT, "tongue": PINK, "blush": PINK, "mouth": DARK}
WING_TEX = (256, 128)


def band_edges():
    """Every stripe border of every set, sorted: the body's bands."""
    return sorted({t for bands in STRIPES.values() for b in bands for t in b if 0.0 < t < 1.0})


def body_atlas():
    edges = [0.0] + band_edges() + [1.0]
    n = len(edges) - 1
    rows, pad, top = 256, 2, 256
    free = rows - n * (2 * pad + 2)
    boxes = {"head": (0, 256, 512, 256)}
    y = 0
    for i in range(n):
        h = 2 * pad + 2 + (round(free * (edges[i + 1] - edges[i])) if i < n - 1 else 0)
        if i == n - 1:
            h = top - y
        boxes[f"band{i}"] = (0, y, 256, h)
        y += h
    # the limb colour's islands (legs, hands, feet, feelers) together in one
    # dark block on the right, with wide gutters, so the texture's smaller
    # copies mix dark with dark and no yellow bleeds onto the legs at 64 to
    # 128 px (R2-07); the arm (body colour, darkening into the hand) beside it
    boxes.update({
        "arm": (256, 128, 128, 128), "leg": (384, 128, 64, 128), "hand": (448, 192, 64, 64),
        "foot": (448, 128, 64, 64), "feeler": (384, 64, 64, 64), "limb-spare": (448, 64, 64, 64),
        "limb-spare2": (384, 0, 128, 64), "ruff": (256, 64, 128, 64), "stinger": (320, 0, 64, 64),
        "acc-pink": (256, 32, 32, 32), "acc-gold": (288, 32, 32, 32), "body-spare": (256, 0, 64, 32),
    })
    gutter = {n: 8 for n in ("leg", "hand", "foot", "feeler", "stinger")}
    return U.Atlas(BODY_TEX, boxes, pad=pad, pads=gutter)


ATLAS = body_atlas()


def wing_outline(set_name, which):
    W = WINGS[set_name]
    return G.smooth_outline([(x * W["scale"], y * W["scale"]) for x, y in W[which]], 40)


def _turn2(pts, a):
    c, s = math.cos(a), math.sin(a)
    return [(x * c - y * s, x * s + y * c) for x, y in pts]


def _bounds(pts):
    xs, ys = [p[0] for p in pts], [p[1] for p in pts]
    return min(xs), min(ys), max(xs), max(ys)


def _wing_turn(set_name, which):
    """The turn (radians) that lays a wing's island along the texture: the
    one whose bounding box the wing fills best."""
    pts = wing_outline(set_name, which)
    best = None
    for deg in range(-90, 91):
        b = _bounds(_turn2(pts, math.radians(deg)))
        if b[2] - b[0] < b[3] - b[1]:
            continue
        a = (b[2] - b[0]) * (b[3] - b[1])
        if best is None or a < best[0]:
            best = (a, math.radians(deg))
    return best[1]


# Wing texture (R2-16): 256 by 128, one layout per wing set (each kind's
# texture holds only its set). Each island is turned to lie along the
# texture and stretched to fill its box (texels a little off square), the
# fore wing above the hind, the boxes' heights in proportion to the
# islands' widths: about 65 % of the texture is wing.
WING_TURN = {(st, w): _wing_turn(st, w) for st in WINGS for w in ("fore", "hind")}
WING_MARGIN = 0.012


def wing_xy_box(set_name, which):
    """The island's 2D rectangle (in its turned frame) the box shows."""
    x0, y0, x1, y1 = _bounds(_turn2(wing_outline(set_name, which), WING_TURN[(set_name, which)]))
    m = WING_MARGIN
    return (x0 - m, y0 - m, x1 + m, y1 + m)


def wing_atlas(set_name):
    hf = wing_xy_box(set_name, "fore")
    hh = wing_xy_box(set_name, "hind")
    a, b = hf[3] - hf[1], hh[3] - hh[1]
    h_hind = round(WING_TEX[1] * b / (a + b))
    return U.Atlas(WING_TEX, {"fore": (0, h_hind, WING_TEX[0], WING_TEX[1] - h_hind),
                              "hind": (0, 0, WING_TEX[0], h_hind)}, pad=2)


WING_ATLAS = {st: wing_atlas(st) for st in WINGS}


def paint(texdir):
    """One body texture and one wing texture per kind, and the face atlas;
    each kind's `textures` names them."""
    face_png, _ = P.face_atlas(FACE_COLOURS, os.path.join(texdir, "face.png"))
    head = F.HeadSurface(HEAD_C, HEAD_R)
    edges = [0.0] + band_edges() + [1.0]
    for k in KINDS:
        c = k["colours"]
        cv = P.Canvas(ATLAS, background=c["body"])
        cv.fill("head", c["body"])
        for i in range(len(edges) - 1):
            mid = (edges[i] + edges[i + 1]) / 2
            col = c["body"]
            for s in k["stripes"]:
                for t0, t1 in STRIPES[s]:
                    if t0 <= mid <= t1:
                        col = c["tail"] if s == "tail" else c["stripe"]
            cv.fill(f"band{i}", col)
        if c.get("face-patch"):
            cv.patch("head", 0, -12, 44, 36, c["face-patch"], soft=1.4, rim=2.2,
                     rim_colour=P.mix(c["face-patch"], c["body"], 0.28))
        # the blush, a soft tint on each cheek (no see-through face material)
        for s in (1, -1):
            yaw = s * (FACE.eye_x + FACE.blush_at[0])
            pitch = FACE.eye_y + FACE.blush_at[1]
            q = head.surface(Vector((math.sin(math.radians(yaw)) * math.cos(math.radians(pitch)),
                                     math.sin(math.radians(pitch)),
                                     math.cos(math.radians(yaw)) * math.cos(math.radians(pitch)))))
            r = math.degrees(FACE.blush_r * FACE.eye_s / (q - head.c).length)
            cv.tint("head", yaw, pitch, r, PINK, 0.5, sy=FACE.blush_sy)
        # the arm darkens into the hand part-way down the forearm (R2-09), at
        # a clean, slightly curved cuff line, not a soft blend that reads as
        # a smudge (R5-05)
        cv.fill("arm", c["body"])
        cv.cuff("arm", c["limb"], arm_v(WRIST_X - 0.10), curve=0.02)
        for b in ("leg", "hand", "foot", "feeler", "limb-spare", "limb-spare2"):
            cv.fill(b, c["limb"])
        cv.fill("body-spare", c["body"])
        cv.fill("ruff", c["body"])
        cv.fill("stinger", c["stripe"])
        cv.fill("acc-pink", ACC_PINK)
        cv.fill("acc-gold", ACC_GOLD)
        body_png = cv.finish(os.path.join(texdir, f"body-{k['id']}.png"))
        set_name = next(s.split("-")[1] for s in k["show"] if s.startswith("wings-"))
        wv = P.Canvas(WING_ATLAS[set_name], background=c["wing-vein"])
        for which, veins in (("fore", FORE_VEINS), ("hind", HIND_VEINS)):
            sc = WINGS[set_name]["scale"]
            a = WING_TURN[(set_name, which)]
            P.wing(wv, which, wing_xy_box(set_name, which), _turn2(wing_outline(set_name, which), a), c["wing"],
                   k["wing_alpha"], c["wing-vein"], WING_RIM,
                   veins=[_turn2([(x * sc, y * sc) for x, y in v], a) for v in veins], vein_width=WING_VEIN)
        wing_png = wv.finish(os.path.join(texdir, f"wing-{k['id']}.png"))
        k["textures"] = {"body": body_png, "face": face_png, "wing": wing_png}


# --------------------------------------------------------------------------
# Skeleton


def bones():
    hx = HIP[0]
    b = [
        Bone("hips", (0, 0.56, 0), (0, 0.72, 0)),
        Bone("spine", (0, 0.72, 0), (0, 0.92, 0), "hips"),
        Bone("chest", (0, 0.92, 0), (0, 1.16, 0), "spine"),
        # the neck and the head pivot a little behind the middle, under the
        # back of the head, so looking up does not push the head into the back
        Bone("neck", (0, 1.16, -0.05), (0, 1.28, -0.05), "chest"),
        Bone("head", (0, 1.28, -0.10), (0, 2.60, -0.10), "neck"),
        Bone("shoulder.L", (0.10, ARM_Y, 0), (SHOULDER_X, ARM_Y, 0), "chest"),
        Bone("upperArm.L", (SHOULDER_X, ARM_Y, 0), (ELBOW_X, ARM_Y, 0), "shoulder.L"),
        Bone("lowerArm.L", (ELBOW_X, ARM_Y, 0), (WRIST_X, ARM_Y, 0), "upperArm.L"),
        Bone("hand.L", (WRIST_X, ARM_Y, 0), (WRIST_X + 0.2, ARM_Y, 0), "lowerArm.L"),
        Bone("upperLeg.L", HIP, KNEE, "hips"),
        Bone("lowerLeg.L", KNEE, ANKLE, "upperLeg.L"),
        Bone("foot.L", ANKLE, (hx, 0.06, 0.22), "lowerLeg.L", roll=(0, 0, 1)),
    ]
    # the feelers: one roll along the chain, local x the curl axis (R1-23)
    b += chain("feeler", feeler_points(1), "head", feeler_axis(), side="L")
    # the wings: every wing bone points straight back from its hinge with
    # its z up, so all four turn about one axis, z (R1-23): + sweeps back
    for which, st in (("fore", FORE_SET), ("hind", HIND_SET)):
        h = wing_hinge(1, st)
        b.append(Bone(f"wing-{which}.L.1", tuple(h), tuple(h + Vector((0, 0, -0.5))), "chest", roll=(0, 0, 1)))
    b.append(Bone("stinger.1", STINGER[0], STINGER[1], "hips"))
    return mirrored(b)


def feeler_points(s):
    return flat_chain(_feeler_points(s))[0]


def feeler_axis():
    """The left feeler's bend axis: the normal of its plane (rig.flat_chain),
    so all three bones share one local X (R1-23)."""
    return flat_chain(_feeler_points(1))[1]


def _feeler_points(s):
    head = F.HeadSurface(HEAD_C, HEAD_R)
    d = Vector((s * FEELER_DIR[0], FEELER_DIR[1], FEELER_DIR[2]))
    root = head.surface(d) - head.normal(head.surface(d)) * 0.02
    th = -s * 0.12
    c, sn = math.cos(th), math.sin(th)
    out = []
    for x, y, z in FEELER_PTS_LOCAL:
        x *= s
        xr, yr = x * c - y * sn, x * sn + y * c
        out.append((root.x + xr, root.y + yr, root.z + z))
    return out


def wing_hinge(s, st):
    return Vector((s * WING_HINGE[0], WING_HINGE[1] + st["dz"], WING_HINGE[2] - st["back"]))


def wing_matrix(s, st):
    """Kit-space rotation of a wing: span along +x (mirrored for s = -1),
    chord along +y, raised about the front axis, tilted back about the
    span, then swept back."""
    raise_ = Matrix.Rotation(s * st["raise_"], 3, "Z")
    tilt = Matrix.Rotation(-st["tilt"], 3, "X")
    sweep = Matrix.Rotation(s * st["sweep"], 3, "Y")
    mir = Matrix.Diagonal((s, 1, 1))
    return sweep @ tilt @ raise_ @ mir


# --------------------------------------------------------------------------
# Body profile


def body_radius(t, prop="base"):
    wb, wt = BODY[prop][:2]
    return (wb + (wt - wb) * G.smoothstep(t) ** BODY_TAPER) * math.sin(math.pi * min(1.0, max(0.0, t))) ** 0.5


def body_height(t, prop="base"):
    y0 = BODY[prop][2]
    return y0 + (BODY_TOP - y0) * t


def body_rows():
    """The body's rows (t from 0 to 1): even ones, and one on every stripe
    border (a UV seam), the even ones moved off borders they nearly meet."""
    edges = band_edges()
    even = [i / 26 for i in range(27)]
    rows = sorted(set(edges) | {t for t in even if all(abs(t - e) > 0.014 for e in edges)})
    return rows


# --------------------------------------------------------------------------
# Parts


def with_props(builder):
    """Run builder(prop) for base, slim and round; return base verts, faces
    and shape keys body-slim / body-round."""
    v0, f0 = builder("base")
    vs, _ = builder("slim")
    vr, _ = builder("round")
    return v0, f0, {"body-slim": vs, "body-round": vr}


def t_of_base(p):
    y0 = BODY["base"][2]
    return (p[1] - y0) / (BODY_TOP - y0)


def build_parts():
    """Every part of every kind and accessory. Returns a list of Part."""
    Ps = []
    head = F.HeadSurface(HEAD_C, HEAD_R)

    p = G.Part("head", bone="head", group="always")
    # 32 by 20 (R3-12: was 36 by 22; the face lies on the analytic surface)
    v, f = G.ellipsoid(HEAD_C, HEAD_R, nu=32, nv=20)
    p.add(v, f, "body", face_uvs=U.spherical(v, f, ATLAS.box("head"), HEAD_C))
    Ps.append(p)

    p = G.Part("body", group="always")
    rows = body_rows()

    def body_fn(prop):
        return G.lathe(lambda t: body_radius(t, prop), lambda t: body_height(t, prop), depth=BODY[prop][3],
                       nu=32, vs=rows)
    v, f, k = with_props(body_fn)
    nb = len(band_edges()) + 1
    fu = U.banded(v, f, ATLAS, [f"band{i}" for i in range(nb)], band_edges(), t_of_base,
                  depth=BODY["base"][3])
    p.add(v, f, "body", k, face_uvs=fu)
    Ps.append(p)

    # ruff: a soft fluffy band at the top of the body (bumblebees). Small tufts
    # that vary round the band and across it, so it reads as fuzz, not ribs.
    # It is part of the body mesh (R2-06): at rest a small ring hidden inside
    # the upper body, brought out by the shape body-ruff (the bumblebees),
    # so no kind draws a mesh of its own for it.
    p = G.Part("ruff", group="always")

    def ruff_ring(cy, R, r0, d, fuzzy=True):
        def fn(u, v):
            a, b = G.TAU * u, G.TAU * v
            fuzz = (1 + 0.11 * math.cos(29 * a + 3 * b) + 0.08 * math.cos(43 * a - 2 * b + 1.0)
                    + 0.06 * math.cos(13 * a + 5 * b + 2.0)) if fuzzy else 1.0
            r = r0 * fuzz
            rad = R + r * math.cos(b)
            ca = math.cos(a)
            return (rad * math.sin(a), cy + 0.85 * r * math.sin(b), rad * ca * G.depth_at(d, ca))
        nu, nv = 40, 6
        verts = [fn(i / nu, j / nv) for j in range(nv) for i in range(nu)]
        faces = []
        for j in range(nv):
            for i in range(nu):
                a0, a1 = j * nu + i, j * nu + (i + 1) % nu
                b0, b1 = ((j + 1) % nv) * nu + i, ((j + 1) % nv) * nu + (i + 1) % nu
                faces.append((a0, b0, b1, a1))
        return verts, faces

    def ruff_fn(prop):
        t = 0.8
        return ruff_ring(body_height(t, prop) - 0.02, body_radius(t, prop) * 0.95, 0.12, BODY[prop][3])
    out, f, k = with_props(ruff_fn)
    # hidden: a thin ring in the middle of the body, below the arms' roots
    hid, _ = ruff_ring(RUFF_HIDDEN[0], RUFF_HIDDEN[1], RUFF_HIDDEN[2], 1.0, fuzzy=False)
    keys = {"body-ruff": out}
    for name, kv in k.items():  # the body shapes move the ruff as they move the body round it
        keys[name] = [tuple(h[i] + kv[j][i] - out[j][i] for i in range(3)) for j, h in enumerate(hid)]
    p.add(hid, f, "body", keys, face_uvs=U.cylindrical(out, f, ATLAS.box("ruff"), v_range=(0.9, 1.3),
                                                        depth=BODY["base"][3]))
    Ps.append(p)

    face = F.build_face(head, FACE, dict(dark="face-dark", light="face-light", tongue="tongue", mouth="face-dark",
                                         lid="lid"))
    at = P.face_atlas_layout()
    # the face's parts on their atlas cells; the mood lids (face.lid_shapes)
    # in the body texture, each corner at the head's own UV under it (R2-02)
    on_head = U.OnHead(ATLAS.box("head"), HEAD_C)
    U.by_material(face, {"face-dark": at.cell("dark"), "face-light": at.cell("light"),
                         "tongue": at.cell("tongue"), "lid.L": on_head, "lid.R": on_head}, "face")
    face.info["group"] = "always"
    Ps.append(face)

    for s, side in ((1, "L"), (-1, "R")):
        p = G.Part(f"arm.{side}", group="always")
        # the root sits a little low inside the body, so the shoulder stays
        # under the head when it turns and tips
        path = [(s * ARM_ROOT, ARM_Y - 0.07, 0), (s * SHOULDER_X, ARM_Y, 0), (s * ELBOW_X, ARM_Y, 0),
                (s * (WRIST_X + 0.02), ARM_Y, 0)]
        v, f = G.tube(path, lambda q: family.plush_arm_radius(q, ARM_Q), ring=12, seg=14, cap_rings=3)
        p.add(v, f, "body", face_uvs=U.tube(v, f, ATLAS.box("arm"), path if s > 0 else path, ref=(0, 1, 0)))
        Ps.append(p)
        p = G.Part(f"hand.{side}", bone=f"hand.{side}", group="always")
        v, f = family.hand((s * WRIST_X, ARM_Y, 0), (s, 0, 0), (0, 0, 1), nu=16, nv=10)
        p.add(v, f, "body", face_uvs=U.spherical(v, f, ATLAS.box("hand"), (s * (WRIST_X + 0.13), ARM_Y, 0)))
        Ps.append(p)
        p = G.Part(f"leg.{side}", group="always")
        path = [(s * HIP[0], 0.50, 0), (s * KNEE[0], KNEE[1], 0), (s * ANKLE[0], ANKLE[1] + 0.01, 0)]
        v, f = G.tube(path, leg_radius, ring=10, seg=8, cap_rings=3)
        p.add(v, f, "body", face_uvs=U.tube(v, f, ATLAS.box("leg"), path))
        Ps.append(p)
        p = G.Part(f"foot.{side}", bone=f"foot.{side}", group="always")
        c = (s * FOOT_C[0], FOOT_C[1], FOOT_C[2])
        v, f = boot(c, FOOT_R)
        p.add(v, f, "body", face_uvs=U.spherical(v, f, ATLAS.box("foot"), c))
        Ps.append(p)
        fp = feeler_points(s)
        p = G.Part(f"feeler.{side}", group="always")
        root_in = tuple(Vector(fp[0]) + (Vector(fp[0]) - Vector(fp[1])).normalized() * 0.06)
        v, f = G.tube([root_in] + fp, lambda q: 0.04 - 0.012 * q, ring=8, seg=9, cap_rings=1)
        p.add(v, f, "body", face_uvs=U.tube(v, f, ATLAS.box("feeler"), [root_in] + fp))
        v, f = G.ellipsoid(fp[-1], (0.09, 0.09, 0.09), nu=9, nv=6)
        p.add(v, f, "body", face_uvs=U.spherical(v, f, ATLAS.box("feeler"), fp[-1]))
        Ps.append(p)

    for set_name in WINGS:
        for s, side in ((1, "L"), (-1, "R")):
            for which, st in (("fore", FORE_SET), ("hind", HIND_SET)):
                p = G.Part(f"wing-{which}.{side}@{set_name}", bone=f"wing-{which}.{side}.1",
                           group=f"wings-{set_name}", kind_part=f"wing-{which}.{side}",
                           order=0 if which == "hind" else 1)
                wing_part(p, set_name, which, s, st)
                Ps.append(p)

    # the stinger is part of the body mesh too (R2-06); body-no-stinger tucks
    # it into the body, a small copy deep inside (the bumblebees)
    p = G.Part("stinger", bone="stinger.1", group="always")
    v, f = G.tube([STINGER[0], STINGER[1]], lambda q: 0.075 * (1 - q) ** 0.9 + 0.006, ring=12, seg=6,
                  cap1=True, cap_rings=2)
    tuck = Vector(STINGER_HIDDEN)
    hidden = [tuple(tuck + (Vector(x) - Vector(STINGER[0])) * 0.3) for x in v]
    p.add(v, f, "body", {"body-no-stinger": hidden},
          face_uvs=U.tube(v, f, ATLAS.box("stinger"), [STINGER[0], STINGER[1]]))
    Ps.append(p)

    Ps += accessories(head)
    return Ps


def wing_part(p, set_name, which, s, st):
    """A clear wing: one sheet filled with an even grid (R1-31), its outline
    the mesh's edge; the pane, the rim and the veins are painted into the
    wing texture (R1-27)."""
    M = wing_matrix(s, st)
    h = wing_hinge(s, st)
    pts = wing_outline(set_name, which)
    sv, sf = G.filled_sheet([pts], spacing=0.11)

    def place(x, y):
        bend = -0.07 * x * x
        return tuple(h + M @ Vector((x, y, bend)))
    fu = U.planar(_turn2(sv, WING_TURN[(set_name, which)]), sf, WING_ATLAS[set_name].box(which),
                  wing_xy_box(set_name, which))
    if s < 0:  # the mirror turns the winding round: keep the normals facing the same way as the left
        sf = [tuple(reversed(f)) for f in sf]
        fu = [tuple(reversed(u)) for u in fu]
    p.add([place(x, y) for x, y in sv], sf, "wing", face_uvs=fu)


def accessories(head):
    Ps = []
    pink, gold = ATLAS.cell("acc-pink"), ATLAS.cell("acc-gold")

    def on_head(direction, lift, scale, spin=0.0):
        """A frame standing on the head's surface, seen from its centre along direction."""
        q = head.surface(Vector(direction))
        n = head.normal(q)
        rot = Vector((0, 0, 1)).rotation_difference(n).to_matrix().to_4x4() @ Matrix.Rotation(spin, 4, "Z")
        return Matrix.Translation(q + n * lift) @ rot @ Matrix.Scale(scale, 4)

    def add(p, v, f, uv):
        p.add(v, f, "body", face_uvs=U.point(f, uv))

    # flower on the side of the head, on the figure's right, clear of the feeler:
    # five round petals and a big centre, so it reads at a small size
    p = G.Part("acc-flower", bone="head", group="acc-flower")
    M = on_head((-0.78, 0.42, 0.46), 0.0, 1.1, spin=0.3)
    for i in range(5):
        a = i / 5 * G.TAU
        v, f = G.ellipsoid((math.cos(a) * 0.17, math.sin(a) * 0.17, 0.02), (0.135, 0.135, 0.055), nu=9, nv=5)
        add(p, G.transform(v, M), f, pink)
    v, f = G.ellipsoid((0, 0, 0.06), (0.095, 0.095, 0.065), nu=9, nv=5)
    add(p, G.transform(v, M), f, gold)
    Ps.append(p)

    # a crown on the top of the head, tipped back a little: a band, five
    # points and a gem in front, about 360 triangles (R1-12)
    p = G.Part("acc-crown", bone="head", group="acc-crown")
    M = on_head((0, 1.0, -0.32), -0.03, 0.95) @ Matrix.Rotation(math.pi / 2, 4, "X")
    prof = [(0.25, 0.0), (0.29, 0.0), (0.29, 0.15), (0.25, 0.15)]
    us = 20
    verts, faces = [], []
    for j in range(4):
        for i in range(us):
            a = G.TAU * i / us
            r, y = prof[j]
            verts.append((r * math.sin(a), y, r * math.cos(a)))
    for j in range(4):
        for i in range(us):
            faces.append((j * us + i, j * us + (i + 1) % us, ((j + 1) % 4) * us + (i + 1) % us,
                          ((j + 1) % 4) * us + i))
    add(p, G.transform(verts, M), faces, gold)
    for j in range(5):
        c = j / 5 * G.TAU
        base = (math.sin(c) * 0.27, 0.13, math.cos(c) * 0.27)
        tip = (math.sin(c) * 0.28, 0.36, math.cos(c) * 0.28)
        v, f = G.tube([base, tip], lambda q: 0.07 * (1 - q) + 0.02, ring=6, seg=1, cap_rings=1, smooth_path=False)
        add(p, G.transform(v, M), f, gold)
    v, f = G.ellipsoid((0, 0.075, 0.30), (0.06, 0.06, 0.035), nu=8, nv=4)
    add(p, G.transform(v, M), f, pink)
    Ps.append(p)

    # scarf round the neck, just under the head, one flat end hanging at the front
    p = G.Part("acc-scarf", group="acc-scarf")
    t = 0.79

    def scarf_ring(prop):
        return G.torus_ring((0, body_height(t, prop), 0), body_radius(t, prop) + 0.03, 0.08, nu=24, nv=6,
                            depth=BODY[prop][3])
    v, f, k = with_props(scarf_ring)
    p.add(v, f, "body", k, face_uvs=U.point(f, pink))
    y = body_height(t)
    x = -0.17
    zf = math.sqrt(max(0.0, body_radius(0.66) ** 2 - x * x)) * BODY["base"][3] + 0.07
    M = Matrix.Translation(Vector((x, y - 0.15, zf))) @ Matrix.Rotation(-0.32, 4, "X") @ Matrix.Rotation(0.12, 4, "Z")
    v, f = G.ellipsoid((0, 0, 0), (0.075, 0.15, 0.032), nu=8, nv=6)
    add(p, G.transform(v, M), f, pink)
    Ps.append(p)

    # pollen baskets on the outside of the shins, big enough to read small (R1-12)
    for s, side in ((1, "L"), (-1, "R")):
        p = G.Part(f"acc-pollen.{side}", bone=f"lowerLeg.{side}", group="acc-pollen")
        v, f = G.ellipsoid((s * (HIP[0] + 0.20), 0.29, 0.0), (0.12, 0.125, 0.12), nu=12, nv=8)
        add(p, v, f, gold)
        Ps.append(p)
    return Ps


# --------------------------------------------------------------------------
# Skinning: which bones move which part


def skin_rules():
    """part name -> how to weight it. Rigid parts carry `bone` in their info."""
    body_chain = dict(points=[(0, 0.56, 0), (0, 0.72, 0), (0, 0.92, 0), (0, 1.16, 0), (0, 1.32, 0)],
                      bones=["hips", "spine", "chest", "neck"], blend=0.07)
    # the ruff is weighted where it shows (its body-ruff shape), not where it hides
    R = {"body": body_chain, "ruff": dict(body_chain, key="body-ruff"), "acc-scarf": body_chain}
    for s, side in ((1, "L"), (-1, "R")):
        R[f"arm.{side}"] = dict(points=[(s * 0.10, ARM_Y, 0), (s * SHOULDER_X, ARM_Y, 0), (s * ELBOW_X, ARM_Y, 0),
                                        (s * WRIST_X, ARM_Y, 0)],
                                bones=[f"shoulder.{side}", f"upperArm.{side}", f"lowerArm.{side}"], blend=0.13)
        R[f"leg.{side}"] = dict(points=[(s * HIP[0], HIP[1], 0), (s * KNEE[0], KNEE[1], 0),
                                        (s * ANKLE[0], ANKLE[1], 0)],
                                bones=[f"upperLeg.{side}", f"lowerLeg.{side}"], blend=0.05,
                                parent="hips", parent_blend=0.05)
        fp = feeler_points(s)
        R[f"feeler.{side}"] = dict(points=fp, bones=[f"feeler.{side}.{i}" for i in (1, 2, 3)], blend=0.06,
                                   parent="head", parent_blend=0.05)
    return R


# --------------------------------------------------------------------------
# Joint limits (degrees, in the rotation terms of common.rig.rotation), each
# axis alone, found with the validator; LIMITS_COMBINED are safe in any
# combination (validate.py's combined pass). Both go into the manifest.

LIMITS = {
    "spine": {"x": (-6, 8), "y": (-6, 6), "z": (-8, 8)},
    "chest": {"x": (-8, 10), "y": (-8, 8), "z": (-12, 12)},
    "neck": {"x": (-8, 10), "z": (-15, 15), "y": (-5, 5)},
    "head": {"x": (-18, 14), "z": (-40, 40), "y": (-15, 15)},
    "shoulder.LR": {"y": (-20, 22), "z": (-25, 15)},
    "upperArm.LR": {"y": (-72, 52), "z": (-82, 35)},
    "lowerArm.LR": {"z": (-95, 0), "y": (-40, 0)},
    "upperLeg.LR": {"x": (-42, 35)},
    "lowerLeg.LR": {"x": (0, 85)},
    "wing-fore.LR.1": {"z": (-28, 22)},
    "wing-hind.LR.1": {"z": (-25, 22)},
}
LIMITS_COMBINED = {
    "spine": {"x": (-6, 8), "y": (-6, 6), "z": (-8, 8)},
    "chest": {"x": (-8, 10), "y": (-8, 8), "z": (-10, 10)},
    "neck": {"x": (-8, 10), "z": (-15, 15), "y": (-5, 5)},
    "head": {"x": (-18, 8), "z": (-40, 40), "y": (-8, 8)},
    "shoulder.LR": {"y": (-15, 0), "z": (-15, 10)},
    "upperArm.LR": {"y": (-32, 42), "z": (-46, 35)},
    "lowerArm.LR": {"z": (-68, 0), "y": (-30, 0)},
    "upperLeg.LR": {"x": (-40, 12)},
    "lowerLeg.LR": {"x": (0, 70)},
}

# --------------------------------------------------------------------------
# Poses and clips. A pose is {bone: [(axis, degrees), ...]}; '.LR' mirrors.
# One-sided poses are written in the left side's terms and moved with right().

# at rest the arm hangs from the shoulder bone too, close to the body, the
# hands by the belly's sides
ARM_REST = {"shoulder.L": [("y", family.SHOULDER_DROP)], "upperArm.L": [("y", 46), ("z", -14)],
            "lowerArm.L": [("z", -42), ("y", 4)]}
STAND = {
    "shoulder.LR": [("y", family.SHOULDER_DROP)],
    "upperArm.LR": [("y", 46), ("z", -14)],
    "lowerArm.LR": [("z", -42), ("y", 4)],
    # soft knees (R4-06): a few degrees, the feet flat
    "upperLeg.LR": [("x", -4)], "lowerLeg.LR": [("x", 8)], "foot.LR": [("x", -4)],
}
LEGS_SOFT = {k: v for k, v in STAND.items() if "Leg" in k or k.startswith("foot")}
# a hand raised beside the head, above its middle, palm out
ARM_WAVE = {"shoulder.L": [("y", -10)], "upperArm.L": [("y", -46), ("z", -6)], "lowerArm.L": [("y", -32)],
            "hand.L": [("y", 0)]}
# the mitten against the lower jaw on its own side (R4-07: not on the
# chest), the shoulder up and forward, the head tilted into it (THINK_HEAD);
# found by a search that keeps the mitten touching the jaw, not in it
ARM_THINK = {"shoulder.L": [("z", -10), ("y", -14)], "upperArm.L": [("y", -22), ("z", -48)],
             "lowerArm.L": [("z", -75), ("y", -30)], "hand.L": [("z", 20)]}
THINK_HEAD = {"head": [("y", -8), ("x", -2), ("z", 4)], "neck": [("y", -3)], "chest": [("x", 3), ("y", -3)]}
# both hands held together in front of the belly
HANDS_TOGETHER = {"shoulder.LR": [("z", -22)], "upperArm.LR": [("z", -62), ("y", 44)], "lowerArm.LR": [("z", -62)]}
# pointing at the viewer (R4-04, R3-05): the arm straight out towards the
# viewer at shoulder height, the shoulder forward, the elbow nearly
# straight, so the arm foreshortens and the round finger aims at the camera
# (not raised beside the head: that is the wave)
ARM_POINT_FORWARD = {"shoulder.L": [("z", -12)], "upperArm.L": [("y", -8), ("z", -58)],
                     "lowerArm.L": [("z", -4)], "hand.L": [("y", 0)]}
ARM_POINT_SIDE = {"upperArm.L": [("y", -6), ("z", -10)], "lowerArm.L": [("z", -4)]}
# pointing at something high (R1-04): the arm up beside the head, the
# shoulder shrugged, and the spine and chest leaning away from the arm, so
# the hand rises past the head instead of ending at the cheek
ARM_POINT_HIGH = {"shoulder.L": [("y", -20)], "upperArm.L": [("y", -50), ("z", -12)], "lowerArm.L": [("y", -8)],
                  "hand.L": [("y", -15)]}
# the lean that goes with it, for a raised right arm (towards the figure's left)
LEAN_FROM_RIGHT = {"spine": [("y", 6)], "chest": [("x", -6), ("y", 8)], "neck": [("x", -8)],
                   "head": [("x", -16), ("z", -16), ("y", 4)]}
# pointing across the body (R3-05): the arm swung forward to its limit with
# the shoulder forward, nearly straight at chest height, and the body
# turning towards the target (common.gesture.point_across), so the arm's
# line runs across the far side of the body instead of ending on the belly
ARM_POINT_ACROSS = {"shoulder.L": [("z", -25), ("y", -4)], "upperArm.L": [("y", -8), ("z", -82)],
                    "lowerArm.L": [("z", -4)], "hand.L": [("z", 6)]}
# R3-05: the whole bee turns towards the target, a step from the hips (the
# feet stay put), the spine and chest further, the head further still, so
# the arm points along its own front and the mitten leaves the far side of
# the body as the viewer sees it
POINT_ACROSS = GS.point_across(ARM_POINT_ACROSS, turn=20, lean=6, look=48, spine_share=0.4, hips=26)
# the chest turns the pointing shoulder towards the viewer, the head turns
# back square to them, level, leaning in with the body
POINT_FORWARD = GS.point_forward(ARM_POINT_FORWARD, turn=8, lean=6, nod=3, tilt=0, face_viewer=True)
POINT_HIGH = GS.point_high(ARM_POINT_HIGH, lean=13, spine_share=0.45)
ARM_POINT_BEHIND = {"upperArm.L": [("y", 30), ("z", 35)], "lowerArm.L": [("z", -4)]}
LOOK_UP = {"head": [("x", -18)], "neck": [("x", -8)], "chest": [("x", -6)]}


def right(pose_l):
    """Write a one-sided pose in the left side's terms and put it on the right."""
    return {k.replace(".L", ".R"): mirror_turns(v) for k, v in pose_l.items()}


def layered(*poses):
    """Poses added one over the other, bone by bone (a bone's turns join)."""
    out = {}
    for p in poses:
        for k, v in expand_pose(p).items():
            out[k] = out.get(k, []) + v
    return out


ease_in_out = A.ease


def wave(t):
    """The right hand raised beside the head, waving three times."""
    up = ease_in_out(t, 0.0, 0.18) * (1 - ease_in_out(t, 0.82, 1.0))
    sw = math.sin((t - 0.18) / 0.64 * 3 * G.TAU) if 0.18 < t < 0.82 else 0.0
    rest = right({**ARM_REST, "hand.L": [("y", 0)]})
    raised = right(ARM_WAVE)
    p = blend_poses(rest, raised, up)
    p["lowerArm.R"] = p["lowerArm.R"] + mirror_turns([("y", 9 * sw * up)])
    p["hand.R"] = mirror_turns([("y", (6 - 18 * sw) * up)])
    p["upperArm.R"] = p["upperArm.R"] + mirror_turns([("z", 4 * sw * up)])
    p.update({k: list(v) for k, v in ARM_REST.items()})
    p.update(LEGS_SOFT)
    p.update({"head": [("y", 8 * up), ("z", -10 * up), ("x", -4 * up)], "chest": [("y", 4 * up)],
              "spine": [("y", 2 * up)], "feeler.LR.1": [("x", 6 * sw * up)]})
    return p


def think(t):
    """The hand under the chin, the head tipped towards it and up, a small
    pat of the hand (R1-35)."""
    a = math.sin(t * G.TAU)
    pat = max(0.0, math.sin(t * G.TAU * 3)) ** 2
    p = {k: list(v) for k, v in ARM_REST.items()}
    p.update(LEGS_SOFT)
    p.update(right(ARM_THINK))
    p["hand.R"] = p["hand.R"] + mirror_turns([("z", -3 * pat)])
    p["lowerArm.R"] = p["lowerArm.R"] + mirror_turns([("z", -2 * pat)])
    p.update({k: list(v) for k, v in THINK_HEAD.items()})
    # the head rocks a little against the hand
    p["head"] = [("y", -8 + 1.5 * a), ("x", -2), ("z", 4)]
    p["feeler.LR.1"] = [("x", -6 + 3 * a)]
    return p


def wind_down(t):
    """A yawn and a stretch: arms up, head back, then settling, a little sleepy."""
    # in with the yawn (anim._yawn holds it from about 0.18 to 0.54), the
    # head tipping back furthest at its peak
    up = ease_in_out(t, 0.04, 0.24) * (1 - ease_in_out(t, 0.56, 0.74))
    peak = ease_in_out(t, 0.14, 0.30) * (1 - ease_in_out(t, 0.46, 0.60))
    shiver = math.sin(t * G.TAU * 6) * ease_in_out(t, 0.3, 0.4) * (1 - ease_in_out(t, 0.5, 0.62))
    droop = ease_in_out(t, 0.75, 1.0)
    stretched = {"upperArm.LR": [("y", -50), ("z", 6)], "lowerArm.LR": [("z", -8)], "shoulder.LR": [("y", -10)]}
    base = dict(STAND)
    p = blend_poses(base, stretched, up)
    p.update({"chest": [("x", -6 * up + 4 * droop)], "spine": [("x", -3 * up)],
              "head": [("x", -12 * up - 6 * peak + 10 * droop + 1.5 * shiver), ("y", 4 * droop)],
              "neck": [("x", -5 * up - 2 * peak)],
              "wing-fore.LR.1": [("z", -20 * up + 10 * droop)], "wing-hind.LR.1": [("z", -20 * up + 10 * droop)],
              "feeler.LR.1": [("x", -8 * up + 12 * droop)]})
    return p


def with_stand(extra):
    p = {k: list(v) for k, v in STAND.items()}
    for k, v in extra.items():
        if k == "loc":
            p["loc"] = v
        else:
            p[k] = p.get(k, []) + list(v)
    return p


def _idle_parts(t):
    b = math.sin(t * G.TAU * 2 + 0.6)
    return {"wing-fore.LR.1": [("z", 4 * b)], "wing-hind.LR.1": [("z", 4 * b)],
            "feeler.LR.1": [("x", 6 * math.sin(t * G.TAU * 2 + 0.4))]}


def _wing_shiver(u):
    """The bee's idle accent (R2-14): a quick shiver of the wings, two
    beats, the hind wings a little behind the fore."""
    return {"wing-fore.LR.1": [("z", A.shiver(u, 2, 7))], "wing-hind.LR.1": [("z", A.shiver(max(0, u - 0.06), 2, 6))]}


def _feeler_twitch(u):
    """...and a twitch of the feelers, the left one first."""
    return {"feeler.L.1": [("x", A.shiver(u, 1.5, 10)), ("z", 5 * A.pulse(u))],
            "feeler.R.1": [("x", A.shiver(max(0.0, u - 0.12), 1.5, 9))]}


idle = A.Idle(STAND, HIP, ANKLE, cycle=120, chest=4.0, spine=2.5, shift=0.04, head=5.0, tilt=5.0, extra=_idle_parts,
              accents=[(0.30, 0.12, _wing_shiver), (0.74, 0.10, _feeler_twitch)])

# the foot's underside, (forward, up) from the ankle at rest, for the walk
SOLE = [(FOOT_C[2] - ANKLE[2] + FOOT_R[2] * math.sin(a), FOOT_C[1] - ANKLE[1] - FOOT_SOLE_FLAT * FOOT_R[1] * math.cos(a))
        for a in [math.radians(x) for x in range(-90, 91, 10)]]


def _walk_parts(t, state):
    # a wing flick on each push-off (forward and back again) and the
    # feelers bobbing a little after each step
    flick = WALK.push_off(t)
    return {"wing-fore.LR.1": [("z", -12 * flick)], "wing-hind.LR.1": [("z", -9 * flick)],
            "feeler.LR.1": [("x", 9 * math.sin(4 * math.pi * t - 1.2))]}


# a busy little walk (R2-08): two quick steps in 0.6 s with a bounce off
# each contact, leaning into it, the elbows pumping, the head nodding after
# each step and the wings flicking on each push-off
WALK = A.Walk(HIP, KNEE, ANKLE, SOLE, stride=0.62, cycle=18, duty=0.56, lift=0.07, bob=0.05, sway=4,
              twist=4, arm=18, arms={"shoulder.L": [("y", family.SHOULDER_DROP)], "upperArm.L": [("y", 44), ("z", -14)],
                                     "lowerArm.L": [("z", -30)]},
              extra=_walk_parts, lean=4, bounce=0.035, head_bob=3, arm_style="pump", pump=18,
              hip_shift=0.04, hip_roll=5, chest_counter=2.5, head_tilt=2, narrow=0.15)
walk = WALK


def nod(t):
    e = math.sin(t * G.TAU * 2) * math.sin(math.pi * t)
    return with_stand({"head": [("x", 14 * max(0, e) - 4 * max(0, -e))], "neck": [("x", 4 * e)],
                       "chest": [("x", 1.5 * e)], "feeler.LR.1": [("x", -8 * e)]})


def shake(t):
    e = math.sin(t * G.TAU * 2) * math.sin(math.pi * t)
    return with_stand({"head": [("z", 24 * e)], "neck": [("z", 8 * e)], "feeler.LR.1": [("z", -8 * e)]})


# Wing beats at 5 a second, 6 frames a beat at 30 fps (R1-20): slow enough
# never to strobe, and a third of 15 fps for the idle rate. 22 degrees each
# way (44 from end to end): as far back as the wings fold without meeting.
BEAT_HZ, BEAT_AMP = 5.0, 22.0


def buzz(t, beats=3):
    b = math.sin(t * G.TAU * beats)
    return with_stand({"wing-fore.LR.1": [("z", -BEAT_AMP * b)], "wing-hind.LR.1": [("z", -BEAT_AMP * 0.9 * b)],
                       "feeler.LR.1": [("x", 3 * b)]})


def hover(t):
    ph = t * G.TAU
    b = math.sin(ph * 10)  # 10 beats in 2 s
    return {
        "loc": {"hips": (0, 0.30 + 0.05 * math.sin(ph), 0)},
        "hips": [("x", 4 + 2 * math.sin(ph))],
        "upperLeg.LR": [("x", -12 - 4 * math.sin(ph + 0.6))],
        "lowerLeg.LR": [("x", 30 + 6 * math.sin(ph + 1.0))],
        "foot.LR": [("x", 28)],
        "shoulder.LR": [("y", 10)], "upperArm.LR": [("y", 38 + 4 * math.sin(ph)), ("z", -14)],
        "lowerArm.LR": [("z", -28)],
        "head": [("x", -4 - 2 * math.sin(ph + 0.4))],
        "wing-fore.LR.1": [("z", -BEAT_AMP * b)], "wing-hind.LR.1": [("z", -BEAT_AMP * 0.9 * b)],
        "feeler.LR.1": [("x", -6 - 4 * math.sin(ph))],
    }


def listen(t):
    return with_stand({"chest": [("x", 5)], "spine": [("x", 3)], "head": [("y", 12), ("x", 2)],
                       "feeler.LR.1": [("x", 12)]})


def asleep(t):
    """Asleep, curled in on itself as far as standing allows: hands held
    together low in front, the chest and head bowed, wings folded."""
    a = math.sin(t * G.TAU)
    p = {"shoulder.LR": [("z", -18)], "upperArm.LR": [("z", -50), ("y", 54)], "lowerArm.LR": [("z", -52)]}
    p.update({"chest": [("x", 6 + 1.5 * a)], "spine": [("x", 3)], "head": [("x", 16 + 1.5 * a), ("y", 10)],
              "neck": [("x", 6)],
              "wing-fore.LR.1": [("z", 18)], "wing-hind.LR.1": [("z", 18)],
              "feeler.LR.1": [("x", 16)]})
    return p


# name: (function of t in [0, 1), frames at 30 a second, loops). The eight
# clips of animation.md are stand, idle, listen, think, asleep, hover (fly),
# wave and wind-down; walk, nod, shake and buzz are extra.
CLIPS = {
    "stand": (lambda t: with_stand({}), 1, False),
    "idle": (idle, idle.cycle, True),
    "listen": (listen, 1, False),
    "think": (think, 90, True),
    "asleep": (asleep, 90, True),
    "hover": (hover, 60, True),
    "walk": (walk, WALK.cycle, True),
    "wave": (wave, 72, False),
    "wind-down": (wind_down, 96, False),
    "nod": (nod, 36, False),
    "shake": (shake, 42, False),
    "buzz": (buzz, 18, True),
}

# The faces of the shared clips come from common.anim.SHARED_FACE (wave
# smiles, think looks up, asleep closes the eyes, wind-down yawns); the
# bee adds its own.
CLIP_FACE = {
    "hover": lambda t: {"smile": 0.6},
}
FLOOR_FREE = ["hover"]

# Stress poses for the clipping check: the gestures and the joint limits at their ends.
STRESS = {
    "arms-rest": dict(STAND),
    "arms-up": {"shoulder.LR": [("y", -12)], "upperArm.LR": [("y", -56), ("z", -4)], "lowerArm.LR": [("z", -6)],
                "head": [("x", -6)]},
    "arms-forward": {"upperArm.LR": [("z", -95), ("y", 0)], "lowerArm.LR": [("z", -4)]},
    "arms-back": {"shoulder.LR": [("y", family.SHOULDER_DROP)], "upperArm.LR": [("y", 50), ("z", 35)]},
    "wave-high": {**ARM_REST, **right({**ARM_WAVE, "lowerArm.L": [("y", -34)], "hand.L": [("y", -12)]}),
                  "head": [("y", 8), ("z", -10), ("x", -4)]},
    "wave-low": {**ARM_REST, **right({**ARM_WAVE, "lowerArm.L": [("y", -14)], "hand.L": [("y", 22)]}),
                 "head": [("y", 8), ("z", -10)]},
    "think": {**ARM_REST, **LEGS_SOFT, **right(ARM_THINK), **THINK_HEAD},
    "hands-together": dict(HANDS_TOGETHER),
    "point-forward": layered(ARM_REST, LEGS_SOFT, GS.pose_only(POINT_FORWARD)),
    "point-side": {**ARM_REST, **right(ARM_POINT_SIDE)},
    "point-both-sides": {**ARM_POINT_SIDE, **right(ARM_POINT_SIDE)},
    "point-high": {**ARM_REST, **GS.pose_only(POINT_HIGH)},
    "point-across": layered(ARM_REST, LEGS_SOFT, GS.pose_only(POINT_ACROSS)),
    "point-behind": {**ARM_REST, **right(ARM_POINT_BEHIND), "head": [("z", -40)], "neck": [("z", -15)]},
    "crouch": {**STAND, "upperLeg.LR": [("x", -50)], "lowerLeg.LR": [("x", 85)], "foot.LR": [("x", -35)],
               "chest": [("x", 10)], "loc": {"hips": (0, -0.09, 0.05)}},
    "head-left": {**STAND, "head": [("z", 40)], "neck": [("z", 15)]},
    "head-right": {**STAND, "head": [("z", -40)], "neck": [("z", -15)]},
    "head-tilt-left": {**STAND, "head": [("y", 15)], "neck": [("y", 5)]},
    "head-tilt-right": {**STAND, "head": [("y", -15)], "neck": [("y", -5)]},
    "head-down": {**STAND, "head": [("x", 20)], "neck": [("x", 10)], "chest": [("x", 10)]},
    "head-up": {**STAND, **LOOK_UP},
    "head-up-turn": {**STAND, "head": [("x", -18), ("z", 35)], "neck": [("x", -8), ("z", 15)], "chest": [("x", -6)]},
    "head-turn-tilt": {**STAND, "head": [("z", 40), ("y", 15), ("x", 4)], "neck": [("z", 15), ("y", 2)]},
    "wings-open": {**STAND, "wing-fore.LR.1": [("z", -30)], "wing-hind.LR.1": [("z", -30)]},
    "wings-folded": {**STAND, "wing-fore.LR.1": [("z", 22)], "wing-hind.LR.1": [("z", 22)]},
}

GESTURES = ["arms-rest", "wave-high", "think", "hands-together", "point-forward", "point-side", "point-high",
            "point-across", "point-behind", "arms-up", "head-up", "head-tilt-left"]
# the face each gesture shows on the sheet: the gaze and the pointing mitten
# (family.HAND_POINT) that common.gesture suggests
GESTURE_FACE = {"point-forward": GS.face_of(POINT_FORWARD), "point-across": GS.face_of(POINT_ACROSS),
                "point-high": GS.face_of(POINT_HIGH), "point-side": {family.HAND_POINT["R"]: 1.0},
                "point-behind": {family.HAND_POINT["R"]: 1.0, "lookRight": 0.8}, "think": {"lookUp": 0.6, "lookRight": 0.25}}


def gestures_sheet(ctx):
    """The gestures the arm range is for, front and three-quarter, larger than the stress sheet."""
    from common import render as RN
    from common import rig as R
    paths = []
    for n in GESTURES:
        R.apply_pose(ctx["arm"], STRESS[n])
        RN.set_face(GESTURE_FACE.get(n, {}))
        for az, v in ((0, "front"), (-35, "3/4")):
            paths.append(ctx["tile"](f"gesture-{n}-{v}", f"{n}, {v}", az=az, w=300, h=360))
    RN.set_face({})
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
    ("head", "body", ("neck", 0.62)), ("head", "face*", None),
    ("body", "ruff", None), ("ruff", "head", None),
    # the plush arm's root lies inside the upper body and comes out of its side
    ("arm.?", "body", ("shoulder.?", 0.56)), ("arm.?", "body", ("upperArm.?", 0.42)),
    ("arm.?", "ruff", ("upperArm.?", 0.44)),
    ("arm.?", "acc-scarf", ("upperArm.?", 0.44)),
    ("hand.?", "arm.?", ("hand.?", 0.22)),
    # a hand may rest on the belly, and an arm lie against it, but not sink in
    ("hand.?", "body", ("hand.?", 0.0)), ("hand.?", "ruff", ("hand.?", 0.0)),
    # a hand may rest under the chin (think), touching but not sinking in
    ("hand.?", "head", ("hand.?", 0.0)), ("hand.?", "face", ("hand.?", 0.0)),
    ("hand.L", "hand.R", ("hand.L", 0.0)),  # hands held together touch
    ("leg.?", "body", ("upperLeg.?", 0.24)),
    ("foot.?", "leg.?", ("foot.?", 0.2)),
    ("feeler.?", "head", ("feeler.?.1", 0.14)),
    ("wing-*", "body", ("wing-*", 0.3)),
    ("wing-*", "ruff", ("wing-*", 0.3)), ("wing-*", "acc-scarf", ("wing-*", 0.25)),
    ("stinger", "body", ("stinger.1", 0.14)),
    ("acc-flower", "head", None), ("acc-crown", "head", None),
    ("acc-scarf", "body", None), ("acc-scarf", "head", None), ("acc-scarf", "ruff", None),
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
