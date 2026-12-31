use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorError {
    NoLevel,
    NoWeapon(i32),
    NoMirrorObject,
    NoSpawnPoint(usize),
    NotABlock,
    BothAxesOnAFace,
    Gone(&'static str),
}

impl fmt::Display for EditorError {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoLevel => write!(to, "Level is null!"),
            Self::NoWeapon(index) => write!(to, "Cant find weapon with index: {index}"),
            Self::NoMirrorObject => write!(to, "the mirrored object of the last object is missing"),
            Self::NoSpawnPoint(index) => write!(to, "there is no spawn point {index}"),
            Self::NotABlock => write!(to, "only what has a box and a material takes ground and plants"),
            Self::BothAxesOnAFace => write!(to, "Cannot have both as snapAxis On Face!"),
            Self::Gone(what) => write!(to, "the {what} is gone"),
        }
    }
}

impl std::error::Error for EditorError {}
