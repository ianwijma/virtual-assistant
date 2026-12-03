"""Export with the VRM Add-on for Blender: the model as VRM 1.0 and each clip
as VRM Animation.

- `<id>.vrm`: the model; its springs (with an end node at each chain's tip,
  the hips as centre, colliders on the head and the body), expressions (the
  presets, and a custom expression per body shape key such as `bodySlim`),
  look-at with its origin between the eyes, sparse morph targets; and, as
  plain glTF animations named after the clips, the part tracks: the extra
  bones (wings, feelers, gills, tail, stinger) of every clip, nothing else.
- `clips/<clip>.vrma`: the humanoid bones of a clip, and the face a state
  shows with it (CLIP_FACE in the figure) as expression tracks and a
  look-at (gaze) track.
- `<id>.glb` only with `--debug-glb`: the model with every clip on every
  bone, as plain glTF, for review. It is also the source of the part tracks.

For export the parts are joined: everything always shown becomes one
skinned mesh named after the figure; each option group (a stripe set, a
wing set, an accessory) becomes one mesh named after the group, so a
manifest option shows or hides it by that name.

Writes to <out>/: <id>.vrm, clips/<clip>.vrma, export.json (and <id>.glb).
"""

import json
import math
import os
import tempfile

import bmesh
import bpy
from mathutils import Matrix, Vector

from . import anim, geom, gltfpost, rig

ADDON = "bl_ext.blender_org.vrm"

# expression -> (shape keys, overrides) ; overrides as (blink, lookAt, mouth).
# The moods never mute the mouth (the visemes are made to add onto every
# mood's mouth, face.mouth_shapes) and the open-eyed moods never stop a
# blink; only the closed-eye laugh (happy) blocks it (R1-17). Relaxed's eyes
# are open under a lowered lid, and a blink closes them (R4-01). The blinks
# blend look-at out (overrideLookAt "blend": a VRM player scales the look-at
# expressions by 1 - blink), so a blink is never a sideways slit; the face's
# blink lids close it cleanly even without that (face.blink_layers).
BLINK_OVERRIDES = ("none", "blend", "none")
PRESETS = {
    "happy": (["happy"], ("block", "none", "none")),
    "angry": (["angry"], ("none", "none", "none")),
    "sad": (["sad"], ("none", "none", "none")),
    "relaxed": (["relaxed"], ("none", "none", "none")),
    "surprised": (["surprised"], ("none", "none", "none")),
    "aa": (["aa"], None), "ih": (["ih"], None), "ou": (["ou"], None), "ee": (["ee"], None), "oh": (["oh"], None),
    "blink": (["blinkLeft", "blinkRight"], BLINK_OVERRIDES),
    "blinkLeft": (["blinkLeft"], BLINK_OVERRIDES), "blinkRight": (["blinkRight"], BLINK_OVERRIDES),
    "lookUp": (["lookUp"], None), "lookDown": (["lookDown"], None),
    "lookLeft": (["lookLeft"], None), "lookRight": (["lookRight"], None),
}
ADDON_PRESET = {"blinkLeft": "blink_left", "blinkRight": "blink_right", "lookUp": "look_up",
                "lookDown": "look_down", "lookLeft": "look_left", "lookRight": "look_right"}
LOOKS = ("lookUp", "lookDown", "lookLeft", "lookRight")

# the springs' default gravity power (straight down), and the hands' colliders
SPRING_GRAVITY = 0.08
HAND_COLLIDER_RADIUS = 0.04 / geom.UNIT   # kit: a 4 cm sphere in each hand

# Blender (x left, y back, z up) to glTF and VRM (x left, y up, z forward)
TO_GLTF = Matrix(((1, 0, 0), (0, 0, 1), (0, -1, 0)))


def join(objs, name):
    if not objs:
        return None
    ctx = {"active_object": objs[0], "selected_editable_objects": objs, "selected_objects": objs}
    with bpy.context.temp_override(**ctx):
        bpy.ops.object.join()
    ob = objs[0]
    ob.name = name
    ob.data.name = name
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.triangulate(bm, faces=bm.faces, quad_method="BEAUTY", ngon_method="BEAUTY")
    bm.to_mesh(ob.data)
    bm.free()
    for kb in (ob.data.shape_keys.key_blocks if ob.data.shape_keys else []):
        kb.value = 0.0
    return ob


