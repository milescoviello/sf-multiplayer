use serde::{Deserialize, Serialize};

use super::{Art, Scene};
use crate::extract::hierarchy::{Hierarchy, RawNode};
use crate::managed::{Record, Value};
use crate::unity::{Pointer, Result, fail};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RayCastForward {
    pub speed: f32,
    pub friction: f32,
    pub hard_friction: bool,
    pub mask: u32,
    pub dont_change_mask: bool,
    pub spread: f32,
    pub ignore_players: bool,
    pub ignore_rotation: bool,
    pub only_bosses: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectileCollision {
    pub force: f32,
    pub torso_force: f32,
    pub damage: f32,
    pub seconds_to_reach_full_damage: f32,
    pub hard_damage_scale: bool,
    pub freezes: bool,
    pub seconds_to_destroy_after_collision: f32,
    pub never_stop: bool,
    pub stop_moving_when_hit_something: bool,
    pub give_local_damage_only: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectileBounce {
    pub bounces: i32,
    pub lose_team_on_bounce: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gravity {
    pub amount: f32,
    pub force: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flight {
    pub node: usize,
    pub starts_ahead: Option<f32>,
    pub forward: RayCastForward,
    pub collision: ProjectileCollision,
    pub bounce: Option<ProjectileBounce>,
    pub gravity: Option<Gravity>,
    pub removes_particles: bool,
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
        // The spray names the ice effect as well, but has nothing that answers to it.
        let is_icy = self.enabled_script(raw, "IceEffect")?.is_some();
        let names_the_ice = matches!(collision.get("SpecialEffect")?, Value::Text(effect) if effect == "IceSpecial");
        Ok(Some(Flight {
            node,
            starts_ahead: ahead.map(|ahead| ahead.number("amount")).transpose()?,
            forward: RayCastForward {
                speed: forward.number("speed")?,
                friction: forward.number("friction")?,
                hard_friction: forward.flag("hardFriction")?,
                mask: forward.integer("mask")? as u32,
                dont_change_mask: forward.flag("dontChangeMask")?,
                spread: forward.number("spread")?,
                ignore_players: forward.flag("ignorePlayers")?,
                ignore_rotation: forward.flag("ignoreRotation")?,
                only_bosses: forward.flag("onlyBosses")?,
            },
            collision: ProjectileCollision {
                force: collision.number("force")?,
                torso_force: collision.number("torsoForce")?,
                damage: collision.number("damage")?,
                seconds_to_reach_full_damage: collision.number("secondsToReachFullDamage")?,
                hard_damage_scale: collision.flag("hardDamageScale")?,
                freezes: is_icy && names_the_ice,
                seconds_to_destroy_after_collision: collision.number("secondsToDestroyAfterCollision")?,
                never_stop: collision.flag("neverStop")?,
                stop_moving_when_hit_something: collision.flag("stopMovingWhenHitSomething")?,
                give_local_damage_only: collision.flag("m_GiveLocalDamageOnly")?,
            },
            bounce: bounce.map(|bounce| bounce_of(&bounce)).transpose()?,
            gravity: gravity.map(|gravity| gravity_of(&gravity)).transpose()?,
            removes_particles: self.enabled_script(raw, "RemoveParticles")?.is_some(),
        }))
    }
}

fn bounce_of(bounce: &Record) -> Result<ProjectileBounce> {
    let (bounces, lose_team_on_bounce) = (bounce.integer("bounces")? as i32, bounce.flag("loseTeamOnBounce")?);
    Ok(ProjectileBounce { bounces, lose_team_on_bounce })
}

fn gravity_of(gravity: &Record) -> Result<Gravity> {
    Ok(Gravity { amount: gravity.number("amount")?, force: gravity.number("force")? })
}
