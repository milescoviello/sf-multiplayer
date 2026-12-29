use std::path::Path;
use std::sync::Arc;

use glam::{Affine3A, Vec2, Vec3};
use sf_characters::{Event, MAP, News, START};
use sf_game::{Controls, Device, Game, Happening, Script};
use sf_maps::NodeId;
use sf_maps::draw::Art;
use sf_stage::Happening as Heard;
use sf_world::GameFiles;

use crate::announcer::Announcer;
use crate::fight::{Fight, Seat, placed};
use crate::hums::MapHums;
use crate::keys::Key;
use crate::local::{LocalDevice, settings_for};
use crate::noises::{Hum, Noise, Sounding};
use crate::online::MapTurn;
use crate::own::Hands;
use crate::painter::{Loose, MapNow};
use crate::render::Player;
use crate::show::{Played, Props, Show};
use crate::weapons::Model;

const MAP_INFO_HIDE_AFTER_123_FRAMES: f32 = 123.0 / 60.0;

enum Drawn {
    Room { first_node: usize },
    Map { places_in_file: Vec<NodeId> },
}

impl Drawn {
    fn place_of(&self, node: usize) -> Option<usize> {
        match self {
            Self::Room { first_node } => node.checked_sub(*first_node),
            Self::Map { places_in_file } => places_in_file.get(node).map(|place| *place as usize),
        }
    }

    fn places(&self, fight: &Fight, level: u64) -> MapNow {
        MapNow {
            places: fight.places_on(level, |node| self.place_of(node)),
            looks: fight.looks_on(level, |node| self.place_of(node)),
        }
    }
}

struct Held {
    device: LocalDevice,
    hands: Hands,
}

pub struct LocalMatch {
    pub game: Game,
    pub show: Show,
    players: Vec<Held>,
    pressed: Vec<Device>,
    seconds_passed: f32,
    script: Option<Script>,
    shown: Drawn,
    coming: Option<Drawn>,
    coming_map_name: Option<String>,
    held_before: [Option<u8>; sf_game::MAX_PLAYERS],
    pub map_hums: MapHums,
}

fn device_of(device: LocalDevice) -> Device {
    const SECOND_ON_THE_KEYBOARD: usize = usize::MAX;
    match device {
        LocalDevice::Keyboard => Device::Keyboard,
        LocalDevice::KeyboardSecond => Device::Gamepad(SECOND_ON_THE_KEYBOARD),
        LocalDevice::Pad(id) => Device::Gamepad(usize::from(id)),
    }
}

impl LocalMatch {
    pub fn open(art: &mut Art, game_data: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let files = Arc::new(GameFiles::read(game_data)?);
        Self::new(files, Props::of(art)?)
    }

