//! Compact editable syntax tree. Delimited nodes are stored in preorder, with a
//! closing marker after their children. No allocator or per-node pointers.
use crate::text::{Text, INPUT_LIMIT};
use core::fmt::Write;

const PI: u8 = 128;
const ANS: u8 = 129;
const INFINITY: u8 = 130;
const POWER: u8 = 131;
const QUOTIENT: u8 = 132;
const IMAGINARY: u8 = 133;
const FUNCTIONS: &[&str] = &[
    "sqrt(", "abs(", "sin(", "cos(", "tan(", "asin(", "acos(", "atan(", "log(", "ln(", "exp(",
    "floor(", "ceil(", "root(",
];
const FIRST_CALL: u8 = 140;
const RELATIONS: &[&str] = &["<=", ">=", "!=", "->", "=>", "+/-"];
const FIRST_RELATION: u8 = 160;

/// A fixed-capacity draft expression. A constant is one node, and a
/// function/group/exponent has independent children even when a slot is empty.
/// The solver wire format is a projection, never the stored draft.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Draft {
    nodes: [u8; INPUT_LIMIT],
    count: u8,
    exported: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompleteError {
    Capacity,
    MismatchedCloser,
}

impl Draft {
    pub const fn new() -> Self {
        Self {
            nodes: [0; INPUT_LIMIT],
            count: 0,
            exported: 0,
        }
    }

    pub(crate) fn single_ascii(c: u8) -> Self {
        let mut draft = Self::new();
        if c.is_ascii() {
            draft.push(c);
        }
        draft
    }

    pub fn import(source: &str) -> Self {
        Self::parse(source, usize::MAX).0
    }

    pub(crate) fn parse(source: &str, at: usize) -> (Self, usize, bool) {
        let mut draft = Self::new();
        let mut cursor = 0;
        let mut input = source;
        let mut offset: usize = 0;
        while let Some(c) = input.chars().next() {
            let before = offset;
            let prior = source.as_bytes().get(offset.wrapping_sub(1)).copied();
            let (node, used) = recognize(input, c, prior);
            input = &input[used..];
            offset += used;
            if let Some(node) = node {
                if !draft.push(node) {
                    return (draft, cursor, false);
                }
                if before < at {
                    cursor = draft.len();
                }
            }
        }
        (draft, cursor, true)
    }

    pub fn source(&self) -> Text<INPUT_LIMIT> {
        let mut out = Text::new();
        for i in 0..self.len() {
            if self.multiply_before(i) {
                let _ = out.write_char('*');
            }
            let mut single = [0];
            let _ = out.write_str(spelling(self[i], &mut single));
        }
        out
    }

    /// Complete only missing right delimiters, without changing the draft.
    pub fn completed(&self) -> Result<Text<INPUT_LIMIT>, CompleteError> {
        let mut closers = [0u8; INPUT_LIMIT];
        let mut depth = 0;
        for &node in &self.nodes[..self.len()] {
            if let Some(close) = matching_close(node) {
                closers[depth] = close;
                depth += 1;
            } else if matches!(node, b')' | b']' | b'}') {
                if depth == 0 || closers[depth - 1] != node {
                    return Err(CompleteError::MismatchedCloser);
                }
                depth -= 1;
            }
        }
        let mut out = self.source();
        for &close in closers[..depth].iter().rev() {
            out.write_char(close as char)
                .map_err(|_| CompleteError::Capacity)?;
        }
        Ok(out)
    }

    fn push(&mut self, node: u8) -> bool {
        let i = self.len();
        if i == INPUT_LIMIT {
            return false;
        }
        let extra = spelled_len(node) + usize::from(i > 0 && needs_multiply(self[i - 1], node));
        if usize::from(self.exported) + extra > INPUT_LIMIT {
            return false;
        }
        self.nodes[i] = node;
        self.count += 1;
        self.exported += extra as u8;
        true
    }

    pub(crate) fn len(&self) -> usize {
        self.count as usize
    }

    pub(crate) fn source_offset(&self, boundary: usize) -> usize {
        if boundary >= self.len() {
            return self.exported as usize;
        }
        (0..boundary.min(self.len()))
            .map(|i| spelled_len(self[i]) + usize::from(self.multiply_before(i)))
            .sum()
    }

    pub(crate) fn boundary(&self, offset: usize) -> usize {
        let mut here = 0;
        for i in 0..self.len() {
            let next = here + spelled_len(self[i]) + usize::from(self.multiply_before(i));
            if offset < next {
                return i;
            }
            here = next;
        }
        self.len()
    }

    pub(crate) fn closing_at(&self, at: usize) -> Option<u8> {
        self.nodes[..self.len()]
            .get(at)
            .copied()
            .filter(|&x| matches!(x, b')' | b']' | b'}'))
    }

