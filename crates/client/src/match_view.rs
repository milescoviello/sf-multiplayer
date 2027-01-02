use glam::{Quat, Vec3};
use sf_characters::{MAP, News, START};
use sf_game::{Game, Happening, OnScreen, Passed};
use sf_maps::draw::Scene;
use sf_maps::{CallAction, GameMap, NodeId, Part};
use sf_physics::math::vec3;
use sf_stage::{Frame, Happening as Heard, Level, MapSound};

use crate::announcer::Announcer;
use crate::fight::{Fight, Lying, OF_A_LEVEL, drawn};
use crate::gestures::Gesture;
use crate::map_sounds::{MapSounds, OneShotOnTheMap};
use crate::noises::{Hum, Noise, SoundOfAThing, Sounding};
use crate::painter::{Loose, MapNow};
use crate::particles::Obstacles;
use crate::place::turned_along;
use crate::render::Player;
use crate::show::{Props, Show};
use crate::swarm::{Cue, Cued, Sprinkle};
use crate::weapons::Model;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapTurn {
    Load(u32),
    Leave,
    Show,
}

enum Drawn {
    Room { places: Vec<Option<NodeId>> },
    Map { scene: u32, places_in_file: Vec<NodeId> },
}

impl Drawn {
    fn place_of(&self, node: usize) -> Option<usize> {
        match self {
            Self::Room { places } => places.get(node).copied().flatten().map(|place| place as usize),
            Self::Map { places_in_file, .. } => places_in_file.get(node).map(|place| *place as usize),
        }
    }

    fn scene(&self) -> Option<u32> {
        match self {
            Self::Room { .. } => None,
            Self::Map { scene, .. } => Some(*scene),
        }
    }

    fn places(&self, fight: &Fight, level: u64) -> MapNow {
        MapNow {
            places: fight.places_on(level, |node| self.place_of(node)),
            before_they_moved: fight.places_before_the_late_update_on(level, |node| self.place_of(node)),
            speeds: fight.speeds_on(level, |node| self.place_of(node)),
            animated: fight.animated_on(level, |node| self.place_of(node)),
            switched: fight.switched_on(level, |node| self.place_of(node)),
            looks: fight.looks_on(level, |node| self.place_of(node)),
            stand_ins: fight.stand_ins_on(level, |node| self.place_of(node)),
            playing_particles: vec![],
            cues: vec![],
        }
    }
}

pub struct MatchView {
    pub show: Show,
    pub map_sounds: MapSounds,
    shown: Drawn,
    cues: Vec<Cued>,
    coming: Option<Drawn>,
    caption: Option<String>,
    lost_boss_weapons: Vec<u32>,
    on_the_loading_screen: Vec<OnScreen>,
    pub starts_the_music: bool,
}

fn level_with_the_boss_weapon(maps: &[GameMap], ability: usize) -> Option<u32> {
    let gives_it = |part: &Part| match part {
        Part::WeaponPickup { send_the_movement_ability, .. } => *send_the_movement_ability == Some(ability),
        _ => false,
    };
    maps.iter().find(|map| map.tree.nodes.iter().flat_map(|node| &node.parts).any(gives_it)).map(|map| map.scene)
}

// A coroutine goes on after every `Update`, so what it switches starts to move in the next frame.
fn is_told_by_a_coroutine(happening: &Happening) -> bool {
    matches!(happening, Happening::MapInfoChanges { .. } | Happening::MapInfoHides)
}

impl MatchView {
    pub fn new(props: Props, game: &Game) -> Self {
        let places = game.start_scene().map_or_else(Vec::new, |start| start.places_in_the_room.clone());
        Self {
            show: Show::new(props),
            map_sounds: MapSounds::default(),
            shown: Drawn::Room { places },
            cues: vec![],
            coming: None,
            caption: None,
            lost_boss_weapons: vec![],
            on_the_loading_screen: vec![],
            starts_the_music: false,
        }
    }

    fn is_in_the_room(&self) -> bool {
        self.coming.is_none() && matches!(self.shown, Drawn::Room { .. })
    }

    pub fn try_out(&mut self, map: &GameMap, scene: &Scene, game: &Game) {
        self.map_sounds.enter(scene);
        self.map_sounds.arrive(&map.places_in_file, game.brawl.levels.get(&MAP));
        self.shown = Drawn::Map { scene: map.scene, places_in_file: map.places_in_file.clone() };
    }

