# Codebase weak spots: review and remediation plan

Scope: `module/` (kernel driver), `daemon/` (Rust renderer), `module/tests/`, build and repo hygiene.
Branch `dev/geometry-160x96` @ `882230e`, plus the uncommitted daemon changes.

## How graphify was used

> [!WARNING]
> The graph in `graphify-out/` is **stale**. It was built on macOS (`/Users/fedorevgr/.../sos-all`). `manifest.json` still lists the deleted `cli/*.py`. `.graphify_python` points to a uv path that doesn't exist on this machine, and `graphify` isn't installed here, so I couldn't regenerate the graph. I used the existing `GRAPH_REPORT.md` to find coupling hotspots, then read all ~3k lines of source by hand.

What the graph points to:
- **God nodes:** `DaemonApp` (11 edges), `device::open()` (9, highest betweenness), `open_chardev()`, `PageManager`. These are where policy and construction get mixed (see D2, D3, D9).
- **Kernel cluster (Community 2):** everything converges on `ajazz_display_upload()`, the single blocking path.
- **Isolated nodes** (`ConfigError`, `AppError`, `FontError`, `View`, `PageConfig`) are plain data and error types. They aren't a real problem.

---

## 1. Kernel module (`module/`)

| # | Sev | Where | Weak spot | Fix |
|---|---|---|---|---|
| K1 | **High** | `display.c` `ajazz_display_upload` / `ajazz_display_set_time` | **Flash wear.** Every frame and every time sync ends with `AJAZZ_OP_SAVE`, a flash commit. At the daemon's default 1 s interval that is about 86k commits a day; SPI-NOR flash is typically rated for about 100k cycles. | Enforce a minimum interval between commits in the kernel (rate-limit `SAVE`, return `-EAGAIN` or coalesce frames), and dedup frames in the daemon (D4). |
| K2 | **High** | `main.c` `ajazz_disconnect` | **Disconnect doesn't wait for in-flight I/O.** It sets `disconnected` under `ajazz_lock`, but writers check it under `io_mutex`. An upload in progress keeps issuing `usb_control_msg` after `disconnect()` returns, which breaks the USB core contract. | Take `d->io_mutex` in disconnect around setting `disconnected = true` (the usb-skeleton pattern). |
| K3 | **High** | `main.c` `ajazz_data_interface_take` / `_release` | **Device lock not held.** `usb_driver_claim_interface()` and `usb_driver_release_interface()` require the caller to hold the udev device lock. They're called from `open()` and `release()` without it. | Call `device_release_driver()` first (it takes the parent lock itself), then `usb_lock_device(udev)` → claim → `usb_unlock_device`. Same for release and `device_attach`. |
| K4 | Med | `main.c` `ajazz_release`, disconnect (data-interface branch) | `d->data` and `d->disconnected` are read and written with no lock from release, disconnect and the write path, so these paths race each other. | Protect both fields with `io_mutex`. |
| K5 | Med | `main.c` `ajazz_handle_frame_raw` | A 32 KiB `kmalloc` per frame is an order-3 allocation and can fail under fragmentation. | Allocate one payload buffer in `probe()` (or `open()`) and reuse it under `io_mutex`. |
| K6 | Med | `main.c` write handlers | `mutex_lock()` isn't interruptible and an upload blocks 1–4 s, so Ctrl-C and SIGTERM hang. | Use `mutex_lock_interruptible()` → `-ERESTARTSYS`. Optionally support `O_NONBLOCK` (`-EAGAIN` while busy). |
| K7 | Med | `main.c` `ajazz_read` | **Telemetry is a hard-coded stub** (uptime 3600, 120 procs, 16 GB). `read()` also ignores `*ppos`, so `cat` loops forever. | Decide which side owns telemetry (open question Q1). Either implement the TODO block or delete `read()` and let the daemon read `/proc`. |
| K8 | Med | `display.c` `send_feature_cmd` / `read_chunk_ack` | Handshake and chunk-ACK failures are swallowed, so a failed upload can still return "success". After a mid-upload error the firmware's state is undefined and there's no recovery or abort. | Count ACK failures and return `-EIO` above a threshold. Document that the next `START` resynchronises the firmware, and add a test for it. |
| K9 | Med | `protocol.h` | **No UAPI header.** The ABI lives in a kernel-only header and is copied by hand into `abi.rs` and `base.py`; the 128→160×96 migration had to touch all three. There's no version field and no way to query the geometry. | Split out `module/uapi/ajazz_display.h` using `__u*`/`__le*` types. Expose `width`/`height`/`abi_version` through sysfs attributes or a `GET_INFO` command. |
| K10 | Low | `main.c` `ajazz_write` | `magic`/`cmd`/`len` are compared host-endian, although the comments say little-endian. | Use `__le32`/`__le16` with `le*_to_cpu`. |
| K11 | Low | `display.c` `set_time` | Time fields aren't range-checked: a year above 2255 truncates, there are no month/day/hour checks, and the `day_of_week` convention isn't documented. | Validate ranges (`-EINVAL`) and document 0 = Sunday, or whatever the hardware actually uses. |
| K12 | Low | `main.c` miscdevice | Mode `0600` means the daemon must run as root. | Add a udev rule (`GROUP="ajazz", MODE="0660"`) and run the daemon unprivileged. |
| K13 | Low | `protocol.h` L14, L59 | Comments point to the deleted `cli/ajazz_upload.py`. | Reword them. |

