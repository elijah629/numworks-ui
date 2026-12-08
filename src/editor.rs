pub use crate::text::{Text, INPUT_LIMIT};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Editor {
    pub text: Text<INPUT_LIMIT>,
    pub cursor: usize,
    pub replace: bool,
    pub anchor: Option<usize>,
}
impl Editor {
    pub fn new(initial: &str) -> Self {
        // Internal source uses ASCII spellings for mathematical symbols.
        let mut text = Text::new();
        for c in initial.bytes().filter(u8::is_ascii) {
            let _ = core::fmt::Write::write_char(&mut text, c as char);
        }
        Self {
            cursor: text.len(),
            text,
            replace: true,
            anchor: None,
        }
    }
    pub fn normalize(&mut self) {
        if !self.text.as_str().is_ascii() {
            self.text = Self::new(self.text.as_str()).text;
        }
        self.cursor = self.cursor.min(self.text.len());
        self.anchor = self.anchor.map(|a| a.min(self.text.len()));
    }
    pub fn selection(&self) -> (usize, usize) {
        let cursor = self.cursor.min(self.text.len());

        if self.replace {
            (0, self.text.len())
        } else if let Some(a) = self.anchor {
            (
                a.min(cursor).min(self.text.len()),
                a.max(cursor).min(self.text.len()),
            )
        } else {
            (cursor, cursor)
        }
    }
    pub fn insert_text(&mut self, s: &str, back: usize) -> bool {
        self.normalize();
        if !s.is_ascii() {
            return false;
        }
        let (a, b) = self.selection();
        if self.text.len() - (b - a) + s.len() > INPUT_LIMIT {
            return false;
        }
        let old = self.text;
        let mut next = Text::new();
        use core::fmt::Write;
        let _ = next.write_str(&old.as_str()[..a]);
        let _ = next.write_str(s);
        let _ = next.write_str(&old.as_str()[b..]);
        self.text = next;
        self.cursor = a + s.len() - back.min(s.len());
        self.replace = false;
        self.anchor = None;
        true
    }
    pub fn insert(&mut self, c: u8) {
        if c.is_ascii() {
            let _ = self.insert_text(core::str::from_utf8(&[c]).unwrap_or(""), 0);
        }
    }
    pub fn fraction(&mut self) -> bool {
        use core::fmt::Write;
        self.normalize();
        let (start, end) = self.selection();
        if start != end {
            let mut fraction = Text::<INPUT_LIMIT>::new();
            if write!(fraction, "({})/()", &self.text.as_str()[start..end]).is_err() {
                return false;
            }
            return self.insert_text(fraction.as_str(), 1);
        }
        let before = self.text.as_str()[..start].trim_end().as_bytes().last();
        if before.is_none_or(|c| {
            matches!(
                c,
                b'(' | b'[' | b'{' | b'=' | b',' | b'+' | b'-' | b'*' | b'/'
            )
        }) {
            self.insert_text("()/()", 4)
        } else {
            self.insert_text("/()", 1)
        }
    }
    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0;
        self.replace = false;
        self.anchor = None;
    }
    pub fn backspace(&mut self) {
        self.normalize();
        let (a, b) = self.selection();
        if a != b {
            self.insert_text("", 0);
            return;
        }
        self.replace = false;
        self.anchor = None;
        if self.cursor == 0 {
            return;
        }
        let bytes = self.text.as_str().as_bytes();
        let mut start = self.cursor - 1;
        let mut end = self.cursor;
        if bytes[..self.cursor].ends_with(b"pi")
            && (self.cursor == 2 || !bytes[self.cursor - 3].is_ascii_alphabetic())
        {
            start = self.cursor - 2;
        }
        if matches!(
            (bytes[start], bytes.get(end).copied()),
            (b'(', Some(b')')) | (b'[', Some(b']')) | (b'{', Some(b'}'))
        ) {
            end += 1;
            if bytes.get(start..start + 5) == Some(b"()/()") {
                self.anchor = Some(start);
                self.cursor = start + 5;
                self.insert_text("", 0);
                return;
            }
            while start > 0 && bytes[start - 1].is_ascii_alphabetic() {
                start -= 1;
            }
            if start > 0 && matches!(bytes[start - 1], b'^' | b'/') {
                start -= 1;
            }
        }
        self.anchor = Some(start);
        self.cursor = end;
        self.insert_text("", 0);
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
        let bytes = self.text.as_str().as_bytes();
        if right {
            if self.cursor < bytes.len() {
                // ^( and function names are single structural boundaries.
                if matches!(bytes[self.cursor], b'^' | b'/')
                    && bytes.get(self.cursor + 1) == Some(&b'(')
                {
                    self.cursor += 2;
                } else if bytes[self.cursor].is_ascii_alphabetic() {
                    let mut end = self.cursor;
                    while bytes.get(end).is_some_and(u8::is_ascii_alphabetic) {
                        end += 1;
                    }
                    self.cursor = if bytes.get(end) == Some(&b'(') {
                        end + 1
                    } else {
                        self.cursor + 1
                    };
                } else {
                    self.cursor += 1;
                }
            }
        } else if self.cursor > 0 {
            self.cursor -= 1;
            if bytes[self.cursor] == b'(' {
                if self.cursor > 0 && matches!(bytes[self.cursor - 1], b'^' | b'/') {
                    self.cursor -= 1;
                } else {
                    while self.cursor > 0 && bytes[self.cursor - 1].is_ascii_alphabetic() {
                        self.cursor -= 1;
                    }
                }
            }
        }
        while self.cursor > 0 && self.cursor < self.text.len() && !self.is_cursor_stop(self.cursor)
        {
            if right {
                self.cursor += 1;
            } else {
                self.cursor -= 1;
            }
        }
    }
    pub fn is_cursor_stop(&self, index: usize) -> bool {
        let b = self.text.as_str().as_bytes();
        let mut i = 0;
        while i < b.len() {
            if matches!(b[i], b'^' | b'/') && b.get(i + 1) == Some(&b'(') {
                if index == i + 1 {
                    return false;
                }
                i += 2;
                continue;
            }
            if b[i].is_ascii_alphabetic() {
                let start = i;
                while b.get(i).is_some_and(u8::is_ascii_alphabetic) {
                    i += 1;
                }
                if (b.get(i) == Some(&b'(') && index > start && index <= i)
                    || (matches!(&b[start..i], b"pi" | b"ans" | b"infinity")
                        && index > start
                        && index < i)
                {
                    return false;
                }
            } else {
                i += 1;
            }
        }
        true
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
        self.cursor = if end { self.text.len() } else { 0 };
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
            && editor.text.as_str().as_bytes().get(editor.cursor) == text.as_bytes().first()
        {
            editor.cursor += 1;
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
            assert_eq!(editor.text.as_str(), expected, "{input}");
        }
    }
}
