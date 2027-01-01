use sf_game::MapWrapper;
use sf_maps::assets::{Assets, Placed};
use sf_maps::editor::CustomLevel;

use crate::editor_system_ui::BackToTheGame;
use crate::error::EditorError;
use crate::resources_manager::ResourcesManager;
use crate::scene::{Level, Marked, Picture, Scene, Thing};
use crate::workshop_level_manager::{Surroundings, WorkshopLevelManager};
use crate::world::{Outside, World, ticks_of_the_clock};

#[derive(Clone, Debug)]
pub struct CustomMap {
    pub things: Vec<Placed>,
    pub spawn_points: Vec<[f32; 3]>,
}

pub struct OutsideOfAMatch;

impl Outside for OutsideOfAMatch {
    fn take_local_control(&mut self, _: Thing) {
        unreachable!("players join a match, not its map");
    }

    fn init_ground_weapon_that_stays(&mut self, _: Thing) {
        unreachable!("only a match over the network lays weapons down");
    }

    fn init_network_index(&mut self, _: Thing, _: u16) {
        unreachable!("only a match over the network numbers things");
    }

    fn photograph(&mut self, _: Thing) -> Picture {
        unreachable!("a map has no camera");
    }

    fn get_pixel_bilinear(&self, _: Picture, _: f32, _: f32) -> [f32; 4] {
        unreachable!("a map has no camera");
    }

    fn encode_to_png(&mut self, _: [i32; 2], _: &[[f32; 4]]) -> Vec<u8> {
        unreachable!("a map has no camera");
    }

    fn play_one_shot(&mut self, _: Option<&str>) {
        unreachable!("only the editor has sounds of its own");
    }

    fn set_preference(&mut self, _: &str, _: i32) {
        unreachable!("a map changes no settings");
    }

    fn unscaled_time(&self) -> f32 {
        unreachable!("a map is built at once");
    }

    fn pause_sounds(&mut self, _: bool) {
        unreachable!("only the editor has sounds of its own");
    }

    fn go_back_to_the_game(&mut self, _: BackToTheGame) {
        unreachable!("the game goes on");
    }

    fn set_time_scale(&mut self, _: f32) {
        unreachable!("the clock goes on");
    }

    fn ticks_now(&self) -> i64 {
        ticks_of_the_clock()
    }

    fn log(&mut self, level: Level, text: String) {
        if level != Level::Info {
            eprintln!("{text}");
        }
    }
}

impl CustomMap {
    pub fn build(assets: &Assets, level: CustomLevel, map: MapWrapper) -> Result<Self, EditorError> {
        let resources = ResourcesManager::of(assets);
        let mut world = World::new(assets, OutsideOfAMatch);
        let mut levels = WorkshopLevelManager::default();
        levels.set_new_loaded_level(level, map);
        let around =
            Surroundings { resources: &resources, editor: None, is_play_testing: false, is_network_match: false };
        levels.init_current_loaded_level(false, around, &mut |_, _| {}, &mut world)?;
        world.end_the_frame();
        let map = *world.all_marked(Marked::MapInfo).first().ok_or(EditorError::NoLevel)?;
        world.set_position(map, sf_physics::math::Vec3::ZERO);
        Ok(Self { things: world.placed_below(map), spawn_points: world.spawn_points(map) })
    }
}
