use sf_game::{MapType, MapWrapper, WorkshopMapsLoader};
use sf_maps::editor::{CustomLevel, SaveableLevelObject, SaveableWeaponObject};
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::unity::from_euler_degrees;

use crate::action::Action;
use crate::error::EditorError;
use crate::level_manager::{LevelManager, tell_all};
use crate::level_object_properties::LevelObjectProperties;
use crate::resources_manager::{ResourcesManager, theme_in_use};
use crate::scene::{Scene, Thing};

const BEHIND_THE_LAST_MAP: Vec3 = Vec3 { x: 0.0, y: 0.0, z: -40.0 };
const DEFAULT_MAP_SIZE: f32 = 10.0;
const NOT_OF_THE_NETWORK: i32 = -1;

pub struct Surroundings<'a> {
    pub resources: &'a ResourcesManager,
    pub editor: Option<&'a mut LevelManager>,
    pub is_play_testing: bool,
    pub is_network_match: bool,
}

#[derive(Clone, Debug, Default)]
pub struct WorkshopLevelManager {
    pub last_loaded_level: Option<CustomLevel>,
    map_wrapper: MapWrapper,
    network_id_setter_on_load: i32,
}

impl Surroundings<'_> {
    fn theme(&self, of_the_level: usize) -> usize {
        theme_in_use(self.editor.as_ref().map(|levels| levels.theme), Some(of_the_level)).unwrap_or(of_the_level)
    }
}

impl WorkshopLevelManager {
    fn get_map_data(&self) -> String {
        let data = &self.map_wrapper.map_data;
        match self.map_wrapper.map_type {
            own if own == MapType::Landfall as u8 => "Hej".into(),
            own if own == MapType::CustomLocal as u8 => {
                data.iter().map(|byte| format!("{byte:02X}")).collect::<Vec<_>>().join("-")
            }
            own if own == MapType::CustomOnline as u8 => {
                data.first_chunk::<8>().map(|bytes| u64::from_le_bytes(*bytes).to_string()).unwrap_or_default()
            }
            _ => "Invalid MapType".into(),
        }
    }

    pub fn set_new_loaded_level(&mut self, level: CustomLevel, map_wrapper: MapWrapper) {
        self.last_loaded_level = Some(level);
        self.map_wrapper = map_wrapper;
    }

    pub fn init_current_loaded_level<S: Scene>(
        &mut self,
        playtest: bool,
        mut around: Surroundings<'_>,
        heard: &mut dyn FnMut(Action, &mut S),
        scene: &mut S,
    ) -> Result<(), EditorError> {
        let level = self.last_loaded_level.clone().ok_or(EditorError::NoLevel)?;
        let map = scene.create(&format!("Map_Custom {}", self.get_map_data()));
        let theme = around.resources.known_theme(level.theme)?;
        let background = scene.copy_under(around.resources.get_background(theme), map);
        scene.set_position(background, vec3(10.0, 0.0, 0.0));
        self.network_id_setter_on_load = 0;
        self.spawn_level_objects(map, &level.objects, theme, &mut around, heard, scene)?;
        Self::spawn_weapon_objects(map, &level.weapons, &mut around, heard, scene)?;
        Self::spawn_spawn_points(map, Some(&level.spawn_points), &mut around, heard, scene)?;
        if !playtest {
            scene.set_position(map, BEHIND_THE_LAST_MAP);
        }
        Ok(())
    }

    fn spawn_weapon_objects<S: Scene>(
        map: Thing,
        objects: &[SaveableWeaponObject],
        around: &mut Surroundings<'_>,
        heard: &mut dyn FnMut(Action, &mut S),
        scene: &mut S,
    ) -> Result<(), EditorError> {
        for saved in objects {
            let at = vec3(0.0, saved.position[0], saved.position[1]);
            let index = saved.weapon_index;
            let weapon = scene.weapon(index).ok_or(EditorError::NoWeapon(index))?;
            let gun = scene.copy_at_under(weapon, at, Quat::IDENTITY, map);
            if let Some(levels) = around.editor.as_deref_mut().filter(|_| around.is_play_testing) {
                let own = levels.new_weapon_object(gun, index, None, scene);
                tell_all(levels.add_new_placed_level_weapon_object(own), heard, scene);
            }
            if around.is_network_match && saved.network_id != NOT_OF_THE_NETWORK {
                scene.init_ground_weapon_that_stays(gun);
                let synced = scene.fetch_network_syncable_object(gun);
                scene.init_network_index(synced, saved.network_id as u16);
            }
        }
        Ok(())
    }

    pub fn spawn_spawn_points<S: Scene>(
        map: Thing,
        spawn_points: Option<&[[f32; 2]]>,
        around: &mut Surroundings<'_>,
        heard: &mut dyn FnMut(Action, &mut S),
        scene: &mut S,
    ) -> Result<(), EditorError> {
        const POINTS: usize = 4;
        scene.add_map_info(map);
        if around.is_play_testing {
            return Self::spawn_a_player(spawn_points, around, heard, scene);
        }
        let points = spawn_points.map_or_else(|| vec![[0.0; 2]; POINTS], <[_]>::to_vec);
        for (index, [x, y]) in points.into_iter().enumerate() {
            let point = scene.create(&format!("SpawnPoint{index}"));
            scene.set_position(point, vec3(0.0, y, x));
            if index >= POINTS {
                return Err(EditorError::NoSpawnPoint(index));
            }
            scene.add_spawn_point_to_the_map_info(map, point);
            scene.set_parent(point, map);
        }
        Ok(())
    }

