#!/usr/bin/env python3
"""Writes the glTF, OBJ and mesh models the scenarios and bench load.

Run from anywhere: python3 features/quick3d/models/gen.py

The files are written by hand rather than exported from a modelling tool so
that every number a scenario checks (sizes, positions, colours) is visible
here, and so the repository holds no asset it cannot rebuild. Only the
standard library is used.
"""

import base64
import json
import math
import struct
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
BENCH = HERE.parent.parent.parent / "bench" / "quick3d"

FLOAT, UBYTE, USHORT = 5126, 5121, 5123
ARRAY_BUFFER, ELEMENT_ARRAY_BUFFER = 34962, 34963
POINTS = 0


class Buffer:
    """One glTF buffer, its views and accessors, built up in order."""

    def __init__(self):
        self.data = bytearray()
        self.views = []
        self.accessors = []

    def _align(self):
        while len(self.data) % 4:
            self.data.append(0)

    def view(self, raw, target=None):
        self._align()
        view = {"buffer": 0, "byteOffset": len(self.data), "byteLength": len(raw)}
        if target is not None:
            view["target"] = target
        self.data.extend(raw)
        self.views.append(view)
        return len(self.views) - 1

    def floats(self, rows, kind, bounds=False):
        width = len(rows[0])
        raw = b"".join(struct.pack("<%df" % width, *r) for r in rows)
        accessor = {
            "bufferView": self.view(raw, ARRAY_BUFFER),
            "componentType": FLOAT,
            "count": len(rows),
            "type": kind,
        }
        if bounds:
            accessor["min"] = [min(r[i] for r in rows) for i in range(width)]
            accessor["max"] = [max(r[i] for r in rows) for i in range(width)]
        self.accessors.append(accessor)
        return len(self.accessors) - 1

    def ubytes(self, rows, kind):
        raw = b"".join(bytes(r) for r in rows)
        self.accessors.append(
            {
                "bufferView": self.view(raw, ARRAY_BUFFER),
                "componentType": UBYTE,
                "count": len(rows),
                "type": kind,
            }
        )
        return len(self.accessors) - 1

    def matrices(self, items):
        """MAT4 accessors are not vertex data, so their view has no target."""
        raw = b"".join(struct.pack("<16f", *m) for m in items)
        self.accessors.append(
            {"bufferView": self.view(raw), "componentType": FLOAT, "count": len(items), "type": "MAT4"}
        )
        return len(self.accessors) - 1

    def indices(self, items):
        raw = struct.pack("<%dH" % len(items), *items)
        self.accessors.append(
            {
                "bufferView": self.view(raw, ELEMENT_ARRAY_BUFFER),
                "componentType": USHORT,
                "count": len(items),
                "type": "SCALAR",
            }
        )
        return len(self.accessors) - 1


def square(buf, half):
    """A square facing +Z, `half` units from its centre to each side."""
    p = [(-half, -half, 0), (half, -half, 0), (half, half, 0), (-half, half, 0)]
    attributes = {
        "POSITION": buf.floats(p, "VEC3", bounds=True),
        "NORMAL": buf.floats([(0, 0, 1)] * 4, "VEC3"),
        "TEXCOORD_0": buf.floats([(0, 1), (1, 1), (1, 0), (0, 0)], "VEC2"),
    }
    return attributes, buf.indices([0, 1, 2, 0, 2, 3])


def unlit(name, rgb):
    # The factor is linear; 1 and 0 are the same in sRGB, so these colours
    # come out exactly as written.
    return {
        "name": name,
        "pbrMetallicRoughness": {"baseColorFactor": [*rgb, 1.0]},
        "extensions": {"KHR_materials_unlit": {}},
    }


def png(width, height, pixels):
    """An RGBA PNG; `pixels` is rows of (r, g, b, a)."""

    def chunk(kind, body):
        return (
            struct.pack(">I", len(body))
            + kind
            + body
            + struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)
        )

    raw = b"".join(b"\0" + b"".join(bytes(p) for p in row) for row in pixels)
    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def glb(document, binary):
    while len(binary) % 4:
        binary += b"\0"
    text = json.dumps(document, separators=(",", ":")).encode()
    while len(text) % 4:
        text += b" "
    body = (
        struct.pack("<II", len(text), 0x4E4F534A)
        + text
        + struct.pack("<II", len(binary), 0x004E4942)
        + binary
    )
    return struct.pack("<III", 0x46546C67, 2, 12 + len(body)) + body


def write(path, data):
    path.write_bytes(data)
    assert len(data) < 64 * 1024, f"{path.name} is {len(data)} bytes"
    print(f"{path.relative_to(HERE.parent.parent.parent)}: {len(data)} bytes")


