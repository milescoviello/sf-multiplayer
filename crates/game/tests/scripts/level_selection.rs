use sf_game::{
    LevelSelection, MapType, MapWorldsEnum, MapWrapper, OptionsHolder, Preferences, SingleMapUI, Visibility,
    WorkshopMapWrapper,
};
use sf_maps::{Levels, UnityRandom};

use crate::dice::Dice;
use crate::{compare, hex, list, map_selection_handler as maps, yes};

pub fn some(dice: &mut Dice, least: u32, most: u32) -> LevelSelection {
    let mut list = || dice.some(least, most, |dice, _| 1 + dice.roll(200));
    LevelSelection::new(Levels {
        forest: list(),
        desert: list(),
        factory: list(),
        castle: list(),
        winter: list(),
        western: list(),
        laser: list(),
        lava: list(),
        xmas: list(),
        halloween: list(),
        ..Levels::default()
    })
}

pub fn start(dice: &mut Dice) -> UnityRandom {
    UnityRandom::new(dice.roll(1_000_000) as i32)
}

pub fn loaded(dice: &mut Dice, index: u32) -> WorkshopMapWrapper {
    WorkshopMapWrapper {
        level_name: format!("level {index}"),
        date_time: format!("day {index}"),
        publish_id: 7_000_000_000 + u64::from(index),
        visibility: dice.of(&[Visibility::Public, Visibility::FriendsOnly, Visibility::Private]),
        ..WorkshopMapWrapper::default()
    }
}

pub fn in_words(map: &MapWrapper) -> String {
    format!("{}:{}", map.map_type, hex(&map.map_data))
}

#[test]
fn the_worlds_come_in_their_order() {
    compare("LevelSelection.GetOrderedLevel", |dice, answers| {
        start(dice);
        let least = u32::from(!dice.one_in(4));
        let mut own = some(dice, least, 3);
        let (mut options, mut preferences) = (OptionsHolder::default(), Preferences::new());
        if dice.chance() {
            preferences.insert("HasChangedLevelPref".into(), dice.roll(2) as i32);
        }
        for _ in 0..50 {
            let level = own.get_ordered_level(&mut options, &preferences);
            answers.ask("GetOrderedLevel", level.map(|level| level.to_string()));
            answers.say(options.maps);
        }
    });
}

#[test]
fn every_world_has_its_levels() {
    compare("LevelSelection.GetLevelsWithWorld", |dice, answers| {
        start(dice);
        let own = some(dice, 0, 4);
        for world in MapWorldsEnum::ALL {
            answers.say(format_args!("{} {}", world.name(), list(own.get_levels_with_world(world))));
        }
    });
}

#[test]
fn a_map_becomes_the_bytes_of_the_game() {
    compare("LevelSelection.MakeMapWrapperOf", |dice, answers| {
        start(dice);
        let kind = dice.of(&[MapType::Landfall, MapType::CustomLocal, MapType::CustomOnline]);
        let index = match kind {
            MapType::Landfall => (dice.roll(2000) as i32 - 1000).to_string(),
            MapType::CustomOnline => (1_234_567_890_123 * u64::from(dice.roll(1000))).to_string(),
            MapType::CustomLocal => {
                let longest = dice.of(&[3, 40, 300]);
                let letters = dice.some(0, longest, |dice, _| dice.of(&['a', 'Z', '/', ' ', ':', 'å', '画']));
                letters.into_iter().collect()
            }
        };
        answers.say(format_args!("{kind:?} {index}"));
        some(dice, 0, 0);
        let map = SingleMapUI { map_type_enum: kind, map_index: index, ..SingleMapUI::default() };
        answers.ask("MakeMapWrapperOf", LevelSelection::make_map_wrapper_of(&map).as_ref().map(in_words));
    });
}

#[test]
fn the_next_level_is_the_one_the_game_takes() {
    compare("LevelSelection.GetNextLevel", |dice, answers| {
        let mut random = start(dice);
        let mut own = some(dice, 0, 0);
        own.levels.multiplayer_black_list = dice.some(0, 5, |dice, _| dice.roll(20));
        let is_network_match = dice.chance();
        let custom_levels = dice.some(0, 5, loaded);
        if !dice.one_in(4) {
            own.workshop_loader.last_map_needed_downloading = dice.chance();
            own.workshop_loader.is_downloading = dice.chance();
            own.workshop_loader.loaded_custom_levels.clone_from(&custom_levels);
            let (is_downloading, needed) = (own.is_downloading_maps(), own.last_map_needed_downloading());
            answers.say(format_args!("{} {}", yes(is_downloading), yes(needed)));
        }
        let mut handler = maps::of_chance(dice, custom_levels);
        for _ in 0..70 {
            let next = own.get_next_level(&mut handler, &mut random, is_network_match);
            answers.ask("GetNextLevel", next.as_ref().map(in_words));
        }
        answers.say(list(LevelSelection::get_all_custom_maps_active(&handler)));
        LevelSelection::remove_all_local_maps_from_workshop_cycle(&mut handler);
        maps::tell(answers, &handler, None);
    });
}

#[test]
fn the_scenes_are_counted_as_in_the_game() {
    compare("LevelSelection.Start", |dice, answers| {
        start(dice);
        let level_count = dice.roll(200) as i32;
        let is_editor = dice.chance();
        let has_a_loader = dice.chance();
        let mut own = some(dice, 0, 0);
        let is_started = dice.chance();
        if is_started {
            own.start(level_count, is_editor);
        }
        own.set_new_custom_map_cycle(&[], |text| answers.say(format_args!("logs {text}")));
        let knows_the_loader = yes(has_a_loader && is_started);
        answers.say(format_args!("{} {} {knows_the_loader}", own.number_of_maps, own.force_id));
    });
}
