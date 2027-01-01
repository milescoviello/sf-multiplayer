use std::error::Error;

use fastrand::Rng;
use glam::{Affine3A, Vec3};
use sf_game::{OnScreen, Passed};
use sf_maps::draw::{Art, Scene};
use sf_stage::Frame;

use crate::board::Board;
use crate::loading_screen_manager::{LoadingRequest, LoadingScreenManager};
use crate::particles::Emitter;
use crate::particles::Obstacles;
use crate::sight::{Seen, Sight};

const RIG: &str = "RigidCam";

pub struct LoadingScreen {
    pub board: Board,
    manager: LoadingScreenManager,
    sight: Sight,
    seen: Seen,
    part: Option<usize>,
    cross_part: Option<usize>,
    bars: usize,
}

impl LoadingScreen {
    pub fn new(art: &mut Art, rig: &Scene, first_spark: usize) -> Result<Self, Box<dyn Error>> {
        let screen = art.screen(RIG)?;
        let board = Board::new(art, screen);
        let find = |name: &str| board.find(name).ok_or_else(|| format!("the loading screen has no {name}"));
        let bars = find("Bars")?;
        let manager = LoadingScreenManager::new(&board, find("Image")?, find("ErrorText")?);
        let node = |name: &str| rig.nodes.iter().position(|node| node.name == name);
        let (part, cross_part) = (node("Ring"), node("X"));
        let sight = Sight::new(rig, first_spark);
        let mut seen = sight.begin(&sight.placed.world, art.gravity()?, &mut Rng::new());
        for node in [part, cross_part].into_iter().flatten() {
            seen.emitter(&sight, node).into_iter().for_each(Emitter::stop);
        }
        Ok(Self { board, manager, sight, seen, part, cross_part, bars })
    }

    pub fn show(&mut self, what: &OnScreen) {
        match what {
            OnScreen::Loads => self.manager.start_loading(),
            OnScreen::LoadingText(text) => self.manager.change_loading_screen_text(&mut self.board, text),
            OnScreen::LoadsForSeconds(seconds) => self.manager.load_for_seconds(*seconds),
            OnScreen::StopsLoading => self.manager.stop_loading(&mut self.board),
            OnScreen::LoadsThenFails { error, extra } => self.manager.load_then_fail(Some(*error), extra),
            _ => {}
        }
    }

    pub fn look_at_the_local_side(&mut self, is_local: bool) {
        self.board.switch(0, is_local);
    }

    pub fn stretch_the_bars(&mut self, scale: f32) {
        self.board.scale(self.bars, Vec3::new(1.0, scale, scale));
    }

    pub fn camera(&self) -> f32 {
        self.board.position_of(0).z
    }

    pub fn update(&mut self, passed: &Passed, return_was_pressed: bool) -> Vec<LoadingRequest> {
        let &Passed { seconds, unscaled_seconds, pause_time, .. } = passed;
        self.manager.begin_a_frame(passed);
        self.manager.update(&mut self.board, passed, return_was_pressed);
        let requests = self.manager.take_requests();
        for request in &requests {
            self.play_the_particles(*request);
        }
        self.board.step(Frame { seconds, unscaled_seconds, pause_time });
        let slid = Vec3::Z * self.camera();
        let world: Vec<Affine3A> =
            self.sight.placed.world.iter().map(|world| Affine3A::from_translation(slid) * *world).collect();
        self.seen.step(&self.sight, &world, seconds, &Obstacles::default());
        requests
    }

    fn play_the_particles(&mut self, request: LoadingRequest) {
        let (node, emits) = match request {
            LoadingRequest::PlayPart => (self.part, true),
            LoadingRequest::StopPart => (self.part, false),
            LoadingRequest::PlayCrossPart => (self.cross_part, true),
            _ => return,
        };
        if let Some(emitter) = node.and_then(|node| self.seen.emitter(&self.sight, node)) {
            emitter.let_emit(emits);
            if emits {
                emitter.play();
            }
        }
    }

    pub fn emitters(&self) -> impl Iterator<Item = (usize, &Emitter)> {
        self.sight.emitters(&self.seen, |node| self.sight.placed.shown[node])
    }
}
