use std::error::Error;

use sf_characters::START;
use sf_game::{Game, LobbyType};
use sf_maps::draw::Art;
use sf_physics::math::Vec3;
use sf_stage::{Frame, Level};

use crate::board::Board;
use crate::fight::drawn;
use crate::server_lobby_text_ui;

struct InTheScene {
    element: usize,
    node: usize,
    start: Vec3,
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
            Some(InTheScene { element, node, start: scene.place_of(node).position, has_a_body })
        });
        self.in_the_scene = found.collect();
    }

    fn follow(&mut self, scene: &Level) {
        for own in &self.in_the_scene {
            let is_gone = own.has_a_body && scene.added.bodies[own.node].is_none();
            self.board.show(own.element, scene.tree.nodes[own.node].active && !is_gone);
            let place = scene.place_of(own.node).position;
            if (own.has_a_body || self.is_moved_by_the_scene) && place != own.start {
                self.board.hold_at(own.element, drawn(place));
            }
        }
    }

    fn step(&mut self, frame: Frame, scene: Option<&Level>) -> bool {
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
            self.follow(scene);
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
            canvas.step(frame, scene);
        }
        self.signs_on_the_boxes.step(frame, scene);
        self.intro.step(frame, scene);
        if self.server.step(frame, scene) {
            const NOBODY_TO_INVITE_THROUGH_STEAM: LobbyType = LobbyType::Public;
            server_lobby_text_ui::on_enable(&mut self.server.board, self.wait, NOBODY_TO_INVITE_THROUGH_STEAM);
        }
    }

    pub fn end_of_frame(&mut self) {
        self.canvases_mut().for_each(|canvas| canvas.board.end_of_frame());
    }
}
