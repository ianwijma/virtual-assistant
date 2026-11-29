"""Build a figure from its build.py module, then validate, render and export.

A figure module (see figures/bee/build.py) provides:

    ID, NAME                 id and display name
    bones()                  list of common.rig.Bone (both sides)
    build_parts()            list of common.geom.Part (every option's parts)
    skin_rules()             part name -> chain weights (rigid parts name a bone)
    KINDS, ACCESSORIES       option choices: what each shows, colours, shapes
    FIXED_COLOURS, ALPHA, DOUBLE_SIDED   materials that options do not change
    CLIPS                    name -> (pose function of t, frames, loops)
    STRESS                   name -> pose, for the clipping check
    ALLOW                    parts that may touch, and where
    LIMITS                   joint limits, written into the manifest
    apply_option_shapes(obj, shapes)

Arguments after `--`: --kind, --accessory, --out, --steps
(build,validate,render,export), --quick (fewer renders), --debug-glb (also
write <id>.glb).
"""

import argparse
import json
import os
import sys
import time

import bpy

from . import anim, geom, materials, rig, skin

PARTS = "parts"
RIG = "rig"


def args():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    ap = argparse.ArgumentParser()
    ap.add_argument("--kind", default=None)
    ap.add_argument("--accessory", default="none")
    ap.add_argument("--out", default=None)
    ap.add_argument("--steps", default="build,validate,render,export")
    ap.add_argument("--quick", action="store_true")
    ap.add_argument("--only", default=None, help="render only these sheets (comma list)")
    ap.add_argument("--validate-kinds", default=None, help="validate only these kinds (comma list)")
    ap.add_argument("--scale", type=float, default=1.0, help="render tiles at this size (0.5 for quick looks)")
    ap.add_argument("--debug-glb", action="store_true",
                    help="also write <id>.glb: every clip on every bone, plain glTF, for review")
    ap.add_argument("--keep-frames", action="store_true", help="video step: keep the PNG frames")
    ap.add_argument("--video-step", type=int, default=1, help="video step: render every n-th frame (quick tests)")
    ap.add_argument("--video-resume", action="store_true", help="video step: keep frames already rendered (after a crash)")
    return ap.parse_args(argv)


def log(*a):
    print("[figure]", *a, flush=True)


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    enable_vrm()


def enable_vrm():
    name = "bl_ext.blender_org.vrm"
    if name in bpy.context.preferences.addons:
        return True
    try:
        bpy.ops.preferences.addon_enable(module=name)
        return name in bpy.context.preferences.addons
    except Exception as e:  # pragma: no cover
        log("VRM add-on not available:", e)
        return False


def collection(name):
    c = bpy.data.collections.get(name)
    if not c:
        c = bpy.data.collections.new(name)
        bpy.context.scene.collection.children.link(c)
    return c


# --------------------------------------------------------------------------


def build(fig):
    t0 = time.time()
    scene = bpy.context.scene
    scene.render.fps = 30
    parts = fig.build_parts()
    names = []
    for p in parts:
        for m in p.mats:
            if m not in names:
                names.append(m)
    default = fig.KINDS[0]
    mats = {}
    for n in names:
        col = default["colours"].get(n) or fig.FIXED_COLOURS.get(n, "#FF00FF")
        alpha = fig.ALPHA.get(n, default["wing_alpha"] if n == "wing" else 1.0)
        mats[n] = materials.make(n, col, alpha, double_sided=n in fig.DOUBLE_SIDED)
    # a choice may give a material a painted texture: textures = {material: png path}
    for n, path in default.get("textures", {}).items():
        if n in mats:
            materials.set_texture(mats[n], path, default.get("cutout", {}).get(n))
    # a figure may set Principled inputs by role: MATERIAL_INPUTS = {role or "*": {input: value}}
    mi = getattr(fig, "MATERIAL_INPUTS", {})
    for n, m in mats.items():
        bsdf = m.node_tree.nodes.get("Principled BSDF")
        for key in ("*", n):
            for inp, val in mi.get(key, {}).items():
                if bsdf and inp in bsdf.inputs:
                    bsdf.inputs[inp].default_value = val

    arm = rig.build_armature(fig.ID + "-rig", fig.bones(), collection(RIG))
    pc = collection(PARTS)
    rules = fig.skin_rules()
    objs = []
    for p in parts:
        ob = p.to_object(mats, pc)
        if "bone" in p.info:
            skin.rigid(ob, p.info["bone"])
        else:
            r = rules[p.name]
            skin.chain(ob, r["points"], r["bones"], r.get("blend", 0.06), r.get("parent"), r.get("parent_blend", 0.06))
        skin.normalise(ob)
        skin.bind(ob, arm)
        objs.append(ob)
    log(f"built {len(objs)} parts, {len(arm.data.bones)} bones in {time.time() - t0:.1f}s")
    for name, (fn, frames, loop) in fig.CLIPS.items():
        anim.make_action(arm, name, fn, frames, loop)
    arm.animation_data.action = None
    anim.rest(arm)
    return arm, objs