def square_gltf():
    buf = Buffer()
    attributes, indices = square(buf, 50)
    uri = "data:application/octet-stream;base64," + base64.b64encode(buf.data).decode()
    document = {
        "asset": {"version": "2.0", "generator": "features/quick3d/models/gen.py"},
        "extensionsUsed": ["KHR_materials_unlit"],
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "square", "mesh": 0}],
        "meshes": [{"primitives": [{"attributes": attributes, "indices": indices, "material": 0}]}],
        "materials": [unlit("red", (1, 0, 0))],
        "buffers": [{"uri": uri, "byteLength": len(buf.data)}],
        "bufferViews": buf.views,
        "accessors": buf.accessors,
    }
    write(HERE / "square.gltf", json.dumps(document, indent=1).encode())


def pair_gltf():
    buf = Buffer()
    attributes, indices = square(buf, 20)
    document = {
        "asset": {"version": "2.0", "generator": "features/quick3d/models/gen.py"},
        "extensionsUsed": ["KHR_materials_unlit"],
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [
            {"name": "pair", "children": [1, 2]},
            # Column-major: the translation is the last four numbers.
            {
                "name": "left",
                "mesh": 0,
                "matrix": [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, -50, 0, 0, 1],
            },
            {"name": "right", "mesh": 1, "translation": [50, 0, 0], "scale": [0.5, 0.5, 0.5]},
        ],
        "meshes": [
            {"primitives": [{"attributes": attributes, "indices": indices, "material": 0}]},
            {"primitives": [{"attributes": attributes, "indices": indices, "material": 1}]},
        ],
        "materials": [unlit("green", (0, 1, 0)), unlit("blue", (0, 0, 1))],
        "buffers": [{"uri": "pair.bin", "byteLength": len(buf.data)}],
        "bufferViews": buf.views,
        "accessors": buf.accessors,
    }
    write(HERE / "pair.bin", bytes(buf.data))
    write(HERE / "pair.gltf", json.dumps(document, indent=1).encode())


def checker_gltf():
    """An unlit square 100 units across whose texture is four colours, the
    image's top row red and green and its bottom row blue and white, read
    nearest so each quadrant is one colour. The UVs put the image's top at
    the square's top, as glTF lays them out."""
    buf = Buffer()
    attributes, indices = square(buf, 50)
    image = png(2, 2, [[(255, 0, 0, 255), (0, 255, 0, 255)], [(0, 0, 255, 255), (255, 255, 255, 255)]])
    data = "data:application/octet-stream;base64," + base64.b64encode(buf.data).decode()
    picture = "data:image/png;base64," + base64.b64encode(image).decode()
    material = unlit("checker", (1, 1, 1))
    material["pbrMetallicRoughness"]["baseColorTexture"] = {"index": 0}
    document = {
        "asset": {"version": "2.0", "generator": "features/quick3d/models/gen.py"},
        "extensionsUsed": ["KHR_materials_unlit"],
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "checker", "mesh": 0}],
        "meshes": [{"primitives": [{"attributes": attributes, "indices": indices, "material": 0}]}],
        "materials": [material],
        "textures": [{"source": 0, "sampler": 0}],
        "samplers": [{"magFilter": 9728, "minFilter": 9728, "wrapS": 33071, "wrapT": 33071}],
        "images": [{"uri": picture}],
        "buffers": [{"uri": data, "byteLength": len(buf.data)}],
        "bufferViews": buf.views,
        "accessors": buf.accessors,
    }
    write(HERE / "checker.gltf", json.dumps(document, indent=1).encode())


