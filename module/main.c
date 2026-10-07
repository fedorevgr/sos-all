// SPDX-License-Identifier: GPL-2.0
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

MODULE_LICENSE("GPL");
MODULE_AUTHOR("IU7 Student");
MODULE_DESCRIPTION("Ajazz AK832 Pro USB Display Controller");
MODULE_VERSION("0.6");

/*
 * Mechanism, not policy.
 *
 * This module owns the two USB pipes and nothing else: it claims the control
 * interface, streams an already-rendered 160x96 RGB565 frame over the data
 * pipe, and reads back the per-chunk status report the firmware waits for.
 * It does not draw, it does not format text, it does not know what a font is,
 * and it does not read system metrics.
 *
 * The frame arrives from ring 3 through /dev/ajazz_display, and everything
 * about its content -- colours, layout, refresh interval, what numbers to show
 * -- is decided there. That keeps the unprivileged, frequently churning part
 * of the system (rendering) out of ring 0, where a bad pointer is a panic
 * rather than a SIGSEGV.
 *
 * Interface: /dev/ajazz_display
 *
 *   open()     fails with -ENODEV when no panel is present and -EBUSY when
 *              another process already holds it; on success it takes interface
 *              2 from usbhid and keeps it until release().
 *   write()    exactly DISPLAY_FRAME_SIZE (30720) bytes of little-endian
 *              RGB565, row-major, top-to-bottom -- one complete static frame,
 *              which is wrapped in the 256-byte header and 0xFF-padded to eight
 *              4096-byte chunks here, because the framing is protocol.
 *              DISPLAY_IMAGE_SIZE (30976) bytes are also accepted: a complete
 *              image including its own header, for animations. Anything else
 *              is -EINVAL.
 *              The call blocks for the duration of the upload (six command
 *              delays plus eight status reads, so roughly 1-4 s) and returns
 *              the byte count once the frame is committed, or a negative errno
 *              if it is not.
 *   release()  gives interface 2 back to usbhid.
 *   read()     is not implemented. Telemetry lives in /proc, which is the
 *              kernel's mechanism for publishing it; duplicating /proc/stat and
 *              /proc/meminfo behind a second ABI would be policy in ring 0.
 */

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

/*
 * One instance per panel. The USB device reference is held from probe() to
 * disconnect(), so the interface structures stay valid for as long as anything
 * can still be reached through it.
 *
 * Lifetime: the driver holds the initial kref, and every open() takes another,
 * so disconnect() can mark the panel dead and drop its reference without
 * waiting for an upload that is already in flight -- the fd keeps the struct,
 * and the udev, alive until the last process calls close().
 *
 * Locking: ajazz_lock guards ajazz_dev and open_count; io_mutex serialises
 * uploads on this panel. d->data is written on the open/release path and
 * cleared by disconnect(); that clear is deliberately unlocked and benign:
 * a writer that loses the race fails its USB transfer and returns -ENODEV,
 * and there is nothing left to hand back once the device is gone.
 */
