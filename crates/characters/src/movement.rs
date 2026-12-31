use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;
use sf_physics::math::{Vec3, vec3};
use sf_physics::{BodyId, Scene};
use sf_stage::Stage;

use super::anatomy::{Anatomy, Limb};
use super::fighter::rig::{DOWN, FORWARD, UP, accelerate, change_velocity};
use super::fighter::{Event, Fighter};
use super::rigidbody_movement::RigidbodyMovement;
use super::{Clips, FromScript, count, records};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Movement {
    pub rigs_to_move: Vec<RigidbodyMovement>,
    pub force_multiplier: f32,
    pub jump_force_multiplier: f32,
    pub jump_time: f32,
    pub fly_velocity: Vec3,
    pub jump_clips: i32,
}

impl FromScript for Movement {
    const SCRIPT: &'static str = "Movement";

    fn from_values(values: &Record) -> Result<Self> {
        let [x, y, z] = values.vector("flyVelocity")?;
        Ok(Self {
            rigs_to_move: records(values, "rigsToMove")?
                .into_iter()
                .map(RigidbodyMovement::from_values)
                .collect::<Result<_>>()?,
            force_multiplier: values.number("forceMultiplier")?,
            jump_force_multiplier: values.number("jumpForceMultiplier")?,
            jump_time: values.number("jumpTime")?,
            fly_velocity: vec3(x, y, z),
            jump_clips: count(values, "jumpClips")?,
        })
    }
}

pub(crate) fn accelerations(scene: &mut Scene) -> impl FnMut(BodyId, Vec3) {
    |body, by| accelerate(scene, body, by)
}

impl Movement {
    pub(crate) fn fixed_update(
        fighter: &mut Fighter,
        anatomy: &Anatomy,
        seconds: f32,
        push: &mut impl FnMut(BodyId, Vec3),
    ) {
        const KEPT_IN_A_STEP: f32 = 0.95;
        const HOLDS_ITSELF_UP: f32 = 0.37;
        const HAND_FORCE: f32 = 2000.0;
        fighter.movement.fly_velocity *= KEPT_IN_A_STEP;
        if !fighter.controller.can_fly {
            return;
        }
        Self::move_fly(fighter, anatomy, fighter.movement.fly_velocity, seconds, push);
        Self::move_fly(fighter, anatomy, UP * HOLDS_ITSELF_UP, seconds, push);
        for (hand, outward) in [(Limb::LeftHand, HAND_FORCE), (Limb::RightHand, -HAND_FORCE)] {
            push(fighter.body(hand), DOWN * HAND_FORCE * seconds + FORWARD * outward * seconds);
        }
    }

    fn move_fly(
        fighter: &Fighter,
        anatomy: &Anatomy,
        direction: Vec3,
        seconds: f32,
        push: &mut impl FnMut(BodyId, Vec3),
    ) {
        if fighter.info.since_fallen >= 0.0 {
            Self::push_all(fighter, anatomy, direction, None, seconds, push);
        }
    }

    fn push_all(
        fighter: &Fighter,
        anatomy: &Anatomy,
        direction: Vec3,
        stick: Option<f32>,
        seconds: f32,
        push: &mut impl FnMut(BodyId, Vec3),
    ) {
        let movement_multiplier = fighter.movement_multiplier(anatomy);
        let force = |multiplier: f32| {
            let force = direction * multiplier * movement_multiplier;
            stick.map_or(force, |stick| force * stick) * seconds
        };
        for body in &fighter.bodies {
            push(*body, force(fighter.movement.force_multiplier));
        }
        for rig in &fighter.movement.rigs_to_move {
            if let Some(body) = rig.body {
                push(fighter.bodies[body], force(rig.force_multiplier));
            }
        }
    }

    pub(crate) fn fly(&mut self, direction: Vec3, seconds: f32) {
        self.fly_velocity += direction * seconds * 10.0;
    }

    pub(crate) fn move_right(fighter: &Fighter, anatomy: &Anatomy, scene: &mut Scene, seconds: f32) {
        Self::move_with_the_stick(fighter, anatomy, scene, -FORWARD, seconds);
    }

