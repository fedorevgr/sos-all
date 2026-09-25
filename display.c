#include <linux/kernel.h>
#include <linux/slab.h>
#include <linux/delay.h>
#include "protocol.h"
#include "display.h"

static int send_feature_cmd(struct usb_device *udev, u8 opcode)
{
    struct ajazz_cmd_packet *cmd;
    struct ajazz_readback_packet *rsp;
    int ret;

    cmd = kzalloc(sizeof(*cmd), GFP_KERNEL);
    rsp = kzalloc(sizeof(*rsp), GFP_KERNEL);
    if (!cmd || !rsp) {
        ret = -ENOMEM;
        goto out;
    }

    cmd->magic = SONIX_CMD_MAGIC;
    cmd->opcode = opcode;

    ret = usb_control_msg(
        udev,
        usb_sndctrlpipe(udev, 0),
        HID_REQ_SET_REPORT,
        USB_REQ_TYPE_FEATURE_SET,
        USB_REQ_VALUE_FEATURE,
        AJAZZ_INTERFACE_SCREEN,
        cmd,
        sizeof(*cmd),
        USB_TIMEOUT_MS
    );
    if (ret < 0)
        goto out;

    msleep(SONIX_DELAY_STEP_MS);

    ret = usb_control_msg(
        udev,
        usb_rcvctrlpipe(udev, 0),
        HID_REQ_GET_REPORT,
        USB_REQ_TYPE_FEATURE_GET,
        USB_REQ_VALUE_FEATURE,
        AJAZZ_INTERFACE_SCREEN,
        rsp,
        sizeof(*rsp),
        USB_TIMEOUT_MS
    );

    msleep(SONIX_DELAY_STEP_MS);

out:
    kfree(cmd);
    kfree(rsp);
    return ret;
}

static void render_pink_frame(u8 *buffer)
{
    struct ajazz_frame_header *header = (struct ajazz_frame_header *)buffer;
    __le16 *pixels = (__le16 *)(buffer + DISPLAY_HEADER_SIZE);
    size_t i;

    memset(buffer, 0, DISPLAY_PAYLOAD_SIZE);

    header->magic[0] = 'S';
    header->magic[1] = 'N';
    header->magic[2] = 'X';
    header->magic[3] = 0x01;
    header->width = cpu_to_le16(DISPLAY_WIDTH);
    header->height = cpu_to_le16(DISPLAY_HEIGHT);
    header->format = 0x01;
    header->total_frames = 1;

    for (i = 0; i < DISPLAY_PIXEL_COUNT; i++)
        pixels[i] = cpu_to_le16(COLOR_PINK_RGB565);
}

static int stream_frame_data(struct usb_device *udev, const u8 *data, size_t total_len)
{
    int pipe = usb_sndintpipe(udev, AJAZZ_EP_OUT_ADDR);
    size_t offset = 0;
    int actual_len;
    int ret = 0;

    while (offset < total_len) {
        size_t chunk_size = min_t(size_t, (size_t)AJAZZ_PACKET_SIZE, total_len - offset);

        ret = usb_interrupt_msg(
            udev,
            pipe,
            (void *)(data + offset),
            chunk_size,
            &actual_len,
            USB_TIMEOUT_MS
        );
        if (ret < 0) {
            pr_err("ajazz_display: Stream transfer failed at offset %zu (err %d)\n", offset, ret);
            return ret;
        }

        offset += actual_len;
    }

    return 0;
}

int ajazz_display_fill_pink(struct usb_device *udev)
{
    u8 *payload;
    int ret;

    payload = kmalloc(DISPLAY_PAYLOAD_SIZE, GFP_KERNEL);
    if (!payload)
        return -ENOMEM;

    render_pink_frame(payload);

    ret = send_feature_cmd(udev, SONIX_OPCODE_SESSION_START);
    if (ret < 0)
        goto out;

    ret = send_feature_cmd(udev, SONIX_OPCODE_IMAGE_INIT);
    if (ret < 0)
        goto out;

    ret = stream_frame_data(udev, payload, DISPLAY_PAYLOAD_SIZE);
    if (ret < 0)
        goto out;

    ret = send_feature_cmd(udev, SONIX_OPCODE_IMAGE_COMMIT);
    if (ret < 0)
        goto out;

    msleep(SONIX_DELAY_COMMIT_MS);
    pr_info("ajazz_display: Pink frame committed successfully\n");

out:
    kfree(payload);
    return ret;
}
