"""Review pictures: tiles rendered with EEVEE in neutral light, put together
into sheets with numpy (no PIL in Blender's Python). Each tile carries a
label drawn by a text object in front of the camera.

Sheets (about 1600 px wide), written to <out>/review/:
turnaround, kinds, accessories, expressions, face-inbetweens, crossfades,
walk-front, small-sizes, stress, clip-<name>, wire.
"""

import math
import os
import re

import bpy
import numpy as np
from mathutils import Vector

from . import anim, geom, materials, rig

BG = "#D8DCE2"
INK = "#2A2E36"
TILE_W, TILE_H = 400, 480


# --------------------------------------------------------------------------
# Scene


# Review light (R3-11): a painted colour renders close to itself on a flat
# area facing the camera (sampled on spheres of the family's roughness:
# #EFA6BD renders #ECA8BF, #EB92AF #E492AF, #FFCB3D #FCCE4F; with round 3's
# lights they rendered #FFFBFF, #FFDFFF and #FFFF7C, clipped to white).
# The world lights the figure at WORLD_LIGHT and shows as the backdrop at
# full strength (the sheet's own grey); the key, fill and rim are about 40 %
# of round 3's, the view transform Standard (no tone curve, so colours are
# the painted ones), and every light's shadow is jittered (soft, no grain).
LIGHTS = {"key": 110, "fill": 35, "rim": 80}
WORLD_LIGHT = 0.3
SAMPLES = 24


def world_nodes(world, bg, light=WORLD_LIGHT):
    """The backdrop at full strength for the camera, `light` for lighting."""
    world.use_nodes = True
    nt = world.node_tree
    for nd in list(nt.nodes):
        nt.nodes.remove(nd)
    out = nt.nodes.new("ShaderNodeOutputWorld")
    lp = nt.nodes.new("ShaderNodeLightPath")
    lit = nt.nodes.new("ShaderNodeBackground")
    shown = nt.nodes.new("ShaderNodeBackground")
    for b, k in ((lit, light), (shown, 1.0)):
        b.inputs["Color"].default_value = materials.hex_rgb(bg)
        b.inputs["Strength"].default_value = k
    mix = nt.nodes.new("ShaderNodeMixShader")
    nt.links.new(lp.outputs["Is Camera Ray"], mix.inputs["Fac"])
    nt.links.new(lit.outputs[0], mix.inputs[1])
    nt.links.new(shown.outputs[0], mix.inputs[2])
    nt.links.new(mix.outputs[0], out.inputs["Surface"])


def setup(bg=BG):
    sc = bpy.context.scene
    sc.render.engine = "BLENDER_EEVEE"
    sc.render.film_transparent = False
    sc.view_settings.view_transform = "Standard"
    sc.view_settings.look = "None"
    sc.view_settings.exposure = 0.0
    sc.view_settings.gamma = 1.0
    try:
        sc.eevee.taa_render_samples = SAMPLES
        sc.eevee.use_shadows = True
    except AttributeError:
        pass
    world = bpy.data.worlds.get("review") or bpy.data.worlds.new("review")
    world_nodes(world, bg)
    sc.world = world
    coll = bpy.data.collections.get("review")
    if not coll:
        coll = bpy.data.collections.new("review")
        sc.collection.children.link(coll)

    def light(name, kind, loc, energy, size, colour=(1, 1, 1)):
        ob = bpy.data.objects.get(name)
        if not ob:
            ld = bpy.data.lights.new(name, kind)
            ob = bpy.data.objects.new(name, ld)
            coll.objects.link(ob)
        ob.data.energy = energy
        ob.data.color = colour
        if kind == "AREA":
            ob.data.size = size
        ob.location = loc
        d = Vector((0, 0, 0.4)) - Vector(loc)
        ob.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()
        return ob
    for ob in (light("key", "AREA", (-1.6, -2.4, 2.4), LIGHTS["key"], 2.5),
               light("fill", "AREA", (2.2, -1.6, 1.2), LIGHTS["fill"], 3.0, (0.95, 0.97, 1.0)),
               light("rim", "AREA", (0.6, 2.4, 2.0), LIGHTS["rim"], 2.0)):
        try:
            ob.data.use_shadow_jitter = True
        except AttributeError:
            pass
    shadow_disc(coll)
    cam = bpy.data.objects.get("review-cam")
    if not cam:
        cd = bpy.data.cameras.new("review-cam")
        cam = bpy.data.objects.new("review-cam", cd)
        coll.objects.link(cam)
    cam.data.sensor_fit = "VERTICAL"
    cam.data.sensor_height = 24
    sc.camera = cam
    return cam


