#!/usr/bin/env python3
"""Fit bezier segments to the reference silhouette's real boundary.

The reference is MEASURED (row scans of the blue mask), then every structural
edge of the shape is fitted with a cubic bezier:
  * least squares in the normalised y parameter gives a stable starting point
  * a bounded local polish refines it
Result: a faithful, editable path (not a hand-waved approximation).
"""
import json
import math
import os

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
REF = os.path.join(HERE, "image.png")

# --------------------------------------------------------------------- measure
_rgb = np.array(Image.open(REF).convert("RGB")).astype(int)
_mx, _mn = _rgb.max(axis=2), _rgb.min(axis=2)
MASK = (_mx - _mn) > 60
H, W = MASK.shape


def row_segs(y):
    """contiguous x-ranges of the mask on row y"""
    r = np.nonzero(MASK[y])[0]
    if not len(r):
        return []
    out, s, p = [], int(r[0]), int(r[0])
    for v in r[1:]:
        v = int(v)
        if v > p + 1:
            out.append((s, p))
            s = v
        p = v
    out.append((s, p))
    return out


ROWS = {y: row_segs(y) for y in range(H)}

# boundary accessors -------------------------------------------------------
def edge_right(y):                       # rightmost point of the shape
    s = ROWS.get(y)
    return s[-1][1] if s else None


def edge_left(y):                        # leftmost point of the shape
    s = ROWS.get(y)
    return s[0][0] if s else None


def edge_right_seg_left(y):              # left boundary of the right-most run
    s = ROWS.get(y)
    return s[-1][0] if s else None


def edge_left_seg_right(y):              # right boundary of the left-most run
    s = ROWS.get(y)
    return s[0][1] if s else None


# --------------------------------------------------------------------- fitting
def bez(p0, c1, c2, p3, t):
    mt = 1 - t
    return (mt ** 3 * p0[0] + 3 * mt * mt * t * c1[0] + 3 * mt * t * t * c2[0] + t ** 3 * p3[0],
            mt ** 3 * p0[1] + 3 * mt * mt * t * c1[1] + 3 * mt * t * t * c2[1] + t ** 3 * p3[1])


def fit(p0, p3, samples):
    """Fit a cubic from p0 to p3 against (y, x) samples."""
    y0, y1 = p0[1], p3[1]
    x0, x1 = p0[0], p3[0]
    span = y1 - y0
    if abs(span) < 1e-9 or len(samples) < 4:
        return p0, p3, 1e9

    # ---- stage 1: least squares of x as a cubic polynomial in normalised y
    A, B, C = [], [], []
    for (y, x) in samples:
        yy = (y - y0) / span
        A.append(yy - yy ** 3)
        B.append(yy ** 2 - yy ** 3)
        C.append(x0 + (x1 - x0) * yy ** 3 - x)
    M = np.column_stack([A, B])
    sol, *_ = np.linalg.lstsq(M, -np.array(C), rcond=None)
    u, v = float(sol[0]), float(sol[1])
    c1x = x0 + u / 3.0
    c2x = (v - 3 * x0 + 6 * c1x) / 3.0
    c1 = (c1x, y0 + span / 3.0)
    c2 = (c2x, y0 + 2 * span / 3.0)

    # ---- stage 2: bounded local polish
    def ordered(a, b):
        if span > 0:
            return y0 <= a[1] <= b[1] <= y1
        return y0 >= a[1] >= b[1] >= y1

    def err(a, b):
        if not ordered(a, b):
            return 1e12
        e = 0.0
        for (y, x) in samples:
            tt = (y - y0) / span
            px = (bez((x0, y0), a, b, (x1, y1), tt))[0]
            e += (px - x) ** 2
        return e / len(samples)

    best = err(c1, c2)
    step = 36.0
    for _ in range(160):
        moved = False
        for wi in (0, 1):
            for ai in (0, 1):
                for d in (step, -step):
                    n1, n2 = c1, c2
                    if wi == 0:
                        n1 = (c1[0] + (d if ai == 0 else 0), c1[1] + (d if ai == 1 else 0))
                    else:
                        n2 = (c2[0] + (d if ai == 0 else 0), c2[1] + (d if ai == 1 else 0))
                    e = err(n1, n2)
                    if e < best - 1e-9:
                        best, c1, c2 = e, n1, n2
                        moved = True
        if not moved:
            step *= 0.55
            if step < 0.04:
                break
    return c1, c2, best


