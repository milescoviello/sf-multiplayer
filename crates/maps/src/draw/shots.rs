use serde::{Deserialize, Serialize};

use super::{Art, Scene};
use crate::extract::hierarchy::{Hierarchy, RawNode};
use crate::managed::{Record, Value};
use crate::unity::{Pointer, Result, fail};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flight {
    pub node: usize,
    pub meets_layers: u32,
    pub starts_ahead: Option<f32>,
    pub speed: f32,
    pub friction: f32,
    pub hard_friction: bool,
    pub spread_degrees: f32,
    pub keeps_its_rotation: bool,
    pub passes_players: bool,
    pub hits_only_bosses: bool,
    pub fall_acceleration: f32,
    pub fall_speed: f32,
    pub bounces: u32,
    pub never_stops: bool,
    pub stays_after_a_hit: f32,
    pub vanishes_when_it_hits: bool,
    pub damage: f32,
    pub force: f32,
    pub torso_force: f32,
    pub full_damage_after: f32,
    pub grows_at_once: bool,
    pub freezes: bool,
    pub counts_for_its_victim: bool,
}

pub struct Shot {
    pub scene: Scene,
    pub flights: Vec<Flight>,
    pub seconds: f32,
}

impl Art {
    pub fn shots(&mut self) -> Result<Vec<Option<Shot>>> {
        let character = self.character_prefab()?;
        let Some(rack) = character.child(0, "Weapons") else { return fail("the character has no weapons") };
        character.nodes[rack].children.iter().map(|held| self.shot(&character, *held)).collect()
    }

    fn shot(&mut self, character: &Hierarchy, held: usize) -> Result<Option<Shot>> {
        let Some(weapon) = character.script(held, "Weapon") else { return Ok(None) };
        let settings = self.settings.read(&self.files, &weapon.at)?.values;
        let Value::Reference(shot) = settings.get("projectile")? else { return fail("a weapon that shoots no object") };
        let Some(shot) = self.files.follow(&weapon.at, *shot)? else { return Ok(None) };
        self.shot_of(&shot).map(Some)
    }

    pub(super) fn shot_of(&mut self, prefab: &Pointer) -> Result<Shot> {
        let hierarchy = Hierarchy::prefab(&self.files, prefab)?;
        let mut flights = Vec::new();
        for (node, raw) in hierarchy.nodes.iter().enumerate() {
            flights.extend(self.flight(node, raw)?);
        }
        let seconds = self.enabled_script(&hierarchy.nodes[0], "RemoveAfterSeconds")?;
        let seconds = seconds.map_or(Ok(f32::MAX), |script| script.number("time"))?;
        Ok(Shot { scene: self.read(&hierarchy)?.copy_of(0), flights, seconds })
    }

    fn enabled_script(&self, raw: &RawNode, name: &str) -> Result<Option<Record>> {
        let Some(script) = raw.components.iter().find(|part| part.script.as_deref() == Some(name)) else {
            return Ok(None);
        };
        let settings = self.settings.read(&self.files, &script.at)?;
        Ok(settings.enabled.then_some(settings.values))
    }

    fn flight(&self, node: usize, raw: &RawNode) -> Result<Option<Flight>> {
        let Some(forward) = self.enabled_script(raw, "RayCastForward")? else { return Ok(None) };
        let Some(collision) = self.enabled_script(raw, "ProjectileCollision")? else {
            return fail("a bullet that does nothing where it hits");
        };
        let gravity = self.enabled_script(raw, "Gravity")?;
        let bounce = self.enabled_script(raw, "ProjectileBounce")?;
        let ahead = self.enabled_script(raw, "MoveTransform")?;
        let fall = |name: &str| gravity.as_ref().map_or(Ok(0.0), |gravity| gravity.number(name));
        // The game takes one bounce more than the setting: it lets go of the script when the count falls below zero.
        let bounces = bounce.map_or(Ok(0), |bounce| bounce.integer("bounces").map(|times| times + 1))?;
        // The spray names the ice effect as well, but has nothing that answers to it.
        let is_icy = self.enabled_script(raw, "IceEffect")?.is_some();
        Ok(Some(Flight {
            node,
            meets_layers: forward.integer("mask")? as u32,
            starts_ahead: ahead.map(|ahead| ahead.number("amount")).transpose()?,
            speed: forward.number("speed")?,
            friction: forward.number("friction")?,
            hard_friction: forward.flag("hardFriction")?,
            spread_degrees: forward.number("spread")?,
            keeps_its_rotation: forward.flag("ignoreRotation")?,
            passes_players: forward.flag("ignorePlayers")?,
            hits_only_bosses: forward.flag("onlyBosses")?,
            fall_acceleration: fall("amount")?,
            fall_speed: fall("force")?,
            bounces: bounces.try_into().unwrap_or_default(),
            never_stops: collision.flag("neverStop")?,
            stays_after_a_hit: collision.number("secondsToDestroyAfterCollision")?,
            vanishes_when_it_hits: self.enabled_script(raw, "RemoveParticles")?.is_some(),
            damage: collision.number("damage")?,
            force: collision.number("force")?,
            torso_force: collision.number("torsoForce")?,
            full_damage_after: collision.number("secondsToReachFullDamage")?,
            grows_at_once: collision.flag("hardDamageScale")?,
            freezes: is_icy && matches!(collision.get("SpecialEffect")?, Value::Text(effect) if effect == "IceSpecial"),
            counts_for_its_victim: collision.flag("m_GiveLocalDamageOnly")?,
        }))
    }
}
