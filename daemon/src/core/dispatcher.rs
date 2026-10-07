use crate::config::Config;
use crate::graphics::DisplayFramebuffer;
use crate::pages::PageManager;
use crate::protocol::command::{PutFrameCommand, SyncTimeCommand};
use crate::protocol::device::{KeyboardDevice, KeyboardError};
use crate::protocol::telemetry::{TelemetryClient, TelemetryError};
use ab_glyph::FontArc;
use std::time::Duration;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("Telemetry error: {0}")]
    Telemetry(#[from] TelemetryError),
    #[error("Keyboard device error: {0}")]
    Keyboard(#[from] KeyboardError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Font error: {0}")]
    Font(String),
}

pub struct CommandDispatcher {
    telemetry: Box<dyn TelemetryClient>,
    page_manager: PageManager,
    framebuffer: DisplayFramebuffer,
    font: FontArc,
}

impl CommandDispatcher {
    pub fn new(
        telemetry: Box<dyn TelemetryClient>,
        page_manager: PageManager,
        font: FontArc,
    ) -> Self {
        Self {
            telemetry,
            page_manager,
            framebuffer: DisplayFramebuffer::new(),
            font,
        }
    }

    pub fn dispatch(&mut self, cfg: &Config, kbd: &mut KeyboardDevice) -> Result<(), CoreError> {
        // 1. Check RTC time synchronization status via kbd.get_state()
        let state = kbd.get_state();
        let need_time_sync = match state.last_time_sync {
            None => cfg.daemon.time_sync_on_startup,
            Some(last) => {
                last.elapsed() >= Duration::from_secs(cfg.daemon.time_sync_interval_hours * 3600)
            }
        };

        if need_time_sync {
            let time_cmd = SyncTimeCommand::now();
            kbd.sync(&time_cmd)?;
        }

        // 2. Fetch fresh kernel telemetry
        let tel = self.telemetry.read_telemetry()?;

        // 3. Render current active page to image framebuffer
        if let Some(page) = self.page_manager.current_page() {
            self.framebuffer.clear(cfg.theme.background_rgb);
            page.render(&tel, &self.font, &mut self.framebuffer, &cfg.theme);

            // 4. Dispatch framebuffer to keyboard device
            let frame_cmd = PutFrameCommand::new(&self.framebuffer);
            kbd.sync(&frame_cmd)?;
        }

        Ok(())
    }

    pub fn page_manager(&self) -> &PageManager {
        &self.page_manager
    }

    pub fn page_manager_mut(&mut self) -> &mut PageManager {
        &mut self.page_manager
    }
}
