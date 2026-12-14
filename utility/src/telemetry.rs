use crate::protocol::abi::AjazzTelemetry;
use std::time::Duration;

const BYTES_PER_KIB: u64 = 1024;
const MS_PER_SEC: u64 = 1000;
const PERCENT_SCALE: u64 = 100;

/// Domain-side telemetry: an aligned copy of `struct ajazz_telemetry`.
///
/// Converting at the device boundary keeps `#[repr(packed)]` (and its
/// unaligned-reference pitfalls) out of the rendering code.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Telemetry {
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
    pub swap_total_kb: u64,
    pub swap_free_kb: u64,
    pub kbd_waiters: u32,
    pub kbd_waiter_pid: u32,
    pub kbd_evdev_readers: u32,
    pub usb_irq_total: u64,
    pub kbd_caps_lock: bool,
    pub kbd_num_lock: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TelemetryRates {
    pub cpu_user_pct: u64,
    pub cpu_sys_pct: u64,
    pub cpu_busy_pct: u64,
    pub ctx_voluntary_per_sec: u64,
    pub ctx_involuntary_per_sec: u64,
    pub pgfault_minor_per_sec: u64,
    pub pgfault_major_per_sec: u64,
    pub usb_irq_per_sec: u64,
}

impl TelemetryRates {
    pub fn from_samples(prev: &Telemetry, curr: &Telemetry, elapsed: Duration) -> Self {
        let d_user = curr.cpu_user.saturating_sub(prev.cpu_user);
        let d_sys = curr.cpu_system.saturating_sub(prev.cpu_system);
        let d_idle = curr.cpu_idle.saturating_sub(prev.cpu_idle);
        let d_iowait = curr.cpu_iowait.saturating_sub(prev.cpu_iowait);
        let d_total = d_user
            .saturating_add(d_sys)
            .saturating_add(d_idle)
            .saturating_add(d_iowait);

        let pct = |num: u64| {
            num.saturating_mul(PERCENT_SCALE)
                .checked_div(d_total)
                .unwrap_or(0)
                .min(PERCENT_SCALE)
        };
        let cpu_user_pct = pct(d_user);
        let cpu_sys_pct = pct(d_sys);
        let cpu_busy_pct = pct(d_user.saturating_add(d_sys));

        let elapsed_ms = u64::try_from(elapsed.as_millis())
            .unwrap_or(u64::MAX)
            .max(1);

        let per_sec = |delta: u64| delta.saturating_mul(MS_PER_SEC) / elapsed_ms;

        Self {
            cpu_user_pct,
            cpu_sys_pct,
            cpu_busy_pct,
            ctx_voluntary_per_sec: per_sec(curr.ctx_voluntary.saturating_sub(prev.ctx_voluntary)),
            ctx_involuntary_per_sec: per_sec(
                curr.ctx_involuntary.saturating_sub(prev.ctx_involuntary),
            ),
            pgfault_minor_per_sec: per_sec(curr.pgfault_minor.saturating_sub(prev.pgfault_minor)),
            pgfault_major_per_sec: per_sec(curr.pgfault_major.saturating_sub(prev.pgfault_major)),
            usb_irq_per_sec: per_sec(curr.usb_irq_total.saturating_sub(prev.usb_irq_total)),
        }
    }
}

impl Telemetry {
    pub fn mem_total_mb(&self) -> u64 {
        self.mem_total_kb / BYTES_PER_KIB
    }

    pub fn mem_used_mb(&self) -> u64 {
        self.mem_total_mb()
            .saturating_sub(self.mem_available_kb / BYTES_PER_KIB)
    }

    pub fn swap_total_mb(&self) -> u64 {
        self.swap_total_kb / BYTES_PER_KIB
    }

    pub fn swap_used_mb(&self) -> u64 {
        self.swap_total_mb()
            .saturating_sub(self.swap_free_kb / BYTES_PER_KIB)
    }

    pub fn mem_used_percent(&self) -> u64 {
        if self.mem_total_kb == 0 {
            return 0;
        }
        self.mem_used_mb().saturating_mul(PERCENT_SCALE) / self.mem_total_mb().max(1)
    }
}

impl From<AjazzTelemetry> for Telemetry {
    fn from(t: AjazzTelemetry) -> Self {
        // By-value reads of packed fields are fine; references would not be.
        Self {
            uptime_secs: t.uptime_secs,
            procs_total: t.procs_total,
            procs_running: t.procs_running,
            procs_sleeping: t.procs_sleeping,
            procs_blocked: t.procs_blocked,
            procs_zombie: t.procs_zombie,
            threads_total: t.threads_total,
            cpu_user: t.cpu_user,
            cpu_system: t.cpu_system,
            cpu_idle: t.cpu_idle,
            cpu_iowait: t.cpu_iowait,
            mem_total_kb: t.mem_total_kb,
            mem_free_kb: t.mem_free_kb,
            mem_available_kb: t.mem_available_kb,
            mem_buffers_kb: t.mem_buffers_kb,
            mem_cached_kb: t.mem_cached_kb,
            ctx_voluntary: t.ctx_voluntary,
            ctx_involuntary: t.ctx_involuntary,
            pgfault_minor: t.pgfault_minor,
            pgfault_major: t.pgfault_major,
            swap_total_kb: 0,
            swap_free_kb: 0,
            kbd_waiters: 0,
            kbd_waiter_pid: 0,
            kbd_evdev_readers: 0,
            usb_irq_total: 0,
            kbd_caps_lock: false,
            kbd_num_lock: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_compute_cpu_percentages_and_per_second_deltas() {
        let prev = Telemetry {
            cpu_user: 1000,
            cpu_system: 500,
            cpu_idle: 8000,
            cpu_iowait: 500,
            ctx_voluntary: 10_000,
            ctx_involuntary: 1_000,
            pgfault_minor: 50_000,
            pgfault_major: 10,
            usb_irq_total: 40_000,
            ..Default::default()
        };
        let curr = Telemetry {
            cpu_user: 1200,
            cpu_system: 600,
            cpu_idle: 8700,
            cpu_iowait: 500,
            ctx_voluntary: 13_000,
            ctx_involuntary: 1_240,
            pgfault_minor: 54_800,
            pgfault_major: 14,
            usb_irq_total: 40_300,
            ..Default::default()
        };

        let rates = TelemetryRates::from_samples(&prev, &curr, Duration::from_secs(2));
        assert_eq!(rates.cpu_user_pct, 20);
        assert_eq!(rates.cpu_sys_pct, 10);
        assert_eq!(rates.cpu_busy_pct, 30);
        assert_eq!(rates.ctx_voluntary_per_sec, 1500);
        assert_eq!(rates.ctx_involuntary_per_sec, 120);
        assert_eq!(rates.pgfault_minor_per_sec, 2400);
        assert_eq!(rates.pgfault_major_per_sec, 2);
        assert_eq!(rates.usb_irq_per_sec, 150);
    }

    #[test]
    fn rates_saturate_when_live_thread_switch_sum_decreases() {
        let prev = Telemetry {
            ctx_voluntary: 5000,
            ctx_involuntary: 500,
            ..Default::default()
        };
        let curr = Telemetry {
            ctx_voluntary: 4000,
            ctx_involuntary: 450,
            ..Default::default()
        };

        let rates = TelemetryRates::from_samples(&prev, &curr, Duration::from_secs(1));
        assert_eq!(rates.ctx_voluntary_per_sec, 0);
        assert_eq!(rates.ctx_involuntary_per_sec, 0);
    }
}
