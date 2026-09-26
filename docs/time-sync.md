# Time sync: setting the panel's clock

How the host sets the RTC behind the panel's clock, as reverse-engineered by
other projects. **This project has not sent any of these bytes**: the sequence
below is third-party evidence, marked with confidence, and it is the reason the
module does not implement a time command yet (see "What this means for this
project").

## Sequence

Four feature reports on interface 3, no `0xF0` FINISH:

```mermaid
sequenceDiagram
    autonumber
    participant H as "host"
    participant T as "transport (module/display.c<br/>or libusb in cli/)"
    participant F as "SN32F299 firmware + RTC"

    H->>T: set time (not implemented in this project yet)
    T->>F: SET_REPORT "04 18 00 ..." (START)
    F-->>T: GET_REPORT handshake (payload unused)
    T->>F: SET_REPORT "04 28 00 ... 01 ..." (TIME_CFG / TIME_PREAMBLE)
    F-->>T: GET_REPORT handshake (payload unused)
    T->>F: SET_REPORT "00 01 5A YY MM DD HH mm ss 00 04 ... AA 55" (TIME_DATA)
    Note over F: report id is 0x00 here, not the 0x04 prefix:<br/>the 0x5A at byte 2 is the discriminator
    T->>F: SET_REPORT "04 02 00 ..." (SAVE: commits the RTC)
    F-->>T: GET_REPORT handshake
    Note over T,F: no 0xF0 FINISH - on the image path it restarts the<br/>GIF player and breaks persistence, so nobody sends it here
```

## Byte layouts

64-byte payloads, `SET_REPORT` class request on interface 3, `bmRequestType`
0x21, `bRequest` 0x09, `wValue` 0x0300 (report id 0). Byte indices below are
payload bytes, i.e. the first byte on the wire after the report id.

| Step | Bytes | Confidence | Notes |
|---|---|---|---|
| START | `04 18 00 ... 00` | high | byte 8 is `0x00` in some implementations, `0x01` in others — unresolved, see disagreements |
| TIME_CFG | `04 28 00 ... 01 ...` | high | byte 8 = `0x01`, "a data block follows, not an ack" |
| TIME_DATA | `00 01 5A YY MM DD HH mm ss 00 04 ... AA 55` | high for bytes 0-9 and 62-63 | see the field table below |
| SAVE | `04 02 00 ...` | high | commits the RTC. Distinct from `0x0E`, the general EEPROM commit |

`TIME_DATA` fields:

| Byte | Value | Meaning |
|---|---|---|
| 0 | `0x00` | report id of this packet (the `0x04` prefix is absent here) |
| 1 | `0x01` | LCD slot index, 1-based |
| 2 | `0x5A` | magic discriminator — what the firmware keys on |
| 3 | year − 2000, binary | saturation below 2000 differs per implementation |
| 4-8 | month 1-12, day 1-31, hour 0-23, minute 0-59, second 0-59 | all binary, **not** BCD |
| 9 | `0x00` | |
| 10 | `0x04`, or day of week | the single biggest disagreement, see below |
| 62-63 | `AA 55` | trailer |

Encoding is confirmed binary, not BCD: nine independent implementations agree
byte-for-byte on bytes 0-9 and the trailer, one of them byte-checked against a
Frida capture of the vendor driver on a physical keyboard.

## Handshakes and timing

| After | Read back? | Confidence |
|---|---|---|
| START | Usually not | medium |
| TIME_CFG | Yes — a `GET_REPORT` (0xA1 / 0x01 / 0x0300) whose payload is discarded | high |
| TIME_DATA | Disputed: omitted by some, issued by others | medium |
| SAVE | Yes | high |

Inter-packet delay in the sources ranges from 2 ms to 40 ms (10 ms in the
AK832 Pro implementation, 30 ms here, 40 ms in the decompile-derived one). No
source pins it down; sending too fast is reported to drop packets.

Failures are not fatal in any implementation, and none of them interprets the
read-back beyond one detail: the AK832 Pro implementation treats `0xFF` in the
status byte as "the keyboard asks for a retry" and retries up to three times.

## Disagreements between sources

| Question | Positions | What we would do |
|---|---|---|
| `TIME_DATA` byte 10 | Majority send constant `0x04`; two projects send the day of week (0 = Sunday) and keep part of their test suite on that; the AK832 Pro implementation leaves it `0x00` | Leave it `0x00` as the AK832 Pro reference does, until a test on our hardware says otherwise |
| START byte 8 | `0x00` (AK832 Pro reference, and consistent with this project's image path) vs `0x01` | `0x00` |
| Report-ID framing | One group uses `wValue` 0x0300 with `0x04` as payload byte 0; another uses `wValue` 0x0304 with the report id carrying the `0x04` | This project already uses `wValue` 0x0300 with `0x04` first, which is what the AK832 Pro reference does — no change |
| 64 vs 65-byte buffer | Some libraries model a 65-byte buffer whose first byte is the report id; others a 64-byte payload | We send 64 payload bytes, report id 0 |

## Provenance of the claims above

Read first-hand from a clone of `leonardofundora/ajazz-ak832-pro-control`
(the AK832 Pro reference), not only through a research summary:

- `ak832/device.py:12` — `(0x05AC, 0x024F)  # AJAZZ AK832 Pro (yes, it uses
  Apple's vendor ID)`, i.e. the same device this project drives.
- `ak832/protocol.py:59-60` — `time_preamble() = command(CMD_TIME, b8=0x01)`,
  with `CMD_TIME = 0x28`.
- `ak832/protocol.py:63-75` — `time_data()`: `p[0] = 0x00`, `p[1] = slot`
  (default 1), `p[2] = 0x5A`, `p[3] = year % 2000`, `p[4..8] = month, day, hour,
  minute, second`, `p[62], p[63] = 0xAA, 0x55`. **Bytes 9 and 10 are left at
  `0x00`** in the implementation that targets our device, while the majority of
  the other sources put `0x04` in byte 10.
- `ak832/protocol.py:26-31` — `CMD_SAVE = 0x02`, `CMD_START = 0x18`,
  `CMD_TIME = 0x28`, `CMD_IMAGE = 0x72`, and `CMD_FINISH = 0xF0` which is used
  for lighting only.

The remaining rows of the tables above come from a research pass over the other
projects' repositories and are reported as their statements, with the file and
line each one cited. They have not been re-read here.

## What this means for this project

- **Our existing framing is corroborated.** `send_feature_cmd()` in
  `module/display.c` sends 64 payload bytes with `wValue` 0x0300 and `0x04` as
  byte 0, which is exactly the framing the one public project that targets this
  keyboard model (VID:PID 05ac:024f) uses.
- **Time is policy, not mechanism**, by the same argument as image content: the
  host decides *what* the clock should say. If a time command is added, it
  belongs behind the existing char device as `unlocked_ioctl()` with a
  versioned time struct, not as a hardcoded sequence in `probe()`, and the
  transport in `display.c` grows a second transaction beside
  `ajazz_display_upload()`.
- **The transport is reusable.** The envelope is the same START/SAVE pair as an
  image upload, so a time transaction is four feature reports and no chunking.
- **Nothing here is verified on our hardware.** No public USB capture of an
  AK832 Pro clock sync exists; the byte layout rests on one project's reading of
  `DeviceDriver.exe`. Treat every byte above as a hypothesis to be confirmed by
  a capture before it goes into the module.
- The clock keeps running on its own after one sync; no implementation re-syncs
  on a timer, and the drifts-again remedy is a manual re-run. If this project
  ever syncs a clock, doing it on device connect is what the AK832 Pro
  application does.