def shadow_disc(coll):
    if bpy.data.objects.get("shadow"):
        return
    me = bpy.data.meshes.new("shadow")
    n = 48
    verts = [(0, 0, 0.001)] + [(math.cos(i / n * math.tau) * 0.42, math.sin(i / n * math.tau) * 0.3, 0.001) for i in range(n)]
    faces = [(0, 1 + i, 1 + (i + 1) % n) for i in range(n)]
    me.from_pydata(verts, [], faces)
    m = bpy.data.materials.new("shadow")
    m.use_nodes = True
    nt = m.node_tree
    for nd in list(nt.nodes):
        nt.nodes.remove(nd)
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    mixn = nt.nodes.new("ShaderNodeMixShader")
    tr = nt.nodes.new("ShaderNodeBsdfTransparent")
    em = nt.nodes.new("ShaderNodeEmission")
    em.inputs["Color"].default_value = (0, 0, 0, 1)
    tc = nt.nodes.new("ShaderNodeTexCoord")
    grad = nt.nodes.new("ShaderNodeTexGradient")
    grad.gradient_type = "SPHERICAL"
    mp = nt.nodes.new("ShaderNodeMapping")
    mp.inputs["Scale"].default_value = (2.4, 3.3, 1)
    ramp = nt.nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].position = 0.0
    ramp.color_ramp.elements[0].color = (0, 0, 0, 1)
    ramp.color_ramp.elements[1].position = 1.0
    ramp.color_ramp.elements[1].color = (0.28, 0.28, 0.28, 1)
    nt.links.new(tc.outputs["Object"], mp.inputs["Vector"])
    nt.links.new(mp.outputs["Vector"], grad.inputs["Vector"])
    nt.links.new(grad.outputs["Fac"], ramp.inputs["Fac"])
    nt.links.new(ramp.outputs["Color"], mixn.inputs["Fac"])
    nt.links.new(tr.outputs[0], mixn.inputs[1])
    nt.links.new(em.outputs[0], mixn.inputs[2])
    nt.links.new(mixn.outputs[0], out.inputs["Surface"])
    m.surface_render_method = "BLENDED"
    me.materials.append(m)
    ob = bpy.data.objects.new("shadow", me)
    bpy.data.collections["review"].objects.link(ob)


def aim(cam, target, az, el, dist, lens=60):
    """Camera at azimuth az degrees (0 = in front of the figure, 90 = on
    the figure's left), elevation el, looking at target (Blender space)."""
    a, e = math.radians(az), math.radians(el)
    d = Vector((math.sin(a) * math.cos(e), -math.cos(a) * math.cos(e), math.sin(e)))
    cam.location = Vector(target) + d * dist
    cam.rotation_euler = (Vector(target) - cam.location).to_track_quat("-Z", "Y").to_euler()
    cam.data.lens = lens


FULL = dict(target=(0, 0, 0.47), dist=3.6, el=8, lens=60)
HEAD = dict(target=(0, -0.05, 0.6), dist=1.95, el=4, lens=70)


def label(cam, text, w, h, size=0.035):
    """A text object placed at the bottom left of the camera's view."""
    ob = bpy.data.objects.get("label")
    if not ob:
        cu = bpy.data.curves.new("label", "FONT")
        ob = bpy.data.objects.new("label", cu)
        bpy.data.collections["review"].objects.link(ob)
        m = bpy.data.materials.new("label")
        m.use_nodes = True
        nt = m.node_tree
        for nd in list(nt.nodes):
            nt.nodes.remove(nd)
        em = nt.nodes.new("ShaderNodeEmission")
        em.inputs["Color"].default_value = materials.hex_rgb(INK)
        out = nt.nodes.new("ShaderNodeOutputMaterial")
        nt.links.new(em.outputs[0], out.inputs["Surface"])
        cu.materials.append(m)
    ob.data.body = text
    ob.parent = cam
    dist = 0.5
    vh = 2 * dist * math.tan(math.atan(cam.data.sensor_height / 2 / cam.data.lens))
    vw = vh * w / h
    ob.data.size = vh * size
    ob.location = (-vw / 2 + vh * 0.03, -vh / 2 + vh * 0.03, -dist)
    ob.rotation_euler = (0, 0, 0)
    ob.hide_render = not text


