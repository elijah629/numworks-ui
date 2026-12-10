#![no_std]
#![forbid(unsafe_code)]

//! Allocation-free controls, layout, drawing primitives and math input for NumWorks.
//! The app supplies a drawing surface and owns hardware, routes, and solvers.
pub mod components;
pub mod editor;
pub mod icons;
pub mod keys;
pub mod layout;
pub mod math;
pub mod selection;
pub mod table;
pub mod text;
pub mod theme;
#[cfg(feature = "graphics")]
pub mod typography;
pub mod widgets;

pub trait Surface {
    fn fill(&mut self, x: i32, y: i32, width: i32, height: i32, color: u16);
    fn line(&mut self, from: (i32, i32), to: (i32, i32), color: u16);
    fn text(&mut self, label: &str, x: i32, y: i32, fg: u16, bg: u16);
    fn heading(&mut self, label: &str, x: i32, y: i32, fg: u16, bg: u16) {
        self.text(label, x, y, fg, bg);
    }
    #[allow(clippy::too_many_arguments)]
    fn text_clipped(
        &mut self,
        label: &str,
        x: i32,
        y: i32,
        fg: u16,
        bg: u16,
        clip: (i32, i32, i32, i32),
        small: bool,
    );
}

#[cfg(test)]
mod tests {
    use super::{editor::*, math::Layout, theme::*};

    #[test]
    fn physical_key_input_and_fraction_layout() {
        let mut editor = Editor::new("");
        assert!(insert_event(&mut editor, 42));
        assert!(insert_event(&mut editor, 40));
        assert!(insert_event(&mut editor, 43));
        assert_eq!(editor.source().as_str(), "1/(2)");
        let source = editor.source();
        let mut layout = Layout::new(source.as_str());
        let root = layout.expression(0);
        assert!(layout.node(root).up > 7);
        assert_ne!(layout.cursor(root, 1, 0, 0), layout.cursor(root, 4, 0, 0));
        assert_eq!(decimal_key(50), None);
        assert_eq!(decimal_key(49), Some(DecimalKey::Point));
        assert_eq!(decimal_key(30), Some(DecimalKey::Digit(7)));
    }
    #[test]
    fn palette_is_seeded() {
        assert_eq!(session_accent(2), DEFAULT_ACCENT);
        assert_eq!(session_accent(2), session_accent(11));
        assert_ne!(session_accent(1), session_accent(2));
    }
}

pub mod display;
pub mod draft;
#[cfg(feature = "graphics")]
pub mod render;
#[cfg(feature = "graphics")]
pub use {embedded_graphics, embedded_layout};

#[cfg(all(feature = "eadk", target_arch = "arm", target_os = "none"))]
pub use numworks_eadk as eadk;
