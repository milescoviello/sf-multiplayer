use std::fs;
use std::path::{Path, PathBuf};

use sf_game::WorkshopMapsLoader;
use sf_game::aspect_fix::AspectFix;
use sf_game::workshop::{ItemDetails, ItemState, Items, QueryCompleted, Workshop as Shopping};
use sf_incontrol::KeyCode;
use sf_level_editor::dialouge_panel_ui::{Choice, Deed, DialougePanelUI};
use sf_level_editor::editor::{Editor, Engine};
use sf_level_editor::editor_camera_handler::EditorCameraHandler;
use sf_level_editor::editor_load_save::EditorLoadSave;
use sf_level_editor::editor_load_save_ui::EditorLoadSaveUI;
use sf_level_editor::editor_system_ui::EditorSystemUI;
use sf_level_editor::editor_ui_base::WindowOpen;
use sf_level_editor::editor_weapon_ui::{EditorWeaponUI, SelectableWeapon};
use sf_level_editor::error::EditorError;
use sf_level_editor::frame::Frame;
use sf_level_editor::interface_manager::InterfaceManager;
use sf_level_editor::level_creator::LevelCreator;
use sf_level_editor::level_editor_sound_handler::LevelEditorSoundHandler;
use sf_level_editor::level_manager::generate_new_seed;
use sf_level_editor::map_size_handler::{DEFAULT_MAP_SIZE, MapSizeHandler};
use sf_level_editor::playtesting_ui::PlaytestingUI;
use sf_level_editor::populate_tool_buttons::PopulateToolButtons;
use sf_level_editor::publishing::Steam;
use sf_level_editor::scene::{Scene, Thing};
use sf_level_editor::screenshot_handler::ScreenshotCamera;
use sf_level_editor::theme_buttons_ui::{ThemeButton, ThemeButtonsUI};
use sf_level_editor::theme_handler::ThemeHandler;
use sf_level_editor::welcome_handler;
use sf_level_editor::workshop_data::WorkshopData;
use sf_level_editor::workshop_item_creator::{ItemCreated, RESULT_OK, WorkshopItemCreator};
use sf_level_editor::workshop_level_manager::WorkshopLevelManager;
use sf_maps::editor::{CustomLevel, SaveableLevelObject, SaveableWeaponObject, write_custom_level};
use sf_physics::math::vec3;

use crate::answers::{Answers, compare, list, yes};
use crate::creator::{Workshop, press};
use crate::dice::{Dice, fingerprint};
use crate::levels::{copy, prefab, tell_the_level};
use crate::stage::{Desk, Said, Stage, bits, somewhere};

const FAILED: &str = "k_EResultFail";
const RESULTS: [&str; 3] = [RESULT_OK, RESULT_OK, FAILED];
const FIRST_MAP: u64 = 1_000_001;

pub struct Shop {
    pub said: Said,
    pub is_initialized: bool,
    pub folder: String,
}

impl Shop {
    fn tell(&self, what: &str, text: &str) {
        self.said.push(format!("{what} {}", text.replace(&self.folder, "C:/sf-workshop")));
    }
}

impl Items for Shop {
    fn item_state(&self, _: u64) -> ItemState {
        ItemState::INSTALLED | ItemState::SUBSCRIBED
    }

    fn download_item(&mut self, item: u64, high_priority: bool) -> bool {
        self.said.push(format!("downloads {item} {}", yes(high_priority)));
        true
    }
}

impl Shopping for Shop {
    fn is_initialized(&self) -> bool {
        self.is_initialized
    }

    fn app_id(&self) -> u32 {
        674_940
    }

    fn subscribed_items(&self) -> Vec<u64> {
        vec![]
    }

    fn subscribe_item(&mut self, item: u64) {
        self.said.push(format!("subscribes to {item}"));
    }

    fn unsubscribe_item(&mut self, item: u64) {
        self.said.push(format!("unsubscribes from {item}"));
    }

    fn query_details(&mut self, items: &[u64]) {
        self.said.push(format!("asks about {}", list(items)));
    }

    fn query_result(&mut self, _: u64, index: u32) -> Option<ItemDetails> {
        let publish_id = FIRST_MAP + u64::from(index);
        Some(ItemDetails { publish_id, title: format!("shop {index}"), ..ItemDetails::default() })
    }

