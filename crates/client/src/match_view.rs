use glam::Vec3;
use sf_characters::{Event, MAP, News, START};
use sf_game::{Game, Happening, Passed};
use sf_maps::{GameMap, NodeId, Part};
use sf_stage::{Frame, Happening as Heard};

use crate::announcer::Announcer;
use crate::fight::{Fight, drawn, placed};
use crate::hums::MapHums;
use crate::noises::{Hum, Noise, Sounding};
use crate::painter::{Loose, MapNow};
use crate::render::Player;
use crate::show::{Props, Show};
use crate::weapons::Model;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapTurn {
    Load(u32),
    Leave,
    Show,
    GoOnline,
}

enum Drawn {
    Room { places: Vec<Option<NodeId>> },
    Map { places_in_file: Vec<NodeId> },
}

impl Drawn {
    fn place_of(&self, node: usize) -> Option<usize> {
        match self {
            Self::Room { places } => places.get(node).copied().flatten().map(|place| place as usize),
            Self::Map { places_in_file } => places_in_file.get(node).map(|place| *place as usize),
        }
    }

    fn places(&self, fight: &Fight, level: u64) -> MapNow {
        MapNow {
            places: fight.places_on(level, |node| self.place_of(node)),
            looks: fight.looks_on(level, |node| self.place_of(node)),
            playing_particles: vec![],
        }
    }
}

pub struct MatchView {
    pub show: Show,
    pub map_hums: MapHums,
    shown: Drawn,
    coming: Option<Drawn>,
    coming_map_name: Option<String>,
    held_before: [Option<u8>; sf_game::MAX_PLAYERS],
    lost_boss_weapons: Vec<u32>,
}

fn level_with_the_boss_weapon(maps: &[GameMap], ability: usize) -> Option<u32> {
    let gives_it = |part: &Part| match part {
        Part::WeaponPickup { send_the_movement_ability, .. } => *send_the_movement_ability == Some(ability),
        _ => false,
    };
    maps.iter().find(|map| map.tree.nodes.iter().flat_map(|node| &node.parts).any(gives_it)).map(|map| map.scene)
}

impl MatchView {
    pub fn new(props: Props, game: &Game) -> Self {
        let places = game.start_scene().map_or_else(Vec::new, |start| start.places_in_the_room.clone());
        Self {
            show: Show::new(props),
            map_hums: MapHums::default(),
            shown: Drawn::Room { places },
            coming: None,
            coming_map_name: None,
            held_before: [None; sf_game::MAX_PLAYERS],
            lost_boss_weapons: vec![],
        }
    }

    pub fn win_counts(&self, game: &Game) -> [Option<u32>; sf_game::MAX_PLAYERS] {
        let players = &game.controller_handler.players;
        std::array::from_fn(|index| {
            let player = if game.is_network_match() {
                game.controller_handler.player_with_id(index)
            } else {
                players.get(index)
            };
            player.map(|player| game.brawl.fighters[player.fighter].stats.wins)
        })
    }

    pub fn refresh_win_counter(&mut self, game: &Game) {
        let wins = self.win_counts(game);
        if let Some(announcer) = &mut self.show.props.announcer {
            announcer.increment_win_counter(wins);
        }
    }

    pub fn show_the_frame(&mut self, game: &mut Game, passed: &Passed) -> Option<MapTurn> {
        let Passed { seconds, unscaled_seconds, realtime_seconds } = *passed;
        let frame = Frame { seconds, unscaled_seconds };
        self.tell_the_events(game);
        let fight = Fight::of(game);
        self.show.follow(&fight, &game.brawl.bursts, &fight.lit(), seconds);
        self.show.crown(&fight, game.crown.crown_barrer.and_then(|king| fight.slot_of(king)));
        self.map_hums.step(seconds);
        let mut turn = None;
        for happening in std::mem::take(&mut game.happened) {
            turn = self.tell(game, happening).or(turn);
        }
        self.refresh_win_counter(game);
        if let Some(announcer) = &mut self.show.props.announcer {
            announcer.step(frame, realtime_seconds);
        }
        if let Some(bars) = &mut self.show.props.boss_bars {
            bars.follow(&Fight::of(game), frame, realtime_seconds);
        }
        turn
    }

