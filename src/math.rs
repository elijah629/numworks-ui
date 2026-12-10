//! Bounded math typesetting and caret geometry for fixed-size displays.
use crate::theme as ui;
// Pixel-continuous line: advance by columns and fill the complete interval
// between two neighboring samples so steep stems do not look like dotted lines.
fn fraction_gap(small: bool) -> i32 {
    if small {
        2
    } else {
        3
    }
}

fn stroke(p: impl MathCanvas, (x0, y0): (i32, i32), (x1, y1): (i32, i32), fg: u16) {
    let distance = x1 - x0;
    if distance <= 0 {
        p.fill(x0, y0.min(y1), 1, (y1 - y0).abs() + 1, fg);
        return;
    }
    let mut previous = y0;
    for dx in 0..=distance {
        let next = y0 + (y1 - y0) * dx / distance;
        p.fill(
            x0 + dx,
            previous.min(next),
            1,
            (previous - next).abs() + 1,
            fg,
        );
        previous = next;
    }
}

pub trait MathCanvas: Copy {
    fn fill(self, x: i32, y: i32, width: i32, height: i32, color: u16);
    fn text_font(self, text: &str, x: i32, y: i32, fg: u16, bg: u16, small: bool);
}

fn text_width(text: &str, small: bool) -> i16 {
    match text {
        "pi" | "π" => {
            if small {
                7
            } else {
                10
            }
        }
        "infinity" => 12,
        "ℝ" => if small { 7 } else { 10 },
        "∪" => if small { 7 } else { 10 },
        "<=" | ">=" | "!=" | "->" | "=>" => {
            if small {
                9
            } else {
                10
            }
        }
        "+/-" => {
            if small {
                7
            } else {
                9
            }
        }
        _ => text.chars().count() as i16 * if small { 5 } else { 7 },
    }
}

fn draw_pi(p: impl MathCanvas, x: i32, y: i32, small: bool, fg: u16) {
    // Optical sizes rather than scaling: the cap has a left entry stroke,
    // and the legs taper outward even inside a fraction or exponent.
    const NORMAL: &[u16] = &[
        0b001111111,
        0b011111111,
        0b110100100,
        0b000100100,
        0b000100100,
        0b001100100,
        0b001000100,
        0b011000110,
        0b010000011,
    ];
    const COMPACT: &[u16] = &[0b011111, 0b111111, 0b001010, 0b001010, 0b011010, 0b010011];
    let (rows, columns, top) = if small {
        (COMPACT, 6, y - 4)
    } else {
        (NORMAL, 9, y - 5)
    };
    for (dy, &row) in rows.iter().enumerate() {
        let mut col = 0;
        while col < columns {
            if row & (1 << (columns - 1 - col)) == 0 {
                col += 1;
                continue;
            }
            let start = col;
            while col < columns && row & (1 << (columns - 1 - col)) != 0 {
                col += 1;
            }
            p.fill(x + start, top + dy as i32, col - start, 1, fg);
        }
    }
}

pub type Id = u8;
#[derive(Clone, Copy)]
enum Kind {
    Empty,
    Text,
    Row(Id, Id),
    Fraction(Id, Id),
    Power(Id, Id),
    Group(Id),
    Hidden(Id),
    Root(Id),
    Call(Id),
    Matrix(Id),
    GridLink(Id, Id),
}
#[derive(Clone, Copy)]
pub struct Node {
    kind: Kind,
    start: u8,
    end: u8,
    marker: u8,
    pub width: i16,
    pub up: i16,
    pub down: i16,
    small: bool,
}
const EMPTY: Node = Node {
    kind: Kind::Empty,
    start: 0,
    end: 0,
    marker: 0,
    width: 8,
    up: 7,
    down: 7,
    small: false,
};
pub struct Layout<'a> {
    source: &'a str,
    nodes: [Node; 240],
    len: u8,
    pos: usize,
    selection: (u8, u8),
    on_overflow: Option<fn()>,
}
impl<'a> Layout<'a> {
    pub fn new(source: &'a str) -> Self {
        let mut end = source.len().min(255);
        while !source.is_char_boundary(end) {
            end -= 1;
        }
        let source = &source[..end];
        Self {
            source,
            nodes: [EMPTY; 240],
            len: 1,
            pos: 0,
            selection: (0, 0),
            on_overflow: None,
        }
    }
    pub fn with_overflow(mut self, callback: fn()) -> Self {
        self.on_overflow = Some(callback);
        self
    }
    pub fn select(&mut self, start: u8, end: u8) {
        self.selection = (start, end);
    }
    pub fn consumed(&self) -> usize {
        self.pos
    }
    pub fn used_nodes(&self) -> usize {
        self.len as usize
    }
    pub fn contains_fraction(&self) -> bool {
        self.nodes[..self.used_nodes()]
            .iter()
            .any(|n| matches!(n.kind, Kind::Fraction(..)))
    }
    pub fn node_capacity(&self) -> usize {
        self.nodes.len()
    }
    pub fn node(&self, id: Id) -> Node {
        self.nodes.get(id as usize).copied().unwrap_or(EMPTY)
    }
    fn add(&mut self, n: Node) -> Id {
        if self.len as usize >= self.nodes.len() {
            // The reserved empty node is always valid and cannot reference itself.
            // Ask the controller to return to firmware before any further input.
            if let Some(fail) = self.on_overflow {
                fail();
            }
            self.pos = self.source.len();
            return 0;
        }
        let id = self.len;
        self.nodes[id as usize] = n;
        self.len += 1;
        id
    }
    fn empty(&mut self) -> Id {
        self.add(Node {
            start: self.pos as u8,
            end: self.pos as u8,
            ..EMPTY
        })
    }
    fn row(&mut self, a: Id, b: Id) -> Id {
        let (x, y) = (self.node(a), self.node(b));
        self.add(Node {
            kind: Kind::Row(a, b),
            start: x.start,
            end: y.end,
            width: x.width + y.width,
            up: x.up.max(y.up),
            down: x.down.max(y.down),
            ..EMPTY
        })
    }
    fn matrix(&mut self, depth: u8) -> Option<Id> {
        const LIMIT: usize = 6;
        const COLUMN_GAP: i16 = 8;
        const ROW_GAP: i16 = 4;
        let start = self.pos;
        self.pos += 1;
        let mut grid = [[0; LIMIT]; LIMIT];
        let mut widths = [0; LIMIT];
        let mut heights = [(0, 0); LIMIT];
        let mut rows = 0;
        let mut cols = 0;
        let mut total_height = 0;
        loop {
            if rows == LIMIT || self.source.as_bytes().get(self.pos) != Some(&b'[') {
                return None;
            }
            self.pos += 1;
            let mut c = 0;
            loop {
                if c == LIMIT { return None; }
                let begin = self.pos;
                let cell = self.expression_until(depth + 1, true);
                if self.pos == begin { return None; }
                grid[rows][c] = cell;
                let n = self.node(cell);
                widths[c] = widths[c].max(n.width);
                heights[rows].0 = heights[rows].0.max(n.up);
                heights[rows].1 = heights[rows].1.max(n.down);
                c += 1;
                match self.source.as_bytes().get(self.pos) {
                    Some(b',') => self.pos += 1,
                    Some(b']') => { self.pos += 1; break; }
                    _ => return None,
                }
            }
            if rows > 0 && cols != c { return None; }
            cols = c;
            total_height += heights[rows].0 + heights[rows].1 + ROW_GAP;
            rows += 1;
            match self.source.as_bytes().get(self.pos) {
                Some(b',') => self.pos += 1,
                Some(b']') => { self.pos += 1; break; }
                _ => return None,
            }
        }
        // Rows and cells reuse the normal node pool; no second layout buffer.
        let mut first_row = 0;
        for r in (0..rows).rev() {
            let mut first_cell = 0;
            for c in (0..cols).rev() {
                first_cell = self.add(Node {
                    kind: Kind::GridLink(grid[r][c], first_cell),
                    width: widths[c] + COLUMN_GAP,
                    ..EMPTY
                });
            }
            first_row = self.add(Node {
                kind: Kind::GridLink(first_cell, first_row),
                up: heights[r].0,
                down: heights[r].1 + ROW_GAP,
                ..EMPTY
            });
        }
        Some(self.add(Node {
            kind: Kind::Matrix(first_row),
            start: start as u8,
            end: self.pos as u8,
            width: widths[..cols].iter().sum::<i16>() + (cols as i16 - 1) * COLUMN_GAP + 14,
            up: total_height / 2,
            down: total_height - total_height / 2,
            marker: b'[',
            ..EMPTY
        }))
    }

