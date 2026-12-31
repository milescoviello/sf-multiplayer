use crate::action::Action;
use crate::dialouge_panel_ui::{Choice, Deed};
use crate::editor::{Done, Editor, Engine};
use crate::editor_load_save::EditorLoadSave;
use crate::editor_ui_base::{EditorUIBase, WindowOpen};
use crate::input::Input;
use crate::level_button_ui::LevelButtonUI;
use crate::publishing::Steam;
use crate::scene::{Scene, Thing};

const INVALID_FILE_NAME_CHARS: &str = "\"<>|:*?\\/";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveNameResultEnum {
    Ok,
    Empty,
    InvalidCharacters,
    Steam,
}

#[derive(Clone, Debug)]
pub struct EditorLoadSaveUI {
    pub save_name: String,
    pub current_loaded_level_text: String,
    pub auto_save_text: String,
    pub autosave_timers: Vec<i32>,
    pub load_grid_is_in_state1: bool,
    pub level_buttons: Vec<LevelButtonUI>,
    load_grid: Thing,
    level_prefab: Thing,
    base: EditorUIBase,
    auto_save_timer: i32,
    autosave_index: usize,
    time_since_auto_save: f32,
}

impl EditorLoadSaveUI {
    pub fn start(load_grid: Thing, level_prefab: Thing, mut autosave_timers: Vec<i32>) -> Self {
        if autosave_timers.is_empty() {
            autosave_timers.push(0);
        }
        Self {
            save_name: String::new(),
            current_loaded_level_text: String::new(),
            auto_save_text: String::new(),
            autosave_timers,
            load_grid_is_in_state1: true,
            level_buttons: vec![],
            load_grid,
            level_prefab,
            base: EditorUIBase::default(),
            auto_save_timer: 0,
            autosave_index: 0,
            time_since_auto_save: 0.0,
        }
    }

    pub fn init_listeners(editor: &mut Editor) {
        editor.managers.levels.add_on_object_added_action(Action::SetHasBeenTouched);
    }

    pub fn update(
        seconds: f32,
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        const SECONDS_OF_A_MINUTE: f64 = 60.0;
        let own = &mut editor.load_save_ui;
        if own.auto_save_timer <= 0 {
            own.time_since_auto_save = own.time_since_auto_save.min(0.0);
            return Ok(());
        }
        own.time_since_auto_save += seconds;
        if f64::from(own.time_since_auto_save) / SECONDS_OF_A_MINUTE > f64::from(own.auto_save_timer) {
            own.time_since_auto_save = 0.0;
            return Self::do_autosave(editor, engine);
        }
        Ok(())
    }

    fn do_autosave(editor: &mut Editor, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
        engine.scene.info("Doing Autosave");
        Self::on_saved_clicked(true, editor, engine)
    }

    pub fn click(
        button: WindowOpen,
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        if !editor.load_save_ui.base.validate(button, editor.managers.inputs.can_use_mouse()) {
            return Ok(());
        }
        match button {
            WindowOpen::Autosave => {
                editor.load_save_ui.on_autosave_clicked();
                Ok(())
            }
            WindowOpen::Save => Self::on_saved_clicked(false, editor, engine),
            WindowOpen::Load => Self::on_load_clicked(editor, engine),
            WindowOpen::Upload => Self::on_upload_clicked(editor, engine),
            WindowOpen::Clear => {
                Self::on_clear_clicked(editor, engine.scene);
                Ok(())
            }
            WindowOpen::None | WindowOpen::GunMenu => Ok(()),
        }
    }

    pub fn on_autosave_clicked(&mut self) {
        self.autosave_index += 1;
        if self.autosave_index >= self.autosave_timers.len() {
            self.autosave_index = 0;
        }
        self.time_since_auto_save = 0.0;
        self.auto_save_timer = self.autosave_timers[self.autosave_index];
        self.auto_save_text = match self.auto_save_timer {
            0 => "AUTOSAVE : OFF".into(),
            minutes => format!("AUTOSAVE : {minutes}MIN"),
        };
    }

    pub fn on_clear_clicked(editor: &mut Editor, scene: &mut impl Scene) {
        let message = "Do You Want To Clear Your Current Level?".into();
        editor.give_choice(yes_or_no_choice(message, Deed::ClearTheLevel, Deed::Nothing), scene);
    }

