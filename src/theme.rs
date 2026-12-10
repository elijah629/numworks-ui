// Catppuccin Mocha, quantized by the shared RGB565 renderer.
pub const PAPER: u16 = rgb(17, 17, 27);
pub const GRID: u16 = rgb(49, 50, 68);
pub const GRAPH_INK: u16 = rgb(205, 214, 244);
pub const BG: u16 = rgb(30, 30, 46);
pub const SURFACE: u16 = GRID;
pub const NAVY: u16 = rgb(24, 24, 37);
pub const BLUE: u16 = rgb(69, 71, 90);
pub const INK: u16 = GRAPH_INK;
pub const MUTED: u16 = rgb(166, 173, 200);
pub const PALE: u16 = rgb(88, 91, 112);
pub const GREEN: u16 = rgb(166, 227, 161);
pub const GIVEN: u16 = rgb(137, 220, 235);
pub const FORMULA: u16 = rgb(203, 166, 247);
pub const MINT: u16 = rgb(34, 54, 52);
pub const RED: u16 = rgb(243, 139, 168);
pub const SHADE: u16 = rgb(41, 59, 86);
// Logical color: the indexed renderer resolves it to this session’s accent.
pub const ACCENT: u16 = 1;
pub const fn rgb(r: u8, g: u8, b: u8) -> u16 {
    ((r as u16 >> 3) << 11) | ((g as u16 >> 2) << 5) | (b as u16 >> 3)
}
pub const ACCENT_COLORS: &[(&str, u16)] = &[
    ("rosewater", rgb(245, 224, 220)),
    ("pink", rgb(245, 194, 231)),
    ("mauve", FORMULA),
    ("peach", rgb(250, 179, 135)),
    ("yellow", rgb(249, 226, 175)),
    ("teal", rgb(148, 226, 213)),
    ("sapphire", rgb(116, 199, 236)),
    ("blue", rgb(137, 180, 250)),
    ("lavender", rgb(180, 190, 254)),
];
pub const DEFAULT_ACCENT: u16 = FORMULA;
pub fn session_accent(seed: u32) -> u16 {
    ACCENT_COLORS[seed as usize % ACCENT_COLORS.len()].1
}

/// Accent and chrome colors for a view. Content and semantic colors stay fixed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub accent: u16,
    pub chrome: u16,
}

impl Palette {
    pub const fn new(accent: u16, chrome: u16) -> Self {
        Self { accent, chrome }
    }

    pub const fn with_accent(accent: u16) -> Self {
        Self::new(if accent == 0 { DEFAULT_ACCENT } else { accent }, NAVY)
    }
}