struct ajazz_device {
	struct kref kref;
	struct mutex io_mutex;		/* one upload at a time */
	struct usb_device *udev;
	struct usb_interface *control;	/* interface 3, probe -> disconnect */
	struct usb_interface *data;	/* interface 2, open -> release */
	unsigned int open_count;	/* guarded by ajazz_lock */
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

/* Guards ajazz_dev. */
static DEFINE_MUTEX(ajazz_lock);

/* The panel, or NULL when none is plugged in. */
static struct ajazz_device *ajazz_dev;

static void ajazz_device_free(struct kref *kref)
{
	struct ajazz_device *d = container_of(kref, struct ajazz_device, kref);

	usb_put_dev(d->udev);
	kfree(d);
}

/*
 * Take interface 2 (the 4096-byte image data pipe) from usbhid.
 *
 * usbhid is the wrong owner: it polls the IN endpoint for input reports this
 * collection never sends, and the per-chunk status report the firmware insists
 * on would land in usbhid instead of here.
 *
 * The claim lasts as long as a process has the character device open, not just
 * one upload. A daemon pushes frames continuously, and detaching and reattaching
 * usbhid around every frame would strip and restore this interface's hidraw node
 * on the same schedule.
 */
static int ajazz_data_interface_take(struct ajazz_device *d)
{
	struct usb_interface *intf;
	int ret;

	if (d->data)
		return 0;

	if (!take_data_interface) {
		dev_err(&d->control->dev,
			"ajazz_display: take_data_interface=N, the image data pipe is not claimable\n");
		return -ENODEV;
	}

	intf = usb_ifnum_to_if(d->udev, AJAZZ_INTERFACE_DATA);
	if (!intf || intf == d->control) {
		dev_err(&d->control->dev, "ajazz_display: no interface %u\n",
			AJAZZ_INTERFACE_DATA);
		return -ENODEV;
	}

	if (intf->dev.driver) {
		/* Only usbhid; detaching anything else would be guesswork. */
		if (strcmp(intf->dev.driver->name, "usbhid")) {
			dev_err(&d->control->dev,
				"ajazz_display: interface %u is held by %s, leaving it alone\n",
				AJAZZ_INTERFACE_DATA, intf->dev.driver->name);
			return -EBUSY;
		}
		dev_info(&d->control->dev,
			 "ajazz_display: taking interface %u from usbhid\n",
			 AJAZZ_INTERFACE_DATA);
		device_release_driver(&intf->dev);
	}

	if (intf->dev.driver) {
		dev_err(&d->control->dev,
			"ajazz_display: interface %u still bound after release\n",
			AJAZZ_INTERFACE_DATA);
		return -EBUSY;
	}

	ret = usb_driver_claim_interface(&ajazz_driver, intf, NULL);
	if (ret) {
		dev_err(&d->control->dev,
			"ajazz_display: cannot claim interface %u: %d\n",
			AJAZZ_INTERFACE_DATA, ret);
		return ret;
	}

	d->data = intf;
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
static void ajazz_data_interface_release(struct ajazz_device *d)
{
	struct usb_interface *intf = d->data;
	int ret;

	if (!intf)
		return;

	d->data = NULL;

	/* The device is going away; the USB core unbinds it for us. */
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
	pr_info("ajazz_display: opened (count=%u), interface %u claimed, ready for I/O\n",
		d->open_count, AJAZZ_INTERFACE_DATA);
	return 0;
}

static int ajazz_release(struct inode *inode, struct file *filp)
{
	struct ajazz_device *d = filp->private_data;

	if (!d)
		return 0;

	mutex_lock(&ajazz_lock);
	d->open_count--;
	if (d->open_count == 0) {
		/* Hands interface 2 back when all open file descriptors are closed */
		ajazz_data_interface_release(d);
	}
	kref_put(&d->kref, ajazz_device_free);
	mutex_unlock(&ajazz_lock);
	return 0;
}

/*
 * Telemetry Read Handler (Ring 0 -> Ring 3).
 * Returns struct ajazz_telemetry (96 bytes).
 */
static ssize_t ajazz_read(struct file *filp, char __user *ubuf,
			  size_t count, loff_t *ppos)
{
	struct ajazz_device *d = filp->private_data;
	struct ajazz_telemetry telem;

	if (!d)
		return -ENODEV;

	if (count < sizeof(struct ajazz_telemetry)) {
		pr_err("ajazz_display: read buffer too small (%zu < %zu)\n",
		       count, sizeof(struct ajazz_telemetry));
		return -EINVAL;
	}

	/*
	 * STUB: Return hardcoded realistic metrics for development and testing.
	 *
	 * TODO: Implement real hardware/system metrics harvesting:
	 * 1. Uptime:
	 *    telem.uptime_secs = ktime_get_boottime_seconds();
	 * 2. Process metrics via RCU:
	 *    rcu_read_lock();
	 *    for_each_process(p) {
	 *        telem.procs_total++;
	 *        unsigned int state = READ_ONCE(p->__state);
	 *        if (state == TASK_RUNNING)
	 *            telem.procs_running++;
	 *        else if (state & TASK_UNINTERRUPTIBLE)
	 *            telem.procs_blocked++;
	 *        if (READ_ONCE(p->exit_state) == EXIT_ZOMBIE)
	 *            telem.procs_zombie++;
	 *    }
	 *    rcu_read_unlock();
	 * 3. CPU statistics:
	 *    for_each_possible_cpu(cpu) {
	 *        struct kernel_cpustat *kcs = &kcpustat_cpu(cpu);
	 *        telem.cpu_user += kcs->cpustat[CPUTIME_USER] + kcs->cpustat[CPUTIME_NICE];
	 *        telem.cpu_system += kcs->cpustat[CPUTIME_SYSTEM] + kcs->cpustat[CPUTIME_IRQ] + kcs->cpustat[CPUTIME_SOFTIRQ];
	 *        telem.cpu_idle += kcs->cpustat[CPUTIME_IDLE];
	 *        telem.cpu_iowait += kcs->cpustat[CPUTIME_IOWAIT];
	 *    }
	 * 4. Memory statistics:
	 *    struct sysinfo si;
	 *    si_meminfo(&si);
	 *    telem.mem_total_kb = ((u64)si.totalram * si.mem_unit) >> 10;
	 *    telem.mem_free_kb = ((u64)si.freeram * si.mem_unit) >> 10;
	 *    telem.mem_available_kb = ((u64)si_mem_available() * si.mem_unit) >> 10;
	 *    telem.mem_buffers_kb = ((u64)si.bufferram * si.mem_unit) >> 10;
	 *    telem.mem_cached_kb = ((u64)global_node_page_state(NR_FILE_PAGES) * PAGE_SIZE) >> 10;
	 *    if (telem.mem_cached_kb > telem.mem_buffers_kb)
	 *        telem.mem_cached_kb -= telem.mem_buffers_kb;
	 */
	memset(&telem, 0, sizeof(telem));
	telem.uptime_secs = 3600;
	telem.procs_total = 120;
	telem.procs_running = 2;
	telem.procs_blocked = 0;
	telem.procs_zombie = 0;
	telem.cpu_user = 150000;
	telem.cpu_system = 45000;
	telem.cpu_idle = 1800000;
	telem.cpu_iowait = 5000;
	telem.mem_total_kb = 16ULL * 1024 * 1024;     /* 16 GB */
	telem.mem_free_kb = 8ULL * 1024 * 1024;       /* 8 GB */
	telem.mem_available_kb = 10ULL * 1024 * 1024; /* 10 GB */
	telem.mem_buffers_kb = 512ULL * 1024;         /* 512 MB */
	telem.mem_cached_kb = 2ULL * 1024 * 1024;     /* 2 GB */

	if (copy_to_user(ubuf, &telem, sizeof(telem)))
		return -EFAULT;

	return sizeof(telem);
}

static ssize_t ajazz_write(struct file *filp, const char __user *ubuf,
			   size_t count, loff_t *ppos)
{
	struct ajazz_device *d = filp->private_data;
	u8 *payload = NULL;
	int ret = 0;

	if (!d)
		return -ENODEV;

	/* 1. Check for structured packet: AjazzUserPacket */
	if (count >= sizeof(struct ajazz_user_packet)) {
		struct ajazz_user_packet pkt;

		if (copy_from_user(&pkt, ubuf, sizeof(pkt)))
			return -EFAULT;

		if (pkt.magic == AJAZZ_USER_PACKET_MAGIC) {
			if (count != sizeof(pkt) + (size_t)pkt.payload_len) {
				pr_err("ajazz_display: packet length mismatch: expected %zu, got %zu\n",
				       sizeof(pkt) + (size_t)pkt.payload_len, count);
				return -EINVAL;
			}

			const char __user *payload_ubuf = ubuf + sizeof(pkt);

			switch (pkt.cmd) {
			case AJAZZ_CMD_FRAME_RAW: {
				u8 *frame;

				if (pkt.payload_len != DISPLAY_FRAME_SIZE) {
					pr_err("ajazz_display: FrameRaw expected %u bytes, got %u\n",
					       (unsigned int)DISPLAY_FRAME_SIZE, (unsigned int)pkt.payload_len);
					return -EINVAL;
				}
				if (!d->data) {
					pr_err("ajazz_display: no image data pipe claimed\n");
					return -ENODEV;
				}

				payload = kmalloc(DISPLAY_PAYLOAD_SIZE, GFP_KERNEL);
				if (!payload)
					return -ENOMEM;

				frame = memdup_user(payload_ubuf, pkt.payload_len);
				if (IS_ERR(frame)) {
					kfree(payload);
					return PTR_ERR(frame);
				}
				ajazz_frame_fill(payload, frame);
				kfree(frame);

				mutex_lock(&d->io_mutex);
				if (d->disconnected)
					ret = -ENODEV;
				else
					ret = ajazz_display_upload(d->udev, payload);
				mutex_unlock(&d->io_mutex);

				kfree(payload);
				return ret ? ret : count;
			}

			case AJAZZ_CMD_SET_TIME: {
				struct ajazz_time_payload tp;

				if (pkt.payload_len != sizeof(struct ajazz_time_payload)) {
					pr_err("ajazz_display: SetTime expected %zu bytes, got %u\n",
					       sizeof(struct ajazz_time_payload), (unsigned int)pkt.payload_len);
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

				return ret ? ret : count;
			}

			case AJAZZ_CMD_FRAME_ANIM:
				pr_warn("ajazz_display: FrameAnim is reserved and not supported yet\n");
				return -EOPNOTSUPP;

			default:
				pr_err("ajazz_display: unknown packet command 0x%04x\n", pkt.cmd);
				return -EOPNOTSUPP;
			}
		}
	}

	/* 2. Legacy raw write path (for backwards compatibility with cli scripts) */
	if (count != DISPLAY_FRAME_SIZE && count != DISPLAY_IMAGE_SIZE) {
		pr_err("ajazz_display: write of %zu bytes, expected %u (raw RGB565), %u (image with header), or AjazzUserPacket\n",
		       count, (unsigned int)DISPLAY_FRAME_SIZE,
		       (unsigned int)DISPLAY_IMAGE_SIZE);
		return -EINVAL;
	}

	if (!d->data) {
		pr_err("ajazz_display: no image data pipe claimed\n");
		return -ENODEV;
	}

	{
		u8 *image = memdup_user(ubuf, count);
		if (IS_ERR(image))
			return PTR_ERR(image);

		payload = kmalloc(DISPLAY_PAYLOAD_SIZE, GFP_KERNEL);
		if (!payload) {
			kfree(image);
			return -ENOMEM;
		}

		/* Wrapping and padding live here because they are wire framing. */
		if (count == DISPLAY_FRAME_SIZE)
			ajazz_frame_fill(payload, image);
		else
			ajazz_image_pad(payload, image);

		mutex_lock(&d->io_mutex);
		if (d->disconnected)
			ret = -ENODEV;
		else
			ret = ajazz_display_upload(d->udev, payload);
		mutex_unlock(&d->io_mutex);

		kfree(payload);
		kfree(image);

		if (ret)
			return ret;

		/* The whole frame went out and was committed. */
		return count;
	}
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

/*
 * Bind the control interface only. Interface 3 has no interrupt IN endpoint,
 * so usbhid refuses it and leaves it unbound; there is no hidraw node for it,
 * and binding it here is what keeps the control pipe under a single privileged
 * owner. Nothing is drawn here any more -- probe just registers the panel and
 * waits for a frame to arrive on /dev/ajazz_display.
 */
static int ajazz_probe(struct usb_interface *interface,
		       const struct usb_device_id *id)
{
	struct usb_device *udev = interface_to_usbdev(interface);
	struct ajazz_device *d;
	int iface_num = interface->cur_altsetting->desc.bInterfaceNumber;

	if (iface_num != AJAZZ_INTERFACE_CONTROL)
		return -ENODEV;

	/*
	 * The same VID/PID is used by both the wired keyboard and the 2.4 GHz
	 * receiver, and only the wired one has the 4096-byte data pipe, so the
	 * match is deliberately narrow. With one global /dev node this check
	 * matters more than it did when probe drew a frame by itself: a dongle
	 * that binds first would otherwise take the only slot and lock the real
	 * panel out.
	 */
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
		/* One panel is all the single /dev node can address. */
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

	/*
	 * Interface 2 is bound to this driver only while a process holds the
	 * character device open, so nothing else expects a probe()/disconnect()
	 * pair for it. Reach the panel state through the control interface:
	 * usb_driver_claim_interface() was called with a NULL private pointer,
	 * so there is nothing in this interface's own intfdata.
	 */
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
	/* The device is gone: the claim dies with it, nothing to hand back. */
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

	pr_info("ajazz_display: /dev/%s ready\n", ajazz_misc.name);
	return 0;
}

static void __exit ajazz_exit(void)
{
	/* Stop probing first, then remove the node. */
	usb_deregister(&ajazz_driver);
	misc_deregister(&ajazz_misc);
	pr_info("ajazz_display: unloaded\n");
}

module_init(ajazz_init);
module_exit(ajazz_exit);
