"""A figure's figure.toml, read without the build code.

The limit formats differ between figures (R1-34), so `limits()` reads all
of them into one list. Axes follow figures/README.md, "Axes in the
manifest": humanoid bones in VRM's normalised frame, extra bones in their
node's own axes; values are for the left side and the right twin uses the
vector with y and z negated.
"""

import os
import re
import tomllib

AXES = {"x": (1.0, 0.0, 0.0), "y": (0.0, 1.0, 0.0), "z": (0.0, 0.0, 1.0)}
SIDED = ("shoulder", "upperArm", "lowerArm", "hand", "upperLeg", "lowerLeg", "foot")
CENTRE = ("hips", "spine", "chest", "upperChest", "neck", "head")


def load(path):
    if not path or not os.path.exists(path):
        return None
    with open(path, "rb") as f:
        return tomllib.load(f)


def find(fig_id, repo):
    """figures/<id>/figure.toml, or None."""
    p = os.path.join(repo, "figures", fig_id, "figure.toml")
    return p if os.path.exists(p) else None


def mirror(v):
    return (v[0], -v[1], -v[2])


def vec(axis):
    if isinstance(axis, str):
        return AXES[axis.lower()]
    return tuple(float(x) for x in axis)


def twin(name):
    if ".L" in name:
        return name.replace(".L", ".R")
    return None


def humanoid_names(key):
    """'upperArm' -> ['leftUpperArm', 'rightUpperArm']; 'head' -> ['head']."""
    base = re.sub(r"\.(L|R|LR)$", "", key)
    if base in SIDED:
        cap = base[0].upper() + base[1:]
        return ["left" + cap, "right" + cap]
    if base in CENTRE:
        return [base]
    return None


def _extra_bones(key, bones):
    """Bones an extra-bone limit key names: chain roots of a kind, or one chain index."""
    roots = [b for b in bones if b.split(".")[0] == key and (b.endswith(".1") or b.count(".") == 0 or b in (key + ".L", key + ".R"))]
    if roots:
        return roots
    m = re.match(r"^(.*)\.(\d+)$", key)  # "wing-fore.1": that bone of the chain, both sides
    if m:
        hit = [b for b in bones if b in (key, f"{m.group(1)}.L.{m.group(2)}", f"{m.group(1)}.R.{m.group(2)}")]
        if hit:
            return hit
    m = re.match(r"^(.*)-(\d+)$", key)
    if m:
        kind, idx = m.group(1), m.group(2)
        hit = [b for b in bones if b.split(".")[0] == kind and b.split(".")[-1] == idx]
        if hit:
            return hit
    return [b for b in bones if b.startswith(key)]


def limits(toml, bones):
    """All declared limits as a list of entries:

    {key, kind: humanoid|extra, axis_text, range: [lo, hi],
     bones: {bone: (x, y, z)}}  -- humanoid bones by VRM name, in VRM's frame;
                                   extra bones by node name, in node axes.
    Entries the files cannot resolve carry `missing`.
    """
    out = []
    for key, spec in (toml or {}).get("limits", {}).items():
        if key == "combined":  # the ranges that are safe together: see combined()
            continue
        hn = humanoid_names(key)
        if hn and isinstance(spec, list) and all(isinstance(it.get("axis"), str) for it in spec):
            spec = {it["axis"]: it["range"] for it in spec}  # [{axis, range}] on a humanoid bone
        if hn and isinstance(spec, dict):
            for ax, rng in spec.items():
                v = vec(ax)
                b = {hn[0]: v}
                if len(hn) > 1:
                    b[hn[1]] = mirror(v)
                out.append(dict(key=key, kind="humanoid", axis_text=ax, range=list(rng), bones=b))
            continue
        items = []
        if isinstance(spec, list):
            items = [(it.get("axis"), it.get("range")) for it in spec]
        elif isinstance(spec, dict):
            items = list((ax, rng) for ax, rng in spec.items())
        for axis, rng in items:
            entry = dict(key=key, kind="extra", range=list(rng), bones={})
            if isinstance(axis, dict):  # a vector per bone
                entry["axis_text"] = "per bone"
                for bn, v in axis.items():
                    entry["bones"][bn] = vec(v)
                    if twin(bn) in bones:
                        entry["bones"][twin(bn)] = mirror(vec(v))
            else:
                entry["axis_text"] = axis if isinstance(axis, str) else "[" + ", ".join(f"{x:g}" for x in axis) + "]"
                for bn in _extra_bones(key, bones):
                    v = vec(axis)
                    entry["bones"][bn] = mirror(v) if ".R" in bn else v
            missing = [bn for bn in entry["bones"] if bn not in bones]
            if missing or not entry["bones"]:
                entry["missing"] = missing or ["(no bone matches " + key + ")"]
                entry["bones"] = {k: v for k, v in entry["bones"].items() if k in bones}
            out.append(entry)
    return out


def combined(toml, bones):
    """The [limits.combined] table, ranges that are safe on all joints at once, or []."""
    table = (toml or {}).get("limits", {}).get("combined")
    return limits({"limits": table}, bones) if isinstance(table, dict) else []


def clips(toml):
    return (toml or {}).get("clips", {})


def drivers(toml):
    return (toml or {}).get("driver", [])


def options(toml):
    return (toml or {}).get("option", [])
