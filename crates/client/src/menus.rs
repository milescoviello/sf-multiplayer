use std::error::Error;

use sf_maps::draw::{Art, Screen};

use crate::board::{Board, Sheet};
use crate::painter::Loose;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuPage {
    Title,
    Options,
}

pub struct Menus {
    pub board: Board,
    title: usize,
    options: usize,
    page: MenuPage,
}

impl Menus {
    pub fn new(art: &mut Art) -> Result<Self, Box<dyn Error>> {
        let screen = art.screen("Menu")?;
        let title =
            screen.elements.iter().position(|element| element.name == "Mask").ok_or("the menu has no title mask")?;
        let options = screen
            .elements
            .iter()
            .position(|element| element.name == "OptionsMask")
            .ok_or("the menu has no options mask")?;
        let hidden = hidden_boards(&screen);
        let mut board = Board::new(art, screen);
        for index in hidden {
            board.show(index, false);
        }
        Ok(Self { board, title, options, page: MenuPage::Title })
    }

    pub fn sheets(&self) -> Vec<Sheet> {
        self.board.sheets()
    }

    pub fn page(&self) -> MenuPage {
        self.page
    }

    pub fn show_title(&mut self) {
        self.page = MenuPage::Title;
        self.board.show(self.title, true);
        self.board.show(self.options, false);
    }

    pub fn show_options(&mut self) {
        self.page = MenuPage::Options;
        self.board.show(self.title, false);
        self.board.show(self.options, true);
    }

    pub fn toggle_options(&mut self) {
        match self.page {
            MenuPage::Title => self.show_options(),
            MenuPage::Options => self.show_title(),
        }
    }
}

pub fn with_menu<'a>(menus: Option<&Menus>, visible: bool, mut loose: Loose<'a>) -> Loose<'a> {
    loose.hide_world = visible && menus.is_some();
    if visible && let Some(menus) = menus {
        loose.sheets.extend(menus.sheets());
    }
    loose
}

fn hidden_boards(screen: &Screen) -> Vec<usize> {
    screen
        .elements
        .iter()
        .enumerate()
        .filter(|(_, element)| element.parent == Some(0) && element.name != "Mask" && element.name != "Buttons")
        .map(|(index, _)| index)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use sf_maps::draw::{Filling, Frame, Picture, Screen};

    use super::{Board, MenuPage, Menus, hidden_boards, with_menu};
    use crate::painter::Loose;

    fn element(name: &str, parent: Option<usize>) -> sf_maps::draw::Element {
        sf_maps::draw::Element {
            name: name.into(),
            parent,
            is_active: true,
            frame: Some(Frame { anchors: [[0.0; 2], [1.0; 2]], position: [0.0; 2], size: [1.0; 2], pivot: [0.5; 2] }),
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            label: None,
            picture: Some(Picture { sprite: None, color: [1.0; 4], filling: Filling::Whole, keeps_its_shape: false }),
            motion: None,
            switch: None,
        }
    }

    fn menus(screen: Screen) -> Menus {
        let title = screen.elements.iter().position(|element| element.name == "Mask").expect("title mask");
        let options = screen.elements.iter().position(|element| element.name == "OptionsMask").expect("options mask");
        let hidden = hidden_boards(&screen);
        let mut board = Board::with(screen, &[], HashMap::new());
        for index in hidden {
            board.show(index, false);
        }
        Menus { board, title, options, page: MenuPage::Title }
    }

    #[test]
    fn only_the_title_mask_and_buttons_remain_visible() {
        let mut screen = Screen {
            elements: vec![
                element("Menu", None),
                element("Mask", Some(0)),
                element("Buttons", Some(0)),
                element("OptionsMask", Some(0)),
            ],
        };
        screen.elements[0].picture = None;
        let hidden = hidden_boards(&screen);
        let mut board = Board::with(screen, &[], HashMap::new());
        assert_eq!(board.sheets().len(), 3);
        for index in hidden {
            board.show(index, false);
        }
        assert_eq!(board.sheets().len(), 2);
    }

    #[test]
    fn menu_sheets_follow_visibility() {
        let mut screen =
            Screen { elements: vec![element("Menu", None), element("Mask", Some(0)), element("OptionsMask", Some(0))] };
        screen.elements[0].picture = None;
        let menus = menus(screen);
        let shown = with_menu(Some(&menus), true, Loose::default());
        assert_eq!(shown.sheets.len(), 1);
        assert!(shown.hide_world);
        let hidden = with_menu(Some(&menus), false, Loose::default());
        assert_eq!(hidden.sheets.len(), 0);
        assert!(!hidden.hide_world);
    }

    #[test]
    fn options_replace_the_title_mask() {
        let mut screen = Screen {
            elements: vec![
                element("Menu", None),
                element("Mask", Some(0)),
                element("OptionsMask", Some(0)),
                element("OptionsText", Some(2)),
                element("GameSettingsMask", Some(0)),
            ],
        };
        screen.elements[0].picture = None;
        let mut menus = menus(screen);
        assert_eq!(menus.board.sheets().len(), 1);
        menus.show_options();
        assert_eq!(menus.page(), MenuPage::Options);
        assert_eq!(menus.board.sheets().len(), 2);
        menus.show_title();
        assert_eq!(menus.page(), MenuPage::Title);
        assert_eq!(menus.board.sheets().len(), 1);
    }
}
