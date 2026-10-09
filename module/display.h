/* SPDX-License-Identifier: GPL-2.0 */
#ifndef _AJAZZ_DISPLAY_H
#define _AJAZZ_DISPLAY_H

#include <linux/types.h>
#include <linux/usb.h>
#include "protocol.h"

/**
 * ajazz_frame_fill - initialize and wrap a static frame into wire payload
 * @payload: pointer to ajazz_image_payload structure
 * @rgb565: DISPLAY_FRAME_SIZE bytes of little-endian RGB565, or NULL
 *
 * Fills @payload with 0xFF, sets static 1-frame header, and copies @rgb565
 * into payload->pixels if @rgb565 is non-NULL.
 */
void ajazz_frame_fill(struct ajazz_image_payload *payload, const u8 *rgb565);

/**
 * ajazz_display_upload - run the vendor sequence for one prepared payload
 * @udev: USB device whose control interface (3) this driver owns, and whose
 *	  data interface (2) has been claimed on its behalf.
 * @payload: prepared wire image payload
 *
 * START -> IMAGE_CFG -> 8 data chunks, each followed by its status read-back
 * -> SAVE.
 *
 * Sleeps repeatedly: it must be called from process context and without
 * ajazz_lock held.
 *
 * Return: 0 on success, negative errno otherwise.
 */
int ajazz_display_upload(struct usb_device *udev, const struct ajazz_image_payload *payload);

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
