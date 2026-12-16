#!/usr/bin/env python3
from dataclasses import dataclass
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[2]
OUT_DIR = ROOT / "rpz" / "inc" / "listings"

DEFAULT_TAB_WIDTH = 4
DEFAULT_MAX_LINE_COLS = 96
DEFAULT_FIRST_PAGE_WITH_CHAPTER_LINES = 49
DEFAULT_FIRST_PAGE_LINES = 53
DEFAULT_CONT_PAGE_LINES = 55
DEFAULT_BREAK_WINDOW_LINES = 14

TOP_LEVEL_DECL_RE = re.compile(
    r"^(static |int |void |ssize_t |struct |enum |typedef |module_|#define |#endif)"
)


@dataclass(frozen=True)
class AppendixListingSpec:
    filename: str
    number: str
    caption: str
    label: str
    language: str = "C"


@dataclass(frozen=True)
class AppendixPaginationConfig:
    first_page_with_chapter_lines: int = DEFAULT_FIRST_PAGE_WITH_CHAPTER_LINES
    first_page_lines: int = DEFAULT_FIRST_PAGE_LINES
    cont_page_lines: int = DEFAULT_CONT_PAGE_LINES
    break_window_lines: int = DEFAULT_BREAK_WINDOW_LINES
    max_line_cols: int = DEFAULT_MAX_LINE_COLS
    tab_width: int = DEFAULT_TAB_WIDTH


APPENDIX_A_LISTINGS: tuple[AppendixListingSpec, ...] = (
    AppendixListingSpec(
        filename="protocol.h",
        number="А.1",
        caption=r"Заголовочный файл протокола и двоичного интерфейса ВФС (\textit{module/protocol.h})",
        label="lst:app-protocol-h",
    ),
    AppendixListingSpec(
        filename="main.c",
        number="А.2",
        caption=r"Загружаемый модуль ядра и обработчики символьного устройства ВФС (\textit{module/main.c})",
        label="lst:app-main-c",
    ),
    AppendixListingSpec(
        filename="display.c",
        number="А.3",
        caption=r"Функции DMA-совместимого обмена USB и выгрузки кадров (\textit{module/display.c})",
        label="lst:app-display-c",
    ),
    AppendixListingSpec(
        filename="input_diag.c",
        number="А.4",
        caption=r"Перехват чтения подсистемы ввода и формирование диагностического пакета (\textit{module/input\_diag.c})",
        label="lst:app-input-diag-c",
    ),
)

SOURCES: list[tuple[str, str, int | None]] = [
    ("module/protocol.h", "protocol.h", None),
    ("module/main.c", "main.c", None),
    ("module/display.c", "display.c", None),
    ("module/input_diag.c", "input_diag.c", None),
    ("utility/src/protocol/frame.rs", "frame.rs", 76),
    ("utility/src/device/chardev.rs", "chardev.rs", None),
    ("utility/src/app/core.rs", "core.rs", 150),
]


def strip_comments(src: str, is_rust: bool) -> str:
    out: list[str] = []
    i = 0
    n = len(src)

    while i < n:
        ch = src[i]

        if is_rust and ch == "r" and i + 1 < n and src[i + 1] in ('"', "#"):
            j = i + 1
            while j < n and src[j] == "#":
                j += 1
            if j < n and src[j] == '"':
                hashes = j - (i + 1)
                end_delim = '"' + "#" * hashes
                end_pos = src.find(end_delim, j + 1)
                if end_pos != -1:
                    out.append(src[i : end_pos + len(end_delim)])
                    i = end_pos + len(end_delim)
                    continue

        if ch == '"':
            start = i
            i += 1
            while i < n:
                if src[i] == "\\":
                    i += 2
                elif src[i] == '"':
                    i += 1
                    break
                else:
                    i += 1
            out.append(src[start:i])
            continue

        if ch == "'":
            if is_rust and i + 1 < n and (src[i + 1].isalpha() or src[i + 1] == "_"):
                if i + 2 >= n or src[i + 2] != "'":
                    out.append(ch)
                    i += 1
                    continue
            start = i
            i += 1
            while i < n:
                if src[i] == "\\":
                    i += 2
                elif src[i] == "'":
                    i += 1
                    break
                else:
                    i += 1
            out.append(src[start:i])
            continue

        if ch == "/" and i + 1 < n and src[i + 1] == "/":
            i += 2
            while i < n and src[i] != "\n":
                i += 1
            continue

        if ch == "/" and i + 1 < n and src[i + 1] == "*":
            depth = 1
            i += 2
            while i < n and depth > 0:
                if is_rust and src[i] == "/" and i + 1 < n and src[i + 1] == "*":
                    depth += 1
                    i += 2
                elif src[i] == "*" and i + 1 < n and src[i + 1] == "/":
                    depth -= 1
                    i += 2
                else:
                    if src[i] == "\n":
                        out.append("\n")
                    i += 1
            continue

        out.append(ch)
        i += 1

    raw_lines = "".join(out).splitlines()
    cleaned: list[str] = []
    prev_blank = True
    for line in raw_lines:
        stripped = line.rstrip()
        if not stripped:
            if not prev_blank:
                cleaned.append("")
                prev_blank = True
        else:
            cleaned.append(stripped)
            prev_blank = False

    while cleaned and not cleaned[-1]:
        cleaned.pop()

    return "\n".join(cleaned) + "\n"


