use std::collections::HashMap;
use std::error::Error;

use glam::Vec2;
use sf_game::{
    Bumpers, Game, MapSelectionHandler, MapSelectionMenu, MapType, Navigation as Links, PreviewTexture, Steam, Toggle,
    WeaponSelectionHandler,
};
use sf_maps::draw::{CategoryRow, EventTriggerType, MapPage, Neighbours, PauseMenu, SelectionPage};

use crate::board::Board;
use crate::event_system::set_selected;
use crate::map_picture::{MapPicture, Preview};
use crate::pause_manager::{PauseManager, Request};
use crate::picture;
use crate::saved_choices::SavedChoices;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    WeaponCategory(usize),
    Weapon(usize),
    MapCategory(usize),
    MapCell([usize; 2]),
    RandomOrderMaps,
    GoRightArrow,
    GoLeftArrow,
}

pub struct Handlers<'a> {
    pub weapons: &'a mut WeaponSelectionHandler,
    pub maps: &'a mut MapSelectionHandler,
}

impl<'a> From<&'a mut Game> for Handlers<'a> {
    fn from(game: &'a mut Game) -> Self {
        Self { weapons: &mut game.weapon_selection_handler, maps: &mut game.map_selection_handler }
    }
}

pub struct SelectionPages {
    weapons: SelectionPage,
    maps: MapPage,
    parts: HashMap<usize, Part>,
    picture: MapPicture,
    saved_weapons: SavedChoices,
    saved_maps: SavedChoices,
}

fn parts_of(weapons: &SelectionPage, maps: &MapPage) -> HashMap<usize, Part> {
    let categories = |rows: &[CategoryRow], part: fn(usize) -> Part| -> Vec<(usize, Part)> {
        rows.iter().enumerate().map(|(row, own)| (own.category.toggle, part(row))).collect()
    };
    let cells = weapons.rows.iter().flat_map(|row| &row.cells).enumerate();
    let of_a_row = |(row, own): (usize, &CategoryRow)| {
        let cells = own.cells.iter().enumerate();
        cells.map(|(cell, own)| (own.toggle, Part::MapCell([row, cell]))).collect::<Vec<_>>()
    };
    let buttons = [
        (maps.random_order_maps_toggle, Part::RandomOrderMaps),
        (maps.go_right_arrow, Part::GoRightArrow),
        (maps.go_left_arrow, Part::GoLeftArrow),
    ];
    let parts = categories(&weapons.rows, Part::WeaponCategory).into_iter();
    let parts = parts.chain(cells.map(|(weapon, cell)| (cell.toggle, Part::Weapon(weapon))));
    let parts = parts.chain(categories(&maps.page.rows, Part::MapCategory));
    parts.chain(maps.page.rows.iter().enumerate().flat_map(of_a_row)).chain(buttons).collect()
}

fn put_the_selector(board: &mut Board, selector: usize, at: [f32; 3], width: Option<f32>) {
    board.move_to(selector, at);
    if let Some(width) = width {
        board.set_rect_width(selector, width);
    }
}

fn cell_of(handler: &MapSelectionHandler, category: usize, map: usize) -> usize {
    map - handler.maps_on_the_page(category).start
}

impl SelectionPages {
    pub fn start(
        menu: &PauseMenu,
        [saved_weapons, saved_maps]: [SavedChoices; 2],
        manager: &mut PauseManager,
        game: &mut Game,
    ) -> Result<Self, Box<dyn Error>> {
        let mut own = Self {
            weapons: menu.weapon_page.clone(),
            maps: menu.map_page.clone(),
            parts: parts_of(&menu.weapon_page, &menu.map_page),
            picture: MapPicture::new(menu.preview_canvas.clone()),
            saved_weapons,
            saved_maps,
        };
        let SelectionPage { category_active_color, category_deactive_color, .. } = own.maps.page;
        let map_menu = MapSelectionMenu {
            preset_maps: vec![],
            category_active_color,
            category_deactive_color,
            random_order_maps_toggle: manager.board.selectable(own.maps.random_order_maps_toggle).is_on,
        };
        let (saved, categories) = (own.saved_maps.load()?, &game.files.pack.map_categories);
        let own_levels = &game.level_selection.workshop_loader.all_local_levels;
        game.map_selection_handler =
            MapSelectionHandler::start(&saved, categories, map_menu, &game.level_selection, own_levels)?;
        let colors = [own.weapons.category_active_color, own.weapons.category_deactive_color];
        game.weapon_selection_handler =
            WeaponSelectionHandler::of_the_game(&game.files.pack, &own.saved_weapons.load()?, colors)?;
        own.show(manager, &mut game.into())?;
        Ok(own)
    }

