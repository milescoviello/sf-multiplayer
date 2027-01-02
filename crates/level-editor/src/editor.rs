use sf_game::aspect_fix::{AspectFix, EditorsMapSize};
use sf_game::{MapWrapper, WorkshopMapsLoader};
use sf_maps::editor::CustomLevel;

use crate::action::Action;
use crate::dialouge_panel_ui::{Choice, Deed, DialougePanelUI};
use crate::editor_camera_handler::EditorCameraHandler;
use crate::editor_load_save::EditorLoadSave;
use crate::editor_load_save_ui::EditorLoadSaveUI;
use crate::editor_system_ui::EditorSystemUI;
use crate::editor_weapon_ui::EditorWeaponUI;
use crate::error::EditorError;
use crate::frame::{Frame, Managers};
use crate::input::Input;
use crate::interface_manager::InterfaceManager;
use crate::level_creator::LevelCreator;
use crate::level_editor_sound_handler::LevelEditorSoundHandler;
use crate::map_size_handler::MapSizeHandler;
use crate::publishing::Steam;
use crate::scene::Scene;
use crate::screenshot_handler::ScreenshotCamera;
use crate::theme_buttons_ui::ThemeButtonsUI;
use crate::theme_handler::ThemeHandler;
use crate::workshop_data::WorkshopData;
use crate::workshop_item_creator::WorkshopItemCreator;
use crate::workshop_level_manager::{Surroundings, WorkshopLevelManager};

pub type Done = Result<(), EditorError>;

pub struct Engine<'a, S: Scene, I: Input, W: Steam> {
    pub input: &'a I,
    pub scene: &'a mut S,
    pub steam: &'a mut W,
}

fn hear_outside(
    load_save: &mut EditorLoadSave,
    sounds: &LevelEditorSoundHandler,
    action: Action,
    scene: &mut impl Scene,
) {
    match action {
        Action::SetHasBeenTouched => load_save.set_has_been_touched(true, scene),
        Action::PlayPlaceSound => sounds.play_place_sound(scene),
        Action::PlayDragSound => sounds.play_drag_sound(scene),
        Action::PlayRemoveSound => sounds.play_remove_sound(scene),
        Action::PlayChangeToggleSound => sounds.play_change_toggle_sound(scene),
        Action::PlayOkSound => sounds.play_ok_sound(scene),
        Action::PlayNoSound => sounds.play_no_sound(scene),
        Action::PlayChangeThemeSound => sounds.play_change_theme_sound(scene),
        Action::GenerateSnapCornersFaces
        | Action::OnMirrorStateChanged
        | Action::OnSnapStateChanged
        | Action::OnToolChanged
        | Action::OnMapGridSnapChanged
        | Action::OnInputStateChanged => unreachable!("the creator hears {action:?} itself"),
    }
}

pub struct Editor {
    pub managers: Managers,
    pub creator: LevelCreator,
    pub dialouge_panel: DialougePanelUI,
    pub map_size: MapSizeHandler,
    pub themes: ThemeHandler,
    pub theme_buttons: ThemeButtonsUI,
    pub interface: InterfaceManager,
    pub load_save: EditorLoadSave,
    pub load_save_ui: EditorLoadSaveUI,
    pub weapon_ui: EditorWeaponUI,
    pub system_ui: EditorSystemUI,
    pub workshop_data: WorkshopData,
    pub item_creator: WorkshopItemCreator,
    pub maps_loader: WorkshopMapsLoader,
    pub workshop_levels: WorkshopLevelManager,
    pub camera: EditorCameraHandler,
    pub sounds: LevelEditorSoundHandler,
    pub screenshot_camera: ScreenshotCamera,
    pub aspect_of_the_screenshot: AspectFix,
    pub is_playtest_mode: bool,
}

