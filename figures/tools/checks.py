"""Measured pass/fail checks for one figure, from its output files.

Two halves, one file, so the thresholds sit in one table:

    # geometry and poses, inside Blender (writes measure.json)
    blender --background --factory-startup figures/out/<id>/<id>.blend \
        --python figures/tools/checks.py -- --measure DIR/measure.json

    # everything, plain Python 3 (reads inventory.json and measure.json if present)
    python3 figures/tools/checks.py figures/out/<id> --out DIR

Writes DIR/checks.json and DIR/checks.md. Each check has a stable id, a
value, a threshold and a status: pass, fail, skipped (with the reason) or
info (reported, no threshold). Thresholds are review aids, not design
decisions. Where the design documents state a number, the source says so;
every other bar is the round-1 reviewer's (docs: figures review, R1-xx)
and is marked provisional.
"""

import json
import math
import os
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

# ---------------------------------------------------------------------- thresholds
# id: (what, comparison, threshold, unit, source, provisional)
PALETTE_PX = 64
# the blinks, which may blend look-at out (face.override-look-at, R4-01)
BLINK_EXPRESSIONS = ("blink", "blinkLeft", "blinkRight")
THRESHOLDS = {
    "proportions.head-share": ("Head height as a share of standing height (to the top of the head; feelers, gills and wing tips left out)", "<=", 0.55, "share", "R1-04: head 52 to 55 % of height", True),
    "reach.hand-above-head-centre": ("Highest hand reach within the declared limits, above the head's middle, in head heights", ">=", 0.0, "head heights", "R1 bar 3: a hand reaches above the head's equator", True),
    "look.up-range": ("Look-up range: head plus neck (plus spine and chest if declared) up-limits", ">=", 25.0, "degrees", "R1 bar 3: look up 25 degrees or more", True),
    "walk.foot-lift": ("Swing foot clearance over the walk, as a share of figure height", ">=", 0.015, "share", "R1-18: 1.3 to 3.2 mm (0.2 to 0.4 %) does not read as walking", True),
    "walk.floor-penetration": ("Lowest point of the figure over the walk clip", ">=", -1.0, "mm", "R1 bar 4: never sinks below the floor", True),
    "clips.floor-penetration": ("Lowest point of the figure over every clip (worst clip)", ">=", -1.0, "mm", "R1 bar 4", True),
    "walk.stride-match": ("Measured stride against [clips] walk stride in figure.toml", "<=", 0.10, "relative error", "R1-18: export a stride; feet must not slide", True),
    "walk.speed": ("Walk speed implied by the planted foot's travel", "info", None, "m/s", "R1-18 measured about 0.056 m/s", True),
    "budget.materials": ("Materials drawn for the default choices", "<=", 3, "materials", "rendering.md budget (proposal)", False),
    "budget.draws": ("Primitives drawn for the default choices (outlines and the shadow not counted; with them 2n + 1)", "<=", 8, "draws", "rendering.md budget (proposal)", False),
    "budget.triangles-default": ("Triangles drawn for the default choices", "<=", 10000, "triangles", "rendering.md budget (proposal)", False),
    "budget.triangles-worst": ("Triangles drawn for the heaviest choice of every option", "<=", 10000, "triangles", "rendering.md budget (proposal)", False),
    "budget.bones": ("Bones, spring end nodes included", "<=", 75, "bones", "rendering.md budget (proposal)", False),
    "budget.spring-joints": ("Spring joints", "<=", 30, "joints", "rendering.md budget (proposal)", False),
    "budget.skinned-meshes": ("Meshes with a skin drawn for the default choices; a mesh of see-through parts only (drawn in its own pass) is listed apart", "<=", 1, "meshes", "rendering.md budget (proposal); counted as drawn, not stored (R2-06)", False),
    "budget.textures": ("Textures in the .vrm", "<=", 3, "textures", "rendering.md budget (proposal)", False),
    "budget.texture-size": ("Largest texture side", "<=", 1024, "px", "rendering.md budget (proposal)", False),
    "budget.face-shapes": ("Morph targets on the face mesh", "<=", 40, "shapes", "rendering.md budget: about 40 (proposal)", False),
    "face.override-mouth": ("Expressions whose overrideMouth is not none (they mute speech)", "<=", 0, "expressions", "R1-17 / bar 2: speech moves the mouth under every mood", True),
    "face.override-blink": ("Expressions whose overrideBlink is not none", "<=", 0, "expressions", "R1-17 / bar 2: blinking under every mood", True),
    "face.override-look-at": ("Expressions whose overrideLookAt is not none (a blink blending it out is intended)", "<=", 0, "expressions", "R1-17 (gaze is an expression here); R4-01 the blinks blend it", True),
    "face.eye-px-64": ("One eye's height in pixels (what changes when it blinks), the whole figure 64 px tall, front", ">=", 7.0, "px", "R1-02: between the axolotl (6 px here, judged unreadable) and the bee (8 px, readable)", True),
    "face.mouth-px-64": ("Open mouth width in pixels (what changes at aa), the whole figure 64 px tall, front", ">=", 6.0, "px", "R1-02: the bee's mouth (6 px here) reads; the axolotl's (5 px) disappears", True),
    "limits.overlaps-single": ("Joint limits (each end, alone) with new mesh contacts", "<=", 0, "poses", "R1-24 / bar 7: limits safe", True),
    "limits.overlaps-combined": ("Combined poses at the limits with new mesh contacts", "<=", 0, "poses", "R1-24 / bar 7: limits safe in combination", True),
    "springs.gravity": ("Springs whose gravity power is zero", "<=", 0, "springs", "R1-25: gravity 0.05 to 0.1", True),
    "springs.keyed-by-clip": ("Spring joints (after a chain's first) that a clip also moves", "<=", 0, "bones", "R1-25: clips key only chain roots", True),
    "springs.hand-colliders": ("Hands carrying a spring collider", ">=", 2, "hands", "R1-25: a sphere collider on each hand", True),
    "anim.beat-rate": ("Fewest frames per cycle of any beat driver at the file's frame rate", ">=", 3.0, "frames", "animation.md: a beat at most a third of the frame rate", False),
    "anim.wing-beat-frames": ("Fewest frames per cycle of a wing beat", ">=", 6.0, "frames", "R1-20: 4 frames a cycle strobes", True),
    "anim.loop-closure": ("Largest jump between last and first key of a looping clip (.vrma and part track)", "<=", 1.0, "degrees", "R1: looping clips return to their first pose", True),
    "anim.sign-flips": ("Neighbouring rotation keys with opposite quaternion signs, all clips", "<=", 0, "keys", "R1-22", True),
    "anim.max-step": ("Largest rotation of one bone between neighbouring keys, all clips", "<=", 45.0, "degrees", "pop detector; no number in the docs or the review", True),
    "texture.uv-use": ("Share of each texture's area that UVs use (worst texture)", ">=", 0.60, "share", "R1 bar 6: textures packed above 60 %", True),
    "manifest.names": ("Names in figure.toml that the files do not have", "<=", 0, "names", "figure.toml must match the files", False),
    "blend.missing-images": ("Images the .blend refers to that are missing (they render magenta)", "<=", 0, "images", "the reviewer's magenta-wing trap", False),
}

