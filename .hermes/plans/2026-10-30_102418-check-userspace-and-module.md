# Verify the kernel module and the user-space daemon end to end

## Goal

Prove, with real command output, that `module/` (kernel driver `ajazz_display`)
and `daemon/` (Rust renderer) each work and that they speak the same
`/dev/ajazz_display` ABI — after fixing the two defects that currently make that
impossible.

## Current context (all verified by inspection on this machine, 2026-10-30)

Repo root: `/home/fedorevgr/Desktop/Stuff/S7/OS` (branch `dev/geometry-160x96`, clean
except an untracked `daemon/output.bmp`).

Environment:

| Fact | Value |
|---|---|
| Kernel | `7.2.3-arch1-3` |
| Headers | `linux-headers 7.2.3.arch1-3`, `/lib/modules/$(uname -r)/build` exists |
| Compiler | gcc (clang cannot build this tree) |
| Rust | cargo 1.98.1 / rustc 1.98.1 |
| Python | `/usr/bin/python3` = 3.14.7 (use this absolute path under `pkexec`) |
| Root | **use `pkexec`, not `sudo`** — sudo prompts and cannot be driven non-interactively here |
| `dmesg` | restricted; read kernel log with `journalctl -k` |
| Wired keyboard | USB `6-6`, `05ac:024f`, `bcdDevice 0104`, **4** interfaces |
| 2.4 GHz dongle | USB `6-11`, same VID/PID, 5 interfaces — must stay unbound by this driver |
| Interface drivers now | `6-6:1.2 -> usbhid`, `6-6:1.3 ->` *(unbound, expected)* |
| `/dev/ajazz_display` | absent; module not loaded |

Two defects block the check:

1. **The module does not compile.** `module/main.c` defines
   `static struct usb_driver ajazz_driver` twice — line 75 and again at line 552.
   `make` fails:
   ```
   module/main.c:552:26: error: redefinition of 'ajazz_driver'
     552 | static struct usb_driver ajazz_driver = {
   module/main.c:75:26: note: previous definition of 'ajazz_driver' ...
   ```
   Deleting the second block (lines 552–557) makes the module build clean —
   verified by building a patched copy in `/tmp` (`ajazz_display.ko`, 952672 B,
   `modinfo` version 0.6, no undefined symbols, no modpost warnings).

2. **The module acceptance test TC-02 fails before it reaches the hardware.**
   `module/tests/test_put_frame.py` reads `assets/pattern_160x96.rgb565` and
   asserts `len == DISPLAY_FRAME_SIZE` (30720), but that asset is 32768 B: the
   first 30720 B are a correct 160x96 image (byte-identical to a conversion of
   `assets/reference/pattern_160x96.bmp`) followed by 2048 zero bytes of pad.
   The assertion fires, so the test never writes a frame.

Already green (no work needed, re-run as gates):

- `cargo check --manifest-path daemon/Cargo.toml --all-targets` — clean.
- `cargo test --manifest-path daemon/Cargo.toml` — 20 unit tests + 1 integration
  test (`test_solid_green_background_pipeline`) pass.
- ABI agreement: daemon sends 8-byte `AjazzUserPacket` + 30720-byte frame =
  30728 bytes in one `write()`; `module/main.c` accepts exactly
  `sizeof(pkt) + payload_len`, and `ajazz_handle_frame_raw()` requires
  `payload_len == DISPLAY_FRAME_SIZE` (30720). `daemon/src/protocol/abi.rs`
  mirrors `module/protocol.h` constants and asserts the same struct sizes.

Assumptions:

- The physical keyboard is plugged in as `6-6` (verified right now). If it is
  not, Gate B/C/E degrade to "no hardware" and the check is inconclusive.
- The panel shows the uploaded image only on its image page; if it stays on the
  clock, press `Fn`+`Del` (README, "Build and load").

## Architecture / approach

Three layers: ring-0 transport (`module/`, char device, mode 0600, one frame per
blocking `write()`), a pure ring-3 renderer (`daemon/`) that opens the node once
and keeps it open, and a Python acceptance suite (`module/tests/`) that drives
the node directly. So verification has three gates — build/load, module
acceptance on hardware, daemon on hardware — plus an ABI gate. Fix the compile
blocker first (nothing can load otherwise), then the test-asset bug, then run
the daemon against the live node, then unload and confirm usbhid came back.

