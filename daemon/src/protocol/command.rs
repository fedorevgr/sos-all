use crate::graphics::DisplayFramebuffer;
use crate::protocol::c_abi::{AjazzTimePayload, AjazzUserPacket};
use crate::protocol::device::{KeyboardDevice, KeyboardError};
use chrono::{DateTime, Local};
use std::path::PathBuf;

pub trait SyncCommand: Send + Sync {
    fn execute(&self, device: &mut KeyboardDevice) -> Result<(), KeyboardError>;
    fn name(&self) -> &'static str;
}

pub struct PutFrameCommand {
    framebuffer: DisplayFramebuffer,
}

impl PutFrameCommand {
    pub fn new(fb: &DisplayFramebuffer) -> Self {
        Self {
            framebuffer: fb.clone(),
        }
    }
}

impl SyncCommand for PutFrameCommand {
    fn execute(&self, device: &mut KeyboardDevice) -> Result<(), KeyboardError> {
        let bytes = self.framebuffer.to_rgb565_bytes();
        let packet = AjazzUserPacket::new_frame_cmd(bytes.len() as u16);
        device.writer_mut().write_packet(&packet, &bytes)?;
        let state = device.get_state_mut();
        state.frames_uploaded += 1;
        Ok(())
    }

    fn name(&self) -> &'static str {
        "PutFrameCommand"
    }
}

pub struct PlaceImageCommand {
    image_path: PathBuf,
}

impl PlaceImageCommand {
    pub fn from_path(path: PathBuf) -> Self {
        Self { image_path: path }
    }
}

impl SyncCommand for PlaceImageCommand {
    fn execute(&self, device: &mut KeyboardDevice) -> Result<(), KeyboardError> {
        let img = image::open(&self.image_path)?.to_rgb8();
        let mut fb = DisplayFramebuffer::new();
        fb.overlay_image(&img, 0, 0);
        let bytes = fb.to_rgb565_bytes();
        let packet = AjazzUserPacket::new_frame_cmd(bytes.len() as u16);
        device.writer_mut().write_packet(&packet, &bytes)?;
        let state = device.get_state_mut();
        state.frames_uploaded += 1;
        Ok(())
    }


    fn name(&self) -> &'static str {
        "PlaceImageCommand"
    }
}

pub struct SyncTimeCommand {
    time: DateTime<Local>,
}

impl SyncTimeCommand {
    pub fn now() -> Self {
        Self { time: Local::now() }
    }

    pub fn with_time(dt: DateTime<Local>) -> Self {
        Self { time: dt }
    }
}

impl SyncCommand for SyncTimeCommand {
    fn execute(&self, device: &mut KeyboardDevice) -> Result<(), KeyboardError> {
        let payload = AjazzTimePayload::from_datetime(self.time);
        let packet = AjazzUserPacket::new_time_cmd();
        let payload_bytes = unsafe {
            std::slice::from_raw_parts(
                &payload as *const _ as *const u8,
                std::mem::size_of::<AjazzTimePayload>(),
            )
        };
        device.writer_mut().write_packet(&packet, payload_bytes)?;
        let state = device.get_state_mut();
        state.last_time_sync = Some(std::time::Instant::now());
        Ok(())
    }

    fn name(&self) -> &'static str {
        "SyncTimeCommand"
    }
}
