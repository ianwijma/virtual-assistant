"""A review video of one figure (default kind): title card, every clip in
sequence, then the face expressions, with the clip or expression named in a
lower corner. Frames are rendered with EEVEE as PNG, then encoded to H.264
(system ffmpeg when there is one, Blender's own FFMPEG output otherwise).

Written to <out>/video/: <id>-animations.mp4, <id>-animations-sheet.png (a
contact sheet of sampled frames) and, with --keep-frames, frames/.
"""

import glob
import os
import shutil
import subprocess
import time

import bpy
from mathutils import Quaternion, Vector

from . import anim, geom, materials, render, rig

FPS = 30
SIZE = 720
BLEND = 20           # frames (0.67 s) to blend from the previous clip, eased
AZ = -30             # three-quarter front view
CLIP_FIRST = ["stand", "idle", "listen", "think", "wave", "nod", "shake", "walk"]
CLIP_LAST = ["wind-down", "asleep"]
SHEET_FRAMES = 24
VIDEO_SAMPLES = 4         # EEVEE samples per frame: a review video, speed first

smooth = geom.smoothstep


def clip_order(fig):
    names = list(fig.CLIPS)
    own = [n for n in names if n not in CLIP_FIRST and n not in CLIP_LAST]
    return [n for n in CLIP_FIRST if n in names] + own + [n for n in CLIP_LAST if n in names]


# --------------------------------------------------------------------------
# Pose and face state


def get_state(arm):
    return {pb.name: (pb.rotation_quaternion.copy(), pb.location.copy()) for pb in arm.pose.bones}


def apply_state(arm, st):
    for pb in arm.pose.bones:
        q, loc = st[pb.name]
        pb.rotation_quaternion = q
        pb.location = loc


def mix_state(a, b, w):
    return {n: (a[n][0].slerp(b[n][0], w), a[n][1].lerp(b[n][1], w)) for n in b}


def face_keys():
    out = []
    for ob in bpy.data.collections["parts"].objects:
        if ob.type == "MESH" and ob.data.shape_keys:
            for kb in ob.data.shape_keys.key_blocks:
                if kb.name != "Basis" and not kb.name.startswith("body-"):
                    out.append(kb)
    return out


def expand(face):
    d = dict(face)
    if "blink" in d:
        w = d.pop("blink")
        for n in ("blinkLeft", "blinkRight"):
            d[n] = max(d.get(n, 0.0), w)
    return d


def mix_face(a, b, w):
    return {k: a.get(k, 0.0) + (b.get(k, 0.0) - a.get(k, 0.0)) * w for k in set(a) | set(b)}


# --------------------------------------------------------------------------
# The timeline: segments, each with a pose, a face and a camera by local frame.
# Every frame is the live rig: a segment blends in from the previous one while
# that one keeps playing past its end (loops go on, other clips settle).


class Seg:
    def __init__(self, label, n, cam, state, face, blend=BLEND, title=False, noblink=False):
        self.label, self.n, self.cam, self.state, self.face = label, n, cam, state, face
        self.blend, self.title, self.noblink = blend, title, noblink


# a face with a clip, besides the figure's own CLIP_FACE (constant weights; the blend eases them in and out)
VIDEO_FACE = {"wave": {"happy": 0.8}, "buzz": {"surprised": 0.7}, "gill-flare": {"surprised": 0.7},
              "spread-wings": {"surprised": 0.7}}


def blink_weight(g):
    p = (g + 40) % 100
    return smooth(1 - abs(p - 4) / 4) if p < 8 else 0.0


def clip_state_fn(arm, name, frames, loop):
    act = bpy.data.actions[name]

    def state(i):
        f = 1 + ((i % frames) if loop else min(i, frames - 1)) if frames > 1 else 1
        anim.play(arm, act, f)
        return get_state(arm)
    return state