## Tasks

Each task ends with a verification command whose expected output is written out.
Commit after each green task (`git add -A && git commit -m "..."`); do not commit
`daemon/target/`, `build/` or `*.rgb565` (already in `.gitignore`).

### Task 1 — Reproduce the module build failure (red)

```bash
cd /home/fedorevgr/Desktop/Stuff/S7/OS
make
```

Expected: exit status 2 and, in the output,
`module/main.c:552:26: error: redefinition of 'ajazz_driver'`.
This is the failing state Gate A must go green from.

### Task 2 — Delete the duplicate USB driver struct (green)

Edit `module/main.c`. The second definition sits between `ajazz_disconnect()` and
`ajazz_init()`; the first one (line 75) is the live one and is referenced by
`usb_register_driver()` in `ajazz_init()`.

`patch` with `old_string` (tabs matter):

```c
	dev_info(&interface->dev, "ajazz_display: control interface unbound\n");
}

static struct usb_driver ajazz_driver = {
	.name = "ajazz_display",
	.id_table = ajazz_id_table,
	.probe = ajazz_probe,
	.disconnect = ajazz_disconnect,
};

static int __init ajazz_init(void)
```

`new_string`:

```c
	dev_info(&interface->dev, "ajazz_display: control interface unbound\n");
}

static int __init ajazz_init(void)
```

Verify:

```bash
make
```

Expected tail:

```
  LD [M]  /home/fedorevgr/Desktop/Stuff/S7/OS/build/ajazz_display.ko
  BTF [M] /home/fedorevgr/Desktop/Stuff/S7/OS/build/ajazz_display.ko
```

Exit 0. Then:

```bash
ls -l build/ajazz_display.ko
modinfo build/ajazz_display.ko | head -6
```

Expected: the `.ko` exists (≈950 KB) and `modinfo` prints
`version: 0.6`, `name: ajazz_display`, `vermagic: 7.2.3-arch1-3 ...`.

Also re-check the C is warning-clean, because the module is what a grader reads:

```bash
make clean && make 2>&1 | grep -E 'warning|error' || echo "no warnings"
```

Expected: `no warnings`.

Commit: `fix(module): drop duplicated usb_driver definition`.

### Task 3 — Load the module and verify the device node

```bash
cd /home/fedorevgr/Desktop/Stuff/S7/OS
pkexec insmod "$PWD/build/ajazz_display.ko"
ls -l /dev/ajazz_display
journalctl -k --since "-2 min" | grep ajazz_display
```

Expected node: `crw------- 1 root root 10, <minor> ... /dev/ajazz_display`
(minor is dynamic). Expected journal, in this order:

```
ajazz_display: /dev/ajazz_display ready
ajazz_display 6-6:1.3: ajazz_display: control interface 3 bound; write 30720 bytes to /dev/ajazz_display for a frame
```

If instead you see `a panel is already registered, ignoring this one` twice, a
stale copy is resident — `pkexec rmmod ajazz_display` and repeat.

Confirm the driver took only the control pipe:

```bash
for i in 0 1 2 3; do printf '6-6:1.%s -> ' "$i"; basename "$(readlink -f /sys/bus/usb/devices/6-6:1.$i/driver 2>/dev/null || echo none)"; done
```

Expected: `1.0 -> usbhid`, `1.1 -> usbhid`, `1.2 -> usbhid`, `1.3 -> none`
(1.3 has no driver symlink until `open()` claims interface 2; `1.3` itself is the
control interface bound to `ajazz_display`, which shows as a driver *directory*
only when read via `ls -l /sys/bus/usb/devices/6-6:1.3/driver` → `driver` name is
`ajazz_display`; if the symlink is missing that is fine, the journal line above is
the authoritative evidence).

### Task 4 — Read telemetry straight from the node (ring 0 -> ring 3, no daemon)

