use super::views::{View, view_for};
use super::{FontError, Renderer, load_font};
use crate::config::{DisplayConfig, PageConfig};
use crate::device::{DeviceError, KeyboardDevice};
use crate::protocol::{DeviceCommand, PutFrameCommand, Rgb565Frame, SyncTimeCommand};
use crate::telemetry::Telemetry;
use chrono::Local;
use log::warn;

/// Reserved page identifier that returns the keyboard display to its built-in
/// no-image RTC clock state.
pub const DEFAULT_CLOCK_PAGE_ID: &str = "default";

pub struct Page {
    pub id: String,
    pub name: String,
    view: Box<dyn View>,
}

impl Page {
    fn from_config(cfg: &PageConfig) -> Option<Self> {
        let view = view_for(&cfg.id)?;
        Some(Self {
            id: cfg.id.clone(),
            name: cfg.name.clone(),
            view,
        })
    }

    pub fn view(&self) -> &dyn View {
        &*self.view
    }
}

/// Command that grabs both the device's read role (`TelemetryClient`) and
/// write role (`Writer`) to render a [`Page`] onto the keyboard screen.
pub struct RenderPageCommand<'a> {
    renderer: &'a mut Renderer,
    page: &'a Page,
}

impl<'a> RenderPageCommand<'a> {
    pub fn new(renderer: &'a mut Renderer, page: &'a Page) -> Self {
        Self { renderer, page }
    }
}

