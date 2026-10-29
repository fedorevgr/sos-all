# Image load

How one frame travels from a renderer in ring 3 to the panel's flash, and what
each participant is responsible for. Grounded in `module/main.c`,
`module/display.c` and `module/protocol.h`; the byte values come from the
protocol section of the top-level `README.md`.

## Sequence

```mermaid
sequenceDiagram
    autonumber
    participant R as "renderer (ring 3)"
    participant D as "/dev/ajazz_display"
    participant C as "module: char device<br/>main.c"
    participant T as "module: transport<br/>display.c"
    participant U as "USB core + HCD"
    participant F as "SN32F299 firmware"

    R->>D: open(O_WRONLY)
    D->>C: ajazz_open()
    C->>U: device_release_driver() on interface 2 (usbhid)
    C->>U: usb_driver_claim_interface() interface 2
    U-->>C: claimed
    Note over C,U: the claim is held for the whole life of the fd,<br/>not per frame
    C-->>R: fd
    Note over R,C: -ENODEV if no panel, -EBUSY if already open

    R->>D: write(30720 bytes RGB565)
    D->>C: ajazz_write()
    C->>C: validate size (30720 or 30976, else -EINVAL)
    C->>C: memdup_user() the pixels
    C->>C: ajazz_frame_fill() header + pixels + 0xFF pad => 32768 bytes
    C->>T: ajazz_display_upload()

    T->>U: SET_REPORT "04 18 00" (START), feature report, interface 3
    U->>F: control transfer on EP0
    F-->>U: GET_REPORT handshake (may STALL; not fatal)
    Note over T,U: msleep(30) before and after the handshake read

    T->>U: SET_REPORT "04 72 03 00 00 00 00 00 08 00" (IMAGE_CFG, count = 8)
    U->>F: control transfer on EP0
    F-->>U: handshake
    Note over F: the firmware now expects exactly 8 chunks,<br/>it counts them and never re-syncs

    loop 8 chunks of 4096 bytes
        T->>U: interrupt OUT 4096 bytes, EP 0x03, interface 2
        U->>F: 64 x 64-byte packets
        T->>U: interrupt IN 64 bytes, EP 0x84, 300 ms timeout
        U-->>F: status report read
        Note over F: the chunk is committed to flash only<br/>after this read-back
        Note over T: a short write or a failed chunk aborts the sequence (EIO)
    end

    T->>U: SET_REPORT "04 02 00" (SAVE), feature report, interface 3
    U->>F: control transfer on EP0
    F-->>U: handshake
    Note over F: no 0xF0 FINISH packet: on this firmware family it<br/>restarts the GIF player and breaks persistence
    T-->>C: 0
    C-->>R: 30720 (bytes consumed)

    R->>D: close()
    D->>C: ajazz_release()
    C->>U: usb_driver_release_interface() interface 2
    C->>U: device_attach() so usbhid rebinds
    U-->>C: interface 2 back with usbhid
```

## Where the time goes

| Phase | Cost | Source |
|---|---|---|
| `SET_REPORT` + handshake, START | 2 x 30 ms | `AJAZZ_CMD_DELAY_MS`, `display.c` |
| `SET_REPORT` + handshake, IMAGE_CFG | 2 x 30 ms | same |
| `SET_REPORT` + handshake, SAVE | 2 x 30 ms | same |
| 9 x 4096-byte interrupt OUT transfers | microseconds to a few ms each | hardware |
| 9 x status read-back | up to 300 ms each if the device is slow | `AJAZZ_ACK_TIMEOUT_MS` |

So a frame is 180 ms of deliberate delays plus up to 2.7 s of waiting on the
device: the 1-4 s `write()` documented in the README is dominated by how quickly
the firmware answers, not by transfer size. 32768 bytes at USB 2.0 full speed
would be about 3 ms, which is why the delays, not the bandwidth, set the refresh
ceiling.

## Failure paths

| Failure | Where it surfaces | Result |
|---|---|---|
| No panel plugged in | `open()` | `-ENODEV`, no interfaces touched |
| Second renderer | `open()` | `-EBUSY` (exclusivity is the interface claim) |
| Wrong write size | `ajazz_write()` | `-EINVAL` before any USB traffic |
| Short chunk write | `send_data_chunk()` | `-EIO`, sequence aborted mid-frame |
| Device unplugged mid-frame | any transfer | negative errno, frame not committed, state freed on `disconnect()` |
| `rmmod` while a renderer runs | module refcount | unload blocks until `close()` |

## Notes and open questions

- Interface 2 is detached from usbhid for the whole life of the descriptor and
  handed back on `close()`. While a renderer runs there is no hidraw node for
  interface 2; the per-chunk status read is what makes that necessary.
- Every `write()` is a flash commit: the firmware writes pixel data to
  non-volatile flash as each chunk arrives and `SAVE` commits the header
  metadata. A refresh loop is therefore repeated flash writes; the wear question
  is unquantified, and the mitigations are in `docs/display-modes.md`.
- A frame that uploaded correctly can still be invisible: the built-in clock and
  an uploaded image are separate pages, switched with `Fn` + `Del` (`Fn` + `Ins`
  per the vendor manual). Check the page before debugging the protocol.
- The 256-byte header can describe a multi-frame animation (`frame_count` plus
  one delay byte per frame in units of 2 ms, so 2-510 ms per frame; a
  multi-second cadence cannot be expressed there). The module accepts that as a
  30976-byte write. Unexercised: see `docs/display-modes.md`.
