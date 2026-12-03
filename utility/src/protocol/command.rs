use super::abi::{AjazzCmdType, AjazzTimePayload, AjazzUserPacket, Wire};
use super::frame::Rgb565Frame;
use crate::device::{DeviceError, KeyboardDevice};
use chrono::{DateTime, Local};
use std::mem::size_of;

/// Open Command Pattern interface for operations executed against [`KeyboardDevice`].
///
/// Each command grabs the device's read role (`device.telemetry_mut()`) and/or
/// write role (`device.writer_mut()`) inside [`DeviceCommand::execute`].
pub trait DeviceCommand {
    fn name(&self) -> &'static str;
    fn execute(&mut self, device: &mut KeyboardDevice) -> Result<(), DeviceError>;
}

/// Packs header and payload in one contiguous buffer. The kernel rejects
/// anything but a single `write()` of exactly `8 + payload_len` bytes.
pub fn encode_packet(kind: AjazzCmdType, payload: &[u8]) -> Vec<u8> {
    let header = AjazzUserPacket::new(kind, payload.len());
    let mut buf = Vec::with_capacity(size_of::<AjazzUserPacket>() + payload.len());
    buf.extend_from_slice(header.as_bytes());
    buf.extend_from_slice(payload);
    buf
}

/// Command that synchronizes the keyboard's built-in RTC clock (grabs write role).
/// Also switches the keyboard display back to its built-in no-image clock screen.
pub struct SyncTimeCommand {
    payload: AjazzTimePayload,
}

impl SyncTimeCommand {
    pub fn new(now: DateTime<Local>) -> Self {
        Self {
            payload: now.into(),
        }
    }

    pub fn from_payload(payload: AjazzTimePayload) -> Self {
        Self { payload }
    }

    pub fn encode(&self) -> Vec<u8> {
        encode_packet(AjazzCmdType::SetTime, self.payload.as_bytes())
    }
}

impl DeviceCommand for SyncTimeCommand {
    fn name(&self) -> &'static str {
        "SyncTime"
    }

    fn execute(&mut self, device: &mut KeyboardDevice) -> Result<(), DeviceError> {
        device.writer_mut().write(&self.encode())
    }
}

/// Command that uploads a raw RGB565 frame to the keyboard display (grabs write role).
pub struct PutFrameCommand<'a> {
    frame: &'a Rgb565Frame,
}

impl<'a> PutFrameCommand<'a> {
    pub fn new(frame: &'a Rgb565Frame) -> Self {
        Self { frame }
    }

    pub fn encode(&self) -> Vec<u8> {
        encode_packet(AjazzCmdType::FrameRaw, self.frame.as_bytes())
    }
}

impl DeviceCommand for PutFrameCommand<'_> {
    fn name(&self) -> &'static str {
        "PutFrame"
    }

    fn execute(&mut self, device: &mut KeyboardDevice) -> Result<(), DeviceError> {
        device.writer_mut().write(&self.encode())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{ProcfsTelemetryClient, Writer};
    use crate::protocol::abi::DISPLAY_FRAME_SIZE;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct RecordingWriter {
        packets: Arc<Mutex<Vec<Vec<u8>>>>,
    }

    impl Writer for RecordingWriter {
        fn write(&mut self, packet: &[u8]) -> Result<(), DeviceError> {
            self.packets.lock().unwrap().push(packet.to_vec());
            Ok(())
        }
    }

    #[test]
    fn set_time_is_header_plus_eight_bytes() {
        let cmd = SyncTimeCommand::from_payload(AjazzTimePayload::default());
        let bytes = cmd.encode();
        assert_eq!(bytes.len(), 16);
        assert_eq!(&bytes[4..8], &[0x03, 0x00, 0x08, 0x00]);
    }

    #[test]
    fn put_frame_is_header_plus_one_frame() {
        let frame = Rgb565Frame::from_pixels([]);
        let cmd = PutFrameCommand::new(&frame);
        let bytes = cmd.encode();
        assert_eq!(bytes.len(), 8 + DISPLAY_FRAME_SIZE);
        assert_eq!(&bytes[4..6], &[0x01, 0x00]);
    }

    #[test]
    fn commands_grab_writer_role_via_keyboard_execute() {
        let writer = RecordingWriter::default();
        let packets = writer.packets.clone();
        let mut dev = KeyboardDevice::new(Box::new(ProcfsTelemetryClient), Box::new(writer));

        let mut sync_cmd = SyncTimeCommand::from_payload(AjazzTimePayload::default());
        dev.execute(&mut sync_cmd).unwrap();

        let frame = Rgb565Frame::from_pixels([]);
        let mut frame_cmd = PutFrameCommand::new(&frame);
        dev.execute(&mut frame_cmd).unwrap();

        let recorded = packets.lock().unwrap();
        assert_eq!(recorded.len(), 2);
        assert_eq!(recorded[0].len(), 16);
        assert_eq!(recorded[1].len(), 8 + DISPLAY_FRAME_SIZE);
    }
}