    fn download_file(&mut self, file: u64, priority: u32) {
        self.said.push(format!("loads {file} {priority}"));
    }

    fn read_file(&mut self, file: u64, _: usize) -> Vec<u8> {
        panic!("nobody reads {file}")
    }
}

impl Steam for Shop {
    fn create_item(&mut self) {
        self.said.push(format!("creates an item {} 0", self.app_id()));
    }

    fn start_item_update(&mut self, item: u64) -> u64 {
        self.said.push(format!("starts to update {item}"));
        7
    }

    fn set_item_title(&mut self, _: u64, title: &str) {
        self.tell("title", title);
    }

    fn set_item_description(&mut self, _: u64, description: &str) {
        self.tell("description", description);
    }

    fn set_item_content(&mut self, _: u64, path: &str) {
        self.tell("content", path);
    }

    fn set_item_preview(&mut self, _: u64, path: &str) {
        self.tell("preview", path);
    }

    fn submit_item_update(&mut self, _: u64, change_note: &str) {
        self.tell("submits", change_note);
    }

    fn activate_game_overlay_to_web_page(&mut self, url: &str) {
        self.tell("opens", url);
    }
}

struct Desktop {
    root: PathBuf,
    stage: Stage,
    shop: Shop,
    editor: Editor,
    playtesting: PlaytestingUI,
    tools: PopulateToolButtons,
    desk: Desk,
    mouse: Desk,
    does: Does,
    frames: Thing,
    menus: Thing,
    gun_menu: Thing,
}

#[derive(Clone, Copy)]
enum Does {
    Anything,
    Publish,
    Build,
    Save,
}

type Tried = Result<(), EditorError>;

fn eighths(dice: &mut Dice) -> f32 {
    dice.roll(100) as f32 / 8.0
}

fn some_level(dice: &mut Dice) -> CustomLevel {
    let spawn_points = (0..4).map(|_| [eighths(dice), eighths(dice)]).collect();
    let objects = dice.some(0, 3, |dice, index| SaveableLevelObject {
        position: [eighths(dice), 0.0],
        rotation: [0.0; 2],
        scale: [eighths(dice), 0.0],
        object_id: format!("block {index}"),
        has_mirror_object: false,
        props_seed: dice.roll(99) as i32,
        network_id: -1,
    });
    let weapons = dice.some(0, 2, |dice, index| SaveableWeaponObject {
        position: [0.0, eighths(dice)],
        weapon_index: index as i32,
        has_mirror_object: false,
        network_id: -1,
    });
    let map_size = if dice.chance() { 0.0 } else { eighths(dice) };
    CustomLevel { spawn_points, objects, weapons, map_size, theme: dice.roll(4) as i32, version: Some("1".into()) }
}

pub fn set_up_the_folders(root: &Path, dice: &mut Dice) -> std::io::Result<bool> {
    if root.exists() {
        fs::remove_dir_all(root)?;
    }
    fs::create_dir_all(root.join("own/CustomLevels"))?;
    let is_initialized = !dice.one_in(5);
    for map in FIRST_MAP..FIRST_MAP + 2 {
        let folder = root.join(format!("Workshop/Content/674940/{map}"));
        fs::create_dir_all(&folder)?;
        if !dice.one_in(4) {
            fs::write(folder.join("Level.bin"), write_custom_level(&some_level(dice)).expect("a level is written"))?;
        }
    }
    Ok(is_initialized)
}

fn hidden(stage: &mut Stage, name: &str) -> Thing {
    let own = stage.create(name);
    stage.shelve(own);
    own
}

fn dialog(stage: &mut Stage, is_open: &mut bool, dice: &mut Dice) -> DialougePanelUI {
    let panel = hidden(stage, "panel");
    stage.set_active(panel, dice.chance());
    let buttons = ["yes", "no", "cancel"].map(|name| stage.inside(panel, name, &[]));
    let own = DialougePanelUI::new(panel, buttons);
    own.awake(is_open, stage);
    own
}

