# Differences from the only public AK832 Pro implementation

`leonardofundora/ajazz-ak832-pro-control` is the one public project that targets
**this** device — `ak832/device.py:12` lists `(0x05AC, 0x024F)  # AJAZZ AK832 Pro
(yes, it uses Apple's vendor ID)`. Everything else in the protocol notes comes
from AK820 Pro / AKS075 / AK980 sources, which enumerate as different hardware.

Where that project and this one disagree, this file lists the disagreement as a
**candidate to test**, not as a bug in either. Each entry was read directly from
the cloned source at the line shown (clone of 2026-09-26, `git clone --depth 1`).

## 1. Panel geometry: 160x96 against our 128x128

```python
ak832/protocol.py:225-227
SCREEN_W = 160
SCREEN_H = 96
FRAME_BYTES = SCREEN_W * SCREEN_H * 2  # RGB565 = 0x7800
```

0x7800 is 30,720 bytes, against this project's 32,768. A 32768-byte frame sent
to a 160x96 panel would be read as 30720 bytes of pixels: rows wrap at the wrong
width, so the picture shears in 32-pixel steps and the bottom quarter disappears
into padding.

This is the first thing to settle on hardware — `cli/ajazz_pattern.py --width
160 --height 96` exists for exactly that, and its border and diagonal make a
wrong row width obvious to the eye.

## 2. IMAGE_CFG byte 2: their slot index against our `0x03`

```python
ak832/protocol.py:235-236
def image_preamble(chunks: int, slot: int = 1) -> bytes:
    return command(CMD_IMAGE, b2=slot, b8=chunks & 0xFF, b9=(chunks >> 8) & 0xFF)
```

They send `04 72 01 <count>` for slot 1: byte 2 is a 1-based LCD slot index.
This project sends `04 72 03 <count>`, where `0x03` is `AJAZZ_IMAGE_CFG_SUB` in
`module/protocol.h`, taken from the AKS075 write-up as a sub-command.

Both cannot be true for one firmware. This is the single most likely reason for
an upload that is accepted without error and shows nothing: candidates are
`0x01`, `0x03`, or the chunk count field shifted. Worth a capture before
guessing — but if our first upload lands nowhere, try `0x01`.

## 3. Static frame delay: their minimum of 1 against our 0

```python
ak832/protocol.py:242-245
header = bytearray(b"\xff" * HEADER_BYTES)
header[0] = n
for i in range(n):
    header[1 + i] = max(1, min(255, int(delays_ms[i]) // 2))
```

Their header never contains a zero delay byte: a frame with a 0 ms delay becomes
`1` (2 ms), and their own defaults clamp to 30-500 ms. This project writes
`header[1] = 0` for a static frame, following the AKS075 note that "for a static
image: frame count = 1, delay = 0", interpreted as hold.

If a frame uploads and shows for about a second before the built-in animation
takes the screen back, this is the byte to revisit: `0` may mean "no delay,
advance immediately" on this firmware rather than "hold".

## 4. The data pipe: their hidapi write against our raw interrupt transfer

```python
ak832/protocol.py:13   # Images travel as output reports [0x00] + 4096 bytes on interface 2
ak832/device.py:176    if bulk.write(b"\x00" + chunk) < 0:
ak832/device.py:179    bulk.read(65, 200)  # keyboard acknowledgement; the driver reads it too
```

They go through hidapi, which requires a leading report-id byte in the buffer;
we issue a raw `usb_interrupt_msg()` of 4096 bytes on the interrupt OUT endpoint
of interface 2. The payload that reaches the device should be the same 4096
bytes, and the per-chunk read-back matches what this project already does.

Keep it in mind as a debugging lever rather than a known difference: if chunks
are rejected or committed without effect, the report-id byte or a hidraw-based
path is the first thing to try.

## What this project already matches, verified in their source

| Element | Theirs | Ours |
|---|---|---|
| Frame prefix | `p[0] = 0x04` (`protocol.py:36`) | `AJAZZ_CMD_PREFIX 0x04` |
| Count field | bytes 8-9, little-endian (`protocol.py:236`) | same |
| START | `0x18` (`protocol.py:29, 46`) | same |
| IMAGE_CFG opcode | `0x72` (`protocol.py:31`) | same |
| SAVE | `0x02` (`protocol.py:26, 50`) | same |
| `0xF0` FINISH | defined, sent only for lighting | omitted on the image path |
| Chunk size | `CHUNK_BYTES = 0x1000` (`protocol.py:229`) | 4096 |
| Payload padding | 0xFF to a 4096 boundary (`protocol.py:240, 248`) | same |
| Per-chunk read-back | `bulk.read(65, 200)` after every chunk | `read_chunk_ack()` |
| No FINISH in the image path | `upload_animation()` ends at `save()` | same |

So the envelope, the opcodes and the chunking all agree; the open differences
are the panel size, one byte of the IMAGE_CFG packet, and the static-frame delay
byte. Those three are worth settling on hardware in that order.
