#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0
"""Drive the Ajazz AK832 Pro TFT panel from userspace, to prove the protocol.

This is the safe way to test the wire protocol before trusting it inside the
kernel module: it talks to the same interfaces with the same byte sequences,
reports what the device answers, and puts the kernel drivers back afterwards.

It needs the raw USB device (both the control pipe on interface 3 and the data
pipe on interface 2), so run it under sudo:

    sudo ./tools/ajazz_upload.py --list
    sudo ./tools/ajazz_upload.py --color f81f
    sudo ./tools/ajazz_upload.py --raw frame.rgb565

Sequence (see README.md for the sources this came from):

    START 04 18 ...                             feature report, interface 3
    IMAGE_CFG 04 72 03 ... LL HH ...            feature report, interface 3
    9 x 4096-byte chunks                        interrupt OUT 0x03, interface 2
      ... each followed by a 64-byte ACK read   interrupt IN  0x84, interface 2
    SAVE 04 02 ...                              feature report, interface 3

No 0xF0 FINISH packet: the vendor driver never sends one and it breaks
persistence on this firmware family.

Only the 1.06" TFT models are supported, and only over the cable - the 2.4 GHz
receiver exposes 32/64-byte vendor interfaces with no 4096-byte output report,
so the image path does not exist over that link.
"""

import argparse
import ctypes
import ctypes.util
import glob
import os
import struct
import sys
import time

VID = 0x05AC
PID = 0x024F

IFACE_CONTROL = 3
IFACE_DATA = 2
EP_DATA_OUT = 0x03
EP_DATA_IN = 0x84

PACKET = 64
CHUNK = 4096
WIDTH = 128
HEIGHT = 128
HEADER = 256
IMAGE_SIZE = HEADER + WIDTH * HEIGHT * 2          # 33024
CHUNK_COUNT = (IMAGE_SIZE + CHUNK - 1) // CHUNK   # 9
PAYLOAD_SIZE = CHUNK_COUNT * CHUNK                # 36864

CMD_PREFIX = 0x04
OP_START = 0x18
OP_IMAGE_CFG = 0x72
IMAGE_CFG_SUB = 0x03
OP_SAVE = 0x02

CMD_DELAY = 0.03
ACK_TIMEOUT_MS = 300
CTRL_TIMEOUT_MS = 1000
DATA_TIMEOUT_MS = 1000

# HID class requests on the control pipe
HID_SET_REPORT = 0x09
HID_GET_REPORT = 0x01
BM_REQUEST_TYPE_SET = 0x21   # OUT | CLASS | INTERFACE
BM_REQUEST_TYPE_GET = 0xA1   # IN  | CLASS | INTERFACE
W_VALUE_FEATURE = 0x0300     # report type 3 (feature), report ID 0


class DeviceDescriptor(ctypes.Structure):
    _fields_ = [
        ("bLength", ctypes.c_uint8),
        ("bDescriptorType", ctypes.c_uint8),
        ("bcdUSB", ctypes.c_uint16),
        ("bDeviceClass", ctypes.c_uint8),
        ("bDeviceSubClass", ctypes.c_uint8),
        ("bDeviceProtocol", ctypes.c_uint8),
        ("bMaxPacketSize0", ctypes.c_uint8),
        ("idVendor", ctypes.c_uint16),
        ("idProduct", ctypes.c_uint16),
        ("bcdDevice", ctypes.c_uint16),
        ("iManufacturer", ctypes.c_uint8),
        ("iProduct", ctypes.c_uint8),
        ("iSerialNumber", ctypes.c_uint8),
        ("bNumConfigurations", ctypes.c_uint8),
    ]


