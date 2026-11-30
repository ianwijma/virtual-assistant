"""The skeleton: VRM 1.0 humanoid bones plus extra bones for parts a person
does not have, and helpers to pose them.

Naming (see figures/README.md and docs/design/technical/figure/figure-data.md):

- Humanoid bones are named after their VRM humanoid bone, in camelCase,
  with the side as Blender's `.L` / `.R` suffix: `hips`, `upperArm.L`.
- Extra bones are lower-case words joined by hyphens, the kind of part
  first, then the side, then the place in a chain counted from the root:
  `wing-fore.L.1`, `feeler.R.3`, `stinger.1`.

Rest pose: T-pose, the figure facing -Y (VRM's +Z), arms along +-X, legs
straight down. Rolls follow one rule so that mirrored bones mirror: a bone
along an arm has its local Z pointing up (+Z), every other bone has its
local Z pointing forwards (-Y), unless the spec says otherwise.
"""

import math
import re

import bpy
from mathutils import Matrix, Quaternion, Vector

from .geom import K

# VRM humanoid bone -> our bone name (sides as .L/.R)
HUMANOID = {
    "hips": "hips", "spine": "spine", "chest": "chest", "neck": "neck", "head": "head",
    "leftShoulder": "shoulder.L", "leftUpperArm": "upperArm.L", "leftLowerArm": "lowerArm.L", "leftHand": "hand.L",
    "rightShoulder": "shoulder.R", "rightUpperArm": "upperArm.R", "rightLowerArm": "lowerArm.R", "rightHand": "hand.R",
    "leftUpperLeg": "upperLeg.L", "leftLowerLeg": "lowerLeg.L", "leftFoot": "foot.L",
    "rightUpperLeg": "upperLeg.R", "rightLowerLeg": "lowerLeg.R", "rightFoot": "foot.R",
}
REQUIRED = ["hips", "spine", "head", "leftUpperArm", "leftLowerArm", "leftHand", "rightUpperArm",
            "rightLowerArm", "rightHand", "leftUpperLeg", "leftLowerLeg", "leftFoot",
            "rightUpperLeg", "rightLowerLeg", "rightFoot"]
# VRM humanoid parent of each bone (the nearest humanoid ancestor)
HUMANOID_PARENT = {
    "spine": "hips", "chest": "spine", "neck": "chest", "head": "neck",
    "leftShoulder": "chest", "leftUpperArm": "leftShoulder", "leftLowerArm": "leftUpperArm", "leftHand": "leftLowerArm",
    "rightShoulder": "chest", "rightUpperArm": "rightShoulder", "rightLowerArm": "rightUpperArm", "rightHand": "rightLowerArm",
    "leftUpperLeg": "hips", "leftLowerLeg": "leftUpperLeg", "leftFoot": "leftLowerLeg",
    "rightUpperLeg": "hips", "rightLowerLeg": "rightUpperLeg", "rightFoot": "rightLowerLeg",
}
# VRM Add-on property names of the humanoid bones
ADDON_NAME = {
    "hips": "hips", "spine": "spine", "chest": "chest", "neck": "neck", "head": "head",
    "leftShoulder": "left_shoulder", "leftUpperArm": "left_upper_arm", "leftLowerArm": "left_lower_arm", "leftHand": "left_hand",
    "rightShoulder": "right_shoulder", "rightUpperArm": "right_upper_arm", "rightLowerArm": "right_lower_arm", "rightHand": "right_hand",
    "leftUpperLeg": "left_upper_leg", "leftLowerLeg": "left_lower_leg", "leftFoot": "left_foot",
    "rightUpperLeg": "right_upper_leg", "rightLowerLeg": "right_lower_leg", "rightFoot": "right_foot",
}

# the place may also be "end": the end node a spring chain gets at its tip
# at export (feeler.L.end, tail.end), which deforms nothing
EXTRA_NAME = re.compile(r"^(?P<kind>[a-z]+(?:-[a-z]+)*)(?:\.(?P<side>[LR]))?(?:\.(?P<n>[1-9][0-9]*|end))?$")
# kinds the framework knows, and the humanoid bone each hangs from
KNOWN_KINDS = {"wing-fore": "chest", "wing-hind": "chest", "feeler": "head", "gill-top": "head",
               "gill-mid": "head", "gill-low": "head", "tail": "hips", "abdomen": "hips",
               "ear": "head", "hair": "head"}

UP = Vector((0, 0, 1))
FORWARD = Vector((0, -1, 0))


class Bone:
    """One bone in kit space. roll is a Blender vector the local Z points
    towards (None: the default rule)."""

    def __init__(self, name, head, tail, parent=None, roll=None, deform=True):
        self.name, self.head, self.tail, self.parent = name, head, tail, parent
        self.roll, self.deform = roll, deform


