#!/usr/bin/env python3
"""CatHead - the geometric profile cat, fitted to the supplied reference.

The silhouette was measured from the reference artwork and rebuilt as editable
beziers (see build/ref/fit.py).  Two deliberate departures from the raw
reference drawing:

  1. the V-shaped white notch between the jaw and the neck is closed, because
     once the artwork is cropped to the head that notch reads as a hole in the
     face rather than as negative space;
  2. everything below the crop line is cut away - the long neck tail is out of
     frame, so the mark is a head, not a head-and-tail.

This module turns it into the platform assets:
  * app icon   - brand blue mark on a light squircle (faithful to the reference)
  * inverted   - ivory mark on a brand blue squircle
  * template   - solid black silhouette with the eye punched out (menubar / tray)
"""
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
with open(os.path.join(HERE, "ref", "fitted.json")) as fh:
    FIT = json.load(fh)

# ------------------------------------------------- close the jaw/neck notch
# Reference path detour through the notch:
_NOTCH = ("C802.8 769.3 836.8 728.7 866.0 688.0 "
          "L844.0 688.0 "
          "C687.1 728.7 684.5 769.3 625.0 810.0")
# ... replaced by one smooth curve, so the jaw flows into the neck.
_FILLED = "C700.0 872.0 680.0 856.0 625.0 810.0"
assert _NOTCH in FIT["outer"], "fitted.json changed - re-check the notch"
OUTER = FIT["outer"].replace(_NOTCH, _FILLED)

EYE = FIT["eye"]
EYE_SEG = FIT["eye_segments"]

# ------------------------------------------------------------------- palette
BLUE = "#0B5BF2"
BLUE_DEEP = "#0340CE"
BLUE_LIGHT = "#2E7BFF"
IVORY = "#FAF7F2"
STAGE_TOP = "#FFFFFF"
STAGE_BOT = "#E9EEF8"
INK = "#0B0B12"

# reference space is 1254x1254
REF = 1254.0

# the mark is cropped to the head: everything below this line is cut away
CROP_Y = 822.0
CROP_RECT = '<rect x="0" y="0" width="1254" height="%.1f"/>' % CROP_Y

# visible silhouette bbox in reference space: x 392..1086, y 185..(cropped)
# placement of the mark inside the 1024 icon canvas
ICON_SCALE = 0.92
ICON_TX = 512.0 - 739.0 * ICON_SCALE
ICON_TY = 512.0 - 503.5 * ICON_SCALE

# the menubar/tray silhouette is framed tight around the mark
MONO_VB = "360 150 760 720"

# macOS draws the app icon in a tile of its own and expects the artwork to
# leave a margin around it: the rounded rectangle is 824x824 in the 1024x1024
# canvas, so the icon in the Dock is the same size as the icons of the other
# applications. Without the margin the icon looks bigger than its neighbours.
APP_ICON_MARGIN = 100.0


def detail_for(size):
    if size <= 32:
        return "tiny"
    if size <= 64:
        return "simple"
    return "full"


def transform(scale, tx, ty):
    return "translate(%.2f %.2f) scale(%.5f)" % (tx, ty, scale)


def _sc(p, k, cx, cy):
    return (cx + (p[0] - cx) * k, cy + (p[1] - cy) * k)


def eye_d(k=1.0):
    """The eye hole as a closed subpath, optionally scaled about its centre.

    Rebuilt numerically rather than with a transform attribute, so it can be
    merged into the same <path> as the silhouette (evenodd then punches it).
    """
    a = FIT["eye_anchors"]
    cx = (a["top_l"][0] + a["bot_r"][0]) / 2.0
    cy = (a["top_l"][1] + a["bot_r"][1]) / 2.0
    up = EYE_SEG["upper"]
    lo = EYE_SEG["lower"]
    u0 = _sc(up["p0"], k, cx, cy)
    u1 = _sc(up["c1"], k, cx, cy)
    u2 = _sc(up["c2"], k, cx, cy)
    u3 = _sc(up["p3"], k, cx, cy)
    l0 = _sc(lo["p0"], k, cx, cy)
    l1 = _sc(lo["c1"], k, cx, cy)
    l2 = _sc(lo["c2"], k, cx, cy)
    l3 = _sc(lo["p3"], k, cx, cy)
    return ("M%.1f %.1f C%.1f %.1f %.1f %.1f %.1f %.1f L%.1f %.1f "
            "C%.1f %.1f %.1f %.1f %.1f %.1f Z"
            % (u0[0], u0[1], u1[0], u1[1], u2[0], u2[1], u3[0], u3[1],
               l3[0], l3[1], l2[0], l2[1], l1[0], l1[1], l0[0], l0[1]))


