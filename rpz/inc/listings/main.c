#include <linux/err.h>
#include <linux/init.h>
#include <linux/kref.h>
#include <linux/miscdevice.h>
#include <linux/module.h>
#include <linux/mutex.h>
#include <linux/slab.h>
#include <linux/string.h>
#include <linux/uaccess.h>
#include <linux/usb.h>
#include "protocol.h"
#include "display.h"
#include "input_diag.h"

MODULE_LICENSE("GPL");
MODULE_AUTHOR("Evgrafov Fedor");
MODULE_DESCRIPTION("Ajazz AK832 Pro USB Display Controller");
MODULE_VERSION("0.7");

static bool take_data_interface = true;
module_param(take_data_interface, bool, 0644);
MODULE_PARM_DESC(take_data_interface,
	"Claim interface 2 from usbhid for the image data pipe (default: Y). "
	"With N the control pipe is bound but write() fails with -ENODEV.");

static const struct usb_device_id ajazz_id_table[] = {
	{ USB_DEVICE(USB_VENDOR_ID_AJAZZ, USB_PRODUCT_ID_AJAZZ) },
	{ }
};
MODULE_DEVICE_TABLE(usb, ajazz_id_table);

struct ajazz_device {
	struct kref kref;
	struct mutex io_mutex;
	struct usb_device *udev;
	struct usb_interface *control;
	struct usb_interface *data;
	int open_count;
	bool disconnected;
};

static int ajazz_probe(struct usb_interface *interface,
		       const struct usb_device_id *id);
static void ajazz_disconnect(struct usb_interface *interface);

static struct usb_driver ajazz_driver = {
	.name = "ajazz_display",
	.id_table = ajazz_id_table,
	.probe = ajazz_probe,
	.disconnect = ajazz_disconnect,
};

static DEFINE_MUTEX(ajazz_lock);

static struct ajazz_device *ajazz_dev;

static void ajazz_device_free(struct kref *kref)
{
	struct ajazz_device *d = container_of(kref, struct ajazz_device, kref);

	usb_put_dev(d->udev);
	kfree(d);
}

static int ajazz_data_interface_take(struct ajazz_device *d)
{
	struct usb_device *udev = d->udev;
	struct usb_interface *intf;
	int ret;

	if (!take_data_interface)
		return 0;

	intf = usb_ifnum_to_if(udev, AJAZZ_INTERFACE_DATA);
	if (!intf) {
		pr_err("ajazz_display: interface %u not found\n",
		       AJAZZ_INTERFACE_DATA);
		return -ENODEV;
	}

	device_release_driver(&intf->dev);

	ret = usb_driver_claim_interface(&ajazz_driver, intf, NULL);
	if (ret) {
		pr_err("ajazz_display: failed to claim interface %u: %d\n",
		       AJAZZ_INTERFACE_DATA, ret);
		return ret;
	}

	d->data = intf;
	return 0;
}

static void ajazz_data_interface_release(struct ajazz_device *d)
{
	struct usb_interface *intf = d->data;
	int ret;

	if (!intf)
		return;

	d->data = NULL;

	if (d->disconnected)
		return;

	usb_driver_release_interface(&ajazz_driver, intf);

	ret = device_attach(&intf->dev);
	if (ret <= 0)
		dev_info(&intf->dev,
			 "ajazz_display: interface %u went back unbound (%d)\n",
			 AJAZZ_INTERFACE_DATA, ret);
}

static int ajazz_open(struct inode *inode, struct file *filp)
{
	struct ajazz_device *d;
	int ret;

	mutex_lock(&ajazz_lock);
	d = ajazz_dev;
	if (!d) {
		mutex_unlock(&ajazz_lock);
		pr_info("ajazz_display: open with no panel present\n");
		return -ENODEV;
	}
	if (d->disconnected) {
		mutex_unlock(&ajazz_lock);
		return -ENODEV;
	}

	if (d->open_count) {
		mutex_unlock(&ajazz_lock);
		pr_info("ajazz_display: already open by another process\n");
		return -EBUSY;
	}
	kref_get(&d->kref);
	d->open_count++;
	mutex_unlock(&ajazz_lock);

	ret = ajazz_data_interface_take(d);
	if (ret) {
		mutex_lock(&ajazz_lock);
		d->open_count--;
		kref_put(&d->kref, ajazz_device_free);
		mutex_unlock(&ajazz_lock);
		return ret;
	}

	filp->private_data = d;
	pr_info("ajazz_display: opened, interface %u claimed, ready for frames\n",
		AJAZZ_INTERFACE_DATA);
	return 0;
}

