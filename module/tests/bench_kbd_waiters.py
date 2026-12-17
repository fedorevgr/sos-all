#!/usr/bin/env python3
"""Benchmark wakeup-to-read-return latency vs number of concurrent waiting readers.

Run on the Arch Linux testbench with ajazz_display.ko loaded:
    sudo python3 module/tests/bench_kbd_waiters.py --out rpz/scripts/waiter_latency.csv
"""

import argparse
import csv
import os
import pty
import signal
import struct
import termios
import time
from pathlib import Path

DEVICE_PATH_DEFAULT = "/dev/ajazz_display"
INPUT_DIAG_SIZE = 144
MAX_WAITER_PIDS = 16
INPUT_DIAG_FMT = f"<4I{MAX_WAITER_PIDS}I8Q"
DEFAULT_COUNTS = (1, 2, 5, 10, 20, 40, 80)
WARMUP_ROUNDS = 5
MEASURE_ROUNDS = 30
SETTLE_DELAY_SEC = 0.12
ROUND_DELAY_SEC = 0.03


def read_diag(dev_fd: int) -> dict:
    raw = os.read(dev_fd, INPUT_DIAG_SIZE)
    if len(raw) != INPUT_DIAG_SIZE:
        raise RuntimeError(f"Short read from {DEVICE_PATH_DEFAULT}: {len(raw)} B")
    f = struct.unpack(INPUT_DIAG_FMT, raw)
    return {
        "waiters_count": f[0],
        "evdev_waiters": f[1],
        "tty_waiters": f[2],
        "probe_missed": f[3],
        "waiter_pids": [pid for pid in f[4 : 4 + MAX_WAITER_PIDS] if pid != 0],
        "wake_lat_last_us": f[20],
        "wake_lat_avg_us": f[21],
        "wake_lat_max_us": f[22],
        "wake_samples": f[23],
        "retry_lat_last_us": f[24],
        "retry_lat_avg_us": f[25],
        "retry_lat_max_us": f[26],
        "retry_samples": f[27],
    }


def configure_raw_pty(slave_fd: int) -> None:
    attrs = termios.tcgetattr(slave_fd)
    attrs[3] &= ~(termios.ICANON | termios.ECHO)
    attrs[6][termios.VMIN] = 1
    attrs[6][termios.VTIME] = 0
    termios.tcsetattr(slave_fd, termios.TCSANOW, attrs)


def spawn_pty_readers(slave_fd: int, count: int) -> list[int]:
    pids: list[int] = []
    for _ in range(count):
        pid = os.fork()
        if pid == 0:
            try:
                while True:
                    chunk = os.read(slave_fd, 1)
                    if not chunk:
                        break
                    os.sched_yield()
            except OSError:
                pass
            finally:
                os._exit(0)
        pids.append(pid)
    return pids


def stop_children(pids: list[int]) -> None:
    for pid in pids:
        try:
            os.kill(pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
    for pid in pids:
        try:
            os.waitpid(pid, 0)
        except ChildProcessError:
            pass


def run_series(dev_fd: int, n_waiters: int, rounds: int) -> list[dict]:
    master_fd, slave_fd = pty.openpty()
    configure_raw_pty(slave_fd)
    pids = spawn_pty_readers(slave_fd, n_waiters)
    os.close(slave_fd)

    rows: list[dict] = []
    try:
        time.sleep(SETTLE_DELAY_SEC)
        burst = b"x" * n_waiters

        for _ in range(WARMUP_ROUNDS):
            os.write(master_fd, burst)
            time.sleep(ROUND_DELAY_SEC)

        for r in range(1, rounds + 1):
            before = read_diag(dev_fd)
            os.write(master_fd, burst)
            time.sleep(ROUND_DELAY_SEC)
            after = read_diag(dev_fd)
            rows.append(
                {
                    "n_waiters": n_waiters,
                    "round": r,
                    "observed_waiters": before["waiters_count"],
                    "probe_missed": after["probe_missed"],
                    "wake_lat_last_us": after["wake_lat_last_us"],
                    "wake_lat_avg_us": after["wake_lat_avg_us"],
                    "wake_lat_max_us": after["wake_lat_max_us"],
                    "delta_samples": after["wake_samples"] - before["wake_samples"],
                    "retry_lat_last_us": after["retry_lat_last_us"],
                    "retry_lat_avg_us": after["retry_lat_avg_us"],
                    "retry_lat_max_us": after["retry_lat_max_us"],
                    "delta_retry": after["retry_samples"] - before["retry_samples"],
                }
            )
    finally:
        stop_children(pids)
        os.close(master_fd)

    return rows


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--device", default=DEVICE_PATH_DEFAULT)
    parser.add_argument(
        "--counts",
        type=int,
        nargs="+",
        default=list(DEFAULT_COUNTS),
    )
    parser.add_argument("--rounds", type=int, default=MEASURE_ROUNDS)
    parser.add_argument("--out", type=Path, default=Path("rpz/scripts/waiter_latency.csv"))
    args = parser.parse_args()

    dev_fd = os.open(args.device, os.O_RDONLY)
    all_rows: list[dict] = []
    try:
        print(
            f"{'N':>4} | {'obs_W':>5} | {'avg_us':>8} | {'max_us':>8} | "
            f"{'ravg_us':>8} | {'rmax_us':>8} | {'missed':>6}"
        )
        print("-" * 66)
        for n in args.counts:
            rows = run_series(dev_fd, n, args.rounds)
            all_rows.extend(rows)
            avg_mean = sum(r["wake_lat_avg_us"] for r in rows) / len(rows)
            max_peak = max(r["wake_lat_max_us"] for r in rows)
            ravg_mean = sum(r["retry_lat_avg_us"] for r in rows) / len(rows)
            rmax_peak = max(r["retry_lat_max_us"] for r in rows)
            obs_max = max(r["observed_waiters"] for r in rows)
            missed = rows[-1]["probe_missed"]
            print(
                f"{n:4d} | {obs_max:5d} | {avg_mean:8.2f} | {max_peak:8d} | "
                f"{ravg_mean:8.2f} | {rmax_peak:8d} | {missed:6d}"
            )
    finally:
        os.close(dev_fd)

    args.out.parent.mkdir(parents=True, exist_ok=True)
    fieldnames = [
        "n_waiters",
        "round",
        "observed_waiters",
        "probe_missed",
        "wake_lat_last_us",
        "wake_lat_avg_us",
        "wake_lat_max_us",
        "delta_samples",
        "retry_lat_last_us",
        "retry_lat_avg_us",
        "retry_lat_max_us",
        "delta_retry",
    ]
    with args.out.open("w", newline="", encoding="utf-8") as f:
        writer = csv.DictWriter(f, fieldnames=fieldnames)
        writer.writeheader()
        writer.writerows(all_rows)
    print(f"\nSaved {len(all_rows)} rows to {args.out}")


if __name__ == "__main__":
    main()
