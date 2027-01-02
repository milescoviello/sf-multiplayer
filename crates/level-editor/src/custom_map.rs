use std::io;

use sf_game::{MapWrapper, ticks_of_the_clock};
use sf_maps::assets::{Assets, Placed};
use sf_maps::editor::CustomLevel;

use crate::editor_system_ui::BackToTheGame;
use crate::error::EditorError;
use crate::resources_manager::ResourcesManager;
use crate::scene::{Level, Marked, Picture, Scene, Thing};
use crate::workshop_level_manager::{Surroundings, WorkshopLevelManager};
use crate::world::{Outside, Photograph, World};

#[derive(Clone, Debug)]
pub struct CustomMap {
    pub things: Vec<Placed>,
    pub spawn_points: Vec<[f32; 3]>,
}

#[derive(Default)]
pub struct OutsideOfAMatch {
    network_indices: Vec<(Thing, u16)>,
    ground_weapons: Vec<Thing>,
}

impl Outside for OutsideOfAMatch {
    fn take_local_control(&mut self, _: Thing) {
        unreachable!("players join a match, not its map");
    }

    fn init_ground_weapon_that_stays(&mut self, thing: Thing) {
        self.ground_weapons.push(thing);
    }

    fn init_network_index(&mut self, thing: Thing, index: u16) {
        self.network_indices.push((thing, index));
    }

    fn photograph(&mut self, _: Photograph) -> Picture {
        unreachable!("a map has no camera");
    }

    fn write_scaled(&mut self, _: &str, _: Picture, _: [i32; 2]) -> io::Result<()> {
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
    pub fn build(
        assets: &Assets,
        level: CustomLevel,
        map: MapWrapper,
        is_network_match: bool,
    ) -> Result<Self, EditorError> {
        let resources = ResourcesManager::of(assets);
        let mut world = World::new(assets, OutsideOfAMatch::default());
        let mut levels = WorkshopLevelManager::default();
        levels.set_new_loaded_level(level, map);
        let around = Surroundings { resources: &resources, editor: None, is_play_testing: false, is_network_match };
        levels.init_current_loaded_level(false, around, &mut |_, _| {}, &mut world)?;
        world.end_the_frame();
        let map = *world.all_marked(Marked::MapInfo).first().ok_or(EditorError::NoLevel)?;
        world.set_position(map, sf_physics::math::Vec3::ZERO);
        let (own, mut things) = world.placed_below_all([map]);
        let OutsideOfAMatch { network_indices, ground_weapons } = &world.outside;
        for (thing, placed) in own.iter().zip(&mut things) {
            placed.network_index = network_indices.iter().find(|(own, _)| own == thing).map(|(_, index)| *index);
            placed.is_ground_weapon = ground_weapons.contains(thing);
        }
        Ok(Self { things, spawn_points: world.spawn_points(map) })
    }
}
