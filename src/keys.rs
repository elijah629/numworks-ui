//! One key map for dispatch and footer hints. Applications may supply their own
//! global map and override it per screen without allocating or editing strings.
use crate::icons::KeyGlyph;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    events: &'static [u16],
    pub glyph: KeyGlyph,
}

impl Shortcut {
    pub const fn new(events: &'static [u16], glyph: KeyGlyph) -> Self {
        Self { events, glyph }
    }

    pub fn matches(self, event: u16) -> bool {
        self.events.contains(&event)
    }
}

#[derive(Clone, Copy)]
pub struct Binding<A> {
    pub action: A,
    pub shortcut: Shortcut,
    pub label: &'static str,
}

impl<A> Binding<A> {
    pub const fn new(action: A, shortcut: Shortcut, label: &'static str) -> Self {
        Self {
            action,
            shortcut,
            label,
        }
    }
}

/// Local bindings take precedence by key. Mentioning an action in the local
/// layer replaces all inherited shortcuts for that action. Within a layer the
/// first matching key wins; list a primary shortcut before any alternatives.
#[derive(Clone, Copy)]
pub struct Bindings<'a, A> {
    global: &'a [Binding<A>],
    local: &'a [Binding<A>],
}

impl<'a, A: Copy + Eq> Bindings<'a, A> {
    pub const fn new(global: &'a [Binding<A>]) -> Self {
        Self { global, local: &[] }
    }

    pub const fn with_local(self, local: &'a [Binding<A>]) -> Self {
        Self {
            global: self.global,
            local,
        }
    }

    fn active(&self) -> impl Iterator<Item = &'a Binding<A>> + '_ {
        self.local.iter().chain(
            self.global
                .iter()
                .filter(|base| !self.local.iter().any(|local| local.action == base.action)),
        )
    }

    pub fn action(&self, event: u16) -> Option<A> {
        self.active()
            .find(|b| b.shortcut.matches(event))
            .map(|b| b.action)
    }

    /// Return a primary shortcut only if every key shown still belongs to
    /// this action. A partially overridden group hint would be misleading.
    fn primary(&self, action: A) -> Option<&Binding<A>> {
        self.active().find(|b| {
            b.action == action
                && !b.shortcut.events.is_empty()
                && b.shortcut
                    .events
                    .iter()
                    .all(|&event| self.action(event) == Some(action))
        })
    }

    pub fn hint(&self, action: A) -> Option<(KeyGlyph, &'static str)> {
        let binding = self.primary(action)?;
        (!binding.label.is_empty()).then_some((binding.shortcut.glyph, binding.label))
    }

    /// Change the wording on one screen without overriding a remapped key.
    pub fn hint_with<'b>(&self, action: A, label: &'b str) -> Option<(KeyGlyph, &'b str)> {
        Some((self.primary(action)?.shortcut.glyph, label))
    }
}

/// Common actions and event codes in the NumWorks EADK. A screen can ignore
/// actions it does not expose or use its own enum with the same shortcuts.
pub mod device {
    use super::{Binding, Bindings, KeyGlyph, Shortcut};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Action {
        Confirm,
        Run,
        Back,
        Home,
        Toolbox,
        Remove,
        Left,
        Right,
        Up,
        Down,
        ShiftUp,
        ShiftDown,
    }
    use Action::*;

    pub const OK: Shortcut = Shortcut::new(&[4], KeyGlyph::Ok);
    pub const EXE: Shortcut = Shortcut::new(&[52], KeyGlyph::Execute);
    pub const BACK: Shortcut = Shortcut::new(&[5], KeyGlyph::Back);
    pub const HOME: Shortcut = Shortcut::new(&[6], KeyGlyph::Legend("HOME"));
    pub const TOOLBOX: Shortcut = Shortcut::new(&[16], KeyGlyph::Toolbox);
    pub const DEL: Shortcut = Shortcut::new(&[17], KeyGlyph::Legend("DEL"));
    pub const LEFT: Shortcut = Shortcut::new(&[0], KeyGlyph::Left);
    pub const RIGHT: Shortcut = Shortcut::new(&[3], KeyGlyph::Right);
    pub const UP: Shortcut = Shortcut::new(&[1], KeyGlyph::Up);
    pub const DOWN: Shortcut = Shortcut::new(&[2], KeyGlyph::Down);
    pub const SHIFT_UP: Shortcut = Shortcut::new(&[55], KeyGlyph::Legend("SHIFT+UP"));
    pub const SHIFT_DOWN: Shortcut = Shortcut::new(&[56], KeyGlyph::Legend("SHIFT+DOWN"));