FPS = 30
OVERLAP_RADIUS = 0.04  # share of height: triangles this near a rest contact count as part of it (provisional)


# ====================================================================== Blender half


def measure(out_path):
    import bpy
    import numpy as np
    import blendkit as bk

    f = bk.Figure(os.path.dirname(bpy.data.filepath))
    m = dict(figure=f.id, height_m=f.height, missing_images=f.missing_images, fps=f.fps)
    hb = f.bone("head")

    # head
    f.base()
    f.face({})
    hv = f.bone_verts([hb])
    allv = f.all_verts(1)
    m["floor_rest_mm"] = float(allv[:, 2].min() * 1000)
    if len(hv):
        top, bot = float(hv[:, 2].max()), float(hv[:, 2].min())
        m["head"] = dict(top=top, bottom=bot, height=top - bot, centre=(top + bot) / 2)
        # standing height to the top of the head: nothing that rises above it (feelers,
        # gills, wing tips) counts (R2-04: the butterfly's wing tips made its head look small)
        m["height_body_m"] = top - float(allv[:, 2].min())
        m["head_share"] = (top - bot) / m["height_body_m"]

    # reach: a small search over the arm's declared range; the right hand
    hand = f.bone("rightHand")
    if hand and "head" in m:
        best = None
        uy = f.limit("upperArm", "y") or [0, 0]
        for sz in ("max", 0):
            for y in np.linspace(uy[0], uy[1], 7):
                for lz in ("max", 0):
                    spec = [("shoulder", "R", "z", sz), ("upperArm", "R", "z", "max"), ("upperArm", "R", "y", float(y)), ("lowerArm", "R", "z", lz)]
                    pose, text = f.pose_from(spec)
                    f.apply(pose)
                    v = f.bone_verts([hand])
                    if len(v) and (best is None or v[:, 2].max() > best[0]):
                        best = (float(v[:, 2].max()), text)
        if best:
            m["reach"] = dict(hand_top=best[0], pose=best[1], above_centre_heads=(best[0] - m["head"]["centre"]) / m["head"]["height"])

    # walk and every clip: floor, feet, stride
    feet = [f.bone("leftFoot"), f.bone("rightFoot")]
    m["clips"] = {}
    for name in sorted(f.actions):
        a, b, loops = f.clip_frames(name)
        last = b - 1 if loops and b > a else b
        lows = []
        foot = []
        for fr in range(a, last + 1):
            f.play(name, fr)
            bpy.context.view_layer.update()
            lows.append(float(f.all_verts(1)[:, 2].min()))
            if name == "walk":
                row = []
                for x in feet:
                    v = f.bone_verts([x]) if x else np.zeros((0, 3))
                    row.append((float(v[:, 2].min()), float(v[:, 1].mean())) if len(v) else (math.nan, math.nan))
                foot.append(row)
        rec = dict(frames=[a, b], loops=loops, lowest_mm=min(lows) * 1000 if lows else None)
        if lows:  # which part is lowest, at the lowest frame
            f.play(name, a + int(np.argmin(lows)))
            rec["lowest_part"] = min(f.meshes, key=lambda o: f.verts(o)[0][:, 2].min()).name
        if name == "walk" and foot:
            fz = np.array([[r[0][0], r[1][0]] for r in foot])
            fy = np.array([[r[0][1], r[1][1]] for r in foot])
            ground = np.nanmin(fz)
            rec["foot_lift_mm"] = float(np.nanmin(np.nanmax(fz, axis=0) - ground) * 1000)  # the weaker foot's best clearance
            rec["foot_lowest_mm"] = float(ground * 1000)
            # the planted foot's travel per frame step, over the steps where the same foot stays
            # lowest, times the steps in the cycle: summing only those steps left out the steps where
            # the lowest foot changes (2 of 18 for the bee: the 11 % short of R2-05)
            travel, counted = 0.0, 0
            steps = len(fz) - 1 + (1 if loops else 0)
            for i in range(1, len(fz) + (1 if loops else 0)):
                a0, a1 = fz[i - 1], fz[i % len(fz)]
                p0, p1 = int(np.nanargmin(a0)), int(np.nanargmin(a1))
                if p0 == p1:
                    travel += abs(fy[i % len(fz), p1] - fy[i - 1, p1])
                    counted += 1
            stride = travel / counted * steps if counted else 0.0
            rec["stride_m"] = stride
            rec["cycle_s"] = (last - a + 1) / f.fps
            rec["speed_mps"] = stride / rec["cycle_s"] if rec["cycle_s"] else None
        m["clips"][name] = rec

    # overlaps at the declared limits, alone and combined
    f.overlap_reference(OVERLAP_RADIUS * f.height)
    single, combined = [], []

    def test(bucket, name, pose):
        f.apply(pose)
        hits = f.overlaps()
        bucket.append(dict(pose=name, hits=[list(h) for h in hits]))

    for l in f.humanoid_limits():
        for v in l["range"]:
            pose, _ = f.pose_from([(l["key"], "LR" if len(l["bones"]) > 1 else None, l["axis_text"], v)])
            test(single, f"{l['key']} {l['axis_text']} {v:+g}", pose)
    ex = f.extra_limits()
    for l in ex:
        for v in l["range"]:
            test(single, f"{l['key']} {l['axis_text']} {v:+g}", f.extra_pose(l, v))
    combos = [
        ("head up, turned", [("head", None, "x", "min"), ("neck", None, "x", "min"), ("head", None, "y", "max"), ("neck", None, "y", "max")]),
        ("head down, turned", [("head", None, "x", "max"), ("neck", None, "x", "max"), ("head", None, "y", "max"), ("neck", None, "y", "max")]),
        ("head up, tilted", [("head", None, "x", "min"), ("head", None, "z", "max"), ("neck", None, "z", "max")]),
        ("arm forward, elbow bent", [("upperArm", "LR", "y", "min"), ("lowerArm", "LR", "y", "min")]),
        ("arm down, elbow bent", [("upperArm", "LR", "z", "min"), ("lowerArm", "LR", "y", "min")]),
        ("arm up, forearm up", [("shoulder", "LR", "z", "max"), ("upperArm", "LR", "z", "max"), ("lowerArm", "LR", "z", "max")]),
        ("arm back and down", [("upperArm", "LR", "y", "max"), ("upperArm", "LR", "z", "min")]),
        ("arm forward and up", [("upperArm", "LR", "y", "min"), ("upperArm", "LR", "z", "max")]),
        ("crouch: hip and knee", [("upperLeg", "LR", "x", "min"), ("lowerLeg", "LR", "x", "max")]),
        ("leg back, knee bent", [("upperLeg", "LR", "x", "max"), ("lowerLeg", "LR", "x", "max")]),
    ]
    for name, spec, _face in bk.POSES:
        combos.append(("pose: " + name, spec))
    f.use_combined = True  # a manifest may declare narrower ranges that are safe together
    for name, spec in combos:
        test(combined, name, f.pose_from(spec)[0])
    for end in (0, 1):
        for name, spec in (("head up, turned", combos[0][1]), ("wave", bk.POSES[7][1]), ("arms up", combos[5][1])):
            pose = f.pose_from(spec)[0]
            for l in ex:
                for bn, turns in f.extra_pose(l, l["range"][end]).items():
                    pose.setdefault(bn, []).extend(turns)
            if ex:
                test(combined, f"every part at its {'min' if end == 0 else 'max'}, {name}", pose)
    f.use_combined = False
    m["overlaps"] = dict(single=single, combined=combined, radius_m=OVERLAP_RADIUS * f.height,
                         reference_pairs=[list(p) for p in f._ref_pairs])

    # face features at 64 px: the whole figure framed 64 px tall, front. Rendered at
    # neutral, blinkLeft and aa; the pixels that change are the eye and the open mouth
    # as they show at that size (a rim the colour of the skin does not count).
    m["face64"] = face64(f, os.path.join(os.path.dirname(out_path), "face64"))
    with open(out_path, "w") as fh:
        json.dump(m, fh, indent=1, default=float)
    print("[checks] measured", out_path, flush=True)


