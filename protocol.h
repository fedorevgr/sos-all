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
 * unbound. That is why this driver exists: there is no hidraw node for the
 * control pipe and userspace cannot drive it.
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

#include <linux/types.h>
#include <linux/usb.h>
#include <linux/hid.h>
#include <asm/byteorder.h>

/* The keyboard spoofs Apple's vendor ID; it is a Sonix OEM design. */
#define USB_VENDOR_ID_AJAZZ		0x05ac
#define USB_PRODUCT_ID_AJAZZ		0x024f

/* Interface 3: control pipe. Commands go here as feature reports on EP0. */
#define AJAZZ_INTERFACE_CONTROL		3
/* Interface 2: image data pipe. Usage page 0xFF68, 4096-byte output report. */
#define AJAZZ_INTERFACE_DATA		2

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

/* Sanity: without one of these, the bit order below is undefined. */
#if !defined(__LITTLE_ENDIAN_BITFIELD) && !defined(__BIG_ENDIAN_BITFIELD)
#error "no bitfield ordering macro; <asm/byteorder.h> was not pulled in"
#endif

/*
 * Panel pixel format: RGB565, little-endian on the wire.
 *
 * Bitfield order inside a storage unit is implementation-defined. gcc on a
 * little-endian target gives the first-declared field the least significant
 * bits, so declaring b, g, r lands them on bits 0-4, 5-10 and 11-15, which is
 * exactly the wire layout. That is why the declaration order looks backwards.
 * A big-endian target allocates them the other way round, hence the guard.
 *
 * The layout cannot be checked with static_assert: reading a bitfield is never
 * a constant expression, so the guard above is the only thing keeping this
 * honest. sizeof() can be checked, and is, in display.c.
 *
 * With a u16 base type the union is two bytes with or without __packed; an
 * `unsigned int` base type would silently make it four.
 */
union ajazz_pixel {
	u16 raw;
	struct {
#ifdef __LITTLE_ENDIAN_BITFIELD
		u16 b:5, g:6, r:5;
#else
		u16 r:5, g:6, b:5;
#endif
	} __packed;
} __packed;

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

#endif /* _AJAZZ_PROTOCOL_H */
