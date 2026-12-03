#!/usr/bin/env python3
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT_DIR = ROOT / "rpz" / "inc" / "listings"

SOURCES: list[tuple[str, str, int | None]] = [
    ("module/protocol.h", "protocol.h", None),
    ("module/main.c", "main.c", None),
    ("module/display.c", "display.c", None),
    ("module/telemetry.c", "telemetry.c", None),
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


if __name__ == "__main__":
    main()
