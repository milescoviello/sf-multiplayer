use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::io;
use std::net::SocketAddr;
use std::path::Path;

use glam::{Affine3A, Vec2, Vec3};
use sf_characters::Event;
use sf_game::OptionsHolder;
use sf_maps::GameMap;
use sf_maps::draw::{Art, Scene};
use sf_world::GameFiles;
use winit::keyboard::KeyCode;

use crate::arena::Arena;
use crate::gestures::Gesture;
use crate::hums::MapHums;
use crate::journey::Underway;
use crate::keys::Key;
use crate::net::{Connection, Event as News, MovedObject, PlayerState, Role, SpawnedObject};
use crate::noises::{Hum, Noise, Sounding};
use crate::own::{Own, OwnSettings};
use crate::painter::{Loose, MapNow};
use crate::place::Placed;
use crate::render::Player;
use crate::round::{Cue, Round};
use crate::show::{Played, Props, Show};
use crate::talk::{Talk, Typing};
use crate::walls::Walls;
use crate::weapons::{Appears, Ids, Model, NewWeapon};

const WAITING_ROOM: u32 = 0;
const LATE_COMERS_WAIT_AT: Vec2 = Vec2::new(12.0, 0.0);
const THE_DEAD_WAIT_AT: Vec2 = Vec2::new(-100.0, 0.0);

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
    wins: [u32; 4],
    pub show: Show,
    walls: Walls,
    pub arena: Arena,
    pub own: Option<Own>,
    maps: Vec<GameMap>,
    map_hums: MapHums,
    counts_down: bool,
    left_behind: Vec<(Model, Affine3A, Vec3)>,
    leaves_a_level: bool,
    leave_in_frames: u8,
    underway: Option<Underway>,
    own_settings: OwnSettings,
    options: OptionsHolder,
    forgotten: HashSet<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapTurn {
    Load(u32),
    Leave,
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

fn add_win(wins: &mut [u32; 4], winner: Option<u8>) {
    if let Some(winner) = winner.filter(|winner| (*winner as usize) < wins.len()) {
        wins[winner as usize] += 1;
    }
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
        let props = Props::of(art)?;
        let mut arena = Arena::new(anatomy, pack.physics.clone());
        arena.start = pack.start;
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
            wins: [0; 4],
            show: Show::new(props),
            walls: Walls::default(),
            arena,
            own: None,
            maps: Vec::new(),
            map_hums: MapHums::default(),
            counts_down: false,
            left_behind: Vec::new(),
            leaves_a_level: false,
            leave_in_frames: 0,
            underway: None,
            own_settings: OwnSettings::default(),
            options: OptionsHolder::default(),
            forgotten: HashSet::new(),
        }
    }

    pub fn forget(&mut self, slot: u8) {
        self.players.remove(&slot);
        self.arena.leave(slot);
        self.forgotten.insert(slot);
        self.refresh_win_counter();
    }

    pub fn set_own_settings(&mut self, settings: OwnSettings) {
        self.own_settings = settings;
    }

    pub fn plays(&self) -> bool {
        self.role == Role::Plays
    }

    pub fn win_counts(&self) -> [Option<u32>; 4] {
        std::array::from_fn(|index| self.players.contains_key(&(index as u8)).then_some(self.wins[index]))
    }

    fn refresh_win_counter(&mut self) {
        let wins = self.win_counts();
        if let Some(announcer) = &mut self.show.props.announcer {
            announcer.increment_win_counter(wins);
        }
    }

    pub fn change_key(&mut self, key: Key, is_down: bool) {
        let is_heard = !is_down || !self.is_typing();
        if let Some(own) = self.own.as_mut().filter(|_| is_heard) {
            own.hands.keys.change(key, is_down);
        }
    }

    pub fn let_go_of_all_keys(&mut self) {
        if let Some(own) = &mut self.own {
            own.hands.let_go();
        }
    }

    pub fn look_at(&mut self, place: Vec2) {
        if let Some(own) = &mut self.own {
            own.hands.looks_at = place;
        }
    }

    pub fn enter(&mut self, level: u32, scene: &mut Scene) {
        let weapons = self.show.props.weapons.shown().map(|(model, place)| (model, place, place.translation.into()));
        self.left_behind = weapons.chain(self.show.props.devices.models_and_roots()).collect();
        self.leaves_a_level = self.level != WAITING_ROOM;
        self.level = level;
        self.show.props.weapons.lie_on(scene, &mut self.arena);
        self.show.props.shots.clear();
        self.walls = Walls::of(scene, &Placed::of(scene));
        self.map_hums.enter(scene);
        self.arena.numbers_taken = scene.nodes.iter().filter_map(|node| node.network_index).max().unwrap_or_default();
        self.spawn_points = scene.spawn_points.iter().map(|[_, up, along]| Vec2::new(*up, *along)).collect();
        let map = self.maps.iter().find(|map| map.scene == level);
        self.arena.enter(&self.walls, map, level != WAITING_ROOM);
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
                add_win(&mut self.wins, winner);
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
                    self.show.sound(slot, Noise::Shot { weapon });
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
                if let Some((toward, hip)) = toward.zip(self.arena.fight().hip(slot)).filter(|_| !self.is_own(attacker))
                {
                    self.show.gesture(slot, Gesture::IsPunchedFar { hip, toward });
                    self.show.sound(slot, Noise::Struck { weapon: None });
                    self.arena.shake_from(slot);
                }
                self.hurt(slot, attacker, damage, is_deadly);
            }
            News::PlayerBlocked { slot } => self.show.block(&self.arena.fight(), slot),
            News::PlayerFellOut { slot, at, turn } => {
                self.show.sound(slot, Noise::FellOut);
                self.show.gesture(slot, Gesture::FallsOut { at, turn });
            }
            News::PlayerTalked { slot, text } => self.talk(slot, &text),
            News::PlayerLeft { slot } => {
                self.players.remove(&slot);
                self.arena.leave(slot);
                self.forgotten.remove(&slot);
                self.refresh_win_counter();
            }
            News::ObjectsMoved { objects, platforms, .. } => {
                self.move_on_the_map(objects);
                self.arena.hear_the_platforms(&platforms);
            }
            News::ObjectUpdated(object) => {
                if !self.arena.steer(&object) && !self.show.props.weapons.follow(&object) {
                    self.move_on_the_map([object]);
                }
            }
            News::OptionsChanged(data) => self.options_changed(data)?,
            News::MapInfo(info) => self.arena.hear_a_map_info(&info),
            News::PieceBroke(piece) => self.arena.break_a_piece(piece),
            News::ObjectSpawned(spawned) => self.spawn_an_object(&spawned),
            News::SnakeChases { object, slot } => self.arena.let_the_snake_chase(object, slot),
            News::WeaponAppeared { weapon, by } => self.show_a_weapon(&weapon, by),
            News::WeaponTaken { slot, weapon } => {
                let taken = self.show.props.weapons.take(weapon, &mut self.arena);
                if let Some(weapon) = taken.filter(|_| self.is_own(slot)) {
                    self.arena.arm(slot, weapon);
                }
            }
            News::MapWeapons(weapons) => self.show.props.weapons.number(&weapons, &mut self.arena),
        }
        Ok(())
    }

    fn options_changed(&mut self, data: [u8; 4]) -> Result<(), Box<dyn Error>> {
        self.options.network_options_changed(&data).map_err(|error| -> Box<dyn Error> { error.into() })?;
        self.apply_health_options();
        Ok(())
    }

    fn apply_health_options(&mut self) {
        for fighter in &mut self.arena.brawl.fighters {
            fighter.health_options = self.options.health;
        }
    }

    fn talk(&mut self, slot: u8, text: &str) {
        const SHAKE: Vec2 = Vec2::new(0.3, 0.0);
        let Some(talk) = &mut self.show.props.talk else { return };
        let noise = if talk.say(slot, text) { Noise::TalksOn } else { Noise::Talks };
        self.show.sound(slot, noise);
        self.arena.shake(SHAKE);
    }

    pub fn press(&mut self, key: KeyCode, letters: Option<&str>) -> io::Result<bool> {
        let Some(slot) = self.own.as_ref().map(|own| own.slot) else { return Ok(false) };
        let Some(typing) = self.show.props.talk.as_mut().and_then(|talk| talk.press(key, letters)) else {
            return Ok(false);
        };
        match typing {
            Typing::Began => {
                self.let_go_of_all_keys();
                self.show.sound(slot, Noise::StartsTyping);
            }
            Typing::Changed => self.arena.shake_a_little(),
            Typing::GaveUp => self.show.sound(slot, Noise::StopsTyping),
            Typing::Said(text) => {
                self.connection.say(&text)?;
                self.talk(slot, &text);
            }
        }
        Ok(true)
    }

    pub fn is_typing(&self) -> bool {
        self.show.props.talk.as_ref().is_some_and(|talk| talk.typed().is_some())
    }

    fn praise(&mut self, winner: Option<u8>) {
        self.show.make(Sounding { by: None, noise: Noise::Won { choice: None } });
        let Some(winner) = winner else { return };
        let color = self.show.color(winner);
        self.show.king = Some(winner);
        if let Some(announcer) = &mut self.show.props.announcer {
            announcer.praise(Some(color), None);
        }
        self.refresh_win_counter();
    }

    fn pass_the_crown(&mut self, dead: u8, killer: Option<u8>) {
        if let Some(killer) = killer.filter(|killer| self.show.king == Some(dead) && *killer != dead) {
            self.show.king = Some(killer);
        }
    }

    fn spawn_an_object(&mut self, spawned: &SpawnedObject) {
        let ids = spawned.weapon.zip(spawned.object).map(|(weapon, object)| Ids { weapon, object });
        if let Some(weapon) = self.arena.weapon_in(spawned.spawnable) {
            let appears = Appears::Falling { as_present: false };
            self.show.props.weapons.add(&NewWeapon { ids, weapon, at: spawned.at, appears }, None, &mut self.arena);
        } else {
            self.arena.spawn(spawned);
        }
    }

    fn show_a_weapon(&mut self, weapon: &NewWeapon, by: Option<u8>) {
        if let (Appears::Thrown { .. }, Some(slot)) = (weapon.appears, by) {
            self.show.sound(slot, Noise::Thrown);
            self.arena.throw(slot);
        }
        let was_seen = matches!(weapon.appears, Appears::PutAway { .. }) && by.is_some_and(|slot| self.is_own(slot));
        if !was_seen {
            let by = by.and_then(|slot| self.arena.fighter_of(slot));
            self.show.props.weapons.add(weapon, by, &mut self.arena);
        }
    }

    fn show_what_they_do(&mut self, events: &[(u8, Event)]) {
        let fight = self.arena.fight();
        for (slot, event) in events {
            self.show.tell(&fight, *slot, event);
        }
        let killer = self.own.as_ref().and_then(|own| own.killer);
        for (slot, _) in events.iter().filter(|(_, event)| *event == Event::Died) {
            self.pass_the_crown(*slot, killer.filter(|_| self.is_own(*slot)));
        }
    }

    fn is_own(&self, slot: u8) -> bool {
        self.own.as_ref().is_some_and(|own| own.slot == slot)
    }

    fn note(&mut self, slot: u8, state: PlayerState) {
        let (before, now) = (self.players.insert(slot, state).as_ref().and_then(held), held(&state));
        if before != now {
            let noises = [before.map(|weapon| Noise::PutAway { weapon }), now.map(|weapon| Noise::Drawn { weapon })];
            noises.into_iter().flatten().for_each(|noise| self.show.sound(slot, noise));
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
        self.apply_health_options();
        self.players.insert(slot, PlayerState::default());
        if waits {
            self.arena.start_dead(slot);
        }
        self.refresh_win_counter();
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
        self.show.end_of_frame();
        let cue = self.round.pass(seconds);
        if cue == Some(Cue::BeReady) {
            let round_id = self.pending_map.and_then(|change| change.round_id);
            self.connection.map_is_loaded_with_round(self.level, round_id)?;
            if self.pending_map.is_some_and(|change| change.scene == self.level) {
                self.pending_map = None;
            }
        }
        let pace = self.round.pace();
        self.arena.let_them_fight(self.round.is_fight_on(), self.is_typing());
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
            self.show.make(Sounding { by: None, noise: sound.into() });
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
                        if let Some(number) = self.show.props.weapons.number_of(*loose) {
                            self.connection.pick_up(number)?;
                        }
                    }
                    Event::Shot { weapon, .. } => {
                        let noise = Noise::Shot { weapon: *weapon as u8 };
                        self.show.make(Sounding { by: Some(*slot), noise });
                    }
                    Event::ThrewAway { weapon, at, degrees } => {
                        let appears = Appears::PutAway { degrees: Vec2::from(*degrees) };
                        let at = Vec2::new(at.y, at.z);
                        let away = NewWeapon { ids: None, weapon: *weapon as u8, at, appears };
                        self.show.props.weapons.add(&away, None, &mut self.arena);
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
        self.show.props.weapons.step(seconds * pace, &mut self.arena);
        let looks = self.arena.map_looks();
        self.map_hums.set_looks(&looks);
        self.map_hums.step(seconds * pace);
        self.show_the_shots(seconds * pace)?;
        self.announce(seconds);
        self.travel(cue);
        if cue == Some(Cue::EnterMap) {
            self.leave_in_frames = 2;
        } else if cue == Some(Cue::MapComes) {
            self.leave_in_frames = 0;
        }
        let turn = match cue {
            Some(Cue::EnterMap) => Some(MapTurn::Load(self.next_level)),
            Some(Cue::MapComes) => Some(MapTurn::Show),
            _ => None,
        };
        if turn.is_some() || self.leave_in_frames == 0 {
            return Ok(turn);
        }
        self.leave_in_frames -= 1;
        if self.leave_in_frames != 0 {
            return Ok(None);
        }
        self.assign_map_info();
        Ok(Some(MapTurn::Leave))
    }

    fn announce(&mut self, seconds: f32) {
        const PATIENCE: f32 = 1.5;
        let starts_to_count = self.round.counts_down() && !self.counts_down;
        self.counts_down = self.round.counts_down();
        let pace = self.round.pace();
        let fight = self.arena.fight();
        let Some(announcer) = &mut self.show.props.announcer else { return };
        if starts_to_count {
            announcer.hide_map_info();
            announcer.count_down();
        }
        announcer.tell_someone_loads(self.round.waits_since().is_some_and(|since| since > PATIENCE));
        announcer.follow_the_names(seconds, |slot| fight.torso(slot));
        announcer.show_what_is_typed(self.show.props.talk.as_ref().and_then(Talk::typed), seconds);
        announcer.step_map_info(seconds);
        announcer.step(seconds, seconds * pace);
        if let Some(talk) = &mut self.show.props.talk {
            talk.step(seconds, seconds * pace, |slot| fight.head(slot));
        }
    }

    fn assign_map_info(&mut self) {
        let Some(map) = self.maps.iter().find(|map| map.scene == self.next_level && map.source.is_none()) else {
            return;
        };
        let name = map.name.clone();
        if let Some(announcer) = &mut self.show.props.announcer {
            announcer.assign_new_map(&name, "Landfall");
        }
    }

    fn travel(&mut self, cue: Option<Cue>) {
        if cue == Some(Cue::EnterMap)
            && let Some(announcer) = &mut self.show.props.announcer
        {
            announcer.stop_praising();
            announcer.show_the_names();
        }
        let since = self.round.travels_since().filter(|_| cue != Some(Cue::EnterMap));
        let journey = self.show.props.journey.as_ref().zip(since);
        self.underway = journey.map(|(journey, since)| journey.after(since, self.leaves_a_level));
        self.arena.let_them_fly(self.underway.map_or(1.0, |underway| underway.players));
        if cue == Some(Cue::MapComes) {
            self.map_hums.arrive();
        }
        if self.round.has_everyone_in_place() {
            self.left_behind.clear();
        }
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
        let lit = self.arena.take_lit();
        let fight = self.arena.fight();
        self.show.follow(&fight, &bursts, &lit, seconds);
        self.show.crown(&fight, self.show.king);
        Ok(())
    }

    fn move_on_the_map(&mut self, objects: impl IntoIterator<Item = MovedObject>) {
        if self.level == self.next_level {
            self.arena.move_objects(objects);
        }
    }

    fn shrinking(&self) -> impl Iterator<Item = (Model, Affine3A)> {
        let size = self.underway.map_or(0.0, |underway| underway.size_of_things);
        let left = self.left_behind.iter().filter(move |_| size > 0.0);
        left.map(move |(model, place, root)| {
            let shrunk = Affine3A::from_translation(*root) * Affine3A::from_scale(Vec3::splat(size));
            (*model, shrunk * Affine3A::from_translation(-*root) * *place)
        })
    }
}

