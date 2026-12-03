#!/usr/bin/env python3
from __future__ import annotations

import argparse
import os
import struct
import time

from common import (
    DEFAULT_DEVICE_PATH,
    DEFAULT_METRICS_COUNT,
    DEFAULT_WARMUP_COUNT,
    NS_PER_US,
    RESULTS_DIR,
    TELEMETRY_SIZE_BYTES,
    TELEMETRY_STRUCT_FMT,
    add_common_args,
    append_csv_rows,
    make_run_id,
    print_summary,
    utc_now_iso,
)

CSV_PATH = RESULTS_DIR / "kernel-metrics.csv"
CSV_FIELDS = ["run_id", "timestamp_utc", "iteration", "duration_us", "procs_total"]

PROCS_TOTAL_FIELD_IDX = 1


def collect_kernel_metrics(fd: int) -> tuple[int, ...]:
    raw = os.read(fd, TELEMETRY_SIZE_BYTES)
    if len(raw) != TELEMETRY_SIZE_BYTES:
        raise RuntimeError(f"Short telemetry read: {len(raw)} != {TELEMETRY_SIZE_BYTES}")
    return struct.unpack(TELEMETRY_STRUCT_FMT, raw)


def run_benchmark(
    count: int,
    warmup: int = DEFAULT_WARMUP_COUNT,
    device_path: str = DEFAULT_DEVICE_PATH,
    run_id: str | None = None,
) -> list[float]:
    rid = run_id if run_id is not None else make_run_id()
    durations_us: list[float] = []
    rows: list[dict[str, object]] = []

    fd = os.open(device_path, os.O_RDWR)
    try:
        for _ in range(warmup):
            collect_kernel_metrics(fd)

        for i in range(1, count + 1):
            t0_ns = time.perf_counter_ns()
            fields = collect_kernel_metrics(fd)
            elapsed_us = (time.perf_counter_ns() - t0_ns) / NS_PER_US
            durations_us.append(elapsed_us)
            rows.append(
                {
                    "run_id": rid,
                    "timestamp_utc": utc_now_iso(),
                    "iteration": i,
                    "duration_us": f"{elapsed_us:.2f}",
                    "procs_total": fields[PROCS_TOTAL_FIELD_IDX],
                }
            )
    finally:
        os.close(fd)

    append_csv_rows(CSV_PATH, CSV_FIELDS, rows)
    print_summary("kernel-metrics", durations_us)
    return durations_us


def main() -> None:
    parser = argparse.ArgumentParser(description="Benchmark telemetry reads from /dev/ajazz_display")
    add_common_args(parser, default_count=DEFAULT_METRICS_COUNT)
    args = parser.parse_args()
    run_benchmark(count=args.count, warmup=args.warmup, device_path=args.device)


if __name__ == "__main__":
    main()
