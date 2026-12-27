#!/usr/bin/env python3
"""Writes LjosSymbolsTest-Regular.ttf: a font of two private-use symbols.

Fallback by coverage needs a font that has characters no other font has, so
a scenario can tell which font a character was set in. No installed font has
U+F8F0 or U+10FFF0; this one has both, each with an advance of its own
(600 and 700 units of 1000), and nothing else but .notdef.

Also writes LjosAlternateTest-Regular.ttf, the same characters at 500 units
each in family "Ljos Alternate Test", whose name comes first: with both
fonts, a character either has is set in it.

Also writes LjosTrackTest-Regular.ttf, the same glyphs in family "Ljos Track
Test" with an AAT tracking table ('trak', and the 'STAT' table that marks a
font whose tracking a shaper applies, as San Francisco has): 100 units of
1000 more between characters at 12 points, 100 fewer at 24, interpolated
between.

Also writes LjosEvenTest-Regular.ttf, the same characters in family "Ljos
Even Test" at 600 and 601 units: a monospace face with one character a unit
off, as some hand-tuned and patched monospace fonts have. fontconfig still
calls it monospace, and Qt fixed-pitch.

Also writes LjosLetterTest-Regular.ttf, the same characters and an "x" of
600 units in family "Ljos Letter Test": a font of letters, for what is
measured by them.

Also writes LjosTallTest-Regular.ttf, the same characters in family "Ljos
Tall Test" with an ascent of 2000 units and a descent of 1000: a font without
letters whose lines are taller than those of any font a letter falls back to.

Run it from this directory: `python3 make-symbols-test.py`. Only the standard
library is used, so the file can be made again anywhere.
"""

import struct

UPM = 1000
# (code point, advance, outline): a box and a triangle.
GLYPHS = [
    (0xF8F0, 600, [(50, 0), (550, 0), (550, 700), (50, 700)]),
    (0x10FFF0, 700, [(50, 0), (650, 350), (50, 700)]),
]
LETTER_X = (0x78, 600, [(50, 0), (550, 0), (550, 480), (50, 480)])
NOTDEF_ADVANCE = 500


def checksum(data: bytes) -> int:
    data += b"\0" * (-len(data) % 4)
    return sum(struct.unpack(f">{len(data) // 4}I", data)) & 0xFFFFFFFF


def glyph(points):
    xs = [p[0] for p in points]
    ys = [p[1] for p in points]
    out = struct.pack(">hhhhh", 1, min(xs), min(ys), max(xs), max(ys))
    out += struct.pack(">H", len(points) - 1)  # end point of the one contour
    out += struct.pack(">H", 0)  # no instructions
    out += bytes([0x01] * len(points))  # every point on the curve, long x and y
    x = y = 0
    dx = b""
    dy = b""
    for px, py in points:
        dx += struct.pack(">h", px - x)
        dy += struct.pack(">h", py - y)
        x, y = px, py
    out += dx + dy
    out += b"\0" * (-len(out) % 4)
    return out


# (point size, units added after each character) of the tracking table.
TRACKING = [(12, 100), (24, -100)]


def fixed(value: float) -> bytes:
    return struct.pack(">i", round(value * 65536))


def trak_table():
    # One horizontal track, the normal one (0), no vertical.
    sizes = len(TRACKING)
    header = 12
    track_data = 8
    entry = 8
    size_table = track_data + entry
    values = size_table + 4 * sizes
    out = fixed(1.0) + struct.pack(">HHHH", 0, header, 0, 0)
    out += struct.pack(">HHI", 1, sizes, header + size_table)
    out += fixed(0.0) + struct.pack(">HH", 256, header + values)
    out += b"".join(fixed(size) for size, _ in TRACKING)
    out += b"".join(struct.pack(">h", units) for _, units in TRACKING)
    return out


def stat_table():
    # Version 1.1 with no axes and no axis values.
    return struct.pack(">HHHHIHIH", 1, 1, 8, 0, 0, 0, 0, 2)


def name_table(family):
    records = {
        1: family,
        2: "Regular",
        3: family + " Regular",
        4: family + " Regular",
        5: "Version 1.0",
        6: family.replace(" ", "") + "-Regular",
    }
    strings = b""
    entries = b""
    for name_id, text in records.items():
        data = text.encode("utf-16-be")
        entries += struct.pack(">HHHHHH", 3, 1, 0x409, name_id, len(data), len(strings))
        strings += data
    count = len(records)
    return struct.pack(">HHH", 0, count, 6 + 12 * count) + entries + strings


