#!/usr/bin/env python3
import os
import pty
import struct
import time
import unittest

from base import BaseDeviceTest

MAX_WAITER_PIDS = 16
INPUT_DIAG_FMT = f"<4I{MAX_WAITER_PIDS}I8Q"


def unpack_input_diag(raw: bytes) -> dict:
    fields = struct.unpack(INPUT_DIAG_FMT, raw)
    return {
        "waiters_count": fields[0],
        "evdev_waiters": fields[1],
        "tty_waiters": fields[2],
        "probe_missed": fields[3],
        "waiter_pids": [pid for pid in fields[4 : 4 + MAX_WAITER_PIDS] if pid != 0],
        "wake_lat_last_us": fields[20],
        "wake_lat_avg_us": fields[21],
        "wake_lat_max_us": fields[22],
        "wake_samples": fields[23],
        "retry_lat_last_us": fields[24],
        "retry_lat_avg_us": fields[25],
        "retry_lat_max_us": fields[26],
        "retry_samples": fields[27],
    }


class TestInputDiag(BaseDeviceTest):
    def test_input_diag_tracks_pty_waiter_and_wakeup_latency(self):
        before = unpack_input_diag(self.read_input_diag())

        master_fd, slave_fd = pty.openpty()
        pid = os.fork()
        if pid == 0:
            os.close(master_fd)
            try:
                os.read(slave_fd, 1)
            finally:
                os.close(slave_fd)
                os._exit(0)

        os.close(slave_fd)
        try:
            time.sleep(0.1)
            during = unpack_input_diag(self.read_input_diag())
            self.assertGreaterEqual(during["waiters_count"], 1)
            self.assertGreaterEqual(during["tty_waiters"], 1)
            self.assertIn(pid, during["waiter_pids"])
            self.assertEqual(during["waiter_pids"], sorted(during["waiter_pids"]))

            os.write(master_fd, b"\n")
            os.waitpid(pid, 0)
            time.sleep(0.05)

            after = unpack_input_diag(self.read_input_diag())
            self.assertGreater(after["wake_samples"], before["wake_samples"])
            self.assertGreaterEqual(after["wake_lat_max_us"], after["wake_lat_avg_us"])
        finally:
            os.close(master_fd)


if __name__ == "__main__":
    unittest.main()
