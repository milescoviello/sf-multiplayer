use std::fs;
use std::path::Path;

use sf_maps::editor::{CustomLevel, read_custom_level, write_custom_level};

use crate::editor::{Done, Editor, Engine};
use crate::error::EditorError;
use crate::input::Input;
use crate::publishing::Steam;
use crate::scene::{Level, Scene, yes_or_no};
use crate::screenshot_handler::capture_screenshot;
use crate::workshop_item_creator::{AfterTheUpdate, ToUpload};

pub const PLAYTEST: &str = "temp";
const DESCRIPTION: &str = "Woop woop";
const NEW_ITEM: u64 = 0;

#[derive(Clone, Debug)]
pub struct EditorLoadSave {
    loaded_level_path: String,
    has_been_touched: bool,
    save_path: String,
}

impl EditorLoadSave {
    pub fn new(persistent_data_path: &str) -> Self {
        let save_path = format!("{persistent_data_path}/CustomLevels/");
        Self { loaded_level_path: String::new(), has_been_touched: false, save_path }
    }

    pub fn current_loaded_map(&self) -> &str {
        &self.loaded_level_path
    }

    pub fn has_been_touched(&self) -> bool {
        self.has_been_touched
    }

    fn folder_of(&self, level_name: &str) -> String {
        format!("{}{level_name}", self.save_path)
    }

    pub fn check_if_overwrite_level(&self, level_name: &str) -> bool {
        let is_another = self.loaded_level_path != level_name;
        level_name != PLAYTEST && is_another && Path::new(&self.folder_of(level_name)).is_dir()
    }

    pub fn check_if_publish_new(published_file_id: u64, scene: &mut impl Scene) -> bool {
        scene.info(format!("Checking if can be updated: {published_file_id}"));
        published_file_id != NEW_ITEM
    }

    pub fn publish_update(
        level_name: &str,
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        engine.scene.info("Publishing Update");
        Self::save_and_publish(level_name, editor, engine)
    }

    pub fn publish_new(
        level_name: &str,
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        engine.scene.info("Publishing new...");
        editor.workshop_data.published_file_id = NEW_ITEM;
        Self::save_and_publish(level_name, editor, engine)
    }

    fn save_and_publish(
        level_name: &str,
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        Self::save_level(level_name, false, editor, engine)?;
        let is_new = editor.workshop_data.published_file_id == NEW_ITEM;
        editor.message(if is_new { "Uploading..." } else { "Updating..." }, engine.scene);
        let data = &editor.workshop_data;
        let (path, description) = (data.path.clone(), data.description.clone());
        let item = ToUpload { path, level_name: level_name.to_owned(), description };
        let creator = &mut editor.item_creator;
        if is_new {
            creator.upload(item, engine.steam, engine.scene);
        } else {
            let (id, preview) = (data.published_file_id, &data.preview_image_path);
            creator.update_item(id, &item, preview.as_deref(), engine.steam, engine.scene)?;
        }
        creator.on_item_updated_action(AfterTheUpdate::ForgetTheFolder);
        Ok(())
    }

    fn make_the_folder(&self, level_name: &str, scene: &mut impl Scene) -> std::io::Result<String> {
        self.check_workshop_folder()?;
        let folder = self.folder_of(level_name);
        if level_name == PLAYTEST && Path::new(&folder).is_dir() {
            scene.info("Temp folder was already found? Did this not get deleted, Deleting and creating a fresh one!");
            fs::remove_dir_all(&folder)?;
        }
        fs::create_dir_all(&folder)?;
        Ok(folder)
    }

