"""What the three figures share so they read as one family (R1-15). The
bee's face is the family face; species show in silhouette and colour, not
in how the face or the hands are built.

- FACE: the family face, for face.FaceSpec.family() (eyes, mouth, blush).
- LIMB_R: the range of limb radii (kit units): arms taper from the top of
  the range at the shoulder to the bottom at the wrist; legs sit in it.
- plush_arm_radius, SHOULDER_DROP: the family's arm, a plush toy's: a soft
  round shoulder, a gentle taper, and at rest hanging from the shoulder
  bone as well, so there is no shoulder shelf.
- hand(): the family's soft mitten (geom.mitten) with the family's size.
- ROUGHNESS: the one surface (materials.ROUGHNESS); no specular extension.
- HEAD_SHARE: the head's share of the standing height (feelers and gills
  left out) that the proportions aim for, so a raised hand can reach past
  the head's middle and the head can look up (R1-04).
- Look-up: the head turns up at least LOOK_UP degrees with the neck and the
  chest sharing it (LOOK_UP_SHARE: head, neck, chest).
"""

from . import face, geom, materials

FACE = face.FAMILY
LIMB_R = (0.11, 0.13)
ROUGHNESS = materials.ROUGHNESS
HEAD_SHARE = (0.50, 0.54)
LOOK_UP = 25
LOOK_UP_SHARE = (0.6, 0.2, 0.2)

# the mitten's size, kit units (scale it with `size` for a bigger figure)
HAND = dict(length=0.15, width=0.125, thick=0.095, thumb=1.0)


def arm_radius(q):
    """Radius along an arm, q = 0 at the shoulder, 1 at the wrist."""
    return LIMB_R[1] - (LIMB_R[1] - LIMB_R[0]) * q


# A plush toy's arm: a round shoulder a little thicker than the arm, easing
# into a gentle taper to the wrist. Start the arm's tube well inside the
# body (it comes out of the body's side, not off a shelf) and hang it at
# rest through the shoulder bone too (SHOULDER_DROP degrees down), so no
# horizontal stretch of arm shows between the body and the elbow.
SHOULDER_BULGE = 0.018
SHOULDER_DROP = 18


def plush_arm_radius(q):
    """Radius along a plush arm, q = 0 at the arm's root inside the body,
    1 at the wrist: LIMB_R's top at the shoulder (plus a soft bulge round
    the first third), easing to LIMB_R's bottom at the wrist."""
    e = q * q * (3 - 2 * q)
    bulge = SHOULDER_BULGE * max(0.0, 1 - q / 0.35) ** 2
    return LIMB_R[1] - (LIMB_R[1] - LIMB_R[0]) * e + bulge


def hand(wrist, along, front, size=1.0, **over):
    """The family mitten at a wrist (see geom.mitten)."""
    p = {k: (v * size if k != "thumb" else v) for k, v in HAND.items()}
    p.update(over)
    return geom.mitten(wrist, along, front, **p)
