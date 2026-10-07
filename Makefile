# Top-level build for the Ajazz AK832 Pro display project.
#
#   make            build the kernel module into build/
#   make clean      remove its build artifacts
#   make check      syntax-check test scripts (no kernel headers needed)
#
# Everything is built out of tree: KDIR is the running kernel's build directory,
# MODULE_DIR is where the sources live, and BUILD_DIR is where all compilation
# artifacts are placed. `make -C $(KDIR) M=$(MODULE_DIR) MO=$(BUILD_DIR) ...`
# builds external modules using kbuild's separate output directory support.

MODULE_DIR := $(CURDIR)/module
BUILD_DIR  := $(CURDIR)/build
KDIR       ?= /lib/modules/$(shell uname -r)/build

.PHONY: all module clean check

all: module

module:
	@mkdir -p $(BUILD_DIR)
	$(MAKE) -C $(KDIR) M=$(MODULE_DIR) MO=$(BUILD_DIR) modules

clean:
	@if [ -d $(BUILD_DIR) ]; then \
		$(MAKE) -C $(KDIR) M=$(MODULE_DIR) MO=$(BUILD_DIR) clean; \
	fi
	@$(MAKE) -C $(KDIR) M=$(MODULE_DIR) clean
	rm -rf $(BUILD_DIR)

# Check module test scripts
check:
	python3 -m py_compile module/tests/*.py
	@echo "module/tests: ok"

# Architecture diagrams: every docs/architecture/**/*.puml is rendered into
# docs/out/architecture/ keeping the same directory shape, so L0/schema.puml
# lands in docs/out/architecture/L0/. Levels that have no source yet (L1, L2)
# simply contribute nothing.
#
# PlantUML and the C4 library are a user-local install, see
# ~/.local/share/plantuml/README.md. Graphviz is not needed: PlantUML falls
# back to its built-in Smetana layout. PNG is the default because the diagrams
# end up in a document; `make docs PUML_FLAGS=-tsvg` for vector
# (svg | png | pdf | txt).
#
# The output file is named after the diagram, not the source: `@startuml Context`
# in L0/schema.puml produces Context.png. Two sources in the same level must not
# share a diagram name or they will overwrite each other.
export PLANTUML_LIMIT_SIZE ?= 16384
PLANTUML   ?= plantuml
PUML_FLAGS ?= -tpng
DOCS_SRC   := docs/architecture
DOCS_OUT   := docs/out/architecture

.PHONY: docs

docs:
	@files=$$(find $(DOCS_SRC) -name '*.puml' | sort); \
	if [ -z "$$files" ]; then echo "docs: no .puml sources under $(DOCS_SRC)"; exit 0; fi; \
	for f in $$files; do \
		d="$(DOCS_OUT)/$$(dirname "$${f#$(DOCS_SRC)/}")"; \
		mkdir -p "$$d"; \
		echo "  PUML $$f -> $$d/"; \
		$(PLANTUML) $(PUML_FLAGS) -o "$(CURDIR)/$$d" "$$f" || exit 1; \
	done; \
	echo "docs: ok"
