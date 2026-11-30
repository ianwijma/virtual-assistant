"""Checks a built figure, and writes <out>/validation.json and .txt.

1. Skeleton: the VRM 1.0 humanoid (required bones, the humanoid parent
   chain, T-pose within 5 degrees), the naming rule for extra bones and
   where they hang, and rolls that mirror between .L and .R.
2. Weights: every vertex weighted to a deforming bone, weights summing to
   1, at most four per vertex, rigid parts on exactly one bone.
3. Clipping: parts that must not meet are tested for intersecting
   triangles (BVH overlap of the deformed meshes) in the rest pose, in
   every second frame of every clip, and in each stress pose, for every
   kind. Parts meant to join are allowed by the figure's ALLOW list, either
   anywhere or only near a joint.
"""

import fnmatch
import json
import math
import os
import time

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from . import anim, geom, rig


# --------------------------------------------------------------------------
# 1. Skeleton


def check_skeleton(arm):
    errs, warns = [], []
    bones = arm.data.bones
    by_name = {b.name: b for b in bones}
    vrm_of = {v: k for k, v in rig.HUMANOID.items()}
    for hb in rig.REQUIRED:
        if rig.HUMANOID[hb] not in by_name:
            errs.append(f"required humanoid bone {hb} ({rig.HUMANOID[hb]}) is missing")
    for hb, name in rig.HUMANOID.items():
        if name not in by_name:
            continue
        want = rig.HUMANOID_PARENT.get(hb)
        if want is None:
            continue
        p = by_name[name].parent
        while p is not None and p.name not in vrm_of:
            p = p.parent
        got = vrm_of.get(p.name) if p else None
        if got != want:
            errs.append(f"{name}: nearest humanoid parent is {got}, VRM wants {want}")
    root = [b for b in bones if b.parent is None]
    if [b.name for b in root] != ["hips"]:
        errs.append(f"the skeleton should have one root, hips; it has {[b.name for b in root]}")

    def direction(b):
        return (b.tail_local - b.head_local).normalized()
    tpose = {"upperArm.L": (1, 0, 0), "lowerArm.L": (1, 0, 0), "hand.L": (1, 0, 0),
             "upperArm.R": (-1, 0, 0), "lowerArm.R": (-1, 0, 0), "hand.R": (-1, 0, 0),
             "upperLeg.L": (0, 0, -1), "lowerLeg.L": (0, 0, -1), "upperLeg.R": (0, 0, -1), "lowerLeg.R": (0, 0, -1),
             "spine": (0, 0, 1), "chest": (0, 0, 1), "neck": (0, 0, 1), "head": (0, 0, 1)}
    for name, d in tpose.items():
        if name in by_name:
            ang = math.degrees(direction(by_name[name]).angle(Vector(d)))
            if ang > 5:
                errs.append(f"{name} is {ang:.1f} degrees off the T-pose")
    for b in bones:
        if b.name in vrm_of:
            continue
        m = rig.EXTRA_NAME.match(b.name)
        if not m:
            errs.append(f"extra bone {b.name} does not follow the naming rule")
            continue
        p = b.parent
        while p is not None and p.name not in vrm_of:
            p = p.parent
        if p is None:
            errs.append(f"extra bone {b.name} hangs from no humanoid bone")
            continue
        kind = m.group("kind")
        want = rig.KNOWN_KINDS.get(kind)
        if want and rig.HUMANOID.get(want, want) != p.name:
            errs.append(f"{b.name}: a {kind} hangs from {want}, not {p.name}")
        if not want:
            warns.append(f"{b.name}: '{kind}' is not a kind the framework knows; it gets no shared behaviour")
    for b in bones:
        if ".L" in b.name:
            twin = by_name.get(rig.mirror_name(b.name))
            if not twin:
                errs.append(f"{b.name} has no mirror twin")
                continue
            ml = b.matrix_local.to_3x3()
            mr = twin.matrix_local.to_3x3()
            for i, ax in enumerate("XYZ"):
                a = ml.col[i]
                r = mr.col[i]
                mirrored = Vector((-a.x, a.y, a.z))
                if ax == "X":
                    ok = (r + mirrored).length < 1e-3 or (r - mirrored).length < 1e-3
                else:
                    ok = (r - mirrored).length < 1e-3
                if not ok:
                    errs.append(f"rolls of {b.name} and {twin.name} do not mirror (axis {ax})")
                    break
    return errs, warns


