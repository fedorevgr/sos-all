use super::views::{View, view_for};
use super::{FontError, Renderer, load_font};
use crate::config::{DisplayConfig, PageConfig};
use crate::protocol::Rgb565Frame;
use crate::telemetry::Telemetry;
use log::warn;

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

/// The enabled pages in config order, plus which one is active on screen.
pub struct PageManager {
    pages: Vec<Page>,
    active: usize,
    renderer: Renderer,
}

impl PageManager {
    pub fn from_config(config: &DisplayConfig) -> Result<Self, FontError> {
        let font = load_font(config.theme.font_path.as_deref())?;
        let renderer = Renderer::new(font, config.theme.clone());
        let pages = Self::load_pages(&config.pages);
        let mut manager = Self {
            pages,
            active: 0,
            renderer,
        };
        if !manager.switch_to(&config.current_page) {
            manager.active = 0;
        }
        Ok(manager)
    }

    pub fn current(&self) -> Option<&Page> {
        self.pages.get(self.active)
    }

    pub fn switch_to(&mut self, id: &str) -> bool {
        match self.pages.iter().position(|p| p.id == id) {
            Some(idx) => {
                self.active = idx;
                true
            }
            None => false,
        }
    }

    pub fn update_config(&mut self, config: &DisplayConfig) {
        self.renderer.set_theme(config.theme.clone());
        let previous_id = self.current().map(|p| p.id.clone());
        self.pages = Self::load_pages(&config.pages);
        if !self.switch_to(&config.current_page) {
            warn!(
                "Configured current_page '{}' not found among enabled pages",
                config.current_page
            );
            if !previous_id.is_some_and(|id| self.switch_to(&id)) {
                self.active = 0;
            }
        }
    }

    pub fn render(&mut self, tel: &Telemetry) -> Option<Rgb565Frame> {
        let page = self.pages.get(self.active)?;
        Some(self.renderer.render(page, tel))
    }

    fn load_pages(configs: &[PageConfig]) -> Vec<Page> {
        configs
            .iter()
            .filter(|c| c.enabled)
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
        assert_eq!(pm.pages.len(), 3);
    }
}
