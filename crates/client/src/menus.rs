use std::error::Error;

use sf_maps::draw::{Art, Screen};

use crate::board::{Board, Sheet};
use crate::painter::Loose;

pub struct Menus {
    pub board: Board,
}

impl Menus {
    pub fn new(art: &mut Art) -> Result<Self, Box<dyn Error>> {
        let screen = art.screen("Menu")?;
        let hidden = hidden_boards(&screen);
        let mut board = Board::new(art, screen);
        for index in hidden {
            board.show(index, false);
        }
        Ok(Self { board })
    }

    pub fn sheets(&self) -> Vec<Sheet> {
        self.board.sheets()
    }
}

pub fn with_menu<'a>(menus: Option<&Menus>, visible: bool, mut loose: Loose<'a>) -> Loose<'a> {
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

    use super::{Board, Menus, hidden_boards, with_menu};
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
        let mut screen = Screen { elements: vec![element("Menu", None), element("Mask", Some(0))] };
        screen.elements[0].picture = None;
        let menus = Menus { board: Board::with(screen, &[], HashMap::new()) };
        let shown = with_menu(Some(&menus), true, Loose::default());
        assert_eq!(shown.sheets.len(), 1);
        let hidden = with_menu(Some(&menus), false, Loose::default());
        assert_eq!(hidden.sheets.len(), 0);
    }
}
