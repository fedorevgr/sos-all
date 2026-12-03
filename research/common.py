from __future__ import annotations

import argparse
import csv
import datetime
import struct
from pathlib import Path

DEFAULT_DEVICE_PATH = "/dev/ajazz_display"
RESULTS_DIR = Path(__file__).resolve().parent / "results"

AJAZZ_USER_PACKET_MAGIC = 0x414A5A50
AJAZZ_CMD_FRAME_RAW = 0x01
AJAZZ_CMD_SET_TIME = 0x03

DISPLAY_WIDTH = 160
DISPLAY_HEIGHT = 96
BYTES_PER_PIXEL = 2
DISPLAY_FRAME_SIZE_BYTES = DISPLAY_WIDTH * DISPLAY_HEIGHT * BYTES_PER_PIXEL

TELEMETRY_STRUCT_FMT = "<Q6I13Q"
TELEMETRY_SIZE_BYTES = struct.calcsize(TELEMETRY_STRUCT_FMT)

NS_PER_US = 1_000.0
US_PER_MS = 1_000.0

DEFAULT_USB_COUNT = 20
DEFAULT_METRICS_COUNT = 500
DEFAULT_WARMUP_COUNT = 3


def make_run_id() -> str:
    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")


def utc_now_iso() -> str:
    return datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="milliseconds")


def build_packet(cmd: int, payload: bytes) -> bytes:
    header = struct.pack("<IHH", AJAZZ_USER_PACKET_MAGIC, cmd, len(payload))
    return header + payload


def build_frame_packet(pixel_rgb565: int) -> bytes:
    pixel = struct.pack("<H", pixel_rgb565)
    payload = pixel * (DISPLAY_WIDTH * DISPLAY_HEIGHT)
    return build_packet(AJAZZ_CMD_FRAME_RAW, payload)


def build_time_packet(dt: datetime.datetime | None = None) -> bytes:
    now = dt if dt is not None else datetime.datetime.now()
    dow = (now.weekday() + 1) % 7
    payload = struct.pack(
        "<HBBBBBB",
        now.year,
        now.month,
        now.day,
        now.hour,
        now.minute,
        now.second,
        dow,
    )
    return build_packet(AJAZZ_CMD_SET_TIME, payload)


def append_csv_rows(
    csv_path: Path,
    fieldnames: list[str],
    rows: list[dict[str, object]],
) -> None:
    csv_path.parent.mkdir(parents=True, exist_ok=True)
    needs_header = (not csv_path.exists()) or (csv_path.stat().st_size == 0)
    with csv_path.open("a", encoding="utf-8", newline="") as fh:
        writer = csv.DictWriter(fh, fieldnames=fieldnames)
        if needs_header:
            writer.writeheader()
        writer.writerows(rows)


def print_summary(label: str, durations_us: list[float]) -> None:
    if not durations_us:
        print(f"{label}: no samples")
        return
    ordered = sorted(durations_us)
    count = len(ordered)
    mean_us = sum(ordered) / count
    p50_us = ordered[count // 2]
    p95_us = ordered[min(count - 1, (count * 95) // 100)]
    min_us = ordered[0]
    max_us = ordered[-1]
    print(
        f"{label:18} | n={count:4d} | "
        f"mean={mean_us:10.2f} us ({mean_us / US_PER_MS:7.3f} ms) | "
        f"p50={p50_us:10.2f} us | p95={p95_us:10.2f} us | "
        f"min={min_us:10.2f} us | max={max_us:10.2f} us"
    )


def add_common_args(
    parser: argparse.ArgumentParser,
    default_count: int,
    default_warmup: int = DEFAULT_WARMUP_COUNT,
    include_device: bool = True,
) -> None:
    parser.add_argument(
        "-n",
        "--count",
        type=int,
        default=default_count,
        help=f"number of measured iterations (default: {default_count})",
    )
    parser.add_argument(
        "--warmup",
        type=int,
        default=default_warmup,
        help=f"number of unrecorded warmup iterations (default: {default_warmup})",
    )
    if include_device:
        parser.add_argument(
            "--device",
            default=DEFAULT_DEVICE_PATH,
            help=f"character device path (default: {DEFAULT_DEVICE_PATH})",
        )