def cmap_table(glyphs):
    # Format 4 for the BMP characters, format 12 for every character.
    bmp = [(c, i + 1) for i, (c, _, _) in enumerate(glyphs) if c <= 0xFFFF]
    segs = [(c, c, gid - c) for c, gid in bmp] + [(0xFFFF, 0xFFFF, 1)]
    n = len(segs)
    search = 2 ** (n.bit_length() - 1)
    f4 = struct.pack(">HHH", 4, 0, 0)  # length filled below
    f4 += struct.pack(">HHHH", n * 2, search * 2, search.bit_length() - 1, n * 2 - search * 2)
    f4 += b"".join(struct.pack(">H", e) for _, e, _ in segs)
    f4 += struct.pack(">H", 0)
    f4 += b"".join(struct.pack(">H", s) for s, _, _ in segs)
    f4 += b"".join(struct.pack(">H", d & 0xFFFF) for _, _, d in segs)
    f4 += b"".join(struct.pack(">H", 0) for _ in segs)
    f4 = f4[:2] + struct.pack(">H", len(f4)) + f4[4:]
    groups = [(c, c, i + 1) for i, (c, _, _) in enumerate(glyphs)]
    f12 = struct.pack(">HHIII", 12, 0, 16 + 12 * len(groups), 0, len(groups))
    f12 += b"".join(struct.pack(">III", *g) for g in groups)
    header = struct.pack(">HH", 0, 2)
    off4 = 4 + 8 * 2
    off12 = off4 + len(f4)
    header += struct.pack(">HHI", 3, 1, off4) + struct.pack(">HHI", 3, 10, off12)
    return header + f4 + f12


def build(
    family,
    advance=None,
    tracked=False,
    advances=None,
    glyphs=GLYPHS,
    ascent=800,
    descent=200,
) -> bytes:
    # `glyphs` in the order of their code points.
    glyf = b""
    loca = [0]
    outlines = [None] + [g[2] for g in glyphs]
    for points in outlines:
        if points:
            glyf += glyph(points)
        loca.append(len(glyf))
    advances = [NOTDEF_ADVANCE] + (advances or [advance or g[1] for g in glyphs])
    all_points = [p for g in glyphs for p in g[2]]
    x_min = min(p[0] for p in all_points)
    x_max = max(p[0] for p in all_points)
    y_max = max(p[1] for p in all_points)
    num = len(advances)

    tables = {}
    tables[b"head"] = struct.pack(
        ">IIIIHHqqhhhhHHhhh",
        0x00010000, 0x00010000, 0, 0x5F0F3CF5, 0x000B, UPM, 0, 0,
        x_min, 0, x_max, y_max, 0, 8, 2, 1, 0,
    )
    tables[b"hhea"] = struct.pack(
        ">IhhhHhhhhhhhhhhhH",
        0x00010000, ascent, -descent, 0, max(advances), 0, 0, x_max,
        1, 0, 0, 0, 0, 0, 0, 0, num,
    )
    tables[b"maxp"] = struct.pack(
        ">IHHHHHHHHHHHHHH", 0x00010000, num, 4, 1, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0,
    )
    tables[b"hmtx"] = b"".join(struct.pack(">Hh", a, 0) for a in advances)
    tables[b"loca"] = b"".join(struct.pack(">I", o) for o in loca)
    tables[b"glyf"] = glyf
    tables[b"cmap"] = cmap_table(glyphs)
    tables[b"name"] = name_table(family)
    if tracked:
        tables[b"trak"] = trak_table()
        tables[b"STAT"] = stat_table()
    tables[b"post"] = struct.pack(">IIhhIIIII", 0x00030000, 0, -100, 50, 0, 0, 0, 0, 0)
    tables[b"OS/2"] = struct.pack(
        ">HhHHHhhhhhhhhhhh10sIIII4sHHHhhhHHII",
        4, 600, 400, 5, 0, 650, 700, 0, 140, 650, 700, 0, 480, 50, 250, 0,
        b"\0" * 10, 0, 1 << 28, 0, 0, b"LJOS", 0x40,
        glyphs[0][0], 0xFFFF, ascent, -descent, 0, ascent, descent, 1, 0,
    )
    tables[b"OS/2"] += struct.pack(">hhHHH", 500, 700, 0, 0x20, 0)

    tags = sorted(tables)
    n = len(tags)
    search = 2 ** (n.bit_length() - 1)
    out = struct.pack(">IHHHH", 0x00010000, n, search * 16, search.bit_length() - 1, n * 16 - search * 16)
    offset = 12 + 16 * n
    directory = b""
    body = b""
    for tag in tags:
        data = tables[tag]
        directory += struct.pack(">4sIII", tag, checksum(data), offset + len(body), len(data))
        body += data + b"\0" * (-len(data) % 4)
    font = bytearray(out + directory + body)
    head_at = offset + sum(len(tables[t]) + (-len(tables[t]) % 4) for t in tags[: tags.index(b"head")])
    adjust = (0xB1B0AFBA - checksum(bytes(font))) & 0xFFFFFFFF
    font[head_at + 8 : head_at + 12] = struct.pack(">I", adjust)
    return bytes(font)


if __name__ == "__main__":
    with open("LjosSymbolsTest-Regular.ttf", "wb") as f:
        f.write(build("Ljos Symbols Test"))
    with open("LjosAlternateTest-Regular.ttf", "wb") as f:
        f.write(build("Ljos Alternate Test", advance=500))
    with open("LjosTrackTest-Regular.ttf", "wb") as f:
        f.write(build("Ljos Track Test", tracked=True))
    with open("LjosEvenTest-Regular.ttf", "wb") as f:
        f.write(build("Ljos Even Test", advances=[600, 601]))
    with open("LjosLetterTest-Regular.ttf", "wb") as f:
        f.write(build("Ljos Letter Test", glyphs=[LETTER_X, *GLYPHS]))
    with open("LjosTallTest-Regular.ttf", "wb") as f:
        f.write(build("Ljos Tall Test", advances=[600, 601], ascent=2000, descent=1000))
