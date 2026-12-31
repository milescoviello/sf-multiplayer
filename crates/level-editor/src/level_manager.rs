use std::fmt;

use sf_maps::UnityRandom;
use sf_maps::editor::{CustomLevel, SaveableLevelObject, SaveableWeaponObject};
use sf_physics::math::vec3;
use sf_physics::unity::from_euler_degrees;

use crate::action::Action;
use crate::level_object::{LevelObject, LevelObjectId, NO_SEED, WeaponObject, WeaponObjectId, upright};
use crate::resources_manager::{NotABlock, ResourcesManager};
use crate::scene::{Kind, Level, Marked, Scene, Thing, in_words};
use crate::workshop_data::WorkshopData;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopulateError {
    NoLevel,
    NoWeapon(i32),
    NoMirrorObject,
    NoSpawnPoint(usize),
    NotABlock,
}

impl fmt::Display for PopulateError {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoLevel => write!(to, "Level is null!"),
            Self::NoWeapon(index) => write!(to, "Cant find weapon with index: {index}"),
            Self::NoMirrorObject => write!(to, "the mirrored object of the last object is missing"),
            Self::NoSpawnPoint(index) => write!(to, "there is no spawn point {index}"),
            Self::NotABlock => NotABlock.fmt(to),
        }
    }
}

impl std::error::Error for PopulateError {}

impl From<NotABlock> for PopulateError {
    fn from(_: NotABlock) -> Self {
        Self::NotABlock
    }
}

#[derive(Clone, Debug, Default)]
pub struct LevelManager {
    pub theme: usize,
    level_objects: Vec<LevelObject>,
    weapon_objects: Vec<WeaponObject>,
    placed_level_objects: Vec<LevelObjectId>,
    placed_weapon_objects: Vec<WeaponObjectId>,
    spawn_points: Vec<Thing>,
    network_id_setter: i32,
    on_cleared: Vec<Action>,
    on_object_added: Vec<Action>,
}

pub fn generate_new_seed(random: &mut UnityRandom) -> i32 {
    random.range(-i32::MAX, i32::MAX)
}

impl LevelManager {
    pub fn level_object(&self, id: LevelObjectId) -> &LevelObject {
        &self.level_objects[id.0]
    }

    pub fn level_object_mut(&mut self, id: LevelObjectId) -> &mut LevelObject {
        &mut self.level_objects[id.0]
    }

    pub fn weapon_object(&self, id: WeaponObjectId) -> &WeaponObject {
        &self.weapon_objects[id.0]
    }

    pub fn new_level_object(
        &mut self,
        thing: Thing,
        name: &str,
        mirror: Option<LevelObjectId>,
        seed: Option<i32>,
        scene: &mut impl Scene,
    ) -> LevelObjectId {
        let id = LevelObjectId(self.level_objects.len());
        if let Some(mirror) = mirror {
            self.level_object_mut(mirror).mirror_object = Some(id);
        }
        self.level_objects.push(LevelObject::new(thing, name, mirror, seed.unwrap_or(NO_SEED), scene));
        id
    }

    pub fn new_weapon_object(
        &mut self,
        gun: Thing,
        index: i32,
        mirror: Option<WeaponObjectId>,
        scene: &impl Scene,
    ) -> WeaponObjectId {
        let id = WeaponObjectId(self.weapon_objects.len());
        if let Some(mirror) = mirror {
            self.weapon_objects[mirror.0].mirror_object = Some(id);
        }
        self.weapon_objects.push(WeaponObject::new(gun, index, mirror, scene));
        id
    }

    pub fn spawn_points(&self, scene: &impl Scene) -> Vec<[f32; 2]> {
        let places = self.spawn_points.iter().map(|point| scene.position(*point));
        places.map(|place| [place.z, place.y]).collect()
    }

    pub fn add_spawn_point_refs(&mut self, points: Vec<Thing>) {
        self.spawn_points = points;
    }

    pub fn number_of_placed_objects(&self) -> usize {
        self.placed_level_objects.len()
    }

    pub fn placed_level_objects(&self) -> &[LevelObjectId] {
        &self.placed_level_objects
    }