    pub(crate) fn empty_subtree_at(&self, at: usize) -> usize {
        if at + 1 >= self.len() || matching_close(self[at]) != Some(self[at + 1]) {
            return 0;
        }
        if self.nodes[..self.len()].get(at..at + 4) == Some(&[b'(', b')', QUOTIENT, b')']) {
            4
        } else {
            2
        }
    }

    pub(crate) fn is_operand_end(&self, boundary: usize) -> bool {
        self.nodes[..boundary.min(self.len())]
            .iter()
            .rev()
            .find(|&&x| x != b' ')
            .is_some_and(|&x| {
                is_constant(x)
                    || x.is_ascii_alphanumeric()
                    || matches!(x, b')' | b']' | b'}' | b'.' | b'%' | b'_')
            })
    }

    pub(crate) fn replace(&mut self, a: usize, b: usize, with: &Self) -> bool {
        let cap = self.len() - (b - a) + with.len();
        if cap > INPUT_LIMIT {
            return false;
        }
        let old = *self;
        let mut next = Self::new();
        for &node in old.nodes[..a]
            .iter()
            .chain(&with.nodes[..with.len()])
            .chain(&old.nodes[b..old.len()])
        {
            if !next.push(node) {
                return false;
            }
        }
        *self = next;
        true
    }

    fn multiply_before(&self, i: usize) -> bool {
        i > 0 && needs_multiply(self[i - 1], self[i])
    }
}

impl Default for Draft {
    fn default() -> Self {
        Self::new()
    }
}

impl core::ops::Index<usize> for Draft {
    type Output = u8;
    fn index(&self, i: usize) -> &u8 {
        &self.nodes[i]
    }
}

fn is_constant(node: u8) -> bool {
    matches!(node, PI | ANS | INFINITY | IMAGINARY)
}

fn starts_call(node: u8) -> bool {
    node.wrapping_sub(FIRST_CALL) < FUNCTIONS.len() as u8
}

fn needs_multiply(before: u8, after: u8) -> bool {
    (is_constant(before)
        && (is_constant(after)
            || after.is_ascii_alphanumeric()
            || after == b'('
            || starts_call(after)))
        || (before.is_ascii_alphabetic() && is_constant(after))
}

fn matching_close(node: u8) -> Option<u8> {
    match node {
        b'(' | POWER | QUOTIENT => Some(b')'),
        b'[' => Some(b']'),
        b'{' => Some(b'}'),
        x if starts_call(x) => Some(b')'),
        _ => None,
    }
}

fn spelling<'a>(node: u8, single: &'a mut [u8; 1]) -> &'a str {
    match node {
        PI => "pi",
        IMAGINARY => "i",
        ANS => "ans",
        INFINITY => "infinity",
        POWER => "^(",
        QUOTIENT => "/(",
        x if starts_call(x) => FUNCTIONS[(x - FIRST_CALL) as usize],
        x if x.wrapping_sub(FIRST_RELATION) < RELATIONS.len() as u8 => {
            RELATIONS[(x - FIRST_RELATION) as usize]
        }
        x => {
            single[0] = x;
            core::str::from_utf8(single).unwrap_or("")
        }
    }
}

fn spelled_len(node: u8) -> usize {
    spelling(node, &mut [0]).len()
}

fn recognize(s: &str, c: char, prior: Option<u8>) -> (Option<u8>, usize) {
    if let Some(node) = match c {
        'π' => Some(PI),
        'ⅈ' => Some(IMAGINARY),
        '∞' => Some(INFINITY),
        '×' | '·' => Some(b'*'),
        '÷' => Some(b'/'),
        '−' => Some(b'-'),
        '≤' => Some(FIRST_RELATION),
        '≥' => Some(FIRST_RELATION + 1),
        '≠' => Some(FIRST_RELATION + 2),
        _ => None,
    } {
        return (Some(node), c.len_utf8());
    }
    for (word, node) in [("^(", POWER), ("/(", QUOTIENT)] {
        if s.starts_with(word) {
            return (Some(node), word.len());
        }
    }
    if !prior.is_some_and(|p| p.is_ascii_alphabetic() || p == b'_') {
        for (word, node) in [
            ("pi", PI),
            ("ans", ANS),
            ("infinity", INFINITY),
            ("i", IMAGINARY),
        ] {
            if s.strip_prefix(word).is_some_and(|tail| {
                !tail
                    .as_bytes()
                    .first()
                    .is_some_and(|x| x.is_ascii_alphanumeric() || *x == b'_')
            }) {
                return (Some(node), word.len());
            }
        }
        for (i, word) in FUNCTIONS.iter().enumerate() {
            if s.starts_with(word) {
                return (Some(FIRST_CALL + i as u8), word.len());
            }
        }
    }
    for (i, word) in RELATIONS.iter().enumerate() {
        if s.starts_with(word) {
            return (Some(FIRST_RELATION + i as u8), word.len());
        }
    }
    (c.is_ascii().then_some(c as u8), c.len_utf8())
}
