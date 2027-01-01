use std::path::Path;
use std::sync::Arc;

use sf_characters::Input;
use sf_game::{Controls, Device, Game, MAX_PLAYERS, Passed, Preferences, Script};
use sf_incontrol::InputDevice;
use sf_maps::draw::Art;
use sf_world::GameFiles;

use crate::bots::Bots;
use crate::controller_handler::ControllerHandler;
use crate::inputs::Inputs;
use crate::match_view::{MapTurn, MatchView};
use crate::show::Props;

pub struct LocalMatch {
    pub game: Game,
    pub view: MatchView,
    pub controller_handler: ControllerHandler,
    seated_bots: usize,
    passed: Passed,
    script: Option<Script>,
    bots: Option<Bots>,
}

fn device_of_the_bot(place: usize) -> Device {
    Device::Gamepad(usize::MAX - 1 - place)
}

impl LocalMatch {
    pub fn open(art: &mut Art, game_data: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let files = Arc::new(GameFiles::read(game_data)?);
        Self::new(files, Props::of(art)?)
    }

    pub fn new(files: Arc<GameFiles>, props: Props) -> Result<Self, Box<dyn std::error::Error>> {
        let game = Game::new(files, fastrand::i32(..))?;
        Ok(Self {
            view: MatchView::new(props, &game),
            game,
            controller_handler: ControllerHandler::default(),
            seated_bots: 0,
            passed: Passed { seconds: 0.0, unscaled_seconds: 0.0, realtime_seconds: 0.0, pause_time: 1.0 },
            script: None,
            bots: None,
        })
    }

    fn remove_player(&mut self, device: Device) {
        self.game.detach_device(device);
        self.view.refresh_win_texts(&self.game);
    }

    pub fn note_where_the_mouse_is(&mut self, is_over_the_window: bool) {
        self.game.mouse_is_over_the_window = is_over_the_window;
    }

    pub fn pause(&mut self, pause_time: f32, is_paused: bool) {
        (self.game.time.pause_time, self.game.is_paused) = (pause_time, is_paused);
    }

    pub fn pace(&self) -> f32 {
        self.game.time.time_scale
    }

    pub fn passed(&self) -> Passed {
        self.passed
    }

    pub fn is_in_the_room(&self) -> bool {
        self.game.manager.still_in_menu
    }

    pub fn follow_a_script(&mut self, script: Script) {
        script.begin(&mut self.game);
        self.script = Some(script);
    }

    pub fn script_has_ended(&self) -> bool {
        self.script.as_ref().is_some_and(Script::has_ended)
    }

    pub fn step(&mut self, unscaled_seconds: f32, inputs: &mut Inputs, preferences: &Preferences) -> Option<MapTurn> {
        self.view.show.end_of_frame();
        let passed = if let Some(script) = &mut self.script {
            let passed = script.step(&mut self.game)?;
            script.end_the_frame(&mut self.game);
            passed
        } else {
            let controls = self.controls_of_the_players(unscaled_seconds, inputs, preferences);
            self.game.frame(unscaled_seconds, &controls);
            self.game.passed_in(unscaled_seconds)
        };
        self.passed = passed;
        if let Some(bots) = &mut self.bots {
            let happened = self.game.happened.clone();
            bots.hear(&mut self.game, &happened);
            self.view.name_the_players(&bots.names(), &bots.caption());
        }
        self.view.show_the_frame(&mut self.game, &passed)
    }

    pub fn let_bots_play(&mut self, bots: Bots) {
        self.controller_handler.expects_somebody_on_the_keyboard = bots.is_against_me();
        self.bots = Some(bots);
        self.choose_the_maps();
    }

    pub fn choose_the_maps(&mut self) {
        self.game.map_selection_handler.random_order_maps |= self.bots.is_some();
        if let Some(script) = &self.script {
            script.choose_the_maps(&mut self.game);
        }
    }

    fn controls_of_the_players(&mut self, seconds: f32, inputs: &mut Inputs, preferences: &Preferences) -> Controls {
        let is_network_match = self.game.multiplayer_manager.matchmaking_handler.is_network_match;
        for device in inputs.take_detached() {
            if let Some(device) =
                self.controller_handler.on_device_detached(is_network_match, device, &mut inputs.manager)
            {
                self.remove_player(device);
            }
        }
        let is_pressed = |device: &InputDevice| device.any_button_was_pressed();
        self.game.stage.any_input = inputs.unity.any_key() || inputs.manager.devices().any(is_pressed);
        let bots = self.bots.as_ref().map_or(0, Bots::count).min(MAX_PLAYERS);
        let mut pressed: Vec<Device> = (self.seated_bots..bots).map(device_of_the_bot).collect();
        self.seated_bots = bots;
        pressed.extend(self.controller_handler.update(is_network_match, MAX_PLAYERS - bots, inputs, preferences));
        let mut acts: Vec<(Device, Input)> = vec![];
        if let Some(bots) = &mut self.bots {
            acts.extend((0..).map(device_of_the_bot).zip(bots.inputs(&mut self.game, seconds)));
        }
        for player in &mut self.controller_handler.players {
            acts.push((player.device, player.hands.act(inputs)));
        }
        Controls { pressed, inputs: acts }
    }
}
