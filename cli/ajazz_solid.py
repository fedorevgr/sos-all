#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0
"""Push one solid frame to the panel through /dev/ajazz_display.

This is the smallest possible client of the character device, and it is what
replaced the module's r/g/b parameters: rendering lives in user space now, so
the module no longer knows what a colour is. It is also the reference for what
a rendering daemon has to write -- exactly 32768 bytes of little-endian RGB565,
row-major, top-to-bottom, left-to-right.

    sudo ./cli/ajazz_solid.py --rgb 255,0,255
    sudo ./cli/ajazz_solid.py --color f81f
    sudo ./cli/ajazz_solid.py --raw frame.rgb565

The write() blocks until the firmware has committed the frame (six command
delays plus nine per-chunk status reads), which is why this tool reports how
long it took.

This path needs the kernel module loaded and the keyboard on the cable. To test
the protocol without the module, use cli/ajazz_upload.py, which drives the
same interfaces directly through libusb.
"""

import argparse
import os
import struct
import sys
import time

DEVICE = "/dev/ajazz_display"

WIDTH = 128
HEIGHT = 128
FRAME_SIZE = WIDTH * HEIGHT * 2   # 32768

THRESHOLD = (1 << 8) - 1


def rgb_to_565(r, g, b):
    """Same quantisation as ajazz_pixel_from_rgb() in protocol.h: 5-6-5."""
    return (((r * 31 + THRESHOLD // 2) // THRESHOLD) << 11 |
            ((g * 63 + THRESHOLD // 2) // THRESHOLD) << 5 |
            ((b * 31 + THRESHOLD // 2) // THRESHOLD))


def parse_rgb(text):
    parts = text.split(",")
    if len(parts) != 3:
        sys.exit(f"--rgb wants three channels, got {text!r}")
    try:
        chan = [int(p) for p in parts]
    except ValueError:
        sys.exit(f"--rgb wants integers 0-255, got {text!r}")
    for c in chan:
        if not 0 <= c <= 255:
            sys.exit(f"--rgb channel out of range 0-255: {c}")
    return tuple(chan)


def color_frame(value):
    return struct.pack("<H", value) * (WIDTH * HEIGHT)


def raw_frame(path):
    with open(path, "rb") as fh:
        data = fh.read()
    if len(data) != FRAME_SIZE:
        sys.exit(f"{path} is {len(data)} bytes, expected {FRAME_SIZE} "
                 "(raw RGB565, little-endian, row-major)")
    return data


def main():
    ap = argparse.ArgumentParser(
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--device", default=DEVICE,
                    help=f"character device (default: {DEVICE})")
    group = ap.add_mutually_exclusive_group()
    group.add_argument("--rgb", metavar="R,G,B",
                       help="8-bit channels, e.g. 255,0,255")
    group.add_argument("--color", default="f81f",
                       help="RGB565 word, hex (default: f81f, pink)")
    group.add_argument("--raw", metavar="FILE",
                       help="raw 128x128 RGB565 frame, 32768 bytes")
    args = ap.parse_args()

    if args.raw:
        frame = raw_frame(args.raw)
        what = args.raw
    else:
        if args.rgb:
            value = rgb_to_565(*parse_rgb(args.rgb))
            what = f"rgb({args.rgb}) = 0x{value:04x}"
        else:
            try:
                value = int(args.color, 16)
            except ValueError:
                sys.exit(f"--color wants a hex word, got {args.color!r}")
            if not 0 <= value <= 0xFFFF:
                sys.exit(f"--color out of range 0x0000-0xffff: {args.color}")
            what = f"0x{value:04x}"
        frame = color_frame(value)

    try:
        fd = os.open(args.device, os.O_WRONLY)
    except OSError as exc:
        sys.exit(f"cannot open {args.device}: {exc}\n"
                 "Is the module loaded (sudo insmod ajazz_display.ko) and the "
                 "keyboard on the cable?")

    print(f"{args.device}: {WIDTH}x{HEIGHT} RGB565, {FRAME_SIZE} bytes, {what}")
    started = time.monotonic()
    try:
        written = os.write(fd, frame)
    except OSError as exc:
        sys.exit(f"write failed: {exc}")
    finally:
        os.close(fd)
    elapsed = time.monotonic() - started

    if written != FRAME_SIZE:
        sys.exit(f"short write {written}/{FRAME_SIZE}")
    print(f"committed in {elapsed:.2f}s")


if __name__ == "__main__":
    main()