def clip_segments(fig, arm, order):
    segs = []
    face_fns = anim.clip_faces(fig)
    idle = clip_state_fn(arm, "idle", fig.CLIPS["idle"][1], True) if "idle" in fig.CLIPS else None
    idle0 = idle(0) if idle else None
    for k, name in enumerate(order):
        fn, frames, loop = fig.CLIPS[name]
        ff = face_fns.get(name)
        vf = VIDEO_FACE.get(name)
        base = clip_state_fn(arm, name, frames, loop)
        if frames <= 1:
            n = 60                                # a held pose, kept alive with the idle's motion
            held = base(0)

            def state(i, held=held):
                if not idle:
                    return held
                cur = idle(i)
                return {b: (held[b][0] @ (idle0[b][0].inverted() @ cur[b][0]), held[b][1] + cur[b][1] - idle0[b][1])
                        for b in held}
        elif loop:
            n = frames * (4 if frames < 45 else 2)  # short loops four times
            state = base
        else:
            n = frames
            state = base

        def face(i, ff=ff, vf=vf, frames=frames, loop=loop):
            if vf:
                return expand(vf)
            if not ff:
                return {}
            if frames <= 1:
                t = 0.0
            elif loop:
                t = (i % frames) / frames
            else:
                t = min(i, frames - 1) / (frames - 1)
            return expand(ff(t))

        segs.append(Seg(name, n, "full", state, face, blend=BLEND))
    return segs, idle


def face_segments(idle, start):
    """The close-up section, one shot. The body keeps the idle's motion
    (continuing its phase from `start`), the face is animated by weights."""
    off = [start]

    def seg(label, weights, pre, i_, hold, o_, post, cam="head", blend=0, noblink=False):
        n = pre + i_ + hold + o_ + post
        o = off[0]
        off[0] += n

        def face(i):
            j = i - pre
            if j < 0 or j >= i_ + hold + o_:
                return {}
            if j < i_:
                w = smooth((j + 1) / i_)
            elif j < i_ + hold:
                w = 1.0
            else:
                w = 1 - smooth((j - i_ - hold + 1) / o_)
            return expand({k: v * w for k, v in weights.items()})
        return Seg(label, n, cam, (lambda i, o=o: idle(o + i)), face, blend=blend, noblink=noblink)

    def mood(name):
        return seg(name, {name: 1.0}, 0, 11, 21, 11, 0)

    segs = [seg("neutral", {}, 0, 0, 45, 0, 0, cam="push", blend=24), mood("happy"),
            seg("neutral", {}, 0, 0, 21, 0, 0),
            mood("sad"), mood("angry"), mood("surprised"), mood("relaxed"),
            seg("blink", {"blink": 1.0}, 9, 4, 2, 5, 8, noblink=True),
            seg("wink left", {"blinkLeft": 1.0}, 6, 6, 8, 7, 6, noblink=True),
            seg("wink right", {"blinkRight": 1.0}, 6, 6, 8, 7, 6, noblink=True)]
    segs += [seg(m, {m: 0.9}, 0, 4, 4, 4, 0) for m in ("aa", "ih", "ou", "ee", "oh")]
    segs += [mood(m) for m in ("lookLeft", "lookRight", "lookUp", "lookDown")]
    segs.append(seg("neutral", {}, 0, 0, 24, 0, 0))
    return segs


# --------------------------------------------------------------------------
# Rendering


def title_object(cam, text):
    ob = bpy.data.objects.get("title")
    if not ob:
        cu = bpy.data.curves.new("title", "FONT")
        cu.align_x = "CENTER"
        cu.align_y = "CENTER"
        ob = bpy.data.objects.new("title", cu)
        bpy.data.collections["review"].objects.link(ob)
        render.label(cam, "x", SIZE, SIZE)
        cu.materials.append(bpy.data.objects["label"].data.materials[0])
    ob.data.body = text
    ob.parent = cam
    dist = 0.5
    vh = 2 * dist * (cam.data.sensor_height / 2 / cam.data.lens)
    ob.data.size = vh * 0.09
    ob.location = (0, vh * 0.34, -dist)
    ob.rotation_euler = (0, 0, 0)
    return ob


def cam_at(s, i, cfgs):
    full, head = cfgs["full"], cfgs["head"]
    if s.cam == "full":
        return AZ, full
    if s.cam == "head":
        return 0.0, head
    w = smooth(i / 36)                        # push-in over about 1.2 s
    cfg = {k: full[k] + (head[k] - full[k]) * w for k in ("dist", "el", "lens")}
    cfg["target"] = tuple(full["target"][j] + (head["target"][j] - full["target"][j]) * w for j in range(3))
    return AZ * (1 - w), cfg