    fn matrix_cells(&self, mut row: Id, x: i32, mut top: i32, mut visit: impl FnMut(Id, i32, i32)) {
        while let Kind::GridLink(mut cell, next_row) = self.node(row).kind {
            let r = self.node(row);
            let y = top + i32::from(r.up) + 1;
            let mut left = x + 7;
            while let Kind::GridLink(value, next_cell) = self.node(cell).kind {
                let w = self.node(cell).width;
                visit(value, left + i32::from(w - 8 - self.node(value).width) / 2, y);
                left += i32::from(w);
                cell = next_cell;
            }
            top += i32::from(r.up + r.down);
            row = next_row;
        }
    }

    fn atom(&mut self, depth: u8) -> Id {
        let start = self.pos;
        if start == self.source.len()
            || (depth > 0 && matches!(self.source.as_bytes()[start], b')' | b']' | b'}'))
        {
            return self.empty();
        }
        if depth < 10 && self.source[start..].starts_with("[[")
            && self.source.as_bytes().get(start + 2) != Some(&b'[')
        {
            let saved_len = self.len;
            if let Some(matrix) = self.matrix(depth) {
                return matrix;
            }
            self.pos = start;
            self.len = saved_len;
        }
        let c = self.source.as_bytes()[start];
        if self.source[start..].starts_with("+/-") {
            self.pos += 3;
            return self.add(Node {
                kind: Kind::Text,
                start: start as u8,
                end: self.pos as u8,
                width: text_width("+/-", false),
                ..EMPTY
            });
        }
        if ["<=", ">=", "!=", "->", "=>"]
            .iter()
            .any(|symbol| self.source[start..].starts_with(symbol))
        {
            self.pos += 2;
            return self.add(Node {
                kind: Kind::Text,
                start: start as u8,
                end: self.pos as u8,
                width: text_width(&self.source[start..self.pos], false),
                ..EMPTY
            });
        }
        self.pos += 1;
        if !c.is_ascii() {
            while !self.source.is_char_boundary(self.pos) {
                self.pos += 1;
            }
        }
        let cancel = c == b'~' && self.source.as_bytes().get(self.pos) == Some(&b'(');
        if (matches!(c, b'(' | b'[' | b'{') || cancel) && depth < 12 {
            if cancel {
                self.pos += 1;
            }
            let a = self.expression(depth + 1);
            if self
                .source
                .as_bytes()
                .get(self.pos)
                .is_some_and(|v| matches!(v, b')' | b']' | b'}'))
            {
                self.pos += 1;
            }
            let n = self.node(a);
            return self.add(Node {
                kind: Kind::Group(a),
                start: start as u8,
                end: self.pos as u8,
                width: n.width + if cancel { 0 } else { 14 },
                up: n.up,
                down: n.down,
                marker: c,
                small: false,
            });
        }
        if c.is_ascii_alphabetic() {
            while self
                .source
                .as_bytes()
                .get(self.pos)
                .is_some_and(u8::is_ascii_alphabetic)
            {
                self.pos += 1;
            }
            // pi followed by parentheses is still the constant, not a function name.
            if &self.source[start..self.pos] != "pi"
                && self.source.as_bytes().get(self.pos) == Some(&b'(')
                && depth < 12
            {
                let name_end = self.pos;
                let group = self.atom(depth + 1);
                let child = match self.node(group).kind {
                    Kind::Group(a) => a,
                    _ => group,
                };
                let name = &self.source[start..name_end];
                if name == "exp" {
                    let e = self.add(Node {
                        kind: Kind::Text,
                        start: start as u8,
                        end: start as u8 + 1,
                        width: text_width("e", false),
                        ..EMPTY
                    });
                    self.compact(child);
                    let (base, exponent) = (self.node(e), self.node(child));
                    return self.add(Node {
                        kind: Kind::Power(e, child),
                        start: start as u8,
                        end: self.pos as u8,
                        marker: name_end as u8,
                        width: base.width + exponent.width,
                        up: base.up + exponent.up + exponent.down - 2,
                        down: base.down,
                        small: false,
                    });
                }
                let n = self.node(child);
                let (kind, marker, added_width) = match name {
                    "sqrt" => (Kind::Root(child), 0, 14),
                    "cbrt" => (Kind::Root(child), b'3', 18),
                    "abs" => (Kind::Group(child), b'|', 14),
                    "floor" => (Kind::Group(child), b'f', 14),
                    "ceil" => (Kind::Group(child), b'c', 14),
                    _ => (Kind::Call(child), name_end as u8, (name_end - start) as i16 * 7 + 14),
                };
                let root = matches!(kind, Kind::Root(_));
                return self.add(Node {
                    kind,
                    start: start as u8,
                    end: self.pos as u8,
                    marker,
                    width: n.width + added_width,
                    up: n.up + if root { 3 } else { 0 },
                    down: if root { n.down.max(5) } else { n.down },
                    small: false,
                });
            }
        } else if c.is_ascii_digit() || c == b'.' {
            while self
                .source
                .as_bytes()
                .get(self.pos)
                .is_some_and(|c| c.is_ascii_digit() || *c == b'.')
            {
                self.pos += 1;
            }
        }
        self.add(Node {
            kind: Kind::Text,
            start: start as u8,
            end: self.pos as u8,
            width: text_width(&self.source[start..self.pos], false),
            ..EMPTY
        })
    }
    fn hide_group(&mut self, id: Id) {
        let n = self.node(id);
        if let Kind::Group(a) = n.kind {
            if matches!(n.marker, b'~' | b'|' | b'f' | b'c') {
                return;
            }
            let child = self.node(a);
            self.nodes[id as usize] = Node {
                kind: Kind::Hidden(a),
                width: child.width,
                up: child.up,
                down: child.down,
                ..n
            };
        }
    }
    pub fn closing(&self, n: Node) -> &'static str {
        if matches!(n.kind, Kind::Group(_)) {
            match n.marker {
                b'|' => return "|",
                b'f' => return "⌋",
                b'c' => return "⌉",
                _ => {}
            }
        }
        match self.source.as_bytes().get(n.end.saturating_sub(1) as usize) {
            Some(b')') => ")",
            Some(b']') => "]",
            Some(b'}') => "}",
            _ => match n.marker {
                b'[' => "]",
                b'{' => "}",
                _ => ")",
            },
        }
    }
    pub fn compact(&mut self, id: Id) {
        let mut n = self.node(id);
        n.small = true;
        match n.kind {
            Kind::Matrix(_) | Kind::GridLink(..) => return,
            Kind::Text => {
                let token = &self.source[n.start as usize..n.end as usize];
                n.width = text_width(token, true);
                n.up = 4;
                n.down = 4;
            }
            Kind::Empty => {
                n.width = 6;
                n.up = 4;
                n.down = 4;
            }
            Kind::Row(a, b) => {
                self.compact(a);
                self.compact(b);
                let (x, y) = (self.node(a), self.node(b));
                n.width = x.width + y.width;
                n.up = x.up.max(y.up);
                n.down = x.down.max(y.down);
            }
            Kind::Fraction(a, b) => {
                self.compact(a);
                self.compact(b);
                let (x, y) = (self.node(a), self.node(b));
                n.width = x.width.max(y.width) + 4;
                n.up = x.up + x.down + 2;
                n.down = y.up + y.down + 2;
            }
            Kind::Power(a, b) => {
                self.compact(a);
                self.compact(b);
                let (x, y) = (self.node(a), self.node(b));
                n.width = x.width + y.width;
                n.up = x.up + y.up + y.down - 2;
                n.down = x.down;
            }
            Kind::Group(a) | Kind::Hidden(a) | Kind::Root(a) | Kind::Call(a) => {
                self.compact(a);
                let c = self.node(a);
                n.width = c.width
                    + match n.kind {
                        Kind::Hidden(_) => 0,
                        Kind::Group(_) if n.marker == b'~' => 0,
                        Kind::Root(_) => 10 + if n.marker == b'3' { 3 } else { 0 },
                        Kind::Call(_) => (n.marker - n.start) as i16 * 5 + 10,
                        _ => 10,
                    };
                n.up = c.up
                    + if matches!(n.kind, Kind::Root(_)) {
                        3
                    } else {
                        0
                    };
                n.down = if matches!(n.kind, Kind::Root(_)) {
                    c.down.max(4)
                } else {
                    c.down
                };
            }
        }
        self.nodes[id as usize] = n;
    }
    fn operator(&mut self, operator: u8) -> Option<usize> {
        let bytes = self.source.as_bytes();
        let mut at = self.pos;
        while bytes.get(at) == Some(&b' ') {
            at += 1;
        }
        if bytes.get(at) != Some(&operator) {
            return None;
        }
        self.pos = at + 1;
        while bytes.get(self.pos) == Some(&b' ') {
            self.pos += 1;
        }
        Some(at)
    }

    fn power(&mut self, depth: u8) -> Id {
        let a = self.atom(depth);
        let Some(marker) = self.operator(b'^') else {
            return a;
        };
        let mut b = self.atom(depth);
        if matches!(
            self.source.as_bytes().get(self.node(b).start as usize),
            Some(b'-' | b'+')
        ) && self.pos < self.source.len()
        {
            let c = self.atom(depth);
            b = self.row(b, c);
        }
        self.hide_group(b);
        self.compact(b);
        let (x, y) = (self.node(a), self.node(b));
        self.add(Node {
            kind: Kind::Power(a, b),
            start: x.start,
            end: y.end,
            marker: marker as u8,
            width: x.width + y.width,
            up: x.up + y.up + y.down - 2,
            down: x.down,
            small: false,
        })
    }
    fn fraction(&mut self, depth: u8) -> Id {
        let mut a = self.power(depth);
        while let Some(marker) = self.operator(b'/') {
            let mut b = self.power(depth);
            if matches!(
                self.source.as_bytes().get(self.node(b).start as usize),
                Some(b'-' | b'+')
            ) && self.pos < self.source.len()
            {
                let c = self.power(depth);
                b = self.row(b, c);
            }
            self.hide_group(a);
            self.hide_group(b);
            let (x, y) = (self.node(a), self.node(b));
            a = self.add(Node {
                kind: Kind::Fraction(a, b),
                start: x.start,
                end: y.end,
                marker: marker as u8,
                width: x.width.max(y.width) + 6,
                up: x.up + x.down + 3,
                down: y.up + y.down + 3,
                small: false,
            });
        }
        a
    }
    pub fn expression(&mut self, depth: u8) -> Id {
        self.expression_until(depth, false)
    }

    fn expression_until(&mut self, depth: u8, comma: bool) -> Id {
        let mut root = None;
        while self.pos < self.source.len() {
            let byte = self.source.as_bytes()[self.pos];
            if (depth > 0 && matches!(byte, b')' | b']' | b'}')) || (comma && byte == b',') {
                break;
            }
            let b = self.fraction(depth);
            root = Some(match root {
                Some(a) => self.row(a, b),
                None => b,
            });
        }
        root.unwrap_or_else(|| self.empty())
    }
    pub fn cursor(&self, id: Id, cursor: usize, x: i32, y: i32) -> (i32, i32) {
        let n = self.node(id);
        let w = n.width as i32;
        let char_width = if n.small { 5 } else { 7 };
        match n.kind {
            Kind::Row(a, b) => {
                if cursor < self.node(b).start as usize {
                    self.cursor(a, cursor, x, y)
                } else {
                    self.cursor(b, cursor, x + self.node(a).width as i32, y)
                }
            }
            Kind::Group(a) | Kind::Hidden(a) | Kind::Root(a) | Kind::Call(a) => {
                if cursor <= n.start as usize {
                    return (x, y);
                }
                if cursor >= n.end as usize {
                    return (x + w, y);
                }
                let offset = match n.kind {
                    Kind::Hidden(_) => 0,
                    Kind::Root(_) => (if n.small { 10 } else { 14 })
                        + if n.marker == b'3' { if n.small { 3 } else { 4 } } else { 0 },
                    Kind::Call(_) => (n.marker - n.start) as i32 * char_width + char_width,
                    _ => char_width,
                };
                self.cursor(a, cursor, x + offset, y)
            }
            Kind::Fraction(a, b) => {
                if cursor >= n.end as usize {
                    return (x + w, y);
                }
                let child = if cursor <= n.marker as usize { a } else { b };
                let c = self.node(child);
                self.cursor(
                    child,
                    cursor,
                    x + (w - c.width as i32) / 2,
                    if child == a {
                        y - fraction_gap(n.small) - c.down as i32
                    } else {
                        y + fraction_gap(n.small) + c.up as i32
                    },
                )
            }
            Kind::Power(a, b) => {
                if cursor >= n.end as usize {
                    return (x + w, y);
                }
                if cursor <= n.marker as usize {
                    self.cursor(a, cursor, x, y)
                } else {
                    self.cursor(
                        b,
                        cursor,
                        x + self.node(a).width as i32,
                        y - self.node(a).up as i32 - self.node(b).down as i32 + 2,
                    )
                }
            }
            Kind::Matrix(rows) => {
                if cursor <= n.start as usize { return (x, y); }
                if cursor >= n.end as usize { return (x + w, y); }
                let mut located = None;
                let mut distance = usize::MAX;
                self.matrix_cells(rows, x, y - i32::from(n.up), |cell, cx, cy| {
                    let m = self.node(cell);
                    let delta = cursor.saturating_sub(m.end as usize)
                        + (m.start as usize).saturating_sub(cursor);
                    if delta < distance {
                        distance = delta;
                        located = Some((cell, cx, cy));
                    }
                });
                match located {
                    Some((cell, cx, cy)) => self.cursor(cell, cursor, cx, cy),
                    None => (x, y),
                }
            }
            Kind::GridLink(..) => (x, y),
            Kind::Text => {
                let source = &self.source[n.start as usize..n.end as usize];
                let local = cursor.saturating_sub(n.start as usize).min(source.len());
                let glyphs = source.chars().count() as i32;
                let prefix = source
                    .char_indices()
                    .take_while(|&(i, _)| i < local)
                    .count() as i32;
                (x + prefix * w / glyphs.max(1), y)
            }
            Kind::Empty => (x, y),
        }
    }
    fn inner_range(&self, id: Id) -> (usize, usize) {
        let n = self.node(id);
        match n.kind {
            Kind::Group(a) | Kind::Hidden(a) | Kind::Root(a) | Kind::Call(a) => self.inner_range(a),
            _ => (n.start as usize, n.end as usize),
        }
    }
    pub fn vertical_region(&self, id: Id, cursor: usize, down: bool) -> Option<(usize, usize)> {
        let n = self.node(id);
        match n.kind {
            Kind::Row(a, b) => self.vertical_region(
                if cursor < self.node(b).start as usize {
                    a
                } else {
                    b
                },
                cursor,
                down,
            ),
            Kind::Group(a) | Kind::Hidden(a) | Kind::Root(a) | Kind::Call(a) => {
                self.vertical_region(a, cursor, down)
            }
            Kind::Fraction(a, b) | Kind::Power(a, b) => {
                if cursor >= n.end as usize {
                    return (cursor == n.end as usize && matches!(n.kind, Kind::Fraction(..)))
                        .then(|| self.inner_range(if down { b } else { a }));
                }
                let left = cursor <= n.marker as usize;
                let child = if left { a } else { b };
                if let Some(region) = self.vertical_region(child, cursor, down) {
                    return Some(region);
                }
                let target = match (n.kind, left, down) {
                    (Kind::Fraction(..), true, true) => b,
                    (Kind::Fraction(..), false, false) => a,
                    (Kind::Power(..), true, false) => b,
                    (Kind::Power(..), false, true) => a,
                    _ => return None,
                };
                Some(self.inner_range(target))
            }
            _ => None,
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn delimiter(
        &self,
        p: impl MathCanvas,
        token: &str,
        x: i32,
        y: i32,
        n: Node,
        fg: u16,
        bg: u16,
    ) {
        if matches!(token, "|" | "⌊" | "⌋" | "⌈" | "⌉") {
            let width = if n.small { 5 } else { 7 };
            let top = y - i32::from(n.up);
            let bottom = y + i32::from(n.down) - 1;
            let left = matches!(token, "⌊" | "⌈");
            let stem = if token == "|" { width / 2 } else if left { 1 } else { width - 2 };
            p.fill(x + stem, top, 1, bottom - top + 1, fg);
            if token != "|" {
                let edge = if matches!(token, "⌈" | "⌉") { top } else { bottom };
                p.fill(x + if left { stem } else { 0 }, edge, width - 1, 1, fg);
            }
            return;
        }
        let normal_height = if n.small { 8 } else { 14 };
        if n.up + n.down <= normal_height + 2 || !matches!(token, "(" | ")" | "[" | "]" | "{" | "}")
        {
            p.text_font(token, x, y - if n.small { 4 } else { 7 }, fg, bg, n.small);
            return;
        }
        let (inside, outside) = if matches!(token, "(" | "[" | "{") {
            (4, 1)
        } else {
            (1, 4)
        };
        let top = y - i32::from(n.up);
        let bottom = y + i32::from(n.down) - 1;
        let mid = (top + bottom) / 2;
        match token {
            "(" | ")" => {
                let bend = 4;
                let (x1, x2) = (x + inside, x + outside);
                for (a, b, c, d) in [
                    (x1, top, x2, top + bend),
                    (x2, top + bend, x2, bottom - bend),
                    (x2, bottom - bend, x1, bottom),
                ] {
                    if a <= c {
                        stroke(p, (a, b), (c, d), fg);
                    } else {
                        stroke(p, (c, d), (a, b), fg);
                    }
                }
            }
            "{" | "}" => {
                let edge = if inside > outside {
                    outside + 1
                } else {
                    outside - 1
                };
                p.fill(x + edge, top + 2, 1, mid - top - 2, fg);
                p.fill(x + edge, mid + 1, 1, bottom - mid - 2, fg);
                p.fill(x + inside.min(edge), top, 1 + (inside - edge).abs(), 1, fg);
                p.fill(
                    x + inside.min(edge),
                    bottom,
                    1 + (inside - edge).abs(),
                    1,
                    fg,
                );
                p.fill(
                    x + outside.min(edge),
                    mid,
                    1 + (outside - edge).abs(),
                    1,
                    fg,
                );
                p.fill(x + edge, top + 1, 1, 1, fg);
                p.fill(x + edge, bottom - 1, 1, 1, fg);
            }
            _ => {
                p.fill(x + outside, top, 1, bottom - top + 1, fg);
                p.fill(
                    x + inside.min(outside),
                    top,
                    1 + (inside - outside).abs(),
                    1,
                    fg,
                );
                p.fill(
                    x + inside.min(outside),
                    bottom,
                    1 + (inside - outside).abs(),
                    1,
                    fg,
                );
            }
        }
    }

    pub fn draw(&self, id: Id, x: i32, y: i32, p: impl MathCanvas, fg: u16, bg: u16) {
        let n = self.node(id);
        let w = n.width as i32;
        let char_width = if n.small { 5 } else { 7 };
        let selected = self.selection.0 < self.selection.1
            && n.start >= self.selection.0
            && n.end <= self.selection.1;
        let bg = if selected {
            p.fill(x, y - n.up as i32, w, (n.up + n.down) as i32, ui::BLUE);
            ui::BLUE
        } else {
            bg
        };
        match n.kind {
            Kind::Row(a, b) => {
                self.draw(a, x, y, p, fg, bg);
                self.draw(b, x + self.node(a).width as i32, y, p, fg, bg);
            }
            Kind::Fraction(a, b) => {
                self.draw(
                    a,
                    x + (w - self.node(a).width as i32) / 2,
                    y - fraction_gap(n.small) - self.node(a).down as i32,
                    p,
                    fg,
                    bg,
                );
                p.fill(x, y, w, 1, fg);
                self.draw(
                    b,
                    x + (w - self.node(b).width as i32) / 2,
                    y + fraction_gap(n.small) + self.node(b).up as i32,
                    p,
                    fg,
                    bg,
                );
            }
            Kind::Power(a, b) => {
                self.draw(a, x, y, p, fg, bg);
                self.draw(
                    b,
                    x + self.node(a).width as i32,
                    y - self.node(a).up as i32 - self.node(b).down as i32 + 2,
                    p,
                    fg,
                    bg,
                );
            }
            Kind::Group(a) if n.marker == b'~' => {
                self.draw(a, x, y, p, fg, bg);
                let step = w.max(1);
                for dx in 0..w {
                    p.fill(
                        x + dx,
                        y + n.down as i32 - 1 - dx * (n.down + n.up - 1) as i32 / step,
                        1,
                        1,
                        ui::RED,
                    );
                }
            }
            Kind::Group(a) => {
                let left = match n.marker {
                    b'[' => "[",
                    b'{' => "{",
                    b'|' => "|",
                    b'f' => "⌊",
                    b'c' => "⌈",
                    _ => "(",
                };
                let right = self.closing(n);
                self.delimiter(p, left, x, y, n, fg, bg);
                self.draw(a, x + char_width, y, p, fg, bg);
                self.delimiter(p, right, x + w - char_width, y, n, fg, bg);
            }
            Kind::Hidden(a) => self.draw(a, x, y, p, fg, bg),
            Kind::Root(a) => {
                let top = y - i32::from(n.up);
                let (tick, knee, stem, low, inset) = if n.small {
                    (1, 3, 7, 3, 10)
                } else {
                    (2, 5, 10, 4, 14)
                };
                // Follow the hook through to the vinculum, including when a
                // fraction or a second radical makes the radicand taller.
                let index = if n.marker == b'3' { if n.small { 3 } else { 4 } } else { 0 };
                if index != 0 {
                    p.text_font("3", x, y - 7, fg, bg, true);
                }
                let root = x + index;
                stroke(p, (root, y + 1), (root + tick, y - 1), fg);
                stroke(p, (root + tick, y - 1), (root + knee, y + low), fg);
                stroke(p, (root + knee, y + low), (root + stem, top), fg);
                p.fill(root + stem, top, w - index - stem, 1, fg);
                self.draw(a, root + inset, y, p, fg, bg);
            }
            Kind::Call(a) => {
                p.text_font(
                    &self.source[n.start as usize..n.marker as usize],
                    x,
                    y - if n.small { 4 } else { 7 },
                    fg,
                    bg,
                    n.small,
                );
                let offset = (n.marker - n.start) as i32 * char_width;
                self.delimiter(p, "(", x + offset, y, n, fg, bg);
                self.draw(a, x + offset + char_width, y, p, fg, bg);
                self.delimiter(p, ")", x + w - char_width, y, n, fg, bg);
            }
            Kind::Matrix(rows) => {
                self.delimiter(p, "[", x, y, n, fg, bg);
                self.matrix_cells(rows, x, y - i32::from(n.up), |cell, cx, cy| {
                    self.draw(cell, cx, cy, p, fg, bg);
                });
                self.delimiter(p, "]", x + w - char_width, y, n, fg, bg);
            }
            Kind::GridLink(..) => {}
            Kind::Text => {
                let text = &self.source[n.start as usize..n.end as usize];
                if text == "+/-" {
                    let center = x + char_width / 2;
                    p.fill(x + 1, y - 4, char_width - 2, 1, fg);
                    p.fill(center, y - 6, 1, 5, fg);
                    p.fill(x + 1, y + 3, char_width - 2, 1, fg);
                } else if text == "infinity" {
                    for (dx, dy) in [
                        (0, 0),
                        (1, -1),
                        (2, -2),
                        (3, -2),
                        (4, -1),
                        (5, 0),
                        (6, 1),
                        (7, 2),
                        (8, 2),
                        (9, 1),
                        (10, 0),
                        (9, -1),
                        (8, -2),
                        (7, -2),
                        (6, -1),
                        (4, 1),
                        (3, 2),
                        (2, 2),
                        (1, 1),
                    ] {
                        p.fill(x + dx, y + dy, 1, 1, fg);
                    }
                } else if text == "∪" {
                    let width = w - 2;
                    let height = if n.small { 4 } else { 7 };
                    let top = y - height + 2;
                    p.fill(x + 1, top, 1, height - 2, fg);
                    p.fill(x + width, top, 1, height - 2, fg);
                    p.fill(x + 2, top + height - 2, 1, 1, fg);
                    p.fill(x + width - 1, top + height - 2, 1, 1, fg);
                    p.fill(x + 3, top + height - 1, width - 4, 1, fg);
                } else if text == "ℝ" {
                    let glyph: &[u16] = if n.small {
                        &[0b111110, 0b101001, 0b101001, 0b111110, 0b101010, 0b101001]
                    } else {
                        &[
                            0b111111100, 0b101000010, 0b101000001, 0b101000001,
                            0b111111110, 0b101010000, 0b101001000, 0b101000100,
                            0b101000010, 0b101000001,
                        ]
                    };
                    let width = w - 1;
                    let top = y - if n.small { 4 } else { 7 };
                    for (row, &bits) in glyph.iter().enumerate() {
                        for col in 0..width {
                            if bits & (1 << (width - 1 - col)) != 0 {
                                p.fill(x + col, top + row as i32, 1, 1, fg);
                            }
                        }
                    }
                } else if matches!(text, "<=" | ">=" | "!=" | "->" | "=>") {
                    let width = w.min(10);
                    if matches!(text, "->" | "=>" | "!=") {
                        p.fill(x + 1, y, width - 2, 1, fg);
                        if text != "->" {
                            p.fill(x + 1, y - 2, width - 2, 1, fg);
                        }
                        for step in 0..4 {
                            if text == "!=" {
                                p.fill(x + 2 + step, y + 2 - step * 2, 1, 2, fg);
                            } else {
                                p.fill(x + width - 1 - step, y - step, 1, 1, fg);
                                p.fill(x + width - 1 - step, y + step, 1, 1, fg);
                            }
                        }
                    } else {
                        let left = text == "<=";
                        for step in 0..4 {
                            let px = if left {
                                x + 1 + step
                            } else {
                                x + width - 2 - step
                            };
                            p.fill(px, y - 2 - step, 1, 1, fg);
                            p.fill(px, y - 2 + step, 1, 1, fg);
                        }
                        p.fill(x + 1, y + 3, width - 2, 1, fg);
                    }
                } else if matches!(text, "pi" | "π") {
                    draw_pi(p, x, y, n.small, fg);
                } else if text == "*" {
                    for d in 0..5 {
                        p.fill(x + 1 + d, y - 4 + d, 1, 1, fg);
                        p.fill(x + 5 - d, y - 4 + d, 1, 1, fg);
                    }
                } else {
                    p.text_font(text, x, y - if n.small { 4 } else { 7 }, fg, bg, n.small);
                }
            }
            Kind::Empty => {
                p.fill(x, y - 5, 7, 1, ui::MUTED);
                p.fill(x, y + 5, 7, 1, ui::MUTED);
                p.fill(x, y - 5, 1, 10, ui::MUTED);
                p.fill(x + 6, y - 5, 1, 10, ui::MUTED);
            }
        }
    }
}

use crate::editor::Editor;

#[derive(Clone, Copy)]
pub struct FieldBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}
/// Select a size without maintaining a second set of glyphs or rules.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MathSize {
    Normal,
    Compact,
    FitWidth(i32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MathMetrics {
    pub width: i32,
    pub ascent: i32,
    pub descent: i32,
}

impl MathMetrics {
    pub fn height(self) -> i32 {
        self.ascent + self.descent
    }
}

/// A prepared equation shared by editors, read-only reports and diagrams.
/// Build once, then measure, draw, or locate its caret without parsing again.
pub struct MathView<'a> {
    layout: Layout<'a>,
    root: Id,
}

