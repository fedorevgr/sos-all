use super::{DeviceError, TelemetryClient, Writer};
use crate::protocol::{Command, Rgb565Frame};
use crate::telemetry::Telemetry;
use chrono::{DateTime, Local};

/// The keyboard as the daemon sees it: a facade over the fixed
/// `/dev/ajazz_display` interface.
pub struct KeyboardDevice {
    telemetry: Box<dyn TelemetryClient>,
    writer: Box<dyn Writer>,
}

impl KeyboardDevice {
    pub fn new(telemetry: Box<dyn TelemetryClient>, writer: Box<dyn Writer>) -> Self {
        Self { telemetry, writer }
    }

    pub fn read_telemetry(&mut self) -> Result<Telemetry, DeviceError> {
        self.telemetry.read()
    }

    pub fn put_frame(&mut self, frame: &Rgb565Frame) -> Result<(), DeviceError> {
        self.send(&Command::PutFrame(frame))
    }

    pub fn sync_time(&mut self, now: DateTime<Local>) -> Result<(), DeviceError> {
        self.send(&Command::SetTime(now.into()))
    }

    fn send(&mut self, cmd: &Command<'_>) -> Result<(), DeviceError> {
        log::trace!("-> {}", cmd.name());
        self.writer.write(&cmd.encode())
    }
}
