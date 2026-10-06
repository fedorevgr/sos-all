# Graph Report - sos-all  (2026-10-06)

## Corpus Check
- 22 files · ~18,241 words
- Verdict: corpus is large enough that graph structure adds value.

## Summary
- 193 nodes · 280 edges · 18 communities detected
- Extraction: 73% EXTRACTED · 27% INFERRED · 0% AMBIGUOUS · INFERRED: 75 edges (avg confidence: 0.8)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- [[_COMMUNITY_Community 0|Community 0]]
- [[_COMMUNITY_Community 1|Community 1]]
- [[_COMMUNITY_Community 2|Community 2]]
- [[_COMMUNITY_Community 3|Community 3]]
- [[_COMMUNITY_Community 4|Community 4]]
- [[_COMMUNITY_Community 5|Community 5]]
- [[_COMMUNITY_Community 6|Community 6]]
- [[_COMMUNITY_Community 7|Community 7]]
- [[_COMMUNITY_Community 8|Community 8]]
- [[_COMMUNITY_Community 9|Community 9]]
- [[_COMMUNITY_Community 10|Community 10]]
- [[_COMMUNITY_Community 11|Community 11]]
- [[_COMMUNITY_Community 12|Community 12]]
- [[_COMMUNITY_Community 16|Community 16]]
- [[_COMMUNITY_Community 17|Community 17]]
- [[_COMMUNITY_Community 18|Community 18]]
- [[_COMMUNITY_Community 19|Community 19]]
- [[_COMMUNITY_Community 20|Community 20]]

## God Nodes (most connected - your core abstractions)
1. `DisplayFramebuffer` - 10 edges
2. `KeyboardDevice` - 8 edges
3. `main()` - 7 edges
4. `test_config_reloaded_event()` - 7 edges
5. `GraphicsWriter` - 7 edges
6. `PageManager` - 6 edges
7. `test_ipc_command_event_pause_resume()` - 6 edges
8. `test_ipc_command_event_status()` - 6 edges
9. `Core` - 6 edges
10. `draw_pattern()` - 5 edges

## Surprising Connections (you probably didn't know these)
- `send_feature_cmd()` --conceptually_related_to--> `Time Sync Protocol Sequence`  [INFERRED]
  module/display.c → docs/time-sync.md
- `draw_pattern()` --conceptually_related_to--> `Panel Geometry Discrepancy (128x128 vs 160x96)`  [INFERRED]
  cli/ajazz_pattern.py → docs/reference-diff.md
- `Ring 0 Mechanism vs Ring 3 Policy` --conceptually_related_to--> `Daemon Renderer Contract`  [INFERRED]
  README.md → daemon/README.md
- `Ring 0 Mechanism vs Ring 3 Policy` --conceptually_related_to--> `Time Sync Protocol Sequence`  [INFERRED]
  README.md → docs/time-sync.md
- `docs/README.md` --references--> `docs/time-sync.md`  [EXTRACTED]
  docs/README.md → docs/time-sync.md

## Hyperedges (group relationships)
- **Image Upload Transaction Flow** — main_ajazz_write, display_ajazz_display_upload, display_send_feature_cmd, display_send_data_chunk, display_read_chunk_ack [EXTRACTED 0.95]
- **RGB565 Color Quantisation Pipeline** — protocol_ajazz_pixel_from_rgb, ajazz_solid_rgb_to_565, display_ajazz_frame_fill, concept_rgb565_quantisation [EXTRACTED 0.90]
- **USB Interface Claim and Release Lifecycle** — main_ajazz_open, main_ajazz_release, main_ajazz_data_interface_take, main_ajazz_data_interface_release [EXTRACTED 0.95]

## Communities

### Community 0 - "Community 0"
Cohesion: 0.15
Nodes (17): Config, ConfigError, DaemonConfig, default_accent(), default_bg(), default_critical(), default_device_path(), default_font_path() (+9 more)

### Community 1 - "Community 1"
Cohesion: 0.15
Nodes (11): ConfigReloadedEvent, ConfigUpdateEvent, ConfigUpdateInterface, CoreContext, IpcCommand, IpcCommandEvent, IpcResponse, test_config_reloaded_event() (+3 more)

### Community 2 - "Community 2"
Cohesion: 0.11
Nodes (7): AjazzCmdType, AjazzTelemetry, AjazzTimePayload, AjazzUserPacket, PlaceImageCommand, SyncCommand, SyncTimeCommand

### Community 3 - "Community 3"
Cohesion: 0.13
Nodes (15): cli/README.md, Daemon Renderer Contract, /dev/ajazz_display Character Device, Reverse-Engineering Reference Projects, RGB565 Scaling and Wire Framing, Ring 0 Mechanism vs Ring 3 Policy, Time Sync Protocol Sequence, Dual USB Pipe Architecture (+7 more)

### Community 4 - "Community 4"
Cohesion: 0.15
Nodes (4): CommandDispatcher, CoreError, Core, main()

### Community 5 - "Community 5"
Cohesion: 0.16
Nodes (15): describe(), draw_pattern(), fill(), main(), Read back a few pixels so the generator's own output is checkable., Render the test pattern for a width x height image, black-padded., Display Page Switching (Clock vs Image), SPI Flash Persistence and Write Wear (+7 more)

### Community 6 - "Community 6"
Cohesion: 0.26
Nodes (2): PutFrameCommand, KeyboardDevice