impl<'a> MathView<'a> {
    #[inline(never)]
    pub fn prepare(source: &'a str, size: MathSize, on_overflow: fn()) -> Self {
        let mut layout = Layout::new(source).with_overflow(on_overflow);
        let root = layout.expression(0);
        if match size {
            MathSize::Normal => false,
            MathSize::Compact => true,
            MathSize::FitWidth(width) => i32::from(layout.node(root).width) > width,
        } {
            layout.compact(root);
        }
        Self { layout, root }
    }

    pub fn metrics(&self) -> MathMetrics {
        let node = self.layout.node(self.root);
        MathMetrics {
            width: i32::from(node.width),
            ascent: i32::from(node.up),
            descent: i32::from(node.down),
        }
    }

    /// Draw at a mathematical baseline. The canvas owns clipping.
    pub fn paint(&self, canvas: impl MathCanvas, (x, baseline): (i32, i32), (fg, bg): (u16, u16)) {
        self.layout.draw(self.root, x, baseline, canvas, fg, bg);
    }

    pub fn caret(&self, offset: usize) -> (i32, i32) {
        self.layout.cursor(self.root, offset, 0, 0)
    }

    pub fn vertical_region(&self, offset: usize, down: bool) -> Option<(usize, usize)> {
        self.layout.vertical_region(self.root, offset, down)
    }

