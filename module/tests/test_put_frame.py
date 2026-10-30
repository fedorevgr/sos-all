#!/usr/bin/env python3
import os
import unittest

from base import AJAZZ_CMD_FRAME_RAW, DISPLAY_FRAME_SIZE, BaseDeviceTest


class TestPutFrame(BaseDeviceTest):
    def test_put_frame(self):
        geometry = os.environ.get("AJAZZ_GEOMETRY", "160x96")
        asset_name = f"pattern_{geometry}.rgb565"
        asset_path = os.path.join(os.path.dirname(__file__), "assets", asset_name)
        if not os.path.exists(asset_path):
            self.skipTest(f"Asset {asset_path} not found")

        with open(asset_path, "rb") as f:
            frame_data = f.read()

        self.assertEqual(len(frame_data), DISPLAY_FRAME_SIZE, "Invalid test asset size")
        self.write_packet(AJAZZ_CMD_FRAME_RAW, frame_data)
        self.confirm(
            f"TC-02 [PutFrame ({geometry})]: Did the test pattern display correctly on the TFT screen?"
        )


if __name__ == "__main__":
    unittest.main()