def mirror_name(name):
    if ".L" in name:
        return name.replace(".L", ".R")
    if ".R" in name:
        return name.replace(".R", ".L")
    return name


def mirrored(bones):
    """Add the .R twin of every .L bone (x mirrored)."""
    out = list(bones)
    for b in bones:
        if ".L" in b.name:
            roll = None if b.roll is None else Vector((-b.roll[0], b.roll[1], b.roll[2]))
            out.append(Bone(mirror_name(b.name), (-b.head[0], b.head[1], b.head[2]),
                            (-b.tail[0], b.tail[1], b.tail[2]),
                            mirror_name(b.parent) if b.parent else None, roll, b.deform))
    return out


def default_roll(b):
    d = (K(b.tail) - K(b.head)).normalized()
    if abs(d.x) > 0.7:          # along an arm
        return UP
    return FORWARD


def build_armature(name, bones, collection):
    """Create the armature object in edit mode from Bone specs."""
    arm = bpy.data.armatures.new(name)
    arm.display_type = "OCTAHEDRAL"
    ob = bpy.data.objects.new(name, arm)
    collection.objects.link(ob)
    bpy.context.view_layer.objects.active = ob
    ob.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")
    eb = arm.edit_bones
    for b in bones:
        e = eb.new(b.name)
        e.head = K(b.head)
        e.tail = K(b.tail)
        e.use_deform = b.deform
        r = b.roll if b.roll is not None else default_roll(b)
        e.align_roll(Vector(r))
    for b in bones:
        if b.parent:
            eb[b.name].parent = eb[b.parent]
            eb[b.name].use_connect = False
    bpy.ops.object.mode_set(mode="OBJECT")
    for pb in ob.pose.bones:
        pb.rotation_mode = "QUATERNION"
    return ob


# --------------------------------------------------------------------------
# Posing: rotations about axes given in the figure's rest space


AXES = {"x": Vector((1, 0, 0)), "y": Vector((0, 1, 0)), "z": Vector((0, 0, 1))}


def rest_axis(arm_ob, bone, axis):
    """A Blender world axis expressed in the bone's local rest frame."""
    m = arm_ob.data.bones[bone].matrix_local.to_3x3()
    return (m.inverted() @ Vector(axis)).normalized()


def rotation(arm_ob, bone, turns):
    """Quaternion for a list of (axis, degrees) in rest space, applied in order.

    Axes are Blender's, seen on the figure: x points to the figure's left,
    y to its back, z up. Positive angles turn by the right-hand rule:
    +x pitches a bone forwards (nod), +z turns the face to the figure's left,
    +y tilts the top of the head to the figure's left; for an arm along +x,
    +y lowers it and -z swings it forwards.
    """
    q = Quaternion()
    for axis, deg in turns:
        if axis in LOCAL_AXES:  # the bone's own axis, as named in the manifest's drivers
            q = Quaternion(LOCAL_AXES[axis], math.radians(deg)) @ q
            continue
        a = AXES[axis] if isinstance(axis, str) else Vector(axis)
        q = Quaternion(rest_axis(arm_ob, bone, a), math.radians(deg)) @ q
    return q


# The bone's own rest axes, for parts whose motion is about their own hinge:
# ("lz", 20) on a wing bone turns it 20 degrees about its local z. Mirrored
# twins have mirrored rolls, so mirror_turns keeps lx and negates ly and lz.
LOCAL_AXES = {"lx": Vector((1, 0, 0)), "ly": Vector((0, 1, 0)), "lz": Vector((0, 0, 1))}


def mirror_turns(turns):
    """Mirror (axis, degrees) across the figure's centre plane: rotations
    about y and z change sign, about x they stay."""
    out = []
    for axis, deg in turns:
        if axis in ("x", "lx"):
            out.append((axis, deg))
        else:
            out.append((axis, -deg))
    return out


def expand_pose(pose):
    """A pose is {bone: [(axis, deg), ...]} plus optional 'loc': {bone: (x, y, z) kit}.
    Keys containing '.LR' apply to .L and, mirrored, to .R."""
    out = {}
    for bone, turns in pose.items():
        if bone == "loc":
            continue
        if ".LR" in bone:
            out[bone.replace(".LR", ".L")] = list(turns)
            out[bone.replace(".LR", ".R")] = mirror_turns(turns)
        else:
            out[bone] = list(turns)
    return out


