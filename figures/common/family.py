"""What the three figures share so they read as one family (R1-15). The
bee's face is the family face; species show in silhouette and colour, not
in how the face or the hands are built.

- FACE: the family face, for face.FaceSpec.family() (eyes, mouth, blush).
- LIMB_R: the range of leg radii (kit units).
- ARM, arm_taper, plush_arm_radius, SHOULDER_DROP: the family's arm, a
  plush toy's (R2-09): a soft round shoulder, fullest round the upper arm,
  tapering to a wrist a little thinner than the mitten, and at rest
  hanging from the shoulder bone as well, so there is no shoulder shelf.
- hand(): the family's soft mitten (geom.mitten) with the family's size,
  about 10 % over the wrist.
- ROUGHNESS: the one surface (materials.ROUGHNESS); no specular extension.
- HEAD_SHARE: the head's share of the standing height (feelers and gills
  left out) that the proportions aim for, so a raised hand can reach past
  the head's middle and the head can look up (R1-04).
- Look-up: the head turns up at least LOOK_UP degrees with the neck and the
  chest sharing it (LOOK_UP_SHARE: head, neck, chest).
"""

import math

from . import face, geom, materials

FACE = face.FAMILY
LIMB_R = (0.11, 0.13)
ROUGHNESS = materials.ROUGHNESS
HEAD_SHARE = (0.50, 0.54)
LOOK_UP = 25
LOOK_UP_SHARE = (0.6, 0.2, 0.2)

# the mitten's size, kit units (scale it with `size` for a bigger figure):
# about 10 % wider and thicker than the wrist (ARM["wrist"]), so the arm
# flows into the hand instead of ending in a cuff round a thinner hand (R2-09)
HAND = dict(length=0.15, width=0.13, thick=0.105, thumb=1.0)

# A plush toy's arm (R2-09): no constant tube. Fullest round the upper arm,
# tapering smoothly to the wrist with a slight swell of the forearm, and a
# wrist a little thinner than the mitten. Radii in kit units.
ARM = dict(upper=0.135, wrist=0.098, swell=0.004)


def arm_taper(q, upper=None, wrist=None, swell=None):
    """Radius along the visible arm, q = 0 at the shoulder joint, 1 at the
    wrist: `upper` over the first tenth, easing down to `wrist`, a forearm
    swell of `swell` round q = 0.7."""
    up = ARM["upper"] if upper is None else upper
    wr = ARM["wrist"] if wrist is None else wrist
    sw = ARM["swell"] if swell is None else swell
    q = min(1.0, max(0.0, q))
    e = geom.smoothstep((q - 0.1) / 0.9) ** 1.2
    return up - (up - wr) * e + sw * math.exp(-((q - 0.7) / 0.12) ** 2)


def arm_radius(q):
    """Radius along an arm, q = 0 at the shoulder, 1 at the wrist (the
    family's taper, arm_taper)."""
    return arm_taper(q)


# A plush toy's arm: a round shoulder a little thicker than the arm, easing
# into the taper. Start the arm's tube well inside the body (it comes out
# of the body's side, not off a shelf) and hang it at rest through the
# shoulder bone too (SHOULDER_DROP degrees down), so no horizontal stretch
# of arm shows between the body and the elbow.
SHOULDER_BULGE = 0.018
SHOULDER_DROP = 18


def plush_arm_radius(q, shoulder=0.4, **taper):
    """Radius along a plush arm, q = 0 at the arm's root inside the body,
    1 at the wrist; `shoulder` is where the shoulder joint lies along the
    path (0..1). Inside the body the upper arm's radius plus a soft bulge,
    then arm_taper from the joint to the wrist (taper: its upper, wrist,
    swell). Use it as lambda q: family.plush_arm_radius(q, 0.44)."""
    if q < shoulder:
        up = taper.get("upper") or ARM["upper"]
        return up + SHOULDER_BULGE * (1 - q / shoulder) ** 2
    return arm_taper((q - shoulder) / max(1e-6, 1 - shoulder), **taper)


# the pointing mitten's shape keys (R3-05, R4-04), one a hand: each becomes
# a custom VRM expression of the same name (export.py) that a pointing
# gesture switches on (common.gesture puts it in the gesture's "face")
HAND_POINT = {"L": "handPointLeft", "R": "handPointRight"}


class HandVerts(list):
    """The mitten's vertices, carrying its pointing shape: geom.Part.add
    picks up `shape_keys`, so every figure's hand gets the key."""
    shape_keys = {}


def hand(wrist, along, front, size=1.0, **over):
    """The family mitten at a wrist (see geom.mitten), with its pointing
    shape key (HAND_POINT; the side from the wrist's x: + is the left)."""
    p = {k: (v * size if k != "thumb" else v) for k, v in HAND.items()}
    p.update(over)
    v, f = geom.mitten(wrist, along, front, **p)
    out = HandVerts(v)
    key = HAND_POINT["L" if wrist[0] >= 0 else "R"]
    out.shape_keys = {key: geom.mitten_point(wrist, along, front, **p)}
    return out, f
