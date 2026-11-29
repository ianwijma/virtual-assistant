"""Export with the VRM Add-on for Blender: the model as VRM 1.0, each clip as
VRM Animation, and the whole figure with every clip (extra bones included)
as a plain glTF binary.

For export the parts are joined: everything always shown becomes one
skinned mesh named after the figure; each option group (a stripe set, a
wing set, an accessory) becomes one mesh named after the group, so a
manifest option shows or hides it by that name.

Writes to <out>/: <id>.vrm, <id>.glb, clips/<clip>.vrma, export.json.
"""

import json
import os

import bmesh
import bpy

from . import anim, geom, rig

ADDON = "bl_ext.blender_org.vrm"

# expression -> (shape keys, overrides) ; overrides as (blink, lookAt, mouth)
PRESETS = {
    "happy": (["happy"], ("block", "none", "blend")),
    "angry": (["angry"], ("blend", "none", "blend")),
    "sad": (["sad"], ("blend", "none", "blend")),
    "relaxed": (["relaxed"], ("block", "none", "blend")),
    "surprised": (["surprised"], ("blend", "none", "blend")),
    "aa": (["aa"], None), "ih": (["ih"], None), "ou": (["ou"], None), "ee": (["ee"], None), "oh": (["oh"], None),
    "blink": (["blinkLeft", "blinkRight"], None),
    "blinkLeft": (["blinkLeft"], None), "blinkRight": (["blinkRight"], None),
    "lookUp": (["lookUp"], None), "lookDown": (["lookDown"], None),
    "lookLeft": (["lookLeft"], None), "lookRight": (["lookRight"], None),
}
ADDON_PRESET = {"blinkLeft": "blink_left", "blinkRight": "blink_right", "lookUp": "look_up",
                "lookDown": "look_down", "lookLeft": "look_left", "lookRight": "look_right"}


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
        objs.sort(key=lambda o: (o.name != "body", o.name))
        out[name] = join(objs, name)
    return out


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
    la = v1.look_at
    la.type = "expression"
    head = arm.data.bones["head"]
    if hasattr(fig, "HEAD_C"):
        eye = geom.K(fig.HEAD_C) + geom.K((0, -0.04, fig.HEAD_R[2] * 0.9)) - geom.K((0, 0, 0))
        la.offset_from_head_bone = tuple(eye - head.head_local)
    for rm, val in ((la.range_map_horizontal_inner, 25.0), (la.range_map_horizontal_outer, 25.0),
                    (la.range_map_vertical_down, 20.0), (la.range_map_vertical_up, 20.0)):
        rm.input_max_value = val
        rm.output_scale = 1.0
    # springs: the feelers swing after the head. A figure may list its own
    # in SPRINGS: [dict(name=..., bones=[...], stiffness=, drag=, gravity=, radius=)]
    sb = ext.spring_bone1
    sb.springs.clear()
    springs = getattr(fig, "SPRINGS", None)
    if springs is None:
        springs = [dict(name=f"feeler.{side}", bones=[f"feeler.{side}.{i}" for i in (1, 2, 3)])
                   for side in ("L", "R")]
    for spec in springs:
        sp = sb.springs.add()
        sp.vrm_name = spec["name"]
        for bn in spec["bones"]:
            j = sp.joints.add()
            j.node.bone_name = bn
            j.stiffness = spec.get("stiffness", 1.6)
            j.drag_force = spec.get("drag", 0.45)
            j.gravity_power = spec.get("gravity", 0.0)
            j.hit_radius = spec.get("radius", 0.01)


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


def run(fig, out):
    from . import pipeline
    res = {}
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
    meshes = prepare(fig)
    res["meshes"] = {n: dict(triangles=geom.count_tris([o]), materials=[m.name for m in o.data.materials])
                     for n, o in meshes.items()}
    setup_vrm(fig, arm, meshes)
    errs, warns = vrm_check(arm)
    res["vrm_validation"] = dict(errors=errs, warnings=warns)
    print("[export] VRM add-on validation:", "errors" if errs else "no errors", errs, warns, flush=True)
    vrm_path = os.path.join(out, f"{fig.ID}.vrm")
    r = bpy.ops.export_scene.vrm(filepath=vrm_path, armature_object_name=arm.name, export_invisibles=True,
                                 export_only_selections=False, enable_advanced_preferences=False,
                                 ignore_warning=True, use_addon_preferences=False)
    res["vrm"] = dict(path=vrm_path, result=list(r), bytes=os.path.getsize(vrm_path) if os.path.exists(vrm_path) else 0)
    print("[export] vrm", r, flush=True)

    clips_dir = os.path.join(out, "clips")
    os.makedirs(clips_dir, exist_ok=True)
    sc = bpy.context.scene
    res["vrma"] = {}
    for name in fig.CLIPS:
        act = bpy.data.actions[name]
        a, b = anim.frame_range(act)
        sc.frame_start, sc.frame_end = a, max(a, b)
        arm.animation_data.action = act
        p = os.path.join(clips_dir, f"{name}.vrma")
        try:
            r = bpy.ops.export_scene.vrma(filepath=p, armature_object_name=arm.name)
            res["vrma"][name] = dict(result=list(r), frames=b - a + 1, bytes=os.path.getsize(p) if os.path.exists(p) else 0)
        except Exception as e:  # keep going: report it
            res["vrma"][name] = dict(error=str(e))
        print("[export] vrma", name, res["vrma"][name], flush=True)
    arm.animation_data.action = None
    anim.rest(arm)

    # every clip on every bone, extra bones included, as plain glTF
    glb = os.path.join(out, f"{fig.ID}.glb")
    for name in fig.CLIPS:
        tr = arm.animation_data.nla_tracks.new()
        tr.name = name
        st = tr.strips.new(name, 1, bpy.data.actions[name])
        tr.mute = True
        del st
    r = bpy.ops.export_scene.gltf(filepath=glb, export_format="GLB", use_visible=False, export_animations=True,
                                  export_animation_mode="NLA_TRACKS", export_force_sampling=True,
                                  export_morph=True, export_skins=True, export_yup=True,
                                  export_anim_single_armature=True, export_def_bones=True)
    res["glb"] = dict(path=glb, result=list(r), bytes=os.path.getsize(glb) if os.path.exists(glb) else 0)
    print("[export] glb", r, flush=True)
    with open(os.path.join(out, "export.json"), "w") as f:
        json.dump(res, f, indent=1)
    return res
