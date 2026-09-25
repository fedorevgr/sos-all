// SPDX-License-Identifier: GPL-2.0
#include <linux/init.h>
#include <linux/module.h>
#include <linux/string.h>
#include <linux/usb.h>
#include "protocol.h"
#include "display.h"

MODULE_LICENSE("GPL");
MODULE_AUTHOR("IU7 Student");
MODULE_DESCRIPTION("Ajazz AK832 Pro USB Display Controller");
MODULE_VERSION("0.5");

/*
 * Colour to fill the panel with, changed by reloading the module:
 *
 *	sudo insmod ajazz_display.ko r=255 g=0 b=0     red
 *	sudo insmod ajazz_display.ko r=0 g=255 b=0     green
 *	sudo insmod ajazz_display.ko r=0 g=0 b=255     blue
 *
 * The default is full red plus full blue, the brightest pink the RGB565 panel
 * can show (0xF81F).
 */
static unsigned int r = 255;
static unsigned int g = 0;
static unsigned int b = 255;

module_param(r, uint, 0444);
MODULE_PARM_DESC(r, "Red channel, 0-255 (default 255)");
module_param(g, uint, 0444);
MODULE_PARM_DESC(g, "Green channel, 0-255 (default 0)");
module_param(b, uint, 0444);
MODULE_PARM_DESC(b, "Blue channel, 0-255 (default 255)");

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

/* Interface 2 while we hold it; NULL otherwise. */
static struct usb_interface *ajazz_data_intf;

/*
 * Interface 2 carries the image data pipe (usage page 0xFF68, 64 B IN +
 * 4096 B OUT) and usbhid owns it. That is the wrong owner for our purposes:
 * usbhid polls the IN endpoint for input reports this collection never sends,
 * and the per-chunk status report the firmware insists on would land in usbhid
 * instead of here.
 *
 * So detach usbhid and claim the interface, but only for the duration of one
 * upload. The window is short and the interface goes back the moment we are
 * done, so the keyboard never sits in a half-driven state.
 */
static int ajazz_data_interface_take(struct usb_interface *control)
{
	struct usb_device *udev = interface_to_usbdev(control);
	struct usb_interface *intf;
	int ret;

	intf = usb_ifnum_to_if(udev, AJAZZ_INTERFACE_DATA);
	if (!intf || intf == control) {
		dev_err(&control->dev, "ajazz_display: no interface %u\n",
			AJAZZ_INTERFACE_DATA);
		return -ENODEV;
	}

	if (intf->dev.driver) {
		/* Only usbhid; detaching anything else would be guesswork. */
		if (strcmp(intf->dev.driver->name, "usbhid")) {
			dev_err(&control->dev,
				"ajazz_display: interface %u is held by %s, leaving it alone\n",
				AJAZZ_INTERFACE_DATA, intf->dev.driver->name);
			return -EBUSY;
		}
		dev_info(&control->dev,
			 "ajazz_display: taking interface %u from usbhid\n",
			 AJAZZ_INTERFACE_DATA);
		device_release_driver(&intf->dev);
	}

	if (intf->dev.driver) {
		dev_err(&control->dev,
			"ajazz_display: interface %u still bound after release\n",
			AJAZZ_INTERFACE_DATA);
		return -EBUSY;
	}

	ret = usb_driver_claim_interface(&ajazz_driver, intf, NULL);
	if (ret) {
		dev_err(&control->dev,
			"ajazz_display: cannot claim interface %u: %d\n",
			AJAZZ_INTERFACE_DATA, ret);
		return ret;
	}

	ajazz_data_intf = intf;
	return 0;
}

/*
 * Give interface 2 back to usbhid.
 *
 * usb_driver_release_interface() on its own is not enough. It clears the
 * binding, but the only caller of usb_unbind_and_rebind_marked_interfaces() is
 * the hub's reset path in drivers/usb/core/hub.c, so a needs_binding flag set
 * here is never acted on and the interface just sits unbound -- which is
 * exactly what happened on the target machine: after rmmod, 6-6:1.2 stayed
 * driverless and its hidraw node never came back. So ask for the rebind
 * explicitly with device_attach(), which is what writing to the sysfs "bind"
 * attribute does.
 */
static void ajazz_data_interface_release(void)
{
	struct usb_interface *intf = ajazz_data_intf;
	int ret;

	if (!intf)
		return;

	ajazz_data_intf = NULL;
	usb_driver_release_interface(&ajazz_driver, intf);

	ret = device_attach(&intf->dev);
	if (ret <= 0)
		dev_info(&intf->dev,
			 "ajazz_display: interface %u went back unbound (%d)\n",
			 AJAZZ_INTERFACE_DATA, ret);
}

static int ajazz_probe(struct usb_interface *interface,
		       const struct usb_device_id *id)
{
	struct usb_device *udev = interface_to_usbdev(interface);
	int iface_num = interface->cur_altsetting->desc.bInterfaceNumber;
	struct ajazz_rgb color;
	ajazz_pixel_t pixel;
	int ret;

	/*
	 * The same VID/PID is used by both the wired keyboard and the 2.4 GHz
	 * receiver, and only the wired one has the 4096-byte data pipe, so the
	 * match is deliberately narrow.
	 */
	if (iface_num != AJAZZ_INTERFACE_CONTROL)
		return -ENODEV;

	if (r > 255 || g > 255 || b > 255) {
		dev_err(&interface->dev,
			"ajazz_display: r, g and b must each be 0-255, got %u/%u/%u\n",
			r, g, b);
		return -EINVAL;
	}

	color = (struct ajazz_rgb){ .r = (u8)r, .g = (u8)g, .b = (u8)b };
	pixel = ajazz_pixel_from_rgb(color);

	if (take_data_interface) {
		ret = ajazz_data_interface_take(interface);
		if (ret)
			return ret;
	}

	dev_info(&interface->dev,
		 "ajazz_display: control interface %d bound, rgb(%u,%u,%u) = 0x%04x\n",
		 iface_num, (unsigned int)color.r, (unsigned int)color.g,
		 (unsigned int)color.b, (unsigned int)pixel);

	ret = ajazz_display_draw_solid(udev, pixel);
	if (ret)
		dev_err(&interface->dev, "ajazz_display: render failed: %d\n",
			ret);

	/*
	 * Released on the success path as well as the failure path: the
	 * interface is needed only while the chunks are going out, and holding
	 * it past that would leave the keyboard's hidraw node missing for as
	 * long as this driver is loaded. Also note that a failed probe never
	 * gets a disconnect(), so this is the only chance to undo the claim.
	 */
	ajazz_data_interface_release();

	return ret;
}

static void ajazz_disconnect(struct usb_interface *interface)
{
	/*
	 * Interface 2 is only ever held between take and release inside probe,
	 * so there is normally nothing outstanding here. If this runs for the
	 * data interface it is because the device went away mid-upload.
	 */
	if (interface == ajazz_data_intf) {
		ajazz_data_intf = NULL;
		return;
	}

	dev_info(&interface->dev, "ajazz_display: control interface unbound\n");
}

module_usb_driver(ajazz_driver);
