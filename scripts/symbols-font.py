#!/usr/bin/env python3
"""Writes crates/ljos_text/fonts/LjosSymbols-Regular.ttf, the bundled face
for the symbols a command UI writes that Liberation Sans lacks (⌘ ⌥ ⇧ ⌫ ✓ ▾
and their kind, issue #1186).

The outlines are taken from Noto Sans Symbols, Noto Sans Symbols 2 and Noto
Sans Math (SIL Open Font License 1.1, no Reserved Font Name), so the face
may be renamed and cut down; it carries the same licence
(fonts/LICENSE-LjosSymbols.txt). Only the outlines and advances are kept:
no hinting, no substitution, so the face is a few kilobytes and draws
exactly the characters it maps.

Its vertical metrics are Liberation Sans's, scaled to its em: a symbol set
in it never makes a line taller than the text around it.

    uvx --from fonttools==4.60.1 python -I scripts/symbols-font.py \
        <dir with the Noto files> crates/ljos_text/fonts/LjosSymbols-Regular.ttf
"""

import sys
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont

# The sources, in the order a character is looked for in them: Symbols 2
# first, so the key caps, marks and triangles are of one design.
SOURCES = [
    "NotoSansSymbols2-Regular.ttf",
    "NotoSansMath-Regular.ttf",
    "NotoSansSymbols-Regular.ttf",
]

# What a menu's shortcut column, a toolbar and a list write. Characters
# Liberation Sans has (the plain arrows, ‹ › • … ≡ × ▲ ▼) are left out:
# the face is a fallback and never asked for them.
CHARS = [
    # Keys.
    0x2318,  # ⌘ command
    0x2325,  # ⌥ option
    0x21E7,  # ⇧ shift
    0x2303,  # ⌃ control
    0x21EA,  # ⇪ caps lock
    0x21E5,  # ⇥ tab
    0x21E4,  # ⇤ back tab
    0x23CE,  # ⏎ return
    0x21A9,  # ↩ return
    0x21B5,  # ↵ enter
    0x232B,  # ⌫ delete
    0x2326,  # ⌦ forward delete
    0x2327,  # ⌧ clear
    0x238B,  # ⎋ escape
    0x21DE,  # ⇞ page up
    0x21DF,  # ⇟ page down
    0x23CF,  # ⏏ eject
    0x2324,  # ⌤ enter
    0x2315,  # ⌕ search
    0x2423,  # ␣ space
    0x2196,  # ↖ home
    0x2197,  # ↗
    0x2198,  # ↘ end
    0x2199,  # ↙
    # Marks.
    0x2713,  # ✓
    0x2714,  # ✔
    0x2715,  # ✕
    0x2716,  # ✖
    0x2717,  # ✗
    0x2718,  # ✘
    # Disclosure triangles, menus, ratings.
    0x25B4,  # ▴
    0x25B5,  # ▵
    0x25B6,  # ▶
    0x25B8,  # ▸
    0x25B9,  # ▹
    0x25BE,  # ▾
    0x25BF,  # ▿
    0x25C0,  # ◀
    0x25C2,  # ◂
    0x25C3,  # ◃
    0x2630,  # ☰
    0x22EE,  # ⋮
    0x22EF,  # ⋯
    0x2605,  # ★
    0x2606,  # ☆
]

FAMILY = "Ljos Symbols"
# Liberation Sans: unitsPerEm 2048, ascent 1854, descent 434, line gap 67.
EM = 1000
ASCENT = round(1854 * EM / 2048)
DESCENT = round(434 * EM / 2048)
LINE_GAP = round(67 * EM / 2048)


def main(src_dir: str, out: str) -> None:
    fonts = [TTFont(Path(src_dir) / name) for name in SOURCES]
    for font in fonts:
        assert font["head"].unitsPerEm == EM, font.reader.file.name
    glyphs = {".notdef": TTGlyphPen(None).glyph()}
    metrics = {".notdef": (EM // 2, 0)}
    cmap = {}
    for c in CHARS:
        font = next((f for f in fonts if c in f.getBestCmap()), None)
        if font is None:
            sys.exit(f"no source has U+{c:04X}")
        name = f"uni{c:04X}"
        source = font.getGlyphSet()
        recorded = DecomposingRecordingPen(source)
        source[font.getBestCmap()[c]].draw(recorded)
        pen = TTGlyphPen(None)
        recorded.replay(pen)
        glyphs[name] = pen.glyph()
        advance = font["hmtx"][font.getBestCmap()[c]][0]
        metrics[name] = (advance, 0)
        cmap[c] = name

    fb = FontBuilder(EM, isTTF=True)
    fb.setupGlyphOrder(list(glyphs))
    fb.setupCharacterMap(cmap)
    fb.setupGlyf(glyphs)
    glyf = fb.font["glyf"]
    fb.setupHorizontalMetrics(
        {n: (adv, glyf[n].xMin if hasattr(glyf[n], "xMin") else 0) for n, (adv, _) in metrics.items()}
    )
    fb.setupHorizontalHeader(ascent=ASCENT, descent=-DESCENT, lineGap=LINE_GAP)
    fb.setupNameTable(
        {
            "copyright": "Copyright 2022 The Noto Project Authors "
            "(https://github.com/notofonts/symbols, https://github.com/notofonts/math)",
            "familyName": FAMILY,
            "styleName": "Regular",
            "uniqueFontIdentifier": "LjosSymbols-Regular",
            "fullName": f"{FAMILY} Regular",
            "psName": "LjosSymbols-Regular",
            "version": "Version 1.000",
            "licenseDescription": "This Font Software is licensed under the SIL Open Font "
            "License, Version 1.1. This license is available with a FAQ at: "
            "https://openfontlicense.org",
            "licenseInfoURL": "https://openfontlicense.org",
        }
    )
    fb.setupOS2(
        sTypoAscender=ASCENT,
        sTypoDescender=-DESCENT,
        sTypoLineGap=LINE_GAP,
        usWinAscent=ASCENT,
        usWinDescent=DESCENT,
        fsSelection=0x40 | 0x80,  # REGULAR, USE_TYPO_METRICS
        usWeightClass=400,
        version=4,
    )
    fb.setupPost()
    fb.font["head"].fontRevision = 1.0
    fb.save(out)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2])
