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


def make_action(arm_ob, name, fn, frames, loop, rest_bones=()):
    """Bake a clip. rest_bones (the spring chains' followers) are keyed at
    rest whatever the pose says: the spring moves them, the clip does not
    (R1-25); the export leaves them out of the part tracks."""
    act = bpy.data.actions.get(name) or bpy.data.actions.new(name)
    act.use_fake_user = True
    act["frames"] = frames
    act["loops"] = bool(loop)
    if not arm_ob.animation_data:
        arm_ob.animation_data_create()
    arm_ob.animation_data.action = act
    keys = key_times(frames, loop)
    prev = {}
    for f, t in keys:
        rig.apply_pose(arm_ob, fn(t))
        for bn in rest_bones:
            if bn in arm_ob.pose.bones:
                arm_ob.pose.bones[bn].rotation_quaternion = Quaternion()
                arm_ob.pose.bones[bn].location = Vector()
        for pb in arm_ob.pose.bones:
            # one sign along the clip (R1-22): q and -q are the same turn,
            # but a reader that blends components would spin the long way
            q = pb.rotation_quaternion
            if pb.name in prev and q.dot(prev[pb.name]) < 0:
                pb.rotation_quaternion = -q
            prev[pb.name] = pb.rotation_quaternion.copy()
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



# --------------------------------------------------------------------------
# Shared clips: a walk that walks, an idle that reads, the same faces


import math  # noqa: E402

from . import geom  # noqa: E402


def ease(t, a, b):
    """0 before a, 1 after b, smooth between."""
    return geom.smoothstep((t - a) / (b - a)) if b > a else float(t >= b)


def _right(pose_l):
    return {k.replace(".L", ".R"): rig.mirror_turns(v) for k, v in pose_l.items()}


def _join(*poses):
    out = {}
    for p in poses:
        for k, v in p.items():
            if k == "loc":
                out["loc"] = {**out.get("loc", {}), **v}
            else:
                out[k] = out.get(k, []) + list(v)
    return out


def leg_ik(hip, ankle, l1, l2, reach=0.995):
    """Two-bone leg in the side plane: hip and ankle as (forward, up). Returns
    (thigh, knee) in degrees: thigh forward from straight down, knee bent
    (the shin back). The ankle is pulled in if it is out of reach."""
    df, du = ankle[0] - hip[0], hip[1] - ankle[1]
    d = math.hypot(df, du)
    d = min(d, (l1 + l2) * reach)
    line = math.atan2(df, du)
    a = math.acos(max(-1.0, min(1.0, (l1 * l1 + d * d - l2 * l2) / (2 * l1 * d))))
    k = math.acos(max(-1.0, min(1.0, (l1 * l1 + l2 * l2 - d * d) / (2 * l1 * l2))))
    return math.degrees(line + a), math.degrees(math.pi - k)


