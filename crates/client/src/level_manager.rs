use std::cell::RefCell;
use std::rc::Rc;

use sf_maps::editor::{SaveableLevelObject, SaveableWeaponObject};

#[derive(Clone, Debug)]
pub struct LevelObject {
    pub position: [f32; 2],
    pub rotation: [f32; 2],
    pub scale: [f32; 2],
    pub object_id: String,
    pub vegetation_seed: i32,
    pub is_network_object: bool,
    pub network_id: i32,
    pub mirror_object: Option<Rc<RefCell<LevelObject>>>,
}

impl LevelObject {
    pub fn new(
        position: [f32; 2],
        rotation: [f32; 2],
        scale: [f32; 2],
        object_id: &str,
        vegetation_seed: i32,
        is_network_object: bool,
        mirror_object: Option<Rc<RefCell<LevelObject>>>,
    ) -> Self {
        Self {
            position,
            rotation,
            scale,
            object_id: object_id.into(),
            vegetation_seed,
            is_network_object,
            network_id: -1,
            mirror_object,
        }
    }

    pub fn has_mirror_object(&self) -> bool {
        self.mirror_object.is_some()
    }

    pub fn get_saveable_object(&mut self, network_id_setter: &mut i32) -> SaveableLevelObject {
        if self.is_network_object {
            self.network_id = *network_id_setter;
            *network_id_setter += 1;
        }
        SaveableLevelObject {
            position: self.position,
            rotation: self.rotation,
            scale: self.scale,
            object_id: self.object_id.clone(),
            has_mirror_object: self.has_mirror_object(),
            props_seed: self.vegetation_seed,
            network_id: self.network_id,
        }
    }
}

#[derive(Clone, Debug)]
pub struct WeaponObject {
    pub position: [f32; 2],
    pub weapon_index: i32,
    pub network_id: i32,
    pub mirror_object: Option<Rc<RefCell<WeaponObject>>>,
}

impl WeaponObject {
    pub fn new(position: [f32; 2], weapon_index: i32, mirror_object: Option<Rc<RefCell<WeaponObject>>>) -> Self {
        Self { position, weapon_index, network_id: -1, mirror_object }
    }

    pub fn has_mirror_object(&self) -> bool {
        self.mirror_object.is_some()
    }

