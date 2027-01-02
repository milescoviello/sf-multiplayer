use std::collections::HashMap;
use std::error::Error;
use std::sync::Arc;

use glam::Vec2;
use sf_characters::Anatomy;
use sf_game::{Controls, Device, Game, Passed, PlayTest, Preferences, TimeManager};
use sf_incontrol::CharacterActions;
use sf_level_editor::own_levels::map_of;
use sf_level_editor::scene::{Marked, Scene as _, Thing};
use sf_level_editor::world::World;
use sf_maps::assets::AssetFiles;
use sf_maps::draw::Art;
use sf_maps::{GameMap, UnityRandom};
use sf_physics::math::vec3;
use sf_physics::unity::Object;
use sf_world::GameFiles;

use super::surroundings::Surroundings;
use crate::board::Board;
use crate::figure::Figure;
use crate::hands::Hands;
use crate::inputs::Inputs;
use crate::match_view::MatchView;
use crate::noises::{Hum, SoundOfAThing};
use crate::painter::{Loose, MapNow};
use crate::particles::Obstacles;
use crate::render::Player;
use crate::show::Props;

const WHERE_IT_WAS_BUILT: [f32; 3] = [0.0; 3];

pub struct Trial {
    game: Game,
    view: MatchView,
    hands: Option<Hands>,
    things: Vec<Thing>,
    color_of_the_head: Option<[f32; 4]>,
}

impl Trial {
    pub fn begin(
        character: Thing,
        world: &World<Surroundings>,
        clock: TimeManager,
        (art, files, game_files): (&mut Art, &AssetFiles, &Arc<GameFiles>),
    ) -> Result<Self, Box<dyn Error>> {
        let (_, looks) = world.placed_below_all([character]);
        let color_of_the_head = Figure::new(&art.scene_of(files, &looks)?).head.map(|head| head.color);
        let root = *world.all_marked(Marked::MapInfo).last().ok_or("the level to try was not built")?;
        let (things, placed) = world.placed_below_all([root]);
        let map = map_of(&placed, "the level", WHERE_IT_WAS_BUILT, (art, files, &game_files.effect_numbers))?;
        let map = GameMap { spawn_points: vec![world.position(character).to_array()], ..map };
        let scene = art.scene_of(files, &placed)?;
        let game = Game::play_test(Arc::clone(game_files), &map, (world.random.clone(), clock))?;
        let mut view = MatchView::new(Props::of(art)?, &game);
        view.try_out(&map, &scene, &game);
        Ok(Self { game, view, hands: None, things, color_of_the_head })
    }

    pub fn step(&mut self, passed: &Passed, inputs: &mut Inputs, preferences: &Preferences) {
        self.view.show.end_of_frame();
        self.game.fixed_update(passed);
        self.update(passed, inputs, preferences);
    }

    /// What is made in an `Update` has its own one still in the same frame.
    pub fn update(&mut self, passed: &Passed, inputs: &mut Inputs, preferences: &Preferences) {
        let hands = self.hands.get_or_insert_with(|| {
            Hands::new(CharacterActions::create_with_any_bindings(preferences, &mut inputs.manager))
        });
        self.game.stage.any_input = inputs.unity.any_key();
        let controls = Controls { pressed: vec![], inputs: vec![(Device::Keyboard, hands.act(inputs))] };
        self.game.update(passed, &controls);
        self.game.late_update();
        self.view.show_the_frame(&mut self.game, passed);
    }

    pub fn has_ended(&self) -> bool {
        self.game.play_test.as_ref().is_some_and(PlayTest::has_ended)
    }

    pub fn set_the_dice(&mut self, random: UnityRandom) {
        self.game.stage.random = random;
    }

    /// What hangs on a body follows it, so the place where the editor built it must not hold it back.
    pub fn move_the_map(&self, things: &[Thing], as_built: MapNow) -> MapNow {
        let numbers: HashMap<Thing, usize> = things.iter().enumerate().map(|(number, own)| (*own, number)).collect();
        let [_, now] = self.view.maps(&self.game);
        let number = |place: usize| self.things.get(place).and_then(|thing| numbers.get(thing)).copied();
        let now = now.unwrap_or_default().with_numbers(number);
        let places = as_built.places.into_iter().filter(|(number, _)| !self.things.contains(&things[*number]));
        now.over(MapNow { places: places.collect(), ..as_built })
    }

    pub fn boards(&self) -> Vec<&Board> {
        self.view.show.props.boards()
    }

    pub fn players(&self) -> Vec<Player> {
        let shown = self.view.players_shown(&self.game).into_iter();
        shown.map(|own| Player { color_of_the_head: self.color_of_the_head.unwrap_or(own.color), ..own }).collect()
    }

    pub fn limbs(&self) -> Vec<(String, Object)> {
        let Anatomy { tree, nodes, .. } = &self.game.brawl.anatomy;
        let limbs = self.players().into_iter().flat_map(|own| own.limbs).enumerate();
        limbs.map(|(limb, own)| (format!("{limb} {}", tree.nodes[nodes[limb]].name), own)).collect()
    }

    pub fn loose(&self) -> Loose<'_> {
        self.view.loose(&self.game)
    }

    pub fn obstacles(&self) -> Obstacles {
        Obstacles::of(&self.game.stage.scene)
    }

    pub fn take_one_shots(&mut self) -> Vec<SoundOfAThing> {
        self.view.take_one_shots()
    }

    pub fn hums(&self) -> Vec<Hum> {
        self.view.hums()
    }
}

pub fn place_under_the_mouse(world: &World<Surroundings>, from_below: Vec2) -> Vec2 {
    let there = world.screen_point_to_ray(vec3(from_below.x, from_below.y, 0.0)).origin;
    Vec2::new(there.z, there.y)
}
