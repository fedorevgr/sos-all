# Inventory the pages implemented in the daemon

## Goal

Produce an accurate, source-backed answer to "what page information is now
implemented in the daemon": which page IDs exist, what each one draws, where the
fields sit on the panel, which one actually shows up at runtime, and what is only
stubbed.

## Current context / assumptions

Repo root `/home/fedorevgr/Desktop/Stuff/S7/OS`. This is a read-only reporting
task: no behaviour is being changed, no new page is being added. The deliverable
is the answer text (optionally saved as `docs/pages.md` if the user wants a
permanent document); the code must stay untouched.

Already established by inspection on 2026-10-30 (verify, do not re-derive from
memory):

- The view registry `REGISTRY` in `daemon/src/render/views.rs:15-18` has exactly
  two entries: `"dashboard"` -> `DashboardView`, `"tasks"` -> `TasksView`.
- `Config::default()` in `daemon/src/config.rs:91-103` enables those same two
  pages, and the example config `docs/examples/config.toml:24-32` lists them
  under `[[display.pages]]` with names `System Dashboard` and `Process Audit`.
- Nothing outside `daemon/src/render/pages.rs` calls `PageManager::switch_to()`.
  `DaemonApp::dispatch_tick()` (`daemon/src/app/core.rs:102-119`) only calls
  `page_manager.render(&tel)`, which renders the currently active page. So the
  second page is implemented but never displayed by itself; only
  `default_page` (plus a config reload that changes it) selects a page.
- Telemetry reaching the views is whatever `TelemetryClient` returns: on the real
  device that is the hardcoded stub in `ajazz_read()` (module/main.c), so the
  rendered numbers are fixed, not live.

Assume no additional `View` impls exist anywhere else; confirm with a search.

## Architecture / proposed approach

Walk the three layers that define a page — registry (`views.rs`), layout
(`views.rs` draw methods + `canvas.rs` grid), and configuration
(`config.rs`, `docs/examples/config.toml`) — then cross-check how a page is
selected at runtime (`app/core.rs`). Optionally capture one real frame via
headless mode as evidence that the dashboard renders. Write the result as a small
table per page, with exact format strings and pixel positions.

## Step-by-step tasks

### Task 1 — Confirm the page registry is exactly two entries

```bash
cd /home/fedorevgr/Desktop/Stuff/S7/OS
grep -n -A4 'REGISTRY: &' daemon/src/render/views.rs
grep -rn 'impl View for' daemon/src
```

Expected output:
```
15:const REGISTRY: &[(&str, ViewFactory)] = &[
16-    ("dashboard", || Box::new(DashboardView)),
17-    ("tasks", || Box::new(TasksView)),
18-];
daemon/src/render/views.rs:31:impl View for DashboardView {
daemon/src/render/views.rs:52:impl View for TasksView {
```
Any third `impl View for` means the inventory grew; extend the report.

### Task 2 — Record exactly what each view draws

Read `daemon/src/render/views.rs:29-69`. Record, verbatim, the format strings:

| Page | Cell (col,row) | Text format | Colour rule |
|---|---|---|---|
| dashboard | (0,0) | `Up: {h:02}h {m:02}m` from `uptime_secs` | Primary |
| dashboard | (0,1) | `Mem: {used}/{total}M` via `mem_used_mb()` / `mem_total_mb()` | Primary |
| dashboard | (0,2) | `Tasks: {procs_total} ({procs_running}R)` | Primary |
| tasks | (0,0) | `Run: {procs_running}` | Primary |
| tasks | (0,1) | `Blk: {procs_blocked}` | Warning when `> 0`, else Primary |
| tasks | (1,0) | `Zmb: {procs_zombie}` | Critical when `> 0`, else Primary |
| tasks | (1,1) | `Tot: {procs_total}` | Primary |

Note what is *absent* and must be reported as not implemented: no clock page, no
CPU-percentage page, no per-core page, no network page, no disk page, and
`cpu_user/cpu_system/cpu_idle/cpu_iowait` in `Telemetry` are not drawn by any
view.

### Task 3 — Record the pixel geometry and title handling

Read `daemon/src/render/canvas.rs:8-16` and `:74-86`. The numbers are:

```
TITLE_X = 8    TITLE_Y = 6     TITLE_PX = 15.0   (Tone::Accent)
BODY_PX = 13.0
GRID_COL_OFFSET = 8   GRID_COL_WIDTH = 76
GRID_ROW_OFFSET = 28  GRID_ROW_HEIGHT = 22
```

