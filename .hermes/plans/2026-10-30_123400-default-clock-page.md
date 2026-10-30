# Plan: Built-in `"default"` (No-Image / RTC Clock) Page in Config

## 1. Web & Reverse-Engineering Findings

We surveyed all public Sonix SN32F299 / Ajazz TFT reverse-engineering sources (`leonardofundora/ajazz-ak832-pro-control`, `aar-rafi/aks075-linux`, `fromagge/ak820-screen`, `gusleig/ajazz-ak820-pro-mac`, `CraigSDel/ajazz-ak820-config`, `wsclx/ak820pro-modder`):

1. **Official AK832 Pro `DeviceDriver.exe` V1.0 opcode table (`ak832/protocol.py`):**
   - The vendor Windows binary has exactly four control sequences on Interface 3 (`0xFF13`):
     - `time` (`0x437B20`): `04 18 (START) -> 04 28 (TIME_CFG) -> TIME_DATA -> 04 02 (SAVE)`
     - `lights` (`0x42D290`): `04 18 -> 04 13 -> data -> 04 02 -> 04 F0`
     - `settings` (`0x436B20`): `04 18 -> 04 17 -> data -> 04 02`
     - `screen` (`0x4237A0`): `04 18 -> 04 72 (IMAGE_CFG) -> N chunks -> 04 02 (SAVE)`
   - There is no separate "set active page" opcode in the vendor driver; physically `Fn + Del` toggles between the custom animation slot and the built-in clock/status screen.
2. **How the firmware returns to the built-in clock / no-image state over USB:**
   - **RTC mode command (`04 28`, `AJAZZ_CMD_SET_TIME`):** In `gusleig/ajazz-ak820-pro-mac` (`fcn.00423940`, *"0x28 LCD / RTC mode"*), executing the time-sync sequence (`04 18 -> 04 28 -> TIME_DATA -> 04 02`) switches the display back to the built-in RTC clock face and updates the time.
   - **Image slot erase (`04 72`, `IMAGE_CFG`) / `04 F0` (`FINISH`):** In `fromagge/ak820-screen/PROTOCOL.md`, sending `04 18 -> 04 72` erases the saved image slot in flash so the keyboard boots/returns to the clock screen, and in `aks075-linux`, sending `04 F0` (`FINISH`) exits persistent static-image playback.