    fn spawn_a_player<S: Scene>(
        spawn_points: Option<&[[f32; 2]]>,
        around: &mut Surroundings<'_>,
        heard: &mut dyn FnMut(Action, &mut S),
        scene: &mut S,
    ) -> Result<(), EditorError> {
        scene.info("Spawning Players...");
        let [x, y] = *spawn_points.and_then(<[_]>::first).ok_or(EditorError::NoSpawnPoint(0))?;
        let player = scene.copy_at(around.resources.character_object, vec3(0.0, y, x), Quat::IDENTITY);
        scene.take_local_control(player);
        scene.info("Spawning Player: 1");
        let name = scene.name(player);
        let levels = around.editor.as_deref_mut().ok_or(EditorError::Gone("level manager"))?;
        let own = levels.new_level_object(player, &name, None, None, scene);
        tell_all(levels.add_new_placed_level_object(own, false, scene), heard, scene);
        Ok(())
    }

    fn spawn_level_objects<S: Scene>(
        &mut self,
        map: Thing,
        objects: &[SaveableLevelObject],
        theme: usize,
        around: &mut Surroundings<'_>,
        heard: &mut dyn FnMut(Action, &mut S),
        scene: &mut S,
    ) -> Result<(), EditorError> {
        for saved in objects {
            let Some(of) = around.resources.get_object_by_name(&saved.object_id, false, scene) else { continue };
            let thing = Self::spawn_one(of, saved, map, scene);
            if saved.has_valid_seed() {
                around.resources.generate_random_theme_props(thing, saved.props_seed, theme, scene)?;
                around.resources.add_new_ground(thing, around.theme(theme), scene)?;
            }
            if let Some(levels) = around.editor.as_deref_mut().filter(|_| around.is_play_testing) {
                let name = scene.name(of);
                let own = levels.new_level_object(thing, &name, None, None, scene);
                tell_all(levels.add_new_placed_level_object(own, false, scene), heard, scene);
            }
            if around.is_network_match {
                for synced in scene.network_syncable_objects_below(thing) {
                    scene.init_network_index(synced, self.network_id_setter_on_load as u16);
                    self.network_id_setter_on_load += 1;
                }
            }
        }
        Ok(())
    }

    fn spawn_one(of: Thing, saved: &SaveableLevelObject, map: Thing, scene: &mut impl Scene) -> Thing {
        let at = vec3(0.0, saved.position[0], saved.position[1]);
        let rotation = from_euler_degrees([saved.rotation[0], saved.rotation[1], 0.0]);
        let thing = scene.copy_at_under(of, at, rotation, map);
        for joint in scene.configurable_joints_below(thing) {
            let size = scene.local_scale(joint.thing);
            let anchor = vec3(size.x * joint.anchor.x, size.y * joint.anchor.y, size.z * joint.anchor.z);
            let connected_anchor = at + scene.transform_direction(thing, anchor);
            let axis = scene.transform_direction(thing, joint.axis);
            scene.set_configurable_joint(joint.component, connected_anchor, axis);
        }
        let properties = LevelObjectProperties::get_object_properties_for(&saved.object_id, scene);
        if properties.has_editor_collider && scene.collider(thing).is_some() {
            scene.set_collider(thing, None);
        }
        scene.set_local_scale(thing, vec3(1.0, saved.scale[1], saved.scale[0]));
        thing
    }

    pub fn load_custom_level(
        &mut self,
        index: &MapWrapper,
        loader: &WorkshopMapsLoader,
        map_size_action: &mut dyn FnMut(f32),
        around: Surroundings<'_>,
        scene: &mut impl Scene,
    ) -> Result<bool, EditorError> {
        if loader.is_downloading {
            scene.info("Maps Is Still Downloading...");
            return Ok(true);
        }
        let level = if index.map_type == MapType::CustomLocal as u8 {
            let folder = index.path().ok_or(EditorError::Gone("path of the map"))?;
            WorkshopMapsLoader::get_workshop_map_on_disk(format!("{folder}/Level.bin").as_ref())?
        } else if index.map_type == MapType::CustomOnline as u8 {
            let map = index.map_data.first_chunk::<8>().ok_or(EditorError::Gone("number of the map"))?;
            loader.get_workshop_map_on_disk_with_id(u64::from_le_bytes(*map))?
        } else {
            return Err(EditorError::NoLevel);
        };
        let Some(level) = level else { return Ok(false) };
        let has_a_size = level.map_size.abs() > 0.0 || level.map_size.is_nan();
        map_size_action(if has_a_size { level.map_size } else { DEFAULT_MAP_SIZE });
        self.set_new_loaded_level(level, index.clone());
        self.init_current_loaded_level(false, around, &mut |_, _| {}, scene)?;
        Ok(true)
    }
}
