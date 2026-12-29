"""Draws the logo of OKey, the letter Ô on a blue tile, into crates/okey/okey.ico.

Only needed when the logo changes: python deploy/logo.py (needs Pillow).
"""
import io
import math
import pathlib
import struct

from PIL import Image

SIZES = [16, 20, 24, 32, 40, 48, 64, 256]
SAMPLES = 8
BLUE, WHITE = (0x15, 0x65, 0xC0), (255, 255, 255)
# Coordinates run from 0 to 16 whatever the size.
HAT = [(5.5, 4.5), (8.0, 2.6), (10.5, 4.5)]


def distance(p, a, b):
    """Distance from a point to the segment a-b."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    t = max(0.0, min(1.0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy)))
    return math.hypot(p[0] - a[0] - t * dx, p[1] - a[1] - t * dy)


def color(p):
    """Color at a point; None outside of the tile."""
    half = 8 - 0.4 - 3.4
    corner = math.hypot(max(abs(p[0] - 8) - half, 0), max(abs(p[1] - 8) - half, 0))
    if corner > 3.4:
        return None
    ring = 2.15 <= math.hypot(p[0] - 8, p[1] - 9.7) <= 4.0
    hat = any(distance(p, a, b) <= 0.75 for a, b in zip(HAT, HAT[1:]))
    return WHITE if ring or hat else BLUE


def picture(size):
    """The logo with smooth edges."""
    image = Image.new("RGBA", (size, size))
    offsets = [(i + 0.5) / SAMPLES for i in range(SAMPLES)]
    for y in range(size):
        for x in range(size):
            hits = [color(((x + i) * 16 / size, (y + j) * 16 / size)) for i in offsets for j in offsets]
            seen = [c for c in hits if c]
            if seen:
                mean = tuple(round(sum(c[k] for c in seen) / len(seen)) for k in range(3))
                image.putpixel((x, y), mean + (round(255 * len(seen) / len(hits)),))
    return image


def main():
    """Writes every size as a PNG inside one .ico file."""
    pictures = []
    for size in SIZES:
        data = io.BytesIO()
        picture(size).save(data, "PNG", optimize=True)
        pictures.append(data.getvalue())
    header, offset = struct.pack("<HHH", 0, 1, len(SIZES)), 6 + 16 * len(SIZES)
    for size, data in zip(SIZES, pictures):
        header += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    target = pathlib.Path(__file__).parent.parent / "crates" / "okey" / "okey.ico"
    target.write_bytes(header + b"".join(pictures))
    print(target, target.stat().st_size, "bytes")


if __name__ == "__main__":
    main()