def encode(frames, out, w, h, ffmpeg):
    """Frames (sorted PNG paths) to H.264 MP4."""
    d = os.path.dirname(frames[0])
    if ffmpeg:
        subprocess.run([ffmpeg, "-y", "-loglevel", "error", "-framerate", str(FPS), "-i", os.path.join(d, "%05d.png"),
                        "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "20", "-movflags", "+faststart", out],
                       check=True)
        return "ffmpeg"
    sc = bpy.data.scenes.new("enc")
    r = sc.render
    r.resolution_x, r.resolution_y, r.resolution_percentage = w, h, 100
    r.fps = FPS
    sc.frame_start, sc.frame_end = 1, len(frames)
    sc.view_settings.view_transform = "Standard"
    sc.view_settings.look = "None"
    sc.display_settings.display_device = "sRGB"
    sc.sequence_editor_create()
    se = sc.sequence_editor
    strips = se.strips if hasattr(se, "strips") else se.sequences
    st = strips.new_image("frames", frames[0], 1, 1)
    for p in frames[1:]:
        st.elements.append(os.path.basename(p))
    st.colorspace_settings.name = "sRGB"
    try:
        r.image_settings.media_type = "VIDEO"
    except (AttributeError, TypeError):
        pass
    r.image_settings.file_format = "FFMPEG"
    r.ffmpeg.format = "MPEG4"
    r.ffmpeg.codec = "H264"
    r.ffmpeg.constant_rate_factor = "HIGH"
    r.ffmpeg.ffmpeg_preset = "GOOD"
    tmp = os.path.join(d, "enc-")
    r.filepath = tmp
    bpy.ops.render.render(animation=True, scene=sc.name)
    made = glob.glob(tmp + "*.mp4")
    if not made:
        raise RuntimeError("Blender wrote no video")
    shutil.move(made[0], out)
    bpy.data.scenes.remove(sc)
    return "blender"


def contact_sheet(frames, out, size=240, cols=6, count=SHEET_FRAMES):
    n = min(count, len(frames))
    pick = [frames[round(i * (len(frames) - 1) / max(1, n - 1))] for i in range(n)]
    tmp = os.path.join(os.path.dirname(out), "_sheet")
    os.makedirs(tmp, exist_ok=True)
    paths = []
    for i, p in enumerate(pick):
        im = bpy.data.images.load(p, check_existing=False)
        im.scale(size, size)
        q = os.path.join(tmp, f"{i:02d}.png")
        im.filepath_raw = q
        im.file_format = "PNG"
        im.save()
        bpy.data.images.remove(im)
        paths.append(q)
    render.montage(paths, cols, out, pad=4)
    shutil.rmtree(tmp, ignore_errors=True)


def run(fig, out, kind=None, keep_frames=False, scale=1.0, step=1, resume=False, frames=None):
    from . import pipeline
    t0 = time.time()
    vd = os.path.join(out, "video")
    fd = os.path.join(vd, "frames")
    if resume and os.path.isdir(fd):          # carry on after a crash: keep the frames already rendered
        old = sorted(glob.glob(os.path.join(fd, "*.png")))
        if old and not frames:                # (a frame range is for workers: tools/video.py checks the files)
            os.remove(old[-1])                # it may be cut short
    else:
        shutil.rmtree(fd, ignore_errors=True)
    os.makedirs(fd, exist_ok=True)
    size = max(64, round(SIZE * scale))
    k, _ = pipeline.apply_option(fig, kind, "none")
    kid = k["id"]
    cam = render.setup()
    sc = bpy.context.scene
    sc.eevee.taa_render_samples = VIDEO_SAMPLES
    if getattr(fig, "RENDER_SHADOW_JITTER", False):
        for ln in ("key", "fill", "rim"):
            bpy.data.objects[ln].data.use_shadow_jitter = True
    arm = pipeline.armature(fig)
    arm.hide_render = True
    if arm.animation_data:
        arm.animation_data.action = None
    keys = face_keys()
    shown = pipeline.visible_objects()

    order = clip_order(fig)
    segs_c, idle = clip_segments(fig, arm, order)
    if not idle:
        idle = clip_state_fn(arm, "stand", 1, False)
    # the title is drawn over the figure while it idles, then it moves into stand
    segs = [Seg("", 36, "full", lambda i: idle(i), lambda i: {}, blend=0, title=True)] + segs_c
    start = sum(s.n for s in segs)
    segs += face_segments(idle, start)
    total = sum(s.n for s in segs)
    log(f"{fig.ID} ({kid}): {total} frames, {total / FPS:.1f} s; clips {order}")
    log("segments", [[s.label, s.n] for s in segs])   # for tools/video.py: names for the contact sheet

    cfgs = {"full": getattr(fig, "RENDER_FULL", render.FULL), "head": getattr(fig, "RENDER_HEAD", render.HEAD)}
    title = title_object(cam, fig.NAME)
    starts = {}
    bounds = []                      # (first global frame, segment, previous segment)
    g = 0
    for si, s in enumerate(segs):
        starts.setdefault((si, s.label), g)
        bounds.append((g, s, segs[si - 1] if si else None))
        g += s.n
    shown_title = [None]

    def pose_frame(scene, depsgraph=None):
        gi = scene.frame_current * step
        for g0, s, prev in reversed(bounds):
            if gi >= g0:
                break
        i = gi - g0
        if shown_title[0] is not s:
            title.hide_render = not s.title
            shown_title[0] = s
        st, fc = s.state(i), s.face(i)
        if prev and i < s.blend:
            w = smooth((i + 1) / s.blend)
            st = mix_state(prev.state(prev.n + i), st, w)
            fc = mix_face(prev.face(prev.n + i), fc, w)
        if not s.noblink and not s.title:
            bw = blink_weight(gi) * (1 - min(1.0, max(fc.values(), default=0.0)))
            if bw > 0:
                fc = dict(fc)
                for n_ in ("blinkLeft", "blinkRight"):
                    fc[n_] = max(fc.get(n_, 0.0), bw)
        apply_state(arm, st)
        az, cfg = cam_at(s, i, cfgs)
        render.aim(cam, cfg["target"], az, cfg["el"], cfg["dist"], cfg["lens"])
        render.label(cam, "" if s.title else s.label, size, size, size=0.05)   # after aim: it follows the lens
        for kb in keys:
            kb.value = fc.get(kb.name, 0.0)

    count = (total + step - 1) // step
    r = sc.render
    r.resolution_x = r.resolution_y = size
    r.resolution_percentage = 100
    r.image_settings.file_format = "PNG"
    r.filepath = os.path.join(fd, "#####")
    r.use_overwrite = not resume
    lo, hi = 0, count                         # frames: "a:b", render only frames a to b-1 (b empty: to the end)
    if frames:
        a_, _, b_ = frames.partition(":")
        lo, hi = int(a_ or 0), min(count, int(b_)) if b_ else count
        if hi <= lo:
            log(f"video frames: {count}")
            return dict(frames=count)
    sc.frame_start, sc.frame_end = lo, hi - 1
    bpy.app.handlers.frame_change_pre.append(pose_frame)
    tr = time.time()
    bpy.ops.render.render(animation=True)
    bpy.app.handlers.frame_change_pre.remove(pose_frame)
    done = sorted(glob.glob(os.path.join(fd, "*.png")))
    byg = {i * step: p for i, p in enumerate(done)}
    per = (time.time() - tr) / max(1, len(done))
    log(f"rendered {len(done)} frames, {per:.2f} s per frame")
    if frames:
        return dict(frames=hi - lo)

    def seg_start(label, after=None):
        for (si, lab), gs in starts.items():
            if lab == label and (after is None or si > after):
                return si, gs
        return None, None

    def window(g0, count=8, stride=2):
        want = [g0 + k * stride for k in range(count)]
        return [byg[min(byg, key=lambda x: abs(x - w))] for w in want]

    wi, wg = seg_start("wave")
    ni, ng = seg_start("nod")
    hi, hg = seg_start("happy")
    si_, sg = seg_start("sad")
    tpaths = []
    if ng is not None:
        tpaths += window(ng - 2 * 2)
    if sg is not None:
        tpaths += window(sg - 4 * 2)

    for kb in keys:
        kb.value = 0.0
    for ob in shown:
        ob.hide_render = False
    anim.rest(arm)

    mp4 = os.path.join(vd, f"{fig.ID}-animations.mp4")
    contact_sheet(done, os.path.join(vd, f"{fig.ID}-animations-sheet.png"))
    if tpaths:
        contact_sheet(tpaths, os.path.join(vd, f"{fig.ID}-transitions-sheet.png"), size=200, cols=8, count=len(tpaths))
    how = encode(done, mp4, size, size, shutil.which("ffmpeg"))
    if not keep_frames:
        shutil.rmtree(fd, ignore_errors=True)
    secs = len(done) / FPS
    log(f"wrote {mp4} ({how}): {secs:.1f} s, {os.path.getsize(mp4) / 1e6:.1f} MB, total {time.time() - t0:.0f} s")
    return dict(file=mp4, seconds=secs, frames=len(done), render_s_per_frame=round(per, 3), encoder=how)


def log(*a):
    print("[figure]", *a, flush=True)