# --------------------------------------------------------------------------
# 2. Weights


def check_weights(objs, arm):
    errs = []
    deform = {b.name for b in arm.data.bones if b.use_deform}
    for ob in objs:
        names = {g.index: g.name for g in ob.vertex_groups}
        bad, unnorm, many = 0, 0, 0
        rigid = ob.get("rigid")
        rigid_bad = 0
        for v in ob.data.vertices:
            gs = [(names[g.group], g.weight) for g in v.groups if g.weight > 1e-5 and names[g.group] in deform]
            if not gs:
                bad += 1
                continue
            s = sum(w for _, w in gs)
            if abs(s - 1) > 1e-3:
                unnorm += 1
            if len(gs) > 4:
                many += 1
            if rigid and (len(gs) != 1 or gs[0][0] != rigid or abs(gs[0][1] - 1) > 1e-4):
                rigid_bad += 1
        for n, what in ((bad, "unweighted"), (unnorm, "not normalised"), (many, "with more than 4 bones"),
                        (rigid_bad, f"not 100% on {rigid}")):
            if n:
                errs.append(f"{ob.name}: {n} vertices {what}")
        mods = [m for m in ob.modifiers if m.type == "ARMATURE" and m.object == arm]
        if not mods:
            errs.append(f"{ob.name}: no armature modifier")
    return errs


# --------------------------------------------------------------------------
# 3. Clipping


def part_name(ob):
    """The name used in ALLOW rules: the object name without its option set."""
    return ob.name


def deformed(ob, dg):
    ev = ob.evaluated_get(dg)
    me = ev.to_mesh()
    n = len(me.vertices)
    co = np.empty(n * 3, dtype=np.float64)
    me.vertices.foreach_get("co", co)
    co = co.reshape(n, 3)
    M = np.array(ob.matrix_world)
    co = co @ M[:3, :3].T + M[:3, 3]
    me.calc_loop_triangles()
    nt = len(me.loop_triangles)
    tri = np.empty(nt * 3, dtype=np.int32)
    me.loop_triangles.foreach_get("vertices", tri)
    tri = tri.reshape(nt, 3)
    ev.to_mesh_clear()
    return co, tri


def match(pattern, name):
    return fnmatch.fnmatchcase(name, pattern)


def zone_bone(pattern, a, b, arm):
    """Resolve a zone bone pattern like 'upperArm.?' against the part names:
    '?' takes the side of whichever part has one; 'wing-*' takes the wing's
    own bone."""
    for name in (a, b):
        side = ".L" if ".L" in name else ".R" if ".R" in name else None
        cand = pattern.replace(".?", side) if (side and ".?" in pattern) else pattern
        if "*" in cand:
            base = name.split("@")[0]
            for bn in arm.data.bones.keys():
                if match(cand, bn) and bn.startswith(base):
                    return bn
            continue
        if cand in arm.data.bones:
            return cand
    return None


def allowed_rule(rules, a, b):
    """(allowed, zone): zone None allows the pair anywhere; otherwise a
    zone (bone, radius), or a list of them when several rules name the
    pair (a contact inside any of them is allowed)."""
    zones = []
    for pa, pb, zone in rules:
        if (match(pa, a) and match(pb, b)) or (match(pa, b) and match(pb, a)):
            if zone is None:
                return True, None
            zones.append(zone)
    if not zones:
        return False, None
    return True, zones[0] if len(zones) == 1 else zones


