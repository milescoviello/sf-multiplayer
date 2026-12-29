use super::{Art, Scene};
use crate::extract::hierarchy::Hierarchy;
use crate::managed::Value;
use crate::unity::{Result, fail};

impl Art {
    pub fn dropped_weapons(&mut self) -> Result<Vec<Option<Scene>>> {
        let character = self.character_prefab()?;
        let Some(rack) = character.child(0, "Weapons") else { return fail("the character has no weapons") };
        character.nodes[rack].children.iter().map(|held| self.dropped_weapon(&character, *held)).collect()
    }

    fn dropped_weapon(&mut self, character: &Hierarchy, held: usize) -> Result<Option<Scene>> {
        let Some(weapon) = character.script(held, "Weapon") else { return Ok(None) };
        let settings = self.settings.read(&self.files, &weapon.at)?.values;
        let Value::Reference(drop) = settings.get("weaponDrop")? else { return fail("a weapon that drops no object") };
        let Some(drop) = self.files.follow(&weapon.at, *drop)? else { return Ok(None) };
        Ok(Some(self.prefab(&drop)?.copy_of(0)))
    }
}