fn sounds(dice: &mut Dice) -> LevelEditorSoundHandler {
    let clip = |name: String, dice: &mut Dice| (!dice.one_in(5)).then_some(name);
    let mut clips = |name| dice.some(1, 3, |dice, index| clip(format!("{name}{index}"), dice));
    let (place_sounds, drag_sounds, remove_sounds) = (clips("place"), clips("drag"), clips("remove"));
    let mut one = |name: &str| clip(name.to_owned(), dice);
    LevelEditorSoundHandler {
        place_sounds,
        drag_sounds,
        remove_sounds,
        change_theme_sound: one("theme"),
        change_toggle_sound: one("toggle"),
        ok_sound: one("ok"),
        no_sound: one("no"),
    }
}

impl Desktop {
    fn start(root: &Path, dice: &mut Dice, answers: &mut Answers) -> Self {
        let mut stage = Stage::start(dice);
        stage.folder = root.to_string_lossy().into_owned();
        stage.view = [0.25, 0.125, 1.0, 1.0];
        let is_initialized = set_up_the_folders(root, dice).expect("the folders are made");
        let mut shop = Shop { said: stage.said.clone(), is_initialized, folder: stage.folder.clone() };
        let built = Workshop::build(stage, dice);
        let Workshop { mut stage, mut managers, windows, size_x, map, creator, .. } = built;
        stage.shelve(creator);
        managers.resources.character_object = prefab(&mut stage, dice, "hero", &["Controller"]);
        let eye = stage.create("the main camera");
        stage.shelve(eye);
        let camera = EditorCameraHandler::start(eye, &stage);
        let themes = ThemeHandler::start(map, &managers.levels, &managers.resources, &mut stage);
        let frames = hidden(&mut stage, "frames");
        let frame = stage.inside(frames, "frame", &[]);
        let mut map_size = MapSizeHandler::new(DEFAULT_MAP_SIZE, frame);
        map_size.start();
        let menus = hidden(&mut stage, "menus");
        let interface = InterfaceManager::awake(menus, &mut stage);
        let mut dialouge_panel = dialog(&mut stage, &mut managers.is_dialouge_panel_open, dice);
        let mut theme_buttons = ThemeButtonsUI::start(&managers.resources);
        let (own, of_the_shop) = (root.join("own/CustomLevels"), root.join("Workshop/Content/674940"));
        let mut maps_loader = WorkshopMapsLoader::awake(own, of_the_shop).expect("the folders are there");
        maps_loader.start(&mut shop).expect("the folders are there");
        let query = QueryCompleted { handle: 0, is_ok: true, results: 2 };
        maps_loader.on_steam_ugc_query_completed(Some(query), 0, None, &mut shop);
        let desk = Desk::default();
        let world = &mut Frame { managers: &mut managers, input: &desk, scene: &mut stage, outside: &mut |_, _| {} };
        let mut creator = LevelCreator::start(windows, size_x, map, world).expect("the map has its spawn points");
        let photographer = hidden(&mut stage, "photographer");
        let screenshot_camera =
            ScreenshotCamera { object: photographer, camera: stage.inside(photographer, "lens", &[]) };
        let (load_grid, level_prefab) = (hidden(&mut stage, "grid"), hidden(&mut stage, "level"));
        let save_name = dice.of(&["boat", "Arena", ""]).to_owned();
        let timers = if dice.chance() { vec![] } else { vec![0, 1, 5] };
        let mut load_save_ui = EditorLoadSaveUI::start(load_grid, level_prefab, timers);
        load_save_ui.save_name = save_name;
        let (tool_buttons, tool) = (hidden(&mut stage, "tool buttons"), hidden(&mut stage, "tool"));
        let tools = PopulateToolButtons::start(tool, tool_buttons, &managers.resources, &mut stage);
        let gun_menu = hidden(&mut stage, "guns");
        stage.set_active(gun_menu, false);
        stage.inside(gun_menu, "Panel", &[]);
        let cell = hidden(&mut stage, "cell");
        let guns = (0..).zip(stage.weapons.clone());
        let guns = guns.map(|(index, gun)| SelectableWeapon { index, weapon_name: stage.name(gun) }).collect();
        let weapon_ui = EditorWeaponUI::start(gun_menu, cell, guns, &tools, &mut stage).expect("a tool places weapons");
        let sounds = sounds(dice);
        LevelEditorSoundHandler::start(&mut creator, &mut dialouge_panel, &mut theme_buttons);
        let welcome = hidden(&mut stage, "welcome");
        welcome_handler::awake(welcome, &mut creator, &mut stage);
        stage.tell(answers);
        let (key, value) = stage.preferences.last().expect("the welcome is remembered");
        assert_eq!(key, "PlayedEditor");
        answers.say(format_args!("{} {value}", yes(stage.is_on(welcome))));
        let mut editor = Editor {
            managers,
            creator,
            dialouge_panel,
            map_size,
            themes,
            theme_buttons,
            interface,
            load_save: EditorLoadSave::new(&root.join("own").to_string_lossy()),
            load_save_ui,
            weapon_ui,
            system_ui: EditorSystemUI::default(),
            workshop_data: WorkshopData::default(),
            item_creator: WorkshopItemCreator::default(),
            maps_loader,
            workshop_levels: WorkshopLevelManager::default(),
            camera,
            sounds,
            screenshot_camera,
            aspect_of_the_screenshot: AspectFix::default(),
            is_playtest_mode: false,
        };
        EditorLoadSaveUI::init_listeners(&mut editor);
        let playtesting = PlaytestingUI::default();
        let mouse = Desk { mouse: vec3(640.0, 360.0, 0.0), ..Desk::default() };
        let does = dice.of(&[Does::Anything, Does::Anything, Does::Publish, Does::Build, Does::Save]);
        Self {
            root: root.to_owned(),
            stage,
            shop,
            editor,
            playtesting,
            tools,
            desk,
            mouse,
            does,
            frames,
            menus,
            gun_menu,
        }
    }