static int ajazz_release(struct inode *inode, struct file *filp)
{
	struct ajazz_device *d = filp->private_data;

	if (!d)
		return 0;

	ajazz_data_interface_release(d);

	mutex_lock(&ajazz_lock);
	d->open_count--;
	kref_put(&d->kref, ajazz_device_free);
	mutex_unlock(&ajazz_lock);
	return 0;
}

static ssize_t ajazz_read(struct file *filp, char __user *ubuf,
			  size_t count, loff_t *ppos)
{
	struct ajazz_device *d = filp->private_data;
	struct ajazz_input_diag diag;

	if (!d)
		return -ENODEV;

	if (count < sizeof(struct ajazz_input_diag)) {
		pr_err("ajazz_display: read buffer too small (%zu < %zu)\n",
		       count, sizeof(struct ajazz_input_diag));
		return -EINVAL;
	}

	ajazz_input_diag_snapshot(&diag);

	if (copy_to_user(ubuf, &diag, sizeof(diag)))
		return -EFAULT;

	return sizeof(diag);
}

static int ajazz_handle_frame_raw(struct ajazz_device *d,
				  const char __user *payload_ubuf,
				  u16 payload_len)
{
	struct ajazz_image_payload *payload;
	int ret;

	if (payload_len != DISPLAY_FRAME_SIZE) {
		pr_err("ajazz_display: FrameRaw expected %u bytes, got %u\n",
		       (unsigned int)DISPLAY_FRAME_SIZE, (unsigned int)payload_len);
		return -EINVAL;
	}
	if (!d->data) {
		pr_err("ajazz_display: no image data pipe claimed\n");
		return -ENODEV;
	}

	payload = kmalloc(sizeof(*payload), GFP_KERNEL);
	if (!payload)
		return -ENOMEM;

	ajazz_frame_fill(payload, NULL);
	if (copy_from_user(payload->pixels, payload_ubuf, sizeof(payload->pixels))) {
		kfree(payload);
		return -EFAULT;
	}

	mutex_lock(&d->io_mutex);
	if (d->disconnected)
		ret = -ENODEV;
	else
		ret = ajazz_display_upload(d->udev, payload);
	mutex_unlock(&d->io_mutex);

	kfree(payload);
	return ret;
}

static int ajazz_handle_set_time(struct ajazz_device *d,
				 const char __user *payload_ubuf,
				 u16 payload_len)
{
	struct ajazz_time_payload tp;
	int ret;

	if (payload_len != sizeof(struct ajazz_time_payload)) {
		pr_err("ajazz_display: SetTime expected %zu bytes, got %u\n",
		       sizeof(struct ajazz_time_payload), (unsigned int)payload_len);
		return -EINVAL;
	}

	if (copy_from_user(&tp, payload_ubuf, sizeof(tp)))
		return -EFAULT;

	mutex_lock(&d->io_mutex);
	if (d->disconnected)
		ret = -ENODEV;
	else
		ret = ajazz_display_set_time(d->udev, &tp);
	mutex_unlock(&d->io_mutex);

	return ret;
}

static ssize_t ajazz_write(struct file *filp, const char __user *ubuf,
			   size_t count, loff_t *ppos)
{
	struct ajazz_device *d = filp->private_data;
	struct ajazz_user_packet pkt;
	const char __user *payload_ubuf;
	int ret;

	if (!d)
		return -ENODEV;

	if (count < sizeof(struct ajazz_user_packet)) {
		pr_err("ajazz_display: write too short for packet header (%zu < %zu)\n",
		       count, sizeof(struct ajazz_user_packet));
		return -EINVAL;
	}

	if (copy_from_user(&pkt, ubuf, sizeof(pkt)))
		return -EFAULT;

	if (pkt.magic != AJAZZ_USER_PACKET_MAGIC) {
		pr_err("ajazz_display: invalid packet magic 0x%08x\n", pkt.magic);
		return -EINVAL;
	}

	if (count != sizeof(pkt) + (size_t)pkt.payload_len) {
		pr_err("ajazz_display: packet length mismatch: expected %zu, got %zu\n",
		       sizeof(pkt) + (size_t)pkt.payload_len, count);
		return -EINVAL;
	}

	payload_ubuf = ubuf + sizeof(pkt);

	switch (pkt.cmd) {
	case AJAZZ_CMD_FRAME_RAW:
		ret = ajazz_handle_frame_raw(d, payload_ubuf, pkt.payload_len);
		break;

	case AJAZZ_CMD_SET_TIME:
		ret = ajazz_handle_set_time(d, payload_ubuf, pkt.payload_len);
		break;

	case AJAZZ_CMD_FRAME_ANIM:
		pr_warn("ajazz_display: FrameAnim is reserved and not supported yet\n");
		return -EOPNOTSUPP;

	default:
		pr_err("ajazz_display: unknown packet command 0x%04x\n", pkt.cmd);
		return -EOPNOTSUPP;
	}

	return ret ? ret : count;
}

