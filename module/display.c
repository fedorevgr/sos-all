// SPDX-License-Identifier: GPL-2.0
#include <linux/kernel.h>
#include <linux/slab.h>
#include <linux/delay.h>
#include <linux/string.h>
#include <linux/build_bug.h>
#include "protocol.h"
#include "display.h"

static_assert(sizeof(struct ajazz_cmd_packet) == AJAZZ_CMD_PACKET_SIZE,
	      "command packet must be one 64-byte HID report");
static_assert(sizeof(struct ajazz_image_header) == DISPLAY_HEADER_SIZE,
	      "image header must be 256 bytes");
static_assert(DISPLAY_IMAGE_SIZE == 30976, "256 + 160*96*2");
static_assert(DISPLAY_CHUNK_COUNT == 8, "30976 rounded up to 4096-byte chunks");

/*
 * Send one 64-byte command as a HID feature report on the control interface,
 * then drain the GET_REPORT handshake.
 *
 * The device answers most commands by returning the command with byte 3 set,
 * but it STALLs the read on others, so a failed handshake is not fatal and its
 * payload is not interpreted.
 */
static int send_feature_cmd(struct usb_device *udev, u8 opcode, u8 sub, u16 count)
{
	struct ajazz_cmd_packet *cmd;
	u8 *rsp;
	int ret;

	/*
	 * Heap, not stack. The transfer buffer is handed to the HCD for DMA
	 * mapping, and usb_hcd_map_urb_for_dma() refuses a buffer that lives on
	 * the kernel stack:
	 *
	 *	if (object_is_on_stack(urb->transfer_buffer)) {
	 *		WARN_ONCE(1, "transfer buffer is on stack\n");
	 *		ret = -EAGAIN;
	 *	}
	 *
	 * so a stack struct comes back as -EAGAIN (-11) on the first transfer
	 * and nothing is ever sent. kmalloc memory is DMA-safe.
	 */
	cmd = kmalloc(sizeof(*cmd), GFP_KERNEL);
	rsp = kmalloc(AJAZZ_ACK_SIZE, GFP_KERNEL);
	if (!cmd || !rsp) {
		ret = -ENOMEM;
		goto out;
	}

	memset(cmd, 0, sizeof(*cmd));
	cmd->prefix = AJAZZ_CMD_PREFIX;
	cmd->opcode = opcode;
	cmd->subcommand = sub;
	cmd->count_lo = count & 0xff;
	cmd->count_hi = (count >> 8) & 0xff;

	ret = usb_control_msg(udev,
			      usb_sndctrlpipe(udev, 0),
			      HID_REQ_SET_REPORT,
			      USB_REQ_TYPE_FEATURE_SET,
			      USB_REQ_VALUE_FEATURE,
			      AJAZZ_INTERFACE_CONTROL,
			      cmd,
			      sizeof(*cmd),
			      USB_TIMEOUT_MS);
	if (ret < 0) {
		pr_err("ajazz_display: SET_REPORT opcode 0x%02x failed: %d\n",
		       opcode, ret);
		goto out;
	}

	msleep(AJAZZ_CMD_DELAY_MS);

	ret = usb_control_msg(udev,
			      usb_rcvctrlpipe(udev, 0),
			      HID_REQ_GET_REPORT,
			      USB_REQ_TYPE_FEATURE_GET,
			      USB_REQ_VALUE_FEATURE,
			      AJAZZ_INTERFACE_CONTROL,
			      rsp,
			      AJAZZ_ACK_SIZE,
			      AJAZZ_ACK_TIMEOUT_MS);
	if (ret < 0)
		pr_debug("ajazz_display: handshake after 0x%02x: %d\n",
			 opcode, ret);

	msleep(AJAZZ_CMD_DELAY_MS);
	ret = 0;

out:
	kfree(cmd);
	kfree(rsp);
	return ret;
}

static_assert(sizeof(ajazz_pixel_t) == 2, "RGB565 pixel must be 16 bits");
static_assert(DISPLAY_FRAME_SIZE == DISPLAY_PIXEL_COUNT * sizeof(ajazz_pixel_t),
	      "the frame buffer is one pixel per 16-bit word");

/*
 * Wrap one caller-supplied 30720-byte RGB565 frame into the payload the panel
 * expects: 0xFF everywhere, then the 256-byte header describing a single static
 * frame, then the pixels. @payload is DISPLAY_PAYLOAD_SIZE bytes and @rgb565
 * DISPLAY_FRAME_SIZE.
 */
void ajazz_frame_fill(u8 *payload, const u8 *rgb565)
{
	struct ajazz_image_header *hdr = (struct ajazz_image_header *)payload;

	memset(payload, 0xFF, DISPLAY_PAYLOAD_SIZE);

	hdr->frame_count = 1;		/* static image, not an animation */
	hdr->frame_delay[0] = 0;	/* 0 = hold, no per-frame delay */

	memcpy(payload + DISPLAY_HEADER_SIZE, rgb565, DISPLAY_FRAME_SIZE);
}

/* One 4096-byte HID output report on the data pipe (interrupt OUT, EP 0x03). */
static int send_data_chunk(struct usb_device *udev, const u8 *chunk)
{
	int pipe = usb_sndintpipe(udev, AJAZZ_EP_DATA_OUT);
	int actual_len = 0;
	int ret;

	ret = usb_interrupt_msg(udev, pipe, (void *)chunk,
				AJAZZ_DATA_CHUNK_SIZE, &actual_len,
				USB_TIMEOUT_MS);
	if (ret < 0) {
		pr_err("ajazz_display: chunk write failed: %d\n", ret);
		return ret;
	}

	/*
	 * A short write would desynchronise every later chunk; the firmware
	 * counts chunks from IMAGE_CFG and does not re-sync.
	 */
	if (actual_len != AJAZZ_DATA_CHUNK_SIZE) {
		pr_err("ajazz_display: short chunk write %d/%d\n",
		       actual_len, AJAZZ_DATA_CHUNK_SIZE);
		return -EIO;
	}

	return 0;
}