def inside(p, entry):
    co, tri, lo, hi, bvh = entry
    if np.any(p < lo) or np.any(p > hi):
        return False
    loc, nrm, _, _ = bvh.find_nearest(Vector(p))
    return loc is not None and (Vector(p) - loc).dot(nrm) < 0


def hidden(pa, pb, a, b, data, closed):
    """Both triangles lie inside a third closed part, so nobody sees them."""
    for c in closed:
        if c in (a, b):
            continue
        if inside(pa, data[c]) and inside(pb, data[c]):
            return True
    return False


def sink(co, entry, centre, r):
    """How deep the points co sink into the closed part entry, ignoring
    points within r of centre (the joint); centre and r may be lists (any
    of several joints)."""
    lo, hi = entry[2], entry[3]
    cs, rs = (centre, r) if isinstance(r, (list, tuple)) else ([centre], [r])
    m = np.all((co >= lo) & (co <= hi), axis=1)
    for c, rr in zip(cs, rs):
        m &= np.linalg.norm(co - c, axis=1) > rr
    deepest = 0.0
    bvh = entry[4]
    for p in co[m]:
        loc, nrm, _, dist = bvh.find_nearest(Vector(p))
        if loc is not None and (Vector(p) - loc).dot(nrm) < 0:
            deepest = max(deepest, dist)
    return deepest


# A joined pair may touch outside its joint zone if neither part sinks into
# the other deeper than this (kit units, about 7 mm): a graze, not a clip.
DEPTH_TOL = 0.025


def clip_check(objs, arm, rules, label, results, dg, depth_tol=DEPTH_TOL):
    dg.update()
    data = {}
    for ob in objs:
        co, tri = deformed(ob, dg)
        lo, hi = co.min(axis=0), co.max(axis=0)
        bvh = BVHTree.FromPolygons([tuple(v) for v in co], [tuple(t) for t in tri], all_triangles=True)
        data[ob.name] = (co, tri, lo, hi, bvh)
    names = sorted(data)
    closed = [ob.name for ob in objs if ob.get("closed")]
    found = []
    for i, a in enumerate(names):
        for b in names[i + 1:]:
            ca, ta, la, ha, ba = data[a]
            cb, tb, lb, hb, bb = data[b]
            if np.any(ha < lb) or np.any(hb < la):
                continue
            ok, zone = allowed_rule(rules, a, b)
            if ok and zone is None:
                continue
            pairs = ba.overlap(bb)
            if not pairs:
                continue
            if ok and zone is not None:
                centres, radii = [], []
                for bone, radius in (zone if isinstance(zone, list) else [zone]):
                    bn = zone_bone(bone, a, b, arm)
                    if bn is None:
                        raise RuntimeError(f"zone bone {bone} not found for {a} / {b}")
                    centres.append(np.array(arm.matrix_world @ arm.pose.bones[bn].head))
                    radii.append(radius * geom.UNIT)
                keep = []
                for ia, ib in pairs:
                    pa = ca[ta[ia]].mean(axis=0)
                    pb = cb[tb[ib]].mean(axis=0)
                    if all(np.linalg.norm(pa - c) > r and np.linalg.norm(pb - c) > r for c, r in zip(centres, radii)):
                        keep.append((ia, ib))
                pairs = keep
                if pairs and depth_tol > 0:
                    d = max(sink(ca, data[b], centres, radii) if b in closed else 0.0,
                            sink(cb, data[a], centres, radii) if a in closed else 0.0)
                    if d < depth_tol * geom.UNIT:
                        pairs = []
            if pairs:
                pairs = [(ia, ib) for ia, ib in pairs
                         if not hidden(ca[ta[ia]].mean(axis=0), cb[tb[ib]].mean(axis=0), a, b, data, closed)]
            if pairs:
                ia, ib = pairs[0]
                where = ca[ta[ia]].mean(axis=0)
                found.append(dict(a=a, b=b, count=len(pairs), at=[round(float(x), 3) for x in where]))
    floor = min(float(data[n][2][2]) for n in names) if names else 0.0
    results.append(dict(label=label, hits=found, floor=floor))
    return found