    pub const DEFAULTS: &[Binding<Action>] = &[
        Binding::new(Confirm, OK, "Select"),
        Binding::new(Run, EXE, "Run"),
        Binding::new(Back, BACK, "Back"),
        Binding::new(Home, HOME, "Home"),
        Binding::new(Toolbox, TOOLBOX, "Symbols"),
        Binding::new(Remove, DEL, "Delete"),
        Binding::new(Left, LEFT, ""),
        Binding::new(Right, RIGHT, ""),
        Binding::new(Up, UP, ""),
        Binding::new(Down, DOWN, ""),
        Binding::new(ShiftUp, SHIFT_UP, ""),
        Binding::new(ShiftDown, SHIFT_DOWN, ""),
    ];

    pub const BINDINGS: Bindings<'static, Action> = Bindings::new(DEFAULTS);
}

/// Bridge for pre-existing display-only hints, not for event dispatch. Use
/// typed bindings for controls which need shortcut remapping.
pub(crate) fn legacy_legend(name: &str) -> Option<KeyGlyph> {
    Some(match name {
        "Arrows" | "ARROWS" => KeyGlyph::Dpad,
        "U/D" | "UP/DOWN" => KeyGlyph::Vertical,
        "L/R" | "LEFT/RIGHT" => KeyGlyph::Horizontal,
        "UP" => KeyGlyph::Up,
        "DOWN" => KeyGlyph::Down,
        "LEFT" => KeyGlyph::Left,
        "RIGHT" => KeyGlyph::Right,
        "OK" => KeyGlyph::Ok,
        "EXE" => KeyGlyph::Execute,
        "BACK" => KeyGlyph::Back,
        "HOME" => device::HOME.glyph,
        "TOOLBOX" => KeyGlyph::Toolbox,
        "DEL" => device::DEL.glyph,
        "SHIFT+UP" => device::SHIFT_UP.glyph,
        "SHIFT+DOWN" => device::SHIFT_DOWN.glyph,
        "SHIFT+U/D" => KeyGlyph::Legend("SHIFT+U/D"),
        "XNT/VAR" => KeyGlyph::Legend("XNT/VAR"),
        "VAR" => KeyGlyph::Legend("VAR"),
        "XNT" => KeyGlyph::Legend("XNT"),
        "ALPHA" => KeyGlyph::Legend("ALPHA"),
        "+/-" => KeyGlyph::Legend("+/-"),
        "1-5" => KeyGlyph::Legend("1-5"),
        "OK/EXE" => KeyGlyph::Legend("OK/EXE"),
        "OK/EXE/BACK" => KeyGlyph::Legend("OK/EXE/BACK"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        device::{self, Action},
        *,
    };

    #[test]
    fn override_replaces_action_and_hides_keys_that_it_steals() {
        let overrides = [Binding::new(Action::Run, device::OK, "Solve")];
        let bindings = device::BINDINGS.with_local(&overrides);
        assert_eq!(bindings.action(4), Some(Action::Run));
        assert_eq!(bindings.action(52), None);
        assert_eq!(bindings.action(55), Some(Action::ShiftUp));
        assert_eq!(bindings.action(999), None);
        assert_eq!(bindings.hint(Action::Run), Some((KeyGlyph::Ok, "Solve")));
        assert_eq!(bindings.hint(Action::Confirm), None);
    }

    #[test]
    fn partial_key_conflicts_do_not_show_a_misleading_group_hint() {
        let defaults = [Binding::new(
            Action::Up,
            Shortcut::new(&[1, 2], KeyGlyph::Vertical),
            "Scroll",
        )];
        let local = [Binding::new(Action::Down, device::DOWN, "Next")];
        let bindings = Bindings::new(&defaults).with_local(&local);
        assert_eq!(bindings.action(1), Some(Action::Up));
        assert_eq!(bindings.action(2), Some(Action::Down));
        assert_eq!(bindings.hint(Action::Up), None);
        assert_eq!(bindings.hint(Action::Down), Some((KeyGlyph::Down, "Next")));
    }
}
