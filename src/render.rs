//! Packed, palette-indexed framebuffer with incremental LCD transfers.
//!
//! Draw a screen once, then call [`Frame::present`]. Adjacent changed tiles
//! are sent as one rectangle; a repeated frame makes no display calls.
pub use crate::display::{HEIGHT, WIDTH};
use crate::{
    display::{Display, Rect},
    theme::*,
};
use core::convert::Infallible;
use embedded_graphics::{
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

const TW: usize = 16;
const TH: usize = 8;
const COLS: usize = WIDTH / TW;
const ROWS: usize = HEIGHT / TH;
const STRIDE: usize = WIDTH / 2;
const ACCENT_SLOT: usize = 10;
const CHROME_SLOT: usize = 2;
const ALL_COLUMNS: u32 = (1 << COLS) - 1;

/// Native RGB565 palette. The accent slot is resolved when presenting.
pub const PALETTE: [u16; 16] = [
    BG,
    SURFACE,
    NAVY,
    BLUE,
    INK,
    MUTED,
    PALE,
    GREEN,
    MINT,
    RED,
    DEFAULT_ACCENT,
    SHADE,
    rgb(249, 226, 175),
    GIVEN,
    FORMULA,
    PAPER,
];

/// Work performed by a single presentation. Useful for regression tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub tiles_checked: usize,
    pub rectangles: usize,
    pub pixels: usize,
}

/// Display storage: 37.5 KiB framebuffer plus tile signatures and a transfer strip.
///
/// Put the frame in static storage on the calculator rather than constructing it
/// on the firmware stack. For RGB565 artwork outside the palette, the closest
/// theme color is selected. Use the logical [`ACCENT`] color for session accents.
pub struct Frame {
    canvas: [u8; STRIDE * HEIGHT],
    shown: [[u32; 2]; COLS * ROWS],
    valid: bool,
    dirty: [u32; ROWS],
    last_palette: Palette,
}

impl Frame {
    pub const fn new() -> Self {
        Self {
            canvas: [0; STRIDE * HEIGHT],
            shown: [[0; 2]; COLS * ROWS],
            valid: false,
            dirty: [0; ROWS],
            // Unread until valid; keep static framebuffers in zero-filled BSS.
            last_palette: Palette::new(0, 0),
        }
    }

    /// Clear old pixels and force a full transfer for a new app session.
    ///
    /// This resets in place, without putting a replacement framebuffer on the stack.
    pub fn begin_session(&mut self) {
        self.canvas.fill(0);
        self.valid = false;
        self.dirty.fill(ALL_COLUMNS);
    }

    /// Force the next present to repaint every tile, e.g. after LCD sleep.
    pub fn invalidate(&mut self) {
        self.valid = false;
    }

    fn pixel(&mut self, x: usize, y: usize, c: u8) {
        let p = &mut self.canvas[y * STRIDE + x / 2];
        let shift = 4 * ((x + 1) & 1);
        let next = (*p & !(15 << shift)) | (c << shift);
        if *p != next {
            *p = next;
            self.dirty[y / TH] |= 1 << (x / TW);
        }
    }

