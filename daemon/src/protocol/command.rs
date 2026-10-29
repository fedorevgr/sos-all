use super::abi::{AjazzCmdType, AjazzTimePayload, AjazzUserPacket, Wire};
use super::frame::Rgb565Frame;
use std::mem::size_of;

/// Every request `ajazz_write()` accepts.
///
/// The set is closed by the kernel ABI, so it is an enum rather than a trait:
/// a new variant means a new `case` in module/main.c anyway.
pub enum Command<'a> {
    PutFrame(&'a Rgb565Frame),
    SetTime(AjazzTimePayload),
}

impl Command<'_> {
    pub fn name(&self) -> &'static str {
        match self {
            Self::PutFrame(_) => "PutFrame",
            Self::SetTime(_) => "SetTime",
        }
    }

    /// Header and payload in one buffer. The kernel rejects anything but a
    /// single `write()` of exactly `8 + payload_len` bytes.
    pub fn encode(&self) -> Vec<u8> {
        let (kind, payload) = match self {
            Self::PutFrame(frame) => (AjazzCmdType::FrameRaw, frame.as_bytes()),
            Self::SetTime(time) => (AjazzCmdType::SetTime, time.as_bytes()),
        };
        let header = AjazzUserPacket::new(kind, payload.len());

        let mut buf = Vec::with_capacity(size_of::<AjazzUserPacket>() + payload.len());
        buf.extend_from_slice(header.as_bytes());
        buf.extend_from_slice(payload);
        buf
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::abi::DISPLAY_FRAME_SIZE;

    #[test]
    fn set_time_is_header_plus_eight_bytes() {
        let bytes = Command::SetTime(AjazzTimePayload::default()).encode();
        assert_eq!(bytes.len(), 16);
        assert_eq!(&bytes[4..8], &[0x03, 0x00, 0x08, 0x00]);
    }

    #[test]
    fn put_frame_is_header_plus_one_frame() {
        let frame = Rgb565Frame::from_pixels([]);
        let bytes = Command::PutFrame(&frame).encode();
        assert_eq!(bytes.len(), 8 + DISPLAY_FRAME_SIZE);
        assert_eq!(&bytes[4..6], &[0x01, 0x00]);
    }
}