def prepare(fig):
    """Join the parts into export meshes. Returns {mesh name: object}."""
    from . import pipeline
    for ob in pipeline.figure_objects():
        ob.hide_render = ob.hide_viewport = False
        ob.hide_set(False)
    groups = {}
    for ob in pipeline.figure_objects():
        groups.setdefault(ob.get("group", "always"), []).append(ob)
    out = {}
    for g, objs in groups.items():
        name = fig.ID if g == "always" else g
        # a part's `order` sets where its faces go in the joined mesh: a
        # see-through part drawn in one call draws in face order (hind
        # wings first, the fore wings over them)
        objs.sort(key=lambda o: (o.name != "body", o.get("order", 0), o.name))
        out[name] = join(objs, name)
    return out


# --------------------------------------------------------------------------
# Look-at


def eye_point(fig):
    """The point between the eyes, in Blender armature space: the middle of
    the two eyes' centres on the head surface."""
    from . import face
    spec = getattr(fig, "FACE", None)
    if spec is None or not hasattr(fig, "HEAD_C"):
        return None
    head = fig.head_surface() if hasattr(fig, "head_surface") else face.HeadSurface(fig.HEAD_C, fig.HEAD_R)
    pts = [head.frame(s * spec.eye_x, spec.eye_y)[0] for s in (1, -1)]
    return geom.K(tuple((pts[0] + pts[1]) / 2))


# --------------------------------------------------------------------------
# Springs


def spring_specs(fig):
    """The figure's spring chains (see rig.spring_chains)."""
    return rig.spring_chains(fig)


def end_name(bone):
    """feeler.L.3 -> feeler.L.end, tail.4 -> tail.end (see rig.EXTRA_NAME)."""
    m = rig.EXTRA_NAME.match(bone)
    kind, side = (m.group("kind"), m.group("side")) if m else (bone, None)
    return f"{kind}.{side}.end" if side else f"{kind}.end"


def add_spring_ends(arm, springs):
    """VRM swings every joint of a chain but the last, which only gives the
    tip's position. Add an end node (a bone that deforms nothing) at the tip
    of each chain, so its last real bone swings too. Returns the end names."""
    ends = []
    bpy.context.view_layer.objects.active = arm
    arm.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")
    eb = arm.data.edit_bones
    for spec in springs:
        if not spec.get("end", True):
            continue
        last = eb[spec["bones"][-1]]
        name = end_name(last.name)
        e = eb.get(name) or eb.new(name)
        d = last.tail - last.head
        e.head = last.tail
        e.tail = last.tail + d * 0.25
        e.roll = last.roll
        e.parent = last
        e.use_connect = False
        e.use_deform = False
        spec["bones"] = list(spec["bones"]) + [name]
        ends.append(name)
    bpy.ops.object.mode_set(mode="OBJECT")
    for pb in arm.pose.bones:
        pb.rotation_mode = "QUATERNION"
    return ends


def default_colliders(fig, arm):
    """A sphere in the head and a capsule along the body, in kit units
    unless a figure gives COLLIDERS = [dict(name=, bone=, centre=(kit),
    tail=(kit) for a capsule, radius=kit)]."""
    if hasattr(fig, "COLLIDERS"):
        return [dict(c) for c in fig.COLLIDERS] + hand_colliders(fig, arm)
    b = arm.data.bones
    up = 1 / geom.UNIT

    def kit(v):  # Blender back to kit, for one place to read sizes
        return (v.x * up, v.z * up, -v.y * up)
    out = []
    if hasattr(fig, "HEAD_C"):
        out.append(dict(name="head", bone="head", centre=tuple(fig.HEAD_C), radius=min(fig.HEAD_R)))
    out.append(dict(name="body", bone="spine", centre=kit(b["hips"].head_local), tail=kit(b["neck"].head_local),
                    radius=getattr(fig, "BODY_COLLIDER_RADIUS", 0.45)))
    out += hand_colliders(fig, arm)
    return out