    pub fn get_saveable_object(&mut self, network_id_setter: &mut i32) -> SaveableWeaponObject {
        self.network_id = *network_id_setter;
        *network_id_setter += 1;
        SaveableWeaponObject {
            position: self.position,
            weapon_index: self.weapon_index,
            has_mirror_object: self.has_mirror_object(),
            network_id: self.network_id,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct LevelManager {
    pub placed_level_objects: Vec<Rc<RefCell<LevelObject>>>,
    pub placed_weapon_objects: Vec<Rc<RefCell<WeaponObject>>>,
    network_id_setter: i32,
}

impl LevelManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_new_placed_level_object(&mut self, new_object: Rc<RefCell<LevelObject>>) {
        self.placed_level_objects.push(new_object);
    }

    pub fn add_new_placed_level_weapon_object(&mut self, new_object: Rc<RefCell<WeaponObject>>) {
        self.placed_weapon_objects.push(new_object);
    }

    pub fn clear_level(&mut self) {
        self.placed_level_objects.clear();
        self.placed_weapon_objects.clear();
    }

    pub fn contains_object(&self, object: &Rc<RefCell<LevelObject>>) -> bool {
        if object.borrow().object_id.eq_ignore_ascii_case("ground") {
            return false;
        }
        self.placed_level_objects.iter().any(|placed| Rc::ptr_eq(placed, object))
    }

    pub fn contains_weapon_object(&self, object: &Rc<RefCell<WeaponObject>>) -> bool {
        self.placed_weapon_objects.iter().any(|placed| Rc::ptr_eq(placed, object))
    }

    pub fn remove_placed_level_object(&mut self, object: &Rc<RefCell<LevelObject>>) -> bool {
        if !self.placed_level_objects.iter().any(|placed| Rc::ptr_eq(placed, object)) {
            return false;
        }
        let mirror = object.borrow().mirror_object.clone();
        if let Some(mirror) = mirror {
            self.placed_level_objects.retain(|placed| !Rc::ptr_eq(placed, &mirror));
        }
        self.placed_level_objects.retain(|placed| !Rc::ptr_eq(placed, object));
        true
    }

    pub fn remove_placed_weapon_object(&mut self, object: &Rc<RefCell<WeaponObject>>) -> bool {
        if !self.placed_weapon_objects.iter().any(|placed| Rc::ptr_eq(placed, object)) {
            return false;
        }
        let mirror = object.borrow().mirror_object.clone();
        if let Some(mirror) = mirror {
            self.placed_weapon_objects.retain(|placed| !Rc::ptr_eq(placed, &mirror));
        }
        self.placed_weapon_objects.retain(|placed| !Rc::ptr_eq(placed, object));
        true
    }

    pub fn get_saveable_level_objects(&mut self) -> Vec<SaveableLevelObject> {
        self.network_id_setter = 0;
        let mut network_id_setter = 0;
        let mut mirrors = Vec::new();
        let mut result = Vec::new();
        for object in &self.placed_level_objects {
            if mirrors.iter().any(|mirror| Rc::ptr_eq(mirror, object)) {
                continue;
            }
            result.push(object.borrow_mut().get_saveable_object(&mut network_id_setter));
            let mirror = object.borrow().mirror_object.clone();
            if let Some(mirror) = mirror {
                mirrors.push(mirror.clone());
                result.push(mirror.borrow_mut().get_saveable_object(&mut network_id_setter));
            }
        }
        self.network_id_setter = network_id_setter;
        result
    }

    pub fn get_saveable_level_weapon_objects(&mut self) -> Vec<SaveableWeaponObject> {
        let mut network_id_setter = self.network_id_setter;
        let mut mirrors = Vec::new();
        let mut result = Vec::new();
        for object in &self.placed_weapon_objects {
            if mirrors.iter().any(|mirror| Rc::ptr_eq(mirror, object)) {
                continue;
            }
            result.push(object.borrow_mut().get_saveable_object(&mut network_id_setter));
            let mirror = object.borrow().mirror_object.clone();
            if let Some(mirror) = mirror {
                mirrors.push(mirror.clone());
                result.push(mirror.borrow_mut().get_saveable_object(&mut network_id_setter));
            }
        }
        self.network_id_setter = network_id_setter;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level_object(id: &str, network: bool, mirror: Option<Rc<RefCell<LevelObject>>>) -> Rc<RefCell<LevelObject>> {
        Rc::new(RefCell::new(LevelObject::new([1.0, 2.0], [3.0, 4.0], [1.0, 1.0], id, -1, network, mirror)))
    }

    fn weapon_object(index: i32, mirror: Option<Rc<RefCell<WeaponObject>>>) -> Rc<RefCell<WeaponObject>> {
        Rc::new(RefCell::new(WeaponObject::new([5.0, 6.0], index, mirror)))
    }

    #[test]
    fn saveable_objects_include_mirrors_and_continue_network_ids() {
        let ground = level_object("GROUND", true, None);
        let mirror = level_object("PLatform", true, None);
        let crate_object = level_object("CRATE", false, Some(mirror.clone()));
        let weapon = weapon_object(2, None);
        let mut manager = LevelManager::new();
        manager.placed_level_objects = vec![ground, crate_object, mirror];
        manager.placed_weapon_objects = vec![weapon];

        let levels = manager.get_saveable_level_objects();
        assert_eq!(levels.len(), 3);
        assert_eq!(
            levels.iter().map(|object| object.object_id.as_str()).collect::<Vec<_>>(),
            ["GROUND", "CRATE", "PLatform"]
        );
        assert_eq!(levels.iter().map(|object| object.network_id).collect::<Vec<_>>(), [0, -1, 1]);
        assert!(levels[1].has_mirror_object);

        let weapons = manager.get_saveable_level_weapon_objects();
        assert_eq!(weapons.len(), 1);
        assert_eq!(weapons[0].network_id, 2);
        assert_eq!(weapons[0].weapon_index, 2);
    }

    #[test]
    fn object_collection_add_contains_remove_and_clear() {
        let ground = level_object("ground", true, None);
        let crate_object = level_object("CRATE", true, None);
        let mirror = level_object("PLatform", true, None);
        crate_object.borrow_mut().mirror_object = Some(mirror.clone());
        let weapon = weapon_object(2, None);
        let mut manager = LevelManager::new();
        manager.add_new_placed_level_object(ground.clone());
        manager.add_new_placed_level_object(crate_object.clone());
        manager.add_new_placed_level_object(mirror.clone());
        manager.add_new_placed_level_weapon_object(weapon.clone());
        assert!(!manager.contains_object(&ground));
        assert!(manager.contains_object(&crate_object));
        assert!(manager.contains_weapon_object(&weapon));
        assert!(manager.remove_placed_level_object(&crate_object));
        assert!(!manager.placed_level_objects.iter().any(|object| Rc::ptr_eq(object, &mirror)));
        assert!(!manager.contains_object(&crate_object));
        assert!(manager.remove_placed_weapon_object(&weapon));
        assert!(!manager.contains_weapon_object(&weapon));
        assert!(!manager.remove_placed_level_object(&crate_object));
        manager.clear_level();
        assert!(manager.placed_level_objects.is_empty());
        assert!(manager.placed_weapon_objects.is_empty());
    }

    #[test]
    fn level_save_resets_the_network_sequence() {
        let object = level_object("GROUND", true, None);
        let mut manager = LevelManager::new();
        manager.placed_level_objects = vec![object];
        assert_eq!(manager.get_saveable_level_objects()[0].network_id, 0);
        manager.placed_weapon_objects = vec![weapon_object(0, None)];
        assert_eq!(manager.get_saveable_level_weapon_objects()[0].network_id, 1);
        assert_eq!(manager.get_saveable_level_objects()[0].network_id, 0);
    }
}
