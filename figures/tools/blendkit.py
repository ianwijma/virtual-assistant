"""Blender helpers for the review tools: load a figure from its output
files, pose it in the manifest's terms, set its face as VRM would, measure
it and render labelled tiles. Runs inside Blender (bpy); never saves.

Nothing here imports figures.common or a build.py. What a figure is comes
from the files: the armature and actions in the .blend, the humanoid map,
expressions and node axes in the .vrm, limits and clips in figure.toml.
"""

import hashlib
import json
import math
import os
import re
import sys

import bpy
import numpy as np
from bpy_extras.object_utils import world_to_camera_view
from mathutils import Quaternion, Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gltf  # noqa: E402
import manifest  # noqa: E402

REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
BG = "#D8DCE2"
INK = "#2A2E36"
BLINK = ("blink", "blinkLeft", "blinkRight")
MOUTH = ("aa", "ih", "ou", "ee", "oh")
LOOK = ("lookUp", "lookDown", "lookLeft", "lookRight")
MOODS = ("happy", "angry", "sad", "relaxed", "surprised")

# Assistant poses in the manifest's terms: (key, side, axis, degrees) in
# VRM's normalised frame, left-side values, 'min'/'max' meaning the limit's
# end. Everything is clamped to the declared limits. The right arm points.
POSES = [
    ("point high", [("shoulder", "R", "z", "max"), ("upperArm", "R", "z", "max"), ("upperArm", "R", "y", -30),
                    ("head", None, "x", "min"), ("neck", None, "x", "min")], {"lookUp": 1.0}),
    ("point across", [("shoulder", "R", "y", "min"), ("upperArm", "R", "y", "min"), ("upperArm", "R", "z", 0),
                      ("head", None, "y", -25)], {"lookRight": 0.8}),
    ("point behind", [("upperArm", "R", "y", "max"), ("upperArm", "R", "z", -15), ("head", None, "y", "min"),
                      ("neck", None, "y", "min")], {"lookRight": 1.0}),
    ("look up", [("head", None, "x", "min"), ("neck", None, "x", "min")], {"lookUp": 1.0}),
    ("look down", [("head", None, "x", "max"), ("neck", None, "x", "max")], {"lookDown": 1.0}),
    ("look left", [("head", None, "y", "max"), ("neck", None, "y", "max")], {"lookLeft": 1.0}),
    ("hands together", [("shoulder", "LR", "y", "min"), ("upperArm", "LR", "y", -80), ("upperArm", "LR", "z", -15),
                        ("lowerArm", "LR", "y", -50)], {"happy": 0.5}),
    ("wave", [("upperArm", "R", "z", "max"), ("upperArm", "R", "y", -15), ("lowerArm", "R", "z", "max"),
              ("head", None, "z", 8)], {"happy": 0.7}),
    ("head tilt", [("head", None, "z", "max"), ("neck", None, "z", "max")], {}),
]



def script_args():
    return sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []


