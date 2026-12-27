mod character;
mod curve;
pub mod draw;
mod extract;
pub mod managed;
mod model;
mod pack;
pub mod sound;
mod unity;

pub use character::{CharacterPart, PartJoint, character};
pub use curve::evaluate;
pub use extract::{Extracted, dropped_weapons, extract, makes, physics_settings};
pub use model::*;
pub use pack::{PackError, load, save};
pub use unity::{FormatError, LocalPointer, Result, fail};

pub fn script_execution_orders(game_data: &std::path::Path) -> Result<Vec<(String, i32)>> {
    use crate::unity::GameFiles;
    Ok(GameFiles::open(game_data)?.script_names())
}
