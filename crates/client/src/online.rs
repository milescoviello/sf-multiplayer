use std::error::Error;
use std::io;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use glam::Vec2;
use sf_characters::{DamageType, Event, PickedUp, SetMovementAbility};
use sf_game::{Happening, MapWrapper};
use sf_maps::draw::Art;
use sf_stage::Frame;
use sf_world::GameFiles;
use winit::keyboard::KeyCode;

use crate::arena::Arena;
use crate::fight::flat;
use crate::gestures::Gesture;
use crate::keys::Key;
use crate::match_view::{MapTurn, MatchView};
use crate::net::{Blow, Connection, Event as News, Role, SpawnedObject};
use crate::noises::Noise;
use crate::own::{Own, OwnSettings};
use crate::show::Props;
use crate::talk::{Talk, Typing};
use crate::weapons::{Appears, Ids, NewWeapon, Weapons};

pub struct Online {
    connection: Connection,
    role: Role,
    pending_map: Option<MapChange>,
    last_map_change: Option<MapChange>,
    is_ready: bool,
    is_called: bool,
    pub view: MatchView,
    pub arena: Arena,
    weapons: Weapons,
    pub own: Option<Own>,
    own_settings: OwnSettings,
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

impl Online {
    pub fn open(
        art: &mut Art,
        game_data: &Path,
        (server, lobby): (SocketAddr, &str),
        steam_id: u64,
        role: Role,
    ) -> Result<Self, Box<dyn Error>> {
        let arena = Arena::new(Arc::new(GameFiles::read(game_data)?))?;
        let props = Props::of(art)?;
        Ok(Self::new(Connection::open(server, lobby, steam_id, role)?, role, arena, props))
    }

    pub fn new(connection: Connection, role: Role, arena: Arena, props: Props) -> Self {
        Self {
            connection,
            role,
            pending_map: None,
            last_map_change: None,
            is_ready: false,
            is_called: false,
            view: MatchView::new(props, &arena.game),
            arena,
            weapons: Weapons::default(),
            own: None,
            own_settings: OwnSettings::default(),
        }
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
            own.hands.point_at(place);
        }
    }

    pub fn note_where_the_mouse_is(&mut self, is_over_the_window: bool) {
        self.arena.game.mouse_is_over_the_window = is_over_the_window;
    }

