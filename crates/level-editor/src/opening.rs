use std::collections::HashMap;
use std::error::Error;
use std::path::PathBuf;

use sf_game::WorkshopMapsLoader;
use sf_game::aspect_fix::{AspectFix, EditorsMapSize};
use sf_maps::assets::{EditorScene, Setting};

use crate::dialouge_panel_ui::DialougePanelUI;
use crate::editor::{Done, Editor, Engine};
use crate::editor_camera_handler::EditorCameraHandler;
use crate::editor_load_save::EditorLoadSave;
use crate::editor_load_save_ui::EditorLoadSaveUI;
use crate::editor_system_ui::EditorSystemUI;
use crate::editor_tools_ui::EditorToolsUI;
use crate::editor_weapon_ui::{EditorWeaponUI, SelectableWeapon};
use crate::error::EditorError;
use crate::frame::{Frame, Managers};
use crate::input::Input;
use crate::interface_manager::InterfaceManager;
use crate::level_creator::LevelCreator;
use crate::level_editor_input_manager::LevelEditorInputManager;
use crate::level_editor_sound_handler::{Clip, LevelEditorSoundHandler};
use crate::level_manager::LevelManager;
use crate::level_tools_handler::LevelToolsHandler;
use crate::map_size_handler::MapSizeHandler;
use crate::playtesting_ui::PlaytestingUI;
use crate::populate_tool_buttons::PopulateToolButtons;
use crate::publishing::Steam;
use crate::resources_manager::ResourcesManager;
use crate::scene::{Level, Scene, Thing};
use crate::screenshot_handler::ScreenshotCamera;
use crate::theme_buttons_ui::ThemeButtonsUI;
use crate::theme_handler::ThemeHandler;
use crate::welcome_handler;
use crate::workshop_data::WorkshopData;
use crate::workshop_item_creator::WorkshopItemCreator;
use crate::workshop_level_manager::WorkshopLevelManager;
use crate::workshop_state_handler;
use crate::world::{Outside, World};

pub struct Folders {
    pub of_the_player: PathBuf,
    pub of_the_workshop: PathBuf,
}

pub struct OpenEditor<O> {
    pub world: World<O>,
    pub editor: Editor,
    pub tools: PopulateToolButtons,
    pub playtesting: PlaytestingUI,
    pub main_camera: Thing,
    pub pause_camera: Thing,
    pub lamp: Thing,
    aspects: HashMap<Thing, AspectFix>,
    spikes_of_the_frame_before: Vec<Thing>,
    sleeping_welcomes: Vec<Thing>,
}

type Opened<T> = Result<T, Box<dyn Error>>;

struct Wires<'a>(&'a EditorScene);

impl Wires<'_> {
    fn thing(&self, script: &str, field: &str) -> Opened<Thing> {
        Ok(Thing(self.0.thing(script, field)? as u32))
    }

    fn clips(&self, field: &str) -> Opened<Vec<Clip>> {
        Ok(self.0.list("LevelEditorSoundHandler", field)?.iter().map(clip).collect())
    }

    fn clip(&self, field: &str) -> Opened<Clip> {
        Ok(clip(self.0.setting("LevelEditorSoundHandler", field)?))
    }

    fn sounds(&self) -> Opened<LevelEditorSoundHandler> {
        Ok(LevelEditorSoundHandler {
            place_sounds: self.clips("m_PlaceSounds")?,
            drag_sounds: self.clips("m_DragSounds")?,
            change_theme_sound: self.clip("m_ChangeThemeSound")?,
            change_toggle_sound: self.clip("m_ChangeToggleSound")?,
            remove_sounds: self.clips("m_RemoveSounds")?,
            ok_sound: self.clip("m_OkSound")?,
            no_sound: self.clip("m_NoSound")?,
        })
    }

    fn tools_ui(&self) -> Opened<EditorToolsUI> {
        let is_on = |toggle: &str| self.0.is_on("EditorToolsUI", toggle);
        let mut own = EditorToolsUI {
            mirror: is_on("m_MirrorToggle")?,
            snap: is_on("m_SnapToggle")?,
            mirror_rotation: is_on("m_MirrorRotationToggle")?,
            audio: is_on("m_AudioToggle")?,
            mirror_rotation_is_interactable: false,
        };
        own.awake();
        Ok(own)
    }

    fn load_save_ui(&self) -> Opened<EditorLoadSaveUI> {
        let timers = self.0.list("EditorLoadSaveUI", "AutosaveTimers")?.iter().filter_map(|timer| match timer {
            Setting::Number(minutes) => Some(*minutes as i32),
            _ => None,
        });
        let [grid, prefab] = ["m_LoadGrid", "m_LevelPrefab"].map(|field| self.thing("EditorLoadSaveUI", field));
        Ok(EditorLoadSaveUI::start(grid?, prefab?, timers.collect()))
    }
}

fn clip(setting: &Setting) -> Clip {
    match setting {
        Setting::Asset(name) => Some(name.clone()),
        _ => None,
    }
}

