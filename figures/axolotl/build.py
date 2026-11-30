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
from common import gesture as GS  # noqa: E402
from common import paint as P  # noqa: E402
from common import texture as T  # noqa: E402
from common import uv as U  # noqa: E402
from common.rig import Bone, blend_poses, chain, mirror_turns, mirrored  # noqa: E402

ID = "axolotl"
NAME = "Axolotl"

# --------------------------------------------------------------------------
# Proportions, in kit units (floor at y = 0)

# A squat plush (R2-03): the broad flat head is about 53 % of the standing
# height and sits low on a short, wide pear of a body whose top is hidden
# in the head. Short thick arms hang from just under the head's sides and
# end about the hip line; the legs are short stubs set into the belly, so
# only the feet and a little of the shins show. Reach comes second to the
# silhouette: a raised hand stays below the head's middle.
HEAD_C = (0.0, 1.89, 0.0)
HEAD_R = (0.98, 0.68, 0.80)
HEAD_E, HEAD_F = 2.3, 2.0         # superquadric: a squarer outline seen from above, an oval from the front
HEAD_GAUGE = G.superquadric_gauge(HEAD_R, HEAD_E, HEAD_F)

# the body's profile, (radius, height) from the bottom pole to the top pole
# hidden in the head: widest low, narrowing under the head (a pear)
BODY_PROFILE = [(0.0, 0.25), (0.34, 0.29), (0.58, 0.38), (0.70, 0.52), (0.68, 0.66), (0.59, 0.83),
                (0.49, 1.00), (0.41, 1.14), (0.34, 1.27), (0.24, 1.40), (0.0, 1.47)]
BODY_Y0, BODY_TOP = BODY_PROFILE[0][1], BODY_PROFILE[-1][1]
BODY_D = 0.86                     # front to back, a share of the width
# the lathe's rows (R5-03): even up to just under the head, then two rows
# over the top, which is hidden in the head
BODY_ROWS = [j / 22 for j in range(18)] + [0.87, 0.94, 1.0]

ARM_Y = 1.00
SHOULDER_X, ELBOW_X, WRIST_X = 0.52, 0.765, 0.955   # short: the hand ends about the hip line
SHOULDER_IN = 0.28                # the shoulder bone's root: near the joint, so a shrug moves the arm's root little
ARM_R = (0.165, 0.125)            # thick plush arms: full at the upper arm, easing to the wrist
HAND_SIZE = 1.2                  # a rounder mitten than the family's, for the thicker arm
HIP = (0.30, 0.42, 0.0)
KNEE = (0.30, 0.27, 0.0)
ANKLE = (0.30, 0.11, 0.0)
LEG_R = 0.125                     # short stubs, the top of family.LIMB_R
FOOT_C, FOOT_R = (0.30, 0.088, 0.05), (0.15, 0.088, 0.17)

# the tail (R3-08): one thick, laterally flattened, tapering form that grows
# out of the rump, with a soft fin crest fused along its top (a low ridge
# running onto the lower back, tallest at 70 % of the tail) and a smaller
# one underneath, ending in a rounded tip that droops toward the floor.
# TAIL_PTS are its bones' joints: from inside the rump, straight back, the
# end curving down. The sweep starts deeper in the body (TAIL_ROOT) and runs
# a little past the last joint into the rounded tip.
TAIL_PTS = [(0.0, 0.50, -0.50), (0.0, 0.54, -0.77), (0.0, 0.59, -1.02), (0.0, 0.61, -1.24),
            (0.0, 0.54, -1.44)]
TAIL_ROOT = (0.0, 0.53, -0.16)
TAIL_TIP = 0.12                   # how far the rounded tip runs past the last joint
TAIL_OUT_Z = -0.58                # where the tail leaves the body (the rump's surface at its height)

# the gill stalks: (name, height above the head centre, angle up from level
# in degrees, length); they leave the head at GILL_Z, swept back GILL_BACK.
# The stalks fan 34 degrees apart, so each can swing and spread on its own
# without meeting its neighbour (R2-12).
GILLS = [("top", 0.32, 44, 0.60), ("mid", 0.08, 10, 0.65), ("low", -0.14, -24, 0.53)]
GILL_Z = -0.12
GILL_BACK = 0.38
GILL_FILAMENTS = 5                # a side of each stalk

# the family eyes, set wide and low on the broad face (28 degrees out on
# the wider head: further apart than before, yet 2 degrees further in, so
# the far eye stays off the silhouette at three-quarter, R1-14), the gaze
# scaled to that spacing. The mouth is the axolotl's own (mouth_shapes): a
# wide gentle grin at rest, the family's mouth shapes drawn wider for the
# moods and speech. The blush is painted into the body texture.
FACE = F.FaceSpec.family(eye_x=28, eye_y=-3, eye_s=1.12, mouth_y=-20, mouth_s=0.78, gaze=(0.08, 0.058),
                         blush_at=(12, -13), blush_r=0.14)
FACE.blush_mesh = False
MOUTH_WIDE = 1.9                 # the family mouth's open shapes, this much wider (not taller)
# the grin at rest: a stroke of the family's weight along an arc of radius
# GRIN_R, its half-width GRIN_W, the corners GRIN_UP above the middle
GRIN_W, GRIN_UP, GRIN_THICK = 0.23, 0.07, 0.029   # R3-14: lower and a little narrower, clear of the far eye at 3/4
# (R4-12, round 5: the stroke 0.029, was 0.021, so the grin is 2 px dark at 64 px)

# --------------------------------------------------------------------------
# Colour presets (the manifest's option is written from these). Each is one
# painted body texture; every preset has the same parts and bones.

EYE = "#0E0C12"                   # the family's near-black for the eyes and the mouth
PINK = "#FF7D92"                  # tongue and blush


def preset(id_, name, body, belly, gills, fringe, fin, eye=EYE, top=None, under=0.84, muzzle=None, note=""):
    """A colour preset: body, a belly (None: a soft lighter tint of the
    body, R2-10), gills clearly deeper than the body, a lighter fringe on
    them and a fin a shade deeper; top: a colour the top of the head fades
    to (pale presets: so the light does not wash it out); under: how much
    darker the underside of the head and body is, or the shadow's colour;
    muzzle: a paler soft patch round the eyes and the mouth (dark presets)."""
    colours = {"body": body, "belly": belly or P.mix(body, "#FFFFFF", BELLY_TINT), "gills": gills,
               "fringe": fringe, "fin": fin, "eye": eye, "top": top, "muzzle": muzzle,
               "under": under if isinstance(under, str) else P.darker(body, under)}
    return dict(id=id_, name=name, note=note, show=[], colours=colours, wing_alpha=1.0, shapes={})


BELLY_TINT = 0.4                  # the belly: the body this far towards white (lighter, never white)