def hand_colliders(fig, arm):
    """A sphere in each hand (the middle of the hand bone), so a waving hand
    pushes a feeler or a gill aside instead of passing through (R1-25).
    HAND_COLLIDERS = False in a figure leaves them out."""
    if not getattr(fig, "HAND_COLLIDERS", True):
        return []
    up = 1 / geom.UNIT
    out = []
    for side in ("L", "R"):
        bn = f"hand.{side}"
        if bn not in arm.data.bones:
            continue
        bone = arm.data.bones[bn]
        c = (bone.head_local + bone.tail_local) / 2
        out.append(dict(name=f"hand.{side}", bone=bn, centre=(c.x * up, c.z * up, -c.y * up),
                        radius=getattr(fig, "HAND_COLLIDER_RADIUS", HAND_COLLIDER_RADIUS)))
    return out


def _seg_dist(p, a, b):
    ab = b - a
    t = 0.0 if ab.length_squared == 0 else max(0.0, min(1.0, (p - a).dot(ab) / ab.length_squared))
    return (p - (a + ab * t)).length


def fit_colliders(colliders, arm, springs, margin=0.005):
    """Shrink each collider so that no spring joint lies in it at rest
    (joint radius and a margin clear), or the spring would droop standing
    still. Radii in metres; returns a report."""
    pts = []
    for spec in springs:
        hit = spec.get("radius", 0.01)
        for bn in spec["bones"][1:]:
            pts.append((arm.data.bones[bn].head_local.copy(), hit, bn))
    rep = []
    for c in colliders:
        want = c["radius"] * geom.UNIT
        a = geom.K(c["centre"])
        b = geom.K(c["tail"]) if c.get("tail") else None
        r, by = want, None
        for p, hit, bn in pts:
            d = (p - a).length if b is None else _seg_dist(p, a, b)
            if d - hit - margin < r:
                r, by = max(0.0, d - hit - margin), bn
        c["radius_m"] = r
        rep.append(dict(name=c["name"], bone=c["bone"], shape="capsule" if b is not None else "sphere",
                        wanted=round(want, 4), radius=round(r, 4), limited_by=by))
    return rep


def setup_springs(fig, arm, ext):
    sb = ext.spring_bone1
    sb.springs.clear()
    sb.collider_groups.clear()
    for c in list(sb.colliders):
        if c.bpy_object:
            bpy.data.objects.remove(c.bpy_object, do_unlink=True)
    sb.colliders.clear()
    springs = spring_specs(fig)
    ends = add_spring_ends(arm, springs)
    anim.rest(arm)
    bpy.context.view_layer.update()
    colliders = default_colliders(fig, arm)
    report = fit_colliders(colliders, arm, springs)
    groups = []
    for spec in colliders:
        if spec["radius_m"] <= 0.0:
            continue
        c = sb.add_collider(bpy.context, arm)
        c.node.bone_name = spec["bone"]
        pbm = arm.pose.bones[spec["bone"]].matrix.inverted()
        if spec.get("tail"):
            c.shape_type = "Capsule"
            c.shape.capsule.offset = tuple(pbm @ geom.K(spec["centre"]))
            c.shape.capsule.tail = tuple(pbm @ geom.K(spec["tail"]))
            c.shape.capsule.radius = spec["radius_m"]
        else:
            c.shape_type = "Sphere"
            c.shape.sphere.offset = tuple(pbm @ geom.K(spec["centre"]))
            c.shape.sphere.radius = spec["radius_m"]
        g = sb.add_collider_group()
        g.vrm_name = spec["name"]
        g.add_collider().collider_uuid = c.uuid
        groups.append(g)
    for spec in springs:
        sp = sb.springs.add()
        sp.vrm_name = spec["name"]
        sp.center.bone_name = "hips"
        for bn in spec["bones"]:
            j = sp.joints.add()
            j.node.bone_name = bn
            j.stiffness = spec.get("stiffness", 1.6)
            j.drag_force = spec.get("drag", 0.45)
            # a little gravity, so a chain settles downwards when the head tilts (R1-25)
            j.gravity_power = spec.get("gravity", SPRING_GRAVITY)
            j.hit_radius = spec.get("radius", 0.01)
        for g in groups:
            sp.add_collider_group().collider_group_uuid = g.uuid
    return dict(chains={s["name"]: s["bones"] for s in springs}, ends=ends, colliders=report)


