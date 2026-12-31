use sf_maps::UnityRandom;
use sf_physics::Scene;
use sf_physics::math::{Vec3, vec3};
use sf_stage::Stage;

use super::anatomy::Anatomy;
use super::animations::Animations;
use super::block_handler::BlockHandler;
use super::controller_achievements::Memories;
use super::fighter::rig::FORWARD;
use super::fighter::{Fighter, Input};
use super::fighting::Fighting;
use super::grab_handler::GrabHandler;
use super::movement::Movement;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MovementStateEnum(pub u8);

impl MovementStateEnum {
    pub const LEFT: Self = Self(1);
    pub const RIGHT: Self = Self(2);
    pub const WALL_JUMP: Self = Self(4);
    pub const GROUND_JUMP: Self = Self(8);

    fn has_flag(self, flag: Self) -> bool {
        self.0 & flag.0 == flag.0
    }
}

#[derive(Clone, Debug)]
pub struct Controller {
    pub is_ai: bool,
    pub has_control: bool,
    pub damager: Option<usize>,
    pub can_fly: bool,
    pub fly_speed: f32,
    movement_state: MovementStateEnum,
    kick_counter: f32,
    pub(crate) memories: Memories,
}

impl Default for Controller {
    fn default() -> Self {
        Self {
            is_ai: false,
            has_control: true,
            damager: None,
            can_fly: false,
            fly_speed: 1.0,
            movement_state: MovementStateEnum::default(),
            kick_counter: 0.0,
            memories: Memories::default(),
        }
    }
}

fn is_moved([x, y]: [f32; 2]) -> bool {
    const MOVED: f64 = 0.1_f32 as f64;
    f64::from(x).hypot(f64::from(y)) > MOVED
}

impl Controller {
    pub fn movement_state(&mut self) -> u8 {
        std::mem::take(&mut self.movement_state).0
    }

    pub fn late_update(&mut self, is_a_guest: bool, seconds: f32) -> bool {
        is_a_guest && self.check_for_kick(seconds)
    }

    fn check_for_kick(&mut self, seconds: f32) -> bool {
        if Self::check_for_input() {
            self.reset_kick_timer();
            return false;
        }
        self.increment_kick_timer(seconds)
    }

    /// The game looks at every button and says yes whatever it finds, so nobody is ever kicked.
    pub fn check_for_input() -> bool {
        true
    }

    pub fn increment_kick_timer(&mut self, seconds: f32) -> bool {
        const KICK_TIME: f32 = 120.0;
        self.kick_counter += seconds;
        self.kick_counter >= KICK_TIME
    }

    pub fn kick_counter(&self) -> f32 {
        self.kick_counter
    }

    pub fn reset_kick_timer(&mut self) {
        self.kick_counter = 0.0;
    }

    pub(crate) fn update(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage, seconds: f32, is_typing: bool) {
        if !fighter.controller.has_control {
            Self::apply_movement_state(fighter, anatomy, stage, seconds);
            return;
        }
        if !fighter.controller.is_ai && !is_typing {
            Self::follow_the_player_actions(fighter, anatomy, stage, seconds);
        }
        if fighter.info.since_fallen < 0.0 {
            fighter.block_handler.end_block();
        }
    }

    fn follow_the_player_actions(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage, seconds: f32) {
        const STICK_MOVED: f32 = 0.05;
        let input = fighter.input;
        fighter.input = input.without_new_presses();
        fighter.info.pace_state = 0;
        Self::user_aim(fighter, anatomy, &input, seconds);
        Self::use_hands(fighter, anatomy, stage, &input);
        let [across, up] = input.movement;
        if fighter.controller.can_fly {
            Self::fly(fighter, anatomy, &mut stage.scene, vec3(0.0, up, -across), seconds);
        } else {
            if input.jump_pressed {
                Self::jump(fighter, stage, false, false);
            }
            let scene = &mut stage.scene;
            if across < -STICK_MOVED {
                Self::left(fighter, anatomy, scene, seconds);
                fighter.controller.movement_state.0 |= MovementStateEnum::LEFT.0;
            }
            if across > STICK_MOVED {
                Self::right(fighter, anatomy, scene, seconds);
                fighter.controller.movement_state.0 |= MovementStateEnum::RIGHT.0;
            }
            if input.throw_pressed {
                Fighting::throw_weapon(fighter, anatomy, stage, seconds);
            }
        }
    }