    /// An embedded-graphics target for images and other literal RGB565 input.
    ///
    /// Unlike drawing directly into the frame, this view does not interpret
    /// RGB565 value `0x0001` as the theme's logical accent. All colors still
    /// quantize to the frame palette.
    pub fn rgb565(&mut self) -> impl DrawTarget<Color = Rgb565, Error = Infallible> + '_ {
        LiteralRgb565(self)
    }

    fn color(c: u16) -> u8 {
        if c == ACCENT {
            ACCENT_SLOT as u8
        } else {
            Self::literal_color(c)
        }
    }

    fn literal_color(c: u16) -> u8 {
        match c {
            BG => 0,
            SURFACE => 1,
            NAVY => 2,
            BLUE => 3,
            INK => 4,
            MUTED => 5,
            PALE => 6,
            GREEN => 7,
            MINT => 8,
            RED => 9,
            SHADE => 11,
            GIVEN => 13,
            FORMULA => 14,
            PAPER => 15,
            _ if c == PALETTE[12] => 12,
            _ => {
                let rgb = |c: u16| {
                    (
                        (c >> 11) as i32 * 2,
                        ((c >> 5) & 63) as i32,
                        (c & 31) as i32 * 2,
                    )
                };
                let (r, g, b) = rgb(c);
                PALETTE
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != ACCENT_SLOT)
                    .min_by_key(|(_, p)| {
                        let (rr, gg, bb) = rgb(**p);
                        (r - rr).pow(2) + (g - gg).pow(2) + (b - bb).pow(2)
                    })
                    .map_or(0, |(i, _)| i as u8)
            }
        }
    }

    fn limits(a: &Rectangle) -> (usize, usize, usize, usize) {
        let left = a.top_left.x.clamp(0, WIDTH as i32) as usize;
        let top = a.top_left.y.clamp(0, HEIGHT as i32) as usize;
        let right = a.bottom_right().map_or(left, |p| {
            p.x.saturating_add(1).clamp(0, WIDTH as i32) as usize
        });
        let bottom = a.bottom_right().map_or(top, |p| {
            p.y.saturating_add(1).clamp(0, HEIGHT as i32) as usize
        });
        (left, top, right, bottom)
    }

    fn signature(&self, tx: usize, ty: usize) -> [u32; 2] {
        // Hash one packed 32-bit word at a time, not each byte. Two independent
        // lanes avoid 64-bit multiplies on Cortex-M and retain a 64-bit signature.
        let mut a = 0x811c9dc5u32;
        let mut b = 0x9e3779b9u32;
        let mut off = ty * TH * STRIDE + tx * (TW / 2);
        for _ in 0..TH {
            let p = &self.canvas[off..off + 8];
            a = (a ^ u32::from_le_bytes([p[0], p[1], p[2], p[3]])).wrapping_mul(0x01000193);
            b = (b ^ u32::from_le_bytes([p[4], p[5], p[6], p[7]])).wrapping_mul(0x85ebca6b);
            off += STRIDE;
        }
        [a, b]
    }

    /// Flush changed tiles and report work counts. Wait at most once for vblank.
    #[inline(never)]
    pub fn present(&mut self, display: &mut impl Display, accent: u16) -> Stats {
        self.present_with_palette(display, Palette::with_accent(accent))
    }

    /// Present with view-specific accent and chrome colors.
    #[inline(never)]
    pub fn present_with_palette(&mut self, display: &mut impl Display, theme: Palette) -> Stats {
        let mut stats = Stats::default();
        let force = !self.valid || self.last_palette != theme;
        if !force && self.dirty.iter().all(|&row| row == 0) {
            return stats;
        }
        let mut palette = PALETTE;
        palette[ACCENT_SLOT] = theme.accent;
        palette[CHROME_SLOT] = theme.chrome;
        let mut pixels = [0u16; WIDTH * (TH / 2)];
        for ty in 0..ROWS {
            let mut candidates = if force { ALL_COLUMNS } else { self.dirty[ty] };
            let mut dirty = 0u32;
            while candidates != 0 {
                let tx = candidates.trailing_zeros() as usize;
                candidates &= candidates - 1;
                let sig = self.signature(tx, ty);
                let prior = &mut self.shown[ty * COLS + tx];
                if force || *prior != sig {
                    dirty |= 1 << tx;
                }
                *prior = sig;
                stats.tiles_checked += 1;
            }
            while dirty != 0 {
                let first = dirty.trailing_zeros() as usize;
                let count = (dirty >> first).trailing_ones() as usize;
                dirty &= !(((1 << count) - 1) << first);
                let width = count * TW;
                let row_bytes = width / 2;
                let rows_per_push = (pixels.len() / width).min(TH);
                for start_y in (0..TH).step_by(rows_per_push) {
                    let height = (TH - start_y).min(rows_per_push);
                    for dy in 0..height {
                        let src = (ty * TH + start_y + dy) * STRIDE + first * (TW / 2);
                        let dst = dy * width;
                        for (p, &packed) in pixels[dst..dst + width]
                            .chunks_exact_mut(2)
                            .zip(&self.canvas[src..src + row_bytes])
                        {
                            p[0] = palette[(packed >> 4) as usize];
                            p[1] = palette[(packed & 15) as usize];
                        }
                    }
                    if stats.rectangles == 0 {
                        display.wait_for_vblank();
                    }
                    display.push_rect(
                        Rect {
                            x: (first * TW) as u16,
                            y: (ty * TH + start_y) as u16,
                            width: width as u16,
                            height: height as u16,
                        },
                        &pixels[..width * height],
                    );
                    stats.rectangles += 1;
                    stats.pixels += width * height;
                }
            }
        }
        self.valid = true;
        self.dirty.fill(0);
        self.last_palette = theme;
        stats
    }
}

