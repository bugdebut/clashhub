#!/usr/bin/env python3
"""Generate every SVG variant for the v3 (reference profile cat) identity."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from geom3 import icon_svg, mono_svg, glyph_svg, detail_for  # noqa: E402


def _find_root():
    d = os.path.dirname(os.path.abspath(__file__))
    for _ in range(5):
        if os.path.isdir(os.path.join(d, "output")):
            return d
        d = os.path.dirname(d)
    return os.path.dirname(os.path.abspath(__file__))


ROOT = _find_root()
OUT = os.path.join(ROOT, "output")
BUILD = os.path.join(OUT, "_build")
SVG_DIR = os.path.join(BUILD, "svg")
SRC_DIR = os.path.join(OUT, "src")
os.makedirs(SVG_DIR, exist_ok=True)
os.makedirs(SRC_DIR, exist_ok=True)

manifest = []


def emit(name, svg, out_path, size):
    p = os.path.join(SVG_DIR, name + ".svg")
    with open(p, "w") as fh:
        fh.write(svg)
    manifest.append({"svg": p, "out": out_path, "size": size})


def rel(p):
    return os.path.relpath(p, ROOT)


# ---------------------------------------------------------------- source SVGs
src = {
    "cat-head-icon.svg": icon_svg(1024, "full", inverted=True),
    "cat-head-icon-light.svg": icon_svg(1024, "full", inverted=False),
    "cat-head-glyph.svg": glyph_svg(1024, False),
    "cat-head-glyph-inverse.svg": glyph_svg(1024, True),
    "cat-head-mono.svg": mono_svg(32, "#000000"),
    "cat-head-mono-white.svg": mono_svg(32, "#FFFFFF"),
}
for name, content in src.items():
    with open(os.path.join(SRC_DIR, name), "w") as fh:
        fh.write(content)

# ------------------------------------------------------- macOS app icon sizes
# macOS expects the artwork to leave a margin around it, so the icon in the
# Dock is the same size as the icons of the other applications.
ICON_DIR = os.path.join(OUT, "macos", "icons")
os.makedirs(ICON_DIR, exist_ok=True)
for s in [16, 24, 32, 48, 64, 128, 256, 512, 1024]:
    emit("icon_%d" % s, icon_svg(s, detail_for(s), True),
         os.path.join(ICON_DIR, "icon_%dx%d.png" % (s, s)), s)
    emit("iconlight_%d" % s, icon_svg(s, detail_for(s), False),
         os.path.join(ICON_DIR, "icon-light_%dx%d.png" % (s, s)), s)

# Windows draws the icon itself, so the artwork fills the whole square there.
WIN_ICON_DIR = os.path.join(OUT, "windows", "icons")
os.makedirs(WIN_ICON_DIR, exist_ok=True)
for s in [16, 24, 32, 48, 64, 128, 256]:
    emit("winicon_%d" % s, icon_svg(s, detail_for(s), True, margin=0.0),
         os.path.join(WIN_ICON_DIR, "icon_%dx%d.png" % (s, s)), s)
    emit("winiconlight_%d" % s, icon_svg(s, detail_for(s), False, margin=0.0),
         os.path.join(WIN_ICON_DIR, "icon-light_%dx%d.png" % (s, s)), s)

iconset_map = {
    "icon_16x16.png": 16, "icon_16x16@2x.png": 32,
    "icon_32x32.png": 32, "icon_32x32@2x.png": 64,
    "icon_128x128.png": 128, "icon_128x128@2x.png": 256,
    "icon_256x256.png": 256, "icon_256x256@2x.png": 512,
    "icon_512x512.png": 512, "icon_512x512@2x.png": 1024,
}
for name, s in iconset_map.items():
    emit("iconset_%s" % name.replace(".png", ""), icon_svg(s, detail_for(s), True),
         os.path.join(OUT, "macos", "CatHead.iconset", name), s)
    emit("iconsetlight_%s" % name.replace(".png", ""), icon_svg(s, detail_for(s), False),
         os.path.join(OUT, "macos", "CatHead-light.iconset", name), s)

# ------------------------------------------------------------- menu bar icons
MB_DIR = os.path.join(OUT, "macos", "menubar")
os.makedirs(MB_DIR, exist_ok=True)
emit("menubar_16", mono_svg(16, "#000000"), os.path.join(MB_DIR, "CatHeadTemplate.png"), 16)
emit("menubar_32", mono_svg(32, "#000000"), os.path.join(MB_DIR, "CatHeadTemplate@2x.png"), 32)

# --------------------------------------------------------------- system tray
TRAY_DIR = os.path.join(OUT, "windows", "tray")
os.makedirs(TRAY_DIR, exist_ok=True)
for s in [16, 20, 24, 32, 48, 64]:
    emit("tray_black_%d" % s, mono_svg(s, "#000000"),
         os.path.join(TRAY_DIR, "CatHead-%d.png" % s), s)
    emit("tray_white_%d" % s, mono_svg(s, "#FFFFFF"),
         os.path.join(TRAY_DIR, "CatHead-white-%d.png" % s), s)

# --------------------------------------------------------------- favicon/web
FAV_DIR = os.path.join(OUT, "web")
os.makedirs(FAV_DIR, exist_ok=True)
for s in [16, 32, 48, 64, 128, 256, 512]:
    emit("fav_%d" % s, glyph_svg(s, False), os.path.join(FAV_DIR, "cat-%d.png" % s), s)

with open(os.path.join(BUILD, "manifest.json"), "w") as fh:
    json.dump([{"svg": rel(m["svg"]), "out": rel(m["out"]), "size": m["size"]} for m in manifest], fh, indent=1)
print("manifest entries:", len(manifest))