def load_libusb():
    path = ctypes.util.find_library("usb-1.0") or "libusb-1.0.so.0"
    try:
        lib = ctypes.CDLL(path)
    except OSError as exc:
        sys.exit(f"cannot load libusb-1.0 ({path}): {exc}")

    lib.libusb_init.argtypes = [ctypes.POINTER(ctypes.c_void_p)]
    lib.libusb_init.restype = ctypes.c_int
    lib.libusb_exit.argtypes = [ctypes.c_void_p]
    lib.libusb_get_device_list.argtypes = [ctypes.c_void_p,
                                           ctypes.POINTER(ctypes.POINTER(ctypes.c_void_p))]
    lib.libusb_get_device_list.restype = ctypes.c_ssize_t
    lib.libusb_free_device_list.argtypes = [ctypes.POINTER(ctypes.c_void_p), ctypes.c_int]
    lib.libusb_get_device_descriptor.argtypes = [ctypes.c_void_p,
                                                 ctypes.POINTER(DeviceDescriptor)]
    lib.libusb_get_device_descriptor.restype = ctypes.c_int
    lib.libusb_get_bus_number.argtypes = [ctypes.c_void_p]
    lib.libusb_get_bus_number.restype = ctypes.c_uint8
    lib.libusb_get_device_address.argtypes = [ctypes.c_void_p]
    lib.libusb_get_device_address.restype = ctypes.c_uint8
    lib.libusb_open.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_void_p)]
    lib.libusb_open.restype = ctypes.c_int
    lib.libusb_close.argtypes = [ctypes.c_void_p]
    for name in ("libusb_kernel_driver_active", "libusb_detach_kernel_driver",
                 "libusb_attach_kernel_driver", "libusb_claim_interface",
                 "libusb_release_interface"):
        fn = getattr(lib, name)
        fn.argtypes = [ctypes.c_void_p, ctypes.c_int]
        fn.restype = ctypes.c_int
    lib.libusb_control_transfer.argtypes = [
        ctypes.c_void_p, ctypes.c_uint8, ctypes.c_uint8, ctypes.c_uint16,
        ctypes.c_uint16, ctypes.POINTER(ctypes.c_uint8), ctypes.c_uint16,
        ctypes.c_uint]
    lib.libusb_control_transfer.restype = ctypes.c_int
    lib.libusb_interrupt_transfer.argtypes = [
        ctypes.c_void_p, ctypes.c_uint8, ctypes.POINTER(ctypes.c_uint8),
        ctypes.c_int, ctypes.POINTER(ctypes.c_int), ctypes.c_uint]
    lib.libusb_interrupt_transfer.restype = ctypes.c_int
    lib.libusb_error_name.argtypes = [ctypes.c_int]
    lib.libusb_error_name.restype = ctypes.c_char_p
    return lib


