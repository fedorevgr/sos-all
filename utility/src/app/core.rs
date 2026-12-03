use super::config_watch::ConfigWatcher;
use super::time_sync::TimeSyncPolicy;
use crate::config::Config;
use crate::device::{DeviceError, KeyboardDevice};
use crate::protocol::SyncTimeCommand;
use crate::render::{FontError, PageManager};
use chrono::Local;
use log::{error, info};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use thiserror::Error;
use tokio::time::{MissedTickBehavior, interval, interval_at};

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Device error: {0}")]
    Device(#[from] DeviceError),
    #[error("Font error: {0}")]
    Font(#[from] FontError),
}

pub struct UtilityApp {
    watcher: ConfigWatcher,
    time_sync: TimeSyncPolicy,
    keyboard: KeyboardDevice,
    page_manager: PageManager,
    update_interval: Duration,
}

impl UtilityApp {
    pub fn new(config: Config, config_path: PathBuf) -> Result<Self, AppError> {
        let keyboard = crate::device::open(&config.device)?;
        Self::with_device(config, config_path, keyboard)
    }

    pub fn with_device(
        config: Config,
        config_path: PathBuf,
        keyboard: KeyboardDevice,
    ) -> Result<Self, AppError> {
        let watcher = ConfigWatcher::new(config_path);
        let time_sync = TimeSyncPolicy::new(&config.time_sync, Instant::now());
        let page_manager = PageManager::from_config(&config.display)?;
        let update_interval = Duration::from_secs(config.display.update_interval_sec.max(1));

        Ok(Self {
            watcher,
            time_sync,
            keyboard,
            page_manager,
            update_interval,
        })
    }

    pub fn keyboard(&self) -> &KeyboardDevice {
        &self.keyboard
    }

    pub fn page_manager(&self) -> &PageManager {
        &self.page_manager
    }

    pub fn time_sync(&self) -> &TimeSyncPolicy {
        &self.time_sync
    }

    pub fn watcher(&self) -> &ConfigWatcher {
        &self.watcher
    }

    pub fn update_interval(&self) -> Duration {
        self.update_interval
    }

    pub async fn run(mut self) -> Result<(), AppError> {
        info!("Starting ajazz-utility core orchestrator...");

        let mut current_interval = self.update_interval;
        let mut tick_timer = interval(current_interval);
        tick_timer.set_missed_tick_behavior(MissedTickBehavior::Delay);

        let mut watch_timer = interval(Duration::from_secs(1));
        watch_timer.set_missed_tick_behavior(MissedTickBehavior::Delay);
        watch_timer.tick().await;

        loop {
            tokio::select! {
                _ = tick_timer.tick() => {
                    if let Err(e) = self.dispatch_tick() {
                        error!("Error during utility tick: {e}");
                    }
                }
                _ = watch_timer.tick() => {
                    if let Some(cfg) = self.watcher.poll() {
                        self.apply(cfg);
                        if let Err(e) = self.execute_tick() {
                            error!("Error during config reload tick: {e}");
                        }
                        current_interval = self.update_interval;
                        tick_timer = interval_at(
                            tokio::time::Instant::now() + current_interval,
                            current_interval,
                        );
                        tick_timer.set_missed_tick_behavior(MissedTickBehavior::Delay);
                        continue;
                    }
                }
            }

            if self.update_interval != current_interval {
                info!(
                    "Update interval changed from {:?} to {:?}; updating tick timer",
                    current_interval, self.update_interval
                );
                current_interval = self.update_interval;
                tick_timer = interval_at(
                    tokio::time::Instant::now() + current_interval,
                    current_interval,
                );
                tick_timer.set_missed_tick_behavior(MissedTickBehavior::Delay);
            }
        }
    }

    pub fn dispatch_tick(&mut self) -> Result<(), AppError> {
        if let Some(cfg) = self.watcher.poll() {
            self.apply(cfg);
        }

        self.execute_tick()
    }

    fn execute_tick(&mut self) -> Result<(), AppError> {
        let now = Instant::now();
        if self.time_sync.due(now) {
            let mut cmd = SyncTimeCommand::new(Local::now());
            self.keyboard.execute(&mut cmd)?;
            self.time_sync.mark(now);
        }

        if let Some(mut cmd) = self.page_manager.tick_command() {
            self.keyboard.execute(cmd.as_mut())?;
        }

        Ok(())
    }

    fn apply(&mut self, config: Config) {
        self.time_sync.reconfigure(&config.time_sync);
        self.page_manager.update_config(&config.display);
        self.update_interval = Duration::from_secs(config.display.update_interval_sec.max(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{HeadlessWriter, ProcfsTelemetryClient};

    fn test_app() -> UtilityApp {
        let mut cfg = Config::default();
        cfg.device.headless = true;
        cfg.device.output_image = None;
        UtilityApp::new(cfg, PathBuf::from("config.toml")).unwrap()
    }

    #[test]
    fn test_tick_runs_cleanly() {
        let mut app = test_app();
        assert!(app.dispatch_tick().is_ok());
    }

    #[test]
    fn test_with_device_and_time_sync_seeding() {
        let mut cfg = Config::default();
        cfg.time_sync.on_startup = false;
        let writer = HeadlessWriter::default();
        let keyboard = KeyboardDevice::new(Box::new(ProcfsTelemetryClient), Box::new(writer));
        let app = UtilityApp::with_device(cfg, PathBuf::from("config.toml"), keyboard).unwrap();
        assert!(app.time_sync().last_sync().is_some());
    }

    #[test]
    fn test_time_sync_on_startup_not_seeded_until_sync() {
        let mut cfg = Config::default();
        cfg.time_sync.on_startup = true;
        let writer = HeadlessWriter::default();
        let keyboard = KeyboardDevice::new(Box::new(ProcfsTelemetryClient), Box::new(writer));
        let mut app = UtilityApp::with_device(cfg, PathBuf::from("config.toml"), keyboard).unwrap();
        assert!(app.time_sync().last_sync().is_none());
        assert!(app.dispatch_tick().is_ok());
        assert!(app.time_sync().last_sync().is_some());
    }

    #[test]
    fn test_hot_reload_current_page_updates_active_page() {
        let unique_name = format!(
            "test_core_reload_{}.toml",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let config_file = std::env::temp_dir().join(unique_name);
        std::fs::write(&config_file, "[display]\ncurrent_page = \"dashboard\"\n").unwrap();

        let cfg = Config::load_from_file(&config_file).unwrap();
        let writer = HeadlessWriter::default();
        let keyboard = KeyboardDevice::new(Box::new(ProcfsTelemetryClient), Box::new(writer));
        let mut app = UtilityApp::with_device(cfg, config_file.clone(), keyboard).unwrap();

        assert_eq!(app.page_manager().current().unwrap().id, "dashboard");
        app.dispatch_tick().unwrap();

        std::thread::sleep(Duration::from_millis(15));
        std::fs::write(&config_file, "[display]\ncurrent_page = \"tasks\"\n").unwrap();

        app.dispatch_tick().unwrap();
        assert_eq!(app.page_manager().current().unwrap().id, "tasks");

        std::thread::sleep(Duration::from_millis(15));
        std::fs::write(&config_file, "[display]\ncurrent_page = \"default\"\n").unwrap();

        app.dispatch_tick().unwrap();
        assert!(app.page_manager().is_default_clock());
        assert!(app.page_manager().current().is_none());

        let _ = std::fs::remove_file(config_file);
    }
}
