pub mod animation;
pub mod assets;
mod character;
mod curve;
pub mod draw;
pub mod editor;
mod extract;
mod levels;
pub mod managed;
mod model;
mod pack;
mod random;

pub mod sound;
mod unity;
mod weapon_tiers;

pub use character::{CharacterPart, PartJoint, character};
pub use curve::evaluate;
pub use extract::{Extracted, dropped_weapons, extract, makes, physics_settings};
pub use levels::Levels;
pub use model::*;
pub use pack::{PackError, load, save};
pub use random::UnityRandom;
pub use unity::{FormatError, LocalPointer, Result, fail};
pub use weapon_tiers::WeaponTiers;

use crate::unity::GameFiles;

pub fn scripts_of_level(game_data: &std::path::Path, level: u32) -> Result<Vec<(String, Vec<String>)>> {
    let files = GameFiles::open(game_data)?;
    extract::scripts_of(&files, &format!("level{level}"))
}

pub fn script_execution_orders(game_data: &std::path::Path) -> Result<Vec<(String, i32)>> {
    Ok(GameFiles::open(game_data)?.script_names())
}
