use super::{DeviceError, TelemetryClient, Writer};
use crate::protocol::DeviceCommand;

/// The keyboard as the daemon sees it: an invoker for [`DeviceCommand`]s that
/// exposes its read ([`TelemetryClient`]) and write ([`Writer`]) roles over
/// `/dev/ajazz_display`.
pub struct KeyboardDevice {
    telemetry: Box<dyn TelemetryClient>,
    writer: Box<dyn Writer>,
}

impl KeyboardDevice {
    pub fn new(telemetry: Box<dyn TelemetryClient>, writer: Box<dyn Writer>) -> Self {
        Self { telemetry, writer }
    }

    /// Invokes a command against this device, allowing the command to grab
    /// [`Self::telemetry_mut`] (read role) and/or [`Self::writer_mut`] (write role).
    pub fn execute<C: DeviceCommand + ?Sized>(&mut self, cmd: &mut C) -> Result<(), DeviceError> {
        log::trace!("-> {}", cmd.name());
        cmd.execute(self)
    }

    /// Provides mutable access to the device's read role (`TelemetryClient`).
    pub fn telemetry_mut(&mut self) -> &mut dyn TelemetryClient {
        &mut *self.telemetry
    }

    /// Provides mutable access to the device's write role (`Writer`).
    pub fn writer_mut(&mut self) -> &mut dyn Writer {
        &mut *self.writer
    }
}
