# ajazz_display

Out-of-tree Linux USB driver for the TFT panel on the Ajazz AK832 Pro
(Sonix SN32F299 family). On probe it draws a solid pink frame on the panel.

Module `ajazz_display`, version 0.4, GPL.

## Status

Builds clean against 7.2.3-arch1-3 (`make`, no warnings at `W=1`).

**The image upload path has not been run on hardware yet.** The protocol below
is taken from four independent reverse-engineering projects and cross-checked
against this machine's USB descriptors, but the actual byte sequence has not
been exercised. Test it with `tools/ajazz_upload.py` first — see Testing.

## USB layout

The keyboard spoofs Apple's vendor ID, so `lsusb` calls it an "Aluminium
Keyboard". Two devices on a normal desk share `05ac:024f`: the wired keyboard
(4 interfaces, bcdDevice 1.04) and the 2.4 GHz receiver (5 interfaces,
bcdDevice 1.21, product "2.4G Wireless Receiver").

The wired keyboard:

| Interface | Endpoints | Report descriptor | Role |
|---|---|---|---|
| 0 | `ep_81` | usage page 0x0001 | boot keyboard |
| 1 | `ep_82` | usage page 0x000C | consumer controls |
| 2 | `ep_03` OUT, `ep_84` IN | usage page 0xFF68, 64 B IN / **4096 B OUT** | image data pipe |
| 3 | `ep_06` OUT, no IN endpoint | — | control pipe (feature reports on EP0) |

Interface 3 has no interrupt IN endpoint, so usbhid refuses it:

```
usbhid 6-6:1.3: couldn't find an input interrupt endpoint
```

That is why this driver exists. usbhid leaves the interface unbound, there is
no hidraw node for it, and userspace cannot reach the control pipe on its own.

Interface 2, by contrast, is claimed by usbhid (via hid-apple, which binds on
the Apple VID alone). The probe detaches it and claims it, because the
per-chunk status report we have to read would otherwise be consumed by
usbhid's input polling. `needs_binding` is set so the USB core hands the
interface back to usbhid once this driver goes away.

**Only the wired link works.** The 2.4 GHz receiver exposes 32- and 64-byte
vendor interfaces with no 4096-byte output report, so the image path is
structurally absent over that link.

## Protocol

Commands are 64-byte HID *feature* reports on interface 3, report ID 0, so
byte 0 below is the first payload byte on the wire:

| Offset | Field |
|---|---|
| 0 | `0x04` command prefix |
| 1 | opcode |
| 2 | sub-command |
| 3-7 | 0x00 |
| 8-9 | little-endian count |
| 10-63 | 0x00 |

Image upload:

```
START     04 18 00 ...                              feature report, interface 3
          handshake read
IMAGE_CFG 04 72 03 ... LL HH ...                    feature report, interface 3
          handshake read; LL HH = chunk count, 9 for one frame
DATA      9 x 4096-byte chunks                      interrupt OUT 0x03, interface 2
          each chunk followed by a 64-byte read     interrupt IN  0x84, interface 2
SAVE      04 02 00 ...                              feature report, interface 3
          handshake read
```

The chunk read-back is required: the firmware does not commit a chunk to flash
until the host reads the status report it produces. The vendor driver uses a
300 ms timeout.

There is deliberately **no `0xF0` FINISH** packet. The vendor driver never
sends one, and on this firmware family it restarts the GIF player and breaks
persistence.

### Image payload

```
[256-byte header][frame 0 pixels][0xFF padding to a 4096-byte boundary]
```

The header is:

| Offset | Field |
|---|---|
| 0 | frame count, `1` for a static image |
| 1 | frame 0 delay, units of 2 ms, `0` for static |
| 2 + i | delay for frame i, capped at 255 |
| N+1..255 | `0xFF` |

There is no magic number, width, height or format field in it. The remainder
is `0xFF`, not `0x00` — that is what the firmware's buffer holds before the
driver fills it in.

Pixels are RGB565, little-endian, row-major, top-to-bottom, left-to-right,
32768 bytes for 128x128. One static frame is 256 + 32768 = 33024 bytes, padded
with `0xFF` to 9 chunks = 36864 bytes.

### Sources

| Project | Why it matters |
|---|---|
| [aar-rafi/aks075-linux](https://github.com/aar-rafi/aks075-linux) | Ghidra decompile of the vendor's `DeviceDriver.exe` plus a USB capture. Firmware-authoritative. |
| [gohv/EPOMAKER-Ajazz-AK820-Pro](https://github.com/gohv/EPOMAKER-Ajazz-AK820-Pro) | Ships working LCD upload. Uses 4123-byte chunks, no frame header, and a `0xF0` FINISH — treat as the alternate framing. |
| [CraigSDel/ajazz-ak820-config](https://github.com/CraigSDel/ajazz-ak820-config) | WebHID implementation with an explicit cross-check table of all three references. |
| [d991d/ajazz-control](https://github.com/d991d/ajazz-control) | AK980 V2 protocol document, including why the dongle cannot carry this traffic. |

Where they disagree, this driver follows aks075 (the decompile plus capture).
The disagreements are documented in `ajazz-ak820-config/docs/protocol-notes.md`.

## Build

```
make            # builds ajazz_display.ko against the running kernel
make clean
```

Needs the matching kernel headers. clang cannot build this against a gcc-built
kernel tree; use gcc.

## Testing

Load the module:

```
sudo insmod ajazz_display.ko
dmesg | tail
```

Expect `taking interface 2 over from usbhid`, then `36864 bytes in 9 chunks`,
then `pink frame committed`.

If the panel stays dark, test the protocol in userspace before suspecting the
driver — that is what `tools/ajazz_upload.py` is for. It drives the same two
interfaces through libusb, prints every acknowledgement the device returns,
and restores the kernel drivers on the way out:

```
sudo ./tools/ajazz_upload.py --list
sudo ./tools/ajazz_upload.py --color f81f
sudo ./tools/ajazz_upload.py --raw frame.rgb565   # 128x128 RGB565, 32768 bytes
```

Module parameter:

```
sudo insmod ajazz_display.ko take_data_interface=N   # control pipe only
```

## Open questions

1. **Panel geometry.** 128x128 is assumed. The 1.06" size and the image sizes
   are consistent with it, but if an upload lands and the picture is shifted,
   clipped or wrapped, this is the first thing to re-check.

2. **Chunk framing.** aks075 uses 4096-byte chunks with a 256-byte header and a
   per-chunk ACK; gohv uses 4123-byte chunks, no header, no ACK. gohv works on
   AK820 Pro, aks075 is decompiled from the vendor binary. This driver follows
   aks075.

3. **The `0xF0` FINISH packet.** Omitted here. If images appear but do not
   survive a power cycle, try adding it.

4. **Rendering still happens in `probe`.** The full upload is roughly 9 chunks
   plus 9 ACKs plus three control round trips, on the USB probe workqueue. It
   should move to its own workqueue; that needs `cancel_work_sync` handling on
   disconnect, so it wants hardware to test against.

5. **Resolution independent of colour depth.** Colour is assumed RGB565
   little-endian. If the picture appears but the colours are wrong, the byte
   order is the suspect, not the geometry.