class Usb:
    """Minimal libusb wrapper: open by bus/address, claim two interfaces."""

    def __init__(self, lib, bus, address):
        self.lib = lib
        self.ctx = ctypes.c_void_p()
        rc = lib.libusb_init(ctypes.byref(self.ctx))
        if rc < 0:
            self.die("libusb_init", rc)

        self.handle = self._open(bus, address)
        self.detached = []
        for iface in (IFACE_CONTROL, IFACE_DATA):
            if lib.libusb_kernel_driver_active(self.handle, iface) == 1:
                rc = lib.libusb_detach_kernel_driver(self.handle, iface)
                if rc < 0:
                    self.die(f"detach interface {iface}", rc)
                self.detached.append(iface)
            rc = lib.libusb_claim_interface(self.handle, iface)
            if rc < 0:
                self.die(f"claim interface {iface}", rc)

    def _open(self, bus, address):
        devs = ctypes.POINTER(ctypes.c_void_p)()
        count = self.lib.libusb_get_device_list(self.ctx, ctypes.byref(devs))
        if count < 0:
            self.die("libusb_get_device_list", count)
        found = None
        try:
            for i in range(count):
                dev = devs[i]
                if (self.lib.libusb_get_bus_number(dev) == bus
                        and self.lib.libusb_get_device_address(dev) == address):
                    found = dev
                    break
            if found is None:
                sys.exit(f"no USB device at bus {bus} address {address}")
            handle = ctypes.c_void_p()
            rc = self.lib.libusb_open(found, ctypes.byref(handle))
            if rc < 0:
                self.die("libusb_open", rc)
        finally:
            self.lib.libusb_free_device_list(devs, 1)
        return handle

    def name(self, rc):
        return self.lib.libusb_error_name(rc).decode()

    def die(self, what, rc):
        sys.exit(f"{what} failed: {self.name(rc)} ({rc})")

    def set_feature(self, buf):
        rc = self.lib.libusb_control_transfer(
            self.handle, BM_REQUEST_TYPE_SET, HID_SET_REPORT, W_VALUE_FEATURE,
            IFACE_CONTROL, buf, PACKET, CTRL_TIMEOUT_MS)
        if rc < 0:
            self.die("SET_REPORT", rc)

    def get_feature(self):
        """Handshake read. The device STALLs this for some commands and the
        payload is not interpreted, so failures are reported, not fatal."""
        buf = (ctypes.c_uint8 * PACKET)()
        rc = self.lib.libusb_control_transfer(
            self.handle, BM_REQUEST_TYPE_GET, HID_GET_REPORT, W_VALUE_FEATURE,
            IFACE_CONTROL, buf, PACKET, CTRL_TIMEOUT_MS)
        return bytes(buf) if rc >= 0 else None

    def write_chunk(self, data):
        buf = (ctypes.c_uint8 * len(data)).from_buffer_copy(data)
        got = ctypes.c_int()
        rc = self.lib.libusb_interrupt_transfer(
            self.handle, EP_DATA_OUT, buf, len(data), ctypes.byref(got),
            DATA_TIMEOUT_MS)
        if rc < 0:
            self.die("chunk write", rc)
        if got.value != len(data):
            sys.exit(f"short chunk write {got.value}/{len(data)}")
        return got.value

    def read_ack(self):
        """The firmware will not commit a chunk to flash until this read."""
        buf = (ctypes.c_uint8 * PACKET)()
        got = ctypes.c_int()
        rc = self.lib.libusb_interrupt_transfer(
            self.handle, EP_DATA_IN, buf, PACKET, ctypes.byref(got),
            ACK_TIMEOUT_MS)
        if rc < 0:
            return None
        return bytes(buf[:got.value])

    def close(self):
        for iface in (IFACE_CONTROL, IFACE_DATA):
            self.lib.libusb_release_interface(self.handle, iface)
        self.lib.libusb_close(self.handle)
        for iface in self.detached:
            rc = self.lib.libusb_attach_kernel_driver(self.handle, iface)
            if rc < 0:
                print(f"  warning: could not reattach interface {iface}: "
                      f"{self.name(rc)}", file=sys.stderr)
        self.lib.libusb_exit(self.ctx)


def candidates():
    """Find 05ac:024f devices in sysfs. Two exist on a typical desk: the wired
    keyboard (4 interfaces) and the 2.4 GHz receiver (5 interfaces, no data
    pipe of its own)."""
    out = []
    for path in sorted(glob.glob("/sys/bus/usb/devices/*")):
        def rd(name):
            try:
                with open(os.path.join(path, name)) as fh:
                    return fh.read().strip()
            except OSError:
                return None
        if rd("idVendor") != f"{VID:04x}" or rd("idProduct") != f"{PID:04x}":
            continue
        out.append({
            "bus": int(rd("busnum") or 0),
            "address": int(rd("devnum") or 0),
            "bcd": rd("bcdDevice"),
            "ifaces": int(rd("bNumInterfaces") or 0),
            "product": rd("product") or "?",
            "sysfs": os.path.basename(path),
        })
    return out


def pick(args):
    found = candidates()
    if not found:
        sys.exit(f"no {VID:04x}:{PID:04x} device found. Plug the keyboard in "
                 "with the USB cable.")
    if args.list:
        for d in found:
            print(f"bus {d['bus']:3d} addr {d['address']:3d}  bcdDevice "
                  f"{d['bcd']}  {d['ifaces']} interfaces  {d['product']}")
        sys.exit(0)
    if args.address:
        for d in found:
            if d["address"] == args.address:
                return d
        sys.exit(f"no {VID:04x}:{PID:04x} device at address {args.address}")
    for d in found:
        if d["ifaces"] == 4:
            return d
    sys.exit("found only the 2.4 GHz receiver, which has no 4096-byte data "
             "pipe. Connect the keyboard with the USB cable.")


