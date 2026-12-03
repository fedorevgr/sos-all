use crate::config::TimeSyncConfig;
use std::time::{Duration, Instant};

const SECONDS_PER_HOUR: u64 = 3600;

/// Policy engine for RTC hardware time synchronisation.
pub struct TimeSyncPolicy {
    interval: Duration,
    last: Option<Instant>,
}

impl TimeSyncPolicy {
    pub fn new(cfg: &TimeSyncConfig, now: Instant) -> Self {
        let interval = Duration::from_secs(cfg.interval_hours.max(1) * SECONDS_PER_HOUR);
        let last = if cfg.on_startup { None } else { Some(now) };
        Self { interval, last }
    }

    pub fn due(&self, now: Instant) -> bool {
        match self.last {
            None => true,
            Some(last) => now.saturating_duration_since(last) >= self.interval,
        }
    }

    pub fn mark(&mut self, now: Instant) {
        self.last = Some(now);
    }

    pub fn reconfigure(&mut self, cfg: &TimeSyncConfig) {
        self.interval = Duration::from_secs(cfg.interval_hours.max(1) * SECONDS_PER_HOUR);
    }

    pub fn last_sync(&self) -> Option<Instant> {
        self.last
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sync_on_startup_is_due_immediately() {
        let cfg = TimeSyncConfig {
            on_startup: true,
            interval_hours: 1,
        };
        let now = Instant::now();
        let mut policy = TimeSyncPolicy::new(&cfg, now);
        assert!(policy.due(now));
        policy.mark(now);
        assert!(!policy.due(now));
        assert!(policy.due(now + Duration::from_secs(3600)));
    }

    #[test]
    fn test_no_sync_on_startup_seeded_at_creation() {
        let cfg = TimeSyncConfig {
            on_startup: false,
            interval_hours: 2,
        };
        let now = Instant::now();
        let policy = TimeSyncPolicy::new(&cfg, now);
        assert!(!policy.due(now));
        assert!(!policy.due(now + Duration::from_secs(7199)));
        assert!(policy.due(now + Duration::from_secs(7200)));
    }
}
