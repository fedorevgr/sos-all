MODULE_NAME := ajazz_display

obj-m := $(MODULE_NAME).o
$(MODULE_NAME)-y := main.o display.o

KDIR := /lib/modules/$(shell uname -r)/build
PWD := $(shell pwd)

all:
	$(MAKE) -C $(KDIR) M=$(PWD) modules

clean:
	$(MAKE) -C $(KDIR) M=$(PWD) clean
