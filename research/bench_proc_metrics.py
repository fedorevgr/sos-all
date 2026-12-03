#!/usr/bin/env python3
from __future__ import annotations

import argparse
import os
import time

from common import (
    DEFAULT_METRICS_COUNT,
    DEFAULT_WARMUP_COUNT,
    NS_PER_US,
    RESULTS_DIR,
    add_common_args,
    append_csv_rows,
    make_run_id,
    print_summary,
    utc_now_iso,
)

CSV_PATH = RESULTS_DIR / "proc-metrics.csv"
CSV_FIELDS = ["run_id", "timestamp_utc", "iteration", "duration_us", "procs_total"]

PROC_ROOT = "/proc"


def collect_proc_metrics() -> dict[str, int]:
    with open("/proc/uptime", "r", encoding="utf-8") as fh:
        uptime_secs = int(float(fh.read().split()[0]))

    cpu_user = cpu_system = cpu_idle = cpu_iowait = 0
    with open("/proc/stat", "r", encoding="utf-8") as fh:
        first_line = fh.readline().split()
        if len(first_line) >= 6 and first_line[0] == "cpu":
            cpu_user = int(first_line[1]) + int(first_line[2])
            cpu_system = int(first_line[3])
            cpu_idle = int(first_line[4])
            cpu_iowait = int(first_line[5])

    mem_total_kb = mem_free_kb = mem_available_kb = mem_buffers_kb = mem_cached_kb = 0
    with open("/proc/meminfo", "r", encoding="utf-8") as fh:
        for line in fh:
            if line.startswith("MemTotal:"):
                mem_total_kb = int(line.split()[1])
            elif line.startswith("MemFree:"):
                mem_free_kb = int(line.split()[1])
            elif line.startswith("MemAvailable:"):
                mem_available_kb = int(line.split()[1])
            elif line.startswith("Buffers:"):
                mem_buffers_kb = int(line.split()[1])
            elif line.startswith("Cached:"):
                mem_cached_kb = int(line.split()[1])

    pgfault_total = pgfault_major = 0
    with open("/proc/vmstat", "r", encoding="utf-8") as fh:
        for line in fh:
            if line.startswith("pgfault "):
                pgfault_total = int(line.split()[1])
            elif line.startswith("pgmajfault "):
                pgfault_major = int(line.split()[1])
    pgfault_minor = max(0, pgfault_total - pgfault_major)

    procs_total = 0
    procs_running = 0
    procs_sleeping = 0
    procs_blocked = 0
    procs_zombie = 0
    threads_total = 0
    ctx_voluntary = 0
    ctx_involuntary = 0

    for entry in os.scandir(PROC_ROOT):
        if not entry.name.isdigit():
            continue
        status_path = os.path.join(entry.path, "status")
        try:
            with open(status_path, "r", encoding="utf-8") as fh:
                procs_total += 1
                for line in fh:
                    if line.startswith("State:"):
                        state = line.split()[1]
                        if state == "R":
                            procs_running += 1
                        elif state == "S":
                            procs_sleeping += 1
                        elif state == "D":
                            procs_blocked += 1
                        elif state == "Z":
                            procs_zombie += 1
                    elif line.startswith("Threads:"):
                        threads_total += int(line.split()[1])
                    elif line.startswith("voluntary_ctxt_switches:"):
                        ctx_voluntary += int(line.split()[1])
                    elif line.startswith("nonvoluntary_ctxt_switches:"):
                        ctx_involuntary += int(line.split()[1])
        except (FileNotFoundError, ProcessLookupError, PermissionError):
            continue

    return {
        "uptime_secs": uptime_secs,
        "procs_total": procs_total,
        "procs_running": procs_running,
        "procs_sleeping": procs_sleeping,
        "procs_blocked": procs_blocked,
        "procs_zombie": procs_zombie,
        "threads_total": threads_total,
        "cpu_user": cpu_user,
        "cpu_system": cpu_system,
        "cpu_idle": cpu_idle,
        "cpu_iowait": cpu_iowait,
        "mem_total_kb": mem_total_kb,
        "mem_free_kb": mem_free_kb,
        "mem_available_kb": mem_available_kb,
        "mem_buffers_kb": mem_buffers_kb,
        "mem_cached_kb": mem_cached_kb,
        "ctx_voluntary": ctx_voluntary,
        "ctx_involuntary": ctx_involuntary,
        "pgfault_minor": pgfault_minor,
        "pgfault_major": pgfault_major,
    }


def run_benchmark(
    count: int,
    warmup: int = DEFAULT_WARMUP_COUNT,
    run_id: str | None = None,
) -> list[float]:
    rid = run_id if run_id is not None else make_run_id()
    durations_us: list[float] = []
    rows: list[dict[str, object]] = []

    for _ in range(warmup):
        collect_proc_metrics()

    for i in range(1, count + 1):
        t0_ns = time.perf_counter_ns()
        metrics = collect_proc_metrics()
        elapsed_us = (time.perf_counter_ns() - t0_ns) / NS_PER_US
        durations_us.append(elapsed_us)
        rows.append(
            {
                "run_id": rid,
                "timestamp_utc": utc_now_iso(),
                "iteration": i,
                "duration_us": f"{elapsed_us:.2f}",
                "procs_total": metrics["procs_total"],
            }
        )

    append_csv_rows(CSV_PATH, CSV_FIELDS, rows)
    print_summary("proc-metrics", durations_us)
    return durations_us


def main() -> None:
    parser = argparse.ArgumentParser(description="Benchmark equivalent telemetry collection via /proc")
    add_common_args(parser, default_count=DEFAULT_METRICS_COUNT, include_device=False)
    args = parser.parse_args()
    run_benchmark(count=args.count, warmup=args.warmup)


if __name__ == "__main__":
    main()