    pub fn placed_weapon_objects(&self) -> &[WeaponObjectId] {
        &self.placed_weapon_objects
    }

    pub fn get_saveable_level_objects(&mut self, scene: &mut impl Scene) -> Vec<SaveableLevelObject> {
        self.network_id_setter = 0;
        let (mut saved, mut mirrors) = (vec![], vec![]);
        for id in self.placed_level_objects.clone() {
            if mirrors.contains(&id) {
                continue;
            }
            let mirror = self.level_object(id).mirror_object;
            mirrors.extend(mirror);
            for own in [Some(id), mirror].into_iter().flatten() {
                saved.push(self.level_objects[own.0].get_saveable_object(&mut self.network_id_setter, scene));
            }
        }
        saved
    }

    pub fn get_saveable_level_weapon_objects(&mut self) -> Vec<SaveableWeaponObject> {
        let (mut saved, mut mirrors) = (vec![], vec![]);
        for id in &self.placed_weapon_objects {
            if mirrors.contains(id) {
                continue;
            }
            let mirror = self.weapon_objects[id.0].mirror_object;
            mirrors.extend(mirror);
            for own in [Some(*id), mirror].into_iter().flatten() {
                saved.push(self.weapon_objects[own.0].get_saveable_object(&mut self.network_id_setter));
            }
        }
        saved
    }

    pub fn add_on_cleared_action(&mut self, action: Action) {
        self.on_cleared.push(action);
    }

    pub fn add_on_object_added_action(&mut self, action: Action) {
        self.on_object_added.push(action);
    }

    #[must_use]
    pub fn add_new_placed_level_object(
        &mut self,
        new: LevelObjectId,
        strip: bool,
        scene: &mut impl Scene,
    ) -> Vec<Action> {
        self.placed_level_objects.push(new);
        let thing = self.level_object(new).visible_object;
        if strip {
            Self::strip_object(thing, scene);
        }
        if let Some(own) = scene.special_behaviour(thing).copied() {
            own.exit(thing, scene);
        }
        self.on_object_added.clone()
    }

    #[must_use]
    pub fn add_new_placed_level_weapon_object(&mut self, new: WeaponObjectId) -> Vec<Action> {
        self.placed_weapon_objects.push(new);
        self.on_object_added.clone()
    }

    pub fn strip_object(thing: Thing, scene: &mut impl Scene) {
        for kind in [Kind::Script, Kind::Joint, Kind::ConstantForce, Kind::Rigidbody] {
            for component in scene.active_components_below(thing, kind) {
                if !scene.is_a_special_behaviour(component) {
                    scene.destroy_a_component(component);
                }
            }
        }
    }

    pub fn contains_object(&self, thing: Thing) -> bool {
        match self.get_level_object_from_game_object(thing) {
            Some(own) => self.level_object(own).id.to_lowercase() != "ground",
            None => self.get_level_weapon_object_from_game_object(thing).is_some(),
        }
    }

    pub fn update_placed_object(&mut self, thing: Thing, scene: &impl Scene) -> bool {
        if let Some(id) = self.get_level_object_from_game_object(thing) {
            let own = self.level_object_mut(id);
            let position = scene.position(thing);
            let [up, along] = own.offset_from_position;
            own.position = [position.y + up, position.z + along];
            own.rotation = upright(scene.degrees(thing));
            return true;
        }
        let weapon = self.get_level_weapon_object_from_game_object(thing);
        if let Some(id) = weapon {
            self.weapon_objects[id.0].init_pos(thing, scene);
        }
        weapon.is_some()
    }

    pub fn remove_placed_level_object(&mut self, thing: Thing, scene: &mut impl Scene) -> bool {
        if let Some(id) = self.get_level_object_from_game_object(thing) {
            if let Some(mirror) = self.level_object(id).mirror_object {
                take_out(&mut self.placed_level_objects, &mirror);
                scene.destroy(self.level_object(mirror).visible_object);
            }
            take_out(&mut self.placed_level_objects, &id);
            scene.destroy(thing);
            return true;
        }
        if let Some(id) = self.get_level_weapon_object_from_game_object(thing) {
            if let Some(mirror) = self.weapon_object(id).mirror_object {
                take_out(&mut self.placed_weapon_objects, &mirror);
                scene.destroy(self.weapon_object(mirror).visible_object);
            }
            take_out(&mut self.placed_weapon_objects, &id);
            scene.destroy(thing);
            return true;
        }
        let name = scene.name(thing);
        if name != "Barriers" {
            scene.log(Level::Error, format!("Could not find object: {name}"));
        }
        false
    }

