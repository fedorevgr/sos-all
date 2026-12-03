# daemon

Not written yet. This file records what is already decided and what is not, so
the directory is not an empty promise.

## The contract it has to meet (decided, from `module/`)

- Open `/dev/ajazz_display` once and keep it open: the interface claim lives for
  the life of the descriptor.
- Write exactly 30720 bytes of little-endian RGB565, row-major, top-to-bottom (160x96).
  The 256-byte header and the `0xFF` padding are the module's job -- do not
  reimplement the framing.
- Expect roughly 1-4 s per frame, and expect `write()` to block for that long.
  Plan the refresh loop around a snapshot every few seconds, not around a
  frame rate.
- Handle `-ENODEV` (panel unplugged, or none present) and `-EBUSY` (another
  process holds the node) rather than assuming success.
- Render into a 160x96 RGB565 buffer; text needs a small bitmap font, since the
  panel has no text mode.

## Not decided

| Question | Options | Why it matters |
|---|---|---|
| Language | Rust with no crates, C reusing the protocol constants, Python first and port later | Rust is the portfolio angle and builds offline if the font is hand-rolled; C could include `protocol.h` directly; Python gets to a working panel fastest. |
| Where metrics come from | `/proc/stat`, `/proc/meminfo`, `/proc/loadavg` read directly | The module deliberately exposes no telemetry: procfs is the kernel's mechanism for this, and a second ABI would be policy in ring 0. |
| What the panel shows | metrics only, clock only, or alternate between them | Depends on whether an uploaded image replaces the built-in clock display -- see `docs/display-modes.md`. |
| How often to redraw | fixed interval, or only when a value changes | Every frame is a fresh commitment with a 1-4 s cost, and possibly a flash write. |
| Privilege | root, or a udev rule granting a group access to a 0600 node | The node is 0600 today, so the daemon currently needs to be root. |

## What the first version should be

A single run that does the whole loop once and exits: read the metrics, render
one frame, write it, report how long the write took. That exercises the contract
end to end with no daemonisation, no configuration and no fonts beyond one
bitmap face, and it is the version worth showing before anything asynchronous
exists.
