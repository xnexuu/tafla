#!/usr/bin/env python3

import struct
import sys
from pathlib import Path

try:
    import skia
except ImportError:
    sys.exit("icons: skia-python missing, run `python -m pip install skia-python`")

ROOT = Path(__file__).resolve().parent.parent
MASTER = ROOT / "assets" / "windows" / "sonora.svg"
LINUX = ROOT / "packaging" / "linux" / "icons" / "hicolor"
MACOS = ROOT / "packaging" / "macos" / "tafla.icns"
NAME = "io.github.xnexuu.tafla.png"

LINUX_SIZES = (16, 22, 24, 32, 48, 64, 128, 256, 512)
MACOS_ENTRIES = (
    ("icp4", 16),
    ("icp5", 32),
    ("ic07", 128),
    ("ic08", 256),
    ("ic09", 512),
    ("ic10", 1024),
    ("ic11", 32),
    ("ic12", 64),
    ("ic13", 256),
    ("ic14", 512),
)
MACOS_BODY = 824 / 1024


def render(pixels, body=1.0):
    drawing = skia.SVGDOM.MakeFromStream(skia.MemoryStream(MASTER.read_bytes()))
    if drawing is None:
        sys.exit(f"icons: cannot read {MASTER}")
    drawn = pixels * body
    drawing.setContainerSize(skia.Size(64, 64))
    surface = skia.Surface(pixels, pixels)
    with surface as canvas:
        canvas.clear(skia.ColorTRANSPARENT)
        canvas.translate((pixels - drawn) / 2, (pixels - drawn) / 2)
        canvas.scale(drawn / 64, drawn / 64)
        drawing.render(canvas)
    return bytes(surface.makeImageSnapshot().encodeToData(skia.kPNG, 100))


def main():
    for pixels in LINUX_SIZES:
        path = LINUX / f"{pixels}x{pixels}" / "apps" / NAME
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(render(pixels))

    body = b""
    for kind, pixels in MACOS_ENTRIES:
        image = render(pixels, MACOS_BODY)
        body += kind.encode("ascii") + struct.pack(">I", len(image) + 8) + image
    MACOS.parent.mkdir(parents=True, exist_ok=True)
    MACOS.write_bytes(b"icns" + struct.pack(">I", len(body) + 8) + body)


if __name__ == "__main__":
    main()