```bash
pkexec /usr/bin/python3 -c '
import os, struct
fd = os.open("/dev/ajazz_display", os.O_RDWR)
buf = os.read(fd, 96)
print("bytes:", len(buf))
print(struct.unpack("<QIIIIQQQQQQQQQ", buf)[:5])
os.close(fd)
'
```

Expected:

```
bytes: 96
(3600, 120, 2, 0, 0)
```

These are the **hardcoded stub values** in `ajazz_read()` (module/main.c, "STUB"
block). A correct read with these numbers proves the read path and the struct
layout; it does not prove the metrics are real — see Risks. Non-zero uptime of
3600 is the tell-tale.

Also verify the write path rejects a bad packet, which proves the framing checks
are live:

```bash
pkexec /usr/bin/python3 -c '
import os, struct
fd = os.open("/dev/ajazz_display", os.O_RDWR)
try:
    os.write(fd, struct.pack("<IHH", 0x414A5A50, 1, 10) + b"\x00"*10)
except OSError as e:
    print("rejected:", e.errno, e.strerror)
os.close(fd)
'
```

Expected: `rejected: 22 Invalid argument` (kernel `-EINVAL` from the length
check) plus a journal line
`ajazz_display: FrameRaw expected 30720 bytes, got 10`.

### Task 5 — Run the module acceptance suite (red on TC-02)

```bash
cd /home/fedorevgr/Desktop/Stuff/S7/OS
pkexec env NON_INTERACTIVE=1 /usr/bin/python3 module/tests/run.py
```

Expected: TC-01 passes, TC-02 **fails** with
`AssertionError: 32768 != 30720 : Invalid test asset size`.
Capture that output — it is the red test for Task 6.

### Task 6 — Fix the padded test asset in `module/tests/test_put_frame.py`

Replace:

```python
        with open(asset_path, "rb") as f:
            frame_data = f.read()

        self.assertEqual(len(frame_data), DISPLAY_FRAME_SIZE, "Invalid test asset size")
```

with:

```python
        with open(asset_path, "rb") as f:
            frame_data = f.read()

        # assets/pattern_160x96.rgb565 is stored padded to 128x128 (32768 B):
        # 30720 B of 160x96 pixels followed by 2048 zero bytes. Only the first
        # DISPLAY_FRAME_SIZE bytes are the panel image.
        self.assertGreaterEqual(
            len(frame_data), DISPLAY_FRAME_SIZE, "Invalid test asset size"
        )
        padding = frame_data[DISPLAY_FRAME_SIZE:]
        self.assertEqual(padding, b"\x00" * len(padding), "Asset padding must be zero")
        frame_data = frame_data[:DISPLAY_FRAME_SIZE]
```

Then re-run the suite twice — once non-interactive, once interactive so the
operator confirms the panel:

```bash
pkexec env NON_INTERACTIVE=1 /usr/bin/python3 module/tests/run.py
```

Expected: `Ran 2 tests ... OK`.

```bash
pkexec /usr/bin/python3 module/tests/run.py
```

Answer `y` to both prompts. Expected: `OK` and, physically, the 160x96 test
pattern (1 px border + diagonal + coloured corners) on the panel; then the
keyboard RTC updated to the current time.

If the pattern appears sheared, stops 24 rows early, or repeats every 32 px, the
geometry is wrong — stop and re-open README "Open questions" #1 before touching
anything else.

Also keep the syntax gate green:

```bash
make check
```

Expected: `module/tests: ok`.

Commit: `test(module): accept 128x128-padded 160x96 pattern asset`.

### Task 7 — Re-run the daemon gates

```bash
cd /home/fedorevgr/Desktop/Stuff/S7/OS
cargo check --manifest-path daemon/Cargo.toml --all-targets
cargo test  --manifest-path daemon/Cargo.toml
```

Expected: `Finished` for the first; for the second
`test result: ok. 20 passed; 0 failed` (unit), `1 passed` (integration), and
`0 failed` for doc-tests. If the count changed because someone added tests,
record the new numbers rather than "fixing" them.

Note: `cargo test` now writes `daemon/target/`, which is gitignored. Tests use
`HeadlessWriter`, so they never touch `/dev/ajazz_display`.

### Task 8 — Run the daemon against the live panel, one tick