def render_tile(path, w=TILE_W, h=TILE_H):
    sc = bpy.context.scene
    sc.render.resolution_x, sc.render.resolution_y = w, h
    sc.render.resolution_percentage = 100
    sc.render.image_settings.file_format = "PNG"
    sc.render.filepath = path
    bpy.ops.render.render(write_still=True)
    return path


def montage(paths, cols, out, title=None, bg=BG, pad=8, title_h=0):
    """Put tiles into a grid and save a PNG."""
    imgs = []
    for p in paths:
        im = bpy.data.images.load(p, check_existing=False)
        w, h = im.size
        a = np.array(im.pixels[:], dtype=np.float32).reshape(h, w, 4)
        imgs.append(a)
        bpy.data.images.remove(im)
    w = max(a.shape[1] for a in imgs)
    h = max(a.shape[0] for a in imgs)
    rows = (len(imgs) + cols - 1) // cols
    W = cols * w + (cols + 1) * pad
    H = rows * h + (rows + 1) * pad
    # the tiles are display-referred (sRGB) bytes, so the background is too
    srgb = [int(bg.lstrip("#")[i:i + 2], 16) / 255 for i in (0, 2, 4)] + [1.0]
    sheet = np.ones((H, W, 4), dtype=np.float32) * np.array(srgb, dtype=np.float32)
    for i, a in enumerate(imgs):
        r, col = divmod(i, cols)
        y0 = H - (r + 1) * (h + pad)
        x0 = pad + col * (w + pad)
        sheet[y0:y0 + a.shape[0], x0:x0 + a.shape[1]] = a
    img = bpy.data.images.new("sheet", W, H, alpha=True)
    img.colorspace_settings.name = "sRGB"
    img.pixels = sheet.ravel()
    img.filepath_raw = out
    img.file_format = "PNG"
    img.save()
    bpy.data.images.remove(img)
    for p in paths:
        try:
            os.remove(p)
        except OSError:
            pass
    return out


# --------------------------------------------------------------------------
# Expressions on the face mesh


def set_expression(name, value=1.0):
    for ob in bpy.data.collections["parts"].objects:
        if ob.type == "MESH" and ob.data.shape_keys:
            for kb in ob.data.shape_keys.key_blocks:
                if kb.name != "Basis" and not kb.name.startswith("body-"):
                    kb.value = 0.0
            if name:
                names = [name] if name != "blink" else ["blinkLeft", "blinkRight"]
                for n in names:
                    kb = ob.data.shape_keys.key_blocks.get(n)
                    if kb:
                        kb.value = value


def set_expression_add(name, value):
    """Set one more expression on top of what is set (no reset)."""
    names = ["blinkLeft", "blinkRight"] if name == "blink" else [name]
    for ob in bpy.data.collections["parts"].objects:
        if ob.type == "MESH" and ob.data.shape_keys:
            for n in names:
                kb = ob.data.shape_keys.key_blocks.get(n)
                if kb:
                    kb.value = value


# --------------------------------------------------------------------------
# Sheets


