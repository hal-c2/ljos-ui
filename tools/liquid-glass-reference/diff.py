#!/usr/bin/env python3
# Sources:
#   docs/research/liquid-glass.md §5 (the tier numbers) and §10 (the 14 unknowns);
#   scenes.json (the geometry of every scene, shared with the Swift app and the QML);
#   CIE 1976 L*a*b* (ΔE*ab) and sRGB's transfer function (IEC 61966-2-1), both public;
#   the Fourier series of a square wave, for the stripes' blur measure.
# No Apple or Qt code is read here: this only looks at two directories of PNGs.
"""Compares Apple's Liquid Glass pictures with Ljós's, scene by scene.

    diff.py APPLE_DIR LJOS_DIR [--out DIR] [--md FILE] [--scenes scenes.json] [--only NAME ...]

Both directories hold `<scene>-<appearance>.png` (run.sh makes them). Writes, under
--out, one `<scene>-<appearance>.diff.png` per pair (Apple | Ljós | |ΔE|·8), which a
later run passes over even when --out is one of the two directories, and
prints a Markdown report: ΔE inside and outside the glass, then a table of
measurements for the open unknowns of docs/research/liquid-glass.md §10.

Needs Python 3 and Pillow. DECISIONS: CIE76 ΔE, not CIEDE2000: it is the plain
distance in L*a*b*, a pure-Python loop stays fast, and every number is read
against the other app's picture, never against a threshold. Luminance is Y' =
0.299 R + 0.587 G + 0.114 B (as ljos_render's backdrop.rs does) of the sRGB
values. Pictures are resampled to logical pixels with a box filter, which is
exact for Apple's 2x pictures, so a 4 px stripe is 4 samples in both.
"""

from __future__ import annotations

import argparse
import json
import math
import re
import sys
from pathlib import Path

try:
    from PIL import Image
except ImportError:  # the pairing, and its test, need no pictures read
    Image = None

HERE = Path(__file__).resolve().parent
# Resolved only with Pillow there, so the module imports without it.
BOX = getattr(getattr(Image, "Resampling", Image), "BOX") if Image else None

# A 0..255 square wave of period 8 has this fundamental amplitude (4/π · 127.5).
STRIPE_PERIOD = 8
STRIPE_FUND = 4 / math.pi * 127.5
STRIPE_MEAN = 127.5


# --- pictures -----------------------------------------------------------------


class Img:
    """A picture at logical pixels."""

    def __init__(self, path: Path, size: tuple[int, int]):
        im = Image.open(path).convert("RGB")
        self.native = im.size
        self.scale = im.size[0] / size[0]
        if im.size != tuple(size):
            im = im.resize(tuple(size), BOX)
        self.im = im
        self.w, self.h = im.size
        self.px = im.load()

    def lum(self, x: int, y: int) -> float:
        r, g, b = self.px[x, y]
        return 0.299 * r + 0.587 * g + 0.114 * b

    def rect_mean(self, x0: int, y0: int, x1: int, y1: int) -> tuple[float, float, float]:
        n = max(1, (x1 - x0) * (y1 - y0))
        sr = sg = sb = 0
        for y in range(y0, y1):
            for x in range(x0, x1):
                r, g, b = self.px[x, y]
                sr += r
                sg += g
                sb += b
        return sr / n, sg / n, sb / n

    def column_profile(self, x0: int, x1: int, y0: int, y1: int, channel: int | None = None) -> list[float]:
        """The mean over rows y0..y1 of each column x0..x1 (luminance or one channel)."""
        out = []
        for x in range(x0, x1):
            if channel is None:
                out.append(sum(self.lum(x, y) for y in range(y0, y1)) / (y1 - y0))
            else:
                out.append(sum(self.px[x, y][channel] for y in range(y0, y1)) / (y1 - y0))
        return out


_LIN = [
    (c / 255) / 12.92 if c / 255 <= 0.04045 else (((c / 255) + 0.055) / 1.055) ** 2.4
    for c in range(256)
]
_LAB_CACHE: dict[tuple[int, int, int], tuple[float, float, float]] = {}


