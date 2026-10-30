# Graph Report - OS  (2026-10-30)

## Corpus Check
- 43 files · ~18,747 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 17 file(s) not represented in the graph (top: .puml 5, (none) 4, .bmp 3)

## Summary
- 481 nodes · 824 edges · 25 communities (21 shown, 4 thin omitted)
- Extraction: 99% EXTRACTED · 1% INFERRED · 0% AMBIGUOUS · INFERRED: 12 edges (avg confidence: 0.89)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `3dd3cf59`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- Telemetry
- Rgb565Frame
- abi.rs
- telemetry.c
- canvas.rs
- BaseDeviceTest
- main.c
- core.rs
- config.rs
- ajazz_telemetry
- ajazz_display
- protocol.h
- Display modes, persistence and geometry
- ajazz_handle_frame_raw
- Image load
- Differences from the only public AK832 Pro implementation
- ajazz_display Kernel Module Tests
- Time sync: setting the panel's clock
- display.c
- daemon
- docs
- ajazz-daemon
- sandbox

## God Nodes (most connected - your core abstractions)
1. `Telemetry` - 27 edges
2. `DeviceError` - 22 edges
3. `DaemonApp` - 20 edges
4. `Rgb565Frame` - 18 edges
5. `ajazz_telemetry` - 17 edges
6. `KeyboardDevice` - 14 edges
7. `PageManager` - 13 edges
8. `ajazz_time_packet` - 13 edges
9. `AppError` - 11 edges
10. `Config` - 11 edges

## Surprising Connections (you probably didn't know these)
- `Failure paths` --references--> `ajazz_write()`  [INFERRED]
  docs/sequence/image-upload.md → module/main.c
- `What this means for this project` --references--> `send_feature_cmd()`  [INFERRED]
  docs/sequence/time-sync.md → module/display.c
- `Failure paths` --references--> `send_data_chunk()`  [INFERRED]
  docs/sequence/image-upload.md → module/display.c
- `What this project already matches, verified in their source` --references--> `read_chunk_ack()`  [INFERRED]
  docs/sequence/reference-diff.md → module/display.c
- `What this means for this project` --references--> `ajazz_display_upload()`  [INFERRED]
  docs/sequence/time-sync.md → module/display.c

## Import Cycles
- 2-file cycle: `daemon/src/render/mod.rs -> daemon/src/render/pages.rs -> daemon/src/render/mod.rs`
- 2-file cycle: `daemon/src/device/chardev.rs -> daemon/src/device/mod.rs -> daemon/src/device/chardev.rs`
- 2-file cycle: `daemon/src/device/debug.rs -> daemon/src/device/mod.rs -> daemon/src/device/debug.rs`
- 2-file cycle: `daemon/src/device/keyboard.rs -> daemon/src/device/mod.rs -> daemon/src/device/keyboard.rs`

## Communities (25 total, 4 thin omitted)

### Community 1 - "Telemetry"
Cohesion: 0.08
Nodes (19): DeviceConfig, ChardevTelemetry, ChardevWriter, open_chardev(), HeadlessWriter, overlay_swap(), parse_meminfo(), parse_meminfo_reads_kb_fields() (+11 more)

### Community 2 - "Rgb565Frame"
Cohesion: 0.10
Nodes (23): DisplayConfig, PageConfig, ThemeConfig, Painter, EMBEDDED_FONT, FontError, Invalid, Io (+15 more)

### Community 3 - "abi.rs"
Cohesion: 0.06
Nodes (22): AJAZZ_USER_PACKET_MAGIC, AjazzCmdType, FrameRaw, SetTime, AjazzTimePayload, AjazzUserPacket, DISPLAY_FRAME_SIZE, DISPLAY_HEIGHT (+14 more)

### Community 4 - "telemetry.c"
Cohesion: 0.15
Nodes (6): ajazz_telemetry_collect(), collect_cpu(), collect_memory(), collect_tasks(), collect_uptime(), pages_to_kb()

### Community 5 - "canvas.rs"
Cohesion: 0.07
Nodes (15): BODY_PX, Canvas, GRID_COL_OFFSET, GRID_COL_WIDTH, GRID_ROW_HEIGHT, GRID_ROW_OFFSET, Painter<'a>, TITLE_PX (+7 more)

### Community 6 - "BaseDeviceTest"
Cohesion: 0.16
Nodes (7): BaseDeviceTest, main(), TestPutFrame, TestSyncTime, read_proc_mem_total_kb(), read_proc_uptime(), TestTelemetry

### Community 7 - "main.c"
Cohesion: 0.14
Nodes (4): ajazz_data_interface_release(), ajazz_data_interface_take(), ajazz_open(), ajazz_release()

### Community 8 - "core.rs"
Cohesion: 0.08
Nodes (18): ConfigWatcher, test_poll_detects_change_and_retries_on_error(), test_poll_non_existent_path_returns_none(), AppError, Device, Font, DaemonApp, test_app() (+10 more)