def figure_objects():
    return [o for o in collection(PARTS).objects if o.type == "MESH"]


def armature(fig):
    return bpy.data.objects[fig.ID + "-rig"]


def apply_option(fig, kind_id=None, accessory_id="none"):
    """Show the parts of one kind and accessory, set colours and shapes."""
    k = next((k for k in fig.KINDS if k["id"] == kind_id), fig.KINDS[0])
    a = next((a for a in fig.ACCESSORIES if a["id"] == accessory_id), fig.ACCESSORIES[0])
    shown = {"always"} | set(k["show"]) | set(a["show"])
    for ob in figure_objects():
        vis = ob.get("group", "always") in shown
        ob.hide_render = not vis
        ob.hide_viewport = not vis
        fig.apply_option_shapes(ob, k["shapes"])
    for name, col in k["colours"].items():
        m = bpy.data.materials.get(name)
        if m:
            materials.set_colour(m, col, k["wing_alpha"] if name == "wing" else None)
    for name, path in k.get("textures", {}).items():
        m = bpy.data.materials.get(name)
        if m:
            materials.set_texture(m, path, k.get("cutout", {}).get(name))
    return k, a


def visible_objects():
    return [o for o in figure_objects() if not o.hide_render]


def report_counts(fig):
    vis = visible_objects()
    allobjs = figure_objects()
    mats = {m.name for o in allobjs for m in o.data.materials}
    return dict(
        triangles_visible=geom.count_tris(vis),
        triangles_all_options=geom.count_tris(allobjs),
        bones=len(armature(fig).data.bones),
        materials=len(mats),
        meshes=len(allobjs),
    )


def main(fig):
    a = args()
    out = os.path.abspath(a.out or os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(fig.__file__))),
                                                "out", fig.ID))
    os.makedirs(out, exist_ok=True)
    steps = a.steps.split(",")
    blend = os.path.join(out, f"{fig.ID}.blend")
    summary = {}
    if "build" in steps:
        reset()
        build(fig)
        apply_option(fig, a.kind, a.accessory)
        bpy.ops.wm.save_as_mainfile(filepath=blend, compress=True)
        log("saved", blend)
    else:
        bpy.ops.wm.open_mainfile(filepath=blend)
        enable_vrm()
        apply_option(fig, a.kind, a.accessory)
    summary["counts"] = report_counts(fig)
    log("counts", summary["counts"])
    if "validate" in steps:
        from . import validate
        # a figure whose kinds differ only in colour may name the kinds worth
        # checking in VALIDATE_KINDS (geometry is the same for the others)
        kinds = a.validate_kinds.split(",") if a.validate_kinds else getattr(fig, "VALIDATE_KINDS", None)
        ok, rep = validate.run(fig, out, kinds=kinds)
        summary["validate"] = dict(ok=ok)
        log("validation", "PASSED" if ok else "FAILED")
    if "render" in steps:
        from . import render
        render.review(fig, out, quick=a.quick, only=a.only.split(",") if a.only else None, scale=a.scale)
    if "export" in steps:
        from . import export
        summary["export"] = export.run(fig, out, debug_glb=a.debug_glb)
    if "video" in steps:
        from . import video
        summary["video"] = video.run(fig, out, kind=a.kind, keep_frames=a.keep_frames, scale=a.scale, step=a.video_step,
                                   resume=a.video_resume)
    with open(os.path.join(out, "summary.json"), "w") as f:
        json.dump(summary, f, indent=2)
    log("done")
