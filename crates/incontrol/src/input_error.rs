use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputError {
    NotSetUp,
    IndexOutOfRange,
    PendingTickNotCommitted,
    EarlierTick,
}

impl fmt::Display for InputError {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str(match self {
            Self::NotSetUp => "InputManager is not initialized. Call InputManager.Setup() first.",
            Self::IndexOutOfRange => "Array index is out of range.",
            Self::EarlierTick => "Cannot be updated with an earlier tick.",
            Self::PendingTickNotCommitted => "Cannot be updated for a new tick until pending tick is committed.",
        })
    }
}

impl Error for InputError {}
