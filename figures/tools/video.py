#!/usr/bin/env python3
"""A review film of a figure, rendered by several Blender processes that are
restarted when they die, and a contact sheet of it for agents that cannot
play video.

    python3 figures/tools/video.py <id|all> [--jobs 4] [--kind K] [--scale S]
                                   [--video-step N] [--retries 5]
                                   [--keep-frames] [--sheet-only]

How it works. The existing step (build.py --steps video) names each frame by
its number (00000.png ...) and skips frames that exist when run with
--video-resume. This tool asks it for the frame count, then starts Blender
processes on slices of the frames (--video-frames a:b), checks every PNG is
whole, and runs the missing slices again until all exist or the retries run
out. Frames live in figures/out/<id>/video-work/, so a rerun of this tool
carries on from them. Then the film is encoded: system ffmpeg when on PATH,
else the existing step encodes with Blender.

Written to figures/out/<id>/video/: <id>-animations.mp4,
<id>-contact.png (evenly sampled frames, each labelled with frame number,
time and the clip or expression), <id>-video.json (frame count and segments).
--sheet-only makes only the contact sheet, from frames already on disk
(video-work/ or video/frames/, kept with --keep-frames).
"""

import argparse
import ast
import json
import os
import re
import shutil
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
FPS = 30
PNG_END = b"\x00\x00\x00\x00IEND\xaeB`\x82"
FIGURES = ("bee", "axolotl", "butterfly")


def log(*a):
    print("[video]", *a, flush=True)


def blender_cmd(fid, work, a, extra):
    cmd = [a.blender, "--background", "--factory-startup", "--python", os.path.join(ROOT, "figures", fid, "build.py"),
           "--", "--steps", "video", "--out", work, "--scale", str(a.scale), "--video-step", str(a.video_step),
           "--video-resume"]
    if a.kind:
        cmd += ["--kind", a.kind]
    return cmd + extra


def run_blender(fid, work, a, extra, logname):
    os.makedirs(os.path.join(work, "logs"), exist_ok=True)
    with open(os.path.join(work, "logs", logname), "w") as f:
        r = subprocess.run(blender_cmd(fid, work, a, extra), stdout=f, stderr=subprocess.STDOUT, cwd=ROOT)
    return r.returncode


def probe(fid, work, a):
    """Frame count and segments (name, length) from a Blender run that renders nothing."""
    rc = run_blender(fid, work, a, ["--video-frames", "0:0"], "probe.log")
    text = open(os.path.join(work, "logs", "probe.log"), errors="replace").read()
    m = re.search(r"video frames: (\d+)", text)
    if not m:
        raise RuntimeError(f"could not get the frame count (exit {rc}); see {work}/logs/probe.log")
    segs = []
    m2 = re.search(r"\[figure\] segments (\[\[.*\]\])", text)
    if m2:
        segs = ast.literal_eval(m2.group(1))
    return int(m.group(1)), segs


def whole(path):
    """True when the PNG file is complete (it ends with its IEND chunk)."""
    try:
        with open(path, "rb") as f:
            f.seek(-12, os.SEEK_END)
            return f.read(12) == PNG_END
    except OSError:
        return False


def missing_frames(fdir, count):
    miss = []
    for i in range(count):
        p = os.path.join(fdir, f"{i:05d}.png")
        if os.path.exists(p) and not whole(p):
            os.remove(p)                          # cut short by a crash
        if not os.path.exists(p):
            miss.append(i)
    return miss


