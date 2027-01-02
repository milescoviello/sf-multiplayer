mod achievements;
mod answers;
mod chat_manager;
mod code_animation;
mod crown;
mod curves;
mod dice;
mod dust;
mod game_manager;
mod level_files;
mod level_selection;
mod map_scripts;
mod map_selection_handler;
mod online_box;
mod online_lobby;
mod options_holder;
mod physics_animation;
mod play_move_animations;
mod projectile_packages;
mod starts;
mod stat_level;
mod steam_manager;
mod strongly_typed_binder;
mod tmp_input_field;
mod unused_scripts;
mod weapon_selection_handler;
mod workshop_maps_loader;

use std::fmt::Write;

use answers::{Answers, compare, list, yes};

pub const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
pub const BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

pub fn red_and_blue(panel_color: Option<[f32; 4]>) -> String {
    const AS_IT_WAS_DRAWN: [f32; 4] = [1.0; 4];
    let [red, _, blue, _] = panel_color.unwrap_or(AS_IT_WAS_DRAWN).map(f32::to_bits);
    format!("{red:08x} {blue:08x}")
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold("x".into(), |mut text, byte| {
        write!(text, "{byte:02x}").expect("a string takes all");
        text
    })
}
