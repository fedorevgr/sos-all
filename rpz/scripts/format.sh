#!/bin/bash
# Форматирует LaTeX (.tex) и BibTeX (.bib) файлы:
#   1) разбивает абзацы связного текста по принципу «одно предложение — одна строка»;
#   2) выравнивает отступы окружений и списков через tex-fmt.
#
# Использование:
#   ./scripts/format.sh                  — отформатировать все файлы РПЗ
#   ./scripts/format.sh content/intro.tex — отформатировать указанные файлы
set -euo pipefail

export PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
RPZ_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

if ! command -v tex-fmt >/dev/null 2>&1; then
	echo "не найден tex-fmt (установите: brew install tex-fmt)" >&2
	exit 1
fi

if [ $# -gt 0 ]; then
	FILES=("$@")
else
	cd "$RPZ_DIR"
	FILES=(
		report.tex
		content/*.tex
		etc/*.tex
		etc/*.bib
		inc/schemas/*.tex
		inc/diagrams/*.tex
	)
fi

python3 - "${FILES[@]}" <<'PY'
import re
import sys
from pathlib import Path

SKIP_ENVS = {
    "verbatim",
    "Verbatim",
    "lstlisting",
    "minted",
    "comment",
    "tikzpicture",
    "tabular",
    "tabularx",
    "longtable",
    "equation",
    "equation*",
    "align",
    "align*",
    "gather",
    "gather*",
    "math",
    "displaymath",
}

ABBREV_PATTERN = re.compile(
    r"(?:^|[\s~(\[{«])"
    r"(?:т\.\s*е|т\.\s*д|т\.\s*п|т\.\s*к|т\.\s*н|и\s+др|др|проф|доц|акад|"
    r"рис|табл|гл|разд|п|пп|с|стр|ст|ч|т|вып|им|г|гг|в|вв|руб|коп|"
    r"млн|млрд|тыс|см|ср|напр|ок|прим|пер|ред|сост|кн|обл|д|кв|корп|"
    r"[А-ЯЁA-Z]\.|[А-ЯЁA-Z]\.\s*[А-ЯЁA-Z])\.+$"
)

SENTENCE_SPLIT_RE = re.compile(r"([.!?]+)\s+(?=[А-ЯЁA-Z\\«$])")


def split_sentences_in_line(line: str) -> str:
    stripped = line.strip()
    if not stripped or stripped.startswith("%"):
        return line
    if stripped.startswith("\\") and not stripped.startswith(
        ("\\textbf", "\\textit", "\\emph", "\\texttt", "\\item")
    ):
        return line

    # Отделяем комментарий в конце строки (неэкранированный %)
    comment = ""
    body = line.rstrip("\n")
    m_comment = re.search(r"(?<!\\)%.*$", body)
    if m_comment:
        comment = body[m_comment.start() :]
        body = body[: m_comment.start()]

    indent_match = re.match(r"^(\s*)", body)
    indent = indent_match.group(1) if indent_match else ""

    parts = []
    last_idx = 0
    for match in SENTENCE_SPLIT_RE.finditer(body):
        end_punct = match.end(1)
        prefix = body[last_idx:end_punct]
        if ABBREV_PATTERN.search(prefix):
            continue
        # Не разбиваем внутри фигурных скобок одной команды (например \caption{...})
        open_braces = body[:end_punct].count("{") - body[:end_punct].count("}")
        if open_braces > 0:
            continue
        parts.append(body[last_idx:end_punct].strip())
        last_idx = match.end()

    if not parts:
        return line

    tail = body[last_idx:].strip()
    if tail:
        parts.append(tail)

    joined = ("\n" + indent).join(parts)
    return f"{indent}{joined}{comment}\n"


for filepath in sys.argv[1:]:
    path = Path(filepath)
    if not path.is_file() or path.suffix != ".tex":
        continue

    text = path.read_text(encoding="utf-8")
    # Защищаем \\[...], чтобы tex-fmt не принимал его за открывающую скобку \[
    text = re.sub(r"\\\\\[(\d+[^\]]*)\]", r"\\\\ [\1]", text)

    lines = text.splitlines(keepends=True)
    out_lines = []
    env_stack = []

    for line in lines:
        for m in re.finditer(r"\\begin\{([^}]+)\}", line):
            env_stack.append(m.group(1))
        in_skip_env = any(e in SKIP_ENVS for e in env_stack)

        if not in_skip_env:
            line = split_sentences_in_line(line)

        out_lines.append(line)

        for m in re.finditer(r"\\end\{([^}]+)\}", line):
            env_name = m.group(1)
            if env_name in env_stack:
                env_stack.remove(env_name)

    new_text = "".join(out_lines)
    if new_text != text:
        path.write_text(new_text, encoding="utf-8")
PY

tex-fmt --nowrap --tabsize 4 "${FILES[@]}"