### Community 9 - "config.rs"
Cohesion: 0.07
Nodes (15): ConfigError, Io, Parse, DEFAULT_ACCENT_RGB, DEFAULT_BACKGROUND_RGB, DEFAULT_CRITICAL_RGB, DEFAULT_DEVICE_PATH, DEFAULT_OUTPUT_IMAGE_PATH (+7 more)

### Community 10 - "ajazz_telemetry"
Cohesion: 0.09
Nodes (19): ajazz_telemetry, cpu_idle, cpu_iowait, cpu_system, cpu_user, mem_available_kb, mem_buffers_kb, mem_cached_kb (+11 more)

### Community 11 - "ajazz_display"
Cohesion: 0.13
Nodes (14): ajazz_display, Architecture: mechanism in ring 0, policy in ring 3, Build and load, Error behaviour, Image payload, Interface: `/dev/ajazz_display`, Layout, Open questions (+6 more)

### Community 16 - "protocol.h"
Cohesion: 0.05
Nodes (40): ajazz_cmd_packet, count_hi, count_lo, opcode, prefix, rsvd0, rsvd1, subcommand (+32 more)

### Community 17 - "Display modes, persistence and geometry"
Cohesion: 0.18
Nodes (10): 1. The clock and an uploaded image are separate pages, not layers, 2. A frame is a flash write, not a framebuffer update, 3. The panel plays animations itself, but cannot hold a multi-second cadence, 4. No `0xF0` FINISH — already this project's choice, 5. Flash wear is unquantified — the honest statement is "nobody knows", 6. Nobody refreshes frames on a timer, and connect-time work is clock-only, 7. Geometry: 128x128 or 160x96? Settle this first, Display modes, persistence and geometry (+2 more)

### Community 18 - "ajazz_handle_frame_raw"
Cohesion: 0.33
Nodes (5): ajazz_display_set_time(), ajazz_handle_frame_raw(), ajazz_handle_set_time(), ajazz_read(), ajazz_write()

### Community 20 - "Image load"
Cohesion: 0.40
Nodes (4): Image load, Notes and open questions, Sequence, Where the time goes

### Community 23 - "Differences from the only public AK832 Pro implementation"
Cohesion: 0.25
Nodes (7): 1. Panel geometry: 160x96 against our 128x128, 2. IMAGE_CFG byte 2: their slot index against our `0x03`, 3. Static frame delay: their minimum of 1 against our 0, 4. The data pipe: their hidapi write against our raw interrupt transfer, Differences from the only public AK832 Pro implementation, What this project already matches, verified in their source, read_chunk_ack()

### Community 27 - "ajazz_display Kernel Module Tests"
Cohesion: 0.25
Nodes (7): ajazz_display Kernel Module Tests, Directory Structure, Non-interactive execution:, Run all tests:, Run individual tests:, Running Tests, Test Scenarios

### Community 28 - "Time sync: setting the panel's clock"
Cohesion: 0.29
Nodes (6): Byte layouts, Disagreements between sources, Handshakes and timing, Provenance of the claims above, Sequence, Time sync: setting the panel's clock

### Community 30 - "display.c"
Cohesion: 0.20
Nodes (6): Failure paths, What this means for this project, ajazz_display_upload(), ajazz_frame_fill(), send_data_chunk(), send_feature_cmd()

### Community 33 - "daemon"
Cohesion: 0.40
Nodes (4): daemon, Not decided, The contract it has to meet (decided, from `module/`), What the first version should be

### Community 35 - "docs"
Cohesion: 0.50
Nodes (3): Diagram format, docs, Style

## Knowledge Gaps
- **64 isolated node(s):** `ajazz-daemon`, `Device`, `Font`, `Parse`, `Io` (+59 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 210 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **4 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `DaemonApp` connect `core.rs` to `Telemetry`, `Rgb565Frame`, `abi.rs`, `config.rs`?**
  _High betweenness centrality (0.073) - this node is a cross-community bridge._
- **What connects `ajazz-daemon`, `Device`, `Font` to the rest of the system?**
  _64 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Telemetry` be split into smaller, more focused modules?**
  _Cohesion score 0.08272859216255443 - nodes in this community are weakly interconnected._
- **Why does `DeviceError` connect `Telemetry` to `core.rs`, `abi.rs`?**
  _High betweenness centrality (0.071) - this node is a cross-community bridge._
- **Should `Rgb565Frame` be split into smaller, more focused modules?**
  _Cohesion score 0.09898989898989899 - nodes in this community are weakly interconnected._
- **Why does `ajazz_telemetry` connect `ajazz_telemetry` to `protocol.h`?**
  _High betweenness centrality (0.054) - this node is a cross-community bridge._
- **Should `abi.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06184012066365008 - nodes in this community are weakly interconnected._