# --------------------------------------------------------------------------
# 4. Limits in combination (R1-24)

# Joints that move together. Each group's limits are tried at every corner
# (each axis at one end or the other, all of them at once), and every pair
# of axes at its four corners with the rest at zero. A figure may give its
# own COMBINED_GROUPS (lists of LIMITS keys).
COMBINED_GROUPS = [
    ["shoulder.LR", "upperArm.LR", "lowerArm.LR"],
    ["spine", "chest", "neck", "head"],
    ["upperLeg.LR", "lowerLeg.LR"],
    ["upperArm.LR", "head"],
]


def combined_poses(limits, groups, base=None):
    """{label: pose} at the corners of each group's limits."""
    import itertools
    base = base or {}
    poses = {}
    for gi, group in enumerate(groups):
        axes = [(bone, ax, rng) for bone in group if bone in limits for ax, rng in limits[bone].items()]
        if not axes:
            continue

        def pose_of(choice):
            p = {k: list(v) for k, v in base.items() if k != "loc"}
            for (bone, ax, rng), c in zip(axes, choice):
                if c is None:
                    continue
                p[bone] = [t for t in p.get(bone, []) if t[0] != ax] + [(ax, rng[c])]
            # keep each bone's axes in the LIMITS order
            for bone in group:
                if bone in p and bone in limits:
                    order = list(limits[bone])
                    p[bone] = sorted(p[bone], key=lambda t: order.index(t[0]) if t[0] in order else -1)
            return p
        n = len(axes)
        if n <= 7:
            for choice in itertools.product((0, 1), repeat=n):
                tag = ",".join(f"{b}:{a}{'-+'[c]}" for (b, a, _), c in zip(axes, choice))
                poses[f"g{gi} {tag}"] = pose_of(choice)
        for i, j in itertools.combinations(range(n), 2):
            for ci, cj in itertools.product((0, 1), repeat=2):
                choice = [None] * n
                choice[i], choice[j] = ci, cj
                tag = f"{axes[i][0]}:{axes[i][1]}{'-+'[ci]},{axes[j][0]}:{axes[j][1]}{'-+'[cj]}"
                poses.setdefault(f"g{gi} {tag}", pose_of(choice))
    return poses


def single_limit_poses(fig):
    """{label: pose}: each end of each axis of LIMITS alone, over the
    standing pose (the 'stand' clip), that bone's turns replaced by the one
    axis, both sides for a .LR key. The same poses the review tool's
    limits.overlaps-single tests (figures/tools/checks.py), so the two agree
    on what a joint limit means."""
    stand = rig.expand_pose(fig.CLIPS["stand"][0](0.0)) if "stand" in fig.CLIPS else {}
    poses = {}
    for key, ranges in getattr(fig, "LIMITS", {}).items():
        for ax, rng in ranges.items():
            for v in rng:
                p = {k: list(t) for k, t in stand.items()}
                if ".LR" in key:
                    p[key.replace(".LR", ".L")] = [(ax, v)]
                    p[key.replace(".LR", ".R")] = rig.mirror_turns([(ax, v)])
                else:
                    p[key] = [(ax, v)]
                poses[f"{key} {ax}{v:+g}"] = p
    return poses


def floor_report(fig, results, tol=0.001):
    """Per clip, the lowest point of the figure; clips other than those in
    FLOOR_FREE (a hover) must not sink below the floor by more than tol (m)."""
    free = set(getattr(fig, "FLOOR_FREE", ()))
    low = {}
    for r in results:
        lab = r["label"]
        if ": clip " not in lab:
            continue
        name = lab.split(": clip ")[1].rsplit(" f", 1)[0]
        low[name] = min(low.get(name, 9.0), r.get("floor", 0.0))
    errs = [f"clip {n} sinks {-v * 1000:.1f} mm below the floor" for n, v in low.items()
            if n not in free and v < -tol]
    return {n: round(v * 1000, 1) for n, v in low.items()}, errs