    fn place(&mut self, dice: &mut Dice) -> Tried {
        let Self { editor, stage, shop, desk, .. } = self;
        let prefab = dice.of(&editor.managers.resources.placeable_objects);
        let own = copy(stage, prefab, dice);
        if let Some(mut collider) = stage.collider(own) {
            collider.center = somewhere(dice);
            collider.size = somewhere(dice);
            stage.set_collider(own, Some(collider));
        }
        let levels = &mut editor.managers.levels;
        let placed = levels.placed_level_objects();
        let twin = (!placed.is_empty() && dice.chance()).then(|| dice.of(placed));
        let twin = twin.filter(|twin| !levels.level_object(*twin).has_mirror_object());
        let (name, theme) = (stage.name(prefab), levels.current_map_settings.theme);
        let id = levels.new_level_object(own, &name, twin, None, stage);
        let is_dragged = dice.chance();
        if is_dragged {
            levels.level_object_mut(id).init_ground(&editor.managers.resources, theme, stage)?;
        }
        let actions = levels.add_new_placed_level_object(id, dice.chance(), stage);
        editor.hear(actions, &mut Engine { input: desk, scene: stage, steam: shop })?;
        if is_dragged {
            let seed = generate_new_seed(stage.random());
            let own = editor.managers.levels.level_object_mut(id);
            own.add_vegetation_props(seed, &editor.managers.resources, theme, stage)?;
        }
        Ok(())
    }