def d_of(p0, c1, c2, p3):
    return "C%.1f %.1f %.1f %.1f %.1f %.1f" % (c1[0], c1[1], c2[0], c2[1], p3[0], p3[1])


# ------------------------------------------------------------- structure of it
#  y=185   ear tip
#  y=338   ear meets forehead
#  y=500   forehead meets muzzle
#  y=605   muzzle tip (rightmost point of the shape)
#  y=762   chest
#  y=860   chest meets neck
#  y=1067  flat bottom cut
#  y=688   notch opens (top of the slot between jaw and neck)
#  y=810   jaw tip (the sliver ends here)
#  y=573   left corner of the head
Y_EAR_END, Y_BROW, Y_FORE_END, Y_MUZZLE, Y_CHEST = 338, 370, 500, 605, 762
Y_NECKFRONT, Y_BOT, Y_NOTCH, Y_TIP, Y_CORNER = 860, 1067, 688, 810, 573

T = (807.0, 185.0)
P_ear_end = (float(edge_right(Y_EAR_END)), float(Y_EAR_END))
P_brow = (float(edge_right(Y_BROW)), float(Y_BROW))
P_fore_end = (float(edge_right(Y_FORE_END)), float(Y_FORE_END))
P_muzzle = (1086.0, float(Y_MUZZLE))
P_chest = (float(edge_right(Y_CHEST)), float(Y_CHEST))
P_neckfront = (float(edge_right(Y_NECKFRONT)), float(Y_NECKFRONT))
P_botright = (float(edge_right(Y_BOT)), float(Y_BOT))
P_botleft = (float(edge_left(Y_BOT)), float(Y_BOT))
P_neckback = (float(edge_right_seg_left(Y_TIP)), float(Y_TIP))
P_notch_r = (float(edge_right_seg_left(Y_NOTCH)), float(Y_NOTCH))
P_notch_l = (float(edge_left_seg_right(Y_NOTCH)), float(Y_NOTCH))
P_tip = (float(edge_left_seg_right(Y_TIP)), float(Y_TIP))
P_corner = (392.0, float(Y_CORNER))

segs = []


def add(name, p0, p3, y0, y1, getter):
    samples = [(float(y), float(getter(y))) for y in range(y0, y1 + 1) if getter(y) is not None]
    flip = p0[1] > p3[1]
    if flip:
        p0, p3 = p3, p0
    c1, c2, e = fit(p0, p3, samples)
    if flip:
        p0, p3, c1, c2 = p3, p0, c2, c1
    segs.append({"name": name, "p0": p0, "c1": c1, "c2": c2, "p3": p3})
    print(f"  {name:13s} rms={math.sqrt(e):5.2f}px  n={len(samples):3d}  "
          f"{p0} -> {p3}  C{c1[0]:.0f},{c1[1]:.0f} {c2[0]:.0f},{c2[1]:.0f}")
    return e


print("fitting the outer silhouette:")
add("ear", T, P_ear_end, 188, Y_EAR_END - 3, edge_right)
add("brow", P_ear_end, P_brow, Y_EAR_END + 3, Y_BROW - 3, edge_right)
add("forehead", P_brow, P_fore_end, Y_BROW + 3, Y_FORE_END - 3, edge_right)
add("muzzle", P_fore_end, P_muzzle, Y_FORE_END + 3, Y_MUZZLE - 3, edge_right)
add("chin", P_muzzle, P_chest, Y_MUZZLE + 3, Y_CHEST - 3, edge_right)
add("chest", P_chest, P_neckfront, Y_CHEST + 3, Y_NECKFRONT - 3, edge_right)
add("neckfront", P_neckfront, P_botright, Y_NECKFRONT + 3, Y_BOT - 3, edge_right)
add("neckback", P_botleft, P_neckback, Y_TIP + 4, Y_BOT - 3, edge_right_seg_left)
add("notchright", P_neckback, P_notch_r, Y_NOTCH + 4, Y_TIP - 3, edge_right_seg_left)
add("notchleft", P_notch_l, P_tip, Y_NOTCH + 4, Y_TIP - 3, edge_left_seg_right)
add("jaw", P_tip, P_corner, Y_CORNER + 4, Y_TIP - 3, edge_left)
add("back", P_corner, T, Y_EAR_END + 6, Y_CORNER - 3, edge_left)

