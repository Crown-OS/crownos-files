//! How large the files and folders are drawn: a few fixed steps, one chosen per view mode.

/// The sizes on offer, 1.0 being the size before zoom existed.
const STEPS: [f32; 5] = [0.75, 1.0, 1.25, 1.5, 2.0];
const DEFAULT: usize = 1;

/// One of the zoom steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Zoom(usize);

impl Default for Zoom {
    fn default() -> Self {
        Self(DEFAULT)
    }
}

impl Zoom {
    /// The multiplier for sizes drawn at this zoom.
    pub fn factor(self) -> f32 {
        STEPS[self.0]
    }

    /// The step a saved factor is closest to; anything unreadable gives the default.
    pub fn nearest(factor: f32) -> Self {
        if !factor.is_finite() {
            return Self::default();
        }
        let distance = |step: &f32| (step - factor).abs();
        STEPS
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| distance(a).total_cmp(&distance(b)))
            .map_or_else(Self::default, |(index, _)| Self(index))
    }

    /// The next larger step, or this one at the largest.
    pub fn step_in(self) -> Self {
        Self((self.0 + 1).min(STEPS.len() - 1))
    }

    /// The next smaller step, or this one at the smallest.
    pub fn step_out(self) -> Self {
        Self(self.0.saturating_sub(1))
    }

    /// The size before zoom existed.
    pub fn reset(self) -> Self {
        Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stepping_stops_at_the_smallest_and_largest() {
        let mut zoom = Zoom::default();
        assert_eq!(zoom.factor(), 1.0);
        for _ in 0..10 {
            zoom = zoom.step_in();
        }
        assert_eq!(zoom.factor(), 2.0);
        assert_eq!(zoom.step_in(), zoom);
        for _ in 0..10 {
            zoom = zoom.step_out();
        }
        assert_eq!(zoom.factor(), 0.75);
        assert_eq!(zoom.step_out(), zoom);
        assert_eq!(zoom.reset().factor(), 1.0);
    }

    #[test]
    fn a_saved_factor_snaps_to_the_nearest_step() {
        assert_eq!(Zoom::nearest(1.25).factor(), 1.25);
        assert_eq!(Zoom::nearest(1.4).factor(), 1.5);
        assert_eq!(Zoom::nearest(0.1).factor(), 0.75);
        assert_eq!(Zoom::nearest(9.0).factor(), 2.0);
        assert_eq!(Zoom::nearest(f32::NAN), Zoom::default());
    }
}