def cube_glb():
    buf = Buffer()
    positions, normals, uvs, tangents, indices = [], [], [], [], []
    # Each face: its normal, and two axes along it that make a
    # counter-clockwise square seen from outside.
    faces = [
        ((1, 0, 0), (0, 0, -1), (0, 1, 0)),
        ((-1, 0, 0), (0, 0, 1), (0, 1, 0)),
        ((0, 1, 0), (1, 0, 0), (0, 0, -1)),
        ((0, -1, 0), (1, 0, 0), (0, 0, 1)),
        ((0, 0, 1), (1, 0, 0), (0, 1, 0)),
        ((0, 0, -1), (-1, 0, 0), (0, 1, 0)),
    ]
    for n, u, v in faces:
        base = len(positions)
        for su, sv, uv in ((-1, -1, (0, 1)), (1, -1, (1, 1)), (1, 1, (1, 0)), (-1, 1, (0, 0))):
            positions.append(tuple(50 * (n[i] + su * u[i] + sv * v[i]) for i in range(3)))
            normals.append(n)
            uvs.append(uv)
            tangents.append((*u, 1.0))
        indices += [base, base + 1, base + 2, base, base + 2, base + 3]
    attributes = {
        "POSITION": buf.floats(positions, "VEC3", bounds=True),
        "NORMAL": buf.floats(normals, "VEC3"),
        "TEXCOORD_0": buf.floats(uvs, "VEC2"),
        "TANGENT": buf.floats(tangents, "VEC4"),
    }
    index_accessor = buf.indices(indices)
    light, dark = (255, 255, 255, 255), (160, 160, 160, 255)
    checker = [[light if (x + y) % 2 == 0 else dark for x in range(4)] for y in range(4)]
    image_view = buf.view(png(4, 4, checker))
    document = {
        "asset": {"version": "2.0", "generator": "features/quick3d/models/gen.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "tall", "scale": [1, 2, 1], "children": [1]}, {"name": "cube", "mesh": 0}],
        "meshes": [
            {"primitives": [{"attributes": attributes, "indices": index_accessor, "material": 0}]}
        ],
        "materials": [
            {
                "name": "orange",
                "pbrMetallicRoughness": {
                    "baseColorFactor": [1.0, 0.35, 0.05, 1.0],
                    "baseColorTexture": {"index": 0, "texCoord": 0},
                    "metallicFactor": 0.0,
                    "roughnessFactor": 0.5,
                },
            }
        ],
        "textures": [{"source": 0, "sampler": 0}],
        "samplers": [{"magFilter": 9728, "minFilter": 9728, "wrapS": 33071, "wrapT": 33071}],
        "images": [{"bufferView": image_view, "mimeType": "image/png"}],
        "buffers": [{"byteLength": len(buf.data)}],
        "bufferViews": buf.views,
        "accessors": buf.accessors,
    }
    document["buffers"][0]["byteLength"] = (len(buf.data) + 3) // 4 * 4
    write(HERE / "cube.glb", glb(document, bytes(buf.data)))


def sphere_grid_glb():
    """One lit sphere drawn by nine nodes on a grid: about 5000 triangles."""
    buf = Buffer()
    segments, rings, radius = 24, 12, 40.0
    positions, normals, indices = [], [], []
    for r in range(rings + 1):
        theta = math.pi * r / rings
        for s in range(segments + 1):
            phi = 2 * math.pi * s / segments
            n = (math.sin(theta) * math.cos(phi), math.cos(theta), -math.sin(theta) * math.sin(phi))
            normals.append(n)
            positions.append(tuple(radius * c for c in n))
    for r in range(rings):
        for s in range(segments):
            a = r * (segments + 1) + s
            b = a + segments + 1
            indices += [a, b, a + 1, a + 1, b, b + 1]
    attributes = {
        "POSITION": buf.floats(positions, "VEC3", bounds=True),
        "NORMAL": buf.floats(normals, "VEC3"),
    }
    index_accessor = buf.indices(indices)
    grid = [
        {"name": f"sphere {x},{y}", "mesh": 0, "translation": [x * 100.0, y * 100.0, 0.0]}
        for y in (-1, 0, 1)
        for x in (-1, 0, 1)
    ]
    document = {
        "asset": {"version": "2.0", "generator": "features/quick3d/models/gen.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "grid", "children": list(range(1, len(grid) + 1))}, *grid],
        "meshes": [
            {"primitives": [{"attributes": attributes, "indices": index_accessor, "material": 0}]}
        ],
        "materials": [
            {
                "name": "steel",
                "pbrMetallicRoughness": {
                    "baseColorFactor": [0.6, 0.65, 0.7, 1.0],
                    "metallicFactor": 0.8,
                    "roughnessFactor": 0.3,
                },
            }
        ],
        "buffers": [{"byteLength": (len(buf.data) + 3) // 4 * 4}],
        "bufferViews": buf.views,
        "accessors": buf.accessors,
    }
    BENCH.mkdir(exist_ok=True)
    write(BENCH / "sphere-grid.glb", glb(document, bytes(buf.data)))


def embedded(buf):
    return [{"uri": "data:application/octet-stream;base64," + base64.b64encode(buf.data).decode(), "byteLength": len(buf.data)}]


def quadrants_png():
    """Four quadrants of one colour each, as the uv-sets scenarios read
    them: red top left, green top right, blue bottom left, white bottom
    right."""
    red, green, blue, white = (255, 0, 0, 255), (0, 255, 0, 255), (0, 0, 255, 255), (255, 255, 255, 255)
    return png(2, 2, [[red, green], [blue, white]])


def uv2_gltf():
    """An unlit square 100 units across whose texture is read through its
    second UV set. Every corner's first UV is in the red quadrant, so a
    reader that ignores TEXCOORD_1 draws it all red."""
    buf = Buffer()
    attributes, indices = square(buf, 50)
    attributes["TEXCOORD_1"] = attributes["TEXCOORD_0"]
    attributes["TEXCOORD_0"] = buf.floats([(0.25, 0.25)] * 4, "VEC2")
    material = unlit("quadrants", (1, 1, 1))
    material["pbrMetallicRoughness"]["baseColorTexture"] = {"index": 0, "texCoord": 1}
    picture = "data:image/png;base64," + base64.b64encode(quadrants_png()).decode()
    document = {
        "asset": {"version": "2.0", "generator": "features/quick3d/models/gen.py"},
        "extensionsUsed": ["KHR_materials_unlit"],
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "square", "mesh": 0}],
        "meshes": [{"primitives": [{"attributes": attributes, "indices": indices, "material": 0}]}],
        "materials": [material],
        "textures": [{"source": 0, "sampler": 0}],
        "samplers": [{"magFilter": 9728, "minFilter": 9728, "wrapS": 33071, "wrapT": 33071}],
        "images": [{"uri": picture}],
        "buffers": embedded(buf),
        "bufferViews": buf.views,
        "accessors": buf.accessors,
    }
    write(HERE / "uv2.gltf", json.dumps(document, indent=1).encode())


def skin_gltf():
    """A strip 20 units wide and 100 tall, from the origin up, skinned to
    two joints as an exporter writes it: joint indices as unsigned bytes,
    weights as floats, inverse bind matrices in their own view. Its lower
    two rows follow "hip" at the origin, its top row "knee", 50 units up
    and turned a quarter turn about Z, which swings the top over to the
    left. The mesh's node is moved 500 units right: a skinned mesh's own
    node is ignored."""
    buf = Buffer()
    rows = (0, 50, 100)
    positions = [(x, y, 0) for y in rows for x in (-10, 10)]
    attributes = {
        "POSITION": buf.floats(positions, "VEC3", bounds=True),
        "NORMAL": buf.floats([(0, 0, 1)] * len(positions), "VEC3"),
        "JOINTS_0": buf.ubytes([(0 if y < 100 else 1, 0, 0, 0) for (_, y, _) in positions], "VEC4"),
        "WEIGHTS_0": buf.floats([(1, 0, 0, 0)] * len(positions), "VEC4"),
    }
    indices = buf.indices([0, 1, 3, 0, 3, 2, 2, 3, 5, 2, 5, 4])
    # Column-major: the translation is the last four numbers.
    identity = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]
    down = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, -50, 0, 1]
    half = math.sqrt(0.5)
    document = {
        "asset": {"version": "2.0", "generator": "features/quick3d/models/gen.py"},
        "extensionsUsed": ["KHR_materials_unlit"],
        "scene": 0,
        "scenes": [{"nodes": [0, 2]}],
        "nodes": [
            {"name": "hip", "children": [1]},
            {"name": "knee", "translation": [0, 50, 0], "rotation": [0, 0, half, half]},
            {"name": "strip", "mesh": 0, "skin": 0, "translation": [500, 0, 0]},
        ],
        "skins": [{"joints": [0, 1], "inverseBindMatrices": buf.matrices([identity, down]), "skeleton": 0}],
        "meshes": [{"primitives": [{"attributes": attributes, "indices": indices, "material": 0}]}],
        "materials": [unlit("red", (1, 0, 0))],
        "buffers": embedded(buf),
        "bufferViews": buf.views,
        "accessors": buf.accessors,
    }
    write(HERE / "skin.gltf", json.dumps(document, indent=1).encode())


