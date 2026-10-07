use crate::protocol::c_abi::AjazzTelemetry;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TelemetryError {
    #[error("I/O error during telemetry read: {0}")]
    Io(#[from] io::Error),
    #[error("Unexpected telemetry size: expected {expected} bytes, got {got}")]
    UnexpectedSize { expected: usize, got: usize },
    #[error("Failed to parse /proc metrics: {0}")]
    ProcParse(String),
}

pub trait TelemetryClient: Send + Sync {
    fn read_telemetry(&mut self) -> Result<AjazzTelemetry, TelemetryError>;
}

/// Production telemetry client: reads `struct ajazz_telemetry` directly from the kernel miscdevice.
pub struct CharDeviceTelemetryClient {
    file: File,
    device_path: PathBuf,
}

impl CharDeviceTelemetryClient {
    pub fn open(path: &Path) -> Result<Self, io::Error> {
        let file = File::open(path)?;
        Ok(Self {
            file,
            device_path: path.to_path_buf(),
        })
    }
}

impl TelemetryClient for CharDeviceTelemetryClient {
    fn read_telemetry(&mut self) -> Result<AjazzTelemetry, TelemetryError> {
        let mut telemetry = AjazzTelemetry::default();
        let expected_size = std::mem::size_of::<AjazzTelemetry>();
        let slice = unsafe {
            std::slice::from_raw_parts_mut(&mut telemetry as *mut _ as *mut u8, expected_size)
        };

        let bytes_read = self.file.read(slice)?;
        if bytes_read != expected_size {
            return Err(TelemetryError::UnexpectedSize {
                expected: expected_size,
                got: bytes_read,
            });
        }

        Ok(telemetry)
    }
}

/// Debug / Fallback telemetry client: collects metrics without kernel module (from procfs or synthetic).
pub struct ProcfsTelemetryClient {
    last_user: u64,
    last_system: u64,
    last_idle: u64,
    last_iowait: u64,
}

impl Default for ProcfsTelemetryClient {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcfsTelemetryClient {
    pub fn new() -> Self {
        Self {
            last_user: 0,
            last_system: 0,
            last_idle: 0,
            last_iowait: 0,
        }
    }
}

impl TelemetryClient for ProcfsTelemetryClient {
    fn read_telemetry(&mut self) -> Result<AjazzTelemetry, TelemetryError> {
        #[cfg(target_os = "linux")]
        {
            // Read from /proc/stat, /proc/meminfo, /proc/uptime on Linux
            let mut tel = AjazzTelemetry::default();
            if let Ok(uptime_str) = std::fs::read_to_string("/proc/uptime") {
                if let Some(first) = uptime_str.split_whitespace().next() {
                    if let Ok(secs) = first.parse::<f64>() {
                        tel.uptime_secs = secs as u64;
                    }
                }
            }
            Ok(tel)
        }
        #[cfg(not(target_os = "linux"))]
        {
            // Synthetic / development metrics for macOS / BSD
            Ok(AjazzTelemetry {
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
}