# --------------------------------------------------------------------------
# The VRM settings


def camel(name):
    """body-slim -> bodySlim"""
    head, *rest = name.split("-")
    return head + "".join(w[:1].upper() + w[1:] for w in rest)


def shape_moves(ob, key, eps=1e-6):
    kb = ob.data.shape_keys.key_blocks[key]
    rel = kb.relative_key
    return any((a.co - b.co).length > eps for a, b in zip(kb.data, rel.data))


def setup_vrm(fig, arm, meshes, version="0.1.0"):
    from bl_ext.blender_org.vrm.editor.extension import get_armature_extension
    ext = get_armature_extension(arm.data)
    ext.spec_version = "1.0"
    v1 = ext.vrm1
    v1.humanoid.pose = "restPositionPose"  # modelled in T-pose already
    hb = v1.humanoid.human_bones
    for vrm_name, bone in rig.HUMANOID.items():
        getattr(hb, rig.ADDON_NAME[vrm_name]).node.bone_name = bone
    m = v1.meta
    m.vrm_name = fig.NAME
    m.version = version
    if not len(m.authors):
        a = m.authors.add()
        a.value = "virtual-assistant project"
    m.copyright_information = "CC BY-SA 4.0, virtual-assistant project"
    m.avatar_permission = "everyone"
    m.commercial_usage = "corporation"
    m.credit_notation = "required"
    m.allow_redistribution = True
    m.modification = "allowModificationRedistribution"
    m.other_license_url = "https://creativecommons.org/licenses/by-sa/4.0/"
    face = meshes[fig.ID]
    keys = {kb.name for kb in face.data.shape_keys.key_blocks}
    for preset, (names, ov) in PRESETS.items():
        ex = getattr(v1.expressions.preset, ADDON_PRESET.get(preset, preset))
        ex.morph_target_binds.clear()
        for n in names:
            if n in keys:
                b = ex.morph_target_binds.add()
                b.node.mesh_object_name = face.name
                b.index = n
                b.weight = 1.0
        if ov:
            ex.override_blink, ex.override_look_at, ex.override_mouth = ov
        if preset.startswith("blink"):
            ex.is_binary = False
    # body shape keys (body-slim, body-round) as custom expressions, each
    # binding every mesh the shape moves
    custom = {}
    for ob in meshes.values():
        for kb in (ob.data.shape_keys.key_blocks if ob and ob.data.shape_keys else []):
            if kb.name.startswith("body-") and shape_moves(ob, kb.name):
                custom.setdefault(kb.name, []).append(ob)
    v1.expressions.custom.clear()
    for key, obs in sorted(custom.items()):
        ex = v1.expressions.custom.add()
        ex.custom_name = camel(key)
        for ob in obs:
            b = ex.morph_target_binds.add()
            b.node.mesh_object_name = ob.name
            b.index = key
            b.weight = 1.0
    # the pointing mittens (family.HAND_POINT), each binding every mesh it moves
    from . import family as family_mod
    for key in family_mod.HAND_POINT.values():
        obs = [ob for ob in meshes.values() if ob and ob.data.shape_keys
               and ob.data.shape_keys.key_blocks.get(key) and shape_moves(ob, key)]
        if obs:
            ex = v1.expressions.custom.add()
            ex.custom_name = key
            for ob in obs:
                b = ex.morph_target_binds.add()
                b.node.mesh_object_name = ob.name
                b.index = key
                b.weight = 1.0
            custom[key] = obs
    # the face's own expressions (face.CUSTOM: smile), named as their keys
    from . import face as face_mod
    for key in getattr(fig, "FACE_CUSTOM", face_mod.CUSTOM):
        if key in keys and shape_moves(face, key):
            ex = v1.expressions.custom.add()
            ex.custom_name = key
            b = ex.morph_target_binds.add()
            b.node.mesh_object_name = face.name
            b.index = key
            b.weight = 1.0
            ov = getattr(face_mod, "CUSTOM_OVERRIDES", {}).get(key, ("none", "none", "none"))
            ex.override_blink, ex.override_look_at, ex.override_mouth = ov
            custom[key] = [face]
    la = v1.look_at
    la.type = "expression"
    head = arm.data.bones["head"]
    eye = eye_point(fig)
    if eye is not None:
        # the add-on stores this in the head bone's glTF axes (y up, z forward)
        la.offset_from_head_bone = tuple(TO_GLTF @ (eye - head.head_local))
    for rm, val in ((la.range_map_horizontal_inner, 25.0), (la.range_map_horizontal_outer, 25.0),
                    (la.range_map_vertical_down, 20.0), (la.range_map_vertical_up, 20.0)):
        rm.input_max_value = val
        rm.output_scale = 1.0
    springs = setup_springs(fig, arm, ext)
    return dict(custom_expressions={(camel(k) if k.startswith("body-") else k): [o.name for o in v]
                                    for k, v in custom.items()},
                look_at_offset=list(la.offset_from_head_bone), springs=springs)


