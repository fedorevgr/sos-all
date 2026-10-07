use ab_glyph::{Font, PxScale};
use image::{Rgb, RgbImage, imageops::overlay};
use imageproc::drawing::draw_text_mut;

// TODO: think of a better way
#[derive(Clone, Debug)]
pub struct DisplayFramebuffer {
    canvas: RgbImage,
}

impl Default for DisplayFramebuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl DisplayFramebuffer {
    pub const WIDTH: u32 = 160;
    pub const HEIGHT: u32 = 96;
    pub const PIXELS: usize = (Self::WIDTH * Self::HEIGHT) as usize; // 15360
    pub const FRAME_SIZE: usize = Self::PIXELS * 2; // 30720 bytes

    pub fn new() -> Self {
        Self {
            canvas: RgbImage::from_pixel(Self::WIDTH, Self::HEIGHT, Rgb([0, 0, 0])),
        }
    }

    pub fn with_background(color: [u8; 3]) -> Self {
        Self {
            canvas: RgbImage::from_pixel(Self::WIDTH, Self::HEIGHT, Rgb(color)),
        }
    }

    pub fn clear(&mut self, color: [u8; 3]) {
        for pixel in self.canvas.pixels_mut() {
            *pixel = Rgb(color);
        }
    }

    pub fn canvas(&self) -> &RgbImage {
        &self.canvas
    }

    pub fn canvas_mut(&mut self) -> &mut RgbImage {
        &mut self.canvas
    }

    pub fn draw_text<F: Font>(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        scale: PxScale,
        font: &F,
        color: [u8; 3],
    ) {
        draw_text_mut(&mut self.canvas, Rgb(color), x, y, scale, font, text);
    }

    pub fn overlay_image(&mut self, img: &RgbImage, x: i64, y: i64) {
        overlay(&mut self.canvas, img, x, y);
    }

    pub fn to_rgb565_bytes(&self) -> [u8; Self::FRAME_SIZE] {
        let mut out = [0u8; Self::FRAME_SIZE];
        let mut idx = 0;

        for pixel in self.canvas.pixels() {
            let r = pixel[0];
            let g = pixel[1];
            let b = pixel[2];

            let r5 = (r as u16 >> 3) & 0x1F;
            let g6 = (g as u16 >> 2) & 0x3F;
            let b5 = (b as u16 >> 3) & 0x1F;

            let rgb565 = (r5 << 11) | (g6 << 5) | b5;
            let bytes = rgb565.to_le_bytes();
            out[idx] = bytes[0];
            out[idx + 1] = bytes[1];
            idx += 2;
        }

        out
    }
}
