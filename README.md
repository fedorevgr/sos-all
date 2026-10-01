# ajazz_display

Out-of-tree Linux USB driver for the TFT panel on the Ajazz AK832 Pro
(Sonix SN32F299 family). It exposes the panel as `/dev/ajazz_display`, and any
process that writes one 128x128 RGB565 frame to it gets that frame on the
display.

Module `ajazz_display`, version 0.6, GPL.

## Status

Working end to end on the target machine: kernel 7.2.3-arch1-3, wired keyboard
`05ac:024f` `bcdDevice 1.04`.

- `make` builds `module/ajazz_display.ko` clean, no warnings at `W=1`.
- `insmod` registers the driver and creates `/dev/ajazz_display`. The panel stays
  black until something writes a frame; the USB interfaces are not touched until
  then.
- `sudo ./cli/ajazz_solid.py --rgb 255,0,255` opens the device, takes interface 2
  from usbhid and commits the frame. The panel shows the colour.

From `journalctl -k` (`dmesg` is restricted here), one open and one frame:

```
ajazz_display: /dev/ajazz_display ready
ajazz_display 6-6:1.3: ajazz_display: control interface 3 bound; write 32768 bytes to /dev/ajazz_display for a frame
ajazz_display 6-6:1.3: ajazz_display: taking interface 2 from usbhid
ajazz_display: opened, interface 2 claimed, ready for frames
```

and the tool reports the frame size and where it got the pixels, then the elapsed
time once the write returns.

The commit itself is `pr_debug`, so it is not in a default log; `write()` returning
32768 is the evidence that it landed. To see it anyway, turn dynamic debug on as
described under Build and load.

Three separate opens each logged `taking interface 2 from usbhid`, which means
usbhid had re-bound the interface in between every time. That is the release path
working on hardware, not just the claim path.

**What is verified is one solid colour, and a solid colour is the one image that
cannot tell you whether the geometry is right**: every pixel is identical, so a
shear or a missing strip is invisible. Panel geometry is still open (question 1)
and `cli/ajazz_pattern.py` is what settles it.

## Layout

```
Makefile          build entry point: make, make clean, make check, make docs
module/           the kernel module: main.c (char device, lifecycle),
                  display.c (USB transport), protocol.h (wire format),
                  its own kbuild Makefile
cli/              development tools run by hand during bring-up
daemon/           the renderer -- not written yet, read daemon/README.md first
docs/architecture/ C4 sources in PlantUML: L0 context, L1 containers,
                  L2 components (the daemon and the module)
docs/sequence/    sequence diagrams and protocol notes, indexed by its README
docs/out/         rendered diagrams, written by `make docs`
```

What goes where: ring-0 code in `module/`, tools a human runs during bring-up in
`cli/`, the renderer in `daemon/`, and explanations, sequences and open
questions in `docs/`. The module builds to `module/ajazz_display.ko`. This file
stays the single entry point rather than turning into a manual; the detail lives
in the per-directory READMEs.

## Architecture: mechanism in ring 0, policy in ring 3

The module owns the two USB pipes and nothing else. It claims the control
interface, streams bytes to the panel, and reads back the per-chunk status the
firmware waits for. It does not draw, does not format text, does not know what a
font is, and does not read system metrics.

Everything about what the panel *shows* -- colours, layout, refresh interval --
is decided in user space and arrives through the character device. The split
follows the usual mechanism/policy line: rendering changes constantly and is
where the bugs are, and a bad pointer there should be a `SIGSEGV` in an
unprivileged process, not a kernel panic.

```
        user space                          kernel space
  ┌───────────────────────┐          ┌──────────────────────────────┐
  │ renderer / daemon     │          │ ajazz_display                │
  │  - reads /proc/stat,  │          │  - claims interface 3 (EP0   │
  │    /proc/meminfo      │          │    feature reports) and 2    │
  │  - rasterises text    │          │  - 4096-byte chunk streaming │
  │    into 128x128 RGB565│          │  - per-chunk status read     │
  │  - write(32768 bytes) ├─────────►│  - wraps in header + padding │
  └───────────────────────┘  /dev/   │  - START/IMAGE_CFG/SAVE      │
                             ajazz_  └──────────────────────────────┘
                             display
```

Note what is *not* in the kernel: the metrics. `/proc/stat` already reports
`procs_running` and `procs_blocked`, `/proc/meminfo` the memory figures, and
`/proc/loadavg` the load. Walking `task_struct` under RCU to recompute what
procfs publishes is exactly the policy-in-ring-0 mistake this split avoids, so
the renderer opens those files itself.