def face64(f, tiles):
    import bpy
    import numpy as np
    import blendkit as bk
    if not f.expr.get("blinkLeft") and not f.expr.get("blink"):
        return dict(eye=None, mouth=None, note="no blink expression")
    r = bk.Renderer(f, tiles, scale=1.0, samples=16)
    f.base()
    f.face({})
    t, d = r.fit(f.all_verts(2), 0, 8, 64, 64, margin=0.94)
    r.aim(t, 0, 8, d)
    shots = {}
    for n, w in (("neutral", {}), ("blinkLeft", {"blinkLeft": 1.0} if f.expr.get("blinkLeft") else {"blink": 1.0}), ("aa", {"aa": 1.0})):
        f.face(w)
        shots[n] = bk.load_px(r.tile("face64-" + n, ["face64", n], "", 64, 64, scaled=False))[:, :, :3]
    f.face({})

    def box(a, b):
        diff = np.abs(a - b).max(axis=2) > 0.08
        if not diff.any():
            return None
        ys, xs = np.nonzero(diff)
        return dict(w=int(xs.max() - xs.min() + 1), h=int(ys.max() - ys.min() + 1), pixels=int(diff.sum()))
    return dict(eye=box(shots["neutral"], shots["blinkLeft"]), mouth=box(shots["neutral"], shots["aa"]) if f.expr.get("aa") else None,
                tiles=tiles, note="pixels that change between neutral and blinkLeft (one eye) or aa (the open mouth)")


