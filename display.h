/* SPDX-License-Identifier: GPL-2.0 */
#ifndef _AJAZZ_DISPLAY_H
#define _AJAZZ_DISPLAY_H

#include <linux/usb.h>

/**
 * ajazz_display_fill_pink - upload a solid pink frame to the keyboard panel
 * @udev: USB device whose control interface (3) this driver owns, and whose
 *	  data interface (2) has been claimed on its behalf.
 *
 * Runs the full vendor sequence: START -> IMAGE_CFG -> 9 data chunks, each
 * followed by its status read-back -> SAVE.
 *
 * Return: 0 on success, negative errno otherwise.
 */
int ajazz_display_fill_pink(struct usb_device *udev);

#endif /* _AJAZZ_DISPLAY_H */
