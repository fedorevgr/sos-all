#!/usr/bin/env python3
from __future__ import annotations

import argparse

import bench_frame_set
import bench_kernel_metrics
import bench_proc_metrics
import bench_time_set
from common import (
    DEFAULT_DEVICE_PATH,
    DEFAULT_METRICS_COUNT,
    DEFAULT_USB_COUNT,
    DEFAULT_WARMUP_COUNT,
    RESULTS_DIR,
    make_run_id,
)


def main() -> None:
    parser = argparse.ArgumentParser(description="Run all Ajazz AK832 Pro research benchmarks")
    parser.add_argument(
        "--usb-count",
        type=int,
        default=DEFAULT_USB_COUNT,
        help=f"iterations for frame-set and time-set (default: {DEFAULT_USB_COUNT})",
    )
    parser.add_argument(
        "--metrics-count",
        type=int,
        default=DEFAULT_METRICS_COUNT,
        help=f"iterations for proc-metrics and kernel-metrics (default: {DEFAULT_METRICS_COUNT})",
    )
    parser.add_argument(
        "--warmup",
        type=int,
        default=DEFAULT_WARMUP_COUNT,
        help=f"warmup iterations per benchmark (default: {DEFAULT_WARMUP_COUNT})",
    )
    parser.add_argument(
        "--device",
        default=DEFAULT_DEVICE_PATH,
        help=f"character device path (default: {DEFAULT_DEVICE_PATH})",
    )
    args = parser.parse_args()

    run_id = make_run_id()
    print(f"Run ID: {run_id} -> {RESULTS_DIR}")

    bench_proc_metrics.run_benchmark(count=args.metrics_count, warmup=args.warmup, run_id=run_id)
    bench_kernel_metrics.run_benchmark(
        count=args.metrics_count,
        warmup=args.warmup,
        device_path=args.device,
        run_id=run_id,
    )
    bench_time_set.run_benchmark(
        count=args.usb_count,
        warmup=args.warmup,
        device_path=args.device,
        run_id=run_id,
    )
    bench_frame_set.run_benchmark(
        count=args.usb_count,
        warmup=args.warmup,
        device_path=args.device,
        run_id=run_id,
    )


if __name__ == "__main__":
    main()