def hex_rgb(h):
    h = h.lstrip("#")
    c = [int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return tuple(((x + 0.055) / 1.055) ** 2.4 if x > 0.04045 else x / 12.92 for x in c) + (1.0,)


def vrm_to_blender(v):
    """An axis in VRM's normalised frame (x left, y up, z front) in Blender's (x left, y back, z up)."""
    return Vector((v[0], -v[2], v[1]))


# ---------------------------------------------------------------------- the figure


class Figure:
    def __init__(self, out_dir, fig_id=None):
        self.out_dir = os.path.abspath(out_dir)
        self.id = fig_id or os.path.basename(self.out_dir)
        self.arm = next(o for o in bpy.data.objects if o.type == "ARMATURE")
        for pb in self.arm.pose.bones:
            pb.rotation_mode = "QUATERNION"
        if self.arm.animation_data:
            self.arm.animation_data.action = None
        self.vrm_path = os.path.join(self.out_dir, self.id + ".vrm")
        self.glb = gltf.Glb(self.vrm_path)
        v = self.glb.ext("VRMC_vrm") or {}
        nodes = self.glb.nodes
        self.humanoid = {k: nodes[x["node"]]["name"] for k, x in v.get("humanoid", {}).get("humanBones", {}).items()}
        self.bones = {b.name for b in self.arm.data.bones}
        self.toml_path = manifest.find(self.id, REPO)
        self.toml = manifest.load(self.toml_path) or {}
        self.limits = manifest.limits(self.toml, self.bones | set(self.humanoid))
        self.limits_combined = manifest.combined(self.toml, self.bones | set(self.humanoid))
        self.use_combined = False  # True: poses clamp to the combined ranges where the manifest has them
        self.clip_spec = manifest.clips(self.toml)
        self.fps = bpy.context.scene.render.fps or 30
        # expressions: name -> [(shape key name, weight)], and their overrides
        self.expr, self.override = {}, {}
        for grp in ("preset", "custom"):
            for k, e in v.get("expressions", {}).get(grp, {}).items():
                keys = []
                for b in e.get("morphTargetBinds", []):
                    mi = nodes[b["node"]].get("mesh")
                    tn = (self.glb.json["meshes"][mi].get("extras") or {}).get("targetNames") or [] if mi is not None else []
                    if b["index"] < len(tn):
                        keys.append((tn[b["index"]], b.get("weight", 1.0)))
                self.expr[k] = keys
                self.override[k] = (e.get("overrideBlink", "none"), e.get("overrideMouth", "none"), e.get("overrideLookAt", "none"))
        self.look_range = {k: x.get("inputMaxValue", 25) for k, x in v.get("lookAt", {}).items() if k.startswith("rangeMap")}
        self.meshes = [o for o in bpy.data.objects if o.type == "MESH" and not o.hide_render and self._rigged(o)]
        self.key_blocks = {}
        self.key_base = {}
        self.kb_rest = {}
        for o in bpy.data.objects:
            if o.type == "MESH" and o.data.shape_keys:
                for kb in o.data.shape_keys.key_blocks[1:]:
                    self.key_blocks.setdefault(kb.name, []).append(kb)
                    self.key_base[(o.name, kb.name)] = kb.value
                    self.kb_rest[kb.as_pointer()] = kb.value
        self.face_keys = {kn for keys in self.expr.values() for kn, _ in keys}
        self.custom_keys = set()
        for k, keys in self.expr.items():
            if k not in self.face_expressions():
                self.custom_keys |= {kn for kn, _ in keys}
        self.actions = {a.name: a for a in bpy.data.actions}
        self._dominant = {}
        self.fix_textures()
        self.base()
        bpy.context.view_layer.update()
        self.height = float(self.all_verts(3)[:, 2].max())

    def _rigged(self, o):
        return o.parent == self.arm or any(m.type == "ARMATURE" and m.object == self.arm for m in o.modifiers)

    def fix_textures(self):
        """Report images that do not load (the magenta-wing trap). The .blend is opened in place, so
        relative paths resolve; nothing is rewritten."""
        self.missing_images = []
        for im in bpy.data.images:
            if im.source == "FILE" and im.filepath and not im.packed_file:
                p = bpy.path.abspath(im.filepath)
                if not os.path.exists(p):
                    self.missing_images.append(p)

    def face_expressions(self):
        """Expressions that are faces (not body shapes): presets, and customs binding face keys only."""
        v = self.glb.ext("VRMC_vrm") or {}
        return set(v.get("expressions", {}).get("preset", {}))

    def bone(self, vrm_name):
        return self.humanoid.get(vrm_name)

    # ------------------------------------------------------------------ limits

    def limit(self, key, axis):
        """Range of a humanoid limit, e.g. ('upperArm', 'z') -> [-56, 50], or None."""
        for l in (self.limits_combined if self.use_combined else []) + self.limits:
            if l["key"] == key and l["kind"] == "humanoid" and l["axis_text"] == axis:
                return l["range"]
        return None

    def extra_limits(self):
        return [l for l in self.limits if l["kind"] == "extra" and l["bones"]]

    def humanoid_limits(self):
        return [l for l in self.limits if l["kind"] == "humanoid" and all(b in self.humanoid for b in l["bones"])]

    def node_axis(self, bone, v):
        """A vector in the .vrm node's own axes as a Blender rest-space axis."""
        i = self.glb.node_index(bone)
        if i is None:
            return None
        g = self.glb.world(i)[:3, :3] @ np.asarray(v, dtype=np.float64)
        return Vector(gltf.gltf_to_blender(g)).normalized()

    # ------------------------------------------------------------------ poses
    # A pose is {blender bone: [(rest-space axis Vector, degrees), ...]}; turns
    # replace the base pose on those bones, applied in order.

    def turn(self, key, side, axis, deg):
        """One humanoid turn in the manifest's terms: key 'upperArm', side 'L'/'R'/None,
        axis 'x'/'y'/'z' in VRM's normalised frame, degrees for the left side.
        Returns (bone, axis, degrees) or None when the bone does not exist."""
        names = manifest.humanoid_names(key)
        if not names:
            return None
        vn = names[0] if side in (None, "L") or len(names) == 1 else names[1]
        b = self.bone(vn)
        if not b:
            return None
        v = manifest.vec(axis)
        if side == "R" and len(names) > 1:
            v = manifest.mirror(v)
        return b, vrm_to_blender(v), deg

    def clamp(self, key, axis, deg):
        """deg may be a number or 'min'/'max'; clamped to the declared limit when there is one."""
        r = self.limit(key, axis)
        if deg == "min":
            return r[0] if r else 0.0
        if deg == "max":
            return r[1] if r else 0.0
        if r:
            return max(r[0], min(r[1], deg))
        return deg

    def pose_from(self, spec):
        """spec: list of (key, side, axis, deg) with side 'L', 'R', 'LR' or None.
        Degrees are clamped to the declared limits. Returns (pose, text)."""
        pose, text = {}, []
        for key, side, axis, deg in spec:
            d = self.clamp(key, axis, deg)
            for s in (("L", "R") if side == "LR" else (side,)):
                t = self.turn(key, s, axis, d)
                if t:
                    pose.setdefault(t[0], []).append((t[1], t[2]))
            text.append(f"{key}{'.' + side if side else ''} {axis}{d:+g}")
        return pose, text

    def extra_pose(self, entry, value):
        """An extra-bone limit entry at a value: every bone it names, each about its own axis."""
        pose = {}
        for b, v in entry["bones"].items():
            ax = self.node_axis(b, v)
            if ax is not None and b in self.bones:
                pose.setdefault(b, []).append((ax, value))
        return pose

    def reset(self):
        for pb in self.arm.pose.bones:
            pb.rotation_quaternion = Quaternion()
            pb.location = Vector()
            pb.scale = Vector((1, 1, 1))

    def play(self, action_name, frame):
        act = self.actions.get(action_name)
        self.reset()
        if act:
            self.arm.pose.apply_pose_from_action(act, evaluation_time=frame)
        return act is not None

    def base(self):
        """The standing pose: the 'stand' clip's first frame, or the rest pose."""
        if not self.play("stand", self.actions["stand"].frame_range[0] if "stand" in self.actions else 1):
            self.reset()

    def apply(self, pose, base=True):
        if base:
            self.base()
        for b, turns in pose.items():
            pb = self.arm.pose.bones.get(b)
            if not pb:
                continue
            inv = self.arm.data.bones[b].matrix_local.to_3x3().inverted()
            q = Quaternion()
            for axis, deg in turns:
                q = Quaternion((inv @ axis).normalized(), math.radians(deg)) @ q
            pb.rotation_quaternion = q
        bpy.context.view_layer.update()

    # ------------------------------------------------------------------ face

    def face(self, weights, vrm=True):
        """Set expressions {name: weight}. With vrm=True the overrides apply as a VRM 1.0
        player applies them (block: x0 while the expression is on; blend: x(1 - weight))."""
        mult = {"blink": 1.0, "mouth": 1.0, "look": 1.0}
        if vrm:
            for n, w in weights.items():
                if n not in self.override or w <= 0:
                    continue
                for slot, mode in zip(("blink", "mouth", "look"), self.override[n]):
                    amount = 1.0 if mode == "block" else (w if mode == "blend" else 0.0)
                    mult[slot] *= 1.0 - amount
        for kn, kbs in self.key_blocks.items():
            if kn in self.face_keys:
                # a custom key (a body shape, or the smile) goes back to the value the build left it at,
                # so that one tile's smile does not stay on in the tiles after it
                for kb in kbs:
                    kb.value = self.kb_rest.get(kb.as_pointer(), 0.0) if kn in self.custom_keys else 0.0
        acc = {}
        for n, w in weights.items():
            m = mult["blink"] if n in BLINK else mult["mouth"] if n in MOUTH else mult["look"] if n in LOOK else 1.0
            for kn, bw in self.expr.get(n, []):
                acc[kn] = acc.get(kn, 0.0) + w * m * bw
        for kn, val in acc.items():
            for kb in self.key_blocks.get(kn, []):
                kb.value = min(kb.slider_max, val)
        bpy.context.view_layer.update()

    def clip_face(self, clip_name):
        """The face tracks of clips/<name>.vrma as fn(t seconds) -> {expression: weight}."""
        path = os.path.join(self.out_dir, "clips", clip_name + ".vrma")
        if not os.path.exists(path):
            return None
        g = gltf.Glb(path)
        ext = g.ext("VRMC_vrm_animation") or {}
        ex = {}
        for grp in ("preset", "custom"):
            for k, v in ext.get("expressions", {}).get(grp, {}).items():
                ex[v["node"]] = k
        look = ext.get("lookAt", {}).get("node")
        tracks = []
        for a in g.json.get("animations", [])[:1]:
            for c in a["channels"]:
                n = c["target"]["node"]
                if n in ex or n == look:
                    smp = a["samplers"][c["sampler"]]
                    tracks.append((ex.get(n, "lookAt"), g.accessor(smp["input"]).ravel(), g.accessor(smp["output"]).astype(np.float64)))
        if not tracks:
            return None
        hr = self.look_range.get("rangeMapHorizontalOuter", 25)
        vu = self.look_range.get("rangeMapVerticalUp", 20)
        vd = self.look_range.get("rangeMapVerticalDown", 20)

        def fn(t):
            out = {}
            for name, ts, vals in tracks:
                i = int(np.clip(np.searchsorted(ts, t), 0, len(ts) - 1))
                v = vals[i]
                if name != "lookAt":
                    out[name] = float(v[0])
                    continue
                f = gltf.quat_matrix(v / np.linalg.norm(v)) @ np.array([0, 0, 1.0])
                yaw = math.degrees(math.atan2(f[0], f[2]))
                pitch = math.degrees(math.asin(max(-1, min(1, f[1]))))
                if yaw > 0:
                    out["lookLeft"] = min(1, yaw / hr)
                elif yaw < 0:
                    out["lookRight"] = min(1, -yaw / hr)
                if pitch > 0:
                    out["lookUp"] = min(1, pitch / vu)
                elif pitch < 0:
                    out["lookDown"] = min(1, -pitch / vd)
            return out
        return fn

    def clip_frames(self, name):
        act = self.actions[name]
        a, b = int(act.frame_range[0]), int(act.frame_range[1])
        loops = bool(self.clip_spec.get(name, {}).get("loops", False))
        return a, b, loops

    # ------------------------------------------------------------------ geometry

    def verts(self, o):
        dg = bpy.context.evaluated_depsgraph_get()
        ev = o.evaluated_get(dg)
        me = ev.to_mesh()
        co = np.empty(len(me.vertices) * 3, dtype=np.float64)
        me.vertices.foreach_get("co", co)
        tri = np.empty(len(me.loop_triangles) * 3, dtype=np.int32)
        me.loop_triangles.foreach_get("vertices", tri)
        ev.to_mesh_clear()
        co = co.reshape(-1, 3)
        m = np.array(o.matrix_world)
        co = co @ m[:3, :3].T + m[:3, 3]
        return co, tri.reshape(-1, 3)

    def all_verts(self, step=1):
        return np.concatenate([self.verts(o)[0][::step] for o in self.meshes])

    def dominant(self, o):
        """For each vertex of o, the name of the bone with the largest weight."""
        if o.name in self._dominant:
            return self._dominant[o.name]
        names = {g.index: g.name for g in o.vertex_groups}
        out = []
        for v in o.data.vertices:
            best = max(v.groups, key=lambda g: g.weight, default=None)
            out.append(names.get(best.group) if best is not None else None)
        self._dominant[o.name] = np.array(out, dtype=object)
        return self._dominant[o.name]

    def bone_verts(self, bones):
        """World positions of the vertices weighted mostly to any of these bones (descendants not included)."""
        bones = set(b for b in bones if b)
        parts = []
        for o in self.meshes:
            d = self.dominant(o)
            mask = np.isin(d, list(bones))
            if mask.any():
                parts.append(self.verts(o)[0][mask])
        return np.concatenate(parts) if parts else np.zeros((0, 3))

    def chain(self, root):
        """A bone and every bone below it."""
        b = self.arm.data.bones.get(root)
        return [root] + [c.name for c in b.children_recursive] if b else []

    def head_bones(self):
        """The head bone without the chains hanging from it (feelers, gills)."""
        return [self.bone("head")]

    def key_verts(self, key, threshold=0.001):
        """World positions (at the current pose, face reset) of vertices a shape key moves."""
        out = []
        for o in self.meshes:
            sk = o.data.shape_keys
            if not sk or key not in sk.key_blocks:
                continue
            kb, base = sk.key_blocks[key], sk.key_blocks[0]
            a = np.empty(len(kb.data) * 3)
            b = np.empty(len(base.data) * 3)
            kb.data.foreach_get("co", a)
            base.data.foreach_get("co", b)
            moved = np.linalg.norm((a - b).reshape(-1, 3), axis=1) > threshold
            if moved.any():
                out.append(self.verts(o)[0][moved])
        return np.concatenate(out) if out else np.zeros((0, 3))

    # ------------------------------------------------------------------ overlaps

    def single_bone(self, o):
        d = set(self.dominant(o))
        if len(d) != 1:
            return None
        b = d.pop()
        # rigid only if every weighted vertex has one group
        return b if all(len(v.groups) == 1 for v in o.data.vertices) else None

    def trees(self):
        out = {}
        for o in self.meshes:
            co, tri = self.verts(o)
            out[o.name] = (BVHTree.FromPolygons(co.tolist(), tri.tolist(), epsilon=0.0), co, tri)
        return out

    def overlap_reference(self, radius):
        """Contacts present at rest (T-pose) and standing: these are by construction (an arm
        entering the body, a face on the head). Triangles within radius of them stay allowed."""
        ref = {}
        for setup in ("rest", "stand"):
            self.reset() if setup == "rest" else self.base()
            bpy.context.view_layer.update()
            tr = self.trees()
            for a, b in self._pairs(tr):
                hits = tr[a][0].overlap(tr[b][0])
                if not hits:
                    continue
                r = ref.setdefault((a, b), (set(), set()))
                r[0].update(i for i, _ in hits)
                r[1].update(j for _, j in hits)
        self.reset()
        bpy.context.view_layer.update()
        tr = self.trees()  # rest-pose triangle centres, to grow each contact by radius
        self._allowed = {}
        for (a, b), (ia, ib) in ref.items():
            self._allowed[(a, b)] = (self._grow(tr[a], ia, radius), self._grow(tr[b], ib, radius))
        self._ref_pairs = sorted(ref)

    def _grow(self, t, idx, radius):
        _, co, tri = t
        cen = co[tri].mean(1)
        kd = KDTree(len(idx))
        for k, i in enumerate(idx):
            kd.insert(cen[i], k)
        kd.balance()
        return {i for i in range(len(cen)) if kd.find(cen[i])[2] <= radius}

    def _pairs(self, tr):
        names = sorted(tr)
        rig = {n: self.single_bone(bpy.data.objects[n]) for n in names}
        for i, a in enumerate(names):
            for b in names[i + 1:]:
                if rig[a] and rig[a] == rig[b]:
                    continue  # both rigid on one bone: they never move apart
                yield a, b

    def overlaps(self):
        """New contacts in the current pose: [(part a, part b, triangle pairs)], ignoring
        triangles near contacts that exist at rest (see overlap_reference)."""
        tr = self.trees()
        out = []
        for a, b in self._pairs(tr):
            hits = tr[a][0].overlap(tr[b][0])
            if not hits:
                continue
            al = self._allowed.get((a, b))
            if al:
                hits = [(i, j) for i, j in hits if i not in al[0] or j not in al[1]]
            if hits:
                out.append((a, b, len(hits)))
        return out


# ---------------------------------------------------------------------- rendering


class Renderer:
    """EEVEE tiles in neutral light (the builders' and the reviewer's set-up), cached by content."""

    def __init__(self, fig, tiles_dir, scale=1.0, samples=24):
        self.fig, self.scale, self.dir = fig, scale, tiles_dir
        os.makedirs(tiles_dir, exist_ok=True)
        sc = bpy.context.scene
        self.sc = sc
        sc.render.engine = "BLENDER_EEVEE"
        sc.render.film_transparent = False
        sc.view_settings.view_transform = "Standard"
        sc.view_settings.look = "None"
        sc.eevee.taa_render_samples = max(8, round(samples * min(1.0, scale)))
        try:
            sc.eevee.use_shadows = True
        except AttributeError:
            pass
        sc.view_settings.exposure = 0.0
        sc.view_settings.gamma = 1.0
        # Colour fidelity (R3-11): round 3's lights rendered the axolotl's
        # belly texel #EFA6BD as #FFFFFF. The world now lights the figure at
        # 0.3 and shows as the backdrop at full strength (Light Path: camera
        # rays see the backdrop), the lights are about 40 % of before, and
        # every shadow is jittered (soft, no grain). A painted colour then
        # renders close to itself where it faces the camera (#EFA6BD as
        # #ECA8BF). Same set-up as figures/common/render.py.
        world = bpy.data.worlds.new("review-tools")
        world.use_nodes = True
        nt = world.node_tree
        for nd in list(nt.nodes):
            nt.nodes.remove(nd)
        wout = nt.nodes.new("ShaderNodeOutputWorld")
        lp = nt.nodes.new("ShaderNodeLightPath")
        lit, shown = nt.nodes.new("ShaderNodeBackground"), nt.nodes.new("ShaderNodeBackground")
        for b, k in ((lit, 0.3), (shown, 1.0)):
            b.inputs["Color"].default_value = hex_rgb(BG)
            b.inputs["Strength"].default_value = k
        mix = nt.nodes.new("ShaderNodeMixShader")
        nt.links.new(lp.outputs["Is Camera Ray"], mix.inputs["Fac"])
        nt.links.new(lit.outputs[0], mix.inputs[1])
        nt.links.new(shown.outputs[0], mix.inputs[2])
        nt.links.new(mix.outputs[0], wout.inputs["Surface"])
        sc.world = world
        self.coll = bpy.data.collections.new("review-tools")
        sc.collection.children.link(self.coll)
        for o in bpy.data.objects:  # lights or cameras saved in the .blend would change the look
            if o.type in ("LIGHT", "CAMERA") and o.name not in self.coll.objects:
                o.hide_render = True
        h = fig.height if hasattr(fig, "height") else 0.9
        s = h / 0.9  # the builders' lights were placed for a figure about 0.9 m tall
        self.light("key", (-1.6 * s, -2.4 * s, 2.4 * s), 110 * s * s, 2.5 * s)
        self.light("fill", (2.2 * s, -1.6 * s, 1.2 * s), 35 * s * s, 3.0 * s, (0.95, 0.97, 1.0))
        self.light("rim", (0.6 * s, 2.4 * s, 2.0 * s), 80 * s * s, 2.0 * s)
        self.shadow(0.47 * s)
        cd = bpy.data.cameras.new("review-tools-cam")
        self.cam = bpy.data.objects.new("review-tools-cam", cd)
        self.coll.objects.link(self.cam)
        cd.sensor_fit = "VERTICAL"
        cd.sensor_height = 24
        cd.clip_start, cd.clip_end = 0.01, 100
        sc.camera = self.cam
        cu = bpy.data.curves.new("review-tools-label", "FONT")
        self.label = bpy.data.objects.new("review-tools-label", cu)
        self.coll.objects.link(self.label)
        m = bpy.data.materials.new("review-tools-label")
        m.use_nodes = True
        nt = m.node_tree
        for nd in list(nt.nodes):
            nt.nodes.remove(nd)
        em = nt.nodes.new("ShaderNodeEmission")
        em.inputs["Color"].default_value = hex_rgb(INK)
        out = nt.nodes.new("ShaderNodeOutputMaterial")
        nt.links.new(em.outputs[0], out.inputs["Surface"])
        cu.materials.append(m)
        self.label.parent = self.cam
        # a pale strip behind the label, so text never sits on the figure
        bm = bpy.data.meshes.new("review-tools-band")
        bm.from_pydata([(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)], [], [(0, 1, 2, 3)])
        mb = bpy.data.materials.new("review-tools-band")
        mb.use_nodes = True
        nt = mb.node_tree
        for nd in list(nt.nodes):
            nt.nodes.remove(nd)
        em = nt.nodes.new("ShaderNodeEmission")
        em.inputs["Color"].default_value = hex_rgb("#E6E9EE")
        out = nt.nodes.new("ShaderNodeOutputMaterial")
        nt.links.new(em.outputs[0], out.inputs["Surface"])
        bm.materials.append(mb)
        self.band = bpy.data.objects.new("review-tools-band", bm)
        self.coll.objects.link(self.band)
        self.band.parent = self.cam
        self.code = hashlib.sha1(open(__file__, "rb").read() + open(sys.argv[sys.argv.index("--python") + 1] if "--python" in sys.argv else __file__, "rb").read()).hexdigest()[:8]
        self.blend_stamp = str(os.path.getmtime(bpy.data.filepath)) if bpy.data.filepath else ""
        # R4-11: less render grain. More shadow rays and a wider soft filter
        # on top of the jitter (the grain under a big head looked like
        # texture noise), and see-through materials (wings) blended in their
        # faces' order, as glTF BLEND draws them, instead of dithered speckle.
        # (The tools read the built .blend; materials.set_texture names the
        # cut-out node "cutout".)
        for attr, val in (("shadow_ray_count", 3), ("shadow_step_count", 12)):
            if hasattr(sc.eevee, attr):
                setattr(sc.eevee, attr, val)
        for m in bpy.data.materials:
            node = m.node_tree.nodes.get("Principled BSDF") if m.use_nodes and m.node_tree else None
            # a hard cut-out (glTF MASK, the "cutout" node) has no speckle; it stays
            if node and node.inputs["Alpha"].is_linked and m.surface_render_method == "DITHERED" \
                    and not m.node_tree.nodes.get("cutout"):
                m.surface_render_method = "BLENDED"
                if hasattr(m, "use_transparency_overlap"):
                    m.use_transparency_overlap = True

    def light(self, name, loc, energy, size, colour=(1, 1, 1)):
        ld = bpy.data.lights.new("review-tools-" + name, "AREA")
        ob = bpy.data.objects.new("review-tools-" + name, ld)
        self.coll.objects.link(ob)
        ld.energy, ld.color, ld.size = energy, colour, size
        try:
            ld.use_shadow_jitter = True  # soft shadows without grain (R3-11)
        except AttributeError:
            pass
        if hasattr(ld, "shadow_filter_radius"):
            ld.shadow_filter_radius = 2.0  # R4-11
        ob.location = loc
        d = Vector((0, 0, 0.4)) - Vector(loc)
        ob.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()

    def shadow(self, r):
        """A soft dark disc under the feet, as on the builders' sheets."""
        me = bpy.data.meshes.new("review-tools-shadow")
        n = 48
        verts = [(0, 0, 0.001)] + [(math.cos(i / n * math.tau) * r * 0.9, math.sin(i / n * math.tau) * r * 0.64, 0.001) for i in range(n)]
        me.from_pydata(verts, [], [(0, 1 + i, 1 + (i + 1) % n) for i in range(n)])
        m = bpy.data.materials.new("review-tools-shadow")
        m.use_nodes = True
        nt = m.node_tree
        for nd in list(nt.nodes):
            nt.nodes.remove(nd)
        out = nt.nodes.new("ShaderNodeOutputMaterial")
        mix = nt.nodes.new("ShaderNodeMixShader")
        tr = nt.nodes.new("ShaderNodeBsdfTransparent")
        em = nt.nodes.new("ShaderNodeEmission")
        em.inputs["Color"].default_value = (0, 0, 0, 1)
        tc = nt.nodes.new("ShaderNodeTexCoord")
        grad = nt.nodes.new("ShaderNodeTexGradient")
        grad.gradient_type = "SPHERICAL"
        mp = nt.nodes.new("ShaderNodeMapping")
        mp.inputs["Scale"].default_value = (1.0 / (r * 0.9), 1.0 / (r * 0.64), 1)
        ramp = nt.nodes.new("ShaderNodeValToRGB")
        ramp.color_ramp.elements[0].color = (0, 0, 0, 1)
        ramp.color_ramp.elements[1].color = (0.28, 0.28, 0.28, 1)
        nt.links.new(tc.outputs["Object"], mp.inputs["Vector"])
        nt.links.new(mp.outputs["Vector"], grad.inputs["Vector"])
        nt.links.new(grad.outputs["Fac"], ramp.inputs["Fac"])
        nt.links.new(ramp.outputs["Color"], mix.inputs["Fac"])
        nt.links.new(tr.outputs[0], mix.inputs[1])
        nt.links.new(em.outputs[0], mix.inputs[2])
        nt.links.new(mix.outputs[0], out.inputs["Surface"])
        m.surface_render_method = "BLENDED"
        me.materials.append(m)
        ob = bpy.data.objects.new("review-tools-shadow", me)
        self.coll.objects.link(ob)
        self.shadow_ob = ob

    # ------------------------------------------------------------------ camera

    @staticmethod
    def direction(az, el):
        a, e = math.radians(az), math.radians(el)
        return Vector((math.sin(a) * math.cos(e), -math.cos(a) * math.cos(e), math.sin(e)))

    def fit(self, pts, az, el, w, h, lens=60, margin=0.86):
        """Target and distance so that the points fill the frame (w x h px) seen from az, el."""
        pts = np.asarray(pts)
        lo, hi = pts.min(0), pts.max(0)
        t = (lo + hi) / 2
        d = -np.array(self.direction(az, el))  # camera to target
        up0 = np.array([0, 0, 1.0]) if abs(d[2]) < 0.99 else np.array([0, 1.0, 0])
        right = np.cross(d, up0)
        right /= np.linalg.norm(right)
        up = np.cross(right, d)
        o = pts - t
        x, y, z = o @ right, o @ up, o @ d
        tv = 12.0 / lens * margin
        th = tv * w / h
        dist = max(np.max(np.abs(x) / th - z), np.max(np.abs(y) / tv - z), 0.05)
        return Vector(t.tolist()), float(dist)

    def aim(self, target, az, el, dist, lens=60):
        self.cam.location = Vector(target) + self.direction(az, el) * dist
        self.cam.rotation_euler = (Vector(target) - self.cam.location).to_track_quat("-Z", "Y").to_euler()
        self.cam.data.lens = lens

    def set_label(self, text, w, h):
        self.label.data.body = text or ""
        self.label.hide_render = not text
        dist = 0.5
        vh = 2 * dist * math.tan(math.atan(self.cam.data.sensor_height / 2 / self.cam.data.lens))
        vw = vh * w / h
        px = max(11, 15 * self.scale)  # text height in pixels, readable at --scale 0.5
        self.label.data.size = vh * px / h
        self.label.data.align_y = "BOTTOM"  # several lines grow upwards from the bottom edge
        self.label.location = (-vw / 2 + vh * 6 / h, -vh / 2 + vh * 6 / h, -dist)
        self.label.rotation_euler = (0, 0, 0)
        lines = text.count("\n") + 1 if text else 0
        bh = (lines * px * 1.25 + 8) / h * vh  # the same band the framing keeps free
        d2 = dist * 1.002
        self.band.location = (-vw / 2 * 1.01 * 1.002, -vh / 2 * 1.002, -d2)
        self.band.scale = (vw * 1.02 * 1.002, bh * 1.002, 1)
        self.band.hide_render = not text

    def floor_row(self):
        """Pixel row (from the bottom, 0..1) of the floor line z = 0 below the figure's centre."""
        p = world_to_camera_view(self.sc, self.cam, Vector((0, 0, 0)))
        return p.y

    def project(self, pts, w, h):
        """World points to pixel coordinates (x right, y up) in a w x h render."""
        out = []
        for p in pts:
            c = world_to_camera_view(self.sc, self.cam, Vector(p))
            out.append((c.x * w, c.y * h))
        return np.array(out)

    # ------------------------------------------------------------------ tiles

    def tile(self, name, key, text, w, h, scaled=True):
        """Render the current scene to a cached tile. key: anything that, with the camera, fixes the picture."""
        if scaled:
            w, h = max(16, round(w * self.scale)), max(16, round(h * self.scale))
        cam = (tuple(round(x, 4) for x in self.cam.location), tuple(round(x, 4) for x in self.cam.rotation_euler), self.cam.data.lens)
        blob = json.dumps([key, cam, text, w, h, self.code, self.blend_stamp, self.sc.eevee.taa_render_samples], default=str)
        hsh = hashlib.sha1(blob.encode()).hexdigest()[:10]
        path = os.path.join(self.dir, re.sub(r"[^A-Za-z0-9._-]+", "-", name)[:60] + "-" + hsh + ".png")
        if not os.path.exists(path):
            self.set_label(text, w, h)
            sc = self.sc
            sc.render.resolution_x, sc.render.resolution_y = w, h
            sc.render.resolution_percentage = 100
            sc.render.image_settings.file_format = "PNG"
            sc.render.filepath = path
            bpy.ops.render.render(write_still=True)
        return path

    def caption(self, text, w, h=None):
        """A strip with only text on it (for titles and labels under small tiles)."""
        h = h or max(22, round(30 * self.scale))
        hidden = [o for o in self.fig.meshes if not o.hide_render]
        for o in hidden:
            o.hide_render = True
        self.shadow_ob.hide_render = True
        self.aim((0, 0, -50), 0, 0, 1)
        try:
            return self.tile("caption-" + text[:30], ["caption", text], text, w, h, scaled=False)
        finally:
            for o in hidden:
                o.hide_render = False
            self.shadow_ob.hide_render = False


def load_px(path):
    im = bpy.data.images.load(path, check_existing=False)
    w, h = im.size
    a = np.array(im.pixels[:], dtype=np.float32).reshape(h, w, 4)
    bpy.data.images.remove(im)
    return a


def montage(rows, out, bg=BG, pad=8):
    """rows: list of rows, each a list of items {path, overlay: [(y 0..1 from bottom, rgb)], enlarge: int}.
    Rows are stacked top to bottom; tiles keep their sizes. Writes a PNG."""
    rows = [[it for it in r if it] for r in rows]
    rows = [r for r in rows if r]
    grid = []
    for r in rows:
        line = []
        for it in r:
            a = load_px(it["path"])
            k = it.get("enlarge", 1)
            if k > 1:
                a = np.kron(a, np.ones((k, k, 1), dtype=np.float32))
            for y, rgb in it.get("overlay", []):
                row = int(round(y * a.shape[0]))
                if 0 <= row < a.shape[0]:
                    t = max(1, a.shape[0] // 300)
                    a[max(0, row - t):row + t, :, :3] = rgb
            line.append(a)
        grid.append(line)
    W = max(sum(a.shape[1] for a in line) + pad * (len(line) + 1) for line in grid)
    H = sum(max(a.shape[0] for a in line) for line in grid) + pad * (len(grid) + 1)
    srgb = [int(bg.lstrip("#")[i:i + 2], 16) / 255 for i in (0, 2, 4)] + [1.0]
    sheet = np.ones((H, W, 4), dtype=np.float32) * np.array(srgb, dtype=np.float32)
    y = H - pad
    for line in grid:
        rh = max(a.shape[0] for a in line)
        x = pad
        for a in line:
            sheet[y - a.shape[0]:y, x:x + a.shape[1]] = a
            x += a.shape[1] + pad
        y -= rh + pad
    img = bpy.data.images.new("review-tools-sheet", W, H, alpha=True)
    img.colorspace_settings.name = "sRGB"
    img.pixels = sheet.ravel()
    img.filepath_raw = out
    img.file_format = "PNG"
    img.save()
    bpy.data.images.remove(img)
    return out


def chunk(items, n):
    return [items[i:i + n] for i in range(0, len(items), n)]
