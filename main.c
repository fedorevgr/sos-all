#include <linux/init.h>
#include <linux/module.h>
#include <linux/usb.h>
#include "protocol.h"
#include "display.h"

MODULE_LICENSE("GPL");
MODULE_AUTHOR("IU7 Student");
MODULE_DESCRIPTION("Ajazz AK832 Pro USB Display Controller");
MODULE_VERSION("0.3");

static const struct usb_device_id ajazz_id_table[] = {
    { USB_DEVICE(USB_VENDOR_ID_AJAZZ, USB_PRODUCT_ID_AJAZZ) },
    { }
};
MODULE_DEVICE_TABLE(usb, ajazz_id_table);

static int ajazz_probe(struct usb_interface *interface, const struct usb_device_id *id)
{
    struct usb_device *udev = interface_to_usbdev(interface);
    int iface_num = interface->cur_altsetting->desc.bInterfaceNumber;

    if (iface_num != AJAZZ_INTERFACE_SCREEN)
        return -ENODEV;

    pr_info("ajazz_display: Target interface %d bound, rendering\n", iface_num);
    return ajazz_display_fill_pink(udev);
}

static void ajazz_disconnect(struct usb_interface *interface)
{
    pr_info("ajazz_display: Interface unbound\n");
}

static struct usb_driver ajazz_driver = {
    .name = "ajazz_display",
    .id_table = ajazz_id_table,
    .probe = ajazz_probe,
    .disconnect = ajazz_disconnect,
};

module_usb_driver(ajazz_driver);