```bash
cd /home/fedorevgr/Desktop/Stuff/S7/OS
cargo build --manifest-path daemon/Cargo.toml
time pkexec env AJAZZ_CONFIG="$PWD/docs/examples/config.toml" \
    "$PWD/daemon/target/debug/ajazz-daemon" --once
```

Expected stdout (order may interleave, `env_logger` writes to stderr):
```
[INFO  ajazz_daemon] Ajazz Daemon starting with config /home/fedorevgr/.../docs/examples/config.toml
[INFO  ajazz_daemon::device] Opening display device: /dev/ajazz_display
[INFO  ajazz_daemon] Running in single-tick mode (--once)
[INFO  ajazz_daemon] Single tick completed.
```
Exit code 0, `real` between ~2 s and ~6 s (the frame upload blocks: 4 control
commands at 30 ms each plus 8 chunk status reads that time out at 300 ms).

Journal, for the same window:
```bash
journalctl -k --since "-1 min" | grep ajazz_display
```
Expected, in order:
```
ajazz_display: opened, interface 2 claimed, ready for frames
ajazz_display: frame committed            # pr_debug, only with dynamic debug on
```
(`taking interface 2 from usbhid` and `frame committed` are `pr_debug`/dev_info at
`dev_info` level for the claim; if absent, enable dynamic debug:
`pkexec bash -c 'echo "file display.c +p" > /sys/kernel/debug/dynamic_debug/control'`.)

Physical expectation: the panel shows the dashboard page — dark navy background,
title `System Dashboard`, and **fake** numbers (mem total 16384 MB, uptime 1h,
120 procs). Fake numbers are correct behaviour today: `ajazz_read()` returns a
stub.

Then verify the interface was handed back after the process exited:

```bash
basename "$(readlink -f /sys/bus/usb/devices/6-6:1.2/driver)"
ls /dev/hidraw* | wc -l
```

Expected: `usbhid`, and the hidraw count back to its pre-run value (11 on this
machine before the test).

### Task 9 — Verify exclusive access and continuous mode

Exclusive open (no daemon race needed):

```bash
pkexec bash -c 'exec 3<>/dev/ajazz_display || exit 9; exec 4<>/dev/ajazz_display; echo "BUG: second open succeeded"'
```

Expected: `bash: line 1: /dev/ajazz_display: Device or resource busy`, exit 1,
and journal `ajazz_display: already open by another process`.

Three-tick run, to prove the loop and the cadence:

```bash
cd /home/fedorevgr/Desktop/Stuff/S7/OS
timeout 20 pkexec env AJAZZ_CONFIG="$PWD/docs/examples/config.toml" \
    "$PWD/daemon/target/debug/ajazz-daemon"
```

Expected: `Starting ajazz-daemon core orchestrator...` once, no `Error during
daemon tick:` lines, and the panel image refreshing about once per second
(`update_interval_sec = 1`), with `timeout` ending it with exit 124. Each tick
takes 2–6 s, so expect ~2–4 visible updates in 20 s, not 20.

### Task 10 — Unload and prove the desk is back to normal

```bash
pkexec rmmod ajazz_display
ls /dev/ajazz_display 2>&1
lsmod | grep ajazz || echo "module unloaded"
journalctl -k --since "-1 min" | grep -E 'ajazz_display|usb 6-6' | tail -5
```

Expected: `No such file or directory`, `module unloaded`, and
`ajazz_display: unloaded`. `6-6:1.2` must still be `usbhid`, and the keyboard
must still type.

If `rmmod` reports `Module ajazz_display is in use`, a process still holds the
node: `pkexec fuser -v /dev/ajazz_display`, kill it, retry.

### Task 11 — Record the result

