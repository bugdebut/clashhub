#!/usr/bin/env python3
"""Decode every chunk/entry back out and sanity check it."""
import io
import os
import struct
from PIL import Image


def _find_root():
    d = os.path.dirname(os.path.abspath(__file__))
    for _ in range(5):
        if os.path.isdir(os.path.join(d, "output")):
            return d
        d = os.path.dirname(d)
    return os.path.dirname(os.path.abspath(__file__))


ROOT = _find_root()
OUT = os.path.join(ROOT, "output")

for name in ["CatHead.icns", "CatHead-light.icns"]:
    p = os.path.join(OUT, "macos", name)
    with open(p, "rb") as fh:
        blob = fh.read()
    assert blob[:4] == b"icns", "bad icns magic"
    assert struct.unpack(">I", blob[4:8])[0] == len(blob), "icns length mismatch"
    off, seen = 8, []
    while off < len(blob):
        ctype = blob[off:off + 4].decode()
        clen = struct.unpack(">I", blob[off + 4:off + 8])[0]
        im = Image.open(io.BytesIO(blob[off + 8:off + clen]))
        seen.append("%s:%dx%d" % (ctype, im.size[0], im.size[1]))
        assert im.mode in ("RGBA", "RGB")
        off += clen
    assert off == len(blob), "chunk walk mismatch"
    print("icns ok  macos/%-20s %s" % (name, " ".join(seen)))

for name in ["CatHead.ico", "CatHead-white.ico", "CatHead-color.ico", "CatHead-color-light.ico"]:
    p = os.path.join(OUT, "windows", name)
    with open(p, "rb") as fh:
        d = fh.read()
    r, t, cnt = struct.unpack("<HHH", d[:6])
    assert (r, t) == (0, 1)
    sizes = []
    for i in range(cnt):
        w, h, _, _, _, _, blen, off = struct.unpack("<BBBBHHII", d[6 + i * 16:22 + i * 16])
        im = Image.open(io.BytesIO(d[off:off + blen]))
        real = w or 256
        assert im.size == (real, real), "%s entry %d size %s != %s" % (name, i, im.size, real)
        sizes.append(real)
        if name in ("CatHead.ico", "CatHead-white.ico"):
            px = im.convert("RGBA")
            cols = {px.getpixel((x, y))[:3] for x in range(im.size[0])
                    for y in range(im.size[1]) if px.getpixel((x, y))[3] > 200}
            assert len(cols) == 1, "%s not monochrome: %s" % (name, cols)
    print("ico  ok  windows/%-26s %s" % (name, sizes))

for f, expect in [("CatHeadTemplate.png", (16, 16)), ("CatHeadTemplate@2x.png", (32, 32))]:
    p = os.path.join(OUT, "macos", "menubar", f)
    im = Image.open(p).convert("RGBA")
    px = im.load()
    cols = {px[x, y][:3] for x in range(im.width) for y in range(im.height) if px[x, y][3] > 200}
    assert im.size == expect and im.mode == "RGBA"
    assert cols == {(0, 0, 0)}, "template must be pure black: %s" % cols
    print("tpl  ok  macos/menubar/%-26s %dx%d RGBA pure-black mask" % (f, im.width, im.height))

print("\nALL CHECKS PASSED")
