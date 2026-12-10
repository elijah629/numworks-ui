//! Short, allocation-free motion. The caller controls event polling and drawing.

/// A finite ease-out transition between two pixel positions or lengths.
#[derive(Clone, Copy, Debug)]
pub struct EaseOut {
    from: i16,
    to: i16,
    step: i32,
}

impl EaseOut {
    pub const FRAME_MS: u32 = 20;
    const STEPS: i32 = 4;

    pub const fn new(from: i16, to: i16) -> Self {
        Self { from, to, step: 0 }
    }

    pub fn position(&self) -> i32 {
        let remaining = Self::STEPS - self.step;
        let total = Self::STEPS * Self::STEPS;
        i32::from(self.to)
            + (i32::from(self.from) - i32::from(self.to)) * remaining * remaining / total
    }

    pub const fn target(&self) -> i32 {
        self.to as i32
    }

    pub fn is_running(&self) -> bool {
        self.from != self.to && self.step < Self::STEPS
    }

    pub fn advance(&mut self) {
        self.step = (self.step + 1).min(Self::STEPS);
    }
}

#[cfg(test)]
mod tests {
    use super::EaseOut;
    #[test]
    fn reaches_both_ends_without_overshoot() {
        for (from, to) in [(8, 208), (208, 8), (8, 8)] {
            let mut motion = EaseOut::new(from, to);
            assert_eq!(motion.position(), i32::from(from));
            assert_eq!(motion.is_running(), from != to);
            let mut previous = motion.position();
            for _ in 0..8 {
                motion.advance();
                let next = motion.position();
                assert!(next >= i32::from(from.min(to)) && next <= i32::from(from.max(to)));
                assert!(if from <= to {
                    next >= previous
                } else {
                    next <= previous
                });
                previous = next;
            }
            assert_eq!(motion.position(), i32::from(to));
            assert!(!motion.is_running());
        }
    }
}