impl Default for Frame {
    fn default() -> Self {
        Self::new()
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, HEIGHT as u32)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Infallible> {
        let mut cache = None;
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && p.x < WIDTH as i32 && p.y < HEIGHT as i32 {
                let raw = RawU16::from(c).into_inner();
                let index = match cache {
                    Some((last, i)) if last == raw => i,
                    _ => {
                        let i = Self::color(raw);
                        cache = Some((raw, i));
                        i
                    }
                };
                self.pixel(p.x as usize, p.y as usize, index);
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, a: &Rectangle, color: Rgb565) -> Result<(), Infallible> {
        let (left, top, right, bottom) = Self::limits(a);
        if left >= right || top >= bottom {
            return Ok(());
        }
        let c = Self::color(RawU16::from(color).into_inner());
        let columns = ((1 << right.div_ceil(TW)) - 1) ^ ((1 << (left / TW)) - 1);
        for row in top / TH..bottom.div_ceil(TH) {
            self.dirty[row] |= columns;
        }
        // Headers and screen clears are one contiguous packed region.
        if left == 0 && right == WIDTH {
            self.canvas[top * STRIDE..bottom * STRIDE].fill(c * 17);
            return Ok(());
        }
        for y in top..bottom {
            if left % 2 != 0 {
                self.pixel(left, y, c);
            }
            let start = left.div_ceil(2);
            let end = right / 2;
            if start < end {
                self.canvas[y * STRIDE + start..y * STRIDE + end].fill(c * 17);
            }
            if right % 2 != 0 {
                self.pixel(right - 1, y, c);
            }
        }
        Ok(())
    }

    fn fill_contiguous<I: IntoIterator<Item = Rgb565>>(
        &mut self,
        a: &Rectangle,
        pixels: I,
    ) -> Result<(), Infallible> {
        let (left, top, right, bottom) = Self::limits(a);
        if left >= right || top >= bottom {
            return Ok(());
        }
        let step = a.size.width as usize;
        let skip_x = (left as i32 - a.top_left.x) as usize;
        let skip_y = (top as i32 - a.top_left.y) as usize;
        let mut it = pixels.into_iter().skip(skip_y.saturating_mul(step));
        for y in top..bottom {
            for _ in 0..skip_x {
                if it.next().is_none() {
                    return Ok(());
                }
            }
            for x in left..right {
                let Some(c) = it.next() else {
                    return Ok(());
                };
                self.pixel(x, y, Self::color(RawU16::from(c).into_inner()));
            }
            // Preserve the original row stride across right-edge clipping.
            for _ in 0..step.saturating_sub(skip_x).saturating_sub(right - left) {
                if it.next().is_none() {
                    break;
                }
            }
        }
        Ok(())
    }
}

// Preserve the documented theme token when drawing directly into Frame,
// while allowing actual image pixels with the same numeric value.
struct LiteralRgb565<'a>(&'a mut Frame);

impl LiteralRgb565<'_> {
    fn disambiguate(color: Rgb565) -> Rgb565 {
        if RawU16::from(color).into_inner() == ACCENT {
            Rgb565::from(RawU16::new(PALETTE[Frame::literal_color(ACCENT) as usize]))
        } else {
            color
        }
    }
}

