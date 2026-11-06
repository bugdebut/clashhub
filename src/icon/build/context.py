#!/usr/bin/env python3
"""Context mockups: template image inside a fake macOS menu bar / Windows tray."""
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


def load(p):
    return Image.open(p).convert("RGBA")


# ------------------------------------------------------- macOS menu bar strip
def menubar(bg, icon, label, outname, scale=2):
    bar_h = 22 * scale
    W = 460 * scale
    bar = Image.new("RGBA", (W, bar_h), bg)
    d = ImageDraw.Draw(bar)
    fg = (30, 30, 32, 255) if bg[0] > 128 else (236, 236, 238, 255)
    # right side: clock text-ish blocks
    d.text((W - 190 * scale, bar_h // 2 - 6 * scale), "100%  Fri 14:32", fill=fg)
    d.text((16, bar_h // 2 - 6 * scale), "CatHead", fill=fg)
    # the template icon (already monochrome for the right theme)
    icon_sz = 16 * scale
    ic = icon.resize((icon_sz, icon_sz), Image.LANCZOS)
    bar.alpha_composite(ic, (110 * scale, (bar_h - icon_sz) // 2))
    p = os.path.join(PREV, outname)
    bar.convert("RGB").save(p)
    print(p, bar.size)


menubar((246, 246, 248, 255), load(os.path.join(OUT, "macos", "menubar", "CatHeadTemplate.png")),
        "", "05-menubar-light.png")
# macOS renders template images itself: in dark mode it inverts the mask,
# so the mockup shows the inverted (white) artwork.
menubar((30, 30, 34, 255), load(os.path.join(OUT, "windows", "tray", "CatHead-white-32.png")),
        "", "06-menubar-dark.png")

# ------------------------------------------------------- Windows tray strip
def tray(bg, icon_name, outname):
    bar_h = 44
    W = 420
    bar = Image.new("RGBA", (W, bar_h), bg)
    d = ImageDraw.Draw(bar)
    fg = (30, 30, 32, 255) if bg[0] > 128 else (240, 240, 244, 255)
    d.text((16, 16), "CatHead - running", fill=fg)
    for i, s in enumerate([16, 20, 24]):
        ic = load(os.path.join(OUT, "windows", "tray", icon_name % s)).resize((s, s), Image.LANCZOS)
        bar.alpha_composite(ic, (W - 120 + i * 30, (bar_h - s) // 2))
    d.text((16, 28), "system tray (16 / 20 / 24 px)", fill=fg)
    p = os.path.join(PREV, outname)
    bar.convert("RGB").save(p)
    print(p, bar.size)


tray((243, 243, 245, 255), "CatHead-%d.png", "07-tray-light.png")
tray((32, 32, 38, 255), "CatHead-white-%d.png", "08-tray-dark.png")