    fn show(&mut self, manager: &mut PauseManager, handlers: &mut Handlers) -> Result<(), Box<dyn Error>> {
        self.add_the_listeners(&mut manager.board);
        self.show_the_weapons(&mut manager.board, handlers.weapons);
        self.show_the_maps(manager, handlers.maps);
        self.save(handlers)
    }

    fn add_the_listeners(&self, board: &mut Board) {
        for (element, part) in &self.parts {
            if matches!(part, Part::GoRightArrow | Part::GoLeftArrow) {
                board.add_listener(*element, "OnClick");
                continue;
            }
            board.add_listener(*element, "OnValueChanged");
            let mut triggers = vec![(EventTriggerType::Select, "OnSelect"), (EventTriggerType::Deselect, "OnDeselect")];
            if matches!(part, Part::MapCell(_)) {
                triggers.push((EventTriggerType::PointerEnter, "OnPointerEnter"));
            }
            board.set_triggers(*element, &triggers);
        }
    }

    pub fn update(
        &mut self,
        active_device: Bumpers,
        manager: &mut PauseManager,
        mut handlers: Handlers,
    ) -> Result<(), Box<dyn Error>> {
        self.listen_for_controller_input(active_device, manager, &mut handlers)?;
        while let Some(request) = manager.next_request_to_a_page() {
            self.answer(&request, manager, &mut handlers)?;
        }
        Ok(())
    }

    pub fn corners_of_the_picture(&mut self, menu: &Board, size: [u32; 2]) -> Option<[Vec2; 4]> {
        self.picture.corners(menu.world_position(self.maps.preview_ui), size)
    }

    pub fn cell_that_says(&self, map: &str, menu: &Board) -> Option<usize> {
        let mut cells = self.maps.page.rows.iter().flat_map(|row| &row.cells);
        cells.find(|cell| menu.label(cell.text).is_some_and(|label| *label.text == *map)).map(|cell| cell.toggle)
    }

    pub fn take_new_preview(&mut self) -> Option<Preview> {
        self.picture.take_new()
    }

    fn answer(
        &mut self,
        request: &Request,
        manager: &mut PauseManager,
        handlers: &mut Handlers,
    ) -> Result<(), Box<dyn Error>> {
        match *request {
            Request::OpenMapSelect => {
                handlers.maps.open();
                self.show_the_maps(manager, handlers.maps);
            }
            Request::CloseMapSelect => handlers.maps.deactivate(),
            Request::Select(element) => self.on_select(element, manager, handlers),
            Request::Deselect(element) => self.on_deselect(element, manager, handlers),
            Request::PointAt(element) => self.on_preview(element, manager, handlers.maps),
            Request::Click(element) => self.on_click(element, None, manager, handlers),
            Request::Toggle { element, on } => self.on_click(element, Some(on), manager, handlers),
            _ => {}
        }
        self.save(handlers)
    }

    fn listen_for_controller_input(
        &mut self,
        active_device: Bumpers,
        manager: &mut PauseManager,
        handlers: &mut Handlers,
    ) -> Result<(), Box<dyn Error>> {
        if active_device == Bumpers::default() {
            return Ok(());
        }
        handlers.maps.listen_for_controller_input(active_device);
        self.show_the_maps(manager, handlers.maps);
        self.save(handlers)
    }

