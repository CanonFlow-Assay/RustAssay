use serde::Serialize;

/// A check outcome. The strength of the evidence is independent of exit numbering.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub enum Verdict {
    Pass,
    Fail,
    Inconclusive,
    ToolFailure,
}

impl Verdict {
    /// Retain the strongest outcome. The receipt separately retains all observations.
    #[must_use]
    pub const fn combine(self, other: Self) -> Self {
        use Verdict::{Fail, Inconclusive, Pass, ToolFailure};
        match (self, other) {
            (ToolFailure, _) | (_, ToolFailure) => ToolFailure,
            (Fail, _) | (_, Fail) => Fail,
            (Inconclusive, _) | (_, Inconclusive) => Inconclusive,
            (Pass, Pass) => Pass,
        }
    }

    #[must_use]
    pub const fn exit_code(self) -> u8 {
        match self {
            Self::Pass => 0,
            Self::Fail => 1,
            Self::Inconclusive => 2,
            Self::ToolFailure => 3,
        }
    }
}
