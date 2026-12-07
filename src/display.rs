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

/// Epsilon external-app transport. Keep metadata, startup, and panic handling
/// in the app executable. Prefer passing an existing [`crate::eadk::Epsilon`]
/// directly when the app uses other EADK peripherals.
#[cfg(all(feature = "eadk", target_arch = "arm", target_os = "none"))]
pub struct EadkDisplay;

#[cfg(all(feature = "eadk", target_arch = "arm", target_os = "none"))]
mod firmware {
    use super::{Display, EadkDisplay, Rect};
    use numworks_eadk::{screen, Epsilon};

    impl Display for Epsilon {
        #[inline]
        fn wait_for_vblank(&mut self) {
            let _ = self.display().wait_for_vblank();
        }

        #[inline]
        fn push_rect(&mut self, rect: Rect, pixels: &[u16]) {
            if let Ok(area) = screen::Rect::new(rect.x, rect.y, rect.width, rect.height) {
                // The device adapter checks the exact RGB565 slice length and
                // forwards the original pointer in one firmware call.
                let _ = self.display().write_pixels(area, pixels);
            }
        }
    }

    impl Display for EadkDisplay {
        #[inline]
        fn wait_for_vblank(&mut self) {
            Display::wait_for_vblank(&mut Epsilon::new());
        }

        #[inline]
        fn push_rect(&mut self, rect: Rect, pixels: &[u16]) {
            Display::push_rect(&mut Epsilon::new(), rect, pixels);
        }
    }

    /// Firmware randomness, e.g. to choose a session accent.
    pub fn random() -> u32 {
        Epsilon::new().system().random_u32()
    }
}

#[cfg(all(feature = "eadk", target_arch = "arm", target_os = "none"))]
pub use firmware::random;
