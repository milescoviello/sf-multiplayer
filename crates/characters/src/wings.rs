use serde::{Deserialize, Serialize};
use sf_maps::{CharacterPart, Result};
use sf_physics::{Push, Scene};

use crate::add_force_by_wobble::AddForceByWobble;
use crate::anatomy::Limb;
use crate::fighter::Fighter;
use crate::read;
use crate::value_animation::ValueAnimation;
use crate::wobble::Wobble;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Wings {
    pub add_force_by_wobble: AddForceByWobble,
    pub wobble: Wobble,
    pub value_animation: ValueAnimation,
}

impl Wings {
    pub(crate) fn read(parts: &[CharacterPart]) -> Result<Self> {
        fn first<S: crate::FromScript>(parts: &[CharacterPart]) -> Result<Option<S>> {
            parts.iter().find_map(|part| read::<S>(part).transpose()).transpose()
        }
        Ok(Self {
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
    }
}
