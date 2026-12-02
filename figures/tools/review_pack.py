"""The fixed set of review sheets for one figure, from its output files.

    blender --background --factory-startup figures/out/<id>/<id>.blend \
        --python figures/tools/review_pack.py -- --out DIR [--tiles DIR] [--only a,b] [--scale 0.5]

Writes DIR/<id>-<sheet>.png and DIR/pack.json. Tiles are cached in --tiles
(default DIR/../tiles), keyed by what they show, so a second run renders
only what changed. The .blend is opened in place and never saved.

Sheets (--only takes names or prefixes: face, clip):
  turnaround      six views standing, and the rest pose
  poses           assistant poses at the declared limits: point high, across, behind; look up, down, left; hands together, wave, tilt
  limits          each humanoid joint limit at both ends, two views
  face-expressions, face-inbetweens, face-combos, face-angles
  small           the figure at 64, 128 and 256 px and the head at 64 px, enlarged without smoothing
  walk            the walk from the side, frame by frame, with the floor line
  parts           extra-bone limits (wings, gills, tail) at both ends, alone and with the arms
  clip-<name>     eight frames of each clip with its face; clips-still for one-frame clips
"""

import json
import os
import sys
import textwrap
import time

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy  # noqa: E402
import numpy as np  # noqa: E402
from mathutils import Vector  # noqa: E402

import blendkit as bk  # noqa: E402

RED = (0.85, 0.12, 0.10)
FULL_W, FULL_H = 400, 480
SMALL_W, SMALL_H = 240, 288
FACE_W = 260

POSES = bk.POSES

COMBOS = [("blink + happy", {"blink": 1.0, "happy": 1.0}), ("aa + happy", {"aa": 1.0, "happy": 1.0}),
          ("surprised + oh", {"surprised": 1.0, "oh": 1.0}), ("lookLeft + blink", {"lookLeft": 1.0, "blink": 1.0}),
          ("lookUp + blink 0.5", {"lookUp": 1.0, "blink": 0.5}), ("sad + blink", {"sad": 1.0, "blink": 1.0}),
          ("angry + ee", {"angry": 1.0, "ee": 1.0})]


def wrap(text, width):
    return "\n".join(textwrap.wrap(text, width)) if text else ""