def morph_gltf():
    """An unlit red square 100 units across with one morph target that
    moves every vertex 100 units right, weighted 0.5 by the mesh."""
    buf = Buffer()
    attributes, indices = square(buf, 50)
    target = {"POSITION": buf.floats([(100, 0, 0)] * 4, "VEC3", bounds=True)}
    document = {
        "asset": {"version": "2.0", "generator": "features/quick3d/models/gen.py"},
        "extensionsUsed": ["KHR_materials_unlit"],
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "square", "mesh": 0}],
        "meshes": [
            {
                "primitives": [{"attributes": attributes, "indices": indices, "material": 0, "targets": [target]}],
                "weights": [0.5],
            }
        ],
        "materials": [unlit("red", (1, 0, 0))],
        "buffers": embedded(buf),
        "bufferViews": buf.views,
        "accessors": buf.accessors,
    }
    write(HERE / "morph.gltf", json.dumps(document, indent=1).encode())


def repeated_gltf():
    """Two files over one buffer, repeated.bin: an unlit red square 100
    units across, then 65472 byte indices whose first six draw it and whose
    rest repeat its first corner. Each file has 300 primitives over them.

    In shared.gltf every primitive names the same two accessors, as an
    exporter does for one geometry under several materials. Read as one
    copy each, the primitives would hold 300 times 261936 bytes, past the
    64 MiB a file this small may grow to; read as the one geometry they
    share, they hold it once.

    In unshared.gltf each primitive names an index accessor of its own over
    the same bytes, so none can be shared: the first 255 fit in 64 MiB, each
    with the few hundred bytes that find it again, and the other 45 are
    left out.

    points-first.gltf is unshared.gltf with its first 256 primitives drawn
    as points, which are not drawn: read anyway, they would fill the 64 MiB
    and leave the 44 squares after them out."""
    buf = Buffer()
    corners = [(-50, -50, 0), (50, -50, 0), (50, 50, 0), (-50, 50, 0)]
    position = buf.floats(corners, "VEC3", bounds=True)
    count = 65472
    view = buf.view(bytes([0, 1, 2, 0, 2, 3]) + bytes(count - 6), ELEMENT_ARRAY_BUFFER)

    def index_accessor():
        buf.accessors.append({"bufferView": view, "componentType": UBYTE, "count": count, "type": "SCALAR"})
        return len(buf.accessors) - 1

    shared = index_accessor()
    unshared = [shared] + [index_accessor() for _ in range(299)]
    for name, indices, points in (
        ("shared", [shared] * 300, 0),
        ("unshared", unshared, 0),
        ("points-first", unshared, 256),
    ):
        document = {
            "asset": {"version": "2.0", "generator": "features/quick3d/models/gen.py"},
            "extensionsUsed": ["KHR_materials_unlit"],
            "scene": 0,
            "scenes": [{"nodes": [0]}],
            "nodes": [{"name": name, "mesh": 0}],
            "meshes": [
                {
                    "primitives": [
                        {"attributes": {"POSITION": position}, "indices": i, "material": 0}
                        | ({"mode": POINTS} if n < points else {})
                        for n, i in enumerate(indices)
                    ]
                }
            ],
            "materials": [unlit("red", (1, 0, 0))],
            "buffers": [{"uri": "repeated.bin", "byteLength": len(buf.data)}],
            "bufferViews": buf.views,
            "accessors": buf.accessors[: max(indices) + 1],
        }
        write(HERE / f"{name}.gltf", json.dumps(document).encode())
    write(HERE / "repeated.bin", bytes(buf.data))


