#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0
"""Generate a test pattern to settle the panel's geometry and orientation.

This project assumes a 128x128 panel, inherited from the AK820 Pro and AKS075
write-ups. The one public project that targets this exact keyboard
(05ac:024f, "AJAZZ AK832 Pro") uses 160x96. The two are not compatible: a
32768-byte frame drawn at 128 pixels wide, shown on a 160-pixel-wide panel,
shears diagonally in 32-pixel steps and loses its bottom quarter.

So draw a pattern whose correctness can be judged by eye:

    1 pixel white border, a full diagonal, four coloured corner blocks
    (white / red / green / blue clockwise from the top left) and a tick
    inside the left border every 16 rows.

    - the border is a complete rectangle and the diagonal is straight
      -> the --width/--height you asked for is right
    - the rectangle is a staircase, or the diagonal breaks into steps
      -> the row width is wrong, try the other geometry
    - a corner block is in the wrong place
      -> the frame is mirrored or rotated
    - the bottom of the pattern is missing or replaced by black
      -> the frame is being read as shorter than it is

The output is always FRAME_SIZE (32768) bytes, because that is what
/dev/ajazz_display and tools take. When --width/--height describe a smaller
image, the unused tail is filled with black, which is what makes a missing
bottom band visible.

    ./cli/ajazz_pattern.py                          # 128x128, the assumption
    ./cli/ajazz_pattern.py --width 160 --height 96  # the conflicting claim
    sudo ./cli/ajazz_upload.py --raw pattern-160x96.rgb565
"""

import argparse
import struct
import sys

FRAME_SIZE = 128 * 128 * 2   # what every consumer in this project requires

WHITE = 0xFFFF
RED = 0xF800
GREEN = 0x07E0
BLUE = 0x001F
BLACK = 0x0000

CORNER = 8                   # corner block size in pixels
TICK_EVERY = 16              # rows between ticks
TICK_LEN = 5


def fill(buf, width, x, y, value):
    offset = (y * width + x) * 2
    buf[offset:offset + 2] = struct.pack("<H", value)


def draw_pattern(width, height):
    """Render the test pattern for a width x height image, black-padded."""
    if width * height * 2 > FRAME_SIZE:
        sys.exit(f"{width}x{height} needs {width * height * 2} bytes, more than "
                 f"the fixed {FRAME_SIZE}-byte frame every tool takes")

    buf = bytearray(struct.pack("<H", BLACK) * (width * height))
    blank = bytearray(FRAME_SIZE - len(buf))

    # Border.
    for x in range(width):
        fill(buf, width, x, 0, WHITE)
        fill(buf, width, x, height - 1, WHITE)
    for y in range(height):
        fill(buf, width, 0, y, WHITE)
        fill(buf, width, width - 1, y, WHITE)

    # Diagonal, top-left to bottom-right, two pixels thick so it survives the
    # panel's own scaling.
    for y in range(height):
        x = round(y * (width - 1) / (height - 1))
        for dx in (0, 1):
            if x + dx < width:
                fill(buf, width, x + dx, y, WHITE)

    # Corner blocks, clockwise from the top left.
    blocks = ((0, 0, WHITE), (width - CORNER, 0, RED),
              (0, height - CORNER, GREEN), (width - CORNER, height - CORNER, BLUE))
    for bx, by, value in blocks:
        for y in range(by, by + CORNER):
            for x in range(bx, bx + CORNER):
                fill(buf, width, x, y, value)

    # Ticks inside the left border, to count rows off the panel.
    for y in range(0, height, TICK_EVERY):
        for x in range(2, 2 + TICK_LEN):
            if x < width - 1:
                fill(buf, width, x, y, WHITE)

    return buf + blank


def describe(buf, width, height):
    """Read back a few pixels so the generator's own output is checkable."""
    def px(x, y):
        o = (y * width + x) * 2
        return struct.unpack("<H", buf[o:o + 2])[0]

    mid = height // 2
    mid_x = round(mid * (width - 1) / (height - 1))
    return {
        "top-left": px(0, 0),
        "top-right": px(width - 1, 0),
        "bottom-left": px(0, height - 1),
        "bottom-right": px(width - 1, height - 1),
        "diagonal at mid-height": (mid_x, mid),
        "pixel on diagonal": px(mid_x, mid),
        "pixel off diagonal": px(mid_x + 6, mid),
        "first pixel of the tail": struct.unpack(
            "<H", buf[width * height * 2:width * height * 2 + 2])[0]
        if width * height * 2 < FRAME_SIZE else None,
    }


def main():
    ap = argparse.ArgumentParser(
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--width", type=int, default=128,
                    help="image width to draw (default 128)")
    ap.add_argument("--height", type=int, default=128,
                    help="image height to draw (default 128)")
    ap.add_argument("--out", metavar="FILE",
                    help="output file (default pattern-<W>x<H>.rgb565)")
    args = ap.parse_args()

    if args.width < CORNER + 2 or args.height < CORNER + 2:
        sys.exit("width and height must both be at least "
                 f"{CORNER + 2} pixels")

    path = args.out or f"pattern-{args.width}x{args.height}.rgb565"
    buf = draw_pattern(args.width, args.height)

    if len(buf) != FRAME_SIZE:
        sys.exit(f"internal error: built {len(buf)} bytes, want {FRAME_SIZE}")

    with open(path, "wb") as fh:
        fh.write(buf)

    used = args.width * args.height * 2
    print(f"{path}: {args.width}x{args.height}, {used} bytes of pattern, "
          f"{FRAME_SIZE - used} bytes black padding")
    for name, value in describe(buf, args.width, args.height).items():
        if isinstance(value, tuple):
            print(f"  {name}: {value}")
        elif value is None:
            print(f"  {name}: none (the pattern fills the frame)")
        else:
            print(f"  {name}: 0x{value:04x}")
    print(f"upload with: sudo ./cli/ajazz_upload.py --raw {path}")
    print(f"             sudo ./cli/ajazz_solid.py  --raw {path}")


if __name__ == "__main__":
    main()