def mark_group(fill, eye_k=1.0, scale=None, tx=None, ty=None):
    """The cat mark: silhouette + punched eye, clipped at the crop line."""
    s = ICON_SCALE if scale is None else scale
    x = ICON_TX if tx is None else tx
    y = ICON_TY if ty is None else ty
    return (
        '<g transform="%s" clip-path="url(#crop)">'
        '<path d="%s %s" fill="%s" fill-rule="evenodd"/>'
        "</g>" % (transform(s, x, y), OUTER, eye_d(eye_k), fill)
    )


def icon_svg(size=1024, detail=None, inverted=False, margin=APP_ICON_MARGIN):
    detail = detail or detail_for(size)
    eye_k = {"tiny": 1.22, "simple": 1.08, "full": 1.0}[detail]

    if inverted:
        stage = '<rect x="0" y="0" width="1024" height="1024" rx="228" ry="228" fill="url(#bg)"/>'
        defs = (
            '<linearGradient id="bg" x1="0.1" y1="0" x2="0.7" y2="1">'
            '<stop offset="0" stop-color="%s"/><stop offset="1" stop-color="%s"/></linearGradient>'
            % (BLUE_LIGHT, BLUE_DEEP)
        )
        mark_fill = IVORY
    else:
        stage = ('<rect x="0" y="0" width="1024" height="1024" rx="228" ry="228" fill="url(#bg)"/>'
                 '<rect x="0" y="0" width="1024" height="1024" rx="228" ry="228" fill="url(#glow)"/>')
        defs = (
            '<linearGradient id="bg" x1="0.15" y1="0" x2="0.65" y2="1">'
            '<stop offset="0" stop-color="%s"/><stop offset="1" stop-color="%s"/></linearGradient>'
            '<radialGradient id="glow" cx="0.18" cy="0.08" r="0.8">'
            '<stop offset="0" stop-color="%s" stop-opacity="0.16"/>'
            '<stop offset="1" stop-color="%s" stop-opacity="0"/></radialGradient>'
            % (STAGE_TOP, STAGE_BOT, BLUE, BLUE)
        )
        mark_fill = BLUE

    defs += '<clipPath id="crop">%s</clipPath>' % CROP_RECT
    mark = mark_group(mark_fill, eye_k)
    content = stage + mark

    # The artwork is scaled down into the canvas, so the margin macOS expects
    # around the app icon is there.
    if margin > 0:
        scale = (1024.0 - 2.0 * margin) / 1024.0
        content = ('<g transform="translate(%.1f %.1f) scale(%.6f)">%s</g>'
                   % (margin, margin, scale, content))

    return (
        '<svg xmlns="http://www.w3.org/2000/svg" width="%d" height="%d" viewBox="0 0 1024 1024">'
        "<defs>%s</defs>%s</svg>" % (size, size, defs, content)
    )


def mono_svg(size=16, fill="#000000"):
    """Solid silhouette with the eye punched out - menubar / system tray."""
    detail = detail_for(size)
    eye_k = {"tiny": 1.30, "simple": 1.12, "full": 1.0}[detail]
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" width="%d" height="%d" viewBox="%s">'
        '<defs><clipPath id="crop">%s</clipPath></defs>'
        '<g clip-path="url(#crop)">'
        '<path d="%s %s" fill="%s" fill-rule="evenodd"/>'
        "</g></svg>" % (size, size, MONO_VB, CROP_RECT, OUTER, eye_d(eye_k), fill)
    )


def glyph_svg(size=1024, inverted=False):
    """The bare mark on transparency."""
    detail = detail_for(size)
    eye_k = {"tiny": 1.22, "simple": 1.08, "full": 1.0}[detail]
    mark_fill = IVORY if inverted else BLUE
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" width="%d" height="%d" viewBox="0 0 1024 1024">'
        '<defs><clipPath id="crop">%s</clipPath></defs>%s'
        "</svg>" % (size, size, CROP_RECT, mark_group(mark_fill, eye_k))
    )


if __name__ == "__main__":
    print("outer d:", len(OUTER), "eye d:", len(EYE))
    print("icon placement:", ICON_SCALE, ICON_TX, ICON_TY)
    print("crop line (ref y):", CROP_Y, " mono viewBox:", MONO_VB)
