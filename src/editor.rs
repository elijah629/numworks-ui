pub use crate::{
    draft::Draft,
    text::{Text, INPUT_LIMIT},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Editor {
    draft: Draft,
    // Projected offsets are exposed to the legacy layout/solver adapters.
    pub cursor: usize,
    pub replace: bool,
    pub anchor: Option<usize>,
}

impl Editor {
    pub fn new(initial: &str) -> Self {
        Self::from_draft(Draft::import(initial))
    }

    pub fn from_draft(draft: Draft) -> Self {
        Self {
            cursor: draft.source_offset(draft.len()),
            draft,
            replace: true,
            anchor: None,
        }
    }

    pub fn draft(&self) -> Draft {
        self.draft
    }

    pub fn source(&self) -> Text<INPUT_LIMIT> {
        self.draft.source()
    }

    pub fn normalize(&mut self) {
        self.cursor = self.draft.source_offset(self.draft.boundary(self.cursor));
        self.anchor = self
            .anchor
            .map(|a| self.draft.source_offset(self.draft.boundary(a)));
    }

    pub fn selection(&self) -> (usize, usize) {
        let stop = |p| self.draft.source_offset(self.draft.boundary(p));
        let cursor = stop(self.cursor);
        if self.replace {
            (0, self.draft.source_offset(self.draft.len()))
        } else if let Some(a) = self.anchor {
            let a = stop(a);
            (a.min(cursor), a.max(cursor))
        } else {
            (cursor, cursor)
        }
    }

    pub fn insert_text(&mut self, source: &str, back: usize) -> bool {
        let (insertion, cursor, complete) = Draft::parse(source, source.len().saturating_sub(back));
        if !complete || (!source.is_empty() && insertion == Draft::new()) {
            return false;
        }
        self.splice(insertion, cursor)
    }

    pub fn copy_selection(&self) -> Option<Draft> {
        let (a, b) = self.selection();
        if a == b {
            return None;
        }
        let (a, b) = (self.draft.boundary(a), self.draft.boundary(b));
        let mut copy = self.draft;
        let empty = Draft::new();
        copy.replace(b, copy.len(), &empty);
        copy.replace(0, a, &empty);
        Some(copy)
    }

    pub fn insert_draft(&mut self, draft: Draft) -> bool {
        self.splice(draft, draft.len())
    }

    fn splice(&mut self, insertion: Draft, boundary: usize) -> bool {
        let (a, b) = self.selection();
        let a = self.draft.boundary(a);
        let b = self.draft.boundary(b);
        if !self.draft.replace(a, b, &insertion) {
            return false;
        }
        self.cursor = self.draft.source_offset(a + boundary);
        self.replace = false;
        self.anchor = None;
        true
    }

    pub fn insert(&mut self, c: u8) {
        if c.is_ascii() {
            self.insert_draft(Draft::single_ascii(c));
        }
    }

    pub fn fraction(&mut self) -> bool {
        let (start, end) = self.selection();
        if start != end {
            let (a, b) = (self.draft.boundary(start), self.draft.boundary(end));
            let mut payload = self.draft;
            let empty = Draft::new();
            payload.replace(b, payload.len(), &empty);
            payload.replace(0, a, &empty);
            let mut fraction = Draft::import("()/()");
            if !fraction.replace(1, 1, &payload) {
                return false;
            }
            return self.splice(fraction, 3 + payload.len());
        }
        if self.draft.is_operand_end(self.draft.boundary(start)) {
            self.insert_text("/()", 1)
        } else {
            self.insert_text("()/()", 4)
        }
    }

    pub fn clear(&mut self) {
        self.draft = Draft::new();
        self.cursor = 0;
        self.replace = false;
        self.anchor = None;
    }

    pub fn backspace(&mut self) {
        self.normalize();
        let (a, b) = self.selection();
        if a != b {
            self.splice(Draft::new(), 0);
            return;
        }
        self.replace = false;
        self.anchor = None;
        let index = self.draft.boundary(self.cursor);
        if index == 0 {
            return;
        }
        let start = index - 1;
        let width = self.draft.empty_subtree_at(start).max(1);
        self.draft.replace(start, start + width, &Draft::new());
        self.cursor = self.draft.source_offset(start);
    }

    pub fn left(&mut self) {
        self.move_horizontal(false, false);
    }

    pub fn right(&mut self) {
        self.move_horizontal(true, false);
    }

    pub fn move_horizontal(&mut self, right: bool, select: bool) {
        self.normalize();
        let (a, b) = self.selection();
        if !select && (self.replace || a != b) {
            self.cursor = if right { b } else { a };
            self.replace = false;
            self.anchor = None;
            return;
        }
        self.replace = false;
        if select {
            if self.anchor.is_none() {
                self.anchor = Some(self.cursor);
            }
        } else {
            self.anchor = None;
        }
        let from = self.draft.boundary(self.cursor);
        let to = if right {
            (from + 1).min(self.draft.len())
        } else {
            from.saturating_sub(1)
        };
        self.cursor = self.draft.source_offset(to);
    }

    pub fn is_cursor_stop(&self, index: usize) -> bool {
        self.draft.source_offset(self.draft.boundary(index)) == index
    }

    pub fn edge(&mut self, end: bool, select: bool) {
        self.normalize();
        if select && self.anchor.is_none() {
            self.anchor = Some(self.cursor);
        }
        if !select {
            self.anchor = None;
        }
        self.replace = false;
        self.cursor = if end {
            self.draft.source_offset(self.draft.len())
        } else {
            0
        };
    }
}

/// Canonical ASCII insertion for every text-producing key in EADK's event enum.
/// Back is the number of inserted bytes to place after the caret.
pub fn key_text(event: u16) -> Option<(&'static str, usize)> {
    Some(match event {
        14 => ("x", 0),
        18 => ("e^()", 1),
        19 => ("ln()", 1),
        20 => ("log()", 1),
        21 => ("i", 0),
        22 => (",", 0),
        23 => ("^()", 1),
        24 => ("sin()", 1),
        25 => ("cos()", 1),
        26 => ("tan()", 1),
        27 => ("pi", 0),
        28 => ("sqrt()", 1),
        29 => ("^(2)", 0),
        30 => ("7", 0),
        31 => ("8", 0),
        32 => ("9", 0),
        33 => ("()", 1),
        34 => (")", 0),
        36 => ("4", 0),
        37 => ("5", 0),
        38 => ("6", 0),
        39 => ("*", 0),
        40 => ("/()", 1),
        42 => ("1", 0),
        43 => ("2", 0),
        44 => ("3", 0),
        45 => ("+", 0),
        46 => ("-", 0),
        48 => ("0", 0),
        49 => (".", 0),
        50 => ("*10^()", 1),
        51 => ("ans", 0),
        72 => ("[]", 1),
        73 => ("]", 0),
        74 => ("{}", 1),
        75 => ("}", 0),
        76 => ("_", 0),
        77 => ("->", 0),
        78 => ("asin()", 1),
        79 => ("acos()", 1),
        80 => ("atan()", 1),
        81 => ("=", 0),
        82 => ("<", 0),
        83 => (">", 0),
        122 => (":", 0),
        123 => (";", 0),
        124 => ("\"", 0),
        125 => ("%", 0),
        154 => (" ", 0),
        156 => ("?", 0),
        157 => ("!", 0),
        _ => return None,
    })
}
pub fn letter(event: u16) -> Option<u8> {
    let event = if (180..=207).contains(&event) {
        event - 54
    } else {
        event
    };
    match event {
        126..=142 => Some(b'a' + (event - 126) as u8),
        144..=148 => Some(b'r' + (event - 144) as u8),
        150..=153 => Some(b'w' + (event - 150) as u8),
        _ => None,
    }
}
pub fn insert_event(editor: &mut Editor, event: u16) -> bool {
    if event == 40 {
        return editor.fraction();
    }
    if matches!(event, 21 | 27) {
        return editor.insert_text(if event == 27 { "π" } else { "ⅈ" }, 0);
    }
    if let Some(c) = letter(event) {
        let before = *editor;
        editor.insert(c);
        return *editor != before;
    }
    if let Some((text, back)) = key_text(event) {
        // Closing an auto-inserted pair moves out rather than duplicating it.
        if matches!(event, 34 | 73 | 75)
            && !editor.replace
            && editor.anchor.is_none()
            && editor
                .draft
                .closing_at(editor.draft.boundary(editor.cursor))
                == text.as_bytes().first().copied()
        {
            editor.right();
            return true;
        }
        return editor.insert_text(text, back);
    }
    false
}

/// A plain numeric keypad action for fixed-decimal input fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecimalKey {
    Digit(u8),
    Point,
    Minus,
    Backspace,
    Clear,
}

