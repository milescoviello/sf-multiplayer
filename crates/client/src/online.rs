use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::io;
use std::net::SocketAddr;
use std::path::Path;

use glam::{Affine3A, Quat, Vec2, Vec3};
use sf_characters::{Event, Piece};
use sf_maps::GameMap;
use sf_maps::draw::{Art, Scene};
use sf_stage::MapSound;
use sf_world::GameFiles;
use winit::keyboard::KeyCode;

use crate::announcer::Announcer;
use crate::arena::Arena;
use crate::devices::Devices;
use crate::figure::in_hand;
use crate::gestures::{Gesture, Gestures};
use crate::hums::{Fire, MapHums};
use crate::journey::{Journey, Underway};
use crate::keys::Key;
use crate::net::{Connection, Event as News, MovedObject, PlayerState, Role, SpawnedObject};
use crate::noises::{Hum, Noise, Sounding};
use crate::own::{Own, OwnSettings};
use crate::painter::{Loose, MapNow};
use crate::place::Placed;
use crate::render::Player;
use crate::round::{Cue, Round};
use crate::shots::Shots;
use crate::talk::{Talk, Typing};
use crate::walls::Walls;
use crate::weapons::{Appears, Ids, Model, NewWeapon, Weapons};

const WAITING_ROOM: u32 = 0;
const LATE_COMERS_WAIT_AT: Vec2 = Vec2::new(12.0, 0.0);
const THE_DEAD_WAIT_AT: Vec2 = Vec2::new(-100.0, 0.0);

pub struct Props {
    pub colors: Vec<[f32; 4]>,
    pub weapons: Weapons,
    pub shots: Shots,
    pub devices: Devices,
    pub gestures: Gestures,
    pub edges: Walls,
    pub announcer: Option<Announcer>,
    pub talk: Option<Talk>,
    pub journey: Option<Journey>,
    pub crown: Affine3A,
    pub fire: Option<Fire>,
}

