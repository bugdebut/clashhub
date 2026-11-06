#!/usr/bin/env python3
"""Pack the rendered PNGs into macOS .icns and Windows .ico containers."""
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
ICONS = os.path.join(OUT, "macos", "icons")
WIN_ICONS = os.path.join(OUT, "windows", "icons")
TRAY = os.path.join(OUT, "windows", "tray")
os.makedirs(os.path.join(OUT, "macos"), exist_ok=True)
os.makedirs(os.path.join(OUT, "windows"), exist_ok=True)


def png_bytes(path, size):
    """Read a PNG that was already rendered at exactly `size`.

    Never resample here: PIL resizes non-premultiplied RGBA, which drags the
    RGB of fully transparent pixels (black) into the antialiased edges and
    leaves grey fringes on the white artwork.
    """
    im = Image.open(path).convert("RGBA")
    assert im.size == (size, size), "%s is %s, expected %s" % (path, im.size, (size, size))
    buf = io.BytesIO()
    im.save(buf, format="PNG", optimize=True)
    return buf.getvalue()


def build_icns(entries, path):
    chunks = b""
    for ctype, data in entries:
        chunks += ctype.encode("ascii") + struct.pack(">I", len(data) + 8) + data
    with open(path, "wb") as fh:
        fh.write(b"icns" + struct.pack(">I", 8 + len(chunks)) + chunks)
    return os.path.getsize(path)


def build_ico(entries, path):
    out = bytearray(struct.pack("<HHH", 0, 1, len(entries)))
    offset = 6 + 16 * len(entries)
    dirs = b""
    for size, data in entries:
        w = 0 if size >= 256 else size
        dirs += struct.pack("<BBBBHHII", w, w, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    out += dirs
    for _, data in entries:
        out += data
    with open(path, "wb") as fh:
        fh.write(bytes(out))
    return os.path.getsize(path)


ICNS_SPEC = [("icp4", 16), ("icp5", 32), ("icp6", 64), ("ic07", 128), ("ic08", 256),
             ("ic09", 512), ("ic10", 1024), ("ic11", 32), ("ic12", 64), ("ic13", 256),
             ("ic14", 512)]

for tag, prefix in (("", "icon"), ("-light", "icon-light")):
    entries = [(t, png_bytes(os.path.join(ICONS, "%s_%dx%d.png" % (prefix, s, s)), s))
               for t, s in ICNS_SPEC]
    name = "CatHead%s.icns" % tag
    n = build_icns(entries, os.path.join(OUT, "macos", name))
    print("icns  macos/%-22s %7d bytes  (%d chunks)" % (name, n, len(entries)))

TRAY_SIZES = [16, 20, 24, 32, 48, 64]
n = build_ico([(s, png_bytes(os.path.join(TRAY, "CatHead-%d.png" % s), s)) for s in TRAY_SIZES],
              os.path.join(OUT, "windows", "CatHead.ico"))
print("ico   windows/CatHead.ico          %7d bytes  (tray, black)" % n)
n = build_ico([(s, png_bytes(os.path.join(TRAY, "CatHead-white-%d.png" % s), s)) for s in TRAY_SIZES],
              os.path.join(OUT, "windows", "CatHead-white.ico"))
print("ico   windows/CatHead-white.ico    %7d bytes  (tray, white)" % n)

COLOR_SRC = {16: 16, 24: 24, 32: 32, 48: 48, 64: 64, 128: 128, 256: 256}
n = build_ico([(s, png_bytes(os.path.join(WIN_ICONS, "icon_%dx%d.png" % (src, src)), s))
               for s, src in COLOR_SRC.items()],
              os.path.join(OUT, "windows", "CatHead-color.ico"))
print("ico   windows/CatHead-color.ico    %7d bytes  (app / taskbar)" % n)
n = build_ico([(s, png_bytes(os.path.join(WIN_ICONS, "icon-light_%dx%d.png" % (src, src)), s))
               for s, src in COLOR_SRC.items()],
              os.path.join(OUT, "windows", "CatHead-color-light.ico"))
print("ico   windows/CatHead-color-light.ico %5d bytes  (app, light tile)" % n)
