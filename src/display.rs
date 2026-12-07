//! Display transport for a 320×240 RGB565 screen.
pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 240;

/// Packed rectangle matching the Epsilon EADK C ABI.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

impl Rect {
    /// True if this is a nonempty in-bounds rectangle with exactly enough pixels.
    pub fn accepts(self, pixels: &[u16]) -> bool {
        self.width != 0
            && self.height != 0
            && usize::from(self.x) + usize::from(self.width) <= WIDTH
            && usize::from(self.y) + usize::from(self.height) <= HEIGHT
            && pixels.len() == usize::from(self.width) * usize::from(self.height)
    }
}

/// A synchronous RGB565 display. Pixel slices contain tightly packed rows.
pub trait Display {
    fn wait_for_vblank(&mut self);
    fn push_rect(&mut self, rect: Rect, pixels: &[u16]);
}

/// Epsilon external-app transport. Keep app metadata, entry point and panic handler in the executable.
#[cfg(all(feature = "eadk", target_os = "none"))]
pub struct EadkDisplay;

#[cfg(all(feature = "eadk", target_os = "none"))]
mod firmware {
    use super::{Display, EadkDisplay, Rect};

    extern "C" {
        fn eadk_display_push_rect(rect: Rect, pixels: *const u16);
        fn eadk_display_wait_for_vblank() -> bool;
        fn eadk_random() -> u32;
    }

    impl Display for EadkDisplay {
        fn wait_for_vblank(&mut self) {
            // SAFETY: Epsilon supplies the EADK syscall for external apps.
            let _ = unsafe { eadk_display_wait_for_vblank() };
        }

        fn push_rect(&mut self, rect: Rect, pixels: &[u16]) {
            if rect.accepts(pixels) {
                // SAFETY: validated slice covers the in-bounds packed rectangle;
                // EADK copies synchronously and does not retain the pointer.
                unsafe { eadk_display_push_rect(rect, pixels.as_ptr()) };
            }
        }
    }

    /// Randomness supplied by Epsilon, useful for selecting a session accent.
    pub fn random() -> u32 {
        // SAFETY: this firmware syscall has no parameters or pointer arguments.
        unsafe { eadk_random() }
    }
}

#[cfg(all(feature = "eadk", target_os = "none"))]
pub use firmware::random;
