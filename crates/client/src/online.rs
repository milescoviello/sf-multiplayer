use std::collections::HashMap;
use std::error::Error;
use std::net::SocketAddr;
use std::path::Path;

use glam::{Affine3A, Vec2};
use sf_characters::Anatomy;
use sf_maps::draw::{Art, Scene};

use crate::arena::Arena;
use crate::keys::Key;
use crate::net::{Connection, Event, MovedObject, PlayerState, Role};
use crate::noises::Noise;
use crate::own::Own;
use crate::painter::Loose;
use crate::place::Placed;
use crate::render::Player;
use crate::round::{Cue, Round};
use crate::shots::Shots;
use crate::walls::Walls;
use crate::weapons::{Appears, Weapons};

const WAITING_ROOM: u32 = 0;
const LATE_COMERS_WAIT_AT: Vec2 = Vec2::new(12.0, 0.0);
const THE_DEAD_WAIT_AT: Vec2 = Vec2::new(-100.0, 0.0);

pub struct Props {
    pub colors: Vec<[f32; 4]>,
    pub weapons: Weapons,
    pub shots: Shots,
    pub edges: Walls,
}

pub struct Online {
    connection: Connection,
    role: Role,
    round: Round,
    level: u32,
    next_level: u32,
    spawn_points: Vec<Vec2>,
    places: HashMap<u8, u8>,
    players: HashMap<u8, PlayerState>,
    props: Props,
    walls: Walls,
    pub arena: Arena,
    own: Option<Own>,
    moved: HashMap<u16, MovedObject>,
    noises: Vec<Noise>,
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
        let anatomy = Anatomy::read(&sf_maps::character(game_data)?)?;
        let (gravity, edges) = (art.gravity()?, art.edges()?);
        let props = Props {
            colors: art.player_colors()?,
            weapons: Weapons::new(&art.dropped_weapons()?, gravity),
            shots: Shots::new(&art.shots()?, gravity),
            edges: Walls::of(&edges, &Placed::of(&edges)),
        };
        let arena = Arena::new(anatomy, sf_maps::physics_settings(game_data)?);
        Ok(Self::new(Connection::open(server, lobby, steam_id, role)?, role, arena, props))
    }

    pub fn new(connection: Connection, role: Role, arena: Arena, props: Props) -> Self {
        Self {
            connection,
            role,
            round: Round::default(),
            level: WAITING_ROOM,
            next_level: WAITING_ROOM,
            spawn_points: Vec::new(),
            places: HashMap::new(),
            players: HashMap::new(),
            props,
            walls: Walls::default(),
            arena,
            own: None,
            moved: HashMap::new(),
            noises: Vec::new(),
        }
    }

    pub fn plays(&self) -> bool {
        self.role == Role::Plays
    }

    pub fn change_key(&mut self, key: Key, is_down: bool) {
        if let Some(own) = &mut self.own {
            own.keys.change(key, is_down);
        }
    }

    pub fn let_go_of_all_keys(&mut self) {
        if let Some(own) = &mut self.own {
            own.keys.let_go();
        }
    }

    pub fn look_at(&mut self, place: Vec2) {
        if let Some(own) = &mut self.own {
            own.looks_at = place;
        }
    }

    pub fn enter(&mut self, level: u32, scene: &mut Scene) {
        self.level = level;
        self.props.weapons.lie_on(scene);
        self.props.shots.clear();
        self.walls = Walls::of(scene, &Placed::of(scene));
        self.spawn_points = scene.spawn_points.iter().map(|[_, up, along]| Vec2::new(*up, *along)).collect();
        let nothing = Walls::default();
        self.arena.enter(&self.walls, if level == WAITING_ROOM { &nothing } else { &self.props.edges });
        let (points, places) = (&self.spawn_points, &self.places);
        self.arena.begin_at(|slot| {
            let place = places.get(&slot).copied().unwrap_or(slot);
            points.get(usize::from(place)).or(points.first()).copied().unwrap_or_default()
        });
        self.players.values_mut().for_each(|player| player.weapon = 0);
    }

    pub fn receive(&mut self) -> Result<(), Box<dyn Error>> {
        for event in self.connection.poll()? {
            self.handle(event)?;
        }
        Ok(())
    }

    fn handle(&mut self, event: Event) -> Result<(), Box<dyn Error>> {
        match event {
            Event::Refused => return Err("the server has no such lobby".into()),
            Event::NoSeat => return Err("the lobby has no free seat".into()),
            Event::Joined { slot, scene } => {
                println!("joined as slot {slot}");
                self.own = self.plays().then(|| Own::new(slot));
                if scene != WAITING_ROOM {
                    self.next_level = scene;
                    self.round.arrive();
                }
            }
            Event::PlacesGiven(places) => self.places = places.into_iter().collect(),
            Event::MapChanged { scene } => {
                self.next_level = scene;
                self.moved.clear();
                self.round.leave_the_map();
            }
            Event::FightStarts => self.round.call_to_fight(),
            Event::PlayerSpawned { slot, waits } => self.spawn(slot, waits),
            Event::PlayerFired { slot, shots } => {
                let weapon = self.players.get(&slot).and_then(held);
                for (weapon, shot) in weapon.into_iter().flat_map(|weapon| shots.iter().map(move |shot| (weapon, shot)))
                {
                    self.props.shots.fire(weapon, slot, *shot);
                    self.noises.push(Noise::Shot { weapon });
                }
            }
            Event::PlayerMoved { slot, state, sent } => {
                if self.round.has_everyone_in_place() && !self.is_own(slot) {
                    self.arena.hear(slot, &state, sent);
                    self.note(slot, state);
                }
            }
            Event::PlayerPushed { slot, push } => self.arena.push(slot, &push),
            Event::PlayerHurt { slot, attacker, damage, is_deadly } => self.hurt(slot, attacker, damage, is_deadly),
            Event::PlayerLeft { slot } => {
                self.players.remove(&slot);
                self.arena.leave(slot);
            }
            Event::ObjectsMoved { objects, .. } => self.moved.extend(objects.into_iter().map(|one| (one.index, one))),
            Event::ObjectUpdated(object) => {
                if !self.props.weapons.follow(&object) {
                    self.moved.insert(object.index, object);
                }
            }
            Event::WeaponAppeared(weapon) => {
                self.noises.extend(matches!(weapon.appears, Appears::Thrown { .. }).then_some(Noise::Thrown));
                self.props.weapons.add(&weapon);
            }
            Event::WeaponTaken { weapon } => self.props.weapons.take(weapon),
            Event::MapWeapons(weapons) => self.props.weapons.number(&weapons),
        }
        Ok(())
    }

    fn is_own(&self, slot: u8) -> bool {
        self.own.as_ref().is_some_and(|own| own.slot == slot)
    }

    fn note(&mut self, slot: u8, state: PlayerState) {
        let (before, now) = (self.players.insert(slot, state).as_ref().and_then(held), held(&state));
        if before != now {
            self.noises.extend(before.map(|weapon| Noise::PutAway { weapon }));
            self.noises.extend(now.map(|weapon| Noise::Drawn { weapon }));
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

    /// The attacker already took the damage off when it hit, and gets its own report back.
    fn hurt(&mut self, slot: u8, attacker: u8, damage: f32, is_deadly: bool) {
        if is_deadly {
            if let Some(own) = self.own.as_mut().filter(|own| own.slot == slot) {
                own.killer = Some(attacker);
            }
            self.arena.kill(slot);
        } else if !self.is_own(attacker) {
            self.arena.hurt(slot, damage);
        }
    }

    pub fn step(&mut self, seconds: f32) -> Result<Option<u32>, Box<dyn Error>> {
        let cue = self.round.pass(seconds);
        if cue == Some(Cue::BeReady) {
            self.connection.map_is_loaded()?;
        }
        let pace = self.round.pace();
        self.arena.let_them_fight(self.round.is_fight_on());
        if let Some(own) = &mut self.own {
            own.act(&mut self.arena);
        }
        if !self.round.holds_everyone() {
            self.arena.step(seconds, pace);
        }
        let events = self.arena.take_events();
        if let Some(own) = &mut self.own {
            for (slot, event) in &events {
                if *slot == own.slot {
                    own.pass_on(event, &self.arena, &self.connection)?;
                }
            }
            if self.round.has_everyone_in_place()
                && let Some(state) = own.tell(seconds, &mut self.arena, &self.connection)?
            {
                self.players.insert(own.slot, state);
            }
        }
        self.props.weapons.step(seconds * pace);
        self.props.shots.step(seconds * pace, &self.walls);
        self.noises.extend(self.props.shots.take_noises());
        Ok((cue == Some(Cue::EnterMap)).then_some(self.next_level))
    }

    pub fn is_fight_on(&self) -> bool {
        self.round.is_fight_on()
    }

    pub fn pace(&self) -> f32 {
        self.round.pace()
    }

    pub fn take_noises(&mut self) -> Vec<Noise> {
        std::mem::take(&mut self.noises)
    }

    pub fn take_moved(&mut self) -> Vec<MovedObject> {
        if self.level == self.next_level { self.moved.drain().map(|(_, object)| object).collect() } else { Vec::new() }
    }

    pub fn follow(&mut self, world: &[Affine3A]) {
        self.walls.follow(world);
        self.arena.follow(&self.walls);
    }

    pub fn loose(&self) -> Loose<'_> {
        Loose {
            models: self.props.weapons.shown().chain(self.props.shots.models()).collect(),
            emitters: self.props.shots.emitters().collect(),
            ribbons: self.props.shots.ribbons().collect(),
        }
    }

    pub fn players_shown(&self) -> Vec<Player> {
        let shown = self.players.iter().filter_map(|(slot, state)| {
            Some(Player {
                limbs: self.arena.limbs(*slot)?,
                aim: state.aim,
                weapon: held(state),
                color: self.props.colors[usize::from(*slot) % self.props.colors.len()],
            })
        });
        shown.collect()
    }
}
