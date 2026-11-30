"""Read GLB files (.vrm, .vrma) with the standard library and numpy only.

Used by inventory.py and checks.py, and by the Blender scripts (Blender's
Python has numpy). Nothing here knows about a particular figure.
"""

import json
import math
import struct

import numpy as np

COMPONENT = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT2": 4, "MAT3": 9, "MAT4": 16}


class Glb:
    """A loaded GLB: .json (the glTF JSON) and .bin (the binary chunk)."""

    def __init__(self, path):
        self.path = path
        data = open(path, "rb").read()
        magic, _version, length = struct.unpack_from("<III", data, 0)
        if magic != 0x46546C67:
            raise ValueError(f"{path}: not a GLB file")
        self.json, self.bin = None, b""
        off = 12
        while off < length:
            clen, ctype = struct.unpack_from("<II", data, off)
            chunk = data[off + 8:off + 8 + clen]
            if ctype == 0x4E4F534A:
                self.json = json.loads(chunk)
            elif ctype == 0x004E4942:
                self.bin = chunk
            off += 8 + clen
        self.nodes = self.json.get("nodes", [])
        self.parent = {}
        for i, n in enumerate(self.nodes):
            for c in n.get("children", []):
                self.parent[c] = i
        self._world = {}

    # ------------------------------------------------------------------ data

    def buffer_view(self, i):
        bv = self.json["bufferViews"][i]
        start = bv.get("byteOffset", 0)
        return self.bin[start:start + bv["byteLength"]], bv.get("byteStride", 0)

    def accessor(self, i):
        """An accessor as a (count, width) numpy array, sparse values applied."""
        a = self.json["accessors"][i]
        n, dt = WIDTH[a["type"]], COMPONENT[a["componentType"]]
        count = a["count"]
        if "bufferView" in a:
            raw, stride = self.buffer_view(a["bufferView"])
            off = a.get("byteOffset", 0)
            item = np.dtype(dt).itemsize * n
            if stride and stride != item:
                rows = [np.frombuffer(raw, dt, count=n, offset=off + k * stride) for k in range(count)]
                out = np.stack(rows)
            else:
                out = np.frombuffer(raw, dt, count=count * n, offset=off).reshape(count, n).copy()
        else:
            out = np.zeros((count, n), dt)
        sp = a.get("sparse")
        if sp:
            iraw, _ = self.buffer_view(sp["indices"]["bufferView"])
            idx = np.frombuffer(iraw, COMPONENT[sp["indices"]["componentType"]], count=sp["count"],
                                offset=sp["indices"].get("byteOffset", 0))
            vraw, _ = self.buffer_view(sp["values"]["bufferView"])
            vals = np.frombuffer(vraw, dt, count=sp["count"] * n, offset=sp["values"].get("byteOffset", 0)).reshape(-1, n)
            out = out.copy()
            out[idx] = vals
        if a.get("normalized") and np.issubdtype(dt, np.integer):
            out = out.astype(np.float64) / np.iinfo(dt).max
        return out

    def image_bytes(self, i):
        im = self.json["images"][i]
        if "bufferView" in im:
            return self.buffer_view(im["bufferView"])[0]
        return None

    # ------------------------------------------------------------------ nodes

    def local(self, i):
        n = self.nodes[i]
        if "matrix" in n:
            return np.array(n["matrix"], dtype=np.float64).reshape(4, 4).T
        m = np.eye(4)
        m[:3, :3] = quat_matrix(n.get("rotation", [0, 0, 0, 1])) @ np.diag(n.get("scale", [1, 1, 1]))
        m[:3, 3] = n.get("translation", [0, 0, 0])
        return m

    def world(self, i):
        """Rest world matrix of node i (glTF axes: +Y up, +Z the figure's front)."""
        if i not in self._world:
            m = self.local(i)
            if i in self.parent:
                m = self.world(self.parent[i]) @ m
            self._world[i] = m
        return self._world[i]

    def node_index(self, name):
        for i, n in enumerate(self.nodes):
            if n.get("name") == name:
                return i
        return None

    def ext(self, name):
        return self.json.get("extensions", {}).get(name)


# ---------------------------------------------------------------------- maths


def quat_matrix(q):
    x, y, z, w = q
    return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                     [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                     [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])


def quat_angle_deg(a, b):
    """Angle in degrees between two unit quaternions (rows broadcast)."""
    d = np.abs(np.sum(np.asarray(a) * np.asarray(b), axis=-1))
    return np.degrees(2 * np.arccos(np.clip(d, -1.0, 1.0)))


def gltf_to_blender(v):
    """A glTF vector (x left, y up, z front) in Blender's figure axes (x left, y back, z up)."""
    return (v[0], -v[2], v[1])


def png_size(data):
    if data and data[:8] == b"\x89PNG\r\n\x1a\n":
        w, h = struct.unpack(">II", data[16:24])
        return w, h
    if data and data[:2] == b"\xff\xd8":
        return None  # JPEG: size not parsed
    return None


def uv_coverage(uv_tris, res=256):
    """Share of the unit UV square covered by triangles (n, 3, 2), wrapped to [0, 1).

    A coarse raster: each texel centre is tested against every triangle
    whose bounding box holds it."""
    mask = np.zeros((res, res), dtype=bool)
    uv = np.asarray(uv_tris, dtype=np.float64) * res
    ys, xs = np.mgrid[0:res, 0:res] + 0.5
    for t in uv:
        x0, y0 = np.floor(t.min(0)).astype(int)
        x1, y1 = np.ceil(t.max(0)).astype(int)
        x0, y0 = max(x0, 0), max(y0, 0)
        x1, y1 = min(x1, res), min(y1, res)
        if x1 <= x0 or y1 <= y0:
            continue
        px, py = xs[y0:y1, x0:x1], ys[y0:y1, x0:x1]
        (ax, ay), (bx, by), (cx, cy) = t
        d = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy)
        if abs(d) < 1e-12:
            continue
        l1 = ((by - cy) * (px - cx) + (cx - bx) * (py - cy)) / d
        l2 = ((cy - ay) * (px - cx) + (ax - cx) * (py - cy)) / d
        inside = (l1 >= 0) & (l2 >= 0) & (l1 + l2 <= 1)
        mask[y0:y1, x0:x1] |= inside
    return float(mask.mean())


def round_list(v, n=4):
    return [round(float(x), n) for x in v]


def finite(x):
    return x is not None and not (isinstance(x, float) and math.isnan(x))