### Community 7 - "Community 7"
Cohesion: 0.22
Nodes (2): ConfigWatcher, IpcServer

### Community 8 - "Community 8"
Cohesion: 0.2
Nodes (4): CharDeviceWriter, GraphicsWriter, Writer, WriterError

### Community 9 - "Community 9"
Cohesion: 0.22
Nodes (1): DisplayFramebuffer

### Community 10 - "Community 10"
Cohesion: 0.27
Nodes (4): CharDeviceTelemetryClient, ProcfsTelemetryClient, TelemetryClient, TelemetryError

### Community 11 - "Community 11"
Cohesion: 0.31
Nodes (2): Page, PageManager

### Community 12 - "Community 12"
Cohesion: 0.4
Nodes (2): KeyboardError, KeyboardState

### Community 16 - "Community 16"
Cohesion: 1.0
Nodes (1): Same quantisation as ajazz_pixel_from_rgb() in protocol.h: 5-6-5.

### Community 17 - "Community 17"
Cohesion: 1.0
Nodes (1): Apple VID:PID 05ac:024f Spoofing

### Community 18 - "Community 18"
Cohesion: 1.0
Nodes (1): Per-Chunk Status ACK Handshake

### Community 19 - "Community 19"
Cohesion: 1.0
Nodes (1): Rationale: Heap Allocation for DMA Transfer Buffers

### Community 20 - "Community 20"
Cohesion: 1.0
Nodes (1): Rationale: Explicit device_attach for Interface Rebind

## Knowledge Gaps
- **32 isolated node(s):** `Render the test pattern for a width x height image, black-padded.`, `Read back a few pixels so the generator's own output is checkable.`, `ConfigError`, `PageConfig`, `UpdateError` (+27 more)
  These have ≤1 connection - possible missing edges or undocumented components.
- **Thin community `Community 6`** (15 nodes): `.execute()`, `PutFrameCommand`, `.execute()`, `.name()`, `.new()`, `KeyboardDevice`, `.get_state_mut()`, `.new()`, `.new_chardev()`, `.new_debug_graphics()`, `.writer_mut()`, `.new()`, `.to_rgb565_bytes()`, `.open()`, `.write_raw()`
  Too small to be a meaningful cluster - may be noise or needs more connections extracted.
- **Thin community `Community 7`** (11 nodes): `.load_from_file()`, `sources.rs`, `.clear()`, `ConfigWatcher`, `.name()`, `.new()`, `.start()`, `IpcServer`, `.name()`, `.new()`, `.start()`
  Too small to be a meaningful cluster - may be noise or needs more connections extracted.
- **Thin community `Community 9`** (10 nodes): `graphics.rs`, `DisplayFramebuffer`, `.canvas()`, `.canvas_mut()`, `.default()`, `.draw_text()`, `.new()`, `.overlay_image()`, `.with_background()`, `.render()`
  Too small to be a meaningful cluster - may be noise or needs more connections extracted.
- **Thin community `Community 11`** (9 nodes): `pages.rs`, `.execute()`, `Page`, `.from_config()`, `PageManager`, `.current_page()`, `.next_page()`, `.prev_page()`, `.switch_to()`
  Too small to be a meaningful cluster - may be noise or needs more connections extracted.
- **Thin community `Community 12`** (5 nodes): `device.rs`, `KeyboardError`, `KeyboardState`, `.cmp()`, `.new()`
  Too small to be a meaningful cluster - may be noise or needs more connections extracted.
- **Thin community `Community 16`** (1 nodes): `Same quantisation as ajazz_pixel_from_rgb() in protocol.h: 5-6-5.`
  Too small to be a meaningful cluster - may be noise or needs more connections extracted.
- **Thin community `Community 17`** (1 nodes): `Apple VID:PID 05ac:024f Spoofing`
  Too small to be a meaningful cluster - may be noise or needs more connections extracted.
- **Thin community `Community 18`** (1 nodes): `Per-Chunk Status ACK Handshake`
  Too small to be a meaningful cluster - may be noise or needs more connections extracted.
- **Thin community `Community 19`** (1 nodes): `Rationale: Heap Allocation for DMA Transfer Buffers`
  Too small to be a meaningful cluster - may be noise or needs more connections extracted.
- **Thin community `Community 20`** (1 nodes): `Rationale: Explicit device_attach for Interface Rebind`
  Too small to be a meaningful cluster - may be noise or needs more connections extracted.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `main()` connect `Community 5` to `Community 6`?**
  _High betweenness centrality (0.278) - this node is a cross-community bridge._
- **Are the 5 inferred relationships involving `main()` (e.g. with `.default()` and `.new()`) actually correct?**
  _`main()` has 5 INFERRED edges - model-reasoned connections that need verification._
- **Are the 4 inferred relationships involving `test_config_reloaded_event()` (e.g. with `.default()` and `.from_configs()`) actually correct?**
  _`test_config_reloaded_event()` has 4 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Render the test pattern for a width x height image, black-padded.`, `Read back a few pixels so the generator's own output is checkable.`, `ConfigError` to the rest of the system?**
  _32 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Community 2` be split into smaller, more focused modules?**
  _Cohesion score 0.11 - nodes in this community are weakly interconnected._
- **Should `Community 3` be split into smaller, more focused modules?**
  _Cohesion score 0.13 - nodes in this community are weakly interconnected._