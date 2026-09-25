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
static_assert(DISPLAY_IMAGE_SIZE == 33024, "256 + 128*128*2");
static_assert(DISPLAY_CHUNK_COUNT == 9, "33024 rounded up to 4096-byte chunks");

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

/*
 * Build the 33024-byte image payload: a 256-byte header describing one static
 * frame, 32768 bytes of RGB565 pixels, then 0xFF out to 9 whole 4096-byte
 * chunks.
 */
static void build_solid_frame(u8 *payload, ajazz_pixel_t pixel)
{
	struct ajazz_image_header *hdr = (struct ajazz_image_header *)payload;
	__le16 *pixels = (__le16 *)(payload + DISPLAY_HEADER_SIZE);
	unsigned int i;

	memset(payload, 0xFF, DISPLAY_PAYLOAD_SIZE);

	hdr->frame_count = 1;		/* static image, not an animation */
	hdr->frame_delay[0] = 0;	/* 0 = hold, no per-frame delay */

	for (i = 0; i < DISPLAY_PIXEL_COUNT; i++)
		pixels[i] = cpu_to_le16(pixel);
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

int ajazz_display_draw_solid(struct usb_device *udev, ajazz_pixel_t pixel)
{
	u8 *payload;
	unsigned int sent = 0;
	int ret;

	payload = kmalloc(DISPLAY_PAYLOAD_SIZE, GFP_KERNEL);
	if (!payload)
		return -ENOMEM;

	build_solid_frame(payload, pixel);

	ret = send_feature_cmd(udev, AJAZZ_OP_START, 0x00, 0);
	if (ret < 0)
		goto out;

	ret = send_feature_cmd(udev, AJAZZ_OP_IMAGE_CFG, AJAZZ_IMAGE_CFG_SUB,
			       DISPLAY_CHUNK_COUNT);
	if (ret < 0)
		goto out;

	while (sent < DISPLAY_PAYLOAD_SIZE) {
		ret = send_data_chunk(udev, payload + sent);
		if (ret < 0)
			goto out;
		read_chunk_ack(udev);
		sent += AJAZZ_DATA_CHUNK_SIZE;
	}

	pr_info("ajazz_display: %u bytes in %u chunks, pixel 0x%04x\n",
		sent, (unsigned int)DISPLAY_CHUNK_COUNT, (unsigned int)pixel);

	ret = send_feature_cmd(udev, AJAZZ_OP_SAVE, 0x00, 0);
	if (ret < 0)
		goto out;

	pr_info("ajazz_display: frame committed\n");

out:
	kfree(payload);
	return ret;
}
