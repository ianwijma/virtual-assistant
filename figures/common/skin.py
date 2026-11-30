"""Skin weights, computed from the geometry instead of painted.

- `rigid(ob, bone)`: every vertex 100 % to one bone (wings, eyes, hands).
- `chain(ob, points, bones, ...)`: a limb or a stack of bones along a
  polyline (kit space). Each vertex is projected onto the polyline; between
  joints it follows one bone, and within `blend` of a joint it fades from
  one bone to the next with a smoothstep, so an elbow or a hip bends softly.
  Before the first point it can fade into a parent bone, so the root of a
  limb that sits inside the body moves partly with the body.

All weights are normalised and limited to four bones per vertex (glTF);
weights below CLEAN are dropped first.
"""

from mathutils import Vector

from .geom import K, kit, smoothstep

CLEAN = 0.02


def _groups(ob, names):
    for n in names:
        if n not in ob.vertex_groups:
            ob.vertex_groups.new(name=n)
    return {n: ob.vertex_groups[n] for n in names}


def bind(ob, arm_ob):
    """Parent to the armature with an armature modifier."""
    ob.parent = arm_ob
    ob.matrix_parent_inverse.identity()
    mod = ob.modifiers.new("armature", "ARMATURE")
    mod.object = arm_ob
    mod.use_vertex_groups = True
    ob["armature"] = arm_ob.name


def rigid(ob, bone):
    g = _groups(ob, [bone])[bone]
    g.add(list(range(len(ob.data.vertices))), 1.0, "REPLACE")
    ob["rigid"] = bone


def _project(p, P):
    """Arc-length position of point p on polyline P, before 0 or past the
    end extended along the end segments."""
    best = None
    acc = 0.0
    lengths = []
    for i in range(len(P) - 1):
        lengths.append((P[i + 1] - P[i]).length)
    total = 0.0
    for i in range(len(P) - 1):
        a, b = P[i], P[i + 1]
        ab = b - a
        L = lengths[i]
        t = (p - a).dot(ab) / (L * L)
        if i == 0:
            t_lo = -1e9
        else:
            t_lo = 0.0
        t_hi = 1e9 if i == len(P) - 2 else 1.0
        tc = max(t_lo, min(t_hi, t))
        q = a + ab * tc
        d = (p - q).length
        s = total + tc * L
        if best is None or d < best[0] - 1e-9:
            best = (d, s)
        total += L
    return best[1], lengths


def chain_weights(p, points, bones, blend=0.06, parent=None, parent_blend=0.06):
    """Weights {bone: w} for kit point p on a chain of len(bones)+1 points."""
    P = [Vector(x) for x in points]
    s, lengths = _project(Vector(p), P)
    joints = [0.0]
    for L in lengths:
        joints.append(joints[-1] + L)
    w = {}
    # which segment
    k = 0
    while k < len(bones) - 1 and s > joints[k + 1]:
        k += 1
    w[bones[k]] = 1.0
    # blend with the next bone near the joint at the end of segment k
    if k < len(bones) - 1:
        j = joints[k + 1]
        if s > j - blend:
            t = smoothstep((s - (j - blend)) / (2 * blend))
            w = {bones[k]: 1 - t, bones[k + 1]: t}
    # blend with the previous bone near the joint at its start
    if k > 0:
        j = joints[k]
        if s < j + blend:
            t = smoothstep((s - (j - blend)) / (2 * blend))
            w = {bones[k - 1]: 1 - t, bones[k]: t}
    if parent and s < parent_blend:
        t = smoothstep((s + parent_blend) / (2 * parent_blend))
        w = {b: v * t for b, v in w.items()}
        w[parent] = w.get(parent, 0.0) + (1 - t)
    return w


def chain(ob, points, bones, blend=0.06, parent=None, parent_blend=0.06, key=None):
    """Weights along a chain from each vertex's position, or from its
    position in shape key `key` (a part kept hidden in the body that a key
    brings out, such as the bee's ruff, is weighted where it shows)."""
    names = list(bones) + ([parent] if parent else [])
    G = _groups(ob, names)
    kb = ob.data.shape_keys.key_blocks.get(key) if key and ob.data.shape_keys else None
    for v in ob.data.vertices:
        p = kit(ob.matrix_world @ (kb.data[v.index].co if kb else v.co))
        for b, wt in chain_weights(p, points, bones, blend, parent, parent_blend).items():
            if wt > 1e-4:
                G[b].add([v.index], wt, "REPLACE")


def by_function(ob, fn):
    """fn(kit point) -> {bone: weight}."""
    names = set()
    W = []
    for v in ob.data.vertices:
        w = fn(kit(ob.matrix_world @ v.co))
        W.append(w)
        names |= set(w)
    G = _groups(ob, sorted(names))
    for v, w in zip(ob.data.vertices, W):
        for b, wt in w.items():
            if wt > 1e-4:
                G[b].add([v.index], wt, "REPLACE")


def normalise(ob, limit=4, clean=CLEAN):
    """Keep the `limit` largest weights per vertex, drop weights below
    `clean` (stray influences a reader would still skin with), and make the
    rest sum to 1."""
    names = {g.index: g.name for g in ob.vertex_groups}
    for v in ob.data.vertices:
        gs = sorted(((g.weight, g.group) for g in v.groups if g.weight > 0), reverse=True)
        keep = [x for x in gs[:limit] if x[0] >= clean] or gs[:1]
        drop = [x for x in gs if x not in keep]
        total = sum(w for w, _ in keep)
        for _, gi in drop:
            ob.vertex_groups[names[gi]].remove([v.index])
        for _, gi in [(w, g.group) for g in v.groups for w in [g.weight] if g.weight <= 0]:
            ob.vertex_groups[names[gi]].remove([v.index])
        if total > 0:
            for w, gi in keep:
                ob.vertex_groups[names[gi]].add([v.index], w / total, "REPLACE")
