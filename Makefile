# Top-level build for the Ajazz AK832 Pro display project.
#
#   make            build the kernel module
#   make clean      remove its build artifacts
#   make check      syntax-check the user-space tools (no kernel headers needed)
#
# Everything is built out of tree: KDIR is the running kernel's build directory,
# MODULE_DIR is where the sources live. `make -C $(KDIR) M=$(MODULE_DIR) ...`
# is the two-argument kbuild invocation for an external module.

MODULE_DIR := $(CURDIR)/module
KDIR       ?= /lib/modules/$(shell uname -r)/build

.PHONY: all module clean check

all: module

module:
	$(MAKE) -C $(KDIR) M=$(MODULE_DIR) modules

clean:
	$(MAKE) -C $(KDIR) M=$(MODULE_DIR) clean

# The daemon is not written yet; when it is, its own check goes here too.
check:
	python3 -m py_compile cli/*.py
	@echo "cli: ok"