## 2. Daemon (`daemon/`)

The ABI cross-check against `protocol.h` is **clean**: header 8 B, `FrameRaw=1`/`SetTime=3`, time payload 8 B, telemetry 96 B, frame 160×96 = 30720 B, no 128×128 leftovers.

| # | Sev | Where | Weak spot | Fix |
|---|---|---|---|---|
| D1 | **High** | `device/mod.rs` ~L37, `device/debug.rs` ~L14 | **Neither mode shows real metrics.** Real mode reads the kernel stub (K7); headless fills in only uptime. | Write a real `/proc` reader (`stat`, `meminfo`, `loadavg`) and use it in both modes. |
| D2 | **High** | `app/core.rs` L30, ~L80; `main.rs` ~L50 | **No reconnect.** If the device is missing or busy (ENODEV/EBUSY) at startup the daemon exits. After an unplug every write returns ENODEV forever and the device is never reopened. | Add a `DeviceSupervisor` that reopens with backoff (1 s up to 30 s) on ENODEV/EIO/ESHUTDOWN. |
| D3 | **High** | `core.rs` `dispatch_tick` ~L102 | A failing `sync_time()?` returns early, so no frame is ever drawn. It also retries every tick, and each retry costs several USB round trips. | Isolate the steps, apply a backoff on failure, and render with the last good telemetry. |
| D4 | **High** | `config.rs` L8 | The default `update_interval_sec = 1` and identical frames are re-sent, which drives K1. | Default to 10 s or more, clamp to at least 5 s, and skip the write when the frame hash hasn't changed. |
| D5 | Med | `core.rs` `run()` | A blocking 1–4 s `write()` runs on a tokio worker, and there's no SIGTERM handling. | Use `spawn_blocking` with `select!` on `tokio::signal`, or drop tokio for a plain loop. |
| D6 | Med | `app/time_sync.rs` | The resync policy uses `Instant`, which pauses during suspend, so DST, NTP and resume jumps go unnoticed. | Compare wall-clock and monotonic deltas, and force a resync on a jump or UTC offset change. |
| D7 | Med | `protocol/abi.rs` ~L57 | `Local::now()` is taken before about 100–700 ms of kernel round trips; the weekday convention is unverified. | Add a fudge offset or round up to the next second; add a byte-level test. |
| D8 | Med | `app/config_watch.rs` | Changes are detected by mtime only, so a half-written file can be applied and a deleted file is ignored silently. | Debounce, compare (mtime, len, inode) or a content hash, and log removal. |
| D9 | Med | `core.rs` `apply()` | Changes to `[device]` on reload are silently ignored. | Warn, or reopen through the supervisor (D2). |
| D10 | Med | `render/mod.rs` `set_theme` | On a font load failure the new `font_path` is stored anyway, so it's never retried; a bad font at startup kills the daemon. | Keep the old path on failure and fall back to the embedded font. |
| D11 | Med | `config.rs` L7, `main.rs` L7 | Relative defaults (`output.bmp`, `assets/font.ttf`): under systemd a root daemon writes `/output.bmp`. | Default `output_image` to `None` and resolve paths relative to the config file. |
| D12 | Med | `core.rs` tests | Tests write `output.bmp` into the crate directory and read the real `/proc/uptime`. | Use a temp dir and a mock telemetry source. |
| D13 | Med | tests | Missing coverage: chardev error mapping, reconnect, hot reload through a tick, `SetTime` byte layout. The config-watch test relies on `sleep(15ms)`, which is flaky. | Add the tests; use `File::set_modified`. |
| D14 | Med | `daemon/README.md` | Stale: it says "not written yet", has no AJZP header, and says there is no `read()`. | Rewrite it. |
| D15–D19 | Low | `abi.rs`, `chardev.rs`, `main.rs`, `debug.rs` | Implicit endianness. An `.expect` on the u16 length (fine now, panics if the geometry grows). No retry on EINTR. `AJAZZ_HEADLESS=0` still counts as true. `HeadlessWriter` checks length with `>=` and prints with `println!`. | `to_le_bytes`, a const assert, a retry loop, clap `env` parsing for the bool, an exact length check. |
| D20 | Low | `render/pages.rs` | No page rotation: `switch_to` is used only in tests. CPU jiffies are never turned into a percentage. | Add `rotate_interval_sec` and a CPU% view (delta between ticks). |
| D21 | Low | various | Dead code: `Painter::text`, accessor methods used only in tests, unused `Serialize` derives. | Remove it. |
| D22 | Low | `docs/examples/config.toml` L2 | Profane TODO comment; relative `font_path`. | Clean it up and document every key. |