impl DeviceCommand for RenderPageCommand<'_> {
    fn name(&self) -> &'static str {
        "RenderPage"
    }

    fn execute(&mut self, device: &mut KeyboardDevice) -> Result<(), DeviceError> {
        let tel = device.telemetry_mut().read()?;
        let frame = self.renderer.render(self.page, &tel);
        PutFrameCommand::new(&frame).execute(device)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveMode {
    DefaultClock { sync_pending: bool },
    Page(usize),
}

/// The enabled pages in config order, plus the active mode on screen.
pub struct PageManager {
    pages: Vec<Page>,
    mode: ActiveMode,
    renderer: Renderer,
}

impl PageManager {
    pub fn from_config(config: &DisplayConfig) -> Result<Self, FontError> {
        let font = load_font(config.theme.font_path.as_deref())?;
        let renderer = Renderer::new(font, config.theme.clone());
        let pages = Self::load_pages(&config.pages);
        let initial_mode = if pages.is_empty() {
            ActiveMode::DefaultClock { sync_pending: true }
        } else {
            ActiveMode::Page(0)
        };
        let mut manager = Self {
            pages,
            mode: initial_mode,
            renderer,
        };
        if !manager.switch_to(&config.current_page) {
            warn!(
                "Configured current_page '{}' not found among enabled pages",
                config.current_page
            );
            manager.mode = initial_mode;
        }
        Ok(manager)
    }

    /// Returns `true` when the active mode is the built-in `"default"` clock screen.
    pub fn is_default_clock(&self) -> bool {
        matches!(self.mode, ActiveMode::DefaultClock { .. })
    }

    /// Returns the currently active telemetry page, or `None` when in `"default"` clock mode.
    pub fn current(&self) -> Option<&Page> {
        match self.mode {
            ActiveMode::Page(idx) => self.pages.get(idx),
            ActiveMode::DefaultClock { .. } => None,
        }
    }

    pub fn switch_to(&mut self, id: &str) -> bool {
        if id == DEFAULT_CLOCK_PAGE_ID {
            if !self.is_default_clock() {
                self.mode = ActiveMode::DefaultClock { sync_pending: true };
            }
            return true;
        }

        match self.pages.iter().position(|p| p.id == id) {
            Some(idx) => {
                self.mode = ActiveMode::Page(idx);
                true
            }
            None => false,
        }
    }

    pub fn update_config(&mut self, config: &DisplayConfig) {
        self.renderer.set_theme(config.theme.clone());
        let was_default = self.is_default_clock();
        let previous_id = self.current().map(|p| p.id.clone());
        self.pages = Self::load_pages(&config.pages);

        if config.current_page == DEFAULT_CLOCK_PAGE_ID {
            if !was_default {
                self.mode = ActiveMode::DefaultClock { sync_pending: true };
            }
            return;
        }

        if !self.switch_to(&config.current_page) {
            warn!(
                "Configured current_page '{}' not found among enabled pages",
                config.current_page
            );
            if was_default {
                self.mode = ActiveMode::DefaultClock {
                    sync_pending: false,
                };
            } else if !previous_id.is_some_and(|id| self.switch_to(&id)) {
                self.mode = if self.pages.is_empty() {
                    ActiveMode::DefaultClock { sync_pending: true }
                } else {
                    ActiveMode::Page(0)
                };
            }
        }
    }

    /// Produces the [`DeviceCommand`] for the current tick, if any.
    ///
    /// - In `"default"` clock mode, emits a single [`SyncTimeCommand`] when entering
    ///   the mode (returning the keyboard to its built-in RTC screen), and `None` on
    ///   subsequent ticks so no frames overwrite the clock.
    /// - In a telemetry page mode, emits a [`RenderPageCommand`] that reads telemetry
    ///   and writes the rendered RGB565 frame.
    pub fn tick_command(&mut self) -> Option<Box<dyn DeviceCommand + '_>> {
        match &mut self.mode {
            ActiveMode::DefaultClock { sync_pending } => {
                if *sync_pending {
                    *sync_pending = false;
                    Some(Box::new(SyncTimeCommand::new(Local::now())))
                } else {
                    None
                }
            }
            ActiveMode::Page(idx) => {
                let page = self.pages.get(*idx)?;
                Some(Box::new(RenderPageCommand::new(&mut self.renderer, page)))
            }
        }
    }

    pub fn render(&mut self, tel: &Telemetry) -> Option<Rgb565Frame> {
        let idx = match self.mode {
            ActiveMode::Page(idx) => idx,
            ActiveMode::DefaultClock { .. } => return None,
        };
        let page = self.pages.get(idx)?;
        Some(self.renderer.render(page, tel))
    }

    pub fn render_with_elapsed(
        &mut self,
        tel: &Telemetry,
        elapsed: std::time::Duration,
    ) -> Option<Rgb565Frame> {
        let idx = match self.mode {
            ActiveMode::Page(idx) => idx,
            ActiveMode::DefaultClock { .. } => return None,
        };
        let page = self.pages.get(idx)?;
        Some(self.renderer.render_with_elapsed(page, tel, elapsed))
    }

    fn load_pages(configs: &[PageConfig]) -> Vec<Page> {
        configs
            .iter()
            .filter(|c| c.enabled && c.id != DEFAULT_CLOCK_PAGE_ID)
            .filter_map(|c| match Page::from_config(c) {
                Some(p) => Some(p),
                None => {
                    warn!("Unknown page id '{}' in configuration, skipping", c.id);
                    None
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::DisplayConfig;

    #[test]
    fn honours_current_page_and_switch_to() {
        let cfg = DisplayConfig {
            current_page: "tasks".to_string(),
            ..Default::default()
        };
        let mut pm = PageManager::from_config(&cfg).unwrap();
        assert_eq!(pm.current().unwrap().id, "tasks");
        assert!(pm.switch_to("dashboard"));
        assert_eq!(pm.current().unwrap().id, "dashboard");
        assert!(!pm.switch_to("nonexistent"));
        assert_eq!(pm.current().unwrap().id, "dashboard");
    }

    #[test]
    fn default_clock_mode_emits_sync_once_then_idle() {
        let cfg = DisplayConfig {
            current_page: "default".to_string(),
            ..Default::default()
        };
        let mut pm = PageManager::from_config(&cfg).unwrap();
        assert!(pm.is_default_clock());
        assert!(pm.current().is_none());

        let first_cmd = pm.tick_command();
        assert!(first_cmd.is_some());
        assert_eq!(first_cmd.unwrap().name(), "SyncTime");

        assert!(pm.tick_command().is_none());
    }

    #[test]
    fn hot_reload_switches_between_page_and_default_clock() {
        let mut cfg = DisplayConfig {
            current_page: "dashboard".to_string(),
            ..Default::default()
        };
        let mut pm = PageManager::from_config(&cfg).unwrap();
        assert_eq!(pm.current().unwrap().id, "dashboard");
        assert_eq!(pm.tick_command().unwrap().name(), "RenderPage");

        cfg.current_page = "default".to_string();
        pm.update_config(&cfg);
        assert!(pm.is_default_clock());
        assert_eq!(pm.tick_command().unwrap().name(), "SyncTime");
        assert!(pm.tick_command().is_none());

        cfg.current_page = "tasks".to_string();
        pm.update_config(&cfg);
        assert!(!pm.is_default_clock());
        assert_eq!(pm.current().unwrap().id, "tasks");
        assert_eq!(pm.tick_command().unwrap().name(), "RenderPage");
    }

    #[test]
    fn renders_current_page_and_updates_config() {
        let mut cfg = DisplayConfig {
            current_page: "dashboard".to_string(),
            ..Default::default()
        };
        let mut pm = PageManager::from_config(&cfg).unwrap();
        assert_eq!(pm.current().unwrap().id, "dashboard");
        let frame = pm.render(&Telemetry::default());
        assert!(frame.is_some());

        cfg.current_page = "tasks".to_string();
        cfg.theme.background_rgb = [0, 255, 0];
        pm.update_config(&cfg);
        assert_eq!(pm.current().unwrap().id, "tasks");
    }

    #[test]
    fn test_page_manager_shrinking_pages_fallback() {
        let mut cfg = DisplayConfig {
            current_page: "tasks".to_string(),
            ..Default::default()
        };
        let mut pm = PageManager::from_config(&cfg).unwrap();
        assert_eq!(pm.current().unwrap().id, "tasks");

        // Shrink pages to only "dashboard" and set current_page to a non-existent page
        cfg.pages.retain(|p| p.id == "dashboard");
        cfg.current_page = "non_existent".to_string();
        pm.update_config(&cfg);

        // Fallback should select index 0 ("dashboard") without panic
        assert_eq!(pm.current().unwrap().id, "dashboard");
    }

    #[test]
    fn test_skips_unknown_page_id() {
        let mut cfg = DisplayConfig::default();
        cfg.pages.push(PageConfig {
            id: "unknown_page_xyz".to_string(),
            name: "Unknown".to_string(),
            enabled: true,
        });
        let pm = PageManager::from_config(&cfg).unwrap();
        assert_eq!(pm.pages.len(), 4);
    }
}
