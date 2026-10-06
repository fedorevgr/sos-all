/* SPDX-License-Identifier: GPL-2.0 */
/*
 * Ajazz AK832 Pro (Sonix SN32F299 family) TFT panel protocol.
 *
 * USB layout, read from this machine's hardware:
 *
 *   6-6:1.2   ep_03 OUT + ep_84 IN   usage page 0xFF68, 64 B IN / 4096 B OUT
 *                                    -> image data pipe
 *   6-6:1.3   ep_06 OUT, no IN ep    -> control pipe (feature reports on EP0)
 *
 * Interface 3 declares no IN endpoint, so usbhid refuses it
 * ("usbhid 6-6:1.3: couldn't find an input interrupt endpoint") and it is left
 * unbound, so there is no hidraw node for the control pipe. libusb can still
 * claim it after detaching whatever holds it -- cli/ajazz_upload.py does
 * exactly that -- but then every frame is driven from ring 3 with the kernel
 * out of the loop, and the per-chunk status report on interface 2 races
 * usbhid's input polling. This driver keeps both pipes under one privileged
 * owner instead, and exposes one character device to user space.
 *
 * Wire protocol cross-checked against four independent implementations:
 *   aar-rafi/aks075-linux               Ghidra decompile of the vendor's
 *                                       DeviceDriver.exe plus a USB capture
 *   gohv/EPOMAKER-Ajazz-AK820-Pro       working LCD upload, AK820 Pro
 *   CraigSDel/ajazz-ak820-config        WebHID, with a cross-check table
 *   d991d/ajazz-control                 AK980 V2, full PROTOCOL.md
 *
 * Command packets are 64-byte HID *feature* reports on interface 3, with HID
 * report ID 0, so byte 0 below is the first payload byte on the wire:
 *
 *   byte 0    0x04        command prefix
 *   byte 1    opcode
 *   byte 2    sub-command
 *   bytes 3-7 0x00
 *   bytes 8-9 little-endian count (chunk count for IMAGE_CFG)
 *   bytes 10-63 0x00
 */

#ifndef _AJAZZ_PROTOCOL_H
#define _AJAZZ_PROTOCOL_H

#include <linux/bits.h>
#include <linux/build_bug.h>
#include <linux/types.h>
#include <linux/usb.h>
#include <linux/hid.h>

/* The keyboard spoofs Apple's vendor ID; it is a Sonix OEM design. */
#define USB_VENDOR_ID_AJAZZ		0x05ac
#define USB_PRODUCT_ID_AJAZZ		0x024f

/* Interface 3: control pipe. Commands go here as feature reports on EP0. */
#define AJAZZ_INTERFACE_CONTROL		3
/* Interface 2: image data pipe. Usage page 0xFF68, 4096-byte output report. */
#define AJAZZ_INTERFACE_DATA		2

/*
 * The wired keyboard declares interfaces 0-3. The 2.4 GHz receiver shares the
 * VID/PID and declares five, none of them carrying the 4096-byte output report,
 * so its interface count is what tells the two apart without parsing the HID
 * report descriptor. cli/ajazz_upload.py picks the device the same way.
 */
#define AJAZZ_INTERFACES_WIRED		4

#define AJAZZ_EP_DATA_OUT		0x03	/* interrupt OUT, interface 2 */
#define AJAZZ_EP_DATA_IN		0x84	/* interrupt IN,  interface 2 (chunk ACK) */

#define AJAZZ_CMD_PACKET_SIZE		64
#define AJAZZ_DATA_CHUNK_SIZE		4096	/* one HID output report */
#define AJAZZ_ACK_SIZE			64

/* Panel geometry. If an upload lands but the picture is shifted or clipped,
 * this is the assumption to re-check against the real panel. */
#define DISPLAY_WIDTH			128
#define DISPLAY_HEIGHT			128
#define DISPLAY_PIXEL_COUNT		(DISPLAY_WIDTH * DISPLAY_HEIGHT)
#define DISPLAY_FRAME_SIZE		(DISPLAY_PIXEL_COUNT * sizeof(u16))

