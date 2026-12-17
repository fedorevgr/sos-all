# Top-level build for the Ajazz AK832 Pro Linux driver and utility.
#
#   make            build the kernel module into build/
#   make utility    build the Rust user-space utility (release)
#   make check      syntax-check Python tests and run Rust unit tests
#   make clean      remove kernel module build artifacts

MODULE_DIR := $(CURDIR)/module
BUILD_DIR  := $(CURDIR)/build
KDIR       ?= /lib/modules/$(shell uname -r)/build

.PHONY: all module utility clean check

all: module

module:
	@mkdir -p $(BUILD_DIR)
	$(MAKE) -C $(KDIR) M=$(MODULE_DIR) MO=$(BUILD_DIR) modules

utility:
	cargo build --release --manifest-path utility/Cargo.toml

clean:
	@if [ -d $(BUILD_DIR) ]; then \
		$(MAKE) -C $(KDIR) M=$(MODULE_DIR) MO=$(BUILD_DIR) clean; \
	fi
	@$(MAKE) -C $(KDIR) M=$(MODULE_DIR) clean
	rm -rf $(BUILD_DIR)

check:
	python3 -m py_compile module/tests/*.py
	cargo test --manifest-path utility/Cargo.toml
	@echo "checks: ok"
