//! Layout and controls for screens that do not use the menu shell.
//!
//! Split a panel into regions, draw any combination of controls or custom views,
//! and pass their bounds to [move_focus] for arrow-key navigation.
//!
//! ```
//! use numworks_ui::widgets::{Bounds, Direction, Focusable, move_focus};
//!
//! let panel = Bounds::new(0, 0, 320, 240).inset(12, 12);
//! let (preview, controls) = panel.split_bottom(40, 8);
//! let (start, stop) = controls.split_left(120, 8);
//! let targets = [Focusable::new(0, preview), Focusable::new(1, start),
//!                Focusable::new(2, stop)];
//! assert_eq!(move_focus(&targets, Some(1), Direction::Right), Some(2));
//! ```

use crate::{Surface, theme};

/// Pixel bounds with nonnegative dimensions. Right and bottom edges are exclusive.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Bounds {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

impl Bounds {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width: if width > 0 { width } else { 0 },
            height: if height > 0 { height } else { 0 },
        }
    }

    pub const fn x(self) -> i32 {
        self.x
    }

    pub const fn y(self) -> i32 {
        self.y
    }

    pub const fn width(self) -> i32 {
        self.width
    }

    pub const fn height(self) -> i32 {
        self.height
    }

    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }

    pub const fn clip(self) -> (i32, i32, i32, i32) {
        (self.x, self.y, self.width, self.height)
    }

    /// Shrink both sides of each axis. Excess padding collapses to the middle.
    pub fn inset(self, x: i32, y: i32) -> Self {
        let x = x.clamp(0, self.width / 2 + self.width % 2);
        let y = y.clamp(0, self.height / 2 + self.height % 2);
        Self::new(
            self.x.saturating_add(x.min(self.width / 2)),
            self.y.saturating_add(y.min(self.height / 2)),
            (self.width - x - x).max(0),
            (self.height - y - y).max(0),
        )
    }

    /// Return the left cell, then the remaining space.
    pub fn split_left(self, width: i32, gap: i32) -> (Self, Self) {
        let width = width.clamp(0, self.width);
        let offset = offset_after(width, gap, self.width);
        (
            Self::new(self.x, self.y, width, self.height),
            Self::new(
                self.x.saturating_add(offset),
                self.y,
                self.width - offset,
                self.height,
            ),
        )
    }

    /// Return the remaining space, then the right cell.
    pub fn split_right(self, width: i32, gap: i32) -> (Self, Self) {
        let width = width.clamp(0, self.width);
        let used = offset_after(width, gap, self.width);
        (
            Self::new(self.x, self.y, self.width - used, self.height),
            Self::new(
                self.x.saturating_add(self.width - width),
                self.y,
                width,
                self.height,
            ),
        )
    }

    /// Return the top cell, then the remaining space.
    pub fn split_top(self, height: i32, gap: i32) -> (Self, Self) {
        let height = height.clamp(0, self.height);
        let offset = offset_after(height, gap, self.height);
        (
            Self::new(self.x, self.y, self.width, height),
            Self::new(
                self.x,
                self.y.saturating_add(offset),
                self.width,
                self.height - offset,
            ),
        )
    }

    /// Return the remaining space, then the bottom cell.
    pub fn split_bottom(self, height: i32, gap: i32) -> (Self, Self) {
        let height = height.clamp(0, self.height);
        let used = offset_after(height, gap, self.height);
        (
            Self::new(self.x, self.y, self.width, self.height - used),
            Self::new(
                self.x,
                self.y.saturating_add(self.height - height),
                self.width,
                height,
            ),
        )
    }

    /// Fill this rectangle, skipping the drawing call when it is empty.
    pub fn fill(self, surface: &mut impl Surface, color: u16) {
        if !self.is_empty() {
            surface.fill(self.x, self.y, self.width, self.height, color);
        }
    }
}

fn offset_after(length: i32, gap: i32, available: i32) -> i32 {
    if length == 0 {
        return 0;
    }
    length.saturating_add(gap.max(0)).min(available)
}

/// A navigation target in the current layout. IDs must be unique per view.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Focusable {
    pub id: usize,
    pub bounds: Bounds,
    pub enabled: bool,
}

impl Focusable {
    pub const fn new(id: usize, bounds: Bounds) -> Self {
        Self {
            id,
            bounds,
            enabled: true,
        }
    }

