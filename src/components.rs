//! Device-sized primitives for a 320x240 calculator screen.
use crate::{
    icons::{key_glyph, KeyGlyph},
    keys::{legacy_legend, Bindings},
    theme::*,
    Surface,
};
pub fn header(surface: &mut impl Surface, title: &str, subtitle: &str) {
    surface.fill(0, 0, 320, 240, BG);
    surface.fill(0, 0, 320, 24, NAVY);
    surface.fill(0, 23, 320, 1, PALE);
    surface.heading(title, 8, 5, INK, NAVY);
    surface.text(subtitle, 8, 28, MUTED, BG);
}
pub fn footer_background(surface: &mut impl Surface) {
    surface.fill(0, 218, 320, 22, NAVY);
    surface.fill(0, 218, 320, 1, PALE);
}
pub fn key_footer(surface: &mut impl Surface, counter: &str, keys: &[(KeyGlyph, &str)]) {
    draw_key_footer(surface, counter, keys.iter().copied());
}

/// Paint the shortcuts that are active on this screen. The same binding map
/// supplies both event dispatch and the rendered key legend.
pub fn binding_footer<A: Copy + Eq>(
    surface: &mut impl Surface,
    counter: &str,
    bindings: &Bindings<'_, A>,
    actions: &[A],
) {
    draw_key_footer(
        surface,
        counter,
        actions.iter().filter_map(|&action| bindings.hint(action)),
    );
}

/// Same as `binding_footer`, with labels specific to a screen. The key glyphs
/// still come from the effective binding map.
pub fn binding_footer_with_labels<A: Copy + Eq>(
    surface: &mut impl Surface,
    counter: &str,
    bindings: &Bindings<'_, A>,
    actions: &[(A, &str)],
) {
    draw_key_footer(
        surface,
        counter,
        actions
            .iter()
            .filter_map(|&(action, label)| bindings.hint_with(action, label)),
    );
}

fn draw_key_footer<'a>(
    surface: &mut impl Surface,
    counter: &str,
    keys: impl Iterator<Item = (KeyGlyph, &'a str)> + Clone,
) {
    footer_background(surface);
    let margin = if counter.is_empty() {
        0
    } else {
        (13 + counter.chars().count() as i32 * 6).min(140)
    };
    if margin > 0 {
        surface.text_clipped(counter, 8, 226, MUTED, NAVY, (8, 221, margin - 5, 17), true);
    }
    let available = 304 - margin;
    let reserved: i32 = keys.clone().map(|(glyph, _)| glyph.width() + 9).sum();
    let preferred: i32 = keys
        .clone()
        .map(|(_, label)| label.chars().count() as i32 * 5)
        .sum();
    let count = keys.clone().count().max(1) as i32;
    let mut x = 8 + margin;
    for (glyph, label) in keys {
        let min = glyph.width() + 9;
        let wanted = label.chars().count() as i32 * 5;
        let width = if reserved >= available {
            available / count
        } else if preferred <= available - reserved {
            min + wanted + (available - reserved - preferred) / count
        } else {
            min + (available - reserved) * wanted / preferred
        };
        if width < min || x + width > 312 {
            break;
        }
        key_glyph(surface, glyph, x + 1, 221);
        let start = x + glyph.width() + 5;
        surface.text_clipped(
            label,
            start,
            226,
            MUTED,
            NAVY,
            (start, 221, x + width - start, 17),
            true,
        );
        x += width;
    }
}

fn text_hint(segment: &str) -> Option<(KeyGlyph, &str)> {
    let (key, label) = segment.split_once(' ').unwrap_or((segment, ""));
    Some((legacy_legend(key)?, label.trim_start()))
}

fn footer_parts(text: &str) -> (&str, impl Iterator<Item = (KeyGlyph, &str)> + Clone, bool) {
    let mut parts = text
        .split("  ")
        .map(str::trim)
        .filter(|part| !part.is_empty());
    let prefix = parts
        .clone()
        .next()
        .filter(|first| text_hint(first).is_none());
    if prefix.is_some() {
        parts.next();
    }
    let all_hints =
        parts.clone().next().is_some() && parts.clone().all(|part| text_hint(part).is_some());
    (prefix.unwrap_or(""), parts.filter_map(text_hint), all_hints)
}

/// Bring existing textual hints into the same key-glyph treatment without
/// converting status/notification text into controls. For new screens, use
/// `binding_footer` rather than repeating key names in a string.
pub fn key_footer_text(surface: &mut impl Surface, text: &str) {
    let (counter, keys, recognizable) = footer_parts(text);
    if recognizable {
        draw_key_footer(surface, counter, keys);
    } else {
        footer_background(surface);
        surface.text(text, 8, 222, MUTED, NAVY);
    }
}

#[cfg(test)]
mod key_footer_tests {
    use super::*;