    fn get_level_weapon_object_from_game_object(&self, thing: Thing) -> Option<WeaponObjectId> {
        self.placed_weapon_objects.iter().copied().find(|id| self.weapon_object(*id).visible_object == thing)
    }

    fn get_level_object_from_game_object(&self, thing: Thing) -> Option<LevelObjectId> {
        self.placed_level_objects.iter().copied().find(|id| self.level_object(*id).visible_object == thing)
    }

    #[must_use]
    pub fn clear_level(&mut self, of_a_new_map: Option<&mut WorkshopData>, scene: &mut impl Scene) -> Vec<Action> {
        for id in std::mem::take(&mut self.placed_level_objects) {
            scene.destroy(self.level_object(id).visible_object);
        }
        for id in std::mem::take(&mut self.placed_weapon_objects) {
            scene.destroy(self.weapon_object(id).visible_object);
        }
        self.level_objects.clear();
        self.weapon_objects.clear();
        for mark in [Marked::WeaponPickUp, Marked::RemoveOnLevelChange, Marked::MapInfo] {
            for thing in scene.all_marked(mark) {
                scene.destroy(thing);
            }
        }
        if let Some(data) = of_a_new_map {
            let preview_image_path = std::mem::take(&mut data.preview_image_path);
            *data = WorkshopData { description: "Woop woop".to_owned(), preview_image_path, ..Default::default() };
        }
        self.on_cleared.clone()
    }

    pub fn set_new_map_theme(&mut self, theme: usize, scene: &mut impl Scene) {
        self.theme = theme;
        scene.info(format!("New Theme Is Set! {theme}"));
    }

    pub fn generate_new_vegetation(
        &mut self,
        resources: &ResourcesManager,
        scene: &mut impl Scene,
    ) -> Result<(), NotABlock> {
        let theme = self.theme;
        for id in self.placed_level_objects.clone() {
            let own = self.level_object_mut(id);
            if own.has_vegetation() {
                let seed = generate_new_seed(scene.random());
                scene.info(format!("New Seed: {seed}"));
                own.add_vegetation_props(seed, resources, theme, scene)?;
                own.update_ground(resources, theme, scene);
            }
        }
        Ok(())
    }

    pub fn get_placed_game_objet(scene: &mut impl Scene) -> Thing {
        scene.create("New Game Object")
    }

    fn get_weapon_object(
        &mut self,
        saved: &SaveableWeaponObject,
        scene: &mut impl Scene,
    ) -> Result<WeaponObjectId, PopulateError> {
        let [up, along] = saved.position;
        let weapon = scene.weapon(saved.weapon_index).ok_or(PopulateError::NoWeapon(saved.weapon_index))?;
        let rotation = scene.rotation(weapon);
        let gun = scene.copy_at(weapon, vec3(0.0, up, along), rotation);
        Self::strip_object(gun, scene);
        Ok(self.new_weapon_object(gun, saved.weapon_index, None, scene))
    }

    fn get_level_object(
        &mut self,
        saved: &SaveableLevelObject,
        mirror: Option<LevelObjectId>,
        resources: &ResourcesManager,
        scene: &mut impl Scene,
    ) -> Result<Option<LevelObjectId>, NotABlock> {
        let position = vec3(0.0, saved.position[0], saved.position[1]);
        let degrees = vec3(saved.rotation[0], saved.rotation[1], 0.0);
        let scale = vec3(1.0, saved.scale[1], saved.scale[0]);
        let Some(of) = resources.get_object_by_name(&saved.object_id, false, scene) else { return Ok(None) };
        let [at, turned, sized] = [position, degrees, scale].map(in_words);
        scene.info(format!("Instatiating new object: {at} : {turned} Scale: {sized}"));
        let thing = scene.copy_at(of, position, from_euler_degrees(degrees.to_array()));
        scene.set_local_scale(thing, scale);
        let name = scene.name(of);
        let id = self.new_level_object(thing, &name, mirror, Some(saved.props_seed), scene);
        let theme = self.theme;
        let own = self.level_object_mut(id);
        if own.has_vegetation() {
            own.add_vegetation_props(saved.props_seed, resources, theme, scene)?;
            own.init_ground(resources, theme, scene)?;
        }
        Ok(Some(id))
    }