# ------------------------------------------------------------------- the eye
EYE_TOP, EYE_BOT = 493, 570
e_top_l = (float(edge_left_seg_right(EYE_TOP)), float(EYE_TOP))
e_bot_l = (float(edge_left_seg_right(EYE_BOT)), float(EYE_BOT))
e_top_r = (float(edge_right_seg_left(EYE_TOP)), float(EYE_TOP))
e_bot_r = (float(edge_right_seg_left(EYE_BOT)), float(EYE_BOT))
print("\nfitting the eye:")
up_samples = [(float(y), float(edge_left_seg_right(y))) for y in range(EYE_TOP, EYE_BOT + 1)
               if edge_left_seg_right(y) is not None]
lo_samples = [(float(y), float(edge_right_seg_left(y))) for y in range(EYE_TOP, EYE_BOT + 1)
               if edge_right_seg_left(y) is not None]
c1u, c2u, eu = fit(e_top_l, e_bot_l, up_samples)
c1l, c2l, el = fit(e_top_r, e_bot_r, lo_samples)
print(f"  upper rms={math.sqrt(eu):.2f}  {e_top_l} -> {e_bot_l}")
print(f"  lower rms={math.sqrt(el):.2f}  {e_top_r} -> {e_bot_r}")

# ------------------------------------------------------------------- assemble
d = "M%.1f %.1f" % T
for nm in ["ear", "brow", "forehead", "muzzle", "chin", "chest", "neckfront"]:
    s = next(x for x in segs if x["name"] == nm)
    d += " " + d_of(s["p0"], s["c1"], s["c2"], s["p3"])
d += " L%.1f %.1f" % P_botleft
for nm in ["neckback", "notchright"]:
    s = next(x for x in segs if x["name"] == nm)
    d += " " + d_of(s["p0"], s["c1"], s["c2"], s["p3"])
d += " L%.1f %.1f" % P_notch_l
for nm in ["notchleft", "jaw", "back"]:
    s = next(x for x in segs if x["name"] == nm)
    d += " " + d_of(s["p0"], s["c1"], s["c2"], s["p3"])
d += " Z"

eye_d = ("M%.1f %.1f %s L%.1f %.1f C%.1f %.1f %.1f %.1f %.1f %.1f Z" % (
    e_top_l[0], e_top_l[1], d_of(e_top_l, c1u, c2u, e_bot_l),
    e_bot_r[0], e_bot_r[1],
    c2l[0], c2l[1], c1l[0], c1l[1], e_top_r[0], e_top_r[1]))

out = {
    "outer": d,
    "eye": eye_d,
    "bbox": {"x0": 392, "y0": 185, "x1": 1086, "y1": 1067},
    "anchors": {"tip": T, "ear_end": P_ear_end, "brow": P_brow, "fore_end": P_fore_end,
                "muzzle": P_muzzle, "chest": P_chest, "neckfront": P_neckfront,
                "botright": P_botright, "botleft": P_botleft,
                "neckback": P_neckback, "notch_r": P_notch_r, "notch_l": P_notch_l,
                "jawtip": P_tip, "corner": P_corner},
    "eye_anchors": {"top_l": e_top_l, "bot_l": e_bot_l, "top_r": e_top_r, "bot_r": e_bot_r},
    "eye_segments": {
        "upper": {"p0": e_top_l, "c1": list(c1u), "c2": list(c2u), "p3": e_bot_l},
        "lower": {"p0": e_top_r, "c1": list(c1l), "c2": list(c2l), "p3": e_bot_r},
    },
}
with open(os.path.join(HERE, "fitted.json"), "w") as fh:
    json.dump(out, fh, indent=1)
print("\nwrote fitted.json")