/*
 * The firmware does not commit a chunk to flash until the host reads the
 * 64-byte status report it produces. The vendor driver reads after every chunk
 * with a 300 ms timeout; a timeout here is not treated as fatal.
 */
static void read_chunk_ack(struct usb_device *udev)
{
	u8 *ack;
	int actual_len = 0;
	int ret;

	ack = kmalloc(AJAZZ_ACK_SIZE, GFP_KERNEL);
	if (!ack)
		return;

	ret = usb_interrupt_msg(udev, usb_rcvintpipe(udev, AJAZZ_EP_DATA_IN),
				ack, AJAZZ_ACK_SIZE, &actual_len,
				AJAZZ_ACK_TIMEOUT_MS);
	if (ret < 0)
		pr_debug("ajazz_display: chunk ack: %d\n", ret);

	kfree(ack);
}

int ajazz_display_upload(struct usb_device *udev, const u8 *payload)
{
	unsigned int sent = 0;
	int ret;

	ret = send_feature_cmd(udev, AJAZZ_OP_START, 0x00, 0);
	if (ret < 0)
		return ret;

	ret = send_feature_cmd(udev, AJAZZ_OP_IMAGE_CFG, AJAZZ_IMAGE_CFG_SUB,
			       DISPLAY_CHUNK_COUNT);
	if (ret < 0)
		return ret;

	while (sent < DISPLAY_PAYLOAD_SIZE) {
		ret = send_data_chunk(udev, payload + sent);
		if (ret < 0)
			return ret;
		read_chunk_ack(udev);
		sent += AJAZZ_DATA_CHUNK_SIZE;
	}

	pr_debug("ajazz_display: %u bytes in %u chunks sent\n",
		 sent, (unsigned int)DISPLAY_CHUNK_COUNT);

	ret = send_feature_cmd(udev, AJAZZ_OP_SAVE, 0x00, 0);
	if (ret < 0)
		return ret;

	pr_debug("ajazz_display: frame committed\n");
	return 0;
}

int ajazz_display_set_time(struct usb_device *udev, const struct ajazz_time_payload *tp)
{
	struct ajazz_time_packet *time_pkt;
	u8 *rsp;
	int ret;

	ret = send_feature_cmd(udev, AJAZZ_OP_START, 0x00, 0);
	if (ret < 0) {
		pr_err("ajazz_display: time sync START failed: %d\n", ret);
		return ret;
	}

	ret = send_feature_cmd(udev, AJAZZ_OP_TIME_CFG, AJAZZ_TIME_CFG_SUB, 1);
	if (ret < 0) {
		pr_err("ajazz_display: time sync TIME_CFG failed: %d\n", ret);
		return ret;
	}

	time_pkt = kzalloc(sizeof(*time_pkt), GFP_KERNEL);
	rsp = kmalloc(AJAZZ_ACK_SIZE, GFP_KERNEL);
	if (!time_pkt || !rsp) {
		kfree(time_pkt);
		kfree(rsp);
		return -ENOMEM;
	}

	time_pkt->report_id = 0x00;
	time_pkt->slot_index = 0x01;
	time_pkt->discriminator = AJAZZ_TIME_DATA_DISCRIMINATOR;
	time_pkt->year = (tp->year >= 2000) ? (u8)(tp->year - 2000) : 0;
	time_pkt->month = tp->month;
	time_pkt->day = tp->day;
	time_pkt->hour = tp->hour;
	time_pkt->minute = tp->minute;
	time_pkt->second = tp->second;
	time_pkt->day_of_week = tp->day_of_week;

	ret = usb_control_msg(udev,
			      usb_sndctrlpipe(udev, 0),
			      HID_REQ_SET_REPORT,
			      USB_REQ_TYPE_FEATURE_SET,
			      USB_REQ_VALUE_FEATURE,
			      AJAZZ_INTERFACE_CONTROL,
			      time_pkt,
			      sizeof(*time_pkt),
			      USB_TIMEOUT_MS);
	if (ret < 0) {
		pr_err("ajazz_display: time sync TIME_DATA failed: %d\n", ret);
		kfree(time_pkt);
		kfree(rsp);
		return ret;
	}

	msleep(AJAZZ_CMD_DELAY_MS);

	/* Drain handshake */
	ret = usb_control_msg(udev,
			      usb_rcvctrlpipe(udev, 0),
			      HID_REQ_GET_REPORT,
			      USB_REQ_TYPE_FEATURE_GET,
			      USB_REQ_VALUE_FEATURE,
			      AJAZZ_INTERFACE_CONTROL,
			      rsp,
			      AJAZZ_ACK_SIZE,
			      AJAZZ_ACK_TIMEOUT_MS);
	if (ret < 0)
		pr_debug("ajazz_display: handshake after TIME_DATA: %d\n", ret);

	msleep(AJAZZ_CMD_DELAY_MS);

	kfree(time_pkt);
	kfree(rsp);

	ret = send_feature_cmd(udev, AJAZZ_OP_SAVE, 0x00, 0);
	if (ret < 0) {
		pr_err("ajazz_display: time sync SAVE failed: %d\n", ret);
		return ret;
	}

	return 0;
}
