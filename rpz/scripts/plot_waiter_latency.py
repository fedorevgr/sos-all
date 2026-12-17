#!/usr/bin/env python3
"""Plot wakeup-to-read-return latency vs concurrent waiter count N from CSV.

Two reader populations side by side: served readers (wake -> read() return)
and starved readers (wake -> back to sleep without data).

Usage:
    python3 rpz/scripts/plot_waiter_latency.py rpz/scripts/waiter_latency.csv rpz/inc/img/03_waiter_latency.pdf
"""

import csv
import math
import sys
from collections import defaultdict
from pathlib import Path

import matplotlib.pyplot as plt

SERIES = (
    ("wake_lat_avg_us", "wake_lat_max_us"),
    ("retry_lat_avg_us", "retry_lat_max_us"),
)


def load_grouped(csv_path: Path) -> dict[int, dict[str, list[float]]]:
    grouped: dict[int, dict[str, list[float]]] = defaultdict(
        lambda: {key: [] for pair in SERIES for key in pair}
    )
    with csv_path.open("r", encoding="utf-8") as f:
        for row in csv.DictReader(f):
            n = int(row["n_waiters"])
            for pair in SERIES:
                for key in pair:
                    grouped[n][key].append(float(row[key]))
    return dict(sorted(grouped.items()))


def mean_std(vals: list[float]) -> tuple[float, float]:
    mean = sum(vals) / len(vals)
    var = sum((v - mean) ** 2 for v in vals) / max(len(vals) - 1, 1)
    return mean, math.sqrt(var)


def plot_panel(ax, ns, means, stds, marker, linestyle, title):
    ax.errorbar(
        ns,
        means,
        yerr=stds,
        marker=marker,
        color="black",
        linestyle=linestyle,
        linewidth=1.3,
        capsize=3,
    )
    ax.set_title(title, fontsize=10)
    ax.set_xlabel("Число ожидающих процессов N")
    ax.set_ylabel("Задержка, мкс")
    ax.grid(True, linestyle="--", linewidth=0.5, alpha=0.6)


def main() -> None:
    if len(sys.argv) < 3:
        sys.exit("Usage: plot_waiter_latency.py <input.csv> <output.pdf>")

    csv_path = Path(sys.argv[1])
    out_path = Path(sys.argv[2])
    grouped = load_grouped(csv_path)

    ns = list(grouped.keys())
    stats: dict[str, tuple[list[float], list[float]]] = {}
    for pair in SERIES:
        for key in pair:
            vals = [mean_std(grouped[n][key]) for n in ns]
            stats[key] = ([v[0] for v in vals], [v[1] for v in vals])

    plt.rcParams.update(
        {
            "font.family": "serif",
            "font.size": 10,
            "axes.edgecolor": "black",
            "axes.linewidth": 0.8,
        }
    )

    fig, axes = plt.subplots(2, 2, figsize=(9.2, 6.4), dpi=200)
    (ax1, ax2), (ax3, ax4) = axes

    plot_panel(
        ax1, ns, *stats["wake_lat_avg_us"], "o", "-",
        "а) Средняя задержка пробуждения (обслуженные)",
    )
    plot_panel(
        ax2, ns, *stats["wake_lat_max_us"], "s", "--",
        "б) Пиковая задержка пробуждения (обслуженные)",
    )
    plot_panel(
        ax3, ns, *stats["retry_lat_avg_us"], "o", "-",
        "в) Средняя задержка пустого пробуждения (голодающие)",
    )
    plot_panel(
        ax4, ns, *stats["retry_lat_max_us"], "s", "--",
        "г) Пиковая задержка пустого пробуждения (голодающие)",
    )

    fig.tight_layout()
    out_path.parent.mkdir(parents=True, exist_ok=True)
    fig.savefig(out_path, bbox_inches="tight")
    fig.savefig(out_path.with_suffix(".png"), dpi=200, bbox_inches="tight")
    print(f"Saved {out_path} and {out_path.with_suffix('.png')}")


if __name__ == "__main__":
    main()
