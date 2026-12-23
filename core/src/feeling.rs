use serde::{Deserialize, Serialize};

/// Ce que le pilote a senti dans un virage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Feeling {
    FrontSlides,
    RearSlides,
    LocksUp,
    Spins,
    Nothing,
}
