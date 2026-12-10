//! Geometry and cell decoration shared by read-only and editable tables.
use crate::Surface;

pub type Rect = (i32, i32, i32, i32);

#[derive(Clone, Copy)]
pub enum Columns<'a> {
    Uniform { left: i32, width: i32, count: usize },
    Edges(&'a [i32]),
}

impl Columns<'_> {
    pub fn count(self) -> usize {
        match self {
            Self::Uniform { count, .. } => count,
            Self::Edges(edges) => edges.len().saturating_sub(1),
        }
    }

    fn edge(self, index: usize) -> Option<i32> {
        match self {
            Self::Uniform { left, width, count } => (index <= count && width > 0).then(|| {
                left.saturating_add(width.saturating_mul(index.min(i32::MAX as usize) as i32))
            }),
            Self::Edges(edges) => edges.get(index).copied(),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Table<'a> {
    pub columns: Columns<'a>,
    pub top: i32,
    pub row_height: i32,
    pub rows: usize,
}

#[derive(Clone, Copy, Default)]
pub struct CellStyle {
    pub background: Option<u16>,
    pub border: Option<u16>,
    pub focus: Option<u16>,
    pub inset: (i32, i32, i32, i32),
    pub padding: (i32, i32, i32, i32),
}

pub fn inset((x, y, w, h): Rect, (left, top, right, bottom): Rect) -> Rect {
    (
        x + left,
        y + top,
        (w - left - right).max(0),
        (h - top - bottom).max(0),
    )
}

impl Table<'_> {
    pub fn cell(self, row: usize, column: usize) -> Option<Rect> {
        if row >= self.rows || column >= self.columns.count() || self.row_height <= 0 {
            return None;
        }
        let x = self.columns.edge(column)?;
        let width = self.columns.edge(column + 1)?.saturating_sub(x);
        let y = self.top.saturating_add(
            self.row_height
                .saturating_mul(row.min(i32::MAX as usize) as i32),
        );
        (width > 0).then_some((x, y, width, self.row_height))
    }

    pub fn draw_row(
        self,
        surface: &mut impl Surface,
        row: usize,
        background: u16,
        grid: Option<u16>,
    ) {
        let Some((x, y, _, h)) = self.cell(row, 0) else {
            return;
        };
        let Some(right) = self.columns.edge(self.columns.count()) else {
            return;
        };
        surface.fill(x, y, right - x + 1, h, background);
        if let Some(color) = grid {
            for col in 0..=self.columns.count() {
                if let Some(edge) = self.columns.edge(col) {
                    surface.fill(edge, y, 1, h, color);
                }
            }
            surface.fill(x, y + h - 1, right - x + 1, 1, color);
        }
    }

    pub fn draw_cell<S: Surface>(
        self,
        surface: &mut S,
        row: usize,
        column: usize,
        style: CellStyle,
        content: impl FnOnce(&mut S, Rect),
    ) {
        let Some(rect) = self.cell(row, column) else {
            return;
        };
        let (x, y, w, h) = inset(rect, style.inset);
        if w <= 0 || h <= 0 {
            return;
        }
        if let Some(bg) = style.background {
            surface.fill(x, y, w, h, bg);
        }
        if let Some(border) = style.border {
            surface.fill(x, y, w, 1, border);
            surface.fill(x, y + h - 1, w, 1, border);
            surface.fill(x, y, 1, h, border);
            surface.fill(x + w - 1, y, 1, h, border);
        }
        if let Some(focus) = style.focus {
            surface.fill(x, y, w.min(2), h, focus);
        }
        let rect = inset((x, y, w, h), style.padding);
        if rect.2 > 0 && rect.3 > 0 {
            content(surface, rect);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniform_and_explicit_columns_share_cell_geometry() {
        let mut table = Table {
            columns: Columns::Uniform {
                left: 7,
                width: 12,
                count: 2,
            },
            top: 40,
            row_height: 11,
            rows: 3,
        };
        assert_eq!(table.cell(2, 1), Some((19, 62, 12, 11)));
        assert_eq!(table.cell(2, 2), None);
        assert_eq!(table.cell(3, 0), None);
        table.columns = Columns::Edges(&[7, 19, 34]);
        assert_eq!(table.cell(2, 1), Some((19, 62, 15, 11)));
        table.columns = Columns::Edges(&[7, 7, 34]);
        assert_eq!(table.cell(2, 0), None);
    }

    #[test]
    fn overpadded_cells_have_no_content_area() {
        assert_eq!(inset((0, 0, 8, 9), (4, 6, 6, 2)), (4, 6, 0, 1));
    }
}