fn find_root<O: Outside>(world: &World<O>, name: &str) -> Result<Thing, EditorError> {
    let found = world.roots().into_iter().find(|root| world.name(*root) == name);
    found.ok_or(EditorError::Gone("root of the level editor"))
}

impl Wires<'_> {
    fn managers(&self) -> Opened<Managers> {
        Ok(Managers {
            levels: LevelManager::default(),
            resources: ResourcesManager::of(&self.0.assets),
            tools: LevelToolsHandler::default(),
            inputs: LevelEditorInputManager::default(),
            tools_ui: self.tools_ui()?,
            current_selected_weapon: 0,
            is_dialouge_panel_open: false,
        })
    }

    fn enable_objects_on_awake(&self, scene: &mut impl Scene) -> Opened<()> {
        for object in self.0.list("EnableObjectsOnAwake", "objects")? {
            if let Setting::Thing(thing) = object {
                scene.set_active(Thing(*thing as u32), true);
            }
        }
        Ok(())
    }

    fn dialouge_panel(&self, is_open: &mut bool, scene: &mut impl Scene) -> Opened<DialougePanelUI> {
        let thing = |field| self.thing("DialougePanelUI", field);
        let buttons = [thing("m_YesButton")?, thing("m_NoButton")?, thing("m_CancelButton")?];
        let own = DialougePanelUI::new(thing("m_Panel")?, buttons);
        own.awake(is_open, scene);
        Ok(own)
    }

    fn map_size(&self) -> Opened<MapSizeHandler> {
        let (size, frame) =
            (self.0.number("MapSizeHandler", "mapSize")?, self.thing("MapSizeHandler", "mapSizeFrame")?);
        let mut own = MapSizeHandler::new(size, frame);
        own.start();
        Ok(own)
    }

    fn tools(&self, resources: &ResourcesManager, scene: &mut impl Scene) -> Opened<PopulateToolButtons> {
        let button = self.thing("PopulateToolButtons", "m_ToolButtonPrefab")?;
        let all = Thing(self.0.owner_of("PopulateToolButtons")? as u32);
        Ok(PopulateToolButtons::start(button, all, resources, scene))
    }

    fn weapon_ui(&self, tools: &PopulateToolButtons, scene: &mut impl Scene) -> Opened<EditorWeaponUI> {
        let guns = self.0.assets.weapons.iter();
        let guns = guns.map(|gun| SelectableWeapon { index: gun.index, weapon_name: gun.name.clone() }).collect();
        let (menu, cell) = (self.thing("EditorWeaponUI", "m_GunMenu")?, self.thing("EditorWeaponUI", "m_Cell")?);
        Ok(EditorWeaponUI::start(menu, cell, guns, tools, scene)?)
    }
}

/// An exception ends only the script it came from: the engine notes it and goes on with the next one.
fn note_what_failed(scene: &mut impl Scene, done: Done) {
    if let Err(error) = done {
        scene.log(Level::Error, error.to_string());
    }
}

