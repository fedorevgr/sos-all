#!/usr/bin/env python3
from __future__ import annotations

import csv
import math
from collections import defaultdict
from pathlib import Path

import matplotlib
matplotlib.use("Agg")
import matplotlib.path as mpath
import matplotlib.pyplot as plt
import matplotlib.ticker as ticker

# Python 3.14 changed super() deepcopy semantics, breaking matplotlib 3.10 Path.__deepcopy__.
mpath.Path.__deepcopy__ = lambda self, memo: mpath.Path(
    self.vertices.copy(),
    self.codes.copy() if self.codes is not None else None,
)

ROOT = Path(__file__).resolve().parent.parent
RESULTS_DIR = Path(__file__).resolve().parent / "results"
OUT_DIR = ROOT / "rpz" / "inc" / "img"

US_PER_MS = 1_000.0
DPI_PNG = 200
KERNEL_HIST_MAX_US = 13.0

COLOR_DARK = "#2b2b2b"
COLOR_GRAY_FILL = "#d9d9d9"
COLOR_BAND = "#e6e6e6"


def setup_academic_style() -> None:
    plt.rcParams.update(
        {
            "font.family": "DejaVu Sans",
            "font.size": 9.5,
            "axes.titlesize": 10.2,
            "axes.labelsize": 9.5,
            "xtick.labelsize": 8.5,
            "ytick.labelsize": 8.5,
            "legend.fontsize": 8.0,
            "axes.edgecolor": COLOR_DARK,
            "axes.linewidth": 0.9,
            "axes.spines.top": False,
            "axes.spines.right": False,
            "axes.grid": True,
            "grid.linestyle": ":",
            "grid.linewidth": 0.6,
            "grid.alpha": 0.65,
            "figure.facecolor": "white",
            "axes.facecolor": "white",
            "pdf.fonttype": 42,
        }
    )


def load_durations(filename: str, scale: float = 1.0) -> list[float]:
    path = RESULTS_DIR / filename
    with path.open("r", encoding="utf-8") as fh:
        return [float(row["duration_us"]) / scale for row in csv.DictReader(fh)]


def load_durations_by_run(filename: str, scale: float = 1.0) -> list[tuple[str, list[float]]]:
    path = RESULTS_DIR / filename
    grouped: dict[str, list[float]] = defaultdict(list)
    with path.open("r", encoding="utf-8") as fh:
        for row in csv.DictReader(fh):
            grouped[row["run_id"]].append(float(row["duration_us"]) / scale)
    return sorted(grouped.items())