    fn user_aim(fighter: &mut Fighter, anatomy: &Anatomy, input: &Input, seconds: f32) {
        const TURNS_AT_ONCE: f32 = 10_000.0;
        let gradual_rotation_speed = fighter.armament(anatomy).map(|own| own.settings.gradual_rotation_speed);
        let stick = if input.is_keyboard { Some(input.aim) } else { None };
        let stick = stick.or_else(|| [input.aim, input.movement].into_iter().find(|stick| is_moved(*stick)));
        if let Some([across, up]) = stick {
            let mouse = input.mouse.filter(|_| input.is_keyboard);
            let toward = mouse.map_or(vec3(0.0, up, -across), |mouse| fighter.aim.away_to(mouse));
            match gradual_rotation_speed {
                Some(speed) if speed <= TURNS_AT_ONCE => {
                    let toward = if toward == Vec3::ZERO { FORWARD } else { toward };
                    fighter.aim.turn_toward(toward, speed * seconds);
                }
                _ if toward != Vec3::ZERO => fighter.aim.look_along(toward),
                _ => {}
            }
        }
        fighter.aim.stay_in_the_plane();
    }

    pub(crate) fn set_new_look_rotation(fighter: &mut Fighter, [y, z]: [f32; 2]) {
        let toward = vec3(0.0, y, z);
        fighter.aim.look_along(if toward == Vec3::ZERO { FORWARD } else { toward });
    }

    fn use_hands(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage, input: &Input) {
        let settings = fighter.armament(anatomy).map(|armament| &armament.settings);
        if settings.is_some_and(|settings| settings.is_energy_based) {
            Fighting::activate_weapon(fighter, input.punch_held);
            return;
        }
        let is_full_auto = settings.map_or(fighter.fighting.full_auto, |settings| settings.full_auto);
        if input.punch_pressed || (is_full_auto && input.punch_held) {
            Fighting::attack(fighter, anatomy, stage);
        }
        if input.block_held {
            Self::start_block(fighter, &mut stage.random);
        } else {
            fighter.block_handler.end_block();
        }
    }

    fn start_block(fighter: &mut Fighter, random: &mut UnityRandom) {
        if fighter.held.is_none() && fighter.info.since_fallen > 0.0 {
            BlockHandler::start_block(fighter, random);
        }
    }

    fn left(fighter: &mut Fighter, anatomy: &Anatomy, scene: &mut Scene, seconds: f32) {
        fighter.rotation.looking_right = false;
        Movement::move_left(fighter, anatomy, scene, seconds);
        Animations::run(fighter, anatomy, scene, seconds);
        fighter.info.pace_state = 1;
    }

    fn right(fighter: &mut Fighter, anatomy: &Anatomy, scene: &mut Scene, seconds: f32) {
        fighter.rotation.looking_right = true;
        Movement::move_right(fighter, anatomy, scene, seconds);
        Animations::run(fighter, anatomy, scene, seconds);
        fighter.info.pace_state = 1;
    }

    fn fly(fighter: &mut Fighter, anatomy: &Anatomy, scene: &mut Scene, direction: Vec3, seconds: f32) {
        fighter.rotation.looking_right = direction.z < 0.0;
        fighter.movement.fly(direction * fighter.controller.fly_speed, seconds);
        Animations::run(fighter, anatomy, scene, seconds);
        fighter.info.pace_state = 1;
    }

