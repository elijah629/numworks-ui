//! Focus and confirmation for vertical menus, independent of drawing and hardware.

/// What happens when navigation reaches the first or last row.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Edge {
    #[default]
    Clamp,
    Wrap,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    Previous,
    Next,
    Confirm,
    Cancel,
}

// Public EADK physical key/event IDs. Keep the menu usable without the ARM adapter.
const UP: u16 = 1;
const DOWN: u16 = 2;
const OK: u16 = 4;
const BACK: u16 = 5;
const HOME: u16 = 6;
const EXE: u16 = 52;

impl Action {
    /// Decode an unmodified Epsilon event, ignoring unrelated keys.
    pub const fn from_event(code: u16) -> Option<Self> {
        match code {
            UP => Some(Self::Previous),
            DOWN => Some(Self::Next),
            OK | EXE => Some(Self::Confirm),
            BACK | HOME => Some(Self::Cancel),
            _ => None,
        }
    }

    /// Decode newly pressed physical keys, not the full held-key bitmap.
    ///
    /// Cancel takes priority. An arrow plus OK/EXE only moves focus; pressing
    /// both arrows together is ignored.
    pub const fn from_pressed(bits: u64) -> Option<Self> {
        if bits & ((1 << BACK) | (1 << HOME)) != 0 {
            return Some(Self::Cancel);
        }
        match (bits & (1 << UP) != 0, bits & (1 << DOWN) != 0) {
            (true, false) => Some(Self::Previous),
            (false, true) => Some(Self::Next),
            (true, true) => None,
            (false, false) if bits & ((1 << OK) | (1 << EXE)) != 0 => Some(Self::Confirm),
            _ => None,
        }
    }
}

/// Outcome of one menu action. Only the old and new rows need repainting when focus changes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Update {
    None,
    FocusChanged { from: usize, to: usize },
    Activated(usize),
    Cancelled,
}

/// A fixed-length menu. Items and rendering remain with the caller.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Selection {
    len: usize,
    index: usize,
    edge: Edge,
}

impl Selection {
    /// Start at the first row; navigation stops at each edge.
    pub const fn new(len: usize) -> Self {
        Self::with_edge(len, Edge::Clamp)
    }

    /// Start at the first row with an explicit edge behavior.
    pub const fn with_edge(len: usize, edge: Edge) -> Self {
        Self {
            len,
            index: 0,
            edge,
        }
    }

    pub const fn focused(&self) -> Option<usize> {
        if self.len == 0 {
            None
        } else {
            Some(self.index)
        }
    }

    /// Focus a particular row. An unchanged or out-of-range index leaves focus alone.
    pub fn set_focus(&mut self, index: usize) -> Update {
        let from = self.index;
        if index >= self.len || index == from {
            Update::None
        } else {
            self.index = index;
            Update::FocusChanged { from, to: index }
        }
    }

    /// Move focus, activate the focused item, or cancel.
    pub fn apply(&mut self, action: Action) -> Update {
        if action == Action::Cancel {
            return Update::Cancelled;
        }
        let Some(from) = self.focused() else {
            return Update::None;
        };
        let wrap = self.edge == Edge::Wrap;
        let last = self.len - 1;
        let to = match action {
            Action::Previous if from == 0 && wrap => last,
            Action::Previous => from.saturating_sub(1),
            Action::Next if from == last && wrap => 0,
            Action::Next => (from + 1).min(last),
            Action::Confirm => return Update::Activated(from),
            Action::Cancel => return Update::Cancelled,
        };
        self.set_focus(to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_moves_and_clamps() {
        let mut menu = Selection::new(2);
        assert_eq!(menu.focused(), Some(0));
        assert_eq!(menu.apply(Action::Previous), Update::None);
        assert_eq!(
            menu.apply(Action::Next),
            Update::FocusChanged { from: 0, to: 1 }
        );
        assert_eq!(menu.apply(Action::Next), Update::None);
        assert_eq!(menu.apply(Action::Confirm), Update::Activated(1));
        assert_eq!(
            menu.apply(Action::Previous),
            Update::FocusChanged { from: 1, to: 0 }
        );
        assert_eq!(menu.apply(Action::Confirm), Update::Activated(0));
    }

    #[test]
    fn direct_focus_checks_bounds() {
        let mut menu = Selection::new(3);
        assert_eq!(menu.set_focus(2), Update::FocusChanged { from: 0, to: 2 });
        assert_eq!(menu.set_focus(2), Update::None);
        assert_eq!(menu.set_focus(3), Update::None);
        assert_eq!(menu.apply(Action::Confirm), Update::Activated(2));
    }

    #[test]
    fn wrap_in_both_directions() {
        let mut menu = Selection::with_edge(4, Edge::Wrap);
        assert_eq!(
            menu.apply(Action::Previous),
            Update::FocusChanged { from: 0, to: 3 }
        );
        assert_eq!(
            menu.apply(Action::Next),
            Update::FocusChanged { from: 3, to: 0 }
        );
    }

    #[test]
    fn empty_and_singleton_menus() {
        let mut menu = Selection::with_edge(0, Edge::Wrap);
        assert_eq!(menu.focused(), None);
        for action in [Action::Previous, Action::Next, Action::Confirm] {
            assert_eq!(menu.apply(action), Update::None);
        }
        assert_eq!(menu.apply(Action::Cancel), Update::Cancelled);
        let mut menu = Selection::with_edge(1, Edge::Wrap);
        assert_eq!(menu.apply(Action::Previous), Update::None);
        assert_eq!(menu.apply(Action::Next), Update::None);
        assert_eq!(menu.apply(Action::Confirm), Update::Activated(0));
    }

    #[test]
    fn event_and_physical_switches_agree() {
        for (code, action) in [
            (UP, Action::Previous),
            (DOWN, Action::Next),
            (OK, Action::Confirm),
            (EXE, Action::Confirm),
            (BACK, Action::Cancel),
            (HOME, Action::Cancel),
        ] {
            assert_eq!(Action::from_event(code), Some(action));
            assert_eq!(Action::from_pressed(1 << code), Some(action));
        }
        assert_eq!(Action::from_event(16), None);
        assert_eq!(Action::from_pressed(0), None);
        assert_eq!(Action::from_pressed((1 << UP) | (1 << DOWN)), None);
        assert_eq!(
            Action::from_pressed((1 << DOWN) | (1 << EXE)),
            Some(Action::Next)
        );
        assert_eq!(
            Action::from_pressed((1 << BACK) | (1 << OK)),
            Some(Action::Cancel)
        );
    }
}