impl Played for Online {
    fn maps(&self) -> [Option<MapNow>; 2] {
        let map = MapNow { places: self.arena.map_places(), looks: self.arena.map_looks() };
        [None, Some(map).filter(|map| !map.is_empty())]
    }

    fn map_slid_to(&self) -> Option<Vec3> {
        self.underway.map_or(Some(Vec3::ZERO), |underway| underway.map)
    }

    fn follow(&mut self, world: &[Affine3A]) {
        self.map_hums.follow(world);
        self.walls.follow(world);
        self.arena.follow(&self.walls);
    }

    fn take_noises(&mut self) -> Vec<Sounding> {
        self.show.take_noises()
    }

    fn hums(&self) -> Vec<Hum> {
        self.show.hums().chain(self.map_hums.hums()).collect()
    }

    fn shaken_by(&self) -> Vec2 {
        self.arena.fight().shaken_by()
    }

    fn loose(&self) -> Loose<'_> {
        self.show.loose(self.show.props.weapons.shown().chain(self.shrinking()))
    }

    fn players_shown(&self) -> Vec<Player> {
        self.show.players(&self.arena.fight())
    }
}

#[cfg(test)]
mod tests {
    use super::{MapChange, add_win};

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

    #[test]
    fn winner_events_increment_only_valid_slots() {
        let mut wins = [0; 4];
        add_win(&mut wins, Some(2));
        add_win(&mut wins, Some(2));
        add_win(&mut wins, Some(4));
        add_win(&mut wins, None);
        assert_eq!(wins, [0, 0, 2, 0]);
    }
}
