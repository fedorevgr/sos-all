// SPDX-License-Identifier: GPL-2.0
#include <linux/init.h>
#include <linux/module.h>
#include <linux/usb.h>
#include "protocol.h"
#include "display.h"

MODULE_LICENSE("GPL");
MODULE_AUTHOR("IU7 Student");
MODULE_DESCRIPTION("Ajazz AK832 Pro USB Display Controller");
MODULE_VERSION("0.4");

static bool take_data_interface = true;
module_param(take_data_interface, bool, 0644);
MODULE_PARM_DESC(take_data_interface,
	"Claim interface 2 from usbhid to use the 4096-byte image data pipe (default: Y)");

static const struct usb_device_id ajazz_id_table[] = {
	{ USB_DEVICE(USB_VENDOR_ID_AJAZZ, USB_PRODUCT_ID_AJAZZ) },
	{ }
};
MODULE_DEVICE_TABLE(usb, ajazz_id_table);

static int ajazz_probe(struct usb_interface *interface,
		       const struct usb_device_id *id);
static void ajazz_disconnect(struct usb_interface *interface);

static struct usb_driver ajazz_driver = {
	.name = "ajazz_display",
	.id_table = ajazz_id_table,
	.probe = ajazz_probe,
	.disconnect = ajazz_disconnect,
};

/* Interface 2, claimed on behalf of the control interface; NULL when not held. */
static struct usb_interface *ajazz_data_intf;

/*
 * Interface 2 carries the image data pipe (usage page 0xFF68, 64 B IN +
 * 4096 B OUT). usbhid owns it, but it is the wrong owner: usbhid polls the IN
 * endpoint for input reports this collection never sends, and the per-chunk
 * status report we must read would land in usbhid instead of here.
 *
 * So detach whatever holds interface 2 and claim it. needs_binding makes the
 * USB core re-probe the interface with the other drivers once ours goes away,
 * which is how usbhid gets it back after rmmod.
 */
static int ajazz_take_data_interface(struct usb_interface *control)
{
	struct usb_device *udev = interface_to_usbdev(control);
	struct usb_interface *intf;
	int ret;

	intf = usb_ifnum_to_if(udev, AJAZZ_INTERFACE_DATA);
	if (!intf || intf == control) {
		dev_err(&control->dev, "no interface %u on this device\n",
			AJAZZ_INTERFACE_DATA);
		return -ENODEV;
	}

	if (intf->dev.driver) {
		dev_info(&control->dev,
			 "ajazz_display: taking interface %u over from %s\n",
			 AJAZZ_INTERFACE_DATA, intf->dev.driver->name);
		device_release_driver(&intf->dev);
	}

	if (intf->dev.driver)
		return -EBUSY;

	ret = usb_driver_claim_interface(&ajazz_driver, intf, NULL);
	if (ret) {
		dev_err(&control->dev, "cannot claim interface %u: %d\n",
			AJAZZ_INTERFACE_DATA, ret);
		return ret;
	}

	intf->needs_binding = 1;
	ajazz_data_intf = intf;
	return 0;
}

static int ajazz_probe(struct usb_interface *interface,
		       const struct usb_device_id *id)
{
	struct usb_device *udev = interface_to_usbdev(interface);
	int iface_num = interface->cur_altsetting->desc.bInterfaceNumber;
	int ret;

	/*
	 * The same VID/PID is used by both the wired keyboard and the 2.4 GHz
	 * receiver, and only the wired one has the 4096-byte data pipe, so the
	 * match is deliberately narrow.
	 */
	if (iface_num != AJAZZ_INTERFACE_CONTROL)
		return -ENODEV;

	if (take_data_interface) {
		ret = ajazz_take_data_interface(interface);
		if (ret)
			return ret;
	}

	dev_info(&interface->dev, "ajazz_display: control interface %d bound\n",
		 iface_num);

	ret = ajazz_display_fill_pink(udev);
	if (ret)
		dev_err(&interface->dev, "ajazz_display: render failed: %d\n",
			ret);

	return ret;
}

static void ajazz_disconnect(struct usb_interface *interface)
{
	/*
	 * The data interface is one we claimed ourselves, so it is unbound
	 * without ever having been probed. There is nothing to undo: the USB
	 * core unwinds our binding on module exit, and needs_binding has it
	 * re-probed by usbhid.
	 */
	if (interface == ajazz_data_intf) {
		ajazz_data_intf = NULL;
		return;
	}

	dev_info(&interface->dev, "ajazz_display: control interface unbound\n");
}

module_usb_driver(ajazz_driver);
