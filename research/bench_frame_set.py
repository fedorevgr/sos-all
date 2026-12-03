#!/usr/bin/env python3
from __future__ import annotations

import argparse
import os
import time

from common import (
    DEFAULT_DEVICE_PATH,
    DEFAULT_USB_COUNT,
    DEFAULT_WARMUP_COUNT,
    NS_PER_US,
    RESULTS_DIR,
    add_common_args,
    append_csv_rows,
    build_frame_packet,
    make_run_id,
    print_summary,
    utc_now_iso,
)

CSV_PATH = RESULTS_DIR / "frame-set.csv"
CSV_FIELDS = ["run_id", "timestamp_utc", "iteration", "duration_us"]

FRAME_COLORS_RGB565 = (0x07E0, 0x001F)


def run_benchmark(
    count: int,
    warmup: int = DEFAULT_WARMUP_COUNT,
    device_path: str = DEFAULT_DEVICE_PATH,
    run_id: str | None = None,
) -> list[float]:
    rid = run_id if run_id is not None else make_run_id()
    packets = [build_frame_packet(color) for color in FRAME_COLORS_RGB565]
    durations_us: list[float] = []
    rows: list[dict[str, object]] = []

    fd = os.open(device_path, os.O_RDWR)
    try:
        for i in range(warmup):
            pkt = packets[i % len(packets)]
            written = os.write(fd, pkt)
            if written != len(pkt):
                raise RuntimeError(f"Short frame write during warmup: {written} != {len(pkt)}")

        for i in range(1, count + 1):
            pkt = packets[i % len(packets)]
            t0_ns = time.perf_counter_ns()
            written = os.write(fd, pkt)
            elapsed_us = (time.perf_counter_ns() - t0_ns) / NS_PER_US
            if written != len(pkt):
                raise RuntimeError(f"Short frame write at iteration {i}: {written} != {len(pkt)}")
            durations_us.append(elapsed_us)
            rows.append(
                {
                    "run_id": rid,
                    "timestamp_utc": utc_now_iso(),
                    "iteration": i,
                    "duration_us": f"{elapsed_us:.2f}",
                }
            )
    finally:
        os.close(fd)

    append_csv_rows(CSV_PATH, CSV_FIELDS, rows)
    print_summary("frame-set", durations_us)
    return durations_us


def main() -> None:
    parser = argparse.ArgumentParser(description="Benchmark AJAZZ_CMD_FRAME_RAW writes")
    add_common_args(parser, default_count=DEFAULT_USB_COUNT)
    args = parser.parse_args()
    run_benchmark(count=args.count, warmup=args.warmup, device_path=args.device)


if __name__ == "__main__":
    main()
