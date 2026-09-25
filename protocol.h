#pragma once

#include <linux/types.h>
#include <linux/usb.h>
#include <linux/hid.h>

#define USB_VENDOR_ID_AJAZZ             0x05ac
#define USB_PRODUCT_ID_AJAZZ            0x024f
#define AJAZZ_INTERFACE_SCREEN          3
#define AJAZZ_EP_OUT_ADDR               0x06
#define AJAZZ_PACKET_SIZE               64

#define DISPLAY_WIDTH                   128
#define DISPLAY_HEIGHT                  128
#define DISPLAY_PIXEL_COUNT             (DISPLAY_WIDTH * DISPLAY_HEIGHT)
#define DISPLAY_FRAME_SIZE              (DISPLAY_PIXEL_COUNT * sizeof(u16))
#define DISPLAY_HEADER_SIZE             256
#define DISPLAY_PAYLOAD_SIZE            (DISPLAY_HEADER_SIZE + DISPLAY_FRAME_SIZE)

#define COLOR_PINK_RGB565               0xF81F

#define USB_HID_REPORT_TYPE_FEATURE     0x03

#define USB_REQ_TYPE_FEATURE_SET        (USB_DIR_OUT | USB_TYPE_CLASS | USB_RECIP_INTERFACE)
#define USB_REQ_TYPE_FEATURE_GET        (USB_DIR_IN  | USB_TYPE_CLASS | USB_RECIP_INTERFACE)
#define USB_REQ_VALUE_FEATURE           ((USB_HID_REPORT_TYPE_FEATURE << 8) | 0x00)

#define SONIX_CMD_MAGIC                 0x04
#define SONIX_OPCODE_SESSION_START      0x18
#define SONIX_OPCODE_IMAGE_INIT         0x24
#define SONIX_OPCODE_IMAGE_COMMIT       0x02

#define SONIX_DELAY_STEP_MS             30
#define SONIX_DELAY_COMMIT_MS           100
#define USB_TIMEOUT_MS                  1000

struct ajazz_cmd_packet {
    u8 magic;
    u8 opcode;
    u8 payload[AJAZZ_PACKET_SIZE - 2];
} __packed;

struct ajazz_readback_packet {
    u8 data[AJAZZ_PACKET_SIZE];
} __packed;

struct ajazz_frame_header {
    u8 magic[4];
    __le16 width;
    __le16 height;
    u8 format;
    u8 frame_index;
    u8 total_frames;
    u8 reserved[DISPLAY_HEADER_SIZE - 11];
} __packed;
