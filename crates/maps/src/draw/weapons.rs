use super::{Art, Scene};
use crate::extract::components::{BODY, body};
use crate::extract::hierarchy::{Hierarchy, RawNode};
use crate::managed::Value;
use crate::unity::{Result, fail};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LyingWeapon {
    pub weapon: u8,
    pub vanishes_after_seconds: Option<f32>,
    pub stays_when_taken: bool,
    pub drag: f32,
}

pub struct DroppedWeapon {
    pub scene: Scene,
    pub lying: LyingWeapon,
    pub spins_when_thrown: bool,
}

impl Art {
    pub(super) fn lying_weapon(&self, raw: &RawNode) -> Result<Option<LyingWeapon>> {
        let script = |name: &str| raw.components.iter().find(|part| part.script.as_deref() == Some(name));
        let Some(pick_up) = script("WeaponPickUp") else { return Ok(None) };
        let pick_up = self.settings.read(&self.files, &pick_up.at)?.values;
        let weapon = pick_up.integer("id")?;
        let Ok(weapon) = weapon.try_into() else { return fail(format!("a weapon with the number {weapon}")) };
        let stays_when_taken = pick_up.flag("unEnding")?;
        let mut vanishes_after_seconds = None;
        if let Some(remove) = script("RemoveAfterSeconds").filter(|_| !stays_when_taken) {
            let settings = self.settings.read(&self.files, &remove.at)?;
            if settings.enabled {
                vanishes_after_seconds = Some(settings.values.number("time")?);
            }
        }
        let Some(held) = raw.components.iter().find(|part| part.class == BODY) else {
            return fail("a weapon on the ground without a body");
        };
        let drag = body(held.at.read()?)?.drag;
        Ok(Some(LyingWeapon { weapon, vanishes_after_seconds, stays_when_taken, drag }))
    }

    pub fn dropped_weapons(&mut self) -> Result<Vec<Option<DroppedWeapon>>> {
        let character = self.character_prefab()?;
        let Some(rack) = character.child(0, "Weapons") else { return fail("the character has no weapons") };
        character.nodes[rack].children.iter().map(|held| self.dropped_weapon(&character, *held)).collect()
    }

    fn dropped_weapon(&mut self, character: &Hierarchy, held: usize) -> Result<Option<DroppedWeapon>> {
        let Some(weapon) = character.script(held, "Weapon") else { return Ok(None) };
        let settings = self.settings.read(&self.files, &weapon.at)?.values;
        let Value::Reference(drop) = settings.get("weaponDrop")? else { return fail("a weapon that drops no object") };
        let Some(drop) = self.files.follow(&weapon.at, *drop)? else { return Ok(None) };
        let scene = self.prefab(&drop)?.copy_of(0);
        let Some(lying) = scene.nodes[0].weapon else { return fail("a dropped weapon that cannot be picked up") };
        Ok(Some(DroppedWeapon { scene, lying, spins_when_thrown: settings.flag("spinWhenThrown")? }))
    }
}
