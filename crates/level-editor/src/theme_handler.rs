use sf_physics::math::vec3;

use crate::error::EditorError;
use crate::level_manager::LevelManager;
use crate::resources_manager::ResourcesManager;
use crate::scene::{Scene, Thing};

#[derive(Clone, Copy, Debug)]
pub struct ThemeHandler {
    map_object: Thing,
    background_object: Option<Thing>,
}

impl ThemeHandler {
    pub fn start(
        map_object: Thing,
        levels: &LevelManager,
        resources: &ResourcesManager,
        scene: &mut impl Scene,
    ) -> Self {
        let mut own = Self { map_object, background_object: None };
        own.init_background(levels, resources, scene);
        own
    }

    fn init_background(&mut self, levels: &LevelManager, resources: &ResourcesManager, scene: &mut impl Scene) {
        let background = resources.get_background(levels.current_map_settings.theme);
        if let Some(old) = self.background_object {
            scene.destroy(old);
        }
        let made = scene.copy_under(background, self.map_object);
        scene.set_local_position(made, vec3(10.0, 0.0, 0.0));
        self.background_object = Some(made);
    }

    pub fn set_new_background(
        &mut self,
        index: usize,
        levels: &mut LevelManager,
        resources: &ResourcesManager,
        scene: &mut impl Scene,
    ) {
        levels.set_new_map_theme(index, scene);
        self.init_background(levels, resources, scene);
    }

    pub fn change_background(
        &mut self,
        index: usize,
        levels: &mut LevelManager,
        resources: &ResourcesManager,
        scene: &mut impl Scene,
    ) -> Result<(), EditorError> {
        levels.set_new_map_theme(index, scene);
        levels.generate_new_vegetation(resources, scene)?;
        self.init_background(levels, resources, scene);
        Ok(())
    }

    pub fn generate_new_theme_props(
        levels: &mut LevelManager,
        resources: &ResourcesManager,
        scene: &mut impl Scene,
    ) -> Result<(), EditorError> {
        levels.generate_new_vegetation(resources, scene)
    }
}