def review(fig, out, quick=False, only=None, scale=1.0):
    from . import pipeline
    rd = os.path.join(out, "review")
    tmp = os.path.join(rd, "_tiles")
    os.makedirs(tmp, exist_ok=True)
    cam = setup()
    if getattr(fig, "RENDER_SAMPLES", None):  # a figure may ask for more samples (dithered alpha)
        bpy.context.scene.eevee.taa_render_samples = fig.RENDER_SAMPLES
    # opt-in: jittered soft shadows clear the grain under a big head (slower)
    if getattr(fig, "RENDER_SHADOW_JITTER", False):
        for ln in ("key", "fill", "rim"):
            bpy.data.objects[ln].data.use_shadow_jitter = True
    arm = pipeline.armature(fig)
    arm.hide_render = True
    stand = fig.CLIPS["stand"][0](0)
    written = []

    def want(name):
        return only is None or name in only

    # a figure may frame its tiles itself (RENDER_FULL, RENDER_HEAD: dicts like FULL, HEAD)
    full = getattr(fig, "RENDER_FULL", FULL)
    head_frame = getattr(fig, "RENDER_HEAD", HEAD)

    def tile(name, text, frame=None, az=0, el=None, w=TILE_W, h=TILE_H):
        frame = frame or full
        aim(cam, frame["target"], az, frame["el"] if el is None else el, frame["dist"], frame["lens"])
        w, h = max(16, round(w * scale)), max(16, round(h * scale))
        label(cam, text, w, h)
        # a name is a file name: a label such as "3/4" must not make a folder
        return render_tile(os.path.join(tmp, re.sub(r"[^A-Za-z0-9._-]+", "-", name) + ".png"), w, h)

    k0 = fig.KINDS[0]["id"]
    if want("turnaround"):
        pipeline.apply_option(fig, k0, "none")
        rig.apply_pose(arm, stand)
        paths = [tile(f"turn{az}", f"{n}", az=az) for az, n in ((0, "Front"), (-35, "Three-quarter"), (-90, "Side"), (180, "Back"))]
        written.append(montage(paths, 4, os.path.join(rd, "turnaround.png")))
        rig.apply_pose(arm, {})
        paths = [tile(f"rest{az}", f"T-pose rest, {n}", az=az) for az, n in ((0, "front"), (-35, "three-quarter"), (-90, "side"), (180, "back"))]
        written.append(montage(paths, 4, os.path.join(rd, "rest-pose.png")))

    # a figure may call its kinds sheet otherwise (KINDS_SHEET, e.g. "colours");
    # --only takes either name
    kinds_sheet = getattr(fig, "KINDS_SHEET", "kinds")
    if want("kinds") or want(kinds_sheet):
        rig.apply_pose(arm, stand)
        paths = []
        # KINDS_VIEWS: [(azimuth, label suffix)] to show each kind from more
        # than one side, e.g. a butterfly's wings from the front and the back
        views = getattr(fig, "KINDS_VIEWS", [(-25, "")])
        for k in fig.KINDS:
            pipeline.apply_option(fig, k["id"], "none")
            for vi, (az, suffix) in enumerate(views):
                text = k["name"] + (f", {suffix}" if suffix else "")
                paths.append(tile(f"kind-{k['id']}-{vi}", text, az=az, w=320, h=400))
        written.append(montage(paths, getattr(fig, "KINDS_COLUMNS", 4), os.path.join(rd, kinds_sheet + ".png")))

    if want("accessories") and len(fig.ACCESSORIES) > 1:
        rig.apply_pose(arm, stand)
        paths = []
        for a in fig.ACCESSORIES:
            pipeline.apply_option(fig, k0, a["id"])
            paths.append(tile("acc-" + a["id"], a["name"], az=-25, w=320, h=400))
        pipeline.apply_option(fig, k0, "none")
        written.append(montage(paths, 5, os.path.join(rd, "accessories.png")))

    if want("expressions"):
        pipeline.apply_option(fig, k0, "none")
        rig.apply_pose(arm, stand)
        names = ["neutral", "happy", "angry", "sad", "relaxed", "surprised", "blink", "blinkLeft", "blinkRight",
                 "aa", "ih", "ou", "ee", "oh", "lookLeft", "lookRight", "lookUp", "lookDown", "smile", "yawn"]
        paths = []
        for n in names:
            set_expression(None if n == "neutral" else n)
            paths.append(tile("expr-" + n, n, frame=head_frame, w=260, h=260))
        set_expression(None)
        written.append(montage(paths, 6, os.path.join(rd, "expressions.png")))

    if want("stress"):
        pipeline.apply_option(fig, k0, "none")
        paths = []
        for n, pose in fig.STRESS.items():
            rig.apply_pose(arm, pose)
            for az, v in ((0, "front"), (-90, "side"), (180, "back"), (-35, "3/4")):
                if quick and v in ("back", "3/4"):
                    continue
                paths.append(tile(f"stress-{n}-{v}", f"{n} {v}", az=az, w=200, h=250))
        written.append(montage(paths, 8 if not quick else 6, os.path.join(rd, "stress.png")))

    if want("clips"):
        pipeline.apply_option(fig, k0, "none")
        for name, (fn, frames, loop) in fig.CLIPS.items():
            if frames <= 1:
                continue
            act = bpy.data.actions[name]
            n = 8
            paths = []
            # the face a state shows with this clip (CLIP_FACE: clip -> fn of t
            # giving {expression: weight}), so the contact sheet reads as played
            face_fn = anim.clip_faces(fig).get(name)
            for i in range(n):
                f = 1 + round(i * (frames - (0 if loop else 1)) / n)
                anim.play(arm, act, f)
                if face_fn:
                    set_expression(None)
                    t = (f - 1) / max(1, frames - (0 if loop else 1))
                    for ex, wt in face_fn(t).items():
                        set_expression_add(ex, wt)
                az = -90 if name == "walk" and i % 2 else (0 if name == "wave" else -25)
                paths.append(tile(f"clip-{name}-{i}", f"{name} f{f}", az=az, w=200, h=250))
            set_expression(None)
            written.append(montage(paths, 8, os.path.join(rd, f"clip-{name}.png")))
        rig.apply_pose(arm, {})

    if want("face-inbetweens"):
        pipeline.apply_option(fig, k0, "none")
        rig.apply_pose(arm, stand)
        written.append(face_inbetweens(fig, tile, head_frame, os.path.join(rd, "face-inbetweens.png")))

    if want("blink-combos"):
        pipeline.apply_option(fig, k0, "none")
        rig.apply_pose(arm, stand)
        written.append(blink_combos(fig, tile, head_frame, os.path.join(rd, "blink-combos.png")))

    if want("crossfades"):
        pipeline.apply_option(fig, k0, "none")
        rig.apply_pose(arm, stand)
        written.append(crossfades(fig, tile, head_frame, os.path.join(rd, "crossfades.png")))

    if want("walk-front") and "walk" in bpy.data.actions:
        pipeline.apply_option(fig, k0, "none")
        written.append(walk_front(fig, arm, tile, full, os.path.join(rd, "walk-front.png")))
        rig.apply_pose(arm, stand)

    if want("small-sizes"):
        pipeline.apply_option(fig, k0, "none")
        rig.apply_pose(arm, stand)
        written.append(small_sizes(fig, tile, full, head_frame, os.path.join(rd, "small-sizes.png")))

    if want("wire"):
        pipeline.apply_option(fig, k0, "none")
        rig.apply_pose(arm, {})
        paths = wire_tiles(fig, arm, cam, tmp)
        written.append(montage(paths, 3, os.path.join(rd, "wire.png")))

    # a figure's own sheets: REVIEW_SHEETS = {name: fn(ctx) -> list of written paths};
    # ctx gives want, tile, montage, the review folder, the tiles folder, the armature and the stand pose
    for sheet, fn in getattr(fig, "REVIEW_SHEETS", {}).items():
        if want(sheet):
            ctx = dict(want=want, tile=tile, montage=montage, rd=rd, tmp=tmp, arm=arm, stand=stand, cam=cam,
                       full=full, head=head_frame)
            written += fn(ctx)
            pipeline.apply_option(fig, k0, "none")
            rig.apply_pose(arm, {})

    pipeline.apply_option(fig, k0, "none")
    rig.apply_pose(arm, {})
    arm.hide_render = True
    try:
        os.rmdir(tmp)
    except OSError:
        pass
    for p in written:
        print("[figure] wrote", p, flush=True)
    return written


