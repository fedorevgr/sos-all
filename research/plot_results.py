#!/usr/bin/env python3
from __future__ import annotations

import csv
import math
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

COLOR_DARK = "#2b2b2b"
COLOR_GRAY_FILL = "#d9d9d9"
COLOR_LIGHT_FILL = "#f4f4f4"
COLOR_BAND = "#e6e6e6"


def setup_academic_style() -> None:
    plt.rcParams.update(
        {
            "font.family": "DejaVu Sans",
            "font.size": 9.5,
            "axes.titlesize": 10.5,
            "axes.labelsize": 9.5,
            "xtick.labelsize": 8.5,
            "ytick.labelsize": 8.5,
            "legend.fontsize": 8.5,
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
        "p99": s[min(n - 1, int(n * 0.99))],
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


def plot_metrics_comparison() -> None:
    kernel_us = load_durations("kernel-metrics.csv", scale=1.0)
    proc_us = load_durations("proc-metrics.csv", scale=1.0)
    ks = stats(kernel_us)
    ps = stats(proc_us)

    fig, (ax_box, ax_ecdf) = plt.subplots(
        1, 2, figsize=(10.2, 4.0), gridspec_kw={"width_ratios": [1.0, 1.25]}
    )

    bp = ax_box.boxplot(
        [kernel_us, proc_us],
        tick_labels=["Модуль ядра\n(/dev/ajazz_display)", "Чтение\n/proc"],
        widths=0.42,
        patch_artist=True,
        showfliers=True,
        flierprops={"marker": "s", "markersize": 2.5, "markerfacecolor": "none", "markeredgecolor": "#666666"},
        medianprops={"color": "black", "linewidth": 1.6},
        whiskerprops={"color": COLOR_DARK, "linewidth": 1.0},
        capprops={"color": COLOR_DARK, "linewidth": 1.0},
    )
    bp["boxes"][0].set(facecolor=COLOR_GRAY_FILL, edgecolor=COLOR_DARK, linewidth=1.1)
    bp["boxes"][1].set(facecolor="white", edgecolor=COLOR_DARK, linewidth=1.1, hatch="///")

    ax_box.set_yscale("log")
    ax_box.set_ylim(3.5, 22_000)
    ax_box.set_ylabel("Время сбора метрик, мкс (лог. шкала)")
    ax_box.set_title("Распределение времени (n = 600)")

    ax_box.text(
        1,
        ks["max"] * 1.45,
        f"мед. {fmt_ru(ks['p50'])} мкс\n(p95 = {fmt_ru(ks['p95'])})",
        ha="center",
        va="bottom",
        fontsize=8,
    )
    ax_box.text(
        2,
        ps["max"] * 1.25,
        f"мед. {fmt_ru(ps['p50'], 0)} мкс\n(p95 = {fmt_ru(ps['p95'], 0)})",
        ha="center",
        va="bottom",
        fontsize=8,
    )
    speedup_med = ps["p50"] / ks["p50"]
    ax_box.annotate(
        f"×{fmt_ru(speedup_med, 0)} быстрее\n(по медиане)",
        xy=(1.55, 380),
        ha="center",
        va="center",
        fontsize=8.5,
        bbox={"boxstyle": "round,pad=0.3", "facecolor": "white", "edgecolor": COLOR_DARK, "linewidth": 0.8},
    )

    for values, label, style in [
        (kernel_us, f"Модуль ядра (ср. {fmt_ru(ks['mean'])} мкс)", {"color": "black", "linestyle": "-", "linewidth": 1.8}),
        (proc_us, f"Чтение /proc (ср. {fmt_ru(ps['mean'], 0)} мкс)", {"color": "black", "linestyle": "--", "linewidth": 1.6}),
    ]:
        xs = sorted(values)
        ys = [(idx + 1) / len(xs) for idx in range(len(xs))]
        ax_ecdf.step(xs, ys, where="post", label=label, **style)

    ax_ecdf.axhline(0.95, color="#777777", linestyle=":", linewidth=0.9)
    ax_ecdf.text(120, 0.96, "p95", fontsize=7.5, color="#555555")
    ax_ecdf.set_xscale("log")
    ax_ecdf.set_xlim(5, 12_000)
    ax_ecdf.set_ylim(0, 1.04)
    ax_ecdf.set_xlabel("Время сбора метрик, мкс (лог. шкала)")
    ax_ecdf.set_ylabel("Эмпирическая ФР (ECDF)")
    ax_ecdf.set_title("Эмпирическая функция распределения")
    ax_ecdf.legend(loc="center", frameon=True, facecolor="white", edgecolor="#bbbbbb")

    fig.tight_layout(w_pad=2.2)
    save_figure(fig, "01_metrics_comparison")


def plot_usb_distributions() -> None:
    frame_ms = load_durations("frame-set.csv", scale=US_PER_MS)
    time_ms = load_durations("time-set.csv", scale=US_PER_MS)
    fs = stats(frame_ms)
    ts = stats(time_ms)

    fig, (ax_f, ax_t) = plt.subplots(1, 2, figsize=(10.2, 3.8))

    for ax, values, st, title, bins in [
        (ax_f, frame_ms, fs, "Выгрузка кадра (30 728 Б, n = 90)", 14),
        (ax_t, time_ms, ts, "Синхронизация ЧРВ (16 Б, n = 90)", 14),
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
        ax.set_ylabel("Число замеров, шт.")
        ax.set_title(title)
        ax.xaxis.set_major_formatter(ticker.FuncFormatter(lambda x, _: fmt_ru(x, 0)))
        ax.legend(loc="upper left", frameon=True, facecolor="white", edgecolor="#bbbbbb", fontsize=7.8)

    fig.tight_layout(w_pad=2.2)
    save_figure(fig, "02_usb_latency_dist")


def plot_usb_series() -> None:
    frame_ms = load_durations("frame-set.csv", scale=US_PER_MS)
    time_ms = load_durations("time-set.csv", scale=US_PER_MS)
    fs = stats(frame_ms)
    ts = stats(time_ms)

    fig, (ax_f, ax_t) = plt.subplots(1, 2, figsize=(10.2, 3.6))

    for ax, values, st, title, ylim in [
        (ax_f, frame_ms, fs, "Выгрузка кадра (AJAZZ_CMD_FRAME_RAW)", (1298, 1328)),
        (ax_t, time_ms, ts, "Синхронизация ЧРВ (AJAZZ_CMD_SET_TIME)", (250, 272)),
    ]:
        xs = list(range(1, len(values) + 1))
        ax.axhspan(st["mean"] - 2 * st["std"], st["mean"] + 2 * st["std"], color=COLOR_BAND, alpha=0.7, label="μ ± 2σ")
        ax.axhline(st["mean"], color="black", linestyle="--", linewidth=1.2, label=f"μ = {fmt_ru(st['mean'])} мс")
        ax.plot(xs, values, color=COLOR_DARK, linewidth=0.9, marker="o", markersize=2.3, label="Замер")
        ax.set_xlim(0, len(values) + 2)
        ax.set_ylim(*ylim)
        ax.set_xlabel("Номер замера")
        ax.set_ylabel("Длительность, мс")
        ax.set_title(f"{title}\n(CV = {fmt_ru(st['cv_pct'])} %)")
        ax.yaxis.set_major_formatter(ticker.FuncFormatter(lambda y, _: fmt_ru(y, 0)))
        ax.legend(loc="lower right", frameon=True, facecolor="white", edgecolor="#bbbbbb", fontsize=7.8)

    fig.tight_layout(w_pad=2.2)
    save_figure(fig, "03_usb_series")


def main() -> None:
    setup_academic_style()
    plot_metrics_comparison()
    plot_usb_distributions()
    plot_usb_series()
    print(f"Saved scientific plots to {OUT_DIR}")


if __name__ == "__main__":
    main()
