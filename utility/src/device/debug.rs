//! Stand-ins for the kernel module, for development without the panel.

use super::{DeviceError, DiagClient, Writer};
use crate::diag::InputDiag;
use crate::protocol::Rgb565Frame;
use crate::protocol::abi::{
    AJAZZ_MAX_WAITER_PIDS, AJAZZ_USER_PACKET_MAGIC, AjazzCmdType, DISPLAY_FRAME_SIZE,
};
use std::path::PathBuf;

/// Stand-in for `ajazz_read()`: procfs/sysfs fallback on Linux, synthetic sample elsewhere.
#[derive(Debug, Default)]
pub struct SyntheticDiagClient;

impl DiagClient for SyntheticDiagClient {
    #[cfg(target_os = "linux")]
    fn read(&mut self) -> Result<InputDiag, DeviceError> {
        let mut diag = InputDiag::default();
        super::keyboard_metrics::overlay_device_indicators(&mut diag);
        super::keyboard_metrics::fallback_scan_waiters(&mut diag);
        Ok(diag)
    }

    #[cfg(not(target_os = "linux"))]
    fn read(&mut self) -> Result<InputDiag, DeviceError> {
        let mut pids = [0u32; AJAZZ_MAX_WAITER_PIDS];
        let sample_pids = [1420, 1425, 1890, 2104, 2110, 2115];
        for (idx, &pid) in sample_pids.iter().enumerate() {
            pids[idx] = pid;
        }
        Ok(InputDiag {
            waiters_count: sample_pids.len() as u32,
            evdev_waiters: 2,
            tty_waiters: 4,
            probe_missed: 0,
            waiter_pids: pids,
            wake_lat_last_us: 52,
            wake_lat_avg_us: 48,
            wake_lat_max_us: 182,
            wake_samples: 64,
            retry_lat_last_us: 30,
            retry_lat_avg_us: 25,
            retry_lat_max_us: 90,
            retry_samples: 41,
            evdev_readers: 2,
            usb_irq_total: 48_200,
            caps_lock: true,
            num_lock: false,
        })
    }
}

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