    fn click(&mut self, dice: &mut Dice, answers: &mut Answers) -> Tried {
        let event = match self.does {
            Does::Publish if !dice.one_in(4) => dice.of(&[15, 15, 38, 39, 39, 40, 18, 22, 23, 33, 12, 30, 10]),
            Does::Build if dice.chance() => 43,
            Does::Save if !dice.one_in(6) => dice.of(&[7, 7, 12, 17, 18, 18, 22, 30, 33, 37, 37, 10]),
            _ => dice.roll(44),
        };
        if (3..=6).contains(&event) {
            return self.place(dice);
        }
        let Self { editor, stage, shop, desk, playtesting, tools, .. } = self;
        let engine = &mut Engine { input: desk, scene: stage, steam: shop };
        match event {
            0..=2 => dice.of(&tools.tool_buttons).on_button_was_clicked(editor, engine)?,
            7..=9 => EditorLoadSaveUI::click(WindowOpen::Save, editor, engine)?,
            10 | 11 => {
                let name = dice.of(&["boat", "Arena", " spaced ", "", "a:b", "temp", "zoo"]);
                name.clone_into(&mut editor.load_save_ui.save_name);
            }
            12..=14 => EditorLoadSaveUI::click(WindowOpen::Load, editor, engine)?,
            15 => EditorLoadSaveUI::click(WindowOpen::Upload, editor, engine)?,
            16 => EditorLoadSaveUI::click(WindowOpen::Clear, editor, engine)?,
            17 => EditorLoadSaveUI::click(WindowOpen::Autosave, editor, engine)?,
            18..=21 => DialougePanelUI::on_yes_button_clicked(editor, engine)?,
            22 => DialougePanelUI::on_no_button_clicked(editor, engine)?,
            23 => DialougePanelUI::on_cancel_button_clicked(editor, engine)?,
            24 | 25 => {
                let button = dice.of(&[ThemeButton::Theme, ThemeButton::GoLeft, ThemeButton::GoRight]);
                ThemeButtonsUI::click(button, editor, engine)?;
            }
            26 if dice.chance() => EditorSystemUI::click_quit(editor, engine)?,
            27 => playtesting.click(editor, engine)?,
            28 | 29 => {
                let pressed = vec![dice.of(&[KeyCode::Escape, KeyCode::Space])];
                let engine = &mut Engine {
                    input: &Desk { pressed, ..Desk::default() },
                    scene: engine.scene,
                    steam: engine.steam,
                };
                playtesting.update(editor, engine)?;
            }
            30..=33 => {
                let count = editor.load_save_ui.level_buttons.len() as u32;
                if count > 0 {
                    let index = dice.roll(count) as usize;
                    if event == 33 {
                        EditorLoadSaveUI::delete_a_level(index, editor, engine.scene);
                    } else {
                        EditorLoadSaveUI::click_a_level(index, editor, engine)?;
                    }
                }
            }
            34 if dice.chance() => EditorLoadSaveUI::on_save_input_field_select("typed", editor, engine)?,
            34 => EditorLoadSaveUI::on_save_input_field_de_select("typed", editor, engine)?,
            35 => {
                dice.roll(1);
                EditorWeaponUI::click_the_gun_button(editor, engine)?;
            }
            36 => {
                let index = dice.roll(editor.weapon_ui.gun_buttons.len() as u32);
                EditorWeaponUI::on_gun_selected(index as usize, editor, engine)?;
            }
            37 => EditorLoadSaveUI::update(dice.roll(90) as f32, editor, engine)?,
            38 => {
                let result = dice.of(&RESULTS);
                let item = 9000 + u64::from(dice.roll(9));
                let needs_to_accept_the_legal_agreement = dice.one_in(4);
                let created = ItemCreated { result, item, needs_to_accept_the_legal_agreement };
                WorkshopItemCreator::on_item_created((!dice.one_in(9)).then_some(created), editor, engine)?;
            }
            39 => WorkshopItemCreator::on_submit_item_update_result(dice.of(&RESULTS), editor, engine)?,
            40 => editor.on_un_subscribed(engine)?,
            41 => WorkshopItemCreator::on_item_downloaded(5, dice.of(&RESULTS), engine.scene),
            42 => self.talk(dice, answers),
            43 => {
                press(&mut self.mouse, true, dice);
                editor.update(&mut Engine { input: &self.mouse, scene: engine.scene, steam: engine.steam })?;
            }
            _ => {}
        }
        Ok(())
    }

    fn talk(&mut self, dice: &mut Dice, answers: &mut Answers) {
        let (editor, stage) = (&mut self.editor, &mut self.stage);
        match dice.roll(5) {
            0 => editor.prompt("a prompt".into(), Deed::Nothing, stage),
            1 => editor.message("a message", stage),
            2 => editor.dialouge_panel.hide_message(&mut editor.managers.is_dialouge_panel_open, stage),
            3 => {
                let (yes, no) = (Some((Deed::Nothing, "this")), Some((Deed::Nothing, "that")));
                editor.give_choice(Choice { message: "a choice".into(), yes, no, cancel: None }, stage);
            }
            _ => answers.say(yes(editor.dialouge_panel.is_showing(stage))),
        }
    }

    fn short(&self, path: &str) -> String {
        path.replace(&format!("{}/", self.root.to_string_lossy()), "")
    }

