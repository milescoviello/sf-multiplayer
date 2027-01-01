use std::collections::BTreeMap;
use std::error::Error;
use std::sync::Arc;

use glam::Vec3;
use sf_maps::Part;
use sf_maps::draw::Art;
use sf_stage::Level;

use crate::announcer::digits_of;
use crate::board::{Board, Sheet};
use crate::fight::{drawn, placed};

const MAPS_WITH_A_COUNT_DOWN: [u32; 4] = [92, 95, 98, 101];

struct Template {
    board: Board,
    digits: [usize; 4],
}

pub struct CountDowns {
    templates: BTreeMap<u32, Template>,
    shown: Vec<Board>,
}

impl CountDowns {
    pub fn new(art: &mut Art) -> Result<Self, Box<dyn Error>> {
        let mut templates = BTreeMap::new();
        for scene in MAPS_WITH_A_COUNT_DOWN {
            let screen = art.screen_of_a_count_down(scene)?;
            let board = Board::new(art, screen);
            let digits = digits_of(&board)?;
            templates.insert(scene, Template { board, digits });
        }
        Ok(Self { templates, shown: vec![] })
    }

    pub fn boards(&self) -> impl Iterator<Item = &Board> {
        self.templates.values().map(|template| &template.board)
    }

    pub fn step<'a>(&mut self, maps: impl Iterator<Item = (u32, &'a Level)>) {
        let shown = maps.filter_map(|(scene, level)| self.templates.get(&scene)?.shown_in(level));
        self.shown = shown.collect();
    }

    pub fn sheets(&self) -> impl Iterator<Item = Arc<[Sheet]>> {
        self.shown.iter().map(|board| board.sheets(None))
    }
}

impl Template {
    fn shown_in(&self, level: &Level) -> Option<Board> {
        let nodes = &level.tree.nodes;
        let counts = |node: usize| {
            nodes[node].parts.iter().find_map(|part| match part {
                Part::CountsDown { shows, .. } => Some((nodes[node].parent?, *shows)),
                _ => None,
            })
        };
        let (canvas, shows) = (0..nodes.len()).find_map(counts)?;
        if !shows.iter().any(|node| level.is_active(*node as usize)) {
            return None;
        }
        let mut board = self.board.clone();
        for (digit, node) in self.digits.into_iter().zip(shows) {
            let node = &nodes[node as usize];
            board.show(digit, node.active);
            board.scale(digit, Vec3::from_array(node.scale));
        }
        let place = level.place_of(canvas as usize);
        if !self.board.stays_at_the_origin(0) {
            board.hold_at(0, drawn(place.position));
        }
        board.turn_to(0, placed(place).to_scale_rotation_translation().1);
        Some(board)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use glam::Vec3;
    use sf_maps::draw::{Element, Screen};
    use sf_maps::{Node, Part, PhysicsSettings, Tree};
    use sf_stage::{Level, Luck, Stage};

    use super::{Template, digits_of};
    use crate::board::Board;
    use crate::invented_screen::{element, picture};

    const NAMES: [&str; 6] = ["GameCanvas", "CountDown", "3", "2", "1", "Fight"];

    fn template(stays_at_origin: bool) -> Template {
        let of = |(index, name): (usize, &&str)| match index {
            0 => Element { stays_at_origin, ..element(None, name) },
            1 => element(Some(0), name),
            _ => Element { is_active: false, picture: Some(picture()), ..element(Some(1), name) },
        };
        let screen = Screen { elements: NAMES.iter().enumerate().map(of).collect() };
        let board = Board::with(screen, &[], HashMap::new());
        let digits = digits_of(&board).expect("four digits");
        Template { board, digits }
    }

    fn map() -> Tree {
        let node = |name: &str, parent: Option<u32>, parts: Vec<Part>| Node {
            name: name.into(),
            parent,
            active: parent != Some(2),
            layer: 0,
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: if parent == Some(2) { [0.5, 0.5, 0.5] } else { [1.0; 3] },
            parts,
            file_orders: vec![],
        };
        let mut nodes = vec![node("Map", None, vec![])];
        for (index, name) in NAMES.iter().enumerate() {
            let counts = Part::CountsDown { shows: [3, 4, 5, 6], seconds_each: 0.5 };
            let parts = if index == 1 { vec![counts] } else { vec![] };
            nodes.push(node(name, Some((index as u32).min(2)), parts));
        }
        nodes[1].position = [0.0, 3.0, 2.0];
        Tree { name: "Map".into(), nodes }
    }

    #[test]
    fn the_digit_that_the_map_has_on_is_shown_as_large_as_it_is_there() {
        let mut stage = Stage::new(&PhysicsSettings::default());
        let mut level = Level::new(&mut stage, &map(), Luck::of(|_, [least, _]| least));
        let own = template(false);
        assert!(own.shown_in(&level).is_none());
        level.switch(&mut stage, 4, true);
        let board = own.shown_in(&level).expect("a digit is on");
        assert_eq!(own.digits.map(|digit| board.is_on(digit)), [false, true, false, false]);
        assert_eq!(board.scale_of(own.digits[1]), Vec3::splat(0.5));
        assert_eq!(board.held_at(0), Some(Vec3::new(0.0, 3.0, 2.0)));
        assert_eq!(template(true).shown_in(&level).expect("a digit is on").held_at(0), None);
    }
}