class Pack:
    def __init__(self, out, tiles, scale, only):
        self.fig = bk.Figure(os.path.dirname(bpy.data.filepath))
        self.out, self.only = out, only
        os.makedirs(out, exist_ok=True)
        samples = 24
        self.r = bk.Renderer(self.fig, tiles, scale=scale, samples=samples)
        self.scale = scale
        self.sheets, self.skipped = [], []
        f = self.fig
        f.base()
        f.face({})
        self.stand_pts = f.all_verts(2)
        self.head_bone = f.bone("head")

    def want(self, name):
        return not self.only or any(name == o or name.startswith(o + "-") or name.startswith(o) for o in self.only)

    def skip(self, name, why):
        self.skipped.append(dict(sheet=name, reason=why))
        print(f"[pack] skip {name}: {why}", flush=True)

    def write(self, name, rows, note=""):
        cols = max(len(r) for r in rows) if rows else 1
        tw = max((bk.load_px(it["path"]).shape[1] * it.get("enlarge", 1) for r in rows[:1] for it in r), default=400)
        title = self.r.caption(f"{self.fig.id}  {name}" + (f"  ({note})" if note else ""), int(cols * (tw + 8)))
        path = os.path.join(self.out, f"{self.fig.id}-{name}.png")
        bk.montage([[{"path": title}]] + rows, path)
        n = sum(len(r) for r in rows)
        self.sheets.append(dict(sheet=name, path=os.path.abspath(path), tiles=n, note=note))
        print(f"[pack] wrote {path} ({n} tiles)", flush=True)

    # ------------------------------------------------------------------ framing

    def band(self, lines, h):
        """Pixels kept free at the bottom of a tile for its label."""
        px = max(11, 15 * self.scale)
        return lines * px * 1.25 + 8 if lines else 0

    def frame_full(self, pts, views, w, h, margin=0.86, lens=60, lines=1):
        """One target and distance for a whole sheet, so the tiles compare; the
        figure is fitted above a band of `lines` label lines."""
        hs = h * self.scale
        free = (hs - self.band(lines, hs)) / hs
        best = None
        for az, el in views:
            t, d = self.r.fit(pts, az, el, w, h * free, lens=lens, margin=margin * free)
            best = (t, max(d, best[1])) if best else (t, d)
        return (best[0], best[1], lens, lines)

    def head_pts(self):
        return self.fig.bone_verts([self.head_bone])

    def tile(self, name, key, text, az, el, frame, w, h, lens=None):
        t, d, flens, lines = frame
        lens = lens or flens
        hs = h * self.scale
        shift = self.band(lines, hs) / 2 * (2 * d * 12 / lens) / hs  # move the figure up above the label band
        fwd = -self.r.direction(az, el)
        right = fwd.cross(Vector((0, 0, 1)) if abs(fwd.z) < 0.99 else Vector((0, 1, 0))).normalized()
        up = right.cross(fwd).normalized()
        self.r.aim(t - up * shift, az, el, d, lens)
        return {"path": self.r.tile(name, key, text, w, h)}

    # ------------------------------------------------------------------ sheets

    def turnaround(self):
        f = self.fig
        f.reset()
        rest = f.all_verts(2)
        views = [(0, 8, "front"), (-35, 8, "three-quarter"), (-90, 8, "side"), (-145, 10, "back three-quarter"),
                 (180, 8, "back"), (-20, 70, "from above")]
        both = np.concatenate([self.stand_pts, rest])
        fr = self.frame_full(both, [(a, e) for a, e, _ in views[:5]], FULL_W, FULL_H)
        top = self.frame_full(both, [views[5][:2]], FULL_W, FULL_H)
        f.base()
        row1 = [self.tile("turn-" + n, ["stand"], f"Standing, {n}", a, e, fr, FULL_W, FULL_H) for a, e, n in views[:3]]
        row2 = [self.tile("turn-" + n, ["stand"], f"Standing, {n}", a, e, top if el > 45 else fr, FULL_W, FULL_H)
                for a, el, n in views[3:] for e in [el]]
        f.reset()
        bpy.context.view_layer.update()
        row3 = [self.tile("rest-" + n, ["rest"], f"Rest pose, {n}", a, e, fr, FULL_W, FULL_H) for a, e, n in views[:3]]
        self.write("turnaround", [row1, row2, row3])

    def poses(self):
        f = self.fig
        built = []
        for name, spec, face in POSES:
            pose, text = f.pose_from(spec)
            if not pose:
                continue
            f.apply(pose)
            built.append((name, pose, text, face, f.all_verts(2)))
        fr = self.frame_full(np.concatenate([b[4] for b in built]), [(-35, 8), (-90, 6)], FULL_W, FULL_H, lines=3)
        rows = []
        for name, pose, text, face, _ in built:
            f.apply(pose)
            f.face(face)
            lab = wrap(name + ": " + ", ".join(text), 40)
            key = [name, text, face]
            rows.append([self.tile("pose-" + name + "-34", key, lab, -35, 8, fr, FULL_W, FULL_H),
                         self.tile("pose-" + name + "-side", key, name + ", side", -90, 6, fr, FULL_W, FULL_H)])
        f.face({})
        # two poses per row
        self.write("poses", [a + b for a, b in zip(rows[0::2], rows[1::2] + [[]])],
                   note="right arm; clamped to figure.toml limits")

    def limits(self):
        f = self.fig
        lims = f.humanoid_limits()
        if not lims:
            return self.skip("limits", "no humanoid limits in figure.toml")
        built = []
        for l in lims:
            sided = len(l["bones"]) > 1
            for end in (0, 1):
                v = l["range"][end]
                pose, text = f.pose_from([(l["key"], "LR" if sided else None, l["axis_text"], v)])
                built.append((l, end, v, pose))
        f.base()
        pts = []
        for *_, pose in built:
            f.apply(pose)
            pts.append(f.all_verts(3))
        fr_full = self.frame_full(np.concatenate(pts), [(-35, 8), (-90, 6), (0, 8)], SMALL_W, SMALL_H)
        hp = []
        for l, end, v, pose in built:
            if l["key"] in ("head", "neck"):
                f.apply(pose)
                hp.append(f.bone_verts(f.chain(self.head_bone)))  # with feelers and gills
        fr_head = self.frame_full(np.concatenate(hp), [(-35, 5), (-90, 5), (0, 5)], SMALL_W, SMALL_H, margin=0.8) if hp else fr_full
        rows = []
        for i in range(0, len(built), 2):
            row = []
            for l, end, v, pose in built[i:i + 2]:
                f.apply(pose)
                ax = l["axis_text"]
                best = -90 if ax == "x" or (ax == "y" and l["key"] not in ("head", "neck", "spine", "chest")) else 0
                fr = fr_head if l["key"] in ("head", "neck") else fr_full
                lab = f"{l['key']} {ax} {v:+g} ({'min' if end == 0 else 'max'})"
                key = [l["key"], ax, v]
                row.append(self.tile(f"lim-{l['key']}-{ax}-{end}-a", key, lab, best, 6, fr, SMALL_W, SMALL_H))
                row.append(self.tile(f"lim-{l['key']}-{ax}-{end}-b", key, lab + ", 3/4", -35, 8, fr, SMALL_W, SMALL_H))
            rows.append(row)
        self.write("limits", rows, note="both sides at once; limits in VRM's frame, left-side values")

    def face_frame(self, views, lines=2):
        f = self.fig
        f.base()
        f.face({})
        return self.frame_full(self.head_pts(), views, FACE_W, FACE_W, margin=0.85, lens=70, lines=lines)

    def face_sheets(self):
        f = self.fig
        names = [n for n in f.expr if n != "neutral" and f.expr[n]]
        if not names:
            return self.skip("face", "no expressions in the .vrm")
        az = -30
        fr = self.face_frame([(az, 4), (-70, 4), (0, -25)])
        f.base()

        def t(name, weights, text, vrm=True, a=az, e=4):
            f.face(weights, vrm=vrm)
            return self.tile("face-" + name, [weights, vrm], text, a, e, fr, FACE_W, FACE_W)

        if self.want("face-expressions"):
            items = [t("neutral", {}, "neutral")] + [t(n, {n: 1.0}, n) for n in names]
            self.write("face-expressions", bk.chunk(items, 6), note="each at 1.0")
        if self.want("face-inbetweens"):
            rows = []
            for n in ("blink",) + bk.MOODS + ("aa", "oh"):
                if n in f.expr and f.expr[n]:
                    rows.append([t(f"{n}-{w}", {n: w}, f"{n} {w:g}") for w in (0.3, 0.5, 0.7, 1.0)])
            self.write("face-inbetweens", [a + b for a, b in zip(rows[0::2], rows[1::2] + [[]])])
        if self.want("face-combos"):
            combos = list(COMBOS)
            for tag in f.toml.get("tag", []):  # the tags' faces: alone, while speaking, blinking
                e, w = tag.get("expression"), tag.get("weight", 1.0)
                if e in f.expr:
                    combos += [(f"tag {tag['name']} ({e} {w:g})", {e: w}),
                               (f"tag {tag['name']} + aa", {e: w, "aa": 1.0}),
                               (f"tag {tag['name']} + blink", {e: w, "blink": 1.0})]
            seen, items = set(), []
            for name, wts in combos:
                if any(k not in f.expr for k in wts) or json.dumps(wts, sort_keys=True) in seen:
                    continue
                seen.add(json.dumps(wts, sort_keys=True))
                items.append(t("combo-" + name + "-vrm", wts, wrap(name + ": as played", 30)))
                items.append(t("combo-" + name + "-raw", wts, wrap(name + ": raw sum", 30), vrm=False))
            self.write("face-combos", bk.chunk(items, 6), note="as played applies the VRM overrides; raw sum ignores them")
        if self.want("face-angles"):
            items = []
            for n in ["neutral"] + [m for m in bk.MOODS + ("aa", "oh") if m in f.expr]:
                w = {} if n == "neutral" else {n: 1.0}
                items.append(t(f"side-{n}", w, f"{n}, side", a=-70, e=4))
                items.append(t(f"low-{n}", w, f"{n}, from below", a=-10, e=-25))
            self.write("face-angles", bk.chunk(items, 6))
        f.face({})

    def small(self):
        f = self.fig
        f.base()
        f.face({})
        r = self.r
        rows = []
        for az, view in ((0, "front"), (-35, "three-quarter")):
            fr = self.frame_full(self.stand_pts, [(az, 8)], 1, 1, margin=0.94, lines=0)
            row, caps = [], []
            for px in (64, 128, 256):
                r.aim(fr[0], az, 8, fr[1])
                p = r.tile(f"small-{view}-{px}", ["small"], "", px, px, scaled=False)
                row.append({"path": p, "enlarge": 256 // px})
                caps.append({"path": r.caption(f"{px} px, {view}", 256)})
            rows += [row, caps]
        fr = self.face_frame([(-20, 4)], lines=0)
        row, caps = [], []
        for n in ["neutral"] + [m for m in ("happy", "sad", "angry", "surprised", "blink") if m in f.expr]:
            f.face({} if n == "neutral" else {n: 1.0})
            r.aim(fr[0], -20, 4, fr[1], 70)
            row.append({"path": r.tile(f"small-head-{n}", ["small", n], "", 64, 64, scaled=False), "enlarge": 4})
            caps.append({"path": r.caption(f"head 64 px, {n}", 256)})
        f.face({})
        self.write("small", rows + [row[:4], caps[:4], row[4:], caps[4:]], note="nearest-neighbour enlargement to 256 px")

    def walk(self):
        f = self.fig
        if "walk" not in f.actions:
            return self.skip("walk", "no walk clip")
        a, b, loops = f.clip_frames("walk")
        last = b - 1 if loops and b > a else b
        n = min(12, last - a + 1)
        frames = sorted({a + round(i * (last - a) / max(1, n - 1)) for i in range(n)})
        feet = [f.bone("leftFoot"), f.bone("rightFoot")]
        pts = []
        for fr_ in frames:
            f.play("walk", fr_)
            pts.append(f.all_verts(3))
        fr = self.frame_full(np.concatenate(pts), [(-90, 2)], SMALL_W, SMALL_H)
        items = []
        for fr_ in frames:
            f.play("walk", fr_)
            bpy.context.view_layer.update()
            zs = [f.bone_verts([x])[:, 2].min() * 1000 if x else float("nan") for x in feet]
            low = f.all_verts(1)[:, 2].min() * 1000
            lab = f"f{fr_}  L {zs[0]:.0f}  R {zs[1]:.0f}  low {low:.0f} mm"
            it = self.tile(f"walk-{fr_}", ["walk", fr_], lab, -90, 2, fr, SMALL_W, SMALL_H)
            floor = self.r.floor_row()  # the camera as the tile was taken
            it["overlay"] = [(floor, RED)]
            items.append(it)
        self.write("walk", bk.chunk(items, 6), note="side view; red line: the floor (z = 0); foot heights are their lowest points")

    def parts(self):
        f = self.fig
        ex = f.extra_limits()
        if not ex:
            return self.skip("parts", "no extra-bone limits in figure.toml (no wings, gills or tail)")
        built = []
        for l in ex:
            n = 1 + sum(1 for x in ex if x["key"] == l["key"] and ex.index(x) < ex.index(l))
            ax = l["axis_text"] if len(l["axis_text"]) == 1 else f"axis {n}"  # vectors are in inventory.md
            for end in (0, 1):
                built.append((f"{l['key']} {ax} {l['range'][end]:+g}", f.extra_pose(l, l["range"][end]), [l["key"], l["axis_text"], end]))
        arms = {}
        for end, spec in ((0, POSES[7][1]), (1, [("upperArm", "LR", "z", "max"), ("head", None, "x", "min")])):
            pose = f.pose_from(spec)[0]
            for l in ex:
                for b, turns in f.extra_pose(l, l["range"][end]).items():
                    pose.setdefault(b, []).extend(turns)
            arms[end] = pose
        built.append(("every part at its min, waving, head turned", arms[0], ["all", 0]))
        built.append(("every part at its max, arms up, looking up", arms[1], ["all", 1]))
        pts = []
        for _, pose, _ in built:
            f.apply(pose)
            pts.append(f.all_verts(3))
        views = [(-35, 8, "3/4"), (-145, 14, "back 3/4")]
        fr = self.frame_full(np.concatenate(pts), [(a, e) for a, e, _ in views], SMALL_W, SMALL_H, lines=2)
        rows = []
        for text, pose, key in built:
            f.apply(pose)
            rows.append([self.tile("part-" + text + v, key, wrap(f"{text}, {v}", 34), a, e, fr, SMALL_W, SMALL_H) for a, e, v in views])
        self.write("parts", [a + b for a, b in zip(rows[0::2], rows[1::2] + [[]])],
                   note="extra-bone limits from figure.toml, both sides; axis n is the n-th limit of that part, as listed in inventory.md")

    def clips(self):
        f = self.fig
        still = []
        names = sorted(f.actions)
        for name in names:
            a, b, loops = f.clip_frames(name)
            face = f.clip_face(name)
            if b <= a:
                still.append(name)
                continue
            if not self.want("clip-" + name):
                continue
            last = b - 1 if loops else b
            frames = sorted({a + round(i * (last - a) / 7) for i in range(8)})
            pts = []
            for fr_ in frames:
                f.play(name, fr_)
                pts.append(f.all_verts(3))
            fr = self.frame_full(np.concatenate(pts), [(-25, 8)], SMALL_W, SMALL_H, lines=2)
            items = []
            for fr_ in frames:
                f.play(name, fr_)
                w = face((fr_ - a) / self.fig.fps) if face else {}
                f.face(w)
                facetxt = ", ".join(f"{k} {v:.1f}" for k, v in w.items() if v > 0.05)
                items.append(self.tile(f"clip-{name}-{fr_}", [name, fr_, w], wrap(f"{name} f{fr_}" + (f"  {facetxt}" if facetxt else ""), 34),
                                       -25, 8, fr, SMALL_W, SMALL_H))
            f.face({})
            spec = f.clip_spec.get(name)
            note = (("loops" if loops else "plays once") if spec else "not in figure.toml") + f", frames {a}-{b} at {f.fps} fps"
            self.write("clip-" + name, [items], note=note)
        if still and self.want("clips-still"):
            items = []
            pts = []
            for name in still:
                f.play(name, f.clip_frames(name)[0])
                pts.append(f.all_verts(3))
            fr = self.frame_full(np.concatenate(pts), [(-25, 8)], SMALL_W, SMALL_H)
            for name in still:
                f.play(name, f.clip_frames(name)[0])
                face = f.clip_face(name)
                w = face(0.0) if face else {}
                f.face(w)
                items.append(self.tile("still-" + name, [name, w], name, -25, 8, fr, SMALL_W, SMALL_H))
            f.face({})
            self.write("clips-still", [items], note="one-frame clips")

    def run(self):
        steps = [("turnaround", self.turnaround), ("poses", self.poses), ("limits", self.limits), ("face", self.face_sheets),
                 ("small", self.small), ("walk", self.walk), ("parts", self.parts), ("clip", self.clips)]
        errors = []
        for name, fn in steps:
            if not (self.want(name) or (name == "face" and any(o.startswith("face") for o in self.only or []))
                    or (name == "clip" and any(o.startswith("clip") for o in self.only or []))):
                continue
            t0 = time.time()
            try:
                fn()
            except Exception as e:  # one broken sheet must not stop the others
                import traceback
                traceback.print_exc()
                errors.append(dict(sheet=name, error=f"{type(e).__name__}: {e}"))
            print(f"[pack] {name}: {time.time() - t0:.0f} s", flush=True)
        return errors


def main():
    args = bk.script_args()
    import argparse
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--tiles")
    ap.add_argument("--only")
    ap.add_argument("--scale", type=float, default=1.0)
    a = ap.parse_args(args)
    only = [x.strip() for x in a.only.split(",")] if a.only else None
    tiles = a.tiles or os.path.join(os.path.dirname(os.path.abspath(a.out)), "tiles")
    t0 = time.time()
    p = Pack(os.path.abspath(a.out), tiles, a.scale, only)
    errors = p.run()
    rep = dict(figure=p.fig.id, blend=bpy.data.filepath, scale=a.scale, only=only, sheets=p.sheets, skipped=p.skipped,
               errors=errors, missing_images=p.fig.missing_images, seconds=round(time.time() - t0, 1))
    with open(os.path.join(a.out, "pack.json"), "w") as f:
        json.dump(rep, f, indent=1)
    print(f"[pack] done in {rep['seconds']} s, {len(p.sheets)} sheets, {len(errors)} errors", flush=True)
    sys.exit(1 if errors else 0)


main()