    pub fn new(files: Arc<GameFiles>, props: Props) -> Result<Self, Box<dyn std::error::Error>> {
        let game = Game::new(files, fastrand::i32(..))?;
        let first_node = game.start_scene().map_or(0, |start| start.room as usize);
        Ok(Self {
            game,
            show: Show::new(props),
            players: vec![],
            pressed: vec![],
            seconds_passed: 0.0,
            script: None,
            shown: Drawn::Room { first_node },
            coming: None,
            coming_map_name: None,
            held_before: [None; sf_game::MAX_PLAYERS],
            map_hums: MapHums::default(),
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
        self.refresh_win_counter();
    }

    pub fn change_key(&mut self, key: Key, is_down: bool) {
        self.players.iter_mut().for_each(|player| player.hands.keys.change(key, is_down));
    }

    pub fn let_go_of_all_keys(&mut self) {
        self.players.iter_mut().for_each(|player| player.hands.let_go());
    }

    pub fn look_at(&mut self, place: Vec2) {
        for player in self.players.iter_mut().filter(|player| player.device == LocalDevice::Keyboard) {
            player.hands.looks_at = place;
        }
    }

    pub fn pause(&mut self, pause_time: f32, is_paused: bool) {
        (self.game.time.pause_time, self.game.is_paused) = (pause_time, is_paused);
    }

    pub fn pace(&self) -> f32 {
        self.game.time.time_scale
    }

    pub fn seconds_passed(&self) -> f32 {
        self.seconds_passed
    }

    pub fn is_in_the_room(&self) -> bool {
        self.game.manager.still_in_menu
    }

    pub fn win_counts(&self) -> [Option<u32>; 4] {
        std::array::from_fn(|index| self.game.controller_handler.players.get(index).map(|player| player.stats.wins))
    }

    fn refresh_win_counter(&mut self) {
        let wins = self.win_counts();
        if let Some(announcer) = &mut self.show.props.announcer {
            announcer.increment_win_counter(wins);
        }
    }

    fn fight(&self) -> Fight<'_> {
        fight(&self.game)
    }

    pub fn follow_a_script(&mut self, script: Script) {
        script.begin(&mut self.game);
        self.script = Some(script);
    }

    pub fn script_has_ended(&self) -> bool {
        self.script.as_ref().is_some_and(Script::has_ended)
    }

    pub fn step(&mut self, unscaled_seconds: f32) -> Option<MapTurn> {
        self.show.end_of_frame();
        if let Some(script) = &mut self.script {
            let passed = script.step(&mut self.game)?;
            script.end_the_frame(&mut self.game);
            return self.show_the_frame(passed.seconds, passed.unscaled_seconds, passed.realtime_seconds);
        }
        let controls = self.controls_of_the_players();
        self.game.frame(unscaled_seconds, &controls);
        self.show_the_frame(unscaled_seconds * self.game.time.time_scale, unscaled_seconds, unscaled_seconds)
    }

    fn controls_of_the_players(&mut self) -> Controls {
        let necks: Vec<_> = {
            let fight = self.fight();
            let handler = &self.game.controller_handler;
            let slot_of = |device: Device| Some(handler.player_using_device(device)?.player_id as u8);
            self.players.iter().map(|player| fight.neck(slot_of(device_of(player.device))?)).collect()
        };
        let inputs = self.players.iter_mut().zip(necks);
        let inputs = inputs.map(|(player, neck)| (device_of(player.device), player.hands.act(neck))).collect();
        Controls { pressed: std::mem::take(&mut self.pressed), inputs }
    }

    fn show_the_frame(&mut self, seconds: f32, unscaled_seconds: f32, realtime_seconds: f32) -> Option<MapTurn> {
        self.seconds_passed = seconds;
        self.tell_the_events();
        let fight = fight(&self.game);
        self.show.follow(&fight, &self.game.brawl.bursts, &fight.lit(), seconds);
        self.show.crown(&fight, self.game.crown.crown_barrer.and_then(|king| fight.slot_of(king)));
        self.map_hums.step(seconds);
        let turn = self.tell_what_happened();
        self.refresh_win_counter();
        if let Some(announcer) = &mut self.show.props.announcer {
            announcer.step_map_info(realtime_seconds);
            announcer.step(unscaled_seconds, seconds);
        }
        turn
    }

    fn tell_what_happened(&mut self) -> Option<MapTurn> {
        let mut turn = None;
        for happening in std::mem::take(&mut self.game.happened) {
            turn = self.tell(happening).or(turn);
        }
        turn
    }

    fn tell(&mut self, happening: Happening) -> Option<MapTurn> {
        match happening {
            Happening::Won { winner, text, sound } => {
                self.show.make(Sounding { by: None, noise: Noise::Won { choice: Some(sound) } });
                let slot = winner.and_then(|winner| fight(&self.game).slot_of(winner));
                let color = slot.map(|slot| self.show.color(slot));
                if let Some(announcer) = &mut self.show.props.announcer {
                    announcer.praise(color, Some(text));
                }
                self.refresh_win_counter();
                None
            }
            Happening::MapLoads => {
                self.coming_map_name = None;
                self.show.props.announcer.iter_mut().for_each(Announcer::stop_praising);
                None
            }
            Happening::MapIsThere { scene } => {
                let files = &self.game.files.pack;
                let maps = files.maps.iter().chain(files.start.iter().map(|start| &start.statistics));
                let map = maps.into_iter().find(|map| map.scene == scene);
                self.coming_map_name = map.filter(|map| map.source.is_none()).map(|map| map.name.clone());
                self.coming = map.map(|map| Drawn::Map { places_in_file: map.places_in_file.clone() });
                Some(MapTurn::Load(scene))
            }
            Happening::OldMapLeaves => {
                if let Some(name) = self.coming_map_name.take()
                    && let Some(announcer) = &mut self.show.props.announcer
                {
                    announcer.assign_new_map(&name, "Landfall");
                }
                Some(MapTurn::Leave)
            }
            Happening::MapComes => {
                self.shown = self.coming.take().unwrap_or(Drawn::Map { places_in_file: vec![] });
                self.map_hums.arrive();
                self.show
                    .props
                    .announcer
                    .iter_mut()
                    .for_each(|announcer| announcer.hide_map_info_after(MAP_INFO_HIDE_AFTER_123_FRAMES));
                Some(MapTurn::Show)
            }
            Happening::LeftATrail { .. } => None,
        }
    }

    fn tell_the_events(&mut self) {
        let events = std::mem::take(&mut self.game.events);
        let news = std::mem::take(&mut self.game.brawl.news);
        let fight = fight(&self.game);
        for (fighter, event) in events {
            let Some(slot) = fight.slot_of(fighter) else { continue };
            self.show.tell(&fight, slot, &event);
            match event {
                Event::Shot { weapon, .. } => self.show.sound(slot, Noise::Shot { weapon: weapon as u8 }),
                Event::Threw { .. } => self.show.sound(slot, Noise::Thrown),
                _ => {}
            }
        }
        for news in news {
            if let News::Happened { level: MAP, what: Heard::Heard(sound) } = news {
                self.show.make(Sounding { by: None, noise: sound.into() });
            }
        }
        for seat in &fight.seats {
            let now = fight.held(seat.slot).map(|(weapon, _)| weapon);
            let before = std::mem::replace(&mut self.held_before[usize::from(seat.slot)], now);
            if before != now {
                let put_away = before.map(|weapon| Noise::PutAway { weapon });
                for noise in put_away.into_iter().chain(now.map(|weapon| Noise::Drawn { weapon })) {
                    self.show.sound(seat.slot, noise);
                }
            }
        }
    }
}

fn fight(game: &Game) -> Fight<'_> {
    let seat =
        |player: &sf_game::Controller| Seat { slot: player.player_id as u8, fighter: player.fighter, away: Vec3::ZERO };
    let seats = game.controller_handler.players.iter().map(seat).collect();
    Fight { stage: &game.stage, brawl: &game.brawl, seats }
}

