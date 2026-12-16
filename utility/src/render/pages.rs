use super::views::{View, view_for};
use super::{FontError, Renderer, load_font};
use crate::config::{DisplayConfig, PageConfig};
use crate::device::{DeviceError, KeyboardDevice};
use crate::diag::InputDiag;
use crate::protocol::{DeviceCommand, PutFrameCommand, Rgb565Frame, SyncTimeCommand};
use chrono::Local;
use log::warn;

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
        let diag = device.diag_mut().read()?;
        let frame = self.renderer.render(self.page, &diag);
        PutFrameCommand::new(&frame).execute(device)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveMode {
    DefaultClock { sync_pending: bool },
    Page(usize),
}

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

    pub fn is_default_clock(&self) -> bool {
        matches!(self.mode, ActiveMode::DefaultClock { .. })
    }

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

    pub fn render(&mut self, diag: &InputDiag) -> Option<Rgb565Frame> {
        let idx = match self.mode {
            ActiveMode::Page(idx) => idx,
            ActiveMode::DefaultClock { .. } => return None,
        };
        let page = self.pages.get(idx)?;
        Some(self.renderer.render(page, diag))
    }

    pub fn render_with_elapsed(
        &mut self,
        diag: &InputDiag,
        elapsed: std::time::Duration,
    ) -> Option<Rgb565Frame> {
        let idx = match self.mode {
            ActiveMode::Page(idx) => idx,
            ActiveMode::DefaultClock { .. } => return None,
        };
        let page = self.pages.get(idx)?;
        Some(self.renderer.render_with_elapsed(page, diag, elapsed))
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
            current_page: "keyboard".to_string(),
            ..Default::default()
        };
        let mut pm = PageManager::from_config(&cfg).unwrap();
        assert_eq!(pm.current().unwrap().id, "keyboard");
        assert!(pm.switch_to("waiters"));
        assert_eq!(pm.current().unwrap().id, "waiters");
        assert!(!pm.switch_to("nonexistent"));
        assert_eq!(pm.current().unwrap().id, "waiters");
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
            current_page: "waiters".to_string(),
            ..Default::default()
        };
        let mut pm = PageManager::from_config(&cfg).unwrap();
        assert_eq!(pm.current().unwrap().id, "waiters");
        assert_eq!(pm.tick_command().unwrap().name(), "RenderPage");

        cfg.current_page = "default".to_string();
        pm.update_config(&cfg);
        assert!(pm.is_default_clock());
        assert_eq!(pm.tick_command().unwrap().name(), "SyncTime");
        assert!(pm.tick_command().is_none());

        cfg.current_page = "keyboard".to_string();
        pm.update_config(&cfg);
        assert!(!pm.is_default_clock());
        assert_eq!(pm.current().unwrap().id, "keyboard");
        assert_eq!(pm.tick_command().unwrap().name(), "RenderPage");
    }

    #[test]
    fn renders_waiters_and_overflow_cleanly() {
        let cfg = DisplayConfig {
            current_page: "waiters".to_string(),
            ..Default::default()
        };
        let mut pm = PageManager::from_config(&cfg).unwrap();
        assert!(pm.render(&InputDiag::default()).is_some());

        let mut diag = InputDiag {
            waiters_count: 12,
            wake_lat_avg_us: 210,
            wake_lat_max_us: 640,
            ..Default::default()
        };
        for i in 0..12 {
            diag.waiter_pids[i] = 1000 + i as u32;
        }
        assert!(pm.render(&diag).is_some());
    }

    #[test]
    fn test_page_manager_shrinking_pages_fallback() {
        let mut cfg = DisplayConfig {
            current_page: "keyboard".to_string(),
            ..Default::default()
        };
        let mut pm = PageManager::from_config(&cfg).unwrap();
        assert_eq!(pm.current().unwrap().id, "keyboard");

        cfg.pages.retain(|p| p.id == "waiters");
        cfg.current_page = "non_existent".to_string();
        pm.update_config(&cfg);

        assert_eq!(pm.current().unwrap().id, "waiters");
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
        assert_eq!(pm.pages.len(), 2);
    }
}