def vrm_check(arm):
    """Run the add-on's own validation. Returns (errors, warnings)."""
    from bl_ext.blender_org.vrm.editor.validation import VrmValidationError, WM_OT_vrm_validator
    from bl_ext.blender_org.vrm.common.preferences import get_preferences
    get_preferences(bpy.context).export_invisibles = True
    if not hasattr(bpy.types.WindowManager, "figure_vrm_errors"):
        bpy.types.WindowManager.figure_vrm_errors = bpy.props.CollectionProperty(type=VrmValidationError)
    coll = bpy.context.window_manager.figure_vrm_errors
    coll.clear()
    WM_OT_vrm_validator.detect_errors(bpy.context, coll, arm.name)
    errs = [e.message for e in coll if e.severity == 0]
    warns = [e.message for e in coll if e.severity > 0]
    return errs, warns


# --------------------------------------------------------------------------
# The face of a clip, for VRM Animation


def expression(v1, name):
    ex = getattr(v1.expressions.preset, ADDON_PRESET.get(name, name), None)
    if ex is None:
        ex = next((c for c in v1.expressions.custom if c.custom_name == name), None)
    return ex


def all_expressions(v1):
    return [getattr(v1.expressions.preset, ADDON_PRESET.get(n, n)) for n in list(PRESETS) + ["neutral"]] + \
        list(v1.expressions.custom)


def key_face(fig, arm, v1, name, frames, loop):
    """Key the face CLIP_FACE gives this clip as expressions on the armature
    data's action (the add-on writes them as VRMA expression tracks).
    Returns (expression names, gaze) where gaze is None or [(time, quaternion
    xyzw)] for the VRMA lookAt node: lookUp/Down/Left/Right become a gaze
    direction relative to the head, as VRM Animation defines it (+Z ahead,
    yaw about Y towards +X the figure's left, pitch about X, extrinsic ZXY)."""
    face_fn = anim.clip_faces(fig).get(name)
    ad = arm.data
    if ad.animation_data is None:
        ad.animation_data_create()
    ad.animation_data.action = None
    v1.look_at.preview_target_bpy_object = None
    if not face_fn:
        return [], None
    keys = anim.key_times(frames, loop)
    faces = [(f, face_fn(t)) for f, t in keys]
    names = sorted({n for _, w in faces for n in w if n not in LOOKS})
    if names:
        fa = bpy.data.actions.new(f"{name}.face")
        ad.animation_data.action = fa
        for f, w in faces:
            for n in names:
                ex = expression(v1, n)
                ex.preview = max(0.0, min(1.0, w.get(n, 0.0)))
                ex.keyframe_insert("preview", frame=f)
        for fc in anim.fcurves(fa):
            for kp in fc.keyframe_points:
                kp.interpolation = "LINEAR"
    looks = [n for n in LOOKS if any(w.get(n, 0.0) for _, w in faces)]
    gaze = None
    if looks:
        from mathutils import Quaternion
        la = v1.look_at
        fps = bpy.context.scene.render.fps / bpy.context.scene.render.fps_base
        gaze = []
        for f, w in faces:
            yaw = math.radians((w.get("lookLeft", 0.0) - w.get("lookRight", 0.0))
                               * la.range_map_horizontal_outer.input_max_value)
            pitch = math.radians(w.get("lookUp", 0.0) * la.range_map_vertical_up.input_max_value
                                 - w.get("lookDown", 0.0) * la.range_map_vertical_down.input_max_value)
            # looking up turns +Z towards +Y: a negative turn about X
            q = Quaternion((0, 1, 0), yaw) @ Quaternion((1, 0, 0), -pitch)
            gaze.append(((f - faces[0][0]) / fps, (q.x, q.y, q.z, q.w)))
    return names + looks, gaze