    pub fn populate_level(
        &mut self,
        level: Option<&CustomLevel>,
        resources: &ResourcesManager,
        heard: &mut Vec<Action>,
        scene: &mut impl Scene,
    ) -> Result<(), PopulateError> {
        scene.info("Loading Level..");
        let Some(level) = level else {
            scene.log(Level::Error, PopulateError::NoLevel.to_string());
            return Err(PopulateError::NoLevel);
        };
        self.populate_level_objects(&level.objects, resources, heard, scene)?;
        self.populate_spawn_points(&level.spawn_points, scene)?;
        self.populate_weapons(&level.weapons, heard, scene)?;
        scene.info("Successfully loaded level!");
        Ok(())
    }

    fn populate_weapons(
        &mut self,
        objects: &[SaveableWeaponObject],
        heard: &mut Vec<Action>,
        scene: &mut impl Scene,
    ) -> Result<(), PopulateError> {
        let mut objects = objects.iter();
        while let Some(saved) = objects.next() {
            let own = self.get_weapon_object(saved, scene)?;
            heard.extend(self.add_new_placed_level_weapon_object(own));
            let [x, y] = self.weapon_object(own).position.map(|part| sf_runtime::single_with_decimals(part, 1));
            scene.info(format!("Spawning gun at: ({x}, {y})"));
            if saved.has_mirror_object {
                let mirror = objects.next().ok_or(PopulateError::NoMirrorObject)?;
                let mirror = self.get_weapon_object(mirror, scene)?;
                heard.extend(self.add_new_placed_level_weapon_object(mirror));
            }
        }
        Ok(())
    }

    fn populate_spawn_points(&self, points: &[[f32; 2]], scene: &mut impl Scene) -> Result<(), PopulateError> {
        for (index, [x, y]) in points.iter().enumerate() {
            let point = self.spawn_points.get(index).ok_or(PopulateError::NoSpawnPoint(index))?;
            scene.set_position(*point, vec3(-1.0, *y, *x));
        }
        Ok(())
    }

    fn populate_level_objects(
        &mut self,
        objects: &[SaveableLevelObject],
        resources: &ResourcesManager,
        heard: &mut Vec<Action>,
        scene: &mut impl Scene,
    ) -> Result<(), PopulateError> {
        let mut objects = objects.iter();
        while let Some(saved) = objects.next() {
            let Some(own) = self.get_level_object(saved, None, resources, scene)? else { continue };
            let enabled = self.enable_what_waits_for_a_frame(own, scene);
            heard.extend(self.add_new_placed_level_object(own, true, scene));
            if saved.has_mirror_object {
                let mirror = objects.next().ok_or(PopulateError::NoMirrorObject)?;
                let mirror = self.get_level_object(mirror, Some(own), resources, scene)?;
                let mirror = mirror.ok_or(PopulateError::NoMirrorObject)?;
                if enabled && !self.enable_what_waits_for_a_frame(mirror, scene) {
                    return Err(PopulateError::NoMirrorObject);
                }
                heard.extend(self.add_new_placed_level_object(mirror, true, scene));
            }
        }
        Ok(())
    }

    fn enable_what_waits_for_a_frame(&self, own: LevelObjectId, scene: &mut impl Scene) -> bool {
        let waiting = scene.enabled_after_a_frame(self.level_object(own).visible_object);
        if let Some(thing) = waiting {
            scene.set_active(thing, true);
        }
        waiting.is_some()
    }
}

fn take_out<T: PartialEq>(list: &mut Vec<T>, own: &T) {
    if let Some(at) = list.iter().position(|other| other == own) {
        list.remove(at);
    }
}