    fn jump(fighter: &mut Fighter, stage: &mut Stage, force: bool, force_wall_jump: bool) {
        const STILL_NEAR: f32 = 0.2;
        const BETWEEN_JUMPS: f32 = 0.3;
        let is_anchored = fighter.grab_handler.is_holding_something_anchored;
        let info = &mut fighter.info;
        let is_near = info.since_grounded < STILL_NEAR || info.since_wall < STILL_NEAR || is_anchored;
        let can_jump = is_near && info.since_fallen > 0.0 && info.since_jumped > BETWEEN_JUMPS;
        if !can_jump && !force {
            return;
        }
        if info.since_wall > info.since_grounded {
            info.wall_normal = Vec3::ZERO;
        }
        if fighter.grab_handler.is_holding_something {
            GrabHandler::end_grab(fighter);
        }
        let info = &mut fighter.info;
        (info.since_grounded, info.since_wall, info.since_jumped) = (1.0, 1.0, 0.0);
        let is_a_wall_jump = Movement::jump(fighter, stage, force, force_wall_jump);
        fighter.controller.movement_state =
            if is_a_wall_jump { MovementStateEnum::WALL_JUMP } else { MovementStateEnum::GROUND_JUMP };
    }

    pub(crate) fn set_new_movement_type(&mut self, movement_type: u8) {
        self.movement_state = MovementStateEnum(movement_type);
    }

    /// A jump leaves only `GROUND_JUMP` behind, so someone elsewhere jumps again in every frame until the next report.
    fn apply_movement_state(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage, seconds: f32) {
        let movement_state = fighter.controller.movement_state;
        if movement_state.has_flag(MovementStateEnum::WALL_JUMP) {
            Self::jump(fighter, stage, true, true);
        }
        if movement_state.has_flag(MovementStateEnum::GROUND_JUMP) {
            Self::jump(fighter, stage, true, false);
        }
        let scene = &mut stage.scene;
        if movement_state.has_flag(MovementStateEnum::LEFT) {
            Self::left(fighter, anatomy, scene, seconds);
        }
        if movement_state.has_flag(MovementStateEnum::RIGHT) {
            Self::right(fighter, anatomy, scene, seconds);
        }
    }
}

#[cfg(test)]
mod tests {
    use sf_physics::math::Vec3;

    use super::Controller;
    use crate::Input;
    use crate::puppet::two_players;

    fn aims_along(input: &Input) -> [f32; 2] {
        let (_, mut brawl) = two_players(false);
        let own = &mut brawl.fighters[0];
        let mouse = input.mouse.map(|[y, z]| {
            let from = Vec3::ZERO - own.aim.away_to([0.0, 0.0]);
            [from.y + y, from.z + z]
        });
        Controller::user_aim(own, &brawl.anatomy, &Input { mouse, ..*input }, 0.02);
        [own.aim.forward.y, own.aim.forward.z].map(|part| (part * 100.0).round() / 100.0)
    }

    #[test]
    fn the_mouse_aims_from_the_place_of_the_aim_however_near_it_is() {
        let mouse = Input { is_keyboard: true, movement: [1.0, 0.0], mouse: Some([0.03, 0.0]), ..Input::default() };
        assert_eq!(aims_along(&mouse), [1.0, 0.0]);
        let keys = Input { aim: [0.0, -1.0], mouse: None, ..mouse };
        assert_eq!(aims_along(&keys), [-1.0, 0.0]);
        assert_eq!(aims_along(&Input { aim: [0.0, 0.0], ..keys }), [0.0, 1.0], "it stays where it was");
    }

    #[test]
    fn a_stick_aims_and_the_other_one_only_while_that_rests() {
        let sticks = Input { movement: [1.0, 0.0], aim: [0.0, 1.0], mouse: Some([-1.0, 0.0]), ..Input::default() };
        assert_eq!(aims_along(&sticks), [1.0, 0.0]);
        assert_eq!(aims_along(&Input { aim: [0.05, 0.05], ..sticks }), [0.0, -1.0]);
    }
}