    fn tell_the_panels(&self, answers: &mut Answers) {
        let (editor, stage) = (&self.editor, &self.stage);
        let (dialog, ui, managers) = (&editor.dialouge_panel, &editor.load_save_ui, &editor.managers);
        let on = |thing| yes(stage.is_on(thing));
        let is_open = yes(managers.is_dialouge_panel_open);
        answers.say(format_args!("dialog {is_open} {} {}", on(dialog.panel), dialog.question_text));
        for button in [&dialog.yes_button, &dialog.no_button, &dialog.cancel_button] {
            answers.say(format_args!("{} {}", on(button.thing), button.text));
        }
        let texts =
            [&editor.theme_buttons.theme_text, &ui.save_name, &ui.current_loaded_level_text, &ui.auto_save_text];
        answers.say(format_args!("texts {}", texts.map(String::as_str).join(" | ")));
        answers.say(format_args!("grid {}", yes(ui.load_grid_is_in_state1)));
        for button in &ui.level_buttons {
            let icon = yes(button.shows_the_workshop_icon);
            answers.say(format_args!("{} {} {icon}", on(button.thing), button.level_name_text));
        }
        let (files, inputs) = (&editor.load_save, &managers.inputs);
        let states = [editor.is_playtest_mode, inputs.can_use_mouse(), inputs.can_use_keyboard()].map(yes).join(" ");
        answers.say(format_args!("editor {} {} {states}", yes(files.has_been_touched()), files.current_loaded_map()));
        let things = [self.menus, self.frames, self.gun_menu].map(on).join(" ");
        let (shows_the_grid, weapon) = (yes(editor.creator.get_grid_visibility()), managers.current_selected_weapon);
        let tool = managers.tools.current_tool_state();
        answers.say(format_args!("{things} {shows_the_grid} {weapon} {tool:?}"));
        let scale = bits(stage.local_scale(editor.map_size.map_size_frame).to_array());
        let [size, tall, x, y, time] =
            [editor.map_size.map_size, stage.tall, stage.view[0], stage.view[1], stage.time_scale]
                .map(|own| bits([own]));
        let scales = yes(editor.aspect_of_the_screenshot.scale);
        answers.say(format_args!("{size} {scale} {tall} {scales} {x} {y} {time}"));
        let data = &editor.workshop_data;
        let picture = data.preview_image_path.as_deref().unwrap_or_default();
        let paths = [&data.path, &data.directory_path, picture].map(|path| self.short(path)).join(" | ");
        let (id, name) = (data.published_file_id, &data.level_name);
        answers.say(format_args!("{} {id} {name} | {paths} | {}", yes(data.is_new), data.description));
        answers.say(self.tools.tool_buttons.len());
        answers.say(editor.weapon_ui.gun_buttons.len());
    }

    fn tell_the_files(&self, answers: &mut Answers) {
        let sorted = |folder: &Path| {
            let entries = fs::read_dir(folder).expect("it is a folder").map(|entry| entry.expect("it is read").path());
            let mut entries: Vec<PathBuf> = entries.collect();
            entries.sort();
            entries
        };
        for folder in sorted(&self.root.join("own/CustomLevels")) {
            let files = sorted(&folder).into_iter().map(|file| {
                let bytes = fs::read(&file).expect("it is a file");
                let text = bytes.iter().map(|byte| format!("{byte:02X}")).collect::<Vec<_>>().join("-");
                format!("{} {:016x}", file.file_name().unwrap_or_default().to_string_lossy(), fingerprint(&text))
            });
            answers.say(format_args!("{} {}", self.short(&folder.to_string_lossy()), list(files)));
        }
    }
}

#[test]
fn the_whole_editor_works_as_in_the_game() {
    let root = std::env::temp_dir().join(format!("sf-editor-{}", std::process::id()));
    compare("LevelEditor.Editor", |dice, answers| {
        let mut own = Desktop::start(&root, dice, answers);
        for _ in 0..30 {
            own.stage.unscaled_time += 0.02;
            let clicked = own.click(dice, answers);
            own.stage.tell(answers);
            if clicked.is_err() {
                answers.ask("happens", None);
            }
            own.editor.run_the_coroutines(&mut Engine {
                input: &Desk::default(),
                scene: &mut own.stage,
                steam: &mut own.shop,
            });
            own.stage.tell(answers);
            own.stage.end_the_frame();
            own.tell_the_panels(answers);
            own.tell_the_files(answers);
            tell_the_level(&own.editor.managers.levels, &own.stage, answers);
            own.stage.tell_the_scene(answers);
            if own.stage.has_left {
                break;
            }
        }
    });
    fs::remove_dir_all(root).expect("the folder is ours");
}
