use super::{DeviceError, TelemetryClient, Writer};
use crate::protocol::abi::{AjazzTelemetry, Wire};
use crate::telemetry::Telemetry;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;

/// Opens `/dev/ajazz_display` **once**, read-write, and hands out both halves.
///
/// Every `open()` makes the module claim USB interface 2 and hold it for the
/// life of the descriptor. `try_clone()` is `dup()`: both halves share that one
/// open file description instead of opening the node twice.
pub fn open_chardev(path: &Path) -> io::Result<(ChardevTelemetry, ChardevWriter)> {
    let file = OpenOptions::new().read(true).write(true).open(path)?;
    let reader = file.try_clone()?;
    Ok((ChardevTelemetry(reader), ChardevWriter(file)))
}

pub struct ChardevTelemetry(File);

impl TelemetryClient for ChardevTelemetry {
    fn read(&mut self) -> Result<Telemetry, DeviceError> {
        let mut raw = AjazzTelemetry::default();
        let buf = raw.as_bytes_mut();
        let expected = buf.len();
        let got = self.0.read(buf)?;
        if got != expected {
            return Err(DeviceError::ShortRead { expected, got });
        }
        let mut tel: Telemetry = raw.into();
        super::debug::overlay_swap(&mut tel);
        super::keyboard_metrics::overlay_keyboard_metrics(&mut tel);
        Ok(tel)
    }
}

pub struct ChardevWriter(File);

impl Writer for ChardevWriter {
    fn write(&mut self, packet: &[u8]) -> Result<(), DeviceError> {
        // Deliberately not `write_all`: a retry would send the tail as a
        // second packet, which the kernel's length check rejects.
        let got = self.0.write(packet)?;
        if got != packet.len() {
            return Err(DeviceError::ShortWrite {
                expected: packet.len(),
                got,
            });
        }
        Ok(())
    }
}
