/* SPDX-License-Identifier: GPL-2.0 */
#ifndef _AJAZZ_DISPLAY_H
#define _AJAZZ_DISPLAY_H

#include <linux/usb.h>
#include "protocol.h"

/**
 * ajazz_display_draw_solid - fill the panel with one solid colour
 * @udev: USB device whose control interface (3) this driver owns, and whose
 *	  data interface (2) has been claimed on its behalf.
 * @pixel: colour in the panel's own 16-bit format; build it from an
 *	   &struct ajazz_rgb with ajazz_pixel_from_rgb().
 *
 * Runs the full vendor sequence: START -> IMAGE_CFG -> 9 data chunks, each
 * followed by its status read-back -> SAVE.
 *
 * Return: 0 on success, negative errno otherwise.
 */
int ajazz_display_draw_solid(struct usb_device *udev, ajazz_pixel_t pixel);

#endif /* _AJAZZ_DISPLAY_H */