def render_all(fid, work, fdir, count, a):
    """Render until every frame exists. Returns the frames still missing."""
    miss = missing_frames(fdir, count)
    stalled = 0
    for attempt in range(1, a.retries + 1):
        if not miss:
            break
        size = max(10, -(-len(miss) // (a.jobs * 3)))      # small slices: a crash costs little
        chunks = [miss[i:i + size] for i in range(0, len(miss), size)]
        log(f"{fid}: pass {attempt}, {len(miss)} frames missing, {len(chunks)} slices on {a.jobs} processes")

        def one(args):
            k, ch = args
            rc = run_blender(fid, work, a, ["--video-frames", f"{ch[0]}:{ch[-1] + 1}"], f"slice-{attempt}-{k}.log")
            if rc != 0:
                log(f"{fid}: a Blender process died (exit {rc}) on frames {ch[0]}-{ch[-1]}; it will be retried")
            return rc

        with ThreadPoolExecutor(a.jobs) as ex:
            list(ex.map(one, enumerate(chunks)))
        now = missing_frames(fdir, count)
        stalled = stalled + 1 if len(now) >= len(miss) else 0
        miss = now
        if stalled >= 2:
            log(f"{fid}: no progress in two passes, giving up")
            break
    return miss


def font(size):
    from PIL import ImageFont
    for name in ("DejaVuSans.ttf", "LiberationSans-Regular.ttf"):
        try:
            return ImageFont.truetype(name, size)
        except OSError:
            pass
    return ImageFont.load_default(size=size)


def segment_name(segs, g):
    """The clip or expression playing at global frame g (the title is first, unnamed)."""
    at = 0
    for label, n in segs:
        if g < at + n:
            return label or "title"
        at += n
    return ""


def contact_sheet(fid, fdir, out, step, segs, count=24, cols=6, tile=240):
    from PIL import Image, ImageDraw
    frames = sorted(f for f in os.listdir(fdir) if re.fullmatch(r"\d{5}\.png", f)) if os.path.isdir(fdir) else []
    if not frames:
        raise RuntimeError(f"no frames in {fdir}")
    n = min(count, len(frames))
    pick = [frames[round(i * (len(frames) - 1) / max(1, n - 1))] for i in range(n)]
    f = font(15)
    lab = 40
    rows = -(-n // cols)
    sheet = Image.new("RGB", (cols * tile, rows * (tile + lab)), (30, 30, 34))
    dr = ImageDraw.Draw(sheet)
    for k, name in enumerate(pick):
        g = int(name[:5]) * step
        im = Image.open(os.path.join(fdir, name)).convert("RGBA")
        bg = Image.new("RGBA", im.size, (255, 255, 255, 255))
        im = Image.alpha_composite(bg, im).convert("RGB").resize((tile, tile))
        x, y = (k % cols) * tile, (k // cols) * (tile + lab)
        sheet.paste(im, (x, y))
        seg = segment_name(segs, g) if segs else ""
        dr.text((x + 5, y + tile + 3), f"frame {g}  {g / FPS:.1f} s", fill=(235, 235, 235), font=f)
        if seg:
            dr.text((x + 5, y + tile + 21), seg, fill=(240, 200, 90), font=f)
    os.makedirs(os.path.dirname(out), exist_ok=True)
    sheet.save(out)


def encode_ffmpeg(fdir, mp4, ffmpeg):
    subprocess.run([ffmpeg, "-y", "-loglevel", "error", "-framerate", str(FPS), "-i", os.path.join(fdir, "%05d.png"),
                    "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "20", "-movflags", "+faststart", mp4], check=True)


def do_figure(fid, a):
    out = os.path.join(a.out, fid)
    blend = os.path.join(out, f"{fid}.blend")
    work = os.path.join(out, "video-work")
    vdir = os.path.join(out, "video")
    fdir = os.path.join(work, "video", "frames")
    meta_path = os.path.join(vdir, f"{fid}-video.json")
    t0 = time.time()
    if a.sheet_only:
        meta = json.load(open(meta_path)) if os.path.isfile(meta_path) else {}
        src = next((d for d in (fdir, os.path.join(vdir, "frames")) if os.path.isdir(d) and os.listdir(d)), None)
        if not src:
            log(f"{fid}: no frames on disk; run without --sheet-only (add --keep-frames to keep them)")
            return 1
        step = meta.get("step", a.video_step)
        contact_sheet(fid, src, os.path.join(vdir, f"{fid}-contact.png"), step, meta.get("segments", []))
        log(f"{fid}: wrote {vdir}/{fid}-contact.png from {src}")
        return 0
    if not os.path.isfile(blend):
        log(f"{fid}: {blend} is missing; build the figure first")
        return 2
    os.makedirs(fdir, exist_ok=True)
    link = os.path.join(work, f"{fid}.blend")         # the step reads <out>/<id>.blend; this keeps its summary.json away
    if not os.path.lexists(link):
        os.symlink(os.path.abspath(blend), link)
    count, segs = probe(fid, work, a)
    log(f"{fid}: {count} frames ({count * a.video_step / FPS:.0f} s of film)")
    had = count - len(missing_frames(fdir, count))
    t1 = time.time()
    miss = render_all(fid, work, fdir, count, a)
    new = count - len(miss) - had
    dt = time.time() - t1
    if new > 0:
        log(f"{fid}: rendered {new} frames in {dt:.0f} s, {new * 60 / dt:.1f} frames a minute on {a.jobs} processes")
    if miss:
        log(f"{fid}: {len(miss)} frames are still missing (first {miss[:5]}); rerun to carry on")
        return 1
    os.makedirs(vdir, exist_ok=True)
    json.dump(dict(frames=count, step=a.video_step, scale=a.scale, kind=a.kind, segments=segs), open(meta_path, "w"))
    mp4 = os.path.join(vdir, f"{fid}-animations.mp4")
    ff = shutil.which("ffmpeg")
    if ff:
        encode_ffmpeg(fdir, mp4, ff)
        how = "ffmpeg"
    else:
        log(f"{fid}: no ffmpeg; encoding with Blender")
        rc = run_blender(fid, work, a, ["--keep-frames"], "encode.log")
        made = os.path.join(work, "video", f"{fid}-animations.mp4")
        if rc != 0 or not os.path.isfile(made):
            log(f"{fid}: the Blender encode failed (exit {rc}); frames are kept, see {work}/logs/encode.log")
            return 1
        shutil.move(made, mp4)
        how = "blender"
    contact_sheet(fid, fdir, os.path.join(vdir, f"{fid}-contact.png"), a.video_step, segs)
    if not a.keep_frames:
        shutil.rmtree(work, ignore_errors=True)
    log(f"{fid}: wrote {mp4} ({how}) and {fid}-contact.png in {time.time() - t0:.0f} s")
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("figure", help="bee, axolotl, butterfly or all")
    ap.add_argument("--jobs", type=int, default=4, help="Blender processes at once (at most 4)")
    ap.add_argument("--kind", default=None)
    ap.add_argument("--scale", type=float, default=1.0)
    ap.add_argument("--video-step", type=int, default=1, help="render every n-th frame (tests)")
    ap.add_argument("--retries", type=int, default=5, help="passes over the missing frames")
    ap.add_argument("--keep-frames", action="store_true")
    ap.add_argument("--sheet-only", action="store_true")
    ap.add_argument("--out", default=os.path.join(ROOT, "figures", "out"))
    ap.add_argument("--blender", default=os.environ.get("BLENDER", "blender"))
    a = ap.parse_args()
    a.jobs = max(1, min(4, a.jobs))
    a.out = os.path.abspath(a.out)
    figs = FIGURES if a.figure == "all" else [a.figure]
    codes = []
    for fid in figs:
        try:
            codes.append(do_figure(fid, a))
        except Exception as e:
            log(f"{fid}: {e}")
            codes.append(2)
    sys.exit(max(codes))


if __name__ == "__main__":
    main()