impl Played for LocalMatch {
    fn maps(&self) -> [Option<MapNow>; 2] {
        let fight = self.fight();
        if let Some(coming) = &self.coming {
            let leaves = self.game.map_that_leaves().filter(|level| self.game.brawl.levels.contains_key(level));
            [leaves.map(|level| self.shown.places(&fight, level)), Some(coming.places(&fight, MAP))]
        } else {
            let level = if self.is_in_the_room() { START } else { MAP };
            [None, Some(self.shown.places(&fight, level))]
        }
    }

    fn map_slid_to(&self) -> Option<Vec3> {
        let is_gone = self.coming.is_some() && self.game.map_that_leaves().is_none();
        (!is_gone).then_some(Vec3::ZERO)
    }

    fn follow(&mut self, world: &[Affine3A]) {
        self.map_hums.follow(world);
    }

    fn take_noises(&mut self) -> Vec<Sounding> {
        self.show.take_noises()
    }

    fn hums(&self) -> Vec<Hum> {
        self.show.hums().chain(self.map_hums.hums()).collect()
    }

    fn shaken_by(&self) -> Vec2 {
        self.fight().shaken_by()
    }

    fn loose(&self) -> Loose<'_> {
        let fight = self.fight();
        let presents = &self.game.manager.presents;
        let lying = fight.lying().map(|(body, model, place)| {
            let is_present = presents.contains(&body);
            (if is_present { Model::Present } else { model }, place)
        });
        self.show.loose(lying)
    }

    fn players_shown(&self) -> Vec<Player> {
        let mut players = self.show.players(&self.fight());
        for (fighter, places) in &self.game.places_before_the_flight {
            let index = self.game.controller_handler.players.iter().position(|player| player.fighter == *fighter);
            if let Some(player) = index.and_then(|index| players.get_mut(index)) {
                player.limbs = places.map(placed);
            }
        }
        players
    }
}
