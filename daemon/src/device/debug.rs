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
        Ok(Telemetry {
            uptime_secs,
            ..Telemetry::default()
        })
    }

    #[cfg(not(target_os = "linux"))]
    fn read(&mut self) -> Result<Telemetry, DeviceError> {
        Ok(Telemetry {
            uptime_secs: 1337,
            procs_total: 120,
            procs_running: 2,
            procs_blocked: 0,
            procs_zombie: 0,
            cpu_user: 2500,
            cpu_system: 800,
            cpu_idle: 6700,
            cpu_iowait: 50,
            mem_total_kb: 16 * 1024 * 1024,
            mem_free_kb: 4 * 1024 * 1024,
            mem_available_kb: 10 * 1024 * 1024,
            mem_buffers_kb: 512 * 1024,
            mem_cached_kb: 5 * 1024 * 1024,
        })
    }
}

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