def clear_face(fig, arm, v1):
    if arm.data.animation_data:
        fa = arm.data.animation_data.action
        arm.data.animation_data.action = None
        if fa:
            bpy.data.actions.remove(fa)
    for ex in all_expressions(v1):
        ex.preview = 0.0


# --------------------------------------------------------------------------
# Axes for the manifest


def node_world_rotations(js):
    """Rest world rotation (3x3, glTF axes) of every node, by name."""
    from mathutils import Quaternion
    nodes = js["nodes"]
    parent = {c: i for i, n in enumerate(nodes) for c in n.get("children", [])}
    cache = {}

    def w(i):
        if i not in cache:
            x, y, z, ww = nodes[i].get("rotation", [0, 0, 0, 1])
            q = Quaternion((ww, x, y, z))
            cache[i] = (w(parent[i]) @ q) if i in parent else q
        return cache[i]
    return {n.get("name"): w(i).to_matrix() for i, n in enumerate(nodes)}


def manifest_axes(js, arm, bones):
    """For each extra bone: the figure's rest-space axes x, y, z (Blender's,
    as poses use them) and the bone's own lx, ly, lz, written in the node's
    own local axes in the .vrm, for the manifest's drivers and limits."""
    rots = node_world_rotations(js)
    out = {}
    for bn in bones:
        if bn not in rots:
            continue
        rinv = rots[bn].transposed()
        ml = arm.data.bones[bn].matrix_local.to_3x3()
        ax = {}
        for k, v in (("x", (1, 0, 0)), ("y", (0, 1, 0)), ("z", (0, 0, 1))):
            ax[k] = [round(c, 3) for c in rinv @ (TO_GLTF @ Vector(v))]
            ax["l" + k] = [round(c, 3) for c in rinv @ (TO_GLTF @ (ml @ Vector(v)))]
        out[bn] = ax
    return out


# --------------------------------------------------------------------------


def export_glb(path, arm, fig):
    """Every clip on every bone, as plain glTF, each clip starting at 0."""
    for name in fig.CLIPS:
        tr = arm.animation_data.nla_tracks.new()
        tr.name = name
        tr.strips.new(name, 1, bpy.data.actions[name])
        tr.mute = True
    r = bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_visible=False, export_animations=True,
                                  export_animation_mode="NLA_TRACKS", export_force_sampling=True,
                                  export_anim_slide_to_zero=True,
                                  export_morph=True, export_skins=True, export_yup=True,
                                  export_anim_single_armature=True, export_def_bones=True)
    for tr in list(arm.animation_data.nla_tracks):
        arm.animation_data.nla_tracks.remove(tr)
    return r


def thumbnail(fig, out, size=512):
    """A square picture of the figure's head and shoulders for VRM's meta
    (R1-33), rendered with the review lights. Returns the packed image."""
    from . import pipeline, render
    cam = render.setup()
    arm = pipeline.armature(fig)
    arm.hide_render = True
    rig.apply_pose(arm, fig.CLIPS["stand"][0](0))
    frame = getattr(fig, "RENDER_HEAD", render.HEAD)
    render.aim(cam, frame["target"], -20, frame["el"], frame["dist"] * 1.25, frame["lens"])
    render.label(cam, "", size, size)
    path = os.path.join(tempfile.mkdtemp(), "thumbnail.png")
    render.render_tile(path, size, size)
    im = bpy.data.images.load(path, check_existing=False)
    im.name = "thumbnail"
    im.pack()
    im.filepath = ""
    im.filepath_raw = ""
    try:
        os.remove(path)
    except OSError:
        pass
    anim.rest(arm)
    return im


