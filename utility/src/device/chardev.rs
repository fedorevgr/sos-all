use super::{DeviceError, DiagClient, Writer};
use crate::diag::InputDiag;
use crate::protocol::abi::{AjazzInputDiag, Wire};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;

/// Opens `/dev/ajazz_display` once, read-write, and hands out both halves.
///
/// Every `open()` makes the module claim USB interface 2 and hold it for the
/// life of the descriptor. `try_clone()` is `dup()`: both halves share that one
/// open file description instead of opening the node twice.
pub fn open_chardev(path: &Path) -> io::Result<(ChardevDiag, ChardevWriter)> {
    let file = OpenOptions::new().read(true).write(true).open(path)?;
    let reader = file.try_clone()?;
    Ok((ChardevDiag(reader), ChardevWriter(file)))
}

pub struct ChardevDiag(File);

impl DiagClient for ChardevDiag {
    fn read(&mut self) -> Result<InputDiag, DeviceError> {
        let mut raw = AjazzInputDiag::default();
        let buf = raw.as_bytes_mut();
        let expected = buf.len();
        let got = self.0.read(buf)?;
        if got != expected {
            return Err(DeviceError::ShortRead { expected, got });
        }
        let mut diag: InputDiag = raw.into();
        super::keyboard_metrics::overlay_device_indicators(&mut diag);
        Ok(diag)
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
