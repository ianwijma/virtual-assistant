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
    for pa, pb, zone in rules:
        if (match(pa, a) and match(pb, b)) or (match(pa, b) and match(pb, a)):
            return True, zone
    return False, None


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
    points within r of centre (the joint)."""
    lo, hi = entry[2], entry[3]
    m = np.all((co >= lo) & (co <= hi), axis=1) & (np.linalg.norm(co - centre, axis=1) > r)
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
                bone, radius = zone
                bn = zone_bone(bone, a, b, arm)
                if bn is None:
                    raise RuntimeError(f"zone bone {bone} not found for {a} / {b}")
                centre = np.array(arm.matrix_world @ arm.pose.bones[bn].head)
                r = radius * geom.UNIT
                keep = []
                for ia, ib in pairs:
                    pa = ca[ta[ia]].mean(axis=0)
                    pb = cb[tb[ib]].mean(axis=0)
                    if np.linalg.norm(pa - centre) > r and np.linalg.norm(pb - centre) > r:
                        keep.append((ia, ib))
                pairs = keep
                if pairs and depth_tol > 0:
                    d = max(sink(ca, data[b], centre, r) if b in closed else 0.0,
                            sink(cb, data[a], centre, r) if a in closed else 0.0)
                    if d < depth_tol * geom.UNIT:
                        pairs = []
            if pairs:
                pairs = [(ia, ib) for ia, ib in pairs
                         if not hidden(ca[ta[ia]].mean(axis=0), cb[tb[ib]].mean(axis=0), a, b, data, closed)]
            if pairs:
                ia, ib = pairs[0]
                where = ca[ta[ia]].mean(axis=0)
                found.append(dict(a=a, b=b, count=len(pairs), at=[round(float(x), 3) for x in where]))
    results.append(dict(label=label, hits=found))
    return found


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
        for name, (fn, frames, loop) in fig.CLIPS.items():
            act = bpy.data.actions[name]
            a, b = anim.frame_range(act)
            for f in range(a, b + 1, step):
                rig.apply_pose(arm, {})
                anim.play(arm, act, f)
                clip_check(objs, arm, rules, f"{kid}: clip {name} f{f}", clips, dg)
    rig.apply_pose(arm, {})
    pipeline.apply_option(fig, fig.KINDS[0]["id"], "none")
    report["clipping"] = [c for c in clips if c["hits"]]
    report["checked_poses"] = len(clips)
    ok = not errs and not report["weights"] and not report["clipping"]
    report["ok"] = ok
    report["seconds"] = round(time.time() - t0, 1)
    with open(os.path.join(out, "validation.json"), "w") as f:
        json.dump(report, f, indent=1)
    lines = [f"validation: {'PASSED' if ok else 'FAILED'} ({len(clips)} poses checked in {report['seconds']} s)"]
    lines += ["skeleton error: " + e for e in errs] + ["skeleton warning: " + w for w in warns]
    lines += ["weights: " + e for e in report["weights"]]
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
