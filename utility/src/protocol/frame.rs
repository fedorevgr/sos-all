use super::abi::DISPLAY_FRAME_SIZE;

/// One panel frame exactly as `ajazz_write()` wants it:
/// little-endian RGB565, row-major, top to bottom.
#[derive(Clone)]
pub struct Rgb565Frame(Box<[u8; DISPLAY_FRAME_SIZE]>);

impl Rgb565Frame {
    /// Builds a frame from row-major RGB888 pixels. Missing pixels stay black,
    /// extra ones are ignored.
    pub fn from_pixels(pixels: impl IntoIterator<Item = [u8; 3]>) -> Self {
        let mut buf = Box::new([0u8; DISPLAY_FRAME_SIZE]);
        for (dst, rgb) in buf.chunks_exact_mut(2).zip(pixels) {
            dst.copy_from_slice(&pixel_from_rgb(rgb).to_le_bytes());
        }
        Self(buf)
    }

    pub fn from_raw_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != DISPLAY_FRAME_SIZE {
            return None;
        }
        let mut buf = Box::new([0u8; DISPLAY_FRAME_SIZE]);
        buf.copy_from_slice(bytes);
        Some(Self(buf))
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0[..]
    }

    pub fn to_pixels(&self) -> Vec<[u8; 3]> {
        self.0
            .chunks_exact(2)
            .map(|chunk| {
                let pixel = u16::from_le_bytes([chunk[0], chunk[1]]);
                pixel_to_rgb(pixel)
            })
            .collect()
    }

    pub fn to_image(&self) -> image::RgbImage {
        let mut img = image::RgbImage::new(
            crate::protocol::abi::DISPLAY_WIDTH,
            crate::protocol::abi::DISPLAY_HEIGHT,
        );
        for (dst, rgb) in img.pixels_mut().zip(self.to_pixels()) {
            *dst = image::Rgb(rgb);
        }
        img
    }
}

/// Quantise 8-bit channel down to n bits with rounding, not bit truncation.
const fn quantise(value: u8, bits: u32) -> u16 {
    let max = (1u32 << bits) - 1;
    ((value as u32 * max + 127) / 255) as u16
}

/// Converts RGB888 pixel to 16-bit little-endian RGB565.
pub const fn pixel_from_rgb([r, g, b]: [u8; 3]) -> u16 {
    quantise(r, 5) << 11 | quantise(g, 6) << 5 | quantise(b, 5)
}

/// Converts 16-bit little-endian RGB565 back to RGB888 pixel.
pub const fn pixel_to_rgb(pixel: u16) -> [u8; 3] {
    let r5 = (pixel >> 11) & 0x1F;
    let g6 = (pixel >> 5) & 0x3F;
    let b5 = pixel & 0x1F;

    let r = ((r5 as u32 * 255 + 15) / 31) as u8;
    let g = ((g6 as u32 * 255 + 31) / 63) as u8;
    let b = ((b5 as u32 * 255 + 15) / 31) as u8;

    [r, g, b]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rgb565_quantisation_and_conversion() {
        assert_eq!(pixel_from_rgb([255, 0, 255]), 0xF81F);
        assert_eq!(pixel_from_rgb([128, 128, 128]), 0x8410);
        assert_eq!(quantise(7, 5), 1); // `7 >> 3` would give 0
    }

    #[test]
    fn frame_is_exactly_one_panel() {
        let f = Rgb565Frame::from_pixels(std::iter::repeat([255, 255, 255]));
        assert_eq!(f.as_bytes().len(), DISPLAY_FRAME_SIZE);
        assert!(f.as_bytes().iter().all(|&b| b == 0xFF));

        let img = f.to_image();
        assert_eq!(img.width(), crate::protocol::abi::DISPLAY_WIDTH);
        assert_eq!(img.height(), crate::protocol::abi::DISPLAY_HEIGHT);
        assert_eq!(img.get_pixel(0, 0).0, [255, 255, 255]);
    }

    #[test]
    fn test_pixel_to_rgb_reversibility() {
        assert_eq!(pixel_to_rgb(0xF81F), [255, 0, 255]);
        assert_eq!(pixel_to_rgb(0x07E0), [0, 255, 0]);
        assert_eq!(pixel_to_rgb(0x0000), [0, 0, 0]);
    }
}
