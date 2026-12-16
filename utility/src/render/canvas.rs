use crate::config::ThemeConfig;
use crate::protocol::Rgb565Frame;
use crate::protocol::abi::{DISPLAY_HEIGHT, DISPLAY_WIDTH};
use ab_glyph::{FontArc, PxScale};
use image::{Rgb, RgbImage};
use imageproc::drawing::draw_text_mut;

const TITLE_X: i32 = 8;
const TITLE_Y: i32 = 6;
const TITLE_PX: f32 = 15.0;
const BODY_PX: f32 = 13.0;
const COMPACT_PX: f32 = 11.0;

const GRID_COL_OFFSET: i32 = 8;
const GRID_COL_WIDTH: i32 = 76;
const GRID_ROW_OFFSET: i32 = 28;
const GRID_ROW_HEIGHT: i32 = 22;

/// Off-screen RGB888 surface, panel-sized. Drawing only -- the wire format
/// lives in [`Rgb565Frame`].
pub struct Canvas(RgbImage);

impl Canvas {
    pub fn new() -> Self {
        Self(RgbImage::new(DISPLAY_WIDTH, DISPLAY_HEIGHT))
    }

    pub fn clear(&mut self, rgb: [u8; 3]) {
        self.0.pixels_mut().for_each(|p| *p = Rgb(rgb));
    }

    pub fn to_frame(&self) -> Rgb565Frame {
        Rgb565Frame::from_pixels(self.0.pixels().map(|p| p.0))
    }
}

impl Default for Canvas {
    fn default() -> Self {
        Self::new()
    }
}

/// What a value *means*; the theme decides what it looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Primary,
    Accent,
    Warning,
    Critical,
}

impl Tone {
    /// `self` when the condition holds, plain [`Tone::Primary`] otherwise.
    pub fn when(self, alert: bool) -> Tone {
        if alert { self } else { Tone::Primary }
    }
}

/// The drawing API a view gets. Hides fonts, glyph scales and palette fields.
pub struct Painter<'a> {
    canvas: &'a mut Canvas,
    font: &'a FontArc,
    theme: &'a ThemeConfig,
}

impl<'a> Painter<'a> {
    pub fn new(canvas: &'a mut Canvas, font: &'a FontArc, theme: &'a ThemeConfig) -> Self {
        Self {
            canvas,
            font,
            theme,
        }
    }

    pub fn title(&mut self, text: &str) {
        self.draw(TITLE_X, TITLE_Y, text, TITLE_PX, Tone::Accent);
    }

    pub fn cell(&mut self, col: u8, row: u8, text: &str, tone: Tone) {
        let x = GRID_COL_OFFSET + (col as i32) * GRID_COL_WIDTH;
        let y = GRID_ROW_OFFSET + (row as i32) * GRID_ROW_HEIGHT;
        self.draw(x, y, text, BODY_PX, tone);
    }

    pub fn text(&mut self, x: i32, y: i32, text: &str, tone: Tone) {
        self.draw(x, y, text, BODY_PX, tone);
    }

    pub fn compact_text(&mut self, x: i32, y: i32, text: &str, tone: Tone) {
        self.draw(x, y, text, COMPACT_PX, tone);
    }

    fn draw(&mut self, x: i32, y: i32, text: &str, px: f32, tone: Tone) {
        let color = Rgb(self.color(tone));
        draw_text_mut(
            &mut self.canvas.0,
            color,
            x,
            y,
            PxScale::from(px),
            self.font,
            text,
        );
    }

    fn color(&self, tone: Tone) -> [u8; 3] {
        match tone {
            Tone::Primary => self.theme.text_primary_rgb,
            Tone::Accent => self.theme.accent_rgb,
            Tone::Warning => self.theme.warning_rgb,
            Tone::Critical => self.theme.critical_rgb,
        }
    }
}