/* 256-byte image header (frame count + per-frame delays), then pixel data. */
#define DISPLAY_HEADER_SIZE		256
#define DISPLAY_IMAGE_SIZE		(DISPLAY_HEADER_SIZE + DISPLAY_FRAME_SIZE)

/* Rounded up to whole 4096-byte chunks; the tail is 0xFF padding. */
#define DISPLAY_CHUNK_COUNT \
	((DISPLAY_IMAGE_SIZE + AJAZZ_DATA_CHUNK_SIZE - 1) / AJAZZ_DATA_CHUNK_SIZE)
#define DISPLAY_PAYLOAD_SIZE		(DISPLAY_CHUNK_COUNT * AJAZZ_DATA_CHUNK_SIZE)

/*
 * A pixel as the panel wants it: RGB565 in a 16-bit word, little-endian on the
 * wire, so the low byte goes first.
 *
 * Since rendering moved to user space, the byte stream written to
 * /dev/ajazz_display is already in this form and the module no longer converts
 * anything. ajazz_pixel_from_rgb() stays as the reference conversion, and
 * cli/ajazz_solid.py carries a copy of it, so the two agree by construction.
 *
 * A plain typedef rather than a bitfield struct on purpose. Bitfield order
 * inside a storage unit is implementation-defined, and because reading a
 * bitfield is never a constant expression the layout cannot be asserted at
 * compile time either -- so a bitfield version would have been unverifiable
 * code for no gain over one shift expression.
 */
#define RED_BITS 5
#define GREEN_BITS 6
#define BLUE_BITS 5

#define RED_OFFSET (GREEN_BITS + BLUE_BITS)
#define GREEN_OFFSET (BLUE_BITS)
#define BLUE_OFFSET (0)

typedef u16 ajazz_pixel_t;

static_assert((RED_BITS + GREEN_BITS + BLUE_BITS) == 8 * sizeof(ajazz_pixel_t),
	      "5-6-5 must fill the pixel word exactly");

/* 8-bit-per-channel colour, the way a caller thinks about it. */
struct ajazz_rgb {
	u8 r;
	u8 g;
	u8 b;
};

/*
 * Quantise 8 bits per channel down to the panel's 5-6-5.
 *
 * Full red plus full blue, the brightest pink the panel can show, is 0xF81F.
 * The input is scaled across the channel, not masked into it: an earlier
 * version of this took the low 5 or 6 bits of the channel and shifted them
 * into place, which happens to be right for the extremes 0 and 255 -- all the
 * module parameters it was ever fed -- and silently renders rgb(128, 128, 128)
 * as black.
 */
static inline u8 ajazz_quantise(u8 value, u8 bits)
{
	u16 max = GENMASK(bits - 1, 0);

	return (u8)(((u16)value * max + 127) / 255);
}

static inline ajazz_pixel_t ajazz_pixel_from_rgb(struct ajazz_rgb c)
{
	return (ajazz_pixel_t)ajazz_quantise(c.r, RED_BITS) << RED_OFFSET |
	       (ajazz_pixel_t)ajazz_quantise(c.g, GREEN_BITS) << GREEN_OFFSET |
	       (ajazz_pixel_t)ajazz_quantise(c.b, BLUE_BITS) << BLUE_OFFSET;
}

/* HID class request plumbing for the control pipe. */
#define USB_HID_REPORT_TYPE_FEATURE	0x03

#define USB_REQ_TYPE_FEATURE_SET \
	(USB_DIR_OUT | USB_TYPE_CLASS | USB_RECIP_INTERFACE)
#define USB_REQ_TYPE_FEATURE_GET \
	(USB_DIR_IN  | USB_TYPE_CLASS | USB_RECIP_INTERFACE)
#define USB_REQ_VALUE_FEATURE \
	((USB_HID_REPORT_TYPE_FEATURE << 8) | 0x00)