    /// Build the editable view using the same equation layout and paint path.
    pub fn for_editor(source: &'a str, editor: &Editor, active: bool, on_overflow: fn()) -> Self {
        let mut view = Self::prepare(source, MathSize::Normal, on_overflow);
        if active {
            let (start, end) = editor.selection();
            view.layout.select(start as u8, end as u8);
        }
        view
    }
}

const TRACK: i32 = 5;

fn scroll_thumb(track: i32, visible: i32, content: i32, offset: i32) -> (i32, i32) {
    let length = (track * visible / content).clamp(7.min(track), track);
    let start = (track - length) * offset / (content - visible).max(1);
    (start, length)
}

impl MathView<'_> {
    /// Draw equation, selection, caret and scrollbars into one editable field.
    pub fn paint_editor(
        &self,
        editor: &Editor,
        p: impl MathCanvas,
        bounds: FieldBounds,
        active: bool,
        accent: u16,
    ) {
        let FieldBounds {
            x,
            y,
            width,
            height,
        } = bounds;
        let (cx, cy) = self.caret(editor.cursor);
        let selected = editor.replace;
        let bg = if active && selected {
            ui::BLUE
        } else {
            ui::SURFACE
        };
        p.fill(x, y, width, height, bg);
        let metrics = self.metrics();
        let up = metrics.ascent.max(8);
        let down = metrics.descent.max(8);
        let content_w = metrics.width.max(cx) + 11;
        let content_h = up + down + 8;
        let mut horizontal = content_w > width;
        let vertical = height > TRACK && content_h > height - if horizontal { TRACK } else { 0 };
        horizontal |= vertical && content_w > width - TRACK;
        let viewport_w = (width - if vertical { TRACK } else { 0 }).max(1);
        let viewport_h = (height - if horizontal { TRACK } else { 0 }).max(1);
        let left = if horizontal {
            (cx + 11 - viewport_w).clamp(0, (content_w - viewport_w).max(0))
        } else {
            0
        };
        let top = if vertical {
            (up + 4 + cy - viewport_h / 2).clamp(0, (content_h - viewport_h).max(0))
        } else {
            0
        };
        let base = if vertical {
            y + up + 4 - top
        } else {
            // Keep the whole expression visible when it fits, even if one side is taller.
            y + (viewport_h / 2).clamp(
                up.min(viewport_h),
                (viewport_h - down).max(up.min(viewport_h)),
            )
        };
        self.paint(p, (x + 5 - left, base), (ui::INK, bg));
        if active && !selected {
            p.fill(x + 5 + cx - left, base + cy - 8, 1, 16, accent);
        }
        let thumb = if active { accent } else { ui::MUTED };
        if horizontal && viewport_w > 2 && height > TRACK {
            let (at, len) = scroll_thumb(viewport_w, viewport_w, content_w, left);
            let track_y = y + viewport_h;
            p.fill(x, track_y, width, TRACK, ui::PAPER);
            p.fill(x + at, track_y + 1, len, TRACK - 2, thumb);
        }
        if vertical && viewport_h > 2 && width > TRACK {
            let (at, len) = scroll_thumb(viewport_h, viewport_h, content_h, top);
            let track_x = x + viewport_w;
            p.fill(track_x, y, TRACK, viewport_h, ui::PAPER);
            p.fill(track_x + 1, y + at, TRACK - 2, len, thumb);
        }
    }
}

