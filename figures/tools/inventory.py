"""Inventory of one figure's exported files: everything a reviewer would
otherwise dig out of the .vrm and .vrma by hand.

    python3 figures/tools/inventory.py <figure-out-dir> [--toml figures/<id>/figure.toml] [--out DIR]

Reads <id>.vrm and clips/*.vrma (standard library and numpy only, no
Blender) and writes inventory.json and inventory.md into --out (default:
the figure's out dir). figure.toml is cross-checked against the files when
given or found at figures/<id>/figure.toml.
"""

import argparse
import glob
import json
import os
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np  # noqa: E402

import gltf  # noqa: E402
import manifest  # noqa: E402

REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
MOVING_DEG = 0.5  # a rotation track that turns less than this counts as held, not moving


# ---------------------------------------------------------------------- model


def model(path):
    g = gltf.Glb(path)
    js = g.json
    nodes = g.nodes
    vrm = g.ext("VRMC_vrm") or {}
    sb = g.ext("VRMC_springBone") or {}
    hb = {v["node"]: k for k, v in vrm.get("humanoid", {}).get("humanBones", {}).items()}
    name = lambda i: nodes[i].get("name", f"node{i}")  # noqa: E731

    # spring joints and end nodes
    spring_of, end_nodes = {}, set()
    for s in sb.get("springs", []):
        js_ = [j["node"] for j in s.get("joints", [])]
        for k, j in enumerate(js_):
            spring_of[j] = (s.get("name"), k)
        if js_ and not nodes[js_[-1]].get("mesh") and not nodes[js_[-1]].get("children"):
            end_nodes.add(js_[-1])

    # weights per joint, over every skinned primitive
    weighted = {}
    meshes, morph = [], {}
    mesh_nodes = {n["mesh"]: i for i, n in enumerate(nodes) if "mesh" in n}
    joints_all = set()
    for s in js.get("skins", []):
        joints_all |= set(s["joints"])
    for mi, m in enumerate(js.get("meshes", [])):
        ni = mesh_nodes.get(mi)
        skin = nodes[ni].get("skin") if ni is not None else None
        skin_joints = js["skins"][skin]["joints"] if skin is not None else []
        tnames = (m.get("extras") or {}).get("targetNames") or []
        prims = []
        for p in m["primitives"]:
            pos = g.accessor(p["attributes"]["POSITION"]).astype(np.float64)
            tris = (js["accessors"][p["indices"]]["count"] // 3) if "indices" in p else len(pos) // 3
            mat = js["materials"][p["material"]].get("name") if "material" in p else None
            pr = dict(material=mat, triangles=int(tris), vertices=int(len(pos)), targets=len(p.get("targets", [])),
                      uv_sets=sorted(k for k in p["attributes"] if k.startswith("TEXCOORD")),
                      attributes=sorted(p["attributes"]))
            if "JOINTS_0" in p["attributes"] and skin_joints:
                J = g.accessor(p["attributes"]["JOINTS_0"]).astype(int)
                W = g.accessor(p["attributes"]["WEIGHTS_0"]).astype(np.float64)
                infl = (W > 0).sum(1)
                pr["influences"] = {int(k): int(v) for k, v in zip(*np.unique(infl, return_counts=True))}
                pr["weights_below_0.01"] = int(((W > 0) & (W < 0.01)).sum())
                for k in range(J.shape[1]):
                    for jj in np.unique(J[W[:, k] > 0, k]):
                        n = int(((J[:, k] == jj) & (W[:, k] > 0)).sum())
                        node = skin_joints[jj]
                        weighted[node] = weighted.get(node, 0) + n
            for ti, t in enumerate(p.get("targets", [])):
                if "POSITION" not in t:
                    continue
                d = np.linalg.norm(g.accessor(t["POSITION"]).astype(np.float64), axis=1)
                tn = tnames[ti] if ti < len(tnames) else f"target{ti}"
                rec = morph.setdefault(m.get("name"), {}).setdefault(tn, {"max_mm": 0.0, "moved_vertices": 0, "by_material": {}})
                rec["max_mm"] = round(max(rec["max_mm"], float(d.max()) * 1000 if len(d) else 0.0), 2)
                moved = int((d > 1e-6).sum())
                rec["moved_vertices"] += moved
                if moved:
                    rec["by_material"][mat] = round(float(d.max()) * 1000, 2)
            prims.append(pr)
        meshes.append(dict(name=m.get("name"), node=name(ni) if ni is not None else None, skinned=skin is not None,
                           targets=tnames, primitives=prims,
                           triangles=sum(p["triangles"] for p in prims)))

    bones = []
    for i in sorted(joints_all | set(hb) | set(spring_of)):
        w = g.world(i)
        bones.append(dict(name=name(i), parent=name(g.parent[i]) if i in g.parent else None,
                          humanoid=hb.get(i), weighted_vertices=int(weighted.get(i, 0)),
                          spring=spring_of.get(i, (None,))[0], end_node=i in end_nodes,
                          rest=gltf.round_list(gltf.gltf_to_blender(w[:3, 3]), 4)))

    # materials and textures
    mats = []
    tex_users = {}
    for m in js.get("materials", []):
        pbr = m.get("pbrMetallicRoughness", {})
        tex = pbr.get("baseColorTexture")
        if tex:
            tex_users.setdefault(tex["index"], []).append((m.get("name"), tex.get("texCoord", 0)))
        mats.append(dict(name=m.get("name"), alpha=m.get("alphaMode", "OPAQUE"), cutoff=m.get("alphaCutoff"),
                         double_sided=m.get("doubleSided", False),
                         base=gltf.round_list(pbr.get("baseColorFactor", [1, 1, 1, 1]), 3),
                         roughness=round(pbr.get("roughnessFactor", 1.0), 3), metallic=round(pbr.get("metallicFactor", 1.0), 3),
                         texture=tex["index"] if tex else None, extensions=sorted(m.get("extensions", {}))))
    textures = []
    for ti, t in enumerate(js.get("textures", [])):
        src = t.get("source")
        data = g.image_bytes(src) if src is not None else None
        im = js["images"][src] if src is not None else {}
        size = gltf.png_size(data)
        users = tex_users.get(ti, [])
        # UV coverage: every primitive drawn with a material that uses this texture
        tris = []
        for m in js.get("meshes", []):
            for p in m["primitives"]:
                if "material" not in p:
                    continue
                mname = js["materials"][p["material"]].get("name")
                for un, tc in users:
                    key = f"TEXCOORD_{tc}"
                    if un == mname and key in p["attributes"]:
                        uv = g.accessor(p["attributes"][key]).astype(np.float64)
                        idx = g.accessor(p["indices"]).reshape(-1, 3) if "indices" in p else np.arange(len(uv)).reshape(-1, 3)
                        tris.append(np.clip(uv[idx], 0.0, 1.0))
        cov = gltf.uv_coverage(np.concatenate(tris)) if tris else None
        textures.append(dict(index=ti, image=im.get("name"), mime=im.get("mimeType"), size=list(size) if size else None,
                             bytes=len(data) if data else None, materials=[u for u, _ in users],
                             uv_area_used=round(cov, 3) if cov is not None else None))

    # expressions
    def binds(e):
        out = []
        for b in e.get("morphTargetBinds", []):
            mi = nodes[b["node"]].get("mesh")
            tn = ((js["meshes"][mi].get("extras") or {}).get("targetNames") or []) if mi is not None else []
            out.append(dict(mesh=name(b["node"]), target=tn[b["index"]] if b["index"] < len(tn) else b["index"], weight=b.get("weight", 1.0)))
        return out
    exprs = {}
    for grp in ("preset", "custom"):
        for k, e in vrm.get("expressions", {}).get(grp, {}).items():
            exprs[k] = dict(group=grp, binds=binds(e), material_binds=len(e.get("materialColorBinds", [])),
                            texture_binds=len(e.get("textureTransformBinds", [])), binary=e.get("isBinary", False),
                            override_blink=e.get("overrideBlink", "none"), override_mouth=e.get("overrideMouth", "none"),
                            override_look_at=e.get("overrideLookAt", "none"))

    springs = []
    for s in sb.get("springs", []):
        j = s.get("joints", [])
        springs.append(dict(name=s.get("name"), joints=[name(x["node"]) for x in j],
                            center=name(s["center"]) if "center" in s else None,
                            collider_groups=[sb["colliderGroups"][c].get("name") for c in s.get("colliderGroups", [])],
                            stiffness=sorted({round(x.get("stiffness", 1.0), 3) for x in j}),
                            drag=sorted({round(x.get("dragForce", 0.5), 3) for x in j}),
                            gravity=sorted({round(x.get("gravityPower", 0.0), 3) for x in j}),
                            hit_radius=sorted({round(x.get("hitRadius", 0.0), 4) for x in j})))
    colliders = []
    for c in sb.get("colliders", []):
        kind, shape = next(iter(c.get("shape", {}).items()), (None, {}))
        colliders.append(dict(node=name(c["node"]), humanoid=hb.get(c["node"]), shape=kind, radius=round(shape.get("radius", 0), 4),
                              offset=gltf.round_list(shape.get("offset", [0, 0, 0]), 4)))

    part_tracks = [track_summary(g, a, lambda i: name(i)) for a in js.get("animations", [])]
    la = vrm.get("lookAt", {})
    return dict(
        file=os.path.basename(path), bytes=os.path.getsize(path), extensions=js.get("extensionsUsed", []),
        bones=bones, meshes=meshes, morph_targets=morph, expressions=exprs, materials=mats, textures=textures,
        springs=springs, colliders=colliders,
        collider_groups=[dict(name=cg.get("name"), colliders=[colliders[i]["node"] for i in cg.get("colliders", [])]) for cg in sb.get("colliderGroups", [])],
        look_at=dict(type=la.get("type"), offset=la.get("offsetFromHeadBone"),
                     ranges={k: v.get("inputMaxValue") for k, v in la.items() if k.startswith("rangeMap")}),
        meta=vrm.get("meta", {}), humanoid={v: name(k) for k, v in hb.items()},
        first_person=vrm.get("firstPerson", {}), part_tracks=part_tracks,
        nodes=len(nodes), cameras=len(js.get("cameras", [])), scenes=len(js.get("scenes", [])),
        node_scales_off_one=sum(1 for n in nodes if "scale" in n and max(abs(s - 1) for s in n["scale"]) > 0),
    ), g


# ---------------------------------------------------------------------- clips


def track_stats(g, smp, path):
    t = g.accessor(smp["input"]).ravel().astype(np.float64)
    v = g.accessor(smp["output"]).astype(np.float64)
    st = dict(keys=int(len(t)), t0=round(float(t[0]), 4), t1=round(float(t[-1]), 4), interp=smp.get("interpolation", "LINEAR"))
    if path == "rotation":
        q = v / np.maximum(np.linalg.norm(v, axis=1, keepdims=True), 1e-12)
        st["range_deg"] = round(float(gltf.quat_angle_deg(q, q[0]).max()), 2)
        st["loop_delta_deg"] = round(float(gltf.quat_angle_deg(q[0], q[-1])), 2)
        if len(q) > 1:
            steps = gltf.quat_angle_deg(q[1:], q[:-1])
            st["max_step_deg"] = round(float(steps.max()), 2)
            st["sign_flips"] = int(((q[1:] * q[:-1]).sum(1) < 0).sum())
        else:
            st["max_step_deg"], st["sign_flips"] = 0.0, 0
    else:
        st["range"] = round(float((v.max(0) - v.min(0)).max()), 4)
        st["loop_delta"] = round(float(np.abs(v[-1] - v[0]).max()), 4)
        st["max_step"] = round(float(np.abs(np.diff(v, axis=0)).max()), 4) if len(v) > 1 else 0.0
    return st


def track_summary(g, anim, label):
    tracks = []
    for c in anim.get("channels", []):
        smp = anim["samplers"][c["sampler"]]
        path = c["target"]["path"]
        st = track_stats(g, smp, path)
        st.update(target=label(c["target"]["node"]), path=path)
        tracks.append(st)
    return summarise(anim.get("name"), tracks)


def summarise(name, tracks):
    rot = [t for t in tracks if t["path"] == "rotation"]
    moving = [t for t in rot if t["range_deg"] > MOVING_DEG]
    worst = max(rot, key=lambda t: t["max_step_deg"], default=None)
    return dict(name=name, length=max((t["t1"] for t in tracks), default=0.0), channels=len(tracks),
                keys=max((t["keys"] for t in tracks), default=0),
                keyed=sorted({t["target"] for t in tracks}), moving=sorted({t["target"] for t in moving}),
                loop_delta_deg=max((t["loop_delta_deg"] for t in rot), default=0.0),
                loop_delta_other=max((t["loop_delta"] for t in tracks if t["path"] != "rotation"), default=0.0),
                max_step_deg=worst["max_step_deg"] if worst else 0.0, max_step_target=worst["target"] if worst else None,
                sign_flips=sum(t.get("sign_flips", 0) for t in rot), tracks=tracks)


def clip(path):
    g = gltf.Glb(path)
    ext = g.ext("VRMC_vrm_animation") or {}
    hb = {v["node"]: k for k, v in ext.get("humanoid", {}).get("humanBones", {}).items()}
    ex = {}
    for grp in ("preset", "custom"):
        for k, v in ext.get("expressions", {}).get(grp, {}).items():
            ex[v["node"]] = k
    look = ext.get("lookAt", {}).get("node")

    def label(i):
        if i in hb:
            return hb[i]
        if i in ex:
            return "expression:" + ex[i]
        if i == look:
            return "lookAt"
        return g.nodes[i].get("name", f"node{i}")
    anims = g.json.get("animations", [])
    if not anims:
        return dict(name=os.path.basename(path)[:-5], file=os.path.basename(path), length=0.0, channels=0, keys=0,
                    keyed=[], moving=[], expressions={}, look_at=False, hips_travel=0.0, tracks=[])
    s = track_summary(g, anims[0], label)
    s["name"] = os.path.basename(path)[:-5]
    s["file"] = "clips/" + os.path.basename(path)
    s["expressions"] = {}
    for t in s["tracks"]:
        if t["target"].startswith("expression:"):
            s["expressions"][t["target"][11:]] = "moving" if t["range"] > 1e-4 else "constant"
    s["look_at"] = any(t["target"] == "lookAt" for t in s["tracks"])
    s["hips_travel"] = max((t["range"] for t in s["tracks"] if t["path"] == "translation" and t["target"] == "hips"), default=0.0)
    s["humanoid_keyed"] = [k for k in s["keyed"] if not k.startswith("expression:") and k != "lookAt"]
    s["humanoid_moving"] = [k for k in s["moving"] if k != "lookAt"]
    return s


# ---------------------------------------------------------------------- manifest


def cross_check(toml, inv, out_dir):
    """Names in figure.toml against the files. Each row: what, name, ok, note."""
    rows = []
    add = lambda what, nm, ok, note="": rows.append(dict(what=what, name=nm, ok=bool(ok), note=note))  # noqa: E731
    node_names = {b["name"] for b in inv["bones"]} | {m["node"] for m in inv["meshes"] if m["node"]}
    bone_names = {b["name"] for b in inv["bones"]}
    meshes = {m["name"] for m in inv["meshes"]}
    mats = {m["name"] for m in inv["materials"]}
    exprs = set(inv["expressions"])
    clip_names = {c["name"] for c in inv["clips"]}
    drv = {d.get("name") for d in manifest.drivers(toml)}
    add("model", toml.get("model"), os.path.exists(os.path.join(out_dir, toml.get("model", "") or "-")))
    for st, f in toml.get("states", {}).items():
        add("state clip", f"{st} = {f}", os.path.exists(os.path.join(out_dir, f)))
    declared = set(manifest.clips(toml))
    for c in sorted(declared | clip_names):
        add("clip", c, c in declared and c in clip_names,
            "" if c in declared and c in clip_names else ("not in clips/" if c in declared else "file not declared in [clips]"))
    for c, spec in manifest.clips(toml).items():
        for p in (spec.get("parts") or {}):
            add("clip part driver", f"{c}: {p}", p in drv)
        pt = {t["name"]: t for t in inv["part_tracks"]}
        cl = {x["name"]: x for x in inv["clips"]}
        if c in pt and c in cl:
            add("part track length", c, abs(pt[c]["length"] - cl[c]["length"]) < 1e-3, f"{pt[c]['length']} s against {cl[c]['length']} s")
    for d in manifest.drivers(toml):
        for b in d.get("bones", []):
            add("driver bone", f"{d.get('name')}: {b}", b in node_names)
        ax = d.get("axis")
        if isinstance(ax, dict):
            for b in ax:
                add("driver axis bone", f"{d.get('name')}: {b}", b in node_names)
    for t in toml.get("tag", []):
        if t.get("expression"):
            add("tag expression", f"{t.get('name')}: {t['expression']}", t["expression"] in exprs)
        if t.get("clip"):
            cn = os.path.splitext(os.path.basename(t["clip"]))[0]
            add("tag clip", f"{t.get('name')}: {t['clip']}", cn in clip_names)
        for k in (t.get("set") or {}):
            add("tag driver", f"{t.get('name')}: {k}", k in drv)
    for o in toml.get("optional", []):
        add("optional mesh", o, o in meshes)
    for opt in manifest.options(toml):
        for ch in opt.get("choice", []):
            for s in ch.get("show", []):
                add("choice shows", f"{opt.get('name')}.{ch.get('name')}: {s}", s in meshes)
            for m in (ch.get("colours") or {}):
                add("choice colour", f"{opt.get('name')}.{ch.get('name')}: {m}", m in mats)
            for e in (ch.get("expressions") or {}):
                add("choice expression", f"{opt.get('name')}.{ch.get('name')}: {e}", e in exprs)
            for m, f in (ch.get("textures") or {}).items():
                add("choice texture", f"{opt.get('name')}.{ch.get('name')}: {m} = {f}", m in mats and os.path.exists(os.path.join(out_dir, f)),
                    "" if os.path.exists(os.path.join(out_dir, f)) else "file not in the out dir")
    for lim in manifest.limits(toml, bone_names | set(inv["humanoid"])):
        add("limit", f"{lim['key']} {lim['axis_text']}", "missing" not in lim, ", ".join(lim.get("missing", [])))
    return rows


def drawn(toml, inv):
    """Meshes drawn for the default choices, and the worst case over all choices."""
    tri = {m["name"]: m["triangles"] for m in inv["meshes"]}
    prims = {m["name"]: m["primitives"] for m in inv["meshes"]}
    optional = set((toml or {}).get("optional", []))
    for opt in manifest.options(toml):
        for ch in opt.get("choice", []):
            optional |= set(ch.get("show", []))
    base = [m for m in tri if m not in optional]
    default, worst = list(base), list(base)
    for opt in manifest.options(toml):
        chs = opt.get("choice", [])
        if not chs:
            continue
        d = next((c for c in chs if c.get("name") == opt.get("default")), chs[0])
        default += [s for s in d.get("show", []) if s in tri]
        w = max(chs, key=lambda c: sum(tri.get(s, 0) for s in c.get("show", [])))
        worst += [s for s in w.get("show", []) if s in tri]
    def summ(ms):
        ms = list(dict.fromkeys(ms))
        ps = [p for m in ms for p in prims[m]]
        return dict(meshes=ms, primitives=len(ps), triangles=sum(p["triangles"] for p in ps),
                    materials=sorted({p["material"] for p in ps if p["material"]}))
    return dict(default=summ(default), worst=summ(worst), base_meshes=base,
                note="worst: for each option the choice with the most triangles; accessories count as an option")


# ---------------------------------------------------------------------- main


def build(out_dir, toml_path=None):
    fig = os.path.basename(os.path.normpath(out_dir))
    vrm = os.path.join(out_dir, fig + ".vrm")
    if not os.path.exists(vrm):
        cands = glob.glob(os.path.join(out_dir, "*.vrm"))
        if not cands:
            raise SystemExit(f"no .vrm in {out_dir}")
        vrm = cands[0]
    inv, _g = model(vrm)
    inv["figure"] = fig
    inv["clips"] = [clip(p) for p in sorted(glob.glob(os.path.join(out_dir, "clips", "*.vrma")))]
    toml_path = toml_path or manifest.find(fig, REPO)
    toml = manifest.load(toml_path)
    inv["manifest"] = dict(path=toml_path, found=toml is not None)
    if toml:
        inv["manifest"]["clips"] = manifest.clips(toml)
        inv["manifest"]["limits"] = [dict(key=l["key"], kind=l["kind"], axis=l["axis_text"], range=l["range"],
                                          bones=sorted(l["bones"]), missing=l.get("missing")) for l in manifest.limits(toml, {b["name"] for b in inv["bones"]} | set(inv["humanoid"]))]
        inv["manifest"]["drivers"] = [dict(name=d.get("name"), kind=d.get("kind"), rate=d.get("rate"), amplitude=d.get("amplitude"),
                                           bones=d.get("bones", [])) for d in manifest.drivers(toml)]
        inv["manifest"]["cross_check"] = cross_check(toml, inv, out_dir)
    inv["drawn"] = drawn(toml, inv)
    skinned = [m for m in inv["meshes"] if m["skinned"]]
    imgs = [t for t in inv["textures"]]
    inv["totals"] = dict(
        triangles_in_file=sum(m["triangles"] for m in inv["meshes"]),
        primitives_in_file=sum(len(m["primitives"]) for m in inv["meshes"]),
        meshes=len(inv["meshes"]), skinned_meshes=len(skinned), materials=len(inv["materials"]),
        bones=sum(1 for b in inv["bones"] if not b["end_node"]), end_nodes=sum(1 for b in inv["bones"] if b["end_node"]),
        spring_joints=sum(len(s["joints"]) for s in inv["springs"]), textures=len(imgs),
        largest_texture=max((max(t["size"]) for t in imgs if t["size"]), default=0),
        morph_targets=max((len(m["targets"]) for m in inv["meshes"]), default=0), expressions=len(inv["expressions"]),
        clips=len(inv["clips"]))
    return inv


def fmt_list(xs, n=12):
    xs = list(xs)
    return ", ".join(map(str, xs[:n])) + (f" (+{len(xs) - n})" if len(xs) > n else "") if xs else "-"


def markdown(inv):
    L = []
    w = L.append
    t = inv["totals"]
    w(f"# Inventory: {inv['figure']}\n")
    w(f"`{inv['file']}`, {inv['bytes'] / 1e6:.2f} MB; extensions {fmt_list(inv['extensions'])}; manifest "
      f"{'`' + os.path.relpath(inv['manifest']['path'], REPO) + '`' if inv['manifest']['found'] else 'not found'}.\n")
    d = inv["drawn"]
    w("| Totals | |\n|---|---|")
    for k, v in t.items():
        w(f"| {k.replace('_', ' ')} | {v} |")
    w(f"| drawn by default | {d['default']['triangles']} triangles, {d['default']['primitives']} primitives, {len(d['default']['materials'])} materials ({fmt_list(d['default']['meshes'])}) |")
    w(f"| drawn, worst choice | {d['worst']['triangles']} triangles, {d['worst']['primitives']} primitives |\n")

    w("## Bones\n\nRest position in Blender metres (x left, y back, z up). Verts: vertices with weight > 0.\n")
    w("| Bone | Parent | Humanoid | Rest | Verts | Spring |\n|---|---|---|---|---|---|")
    for b in inv["bones"]:
        sp = (b["spring"] or "") + (" (end node)" if b["end_node"] else "")
        w(f"| {b['name']} | {b['parent'] or '-'} | {b['humanoid'] or '-'} | {', '.join(f'{x:.3f}' for x in b['rest'])} | {b['weighted_vertices']} | {sp or '-'} |")
    unweighted = [b["name"] for b in inv["bones"] if not b["weighted_vertices"] and not b["end_node"]]
    w(f"\nBones without weights (not end nodes): {fmt_list(unweighted)}.\n")

    w("## Meshes and primitives\n\n| Mesh | Material | Tris | Verts | Targets | UV | Influences | w<0.01 |\n|---|---|---|---|---|---|---|---|")
    for m in inv["meshes"]:
        for p in m["primitives"]:
            infl = ", ".join(f"{k}:{v}" for k, v in p.get("influences", {}).items()) or "-"
            w(f"| {m['name']} | {p['material']} | {p['triangles']} | {p['vertices']} | {p['targets']} | {fmt_list(p['uv_sets'])} | {infl} | {p.get('weights_below_0.01', 0)} |")
    w("")

    w("## Morph targets\n\nLargest displacement (mm) by material.\n\n| Mesh | Target | Max mm | Moves |\n|---|---|---|---|")
    for mesh, ts in inv["morph_targets"].items():
        for tn, r in ts.items():
            w(f"| {mesh} | {tn} | {r['max_mm']} | {'; '.join(f'{k} {v}' for k, v in r['by_material'].items()) or '-'} |")
    w("")

    w("## Expressions\n\n| Expression | Binds | Blink | Mouth | Look-at | Binary |\n|---|---|---|---|---|---|")
    for k, e in inv["expressions"].items():
        b = "; ".join(f"{x['mesh']}.{x['target']}" + (f" x{x['weight']:g}" if x["weight"] != 1 else "") for x in e["binds"]) or "none"
        if e["material_binds"] or e["texture_binds"]:
            b += f"; {e['material_binds']} material, {e['texture_binds']} texture binds"
        w(f"| {k}{' (custom)' if e['group'] == 'custom' else ''} | {b} | {e['override_blink']} | {e['override_mouth']} | {e['override_look_at']} | {e['binary']} |")
    w("")

    w("## Materials and textures\n\n| Material | Alpha | Two-sided | Base (linear) | Rough | Metal | Texture | Ext |\n|---|---|---|---|---|---|---|---|")
    for m in inv["materials"]:
        w(f"| {m['name']} | {m['alpha']}{' ' + str(m['cutoff']) if m['cutoff'] is not None else ''} | {m['double_sided']} | {', '.join(f'{x:.3f}' for x in m['base'])} | {m['roughness']} | {m['metallic']} | {m['texture'] if m['texture'] is not None else '-'} | {fmt_list(m['extensions'])} |")
    for tx in inv["textures"]:
        w(f"\nTexture {tx['index']} `{tx['image']}`: {tx['size']} {tx['mime']}, {tx['bytes']} bytes, used by {fmt_list(tx['materials'])}, "
          f"UV area used {tx['uv_area_used'] if tx['uv_area_used'] is not None else '-'}.")
    w("")

    w("## Springs and colliders\n\n| Spring | Joints | Centre | Stiffness | Drag | Gravity | Hit radius | Collider groups |\n|---|---|---|---|---|---|---|---|")
    for s in inv["springs"]:
        w(f"| {s['name']} | {fmt_list(s['joints'])} | {s['center']} | {fmt_list(s['stiffness'])} | {fmt_list(s['drag'])} | {fmt_list(s['gravity'])} | {fmt_list(s['hit_radius'])} | {fmt_list(s['collider_groups'])} |")
    w("\n| Collider | On | Shape | Radius | Offset |\n|---|---|---|---|---|")
    for c in inv["colliders"]:
        w(f"| {c['node']} | {c['humanoid'] or '-'} | {c['shape']} | {c['radius']} | {c['offset']} |")
    la = inv["look_at"]
    w(f"\n**Look-at:** {la['type']}, offset {la['offset']}, ranges {la['ranges']}.\n")
    m = inv["meta"]
    w(f"**Meta:** {m.get('name')} {m.get('version')}, authors {fmt_list(m.get('authors', []))}, {m.get('copyrightInformation')}, "
      f"commercial use {m.get('commercialUsage')}, credit {m.get('creditNotation')}, thumbnail {'yes' if 'thumbnailImage' in m else 'no'}. "
      f"Nodes {inv['nodes']}, cameras {inv['cameras']}, scenes {inv['scenes']}, node scales not exactly 1: {inv['node_scales_off_one']}.\n")

    w("## Clips\n\nMoving: rotation range above 0.5 degrees. Loop: largest rotation between first and last key. Step: largest rotation between neighbouring keys.\n")
    w("| Clip | Loops | Length s | Keys | Moving bones | Face | Hips m | Loop deg | Step deg | Sign flips | Part track |\n|---|---|---|---|---|---|---|---|---|---|---|")
    pt = {p["name"]: p for p in inv["part_tracks"]}
    decl = inv["manifest"].get("clips", {}) if inv["manifest"]["found"] else {}
    for c in inv["clips"]:
        face = ", ".join(f"{k}{'' if v == 'moving' else ' (const)'}" for k, v in c["expressions"].items())
        if c["look_at"]:
            face = (face + ", " if face else "") + "gaze"
        p = pt.get(c["name"])
        ptxt = f"{p['length']} s, {p['channels']} ch, moving {fmt_list(p['moving'], 6)}, loop {p['loop_delta_deg']}, step {p['max_step_deg']}" if p else "none"
        loops = decl.get(c["name"], {}).get("loops", "?")
        w(f"| {c['name']} | {loops} | {c['length']} | {c['keys']} | {fmt_list(c['humanoid_moving'], 6)} | {face or '-'} | {c['hips_travel']} | {c['loop_delta_deg']} | {c['max_step_deg']} ({c['max_step_target'] or '-'}) | {c['sign_flips']} | {ptxt} |")
    w("")
    if inv["manifest"]["found"]:
        rows = inv["manifest"]["cross_check"]
        bad = [r for r in rows if not r["ok"]]
        w(f"## figure.toml against the files\n\n{len(rows)} names checked, {len(bad)} not found.\n")
        for r in bad:
            w(f"- {r['what']}: {r['name']}{' (' + r['note'] + ')' if r['note'] else ''}")
        w("\n| Limit | Kind | Axis | Range | Bones |\n|---|---|---|---|---|")
        for l in inv["manifest"]["limits"]:
            w(f"| {l['key']} | {l['kind']} | {l['axis']} | {l['range']} | {fmt_list(l['bones'], 4)} |")
        w("\n| Driver | Kind | Rate | Amplitude | Bones |\n|---|---|---|---|---|")
        for d in inv["manifest"]["drivers"]:
            w(f"| {d['name']} | {d['kind']} | {d['rate']} | {d['amplitude']} | {fmt_list(d['bones'], 4)} |")
    return "\n".join(L) + "\n"


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("figure_out")
    ap.add_argument("--toml")
    ap.add_argument("--out")
    a = ap.parse_args()
    inv = build(a.figure_out, a.toml)
    out = a.out or a.figure_out
    os.makedirs(out, exist_ok=True)
    with open(os.path.join(out, "inventory.json"), "w") as f:
        json.dump(inv, f, indent=1, default=lambda o: o.tolist() if hasattr(o, "tolist") else str(o))
    with open(os.path.join(out, "inventory.md"), "w") as f:
        f.write(markdown(inv))
    print(os.path.join(out, "inventory.md"))


if __name__ == "__main__":
    main()
