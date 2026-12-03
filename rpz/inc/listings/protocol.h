#ifndef _AJAZZ_PROTOCOL_H
#define _AJAZZ_PROTOCOL_H

#include <linux/build_bug.h>
#include <linux/types.h>
#include <linux/usb.h>
#include <linux/hid.h>

#define USB_VENDOR_ID_AJAZZ		0x05ac
#define USB_PRODUCT_ID_AJAZZ		0x024f

#define AJAZZ_INTERFACE_CONTROL		3

#define AJAZZ_INTERFACE_DATA		2

#define AJAZZ_INTERFACES_WIRED		4

#define AJAZZ_EP_DATA_OUT		0x03
#define AJAZZ_EP_DATA_IN		0x84

#define AJAZZ_CMD_PACKET_SIZE		64
#define AJAZZ_DATA_CHUNK_SIZE		4096
#define AJAZZ_ACK_SIZE			64

#define DISPLAY_WIDTH			160
#define DISPLAY_HEIGHT			96
#define DISPLAY_PIXEL_COUNT		(DISPLAY_WIDTH * DISPLAY_HEIGHT)
#define DISPLAY_FRAME_SIZE		(DISPLAY_PIXEL_COUNT * sizeof(u16))

#define DISPLAY_HEADER_SIZE		256
#define DISPLAY_IMAGE_SIZE		(DISPLAY_HEADER_SIZE + DISPLAY_FRAME_SIZE)

#define DISPLAY_CHUNK_COUNT \
	((DISPLAY_IMAGE_SIZE + AJAZZ_DATA_CHUNK_SIZE - 1) / AJAZZ_DATA_CHUNK_SIZE)
#define DISPLAY_PAYLOAD_SIZE		(DISPLAY_CHUNK_COUNT * AJAZZ_DATA_CHUNK_SIZE)
#define DISPLAY_PAD_SIZE		(DISPLAY_PAYLOAD_SIZE - DISPLAY_IMAGE_SIZE)

#define RED_BITS 5
#define GREEN_BITS 6
#define BLUE_BITS 5

typedef u16 ajazz_pixel_t;

static_assert((RED_BITS + GREEN_BITS + BLUE_BITS) == 8 * sizeof(ajazz_pixel_t),
	      "5-6-5 must fill the pixel word exactly");

#define USB_HID_REPORT_TYPE_FEATURE	0x03

#define USB_REQ_TYPE_FEATURE_SET \
	(USB_DIR_OUT | USB_TYPE_CLASS | USB_RECIP_INTERFACE)
#define USB_REQ_TYPE_FEATURE_GET \
	(USB_DIR_IN  | USB_TYPE_CLASS | USB_RECIP_INTERFACE)
#define USB_REQ_VALUE_FEATURE \
	((USB_HID_REPORT_TYPE_FEATURE << 8) | 0x00)

#define AJAZZ_CMD_PREFIX		0x04

#define AJAZZ_OP_START			0x18
#define AJAZZ_OP_IMAGE_CFG		0x72
#define AJAZZ_IMAGE_CFG_SUB		0x03
#define AJAZZ_OP_SAVE			0x02

#define AJAZZ_OP_TIME_CFG		0x28
#define AJAZZ_TIME_CFG_SUB		0x00
#define AJAZZ_TIME_DATA_DISCRIMINATOR	0x5A

struct ajazz_time_packet {
	u8 report_id;
	u8 slot_index;
	u8 discriminator;
	u8 year;
	u8 month;
	u8 day;
	u8 hour;
	u8 minute;
	u8 second;
	u8 day_of_week;
	u8 rsvd[AJAZZ_CMD_PACKET_SIZE - 10];
} __packed;

static_assert(sizeof(struct ajazz_time_packet) == AJAZZ_CMD_PACKET_SIZE,
	      "time packet must be one 64-byte HID feature report");

#define AJAZZ_CMD_DELAY_MS		30
#define AJAZZ_ACK_TIMEOUT_MS		300
#define USB_TIMEOUT_MS			1000

struct ajazz_cmd_packet {
	u8 prefix;
	u8 opcode;
	u8 subcommand;
	u8 rsvd0[5];
	u8 count_lo;
	u8 count_hi;
	u8 rsvd1[AJAZZ_CMD_PACKET_SIZE - 10];
} __packed;

struct ajazz_image_header {
	u8 frame_count;
	u8 frame_delay[255];
} __packed;

struct ajazz_image_payload {
	struct ajazz_image_header header;
	u8 pixels[DISPLAY_FRAME_SIZE];
	u8 pad[DISPLAY_PAD_SIZE];
} __packed;

static_assert(sizeof(struct ajazz_image_payload) == DISPLAY_PAYLOAD_SIZE,
	      "image payload must match DISPLAY_PAYLOAD_SIZE");

#define AJAZZ_USER_PACKET_MAGIC		0x414A5A50

enum ajazz_cmd_type {
	AJAZZ_CMD_FRAME_RAW	= 0x01,
	AJAZZ_CMD_FRAME_ANIM	= 0x02,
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
	__u32 procs_sleeping;
	__u32 procs_blocked;
	__u32 procs_zombie;
	__u32 threads_total;
	__u64 cpu_user;
	__u64 cpu_system;
	__u64 cpu_idle;
	__u64 cpu_iowait;
	__u64 mem_total_kb;
	__u64 mem_free_kb;
	__u64 mem_available_kb;
	__u64 mem_buffers_kb;
	__u64 mem_cached_kb;
	__u64 ctx_voluntary;
	__u64 ctx_involuntary;
	__u64 pgfault_minor;
	__u64 pgfault_major;
} __packed;

static_assert(sizeof(struct ajazz_user_packet) == 8,
	      "ajazz_user_packet must be 8 bytes");
static_assert(sizeof(struct ajazz_time_payload) == 8,
	      "ajazz_time_payload must be 8 bytes");
static_assert(sizeof(struct ajazz_telemetry) == 136,
	      "ajazz_telemetry must be 136 bytes");

#endif