def build_payload(rgb565):
    """256-byte header (one static frame) + pixels, 0xFF-padded to 9 chunks."""
    payload = bytearray(b"\xff" * PAYLOAD_SIZE)
    payload[0] = 1        # frame count
    payload[1] = 0        # frame 0 delay: hold, no animation
    payload[HEADER:HEADER + len(rgb565)] = rgb565
    return bytes(payload)


def color_frame(value):
    return struct.pack("<H", value) * (WIDTH * HEIGHT)


def raw_frame(path):
    with open(path, "rb") as fh:
        data = fh.read()
    want = WIDTH * HEIGHT * 2
    if len(data) != want:
        sys.exit(f"{path} is {len(data)} bytes, expected {want} "
                 "(raw RGB565, little-endian, row-major)")
    return data


def main():
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--list", action="store_true",
                    help="list matching devices and exit")
    ap.add_argument("--address", type=int,
                    help="USB device address to use (default: the 4-interface one)")
    group = ap.add_mutually_exclusive_group()
    group.add_argument("--color", default="f81f",
                       help="solid RGB565 colour, hex (default: f81f, pink)")
    group.add_argument("--raw", metavar="FILE",
                       help="raw 128x128 RGB565 frame, 32768 bytes")
    args = ap.parse_args()

    dev = pick(args)

    if args.raw:
        rgb565 = raw_frame(args.raw)
        what = args.raw
    else:
        rgb565 = color_frame(int(args.color, 16))
        what = f"solid 0x{int(args.color, 16):04x}"

    print(f"device: bus {dev['bus']} address {dev['address']} "
          f"({dev['product']}, bcdDevice {dev['bcd']})")
    print(f"image:  {WIDTH}x{HEIGHT} RGB565 ({what}) -> {IMAGE_SIZE} bytes "
          f"+ 0xFF padding = {CHUNK_COUNT} x {CHUNK}")

    lib = load_libusb()
    usb = Usb(lib, dev["bus"], dev["address"])
    if usb.detached:
        print(f"detached kernel driver from interface(s) "
              f"{', '.join(map(str, usb.detached))}")
    try:
        run(usb, build_payload(rgb565))
    finally:
        usb.close()
        print("kernel drivers restored")


def run(usb, payload):
    def cmd(opcode, sub=0x00, count=0, label=""):
        buf = (ctypes.c_uint8 * PACKET)()
        buf[0] = CMD_PREFIX
        buf[1] = opcode
        buf[2] = sub
        buf[8] = count & 0xFF
        buf[9] = (count >> 8) & 0xFF
        print(f"  {label:<12} 04 {opcode:02x} {sub:02x} "
              f"... count={count} ...", end=" ", flush=True)
        usb.set_feature(buf)
        ack = usb.get_feature()
        print("ok" if ack is not None else "ok (handshake stalled)")
        time.sleep(CMD_DELAY)

    print("START -> IMAGE_CFG -> chunks -> SAVE")
    cmd(OP_START, label="START")
    cmd(OP_IMAGE_CFG, IMAGE_CFG_SUB, CHUNK_COUNT, label="IMAGE_CFG")

    acks = 0
    for i in range(CHUNK_COUNT):
        chunk = payload[i * CHUNK:(i + 1) * CHUNK]
        usb.write_chunk(chunk)
        ack = usb.read_ack()
        if ack:
            acks += 1
        print(f"  chunk {i + 1}/{CHUNK_COUNT} {len(chunk)} bytes"
              f"{'  ack ' + ack[:8].hex(' ') if ack else '  (no ack)'}")
        time.sleep(0.05)

    cmd(OP_SAVE, label="SAVE")
    time.sleep(0.2)
    print(f"done: {CHUNK_COUNT} chunks sent, {acks} acknowledged")
    if acks == 0:
        print("warning: no chunk acknowledgements. If the panel stayed dark, "
              "the device address or the interface map is wrong.")


if __name__ == "__main__":
    main()