class Walk:
    """A walk cycle in place (R1-18): feet that leave the floor and never
    sink, a planted foot that moves back at the walking speed (so the feet
    do not slide when the framework moves the figure at stride / cycle), a
    hip bob lowest at each contact, a side sway and an arm swing.

    hip, knee, ankle: the left leg's joints at rest (kit), the leg straight
    down. sole: points of the foot's underside as (forward, up) from the
    ankle at rest, so the walk can keep them above the floor. stride: the
    distance the figure moves in one cycle (two steps), kit units. cycle:
    frames. duty: the part of the cycle a foot is planted. lift: how high a
    swinging foot clears the floor. bob: how far the hips drop at contact.
    sway, twist: the chest's roll towards the planted foot and its turn
    against the legs (degrees). arm: the arms' swing (degrees, front to
    back). arms: the arms' pose to swing about (left side terms).
    extra(t, phase): a figure's own layer (a tail's swish, a wing flutter);
    push_off(t) gives a pulse at each push-off for it to time an accent by.

    Personality (R2-08), all off by default: lean (degrees the spine and
    chest lean forward, the head keeping the face level), bounce (kit: a
    quick dip just after each contact and a spring up from it, a busy
    little step), head_bob (degrees the head nods with each step, lagging
    it), arm_style ("swing": from the shoulder; "pump": the elbows bend
    further as each arm comes forward; "flap": the arms also lift out to
    the side with each step, arm_out degrees).

    Weight from the front (R3-10), on by default at the bee's and the
    butterfly's half strength: hip_shift (kit) moves the hips sideways over
    the planted foot; hip_roll (degrees) tips the pelvis so the planted
    side's hip rides up (the swing side drops); the spine takes most of that
    roll back out and chest_counter (degrees) tilts the chest over the
    planted foot; head_tilt (degrees) tilts the head against the chest so
    the face stays near level; narrow (0..1) sets each foot that part of
    the hip's width nearer the midline. The legs reach for the feet in
    three dimensions (each thigh swings out or in, each foot is turned back
    flat), so the feet stay planted on the floor and the stride is
    unchanged. The pelvis rolls about the hips bone's head, taken to be at
    the hip joints' height (hip_pivot: its height if it differs, kit).

    The stride written to the manifest is measured on the baked clip at
    export (export.measure_walk), so it is the clip's, not this number.
    """

    def __init__(self, hip, knee, ankle, sole, stride, cycle=18, duty=0.58, lift=0.07, bob=0.05,
                 sway=5.0, twist=4.0, arm=25.0, arms=None, toe=14.0, head_counter=0.6, extra=None,
                 lean=0.0, bounce=0.0, head_bob=1.5, arm_style="swing", pump=18.0, arm_out=6.0,
                 hip_shift=0.03, hip_roll=3.0, chest_counter=1.5, head_tilt=1.5, narrow=0.15, hip_pivot=None):
        self.hip, self.knee, self.ankle = hip, knee, ankle
        self.l1 = hip[1] - knee[1]
        self.l2 = knee[1] - ankle[1]
        self.sole = sole
        self.stride, self.cycle, self.duty = stride, cycle, duty
        self.lift, self.bob = lift, bob
        self.sway, self.twist, self.arm = sway, twist, arm
        self.arms = arms or {}
        self.toe = toe
        self.head_counter = head_counter
        self.extra = extra
        self.lean, self.bounce, self.head_bob = lean, bounce, head_bob
        self.arm_style, self.pump, self.arm_out = arm_style, pump, arm_out
        self.hip_shift, self.hip_roll = hip_shift, hip_roll
        self.chest_counter, self.head_tilt, self.narrow = chest_counter, head_tilt, narrow
        self.hip_pivot = hip[1] if hip_pivot is None else hip_pivot
        # the ankle's height when the sole is flat on the floor
        self.flat = ankle[1]

    def push_off(self, t, width=0.07):
        """0..1, a pulse at each foot's push-off (the end of its stance)."""
        out = 0.0
        for p in (t % 1.0, (t + 0.5) % 1.0):
            d = min(abs(p - self.duty), 1 - abs(p - self.duty))
            out += math.exp(-(d / width) ** 2)
        return min(1.0, out)

    def seconds(self, fps=30):
        return self.cycle / fps

    def manifest(self, fps=30):
        """stride (metres per cycle) and cycle (seconds), for figure.toml."""
        return dict(stride=round(self.stride * geom.UNIT, 4), cycle=round(self.cycle / fps, 4))

    def _sole_low(self, pitch):
        """The lowest sole point's height above the ankle, the foot pitched
        toe-down by pitch degrees."""
        c, s = math.cos(math.radians(pitch)), math.sin(math.radians(pitch))
        return min(f * -s + u * c for f, u in self.sole)

    def foot(self, p):
        """(forward, ankle height, toe-down pitch) of one foot at phase p."""
        p %= 1.0
        half = self.stride * self.duty / 2
        if p < self.duty:
            q = p / self.duty
            f = half - 2 * half * q
            pitch = 0.0
            lift = 0.0
        else:
            q = (p - self.duty) / (1 - self.duty)
            e = q * q * (3 - 2 * q)
            f = -half + 2 * half * e
            lift = self.lift * math.sin(math.pi * q) ** 0.8
            # push off toe-down, then toe up for the heel to land
            pitch = self.toe * math.sin(2 * math.pi * q) * (1 - 0.3 * q)
        # the ankle so the lowest sole point is `lift` above the floor
        up = lift - self._sole_low(pitch)
        return f, max(up, self.flat if lift == 0 else 0.0), pitch

    def weight(self, t):
        """(sideways shift of the hips in kit, pelvis roll in degrees, cw):
        cw is +1 at the middle of the left foot's stance, -1 at the right's."""
        cw = math.cos(2 * math.pi * (t - self.duty / 2))
        return self.hip_shift * cw, -self.hip_roll * cw, cw

    def lateral(self, t):
        """Per leg (L, R): the foot's sideways offset from its hip joint as
        the hips shift and roll (kit, + to the figure's left), and the hip
        joint's height change from the roll."""
        dx, a, _ = self.weight(t)
        ar = math.radians(a)
        hx = self.hip[0]
        dy = self.hip[1] - self.hip_pivot
        out = []
        for s in (1, -1):
            # the hip joint about the pivot, rolled by a about the front-back axis
            jx = dx + s * hx * math.cos(ar) + dy * math.sin(ar)
            jz = -s * hx * math.sin(ar) + dy * math.cos(ar) - dy
            foot_x = s * hx * (1 - self.narrow)
            out.append((foot_x - jx, jz))
        return out

    def hip_height(self, t, feet, lat=None):
        rest = self.hip[1]
        # lowest at each contact (t = 0 and 0.5), highest between
        h = rest - self.bob * (0.5 + 0.5 * math.cos(4 * math.pi * t)) - self.bob * 0.15
        if self.bounce:
            # a quick dip just after each contact, then a spring up
            p = (2 * t) % 1.0
            h -= self.bounce * (math.exp(-((p - 0.07) / 0.07) ** 2) + math.exp(-((p - 1.07) / 0.07) ** 2))
            h += 0.6 * self.bounce * math.exp(-((p - 0.32) / 0.10) ** 2)
        # never further from a foot than the leg reaches (sideways too)
        lat = lat or [(0.0, 0.0), (0.0, 0.0)]
        for (f, up, _), (lx, jz) in zip(feet, lat):
            reach = (self.l1 + self.l2) * 0.985
            h = min(h, up - jz + math.sqrt(max(0.0, reach * reach - f * f - lx * lx)))
        return h

    def __call__(self, t):
        feet = [self.foot(t), self.foot(t + 0.5)]
        lat = self.lateral(t)
        h = self.hip_height(t, feet, lat)
        dx, a, cw = self.weight(t)
        pose = {}
        for (f, up, pitch), (lx, jz), side in zip(feet, lat, ("L", "R")):
            vert = h + jz - up
            # the leg swings out by phi (world) to reach the foot sideways; its
            # own plane holds the knee, so the IK uses the slanted length
            phi = math.degrees(math.atan2(lx, vert))
            th, kn = leg_ik((0.0, up + math.hypot(vert, lx)), (f, up), self.l1, self.l2)
            b = -phi  # a turn about y moves the foot to -x for b > 0
            pose[f"upperLeg.{side}"] = [("x", -th), ("y", b - a)]
            pose[f"lowerLeg.{side}"] = [("x", kn)]
            # turned back flat: world = Ry(b) Rx(kn - th) F must be Rx(pitch)
            pose[f"foot.{side}"] = [("x", pitch), ("y", -b), ("x", th - kn)]
        c = math.cos(2 * math.pi * t)
        s2 = math.sin(4 * math.pi * t)
        # roll towards the planted foot, most at the middle of its stance
        roll = self.sway * math.cos(2 * math.pi * (t - self.duty / 2))
        base = {k: v for k, v in rig.expand_pose(self.arms).items() if ".L" in k}
        arms_l = {k: list(v) for k, v in base.items()}
        arms_r = _right(base)
        swing = self.arm * c  # left arm back while the left foot is in front
        arms_l.setdefault("upperArm.L", [])
        arms_l["upperArm.L"] = arms_l["upperArm.L"] + [("x", swing)]
        arms_r.setdefault("upperArm.R", [])
        arms_r["upperArm.R"] = arms_r["upperArm.R"] + [("x", -swing)]
        if self.arm_style == "pump":
            # each elbow bends further as its arm comes forward (left forward at c < 0)
            bend_l = [("z", -self.pump * max(0.0, -c))]
            bend_r = rig.mirror_turns([("z", -self.pump * max(0.0, c))])
            arms_l["lowerArm.L"] = arms_l.get("lowerArm.L", []) + bend_l
            arms_r["lowerArm.R"] = arms_r.get("lowerArm.R", []) + bend_r
        elif self.arm_style == "flap":
            out = self.arm_out * abs(s2)
            arms_l["upperArm.L"] = arms_l["upperArm.L"] + [("y", -out)]
            arms_r["upperArm.R"] = arms_r["upperArm.R"] + rig.mirror_turns([("y", -out)])
        pose.update(arms_l)
        pose.update(arms_r)
        pose["hips"] = [("y", a)]
        # the spine takes most of the pelvis's roll back out, the chest tilts
        # over the planted foot (R3-10)
        pose["spine"] = [("y", roll * 0.4 - 0.6 * a), ("z", self.twist * c), ("x", self.lean * 0.4)]
        pose["chest"] = [("y", roll * 0.6 - 0.4 * a + self.chest_counter * cw), ("x", 3 + 1.5 * s2 + self.lean * 0.6)]
        # the head lags the step by a little (a nod after each contact) and keeps the face level under a lean
        s2l = math.sin(4 * math.pi * t - 0.9)
        pose["head"] = [("y", -roll * self.head_counter - self.head_tilt * cw), ("z", -self.twist * c * 0.8),
                        ("x", -self.head_bob * s2l - self.lean * 0.7)]
        pose["loc"] = {"hips": (dx, h - self.hip[1], 0.0)}
        if self.extra:
            pose = _join(pose, self.extra(t, (feet, h)))
        return pose


