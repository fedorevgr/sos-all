use crate::protocol::abi::{AJAZZ_MAX_WAITER_PIDS, AjazzInputDiag};
use std::time::Duration;

const MS_PER_SEC: u64 = 1000;

/// Aligned domain-side copy of `struct ajazz_input_diag` plus optional sysfs/procfs
/// keyboard hardware indicators.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InputDiag {
    pub waiters_count: u32,
    pub evdev_waiters: u32,
    pub tty_waiters: u32,
    pub probe_missed: u32,
    pub waiter_pids: [u32; AJAZZ_MAX_WAITER_PIDS],
    pub wake_lat_last_us: u64,
    pub wake_lat_avg_us: u64,
    pub wake_lat_max_us: u64,
    pub wake_samples: u64,
    pub retry_lat_last_us: u64,
    pub retry_lat_avg_us: u64,
    pub retry_lat_max_us: u64,
    pub retry_samples: u64,
    pub evdev_readers: u32,
    pub usb_irq_total: u64,
    pub caps_lock: bool,
    pub num_lock: bool,
}

impl InputDiag {
    pub fn active_pids(&self) -> impl Iterator<Item = u32> + '_ {
        self.waiter_pids.iter().copied().filter(|&pid| pid != 0)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InputDiagRates {
    pub usb_irq_per_sec: u64,
}

impl InputDiagRates {
    pub fn from_samples(prev: &InputDiag, curr: &InputDiag, elapsed: Duration) -> Self {
        let elapsed_ms = u64::try_from(elapsed.as_millis())
            .unwrap_or(u64::MAX)
            .max(1);
        let delta_irq = curr.usb_irq_total.saturating_sub(prev.usb_irq_total);
        Self {
            usb_irq_per_sec: delta_irq.saturating_mul(MS_PER_SEC) / elapsed_ms,
        }
    }
}

impl From<AjazzInputDiag> for InputDiag {
    fn from(raw: AjazzInputDiag) -> Self {
        Self {
            waiters_count: raw.waiters_count,
            evdev_waiters: raw.evdev_waiters,
            tty_waiters: raw.tty_waiters,
            probe_missed: raw.probe_missed,
            waiter_pids: raw.waiter_pids,
            wake_lat_last_us: raw.wake_lat_last_us,
            wake_lat_avg_us: raw.wake_lat_avg_us,
            wake_lat_max_us: raw.wake_lat_max_us,
            wake_samples: raw.wake_samples,
            retry_lat_last_us: raw.retry_lat_last_us,
            retry_lat_avg_us: raw.retry_lat_avg_us,
            retry_lat_max_us: raw.retry_lat_max_us,
            retry_samples: raw.retry_samples,
            evdev_readers: 0,
            usb_irq_total: 0,
            caps_lock: false,
            num_lock: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_compute_usb_irq_per_second() {
        let prev = InputDiag {
            usb_irq_total: 40_000,
            ..Default::default()
        };
        let curr = InputDiag {
            usb_irq_total: 40_300,
            ..Default::default()
        };

        let rates = InputDiagRates::from_samples(&prev, &curr, Duration::from_secs(2));
        assert_eq!(rates.usb_irq_per_sec, 150);
    }

    #[test]
    fn active_pids_skips_zero_slots() {
        let mut diag = InputDiag::default();
        diag.waiter_pids[0] = 1024;
        diag.waiter_pids[1] = 2048;
        let pids: Vec<u32> = diag.active_pids().collect();
        assert_eq!(pids, vec![1024, 2048]);
    }
}
