//! How much is drawn.

/// How much the machine is asked to draw.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Quality {
    Low,
    Medium,
    High,
}

impl Quality {
    /// The most pixels it draws, before the browser stretches them to fit.
    pub const fn pixels(self) -> f64 {
        match self {
            Quality::Low => 960.0 * 540.0,
            Quality::Medium => 1440.0 * 810.0,
            Quality::High => 2560.0 * 1440.0,
        }
    }

    pub fn lower(self) -> Option<Quality> {
        match self {
            Quality::Low => None,
            Quality::Medium => Some(Quality::Low),
            Quality::High => Some(Quality::Medium),
        }
    }

    pub fn higher(self) -> Option<Quality> {
        match self {
            Quality::Low => Some(Quality::Medium),
            Quality::Medium => Some(Quality::High),
            Quality::High => None,
        }
    }
}