class Idle:
    """An idle that reads at 128 px (R1-19): the chest breathes (pitch), the
    spine follows, the weight shifts from foot to foot (the hips move
    sideways while both feet stay planted), the head lags the chest by a
    quarter cycle. stand: the standing pose to add to. hip, ankle: the left
    leg's joints at rest (kit), to keep the feet planted. cycle: frames
    (one breath and one weight shift each).

    accents (R2-14): the species' moment now and then, a list of
    (start, length, fn): fn(u) returns a pose layer for u from 0 to 1 over
    that part of the loop (start and length as fractions of it), e.g. a
    bee's wing shiver, a gill pulse. See shiver() and pulse()."""

    def __init__(self, stand, hip, ankle, cycle=120, chest=3.0, spine=2.0, shift=0.034, head=3.5, tilt=3.0,
                 extra=None, accents=()):
        # one key per side, so the layers below add to the stand's turns
        self.stand = rig.expand_pose(stand)
        self.hip, self.ankle = hip, ankle
        self.cycle, self.chest, self.spine, self.shift = cycle, chest, spine, shift
        self.head, self.tilt = head, tilt
        self.extra = extra
        self.accents = list(accents)

    def __call__(self, t):
        ph = 2 * math.pi * t
        breath = math.sin(2 * ph)          # two breaths a cycle
        dx = self.shift * math.sin(ph)     # the weight: left, then right
        L = self.hip[1] - self.ankle[1]
        th = math.degrees(math.asin(max(-0.9, min(0.9, dx / L))))
        drop = L * (1 - math.cos(math.radians(th)))
        pose = {k: list(v) for k, v in self.stand.items() if k != "loc"}

        def add(k, turns):
            pose[k] = pose.get(k, []) + turns
        # both legs lean the same way so both feet stay where they are
        for side in ("L", "R"):
            add(f"upperLeg.{side}", [("y", th)])
            add(f"foot.{side}", [("y", -th)])
        add("spine", [("x", self.spine * breath), ("y", -th * 0.6)])
        add("chest", [("x", self.chest * breath), ("y", -th * 0.5)])
        lag = math.sin(2 * ph - math.pi / 2)
        add("head", [("x", -self.head * 0.5 * lag), ("y", self.tilt * math.sin(ph - math.pi / 2)),
                     ("z", self.head * 0.5 * math.sin(ph + 0.6))])
        # the arms breathe and hang with the weight
        add("upperArm.L", [("y", -1.5 * breath + th * 0.8)])
        add("upperArm.R", [("y", 1.5 * breath + th * 0.8)])
        pose["loc"] = {"hips": (dx, -drop, 0.0)}
        if self.extra:
            pose = _join(pose, self.extra(t))
        for start, length, fn in self.accents:
            u = ((t - start) % 1.0) / length
            if u < 1.0:
                pose = _join(pose, fn(u))
        return pose