impl<O: Outside> OpenEditor<O> {
    pub fn open(
        scene: &EditorScene,
        outside: O,
        screen: [i32; 2],
        folders: &Folders,
        (input, steam): (&impl Input, &mut impl Steam),
    ) -> Opened<Self> {
        let wires = Wires(scene);
        let mut world = World::of_the_editor(scene, outside);
        world.screen = screen;
        let mut managers = wires.managers()?;
        wires.enable_objects_on_awake(&mut world)?;
        let drag_window = wires.thing("LevelCreator", "m_DragWindow")?;
        let windows = [drag_window, LevelCreator::awake(drag_window, &mut world)];
        let interface = InterfaceManager::awake(wires.thing("InterfaceManager", "m_UIParent")?, &mut world);
        let mut dialouge_panel = wires.dialouge_panel(&mut managers.is_dialouge_panel_open, &mut world)?;
        let of_the_player = folders.of_the_player.join("CustomLevels");
        let maps_loader = WorkshopMapsLoader::awake(of_the_player, folders.of_the_workshop.clone())?;
        maps_loader.start(steam)?;
        let map = find_root(&world, "Map")?;
        let size_x = scene.number("LevelCreator", "m_SizeX")? as i32;
        let frame =
            &mut Frame { managers: &mut managers, input, scene: &mut world, outside: &mut |_, _: &mut World<O>| {} };
        let mut creator = LevelCreator::start(windows, size_x, map, frame)?;
        let themes = ThemeHandler::start(map, &managers.levels, &managers.resources, &mut world);
        let cameras = find_root(&world, "Cameras")?;
        let find_camera = |name: &str| world.find_below(cameras, name).ok_or(EditorError::Gone("camera"));
        let (main_camera, pause_camera) = (find_camera("Main Camera")?, find_camera("Camera_Pause")?);
        let camera = EditorCameraHandler::start(main_camera, &world);
        let lamp = find_root(&world, "Directional Light")?;
        let mut theme_buttons = ThemeButtonsUI::start(&managers.resources);
        let tools = wires.tools(&managers.resources, &mut world)?;
        let weapon_ui = wires.weapon_ui(&tools, &mut world)?;
        LevelEditorSoundHandler::start(&mut creator, &mut dialouge_panel, &mut theme_buttons);
        let sleeping_welcomes = scene.owners_of("WelcomeHandler").into_iter().map(|own| Thing(own as u32)).collect();
        let object = wires.thing("EditorLoadSaveUI", "m_ScreenShotCameraObject")?;
        let camera_below = world.things_below(object).into_iter().find(|own| world.has_a_camera(*own));
        let screenshot_camera =
            ScreenshotCamera { object, camera: camera_below.ok_or(EditorError::Gone("camera for pictures"))? };
        let aspects = [main_camera, pause_camera].map(|camera| {
            let mut own = AspectFix::default();
            own.scale = scene.grows_with_the_map(camera.0 as usize)?;
            Ok((camera, own))
        });
        let aspects = aspects.into_iter().collect::<Opened<_>>()?;
        let mut editor = Editor {
            managers,
            creator,
            dialouge_panel,
            map_size: wires.map_size()?,
            themes,
            theme_buttons,
            interface,
            load_save: EditorLoadSave::new(&folders.of_the_player.to_string_lossy()),
            load_save_ui: wires.load_save_ui()?,
            weapon_ui,
            system_ui: EditorSystemUI::default(),
            workshop_data: WorkshopData::default(),
            item_creator: WorkshopItemCreator::default(),
            maps_loader,
            workshop_levels: WorkshopLevelManager::default(),
            camera,
            sounds: wires.sounds()?,
            screenshot_camera,
            aspect_of_the_screenshot: AspectFix::default(),
            is_playtest_mode: false,
        };
        EditorLoadSaveUI::init_listeners(&mut editor);
        let mut own = Self {
            world,
            editor,
            tools,
            playtesting: PlaytestingUI::default(),
            main_camera,
            pause_camera,
            lamp,
            aspects,
            spikes_of_the_frame_before: vec![],
            sleeping_welcomes,
        };
        own.wake_the_welcomes();
        Ok(own)
    }

    fn wake_the_welcomes(&mut self) {
        let Self { world, editor, sleeping_welcomes, .. } = self;
        let awake: Vec<_> = sleeping_welcomes.extract_if(.., |own| world.is_active_in_hierarchy(*own)).collect();
        for own in awake {
            welcome_handler::awake(own, &mut editor.creator, world);
        }
    }

    pub fn set_active(&mut self, thing: Thing, on: bool) {
        self.world.set_active(thing, on);
        self.wake_the_welcomes();
    }

    pub fn fixed_update(&mut self) {
        let Self { world, editor, aspects, .. } = self;
        editor.map_size.fixed_update(world);
        let size = EditorsMapSize { map_size: editor.map_size.map_size, is_play_testing: editor.is_playtest_mode };
        for (camera, own) in aspects {
            let half_height = own.update_size(Some(size), world.screen_size(), world.aspect_of(*camera));
            world.set_orthographic_size(*camera, half_height);
        }
        editor.fix_the_aspect_of_the_screenshot(world);
    }

    pub fn go_on_after(&mut self, done: Done) {
        note_what_failed(&mut self.world, done);
    }

    pub fn update(&mut self, seconds: f32, input: &impl Input, steam: &mut impl Steam) {
        let Self { world, editor, playtesting, spikes_of_the_frame_before, .. } = self;
        let start_the_backgrounds = |editor: &Editor, world: &mut World<O>| {
            for (background, start_scale) in world.start_the_backgrounds() {
                editor.map_size.scale_me(background, start_scale, world);
            }
        };
        start_the_backgrounds(editor, world);
        let engine = &mut Engine { input, scene: world, steam };
        let done = editor.update(engine);
        note_what_failed(engine.scene, done);
        editor.map_size.update(editor.is_playtest_mode, input, engine.scene);
        let done = EditorLoadSaveUI::update(seconds, editor, engine);
        note_what_failed(engine.scene, done);
        let done = playtesting.update(editor, engine);
        note_what_failed(engine.scene, done);
        let spikes = engine.scene.turning_spikes().into_iter();
        for (thing, spike) in spikes.filter(|(thing, _)| spikes_of_the_frame_before.contains(thing)) {
            spike.update(thing, engine.scene);
        }
        editor.run_the_coroutines(engine);
        start_the_backgrounds(editor, engine.scene);
        engine.scene.shine_the_lasers();
    }

    pub fn end_the_play_test(&mut self, input: &impl Input, steam: &mut impl Steam) {
        let engine = &mut Engine { input, scene: &mut self.world, steam };
        let done = workshop_state_handler::exit_play_mode(&mut self.editor, engine);
        note_what_failed(engine.scene, done);
    }

    pub fn end_the_frame(&mut self) {
        self.world.end_the_frame();
        self.spikes_of_the_frame_before = self.world.turning_spikes().into_iter().map(|(thing, _)| thing).collect();
    }
}
