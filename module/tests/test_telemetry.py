#!/usr/bin/env python3
import struct
import unittest

from base import BaseDeviceTest

TELEMETRY_FMT = "<Q6I13Q"


def read_proc_uptime() -> int:
    with open("/proc/uptime", "r", encoding="utf-8") as f:
        return int(float(f.read().split()[0]))


def read_proc_mem_total_kb() -> int:
    with open("/proc/meminfo", "r", encoding="utf-8") as f:
        for line in f:
            if line.startswith("MemTotal:"):
                return int(line.split()[1])
    raise RuntimeError("MemTotal not found in /proc/meminfo")


class TestTelemetry(BaseDeviceTest):
    def test_telemetry(self):
        raw = self.read_telemetry()
        (
            uptime_secs,
            procs_total,
            procs_running,
            procs_sleeping,
            _procs_blocked,
            _procs_zombie,
            threads_total,
            cpu_user,
            cpu_system,
            cpu_idle,
            _cpu_iowait,
            mem_total_kb,
            mem_free_kb,
            mem_available_kb,
            _mem_buffers_kb,
            _mem_cached_kb,
            ctx_voluntary,
            _ctx_involuntary,
            pgfault_minor,
            _pgfault_major,
        ) = struct.unpack(TELEMETRY_FMT, raw)

        proc_uptime = read_proc_uptime()
        self.assertGreater(uptime_secs, 0)
        self.assertLessEqual(abs(uptime_secs - proc_uptime), 5)

        self.assertGreater(procs_total, 0)
        self.assertGreaterEqual(procs_running, 1)
        self.assertGreater(procs_sleeping, 0)
        self.assertGreaterEqual(threads_total, procs_total)

        self.assertGreater(cpu_user + cpu_system + cpu_idle, 0)
        self.assertGreater(ctx_voluntary, 0)
        self.assertGreater(pgfault_minor, 0)

        proc_mem_total = read_proc_mem_total_kb()
        self.assertEqual(mem_total_kb, proc_mem_total)
        self.assertLessEqual(mem_free_kb, mem_total_kb)
        self.assertLessEqual(mem_available_kb, mem_total_kb)


if __name__ == "__main__":
    unittest.main()
