use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;
use sf_physics::Scene;

use super::fighter::rig::{DOWN, UP, accelerate, length};
use super::fighter::{Fighter, Statics};
use super::rigidbody_movement::RigidbodyMovement;
use super::{FromScript, curve, records};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Standing {
    pub rigs_to_lift: Vec<RigidbodyMovement>,
    pub stand_force_curve: sf_maps::Curve,
    pub get_up_curve: sf_maps::Curve,
    pub stand_force_multiplier: f32,
    pub gravity_force_multiplier: f32,
    pub gravity: f32,
    pub duck_rig: Option<usize>,
    pub(crate) are_knee_forces_enabled: bool,
    pub(crate) left_stick_y_value: f32,
    #[serde(skip, default = "yes")]
    pub(crate) use_gravity: bool,
}

fn yes() -> bool {
    true
}

impl FromScript for Standing {
    const SCRIPT: &'static str = "Standing";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            rigs_to_lift: records(values, "rigsToLift")?
                .into_iter()
                .map(RigidbodyMovement::from_values)
                .collect::<Result<_>>()?,
            stand_force_curve: curve(values, "standForceCurve")?,
            get_up_curve: curve(values, "getUpCurve")?,
            stand_force_multiplier: values.number("standForceMultiplier")?,
            gravity_force_multiplier: values.number("gravityForceMultiplayer")?,
            gravity: values.number("gravity")?,
            duck_rig: values.part("duckRig")?,
            are_knee_forces_enabled: true,
            left_stick_y_value: 0.0,
            use_gravity: true,
        })
    }
}

fn duck(stick_y: f32) -> f32 {
    (stick_y + 0.5).clamp(-1.0, 0.0)
}

impl Standing {
    pub(crate) fn fixed_update(fighter: &mut Fighter, scene: &mut Scene, seconds: f32, statics: Statics) {
        const STANDS_FROM_TIME_SCALE: f32 = 0.1;
        const DUCK_FORCE: f32 = 2000.0;
        const KNEES_PUSH_FOR: f32 = 0.3;
        if statics.time_scale < STANDS_FROM_TIME_SCALE {
            return;
        }
        let Fighter { controller, grab_handler, info, input, standing, bodies, .. } = &mut *fighter;
        let can_duck = !controller.can_fly
            && !controller.is_ai
            && !grab_handler.is_holding_something
            && controller.has_control
            && !statics.is_typing
            && !info.is_dead;
        if let Some(rig) = standing.duck_rig.filter(|_| can_duck) {
            let stick_y = if statics.is_paused { 0.0 } else { input.movement[1] };
            accelerate(scene, bodies[rig], UP * 60.0 * seconds * duck(stick_y) * DUCK_FORCE);
        }
        standing.are_knee_forces_enabled = info.since_grounded < KNEES_PUSH_FOR && info.since_fallen > 0.0;
        let hangs = grab_handler.is_holding_something_anchored;
        if info.is_grounded || hangs || !standing.use_gravity || controller.can_fly {
            standing.gravity = 0.0;
        } else {
            standing.gravity += seconds;
        }
        if info.since_fallen > 0.0 {
            Self::apply_gravity(fighter, scene, seconds);
            if fighter.info.is_grounded {
                Self::stand(fighter, scene, seconds, statics);
            }
        }
    }

    fn apply_gravity(fighter: &Fighter, scene: &mut Scene, seconds: f32) {
        let Self { gravity, gravity_force_multiplier, .. } = fighter.standing;
        for body in &fighter.bodies {
            accelerate(scene, *body, DOWN * seconds * gravity * gravity_force_multiplier);
        }
    }

    /// Mono adds the two parts of the lift in 64 bits.
    fn stand(fighter: &Fighter, scene: &mut Scene, seconds: f32, statics: Statics) {
        const KEEPS_MOVING: f64 = 100.0;
        let Fighter { controller, grab_handler, info, input, standing, bodies, .. } = fighter;
        let can_duck = !controller.is_ai
            && !grab_handler.is_holding_something
            && !statics.is_paused
            && !statics.is_typing
            && !info.is_dead;
        let stick_y = if controller.has_control { input.movement[1] } else { standing.left_stick_y_value };
        let lower = if can_duck { duck(stick_y) * 2.0 } else { 0.0 };
        let height = info.shortest_distance_from_head_to_ground - lower;
        let mut force = sf_maps::evaluate(&standing.stand_force_curve, height) * standing.stand_force_multiplier;
        if info.since_fallen < 1.0 {
            force *= sf_maps::evaluate(&standing.get_up_curve, info.since_fallen);
        }
        for rig in &standing.rigs_to_lift {
            let Some(body) = rig.body.map(|body| bodies[body]) else { continue };
            let speed = length(scene.bodies[body].velocity);
            let lift = (f64::from(force) + KEEPS_MOVING * f64::from(speed)) as f32;
            accelerate(scene, body, UP * lift * rig.force_multiplier * seconds);
        }
    }

    pub fn start_gravity(&mut self) {
        self.use_gravity = true;
    }

    pub fn stop_gravity(&mut self) {
        self.use_gravity = false;
    }

    pub(crate) fn set_new_left_stick_y_value(&mut self, y_value: f32) {
        self.left_stick_y_value = y_value;
    }
}
