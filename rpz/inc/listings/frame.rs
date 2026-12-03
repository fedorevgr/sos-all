use super::abi::DISPLAY_FRAME_SIZE;

#[derive(Clone)]
pub struct Rgb565Frame(Box<[u8; DISPLAY_FRAME_SIZE]>);

impl Rgb565Frame {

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

const fn quantise(value: u8, bits: u32) -> u16 {
    let max = (1u32 << bits) - 1;
    ((value as u32 * max + 127) / 255) as u16
}

pub const fn pixel_from_rgb([r, g, b]: [u8; 3]) -> u16 {
    quantise(r, 5) << 11 | quantise(g, 6) << 5 | quantise(b, 5)
}

pub const fn pixel_to_rgb(pixel: u16) -> [u8; 3] {
    let r5 = (pixel >> 11) & 0x1F;
    let g6 = (pixel >> 5) & 0x3F;
    let b5 = pixel & 0x1F;

    let r = ((r5 as u32 * 255 + 15) / 31) as u8;
    let g = ((g6 as u32 * 255 + 31) / 63) as u8;
    let b = ((b5 as u32 * 255 + 15) / 31) as u8;

    [r, g, b]
}