### Interface: `/dev/ajazz_display`

A `miscdevice`, so the node appears without a manual `mknod`. Mode 0600: opening
it needs root, and there is no `chown` hook yet (a udev rule is the usual fix if
that becomes annoying).

| Operation | Behaviour |
|---|---|
| `open()` | `-ENODEV` if no panel is present, `-EBUSY` if another process already has it. On success it claims interface 2 from usbhid and holds it until `release()`. |
| `write()` | Exactly `32768` bytes (`DISPLAY_FRAME_SIZE`) of little-endian RGB565, row-major, top-to-bottom: one complete static frame. `33024` bytes (`DISPLAY_IMAGE_SIZE`) are also accepted -- a complete image including its own 256-byte header, for animations. Anything else is `-EINVAL`. Returns the byte count once the frame is committed. |
| `release()` | Hands interface 2 back to usbhid. |

The write blocks for the duration of the upload: six command delays plus nine
per-chunk status reads, so roughly 1-4 s per frame. That is a property of the
firmware handshake, not of this interface, and it is the reason refresh rates
are measured in seconds.

The 256-byte header and the `0xFF` padding are built in the kernel, because they
are wire framing and `protocol.h` owns them. The user-space contract is only
"32768 bytes of pixels".

Exclusive access is the USB interface claim itself rather than an extra mutex:
`open()` takes interface 2, `release()` gives it back, and a second process gets
`-EBUSY`. Holding the claim for as long as the descriptor is open, instead of
per frame, means a daemon pushing frames does not detach and reattach usbhid
around every one of them.

`read()` is deliberately not implemented -- see the note on metrics above.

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

It is therefore left unbound and has no hidraw node -- but "userspace cannot
reach it" would be the wrong conclusion: libusb detaches whatever holds an
interface and claims it directly, and that is how this protocol was brought up in
the first place, entirely from ring 3. The honest reason this module exists is
that the two pipes need one privileged owner:

- the 4096-byte data pipe has to be taken away from usbhid, because the
  per-chunk status report on `ep_84` would otherwise be consumed by its input
  polling, and it has to stay ours for as long as the frames keep coming;
- a frame is nine 4096-byte transfers plus their status reads, and the firmware
  counts chunks from `IMAGE_CFG` and never re-syncs, so a competing reader
  mid-sequence corrupts the image rather than merely stealing a report.

Interface 2, by contrast, is claimed by usbhid (via hid-apple, which binds on
the Apple VID alone). `open()` detaches it and claims it, `release()` gives it
back, so the keyboard is never in a half-driven state for longer than one
program's run. It is handed back with `device_attach()`. Clearing the binding is
not self-healing: the only caller of `usb_unbind_and_rebind_marked_interfaces()`
is the hub reset path, so a `needs_binding` flag is never acted on here.

**Only the wired link works.** The 2.4 GHz receiver exposes 32- and 64-byte
vendor interfaces with no 4096-byte output report, so the image path is
structurally absent over that link. Both devices are usually plugged in at once,
and the character device is a single global node, so `probe()` refuses any
device that does not declare exactly `AJAZZ_INTERFACES_WIRED` (4) interfaces --
without that check whichever of the two probed first would take the slot and
lock the real panel out.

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

In code that pixel is `ajazz_pixel_t` in `protocol.h`: a typedef for `u16`, the
RGB565 word as it goes on the wire, little-endian so the low byte goes first.

A bitfield struct was tried and dropped. Bitfield order inside a storage unit is
implementation-defined, so correctness would depend on an `__LITTLE_ENDIAN_BITFIELD`
guard, and because reading a bitfield is never a constant expression the layout
cannot be asserted at compile time either. A typedef plus one arithmetic
expression is portable and checkable, and compiles to the same instructions.

`struct ajazz_rgb` holds a colour the way a caller thinks about it, and
`ajazz_pixel_from_rgb()` -- a `static inline` in the same header -- quantises it
to the panel's 5-6-5:

    struct ajazz_rgb color = { .r = 255, .g = 0, .b = 255 };
    ajazz_pixel_t pixel = ajazz_pixel_from_rgb(color);   /* 0xF81F */

