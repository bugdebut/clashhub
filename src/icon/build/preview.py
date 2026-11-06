#!/usr/bin/env python3
"""Contact sheet so the artwork can be eyeballed at real pixel sizes."""
import os
from PIL import Image, ImageDraw

def _find_root():
    """Walk up until we find the folder that contains 'output'."""
    d = os.path.dirname(os.path.abspath(__file__))
    for _ in range(5):
        if os.path.isdir(os.path.join(d, "output")):
            return d
        d = os.path.dirname(d)
    return os.path.dirname(os.path.abspath(__file__))


ROOT = _find_root()
OUT = os.path.join(ROOT, "output")
PREV = os.path.join(OUT, "_preview")
os.makedirs(PREV, exist_ok=True)

LIGHT = (246, 246, 248, 255)
DARK = (40, 40, 46, 255)
INK = (20, 20, 26, 255)


def load(p):
    im = Image.open(p).convert("RGBA")
    return im


def zoom(im, f):
    return im.resize((im.width * f, im.height * f), Image.NEAREST)


def tile(im, f, bg, label, font_note):
    """1x image next to its nearest-neighbour zoom (no overlap!)."""
    z = zoom(im, f)
    w = im.width + 14 + z.width + 16
    h = max(im.height, z.height) + 16 + 18
    cell = Image.new("RGBA", (w, h), bg)
    cell.alpha_composite(im, (8, 8))
    cell.alpha_composite(z, (8 + im.width + 14, 8))
    d = ImageDraw.Draw(cell)
    d.text((8, h - 14), label, fill=INK if bg == LIGHT else (235, 235, 240, 255))
    return cell


def sheet(cells, cols, title, bg, outname):
    cw = max(c.width for c in cells)
    ch = max(c.height for c in cells)
    rows = (len(cells) + cols - 1) // cols
    pad = 18
    W = cols * (cw + pad) + pad
    H = rows * (ch + pad) + pad + 34
    canvas = Image.new("RGBA", (W, H), bg)
    d = ImageDraw.Draw(canvas)
    d.text((pad, 10), title, fill=INK if bg == LIGHT else (240, 240, 245, 255))
    for i, c in enumerate(cells):
        r, col = divmod(i, cols)
        x = pad + col * (cw + pad)
        y = 34 + pad + r * (ch + pad)
        canvas.alpha_composite(c, (x, y))
    p = os.path.join(PREV, outname)
    canvas.convert("RGB").save(p, quality=95)
    print(p, canvas.size)
    return p


# ---------------------------------------------------------------- colour icon
cells = []
for s, f in [(16, 8), (32, 6), (64, 4), (128, 2), (256, 1), (512, 1)]:
    im = load(os.path.join(OUT, "macos", "icons", "icon_%dx%d.png" % (s, s)))
    cells.append(tile(im, f, LIGHT, "%dpx  (x%d zoom)" % (s, f), None))
sheet(cells, 6, "COLOUR APP ICON - real size (top) + nearest zoom", LIGHT, "01-color.png")

# ------------------------------------------------------------------ mono icon
for bgn, name, title in [
    (LIGHT, "02-mono-light.png", "MONO (menubar / tray) on LIGHT background"),
    (DARK, "03-mono-dark.png", "MONO (menubar / tray) on DARK background"),
]:
    cells = []
    for s, f in [(16, 8), (20, 7), (24, 6), (32, 5), (48, 3), (64, 3)]:
        sub = "CatHead-%d.png" % s if bgn == LIGHT else "CatHead-white-%d.png" % s
        im = load(os.path.join(OUT, "windows", "tray", sub))
        cells.append(tile(im, f, bgn, "%dpx (x%d)" % (s, f), None))
    sheet(cells, 6, title, bgn, name)

# --------------------------------------------------- icon on dark (dock feel)
cells = []
for s, f in [(64, 3), (128, 2), (256, 1)]:
    im = load(os.path.join(OUT, "macos", "icons", "icon_%dx%d.png" % (s, s)))
    cells.append(tile(im, f, DARK, "%dpx" % s, None))
sheet(cells, 3, "COLOUR ICON on DARK (dock / dark desktop)", DARK, "04-color-dark.png")