def remove_goto_in_display(code: str) -> str:
    replacements = [
        (
            "\tif (!cmd || !rsp) {\n"
            "\t\tret = -ENOMEM;\n"
            "\t\tgoto out;\n"
            "\t}",
            "\tif (!cmd || !rsp) {\n"
            "\t\tkfree(cmd);\n"
            "\t\tkfree(rsp);\n"
            "\t\treturn -ENOMEM;\n"
            "\t}",
        ),
        (
            "\tif (ret < 0) {\n"
            "\t\tpr_err(\"ajazz_display: SET_REPORT opcode 0x%02x failed: %d\\n\",\n"
            "\t\t       opcode, ret);\n"
            "\t\tgoto out;\n"
            "\t}",
            "\tif (ret < 0) {\n"
            "\t\tpr_err(\"ajazz_display: SET_REPORT opcode 0x%02x failed: %d\\n\",\n"
            "\t\t       opcode, ret);\n"
            "\t\tkfree(cmd);\n"
            "\t\tkfree(rsp);\n"
            "\t\treturn ret;\n"
            "\t}",
        ),
        (
            "\tmsleep(AJAZZ_CMD_DELAY_MS);\n"
            "\tret = 0;\n\n"
            "out:\n"
            "\tkfree(cmd);\n"
            "\tkfree(rsp);\n"
            "\treturn ret;",
            "\tmsleep(AJAZZ_CMD_DELAY_MS);\n"
            "\tkfree(cmd);\n"
            "\tkfree(rsp);\n"
            "\treturn 0;",
        ),
    ]
    for old, new in replacements:
        assert old in code, f"Expected pattern not found in display.c: {old!r}"
        code = code.replace(old, new, 1)
    return code


def visual_line_height(line: str, cfg: AppendixPaginationConfig) -> int:
    width = len(line.expandtabs(cfg.tab_width))
    if width <= cfg.max_line_cols:
        return 1
    return (width + cfg.max_line_cols - 1) // cfg.max_line_cols


def choose_split_point(
    lines: list[str],
    start: int,
    max_end: int,
    cfg: AppendixPaginationConfig,
) -> int:
    min_cand = max(start + 1, max_end - cfg.break_window_lines)
    best_blank: int | None = None
    best_brace: int | None = None

    for cand in range(max_end, min_cand - 1, -1):
        prev_line = lines[cand - 1]
        next_line = lines[cand]
        if prev_line == "" and TOP_LEVEL_DECL_RE.match(next_line):
            return cand
        if best_blank is None and prev_line == "":
            best_blank = cand
        if best_brace is None and prev_line.strip() in ("}", "};"):
            best_brace = cand

    if best_blank is not None:
        return best_blank
    if best_brace is not None:
        return best_brace
    return max_end


def split_file_into_pages(
    lines: list[str],
    first_page_budget: int,
    cfg: AppendixPaginationConfig,
) -> list[tuple[int, int]]:
    total = len(lines)
    chunks: list[tuple[int, int]] = []
    start = 0
    is_first = True

    while start < total:
        budget = first_page_budget if is_first else cfg.cont_page_lines
        used = 0
        end = start
        while end < total:
            h = visual_line_height(lines[end], cfg)
            if end > start and used + h > budget:
                break
            used += h
            end += 1

        if end >= total:
            chunks.append((start + 1, total))
            break

        split_at = choose_split_point(lines, start, end, cfg)
        chunks.append((start + 1, split_at))
        start = split_at
        is_first = False

    return chunks


def generate_appendix_a_tex(cfg: AppendixPaginationConfig | None = None) -> None:
    config = cfg or AppendixPaginationConfig()
    blocks: list[str] = []

    for idx, spec in enumerate(APPENDIX_A_LISTINGS):
        file_lines = (OUT_DIR / spec.filename).read_text(encoding="utf-8").splitlines()
        first_budget = (
            config.first_page_with_chapter_lines
            if idx == 0
            else config.first_page_lines
        )
        chunks = split_file_into_pages(file_lines, first_budget, config)

        if idx > 0:
            blocks.append(r"\clearpage")

        total_chunks = len(chunks)
        for chunk_idx, (first_line, last_line) in enumerate(chunks):
            if chunk_idx > 0:
                blocks.append(r"\clearpage")

            opts = [
                f"    language={spec.language},",
                f"    firstline={first_line},",
                f"    lastline={last_line},",
                f"    firstnumber={first_line},",
            ]
            if chunk_idx == 0:
                opts.append(f"    caption={{{spec.caption}}},")
                opts.append(f"    label={{{spec.label}}}")
            elif chunk_idx == total_chunks - 1:
                opts.append(f"    title={{Окончание листинга {spec.number}}}")
            else:
                opts.append(f"    title={{Продолжение листинга {spec.number}}}")

            block = (
                "\\lstinputlisting[\n"
                + "\n".join(opts)
                + f"\n]{{inc/listings/{spec.filename}}}"
            )
            blocks.append(block)

    (OUT_DIR / "appendix_a_body.tex").write_text(
        "\n\n".join(blocks) + "\n", encoding="utf-8"
    )


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    for rel_src, dst_name, max_lines in SOURCES:
        src_path = ROOT / rel_src
        text = src_path.read_text(encoding="utf-8")
        if max_lines is not None:
            text = "\n".join(text.splitlines()[:max_lines]) + "\n"
        result = strip_comments(text, is_rust=rel_src.endswith(".rs"))
        if dst_name == "display.c":
            result = remove_goto_in_display(result)
        (OUT_DIR / dst_name).write_text(result, encoding="utf-8")
    generate_appendix_a_tex()


if __name__ == "__main__":
    main()