Cell `(col,row)` is drawn at `x = 8 + col*76`, `y = 28 + row*22`, so dashboard
rows land at y = 28, 50, 72 in column 0 (x = 8), and tasks uses x = 8 and x = 84
at y = 28 and y = 50. The page title is *not* drawn by the view:
`Renderer::render` (`daemon/src/render/mod.rs:68-74`) calls `painter.title(&page.name)`
first, so the title text is the config's `name` field in the accent colour.

Verify with:
```bash
sed -n '8,16p;74,86p' daemon/src/render/canvas.rs
sed -n '68,74p' daemon/src/render/mod.rs
```

### Task 4 — Record which page is actually shown at runtime

```bash
grep -n 'default_page' daemon/src/config.rs docs/examples/config.toml
grep -rn 'switch_to' daemon/src --include='*.rs' | grep -v 'render/pages.rs'
```

Expected: `default_page = "dashboard"` (constant `DEFAULT_PAGE_ID` in
`config.rs:10`, `DisplayConfig::default` at `:89`, and `docs/examples/config.toml:17`),
and **no output** from the second grep. That proves `dashboard` is the page shown
at startup and `tasks` only appears if the operator edits `default_page` in the
config (hot-reloaded through `ConfigWatcher` -> `DaemonApp::apply` ->
`PageManager::update_config`, which re-selects by id).

### Task 5 — Optional evidence: render the dashboard headlessly

Only run this if visual proof is wanted. It needs no root and no panel:

```bash
cd /home/fedorevgr/Desktop/Stuff/S7/OS
cargo run --manifest-path daemon/Cargo.toml -- --headless --once
ls -l daemon/output.bmp output.bmp 2>/dev/null
```

Expected log tail:
```
[INFO  ajazz_daemon::device] Opening headless keyboard device
[INFO  ajazz_daemon::render] Headless mode: frame #1 saved to output.bmp
Frame exported to output.bmp
[INFO  ajazz_daemon] Single tick completed.
```
(the exact path depends on `device.output_image`, default `output.bmp`; the file
is written relative to the working directory). Headless telemetry comes from
`/proc/uptime` only, so uptime is real and the memory/task fields are 0 — that is
expected, not a bug. Do not open the BMP with image tools in a text-only agent;
its existence and size (160*96*3 + 54 = 46134 B for a 24-bit BMP) are the
evidence.

### Task 6 — Write the answer

Report, in this order, in plain text:

1. "Two pages are implemented: `dashboard` and `tasks`" with the registry
   location (`daemon/src/render/views.rs:15-18`).
2. Per page: config name, the fields drawn (table from Task 2), cell positions in
   pixels (Task 3), and the colour rules for Blk/Zmb.
3. Runtime behaviour: `dashboard` is what actually displays (`default_page`);
   `tasks` is reachable only by changing `default_page` in the config; there is
   no automatic rotation or input-driven switching.
4. Caveat: on real hardware the numbers are the module's stub telemetry, so the
   dashboard shows fixed values (uptime 1h, mem 16384 MB, 120 procs).
5. Not implemented: clock, CPU %, per-core, network, disk pages; the
   `cpu_user/cpu_system/cpu_idle/cpu_iowait` fields exist in `Telemetry` but are
   unused by any view.

If the user wants a permanent artefact, save the same content to
`docs/pages.md` and report the path; otherwise just answer.

## Tests / validation

This is a reporting task, so validation is consistency checking, not a new test
suite:

- The page count claimed in the answer must equal the number of `impl View for`
  matches from Task 1 (currently 2). If the answer says "two pages" while the
  grep returns three, the answer is wrong.
- Every format string quoted in the answer must appear verbatim in
  `daemon/src/render/views.rs`; re-grep one as a spot check:
  `grep -n 'Tasks: ' daemon/src/render/views.rs` must return the line at `:44`.
- The claim "no rotation" must be backed by the empty `switch_to` grep from
  Task 4.
- `cargo test --manifest-path daemon/Cargo.toml` must still report
  `20 passed` + `1 passed` (no code changed, so this is a no-op gate proving the
  tree was not modified).

## Risks, tradeoffs, and open questions

- Risk of confusing "implemented" with "visible". The important nuance is that
  `tasks` exists in code and tests but is never rendered unless the operator
  changes `default_page`; say this explicitly rather than listing two pages as if
  both appear.
- Risk of over-promising live data. All numeric fields come from the kernel stub
  on real hardware, so a screenshot is not proof that telemetry works.
- The `Tone::Warning` / `Tone::Critical` rules only fire on positive counts, and
  on the stub those counts are 0, so the alert colours are effectively never
  shown on the panel.
- Open question to raise (not to fix): should the tick rotate pages, or should
  page selection stay config-driven? There is a `switch_to` API ready for it but
  no caller.
- Open question: whether a clock page should reuse `TimeSyncPolicy`'s RTC data
  instead of `Telemetry`, since `Telemetry` carries no time-of-day field.
