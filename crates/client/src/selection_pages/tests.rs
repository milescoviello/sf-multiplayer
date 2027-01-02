use std::collections::HashMap;

use sf_game::{
    LevelSelection, LocalWorkshopWrapper, MapSelectionHandler, MapSelectionMenu, MapType, Preferences,
    WeaponCategoryTag, WeaponCell, WeaponOfThePlayer, WeaponSelectionHandler,
};
use sf_maps::Levels;
use sf_maps::draw::{
    CategoryRow, Element, Frame, Keybindings, LabeledToggle, MapPage, Panel, PauseMenu, PreviewCanvas, Screen,
    SelectionPage, Toggle,
};

use super::{Bumpers, Handlers, SelectionPages, parts_of};
use crate::board::Board;
use crate::event_system::set_selected;
use crate::invented_screen::{button, element, label, picture};
use crate::map_picture::{MapPicture, Preview};
use crate::pause_manager::{PauseManager, Request};
use crate::picture::Picture;
use crate::saved_choices::SavedChoices;

const ON: [f32; 4] = [0.25, 0.25, 0.25, 1.0];
const OFF: [f32; 4] = [0.5, 0.5, 0.5, 1.0];
const MAPS: usize = 10;

#[derive(Default)]
struct Builder {
    elements: Vec<Element>,
}

impl Builder {
    fn add(&mut self, parent: usize, name: &str, x: f32) -> usize {
        let frame = Frame { anchors: [[0.0; 2]; 2], position: [x, 0.0], size: [30.0, 10.0], pivot: [0.0; 2] };
        let parent = (!self.elements.is_empty()).then_some(parent);
        self.elements.push(Element { frame: Some(frame), picture: Some(picture()), ..element(parent, name) });
        self.elements.len() - 1
    }

    fn toggle(&mut self, parent: usize, text: &str, x: f32) -> LabeledToggle {
        let toggle = self.add(parent, "Toggle", x);
        let is_switched = Toggle { is_on: true, graphic: None, fades: false };
        self.elements[toggle].button = Some(sf_maps::draw::Button { toggle: Some(is_switched), ..button(toggle) });
        let words = self.add(toggle, "Text", 0.0);
        self.elements[words].label = Some(sf_maps::draw::Label { text: text.into(), ..label() });
        LabeledToggle { toggle, text: words }
    }

    fn row(&mut self, name: &str, cells: &[&str]) -> CategoryRow {
        let row = self.add(0, name, 0.0);
        let panel = self.add(row, "Panel", 0.0);
        let grid = self.add(row, "Grid", 100.0);
        let cells = cells.iter().enumerate().map(|(place, text)| self.toggle(grid, text, 40.0 * place as f32));
        let cells = cells.collect();
        CategoryRow { category: self.toggle(row, name, 5.0), panel, cells }
    }

    fn page(&mut self, rows: Vec<CategoryRow>) -> SelectionPage {
        let selector = self.add(0, "Selector", 0.0);
        SelectionPage { rows, selector, category_active_color: ON, category_deactive_color: OFF }
    }

    fn arrow(&mut self, name: &str) -> usize {
        let arrow = self.add(0, name, 0.0);
        self.elements[arrow].button = Some(button(arrow));
        arrow
    }
}

struct Menu {
    manager: PauseManager,
    pages: SelectionPages,
    weapons: WeaponSelectionHandler,
    maps: MapSelectionHandler,
}

fn weapons(saved: &str) -> WeaponSelectionHandler {
    let player = ["0 Pistol", "1 Sniper", "2 Sword"];
    let player = player.map(|name| WeaponOfThePlayer { name: name.into(), rarity: 1 });
    let mut own = WeaponSelectionHandler::with_player(player.into());
    (own.category_active_color, own.category_deactive_color) = (ON, OFF);
    let row = |name: &str, weapons: &[&str]| WeaponCategoryTag {
        name: name.into(),
        is_on: true,
        weapons: weapons.iter().map(|text| WeaponCell { text: (*text).into(), is_on: *text != "SNIPER" }).collect(),
    };
    own.start(&[row("Guns", &["PISTOL", "SNIPER"]), row("Melee", &["SWORD"])], saved).expect("they can be read");
    own
}

fn maps(saved: &str) -> MapSelectionHandler {
    let levels = Levels { forest: vec![3, 4], desert: (20..20 + MAPS as u32).collect(), ..Levels::default() };
    let menu = MapSelectionMenu {
        preset_maps: vec![],
        category_active_color: ON,
        category_deactive_color: OFF,
        random_order_maps_toggle: true,
    };
    let (tags, none): (_, &[LocalWorkshopWrapper]) = (["blubb".to_owned(), "blubb".to_owned()], &[]);
    MapSelectionHandler::start(saved, &tags, menu, &LevelSelection::new(levels), none).expect("they can be read")
}

