#!/bin/bash
# Сжимает PDF на месте: compress.sh <путь-к-pdf>
set -euo pipefail

if [ $# -ne 1 ]; then
	echo "использование: $0 <файл.pdf>" >&2
	exit 1
fi

src="$1"

if [ ! -f "$src" ]; then
	echo "файл не найден: $src" >&2
	exit 1
fi

if ! command -v gs >/dev/null; then
	echo "не найден ghostscript (gs)" >&2
	exit 1
fi

# gs не умеет читать и писать один и тот же файл, поэтому работаем через копию
tmp=$(mktemp "${TMPDIR:-/tmp}/compress-XXXXXX.pdf")
trap 'rm -f "$tmp"' EXIT
cp "$src" "$tmp"

gs -sDEVICE=pdfwrite \
	-dCompatibilityLevel=1.4 \
	-dNOPAUSE \
	-dOptimize=true \
	-dQUIET \
	-dBATCH \
	-dRemoveUnusedFonts=true \
	-dRemoveUnusedImages=true \
	-dOptimizeResources=true \
	-dDetectDuplicateImages \
	-dCompressFonts=true \
	-dEmbedAllFonts=true \
	-dSubsetFonts=true \
	-dPreserveAnnots=true \
	-dPreserveMarkedContent=true \
	-dPreserveOverprintSettings=true \
	-dPreserveHalftoneInfo=true \
	-dPreserveOPIComments=true \
	-dPreserveDeviceN=true \
	-dMaxInlineImageSize=0 \
	-sOutputFile="$src" \
	"$tmp"