def window(u, edge=0.25):
    """0 at u = 0 and 1, 1 in between, eased over `edge` at each end."""
    return ease(u, 0.0, edge) * (1 - ease(u, 1 - edge, 1.0))


def shiver(u, beats, amp):
    """A quick shake for an accent: `beats` swings over u in 0..1, eased in
    and out, `amp` degrees each way."""
    return amp * math.sin(math.tau * beats * u) * window(u)


def pulse(u):
    """A soft rise and fall over u in 0..1 (0 at both ends, 1 in the middle)."""
    return math.sin(math.pi * min(1.0, max(0.0, u))) ** 2


# --------------------------------------------------------------------------
# The faces of the shared clips (R1-21): the same curves on every figure,
# eased in and out over 0.15 s. A figure's CLIP_FACE replaces one by name
# (None removes it).


EASE_S = 0.15


def _held(weights, frames, loop):
    """weights eased in over EASE_S from the start and out over the end; a
    loop holds them (it never starts or stops)."""
    if loop or frames <= 1:
        return lambda t: dict(weights)
    k = EASE_S * 30 / max(1, frames - 1)

    def fn(t):
        e = ease(t, 0.0, k) * (1 - ease(t, 1 - k, 1.0))
        return {n: w * e for n, w in weights.items()}
    return fn


