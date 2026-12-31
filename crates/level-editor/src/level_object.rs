use std::cmp::Ordering;

use sf_maps::editor::{SaveableLevelObject, SaveableWeaponObject};
use sf_physics::math::{Vec3, vec3};
use sf_runtime::single_to_string;

use crate::error::EditorError;
use crate::level_object_properties::LevelObjectProperties;
use crate::resources_manager::ResourcesManager;
use crate::scene::{Scene, Thing};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LevelObjectId(pub(crate) usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WeaponObjectId(pub(crate) usize);

pub const NO_SEED: i32 = i32::MIN;
const NO_ID: i32 = -1;

#[derive(Clone, Debug, PartialEq)]
pub struct LevelObject {
    pub offset_from_position: [f32; 2],
    pub position: [f32; 2],
    pub rotation: Vec3,
    pub scale: [f32; 2],
    pub id: String,
    pub vegetation_seed: i32,
    pub network_id: i32,
    pub visible_object: Thing,
    pub mirror_object: Option<LevelObjectId>,
    pub object_properties: LevelObjectProperties,
    is_network_object: bool,
    spawned_props: Vec<Thing>,
    attached_ground: Option<Thing>,
}

fn flat(position: Vec3) -> [f32; 2] {
    [position.y, position.z]
}

pub(crate) fn upright(degrees: Vec3) -> Vec3 {
    let is_half_a_turn = |part: f32| part.partial_cmp(&180.0) == Some(Ordering::Equal);
    if is_half_a_turn(degrees.z) && is_half_a_turn(degrees.y) { vec3(-180.0, 0.0, 0.0) } else { degrees }
}

impl LevelObject {
    pub(crate) fn new(
        thing: Thing,
        id: &str,
        mirror: Option<LevelObjectId>,
        seed: i32,
        scene: &mut impl Scene,
    ) -> Self {
        let mut own = Self {
            offset_from_position: [0.0; 2],
            position: [0.0; 2],
            rotation: Vec3::ZERO,
            scale: [0.0; 2],
            id: id.to_owned(),
            vegetation_seed: seed,
            network_id: NO_ID,
            visible_object: thing,
            mirror_object: mirror,
            object_properties: LevelObjectProperties::DEFAULT,
            is_network_object: scene.is_a_network_object(thing),
            spawned_props: vec![],
            attached_ground: None,
        };
        own.init_pos_rot_scale(thing, scene);
        own.object_properties = LevelObjectProperties::get_object_properties_for(id, scene);
        own
    }

    pub fn has_vegetation(&self) -> bool {
        self.vegetation_seed != NO_SEED
    }

    pub fn has_mirror_object(&self) -> bool {
        self.mirror_object.is_some()
    }

    pub fn init_pos_rot_scale(&mut self, thing: Thing, scene: &impl Scene) {
        self.visible_object = thing;
        self.force_update_according_to_object(scene);
        self.rotation = upright(self.rotation);
    }

    pub fn force_update_according_to_object(&mut self, scene: &impl Scene) {
        let thing = self.visible_object;
        self.position = flat(scene.position(thing));
        self.rotation = scene.degrees(thing);
        let scale = scene.local_scale(thing);
        self.scale = [scale.z, scale.y];
    }

    pub fn init_ground(
        &mut self,
        resources: &ResourcesManager,
        theme: usize,
        scene: &mut impl Scene,
    ) -> Result<(), EditorError> {
        let before = scene.position(self.visible_object);
        self.attached_ground = Some(resources.add_new_ground(self.visible_object, theme, scene)?);
        let moved = before - scene.position(self.visible_object);
        self.offset_from_position = [moved.x, moved.y];
        Ok(())
    }

    pub fn add_vegetation_props(
        &mut self,
        seed: i32,
        resources: &ResourcesManager,
        theme: usize,
        scene: &mut impl Scene,
    ) -> Result<(), EditorError> {
        self.clear_vegetation_props(scene);
        self.vegetation_seed = seed;
        if self.has_vegetation() {
            self.spawned_props = resources.generate_random_theme_props(self.visible_object, seed, theme, scene)?;
        }
        Ok(())
    }

    fn clear_vegetation_props(&self, scene: &mut impl Scene) {
        self.spawned_props.iter().for_each(|prop| scene.destroy(*prop));
    }

    pub fn get_saveable_object(&mut self, network_id_setter: &mut i32, scene: &mut impl Scene) -> SaveableLevelObject {
        if self.is_network_object {
            self.network_id = *network_id_setter;
            *network_id_setter += 1;
            scene.info(format!("Setting New NetworkObject With ID: {}", self.network_id));
        }
        let rotation = [self.rotation.x, self.rotation.y];
        let [[x, y], [turned, flipped]] = [self.position, rotation].map(|pair| pair.map(single_to_string));
        scene.info(format!("Retuning SaveableObject: {x} : {y} Rot: {turned} : {flipped}"));
        SaveableLevelObject {
            position: self.position,
            rotation,
            scale: self.scale,
            object_id: self.id.clone(),
            has_mirror_object: self.has_mirror_object(),
            props_seed: self.vegetation_seed,
            network_id: self.network_id,
        }
    }

    pub fn update_ground(&self, resources: &ResourcesManager, theme: usize, scene: &mut impl Scene) {
        if let Some(ground) = self.attached_ground {
            resources.update_ground_material(ground, theme, scene);
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WeaponObject {
    pub position: [f32; 2],
    pub visible_object: Thing,
    pub mirror_object: Option<WeaponObjectId>,
    pub index: i32,
    pub weapon_name: Option<String>,
    pub object_properties: LevelObjectProperties,
}

impl WeaponObject {
    pub(crate) fn new(gun: Thing, index: i32, mirror: Option<WeaponObjectId>, scene: &impl Scene) -> Self {
        let position = flat(scene.position(gun));
        let object_properties = LevelObjectProperties::DEFAULT;
        Self { position, visible_object: gun, mirror_object: mirror, index, weapon_name: None, object_properties }
    }

    pub fn has_mirror_object(&self) -> bool {
        self.mirror_object.is_some()
    }

    pub fn init_pos(&mut self, gun: Thing, scene: &impl Scene) {
        self.position = flat(scene.position(gun));
    }

    pub fn get_saveable_object(&self, network_id_setter: &mut i32) -> SaveableWeaponObject {
        let network_id = *network_id_setter;
        *network_id_setter += 1;
        SaveableWeaponObject {
            position: self.position,
            weapon_index: self.index,
            has_mirror_object: self.has_mirror_object(),
            network_id,
        }
    }
}