    pub fn save_level(
        level_name: &str,
        updates_the_current_map: bool,
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        let own = &editor.load_save;
        let is_new = yes_or_no(level_name != own.loaded_level_path);
        engine.scene.info(format!("Saving... IsNewMap? {is_new}"));
        let folder = own.make_the_folder(level_name, engine.scene)?;
        let levels = &mut editor.managers.levels;
        let level = CustomLevel {
            objects: levels.get_saveable_level_objects(engine.scene),
            weapons: levels.get_saveable_level_weapon_objects(),
            spawn_points: levels.spawn_points(engine.scene),
            theme: levels.current_map_settings.theme as i32,
            map_size: editor.map_size.map_size,
            version: None,
        };
        engine.scene.info(format!("Saving Level With Theme: {}", level.theme));
        let file = format!("{folder}/Level.bin");
        if !Self::serialize_level(&file, &level, engine.scene) {
            engine.scene.log(Level::Error, "Failed to save level!".into());
            return Ok(());
        }
        let data = &mut editor.workshop_data;
        level_name.clone_into(&mut data.level_name);
        DESCRIPTION.clone_into(&mut data.description);
        data.path.clone_from(&file);
        data.directory_path.clone_from(&folder);
        if level_name != PLAYTEST {
            let picture = format!("{folder}/ScreenShot.png");
            capture_screenshot(&picture, editor.screenshot_camera, engine.scene)?;
            data.preview_image_path = Some(picture);
            level_name.clone_into(&mut editor.load_save.loaded_level_path);
        }
        if updates_the_current_map {
            editor.load_save_ui.update_current_loaded_map(&editor.load_save);
        }
        let (objects, weapons) = (level.objects.len(), level.weapons.len());
        engine.scene.info(format!("Succesully Saved Level with: {objects} Objects! And: {weapons} Objects! {file}"));
        Ok(())
    }

    pub fn load_level(
        level_name: &str,
        publish_id: Option<u64>,
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Result<bool, EditorError> {
        let directory = match publish_id {
            Some(id) => editor.maps_loader.workshop_path.join(id.to_string()).to_string_lossy().into_owned(),
            None => editor.load_save.folder_of(level_name),
        };
        Self::load_level_internal(level_name, &directory, publish_id.unwrap_or(NEW_ITEM), editor, engine)
    }

    pub fn set_has_been_touched(&mut self, touched: bool, scene: &mut impl Scene) {
        scene.info(format!("HasBeenTOuched: {}", yes_or_no(touched)));
        self.has_been_touched = touched;
    }

    fn load_level_internal(
        level_name: &str,
        directory: &str,
        publish_id: u64,
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Result<bool, EditorError> {
        let path = format!("{directory}/Level.bin");
        let Some(level) = Self::deserialize_level(&path, engine.scene) else { return Ok(false) };
        editor.clear_level(false, engine)?;
        level_name.clone_into(&mut editor.load_save.loaded_level_path);
        editor.map_size.load_size(level.map_size, engine.scene);
        editor.set_new_loaded_level(level, engine.scene)?;
        let data = &mut editor.workshop_data;
        level_name.clone_into(&mut data.level_name);
        DESCRIPTION.clone_into(&mut data.description);
        data.path = path;
        directory.clone_into(&mut data.directory_path);
        data.published_file_id = publish_id;
        data.is_new = false;
        Ok(true)
    }

    pub fn delete_level(&self, level_name: &str, scene: &mut impl Scene) -> std::io::Result<()> {
        let folder = self.folder_of(level_name);
        fs::remove_dir_all(&folder)?;
        scene.info(format!("Deleting Level: {folder}"));
        Ok(())
    }

    fn check_workshop_folder(&self) -> std::io::Result<()> {
        fs::create_dir_all(&self.save_path)
    }

    pub fn deserialize_level(path: &str, scene: &mut impl Scene) -> Option<CustomLevel> {
        let read = fs::read(path).map_err(|error| error.to_string());
        match read.and_then(|bytes| read_custom_level(&bytes).map_err(|error| error.to_string())) {
            Ok(level) => Some(level),
            Err(error) => {
                let text = format!("An error occured while trying to load workshop maps: {error}");
                scene.log(Level::Error, text);
                None
            }
        }
    }

    pub fn serialize_level(path: &str, level: &CustomLevel, scene: &mut impl Scene) -> bool {
        let bytes = write_custom_level(level).map_err(|error| error.to_string());
        let written = bytes.and_then(|bytes| fs::write(path, bytes).map_err(|error| error.to_string()));
        if let Err(error) = &written {
            let text = format!("An error occured while trying to save workshop maps: {error}");
            scene.log(Level::Error, text);
        }
        written.is_ok()
    }
}