def walk_stride(fig, arm, dg):
    """The walk's stride and cycle measured on the baked clip, for the
    manifest (R2-05): the planted foot's speed (the lowest foot, over the
    frame steps where the same foot stays lowest) times the cycle. The
    framework moves the figure at stride / cycle, so the planted foot stays
    put. Returns dict(stride (m), cycle (s), steps counted) or None."""
    from . import pipeline
    if "walk" not in fig.CLIPS or "walk" not in bpy.data.actions:
        return None
    act = bpy.data.actions["walk"]
    a, b = anim.frame_range(act)
    loops = fig.CLIPS["walk"][2]
    frames = list(range(a, b if loops and b > a else b + 1))
    feet = [[o for o in pipeline.figure_objects() if o.get("rigid") == f"foot.{s}"] for s in ("L", "R")]
    if not all(feet):
        return None
    rows = []
    for f in frames:
        rig.apply_pose(arm, {})
        anim.play(arm, act, f)
        dg.update()
        row = []
        for obs in feet:
            co = np.concatenate([deformed(o, dg)[0] for o in obs])
            row.append((float(co[:, 2].min()), float(co[:, 1].mean())))
        rows.append(row)
    rig.apply_pose(arm, {})
    pairs = list(zip(rows[:-1], rows[1:])) + ([(rows[-1], rows[0])] if loops else [])
    travel, n = 0.0, 0
    for r0, r1 in pairs:
        p0 = min((0, 1), key=lambda k: r0[k][0])
        p1 = min((0, 1), key=lambda k: r1[k][0])
        if p0 == p1:
            travel += abs(r1[p1][1] - r0[p1][1])
            n += 1
    if not n:
        return None
    fps = bpy.context.scene.render.fps / bpy.context.scene.render.fps_base
    return dict(stride=round(travel / n * len(pairs), 4), cycle=round(len(pairs) / fps, 4), steps_counted=n,
                steps=len(pairs))


def walk_report(fig, arm, dg):
    """The walk's feet: the lowest point of each foot over the cycle, how
    high a swinging foot clears the floor, and the stride (R1-18)."""
    from . import pipeline
    if "walk" not in fig.CLIPS:
        return None
    act = bpy.data.actions["walk"]
    a, b = anim.frame_range(act)
    feet = {s: [o for o in pipeline.figure_objects() if o.get("rigid") == f"foot.{s}" and not o.hide_render]
            for s in ("L", "R")}
    lows = {"L": [], "R": []}
    for f in range(a, b + 1):
        rig.apply_pose(arm, {})
        anim.play(arm, act, f)
        dg.update()
        for s, obs in feet.items():
            if obs:
                lows[s].append(min(float(deformed(o, dg)[0][:, 2].min()) for o in obs))
    rig.apply_pose(arm, {})
    w = getattr(fig, "WALK", None)
    rep = dict(lowest_mm={s: round(min(v) * 1000, 1) for s, v in lows.items() if v},
               swing_clearance_mm={s: round(max(v) * 1000, 1) for s, v in lows.items() if v})
    if w is not None and hasattr(w, "manifest"):
        rep.update(w.manifest())
    m = walk_stride(fig, arm, dg)
    if m:  # what the manifest gets (the export writes it): measured on the clip
        rep["stride_measured"] = m["stride"]
    return rep


