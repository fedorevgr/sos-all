//! Ring-3 adapters for the fixed `/dev/ajazz_display` interface.
//!
//! The two ports mirror the kernel's `file_operations` one to one:
//! [`TelemetryClient`] is `ajazz_read()`, [`Writer`] is `ajazz_write()`.

mod chardev;
mod debug;
mod keyboard;
mod keyboard_metrics;

pub use chardev::open_chardev;
pub use debug::{HeadlessWriter, ProcfsTelemetryClient};
pub use keyboard::KeyboardDevice;

use crate::config::DeviceConfig;
use crate::telemetry::Telemetry;
use std::io;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DeviceError {
    #[error("device I/O: {0}")]
    Io(#[from] io::Error),
    #[error("short read: expected {expected} bytes, got {got}")]
    ShortRead { expected: usize, got: usize },
    #[error("short write: expected {expected} bytes, wrote {got}")]
    ShortWrite { expected: usize, got: usize },
}

/// Opens the keyboard device according to configuration.
///
/// If `headless` is set, constructs mock procfs/headless adapters.
/// Otherwise, opens the character device directly with fail-fast semantics.
pub fn open(cfg: &DeviceConfig) -> Result<KeyboardDevice, DeviceError> {
    if cfg.headless {
        log::info!("Opening headless keyboard device");
        Ok(KeyboardDevice::new(
            Box::new(ProcfsTelemetryClient),
            Box::new(HeadlessWriter::new(cfg.output_image.clone())),
        ))
    } else {
        log::info!("Opening display device: {}", cfg.path.display());
        let (tel, writer) = open_chardev(&cfg.path)?;
        Ok(KeyboardDevice::new(Box::new(tel), Box::new(writer)))
    }
}

/// `ajazz_read()`: one `struct ajazz_telemetry` per call.
pub trait TelemetryClient: Send {
    fn read(&mut self) -> Result<Telemetry, DeviceError>;
}

/// `ajazz_write()`: one already-encoded packet per call, in one syscall.
pub trait Writer: Send {
    fn write(&mut self, packet: &[u8]) -> Result<(), DeviceError>;
}