    fn tell(&mut self, game: &Game, happening: Happening) -> Option<MapTurn> {
        match happening {
            Happening::Won { winner, text, sound } => {
                self.show.make(Sounding { by: None, noise: Noise::Won { choice: Some(sound) } });
                let slot = winner.and_then(|winner| Fight::of(game).slot_of(winner));
                let color = slot.map(|slot| self.show.color(slot));
                if let Some((announcer, text)) = self.show.props.announcer.as_mut().zip(text) {
                    announcer.praise(color, text);
                }
                self.refresh_win_counter(game);
                None
            }
            Happening::MapLoads => {
                self.coming_map_name = None;
                self.show.props.announcer.iter_mut().for_each(Announcer::stop_praising);
                None
            }
            Happening::MapIsThere { scene } => {
                let files = &game.files.pack;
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
                Some(MapTurn::Show)
            }
            Happening::MapInfoHides => {
                self.show.props.announcer.iter_mut().for_each(Announcer::hide_map_info);
                None
            }
            Happening::CountsDown => {
                self.show.props.announcer.iter_mut().for_each(Announcer::count_down);
                None
            }
            Happening::GoesOnline { .. } => Some(MapTurn::GoOnline),
            Happening::ReadyUp => None,
            Happening::LeftATrail { player, moved_by } => {
                let fight = Fight::of(game);
                if let Some(slot) = fight.slot_of(player) {
                    self.show.leave_a_trail(&fight, slot, drawn(moved_by), 0);
                }
                None
            }
        }
    }

    fn tell_the_events(&mut self, game: &mut Game) {
        let events = std::mem::take(&mut game.events);
        let news = std::mem::take(&mut game.brawl.news);
        let is_heard_here = !game.is_network_match();
        let fight = Fight::of(game);
        for (fighter, event) in events {
            let Some(slot) = fight.slot_of(fighter) else { continue };
            self.show.tell(&fight, slot, &event);
            match event {
                Event::Shot { weapon, .. } => self.show.sound(slot, Noise::Shot { weapon: weapon as u8 }),
                Event::Threw { .. } if is_heard_here => self.show.sound(slot, Noise::Thrown),
                _ => {}
            }
        }
        for news in news {
            match news {
                News::Happened { level: MAP, what: Heard::Heard(sound) } => {
                    self.show.make(Sounding { by: None, noise: sound.into() });
                }
                News::BossWeaponIsGone { ability } => {
                    self.lost_boss_weapons.extend(level_with_the_boss_weapon(&game.files.pack.maps, ability));
                }
                _ => {}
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

    pub fn maps(&self, game: &Game) -> [Option<MapNow>; 2] {
        let fight = Fight::of(game);
        if let Some(coming) = &self.coming {
            let leaves = game.map_that_leaves().filter(|level| game.brawl.levels.contains_key(level));
            [leaves.map(|level| self.shown.places(&fight, level)), Some(coming.places(&fight, MAP))]
        } else {
            let is_in_the_room = matches!(self.shown, Drawn::Room { .. });
            let playing = game.particles_that_play_in_the_room().filter(|_| is_in_the_room).collect();
            let level = if game.manager.still_in_menu { START } else { MAP };
            [None, Some(MapNow { playing_particles: playing, ..self.shown.places(&fight, level) })]
        }
    }

    pub fn map_slid_to(&self, game: &Game) -> Option<Vec3> {
        let is_gone = self.coming.is_some() && game.map_that_leaves().is_none();
        (!is_gone).then_some(Vec3::ZERO)
    }

    pub fn take_lost_boss_weapons(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.lost_boss_weapons)
    }

    pub fn take_noises(&mut self) -> Vec<Sounding> {
        self.show.take_noises()
    }

    pub fn hums(&self) -> Vec<Hum> {
        self.show.hums().chain(self.map_hums.hums()).collect()
    }

    pub fn loose(&self, game: &Game) -> Loose<'_> {
        let fight = Fight::of(game);
        let presents = &game.manager.presents;
        let lying = fight.lying().map(|(body, model, place)| {
            let is_present = presents.contains(&body);
            (if is_present { Model::Present } else { model }, place)
        });
        self.show.loose(lying)
    }

    pub fn players_shown(&self, game: &Game) -> Vec<Player> {
        let mut players = self.show.players(&Fight::of(game));
        for (fighter, places) in &game.places_before_the_flight {
            let index = game.controller_handler.players.iter().position(|player| player.fighter == *fighter);
            if let Some(player) = index.and_then(|index| players.get_mut(index)) {
                player.limbs = places.map(placed);
            }
        }
        players
    }
}
