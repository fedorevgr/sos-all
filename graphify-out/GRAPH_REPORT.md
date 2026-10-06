# Graph Report - sos-all  (2026-10-06)

## Corpus Check
- 26 files · ~19,848 words
- Verdict: corpus is large enough that graph structure adds value.

## Summary
- 225 nodes · 335 edges · 20 communities detected
- Extraction: 70% EXTRACTED · 30% INFERRED · 0% AMBIGUOUS · INFERRED: 99 edges (avg confidence: 0.8)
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
- [[_COMMUNITY_Community 13|Community 13]]
- [[_COMMUNITY_Community 14|Community 14]]
- [[_COMMUNITY_Community 18|Community 18]]
- [[_COMMUNITY_Community 19|Community 19]]
- [[_COMMUNITY_Community 20|Community 20]]
- [[_COMMUNITY_Community 21|Community 21]]
- [[_COMMUNITY_Community 22|Community 22]]

## God Nodes (most connected - your core abstractions)
1. `DisplayFramebuffer` - 10 edges
2. `main()` - 8 edges
3. `KeyboardDevice` - 8 edges
4. `BaseDeviceTest` - 7 edges
5. `test_config_reloaded_event()` - 7 edges
6. `GraphicsWriter` - 7 edges
7. `PageManager` - 6 edges
8. `test_ipc_command_event_pause_resume()` - 6 edges
9. `test_ipc_command_event_status()` - 6 edges
10. `Core` - 6 edges

## Surprising Connections (you probably didn't know these)
- `send_feature_cmd()` --conceptually_related_to--> `Time Sync Protocol Sequence`  [INFERRED]
  module/display.c → docs/time-sync.md
- `draw_pattern()` --conceptually_related_to--> `Panel Geometry Discrepancy (128x128 vs 160x96)`  [INFERRED]
  cli/ajazz_pattern.py → docs/reference-diff.md
- `Ring 0 Mechanism vs Ring 3 Policy` --conceptually_related_to--> `Daemon Renderer Contract`  [INFERRED]
  README.md → daemon/README.md
- `Ring 0 Mechanism vs Ring 3 Policy` --conceptually_related_to--> `Time Sync Protocol Sequence`  [INFERRED]
  README.md → docs/time-sync.md
- `ajazz_write()` --calls--> `ajazz_frame_fill()`  [INFERRED]
  module/main.c → module/display.c

## Hyperedges (group relationships)
- **Image Upload Transaction Flow** — main_ajazz_write, display_ajazz_display_upload, display_send_feature_cmd, display_send_data_chunk, display_read_chunk_ack [EXTRACTED 0.95]
- **RGB565 Color Quantisation Pipeline** — protocol_ajazz_pixel_from_rgb, ajazz_solid_rgb_to_565, display_ajazz_frame_fill, concept_rgb565_quantisation [EXTRACTED 0.90]
- **USB Interface Claim and Release Lifecycle** — main_ajazz_open, main_ajazz_release, main_ajazz_data_interface_take, main_ajazz_data_interface_release [EXTRACTED 0.95]

## Communities

### Community 0 - "Community 0"
Cohesion: 0.09
Nodes (26): describe(), draw_pattern(), fill(), main(), Read back a few pixels so the generator's own output is checkable., Render the test pattern for a width x height image, black-padded., cli/README.md, Daemon Renderer Contract (+18 more)

### Community 1 - "Community 1"
Cohesion: 0.14
Nodes (17): Config, ConfigError, DaemonConfig, default_accent(), default_bg(), default_critical(), default_device_path(), default_font_path() (+9 more)

### Community 2 - "Community 2"
Cohesion: 0.13
Nodes (12): ConfigReloadedEvent, ConfigUpdateEvent, ConfigUpdateInterface, CoreContext, IpcCommand, IpcCommandEvent, IpcResponse, test_config_reloaded_event() (+4 more)

### Community 3 - "Community 3"
Cohesion: 0.17
Nodes (4): PlaceImageCommand, PutFrameCommand, SyncCommand, KeyboardDevice

### Community 4 - "Community 4"
Cohesion: 0.14
Nodes (4): CommandDispatcher, CoreError, Page, PageManager

### Community 5 - "Community 5"
Cohesion: 0.13
Nodes (3): DisplayFramebuffer, ConfigWatcher, IpcServer

### Community 6 - "Community 6"
Cohesion: 0.19
Nodes (4): BaseDeviceTest, BaseDeviceTest, TestPutFrame, TestSyncTime

### Community 7 - "Community 7"
Cohesion: 0.19
Nodes (3): Core, main(), main()

### Community 8 - "Community 8"
Cohesion: 0.2
Nodes (5): AjazzCmdType, AjazzTelemetry, AjazzTimePayload, AjazzUserPacket, SyncTimeCommand

