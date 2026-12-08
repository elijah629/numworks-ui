//! Compose a screen from bounded regions without a widget tree or heap.
//!
//! ```
//! use numworks_ui::{layout::Grid, widgets::Bounds, Surface};
//!
//! fn draw_preview(surface: &mut impl Surface) {
//!     let (preview, controls) = Bounds::new(0, 0, 320, 240).split_bottom(44, 4);
//!     preview.fill(surface, 0x0000);
//!     let grid = Grid::new(controls, 2, 1, 4);
//!     grid.paint(surface, 0, 0, |s: &mut _, cell: Bounds| cell.fill(s, 0x07e0));
//!     grid.paint(surface, 1, 0, |s: &mut _, cell: Bounds| cell.fill(s, 0xf800));
//! }
//! ```
use crate::{widgets::Bounds, Surface};

/// An app-owned component. Draw inside the supplied bounds; the app controls
/// input routing, paint order, and when a region is repainted.
pub trait View<S: Surface> {
    fn draw(&self, surface: &mut S, bounds: Bounds);
}

impl<S: Surface, F: Fn(&mut S, Bounds)> View<S> for F {
    fn draw(&self, surface: &mut S, bounds: Bounds) {
        self(surface, bounds);
    }
}

/// A regular grid. Remainder pixels are assigned to the first cells; a
/// requested gap is reduced on tight layouts before any cell loses a pixel.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    bounds: Bounds,
    columns: u16,
    rows: u16,
    gap: i32,
}

impl Grid {
    pub const fn new(bounds: Bounds, columns: u16, rows: u16, gap: i32) -> Self {
        Self {
            bounds,
            columns,
            rows,
            gap,
        }
    }

    pub fn cell(self, column: u16, row: u16) -> Option<Bounds> {
        self.span(column, row, 1, 1)
    }

    /// Merge consecutive cells together, including their internal gaps.
    pub fn span(self, column: u16, row: u16, columns: u16, rows: u16) -> Option<Bounds> {
        let (x, width) = track(self.bounds.width(), self.columns, self.gap, column, columns)?;
        let (y, height) = track(self.bounds.height(), self.rows, self.gap, row, rows)?;
        Some(Bounds::new(
            self.bounds.x().saturating_add(x),
            self.bounds.y().saturating_add(y),
            width,
            height,
        ))
    }

    pub fn paint<S: Surface>(self, surface: &mut S, column: u16, row: u16, node: impl View<S>) {
        if let Some(bounds) = self.cell(column, row).filter(|bounds| !bounds.is_empty()) {
            node.draw(surface, bounds);
        }
    }
}

fn track(length: i32, count: u16, gap: i32, index: u16, span: u16) -> Option<(i32, i32)> {
    let (count, index, span) = (i32::from(count), i32::from(index), i32::from(span));
    if span == 0 || index + span > count {
        return None;
    }
    let gap = if count == 1 {
        0
    } else {
        gap.clamp(0, (length - count).max(0) / (count - 1))
    };
    let usable = length - (count - 1) * gap;
    let (base, remainder) = (usable / count, usable % count);
    let pixels = |i: i32| i * base + i.min(remainder);
    Some((
        pixels(index) + index * gap,
        pixels(index + span) - pixels(index) + (span - 1) * gap,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odd_pixels_and_spans_cover_the_parent() {
        let bounds = Bounds::new(10, 20, 11, 7);
        let grid = Grid::new(bounds, 3, 2, 1);
        assert_eq!(grid.cell(0, 0), Some(Bounds::new(10, 20, 3, 3)));
        assert_eq!(grid.cell(2, 1), Some(Bounds::new(18, 24, 3, 3)));
        assert_eq!(grid.span(0, 0, 3, 2), Some(bounds));
    }

    #[test]
    fn tight_or_invalid_regions_are_safe() {
        let grid = Grid::new(Bounds::new(-5, 0, 2, 1), 3, 1, i32::MAX);
        assert_eq!(grid.cell(1, 0), Some(Bounds::new(-4, 0, 1, 1)));
        assert!(grid.cell(2, 0).unwrap().is_empty());
        assert_eq!(grid.cell(u16::MAX, 0), None);
        assert_eq!(grid.span(1, 0, 0, 1), None);
        assert_eq!(Grid::new(Bounds::new(0, 0, 1, 1), 0, 0, 0).cell(0, 0), None);
    }
}
