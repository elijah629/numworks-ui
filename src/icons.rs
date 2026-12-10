use crate::{theme::*, Surface};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyGlyph {
    Dpad,
    Horizontal,
    Vertical,
    Ok,
    Execute,
    Toolbox,
    Back,
    Digits,
    Page,
    Up,
    Down,
    Left,
    Right,
    Legend(&'static str),
}

impl KeyGlyph {
    pub(crate) fn width(self) -> i32 {
        match self {
            Self::Legend(legend) => (legend.len() as i32 * 5 + 6).max(15),
            Self::Page => 22,
            Self::Execute => 21,
            _ => 19,
        }
    }
}

#[derive(Clone, Copy)]
pub enum Icon {
    Complex,
    Divide,
    Powers,
    Symbols,
    Factor,
    Function,
    Graph,
    Inequality,
    Line,
    Matrix,
    Numbers,
    Polynomial,
    Parabola,
    Systems,
    Book,
    Roots,
}

// Match the printed NumWorks legends: outlined D-pad triangles, a rounded
// OK key, the curved Back arrow, and the Toolbox case with a lid and handle.
pub fn key_glyph(ui: &mut impl Surface, glyph: KeyGlyph, x: i32, y: i32) {
    let mut stroke = |a, b, c, d| ui.line((x + a, y + b), (x + c, y + d), INK);
    let mut triangle = |x0, y0, dx, dy| {
        let tip = (x0 + dx * 2, y0 + dy * 2);
        let a = (x0 - 2 * dx - 2 * dy, y0 - 2 * dy + 2 * dx);
        let b = (x0 - 2 * dx + 2 * dy, y0 - 2 * dy - 2 * dx);
        stroke(tip.0, tip.1, a.0, a.1);
        stroke(a.0, a.1, b.0, b.1);
        stroke(b.0, b.1, tip.0, tip.1);
    };
    match glyph {
        KeyGlyph::Dpad | KeyGlyph::Horizontal | KeyGlyph::Vertical => {
            if !matches!(glyph, KeyGlyph::Vertical) {
                triangle(3, 8, -1, 0);
                triangle(15, 8, 1, 0);
            }
            if !matches!(glyph, KeyGlyph::Horizontal) {
                triangle(9, 2, 0, -1);
                triangle(9, 14, 0, 1);
            }
        }
        KeyGlyph::Up => triangle(9, 8, 0, -1),
        KeyGlyph::Down => triangle(9, 8, 0, 1),
        KeyGlyph::Left => triangle(9, 8, -1, 0),
        KeyGlyph::Right => triangle(9, 8, 1, 0),
        KeyGlyph::Legend(legend) => {
            let width = glyph.width();
            ui.fill(x, y + 3, width, 11, SURFACE);
            ui.text_clipped(legend, x + 3, y + 5, INK, SURFACE, (x, y + 3, width, 11), true);
        }
        KeyGlyph::Ok => {
            // An odd-sized outline and a fixed 9×5 glyph share the same
            // pixel center. System text fonts have asymmetric side bearings.
            let outline = [
                (6, 0),
                (12, 0),
                (17, 5),
                (17, 11),
                (12, 16),
                (6, 16),
                (1, 11),
                (1, 5),
                (6, 0),
            ];
            for pair in outline.windows(2) {
                stroke(pair[0].0, pair[0].1, pair[1].0, pair[1].1);
            }
            for (dy, bits) in [
                0b111001001,
                0b101001010,
                0b101001100,
                0b101001010,
                0b111001001,
            ]
            .into_iter()
            .enumerate()
            {
                for dx in 0..9 {
                    if bits & (1 << (8 - dx)) != 0 {
                        ui.fill(x + 5 + dx, y + 6 + dy as i32, 1, 1, INK);
                    }
                }
            }
        }
        KeyGlyph::Execute => {
            ui.fill(x, y + 3, 21, 11, SURFACE);
            ui.text_clipped("EXE", x + 3, y + 5, INK, SURFACE, (x, y + 3, 21, 11), true);
        }
        KeyGlyph::Toolbox => {
            // Case body, sloping lid, top handle, center latch.
            stroke(2, 7, 2, 13);
            stroke(2, 13, 16, 13);
            stroke(16, 13, 16, 7);
            stroke(2, 7, 5, 4);
            stroke(5, 4, 13, 4);
            stroke(13, 4, 16, 7);
            stroke(7, 4, 7, 2);
            stroke(7, 2, 11, 2);
            stroke(11, 2, 11, 4);
            stroke(2, 8, 16, 8);
            stroke(8, 8, 8, 10);
            stroke(8, 10, 10, 10);
            stroke(10, 10, 10, 8);
        }
        KeyGlyph::Back => {
            stroke(2, 6, 6, 2);
            stroke(2, 6, 6, 10);
            stroke(2, 6, 12, 6);
            stroke(12, 6, 15, 8);
            stroke(15, 8, 15, 11);
            stroke(15, 11, 12, 13);
            stroke(12, 13, 5, 13);
        }
        KeyGlyph::Digits => {
            ui.fill(x, y + 3, 19, 11, SURFACE);
            ui.text_clipped("123", x + 2, y + 5, INK, SURFACE, (x, y + 3, 19, 11), true);
        }
        KeyGlyph::Page => {
            ui.fill(x, y + 2, 10, 13, SURFACE);
            ui.fill(x + 12, y + 2, 10, 13, SURFACE);
            ui.line((x + 2, y + 8), (x + 7, y + 8), INK);
            ui.line((x + 5, y + 5), (x + 5, y + 11), INK);
            ui.line((x + 14, y + 8), (x + 19, y + 8), INK);
        }
    }
}

// Small native line icons; each is paired with a written label.
pub fn icon(ui: &mut impl Surface, mark: Icon, x: i32, y: i32, color: u16) {
    let mut line = |a, b, c, d| ui.line((x + a, y + b), (x + c, y + d), color);
    match mark {
        Icon::Matrix | Icon::Book => {
            for edge in [0, 11] {
                line(edge, 1, edge, 12);
            }
            for row in [1, 12] {
                line(0, row, 3, row);
                line(8, row, 11, row);
            }
            if matches!(mark, Icon::Matrix) {
                for a in [3, 7] {
                    for b in [4, 8] {
                        line(a, b, a + 1, b);
                        line(a, b + 1, a + 1, b + 1);
                    }
                }
            } else {
                line(5, 2, 5, 11);
                line(6, 3, 10, 3);
                line(6, 9, 10, 9);
            }
        }
        Icon::Graph | Icon::Line | Icon::Complex | Icon::Polynomial => {
            line(2, 1, 2, 12);
            line(1, 11, 12, 11);
            match mark {
                Icon::Complex => {
                    line(8, 4, 8 + 1, 4);
                    line(8, 4 + 1, 8 + 1, 4 + 1);
                    line(2, 11, 9, 5);
                }
                Icon::Polynomial => {
                    line(3, 9, 5, 5);
                    line(5, 5, 8, 9);
                    line(8, 9, 12, 1);
                }
                Icon::Graph => {
                    line(3, 8, 6, 4);
                    line(6, 4, 9, 7);
                    line(9, 7, 12, 3);
                }
                _ => line(3, 9, 12, 2),
            }
        }
        Icon::Parabola => {
            line(1, 1, 3, 8);
            line(3, 8, 6, 11);
            line(6, 11, 9, 8);
            line(9, 8, 11, 1);
        }
        Icon::Roots => {
            line(0, 7, 3, 7);
            line(3, 7, 5, 11);
            line(5, 11, 8, 2);
            line(8, 2, 12, 2);
        }
        Icon::Divide => {
            line(1, 6, 12, 6);
            line(5, 2, 5 + 1, 2);
            line(5, 2 + 1, 5 + 1, 2 + 1);
            line(5, 10, 5 + 1, 10);
            line(5, 10 + 1, 5 + 1, 10 + 1);
        }
        Icon::Powers => {
            line(1, 12, 6, 6);
            line(1, 6, 6, 12);
            line(8, 6, 12, 2);
            line(8, 6, 12, 6);
            line(8, 1, 12, 1);
        }
        Icon::Systems => {
            line(1, 1, 11, 12);
            line(1, 11, 11, 2);
            line(5, 5, 5 + 1, 5);
            line(5, 5 + 1, 5 + 1, 5 + 1);
        }
        Icon::Inequality => {
            line(10, 1, 2, 5);
            line(2, 5, 10, 9);
            line(2, 12, 10, 12);
        }
        Icon::Factor => {
            line(4, 1, 1, 4);
            line(1, 4, 1, 9);
            line(1, 9, 4, 12);
            line(8, 1, 11, 4);
            line(11, 4, 11, 9);
            line(11, 9, 8, 12);
        }
        Icon::Function => {
            line(5, 3, 3, 12);
            line(5, 3, 9, 1);
            line(1, 6, 9, 6);
        }
        Icon::Symbols => {
            line(1, 6, 11, 6);
            line(6, 1, 6, 11);
        }
        Icon::Numbers => {
            line(4, 1, 2, 12);
            line(9, 1, 7, 12);
            line(1, 4, 11, 4);
            line(0, 9, 10, 9);
        }
    }
}
