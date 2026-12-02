"""The parts of figure.toml written from build.py, so the two stay in step.

Limits (R1-34): one format for every figure and every bone.

    [limits]                      # joint limits: one axis at a time, every other joint at rest
    head = [{ axis = "x", range = [-25, 20] }, { axis = "y", range = [-35, 35] }]
    "wing-fore.1" = [{ axis = "z", range = [-30, 30] }]

    [limits.combined]             # safe together: any mix of these, on all joints at once, is clear
    head = [{ axis = "x", range = [-18, 20] }, ...]

- The key is the bone's name without its side (`upperArm` for upperArm.L
  and upperArm.R, `wing-fore.1` for wing-fore.L.1), quoted when it holds a
  dot. Values are for the left side; the right twin turns by the same
  degrees about the axis with its y and z negated (a letter: x keeps its
  sign, y and z change it).
- Each entry is a list of { axis, range }, applied in list order, each
  about the bone's rest frame (extrinsic), degrees from the rest pose.
- axis is a letter or a vector [x, y, z]. Humanoid bones use VRM's
  normalised frame (x to the figure's left, y up, z forward: x pitches
  forward, y turns to the left or swings a left arm back, z tilts the
  head to the right or raises a left arm). Extra bones use their node's
  own local axes in the .vrm, as export.json's manifest_axes give them; a
  letter when the axis is one of the node's own, else a vector.
- `[limits]` are the joint limits (each axis alone is clear); a figure
  that gives LIMITS_COMBINED also gets `[limits.combined]`: ranges that
  stay clear in any combination (validate.py's combined pass checks them).
  An aim or look-at layer that mixes axes uses the combined ones.

If figure.toml holds the lines `# limits: begin` and `# limits: end`, the
export rewrites what lies between them; it always writes
<out>/limits.toml.
"""

import os

from . import rig

BEGIN, END = "# limits: begin", "# limits: end"


def _num(x):
    x = round(float(x), 1)
    return str(int(x)) if x == int(x) else str(x)


def _key(name):
    left = name.replace(".LR", ".L")
    k = left.replace(".L", "", 1) if ".L" in left else left
    return left, (f'"{k}"' if "." in k else k)


def _axis(left, axis, rng, axes):
    """(axis text, range) in the manifest's frame for one (axis, range) of
    build.py's LIMITS (rest-space letters x, y, z, or own lx, ly, lz)."""
    a, b = rng
    if left in rig.HUMANOID.values():
        # Blender rest axes to VRM's normalised frame: x stays x, z becomes y, y becomes -z
        if axis == "x":
            return '"x"', (a, b)
        if axis == "z":
            return '"y"', (a, b)
        if axis == "y":
            return '"z"', (-b, -a)
        raise ValueError(f"{left}: axis {axis} for a humanoid bone")
    vec = (axes or {}).get(left, {}).get(axis)
    if vec is None:
        return f'"{axis}"', (a, b)
    for i, letter in enumerate("xyz"):
        if abs(abs(vec[i]) - 1.0) < 2e-3:
            return (f'"{letter}"', (a, b)) if vec[i] > 0 else (f'"{letter}"', (-b, -a))
    return "[" + ", ".join(_num3(c) if abs(c) >= 1e-3 else "0.0" for c in vec) + "]", (a, b)


def limits_lines(limits, axes):
    out = []
    for name, ranges in limits.items():
        left, key = _key(name)
        items = []
        for axis, rng in ranges.items():
            ax, (a, b) = _axis(left, axis, rng, axes)
            items.append(f"{{ axis = {ax}, range = [{_num(min(a, b))}, {_num(max(a, b))}] }}")
        out.append(f"{key} = [{', '.join(items)}]")
    return out


def limits_toml(fig, axes):
    lines = ["[limits]                      # joint limits: one axis at a time, every other joint at rest"]
    lines += limits_lines(fig.LIMITS, axes)
    comb = getattr(fig, "LIMITS_COMBINED", None)
    if comb:
        lines += ["", "[limits.combined]             # safe together: any mix of these on all joints at once is clear"]
        lines += limits_lines(comb, axes)
    return "\n".join(lines) + "\n"


def write_walk(fig, measured):
    """Write the walk's measured stride and cycle (validate.walk_stride,
    from the baked clip, R2-05) into figure.toml's `walk = { ... }` line in
    [clips]: its stride and cycle are replaced, everything else kept.
    Returns True when the file changed."""
    import re
    if not measured:
        return False
    path = os.path.join(os.path.dirname(os.path.abspath(fig.__file__)), "figure.toml")
    if not os.path.exists(path):
        return False
    src = open(path).read()
    line = re.search(r"^walk\s*=\s*\{[^}\n]*\}", src, re.M)
    if not line:
        return False
    text = line.group(0)
    for key in ("stride", "cycle"):
        val = _num3(measured[key])
        if re.search(rf"\b{key}\s*=", text):
            text = re.sub(rf"\b{key}\s*=\s*[0-9.]+", f"{key} = {val}", text)
        else:
            text = text[:-1].rstrip() + f", {key} = {val} }}"
    new = src[:line.start()] + text + src[line.end():]
    if new != src:
        with open(path, "w") as f:
            f.write(new)
        return True
    return False


def _num3(x):
    return f"{float(x):.3f}".rstrip("0").rstrip(".")


def write_limits(fig, out, axes):
    text = limits_toml(fig, axes)
    with open(os.path.join(out, "limits.toml"), "w") as f:
        f.write(text)
    path = os.path.join(os.path.dirname(os.path.abspath(fig.__file__)), "figure.toml")
    updated = False
    if os.path.exists(path):
        src = open(path).read()
        if BEGIN in src and END in src:
            a = src.index(BEGIN) + len(BEGIN)
            b = src.index(END)
            new = src[:a] + "\n" + text + src[b:]
            if new != src:
                with open(path, "w") as f:
                    f.write(new)
                updated = True
    return dict(text=text, figure_toml_updated=updated)