pub fn decimal_key(event: u16) -> Option<DecimalKey> {
    use DecimalKey::*;
    match event {
        17 => Some(Backspace),
        71 => Some(Clear),
        46 => Some(Minus),
        49 => Some(Point),
        _ => key_text(event).and_then(|(s, _)| match s.as_bytes() {
            [b @ b'0'..=b'9'] => Some(Digit(*b - b'0')),
            _ => None,
        }),
    }
}

#[cfg(test)]
mod delimiter_tests {
    use super::Editor;

    #[test]
    fn pi_keys_are_separate_constants_and_structural_selection_survives_copy() {
        let mut input = Editor::new("");
        assert!(super::insert_event(&mut input, 27));
        assert!(super::insert_event(&mut input, 27));
        assert_eq!(input.source().as_str(), "pi*pi");
        assert!(!input.is_cursor_stop(1));
        assert!(!input.is_cursor_stop(4));
        input.move_horizontal(false, true);
        assert_eq!(input.cursor, 2);
        let selection = input.copy_selection().unwrap();
        assert_eq!(selection.source().as_str(), "pi");
        input.backspace();
        assert_eq!(input.source().as_str(), "pi");
        input.insert_draft(selection);
        assert_eq!(input.source().as_str(), "pi*pi");
        input.backspace();
        assert_eq!(input.source().as_str(), "pi");
    }

    #[test]
    fn pasted_unicode_constants_inside_templates_are_lossless() {
        let mut input = Editor::new("");
        assert!(input.insert_text("sqrt(ππ)", 0));
        assert_eq!(input.source().as_str(), "sqrt(pi*pi)");
        input.left();
        input.backspace();
        assert_eq!(input.source().as_str(), "sqrt(pi)");
        assert!(core::mem::size_of::<super::Draft>() <= 84);
    }

    #[test]
    fn backspace_only_removes_both_matching_delimiters() {
        for (input, cursor, expected) in [
            ("(]", 1, "]"),
            ("[}", 1, "}"),
            ("{)", 1, ")"),
            ("()", 1, ""),
            ("[]", 1, ""),
            ("{}", 1, ""),
            ("x^()", 3, "x"),
            ("()/()", 1, ""),
        ] {
            let mut editor = Editor::new(input);
            editor.replace = false;
            editor.cursor = cursor;
            editor.backspace();
            assert_eq!(editor.source().as_str(), expected, "{input}");
        }
    }
}
