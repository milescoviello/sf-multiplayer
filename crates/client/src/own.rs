use std::io;

use glam::Vec2;
use sf_characters::{DamageType, Event, Fighter, Input, Limb, PushKind};

use crate::arena::Arena;
use crate::fight::flat;
use crate::gamepad::{Gamepad, GamepadInput};
use crate::keys::{Bindings, Keys, is_zero};
use crate::net::{Blow, Connection, PlayerState, Push};
use crate::shots::Fired;

const BETWEEN_UPDATES: f32 = 0.02;
const BETWEEN_DEATH_NOTES: f32 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GamepadChoice {
    #[default]
    First,
    Device(gilrs::GamepadId),
    None,
}

#[derive(Clone, Copy)]
pub struct OwnSettings {
    pub bindings: Bindings,
    pub gamepad: GamepadChoice,
    pub aim_from_movement: bool,
}

impl Default for OwnSettings {
    fn default() -> Self {
        Self { bindings: Bindings::default(), gamepad: GamepadChoice::First, aim_from_movement: false }
    }
}

#[derive(Debug)]
pub struct Hands {
    pub keys: Keys,
    gamepad: Option<Gamepad>,
    pub looks_at: Vec2,
    aim_from_movement: bool,
}

impl Hands {
    pub fn new(settings: OwnSettings) -> Self {
        Self {
            keys: Keys::with_bindings(settings.bindings),
            gamepad: match settings.gamepad {
                GamepadChoice::First => Gamepad::new().inspect_err(|error| eprintln!("no gamepad: {error}")).ok(),
                GamepadChoice::Device(id) => Gamepad::on(id).inspect_err(|error| eprintln!("no gamepad: {error}")).ok(),
                GamepadChoice::None => None,
            },
            looks_at: Vec2::ZERO,
            aim_from_movement: settings.aim_from_movement,
        }
    }

    pub fn act(&mut self, neck: Option<Vec2>) -> Input {
        let gamepad = self.gamepad.as_mut().map_or(GamepadInput::default(), Gamepad::input);
        let movement = if is_zero(gamepad.movement) { self.keys.movement() } else { gamepad.movement };
        if let Some(neck) = neck
            && self.aim_from_movement
            && !is_zero(movement)
        {
            self.looks_at = neck + Vec2::new(movement[1], movement[0]);
        }
        let toward = neck.map_or(Vec2::ZERO, |neck| self.looks_at - neck);
        self.keys.input_with_gamepad(Vec2::new(-toward.y, toward.x), gamepad)
    }

    pub fn let_go(&mut self) {
        self.keys.let_go();
        self.gamepad.as_mut().into_iter().for_each(Gamepad::let_go);
    }
}

#[derive(Debug)]
pub struct Own {
    pub slot: u8,
    pub hands: Hands,
    pub has_spawned: bool,
    now: f32,
    updated: f32,
    noted_death: f32,
    shots: Vec<Fired>,
}

impl Own {
    pub fn new(slot: u8, settings: OwnSettings) -> Self {
        Self {
            slot,
            hands: Hands::new(settings),
            has_spawned: false,
            now: 0.0,
            updated: 0.0,
            noted_death: 0.0,
            shots: Vec::new(),
        }
    }

    pub fn act(&mut self, arena: &mut Arena) -> Input {
        let input = self.hands.act(arena.fight().neck(self.slot));
        arena.press(self.slot, input);
        input
    }

    pub fn tell(&mut self, seconds: f32, arena: &mut Arena, to: &Connection) -> io::Result<Option<PlayerState>> {
        self.now += seconds;
        self.insist_on_the_death(arena, to)?;
        if arena.fight().fighter(self.slot).is_some_and(|own| own.info.is_dead) {
            return Ok(None);
        }
        if self.now - self.updated < BETWEEN_UPDATES {
            return Ok(None);
        }
        self.updated = self.now;
        let state = arena.tell(self.slot);
        state.map_or(Ok(()), |state| to.report(&state, &std::mem::take(&mut self.shots)))?;
        Ok(state)
    }

    /// The network may lose the killing blow, and without its echo from the server nobody dies.
    fn insist_on_the_death(&mut self, arena: &Arena, to: &Connection) -> io::Result<()> {
        let is_dying = |own: &Fighter| own.health_handler.health <= 0.0 && !own.info.is_dead;
        if !arena.fight().fighter(self.slot).is_some_and(is_dying) {
            self.noted_death = self.now;
        } else if self.now - self.noted_death >= BETWEEN_DEATH_NOTES {
            self.noted_death = self.now;
            let attacker = arena.damager_of(self.slot).unwrap_or(self.slot);
            let dmg_type = DamageType::Other;
            to.hurt(&Blow { attacker, target: self.slot, damage: 0.0, kills: true, toward: None, dmg_type })?;
        }
        Ok(())
    }

    pub fn pass_on(&mut self, event: &Event, arena: &mut Arena, to: &Connection) -> io::Result<()> {
        let slot = self.slot;
        match event {
            Event::Burned { force } => {
                to.push(slot, &Push { limb: Limb::Hip, force: flat(*force), kind: PushKind::VelocityChange })
            }
            Event::FellOut { normal, at } => to.fell_out(slot, flat(*normal), flat(*at)),
            Event::Blocked { target, force } => {
                arena.fight().slot_of(*target).map_or(Ok(()), |blocker| to.was_blocked(slot, blocker, flat(*force)))
            }
            Event::Pushed { fighter, limb, force, kind } => {
                let push = Push { limb: *limb, force: flat(*force), kind: *kind };
                arena.fight().slot_of(*fighter).map_or(Ok(()), |target| to.push(target, &push))
            }
            Event::Shot { from, toward, .. } => {
                let snake = arena.number_a_new_snake(slot);
                self.shots.push(Fired { from: flat(*from), toward: flat(*toward), snake });
                Ok(())
            }
            Event::Dropped { weapon, at } => to.drop_weapon(*weapon as u8, flat(*at), Vec2::Y),
            Event::Threw { weapon, at, toward, aim } => {
                to.throw_weapon(*weapon as u8, flat(*at), flat(*toward), flat(*aim))
            }
            Event::ThrewAway { weapon, at, degrees } => {
                to.put_weapon_away(*weapon as u8, flat(*at), Vec2::from(*degrees))
            }
            Event::Opened { spawnable, at, degrees } => {
                to.spawn(*spawnable as u16, flat(*at), glam::Vec3::from_array(degrees.to_array()))
            }
            Event::Died
            | Event::Bled { .. }
            | Event::UnitWasDamaged { .. }
            | Event::Struck { .. }
            | Event::Clashed { .. }
            | Event::Jumped { .. }
            | Event::Landed(_)
            | Event::Stepped
            | Event::Stamped(_)
            | Event::Swung(_)
            | Event::Reached { .. }
            | Event::Deflected { .. }
            | Event::SawHit { .. }
            | Event::BlockStarted => Ok(()),
        }
    }
}