#[cfg(test)]
mod geometry_tests {
    use super::*;
    use core::cell::RefCell;

    #[derive(Clone, Copy)]
    struct Pixels<'a>(&'a RefCell<[[bool; 128]; 120]>);
    impl MathCanvas for Pixels<'_> {
        fn fill(self, x: i32, y: i32, w: i32, h: i32, _: u16) {
            let mut map = self.0.borrow_mut();
            for row in y..y + h {
                for col in x..x + w {
                    map[row as usize][col as usize] = true;
                }
            }
        }
        fn text_font(self, _: &str, _: i32, _: i32, _: u16, _: u16, _: bool) {}
    }

    #[test]
    fn readonly_and_editable_views_share_geometry_and_glyph_pixels() {
        let editor = Editor::new("(2pi+1)/(sqrt(3))^2");
        let source = editor.source();
        let read = MathView::prepare(source.as_str(), MathSize::Normal, || {});
        let edit = MathView::for_editor(source.as_str(), &editor, false, || {});
        assert_eq!(read.metrics(), edit.metrics());
        assert_eq!(read.caret(editor.cursor), edit.caret(editor.cursor));
        let pixels_read = RefCell::new([[false; 128]; 120]);
        let pixels_edit = RefCell::new([[false; 128]; 120]);
        read.paint(Pixels(&pixels_read), (4, 60), (ui::INK, ui::BG));
        edit.paint(Pixels(&pixels_edit), (4, 60), (ui::INK, ui::BG));
        assert_eq!(pixels_read.into_inner(), pixels_edit.into_inner());
    }

    #[test]
    fn matrix_literals_render_as_stacked_cells_in_readonly_and_editor_geometry() {
        let source = "[[1,2],[3,4]]+[[0,1],[2,3]]";
        let view = MathView::prepare(source, MathSize::Normal, || {});
        assert!(view.metrics().height() >= 36);
        let first = view.caret(2);
        let below = view.caret(8);
        assert_eq!(first.0, below.0);
        assert!(below.1 > first.1);
        let pixels = RefCell::new([[false; 128]; 120]);
        view.paint(Pixels(&pixels), (4, 60), (ui::INK, ui::BG));
        assert!(pixels.borrow()[60][5], "matrix left bracket spans both rows");
        let mut layout = Layout::new("[[1,2],[3]]");
        let root = layout.expression(0);
        assert!(!matches!(layout.node(root).kind, Kind::Matrix(_)));
    }

    #[test]
    fn scroll_thumb_marks_both_ends_and_visible_fraction() {
        assert_eq!(scroll_thumb(100, 100, 250, 0), (0, 40));
        assert_eq!(scroll_thumb(100, 100, 250, 75), (30, 40));
        assert_eq!(scroll_thumb(100, 100, 250, 150), (60, 40));
        assert_eq!(scroll_thumb(4, 4, 250, 246), (0, 4));
    }

    #[test]
    fn radicals_keep_one_connected_hook_and_roof_at_both_sizes() {
        for (source, compact) in [
            ("sqrt(x+4)", false),
            ("sqrt((x+1)/(sqrt(4)))", false),
            ("sqrt(x+4)", true),
        ] {
            let mut l = Layout::new(source);
            let root = l.expression(0);
            if compact {
                l.compact(root);
            }
            let n = l.node(root);
            let map = RefCell::new([[false; 128]; 120]);
            l.draw(root, 8, 45, Pixels(&map), ui::INK, ui::BG);
            let map = map.into_inner();
            let roof = (45 - i32::from(n.up)) as usize;
            let stem = if compact { 7 } else { 10 };
            assert!(map[roof][8 + stem..8 + n.width as usize].iter().all(|&p| p));
            assert!(map[46][8]);
            for x in 8..8 + stem {
                assert!(
                    (0..120).any(|y| map[y][x] && map[y][x + 1]),
                    "{source}: disconnected at {x}"
                );
            }
        }
    }

    #[test]
    fn named_structures_draw_math_fences_even_around_fractions() {
        for (source, marker) in [("abs((x+1)/3)", b'|'), ("floor(x/2)", b'f'), ("ceil(x/2)", b'c')] {
            for compact in [false, true] {
                let mut layout = Layout::new(source);
                let id = layout.expression(0);
                if compact { layout.compact(id); }
                let node = layout.node(id);
                assert!(matches!(node.kind, Kind::Group(_)));
                assert_eq!(node.marker, marker);
                let width = if compact { 5 } else { 7 };
                let map = RefCell::new([[false; 128]; 120]);
                layout.draw(id, 8, 45, Pixels(&map), ui::INK, ui::BG);
                let map = map.into_inner();
                let (left, right) = if marker == b'|' { (width / 2, width / 2) } else { (1, width - 2) };
                for y in (45 - node.up as usize)..(45 + node.down as usize) {
                    assert!(map[y][8 + left] && map[y][8 + node.width as usize - width + right], "{source}");
                }
                assert_eq!(layout.cursor(id, source.len(), 8, 45), (8 + i32::from(node.width), 45));
            }
        }
        let mut layout = Layout::new("abs(x)/2");
        let id = layout.expression(0);
        let Kind::Fraction(numerator, _) = layout.node(id).kind else { panic!("expected fraction"); };
        assert!(matches!(layout.node(numerator).kind, Kind::Group(_)));

        let mut layout = Layout::new("cbrt(x)");
        let id = layout.expression(0);
        assert!(matches!(layout.node(id).kind, Kind::Root(_)));
        assert_eq!(layout.node(id).marker, b'3');
        let mut layout = Layout::new("exp(x)");
        let id = layout.expression(0);
        assert!(matches!(layout.node(id).kind, Kind::Power(_, _)));
    }

    #[test]
    fn pi_has_one_measured_glyph_and_identical_ascii_and_unicode_shapes() {
        for compact in [false, true] {
            let render = |source: &str| {
                let mut l = Layout::new(source);
                let root = l.expression(0);
                if compact {
                    l.compact(root);
                }
                let n = l.node(root);
                let origin = (11, 48);
                assert_eq!(n.width, if compact { 7 } else { 10 });
                assert_eq!(l.cursor(root, 0, origin.0, origin.1), origin);
                assert_eq!(
                    l.cursor(root, source.len(), origin.0, origin.1),
                    (origin.0 + i32::from(n.width), origin.1),
                );
                let map = RefCell::new([[false; 128]; 120]);
                l.draw(root, origin.0, origin.1, Pixels(&map), ui::INK, ui::BG);
                let map = map.into_inner();
                let points: usize = map
                    .iter()
                    .map(|row| row.iter().filter(|&&v| v).count())
                    .sum();
                assert!(points > 18);
                for (y, row) in map.iter().enumerate() {
                    for (x, &pixel) in row.iter().enumerate() {
                        if pixel {
                            assert!((origin.0..origin.0 + i32::from(n.width)).contains(&(x as i32)));
                            assert!((origin.1 - i32::from(n.up)..origin.1 + i32::from(n.down))
                                .contains(&(y as i32)));
                        }
                    }
                }
                map
            };
            assert_eq!(render("pi"), render("π"));
        }
    }

    #[test]
    fn measured_symbol_and_unicode_widths_match_adjacent_carets() {
        for source in ["pi+1", "π+1", "<=+1", "infinity+1", "ℝ+1", "+/-+1", "é+1"] {
            let mut l = Layout::new(source);
            let root = l.expression(0);
            let n = l.node(root);
            let boundary = source.rfind('+').unwrap();
            assert_eq!(l.cursor(root, boundary, 0, 0).0, i32::from(n.width) - 14);
            assert_eq!(l.cursor(root, source.len(), 0, 0).0, i32::from(n.width));
        }
        let mut l = Layout::new("pi(x)");
        let root = l.expression(0);
        assert!(matches!(l.node(root).kind, Kind::Row(..)));
        assert_eq!(l.cursor(root, 2, 0, 0).0, 10);
    }

    #[test]
    fn compact_fraction_caret_stays_inside_its_measured_extents() {
        let mut l = Layout::new("(x+1)/(sqrt(4))");
        let root = l.expression(0);
        l.compact(root);
        let n = l.node(root);
        let Kind::Fraction(a, b) = n.kind else {
            panic!("expected fraction")
        };
        let top = l.node(a);
        let bottom = l.node(b);
        let (_, a_y) = l.cursor(root, 2, 0, 0);
        let (_, b_y) = l.cursor(root, 9, 0, 0);
        assert_eq!(a_y - i32::from(top.up), -i32::from(n.up));
        assert_eq!(b_y + i32::from(bottom.down), i32::from(n.down));
    }
}
