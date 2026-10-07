use chrono::{DateTime, Datelike, Local, Timelike};

pub const AJAZZ_USER_PACKET_MAGIC: u32 = 0x414A5A50; // "AJZP"

#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AjazzCmdType {
    FrameRaw = 0x01,
    #[allow(dead_code)]
    FrameAnim = 0x02,
    SetTime = 0x03,
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy, Default)]
pub struct AjazzTelemetry {
    pub uptime_secs: u64,
    pub procs_total: u32,
    pub procs_running: u32,
    pub procs_blocked: u32,
    pub procs_zombie: u32,
    pub cpu_user: u64,
    pub cpu_system: u64,
    pub cpu_idle: u64,
    pub cpu_iowait: u64,
    pub mem_total_kb: u64,
    pub mem_free_kb: u64,
    pub mem_available_kb: u64,
    pub mem_buffers_kb: u64,
    pub mem_cached_kb: u64,
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct AjazzUserPacket {
    pub magic: u32,
    pub cmd: u16,
    pub payload_len: u16,
}

impl AjazzUserPacket {
    pub fn new_frame_cmd(len: u16) -> Self {
        Self {
            magic: AJAZZ_USER_PACKET_MAGIC,
            cmd: AjazzCmdType::FrameRaw as u16,
            payload_len: len,
        }
    }

    pub fn new_time_cmd() -> Self {
        Self {
            magic: AJAZZ_USER_PACKET_MAGIC,
            cmd: AjazzCmdType::SetTime as u16,
            payload_len: std::mem::size_of::<AjazzTimePayload>() as u16,
        }
    }
}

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

impl AjazzTimePayload {
    pub fn from_datetime(dt: DateTime<Local>) -> Self {
        Self::from(dt)
    }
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
