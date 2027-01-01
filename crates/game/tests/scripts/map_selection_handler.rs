use sf_game::{
    Bumpers, LocalWorkshopWrapper, MapCategoryUI, MapSelectionHandler, MapSelectionMenu, MapSelectionPreviewUI,
    MapType, MapWorldsEnum, Navigation, PresetMapCategoryUI, PresetSingleMapUI, PreviewTexture, SaveableCategory,
    SavedMaps, SingleMapUI, SingleWeaponCellUI, Steam, SteamRequest, Toggle, WorkshopMapWrapper,
};
use sf_maps::UnityRandom;
use sf_protocol::SteamId;

use crate::dice::Dice;
use crate::level_selection::{loaded, some, start};
use crate::{Answers, BLUE, RED, compare, hex, list, red_and_blue, yes};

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
        Toggle::Map(..) | Toggle::RandomOrder => [0.0; 3],
    }
}

fn is_there(own: &MapSelectionHandler, toggle: Toggle) -> bool {
    match toggle {
        Toggle::Category(_) | Toggle::RandomOrder => true,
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

fn menu(dice: &mut Dice, answers: &mut Answers) -> (MapSelectionHandler, UnityRandom, bool) {
    let random = start(dice);
    let levels = some(dice, 1, 20);
    let local_levels = dice.some(0, 10, |_, index| LocalWorkshopWrapper {
        map_name: format!("own {index}"),
        map_path: format!("C:/levels/{index}"),
        image_data: Some(vec![0; index as usize]),
        created_on: "made on a day".into(),
    });
    let preset_maps = if dice.one_in(3) {
        let maps = dice.some(0, 5, |_, index| PresetSingleMapUI { map_name: format!("preset {index}") });
        vec![PresetMapCategoryUI { world_enum: MapWorldsEnum::Lava, maps }]
    } else {
        vec![]
    };
    let count = dice.of(&[12, 12, 13, 5]);
    let tags: Vec<String> = (0..count).map(|_| if dice.one_in(6) { "Lava" } else { "blubb" }.to_owned()).collect();
    let used_keyboard = dice.chance();
    let saved = if dice.one_in(3) { String::new() } else { saved(dice) };
    let menu = MapSelectionMenu {
        preset_maps,
        category_active_color: RED,
        category_deactive_color: BLUE,
        random_order_maps_toggle: false,
    };
    let own = MapSelectionHandler::start(&saved, &tags, menu, &levels, &local_levels);
    answers.ask("Start", Some("nothing".into()));
    (own.expect("the saved maps can be read"), random, used_keyboard)
}

#[test]
fn the_menu_of_the_maps_does_what_it_does_in_the_game() {
    compare("MapSelectionHandler", |dice, answers| {
        let (mut own, mut random, used_keyboard) = menu(dice, answers);
        let mut kept = Kept { saved_maps: String::new(), selected: None };
        kept.follow(&mut own, used_keyboard);
        tell(answers, &own, Some(&kept.saved_maps));
        for _ in 0..25 {
            step(dice, answers, &mut own, &mut kept, (&mut random, used_keyboard));
        }
    });
}

fn shown(own: &MapSelectionHandler) -> Vec<(usize, usize)> {
    let of_a_category = |(index, category): (usize, &MapCategoryUI)| {
        let page = category.get_maps_for_page(own.page_index(), 8);
        let shown = page.filter(|map| category.category_maps[*map].map_toggle.is_some());
        shown.map(|map| (index, map)).collect::<Vec<_>>()
    };
    own.categories.iter().enumerate().flat_map(of_a_category).collect()
}

fn step(
    dice: &mut Dice,
    answers: &mut Answers,
    own: &mut MapSelectionHandler,
    kept: &mut Kept,
    (random, used_keyboard): (&mut UnityRandom, bool),
) {
    let count = own.categories.len() as u32;
    let shown = shown(own);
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

fn image(dice: &mut Dice) -> Option<Vec<u8>> {
    (!dice.one_in(4)).then(|| dice.some(0, 3, |dice, _| dice.roll(9) as u8))
}

fn ask_steam(answers: &mut Answers, steam: &Steam, requests: Vec<SteamRequest>) {
    for request in requests {
        let SteamRequest::RequestUserInformation(user) = request else { unreachable!("only names are asked for") };
        answers.say(format_args!("asks about {}", NAMES[user.0 as usize]));
    }
    assert!(steam.is_initialized);
}

const NAMES: [&str; 3] = ["b", "c", "d"];

#[test]
fn the_preview_shows_a_map_and_who_made_it_as_in_the_game() {
    compare("MapSelectionPreviewUI", |dice, answers| {
        let mut steam = Steam { is_initialized: true, ..Steam::default() };
        steam.own = SteamId(7);
        steam.persona_names.insert(SteamId(7), "a".into());
        for (user, name) in (0..).zip(NAMES) {
            if !dice.chance() {
                steam.persona_names.insert(SteamId(user), name.into());
            }
        }
        let (mut own, _, used_keyboard) = menu(dice, answers);
        let mut kept = Kept { saved_maps: String::new(), selected: None };
        kept.follow(&mut own, used_keyboard);
        let mut levels = some(&mut Dice::begin("no maps"), 0, 1);
        for index in 0..12 {
            levels.add_map_image(1 + dice.roll(200), vec![index]);
        }
        let of_the_game = own.categories.iter_mut().flat_map(|category| &mut category.category_maps);
        for map in of_the_game.filter(|map| map.map_type_enum == MapType::Landfall) {
            let index = map.map_index.parse().expect("a number");
            map.image_data = Some(levels.get_image_data_for_map_with_index(index));
        }
        let written = dice.some(1, 5, |dice, index| {
            let level = loaded(dice, index);
            WorkshopMapWrapper { author_id: dice.of(&[0, 1, 2]), preview_file_data: image(dice), ..level }
        });
        own.custom_maps_was_loaded(&written);
        answers.ask("CustomMapsWasLoaded", Some("nothing".into()));
        own.populate_page();
        let requests = own.init_the_cells(&steam);
        ask_steam(answers, &steam, requests);
        answers.ask("PopulatePage", Some("nothing".into()));
        assert_eq!(own.wait_for_the_authors(&steam), []);
        kept.follow(&mut own, used_keyboard);
        for _ in 0..25 {
            let cells = shown(&own);
            let load_image = |image: &[u8]| !image[0].is_multiple_of(3);
            match dice.roll(6) {
                0 => {
                    let function = dice.of(&["OnLeftArrowClicked", "OnRightArrowClicked"]);
                    if function == "OnLeftArrowClicked" {
                        own.on_left_arrow_clicked();
                    } else {
                        own.on_right_arrow_clicked();
                    }
                    let requests = own.init_the_cells(&steam);
                    ask_steam(answers, &steam, requests);
                    answers.ask(function, Some("nothing".into()));
                }
                1 => {
                    let user = dice.of(&[0, 1, 2]);
                    steam.persona_names.insert(SteamId(user), NAMES[user as usize].into());
                }
                2 => {
                    let (category, map) = dice.of(&cells);
                    own.on_preview([category, map], load_image);
                }
                _ => {
                    let (category, map) = dice.of(&cells);
                    let toggle = Toggle::Map(category, map);
                    let is_new = kept.selected != Some(toggle);
                    kept.select(&mut own, toggle, used_keyboard);
                    if is_new {
                        own.on_preview([category, map], load_image);
                    }
                }
            }
            let requests = own.wait_for_the_authors(&steam);
            ask_steam(answers, &steam, requests);
            kept.follow(&mut own, used_keyboard);
            tell_the_preview(answers, &own);
        }
    });
}

fn tell_the_preview(answers: &mut Answers, own: &MapSelectionHandler) {
    let MapSelectionPreviewUI { image, info_text, .. } = &own.preview_ui;
    let (alpha, image) = match image {
        None => (0.0_f32, "nothing".into()),
        Some(PreviewTexture::Default) => (1.0, "x".into()),
        Some(PreviewTexture::Loaded(image)) => (1.0, hex(image)),
    };
    answers.say(format_args!("{:08x} {image} {}", alpha.to_bits(), info_text.replace('\n', "|")));
    for cell in own.cells.values() {
        let SingleWeaponCellUI { map_index, map_name, author, date_time, description, image_data, .. } = cell;
        let image = hex(image_data.as_deref().unwrap_or_default());
        answers.say(format_args!("{map_index} {map_name} {author} {date_time} {} {image}", description.len()));
    }
}

#[test]
fn the_menu_of_the_maps_listens_to_buttons_and_pads_as_in_the_game() {
    compare("MapSelectionHandler.Listen", |dice, answers| {
        let (mut own, _, used_keyboard) = menu(dice, answers);
        let mut kept = Kept { saved_maps: String::new(), selected: None };
        kept.follow(&mut own, used_keyboard);
        let mut was_held = [false; 3];
        for _ in 0..25 {
            let is_held = [0; 3].map(|_| dice.one_in(5));
            let went_down: [bool; 3] = std::array::from_fn(|button| is_held[button] && !was_held[button]);
            was_held = is_held;
            match dice.roll(8) {
                0 | 1 => own.open(),
                2 => own.deactivate(),
                3 => own.on_right_arrow_clicked(),
                4 => own.on_left_arrow_clicked(),
                5 => own.on_random_order_maps_toggle_clicked(!own.random_order_maps),
                _ => {}
            }
            let [left_bumper, right_bumper, action3] = went_down;
            own.listen_for_controller_input(Bumpers { left_bumper, right_bumper, action3 });
            kept.follow(&mut own, used_keyboard);
            answers.say(format_args!("{} {}", yes(own.active), yes(own.random_order_maps)));
            tell(answers, &own, Some(&kept.saved_maps));
        }
    });
}