def wire_tiles(fig, arm, cam, tmp):
    """Wireframe over a see-through body, with the bones as solid shapes."""
    from . import pipeline
    vis = pipeline.visible_objects()
    ghost = materials.make("_ghost", "#F4F5F7", 0.18)
    ghost.surface_render_method = "BLENDED"
    wire = materials.make("_wire", "#30343C")
    made = []
    saved = {}
    for ob in vis:
        saved[ob.name] = [s.link for s in ob.material_slots]
        for s in ob.material_slots:
            s.link = "OBJECT"
            s.material = ghost
        dup = ob.copy()
        bpy.data.collections["review"].objects.link(dup)
        for s in dup.material_slots:
            s.link = "OBJECT"
            s.material = wire
        mod = dup.modifiers.new("wire", "WIREFRAME")
        mod.thickness = 0.0016
        mod.use_replace = True
        made.append(dup)
    bones = bone_shapes(arm)
    made.append(bones)
    paths = []
    for az, n in ((0, "front"), (-90, "side"), (180, "back")):
        full = getattr(fig, "RENDER_FULL", FULL)
        aim(cam, full["target"], az, full["el"], full["dist"], full["lens"])
        label(cam, f"Wireframe and bones (orange: humanoid, blue: extra), {n}", 520, 640, size=0.028)
        paths.append(render_tile(os.path.join(tmp, f"wire-{n}.png"), 520, 640))
    for ob in made:
        bpy.data.objects.remove(ob, do_unlink=True)
    for ob in vis:
        for s, link in zip(ob.material_slots, saved[ob.name]):
            s.material = None
            s.link = link
    return paths


