use sf_maps::UnityRandom;
use sf_maps::assets::{Assets, Theme};
use sf_physics::math::{Vec3, vec3};

use crate::error::EditorError;
use crate::level_object::NO_SEED;
use crate::scene::{Level, Scene, Thing, in_words};

#[derive(Clone, Debug)]
pub struct ThemeProps {
    pub theme_name: String,
    pub shall_tile: bool,
    pub back_ground_object: Thing,
    pub ground_material: Option<String>,
    pub theme_material: Option<String>,
    pub vegetation_props: Vec<Thing>,
}

#[derive(Clone, Debug)]
pub struct ResourcesManager {
    pub character_object: Thing,
    pub placeable_objects: Vec<Thing>,
    pub theme_props: Vec<ThemeProps>,
    pub network_spawnable_objects: Vec<Thing>,
}

pub fn theme_in_use(in_the_editor: Option<usize>, last_loaded: Option<usize>) -> Option<usize> {
    in_the_editor.or(last_loaded)
}

impl ResourcesManager {
    pub fn of(assets: &Assets) -> Self {
        let thing = |index: usize| Thing(index as u32);
        let all = |own: &[usize]| own.iter().map(|index| thing(*index)).collect::<Vec<_>>();
        let theme = |own: &Theme| ThemeProps {
            theme_name: own.name.clone(),
            shall_tile: own.shall_tile,
            back_ground_object: thing(own.background),
            ground_material: own.ground_material.clone(),
            theme_material: own.theme_material.clone(),
            vegetation_props: all(&own.vegetation),
        };
        Self {
            character_object: thing(assets.character),
            placeable_objects: all(&assets.placeable),
            theme_props: assets.themes.iter().map(theme).collect(),
            network_spawnable_objects: all(&assets.spawnable),
        }
    }

    pub fn known_theme(&self, theme: i32) -> Result<usize, EditorError> {
        let known = usize::try_from(theme).ok().filter(|theme| *theme < self.theme_props.len());
        known.ok_or(EditorError::NoTheme(theme))
    }

    pub fn get_number_of_themes(&self) -> usize {
        self.theme_props.len()
    }

    pub fn get_theme_name(&self, index: usize) -> &str {
        &self.theme_props[index].theme_name
    }

    pub fn get_theme_material(&self, theme: usize) -> Option<&str> {
        self.theme_props[theme].theme_material.as_deref()
    }

    pub fn add_new_ground(&self, new_block: Thing, theme: usize, scene: &mut impl Scene) -> Result<Thing, EditorError> {
        let position = scene.position(new_block);
        let size = scene.lossy_scale(new_block);
        let half = f64::from(size.y.abs()) / 2.0;
        let top = (f64::from(position.y) + f64::from(half as f32)) as f32;
        let ground = self.get_ground_object(theme, scene);
        let thickness = scene.lossy_scale(ground).y;
        scene.set_local_scale(ground, vec3(1.0, thickness, size.z));
        let half_a_ground = scene.lossy_scale(ground).y / 2.0;
        scene.set_position(ground, vec3(0.2, top - half_a_ground, position.z));
        scene.set_position(new_block, vec3(position.x, position.y - half_a_ground, position.z));
        let height = (f64::from(size.y.abs()) - f64::from(half_a_ground) * 2.0) as f32;
        scene.set_local_scale(new_block, vec3(size.x, height, size.z));
        scene.set_parent(ground, new_block);
        let mut collider = scene.collider(new_block).ok_or(EditorError::NotABlock)?;
        let [thick, high] = [ground, new_block].map(|thing| f64::from(scene.lossy_scale(thing).y));
        collider.center.y = (f64::from(collider.center.y) + thick / 2.0 / high) as f32;
        collider.size.y = (f64::from(collider.size.y) + thick / high.abs()) as f32;
        scene.set_collider(new_block, Some(collider));
        scene.info(format!("Ground Col After: {} : {}", in_words(collider.center), in_words(collider.size)));
        Ok(ground)
    }

    pub fn update_ground_material(&self, ground: Thing, theme: usize, scene: &mut impl Scene) {
        if let Some(material) = &self.theme_props[theme].ground_material {
            scene.set_material(ground, Some(material));
        }
    }

    pub fn update_theme_material(&self, ground: Thing, theme: usize, scene: &mut impl Scene) {
        if let Some(material) = &self.theme_props[theme].theme_material {
            scene.set_material(ground, Some(material));
        }
    }

    pub fn get_random_vegetation_props(&self, theme: usize, random: &mut UnityRandom) -> Vec<Thing> {
        const MOST: i32 = 4;
        let props = &self.theme_props[theme].vegetation_props;
        if props.is_empty() {
            return vec![];
        }
        let count = random.range(1, MOST);
        (0..count).map(|_| props[random.range(0, props.len() as i32) as usize]).collect()
    }

    pub fn get_ground_object(&self, theme: usize, scene: &mut impl Scene) -> Thing {
        let ground = scene.create_cube();
        self.update_ground_material(ground, theme, scene);
        scene.set_collider(ground, None);
        scene.set_local_scale(ground, vec3(1.0, 0.35, 1.0));
        ground
    }

    pub fn get_background(&self, index: usize) -> Thing {
        self.theme_props[index].back_ground_object
    }

    pub fn get_first_object(&self) -> Thing {
        self.placeable_objects[0]
    }

    pub fn get_object_by_name(&self, name: &str, is_case_sensitive: bool, scene: &mut impl Scene) -> Option<Thing> {
        let same = |own: &str| if is_case_sensitive { own == name } else { own.to_lowercase() == name.to_lowercase() };
        let found = self.placeable_objects.iter().find(|own| same(&scene.name(**own))).copied();
        if found.is_none() {
            let text = format!("No object with name: {name} Could be found in the database");
            scene.log(Level::Warning, text);
        }
        found
    }

    pub fn generate_random_theme_props(
        &self,
        new_block: Thing,
        seed: i32,
        theme: usize,
        scene: &mut impl Scene,
    ) -> Result<Vec<Thing>, EditorError> {
        if seed == NO_SEED {
            scene.info("Invalid Seed");
            return Ok(vec![]);
        }
        *scene.random() = UnityRandom::new(seed);
        if !scene.has_a_renderer(new_block) {
            return Err(EditorError::NotABlock);
        }
        scene.set_material(new_block, self.get_theme_material(theme));
        let props = self.get_random_vegetation_props(theme, scene.random());
        let Vec3 { y, z, .. } = scene.position(new_block);
        let spawned = props.into_iter().map(|prop| {
            let rotation = scene.rotation(prop);
            let spawned = scene.copy_at(prop, vec3(1.0, y, z), rotation);
            scene.set_active(spawned, false);
            scene.set_parent(spawned, new_block);
            spawned
        });
        let spawned = spawned.collect();
        *scene.random() = UnityRandom::new(scene.ticks_now() as i32);
        Ok(spawned)
    }
}