fn menu([saved_weapons, saved_maps]: [&str; 2]) -> Menu {
    let mut builder = Builder::default();
    builder.add(0, "Menu", 0.0);
    let rows = vec![builder.row("GUNS", &["PISTOL", "SNIPER"]), builder.row("MELEE", &["SWORD"])];
    let weapon_page = builder.page(rows);
    let rows = vec![builder.row("WOODS", &[""; 8]), builder.row("WOODS", &[""; 8])];
    let map_page = MapPage {
        page: builder.page(rows),
        go_right_arrow: builder.arrow("Right"),
        go_left_arrow: builder.arrow("Left"),
        random_order_maps_toggle: builder.toggle(0, "RANDOM ORDER", 0.0).toggle,
        preview_ui: 0,
        info_text: builder.toggle(0, "", 0.0).text,
    };
    for cell in map_page.page.rows.iter().flat_map(|row| &row.cells) {
        builder.elements[cell.toggle].is_active = false;
    }
    let nothing = Panel { menu: 0, animation: 0 };
    let parts = PauseMenu {
        update_order: vec![],
        screen: Screen { elements: builder.elements, ..Screen::default() },
        options_buttons: vec![],
        arrows: vec![],
        keybinding_handler: Keybindings::default(),
        pause: nothing,
        options: nothing,
        game_settings: nothing,
        keybindings: nothing,
        weapon_selection: nothing,
        map_selection: nothing,
        weapon_page: weapon_page.clone(),
        map_page: map_page.clone(),
        preview_canvas: PreviewCanvas::default(),
        hidden_on_unpause: None,
    };
    let board = Board::with(parts.screen.clone(), &[], HashMap::new());
    let mut own = Menu {
        manager: PauseManager::new(board, &parts, Preferences::new()),
        pages: SelectionPages {
            parts: parts_of(&weapon_page, &map_page),
            weapons: weapon_page,
            maps: map_page,
            picture: MapPicture::new(PreviewCanvas::default()),
            saved_weapons: SavedChoices::Memory(String::new()),
            saved_maps: SavedChoices::Memory(String::new()),
        },
        weapons: weapons(saved_weapons),
        maps: maps(saved_maps),
    };
    let mut handlers = Handlers { weapons: &mut own.weapons, maps: &mut own.maps };
    own.pages.show(&mut own.manager, &mut handlers).expect("the memory takes everything");
    own
}

impl Menu {
    fn do_what_it_asks(&mut self) {
        while let Some(request) = self.manager.next_request() {
            let handlers = &mut Handlers { weapons: &mut self.weapons, maps: &mut self.maps };
            self.pages.answer(&request, &mut self.manager, handlers).expect("the memory takes everything");
        }
    }

    fn open(&mut self) {
        self.manager.requests.push_back(Request::OpenMapSelect);
        self.do_what_it_asks();
    }

    fn press(&mut self, element: usize) {
        let is_toggle = self.manager.board.button(element).is_some_and(|button| button.toggle.is_some());
        let click = self.manager.board.button(element).expect("a button").on_click[0].clone();
        let is_on = is_toggle && !self.manager.board.selectable(element).is_on;
        if is_toggle {
            self.manager.board.set_is_on(element, is_on);
        }
        crate::event_system::Scene::call(&mut self.manager, &sf_maps::draw::Click { flag: is_on, ..click });
        self.do_what_it_asks();
    }

    fn select(&mut self, element: usize) {
        set_selected(&mut self.manager, Some(element));
        self.do_what_it_asks();
    }

    fn text(&self, element: usize) -> &str {
        self.manager.board.label(element).map_or("", |label| &label.text)
    }

    fn listed(&self, row: usize) -> Vec<&str> {
        let cells = self.pages.maps.page.rows[row].cells.iter();
        cells.filter(|cell| self.manager.board.is_seen(cell.toggle)).map(|cell| self.text(cell.text)).collect()
    }

    fn is_on(&self, element: usize) -> bool {
        self.manager.board.selectable(element).is_on
    }

    fn saved(&self) -> [String; 2] {
        [&self.pages.saved_weapons, &self.pages.saved_maps].map(|saved| saved.load().expect("it is in the memory"))
    }

    fn panel(&self, row: &CategoryRow) -> [f32; 4] {
        self.manager.board.picture_color(row.panel)
    }
}

#[test]
fn the_rows_have_the_names_of_the_worlds_and_eight_maps_on_a_page() {
    let mut own = menu(["", ""]);
    own.open();
    let names = own.pages.maps.page.rows.iter().map(|row| own.text(row.category.text).to_owned());
    assert_eq!(names.collect::<Vec<_>>(), ["WOODS", "DESERT"]);
    assert_eq!(own.listed(0), ["Woods1", "Woods2"]);
    assert_eq!(own.listed(1).len(), 8);
    own.press(own.pages.maps.go_right_arrow);
    assert_eq!((own.listed(0).len(), own.listed(1)), (0, vec!["Desert9", "Desert10"]));
    own.press(own.pages.maps.go_left_arrow);
    assert_eq!(own.listed(1).last(), Some(&"Desert8"));
}

