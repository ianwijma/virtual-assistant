"""Small fixes to an exported GLB (a .vrm or .glb) that Blender's exporters
cannot make themselves. Standard library only: no bpy.

- copy_part_tracks: copy a plain glTF export's animations into the .vrm,
  keeping only the channels of the extra bones (the VRM Add-on's own option
  writes every bone, humanoid ones too, and starts each clip one frame late).
- strip_unused_texcoords: drop TEXCOORD_n from primitives whose material
  uses no texture on that set.
- reroot_skinned_meshes: put skinned mesh nodes at the scene's root (glTF
  ignores their transform anyway; the validator warns otherwise).
- repack: drop accessors and buffer views nothing uses, and compact BIN.
- find_paths: absolute paths or a user's home folder anywhere in the JSON.
"""

import json
import os
import re
import struct

COMP = {5120: "b", 5121: "B", 5122: "h", 5123: "H", 5125: "I", 5126: "f"}
NCOMP = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT2": 4, "MAT3": 9, "MAT4": 16}
FLOAT = 5126


def load(path):
    with open(path, "rb") as f:
        b = f.read()
    magic, ver, length = struct.unpack_from("<4sII", b, 0)
    if magic != b"glTF" or ver != 2:
        raise ValueError(f"{path}: not a glTF 2.0 binary")
    off, js, binc = 12, None, bytearray()
    while off < length:
        clen, ctype = struct.unpack_from("<I4s", b, off)
        data = b[off + 8:off + 8 + clen]
        if ctype == b"JSON":
            js = json.loads(data)
        elif ctype == b"BIN\x00":
            binc = bytearray(data)
        off += 8 + clen
    return js, binc


