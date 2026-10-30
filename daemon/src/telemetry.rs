use crate::protocol::abi::AjazzTelemetry;

/// Domain-side telemetry: an aligned copy of `struct ajazz_telemetry`.
///
/// Converting at the device boundary keeps `#[repr(packed)]` (and its
/// unaligned-reference pitfalls) out of the rendering code.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Telemetry {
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
    pub swap_total_kb: u64,
    pub swap_free_kb: u64,
}

impl Telemetry {
    pub fn mem_total_mb(&self) -> u64 {
        self.mem_total_kb / 1024
    }

    pub fn mem_used_mb(&self) -> u64 {
        self.mem_total_mb()
            .saturating_sub(self.mem_available_kb / 1024)
    }

    pub fn swap_total_mb(&self) -> u64 {
        self.swap_total_kb / 1024
    }

    pub fn swap_used_mb(&self) -> u64 {
        self.swap_total_mb()
            .saturating_sub(self.swap_free_kb / 1024)
    }

    pub fn mem_used_percent(&self) -> u64 {
        if self.mem_total_kb == 0 {
            return 0;
        }
        self.mem_used_mb().saturating_mul(100) / self.mem_total_mb().max(1)
    }
}

impl From<AjazzTelemetry> for Telemetry {
    fn from(t: AjazzTelemetry) -> Self {
        // By-value reads of packed fields are fine; references would not be.
        Self {
            uptime_secs: t.uptime_secs,
            procs_total: t.procs_total,
            procs_running: t.procs_running,
            procs_blocked: t.procs_blocked,
            procs_zombie: t.procs_zombie,
            cpu_user: t.cpu_user,
            cpu_system: t.cpu_system,
            cpu_idle: t.cpu_idle,
            cpu_iowait: t.cpu_iowait,
            mem_total_kb: t.mem_total_kb,
            mem_free_kb: t.mem_free_kb,
            mem_available_kb: t.mem_available_kb,
            mem_buffers_kb: t.mem_buffers_kb,
            mem_cached_kb: t.mem_cached_kb,
            swap_total_kb: 0,
            swap_free_kb: 0,
        }
    }
}
