//! Input diagnostics in, [`Rgb565Frame`] out, plus mode commands for [`PageManager`].

mod canvas;
mod pages;
mod views;

pub use canvas::Canvas;
pub use pages::{DEFAULT_CLOCK_PAGE_ID, Page, PageManager, RenderPageCommand};

use crate::config::ThemeConfig;
use crate::diag::{InputDiag, InputDiagRates};
use crate::protocol::Rgb565Frame;
use ab_glyph::FontArc;
use canvas::Painter;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use thiserror::Error;

static EMBEDDED_FONT: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/font.ttf"));

#[derive(Debug, Error)]
pub enum FontError {
    #[error("cannot read font {0}: {1}")]
    Io(PathBuf, std::io::Error),
    #[error("invalid font {0}: {1}")]
    Invalid(String, ab_glyph::InvalidFont),
}

pub fn load_font(path: Option<&Path>) -> Result<FontArc, FontError> {
    match path {
        None => FontArc::try_from_slice(EMBEDDED_FONT)
            .map_err(|e| FontError::Invalid("<embedded>".into(), e)),
        Some(p) => {
            let bytes = std::fs::read(p).map_err(|e| FontError::Io(p.to_path_buf(), e))?;
            FontArc::try_from_vec(bytes).map_err(|e| FontError::Invalid(p.display().to_string(), e))
        }
    }
}

pub struct Renderer {
    font: FontArc,
    theme: ThemeConfig,
    canvas: Canvas,
    prev_sample: Option<(InputDiag, Instant)>,
}

impl Renderer {
    pub fn new(font: FontArc, theme: ThemeConfig) -> Self {
        Self {
            font,
            theme,
            canvas: Canvas::new(),
            prev_sample: None,
        }
    }

    pub fn set_theme(&mut self, theme: ThemeConfig) {
        if theme.font_path != self.theme.font_path {
            match load_font(theme.font_path.as_deref()) {
                Ok(font) => self.font = font,
                Err(e) => log::warn!("keeping previous font: {e}"),
            }
        }
        self.theme = theme;
    }

    pub fn render(&mut self, page: &Page, diag: &InputDiag) -> Rgb565Frame {
        let now = Instant::now();
        let rates = match self.prev_sample {
            Some((ref prev, prev_at)) => {
                InputDiagRates::from_samples(prev, diag, now.saturating_duration_since(prev_at))
            }
            None => InputDiagRates::default(),
        };
        self.prev_sample = Some((*diag, now));
        self.render_with_rates(page, diag, &rates)
    }

    pub fn render_with_elapsed(
        &mut self,
        page: &Page,
        diag: &InputDiag,
        elapsed: Duration,
    ) -> Rgb565Frame {
        let rates = match self.prev_sample {
            Some((ref prev, _)) => InputDiagRates::from_samples(prev, diag, elapsed),
            None => InputDiagRates::default(),
        };
        self.prev_sample = Some((*diag, Instant::now()));
        self.render_with_rates(page, diag, &rates)
    }

    fn render_with_rates(
        &mut self,
        page: &Page,
        diag: &InputDiag,
        rates: &InputDiagRates,
    ) -> Rgb565Frame {
        self.canvas.clear(self.theme.background_rgb);
        let mut painter = Painter::new(&mut self.canvas, &self.font, &self.theme);
        painter.title(&page.name);
        page.view().draw(&mut painter, diag, rates);
        self.canvas.to_frame()
    }
}