def stats(values: list[float]) -> dict[str, float]:
    s = sorted(values)
    n = len(s)
    mean = sum(s) / n
    var = sum((x - mean) ** 2 for x in s) / (n - 1) if n > 1 else 0.0
    std = math.sqrt(var)
    return {
        "n": float(n),
        "mean": mean,
        "std": std,
        "cv_pct": (std / mean) * 100.0 if mean else 0.0,
        "p50": s[n // 2],
        "p95": s[min(n - 1, int(n * 0.95))],
        "min": s[0],
        "max": s[-1],
    }


def fmt_ru(value: float, decimals: int = 2) -> str:
    return f"{value:,.{decimals}f}".replace(",", "\u2009").replace(".", ",")


def save_figure(fig: plt.Figure, stem: str) -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    fig.savefig(OUT_DIR / f"{stem}.pdf", bbox_inches="tight")
    fig.savefig(OUT_DIR / f"{stem}.png", dpi=DPI_PNG, bbox_inches="tight")
    plt.close(fig)


def plot_metrics_histograms() -> None:
    kernel_runs = load_durations_by_run("kernel-metrics.csv", scale=1.0)
    proc_runs = load_durations_by_run("proc-metrics.csv", scale=1.0)
    _, kernel_vals = max(kernel_runs, key=lambda item: len(item[1]))
    _, proc_vals = max(proc_runs, key=lambda item: len(item[1]))

    fig, (ax_k, ax_p) = plt.subplots(1, 2, figsize=(10.2, 4.0))

    ks = stats(kernel_vals)
    in_range = [v for v in kernel_vals if v <= KERNEL_HIST_MAX_US]
    ax_k.hist(
        in_range,
        bins=20,
        range=(6.8, KERNEL_HIST_MAX_US),
        color=COLOR_GRAY_FILL,
        edgecolor=COLOR_DARK,
        linewidth=0.8,
    )
    ax_k.axvline(ks["mean"], color="black", linestyle="-", linewidth=1.4, label=f"Среднее = {fmt_ru(ks['mean'])} мкс")
    ax_k.axvline(ks["p95"], color="black", linestyle="--", linewidth=1.2, label=f"p95 = {fmt_ru(ks['p95'])} мкс")
    ax_k.set_xlim(6.5, KERNEL_HIST_MAX_US)
    ax_k.set_xlabel("Время сбора метрик, мкс")
    ax_k.set_ylabel("Частота")
    ax_k.set_title("а) Модуль ядра (/dev/ajazz_display)")
    ax_k.legend(loc="upper right", frameon=True, facecolor="white", edgecolor="#bbbbbb", fontsize=7.8)

    ps = stats(proc_vals)
    ax_p.hist(
        proc_vals,
        bins=18,
        color="white",
        edgecolor=COLOR_DARK,
        hatch="///",
        linewidth=0.8,
    )
    ax_p.axvline(ps["mean"], color="black", linestyle="-", linewidth=1.4, label=f"Среднее = {fmt_ru(ps['mean'], 0)} мкс")
    ax_p.axvline(ps["p95"], color="black", linestyle="--", linewidth=1.2, label=f"p95 = {fmt_ru(ps['p95'], 0)} мкс")
    ax_p.axvspan(ps["mean"] - ps["std"], ps["mean"] + ps["std"], color=COLOR_BAND, alpha=0.45, zorder=0, label=f"±σ (±{fmt_ru(ps['std'], 0)} мкс)")
    ax_p.set_xlabel("Время сбора метрик, мкс")
    ax_p.set_ylabel("Частота")
    ax_p.set_title("б) Чтение /proc")
    ax_p.xaxis.set_major_formatter(ticker.FuncFormatter(lambda x, _: fmt_ru(x, 0)))
    ax_p.legend(loc="upper right", frameon=True, facecolor="white", edgecolor="#bbbbbb", fontsize=7.8)

    fig.tight_layout(w_pad=2.2)
    save_figure(fig, "01_metrics_comparison")


def plot_usb_distributions() -> None:
    frame_ms = load_durations("frame-set.csv", scale=US_PER_MS)
    time_ms = load_durations("time-set.csv", scale=US_PER_MS)
    fs = stats(frame_ms)
    ts = stats(time_ms)

    fig, (ax_f, ax_t) = plt.subplots(1, 2, figsize=(10.2, 4.0))

    for ax, values, st, title, bins in [
        (ax_f, frame_ms, fs, f"а) Выгрузка кадра (30 728 Б, n = 90, CV = {fmt_ru(fs['cv_pct'])} %)", 14),
        (ax_t, time_ms, ts, f"б) Синхронизация ЧРВ (16 Б, n = 90, CV = {fmt_ru(ts['cv_pct'])} %)", 14),
    ]:
        ax.hist(
            values,
            bins=bins,
            color=COLOR_GRAY_FILL,
            edgecolor=COLOR_DARK,
            linewidth=0.85,
        )
        ax.axvline(st["mean"], color="black", linestyle="-", linewidth=1.5, label=f"Среднее = {fmt_ru(st['mean'])} мс")
        ax.axvline(st["p95"], color="black", linestyle="--", linewidth=1.2, label=f"p95 = {fmt_ru(st['p95'])} мс")
        ax.axvspan(st["mean"] - st["std"], st["mean"] + st["std"], color=COLOR_BAND, alpha=0.45, zorder=0, label=f"±σ (±{fmt_ru(st['std'])} мс)")
        ax.set_xlabel("Длительность операции, мс")
        ax.set_ylabel("Частота")
        ax.set_title(title, fontsize=9.6)
        ax.xaxis.set_major_formatter(ticker.FuncFormatter(lambda x, _: fmt_ru(x, 0)))
        ax.legend(loc="upper left", frameon=True, facecolor="white", edgecolor="#bbbbbb", fontsize=7.8)

    fig.tight_layout(w_pad=2.2)
    save_figure(fig, "02_usb_latency_dist")


def main() -> None:
    setup_academic_style()
    plot_metrics_histograms()
    plot_usb_distributions()
    print(f"Saved scientific histograms to {OUT_DIR}")


if __name__ == "__main__":
    main()