def spring_followers(fig):
    return rig.spring_followers(fig)


def drop_accessories(fig):
    """Delete every part whose group any accessory shows, then purge what only
    they used (meshes, and materials or textures nothing else uses).
    Returns the deleted part names."""
    from . import pipeline
    groups = {g for a in fig.ACCESSORIES for g in a["show"]}
    gone = [ob for ob in pipeline.figure_objects() if ob.get("group", "always") in groups]
    names = [ob.name for ob in gone]
    for ob in gone:
        bpy.data.objects.remove(ob, do_unlink=True)
    bpy.data.orphans_purge(do_local_ids=True, do_linked_ids=False, do_recursive=True)
    return names


def run(fig, out, debug_glb=False, leave_out_accessories=False):
    from . import pipeline
    res = {}
    thumb = None
    if leave_out_accessories:  # first: the purge would also remove the thumbnail image
        res["accessories_left_out"] = drop_accessories(fig)
    try:
        thumb = thumbnail(fig, out)
    except Exception as e:  # keep going without a thumbnail, and say so
        res["thumbnail_error"] = str(e)
        print("[export] thumbnail failed:", e, flush=True)
    # only the figure goes out: drop the review scene (camera, lights, label, shadow)
    keep = set(pipeline.figure_objects()) | {pipeline.armature(fig)}
    for ob in list(bpy.context.scene.objects):
        if ob not in keep:
            bpy.data.objects.remove(ob, do_unlink=True)
    arm = pipeline.armature(fig)
    arm.hide_render = arm.hide_viewport = False
    if arm.animation_data:
        arm.animation_data.action = None
    anim.rest(arm)
    # measured on the parts before they are joined (validate.walk_stride)
    from . import validate
    res["walk_measured"] = validate.walk_stride(fig, arm, bpy.context.evaluated_depsgraph_get())
    meshes = prepare(fig)
    res["meshes"] = {n: dict(triangles=geom.count_tris([o]), materials=[m.name for m in o.data.materials])
                     for n, o in meshes.items()}
    # materials keep their role and colour in extras, not a path on this machine
    for mat in bpy.data.materials:
        if "texture" in mat:
            del mat["texture"]
    res["vrm_setup"] = setup_vrm(fig, arm, meshes)
    from bl_ext.blender_org.vrm.editor.extension import get_armature_extension
    v1 = get_armature_extension(arm.data).vrm1
    if thumb is not None:
        v1.meta.thumbnail_image = thumb
    errs, warns = vrm_check(arm)
    res["vrm_validation"] = dict(errors=errs, warnings=warns)
    print("[export] VRM add-on validation:", "errors" if errs else "no errors", errs, warns, flush=True)
    vrm_path = os.path.join(out, f"{fig.ID}.vrm")
    # sparse morph targets: much smaller (UniVRM 0.115 and older cannot read them).
    # The add-on's own glTF animation option is off: it writes every bone,
    # humanoid ones too, from frame 1; the part tracks are copied in below.
    r = bpy.ops.export_scene.vrm(filepath=vrm_path, armature_object_name=arm.name, export_invisibles=True,
                                 export_only_selections=False, enable_advanced_preferences=True,
                                 export_try_sparse_sk=True, export_gltf_animations=False,
                                 ignore_warning=True, use_addon_preferences=False)
    print("[export] vrm", r, flush=True)

    clips_dir = os.path.join(out, "clips")
    os.makedirs(clips_dir, exist_ok=True)
    sc = bpy.context.scene
    res["vrma"] = {}
    for name, (_fn, frames, loop) in fig.CLIPS.items():
        act = bpy.data.actions[name]
        a, b = anim.frame_range(act)
        sc.frame_start, sc.frame_end = a, max(a, b)
        arm.animation_data.action = act
        face, gaze = key_face(fig, arm, v1, name, frames, loop)
        sc.frame_set(a)
        p = os.path.join(clips_dir, f"{name}.vrma")
        try:
            r = bpy.ops.export_scene.vrma(filepath=p, armature_object_name=arm.name)
            js, bn = gltfpost.load(p)
            if gaze:
                gltfpost.add_look_at_track(js, bn, [t for t, _ in gaze], [q for _, q in gaze],
                                           v1.look_at.offset_from_head_bone)
            flips = gltfpost.canonical_rotations(js, bn)
            gltfpost.exact_scales(js)
            gltfpost.save(p, js, bn)
            res["vrma"][name] = dict(result=list(r), keys=b - a + 1, face=face, quaternion_flips=flips,
                                     bytes=os.path.getsize(p) if os.path.exists(p) else 0)
        except Exception as e:  # keep going: report it
            res["vrma"][name] = dict(error=str(e))
        clear_face(fig, arm, v1)
        print("[export] vrma", name, res["vrma"][name], flush=True)
    arm.animation_data.action = None
    anim.rest(arm)

    # the part tracks: a plain glTF export of every clip (from 0), its extra
    # bones copied into the .vrm as animations named after the clips
    humanoid = set(rig.HUMANOID.values())
    ends = set(res["vrm_setup"]["springs"]["ends"])
    extra = [b.name for b in arm.data.bones if b.name not in humanoid and b.name not in ends]
    followers = spring_followers(fig)
    tracked = [b for b in extra if b not in followers]
    tmp = None
    if debug_glb:
        glb = os.path.join(out, f"{fig.ID}.glb")
    else:
        tmp = tempfile.TemporaryDirectory()
        glb = os.path.join(tmp.name, f"{fig.ID}.glb")
        old = os.path.join(out, f"{fig.ID}.glb")
        if os.path.exists(old):
            os.remove(old)  # a stale debug file would not match the .vrm
    r = export_glb(glb, arm, fig)
    print("[export] glb", r, flush=True)
    src = gltfpost.load(glb)
    vjs, vbin = gltfpost.load(vrm_path)
    fps = sc.render.fps / sc.render.fps_base
    lengths = {n: ((f if loop else f - 1) if f > 1 else 0) / fps for n, (_fn, f, loop) in fig.CLIPS.items()}
    tracks = gltfpost.copy_part_tracks((vjs, vbin), src, lambda n: n in tracked, lengths)
    res["part_tracks"] = tracks
    res["part_track_quaternion_flips"] = gltfpost.canonical_rotations(vjs, vbin)
    res["exact_scales"] = gltfpost.exact_scales(vjs)
    res["unused_uvs_removed"] = gltfpost.strip_unused_texcoords(vjs)
    vbin = gltfpost.repack(vjs, vbin)
    gltfpost.save(vrm_path, vjs, vbin)
    res["vrm"] = dict(path=vrm_path, bytes=os.path.getsize(vrm_path))
    res["manifest_axes"] = manifest_axes(vjs, arm, extra)
    from . import manifest
    res["manifest_limits"] = manifest.write_limits(fig, out, res["manifest_axes"])
    # the walk's stride and cycle in figure.toml, measured on the baked clip (R2-05)
    res["walk_written"] = manifest.write_walk(fig, res.get("walk_measured"))
    if debug_glb:
        gjs, gbin = src
        res["glb_rerooted"] = gltfpost.reroot_skinned_meshes(gjs)
        gltfpost.strip_unused_texcoords(gjs)
        gbin = gltfpost.repack(gjs, gbin)
        gltfpost.save(glb, gjs, gbin)
        res["glb"] = dict(path=glb, bytes=os.path.getsize(glb))
    if tmp:
        tmp.cleanup()
    # nothing of this machine in the files
    paths = {}
    for p in [vrm_path] + ([glb] if debug_glb else []) + \
            [os.path.join(clips_dir, f"{n}.vrma") for n in fig.CLIPS]:
        if os.path.exists(p):
            hits = gltfpost.find_paths(gltfpost.load(p)[0])
            if hits:
                paths[os.path.basename(p)] = hits
    res["absolute_paths"] = paths
    if paths:
        print("[export] WARNING: absolute paths in the files:", paths, flush=True)
    with open(os.path.join(out, "export.json"), "w") as f:
        json.dump(res, f, indent=1)
    return res
