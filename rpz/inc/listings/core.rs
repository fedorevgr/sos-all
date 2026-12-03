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