def run(fig, out, kinds=None, step=2):
    from . import pipeline
    t0 = time.time()
    arm = pipeline.armature(fig)
    dg = bpy.context.evaluated_depsgraph_get()
    report = dict(skeleton={}, weights=[], clipping=[])
    errs, warns = check_skeleton(arm)
    report["skeleton"] = dict(errors=errs, warnings=warns)
    report["weights"] = check_weights(pipeline.figure_objects(), arm)
    rules = fig.ALLOW
    clips = []
    kinds = kinds or [k["id"] for k in fig.KINDS]
    for kid in kinds:
        # every accessory is shown at once, so one pass covers them all
        pipeline.apply_option(fig, kid, "none")
        for ob in pipeline.figure_objects():
            if ob.get("group", "").startswith("acc-"):
                ob.hide_render = ob.hide_viewport = False
        objs = pipeline.visible_objects()
        arm.animation_data.action = None
        rig.apply_pose(arm, {})
        clip_check(objs, arm, rules, f"{kid}: rest", clips, dg)
        for name, pose in fig.STRESS.items():
            rig.apply_pose(arm, pose)
            clip_check(objs, arm, rules, f"{kid}: stress {name}", clips, dg)
        # each joint limit's ends alone, over the standing pose
        for name, pose in single_limit_poses(fig).items():
            rig.apply_pose(arm, pose)
            clip_check(objs, arm, rules, f"{kid}: limit {name}", clips, dg)
        for name, (fn, frames, loop) in fig.CLIPS.items():
            act = bpy.data.actions[name]
            a, b = anim.frame_range(act)
            for f in range(a, b + 1, step):
                rig.apply_pose(arm, {})
                anim.play(arm, act, f)
                clip_check(objs, arm, rules, f"{kid}: clip {name} f{f}", clips, dg)
        # the combined limits: every mix of LIMITS_COMBINED is clear
        comb = getattr(fig, "LIMITS_COMBINED", None)
        if comb:
            groups = getattr(fig, "COMBINED_GROUPS", COMBINED_GROUPS)
            for label, pose in combined_poses(comb, groups).items():
                rig.apply_pose(arm, pose)
                clip_check(objs, arm, rules, f"{kid}: combined {label}", clips, dg)
    rig.apply_pose(arm, {})
    floors, floor_errs = floor_report(fig, clips)
    report["floor_mm"] = floors
    report["floor"] = floor_errs
    pipeline.apply_option(fig, fig.KINDS[0]["id"], "none")
    report["walk"] = walk_report(fig, arm, dg)
    report["combined_checked"] = sum(1 for c in clips if ": combined " in c["label"])
    if not getattr(fig, "LIMITS_COMBINED", None):
        warns.append("no LIMITS_COMBINED: the limits are checked one axis at a time only")
    report["clipping"] = [c for c in clips if c["hits"]]
    report["checked_poses"] = len(clips)
    ok = not errs and not report["weights"] and not report["clipping"] and not floor_errs
    report["ok"] = ok
    report["seconds"] = round(time.time() - t0, 1)
    with open(os.path.join(out, "validation.json"), "w") as f:
        json.dump(report, f, indent=1)
    lines = [f"validation: {'PASSED' if ok else 'FAILED'} ({len(clips)} poses checked in {report['seconds']} s)"]
    lines += ["skeleton error: " + e for e in errs] + ["skeleton warning: " + w for w in warns]
    lines += ["weights: " + e for e in report["weights"]]
    lines += ["floor: " + e for e in floor_errs]
    if report["walk"]:
        lines.append(f"walk: {report['walk']}")
    lines.append(f"combined limits: {report['combined_checked']} poses checked")
    summary = {}
    for c in report["clipping"]:
        for h in c["hits"]:
            key = (h["a"], h["b"])
            summary.setdefault(key, []).append((c["label"], h["count"], h["at"]))
    for (a, b), hits in sorted(summary.items()):
        lines.append(f"clipping: {a} x {b}: {len(hits)} poses, e.g. " +
                     "; ".join(f"{l} ({n} tris at {at})" for l, n, at in hits[:4]))
    with open(os.path.join(out, "validation.txt"), "w") as f:
        f.write("\n".join(lines) + "\n")
    for line in lines[:80]:
        print("[validate]", line, flush=True)
    return ok, report