### Community 9 - "Community 9"
Cohesion: 0.22
Nodes (4): ajazz_data_interface_release(), ajazz_data_interface_take(), ajazz_open(), ajazz_release()

### Community 10 - "Community 10"
Cohesion: 0.27
Nodes (4): CharDeviceTelemetryClient, ProcfsTelemetryClient, TelemetryClient, TelemetryError

### Community 11 - "Community 11"
Cohesion: 0.42
Nodes (8): ajazz_display_set_time(), ajazz_display_upload(), ajazz_frame_fill(), ajazz_image_pad(), read_chunk_ack(), send_data_chunk(), send_feature_cmd(), ajazz_write()

### Community 12 - "Community 12"
Cohesion: 0.33
Nodes (3): CharDeviceWriter, Writer, WriterError

### Community 13 - "Community 13"
Cohesion: 0.4
Nodes (2): KeyboardError, KeyboardState

### Community 14 - "Community 14"
Cohesion: 1.0
Nodes (2): ajazz_pixel_from_rgb(), ajazz_quantise()

### Community 18 - "Community 18"
Cohesion: 1.0
Nodes (1): Same quantisation as ajazz_pixel_from_rgb() in protocol.h: 5-6-5.

### Community 19 - "Community 19"
Cohesion: 1.0
Nodes (1): Apple VID:PID 05ac:024f Spoofing

### Community 20 - "Community 20"
Cohesion: 1.0
Nodes (1): Per-Chunk Status ACK Handshake

### Community 21 - "Community 21"
Cohesion: 1.0
Nodes (1): Rationale: Heap Allocation for DMA Transfer Buffers

### Community 22 - "Community 22"
Cohesion: 1.0
Nodes (1): Rationale: Explicit device_attach for Interface Rebind

## Knowledge Gaps
- **32 isolated node(s):** `Render the test pattern for a width x height image, black-padded.`, `Read back a few pixels so the generator's own output is checkable.`, `ConfigError`, `PageConfig`, `UpdateError` (+27 more)
  These have ≤1 connection - possible missing edges or undocumented components.
- **Thin community `Community 13`** (5 nodes): `device.rs`, `KeyboardError`, `KeyboardState`, `.cmp()`, `.new()`
  Too small to be a meaningful cluster - may be noise or needs more connections extracted.
- **Thin community `Community 14`** (3 nodes): `protocol.h`, `ajazz_pixel_from_rgb()`, `ajazz_quantise()`
  Too small to be a meaningful cluster - may be noise or needs more connections extracted.
- **Thin community `Community 18`** (1 nodes): `Same quantisation as ajazz_pixel_from_rgb() in protocol.h: 5-6-5.`
  Too small to be a meaningful cluster - may be noise or needs more connections extracted.
- **Thin community `Community 19`** (1 nodes): `Apple VID:PID 05ac:024f Spoofing`
  Too small to be a meaningful cluster - may be noise or needs more connections extracted.
- **Thin community `Community 20`** (1 nodes): `Per-Chunk Status ACK Handshake`
  Too small to be a meaningful cluster - may be noise or needs more connections extracted.
- **Thin community `Community 21`** (1 nodes): `Rationale: Heap Allocation for DMA Transfer Buffers`
  Too small to be a meaningful cluster - may be noise or needs more connections extracted.
- **Thin community `Community 22`** (1 nodes): `Rationale: Explicit device_attach for Interface Rebind`
  Too small to be a meaningful cluster - may be noise or needs more connections extracted.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `main()` connect `Community 0` to `Community 3`?**
  _High betweenness centrality (0.312) - this node is a cross-community bridge._
- **Are the 6 inferred relationships involving `main()` (e.g. with `.default()` and `.from()`) actually correct?**
  _`main()` has 6 INFERRED edges - model-reasoned connections that need verification._
- **Are the 2 inferred relationships involving `BaseDeviceTest` (e.g. with `TestPutFrame` and `TestSyncTime`) actually correct?**
  _`BaseDeviceTest` has 2 INFERRED edges - model-reasoned connections that need verification._
- **Are the 4 inferred relationships involving `test_config_reloaded_event()` (e.g. with `.default()` and `.from_configs()`) actually correct?**
  _`test_config_reloaded_event()` has 4 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Render the test pattern for a width x height image, black-padded.`, `Read back a few pixels so the generator's own output is checkable.`, `ConfigError` to the rest of the system?**
  _32 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Community 0` be split into smaller, more focused modules?**
  _Cohesion score 0.09 - nodes in this community are weakly interconnected._
- **Should `Community 1` be split into smaller, more focused modules?**
  _Cohesion score 0.14 - nodes in this community are weakly interconnected._