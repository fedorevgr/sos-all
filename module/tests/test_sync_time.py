#!/usr/bin/env python3
import datetime
import struct
import unittest

from base import AJAZZ_CMD_SET_TIME, BaseDeviceTest


class TestSyncTime(BaseDeviceTest):
    def test_sync_time(self):
        now = datetime.datetime.now()
        dow = (now.weekday() + 1) % 7
        payload = struct.pack(
            "<HBBBBBB",
            now.year,
            now.month,
            now.day,
            now.hour,
            now.minute,
            now.second,
            dow,
        )

        self.write_packet(AJAZZ_CMD_SET_TIME, payload)
        self.confirm(
            "TC-01 [SyncTime]: Did the RTC clock on the keyboard display update?"
        )


if __name__ == "__main__":
    unittest.main()
