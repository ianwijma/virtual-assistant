"""Clips as Blender actions, baked from pose functions.

A clip is a function of t in [0, 1) that returns a pose (see common.rig),
a length in frames at 30 a second, and whether it loops. Every bone the
figure has is keyed on every frame, so the action is complete on its own
and a loop ends where it starts.
"""

import bpy
from mathutils import Quaternion, Vector

from . import rig


def rest(arm_ob):
    for pb in arm_ob.pose.bones:
        pb.rotation_quaternion = Quaternion()
        pb.location = Vector()
        pb.scale = Vector((1, 1, 1))


def key_times(frames, loop):
    """[(Blender frame, t)] of a clip's keys: frames 1, 2, ...; a loop ends
    on a key equal to its first."""
    n = max(1, frames)
    keys = list(range(n + 1)) if loop else list(range(n))
    if n == 1:
        keys = [0]
    return [(f + 1, (f % n) / n if loop else (f / (n - 1) if n > 1 else 0.0)) for f in keys]


def make_action(arm_ob, name, fn, frames, loop):
    act = bpy.data.actions.get(name) or bpy.data.actions.new(name)
    act.use_fake_user = True
    act["frames"] = frames
    act["loops"] = bool(loop)
    if not arm_ob.animation_data:
        arm_ob.animation_data_create()
    arm_ob.animation_data.action = act
    keys = key_times(frames, loop)
    for f, t in keys:
        rig.apply_pose(arm_ob, fn(t))
        for pb in arm_ob.pose.bones:
            pb.keyframe_insert("rotation_quaternion", frame=f, group=pb.name)
            pb.keyframe_insert("location", frame=f, group=pb.name)
    for fc in fcurves(act):
        for kp in fc.keyframe_points:
            kp.interpolation = "LINEAR"
    act.frame_range = (1, keys[-1][0])
    act.use_frame_range = True
    act.use_cyclic = bool(loop)
    return act


def fcurves(act):
    try:
        return list(act.fcurves)
    except AttributeError:
        out = []
        for layer in act.layers:
            for strip in layer.strips:
                for bag in strip.channelbags:
                    out.extend(bag.fcurves)
        return out


def frame_range(act):
    a, b = act.frame_range
    return int(a), int(b)


def play(arm_ob, act, frame):
    """Pose the armature from an action at a frame (no scene time needed)."""
    arm_ob.pose.apply_pose_from_action(act, evaluation_time=frame)