    #[test]
    fn legacy_adapter_recognizes_groups_but_preserves_messages() {
        let (status, mut keys, recognizable) = footer_parts("1/6  U/D steps  XNT/VAR tabs");
        assert!(recognizable);
        assert_eq!(status, "1/6");
        assert_eq!(keys.next(), Some((KeyGlyph::Vertical, "steps")));
        assert_eq!(keys.next(), Some((KeyGlyph::Legend("XNT/VAR"), "tabs")));
        assert_eq!(keys.next(), None);
        assert!(!footer_parts("Footer stays still").2);
        assert!(!footer_parts("OK next  custom status  BACK").2);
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

/// Compact selector for a row of related methods or result tabs.
pub fn tab_strip(
    surface: &mut impl Surface,
    (x, y, w, h): (i32, i32, i32, i32),
    labels: &[&str],
    selected: usize,
    focused: bool,
) {
    if labels.is_empty() || selected >= labels.len() {
        return;
    }
    let width = w / labels.len() as i32;
    for (i, &label) in labels.iter().enumerate() {
        let left = x + i as i32 * width;
        let active = i == selected;
        let bg = if active { BLUE } else { SURFACE };
        surface.fill(left, y, width - 2, h, bg);
        if active {
            surface.fill(
                left,
                y + h - 2,
                width - 2,
                if focused { 2 } else { 1 },
                ACCENT,
            );
        }
        let characters = label.chars().count() as i32;
        let content_width = width - 2;
        let small = characters * 7 > content_width - 6;
        let text_width = characters * if small { 5 } else { 7 };
        let text_height = if small { 8 } else { 14 };
        surface.text_clipped(
            label,
            left + ((content_width - text_width) / 2).max(3),
            y + ((h - text_height - 2) / 2).max(0),
            if active { ACCENT } else { MUTED },
            bg,
            (left + 3, y, (content_width - 6).max(0), h),
            small,
        );
    }
}

/// Like tabs, but a longer set collapses into a compact previous/next control.
pub fn mode_strip(
    surface: &mut impl Surface,
    rect: (i32, i32, i32, i32),
    labels: &[&str],
    selected: usize,
    focused: bool,
) {
    if labels.is_empty() || selected >= labels.len() {
        return;
    }
    let (x, y, w, h) = rect;
    if labels.len() > 4 {
        surface.fill(x, y, w, h, if focused { BLUE } else { SURFACE });
        let bg = if focused { BLUE } else { SURFACE };
        surface.text("<", x + 8, y + 4, ACCENT, bg);
        surface.text(labels[selected], x + 24, y + 4, INK, bg);
        surface.text(">", x + w - 18, y + 4, ACCENT, bg);
        return;
    }
    tab_strip(surface, rect, labels, selected, focused);
}

/// Reuses the same hit-free method selector keys across calculator apps.
pub fn tab_index(current: usize, count: usize, event: u16) -> Option<usize> {
    if count == 0 || current >= count {
        return None;
    }
    let next = match event {
        0 | 14 => (current + count - 1) % count, // Left or XNT
        3 | 15 => (current + 1) % count,         // Right or VAR
        42..=44 => (event - 42) as usize,        // 1-3
        36..=37 => (event - 33) as usize,        // 4-5
        _ => return None,
    };
    (next < count).then_some(next)
}

/// First row of a bounded viewport that keeps the selected row visible.
pub const fn visible_start(selected: usize, count: usize, visible: usize) -> usize {
    if visible == 0 || count <= visible {
        return 0;
    }
    let tail = selected.saturating_add(1).saturating_sub(visible);
    if tail > count - visible {
        count - visible
    } else {
        tail
    }
}

/// Shared fraction frame; the caller draws its two editor slots.
pub fn fraction_frame(surface: &mut impl Surface, (x, y, w, h): (i32, i32, i32, i32), accent: u16) {
    surface.fill(x, y, w, h, SURFACE);
    if w > 24 && h > 2 {
        surface.fill(x + 12, y + h / 2 - 1, w - 24, 2, accent);
    }
}

/// Brackets for an editable matrix or a compact result preview.
pub fn matrix_brackets(
    surface: &mut impl Surface,
    left: i32,
    right: i32,
    top: i32,
    height: i32,
    color: u16,
) {
    if right - left < 8 || height < 2 {
        return;
    }
    for edge in [left, right] {
        surface.fill(edge, top, 1, height, color);
        let inward = if edge == left { edge } else { edge - 4 };
        surface.fill(inward, top, 5, 1, color);
        surface.fill(inward, top + height - 1, 5, 1, color);
    }
}

#[cfg(test)]
mod shared_navigation_tests {
    use super::{tab_index, visible_start};

    #[test]
    fn shortcut_cycles_without_dropping_existing_arrow_navigation() {
        assert_eq!(tab_index(0, 3, 14), Some(2));
        assert_eq!(tab_index(2, 3, 15), Some(0));
        assert_eq!(tab_index(0, 3, 44), Some(2));
        assert_eq!(tab_index(0, 3, 36), None);
        assert_eq!(tab_index(0, 0, 15), None);
    }

    #[test]
    fn viewport_keeps_the_current_row_inside() {
        assert_eq!(visible_start(0, 12, 3), 0);
        assert_eq!(visible_start(3, 12, 3), 1);
        assert_eq!(visible_start(11, 12, 3), 9);
        assert_eq!(visible_start(11, 2, 3), 0);
    }
}

/// Counts real rows and exposes one virtual add row without allocation.
pub struct GrowingRows {
    count: usize,
    capacity: usize,
}
impl GrowingRows {
    pub const fn new(capacity: usize) -> Self {
        assert!(capacity > 0);
        Self { count: 1, capacity }
    }
    pub const fn count(&self) -> usize {
        self.count
    }
    pub const fn total(&self) -> usize {
        self.count + (self.count < self.capacity) as usize
    }
    pub fn append(&mut self) -> Option<usize> {
        if self.count == self.capacity {
            return None;
        }
        self.count += 1;
        Some(self.count - 1)
    }
    pub fn remove_last(&mut self) -> bool {
        if self.count <= 1 {
            return false;
        }
        self.count -= 1;
        true
    }
}
