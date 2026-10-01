# Display modes, persistence and geometry

What the panel does with an uploaded frame once the host stops talking: which
page it lands on, whether it survives a power cycle, what that means for a
metrics refresh every few seconds, and the one open question that has to be
settled before any renderer work (panel geometry).

**Everything here is third-party evidence**, read from public reverse-engineering
projects and the vendor manual, and marked with confidence. None of it has been
confirmed on this project's hardware yet.

## 1. The clock and an uploaded image are separate pages, not layers

- Vendor manual for the AK832 Pro: `Fn` + `Del` opens the screen animation, and
  pressing it again returns to the main page; the same combo is listed as
  `Fn` + `Ins`. The main page is the one with the date/time and status.
- The AK832 Pro desktop application's README: "Uploading an image replaces the
  screen's animation. To see only the clock and status, hide it with Fn + Del."
- A macOS tool for the AK820 Pro: a synced clock is only visible when the screen
  is on its clock face, not while an image is displayed.

Taken together: the clock and a custom image are two pages the user switches
between, not two layers. The RTC keeps running either way.

**Bring-up consequence, worth writing down before the first upload.** If the
panel shows the clock after an upload, that is not a failed upload — the frame
is on the other page. Press `Fn` + `Del` (or `Fn` + `Ins`) before debugging the
protocol. A "nothing happened" report from this panel has more than one innocent
explanation.

## 2. A frame is a flash write, not a framebuffer update

- Per the AK35i V3 MAX protocol notes: "the firmware writes pixel data directly
  to non-volatile flash as each chunk is received. Skipping `CMD_SAVE` does not
  prevent pixel data from being written — animations persist regardless.
  `CMD_SAVE` commits the header metadata (frame count, delays, slot validity)."
- The AKS075 write-up is consistent: the per-chunk read-back "is required —
  without it, data doesn't persist to flash correctly", and its hardware table
  lists a PY25Q128HA 16 MB SPI flash.
- This project's module already performs that read-back after every chunk,
  because the firmware will not commit without it.

So `write()` to `/dev/ajazz_display` commits; it does not paint. Frames survive
a power cycle, which is the intended use — a picture uploaded once — and it is
what makes a refresh loop a different kind of operation from a UI repaint.

## 3. The panel plays animations itself, but cannot hold a multi-second cadence

- The per-frame delay field is one byte, in units of 2 ms, so the largest gap
  expressible inside an animation is 255 × 2 ms = 510 ms. Two sources state the
  unit explicitly and the implementations divide milliseconds by two.
- The AKS075 project's early failure is the clearest evidence of panel-side
  playback: with an incomplete upload, "images appeared for ~1 second, then the
  built-in 132-frame GIF animation resumed" — the firmware looping its own
  resident animation with no host involved.

Therefore a metrics display refreshed every few seconds cannot be expressed as
an animation; each update has to be a fresh single-frame upload, which is
exactly the sequence the module implements. The module does accept a
multi-frame image (a 33024-byte write) for anything at or below 510 ms per
frame, but nothing has exercised it.

## 4. No `0xF0` FINISH — already this project's choice

The decompile-derived sources are unambiguous: the vendor driver never sends
`04 F0` in the image path, and sending it restarts the GIF player and breaks
persistence. It is "end transaction, post-save cleanup" for lighting and
settings transactions, not for images. One AK820 Pro implementation does send it
and reports success, so the disagreement is real but model-specific; this
project follows the vendor path. `module/protocol.h` already documents the
omission.

## 5. Flash wear is unquantified — the honest statement is "nobody knows"

No surveyed project mentions endurance, erase cycles or a write budget. What can
be said is arithmetic: a static frame is 8-9 chunk writes, a refresh every two
seconds is roughly 40,000 uploads a day, and every five seconds still about
17,000. Whether the firmware erases a whole region per upload, rewrites only
changed sectors, or skips an identical frame is unknown.

Mitigations, cheapest first:

1. Refresh at the slowest cadence that still demonstrates the feature.
2. Redraw only when a rendered value actually changed, and compare in the
   renderer so an unchanged frame never reaches `write()`.
3. If the flash part can be identified, reason from its datasheet rather than
   from these projects.
4. Use the panel's own animation for anything that has to look live (≤ 510 ms
   per frame) and accept a static image for everything else.

## 6. Nobody refreshes frames on a timer, and connect-time work is clock-only

The AK832 Pro application re-syncs the clock when the cable is detected (a
toggle, on by default) and polls the connection every 2.5 s for status; it does
not re-upload images. Every other implementation is a one-shot CLI command. A
renderer that redraws metrics continuously is therefore a **novel use** of this
panel, not a mode the vendor software exercises — which is worth saying plainly
in an explanatory note rather than implying firmware support.

## 7. Geometry: 128x128 or 160x96? Settle this first

This project assumes 128x128, 32768 bytes per frame, inherited from the
AK820 Pro and AKS075 sources. Those devices enumerate as `0x0C45:0x8009`.

The one public project that targets this exact device — `05ac:024f`, named
"AJAZZ AK832 Pro" — uses `SCREEN_W = 160`, `SCREEN_H = 96`,
`FRAME_BYTES = 0x7800` (30,720 bytes), still in 4096-byte chunks. That was read
first-hand from a clone of the repository (`ak832/protocol.py:225-227`), not
taken on trust; the VID/PID match is `ak832/device.py:12`. See
`reference-diff.md` for the other two places that implementation disagrees with
this one.

If the panel is really 160x96, then a 32768-byte frame is 2048 bytes too long:
rows wrap at the wrong width, and the bottom of the drawn image is pushed into
padding and lost. Every visual symptom would be blamed on the transport.

## How to settle these on the real panel

| Test | What it settles |
|---|---|
| Upload a border-and-diagonal test pattern sized 128x128, then 160x96 | Geometry. A complete rectangle with an unbroken diagonal is the right size; a cut-off bottom or wrapped rows means try the other. |
| After an upload, press `Fn` + `Del` (and `Fn` + `Ins`) | Which page the frame landed on, and whether the clock is on the other page. |
| Unplug the cable, plug it back in, look at the panel with no module loaded | Persistence, and which page the firmware shows at power-on. |
| Upload a two-frame payload with delay 250 (500 ms) | Whether this model animates at all, and whether the delay unit is really 2 ms. |
| Re-upload the same frame at a fixed interval for a few minutes | Visible resets, flicker, or a stale/blank window between transactions. |
| Upload once, leave it for hours | Whether an image is replaced by the built-in animation on its own. |

## Still unknown

- Whether an upload can target a *page* so that clock and image are both
  visible, or whether a composite has to be drawn into the host frame (the only
  route known to work).
- Whether an upload auto-switches the panel to the animation page, or the user
  always has to press `Fn` + `Del`.
- Power-on page selection after an image has been stored.
- Whether the firmware de-duplicates an identical frame (which would make an
  unchanged-frame refresh free).
- What happens if a new START arrives mid-transaction.
- The measured floor on the interval between complete uploads.