def bone_shapes(arm):
    """Octahedral bone shapes as a mesh, coloured humanoid / extra."""
    hum = set(rig.HUMANOID.values())
    verts, faces, mats = [], [], []
    for b in arm.data.bones:
        h = arm.matrix_world @ b.head_local
        t = arm.matrix_world @ b.tail_local
        d = t - h
        L = d.length
        y = d.normalized()
        x = (arm.matrix_world.to_3x3() @ b.matrix_local.to_3x3() @ Vector((1, 0, 0))).normalized()
        z = y.cross(x)
        r = min(0.16 * L, 0.03)
        m = h + y * L * 0.12
        o = len(verts)
        verts += [h, m + x * r, m + z * r, m - x * r, m - z * r, t]
        faces += [(o, o + 1, o + 2), (o, o + 2, o + 3), (o, o + 3, o + 4), (o, o + 4, o + 1),
                  (o + 5, o + 2, o + 1), (o + 5, o + 3, o + 2), (o + 5, o + 4, o + 3), (o + 5, o + 1, o + 4)]
        mats += [0 if b.name in hum else 1] * 8
    me = bpy.data.meshes.new("bones")
    me.from_pydata(verts, [], faces)
    for name, col in (("_bone_h", "#E8622C"), ("_bone_x", "#2C8BE8")):
        m = materials.make(name, col)
        bsdf = m.node_tree.nodes.get("Principled BSDF")
        bsdf.inputs["Emission Color"].default_value = materials.hex_rgb(col)
        bsdf.inputs["Emission Strength"].default_value = 0.6
        me.materials.append(m)
    me.polygons.foreach_set("material_index", mats)
    ob = bpy.data.objects.new("bones", me)
    bpy.data.collections["review"].objects.link(ob)
    return ob


# --------------------------------------------------------------------------
# The face between its shapes, and the figure at the sizes the app uses


INBETWEEN_ROWS = ["blink", "happy", "relaxed", "smile", "yawn", "surprised"]
COMBOS = [("happy+aa", {"happy": 1, "aa": 1}), ("sad+oh", {"sad": 1, "oh": 1}), ("angry+ee", {"angry": 1, "ee": 1}),
          ("smile+aa", {"smile": 1, "aa": 1}), ("surprised+oh", {"surprised": 1, "oh": 1}),
          ("relaxed+ih", {"relaxed": 1, "ih": 1}), ("sad+blink", {"sad": 1, "blink": 1}),
          ("angry+blink 0.5", {"angry": 1, "blink": 0.5}), ("surprised+blink 0.5", {"surprised": 1, "blink": 0.5}),
          ("smile+blink 0.5", {"smile": 1, "blink": 0.5}), ("smile+blink", {"smile": 1, "blink": 1}), ("happy 0.5 > sad 0.5", {"happy": 0.5, "sad": 0.5}),
          ("smile 0.5 > surprised 0.5", {"smile": 0.5, "surprised": 0.5})]


def set_face(weights):
    set_expression(None)
    for n, w in weights.items():
        set_expression_add(n, w)


def face_inbetweens(fig, tile, head_frame, out):
    """Each closing or mood shape at 0.25, 0.5, 0.75 and 1 from the front
    and at 35 degrees, then moods with visemes and blinks on top, as VRM
    adds them (the review's bar: every in-between a designed drawing)."""
    paths = []
    for name in INBETWEEN_ROWS:
        for az, v in ((0, "front"), (-35, "35")):
            for w in (0.25, 0.5, 0.75, 1.0):
                set_face({name: w})
                paths.append(tile(f"inb-{name}-{v}-{w}", f"{name} {w} {v}", frame=head_frame, az=az, w=220, h=220))
    for label, wts in COMBOS:
        for az, v in ((0, "front"), (-35, "35")):
            set_face(wts)
            paths.append(tile(f"combo-{label}-{v}", f"{label} {v}", frame=head_frame, az=az, w=220, h=220))
    set_face({})
    return montage(paths, 8, out)


# R4-01: a blink on top of every mood and look, at 0.5 and 1, as a VRM
# player plays it (the blinks blend look-at out: a look is scaled by
# 1 - blink); every 1.0 tile must show the same bold closed arc
BLINK_BASES = ["neutral", "smile", "surprised", "relaxed", "sad", "angry", "lookLeft", "lookRight", "lookUp",
               "lookDown"]


