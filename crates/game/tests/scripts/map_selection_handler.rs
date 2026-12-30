use sf_game::{
    LocalWorkshopWrapper, MapCategoryUI, MapSelectionHandler, MapWorldsEnum, Navigation, PresetMapCategoryUI,
    SaveableCategory, SavedMaps, SingleMapUI, Toggle, WorkshopMapWrapper,
};
use sf_maps::UnityRandom;

use crate::dice::Dice;
use crate::level_selection::{loaded, some, start};
use crate::{Answers, BLUE, RED, compare, list, red_and_blue, yes};

pub fn of_chance(dice: &mut Dice, loaded: Vec<WorkshopMapWrapper>) -> MapSelectionHandler {
    let worlds = [MapWorldsEnum::Woods, MapWorldsEnum::Lava, MapWorldsEnum::CustomLocal, MapWorldsEnum::CustomOnline];
    let categories = worlds.iter().enumerate().map(|(index, world)| MapCategoryUI::new(world.name(), index));
    let mut own = MapSelectionHandler::default();
    own.categories.extend(categories);
    for category in &mut own.categories {
        category.is_active = !dice.one_in(4);
    }
    let [woods, lava, local, online] = &mut own.categories[..] else { unreachable!("four worlds") };
    woods.add_map_to_category(SingleMapUI::of_the_game("level".into(), "Woods", 999, !dice.one_in(4)));
    for (least, category) in [woods, lava].into_iter().enumerate() {
        for level in dice.some(least as u32, 7, |dice, _| dice.roll(20)) {
            let map = SingleMapUI::of_the_game("level".into(), &category.category_name, level, !dice.one_in(4));
            category.add_map_to_category(map);
        }
    }
    for level in dice.some(0, 4, |_, index| index) {
        let level = LocalWorkshopWrapper {
            map_name: "own".into(),
            map_path: format!("C:/levels/{level}"),
            ..LocalWorkshopWrapper::default()
        };
        local.add_map_to_category(SingleMapUI::on_this_computer(level, "CustomLocal", !dice.one_in(4)));
    }
    for level in loaded {
        online.add_map_to_category(SingleMapUI::of_the_workshop(level, "CustomOnline", !dice.one_in(4)));
    }
    own.random_order_maps = dice.chance();
    own
}

struct Kept {
    saved_maps: String,
    selected: Option<Toggle>,
}

pub fn tell(answers: &mut Answers, own: &MapSelectionHandler, kept: Option<&str>) {
    let has_toggles = kept.is_some();
    let head = [yes(own.random_order_maps), &own.max_pages().to_string(), &own.page_index().to_string()].join(" ");
    answers.say(format_args!("{head} {}", kept.unwrap_or("nothing")));
    for category in &own.categories {
        let own_links = has_toggles.then_some(&category.category_toggle.navigation);
        let MapCategoryUI { category_name, is_active, index, category_maps, .. } = category;
        answers.say(format_args!("{category_name} {} {index} {}", yes(*is_active), links(own, own_links)));
        for map in category_maps {
            let SingleMapUI { is_locally_active, map_name, category_name, map_index, map_type_enum, .. } = map;
            let is_active = yes(*is_locally_active);
            answers.say(format_args!("{is_active} {map_name} {category_name} {map_index} {map_type_enum:?}"));
        }
        for map in &category_maps[category.get_maps_for_page(own.page_index(), 8)] {
            let own_links = map.map_toggle.as_ref().map(|toggle| &toggle.navigation);
            answers.say(format_args!("{} {}", map.map_index, links(own, own_links)));
        }
    }
    if has_toggles {
        for category in &own.categories {
            answers.say(red_and_blue(category.panel_color));
        }
        let [x, y, z] = own.selector.map(f32::to_bits);
        answers.say(format_args!("{x:08x} {y:08x} {z:08x}"));
    }
}

fn links(own: &MapSelectionHandler, navigation: Option<&Navigation>) -> String {
    let Some(Navigation { select_on_left, select_on_right, select_on_up, select_on_down }) = navigation else {
        return "none".into();
    };
    let name = |toggle: &Option<Toggle>| match toggle {
        Some(Toggle::Category(category)) => format!("c{category}"),
        Some(Toggle::Map(category, map)) if own.categories[*category].category_maps[*map].map_toggle.is_some() => {
            format!("{category}/{map}")
        }
        _ => "-".into(),
    };
    [select_on_left, select_on_right, select_on_up, select_on_down].map(name).join(" ")
}

#[test]
fn a_category_takes_the_first_world_that_is_free() {
    compare("MapSelectionHandler.FindFreeWorldEnum", |dice, answers| {
        start(dice);
        let mut names = Vec::new();
        for world in MapWorldsEnum::ALL {
            if !dice.one_in(6) {
                names.push(if dice.one_in(5) { world.name().to_lowercase() } else { world.name().to_owned() });
            }
        }
        let mut own = MapSelectionHandler::default();
        own.categories.extend(names.iter().enumerate().map(|(index, name)| MapCategoryUI::new(name, index)));
        let first = names.first().cloned().unwrap_or_default();
        let current = dice.of(&["blubb".to_owned(), first, "LAVA".to_owned()]);
        answers.say(format_args!("{current} {}", list(&names)));
        answers.ask("FindFreeWorldEnum", Some(own.find_free_world_enum(&current).name().to_owned()));
    });
}