    pub fn on_save_input_field_select(
        text: &str,
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        engine.scene.info(format!("SelectInputField {text}"));
        let actions = editor.managers.inputs.set_new_keyboard_input_state(false);
        editor.hear(actions, engine)
    }

    pub fn on_save_input_field_de_select(
        text: &str,
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        engine.scene.info(format!("Deselct Inputfield {text}"));
        let actions = editor.managers.inputs.set_new_keyboard_input_state(true);
        editor.hear(actions, engine)
    }

    fn hide_what_no_picture_shows(
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Result<bool, crate::error::EditorError> {
        editor.show_the_map_size(false, engine.scene);
        editor.aspect_of_the_screenshot.scale = true;
        editor.fix_the_aspect_of_the_screenshot(engine.scene);
        let shows_the_grid = editor.creator.get_grid_visibility();
        editor.show_grid(false, engine)?;
        Ok(shows_the_grid)
    }

    fn on_saved_clicked(
        always_overwrite: bool,
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        engine.scene.info("Clicked Save Level!");
        let shows_the_grid = Self::hide_what_no_picture_shows(editor, engine)?;
        let name = editor.load_save_ui.save_name.trim().to_owned();
        let result = Self::validate_level_name(&name);
        if result != SaveNameResultEnum::Ok {
            engine.scene.info(format!("SaveName Error: {result:?}"));
            let message = format!("Save Error: {}", Self::get_error_message(result));
            editor.prompt(message, Deed::Nothing, engine.scene);
        } else if editor.load_save.check_if_overwrite_level(&name) && !always_overwrite {
            let message = format!("Do You Want Do Overwrite Level With Name: {name} ? ");
            editor.give_choice(yes_or_no_choice(message, Deed::Save(name), Deed::DontOverwrite), engine.scene);
        } else {
            Self::save(&name, editor, engine)?;
        }
        editor.show_the_map_size(true, engine.scene);
        editor.show_grid(shows_the_grid, engine)?;
        editor.aspect_of_the_screenshot.scale = false;
        Ok(())
    }

    pub fn save(name: &str, editor: &mut Editor, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
        EditorLoadSave::save_level(name, true, editor, engine)?;
        editor.load_save.set_has_been_touched(false, engine.scene);
        editor.prompt("Save Sucessful!".into(), Deed::Nothing, engine.scene);
        Ok(())
    }

    pub fn update_current_loaded_map(&mut self, load_save: &EditorLoadSave) {
        load_save.current_loaded_map().clone_into(&mut self.save_name);
        load_save.current_loaded_map().clone_into(&mut self.current_loaded_level_text);
    }

    pub fn clear_current_loaded_map(&mut self) {
        self.save_name.clear();
        "New Map".clone_into(&mut self.current_loaded_level_text);
    }

    pub fn validate_level_name(level_name: &str) -> SaveNameResultEnum {
        let is_invalid = |letter: char| letter < ' ' || INVALID_FILE_NAME_CHARS.contains(letter);
        if level_name.is_empty() {
            SaveNameResultEnum::Empty
        } else if level_name.contains(is_invalid) {
            SaveNameResultEnum::InvalidCharacters
        } else {
            SaveNameResultEnum::Ok
        }
    }

    fn on_load_clicked(editor: &mut Editor, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
        engine.scene.info("Clicked Load Level!");
        let opens = editor.load_save_ui.load_grid_is_in_state1;
        if opens {
            Self::populate_grid(editor, engine)?;
        } else {
            editor.load_save_ui.clear_grid(engine.scene);
        }
        editor.load_save_ui.load_grid_is_in_state1 = !opens;
        editor.set_new_input_state(!opens, !opens, engine)
    }

    fn clear_grid(&mut self, scene: &mut impl Scene) {
        self.level_buttons.clear();
        for button in scene.children(self.load_grid) {
            scene.destroy(button);
        }
    }

    pub fn populate_grid(editor: &mut Editor, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
        editor.load_save_ui.clear_grid(engine.scene);
        let folders = editor.maps_loader.load_all_local_maps()?;
        let of_the_workshop = editor.maps_loader.load_all_workshop_maps(engine.steam)?;
        let local = folders.iter().map(|folder| {
            let level_name = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let delete = Deed::Delete(level_name.clone());
            (Deed::Load { level_name: level_name.clone(), publish_id: None }, delete, level_name, false)
        });
        let of_the_workshop = of_the_workshop.into_iter().map(|map| {
            let (level_name, publish_id) = (map.level_name.clone(), Some(map.publish_id));
            let leave = Deed::Unsubscribe(map.publish_id);
            (Deed::Load { level_name: level_name.clone(), publish_id }, leave, level_name, true)
        });
        let own = &mut editor.load_save_ui;
        for (on_click, on_delete, level_name_text, shows_the_workshop_icon) in local.chain(of_the_workshop) {
            let thing = engine.scene.copy_under(own.level_prefab, own.load_grid);
            engine.scene.set_active(thing, true);
            let button = LevelButtonUI { thing, level_name_text, shows_the_workshop_icon, on_click, on_delete };
            own.level_buttons.push(button);
        }
        Ok(())
    }

    pub fn click_a_level(
        index: usize,
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        let load = editor.load_save_ui.level_buttons[index].on_click.clone();
        if !editor.load_save.has_been_touched() {
            return editor.carry_out(load, engine);
        }
        let message = "Loading This Map Will Overwrite Any Unsaved Progress, Continue?".into();
        editor.give_choice(yes_or_no_choice(message, load, Deed::Nothing), engine.scene);
        Ok(())
    }

    pub fn delete_a_level(index: usize, editor: &mut Editor, scene: &mut impl Scene) {
        let button = &editor.load_save_ui.level_buttons[index];
        let (name, deed) = (&button.level_name_text, button.on_delete.clone());
        let message = match deed {
            Deed::Unsubscribe(_) => format!("Do You Want To Unsubscribe From Map: {name} ?"),
            _ => format!("Do You Want To Delete Map: {name} ?"),
        };
        editor.give_choice(yes_or_no_choice(message, deed, Deed::Nothing), scene);
    }

    pub fn load(
        level_name: &str,
        publish_id: Option<u64>,
        editor: &mut Editor,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        editor.load_save_ui.load_grid_is_in_state1 = true;
        if !EditorLoadSave::load_level(level_name, publish_id, editor, engine)? {
            let message = format!("Level {level_name} Could Not Be Loaded!");
            editor.prompt(message, Deed::LetUseTheInputs, engine.scene);
            return Ok(());
        }
        editor.populate_level(engine)?;
        editor.load_save.set_has_been_touched(false, engine.scene);
        editor.load_save_ui.update_current_loaded_map(&editor.load_save);
        if publish_id.is_none() {
            editor.generate_snap_corners_faces(engine);
        }
        editor.set_new_input_state(true, true, engine)
    }

    fn on_upload_clicked(editor: &mut Editor, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
        let shows_the_grid = Self::hide_what_no_picture_shows(editor, engine)?;
        let name = editor.load_save_ui.save_name.trim().to_owned();
        let result = match Self::validate_level_name(&name) {
            _ if !engine.steam.is_initialized() => SaveNameResultEnum::Steam,
            result => result,
        };
        if result != SaveNameResultEnum::Ok {
            engine.scene.info(format!("SaveName Error: {result:?}"));
            let message = format!("Upload Error: {}", Self::get_error_message(result));
            editor.prompt(message, Deed::Nothing, engine.scene);
        } else if EditorLoadSave::check_if_publish_new(editor.workshop_data.published_file_id, engine.scene) {
            let choice = Choice {
                message: format!("Update Existing or Upload New Map: {name} ?"),
                yes: Some((Deed::PublishNew(name.clone()), "PublishNew")),
                no: Some((Deed::PublishUpdate(name), "Update Existing")),
                cancel: Some((Deed::Nothing, "Cancel")),
            };
            editor.give_choice(choice, engine.scene);
        } else {
            editor.set_new_input_state(false, false, engine)?;
            EditorLoadSave::publish_new(&name, editor, engine)?;
        }
        editor.show_grid(shows_the_grid, engine)?;
        editor.show_the_map_size(true, engine.scene);
        Ok(())
    }

    pub fn get_error_message(error: SaveNameResultEnum) -> &'static str {
        match error {
            SaveNameResultEnum::Ok => "",
            SaveNameResultEnum::Empty => "Name Is Empty!",
            SaveNameResultEnum::InvalidCharacters => "Name Contains Invalid Characters!",
            SaveNameResultEnum::Steam => "Steam Is Not Initialized!",
        }
    }
}

fn yes_or_no_choice(message: String, yes: Deed, no: Deed) -> Choice {
    Choice { message, yes: Some((yes, "Yes")), no: Some((no, "No")), cancel: None }
}