def pictures_gltf():
    """Two files over one buffer, picture.bin: a white unlit square 100
    units across, then a PNG of 2048 by 2048 grey (128) pixels, 16 MiB
    once decoded, with 19 bytes after it that a PNG reader leaves alone.

    In one-picture.gltf twenty images name the same view of the PNG, and
    twenty materials each take one of them onto a square of their own:
    read once, they are one 16 MiB picture; decoded per image, 320 MiB.

    In many-pictures.gltf the twenty images name twenty views over the
    same PNG, each a byte longer than the last, so no two are the same
    bytes: the first 16 decode within the 256 MiB a file this small may
    decode to and the other 4 are left out."""
    buf = Buffer()
    attributes, indices = square(buf, 50)
    side = 2048
    grey = png(side, side, [[(128, 128, 128, 255)] * side] * side)
    picture = buf.view(grey + bytes(19))
    offset = buf.views[picture]["byteOffset"]
    views = buf.views[:picture] + [
        {"buffer": 0, "byteOffset": offset, "byteLength": len(grey) + extra} for extra in range(20)
    ]
    for name, image_views in (
        ("one-picture", [picture] * 20),
        ("many-pictures", [picture + i for i in range(20)]),
    ):
        materials = []
        for i in range(20):
            material = unlit(f"picture {i}", (1, 1, 1))
            material["pbrMetallicRoughness"]["baseColorTexture"] = {"index": i}
            materials.append(material)
        document = {
            "asset": {"version": "2.0", "generator": "features/quick3d/models/gen.py"},
            "extensionsUsed": ["KHR_materials_unlit"],
            "scene": 0,
            "scenes": [{"nodes": [0]}],
            "nodes": [{"name": name, "mesh": 0}],
            "meshes": [
                {
                    "primitives": [
                        {"attributes": attributes, "indices": indices, "material": i} for i in range(20)
                    ]
                }
            ],
            "materials": materials,
            "textures": [{"source": i} for i in range(20)],
            "images": [{"bufferView": v, "mimeType": "image/png"} for v in image_views],
            "buffers": [{"uri": "picture.bin", "byteLength": len(buf.data)}],
            "bufferViews": views if name == "many-pictures" else buf.views,
            "accessors": buf.accessors,
        }
        write(HERE / f"{name}.gltf", json.dumps(document).encode())
    write(HERE / "picture.bin", bytes(buf.data))


