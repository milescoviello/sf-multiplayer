use std::path::Path;
use std::sync::Arc;

use glam::Vec2;
use sf_characters::Input;
use sf_game::{Controls, Device, Game, Passed, Script};
use sf_maps::draw::Art;
use sf_world::GameFiles;

use crate::bots::Bots;
use crate::hands::Hands;
use crate::keys::Key;
use crate::local::{LocalDevice, settings_for};
use crate::match_view::{MapTurn, MatchView};
use crate::show::Props;

struct Held {
    device: LocalDevice,
    hands: Hands,
}

pub struct LocalMatch {
    pub game: Game,
    pub view: MatchView,
    players: Vec<Held>,
    pressed: Vec<Device>,
    passed: Passed,
    script: Option<Script>,
    bots: Option<Bots>,
}

fn device_of(device: LocalDevice) -> Device {
    const SECOND_ON_THE_KEYBOARD: usize = usize::MAX;
    match device {
        LocalDevice::Keyboard => Device::Keyboard,
        LocalDevice::KeyboardSecond => Device::Gamepad(SECOND_ON_THE_KEYBOARD),
        LocalDevice::Pad(id) => Device::Gamepad(usize::from(id)),
        LocalDevice::Bot(place) => Device::Gamepad(SECOND_ON_THE_KEYBOARD - 1 - place),
    }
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
            players: vec![],
            pressed: vec![],
            passed: Passed { seconds: 0.0, unscaled_seconds: 0.0, realtime_seconds: 0.0, pause_time: 1.0 },
            script: None,
            bots: None,
        })
    }

    pub fn has(&self, device: LocalDevice) -> bool {
        self.players.iter().any(|player| player.device == device)
    }

    pub fn join(&mut self, device: LocalDevice) {
        if self.players.len() < sf_game::MAX_PLAYERS && !self.has(device) {
            self.players.push(Held { device, hands: Hands::new(settings_for(device)) });
            self.pressed.push(device_of(device));
        }
    }

    pub fn leave(&mut self, device: LocalDevice) {
        self.players.retain(|player| player.device != device);
        self.game.detach_device(device_of(device));
        self.view.refresh_win_texts(&self.game);
    }

    pub fn change_key(&mut self, key: Key, is_down: bool) {
        self.players.iter_mut().for_each(|player| player.hands.keys.change(key, is_down));
    }

    pub fn let_go_of_all_keys(&mut self) {
        self.players.iter_mut().for_each(|player| player.hands.let_go());
    }

    pub fn look_at(&mut self, place: Vec2) {
        self.players.iter_mut().for_each(|player| player.hands.point_at(place));
    }

    pub fn note_where_the_mouse_is(&mut self, is_over_the_window: bool) {
        self.game.mouse_is_over_the_window = is_over_the_window;
    }

    pub fn move_the_mouse(&mut self, pixels: Vec2) {
        self.players.iter_mut().for_each(|player| player.hands.move_the_mouse(pixels));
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

    pub fn step(&mut self, unscaled_seconds: f32) -> Option<MapTurn> {
        self.view.show.end_of_frame();
        let passed = if let Some(script) = &mut self.script {
            let passed = script.step(&mut self.game)?;
            script.end_the_frame(&mut self.game);
            passed
        } else {
            let controls = self.controls_of_the_players(unscaled_seconds);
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
        self.game.map_selection_handler.random_order_maps = true;
        (0..bots.count()).for_each(|place| self.join(LocalDevice::Bot(place)));
        if bots.is_against_me() {
            self.join(LocalDevice::Keyboard);
        }
        self.bots = Some(bots);
    }

    fn controls_of_the_players(&mut self, seconds: f32) -> Controls {
        let inputs = self.players.iter_mut().map(|player| (device_of(player.device), player.hands.act()));
        let mut inputs: Vec<(Device, Input)> = inputs.collect();
        if let Some(bots) = &mut self.bots {
            for ((_, input), of_the_bot) in inputs.iter_mut().zip(bots.inputs(&mut self.game, seconds)) {
                *input = of_the_bot;
            }
        }
        Controls { pressed: std::mem::take(&mut self.pressed), inputs }
    }
}