static const struct file_operations ajazz_fops = {
	.owner = THIS_MODULE,
	.open = ajazz_open,
	.release = ajazz_release,
	.read = ajazz_read,
	.write = ajazz_write,
};

static struct miscdevice ajazz_misc = {
	.minor = MISC_DYNAMIC_MINOR,
	.name = "ajazz_display",
	.fops = &ajazz_fops,
	.mode = 0600,
};

static int ajazz_probe(struct usb_interface *interface,
		       const struct usb_device_id *id)
{
	struct usb_device *udev = interface_to_usbdev(interface);
	struct ajazz_device *d;
	int iface_num = interface->cur_altsetting->desc.bInterfaceNumber;

	if (iface_num != AJAZZ_INTERFACE_CONTROL)
		return -ENODEV;

	if (!udev->actconfig ||
	    udev->actconfig->desc.bNumInterfaces != AJAZZ_INTERFACES_WIRED)
		return -ENODEV;

	d = kzalloc(sizeof(*d), GFP_KERNEL);
	if (!d)
		return -ENOMEM;

	kref_init(&d->kref);
	mutex_init(&d->io_mutex);
	d->udev = usb_get_dev(udev);
	d->control = interface;
	usb_set_intfdata(interface, d);

	mutex_lock(&ajazz_lock);
	if (ajazz_dev) {

		mutex_unlock(&ajazz_lock);
		dev_err(&interface->dev,
			"ajazz_display: a panel is already registered, ignoring this one\n");
		usb_set_intfdata(interface, NULL);
		kref_put(&d->kref, ajazz_device_free);
		return -ENODEV;
	}
	ajazz_dev = d;
	mutex_unlock(&ajazz_lock);

	dev_info(&interface->dev,
		 "ajazz_display: control interface %d bound; write %u bytes to /dev/%s for a frame\n",
		 iface_num, (unsigned int)DISPLAY_FRAME_SIZE, ajazz_misc.name);
	return 0;
}

static void ajazz_disconnect(struct usb_interface *interface)
{
	struct ajazz_device *d;
	int iface_num = interface->cur_altsetting->desc.bInterfaceNumber;

	if (iface_num == AJAZZ_INTERFACE_DATA) {
		struct usb_interface *control;

		control = usb_ifnum_to_if(interface_to_usbdev(interface),
					  AJAZZ_INTERFACE_CONTROL);
		d = control ? usb_get_intfdata(control) : NULL;
		if (d && d->data == interface)
			d->data = NULL;
		return;
	}

	d = usb_get_intfdata(interface);
	if (!d)
		return;
	usb_set_intfdata(interface, NULL);

	mutex_lock(&ajazz_lock);
	d->disconnected = true;

	d->data = NULL;
	if (ajazz_dev == d)
		ajazz_dev = NULL;
	kref_put(&d->kref, ajazz_device_free);
	mutex_unlock(&ajazz_lock);

	dev_info(&interface->dev, "ajazz_display: control interface unbound\n");
}

static int __init ajazz_init(void)
{
	int ret;

	ret = misc_register(&ajazz_misc);
	if (ret) {
		pr_err("ajazz_display: cannot register /dev/%s: %d\n",
		       ajazz_misc.name, ret);
		return ret;
	}

	ret = usb_register_driver(&ajazz_driver, THIS_MODULE, "ajazz_display");
	if (ret) {
		pr_err("ajazz_display: cannot register USB driver: %d\n", ret);
		misc_deregister(&ajazz_misc);
		return ret;
	}

	ajazz_input_diag_init();

	pr_info("ajazz_display: /dev/%s ready\n", ajazz_misc.name);
	return 0;
}

static void __exit ajazz_exit(void)
{
	ajazz_input_diag_exit();

	usb_deregister(&ajazz_driver);
	misc_deregister(&ajazz_misc);
	pr_info("ajazz_display: unloaded\n");
}

module_init(ajazz_init);
module_exit(ajazz_exit);
