use crate::config::Config;
use crate::core::dispatcher::{CommandDispatcher, CoreError};
use crate::core::events::{ConfigUpdateEvent, ConfigUpdateInterface, CoreContext};
use crate::pages::PageManager;
use crate::protocol::device::KeyboardDevice;
use crate::protocol::telemetry::{
    CharDeviceTelemetryClient, ProcfsTelemetryClient, TelemetryClient,
};
use ab_glyph::FontArc;
use log::{error, info, warn};
use std::time::Instant;
use tokio::sync::mpsc;
use tokio::time::{Duration, interval};

pub struct Core {
    config: Config,
    keyboard: KeyboardDevice,
    dispatcher: CommandDispatcher,
    update_sources: Vec<Box<dyn ConfigUpdateInterface>>,
    event_tx: mpsc::Sender<Box<dyn ConfigUpdateEvent>>,
    event_rx: mpsc::Receiver<Box<dyn ConfigUpdateEvent>>,
    start_time: Instant,
    paused: bool,
}

impl Core {
    pub fn new(config: Config) -> Result<Self, CoreError> {
        let (event_tx, event_rx) = mpsc::channel(64);

        let telemetry: Box<dyn TelemetryClient> = if config.daemon.debug_telemetry {
            info!("Using debug ProcfsTelemetryClient");
            Box::new(ProcfsTelemetryClient::new())
        } else {
            match CharDeviceTelemetryClient::open(&config.daemon.device_path) {
                Ok(client) => {
                    info!(
                        "Opened telemetry device: {}",
                        config.daemon.device_path.display()
                    );
                    Box::new(client)
                }
                Err(e) => {
                    warn!(
                        "Failed to open {}: {}. Falling back to ProcfsTelemetryClient",
                        config.daemon.device_path.display(),
                        e
                    );
                    Box::new(ProcfsTelemetryClient::new())
                }
            }
        };

        let keyboard = if config.daemon.debug_graphics {
            info!("Using debug graphics output (headless)");
            KeyboardDevice::new_debug_graphics(&config)
        } else {
            match KeyboardDevice::new_chardev(&config) {
                Ok(dev) => {
                    info!(
                        "Opened display device: {}",
                        config.daemon.device_path.display()
                    );
                    dev
                }
                Err(e) => {
                    warn!(
                        "Failed to open {} for writing: {}. Falling back to debug graphics",
                        config.daemon.device_path.display(),
                        e
                    );
                    KeyboardDevice::new_debug_graphics(&config)
                }
            }
        };

        let font_path = &config.theme.font_path;
        let font = if font_path.exists() {
            let font_bytes = std::fs::read(font_path).map_err(|e| {
                CoreError::Font(format!(
                    "Failed to read font {}: {}",
                    font_path.display(),
                    e
                ))
            })?;
            FontArc::try_from_vec(font_bytes).map_err(|e| {
                CoreError::Font(format!("Invalid font {}: {}", font_path.display(), e))
            })?
        } else {
            let fallback_bytes = include_bytes!("../../assets/font.ttf"); // TODO better way
            FontArc::try_from_slice(fallback_bytes)
                .map_err(|e| CoreError::Font(format!("Invalid embedded fallback font: {}", e)))?
        };

        let page_manager = PageManager::from_configs(&config.pages);
        let dispatcher = CommandDispatcher::new(telemetry, page_manager, font);

        Ok(Self {
            config,
            keyboard,
            dispatcher,
            update_sources: Vec::new(),
            event_tx,
            event_rx,
            start_time: Instant::now(),
            paused: false,
        })
    }

    pub fn register_update_source(&mut self, source: Box<dyn ConfigUpdateInterface>) {
        self.update_sources.push(source);
    }

    pub async fn run(mut self) -> Result<(), CoreError> {
        info!("Starting ajazz-daemon core orchestrator...");

        for source in &mut self.update_sources {
            info!("Initializing update source: {}", source.name());
            if let Err(e) = source.start(self.event_tx.clone()) {
                warn!("Failed to start update source {}: {}", source.name(), e);
            }
        }

        let update_sec = self.config.daemon.update_interval_sec.max(1);
        let mut tick_timer = interval(Duration::from_secs(update_sec));

        let _ = self.dispatch_tick();

        loop {
            tokio::select! {
                _ = tick_timer.tick() => {
                    if !self.paused {
                        if let Err(e) = self.dispatch_tick() {
                            error!("Error during daemon tick: {}", e);
                        }
                    }
                }
                Some(event) = self.event_rx.recv() => {
                    self.handle_update_event(event);
                }
                else => break,
            }
        }

        info!("Daemon orchestrator shut down.");
        Ok(())
    }

    fn dispatch_tick(&mut self) -> Result<(), CoreError> {
        self.dispatcher.dispatch(&self.config, &mut self.keyboard)
    }

    fn handle_update_event(&mut self, mut ev: Box<dyn ConfigUpdateEvent>) {
        if ev.has_update() {
            let new_config = ev.get_new_config(&self.config);
            info!("Applying new configuration in core...");
            self.config = new_config;
        }

        let mut request_tick = false;
        let mut ctx = CoreContext {
            page_manager: self.dispatcher.page_manager_mut(),
            keyboard: &mut self.keyboard,
            paused: &mut self.paused,
            start_time: self.start_time,
            request_tick: &mut request_tick,
        };

        if let Err(e) = ev.execute(&mut ctx) {
            error!("Error executing update event: {}", e);
        }

        if request_tick && !self.paused {
            let _ = self.dispatch_tick();
        }
    }
}
