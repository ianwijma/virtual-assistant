"""Gesture poses the family shares (R3-05): the body takes part, so a
pointing arm reads at app sizes. Short chibi arms cannot reach past the
body on their own; the chest turns or leans so the arm's line leaves the
body's silhouette and the head and the eyes lead.

Each helper takes the figure's own arm pose in the left side's terms (the
figure knows its limits) and returns a full pose layer for one side:
{bone: [(axis, degrees)]} plus a suggested face (gaze) under "face". Merge
it over the standing pose with the other arm at rest, e.g.

    p = gesture.point_across(ARM_ACROSS)          # the right arm points to the figure's left
    pose = {**STAND_WITH_OTHER_ARM, **gesture.pose_only(p)}

Axes as in common.rig: z turns to the figure's left, y tilts the top to
its left, x pitches forward.

The pointing gestures also switch on the pointing mitten (family.HAND_POINT:
a custom expression, the mitten closing into a fist with one round lobe)
in their "face", so a figure that plays the face gets it; a sheet or a clip
sets it like any expression (R3-05, R4-04).
"""

from .family import HAND_POINT
from .rig import mirror_turns


def _side(arm_l, side):
    if side == "L":
        return {k: list(v) for k, v in arm_l.items()}
    return {k.replace(".L", ".R"): mirror_turns(v) for k, v in arm_l.items()}


def _sign(side):
    """+1 when the pointing arm is the right one (its target across the
    body, or the lean away from it, is towards the figure's left)."""
    return 1.0 if side == "R" else -1.0


def _hand(p, side, on):
    if on:
        p["face"][HAND_POINT[side]] = 1.0
    return p


def point_across(arm_l, side="R", turn=16.0, lean=4.0, look=26.0, spine_share=0.4, up=4.0, hips=0.0, hand=True):
    """Pointing across the body at something on the other side.

    arm_l: the arm, left-side terms (shoulder forward, upper arm swung
    forward past the front, elbow nearly straight, at chest height).
    turn: degrees the spine and chest turn towards the target between them
    (spine_share of it in the spine), so the pointing shoulder comes forward
    and the arm's line clears the far side of the body. hips: a further turn
    of the whole figure from the hips, the legs turning back by as much so
    the feet stay where they were, a step towards the target: a short arm
    needs the body turned well round before its hand clears the far side
    (R3-05). lean: the chest's tilt towards the target. look: the head's
    turn towards the target from the front (it adds to the body's turn).
    up: the head lifts a little, looking along the arm. The face looks the
    same way (lookLeft/lookRight) and the hand points (HAND_POINT).
    """
    s = _sign(side)
    p = _side(arm_l, side)
    if hips:
        p["hips"] = p.get("hips", []) + [("z", s * hips)]
        p["upperLeg.L"] = p.get("upperLeg.L", []) + [("z", -s * hips)]
        p["upperLeg.R"] = p.get("upperLeg.R", []) + [("z", -s * hips)]
    p["spine"] = p.get("spine", []) + [("z", s * turn * spine_share)]
    p["chest"] = p.get("chest", []) + [("z", s * turn * (1 - spine_share)), ("y", s * lean)]
    p["head"] = p.get("head", []) + [("z", s * max(0.0, look - turn - hips)), ("x", -up)]
    p["face"] = {("lookLeft" if s > 0 else "lookRight"): 0.8}
    return _hand(p, side, hand)


def point_forward(arm_l, side="R", turn=6.0, spine_share=0.4, lean=4.0, nod=5.0, tilt=4.0, hand=True,
                  face_viewer=True):
    """Pointing straight ahead, at the viewer (R4-04): the arm reaching
    forward, the elbow nearly straight, so the arm foreshortens towards the
    viewer and the pointing finger aims at the camera. arm_l: the arm,
    left-side terms. turn: the spine and chest turn the pointing shoulder
    forward; lean: they lean into the point; nod: the head nods towards the
    target, tilting `tilt` towards the hand. The face looks ahead and the
    hand points (HAND_POINT).

    face_viewer (R4-04, R3-05): the head turns back by the chest's turn, so
    the face stays square to the viewer it points at; with tilt 0 and a
    small nod the head is level, leaning in with the body. Use it with the
    arm straight out at shoulder height (not raised beside the head, which
    reads as the wave) and the other arm relaxed."""
    s = _sign(side)
    p = _side(arm_l, side)
    p["spine"] = p.get("spine", []) + [("z", s * turn * spine_share), ("x", lean * 0.4)]
    p["chest"] = p.get("chest", []) + [("z", s * turn * (1 - spine_share)), ("x", lean * 0.6)]
    p["head"] = p.get("head", []) + [("x", nod), ("y", -s * tilt)] + ([("z", -s * turn)] if face_viewer else [])
    p["face"] = {}
    return _hand(p, side, hand)


def point_high(arm_l, side="R", lean=14.0, spine_share=0.45, look_up=(6.0, 8.0, 16.0), turn_to_hand=16.0,
               head_tilt=4.0, hand=True):
    """Pointing at something high: the arm up beside the head, the forearm
    near vertical and the mitten at eye height or above, the spine and chest
    leaning away from the arm by `lean` degrees between them (so the hand
    rises past the head's side instead of ending at the cheek), the chest,
    neck and head looking up (look_up: degrees each), the head turned
    `turn_to_hand` towards the hand and tilted away a little. The face
    looks up."""
    s = _sign(side)
    p = _side(arm_l, side)
    c, n, h = look_up
    p["spine"] = p.get("spine", []) + [("y", s * lean * spine_share)]
    p["chest"] = p.get("chest", []) + [("x", -c), ("y", s * lean * (1 - spine_share))]
    p["neck"] = p.get("neck", []) + [("x", -n)]
    p["head"] = p.get("head", []) + [("x", -h), ("z", -s * turn_to_hand), ("y", s * head_tilt)]
    p["face"] = {"lookUp": 0.8}
    return _hand(p, side, hand)


def pose_only(p):
    """The pose without the suggested face."""
    return {k: v for k, v in p.items() if k != "face"}


def face_of(p):
    """The suggested face (gaze and the pointing mitten) of a gesture."""
    return dict(p.get("face", {}))