def _yawn(frames):
    """The wind-down's face (R3-02): the mouth starts to open (aa), then the
    yawn itself (face `yawn`: eyes squeezed shut, a tall round mouth) comes
    in over 6 frames, holds through the stretch and goes out over 6; the
    mouth closes softly, a slow blink, then sleepy (relaxed). Half-closed
    eyes show only in those 6-frame ramps. The figure's pose should tip the
    head back during the hold (the bee's wind_down does)."""
    r = 6 / max(1, frames - 1)
    a, b = 0.12, 0.54          # the yawn's start and end (fractions of the clip)

    def fn(t):
        yawn = ease(t, a, a + r) * (1 - ease(t, b, b + r))
        aa = 0.45 * ease(t, 0.02, a) * (1 - ease(t, a, a + r)) + 0.3 * ease(t, b, b + r) * (1 - ease(t, b + r, 0.68))
        blink = ease(t, 0.70, 0.77) * (1 - ease(t, 0.77, 0.88))
        return {"yawn": yawn, "aa": aa, "blink": blink, "relaxed": ease(t, 0.88, 1.0)}
    return fn


SHARED_FACE = {
    "wave": lambda f, loop: _held({"smile": 0.85}, f, loop),
    "nod": lambda f, loop: _held({"smile": 0.5}, f, loop),
    "listen": lambda f, loop: _held({"smile": 0.2, "lookUp": 0.1}, f, loop),
    "think": lambda f, loop: _held({"lookUp": 0.6, "lookRight": 0.25}, f, loop),
    "asleep": lambda f, loop: _held({"blink": 1.0}, f, loop),
    "wind-down": lambda f, loop: _yawn(f),
}


def clip_faces(fig):
    """{clip: fn(t) -> {expression: weight}}: the shared faces for the clips
    the figure has, then the figure's own CLIP_FACE over them."""
    out = {}
    for name, (_fn, frames, loop) in fig.CLIPS.items():
        if name in SHARED_FACE:
            out[name] = SHARED_FACE[name](frames, loop)
    for name, fn in getattr(fig, "CLIP_FACE", {}).items():
        if fn is None:
            out.pop(name, None)
        else:
            out[name] = fn
    return out