    fn save(&mut self, handlers: &mut Handlers) -> Result<(), Box<dyn Error>> {
        let weapons = handlers.weapons.saves.take();
        weapons.map_or(Ok(()), |choices| self.saved_weapons.save(choices))?;
        let maps = handlers.maps.saves.take();
        maps.map_or(Ok(()), |choices| self.saved_maps.save(choices))
    }

    fn on_click(&self, element: usize, on: Option<bool>, manager: &mut PauseManager, handlers: &mut Handlers) {
        let Handlers { weapons, maps } = handlers;
        match (self.parts.get(&element), on) {
            (Some(Part::Weapon(weapon)), Some(on)) => {
                let name = weapons.weapons[*weapon].weapon_name.clone();
                weapons.on_single_weapon_toggle(&name, on);
            }
            (Some(Part::WeaponCategory(category)), Some(on)) => {
                let name = weapons.categories[*category].category.clone();
                weapons.on_weapon_category_toggle(*category, &name, on);
            }
            (Some(Part::MapCell([category, cell])), Some(_)) => {
                maps.on_single_map_toggle(*category, maps.maps_on_the_page(*category).start + cell);
            }
            (Some(Part::MapCategory(category)), Some(_)) => {
                maps.on_map_category_toggle(*category);
            }
            (Some(Part::RandomOrderMaps), Some(on)) => maps.on_random_order_maps_toggle_clicked(on),
            (Some(Part::GoRightArrow), None) => maps.on_right_arrow_clicked(),
            (Some(Part::GoLeftArrow), None) => maps.on_left_arrow_clicked(),
            _ => return,
        }
        self.show_the_weapons(&mut manager.board, weapons);
        self.show_the_maps(manager, maps);
    }

    fn on_select(&mut self, element: usize, manager: &mut PauseManager, handlers: &mut Handlers) {
        let Handlers { weapons, maps } = handlers;
        let toggle = match self.parts.get(&element) {
            Some(Part::WeaponCategory(_) | Part::Weapon(_)) => {
                let (at, width) = (manager.board.world_position(element).to_array(), manager.board.width(element));
                weapons.on_select(at, width);
                let Self { weapons: SelectionPage { selector, .. }, .. } = *self;
                return put_the_selector(&mut manager.board, selector, weapons.selector, Some(width));
            }
            Some(Part::MapCategory(category)) => Toggle::Category(*category),
            Some(Part::MapCell([category, cell])) => {
                Toggle::Map(*category, maps.maps_on_the_page(*category).start + cell)
            }
            Some(Part::RandomOrderMaps) => Toggle::RandomOrder,
            _ => return,
        };
        self.select_ui(toggle, manager, maps);
        self.on_preview(element, manager, maps);
    }

    fn on_deselect(&self, element: usize, manager: &mut PauseManager, handlers: &mut Handlers) {
        let at = manager.board.world_position(element).to_array();
        match self.parts.get(&element) {
            Some(Part::WeaponCategory(_) | Part::Weapon(_)) => {
                let handler = &mut *handlers.weapons;
                handler.on_deselect(at);
                put_the_selector(&mut manager.board, self.weapons.selector, handler.selector, None);
            }
            Some(_) => {
                let handler = &mut *handlers.maps;
                handler.on_deselect(at);
                put_the_selector(&mut manager.board, self.maps.page.selector, handler.selector, None);
            }
            None => {}
        }
    }

    fn on_preview(&mut self, element: usize, manager: &mut PauseManager, handler: &mut MapSelectionHandler) {
        if let Some(Part::MapCell([category, cell])) = self.parts.get(&element) {
            let place = [*category, handler.maps_on_the_page(*category).start + cell];
            let mut loaded = None;
            handler.on_preview(place, |data| {
                loaded = picture::load_image(data).ok();
                loaded.is_some()
            });
            let map = &handler.categories[place[0]].category_maps[place[1]];
            let preview = match map.map_type_enum {
                MapType::Landfall => map.map_index.parse().ok().map(Preview::OfTheGame),
                _ if handler.preview_ui.image == Some(PreviewTexture::Default) => Some(Preview::Default),
                _ => loaded.map(Preview::Loaded),
            };
            if let Some(preview) = preview {
                self.picture.show(preview);
            }
            manager.board.write_text(self.maps.info_text, &handler.preview_ui.info_text);
        }
    }