KINDS = [
    preset("pink", "Pink", "#F4AEC4", None, "#E4406F", "#EE7096", "#EB8FAA", top="#EC9DB6", under=0.87,
           note="Leucistic: soft pastel pink, a lighter belly, deeper pink gills and fin, a rosier top."),
    preset("wild", "Wild", "#94724F", "#C2A47E", "#5C5A2C", "#857C42", "#7D5E40", eye="#1A1512", under=0.86,
           note="Warm brown with olive gills and a sandy belly."),
    # R4-05: a light butter gold with a cream belly, not a heavy mustard
    preset("gold", "Gold", "#FFD877", "#FFEFC2", "#FF9A3C", "#FFBA6A", "#F5BE58", top="#F8C85C", under=0.88,
           note="Light butter gold with a cream belly and orange gills."),
    # R4-05: very pale, nearly white, with a cool blue shadow so the form
    # still shows, cyan gills fringed in pink
    preset("cyan", "Cyan", "#E9F6FA", "#F7FCFD", "#45C6E0", "#F08AAE", "#B4E0EC", top="#CBE8F1",
           under="#A9D2E0", note="Very pale, nearly white, with cyan gills fringed in pink."),
    preset("blue", "Blue", "#4A68DA", "#7C94EC", "#FF8420", "#FFB04E", "#3550C2", eye="#121630", under=0.86,
           note="The rare one: deep blue with orange gills."),
    preset("lavender", "Lavender", "#B39AEC", None, "#7440D8", "#9B72EA", "#9276E0", top="#9C80E2",
           note="Soft lilac with violet gills."),
    preset("mint", "Mint", "#8ED8B7", None, "#FF6450", "#FF8E78", "#62C29C", top="#6CC4A0",
           note="Pale mint with coral gills."),
    # near-white, so its shading is a warm rosy shadow, not grey
    preset("albino", "Albino", "#F4E2DA", "#FAF0EA", "#DE2848", "#EC5672", "#F2B6C0", eye="#561424",
           top="#EACABF", under="#D8A99E", note="White with a warm blush, red gills and deep red eyes."),
    # charcoal: a lighter top and a deeper underside, so the form shows; a
    # paler muzzle round the eyes and the mouth keeps the face readable at
    # 64 px (R4-05, as the dark bee kinds' face patch)
    # (round 5: the body lifted to a mid slate and the muzzle made clearly
    # paler with a firmer edge, as the face still sank into the slate)
    preset("melanoid", "Melanoid", "#7A748C", "#8A849B", "#9C90B8", "#B3A8CB", "#5E5770", eye="#110F15",
           top="#8A839E", under=0.72, muzzle="#B2ACC0",
           note="Soft charcoal all over with a paler muzzle, gills a shade lighter."),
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
# both at the family's roughness, 0.6 (R2-15)
MATERIAL_INPUTS = {}

RENDER_SHADOW_JITTER = True
RENDER_FULL = dict(target=(0, 0, 0.42), dist=3.9, el=8, lens=60)
RENDER_HEAD = dict(target=(0, -0.05, 0.57), dist=2.2, el=4, lens=70)

# springs for the VRM file: the gills and the tail's last three bones. The
# export adds an end node at each chain's tip (gill-top.L.end, tail.end), so
# every bone listed here swings (VRM never turns a chain's last joint). Clips
# key only each chain's root (gill-*.1, tail.2) and tail.1; the springs
# carry the rest.
SPRINGS = ([dict(name=f"gill-{g}.{s}", bones=[f"gill-{g}.{s}.1", f"gill-{g}.{s}.2"], stiffness=0.9, drag=0.45,
                 gravity=0.1, radius=0.012)
            for g, *_ in GILLS for s in ("L", "R")]
           + [dict(name="tail", bones=["tail.2", "tail.3", "tail.4"], stiffness=2.0, drag=0.6, radius=0.02)])

# --------------------------------------------------------------------------
# The body texture: its layout, and the painter


def body_atlas():
    return U.Atlas((512, 512), {
        "head": (0, 256, 512, 256), "body": (0, 0, 256, 256),
        "arm": (256, 128, 128, 128), "leg": (384, 128, 64, 128), "foot": (448, 128, 64, 64),
        "hand": (448, 192, 64, 64), "tail": (256, 0, 128, 128), "gill": (384, 64, 64, 64),
        "fringe": (448, 64, 64, 64),
    }, pad=2)


ATLAS = body_atlas()

# the belly, in the body box's own terms: centred at the front (u 0.5), at
# BELLY_T of the body's height, BELLY_U turns round and BELLY_H high (half
# sizes), with a soft edge BELLY_SOFT wide (R1-09)
BELLY_T, BELLY_U, BELLY_H, BELLY_SOFT = 0.34, 0.15, 0.27, 0.45
# the muzzle patch (R4-05): pitch of its middle, half width and half height
# and the soft edge, degrees on the head: round both eyes and the mouth
MUZZLE = (-10.0, 46.0, 25.0, 6.0)


def paint(texdir):
    """One body texture per colour preset, and the face atlas (per preset:
    the albino's eyes are red); each preset's `textures` names them."""
    head = head_surface()
    for k in KINDS:
        c = k["colours"]
        face_png, _ = P.face_atlas({"dark": c["eye"], "light": "#FFFFFF", "tongue": PINK, "blush": PINK,
                                    "mouth": c["eye"]}, os.path.join(texdir, f"face-{k['id']}.png"))
        cv = P.Canvas(ATLAS, background=c["body"])
        for b in ("head", "body", "arm", "leg", "foot", "hand", "tail"):
            cv.fill(b, c["body"])
        cv.fill("gill", c["gills"])
        cv.fill("fringe", c["fringe"])
        # the head: darker towards the underside, and on pale presets the top
        # fades to a deeper tone, so the key light does not wash it white.
        # Both stay clear of the eyes' band (the lids take the colour there).
        # The underside shading is gentle and starts well below the face, so
        # no dark band rings the head's base (R2-10).
        Y, Pt = cv.head_grid("head")
        cv.over("head", c["under"], 0.5 * T.smoothstep(-38.0, -88.0, Pt))
        if c["top"]:
            cv.over("head", c["top"], T.smoothstep(14.0, 70.0, Pt))
        if c["muzzle"]:
            cv.patch("head", 0, MUZZLE[0], MUZZLE[1], MUZZLE[2], c["muzzle"], soft=MUZZLE[3])
        # the blush, a soft tint on each cheek (no see-through face material)
        for s in (1, -1):
            yaw = s * (FACE.eye_x + FACE.blush_at[0])
            pitch = FACE.eye_y + FACE.blush_at[1]
            q = head.surface(Vector((math.sin(math.radians(yaw)) * math.cos(math.radians(pitch)),
                                     math.sin(math.radians(pitch)),
                                     math.cos(math.radians(yaw)) * math.cos(math.radians(pitch)))))
            r = math.degrees(FACE.blush_r * FACE.eye_s / (q - head.c).length)
            cv.tint("head", yaw, pitch, r, PINK, 0.5, sy=FACE.blush_sy)
        # the body: the belly a soft lighter oval at the front (u 0.5 is the
        # front) with a wide feathered edge, the bottom gently darker
        X, Yb = cv.grid("body")
        d = np.hypot((X - 0.5) / BELLY_U, (Yb - BELLY_T) / BELLY_H)
        cv.over("body", c["belly"], 0.9 * T.smoothstep(1.0 + BELLY_SOFT / 2, 1.0 - BELLY_SOFT / 2, d))
        cv.over("body", c["under"], 0.45 * T.smoothstep(0.22, 0.0, Yb))
        # the tail (straightened: u along it, v the height off its centre
        # line): the body's colour over the tail's own flanks, softly into
        # the fin's colour on the crests, deepening towards their edges, and
        # the underside a little darker like the body's
        Xt, Yt = cv.grid("tail")
        prof = [tail_profile(s) for s in Xt[0]]
        hb = np.array([p["hb"] for p in prof])[None, :]
        top = np.array([p["top"] for p in prof])[None, :]
        bot = np.array([p["bot"] for p in prof])[None, :]
        y = TAIL_V[0] + Yt * (TAIL_V[1] - TAIL_V[0])
        lim = np.where(y >= 0, top, bot)
        # (R3-08: no dark rim; the membrane pales towards its rounded edge,
        # as a real fin is thinner and lighter there)
        fin = T.smoothstep(0.80, 1.45, np.abs(y) / np.maximum(hb, 1e-4))
        cv.over("tail", c["fin"], 0.85 * fin)
        cv.over("tail", P.mix(c["fin"], "#FFFFFF", 0.22), 0.6 * fin * T.smoothstep(0.6, 1.0, np.abs(y) / np.maximum(lim, 1e-4)))
        cv.over("tail", c["under"], 0.30 * T.smoothstep(-0.2, -1.0, y / np.maximum(hb, 1e-4)) * (1 - fin))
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


TAIL_SEG, TAIL_RING = 26, 30       # rows along the tail's sweep, vertices round each (R3-08: 30, so the crests' edges round off)


def tail_path():
    """The sweep's centre line: from deep in the rump through the bones'
    joints, a little past the last into the rounded tip."""
    P = [Vector(TAIL_ROOT)] + [Vector(p) for p in TAIL_PTS]
    d = (P[-1] - P[-2]).normalized()
    return P + [P[-1] + d * TAIL_TIP]


_TAIL = {}


def _tail_out():
    """The arc fraction along the sweep (as geom.sweep samples it) where the
    tail's centre line leaves the rump."""
    if not _TAIL:
        pts = G.catmull([tuple(p) for p in tail_path()], TAIL_SEG)
        L = [0.0]
        for i in range(1, len(pts)):
            L.append(L[-1] + (pts[i] - pts[i - 1]).length)
        i = next(i for i in range(1, len(pts)) if pts[i].z <= TAIL_OUT_Z)
        f = (pts[i - 1].z - TAIL_OUT_Z) / (pts[i - 1].z - pts[i].z)
        _TAIL["s_out"] = (L[i - 1] + f * (L[i] - L[i - 1])) / L[-1]
    return _TAIL["s_out"]


def tail_profile(s):
    """The tail's cross-section at arc fraction s of its sweep, kit units:
    hb the half-height and w the half-width of its round, flattened core;
    top and bot how far the fin crests reach above and below the centre line
    (top = hb where there is no crest); wf the crests' half-thickness. q is
    the share of the tail outside the body (0 where it leaves the rump).
    The dorsal crest is a low ridge from where the tail meets the rump,
    rising from about 10 % and tallest at 70 %; the ventral one rises from
    25 %; the whole section rounds off into the tip and closes inside the
    body."""
    s_out = _tail_out()
    q = (s - s_out) / (1 - s_out)
    qc = min(1.0, max(0.0, q))
    hb = 0.24 - 0.17 * qc ** 0.85
    w = hb * (0.86 - 0.16 * qc)
    # the crest's low ridge starts where the tail's top meets the rump (the
    # rump is too steep there for a ridge further up the back to lie on it);
    # along the tail it keeps the top line level while the core tapers, so
    # the crest grows out of the root, and then lifts it to its height at 70 %
    ridge = 0.045 * G.smoothstep((q + 0.22) / 0.2)
    if q < 0:
        ft = ridge
    else:
        top_t = (0.285 + 0.075 * G.smoothstep((q - 0.1) / 0.6)) * (1 - 0.32 * G.smoothstep((q - 0.68) / 0.32))
        ft = max(0.045, top_t - hb)
    fb = 0.11 * G.smoothstep((q - 0.25) / 0.45) * (1 - 0.3 * G.smoothstep((q - 0.7) / 0.3))
    k = 1.0
    if q > 0.86:   # the rounded tip
        k = math.sqrt(max(0.0, 1 - ((q - 0.86) / 0.14) ** 2))
    k *= math.sqrt(G.smoothstep(s / 0.05))   # closed deep in the rump
    hb, w, ft, fb = hb * k, w * k, ft * k, fb * k
    # the crests are a soft plush membrane, thicker where they meet the body
    # and towards the root, thinning gradually to a rounded edge (R3-08)
    # (the ridge on the rump keeps its old thickness: it lies close to the
    # back when the spine bends forward)
    # (round 5: fuller out on the tail, so from behind the fin is a soft
    # wedge with a rounded bead at its edge, not a flat paddle)
    wf = 0.040 + 0.015 * (1 - G.smoothstep((q + 0.1) / 0.5)) + 0.026 * G.smoothstep((q - 0.05) / 0.25)
    return dict(q=q, hb=hb, w=w, top=hb + ft, bot=hb + fb, wf=min(wf, (0.8 + 0.12 * G.smoothstep((q - 0.05) / 0.25)) * w))


def _tail_contour(p, ring):
    """ring points (side, up) round one cross-section, clockwise from the
    side at the centre line's height, spaced evenly along the outline:
    the round core, the crests above and below fused to it by a soft fillet,
    their edges rounded."""
    hb, w, top, bot, wf = p["hb"], p["w"], p["top"], p["bot"], p["wf"]
    if hb < 1e-5:
        return [(0.0, 0.0)] * ring

    def half(y):
        lim = top if y >= 0 else bot
        if abs(y) >= lim:
            return 0.0
        body = w * math.sqrt(max(0.0, 1 - (y / hb) ** 2)) if abs(y) < hb else 0.0
        if lim <= hb * 1.02:
            return body
        # a wedge that thins towards its edge and rounds off there (R3-08:
        # no flat plate of even thickness, which read as a hard-edged shell)
        # The ridge on the rump keeps the fuller section it had, so it
        # meets the back as before.
        e = max(0.0, 1 - (y / lim) ** 2)
        k_w = G.smoothstep(p["q"] / 0.3)
        fin = wf * ((1 - k_w) * e ** 0.3 + k_w * (0.5 * math.sqrt(e) + 0.5 * e))
        kk = 0.07 * min(1.0, (lim - abs(y)) / 0.06)
        h = min(1.0, max(0.0, 0.5 + 0.5 * (body - fin) / kk)) if kk > 0 else float(body > fin)
        return fin + (body - fin) * h + kk * h * (1 - h)

    def run(y0, y1, cnt, sign):
        """cnt points from height y0 (included) towards y1 (excluded) along
        one side, evenly by arc length."""
        n = 40
        poly = [(sign * half(y), y) for y in (y0 + (y1 - y0) * j / n for j in range(n + 1))]
        L = [0.0]
        for a, b in zip(poly[:-1], poly[1:]):
            L.append(L[-1] + math.dist(a, b))
        pts, j = [], 0
        for i in range(cnt):
            t = L[-1] * i / cnt
            while j < len(L) - 2 and L[j + 1] < t:
                j += 1
            f = (t - L[j]) / max(1e-12, L[j + 1] - L[j])
            pts.append((poly[j][0] + (poly[j + 1][0] - poly[j][0]) * f, poly[j][1] + (poly[j + 1][1] - poly[j][1]) * f))
        return pts

    # four quarters with a fixed number of vertices each, split again at the
    # fillet between the core and the crest: the crests' edges, the sides at
    # the centre line and the fillets are always the same vertices, so no
    # face of the sweep runs diagonally from the core onto a crest
    split = 0.9
    n_up = (ring + 2) // 4
    n_dn = ring // 2 - n_up
    cu, cd = (n_up + 1) // 2, (n_dn + 1) // 2      # vertices on the core, the rest on the crest
    ut, dt = max(top, hb * split * 1.001), max(bot, hb * split * 1.001)
    out = run(0.0, hb * split, cu, 1) + run(hb * split, ut, n_up - cu, 1)
    out += run(ut, hb * split, n_up - cu, -1) + run(hb * split, 0.0, cu, -1)
    out += run(0.0, -hb * split, cd, -1) + run(-hb * split, -dt, n_dn - cd, -1)
    out += run(-dt, -hb * split, n_dn - cd, 1) + run(-hb * split, 0.0, cd, 1)
    # clockwise in (side, up): with geom.sweep's frame that winds the faces
    # outwards, so the mesh is not flipped when it is made (a flip reverses
    # each face's corners and would leave its UVs on the wrong corners)
    return [out[0]] + out[:0:-1]


def _tail_v_range():
    ps = [tail_profile(i / 200) for i in range(201)]
    return (-max(p["bot"] for p in ps) - 0.01, max(p["top"] for p in ps) + 0.01)


# --------------------------------------------------------------------------
# Skeleton


# the centre line: hips, spine, chest, neck and the head's pivot, which sits
# at the head's base a little behind its middle, so the head tips back on
# the body rather than into it
NECK_CHAIN = [(0, 0.42, 0), (0, 0.60, 0), (0, 0.80, 0), (0, 1.12, 0), (0, 1.24, 0)]
HEAD_PIVOT = (0, 1.26, -0.06)     # not joined to the neck: VRM wants the neck and head upright
UP = (0, 1, 0)                    # the bend axis of the gills (swing) and the tail (swish), kit


def bones():
    hx = HIP[0]
    b = [
        Bone("hips", NECK_CHAIN[0], NECK_CHAIN[1]),
        Bone("spine", NECK_CHAIN[1], NECK_CHAIN[2], "hips"),
        Bone("chest", NECK_CHAIN[2], NECK_CHAIN[3], "spine"),
        Bone("neck", NECK_CHAIN[3], NECK_CHAIN[4], "chest"),
        Bone("head", HEAD_PIVOT, (0, HEAD_C[1] + HEAD_R[1], HEAD_PIVOT[2]), "neck"),
        Bone("shoulder.L", (SHOULDER_IN, ARM_Y, 0), (SHOULDER_X, ARM_Y, 0), "chest"),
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


_PROFILE = None


def _profile():
    """The body's profile sampled along a smooth curve through BODY_PROFILE."""
    global _PROFILE
    if _PROFILE is None:
        pts = G.catmull([(r, y, 0.0) for r, y in BODY_PROFILE], 240)
        _PROFILE = [(max(0.0, p.x), p.y) for p in pts]
        _PROFILE[0] = BODY_PROFILE[0]
        _PROFILE[-1] = BODY_PROFILE[-1]
    return _PROFILE


def _profile_at(t):
    P = _profile()
    s = min(1.0, max(0.0, t)) * (len(P) - 1)
    i = min(int(s), len(P) - 2)
    k = s - i
    return tuple(P[i][j] + (P[i + 1][j] - P[i][j]) * k for j in (0, 1))


def body_radius(t):
    return _profile_at(t)[0]


def body_height(t):
    return _profile_at(t)[1]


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
    v, f = G.tube([inner] + pts, lambda q: 0.05 - 0.012 * q, ring=7, seg=8, cap_rings=2)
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
            v, f = G.ellipsoid((0, 0, 0), (0.04 * sz, 0.095 * sz, 0.034), nu=4, nv=3)   # R5-03: 4 sides, a leaf
            v = [tuple(root + M @ (loc + R @ Vector(x))) for x in v]
            p.add(v, f, "body", face_uvs=U.point(f, fringe))
    v, f = G.ellipsoid((0, 0, 0), (0.07, 0.07, 0.064), nu=6, nv=4)
    tip = root + M @ curve[-1]
    p.add([tuple(tip + M @ Vector(x)) for x in v], f, "body", face_uvs=U.point(f, fringe))
    return p


def tail_part():
    """The tail (R3-08): one sweep whose cross-section is the flattened core
    with both fin crests fused to it (tail_profile, _tail_contour). Its UVs
    are the tail straightened: u along the sweep, v the height off the centre
    line (both sides share the texels), so the painter knows core from crest."""
    p = G.Part("tail", group="always")
    cache, rec = {}, []

    def sec(s, a):
        if s not in cache:
            cache[s] = _tail_contour(tail_profile(s), TAIL_RING)
        x, y = cache[s][round(a / G.TAU * TAIL_RING) % TAIL_RING]
        rec.append((s, y))
        return x, y
    v, f = G.sweep(tail_path(), sec, ring=TAIL_RING, seg=TAIL_SEG)
    box = ATLAS.box("tail")
    uv = [U._to_box(s, (y - TAIL_V[0]) / (TAIL_V[1] - TAIL_V[0]), box) for s, y in rec]
    p.add(v, f, "body", face_uvs=[tuple(uv[i] for i in face) for face in f])
    return p


TAIL_V = _tail_v_range()            # the tail's UV v: heights off its centre line, kit units


ARM_SHOULDER_Q = (SHOULDER_X - 0.30) / (WRIST_X + 0.02 - 0.30)   # the joint along the arm's tube


def arm_radius(q):
    """The family's arm taper (family.arm_taper, R2-09) at the axolotl's
    thickness (R2-03): q = 0 at the root inside the body, 1 at the wrist.
    From the shoulder joint out it is full round the upper arm, tapering
    with a slight forearm swell to a wrist a little thinner than the
    rounder mitten. Inside the body the root slims (no bulge), so the top
    of the shoulder stays clear of the broad head when it tilts."""
    if q < ARM_SHOULDER_Q:
        return ARM_R[0] * (0.80 + 0.20 * G.smoothstep(q / ARM_SHOULDER_Q))
    return family.arm_taper((q - ARM_SHOULDER_Q) / (1 - ARM_SHOULDER_Q), upper=ARM_R[0], wrist=ARM_R[1], swell=0.005)


def build_parts():
    Ps = []
    head = head_surface()

    p = G.Part("head", bone="head", group="always")
    v, f = G.star_surface(HEAD_C, HEAD_GAUGE, nu=36, nv=20)
    p.add(v, f, "body", face_uvs=U.spherical(v, f, ATLAS.box("head"), HEAD_C))
    Ps.append(p)

    p = G.Part("body", group="always")
    v, f = G.lathe(body_radius, body_height, depth=BODY_D, nu=32, vs=BODY_ROWS)
    p.add(v, f, "body", face_uvs=U.cylindrical(v, f, ATLAS.box("body"), v_range=(BODY_Y0, BODY_TOP), depth=BODY_D))
    Ps.append(p)

    face = F.build_face(head, FACE, dict(dark="face-dark", light="face-light", tongue="tongue", mouth="face-mouth",
                                         lid="lid"), mouth_fn=mouth_shapes)
    at = P.face_atlas_layout()
    # the face's parts on their atlas cells; the mood lids in the body
    # texture, each corner at the head's own colour under it (R2-02)
    on_head = U.OnHead(ATLAS.box("head"), HEAD_C)
    U.by_material(face, {"face-dark": at.cell("dark"), "face-light": at.cell("light"),
                         "tongue": at.cell("tongue"), "face-mouth": at.cell("mouth"),
                         "lid.L": on_head, "lid.R": on_head}, "face")
    face.info["group"] = "always"
    Ps.append(face)

    for s, side in ((1, "L"), (-1, "R")):
        p = G.Part(f"arm.{side}", group="always")
        path = [(s * 0.30, ARM_Y - 0.02, 0), (s * SHOULDER_X, ARM_Y, 0), (s * ELBOW_X, ARM_Y, 0),
                (s * (WRIST_X + 0.02), ARM_Y, 0)]
        v, f = G.tube(path, arm_radius, ring=12, seg=10, cap_rings=3)
        p.add(v, f, "body", face_uvs=U.tube(v, f, ATLAS.box("arm"), path, ref=(0, 1, 0)))
        Ps.append(p)
        p = G.Part(f"hand.{side}", bone=f"hand.{side}", group="always")
        v, f = family.hand((s * WRIST_X, ARM_Y, 0), (s, 0, 0), (0, 0, 1), size=HAND_SIZE, nu=14, nv=10)   # R5-02: nv 10, a rounder pointing finger
        p.add(v, f, "body", face_uvs=U.spherical(v, f, ATLAS.box("hand"), (s * (WRIST_X + 0.15), ARM_Y, 0)))
        Ps.append(p)
        p = G.Part(f"leg.{side}", group="always")
        path = [(s * HIP[0], HIP[1] + 0.06, 0), (s * KNEE[0], KNEE[1], 0), (s * ANKLE[0], ANKLE[1] + 0.04, 0)]
        v, f = G.tube(path, LEG_R, ring=10, seg=6, cap_rings=2)
        p.add(v, f, "body", face_uvs=U.tube(v, f, ATLAS.box("leg"), path))
        Ps.append(p)
        p = G.Part(f"foot.{side}", bone=f"foot.{side}", group="always")
        c = (s * FOOT_C[0], FOOT_C[1], FOOT_C[2])
        v, f = G.ellipsoid(c, FOOT_R, nu=12, nv=8)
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


GRIN_BOOST = 0.5                 # R4-12: the stroke this much thicker at its middle than face.arc's, easing to the corners


def grin(w, up, thick, mid=0.0, boost=GRIN_BOOST):
    """A closed smile: a stroke along an arc w half-wide, its corners up
    above its middle (face.arc, a U), thickened towards its middle by
    boost so it holds at 64 px (R4-12)."""
    a = 2 * math.atan2(up, w)            # half the arc's angle
    R = w / math.sin(a)
    base = F.arc(R, 2 * a, thick, mid, up=False)
    centre = F.arc(R, 2 * a, 0.0, mid, up=False)

    def fn(u, v):
        x, y = base(u, v)
        cx, cy = centre(u, v)
        k = 1 + boost * (1 - u * u)
        return cx + (x - cx) * k, cy + (y - cy) * k
    return fn


def mouth_shapes(spec):
    """The axolotl's mouth (R2-03): at rest a wide, gentle closed grin
    across most of the distance between the eyes; the family's open shapes
    (speech, the moods) MOUTH_WIDE times wider, so they open out of the
    grin. relaxed is a softer, slightly narrower grin."""
    shapes, tongue, hide_lift = F.mouth_shapes(spec)
    shapes = {k: _wider(fn, MOUTH_WIDE) for k, fn in shapes.items()}
    out = {}
    for k, t in tongue.items():
        (cx, cy, on), d = t
        out[k] = ((cx * MOUTH_WIDE, cy, on), None if d is None else dict(d, rx=d["rx"] * MOUTH_WIDE))
    shapes["neutral"] = grin(GRIN_W, GRIN_UP, GRIN_THICK)
    out["neutral"] = ((0.0, 0.0, 0.0), None)
    shapes["relaxed"] = grin(GRIN_W * 0.9, GRIN_UP * 0.8, GRIN_THICK, mid=-0.005)
    out["relaxed"] = ((0.0, -0.005, 0.0), None)
    return shapes, out, hide_lift


# --------------------------------------------------------------------------
# Skinning


def skin_rules():
    # the body's top, hidden in the head, follows the head: the head turns
    # and nods on a soft neck instead of cutting through the body (R1-24)
    # (fully on the head above the blend, just under the head's lowest point)
    body_chain = dict(points=NECK_CHAIN[:3] + [(0, 1.05, 0), (0, 1.155, 0), (0, 1.50, 0)],
                      bones=["hips", "spine", "chest", "neck", "head"], blend=0.05)
    R = {"body": body_chain}
    for s, side in ((1, "L"), (-1, "R")):
        R[f"arm.{side}"] = dict(points=[(s * SHOULDER_IN, ARM_Y, 0), (s * SHOULDER_X, ARM_Y, 0), (s * ELBOW_X, ARM_Y, 0),
                                        (s * WRIST_X, ARM_Y, 0)],
                                bones=[f"shoulder.{side}", f"upperArm.{side}", f"lowerArm.{side}"], blend=0.10)
        R[f"leg.{side}"] = dict(points=[(s * HIP[0], HIP[1], 0), (s * KNEE[0], KNEE[1], 0), (s * ANKLE[0], ANKLE[1], 0)],
                                bones=[f"upperLeg.{side}", f"lowerLeg.{side}"], blend=0.05,
                                parent="hips", parent_blend=0.05)
        for g in GILLS:
            R[f"gill-{g[0]}.{side}"] = dict(points=gill_points(s, g),
                                            bones=[f"gill-{g[0]}.{side}.1", f"gill-{g[0]}.{side}.2"],
                                            blend=0.09, parent="head", parent_blend=0.05)
    R["tail"] = dict(points=TAIL_PTS, bones=["tail.1", "tail.2", "tail.3", "tail.4"], blend=0.1,
                     parent="hips", parent_blend=0.15)
    return R


# --------------------------------------------------------------------------
# Joint limits (degrees, rest-space axes as in figures/README.md), each axis
# alone, found with the validator; LIMITS_COMBINED are safe in any mix
# (validate.py's combined pass). Both go into the manifest.

LIMITS = {
    "spine": {"x": (-10, 10), "y": (-6, 6), "z": (-6, 6)},
    "chest": {"x": (-12, 14), "y": (-5, 5), "z": (-5, 5)},   # a small side bend: the hanging arms lie close to the belly
    "neck": {"x": (-8, 10), "z": (-18, 18), "y": (-10, 10)},
    "head": {"x": (-24, 20), "z": (-45, 45), "y": (-12, 12)},
    "shoulder.LR": {"y": (-30, 0), "z": (-16, 0)},
    "upperArm.LR": {"y": (-46, 46), "z": (-62, 50)},
    "lowerArm.LR": {"z": (-52, 0), "y": (-75, 0)},
    "upperLeg.LR": {"x": (-24, 24)},
    "lowerLeg.LR": {"x": (0, 40)},
    "gill-top.LR.1": {"lx": (-42, 24), "lz": (-26, 24)},
    "gill-mid.LR.1": {"lx": (-42, 24), "lz": (-10, 14)},
    "gill-low.LR.1": {"lx": (-42, 24), "lz": (-14, 30)},
    "tail.1": {"lx": (-20, 20), "lz": (-8, 20)},
    "tail.2": {"lx": (-30, 30), "lz": (-16, 30)},
}
LIMITS_COMBINED = {
    "spine": {"x": (-10, 10), "y": (-6, 6), "z": (-6, 6)},
    "chest": {"x": (-12, 14), "y": (-4, 4), "z": (-5, 5)},
    "neck": {"x": (-4, 0), "z": (-3, 3), "y": (-4, 4)},
    "head": {"x": (-20, 4), "z": (-36, 36), "y": (-8, 8)},
    "shoulder.LR": {"y": (-10, 0), "z": (-16, 0)},
    "upperArm.LR": {"y": (-12, 46), "z": (-20, 12)},
    "lowerArm.LR": {"z": (-16, 0), "y": (-12, 0)},
    "upperLeg.LR": {"x": (-24, 10)},
    "lowerLeg.LR": {"x": (0, 30)},
    "gill-top.LR.1": {"lx": (-42, 24), "lz": (-24, 24)},
    "gill-mid.LR.1": {"lx": (-42, 24), "lz": (-10, 14)},
    "gill-low.LR.1": {"lx": (-42, 24), "lz": (-14, 26)},
    "tail.1": {"lx": (-18, 18), "lz": (-14, 14)},
    "tail.2": {"lx": (-24, 24), "lz": (-24, 24)},
}

# --------------------------------------------------------------------------
# Poses and clips. A pose is {bone: [(axis, degrees), ...]}; '.LR' mirrors.

# The gills and the tail turn about their own axes (rig.chain gives each
# chain one roll, its local x on the bend axis), so the manifest names a
# letter for each: a gill swings forward (-) and back (+) about lx and
# spreads about lz (top -: up, low +: down); the tail turns to the figure's
# right (+) about lx and lifts about -lz.
SWING, SPREAD = "lx", "lz"
TURN, LIFT = "lx", "lz"

ARM_DOWN, ARM_FWD, ELBOW_REST = 44, -10, -12

# the arms at rest: hanging down and a little forward beside the belly, the
# elbow softly bent, the mittens about the hip line
# (the forward lean is the shoulder's, so the upper arm's own turn at rest
# is a plain lowering, the end of its declared range)
ARM_REST = {"shoulder.L": [("z", ARM_FWD)], "upperArm.L": [("y", ARM_DOWN)], "lowerArm.L": [("z", ELBOW_REST)]}
ARMS_DOWN_L = ARM_REST
STAND = {k.replace(".L", ".LR"): v for k, v in ARM_REST.items()}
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
# fanned forward and spread wide at 1, the middle gill lifting a little
# (R3-09: the flare reads from the front and at three-quarter), laid back
# and closed up at -1. The clip overshoots to GILL_OVERSHOOT, inside the limits.
GILL_FLARE = dict(forward=-36, back=24, spread=23, spread_low=26, mid=-8, close=0.5)
GILL_OVERSHOOT = 1.12


def gills(amount=0.0, sway=None, t=0.0):
    """Gill pose on each chain's root (the springs carry the tips): amount 1
    flares them (fanned forward and spread), -1 lays them back and together.
    sway adds a slow wave, the three gills a little apart."""
    p = {}
    F_ = GILL_FLARE
    spread = {"top": -F_["spread"], "mid": F_["mid"], "low": F_["spread_low"]}
    for i, g in enumerate(GILL_NAMES):
        a = amount
        z = F_["forward"] * a if a > 0 else -F_["back"] * a
        y = spread[g] * a if a > 0 else (spread[g] * F_["close"] * a if g != "mid" else 0.0)
        turns = [(SWING, z), (SPREAD, y)]
        if sway:
            ph = t * G.TAU + i * 0.9
            turns += [(SWING, sway * math.sin(ph)), (SPREAD, 0.5 * sway * math.sin(ph + 0.4))]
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
        p[f"tail.{i + 1}"] = [(TURN, z + curl), (LIFT, -lift * (0.6 + 0.2 * i))]  # -lz raises the tail
    return p


# The gestures below were found by a search over the arm's turns that keeps
# the forearm and the hand clear of the head, the gills and the body (a
# hand may graze the head), within the single-axis limits. The arms are
# short (R2-03) and the broad head sits low over the shoulders: the upper
# arm meets the head's underside past 46 degrees up, the shoulder past 30,
# so the reach comes from a lean of the spine and chest away from the arm.
# the wave (R3-04): the body leans away from the raised arm (spine 6, chest
# 5), which lifts the shoulder and moves the head aside, so the arm
# rises out and up nearly straight and the mitten stands beside the head at
# eye height, clear of its outline from the front; the head tilts with the
# lean, and the free arm swings out a little over the leaning belly
WAVE_L = {"shoulder.L": [("z", 0), ("y", -20)], "upperArm.L": [("y", -20), ("z", 8)],
          "lowerArm.L": [("y", 0), ("z", 0)], "hand.L": [("y", 0)]}
WAVE_SWING = dict(fore=8, hand=20, depth=6)   # degrees each way round WAVE_L: forearm and hand wag, forearm sway
WAVE_BODY = {"spine": [("y", 6)], "chest": [("y", 5)], "neck": [("y", 2)], "head": [("y", 4), ("z", -6)]}  # right hand up
WAVE_FREE_L = {"shoulder.L": [("z", ARM_FWD)], "upperArm.L": [("y", ARM_DOWN - 12)], "lowerArm.L": [("z", ELBOW_REST)]}
# think (R3-04): the mitten on the lower cheek beside the grin's corner, the
# upper arm forward and the forearm folded up; the body leans into the hand
# (spine 3) and the head tilts into it a little more (9 degrees in all). The
# grin's corner itself is out of the arm's reach (it is 0.9 kit from the
# shoulder, the arm and hand 0.63), and tilting the head further towards
# the raised shoulder brings the head's underside onto it.
THINK_L = {"shoulder.L": [("z", -8), ("y", 0)], "upperArm.L": [("y", -36), ("z", -15)],
           "lowerArm.L": [("z", -50), ("y", 0)], "hand.L": [("y", -10)]}
THINK_BODY = {"spine": [("x", 3), ("y", -3)], "chest": [("x", 5)], "neck": [("y", -2)],
              "head": [("y", -4), ("z", -8)]}   # right hand up
# pointing forward, at the viewer (R4-04): the arm straight out at shoulder
# height towards the camera, a little outward so the fist sits at the
# body's edge from the front, the elbow nearly straight, the pointing mitten
# (family.HAND_POINT); the chest turns the shoulder forward and leans in,
# and the head turns back so the face stays square to the viewer, level
# with a small nod (common.gesture, face_viewer)
POINT_FWD_L = {"shoulder.L": [("z", -12)], "upperArm.L": [("y", -6), ("z", -56)],
               "lowerArm.L": [("z", -4)], "hand.L": [("y", 0)]}
POINT_FORWARD = GS.point_forward(POINT_FWD_L, turn=8, lean=4, nod=3, tilt=0, face_viewer=True)
POINT_SIDE_L = {"upperArm.L": [("y", 8), ("z", -15)], "lowerArm.L": [("z", -4)]}
# both hands resting on the tummy (the arms are too short to meet in front)
HANDS_L = {"shoulder.L": [("z", -16)], "upperArm.L": [("y", 20), ("z", -55)], "lowerArm.L": [("z", -30), ("y", -10)]}
HANDS_TOGETHER = {k.replace(".L", ".LR"): v for k, v in HANDS_L.items()}
# the assistant's reach: looking up at a card (head, neck and chest share
# it), pointing high, across the body and behind
LOOK_UP = {"head": [("x", -20)], "neck": [("x", -6)], "chest": [("x", -6)]}
# pointing high: the shoulder lifts, the arm rises nearly straight, and the
# spine, neck and head lean away so the hand passes beside the broad head
POINT_HIGH_L = {"shoulder.L": [("z", -8), ("y", -30)], "upperArm.L": [("y", -30), ("z", 0)], "lowerArm.L": [("y", 0)]}
LEAN_FROM_L = {"head": [("y", -10)], "neck": [("y", -6)], "spine": [("y", -6)]}
LEAN_FROM_R = {k: [(a, -d) for a, d in v] for k, v in LEAN_FROM_L.items()}
# pointing across (R3-05): the arm swung forward to its limit at the upper
# chest, a little raised and nearly straight, with the pointing mitten; the
# whole figure turns from the hips towards the target (the feet stay put)
# and the spine and chest turn on, so the arm's line runs across the front
# of the body and the head and eyes lead (common.gesture). The short arm
# cannot reach past the far side of the broad body from the front; the turn
# and the gaze carry it.
POINT_ACROSS_L = {"shoulder.L": [("z", -16), ("y", -8)], "upperArm.L": [("y", -10), ("z", -62)],
                  "lowerArm.L": [("z", -6)], "hand.L": [("y", 6)]}
POINT_ACROSS = GS.point_across(POINT_ACROSS_L, turn=8, lean=4, look=50, spine_share=0.4, hips=28)
POINT_BEHIND_L = {"shoulder.L": [("z", 0)], "upperArm.L": [("y", 10), ("z", 50)], "lowerArm.L": [("z", 0)]}
# both arms up and out (the stretch in wind-down), the hands beside the head
ARMS_UP = {"shoulder.LR": [("z", -10), ("y", -20)], "upperArm.LR": [("y", -20), ("z", 0)],
           "lowerArm.LR": [("z", 0), ("y", 0)]}


def REVIEW_POSES():
    """Poses for the assistant's reach, with the face each shows (iteration renders)."""
    return {
        "look-up": (merge(STAND, LOOK_UP), {"lookUp": 1.0}),
        "point-high": (STRESS["point-high-look"], GESTURE_FACE["point-high-look"]),
        "point-forward": (STRESS["point-forward"], GS.face_of(POINT_FORWARD)),
        "point-across": (STRESS["point-across"], GS.face_of(POINT_ACROSS)),
        "point-behind": (STRESS["point-behind"], GESTURE_FACE["point-behind"]),
        "wave": (merge(STRESS["wave"], gills(0.35)), {"smile": 0.85}),
        "think": (STRESS["think"], {"lookUp": 0.6, "lookRight": 0.25}),
        "elbow-max": (STRESS["elbow-max"], {}),
        "hands-together": (STRESS["hands-together"], {}),
    }


ease = A.ease


def wave(t):
    """The right hand raised beside the head, waving three times, the body
    leaning away from it and the free arm swinging out."""
    up = ease(t, 0.0, 0.2) * (1 - ease(t, 0.8, 1.0))
    sw = math.sin((t - 0.2) / 0.6 * 3 * G.TAU) if 0.2 < t < 0.8 else 0.0
    sw2 = math.sin((t - 0.2) / 0.6 * 3 * G.TAU + 1.2) if 0.2 < t < 0.8 else 0.0
    rest = right({**ARMS_DOWN_L, "shoulder.L": ARM_REST["shoulder.L"] + [("y", 0)], "hand.L": [("y", 0)]})
    p = blend_poses(rest, right(WAVE_L), up)
    W = WAVE_SWING
    p["lowerArm.R"] = p["lowerArm.R"] + mirror_turns([("y", -W["fore"] * (0.5 + 0.5 * sw) * up),
                                                      ("z", W["depth"] * sw2 * up)])
    p["hand.R"] = p.get("hand.R", []) + mirror_turns([("y", W["hand"] * sw * up)])
    p.update(blend_poses(ARMS_DOWN_L, WAVE_FREE_L, up))
    p.update(blend_poses({k: [(a, 0) for a, _ in v] for k, v in WAVE_BODY.items()}, WAVE_BODY, up))
    return merge(p, gills(0.35 * up), tail(swish=6 * up))


def _idle_parts(t):
    return merge(gills(0.0, sway=3.0, t=t), tail(swish=6.0, lag=0.8, t=t))


def _gill_ripple(u):
    """The idle's accent (R2-14): a slow ripple up the gills, low to top,
    each fanning forward and opening a little in turn, then settling."""
    p = {}
    for i, g in enumerate(("low", "mid", "top")):
        w = A.pulse((u - 0.18 * i) / 0.64)
        p[f"gill-{g}.LR.1"] = [(SWING, -12 * w), (SPREAD, {"top": -6, "mid": 0, "low": 6}[g] * w)]
    return p


def _tail_flick(u):
    """The idle's second accent: a quick flick of the tail's end, sent down it."""
    return {"tail.1": [(TURN, A.shiver(u, 1.0, 8))], "tail.2": [(TURN, A.shiver(max(0.0, u - 0.08) / 0.92, 1.0, 16))]}


# breathing, a weight shift from foot to foot, the head lagging; the gills
# sway and the tail swishes slowly; once a loop the gills ripple, and later
# the tail flicks
idle = A.Idle(STAND, HIP, ANKLE, cycle=120, chest=3.5, spine=2.0, shift=0.03, head=4.5, tilt=4.0, extra=_idle_parts,
              accents=[(0.22, 0.26, _gill_ripple), (0.70, 0.12, _tail_flick)])


def listen(t):
    return with_stand(merge({"chest": [("x", 7)], "spine": [("x", 4)], "head": [("y", 7), ("x", 5)],
                             "neck": [("x", 2)]}, gills(0.5), tail(lift=6, swish=-4)))


def think(t):
    """The mitten on the cheek, the body and head leaning into it, patting
    it now and then; the head bobs slowly."""
    a = math.sin(t * G.TAU)
    pat = max(0.0, math.sin(t * G.TAU * 3)) ** 2
    p = merge(ARMS_DOWN_L, right(THINK_L))
    p["hand.R"] = p.get("hand.R", []) + mirror_turns([("y", -3 * pat)])
    p["lowerArm.R"] = p["lowerArm.R"] + mirror_turns([("z", -2 * pat)])
    return merge(p, THINK_BODY, {"head": [("x", 1.0 * a)]}, gills(0.0, sway=2.5, t=t), tail(swish=-5 + 3 * a))


# asleep: crouched, the tail swung round the figure's right side (its root
# bones; the spring lays the rest down), so it shows from the front three-quarter view
ASLEEP_TAIL = {"tail.1": [(TURN, 30), (LIFT, 10)], "tail.2": [(TURN, 30), (LIFT, 4)]}


def asleep(t):
    """Dozing where it stands: knees soft, the hands on the tummy, the head
    nodded and tilted, breathing slowly; the gills laid back."""
    a = math.sin(t * G.TAU)
    return merge({
        "upperLeg.LR": [("x", -16)], "lowerLeg.LR": [("x", 30)], "foot.LR": [("x", -14)],
        "loc": {"hips": (0, -0.012, 0.012)},
        "chest": [("x", 6 + 1.5 * a)], "spine": [("x", 3)],
        "neck": [("x", 4)], "head": [("x", 12 + 1.5 * a), ("y", 8)],
    }, HANDS_TOGETHER, gills(-0.8), ASLEEP_TAIL, {"tail.2": [(TURN, 3 * a)]})


# the foot's underside, (forward, up) from the ankle at rest, for the walk
SOLE = [(FOOT_C[2] - ANKLE[2] + FOOT_R[2] * math.sin(a), FOOT_C[1] - ANKLE[1] - FOOT_R[1] * math.cos(a))
        for a in [math.radians(x) for x in range(-90, 91, 10)]]


# The waddle (R2-08, R3-10): a penguin's rock rather than a person's walk.
# The whole figure tips over the planted foot as one soft mass: the hips
# shift over it and the pelvis tips the same way (a negative hip_roll: the
# planted hip lowers, the swinging hip lifts, which carries the swinging
# foot clear of the belly), the chest leans on over it. The big head rides
# the rock a beat late and counter-tilts part of it back. The arms are
# held a little out; the one on the swinging side lifts out for balance and
# both dip and spring back with each landing. The tail swings wide against
# the rock in an S, and the gills and the tail droop on each landing and
# spring back after it, a beat behind the body.
WADDLE_ROLL, WADDLE_CHEST = 9.0, 3.0      # the upper body's rock over the planted foot: 12 degrees in all
WADDLE_SHIFT, WADDLE_HIP_ROLL = 0.05, -5.0  # 1.5 cm over the planted foot; the pelvis tips with the rock
WADDLE_HEAD = dict(follow=0.55, lag=0.55)  # the head's share of the rock (the rest counter-tilted) and its lag, radians
WADDLE_ARMS = dict(out=5.0, balance=9.0, dip=3.5, lag=0.07)   # degrees; lag in cycles after each landing
WADDLE_TAIL = dict(swing=(15.0, 21.0), wave=1.2, droop=(6.0, 9.0))   # tail.1, tail.2; wave: radians down the tail
WADDLE_GILLS = dict(droop=8.0, lag=0.09, flick=5.0)
WADDLE_SQUASH = 2.5                       # degrees the chest dips forward on each landing
_LAND = 0.035                             # the body's lowest point after each landing (the bounce's dip), cycles


def _walk_parts(t, state):
    """The waddle's own layer over anim.Walk (whose head counter-tilt is
    off here): the head's lagging rock, the arms out and balancing, the
    tail swinging wide in an S against the rock and drooping on each
    landing, the gills drooping a beat after each landing and flicking back
    at each push-off."""
    ph = G.TAU * (t - WALK.duty / 2)          # the rock's phase (anim.Walk): + over the left foot
    rock = WALK.sway + WALK.chest_counter     # the chest's roll in the world, degrees
    H = WADDLE_HEAD
    head = H["follow"] * rock * math.cos(ph - H["lag"]) - rock * math.cos(ph)
    # the landing's squash: the chest dips forward just after each contact
    # and the head nods after it (anim.Walk's head_bob), then both spring back
    land = math.cos(2 * G.TAU * (t - _LAND - 0.02))
    p = {"head": [("y", head)], "chest": [("x", WADDLE_SQUASH * land)]}
    # the arms: a little out, the swinging side's lifting out for balance,
    # both dipping just after each landing and springing back
    Aw = WADDLE_ARMS
    dip = math.cos(2 * G.TAU * (t - _LAND - Aw["lag"]))
    bal = math.cos(ph - 0.4)
    for side, s in (("L", 1), ("R", -1)):
        out = Aw["out"] + Aw["balance"] * (0.5 - 0.5 * s * bal) - Aw["dip"] * dip
        p[f"upperArm.{side}"] = [("y", -s * out)]
    # the tail: wide against the rock, the second bone behind the first (an
    # S), and a droop on each landing sent down it
    Tw = WADDLE_TAIL
    for i in range(2):
        sw = Tw["swing"][i] * math.cos(ph - Tw["wave"] * i)
        droop = Tw["droop"][i] * math.cos(2 * G.TAU * (t - _LAND - 0.06 - 0.05 * i))
        p[f"tail.{i + 1}"] = [(TURN, sw), (LIFT, droop)]
    # the gills: down a beat after each landing, up after it (top a little
    # later than low), flicked back at each push-off
    Gw = WADDLE_GILLS
    flick = WALK.push_off(t)
    for i, g in enumerate(("low", "mid", "top")):
        d = Gw["droop"] * math.cos(2 * G.TAU * (t - _LAND - Gw["lag"] - 0.025 * i))
        p[f"gill-{g}.LR.1"] = [(SWING, Gw["flick"] * flick), (SPREAD, d)]
    return p


# a waddle: short quick steps, the body rocking side to side over the
# planted foot, a bounce on each landing, the arms out
WALK = A.Walk(HIP, KNEE, ANKLE, SOLE, stride=0.36, cycle=24, duty=0.6, lift=0.045, bob=0.035, sway=WADDLE_ROLL,
              twist=4, arm=9, arms=ARM_REST, bounce=0.024, head_bob=5.0, arm_style="swing", lean=2.0,
              hip_shift=WADDLE_SHIFT, hip_roll=WADDLE_HIP_ROLL, chest_counter=WADDLE_CHEST, head_counter=0.0,
              head_tilt=0.0, narrow=-0.15, extra=_walk_parts)
walk = WALK


def wind_down(t):
    """A yawn and a stretch: arms up and out, the head tipped back through
    the yawn's hold (the shared clip face's yawn, 0.12 to 0.54 of the clip),
    then settle and droop a little."""
    up = ease(t, 0.05, 0.22) * (1 - ease(t, 0.52, 0.8))
    stretch = {**ARMS_UP,
               "chest": [("x", -5)], "spine": [("x", -3)], "head": [("x", -12)], "neck": [("x", -4)]}
    rest = {"upperArm.LR": ARM_REST["upperArm.L"], "lowerArm.LR": ARM_REST["lowerArm.L"] + [("y", 0)],
            "shoulder.LR": ARM_REST["shoulder.L"] + [("y", 0)],
            "chest": [("x", 0)], "spine": [("x", 0)], "head": [("x", 0)], "neck": [("x", 0)]}
    p = blend_poses(rest, stretch, up)
    settle = ease(t, 0.7, 1.0)
    p["head"] = p["head"] + [("x", 6 * settle)]
    return merge(p, gills(0.6 * up - 0.4 * settle), tail(lift=6 * up, swish=8 * up))


def nod(t):
    e = math.sin(t * G.TAU * 2) * math.sin(math.pi * t)
    return with_stand(merge({"head": [("x", 14 * max(0, e) - 4 * max(0, -e))], "neck": [("x", 4 * e)],
                             "chest": [("x", 1.5 * e)]},
                            {f"gill-{g}.LR.1": [(SPREAD, 4 * e)] for g in GILL_NAMES}))


def shake(t):
    e = math.sin(t * G.TAU * 2) * math.sin(math.pi * t)
    return with_stand(merge({"head": [("z", 26 * e)], "neck": [("z", 9 * e)]},
                            {f"gill-{g}.LR.1": [(SWING, -5 * e)] for g in GILL_NAMES}))


def flare_curve(t):
    """The gill flare's amount over the clip (R3-09): a quick squash back,
    a pop out past full spread, a settle in two small swings, a hold, then
    an easy return."""
    rise = ease(t, 0.08, 0.18)
    u = max(0.0, t - 0.18)
    settle = 1 + (GILL_OVERSHOOT - 1) * math.exp(-u / 0.05) * math.cos(u / 0.045 * math.pi)
    return (-0.15 * (1 - rise) * ease(t, 0.0, 0.08) + rise * settle) * (1 - ease(t, 0.65, 1.0))


def gill_flare(t):
    """The gills squash back, fan out wide and forward past their spread,
    settle, hold and fold back (driver gills-flare); the head lifts a little
    with the pop."""
    a = flare_curve(t)
    return with_stand(merge(gills(a), {"head": [("x", -3 * max(0.0, a))], "neck": [("x", -1 * max(0.0, a))]}))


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
    # surprised at the pop, turning into a smile as the gills settle
    "gill-flare": lambda t: {"surprised": 0.8 * ease(t, 0.04, 0.16) * (1 - ease(t, 0.28, 0.45)),
                             "smile": 0.85 * ease(t, 0.3, 0.45) * (1 - ease(t, 0.75, 1.0))},
}
FLOOR_FREE = []

# Stress poses for the clipping check: the gestures and the joint limits at their ends.
STRESS = {
    "arms-rest": dict(STAND),
    "arms-down": {"upperArm.LR": [("y", ARM_DOWN)], "lowerArm.LR": [("z", -4)]},
    "wave": merge(WAVE_FREE_L, right(WAVE_L), WAVE_BODY),
    # the wave's ends: the forearm bent in and the hand bent in, then both out
    "wave-in": merge(WAVE_FREE_L, right({**WAVE_L, "lowerArm.L": [("y", -WAVE_SWING["fore"]), ("z", -WAVE_SWING["depth"])],
                                         "hand.L": [("y", -WAVE_SWING["hand"])]}), WAVE_BODY),
    "wave-out": merge(WAVE_FREE_L, right({**WAVE_L, "lowerArm.L": [("y", 0), ("z", WAVE_SWING["depth"])],
                                          "hand.L": [("y", WAVE_SWING["hand"])]}), WAVE_BODY),
    "think": merge(ARMS_DOWN_L, right(THINK_L), THINK_BODY, {"head": [("x", 1)]}),
    "point-forward": merge(ARMS_DOWN_L, GS.pose_only(POINT_FORWARD)),
    "point-left": merge(right(ARMS_DOWN_L), POINT_SIDE_L, {"head": [("z", 25)]}),
    "point-right": merge(ARMS_DOWN_L, right(POINT_SIDE_L), {"head": [("z", -25)]}),
    "hands-together": dict(HANDS_TOGETHER),
    "arms-up": {**ARMS_UP, "head": [("x", -6)]},
    "look-up": merge(STAND, LOOK_UP),
    "point-high": merge(ARMS_DOWN_L, right(POINT_HIGH_L), LEAN_FROM_R),
    "point-high-look": merge(ARMS_DOWN_L, right(POINT_HIGH_L), LEAN_FROM_R, LOOK_UP),
    "point-across": merge(ARMS_DOWN_L, GS.pose_only(POINT_ACROSS)),
    "point-behind": merge(ARMS_DOWN_L, right(POINT_BEHIND_L), {"head": [("z", -40)], "neck": [("z", -15)]}),
    # the elbow's full bend with the arm hanging (R1-24): the declared limit
    "elbow-max": merge(ARMS_DOWN_L, right({**ARM_REST, "lowerArm.L": [("z", -52)]})),
    "arms-forward": {"shoulder.LR": [("z", -16)], "upperArm.LR": [("z", -66), ("y", 10)], "lowerArm.LR": [("z", -6)]},
    "arms-back": {"upperArm.LR": [("y", ARM_DOWN), ("z", 20)]},
    "elbows": {**STAND, "lowerArm.LR": [("z", -52)]},
    "shrug": {**STAND, "shoulder.LR": [("y", -24), ("z", -16)]},
    "shoulders-back": {**STAND, "shoulder.LR": [("y", 0), ("z", 0)]},
    "legs-apart": {**STAND, "upperLeg.L": [("x", -24)], "upperLeg.R": [("x", 24)], "lowerLeg.L": [("x", 30)]},
    "crouch": {**STAND, "upperLeg.LR": [("x", -24)], "lowerLeg.LR": [("x", 40)], "foot.LR": [("x", -16)],
               "chest": [("x", 10)], "loc": {"hips": (0, -0.03, 0.015)}},
    "head-left": {**STAND, "head": [("z", 40)], "neck": [("z", 15)]},
    "head-right": {**STAND, "head": [("z", -40)], "neck": [("z", -15)]},
    "head-tilt-left": {**STAND, "head": [("y", 12)], "neck": [("y", 4)]},
    "head-tilt-right": {**STAND, "head": [("y", -12)], "neck": [("y", -4)]},
    "head-down": {**STAND, "head": [("x", 20)], "neck": [("x", 10)]},
    "head-up": {**STAND, **LOOK_UP},
    "head-turn-tilt": {**STAND, "head": [("z", 40), ("y", 6), ("x", 6)], "neck": [("z", 15)]},
    "gills-flared": with_stand(gills(1.0)),
    "gills-overshoot": with_stand(gills(GILL_OVERSHOOT)),
    "gills-relaxed": with_stand(gills(-1.0)),
    "tail-right": with_stand(tail(curl=18, full=True)),
    "tail-left": with_stand(tail(curl=-22, full=True)),
    "tail-curl": with_stand(tail(curl=-20, lift=-10, full=True)),
    "tail-up": with_stand(tail(lift=15, full=True)),
}

# the face each gesture shows on the sheet: the gaze and the pointing mitten
GESTURE_FACE = {"point-forward": GS.face_of(POINT_FORWARD), "point-across": GS.face_of(POINT_ACROSS),
                "point-behind": {family.HAND_POINT["R"]: 1.0, "lookRight": 0.8},
                "point-high-look": {family.HAND_POINT["R"]: 1.0, "lookUp": 1.0, "lookRight": 0.5},
                "think": {"lookUp": 0.6, "lookRight": 0.25}, "wave": {"smile": 0.85}}
GESTURES = ["arms-rest", "wave", "think", "hands-together", "point-forward", "point-high-look", "point-across",
            "point-behind", "look-up", "arms-up", "gills-flared", "head-tilt-left"]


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
    ("head", "body", ("neck", 0.62)), ("head", "face", None),
    # the plush arm's root lies inside the upper body and comes out of its side
    ("arm.?", "body", ("shoulder.?", 0.40)), ("arm.?", "body", ("upperArm.?", 0.42)),
    ("hand.?", "arm.?", ("hand.?", 0.22)),
    # a hand may rest on the belly or touch the chin, an arm lie against the body, but not sink in
    ("hand.?", "body", ("hand.?", 0.0)), ("hand.?", "head", ("hand.?", 0.0)), ("hand.?", "face", ("hand.?", 0.0)),
    ("hand.L", "hand.R", ("hand.L", 0.0)),
    ("leg.?", "body", ("upperLeg.?", 0.30)),     # the short legs are set into the belly
    ("foot.?", "leg.?", ("foot.?", 0.2)),
    ("gill-*", "head", ("gill-*", 0.16)),
    ("tail", "body", ("spine", 0.72)),    # the tail's root, and its fin running onto the back
]


def apply_option_shapes(obj, shapes):
    pass


if __name__ == "__main__":
    from common import pipeline
    pipeline.main(sys.modules[__name__])