fn saved(dice: &mut Dice) -> String {
    let random_ordered_maps = dice.chance();
    let categories = |dice: &mut Dice| {
        dice.some(0, 14, |dice, index| SaveableCategory {
            category_name: MapWorldsEnum::ALL[index.min(12) as usize].name().to_owned(),
            category_active: !dice.one_in(4),
            actives: dice.some(0, 20, |dice, _| dice.chance()),
            indexes: dice.some(0, 20, |dice, map| match index {
                10 => format!("C:/levels/{}", dice.roll(12)),
                11 => (7_000_000_000 + u64::from(map)).to_string(),
                _ => map.to_string(),
            }),
        })
    };
    let saveable_categories = (!dice.one_in(6)).then(|| categories(dice));
    serde_json::to_string(&SavedMaps { random_ordered_maps, saveable_categories }).expect("it can be written")
}

fn place_of(toggle: Toggle) -> [f32; 3] {
    match toggle {
        Toggle::Category(index) => [-300.25, (100.0 - f64::from(17.3_f32) * index as f64) as f32, 0.5],
        Toggle::Map(..) => [0.0; 3],
    }
}

fn is_there(own: &MapSelectionHandler, toggle: Toggle) -> bool {
    match toggle {
        Toggle::Category(_) => true,
        Toggle::Map(category, map) => own.categories[category].category_maps[map].map_toggle.is_some(),
    }
}

impl Kept {
    fn select(&mut self, own: &mut MapSelectionHandler, toggle: Toggle, used_keyboard: bool) {
        if self.selected == Some(toggle) {
            return;
        }
        if let Some(before) = self.selected.replace(toggle) {
            own.on_deselect(place_of(before));
        }
        own.select_ui(toggle, place_of(toggle), 0.0, used_keyboard);
    }

    fn follow(&mut self, own: &mut MapSelectionHandler, used_keyboard: bool) {
        if let Some(toggle) = own.to_select.take() {
            own.select_ui(toggle, place_of(toggle), 0.0, used_keyboard);
            self.select(own, toggle, used_keyboard);
        }
        self.selected = self.selected.filter(|toggle| is_there(own, *toggle));
        self.saved_maps = own.saves.take().unwrap_or_else(|| std::mem::take(&mut self.saved_maps));
    }
}

#[test]
fn the_menu_of_the_maps_does_what_it_does_in_the_game() {
    compare("MapSelectionHandler", |dice, answers| {
        let mut random = start(dice);
        let levels = some(dice, 1, 20);
        let local_levels = dice.some(0, 10, |_, index| LocalWorkshopWrapper {
            map_name: format!("own {index}"),
            map_path: format!("C:/levels/{index}"),
            ..LocalWorkshopWrapper::default()
        });
        let presets = if dice.one_in(3) {
            let maps = dice.some(0, 5, |_, index| format!("preset {index}"));
            vec![PresetMapCategoryUI { world_enum: MapWorldsEnum::Lava, maps }]
        } else {
            vec![]
        };
        let count = dice.of(&[12, 12, 13, 5]);
        let tags: Vec<String> = (0..count).map(|_| if dice.one_in(6) { "Lava" } else { "blubb" }.to_owned()).collect();
        let used_keyboard = dice.chance();
        let saved = if dice.one_in(3) { String::new() } else { saved(dice) };
        let own = MapSelectionHandler::start(&saved, &tags, (presets, [RED, BLUE]), &levels, &local_levels);
        let mut own = own.expect("the saved maps can be read");
        answers.ask("Start", Some("nothing".into()));
        let mut kept = Kept { saved_maps: String::new(), selected: None };
        kept.follow(&mut own, used_keyboard);
        tell(answers, &own, Some(&kept.saved_maps));
        for _ in 0..25 {
            step(dice, answers, &mut own, &mut kept, (&mut random, used_keyboard));
        }
    });
}

fn step(
    dice: &mut Dice,
    answers: &mut Answers,
    own: &mut MapSelectionHandler,
    kept: &mut Kept,
    (random, used_keyboard): (&mut UnityRandom, bool),
) {
    let count = own.categories.len() as u32;
    let shown: Vec<(usize, usize)> = (own.categories.iter().enumerate())
        .flat_map(|(index, category)| {
            let page = category.get_maps_for_page(own.page_index(), 8);
            page.filter(|map| category.category_maps[*map].map_toggle.is_some()).map(move |map| (index, map))
        })
        .collect();
    let nothing = Some("nothing".to_owned());
    match dice.roll(9) {
        0 => {
            own.on_left_arrow_clicked();
            answers.ask("OnLeftArrowClicked", nothing);
        }
        1 => {
            own.on_right_arrow_clicked();
            answers.ask("OnRightArrowClicked", nothing);
        }
        2 => {
            own.on_random_order_maps_toggle_clicked(dice.chance());
            answers.ask("OnRandomOrderMapsToggleClicked", nothing);
        }
        3 => {
            own.custom_maps_was_loaded(&dice.some(0, 5, loaded));
            answers.ask("CustomMapsWasLoaded", nothing);
        }
        4 | 6 if shown.is_empty() => {}
        4 => {
            let (category, map) = dice.of(&shown);
            own.on_single_map_toggle(category, map);
        }
        5 => {
            if own.on_map_category_toggle(dice.roll(count) as usize).is_none() {
                answers.ask("press", None);
            }
        }
        6 => {
            let (category, map) = dice.of(&shown);
            kept.select(own, Toggle::Map(category, map), used_keyboard);
        }
        7 => kept.select(own, Toggle::Category(dice.roll(count) as usize), used_keyboard),
        _ => {
            for _ in 0..6 {
                let drawn = own.get_random_level(random, true, &[], false);
                answers.say(format_args!("draws {}", drawn.expect("there are maps").map_index));
            }
        }
    }
    kept.follow(own, used_keyboard);
    tell(answers, own, Some(&kept.saved_maps));
}
