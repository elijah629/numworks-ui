//! Device-sized primitives for a 320x240 calculator screen.
use crate::{
    icons::{key_glyph, KeyGlyph},
    theme::*,
    Surface,
};
pub fn header(surface: &mut impl Surface, title: &str, subtitle: &str) {
    surface.fill(0, 0, 320, 240, BG);
    surface.fill(0, 0, 320, 24, NAVY);
    surface.fill(0, 23, 320, 1, PALE);
    surface.text(title, 8, 5, INK, NAVY);
    surface.text(subtitle, 8, 28, MUTED, BG);
}
pub fn footer_background(surface: &mut impl Surface) {
    surface.fill(0, 218, 320, 22, NAVY);
    surface.fill(0, 218, 320, 1, PALE);
}
pub fn key_footer(surface: &mut impl Surface, counter: &str, keys: &[(KeyGlyph, &str)]) {
    footer_background(surface);
    if keys.is_empty() {
        return;
    }
    let margin = if counter.is_empty() { 0 } else { 42 };
    if margin != 0 {
        surface.text(counter, 8, 222, MUTED, NAVY);
    }
    let width = (304 - margin) / keys.len() as i32;
    for (i, &(glyph, label)) in keys.iter().enumerate() {
        let x = 8 + margin + i as i32 * width;
        key_glyph(surface, glyph, x + 1, 221);
        surface.text_clipped(
            label,
            x + 23,
            226,
            MUTED,
            NAVY,
            (x + 22, 221, width - 22, 17),
            true,
        );
    }
}
pub fn focus_tile(
    surface: &mut impl Surface,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    selected: bool,
    accent: u16,
) -> u16 {
    let bg = if selected { BLUE } else { SURFACE };
    surface.fill(x, y, w, h, bg);
    if selected && w > 1 && h > 1 {
        surface.fill(x, y, w, 2, accent);
        surface.fill(x, y + h - 1, w, 1, accent);
        surface.fill(x, y, 2, h, accent);
        surface.fill(x + w - 1, y, 1, h, accent);
    }
    bg
}
pub fn menu_row(surface: &mut impl Surface, slot: usize, label: &str, selected: bool, accent: u16) {
    let y = 46 + slot as i32 * 35;
    let bg = if selected { BLUE } else { SURFACE };
    surface.fill(8, y, 304, 32, bg);
    if selected {
        surface.fill(8, y, 3, 32, accent);
    }
    surface.text(label, 18, y + 9, INK, bg);
    surface.line((304, y + 12), (308, y + 16), MUTED);
    surface.line((308, y + 16), (304, y + 20), MUTED);
}
pub fn input_frame(
    surface: &mut impl Surface,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    accent: u16,
    bg: u16,
) {
    if w < 3 || h < 3 {
        return;
    }
    surface.fill(x, y, w, h, accent);
    surface.fill(x + 1, y + 1, w - 2, h - 2, bg);
}