#[test]
fn what_is_switched_off_stays_off_after_the_next_start() {
    let mut own = menu(["", ""]);
    own.open();
    let (weapon, map) = (own.pages.weapons.rows[0].clone(), own.pages.maps.page.rows[1].clone());
    assert_eq!([&weapon.cells[0], &weapon.cells[1]].map(|cell| own.is_on(cell.toggle)), [true, false]);
    for element in [weapon.cells[0].toggle, weapon.category.toggle, map.cells[2].toggle, map.category.toggle] {
        own.press(element);
    }
    assert!(!own.weapons.weapons[0].is_locally_active && !own.weapons.categories[0].is_active);
    assert!(!own.maps.categories[1].category_maps[2].is_locally_active && !own.maps.categories[1].is_active);
    assert_eq!([&weapon, &map].map(|row| own.panel(row)), [OFF; 2]);
    let [saved_weapons, saved_maps] = own.saved();
    let mut later = menu([&saved_weapons, &saved_maps]);
    later.open();
    for element in [weapon.cells[0].toggle, weapon.category.toggle, map.cells[2].toggle, map.category.toggle] {
        assert!(!later.is_on(element));
    }
    assert!(later.is_on(map.cells[1].toggle));
    assert_eq!([&weapon, &map].map(|row| later.panel(row)), [OFF; 2]);
    assert_eq!(later.panel(&later.pages.maps.page.rows[0].clone()), ON);
}

#[test]
fn the_random_order_follows_its_switch_and_the_pad() {
    let mut own = menu(["", ""]);
    let switch = own.pages.maps.random_order_maps_toggle;
    assert_eq!((own.is_on(switch), own.maps.random_order_maps), (true, false));
    own.press(switch);
    own.press(switch);
    assert!(own.maps.random_order_maps);
    own.open();
    let action3 = Bumpers { action3: true, ..Bumpers::default() };
    let handlers = &mut Handlers { weapons: &mut own.weapons, maps: &mut own.maps };
    own.pages.listen_for_controller_input(action3, &mut own.manager, handlers).expect("the memory takes everything");
    assert_eq!((own.is_on(switch), own.maps.random_order_maps), (false, false));
}

#[test]
fn the_line_stands_under_what_is_chosen_and_the_words_tell_of_the_map() {
    let mut own = menu(["", ""]);
    own.open();
    let cell = own.pages.maps.page.rows[0].cells[1];
    let line = own.pages.maps.page.selector;
    own.select(cell.toggle);
    let below = |own: &Menu, element: usize| own.manager.board.world_position(element).to_array();
    let [x, y, z] = below(&own, cell.toggle);
    assert_eq!((below(&own, line), own.manager.board.width(line)), ([x, y - 0.4, z], 30.0));
    assert_eq!(own.text(own.pages.maps.info_text), "Woods2\nLANDFALL\n\n2017/09/27");
    assert_eq!((own.pages.take_new_preview(), own.pages.take_new_preview()), (Some(Preview::OfTheGame(4)), None));
    let weapon = own.pages.weapons.rows[0].cells[1];
    own.select(weapon.toggle);
    assert_eq!(below(&own, line)[1], 1000.0);
    let [x, y, z] = below(&own, weapon.toggle);
    assert_eq!(below(&own, own.pages.weapons.selector), [x, y - 0.65, z]);
}

#[test]
fn a_saved_level_shows_the_picture_in_its_folder() {
    let mut own = menu(["", ""]);
    own.open();
    let mut file = Vec::new();
    let encoder = png::Encoder::new(&mut file, 1, 1);
    encoder.write_header().and_then(|mut writer| writer.write_image_data(&[70])).expect("a gray picture");
    own.maps.categories[0].category_maps[0].map_type_enum = MapType::CustomLocal;
    let mut shown = |image_data: Option<&[u8]>| {
        own.maps.cells.get_mut(&[0, 0]).expect("the first map").image_data = image_data.map(<[u8]>::to_vec);
        own.manager.point_at(own.pages.cell_that_says("Woods1", &own.manager.board));
        own.do_what_it_asks();
        own.pages.take_new_preview()
    };
    let picture = Picture { size: [1, 1], pixels: vec![70, 70, 70, 255] };
    assert_eq!(shown(Some(&file)), Some(Preview::Loaded(picture)));
    assert_eq!(shown(Some(b"no picture")), None);
    assert_eq!((shown(Some(b"")), shown(None)), (Some(Preview::Default), Some(Preview::Default)));
}

#[test]
fn a_new_page_lets_go_of_the_cell_that_was_chosen() {
    let mut own = menu(["", ""]);
    own.open();
    own.select(own.pages.maps.page.rows[1].cells[3].toggle);
    own.press(own.pages.maps.go_right_arrow);
    assert_eq!(own.manager.event_system.current_selected(), Some(own.pages.maps.page.rows[1].category.toggle));
    let right_of_the_row = own.manager.board.neighbours_mut(own.pages.maps.page.rows[1].category.toggle);
    let first_of_the_page = own.pages.maps.page.rows[1].cells[0].toggle;
    assert_eq!(right_of_the_row.and_then(|own| own.right), Some(first_of_the_page));
}
