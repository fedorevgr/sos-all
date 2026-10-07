use crate::protocol::c_abi::AjazzUserPacket;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum WriterError {
    #[error("I/O error during device write: {0}")]
    Io(#[from] io::Error),
    #[error("Packet write error: expected {expected} bytes written, got {got}")]
    IncompleteWrite { expected: usize, got: usize },
}

pub trait Writer: Send + Sync {
    fn write_raw(&mut self, buf: &[u8]) -> Result<(), WriterError>;
    fn write_packet(&mut self, pkt: &AjazzUserPacket, payload: &[u8]) -> Result<(), WriterError>;
}

/// Production hardware writer: writes frames or multiplexed control packets to /dev/ajazz_display.
pub struct CharDeviceWriter {
    file: File,
    device_path: PathBuf,
}

impl CharDeviceWriter {
    pub fn open(path: &Path) -> Result<Self, io::Error> {
        let file = OpenOptions::new().write(true).open(path)?;
        Ok(Self {
            file,
            device_path: path.to_path_buf(),
        })
    }
}

impl Writer for CharDeviceWriter {
    fn write_raw(&mut self, buf: &[u8]) -> Result<(), WriterError> {
        self.file.write_all(buf)?;
        self.file.flush()?;
        Ok(())
    }

    fn write_packet(&mut self, pkt: &AjazzUserPacket, payload: &[u8]) -> Result<(), WriterError> {
        let pkt_bytes = unsafe {
            std::slice::from_raw_parts(
                pkt as *const _ as *const u8,
                std::mem::size_of::<AjazzUserPacket>(),
            )
        };

        // Combine header and payload into a single write syscall to ensure atomic kernel dispatch
        let mut buffer = Vec::with_capacity(pkt_bytes.len() + payload.len());
        buffer.extend_from_slice(pkt_bytes);
        buffer.extend_from_slice(payload);

        self.file.write_all(&buffer)?;
        self.file.flush()?;
        Ok(())
    }
}

/// Headless / Test writer: dumps frames to disk as BMP or counts writes.
pub struct GraphicsWriter {
    output_dir: Option<PathBuf>,
    frame_counter: u64,
}

impl Default for GraphicsWriter {
    fn default() -> Self {
        Self::new_headless()
    }
}

impl GraphicsWriter {
    pub fn new_headless() -> Self {
        Self {
            output_dir: None,
            frame_counter: 0,
        }
    }

    pub fn new_file_dump(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        Self {
            output_dir: Some(dir),
            frame_counter: 0,
        }
    }

    pub fn frame_counter(&self) -> u64 {
        self.frame_counter
    }
}

impl Writer for GraphicsWriter {
    fn write_raw(&mut self, buf: &[u8]) -> Result<(), WriterError> {
        self.frame_counter += 1;
        if let Some(ref dir) = self.output_dir {
            let filename = format!("frame_{:06}.raw", self.frame_counter);
            let path = dir.join(filename);
            let _ = std::fs::write(path, buf);
        }
        Ok(())
    }

    fn write_packet(&mut self, _pkt: &AjazzUserPacket, _payload: &[u8]) -> Result<(), WriterError> {
        self.frame_counter += 1;
        Ok(())
    }
}