def save(path, js, binc):
    if js.get("buffers"):
        js["buffers"][0]["byteLength"] = len(binc)
    jb = json.dumps(js, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    jb += b" " * (-len(jb) % 4)
    bb = bytes(binc) + b"\x00" * (-len(binc) % 4)
    total = 12 + 8 + len(jb) + (8 + len(bb) if bb else 0)
    with open(path, "wb") as f:
        f.write(struct.pack("<4sII", b"glTF", 2, total))
        f.write(struct.pack("<I4s", len(jb), b"JSON") + jb)
        if bb:
            f.write(struct.pack("<I4s", len(bb), b"BIN\x00") + bb)


def read_accessor(js, binc, i):
    """Values of a (non-sparse, or sparse) accessor as a list of tuples."""
    a = js["accessors"][i]
    n, fmt = NCOMP[a["type"]], COMP[a["componentType"]]
    out = [(0,) * n] * a["count"]
    if "bufferView" in a:
        bv = js["bufferViews"][a["bufferView"]]
        size = struct.calcsize("<" + fmt * n)
        stride = bv.get("byteStride", size)
        base = bv.get("byteOffset", 0) + a.get("byteOffset", 0)
        out = [struct.unpack_from("<" + fmt * n, binc, base + k * stride) for k in range(a["count"])]
    sp = a.get("sparse")
    if sp:
        ibv = js["bufferViews"][sp["indices"]["bufferView"]]
        ifmt = COMP[sp["indices"]["componentType"]]
        ib = ibv.get("byteOffset", 0) + sp["indices"].get("byteOffset", 0)
        vbv = js["bufferViews"][sp["values"]["bufferView"]]
        vb = vbv.get("byteOffset", 0) + sp["values"].get("byteOffset", 0)
        vs = struct.calcsize("<" + fmt * n)
        for k in range(sp["count"]):
            idx = struct.unpack_from("<" + ifmt, binc, ib + k * struct.calcsize(ifmt))[0]
            out[idx] = struct.unpack_from("<" + fmt * n, binc, vb + k * vs)
    return out


def _append(js, binc, data, align=4):
    binc.extend(b"\x00" * (-len(binc) % align))
    off = len(binc)
    binc.extend(data)
    js.setdefault("bufferViews", []).append({"buffer": 0, "byteOffset": off, "byteLength": len(data)})
    return len(js["bufferViews"]) - 1


def _add_float_accessor(js, binc, values, typ, minmax=False):
    n = NCOMP[typ]
    flat = [x for v in values for x in v]
    bv = _append(js, binc, struct.pack("<" + "f" * len(flat), *flat))
    acc = {"bufferView": bv, "componentType": FLOAT, "count": len(values), "type": typ}
    if minmax:
        acc["min"] = [min(v[k] for v in values) for k in range(n)]
        acc["max"] = [max(v[k] for v in values) for k in range(n)]
    js.setdefault("accessors", []).append(acc)
    return len(js["accessors"]) - 1


REST = {"translation": (0.0, 0.0, 0.0), "rotation": (0.0, 0.0, 0.0, 1.0), "scale": (1.0, 1.0, 1.0)}


def _close(a, b, tol):
    return all(abs(x - y) <= tol for x, y in zip(a, b))


def copy_part_tracks(dst, src, keep, lengths=None, tol=1e-4):
    """Copy src's animations into dst (both (json, bin) pairs from load()),
    with only the channels of nodes for which keep(name) is true. Nodes are
    matched by name, and their rest transforms must agree. Translation and
    scale channels that never leave the node's rest value are dropped; the
    rotation of every kept node stays, so a clip sets each part it moves.
    lengths {animation: seconds} cuts keys past a clip's end (Blender writes
    a one-frame pose as two keys, 1/30 s apart). Returns {animation: [node names]}."""
    djs, dbin = dst
    sjs, sbin = src
    dnodes = {n.get("name"): i for i, n in enumerate(djs.get("nodes", []))}
    snodes = sjs.get("nodes", [])
    for name, i in dnodes.items():
        if not keep(name):
            continue
        sn = next((n for n in snodes if n.get("name") == name), None)
        if sn is None:
            continue
        dn = djs["nodes"][i]
        for p in ("translation", "rotation", "scale"):
            if not _close(sn.get(p, REST[p]), dn.get(p, REST[p]), tol):
                raise ValueError(f"{name}: rest {p} differs between the files: {sn.get(p)} / {dn.get(p)}")
    djs["animations"] = [a for a in djs.get("animations", []) if a.get("name") not in
                         {s.get("name") for s in sjs.get("animations", [])}]
    report = {}
    for anim in sjs.get("animations", []):
        times = {}
        channels, samplers, names = [], [], []
        for ch in anim["channels"]:
            t = ch["target"]
            if "node" not in t:
                continue
            name = snodes[t["node"]].get("name")
            if not keep(name) or name not in dnodes:
                continue
            path = t["path"]
            s = anim["samplers"][ch["sampler"]]
            vals = read_accessor(sjs, sbin, s["output"])
            tin = tuple(x[0] for x in read_accessor(sjs, sbin, s["input"]))
            end = (lengths or {}).get(anim.get("name"))
            if end is not None:
                n = max(1, sum(1 for x in tin if x <= end + 1e-4))
                tin, vals = tin[:n], vals[:n]
            dn = djs["nodes"][dnodes[name]]
            if path in ("translation", "scale") and all(_close(v, dn.get(path, REST[path]), tol) for v in vals):
                continue
            if tin not in times:
                times[tin] = _add_float_accessor(djs, dbin, [(x,) for x in tin], "SCALAR", minmax=True)
            typ = sjs["accessors"][s["output"]]["type"]
            out = _add_float_accessor(djs, dbin, [tuple(float(x) for x in v) for v in vals], typ)
            samplers.append({"input": times[tin], "output": out, "interpolation": s.get("interpolation", "LINEAR")})
            channels.append({"sampler": len(samplers) - 1, "target": {"node": dnodes[name], "path": path}})
            if name not in names:
                names.append(name)
        if channels:
            djs.setdefault("animations", []).append({"name": anim.get("name"), "channels": channels,
                                                     "samplers": samplers})
            report[anim.get("name")] = names
    if not djs.get("animations"):
        djs.pop("animations", None)
    return report


def add_look_at_track(js, binc, times, quats, offset):
    """Give a VRM Animation file its gaze, as VRMC_vrm_animation 1.0 defines
    it: a node whose local rotation (from +Z) is the gaze direction, and the
    gaze origin as an offset from the head bone. (The VRM Add-on 4.10.5
    writes a moving target's translation instead, which three-vrm rejects.)"""
    js["nodes"].append({"name": "lookAt"})
    node = len(js["nodes"]) - 1
    js["scenes"][js.get("scene", 0)]["nodes"].append(node)
    tin = _add_float_accessor(js, binc, [(t,) for t in times], "SCALAR", minmax=True)
    out = _add_float_accessor(js, binc, [tuple(q) for q in quats], "VEC4")
    if not js.get("animations"):
        js["animations"] = [{"channels": [], "samplers": []}]
    a = js["animations"][0]
    a["samplers"].append({"input": tin, "output": out, "interpolation": "LINEAR"})
    a["channels"].append({"sampler": len(a["samplers"]) - 1, "target": {"node": node, "path": "rotation"}})
    js["extensions"]["VRMC_vrm_animation"]["lookAt"] = {"node": node, "offsetFromHeadBone": list(offset)}


def _texcoords_used(material):
    used = set()

    def walk(o, key=""):
        if isinstance(o, dict):
            if key.endswith("Texture") and "index" in o:
                tt = o.get("extensions", {}).get("KHR_texture_transform", {})
                used.add(tt.get("texCoord", o.get("texCoord", 0)))
            for k, v in o.items():
                walk(v, k)
        elif isinstance(o, list):
            for v in o:
                walk(v, key)
    walk(material)
    return used


def strip_unused_texcoords(js):
    """Remove TEXCOORD_n from primitives whose material uses no texture on
    set n. Returns the number removed."""
    mats = js.get("materials", [])
    removed = 0
    for m in js.get("meshes", []):
        for p in m["primitives"]:
            used = _texcoords_used(mats[p["material"]]) if "material" in p else set()
            for k in [k for k in p["attributes"] if k.startswith("TEXCOORD_")]:
                if int(k.split("_")[1]) not in used:
                    del p["attributes"][k]
                    removed += 1
    return removed


def reroot_skinned_meshes(js):
    """Move nodes with a skinned mesh to the root of their scene."""
    nodes = js.get("nodes", [])
    parent = {c: i for i, n in enumerate(nodes) for c in n.get("children", [])}
    moved = []
    for i, n in enumerate(nodes):
        if "skin" in n and "mesh" in n and i in parent and not n.get("children"):
            p = parent[i]
            root = p
            while root in parent:
                root = parent[root]
            nodes[p]["children"].remove(i)
            if not nodes[p]["children"]:
                del nodes[p]["children"]
            for s in js.get("scenes", []):
                if root in s.get("nodes", []):
                    s["nodes"].append(i)
            for k in ("translation", "rotation", "scale", "matrix"):
                n.pop(k, None)
            moved.append(n.get("name"))
    return moved


def repack(js, binc):
    """Drop unused accessors and buffer views, and rewrite BIN compactly.
    Returns the new BIN."""
    acc_used = set()
    for m in js.get("meshes", []):
        for p in m["primitives"]:
            acc_used.update(p["attributes"].values())
            if "indices" in p:
                acc_used.add(p["indices"])
            for t in p.get("targets", []):
                acc_used.update(t.values())
    for s in js.get("skins", []):
        if "inverseBindMatrices" in s:
            acc_used.add(s["inverseBindMatrices"])
    for a in js.get("animations", []):
        for s in a["samplers"]:
            acc_used.update((s["input"], s["output"]))
    accs = js.get("accessors", [])
    amap = {old: new for new, old in enumerate(sorted(acc_used))}
    bv_used = set()
    for i in amap:
        a = accs[i]
        if "bufferView" in a:
            bv_used.add(a["bufferView"])
        if "sparse" in a:
            bv_used.update((a["sparse"]["indices"]["bufferView"], a["sparse"]["values"]["bufferView"]))
    for im in js.get("images", []):
        if "bufferView" in im:
            bv_used.add(im["bufferView"])
    bvs = js.get("bufferViews", [])
    vmap = {}
    out = bytearray()
    new_bvs = []
    for old in sorted(bv_used):
        bv = dict(bvs[old])
        data = binc[bv.get("byteOffset", 0):bv.get("byteOffset", 0) + bv["byteLength"]]
        out.extend(b"\x00" * (-len(out) % 4))
        bv["byteOffset"] = len(out)
        out.extend(data)
        vmap[old] = len(new_bvs)
        new_bvs.append(bv)
    new_accs = []
    for old in sorted(acc_used):
        a = dict(accs[old])
        if "bufferView" in a:
            a["bufferView"] = vmap[a["bufferView"]]
        if "sparse" in a:
            sp = json.loads(json.dumps(a["sparse"]))
            sp["indices"]["bufferView"] = vmap[sp["indices"]["bufferView"]]
            sp["values"]["bufferView"] = vmap[sp["values"]["bufferView"]]
            a["sparse"] = sp
        new_accs.append(a)
    for m in js.get("meshes", []):
        for p in m["primitives"]:
            p["attributes"] = {k: amap[v] for k, v in p["attributes"].items()}
            if "indices" in p:
                p["indices"] = amap[p["indices"]]
            if "targets" in p:
                p["targets"] = [{k: amap[v] for k, v in t.items()} for t in p["targets"]]
    for s in js.get("skins", []):
        if "inverseBindMatrices" in s:
            s["inverseBindMatrices"] = amap[s["inverseBindMatrices"]]
    for a in js.get("animations", []):
        for s in a["samplers"]:
            s["input"], s["output"] = amap[s["input"]], amap[s["output"]]
    for im in js.get("images", []):
        if "bufferView" in im:
            im["bufferView"] = vmap[im["bufferView"]]
    js["accessors"] = new_accs
    js["bufferViews"] = new_bvs
    return out


def find_paths(js):
    """Strings in the JSON that look like an absolute path or name the
    user's home folder."""
    home = os.path.expanduser("~")
    pat = re.compile(r"^(/|[A-Za-z]:[\\/])|/home/|/Users/|\\Users\\")
    hits = []

    def walk(o, where):
        if isinstance(o, dict):
            for k, v in o.items():
                walk(v, f"{where}/{k}")
        elif isinstance(o, list):
            for i, v in enumerate(o):
                walk(v, f"{where}/{i}")
        elif isinstance(o, str) and (pat.search(o) or (home and home in o)):
            hits.append((where, o))
    walk(js, "")
    return hits


def canonical_rotations(js, binc):
    """Flip each rotation key of every animation so its dot product with the
    key before is not negative (q and -q are the same turn). A reader that
    blends quaternions component by component then never spins a bone the
    long way round between two keys (R1-22). Returns the keys flipped."""
    flipped = 0
    done = set()
    for a in js.get("animations", []):
        for ch in a["channels"]:
            if ch["target"].get("path") != "rotation":
                continue
            acc_i = a["samplers"][ch["sampler"]]["output"]
            if acc_i in done:
                continue
            done.add(acc_i)
            acc = js["accessors"][acc_i]
            if "bufferView" not in acc or acc.get("sparse") or acc["componentType"] != FLOAT:
                continue
            bv = js["bufferViews"][acc["bufferView"]]
            stride = bv.get("byteStride", 16)
            base = bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
            prev = None
            vals = []
            for k in range(acc["count"]):
                off = base + k * stride
                q = struct.unpack_from("<4f", binc, off)
                if prev is not None and sum(x * y for x, y in zip(q, prev)) < 0:
                    q = tuple(-x for x in q)
                    struct.pack_into("<4f", binc, off, *q)
                    flipped += 1
                prev = q
                vals.append(q)
            # bounds, where the writer gave them, must match the new values
            if vals and ("min" in acc or "max" in acc):
                acc["min"] = [min(v[i] for v in vals) for i in range(4)]
                acc["max"] = [max(v[i] for v in vals) for i in range(4)]
    return flipped


def exact_scales(js, tol=1e-5):
    """Drop node scales that are 1 but for rounding (1 +- 3e-7 from the
    exporter's matrix decomposition), so readers see an exact identity
    (R1-33). Returns the node names changed."""
    out = []
    for n in js.get("nodes", []):
        s = n.get("scale")
        if s is not None and all(abs(x - 1.0) <= tol for x in s):
            del n["scale"]
            out.append(n.get("name"))
    return out