    pub fn enter(&mut self, scene: &Scene, game: &Game) {
        const NOT_DRAWN: NodeId = NodeId::MAX;
        self.map_sounds.enter(scene);
        if let (None, Drawn::Room { places }) = (&self.coming, &self.shown) {
            let places: Vec<NodeId> = places.iter().map(|place| place.unwrap_or(NOT_DRAWN)).collect();
            self.map_sounds.arrive(&places, game.brawl.levels.get(&START));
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

    pub fn refresh_win_texts(&mut self, game: &Game) {
        let wins = self.win_counts(game);
        if let Some(announcer) = &mut self.show.props.announcer {
            announcer.refresh_win_texts(&wins);
        }
    }

    pub fn name_the_players(&mut self, names: &[String], caption: &str) {
        if self.caption.as_deref() != Some(caption)
            && let Some(announcer) = &mut self.show.props.announcer
        {
            announcer.name_the_players(names);
            announcer.assign_author_text(caption);
        }
        self.caption = Some(caption.into());
    }

    pub fn show_the_frame(&mut self, game: &mut Game, passed: &Passed) -> Option<MapTurn> {
        let Passed { seconds, unscaled_seconds, pause_time, .. } = *passed;
        let frame = Frame { seconds, unscaled_seconds, pause_time };
        self.tell_the_events(game);
        let fight = Fight::of(game);
        self.show.follow(&fight, &game.brawl.bursts, &fight.lit(), [seconds, game.clock.time as f32]);
        let slot_of_the_king = game.crown.king_to_follow().and_then(|king| fight.slot_of(king));
        let head = slot_of_the_king.and_then(|king| self.show.head_before_the_late_update(king));
        game.crown.update(|_| head.map(|Vec3 { x, y, z }| vec3(x, y, z)));
        self.show.crown(&Fight::of(game), game.crown.position.map(drawn));
        let mut turn = None;
        let happened = std::mem::take(&mut game.happened).into_iter();
        let (from_coroutines, happened): (Vec<_>, Vec<_>) = happened.partition(is_told_by_a_coroutine);
        for happening in happened {
            turn = self.tell(game, &happening).or(turn);
        }
        let is_old = self.coming.is_some() || self.is_in_the_room();
        let level = if is_old { game.map_that_leaves() } else { Some(MAP) };
        let level = level.and_then(|level| game.brawl.levels.get(&level));
        self.map_sounds.update(level, &game.stage, seconds);
        if let Some(announcer) = &mut self.show.props.announcer {
            if self.caption.is_some() {
                let fight = Fight::of(game);
                announcer.follow_the_names_all_the_time(|slot| fight.torso(slot));
            }
            announcer.step(frame);
        }
        for happening in from_coroutines {
            self.tell(game, &happening);
        }
        if let Some(bars) = &mut self.show.props.boss_bars {
            bars.follow(&Fight::of(game), frame);
        }
        self.show.hold_the_shields(&Fight::of(game), frame);
        self.show.count_the_bombs_down(&Fight::of(game), frame);
        self.show.count_down_in_the_maps(&Fight::of(game), self.scenes(game));
        self.show.remember_who_is_drawn(&Fight::of(game));
        turn
    }

    fn tell(&mut self, game: &Game, happening: &Happening) -> Option<MapTurn> {
        match *happening {
            Happening::Won { winner, text, sound, unscaled_seconds } => {
                self.show.make(Sounding { by: None, noise: Noise::Won { choice: Some(sound) } });
                let slot = winner.and_then(|winner| Fight::of(game).slot_of(winner));
                let color = slot.map(|slot| self.show.color(slot));
                if let Some((announcer, text)) = self.show.props.announcer.as_mut().zip(text) {
                    announcer.praise(color, text, unscaled_seconds);
                }
                None
            }
            Happening::OnScreen(OnScreen::WinTextsChange) => {
                self.refresh_win_texts(game);
                None
            }
            Happening::MapSizeChanges { scale } => {
                self.show.props.announcer.iter_mut().for_each(|own| own.change_map_size(scale));
                None
            }
            Happening::MapIsThere { scene } => {
                let files = &game.files.pack;
                let maps = files.maps.iter().chain(files.start.iter().map(|start| &start.statistics));
                let map = maps.into_iter().find(|map| map.scene == scene);
                self.coming = map.map(|map| Drawn::Map { scene, places_in_file: map.places_in_file.clone() });
                Some(MapTurn::Load(scene))
            }
            Happening::OldMapLeaves => Some(MapTurn::Leave),
            Happening::MapInfoChanges { ref map } => {
                if let Some(announcer) = &mut self.show.props.announcer {
                    if let Err(error) = announcer.assign_new_map(map, &game.map_selection_handler) {
                        eprintln!("the name of the map stays: {error}");
                    }
                    if let Some(caption) = &self.caption {
                        announcer.assign_author_text(caption);
                    }
                }
                None
            }
            Happening::OffersToSubscribe => {
                self.show.props.announcer.iter_mut().for_each(Announcer::show_subscribe);
                None
            }
            Happening::MapComes => {
                self.shown = self.coming.take().unwrap_or(Drawn::Map { scene: 0, places_in_file: vec![] });
                if let Drawn::Map { places_in_file, .. } = &self.shown {
                    self.map_sounds.arrive(places_in_file, game.brawl.levels.get(&MAP));
                }
                Some(MapTurn::Show)
            }
            Happening::MapInfoHides if self.caption.is_some() => None,
            Happening::MapInfoHides => {
                self.show.props.announcer.iter_mut().for_each(Announcer::hide_map_info);
                None
            }
            Happening::Counts { digit } => {
                self.show.props.announcer.iter_mut().for_each(|own| own.count(digit));
                None
            }
            Happening::OnScreen(ref what) => {
                self.show_what_a_message_did(game, what);
                self.on_the_loading_screen.push(what.clone());
                None
            }
            Happening::ReadyUp | Happening::MatchEnds { .. } => None,
            Happening::LeftATrail { player } => {
                if let Some(slot) = Fight::of(game).slot_of(player) {
                    self.show.leave_a_trail(&Fight::of(game), slot);
                }
                None
            }
            Happening::WhatGoesWithTheLevelShrinks => {
                self.show.shrink_the_copies();
                None
            }
        }
    }

    fn show_what_a_message_did(&mut self, game: &Game, what: &OnScreen) {
        let fight = Fight::of(game);
        match what {
            OnScreen::Bleeds { player, place, toward } => {
                let Some(slot) = fight.slot_of(*player) else { return };
                self.show.gesture(
                    slot,
                    Gesture::Bleeds { at: drawn(*place), turn: turned_along(*toward), speed: 61.0, drops: 20 },
                );
            }
            OnScreen::Falls { player, rotation, place } => {
                let Some(slot) = fight.slot_of(*player) else { return };
                let turn = Quat::from_array(*rotation);
                self.show.gesture(slot, Gesture::FallsOut { at: drawn(*place), turn });
            }
            OnScreen::Blocks { player } => {
                fight.slot_of(*player).into_iter().for_each(|slot| self.show.block(&fight, slot));
            }
            OnScreen::PlaysInTheChat { player, clip } => {
                let Some(slot) = fight.slot_of(*player) else { return };
                self.show.sound(slot, Noise::Chats(*clip));
            }
            OnScreen::BubbleBobs { player } => {
                if let Some((slot, talk)) = fight.slot_of(*player).zip(self.show.props.talk.as_mut()) {
                    talk.bob(slot);
                }
            }
            _ => {}
        }
    }

    fn cue(&mut self, node: usize, cue: Cue) {
        let newest = self.coming.as_ref().unwrap_or(&self.shown);
        self.cues.extend(newest.place_of(node).map(|node| Cued { node, cue }));
    }

    fn tell_the_events(&mut self, game: &mut Game) {
        let events = std::mem::take(&mut game.events);
        let news = std::mem::take(&mut game.brawl.news);
        let fight = Fight::of(game);
        self.cues.clear();
        for (fighter, event) in events {
            let Some(slot) = fight.slot_of(fighter) else { continue };
            self.show.tell(&fight, slot, &event);
        }
        for news in news {
            match news {
                News::Happened { level: MAP, what: Heard::Heard(MapSound::GhostPlatform) } => {
                    self.show.play_the_ghost_platform();
                }
                News::Happened { level: MAP, what: Heard::PlayedOneShot { node, clip, volume, pitch } } => {
                    self.map_sounds.play(OneShotOnTheMap { node, clip, volume, pitch });
                }
                News::Happened { level: START, what: Heard::Called { action: CallAction::StartMusic, .. } } => {
                    self.starts_the_music = true;
                }
                News::Happened { level: START, what: Heard::PlayedOneShot { node, clip, volume, pitch } }
                    if self.is_in_the_room() =>
                {
                    self.map_sounds.play(OneShotOnTheMap { node, clip, volume, pitch });
                }
                News::Happened { level, what: Heard::Called { node, action } }
                    if level == MAP || level == START && self.is_in_the_room() =>
                {
                    match action {
                        CallAction::PlayOneShot { clip } => self.map_sounds.play_what_an_event_plays(node, clip),
                        CallAction::PlaySound => self.map_sounds.play_the_source_at(node),
                        _ => {}
                    }
                }
                News::Happened { level: MAP, what: Heard::Sprinkled { node, turned, start_speed, count } } => {
                    let turned = turned.map(|turn| Quat::from_xyzw(turn.x, turn.y, turn.z, turn.w));
                    let sprinkle = Sprinkle { turned, start_speed, count: count.max(0) as u32 };
                    self.cue(node, Cue::Sprinkle(sprinkle));
                }
                News::Happened { level: MAP, what: Heard::PlayedParticles { node } } => self.cue(node, Cue::Play),
                News::Happened { level: MAP, what: Heard::StoppedParticles { node } } => self.cue(node, Cue::Stop),
                News::Happened { level, what } if level != MAP && level != START => {
                    self.show.props.devices.hear(OF_A_LEVEL | level, what);
                }
                News::OfADevice { device, what } => self.show.props.devices.hear(device, what),
                News::OfAShot { volley, clip } => self.show.props.shots.hear(volley, clip),
                News::BossWeaponIsGone { ability } => {
                    self.lost_boss_weapons.extend(level_with_the_boss_weapon(&game.files.pack.maps, ability));
                }
                _ => {}
            }
        }
    }

    pub fn obstacles(&self, game: &Game, is_snow_warming_up: bool) -> Obstacles {
        let newest = self.coming.as_ref().unwrap_or(&self.shown);
        let map = game.brawl.levels.get(&MAP).filter(|_| is_snow_warming_up).into_iter();
        let still = map.flat_map(Level::shapes_that_stand_still);
        let turns = still.filter_map(|(shape, node)| Some((shape, newest.place_of(node)?)));
        Obstacles::with_turns(&game.stage.scene, &turns.collect())
    }

    pub fn maps(&self, game: &Game) -> [Option<MapNow>; 2] {
        let fight = Fight::of(game);
        if let Some(coming) = &self.coming {
            let leaves = game.map_that_leaves().filter(|level| game.brawl.levels.contains_key(level));
            let arrives = MapNow { cues: self.cues.clone(), ..coming.places(&fight, MAP) };
            [leaves.map(|level| self.shown.places(&fight, level)), Some(arrives)]
        } else {
            let is_in_the_room = matches!(self.shown, Drawn::Room { .. });
            let playing = game.particles_that_play_in_the_room().filter(|_| is_in_the_room).collect();
            let level = if game.manager.still_in_menu && game.play_test.is_none() { START } else { MAP };
            let cues = self.cues.clone();
            [None, Some(MapNow { playing_particles: playing, cues, ..self.shown.places(&fight, level) })]
        }
    }

    fn scenes(&self, game: &Game) -> impl Iterator<Item = (u64, u32)> + use<> {
        let shown = if self.coming.is_some() { game.map_that_leaves() } else { Some(MAP) };
        let coming = self.coming.as_ref().and_then(Drawn::scene).map(|scene| (MAP, scene));
        shown.zip(self.shown.scene()).into_iter().chain(coming)
    }

    pub fn map_slid_to(&self, game: &Game) -> Option<Vec3> {
        let is_gone = self.coming.is_some() && game.map_that_leaves().is_none();
        (!is_gone).then_some(Vec3::ZERO)
    }

    pub fn take_lost_boss_weapons(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.lost_boss_weapons)
    }

    pub fn take_what_loads(&mut self) -> Vec<OnScreen> {
        std::mem::take(&mut self.on_the_loading_screen)
    }

    pub fn take_noises(&mut self) -> Vec<Sounding> {
        self.show.take_noises()
    }

    pub fn take_one_shots(&mut self) -> Vec<SoundOfAThing> {
        let mut played = self.show.take_one_shots();
        played.extend(self.map_sounds.take_played());
        played
    }

    pub fn hums(&self) -> Vec<Hum> {
        self.show.hums().chain(self.map_sounds.hums()).collect()
    }

    pub fn loose(&self, game: &Game) -> Loose<'_> {
        let fight = Fight::of(game);
        let paper_of = |body| game.brawl.loose.get(&body).and_then(|own| own.paper);
        let lying = fight.lying().map(|(body, own)| Lying {
            model: paper_of(body).map_or(own.model, |paper| Model::Present(paper as u8)),
            ..own
        });
        self.show.loose(lying)
    }

    pub fn players_shown(&self, game: &Game) -> Vec<Player> {
        let mut players = self.show.players(&Fight::of(game));
        for (fighter, places) in &game.places_before_the_flight {
            let index = game.controller_handler.players.iter().position(|player| player.fighter == *fighter);
            if let Some(player) = index.and_then(|index| players.get_mut(index)) {
                player.limbs = std::array::from_fn(|limb| player.limbs[limb].moved_to(&places[limb]));
            }
        }
        players
    }
}

#[cfg(test)]
mod tests {
    use sf_game::{Happening, OnScreen};

    use super::is_told_by_a_coroutine;

    #[test]
    fn the_name_of_a_map_starts_to_leave_a_frame_after_it_is_told_to() {
        assert!(is_told_by_a_coroutine(&Happening::MapInfoHides));
        assert!(!is_told_by_a_coroutine(&Happening::MapComes));
        assert!(!is_told_by_a_coroutine(&Happening::OnScreen(OnScreen::WinTextsChange)));
    }
}
