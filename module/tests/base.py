import os
import struct
import unittest

AJAZZ_USER_PACKET_MAGIC = 0x414A5A50
AJAZZ_CMD_FRAME_RAW = 0x01
AJAZZ_CMD_SET_TIME = 0x03
DISPLAY_WIDTH = 160
DISPLAY_HEIGHT = 96
DISPLAY_FRAME_SIZE = DISPLAY_WIDTH * DISPLAY_HEIGHT * 2  # 30720
INPUT_DIAG_SIZE = 112


class BaseDeviceTest(unittest.TestCase):
    device_path = os.environ.get("AJAZZ_DEVICE", "/dev/ajazz_display")
    interactive = os.environ.get("NON_INTERACTIVE", "0") != "1"

    def setUp(self):
        if not os.path.exists(self.device_path):
            self.skipTest(f"Device {self.device_path} not found")

    def write_packet(self, cmd: int, payload: bytes) -> int:
        header = struct.pack("<IHH", AJAZZ_USER_PACKET_MAGIC, cmd, len(payload))
        packet = header + payload
        with open(self.device_path, "wb") as f:
            written = f.write(packet)
            f.flush()
        self.assertEqual(written, len(packet), "Short write to device")
        return written

    def read_input_diag(self) -> bytes:
        with open(self.device_path, "rb") as f:
            data = f.read(INPUT_DIAG_SIZE)
        self.assertEqual(len(data), INPUT_DIAG_SIZE, "Short read from device")
        return data

    def confirm(self, prompt: str):
        if not self.interactive:
            return
        reply = input(f"\n{prompt} (y/n): ").strip().lower()
        self.assertIn(reply, ("y", "yes"), "User rejected test verification")
