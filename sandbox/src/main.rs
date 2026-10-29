use ab_glyph::{FontRef, PxScale};
use image::{Rgb, RgbImage};
use imageproc::drawing::draw_text_mut;
use std::error::Error;
use std::path::Path;

fn main() -> Result<(), Box<dyn Error>> {
    // 160x96 canvas matching target display resolution
    let width = 160;
    let height = 96;
    let mut canvas = RgbImage::from_pixel(width, height, Rgb([16, 18, 26]));

    // Load bundled font
    let font_bytes = include_bytes!("../assets/font.ttf");
    let font = FontRef::try_from_slice(font_bytes)?;

    // 1. Draw "ABC"
    let scale_abc = PxScale::from(24.0);
    let color_abc = Rgb([255, 255, 255]);
    draw_text_mut(&mut canvas, color_abc, 12, 8, scale_abc, &font, "ABC");

    // 2. Draw "5%"
    let scale_pct = PxScale::from(22.0);
    let color_pct = Rgb([0, 230, 118]);
    draw_text_mut(&mut canvas, color_pct, 12, 38, scale_pct, &font, "5%");

    // 3. Draw "123.456"
    let scale_num = PxScale::from(18.0);
    let color_num = Rgb([255, 179, 0]);
    draw_text_mut(&mut canvas, color_num, 12, 68, scale_num, &font, "123.456");

    let output_path = Path::new("output.bmp");
    canvas.save(output_path)?;

    println!(
        "Canvas ({}x{}) exported to {}",
        width,
        height,
        output_path.display()
    );
    Ok(())
}