3. **Why the daemon currently prevents the clock page from staying visible:**
   - In [`daemon/src/render/pages.rs`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/daemon/src/render/pages.rs#L35-L45), if `default_page` is not one of the rendered views (`"dashboard"` or `"tasks"`), `PageManager` falls back to `active = 0` (`"dashboard"`) and uploads a 160x96 RGB565 frame on **every tick**, overwriting the screen with a custom image.

---

## 2. Architecture & Config Design

```mermaid
flowchart TD
    CFG["config.toml: default_page = 'default'"] --> PM["PageManager::switch_to('default')"]
    PM --> STATE["Active state: Built-in Default (No Image)"]
    STATE -->|On transition to 'default'| SYNC["keyboard.sync_time(Local::now())"]
    STATE -->|Each tick while 'default'| NOOP["Skip read_telemetry() & put_frame()"]
```

### A. Configuration (`docs/examples/config.toml` & [`daemon/src/config.rs`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/daemon/src/config.rs))
- Define `pub const BUILTIN_DEFAULT_PAGE_ID: &str = "default";` in [`daemon/src/config.rs`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/daemon/src/config.rs).
- Allow `default_page = "default"` in `[display]` (and ignore/allow `id = "default"` if listed in `[[display.pages]]` without logging an "Unknown page id" warning).
- Document `default_page = "default"` in [`docs/examples/config.toml`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/docs/examples/config.toml) as returning the keyboard to its built-in no-image RTC clock screen.

### B. `PageManager` ([`daemon/src/render/pages.rs`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/daemon/src/render/pages.rs))
- Represent the active page selection explicitly:
  - Change `active: usize` to `active: Option<usize>` (where `None` represents the built-in `"default"` no-image clock state, and `Some(idx)` represents an enabled rendered page in `self.pages`).
- Update [`PageManager::switch_to(&mut self, id: &str) -> bool`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/daemon/src/render/pages.rs#L48-L56):
  - If `id == BUILTIN_DEFAULT_PAGE_ID` (`"default"`), set `self.active = None` and return `true`.
  - Otherwise, look up `id` in `self.pages`; if found, set `self.active = Some(idx)` and return `true`.
- Update [`PageManager::update_config(&mut self, config: &DisplayConfig)`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/daemon/src/render/pages.rs#L58-L70):
  - Always honour `config.default_page` on config reload (so changing `default_page = "default"` or `default_page = "dashboard"` in `config.toml` hot-switches the active page!).
  - Note: currently `update_config()` tries `self.switch_to(&current_id)` *before* `self.switch_to(&config.default_page)`, which prevented hot-reloading `default_page` in `config.toml` from switching pages unless the old page was deleted! Switching to `config.default_page` first fixes hot-reload page switching as well.
- Add `pub fn is_default_page(&self) -> bool` (`self.active.is_none()`).
- In [`PageManager::render(&mut self, tel: &Telemetry) -> Option<Rgb565Frame>`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/daemon/src/render/pages.rs#L72-L75):
  - When `self.active` is `None`, return `None` (no frame rendered).

### C. `DaemonApp` Tick & Transition Handling ([`daemon/src/app/core.rs`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/daemon/src/app/core.rs))
- Track whether the keyboard needs a transition back to the built-in clock when entering `"default"` page (`entered_default_page: bool`, true initially if `page_manager.is_default_page()`, and set to `true` in `apply()` when transitioning from a custom page `Some(_)` to `"default"` `None`).
- In [`dispatch_tick()`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/daemon/src/app/core.rs#L99-L116):
  1. Poll `ConfigWatcher` and `apply(cfg)` if changed.
  2. If `self.time_sync.due(now)` **or** `self.entered_default_page`:
     - Call `self.keyboard.sync_time(Local::now())?` (which sends `04 18 -> 04 28 -> TIME_DATA -> 04 02`, returning the keyboard screen to the RTC clock and syncing the time).
     - Call `self.time_sync.mark(now)` and clear `self.entered_default_page = false`.
  3. If `self.page_manager.is_default_page()`:
     - Return `Ok(())` immediately without reading telemetry or uploading a frame.

### D. Optional Kernel Fallback if Hardware Requires Slot Erase
- During hardware verification, test switching `default_page` from `"dashboard"` (after a frame is on screen) to `"default"`:
  - **Case 1:** `sync_time` (`04 18 -> 04 28 -> TIME_DATA -> 04 02`) immediately switches the AK832 Pro screen back to the clock. No kernel module change needed.
  - **Case 2:** If the AK832 Pro stays on the custom image page after `sync_time`, add `AJAZZ_CMD_CLEAR_IMAGE = 0x04` in `module/protocol.h` & `module/display.c` (`04 18 -> 04 72 03 count=0 -> 04 02` / `04 F0`) to erase the image header slot and call it before `sync_time` when entering `"default"`.

---

## 3. Verification Plan
1. **Unit tests (`cargo test --manifest-path daemon/Cargo.toml`):**
   - Test `PageManager::from_config` with `default_page = "default"` -> `current()` is `None`, `is_default_page()` is `true`, `render()` returns `None`.
   - Test hot-reload transition in `PageManager::update_config`: `"dashboard"` -> `"default"` -> `"tasks"`.
   - Test `DaemonApp::dispatch_tick` with `default_page = "default"`: verifies `SetTime` packet is sent on entry and **no** `FrameRaw` packet is written on subsequent ticks.
2. **Hardware verification:**
   - Run daemon with `default_page = "dashboard"` (panel shows dashboard), then edit `docs/examples/config.toml` to `default_page = "default"` and verify the keyboard returns to its built-in time screen.