def apply_pose(arm_ob, pose, reset=True):
    """Set pose bones from a pose dict (see expand_pose)."""
    from .geom import UNIT
    if reset:
        for pb in arm_ob.pose.bones:
            pb.rotation_quaternion = Quaternion()
            pb.location = Vector()
            pb.scale = Vector((1, 1, 1))
    for bone, turns in expand_pose(pose).items():
        pb = arm_ob.pose.bones[bone]
        pb.rotation_quaternion = rotation(arm_ob, bone, turns)
    for bone, loc in pose.get("loc", {}).items():
        pb = arm_ob.pose.bones[bone]
        m = arm_ob.data.bones[bone].matrix_local.to_3x3().inverted()
        pb.location = m @ (Vector((loc[0], -loc[2], loc[1])) * UNIT)


def blend_poses(a, b, t):
    """Linear mix of two poses' turn lists (same bones, same axis order)."""
    out = {}
    keys = set(a) | set(b)
    for k in keys:
        if k == "loc":
            la, lb = a.get("loc", {}), b.get("loc", {})
            out["loc"] = {bn: tuple(x + (y - x) * t for x, y in zip(la.get(bn, (0, 0, 0)), lb.get(bn, (0, 0, 0))))
                          for bn in set(la) | set(lb)}
            continue
        ta, tb = a.get(k, []), b.get(k, [])
        axes = [ax for ax, _ in ta] + [ax for ax, _ in tb if ax not in [x for x, _ in ta]]
        da = dict(ta)
        db = dict(tb)
        out[k] = [(ax, da.get(ax, 0.0) + (db.get(ax, 0.0) - da.get(ax, 0.0)) * t) for ax in axes]
    return out


def add_pose(a, b):
    """Add the turns of pose b to pose a (small additive layers)."""
    out = {k: list(v) for k, v in a.items() if k != "loc"}
    for k, v in b.items():
        if k == "loc":
            continue
        out.setdefault(k, [])
        out[k] = out[k] + list(v)
    la, lb = a.get("loc", {}), b.get("loc", {})
    if la or lb:
        out["loc"] = {bn: tuple(x + y for x, y in zip(la.get(bn, (0, 0, 0)), lb.get(bn, (0, 0, 0))))
                      for bn in set(la) | set(lb)}
    return out


# --------------------------------------------------------------------------
# Rolls along chains, and the spring chains


def roll_for_x(head, tail, x_axis):
    """The roll vector (where the local Z points, as Bone.roll takes it, in
    Blender space) that makes a bone's local X lie along x_axis (a kit
    vector): Z = X x Y. Use the same x_axis on every bone of a chain (its
    main bend axis) so all its bones bend about their own x (R1-23)."""
    y = (K(tail) - K(head)).normalized()
    x = (K(x_axis) - K((0, 0, 0)))
    x = (x - y * x.dot(y)).normalized()
    return tuple(x.cross(y))


def flat_chain(points):
    """A chain's points laid into one plane (through the first, second and
    last points; the others projected onto it), and that plane's normal
    (kit, the side +z faces). With the normal as chain()'s bend axis every
    bone of the chain has exactly the same local X, so the chain's frames
    differ only by the bend about it, with no roll between bones (R1-23)."""
    p = [Vector(q) for q in points]
    n = (p[1] - p[0]).cross(p[-1] - p[0])
    if n.length < 1e-9:
        return [tuple(q) for q in points], (0.0, 0.0, 1.0)
    n.normalize()
    if n.z < 0:
        n = -n
    out = [tuple(q - n * (q - p[0]).dot(n)) for q in p]
    return out, tuple(n)


def chain(name, points, parent, bend_axis, side=None):
    """Bones along points (kit), named name.<side>.1, .2, ..., the first
    hanging from parent, every one with its local X on bend_axis (kit),
    the chain's bend axis (for the left side; mirrored() mirrors it)."""
    stem = f"{name}.{side}" if side else name
    out = []
    for i in range(len(points) - 1):
        out.append(Bone(f"{stem}.{i + 1}", tuple(points[i]), tuple(points[i + 1]),
                        parent if i == 0 else f"{stem}.{i}",
                        roll=roll_for_x(points[i], points[i + 1], bend_axis)))
    return out


def spring_chains(fig):
    """The figure's spring chains (SPRINGS: [dict(name=, bones=[...],
    stiffness=, drag=, gravity=, radius=, end=True)]); the default is the
    feelers."""
    springs = getattr(fig, "SPRINGS", None)
    if springs is None:
        springs = [dict(name=f"feeler.{side}", bones=[f"feeler.{side}.{i}" for i in (1, 2, 3)])
                   for side in ("L", "R")]
    return [dict(s) for s in springs]


def spring_followers(fig):
    """Every spring chain's bones after its root: the spring moves them, so
    clips key them at rest and the export leaves them out (R1-25)."""
    out = set()
    for spec in spring_chains(fig):
        out.update(spec["bones"][1:])
    return out