# ====================================================================== plain half


def evaluate(out_dir, inv, meas, toml):
    import manifest
    res = []

    def put(cid, value, detail="", skip=None):
        what, op, thr, unit, src, prov = THRESHOLDS[cid]
        if skip:
            status = "skipped"
        elif op == "info" or value is None:
            status = "info" if op == "info" else "skipped"
            skip = skip or (None if op == "info" else "no value")
        else:
            ok = {"<=": value <= thr, ">=": value >= thr, "==": value == thr}[op]
            status = "pass" if ok else "fail"
        res.append(dict(id=cid, what=what, value=_r(value), threshold=None if op == "info" else f"{op} {thr}", unit=unit,
                        status=status, provisional=prov, source=src, detail=detail, reason=skip))

    t = inv["totals"]
    d = inv["drawn"]
    no_meas = None if meas else "no Blender measurements (measure step did not run)"
    # proportions, reach, look
    if meas and "head_share" in meas:
        put("proportions.head-share", meas["head_share"], f"head {meas['head']['height']:.3f} m of {meas['height_body_m']:.3f} m ({meas['height_m']:.3f} m with feelers or gills)")
    else:
        put("proportions.head-share", None, skip=no_meas or "no head geometry")
    rc = (meas or {}).get("reach")
    put("reach.hand-above-head-centre", rc["above_centre_heads"] if rc else None,
        f"best pose: {', '.join(rc['pose'])}" if rc else "", skip=no_meas or (None if rc else "no right hand or head"))
    lims = manifest.limits(toml, set()) if toml else []
    ups = {l["key"]: -l["range"][0] for l in lims if l["kind"] == "humanoid" and l["axis_text"] == "x" and l["key"] in ("head", "neck", "spine", "chest")}
    put("look.up-range", sum(max(0, v) for v in ups.values()) if ups else None,
        ", ".join(f"{k} {v:g}" for k, v in ups.items()), skip=None if ups else "no head or neck x limit in figure.toml")
    # walk and floor
    clips_m = (meas or {}).get("clips", {})
    w = clips_m.get("walk")
    h = (meas or {}).get("height_m") or 1.0
    if w and "foot_lift_mm" in w:
        put("walk.foot-lift", w["foot_lift_mm"] / 1000 / h, f"{w['foot_lift_mm']:.1f} mm of {h * 1000:.0f} mm")
        put("walk.floor-penetration", w["lowest_mm"], f"lowest part {w.get('lowest_part')}; lowest foot {w['foot_lowest_mm']:.1f} mm")
        stride = (manifest.clips(toml).get("walk") or {}).get("stride") if toml else None
        if stride:
            put("walk.stride-match", abs(w["stride_m"] - stride) / stride, f"measured {w['stride_m']:.3f} m, manifest {stride} m")
        else:
            put("walk.stride-match", None, f"measured {w['stride_m']:.3f} m per cycle", skip="no stride in figure.toml [clips] walk")
        put("walk.speed", w["speed_mps"], f"{w['stride_m'] * 1000:.0f} mm per {w['cycle_s']:.2f} s cycle; {w['speed_mps'] / h:.2f} heights/s")
    else:
        why = no_meas or "no walk clip"
        for cid in ("walk.foot-lift", "walk.floor-penetration", "walk.stride-match", "walk.speed"):
            put(cid, None, skip=why)
    lows = {k: v["lowest_mm"] for k, v in clips_m.items() if v.get("lowest_mm") is not None}
    if lows:
        worst = min(lows, key=lows.get)
        below = [f"{k} {v:.1f}" for k, v in sorted(lows.items(), key=lambda kv: kv[1]) if v < THRESHOLDS["clips.floor-penetration"][2]]
        put("clips.floor-penetration", lows[worst], f"worst {worst} ({clips_m[worst].get('lowest_part')}); below the bar: {', '.join(below) or 'none'}")
    else:
        put("clips.floor-penetration", None, skip=no_meas or "no clips")
    # budgets
    put("budget.materials", len(d["default"]["materials"]), f"{', '.join(d['default']['materials'])}; {t['materials']} in the file")
    put("budget.draws", d["default"]["primitives"], f"{t['primitives_in_file']} primitives in the file")
    put("budget.triangles-default", d["default"]["triangles"], f"meshes {', '.join(d['default']['meshes'])}; {t['triangles_in_file']} in the file")
    put("budget.triangles-worst", d["worst"]["triangles"], f"meshes {', '.join(d['worst']['meshes'])}")
    put("budget.bones", t["bones"] + t["end_nodes"], f"{t['bones']} bones and {t['end_nodes']} end nodes")
    put("budget.spring-joints", t["spring_joints"])
    # drawn, not stored (R2-06): the option meshes a choice does not show cost nothing
    skinned = {m["name"]: m for m in inv["meshes"] if m["skinned"]}
    alpha = {m["name"]: m.get("alpha", "OPAQUE") for m in inv["materials"]}

    def see_through(name):
        return all(alpha.get(p["material"], "OPAQUE") != "OPAQUE" for p in skinned[name]["primitives"])

    def split(ms):
        ms = [x for x in ms if x in skinned]
        return [x for x in ms if not see_through(x)], [x for x in ms if see_through(x)]
    dop, dsee = split(d["default"]["meshes"])
    wop, wsee = split(d["worst"]["meshes"])
    put("budget.skinned-meshes", len(dop),
        f"default: {', '.join(dop)}" + (f" and see-through {', '.join(dsee)}" if dsee else "")
        + f"; heaviest choice: {', '.join(wop)}" + (f" and see-through {', '.join(wsee)}" if wsee else "")
        + f"; {t['skinned_meshes']} stored")
    put("budget.textures", t["textures"])
    put("budget.texture-size", t["largest_texture"] if t["textures"] else None, skip=None if t["textures"] else "no textures")
    put("budget.face-shapes", t["morph_targets"])
    # face overrides
    ex = inv["expressions"]
    for cid, key in (("face.override-mouth", "override_mouth"), ("face.override-blink", "override_blink"), ("face.override-look-at", "override_look_at")):
        # R4-01: a blink that blends look-at out is intended (a blink must
        # close the eye, not leave a sideways slit), so it does not count
        bad = {k: e[key] for k, e in ex.items() if e[key] != "none"
               and not (key == "override_look_at" and k in BLINK_EXPRESSIONS and e[key] == "blend")}
        put(cid, len(bad), ", ".join(f"{k} {v}" for k, v in bad.items()) or "none")
    f64 = (meas or {}).get("face64") or {}
    put("face.eye-px-64", f64["eye"]["h"] if f64.get("eye") else None, f"eye box {f64['eye']['w']} x {f64['eye']['h']} px, {f64['eye']['pixels']} px changed" if f64.get("eye") else "",
        skip=no_meas or (None if f64.get("eye") else "no blink shape to find the eye"))
    put("face.mouth-px-64", f64["mouth"]["w"] if f64.get("mouth") else None, f"mouth box {f64['mouth']['w']} x {f64['mouth']['h']} px, {f64['mouth']['pixels']} px changed" if f64.get("mouth") else "",
        skip=no_meas or (None if f64.get("mouth") else "no aa shape to find the mouth"))
    # overlaps
    ov = (meas or {}).get("overlaps")
    for cid, key in (("limits.overlaps-single", "single"), ("limits.overlaps-combined", "combined")):
        if ov is None:
            put(cid, None, skip=no_meas)
            continue
        bad = [p for p in ov[key] if p["hits"]]
        det = "; ".join(f"{p['pose']}: " + ", ".join(f"{a}/{b} {n}" for a, b, n in p["hits"]) for p in bad)
        put(cid, len(bad), f"{len(ov[key])} poses tested. " + (det or "no new contacts"))
    # springs
    sp = inv["springs"]
    if sp:
        zero = [s["name"] for s in sp if max(s["gravity"] or [0]) == 0]
        put("springs.gravity", len(zero), ", ".join(zero) or "none")
        driven = {j for s in sp for j in s["joints"][1:]}
        human_to_node = inv["humanoid"]
        keyed = {}
        for c in inv["clips"]:
            for b in c["humanoid_moving"]:
                n = human_to_node.get(b, b)
                if n in driven:
                    keyed.setdefault(n, set()).add(c["name"])
        for p in inv["part_tracks"]:
            for n in p["moving"]:
                if n in driven:
                    keyed.setdefault(n, set()).add(p["name"])
        put("springs.keyed-by-clip", len(keyed), "; ".join(f"{k} ({', '.join(sorted(v)[:4])}{'...' if len(v) > 4 else ''})" for k, v in sorted(keyed.items())) or "none")
        hands = {inv["humanoid"].get("leftHand"), inv["humanoid"].get("rightHand")} - {None}
        on = {c["node"] for c in inv["colliders"]}
        with_col = [hnd for hnd in hands if any(c == hnd or _descends(inv, c, hnd) for c in on)]  # on the hand or below it
        put("springs.hand-colliders", len(with_col), f"colliders on {', '.join(sorted(on)) or 'nothing'}")
    else:
        for cid in ("springs.gravity", "springs.keyed-by-clip", "springs.hand-colliders"):
            put(cid, None, skip="no springs in the .vrm")
    # beats
    beats = []
    for drv in (manifest.drivers(toml) if toml else []):
        if drv.get("kind") == "beat" and drv.get("rate"):
            beats.append((drv["name"], FPS / float(drv["rate"]), any("wing" in b for b in drv.get("bones", []))))
    if beats:
        worst = min(beats, key=lambda b: b[1])
        put("anim.beat-rate", worst[1], ", ".join(f"{n} {fr:.1f}" for n, fr, _ in beats))
        wings = [b for b in beats if b[2]]
        if wings:
            ww = min(wings, key=lambda b: b[1])
            put("anim.wing-beat-frames", ww[1], f"{ww[0]} at {FPS / ww[1]:g} beats/s")
        else:
            put("anim.wing-beat-frames", None, skip="no wing beat driver")
    else:
        put("anim.beat-rate", None, skip="no beat drivers in figure.toml")
        put("anim.wing-beat-frames", None, skip="no beat drivers in figure.toml")
    # loops, flips, steps
    decl = manifest.clips(toml) if toml else {}
    loops = [c for c in inv["clips"] if decl.get(c["name"], {}).get("loops")]
    pt = {p["name"]: p for p in inv["part_tracks"]}
    if loops:
        vals = [(c["name"], max(c["loop_delta_deg"], pt.get(c["name"], {}).get("loop_delta_deg", 0.0))) for c in loops]
        worst = max(vals, key=lambda v: v[1])
        put("anim.loop-closure", worst[1], f"worst {worst[0]}; " + ", ".join(f"{n} {v:g}" for n, v in vals if v > 0.01))
    else:
        put("anim.loop-closure", None, skip="no clip declared as looping")
    allc = inv["clips"] + inv["part_tracks"]
    flips = [(c["name"], c["sign_flips"]) for c in allc if c["sign_flips"]]
    put("anim.sign-flips", sum(n for _, n in flips), ", ".join(f"{n} {k}" for n, k in flips) or "none")
    st = max(allc, key=lambda c: c["max_step_deg"], default=None)
    put("anim.max-step", st["max_step_deg"] if st else None, f"{st['name']}: {st['max_step_target']}" if st else "", skip=None if st else "no clips")
    # textures
    # a colour atlas of 64 px or less is sampled at points, so its area use says nothing
    tx = [x for x in inv["textures"] if x["uv_area_used"] is not None and max(x.get("size") or [PALETTE_PX + 1]) > PALETTE_PX]
    if tx:
        worst = min(tx, key=lambda x: x["uv_area_used"])
        put("texture.uv-use", worst["uv_area_used"], ", ".join(f"{x['image']} {x['uv_area_used']:.2f}" for x in tx))
    else:
        put("texture.uv-use", None, skip="no textures with UVs")
    # manifest, images
    if inv["manifest"]["found"]:
        bad = [r for r in inv["manifest"]["cross_check"] if not r["ok"]]
        put("manifest.names", len(bad), "; ".join(f"{r['what']}: {r['name']}" for r in bad) or f"{len(inv['manifest']['cross_check'])} names checked")
    else:
        put("manifest.names", None, skip="no figure.toml")
    if meas:
        put("blend.missing-images", len(meas.get("missing_images", [])), ", ".join(meas.get("missing_images", [])) or "none")
    else:
        put("blend.missing-images", None, skip=no_meas)
    return res