def blink_combos(fig, tile, head_frame, out):
    paths = []
    for base in BLINK_BASES:
        for az, v in ((0, "front"), (-35, "35")):
            for b in (0.5, 1.0):
                w = {"blink": b}
                if base != "neutral":
                    w[base] = (1 - b) if base.startswith("look") else 1.0
                set_face(w)
                paths.append(tile(f"bc-{base}-{v}-{b}", f"{base}+blink {b} {v}", frame=head_frame, az=az, w=200, h=200))
    set_face({})
    return montage(paths, 8, out)


# mood to mood, as the runtime crossfades them (R3-01): each pair at 0.25,
# 0.5 and 0.75, from the front and at 35 degrees
CROSSFADES = [("neutral", "happy"), ("happy", "sad"), ("happy", "surprised"), ("smile", "happy"),
              ("relaxed", "neutral"), ("angry", "sad"), ("neutral", "sad"), ("smile", "angry")]


def crossfades(fig, tile, head_frame, out):
    paths = []
    for a, b in CROSSFADES:
        for az, v in ((0, "front"), (-35, "35")):
            for s in (0.25, 0.5, 0.75):
                w = {}
                if a != "neutral":
                    w[a] = 1 - s
                if b != "neutral":
                    w[b] = s
                set_face(w)
                paths.append(tile(f"xf-{a}-{b}-{v}-{s}", f"{a}>{b} {s} {v}", frame=head_frame, az=az, w=200, h=200))
    set_face({})
    return montage(paths, 6, out)


def walk_front(fig, arm, tile, full, out, n=8):
    """The walk in place from the front and at 35 degrees (R3-10: the
    weight shifting over the planted foot)."""
    act = bpy.data.actions["walk"]
    frames = fig.CLIPS["walk"][1]
    paths = []
    for az, v in ((0, "front"), (-35, "35")):
        for i in range(n):
            f = 1 + round(i * frames / n)
            rig.apply_pose(arm, {})
            anim.play(arm, act, f)
            paths.append(tile(f"walkfront-{v}-{i}", f"walk f{f} {v}", az=az, w=200, h=250))
    return montage(paths, n, out)


def small_sizes(fig, tile, full, head_frame, out, faces=("neutral", "smile", "happy", "sad", "surprised", "angry")):
    """The whole figure at 64 and 128 px (front and three-quarter), the
    head at 64 px with each mood and the idle at 128 px a quarter cycle
    apart, each enlarged without smoothing to 256."""
    shots = []
    for size in (64, 128):
        for az in (0, -35):
            shots.append(tile(f"small-{size}-{az}", "", az=az, w=size, h=size))
    for f in faces:
        set_face({} if f == "neutral" else {f: 1.0})
        fr = dict(head_frame, dist=head_frame["dist"] * 1.5)
        shots.append(tile(f"small-head-{f}", "", frame=fr, az=-20, w=64, h=64))
    set_face({})
    # the idle at 128 px: four moments a quarter cycle apart (R1-19)
    if "idle" in fig.CLIPS and "idle" in bpy.data.actions:
        from . import pipeline
        arm = pipeline.armature(fig)
        act = bpy.data.actions["idle"]
        n = fig.CLIPS["idle"][1]
        for i in range(4):
            rig.apply_pose(arm, {})
            anim.play(arm, act, 1 + round(i * n / 4))
            shots.append(tile(f"small-idle-{i}", "", az=-20, w=128, h=128))
        rig.apply_pose(arm, fig.CLIPS["stand"][0](0))
    big = []
    for p in shots:
        im = bpy.data.images.load(p, check_existing=False)
        w, h = im.size
        a = np.array(im.pixels[:], dtype=np.float32).reshape(h, w, 4)
        bpy.data.images.remove(im)
        k = max(1, 256 // w)
        a = np.kron(a, np.ones((k, k, 1), dtype=np.float32))
        big.append(a)
    paths = []
    for i, a in enumerate(big):
        img = bpy.data.images.new(f"_small{i}", a.shape[1], a.shape[0], alpha=True)
        img.pixels = a.ravel()
        q = shots[i].replace(".png", "-x.png")
        img.filepath_raw = q
        img.file_format = "PNG"
        img.save()
        bpy.data.images.remove(img)
        paths.append(q)
    for p in shots:
        try:
            os.remove(p)
        except OSError:
            pass
    return montage(paths, 5, out)
