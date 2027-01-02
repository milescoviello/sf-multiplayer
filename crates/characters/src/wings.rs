use serde::{Deserialize, Serialize};
use sf_maps::managed::Record;
use sf_maps::{CharacterPart, Result};
use sf_physics::math::{Quat, Vec3};
use sf_physics::{Push, Scene};
use sf_stage::{Wobble, WobbleRotation};

use crate::add_force_by_wobble::AddForceByWobble;
use crate::anatomy::Limb;
use crate::armory::carries;
use crate::fighter::Fighter;
use crate::value_animation::ValueAnimation;
use crate::{FromScript, read};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Wings {
    pub root: usize,
    #[serde(skip)]
    pub at: Option<Vec3>,
    #[serde(skip)]
    pub was_at: Option<Vec3>,
    pub on_the_head: Option<usize>,
    pub add_force_by_wobble: AddForceByWobble,
    pub wobble: Wobble,
    pub value_animation: ValueAnimation,
    pub wobble_rotations: Vec<WobbleRotation>,
}

impl FromScript for Wobble {
    const SCRIPT: &'static str = "Wobble";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            friction: values.number("friction")?,
            movement_multiplier: values.number("movementMultiplier")?,
            input_velocity: values.number("inputVelocity")?,
            current_velocity: values.number("currentVelocity")?,
            current_value: values.number("currentValue")?,
            lerp_back_speed: values.number("lerpBackSpeed")?,
        })
    }
}

impl FromScript for WobbleRotation {
    const SCRIPT: &'static str = "WobbleRotation";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            rotation_amount: values.number("rotationAmount")?,
            save_start_value: values.flag("saveStartValue")?,
            speed: values.number("speed")?,
            ..Self::default()
        })
    }
}

impl Wings {
    pub(crate) fn late_update(&mut self, torso: Vec3) {
        self.was_at = self.at.replace(torso);
    }

    pub(crate) fn read(parts: &[CharacterPart]) -> Result<Self> {
        fn first<S: FromScript>(parts: &[CharacterPart]) -> Result<Option<S>> {
            parts.iter().find_map(|part| read::<S>(part).transpose()).transpose()
        }
        let root = parts.iter().position(|part| carries(part, AddForceByWobble::SCRIPT)).unwrap_or_default();
        let is_on_the_head = |part: &CharacterPart| part.parent == Some(root) && carries(part, "FollowTransform");
        let wobble_rotations = parts.iter().enumerate().filter_map(|(index, part)| {
            let rotation = read::<WobbleRotation>(part).transpose()?;
            let [x, y, z, w] = part.rotation;
            Some(rotation.map(|own| WobbleRotation { part: index, ..own.starting_from(Quat { x, y, z, w }) }))
        });
        Ok(Self {
            root,
            at: None,
            was_at: None,
            on_the_head: parts.iter().position(is_on_the_head),
            wobble_rotations: wobble_rotations.collect::<Result<_>>()?,
            add_force_by_wobble: first(parts)?.unwrap_or_default(),
            wobble: first(parts)?.unwrap_or_default(),
            value_animation: first(parts)?.unwrap_or_default(),
        })
    }

    pub(crate) fn fixed_update(fighter: &mut Fighter, scene: &mut Scene) {
        if fighter.movement_ability.ability.is_none() {
            return;
        }
        let wings = &mut fighter.movement_ability.wings;
        let force = wings.add_force_by_wobble.force(wings.wobble.current_velocity);
        wings.wobble.fixed_update();
        if let Some(rig) = wings.add_force_by_wobble.rig {
            scene.bodies[fighter.bodies[rig]].shove(force, Push::Force);
        }
    }

    pub(crate) fn update(fighter: &mut Fighter, scene: &Scene, seconds: f32) {
        if fighter.movement_ability.ability.is_none() {
            return;
        }
        let upward = scene.bodies[fighter.body(Limb::Torso)].velocity.y;
        let wings = &mut fighter.movement_ability.wings;
        wings.value_animation.update(&mut wings.wobble, seconds);
        wings.value_animation.set_by_velocity(upward);
        wings.wobble_rotations.iter_mut().for_each(|rotation| rotation.update(wings.wobble.current_value, seconds));
    }
}
