//! Byte-exact mirrors of `module/protocol.h`.
//!
//! This file *is* the fixed interface with ring 0: change it only together
//! with the kernel header. Nothing here does I/O.

use chrono::{DateTime, Datelike, Local, Timelike};
use std::mem::size_of;

/// `DISPLAY_WIDTH` / `DISPLAY_HEIGHT` / `DISPLAY_FRAME_SIZE` in protocol.h.
pub const DISPLAY_WIDTH: u32 = 160;
pub const DISPLAY_HEIGHT: u32 = 96;
pub const DISPLAY_FRAME_SIZE: usize = (DISPLAY_WIDTH * DISPLAY_HEIGHT) as usize * 2;

/// `AJAZZ_USER_PACKET_MAGIC`: "AJZP".
pub const AJAZZ_USER_PACKET_MAGIC: u32 = 0x414A_5A50;

/// `enum ajazz_cmd_type`.
#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AjazzCmdType {
    FrameRaw = 0x01,
    SetTime = 0x03,
}

/// `struct ajazz_user_packet`: the 8-byte header every `write()` starts with.
#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct AjazzUserPacket {
    pub magic: u32,
    pub cmd: u16,
    pub payload_len: u16,
}

impl AjazzUserPacket {
    pub fn new(cmd: AjazzCmdType, payload_len: usize) -> Self {
        Self {
            magic: AJAZZ_USER_PACKET_MAGIC,
            cmd: cmd as u16,
            payload_len: u16::try_from(payload_len)
                .expect("payload does not fit the u16 length field"),
        }
    }
}

/// `struct ajazz_time_payload`.
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AjazzTimePayload {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub min: u8,
    pub sec: u8,
    pub day_of_week: u8,
}

impl From<DateTime<Local>> for AjazzTimePayload {
    fn from(dt: DateTime<Local>) -> Self {
        Self {
            year: dt.year() as u16,
            month: dt.month() as u8,
            day: dt.day() as u8,
            hour: dt.hour() as u8,
            min: dt.minute() as u8,
            sec: dt.second() as u8,
            day_of_week: dt.weekday().num_days_from_sunday() as u8,
        }
    }
}

/// `struct ajazz_telemetry`: what one `read()` returns.
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, Default)]
pub struct AjazzTelemetry {
    pub uptime_secs: u64,
    pub procs_total: u32,
    pub procs_running: u32,
    pub procs_sleeping: u32,
    pub procs_blocked: u32,
    pub procs_zombie: u32,
    pub threads_total: u32,
    pub cpu_user: u64,
    pub cpu_system: u64,
    pub cpu_idle: u64,
    pub cpu_iowait: u64,
    pub mem_total_kb: u64,
    pub mem_free_kb: u64,
    pub mem_available_kb: u64,
    pub mem_buffers_kb: u64,
    pub mem_cached_kb: u64,
    pub ctx_voluntary: u64,
    pub ctx_involuntary: u64,
    pub pgfault_minor: u64,
    pub pgfault_major: u64,
}

// Same guarantees as the static_asserts at the bottom of protocol.h.
const _: () = assert!(size_of::<AjazzUserPacket>() == 8);
const _: () = assert!(size_of::<AjazzTimePayload>() == 8);
const _: () = assert!(size_of::<AjazzTelemetry>() == 136);

/// Plain-old-data that crosses the kernel boundary as raw bytes.
///
/// The one place in the crate that reinterprets structs as bytes.
///
/// # Safety
/// Implementors must be `#[repr(C, packed)]` and contain only integer fields,
/// so they have no padding and every bit pattern is a valid value.
pub unsafe trait Wire: Copy {
    fn as_bytes(&self) -> &[u8] {
        // SAFETY: trait contract -- no padding, so every byte is initialised.
        unsafe { std::slice::from_raw_parts((self as *const Self).cast::<u8>(), size_of::<Self>()) }
    }

    fn as_bytes_mut(&mut self) -> &mut [u8] {
        // SAFETY: trait contract -- any bit pattern is a valid value.
        unsafe {
            std::slice::from_raw_parts_mut((self as *mut Self).cast::<u8>(), size_of::<Self>())
        }
    }
}

unsafe impl Wire for AjazzUserPacket {}
unsafe impl Wire for AjazzTimePayload {}
unsafe impl Wire for AjazzTelemetry {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_is_little_endian_magic_cmd_len() {
        let hdr = AjazzUserPacket::new(AjazzCmdType::SetTime, 8);
        assert_eq!(
            hdr.as_bytes(),
            &[0x50, 0x5A, 0x4A, 0x41, 0x03, 0x00, 0x08, 0x00]
        );
    }
}