impl OriginDimensions for LiteralRgb565<'_> {
    fn size(&self) -> Size {
        self.0.size()
    }
}

impl DrawTarget for LiteralRgb565<'_> {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Infallible> {
        self.0.draw_iter(
            pixels
                .into_iter()
                .map(|Pixel(p, c)| Pixel(p, Self::disambiguate(c))),
        )
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Infallible> {
        self.0.fill_solid(area, Self::disambiguate(color))
    }

    fn fill_contiguous<I: IntoIterator<Item = Rgb565>>(
        &mut self,
        area: &Rectangle,
        colors: I,
    ) -> Result<(), Infallible> {
        self.0
            .fill_contiguous(area, colors.into_iter().map(Self::disambiguate))
    }
}

impl crate::Surface for Frame {
    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, color: u16) {
        let _ = self.fill_solid(
            &Rectangle::new(
                Point::new(x, y),
                Size::new(w.max(0) as u32, h.max(0) as u32),
            ),
            Rgb565::from(RawU16::new(color)),
        );
    }

    fn line(&mut self, from: (i32, i32), to: (i32, i32), color: u16) {
        use embedded_graphics::primitives::{Line, PrimitiveStyle};
        let _ = Line::new(Point::new(from.0, from.1), Point::new(to.0, to.1))
            .into_styled(PrimitiveStyle::with_stroke(
                Rgb565::from(RawU16::new(color)),
                1,
            ))
            .draw(self);
    }

    fn text(&mut self, label: &str, x: i32, y: i32, fg: u16, bg: u16) {
        self.text_clipped(
            label,
            x,
            y,
            fg,
            bg,
            (0, 0, WIDTH as i32, HEIGHT as i32),
            false,
        );
    }

    fn heading(&mut self, label: &str, x: i32, y: i32, fg: u16, bg: u16) {
        use embedded_graphics::{
            mono_font::MonoTextStyleBuilder,
            text::{Baseline, Text},
        };
        let style = MonoTextStyleBuilder::new()
            .font(&crate::typography::HEADING)
            .text_color(Rgb565::from(RawU16::new(fg)))
            .background_color(Rgb565::from(RawU16::new(bg)))
            .build();
        let _ = Text::with_baseline(label, Point::new(x, y), style, Baseline::Top).draw(self);
    }

    fn text_clipped(
        &mut self,
        label: &str,
        x: i32,
        y: i32,
        fg: u16,
        bg: u16,
        clip: (i32, i32, i32, i32),
        small: bool,
    ) {
        use embedded_graphics::{
            mono_font::MonoTextStyleBuilder,
            text::{Baseline, Text},
        };
        let area = Rectangle::new(
            Point::new(clip.0, clip.1),
            Size::new(clip.2.max(0) as u32, clip.3.max(0) as u32),
        );
        let style = MonoTextStyleBuilder::new()
            .font(if small {
                &crate::typography::COMPACT
            } else {
                &crate::typography::BODY
            })
            .text_color(Rgb565::from(RawU16::new(fg)))
            .background_color(Rgb565::from(RawU16::new(bg)))
            .build();
        let _ = Text::with_baseline(label, Point::new(x, y), style, Baseline::Top)
            .draw(&mut self.clipped(&area));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Probe {
        waits: usize,
        rects: usize,
        first: Option<Rect>,
    }
    impl Display for Probe {
        fn wait_for_vblank(&mut self) {
            self.waits += 1;
        }
        fn push_rect(&mut self, r: Rect, p: &[u16]) {
            assert!(r.accepts(p));
            self.first.get_or_insert(r);
            self.rects += 1;
        }
    }

    #[test]
    fn full_width_solid_fill_marks_only_changed_display_rows() {
        let mut frame = Frame::new();
        let mut display = Probe::default();
        frame.present(&mut display, DEFAULT_ACCENT);
        let band = Rectangle::new(Point::new(-11, 9), Size::new((WIDTH + 22) as u32, 2));
        frame.fill_solid(&band, Rgb565::from(RawU16::new(INK))).unwrap();
        assert_eq!(frame.present(&mut display, DEFAULT_ACCENT).pixels, WIDTH * TH);
        frame.fill_solid(&band, Rgb565::from(RawU16::new(INK))).unwrap();
        assert_eq!(frame.present(&mut display, DEFAULT_ACCENT).pixels, 0);
    }

    #[test]
    fn literal_rgb565_and_logical_accents_stay_distinct() {
        let mut f = Frame::new();
        let token = Rgb565::from(RawU16::new(ACCENT));
        crate::Surface::fill(&mut f, 0, 0, 1, 1, ACCENT);
        // Existing embedded-graphics drawing code can still use theme tokens.
        f.draw_iter([Pixel(Point::new(1, 0), token)]).unwrap();
        {
            let mut rgb = f.rgb565();
            rgb.draw_iter([Pixel(Point::new(2, 0), token)]).unwrap();
            rgb.fill_solid(&Rectangle::new(Point::new(3, 0), Size::new(1, 1)), token)
                .unwrap();
            rgb.fill_contiguous(
                &Rectangle::new(Point::new(4, 0), Size::new(2, 1)),
                [token, token],
            )
            .unwrap();
        }
        assert_eq!(f.canvas[0], ACCENT_SLOT as u8 * 17);
        assert_ne!(Frame::literal_color(ACCENT), ACCENT_SLOT as u8);
        assert_eq!(f.canvas[1], Frame::literal_color(ACCENT) * 17);
        assert_eq!(f.canvas[2], f.canvas[1]);
    }

    #[test]
    fn redraw_is_incremental() {
        let mut f = Frame::new();
        let mut out = Probe::default();
        assert_eq!(f.present(&mut out, DEFAULT_ACCENT).pixels, WIDTH * HEIGHT);
        assert_eq!((out.waits, out.rects), (1, 60));
        assert_eq!(f.present(&mut out, DEFAULT_ACCENT), Stats::default());
        f.draw_iter([Pixel(Point::new(16, 8), Rgb565::from(RawU16::new(INK)))])
            .unwrap();
        let mut changed = Probe::default();
        assert_eq!(
            f.present(&mut changed, DEFAULT_ACCENT),
            Stats {
                tiles_checked: 1,
                rectangles: 1,
                pixels: 128
            }
        );
        assert_eq!(
            changed.first,
            Some(Rect {
                x: 16,
                y: 8,
                width: 16,
                height: 8
            })
        );
        assert_eq!(f.present(&mut out, GREEN).pixels, WIDTH * HEIGHT);
        f.invalidate();
        assert_eq!(f.present(&mut out, GREEN).pixels, WIDTH * HEIGHT);
        f.begin_session();
        assert!(f.canvas.iter().all(|&byte| byte == 0));
        assert_eq!(f.present(&mut out, GREEN).pixels, WIDTH * HEIGHT);
        assert_eq!(f.present(&mut out, GREEN).pixels, 0);
    }

    #[test]
    fn clipped_contiguous_rows_keep_original_stride() {
        let mut f = Frame::new();
        let data = [NAVY, INK, GREEN, RED, MUTED, SURFACE];
        f.fill_contiguous(
            &Rectangle::new(Point::new(-1, 1), Size::new(3, 2)),
            data.into_iter().map(|c| Rgb565::from(RawU16::new(c))),
        )
        .unwrap();
        assert_eq!(
            f.canvas[STRIDE],
            (Frame::color(INK) << 4) | Frame::color(GREEN)
        );
        assert_eq!(
            f.canvas[2 * STRIDE],
            (Frame::color(MUTED) << 4) | Frame::color(SURFACE)
        );
        f.fill_contiguous(
            &Rectangle::new(Point::new(319, 1), Size::new(3, 2)),
            data.into_iter().map(|c| Rgb565::from(RawU16::new(c))),
        )
        .unwrap();
        assert_eq!(f.canvas[2 * STRIDE - 1] & 15, Frame::color(NAVY));
        assert_eq!(f.canvas[3 * STRIDE - 1] & 15, Frame::color(RED));
    }
}
