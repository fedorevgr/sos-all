//! The `/dev/ajazz_display` wire format and [`DeviceCommand`] protocol actions.

pub mod abi;
pub mod command;
pub mod frame;

pub use command::{DeviceCommand, PutFrameCommand, SyncTimeCommand, encode_packet};
pub use frame::Rgb565Frame;