    pub(crate) fn move_left(fighter: &Fighter, anatomy: &Anatomy, scene: &mut Scene, seconds: f32) {
        Self::move_with_the_stick(fighter, anatomy, scene, FORWARD, seconds);
    }

    fn move_with_the_stick(fighter: &Fighter, anatomy: &Anatomy, scene: &mut Scene, direction: Vec3, seconds: f32) {
        const DUCKS: f32 = -0.5;
        const STICK_OF_SOMEONE_ELSEWHERE: f32 = 0.6;
        let stick = if fighter.controller.is_ai {
            1.0
        } else if fighter.controller.has_control {
            fighter.input.movement[0].abs()
        } else if fighter.standing.left_stick_y_value < DUCKS {
            0.0
        } else {
            STICK_OF_SOMEONE_ELSEWHERE
        };
        Self::run(fighter, anatomy, direction, stick, seconds, &mut accelerations(scene));
    }

    pub(crate) fn move_along(
        fighter: &Fighter,
        anatomy: &Anatomy,
        direction: f32,
        seconds: f32,
        push: &mut impl FnMut(BodyId, Vec3),
    ) {
        let stick = if fighter.controller.is_ai { 1.0 } else { fighter.input.movement[0].abs() };
        Self::run(fighter, anatomy, FORWARD * direction, stick, seconds, push);
    }

    fn run(
        fighter: &Fighter,
        anatomy: &Anatomy,
        direction: Vec3,
        stick: f32,
        seconds: f32,
        push: &mut impl FnMut(BodyId, Vec3),
    ) {
        const SLOWED_BY_A_GRIP: f32 = 0.1;
        if fighter.info.since_fallen < 0.0 {
            return;
        }
        let stick = if fighter.grab_handler.is_holding_something { stick * SLOWED_BY_A_GRIP } else { stick };
        Self::push_all(fighter, anatomy, direction, Some(stick), seconds, push);
    }

    pub(crate) fn jump(fighter: &mut Fighter, stage: &mut Stage, force: bool, force_wall_jump: bool) -> bool {
        let is_a_wall_jump = Self::do_jump(fighter, &mut stage.scene, force, force_wall_jump);
        fighter.play_one_shot(&mut stage.random, Clips::Jumps, fighter.movement.jump_clips, 1.0);
        fighter.events.push(Event::Jumped { off_a_wall: is_a_wall_jump });
        is_a_wall_jump
    }

    fn do_jump(fighter: &mut Fighter, scene: &mut Scene, force: bool, force_wall_jump: bool) -> bool {
        const FROM_THE_WALL: f32 = 0.75;
        const UP_FROM_THE_WALL: f32 = 0.85;
        const SHARE_OF_A_FORCED_JUMP: f32 = 0.3;
        let Fighter { standing, movement, info, bodies, shakes, .. } = fighter;
        standing.gravity = movement.jump_time * 0.5;
        let (jump, wall) = (movement.jump_force_multiplier, info.wall_normal);
        let is_a_wall_jump = !force && wall != Vec3::ZERO;
        for body in bodies.iter() {
            let falling = scene.bodies[*body].velocity;
            scene.set_velocity(*body, Vec3 { y: 0.0, ..falling });
            if !force {
                if is_a_wall_jump {
                    change_velocity(scene, *body, wall * jump * FROM_THE_WALL);
                    change_velocity(scene, *body, UP * jump * UP_FROM_THE_WALL);
                } else {
                    change_velocity(scene, *body, UP * jump);
                }
            } else if force_wall_jump {
                change_velocity(scene, *body, wall * SHARE_OF_A_FORCED_JUMP * jump * FROM_THE_WALL);
                change_velocity(scene, *body, UP * SHARE_OF_A_FORCED_JUMP * jump * UP_FROM_THE_WALL);
            } else {
                change_velocity(scene, *body, UP * SHARE_OF_A_FORCED_JUMP * jump);
            }
        }
        shakes.push(UP * 0.01);
        is_a_wall_jump
    }
}
