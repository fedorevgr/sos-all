#!/usr/bin/env python3
"""Plot wakeup-to-read-return latency vs concurrent waiter count N from CSV.

Usage:
    python3 rpz/scripts/plot_waiter_latency.py rpz/scripts/waiter_latency.csv rpz/inc/img/03_waiter_latency.pdf
"""

import csv
import math
import sys
from collections import defaultdict
from pathlib import Path

import matplotlib.pyplot as plt


def load_grouped(csv_path: Path) -> dict[int, tuple[list[float], list[float]]]:
    grouped: dict[int, tuple[list[float], list[float]]] = defaultdict(lambda: ([], []))
    with csv_path.open("r", encoding="utf-8") as f:
        for row in csv.DictReader(f):
            n = int(row["n_waiters"])
            grouped[n][0].append(float(row["wake_lat_avg_us"]))
            grouped[n][1].append(float(row["wake_lat_max_us"]))
    return dict(sorted(grouped.items()))


def mean_std(vals: list[float]) -> tuple[float, float]:
    mean = sum(vals) / len(vals)
    var = sum((v - mean) ** 2 for v in vals) / max(len(vals) - 1, 1)
    return mean, math.sqrt(var)


def main() -> None:
    if len(sys.argv) < 3:
        sys.exit("Usage: plot_waiter_latency.py <input.csv> <output.pdf>")

    csv_path = Path(sys.argv[1])
    out_path = Path(sys.argv[2])
    grouped = load_grouped(csv_path)

    ns = list(grouped.keys())
    avg_means = []
    avg_stds = []
    max_means = []
    max_stds = []

    for n in ns:
        avgs, maxs = grouped[n]
        am, asd = mean_std(avgs)
        mm, msd = mean_std(maxs)
        avg_means.append(am)
        avg_stds.append(asd)
        max_means.append(mm)
        max_stds.append(msd)

    plt.rcParams.update(
        {
            "font.family": "serif",
            "font.size": 10,
            "axes.edgecolor": "black",
            "axes.linewidth": 0.8,
        }
    )

    fig, (ax1, ax2) = plt.subplots(1, 2, figsize=(9.2, 3.6), dpi=200)

    ax1.errorbar(
        ns,
        avg_means,
        yerr=avg_stds,
        marker="o",
        color="black",
        linewidth=1.3,
        capsize=3,
    )
    ax1.set_title("а) Средняя задержка пробуждения", fontsize=10)
    ax1.set_xlabel("Число ожидающих процессов N")
    ax1.set_ylabel("Задержка, мкс")
    ax1.grid(True, linestyle="--", linewidth=0.5, alpha=0.6)

    ax2.errorbar(
        ns,
        max_means,
        yerr=max_stds,
        marker="s",
        color="black",
        linestyle="--",
        linewidth=1.3,
        capsize=3,
    )
    ax2.set_title("б) Пиковая задержка пробуждения", fontsize=10)
    ax2.set_xlabel("Число ожидающих процессов N")
    ax2.set_ylabel("Задержка, мкс")
    ax2.grid(True, linestyle="--", linewidth=0.5, alpha=0.6)

    fig.tight_layout()
    out_path.parent.mkdir(parents=True, exist_ok=True)
    fig.savefig(out_path, bbox_inches="tight")
    fig.savefig(out_path.with_suffix(".png"), dpi=200, bbox_inches="tight")
    print(f"Saved {out_path} and {out_path.with_suffix('.png')}")


if __name__ == "__main__":
    main()