## 3. Tests, build and repo hygiene

| # | Sev | Weak spot | Fix |
|---|---|---|---|
| R1 | Med | `module/tests` are hardware-only and confirmed by a human typing `y`. There are no negative tests (bad magic, wrong length, double-open `EBUSY`, unknown cmd), although these can be checked from errno alone. | Add `test_errors.py` with non-interactive errno assertions. |
| R2 | Med | The asset `pattern_160x96.rgb565` is 32768 B (padded to 128×128); `test_put_frame.py` works around it by slicing. `.gitignore` ignores `*.rgb565` while the assets are tracked (force-added). | Regenerate the asset at exactly 30720 B from the reference BMP and add a `!module/tests/assets/*.rgb565` exception. |
| R3 | Low | `graphify-out/` is committed (132 files, including `cache/`); it's stale and contains macOS paths. | Ignore `graphify-out/cache` and the `.graphify_*` files, or the whole directory. Regenerate the graph on this machine. |
| R4 | Low | `make check` only runs `py_compile`. There's no `cargo test`/`clippy` and no `checkpatch.pl`/`sparse` for the C code. | Extend `make check`: `cargo clippy -D warnings`, `cargo test`, `$(KDIR)/scripts/checkpatch.pl -f module/*.[ch]`, `make C=1`. |
| R5 | Low | The top-level `README.md` and `docs/sequence/*` still reference `cli/` and the old write sizes. | Do a documentation sweep. |
| R6 | Low | `.hermes/` is untracked, and there's a large set of uncommitted daemon changes. | Commit them or stash them before starting the remediation work. |

---

## Proposed execution order

```mermaid
flowchart LR
  P0["Phase 0: refresh graphify, commit WIP"] --> P1["Phase 1: safety (K1 D4 K2 K3 K4)"]
  P1 --> P2["Phase 2: robustness (D2 D3 K6 K8 D5)"]
  P2 --> P3["Phase 3: ABI hygiene (K9 K10 K11 D15-D16)"]
  P3 --> P4["Phase 4: telemetry (Q1 then K7 / D1)"]
  P4 --> P5["Phase 5: tests and CI (R1 R2 R4 D12 D13)"]
  P5 --> P6["Phase 6: docs and cleanup (D14 R5 K13 D21 D22 R3)"]
```

Each phase gets its own commit or commits on a new branch `fix/weak-spots`. Each phase is verified with `make && make check`, `cargo test`, and a hardware run of `module/tests/run.py`.

## Open questions

- **Q1. Who owns telemetry?** Either the kernel implements `read()` properly (K7), or `read()` is deleted and the daemon reads `/proc` (D1). The README's "mechanism, not policy" argues for the daemon reading `/proc`. Your coursework may require the kernel path.
- **Q2. Graphify.** Should I install `graphifyy` here (`pip install --user graphifyy`) and rebuild the graph before starting, or leave `graphify-out/` alone or remove it?
- **Q3. Scope.** All phases, or only Phase 1–2 (the High items)?
