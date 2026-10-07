use crate::config::Config;
use crate::protocol::command::SyncCommand;
use crate::protocol::writer::{CharDeviceWriter, GraphicsWriter, Writer, WriterError};
use std::time::Instant;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum KeyboardError {
    #[error("Writer error: {0}")]
    Writer(#[from] WriterError),
    #[error("Device I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Image error: {0}")]
    Image(#[from] image::ImageError),
}

#[derive(Debug, Clone)]
pub struct KeyboardState {
    pub is_connected: bool,
    pub last_time_sync: Option<Instant>,
    pub frames_uploaded: u64,
    pub last_frame_hash: Option<u64>,
}

impl KeyboardState {
    pub fn new(_cfg: &Config) -> Self {
        Self {
            is_connected: false,
            last_time_sync: None,
            frames_uploaded: 0,
            last_frame_hash: None,
        }
    }

    pub fn cmp(&self, _cfg: &Config) -> bool {
        true
    }
}

pub struct KeyboardDevice {
    writer: Box<dyn Writer>,
    state: KeyboardState,
}

impl KeyboardDevice {
    pub fn new(writer: Box<dyn Writer>, cfg: &Config) -> Self {
        Self {
            writer,
            state: KeyboardState::new(cfg),
        }
    }

    pub fn new_chardev(cfg: &Config) -> Result<Self, KeyboardError> {
        let writer = CharDeviceWriter::open(&cfg.daemon.device_path)?;
        let mut dev = Self::new(Box::new(writer), cfg);
        dev.state.is_connected = true;
        Ok(dev)
    }

    pub fn new_debug_graphics(cfg: &Config) -> Self {
        let writer = GraphicsWriter::new_headless();
        let mut dev = Self::new(Box::new(writer), cfg);
        dev.state.is_connected = true;
        dev
    }

    pub fn sync(&mut self, cmd: &dyn SyncCommand) -> Result<(), KeyboardError> {
        cmd.execute(self)
    }

    pub fn writer_mut(&mut self) -> &mut dyn Writer {
        &mut *self.writer
    }

    pub fn get_state(&self) -> &KeyboardState {
        &self.state
    }

    pub fn get_state_mut(&mut self) -> &mut KeyboardState {
        &mut self.state
    }
}
