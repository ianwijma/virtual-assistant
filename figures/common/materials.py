"""Plain materials named by role: a base colour, and an alpha for see-through
parts. No style is baked in; the renderer gives the look later.

A material's name is its role (`body`, `stripe`, `wing`, ...). Options in the
manifest change these colours by name, or (the three-material scheme, see
common.uv) give a material a painted texture per choice.

ROUGHNESS is the family's one surface (R1-15): every material uses it
unless a figure says otherwise.
"""

ROUGHNESS = 0.6

import bpy


def hex_rgb(h):
    h = h.lstrip("#") if isinstance(h, str) else f"{h:06X}"
    r, g, b = (int(h[i:i + 2], 16) / 255 for i in (0, 2, 4))

    def lin(c):
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4
    return (lin(r), lin(g), lin(b), 1.0)


def hex_str(h):
    return h if isinstance(h, str) else f"#{h:06X}"


def make(name, colour, alpha=1.0, roughness=None, double_sided=False):
    roughness = ROUGHNESS if roughness is None else roughness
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


# --------------------------------------------------------------------------
# Textured materials: a painted picture gives the colour and the alpha


def load_image(path):
    """Load (or reload) a PNG by path; the image keeps the file's name."""
    import os
    name = os.path.basename(path)
    im = bpy.data.images.get(name)
    if im and bpy.path.abspath(im.filepath) == os.path.abspath(path):
        im.reload()
        return im
    im = bpy.data.images.load(path, check_existing=False)
    im.name = name
    im.alpha_mode = "STRAIGHT"
    return im


def set_texture(m, path, cutout=None, alpha=True):
    """Give material m the picture at path for its colour and alpha, on the
    UV map. The picture's alpha cuts the outline: the material is drawn
    whole or not at all per sample (dithered), so outlines stay clean and
    nothing needs sorting; partial alpha (a glass pane) still shows through.
    cutout: None keeps the alpha as painted; a number in (0, 1) makes it
    hard at that threshold. alpha False: an opaque material (body, face),
    the picture gives the colour only and the export writes OPAQUE.
    Replaces any earlier picture."""
    nt = m.node_tree
    bsdf = nt.nodes.get("Principled BSDF")
    tex = nt.nodes.get("texture")
    if tex is None:
        tex = nt.nodes.new("ShaderNodeTexImage")
        tex.name = "texture"
        tex.location = (-420, 260)
        tex.interpolation = "Linear"
        uv = nt.nodes.new("ShaderNodeUVMap")
        uv.name = "uv"
        uv.uv_map = "UVMap"
        uv.location = (-640, 200)
        nt.links.new(uv.outputs["UV"], tex.inputs["Vector"])
        nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    cut = nt.nodes.get("cutout")
    for link in list(bsdf.inputs["Alpha"].links):
        nt.links.remove(link)
    bsdf.inputs["Base Color"].default_value = (1, 1, 1, 1)
    if not alpha:
        bsdf.inputs["Alpha"].default_value = 1.0
        tex.image = load_image(path)
        tex.image.alpha_mode = "NONE"
        m.surface_render_method = "DITHERED"
        m["texture"] = path
        return m
    if cutout is not None:
        if cut is None:
            cut = nt.nodes.new("ShaderNodeMath")
            cut.name = "cutout"
            cut.operation = "GREATER_THAN"
            cut.location = (-160, 0)
            nt.links.new(tex.outputs["Alpha"], cut.inputs[0])
        cut.inputs[1].default_value = cutout
        nt.links.new(cut.outputs[0], bsdf.inputs["Alpha"])
    else:
        nt.links.new(tex.outputs["Alpha"], bsdf.inputs["Alpha"])
    tex.image = load_image(path)
    m.surface_render_method = "DITHERED"
    try:
        m.use_transparent_shadow = True
    except AttributeError:
        pass
    m["texture"] = path
    return m
