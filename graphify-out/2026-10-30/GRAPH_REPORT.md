# Graph Report - sos-all  (2026-10-27)

## Corpus Check
- 30 files · ~17,677 words
- Verdict: corpus is large enough that graph structure adds value.

## Summary
- 195 nodes · 304 edges · 13 communities detected
- Extraction: 73% EXTRACTED · 27% INFERRED · 0% AMBIGUOUS · INFERRED: 81 edges (avg confidence: 0.79)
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

## God Nodes (most connected - your core abstractions)
1. `DaemonApp` - 11 edges
2. `open()` - 9 edges
3. `BaseDeviceTest` - 7 edges
4. `main()` - 7 edges
5. `PageManager` - 7 edges
6. `open_chardev()` - 7 edges
7. `TimeSyncPolicy` - 6 edges
8. `Painter<'a>` - 6 edges
9. `KeyboardDevice` - 6 edges
10. `ajazz_display_upload()` - 5 edges

## Surprising Connections (you probably didn't know these)
- `test_poll_detects_change_and_retries_on_error()` --calls--> `open()`  [INFERRED]
  daemon/src/app/config_watch.rs → daemon/src/device/mod.rs
- `ajazz_handle_frame_raw()` --calls--> `ajazz_frame_fill()`  [INFERRED]
  module/main.c → module/display.c
- `ajazz_handle_frame_raw()` --calls--> `ajazz_display_upload()`  [INFERRED]
  module/main.c → module/display.c
- `ajazz_handle_set_time()` --calls--> `ajazz_display_set_time()`  [INFERRED]
  module/main.c → module/display.c
- `TestPutFrame` --uses--> `BaseDeviceTest`  [INFERRED]
  module/tests/test_put_frame.py → module/tests/base.py

## Communities

### Community 0 - "Community 0"
Cohesion: 0.13
Nodes (11): BaseDeviceTest, BaseDeviceTest, ChardevTelemetry, ChardevWriter, open_chardev(), DeviceError, open(), TelemetryClient (+3 more)

### Community 1 - "Community 1"
Cohesion: 0.12
Nodes (9): Command, put_frame_is_header_plus_one_frame(), set_time_is_header_plus_eight_bytes(), frame_is_exactly_one_panel(), pixel_from_rgb(), quantise(), Rgb565Frame, main() (+1 more)

### Community 2 - "Community 2"
Cohesion: 0.14
Nodes (13): ajazz_display_set_time(), ajazz_display_upload(), ajazz_frame_fill(), read_chunk_ack(), send_data_chunk(), send_feature_cmd(), ajazz_data_interface_release(), ajazz_data_interface_take() (+5 more)

### Community 3 - "Community 3"
Cohesion: 0.16
Nodes (8): AppError, DaemonApp, test_app(), test_tick_runs_cleanly(), test_time_sync_on_startup_not_seeded_until_sync(), test_with_device_and_time_sync_seeding(), CapturingWriter, test_solid_green_background_pipeline()

### Community 4 - "Community 4"
Cohesion: 0.22
Nodes (7): Canvas, honours_default_page_and_switch_to(), Page, PageManager, renders_current_page_and_updates_config(), test_page_manager_shrinking_pages_fallback(), test_skips_unknown_page_id()

### Community 5 - "Community 5"
Cohesion: 0.18
Nodes (4): KeyboardDevice, test_no_sync_on_startup_seeded_at_creation(), test_sync_on_startup_is_due_immediately(), TimeSyncPolicy

### Community 6 - "Community 6"
Cohesion: 0.15
Nodes (6): ConfigError, DeviceConfig, DisplayConfig, PageConfig, ThemeConfig, TimeSyncConfig

### Community 7 - "Community 7"
Cohesion: 0.22
Nodes (4): Painter<'a>, FontError, load_font(), Renderer

### Community 8 - "Community 8"
Cohesion: 0.15
Nodes (6): Painter, Tone, DashboardView, TasksView, View, view_for()

### Community 9 - "Community 9"
Cohesion: 0.27
Nodes (4): Config, ConfigWatcher, test_poll_detects_change_and_retries_on_error(), test_poll_non_existent_path_returns_none()

### Community 10 - "Community 10"
Cohesion: 0.29
Nodes (6): AjazzCmdType, AjazzTelemetry, AjazzTimePayload, AjazzUserPacket, header_is_little_endian_magic_cmd_len(), Wire

### Community 11 - "Community 11"
Cohesion: 0.5
Nodes (1): Telemetry

### Community 12 - "Community 12"
Cohesion: 0.4
Nodes (2): HeadlessWriter, ProcfsTelemetryClient

## Knowledge Gaps
- **12 isolated node(s):** `ConfigError`, `PageConfig`, `AppError`, `FontError`, `View` (+7 more)
  These have ≤1 connection - possible missing edges or undocumented components.
- **Thin community `Community 11`** (5 nodes): `telemetry.rs`, `Telemetry`, `.from()`, `.mem_total_mb()`, `.mem_used_mb()`
  Too small to be a meaningful cluster - may be noise or needs more connections extracted.
- **Thin community `Community 12`** (5 nodes): `debug.rs`, `HeadlessWriter`, `.write()`, `ProcfsTelemetryClient`, `.read()`
  Too small to be a meaningful cluster - may be noise or needs more connections extracted.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `open()` connect `Community 0` to `Community 9`, `Community 3`, `Community 4`, `Community 1`?**
  _High betweenness centrality (0.126) - this node is a cross-community bridge._
- **Why does `main()` connect `Community 1` to `Community 9`, `Community 3`, `Community 4`?**
  _High betweenness centrality (0.112) - this node is a cross-community bridge._
- **Why does `test_solid_green_background_pipeline()` connect `Community 3` to `Community 1`, `Community 5`?**
  _High betweenness centrality (0.073) - this node is a cross-community bridge._
- **Are the 8 inferred relationships involving `open()` (e.g. with `.test_put_frame()` and `.write_packet()`) actually correct?**
  _`open()` has 8 INFERRED edges - model-reasoned connections that need verification._
- **Are the 2 inferred relationships involving `BaseDeviceTest` (e.g. with `TestPutFrame` and `TestSyncTime`) actually correct?**
  _`BaseDeviceTest` has 2 INFERRED edges - model-reasoned connections that need verification._
- **Are the 5 inferred relationships involving `main()` (e.g. with `.default()` and `.from()`) actually correct?**
  _`main()` has 5 INFERRED edges - model-reasoned connections that need verification._
- **What connects `ConfigError`, `PageConfig`, `AppError` to the rest of the system?**
  _12 weakly-connected nodes found - possible documentation gaps or missing edges._