    pub fn move_the_mouse(&mut self, pixels: Vec2) {
        if let Some(own) = &mut self.own {
            own.hands.move_the_mouse(pixels);
        }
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
            News::Joined { slot, scene, others } => self.join(slot, scene, &others),
            News::PlacesGiven(places) => {
                let places = places.into_iter().map(|(slot, place)| (usize::from(slot), usize::from(place)));
                self.arena.game.multiplayer_manager.places = places.collect();
            }
            News::MapChanged { scene, winner, round_id } => {
                let change = MapChange { scene, round_id };
                if change.is_duplicate(self.pending_map, self.last_map_change) {
                    return Ok(());
                }
                self.pending_map = Some(change);
                if round_id.is_some() {
                    self.last_map_change = Some(change);
                }
                (self.is_ready, self.is_called) = (false, false);
                self.weapons.forget_all();
                self.arena.forget_the_numbers();
                self.arena.game.on_map_changed(MapWrapper::of_scene(scene), winner.map(usize::from));
            }
            News::FightStarts => self.start_the_match(),
            News::PlayerSpawned { slot, waits } => self.spawn(slot, waits),
            News::PlayerFired { slot, weapon, shots } => {
                if !self.arena.listens(slot) {
                    return Ok(());
                }
                for shot in shots {
                    self.arena.fire(slot, weapon, shot);
                    self.view.show.sound(slot, Noise::Shot { weapon });
                }
            }
            News::PlayerMoved { slot, state, .. } => {
                if self.is_own(slot) {
                    return Ok(());
                }
                if self.arena.fighter_of(slot).is_none() {
                    self.arena.game.spawn_player_dummy(usize::from(slot));
                }
                self.arena.hear(slot, &state);
            }
            News::PlayerPushed { slot, push } => self.arena.push(slot, &push),
            News::PlayerHurt { slot, attacker, damage, toward, dmg_type } => {
                self.hurt(slot, attacker, damage, (toward, dmg_type));
            }
            News::PlayerBlocked { slot } => {
                self.view.show.sound(slot, Noise::Blocked);
                self.view.show.block(&self.arena.fight(), slot);
            }
            News::PlayerFellOut { slot, at, turn } => {
                if let Some(fighter) = self.arena.fighter_of(slot) {
                    self.arena.game.brawl.fighters[fighter].stats.falls += 1;
                }
                self.view.show.sound(slot, Noise::FellOut);
                self.view.show.gesture(slot, Gesture::FallsOut { at, turn });
            }
            News::PlayerTalked { slot, text } => self.talk(slot, &text),
            News::PlayerLeft { slot } => self.arena.game.remove_client(usize::from(slot)),
            News::ObjectsMoved { objects, platforms, .. } => {
                let game = &mut self.arena.game;
                for object in objects {
                    game.on_object_moved(object.index, object.position, object.up);
                }
                for platform in platforms {
                    game.on_map_data_recieved(platform.key, &platform.state);
                }
            }
            News::ObjectUpdated(object) => {
                if !self.arena.steer(&object) && !self.weapons.follow(&object, &self.arena) {
                    self.arena.game.on_object_moved(object.index, object.position, object.up);
                }
            }
            News::OptionsChanged(data) => self.options_changed(data)?,
            News::MapInfo(info) => self.arena.game.on_map_info_recieved(&info),
            News::PieceBroke(piece) => self.arena.break_a_piece(piece),
            News::ObjectSpawned(spawned) => self.spawn_an_object(&spawned),
            News::SnakeChases { object, slot } => self.arena.let_the_snake_chase(object, slot),
            News::WeaponAppeared { weapon, by } => self.show_a_weapon(&weapon, by),
            News::WeaponTaken { slot, weapon } => {
                let taken = self.weapons.take(weapon, &mut self.arena);
                if let Some(fighter) = self.arena.fighter_of(slot) {
                    self.arena.game.brawl.fighters[fighter].stats.weapons_picked_up += 1;
                }
                let Some(PickedUp { weapon, ability }) = taken else { return Ok(()) };
                if self.is_own(slot) {
                    self.arena.arm(slot, weapon as u8);
                }
                if let Some((fighter, ability)) = self.arena.fighter_of(slot).zip(ability) {
                    SetMovementAbility::set_ability(&mut self.arena.game.brawl, fighter, ability);
                }
            }
            News::MapWeapons(weapons) => self.weapons.number(&weapons, &mut self.arena),
        }
        Ok(())
    }

    fn join(&mut self, slot: u8, scene: u32, others: &[u8]) {
        println!("joined as slot {slot}");
        self.own = self.plays().then(|| Own::new(slot, self.own_settings));
        let game = &mut self.arena.game;
        game.manager.last_map_number = MapWrapper::of_scene(scene);
        for other in others {
            game.spawn_player_dummy(usize::from(*other));
        }
        if !game.is_in_lobby() {
            game.start_match(MapWrapper::of_scene(scene), false);
        }
    }

    fn hurt(&mut self, slot: u8, attacker: u8, damage: f32, (toward, dmg_type): (Option<Vec2>, DamageType)) {
        if !self.arena.listens(slot) {
            return;
        }
        if let Some((toward, hip)) = toward.zip(self.arena.fight().hip(slot)) {
            self.view.show.gesture(slot, Gesture::IsPunchedFar { hip, toward });
        }
        if dmg_type == DamageType::Punch {
            self.view.show.sound(slot, Noise::Struck);
            self.arena.shake_from(slot);
        }
        self.arena.game.sync_client_health(usize::from(slot), damage, usize::from(attacker));
    }

    fn options_changed(&mut self, data: [u8; 4]) -> Result<(), Box<dyn Error>> {
        let changed = self.arena.game.options.network_options_changed(&data);
        changed.ok_or_else(|| "the options of the host are cut short".into())
    }

    fn talk(&mut self, slot: u8, text: &str) {
        const SHAKE: Vec2 = Vec2::new(0.3, 0.0);
        let Some(talk) = &mut self.view.show.props.talk else { return };
        let noise = if talk.say(slot, text) { Noise::TalksOn } else { Noise::Talks };
        self.view.show.sound(slot, noise);
        self.arena.shake(SHAKE);
    }

    pub fn press(&mut self, key: KeyCode, letters: Option<&str>) -> io::Result<bool> {
        let Some(slot) = self.own.as_ref().map(|own| own.slot) else { return Ok(false) };
        let Some(typing) = self.view.show.props.talk.as_mut().and_then(|talk| talk.press(key, letters)) else {
            return Ok(false);
        };
        match typing {
            Typing::Began => {
                self.let_go_of_all_keys();
                self.view.show.sound(slot, Noise::StartsTyping);
            }
            Typing::Changed => self.arena.shake_a_little(),
            Typing::GaveUp => self.view.show.sound(slot, Noise::StopsTyping),
            Typing::Said(text) => {
                self.connection.say(&text)?;
                self.talk(slot, &text);
            }
        }
        Ok(true)
    }

    pub fn is_typing(&self) -> bool {
        self.view.show.props.talk.as_ref().is_some_and(|talk| talk.typed().is_some())
    }

    fn spawn_an_object(&mut self, spawned: &SpawnedObject) {
        let ids = spawned.weapon.zip(spawned.object).map(|(weapon, object)| Ids { weapon, object });
        if let Some(weapon) = self.arena.weapon_in(spawned.spawnable) {
            let appears = Appears::Falling { as_present: false };
            self.weapons.add(&NewWeapon { ids, weapon, at: spawned.at, appears }, None, &mut self.arena);
        } else {
            self.arena.spawn(spawned);
        }
    }

    fn show_a_weapon(&mut self, weapon: &NewWeapon, by: Option<u8>) {
        if let (Appears::Thrown { .. }, Some(slot)) = (weapon.appears, by) {
            self.view.show.sound(slot, Noise::Thrown);
            self.arena.throw(slot);
        }
        let was_seen = matches!(weapon.appears, Appears::PutAway { .. }) && by.is_some_and(|slot| self.is_own(slot));
        if !was_seen {
            let by = by.and_then(|slot| self.arena.fighter_of(slot));
            self.weapons.add(weapon, by, &mut self.arena);
        }
    }

    fn is_own(&self, slot: u8) -> bool {
        self.own.as_ref().is_some_and(|own| own.slot == slot)
    }

    fn spawn(&mut self, slot: u8, waits: bool) {
        let is_own = self.is_own(slot);
        if let Some(own) = self.own.as_mut().filter(|_| is_own) {
            if std::mem::replace(&mut own.has_spawned, true) {
                return;
            }
        } else if self.arena.fighter_of(slot).is_some() {
            return;
        }
        self.arena.game.spawn_player(usize::from(slot), is_own, waits);
    }

    pub fn step(&mut self, seconds: f32) -> Result<Option<MapTurn>, Box<dyn Error>> {
        self.view.show.end_of_frame();
        self.arena.game.brawl.is_typing = self.is_typing();
        let mut input = None;
        if let Some(own) = &mut self.own {
            let acts = own.hands.act();
            self.connection.player_input(own.slot, acts)?;
            input = Some(acts);
        }
        self.arena.step(seconds, input);
        let passed = self.arena.game.passed_in(seconds);
        for piece in self.arena.broken_pieces() {
            self.connection.break_a_piece(piece)?;
        }
        self.pass_the_events_on(seconds)?;
        self.push_what_was_hit()?;
        self.weapons.step(passed.seconds, &mut self.arena);
        if self.arena.game.happened.iter().any(|happening| matches!(happening, Happening::MapIsThere { .. })) {
            self.arena.note_the_numbers_of_the_map();
        }
        if self.arena.game.happened.contains(&Happening::ReadyUp) {
            self.ready_up()?;
        }
        self.announce(seconds, passed.seconds);
        Ok(self.view.show_the_frame(&mut self.arena.game, &passed))
    }

    /// The server answers every repeated message that a player is ready, also during a fight. Spectators are not asked
    /// whether they are ready, so the call can come before their map.
    fn start_the_match(&mut self) {
        if !self.is_ready {
            self.is_called = !self.plays();
        } else if !self.arena.game.manager.in_fight {
            self.arena.game.start_count_down();
        }
    }

    fn ready_up(&mut self) -> io::Result<()> {
        self.is_ready = true;
        if self.is_called {
            self.start_the_match();
        }
        let scene = self.arena.game.manager.last_map_number.scene().unwrap_or_default();
        let round_id = self.pending_map.and_then(|change| change.round_id);
        if self.pending_map.is_some_and(|change| change.scene == scene) {
            self.pending_map = None;
        }
        self.connection.map_is_loaded_with_round(scene, round_id)
    }

    fn pass_the_events_on(&mut self, seconds: f32) -> io::Result<()> {
        let events = self.arena.game.events.clone();
        let Some(mut own) = self.own.take() else { return Ok(()) };
        let mut is_told = Ok(());
        for (fighter, event) in &events {
            if let Some(slot) = self.arena.fight().slot_of(*fighter) {
                is_told = is_told.and_then(|()| self.pass_on(&mut own, slot, event));
            }
        }
        let is_told = is_told.and_then(|()| own.tell(seconds, &mut self.arena, &self.connection));
        self.own = Some(own);
        is_told
    }

    fn pass_on(&mut self, own: &mut Own, slot: u8, event: &Event) -> io::Result<()> {
        if let Event::UnitWasDamaged { damage, killing_blow, dmg_type, particles_toward } = event {
            let attacker = self.arena.damager_of(slot).unwrap_or(own.slot);
            let (toward, dmg_type) = (particles_toward.map(flat), *dmg_type);
            let blow = Blow { attacker, target: slot, damage: *damage, kills: *killing_blow, toward, dmg_type };
            self.connection.hurt(&blow)?;
        }
        if slot != own.slot {
            return Ok(());
        }
        own.pass_on(event, &mut self.arena, &self.connection)?;
        match event {
            Event::Reached { loose, .. } => {
                self.weapons.number_of(*loose).map_or(Ok(()), |number| self.connection.pick_up(number))
            }
            Event::ThrewAway { weapon, at, degrees } => {
                let appears = Appears::PutAway { degrees: Vec2::from(*degrees) };
                let away = NewWeapon { ids: None, weapon: *weapon as u8, at: flat(*at), appears };
                self.weapons.add(&away, None, &mut self.arena);
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn announce(&mut self, unscaled_seconds: f32, seconds: f32) {
        let game = &self.arena.game;
        let fight = self.arena.fight();
        let Props { announcer, talk, .. } = &mut self.view.show.props;
        if let Some(announcer) = announcer {
            if game.happened.contains(&Happening::MapLoads) {
                announcer.show_the_names();
            }
            announcer.tell_someone_loads(game.manager.is_wait_text_shown);
            announcer.follow_the_names(unscaled_seconds, |slot| fight.torso(slot));
            announcer.show_what_is_typed(talk.as_ref().and_then(Talk::typed), unscaled_seconds);
        }
        if let Some(talk) = talk {
            talk.step(Frame { seconds, unscaled_seconds, pause_time: 1.0 }, |slot| fight.head(slot));
        }
    }

    pub fn is_fight_on(&self) -> bool {
        self.arena.game.manager.in_fight
    }

    pub fn pace(&self) -> f32 {
        self.arena.game.time.time_scale
    }

    fn push_what_was_hit(&self) -> io::Result<()> {
        let own = self.own.as_ref().and_then(|own| self.arena.fighter_of(own.slot));
        let brawl = &self.arena.game.brawl;
        let is_own = |id: u64| {
            brawl.volleys.iter().any(|volley| volley.id == id && volley.shooter.is_some() && volley.shooter == own)
        };
        for burst in brawl.bursts.iter().filter(|burst| is_own(burst.volley)) {
            let index = burst.struck.and_then(|shape| self.arena.index_of_what_has(shape));
            if let (Some(index), Some(force)) = (index, burst.force_added) {
                self.connection.push_a_thing(index, flat(force))?;
            }
        }
        Ok(())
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