    fn element_of(&self, toggle: Toggle, handler: &MapSelectionHandler) -> usize {
        match toggle {
            Toggle::Category(category) => self.maps.page.rows[category].category.toggle,
            Toggle::Map(category, map) => self.maps.page.rows[category].cells[cell_of(handler, category, map)].toggle,
            Toggle::RandomOrder => self.maps.random_order_maps_toggle,
        }
    }

    fn select_ui(&self, toggle: Toggle, manager: &mut PauseManager, handler: &mut MapSelectionHandler) {
        let element = self.element_of(toggle, handler);
        let (at, width) = (manager.board.world_position(element).to_array(), manager.board.width(element));
        handler.select_ui(toggle, at, width, manager.used_keyboard);
        put_the_selector(&mut manager.board, self.maps.page.selector, handler.selector, Some(width));
        if manager.event_system.current_selected() != Some(element) {
            set_selected(manager, None);
            set_selected(manager, Some(element));
        }
    }

    fn show_the_weapons(&self, board: &mut Board, handler: &WeaponSelectionHandler) {
        for (row, category) in self.weapons.rows.iter().zip(&handler.categories) {
            board.set_is_on(row.category.toggle, category.is_active);
            if let Some(color) = category.panel_color {
                board.color_the_picture(row.panel, color);
            }
        }
        for (cell, weapon) in self.weapons.rows.iter().flat_map(|row| &row.cells).zip(&handler.weapons) {
            board.set_is_on(cell.toggle, weapon.is_locally_active);
        }
    }

    fn show_the_maps(&self, manager: &mut PauseManager, handler: &mut MapSelectionHandler) {
        if handler.cells.is_empty() {
            self.clear_page(manager);
            handler.init_the_cells(&Steam::default());
        }
        let board = &mut manager.board;
        board.set_is_on(self.maps.random_order_maps_toggle, handler.menu.random_order_maps_toggle);
        for (index, (row, category)) in self.maps.page.rows.iter().zip(&handler.categories).enumerate() {
            board.write_text(row.category.text, &category.text);
            board.set_is_on(row.category.toggle, category.category_toggle.is_on);
            if let Some(color) = category.panel_color {
                board.color_the_picture(row.panel, color);
            }
            if let Some(neighbours) = board.neighbours_mut(row.category.toggle) {
                let right = category.category_toggle.navigation.select_on_right;
                neighbours.right = right.map(|toggle| self.element_of(toggle, handler));
            }
            for (cell, map) in row.cells.iter().zip(&category.category_maps[handler.maps_on_the_page(index)]) {
                let Some(map_toggle) = &map.map_toggle else { continue };
                board.write_text(cell.text, &map.map_name);
                board.set_is_on(cell.toggle, map_toggle.is_on);
                if let Some(neighbours) = board.neighbours_mut(cell.toggle) {
                    *neighbours = self.neighbours(&map_toggle.navigation, handler);
                }
                board.show(cell.toggle, true);
            }
        }
        if let Some(toggle) = handler.to_select.take() {
            self.select_ui(toggle, manager, handler);
        }
    }

    fn clear_page(&self, manager: &mut PauseManager) {
        for cell in self.maps.page.rows.iter().flat_map(|row| &row.cells) {
            manager.board.show(cell.toggle, false);
            manager.event_system.forget(cell.toggle);
        }
    }

    fn neighbours(&self, links: &Links, handler: &MapSelectionHandler) -> Neighbours {
        let element = |toggle: Option<Toggle>| toggle.map(|toggle| self.element_of(toggle, handler));
        Neighbours {
            up: element(links.select_on_up),
            down: element(links.select_on_down),
            left: element(links.select_on_left),
            right: element(links.select_on_right),
        }
    }
}

#[cfg(test)]
mod tests;
