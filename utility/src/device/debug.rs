//! Stand-ins for the kernel module, for development without the panel.

use super::{DeviceError, TelemetryClient, Writer};
use crate::protocol::Rgb565Frame;
use crate::protocol::abi::{AJAZZ_USER_PACKET_MAGIC, AjazzCmdType, DISPLAY_FRAME_SIZE};
use crate::telemetry::Telemetry;
use std::path::PathBuf;

/// Stand-in for `ajazz_read()`: procfs on Linux, synthetic numbers elsewhere.
#[derive(Debug, Default)]
pub struct ProcfsTelemetryClient;

impl TelemetryClient for ProcfsTelemetryClient {
    #[cfg(target_os = "linux")]
    fn read(&mut self) -> Result<Telemetry, DeviceError> {
        let uptime_secs = std::fs::read_to_string("/proc/uptime")?
            .split_whitespace()
            .next()
            .and_then(|s| s.parse::<f64>().ok())
            .map_or(0, |s| s as u64);
        let meminfo = std::fs::read_to_string("/proc/meminfo")?;
        let mut tel = Telemetry {
            uptime_secs,
            ..parse_meminfo(&meminfo)
        };
        super::keyboard_metrics::overlay_keyboard_metrics(&mut tel);
        Ok(tel)
    }

    #[cfg(not(target_os = "linux"))]
    fn read(&mut self) -> Result<Telemetry, DeviceError> {
        Ok(Telemetry {
            uptime_secs: 1337,
            procs_total: 120,
            procs_running: 2,
            procs_sleeping: 118,
            procs_blocked: 0,
            procs_zombie: 0,
            threads_total: 410,
            cpu_user: 2500,
            cpu_system: 800,
            cpu_idle: 6700,
            cpu_iowait: 50,
            mem_total_kb: 16 * 1024 * 1024,
            mem_free_kb: 4 * 1024 * 1024,
            mem_available_kb: 10 * 1024 * 1024,
            mem_buffers_kb: 512 * 1024,
            mem_cached_kb: 5 * 1024 * 1024,
            ctx_voluntary: 84_000,
            ctx_involuntary: 4_200,
            pgfault_minor: 210_000,
            pgfault_major: 12,
            swap_total_kb: 8 * 1024 * 1024,
            swap_free_kb: 6 * 1024 * 1024,
            kbd_waiters: 3,
            kbd_waiter_pid: 1420,
            kbd_evdev_readers: 2,
            usb_irq_total: 48_200,
            kbd_caps_lock: true,
            kbd_num_lock: false,
        })
    }
}

/// Reads the `kB` fields of `/proc/meminfo` that the panel shows.
#[cfg(target_os = "linux")]
pub(crate) fn parse_meminfo(text: &str) -> Telemetry {
    let mut tel = Telemetry::default();

    for line in text.lines() {
        let Some((key, rest)) = line.split_once(':') else {
            continue;
        };
        let kb = rest
            .split_whitespace()
            .next()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0);

        match key {
            "MemTotal" => tel.mem_total_kb = kb,
            "MemFree" => tel.mem_free_kb = kb,
            "MemAvailable" => tel.mem_available_kb = kb,
            "Buffers" => tel.mem_buffers_kb = kb,
            "Cached" => tel.mem_cached_kb = kb,
            "SwapTotal" => tel.swap_total_kb = kb,
            "SwapFree" => tel.swap_free_kb = kb,
            _ => {}
        }
    }

    tel
}

/// Fills the swap fields, which the kernel ABI does not carry: the kernel
/// exports no total swap (`si_swapinfo()` is not exported), so both device
/// backends take swap from procfs.
#[cfg(target_os = "linux")]
pub(crate) fn overlay_swap(tel: &mut Telemetry) {
    if let Ok(text) = std::fs::read_to_string("/proc/meminfo") {
        let mem = parse_meminfo(&text);
        tel.swap_total_kb = mem.swap_total_kb;
        tel.swap_free_kb = mem.swap_free_kb;
    }
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn overlay_swap(_tel: &mut Telemetry) {}

/// Stand-in for `ajazz_write()`: accepts packets and saves rendered frames to disk as an image.
#[derive(Debug, Default)]
pub struct HeadlessWriter {
    packets: u64,
    output_path: Option<PathBuf>,
}

impl HeadlessWriter {
    pub fn new(output_path: Option<PathBuf>) -> Self {
        Self {
            packets: 0,
            output_path,
        }
    }

    pub fn packets(&self) -> u64 {
        self.packets
    }
}

impl Writer for HeadlessWriter {
    fn write(&mut self, packet: &[u8]) -> Result<(), DeviceError> {
        self.packets += 1;
        log::debug!("headless write #{}: {} bytes", self.packets, packet.len());

        const HEADER_LEN: usize = 8;
        if packet.len() >= HEADER_LEN + DISPLAY_FRAME_SIZE {
            let magic = u32::from_le_bytes(packet[0..4].try_into().unwrap());
            let cmd = u16::from_le_bytes(packet[4..6].try_into().unwrap());
            if magic == AJAZZ_USER_PACKET_MAGIC
                && cmd == AjazzCmdType::FrameRaw as u16
                && let Some(frame) = Rgb565Frame::from_raw_bytes(
                    &packet[HEADER_LEN..HEADER_LEN + DISPLAY_FRAME_SIZE],
                )
                && let Some(ref path) = self.output_path
            {
                let img = frame.to_image();
                if let Err(e) = img.save(path) {
                    log::error!(
                        "Failed to save headless output image to {}: {e}",
                        path.display()
                    );
                } else {
                    log::info!(
                        "Headless mode: frame #{} saved to {}",
                        self.packets,
                        path.display()
                    );
                    println!("Frame exported to {}", path.display());
                }
            }
        }

        Ok(())
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn parse_meminfo_reads_kb_fields() {
        let text = "\
MemTotal:       32768 kB
MemFree:         1024 kB
MemAvailable:   20480 kB
Buffers:          512 kB
Cached:          4096 kB
SwapTotal:       8192 kB
SwapFree:        7168 kB
";
        let tel = parse_meminfo(text);

        assert_eq!(tel.mem_total_kb, 32768);
        assert_eq!(tel.mem_available_kb, 20480);
        assert_eq!(tel.mem_buffers_kb, 512);
        assert_eq!(tel.mem_cached_kb, 4096);
        assert_eq!(tel.swap_total_kb, 8192);
        assert_eq!(tel.swap_free_kb, 7168);
        assert_eq!(tel.mem_used_mb(), 12);
        assert_eq!(tel.swap_used_mb(), 1);
    }
}