pub struct Online {
    connection: Connection,
    role: Role,
    round: Round,
    level: u32,
    next_level: u32,
    pending_map: Option<MapChange>,
    last_map_change: Option<MapChange>,
    spawn_points: Vec<Vec2>,
    places: HashMap<u8, u8>,
    players: HashMap<u8, PlayerState>,
    pub props: Props,
    walls: Walls,
    pub arena: Arena,
    pub own: Option<Own>,
    maps: Vec<GameMap>,
    noises: Vec<Sounding>,
    pub shaken_by: Vec2,
    map_hums: MapHums,
    king: Option<u8>,
    counts_down: bool,
    left_behind: Vec<(Model, Affine3A, Vec3)>,
    leaves_a_level: bool,
    underway: Option<Underway>,
    own_settings: OwnSettings,
    forgotten: HashSet<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapTurn {
    Load(u32),
    Show,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MapChange {
    scene: u32,
    round_id: Option<u32>,
}

impl MapChange {
    fn is_duplicate(self, pending: Option<Self>, last: Option<Self>) -> bool {
        if pending == Some(self) {
            return true;
        }
        let (Some(round_id), Some(last)) = (self.round_id, last) else { return false };
        last.round_id.is_some_and(|last_round| round_id <= last_round)
    }
}

fn held(state: &PlayerState) -> Option<u8> {
    state.weapon.checked_sub(1)
}

impl Online {
    pub fn open(
        art: &mut Art,
        game_data: &Path,
        (server, lobby): (SocketAddr, &str),
        steam_id: u64,
        role: Role,
    ) -> Result<Self, Box<dyn Error>> {
        let GameFiles { pack, anatomy } = GameFiles::read(game_data)?;
        let (gravity, edges) = (art.gravity()?, art.edges()?);
        let shots = art.shots()?;
        let (_, pictures) = art.makes()?;
        let drawn = Shots::new(&shots, &pictures, gravity);
        let character = art.character()?;
        let devices = Devices::new(&shots, &pictures, &in_hand(&character), drawn.sparks, gravity);
        let settings = pack.physics.clone();
        let props = Props {
            colors: art.player_colors()?,
            weapons: Weapons::new(&art.dropped_weapons()?),
            gestures: Gestures::new(&character, devices.sparks, gravity),
            devices,
            shots: drawn,
            edges: Walls::of(&edges, &Placed::of(&edges)),
            announcer: Some(Announcer::new(art)?),
            talk: Some(Talk::new(art)?),
            journey: Some(Journey::new(art.travel()?)),
            fire: Some(Fire::new(art.fire()?)),
            crown: Affine3A::from_quat(Quat::from_array(art.crown()?.nodes[0].rotation)),
        };
        let mut arena = Arena::new(anatomy, settings);
        arena.hang_the_camera(&art.shaking_camera()?);
        let connection = Connection::open(server, lobby, steam_id, role)?;
        Ok(Self { maps: pack.maps, ..Self::new(connection, role, arena, props) })
    }

    pub fn new(connection: Connection, role: Role, arena: Arena, props: Props) -> Self {
        Self {
            connection,
            role,
            round: Round::default(),
            level: WAITING_ROOM,
            next_level: WAITING_ROOM,
            pending_map: None,
            last_map_change: None,
            spawn_points: Vec::new(),
            places: HashMap::new(),
            players: HashMap::new(),
            props,
            walls: Walls::default(),
            arena,
            own: None,
            maps: Vec::new(),
            noises: Vec::new(),
            shaken_by: Vec2::ZERO,
            map_hums: MapHums::default(),
            king: None,
            counts_down: false,
            left_behind: Vec::new(),
            leaves_a_level: false,
            underway: None,
            own_settings: OwnSettings::default(),
            forgotten: HashSet::new(),
        }
    }

    pub fn forget(&mut self, slot: u8) {
        self.players.remove(&slot);
        self.arena.leave(slot);
        self.forgotten.insert(slot);
    }

    pub fn set_own_settings(&mut self, settings: OwnSettings) {
        self.own_settings = settings;
    }

    pub fn plays(&self) -> bool {
        self.role == Role::Plays
    }

    pub fn change_key(&mut self, key: Key, is_down: bool) {
        let is_heard = !is_down || !self.is_typing();
        if let Some(own) = self.own.as_mut().filter(|_| is_heard) {
            own.keys.change(key, is_down);
        }
    }

    pub fn let_go_of_all_keys(&mut self) {
        if let Some(own) = &mut self.own {
            own.let_go();
        }
    }

    pub fn look_at(&mut self, place: Vec2) {
        if let Some(own) = &mut self.own {
            own.looks_at = place;
        }
    }

    pub fn enter(&mut self, level: u32, scene: &mut Scene) {
        let weapons = self.props.weapons.shown().map(|(model, place)| (model, place, place.translation.into()));
        self.left_behind = weapons.chain(self.props.devices.models_and_roots()).collect();
        self.leaves_a_level = self.level != WAITING_ROOM;
        self.level = level;
        self.props.weapons.lie_on(scene, &mut self.arena);
        self.props.shots.clear();
        self.walls = Walls::of(scene, &Placed::of(scene));
        self.map_hums.enter(scene);
        self.arena.numbers_taken = scene.nodes.iter().filter_map(|node| node.network_index).max().unwrap_or_default();
        self.spawn_points = scene.spawn_points.iter().map(|[_, up, along]| Vec2::new(*up, *along)).collect();
        let nothing = Walls::default();
        let map = self.maps.iter().find(|map| map.scene == level);
        self.arena.enter(&self.walls, if level == WAITING_ROOM { &nothing } else { &self.props.edges }, map);
        let (points, places) = (&self.spawn_points, &self.places);
        self.arena.begin_at(|slot| {
            let place = places.get(&slot).copied().unwrap_or(slot);
            points.get(usize::from(place)).or(points.first()).copied().unwrap_or_default()
        });
        self.players.values_mut().for_each(|player| player.weapon = 0);
    }

    pub fn replay_datagram(&mut self, datagram: &[u8]) -> Result<(), Box<dyn Error>> {
        for event in self.connection.inject(datagram) {
            self.handle(event)?;
        }
        Ok(())
    }

    pub fn receive(&mut self) -> Result<(), Box<dyn Error>> {
        self.receive_with_events().map(|_| ())
    }

    pub fn receive_with_events(&mut self) -> Result<Vec<crate::net::Event>, Box<dyn Error>> {
        let events = self.connection.poll()?;
        for event in &events {
            self.handle(event.clone())?;
        }
        Ok(events)
    }

    fn handle(&mut self, event: News) -> Result<(), Box<dyn Error>> {
        match event {
            News::Refused => return Err("the server has no such lobby".into()),
            News::NoSeat => return Err("the lobby has no free seat".into()),
            News::Joined { slot, scene } => {
                println!("joined as slot {slot}");
                self.own = self.plays().then(|| Own::new(slot, self.own_settings));
                if scene != WAITING_ROOM {
                    self.next_level = scene;
                    self.round.arrive();
                }
            }
            News::PlacesGiven(places) => self.places = places.into_iter().collect(),
            News::MapChanged { scene, winner, round_id } => {
                let change = MapChange { scene, round_id };
                if change.is_duplicate(self.pending_map, self.last_map_change) {
                    return Ok(());
                }
                self.pending_map = Some(change);
                if round_id.is_some() {
                    self.last_map_change = Some(change);
                }
                self.praise(winner);
                self.next_level = scene;
                self.round.leave_the_map();
            }
            News::FightStarts => self.round.call_to_fight(),
            News::PlayerSpawned { slot, waits } => {
                self.forgotten.remove(&slot);
                self.spawn(slot, waits);
            }
            News::PlayerFired { slot, shots } => {
                let weapon = self.players.get(&slot).and_then(held);
                for (weapon, shot) in weapon.into_iter().flat_map(|weapon| shots.iter().map(move |shot| (weapon, shot)))
                {
                    self.arena.fire(slot, weapon, *shot);
                    self.sound(slot, Noise::Shot { weapon });
                }
            }
            News::PlayerMoved { slot, state, sent } => {
                if self.forgotten.contains(&slot) {
                    return Ok(());
                }
                if self.round.has_everyone_in_place() && !self.is_own(slot) {
                    self.arena.hear(slot, &state, sent);
                    self.note(slot, state);
                }
            }
            News::PlayerPushed { slot, push } => self.arena.push(slot, &push),
            News::PlayerHurt { slot, attacker, damage, is_deadly, toward } => {
                if let Some((toward, hip)) = toward.zip(self.arena.hip(slot)).filter(|_| !self.is_own(attacker)) {
                    self.gesture(slot, Gesture::IsPunchedFar { hip, toward });
                    self.sound(slot, Noise::Struck { weapon: None });
                    self.arena.shake_from(slot);
                }
                self.hurt(slot, attacker, damage, is_deadly);
            }
            News::PlayerBlocked { slot } => self.show_a_block(slot),
            News::PlayerFellOut { slot, at, turn } => {
                self.sound(slot, Noise::FellOut);
                self.gesture(slot, Gesture::FallsOut { at, turn });
            }
            News::PlayerTalked { slot, text } => self.talk(slot, &text),
            News::PlayerLeft { slot } => {
                self.players.remove(&slot);
                self.arena.leave(slot);
                self.forgotten.remove(&slot);
            }
            News::ObjectsMoved { objects, platforms, .. } => {
                self.move_on_the_map(objects);
                self.arena.hear_the_platforms(&platforms);
            }
            News::ObjectUpdated(object) => {
                if !self.arena.steer(&object) && !self.props.weapons.follow(&object) {
                    self.move_on_the_map([object]);
                }
            }
            News::MapInfo(info) => self.arena.hear_a_map_info(&info),
            News::PieceBroke(piece) => self.arena.break_a_piece(piece),
            News::ObjectSpawned(spawned) => self.spawn_an_object(&spawned),
            News::SnakeChases { object, slot } => self.arena.let_the_snake_chase(object, slot),
            News::WeaponAppeared { weapon, by } => self.show_a_weapon(&weapon, by),
            News::WeaponTaken { slot, weapon } => {
                let taken = self.props.weapons.take(weapon, &mut self.arena);
                if let Some(weapon) = taken.filter(|_| self.is_own(slot)) {
                    self.arena.arm(slot, weapon);
                }
            }
            News::MapWeapons(weapons) => self.props.weapons.number(&weapons, &mut self.arena),
        }
        Ok(())
    }

    fn talk(&mut self, slot: u8, text: &str) {
        const SHAKE: Vec2 = Vec2::new(0.3, 0.0);
        let Some(talk) = &mut self.props.talk else { return };
        let noise = if talk.say(slot, text) { Noise::TalksOn } else { Noise::Talks };
        self.sound(slot, noise);
        self.arena.shake(SHAKE);
    }

    pub fn press(&mut self, key: KeyCode, letters: Option<&str>) -> io::Result<bool> {
        let Some(slot) = self.own.as_ref().map(|own| own.slot) else { return Ok(false) };
        let Some(typing) = self.props.talk.as_mut().and_then(|talk| talk.press(key, letters)) else { return Ok(false) };
        match typing {
            Typing::Began => {
                self.let_go_of_all_keys();
                self.sound(slot, Noise::StartsTyping);
            }
            Typing::Changed => self.arena.shake_a_little(),
            Typing::GaveUp => self.sound(slot, Noise::StopsTyping),
            Typing::Said(text) => {
                self.connection.say(&text)?;
                self.talk(slot, &text);
            }
        }
        Ok(true)
    }

    pub fn is_typing(&self) -> bool {
        self.props.talk.as_ref().is_some_and(|talk| talk.typed().is_some())
    }

    fn color(&self, slot: u8) -> [f32; 4] {
        self.props.colors[usize::from(slot) % self.props.colors.len()]
    }

    fn praise(&mut self, winner: Option<u8>) {
        self.noises.push(Sounding { by: None, noise: Noise::Won });
        let Some(winner) = winner else { return };
        let color = self.color(winner);
        self.king = Some(winner);
        self.props.announcer.iter_mut().for_each(|announcer| announcer.praise(color));
    }

    fn pass_the_crown(&mut self, dead: u8, killer: Option<u8>) {
        if let Some(killer) = killer.filter(|killer| self.king == Some(dead) && *killer != dead) {
            self.king = Some(killer);
        }
    }

    fn spawn_an_object(&mut self, spawned: &SpawnedObject) {
        let ids = spawned.weapon.zip(spawned.object).map(|(weapon, object)| Ids { weapon, object });
        if let Some(weapon) = self.arena.weapon_in(spawned.spawnable) {
            let appears = Appears::Falling { as_present: false };
            self.props.weapons.add(&NewWeapon { ids, weapon, at: spawned.at, appears }, None, &mut self.arena);
        } else {
            self.arena.spawn(spawned);
        }
    }

    fn show_a_weapon(&mut self, weapon: &NewWeapon, by: Option<u8>) {
        if let (Appears::Thrown { .. }, Some(slot)) = (weapon.appears, by) {
            self.sound(slot, Noise::Thrown);
            self.arena.throw(slot);
        }
        let was_seen = matches!(weapon.appears, Appears::PutAway { .. }) && by.is_some_and(|slot| self.is_own(slot));
        if !was_seen {
            let by = by.and_then(|slot| self.arena.fighter_of(slot));
            self.props.weapons.add(weapon, by, &mut self.arena);
        }
    }

    fn gesture(&mut self, slot: u8, gesture: Gesture) {
        let color = self.color(slot);
        self.props.gestures.show(slot, color, gesture);
    }

    fn sound(&mut self, slot: u8, noise: Noise) {
        self.noises.push(Sounding { by: Some(slot), noise });
    }

    fn sound_of(&self, slot: u8, event: &Event) -> Option<Noise> {
        Some(match event {
            Event::Jumped { .. } => Noise::Jumped,
            Event::Landed(_) => Noise::Landed,
            Event::Stepped => Noise::Stepped { strength: self.arena.fighter(slot)?.input.movement[0].abs() },
            Event::Swung(_) => Noise::Swung,
            Event::Struck { with: Piece::Limb(_) } => Noise::Struck { weapon: None },
            Event::Struck { with: Piece::Weapon } => Noise::Struck { weapon: Some(self.arena.held(slot)?.0) },
            Event::Clashed { with: Piece::Limb(_), .. } => Noise::Parried,
            Event::BlockStarted => Noise::BlockStarted,
            Event::FellOut { .. } => Noise::FellOut,
            Event::Died => Noise::Died,
            _ => return None,
        })
    }

    fn show_a_block(&mut self, slot: u8) {
        self.sound(slot, Noise::Blocked);
        if let Some((hip, toward)) = self.arena.hip(slot).zip(self.arena.aim(slot)) {
            self.gesture(slot, Gesture::Blocks { hip, toward });
        }
    }

    fn show_what_they_do(&mut self, events: &[(u8, Event)]) {
        for (slot, event) in events {
            if let Some(noise) = self.sound_of(*slot, event) {
                self.sound(*slot, noise);
            }
            match event {
                Event::Blocked { target, .. } | Event::Deflected { target } => {
                    self.arena.slot_of(*target).into_iter().for_each(|slot| self.show_a_block(slot));
                }
                Event::SawHit { at, normal } => {
                    self.arena.saw_hit(*slot, Vec3::from_array(at.to_array()), Vec3::from_array(normal.to_array()));
                }
                Event::Died => {
                    let killer = self.own.as_ref().filter(|own| own.slot == *slot).and_then(|own| own.killer);
                    self.pass_the_crown(*slot, killer);
                }
                _ => {
                    if let Some((slot, gesture)) = self.arena.gesture(*slot, event) {
                        self.gesture(slot, gesture);
                    }
                }
            }
        }
    }

    fn is_own(&self, slot: u8) -> bool {
        self.own.as_ref().is_some_and(|own| own.slot == slot)
    }

    fn note(&mut self, slot: u8, state: PlayerState) {
        let (before, now) = (self.players.insert(slot, state).as_ref().and_then(held), held(&state));
        if before != now {
            let noises = [before.map(|weapon| Noise::PutAway { weapon }), now.map(|weapon| Noise::Drawn { weapon })];
            noises.into_iter().flatten().for_each(|noise| self.sound(slot, noise));
        }
    }

    fn spawn(&mut self, slot: u8, waits: bool) {
        let Some(own) = self.own.as_mut().filter(|own| own.slot == slot && !own.has_spawned) else { return };
        own.has_spawned = true;
        let place = match (waits, self.level) {
            (true, _) => THE_DEAD_WAIT_AT,
            (false, WAITING_ROOM) => Vec2::ZERO,
            (false, _) => LATE_COMERS_WAIT_AT,
        };
        self.arena.play(slot, place);
        self.players.insert(slot, PlayerState::default());
        if waits {
            self.arena.start_dead(slot);
        }
    }

    fn hurt(&mut self, slot: u8, attacker: u8, damage: f32, is_deadly: bool) {
        if is_deadly {
            if let Some(own) = self.own.as_mut().filter(|own| own.slot == slot) {
                own.killer = Some(attacker);
            }
            self.pass_the_crown(slot, Some(attacker));
            self.arena.kill(slot);
        } else if !self.is_own(attacker) {
            self.arena.hurt(slot, damage);
        }
    }

    pub fn step(&mut self, seconds: f32) -> Result<Option<MapTurn>, Box<dyn Error>> {
        let cue = self.round.pass(seconds);
        if cue == Some(Cue::BeReady) {
            let round_id = self.pending_map.and_then(|change| change.round_id);
            self.connection.map_is_loaded_with_round(self.level, round_id)?;
            if self.pending_map.is_some_and(|change| change.scene == self.level) {
                self.pending_map = None;
            }
        }
        let pace = self.round.pace();
        self.arena.let_them_fight(self.round.is_fight_on());
        if let Some(own) = &mut self.own {
            self.arena.plays_here(own.slot);
            let input = own.act(&mut self.arena);
            self.connection.player_input(own.slot, input)?;
        }
        if !self.round.holds_everyone() {
            self.arena.step(seconds, pace);
        }
        for piece in self.arena.take_broken_pieces() {
            self.connection.break_a_piece(piece)?;
        }
        for sound in self.arena.take_sounds_of_the_map() {
            let noise = match sound {
                MapSound::GhostPlatform => Noise::GhostPlatform,
                MapSound::BreakingIce => Noise::BreakingIce,
            };
            self.noises.push(Sounding { by: None, noise });
        }
        let events = self.arena.take_events();
        self.show_what_they_do(&events);
        if let Some(own) = &mut self.own {
            for (slot, event) in &events {
                if *slot != own.slot {
                    continue;
                }
                own.pass_on(event, &mut self.arena, &self.connection)?;
                match event {
                    Event::Reached { loose, .. } => {
                        if let Some(number) = self.props.weapons.number_of(*loose) {
                            self.connection.pick_up(number)?;
                        }
                    }
                    Event::Shot { weapon, .. } => {
                        let noise = Noise::Shot { weapon: *weapon as u8 };
                        self.noises.push(Sounding { by: Some(*slot), noise });
                    }
                    Event::ThrewAway { weapon, at, degrees } => {
                        let appears = Appears::PutAway { degrees: Vec2::from(*degrees) };
                        let at = Vec2::new(at.y, at.z);
                        let away = NewWeapon { ids: None, weapon: *weapon as u8, at, appears };
                        self.props.weapons.add(&away, None, &mut self.arena);
                    }
                    _ => {}
                }
            }
            if self.round.has_everyone_in_place()
                && let Some(state) = own.tell(seconds, &mut self.arena, &self.connection)?
            {
                self.players.insert(own.slot, state);
            }
        }
        self.props.weapons.step(seconds * pace, &mut self.arena);
        let looks = self.arena.map_looks();
        self.map_hums.set_looks(&looks);
        self.map_hums.step(seconds * pace);
        self.show_the_shots(seconds * pace)?;
        for slot in self.players.keys() {
            let color = self.props.colors[usize::from(*slot) % self.props.colors.len()];
            self.props.gestures.melt(*slot, color, self.arena.beam_end(*slot));
        }
        self.props.gestures.step(seconds * pace);
        self.shaken_by = self.arena.shaken_by();
        self.noises.extend(self.props.shots.take_noises());
        self.announce(seconds);
        self.travel(cue);
        Ok(match cue {
            Some(Cue::EnterMap) => Some(MapTurn::Load(self.next_level)),
            Some(Cue::MapComes) => Some(MapTurn::Show),
            _ => None,
        })
    }

    fn announce(&mut self, seconds: f32) {
        const PATIENCE: f32 = 1.5;
        let starts_to_count = self.round.counts_down() && !self.counts_down;
        self.counts_down = self.round.counts_down();
        let pace = self.round.pace();
        let Some(announcer) = &mut self.props.announcer else { return };
        if starts_to_count {
            announcer.count_down();
        }
        announcer.tell_someone_loads(self.round.waits_since().is_some_and(|since| since > PATIENCE));
        announcer.follow_the_names(seconds, |slot| self.arena.torso(slot));
        announcer.show_what_is_typed(self.props.talk.as_ref().and_then(Talk::typed), seconds);
        announcer.step(seconds, seconds * pace);
        if let Some(talk) = &mut self.props.talk {
            talk.step(seconds, seconds * pace, |slot| self.arena.head(slot));
        }
    }

    fn travel(&mut self, cue: Option<Cue>) {
        if cue == Some(Cue::EnterMap)
            && let Some(announcer) = &mut self.props.announcer
        {
            announcer.stop_praising();
            announcer.show_the_names();
        }
        let since = self.round.travels_since().filter(|_| cue != Some(Cue::EnterMap));
        let journey = self.props.journey.as_ref().zip(since);
        self.underway = journey.map(|(journey, since)| journey.after(since, self.leaves_a_level));
        self.arena.let_them_fly(self.underway.map_or(1.0, |underway| underway.players));
        if cue == Some(Cue::MapComes) {
            self.map_hums.arrive();
        }
        if self.round.has_everyone_in_place() {
            self.left_behind.clear();
        }
    }

    pub fn map_slid_to(&self) -> Option<Vec3> {
        self.underway.map_or(Some(Vec3::ZERO), |underway| underway.map)
    }

    pub fn is_fight_on(&self) -> bool {
        self.round.is_fight_on()
    }

    pub fn pace(&self) -> f32 {
        self.round.pace()
    }

    fn show_the_shots(&mut self, seconds: f32) -> io::Result<()> {
        let bursts = self.arena.take_bursts();
        let own = self.own.as_ref().and_then(|own| self.arena.fighter_of(own.slot));
        let volleys = self.arena.volleys();
        let is_own =
            |id: u64| volleys.iter().any(|volley| volley.id == id && volley.shooter.is_some() && volley.shooter == own);
        for burst in bursts.iter().filter(|burst| is_own(burst.volley)) {
            let index = burst.struck.and_then(|shape| self.arena.index_of_what_has(shape));
            if let (Some(index), Some(force)) = (index, burst.force_added) {
                self.connection.push_a_thing(index, Vec2::new(force.y, force.z))?;
            }
        }
        self.props.shots.follow(volleys, &bursts, seconds);
        let lit = self.arena.take_lit();
        let made = self.arena.made();
        let hands = self.arena.in_hands();
        let things: Vec<_> = made.into_iter().chain(hands).collect();
        self.props.devices.follow(&things, &lit, seconds);
        let is_new = self.props.devices.take_new_fire();
        if let Some(fire) = &mut self.props.fire {
            if is_new {
                fire.feed();
            }
            fire.step(seconds);
        }
        Ok(())
    }

    pub fn hums(&self) -> Vec<Hum> {
        let Props { shots, devices, fire, .. } = &self.props;
        shots.hums().chain(devices.hums()).chain(self.map_hums.hums()).chain(fire.iter().map(Fire::hum)).collect()
    }

    pub fn take_noises(&mut self) -> Vec<Sounding> {
        std::mem::take(&mut self.noises)
    }

    pub fn places_on_the_map(&self) -> MapNow {
        MapNow { places: self.arena.map_places(), looks: self.arena.map_looks() }
    }

    fn move_on_the_map(&mut self, objects: impl IntoIterator<Item = MovedObject>) {
        if self.level == self.next_level {
            self.arena.move_objects(objects);
        }
    }

    pub fn follow(&mut self, world: &[Affine3A]) {
        self.map_hums.follow(world);
        self.walls.follow(world);
        self.arena.follow(&self.walls);
    }

    fn shrinking(&self) -> impl Iterator<Item = (Model, Affine3A)> {
        let size = self.underway.map_or(0.0, |underway| underway.size_of_things);
        let left = self.left_behind.iter().filter(move |_| size > 0.0);
        left.map(move |(model, place, root)| {
            let shrunk = Affine3A::from_translation(*root) * Affine3A::from_scale(Vec3::splat(size));
            (*model, shrunk * Affine3A::from_translation(-*root) * *place)
        })
    }

    fn crown(&self) -> Option<(Model, Affine3A)> {
        let head = self.arena.head(self.king?)?;
        Some((Model::Crown, Affine3A { translation: head.into(), ..self.props.crown }))
    }

    pub fn loose(&self) -> Loose<'_> {
        let Props { shots, devices, gestures, announcer, talk, .. } = &self.props;
        let texts = announcer.iter().flat_map(Announcer::sheets).chain(talk.iter().flat_map(Talk::sheets));
        let things = self.props.weapons.shown().chain(shots.models()).chain(devices.models());
        Loose {
            models: things.chain(self.shrinking()).chain(self.crown()).collect(),
            emitters: shots.emitters().chain(devices.emitters()).chain(gestures.emitters()).collect(),
            ribbons: shots.ribbons().chain(devices.ribbons()).collect(),
            sheets: texts.collect(),
            menu: Vec::new(),
        }
    }

    pub fn torsos(&self) -> Vec<Vec3> {
        self.players.keys().filter_map(|slot| self.arena.torso(*slot)).collect()
    }

    pub fn players_shown(&self) -> Vec<Player> {
        let shown = self
            .players
            .keys()
            .filter_map(|slot| Some(Player { limbs: self.arena.limbs(*slot)?, color: self.color(*slot) }));
        shown.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::MapChange;

    #[test]
    fn delayed_map_changes_are_ignored_but_a_new_round_is_not() {
        let first = MapChange { scene: 6, round_id: Some(1) };
        let duplicate = MapChange { scene: 6, round_id: Some(1) };
        assert!(duplicate.is_duplicate(None, Some(first)));
        let restart = MapChange { scene: 6, round_id: Some(2) };
        assert!(!restart.is_duplicate(Some(first), Some(first)));
        let stale = MapChange { scene: 7, round_id: Some(1) };
        assert!(stale.is_duplicate(None, Some(restart)));
        let legacy = MapChange { scene: 6, round_id: None };
        assert!(!legacy.is_duplicate(None, Some(first)));
        assert!(legacy.is_duplicate(Some(legacy), None));
    }
}