    fn available(self) -> bool {
        self.enabled && !self.bounds.is_empty()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// Move spatial focus without wrapping, skipping disabled and empty targets.
///
/// Candidates must be in the requested direction by center point. Controls
/// overlapping the origin on the perpendicular axis are preferred (so a row
/// or column sticks together); then the nearest edges and centers break ties.
/// Exact ties preserve slice order. If the active target is absent or disabled,
/// focus the first available target. If no move is possible, retain focus.
pub fn move_focus(
    targets: &[Focusable],
    current: Option<usize>,
    direction: Direction,
) -> Option<usize> {
    let candidates = || targets.iter().copied().filter(|target| target.available());
    let Some(origin) = candidates().find(|target| Some(target.id) == current) else {
        return candidates().next().map(|target| target.id);
    };
    let (from, across) = axes(origin.bounds, direction);
    candidates()
        .filter(|target| target.id != origin.id)
        .filter_map(|target| {
            let (to, to_across) = axes(target.bounds, direction);
            let advance = (to.0 + to.1) - (from.0 + from.1);
            if advance <= 0 {
                return None;
            }
            let across_overlap = across.0.max(to_across.0) < across.1.min(to_across.1);
            let across_gap = (across.0 - to_across.1).max(to_across.0 - across.1).max(0);
            let gap = (to.0 - from.1).max(0);
            let center_offset = ((to_across.0 + to_across.1) - (across.0 + across.1)).abs();
            Some((
                (!across_overlap, gap + across_gap, center_offset, advance),
                target.id,
            ))
        })
        .min_by_key(|(score, _)| *score)
        .map(|(_, id)| id)
        .or(current)
}

type Interval = (i64, i64);

fn axes(bounds: Bounds, direction: Direction) -> (Interval, Interval) {
    let x = i64::from(bounds.x);
    let y = i64::from(bounds.y);
    let right = x + i64::from(bounds.width);
    let bottom = y + i64::from(bounds.height);
    match direction {
        Direction::Up => ((-bottom, -y), (x, right)),
        Direction::Down => ((y, bottom), (x, right)),
        Direction::Left => ((-right, -x), (y, bottom)),
        Direction::Right => ((x, right), (y, bottom)),
    }
}

/// A text action that can be drawn anywhere on a [Surface].
///
/// The caller owns focus, erases stale regions on relayout, and decides what
/// pressing the calculator's OK key does.
pub fn button(
    surface: &mut impl Surface,
    bounds: Bounds,
    label: &str,
    focused: bool,
    enabled: bool,
) {
    if bounds.is_empty() {
        return;
    }
    let (panel, text) = if !enabled {
        (theme::SURFACE, theme::MUTED)
    } else if focused {
        (theme::ACCENT, theme::NAVY)
    } else {
        (theme::BLUE, theme::INK)
    };
    bounds.fill(surface, panel);
    let content = bounds.inset(6, 2);
    if !content.is_empty() {
        let y = bounds.y.saturating_add((bounds.height - 10).max(0) / 2);
        surface.text_clipped(label, content.x, y, text, panel, content.clip(), true);
    }
}

/// A labeled on/off control. The switch stays at the right edge; the app owns
/// behavior and passes the current value and focus state for each repaint.
pub fn toggle(
    surface: &mut impl Surface,
    bounds: Bounds,
    label: &str,
    on: bool,
    focused: bool,
    enabled: bool,
) {
    let (label_bounds, switch) = bounds.split_right(32.min(bounds.width() / 2), 0);
    button(surface, label_bounds, label, focused, enabled);
    let panel = if !enabled {
        theme::SURFACE
    } else if focused {
        theme::ACCENT
    } else {
        theme::BLUE
    };
    switch.fill(surface, panel);
    let track = switch.inset(4, (switch.height() - 10).max(0) / 2);
    track.fill(surface, theme::NAVY);
    let knob_width = track.width() / 2;
    let knob = if on {
        track.split_right(knob_width, 0).1
    } else {
        track.split_left(knob_width, 0).0
    };
    knob.fill(
        surface,
        if !enabled {
            theme::PALE
        } else if on {
            theme::GREEN
        } else {
            theme::MUTED
        },
    );
}

/// Integer progress bar. Over-range values fill the bar; zero total is empty.
/// The caller owns the progress value and decides when this region needs repainting.
pub fn meter(surface: &mut impl Surface, bounds: Bounds, current: u32, total: u32, accent: u16) {
    bounds.fill(surface, theme::SURFACE);
    if bounds.is_empty() || total == 0 {
        return;
    }
    let width = (i64::from(bounds.width) * i64::from(current.min(total)) / i64::from(total)) as i32;
    bounds.split_left(width, 0).0.fill(surface, accent);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_supports_mixed_panels_and_saturates() {
        let panel = Bounds::new(0, 0, 320, 240).inset(8, 10);
        let (title, body) = panel.split_top(20, 2);
        assert_eq!(title.clip(), (8, 10, 304, 20));
        let (canvas, tool) = body.split_right(82, 3);
        assert_eq!(canvas.clip(), (8, 32, 219, 198));
        assert_eq!(tool.clip(), (230, 32, 82, 198));
        let (main, status) = canvas.split_bottom(12, 4);
        assert_eq!(main.clip(), (8, 32, 219, 182));
        assert_eq!(status.clip(), (8, 218, 219, 12));
        assert_eq!(main.split_left(0, 100).1, main);
        assert!(main.split_top(20, 200).1.is_empty());
        assert!(Bounds::new(0, 0, -1, 10).is_empty());
        assert!(Bounds::new(0, 0, 3, 3).inset(4, 4).is_empty());
        assert!(Bounds::new(0, 0, i32::MAX, 3).inset(i32::MAX, 0).is_empty());
    }

    #[test]
    fn focus_uses_geometry_and_skips_unavailable_controls() {
        let targets = [
            Focusable::new(4, Bounds::new(10, 10, 20, 20)),
            Focusable::new(8, Bounds::new(35, 35, 25, 20)),
            Focusable {
                enabled: false,
                ..Focusable::new(9, Bounds::new(35, 15, 20, 10))
            },
            Focusable::new(1, Bounds::new(50, 25, 20, 3)),
            Focusable::new(2, Bounds::new(38, 10, 0, 10)),
        ];
        assert_eq!(move_focus(&targets, None, Direction::Right), Some(4));
        assert_eq!(move_focus(&targets, Some(9), Direction::Right), Some(4));
        assert_eq!(move_focus(&targets, Some(4), Direction::Right), Some(1));
        assert_eq!(move_focus(&targets, Some(4), Direction::Down), Some(8));
        assert_eq!(move_focus(&targets, Some(1), Direction::Left), Some(4));
        assert_eq!(move_focus(&targets, Some(4), Direction::Up), Some(4));
        assert_eq!(move_focus(&targets, Some(4), Direction::Left), Some(4));
        assert_eq!(move_focus(&[], None, Direction::Left), None);
    }

    #[test]
    fn controls_draw_only_their_own_regions() {
        #[derive(Default)]
        struct Recorder {
            fills: [Option<(Bounds, u16)>; 4],
            clip: Option<Bounds>,
        }

        impl Surface for Recorder {
            fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, color: u16) {
                let slot = self.fills.iter_mut().find(|item| item.is_none()).unwrap();
                *slot = Some((Bounds::new(x, y, w, h), color));
            }

            fn line(&mut self, _: (i32, i32), _: (i32, i32), _: u16) {
                unreachable!()
            }

            fn text(&mut self, _: &str, _: i32, _: i32, _: u16, _: u16) {
                unreachable!()
            }

            fn text_clipped(
                &mut self,
                _: &str,
                _: i32,
                _: i32,
                _: u16,
                _: u16,
                (x, y, w, h): (i32, i32, i32, i32),
                _: bool,
            ) {
                self.clip = Some(Bounds::new(x, y, w, h));
            }
        }

        let bounds = Bounds::new(19, 9, 80, 16);
        let mut recorder = Recorder::default();
        button(&mut recorder, bounds, "Start", true, true);
        assert_eq!(recorder.fills[0], Some((bounds, theme::ACCENT)));
        assert_eq!(recorder.fills[1], None);
        assert_eq!(recorder.clip, Some(bounds.inset(6, 2)));

        let mut recorder = Recorder::default();
        meter(&mut recorder, bounds, 25, 100, theme::GREEN);
        assert_eq!(
            recorder.fills[..2],
            [
                Some((bounds, theme::SURFACE)),
                Some((Bounds::new(19, 9, 20, 16), theme::GREEN))
            ],
        );

        let mut recorder = Recorder::default();
        meter(&mut recorder, bounds, 1, 0, theme::GREEN);
        assert_eq!(recorder.fills[..2], [Some((bounds, theme::SURFACE)), None]);

        let mut recorder = Recorder::default();
        toggle(&mut recorder, bounds, "Listen", true, false, true);
        assert_eq!(
            recorder.fills[3],
            Some((Bounds::new(83, 12, 12, 10), theme::GREEN))
        );
    }

    #[test]
    fn focus_handles_extreme_coordinates_and_stable_ties() {
        let targets = [
            Focusable::new(1, Bounds::new(i32::MIN, i32::MIN, 20, 20)),
            Focusable::new(9, Bounds::new(i32::MAX, i32::MAX, 20, 20)),
            Focusable::new(2, Bounds::new(i32::MAX, i32::MAX, 20, 20)),
        ];
        assert_eq!(move_focus(&targets, Some(1), Direction::Right), Some(9));
        assert_eq!(move_focus(&targets, Some(9), Direction::Up), Some(1));
    }
}