def _descends(inv, name, ancestor):
    par = {b["name"]: b["parent"] for b in inv["bones"]}
    while name in par and par[name]:
        name = par[name]
        if name == ancestor:
            return True
    return False


def _r(v):
    if isinstance(v, float):
        return round(v, 4) if abs(v) < 100 else round(v, 1)
    return v


def markdown(fig, res):
    n = {s: sum(1 for r in res if r["status"] == s) for s in ("pass", "fail", "skipped", "info")}
    L = [f"# Checks: {fig}\n", f"{n['pass']} pass, {n['fail']} fail, {n['skipped']} skipped, {n['info']} info. "
         "P: provisional threshold (a reviewer's bar, not a design decision).\n",
         "| Check | Value | Threshold | Status | P | Detail |", "|---|---|---|---|---|---|"]
    for r in res:
        val = "-" if r["value"] is None else f"{r['value']} {r['unit']}"
        det = r["reason"] if r["status"] == "skipped" else r["detail"]
        det = (det or "").replace("|", "/")
        if len(det) > 300:
            det = det[:297] + "..."
        L.append(f"| `{r['id']}` | {val} | {r['threshold'] or '-'} | **{r['status']}** | {'P' if r['provisional'] else ''} | {det} |")
    L.append("\n## Thresholds\n\n| Check | What | Source |\n|---|---|---|")
    for cid, (what, _op, _t, _u, src, prov) in THRESHOLDS.items():
        L.append(f"| `{cid}` | {what} | {src}{' (provisional)' if prov else ''} |")
    return "\n".join(L) + "\n"


