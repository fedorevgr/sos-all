# Plan: Command Pattern Grabbing Read/Write Roles for Extensible Display Modes

## Goal
Refactor the daemon's device/protocol/render interaction back to an open **Command Pattern** where commands execute against [`KeyboardDevice`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/daemon/src/device/keyboard.rs) and grab its **read** (`TelemetryClient`) and/or **write** (`Writer`) roles as needed. Use this architecture to support the `"default"` mode (built-in keyboard RTC clock / no-image state) alongside telemetry-rendered modes (`"dashboard"`, `"tasks"`) and future modes (static image, animations, custom sources) without modifying `DaemonApp` or `KeyboardDevice`.

---

## 1. Why the Current `enum Command` Blocks Adding Modes

In the current working tree:
1. [`daemon/src/protocol/command.rs`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/daemon/src/protocol/command.rs) defines `Command<'a>` as a closed byte-encoding enum (`PutFrame`, `SetTime`).
2. [`DaemonApp::dispatch_tick()`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/daemon/src/app/core.rs#L99-L116) hardcodes the telemetry pipeline:
   ```rust
   let tel = self.keyboard.read_telemetry()?;
   if let Some(frame) = self.page_manager.render(&tel) {
       self.keyboard.put_frame(&frame)?;
   }
   ```
3. Because `DaemonApp` itself calls `read_telemetry()` and `put_frame()`, every mode is forced into "read kernel telemetry -> render frame -> write frame". A mode that only **writes** (like `"default"` clock mode or a static image mode) or a mode with a different read/write pattern cannot be added cleanly.

---

## 2. Target Architecture (Command Pattern Grabbing Read/Write Roles)

```mermaid
classDiagram
    direction TB

    class KeyboardDevice {
        -telemetry: Box~dyn TelemetryClient~
        -writer: Box~dyn Writer~
        +new(telemetry: Box~dyn TelemetryClient~, writer: Box~dyn Writer~) KeyboardDevice
        +execute(cmd: &mut dyn DeviceCommand) Result~(), DeviceError~
        +telemetry_mut() &mut dyn TelemetryClient
        +writer_mut() &mut dyn Writer
    }

    class TelemetryClient {
        <<interface>>
        +read(&mut self) Result~Telemetry, DeviceError~
    }

    class Writer {
        <<interface>>
        +write(&mut self, packet: &[u8]) Result~(), DeviceError~
    }

    class DeviceCommand {
        <<interface>>
        +name(&self) &str
        +execute(&mut self, device: &mut KeyboardDevice) Result~(), DeviceError~
    }

    class SyncTimeCommand {
        -payload: AjazzTimePayload
        +new(now: DateTime~Local~) SyncTimeCommand
        +execute(&mut self, device: &mut KeyboardDevice) Result~(), DeviceError~
    }

    class PutFrameCommand~'a~ {
        -frame: &'a Rgb565Frame
        +new(frame: &'a Rgb565Frame) PutFrameCommand~'a~
        +execute(&mut self, device: &mut KeyboardDevice) Result~(), DeviceError~
    }

    class RenderPageCommand~'a~ {
        -renderer: &'a mut Renderer
        -page: &'a Page
        +new(renderer: &'a mut Renderer, page: &'a Page) RenderPageCommand~'a~
        +execute(&mut self, device: &mut KeyboardDevice) Result~(), DeviceError~
    }

    KeyboardDevice *-- TelemetryClient : read role
    KeyboardDevice *-- Writer : write role
    KeyboardDevice ..> DeviceCommand : invokes execute(self)
    DeviceCommand <|.. SyncTimeCommand : grabs writer_mut()
    DeviceCommand <|.. PutFrameCommand : grabs writer_mut()
    DeviceCommand <|.. RenderPageCommand : grabs telemetry_mut() + writer_mut()
```

### Component Breakdown

#### A. [`daemon/src/device/keyboard.rs`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/daemon/src/device/keyboard.rs) — Invoker & Read/Write Port Provider
`KeyboardDevice` holds the two VFS ports (`TelemetryClient` for `read()`, `Writer` for `write()`) and exposes them to commands:
```rust
pub struct KeyboardDevice {
    telemetry: Box<dyn TelemetryClient>,
    writer: Box<dyn Writer>,
}

impl KeyboardDevice {
    pub fn new(telemetry: Box<dyn TelemetryClient>, writer: Box<dyn Writer>) -> Self {
        Self { telemetry, writer }
    }

    pub fn execute<C: DeviceCommand + ?Sized>(&mut self, cmd: &mut C) -> Result<(), DeviceError> {
        log::trace!("-> {}", cmd.name());
        cmd.execute(self)
    }

    pub fn telemetry_mut(&mut self) -> &mut dyn TelemetryClient {
        &mut *self.telemetry
    }

    pub fn writer_mut(&mut self) -> &mut dyn Writer {
        &mut *self.writer
    }
}
```

#### B. [`daemon/src/protocol/command.rs`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/daemon/src/protocol/command.rs) — `DeviceCommand` Trait & Protocol Commands
1. **`pub trait DeviceCommand`**:
   ```rust
   pub trait DeviceCommand {
       fn name(&self) -> &'static str;
       fn execute(&mut self, device: &mut KeyboardDevice) -> Result<(), DeviceError>;
   }
   ```
2. **`pub fn encode_packet(kind: AjazzCmdType, payload: &[u8]) -> Vec<u8>`**:
   - Packs `AjazzUserPacket::new(kind, payload.len())` + `payload` into a single contiguous buffer for atomic `write()`.
3. **`SyncTimeCommand`** *(grabs **write** role)*:
   - Constructs `AjazzTimePayload` from `DateTime<Local>`.
   - `execute()` calls `device.writer_mut().write(&encode_packet(AjazzCmdType::SetTime, self.payload.as_bytes()))`.
4. **`PutFrameCommand<'a>`** *(grabs **write** role)*:
   - Wraps `&'a Rgb565Frame`.
   - `execute()` calls `device.writer_mut().write(&encode_packet(AjazzCmdType::FrameRaw, self.frame.as_bytes()))`.

#### C. [`daemon/src/render/pages.rs`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/daemon/src/render/pages.rs) — Mode Commands & `"default"` (Built-in Clock) Mode
1. **`RenderPageCommand<'a>`** *(grabs **read** role + **write** role)*:
   - Holds `&'a mut Renderer` and `&'a Page`.
   - `execute(&mut self, device: &mut KeyboardDevice)`:
     1. Grabs the **read** role: `let tel = device.telemetry_mut().read()?;`
     2. Renders the page: `let frame = self.renderer.render(self.page, &tel);`
     3. Grabs the **write** role via `PutFrameCommand::new(&frame).execute(device)`.
2. **Active Mode Representation in `PageManager`**:
   - Define `ActiveMode`:
     - `ActiveMode::DefaultClock { sync_pending: bool }` — corresponds to `default_page = "default"` in `config.toml` (the keyboard's built-in no-image state where time is displayed).
     - `ActiveMode::Page(usize)` — an enabled telemetry page (`"dashboard"`, `"tasks"`, etc.).
   - `PageManager::tick_command(&mut self) -> Option<Box<dyn DeviceCommand + '_>>`:
     - When in `ActiveMode::DefaultClock { sync_pending: true }`: sets `sync_pending = false` and returns `Some(Box::new(SyncTimeCommand::new(Local::now())))` so the keyboard switches back to its RTC clock display.
     - When in `ActiveMode::DefaultClock { sync_pending: false }`: returns `None` (no telemetry read, no frame write — the keyboard stays in its no-image time display state).
     - When in `ActiveMode::Page(idx)`: returns `Some(Box::new(RenderPageCommand::new(&mut self.renderer, &self.pages[idx])))`.
   - Update `PageManager::update_config(&mut self, config: &DisplayConfig)` so changing `default_page` in `config.toml` hot-switches the active mode immediately (and sets `sync_pending = true` when switching to `"default"`).

#### D. [`daemon/src/app/core.rs`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/daemon/src/app/core.rs) — Mode-Agnostic `DaemonApp::dispatch_tick()`
`DaemonApp::dispatch_tick()` becomes completely decoupled from how individual modes read or write:
```rust
pub fn dispatch_tick(&mut self) -> Result<(), AppError> {
    if let Some(cfg) = self.watcher.poll() {
        self.apply(cfg);
    }

    let now = Instant::now();
    if self.time_sync.due(now) {
        let mut cmd = SyncTimeCommand::new(Local::now());
        self.keyboard.execute(&mut cmd)?;
        self.time_sync.mark(now);
    }

    if let Some(mut cmd) = self.page_manager.tick_command() {
        self.keyboard.execute(cmd.as_mut())?;
    }

    Ok(())
}
```

#### E. [`docs/architecture/L3/daemon.puml`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/docs/architecture/L3/daemon.puml) & [`docs/examples/config.toml`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/docs/examples/config.toml)
- Update `docs/architecture/L3/daemon.puml` to show `DeviceCommand` as an `<<extension point>>` implemented by `SyncTimeCommand`, `PutFrameCommand`, and `RenderPageCommand`, with `KeyboardDevice` providing `telemetry_mut()` (read role) and `writer_mut()` (write role).
- Document `default_page = "default"` in `docs/examples/config.toml`.

---

## 3. How a New Mode Is Added Under This Architecture
To add any new mode in the future (e.g., `StaticImageMode` that uploads a BMP/PNG from disk, or a mode that reads from another source):
1. Implement `DeviceCommand` for the mode's action, grabbing `device.telemetry_mut()` and/or `device.writer_mut()` inside `execute()`.
2. Register the mode in `PageManager` so `tick_command()` returns `Box<dyn DeviceCommand + '_>`.
3. Neither `DaemonApp` nor `KeyboardDevice` changes.

---

## 4. Verification Plan
1. `cargo test --manifest-path daemon/Cargo.toml`:
   - Unit tests for `SyncTimeCommand`, `PutFrameCommand`, and `RenderPageCommand` executing against a mock `KeyboardDevice`.
   - Unit tests for `PageManager` in `"default"` mode (`tick_command()` emits `SyncTimeCommand` once on entry, then `None` on subsequent ticks) and hot-reloading between `"dashboard"` and `"default"`.
   - Existing integration test `test_solid_green_background_pipeline` passes unchanged.
2. Render updated UML diagram with `make docs` (if PlantUML is installed).