def placed_gltf():
    """A mesh of 300 unlit red squares 4 units across, every one naming the
    same accessors, placed by 1000 nodes: three hundred thousand models
    from a file of a few kilobytes, more than its placing may grow to. The
    nodes are a chain, each the parent of the next, so a reader that
    walks them by recursing goes 1000 calls deep."""
    buf = Buffer()
    attributes, indices = square(buf, 2)
    count = 1000
    nodes = [{"mesh": 0, "children": [i + 1]} for i in range(count - 1)] + [{"mesh": 0}]
    nodes[0]["name"] = "placed"
    document = {
        "asset": {"version": "2.0", "generator": "features/quick3d/models/gen.py"},
        "extensionsUsed": ["KHR_materials_unlit"],
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": nodes,
        "meshes": [
            {"primitives": [{"attributes": attributes, "indices": indices, "material": 0}] * 300}
        ],
        "materials": [unlit("red", (1, 0, 0))],
        "buffers": embedded(buf),
        "bufferViews": buf.views,
        "accessors": buf.accessors,
    }
    write(HERE / "placed.gltf", json.dumps(document, separators=(",", ":")).encode())


def obj_files():
    """Wavefront OBJ files: text, so every number is what the file says."""
    # Illumination model 0 is a constant colour: what these scenarios read
    # is the file's colours, not a light's.
    write(
        HERE / "square.obj",
        b"""# One square 100 units across facing +Z, one polygon, red.
mtllib square.mtl
o square
v -50 -50 0
v 50 -50 0
v 50 50 0
v -50 50 0
usemtl red
f 1 2 3 4
""",
    )
    write(HERE / "square.mtl", b"newmtl red\nillum 0\nKd 1 0 0\n")
    write(
        HERE / "groups.obj",
        b"""# Two objects, each square 40 units across and 50 units from the
# origin, and each of its corners named from the end of the list.
mtllib groups.mtl
o left
v -70 -20 0
v -30 -20 0
v -30 20 0
v -70 20 0
usemtl green
f -4 -3 -2 -1
o right
v 30 -20 0
v 70 -20 0
v 70 20 0
v 30 20 0
usemtl blue
f -4 -3 -2 -1
""",
    )
    write(
        HERE / "groups.mtl",
        b"newmtl green\nillum 0\nKd 0 1 0\nnewmtl blue\nillum 0\nKd 0 0 1\n",
    )
    write(
        HERE / "picture.obj",
        b"""# A square 100 units across whose picture is its material's.
mtllib picture.mtl
o picture
v -50 -50 0
v 50 -50 0
v 50 50 0
v -50 50 0
vt 0 0
vt 1 0
vt 1 1
vt 0 1
vn 0 0 1
usemtl picture
f 1/1/1 2/2/1 3/3/1 4/4/1
""",
    )
    write(HERE / "picture.mtl", b"newmtl picture\nillum 0\nmap_Kd quadrants.png\n")
    side = 8
    red, green = (255, 0, 0, 255), (0, 255, 0, 255)
    blue, white = (0, 0, 255, 255), (255, 255, 255, 255)
    top = [red] * (side // 2) + [green] * (side // 2)
    bottom = [blue] * (side // 2) + [white] * (side // 2)
    write(HERE / "quadrants.png", png(side, side, [top] * (side // 2) + [bottom] * (side // 2)))


def mesh_file(path, rows, indices, subsets, attributes, stride, version=5, joints=0, targets=None, box=None):
    """A `.mesh` file: `rows` as one vertex buffer, `attributes` as (name,
    number kind, count, offset). Each subset is (first index, index count).
    The format goes on to the next multiple of four after each part, by four
    when it is at one already. `targets` is (layer names, target count, the
    layers' numbers), which only version 7 keeps where this writes them.
    `box` is the subsets' (least, most) corners."""
    body = bytearray()

    def align():
        body.extend(b"\0" * (4 - len(body) % 4))

    vertices = b"".join(rows)
    index_bytes = struct.pack("<%dH" % len(indices), *indices)
    body += struct.pack(
        "<14I",
        len(targets[0]) if targets else 0,  # target attributes
        len(attributes),
        stride,
        len(targets[2]) * 4 if targets else 0,  # target bytes
        len(vertices),
        3,  # 16 bit indices
        0,
        len(index_bytes),
        targets[1] if targets else 0,  # targets
        len(subsets),
        joints,
        0,
        7,  # triangles
        2,  # counter-clockwise is the front
    )
    for _, kind, count, offset in attributes:
        body += struct.pack("<4I", 0, kind, count, offset)
    align()
    for name, *_ in attributes:
        raw = name.encode() + b"\0"
        body += struct.pack("<I", len(raw)) + raw
        align()
    body += vertices
    align()
    body += index_bytes
    align()
    # Without one the box is left wide open: these are few corners. A file
    # whose shadow a scenario reads gives its own, as the box a directional
    # light fits its shadow map to would leave a square a texel of it.
    least, most = box or ((-1e4, -1e4, -1e4), (1e4, 1e4, 1e4))
    for first, count in subsets:
        body += struct.pack("<2I6f2I", count, first, *least, *most, 0, 0)
        body += struct.pack("<2I", 0, 0)  # the size of its light map
        if version >= 6:
            body += struct.pack("<I", 0)  # its levels of detail
    if targets:
        align()
        for _ in subsets:
            align()
        align()
        body += b"\0" * (len(targets[0]) * 16)
        align()
        for name in targets[0]:
            raw = name.encode() + b"\0"
            body += struct.pack("<I", len(raw)) + raw
            align()
        body += struct.pack("<%df" % len(targets[2]), *targets[2])
    out = struct.pack("<IHHI", 3365961549, version, 0, 0) + bytes(body)
    table = struct.pack("<QII", 0, 0, 0)  # where the file's one mesh starts
    write(path, out + table + struct.pack("<4I", 555777497, 0, 0, 1))


def square_rows(x0, x1, half):
    """A square in the XY plane facing +Z, as positions, normals and UVs."""
    corners = [(x0, -half), (x1, -half), (x1, half), (x0, half)]
    return [struct.pack("<8f", x, y, 0, 0, 0, 1, 0, 0) for x, y in corners]


def morph_mesh():
    """A square 100 units across with one target that moves every corner 100
    units right, in a texture of 2 by 2, which holds where each corner goes."""
    numbers = [n for x, y in [(-50, -50), (50, -50), (50, 50), (-50, 50)] for n in (x + 100.0, float(y), 0.0, 0.0)]
    mesh_file(
        HERE / "morph.mesh",
        square_rows(-50, 50, 50),
        [0, 1, 2, 0, 2, 3],
        [(0, 6)],
        [("attr_pos", 10, 3, 0), ("attr_norm", 10, 3, 12), ("attr_uv0", 10, 2, 24)],
        32,
        version=7,
        targets=(["attr_pos"], 1, numbers),
        box=((-50, -50, 0), (50, 50, 0)),
    )


def colored_mesh(name="colored.mesh", rgba=(1, 0, 0, 1)):
    """A square 100 units across, every corner of it `rgba` (red unless
    asked)."""
    rows = [r + struct.pack("<4f", *rgba) for r in square_rows(-50, 50, 50)]
    mesh_file(
        HERE / name,
        rows,
        [0, 1, 2, 0, 2, 3],
        [(0, 6)],
        [
            ("attr_pos", 10, 3, 0),
            ("attr_norm", 10, 3, 12),
            ("attr_uv0", 10, 2, 24),
            ("attr_color", 10, 4, 32),
        ],
        48,
    )


def two_squares_mesh():
    """Two subsets, each a square 40 units across: 40 left and 40 right of
    the origin."""
    rows = square_rows(-60, -20, 20) + square_rows(20, 60, 20)
    quad = [0, 1, 2, 0, 2, 3]
    attributes = [("attr_pos", 10, 3, 0), ("attr_norm", 10, 3, 12), ("attr_uv0", 10, 2, 24)]
    mesh_file(
        HERE / "two-squares.mesh",
        rows,
        quad + [i + 4 for i in quad],
        [(0, 6), (6, 6)],
        attributes,
        32,
    )


def overlapping_mesh():
    """One square 100 across, both of whose subsets name all six of its
    indices: no tool writes that, and a reader that made each subset its
    own copy could be made to hold the mesh once a subset."""
    rows = square_rows(-50, 50, 50)
    attributes = [("attr_pos", 10, 3, 0), ("attr_norm", 10, 3, 12), ("attr_uv0", 10, 2, 24)]
    mesh_file(HERE / "overlapping.mesh", rows, [0, 1, 2, 0, 2, 3], [(0, 6), (0, 6)], attributes, 32)


def pictured_mesh():
    """A square 100 across whose UVs start at its bottom left corner, as a
    mesh file's do: quadrants.png, read from them, is the right way up."""
    corners = [(-50, -50, 0, 0), (50, -50, 1, 0), (50, 50, 1, 1), (-50, 50, 0, 1)]
    rows = [struct.pack("<8f", x, y, 0, 0, 0, 1, u, v) for x, y, u, v in corners]
    attributes = [("attr_pos", 10, 3, 0), ("attr_norm", 10, 3, 12), ("attr_uv0", 10, 2, 24)]
    mesh_file(HERE / "pictured.mesh", rows, [0, 1, 2, 0, 2, 3], [(0, 6)], attributes, 32)


def cube_mesh():
    """A cube 100 long a side, centred, as `#Cube` is."""
    faces = [
        ((0, 0, 1), (1, 0, 0), (0, 1, 0)),
        ((0, 0, -1), (-1, 0, 0), (0, 1, 0)),
        ((1, 0, 0), (0, 0, -1), (0, 1, 0)),
        ((-1, 0, 0), (0, 0, 1), (0, 1, 0)),
        ((0, 1, 0), (1, 0, 0), (0, 0, -1)),
        ((0, -1, 0), (1, 0, 0), (0, 0, 1)),
    ]
    rows, indices = [], []
    for n, u, w in faces:
        first = len(rows)
        for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            p = [50 * (n[k] + a * u[k] + b * w[k]) for k in range(3)]
            rows.append(struct.pack("<8f", *p, *n, (a + 1) / 2, (b + 1) / 2))
        indices += [first, first + 1, first + 2, first, first + 2, first + 3]
    attributes = [("attr_pos", 10, 3, 0), ("attr_norm", 10, 3, 12), ("attr_uv0", 10, 2, 24)]
    mesh_file(HERE / "cube.mesh", rows, indices, [(0, len(indices))], attributes, 32)


def jointed_mesh():
    """One square 40 units across at the origin, all of it following joint 0,
    with joints kept as bytes."""
    rows = [r + bytes([0, 0, 0, 0]) + struct.pack("<4f", 1, 0, 0, 0) for r in square_rows(-20, 20, 20)]
    attributes = [
        ("attr_pos", 10, 3, 0),
        ("attr_norm", 10, 3, 12),
        ("attr_uv0", 10, 2, 24),
        ("attr_joints", 1, 4, 32),
        ("attr_weights", 10, 4, 36),
    ]
    mesh_file(HERE / "jointed.mesh", rows, [0, 1, 2, 0, 2, 3], [(0, 6)], attributes, 52, joints=1)


def specgloss_gltf():
    """A square 100 units across, lit, of KHR_materials_pbrSpecularGlossiness:
    no diffuse colour and a specular colour of linear 0.2158605, #808080 in
    sRGB, at a glossiness of 0.5."""
    buf = Buffer()
    attributes, indices = square(buf, 50)
    uri = "data:application/octet-stream;base64," + base64.b64encode(buf.data).decode()
    grey = 0.2158605
    document = {
        "asset": {"version": "2.0", "generator": "features/quick3d/models/gen.py"},
        "extensionsUsed": ["KHR_materials_pbrSpecularGlossiness"],
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "square", "mesh": 0}],
        "meshes": [{"primitives": [{"attributes": attributes, "indices": indices, "material": 0}]}],
        "materials": [
            {
                "name": "glossy",
                "extensions": {
                    "KHR_materials_pbrSpecularGlossiness": {
                        "diffuseFactor": [0.0, 0.0, 0.0, 1.0],
                        "specularFactor": [grey, grey, grey],
                        "glossinessFactor": 0.5,
                    }
                },
            }
        ],
        "buffers": [{"uri": uri, "byteLength": len(buf.data)}],
        "bufferViews": buf.views,
        "accessors": buf.accessors,
    }
    write(HERE / "specgloss.gltf", json.dumps(document, indent=1).encode())


if __name__ == "__main__":
    square_gltf()
    pair_gltf()
    checker_gltf()
    cube_glb()
    sphere_grid_glb()
    uv2_gltf()
    skin_gltf()
    morph_gltf()
    repeated_gltf()
    pictures_gltf()
    placed_gltf()
    obj_files()
    two_squares_mesh()
    overlapping_mesh()
    pictured_mesh()
    cube_mesh()
    morph_mesh()
    colored_mesh()
    colored_mesh("half-red.mesh", (0.5, 0, 0, 1))
    colored_mesh("half-red-green.mesh", (0.5, 1, 0, 1))
    jointed_mesh()
    specgloss_gltf()
