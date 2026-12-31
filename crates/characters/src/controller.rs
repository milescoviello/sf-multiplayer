use sf_maps::UnityRandom;
use sf_physics::Scene;
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{dot, length};
use sf_stage::Stage;

use super::anatomy::Anatomy;
use super::animations::Animations;
use super::block_handler::BlockHandler;
use super::controller_achievements::Memories;
use super::fighter::{Aim, Fighter, Input};
use super::fighting::Fighting;
use super::grab_handler::GrabHandler;
use super::movement::{Movement, accelerations};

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

    fn steps(self) -> impl Iterator<Item = Step> {
        let steps = [
            (Self::WALL_JUMP, Step::Jump { force_wall_jump: true }),
            (Self::GROUND_JUMP, Step::Jump { force_wall_jump: false }),
            (Self::LEFT, Step::Left),
            (Self::RIGHT, Step::Right),
        ];
        steps.into_iter().filter(move |(flag, _)| self.has_flag(*flag)).map(|(_, step)| step)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Jump { force_wall_jump: bool },
    Left,
    Right,
}

#[derive(Clone, Debug)]
pub struct Controller {
    pub is_ai: bool,
    pub has_control: bool,
    pub damager: Option<usize>,
    pub can_fly: bool,
    pub fly_speed: f32,
    movement_state: MovementStateEnum,
    look_rotation: [f32; 2],
    kick_counter: f32,
    pub(crate) memories: Memories,
}

impl Default for Controller {
    fn default() -> Self {
        Self {
            is_ai: false,
            has_control: false,
            damager: None,
            can_fly: false,
            fly_speed: 1.0,
            movement_state: MovementStateEnum::default(),
            look_rotation: [0.0; 2],
            kick_counter: 0.0,
            memories: Memories::default(),
        }
    }
}

fn is_moved([x, y]: [f32; 2]) -> bool {
    const MOVED: f32 = 0.1;
    length(vec3(x, y, 0.0)) > MOVED
}

