# cli

Development tools. These are not the product: they exist to bring the hardware
up and to exercise the two paths separately, before any daemon exists.

| Tool | Path it drives | Needs |
|---|---|---|
| `ajazz_upload.py` | raw USB through libusb: detaches the kernel driver from interfaces 2 and 3, claims both, runs the vendor sequence. Tries the protocol *without* the kernel module. | root, `libusb-1.0`, no module loaded (or it will detach it) |
| `ajazz_solid.py` | `/dev/ajazz_display`: opens the character device and writes one 32768-byte frame. Exercises the module end to end, framing included. | root, module loaded, keyboard on the cable |
| `ajazz_pattern.py` | neither, it only writes a file: generates a 32768-byte test pattern (border, diagonal, coloured corners, row ticks) for a given `--width`/`--height`. The way to settle the panel geometry and orientation by eye. | nothing |

The split matters when something does not work. If `ajazz_solid.py` shows a
picture, the module and the protocol are both fine and the problem is in the
renderer. If it fails but `ajazz_upload.py` succeeds, the module is at fault and
the protocol is not. If both fail identically, the protocol or the hardware
description is wrong.

    sudo ./cli/ajazz_upload.py --list
    sudo ./cli/ajazz_upload.py --color f81f
    sudo ./cli/ajazz_upload.py --raw frame.rgb565

    sudo ./cli/ajazz_solid.py --rgb 255,0,255
    sudo ./cli/ajazz_solid.py --raw frame.rgb565

    ./cli/ajazz_pattern.py --width 160 --height 96 --out /tmp/pattern.rgb565

Both upload tools take the same frame format: 128x128 RGB565, little-endian,
row-major, top-to-bottom, 32768 bytes. `--raw` is how you move a frame between
them, or from a renderer. `ajazz_pattern.py` produces that same 32768-byte
buffer whatever geometry it draws, padding with black, so a test pattern for
160x96 can be pushed through tools that only know about one frame size.

`ajazz_solid.py` carries a copy of the RGB565 conversion from
`module/protocol.h`, because user space cannot include a kernel header. If you
change the quantisation in one place, change it in the other: `make check` will
not catch that, and a mismatch shows up as wrong colours rather than an error.
