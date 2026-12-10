MAIN:=report
REPORT_DIR:=out
RELEASE_DIR:=release
COMPRESS_SH:=scripts/compress.sh
FORMAT_SH:=scripts/format.sh

# Дистрибутив TeX по умолчанию (/Library/TeX/texbin) — BasicTeX, в нём нет
# pgfplots.sty, который требует bmstu.cls. Полной TeX Live отдаём приоритет.
TL_BIN:=/usr/local/texlive/2025/bin/universal-darwin
ifneq ($(wildcard $(TL_BIN)/pdflatex),)
export PATH:=$(TL_BIN):$(PATH)
endif

PDF_LATEX_OPTS:="pdflatex -shell-escape -file-line-error -interaction=nonstopmode -synctex=1"
LATEXMK_OPTS:=-pdf -pdflatex=$(PDF_LATEX_OPTS) -outdir=$(REPORT_DIR) -auxdir=$(REPORT_DIR) $(MAIN)

.PHONY: all report task listings open fmt clean

all: report

listings:
	python3 scripts/strip_listings.py

$(REPORT_DIR):
	mkdir -p $(REPORT_DIR)
	mkdir -p $(REPORT_DIR)/etc
	mkdir -p $(REPORT_DIR)/content
	mkdir -p $(REPORT_DIR)/inc/schemas
	mkdir -p $(REPORT_DIR)/inc/diagrams

$(RELEASE_DIR):
	mkdir -p $(RELEASE_DIR)

report: listings $(REPORT_DIR) $(RELEASE_DIR) *.tex content/*.tex etc/*.tex etc/*.bib inc/schemas/*.tex inc/diagrams/*.tex
	latexmk $(LATEXMK_OPTS)
	-bibtex $(REPORT_DIR)/$(MAIN)
	latexmk $(LATEXMK_OPTS)
	latexmk $(LATEXMK_OPTS)
	cp $(REPORT_DIR)/$(MAIN).pdf $(RELEASE_DIR)/$(MAIN).pdf
	@if command -v gs >/dev/null 2>&1 && [ -x $(COMPRESS_SH) ]; then \
		$(COMPRESS_SH) $(RELEASE_DIR)/$(MAIN).pdf; \
	fi

task: $(REPORT_DIR) $(RELEASE_DIR) etc/task.tex
	pdflatex -file-line-error -interaction=nonstopmode -output-directory=$(REPORT_DIR) etc/task.tex
	cp $(REPORT_DIR)/task.pdf $(RELEASE_DIR)/task.pdf

open:
	$(MAKE) report
	open $(REPORT_DIR)/$(MAIN).pdf

fmt:
	./$(FORMAT_SH)

clean:
	rm -rf $(REPORT_DIR) $(RELEASE_DIR)
