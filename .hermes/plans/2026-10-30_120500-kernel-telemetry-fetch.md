# Plan: Kernel Telemetry Harvesting (`module/telemetry.c`)

## Goal
Replace the hardcoded stub in [`ajazz_read()`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/module/main.c#L247-L307) with real ring-0 system telemetry collection in a dedicated compilation unit (`module/telemetry.c` + `module/telemetry.h`), decomposed by subsystem to match the C4 component architecture in [`docs/architecture/L2/kernel-mod.puml`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/docs/architecture/L2/kernel-mod.puml).

---

## Verified Kernel API Availability (`7.2.3-arch1-3`)
All required symbols are exported in `/lib/modules/$(uname -r)/build/Module.symvers` (`MODULE_LICENSE("GPL")` is already set in `module/main.c`):
- **Uptime:** `ktime_get_boottime_seconds()` (inline in `<linux/timekeeping.h>`)
- **Tasks (RCU):** `init_task` (`EXPORT_SYMBOL`), `for_each_process(p)` (`<linux/sched/signal.h>`), `rcu_read_lock()` / `rcu_read_unlock()` (`<linux/rcupdate.h>`)
- **CPU:** `kernel_cpustat` (`EXPORT_SYMBOL`), `kcpustat_cpu(cpu)` (`<linux/kernel_stat.h>`), `for_each_possible_cpu(cpu)` (`<linux/cpumask.h>`)
- **Memory:** `si_meminfo` (`EXPORT_SYMBOL`), `si_mem_available` (`EXPORT_SYMBOL_GPL`, `<linux/mm.h>`), `vm_node_stat` (`EXPORT_SYMBOL`), `global_node_page_state(NR_FILE_PAGES)` (`<linux/vmstat.h>`)

---

## Decomposition & File Layout

```mermaid
flowchart TD
    R["main.c: ajazz_read()"] --> C["telemetry.c: ajazz_telemetry_collect()"]
    C --> U["collect_uptime()"]
    C --> T["collect_tasks()"]
    C --> P["collect_cpu()"]
    C --> M["collect_memory()"]
    M --> K["pages_to_kb()"]
```

### 1. [`module/telemetry.h`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/module/telemetry.h) *(new)*
Public interface for the telemetry harvester:
```c
/* SPDX-License-Identifier: GPL-2.0 */
#ifndef _AJAZZ_TELEMETRY_H
#define _AJAZZ_TELEMETRY_H

#include "protocol.h"

/**
 * ajazz_telemetry_collect - harvest current system metrics into @telem
 * @telem: output structure to populate (zeroed before collection)
 *
 * Aggregates uptime, task state counts (under RCU), cumulative CPU time
 * across possible CPUs, and physical memory statistics. Safe to call from
 * process context on every read().
 */
void ajazz_telemetry_collect(struct ajazz_telemetry *telem);

#endif /* _AJAZZ_TELEMETRY_H */
```

### 2. [`module/telemetry.c`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/module/telemetry.c) *(new)*
Decomposed into single-responsibility static helpers plus one public coordinator:

1. **`static u64 pages_to_kb(unsigned long pages, unsigned int mem_unit)`**
   - Converts page counts to KiB via `((u64)pages * mem_unit) >> 10`.
2. **`static void collect_uptime(struct ajazz_telemetry *telem)`**
   - Sets `telem->uptime_secs = (u64)ktime_get_boottime_seconds();`.
3. **`static void collect_tasks(struct ajazz_telemetry *telem)`** *(Task Auditor)*
   - Acquires `rcu_read_lock()`, iterates `for_each_process(p)`:
     - Increments `procs_total`.
     - Reads `state = READ_ONCE(p->__state)` and `exit_state = READ_ONCE(p->exit_state)`.
     - Counts `TASK_RUNNING` (`procs_running`), `TASK_UNINTERRUPTIBLE` (`procs_blocked`), and `EXIT_ZOMBIE` (`procs_zombie`).
   - Releases `rcu_read_unlock()`.
4. **`static void collect_cpu(struct ajazz_telemetry *telem)`** *(CPU Monitor)*
   - Iterates `for_each_possible_cpu(cpu)` over `&kcpustat_cpu(cpu)`:
     - `cpu_user += cpustat[CPUTIME_USER] + cpustat[CPUTIME_NICE]`
     - `cpu_system += cpustat[CPUTIME_SYSTEM] + cpustat[CPUTIME_IRQ] + cpustat[CPUTIME_SOFTIRQ]`
     - `cpu_idle += cpustat[CPUTIME_IDLE]`
     - `cpu_iowait += cpustat[CPUTIME_IOWAIT]`
5. **`static void collect_memory(struct ajazz_telemetry *telem)`** *(Memory Auditor)*
   - Calls `si_meminfo(&si)` and `avail = si_mem_available()`.
   - Populates `mem_total_kb`, `mem_free_kb`, `mem_available_kb` (clamping `avail < 0` to `0`), `mem_buffers_kb`, and `mem_cached_kb` (`NR_FILE_PAGES` converted via `pages_to_kb`, minus `mem_buffers_kb` if greater).
6. **`void ajazz_telemetry_collect(struct ajazz_telemetry *telem)`** *(Coordinator)*
   - `memset(telem, 0, sizeof(*telem));`
   - Calls `collect_uptime(telem)`, `collect_tasks(telem)`, `collect_cpu(telem)`, `collect_memory(telem)`.

### 3. [`module/main.c`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/module/main.c) *(modify)*
- Add `#include "telemetry.h"`.
- In [`ajazz_read()`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/module/main.c#L247-L307), remove the 55-line stub/TODO block and replace with:
  ```c
  ajazz_telemetry_collect(&telem);
  ```

### 4. [`module/Makefile`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/module/Makefile) *(modify)*
- Append `telemetry.o` to `ajazz_display-y`:
  ```makefile
  obj-m := ajazz_display.o
  ajazz_display-y := main.o display.o telemetry.o
  ```

### 5. [`module/tests/test_telemetry.py`](file:///home/fedorevgr/Desktop/Stuff/S7/OS/module/tests/test_telemetry.py) *(new, optional verification)*
- Uses `BaseDeviceTest.read_telemetry()` and `struct.unpack("<QIIIIQQQQQQQQQ", data)` to assert:
  - `uptime_secs > 0` and within 5 s of `/proc/uptime`.
  - `procs_total > 0` and `procs_running >= 1`.
  - `mem_total_kb > 0` and matches `/proc/meminfo` `MemTotal`, and `mem_available_kb <= mem_total_kb`.
  - `cpu_user + cpu_system + cpu_idle > 0`.

---

## Verification Steps
1. **Build & warning gate:** `make clean && make` — confirm `telemetry.o` compiles with zero warnings/errors and `modpost` resolves all symbols into `build/ajazz_display.ko`.
2. **Reload module:** `pkexec rmmod ajazz_display 2>/dev/null; pkexec insmod build/ajazz_display.ko`.
3. **Run test suite:** `make check && pkexec env NON_INTERACTIVE=1 /usr/bin/python3 module/tests/run.py` — verify real metrics are returned and match `/proc`.
4. **Live daemon check:** run `ajazz-daemon --once` and confirm real uptime, RAM, and task counts render on the 160x96 panel.
