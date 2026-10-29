//! The `/dev/ajazz_display` wire format. Pure data and encoding, no I/O.

pub mod abi;
pub mod command;
pub mod frame;

pub use command::Command;
pub use frame::Rgb565Frame;
