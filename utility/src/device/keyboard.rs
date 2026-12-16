use super::{DeviceError, DiagClient, Writer};
use crate::protocol::DeviceCommand;

pub struct KeyboardDevice {
    diag: Box<dyn DiagClient>,
    writer: Box<dyn Writer>,
}

impl KeyboardDevice {
    pub fn new(diag: Box<dyn DiagClient>, writer: Box<dyn Writer>) -> Self {
        Self { diag, writer }
    }

    pub fn execute<C: DeviceCommand + ?Sized>(&mut self, cmd: &mut C) -> Result<(), DeviceError> {
        log::trace!("-> {}", cmd.name());
        cmd.execute(self)
    }

    pub fn diag_mut(&mut self) -> &mut dyn DiagClient {
        &mut *self.diag
    }

    pub fn writer_mut(&mut self) -> &mut dyn Writer {
        &mut *self.writer
    }
}
