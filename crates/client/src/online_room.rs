use std::error::Error;

use sf_characters::START;
use sf_game::{Game, LobbyType};
use sf_maps::draw::Art;
use sf_physics::unity::Local;
use sf_stage::{Frame, Level, Stage};

use crate::board::Board;
use crate::fight::local;
use crate::server_lobby_text_ui;

struct InTheScene {
    element: usize,
    node: usize,
    has_a_body: bool,
}

struct Canvas {
    board: Board,
    name: &'static str,
    is_moved_by_the_scene: bool,
    in_the_scene: Vec<InTheScene>,
}

impl Canvas {
    fn new(art: &mut Art, name: &'static str) -> Result<Self, Box<dyn Error>> {
        let screen = art.screen(name)?;
        let mut board = Board::new(art, screen);
        board.show(0, false);
        Ok(Self { board, name, is_moved_by_the_scene: false, in_the_scene: vec![] })
    }

    fn find(&self, text: &str) -> Result<usize, Box<dyn Error>> {
        self.board.find(text).ok_or_else(|| format!("{} has no {text}", self.name).into())
    }

    fn meet(&mut self, scene: &Level, canvas: usize) {
        let below = scene.nodes_under(canvas).into_iter().filter(|node| *node != canvas);
        let found = below.filter_map(|node| {
            let element = self.board.find(&scene.tree.nodes[node].name).filter(|element| *element != 0)?;
            let has_a_body = scene.added.bodies[node].is_some();
            Some(InTheScene { element, node, has_a_body })
        });
        self.in_the_scene = found.collect();
    }

    fn follow(&mut self, scene: &Level, stage: &Stage) {
        for own in &self.in_the_scene {
            let (node, body) = (&scene.tree.nodes[own.node], scene.added.bodies[own.node]);
            self.board.show(own.element, node.active && !(own.has_a_body && body.is_none()));
            if let Some(body) = body {
                let scale = local(node).scale;
                self.board.place(own.element, Local { scale, ..stage.scene.local_of_the_object(body) });
            } else if self.is_moved_by_the_scene {
                self.board.place(own.element, local(node));
            }
        }
    }

    fn step(&mut self, frame: Frame, scene: Option<&Level>, stage: &Stage) -> bool {
        let was_shown = self.board.is_on(0);
        let found = scene.and_then(|scene| {
            let node = scene.tree.nodes.iter().position(|node| node.name == self.name)?;
            scene.is_active(node).then_some((scene, node))
        });
        self.board.show(0, found.is_some());
        if let Some((scene, node)) = found {
            if !was_shown {
                self.meet(scene, node);
            }
            self.follow(scene, stage);
            self.board.step(frame);
        }
        found.is_some() && !was_shown
    }
}

pub struct OnlineRoom {
    counters: [(Canvas, usize); 2],
    intro: Canvas,
    signs_on_the_boxes: Canvas,
    server: Canvas,
    wait: usize,
}

impl OnlineRoom {
    pub fn new(art: &mut Art) -> Result<Self, Box<dyn Error>> {
        let signs_on_the_boxes = Canvas::new(art, "Map")?;
        let intro = Canvas { is_moved_by_the_scene: true, ..Canvas::new(art, "Intro")? };
        let mut counter = |canvas: &'static str, text: &str| -> Result<(Canvas, usize), Box<dyn Error>> {
            let canvas = Canvas::new(art, canvas)?;
            let text = canvas.find(text)?;
            Ok((canvas, text))
        };
        let counters = [counter("LocalCanvas", "Nr")?, counter("OnlineCanvas", "LocalNR")?];
        let (server, wait) = counter("ServerCanvas", "Wait")?;
        Ok(Self { counters, intro, signs_on_the_boxes, server, wait })
    }

    fn canvases(&self) -> impl Iterator<Item = &Canvas> {
        self.counters.iter().map(|(canvas, _)| canvas).chain([&self.signs_on_the_boxes, &self.server, &self.intro])
    }

    fn canvases_mut(&mut self) -> impl Iterator<Item = &mut Canvas> {
        let others = [&mut self.signs_on_the_boxes, &mut self.server, &mut self.intro];
        self.counters.iter_mut().map(|(canvas, _)| canvas).chain(others)
    }

    pub fn boards(&self) -> impl Iterator<Item = &Board> {
        self.canvases().map(|canvas| &canvas.board)
    }

    pub fn update(&mut self, frame: Frame, game: &Game) {
        let scene = game.brawl.levels.get(&START);
        let room = &game.online_room;
        for (canvas, text) in &mut self.counters {
            canvas.board.write_text(*text, &format!("{}/{}", room.players_close_enough, room.players_alive));
            canvas.step(frame, scene, &game.stage);
        }
        self.signs_on_the_boxes.step(frame, scene, &game.stage);
        self.intro.step(frame, scene, &game.stage);
        if self.server.step(frame, scene, &game.stage) {
            const NOBODY_TO_INVITE_THROUGH_STEAM: LobbyType = LobbyType::Public;
            server_lobby_text_ui::on_enable(&mut self.server.board, self.wait, NOBODY_TO_INVITE_THROUGH_STEAM);
        }
    }

    pub fn end_of_frame(&mut self) {
        self.canvases_mut().for_each(|canvas| canvas.board.end_of_frame());
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use sf_maps::draw::Screen;
    use sf_maps::{Body, ConstantForce, Node, Part, PhysicsSettings, Tree};
    use sf_stage::{Level, Luck, Stage};

    use super::{Board, Canvas};
    use crate::invented_screen::element;

    fn node(name: &str, parent: Option<u32>, parts: Vec<Part>) -> Node {
        Node {
            name: name.into(),
            parent,
            active: true,
            layer: 0,
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            parts,
            file_orders: vec![],
        }
    }

    #[test]
    fn the_text_of_the_room_flies_away_with_its_body() {
        let of_the_text = Body {
            file_order: 0,
            mass: 500.0,
            drag: 2.0,
            angular_drag: 2.0,
            gravity: false,
            kinematic: false,
            is_smoothed: false,
            collides_continuously: false,
            constraints: 0,
        };
        let step_seconds = 0.02;
        let mut stage = Stage::new(&PhysicsSettings { gravity: -20.0, step_seconds, layer_masks: vec![u32::MAX; 32] });
        let nodes = vec![node("Canvas", None, vec![]), node("Text", Some(0), vec![Part::Body(of_the_text)])];
        let level = Level::load(&mut stage, &Tree { name: "Room".into(), nodes }, Luck::default());
        let elements = vec![element(None, "Canvas"), element(Some(0), "Text")];
        let board = Board::with(Screen { elements, ..Screen::default() }, &[], HashMap::new());
        let mut canvas = Canvas { board, name: "Canvas", is_moved_by_the_scene: false, in_the_scene: vec![] };
        canvas.meet(&level, 0);
        canvas.follow(&level, &stage);
        assert_eq!(canvas.board.world_position(1).to_array(), [0.0; 3]);
        let nothing = [0.0; 3];
        let force = [0.0, 0.0, 1_000_000.0];
        let blown = ConstantForce { force, relative_force: nothing, torque: nothing, relative_torque: nothing };
        stage.add_constant_force(level.added.bodies[1].expect("a body"), blown);
        (0..2).for_each(|_| stage.step());
        canvas.follow(&level, &stage);
        let [x, y, z] = canvas.board.world_position(1).to_array();
        assert_eq!([x, y], [0.0; 2]);
        assert!((2.0..2.4).contains(&z), "{z}");
    }
}