def lab(rgb: tuple[int, int, int]) -> tuple[float, float, float]:
    hit = _LAB_CACHE.get(rgb)
    if hit is not None:
        return hit
    r, g, b = (_LIN[c] for c in rgb)
    x = (0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047
    y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b
    z = (0.0193339 * r + 0.1191920 * g + 0.9503041 * b) / 1.08883

    def f(t: float) -> float:
        return t ** (1 / 3) if t > 216 / 24389 else (24389 / 27 * t + 16) / 116

    fx, fy, fz = f(x), f(y), f(z)
    out = (116 * fy - 16, 500 * (fx - fy), 200 * (fy - fz))
    _LAB_CACHE[rgb] = out
    return out


def delta_e(a: tuple[int, int, int], b: tuple[int, int, int]) -> float:
    if a == b:
        return 0.0
    la, lb = lab(a), lab(b)
    return math.sqrt(sum((p - q) ** 2 for p, q in zip(la, lb)))


def in_rrect(px: float, py: float, rect: list[int], radius: float) -> bool:
    x, y, w, h = rect
    if px < x or py < y or px >= x + w or py >= y + h:
        return False
    r = min(radius, w / 2, h / 2)
    cx = min(max(px, x + r), x + w - r)
    cy = min(max(py, y + r), y + h - r)
    return (px - cx) ** 2 + (py - cy) ** 2 <= r * r


# --- scene geometry -----------------------------------------------------------


def regions_of(scene: dict) -> list[dict]:
    """The glass shapes of a scene, the ramp's grid expanded."""
    regions = list(scene.get("regions", []))
    grid = scene.get("grid")
    if grid:
        for row in grid["rows"]:
            for i in range(row["count"]):
                regions.append({
                    "name": f"ramp{len(regions)}",
                    "rect": [row["x0"] + row["pitch"] * i, row["y"], grid["w"], grid["h"]],
                    "radius": grid["radius"],
                    "ramp": True,
                })
    return regions


def region_mask(scene: dict, size: tuple[int, int]) -> list[list[int]]:
    """For every pixel, the index of the region it is inside, or -1."""
    regions = regions_of(scene)
    mask = [[-1] * size[0] for _ in range(size[1])]
    for i, reg in enumerate(regions):
        x, y, w, h = reg["rect"]
        for yy in range(max(0, y), min(size[1], y + h)):
            for xx in range(max(0, x), min(size[0], x + w)):
                if in_rrect(xx + 0.5, yy + 0.5, reg["rect"], reg["radius"]):
                    mask[yy][xx] = i
    return mask


# --- ΔE and the diff picture --------------------------------------------------


def compare(a: Img, b: Img, scene: dict, diff_path: Path | None) -> dict:
    mask = region_mask(scene, (a.w, a.h))
    n_regions = len(regions_of(scene))
    sums = {"in": [0.0, 0.0, 0], "out": [0.0, 0.0, 0]}  # total, max, count
    per_region = [[0.0, 0.0, 0] for _ in range(n_regions)]
    diff = Image.new("RGB", (a.w, a.h))
    dpx = diff.load()
    for y in range(a.h):
        for x in range(a.w):
            d = delta_e(a.px[x, y], b.px[x, y])
            dpx[x, y] = (min(255, int(d * 8)),) * 3
            k = mask[y][x]
            bucket = sums["out"] if k < 0 else sums["in"]
            bucket[0] += d
            bucket[1] = max(bucket[1], d)
            bucket[2] += 1
            if k >= 0:
                r = per_region[k]
                r[0] += d
                r[1] = max(r[1], d)
                r[2] += 1
    if diff_path is not None:
        sheet = Image.new("RGB", (a.w * 3, a.h))
        sheet.paste(a.im, (0, 0))
        sheet.paste(b.im, (a.w, 0))
        sheet.paste(diff, (a.w * 2, 0))
        sheet.save(diff_path)

    def pack(t):
        return {"mean": t[0] / t[2] if t[2] else None, "max": t[1] if t[2] else None, "n": t[2]}

    regions = regions_of(scene)
    return {
        "inside": pack(sums["in"]),
        "outside": pack(sums["out"]),
        "regions": {regions[i]["name"]: pack(per_region[i]) for i in range(n_regions) if not regions[i].get("ramp")},
    }


# --- measurements -------------------------------------------------------------


def stripes_fundamental(img: Img, x0: int, y0: int, x1: int, y1: int) -> dict:
    """The stripe contrast left after the glass, as the fraction of the original.

    Looks at the period-8 Fourier component of the row-averaged luminance over a
    whole number of periods. For a gaussian of σ it is exp(-2π²σ²/8²), so
    σ = sqrt(-ln r · 64 / 2π²). Fill and lensing also shrink it: the σ is an
    upper-bound-style "effective" figure, to be read against the other app's.
    """
    n = ((x1 - x0) // STRIPE_PERIOD) * STRIPE_PERIOD
    x1 = x0 + n
    prof = img.column_profile(x0, x1, y0, y1)

    def amp(k: int) -> float:
        ar = sum(v * math.cos(2 * math.pi * k * i / STRIPE_PERIOD) for i, v in enumerate(prof))
        ai = sum(v * math.sin(2 * math.pi * k * i / STRIPE_PERIOD) for i, v in enumerate(prof))
        return 2 * math.hypot(ar, ai) / n

    r1 = amp(1) / STRIPE_FUND
    r3 = amp(3) / (STRIPE_FUND / 3)
    mean = sum(prof) / n
    if r1 >= 1:
        sigma = 0.0
        floor = False
    elif r1 < 0.005:
        sigma = math.sqrt(-math.log(0.005) * STRIPE_PERIOD ** 2 / (2 * math.pi ** 2))
        floor = True  # the stripes are gone: σ is at least this
    else:
        sigma = math.sqrt(-math.log(r1) * STRIPE_PERIOD ** 2 / (2 * math.pi ** 2))
        floor = False
    # A gaussian blur predicts the third harmonic at r1**9 of itself; a box or a
    # fast-falling kernel does not. Only meaningful while the third is above noise.
    gauss_r3 = r1 ** 9
    return {
        "ratio": r1,
        "sigma": sigma,
        "sigma_is_floor": floor,
        "r3": r3,
        "gauss_r3": gauss_r3,
        "mean_luma": mean,
    }


def inner_box(rect: list[int]) -> tuple[int, int, int, int]:
    x, y, w, h = rect
    ix, iy = min(20, w // 5), min(20, h // 4)
    return x + ix, y + iy, x + w - ix, y + h - iy


def shadow_rings(img: Img, rect: list[int]) -> list[float]:
    """Mean luminance minus the stripes' own 127.5, in three 8 px bands left of the shape.

    Eight columns of the stripes always hold four white and four black, so a
    band reads 0 where nothing darkens the picture; a shadow makes it negative.
    Read on the middle third of the rows, away from the corners.
    """
    x, y, w, h = rect
    y0, y1 = y + h // 3, y + 2 * h // 3
    out = []
    for k in range(3):
        xs1 = x - 8 * k
        xs0 = xs1 - 8
        if xs0 < 0:
            out.append(float("nan"))
            continue
        prof = img.column_profile(xs0, xs1, y0, y1)
        out.append(sum(prof) / len(prof) - STRIPE_MEAN)
    return out


def measure_stripes_like(img: Img, scene: dict) -> dict:
    out = {}
    for reg in scene["regions"]:
        x0, y0, x1, y1 = inner_box(reg["rect"])
        f = stripes_fundamental(img, x0, y0, x1, y1)
        r, g, b = img.rect_mean(x0, y0, x1, y1)
        rings = shadow_rings(img, reg["rect"])
        name = reg["name"]
        out[f"{name}: stripe contrast kept"] = (f["ratio"], "§10.1")
        out[f"{name}: effective blur σ px"] = (f["sigma"], "§10.1", f["sigma_is_floor"])
        if f["ratio"] > 0.7:
            out[f"{name}: 3rd harmonic / gaussian's prediction"] = (
                (f["r3"] / f["gauss_r3"]) if f["gauss_r3"] > 1e-9 else float("nan"),
                "§10.1: about 1 means gaussian",
            )
        out[f"{name}: mean luminance inside"] = (f["mean_luma"], "§10.5, §10.6")
        out[f"{name}: mean RGB inside"] = ((r, g, b), "§10.5, §10.10")
        out[f"{name}: darkening 1-8 px outside the left edge"] = (rings[0], "§10.8")
        out[f"{name}: darkening 9-16 px"] = (rings[1], "§10.8")
        out[f"{name}: darkening 17-24 px"] = (rings[2], "§10.8")
    return out


def measure_edge(img: Img, scene: dict) -> dict:
    reg = scene["regions"][0]
    x, y, w, h = reg["rect"]
    ya, yb = y + 35, y + h - 35  # clear of the corner arcs
    base_x0, base_x1 = x + w // 2 - 20, x + w // 2 + 20
    out = {}
    lum = img.column_profile(x, x + 60, ya, yb)
    baseline = sum(img.column_profile(base_x0, base_x1, ya, yb)) / (base_x1 - base_x0)
    delta = [v - baseline for v in lum]
    peak = max(delta)
    peak_at = delta.index(peak)
    thr = max(3.0, 0.1 * peak) if peak > 0 else 3.0
    reach = 0
    for i, d in enumerate(delta):
        if d > thr:
            reach = i + 1
    out["lens reach px (light above 10 % of the peak)"] = (reach if peak > 3 else 0, "§10.2")
    out["peak lift over the middle, levels"] = (peak, "§10.2")
    out["peak at px inside the edge"] = (peak_at, "§10.2")
    # Dispersion: do red and blue lift at different depths?
    cent = {}
    for c, nm in ((0, "R"), (2, "B")):
        prof = img.column_profile(x, x + 60, ya, yb, c)
        base = sum(img.column_profile(base_x0, base_x1, ya, yb, c)) / (base_x1 - base_x0)
        wts = [max(0.0, v - base) for v in prof]
        s = sum(wts)
        cent[nm] = sum(i * wv for i, wv in enumerate(wts)) / s if s > 0 else float("nan")
    out["R minus B lift centroid px (dispersion)"] = (cent["R"] - cent["B"], "§10.3: 0 means none")
    out["mean luminance in the middle"] = (baseline, "§10.5")
    r, g, b = img.rect_mean(base_x0, ya, base_x1, yb)
    out["mean RGB in the middle"] = ((r, g, b), "§10.5")
    return out


def hex_rgb(h: str) -> tuple[int, int, int]:
    v = int(h, 16)
    return (v >> 16) & 255, (v >> 8) & 255, v & 255


def chroma(c) -> float:
    return max(c) - min(c)


def ramp_points(img: Img, scene: dict) -> list[dict]:
    """For every capsule: the grey beneath, the glass's own grey, and whether its label is dark."""
    grid = scene["grid"]
    pts = []
    for row in grid["rows"]:
        for i in range(row["count"]):
            x = row["x0"] + row["pitch"] * i
            y = row["y"]
            centre = x + grid["w"] / 2
            under = round(centre * 255 / 399)
            lums = [
                img.lum(xx, yy)
                for yy in range(y + 3, y + grid["h"] - 3)
                for xx in range(x + 3, x + grid["w"] - 3)
            ]
            s = sorted(lums)
            med = s[len(s) // 2]
            dark_dev, light_dev = med - s[0], s[-1] - med
            label = None
            if max(dark_dev, light_dev) >= 20:
                label = "dark" if dark_dev > light_dev else "light"
            body = [v for v in lums if abs(v - med) < 25] or lums
            pts.append({"under": under, "out": sum(body) / len(body), "label": label})
    pts.sort(key=lambda p: p["under"])
    return pts


def fit(pts: list[dict]) -> tuple[float, float, float]:
    """Least squares out = gain * under + offset; returns gain, offset, rms residual."""
    n = len(pts)
    sx = sum(p["under"] for p in pts)
    sy = sum(p["out"] for p in pts)
    sxx = sum(p["under"] ** 2 for p in pts)
    sxy = sum(p["under"] * p["out"] for p in pts)
    den = n * sxx - sx * sx
    gain = (n * sxy - sx * sy) / den if den else float("nan")
    off = (sy - gain * sx) / n
    rms = math.sqrt(sum((p["out"] - (gain * p["under"] + off)) ** 2 for p in pts) / n)
    return gain, off, rms


def measure_ramp(img: Img, scene: dict) -> dict:
    pts = ramp_points(img, scene)
    gain, off, rms = fit(pts)
    out = {
        "glass grey = gain · beneath + offset: gain": (gain, "§10.5, §10.6"),
        "… offset (levels; brightness and fill)": (off, "§10.5, §10.6"),
        "… rms residual (levels)": (rms, "how straight the line is"),
    }
    labels = [p for p in pts if p["label"] is not None]
    flips = [(a, b) for a, b in zip(labels, labels[1:]) if a["label"] != b["label"]]
    if not labels:
        out["label flip (grey beneath)"] = ("no label found", "§10.7")
    elif not flips:
        out["label flip (grey beneath)"] = (f"never: all {labels[0]['label']}", "§10.7")
    else:
        a, b = flips[0]
        text = f"{(a['under'] + b['under']) / 2:.0f} (between {a['under']} and {b['under']}; {a['label']} text below, {b['label']} above)"
        if len(flips) > 1:
            text += f"; {len(flips)} flips in all: not a clean threshold"
        out["label flip (grey beneath)"] = (text, "§10.7: hysteresis needs a person, README step 6")
    return out


def measure_colors(img: Img, scene: dict, gain: float | None) -> dict:
    bars = [hex_rgb(h) for h in scene["bars"]]
    bw = img.w / len(bars)
    reg = scene["regions"][0]
    x, y, w, h = reg["rect"]
    ratios = []
    for i, under in enumerate(bars):
        cx = (i + 0.5) * bw
        if not (x + 15 < cx < x + w - 15):
            continue
        r, g, b = img.rect_mean(int(cx) - 10, y + h // 2 - 20, int(cx) + 10, y + h // 2 + 20)
        ratios.append(chroma((r, g, b)) / chroma(under))
    if not ratios:
        return {}
    mean = sum(ratios) / len(ratios)
    out = {"chroma kept (glass / beneath), bars inside": (mean, "§10.6 (fill also lowers it)")}
    if gain:
        out["chroma / the ramp's gain: the saturation"] = (mean / gain, "§10.6: update §5 'Saturation'")
    return out


def measure_container(img: Img, scene: dict) -> dict:
    out = {}
    ratios = {}
    for pair in scene["pairs"]:
        y, h = pair["y"], pair["h"]
        gx0, gx1 = pair["gap"]
        cols = list(range(gx0 + 2, gx1 - 2))  # clear of the capsules' own rims
        rows_changed = 0
        dev_sum = 0.0
        for yy in range(y, y + h):
            dev = sum(abs(img.lum(xx, yy) - (255 if xx % 8 < 4 else 0)) for xx in cols) / len(cols)
            dev_sum += dev
            if dev > 40:
                rows_changed += 1
        ratio = rows_changed / h
        ratios[pair["name"]] = ratio
        verdict = "bridged" if ratio > 0.7 else "not bridged" if ratio < 0.2 else "partly bridged"
        out[f"{pair['name']}: share of the gap's height that is glass"] = (ratio, "§10.9")
        out[f"{pair['name']}: gap mean change from the stripes"] = (dev_sum / h, "§10.9")
        out[f"{pair['name']}: verdict"] = (verdict, "§10.9")
        # The neck: how thick is the glass at the gap's middle column, top to bottom.
        mid = (gx0 + gx1) // 2
        col = [abs(img.lum(mid, yy) - (255 if mid % 8 < 4 else 0)) > 40 for yy in range(y - 6, y + h + 6)]
        out[f"{pair['name']}: glass rows at the gap's middle column (of {h})"] = (sum(col), "§10.9")
    return out


def measure_sizes_note(img: Img, scene: dict) -> dict:
    # Same as stripes: the three tiers are regions. The small tier's lens zone covers
    # its whole height, so its σ reads high; say so in the table.
    return measure_stripes_like(img, scene)


def _rgb(c) -> tuple[int, int, int]:
    return tuple(round(v) for v in c)


def is_close_red(c) -> bool:
    """The traffic light's red (#ff5f57), not the backdrop's first bar (#cc6666).

    DECISION: told apart by colour, not by where the button sits: the button's
    inset is one of the things this scene measures, so a mask placed around the
    expected inset would hide the very move it is meant to report. The bar's red
    stops at r 204 with r − g at 102; glass that lightens it raises g and b with
    r, so it cannot clear both r > 220 and a 120 lead over g and b, which the
    traffic light's red (r − g 160) does with room to spare."""
    r, g, b = c[:3]
    return r > 220 and r - g > 120 and r - b > 120


def measure_sidebar(img: Img, scene: dict) -> dict:
    """The split view's chrome, read off the window as the screen showed it.

    The sidebar ends where the canvas's colour, walked leftward along a row
    below the sidebar's rows, stops; its last column is the hairline if it has
    one. The toolbar band's bottom is the lowest row in the top half of the
    detail column that is not the canvas's colour: the line under the band, or
    the band's own colour. The close button is the red near the window's top
    left, its centre the mean of its pixels' centres. ΔE under 1.5 counts as the same colour."""
    row = int(img.h * 0.75)
    canvas = img.px[img.w - 20, row]
    x = img.w - 20
    while x > 1 and delta_e(img.px[x - 1, row], canvas) < 1.5:
        x -= 1
    width = x
    y0, y1 = int(img.h * 0.6), int(img.h * 0.95)
    x0, x1 = 8, max(9, width - 8)
    tint = img.rect_mean(x0, y0, x1, y1)
    cols = [_rgb(img.rect_mean(c, y0, c + 1, y1)) for c in range(x0, x1, 4)]
    across = max((delta_e(a, b) for i, a in enumerate(cols) for b in cols[i + 1:]), default=0.0)
    out = {
        "sidebar width (pt)": (width, "the example's 256"),
        "sidebar colour, below its rows": (_rgb(tint), "the tint over the backdrop"),
        "… the backdrop showing through it (ΔE across)": (across, "0: opaque"),
        "sidebar's trailing column (the hairline)": (_rgb(img.rect_mean(width - 1, y0, width, y1)), "the example's hairline"),
        "detail canvas colour": (_rgb(canvas), "the example's canvas"),
    }
    col = width + (img.w - width) // 4
    band_canvas = img.px[col, row]
    rows = [y for y in range(img.h // 2) if delta_e(img.px[col, y], band_canvas) >= 1.5]
    if rows:
        out["toolbar band: row of the line under it (pt)"] = (rows[-1], "the example's chromeHeight")
        out["… that line's colour"] = (_rgb(img.px[col, rows[-1]]), "the example's hairline")
    else:
        out["toolbar band: row of the line under it (pt)"] = ("none", "the example's chromeHeight")
    reds = [
        (x + 0.5, y + 0.5)
        for y in range(min(80, img.h))
        for x in range(min(120, width))
        # Clear of the window's corner, where the backdrop's red bar shows.
        if x + y >= 12 and is_close_red(img.px[x, y])
    ]
    if reds:
        cx = sum(p[0] for p in reds) / len(reds)
        cy = sum(p[1] for p in reds) / len(reds)
        out["close button's centre (pt)"] = (f"({cx:.1f}, {cy:.1f})", "the traffic lights' inset")
    else:
        out["close button's centre (pt)"] = ("not found", "the traffic lights' inset")
    return out


def measure(img: Img, name: str, scene: dict, gain: float | None) -> dict:
    if name in ("stripes", "variants", "sizes"):
        return measure_stripes_like(img, scene)
    if name == "edge":
        return measure_edge(img, scene)
    if name == "ramp":
        return measure_ramp(img, scene)
    if name == "colors":
        return measure_colors(img, scene, gain)
    if name == "sidebar":
        return measure_sidebar(img, scene)
    if name == "container":
        merged = measure_container(img, scene)
        merged.update(measure_stripes_like(img, {"regions": scene["regions"][:1]}))
        return merged
    return {}


# --- report -------------------------------------------------------------------


def fmt(v) -> str:
    if v is None:
        return "-"
    if isinstance(v, tuple) and len(v) == 3 and all(isinstance(c, (int, float)) for c in v):
        return "(" + ", ".join(f"{c:.0f}" for c in v) + ")"
    if isinstance(v, float):
        return "n/a" if math.isnan(v) else f"{v:.2f}"
    return str(v)


def fmt_m(entry) -> str:
    value = entry[0]
    text = fmt(value)
    if len(entry) > 2 and entry[2]:
        text = "≥ " + text + " (stripes gone)"
    return text


def pair_name(path: Path) -> str:
    return re.sub(r"\.png$", "", path.name)


def pairs(dirs: list[Path], scenes: dict, only: list[str] | None = None) -> list[tuple[str, str, str]]:
    """(scene, look, name) for each `<scene>-<look>.png` in `dirs` whose scene is in
    `scenes`. A `.diff.png` this script wrote is never a picture to compare, so an
    --out inside an input directory adds no spurious pair on the next run."""
    names = sorted({pair_name(p) for d in dirs for p in d.glob("*.png") if not p.name.endswith(".diff.png")})
    found = []
    for full in names:
        m = re.match(r"^(?P<scene>[a-z0-9]+)-(?P<look>.+)$", full)
        if not m or m["scene"] not in scenes:
            continue
        if only and m["scene"] not in only:
            continue
        found.append((m["scene"], m["look"], full))
    # The ramp first: its gain turns the colours' chroma ratio into a saturation.
    found.sort(key=lambda t: (t[0] != "ramp", t[0], t[1]))
    return found


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("apple", type=Path, help="directory of Apple's pictures")
    ap.add_argument("ljos", type=Path, help="directory of Ljós's pictures")
    ap.add_argument("--out", type=Path, default=None, help="where the per-scene diff pictures go (default: LJOS_DIR/../diff)")
    ap.add_argument("--md", type=Path, default=None, help="also write the Markdown report to FILE")
    ap.add_argument("--scenes", type=Path, default=HERE / "scenes.json")
    ap.add_argument("--only", nargs="*", default=None, help="only these scene names")
    args = ap.parse_args()
    if Image is None:
        sys.exit("diff.py needs Pillow: pip install Pillow")

    scenes = {k: v for k, v in json.loads(args.scenes.read_text()).items() if not k.startswith("_")}
    out_dir = args.out or (args.ljos.resolve().parent / "diff")
    out_dir.mkdir(parents=True, exist_ok=True)

    lines: list[str] = []
    w = lines.append
    w("# Liquid Glass: Apple against Ljós\n")
    w("ΔE is CIE76 in sRGB. 'inside' is the glass's own shape, 'outside' is the rest of the picture")
    w("(shadows and the rim's halo are outside). 0 is identical, about 2.3 is just noticeable.\n")

    gains: dict[tuple[str, str], float] = {}  # (app, appearance) -> ramp gain
    results = pairs([args.apple, args.ljos], scenes, args.only)

    for scene_name, look, full in results:
        scene = scenes[scene_name]
        size = tuple(scene["size"])
        pa, pl = args.apple / f"{full}.png", args.ljos / f"{full}.png"
        w(f"## {scene_name} ({look})\n")
        if not pa.exists() or not pl.exists():
            w(f"Missing: {'Apple' if not pa.exists() else 'Ljós'}'s picture `{full}.png`.\n")
            continue
        a, b = Img(pa, size), Img(pl, size)
        w(f"Pictures: Apple {a.native[0]}x{a.native[1]} (scale {a.scale:g}), Ljós {b.native[0]}x{b.native[1]} (scale {b.scale:g}); compared at {size[0]}x{size[1]}.\n")
        cmp = compare(a, b, scene, out_dir / f"{full}.diff.png")
        w("| where | mean ΔE | max ΔE | pixels |")
        w("|---|---|---|---|")
        for label, key in (("inside the glass", "inside"), ("outside it", "outside")):
            c = cmp[key]
            w(f"| {label} | {fmt(c['mean'])} | {fmt(c['max'])} | {c['n']} |")
        for rn, c in cmp["regions"].items():
            w(f"| inside: {rn} | {fmt(c['mean'])} | {fmt(c['max'])} | {c['n']} |")
        w(f"\nDiff picture: `{out_dir / (full + '.diff.png')}` (Apple | Ljós | ΔE·8).\n")

        ga = gains.get(("apple", look))
        gl = gains.get(("ljos", look))
        ma = measure(a, scene_name, scene, ga)
        ml = measure(b, scene_name, scene, gl)
        if scene_name == "ramp":
            for app, mm in (("apple", ma), ("ljos", ml)):
                entry = mm.get("glass grey = gain · beneath + offset: gain")
                if entry and not math.isnan(entry[0]):
                    gains[(app, look)] = entry[0]
        if ma or ml:
            w("| measure | Apple | Ljós | spec |")
            w("|---|---|---|---|")
            for key in list(ma.keys()) + [k for k in ml if k not in ma]:
                ea, el = ma.get(key), ml.get(key)
                hint = (ea or el)[1]
                w(f"| {key} | {fmt_m(ea) if ea else '-'} | {fmt_m(el) if el else '-'} | {hint} |")
            w("")
    if not results:
        w("No pairs found: both directories need `<scene>-<appearance>.png` files.\n")

    text = "\n".join(lines)
    print(text)
    if args.md:
        args.md.write_text(text + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