#define AJAZZ_CMD_PREFIX		0x04

/* Image upload is START -> IMAGE_CFG -> data chunks -> SAVE.
 * There is deliberately no 0xF0 FINISH packet: the vendor driver never sends
 * one, and on this firmware family it restarts the GIF player and breaks
 * persistence. */
#define AJAZZ_OP_START			0x18
#define AJAZZ_OP_IMAGE_CFG		0x72
#define AJAZZ_IMAGE_CFG_SUB		0x03
#define AJAZZ_OP_SAVE			0x02

/* Time sync opcodes (Feature reports on Interface 3).
 * Sequence: START (0x18) -> TIME_CFG (0x28) -> TIME_DATA (0x00 report id) -> SAVE (0x02). */
#define AJAZZ_OP_TIME_CFG		0x28
#define AJAZZ_TIME_CFG_SUB		0x00
#define AJAZZ_TIME_DATA_DISCRIMINATOR	0x5A

#define AJAZZ_CMD_DELAY_MS		30
#define AJAZZ_ACK_TIMEOUT_MS		300	/* vendor driver uses 300 ms */
#define USB_TIMEOUT_MS			1000

struct ajazz_cmd_packet {
	u8 prefix;				/* wire byte 0: 0x04 */
	u8 opcode;				/* wire byte 1 */
	u8 subcommand;				/* wire byte 2 */
	u8 rsvd0[5];				/* wire bytes 3-7 */
	u8 count_lo;				/* wire byte 8 */
	u8 count_hi;				/* wire byte 9 */
	u8 rsvd1[AJAZZ_CMD_PACKET_SIZE - 10];
} __packed;

/*
 * 256-byte image header. Pixel data follows immediately, then 0xFF padding.
 * A static image is frame_count = 1 with delay[0] = 0; the rest of the header
 * stays 0xFF, not 0x00, because that is what the firmware's buffer looks like
 * before the driver fills it in.
 */
struct ajazz_image_header {
	u8 frame_count;				/* 1-255 */
	u8 frame_delay[255];			/* units of 2 ms, one per frame */
} __packed;

/*
 * VFS Multiplexing Protocol (/dev/ajazz_display).
 * Packets sent via write() begin with AJAZZ_USER_PACKET_MAGIC ("AJZP").
 */
#define AJAZZ_USER_PACKET_MAGIC		0x414A5A50

enum ajazz_cmd_type {
	AJAZZ_CMD_FRAME_RAW	= 0x01,
	AJAZZ_CMD_FRAME_ANIM	= 0x02,	/* Reserved for future animation support */
	AJAZZ_CMD_SET_TIME	= 0x03,
};

struct ajazz_user_packet {
	__u32 magic;
	__u16 cmd;
	__u16 payload_len;
} __packed;

struct ajazz_time_payload {
	__u16 year;
	__u8  month;
	__u8  day;
	__u8  hour;
	__u8  minute;
	__u8  second;
	__u8  day_of_week;
} __packed;

struct ajazz_telemetry {
	__u64 uptime_secs;
	__u32 procs_total;
	__u32 procs_running;
	__u32 procs_blocked;
	__u32 procs_zombie;
	__u64 cpu_user;
	__u64 cpu_system;
	__u64 cpu_idle;
	__u64 cpu_iowait;
	__u64 mem_total_kb;
	__u64 mem_free_kb;
	__u64 mem_available_kb;
	__u64 mem_buffers_kb;
	__u64 mem_cached_kb;
} __packed;

static_assert(sizeof(struct ajazz_user_packet) == 8,
	      "ajazz_user_packet must be 8 bytes");
static_assert(sizeof(struct ajazz_time_payload) == 8,
	      "ajazz_time_payload must be 8 bytes");
static_assert(sizeof(struct ajazz_telemetry) == 96,
	      "ajazz_telemetry must be 96 bytes");

#endif /* _AJAZZ_PROTOCOL_H */

