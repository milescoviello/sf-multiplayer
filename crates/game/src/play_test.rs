use std::sync::Arc;

use sf_maps::{GameMap, StartScene, Tree, UnityRandom};
use sf_physics::math::Vec3;
use sf_world::GameFiles;

use crate::controller_handler::Device;
use crate::game::{Game, Opens};
use crate::options_holder::WeaponsSpawn;
use crate::time_manager::TimeManager;
use crate::workshop_maps_loader::WorkshopMapsLoader;

#[derive(Clone, Debug, Default)]
pub struct PlayTest {
    ends_in_seconds: Option<f32>,
}

impl PlayTest {
    pub(crate) fn end_after_a_death(&mut self) {
        const WAITS_FOR_SECONDS: f32 = 2.0;
        self.ends_in_seconds.get_or_insert(WAITS_FOR_SECONDS);
    }

    pub(crate) fn update(&mut self, seconds: f32) {
        self.ends_in_seconds.iter_mut().for_each(|left| *left -= seconds);
    }

    pub fn has_ended(&self) -> bool {
        self.ends_in_seconds.is_some_and(|left| left <= 0.0)
    }
}

/// The scene of the level editor has the same walls, which keep everybody in the plane of the game, and the same shaking
/// camera as the start scene.
fn surroundings(start: &StartScene) -> StartScene {
    let nodes = start.tree.nodes.iter().skip_while(|node| node.name != "Barriers").enumerate();
    let nodes = nodes.take_while(|(place, node)| *place == 0 || node.parent.is_some()).map(|(_, node)| node.clone());
    StartScene { tree: Tree { nodes: nodes.collect(), ..start.tree.clone() }, ..start.clone() }
}

impl Game {
    /// The scene of the level editor has no manager of a match. Who walks there acts as in the join room.
    pub fn play_test(
        files: Arc<GameFiles>,
        map: &GameMap,
        (random, clock): (UnityRandom, TimeManager),
    ) -> Result<Self, String> {
        let mut own = Self::open(files, Opens::PlayTest, WorkshopMapsLoader::default())?;
        own.play_test = Some(PlayTest::default());
        own.options.weapons_spawn = WeaponsSpawn::NEVER;
        own.stage.random = random;
        (own.clock, own.brawl.clock) = (clock, clock.time);
        if let Some(start) = &own.files.pack.start {
            own.brawl.open_the_start_scene(&mut own.stage, &surroundings(start));
        }
        own.brawl.load(&mut own.stage, &map.tree);
        own.brawl.size_what_was_built_by_hand(&mut own.stage, map.built_by_hand.as_ref());
        let stands_at = map.spawn_points.first().copied().map_or(Vec3::ZERO, Vec3::from_array);
        let fighter = own.brawl.join(&mut own.stage, stands_at).ok_or("the character has no body")?;
        own.controller_handler.seat(fighter, 0, Device::Keyboard, false);
        Ok(own)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use sf_maps::UnityRandom;
    use sf_physics::math::vec3;

    use crate::invented::files;
    use crate::{Controls, Game, PlayTest, TimeManager};

    #[test]
    fn whoever_tries_a_level_out_starts_at_its_door_and_leaves_two_seconds_after_a_death() {
        const FRAME_SECONDS: f32 = 1.0 / 60.0;
        let files = Arc::new(files());
        let map = sf_maps::GameMap { spawn_points: vec![[0.0, 3.0, 2.0]], ..files.pack.maps[0].clone() };
        let clock = TimeManager::new(files.pack.physics.step_seconds).at([5.0, 4.999]);
        let mut own = Game::play_test(files, &map, (UnityRandom::new(1), clock)).expect("the level is there");
        let hip = own.brawl.fighters[0].bodies[sf_characters::Limb::Hip as usize];
        let stands_at = own.stage.scene.place_of_the_object(hip).position;
        assert!((stands_at - vec3(0.0, 3.0, 2.0)).magnitude() < 2.0, "{stands_at:?}");
        let has_ended = |own: &Game| own.play_test.as_ref().is_some_and(PlayTest::has_ended);
        (0..30).for_each(|_| own.frame(FRAME_SECONDS, &Controls::default()));
        assert_eq!((own.brawl.fighters.len(), has_ended(&own)), (1, false));
        own.kill_player(0);
        let frames = (1..).take_while(|_| {
            own.frame(FRAME_SECONDS, &Controls::default());
            !has_ended(&own)
        });
        assert!((118..=121).contains(&frames.count()));
    }
}
