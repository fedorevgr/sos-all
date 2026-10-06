/* SPDX-License-Identifier: GPL-2.0 */
#ifndef _AJAZZ_DISPLAY_H
#define _AJAZZ_DISPLAY_H

#include <linux/usb.h>
#include "protocol.h"

/*
 * The transport half of the driver: it knows how to get bytes onto the panel
 * and nothing about what those bytes should look like. Frame content is
 * produced in user space and arrives through /dev/ajazz_display.
 */

/**
 * ajazz_frame_fill - wrap one static frame in the protocol payload
 * @payload: DISPLAY_PAYLOAD_SIZE bytes of scratch space
 * @rgb565: DISPLAY_FRAME_SIZE bytes of little-endian RGB565, row-major,
 *	    top-to-bottom, left-to-right
 *
 * Fills @payload with 0xFF, writes the 256-byte header (frame count 1, delay 0),
 * then copies the pixels in behind it. No interpretation of the pixels at all:
 * the framing is part of the wire protocol and belongs on this side of the
 * boundary.
 */
void ajazz_frame_fill(u8 *payload, const u8 *rgb565);

/**
 * ajazz_image_pad - pad a complete image up to whole chunks
 * @payload: DISPLAY_PAYLOAD_SIZE bytes of scratch space
 * @image: DISPLAY_IMAGE_SIZE bytes: the caller's own header plus pixels, for
 *	   animations where the frame table is the caller's policy
 */
void ajazz_image_pad(u8 *payload, const u8 *image);

/**
 * ajazz_display_upload - run the vendor sequence for one prepared payload
 * @udev: USB device whose control interface (3) this driver owns, and whose
 *	  data interface (2) has been claimed on its behalf.
 * @payload: DISPLAY_PAYLOAD_SIZE bytes, built by ajazz_frame_fill() or
 *	     ajazz_image_pad()
 *
 * START -> IMAGE_CFG -> 9 data chunks, each followed by its status read-back
 * -> SAVE.
 *
 * Sleeps repeatedly: it must be called from process context and without
 * ajazz_lock held.
 *
 * Return: 0 on success, negative errno otherwise.
 */
int ajazz_display_upload(struct usb_device *udev, const u8 *payload);

/**
 * ajazz_display_set_time - synchronize the RTC on the keyboard panel
 * @udev: USB device whose control interface (3) this driver owns.
 * @tp: pointer to time payload
 *
 * Sequence: START (0x18) -> TIME_CFG (0x28) -> TIME_DATA (0x00 report id) -> SAVE (0x02)
 *
 * Return: 0 on success, negative errno on failure.
 */
int ajazz_display_set_time(struct usb_device *udev, const struct ajazz_time_payload *tp);

#endif /* _AJAZZ_DISPLAY_H */

