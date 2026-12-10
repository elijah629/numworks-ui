//! Pixel-aligned type shared by NumWorks applications.
use crate::display::{Rect, HEIGHT, WIDTH};
pub use embedded_graphics::mono_font::ascii::{
    FONT_10X20 as DISPLAY, FONT_5X8 as COMPACT, FONT_7X13 as BODY, FONT_7X13_BOLD as HEADING,
};
use embedded_graphics::{
    image::GetPixel, mono_font::MonoFont, pixelcolor::BinaryColor, prelude::*,
};

/// Draw an opaque single line to a direct LCD transport without a framebuffer.
/// Supply a synchronous rectangle writer; each strip is at most four rows.
pub fn write_line(
    text: &str,
    (x, y): (i32, i32),
    font: &MonoFont<'_>,
    (fg, bg): (u16, u16),
    (right, bottom): (i32, i32),
    mut write: impl FnMut(Rect, &[u16]),
) {
    let right = right.min(WIDTH as i32);
    let bottom = bottom.min(HEIGHT as i32);
    if x < 0 || y < 0 || x >= right || y >= bottom {
        return;
    }
    let gw = font.character_size.width as usize;
    let gh = font.character_size.height as usize;
    let spacing = font.character_spacing as usize;
    let advance = gw + spacing;
    if gw == 0 || gh == 0 || font.image.size().width < gw as u32 {
        return;
    }
    let mut glyphs = [0; WIDTH];
    let limit = ((right - x) as usize + spacing) / advance;
    let mut count = 0;
    for (i, c) in text.chars().take(limit).enumerate() {
        glyphs[i] = font
            .glyph_mapping
            .index(if c.is_control() { '?' } else { c });
        count += 1;
    }
    if count == 0 {
        return;
    }
    let width = count * advance - spacing;
    let height = gh.min((bottom - y) as usize);
    let cols = font.image.size().width as usize / gw;
    const ROWS: usize = 4;
    let mut strip = [0; WIDTH * ROWS];
    for sy in (0..height).step_by(ROWS) {
        let rows = (height - sy).min(ROWS);
        strip[..width * rows].fill(bg);
        for (i, &glyph) in glyphs[..count].iter().enumerate() {
            let left = (glyph % cols) * gw;
            let top = (glyph / cols) * gh;
            for row in 0..rows {
                for col in 0..gw {
                    if font
                        .image
                        .pixel(Point::new((left + col) as i32, (top + sy + row) as i32))
                        == Some(BinaryColor::On)
                    {
                        strip[row * width + i * advance + col] = fg;
                    }
                }
            }
        }
        write(
            Rect {
                x: x as u16,
                y: (y + sy as i32) as u16,
                width: width as u16,
                height: rows as u16,
            },
            &strip[..width * rows],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_text_clips_and_writes_only_bounded_strips() {
        let mut rows = 0;
        let mut ink = false;
        write_line(
            "Numbers and lines",
            (302, 230),
            &BODY,
            (1, 0),
            (320, 240),
            |rect, pixels| {
                assert!(rect.accepts(pixels));
                assert_eq!(rect.width, 14);
                assert!(rect.height <= 4);
                rows += rect.height;
                ink |= pixels.contains(&1);
            },
        );
        assert_eq!(rows, 10);
        assert!(ink);
    }
}