fn is_nothing(vector: Vec3) -> bool {
    const NOTHING: f32 = 9.999_999_4e-11;
    dot(vector, vector) < NOTHING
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
        let gradual_rotation_speed = fighter.armament(anatomy).map(|own| own.settings.gradual_rotation_speed);
        fighter.controller.look_rotation = Self::user_aim(&mut fighter.aim, &input, gradual_rotation_speed, seconds);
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

    fn user_aim(aim: &mut Aim, input: &Input, gradual_rotation_speed: Option<f32>, seconds: f32) -> [f32; 2] {
        const TURNS_AT_ONCE: f32 = 10_000.0;
        let is_aimed = is_moved(input.aim) || input.is_keyboard;
        if is_aimed || is_moved(input.movement) {
            let [across, up] = if is_aimed { input.aim } else { input.movement };
            let toward = vec3(0.0, up, 0.0 - across);
            let mouse = input.mouse.filter(|_| input.is_keyboard).map(|mouse| aim.away_to(mouse));
            match gradual_rotation_speed {
                Some(speed) if speed <= TURNS_AT_ONCE => aim.turn_toward(mouse.unwrap_or(toward), speed * seconds),
                _ => {
                    if !is_aimed || !is_nothing(toward) {
                        aim.look_along(toward);
                    }
                    if let Some(away) = mouse {
                        aim.look_along(away);
                    }
                }
            }
        }
        aim.stay_in_the_plane()
    }

    pub(crate) fn set_new_look_rotation(aim: &mut Aim, [y, z]: [f32; 2]) {
        aim.look_along(vec3(0.0, y, z));
    }

    pub fn look_rotation(&self) -> [f32; 2] {
        self.look_rotation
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

    pub fn move_along(fighter: &mut Fighter, anatomy: &Anatomy, scene: &mut Scene, direction: f32, seconds: f32) {
        fighter.rotation.looking_right = direction < 0.0;
        Movement::move_along(fighter, anatomy, direction, seconds, &mut accelerations(scene));
        Animations::run(fighter, anatomy, scene, seconds);
        fighter.info.pace_state = 1;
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
        for step in fighter.controller.movement_state.steps() {
            match step {
                Step::Jump { force_wall_jump } => Self::jump(fighter, stage, true, force_wall_jump),
                Step::Left => Self::left(fighter, anatomy, &mut stage.scene, seconds),
                Step::Right => Self::right(fighter, anatomy, &mut stage.scene, seconds),
            }
        }
    }

    pub(crate) fn take_local_control(&mut self) {
        self.has_control = true;
    }

    pub(crate) fn start(&mut self, is_inside_lobby: bool) {
        self.has_control |= !self.is_ai && !is_inside_lobby;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use sf_maps::Curve;
    use sf_physics::math::{Quat, Vec3, vec3};
    use sf_physics::unity::{Local, Object};

    use super::{Controller, Step};
    use crate::answers::{compare, yes};
    use crate::dice::Dice;
    use crate::fighter::Aim;
    use crate::movement::Movement;
    use crate::puppet::two_players;
    use crate::{Brawl, Fighting, Input, Limb, RigidbodyMovement};

    fn aims_along(input: &Input) -> [f32; 2] {
        let (_, mut brawl) = two_players(false);
        let own = &mut brawl.fighters[0];
        let mouse = input.mouse.map(|[y, z]| {
            let from = Vec3::ZERO - own.aim.away_to([0.0, 0.0]);
            [from.y + y, from.z + z]
        });
        Controller::user_aim(&mut own.aim, &Input { mouse, ..*input }, None, 0.02);
        [own.aim.forward.y, own.aim.forward.z].map(|part| (part * 100.0).round() / 100.0)
    }

    fn tilt(dice: &mut Dice) -> f32 {
        let far = (dice.roll(17) as f32 - 8.0) / 8.0;
        let near = (dice.roll(9) as f32 - 4.0) / 50.0;
        dice.of(&[0.0, 0.0, 1.0, -1.0, far, near])
    }

    fn sevenths(dice: &mut Dice, sides: u32, less: f64) -> f32 {
        (f64::from(dice.roll(sides)) / 7.0 - less) as f32
    }

    fn text<const COUNT: usize>(parts: [f32; COUNT]) -> String {
        parts.map(|part| format!("{:08x}", part.to_bits())).join(",")
    }

    #[test]
    fn a_fighter_aims_as_in_the_game() {
        compare("Controller.UserAim", |dice, answers| {
            dice.roll(1_000_000);
            let at = vec3(0.0, sevenths(dice, 40, 2.0), sevenths(dice, 40, 3.0));
            let distance = (1.0 + f64::from(dice.roll(9)) / 3.0) as f32;
            let holder =
                Object::new(Local { position: Vec3::ZERO, rotation: Quat::IDENTITY, scale: vec3(1.0, 1.0, 1.0) }, []);
            let mut aim = Aim::looking_ahead(holder, at, distance);
            let speed = (!dice.one_in(3)).then(|| dice.of(&[20_000.0, 100.0, 57.3, 300.0]));
            let is_keyboard = dice.roll(2) != 0;
            let mut own = Controller::default();
            for _ in 0..20 {
                let seconds = dice.of(&[1.0 / 64.0, 1.0 / 60.0, 0.1]);
                let [movement, aimed] = std::array::from_fn(|_| [tilt(dice), tilt(dice)]);
                let allow_mouse = dice.chance();
                let mouse = [sevenths(dice, 60, 4.0), sevenths(dice, 60, 4.0)];
                if dice.one_in(6) {
                    Controller::set_new_look_rotation(&mut aim, [tilt(dice), tilt(dice)]);
                } else {
                    let mouse = (allow_mouse && is_keyboard).then_some(mouse);
                    let input = Input { movement, aim: aimed, is_keyboard, mouse, ..Input::default() };
                    own.look_rotation = Controller::user_aim(&mut aim, &input, speed, seconds);
                }
                answers.say(format_args!("{} {}", text(aim.forward.to_array()), text(own.look_rotation())));
            }
        });
    }

    #[test]
    fn a_player_here_has_control_as_in_the_game() {
        compare("Controller.Start", |dice, answers| {
            dice.roll(1_000_000);
            let mut own = Controller { is_ai: dice.one_in(4), ..Controller::default() };
            let is_inactive = dice.one_in(5);
            let is_inside_lobby = dice.chance();
            if !is_inactive {
                own.start(is_inside_lobby);
            }
            answers.say(format_args!("{} {}", yes(own.has_control), yes(own.is_ai && !is_inactive)));
            let takes_control = dice.chance();
            if takes_control {
                own.take_local_control();
            }
            let has_control = yes(own.has_control);
            answers.say(format_args!("{has_control} {} {}", yes(takes_control), yes(takes_control)));
        });
    }

    #[test]
    fn the_steps_of_someone_elsewhere_are_those_of_the_game() {
        compare("Controller.MovementState", |dice, answers| {
            dice.roll(1_000_000);
            let mut own = Controller::default();
            for _ in 0..6 {
                own.set_new_movement_type(dice.roll(32) as u8);
                for step in own.movement_state.steps() {
                    match step {
                        Step::Jump { force_wall_jump } => {
                            answers.say(format_args!("jumps yes {}", yes(force_wall_jump)));
                        }
                        Step::Left => answers.say("left"),
                        Step::Right => answers.say("right"),
                    }
                }
                if dice.chance() {
                    let [state, after] = std::array::from_fn(|_| own.movement_state());
                    answers.say(format_args!("{state} {after}"));
                }
            }
        });
    }

    #[test]
    fn whoever_is_moved_along_looks_there_as_in_the_game() {
        compare("Controller.Move", |dice, answers| {
            dice.roll(1_000_000);
            let (mut stage, mut brawl) = two_players(false);
            let Brawl { fighters, anatomy, .. } = &mut brawl;
            fighters[0].rotation.looking_right = dice.chance();
            let direction = tilt(dice);
            Controller::move_along(&mut fighters[0], anatomy, &mut stage.scene, direction, 0.02);
            answers.say(format_args!("moves {:08x}\nruns", direction.to_bits()));
            let looking_right = yes(fighters[0].rotation.looking_right);
            answers.say(format_args!("{looking_right} {}", fighters[0].info.pace_state));
        });
    }

    #[test]
    fn a_fighter_is_pushed_along_as_in_the_game() {
        compare("Movement", |dice, answers| {
            dice.roll(1_000_000);
            let (mut stage, mut brawl) = two_players(false);
            let Brawl { fighters, anatomy, .. } = &mut brawl;
            let own = &mut fighters[0];
            Fighting::pick_up_weapon(own, anatomy, &mut stage, 0, 0.02);
            let limbs = [Limb::Head, Limb::RightHand, Limb::LeftHand].map(|limb| own.body(limb));
            own.movement.force_multiplier = sevenths(dice, 900, 0.0);
            let force_multiplier = sevenths(dice, 900, 0.0);
            let movement_curve = Curve { keys: vec![] };
            own.movement.rigs_to_move =
                vec![RigidbodyMovement { body: Some(Limb::Head as usize), force_multiplier, movement_curve }];
            own.controller.is_ai = dice.one_in(3);
            Arc::make_mut(&mut anatomy.armory)[0].settings.movement_multiplier = dice.of(&[1.0, 0.7, 1.3]);
            let [y, z] = std::array::from_fn(|_| tilt(dice) * 7.0);
            own.movement.fly_velocity = vec3(0.0, y, z);
            for _ in 0..8 {
                let runs = dice.chance();
                let seconds = if runs { dice.of(&[1.0 / 64.0, 1.0 / 60.0, 0.1]) } else { 0.02 };
                own.info.since_fallen = if dice.one_in(6) { -1.0 } else { 1.0 };
                own.grab_handler.is_holding_something = dice.one_in(4);
                own.controller.can_fly = dice.chance();
                own.input.movement = [tilt(dice), tilt(dice)];
                let mut push = |body, by: Vec3| {
                    if limbs.contains(&body) {
                        answers.say(format_args!("pushes {} Acceleration", text(by.to_array())));
                    }
                };
                if runs {
                    let any = tilt(dice);
                    let direction = dice.of(&[1.0, -1.0, any]);
                    Movement::move_along(own, anatomy, direction, seconds, &mut push);
                } else {
                    Movement::fixed_update(own, anatomy, seconds, &mut push);
                }
                answers.say(text(own.movement.fly_velocity.to_array()));
            }
        });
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