impl Editor {
    pub fn with_the_creator<S: Scene, I: Input, W: Steam, T>(
        &mut self,
        engine: &mut Engine<'_, S, I, W>,
        does: impl FnOnce(&mut LevelCreator, &mut Frame<'_, S, I>) -> T,
    ) -> T {
        let Self { managers, creator, load_save, sounds, .. } = self;
        let outside = &mut |action, scene: &mut S| hear_outside(load_save, sounds, action, scene);
        does(creator, &mut Frame { managers, input: engine.input, scene: engine.scene, outside })
    }

    pub fn hear(&mut self, actions: Vec<Action>, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
        self.with_the_creator(engine, |creator, frame| creator.hear(actions, frame))
    }

    pub fn update(&mut self, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
        self.with_the_creator(engine, LevelCreator::update)
    }

    pub fn run_the_coroutines(&mut self, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) {
        self.with_the_creator(engine, LevelCreator::run_the_coroutines);
    }

    pub fn show_grid(&mut self, show: bool, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
        self.with_the_creator(engine, |creator, frame| creator.show_grid(show, frame))
    }

    pub fn set_new_input_state(
        &mut self,
        can_use_mouse: bool,
        can_use_keyboard: bool,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        let actions = self.managers.inputs.set_new_input_state(can_use_mouse, can_use_keyboard);
        self.hear(actions, engine)
    }

    pub fn clear_level(
        &mut self,
        is_a_new_map: bool,
        engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>,
    ) -> Done {
        let data = is_a_new_map.then_some(&mut self.workshop_data);
        let actions = self.managers.levels.clear_level(data, engine.scene);
        self.hear(actions, engine)
    }

    pub fn populate_level(&mut self, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
        let (levels, resources) = (&mut self.managers.levels, &self.managers.resources);
        let level = self.workshop_levels.last_loaded_level.as_ref();
        let heard = &mut |action, scene: &mut _| hear_outside(&mut self.load_save, &self.sounds, action, scene);
        levels.populate_level(level, resources, heard, engine.scene)
    }

    pub fn generate_snap_corners_faces(&mut self, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) {
        self.with_the_creator(engine, LevelCreator::generate_snap_corners_faces);
    }

    pub fn end_the_play_test(&mut self, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) {
        self.with_the_creator(engine, LevelCreator::on_play_test_ended);
    }

    pub fn set_new_loaded_level(&mut self, level: CustomLevel, scene: &mut impl Scene) -> Done {
        let theme = level.theme;
        self.workshop_levels.set_new_loaded_level(level, MapWrapper::default());
        let theme = self.managers.resources.known_theme(theme)?;
        ThemeButtonsUI::set_new_theme(theme, self, scene);
        Ok(())
    }

    pub fn show_the_map_size(&self, show: bool, scene: &mut impl Scene) {
        let root = scene.root(self.map_size.map_size_frame);
        scene.set_active(root, show);
    }

    pub fn fix_the_aspect_of_the_screenshot(&mut self, scene: &mut impl Scene) {
        let size = EditorsMapSize { map_size: self.map_size.map_size, is_play_testing: self.is_playtest_mode };
        let (screen, aspect) = (scene.screen_size(), scene.aspect_of(self.screenshot_camera.camera));
        let height = self.aspect_of_the_screenshot.update_size(Some(size), screen, aspect);
        scene.set_orthographic_size(self.screenshot_camera.camera, height);
    }

    pub fn give_choice(&mut self, choice: Choice, scene: &mut impl Scene) {
        self.dialouge_panel.give_choice(choice, &mut self.managers.is_dialouge_panel_open, scene);
    }

    pub fn prompt(&mut self, message: String, ok_action: Deed, scene: &mut impl Scene) {
        self.dialouge_panel.prompt(message, ok_action, &mut self.managers.is_dialouge_panel_open, scene);
    }

    pub fn message(&mut self, message: &str, scene: &mut impl Scene) {
        self.dialouge_panel.message(message, &mut self.managers.is_dialouge_panel_open, scene);
    }

    pub fn carry_out(&mut self, deed: Deed, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
        match deed {
            Deed::Nothing => Ok(()),
            Deed::DontOverwrite => {
                engine.scene.info("Dont Overwrite!");
                Ok(())
            }
            Deed::Save(name) => EditorLoadSaveUI::save(&name, self, engine),
            Deed::ClearTheLevel => {
                self.clear_level(true, engine)?;
                self.load_save_ui.clear_current_loaded_map();
                Ok(())
            }
            Deed::LetUseTheInputs => self.set_new_input_state(true, true, engine),
            Deed::Load { level_name, publish_id } => EditorLoadSaveUI::load(&level_name, publish_id, self, engine),
            Deed::Delete(name) => {
                self.load_save.delete_level(&name, engine.scene)?;
                EditorLoadSaveUI::populate_grid(self, engine)
            }
            Deed::Unsubscribe(item) => {
                self.maps_loader.delete_workshop_map(item, engine.steam);
                Ok(())
            }
            Deed::PublishNew(name) => {
                self.show_the_map_size(false, engine.scene);
                self.set_new_input_state(false, false, engine)?;
                EditorLoadSave::publish_new(&name, self, engine)
            }
            Deed::PublishUpdate(name) => {
                self.show_the_map_size(false, engine.scene);
                self.set_new_input_state(false, false, engine)?;
                EditorLoadSave::publish_update(&name, self, engine)
            }
            Deed::OpenWebPage(page) => {
                engine.steam.activate_game_overlay_to_web_page(&page);
                Ok(())
            }
            Deed::Quit => {
                EditorSystemUI::quit(self, engine.scene);
                Ok(())
            }
        }
    }

    pub fn forget_the_published_folder(&mut self, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
        let data = &mut self.workshop_data;
        engine.scene.info(format!("Trying To Delete directory: {}", data.directory_path));
        std::fs::remove_dir_all(&data.directory_path)?;
        data.is_new = true;
        data.directory_path.clear();
        data.path.clear();
        self.load_save.set_has_been_touched(false, engine.scene);
        self.set_new_input_state(true, true, engine)
    }

    pub fn play_the_level(&mut self, scene: &mut impl Scene) -> Done {
        let around = Surroundings {
            resources: &self.managers.resources,
            editor: Some(&mut self.managers.levels),
            is_play_testing: true,
            is_network_match: false,
        };
        let heard = &mut |action, scene: &mut _| hear_outside(&mut self.load_save, &self.sounds, action, scene);
        self.workshop_levels.init_current_loaded_level(true, around, heard, scene)
    }

    pub fn on_un_subscribed(&mut self, engine: &mut Engine<'_, impl Scene, impl Input, impl Steam>) -> Done {
        for _ in 0..self.maps_loader.on_un_subscribed() {
            EditorLoadSaveUI::populate_grid(self, engine)?;
        }
        Ok(())
    }
}