Append a short "Verification 2026-10-30" block to `README.md` under `## Status`
with: kernel version, `make` clean, the insmod journal lines, the two module
tests, the daemon `--once` wall time, and the three known caveats that the check
surfaced (stub telemetry, README's stale write-size table, padded asset). Do not
rewrite the rest of the README in this task.

Commit: `docs: record end-to-end verification of module and daemon`.

Optional, only if asked: the README interface table still claims `write()` takes
32768/33024 raw bytes and that `read()` is not implemented, and it references a
deleted `cli/` directory. That is real drift but a separate documentation task.

## Tests / validation

Gate table — run top to bottom, stop at the first red:

| Gate | Command | Pass criterion |
|---|---|---|
| A. Module builds | `make` | exit 0, `build/ajazz_display.ko` exists |
| B. Module loads | `pkexec insmod ... ; ls -l /dev/ajazz_display` | node exists, mode 0600, journal "control interface 3 bound" |
| C. Kernel ABI | Task 4 python one-liners | 96 bytes `(3600,120,2,0,0)`; bad packet → errno 22 |
| D. Module suite | `pkexec env NON_INTERACTIVE=1 python3 module/tests/run.py` | `Ran 2 tests ... OK` after Task 6 |
| E. Daemon tests | `cargo test --manifest-path daemon/Cargo.toml` | 20 + 1 pass, 0 fail |
| F. Daemon on hardware | `--once` under pkexec | exit 0, 2–6 s, journal "interface 2 claimed", panel shows dashboard |
| G. Exclusivity | double `exec N<>/dev/ajazz_display` | second fails `Device or resource busy` |
| H. Clean unload | `pkexec rmmod ajazz_display` | node gone, `6-6:1.2 -> usbhid`, keyboard types |

TDD notes: Tasks 1 and 5 are the red states (build failure, asset-size failure);
Tasks 2 and 6 are the minimal fixes; the re-run is the green state. Everything
else is an assertion on observable output, not "test it manually".

## Risks, tradeoffs, open questions

- **Ring-0 crash risk.** The module runs in kernel context; a bad pointer in the
  write path panics the machine instead of returning an error. Mitigations: the
  build is warning-clean first, run `insmod` from a real TTY (not inside an
  editor), keep `pkexec rmmod ajazz_display` ready, and accept that a reboot may
  be the recovery. Do not load the module on a machine with unsaved work.
- **Telemetry is a stub.** `ajazz_read()` returns fixed numbers, so the daemon
  renders plausible-looking but fake metrics. The pipeline is real; the data is
  not. Do not "fix" the renderer for this; the fix belongs in the kernel module
  (the TODO block lists the procfs-equivalent APIs) and is out of scope.
- **The panel may show its clock page.** A successful upload that is not the
  visible page looks exactly like a failed one; press `Fn`+`Del`.
- **Timing.** One `write()` blocks 1–4 s by design. Any test that assumes fast
  frames will look hung. `timeout 20` in Task 9 is deliberate.
- **usbhid takeover.** While the node is open, interface 2's hidraw node is gone
  and comes back on close (`device_attach()` in `ajazz_data_interface_release()`).
  Keyboard keys live on interfaces 0/1 and are unaffected. If `6-6:1.2` stays
  driverless after a crash, rebind:
  `pkexec sh -c 'echo 6-6:1.2 > /sys/bus/usb/drivers/usbhid/bind'`.
- **Receiver ambiguity.** Both the wired keyboard and the 2.4 GHz dongle answer
  `05ac:024f`; `ajazz_probe()` rejects anything whose configuration does not have
  exactly 4 interfaces, and the dongle has 5, so the panel cannot be locked out.
  If a future kernel changes `bNumInterfaces` for the wired device, probe starts
  failing with `-ENODEV` — check with
  `cat /sys/bus/usb/devices/6-6/bNumInterfaces` (must be 4).
- **pkexec ergonomics.** `pkexec` scrubs the environment; that is why every root
  command passes `env VAR=...` explicitly and uses absolute binary paths. If
  polkit refuses, run the task in an interactive root shell instead.
- **Interactivity.** TC-01/TC-02 verify the panel only by asking a human. With
  `NON_INTERACTIVE=1` a pass means "the kernel accepted the packet", not "the
  pixels are right". Task 6's interactive run is what closes that gap.
- **Open question (not this task):** should the module grow real telemetry, or
  should the daemon read `/proc` itself and the `read()` stub be deleted? The
  README argues for the latter ("mechanism, not policy"); the current code does
  the former. Resolve before the next feature.
