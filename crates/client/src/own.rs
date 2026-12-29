use std::io;

use glam::Vec2;
use sf_characters::{DamageType, Event, Input, Limb, PushKind};

use crate::arena::Arena;
use crate::fight::flat;
use crate::gamepad::{Gamepad, GamepadInput};
use crate::keys::{Bindings, Keys};
use crate::net::{Blow, Connection, PlayerState, Push};
use crate::shots::Fired;

const BETWEEN_UPDATES: f32 = 0.02;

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
    pub has_mouse: bool,
}

impl Default for OwnSettings {
    fn default() -> Self {
        Self { bindings: Bindings::default(), gamepad: GamepadChoice::First, has_mouse: true }
    }
}

#[derive(Debug)]
pub struct Hands {
    pub keys: Keys,
    gamepad: Option<Gamepad>,
    has_mouse: bool,
    uses_gamepad: bool,
    allow_mouse: bool,
    mouse: Vec2,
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
            has_mouse: settings.has_mouse,
            uses_gamepad: false,
            allow_mouse: true,
            mouse: Vec2::ZERO,
        }
    }

    pub fn point_at(&mut self, place: Vec2) {
        self.mouse = place;
    }

    pub fn move_the_mouse(&mut self, pixels: Vec2) {
        const AXIS_PER_PIXEL: f32 = 0.05;
        const MOVED: f32 = 0.1;
        self.uses_gamepad = false;
        self.allow_mouse |= (pixels.x - pixels.y) * AXIS_PER_PIXEL > MOVED;
    }

    pub fn act(&mut self) -> Input {
        let gamepad = self.gamepad.as_mut().map_or(GamepadInput::default(), Gamepad::input);
        if gamepad != GamepadInput::default() {
            self.uses_gamepad = true;
        } else if self.keys.was_used() {
            self.uses_gamepad = false;
        }
        self.allow_mouse &= !self.keys.has_punched_without_the_mouse();
        let input = self.keys.input_with_gamepad(gamepad);
        if !self.has_mouse || self.uses_gamepad {
            return input;
        }
        let mouse = self.allow_mouse.then(|| self.mouse.to_array());
        Input { aim: self.keys.aim(), is_keyboard: true, mouse, ..input }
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
    since_death_was_sent: f32,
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
            since_death_was_sent: 0.0,
            shots: Vec::new(),
        }
    }

    pub fn act(&mut self, arena: &mut Arena) -> Input {
        let input = self.hands.act();
        arena.press(self.slot, input);
        input
    }

    pub fn tell(&mut self, seconds: f32, arena: &mut Arena, to: &Connection) -> io::Result<Option<PlayerState>> {
        self.now += seconds;
        self.tick_sync_death(seconds, arena, to)?;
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

    fn tick_sync_death(&mut self, seconds: f32, arena: &Arena, to: &Connection) -> io::Result<()> {
        const DAMAGE_OF_THE_DEAD: f32 = 10_000.0;
        let own = arena.fight().fighter(self.slot).map(|own| (own.info.is_dead, own.health_handler.health));
        if !own.is_some_and(|(is_dead, health)| self.death_is_due(seconds, is_dead, health)) {
            return Ok(());
        }
        let attacker = arena.damager_of(self.slot).unwrap_or(self.slot);
        let (target, damage, dmg_type) = (self.slot, DAMAGE_OF_THE_DEAD, DamageType::Other);
        to.hurt(&Blow { attacker, target, damage, kills: true, toward: None, dmg_type })
    }

    /// The network may lose the killing blow, and without its echo from the server nobody dies.
    fn death_is_due(&mut self, seconds: f32, is_dead: bool, health: f32) -> bool {
        const SEND_DEATH_RATE: f32 = 2.0;
        const NO_ECHO_AFTER: f32 = 0.5;
        if !is_dead && health > 0.0 {
            self.since_death_was_sent = 0.0;
            return false;
        }
        self.since_death_was_sent += seconds;
        let is_due = self.since_death_was_sent >= if is_dead { SEND_DEATH_RATE } else { NO_ECHO_AFTER };
        if is_due {
            self.since_death_was_sent = 0.0;
        }
        is_due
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
            | Event::LeftATrail
            | Event::Reached { .. }
            | Event::Deflected { .. }
            | Event::SawHit { .. }
            | Event::BlockStarted => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;
    use winit::keyboard::KeyCode;

    use super::{GamepadChoice, Hands, Own, OwnSettings};
    use crate::keys::Key;

    #[test]
    fn someone_who_punches_with_the_keyboard_aims_with_it_until_the_mouse_moves() {
        let mut hands = Hands::new(OwnSettings { gamepad: GamepadChoice::None, ..OwnSettings::default() });
        hands.point_at(Vec2::new(2.0, 3.0));
        assert_eq!(hands.act().mouse, Some([2.0, 3.0]));
        hands.keys.change(Key::Board(KeyCode::KeyD), true);
        hands.keys.change(Key::Board(KeyCode::KeyC), true);
        let input = hands.act();
        assert_eq!((input.mouse, input.aim, input.is_keyboard), (None, [1.0, 0.0], true));
        hands.move_the_mouse(Vec2::new(1.0, 0.0));
        assert_eq!(hands.act().mouse, None);
        hands.move_the_mouse(Vec2::new(3.0, 0.0));
        assert_eq!(hands.act().mouse, Some([2.0, 3.0]));
    }

    #[test]
    fn who_has_no_mouse_aims_where_they_run() {
        let mut hands =
            Hands::new(OwnSettings { gamepad: GamepadChoice::None, has_mouse: false, ..OwnSettings::default() });
        assert_eq!((hands.act().is_keyboard, hands.act().mouse), (false, None));
    }

    #[test]
    fn a_death_is_told_every_two_seconds_and_sooner_while_nobody_confirms_it() {
        let mut own = Own::new(0, OwnSettings { gamepad: GamepadChoice::None, ..OwnSettings::default() });
        let mut told_in = |seconds: usize, is_dead: bool, health: f32| {
            (0..seconds * 4).filter(|_| own.death_is_due(0.25, is_dead, health)).count()
        };
        assert_eq!((told_in(3, false, 50.0), told_in(3, false, -5.0), told_in(6, true, 0.0)), (0, 6, 3));
    }
}
