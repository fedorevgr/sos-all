use crate::config::{PageConfig, ThemeConfig};
use crate::graphics::DisplayFramebuffer;
use crate::protocol::c_abi::AjazzTelemetry;
use ab_glyph::{Font, PxScale};

#[derive(Clone, Debug)]
pub struct Page {
    pub id: String,
    pub name: String,
    pub enabled: bool,
}

impl Page {
    pub fn from_config(cfg: &PageConfig) -> Self {
        Self {
            id: cfg.id.clone(),
            name: cfg.name.clone(),
            enabled: cfg.enabled,
        }
    }

    pub fn render<F: Font>(
        &self,
        tel: &AjazzTelemetry,
        font: &F,
        target: &mut DisplayFramebuffer,
        theme: &ThemeConfig,
    ) {
        let scale_title = PxScale::from(15.0);
        let scale_body = PxScale::from(13.0);

        // Copy packed struct fields to avoid unaligned reference UB
        let procs_running = tel.procs_running;
        let procs_blocked = tel.procs_blocked;
        let procs_zombie = tel.procs_zombie;
        let procs_total = tel.procs_total;
        let uptime_secs = tel.uptime_secs;
        let mem_total_kb = tel.mem_total_kb;
        let mem_available_kb = tel.mem_available_kb;

        match self.id.as_str() {
            "tasks" => {
                target.draw_text(&self.name, 8, 6, scale_title, font, theme.accent_rgb);

                let line1 = format!("Run: {}", procs_running);
                target.draw_text(&line1, 8, 30, scale_body, font, theme.text_primary_rgb);

                let line2 = format!("Blk: {}", procs_blocked);
                let color_blocked = if procs_blocked > 0 {
                    theme.warning_rgb
                } else {
                    theme.text_primary_rgb
                };
                target.draw_text(&line2, 8, 54, scale_body, font, color_blocked);

                let line3 = format!("Zmb: {}", procs_zombie);
                let color_zombie = if procs_zombie > 0 {
                    theme.critical_rgb
                } else {
                    theme.text_primary_rgb
                };
                target.draw_text(&line3, 84, 30, scale_body, font, color_zombie);

                let line4 = format!("Tot: {}", procs_total);
                target.draw_text(&line4, 84, 54, scale_body, font, theme.text_primary_rgb);
            }
            _ => {
                target.draw_text(&self.name, 8, 6, scale_title, font, theme.accent_rgb);

                let total_mem_mb = mem_total_kb / 1024;
                let free_mem_mb = mem_available_kb / 1024;
                let used_mem_mb = total_mem_mb.saturating_sub(free_mem_mb);

                let hours = uptime_secs / 3600;
                let mins = (uptime_secs % 3600) / 60;
                let line_up = format!("Up: {:02}h {:02}m", hours, mins);
                target.draw_text(&line_up, 8, 28, scale_body, font, theme.text_primary_rgb);

                let line_mem = format!("Mem: {}/{}M", used_mem_mb, total_mem_mb);
                target.draw_text(&line_mem, 8, 48, scale_body, font, theme.text_primary_rgb);

                let line_tasks = format!("Tasks: {} ({}R)", procs_total, procs_running);
                target.draw_text(&line_tasks, 8, 68, scale_body, font, theme.text_primary_rgb);
            }
        }
    }
}

pub struct PageManager {
    pages: Vec<Page>,
    active_idx: usize,
}

impl PageManager {
    pub fn from_configs(configs: &[PageConfig]) -> Self {
        let pages: Vec<Page> = configs
            .iter()
            .filter(|c| c.enabled)
            .map(Page::from_config)
            .collect();

        Self {
            pages,
            active_idx: 0,
        }
    }

    pub fn current_page(&self) -> Option<&Page> {
        self.pages.get(self.active_idx)
    }

    pub fn switch_to(&mut self, id: &str) -> bool {
        if let Some(idx) = self.pages.iter().position(|p| p.id == id) {
            self.active_idx = idx;
            true
        } else {
            false
        }
    }

    pub fn next_page(&mut self) {
        if !self.pages.is_empty() {
            self.active_idx = (self.active_idx + 1) % self.pages.len();
        }
    }

    pub fn prev_page(&mut self) {
        if !self.pages.is_empty() {
            self.active_idx = if self.active_idx == 0 {
                self.pages.len() - 1
            } else {
                self.active_idx - 1
            };
        }
    }
}
