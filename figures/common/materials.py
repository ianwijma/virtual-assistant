"""Plain materials named by role: a base colour, and an alpha for see-through
parts. No style is baked in; the renderer gives the look later.

A material's name is its role (`body`, `stripe`, `wing`, ...). Options in the
manifest change these colours by name.
"""

import bpy


def hex_rgb(h):
    h = h.lstrip("#") if isinstance(h, str) else f"{h:06X}"
    r, g, b = (int(h[i:i + 2], 16) / 255 for i in (0, 2, 4))

    def lin(c):
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4
    return (lin(r), lin(g), lin(b), 1.0)


def hex_str(h):
    return h if isinstance(h, str) else f"#{h:06X}"


def make(name, colour, alpha=1.0, roughness=0.55, double_sided=False):
    m = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    bsdf = nt.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = hex_rgb(colour)
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["Alpha"].default_value = alpha
    m.diffuse_color = hex_rgb(colour)[:3] + (alpha,)
    m["role"] = name
    m["colour"] = hex_str(colour)
    if alpha < 1.0:
        m.surface_render_method = "BLENDED"
        m.use_transparency_overlap = True
    m.use_backface_culling = not double_sided
    return m


def set_colour(m, colour, alpha=None):
    bsdf = m.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = hex_rgb(colour)
    if alpha is not None:
        bsdf.inputs["Alpha"].default_value = alpha
    m.diffuse_color = hex_rgb(colour)[:3] + ((alpha if alpha is not None else m.diffuse_color[3]),)
    m["colour"] = hex_str(colour)