Nothing in the module calls it any more: frames are produced in user space, and
`cli/ajazz_solid.py` carries a copy of the same arithmetic so a colour picked
there and a colour picked in C agree. The transfer is quantised by *scaling*
each channel across its range. An earlier version of this masked the low 5 or 6
bits of the channel and shifted them into place, which is right for the extremes
0 and 255 -- everything the old module parameters were ever given -- and renders
`rgb(128, 128, 128)` as pure black. If a frame ever looks too dark, that
conversion is the first suspect.

Full red plus full blue, the brightest pink the panel can show, is 0xF81F; mid
grey is 0x8410.

### Sources

| Project | Why it matters |
|---|---|
| [aar-rafi/aks075-linux](https://github.com/aar-rafi/aks075-linux) | Ghidra decompile of the vendor's `DeviceDriver.exe` plus a USB capture. Firmware-authoritative. |
| [gohv/EPOMAKER-Ajazz-AK820-Pro](https://github.com/gohv/EPOMAKER-Ajazz-AK820-Pro) | Ships working LCD upload. Uses 4123-byte chunks, no frame header, and a `0xF0` FINISH — treat as the alternate framing. |
| [CraigSDel/ajazz-ak820-config](https://github.com/CraigSDel/ajazz-ak820-config) | WebHID implementation with an explicit cross-check table of all three references. |
| [d991d/ajazz-control](https://github.com/d991d/ajazz-control) | AK980 V2 protocol document, including why the dongle cannot carry this traffic. |

Where they disagree, this driver follows aks075 (the decompile plus capture).
The disagreements are documented in `ajazz-ak820-config/docs/protocol-notes.md`.

## Build and load

```
make                                     # builds module/ajazz_display.ko
make check                               # syntax-checks cli/*.py
make docs                                # renders docs/architecture into docs/out
sudo insmod module/ajazz_display.ko
dmesg | tail
sudo rmmod ajazz_display
```

Expect, in order:

```
ajazz_display: /dev/ajazz_display ready
ajazz_display: control interface 3 bound; write 32768 bytes to /dev/ajazz_display for a frame
```

That is all `insmod` does now: the panel stays black until something writes a
frame, and the interfaces are not touched until then. Then push one:

```
sudo ./cli/ajazz_solid.py --rgb 255,0,255
```

and expect these two lines from `dmesg` plus the tool's own timing:

```
ajazz_display: taking interface 2 from usbhid
ajazz_display: opened, interface 2 claimed, ready for frames
```

```
/dev/ajazz_display: 128x128 RGB565, 32768 bytes, rgb(255,0,255) = 0xf81f
committed in N.NNs
```

The timing is dominated by the per-chunk status reads, which time out at 300 ms
each: a frame takes as long as the device is slow to answer, so the number is
whatever the panel says it is.

Per-frame progress is `pr_debug`, not `pr_info`, so that a renderer pushing
frames every few seconds does not fill the ring buffer. To watch it anyway:

    sudo bash -c 'echo "file display.c +p" > /sys/kernel/debug/dynamic_debug/control'

If the panel shows its clock instead of your frame, press `Fn` + `Del`: the
clock page and an uploaded image are separate pages (`Fn` + `Ins` per the vendor
manual), and a successful upload that is simply not the visible page looks
exactly like a failed one. See `docs/sequence/display-modes.md`.

`rmmod` while the node is open blocks until the process closes it, because the
file operations hold a module reference.

Needs the matching kernel headers. clang cannot build this against a gcc-built
kernel tree; use gcc.

## Error behaviour

| What happens | What you get |
|---|---|
| `open()` with no keyboard on the cable | `-ENODEV` |
| `open()` while another process holds the node | `-EBUSY` |
| `write()` of any size other than 32768 or 33024 | `-EINVAL`, and a `pr_err` naming the two sizes |
| Writing while the keyboard is unplugged mid-frame | the transfer fails, `write()` returns a negative errno, and the frame is not committed |
| `rmmod` with the node open | the unload waits for `close()` |

## Parameters

| Parameter | Default | Meaning |
|---|---|---|
| `take_data_interface` | Y | claim interface 2 from usbhid on `open()`; `N` binds the control pipe only, and `write()` then fails with `-ENODEV` |

There are no colour parameters any more. They were the last piece of rendering
policy in the module; `cli/ajazz_solid.py --rgb 255,0,0` is the replacement,
and it goes through exactly the same `write()` path a daemon would.

Channels are quantised to 5-6-5 bits, which is all the panel shows, by scaling
rather than truncation (see above). If the image appears but the colours are
wrong, the byte order is the suspect, not the arithmetic.

## Pitfalls found on hardware

Both of these cost a debugging session, so they are written down.

- **`-EAGAIN` (-11) from `usb_control_msg()` means the transfer buffer is on the
  kernel stack.** `usb_hcd_map_urb_for_dma()` refuses to DMA-map it:

      } else if (object_is_on_stack(urb->transfer_buffer)) {
              WARN_ONCE(1, "transfer buffer is on stack\n");
              ret = -EAGAIN;
      }

  Every buffer handed to `usb_control_msg()` or `usb_interrupt_msg()` here is
  `kmalloc`ed for exactly that reason. The original version passed a stack
  `struct ajazz_cmd_packet`, which failed on the very first transfer before a
  single byte was sent. `dmesg | grep "on stack"` finds the warning.

- **`needs_binding` does not rebind anything on its own.**
  `usb_driver_release_interface()` clears the binding and nothing further
  happens; the flag is only read by the hub's reset path
  (`usb_unbind_and_rebind_marked_interfaces()` has one caller, in
  `drivers/usb/core/hub.c`). An interface released this way sits driverless, and
  its hidraw node never comes back. Use `device_attach()`, which is what the
  sysfs `bind` attribute does.

## Open questions

1. **Panel geometry - settle this before anything else.** 128x128, 32768 bytes
   per frame, is inherited from the AK820 Pro and AKS075 write-ups. Those
   devices enumerate as `0x0C45:0x8009`. The one public project that targets
   *this* device (`05ac:024f`, "AJAZZ AK832 Pro") draws a **160x96** image,
   30720 bytes per frame, still in 4096-byte chunks. If 160x96 is right, a
   32768-byte frame shears in 32-pixel steps and loses its bottom quarter.
   `cli/ajazz_pattern.py --width 160 --height 96` generates a pattern whose
   border and diagonal make the answer obvious on the panel; see
   `docs/sequence/display-modes.md`.

2. **Chunk framing, and one byte of IMAGE_CFG.** aks075 uses 4096-byte chunks
   with a 256-byte header and a per-chunk ACK; gohv uses 4123-byte chunks, no
   header, no ACK. gohv works on AK820 Pro, aks075 is decompiled from the vendor
   binary, and this driver follows aks075. But the one public implementation for
   *this* device model agrees with us on the envelope, the opcodes, the chunk
   size and the per-chunk read-back, and still differs in two places:
   `IMAGE_CFG` byte 2 is a 1-based slot index (`04 72 01`) where we send
   `0x03`, and a static frame's delay byte is never zero there. An upload that
   is accepted and shows nothing should try that byte first. Details and line
   references in `docs/sequence/reference-diff.md`.

3. **The `0xF0` FINISH packet.** Omitted here. If images appear but do not
   survive a power cycle, try adding it.

4. **Rendering has moved out of the kernel.** `probe()` no longer draws
   anything; see the architecture section. The remaining question here is
   whether holding interface 2 for the whole life of the open descriptor is
   acceptable: while a renderer runs, that interface has no hidraw node. The
   per-chunk status report needs it gone during a frame anyway, so the cost is
   only the idle window between frames -- but it is a deliberate trade, not an
   accident. The claim/release cycle itself is now confirmed on hardware: three
   consecutive opens each logged `taking interface 2 from usbhid`, so the
   interface was re-bound to usbhid between every one of them.

5. **Refresh rate ceiling.** One commit is six command delays plus nine status
   reads, so 1-4 s per frame. A system monitor on this panel updates every few
   seconds and cannot do better; that is the firmware's handshake, not the
   driver's inefficiency. If a faster path exists, it is in the unverified
   parts of the protocol (the `0xF0` FINISH and the alternate chunk framing),
   not in the module. Note also that each refresh is a flash commit -- the
   firmware writes pixel data to non-volatile flash as chunks arrive -- so a 2 s
   cadence is on the order of 40,000 uploads a day, and no public source
   quantifies this panel's write endurance. Redraw only when a value changes,
   and use the panel's own animation (2-510 ms per frame, played from flash) for
   anything that has to look live.

6. **One panel per boot.** The character device is a single global node, so a
   second keyboard with a panel is refused with `-ENODEV` and logged. Per-device
   nodes would mean `device_create()` and a minor per probe instead of a fixed
   `miscdevice`.

7. **No metrics in the module, by design.** If the assignment ever needs ring-0
   collection of kernel data, `/proc` is still the better place for it; the
   module would only add an ABI to maintain.