def main_plain(argv):
    import argparse
    import inventory
    import manifest
    ap = argparse.ArgumentParser()
    ap.add_argument("figure_out")
    ap.add_argument("--out")
    ap.add_argument("--inventory", help="inventory.json (default: <out>/inventory.json, else built now)")
    ap.add_argument("--measure", help="measure.json from the Blender half (default: <out>/measure.json)")
    a = ap.parse_args(argv)
    out = a.out or a.figure_out
    os.makedirs(out, exist_ok=True)
    fig = os.path.basename(os.path.normpath(a.figure_out))
    ip = a.inventory or os.path.join(out, "inventory.json")
    inv = json.load(open(ip)) if os.path.exists(ip) else inventory.build(a.figure_out)
    mp = a.measure or os.path.join(out, "measure.json")
    meas = json.load(open(mp)) if os.path.exists(mp) else None
    toml = manifest.load(inv["manifest"]["path"]) if inv["manifest"].get("path") else None
    res = evaluate(a.figure_out, inv, meas, toml)
    rep = dict(figure=fig, checks=res, measured=meas is not None,
               counts={s: sum(1 for r in res if r["status"] == s) for s in ("pass", "fail", "skipped", "info")})
    with open(os.path.join(out, "checks.json"), "w") as fh:
        json.dump(rep, fh, indent=1)
    with open(os.path.join(out, "checks.md"), "w") as fh:
        fh.write(markdown(fig, res))
    print(os.path.join(out, "checks.md"))


if __name__ == "__main__":
    try:
        import bpy  # noqa: F401
        IN_BLENDER = True
    except ImportError:
        IN_BLENDER = False
    if IN_BLENDER:
        args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
        import argparse
        ap = argparse.ArgumentParser()
        ap.add_argument("--measure", required=True)
        measure(os.path.abspath(ap.parse_args(args).measure))
    else:
        main_plain(sys.argv[1:])
